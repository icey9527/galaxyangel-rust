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
//! | +12 | `0xF170` | **counter**（每条 **0x4845** 消息 +1 —— `.rat` 到 `fade_in`/`fade_out` 时发；见 docs/157） |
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
//! ## 2026-12-17 更正：UI 不是一个 priority 档（见 docs/128）
//!
//! 上面那张表把「UI」当成一档、`BelowText` 说成「选项/文字之前」，
//! 但 **UI 窗口/按钮的 priority 实测横跨 4352..6418**：`TALK_WIN` 4368、
//! A 组按钮 4384..4386、`BS_WIN`/`TELOP_WIN` 6400、B/C 组按钮 6416..6418、
//! 文字 61440（T32 头 + `ui_layout.rs:88-96` + `ui_buttons.rs:26-36`）。
//! 所以 `Tier::BelowText` 的 5201..6166 **必须插在 A 组按钮之后、BS_WIN(6400)
//! 与文字(61440) 之前**，不能统一放在全部 UI 之后（旧 `build_sprites` 就是这样，
//! 导致 5201 的 `pbs11_*` Briefing 面板盖住 Backlog 的 BS_WIN）。
//! 现在 `AdvScene::build_sprites` 改用 [`RatLayer::sprites_in_priority_range`]
//! 按真实 priority 区间逐段插入 UI 各段之间；`Tier` 枚举/`sprites_by_tier`
//! 保留给旧测试与诊断，不再被 `build_sprites` 使用。`Tier` 的边界值没变。
//!
//! 另：`CGRatObj::Update` / ADV 的 Update 都**没有** Ctrl ×10 ——
//! `\RatShow` 的 `.rat` 动画在原版不随 Ctrl 加速（证据与全量 Ctrl 清点见
//! docs/128），所以 [`RatLayer::tick`] 的 `delta_ms` **不要**乘 10。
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
//! 本模块照做（[`RatScene::advance`]），否则 60 fps 下的速度会随帧率漂。
//!
//! # ★ 双时间轴：`effect_tick`（**冻结在 `fade_in`**）与 `loop_tick`（永远在动）
//!
//! 这是本模块 2026-12-10 修正的核心缺陷。原版 `CGRatObj` 里其实是**两个播放头**：
//!
//! | 字段 | 名字 | 行为 | 谁在用 |
//! |---|---|---|---|
//! | `+0xA0` | `effect_tick` | `0 → 钳在 `+0x98`（= `fade_in`）→ **冻结**` | 普通对象（`state & 8 == 0`） |
//! | `+0xA4` | `loop_tick` | 每帧推进、`% +0x94`（`frame`）取模，**永远在动** | 循环对象（`state & 8 != 0`） |
//!
//! 机器码（`sub_62094A10`）关键三处：
//!
//! ```asm
//! 0x62094A8B: test byte ptr [esi+7Ch], 8 ; bit3 = 淡入已完成
//!             jz   loc_62094BD4          ; 没置位才走下面的播放头逻辑
//!             ; ★ 置位 ⇒ 整段 effect 播放头逻辑被跳过 ⇒ 普通对象不再被采样
//! loc_62094B5B: test cl, 8               ; 对象 state bit3
//!             jz   ...                   ; 非循环对象跳过
//!             mov  ecx, [esi+0A4h]       ; ★ 循环对象吃 loop_tick
//! loc_62094CBD: test cl, 8 / jnz ...     ; 循环对象**不**再按 effect_tick 采样
//!             mov  ecx, [esi+0A0h]       ; ★ 普通对象吃 effect_tick
//! ```
//!
//! 「钳在 `fade_in`」发生在 `loc_62094BA6` 段（bit1「正在淡入」置位时
//! `cmp 播放头+ticks, [esi+98h]` → `jl` 没到就继续 / 否则 `or al,4` 并
//! `mov [esi+0A0h], ecx` 钳住），随后 `loc_62094D00` 段把 bit2 换成 bit3 并
//! `PostMessage(0x4845)`（= `RAT_EFFECT_FINISHED`）。
//!
//! ## 本模块之前错在哪（2026-12-10 修复）
//!
//! 旧实现只有**一个** `tick`，钳在 [`fmt_rat::Rat::end_tick`]（= `fade_out`），
//! 于是 `\RatShow` 之后播放头**冲过 `.rat` 自己写的静止帧**，走进作者写的淡出段，
//! 停在 `fade_out` 那一帧 —— 那一帧关键帧 alpha 已经是 0，表现成
//! 「淡入 → 亮一下 → 永久消失」。`0130.scn` 槽 0（`pbs01_21.rat`，作战面板
//! `pbwin06.t32`，`fade_in=12 / fade_out=28`）就是这样丢的：
//! t12 alpha = 255，t27 起 = 0。
//!
//! 另外旧实现让循环对象也吃那根被钳死的 tick（`plan_frame` 单时间轴），
//! 所以「永远在动」的 14 个标记点也一起定格了 —— 现在走
//! [`rt_rat_scene::plan_frame_dual`]。
//!
//! ## 淡出段（`fade_in..fade_out`）只在 `\RatClear` 之后播
//!
//! `SetEffect(2)`（`sub_620947B0` 的 e==2 分支）把 `flags = (flags & 0xFFFFFFF4) | 0x10`
//! 并且 **`mov [esi+0A0h], [esi+98h]`** —— 播放头被**设成 `fade_in`**，
//! 从那里开始朝 `fade_out` 走。`\RatShow` 期间根本不该进入这一段。
//!
//! # 已知缺口：`0x429F4C..0x429F80` 帧表注册段未实现
//!
//! `sub_429F20` 在 `0x429F4C..0x429F80`（`GA_chs_window.c:32035–32041`）会查询
//! `.rat` 管理器并调用 `sub_42A360`（检查空槽）与 `sub_42B210(this, 1)`，
//! 往帧表写 `4` 或 `0`（决定是否参与本帧 `GOBJ_EFFECT` 混合档）。
//! 该段（含 `sub_42A360`/`sub_42B210`）尚未逆向。
//!
//! ⚠ 2026-12-10 更新：`SetEffect(1)`/`SetEffect(2)` 的**对象级**效果已经按
//! [`RatScene`] 的状态机实现了（淡入到 `fade_in` 冻结、`\RatClear` 后才播
//! `fade_in..fade_out`）。仍未实现的是**这一段**：往宿主帧表写 `4`/`0`
//! 决定该对象是否参与本帧 `GOBJ_EFFECT` 混合档 —— 那是 `CGMan` 侧的合成策略，
//! 与 `.rat` 自己的播放头无关。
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

use std::collections::{BTreeMap, HashMap};

use rt_gfx::{Renderer, SpriteDraw, TextureId};
use rt_rat_scene::{
    collect_textures, plan_frame_dual_with_prm, scaled_variant_size, variant_name,
    variant_origin_offset, FocusChange, PrmTable, RatButtonManager, TextureTable,
    VisualAvailability,
};

use crate::assets_source::Assets;

/// **`fmt-image` 直接解不出来**的扩展名：`.prm` 是特效参数；`.tan` 是容器
/// （TAN 头 + 时间轴 + 帧偏移表 + 内嵌帧贴图），要经 [`load_tan_texture`] /
/// `load_tan_anim` 先切帧。
///
/// 单帧 `.tan` 在 [`load_texture`] 里先分流给 [`load_tan_texture`]（docs/169），
/// 走到这份名单检查的只有 `.prm` 与**多帧** `.tan`（`RatScene` 这一层不播帧时间轴，
/// 返回 `Ok(None)` → 调用方只登记 TAN 头 priority、四边形 0 面积不可见）。
/// 与 `title::load::NON_TEXTURE_EXTENSIONS` 是同一口径（那边已不含 `.tan`：单帧走
/// `decode_one`、多帧走 `load_tan_anim`）。这里**重抄一份常量**而不是去 import。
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

/// 一次 `Update` 最多推进几个 tick（`0x62094AA1..0x62094ABB`：
/// `cmp edi,3 / jl / mov [esp+30h+var_20],3`）。
///
/// 超出的部分**丢弃**（原版就是这样：毫秒累加器先减掉真实 tick 数，再把
/// 「本帧步进」钳到 3）。掉帧时宁可让动画慢半拍，也不让它一帧跳过整段淡入。
const MAX_TICKS_PER_UPDATE: u32 = 3;

// ---------------------------------------------------------------------------
// `.rat` 对象自己的 effect 状态位（`CGRatObj` 的 `[this+0x7Ch]` 低字节）
// ---------------------------------------------------------------------------

/// `SetEffect(1)` 置位：下一帧把 delta 强制成 1 ms（`0x62094A10` 函数头的 bit0 段）。
const RAT_EFFECT_FORCE_ONE_TICK: u8 = 0x01;
/// `SetEffect(1)` 置位：**正在淡入**（effect 播放头朝 `fade_in` 走）。
///
/// `0x62094BA6`：`test al,2 / jz` —— 清掉时走「朝 `fade_out` 走」的另一条路。
const RAT_EFFECT_PLAYING_IN: u8 = 0x02;
/// 播放头已到 `fade_in`（`loc_62094BA6` 段末的 `or al,4`），下一帧转成冻结位。
const RAT_EFFECT_REACHED_REST: u8 = 0x04;
/// **冻结**：淡入已完成（`loc_62094D00` 段的 `and al,0FBh / or al,8`）。
///
/// `0x62094A8B`：`test byte [esi+7Ch],8 / jz` 命中时，**整段 effect 播放头逻辑被
/// 跳过** ⇒ 非循环对象不再采样关键帧，画面停在自己写的静止帧上。
const RAT_EFFECT_FROZEN: u8 = 0x08;
/// `SetEffect(2)` 置位（`sub_620947B0` 的 e==2 分支 `and ecx,0FFFFFFF4h / or ecx,10h`）：**淡出段**。
const RAT_EFFECT_HIDING: u8 = 0x10;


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

    /// 这条指令是否**关闭原版取指闸门**（`X+0x10 = 0`，状态 18，直到 `.rat` 到点）。
    ///
    /// 机器码（`docs/157`）：
    /// * `\RatShow(槽, 1, id)` → `sub_429F4F push 0x12 / call 0x423FF0`：状态 18、关闸门；
    /// * `\RatClear(槽, 1)` → `0x42A15C push 0x12 / call 0x423FF0`：同样关闸门；
    /// * `\RatShow(槽, 0, …)` / `\RatClear(槽, 0)` 不调 `sub_423FF0`（不改状态）；
    /// * `\RatWait` 只设 ceiling 并清 `anim_flag`（`0xF264`），**不是**阻塞源。
    ///
    /// 只有返回 `true` 的指令会让驱动层在取到它之后**当场停住**（`advance()` 返回
    /// `Advance::RatHold`），等 `RatLayer::tick` 推进到 `.rat` 自己的 `fade_in`（Show，
    /// ceiling=1）/ `fade_out`（Clear，ceiling=3）那一帧发出 0x4845 等价通知、
    /// `anim_flag && ceiling <= counter` 成立之后再放行。
    pub const fn blocks_fetch(&self) -> bool {
        match self {
            Self::RatShow { animate, .. } => *animate,
            Self::RatClear { fade, .. } => *fade,
            Self::RatWait { .. } => false,
        }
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
/// 返回的元组末尾还带**贴图头 `+0x08` 的 priority**（`fmt_image::Header::priority`）：
/// 原版 `CGTexObj::Load` 把它原样写进子对象 `CGObj+0x0C`，`CGRatObj::Render`
/// 再按子 CGMan 的红黑树中序（priority 升序）画（`docs/37` §4、`docs/149` §2、
/// `docs/152`）。调用方用 [`TextureTable::insert_with_priority`] 登记它。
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
) -> Result<Option<(u32, u32, TextureId, bool, Option<(i32, i32)>, u32)>, String> {
    load_texture_with(assets, name, |key, surface| {
        renderer.upload_cached(key, surface)
    })
}

/// [`load_texture`] 去掉 `&mut Renderer` 依赖的形态：上传动作是一个闭包
/// `upload(key, &Surface) -> TextureId`。
///
/// * 生产 [`load_texture`]：`|key, surface| renderer.upload_cached(key, surface)`
///   （docs/160 的常驻 LRU 缓存 + 引用计数）；
/// * 无 GPU 测试：fake sink（记录 key/尺寸/像素、返回假句柄）。这样
///   「`.tan` → `load_tan_texture` → 单帧解帧 0 / 多帧不 acquire」的**真实分发代码**
///   在单测里也被执行（docs/169；以前 `load_texture` 要 `Renderer`，单测只能另抄一遍）。
fn load_texture_with<U>(
    assets: &Assets,
    name: &str,
    mut upload: U,
) -> Result<Option<(u32, u32, TextureId, bool, Option<(i32, i32)>, u32)>, String>
where
    U: FnMut(&str, &fmt_image::Surface) -> TextureId,
{
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    // docs/169：单帧 `.tan`（`frameCount == 1`）是**一张可见的静态图**——原版
    // `CGTanObj::Render`（`sub_6209A4C0`）委托 `this[50]` 当前帧的 Render，
    // 真数据 `pxbtn01.tan`/`cxbtn01.tan` 正是 `frameCount=1`。在名单过滤之前分流。
    if ext == "tan" {
        return load_tan_texture(assets, name, &mut upload);
    }
    if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(None);
    }

    // docs/146：`read_path + Header::parse + Surface::decode` 走进程级有界 LRU
    // （按贴图名小写缓存 `Arc<CachedImage>`）。`pvscr00..03` 共用的 `pveff00.t32`
    // 只有第一次真解。
    //
    // docs/160：GPU 上传也按同一张贴图名共享 —— `renderer.upload_cached(name, …)`
    // 对仍在使用的同 key 贴图直接返回同一个 `TextureId`（不再 `create_texture` /
    // `write_texture`）并把 Renderer 内的引用计数 +1。每个 `RatScene` 照旧把
    // 自己那次 `upload_cached` 记进 `ids` 并原样 `drain_textures → free_texture`；
    // `free_texture` 只在最后一个持有者释放时才真删 GPU 槽位（见 `Renderer::upload_cached`）。
    let img = crate::tex_cache::decode_image(assets, name)?;

    // 尺寸以**贴图自己的头**为准：`plan_frame` 的 dest.w/h 是
    // 「贴图宽高 × stretch%」，填错了位置就全错（而且错得很像「图片没对齐」）
    let id = upload(name, &img.surface);
    // `.t32` 头 `+0x0C/+0x10` 的 (origin_x, origin_y)：变体贴图对齐常态 quad 用
    // （TBM 没有这个约定，按 None 处理 → 偏移 0）。`CachedImage::origin` 就是
    // `Header::pos_x/pos_y`（同一对字节）。
    let origin = if ext == "t32" { Some(img.origin) } else { None };
    Ok(Some((
        img.width,
        img.height,
        id,
        img.additive,
        origin,
        img.priority,
    )))
}

/// **单帧 `.tan`** → 帧 0 的 `Surface` → `upload("名字#tan0", &Surface)`（docs/169；
/// 生产 `upload` 闭包就是 `renderer.upload_cached`）。
///
/// # 原版依据（`CGTanObj::Load` `sub_62099DE0` / `Render` `sub_6209A4C0`）
///
/// `Load` 按 TAN 头 `+0x08/+0x0C/+0x10`（seqCount / frameCount / 默认序列）与
/// `+0x28` 起的两张偏移表，把**每一帧**交给一个内嵌贴图对象（`sub_62097FD0`
/// 分配 0xC4 字节的 `CGT32Obj`，再调它的 Load 解 `T32 `/`4444`/`1555`/`TBM `）；
/// `this[50]`（= +0xC8）指向当前帧；`Render` 直接委托该帧的 Render。
/// 所以单帧 `.tan` 与多帧一样有完整帧表/时间轴，只是「时间轴只有一项」——
/// **那是一张要画的图**（真数据：`pxbtn01.tan` = `T32 ` 49×33、
/// `cxbtn01.tan` = `4444` 49×33，均为 ALBUM BGM 按钮 196，priority 0xA130）。
///
/// # 取值来源 / 生命周期
///
/// * 帧字节：`fmt_tan::Tan::parse_any` 的帧偏移表（`frames[0]`，不写死偏移）；
/// * 尺寸 / 加法混合：**内嵌帧头**的 `width/height/is_additive`（原版 Load 末尾也用
///   当前帧的 `GetRect` 覆盖 TAN 头里的 W/H）；
/// * priority：**TAN 头 `+0x14`**（原版写进 `CGObj+0x0C`，不是帧头的 `+0x08`）；
/// * origin：帧头 `+0x0C/+0x10`（与 title 的 `decode_origin_for_rat` 同源；真实数据为 0）；
/// * GPU key：`tex_cache::tan_frame_gpu_key(name, 0)` = `名字#tan0`（与 title
///   `load_tan_anim` 的帧 key 同族、与按名静态贴图不碰撞）；句柄进 `RatScene::ids[下标]`，
///   由 `RatScene::drain_textures` → `Renderer::free_texture` 恰好释放一次。
///
/// # 多帧 `.tan`
///
/// `frames.len() != 1` → `Ok(None)`：`RatScene`/`rt-rat-scene` 这一层还没有帧时间轴，
/// 调用方回落 `tan_header_priority` 只登记 priority（占位 0 面积、不可见）；
/// 多帧仍只由 title 的 `load_tan_anim`（`fmt_tan::TanAnim`）播。
fn load_tan_texture<U>(
    assets: &Assets,
    name: &str,
    upload: &mut U,
) -> Result<Option<(u32, u32, TextureId, bool, Option<(i32, i32)>, u32)>, String>
where
    U: FnMut(&str, &fmt_image::Surface) -> TextureId,
{
    let bytes = assets
        .read_path(name)
        .map_err(|e| format!("容器里找不到它（{e}）"))?;
    let tan = fmt_tan::Tan::parse_any(&bytes).map_err(|e| format!("TAN 解析失败：{e}"))?;
    if tan.frames.len() != 1 {
        // 多帧 `.tan`：本层不播动画（不 acquire 任何帧句柄，避免泄漏）。
        return Ok(None);
    }
    let frame = tan.frames[0];
    let header = fmt_image::Header::parse(frame)
        .map_err(|e| format!("TAN 帧 0 头解析失败：{e}"))?;
    let surface = fmt_image::Surface::decode(frame)
        .map_err(|e| format!("TAN 帧 0 像素解码失败：{e}"))?;
    let key = crate::tex_cache::tan_frame_gpu_key(name, 0);
    let id = upload(&key, &surface);
    Ok(Some((
        header.width,
        header.height,
        id,
        header.is_additive(),
        Some((header.pos_x, header.pos_y)),
        tan.priority,
    )))
}

/// `load_texture` 的无 GPU 前一半：扩展名过滤 + 取（或解）贴图，**不上传**。
///
/// 单独拆出来是为了让「第二次取同一张 .rat 贴图命中缓存、返回同一个 `Arc`」
/// 在无窗口测试里可断言（`resolve_*` 测试）；生产路径就是 [`load_texture`] 调它。
#[cfg(test)]
fn resolve_texture_in(
    assets: &Assets,
    name: &str,
    cache: &mut crate::tex_cache::DecodedTextureCache,
) -> Result<Option<std::sync::Arc<crate::tex_cache::CachedImage>>, String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(None);
    }
    crate::tex_cache::decode_image_into(cache, assets, name).map(Some)
}

/// 非贴图占位对象的资源头 priority —— 目前只用于 `.tan`（docs/165）。
///
/// # 原版写入路径（已核对伪 C + 机器码）
///
/// `OpenGObjFromCMem`（`0x62088C50`）对 magic `0x204E4154`（`"TAN "`）分配
/// `CGTanObj`（ctor `sub_620999E0`，vtable `off_6210C7F0`），随后调 vtable+0x0C
/// = `CGTanObj::Load`（`sub_62099DE0`）。该函数把 TAN 头 `+0x14` 的 dword 写进
/// `CGObj+0x0C`（伪 C `*((_DWORD *)this + 3) = v20[5];`，`v20` = 头载荷）：
///
/// ```text
/// mov ecx, [edi+14h]      ; edi = CMem 载荷（TAN 头）
/// mov [ebx+0Ch], ecx      ; ebx = this → CGObj.priority
/// ```
///
/// 所以 `.tan` 子对象的排序主键 = TAN 头 `+0x14` 的 dword，与
/// `.t32/.tbm` 的贴图头 `+0x08`、`.prm` 的文件头 `+0x08` 一样要登记进
/// `TextureTable`；否则共享 `plan_frame_dual_with_prm` 会把它的 quad 按 0 排
/// （`docs/152` §1.2 当时「未验证」的写入路径现已确认，见 docs/165）。
///
/// # 为什么直接读头 dword，而不用 `fmt_tan::Tan::parse().priority`
///
/// `fmt_tan::Tan::parse` 是**动画**解析器，对 `frameCount <= 1` 返回
/// `TanError::NotAnAnimation`（标题 loader 的约束，别放宽）；而真数据这 2 个
/// `.tan` 的 `frameCount` 都 = 1（单帧 `.tan` 等价于一张 `.t32`，但仍是
/// `CGTanObj`，原版 `Load` 照样把 `+0x14` 写进 `CGObj+0x0C`，Render 照样画
/// 那一帧）。所以优先键只按原版头布局读：长度 ≥ 0x28 且 magic `TAN ` →
/// `u32 LE @ +0x14`（= `fmt_tan::Tan.priority` 同字段）。
///
/// 真数据只有 2 个：`pxscr00.rat` 的 `pxbtn01.tan`、`cxscr00.rat` 的 `cxbtn01.tan`
/// （都是 buttonID 196 的 ALBUM BGM 播放/暂停按钮，头 priority `0xA130`，
/// 1 帧 49×33 @(253,426)）。原版 `CGTanObj::Render`（vtable+0x38 = `sub_6209A4C0`）
/// 会委托当前帧 `this[50]` 的 Render —— 它们是**可见**的。
///
/// docs/169 起：这一条 helper 只服务 **多帧** `.tan` 的占位（`RatScene` 不播帧
/// 时间轴 → `load_texture` 返回 `Ok(None)` → 这里只登记 priority，四边形 0 面积
/// 不可见）。**单帧** `.tan` 在 `load_texture` 里已经解出帧 0 并以真实尺寸
/// （49×33）+ priority 登记、`ids[下标] = Some(帧句柄)`，`sprites()` 会画出它。
///
/// 非 `.tan` / 读不到 / 头不合法 → `None`（调用方退回 plain `insert`，priority=None）。
fn tan_header_priority(assets: &Assets, name: &str) -> Option<u32> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "tan" {
        return None;
    }
    let bytes = assets.read_path(name).ok()?;
    if bytes.len() < 0x28 || &bytes[0..4] != b"TAN " {
        return None;
    }
    Some(u32::from_le_bytes(bytes[0x14..0x18].try_into().ok()?))
}

