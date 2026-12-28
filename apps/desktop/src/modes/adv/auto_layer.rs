//! `Auto` 按钮的 `l` 动画层（`.tan`，`pabtn03l.tan` / `pabtn13l.tan`）。
//!
//! # 它是什么（机器码）
//!
//! 原版按钮栏的**每个槽位有四个**图元槽（`docs/93-BC组按钮显示条件逆向.md` §3.1）：
//!
//! ```text
//! +0x44  normal[i]    常态图（pabtn03.t32 …）
//! +0x48  focus[i]     f 图（悬停高亮，pabtn03f.t32 …）
//! +0x4C  disabled[i]  b 图（禁用灰暗，pabtn01b.t32 …）
//! +0x50  anim[i]      l 图（.tan 动画，pabtn03l.tan / pabtn13l.tan）
//! ```
//!
//! `Auto` 开启时程序只写 `flags[Auto] = 8`（`0x004247EC` / `0x004265BE`），
//! 而 `ShowSlot`（`0x00402130`）的显隐矩阵是：
//!
//! | 状态 | `normal` | `f` | `l` |
//! |---|---|---|---|
//! | **非悬停** | 显示 | 0 | `(flags & 0x08) ? 显示 : 0` |
//! | **悬停** | 显示 | 显示 | `(flags & 0x02) ? 显示 : 0` |
//!
//! `Auto` 拿到的是 `8`（**不含 `0x02`**）⇒ **未悬停 = 常态图 + 循环播放的 `l`**，
//! **悬停 = 常态图 + `f`，`l` 被 `Show(0)` 隐藏**（`docs/93` §3.2 末尾那段
//! 「关键动画细节」，另见 `docs/95` §3 末尾）。
//!
//! # 之前错在哪（玩家可见）
//!
//! 两处叠加：
//!
//! 1. `ui_buttons::ButtonStates::apply_auto` 把「开」直接映射成 `State::Focus`
//!    ⇒ 未悬停时画的是 `f` 图（发亮/变色那一张），而原版此刻画的是常态图；
//! 2. `.tan` 在 `ButtonSet::load` 里一律归入 `skipped`（那条路径只认 `T32 ` 头）
//!    ⇒ `l` 层**一次都没画过**。
//!
//! 玩家报告「自动播放的按钮，显示状态不对啊……他不是变成红色的」就是这两条。
//! 第 1 条在 `ui_buttons` 里改（`apply_auto` + `auto_loop_visible`），
//! 第 2 条就是本模块：走 [`fmt_tan`] 的播放器，按 `docs/57` §6 的格式解帧。
//!
//! # 时间轴（`docs/57` §3.2，数字全部来自资源字节）
//!
//! ```text
//! pabtn03l.tan / pabtn13l.tan 的序列块：14 项
//!   条目 0     = {帧 0, 120 ms}   ← 首帧前等待（0x78）
//!   条目 1..13 = {1,50}{2,50}{3,50}{4,50}{5,50}{6,50}{7,150}
//!               {6,50}{5,50}{4,50}{3,50}{2,50}{1,50}
//! ```
//!
//! 12×50 + 150（第 7 帧「亮住一下」）= 750 ms，加首帧前 120 ms = **870 ms 一循环**。
//! 帧号序列 `1→7→1` 本身就是往复 —— 那是**数据**，本模块不自己算 `frame ± 1`，
//! 换帧规则完全复用 [`fmt_tan::TanAnim::advance`]（与 `page_cursor` 同一个实现）。
//!
//! # 时钟：与页面全局 tick 同步（⚠ **此处为约定，非机器码**）
//!
//! 已逐处查过 `docs/93`、`docs/57`、`docs/95` 与 `crates/fmt-tan`：
//! **没有任何一处记录「按钮上的 `.tan` 用哪个时钟」**。能确定的只有两条：
//!
//! 1. 换帧发生在 `CGTanObj` 的绘制里（`0x6209A290`，`docs/57` §3.1）——
//!    即「每次被画一次，就把经过的毫秒数从倒计时里减掉」；
//! 2. 隐藏不冻结时间轴（`docs/290` 移植核对纠正旧推论）：
//!    `UpdateObjects` 遍历对象列表无可见性过滤，`sub_6209A290` 不查隐藏位，
//!    `Show(0)` 只影响渲染。所以已加载播放器无条件推进，
//!    可见性只决定绘制与 `busy()` 保活。
//!
//! 第 1、2 条是机器码；**「那个「经过的毫秒数」就等于本页的全局 `dt`」是约定**：
//! 我们只有一个帧时钟（[`super::AdvScene::tick`] 的 `dt`，与立绘淡入、`.rat`、
//! ▼ 翻页光标、`\gFade` 共用）。若将来逆到原版给按钮 `.tan` 的是独立定时器
//! （例如按 `GetTickCount` 单独取时间），只需改 [`AutoLayer::tick`] 的实参来源，
//! 本模块其余部分（时间轴、帧选择、可见性）都不用动。
//!
//! # 位置与层序：`.tan` 头里有，且与 Auto 的 `normal` 完全重合
//!
//! `docs/57` §5 的实测表 + `fmt_tan::Tan::parse` 读出的头：
//!
//! | 资源 | priority | pos | size |
//! |---|---|---|---|
//! | `pabtn03.t32`（A 组 normal） | 4384 | (534,357) | 40×23 |
//! | **`pabtn03l.tan`（A 组 `l`）** | **4385** | **(534,357)** | **40×23** |
//! | `pabtn03f.t32`（A 组 `f`） | 4386 | (534,357) | 40×23 |
//! | `pabtn13.t32`（B 组 normal） | 6416 | (475,395) | 40×23 |
//! | **`pabtn13l.tan`（B 组 `l`）** | **6417** | **(475,395)** | **40×23** |
//! | `pabtn13f.t32`（B 组 `f`） | 6418 | (475,395) | 40×23 |
//!
//! `l` 的 priority 正好夹在 `normal`(+0) 与 `f`(+2) 之间（`docs/57` §5.3 的结论：
//! 「真正的『时间维度变化』在 4385 / 6417」），所以画在 `normal` 之上是对的，
//! 而这个位置**不需要任何补偿常量** —— 它就是 `.tan` 头里的值。
//! 那个「与 Auto 按钮同位置」的事实由 `real_loop_layer_sits_on_the_auto_button_…`
//! 拿真实字节验（不靠文档抄）。

