//! 「等待点击」的 ▼ 闪烁三角（`docs/57-ADV等待点击闪烁.md`）。
//!
//! # 它是什么
//!
//! 打字机放完、当前行还没被玩家点掉时，画面右下角那个**会呼吸的黄色 ▼**。
//! 资源是 `pacsr.tan`（普通对话，`Adv.tbl` id 0/4）与 `patcsr.tan`（旁白，id 10/14），
//! 两者都是 **10 帧 PNG、15×7 像素**的 TAN 动画（`docs/57` §2）。
//!
//! # 节奏（`docs/57` §3，全部来自资源字节 + 机器码）
//!
//! ```text
//! 序列块（pacsr.tan 文件 0x54）：16 项
//!   条目 0 = {帧号 0, 150 ms}   ← 首帧前等待
//!   条目 1..15 = {1,50}{2,50}{3,50}{4,50}{5,50}{6,50}{7,50}{8,50}
//!                {7,50}{6,50}{5,50}{4,50}{3,50}{2,50}{1,50}
//! ```
//!
//! **往复（ping-pong）不是代码，是数据**：帧号序列本身 `1→8→1` 折返，
//! 一个来回 `150 + 15×50 = 900 ms`，`attr` 那一位不清就一直循环（§3.3）。
//! 我们**不自己算** `frame ± 1` —— 换帧只照时间轴走，实现 [crate::fmt_tan] 里那一份。
//!
//! # 为什么不是「静态画一张」
//!
//! 之前 ADV 侧只把 `pacsr.tan` 当成 A/B 组的第 4 个静态槽（`ui_buttons::PAGE_CURSOR_SLOTS`），
//! 而 `ButtonSet::load` 会把所有 `.tan` 归入 `skipped`（那种加载路径只认 `T32 ` 头），
//! 于是**一帧都没画出来**。即便画出来，`.tan` 的第 0 帧也只是「还没开始闪」的空帧。
//! 所以这里走 TAN 播放器：按 `dt` 推进时间轴，每帧换一张贴图。
//!
//! # 位置（`docs/57` §4.1，机器码 `0x00424C4A`）
//!
//! ```text
//! 00424C4A  mov  eax, [ebp+0x2658]   ; 当前行号（= 打字机的当前行）
//! 00424C50  lea  ecx, [eax+eax*2]    ; ×3
//! 00424C53  lea  edx, [ecx*8+0x64]   ; y = 24*行号 + 100
//! 00424C61  push 0x13a              ; x = 314
//! 00424C68  call 0x402370            ; Move(▼, x, y, 1)
//! ```
//!
//! 也就是说：**`.tan` 头里的 `pos=(593,460)` 只是初值，进入等待态时会被按行号重写**
//! （`docs/57` §4.1 末尾）。所以 [`wait_cursor_pos`] 用行号算坐标，不读头部。

use std::collections::{BTreeMap, BTreeSet};

use fmt_tan::TanAnim;
use rt_gfx::{Renderer, TextureId};

use crate::assets_source::Assets;

/// `.tan` 的一帧：已上传的贴图句柄 + 这一帧的像素尺寸。
pub(crate) type TanFrame = fmt_tan::TanFrame<TextureId>;

/// `▼` 的 x（机器码 `0x00424C61` 的立即数 `0x13A`）。
pub(crate) const WAIT_CURSOR_X: i32 = 0x13A;

/// 第 0 行的 y（机器码 `0x00424C53` 的立即数 `0x64`）。
pub(crate) const WAIT_CURSOR_Y0: i32 = 0x64;

/// 行距（机器码 `0x00424C50` 的 `lea ecx,[eax+eax*2]` 再 `lea edx,[ecx*8+…]` ⇒ ×24）。
pub(crate) const WAIT_CURSOR_LINE_STEP: i32 = 0x18;

