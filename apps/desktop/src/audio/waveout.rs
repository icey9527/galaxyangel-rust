//! waveOut 播放后端（**仅 Windows**；其它平台见 [`super`] 的「不支持」入口）。
//!
//! # 为什么是 `waveOut` 而不是别的
//!
//! 1. **零新增依赖**：`vendor/` 里没有 `cpal`/`rodio`/`symphonia`，而且本项目
//!    离线构建（`--offline`），装不上。`windows-sys` 0.52.0 已经在 vendor 里
//!    （winit 的传递依赖），加一个 `Win32_Media_Audio` feature 就能拿到
//!    `waveOutOpen/PrepareHeader/Write`。
//! 2. **原版不是 waveOut，是 DirectSound8**（`docs/38` §4.1：导入表里
//!    `waveOut*` 命中数为 **0**，`DSOUND` 只有 `DirectSoundCreate8`）。
//!    但 DS 要走 COM vtable（手写 interface），而本任务的验收标准是「能出声」，
//!    `waveOut` 是同一档音质的最短路径。**这是有意的偏差**，已记在报告里。
//! 3. 输出格式与原版一致：**单声道 16-bit 44100 Hz**（`docs/38` §4.2 的
//!    `WAVEFORMATEX` 摊开结果），所以差别只在「没有 DS 的多 voice 混音」。
//!
//! # 内存模型（「真流式」的落点）
//!
//! ```text
//!   Box<[[u8; 4096]; 4]>      ← 一次性分配，之后永不增长
//!   Box<[WAVEHDR; 4]>         ← 每个缓冲一个头，同样一次分配
//!    header[i].lpData ────────┘ 指向 pool[i] 的**稳定地址**
//! ```
//!
//! `waveOutOpen` 用 `CALLBACK_EVENT` 拿一个 `HANDLE`，缓冲播完设备 `SetEvent`；
//! [`WaveOut::acquire_slot`] 就等它。全程没有 `Vec::push`，
//! 也没有任何缓冲随文件增长 —— 池子的大小写在类型里。
//!
//! # 为什么 `Box<[u8; N]>` 而不是 `Vec<u8>`
//!
//! `waveOut` 拿走的 `lpData` 是**裸指针**；`Vec` 一旦 `push` 触发重分配，
//! 旧指针就悬空。`Box<[u8; N]>` 的地址在生命周期内绝对稳定，
//! 且容量由类型决定 —— 编译器帮我们钉死「缓冲不会变大」。

use std::mem::size_of;
use std::sync::{Arc, Mutex};

use windows_sys::Win32::Media::Audio::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
    waveOutWrite, WAVEFORMATEX, WAVEHDR, WAVE_MAPPER, WHDR_DONE, WHDR_INQUEUE,
};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Media::Audio::{CALLBACK_EVENT};
use windows_sys::Win32::Media::MMSYSERR_NOERROR;
use windows_sys::Win32::System::Threading::{
    CreateEventW, ResetEvent, SetEvent, WaitForSingleObject,
};

use crate::audio::player::{PcmSink, BUFFER_BYTES, DEFAULT_BUFFER_COUNT, OUTPUT_CHANNELS};
use fmt_audio::AudioError;

/// 等一个缓冲播完的超时（毫秒）。
///
/// 一个缓冲只有 46 ms 音频，正常几毫秒内就 DONE。给 5 秒是给
/// 「设备被别的程序抢走 / 驱动卡住」留余量：超时就**报错退出**，
/// 而不是让进程无限挂在这里（验收脚本会一直不返回，很难定位）。
const WAIT_TIMEOUT_MS: u32 = 5_000;

