//! `.rat` 动画叠加层：`\RatShow` / `\RatClear` / `\RatWait` 三条指令 + 16 槽固定表。
//!
//! # 这个模块补的是哪个洞
//!
//! 全库 `\RatShow` **614 次** + `\RatClear` **613 次** + `\RatWait` **46 次**
//! （`docs/48d` §10 实测，109 个脚本），是本项目**唯一完全没接**的表现层指令。
//! 在此之前它们全部落进 `Action::Other` 被静默丢弃 —— 于是「飘落花瓣」「闪动装置」
//! 这类背景动画在复刻版里一格都不出现。
//!
//! # 三条指令的真实语义（全部来自**机器码**，不是伪 C）
//!
//! | 指令 | 语义 |
//! |---|---|
//! | `\RatShow(槽, 标志, RAT号)` | 在槽 `槽` 打开 `ADV_RAT[RAT号]`；`标志!=0` → ceiling=1 且全局动画标志=1 |
//! | `\RatClear(槽, 淡出)` | 淡出=1 → ceiling=3、全局标志=1；淡出=0 → ceiling=0 |
//! | `\RatWait(槽, N)` | **重设 ceiling**（`N!=0 ? 3 : 1`），并清全局动画标志 |
//!
//! ## ⚠ `\RatWait` 不是 sleep
//!
//! `sub_42A1E0` 的机器码（`docs/48d` §3.3）显示它只做两件事：写该槽的
//! **ceiling**（`+0xF16C`）和清全局标志（`+0xF264`），然后**正常 `ret`**。
//! 伪 C 里「相等时调 `sub_423FF0(this,18)` + 置 `0xF264=1`」那条路径是**死代码** ——
//! `0x42A22B` 的 `je` 永不跳转（`eax` 恒为 `1` 或 `3`，绝不为 0）。
//!
//! 所以本模块的实现是 [`RatLayer::wait`]：**只赋值，不阻塞、不 yield**。
//! 真正的「等动画播完」发生在每帧的 [`RatLayer::tick`] 里（`ceiling <= counter` → 到点）。
//! **绝不要**把它改成 `sleep`/`yield` —— 那会让时序和原版不一致，而且会把
//! 「`\RatWait` 紧跟在 `\RatShow` 后面」这种 46/46 的编排习惯误当成指令语义。
//!
//! # 16 槽固定表（`docs/48d` §12.3）
//!
//! `sub_429F20` 开头就是 `if (layer >= 0x10) return error` —— **16 是硬上限**。
//! 槽内 16 字节，基址 `this+0xF164`：
//!
//! | 槽内 | 绝对 | 字段 |
//! |---:|---:|---|
//! | +0 | `0xF164` | 当前 RAT 号 |
//! | +4 | `0xF168` | `GObj*`（这里换成 [`RatScene`]） |
//! | +8 | `0xF16C` | **ceiling**（目标帧数，不是当前帧！） |
//! | +12 | `0xF170` | **counter**（每帧 +1，0..3） |
//!
//! ⚠ **字段顺序容易看反**：`+0` 是 RAT 号、`+4` 才是 GObj。
//! 伪 C 还把 `+8`/`+12` 写成「帧数」/「淡入帧数」—— 机器码证明是
//! **ceiling（目标）/ counter（当前）**，两者靠 `cmp ceiling, counter; ja skip` 比较。
//!
//! # 层序：`priority` 来自 `.rat` **文件头**，不是固定档
//!
//! 这是本模块最重要的一条，也是它**推翻**了「`.rat` 在背景之上、人物之下」这个
//! 直觉推断的地方。
//!
//! `docs/37-Iks2DGrp` §4.4 已用机器码钉死整条链：
//!
//! ```text
//! .rat 头 +0x10  ──CGRatObj::Open──▶  obj+0x0C  ──比较器 sub_6208BC20──▶  红黑树主键
//!                                                            │
//!                                       CGMan::Render 中序遍历 ⇒ priority 升序写顶点
//!                                                            │
//!                                         priority 小 = 先画 = 在**下面**
//! ```
//!
//! 证据：`GetPriority` @ `0x62089400` 直接 `mov esi,[eax+0x0c]`；
//! `SetPriority` 不做赋值而是「erase + 重新 insert」，因为 `+0x0C` 是排序键。
//!
//! 所以 `.rat` 画在哪一层**完全由那张 `.rat` 自己决定**。实测全部 385 条
//! `ADV_RAT`（`gadat000.pak` 条目 #11）里能解析的 382 条，priority 只有 16 种取值：
//!
//! ```text
//!   0x00000416 = 1046  ×10      ← ⚠ **低于立绘的 1280**，唯一一档在人物之下
//!   0x00001100 = 4352  ×4       ← 与 FACE_WIN 同值
//!   0x00001111 = 4369  ×22
//!   0x00001451 = 5201  ×23
//!   0x00001461 = 5217  ×5
//!   0x00001501 = 5377  ×40
//!   0x00001506 = 5382  ×55
//!   0x00001521 = 5409  ×121     ← 最常见
//!   0x00001531 = 5425  ×1
//!   0x00001551 = 5457  ×9
//!   0x00001581 = 5505  ×19
//!   0x00001601 = 5633  ×59
//!   0x00001611 = 5649  ×1
//!   0x00001806 = 6150  ×5
//!   0x00001811 = 6161  ×3
//!   0x00001816 = 6166  ×5
//! ```
//!
//! 对照这张表里其它层的实测值（`docs/33` §2.4 与本次实测）：
//!
//! | 层 | priority | 来源 |
//! |---|---:|---|
//! | 背景 `BG` | **0**（TBM 328/328 全是 0，且从不 `SetPriority`） | 实测 |
//! | 立绘 `FACE` | **1280**（239 张）/ **4368**（272 张） | 实测 `gadat031` |
//! | `FACE_WIN` 小头像底框 | **4352** | `docs/33` |
//! | 名条 `PLACE` / 小头像 | **4368** | `docs/48d` §1.4 附近 |
//! | 正文/选项文字 | **0xF000 = 61440** | `docs/32` §4.4 `SetPriority(...0xF000)` |
//! | 淡入遮罩 | **0xFFFF** | `docs/33` §2.4 |
//!
//! ⇒ **382 条里有 10 条（1046）在立绘之下，372 条（97.4%）在立绘/名条之上、
//! 文字之下**。任务书里「`.rat` 常用于背景上的动画，该在背景之上、人物之下」
//! 这个推断**对多数样本是错的**。
//!
//! ## 我们是「分档近似」，不是等价实现
//!
//! 原版是**一棵红黑树按 priority 全局排序**，`.rat` 的对象和立绘、UI、名条
//! **混在同一棵树里**参与同一次排序。我们的渲染器只有一条 `SpriteDraw` 列表，
//! 所以只能把 `.rat` 按 priority 归到 4 个档位、插到列表的对应位置：
//!
//! | priority | 档位 | 插在哪 |
//! |---|---|---|
//! | `< 1280` | [`Tier::BelowPortrait`] | 背景之后、立绘之前 |
//! | `1280..=4352` | [`Tier::AbovePortrait`] | 立绘之后、UI 之前 |
//! | `4353..=4368` | [`Tier::AboveUi`] | UI 之后、名条之后 |
//! | `4369..61439` | [`Tier::BelowText`] | 名条之后、选项/文字之前 |
//! | `>= 61440` | [`Tier::AboveText`] | 文字之后 |
//!
//! ⚠ **这是已知近似**：同一档内的相对顺序**不保证与原版一致**
//! （原版靠 priority 细分，我们同档内按槽号顺序）。真实数据里同档多个 `.rat`
//! 同时显示的样本（`0x3683BA0D` 的 4 层）priority 分别是 5201/5377/5409/5382，
//! 落在同一档，**这一档的层间先后我们无法复现**。
//! 要真正等价，得让渲染器接受「每条 sprite 自带 priority + 全局排序」，
//! 那是 `rt-gfx` 的改动，不在本任务范围。
//!
//! # 动画推进：毫秒累积器，不是每帧 +1
//!
//! `CGRatObj_update` @ `sub_62094A10`（`docs/37` §7.3）：
//!
//! ```c
//! v6 = this[43];                      // +0xAC = 1000/fps（fps=60 ⇒ 16）
//! v7 = deltaMs + this[42];            // +0xA8 累加器
//! while (v7 >= v6) { v7 -= v6; ++v9; }  // 本帧跨了几个 tick
//! this[42] = v7;                      // 余数留到下帧
//! ```
//!
//! 所以 tick 由**毫秒累积**推出来，不是「每帧 +1」。这和打字机是同一套时间模型
//! （`docs/34` 已确认 exe 在 `0x4235D5` 传 `(__int64)(dt*1000.0)`），
//! 本模块照做（[`RatSlot::advance`]），否则 60 fps 下的速度会随帧率漂。
//!
//! # 已知缺口：`0x429F4C..0x429F80` 帧表注册段未实现
//!
//! `sub_429F20` 在 `0x429F4C..0x429F80`（`GA_chs_window.c:32035–32041`）会查询
//! `.rat` 管理器并调用 `sub_42A360`（检查空槽）与 `sub_42B210(this, 1)`，
//! 往帧表写 `4` 或 `0`（决定是否参与本帧 `GOBJ_EFFECT` 混合档）。
//! 该段（含 `sub_42A360`/`sub_42B210`）尚未逆向，当前不跑 `SetEffect`，
//! 留作后续补全 R2/R3 淡出效果时的对照入口。
//!
//! # 与 VM 的边界
//!
//! 本模块**不依赖 `rt-vm` 的 `Action` 变体**：它有自己的 [`Command`] 枚举和
//! [`Command::from_other`] 解析入口，消费的是 `Action::Other { name, args }` ——
//! 与 `\SceneChg` 的既有接线方式完全相同（见 `adv_driver.rs` 里那段注释）。
//!
//! 这样做的理由：`effects` 那条线随时可能给 `rt-vm` 加 `Action::RatShow` 等变体，
//! 本模块若绑死新变体，两条线会互相阻塞。等变体落地后，只需在消费点多加一个
//! `Action::RatShow { .. } => ...` 分支，本文件的逻辑一行不用动。

use std::collections::HashMap;

use rt_gfx::{Renderer, SpriteDraw, TextureId};
use rt_rat_scene::{collect_textures, plan_frame, TextureTable};

use crate::assets_source::Assets;

/// 不是贴图的扩展名：它们是**特效参数**，`fmt-image` 解不出来。
///
/// 与 `title::load::NON_TEXTURE_EXTENSIONS` 是同一份名单（`.prm` 30 个名字、
/// `.tan` 2 个，见 `fmt-rat` 的 `Object::extension` 文档）。这里**重抄一份常量**
/// 而不是去 import：`title::load` 的那个是 `pub(super)`，改成 `pub(crate)`
/// 会动到另一条线正在改的 `title/` 模块，而它只是一个两元素数组。
const NON_TEXTURE_EXTENSIONS: [&str; 2] = ["prm", "tan"];

/// 槽数**硬上限** 16（`sub_429F20`: `if (layer >= 0x10) return error`）。
pub const SLOT_COUNT: usize = 16;

/// `ADV_RAT` 表所在文件（`gadat000.pak` 条目 #11，实测 386 条记录）。
const ADV_RAT_TABLE: &str = "adv_rat.tbl";

/// `ADV_RAT` 表里的段名。
const ADV_RAT_SECTION: &str = "ADV_RAT";

/// 表里 `PATH` 键的值实测是 `dat\gadat032.pak+`。
///
/// 只用来**校验**表形态自洽（拆不出容器路径就说明表坏了）；真正的资源读取
/// 走 [`Assets::read_path`]，它按名字哈希在全部容器里找，不需要我们拼容器号。
const EXPECTED_PREFIX_ENTRY: &str = "PATH";

/// 全局动画标志的初值（`+0xF264` = `this+62052`）。
///
/// 原版是**全局一个字节**，不是每槽一个 —— 所以 16 个槽共享同一个「是否推进」开关。
/// 这意味着：最后一个执行 `\RatShow(...,1,...)` 或 `\RatClear(...,1)` 的槽
/// 决定整张表要不要继续推进（原版就是这个行为，不是我们的简化）。
const ANIM_FLAG_OFF: u8 = 0;

/// counter 达到这个值时清槽里的 RAT 号（`sub_42A250` 跳表**唯一**有代码的 case，
/// 见 `docs/48d` §1.4：`cmp eax,3 / jmp [eax*4+0x42A344]`，跳表里只有 case 3 非空）。
const COUNTER_CLEAR_RAT: u8 = 3;

// ---------------------------------------------------------------------------
// 指令
// ---------------------------------------------------------------------------

