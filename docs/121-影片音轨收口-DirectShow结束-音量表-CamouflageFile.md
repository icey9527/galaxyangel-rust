# 121 — 影片音轨收口：整条流结束 / BGM 音量表 / CamouflageFile 与 PTS

> 任务：在上轮（`docs/119`，`9ad7639`）已接通纯 Rust MP2 解码与 waveOut 输出的基础上，
> 按原版 `CDShow` 核对**影片结束判定、音量、PTS 对齐**，把能对齐的接上并补测试。
> 写入范围：`crates/fmt-movie/**`、`apps/desktop/src/audio/**`、
> `apps/desktop/src/modes/title/movie.rs`、`apps/desktop/src/modes/adv/movie_scene.rs`、
> 本文件（及 `docs/119` 末尾的补记）。
> 本轮**没有启动任何游戏进程**（`GA_chs.exe` / `GA_chs_window.exe` / `desktop.exe` 都没跑），
> 没有 commit / push。临时文件：`_tmp/fix-movie-audio-polish/`。
> 并行代理同时改 `fmt-save/**`、`adv_driver.rs`、`modes/adv/{mod.rs,backlog.rs}`，本任务未碰这些文件。

---

## 0. 一句话结论

1. **结束判定是「整条 DirectShow 流播完」**，不是「视频帧数到点」。
   `CDShow::MovieWork`（`0x62081D50`）只等 `IMediaEvent::GetEvent`；`EC_COMPLETE = 1` 是滤镜图
   所有流都完成才发的事件；收到后 `PostMessage(0x4846=18502)` → type 9 director 状态 5 → 弹栈。
   滤镜图包含 MPEG Audio Decoder + Default DirectSound Device，所以**音频尾奏要播完才回宿主**；
   视频渲染器在收到 EOS 后保持最后一帧，直到 `Release_impl` 释放图。
   ⇒ 我方 `MoviePlayer`：视频到末帧后**停在最后一帧继续出音频尾奏**；只有
   视频 END＋音频 END（`clock ≥ audio_total`、`emitted ≥ audio_total`、`pending` 取空）
   才 `finished`。无音轨/音轨失败时视频 END 即结束（不冻住宿主）。
2. **音量接的是 `Gas1` 的 BGM 音量（`volume_a`，配置块 `+0x14`）**，先经原版 `sub_40C610`
   的 6 档表映射，再取负交给 `IBasicAudio::put_Volume`。
   `docs/38` §11.3 说「`sub_4132C0` 不接 `sub_40C610` 返回值、是残留调用」是**误读**：
   机器码是 `neg eax; push eax; … CDShow::Play(…, a3)`，`Play` 里 `put_Volume(a3)`。
   影片路径**不读静音标志，也没有淡入/淡出**；只起播时设一次音量。
3. **PTS 差要做完 `CamouflageFile` 再看：真实差是 0，不是 41.7 ms，也不需要补/丢开头。**
   `ffprobe` 直接读 `.pak` 时看到的 41.7 ms（PES 层）/0.5 s（首个可显示帧）都是
   **没有揭开首扇区伪装**的假象。原版 `CDShow::CamouflageFile`（`0x62081E90`）对 `.pak`
   把前 1024 字节与 `+0x400` 起的 1024 字节 XOR；解开后 `gadat101/102` 的**首个 GOP 12 帧**
   才出现（`2371→2383`、`1954→1966` 帧），首帧（及首音频帧）PTS 都是 **48750/90000 =
   0.541667 s**；`gadat100` 两者都是 `33964/90000 = 0.377378 s`。
   ⇒ 本移植在 `normalize_first_sector` 里按原版 XOR 还原首扇区；**两轨都从 0 起算，无 PTS 偏移**。
   这同时修了旧实现「C 类首扇区整块丢弃 → 少播第一个 GOP（12 帧 / 0.5 s）」的问题。

> 关于 `CamouflageFile` 的只读位：原版 `0x62081E90..` 先 `GetFileAttributesA`，仅当带
> `FILE_ATTRIBUTE_READONLY(1)` 才清除该位并做 XOR，`Release_impl` 时再 XOR 回去。本仓
> 归档副本已不带只读位（`Get-Item … | Attributes` 只有 `Archive`），但 `gadat100/101/102`
> 按原版 XOR 后都得到合法 `00 00 01 BA` pack 头。本移植按**内容**判定并做同一还原（只读流式，
> 不改磁盘）；若原版在一份非只读副本上运行则它不会走近路，这是本结论唯一的假设边界。