/// `waveOut` 错误码 → 可读消息。
///
/// 自己解而不是 `waveOutGetErrorTextW`：后者要给 128 字符的宽字符缓冲，
/// 而 `MMSYSERR_*` / `WAVERR_*` 在微软文档里是稳定值，
/// 用一张小表能给出更有用的提示（例如 `WAVERR_BADFORMAT` 要检查采样率）。
fn describe(code: u32) -> String {
    const WAVERR_BADFORMAT: u32 = 32;
    const WAVERR_STILLPLAYING: u32 = 33;
    const WAVERR_UNPREPARED: u32 = 34;
    let name = match code {
        0 => "MMSYSERR_NOERROR",
        2 => "MMSYSERR_BADDEVICEID",
        4 => "MMSYSERR_ALLOCATED（设备被别的程序独占）",
        5 => "MMSYSERR_INVALHANDLE",
        6 => "MMSYSERR_NODRIVER（没有音频输出设备/驱动）",
        7 => "MMSYSERR_NOMEM",
        8 => "MMSYSERR_NOTSUPPORTED",
        11 => "MMSYSERR_INVALPARAM",
        WAVERR_BADFORMAT => "WAVERR_BADFORMAT（设备不接受这个采样率/声道/位深）",
        WAVERR_STILLPLAYING => "WAVERR_STILLPLAYING",
        WAVERR_UNPREPARED => "WAVERR_UNPREPARED",
        _ => "未知 MMRESULT",
    };
    format!("{name}（{code}）")
}

/// `waveOut` 各个调用的返回码记录（验收要贴的就是这些数）。
///
/// 用固定字段而不是 `Vec`：报告本身不能成为内存随播放时长增长的入口。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallReport {
    /// `waveOutOpen` 的返回码。
    pub open: u32,
    /// `waveOutPrepareHeader` 成功次数。
    pub prepare_ok: u64,
    /// `waveOutWrite` 成功次数。
    pub write_ok: u64,
    /// `waveOutWrite` 失败次数（正常应恒为 0）。
    pub write_fail: u64,
    /// `waveOutUnprepareHeader` 成功次数。
    pub unprepare_ok: u64,
    /// `waveOutReset` 的返回码（`Drop` 里那一次）。
    pub reset: u32,
    /// `waveOutClose` 的返回码。
    pub close: u32,
}

/// 「立刻停」句柄：在任意线程调用 [`Self::reset_now`] → `waveOutReset`。
///
/// 给影片音轨用（docs/119）：Esc 跳过 / 播完 / `Drop` 时，设备里可能还排着最多
/// 4×46 ms 的在飞缓冲；只置停止标志的话这些缓冲还会继续响到播完。`waveOutReset`
/// 让设备立刻把这些缓冲标成 DONE（丢弃剩余声音），播放线程的 `drain()` 也随之返回。
///
/// 句柄与 `WaveOut` 共享一个 `Arc<Mutex<isize>>`：`WaveOut::close` 在持锁期间完成
/// `Reset` + `Close` 并把句柄槽清 0，所以 `reset_now` 不会对已关闭的句柄调用。
#[derive(Clone)]
pub struct WaveOutResetHandle {
    handle: Arc<Mutex<isize>>,
}

impl WaveOutResetHandle {
    /// 调 `waveOutReset` 丢弃在飞缓冲。返回 `true` = 真的调用过（设备还开着）。
    pub fn reset_now(&self) -> bool {
        let guard = self.handle.lock().unwrap_or_else(|e| e.into_inner());
        let h = *guard;
        if h == 0 {
            return false;
        }
        unsafe {
            let _ = waveOutReset(h);
        }
        true
    }
}

/// 一个 `waveOut` 播放端。
pub struct WaveOut {
    /// 设备句柄。`0` = 已关闭（`HWAVEOUT` 是 `isize`，0 作无效值）。
    handle: isize,
    /// 与 [`WaveOutResetHandle`] 共享的句柄槽（打开时 = handle，关闭时清 0）。
    reset_slot: Arc<Mutex<isize>>,
    /// 固定的 PCM 缓冲池。**一次分配，永不增长、永不重分配**。
    pool: Box<[[u8; BUFFER_BYTES]; DEFAULT_BUFFER_COUNT]>,
    /// 每个缓冲的 `WAVEHDR`。与 `pool` 同下标配对。
    headers: Box<[WAVEHDR; DEFAULT_BUFFER_COUNT]>,
    /// `CALLBACK_EVENT` 用的手工复位 event。
    event: isize,
    /// 每个槽是否已被 `waveOutPrepareHeader`（配对 `Unprepare` 用）。
    prepared: [bool; DEFAULT_BUFFER_COUNT],
    /// 当前借出但还没提交的槽。
    current: Option<usize>,
    /// 各调用的返回码统计。
    report: CallReport,
}