/// 一个已加载的 `.rat` 场景（贴图已在 GPU 上）。
///
/// 与 `modes::title::LoadedScene` 是**同一套字段**，但这里独立一份而不是复用：
/// - `title` 的 `LoadedScene` 是 `pub(super)`，跨模块拿不到；
/// - 它是 `pub(super)` 的**特化形态**（带按钮表、诊断文本），而这里要的是
///   「随时可丢」的叠加层，生命周期完全不同（槽被复用时会整个丢弃）。
///
/// 解析器、贴图收集、`plan_frame_dual` **全部复用** `rt-rat-scene`，
/// 没有重写任何 `.rat` 格式逻辑。
///
/// # 它对应的原版对象
///
/// `CGRatObj`（虚表 `0x6210C6C0`，`Update` = `sub_62094A10`）。下面每个字段都标了
/// 原版偏移，便于对着机器码核对 —— 这是**双时间轴**的落点：
///
/// ```text
/// +0x7C  effect_flags   本对象 effect 状态位（bit0..bit4，见 RAT_EFFECT_*）
/// +0x94  rat.frame      循环播放头的取模基数
/// +0x98  rat.fade_in    effect 播放头的**冻结线**
/// +0x9C  rat.fade_out   effect 播放头在淡出段的上限（走到就 Show(0)）
/// +0xA0  effect_tick    普通对象（state & 8 == 0）的播放头
/// +0xA4  loop_tick      循环对象（state & 8 != 0）的播放头
/// +0xA8  remainder_ms   毫秒累加器余数
/// ```
pub struct RatScene {
    /// `+0xA0`：effect 播放头。
    ///
    /// `0 → [`fmt_rat::Rat::rest_tick`]（= `fade_in`）`，到线即**冻结**；
    /// 只有 `\RatClear` 的 `SetEffect(2)` 才会把它设回 `fade_in` 并继续朝
    /// `fade_out` 走。
    effect_tick: u32,
    /// `+0xA4`：循环播放头。每帧推进、`% frame` 取模，**永远在动**。
    loop_tick: u32,
    /// `+0xA8`：毫秒累加器的余数（`CGRatObj +0xA8`）。
    remainder_ms: u32,
    /// `+0x7C` 低字节：effect 状态位。见 [`RAT_EFFECT_FORCE_ONE_TICK`] 等常量。
    effect_flags: u8,
    /// 是否已经被 `Show(0)` 隐藏（淡出段播放头走到 `fade_out` 的那一刻）。
    ///
    /// 原版不删 GObj，只是 `Show(0)` 让它不再进 `CGMan::Render` 的红黑树。
    /// 我们在这里如实记下「不画了」；槽层面的回收由 [`RatLayer::tick`] 负责。
    hidden: bool,
    /// 描述表。
    rat: fmt_rat::Rat,
    /// 贴图名 → 尺寸。
    table: TextureTable,
    /// 与 [`collect_textures`] 同下标：GPU 句柄。没上传的是 `None`。
    ids: Vec<Option<TextureId>>,
    /// 与 `ids` 同下标：是否启用加法混合（`Header::is_additive`）。
    additive: Vec<bool>,
    /// 按钮管理器（`CGRatBtnMgr`）：焦点/启用/锁定状态 → 四态贴图（`%sf` / `%sl` / `%sb`）。
    ///
    /// 与 `title::SceneState::button_mgr` 同一套 [`RatButtonManager`]；区别只是那个由
    /// `title` 自己持有，这里随 [`RatScene`] 一起走，让 eyecatch 这类「直接持有一张
    /// `.rat`」的场景无需另起一份焦点状态。
    buttons: RatButtonManager,
    /// 按钮四态变体贴图：`(base 小写名, 后缀) -> (句柄, w, h, additive)`。
    ///
    /// 原版 `CGRatBtnMgr::AddButton`（`0x62092710`）对每个按钮 `sprintf("%sf%s")` 等
    /// 再按名字查容器；**变体不必被 `.rat` 对象名引用**（`pebtn00f.t32` / `pdbtn00f.t32`
    /// 就只存在于容器里，`.rat` 只写了常态名）。所以这里按按钮的常态名派生后查表，
    /// 而不是只看 `collect_textures(&rat)` 里有的名字。
    variants: BTreeMap<(String, char), (TextureId, u32, u32, bool)>,
    /// T32 头的 `(origin_x, origin_y)`（小写名 → 原点）。变体与常态的尺寸常不同
    /// （`pdbtn01` 112×37 vs `pdbtn01f` 112×38），按各自 origin 对齐到同一个锚点。
    origins: BTreeMap<String, (i32, i32)>,
    /// `.prm`（无贴图实色图元）的几何 + 混合位。
    ///
    /// 空表 ⇒ 与改动前**逐字节相同**（`plan_frame_dual_with_prm` 的文档写明
    /// 「没传 `PrmTable` 时 `.prm` 对象的行为与改动前完全一致」）。
    ///
    /// 为什么需要它：章节标题卡 `pkscrNN.rat` 里的 `pkeff00.prm` 就是那张
    /// **全屏黑场**（`pkscr03.rat` 实测 `t=0 a=0xFF → t=35 0x00 → t=146 0x00
    /// → t=157 0xB2 → t=170 0xFF`）。没有它，卡片的黑场整段缺失。
    prm: PrmTable,
    /// `.rat` 头里的 priority —— 决定这一层插在哪（见 [`Tier`]）。
    priority: u32,
    /// 文件名（日志用）。
    name: String,
}

impl RatScene {
    /// 装一个刚 `OpenGObj` 出来的对象。
    ///
    /// 装载函数 `sub_620942D0` 的尾段（`37082` 行
    /// `push 1; push 0; push 0; push 0; call [eax+14h]`）自己调了 **`SetEffect(1)`** ——
    /// 所以新对象一定是「bit1 正在淡入 + 两根播放头清零」：
    ///
    /// ```asm
    /// loc_62094812:  ; SetEffect(1) 分支
    /// and edx, 0FFFFFFE7h   ; 清 bit3/bit4
    /// or  edx, 3            ; ★ 置 bit0（下一帧强制 1ms）+ bit1（正在淡入）
    /// mov [esi+0A4h], 0
    /// mov [esi+0A0h], 0
    /// mov [esi+0A8h], 0
    /// ```
    fn new(
        rat: fmt_rat::Rat,
        table: TextureTable,
        ids: Vec<Option<TextureId>>,
        additive: Vec<bool>,
        priority: u32,
        name: String,
    ) -> Self {
        let buttons = RatButtonManager::from_rat(&rat);
        let mut scene = Self {
            effect_tick: 0,
            loop_tick: 0,
            remainder_ms: 0,
            effect_flags: 0,
            hidden: false,
            rat,
            table,
            ids,
            additive,
            buttons,
            variants: BTreeMap::new(),
            origins: BTreeMap::new(),
            prm: PrmTable::new(),
            priority,
            name,
        };
        scene.restart_effect();
        scene.refresh_button_availability();
        scene
    }

    /// 把「容器里实际存在哪几张变体」同步给按钮管理器。
    ///
    /// `visual_for` 的回退链（Focus/Locked/Blocked）靠这三个布尔：不能一律当 `true`，
    /// 否则 `LockRatButton` 会在没有 `%sl` 时也把 locked 置上（原版 `0x620930C9`
    /// `%sl == NULL → ret 0`）。eyecatch 的 `pebtn*.t32` 只有 `%sf`，没有 `%sl/%sb`。
    fn refresh_button_availability(&mut self) {
        let mut updates: Vec<(i32, VisualAvailability)> = Vec::new();
        for obj in self.rat.objects() {
            if obj.button_id < 0 {
                continue;
            }
            let base = obj.name.to_ascii_lowercase();
            updates.push((
                obj.button_id,
                VisualAvailability {
                    focus: self.variants.contains_key(&(base.clone(), 'f')),
                    lock: self.variants.contains_key(&(base.clone(), 'l')),
                    block: self.variants.contains_key(&(base, 'b')),
                },
            ));
        }
        for (id, avail) in updates {
            self.buttons.set_available_visuals(id, avail);
        }
    }

    /// 装上按钮四态变体表与 T32 原点表（[`scene_from_rat`] / 测试夹具用）。
    fn set_button_variants(
        &mut self,
        variants: BTreeMap<(String, char), (TextureId, u32, u32, bool)>,
        origins: BTreeMap<String, (i32, i32)>,
    ) {
        self.variants = variants;
        self.origins = origins;
        self.refresh_button_availability();
    }

    /// 本场景的按钮管理器（只读；焦点/四态查询与测试用）。
    pub(crate) fn button_manager(&self) -> &RatButtonManager {
        &self.buttons
    }

    /// 当前持有焦点的按钮 ID（无焦点 = `None`）。
    pub(crate) fn focused_button(&self) -> Option<i32> {
        self.buttons.focused_id()
    }

    /// 清掉按钮焦点（`KillFocus`；指针离开 / 退场 / `SetEffect(2)` 时）。
    pub(crate) fn clear_button_focus(&mut self) {
        self.buttons.clear_focus();
    }

    /// 把指针位置交给按钮管理器（`OnMouseMove` `0x62093E10`）：命中可聚焦按钮 →
    /// `SetFocus`（`%sf` + 焦点变化报告），移到空白 → `KillFocus`。
    ///
    /// 命中几何与 [`Self::click_button_at`] / 绘制用的是**同一份** `plan_frame_dual_with_prm`
    /// 与 `RatButtonManager`（`CGMan::PtCanClick` 的移植），不另造矩形规则。
    pub(crate) fn hover_button_at(&mut self, x: f32, y: f32) -> FocusChange {
        if self.hidden {
            return FocusChange::None;
        }
        let plan = plan_frame_dual_with_prm(
            &self.rat,
            self.effect_tick,
            self.loop_tick,
            &self.table,
            &self.prm,
        );
        self.buttons
            .on_mouse_move_reported(&plan, &self.rat, x, y, false)
    }

    /// `SetEffect(1)`：从 0 重新淡入，两根播放头清零，取消隐藏。
    ///
    /// 机器码见 [`RatScene::new`] 的注释（`loc_62094812`）。`\RatShow` 复用同一张
    /// `.rat` 时必须走这里 —— 原版每次 `\RatShow` 都 `CloseGObj` + `OpenGObj` +
    /// `SetEffect(1)`，是「重新播一遍」，不是「接着上次播」。
    fn restart_effect(&mut self) {
        self.effect_tick = 0;
        self.loop_tick = 0;
        self.remainder_ms = 0;
        self.effect_flags = RAT_EFFECT_FORCE_ONE_TICK | RAT_EFFECT_PLAYING_IN;
        self.hidden = false;
        // `SetEffect(1)` 分支 `0x62094848 call 0x62092F60(btnmgr, 0)`（docs/97 §1.3）：
        // 入场期按钮管理器被摘出焦点链（`sub_62093AE0` KillFocus）⇒ 焦点清空。
        self.buttons.clear_focus();
    }

    /// `SetEffect(2)`：进入**淡出段**（`\RatClear` 走这条路）。
    ///
    /// 机器码 `sub_620947B0` 的 e==2 分支（`loc_620947D8` 附近）：
    ///
    /// ```asm
    /// and ecx, 0FFFFFFF4h  ; 清 bit0（强制 tick）、bit1（正在淡入）、bit3（冻结）
    /// or  ecx, 10h         ; ★ 置 bit4 = 淡出段
    /// mov [esi+0A0h], eax  ; ★ 播放头 = +0x98 = fade_in（从静止帧起走）
    /// mov [esi+0A8h], 0    ; 累加器清零
    /// ```
    ///
    /// 注意 `+0xA4`（循环播放头）**不动** —— 循环对象照常转。
    pub(crate) fn start_fade_out(&mut self) {
        self.effect_flags &= !(RAT_EFFECT_FORCE_ONE_TICK
            | RAT_EFFECT_PLAYING_IN
            | RAT_EFFECT_FROZEN);
        self.effect_flags |= RAT_EFFECT_HIDING;
        self.effect_tick = self.rat.rest_tick();
        self.remainder_ms = 0;
        // `SetEffect(2)` 分支同样 `push 0 → call 0x62092F60(btnmgr, 0)`：退场时
        // KillFocus（`sub_62093AE0` 清 bit1/bit4 与全局焦点），不再画 `%sf`。
        self.buttons.clear_focus();
    }

    /// 交出这把 `.rat` 持有的全部 GPU 贴图句柄（窗口关闭 / 卡片出栈时调）。
    ///
    /// `rt-gfx` 的纹理没有 GC：谁 `upload` 谁负责 `free_texture`。
    /// `\RatShow` 的槽复用路径为了不引入借用冲突直接丢弃 `RatScene`
    /// （那是已知泄漏，见 `RatLayer::show` 的补注）；**章节标题卡不照抄这条**
    /// —— 它的生命周期是全场景的，所以给一条显式回收路径。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        self.hidden = true;
        let mut out: Vec<TextureId> = self.ids.drain(..).flatten().collect();
        // 变体贴图（%sf/%sl/%sb）也是本场景上传的句柄，必须一并交出回收，
        // 否则 eyecatch 每次淡出都会泄漏 5 张 pebtnXXf.t32。
        out.extend(
            std::mem::take(&mut self.variants)
                .into_iter()
                .map(|(_, (id, _, _, _))| id),
        );
        out
    }

    /// effect 播放头当前值（`+0xA0`）。测试与诊断用。
    #[allow(dead_code, reason = "诊断接口：排查 .rat 冻结在哪一帧")]
    pub fn effect_tick(&self) -> u32 {
        self.effect_tick
    }

    /// 循环播放头当前值（`+0xA4`）。测试与诊断用。
    #[allow(dead_code, reason = "诊断接口：排查循环对象是否还在动")]
    pub fn loop_tick(&self) -> u32 {
        self.loop_tick
    }

    /// 淡入是否已完成（bit3 冻结位）。测试与诊断用。
    #[allow(dead_code, reason = "诊断接口：钉住冻结语义")]
    pub fn is_frozen(&self) -> bool {
        self.effect_flags & RAT_EFFECT_FROZEN != 0
    }

    /// 是否已被 `Show(0)` 隐藏。测试与诊断用。
    #[allow(dead_code, reason = "诊断接口：钉住淡出终点语义")]
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// 挂上 `.prm` 表（几何 + 混合位；颜色仍从 `.rat` 关键帧取）。
    ///
    /// 只有章节标题卡用它（[`scene_from_rat`]）。`\RatShow` 那条路径保持空表
    /// —— 那是**有意的**：一次只改一条链路，别顺手改掉 614 次 `\RatShow`
    /// 的画面（那里的 `.prm` 语义尚未逐张核对）。
    pub(crate) fn set_prm(&mut self, prm: PrmTable) {
        self.prm = prm;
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

    /// 把两根播放头算成 `SpriteDraw` 列表（顺序即绘制顺序，后者盖前者）。
    ///
    /// 用 [`plan_frame_dual`]：`state & 8 != 0` 的对象吃 [`Self::loop_tick`]，
    /// 其余吃 [`Self::effect_tick`]（`loc_62094B5B` / `loc_62094CBD` 两个采样点）。
    ///
    /// # 顺序 = 原版子 `CGMan` 树序（`docs/152`）
    ///
    /// 原版 `CGRatObj::Render`（`sub_62094E20`）按子 `CGMan`（`this+0x8C`）的红黑树
    /// **中序**画：`(obj+0x0C priority u32, obj+0x2C i32, 指针)` 升序（`sub_6208BC20`，
    /// `docs/37` §4）。子对象的 priority 来自它自己的资源头：
    ///
    /// * `.t32/.tbm` → 贴图头 `+0x08`（`CGTexObj::Load` 写 `v3->bottom` = `obj+0x0C`）；
    ///   [`scene_from_rat`] / [`RatLayer::load_into`] 经 `load_texture` 拿头 → `TextureTable::insert_with_priority`。
    /// * `.prm` → 文件头 `+0x08` `aux`（`CPRMObj::Open` 写 `this->bottom` = `obj+0x0C`）；
    ///   [`scene_from_rat`] 从 `collect_prms` 返回的 `prm.aux` 表登记进同一个 `TextureTable`。
    /// * `.tan` → TAN 头 `+0x14`（`CGTanObj::Load` `sub_62099DE0` 写 `CGObj+0x0C`，
    ///   机器码 `mov ecx,[edi+14h]; mov [ebx+0Ch],ecx`，docs/165）；
    ///   [`scene_from_rat`] / [`RatLayer::load_into`] 经 `tan_header_priority` 拿头 →
    ///   `TextureTable::insert_with_priority`。**单帧** `.tan`（真数据 2 个都是）
    ///   另由 [`load_tan_texture`] 解出帧 0：尺寸 49×33、`ids[下标] = Some(帧句柄)`，
    ///   所以 plan 里有可见四边形、`sprites()` 按 priority 序画它（docs/169）。
    ///   **多帧** `.tan`（如 `%sb` 变体 `pxbtn01b.tan`）本层仍不播：`ids = None`、
    ///   尺寸 `(0,0)` 不可见，只登记 priority 供排序。
    ///
    /// 实际排序发生在共享层 [`plan_frame_dual_with_prm`] 里：key = `(头 priority, source_object)`，
    /// 同 priority 用 `.rat` 对象数组序（原版次键 `+0x2C` 恒 0 → 堆指针序不可复现，
    /// 用稳定数组序代替；`docs/152`）。**全 0 / 未登记**时就是数组序。
    ///
    /// 以前这里是「文件对象数组序」，`docs/149` 证明那会把 `psscr00.rat` 的暗色遮罩
    /// 排到标题/关闭按钮/面板之后盖掉它们；`docs/129` 的 eyecatch 特例（见
    /// `EyecatchScene::sprites` 的注释）现在由同一规则覆盖，不再另分叉。
    pub fn sprites(&self) -> Vec<SpriteDraw> {
        self.sprites_with_source()
            .into_iter()
            .map(|(_, sprite)| sprite)
            .collect()
    }

    /// 本帧要画的四边形 + 产生它的 `.rat` 对象下标（`SceneQuad::source_object`）。
    ///
    /// 顺序 = `plan_frame_dual_with_prm` 的可见四边形顺序（= 子对象资源头 priority
    /// 升序，同值保持对象数组序；`docs/152`）。`sprites()` 唯一的「plan → SpriteDraw」换算。
    fn sprites_with_source(&self) -> Vec<(usize, SpriteDraw)> {
        if self.hidden {
            // `Show(0)` 之后原版这个对象不在渲染树里了 —— 一个四边形都不产出。
            return Vec::new();
        }
        let plan = plan_frame_dual_with_prm(
            &self.rat,
            self.effect_tick,
            self.loop_tick,
            &self.table,
            &self.prm,
        );
        let mut out = Vec::with_capacity(plan.quads.len());
        for quad in plan.visible_quads() {
            // `.prm` 分支必须在查 `ids` 之前：它没有贴图句柄。
            // 颜色来自 `.rat` 关键帧（`quad.argb()`），混合位来自 `.prm` 文件。
            if let Some(fill) = quad.solid {
                let [_, r, g, b] = quad.argb().to_be_bytes();
                out.push((
                    quad.source_object,
                    SpriteDraw::solid(
                        quad.dest.x as f32,
                        quad.dest.y as f32,
                        (quad.dest.w as f32, quad.dest.h as f32),
                        [r, g, b, quad.alpha],
                    )
                    .with_additive(fill.additive),
                ));
                continue;
            }
            // 按钮四态：该按钮此刻若是 Focus/Locked/Blocked 且对应变体贴图存在，
            // 用变体贴图按同一 stretch 重算尺寸、按 T32 origin 对齐（docs/97 §1）。
            // 常态（Normal）或变体不存在 → 落到下面的常态贴图（原版 `%sf == NULL`
            // 时也是画常态，不新造高亮）。
            if let Some(entry) = self
                .rat
                .objects()
                .get(quad.source_object)
                .filter(|o| o.button_id >= 0)
            {
                let visual = self.buttons.visual_for(entry.button_id);
                if let Some(suffix) = visual.suffix() {
                    let base = entry.name.to_ascii_lowercase();
                    if let Some(&(vid, vw, vh, vadd)) = self.variants.get(&(base.clone(), suffix)) {
                        let base_size = self.table.size_of(&entry.name).unwrap_or((0, 0));
                        let (w, h) = scaled_variant_size(
                            base_size,
                            (vw, vh),
                            (quad.dest.w, quad.dest.h),
                        );
                        let (dx, dy) = variant_origin_offset(
                            base_size,
                            (quad.dest.w, quad.dest.h),
                            self.origins.get(&base).copied(),
                            variant_name(&entry.name, suffix)
                                .as_deref()
                                .and_then(|n| self.origins.get(&n.to_ascii_lowercase()).copied()),
                        );
                        out.push((
                            quad.source_object,
                            SpriteDraw {
                                size: Some((w as f32, h as f32)),
                                ..SpriteDraw::new(
                                    vid,
                                    quad.dest.x as f32 + dx,
                                    quad.dest.y as f32 + dy,
                                )
                                .with_alpha(quad.alpha)
                                .with_additive(vadd)
                            },
                        ));
                        continue;
                    }
                }
            }
            let Some(Some(id)) = self.ids.get(quad.texture) else {
                // 没上传（不是贴图 / 解不开）：visible 已是 false，
                // 这里再挡一次，免得把拿不到的纹理提交上去
                continue;
            };
            let additive = self.additive.get(quad.texture).copied().unwrap_or(false);
            out.push((
                quad.source_object,
                SpriteDraw {
                    size: Some((quad.dest.w as f32, quad.dest.h as f32)),
                    ..SpriteDraw::new(*id, quad.dest.x as f32, quad.dest.y as f32)
                        .with_alpha(quad.alpha)
                        .with_additive(additive)
                },
            ));
        }
        out
    }

    /// 在**当前 effect/loop 播放头**的可见几何上做一次按钮命中测试，
    /// 返回被点中的 `buttonID`（`docs/108` §A3：参数窗关闭按钮 = `0x414170`
    /// 的 `0x48AB / wparam == 170`）。
    ///
    /// 判定完全复用 [`RatButtonManager`] 与 `plan_frame_dual_with_prm`
    /// （= 原版 `CGMan::PtCanClick` 的移植），**不新造矩形规则**。
    /// 与 `\RatShow` 的槽不同：参数窗是独立的场景节点，在这里直接问
    /// 自己这一层就够了（原版也是 `0x48AB` 消息带 `wparam = 170`）。
    pub(crate) fn click_button_at(&mut self, x: f32, y: f32) -> Option<i32> {
        if self.hidden {
            return None;
        }
        let plan = plan_frame_dual_with_prm(
            &self.rat,
            self.effect_tick,
            self.loop_tick,
            &self.table,
            &self.prm,
        );
        // 复用场景自己的按钮管理器（而不是每次临时 `from_rat`）：原版点击前的
        // `OnMouseMove` 会把焦点移到命中的按钮（`%sf`），点击后焦点仍留在那里；
        // 临时管理器会把这份状态丢掉，绘制的 `%sf` 与命中状态就分成两份了。
        self.buttons
            .click_at(&plan, &self.rat, x, y, false)
            .map(|commit| commit.button_id)
    }

    /// 按 `delta_ms` 推进这一帧（`CGRatObj::Update` @ `sub_62094A10` 的等价物）。
    ///
    /// # 为什么是毫秒累积而不是「每帧 +1」
    ///
    /// 原版是毫秒累加器（`docs/37` §7.3）：
    ///
    /// ```c
    /// v6 = 1000 / fps;                     // 每帧毫秒（fps=60 ⇒ 16）
    /// v7 = deltaMs + this[42];             // +0xA8
    /// while (v7 >= v6) { v7 -= v6; ++v9; } // 本帧跨几个 tick
    /// ```
    ///
    /// 直接「每帧 +1」会让速度随实际帧率漂（60fps 与 144fps 差 2.4 倍）。
    ///
    /// # 本帧做事的顺序（逐行照机器码）
    ///
    /// 1. `test [esi+7Ch],8`：**冻结**时只推进循环播放头，effect 播放头一动不动
    ///    （`loc_62094A8B..`，非循环对象因此不再被采样，值停在 `fade_in`）；
    /// 2. `loc_62094BD4`：淡出段播放头已到 `fade_out` → `Show(0)`（`hidden = true`）；
    /// 3. `loc_62094AA1`：循环播放头 `+ ticks`，再 `% frame` 取模；
    /// 4. bit1（正在淡入）→ 朝 `fade_in` 走并钳住、置 bit2；
    ///    否则（淡出段）→ 朝 `fade_out` 走并钳住（`loc_62094C2B`）；
    /// 5. `loc_62094D00`：bit2 → bit3（冻结）+ `PostMessage(0x4845)`。
    ///
    /// 一次推进的 tick 数钳在 [`MAX_TICKS_PER_UPDATE`]（3）。
    ///
    /// # 返回值 = 这一次 `Update` 向 ADV 窗口发出的 `PostMessageA(hWnd, 0x4845, id, 0)` 次数
    ///
    /// `docs/157`：`CGRatObj::Update`（`sub_62094A10`）在**正好两处**发 `0x4845`：
    ///
    /// * 淡入走到 `fade_in` → bit2 转 bit3（冻结）那一拍（`Iks2DGrp.c:19065`）；
    /// * 淡出段播放头 `+0xA0 == fade_out` → `PostMessage` + `Show(0)`（同文件 `:19097`）。
    ///
    /// 每一次消息让 ADV 的 `sub_42A250` 给**对应槽**的 `counter` +1 并做
    /// `anim_flag && ceiling <= counter` 判定（`\RatShow(_,1,_)` 在 fade_in 放行、
    /// `\RatClear(_,1)` 在 fade_out 放行）。以前 `RatLayer::tick` 把 `counter++`
    /// 做成「每帧一次」，那对不上这两条消息 —— 改成由本返回值驱动。
    pub fn advance(&mut self, delta_ms: u32) -> u8 {
        if self.hidden {
            // 已 `Show(0)`：原版 `0x62094A46` 的 `test byte [esi+8],1 / jnz` 会直接
            // 结束整个 Update，两根播放头都不再动。
            return 0;
        }
        let Some(per_frame) = self.rat.millis_per_frame() else {
            // fps == 0 的畸形数据：`1000/0` 在原版是除零。这里不推进，
            // 也不 panic —— 画面停在当前帧，比崩掉强。
            return 0;
        };
        if per_frame == 0 {
            return 0;
        }

        // ---- delta：bit0 时强制 1 ms（`0x62094A10` 函数头的 bit0 段）----
        let mut delta = delta_ms;
        if self.effect_flags & RAT_EFFECT_FORCE_ONE_TICK != 0 {
            self.effect_flags &= !RAT_EFFECT_FORCE_ONE_TICK;
            delta = 1;
        } else if delta == 0 {
            // `loc_62094A2F`：delta == 0 直接返回，不推进任何播放头。
            return 0;
        }

        // ---- 毫秒累加器 → 本帧 tick 数 ----
        self.remainder_ms = self.remainder_ms.saturating_add(delta);
        let raw_ticks = self.remainder_ms / per_frame;
        if raw_ticks == 0 {
            // 不足一 tick：余数留着，本帧不动播放头（`loc_62094A8B` 前跳）。
            return 0;
        }
        self.remainder_ms -= raw_ticks * per_frame;
        let ticks = raw_ticks.min(MAX_TICKS_PER_UPDATE);

        // ---- ① 冻结：只推进循环播放头 ----
        if self.effect_flags & RAT_EFFECT_FROZEN != 0 {
            self.loop_tick = advance_wrapped(self.loop_tick, ticks, self.rat.frame);
            return 0;
        }

        // ---- ② 淡出段终点：播放头 == fade_out ⇒ Show(0) ----
        let end = self.rat.end_tick();
        if self.effect_flags & RAT_EFFECT_PLAYING_IN == 0 && self.effect_tick == end {
            self.hidden = true;
            // `:19097` PostMessage(0x4845) + Show(0)：\RatClear(_,1) 的到点消息。
            return 1;
        }

        // ---- ③ 循环播放头（`loc_62094AA1..loc_62094AE9`）----
        self.loop_tick = advance_wrapped(self.loop_tick, ticks, self.rat.frame);

        // ---- ④ effect 播放头 ----
        if self.effect_flags & RAT_EFFECT_PLAYING_IN != 0 {
            // 淡入段：钳在 fade_in（`loc_62094BA6` 段）
            let rest = self.rat.rest_tick();
            let next = self.effect_tick.saturating_add(ticks);
            if next >= rest {
                self.effect_tick = rest;
                self.effect_flags |= RAT_EFFECT_REACHED_REST;
            } else {
                self.effect_tick = next;
            }
        } else {
            // 淡出段：钳在 fade_out（`loc_62094C2B`）
            self.effect_tick = self.effect_tick.saturating_add(ticks).min(end);
        }

        // ---- ⑤ 到 fade_in 终点 → bit3 冻结（`loc_62094D00` 段）----
        if self.effect_flags & RAT_EFFECT_REACHED_REST != 0 {
            self.effect_flags &= !RAT_EFFECT_REACHED_REST;
            self.effect_flags |= RAT_EFFECT_FROZEN;
            // `:19065` 这里的 PostMessage(0x4845)：\RatShow(_,1,_) 的到点消息。
            return 1;
        }
        0
    }
}