/// 第 `line` 行时 `▼` 左上角的屏幕坐标（`docs/57` §4.1）。
///
/// `line` 是**打字机的当前行号**（原版 `[adv+0x2658]`，也就是 `this+0x2614` 那组
/// 17 行文本对象的下标，见 [`super::AdvScene::page_cursor_line`]）。
///
/// 越界（行号异常大）时用饱和乘加，得到一个大 y 而不是回绕成负数 ——
/// 原版是按行号直接算地址，我们不复制它的越界行为，只保证「不 panic、不画到屏幕上方」。
pub(crate) fn wait_cursor_pos(line: usize) -> (f32, f32) {
    let line = i32::try_from(line).unwrap_or(i32::MAX / WAIT_CURSOR_LINE_STEP);
    (
        WAIT_CURSOR_X as f32,
        WAIT_CURSOR_Y0.saturating_add(WAIT_CURSOR_LINE_STEP.saturating_mul(line)) as f32,
    )
}

/// ★ **普通台词**（`@1(`）的 `▼` 坐标：**固定，不随行号移动**。
///
/// # 为什么两套版式的坐标不同
///
/// 原版的 `▼` 定位分成两条互斥的路径，可达性在汇编里是确定的
/// （`docs/57` §7.7.1）：
///
/// ```text
/// 00424A4B  cmp  al, bl          ; al = ([adv+0x2598] != 0) ? 1 : 0
/// 00424A53  je   0x424b60        ; al==0（旁白）→ 0x424B60 → 0x424C1D
/// 00424A5B  ja   0x424b16        ; al!=0（普通台词）→ 0x424B16
/// ```
///
/// - `0x424C1D` 那段算完 `attr[0]` 之后**接着 `Move`** 到
///   `(314, 24*行号 + 100)` —— 旁白每行都移动。
/// - `0x424B16` 那段开头与 `0x424C1D` **逐字节相同**（都 Show `▼`），
///   但结尾是 `mov [adv+0x134],3` + `ret` —— **不 Move**。
///
/// 所以普通台词的 `▼` 停在 **`.tan` 头里写的位置**，而旁白的头位置
/// （`patcsr.tan` 是 `(1,0)`）永远看不到、被逐行 `Move` 覆盖。
/// 两个资源头部位置的差异正是这么来的，不是随手写的：
/// `pacsr.tan` 的 `(593,460)` 恰好在台词三行（`y=384/408/432`）下方。
///
/// 参数 `header` 是 `.tan` 文件头里的 `(x, y)`（[`fmt_tan::Tan::pos`]）。
pub(crate) fn talk_cursor_pos(header: (i32, i32)) -> (f32, f32) {
    (header.0 as f32, header.1 as f32)
}

/// `▼` 坐标的**路由**：旁白逐行移动、普通台词固定。抽成纯函数是为了可测。
///
/// `narration` = 当前是不是 `@0(` 版式；`header` = 这张 `.tan` 的头位置。
/// `header` 为 `None`（资源没加载成功）时退回逐行公式 —— 至少画在屏幕内。
pub(crate) fn cursor_pos(
    narration: bool,
    line: usize,
    header: Option<(i32, i32)>,
) -> (f32, f32) {
    match (narration, header) {
        (false, Some(h)) => talk_cursor_pos(h),
        _ => wait_cursor_pos(line),
    }
}

/// 「等待点击」光标的状态。
///
/// 只做三件事：**懒加载**（第一次要显示时读容器 + 上传）、**推进时间轴**、
/// **报出当前该画哪一帧**。判据（何时该显示）在
/// [`super::AdvScene::show_page_cursor`]，不在这里复制一份。
#[derive(Default)]
pub(crate) struct PageCursor {
    /// 已加载的动画，按资源名分组（普通对话 1 张、旁白 1 张，最多 2 张）。
    loaded: BTreeMap<String, TanAnim<TanFrame>>,
    /// 每张资源的 `.tan` 头部坐标 `(x, y)`。
    ///
    /// **普通台词的 `▼` 就用这个值**（原版不 Move，见 [`talk_cursor_pos`]）；
    /// 旁白虽然也存着，但每次都被 [`wait_cursor_pos`] 算出的坐标覆盖。
    header_pos: BTreeMap<String, (i32, i32)>,
    /// 加载失败的资源名 —— 记下来，避免每帧重读容器再失败一次。
    failed: BTreeSet<String>,
    /// 上一帧是否在闪（= 上一帧 `show_page_cursor()` 为真且动画已加载）。
    blinking: bool,
}

impl PageCursor {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 有没有任何一个 ▼ 动画加载成功。
    pub(crate) fn is_loaded(&self) -> bool {
        !self.loaded.is_empty()
    }