---

## 1. 原版依据

### 1.1 结束：`MovieWork` 等的是整图 `EC_COMPLETE`

`Iks2DGrp.dll`（`reverse/ida_pseudo/Iks2DGrp.c` 810–866、`reverse/ida_asm/Iks2DGrp.dll.asm` `0x62081D50`）：

```text
CDShow::MovieWork:
  handles = { IMediaEvent::GetEventHandle(), this->event(this+40) }
  WaitForMultipleObjects(2, handles)
  loop:
    IMediaEvent::GetEvent(vtable+32) → (eventCode, p1, p2)
    IMediaEvent::FreeEventParams(vtable+48)
    switch eventCode: 1 / 2 / 3 / 6 / 0x15 → done
  PostMessageA(hwnd, 0x4846 [18502], 1, 0)
```

* 滤镜图由 `sub_62082020`（`0x62082020`）搭：MPEG-I Stream Splitter → MPEG Video Decoder /
  MPEG Audio Decoder → Video Renderer / Default DirectSound Device（`docs/110` §3–4；
  `Iks2DGrp.dll.asm` 的 `aMpegIStreamSpl` / `aMpegAudioDecod` / `aMpegVideoDecod` /
  `aVideoRenderer` / `aDefaultDirects` 引用）。
* `eventCode = 1` 即 DirectShow 的 `EC_COMPLETE`。它属于**整个滤镜图**：所有 renderer 都完成才发；
  文件播放图里包含音频 renderer。`2/3/6/0x15` 是 user abort / error 等提前终止。
* `Load` 里 `IMediaEventEx::SetNotifyWindow(hwnd, 18502, 1)`（`0x620817F0`，伪 C 605–609）；
  `MovieWork` 的 PostMessage 就是同一个 `0x4846`。
* type 9 director 的 `0x413490`（消息 `18502` 且 `a3==1`）只把节点状态置 5；`0x404B20` 在 state 5
  弹栈（`docs/113` §A、`docs/118`）。**`sub_4132C0` 没有任何“帧数/fps 到了就结束”的计时器**；
  它只在开始时 `Load`+`Play`。`Release_impl`（`0x62081690`）在 `CDShow::Release` / 析构（弹栈后）
  才 `Stop` 并释放图，所以视频窗口在这之前一直停在 Video Renderer 的最后一帧。
* 音轨比视频长的真档：`gadat101` 0.731 s 尾奏、`gadat102` 0.265 s、`gadat100` 13.4 ms；
  旧实现「`elapsed ≥ total/fps` 立刻 finished + `MovieAudioOutput::stop`」会把尾奏腰斩。

### 1.2 音量：`Gas1.volume_a` → `sub_40C610` → `-` → `IBasicAudio::put_Volume`

`GA_chs.exe`（`reverse/ida_asm/GA_chs_window.exe.asm` 0x4133A5–0x4133C9，`sub_4132C0`）：

```asm
4133A5  mov edx, [esi+4]              ; 全局对象
4133A8  mov eax, [edx+0x308]          ; 配置块（GameData+776 = 0x308）
4133AE  mov eax, [eax+0x14]           ; BGM 音量 GasSettings::volume_a（默认 700）
4133B1  push eax
4133B2  call 0x40C610                 ; 档位 → 衰减值表
4133B7  mov ecx, [esi+4]
4133BA  add esp, 4
4133BD  neg eax                       ; ★ 取负 = put_Volume 的厘贝数
4133BF  push eax                      ; 先压第三参 a3
4133C0  call [0x4d3258]               ; CD3DFrame::IsFullScreen()（不弹栈，保留 a3）
4133C6  push eax                      ; a2 = IsFullScreen()
4133C7  mov ecx, edi                  ; this = &CDShow(this+0x10)
4133C9  call [0x4d3070]               ; CDShow::Play(this, a2, a3)
```

`CDShow::Play`（`0x62081BD0`，伪 C 711–746）：取 `this+0x2C` 的 graph 的
`QueryInterface(IID_IBasicAudio = 56A868B3-0AD4-11CE-B03A-0020AF0BA770)`，成功后
`call [vtable+0x1C]`，即 `IBasicAudio::put_Volume(a3)`（DirectShow 的 vtable 顺序：
QI/AddRef/Release + IDispatch 4 项后为 `put_Volume`），然后 `Release`。所以第三参就是音量，
不是被丢弃的返回值。