use std::collections::{BTreeMap, BTreeSet};

use fmt_tan::TanAnim;
use rt_gfx::{Renderer, TextureId};

use crate::assets_source::Assets;

/// `.tan` 的一帧：已上传的贴图句柄 + 这一帧的像素尺寸。
pub(crate) type TanFrame = fmt_tan::TanFrame<TextureId>;

/// `Auto` 按钮 `l` 动画层的状态。
///
/// 只做三件事：**懒加载**（第一次要显示时读容器 + 上传）、**推进时间轴**、
/// **报出当前该画哪一帧**。判据（什么时候该显示）**不在这里** ——
/// 在 [`super::AdvScene::auto_layer_targets`]，那一层读的是
/// `ui_buttons::ButtonStates::auto_loop_visible`（`ShowSlot` 矩阵的唯一实现）。
#[derive(Default)]
pub(crate) struct AutoLayer {
    /// 已加载的动画，按资源名分组（A 组一张、B 组一张，最多 2 张）。
    loaded: BTreeMap<String, TanAnim<TanFrame>>,
    /// 每张资源的 `.tan` 头部坐标 `(x, y)`（与 Auto 的 T32 头重合，见模块文档）。
    header_pos: BTreeMap<String, (i32, i32)>,
    /// 加载失败的资源名 —— 记下来，避免每帧重读容器再失败一次（不刷屏）。
    failed: BTreeSet<String>,
    /// 上一帧 `l` 层是否**真的在画**（可见且已加载成功）。
    ///
    /// `busy()` 用它保活帧循环：不保活 ⇒ 时间轴停在某一帧（看起来像「不闪了」）。
    animating: bool,
}

impl AutoLayer {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 有没有任何一张 `l` 层加载成功。
    pub(crate) fn is_loaded(&self) -> bool {
        !self.loaded.is_empty()
    }

    /// 上一帧 `l` 层是否真在动（`busy()` 的保活判据）。
    pub(crate) fn animating(&self) -> bool {
        self.animating
    }