    /// 上一帧是否真在闪。`busy()` 用它保持帧循环（不保活 ⇒ 动画停在某一帧）。
    pub(crate) fn blinking(&self) -> bool {
        self.blinking
    }

    /// 这一帧真的把 ▼ 画上去了 —— 记下「在闪」，让 `busy()` 保活下一帧。
    ///
    /// # 为什么不能只靠 [`Self::tick`] 置这个标志
    ///
    /// 一帧的顺序是 `tick()` → `sprites()` → `busy()`。动画是在 `sprites()` 里
    /// **懒加载**的，所以「刚加载成功」的那一帧 `tick()` 还不知道有动画
    /// （它看到的是 `is_loaded() == false`）。若 `busy()` 此时报 `false`，
    /// 帧循环立刻进 Wait ⇒ 画面永远停在**第 0 帧**（全透明占位帧）——
    /// 也就是「又变成不闪了」，而且比原来更糟：连静态图都没有。
    ///
    /// 所以由画的那一边把「我画了」回报给状态机，与 `effects`/`rat_layer`
    /// 「谁推进谁负责保活」的分工一致。
    pub(crate) fn mark_shown(&mut self) {
        self.blinking = self.loaded.values().any(|a| !a.finished());
    }

    /// 确保 `name` 这张 `.tan` 已加载。
    ///
    /// 返回 `true` = 现在可以取当前帧了。
    ///
    /// # 为什么按名字缓存
    ///
    /// 普通对话与旁白是**两张不同的资源**（`pacsr.tan` / `patcsr.tan`），
    /// 来回切换时不重读容器、不重传 10 张贴图（`rt-gfx` 只增不删）。
    /// 每张 10 帧 × 15×7 ≈ 4 KB 显存，两张也就 8 KB。
    pub(crate) fn ensure(&mut self, assets: &Assets, renderer: &mut Renderer, name: &str) -> bool {
        if self.loaded.contains_key(name) {
            return true;
        }
        if self.failed.contains(name) {
            return false;
        }
        match load_one(assets, renderer, name) {
            Some((anim, pos)) => {
                self.loaded.insert(name.to_owned(), anim);
                self.header_pos.insert(name.to_owned(), pos);
                true
            }
            None => {
                println!("  ▼ 等待点击光标：{name} 加载失败 → 不画（剧情照常）");
                self.failed.insert(name.to_owned());
                false
            }
        }
    }

    /// 推进时间轴。
    ///
    /// # 隐藏不冻结（docs/290 移植核对，纠正旧推论）
    ///
    /// 原版 `CGMan::UpdateObjects` 遍历对象列表无可见性过滤，TAN 的
    /// `sub_6209A290` 只查 bit17 不查隐藏位；`Show(0)` 只改隐藏位，
    /// 真正渲染时才查。旧注释「没 Show 就不走」不成立。所以已加载的
    /// 播放器无条件推进，`visible` 只决定绘制与 `busy()` 保活。
    /// （帧循环本身睡着时 tick 不被调用，那段相位仍不走 —— 见 docs/290 残余项。）
    pub(crate) fn tick(&mut self, dt_ms: u32, visible: bool) {
        for anim in self.loaded.values_mut() {
            anim.advance(dt_ms);
        }
        // bit19 播完停末格后不再保活（GPT 审计 2026-12-29）。
        self.blinking = visible && self.loaded.values().any(|a| !a.finished());
    }

    /// 这张 `▼` 资源的 `.tan` 头部坐标（普通台词用它做固定位置）。
    pub(crate) fn header_pos(&self, name: &str) -> Option<(i32, i32)> {
        self.header_pos.get(name).copied()
    }

    /// 当前该画的那一帧；没加载 / 时间轴坏了给 `None`。
    pub(crate) fn current(&self, name: &str) -> Option<&TanFrame> {
        self.loaded.get(name).and_then(|a| a.current_frame())
    }

    /// 当前帧号（断言用：真实 `pacsr.tan` 的帧序列就靠它观察）。
    #[cfg(test)]
    pub(crate) fn current_frame_index(&self, name: &str) -> Option<usize> {
        self.loaded.get(name).and_then(|a| a.current_frame_index())
    }