`sub_40C610`（`0x40C610`）：

```text
输入 = 0x4D3A64+8*i（i=0..5） == [4700, 3050, 2151, 1389, 879, 700]
       （每个 8 字节组的第一个 dword；第二列是 CONFIG 按钮 id 24..29）
命中 i → 返回 [0x4D3A48+4*i] = [4700, 2350, 1451, 689, 179, 0]
都不命中 → xor eax,eax → 0
```

* 这 6 档正是 BGM 的 6 个音量按钮（`0x4D3A60` 组，`docs/38` §3；另外两组 `0x4D3A90` /
  `0x4D3AC0` 才是语音/音效，末档 179 / 658）。
* 默认 BGM=700 → 表值 0 → `put_Volume(0)` = 0 dB 满幅；
  4700 → 4700 → `-47 dB`；1389 → 689 → `-6.89 dB`，**不是**直接用 `-volume_a`。
* 影片路径只读配置 `+0x14`（`GasSettings::volume_a`）；**没有读** `unknown_18/20/28`
  这些静音标志（CONFIG 的静音是停 `CDS` 波，不作用于 DirectShow 音频流）。
* `Play` 仅 `put_Volume` 一次；`Abort`/完成时 `Release_impl` 停图；**没有 `IBasicAudio` 淡入淡出**。

> 对 `docs/38` §11.3 的更正：原文引伪 C 时漏了 `neg eax`/压栈与 `IsFullScreen` 不弹栈的调用约定，
> 把 `sub_40C610` 当残留。按上面的机器码，它是影片音量映射，`put_Volume` 确实收到了它。

### 1.3 PTS：先还原 `CamouflageFile`，两轨起点相同

`CDShow::Load`（`0x620817F0`，伪 C 547–581）对 `.pak` 调 `CamouflageFile(path, 0)`；
`CamouflageFile`（`0x62081E90`，伪 C 868–942）：

* 仅当文件有只读位才执行（见 §0 的假设说明）；读最前 `min(file_size, 0x10000)` 字节；
* `v11 = buf + 0x400`（`v10 + 256 dwords`），跳过为 0 的 dword；
* `for i in 0..256: buf[i] ^= v11[i]`（前 1024 字节与 `+0x400` 起的 1024 字节 XOR），写回；
* `Release_impl` 里再 `CamouflageFile(...,1)` XOR 还原。

`_tmp/fix-movie-audio-polish/probe_pts.py` 与 `cam*.mpg`（按上述 XOR 前 1024 字节，只读原档）实测：

| 文件 | 直接 ffprobe `.pak` | CamouflageFile 解开后 ffprobe |
|---|---|---|
| gadat100 | 146 帧；v/a start 0.377378（原始首扇区是取反形态） | 146 帧；首帧 PTS 0.377378，a 首帧 PTS 0.377378 |
| gadat101 | 2371 帧；a start 0.541667，v start 0.583333；首个可显示帧 PTS 1.041667 | **2383 帧**；首帧 PTS 0.541667，a 首帧 0.541667 |
| gadat102 | 1954 帧；同上 | **1966 帧**；首帧 PTS 0.541667，a 首帧 0.541667 |

* 直接读 `.pak` 时 `gadat101/102` 首扇区是伪装态；PES 层首个视频 PES 的 PTS/DTS 是
  `52500/48750`（音频首 PES `48750`，差 3750 = 41.667 ms），但前面 11 个 picture 没有
  sequence header（`0x1a13..0x1dbf`），解码器都跳过；第一个可解 I 帧在 `0x1e31`，
  `ffprobe -show_frames` 给它 `1.041667 s`，比音频晚 0.5 s。这是**伪装没揭开**造成的假象。
* 解开后 `gadat101` 第一帧在解密首扇区（`0x2e` 起 sequence header，GOP/I 帧），
  2383 帧 = 2371 + 12；`gadat102` 同理 1966 = 1954 + 12。`gadat101` 视频
  `2383/24 = 99.291667 s`，音频 `4411008/44100 = 100.022857 s`，尾奏 0.731190 s；
  `gadat102` 视频 `1966/24 = 81.916667 s`，音频 82.181224 s，尾奏 0.264557 s；
  `gadat100` 视频 `146×1001/30000 = 4.871533 s`，音频 4.884898 s，差 13.365 ms。