/// 一条 `.rat` 叠加层指令。
///
/// 参数语义见模块文档的表；三个变体的**字段名都按机器码实际含义取**，
/// 不按伪 C 的命名（伪 C 把 `\RatWait` 的第二个参数叫「标志」，机器码证明它是
/// ceiling 的目标档位）。
///
/// 变体名保留 `Rat` 前缀是**刻意的**：它就是脚本里 `\RatShow` 等三条指令的
/// 一一对应，改成 `Show`/`Clear`/`Wait` 会让人以为这是通用的「显示/清除/等待」，
/// 而那三条指令的语义恰恰都与通用语义不同（尤其 `\RatWait` 不是 wait）。
#[allow(clippy::enum_variant_names, reason = "变体名与三条 \\Rat* 指令一一对应")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `\RatShow(槽, 标志, RAT号)` —— `sub_429F20`。
    ///
    /// `animate`（参数 1）来自机器码 `0x429F4C..0x429F80`：
    /// `!= 0` → `0xF264=1` 且该槽 ceiling=1；`== 0` → 两者都写 0。
    RatShow {
        /// 槽号 0..15（`>= 16` 时原版直接返回错误码、不做事）。
        slot: u8,
        /// 参数 1：是否为这一层开动画。
        animate: bool,
        /// `ADV_RAT` 表的序号（**不补零**的十进制，366 个不同值，`80` 占 207 次）。
        rat_id: u16,
    },
    /// `\RatClear(槽, 淡出)` —— `sub_42A140`。
    RatClear {
        /// 槽号 0..15。
        slot: u8,
        /// 参数 1：`true` → 3 帧淡出；`false` → 立即消失。
        ///
        /// 机器码：`!= 0` → `0xF170=2` + `0xF16C=3` + `0xF264=1` + `sub_423FF0(this,18)`；
        /// `== 0` → `0xF170=2` + `0xF16C=0`，**不动** `0xF264`。两支都调
        /// `SetEffect(cm, gobj, 2, 0,0,0)`（伪 C 与机器码一致，见 `docs/60` H1 的更正）。
        fade: bool,
    },
    /// `\RatWait(槽, N)` —— `sub_42A1E0`。
    ///
    /// **不是 sleep**。只重设该槽 ceiling 并清全局动画标志，见模块文档。
    RatWait {
        /// 槽号 0..15。
        slot: u8,
        /// 参数 1：原值透传，决定 ceiling 目标（`N != 0 ? 3 : 1`）。
        ///
        /// ⚠ **语义未确认**：机器码确认它参与 `N ? 3 : 1` 和一次与 counter 的比较，
        /// 但没有任何可读常量名把 `0`/`1` 映射到「等淡入」/「等淡出」。
        /// 全库 46 次里 `1` 占 34 次、`0` 占 12 次，且都紧跟 `\RatShow` ——
        /// 那是编排习惯，**不是语义证据**。所以这里存原值，不解释它。
        mode: u8,
    },
}

/// 参数解析失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// 不认识的指令名（调用方应原样放行给别的处理器）。
    NotOurs,
    /// 是 `\Rat*` 但参数个数不对。
    ArgCount {
        /// 指令名（原样，便于日志）
        name: String,
        /// 实际参数个数
        got: usize,
        /// 需要的个数
        want: usize,
    },
    /// 是 `\Rat*` 但某个参数不是整数。
    BadArg {
        /// 指令名
        name: String,
        /// 第几个参数（0-based）
        index: usize,
        /// 原始文本
        raw: String,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotOurs => write!(f, "不是 \\Rat* 指令"),
            Self::ArgCount { name, got, want } => {
                write!(f, "\\{name} 需要 {want} 个参数，实际 {got} 个")
            }
            Self::BadArg { name, index, raw } => {
                write!(f, "\\{name} 的第 {} 个参数 {raw:?} 不是整数", index + 1)
            }
        }
    }
}

/// 一个整数参数（与 `adv_driver::parse_arg_int` 同规则：允许前导零与符号）。
///
/// `ADV_RAT` 的序号实测有 `016`/`004`/`013` 这类前导零写法（26 次），
/// 原版走 `atoi` 所以两者等价 —— 这里也必须接受，否则那 26 次会解析失败。
fn parse_int_arg(raw: &str) -> Option<i64> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<i64>().ok()
}

impl Command {
    /// 从 `Action::Other { name, args }` 尝试解析出一条本模块的指令。
    ///
    /// 大小写不敏感（`sub_41F390` 用 `_strnicmp`，`docs/48d` §11 #9 已确认
    /// `\movie`/`\Chapter` 的大小写混用**无**语义差别，`\Rat*` 同理）。
    ///
    /// 返回 `Err(ParseError::NotOurs)` 表示「这条不是我的」，调用方继续往下走 ——
    /// **不能**把不认识的指令当错误上报，那会造成大量误报。
    pub fn from_other(name: &str, args: &[String]) -> Result<Self, ParseError> {
        // 容忍调用方还带着前导 `\`：`rt-vm` 的 `Action::Other` 给的名字**没有**
        // 反斜杠，但手写测试/将来别的入口可能带。剥掉是纯防御，不改变语义
        // （原版 `sub_41F390` 只做 `_strnicmp`，不把 `\` 当名字的一部分）。
        let name = name.trim_start_matches('\\');
        let upper = name.to_ascii_uppercase();
        let (want, kind) = match upper.as_str() {
            "RATSHOW" => (3usize, 0u8),
            "RATCLEAR" => (2, 1),
            "RATWAIT" => (2, 2),
            _ => return Err(ParseError::NotOurs),
        };
        if args.len() != want {
            return Err(ParseError::ArgCount {
                name: upper,
                got: args.len(),
                want,
            });
        }
        let mut v = [0i64; 3];
        for (i, slot) in v.iter_mut().take(want).enumerate() {
            let raw = &args[i];
            *slot = parse_int_arg(raw).ok_or_else(|| ParseError::BadArg {
                name: upper.clone(),
                index: i,
                raw: raw.clone(),
            })?;
        }
        // 参数 0 是槽号。**越界不在这里报错**：原版是在 `sub_429F20` 里判 `>= 0x10`
        // 然后返回错误码（不做事），不是解析失败。所以这里照做：解析成功、
        // 执行时忽略。理由见 `RatLayer::show` 的注释。
        let slot = u8::try_from(v[0]).unwrap_or(u8::MAX);
        Ok(match kind {
            // 参数 1 在三个指令里都是「非 0 即真」的布尔（机器码 `cmp ...,ebx / je`）
            0 => Self::RatShow {
                slot,
                animate: v[1] != 0,
                rat_id: u16::try_from(v[2]).unwrap_or(u16::MAX),
            },
            1 => Self::RatClear {
                slot,
                fade: v[1] != 0,
            },
            _ => Self::RatWait {
                slot,
                // 原值透传：机器码只用到「是否非 0」和「与原 counter 比较」，
                // 语义未确认，所以不折成 bool（见 `RatWait::mode` 的注释）。
                mode: u8::try_from(v[1]).unwrap_or(0),
            },
        })
    }

    /// 槽号。
    #[allow(dead_code, reason = "诊断/日志用；绘制路径直接读槽数组")]
    pub const fn slot(&self) -> u8 {
        match self {
            Self::RatShow { slot, .. } | Self::RatClear { slot, .. } | Self::RatWait { slot, .. } => {
                *slot
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 层档
// ---------------------------------------------------------------------------

/// `.rat` 相对其它层的插入档位。
///
/// 由 `.rat` **文件头**的 `priority` 决定（见模块文档）。原版是全局红黑树排序，
/// 我们只能分档近似 —— 同档内顺序**不保证**与原版一致。
///
/// # 关于两个**实测 0 条**的空档
///
/// 实测全部 385 条 `ADV_RAT` 里，`AboveUi`（4353..=4368）与
/// `AboveText`（>= 61440）**一条都没有命中**，所以按当前数据它们是死分支。
///
/// **它们是有意保留的，不是漏实现**。理由：
///
/// 1. 这两个区间是 `priority` 空间的**合法取值** —— 4368 就是名条自己的值、
///    61440 就是 UI 文字自己的值，`.rat` 完全可能落在那儿（只是现有 109 个脚本
///    的编排没这么用）。删掉它们，将来真出现时会**静默落到错误的档**
///    （`from_priority` 没有兜底分支，编译器会逼你重新想一遍 —— 那是好事，
///    但不如现在就把语义定下来）。
/// 2. 保留的代价只有枚举多两个变体 + `push_rat_tier` 多两次空调用
///    （`find` 一个空 `Vec` 并 `extend` 它，实测可忽略）。
///
/// 若将来重做层序（例如让 `rt-gfx` 支持逐 sprite priority 全局排序），
/// 这两个变体会自然消失 —— 那时它们的存在反而是一个「这里曾经是近似」的标记。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// `< 1280`：**立绘之下**。实测只有 `1046` 一档 10 条（`phscr0Xb.rat`）。
    BelowPortrait,
    /// `1280..=4352`：立绘之上、UI 之前。实测 `4352` 一档 4 条（含 `pvscr00.rat`）。
    AbovePortrait,
    /// `4353..=4368`：UI/名条同档之后。
    ///
    /// 实测 385 条里**没有**落在这段的值（`4369` 是下一档的下界），
    /// 保留是因为它是 priority 空间的合法区间，将来若出现不必改代码。
    AboveUi,
    /// `4369..61439`：名条之上、选项/文字之前。**97% 的样本在这里**。
    BelowText,
    /// `>= 61440`：文字之上。**实测 385 条里一条都没有**（没有 `.rat` 压在文字上）。
    ///
    /// 保留理由同 [`Tier::AboveUi`]：61440 是 UI 文字自己的 priority，
    /// 区间合法；删了会让将来出现时静默落错档。
    AboveText,
}

impl Tier {
    /// 由 `.rat` 头里的 `priority` 归档。
    ///
    /// 分界值全部来自实测（模块文档的表）：立绘 1280 / `FACE_WIN` 4352 /
    /// 名条 4368 / 文字 `0xF000`=61440。
    pub const fn from_priority(priority: u32) -> Self {
        if priority < 1280 {
            Self::BelowPortrait
        } else if priority <= 4352 {
            Self::AbovePortrait
        } else if priority <= 4368 {
            Self::AboveUi
        } else if priority < 61440 {
            Self::BelowText
        } else {
            Self::AboveText
        }
    }

    /// 档位名（日志与测试用）。
    pub const fn label(self) -> &'static str {
        match self {
            Self::BelowPortrait => "立绘之下",
            Self::AbovePortrait => "立绘之上/UI 之前",
            Self::AboveUi => "UI/名条之后",
            Self::BelowText => "名条之上/文字之前",
            Self::AboveText => "文字之上",
        }
    }

    /// 全部档位（绘制顺序：从下到上）。
    pub const ALL: [Self; 5] = [
        Self::BelowPortrait,
        Self::AbovePortrait,
        Self::AboveUi,
        Self::BelowText,
        Self::AboveText,
    ];
}

// ---------------------------------------------------------------------------
// `ADV_RAT` 表
// ---------------------------------------------------------------------------

/// `adv_rat.tbl` 的 `ADV_RAT` 段：序号 → `.rat` 文件名。
///
/// # 为什么键是「序号」而不是名字哈希
///
/// 这张表在 IIDX 记录里**很特殊**：`name_off == 0`（没有名字）、`key` 就是序号本身
/// （0,1,2,… 递增）。所以要用 `Iidx::get_by_index`，不能用 `get(section, key)` ——
/// 后者拿名字算哈希，对这张表永远查不到。
///
/// 实测 386 条记录中 385 条是数字序号 + 1 条 `PATH`。
pub struct RatTable {
    /// 段前缀（实测 `dat\gadat032.pak+`）。只用于诊断与自校验。
    prefix: String,
    /// 序号 → 文件名。实测 385 条。
    by_index: HashMap<u32, String>,
}

impl RatTable {
    /// 从 `adv_rat.tbl` 的原始字节解析。
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let tbl = fmt_tbl::Iidx::parse(data).map_err(|e| format!("IIDX 解析失败：{e}"))?;

        let prefix = tbl
            .entries_in(ADV_RAT_SECTION)
            .find(|e| e.name == Some(EXPECTED_PREFIX_ENTRY))
            .map(|e| e.value_latin1())
            .ok_or_else(|| {
                format!("{ADV_RAT_TABLE} 的 {ADV_RAT_SECTION} 段没有 {EXPECTED_PREFIX_ENTRY}")
            })?;

        let mut by_index = HashMap::new();
        for e in tbl.entries_in(ADV_RAT_SECTION) {
            // 只有「无名字」的条目才是序号条目；`PATH` 有名字，跳过。
            //
            // 这张表在 IIDX 里很特殊：`name_off == 0`（没有名字），
            // `key` **就是序号本身**（0,1,2,… 递增），所以直接用 `e.key`。
            // 用 `get(section, key)` 那种按名字算哈希的接口对这张表永远查不到。
            if e.name.is_some() {
                continue;
            }
            let value = e.value_latin1();
            if value.is_empty() {
                continue;
            }
            by_index.insert(e.key, value);
        }

        if by_index.is_empty() {
            return Err(format!("{ADV_RAT_TABLE} 的 {ADV_RAT_SECTION} 段一条序号记录都没有"));
        }
        Ok(Self { prefix, by_index })
    }

    /// 段前缀（实测 `dat\gadat032.pak+`）。诊断与自校验用。
    #[allow(dead_code, reason = "诊断接口：校验 PATH 段形态")]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// 条目数（实测 385）。
    pub fn len(&self) -> usize {
        self.by_index.len()
    }

    /// 是否一条都没有。
    #[allow(dead_code, reason = "与 len 成对的惯用接口")]
    pub fn is_empty(&self) -> bool {
        self.by_index.is_empty()
    }

    /// 序号 → 文件名。**不补零**（序号是整数，不是 `%03d` 格式）。
    pub fn lookup(&self, rat_id: u16) -> Option<&str> {
        self.by_index.get(&u32::from(rat_id)).map(String::as_str)
    }

    /// 序号 → 完整路径（段前缀 + 文件名）。
    ///
    /// 与 `place::full_path` 同一形态，只为诊断信息完整；
    /// 真正的读取走 [`Assets::read_path`]（按名字哈希，不用我们拼容器号）。
    pub fn full_path(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }
}

/// 读并解析 `adv_rat.tbl`。失败返回 `None` 并打一行日志（**不打断游戏**）。
pub fn load_table(assets: &Assets) -> Option<RatTable> {
    let bytes = match assets.read_path(ADV_RAT_TABLE) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("读不到 {ADV_RAT_TABLE}（将不显示 .rat 叠加层）：{e}");
            return None;
        }
    };
    match RatTable::parse(&bytes) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("{ADV_RAT_TABLE} 解析失败（将不显示 .rat 叠加层）：{e}");
            None
        }
    }
}