/// `t += ticks`，再对 `frame` 取模（`loc_62094AD5` 的循环减法）。
///
/// `frame == 0` 的畸形数据：原版那里是**死循环**（`cmp ecx,eax / jge` 恒真，
/// 而 `sub edx,eax` 把 `edx` 减成负数后 `jge` 才退出 —— 实际上 eax=0 时
/// `sub edx,0` 不改变值 ⇒ 永远不退出）。这里不复制死循环，直接原值返回。
fn advance_wrapped(tick: u32, ticks: u32, frame: u32) -> u32 {
    if frame == 0 {
        return tick;
    }
    (tick % frame).saturating_add(ticks) % frame
}

/// 一个槽的运行期状态 = 原版 16 字节结构的等价物。
///
/// 字段顺序**照原版**（`+0/+4/+8/+12`），便于对着机器码核对：
///
/// ```text
/// +0   rat_id   u32        当前 RAT 号（`0xF164`）
/// +4   scene    Option     已加载对象（原版是 GObj*，`0xF168`）
/// +8   ceiling  u32        **目标**帧数（`0xF16C`）—— 不是当前帧！
/// +12  counter  u8         **当前**计数，每条 0x4845 消息 +1（docs/157），0..3（`0xF170`）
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
    /// `+12`：**当前**计数。`sub_42A250` 每收到一条 `.rat` 的 `0x4845` 消息就**无条件** +1
    /// （`CGRatObj::Update` 在 `fade_in` / `fade_out` 各发一条）；到 `3` 时清掉 `+0` 的 RAT 号。
    /// （docs/157：旧实现是每帧 +1 的近似，已按机器码改成消息驱动。）
    ///
    /// # ⚠ 这里曾经有一个「刻意的差异」，2026-12-10 已删除
    ///
    /// 旧实现只在 `anim_flag != 0` 时才 `counter++`，注释理由是「照抄无条件 ++ 会
    /// 让 counter 涨过 3 并永久卡住」。**那个理由不成立**，反而是缺陷源：
    /// `anim_flag` 是**全局一个**，而 counter 是**每槽一个**；
    /// 槽 0 到点后把全局标志清 0，于是槽 1..15 的 counter 再也不动 ——
    /// `\RatClear(槽,1)`（`ceiling=3, counter=2`）永远到不了 `counter==3`，
    /// 清除语义完全失效。
    ///
    /// 原版 `sub_42A250` 的机器码是 `mov dl,[eax+esi] / inc dl / mov [ebp],dl`
    /// （**无条件**），清除判定是「`counter == 3` 经过即触发」，所以照抄才是对的。
    counter: u8,
    // 注意：**没有** `clearing` 字段。`\RatClear` 的淡出由
    // `RatScene::start_fade_out`（= `SetEffect(2)`）驱动，走到 `fade_out` 时
    // 对象自己 `Show(0)`；槽这一层不需要额外状态。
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
    /// 已退场（`Show(0)` / 被新 `.rat` 替换）但还没释放 GPU 贴图的场景。
    ///
    /// `tick()` 没有 `Renderer`，不能当场 `free_texture`；以前这里直接
    /// `slot.scene = None` 把 `RatScene` 丢掉，它 `ids` 里的 `TextureId`
    /// 再也没有人释放 —— `\RatShow` 每换过一次槽就漏一批贴图，按 Ctrl
    /// 快进快速滚过一串 `\RatShow` / `\RatClear` 时尤其明显。现在把退场的
    /// 场景挪到这里，由 [`Self::flush_gc`]（下一次有 `Renderer` 的
    /// `build_sprites`，或 `release_gpu`）统一释放。
    gc: Vec<RatScene>,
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
            gc: Vec::new(),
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

    /// 某槽当前的 RAT 号（原版 `+0xF164`，`counter == 3` 时被清 0）。测试用。
    #[allow(dead_code, reason = "单元测试用：钉住 counter==3 清 RAT 号语义")]
    pub fn rat_id(&self, slot: u8) -> u32 {
        self.slots.get(usize::from(slot)).map_or(0, |s| s.rat_id)
    }

    /// 全局动画标志（`+0xF264`）。测试用。
    #[allow(dead_code, reason = "单元测试用：钉住全局标志语义")]
    pub fn anim_flag(&self) -> u8 {
        self.anim_flag
    }

    /// 是否有阻塞脚本推进的 `.rat` 动画正在等待到点（`anim_flag != 0`）。
    ///
    /// 对应原版 `sub_429F20`/`sub_42A140` 调 `sub_423FF0(this, 18)` 阻塞脚本
    /// （`adv+0x130 = 18`，见 `0x429F54` / `0x42A160`）、`sub_42A250` 到点时调
    /// `sub_423FD0(this)` 解除等待的闸门（`adv+0x130 = 1` 并开取指闸门，
    /// `0x423FD8`）。`\RatWait` 清 `0xF264`（`0x42A22D`）但不写状态。
    ///
    /// ★ 2026-12-17 起由 [`AdvScene::rat_blocking`] 用在 `adv_state()` 里：
    /// Backlog 的白名单（原版只认状态 5/6）问的是「脚本是否被 rat 挂起」，
    /// **不是**「槽里还有没有对象」（[`Self::active_slots`]，那是 `sub_42A360(0x10)`
    /// 的语义，动画放完仍挂在屏上的槽照样算）。见 `docs/125`。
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
        // 这里实现 (a)：`rat_id` 与已加载相同时**不重传贴图**，但对象状态必须
        // 重新走一遍 `SetEffect(1)`（`restart_effect`）—— 原版每次 `\RatShow` 都是
        // `CloseGObj` + `OpenGObj` + `SetEffect(1)`，是「重新播一遍淡入」，
        // 不是「接着上次播」。
        //
        // ⚠ 旧实现只在 `animate` 时才重置那根 tick、`!animate` 时直接 return，
        // 于是「重新显示一个已经冻结（甚至已 `Show(0)` 隐藏）的层」时画面什么都不变。
        let same_rat = self.slots[idx].scene.is_some() && self.slots[idx].rat_id == u32::from(rat_id);
        if same_rat {
            if let Some(sc) = self.slots[idx].scene.as_mut() {
                sc.restart_effect();
            }
            self.slots[idx].rat_id = u32::from(rat_id);
            return;
        }

        // ---- ③ 查表 + ④ 加载 ----
        let loaded = self.load_into(idx, rat_id, assets, renderer);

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
            //
            // ★ 2026-12-17：`sub_423FD0` 同时把 `adv+0x130` 写回 1、把脚本放行。
            // 本移植把 `anim_flag` 当作「脚本是否被 rat 挂起」（`waiting()` →
            // `AdvScene::rat_blocking()`）：若这里不清 0，资源缺失时
            // `anim_flag` 会永远停在 1（`tick` 对没有 scene 的槽直接 `continue`），
            // Backlog 就再也打不开。原版此刻状态已由 `sub_423FD0` 回到 1，
            // 所以这里一并清掉 —— 这是「放行」的同义动作，不是新语义。
            self.anim_flag = ANIM_FLAG_OFF;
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
        // 原版 `sub_429F20` 在 `OpenGObj` 新对象之前先 `CloseGObj` 该槽旧对象
        // （`0x429Fxx` 的 `CGMan::CloseGObj(*(CGMan **)(this + 36), old)`）。
        // 旧对象持有的贴图在这里有 `Renderer` 可用 ⇒ 立刻 `free_texture`，
        // 不能像旧实现那样直接丢弃 `RatScene`（那会把句柄一起丢掉 → 泄漏）。
        if let Some(mut old) = self.slots[idx].scene.take() {
            for id in old.drain_textures() {
                renderer.free_texture(id);
            }
        }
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
                Ok(Some((w, h, id, add, _origin, prio))) => {
                    // 贴图头 `+0x08` → TextureTable 的 priority：子对象按它排序绘制
                    // （原版 `CGTexObj::Load` 写 `CGObj+0x0C`，`docs/152`）。
                    tex_table.insert_with_priority(tex_name, w, h, prio);
                    ids.push(Some(id));
                    additive.push(add);
                }
                // 本来就不是贴图（.prm / 多帧 .tan）或取不到：填 0 面积，
                // `plan_frame` 会把对应四边形标成 visible == false。
                // docs/165：`.tan` 仍登记头 `+0x14` 的 priority（原版 CGTanObj::Load
                // 写 CGObj+0x0C），使 plan 排序键与原版一致；其余保持未登记（按 0）。
                // docs/169：单帧 `.tan` 已在上面 `load_texture` → `Ok(Some(..))` 分支
                // 解出帧 0（49×33 + 句柄），走到这里的 `.tan` 只剩多帧（或损坏）的。
                Ok(None) | Err(_) => {
                    match tan_header_priority(assets, tex_name) {
                        Some(prio) => {
                            tex_table.insert_with_priority(tex_name, 0, 0, prio);
                        }
                        None => {
                            tex_table.insert(tex_name, 0, 0);
                        }
                    }
                    ids.push(None);
                    additive.push(false);
                }
            }
        }

        println!(
            "  \\RatShow {}（{} 个对象，静止帧 {} / 淡出终点 {} tick，priority {} → {}）",
            prepared.full_path,
            prepared.rat.num_objects(),
            prepared.rat.rest_tick(),
            prepared.rat.end_tick(),
            prepared.rat.priority,
            Tier::from_priority(prepared.rat.priority).label()
        );

        let priority = prepared.rat.priority;
        self.slots[idx].scene = Some(RatScene::new(
            prepared.rat,
            tex_table,
            ids,
            additive,
            priority,
            prepared.file,
        ));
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
            // 机器码还调了 `sub_423FF0(this, 18)`（引擎状态机 ← 18）。
            // 那是**引擎内部状态机**的调用，没有对应的可观察语义被我们建模
            // （它不是「放行脚本」——放行是 sub_423FD0）。所以只记在注释里，不实现。
        } else {
            self.slots[idx].ceiling = 0;
            // 机器码明确：这一支**不**修改 0xF264
        }

        // ---- `SetEffect(cm, gobj, 2, 0, 0, 0)`：**两支都调** ----
        //
        // 实参顺序由 `Iks2DGrp.dll` 导出名钉死
        // （`?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z`：void* 在 enum 之前）。
        // 伪 C 与机器码在此一致 —— 早期文档曾误称「伪 C 写反了」，已撤回（`docs/60` H1）。
        //
        // `effect == 2` 的语义**已经从机器码钉死**（`sub_620947B0` 的 e==2 分支，
        // 见 [`RatScene::start_fade_out`]）：清 bit0/bit1/bit3、置 bit4，
        // 并把 effect 播放头设回 `fade_in`。所以「淡出」是真的淡出 ——
        // 播放头从静止帧 `fade_in` 走到 `fade_out`，非循环对象逐帧采样，
        // 走到终点再 `Show(0)`。
        //
        // ⚠ 旧实现把这一步跳过了（注释说「effect=2 未确认」），改成
        // 「`counter` 爬到 3 就直接丢 scene」—— 那是**硬切**，不是淡出，
        // 而且依赖了那个已被删除的条件化 `counter++`（见 [`Slot::counter`]）。
        if let Some(scene) = self.slots[idx].scene.as_mut() {
            scene.start_fade_out();
        }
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

    /// 按住 Ctrl（快进）时 `.rat` 时间轴的倍率。
    ///
    /// 依据（同类机制，**不是** ADV `.rat` 自己的机器码）：原版所有由 CGMan
    /// 驱动、自己轮询 Ctrl 的导演，都是把 `UpdateObjects` 的毫秒数乘 10 ——
    /// 菜单 `0x4127F0`（`dt*10`）、过场 eyecatch `0x40DFF0`（`v8*10`），见
    /// `docs/128` §1.1 表。`CGRatObj::Update` 单次最多推进 3 tick
    /// （[`MAX_TICKS_PER_UPDATE`]），所以 ×10 实际效果是「每帧 3 tick」。
    ///
    /// ⚠ **ADV 的 `\RatShow`/`\RatClear` 在机器码里没有 Ctrl 缩放**：
    /// `sub_423550` 状态 18 落 default → `UpdateObjects(dt*1000)` 原样；
    /// `CGRatObj::Update`（`sub_62094A10`）不轮询键盘。这里是按玩家验收要求
    /// 补的加速（`docs/140` §三），口径取「同类导演的 ×10」，与机器码有意偏差。
    pub(crate) const SKIP_SPEEDUP: u32 = 10;

    /// 把这一帧真实毫秒换成喂给 `.rat` 时间轴的毫秒：按住 Ctrl → ×10。
    ///
    /// 饱和乘：极端大的 `dt`（卡顿后第一帧 / 测试传 1e9）不会溢出成小数。
    pub(crate) fn frame_ms(delta_ms: u32, skip_held: bool) -> u32 {
        if skip_held {
            delta_ms.saturating_mul(Self::SKIP_SPEEDUP)
        } else {
            delta_ms
        }
    }

    /// 每帧推进：`CGRatObj::Update`（`sub_62094A10`）+ 到点消息 `0x4845` → `sub_42A250` 的等价物。
    ///
    /// 机器码（`0x42A250` 逐行）：
    ///
    /// ```asm
    /// 0x42A25A: lea  eax, [esi+0xF168]   ; 槽表：+4 是 GObj*
    /// 0x42A260: cmp  [eax], ecx / je     ; 先按 GObj 指针**找槽**
    ///           没对象的槽根本不进循环
    /// 0x42A27F: mov  dl, [eax+esi]       ; counter
    /// 0x42A285: inc  dl                  ; ★ **无条件** +1
    /// 0x42A287: mov  [ebp], dl
    /// 0x42A28A: mov  cl, [esi+0xF264]    ; 全局动画标志
    /// 0x42A290: test cl, cl / je  skip   ; 标志 0 → 跳过整段到点判定
    /// 0x42A2AE: cmp  ecx, eax            ; ceiling vs counter
    /// 0x42A2B0: ja   skip                ; ceiling > counter → 还没到点
    /// 0x42A2B4: call 0x423FD0            ; ★ 到点 → 解除脚本等待
    /// 0x42A2B9: mov  [ebx], 0            ; ceiling = 0
    /// 0x42A2BF: mov  [0xF264], 0         ; 全局标志 = 0
    /// 0x42A2CB: cmp  eax, 3 / ja         ; 跳表只有 case 3 非空
    /// 0x42A2D7: mov  [edi+esi+0xF164], 0 ; ★ counter == 3 → 清 RAT 号
    /// ```
    ///
    /// # 2026-12-18（docs/157）：`counter++` 由「每帧一次」改为「每条 0x4845 一次」
    ///
    /// `sub_42A250` **只**由 `sub_423850` 的 `a2 == 18501 (0x4845)` 分支调用
    /// （`GA_chs_window.c:27394`），而 `0x4845` 是 `CGRatObj::Update` 在
    /// `fade_in` / `fade_out` 两处 `PostMessageA` 发出的（`Iks2DGrp.c:19065 / :19097`）。
    /// 旧实现（docs/125 时代）让本函数对每个在屏槽**每帧** `counter++`：
    ///
    /// * `\RatShow(_,1,_)` 的 `ceiling=1, counter=0` ⇒ 第一帧就「到点」，
    ///   不是 `.rat` 走到 `fade_in` 的那一帧（`pvscr00` 要 25 tick）；
    /// * `\RatClear(_,1)` 的 `ceiling=3, counter=2` ⇒ 下一帧就「到点」，
    ///   淡出段才刚起步，远没到 `fade_out`（`pvscr00` 要 25 tick）。
    ///
    /// 现在 `counter++` 只由 [`RatScene::advance`] 的返回值驱动（它报出本次
    /// `Update` 发了几条 `0x4845`）：到 `fade_in` 一条、到 `fade_out` 一条。
    /// 每条消息里仍然**无条件** `counter++`（2026-12-10 修掉的缺陷保持修好：
    /// `anim_flag` 只门控「到点放行」那一段，不门控 `counter++` / `counter == 3` 清号）。
    ///
    /// 返回值：`true` = 「这一帧有槽到点、脚本应被放行一次」（原版 `sub_423FD0`：
    /// 状态 18 → 1、`X+0x10 ← 1` 开取指闸门）。调用方 `AdvScene::tick` 据此
    /// 放行被冻结的驱动取指并继续 `advance()`（`AdvDriver::release_rat_hold`）。
    ///
    /// # 2026-12-18（docs/161）：多槽同帧消息的消费次序 = 原版 CGMan 对象树序
    ///
    /// 原版 `CGMan::UpdateObjects`（`Iks2DGrp.c:7150`）按**中序**遍历
    /// CGMan 的红黑树，每到一个对象调 `Update`（虚表 +0x28 → `sub_62094A10`）。
    /// 树的比较键 `sub_6208BC20`（`:9885`）= `(obj+0x0C priority, obj+0x2C, 地址)`：
    ///
    /// * `obj+0x0C` = `.rat` 文件头 `+0x10` 的 priority（`sub_620942D0` 的
    ///   `*((_DWORD*)this+3) = *(_DWORD*)(v6+16)`，`:18544`）；
    /// * `obj+0x2C` 在基类构造 `sub_6208BD20` 里清零、CGRatObj 各方法从不写它 ⇒ 恒 0；
    /// * 同 priority 时原版退化为**堆地址序**（分配器产物，不可复现）。
    ///
    /// `CGRatObj::Update` 在到 `fade_in` / `fade_out` 那一拍直接 `PostMessageA(0x4845)`；
    /// 窗口消息队列是 FIFO ⇒ `sub_423850` → `sub_42A250` 的消费次序 = **priority 升序**
    /// （同 priority 为地址序）。**不是槽号序**（槽号只是 `\RatShow` 的第一参数）。
    /// 本实现先把每个在屏场景各自 `advance()` 收集消息，再按
    /// `(scene.priority(), 槽号)` 排序消费；槽号只作同 priority 的确定性 tie-break。
    /// 差异只可能出现在「同帧两条以上 0x4845 + 全局 `anim_flag` 只有一个」时：
    /// 谁先到由 priority 决定（先到者可能吃掉 `anim_flag`，后到者的 ceiling 不被清）。
    ///
    /// `delta_ms` 是喂给 `.rat` 时间轴的毫秒数（`frame_ms(dt_ms, skip_held)`，
    /// Ctrl 快进时 ×10，见 docs/140）。
    pub fn tick(&mut self, delta_ms: u32) -> bool {
        let mut advanced = false;

        // ---- 第 1 步：每个在屏对象各自 Update（`CGRatObj::Update`）----
        //
        // 收集本次 Update 发出的 `0x4845` 消息（到 fade_in / fade_out 各一条）。
        // 原版 UpdateObjects 虽然也是 priority 升序推进，但每个对象的 `advance`
        // 只写自己的时间轴/标志；消息的消费（下面的第 2 步）是窗口消息队列稍后
        // 才做的 —— 所以「先全部推进、再按原版队列序消费」与逐对象「推进+投递」
        // 的最终语义等价。
        //
        // 空槽不进循环（原版 `sub_42A250` 按 GObj 指针找槽；没对象的槽 counter 不动）。
        let mut pending: Vec<(u32, usize)> = Vec::new();
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            let Some(scene) = slot.scene.as_mut() else {
                continue;
            };
            let messages = scene.advance(delta_ms);
            if messages > 0 {
                let priority = scene.priority();
                for _ in 0..messages {
                    pending.push((priority, idx));
                }
            }
        }

        // ---- 第 2 步：按原版窗口消息队列的投递次序消费 `0x4845` ----
        //
        // 原版 PostMessageA 是 FIFO；投递次序 = CGMan 红黑树中序（`sub_6208BC20` 的
        // 比较键 `(priority, obj+0x2C=0, 堆地址)`）⇒ **priority 升序**。
        // 同 priority 的堆地址序不可复现，这里用槽号作确定性 tie-break。
        pending.sort_by_key(|&(priority, idx)| (priority, idx));
        for (_, idx) in pending {
            let slot = &mut self.slots[idx];

            // counter++：**无条件**（`0x42A27F..0x42A287`）—— 不看 anim_flag。
            slot.counter = slot.counter.wrapping_add(1);

            // ---- 到点判定：整段由 `test cl,cl / je` 门控（`0x42A28A..0x42A294`）----
            if self.anim_flag != 0 && slot.ceiling <= u32::from(slot.counter) {
                // ★ 到点：原版 `sub_423FD0(this)` 解除脚本等待（state ← 1、开闸门）
                slot.ceiling = 0;
                self.anim_flag = ANIM_FLAG_OFF;
                advanced = true;
            }

            // ---- 跳表唯一非空 case 3：清 RAT 号（`0x42A2CB..0x42A2DA`）----
            if slot.counter == COUNTER_CLEAR_RAT {
                slot.rat_id = 0;
            }
        }

        // ---- 第 3 步：淡出段走到 `fade_out` ⇒ 原版 `Show(0)` 的槽进 gc ----
        //
        // 到这一步这一层一个四边形都不产出了，我们把 scene 丢掉：视觉等价，而且能
        // 真正断开这一层持有的 GPU 纹理句柄记录（原版保留 GObj 只是等槽被复用）。
        for slot in &mut self.slots {
            let hidden = slot.scene.as_ref().is_some_and(|s| s.is_hidden());
            if hidden {
                // `Show(0)`：原版对象不再进渲染树，贴图由 GObj 的析构/Release
                // 回收。我们的 `RatScene` 持有一组独立 `TextureId`，先挪到 gc
                // 队列，等有 `Renderer` 时由 `flush_gc` / `drain_textures` 释放。
                if let Some(scene) = slot.scene.take() {
                    self.gc.push(scene);
                }
            }
        }
        advanced
    }

    /// ★ docs/135：旧 ADV 节点被销毁时，16 槽叠加层随节点一起消失。
    ///
    /// 原版槽表（`this+0xF164`）是 ADV 场景对象内的成员 ⇒ `\Exit(5)` 的
    /// `0x405C70 sub=1` 销毁旧节点时全部清空；新 ADV 节点（type 1，ctor
    /// `0x42B620`）是全新零表。这里把当前 16 槽里的 `RatScene` 全部挪进
    /// `gc`（下一次 `flush_gc(renderer)` 释放贴图），槽与全局动画标志归零，
    /// 保留 `ADV_RAT` 表本身（它是只读资源）。
    pub fn retire_all_for_new_adv_node(&mut self) {
        for slot in &mut self.slots {
            if let Some(scene) = slot.scene.take() {
                self.gc.push(scene);
            }
            *slot = Slot::default();
        }
        self.anim_flag = ANIM_FLAG_OFF;
    }

    /// 把 `tick()` 期间退场的场景持有的贴图真正还给 `Renderer`。
    ///
    /// 调用点：`AdvScene::build_sprites` 开头（此时一定有 `&mut Renderer`）
    /// 与 `AdvScene::sprites()` 的入口（即使这一帧在放影片 / 过场，也先把
    /// 上一帧退场队列清掉）。重复调用幂等。
    pub fn flush_gc(&mut self, renderer: &mut Renderer) {
        for mut scene in self.gc.drain(..) {
            for id in scene.drain_textures() {
                renderer.free_texture(id);
            }
        }
    }

    /// 交出全部槽 + gc 队列里记着的贴图句柄（窗口关闭 / 切回标题时调）。
    ///
    /// 旧实现用 `sprites_by_tier()` 遍历**当前帧可见四边形**来释放：一张
    /// `.rat` 里当前帧不可见的对象（alpha=0 / stretch=0）的贴图会漏掉，
    /// 同一张贴图被多个对象引用时还会重复 `free_texture`。这里按
    /// `RatScene::ids`（每个贴图名一个句柄）交出，每个句柄恰好一次。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out = Vec::new();
        for slot in &mut self.slots {
            if let Some(scene) = slot.scene.as_mut() {
                out.extend(scene.drain_textures());
            }
        }
        for scene in &mut self.gc {
            out.extend(scene.drain_textures());
        }
        self.gc.clear();
        out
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

    /// 这一帧要画的、priority 落在 `[lo, hi]` 闭区间内的 `.rat` 精灵。
    ///
    /// # 为什么需要按真实 priority 取，而不是只用 5 档 `Tier`
    ///
    /// 原版 `—.rat` 对象和 UI 窗口 / 按钮在**同一棵红黑树**里按 `.rat` 头
    /// `+0x10` 的 priority 全局排序（`docs/37` §4.4；`CGRatObj::Open` 把
    /// `.rat` 头 `+0x10` 写到对象 `+0x0C`）。UI 的 priority 横跨好几个数量级
    /// （`TALK_WIN` 4368 / A 组按钮 4384..4386 / 文字 61440 / `BS_WIN` 6400 /
    /// B 组按钮 6416..6418），而 97% 的 `.rat` 在 4369..6166 —— 只用一个
    /// `BelowText` 档插在 UI 之后会把这些 `.rat` 一律压在 `BS_WIN`(6400)、
    /// `TELOP_WIN`(6400)、B 组按钮(6416) 之上，与 priority 顺序相反。
    /// `build_sprites` 因此按 priority 区间分段取精灵，把它们插到对应
    /// UI 段之间。
    ///
    /// 区间外的场景不产出；调用方保证所有区间并起来覆盖整个 `u32`，
    /// 这样每个场景恰好在所属区间的那个调用点输出一次。
    pub fn sprites_in_priority_range(&self, lo: u32, hi: u32) -> Vec<SpriteDraw> {
        if lo > hi {
            return Vec::new();
        }
        let mut out = Vec::new();
        for slot in &self.slots {
            let Some(scene) = slot.scene.as_ref() else {
                continue;
            };
            if scene.priority() >= lo && scene.priority() <= hi {
                out.extend(scene.sprites());
            }
        }
        out
    }

    /// 是否一个槽都没有内容（调用方可以据此跳过整块）。
    #[allow(dead_code, reason = "诊断接口：实机判断是否有叠加层在画")]
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|s| s.scene.is_none())
    }
}