* **两轨 first PTS 相等**（100: 33964/90000，101/102: 48750/90000）⇒ 不需要
  `lead_samples` 偏移，也没有丢开头。旧实现少 12 帧是 `normalize_first_sector` 把伪装的
  C 类首扇区整块丢掉；B 类整扇区取反也换成了原版 XOR（实测 146 帧、首帧白场均不变）。

---

## 2. 改了什么

### 2.1 `crates/fmt-movie/src/lib.rs`
* `normalize_first_sector`：先判明文 pack；否则若 ≥2048 字节且
  `decamouflage_first_sector` 能把首扇区变回 pack 头，就返回 XOR 后的首扇区；
  失败才落回旧的「整扇区取反 / 丢首扇区」兜底（合成夹具不回归）。
* 新增 `decamouflage_first_sector`：key 取 `+0x400` 的 1024 字节，XOR 前 1024 字节；
  只读、不改磁盘。视频/音频解码器共用，故 `gadat100/101/102` 的音频仍解出原帧数。
* 单测 `camouflaged_first_sector_is_restored_with_key_at_0x400`。

### 2.2 `crates/fmt-movie/src/player.rs`
* 新增 `video_done: bool`；`tick` 到视频末帧后不再立即 `finished`，继续 `pump_audio()`
  并按 `audio_has_finished()` 判断；新增 `pub fn finish_if_audio_drained(&mut self)`，
  让取走 PCM 的调用方在同一拍确认自然结束。
* `audio_has_finished()`：
  - `Silent / Failed / Finished / Skipped` → 已结束（静音降级，视频完即结束）；
  - `Ready / Playing` → `audio_total` 已知、`audio_clock_samples() ≥ total`、
    `audio_emitted ≥ total`、且 `pending_pcm.is_empty()`；缺一不可（尾奏不能丢）。
* 自然终止仍清 `pending`（此时必已为空），Esc `request_skip` 仍立刻清空并 `Skipped`。
* 模块/方法文档同步；`AudioState::Finished` 注释更新。

### 2.3 `apps/desktop/src/audio/movie.rs`
* 新增原版表 `BGM_LEVEL_TO_MOVIE_ATTENUATION` 与
  `pub(crate) fn movie_gain_from_bgm(volume_a: i32) -> i32`（未命中返回 0）。
* `MovieAudioOutput::start(info, gain)` 多收一个正增益（`put_Volume` 取负后的等价物）；
  `playback_thread` 用 `PlayOptions { gain, ..Default::default() }`，`channel=None`，
  不走 `runtime_amplitude`（原版影片路径不读静音标志，也不叠加 BGM 的 `-volume_a` 普通通道衰减）；
  `gain()` 访问器（测试/诊断）。`push_interleaved` 文档更新。
* 单测：`movie_gain_table_matches_original_bgm_volume_levels`、
  `movie_output_keeps_the_gain_derived_from_gas_bgm_volume`；原有 `MovieAudioOutput::start` 调用补 gain=0。

### 2.4 `apps/desktop/src/modes/title/movie.rs`
* `MovieLayer::pump_audio` 首次起播时：`gain = movie_gain_from_bgm(runtime_gain(AudioChannel::Bgm))`
  → `MovieAudioOutput::start(info, gain)`；起播一次后不变（与原版 `sub_4132C0` 只在 Play 前设一次一致）。
* `MovieLayer::tick`：`player.tick(dt)` → `pump_audio()`（把这一拍 PCM 推出去）→
  `player.finish_if_audio_drained()` → 若 finished 则 `stop_audio()`。这样自然结束仍在一拍内
  被 `is_finished()` 看到（不额外多等一帧）。
* `audio_gain()` 测试访问器。
* 测试：`movie_layer_audio_stops_when_movie_finishes_naturally` 改写为
  4.875 s（视频末帧已过、音轨尾奏未完）→ 未 finished / Playing / 输出线程仍活 / 帧索引 145；
  4.885 s → Finished。新增 `movie_layer_audio_gain_comes_from_gas_bgm_volume_table`。

### 2.5 `apps/desktop/src/modes/adv/movie_scene.rs`
* 只改文档/测试注释与预期：整条流播完才回 ADV；`tick(10_000)` 后同一拍已 finished。
  测试 `real_gadat100_plays_by_frame_rate_and_finishes_at_duration` 等原断言保留，注释更新。