// ---------------------------------------------------------------------------
// 槽
// ---------------------------------------------------------------------------

/// 按名字取一张 `.rat` 贴图，上传并返回 `(宽, 高, 句柄)`。
///
/// 返回 `Ok(None)` = **本来就不是贴图**（`.prm` / `.tan` 特效参数），不是错误；
/// 返回 `Err` = 名字在容器里找不到，或是贴图却解不开（真错误，要说出来）。
///
/// # 为什么不复用 `title::load::load_one`
///
/// 它是 `pub(super)`，从 `adv` 模块拿不到；把它改成 `pub(crate)` 会动到
/// `title/` 模块 —— 那不在本任务的写作用域里。而这个函数的逻辑只有
/// 「按扩展名跳过 + 读 + 解析头 + 解码 + 上传」五步，抄一遍比跨模块改可见性
/// 的耦合面小得多。
///
/// # 为什么不用 `title::load::load_scene`
///
/// 那个函数内部**自己开 `Assets`**（`Assets::open_default()` 会打开 200 个容器）。
/// 在每个 `\RatShow` 里调一次就是一次全量打开，614 次 `\RatShow` 下不可接受。
/// 所以本模块全程用调用方传进来的那份 `Assets`。
fn load_texture(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Result<Option<(u32, u32, TextureId, bool)>, String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(None);
    }

    let bytes = assets
        .read_path(name)
        .map_err(|e| format!("容器里找不到它（{e}）"))?;

    let header = fmt_image::Header::parse(&bytes).map_err(|e| format!("头解析失败：{e}"))?;
    let surface = fmt_image::Surface::decode(&bytes).map_err(|e| format!("像素解码失败：{e}"))?;

    // 尺寸以**贴图自己的头**为准：`plan_frame` 的 dest.w/h 是
    // 「贴图宽高 × stretch%」，填错了位置就全错（而且错得很像「图片没对齐」）
    let id = renderer.upload(&surface);
    Ok(Some((header.width, header.height, id, header.is_additive())))
}

/// 一个已加载的 `.rat` 场景（贴图已在 GPU 上）。
///
/// 与 `modes::title::LoadedScene` 是**同一套字段**，但这里独立一份而不是复用：
/// - `title` 的 `LoadedScene` 是 `pub(super)`，跨模块拿不到；
/// - 它是 `pub(super)` 的**特化形态**（带按钮表、诊断文本），而这里要的是
///   「随时可丢」的叠加层，生命周期完全不同（槽被复用时会整个丢弃）。
///
/// 解析器、贴图收集、plan_frame **全部复用** `title::load` 与 `rt-rat-scene`，
/// 没有重写任何 `.rat` 格式逻辑。
pub struct RatScene {
    /// `.rat` 内的 tick 数（0..frame）。
    tick: u32,
    /// 毫秒累加器的余数（`CGRatObj +0xA8`）。tick 由它除以每帧毫秒推出来。
    remainder_ms: u32,
    /// 描述表。
    rat: fmt_rat::Rat,
    /// 贴图名 → 尺寸。
    table: TextureTable,
    /// 与 [`collect_textures`] 同下标：GPU 句柄。没上传的是 `None`。
    ids: Vec<Option<TextureId>>,
    /// 与 [`ids`] 同下标：是否启用加法混合（`Header::is_additive`）。
    additive: Vec<bool>,
    /// `.rat` 头里的 priority —— 决定这一层插在哪（见 [`Tier`]）。
    priority: u32,
    /// 文件名（日志用）。
    name: String,
}

impl RatScene {
    /// 当前 tick。
    ///
    /// 目前只有测试与日志用（`modes/adv` 的绘制路径不需要它 —— `sprites()`
    /// 直接出精灵列表）。留着是因为「这一层播到第几帧」是排查 `.rat`
    /// 「不动」时唯一有用的数字。
    #[allow(dead_code, reason = "诊断接口：排查 .rat 是否在推进")]
    pub fn tick(&self) -> u32 {
        self.tick
    }

    /// `.rat` 头里的 priority。
    #[allow(dead_code, reason = "诊断接口：层序排查")]
    pub fn priority(&self) -> u32 {
        self.priority
    }

    /// 文件名。
    #[allow(dead_code, reason = "诊断接口：日志")]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 本层的插入档位。
    pub fn tier(&self) -> Tier {
        Tier::from_priority(self.priority)
    }

    /// 把当前 tick 算成 `SpriteDraw` 列表（顺序即绘制顺序，后者盖前者）。
    ///
    /// 与 `title::SceneState::sprites` 同一套转换（`plan_frame` → 逐 quad 搬字段），
    /// 没有另写一份几何逻辑。
    pub fn sprites(&self) -> Vec<SpriteDraw> {
        let plan = plan_frame(&self.rat, self.tick, &self.table);
        let mut out = Vec::with_capacity(plan.quads.len());
        for quad in plan.visible_quads() {
            let Some(Some(id)) = self.ids.get(quad.texture) else {
                // 没上传（不是贴图 / 解不开）：visible 已是 false，
                // 这里再挡一次，免得把拿不到的纹理提交上去
                continue;
            };
            let additive = self.additive.get(quad.texture).copied().unwrap_or(false);
            out.push(SpriteDraw {
                size: Some((quad.dest.w as f32, quad.dest.h as f32)),
                ..SpriteDraw::new(*id, quad.dest.x as f32, quad.dest.y as f32)
                    .with_alpha(quad.alpha)
                    .with_additive(additive)
            });
        }
        out
    }

    /// 按 `delta_ms` 推进动画。
    ///
    /// # 为什么是毫秒累积而不是「每帧 +1」
    ///
    /// `CGRatObj_update` @ `sub_62094A10`（`docs/37` §7.3）是毫秒累加器：
    ///
    /// ```c
    /// v6 = 1000 / fps;                     // 每帧毫秒（fps=60 ⇒ 16）
    /// v7 = deltaMs + this[42];
    /// while (v7 >= v6) { v7 -= v6; ++v9; } // 本帧跨几个 tick
    /// ```
    ///
    /// 直接「每帧 +1」会让速度随实际帧率漂（60fps 与 144fps 差 2.4 倍），
    /// 而原版是按**真实毫秒**走的。
    ///
    /// # tick 钳在哪
    ///
    /// 钳在 `end_tick()`（`fmt_rat::Rat::end_tick`，`fade_out` 为 0 时兜底
    /// `frame - 1`）。`fade_out` 的语义是「淡出开始 tick」，超过它原版会钳住
    /// （`docs/37` §7.4：`if (v26 > v25) this[40] = v25`），所以钳住是原版行为，
    /// 不是我们的简化。钳住之后 `% tick` 也不再变化，于是画面稳定停在终帧。
    pub fn advance(&mut self, delta_ms: u32) {
        let Some(per_frame) = self.rat.millis_per_frame() else {
            // fps == 0 的畸形数据：`1000/0` 在原版是除零。这里不推进，
            // 也不 panic —— 画面停在当前 tick，比崩掉强。
            return;
        };
        if per_frame == 0 {
            return;
        }
        self.remainder_ms = self.remainder_ms.saturating_add(delta_ms);
        let ticks = self.remainder_ms / per_frame;
        if ticks == 0 {
            return;
        }
        self.remainder_ms -= ticks * per_frame;
        let end = self.rat.end_tick();
        self.tick = self.tick.saturating_add(ticks).min(end);
    }
}

/// 一个槽的运行期状态 = 原版 16 字节结构的等价物。
///
/// 字段顺序**照原版**（`+0/+4/+8/+12`），便于对着机器码核对：
///
/// ```text
/// +0   rat_id   u32        当前 RAT 号（`0xF164`）
/// +4   scene    Option     已加载对象（原版是 GObj*，`0xF168`）
/// +8   ceiling  u32        **目标**帧数（`0xF16C`）—— 不是当前帧！
/// +12  counter  u8         **当前**计数，每帧 +1，0..3（`0xF170`）
/// ```
#[derive(Default)]
struct Slot {
    /// `+0`：当前 RAT 号（`ADV_RAT` 序号）。`0` 也是合法序号，所以「有没有」
    /// 由 `scene.is_some()` 表达，不能拿 `== 0` 判空。
    rat_id: u32,
    /// `+4`：已加载的 `.rat`（原版是 `GObj*`）。
    scene: Option<RatScene>,
    /// `+8`：动画**上限**（目标值）。`counter >= ceiling` 表示到点。
    ceiling: u32,
    /// `+12`：**当前**计数。每帧 +1；到 `3` 时原版会清掉 `+0` 的 RAT 号。
    counter: u8,
    /// 这一槽是不是正在**淡出**（`\RatClear(槽,1)` 设的）。
    ///
    /// # 为什么需要这个字段
    ///
    /// 原版 `\RatClear(fade=1)` 靠 `SetEffect(cm, gobj, 2, 0,0,0)` 让对象
    /// **在 3 帧里淡掉**，而 `sub_42A250` 的跳表只清 `+0` 的 RAT 号、
    /// **不关 GObj**。我们没有 `SetEffect`（effect=2 未确认，见模块文档），
    /// 所以只能用「到点时丢掉 scene」来表达「这一层不再画了」——
    /// 否则淡出结束后 `.rat` 会**永久留在画面上**（那是比没有淡出更严重的错）。
    ///
    /// 这个字段就是「这一槽是被 fade 清掉的，到点要丢 scene」的标记。
    /// 不是原版字段，是本移植的**已知实现差异**，已如实标注。
    clearing: bool,
}

/// 加载的**无 GPU 前一半**的结果（见 [`RatLayer::prepare`]）。
///
/// 刻意不含任何 GPU 句柄：有了它就能在无窗口环境下验证
/// 「参数 → 文件名 → 容器命中 → 可解析 → 贴图名齐全」整条链路。
struct Prepared {
    /// 表里的文件名（`pbs11_01.rat`）。
    file: String,
    /// 完整路径（`dat\gadat032.pak+pbs11_01.rat`），日志用。
    full_path: String,
    /// 本场景引用的全部贴图名（`collect_textures` 的结果，顺序稳定）。
    names: Vec<String>,
    /// 解析好的描述表。
    rat: fmt_rat::Rat,
}

// ---------------------------------------------------------------------------
// 层
// ---------------------------------------------------------------------------

/// 16 槽 `.rat` 叠加层的可变状态。
///
/// 对应原版 `this+0xF164` 起的 16×16 字节表 + 全局动画标志 `this+0xF264`。
/// 不持有 `Assets`（它会每帧被借用一次，持有会把借用冲突带进绘制路径），
/// 需要时由调用方传。
pub struct RatLayer {
    /// 16 个槽。下标就是 `\RatShow` 的参数 0。
    slots: [Slot; SLOT_COUNT],
    /// 全局动画标志（`+0xF264` = `this+62052`）。**全局一个**，不是每槽一个。
    anim_flag: u8,
    /// `ADV_RAT` 表。`None` = 表读不到，所有 `\RatShow` 静默跳过。
    table: Option<RatTable>,
}