// ---------------------------------------------------------------------------
// 「不属于 16 槽表」的独立 `.rat` 场景（章节标题卡）
// ---------------------------------------------------------------------------

/// 把一张**已经解析好**的 `.rat` 装成 [`RatScene`]：收集贴图 → 解码 → 上传。
///
/// # 为什么不复用 [`RatLayer::show`]
///
/// 那张 16 槽表是 `ADV_RAT` 段（序号 → 文件名）的消费方，而章节标题卡的资源
/// 来自另一条链路（`ga_base.tbl` 的 `[TEX32] CHAPTER`，由
/// `modes::chaptertitle` 的路由渲染出来）。两者**资源来源**不同，
/// 但**对象语义**相同（`CGRatObj` + `SetEffect(1)/(2)`），所以这里只复用
/// [`RatScene`] 这一层，不复用槽管理。
///
/// 失败只可能发生在「读不到条目」；单张贴图坏掉按占位处理（与原版
/// `OpenGObj` 部分失败的表现一致：那张图不画，其它照画）。
pub(crate) fn scene_from_rat(
    rat: fmt_rat::Rat,
    assets: &Assets,
    renderer: &mut Renderer,
    entry: &str,
) -> Result<RatScene, String> {
    let priority = rat.priority;
    let names = collect_textures(&rat);
    let mut table = TextureTable::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());
    let mut additive = Vec::with_capacity(names.len());
    let mut origins: BTreeMap<String, (i32, i32)> = BTreeMap::new();
    // `.prm` 先建表：它不是贴图，几何与混合位来自文件本身（颜色每帧跟关键帧）。
    // 返回的 `prm.aux` 就是 `.prm` 文件头 `+0x08`，原版 `CPRMObj::Open` 把它赋值给
    // `CGObj+0x0C`（与贴图头同一个排序主键）⇒ 必须随 `TextureTable` 一起交给 plan
    // 排序，否则 `.prm` 子对象会被当成 priority 0（`docs/152`）。
    let (prm, prm_priorities) = crate::modes::collect_prms(assets, &names);
    for name in &names {
        match load_texture(assets, renderer, name) {
            Ok(Some((w, h, id, add, origin, prio))) => {
                // 贴图头 `+0x08` = 子对象 priority（`CGTexObj::Load` → `CGObj+0x0C`）。
                table.insert_with_priority(name, w, h, prio);
                ids.push(Some(id));
                additive.push(add);
                if let Some(o) = origin {
                    origins.insert(name.to_ascii_lowercase(), o);
                }
            }
            // 本来就不是静态贴图（`.prm` / 多帧 `.tan`）：占位成 0 面积，不塞假句柄。
            Ok(None) => {
                // `.prm` 仍要登记它自己的 priority（文件头 aux）——几何走 `PrmTable`。
                // docs/165：`.tan` 的 `CGObj+0x0C` 来自 TAN 头 `+0x14`（原版
                // `CGTanObj::Load` `sub_62099DE0`：`*((_DWORD *)this + 3) = v20[5]`），
                // 也登记进来；docs/169：单帧 `.tan` 已在 `load_texture` 里解出帧 0
                // （`Ok(Some)` 分支，尺寸 49×33 + 帧句柄），走到这里的只剩**多帧**
                // `.tan`（本层不播时间轴 → ids=None、0 面积不可见，只登记排序键）。
                // 其余（未知/读不到）保持 plain insert（按 0）。
                if let Some(&prio) = prm_priorities.get(&name.to_ascii_lowercase()) {
                    table.insert_with_priority(name, 0, 0, prio);
                } else if let Some(prio) = tan_header_priority(assets, name) {
                    table.insert_with_priority(name, 0, 0, prio);
                } else {
                    table.insert(name, 0, 0);
                }
                ids.push(None);
                additive.push(false);
            }
            Err(why) => {
                eprintln!("    {name}: {why}");
                table.insert(name, 0, 0);
                ids.push(None);
                additive.push(false);
            }
        }
    }
    // 按钮四态变体（`%sf` / `%sl` / `%sb`）：原版 `AddButton` `0x62092710` 对每个
    // 按钮对象的**常态贴图名**派生 `%sf%s` / `%sl%s` / `%sb%s` 再 `OpenGObj` 按名字
    // 查容器。变体不在 `.rat` 的对象名里（`pebtn00f.t32`、`pdbtn00f.t32` 都只存在于
    // 容器）——所以必须按按钮的 base 名派生后查，不能只查 `collect_textures`。
    // 容器里没有的变体静默跳过（原版 `OpenGObj` 返回 NULL → 该态回退常态）。
    let mut variants: BTreeMap<(String, char), (TextureId, u32, u32, bool)> = BTreeMap::new();
    let mut seen_bases: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for obj in rat.objects() {
        if obj.button_id < 0 {
            continue;
        }
        let base_key = obj.name.to_ascii_lowercase();
        if !seen_bases.insert(base_key.clone()) {
            continue;
        }
        for suffix in ['f', 'l', 'b'] {
            let Some(vname) = variant_name(&obj.name, suffix) else {
                continue;
            };
            match load_texture(assets, renderer, &vname) {
                Ok(Some((w, h, vid, vadd, vorigin, _vprio))) => {
                    table.insert(&vname, w, h);
                    if let Some(o) = vorigin {
                        origins.insert(vname.to_ascii_lowercase(), o);
                    }
                    variants.insert((base_key.clone(), suffix), (vid, w, h, vadd));
                }
                // docs/169：**单帧** `.tan` 变体（`%sf` `pxbtn01f.tan` / `%sl`
                // `pxbtn01l.tan`，各 1 帧 49×33）已由 `load_texture` 解出帧 0 走上面的
                // `Ok(Some)` 分支收进 `variants`；走到这里的 `.tan` 变体是**多帧**
                // （`%sb` `pxbtn01b.tan` / `cxbtn01b.tan` 7 帧呼吸模糊）——`RatScene`
                // 不播帧时间轴，跳过（title 的 `LoadedScene` 用 `tan_anims` 播它）。
                Ok(None) => {}
                // 容器里没有这张变体：正常（这组按钮只有 `%sf`，没有 `%sl/%sb`）。
                Err(_) => {}
            }
        }
    }
    let mut scene = RatScene::new(rat, table, ids, additive, priority, entry.to_owned());
    scene.set_prm(prm);
    scene.set_button_variants(variants, origins);
    Ok(scene)
}

/// 不碰 GPU 的同形构造：贴图表与句柄都为空（时长/相位照常可测）。
///
/// 存在的理由与 [`RatLayer::prepare_for_test`] 相同：没有窗口的单元测试
/// 必须能验证「入场多久、什么时候可以输入、淡出多久、什么时候隐藏」，
/// 否则这些判据只能靠真机截图看，那就不是可复现的验证。
#[cfg(test)]
pub(crate) fn scene_without_gpu(rat: fmt_rat::Rat, entry: &str) -> RatScene {
    RatScene::new(
        rat,
        TextureTable::new(),
        Vec::new(),
        Vec::new(),
        0,
        entry.to_owned(),
    )
}

/// 测试用：不碰 GPU 地把一个槽装成「`.rat` 在屏」的状态。
///
/// 模拟 `\RatShow(槽, animate, …)` 的状态字：场景 = 合成 `.rat` 的空壳
/// （[`scene_without_gpu`]）、`rat_id = 1`，[`RatLayer::begin_show`] 写
/// `anim_flag` / `ceiling` / `counter = 0`。用于 `AdvScene::adv_state()` /
/// `open_backlog()` 的判据测试（`docs/125`）。
#[cfg(test)]
impl RatLayer {
    pub(crate) fn install_slot_for_test(&mut self, slot: u8, animate: bool) {
        let idx = usize::from(slot);
        if idx >= SLOT_COUNT {
            return;
        }
        let rat = crate::modes::minimal::synthetic_rat(&["pkbase00.tbm"], 600, 20, 40);
        self.slots[idx].scene = Some(scene_without_gpu(rat, "test"));
        self.slots[idx].rat_id = 1;
        self.begin_show(slot, animate);
    }

    /// 测试专用：不碰 GPU 地执行一条 `.rat` 指令（生产 [`RatLayer::apply`] 的替身）。
    ///
    /// `AdvScene` 的单元测试没有 `Renderer`（`AdvScene::sprites()` 需要真窗口），
    /// 所以驱动排队的三条 `\Rat*` 指令要有一条无 GPU 的落地路径才能测「脚本冻结 →
    /// `.rat` 到点 → 放行」。本方法只替换**贴图上传**这一步：
    ///
    /// * `\RatShow` 走与生产 [`RatLayer::show`] **同一个** [`RatLayer::begin_show`]、
    ///   同一个 `same_rat` 复用分支、同一个失败放行；加载用的是真 `ADV_RAT` 查表 +
    ///   真 `.rat` 解析（[`RatLayer::prepare`]），只是把 `RatScene` 的贴图表/句柄留空
    ///   （[`scene_without_gpu`]）—— 时间轴（fps / fade_in / fade_out）与生产逐字段一致；
    /// * `\RatClear` / `\RatWait` 与生产完全同一个函数（它们本来就不碰 GPU）。
    ///
    /// ⚠ 只有 `#[cfg(test)]`：生产路径仍然是 `show()` 里的 GPU 上传。
    pub(crate) fn apply_without_gpu_for_test(&mut self, cmd: Command, assets: &Assets) {
        match cmd {
            Command::RatShow {
                slot,
                animate,
                rat_id,
            } => {
                let Some(idx) = self.begin_show(slot, animate) else {
                    return;
                };
                let same_rat = self.slots[idx].scene.is_some()
                    && self.slots[idx].rat_id == u32::from(rat_id);
                if same_rat {
                    if let Some(sc) = self.slots[idx].scene.as_mut() {
                        sc.restart_effect();
                    }
                    self.slots[idx].rat_id = u32::from(rat_id);
                    return;
                }
                match self.prepare(rat_id, Some(assets)) {
                    Ok(p) => {
                        self.slots[idx].scene = Some(scene_without_gpu(p.rat, &p.file));
                        self.slots[idx].rat_id = u32::from(rat_id);
                    }
                    Err(_) => {
                        // 与生产 `show()` 的「加载失败」尾段一致：放行脚本 + 清 ceiling。
                        self.slots[idx].rat_id = 0;
                        if self.slots[idx].ceiling != 0 {
                            self.slots[idx].ceiling = 0;
                            self.anim_flag = ANIM_FLAG_OFF;
                        }
                    }
                }
            }
            Command::RatClear { slot, fade } => self.clear(slot, fade),
            Command::RatWait { slot, mode } => self.wait(slot, mode),
        }
    }
}

/// 测试用：带真实尺寸表、但不传 GPU 句柄的 [`RatScene`]。
///
/// 给 `RatScene::click_button_at` 的命中测试用：`plan_frame` 需要贴图尺寸才
/// 能算出 `dest` 矩形（`scene_without_gpu` 的空表会让所有四边形退化成 0 面积）。
#[cfg(test)]
pub(crate) fn scene_with_table_without_gpu(
    rat: fmt_rat::Rat,
    table: TextureTable,
    entry: &str,
) -> RatScene {
    let n = table.len();
    RatScene::new(
        rat,
        table,
        vec![None; n],
        vec![false; n],
        0,
        entry.to_owned(),
    )
}

/// 测试用：**按真实 GPU 路径的形状**装一个 `RatScene`，只是不上传 GPU。
///
/// 与 [`scene_from_rat`] 的差别只有 `load_texture` 的最后一步 `renderer.upload`：
/// 尺寸表、`ids` 的「哪些槽位是贴图（`Some`）/ 哪些不是（`None`）」、`additive`、
/// `PrmTable` 都与生产路径同一形状 —— 贴图名按 [`collect_textures`] 的下标，
/// 非贴图扩展名（`.prm` / `.tan`）给 `None`，其余给一个假句柄 `Some(TextureId(1000+i))`。
///
/// 为什么需要它：`scene_with_table_without_gpu` 把**所有** `ids` 都填 `None`，
/// 于是 `RatScene::sprites()` 的 `let Some(Some(id)) = self.ids.get(quad.texture)`
/// 把每个贴图四边形都 `continue` 掉了 —— 测 `Eye.sprites()` 时永远只剩空列表，
/// 测不出「真实路径下谁被提交、按什么顺序提交」（docs/129）。
#[cfg(test)]
pub(crate) fn scene_like_gpu_without_upload(
    rat: fmt_rat::Rat,
    table: TextureTable,
    prm: PrmTable,
    entry: &str,
) -> RatScene {
    let priority = rat.priority;
    let names = collect_textures(&rat);
    assert_eq!(
        names.len(),
        table.len(),
        "尺寸表必须与 collect_textures 同下标（{entry}）"
    );
    let mut ids = Vec::with_capacity(names.len());
    let mut additive = Vec::with_capacity(names.len());
    for name in &names {
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        // docs/169：生产 `load_texture` 对**单帧** `.tan` 解帧 0 并 `upload_cached`
        // （`ids[下标] = Some(帧句柄)`，尺寸由调用方的表给成帧 0 的 49×33）；
        // 这里按同一形状给假句柄。多帧 `.tan`（或损坏的）表里仍是 `(0,0)` → `None`。
        let single_frame_tan =
            ext == "tan" && table.size_of(name).is_some_and(|(w, h)| w > 0 && h > 0);
        if single_frame_tan {
            ids.push(Some(TextureId(1000 + ids.len() as u32)));
            additive.push(false);
        } else if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
            ids.push(None);
            additive.push(false);
        } else {
            // 生产的 `load_texture` 在这里给 `renderer.upload_cached(name, &surface)` 的句柄（`Some`）。
            ids.push(Some(TextureId(1000 + ids.len() as u32)));
            // additive 位来自 `Header::is_additive()`；pebtn*.t32 / peline.t32 / peyeNN.tbm 都不是加色。
            additive.push(false);
        }
    }
    let mut scene = RatScene::new(rat, table, ids, additive, priority, entry.to_owned());
    scene.set_prm(prm);
    scene
}

/// 测试夹具：按**真实容器**给 [`RatScene`] 的按钮装上 `%sf/%sl/%sb` 变体表与原点表
/// （假句柄从 5000 起、不碰 GPU）。与 `scene_from_rat` 同一条「按按钮 base 名派生 →
/// 查容器 → 有则入表」的规则，只把 `renderer.upload` 换成假 `TextureId`。
///
/// 给 eyecatch 的无 GPU 测试用：证明「悬停 → `sprites()` 里换成 `pebtnXXf.t32`」这条
/// 绘制链在真数据上成立（不是合成表）。
#[cfg(test)]
impl RatScene {
    /// 测试用：某按钮的四态变体现已装上的（假）句柄。`None` = 该变体不在容器里/未装。
    pub(crate) fn variant_texture_for_test(
        &self,
        base: &str,
        suffix: char,
    ) -> Option<TextureId> {
        self.variants
            .get(&(base.to_ascii_lowercase(), suffix))
            .map(|&(id, _, _, _)| id)
    }

    pub(crate) fn attach_real_button_variants_for_test(&mut self, assets: &Assets) {
        let mut next = 5000u32;
        let read_origin = |bytes: &[u8]| -> Option<(i32, i32)> {
            if bytes.len() < 0x14 {
                return None;
            }
            Some((
                i32::from_le_bytes(bytes[0x0C..0x10].try_into().ok()?),
                i32::from_le_bytes(bytes[0x10..0x14].try_into().ok()?),
            ))
        };
        let objs: Vec<(i32, String)> = self
            .rat
            .objects()
            .iter()
            .filter(|o| o.button_id >= 0)
            .map(|o| (o.button_id, o.name.clone()))
            .collect();
        for (_id, base) in objs {
            let base_key = base.to_ascii_lowercase();
            if !self.origins.contains_key(&base_key) {
                if let Ok(bytes) = assets.read_path(&base) {
                    // docs/169：`.tan` 的 origin 在内嵌帧头（+0x0C/+0x10），不是 TAN 头
                    // 同偏移处（那里是 frameCount / 默认序列下标）——与生产 `load_texture`
                    // 对单帧 `.tan` 返回 `Some((header.pos_x, header.pos_y))` 同源。
                    let origin = if base.to_ascii_lowercase().ends_with(".tan") {
                        fmt_tan::Tan::parse_any(&bytes)
                            .ok()
                            .and_then(|t| t.frames.first().copied())
                            .and_then(|f| fmt_image::Header::parse(f).ok())
                            .map(|h| (h.pos_x, h.pos_y))
                    } else {
                        read_origin(&bytes)
                    };
                    if let Some(o) = origin {
                        self.origins.insert(base_key.clone(), o);
                    }
                }
            }
            for suffix in ['f', 'l', 'b'] {
                let Some(vname) = variant_name(&base, suffix) else {
                    continue;
                };
                if self.variants.contains_key(&(base_key.clone(), suffix)) {
                    continue;
                }
                let Ok(bytes) = assets.read_path(&vname) else {
                    continue;
                };
                // docs/169：单帧 `.tan` 变体（`%sf` `pxbtn01f.tan` / `%sl` `pxbtn01l.tan`）
                // 与生产 `load_texture` 同规则——从帧表切出帧 0；多帧 `.tan`（`%sb`
                // 7 帧呼吸模糊）本层不支持，跳过（与 `scene_from_rat` 的 `Ok(None)` 一致）。
                let is_tan = vname.to_ascii_lowercase().ends_with(".tan");
                let frame: &[u8] = if is_tan {
                    let Ok(tan) = fmt_tan::Tan::parse_any(&bytes) else {
                        continue;
                    };
                    if tan.frames.len() != 1 {
                        continue;
                    }
                    tan.frames[0]
                } else {
                    bytes.as_slice()
                };
                let Ok(header) = fmt_image::Header::parse(frame) else {
                    continue;
                };
                let id = TextureId(next);
                next += 1;
                self.table.insert(&vname, header.width, header.height);
                let origin = if is_tan {
                    Some((header.pos_x, header.pos_y))
                } else {
                    read_origin(&bytes)
                };
                if let Some(o) = origin {
                    self.origins.insert(vname.to_ascii_lowercase(), o);
                }
                self.variants.insert(
                    (base_key.clone(), suffix),
                    (id, header.width, header.height, header.is_additive()),
                );
            }
        }
        self.refresh_button_availability();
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
            let plan = rt_rat_scene::plan_frame(&rat, tick, &table);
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
        let plan = rt_rat_scene::plan_frame(&rat, best.0, &table);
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
            .map(|tick| rt_rat_scene::plan_frame(&rat, tick, &table).visible_quads().count())
            .max()
            .unwrap_or(0);
        assert!(max_visible > 0, "{file} 在 0..={end} 里一帧可见对象都没有");
    }