// 只在本线程用；`WAVEHDR` 里有裸指针，`Send` 不成立是**期望行为**
// （跨线程用 `waveOut` 句柄要自己保证串行，这里不做）。

impl WaveOut {
    /// 按「单声道 16-bit / 给定采样率」打开默认设备。
    ///
    /// 采样率取 wav 的（`title.wav` 是 44100）。**不做重采样**：
    /// 设备不支持就如实报 `WAVERR_BADFORMAT`，而不是偷偷降采样
    /// （降采样会让音高变，那种 bug 比不出声更难发现）。
    pub fn open(sample_rate: u32) -> Result<Self, AudioError> {
        let fmt = WAVEFORMATEX {
            wFormatTag: 1, // WAVE_FORMAT_PCM
            nChannels: OUTPUT_CHANNELS,
            nSamplesPerSec: sample_rate,
            nAvgBytesPerSec: sample_rate * u32::from(OUTPUT_CHANNELS) * 2,
            nBlockAlign: OUTPUT_CHANNELS * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };

        // 手工复位 event：每个缓冲播完由设备 SetEvent。
        let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if event == 0 {
            return Err(AudioError::Io(std::io::Error::other(
                "CreateEventW 失败（waveOut 的完成通知没法建立）",
            )));
        }

        let mut handle: isize = 0;
        let rc = unsafe {
            waveOutOpen(
                &mut handle,
                WAVE_MAPPER,
                &fmt,
                event as usize,
                0,
                CALLBACK_EVENT,
            )
        };
        if rc != MMSYSERR_NOERROR {
            unsafe { CloseHandle(event) };
            return Err(AudioError::Io(std::io::Error::other(format!(
                "waveOutOpen 失败：{}（请求格式：{} Hz / {} ch / 16 bit）",
                describe(rc),
                sample_rate,
                OUTPUT_CHANNELS
            ))));
        }

        Ok(Self {
            handle,
            reset_slot: Arc::new(Mutex::new(handle)),
            pool: Box::new([[0u8; BUFFER_BYTES]; DEFAULT_BUFFER_COUNT]),
            headers: Box::new([zeroed_hdr(); DEFAULT_BUFFER_COUNT]),
            event,
            prepared: [false; DEFAULT_BUFFER_COUNT],
            current: None,
            report: CallReport {
                open: rc,
                ..CallReport::default()
            },
        })
    }

    /// 取一个可以在任意线程调 `waveOutReset` 的「立刻停」句柄（docs/119）。
    pub fn reset_handle(&self) -> WaveOutResetHandle {
        WaveOutResetHandle {
            handle: Arc::clone(&self.reset_slot),
        }
    }

    /// 各调用的返回码。
    pub const fn report(&self) -> CallReport {
        self.report
    }

    /// 设备句柄（诊断用；0 = 已关闭）。
    #[allow(dead_code, reason = "诊断接口：排查「设备没打开」时要能看到句柄")]
    pub const fn handle(&self) -> isize {
        self.handle
    }

    /// 缓冲池的字节数（**常数**，验收要报这个数）。
    pub const fn pool_bytes(&self) -> usize {
        BUFFER_BYTES * DEFAULT_BUFFER_COUNT
    }