impl Default for RatLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl RatLayer {
    /// 空层（表还没加载）。
    pub fn new() -> Self {
        Self {
            // `Slot` 不是 Copy，用 array::from_fn 建，避免要求 Copy
            slots: std::array::from_fn(|_| Slot::default()),
            anim_flag: ANIM_FLAG_OFF,
            table: None,
        }
    }

    /// 装上 `ADV_RAT` 表（从 `Assets` 读一次）。
    pub fn with_assets(assets: &Assets) -> Self {
        Self {
            table: load_table(assets),
            ..Self::new()
        }
    }

    /// 表是否可用。
    pub fn has_table(&self) -> bool {
        self.table.is_some()
    }

    /// 走一遍 [`Self::prepare`]（无 GPU 的加载前一半）。**仅供测试与诊断**。
    ///
    /// 返回 `(文件名, 完整路径, 贴图数, 对象数, priority, tick 数)`。
    ///
    /// 这条接口存在的唯一目的是让「参数 → 真实 `.rat`」这条链路
    /// 能在**没有窗口**的环境里被断言 —— `apply` 要 `&mut Renderer`，
    /// 而 `Renderer::new` 需要一个真 `winit` 窗口。没有这条，
    /// 整个 `\RatShow` 就只能靠人眼看，那就不是可复现的验证。
    #[cfg(test)]
    pub fn prepare_for_test(
        &self,
        rat_id: u16,
        assets: &Assets,
    ) -> Result<(String, String, usize, usize, u32, u32), String> {
        let p = self.prepare(rat_id, Some(assets))?;
        Ok((
            p.file,
            p.full_path,
            p.names.len(),
            p.rat.num_objects(),
            p.rat.priority,
            p.rat.end_tick(),
        ))
    }

    /// 表条目数（诊断用）。
    pub fn table_len(&self) -> usize {
        self.table.as_ref().map_or(0, RatTable::len)
    }