    /// 阶段 2 验收：tick 必须由**毫秒累积器**推进，不是「每帧 +1」。
    ///
    /// 机器码（`docs/37` §7.3）：`v7 = deltaMs + this[42];
    /// while (v7 >= v6) { v7 -= v6; ++v9; }`，其中 `v6 = 1000/fps`。
    ///
    /// 这条直接用**真 `RatScene`**（真 `.rat`，fps=60 ⇒ 每帧 16 ms）驱动，
    /// 不再另写一份「逐行对应」的复制品 —— 复制品会和实现各自漂移，
    /// 而且旧版复制品钉的是**错误的钳位点**（`end_tick`）。
    #[test]
    fn stage2_ticks_come_from_millisecond_accumulator() {
        let Some(assets) = real_assets() else { return };
        // pbs01_24.rat：frame=55 / fade_in=19 / fade_out=53（实测）
        let Some(mut scene) = scene_for_test(&assets, "pbs01_24.rat") else {
            return;
        };
        assert_eq!(scene.rat.millis_per_frame(), Some(16), "60fps ⇒ 16ms/tick");

        // `SetEffect(1)` 的 bit0：第一帧把 delta 强制成 1 ms ⇒ 0 tick
        scene.advance(16);
        assert_eq!(scene.effect_tick(), 0, "bit0 那一帧只累计 1ms");

        // 8 ms 一帧：两帧才够一个 tick
        scene.advance(8);
        assert_eq!(scene.effect_tick(), 0, "8ms 不够一 tick，余数留到下帧");
        scene.advance(8);
        assert_eq!(scene.effect_tick(), 1, "累计 16ms 推进 1 tick");

        // 40 ms 一帧 ⇒ 2 tick（余 8）
        scene.advance(40);
        assert_eq!(scene.effect_tick(), 3, "40ms ⇒ 2 tick");

        // 单帧步进钳在 3（`loc_62094AA1` 的 `cmp edi,3 / jl`）：1000ms 也只走 3
        scene.advance(1000);
        assert_eq!(
            scene.effect_tick(),
            6,
            "一次 Update 最多推进 3 tick（0x62094AA1..0x62094ABB 的 clamp）"
        );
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
            gc: Vec::new(),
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
            gc: Vec::new(),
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

    /// `\RatClear(fade=1)` 之后**必须真的淡出**：播放头从 `fade_in` 走到
    /// `fade_out`，走到终点才 `Show(0)`（这一层才被收掉）。
    ///
    /// # 机器码依据
    ///
    /// * `sub_620947B0` 的 e==2 分支（`SetEffect(2)`）：清 bit0/bit1/bit3、置 bit4，
    ///   并且 **`mov [esi+0A0h], [esi+98h]`** —— 播放头被设回 `fade_in`（静止帧），
    ///   从那里开始朝 `fade_out` 走；
    /// * `loc_62094BD4`：`cmp [esi+0A0h], [esi+9Ch]` 相等时 `Show(0)` +
    ///   `PostMessage(0x4845)`；
    /// * `sub_42A250`：`counter` 到 3 只清 `+0xF164`（RAT 号），**不关 GObj**。
    ///
    /// # 为什么必须给槽真的塞一个 scene
    ///
    /// `tick` 是按「槽里有没有对象」决定要不要推进的（原版 `sub_42A250` 按 GObj
    /// 指针找槽）。没有 scene 的槽整个跳过，所以不能只摆 `ceiling`/`counter`
    /// 就指望它会到点。
    #[test]
    fn clear_with_fade_plays_fade_segment_then_hides() {
        let Some(assets) = real_assets() else { return };
        // pbs01_21.rat：frame=74 / fade_in=12 / fade_out=28（实测）
        let Some(scene) = scene_for_test(&assets, "pbs01_21.rat") else {
            return;
        };

        let mut layer = RatLayer::new();
        layer.slots[2].scene = Some(scene);
        layer.slots[2].rat_id = 7;
        advance_frames(layer.slots[2].scene.as_mut().expect("刚放进去"), 200);
        {
            let sc = layer.slots[2].scene.as_ref().expect("推进不丢对象");
            assert_eq!(sc.effect_tick(), 12, "先冻结在 fade_in");
            assert!(sc.is_frozen());
        }

        // `\RatClear(2, 1)`：counter=2、ceiling=3、anim_flag=1、SetEffect(2)
        layer.clear(2, true);
        assert_eq!(layer.counter(2), 2);
        assert_eq!(layer.ceiling(2), 3);
        assert!(layer.waiting());
        {
            let sc = layer.slots[2].scene.as_ref().expect("淡出开始还不该丢");
            assert_eq!(
                sc.effect_tick(),
                12,
                "SetEffect(2) 把播放头设回 fade_in（+0x98），从静止帧起走"
            );
            assert!(!sc.is_hidden(), "还没到 fade_out，不该隐藏");
            assert!(!sc.is_frozen(), "SetEffect(2) 清掉冻结位，否则播放头推不动");
        }

        // ★ docs/157（按机器码更正旧断言）：`counter` 只由 `.rat` 的 `0x4845` 消息驱动
        // （`Iks2DGrp.c:19097`：淡出段播放头 `+0xA0 == fade_out` 时
        // `PostMessage` + `Show(0)`），**不是每帧 +1**。旧断言「下一 tick 就
        // counter 2→3 到点、场景不能丢」钉的是 docs/125 时代的每帧计数器近似 ——
        // 它会让 \RatClear(_,1) 在淡出刚起步时就放行，与机器码不符。
        let mut released = None;
        for frame in 1..=64u32 {
            let got = layer.tick(16);
            if got {
                released = Some(frame);
                break;
            }
            // 放行之前：淡出段尚未到 fade_out ⇒ counter 停在 2、anim_flag 仍为 1。
            assert_eq!(layer.counter(2), 2, "第 {frame} 帧：fade_out 消息未到，counter 不该动");
            assert_eq!(layer.anim_flag(), 1, "第 {frame} 帧：淡出尚未到点，anim_flag 仍为 1");
            let sc = layer.slots[2].scene.as_ref().expect("淡出途中 scene 还在");
            assert!(
                sc.effect_tick() <= 28,
                "第 {frame} 帧：已越过 fade_out(28) 却还没放行"
            );
            assert!(!sc.is_hidden(), "第 {frame} 帧：还没到 fade_out 的 Show(0) 不该隐藏");
        }
        let released = released.expect("淡出段走到 fade_out 必须到点放行");
        assert_eq!(released, 17, "clear 后 effect_tick 12→28 需要 16 帧，第 17 帧 Show(0)+0x4845 放行");
        assert_eq!(layer.counter(2), 3, "fade_out 的 0x4845 → sub_42A250 counter 2→3");
        assert_eq!(layer.ceiling(2), 0);
        assert_eq!(layer.anim_flag(), 0);
        assert_eq!(layer.slots[2].rat_id, 0, "counter==3 清 RAT 号（0x42A2D7）");
        // 放行这一拍对象已经 Show(0)（原版也是同一拍 PostMessage + Show(0)）；
        // 本移植把 Show(0) 后的 scene 挪到 gc 队列等 Renderer 释放贴图。
        assert!(
            layer.slots[2].scene.is_none(),
            "fade_out 到点的同一拍 Show(0) ⇒ 槽里不再有可绘制的对象"
        );
        assert_eq!(layer.gc.len(), 1, "Show(0) 的场景进 gc 等 Renderer 释放");
        let gc = &layer.gc[0];
        assert_eq!(gc.effect_tick(), 28, "播放头确实走到 fade_out=28");
        assert!(gc.is_hidden(), "Show(0) 已发生");
        assert!(layer.sprites_by_tier().iter().all(|(_, v)| v.is_empty()));
    }

    /// 正常显示（`\RatShow` 后 `animate=1`）的槽**不**该在到点时被丢掉。
    ///
    /// `\RatShow(_,1,_)` 也设 `ceiling=1` + `anim_flag=1`，到点后场景必须**继续播**
    /// （`.rat` 自己的淡入还没走完），只清 ceiling/flag。
    #[test]
    fn rat_show_ceiling_reached_keeps_scene() {
        let Some(assets) = real_assets() else { return };
        let Some(scene) = scene_for_test(&assets, "pbs01_21.rat") else {
            return;
        };

        let mut layer = RatLayer::new();
        layer.slots[1].scene = Some(scene);
        layer.slots[1].rat_id = 73;
        // `\RatShow(1, 1, 73)` 的标志部分：ceiling=1、anim_flag=1、counter=0
        layer.anim_flag = 1;
        layer.slots[1].ceiling = 1;

        // ★ docs/157：到点消息 0x4845 只在淡入走到 fade_in（pbs01_21: rest=12）那一拍
        // 发出（`Iks2DGrp.c:19065`），不是第一帧。旧断言 `tick(16)` 立刻
        // 到点是「每帧 counter++」的近似（docs/125 时代），已按机器码更正。
        let mut released_on = None;
        for frame in 1..=200u32 {
            let got = layer.tick(16);
            if got {
                released_on = Some(frame);
                break;
            }
            assert_eq!(layer.counter(1), 0, "第 {frame} 帧：还没到 fade_in，counter 必须还是 0");
            assert!(layer.waiting(), "第 {frame} 帧：还没到 fade_in，anim_flag 必须还是 1");
        }
        let released_on = released_on.expect("淡入走到 fade_in 必须到点放行");
        assert_eq!(
            released_on, 13,
            "pbs01_21 rest=12：首帧被强制 1ms 不推进 + 12 帧 → 第 13 帧到 fade_in"
        );
        assert_eq!(layer.counter(1), 1, "fade_in 的 0x4845 → counter 0→1 ≥ ceiling 1");
        assert_eq!(layer.ceiling(1), 0);
        assert!(!layer.waiting(), "到点清 anim_flag（0xF264）");
        {
            let sc = layer.slots[1].scene.as_ref().expect("到点这一刻 scene 不能丢");
            assert_eq!(sc.effect_tick(), 12, "消息发出时播放头正好在 fade_in=12");
            assert!(sc.is_frozen(), "bit3 冻结置位");
            assert!(!sc.is_hidden(), "\\RatShow 到点只是「脚本可以继续」，对象继续挂屏");
        }
        // 到点之后（冻结在 fade_in）继续推 200 帧：场景必须留着、不再发消息。
        for _ in 0..200 {
            assert!(!layer.tick(16), "冻结之后不该再收到 0x4845 消息");
        }
        let sc = layer.slots[1].scene.as_ref().expect("淡入完成后必须留着");
        assert_eq!(sc.effect_tick(), 12, "冻结在 fade_in");
        assert!(sc.is_frozen());
    }

    /// ★ docs/140：按住 Ctrl 时 ADV 的 `.rat` 时间轴 ×10（玩家验收要求）。
    ///
    /// 用**真** `pvscr00.rat`（换屏条纹，`fade_in=25 / fade_out=50 / 60fps`，
    /// 内部就一张 `pveff00.t32` 960×128 从右滑到左）。测的是：
    ///
    /// 1. [`RatLayer::frame_ms`]：不按 Ctrl 原样，按住 → ×10；
    /// 2. 同样 17 ms/帧，正常约 25 帧才到 `fade_in`，按住 Ctrl **10 帧**到
    ///    （首帧 `bit0` 强制 1 ms 不推进 + 之后每帧 `MAX_TICKS_PER_UPDATE`(3)
    ///    tick：1 + ⌈25/3⌉ = 10）；播放头最终都冻结在 fade_in=25（不是被硬切成
    ///    跳到 fade_out）；
    /// 3. `\RatClear(_,1)` 的淡出段（`SetEffect(2)`：播放头设回 fade_in）同样
    ///    加速：正常约 25 帧才 `Show(0)`，按住 Ctrl 10 帧。
    ///
    /// 变异：把 `frame_ms` 的 `skip_held` 分支删掉（永远返回 `delta_ms`），
    /// 本测试的 `fast_rest == 10` / `fast_hidden == 10` 立刻变红。
    #[test]
    fn ctrl_skip_speeds_up_rat_timeline_x10() {
        let Some(assets) = real_assets() else { return };
        assert_eq!(RatLayer::frame_ms(17, false), 17);
        assert_eq!(RatLayer::frame_ms(17, true), 170, "按住 Ctrl → ×10");
        assert_eq!(RatLayer::frame_ms(u32::MAX, true), u32::MAX, "饱和乘不溢出");

        let Some(mut normal) = scene_for_test(&assets, "pvscr00.rat") else {
            return;
        };
        let Some(mut fast) = scene_for_test(&assets, "pvscr00.rat") else {
            return;
        };
        let (mut normal_rest, mut fast_rest) = (None, None);
        for frame in 1..=40u32 {
            normal.advance(RatLayer::frame_ms(17, false));
            fast.advance(RatLayer::frame_ms(17, true));
            if normal_rest.is_none() && normal.is_frozen() {
                normal_rest = Some(frame);
            }
            if fast_rest.is_none() && fast.is_frozen() {
                fast_rest = Some(frame);
            }
        }
        assert_eq!(normal_rest, Some(25), "正常速度：约 25 帧到 fade_in（余数累积偶尔 +2 tick）");
        assert_eq!(
            fast_rest,
            Some(10),
            "Ctrl：首帧 bit0(force 1ms) 不推进，之后每帧 3 tick，1 + ⌈25/3⌉ = 10 帧到 fade_in"
        );
        assert_eq!(normal.effect_tick(), 25);
        assert_eq!(fast.effect_tick(), 25, "加速不是跳过动画：仍走到 fade_in 的终点");

        // 淡出段（\RatClear(_,1) → SetEffect(2)）：播放头回 fade_in，再朝 fade_out 走。
        normal.start_fade_out();
        fast.start_fade_out();
        let (mut normal_hidden, mut fast_hidden) = (None, None);
        for frame in 1..=80u32 {
            normal.advance(RatLayer::frame_ms(17, false));
            fast.advance(RatLayer::frame_ms(17, true));
            if normal_hidden.is_none() && normal.is_hidden() {
                normal_hidden = Some(frame);
            }
            if fast_hidden.is_none() && fast.is_hidden() {
                fast_hidden = Some(frame);
            }
        }
        assert_eq!(normal_hidden, Some(25), "正常：约 25 帧走完淡出 25 tick 后 Show(0)");
        assert_eq!(
            fast_hidden,
            Some(10),
            "Ctrl：淡出 25 tick ÷ 3/帧 → 9 帧到 fade_out，第 10 帧 Show(0)"
        );
    }

    /// 造一个「状态机真实、几何真实、像素空壳」的 `RatScene`（测试专用）。
    ///
    /// * `.rat` 与贴图尺寸都来自**真容器**（`fmt_image::Header`），所以
    ///   `visible_quads` 的判定（`alpha != 0 && 面积 != 0`）与真机逐位一致；
    /// * GPU 句柄用假 id（`TextureId(n)`）——`sprites()` 只把它们搬进
    ///   `SpriteDraw`，不碰 GPU，所以不需要窗口；
    /// * `fps` / `fade_in` / `fade_out` / `frame` / `state` 全来自文件，
    ///   两根播放头的状态机与真机完全一致。
    fn scene_for_test(assets: &Assets, file: &str) -> Option<RatScene> {
        let raw = assets.read_path(file).ok()?;
        let rat = fmt_rat::Rat::parse(&raw).ok()?;
        let names = collect_textures(&rat);
        let mut table = TextureTable::with_capacity(names.len());
        let mut ids: Vec<Option<TextureId>> = Vec::with_capacity(names.len());
        let mut additive: Vec<bool> = Vec::with_capacity(names.len());
        for (i, n) in names.iter().enumerate() {
            let ext = n
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
                table.insert(n, 0, 0);
                ids.push(None);
                additive.push(false);
                continue;
            }
            let bytes = assets.read_path(n).ok()?;
            let header = fmt_image::Header::parse(&bytes).ok()?;
            // 与生产同形：登记贴图头 priority（`docs/152`）。本夹具没有 PrmTable，
            // 所以 `.prm` 对象只是不可见占位（priority 未登记→0，不影响可见对象）。
            table.insert_with_priority(n, header.width, header.height, header.priority);
            ids.push(Some(TextureId(1_000 + i as u32)));
            additive.push(header.is_additive());
        }
        let priority = rat.priority;
        Some(RatScene::new(
            rat,
            table,
            ids,
            additive,
            priority,
            file.to_owned(),
        ))
    }

    /// 把场景推进 `frames` 帧（每帧 16 ms ≈ 60fps 的正常节奏）。
    fn advance_frames(scene: &mut RatScene, frames: u32) {
        for _ in 0..frames {
            scene.advance(16);
        }
    }

    /// 一帧一帧推到「淡入完成（bit3 冻结）」那一刻并返回。
    fn advance_until_frozen(scene: &mut RatScene) -> u32 {
        for _ in 0..2_000 {
            if scene.is_frozen() {
                return scene.effect_tick();
            }
            scene.advance(16);
        }
        panic!("推了 2000 帧还没冻结 —— 淡入永远到不了 fade_in");
    }

    /// ★ **修复的核心断言**：effect 播放头**冻结在 `fade_in`**，不是 `end_tick()`。
    ///
    /// 变异测试：把 `RatScene::advance` 里的 `rest_tick()` 换回 `end_tick()`，
    /// 这条必须变红（`pbs01_21` 会停在 tick=28，黑板 `pbwin06.t32` 的 alpha
    /// 已经掉到 0，可见对象从 2 个涨到 10 个、面板消失）。
    ///
    /// 机器码：`loc_62094BA6` 段把播放头钳在 `+0x98`（`fade_in`），
    /// `loc_62094D00` 段置 bit3 后整段 effect 逻辑被跳过（`loc_62094A8B`）。
    #[test]
    fn effect_tick_freezes_at_rest_tick_for_pbs01_21() {
        let Some(assets) = real_assets() else { return };
        let Some(mut scene) = scene_for_test(&assets, "pbs01_21.rat") else {
            return;
        };
        assert_eq!(scene.rat.rest_tick(), 12, "实测 fade_in=12");
        assert_eq!(scene.rat.end_tick(), 28, "实测 fade_out=28");

        // 推 500 帧（远超 74 tick 的整段）：effect 播放头必须停在 12。
        advance_frames(&mut scene, 500);
        assert_eq!(
            scene.effect_tick(),
            12,
            "effect 播放头必须冻结在 fade_in=12（不是 fade_out=28）"
        );
        assert_ne!(
            scene.effect_tick(),
            scene.rat.end_tick(),
            "绝不允许走到 fade_out —— 那一帧黑板外框的 alpha 已经是 0"
        );
        assert!(scene.is_frozen(), "淡入完成必须置 bit3（冻结位）");
        assert!(!scene.is_hidden());
    }

    /// 循环对象（`state & 8 != 0`）的播放头**永远在动**，且 effect 冻结后仍在动。
    ///
    /// `pbs01_21.rat` 的 15 个对象里有 **14 个**是循环对象（`pbp400i.t32` 标记点），
    /// 只有外框 `pbwin06.t32` 是普通对象。旧实现让它们吃同一根被钳死的 tick，
    /// 所以「永远在动」的标记点也一起定格了（`plan_frame` 单时间轴）。
    #[test]
    fn loop_tick_keeps_moving_after_effect_freeze() {
        let Some(assets) = real_assets() else { return };
        let Some(mut scene) = scene_for_test(&assets, "pbs01_21.rat") else {
            return;
        };
        advance_frames(&mut scene, 500);
        assert!(scene.is_frozen());
        let frozen_at = scene.effect_tick();
        let loop_before = scene.loop_tick();
        let frame = scene.rat.frame;
        assert!(frame > 0);

        advance_frames(&mut scene, 5);
        assert_eq!(scene.effect_tick(), frozen_at, "冻结后 effect 播放头不许动");
        assert_eq!(
            scene.loop_tick(),
            (loop_before + 5) % frame,
            "循环播放头必须继续推进并按 frame 取模"
        );

        // 循环对象真的在画面上动：扫一整圈，至少出现两种不同的精灵布局
        let mut shapes = std::collections::BTreeSet::new();
        for _ in 0..frame {
            let s = scene.sprites();
            shapes.insert(
                s.iter()
                    .map(|d| ((d.x as i32), (d.y as i32), (d.size.unwrap().0 as i32)))
                    .collect::<Vec<_>>(),
            );
            advance_frames(&mut scene, 1);
        }
        assert!(
            shapes.len() > 1,
            "循环对象整整一圈都没换过位置 —— 它们吃的是被冻结的 tick（旧 bug）"
        );
    }

    /// ★ 验收 1/2：静止帧上，各 `pbs01_*` 叠加层必须**看得见**。
    ///
    /// 期望的可见对象数来自诊断代理的数据级合成（`_tmp/diag-rat/REPORT.md` §1.1，
    /// 采样规则与本 crate 的 `plan_frame` 一致），并在修好后由真容器复核：
    ///
    /// | 文件 | fade_in | 可见对象（原版静止帧） | 旧实现终态 |
    /// |---|---:|---:|---:|
    /// | `pbs01_21.rat` | 12 | **2**（含黑板外框 `pbwin06.t32`） | 10（面板没了） |
    /// | `pbs01_22.rat` | 19 | **3** | 0（全空） |
    /// | `pbs01_32.rat` | 61 | **6** | 0（全空） |
    /// | `pbs01_31.rat` | 35 | **1** | 0（全空） |
    #[test]
    fn rest_frame_keeps_pbs01_overlays_visible() {
        let Some(assets) = real_assets() else { return };
        let cases = [
            ("pbs01_21.rat", 12u32, 2usize),
            ("pbs01_22.rat", 19, 3),
            ("pbs01_32.rat", 61, 6),
            ("pbs01_31.rat", 35, 1),
        ];
        for (file, rest, want_visible) in cases {
            let Some(mut scene) = scene_for_test(&assets, file) else {
                continue;
            };
            assert_eq!(scene.rat.rest_tick(), rest, "{file} 的 fade_in（实测）");
            // 推到「刚冻结」那一刻：两根播放头在此之前是同步推进的，
            // 所以此刻 loop_tick 也恰好等于 fade_in（= 诊断报告的采样条件）。
            advance_until_frozen(&mut scene);
            assert_eq!(scene.effect_tick(), rest, "{file} 必须冻结在 fade_in");
            assert_eq!(
                scene.loop_tick(),
                rest,
                "{file} 冻结那一刻 loop_tick 也应在同一 tick（两轴同步起步）"
            );
            let sprites = scene.sprites();
            println!("  {file} @ effect={} loop={} → {} 个可见对象", scene.effect_tick(), scene.loop_tick(), sprites.len());
            assert_eq!(
                sprites.len(),
                want_visible,
                "{file} 在静止帧 tick={rest} 应当有 {want_visible} 个可见对象，\
                 实际 {} 个（旧实现会停在 fade_out，得到 0 个或另一组对象）",
                sprites.len()
            );
            assert!(
                sprites.iter().any(|s| s.alpha > 0),
                "{file} 静止帧的可见对象 alpha 全是 0 —— 等于没画"
            );
        }
    }

    /// `pbs01_21.rat` 的黑板外框 `pbwin06.t32` 在静止帧必须 alpha=255。
    ///
    /// 这是玩家可感知的那一条：`\RatShow` 之后约 0.47 秒黑板永久消失。
    /// 关键帧实测（`_tmp/diag-rat/REPORT.md` §1.1）：
    /// `t0 a=0 / t6 a=255 / t12 a=255 / t19 a=138 / t24 a=40 / t27 起 a=0`。
    #[test]
    fn backpanel_frame_is_fully_opaque_at_rest_tick() {
        let Some(assets) = real_assets() else { return };
        let Some(mut scene) = scene_for_test(&assets, "pbs01_21.rat") else {
            return;
        };
        advance_frames(&mut scene, 500);
        // 直接对「外框」这一个对象采样，避免被其它对象的 alpha 蒙混过去
        let obj = scene
            .rat
            .object_index("pbwin06.t32")
            .expect("pbs01_21.rat 里应有外框 pbwin06.t32");
        let key = scene
            .rat
            .sample(obj, scene.effect_tick())
            .expect("外框应有至少一个关键帧");
        assert_eq!(
            key.alpha(),
            255,
            "静止帧上黑板外框的 alpha 必须是 255（tick=12）；\
             停在 fade_out=28 时它是 0（旧 bug）"
        );
    }