    /// 找一个可以写的槽。
    ///
    /// 顺序：
    /// 1. 还没 `Prepare` 过的槽（首次播放，前 4 个缓冲）；
    /// 2. 已经 `WHDR_DONE` 的槽（**直接复用，不再 Prepare**）；
    /// 3. 都没有 → 等设备交回一个，然后重试。
    ///
    /// # 为什么复用时**不**再 `Unprepare`/`Prepare`
    ///
    /// 早期版本每次复用都走一遍 `Unprepare` + `Prepare`，理由是「`dwFlags` 要干净」。
    /// 实测结果是：播 100 秒做 2156 次 Prepare，进程提交内存**多涨了 292 KiB**
    /// （3 秒只涨 4 KiB，明显随播放时长线性增长）—— 那是 winmm/驱动为
    /// 每个 prepared header 持有的内部记账。
    ///
    /// 微软文档的正确做法是：**Prepare 一次、反复 Write**。
    /// 复用前只需清掉 `dwFlags` 里的 `WHDR_DONE` 位（`submit` 里做了），
    /// 缓冲区内容可以覆盖写（此时 header 已不在队列里）。
    /// 这样 Prepare/Unprepare 各只发生 4 次（= 池容量），与播放时长无关。
    fn acquire_slot(&mut self) -> Result<usize, AudioError> {
        loop {
            // 1) 全新的槽
            if let Some(idx) = self.prepared.iter().position(|&p| !p) {
                self.prepare(idx)?;
                return Ok(idx);
            }
            // 2) 已经播完的槽 —— 直接复用（不 Prepare）
            if let Some(idx) = (0..DEFAULT_BUFFER_COUNT).find(|&i| self.is_done(i)) {
                return Ok(idx);
            }
            // 3) 等一个播完。
            //
            // 先 `ResetEvent` 再等：手工复位 event 一旦被 Set 就一直保持，
            // 不清掉的话下一次 `ResetEvent` 之前的所有等待都会立刻返回空转。
            unsafe { ResetEvent(self.event) };
            // 但清掉之后可能错过「刚好在这一刻完成」的信号 ——
            // 所以清完**立刻再扫一遍**（这一次扫描覆盖刚才那段窗口）。
            if let Some(idx) = (0..DEFAULT_BUFFER_COUNT).find(|&i| self.is_done(i)) {
                return Ok(idx);
            }
            let rc = unsafe { WaitForSingleObject(self.event, WAIT_TIMEOUT_MS) };
            match rc {
                0 => {}                  // WAIT_OBJECT_0：有缓冲完成了
                258 => {
                    // WAIT_TIMEOUT：设备没交回缓冲。如实报错，不挂死进程。
                    return Err(AudioError::Io(std::io::Error::other(format!(
                        "等待 waveOut 缓冲超时（{WAIT_TIMEOUT_MS} ms，设备可能被独占或驱动卡住）"
                    ))));
                }
                other => {
                    return Err(AudioError::Io(std::io::Error::other(format!(
                        "WaitForSingleObject 失败（返回 {other}）"
                    ))));
                }
            }
        }
    }

    /// 该槽是否已经播完（`WHDR_DONE` 且不在队列里）。
    fn is_done(&self, idx: usize) -> bool {
        let hdr = &self.headers[idx];
        let flags = hdr.dwFlags;
        flags & WHDR_DONE != 0 && flags & WHDR_INQUEUE == 0
    }

    /// 首次 `Prepare`：`lpData` 指向 `pool[idx]` 的**稳定地址**。
    fn prepare(&mut self, idx: usize) -> Result<(), AudioError> {
        let ptr = self.pool[idx].as_mut_ptr();
        {
            let hdr = &mut self.headers[idx];
            hdr.lpData = ptr;
            hdr.dwBufferLength = BUFFER_BYTES as u32;
            hdr.dwFlags = 0;
        }
        let rc = unsafe {
            waveOutPrepareHeader(
                self.handle,
                &mut self.headers[idx] as *mut _,
                size_of::<WAVEHDR>() as u32,
            )
        };
        if rc != MMSYSERR_NOERROR {
            return Err(AudioError::Io(std::io::Error::other(format!(
                "waveOutPrepareHeader 失败：{}（槽 {idx}）",
                describe(rc)
            ))));
        }
        self.prepared[idx] = true;
        self.report.prepare_ok += 1;
        Ok(())
    }
}