    /// 这一帧真的把 `l` 层画上去了 —— 记下「在动」，让 `busy()` 保活下一帧。
    ///
    /// # 为什么不能只靠 [`Self::tick`] 置这个标志
    ///
    /// 一帧的顺序是 `tick()` → `sprites()` → `busy()`。动画是在 `sprites()` 里
    /// **懒加载**的，所以「刚加载成功」的那一帧 `tick()` 还不知道有动画。
    /// 若 `busy()` 此时报 `false`，帧循环立刻进 Wait ⇒ 画面永远停在**第 0 帧**
    /// （`l` 层第 0 帧是「还没开始亮」的帧）。由画的那一边回报「我画了」，
    /// 与 `page_cursor` / `effects` / `rat_layer` 的「谁推进谁负责保活」同一分工。
    pub(crate) fn mark_shown(&mut self) {
        self.animating = self.loaded.values().any(|a| !a.finished());
    }

    /// 确保 `name` 这张 `.tan` 已加载。返回 `true` = 现在可以取当前帧了。
    ///
    /// 按名字缓存：A/B 组是**两张不同的资源**，来回切换时不重读容器、不重传贴图
    /// （`rt-gfx` 只增不删；两张 13 帧 × 40×23 也就 ~48 KB 显存）。
    pub(crate) fn ensure(&mut self, assets: &Assets, renderer: &mut Renderer, name: &str) -> bool {
        self.ensure_with(name, |n| load_one(assets, renderer, n))
    }

    /// [`Self::ensure`] 的决策本体：**加载动作由调用方给**。
    ///
    /// 这样单测不需要 GPU（`Renderer` 只能在开了窗口的进程里造），
    /// 却仍然验的是同一段决策：失败只记一次、成功后不再重读、不 panic。
    pub(crate) fn ensure_with(
        &mut self,
        name: &str,
        loader: impl FnOnce(&str) -> Option<(TanAnim<TanFrame>, (i32, i32))>,
    ) -> bool {
        if self.loaded.contains_key(name) {
            return true;
        }
        if self.failed.contains(name) {
            return false;
        }
        match loader(name) {
            Some((anim, pos)) => {
                self.loaded.insert(name.to_owned(), anim);
                self.header_pos.insert(name.to_owned(), pos);
                true
            }
            // 静默降级：`l` 层是**表现层**，缺了只该少一层动画 ——
            // Auto 照常可用（按钮图标与点击都是 `normal`/`f` 那两套 T32）。
            // 每张资源只打一行，不刷屏。
            None => {
                println!("  Auto 按钮 l 层：{name} 加载失败 → 只画 normal（自动播页照常）");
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
    /// 真正渲染时才查。所以已加载的播放器无条件推进，`visible`
    /// 只决定绘制与 `busy()` 保活。
    pub(crate) fn tick(&mut self, dt_ms: u32, visible: bool) {
        for anim in self.loaded.values_mut() {
            anim.advance(dt_ms);
        }
        // bit19 播完停末格后不再保活（GPT 审计 2026-12-29）。
        self.animating = visible && self.loaded.values().any(|a| !a.finished());
    }

    /// 当前该画的那一帧；没加载 / 时间轴坏了给 `None`。
    pub(crate) fn current(&self, name: &str) -> Option<&TanFrame> {
        self.loaded.get(name).and_then(|a| a.current_frame())
    }

    /// 这张资源的 `.tan` 头部坐标（= 画在哪）。
    ///
    /// **不自己算坐标**：`l` 层的头位置与 Auto 的 `normal` 完全重合（模块文档的表），
    /// 而「重合」这件事由测试拿真实字节断言 —— 代码这里就按头里的值画。
    pub(crate) fn header_pos(&self, name: &str) -> Option<(i32, i32)> {
        self.header_pos.get(name).copied()
    }

    /// 当前帧号（断言用：真实 `pabtn03l.tan` 的帧序列靠它观察）。
    #[cfg(test)]
    pub(crate) fn current_frame_index(&self, name: &str) -> Option<usize> {
        self.loaded.get(name).and_then(|a| a.current_frame_index())
    }

    /// 交出并清空全部 `.tan` 帧句柄（`\Exit(5)` 重置旧 ADV 节点 / `release_gpu` 用）。
    ///
    /// docs/163：每帧是一次 `upload_cached("名字#tan{帧号}")` = 一份引用，`TanAnim` 本身
    /// 只存 id 不懂回收；这里逐帧交出，调用方对每个 id `free_texture` **一次**。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out = Vec::new();
        for (_, anim) in std::mem::take(&mut self.loaded) {
            out.extend(anim.frames().iter().map(|frame| frame.id));
        }
        self.header_pos.clear();
        self.failed.clear();
        self.animating = false;
        out
    }
}

/// 文件名是不是 `.tan`（按扩展名判断，**不看内容**）。
///
/// 与 `page_cursor::load_one` 同一判据：名字来自 `Adv.tbl`，这里只回答
/// 「该不该走 TAN 解析器」。不是 `.tan` 就当作没有 `l` 层（返回 `None`），
/// 而不是拿 `.t32` 去喂 `Tan::parse` 换一个解析错误。
fn is_tan_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".tan")
}