### 2.6 测试文件
* `crates/fmt-movie/tests/movie_audio.rs`：表/注释帧数改 2383 / 1966；尾奏断言扩到
  4.875 s / 4.884 s / 4.885 s 三点；新增（`#[ignore]`，release 手工跑）
  `real_gadat101_player_holds_last_frame_through_audio_tail`：全片 2383 帧解完，
  99.292 s 视频末帧保持、99.950 s 尾奏 PCM 全部发出、100.022 s 仍不结束、
  100.023 s 结束且累计取走 4,411,008 单声道帧（尾奏一个不少）。
* `crates/fmt-movie/tests/player.rs`：`gadat100` 自然播完的纯 `MoviePlayer` 断言改为
  「视频/音频到末但 PCM 未取 → 未 finished；取走后 `tick(0)` → finished」。
* `crates/fmt-movie/tests/real_movie.rs`：
  `real_gadat102_decamouflaged_first_gop_geometry_fps_and_fade_in`（原 C 类测试重写）：
  解 13 帧，首帧纯黑（<1），第 12 帧 >20，亮度单调不减，几何 640×480 / fps 24/1；
  `measure_full_decode_speed_of_gadat102` 预期 1954 → **1966**。
* 未改 `behavior_evidence` 账本（音频/影片相关行为未增删；仍 21/21）。

---

## 3. 测试结果（本机实际输出）

### 3.1 全量

```text
cargo test -p fmt-movie
  unittests src\lib.rs          20 passed; 0 failed; 0 ignored
  tests\movie_audio.rs           5 passed; 0 failed; 1 ignored (real_gadat101_player_holds_last_frame_through_audio_tail)
  tests\player.rs                3 passed; 0 failed; 0 ignored
  tests\real_movie.rs            3 passed; 0 failed; 1 ignored (measure_full_decode_speed_of_gadat102)
  Doc-tests fmt_movie            1 passed; 0 failed
```

```text
cargo test -p desktop --bin desktop
  1283 passed; 0 failed; 7 ignored  （最终全量；并行代理 fix-history-restore 的 backlog 改动已合入）
  （中途一轮曾见 1 failed：modes::adv::load_backlog_restore_tests::real_large_saves_restore_backlog_ring_and_open_shows_saved_history
   来自并行代理 fix-history-restore 正在改的 fmt-save/backlog 路径；本任务未碰这些文件，
   其完成后最终全量已全绿。本任务相关 3 个先前受结束判定影响的测试——title LOGO、Album Movie、
   adv movie branch——也已全部通过。）
cargo test -p desktop --test behavior_evidence
  21 passed; 0 failed
```

### 3.2 `#[ignore]` 真档（release 手工跑）

```text
cargo test -p fmt-movie --release --test movie_audio -- --ignored --nocapture
  test real_gadat101_player_holds_last_frame_through_audio_tail ... ok
  finished in 24.11s

cargo test -p fmt-movie --release --test real_movie -- --ignored --nocapture
  gadat102: 1966 frames, first=Some(72.8261ms), total=18.045244s, avg=9.2 ms/frame,
            stats=MovieStats { video_packets: 29561, audio_packets: 1948, discarded_bytes: 0, concealed: 0, skipped: 0 }
  test measure_full_decode_speed_of_gadat102 ... ok
  finished in 18.05s
```

### 3.3 新/扩展测试名

| 层 | 测试 | 断言要点 |
|---|---|---|
| fmt-movie unit | `camouflaged_first_sector_is_restored_with_key_at_0x400` | XOR 前 1024 回明文、后 1024 不动、垃圾仍 Err |
| fmt-movie real | `real_gadat102_decamouflaged_first_gop_geometry_fps_and_fade_in` | 解开伪装后首个 GOP 12 帧淡入；首帧 0、第 12 帧 >20、单调 |
| fmt-movie real（ignored/release） | `real_gadat101_player_holds_last_frame_through_audio_tail` | 2383 帧 / 4411008 采样 / 99.292–100.023 s 尾奏保持末帧 |
| fmt-movie real | `movie_player_audio_caps_at_total_and_stops_on_natural_finish` | 4.875/4.884 s 不结束、4.885 s 结束（gadat100 尾奏 13 ms） |
| desktop unit | `movie_gain_table_matches_original_bgm_volume_levels` | 样表逐项、700→0、未知→0、dB 幅度 |
| desktop unit | `movie_output_keeps_the_gain_derived_from_gas_bgm_volume` | `start(info, gain)` 保存 689 |
| desktop unit | `movie_layer_audio_stops_when_movie_finishes_naturally` | 4.875 s 不结束 / 输出线程仍活 / 帧 145；4.885 s Finished |
| desktop unit | `movie_layer_audio_gain_comes_from_gas_bgm_volume_table` | `Gas1.volume_a` 700→0、4700→4700、1389→689；未知标志不参与 |