/// 全零的 `WAVEHDR`（`waveOut` 要求调用方先清零再填）。
const fn zeroed_hdr() -> WAVEHDR {
    WAVEHDR {
        lpData: std::ptr::null_mut(),
        dwBufferLength: 0,
        dwBytesRecorded: 0,
        dwUser: 0,
        dwFlags: 0,
        dwLoops: 0,
        lpNext: std::ptr::null_mut(),
        reserved: 0,
    }
}

impl PcmSink for WaveOut {
    fn free_buffer(&mut self, buffer_bytes: usize) -> Result<&mut [u8], AudioError> {
        debug_assert_eq!(
            buffer_bytes, BUFFER_BYTES,
            "缓冲大小必须与类型里写死的一致（引擎不许要求更大的缓冲）"
        );
        let idx = match self.current {
            // 同一槽连续借出（还没 submit）—— 直接复用，不重新 Prepare。
            Some(i) => i,
            None => self.acquire_slot()?,
        };
        self.current = Some(idx);
        Ok(&mut self.pool[idx])
    }

    fn submit(&mut self, len: usize, _frames: usize) -> Result<(), AudioError> {
        let Some(idx) = self.current.take() else {
            return Err(AudioError::Io(std::io::Error::other(
                "submit 之前没有 free_buffer",
            )));
        };
        if len == 0 || len > BUFFER_BYTES {
            return Err(AudioError::Io(std::io::Error::other(format!(
                "提交长度 {len} 非法（应在 1..={BUFFER_BYTES}）"
            ))));
        }

        {
            let hdr = &mut self.headers[idx];
            hdr.dwBufferLength = len as u32;
            // 清 DONE 位：设备看到它就不会认为这块钱已经放过了。
            hdr.dwFlags &= !WHDR_DONE;
        }
        let rc = unsafe {
            waveOutWrite(
                self.handle,
                &mut self.headers[idx] as *mut _,
                size_of::<WAVEHDR>() as u32,
            )
        };
        if rc != MMSYSERR_NOERROR {
            self.report.write_fail += 1;
            return Err(AudioError::Io(std::io::Error::other(format!(
                "waveOutWrite 失败：{}（第 {} 次提交）",
                describe(rc),
                self.report.write_ok + self.report.write_fail
            ))));
        }
        self.report.write_ok += 1;
        Ok(())
    }

    /// 等在飞的缓冲全部播完。
    ///
    /// 每个缓冲约 46 ms，最后一两个没播完就 `Close` 会截断尾音
    /// （100 秒的歌听不出，��� 0.1 秒的短音效会整段消失）。
    fn drain(&mut self) -> Result<(), AudioError> {
        // 借出但没提交的槽不算在飞。
        self.current = None;

        let mut left: usize = (0..DEFAULT_BUFFER_COUNT)
            .filter(|&i| self.prepared[i] && !self.is_done(i))
            .count();
        while left > 0 {
            unsafe { ResetEvent(self.event) };
            let still = (0..DEFAULT_BUFFER_COUNT)
                .filter(|&i| self.prepared[i] && !self.is_done(i))
                .count();
            if still == 0 {
                break;
            }
            let rc = unsafe { WaitForSingleObject(self.event, WAIT_TIMEOUT_MS) };
            if rc != 0 {
                // 收尾失败不算致命：`Drop` 里还有一次 `Reset` 兜底。
                break;
            }
            left = (0..DEFAULT_BUFFER_COUNT)
                .filter(|&i| self.prepared[i] && !self.is_done(i))
                .count();
        }
        Ok(())
    }
}

impl Drop for WaveOut {
    /// 兜底：如果调用方没显式 [`WaveOut::close`]，这里补一次。
    ///
    /// 显式 `close` 的意义是**能拿到 `reset`/`close` 的返回码**（验收要贴）；
    /// `Drop` 里调不到返回值，只能保证资源不泄漏。两条路径共用同一段逻辑。
    fn drop(&mut self) {
        self.close();
    }
}