    /// `counter++` 在每条 `0x4845` 消息里都**无条件**执行（2026-12-10 修掉、docs/157 保留）。
    ///
    /// 旧实现（2026-12-10 前）把它藏在 `if anim_flag != 0` 里：`anim_flag` 是**全局一个**、
    /// counter 是**每槽一个**，槽 0 到点后把全局标志清 0，同一帧后面槽的 counter
    /// 就不动了 —— `\RatClear(槽,1)`（`ceiling=3, counter=2`）永远到不了 3。
    ///
    /// 机器码 `0x42A27F..0x42A287`：`mov dl,[eax+esi] / inc dl / mov [ebp],dl`
    /// 是**无条件**的；`test cl,cl / je` 只门控「到点放行」那一段。
    ///
    /// ★ docs/157：counter 的推进源是 `.rat` 的 `fade_in`/`fade_out` 消息（不是每帧）。
    /// 这里用真 `phscr12.rat`（fade_in=9 / fade_out=23）：两条 scene 同一帧到 fade_in
    /// ⇒ 两条消息按原版队列序处理（docs/161：priority 升序；两者同 priority 6161，
    /// 退到槽号 tie-break）：槽 0 吃掉全局标志，槽 1 的 counter 照样 2→3。
    #[test]
    fn counter_advances_unconditionally_even_when_global_flag_is_eaten() {
        let Some(assets) = real_assets() else { return };
        let mut layer = RatLayer::new();
        // 槽 0：`ceiling` 已被清 0（到过点），但对象还在 ⇒ 它会吃掉全局标志
        // （`0 <= counter` 恒真，这正是诊断报告里那个「第一槽吃掉全局标志」）。
        layer.slots[0].scene = scene_for_test(&assets, "phscr12.rat");
        layer.slots[0].rat_id = 73;
        layer.slots[0].counter = 1;
        layer.slots[0].ceiling = 0;
        // 槽 1：`\RatShow(1,1,_)` 之后再 `\RatClear(1,1)` 的形态 —— counter=2、ceiling=3
        layer.slots[1].scene = scene_for_test(&assets, "phscr12.rat");
        layer.slots[1].rat_id = 73;
        layer.slots[1].counter = 2;
        layer.slots[1].ceiling = 3;
        layer.anim_flag = 1;

        let mut released_on = None;
        for frame in 1..=64u32 {
            // 到 fade_in 之前不计消息：counter 保持原值、anim_flag 保持 1。
            let got = layer.tick(16);
            if got {
                released_on = Some(frame);
                break;
            }
            assert_eq!(layer.counter(0), 1, "第 {frame} 帧：还没到 fade_in，槽 0 counter 不动");
            assert_eq!(layer.counter(1), 2, "第 {frame} 帧：还没到 fade_in，槽 1 counter 不动");
        }
        assert_eq!(
            released_on,
            Some(10),
            "phscr12 rest=9：首帧强制 1ms 不推进 + 9 帧 → 第 10 帧到 fade_in"
        );
        assert_eq!(layer.counter(0), 2, "槽 0：counter 1→2（ceiling=0 ⇒ 到点）");
        assert_eq!(layer.anim_flag(), 0, "全局标志被槽 0 清掉（原版行为）");
        assert_eq!(
            layer.counter(1),
            3,
            "槽 1 的 counter 也必须 +1（同一帧的第二条 0x4845，不受 anim_flag=0 影响）"
        );
        assert_eq!(layer.slots[1].rat_id, 0, "counter==3 清 RAT 号（0x42A2D7）");
        assert!(
            layer.slots[1].scene.is_some(),
            "清 RAT 号不等于收对象：才到 fade_in，对象仍挂屏（等 \\RatClear 的 fade_out）"
        );
        assert!(layer.slots[0].scene.is_some());
    }

    /// ★ docs/161：多槽同帧的 `0x4845` 消费次序 = 原版 CGMan 红黑树中序（priority
    /// 升序），**不是槽号**。这里故意把**低 priority** 的 rat 放在**高槽号**：
    ///
    /// * 槽 0：`phscr12.rat`（priority 6161，fade_in=9）—— 高 priority、低槽号；
    /// * 槽 1：`pvscr00.rat`（priority 4352，fade_in=25）—— 低 priority、高槽号；
    ///   预推 16 帧把播放头对齐，使它和槽 0 在同一 tick 到 `fade_in`（第 10 帧）。
    ///
    /// `anim_flag=1` 且槽 1 的 ceiling=0（非阻塞 Show 留下的形态：`0 <= counter` 恒真）
    /// ⇒ **槽 1 的消息先被消费**、吃掉全局标志；槽 0 的 ceiling=1 后到、已无标志可清，
    /// 必须残留为 1。旧实现按槽号 0→1 消费会得到相反结果（槽 0 先清 anim_flag / ceiling）。
    #[test]
    fn same_tick_messages_follow_cgman_tree_priority_not_slot_number() {
        let Some(assets) = real_assets() else { return };
        let mut layer = RatLayer::new();

        // 槽 0：高 priority（6161）、低槽号，`\RatShow(0,1,_)` 的形态。
        let high = scene_for_test(&assets, "phscr12.rat");
        let Some(high) = high else { return };
        assert_eq!(high.priority(), 6161, "前提：phscr12.rat priority=6161");
        assert_eq!(high.rat.rest_tick(), 9, "前提：phscr12 fade_in=9");
        layer.slots[0].scene = Some(high);
        layer.slots[0].rat_id = 73;
        layer.slots[0].ceiling = 1;
        layer.slots[0].counter = 0;

        // 槽 1：低 priority（4352）、高槽号；预推 16 帧对齐到同一 tick 到 fade_in。
        let mut low = scene_for_test(&assets, "pvscr00.rat").expect("pvscr00 场景");
        assert_eq!(low.priority(), 4352, "前提：pvscr00.rat priority=4352");
        assert_eq!(low.rat.rest_tick(), 25, "前提：pvscr00 fade_in=25");
        for _ in 0..16 {
            low.advance(16);
        }
        layer.slots[1].scene = Some(low);
        layer.slots[1].rat_id = 80;
        layer.slots[1].ceiling = 0;
        layer.slots[1].counter = 0;

        layer.anim_flag = 1;

        let mut released_on = None;
        for frame in 1..=40u32 {
            if layer.tick(16) {
                released_on = Some(frame);
                break;
            }
            assert_eq!(layer.counter(0), 0, "第 {frame} 帧：槽 0 的 0x4845 还没发");
            assert_eq!(layer.counter(1), 0, "第 {frame} 帧：槽 1 的 0x4845 还没发");
        }
        assert_eq!(
            released_on,
            Some(10),
            "phscr12 第 10 帧到 fade_in；预推 16 帧的 pvscr00 也在第 10 帧到 fade_in"
        );
        assert_eq!(layer.counter(0), 1, "槽 0：fade_in 的 0x4845 → counter 0→1");
        assert_eq!(layer.counter(1), 1, "槽 1：同一 tick 的 0x4845 → counter 0→1（无条件）");
        assert_eq!(layer.anim_flag(), 0, "全局 anim_flag 被先到的槽 1 吃掉");
        assert_eq!(
            layer.ceiling(1),
            0,
            "槽 1（priority 4352 先到）：ceiling=0 ≤ counter ⇒ 到点、清 ceiling"
        );
        assert_eq!(
            layer.ceiling(0),
            1,
            "槽 0（priority 6161 后到）：anim_flag 已被槽 1 清掉 ⇒ 它的 ceiling=1 必须残留"
        );
        assert!(layer.slots[0].scene.is_some() && layer.slots[1].scene.is_some());
    }

    /// 非淡出的 `\RatClear(槽,0)`：`ceiling=0`、**不动**全局标志 —— 但两条分支
    /// 汇合后都调 `SetEffect(cm, gobj, 2, 0, 0, 0)`，所以一样会淡出。
    #[test]
    fn clear_without_fade_still_starts_fade_out() {
        let Some(assets) = real_assets() else { return };
        let Some(scene) = scene_for_test(&assets, "pbs01_21.rat") else {
            return;
        };
        let mut layer = RatLayer::new();
        layer.slots[5].scene = Some(scene);
        layer.slots[5].rat_id = 9;
        advance_frames(layer.slots[5].scene.as_mut().expect("刚放进去"), 200);

        layer.clear(5, false);
        assert_eq!(layer.counter(5), 2);
        assert_eq!(layer.ceiling(5), 0);
        assert!(!layer.waiting(), "fade=false 不动全局标志");
        {
            let sc = layer.slots[5].scene.as_ref().expect("还不该丢");
            assert!(!sc.is_frozen(), "SetEffect(2) 清冻结位");
            assert_eq!(sc.effect_tick(), 12, "播放头设回 fade_in");
        }

        // ★ docs/157：counter 只在 fade_out 的 0x4845 时 +1（不是每帧 +1）。
        // fade=false 不动 anim_flag ⇒ 到点也不触发「脚本放行」（tick 返回 false）。
        let mut ticks = 0u32;
        for _ in 0..64 {
            assert!(!layer.tick(16), "fade=false 不触发脚本放行");
            ticks += 1;
            if layer.counter(5) == 3 {
                break;
            }
            assert_eq!(layer.counter(5), 2, "淡出途中 counter 必须停在 2（等 fade_out 消息）");
            let sc = layer.slots[5].scene.as_ref().expect("淡出途中 scene 还在");
            assert!(!sc.is_hidden());
        }
        assert_eq!(ticks, 17, "clear 后 effect_tick 12→28 需要 16 帧，第 17 帧 Show(0)+0x4845");
        assert_eq!(layer.counter(5), 3);
        assert_eq!(layer.slots[5].rat_id, 0, "counter==3 时 rat_id 要清");
        assert!(
            layer.slots[5].scene.is_none(),
            "Show(0) 与 0x4845 同一拍：对象已收进 gc（原版 Show(0) 不再入渲染树）"
        );
        assert_eq!(layer.gc.len(), 1);
        assert!(layer.gc[0].is_hidden());
    }