    /// 交出并清空全部 `.tan` 帧句柄（`\Exit(5)` 重置旧 ADV 节点 / `release_gpu` 用）。
    ///
    /// docs/163：每帧是一次 `upload_cached("名字#tan{帧号}")` = 一份引用；这里逐帧交出，
    /// 调用方对每个 id `free_texture` **一次**。清空后 `ensure` 会按需重新懒加载（命中常驻缓存）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out = Vec::new();
        for (_, anim) in std::mem::take(&mut self.loaded) {
            out.extend(anim.frames().iter().map(|frame| frame.id));
        }
        self.header_pos.clear();
        self.failed.clear();
        self.blinking = false;
        out
    }
}

/// 从容器里读一张 `.tan`，把每一帧解成 `Surface` 上传，再拼成播放器。
///
/// 返回 `None` = 读不到 / 不是 `TAN ` / 某帧解不开。**不 panic**：
/// ▼ 属于提示层，缺了只是不闪，剧情照常推进。
fn load_one(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Option<(TanAnim<TanFrame>, (i32, i32))> {
    if !name.to_ascii_lowercase().ends_with(".tan") {
        return None;
    }
    let bytes = assets.read_path(name).ok()?;
    let tan = fmt_tan::Tan::parse(&bytes).ok()?;
    // docs/163：没有帧或没有时间轴时 `TanAnim::new` 会返回 `None`；先判空，别白 acquire 一批帧引用。
    if tan.frames.is_empty() || tan.steps.is_empty() {
        return None;
    }
    let mut frames: Vec<TanFrame> = Vec::with_capacity(tan.frames.len());
    for (index, slice) in tan.frames.iter().enumerate() {
        let Some(surf) = fmt_image::Surface::decode(slice).ok() else {
            // docs/163：半途解码失败 —— 已 acquire 的帧引用要还回去，不能把半张帧表丢掉。
            for frame in &frames {
                renderer.free_texture(frame.id);
            }
            return None;
        };
        // docs/163：每帧一个带帧号的稳定 key（与 title 的 `.tan` 帧表同一套 key），走常驻缓存；
        // 重置后重建 `PageCursor` 再次懒加载时直接命中同一批 TextureId、零重传。
        let key = crate::tex_cache::tan_frame_gpu_key(name, index);
        let id = renderer.upload_cached(&key, &surf);
        frames.push(TanFrame {
            id,
            size: (surf.width, surf.height),
            // 按帧 additive：外头 bit1 ∪ 该帧内嵌帧头混合位（docs/290）。
            additive: tan.flags & 0x2 != 0
                || fmt_image::Header::parse(slice)
                    .map(|h| h.is_additive())
                    .unwrap_or(false),
        });
    }
    // flags 交给播放器管 bit19；additive 已按帧存进 TanFrame（docs/290）。
    TanAnim::with_flags(frames, tan.steps, tan.flags).map(|anim| (anim, tan.pos))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 位置公式必须逐字对上机器码（`docs/57` §4.1）：
    /// `x = 0x13A`、`y = 24*行号 + 0x64`。
    #[test]
    fn position_matches_the_machine_code() {
        assert_eq!(WAIT_CURSOR_X, 314);
        assert_eq!(WAIT_CURSOR_Y0, 100);
        assert_eq!(WAIT_CURSOR_LINE_STEP, 24);
        assert_eq!(wait_cursor_pos(0), (314.0, 100.0));
        assert_eq!(wait_cursor_pos(1), (314.0, 124.0));
        assert_eq!(wait_cursor_pos(2), (314.0, 148.0));
        // 旁白版式最后一行（17 行，下标 16）落在 y = 484
        assert_eq!(wait_cursor_pos(16), (314.0, 484.0));
        // 行号异常也不许 panic / 回绕成负数（饱和乘加，结果仍是有限大数）
        let (x, y) = wait_cursor_pos(usize::MAX);
        assert_eq!(x, 314.0);
        assert!(y.is_finite() && y >= 484.0, "异常行号应当饱和而不是回绕：{y}");
    }

    /// ★ 两套版式的 `▼` 坐标**不同**：旁白逐行移动、普通台词固定。
    ///
    /// 这是玩家报告的「闪烁图标怪怪的 / 是不是有两种坐标」的回归测试。
    /// 机器码依据（`docs/57` §7.7.1）：
    /// - 旁白：`0x424C1D` 段结尾 `Move(314, 24*行号+100)`
    /// - 普通台词：`0x424B16` 段只 Show 不 Move ⇒ 停在 `.tan` 头位置
    #[test]
    fn talk_cursor_is_fixed_at_the_header_while_narration_moves_per_line() {
        // 普通台词：`pacsr.tan` 头里的真值（`docs/57` §2 实测），任何行号都不变
        let header = (593, 460);
        assert_eq!(talk_cursor_pos(header), (593.0, 460.0));
        // 关键：普通台词的坐标函数**根本不接受行号**，所以三行全在同一处。
        // 如果哪天有人把它改成「行号 → 坐标」，编译期就会红（少一个实参）。
        assert_eq!(talk_cursor_pos((593, 460)), talk_cursor_pos((593, 460)));

        // 旁白：同样的行号会给出**完全不同**的坐标
        assert_eq!(wait_cursor_pos(0), (314.0, 100.0));
        assert_eq!(wait_cursor_pos(16), (314.0, 484.0));

        // 两套坐标必须真的不同 —— 否则「分两套」这件事就没意义了
        assert_ne!(
            talk_cursor_pos(header),
            wait_cursor_pos(0),
            "普通台词与旁白的 ▼ 必须落在不同位置"
        );
    }

    /// ★ 路由测试：同样的 `line` 与 `header`，两种版式必须给出**不同**坐标。
    ///
    /// 这条是变异测试的靶子 —— 把 [`cursor_pos`] 里的 `narration` 判断写反、
    /// 或让普通台词也走 `wait_cursor_pos`，它就会红。
    #[test]
    fn routing_sends_talk_to_header_and_narration_to_formula() {
        let header = (593, 460);
        // 普通台词：不论行号多少，永远是头位置
        for line in 0..3 {
            assert_eq!(
                cursor_pos(false, line, Some(header)),
                (593.0, 460.0),
                "普通台词第 {line} 行应固定在头位置"
            );
        }
        // 旁白：随行号移动，且**不**用头位置
        assert_eq!(cursor_pos(true, 0, Some(header)), (314.0, 100.0));
        assert_eq!(cursor_pos(true, 7, Some(header)), (314.0, 268.0));
        assert_ne!(cursor_pos(true, 0, Some(header)), (593.0, 460.0));

        // 头位置缺失时退回逐行公式（普通台词也不 panic、不画到屏幕外）
        assert_eq!(cursor_pos(false, 2, None), (314.0, 148.0));
    }

    /// 真 `pacsr.tan` / `patcsr.tan` 的头部坐标：两者**本来就不同**，
    /// 这正是「普通台词用头位置、旁白用公式」能成立的前提。
    #[test]
    fn real_tan_headers_differ_which_is_why_two_paths_exist() {
        let pacsr = fmt_tan::Tan::parse(&real_tan("pacsr.tan").expect("pacsr.tan 可读"))
            .expect("pacsr.tan 可解析")
            .pos;
        let patcsr = fmt_tan::Tan::parse(&real_tan("patcsr.tan").expect("patcsr.tan 可读"))
            .expect("patcsr.tan 可解析")
            .pos;
        // 普通台词（A 组）用 pacsr.tan
        assert_eq!(pacsr, (593, 460), "pacsr.tan 头位置");
        // 旁白（B 组）用 patcsr.tan —— (1,0) 只是占位，永远被逐行 Move 覆盖
        assert_eq!(patcsr, (1, 0), "patcsr.tan 头位置");
        assert_ne!(pacsr, patcsr);
    }

    /// 没加载时 `blinking()` 恒 `false`：`busy()` 不能因为「可能会闪」而空转。
    #[test]
    fn no_animation_means_not_blinking() {
        let mut cursor = PageCursor::new();
        assert!(!cursor.is_loaded());
        cursor.tick(16, true);
        assert!(!cursor.blinking(), "没有动画就谈不上闪");
        assert!(cursor.current("pacsr.tan").is_none());
        assert!(cursor.current_frame_index("pacsr.tan").is_none());
    }

    // ------------------------------------------------------------------
    // 真 `pacsr.tan` 字节：节奏与时长的**唯一证据**（不写死数字绕过解析）
    // ------------------------------------------------------------------

    /// 读真容器里的 `pacsr.tan` 原始字节。
    ///
    /// 资源目录不可用时返回 `None` —— 与 `bg.rs` / `face.rs` 的 `real_assets()`
    /// 同一个降级约定（CI 无游戏数据时不假绿：断言在下面，跑不到就跳过）。
    fn real_tan(name: &str) -> Option<Vec<u8>> {
        let assets = Assets::open_default().ok()?;
        assets.read_path(name).ok()
    }

    /// 真 `pacsr.tan`：10 帧、16 项时间轴、单帧 50 ms、首帧前 150 ms。
    ///
    /// 期望值全部**从字节解析出来再断言**（`fmt_tan::Tan::parse`），
    /// 不是从文档抄一串常量 —— 解析器改了、资源变了都会红。
    #[test]
    fn real_pacsr_tan_has_the_documented_timeline() {
        let Some(bytes) = real_tan("pacsr.tan") else {
            println!("跳过：找不到 pacsr.tan 所在的数据目录");
            return;
        };
        let tan = fmt_tan::Tan::parse(&bytes).expect("真 pacsr.tan 必须能解析");

        assert_eq!(tan.frames.len(), 10, "pacsr.tan 是 10 帧");
        assert_eq!(tan.size, (15, 7), "15×7 的 ▼");
        // 头部值（`docs/57` §5.1）：priority 0x1910，坐标 (593,460)。
        // 坐标只是**初值**，等待态会被按行号重写（§4.1）—— 但 priority 是绘制层序的唯一来源。
        assert_eq!(tan.priority, 0x1910, "priority 6416");
        assert_eq!(tan.pos, (593, 460), "头里的初始坐标");
        assert_eq!(tan.steps.len(), 16, "16 项：1 个首帧等待 + 15 帧往复");
        assert_eq!(tan.initial_wait_ms(), 150, "首帧前等待 0x96 = 150 ms");
        assert_eq!(
            tan.steps[1..].iter().map(|&(_, d)| d).collect::<Vec<_>>(),
            vec![50u32; 15],
            "15 个真实帧各 50 ms（0x32）"
        );
        assert_eq!(tan.cycle_ms(), 900, "150 + 15×50 = 900 ms 一循环");
        assert_eq!(
            tan.frame_numbers().collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1],
            "帧号序列本身就是往复 1→8→1（条目 0 是首帧前等待的空帧 0）"
        );
    }

    /// 真 `pacsr.tan` 的像素：10 帧都是 15×7、**从帧 0 到帧 8 逐帧变淡**、帧 9 全透明。
    ///
    /// 这条把「▼ 是渐变呼吸」钉在**真实像素**上：
    /// 每帧 63 个像素有墨迹（15×7 的三角形），alpha 总量严格递减 —— 这就是
    /// `docs/57` §2 那句「逐帧变淡」的量化版本。帧 9 是收尾用的全透明帧（56 字节）。
    #[test]
    fn real_pacsr_tan_frames_fade_out_frame_by_frame() {
        let Some(bytes) = real_tan("pacsr.tan") else {
            println!("跳过：找不到 pacsr.tan 所在的数据目录");
            return;
        };
        let tan = fmt_tan::Tan::parse(&bytes).expect("真 pacsr.tan 必须能解析");
        let mut lit = Vec::new();
        let mut alpha = Vec::new();
        for (i, slice) in tan.frames.iter().enumerate() {
            let surf = fmt_image::Surface::decode(slice)
                .unwrap_or_else(|e| panic!("pacsr.tan 第 {i} 帧解不开：{e}"));
            assert_eq!((surf.width, surf.height), (15, 7), "第 {i} 帧尺寸");
            lit.push(surf.pixels.chunks_exact(4).filter(|p| p[3] > 0).count());
            alpha.push(
                surf.pixels
                    .chunks_exact(4)
                    .map(|p| u64::from(p[3]))
                    .sum::<u64>(),
            );
        }
        assert_eq!(lit.len(), 10, "10 帧");
        for (i, &n) in lit.iter().take(9).enumerate() {
            assert_eq!(n, 63, "第 {i} 帧应当是同一个 ▼ 的 63 个像素（实际 {n}）");
        }
        assert_eq!(lit[9], 0, "第 9 帧是全透明收尾帧");
        assert_eq!(alpha[9], 0);
        for i in 1..9 {
            assert!(
                alpha[i] < alpha[i - 1],
                "帧 {i} 必须比帧 {} 更淡（{alpha:?}）",
                i - 1
            );
        }
    }

    /// **900 ms 内走完一次 `1→8→1`**：用真 `pacsr.tan` 的时间轴，逐 50 ms 喂。
    ///
    /// 这条是本次改动的核心断言：
    /// * 帧号序列必须是 `0,0,0,1,2,…,8,7,…,1` —— **单向循环**（`…8,9,…`）会红；
    /// * 采样点个数由 900 ms / 50 ms 决定 —— **50 ms 被改成别的值**会红。
    #[test]
    fn real_pacsr_tan_blinks_one_full_ping_pong_in_900ms() {
        let Some(bytes) = real_tan("pacsr.tan") else {
            println!("跳过：找不到 pacsr.tan 所在的数据目录");
            return;
        };
        let tan = fmt_tan::Tan::parse(&bytes).expect("真 pacsr.tan 必须能解析");
        // 帧内容用「帧号」本身，让断言直接读帧号。
        let frames: Vec<usize> = (0..tan.frames.len()).collect();
        let mut anim = TanAnim::new(frames, tan.steps.clone()).expect("非空时间轴");

        let mut seen = Vec::new();
        let mut elapsed = 0u32;
        while elapsed < 900 {
            anim.advance(50);
            elapsed += 50;
            seen.push(anim.current_frame_index().expect("时间轴不该失效"));
        }
        assert_eq!(elapsed, 900, "一个循环 900 ms");
        assert_eq!(
            seen,
            vec![0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1],
            "900 ms 内必须走完 1..8..1 的完整往复"
        );

        // 静止保护：不再喂时间就不换帧
        let frozen = seen.last().copied();
        for _ in 0..10 {
            anim.advance(0);
        }
        assert_eq!(anim.current_frame_index(), frozen, "dt=0 不许换帧");
    }

    /// **普通对话与旁白用的是两张不同资源，但节奏完全相同**。
    ///
    /// A 组（`@1(` 对白）→ `Adv.tbl` id 0/4 = `pacsr.tan`；
    /// B 组（`@0(` 旁白）→ id 10/14 = `patcsr.tan`（`docs/57` §5.1 / §5.3）。
    ///
    /// 两者头部只差初始坐标（`pacsr=(593,460)`、`patcsr=(1,0)`，进等待态都会被按行号重写），
    /// 帧数 / 尺寸 / priority / 时长表 / 帧号序列**逐项相同**。
    /// 这条证明「旁白也会闪」，而且闪的是同一段节奏。
    #[test]
    fn both_dialogue_and_narration_cursors_share_the_same_rhythm() {
        let Some(pac) = real_tan("pacsr.tan") else {
            println!("跳过：找不到 pacsr.tan 所在的数据目录");
            return;
        };
        let Some(pat) = real_tan("patcsr.tan") else {
            println!("跳过：找不到 patcsr.tan 所在的数据目录");
            return;
        };
        let pac = fmt_tan::Tan::parse(&pac).expect("pacsr.tan 必须能解析");
        let pat = fmt_tan::Tan::parse(&pat).expect("patcsr.tan 必须能解析");

        assert_eq!(pac.steps, pat.steps, "两张 ▼ 的时长表/帧号序列必须一致");
        assert_eq!(pac.frames.len(), pat.frames.len());
        assert_eq!(pac.size, pat.size);
        assert_eq!(pac.priority, pat.priority);
        // 只有初始坐标不同（进等待态都按行号重算，见 `wait_cursor_pos`）
        assert_eq!(pac.pos, (593, 460));
        assert_eq!(pat.pos, (1, 0));

        // 旁白那张单独再走一遍 900 ms，序列必须同样是 1..8..1
        let mut anim = TanAnim::new(
            (0..pat.frames.len()).collect::<Vec<_>>(),
            pat.steps.clone(),
        )
        .expect("非空时间轴");
        let mut seen = Vec::new();
        for _ in 0..18 {
            anim.advance(50);
            seen.push(anim.current_frame_index().expect("时间轴不该失效"));
        }
        assert_eq!(
            seen,
            vec![0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1],
            "旁白的 ▼ 也必须走完 1..8..1"
        );
    }
}