impl WaveOut {
    /// 关设备：`Reset` → 逐槽 `Unprepare` → `Close` → `CloseHandle`。
    ///
    /// # 顺序为什么不能反
    ///
    /// `waveOutClose` 在还有 `WAVEHDR` 处于 `INQUEUE` 时返回
    /// `WAVERR_STILLPLAYING` 且**不会**关掉句柄；`waveOutReset` 就是解这个的。
    /// `Unprepare` 又必须在 `lpData` 还有效（`pool` 还活着）时做 ——
    /// 所以全部显式按序执行（Rust 会在 `Drop` 之后才释放字段）。
    ///
    /// 重复调用是安全的（`handle == 0` 时直接返回）。
    pub fn close(&mut self) {
        // 持锁完成整个关闭：并发的 `reset_now` 要么在 close 之前调用（合法），
        // 要么等 close 完成后看到槽里的 0（不再调用已关闭的句柄）。
        let mut slot = self.reset_slot.lock().unwrap_or_else(|e| e.into_inner());
        if self.handle == 0 {
            *slot = 0;
            return;
        }
        unsafe {
            self.report.reset = waveOutReset(self.handle);
            // Reset 之后所有缓冲都变成 DONE，Unprepare 合法。
            for idx in 0..DEFAULT_BUFFER_COUNT {
                if self.prepared[idx] {
                    let rc = waveOutUnprepareHeader(
                        self.handle,
                        &mut self.headers[idx] as *mut _,
                        size_of::<WAVEHDR>() as u32,
                    );
                    if rc == MMSYSERR_NOERROR {
                        self.report.unprepare_ok += 1;
                    }
                    self.prepared[idx] = false;
                }
            }
            self.report.close = waveOutClose(self.handle);
        }
        self.handle = 0;
        *slot = 0;
        drop(slot);
        if self.event != 0 {
            unsafe {
                // 唤醒任何还在等的线程，再关句柄。
                let _ = SetEvent(self.event);
                let _ = CloseHandle(self.event);
            }
            self.event = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `describe` 必须把已知码翻成人话，未知码也要给出数字。
    #[test]
    fn describe_covers_known_codes() {
        assert!(describe(0).contains("NOERROR"));
        assert!(describe(6).contains("NODRIVER"));
        assert!(describe(32).contains("BADFORMAT"));
        assert!(describe(9999).contains("9999"), "未知码也要带数字");
    }

    /// 缓冲池大小必须是常数，且等于 4 × 4096 = 16 KiB。
    ///
    /// 这条是「内存上界」的静态版本：`BUFFER_BYTES` 写在类型里，
    /// 编译期就能算出来，不可能随文件变大。
    #[test]
    fn pool_size_is_a_compile_time_constant() {
        assert_eq!(BUFFER_BYTES, 2048 * 2);
        assert_eq!(BUFFER_BYTES * DEFAULT_BUFFER_COUNT, 16 * 1024);
        assert_eq!(
            size_of::<[[u8; BUFFER_BYTES]; DEFAULT_BUFFER_COUNT]>(),
            16 * 1024,
            "池子必须是 16 KiB，不多不少"
        );
    }

    /// `WAVEHDR` 的布局必须和 Windows 一致（64 位下 48 字节）。
    ///
    /// 尺寸错了 `waveOutPrepareHeader` 会返回 `MMSYSERR_INVALPARAM`，
    /// 而那个错误看起来像「参数写错」，很难联想到这里。
    #[test]
    fn wavehdr_layout_is_expected() {
        let expect = if cfg!(target_pointer_width = "64") {
            48
        } else {
            32
        };
        assert_eq!(
            size_of::<WAVEHDR>(),
            expect,
            "WAVEHDR 尺寸不对，waveOut 会拒绝这个头"
        );
        assert_eq!(
            size_of::<WAVEFORMATEX>(),
            18,
            "WAVEFORMATEX 必须是 18 字节（无扩展）"
        );
    }
}