/// 从容器里读一张 `.tan`，把每一帧解成 `Surface` 上传，再拼成播放器。
///
/// 返回 `None` = 名字不是 `.tan` / 读不到 / 格式不对 / 某帧解不开。**不 panic**：
/// `l` 层属于表现层，缺了只是少一层动画，按钮照常能点。
fn load_one(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Option<(TanAnim<TanFrame>, (i32, i32))> {
    if !is_tan_name(name) {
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
        // 重置后重建 `AutoLayer` 再次懒加载时直接命中同一批 TextureId、零重传。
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
    // 时间轴本体直接交给 `fmt-tan`（`docs/57` §3 的唯一实现），这里不复制一份。
    // flags 交给播放器管 bit19；additive 已按帧存进 TanFrame（docs/290）。
    TanAnim::with_flags(frames, tan.steps, tan.flags).map(|anim| (anim, tan.pos))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真容器里的原始字节；数据目录不可用时 `None`（CI 无游戏数据 → 跳过，
    /// 与 `page_cursor` / `bg.rs` / `face.rs` 的 `real_*` 同一个降级约定）。
    fn real_bytes(name: &str) -> Option<Vec<u8>> {
        let assets = Assets::open_default().ok()?;
        assets.read_path(name).ok()
    }

    // ------------------------------------------------------------------
    // 真实资源：位置 / 尺寸 / 层序
    // ------------------------------------------------------------------

    /// ★ `l` 层必须**盖在 Auto 的 `normal` 上、并且在 `f` 之下**，位置不差一格。
    ///
    /// # 这条钉住什么决策
    ///
    /// 「`l` 画在哪、画在谁上面」是玩家能直接看出来的东西：位置偏一格就是重影，
    /// 层序反了 `f` 会被常态图盖住（悬停没反应）。而这两个值**都不是常量**，
    /// 是 `.tan` / `.t32` 头里读出来的 —— 所以这里拿真实字节对，不对就红。
    ///
    /// 依据：`docs/57` §5 的实测表（4385 / 6417 夹在常态 +0 与 `f` +2 之间）。
    #[test]
    fn real_loop_layer_sits_on_the_auto_button_between_normal_and_focus() {
        for (tan_name, normal, focus) in [
            ("pabtn03l.tan", "pabtn03.t32", "pabtn03f.t32"),
            ("pabtn13l.tan", "pabtn13.t32", "pabtn13f.t32"),
        ] {
            let (Some(tan_bytes), Some(normal_bytes), Some(focus_bytes)) = (
                real_bytes(tan_name),
                real_bytes(normal),
                real_bytes(focus),
            ) else {
                println!("跳过：找不到 {tan_name} / {normal} / {focus} 所在的数据目录");
                return;
            };
            let tan = fmt_tan::Tan::parse(&tan_bytes).expect("l 层 .tan 必须能解析");
            let nh = fmt_image::Header::parse(&normal_bytes).expect("normal 头必须能解析");
            let fh = fmt_image::Header::parse(&focus_bytes).expect("f 头必须能解析");

            assert_eq!(
                tan.pos,
                (nh.pos_x, nh.pos_y),
                "{tan_name} 必须与 {normal} **同位置**，否则玩家会看到一层偏移的动画"
            );
            assert_eq!(
                tan.size,
                (nh.width, nh.height),
                "{tan_name} 与 {normal} 同尺寸"
            );
            assert_eq!(
                tan.priority,
                nh.priority + 1,
                "{tan_name} 的 priority 必须是 normal+1（夹在 normal 与 f 之间）"
            );
            assert_eq!(
                fh.priority,
                nh.priority + 2,
                "{normal} 的 f 版必须是 normal+2（`l` 因此永远画在 normal 之上、f 之下）"
            );
        }
    }

    // ------------------------------------------------------------------
    // 真实资源：时间轴（数字来自字节，不是从文档抄常量）
    // ------------------------------------------------------------------

    /// ★ `l` 层是 870 ms 一次的往复呼吸，**第 7 帧亮住 150 ms**。
    ///
    /// 这条钉的是「���奏」这个决策：`docs/57` §3.2 记的是 13 帧往复 + 第 7 帧 150 ms。
    /// 期望值全部**从真实字节解析出来再断言**（`fmt_tan::Tan::parse`）——
    /// 解析器改了、资源换了都会红；如果有人把「往复」改成「正着播」也会红。
    #[test]
    fn real_loop_layer_timeline_is_the_documented_870ms_breath() {
        for name in ["pabtn03l.tan", "pabtn13l.tan"] {
            let Some(bytes) = real_bytes(name) else {
                println!("跳过：找不到 {name} 所在的数据目录");
                return;
            };
            let tan = fmt_tan::Tan::parse(&bytes).expect("l 层 .tan 必须能解析");

            assert_eq!(
                tan.steps.len(),
                14,
                "{name} 的时间轴是 14 项（1 个首帧等待 + 13 帧）"
            );
            assert_eq!(tan.initial_wait_ms(), 120, "{name} 首帧前等待 0x78 = 120 ms");
            assert_eq!(
                tan.cycle_ms(),
                870,
                "{name} 一循环 870 ms = 120 + 12×50 + 150"
            );
            assert_eq!(
                tan.frame_numbers().collect::<Vec<_>>(),
                vec![0, 1, 2, 3, 4, 5, 6, 7, 6, 5, 4, 3, 2, 1],
                "{name} 的帧号序列本身就是 1→7→1 的往复（数据，不是代码）"
            );
            assert_eq!(
                tan.steps[7].1, 150,
                "{name} 的第 7 帧要亮住 150 ms（0x96），这是「亮一下」的视觉来源"
            );
        }
    }

    // ------------------------------------------------------------------
    // 决策：时间轴隐藏时照常推进（docs/290）/ 显示时按 dt 推进
    // ------------------------------------------------------------------

    /// 造一个 CPU 侧播放器（帧句柄用 `TextureId(0)` 占位，单测里不需要 GPU）。
    ///
    /// 时间轴 3 项、每项 100 ms：够验「`== 0` 不换帧」与「减穿才换帧」两个边界。
    fn synthetic_anim() -> (TanAnim<TanFrame>, (i32, i32)) {
        let frames = (0..3)
            .map(|_| TanFrame {
                id: TextureId(0),
                size: (40, 23),
                additive: false,
            })
            .collect::<Vec<_>>();
        let steps = vec![(0usize, 100u32), (1, 100), (2, 100)];
        (
            TanAnim::new(frames, steps).expect("非空帧表 + 非空时间轴"),
            (534, 357),
        )
    }

    fn loaded_layer() -> AutoLayer {
        let mut layer = AutoLayer::new();
        assert!(
            layer.ensure_with("l.tan", |_| Some(synthetic_anim())),
            "加载应当成功"
        );
        layer
    }

    /// ★ **决策**：`l` 不可见时时间轴照常推进（隐藏不冻结，docs/290）。
    ///
    /// 原版 `UpdateObjects` 无可见性过滤、`sub_6209A290` 不查隐藏位，
    /// `Show(0)` 只影响渲染。旧测试钉的「隐藏冻住」是错误推论，已纠正。
    /// 同时钉单步语义：隐藏 10 秒也只换一格、负数夹 0，不追赶。
    /// 变异靶子：给 [`AutoLayer::tick`] 加回 `if !visible { return; }` → 红。
    #[test]
    fn timeline_advances_while_the_loop_layer_is_hidden() {
        let mut layer = loaded_layer();
        assert_eq!(layer.current_frame_index("l.tan"), Some(0), "初始在条目 0");

        // 隐藏 10 秒：照常推进，但只换一格（单步+夹0），且不保活帧循环。
        layer.tick(10_000, false);
        assert_eq!(
            layer.current_frame_index("l.tan"),
            Some(1),
            "隐藏期间时间轴照常推进（Show(0) 只跳过渲染）"
        );
        assert!(!layer.animating(), "看不见就不该让帧循环保活");

        // 重新显示：从当前相位继续（remaining 已夹 0，1ms 即减穿到条目 2）。
        layer.tick(1, true);
        assert_eq!(layer.current_frame_index("l.tan"), Some(2));
        assert!(layer.animating(), "开始画了就要保活帧循环");

        // `== 0` 不换帧（机器码 `jns`：严格负数才换），再 1 ms 才减穿回卷。
        layer.tick(99, true);
        assert_eq!(
            layer.current_frame_index("l.tan"),
            Some(2),
            "倒计时正好归零不算减穿（`6209A2D6 jns`）"
        );
        layer.tick(1, true);
        assert_eq!(
            layer.current_frame_index("l.tan"),
            Some(0),
            "减穿之后回卷到条目 0"
        );
    }

    /// ★ **决策**：资源缺失/名字不是 `.tan` 时安静降级 —— 不 panic、不重试打卡。
    ///
    /// 「加载失败」不能变成「每帧重读一次容器再失败一次」（那就是刷屏 + 卡顿），
    /// 也不能吞掉（下次排查时得有线索）。这张表钉住两条：失败不重试、失败不保活。
    #[test]
    fn missing_or_foreign_resource_degrades_quietly() {
        let mut layer = AutoLayer::new();
        let calls = std::cell::Cell::new(0);
        let always_fail = |_: &str| {
            calls.set(calls.get() + 1);
            None
        };

        assert!(!layer.ensure_with("pabtn03l.tan", always_fail));
        assert_eq!(calls.get(), 1);
        assert!(!layer.animating(), "没东西可画时不该保活帧循环");
        assert!(layer.current("pabtn03l.tan").is_none());
        assert!(layer.header_pos("pabtn03l.tan").is_none());

        // 同一张再问一次：不重读容器（`failed` 记住了）。
        assert!(!layer.ensure_with("pabtn03l.tan", always_fail));
        assert_eq!(calls.get(), 1, "失败过的资源不该每帧重试");

        // 扩展名分流：`.t32` 不该被喂给 `Tan::parse`。
        assert!(is_tan_name("pabtn03l.tan"));
        assert!(is_tan_name("PABTN03L.TAN"), "大小写不敏感（表里的名字可能大写）");
        assert!(!is_tan_name("pabtn03.t32"));
    }

    /// ★ **决策**：刚懒加载成功的那一帧必须保活帧循环，否则 `l` 冻在第 0 帧。
    ///
    /// 这是 `page_cursor::mark_shown` 记录过的同一个坑：`tick()` 在 `sprites()` 之前，
    /// 加载发生在 `sprites()` 里 ⇒ 「加载成功的那一帧」`tick()` 还看不见动画。
    /// 变异靶子：删掉 [`AutoLayer::mark_shown`] 的调用 / 让它什么都不做 → 这条红。
    #[test]
    fn mark_shown_keeps_the_frame_loop_alive_right_after_lazy_load() {
        let mut layer = AutoLayer::new();
        layer.tick(16, true);
        assert!(!layer.animating(), "还没加载时不该保活");

        assert!(layer.ensure_with("l.tan", |_| Some(synthetic_anim())));
        assert!(
            !layer.animating(),
            "加载完但还没画：animating 由 tick/mark_shown 决定，不是 ensure"
        );

        layer.mark_shown();
        assert!(
            layer.animating(),
            "刚画上去的那一帧必须保活，否则动画停在第 0 帧"
        );
    }

    /// bit19 播完停末格后不再保活（GPT 审计 2026-12-29）。
    #[test]
    fn finished_bit19_layer_stops_keeping_frame_loop_alive() {
        let mut layer = AutoLayer::new();
        let frames = (0..2)
            .map(|_| TanFrame {
                id: TextureId(0),
                size: (40, 23),
                additive: false,
            })
            .collect::<Vec<_>>();
        let anim = TanAnim::with_flags(frames, vec![(0usize, 10u32), (1, 10)], 0x8_0000)
            .expect("播放器");
        assert!(layer.ensure_with("l.tan", |_| Some((anim, (0, 0)))));
        layer.tick(11, true);
        assert!(layer.animating(), "未播完时保活");
        layer.tick(11, true);
        assert!(!layer.animating(), "finished 后不许再保活");
        layer.mark_shown();
        assert!(!layer.animating(), "mark_shown 也不许复活已停播动画");
    }
}