---

## 4. 变异验证

用 `_tmp/fix-movie-audio-polish/ckpt/` 备份改动文件，逐个变异、跑、恢复（恢复后 touch 重编译），
确认失败点都有新断言兜住：

| # | 变异 | 结果（FAILED 的断言） |
|---|---|---|
| M1 | `player.rs` 两处 `video_done && self.audio_has_finished()` 改成只看 `video_done`（恢复旧「视频到点就停」） | `movie_player_audio_caps_at_total_and_stops_on_natural_finish` FAILED：`尾奏期间仍在 Playing`，left=Finished，right=Playing（4.875 s 就提前结束） |
| M2 | `movie_gain_from_bgm` 直接 `-volume_a`（不查原版表） | `movie_gain_table_matches_original_bgm_volume_levels` FAILED：`输入 4700` left=-4700 right=4700；`movie_layer_audio_gain_comes_from_gas_bgm_volume_table` FAILED：`volume_a=700 → put_Volume(0)` left=Some(-700) right=Some(0) |
| M3 | `normalize_first_sector` 的伪装分支加 `false &&`（等同旧实现不还原伪装首扇区） | 单测 `camouflaged_first_sector_is_restored_with_key_at_0x400` FAILED（返回空缓冲，切 `[..1024]` 越界）；真档 `real_gadat102_decamouflaged_first_gop_geometry_fps_and_fade_in` FAILED：`解开伪装后第一帧是黑场淡入起点`，实际 34.58（回到旧首帧） |

M1 的日志：`_tmp/fix-movie-audio-polish/mut_m1_tail.log`；
M2：`mut_m2_volume_pure.log`、`mut_m2_volume_wiring.log`；
M3：`mut_m3_camo_unit.log`、`mut_m3_camo_real102.log`。
恢复后重跑对应测试均 ok（见 §3 最终全量复跑记录）。

---

## 5. 没做什么 / 已知边界

1. **真声卡出声未验**：铁律禁止启动 `desktop.exe`/游戏进程，本轮没有真人听感/设备回读验证。
   `MovieAudioOutput` 的线程、队列、gain 传递在 `cfg(test)` 的 NullSink 路径验证。
2. **输出后端仅 Windows waveOut**；非 Windows 仍静音（与上轮、原 BGM/SE 一致）。
3. **设备侧 drain 未精确握手**：自然结束用「墙钟音频总长 + PCM 全部发出/取走」模拟整图
   `EC_COMPLETE`；随后 `MovieAudioOutput::stop` 做 `waveOutReset`。正常 16 ms 帧循环下尾奏
   在时钟到总长前已全部交给 waveOut，但极端调度抖动/设备延迟下最后不足一个设备缓冲的
   在飞样本可能被 reset 截掉（无法在无设备测试中量化）。没有做 DirectShow 级别的事件回读。
4. **无淡入/淡出**：原版影片只 `put_Volume` 一次；未加「更好听」的淡入淡出。
5. **未读静音标志**：原版影片路径只读 BGM 档位；`Gas1.unknown_18`（仓库现有静音映射）不影响影片。
6. **CamouflageFile 只覆盖真档用到的形态**：key 固定从 `+0x400` 取（原版会从 `+0x400` 起向后找
   第一个非零 dword，且最多读 64 KiB）；`gadat100/101/102` 的 `+0x400` dword 非零且 XOR 后
   是合法 pack 头，已验。`gadat110` 等明文 A 类仍原样；其它未逐个全 30 档验帧数。
7. **不是所有旧文档都重写了**：`docs/110` 的「C 类首扇区丢弃 / 1954、2371 帧」与 `docs/38` §11.3
   的「`sub_40C610` 返回值丢弃」已被本文件更正；本轮写入范围只到本文件，`docs/119` 末尾追加
   一条指向本文件的补记。
8. 没有 commit / push；临时/日志全部在 `_tmp/fix-movie-audio-polish/`。