    /// R1：`clear(s, true)` 后再 `begin_show(s, true, id)` 必须把 `counter` 重置为 0。
    #[test]
    fn rat_show_resets_counter_after_fade_clear() {
        let mut layer = RatLayer::new();
        layer.clear(1, true);
        assert_eq!(layer.counter(1), 2);
        assert!(layer.waiting());

        layer.begin_show(1, true);
        assert_eq!(layer.counter(1), 0, "show() 必须将 counter 清零");
        assert_eq!(layer.ceiling(1), 1);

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
    /// ★ 章节标题卡的 `.prm` 黑场必须产出**实色四边形**，别被当贴图丢掉。
    ///
    /// `pkscr03.rat` 实测（`tools/probe_rat.py`）：obj1 = `pkeff00.prm`，
    /// 全屏 640×480，关键帧 `t=0 a=0xFF → t=35 0x00 → t=146 0x00 →
    /// t=157 0xB2 → t=170 0xFF` —— 那就是卡片的**入场/退场黑场**。
    ///
    /// ⚠ 采样点必须在**入场第一帧**（`effect_tick = 0`），不能在静止帧：
    /// 静止段（`fade_in = 145`）它本来是全透明的（本测试第一版在静止帧断言，
    /// 实测抓到 alpha=0 被 `visible_quads` 滤掉）。
    ///
    /// 条目名走路由，**不写死**（`no_unapproved_resource_literals` 的约束）。
    #[test]
    fn chapter_card_prm_becomes_a_solid_quad() {
        let Some(assets) = real_assets() else {
            return;
        };
        let entry = crate::modes::minimal::resolve_entry(
            crate::modes::router::SceneRequest::plain(
                crate::modes::router::SceneKind::ChapterTitle,
            ),
            Some(3),
        )
        .expect("`[TEX32] CHAPTER` 必须能填出第 3 章");
        let raw = assets.read_path(&entry).expect("章节卡的 .rat 必须能读出来");
        let rat = fmt_rat::Rat::parse(&raw).expect("章节卡的 .rat 必须能解析");
        let names = collect_textures(&rat);
        assert!(
            names.iter().any(|n| n.ends_with(".prm")),
            "前提：{entry} 里有 `.prm` 对象（实测 pkeff00.prm）"
        );
        let (prm, _priorities) = crate::modes::collect_prms(&assets, &names);
        let mut scene = scene_without_gpu(rat, &entry);
        scene.set_prm(prm);
        let sprites = scene.sprites();
        assert!(
            sprites.iter().any(|s| s.solid.is_some()),
            "入场第一帧必须有实色四边形（.prm 黑场）；实际 {} 个精灵里 0 个 solid",
            sprites.len()
        );
        advance_until_frozen(&mut scene);
        assert!(
            !scene.sprites().iter().any(|s| s.solid.is_some()),
            "静止帧的黑场关键帧 alpha 是 0，不许画出一个全屏黑块"
        );
    }

    /// 测试用：带一张假贴图句柄、指定 priority 的 `.rat` 场景（不碰 GPU）。
    fn fake_scene_at(priority: u32, texture_id: u32) -> RatScene {
        let rat = crate::modes::minimal::synthetic_rat(&["pkbase00.tbm"], 600, 20, 40);
        let mut table = TextureTable::new();
        table.insert("pkbase00.tbm", 32, 32);
        let mut scene = RatScene::new(
            rat,
            table,
            vec![Some(TextureId(texture_id))],
            vec![false],
            priority,
            format!("p{priority}.rat"),
        );
        // 推到淡入静止帧，确保 sprites() 有可见四边形。
        advance_until_frozen(&mut scene);
        scene
    }

    /// ★ 按**真实 priority 区间**取精灵：每个场景只落在它自己 priority 所属的
    /// 那一个区间里，各区间之并恰好覆盖全部场景（不重不漏）。
    ///
    /// 这条钉住 `build_sprites` 的分段依据：原版 `.rat` 的 priority 与 UI 在
    /// 同一棵红黑树里全局排序（`docs/37` §4.4），所以 5201 的 `.rat` 必须在
    /// `BS_WIN`(6400) 之下、A 组按钮(4384..4386) 之上，而不能被归成一个
    /// 「UI 之后」的粗档。
    #[test]
    fn priority_range_selects_exactly_the_scenes_in_that_range() {
        let mut layer = RatLayer::new();
        // 实测的 5 个代表档：立绘之下 1046 / 立绘之上 4352 / 最常见 5201 /
        // BS_WIN 同档 6400 / 文字同档 61440。
        let cases = [(1046u32, 110u32), (4352, 111), (5201, 112), (6400, 113), (61440, 114)];
        for (slot, (prio, tex)) in cases.iter().enumerate() {
            layer.slots[slot].scene = Some(fake_scene_at(*prio, *tex));
            layer.slots[slot].rat_id = 1;
        }
        let total: usize = layer.slots.iter().filter_map(|s| s.scene.as_ref()).map(|s| s.sprites().len()).sum();
        assert!(total >= cases.len(), "前提：每个合成场景在静止帧至少 1 个四边形（实际 {total}）");

        // build_sprites 使用的 7 段（见 mod.rs 的 push_rat_priority_range 调用点）。
        let bands = [
            (0u32, 1279u32, 110u32),
            (1280, 4352, 111),
            (4353, 4368, u32::MAX), // AboveUi 档：合成数据里没有
            (4369, 4383, u32::MAX),
            (4384, 6399, 112),
            (6400, 61439, 113),
            (61440, u32::MAX, 114),
        ];
        let mut seen_total = 0usize;
        for (lo, hi, want_tex) in bands {
            let got = layer.sprites_in_priority_range(lo, hi);
            seen_total += got.len();
            if want_tex == u32::MAX {
                assert!(got.is_empty(), "区间 [{lo},{hi}] 里不该有场景");
            } else {
                assert!(!got.is_empty(), "区间 [{lo},{hi}] 必须取到 priority 对应的场景");
                assert!(
                    got.iter().all(|s| s.texture == TextureId(want_tex)),
                    "区间 [{lo},{hi}] 只能取到 priority 落在该段的场景（期望贴图 {want_tex}）"
                );
            }
        }
        assert_eq!(seen_total, total, "7 段合起来必须恰好覆盖全部场景，不重不漏");

        // 关键相对关系（用真实 priority）：5201 的 rat 在 BS_WIN(6400) 之前，
        // 在 61440 的文字之前；6400 的 rat 在文字(61440)之前。
        assert!(layer.sprites_in_priority_range(5201, 5201).iter().all(|s| s.texture == TextureId(112)));
        assert!(layer.sprites_in_priority_range(0, 6399).iter().all(|s| s.texture != TextureId(113)));
        assert!(layer.sprites_in_priority_range(0, 61439).iter().all(|s| s.texture != TextureId(114)));
    }

    /// ★ 退场 / 被替换的场景不能直接丢掉句柄：先进 gc，再由 `drain_textures`
    /// 交出全部 `TextureId`（每张一次）。
    ///
    /// 旧实现在 `tick()` 里 `slot.scene = None` / `load_into` 里直接覆盖 —— 句柄
    /// 随 `RatScene` 一起消失，`Renderer` 里的贴图永不回收。按住 Ctrl 快进
    /// 快速滚过大量 `\RatShow` / `\RatClear` 时泄漏最明显。
    #[test]
    fn retired_or_replaced_scenes_hand_their_texture_ids_to_gc() {
        let mut layer = RatLayer::new();
        // 槽 0：正常淡出到 Show(0) 的路径（tick 无 Renderer ⇒ 进 gc）。
        layer.slots[0].scene = Some(fake_scene_at(5201, 201));
        layer.slots[0].rat_id = 1;
        // 速度：fade 结束后推进到 hidden。合成 rat fade_in=20/fade_out=40（测试里按 16ms/帧）。
        layer.clear(0, false);
        for _ in 0..2_000 {
            layer.tick(16);
            if layer.slots[0].scene.is_none() {
                break;
            }
        }
        assert!(layer.slots[0].scene.is_none(), "淡出终点必须 Show(0) 并离开槽");
        // 槽 1：仍在屏上的场景（release_gpu 路径按 ids 释放）。
        layer.slots[1].scene = Some(fake_scene_at(4352, 202));
        layer.slots[1].rat_id = 2;

        let ids: Vec<u32> = layer.drain_textures().into_iter().map(|id| id.0).collect();
        assert!(ids.contains(&201), "已退场的场景贴图必须交出：{ids:?}");
        assert!(ids.contains(&202), "仍在屏上的场景贴图也必须交出：{ids:?}");
        assert_eq!(ids.iter().filter(|id| **id == 201).count(), 1, "同一句柄只能交一次：{ids:?}");
        assert_eq!(ids.iter().filter(|id| **id == 202).count(), 1, "同一句柄只能交一次：{ids:?}");
        assert_eq!(ids.len(), 2, "两个场景各 1 张贴图：{ids:?}");
        assert!(layer.gc.is_empty(), "gc 必须被清空");
        assert!(layer.slots.iter().all(|s| s.scene.as_ref().is_none_or(|sc| sc.ids.is_empty())),
            "drain 之后槽里的场景不能再持有句柄");
    }

    // ---- docs/146：已解码贴图缓存（无 GPU，真资产）----

    /// ★ `pvscr00..03.rat` 共用同一张 `pveff00.t32`（960×128）：四张 `.rat`
    /// 各取一次，只允许真解码 1 次，其余 3 次命中同一 `Arc`。
    ///
    /// 变异：把 `tex_cache::decode_image` 的命中分支关掉（每次重新 decode）⇒
    /// 后面的 `Arc::ptr_eq` 与 `misses == 1` 立刻变红。
    #[test]
    fn real_pvscr_shared_texture_decodes_once_across_four_rat_ids() {
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let mut first: Option<std::sync::Arc<crate::tex_cache::CachedImage>> = None;
        let mut total = 0usize;
        for file in ["pvscr00.rat", "pvscr01.rat", "pvscr02.rat", "pvscr03.rat"] {
            let raw = assets.read_path(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            let rat = fmt_rat::Rat::parse(&raw).unwrap_or_else(|e| panic!("{file}: {e}"));
            let names = collect_textures(&rat);
            for name in names {
                let Some(img) = resolve_texture_in(&assets, &name, &mut cache).expect("解码")
                else {
                    continue;
                };
                total += 1;
                assert_eq!((img.width, img.height), (960, 128), "{file}:{name}");
                match &first {
                    Some(f) => assert!(
                        std::sync::Arc::ptr_eq(f, &img),
                        "{file}:{name} 必须命中同一个缓存项（同一 Arc）"
                    ),
                    None => first = Some(img),
                }
            }
        }
        assert_eq!(total, 4, "pvscr00..03 每张 .rat 各 1 张贴图");
        let s = cache.stats();
        assert_eq!((s.misses, s.hits, s.entries), (1, 3, 1), "4 次取图只真解码 1 次");
    }

    /// `paiscrNN.rat` = `paiwin.t32`（1–15 共用）+ `paitmNN.t32`（各自不同）：
    /// 窗口贴图跨 rat 命中同一 `Arc`，道具贴图必须各解各的、不串。
    #[test]
    fn real_paicr_shared_window_hits_but_item_textures_stay_distinct() {
        let Some(assets) = real_assets() else { return };
        let layer = RatLayer::with_assets(&assets);
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let p1 = layer.prepare(1, Some(&assets)).expect("paiscr01 可解析");
        let p2 = layer.prepare(2, Some(&assets)).expect("paiscr02 可解析");
        assert_eq!(p1.names.len(), 2, "paiscr01 = 窗口 + 道具 2 张贴图");
        assert_eq!(p2.names.len(), 2, "paiscr02 = 窗口 + 道具 2 张贴图");
        let mut got = std::collections::BTreeMap::new();
        for name in p1.names.iter().chain(p2.names.iter()) {
            let img = resolve_texture_in(&assets, name, &mut cache)
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .unwrap_or_else(|| panic!("{name} 应是静态贴图"));
            got.entry(name.clone())
                .or_insert_with(|| img);
        }
        let key = |needle: &str| -> String {
            got.keys()
                .find(|k| k.to_ascii_lowercase().starts_with(needle))
                .unwrap_or_else(|| panic!("应含 {needle}，实际 {:?}", got.keys().collect::<Vec<_>>()))
                .clone()
        };
        let win = key("paiwin");
        let itm1 = key("paitm01");
        let itm2 = key("paitm02");
        assert_ne!(itm1, itm2, "两个 rat 的道具贴图必须不是同一张");
        assert!(!std::sync::Arc::ptr_eq(&got[&itm1], &got[&itm2]));
        assert!(!std::sync::Arc::ptr_eq(&got[&win], &got[&itm1]));
        // 上面 `got` 以名字为键去重：第二次遇到 paiwin 时已经命中缓存（hits 计数见下）。
        let again = resolve_texture_in(&assets, &win, &mut cache).expect("decode").unwrap();
        assert!(std::sync::Arc::ptr_eq(&got[&win], &again), "paiwin 第二次取必须命中缓存");
        let s = cache.stats();
        assert_eq!(s.misses, 3, "paiwin + paitm01 + paitm02 共 3 张不同贴图");
        // 命中 2 次：paiscr02 的 paiwin（1 次）+ 上面显式 again（1 次）。
        assert_eq!(s.hits, 2, "两次重复取 paiwin 都命中缓存");
    }

    /// 缓存按条数淘汰时不会破坏仍被调用方持有的 `Arc`（上传前被淘汰也安全）；
    /// 被淘汰的贴图下次重新解码，内容仍正确。
    #[test]
    fn real_cache_eviction_does_not_break_in_use_surface() {
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::new(1, usize::MAX);
        let held = resolve_texture_in(&assets, "pveff00.t32", &mut cache)
            .expect("decode")
            .expect("texture");
        assert_eq!((held.width, held.height), (960, 128));
        // 再解另一张 ⇒ 条数上限 1 把 pveff00 从缓存淘汰。
        let other = resolve_texture_in(&assets, "paiwin.t32", &mut cache)
            .expect("decode")
            .expect("texture");
        assert!(!std::sync::Arc::ptr_eq(&held, &other));
        assert!(cache.peek("pveff00.t32").is_none(), "pveff00 应已被淘汰");
        // 被淘汰只丢缓存那份引用：调用方手里的 held 仍完整可用。
        assert_eq!((held.width, held.height), (960, 128));
        assert_eq!(held.surface.pixels.len(), 960 * 128 * 4);
        assert_eq!(cache.stats().evictions, 1);
        // 下次再取 pveff00 重新解码（新 Arc），内容尺寸不变。
        let again = resolve_texture_in(&assets, "pveff00.t32", &mut cache)
            .expect("decode")
            .expect("texture");
        assert!(!std::sync::Arc::ptr_eq(&held, &again));
        assert_eq!((again.width, again.height), (960, 128));
        assert_eq!(cache.stats().misses, 3);
    }

    /// `drain_textures()` 交出 `RatScene` 自己的 GPU 句柄（每张恰好一次），
    /// 但**不碰**CPU 解码缓存：缓存里没有 `TextureId`，重复取仍命中同一个 `Arc`。
    #[test]
    fn real_drain_textures_hands_out_scene_ids_without_touching_decode_cache() {
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let mut scene = scene_for_test(&assets, "pvscr00.rat").expect("pvscr00 场景");
        let before = resolve_texture_in(&assets, "pveff00.t32", &mut cache)
            .expect("decode")
            .expect("texture");
        let ids = scene.drain_textures();
        assert_eq!(ids, vec![TextureId(1_000)], "场景自己的 1 个句柄必须原样交出");
        assert!(scene.drain_textures().is_empty(), "交出后不得重复给");
        assert!(scene.is_hidden(), "drain 后场景标记为隐藏");
        let after = resolve_texture_in(&assets, "pveff00.t32", &mut cache)
            .expect("decode")
            .expect("texture");
        assert!(
            std::sync::Arc::ptr_eq(&before, &after),
            "drain/free_texture 只回收场景句柄，缓存里的解码结果必须还在"
        );
        assert_eq!(after.surface.pixels.len(), 960 * 128 * 4);
    }

    /// docs/146 基准（`#[ignore]`，真资产，无 GPU）：按 `ADV_RAT` 表逐 rat 号
    /// 做两次「`prepare` + 取全部贴图」—— 第 1 次 miss（read_path+parse+decode），
    /// 第 2 次 hit（零 IO，只剩查表）。共用同一张缓存的 4 个 pvscr / 13 个 paiscr
    /// 能直接看出：解码只发生在每个贴图名第一次出现时。
    #[test]
    #[ignore = "基准（真资产、无 GPU）：cargo test -p desktop --bin desktop rat_decode_cache_bench -- --ignored --nocapture --test-threads=1"]
    fn rat_decode_cache_bench() {
        let Some(assets) = real_assets() else {
            println!("skip: 没有真资产");
            return;
        };
        let layer = RatLayer::with_assets(&assets);
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let ids: Vec<u16> = [80u16, 81, 82, 83]
            .into_iter()
            .chain(1..=5)
            .chain(8..=15)
            .collect();
        println!("rat_id file         load1(ms) load2(ms) textures");
        for id in ids {
            let mut per_load = [0.0f64; 2];
            let mut names_out = Vec::new();
            let mut arcs = Vec::new();
            for (round, slot) in per_load.iter_mut().enumerate() {
                let t0 = std::time::Instant::now();
                let p = layer.prepare(id, Some(&assets)).expect("ADV_RAT 表里的 rat 应可解析");
                let mut this = Vec::new();
                for name in &p.names {
                    if let Some(img) = resolve_texture_in(&assets, name, &mut cache).expect("取贴图") {
                        this.push(img);
                    }
                }
                *slot = t0.elapsed().as_secs_f64() * 1e3;
                if round == 0 {
                    names_out = p.names.clone();
                    arcs = this;
                } else {
                    assert_eq!(arcs.len(), this.len());
                    for (a, b) in arcs.iter().zip(this.iter()) {
                        assert!(
                            std::sync::Arc::ptr_eq(a, b),
                            "rat {id} 第二次 load 必须命中缓存"
                        );
                    }
                }
            }
            println!(
                "{id:>6} {:<12} {:>10.3} {:>10.3} {}",
                layer.prepare(id, Some(&assets)).map(|p| p.file).unwrap_or_default(),
                per_load[0],
                per_load[1],
                names_out.join(", ")
            );
        }
        let s = cache.stats();
        println!(
            "cache: entries={} bytes={} hits={} misses={} evictions={}",
            s.entries, s.bytes, s.hits, s.misses, s.evictions
        );
    }

    // ---- docs/152：真 .rat 子对象按资源头 priority 排序（无 GPU，共享 RatScene 路径） ----

    /// 直接读原始资源头取一个 `.prm`/`.t32`/`.tbm`/`.tan` 的 priority —— **独立于**
    /// `TextureTable` / `PrmTable` 的第二份判据（不经过本移植的任何登记函数）。
    ///
    /// * `.t32` / `.tbm` → 贴图头 `+0x08`（`Header::priority`；原版 `CGTexObj::Load` → `CGObj+0x0C`）；
    /// * `.prm` → 文件头 `+0x08`（`PrmFile::aux`；原版 `CPRMObj::Open` → `CGObj+0x0C`）；
    /// * `.tan` → TAN 头 `+0x14`（原版 `CGTanObj::Load` 写 `CGObj+0x0C`，docs/165）。
    fn raw_header_priority(assets: &Assets, name: &str) -> Option<u32> {
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        let bytes = assets.read_path(name).ok()?;
        match ext.as_str() {
            "prm" => fmt_prm::parse(&bytes).ok().map(|p| p.aux),
            "tan" => tan_header_priority(assets, name),
            _ => fmt_image::Header::parse(&bytes).ok().map(|h| h.priority),
        }
    }

    /// **真数据回归（docs/152）**：`pescr01`/`cescr01`（eyecatch，数组序把按钮排在全屏插画
    /// 之前）与 `poscr04`（CONFIG 族，数组序把 `.prm` 排在 0xA120 光效之前）——
    /// 共享 `RatScene::sprites()` 的次序必须 = 按每个对象自己的**资源头 priority** 稳定升序
    /// （同值保持 `.rat` 对象数组序，代替原版不可复现的 `(+0x2C=0, 指针)` tie）。
    ///
    /// 期望值不经过 `TextureTable`/`PrmTable::priority_of`：直接从原始字节读头 +
    /// 闭包形态 `plan_quads_dual_with_prm`（仍是数组序）的可见集合，再独立排序。
    #[test]
    fn real_rats_follow_resource_header_priority_and_ties_keep_array_order() {
        let Some(assets) = real_assets() else { return };
        for (entry, must_differ_from_array_order) in [
            ("pescr01.rat", true),
            ("cescr01.rat", true),
            ("poscr04.rat", true),
        ] {
            let raw = assets
                .read_path(entry)
                .unwrap_or_else(|e| panic!("{entry} 必须可读：{e}"));
            let rat = fmt_rat::Rat::parse(&raw).expect(".rat 可解析");
            let names = collect_textures(&rat);
            // 与生产 `scene_from_rat` 同形：贴图头 priority / .prm 头 aux 都进 TextureTable；
            // `PrmTable::insert` 自动登记 aux（同一个 +0x08）。
            let mut table = TextureTable::with_capacity(names.len());
            let mut prm = PrmTable::new();
            for name in &names {
                let ext = name
                    .rsplit_once('.')
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .unwrap_or_default();
                let bytes = assets
                    .read_path(name)
                    .unwrap_or_else(|e| panic!("{entry}/{name} 必须可读：{e}"));
                if ext == "prm" {
                    let p = fmt_prm::parse(&bytes).expect(".prm 可解析");
                    table.insert_with_priority(name, 0, 0, p.aux);
                    assert!(prm.insert(name, &p), "{name} 应能进 PrmTable");
                } else if ext == "tan" {
                    table.insert(name, 0, 0);
                } else {
                    let h = fmt_image::Header::parse(&bytes).expect("贴图头可解析");
                    table.insert_with_priority(name, h.width, h.height, h.priority);
                }
            }
            assert_eq!(table.len(), names.len(), "{entry}: 表与 collect_textures 同下标");
            let mut scene =
                scene_like_gpu_without_upload(rat.clone(), table.clone(), prm.clone(), entry);
            advance_until_frozen(&mut scene);
            let (et, lt) = (scene.effect_tick(), scene.loop_tick());

            // 数组序的可见 quad 集合（闭包形态不排序）。
            let quads = rt_rat_scene::plan_quads_dual_with_prm(
                &rat,
                et,
                lt,
                |n| table.size_of(n),
                |n| prm.get(n),
            );
            let mut keyed: Vec<(u32, usize, u32)> = quads
                .iter()
                .filter(|q| q.visible)
                .map(|q| {
                    let name = &names[q.texture];
                    let prio = raw_header_priority(&assets, name)
                        .unwrap_or_else(|| panic!("{entry}/{name}: 原始资源头读不出 priority"));
                    // 与 `RatScene::sprites_with_source` 同形：`.prm` 实色图元走
                    // `SpriteDraw::solid`，其 `texture` 是哨兵 `u32::MAX`（没有贴图句柄）；
                    // 普通贴图才是假句柄 `TextureId(1000 + 下标)`。
                    let render_id = if q.solid.is_some() {
                        u32::MAX
                    } else {
                        1000 + q.texture as u32
                    };
                    (prio, q.source_object, render_id)
                })
                .collect();
            let array_order_ids: Vec<u32> = keyed.iter().map(|(_, _, id)| *id).collect();
            keyed.sort_by_key(|(p, i, _)| (*p, *i));
            let expected: Vec<u32> = keyed.iter().map(|(_, _, id)| *id).collect();

            let got: Vec<u32> = scene.sprites().iter().map(|s| s.texture.0).collect();
            assert_eq!(
                got, expected,
                "{entry} @ effect={et}/loop={lt}: sprites() 次序必须 = 按原始资源头 priority 稳定升序"
            );
            assert_eq!(
                got.len(),
                array_order_ids.len(),
                "{entry}: 重排不增不减（可见对象数不变）"
            );
            if must_differ_from_array_order {
                assert_ne!(
                    got, array_order_ids,
                    "{entry}: 这条真数据上 priority 序必须不同于数组序（否则这条测不出修复）"
                );
            }
        }
    }

    /// **真数据回归（docs/165 → docs/169）**：全库 958 个 `.rat` 里只有 2 个 `.tan` 子对象：
    /// `pxscr00.rat`/`pxbtn01.tan` 与 `cxscr00.rat`/`cxbtn01.tan`（均为数组 index 3、
    /// buttonID 196 的 ALBUM BGM 播放/暂停按钮，1 帧 49×33 @(253,426)）。
    ///
    /// 原版 `CGTanObj::Load`（`sub_62099DE0`）把 TAN 头 `+0x14` 写进 `CGObj+0x0C`
    /// （机器码 `mov ecx,[edi+14h]; mov [ebx+0Ch],ecx`），所以它的排序主键是
    /// `0xA130`，不是 0。这里按生产 `scene_from_rat` 同形拼表，断言：
    /// 1) `tan_header_priority` 从 TAN 头 +0x14 取到 0xA130（`fmt_tan` 同值）；
    /// 2) `plan_frame_dual_with_prm` 的**全部** quad（含不可见占位）按原始头
    ///    priority 稳定升序，tan quad 的排序键 = `(0xA130, 3)`；
    /// 3) 对照：旧的 plain `insert` 不登记 priority → tan quad 排位改变（测得出修复）；
    /// 4) **docs/169**：单帧 `.tan` 走 `fmt_tan::Tan::parse_any` + `fmt_image::Surface`
    ///    解出帧 0（`T32 `/`4444` 各一种真数据），表登记真实尺寸 49×33，`ids = Some(句柄)`；
    ///    tan quad **visible**、`sprites()` 按 `(0xA130, 3)` 的位置画出该帧
    ///    （邻居 = `pxbtn00.t32`(idx 2) → tan(3) → `pxbtn02.t32`(4)），
    ///    可见 sprite 数 == plan 可见 quad 数。
    #[test]
    fn real_single_frame_tan_children_decode_and_are_drawn_in_priority_order() {
        let Some(assets) = real_assets() else { return };
        for (entry, tan_name, want_tan_prio, want_magic, mid, opaque) in [
            ("pxscr00.rat", "pxbtn01.tan", 0xA130u32, b"T32 ", [150u8, 249, 255, 255], 1519usize),
            ("cxscr00.rat", "cxbtn01.tan", 0xA130u32, b"4444", [170, 255, 255, 255], 1531usize),
        ] {
            let raw = assets
                .read_path(entry)
                .unwrap_or_else(|e| panic!("{entry} 必须可读：{e}"));
            let rat = fmt_rat::Rat::parse(&raw).expect(".rat 可解析");
            let names = collect_textures(&rat);
            let tan_idx = names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(tan_name))
                .unwrap_or_else(|| panic!("{entry}: {tan_name} 必须在 collect_textures 里"));
            // 独立读原始字节：TAN 头 +0x14 = priority（不经过 fmt_tan / tan_header_priority）。
            let tan_raw = assets
                .read_path(tan_name)
                .unwrap_or_else(|e| panic!("{tan_name} 必须可读：{e}"));
            assert_eq!(&tan_raw[..4], b"TAN ", "{tan_name}: magic 是 TAN ");
            let raw_prio = u32::from_le_bytes(tan_raw[0x14..0x18].try_into().unwrap());
            assert_eq!(raw_prio, want_tan_prio, "{tan_name}: TAN 头 +0x14 priority");
            // `fmt_tan::Tan::parse` 是动画解析器：这两个真 `.tan` 的 frameCount=1，
            // 必须被它拒绝（NotAnAnimation）—— 所以 tan_header_priority 只能直接读头
            // +0x14（见 helper 文档）；它们的原版 Load/Render 仍然有效（单帧照样画）。
            assert!(
                matches!(
                    fmt_tan::Tan::parse(&tan_raw),
                    Err(fmt_tan::TanError::NotAnAnimation { frames: 1 })
                ),
                "{tan_name}: frameCount=1 的单帧 .tan 不是动画，fmt_tan::Tan::parse 必须拒绝"
            );
            assert_eq!(
                u32::from_le_bytes(tan_raw[0x0C..0x10].try_into().unwrap()),
                1,
                "{tan_name}: TAN 头 +0x0C frameCount == 1"
            );
            // docs/169：单帧仍能被 parse_any 解析出唯一一帧（帧表切出来的字节切片），
            // 解码后的像素与离线 dump 一致：左上透明、中心色、不透明像素数。
            let tan = fmt_tan::Tan::parse_any(&tan_raw)
                .unwrap_or_else(|e| panic!("{tan_name}: parse_any 必须接受单帧 .tan：{e}"));
            assert!(tan.is_single_frame(), "{tan_name}: frames.len() == 1");
            assert_eq!(tan.priority, raw_prio, "{tan_name}: fmt_tan priority == TAN 头 +0x14");
            assert_eq!(tan.pos, (253, 426), "{tan_name}: TAN 头 +0x18/+0x1C");
            assert_eq!(tan.size, (49, 33), "{tan_name}: TAN 头 +0x20/+0x24");
            assert_eq!(tan.steps, vec![(0usize, 1000u32)], "{tan_name}: 单帧也有时间轴");
            assert_eq!(&tan.frames[0][..4], want_magic, "{tan_name}: 内嵌帧 magic");
            let frame_header = fmt_image::Header::parse(tan.frames[0])
                .unwrap_or_else(|e| panic!("{tan_name}: 帧 0 头可解析：{e}"));
            assert_eq!((frame_header.width, frame_header.height), (49, 33));
            assert!(!frame_header.is_additive(), "{tan_name}: 帧头 status 无加法位");
            let frame_surface = fmt_image::Surface::decode(tan.frames[0])
                .unwrap_or_else(|e| panic!("{tan_name}: 帧 0 像素可解码：{e}"));
            assert_eq!(frame_surface.width, 49);
            assert_eq!(frame_surface.height, 33);
            assert_eq!(frame_surface.pixel(0, 0), Some([0, 0, 0, 0]), "{tan_name}: 左上透明");
            assert_eq!(frame_surface.pixel(24, 16), Some(mid), "{tan_name}: 中心像素（离线 dump 对照）");
            let opaque_seen = frame_surface.pixels.chunks_exact(4).filter(|p| p[3] == 255).count();
            assert_eq!(opaque_seen, opaque, "{tan_name}: 完全不透明像素数（离线 dump 对照）");
            assert_eq!(
                tan_header_priority(&assets, tan_name),
                Some(raw_prio),
                "{tan_name}: tan_header_priority 必须读 TAN 头 +0x14"
            );
            assert_eq!(
                tan_header_priority(&assets, "pxbtn00.t32"),
                None,
                "非 .tan 的扩展名必须返回 None（不回退去读贴图头）"
            );
            assert_eq!(
                tan_header_priority(&assets, "__no_such_tan__.tan"),
                None,
                "读不到的 .tan 返回 None（调用方退回 plain insert）"
            );
            // tan 在 .rat 对象数组里的位置 / buttonID。
            let tan_src = rat
                .objects()
                .iter()
                .position(|o| o.name.eq_ignore_ascii_case(tan_name))
                .expect("tan 必须是 .rat 的子对象");
            assert_eq!(tan_src, 3, "{entry}: {tan_name} 是对象数组 index 3");
            assert_eq!(
                rat.objects()[tan_src].button_id, 196,
                "{entry}: {tan_name} 是 ALBUM BGM 播放/暂停按钮（buttonID 196）"
            );

            // 与生产 `scene_from_rat` 同形拼表：贴图头 +0x08 / .prm aux / .tan 头 +0x14；
            // docs/169：单帧 `.tan` 的尺寸/句柄来自 `load_tan_texture` 解出的帧 0（49×33）。
            let (prm, prm_priorities) = crate::modes::collect_prms(&assets, &names);
            let mut table = TextureTable::with_capacity(names.len());
            for name in &names {
                let ext = name
                    .rsplit_once('.')
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .unwrap_or_default();
                if ext == "tan" {
                    let p = tan_header_priority(&assets, name)
                        .unwrap_or_else(|| panic!("{entry}/{name}: TAN 头 priority 可读"));
                    let b = assets
                        .read_path(name)
                        .unwrap_or_else(|e| panic!("{entry}/{name} 可读：{e}"));
                    let t = fmt_tan::Tan::parse_any(&b).expect("单帧 tan 可解析");
                    assert_eq!(t.frames.len(), 1, "{entry}/{name}: 单帧 .tan");
                    let h = fmt_image::Header::parse(t.frames[0]).expect("帧 0 头可解析");
                    table.insert_with_priority(name, h.width, h.height, p);
                } else if let Some(&p) = prm_priorities.get(&name.to_ascii_lowercase()) {
                    table.insert_with_priority(name, 0, 0, p);
                } else {
                    let b = assets
                        .read_path(name)
                        .unwrap_or_else(|e| panic!("{entry}/{name} 可读：{e}"));
                    let h = fmt_image::Header::parse(&b).expect("贴图头可解析");
                    table.insert_with_priority(name, h.width, h.height, h.priority);
                }
            }
            assert_eq!(
                table.priority_of(tan_name),
                Some(want_tan_prio),
                "{entry}: TextureTable 必须登记 tan 的头 priority"
            );
            assert_eq!(table.priority_of(&names[tan_idx]), Some(want_tan_prio));
            assert_eq!(
                table.size_of(tan_name),
                Some((49, 33)),
                "{entry}: 单帧 .tan 表里必须是帧 0 的真实尺寸（load_tan_texture 的返回值）"
            );

            let mut scene = scene_like_gpu_without_upload(
                rat.clone(),
                table.clone(),
                prm.clone(),
                entry,
            );
            advance_until_frozen(&mut scene);
            let (et, lt) = (scene.effect_tick(), scene.loop_tick());
            let plan = plan_frame_dual_with_prm(&rat, et, lt, &table, &prm);

            // 独立期望：每个 quad 的 key = (原始资源头 priority, source_object) 升序。
            let raw_prio_of = |name: &str| -> u32 {
                if name.eq_ignore_ascii_case(tan_name) {
                    raw_prio
                } else {
                    raw_header_priority(&assets, name)
                        .unwrap_or_else(|| panic!("{entry}/{name}: 原始头读不出 priority"))
                }
            };
            let actual: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
            let mut keyed: Vec<(u32, usize)> = plan
                .quads
                .iter()
                .map(|q| (raw_prio_of(&names[q.texture]), q.source_object))
                .collect();
            keyed.sort();
            let expected: Vec<usize> = keyed.iter().map(|(_, s)| *s).collect();
            assert_eq!(
                actual, expected,
                "{entry} @ effect={et}/loop={lt}: plan.quads 必须按含 tan 头 priority 的 key 升序"
            );
            let tan_pos = actual
                .iter()
                .position(|s| *s == tan_src)
                .unwrap_or_else(|| panic!("{entry}: tan quad 必须在 plan.quads 里（隐形占位）"));
            assert_eq!(
                keyed[tan_pos],
                (want_tan_prio, tan_src),
                "{entry}: tan quad 的排序键必须是 (TAN 头 +0x14, 对象下标)"
            );

            // docs/169：单帧 `.tan` 的 quad 可见 = 49×33 @ (253,426)，alpha 取关键帧（静止帧 255）。
            let tan_quad = plan
                .quads
                .iter()
                .find(|q| q.source_object == tan_src)
                .expect("tan quad 在 plan 里");
            assert_eq!(
                (tan_quad.dest.x, tan_quad.dest.y, tan_quad.dest.w, tan_quad.dest.h),
                (253, 426, 49, 33),
                "{entry}: tan quad 几何（TAN 头 pos/size + .rat 关键帧 pt/stretch）"
            );
            assert_eq!(tan_quad.alpha, 255, "{entry}: 静止帧 tan 关键帧 alpha = 0xFF");
            assert!(tan_quad.visible, "{entry}: 单帧 tan 必须是可见四边形（不再 0 面积占位）");
            assert!(tan_quad.solid.is_none(), "{entry}: tan 是贴图四边形，不是 .prm 实色");
            assert_eq!(tan_quad.texture, tan_idx, "{entry}: tan quad 的贴图槽 = collect_textures 下标");

            // 可见集合里的邻居：`pxbtn00.t32`(source 2, 0xA130) → tan(3) → `pxbtn02.t32`(4)。
            let visible_sources: Vec<usize> = plan
                .visible_quads()
                .map(|q| q.source_object)
                .collect();
            let tan_vis_pos = visible_sources
                .iter()
                .position(|&s| s == tan_src)
                .unwrap_or_else(|| panic!("{entry}: tan 必须在可见集合里"));
            assert_eq!(
                (visible_sources[tan_vis_pos - 1], visible_sources[tan_vis_pos + 1]),
                (2usize, 4usize),
                "{entry}: tan 在 priority 序里夹在 pxbtn00.t32(source 2) 与 pxbtn02.t32(source 4) 之间"
            );

            // `sprites()` 必须真的把这个 quad 输出成 tan 帧句柄的 SpriteDraw：
            // 假句柄约定 = 1000 + collect_textures 下标（与 scene_like_gpu_without_upload 一致）。
            let sprites = scene.sprites();
            assert_eq!(
                sprites.len(),
                plan.visible_quads().count(),
                "{entry}: sprites() 数 == plan 可见 quad 数（tan 现在也在两边）"
            );
            let want_fake_id = TextureId(1000 + tan_idx as u32);
            for (sprite, quad) in sprites.iter().zip(plan.visible_quads()) {
                if quad.solid.is_some() {
                    assert!(sprite.solid.is_some(), "{entry}: .prm 走实色 sprite");
                } else {
                    assert_eq!(
                        sprite.texture.0,
                        1000 + quad.texture as u32,
                        "{entry}: sprite[{:?}] → 贴图槽 {}",
                        quad.source_object,
                        quad.texture
                    );
                }
            }
            let tan_sprite = &sprites[tan_vis_pos];
            assert_eq!(
                tan_sprite.texture, want_fake_id,
                "{entry}: tan 的输出句柄就是它 ids[tan_idx] 的帧句柄"
            );
            assert_eq!((tan_sprite.x, tan_sprite.y), (253.0, 426.0), "{entry}: tan sprite 位置");
            assert_eq!(tan_sprite.size, Some((49.0, 33.0)), "{entry}: tan sprite 尺寸");
            assert_eq!(tan_sprite.alpha, 255, "{entry}: tan sprite alpha（.rat 关键帧）");
            assert!(!tan_sprite.additive, "{entry}: tan 帧头无加法位");
            assert!(tan_sprite.solid.is_none(), "{entry}: tan sprite 采样帧贴图");

            // 对照（旧实现）：tan 用 plain insert → priority None → 排序按 0。
            let mut plain_table = TextureTable::with_capacity(names.len());
            for name in &names {
                let ext = name
                    .rsplit_once('.')
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .unwrap_or_default();
                if name.eq_ignore_ascii_case(tan_name) {
                    plain_table.insert(name, 0, 0); // 旧行为：未登记 priority
                } else if ext == "tan" {
                    let p = tan_header_priority(&assets, name).expect("另一个 tan");
                    plain_table.insert_with_priority(name, 0, 0, p);
                } else if let Some(&p) = prm_priorities.get(&name.to_ascii_lowercase()) {
                    plain_table.insert_with_priority(name, 0, 0, p);
                } else {
                    let b = assets
                        .read_path(name)
                        .unwrap_or_else(|e| panic!("{entry}/{name} 可读：{e}"));
                    let h = fmt_image::Header::parse(&b).expect("贴图头可解析");
                    plain_table.insert_with_priority(name, h.width, h.height, h.priority);
                }
            }
            assert_eq!(
                plain_table.priority_of(tan_name),
                None,
                "plain insert 不登记 priority（旧缺口的来源）"
            );
            let old_plan = plan_frame_dual_with_prm(&rat, et, lt, &plain_table, &prm);
            let old_order: Vec<usize> = old_plan.quads.iter().map(|q| q.source_object).collect();
            let old_tan_pos = old_order
                .iter()
                .position(|s| *s == tan_src)
                .expect("旧 plan 里也有 tan quad");
            assert_ne!(
                old_tan_pos, tan_pos,
                "{entry}: 登记 tan priority 必须改变 tan quad 在 plan 中的位次（否则测不出修复）"
            );
            assert_ne!(
                old_order, actual,
                "{entry}: 旧（未登记）与新（登记 0xA130）的 plan 次序必须不同"
            );

            // 对照：把 tan 的尺寸也清零（docs/165 之前的占位形态）→ tan 不可见、sprites 少一个。
            let mut placeholder_table = table.clone();
            placeholder_table.insert_with_priority(tan_name, 0, 0, want_tan_prio);
            let placeholder_plan = plan_frame_dual_with_prm(&rat, et, lt, &placeholder_table, &prm);
            assert!(
                !placeholder_plan
                    .quads
                    .iter()
                    .find(|q| q.source_object == tan_src)
                    .expect("占位 quad 仍在")
                    .visible,
                "{entry}: 0 面积占位时 tan 不可见（旧形态对照）"
            );
            assert_eq!(
                placeholder_plan.visible_quads().count(),
                plan.visible_quads().count() - 1,
                "{entry}: 接通帧 0 后可见 quad 恰好多出 tan 这一个"
            );

            // 生命周期：tan 帧句柄记在 `ids[tan_idx]`（`load_tan_texture` 里 upload 恰一次 →
            // `texture_table` 的 `upload_cached` acquire 1 份），`drain_textures` 把它**恰好一次**
            // 交回 `free_texture` —— acquire/release 配对，不泄漏也不多减。
            let drained = scene.drain_textures();
            assert_eq!(
                drained.iter().filter(|&&id| id == want_fake_id).count(),
                1,
                "{entry}: tan 帧句柄在 drain_textures 里恰好出现一次（一次 acquire ↔ 一次 release）"
            );
            assert_eq!(
                drained.len(),
                names.len(),
                "{entry}: drain 交出全部槽位的句柄（names.len() 个），tan 的那份也在其中"
            );
        }
    }

    /// docs/169：**生产分发代码** [`load_texture_with`]（[`load_texture`] 去掉
    /// `&mut Renderer` 的形态）的 fake-sink 测试。以前 `load_texture` 要真 `Renderer`，
    /// 单测只能另抄一遍「拼表」逻辑（上面的 `scene_like_gpu_without_upload` 同款局限）；
    /// 现在上传动作是一个闭包，单测能直接走真实代码并断言：
    ///
    /// * 单帧 `.tan`（`pxbtn01.tan`/`f`/`l`、`cxbtn01.*`）→ 解帧 0、`upload("名字#tan0", &Surface)`；
    ///   返回 49×33、加法位=false、origin=(0,0)、priority = TAN 头（0xA130/0xA131/0xA132）；
    /// * 多帧 `.tan`（`pxbtn01b.tan` / `cxbtn01b.tan` 7 帧）→ `Ok(None)` 且 **零次 upload**
    ///   （不 acquire 帧句柄 → 无泄漏）；
    /// * `.prm` 不 upload；普通 `.t32` 照旧 `upload(按名, ..)`（docs/160 的 key 约定）。
    #[test]
    fn real_load_texture_with_fake_sink_uploads_single_frame_tan_under_tan_frame_key() {
        let Some(assets) = real_assets() else { return };
        for (name, want_key, want_prio, want_mid) in [
            ("pxbtn01.tan", "pxbtn01.tan#tan0", 0xA130u32, [150u8, 249, 255, 255]),
            ("pxbtn01f.tan", "pxbtn01f.tan#tan0", 0xA132, [255, 177, 255, 255]),
            ("pxbtn01l.tan", "pxbtn01l.tan#tan0", 0xA131, [255, 255, 175, 255]),
            ("cxbtn01.tan", "cxbtn01.tan#tan0", 0xA130, [170, 255, 255, 255]),
            ("cxbtn01f.tan", "cxbtn01f.tan#tan0", 0xA132, [255, 204, 255, 255]),
            ("cxbtn01l.tan", "cxbtn01l.tan#tan0", 0xA131, [255, 255, 204, 255]),
        ] {
            let mut sink: Vec<(String, u32, u32, usize, Option<[u8; 4]>)> = Vec::new();
            let got = load_texture_with(&assets, name, |key, surface| {
                sink.push((
                    key.to_owned(),
                    surface.width,
                    surface.height,
                    surface.pixels.len(),
                    surface.pixel(24, 16),
                ));
                TextureId(7777)
            })
            .unwrap_or_else(|e| panic!("{name}: load_texture_with 失败：{e}"));
            let (w, h, id, additive, origin, prio) =
                got.unwrap_or_else(|| panic!("{name}: 单帧 .tan 必须由 load_texture_with 解开"));
            assert_eq!((w, h), (49, 33), "{name}: 帧 0 尺寸");
            assert_eq!(id, TextureId(7777), "{name}: 返回的就是 upload 闭包给的句柄");
            assert!(!additive, "{name}: 帧头无加法位");
            assert_eq!(origin, Some((0, 0)), "{name}: origin 取帧头 +0x0C/+0x10");
            assert_eq!(prio, want_prio, "{name}: priority 取 TAN 头 +0x14（不是帧头 +0x08）");
            assert_eq!(sink.len(), 1, "{name}: 恰好一次 upload");
            assert_eq!(sink[0].0, want_key, "{name}: GPU key = 名字#tan0（tan_frame_gpu_key）");
            assert_eq!((sink[0].1, sink[0].2, sink[0].3), (49, 33, 49 * 33 * 4), "{name}: 上传的 Surface 尺寸");
            assert_eq!(sink[0].4, Some(want_mid), "{name}: 上传的 Surface 中心像素 = 离线 dump");
        }
        // 多帧 `.tan`（%sb 7 帧）：Ok(None) 且不调用 upload（不 acquire 句柄）。
        for name in ["pxbtn01b.tan", "cxbtn01b.tan"] {
            let mut uploaded = 0usize;
            let got = load_texture_with(&assets, name, |_k, _s| {
                uploaded += 1;
                TextureId(1)
            })
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(got.is_none(), "{name}: 多帧 .tan 在 RatScene 层是 Ok(None)");
            assert_eq!(uploaded, 0, "{name}: 多帧 .tan 不得 acquire GPU 句柄");
        }
        // `.prm` 不是贴图：Ok(None)、不 upload。
        let mut uploaded = 0usize;
        let got = load_texture_with(&assets, "pteff01.prm", |_k, _s| {
            uploaded += 1;
            TextureId(1)
        })
        .expect("prm 不报错");
        assert!(got.is_none() && uploaded == 0, ".prm 不归 load_texture");
        // 普通贴图照旧按名字上传（回归守卫：docs/160 upload_cached key = 按名）。
        let mut sink: Vec<(String, u32, u32)> = Vec::new();
        let got = load_texture_with(&assets, "pxbtn00.t32", |key, surface| {
            sink.push((key.to_owned(), surface.width, surface.height));
            TextureId(8888)
        })
        .expect("t32 不报错");
        let (w, h, id, _add, origin, prio) = got.expect("pxbtn00.t32 是静态贴图");
        assert_eq!((w, h, id), (36, 33, TextureId(8888)));
        assert_eq!(prio, 0xA130, "普通贴图 priority = 贴图头 +0x08");
        assert_eq!(origin, Some((203, 426)), ".t32 origin = 贴图头 +0x0C/+0x10");
        assert_eq!(sink, vec![("pxbtn00.t32".to_owned(), 36, 33)], "普通贴图仍按名上传");
    }

    /// docs/169：ALBUM BGM 按钮 196 的 `%sf` / `%sl` 变体也是**单帧** `.tan`
    /// （`pxbtn01f.tan` / `pxbtn01l.tan`，TAN 头 priority 0xA132 / 0xA131）——
    /// 原版 `AddButton` 按 `%sf%s/%sl%s/%sb%s` 派生，`load_texture` 现在能把单帧
    /// `.tan` 变体解成静态帧并装进 `RatScene::variants`。`%sb`
    /// （`pxbtn01b.tan` / `cxbtn01b.tan`）是 **7 帧**呼吸模糊：`RatScene` 不播时间轴
    /// → 不装该变体（`available.block == false`），状态机按「无 `%sb`」回退。
    ///
    /// 用真 `pxscr00.rat` / `cxscr00.rat` 拼生产同形场景（`scene_like_gpu_without_upload`
    /// 假句柄 + `attach_real_button_variants_for_test`，同一套变体派生规则），断言：
    /// * 单帧 `%sf`/`%sl` 变体像素/尺寸/TAN priority 与离线 dump 一致；
    /// * 常态 → 句柄=base；`focus_button(196)` → `%sf` 句柄；`lock_button(196,true)` → `%sl`；
    ///   锁定中聚焦仍显 `%sf`（`priority_visual`：启用时 Focus > Locked），清焦后回 `%sl`；
    /// * `%sb` 未装 → `available_visuals.block == false`；禁用 196 时视觉回退到 `%sl`
    ///   （不是动画的 `%sb`）——这是 `RatScene` 层多帧 `.tan` 未接的已知边界。
    #[test]
    fn single_frame_tan_button_variants_render_focus_and_locked_states() {
        let Some(assets) = real_assets() else { return };
        for (entry, tan_name, f_name, l_name, b_name, mid_f, mid_l) in [
            (
                "pxscr00.rat",
                "pxbtn01.tan",
                "pxbtn01f.tan",
                "pxbtn01l.tan",
                "pxbtn01b.tan",
                [255u8, 177, 255, 255],
                [255u8, 255, 175, 255],
            ),
            (
                "cxscr00.rat",
                "cxbtn01.tan",
                "cxbtn01f.tan",
                "cxbtn01l.tan",
                "cxbtn01b.tan",
                [255u8, 204, 255, 255],
                [255u8, 255, 204, 255],
            ),
        ] {
            for (name, want_prio, mid) in [(f_name, 0xA132u32, mid_f), (l_name, 0xA131u32, mid_l)] {
                let bytes = assets.read_path(name).expect("单帧 tan 变体可读");
                let tan = fmt_tan::Tan::parse_any(&bytes).expect("parse_any 接受单帧变体");
                assert!(tan.is_single_frame(), "{name}: %sf/%sl 都是 1 帧 .tan");
                assert_eq!(tan.priority, want_prio, "{name}: TAN 头 +0x14 priority");
                assert_eq!(tan.pos, (253, 426), "{name}: TAN 头 pos");
                let h = fmt_image::Header::parse(tan.frames[0]).expect("帧 0 头可解析");
                assert_eq!((h.width, h.height), (49, 33), "{name}: 帧 0 49×33");
                let surface = fmt_image::Surface::decode(tan.frames[0]).expect("帧 0 像素");
                assert_eq!(surface.pixel(24, 16), Some(mid), "{name}: 中心像素（%sf 亮 / %sl 黄）");
                assert!(
                    matches!(
                        fmt_tan::Tan::parse(&bytes),
                        Err(fmt_tan::TanError::NotAnAnimation { frames: 1 })
                    ),
                    "{name}: 动画解析器仍拒绝单帧"
                );
            }
            let b_bytes = assets.read_path(b_name).expect("%sb 可读");
            let b_tan = fmt_tan::Tan::parse_any(&b_bytes).expect("%sb 可解析");
            assert_eq!(b_tan.frames.len(), 7, "{b_name}: %sb 是 7 帧呼吸模糊（多帧，不归 RatScene）");
            assert_eq!(b_tan.priority, 0xA131, "{b_name}: TAN 头 priority");

            // 生产同形场景：贴图头 priority / .prm aux / 单帧 .tan = 帧 0 的 49×33 + TAN priority；
            // 多帧 .tan（本 rat 里没有作为对象的）保持 0 面积。
            let raw = assets.read_path(entry).expect("rat 可读");
            let rat = fmt_rat::Rat::parse(&raw).expect(".rat 可解析");
            let names = collect_textures(&rat);
            let (prm, prm_priorities) = crate::modes::collect_prms(&assets, &names);
            let mut table = TextureTable::with_capacity(names.len());
            for name in &names {
                let ext = name
                    .rsplit_once('.')
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .unwrap_or_default();
                if ext == "tan" {
                    let bytes = assets.read_path(name).expect("tan 可读");
                    let t = fmt_tan::Tan::parse_any(&bytes).expect("tan 可解析");
                    let p = tan_header_priority(&assets, name).expect("TAN priority");
                    if t.frames.len() == 1 {
                        let h = fmt_image::Header::parse(t.frames[0]).expect("帧 0 头");
                        table.insert_with_priority(name, h.width, h.height, p);
                    } else {
                        table.insert_with_priority(name, 0, 0, p);
                    }
                } else if let Some(&p) = prm_priorities.get(&name.to_ascii_lowercase()) {
                    table.insert_with_priority(name, 0, 0, p);
                } else {
                    let bytes = assets.read_path(name).expect("贴图可读");
                    let h = fmt_image::Header::parse(&bytes).expect("贴图头可解析");
                    table.insert_with_priority(name, h.width, h.height, h.priority);
                }
            }
            let mut scene = scene_like_gpu_without_upload(rat.clone(), table.clone(), prm.clone(), entry);
            scene.attach_real_button_variants_for_test(&assets);
            advance_until_frozen(&mut scene);

            let tan_idx = names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(tan_name))
                .expect("tan 在 collect_textures 里");
            let base_id = TextureId(1000 + tan_idx as u32);
            let f_id = scene
                .variant_texture_for_test(tan_name, 'f')
                .expect("%sf 单帧 .tan 变体必须装上");
            let l_id = scene
                .variant_texture_for_test(tan_name, 'l')
                .expect("%sl 单帧 .tan 变体必须装上");
            assert_ne!(f_id, l_id, "两个变体句柄不同");
            assert_eq!(
                scene.variant_texture_for_test(tan_name, 'b'),
                None,
                "%sb 是 7 帧多帧 .tan，RatScene 不装"
            );
            let entry196 = scene.buttons.button(196).expect("button 196 已注册").clone();
            assert_eq!(entry196.base_texture.to_ascii_lowercase(), tan_name);
            assert!(entry196.available_visuals.focus, "196 的 %sf 可用");
            assert!(entry196.available_visuals.lock, "196 的 %sl 可用");
            assert!(!entry196.available_visuals.block, "196 的 %sb（7 帧 .tan）在 RatScene 未装");
            let tan_ids = [base_id, f_id, l_id];
            // 取 sprites 里位于 tan 位置的那个 sprite（句柄是三者之一）。
            let tan_sprite = |scene: &RatScene| -> SpriteDraw {
                let mut found: Vec<SpriteDraw> = scene
                    .sprites()
                    .into_iter()
                    .filter(|s| tan_ids.contains(&s.texture))
                    .collect();
                assert_eq!(found.len(), 1, "{entry}: 恰好一个 tan 位置 sprite");
                found.pop().unwrap()
            };

            // Normal：常态帧（pxbtn01.tan#tan0 的假句柄）。
            assert_eq!(tan_sprite(&scene).texture, base_id, "{entry}: 常态 → 单帧 .tan 帧 0");
            // Focus（悬停）：%sf = pxbtn01f.tan 单帧。
            let change = scene.buttons.focus_button(196);
            assert!(matches!(change, FocusChange::Entered(196)), "{entry}: 196 可聚焦");
            let s = tan_sprite(&scene);
            assert_eq!(s.texture, f_id, "{entry}: 悬停 → %sf 单帧 .tan");
            assert_eq!(
                (s.x, s.y, s.size, s.alpha),
                (253.0, 426.0, Some((49.0, 33.0)), 255),
                "{entry}: %sf 与常态同位置同尺寸（origin 都取帧头 0,0）"
            );
            // 锁定（播放中 LockRatButton(196,1)）：%sl = pxbtn01l.tan 单帧。
            scene.buttons.clear_focus();
            assert_eq!(tan_sprite(&scene).texture, base_id, "{entry}: 失焦 → 常态");
            assert!(scene.buttons.lock_button(196, true), "{entry}: %sl 可用 → 锁定成功");
            let s = tan_sprite(&scene);
            assert_eq!(s.texture, l_id, "{entry}: 锁定 → %sl 单帧 .tan");
            assert_eq!(
                (s.x, s.y, s.size, s.alpha),
                (253.0, 426.0, Some((49.0, 33.0)), 255),
                "{entry}: %sl 与常态同位置同尺寸"
            );
            // 锁定中仍可聚焦：priority_visual 启用时 Focus > Locked。
            let change = scene.buttons.focus_button(196);
            assert!(matches!(change, FocusChange::Entered(196)), "{entry}: 锁定中仍可聚焦");
            assert_eq!(tan_sprite(&scene).texture, f_id, "{entry}: 锁定 + 聚焦 → %sf");
            scene.buttons.clear_focus();
            assert_eq!(tan_sprite(&scene).texture, l_id, "{entry}: 失焦回 %sl");
            // 暂停（EnableRatButton(196,0)）：%sb 在 RatScene 未装 → 视觉回退到已锁定的 %sl，
            // 不是 7 帧呼吸模糊；这是 docs/169 记录的边界（title 路径用 tan_anims 播 %sb）。
            assert!(scene.buttons.enable_button(196, false), "{entry}: 禁用 196");
            assert_eq!(
                scene.buttons.visual_for(196),
                rt_rat_scene::ButtonVisual::Locked,
                "{entry}: 无 %sb 时禁用+已锁定 → Locked（回退）"
            );
            assert_eq!(tan_sprite(&scene).texture, l_id, "{entry}: 暂停态此层显示 %sl 静帧（非 %sb 动画）");

            // 生命周期：base 句柄在 `ids`、%sf/%sl 句柄在 `variants`；`drain_textures` 各交出
            // 恰好一次（`%sb` 未 acquire → 不会出现）。title 路径的多帧 `%sb` 帧句柄由
            // `LoadedScene::collect_texture_ids` 的 `tan_anims` 分支归还（docs/163 已测）。
            let drained = scene.drain_textures();
            for (label, id) in [("base", base_id), ("%sf", f_id), ("%sl", l_id)] {
                assert_eq!(
                    drained.iter().filter(|&&x| x == id).count(),
                    1,
                    "{entry}: {label} 句柄在 drain_textures 里恰好出现一次"
                );
            }
        }
    }