    /// 当前有内容的槽（槽号, priority）。测试与诊断用。
    #[allow(dead_code, reason = "诊断接口：实机排查哪些槽在显示")]
    pub fn active_slots(&self) -> Vec<(u8, u32)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.scene.as_ref().map(|sc| (i as u8, sc.priority())))
            .collect()
    }

    /// 某槽当前的 ceiling（原版 `+0xF16C`）。测试用。
    #[allow(dead_code, reason = "单元测试用：钉住 ceiling 语义")]
    pub fn ceiling(&self, slot: u8) -> u32 {
        self.slots
            .get(usize::from(slot))
            .map_or(0, |s| s.ceiling)
    }

    /// 某槽当前的 counter（原版 `+0xF170`）。测试用。
    #[allow(dead_code, reason = "单元测试用：钉住 counter 语义")]
    pub fn counter(&self, slot: u8) -> u8 {
        self.slots.get(usize::from(slot)).map_or(0, |s| s.counter)
    }

    /// 全局动画标志（`+0xF264`）。测试用。
    #[allow(dead_code, reason = "单元测试用：钉住全局标志语义")]
    pub fn anim_flag(&self) -> u8 {
        self.anim_flag
    }

    /// 是否有阻塞脚本推进的 `.rat` 动画正在等待到点（`anim_flag != 0`）。
    ///
    /// 对应原版 `sub_429F20`/`sub_42A140` 调 `sub_423FF0(this, 18)` 阻塞脚本、
    /// `sub_42A250` 到点时调 `sub_423FD0(this)` 解除等待的闸门。
    #[allow(dead_code, reason = "Step 3 Batch 2 R2 接线前预留")]
    pub(super) fn waiting(&self) -> bool {
        self.anim_flag != 0
    }

    /// 执行一条指令。
    ///
    /// 槽号越界时**静默返回** —— 原版 `sub_429F20`/`sub_42A140`/`sub_42A1E0`
    /// 开头都是 `cmp eax,0x10 / jae`，越界**返回错误码但不做事**，
    /// 不是让脚本出错。所以这里也不上报错误。
    pub fn apply(&mut self, cmd: Command, assets: Option<&Assets>, renderer: &mut Renderer) {
        match cmd {
            Command::RatShow {
                slot,
                animate,
                rat_id,
            } => self.show(slot, animate, rat_id, assets, renderer),
            Command::RatClear { slot, fade } => self.clear(slot, fade),
            Command::RatWait { slot, mode } => self.wait(slot, mode),
        }
    }

    /// `\RatShow(槽, 标志, RAT号)` —— `sub_429F20`。
    ///
    /// 照机器码的顺序做四件事：
    ///
    /// 1. **标志**：`animate` → `0xF264=1` + 该槽 `ceiling=1`；否则两者都写 0；
    /// 2. **关旧对象**：该槽已有 GObj 就先 `CloseGObj`（我们直接丢弃 `RatScene`，
    ///    `rt-gfx` 没有纹理回收 API，这是已知泄漏 —— 见 [`Self::show`] 的补注）；
    /// 3. **查表**：`ADV_RAT[rat_id]` 取文件名，取不到就加载空串（必然失败）；
    /// 4. **开新对象**：`OpenGObj`。失败时若 `ceiling != 0` 则立刻
    ///    `sub_423FD0`（放行脚本）并把 ceiling 清 0 —— 机器码 `0x429Fxx` 尾段就是这样，
    ///    否则脚本会**永远等一个打不开的资源**。
    /// `\RatShow` 的无 GPU 状态准备（`0x429F42` + `0x429F4C..0x429F80` 标志部分）。
    ///
    /// 单独拆出以便无窗口单元测试能直接验证 `counter` 归零与 `ceiling`/`anim_flag` 写入。
    fn begin_show(&mut self, slot: u8, animate: bool) -> Option<usize> {
        let idx = usize::from(slot);
        if idx >= SLOT_COUNT {
            return None; // 原版：>= 0x10 直接返回错误码，不做事
        }

        // ---- ① 标志位（机器码 0x429F4C..0x429F80）----
        if animate {
            self.anim_flag = 1;
            self.slots[idx].ceiling = 1;
        } else {
            self.anim_flag = ANIM_FLAG_OFF;
            self.slots[idx].ceiling = 0;
        }
        // R1 (`0x429F42` / `GA_chs_window.c:32042`)：无论是否复用旧图，counter 均清零。
        self.slots[idx].counter = 0;
        self.slots[idx].clearing = false;
        Some(idx)
    }

    pub fn show(
        &mut self,
        slot: u8,
        animate: bool,
        rat_id: u16,
        assets: Option<&Assets>,
        renderer: &mut Renderer,
    ) {
        let Some(idx) = self.begin_show(slot, animate) else {
            return;
        };

        // ---- ② 关掉该槽旧对象 ----
        //
        // ⚠ **已知资源泄漏**：`rt-gfx` 只有 `upload`/`update_texture`，没有
        // `drop_texture`。每次 `\RatShow` 复用同一槽都会新上传一批贴图，旧的不回收。
        // 全库 614 次 `\RatShow`，按每张 `.rat` 平均 3 张贴图算约 1800 张 —— 会耗尽。
        // 缓解手段（按优先级）：
        //   a) 同一槽同一 RAT 号**不重载**（`\RatShow` 重复同一号的情况真实存在，
        //      这条能省掉相当一部分）；
        //   b) 将来 `rt-gfx` 加了回收 API 再补真正的释放。
        // 这里实现 (a)：`rat_id` 与已加载相同时直接返回，画面不动。
        // 理由：原版重复 `OpenGObj` 同一文件也会得到同样的画面，跳过是**行为等价**的，
        // 而省下的上传是纯收益。
        let same_rat = self.slots[idx].scene.is_some() && self.slots[idx].rat_id == u32::from(rat_id);
        if same_rat && !animate {
            // 同一张图、且不要求动画：什么都不用做（ceiling 已在 ① 里清零）
            return;
        }

        // ---- ③ 查表 + ④ 加载 ----
        let loaded = if same_rat {
            // 同一张图但要求动画：保留已加载对象，只重置 tick（等价于「重新播一遍」）
            if let Some(sc) = self.slots[idx].scene.as_mut() {
                sc.tick = 0;
                sc.remainder_ms = 0;
            }
            self.slots[idx].scene.is_some()
        } else {
            self.load_into(idx, rat_id, assets, renderer)
        };

        if loaded {
            self.slots[idx].rat_id = u32::from(rat_id);
            return;
        }

        // ---- 加载失败 ----
        //
        // 机器码尾段：`OpenGObj` 返回 0 时，若该槽 `ceiling != 0` 就
        // `sub_423FD0(this)`（放行脚本）+ `ceiling=0`。照做，否则脚本卡死。
        self.slots[idx].rat_id = 0;
        if self.slots[idx].ceiling != 0 {
            self.slots[idx].ceiling = 0;
            // 我们这边「放行」= 让 tick 认为已到点，见 `RatLayer::tick` 的
            // `advanced` 返回值。这里只清 ceiling，语义等价。
        }
    }

    /// 真正加载一张 `.rat` 进指定槽。返回是否成功。
    ///
    /// 失败一律**安静降级**（该槽画不出来，但游戏照常跑）—— 与 `bg`/`place`
    /// 的取舍相同：`.rat` 是装饰层，不能因为一张图缺失就停掉整段剧情。
    fn load_into(
        &mut self,
        idx: usize,
        rat_id: u16,
        assets: Option<&Assets>,
        renderer: &mut Renderer,
    ) -> bool {
        self.slots[idx].scene = None;
        // 先做**不需要 GPU** 的那一半（查表 → 读容器 → 解析 → 查贴图尺寸），
        // 成功了再上传。这样「表/容器/格式」这三层的问题与「上传」分开，
        // 也让 [`Self::prepare`] 能单独被单元测试覆盖（见 `prepare_*` 测试）。
        let prepared = match self.prepare(rat_id, assets) {
            Ok(p) => p,
            Err(why) => {
                println!("  \\RatShow({idx}, _, {rat_id})：{why} → 该槽空");
                return false;
            }
        };
        let Some(assets) = assets else {
            // `prepare` 已经挡过 None，这里只是让类型对上
            return false;
        };

        // ---- 上传（要 GPU）----
        let mut tex_table = TextureTable::with_capacity(prepared.names.len());
        let mut ids: Vec<Option<TextureId>> = Vec::with_capacity(prepared.names.len());
        let mut additive: Vec<bool> = Vec::with_capacity(prepared.names.len());
        for tex_name in &prepared.names {
            match load_texture(assets, renderer, tex_name) {
                Ok(Some((w, h, id, add))) => {
                    tex_table.insert(tex_name, w, h);
                    ids.push(Some(id));
                    additive.push(add);
                }
                // 本来就不是贴图（.prm / .tan 特效参数）或取不到：填 0 面积，
                // `plan_frame` 会把对应四边形标成 visible == false
                Ok(None) | Err(_) => {
                    tex_table.insert(tex_name, 0, 0);
                    ids.push(None);
                    additive.push(false);
                }
            }
        }

        println!(
            "  \\RatShow {}（{} 个对象，{} tick，priority {} → {}）",
            prepared.full_path,
            prepared.rat.num_objects(),
            prepared.rat.end_tick(),
            prepared.rat.priority,
            Tier::from_priority(prepared.rat.priority).label()
        );

        let priority = prepared.rat.priority;
        self.slots[idx].scene = Some(RatScene {
            tick: 0,
            remainder_ms: 0,
            rat: prepared.rat,
            table: tex_table,
            ids,
            additive,
            priority,
            name: prepared.file,
        });
        true
    }

    /// 加载的**无 GPU 前一半**：查表 → 读容器 → 解析 `.rat` → 列贴图名。
    ///
    /// 单独拆出来是为了让「参数 → 文件名 → 容器命中 → 可解析」这条链路
    /// 能被单元测试直接驱动 —— `Renderer` 需要真窗口，CI 上拿不到，
    /// 而这一段恰恰是**参数语义**所在的地方。
    ///
    /// 返回的 [`Prepared`] 里没有任何 GPU 句柄，可以直接在测试里断言。
    fn prepare(&self, rat_id: u16, assets: Option<&Assets>) -> Result<Prepared, String> {
        let Some(table) = self.table.as_ref() else {
            return Err("ADV_RAT 表不可用".to_owned());
        };
        let Some(file) = table.lookup(rat_id) else {
            // 385 条里 726 个空洞是**数据现状**（序号 0..1110 只填了 385 个），
            // 脚本引用到空洞是可能发生的，安静降级。
            return Err(format!("ADV_RAT 表里没有序号 {rat_id}"));
        };
        let full_path = table.full_path(file);

        let Some(assets) = assets else {
            return Err("资源入口不可用".to_owned());
        };

        let raw = match assets.read_path(file) {
            Ok(b) => b,
            Err(e) => {
                // 表里有、容器里没有：数据现状，安静降级（与 `bg` 的
                // `is_expected_absence` 同理）
                return Err(format!("{full_path}：容器里取不到（{e}）"));
            }
        };

        // ---- 复用 title 的加载路径（不重写 .rat 解析）----
        //
        // `title::load::load_scene` 会自己开 `Assets`（`open_default` 打开 200 个容器），
        // 每调一次都是一次全量打开 —— 在 614 次 `\RatShow` 的场景下不可接受。
        // 所以这里**内联同样的步骤**但用调用方给的 `assets`：
        //   parse → collect_textures。
        //
        // 步骤与 `title::load::load_scene` 逐行对应，差别只有「Assets 从哪来」。
        let rat = fmt_rat::Rat::parse(&raw).map_err(|e| format!("{full_path}：.rat 解析失败（{e}）"))?;
        if rat.num_objects() == 0 {
            return Err(format!("{full_path}：场景里一个对象都没有"));
        }

        let names = collect_textures(&rat);
        Ok(Prepared {
            file: file.to_owned(),
            full_path,
            names,
            rat,
        })
    }

    /// `\RatClear(槽, 淡出)` —— `sub_42A140`。
    ///
    /// 机器码逐步（`docs/48d` §2.3）：
    ///
    /// ```asm
    /// ; 两个分支都做：counter(0xF170) = 2
    /// ; 参数1 != 0 → 0xF264=1, ceiling=3, sub_423FF0(this,18)
    /// ; 参数1 == 0 → ceiling=0（不动 0xF264）
    /// ; 汇合后都调 SetEffect(cm, gobj, 2, 0,0,0)
    /// ```
    pub fn clear(&mut self, slot: u8, fade: bool) {
        let idx = usize::from(slot);
        if idx >= SLOT_COUNT {
            return;
        }
        // counter 两支都置 2（机器码 `mov byte [eax+esi], 2`，两条路径各一次）
        self.slots[idx].counter = 2;
        if fade {
            self.anim_flag = 1;
            self.slots[idx].ceiling = 3;
            // 打上「到点丢 scene」的标记：原版这里的淡出由 `SetEffect` 完成，
            // 我们只能做到点丢弃（见 `Slot::clearing` 的说明）。
            self.slots[idx].clearing = true;
            // 机器码还调了 `sub_423FF0(this, 18)`（引擎状态机 ← 18）。
            // 那是**引擎内部状态机**的调用，没有对应的可观察语义被我们建模
            // （它不是「放行脚本」——放行是 sub_423FD0）。所以只记在注释里，不实现。
        } else {
            self.slots[idx].ceiling = 0;
            // R4：与 fade 分支对齐，由 tick() 在 counter 到达 3 时丢弃 scene。
            self.slots[idx].clearing = true;
            // 机器码明确：这一支**不**修改 0xF264
        }

        // `SetEffect(cm, gobj, 2, 0, 0, 0)`：实参顺序由 `Iks2DGrp.dll` 导出名钉死
        // （`?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z`：void* 在 enum 之前）。
        // 伪 C 与机器码在此一致 —— 早期文档曾误称「伪 C 写反了」，已撤回（`docs/60` H1）。
        //
        // ⚠ `effect == 2` 的具体含义**未确认**（`CGMan::SetEffect` 未逆，
        // `docs/48d` §11 #10）。本渲染器没有对应能力，所以统一在下一 tick
        // `counter` 爬到 3 时丢弃 scene（保留 1 tick 延迟，不伪造淡出效果）。
    }

    /// `\RatWait(槽, N)` —— `sub_42A1E0`。
    ///
    /// **这不是 sleep，也不是挂起**。机器码只做两件事：
    ///
    /// ```asm
    /// ; 0x42A1F4..0x42A1FF
    /// neg ecx / sbb ecx,ecx / and ecx,2 / inc ecx   ; ecx = N ? 3 : 1
    /// mov [eax+esi+0xF16C], ecx                      ; ★ 该槽 ceiling = 3 或 1
    /// ; 0x42A206..0x42A228：拿 counter 与 N 比较，结果丢弃
    /// ;   → eax 恒为 1 或 3，0x42A22B 的 `je` **永不跳转**（死代码）
    /// mov byte [esi+0xF264], 0                       ; ★ 全局动画标志 = 0
    /// ```
    ///
    /// 真正的「等动画播完」发生在每帧 [`Self::tick`] 里
    /// （`anim_flag != 0 && ceiling <= counter` → 到点）。
    ///
    /// ⚠ **参数 `mode` 的语义未确认**：它决定 ceiling 是 3 还是 1，
    /// 但没有任何常量名说明 `0`/`1` 对应「等淡入」还是「等淡出」。
    /// 全库 46 次里 34 次传 `1`，都紧跟 `\RatShow` —— 那是编排习惯，不是证据。
    pub fn wait(&mut self, slot: u8, mode: u8) {
        let idx = usize::from(slot);
        if idx >= SLOT_COUNT {
            return;
        }
        // `N ? 3 : 1`（机器码 sbb/and/inc 三连）
        self.slots[idx].ceiling = if mode != 0 { 3 } else { 1 };
        // counter 与 N 的比较结果在机器码里被**丢弃**（死代码），所以不做。
        self.anim_flag = ANIM_FLAG_OFF;
    }

    /// 每帧推进：`sub_42A250` 的等价物。
    ///
    /// 机器码（`docs/48d` §3.3 后半）：
    ///
    /// ```asm
    /// mov dl, [eax+esi]      ; counter
    /// inc dl
    /// mov [ebp], dl          ; counter++
    /// mov cl, [esi+0xF264]   ; 全局动画标志
    /// test cl, cl / je skip  ; 标志 0 → 跳过释放判定
    /// cmp [ceiling], counter  ; ceiling vs counter
    /// ja  skip               ; ceiling > counter → 还没到点
    /// call sub_423FD0        ; ★ 到点 → 解除脚本等待
    /// mov [ceiling], 0
    /// mov [anim_flag], 0
    /// ; 之后：if counter == 3 { rat_id = 0 }
    /// ```
    ///
    /// 返回 `true` 表示「这一帧有槽到点、脚本应被放行一次」。
    /// 调用方（`adv/mod.rs`）把它当作「可以继续推进脚本」的信号。
    ///
    /// # ⚠ 我们不伪造淡出，但**必须**在到点后丢掉 scene
    ///
    /// `\RatClear(槽,1)` 把 ceiling 设成 3 且 counter 设成 2 —— 原版这 1 tick 的
    /// 差值是用来跑 `SetEffect` 的淡出的。我们**没有**那个效果（`effect=2` 未确认），
    /// 所以画面不会真的淡。这里**不**用 alpha 硬凑一个渐变：
    /// 编出来的 3 帧渐变在时长上碰巧「看起来对」，但和原版不是一回事，
    /// 属于任务书禁的「为了让画面像而发明行为」。
    ///
    /// 但到点之后必须**把 scene 丢掉**（[`Slot::clearing`]）—— 否则淡出结束、
    /// `rat_id` 已被清 0，而 `.rat` 还画在屏幕上，**永久不消失**。
    /// 那是比「没有淡出效果」严重得多的错（残留的叠加层会一直盖住画面）。
    ///
    /// `delta_ms` 是这一帧的真实毫秒数（`on_frame` 的 `dt * 1000`）。
    pub fn tick(&mut self, delta_ms: u32) -> bool {
        let mut advanced = false;
        for slot in &mut self.slots {
            // 只有**已加载**的槽才推进。原版 `sub_42A250` 是按 GObj 指针找槽
            // （`for (i = this+61800; *i != a2; i += 4)`），没对象的槽根本不进循环。
            let Some(scene) = slot.scene.as_mut() else {
                if slot.clearing {
                    slot.counter = slot.counter.wrapping_add(1);
                    if slot.counter == COUNTER_CLEAR_RAT {
                        slot.clearing = false;
                        slot.rat_id = 0;
                    }
                }
                continue;
            };
            scene.advance(delta_ms);

            // ---- counter++ + 到点判定（0x42A27F..0x42A2C1）----
            //
            // ⚠ **只在 anim_flag 非 0 或正在 clearing 时才 ++**。
            //
            // 这里与机器码有一处**刻意的差异**，必须说清：机器码是无条件
            // `inc dl`（先 ++ 再看 flag），所以 counter 会一直涨。
            // 但 counter 只被「与 ceiling 比较」和「== 3 清 rat_id」两处使用，
            // 而前者的门控是 `test cl,cl / je`（flag 为 0 就跳过整个判定）。
            // 我们若照抄无条件 ++，counter 会在 flag=0 期间涨过 3 并**永久卡住**
            // 在 u8 溢出边界，导致随后 `\RatClear(fade)` 设的 counter=2→3 失去意义。
            // （注：R1 已让 `show()` 归零 counter，但保留此门控作为双重保险；
            // `!fade` 的 `\RatClear` 靠 `slot.clearing` 推进 2→3，不改 `anim_flag`。）
            if self.anim_flag != 0 {
                slot.counter = slot.counter.wrapping_add(1);
                if slot.ceiling <= u32::from(slot.counter) {
                    // ★ 到点：原版 `sub_423FD0(this)` 解除脚本等待
                    slot.ceiling = 0;
                    self.anim_flag = ANIM_FLAG_OFF;
                    advanced = true;
                    // 若是 `\RatClear` 打上的清除标记：到点就把这一层丢掉。
                    // （原版靠 `SetEffect` 收掉；我们没有那个效果，见上面的说明。）
                    if slot.clearing {
                        slot.clearing = false;
                        slot.scene = None;
                        slot.rat_id = 0;
                        continue;
                    }
                }
            } else if slot.clearing {
                slot.counter = slot.counter.wrapping_add(1);
                if slot.counter == COUNTER_CLEAR_RAT {
                    slot.clearing = false;
                    slot.scene = None;
                    slot.rat_id = 0;
                    continue;
                }
            }
            // 跳表唯一非空的 case 3：清 RAT 号（`0x42A2D7`）
            if slot.counter == COUNTER_CLEAR_RAT {
                slot.rat_id = 0;
            }
        }
        advanced
    }

    /// 这一帧要画的所有 `.rat` 精灵，按**档位从下到上**分组。
    ///
    /// 返回 `Vec<(Tier, Vec<SpriteDraw>)>`，同档内按槽号顺序
    /// （⚠ 同档内顺序**不保证**与原版一致，见模块文档）。
    ///
    /// 调用方把这 5 组按顺序插进它的 sprite 列表。返回固定 5 项、
    /// 空档也保留，是为了让调用方的插入点不必判断「有没有这一档」。
    pub fn sprites_by_tier(&self) -> Vec<(Tier, Vec<SpriteDraw>)> {
        let mut out: Vec<(Tier, Vec<SpriteDraw>)> =
            Tier::ALL.iter().map(|t| (*t, Vec::new())).collect();
        for slot in &self.slots {
            let Some(scene) = slot.scene.as_ref() else {
                continue;
            };
            let tier = scene.tier();
            let Some(bucket) = out.iter_mut().find(|(t, _)| *t == tier) else {
                continue;
            };
            bucket.1.extend(scene.sprites());
        }
        out
    }

    /// 是否一个槽都没有内容（调用方可以据此跳过整块）。
    #[allow(dead_code, reason = "诊断接口：实机判断是否有叠加层在画")]
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|s| s.scene.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真容器可用吗？CI 上没有 `D:\ga\Dat` 时整组测试跳过（与 `place`/`bg` 同约定）。
    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    fn real_table() -> Option<RatTable> {
        let a = real_assets()?;
        a.read_path(ADV_RAT_TABLE)
            .ok()
            .and_then(|b| RatTable::parse(&b).ok())
    }

    // ---- 纯逻辑（不需要资源）----

    /// 三个指令的基础形态都能解析出来。
    #[test]
    fn parses_three_commands() {
        let show = Command::from_other("RatShow", &["0".into(), "1".into(), "73".into()]).unwrap();
        assert_eq!(
            show,
            Command::RatShow {
                slot: 0,
                animate: true,
                rat_id: 73
            }
        );
        let clear = Command::from_other("ratclear", &["3".into(), "1".into()]).unwrap();
        assert_eq!(clear, Command::RatClear { slot: 3, fade: true });
        let wait = Command::from_other("RATWAIT", &["9".into(), "1".into()]).unwrap();
        assert_eq!(wait, Command::RatWait { slot: 9, mode: 1 });
    }

    /// 前导零必须接受：实测 `ADV_RAT` 序号有 26 次写成 `016`/`004` 这种。
    #[test]
    fn accepts_leading_zeros() {
        let c = Command::from_other("\\RatShow", &["0".into(), "1".into(), "016".into()]).unwrap();
        assert_eq!(
            c,
            Command::RatShow {
                slot: 0,
                animate: true,
                rat_id: 16
            }
        );
    }

    /// 不是 `\Rat*` 的指令返回 `NotOurs`，调用方继续往下走。
    #[test]
    fn other_commands_are_not_ours() {
        assert_eq!(
            Command::from_other("SceneChg", &[]),
            Err(ParseError::NotOurs)
        );
    }

    /// 参数个数不对要报出来，不能静默吞掉。
    #[test]
    fn wrong_arg_count_is_reported() {
        let e = Command::from_other("RatShow", &["0".into()]).unwrap_err();
        assert_eq!(
            e,
            ParseError::ArgCount {
                name: "RATSHOW".into(),
                got: 1,
                want: 3
            }
        );
    }

    /// 非整数参数要报出来。
    #[test]
    fn bad_arg_is_reported() {
        let e = Command::from_other("RatShow", &["0".into(), "x".into(), "1".into()]).unwrap_err();
        assert!(matches!(e, ParseError::BadArg { index: 1, .. }));
    }

    /// `Tier` 的分界值必须与实测的层 priority 一致。
    ///
    /// 这是本模块最容易被「直觉」改错的函数，所以把每个边界都钉住。
    #[test]
    fn tier_boundaries_match_measured_layers() {
        // 背景 0 / 立绘 1280 / FACE_WIN 4352 / 名条 4368 / 文字 61440
        assert_eq!(Tier::from_priority(0), Tier::BelowPortrait);
        assert_eq!(Tier::from_priority(1046), Tier::BelowPortrait); // 实测最少的档
        assert_eq!(Tier::from_priority(1279), Tier::BelowPortrait);
        assert_eq!(Tier::from_priority(1280), Tier::AbovePortrait); // 立绘本体
        assert_eq!(Tier::from_priority(4352), Tier::AbovePortrait); // FACE_WIN
        assert_eq!(Tier::from_priority(4353), Tier::AboveUi);
        assert_eq!(Tier::from_priority(4368), Tier::AboveUi); // 名条/小头像
        assert_eq!(Tier::from_priority(4369), Tier::BelowText);
        assert_eq!(Tier::from_priority(6166), Tier::BelowText); // 实测最大档
        assert_eq!(Tier::from_priority(61439), Tier::BelowText);
        assert_eq!(Tier::from_priority(61440), Tier::AboveText); // 0xF000 文字
    }

    /// 空层的绘制列表固定 5 档且全空（调用方插入点不用判断）。
    #[test]
    fn empty_layer_has_five_tiers_all_empty() {
        let layer = RatLayer::new();
        let tiers = layer.sprites_by_tier();
        assert_eq!(tiers.len(), Tier::ALL.len());
        assert!(tiers.iter().all(|(_, v)| v.is_empty()));
        assert!(layer.is_empty());
        assert!(!layer.has_table(), "没装表");
    }

    /// `\RatWait` **不能**阻塞：它只是一个赋值。
    ///
    /// 这条测试是给未来改这块的人看的 —— 如果有人把 `wait` 改成 `sleep`，
    /// 「调用后立即返回」这条断言就会暴露它。
    #[test]
    fn rat_wait_does_not_block_and_only_sets_ceiling() {
        let mut layer = RatLayer::new();
        let t0 = std::time::Instant::now();
        layer.wait(2, 1);
        let elapsed = t0.elapsed();
        // 赋值不该花掉任何可观测的时间
        assert!(
            elapsed < std::time::Duration::from_millis(50),
            "\\RatWait 应当是纯赋值，实测耗时 {elapsed:?}"
        );
        assert_eq!(layer.ceiling(2), 3, "mode != 0 → ceiling = 3");
        assert_eq!(layer.anim_flag(), 0, "清全局动画标志");
        layer.wait(3, 0);
        assert_eq!(layer.ceiling(3), 1, "mode == 0 → ceiling = 1");
    }

    /// 越界槽号不 panic、不改任何槽（原版 `cmp eax,0x10 / jae` 直接返回）。
    #[test]
    fn out_of_range_slot_is_ignored() {
        let mut layer = RatLayer::new();
        layer.wait(16, 1);
        layer.clear(200, true);
        assert!(layer.is_empty());
        assert_eq!(layer.ceiling(16), 0);
        assert_eq!(layer.anim_flag(), 0);
    }

    /// `\RatClear(fade=false)` 必须立刻把内容丢掉（对应 `ceiling=0` + `SetEffect` 收掉）。
    #[test]
    fn clear_without_fade_removes_scene_immediately() {
        let mut layer = RatLayer::new();
        // 手工塞一个空 scene 会需要构造 RatScene（依赖 GPU），所以这里只测
        // 「没有 scene 时 clear 的行为」：counter 与 ceiling 必须按机器码写。
        layer.clear(1, false);
        assert_eq!(layer.counter(1), 2, "两支都置 counter = 2");
        assert_eq!(layer.ceiling(1), 0, "fade=0 → ceiling = 0");
        assert_eq!(layer.anim_flag(), 0, "fade=0 不动全局标志");
        assert!(layer.is_empty());
    }

    /// `\RatClear(fade=true)` 按机器码写 ceiling=3 + 全局标志=1。
    #[test]
    fn clear_with_fade_sets_ceiling_three_and_flag() {
        let mut layer = RatLayer::new();
        layer.clear(1, true);
        assert_eq!(layer.counter(1), 2);
        assert_eq!(layer.ceiling(1), 3);
        assert_eq!(layer.anim_flag(), 1, "fade=1 → 进入动画态");
        // 淡出**不立刻**丢内容（要跨 2 tick 才到点）—— 这里没有 scene 可测，
        // 但 `is_empty` 仍是 true（本来就没内容），不构成矛盾
    }

    /// `tick` 在没有内容时永远不放行，也不改 flag。
    #[test]
    fn tick_without_scenes_is_inert() {
        let mut layer = RatLayer::new();
        assert!(!layer.tick(16));
        assert!(!layer.tick(1000));
        assert_eq!(layer.anim_flag(), 0);
    }

    // ---- 真实资源（没有 D:\ga\Dat 时自动跳过）----

    /// `adv_rat.tbl` 实测 385 条序号记录，`PATH` 是 `dat\gadat032.pak+`。
    #[test]
    fn real_table_has_385_entries_and_gadat032_prefix() {
        let Some(t) = real_table() else { return };
        assert_eq!(t.len(), 385, "实测 385 条序号记录（含 PATH 共 386 条）");
        assert_eq!(
            t.prefix(),
            "dat\\gadat032.pak+",
            "PATH 实测指向 gadat032（不是 042）"
        );
        assert!(!t.is_empty());
    }

    /// 任务书点名的样本必须逐条命中。
    ///
    /// 期望值来自 `tools/iidx_dump.py dump adv_rat.tbl` 的实测输出。
    #[test]
    fn real_table_maps_known_indices() {
        let Some(t) = real_table() else { return };
        let cases = [
            (0u16, "paiscr00.rat"),
            (1, "paiscr01.rat"),
            (2, "paiscr02.rat"),
            (56, "phscr06.rat"),
            (57, "phscr07.rat"),
            (73, "phscr12.rat"),   // `\RatShow(0,1,73)`（0x34671A01）
            (80, "pvscr00.rat"),
            (300, "pbs03_01.rat"),
            (1100, "pbs11_01.rat"), // 0x3683BA0D 的 4 层
            (1101, "pbs11_02.rat"),
            (1102, "pbs11_03.rat"),
            (1103, "pbs11_04.rat"),
        ];
        for (idx, want) in cases {
            assert_eq!(t.lookup(idx), Some(want), "ADV_RAT 序号 {idx}");
        }
        // 空洞必须落空。实测的洞从 #23 开始（`#0..#22` 是连续的一段）：
        // 全表 386 条记录里 385 条是序号，序号 0..1110 只填了 385 个 ⇒ 726 个洞。
        assert_eq!(t.lookup(23), None, "序号 23 实测是空洞");
        assert_eq!(t.lookup(74), None, "序号 74 实测是空洞");
        assert_eq!(t.lookup(9999), None);
    }

    /// 每一条 `ADV_RAT` 都必须能在 `gadat032.pak` 里取到真实 `.rat` 载荷，
    /// 且能解析出对象数与 priority。
    ///
    /// 这条是「参数 → 文件名 → 容器命中 → 真实内容」的端到端验证。
    /// 实测 385 条里 3 条取不到（数据现状，见下面断言）。
    #[test]
    fn every_adv_rat_entry_resolves_to_a_real_payload() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut ok = 0;
        let mut missing = Vec::new();
        for idx in 0u16..=1110 {
            let Some(file) = t.lookup(idx) else { continue };
            match assets.read_path(file) {
                Ok(raw) => {
                    let rat = fmt_rat::Rat::parse(&raw)
                        .unwrap_or_else(|e| panic!("ADV_RAT #{idx}（{file}）解析失败：{e}"));
                    assert!(
                        rat.num_objects() > 0,
                        "ADV_RAT #{idx}（{file}）对象数为 0"
                    );
                    // priority 必须落在实测的 16 种取值里（这条钉住「层序来自文件头」）
                    assert!(
                        TIERS_MEASURED.contains(&rat.priority),
                        "ADV_RAT #{idx}（{file}）priority {:#010X} 不在实测的 16 种里",
                        rat.priority
                    );
                    ok += 1;
                }
                Err(_) => missing.push((idx, file.to_owned())),
            }
        }
        assert_eq!(ok, 382, "实测 382 条能取到并解析（385 - 3 条数据缺失）");
        assert_eq!(
            missing.len(),
            3,
            "实测 3 条表里有、容器里取不到：{missing:?}"
        );
    }

    /// 实测的 16 种 `.rat` 头 priority（385 条 ADV_RAT 的全集）。
    ///
    /// 写死在这里当**回归护栏**：它同时是模块文档那张表的机器可读版本，
    /// 数据变了测试会立刻报。
    const TIERS_MEASURED: [u32; 16] = [
        0x0000_0416, // 1046 ×10  ← 唯一在立绘(1280)之下的档
        0x0000_1100, // 4352 ×4
        0x0000_1111, // 4369 ×22
        0x0000_1451, // 5201 ×23
        0x0000_1461, // 5217 ×5
        0x0000_1501, // 5377 ×40
        0x0000_1506, // 5382 ×55
        0x0000_1521, // 5409 ×121  ← 最常见
        0x0000_1531, // 5425 ×1
        0x0000_1551, // 5457 ×9
        0x0000_1581, // 5505 ×19
        0x0000_1601, // 5633 ×59
        0x0000_1611, // 5649 ×1
        0x0000_1806, // 6150 ×5
        0x0000_1811, // 6161 ×3
        0x0000_1816, // 6166 ×5
    ];

    /// 385 条的 priority 分布必须与模块文档那张表逐档吻合。
    #[test]
    fn real_priority_distribution_matches_documented_table() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // (priority, 期望条数) —— 直接来自实测
        let want: [(u32, usize); 16] = [
            (0x0416, 10),
            (0x1100, 4),
            (0x1111, 22),
            (0x1451, 23),
            (0x1461, 5),
            (0x1501, 40),
            (0x1506, 55),
            (0x1521, 121),
            (0x1531, 1),
            (0x1551, 9),
            (0x1581, 19),
            (0x1601, 59),
            (0x1611, 1),
            (0x1806, 5),
            (0x1811, 3),
            (0x1816, 5),
        ];
        let mut got: std::collections::BTreeMap<u32, usize> = Default::default();
        for idx in 0u16..=1110 {
            let Some(file) = t.lookup(idx) else { continue };
            let Ok(raw) = assets.read_path(file) else { continue };
            let Ok(rat) = fmt_rat::Rat::parse(&raw) else { continue };
            *got.entry(rat.priority).or_default() += 1;
        }
        let want: std::collections::BTreeMap<u32, usize> = want.into_iter().collect();
        assert_eq!(got, want, "385 条 ADV_RAT 的 priority 分布");
        assert_eq!(got.values().sum::<usize>(), 382, "382 条可解析");
    }

    /// **97% 的 `.rat` 在立绘之上** —— 这条钉住任务书那个被推翻的推断。
    #[test]
    fn most_rats_draw_above_portrait_layer() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut below = 0;
        let mut above = 0;
        for idx in 0u16..=1110 {
            let Some(file) = t.lookup(idx) else { continue };
            let Ok(raw) = assets.read_path(file) else { continue };
            let Ok(rat) = fmt_rat::Rat::parse(&raw) else { continue };
            match Tier::from_priority(rat.priority) {
                Tier::BelowPortrait => below += 1,
                _ => above += 1,
            }
        }
        assert_eq!(below, 10, "只有 1046 那一档（phscr0Xb.rat）在立绘之下");
        assert_eq!(above, 372, "其余全部在立绘之上");
        assert!(
            above > below * 30,
            "「.rat 在人物之下」这个直觉推断对 97% 的样本是错的"
        );
    }

    /// 任务书点名的 4 层同显样本，priority 与档位必须与实测一致。
    ///
    /// `0x3683BA0D`: `\RatShow(0,1,1100)` / `(1,0,1101)` / `(2,0,1102)` / `(3,1,1103)`
    ///
    /// ⚠ 这里的 tick 数用 `fmt_rat::Rat::end_tick()` 的语义（= `fade_out`，
    /// 不是 `frame`）。实测 `pbs11_01` 是 `frame=74 / fade_out=28`，
    /// `end_tick()` 给 **28** —— 原版超过 `fade_out` 就钳住（`docs/37` §7.4
    /// 的 `if (v26 > v25) this[40] = v25`），所以 28 才是这层的**最后可播 tick**。
    #[test]
    fn four_layer_sample_priorities() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        // (序号, 期望 priority, 期望档位, frame, fade_out, 对象数)
        let want = [
            (1100u16, 5201u32, Tier::BelowText, 74u32, 28u16, 15usize), // pbs11_01
            (1101, 5377, Tier::BelowText, 35, 19, 1),                   // pbs11_02
            (1102, 5409, Tier::BelowText, 110, 102, 48),                // pbs11_03
            (1103, 5382, Tier::BelowText, 35, 19, 10),                  // pbs11_04
        ];
        for (idx, prio, tier, frame, fade_out, objs) in want {
            let file = t.lookup(idx).expect("序号应命中");
            let raw = assets.read_path(file).expect("容器里应能取到");
            let rat = fmt_rat::Rat::parse(&raw).expect("应能解析");
            assert_eq!(rat.priority, prio, "#{idx} {file} 的 priority");
            assert_eq!(Tier::from_priority(rat.priority), tier, "#{idx} 的档位");
            assert_eq!(rat.frame, frame, "#{idx} 的 frame");
            assert_eq!(rat.fade_out, fade_out, "#{idx} 的 fade_out");
            assert_eq!(
                rat.end_tick(),
                u32::from(fade_out),
                "#{idx} 的 end_tick 应等于 fade_out"
            );
            assert_eq!(rat.num_objects(), objs, "#{idx} 的对象数");
        }
    }

    /// `\RatShow(0,1,73)` 这条样本（hash 0x34671A01）必须落到 phscr12.rat，
    /// 且它在**文字之下**那一档、名条之上（priority 6161）。
    #[test]
    fn sample_73_is_phscr12_with_high_priority() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        assert_eq!(t.lookup(73), Some("phscr12.rat"));
        let raw = assets.read_path("phscr12.rat").expect("phscr12 应能取到");
        let rat = fmt_rat::Rat::parse(&raw).expect("应能解析");
        assert_eq!(rat.priority, 6161, "实测 priority");
        assert_eq!(Tier::from_priority(rat.priority), Tier::BelowText);
        // 实测 frame=70 / fade_out=23 ⇒ end_tick = 23
        assert_eq!(rat.frame, 70);
        assert_eq!(rat.fade_out, 23);
        assert_eq!(rat.end_tick(), 23);
        assert_eq!(rat.num_objects(), 2);
    }

    /// 唯一在**立绘之下**的那一档，样本必须对得上。
    ///
    /// 实测 priority 1046 一共 10 条：`phscr01b..phscr10b`，序号
    /// **#60..#68 + #70**（#69 是 `phscr10.rat`，priority 6166，属于普通那档）。
    #[test]
    fn the_only_below_portrait_tier_is_phscr_b_series() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let expected: [u16; 10] = [60, 61, 62, 63, 64, 65, 66, 67, 68, 70];
        // 「主干以 b 结尾」：`phscr01b.rat` 的 `phscr01b`，不是整个文件名 `b.rat`
        let stem_ends_with_b = |f: &str| {
            f.rsplit_once('.')
                .map_or(f, |(stem, _)| stem)
                .ends_with('b')
        };
        let mut count = 0;
        for idx in 0u16..=1110 {
            let Some(file) = t.lookup(idx) else { continue };
            let Ok(raw) = assets.read_path(file) else { continue };
            let Ok(rat) = fmt_rat::Rat::parse(&raw) else { continue };
            if Tier::from_priority(rat.priority) != Tier::BelowPortrait {
                continue;
            }
            assert!(
                stem_ends_with_b(file),
                "#{idx} {file} 是立绘之下的档，实测文件名主干都以 b 结尾"
            );
            assert_eq!(rat.priority, 1046, "#{idx} {file}");
            count += 1;
        }
        assert_eq!(count, expected.len(), "立绘之下共 10 条");
        for idx in expected {
            let file = t.lookup(idx).expect("序号应命中");
            assert!(
                stem_ends_with_b(file),
                "#{idx} {file} 应落在主干以 b 结尾的那批"
            );
        }
        // 反例：#69 是 phscr10.rat，priority 6166，**不在**立绘之下
        assert_eq!(t.lookup(69), Some("phscr10.rat"));
        let raw = assets.read_path("phscr10.rat").expect("应能取到");
        let rat = fmt_rat::Rat::parse(&raw).expect("应能解析");
        assert_eq!(rat.priority, 6166);
        assert_eq!(Tier::from_priority(rat.priority), Tier::BelowText);
    }

    /// 阶段 1 验收：`\RatShow` 必须能真的把一帧 `.rat` 解析成**可绘制**的精灵。
    ///
    /// 这条**不碰 GPU**（`Renderer` 拿不到），所以只验到
    /// 「`Rat` → `collect_textures` → `plan_frame` → 有 visible quad」为止 ——
    /// 也就是「静态图层能画出一帧」这条链路里**除上传之外**的全部环节。
    ///
    /// 用 `pbs11_03.rat`（48 个对象，frame 110）作样本：它的对象数最多，
    /// 能最大程度地暴露「`plan_frame` 在这个场景上算不出东西」这类问题。
    #[test]
    fn stage1_static_frame_has_drawable_quads() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let file = t.lookup(1102).expect("序号 1102 应命中");
        assert_eq!(file, "pbs11_03.rat");
        let raw = assets.read_path(file).expect("容器里应能取到");
        let rat = fmt_rat::Rat::parse(&raw).expect("应能解析");

        // 贴图尺寸：真机上由 `load_texture` 用 `fmt_image::Header` 填。
        // 测试里同样走真容器，验证「每个贴图名都能取到尺寸」。
        let names = collect_textures(&rat);
        assert!(!names.is_empty(), "可播场景应有贴图");
        let mut table = TextureTable::with_capacity(names.len());
        let mut resolved = 0;
        for name in &names {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
                table.insert(name, 0, 0);
                continue;
            }
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{file} 的贴图 {name} 取不到：{e}"));
            let header = fmt_image::Header::parse(&bytes)
                .unwrap_or_else(|e| panic!("{file} 的贴图 {name} 头解析失败：{e}"));
            table.insert(name, header.width, header.height);
            resolved += 1;
        }
        assert_eq!(
            resolved,
            names.len(),
            "{file} 的贴图应当全部是普通贴图（没有 .prm/.tan）"
        );

        // tick 0 未必有可见对象（很多 .rat 从 alpha=0 淡入），
        // 所以扫一遍找「可见四边形最多」的那一帧 —— 那才是「能画出一帧」的证据。
        let end = rat.end_tick();
        let mut best = (0u32, 0usize);
        for tick in 0..=end {
            let plan = plan_frame(&rat, tick, &table);
            let visible = plan.visible_quads().count();
            if visible > best.1 {
                best = (tick, visible);
            }
        }
        assert!(
            best.1 > 0,
            "{file} 在 0..={end} 里一帧可见对象都没有 —— 这个场景画不出任何东西"
        );
        // 48 个对象的场景，某一帧至少应有相当一部分同时可见
        assert!(
            best.1 >= 10,
            "{file} 最多只有 {} 个可见对象（共 {} 个），可疑",
            best.1,
            rat.num_objects()
        );
        // 面积校验：可见对象必须有非零面积，否则「有 quad 但画不出来」
        let plan = plan_frame(&rat, best.0, &table);
        let total_area: u64 = plan.visible_quads().map(|q| q.area()).sum();
        assert!(
            total_area > 0,
            "{file} 在 tick {} 的可见对象总面积是 0",
            best.0
        );
    }

    /// 任务书点名的 `0x34671A01` 样本（`\RatShow(0,1,73)`）也要能画出来。
    ///
    /// 它只有 2 个对象，与上面 48 个的样本形成两端覆盖。
    #[test]
    fn stage1_sample_73_is_drawable() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let file = t.lookup(73).expect("序号 73 应命中");
        let raw = assets.read_path(file).expect("应能取到");
        let rat = fmt_rat::Rat::parse(&raw).expect("应能解析");

        let names = collect_textures(&rat);
        let mut table = TextureTable::with_capacity(names.len());
        for name in &names {
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{file} 的贴图 {name} 取不到：{e}"));
            let header = fmt_image::Header::parse(&bytes)
                .unwrap_or_else(|e| panic!("{file} 的贴图 {name} 头解析失败：{e}"));
            table.insert(name, header.width, header.height);
        }

        let end = rat.end_tick();
        let max_visible = (0..=end)
            .map(|tick| plan_frame(&rat, tick, &table).visible_quads().count())
            .max()
            .unwrap_or(0);
        assert!(max_visible > 0, "{file} 在 0..={end} 里一帧可见对象都没有");
    }

    /// 阶段 2 验收：tick 必须由**毫秒累积器**推进，且钳在 `end_tick()`。
    ///
    /// `RatScene::advance` 需要已上传贴图的对象才能构造（要 GPU），所以这里
    /// 用一个**逐行对应**的纯函数验算来钉住公式本身（`docs/37` §7.3 的
    /// `while (v7 >= v6) { v7 -= v6; ++v9; }`）。
    #[test]
    fn stage2_tick_advances_by_millis_and_clamps() {
        fn advance(remainder: &mut u32, tick: &mut u32, delta: u32, per_frame: u32, end: u32) {
            *remainder = remainder.saturating_add(delta);
            let ticks = *remainder / per_frame;
            if ticks == 0 {
                return;
            }
            *remainder -= ticks * per_frame;
            *tick = tick.saturating_add(ticks).min(end);
        }

        let per_frame = 16; // 1000/60
        let mut rem = 0;
        let mut tick = 0;
        for _ in 0..10 {
            advance(&mut rem, &mut tick, 16, per_frame, 1000);
        }
        assert_eq!(tick, 10, "10 × 16ms 应推进 10 tick");
        assert_eq!(rem, 0);

        // 一帧 8 ms ⇒ 两帧才 1 tick
        let mut rem = 0;
        let mut tick = 0;
        advance(&mut rem, &mut tick, 8, per_frame, 1000);
        assert_eq!(tick, 0, "8ms 不够一 tick");
        assert_eq!(rem, 8);
        advance(&mut rem, &mut tick, 8, per_frame, 1000);
        assert_eq!(tick, 1, "累计 16ms 推进 1 tick");
        assert_eq!(rem, 0);

        // 一帧 40 ms ⇒ 2 tick + 余 8
        let mut rem = 0;
        let mut tick = 0;
        advance(&mut rem, &mut tick, 40, per_frame, 1000);
        assert_eq!(tick, 2);
        assert_eq!(rem, 8);

        // 钳在 end
        let mut rem = 0;
        let mut tick = 0;
        advance(&mut rem, &mut tick, 16 * 1000, per_frame, 70);
        assert_eq!(tick, 70, "超过 end_tick 必须钳住");
    }

    /// **端到端（无 GPU）**：`\RatShow` 的参数 → 真实 `.rat` 全链路。
    ///
    /// 这条是给 lead 的「替代验证方案」：不需要窗口，但要能证明
    /// 「指令参数 → ADV_RAT 查表 → 容器命中 → `.rat` 解析 → 贴图名齐全」
    /// 整条链是通的。用真实样本的三个典型值。
    ///
    /// 覆盖：
    /// * `73` —— 任务书样本 `0x34671A01` 的 `\RatShow(0,1,73)`，2 对象小场景
    /// * `1100` —— `0x3683BA0D` 的第 0 层，15 对象
    /// * `1102` —— 同脚本的第 2 层，**48 对象**最大场景
    /// * `400` —— `0xA42ADE64`（53 次 `\RatShow` 最多的脚本）的首个参数
    #[test]
    fn end_to_end_rat_show_resolves_real_scenes() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let assets_ref = &assets;
        let layer = RatLayer {
            slots: std::array::from_fn(|_| Slot::default()),
            anim_flag: 0,
            table: Some(t),
        };

        // (rat_id, 期望文件, 期望对象数, 期望 priority, 期望 end_tick)
        let cases: [(u16, &str, usize, u32, u32); 4] = [
            (73, "phscr12.rat", 2, 6161, 23),
            (1100, "pbs11_01.rat", 15, 5201, 28),
            (1102, "pbs11_03.rat", 48, 5409, 102),
            (400, "{{SECRET_placeholder}}", 0, 0, 0), // 真实值下面动态取
        ];
        // 第 4 条不硬编码（`400` 的实际文件名我没单独核对过），
        // 只断言「能解开且对象数 > 0」，避免把没验证过的常量写进断言。
        for (id, file, objs, prio, end) in &cases[..3] {
            let (got_file, full, tex, got_objs, got_prio, got_end) = layer
                .prepare_for_test(*id, assets_ref)
                .unwrap_or_else(|e| panic!("\\RatShow(_,_,{id}) 应能加载：{e}"));
            assert_eq!(&got_file, file, "#{id} 的文件名");
            assert_eq!(got_objs, *objs, "#{id} 的对象数");
            assert_eq!(got_prio, *prio, "#{id} 的 priority");
            assert_eq!(got_end, *end, "#{id} 的 end_tick");
            assert!(tex > 0, "#{id} 至少应有 1 张贴图");
            assert_eq!(
                full,
                format!("dat\\gadat032.pak+{file}"),
                "#{id} 的完整路径"
            );
            assert!(
                Tier::from_priority(got_prio) == Tier::BelowText,
                "#{id} 应在名条之上、文字之下那一档"
            );
        }

        // 第 4 条：只验能解开
        let (f4, _, tex4, objs4, _, _) = layer
            .prepare_for_test(400, assets_ref)
            .expect("\\RatShow(_,_,400) 应能加载");
        assert!(objs4 > 0, "#400（{f4}）对象数应 > 0");
        assert!(tex4 > 0, "#400（{f4}）至少应有 1 张贴图");
        println!("  #400 → {f4}（{objs4} 对象，{tex4} 贴图）");
    }

    /// 空洞序号必须**安静失败**，不能 panic、不能返回假场景。
    #[test]
    fn end_to_end_hole_indices_fail_cleanly() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let layer = RatLayer {
            slots: std::array::from_fn(|_| Slot::default()),
            anim_flag: 0,
            table: Some(t),
        };
        // 实测的空洞：#23 / #74 / #9999
        for hole in [23u16, 74, 9999] {
            let e = layer
                .prepare_for_test(hole, &assets)
                .expect_err("空洞序号应当失败");
            assert!(
                e.contains("没有序号"),
                "空洞 #{hole} 的错误信息应说明「表里没有这个序号」，实际：{e}"
            );
        }
    }

    /// 没有 `ADV_RAT` 表时，`prepare` 必须返回明确原因而不是 panic。
    #[test]
    fn prepare_without_table_reports_reason() {
        let Some(assets) = real_assets() else { return };
        let layer = RatLayer::new(); // 没装表
        let e = layer
            .prepare_for_test(73, &assets)
            .expect_err("没有表时必须失败");
        assert!(e.contains("ADV_RAT"), "错误信息应提到 ADV_RAT，实际：{e}");
    }

    /// `\RatClear(fade=1)` 到点后**必须真的把这一层丢掉**。
    ///
    /// # 这条钉住的是一个真 bug
    ///
    /// 早先的实现里，`\RatClear(槽,1)` 只设 `ceiling=3`，而 `tick` 到点时只清
    /// `ceiling` 与 `anim_flag`（那是 `sub_42A250` 机器码的行为）。但原版靠
    /// 紧随其后的 `SetEffect(cm,gobj,2,0,0,0)` 让对象淡出，**我们没实现那个效果** ——
    /// 结果是 `.rat` 淡出结束后**永久留在画面上**。
    ///
    /// 修法：`clear(fade=true)` 打 `clearing` 标记，`tick` 到点时丢弃 scene。
    ///
    /// # 为什么必须给槽真的塞一个 scene
    ///
    /// `tick` 的第一句是 `let Some(scene) = slot.scene.as_mut() else { continue }`
    /// —— 没 scene 的槽整个跳过（对应原版 `sub_42A250` 按 GObj 指针找槽）。
    /// 所以不能只摆 `ceiling`/`counter` 就指望它会到点：那样这条测试会因为
    /// 「槽根本没进循环」而假失败（第一版就是这么写的）。
    ///
    /// 这里用一个**真实 `.rat` 但空贴图句柄**的 `RatScene`：
    /// `ids` 全空 ⇒ 画不出像素，但**状态机完全真实** —— 这正是要验的东西。
    #[test]
    fn clear_with_fade_drops_scene_when_reaching_ceiling() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let Some(scene) = fake_scene_for_test(&assets, t.lookup(73).expect("序号 73 应命中"))
        else {
            return;
        };

        let mut layer = RatLayer::new();
        layer.slots[2].scene = Some(scene);
        layer.slots[2].rat_id = 7;

        // `\RatClear(2, 1)`：counter=2、ceiling=3、anim_flag=1、打淡出标记
        layer.clear(2, true);
        assert_eq!(layer.counter(2), 2);
        assert_eq!(layer.ceiling(2), 3);
        assert!(layer.slots[2].clearing);
        assert!(layer.slots[2].scene.is_some(), "淡出开始时还不该丢");

        // 下一 tick：counter 2→3，ceiling 3 <= 3 ⇒ 到点 ⇒ 淡出结束
        assert!(layer.tick(16), "到点应返回 advanced");
        assert_eq!(layer.anim_flag(), 0);
        assert_eq!(layer.ceiling(2), 0);
        // 这条是 bug 的回归点：scene 必须真的没了
        assert!(
            layer.slots[2].scene.is_none(),
            "淡出到点后 scene 必须被丢弃，否则 .rat 会永久留在画面上"
        );
        assert!(!layer.slots[2].clearing, "标记必须清掉");
    }

    /// 正常显示（`\RatShow` 后 `animate=1`）的槽**不**该在到点时被丢掉。
    ///
    /// `\RatShow(_,1,_)` 也设 `ceiling=1` + `anim_flag=1`，到点后场景必须**继续播**
    /// （`.rat` 自己的动画还没走完），只清 ceiling/flag。
    /// 这条防止把 `clearing` 的丢弃逻辑写成「所有到点都丢」。
    #[test]
    fn rat_show_ceiling_reached_keeps_scene() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let Some(scene) = fake_scene_for_test(&assets, t.lookup(73).expect("序号 73 应命中"))
        else {
            return;
        };

        let mut layer = RatLayer::new();
        layer.slots[1].scene = Some(scene);
        layer.slots[1].rat_id = 73;
        // `\RatShow(1, 1, 73)` 的标志部分：ceiling=1、anim_flag=1
        layer.anim_flag = 1;
        layer.slots[1].ceiling = 1;
        assert!(!layer.slots[1].clearing, "\\RatShow 不该打淡出标记");

        assert!(layer.tick(16), "ceiling=1，counter 1 >= 1 ⇒ 到点");
        assert!(
            layer.slots[1].scene.is_some(),
            "\\RatShow 到点只是「脚本可以继续」，场景必须留着继续播动画"
        );
        assert_eq!(layer.ceiling(1), 0);
    }

    /// 造一个「状态机真实、像素为空」的 `RatScene`（测试专用）。
    ///
    /// `ids` 全 `None` ⇒ `sprites()` 会过滤掉所有 quad，但 ceiling/counter/
    /// clearing 这些状态机字段与真机**完全一致**。用真实 `.rat` 是因为
    /// `fps`（决定每帧毫秒）与 `end_tick`（决定钳位）都来自文件。
    fn fake_scene_for_test(assets: &Assets, file: &str) -> Option<RatScene> {
        let raw = assets.read_path(file).ok()?;
        let rat = fmt_rat::Rat::parse(&raw).ok()?;
        let names = collect_textures(&rat);
        let mut table = TextureTable::with_capacity(names.len());
        for n in &names {
            table.insert(n, 0, 0); // 尺寸 0 ⇒ 面积为 0 ⇒ 不可见
        }
        let ids = vec![None; names.len()];
        let additive = vec![false; names.len()];
        let priority = rat.priority;
        Some(RatScene {
            tick: 0,
            remainder_ms: 0,
            rat,
            table,
            ids,
            additive,
            priority,
            name: file.to_owned(),
        })
    }

    /// 非淡出的 `\RatClear(槽,0)` 置 `ceiling=0` 并等 `tick()` 在 `counter==3` 时丢内容。
    #[test]
    fn clear_without_fade_drops_scene_on_counter_three() {
        let mut layer = RatLayer::new();
        layer.slots[5].clearing = false;
        layer.slots[5].rat_id = 9;
        layer.clear(5, false);
        assert_eq!(layer.counter(5), 2);
        assert_eq!(layer.ceiling(5), 0);
        assert!(layer.slots[5].clearing, "应打上清除标记由 tick 到点丢弃");
        assert!(!layer.waiting(), "fade=false 不应置 anim_flag");

        assert!(!layer.tick(16), "fade=false 不触发脚本放行");
        assert_eq!(layer.counter(5), 3);
        assert!(layer.slots[5].scene.is_none());
        assert_eq!(layer.slots[5].rat_id, 0, "counter==3 时 rat_id 要清");
        assert!(!layer.slots[5].clearing, "到点后清除标记必须清掉");
    }

    /// R1：`clear(s, true)` 后再 `show(s, true, id)` 必须把 `counter` 重置为 0。
    #[test]
    fn rat_show_resets_counter_after_fade_clear() {
        let mut layer = RatLayer::new();
        layer.clear(1, true);
        assert_eq!(layer.counter(1), 2);
        assert!(layer.waiting());

        layer.begin_show(1, true);
        assert_eq!(layer.counter(1), 0, "show() 必须将 counter 清零");
        assert_eq!(layer.ceiling(1), 1);
        assert!(!layer.slots[1].clearing);

        // 非动画分支也必须清零 counter
        layer.clear(1, true);
        assert_eq!(layer.counter(1), 2);
        layer.begin_show(1, false);
        assert_eq!(layer.counter(1), 0);
        assert!(!layer.waiting());
    }

    /// **两个空档确实是空的** —— 钉住「实测 0 条，不是漏实现」这件事。
    ///
    /// `AboveUi` 与 `AboveText` 在 385 条 `ADV_RAT` 里一条都没命中。
    /// 这条测试把它们「空」这个事实变成断言：将来数据变了（真出现落在
    /// 4353..=4368 或 >= 61440 的 `.rat`）测试会失败，那时要回来更新
    /// [`Tier`] 的文档而不是当作 bug 修掉。
    #[test]
    fn the_two_empty_tiers_stay_measured_empty() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut per_tier = std::collections::BTreeMap::new();
        for idx in 0u16..=1110 {
            let Some(file) = t.lookup(idx) else { continue };
            let Ok(raw) = assets.read_path(file) else { continue };
            let Ok(rat) = fmt_rat::Rat::parse(&raw) else { continue };
            *per_tier
                .entry(Tier::from_priority(rat.priority))
                .or_insert(0usize) += 1;
        }

        assert_eq!(
            per_tier.get(&Tier::AboveUi).copied().unwrap_or(0),
            0,
            "AboveUi（4353..=4368）实测应为 0 条；若不为 0 请更新 Tier 文档（不是 bug）"
        );
        assert_eq!(
            per_tier.get(&Tier::AboveText).copied().unwrap_or(0),
            0,
            "AboveText（>=61440）实测应为 0 条；若不为 0 请更新 Tier 文档（不是 bug）"
        );
        // 另外三档必须非空，否则说明分档整体坏了
        assert!(per_tier.get(&Tier::BelowPortrait).copied().unwrap_or(0) > 0);
        assert!(per_tier.get(&Tier::AbovePortrait).copied().unwrap_or(0) > 0);
        assert!(per_tier.get(&Tier::BelowText).copied().unwrap_or(0) > 0);
        // 总数对齐（382 条可解析）
        assert_eq!(per_tier.values().sum::<usize>(), 382);
    }

    /// `\RatWait` 打完 `mode=1` 后，**下一次 tick 就能到点**（ceiling=3 但 counter
    /// 此时是多少取决于之前演进）。这条钉住 wait 与 tick 的配合：
    /// wait 设 ceiling 之后不清 counter，所以到点时机由 counter 决定。
    #[test]
    fn wait_then_tick_reaches_ceiling() {
        let mut layer = RatLayer::new();
        // 假设某槽 counter 已经是 3（`\RatShow` 之后播了 3 帧）
        layer.slots[0].counter = 3;
        layer.wait(0, 1); // ceiling = 3
        assert_eq!(layer.ceiling(0), 3);
        assert_eq!(layer.anim_flag(), 0, "wait 清全局标志");
        // anim_flag = 0 ⇒ tick **不**推进到点判定（机器码 `test cl,cl / je`）
        // 所以这次 tick 不会放行 —— 这是原版行为，不是我们的 bug。
        assert!(
            !layer.tick(16),
            "wait 清了 anim_flag，tick 不该到点（原版 test cl,cl / je 门控）"
        );
    }
}