    /// 源码护栏（docs/165）：两个生产加载点（`RatLayer::load_into` 与 `scene_from_rat`）
    /// 都必须调 `tan_header_priority` 登记 `.tan` 的头部 priority，且 helper 必须从
    /// TAN 头 `+0x14` 直接读 dword（不是贴图头 / 常量；也不能依赖会拒绝单帧的
    /// `fmt_tan::Tan::parse`）。
    ///
    /// docs/169 追加：`load_texture` 必须先把 `.tan` 分流给 `load_tan_texture`；
    /// 后者必须用 `fmt_tan::Tan::parse_any` 切帧（不是写死 `&bytes[0x40..]`）、
    /// `fmt_image` 解帧 0、`tan_frame_gpu_key(name, 0)` + `upload_cached` 上传，
    /// 且只在单帧时返回 `Some`（多帧 `Ok(None)` 不 acquire 帧句柄）。
    #[test]
    fn production_rat_loaders_register_tan_header_priority() {
        let src = include_str!("rat_layer.rs");
        let cut = src
            .find("\n#[cfg(test)]\nmod tests {")
            .expect("rat_layer.rs 里应有 tests 模块");
        let prod = &src[..cut];
        assert_eq!(
            prod.matches("tan_header_priority(assets, ").count(),
            2,
            "load_into 与 scene_from_rat 都必须调用 tan_header_priority 登记 .tan priority"
        );
        assert!(
            prod.contains("&bytes[0..4] != b\"TAN \"")
                && prod.contains("Some(u32::from_le_bytes(bytes[0x14..0x18].try_into().ok()?))"),
            "tan_header_priority 必须校验 TAN magic 并直接读头 +0x14 的 dword"
        );
        assert!(
            prod.contains("table.insert_with_priority(name, 0, 0, prio);")
                && prod.contains("tex_table.insert_with_priority(tex_name, 0, 0, prio);"),
            "两处 tan 登记都必须走 insert_with_priority（plain insert 不登记 priority）"
        );
        // ---- docs/169：单帧 .tan 的帧 0 解码 + 上传接线 ----
        assert!(
            prod.contains("return load_tan_texture(assets, name, &mut upload);"),
            "load_texture 必须在 NON_TEXTURE_EXTENSIONS 过滤之前把 .tan 分流给 load_tan_texture"
        );
        assert!(
            prod.contains("renderer.upload_cached(key, surface)"),
            "生产 upload 闭包必须仍是 renderer.upload_cached（常驻缓存 + refcount）"
        );
        let tan_body = prod
            .split("fn load_tan_texture<U>(")
            .nth(1)
            .expect("必须定义 load_tan_texture");
        let tan_body = tan_body.split("\n/// ").next().unwrap_or(tan_body);
        for needle in [
            "fmt_tan::Tan::parse_any(&bytes)",
            "if tan.frames.len() != 1 {",
            "fmt_image::Header::parse(frame)",
            "fmt_image::Surface::decode(frame)",
            "let key = crate::tex_cache::tan_frame_gpu_key(name, 0);",
            "let id = upload(&key, &surface);",
            "tan.priority,",
        ] {
            assert!(
                tan_body.contains(needle),
                "load_tan_texture 必须含 `{needle}`（单帧解析/解码/帧 key/上传/TAN priority）"
            );
        }
        assert!(
            !tan_body.contains("bytes[0x40..]"),
            "不得再写死单帧偏移 0x40（帧 0 从 fmt_tan 的帧偏移表切）"
        );
    }
}
