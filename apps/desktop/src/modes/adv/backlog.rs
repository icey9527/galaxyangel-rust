//! ADV 100 行环形历史缓冲（Backlog）。
//!
//! 逐项对应 `GA_chs_window.exe` 反汇编（`GA_chs_window.c`）：
//!
//! | 原版地址 / 偏移 | 行为 | 本模块 |
//! |---|---|---|
//! | `this+9900` (`wrapped`), `this+9904` (`write`), `this+9908` (`read`) | 100 槽环形状态 | [`Backlog`] |
//! | `sub_424F40` (`:28533-28572`) | 推入对白行（`\c(0)` 前缀 + 尾随空行 + 满 100 回绕） | [`Backlog::push`] / [`Backlog::push_line`] |
//! | `sub_425BA0` (`0x425BA0`) | 打开 Backlog：判空 + 计算初始 `read` 游标 | [`Backlog::open`] |
//! | `sub_425970` (`0x425970`) | 向上翻行（PageUp）：到达最旧槽位停止 | [`Backlog::prev`] |
//! | `sub_425A70` (`0x425A70`) | 向下翻行（PageDown）：到达 `write` / `read+17` 边界停止 | [`Backlog::next`] |
//! | `sub_425970` / `sub_425A70` / `sub_425BA0` 的 `flags[1]` / `flags[2]` | 到边置 `4`（禁用、显 `b` 图），可翻置 `0x40` | [`Backlog::can_prev`] / [`Backlog::can_next`] |
//! | `this+0xF048` | **每槽 1 bit 的「大字体」属性**（100 位 = 13 B） | [`Backlog::large`] |
//! | `this+0x25CE` | 当前「大字体」标志（由 `\FontSize(n)` 的 `n != 0` 写入） | [`Backlog::set_large`] |
//!
//! # ★ 每槽 1 bit 的「大字体」属性（`AdvScene+0xF048`）
//!
//! 原版 Backlog **不只是 100 个 516 B 文本槽**，还有一份**与槽一一对应**的位图：
//! `AdvScene+0xF048`，100 位 = 13 字节。`+0x26BC` 是槽 0 的文本基址，
//! `+0xF048` 是槽 0 的属性位，两者**同下标**。
//!
//! ```asm
//! ; 置位 —— 0x004264A0(ecx=scene, arg1=index, arg2=val)
//! 0x004264A7: cmp      ecx, 0x64          ; index >= 100 ⇒ 直接返回
//! 0x004264AA: jge      0x4264f6
//! 0x004264AC: mov      eax, ecx
//! 0x004264AE: cdq
//! 0x004264AF: and      edx, 7
//! 0x004264B2: add      eax, edx
//! 0x004264B4: sar      eax, 3             ; byte = index / 8
//! 0x004264B7: and      ecx, 0x80000007    ; bit  = index % 8
//! 0x004264C4: mov      dl, 1
//! 0x004264C6: shl      dl, cl
//! 0x004264CD: test     dl, dl
//! 0x004264CF: je       0x4264e3
//! 0x004264D0: mov      cl, byte ptr [eax + esi + 0xf048]
//! 0x004264D7: or       cl, dl             ; ★ arg2 != 0 ⇒ 置位
//! 0x004264D9: mov      byte ptr [eax + esi + 0xf048], cl
//! ...
//! 0x004264E3: mov      al, byte ptr [eax + esi + 0xf048]
//! 0x004264E9: not      dl                 ; ★ arg2 == 0 ⇒ 清位
//! 0x004264EB: and      al, dl
//! 0x004264ED: mov      byte ptr [eax + esi + 0xf048], al
//!
//! ; 读位 —— 0x00426500(ecx=scene, arg1=index) -> eax ∈ {0,1}
//! 0x00426525: mov      dl, byte ptr [eax + esi + 0xf048]
//! 0x00426535: shr      eax, cl
//! 0x00426538: and      eax, 1
//! ```
//!
//! > **Ghidra 第二意见**（`FUN_004264a0` / `FUN_00426500`）独立给出同一结论：
//! > 守卫是 `if ((int)param_1 < 100)`，位地址是 `iVar1 + 0xf048 + (int)this`，
//! > `bit = param_1 & 0x80000007`，`param_2 != '\0'` 走 `|=`、否则走 `&= ~`；
//! > 读位函数 `index > 99` 时 `return 0`。与上面的 asm **逐句对应**。
//!
//! ## 写入点（谁决定这一位）
//!
//! | 写入点 | 取值 | 语义 |
//! |---|---|---|
//! | `0x00424FEC` | `0`（`0x424FD4` 预先压栈） | **说话人名/原始行**槽 → 恒小字体 |
//! | `0x00425087` | `byte [scene+0x25CE]` | **普通对白槽** → 跟随当前「大字体」标志 |
//! | `0x00428ACB` | `push ebp` | 选项/道具行（格式串 `0x4E3238` = `\c(4)%s\c(0)`）→ 调用方给定 |
//! | （无） | 未写 | 页尾空行分隔槽（`0x004250EC`）→ 保持旧位，但文本为空，不可见 |
//!
//! ## 读出点（这一位影响什么显示）
//!
//! `sub_425FA0`（Backlog 渲染器，逐行 → `CGMan::SetFont` + `ResetText`）：
//!
//! ```asm
//! 0x00425FF2: push     edi                             ; edi = 槽下标
//! 0x00425FF5: call     0x426500                        ; eax = 该槽的属性位
//! 0x00425FFA: mov      eax, dword ptr [esi + eax*4 + 0x25d0]   ; ★ 二选一字体
//! 0x00426005: call     dword ptr [0x4d307c]            ; CGMan::SetFont
//! ```
//!
//! `scene+0x25D0` / `scene+0x25D4` 是构造期用 `CreateFontA` 建好的**两个 HFONT**，
//! 只有**字高**不同（`0x004227D3` / `0x004227DF` 两处 `MulDiv` + `neg`）：
//!
//! - `+0x25D0`：`MulDiv(72, 96, 15)` = **20** → `CreateFontA(-20, …)` —— **小字**
//! - `+0x25D4`：`MulDiv(72, 96, 30)` = **40** → `CreateFontA(-40, …)` —— **大字**
//!
//! 两者的面部名 / 字符集 / 其余参数完全相同（`0x4E6DF8`、`0x4E23A8` = 黑体；
//! `0x86` = GB2312）。
//!
//! ⇒ **这一位是玩家可见的**：同一句对白进 Backlog 后，字号可能是 20px 也可能是
//! 40px。Rust 侧原先完全没有这个概念，本模块现在补上
//! （[`Backlog::large`] / [`Backlog::visible_lines_styled`]）。
//!
//! ### `+0x25CE`（当前「大字体」标志）由谁写
//!
//! `sub_427B50`（`\FontSize(` 的二级 handler，状态码 10）：
//!
//! ```asm
//! 0x00427B50: mov      eax, dword ptr [ecx + 0x214]   ; 指令第 1 个参数
//! 0x00427B56: test     eax, eax
//! 0x00427B58: setne    al
//! 0x00427B5B: mov      byte ptr [ecx + 0x25ce], al    ; ★ 只取「是否非 0」
//! ```
//!
//! ⇒ `\FontSize(n)` 的**字面数值被丢弃**，只用「`n != 0`」当布尔开关。
//! 这与 `docs/10-UI交互逻辑.md` §3.4「`\FontSize(n)` 是双端死参数」并不矛盾：
//! **字高**确实不由 `n` 决定（`n=1` 和 `n=99` 都是 40px），但「是否切到大字」
//! **是有效的**。另有三处直接写 `+0x25CE`：构造函数/复位（`0x4222F9`、
//! `0x42329B`、`0x42A487`）清 0，以及 `0x42A86A` 从 `[ebx+0x2449]` 复制。
//!
//! # 槽宽 516 B 的构成（回答「额外字段」）
//!
//! 槽步进 `0x204` = 516。每次写槽前，原版用 `rep stosd` 清 `0x80` 个 dword
//! = **512 B**（`0x00424FD2`、`0x00425060`、`0x0042510A`、`0x00428AAA`）：
//!
//! ```asm
//! 0x00424FCD: mov      ecx, 0x80          ; ★ 128 dword = 512 B
//! 0x00424FE1: rep stosd dword ptr es:[edi], eax
//! ```
//!
//! ⇒ **516 = 512 B 文本缓冲（`wsprintfA` 目标）+ 4 B 未初始化余量**。
//! 那 4 B **不是**字段，而是给无长度上限的 `wsprintfA` 留的溢出区
//! （原版缺陷，见 `DIF-S2-1b-011`）。Backlog **没有**其它 per-slot 字段；
//! 唯一附着在槽上的元数据就是上面那 1 bit。
//!
//! # [D] 与原版入场标志的一处已知差异
//!
//! 原版 `sub_425BA0` 入场时 `flags[1] = 0x40` 的条件是 `wrapped || write >= 17`，
//! 与「真的还能上翻」并不等价：未回绕 `write = 18` 时 `read = 0` 已到顶，
//! `↑` 仍亮着，试按一次（`sub_425970` 发现到顶）才置 `4` 禁用。
//! 本实现按能力派生（[`Backlog::can_prev`]），入场即禁用 —— 与玩家实测
//! 「到顶按钮未隐藏」的诉求一致，但不是逐帧复刻原版标志时序，标 [D]。
//! 另一个边缘：`write = 17` 时伪 C 算出 `read = write - 18 = -1`，
//! `sub_425FA0` 只显式处理 `>= 100`，原版实际显示什么未确认 [D]；
//! 本实现保留安全的 `0`（未回绕）/ `99`（已回绕），不把 `-1` 转成 `usize`。

use crate::adv_driver::PageSnapshot;


/// 原版环形缓冲槽位数（`100 * 516 B` @ `this+9916`）。
pub(crate) const RING: usize = 100;

/// Backlog 画面一次最多显示的行数（`sub_425BA0` `v12 = 17`）。
pub(crate) const VISIBLE_LINES: usize = 17;

/// 原版每槽的文本缓冲大小（`rep stosd` 清 `0x80` 个 dword = 512 B）。
///
/// 槽步进 `0x204`（516）比它多 4 B —— 那 4 B 是给无上限 `wsprintfA` 的溢出余量，
/// **不是字段**。见模块级文档「槽宽 516 B 的构成」。
pub(crate) const SLOT_TEXT_BYTES: usize = 512;

/// 说话人名字缓冲的**字节上限**（原版 `adv+0x341`，17 B，减 1 给 NUL ⇒ 名字最多 16 B）。
///
/// # 依据：17 B 是**逐个 dword + 末字节**搬出来的，不是猜的
///
/// ```asm
/// 0x0042A894 lea  edx, [ebp + 0x341]      ; 目的 = AdvScene + 0x341（名字串）
/// 0x0042A89C lea  ecx, [ebx + 0x1e9]      ; 源   = 状态记录 + 0x1E9
/// 0x0042A8A3 mov  eax, [ecx]              ; ┐
/// 0x0042A8AB mov  [edx], eax              ; │ 4 个 dword
/// 0x0042A8B3 mov  eax, [ecx + 4]          ; │
/// 0x0042A8B6 mov  [edx + 4], eax          ; │
/// 0x0042A8B9 mov  eax, [ecx + 8]          ; │
/// 0x0042A8BC mov  [edx + 8], eax          ; │
/// 0x0042A8BF mov  eax, [ecx + 0xc]        ; │
/// 0x0042A8C2 mov  [edx + 0xc], eax        ; ┘
/// 0x0042A8C8 mov  byte [edx + 0x10], cl   ; + 1 字节 = **17 B 定长**
/// ```
///
/// 同一根 17 B 在**查表侧**也是这个长度：`sub_4203F0` 里
/// `0x00420444 push 0x11`（表取串的长度参数）。
pub(crate) const NAME_BYTES: usize = 0x11 - 1;

/// Backlog 一行的字号档位（原版 `AdvScene+0x25D0` / `+0x25D4` 两个 HFONT）。
///
/// 原版只有两档，由每槽 1 bit 的属性（`AdvScene+0xF048`）选择：
///
/// | 档位 | HFONT 槽 | `CreateFontA` 字高 | 来源 |
/// |---|---|---:|---|
/// | [`FontSize::Small`] | `+0x25D0` | 20 px | `0x004227D3` `MulDiv(72,96,15)` |
/// | [`FontSize::Large`] | `+0x25D4` | 40 px | `0x004227DF` `MulDiv(72,96,30)` |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FontSize {
    /// 小字（`+0x25D0`，20 px）。说话人名、原始行、以及 `\FontSize(0)` 之后的普通行。
    #[default]
    Small,
    /// 大字（`+0x25D4`，40 px）。`\FontSize(n)` 且 `n != 0` 之后的普通行。
    Large,
}

impl FontSize {
    /// 原版读位 → 字体槽的映射（`0x00425FFA` 的 `[esi + eax*4 + 0x25D0]`）。
    #[inline]
    pub(crate) fn from_bit(bit: bool) -> Self {
        if bit {
            Self::Large
        } else {
            Self::Small
        }
    }

    /// 反向：本档位对应的 `AdvScene+0xF048` 位值。
    #[inline]
    pub(crate) fn bit(self) -> bool {
        matches!(self, Self::Large)
    }
}

/// ★ enhancement：**「这一行能不能回跳」的单一判据结论**（docs/123）。
///
/// 玩家在 Backlog 里悬停/点击/回车/确认弹窗/真正执行回跳，全部读这一个结论
/// （[`Backlog::rewind_gate`]）。只有 [`RewindGate::Allow`] 才会：
/// 红底 + `\c(4)` 选中色、悬停音、写 `hover_page`、允许键盘选中、弹确认框、
/// 真正执行 [`crate::adv_driver::AdvDriver::rewind_to`]。
///
/// 三条拒绝理由互斥、按顺序判：
///
/// 1. [`Self::NoSnapshot`]：这一行所属的页没有快照（读档恢复出来的 100 行历史
///    只有文本；或快照已被回绕淘汰）。
/// 2. [`Self::CurrentPage`]：命中的是**最新一条快照** = 画面上正在显示的那一页。
///    回跳过去画面不会变（`rewind_to` 重放到同一页 / `start_at_line` 停在同一行），
///    玩家会觉得「点了没反应」——所以它不是可回跳目标。
/// 3. [`Self::NoReplayBase`]：快照是旧页，但缺「场景 + 续播行」的回跳基准
///    （[`PageSnapshot::has_rewind_base`]）。这类快照只可能来自手工构造或
///    异常路径；放它进闸门会让玩家落到别的页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RewindGate {
    /// 可回跳：命中的页快照是旧页，并且带回跳基准。
    Allow,
    /// 没有页快照（读档恢复的历史行 / 快照已被回绕淘汰）。
    NoSnapshot,
    /// 命中的是当前正在显示的页（最新快照）。
    CurrentPage,
    /// 快照没有可用的回跳基准（缺场景或续播行）。
    NoReplayBase,
}

impl RewindGate {
    /// 这一行是不是可回跳目标。
    pub(crate) fn is_allowed(self) -> bool {
        matches!(self, Self::Allow)
    }

    /// 日志/测试用的人话原因（拒绝时打印，不许静默）。
    pub(crate) fn describe(self) -> &'static str {
        match self {
            Self::Allow => "可以回跳",
            Self::NoSnapshot => {
                "没有可用的页快照（读档恢复出来的历史行没有快照，或它所属的页已被回绕淘汰）"
            }
            Self::CurrentPage => {
                "这是当前正在显示的页（最新快照），回跳过去画面不会变"
            }
            Self::NoReplayBase => {
                "页快照没有可用的回跳基准（缺场景或续播行，不能保证落到那一页）"
            }
        }
    }
}

/// ADV 历史回顾 100 行环形缓冲。
///
/// 字段与原版对应关系：
///
/// | 本模块 | 原版 |
/// |---|---|
/// | `slots` | `this+0x26BC` 起 `100 × 516 B` |
/// | `large_bits` | `this+0xF048` 起 100 位（13 B） |
/// | `wrapped` | `this+0x26AC` |
/// | `write` | `this+0x26B0` |
/// | `read` | `this+0x26B4` |
#[derive(Debug, Clone)]
pub(crate) struct Backlog {
    slots: Vec<String>,
    /// 每槽 1 bit 的「大字体」属性（原版 `AdvScene+0xF048`）。
    ///
    /// `large_bits[i] == true` ⇔ 原版 `(*(u8*)(scene + 0xF048 + i/8) >> (i%8)) & 1 == 1`。
    ///
    /// 用 `Vec<bool>`（1 B/元素）而不是原版的位打包：外部行为完全等价，
    /// 而位运算在这里只是徒增出错面（对外不可观测）。
    large_bits: Vec<bool>,
    /// 当前「大字体」标志（原版 `AdvScene+0x25CE`，1 B）。
    ///
    /// 由 `\FontSize(n)` 的二级 handler `sub_427B50` 写入；每推入一条**普通对白**时
    /// 被**复制**进该槽的 `large_bits[write]`（原版 `0x00425087` 的
    /// `push byte [scene+0x25CE]`）。复位/构造函数清 0。
    current_large: bool,
    wrapped: bool,
    write: usize,
    read: usize,
    /// **累计推入过的行数**（单调递增，永不回退）。
    ///
    /// # 为什么需要（enhancement，非对齐原版）
    ///
    /// 回跳要回答两个问题：「这一行在整个历史里排第几」（用来把
    /// 单击的行映射到页快照）与「截断到这一行之后还剩几行」。
    /// 原版的 `write`/`read`/`wrapped` 只描述**环内下标**，
    /// 环回绕后下标会重复，无法区分「同一槽位的前后两圈」。
    ///
    /// 所以另存一个绝对序号：**最旧的一行**编号是
    /// `total_rows - len()`，下标 `idx` 的绝对序号由
    /// [`Backlog::ordinal_of_slot`] 换算。
    total_rows: u64,
    /// 与文本槽**并行**的页快照环（enhancement，非对齐原版）。
    ///
    /// # 容量与淘汰
    ///
    /// 与文本环同一个常量 [`RING`]（100），先进先出：第 101 页进来时
    /// 最旧那一页的快照被丢弃 —— 与文本槽回绕是同一个节奏。
    ///
    /// # 为什么是「一页一条」而不是「一行一条」
    ///
    /// 一页对白在文本环里占 **2..n 个槽**（名字行 + 正文行 + 页尾空槽），
    /// 而「回跳」的落点是**页**（脚本里的一屏），不是某一行。
    /// 所以快照按页存，单击某一行时先换算成「它属于哪一页」。
    ///
    /// # 为什么不用「与文本槽同下标的数组」
    ///
    /// 那样每页要占好几格、且页首行的槽位在回绕时会被后面页的正文行覆盖，
    /// 于是「这一格有没有快照」与「这一行是不是页首」两件事会纠缠在一起。
    /// 用一条独立队列，`row_ordinal` 把页和行对上，回绕/截断都不会错位。
    snapshots: std::collections::VecDeque<PageSnapshot>,
    /// 每个环槽属于**哪一段（页）** —— [`Backlog::page_seq`] 的编号。
    ///
    /// # 为什么另开一份，而不是从 `snapshots` 反推
    ///
    /// 「页」有两个用途、两套数据：
    ///
    /// | 用途 | 需要的标识 | 来源 |
    /// |---|---|---|
    /// | 回跳的落点 | 绝对序号 `row_ordinal` | [`Backlog::snapshots`] |
    /// | **画面上哪几行是同一段**（高亮/命中） | 只需「同页」这个等价关系 | 本数组 |
    ///
    /// 高亮与命中**不该依赖快照存在**：`push` / `push_line`（测试与选项行、
    /// 道具行走的路径）不存快照，但它们的行在画面上照样成段。
    /// 若拿 `snapshots` 当段的来源，这些行就会「没有段」⇒ 悬停上去不变色。
    ///
    /// # 下标与槽位一一对应
    ///
    /// 与 [`Backlog::slots`] **同下标**（环内槽号），回绕时一起被覆盖。
    slot_page: Vec<u32>,
    /// 下一段（页）的编号，**只增不减**（回绕也不复用）。
    ///
    /// 不复用是刻意的：段号一旦复用，「滚轮翻页后把高亮钉回同一段」
    /// 就会钉到另一段上（症状：刷一屏滚轮，高亮跳到别处）。
    page_seq: u32,
}

impl Default for Backlog {
    fn default() -> Self {
        Self::new()
    }
}

impl Backlog {
    pub(crate) const RING: usize = RING;

    /// 创建一个空的 100 槽环形缓冲。
    pub(crate) fn new() -> Self {
        Self {
            slots: vec![String::new(); Self::RING],
            large_bits: vec![false; Self::RING],
            slot_page: vec![0; Self::RING],
            page_seq: 0,
            current_large: false,
            wrapped: false,
            write: 0,
            read: 0,
            total_rows: 0,
            snapshots: std::collections::VecDeque::with_capacity(Self::RING),
        }
    }

    /// 从 `var1+9496` 的 history 区（[`fmt_save::SavedHistory`]，`docs/120`）
    /// 恢复整个 Backlog 环。
    ///
    /// # 原版依据
    ///
    /// `sub_42A670` L32540 `qmemcpy(this+9900, var1+9496, 0xC9AC)`：原版读档
    /// 把 100 槽环（`this+9916`、槽步进 516）、`wrapped/write/read`
    /// （`this+9900/9904/9908`）和 100 位大字位（`this+61512`）整块拷回场景对象。
    /// 这里就是那份数据的去处。
    ///
    /// # 恢复了什么
    ///
    /// * 100 个槽的文本（GBK → UTF-8；`\c(0)` / `\c(4)` 前缀与空槽原样保留）；
    /// * 每槽 1 bit 的大字体属性（`this+0xF048`，13 B）；
    /// * `wrapped` / `write` / `read`（`this+0x26AC / 0x26B0 / 0x26B4`）；
    /// * 当前大字体开关（`this+9678` ← `var1+9289`，`sub_42A670` L32482）。
    ///
    /// `read` 只是按存档原样放进来；真正打开 Backlog 时 [`Backlog::open`]
    /// 照 `sub_425BA0` 按 `write` 重算（存档里那个值不参与显示）。
    ///
    /// # 恢复不了的（enhancement，原版没有）
    ///
    /// * **页快照**（回跳用）：`var1` 的 history 区只有文本，没有变量表 / 页边界。
    ///   所以快照环清空、`total_rows` 重锚成 `len()`（恢复出来的行绝对序号
    ///   `0..len()`，最旧 = 0）。之后新推的页从 `row_ordinal = len()` 起编号，
    ///   回跳仍能落到它们；恢复出来的旧行没有快照 ⇒
    ///   `page_snapshot_at_or_before` 返回 `None` ⇒ 既有的
    ///   `open_rewind_dialog` 判据按「没有快照」拒绝回跳（不会错跳到别的页）。
    /// * **页段号**（`slot_page`，悬停/高亮分段用）：原版不存页号。按原版推页
    ///   格式「名字行 + 正文行 + 页尾空槽」重建：空槽（判据复用
    ///   [`super::rewind::blank_rows`]，只有 `\c(0)` / 空白也算空）结束一段，
    ///   下一槽起新段。恢复的段没有快照（见上），所以只影响高亮、不影响回跳。
    pub(crate) fn restore_saved(&mut self, saved: &fmt_save::SavedHistory, current_large: bool) {
        let mut slots = vec![String::new(); Self::RING];
        let mut large_bits = vec![false; Self::RING];
        for (i, slot) in slots.iter_mut().enumerate() {
            let raw = saved.slot(i);
            if !raw.is_empty() {
                *slot = fmt_font::gbk::decode_script_text(raw).0;
            }
            large_bits[i] = saved.is_large(i);
        }
        self.slots = slots;
        self.large_bits = large_bits;
        let declared_write = saved.write as usize;
        self.wrapped = saved.wrapped || declared_write >= Self::RING;
        self.write = declared_write % Self::RING;
        self.read = (saved.read as usize) % Self::RING;
        self.current_large = current_large;
        self.snapshots.clear();
        self.total_rows = self.len() as u64;
        self.slot_page = vec![0; Self::RING];
        let n = self.len();
        let blank = super::rewind::blank_rows(&self.slots);
        let mut seq: u32 = 0;
        let mut last_idx = 0usize;
        for chrono in 0..n {
            let idx = if self.wrapped {
                (self.write + chrono) % Self::RING
            } else {
                chrono
            };
            self.slot_page[idx] = seq;
            last_idx = idx;
            if blank[idx] {
                seq = seq.saturating_add(1);
            }
        }
        // 下一段（页）的编号：最后一行若不是空槽（没有页尾分隔），这一段的
        // 编号已经被用掉，必须再 +1；否则 seq 正好是下一个可用号。
        self.page_seq = if n > 0 && !blank[last_idx] {
            seq.saturating_add(1)
        } else {
            seq
        };
    }

    /// 缓冲是否为空（对应 `sub_425BA0`: `!wrapped && write == 0 && slots[0].is_empty()`）。
    pub(crate) fn is_empty(&self) -> bool {
        !self.wrapped && self.write == 0 && self.slots[0].is_empty()
    }

    /// 推入一整页对白（`sub_424F40` 的「一页读完、推进下一页」分支）：
    ///
    /// ```text
    /// [名字行（仅当有说话人且名字非空，恒小字体）]
    /// [正文第 1 行] … [正文第 n 行]
    /// [页尾空槽]
    /// ```
    ///
    /// # 机器码（`sub_424F40`，`0x00424F5B` 起）
    ///
    /// ```asm
    /// 0x00424F67 mov  dword ptr [ebp + 0x134], 4     ; 子状态 3 → 4（这一页读完）
    /// 0x00424F71 cmp  eax, 0x11 / jge 0x4250EC       ; 行号 ≥ 17 ⇒ 只写页尾空槽
    /// 0x00424F8F call 0x424490                       ; 取本页那一行文本
    /// 0x00424F9F mov  eax, [ebp + 0x2598]            ; ★ 门闩 1：说话人编号
    /// 0x00424FAD je   0x425034                       ;   == 0（旁白）⇒ 跳过名字槽
    /// 0x00424FB3 lea  esi, [ebp + 0x341]             ; ★ 名字串（17 B 缓冲）
    /// 0x00424FC5 je   0x425034                       ; ★ 门闩 2：strlen == 0 ⇒ 也跳过
    /// 0x00424FEC call 0x4264A0                       ; SetLargeBit(write, 0) —— 恒小字体
    /// 0x00424FFA push 0x4e3228                       ; 格式串 "\c(0)%s"（与正文同一个）
    /// 0x00425013 call wsprintfA
    /// 0x00425034 ...                                 ; 正文行循环
    /// 0x00425087 call 0x4264A0                       ; 正文行的字号位取 [scene+0x25CE]
    /// 0x004250EC ...                                 ; 页尾空槽（write++ 后清 512 B）
    /// ```
    ///
    /// ⇒ 名字**不是**名条（`(172,349)` 那张 `.t32`），而是环缓冲里**多推的一行小字**。
    /// 渲染侧因此一行都不用改：`sub_425FA0` 读槽时只看「文本 + 字号位」
    /// （`0x00426016` 读槽文本、`0x00425FF5` 读字号位）。
    ///
    /// # 名字为空 / 查不到时**不推**
    ///
    /// 两个门闩是「编号为 0」与「名字串为空」，**不是**「名字查不到就写占位」。
    /// 所以调用方传 `None`（没有 `\Speaker` / 编号查不到）时这里一行都不写 ——
    /// 绝不能落成 `#0` 之类的人造文本（那会把旁白写成一整页 `#0`）。
    ///
    /// # 名字按 GBK **字节**截断
    ///
    /// 原版名字槽是 17 B 定长缓冲（[`NAME_BYTES`]），`wsprintfA` 不做长度保护，
    /// 超过 16 B 的名字会溢出到槽外（原版缺陷，见 `DIF-S2-1b-011`）。
    /// 这里照抄「最多 16 **字节**」这个事实，但**不切半个汉字**：
    /// 第 16 字节若正好是双字节字符的前半，就退到 15 —— 否则会写出一个坏尾字节，
    /// 渲染成 `U+FFFD`。真实名表最长 12 B（「对立的作业员」6 字），碰不到上限。
    pub(crate) fn push_page(&mut self, name: Option<&str>, lines: &[String]) {
        self.push_page_inner(name, lines, None);
    }

    /// 推入一整页对白，**同时存一份页快照**（enhancement，非对齐原版）。
    ///
    /// 文本行为与 [`Backlog::push_page`] **一字不差**（同一个内层函数），
    /// 唯一区别是这一页在快照环里占一格。
    ///
    /// # 时机
    ///
    /// 调用点就是 `AdvScene::begin_page` —— 与文本推入**同一个时机**，
    /// 所以「第 N 行」与「第 M 页快照」永远来自同一次翻页，不会错配。
    ///
    /// # `snapshot.row_ordinal` 由谁填
    ///
    /// 调用方必须填 [`Backlog::next_row_ordinal`]（= 本页第一行的绝对序号）。
    /// 这里**不替调用方改**它：快照是「那一刻的画面」，篡改它的定位字段
    /// 就等于让「行 → 页」的映射与实际文本脱钩。
    pub(crate) fn push_page_snapshotted(
        &mut self,
        name: Option<&str>,
        lines: &[String],
        snapshot: PageSnapshot,
    ) {
        self.push_page_inner(name, lines, Some(snapshot));
    }

    fn push_page_inner(
        &mut self,
        name: Option<&str>,
        lines: &[String],
        snapshot: Option<PageSnapshot>,
    ) {
        // 与原版一致：整页没有正文时不进这条路径（原版 `0x00424F97 test al,al`
        // 取不到文本就 `je 0x4250EC`，只写页尾空槽；调用方在空页时本来也不会调）。
        if lines.is_empty() {
            return;
        }
        // 快照与文本**同一时机、同一页**：放在「确认这一页真有正文」之后，
        // 「先存快照、再发现是空页」那种半截状态就不存在。
        if let Some(snapshot) = snapshot {
            self.store_snapshot(snapshot);
        }
        if let Some(name) = name {
            let name = gbk_name_prefix(name, NAME_BYTES);
            if !name.is_empty() {
                // `0x00424FEC call 0x4264A0` 恒传 0 ⇒ 名字槽**永远小字体**，
                // 与 `\FontSize(1)` 之后的大字正文无关。
                self.push_line_styled(name, FontSize::Small);
            }
        }
        for line in lines {
            // 正文行的字号位取当前 `\FontSize`（`0x00425077 mov al,[ebp+0x25ce]`）。
            self.push_line(line);
        }
        // 原版在整页推完后会额外写一个空槽分隔各页对白（`0x004250EC` 区段）。
        //
        // 页尾空槽**仍记在本页的段号上**（`slot_page` 在 `page_seq += 1` 之前写）：
        // 空槽没有字，永远不会被高亮/命中，但它属于「上一页的尾巴」这件事
        // 让「段」在环里保持连续 —— 下一行才是新段的第一个槽。
        self.slot_page[self.write] = self.page_seq;
        self.slots[self.write].clear();
        self.advance_write();
        // ★ 这一页结束：后面的行属于新的一段。
        self.page_seq = self.page_seq.saturating_add(1);
    }

    /// 推入一整页对白行（**没有**说话人名字的一页）。
    ///
    /// 等价于 `push_page(None, lines)`，留给「旁白页」与只需正文的调用点/测试。
    pub(crate) fn push(&mut self, lines: &[String]) {
        self.push_page(None, lines);
    }

    /// 推入单行文本（`sub_424F40`：`wsprintfA(slot, "\\c(0)%s", text)` + `write` 前进与回绕）。
    /// 该槽的「大字体」位**继承当前标志**（原版 `0x00425087` 的
    /// `push byte [scene+0x25CE]` → `call 0x4264A0`）。要指定别的档位用
    /// [`Backlog::push_line_styled`]。
    pub(crate) fn push_line(&mut self, text: &str) {
        let size = self.current_size();
        self.push_line_styled(text, size);
    }

    /// 推入单行文本，并显式指定该槽的字号档位。
    ///
    /// 对应原版 `sub_424F40` 里三种不同的 `call 0x4264A0` 形态：
    ///
    /// - 说话人名 / 原始行 → [`FontSize::Small`]（`0x00424FEC`，恒 `push 0`）
    /// - 普通对白 → [`Backlog::current_size`]（`0x00425087`，`push [scene+0x25CE]`）
    /// - 选项 / 道具行 → 调用方给定（`0x00428ACB`，`push ebp`）
    ///
    /// # 前缀
    ///
    /// 本函数复刻的原版格式串只有一条：`0x004E3228` = `"\c(0)%s"`。
    /// 选项行另有 `0x004E3238` = `"\c(4)%s\c(0)"`（`0x00428B0A`），
    /// 它换的是**字色索引** `\c(4)`，与字号位无关，故不在这里区分。
    pub(crate) fn push_line_styled(&mut self, text: &str, size: FontSize) {
        self.slots[self.write] = if text.starts_with("\\c(") {
            text.to_owned()
        } else {
            format!("\\c(0){text}")
        };
        self.large_bits[self.write] = size.bit();
        // 这一槽归属当前段（`push_page_inner` 在整页推完后才把 `page_seq` +1）。
        self.slot_page[self.write] = self.page_seq;
        self.advance_write();
    }

    /// 当前「大字体」标志（原版 `AdvScene+0x25CE`）。
    ///
    /// 由 `\FontSize(n)` 的二级 handler `sub_427B50` 写入：`n != 0` ⇒ 大字。
    #[inline]
    pub(crate) fn current_size(&self) -> FontSize {
        FontSize::from_bit(self.current_large)
    }

    /// 设置当前「大字体」标志（`sub_427B50` `0x00427B58` 的 `setne al`）。
    ///
    /// **只取「是否非 0」**：原版把 `\FontSize(n)` 的 `n` 直接 `test`/`setne`，
    /// 数值本身被丢弃（见模块级文档）。
    pub(crate) fn set_font_size(&mut self, size_arg: i32) {
        self.current_large = size_arg != 0;
    }

    /// 直接设置当前「大字体」布尔开关（供上层已经算好布尔值时使用）。
    #[inline]
    pub(crate) fn set_large(&mut self, large: bool) {
        self.current_large = large;
    }

    /// 读取某槽的「大字体」属性（原版 `0x00426500`，返回 `0`/`1`）。
    ///
    /// 下标 `>= RING` 时返回 [`FontSize::Small`]，对应原版 `0x00426507` 的
    /// `cmp ecx, 0x64` 越界分支 → `xor eax, eax`（**返回 0，不是崩溃**）。
    #[inline]
    pub(crate) fn large(&self, idx: usize) -> FontSize {
        if idx >= Self::RING {
            return FontSize::Small;
        }
        FontSize::from_bit(self.large_bits[idx])
    }

    fn advance_write(&mut self) {
        self.write += 1;
        self.total_rows = self.total_rows.saturating_add(1);
        if self.write >= Self::RING {
            self.write = 0;
            self.wrapped = true;
        }
    }

    // ───────────────────── 回跳（enhancement，非对齐原版）的支撑接口 ─────────────────────

    /// 当前历史里有多少行（= 环内有效行数）。
    pub(crate) fn len(&self) -> usize {
        if self.wrapped {
            Self::RING
        } else {
            self.write
        }
    }

    /// **本页第一行**的绝对序号 —— 存快照时填进 [`PageSnapshot::row_ordinal`]。
    pub(crate) fn next_row_ordinal(&self) -> u64 {
        self.total_rows
    }

    /// 最旧那一行的绝对序号（空缓冲时等于 `total_rows`）。
    pub(crate) fn oldest_ordinal(&self) -> u64 {
        self.total_rows.saturating_sub(self.len() as u64)
    }

    /// 某个环内下标的**绝对序号**。
    ///
    /// 未回绕时下标即序号（起点 0）；回绕后最旧行在 `write`，所以
    /// `(idx + RING - write) % RING` 是它在当前窗口里的第几行。
    pub(crate) fn ordinal_of_slot(&self, idx: usize) -> Option<u64> {
        if idx >= Self::RING || self.is_empty() {
            return None;
        }
        let chrono = if self.wrapped {
            (idx + Self::RING - self.write) % Self::RING
        } else {
            if idx >= self.write {
                return None;
            }
            idx
        };
        Some(self.oldest_ordinal() + chrono as u64)
    }

    /// 第 `offset` 个**可见行**（0 = 游标所指那一行）的环内下标。
    ///
    /// 与 [`Backlog::visible_lines_styled`] 的遍历**同一套游标推进**，
    /// 保证「玩家看到第几行」与「点第几行回跳到哪」不会差一格。
    pub(crate) fn visible_slot_index(&self, offset: usize) -> Option<usize> {
        if self.is_empty() || offset >= VISIBLE_LINES {
            return None;
        }
        let idx = if self.wrapped {
            (self.read + offset) % Self::RING
        } else {
            self.read + offset
        };
        if idx >= Self::RING || idx == self.write {
            return None;
        }
        Some(idx)
    }

    /// 第 `offset` 个可见行的绝对序号。
    pub(crate) fn ordinal_of_visible_offset(&self, offset: usize) -> Option<u64> {
        self.ordinal_of_slot(self.visible_slot_index(offset)?)
    }

    /// 找到「包含这一行的那一页」的快照（`row_ordinal <= ordinal` 里最新的那条）。
    ///
    /// 返回 `None` = 这一页已经没有快照了（回绕淘汰 / 快照未存）。
    /// 调用方**必须**把 `None` 当成「不能回跳」处理，不能兜底到别的页 ——
    /// 那会让玩家点第 3 行却跳到第 1 页。
    pub(crate) fn page_snapshot_at_or_before(&self, ordinal: u64) -> Option<&PageSnapshot> {
        self.snapshot_index_at_or_before(ordinal)
            .map(|idx| &self.snapshots[idx])
    }

    /// 「包含这一行的页」在快照环里的下标（`row_ordinal <= ordinal` 的最后一条）。
    fn snapshot_index_at_or_before(&self, ordinal: u64) -> Option<usize> {
        self.snapshots
            .iter()
            .rposition(|snap| snap.row_ordinal <= ordinal)
    }

    /// ★ enhancement：**唯一**的「这一行能不能回跳」判据（docs/123）。
    ///
    /// `ordinal` 是行的绝对序号（[`Self::ordinal_of_visible_offset`]）。
    /// 输出 [`RewindGate`]；`hover_page`/`highlight`/`Click`/`Confirm`/
    /// `open_rewind_dialog`/`apply_rewind` 全部只认这里的结论。
    ///
    /// 判定顺序（互斥）：
    ///
    /// 1. `at_or_before(ordinal)` 没有快照 ⇒ [`RewindGate::NoSnapshot`]；
    /// 2. 命中的正是快照环里的**最新一条** ⇒ [`RewindGate::CurrentPage`]
    ///    （= 画面上正在显示的这一页，跳过去是原地不动）；
    /// 3. 快照缺回跳基准（[`PageSnapshot::has_rewind_base`]）⇒
    ///    [`RewindGate::NoReplayBase`]；
    /// 4. 否则 [`RewindGate::Allow`]。
    ///
    /// 「最新一条快照 = 当前页」在正常流程、回跳后、读档后都成立：
    /// 每次 `begin_page` 推入的正是刚显示的那一页；回跳把未来快照截掉，
    /// 落点那一页成为最新；读档后先没有快照（历史行全部 `NoSnapshot`），
    /// 推进一次才按「恢复页 → 新页」的顺序补进来。
    pub(crate) fn rewind_gate(&self, ordinal: u64) -> RewindGate {
        let Some(idx) = self.snapshot_index_at_or_before(ordinal) else {
            return RewindGate::NoSnapshot;
        };
        if idx + 1 == self.snapshots.len() {
            return RewindGate::CurrentPage;
        }
        if !self.snapshots[idx].has_rewind_base() {
            return RewindGate::NoReplayBase;
        }
        RewindGate::Allow
    }

    /// 存一份页快照，满 [`RING`] 页就丢最旧的一页（与文本槽回绕同一节奏）。
    fn store_snapshot(&mut self, snapshot: PageSnapshot) {
        while self.snapshots.len() >= Self::RING {
            self.snapshots.pop_front();
        }
        self.snapshots.push_back(snapshot);
    }

    /// 第 `offset` 个**可见行**属于哪一段（页）—— 段号来自 [`Backlog::slot_page`]。
    ///
    /// 与 [`Backlog::ordinal_of_visible_offset`] 同一套游标推进，
    /// 所以「画面上同一段」与「回跳到哪一页」看的是同一个窗口。
    pub(crate) fn page_of_visible_offset(&self, offset: usize) -> Option<u32> {
        let idx = self.visible_slot_index(offset)?;
        self.slot_page.get(idx).copied()
    }

    /// 可见窗口里切成几段：`(段号, 首项号, 尾项号)`，**已剔除空槽**。
    ///
    /// # 判据
    ///
    /// * 空槽（[`crate::modes::adv::rewind::blank_rows`] 为 `true` 的行）不算任何一段
    ///   —— 它们一个像素都没有，既不能悬停也不能点。
    /// * 相邻两项**同段号**才并成一段；段号只增不减且页在环里连续，
    ///   所以「同段号 ⇒ 同页」。
    ///
    /// # 为什么用 `&[bool]` 而不是自己再解析一遍 `\c(0)`
    ///
    /// 「有没有字」的解析只能有一处（[`rewind::blank_rows`](crate::modes::adv::rewind::blank_rows)），
    /// 否则「高亮算空、翻页算有字」这类分歧会以「按了键没反应」的形式出现。
    pub(crate) fn visible_segments(&self, blank: &[bool]) -> Vec<(u32, usize, usize)> {
        let mut out: Vec<(u32, usize, usize)> = Vec::new();
        for offset in 0..blank.len() {
            if blank[offset] {
                continue;
            }
            let Some(page) = self.page_of_visible_offset(offset) else {
                continue;
            };
            match out.last_mut() {
                Some((p, _, last)) if *p == page => *last = offset,
                _ => out.push((page, offset, offset)),
            }
        }
        out
    }

    /// 段号 → 该段在可见窗口里的 `(首项号, 尾项号)`（0 起、含两端）。
    pub(crate) fn segment_of_page(&self, blank: &[bool], page: u32) -> Option<(usize, usize)> {
        self.visible_segments(blank)
            .into_iter()
            .find(|(p, _, _)| *p == page)
            .map(|(_, first, last)| (first, last))
    }

    /// 当前快照环里还剩几条（测试/诊断用）。
    pub(crate) fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    /// 当前快照环里全部页快照（按页的先后顺序，测试/诊断用）。
    pub(crate) fn snapshots(&self) -> impl Iterator<Item = &PageSnapshot> {
        self.snapshots.iter()
    }

    /// 历史按**时间顺序**展开（最旧 → 最新），带每行的字号位。
    pub(crate) fn history(&self) -> Vec<(String, bool)> {
        let n = self.len();
        let mut out = Vec::with_capacity(n);
        for chrono in 0..n {
            let idx = if self.wrapped {
                (self.write + chrono) % Self::RING
            } else {
                chrono
            };
            out.push((self.slots[idx].clone(), self.large_bits[idx]));
        }
        out
    }

    /// 截断历史：**保留**最旧起 `keep` 行，其余全丢（enhancement）。
    ///
    /// # 语义（与回跳配套）
    ///
    /// 玩家单击第 `k` 行（0 起）⇒ 保留 `0..=k` 共 `k+1` 行，
    /// `k+1` 之后的行（也就是「那一句之后」）全部丢弃。
    /// 这正是维护者拍板的第二条「历史截断」。
    ///
    /// # 为什么要重新排布，而不是只挪 `write`
    ///
    /// 环回绕后「保留前 keep 行」在环里是**两段**（尾部 + 头部）。
    /// 只改 `write` 会让 `wrapped` 标志与真实行数脱钩（`wrapped == false`
    /// 但最旧行不在 0 号槽），之后 `prev()`/`next()`/渲染全都会错位。
    /// 所以这里按时间顺序把保留的行**重排进 0..keep**，把环恢复成
    /// 「未回绕」的标准形态。行数上限 100，搬运成本可忽略。
    ///
    /// # ★ 绝对序号必须重新锚定（修「回跳一次之后再回跳跳到别的页」）
    ///
    /// `total_rows` 是「**下一次推入**会拿到的绝对序号」，`oldest_ordinal()` 与
    /// `ordinal_of_slot()` 都由它 **倒推**（`oldest = total_rows - len`）。
    /// 截断把 **未来** 的行丢掉了（`len` 变小），却把 `total_rows` 留在
    /// 「曾经推过多少行」—— 回绕后截断就会让倒推出来的最旧序号**往后错**：
    ///
    /// ```text
    /// 60 页 × 2 行 = 120 行，环 100 ⇒ oldest=20；
    /// 回跳到 ordinal 110（keep = 110 - 20 + 1 = 91）之后：
    ///   真值：保留行仍是 absolute 20..110，下一行应是 111
    ///   错值：total_rows 还写 120 ⇒ oldest = 120 - 91 = 29
    ///         ⇒ 每一行报出来的序号都比真实值大 9
    ///         ⇒ page_snapshot_at_or_before 拿到更靠后的页快照
    ///         ⇒ 再回跳时落到别的页（玩家：「有的时候跳不回去」）
    /// ```
    ///
    /// 所以截断后把 `total_rows` 重新锚回 `oldest + keep`：保留行的绝对序号
    /// **一个都不变**（仍等于最旧序号 + 槽内时间序），但下一行从 `end` 续号；
    /// 快照环同时在 `retain(row_ordinal < end)` 里丢掉了未来页，新页从 `end`
    /// 开始编号不会与旧快照撞号。
    ///
    /// # ★ 段号 `slot_page` 必须跟着行一起搬（修「回跳之后高亮/命中串段」）
    ///
    /// `slots` / `large_bits` / `slot_page` 是**同下标的三份并行数组**。
    /// 回绕后行在环里是两段，重排时只搬前两份、把 `slot_page` 留在原下标上，
    /// 就等于给每一行重新贴了一张**别人家的段号**：
    ///
    /// * 回跳（`truncate_through`）之后段号不再随行 —— 相邻两行可能被认成
    ///   两段、同一页的行可能被拆到两个段号里；
    /// * 悬停/键盘高亮按「段号 → 第一段同号行」反查
    ///   （[`crate::modes::adv::AdvScene::backlog_highlight_rows`] 走
    ///   `backlog_segment_of`），于是高亮会落在**另一页**上或整个消失；
    /// * 滚轮钉回同一段（`restore_backlog_anchor`）也拿 `segment_of_page`
    ///   找落点，钉到的是错的行。
    ///
    /// 所以第三份数组与行**逐下标一起搬**；保留区之外的槽位清成 0（它们
    /// 不会被 `visible_slot_index` 交出来，清掉只是让诊断值确定）。
    /// `page_seq` 不回退：段号是「本局唯一」的内容身份，回退会让新页复用旧号。
    ///
    /// 返回实际保留的行数。
    pub(crate) fn truncate_through(&mut self, keep: usize) -> usize {
        let oldest = self.oldest_ordinal();
        let all = self.history();
        let keep = keep.min(all.len());
        // `slot_page` 与 `history()` 同一套时间顺序遍历（最旧 → 最新）。
        let pages: Vec<u32> = (0..all.len())
            .map(|chrono| {
                let idx = if self.wrapped {
                    (self.write + chrono) % Self::RING
                } else {
                    chrono
                };
                self.slot_page[idx]
            })
            .collect();
        for i in 0..keep {
            self.slots[i] = all[i].0.clone();
            self.large_bits[i] = all[i].1;
            self.slot_page[i] = pages[i];
        }
        for i in keep..Self::RING {
            self.slots[i].clear();
            self.large_bits[i] = false;
            self.slot_page[i] = 0;
        }
        self.write = keep % Self::RING;
        self.wrapped = keep >= Self::RING;
        if self.wrapped {
            self.write = 0;
        }
        self.read = 0;
        // 快照环同步截断：只保留「页首行仍在这段历史里」的页。
        // 上界是**保留区间的末端**（绝对序号），超过它的页整页都已被丢弃。
        let end = oldest + keep as u64;
        self.snapshots.retain(|snap| snap.row_ordinal < end);
        // ★ 保留行的绝对序号 = oldest + i（i = 重排后的槽下标）。
        // `total_rows` 是「下一行的序号」= end；不重锚会让 oldest_ordinal()
        // 倒推成 total_rows - len，整段保留行的序号全部漂移。
        self.total_rows = end;
        keep
    }

    /// 打开 Backlog 并定位初始 `read` 游标（`sub_425BA0`）。
    ///
    /// 若缓冲为空则返回 `false`；否则计算起始阅读行并返回 `true`：
    /// - `wrapped == false` 且 `write < 18`：`read = 0`
    /// - `write >= 18`：`read = write - 18`
    /// - `wrapped == true` 且 `write < 18`：`read = (write + 82) % 100`
    ///   （统一等价于 `(write + RING - 18) % RING`）
    pub(crate) fn open(&mut self) -> bool {
        if self.is_empty() {
            return false;
        }
        self.read = if self.wrapped {
            (self.write + Self::RING - 18) % Self::RING
        } else {
            self.write.saturating_sub(18)
        };
        true
    }

    /// 上翻的候选游标；`None` = 已到顶（`sub_425970` 会把 `flags[1]` 置 `4`）。
    ///
    /// 纯计算、不改状态：[`Self::prev`] 与 [`Self::can_prev`] 共用这一份，
    /// 保证「按钮禁用判据」与「真的翻不动」永远同源，不会各写一份漂移。
    fn prev_candidate(&self) -> Option<usize> {
        let cand = if self.read == 0 {
            if self.wrapped {
                Self::RING - 1
            } else {
                return None;
            }
        } else {
            self.read - 1
        };
        if self.wrapped && cand == self.write {
            return None;
        }
        Some(cand)
    }

    /// 下翻的候选游标；`None` = 已到底（`sub_425A70` 会把 `flags[2]` 置 `4`，
    /// 且**再触发一次**下翻会退出 Backlog，见场景层的 next-or-close）。
    fn next_candidate(&self) -> Option<usize> {
        let cand = (self.read + 1) % Self::RING;
        if cand == self.write {
            return None;
        }
        if self.wrapped {
            if self.write == (cand + VISIBLE_LINES) % Self::RING {
                return None;
            }
        } else if self.write <= cand + VISIBLE_LINES {
            return None;
        }
        Some(cand)
    }

    /// 还能不能上翻（C 组 `↑` 是否禁用；原版 `flags[1] == 4` 时显 `b` 图且禁点）。
    ///
    /// 只读谓词：按钮状态每帧重算，拿 `prev()` 试探会每帧翻一行。
    /// 与 `prev()` 共用 `prev_candidate`，判据不会漂移（另有
    /// `can_prev_next_agree_with_real_moves` 逐步钉住）。
    pub(crate) fn can_prev(&self) -> bool {
        !self.is_empty() && self.prev_candidate().is_some()
    }

    /// 还能不能下翻（C 组 `↓` 是否禁用；原版 `flags[2] == 4` 时显 `b` 图且禁点）。
    ///
    /// 进入 Backlog 时游标停在最新端 ⇒ 一进来 `↓` 就是灰的。
    /// 与 `next()` 共用 `next_candidate`，只读、不动游标。
    pub(crate) fn can_next(&self) -> bool {
        !self.is_empty() && self.next_candidate().is_some()
    }

    /// 向上翻一行（`sub_425970`，PageUp）。
    ///
    /// 移动成功返回 `true`；已在最旧边界（`0` 或 `(write + 1) % 100` / `write`）时保持不动并返回 `false`。
    pub(crate) fn prev(&mut self) -> bool {
        match self.prev_candidate() {
            Some(cand) => {
                self.read = cand;
                true
            }
            None => false,
        }
    }

    /// 向下翻一行（`sub_425A70`，PageDown）。
    ///
    /// 移动成功返回 `true`；到达 `write` 或 `read + 17` 底部边界时保持不动并返回 `false`。
    /// 注意原版 `sub_425A70` 在到底**再被触发**时还会 `sub_425DA0` 退出 Backlog；
    /// 那是场景层语义（按钮到边已禁用、点不到，只有滚轮/按键能触发），不在本函数里。
    pub(crate) fn next(&mut self) -> bool {
        match self.next_candidate() {
            Some(cand) => {
                self.read = cand;
                true
            }
            None => false,
        }
    }

    /// 从当前 `read` 游标起取最多 17 行，用于 Backlog 画面渲染。
    pub(crate) fn visible_lines(&self) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(VISIBLE_LINES);
        for offset in 0..VISIBLE_LINES {
            let idx = if self.wrapped {
                (self.read + offset) % Self::RING
            } else {
                let i = self.read + offset;
                if i >= Self::RING {
                    break;
                }
                i
            };
            if idx == self.write {
                break;
            }
            out.push(self.slots[idx].clone());
        }
        out
    }

    /// 从当前 `read` 游标起取最多 17 行，**并带出每行的字号档位**。
    ///
    /// 这是 [`Backlog::visible_lines`] 的带样式版本，对应原版 Backlog 渲染器
    /// `sub_425FA0` 的逐行循环 —— 它每行都要先 `call 0x426500` 读该槽的
    /// `AdvScene+0xF048` 位，再 `mov eax, [esi + eax*4 + 0x25D0]` 选 HFONT：
    ///
    /// ```asm
    /// 0x00425FF2: push     edi                             ; 槽下标
    /// 0x00425FF5: call     0x426500                        ; eax = 属性位
    /// 0x00425FFA: mov      eax, dword ptr [esi + eax*4 + 0x25d0]
    /// 0x00426005: call     dword ptr [0x4d307c]            ; CGMan::SetFont
    /// ```
    ///
    /// **行数与 [`Backlog::visible_lines`] 必须完全一致**（同一套游标遍历），
    /// 否则上游按 `zip` 配对会错位。
    pub(crate) fn visible_lines_styled(&self) -> Vec<(String, FontSize)> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(VISIBLE_LINES);
        for offset in 0..VISIBLE_LINES {
            let idx = if self.wrapped {
                (self.read + offset) % Self::RING
            } else {
                let i = self.read + offset;
                if i >= Self::RING {
                    break;
                }
                i
            };
            if idx == self.write {
                break;
            }
            out.push((self.slots[idx].clone(), self.large(idx)));
        }
        out
    }

    /// 当前读写游标与回绕标志（供测试与调试观测）。
    pub(crate) fn cursors(&self) -> (usize, usize, bool) {
        (self.write, self.read, self.wrapped)
    }
}

/// 按**原版代码页字节数**截断名字，**保证不切半个双字节字符**。
///
/// # 为什么按字节而不是按字数
///
/// 原版名字槽是 17 B 定长缓冲（[`NAME_BYTES`] = 16 B 内容 + NUL），
/// 长度限制的单位是**字节**：`sub_4203F0` 取表时 `0x00420444 push 0x11`
/// 传的就是字节数，`0x0042A894` 那段 17 B 拷贝同样是字节。
/// 按**字符数**截在纯汉字名字上就会溢出：16 个汉字 = 32 GBK 字节，
/// 而缓冲只有 17 B（16 B 内容 + NUL）—— 这正是原版那个「溢出到下一槽」
/// 缺陷（`DIF-S2-1b-011`）的来源之一。
///
/// # 为什么不用「先编码成 GBK 再按 16 字节硬切」
///
/// 硬切在双字节字符中间时会留下一个**孤立前导字节**，解码回来是 `U+FFFD`
/// （玩家看到的是一格乱码方块）。这里的做法是「逐字符累加宽度，
/// 放不下就整体跳过该字符」—— 结果等价于「最多 16 字节」，
/// 但边界永远落在字符上。
///
/// # 宽度从哪来
///
/// [`codepage::CodePage::byte_width`]：CP936 下 ASCII 1 B、其余 2 B；
/// CP932 下由 `encoding_rs` 实际编码长度决定。**没有第二套硬编码表** ——
/// 行宽计数（`adv_text`）用的也是同一个函数，两处口径不会漂移。
pub(crate) fn gbk_name_prefix(text: &str, max_bytes: usize) -> &str {
    let cp = codepage::get();
    let mut used = 0usize;
    for (idx, ch) in text.char_indices() {
        let width = cp.byte_width(ch);
        if used + width > max_bytes {
            return &text[..idx];
        }
        used += width;
    }
    text
}

// ─────────────────────── 单击命中的行号（enhancement，非对齐原版） ───────────────────────

/// `BS_WIN`（`pabwin.t32`）的矩形：`x=61 y=7 w=523 h=454`（`docs/11` §6.2）。
///
/// 文字的**绝对右上限**（`61 + 523 = 584`）：Backlog 的 17 行文本对象只给了
/// 起点 x（`0x00422E56 push 0x5C`），而窗口的裁剪边在这里 —— 所以任何一行
/// 的命中矩形都不会越过它（见 [`row_at`]）。
pub(crate) const BS_WIN_RIGHT: f32 = 584.0;

/// `BS_WIN` 的另外三条边（同一张 `pabwin.t32` 的头：`x=61 y=7 w=523 h=454`）。
///
/// 红底矩形要夹在这四条边里 —— 它画的是**窗内的底衬**，越出窗就等于
/// 画到了按钮栏/立绘上（`docs/103` §10）。
pub(crate) const BS_WIN_LEFT: i32 = 61;
pub(crate) const BS_WIN_TOP: i32 = 7;
pub(crate) const BS_WIN_BOTTOM: i32 = 461;

// ─────────────── 每段一条红底（程序化圆角矩形，enhancement） ───────────────

/// ★ **红底的宽度是固定常量，绝不按文字拟合**。
///
/// 维护者（2026-12-14）：
///
/// > 「这个**框框为什么要限定大小**啊，**全都用同一种大小**，然后**圆角**不就行了」
///
/// 旧实现把「整段」的文字并集 + 内边距拼成一块**宽窄随文字变**的大矩形，
/// 而且拼的时候切的是 `pasel.t32` 的像素 ⇒ 两端**按 25 px 高设计的圆角/
/// 竖向高光**被纵向平铺，左端拉出一根竖直「杆」，远看像拖拽手柄。
/// 现在的口径（维护者 2026-12-15 定稿，方案 B）：
/// **整段恰好一条圆角条 —— 宽度恒定、高度随段变**（[`segment_bar_rects`]）。
///
/// 宽度取 **Backlog 文字列的整列宽**：
///
/// * 左缘 [`BAR_X`]：文字列起点（`DialogueLayout::BACKLOG.x = 92`，
///   机器码 `0x00422E56 push 0x5C`）再内缩 4 px，让左帽的抗锯齿圆角
///   不被字的墨迹压住；
/// * 右缘 [`BAR_RIGHT`]：见该常量的注释（**避让 C 组按钮**，不是排版常数）。
///
/// 等宽的收益：长台词不会被「按文字拟合」的红底截断，同一页里所有红底
/// 左右对齐，看起来就是「全都用同一种大小」。
pub(crate) const BAR_X: i32 = 88;

/// 红底右缘：**避让 C 组按钮**。
///
/// C 组（`↰`/`↓`/`↑`）是竖排一列，实测矩形全是 `x = 566..588`
/// （`pabtn21` y=412、`pabtn22` y=370、`pabtn23` y=342，见
/// [`crate::modes::adv::ui_buttons`] 的几何表）。若把红底右缘顶到
/// `BS_WIN` 的右边 584，第 12–15 行的红底会**横穿** `↑`/`↓` 两个按钮。
///
/// ⚠ 560 是**避让值，不是排版常数**：`566 - 6` 只是为了留一条干净的缝，
/// 别把它当「文字列右边界」去引用（文字列的真右界仍是
/// [`BS_WIN_RIGHT`] 584，那是 `pabwin.t32` 的窗口内沿）。
pub(crate) const BAR_RIGHT: i32 = 560;

/// 所有红底共用的宽度（px）—— **唯一的定义点**。
///
/// 等宽是维护者要求「全都用同一种大小」；任何一处再出现「按文字拟合」
/// 都会让 [`segment_bar_rects`] 输出的 `w` 不再恒等，测试立刻红。
pub(crate) const BAR_W: u32 = (BAR_RIGHT - BAR_X) as u32;

/// 红底矩形（屏坐标，左上角 + 尺寸），单位整数像素（贴图必须整数尺寸）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl BarRect {
    /// 右边界（开区间）
    pub(crate) fn right(&self) -> i32 {
        self.x + self.w as i32
    }
    /// 下边界（开区间）
    pub(crate) fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }
}

/// 第 `row` 个画布行**行盒**该垫的那条几何 —— 单个行槽，高度恒为行槽高。
///
/// # 几何：一行一槽
///
/// | 量 | 值 | 来源 |
/// |---|---|---|
/// | `x` | [`BAR_X`] 88 | 文字列起点 92 内缩 4 |
/// | `y` | `y0 + 24 * row` | [`crate::adv_driver::DialogueLayout::BACKLOG`] |
/// | `w` | [`BAR_W`] 472 | **固定常量**（[`BAR_RIGHT`] − [`BAR_X`]） |
/// | `h` | `line_height` 24 | 行槽高 |
///
/// ★ 这只是**行盒**，不是最终红底：一条段红底的高度是「该段有字行数 × 24」，
/// 由 [`segment_bar_rects`] 以**本函数的首行行盒**为上缘锚点、再把高度
/// 撑到整段（见该函数）。
///
/// 越出 `BS_WIN` 时按窗边夹一次（正常情况下恒不越界：`x ∈ 88..560`
/// 落在 61..584，`y ∈ 36..444` 落在 7..461）。
pub(crate) fn bar_rect_for_row(
    row: usize,
    layout: crate::adv_driver::DialogueLayout,
) -> Option<BarRect> {
    let line_h = layout.line_height as i32;
    if line_h == 0 {
        return None;
    }
    let y = layout.y0 as i32 + line_h * row as i32;
    // 等宽只来自 [`BAR_W`] 这一个常量；越出 `BS_WIN` 时按窗边收窄（编译期已知
    // 恒不触发 —— 88..560 / 36..444 都在 61..584 / 7..461 内，留着是为了
    // 「红底绝不画到窗框外」这条不变式）。
    let x = BAR_X.max(BS_WIN_LEFT);
    let right = BAR_RIGHT.min(BS_WIN_RIGHT as i32).max(x);
    let w = (right - x).min(BAR_W as i32);
    let y1 = y.max(BS_WIN_TOP);
    let y2 = (y + line_h).min(BS_WIN_BOTTOM);
    if w <= 0 || y2 <= y1 {
        return None;
    }
    Some(BarRect {
        x,
        y: y1,
        w: w as u32,
        h: (y2 - y1) as u32,
    })
}

/// 「当前高亮的一个段」该垫的红底：**整段恰好一条**，宽度恒定、高度随段变。
///
/// # 定稿口径（维护者 2026-12-15，方案 B）
///
/// > 「**整段一个圆角条**」
///
/// | 量 | 值 | 说明 |
/// |---|---|---|
/// | 条数 | **1**（`rows` 里所有有字的行并成一条） | 不是每行一条 |
/// | `x` | [`BAR_X`] 88 | 恒定 |
/// | `w` | [`BAR_W`] 472 | **宽度恒定、不随文字变** |
/// | `y` | 该段**第一个有字行**的行盒上缘 | 36 + 24·first |
/// | `h` | 有字行数 × 行槽高 24 | `h = 24`（1 行）、`72`（3 行）… |
///
/// 所以同一页里两条不同段的红底**宽度一定相同、高度按各自的字行数变**
/// ——「全都用同一种大小」指的是**宽度**，高度属于段本身。
///
/// # 空槽怎么排除（本轮关键）
///
/// 环缓冲里每一页都是 `[名字行][正文…][页尾空槽]`，空槽的 `span` 退化成
/// `(92, 92)` ⇒ `x2 > x1` 不成立，**既不算上缘锚点、也不计入高度**。
/// 若把空槽算进高度，一条 2 行段就会多撑 24 px（红底比字长出小半截）。
///
/// 段内**没有**内部空行（[`crate::modes::adv::Backlog::visible_segments`]
/// 就是以空槽为界切段的，段内每个槽项都非空），所以「有字行数」恒等于
/// 「首字行..末字行」的跨度；这里仍按**跨度**算高度，万一将来段内出现
/// 空行，也不会出现「红底把最后一个有字行漏在外面」：
///
/// ```text
/// h = (last_text_row + 1 - first_text_row) * 24
/// ```
///
/// 段内全有字时它就等于 `有字行数 * 24`。
///
/// # 其余不变式
///
/// * `spans[row]` 越界（可见行比 `line_cap` 少）⇒ 那一行没有字；
/// * 整段没有一行有字 ⇒ **一条都不画**（返回空 `Vec`）；
/// * 红底一律夹进 `BS_WIN`（下缘 `BS_WIN_BOTTOM` 截断，绝不画到窗框外）；
/// * 没有悬停、也没有键盘选中时
///   [`crate::modes::adv::AdvScene::backlog_highlight_rows`] 返回 `None`，
///   调用方根本不会调到这里（维护者：「这个光标**应该是不存在**才对」）。
pub(crate) fn segment_bar_rects(
    rows: core::ops::Range<usize>,
    spans: &[(f32, f32)],
    layout: crate::adv_driver::DialogueLayout,
) -> Vec<BarRect> {
    let line_h = layout.line_height as i32;
    if line_h <= 0 {
        return Vec::new();
    }
    // ① 找出这一段里「第一个有字行」与「最后一个有字行」。
    //    空槽（`x2 == x1`）/ 越界行 / 纯转义行都不算有字。
    let mut first_text: Option<usize> = None;
    let mut last_text: Option<usize> = None;
    for row in rows {
        let Some(&(x1, x2)) = spans.get(row) else {
            continue;
        };
        if !(x2 > x1) {
            continue;
        }
        if first_text.is_none() {
            first_text = Some(row);
        }
        last_text = Some(row);
    }
    let (Some(first_text), Some(last_text)) = (first_text, last_text) else {
        return Vec::new();
    };

    // ② 上缘锚点 = 首字行的行盒（复用 [`bar_rect_for_row`]：`y`/`x`/`w` 同源）。
    let Some(head) = bar_rect_for_row(first_text, layout) else {
        return Vec::new();
    };
    // ③ 高度 = 有字行的跨度 × 行槽高（不含页尾空槽），再夹进 BS_WIN。
    let text_rows = (last_text - first_text + 1) as i32;
    let y2 = (head.y + line_h * text_rows).min(BS_WIN_BOTTOM);
    if y2 <= head.y {
        return Vec::new();
    }
    vec![BarRect {
        x: head.x,
        y: head.y,
        w: head.w,
        h: (y2 - head.y) as u32,
    }]
}

/// 圆角半径（px）—— ★ **审美选择，不是逆向常数**。
///
/// 原版**没有** Backlog 高亮这回事（整套红底是 enhancement，见 `docs/103`），
/// 所以没有任何 `.t32` 头 / `.rat` 关键帧能给出这个数。取 6 的理由：
///
/// * 行槽高 24 ⇒ 半径 = 高的 **1/4** 时四角合拢成一枚「胶囊」，再大就成椭圆
///   （段高 72 时半径仍取 6：两端是圆角，中段照旧拉直，不是「两个小圆」）；
/// * 640×480 的 1:1 舞台上 6 px 就是 6 个物理像素，弧线肉眼可见但不抢戏；
/// * 半径 6 的圆角条只有 `1 + 2*6 = 13` 次 `solid`，**与高度无关**
///   —— 一段一条 ⇒ 通常 13 次/帧（逐行画满 3 行段是 72 次）。
pub(crate) const BAR_RADIUS: i32 = 6;

/// 红底填充色 `[R, G, B, A]`。
///
/// ★ **颜色来自资源实测，形状不来自资源**：`(152, 43, 23, 217)` 是
/// `pasel.t32`（`ADV.SEL_BAR2`，375×25）解码后**纯色区**（源
/// `x ∈ [250, 350)`、`y = 12` 一带）的实测众数（±1~2 抖动），
/// 见 `docs/103` §10 的探针表。
///
/// 只借它的颜色，**不再切它的像素**：那张图的左端是个「禁止」图标
/// （圆圈 + 斜杠）、右端是斜切尖角（`docs/103` §10.4），九宫格怎么切
/// 都切不出圆角条 —— 维护者要的「圆角」只能程序化画（[`bar_runs`]）。
/// 颜色保留原版地道值，不是拍脑袋挑的红。
pub(crate) const BAR_FILL_RGBA: [u8; 4] = [152, 43, 23, 217];

/// 一条实心色带 = **一次 `SpriteDraw::solid`**（屏坐标 + 尺寸）。
///
/// 圆角条由若干条带拼成：中间一整块（1 次）+ 上下各 `BAR_RADIUS` 行
/// （每行 1 次），见 [`bar_runs`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarRun {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// 圆角第 `dy` 行（`0` = 该端最外一行）的**整数内缩量**（每条边）。
///
/// 圆方程 `inset = r - sqrt(r² - (r - dy)²)`：`dy = 0` ⇒ 内缩 `r`
/// （最外一行只剩中间那段），`dy → r` ⇒ 内缩 → 0。
/// 用 `ceil` 而不是截断/四舍五入：取整后弧线**只往里收**，
/// 绝不会有一行「比圆弧还宽」而把四角顶出去；也不引入浮点抗锯齿
/// （测试与真机都在整数像素上对账）。
fn radius_inset(dy: i32, r: i32) -> i32 {
    if r <= 0 || dy < 0 || dy >= r {
        return 0;
    }
    let d = (r - dy) as f64;
    let rr = (r * r) as f64;
    let inset = r as f64 - (rr - d * d).max(0.0).sqrt();
    (inset.ceil() as i32).clamp(0, r)
}

/// 把一条红底矩形拆成**程序化圆角矩形**的若干条实心色带。
///
/// # 形状：中间一整块 + 上下各 `radius` 行
///
/// ```text
/// y ∈ [r, h-r)         → 1 次 solid，整宽 w        （占总高 h-2r：72 高时 60）
/// y ∈ [0, r)           → 每行 1 次，宽 w-2*inset(y)
/// y ∈ [h-r, h)         → 同上，按镜像 y' = h-1-y 取内缩
/// ```
///
/// ⇒ 一条红底 **`1 + 2*radius = 13` 次** `solid`（半径 6）。
/// ★ **次数与高度无关**：一段一条 ⇒ 无论段是 1 行（24）还是 3 行（72），
/// 都是 13 次；逐行画满 3 行段则是 72 次。
/// 中段一整块之后只剩 `2*radius = 12` 次，且视觉上完全等价
/// （中段本来就没有内缩）。
///
/// # 退化情形（都是「绝不画到矩形外」）
///
/// * `h == 0` / `w == 0` ⇒ 空；
/// * `radius` 先夹到 `h/2`、`w/2`（窄条/矮条不会算出负宽）；
/// * 夹完 `radius == 0` ⇒ 退化成**一个**整块。
///
/// 每条带都夹在 `rect` 内：`x ≥ rect.x`、`x+w ≤ rect.right()`、
/// `y ≥ rect.y`、`y+h ≤ rect.bottom()`。
pub(crate) fn bar_runs(rect: BarRect) -> Vec<BarRun> {
    let mut out = Vec::new();
    let w = rect.w as i32;
    let h = rect.h as i32;
    if w <= 0 || h <= 0 {
        return out;
    }
    let r = BAR_RADIUS.min(h / 2).min(w / 2);
    if r <= 0 {
        out.push(BarRun {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        });
        return out;
    }

    // ① 中间一整块（唯一一次「整宽」调用）。
    let mid_h = h - 2 * r;
    if mid_h > 0 {
        out.push(BarRun {
            x: rect.x,
            y: rect.y + r,
            w: rect.w,
            h: mid_h as u32,
        });
    }

    // ② 上下两端：逐行内缩（镜像同一条公式 ⇒ 上下四角对称）。
    for dy in 0..r {
        let inset = radius_inset(dy, r);
        let row_w = w - 2 * inset;
        if row_w <= 0 {
            continue;
        }
        let row_x = rect.x + inset;
        out.push(BarRun {
            x: row_x,
            y: rect.y + dy,
            w: row_w as u32,
            h: 1,
        });
        out.push(BarRun {
            x: row_x,
            y: rect.y + h - 1 - dy,
            w: row_w as u32,
            h: 1,
        });
    }
    out
}

/// 一条红底 → **全是 `SpriteDraw::solid`** 的精灵列表（无任何贴图句柄）。
///
/// # 为什么彻底不用 `pasel.t32` 了
///
/// 上一轮把它的真实像素按生产映射离线叠出来看过（`_tmp/fix-redbar-shape/
/// preview_real.png`）：左端是「禁止」图标、右端是斜切尖角，**它根本不是
/// 圆角条**。维护者要的是「全都用同一种大小，然后圆角」，所以形状改由
/// [`bar_runs`] 程序化画，`pasel.t32` 只留下它的**颜色**（[`BAR_FILL_RGBA`]）。
///
/// ⚠ 选项框（[`crate::modes::adv::choice`]）里 `SEL_BAR2` 仍然用那张贴图 ——
/// 那是**原版行为**（`0x42803B` `OpenGObj(...,0)`），与 Backlog 这条
/// enhancement 路径无关，不许一起删。
pub(crate) fn bar_sprites(rect: BarRect) -> Vec<rt_gfx::SpriteDraw> {
    bar_runs(rect)
        .into_iter()
        .map(|run| {
            rt_gfx::SpriteDraw::solid(
                run.x as f32,
                run.y as f32,
                (run.w as f32, run.h as f32),
                BAR_FILL_RGBA,
            )
        })
        .collect()
}

/// 把一次鼠标单击的 640×480 设计坐标换算成 Backlog 的**可见行号**（0 起）。
///
/// # 版式来源（不是另写一份常量）
///
/// 直接读 [`crate::adv_driver::DialogueLayout::BACKLOG`]：`x = 92`、`y0 = 36`、
/// `line_height = 24`、`line_cap = 17`。这些值本身由
/// `backlog_layout_matches_machine_code` 钉住（`0x00422E4B` / `0x00422E56`），
/// 所以命中测试与真实绘制**共用同一组数**，不会「画在 36、点在 40」。
///
/// # ★ 2026-12-14 维护者：「可点击空间太多了」—— 命中范围改成**字的范围**
///
/// 旧实现的行盒是**整行宽条** `x ∈ [92, 584)`，而 Backlog 的 C 组按钮
/// （`pabtn22` `↑` / `pabtn23` `↓`，实测矩形 `x=566`、`y=342/370`）就落在这条
/// 带子里 —— 玩家点「↑」被判成「点了第 12 行，准备跳转」。维护者的原话：
/// 「我点击就旁边的两个按钮，结果都判断跳转了」。
///
/// 所以 `spans[row] = (x1, x2)` 由**调用方按真实排版量出来**（[`crate::adv_text::body_row_spans`]，
/// 与绘制**同一套** `advance` 累加），本函数只做两件事：
///
/// 1. 纵向：落在哪一行的行盒里（`[y0 + 24k, y0 + 24k + 24)`）
/// 2. 横向：`x` 是否落在**这一行的字**里 —— 左闭右开 `[x1, x2)`
///
/// # 边界
///
/// * 字与字**中间**仍然可点（矩形连续，不按字形逐个挖洞）—— 维护者：
///   「字和字中间也是可以点的」。
/// * 行尾右侧的空白（`x >= x2`）**不算**这一行 —— 这是「可点击空间太多」的修法。
/// * 空行（`x1 == x2`，页尾空槽/纯转义行）**永远点不到**。
/// * 点在 `y = 444`（第 16 行行盒下边界）或更低 —— **不算任何一行**
/// * `y` 为负数 / `x`、`y` 为 NaN 或无穷 —— 不算任何一行
///   （`NaN` 转 `usize` 会饱和成 0，不显式挡掉就会落到第 0 行）
pub(crate) fn row_at(x: f32, y: f32, spans: &[(f32, f32)]) -> Option<usize> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let layout = crate::adv_driver::DialogueLayout::BACKLOG;
    let top = layout.y0 as f32;
    if y < top {
        return None;
    }
    let row = ((y - top) / layout.line_height as f32) as usize;
    if row >= layout.line_cap {
        return None;
    }
    let (x1, x2) = spans.get(row).copied()?;
    // 右边界同时受窗口裁剪约束（超长行不会把命中区伸到窗口外/按钮上）。
    let x2 = x2.min(BS_WIN_RIGHT);
    if x < x1 || x >= x2 {
        return None;
    }
    Some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_backlog_open_returns_false() {
        let mut bl = Backlog::new();
        assert!(bl.is_empty());
        assert!(!bl.open());
        assert!(bl.visible_lines().is_empty());
    }

    #[test]
    fn push_100_lines_wraps_and_sets_wrapped() {
        let mut bl = Backlog::new();
        for i in 0..99 {
            bl.push_line(&format!("line {i}"));
        }
        assert_eq!(bl.cursors(), (99, 0, false));

        bl.push_line("line 99");
        assert_eq!(bl.cursors(), (0, 0, true));

        bl.push_line("line 100");
        assert_eq!(bl.cursors(), (1, 0, true));
        assert_eq!(bl.slots[0], "\\c(0)line 100");
    }

    #[test]
    fn open_cursor_math_matches_sub_425ba0() {
        // 未满 18 行且未回绕：read = 0
        let mut short = Backlog::new();
        for i in 0..5 {
            short.push_line(&format!("L{i}"));
        }
        assert!(short.open());
        assert_eq!(short.cursors(), (5, 0, false));
        assert_eq!(short.visible_lines().len(), 5);

        // write = 20 且未回绕：read = 20 - 18 = 2
        let mut bl = Backlog::new();
        for i in 0..20 {
            bl.push_line(&format!("L{i}"));
        }
        assert!(bl.open());
        assert_eq!(bl.cursors(), (20, 2, false));
        let vis = bl.visible_lines();
        assert_eq!(vis.len(), VISIBLE_LINES);
        assert_eq!(vis[0], "\\c(0)L2");
        assert_eq!(vis[16], "\\c(0)L18");

        // 已回绕且 write = 5：read = (5 + 82) % 100 = 87
        let mut wrapped = Backlog::new();
        for i in 0..105 {
            wrapped.push_line(&format!("W{i}"));
        }
        assert!(wrapped.open());
        assert_eq!(wrapped.cursors(), (5, 87, true));
        let vis_w = wrapped.visible_lines();
        assert_eq!(vis_w.len(), VISIBLE_LINES);
        assert_eq!(vis_w[0], "\\c(0)W87");
        assert_eq!(vis_w[16], "\\c(0)W103");
    }

    #[test]
    fn prev_at_head_is_noop() {
        // 未回绕：头部在 0
        let mut bl = Backlog::new();
        for i in 0..25 {
            bl.push_line(&format!("L{i}"));
        }
        assert!(bl.open());
        assert_eq!(bl.cursors().1, 7);
        while bl.prev() {}
        assert_eq!(bl.cursors().1, 0);
        assert!(!bl.prev(), "未回绕到达 0 后 prev 应为 no-op");
        assert_eq!(bl.cursors().1, 0);

        // 已回绕：头部在 (write + 1) % 100
        let mut wrapped = Backlog::new();
        for i in 0..105 {
            wrapped.push_line(&format!("W{i}"));
        }
        assert!(wrapped.open());
        while wrapped.prev() {}
        assert_eq!(wrapped.cursors().1, 6, "最旧槽位应停在 (write + 1) % 100");
        assert!(!wrapped.prev(), "已回绕到达 write+1 后 prev 应为 no-op");
        assert_eq!(wrapped.cursors().1, 6);
    }

    #[test]
    fn next_at_tail_is_noop() {
        // 未回绕：open() 后即在尾部（write - 18），next 应为 no-op
        let mut bl = Backlog::new();
        for i in 0..25 {
            bl.push_line(&format!("L{i}"));
        }
        assert!(bl.open());
        let tail = bl.cursors().1;
        assert!(!bl.next(), "刚打开即在尾部，next 应返回 false");
        assert_eq!(bl.cursors().1, tail);

        // 先 prev 再 next，应能回到 tail 然后停止
        assert!(bl.prev());
        assert_eq!(bl.cursors().1, tail - 1);
        assert!(bl.next());
        assert_eq!(bl.cursors().1, tail);
        assert!(!bl.next());

        // 已回绕：同样在尾部停止
        let mut wrapped = Backlog::new();
        for i in 0..105 {
            wrapped.push_line(&format!("W{i}"));
        }
        assert!(wrapped.open());
        let w_tail = wrapped.cursors().1;
        assert!(!wrapped.next(), "回绕状态下刚打开即在尾部，next 应返回 false");
        assert!(wrapped.prev());
        assert!(wrapped.next());
        assert_eq!(wrapped.cursors().1, w_tail);
        assert!(!wrapped.next());
    }

    #[test]
    fn can_prev_can_next_track_edges_at_open_and_after_scroll() {
        // 空缓冲：两边都不可翻。
        let empty = Backlog::new();
        assert!(!empty.can_prev() && !empty.can_next());

        // 未回绕 16/17/18/19 行：打开即在底部，can_next 恒 false；
        // can_prev 只在 read > 0（write > 18）时为 true。
        // write=17 是伪 C 算出 read=-1 的边缘 [D]，本实现 read=0。
        for (n, want_prev) in [(16usize, false), (17, false), (18, false), (19, true)] {
            let mut bl = Backlog::new();
            for i in 0..n {
                bl.push_line(&format!("L{i}"));
            }
            assert!(bl.open(), "n={n} 应能打开");
            assert_eq!(bl.can_prev(), want_prev, "n={n} can_prev");
            assert!(!bl.can_next(), "n={n} 打开即在底部，can_next 必须 false");
            assert_eq!(bl.can_prev(), bl.prev(), "n={n} can_prev 必须与 prev 同源");
        }

        // 长历史：上翻一格后 can_next 变 true；翻回底部后变回 false；
        // 一路翻到顶后 can_prev 变 false。
        let mut bl = Backlog::new();
        for i in 0..40 {
            bl.push_line(&format!("L{i}"));
        }
        assert!(bl.open());
        assert!(bl.can_prev() && !bl.can_next());
        assert!(bl.prev());
        assert!(bl.can_prev() && bl.can_next());
        assert!(bl.next());
        assert!(bl.can_prev() && !bl.can_next(), "抵底这一格不退出、只禁用 ↓");
        while bl.prev() {}
        assert!(!bl.can_prev() && bl.can_next(), "到顶后 ↑ 禁用、↓ 可用");

        // 已回绕：打开在底部；翻到最旧槽 (write+1)%100 后 can_prev false。
        let mut wrapped = Backlog::new();
        for i in 0..117 {
            wrapped.push_line(&format!("W{i}"));
        }
        assert!(wrapped.open());
        assert!(wrapped.can_prev() && !wrapped.can_next());
        while wrapped.prev() {}
        assert!(!wrapped.can_prev() && wrapped.can_next());
        while wrapped.next() {}
        assert!(wrapped.can_prev() && !wrapped.can_next());
    }

    #[test]
    fn push_page_appends_trailing_separator_and_c0_prefix() {
        let mut bl = Backlog::new();
        bl.push(&["第一句".to_owned(), "\\c(3)第二句".to_owned()]);
        assert_eq!(bl.cursors(), (3, 0, false));
        assert!(bl.open());
        assert_eq!(
            bl.visible_lines(),
            vec!["\\c(0)第一句", "\\c(3)第二句", ""]
        );
    }

    // ------------------------------------------------------------------
    // 名字行：环缓冲里多推的一行小字（`sub_424F40` `0x00424F9F..0x0042501E`）
    // ------------------------------------------------------------------

    /// ★ 名字行在**正文之前**，且**恒小字体**（即使当前 `\FontSize` 是大字）。
    ///
    /// 钉住的决策：`push_page(name, lines)` 的推入顺序 = 名字 → 正文 → 页尾空槽。
    ///
    /// 依据：
    /// * `0x00424FEC call 0x4264A0` —— 名字槽 `SetLargeBit(write, 0)`，参数是常量 0；
    /// * `0x00425077 mov al, [ebp + 0x25ce]` —— 正文槽才取 `\FontSize` 标志；
    /// * `0x0042509F inc eax / mov [ebp + 0x26b0], eax` —— 名字推完才轮到正文，
    ///   两者共用同一个 `write` 游标，所以顺序在数据里是**结构性的**。
    #[test]
    fn push_page_puts_small_font_name_line_before_body_lines() {
        let mut bl = Backlog::new();
        // 前置：当前字号是大字 —— 用来验证「名字不受它影响」。
        bl.set_font_size(1);
        assert_eq!(bl.current_size(), FontSize::Large);

        bl.push_page(Some("塔克特"), &["第一句".to_owned()]);

        // 槽 0 = 名字（小字），槽 1 = 正文（大字，继承当前标志），槽 2 = 页尾空槽。
        assert_eq!(bl.cursors(), (3, 0, false));
        assert_eq!(bl.slots[0], "\\c(0)塔克特", "名字槽用与正文同一个格式串");
        assert_eq!(bl.large(0), FontSize::Small, "名字槽恒小字体（`0x00424FEC`）");
        assert_eq!(bl.slots[1], "\\c(0)第一句");
        assert_eq!(
            bl.large(1),
            FontSize::Large,
            "正文字号仍由 `\\FontSize` 决定，不被名字槽牵连"
        );
        assert_eq!(bl.slots[2], "", "页尾空槽");

        assert!(bl.open());
        assert_eq!(
            bl.visible_lines(),
            vec!["\\c(0)塔克特", "\\c(0)第一句", ""],
            "玩家在 Backlog 里看到的第一行必须是名字"
        );
    }

    /// 旁白（`name == None`）**不推**名字槽 —— 与 `0x00424F9F` 那个 `je 0x425034` 同义。
    #[test]
    fn push_page_without_name_writes_no_name_slot() {
        let mut bl = Backlog::new();
        bl.push_page(None, &["旁白第一句".to_owned()]);

        assert_eq!(bl.cursors(), (2, 0, false), "只有正文 + 页尾空槽");
        assert_eq!(bl.slots[0], "\\c(0)旁白第一句", "首槽就是正文，没有名字占位");
        assert_eq!(bl.slots[1], "");

        // 空串与 `None` 等价（原版 `strlen(name) == 0` ⇒ 跳过）
        let mut empty = Backlog::new();
        empty.push_page(Some(""), &["旁白".to_owned()]);
        assert_eq!(empty.cursors(), (2, 0, false), "空名字不得占槽");
    }

    /// ★ 名字按 **GBK 字节** 截 16，且**不切半个汉字**。
    ///
    /// 9 个汉字 = 18 GBK 字节 ⇒ 只能留 8 个（16 B）。
    /// 若按字节硬切（16/17/18 之争里最容易犯的错），第 16 字节会是
    /// 「八」的前导字节，解码回来变成 `U+FFFD` —— 玩家看到一格乱码。
    #[test]
    fn name_is_truncated_by_gbk_bytes_without_splitting_a_hanzi() {
        // 纯汉字：18 B → 8 字（16 B）
        let nine = "一二三四五六七八九";
        assert_eq!(gbk_name_prefix(nine, NAME_BYTES), "一二三四五六七八");
        assert_eq!(gbk_name_prefix(nine, NAME_BYTES).chars().count(), 8);

        // 纯 ASCII：20 B → 16 字
        assert_eq!(
            gbk_name_prefix("ABCDEFGHIJKLMNOPQRST", NAME_BYTES),
            "ABCDEFGHIJKLMNOP"
        );

        // 混合：ASCII 1 B + 汉字 2 B，边界正好卡在第 16 字节
        assert_eq!(
            gbk_name_prefix("AB一二三四五六七", NAME_BYTES),
            "AB一二三四五六七",
            "2 + 7*2 = 16 B，正好放得下，不得多截一个字"
        );
        assert_eq!(
            gbk_name_prefix("AB一二三四五六七八", NAME_BYTES),
            "AB一二三四五六七",
            "再加一个字就是 18 B ⇒ 必须退到 16 B，且不能留下半个汉字"
        );

        // 真实名表最长的一条（12 B）不受影响
        assert_eq!(gbk_name_prefix("对立的作业员", NAME_BYTES), "对立的作业员");

        // 显式钉住「不切半个汉字」：截断结果的 GBK 字节数必须 ≤ 16，且能完整往返解码
        let cut = gbk_name_prefix(nine, NAME_BYTES);
        let encoded = codepage::get().encode(cut);
        assert!(encoded.len() <= NAME_BYTES, "截断后 {} B", encoded.len());
        assert_eq!(
            codepage::get().decode(&encoded),
            cut,
            "截断结果必须能按原代码页完整往返（否则就是切在了汉字中间）"
        );
        assert!(!cut.contains('\u{FFFD}'), "不得产生替换字符");
    }

    /// 名字过长时**真实落槽**也被截断（不是只有自由函数对）。
    #[test]
    fn push_page_stores_the_truncated_name_in_the_slot() {
        let mut bl = Backlog::new();
        bl.push_page(Some("一二三四五六七八九"), &["正文".to_owned()]);
        assert_eq!(
            bl.slots[0], "\\c(0)一二三四五六七八",
            "槽里必须是截到 16 B 的名字（8 个汉字）"
        );
    }

    /// `push(lines)` = `push_page(None, lines)`：两个入口不得漂移。
    #[test]
    fn push_is_push_page_without_name() {
        let mut a = Backlog::new();
        let mut b = Backlog::new();
        a.push(&["第一句".to_owned(), "第二句".to_owned()]);
        b.push_page(None, &["第一句".to_owned(), "第二句".to_owned()]);
        assert_eq!(a.cursors(), b.cursors());
        assert_eq!(a.slots, b.slots);
        for i in 0..RING {
            assert_eq!(a.large(i), b.large(i), "槽 {i} 的字号位不得漂移");
        }
    }

    // ------------------------------------------------------------------
    // 每槽 1 bit 的「大字体」属性（`AdvScene+0xF048`，`0x004264A0`/`0x00426500`）
    // ------------------------------------------------------------------

    /// 新缓冲所有槽的属性位都是「小字」—— 对应构造函数 `0x4222F9`/`0x42329B`
    /// 把 `+0x25CE` 清 0。
    #[test]
    fn fresh_backlog_all_slots_are_small_font() {
        let bl = Backlog::new();
        assert_eq!(bl.current_size(), FontSize::Small);
        for i in 0..RING {
            assert_eq!(bl.large(i), FontSize::Small, "槽 {i} 初值应为小字");
        }
    }

    /// `\FontSize(n)` 写 `+0x25CE` 时只取「是否非 0」（`0x00427B58` `setne al`）。
    ///
    /// **字面数值被丢弃**：`1`、`42`、`999` 全部等价于「大字」。
    #[test]
    fn set_font_size_discards_magnitude_keeps_truthiness() {
        let mut bl = Backlog::new();

        bl.set_font_size(0);
        assert_eq!(bl.current_size(), FontSize::Small, "n=0 应为小字");

        for n in [1, 2, 42, 999, -1, i32::MIN, i32::MAX] {
            bl.set_font_size(n);
            assert_eq!(
                bl.current_size(),
                FontSize::Large,
                "n={n} 非 0 ⇒ 大字（原版只用 setne）"
            );
        }

        bl.set_font_size(0);
        assert_eq!(bl.current_size(), FontSize::Small, "再写 0 ⇒ 回到小字");
    }

    /// `push_line` 把**当前**标志复制进该槽（`0x00425087` `push [scene+0x25CE]`）。
    ///
    /// 之后即使标志变了，**已写入的槽不变** —— 位是随槽存的，不是随行读的。
    #[test]
    fn push_line_stamps_current_flag_and_does_not_retro_change() {
        let mut bl = Backlog::new();
        bl.push_line("小字行 A"); // write=0，标志=Small
        bl.set_font_size(1);
        bl.push_line("大字行 B"); // write=1，标志=Large
        bl.push_line("大字行 C"); // write=2，仍 Large
        bl.set_font_size(0);
        bl.push_line("小字行 D"); // write=3，回到 Small

        assert_eq!(bl.large(0), FontSize::Small);
        assert_eq!(bl.large(1), FontSize::Large);
        assert_eq!(bl.large(2), FontSize::Large);
        assert_eq!(bl.large(3), FontSize::Small);

        // 事后把标志改成别处，已落槽的位不得回溯改变
        bl.set_font_size(1);
        assert_eq!(bl.large(0), FontSize::Small, "已落槽的位不得被回溯改写");
        assert_eq!(bl.large(3), FontSize::Small, "已落槽的位不得被回溯改写");
    }

    /// 说话人名 / 原始行走 `0x00424FEC` 的恒 0 分支 —— 显式指定 `FontSize::Small`
    /// 时必须**无视**当前标志。
    #[test]
    fn push_line_styled_small_overrides_current_large_flag() {
        let mut bl = Backlog::new();
        bl.set_font_size(1);
        assert_eq!(bl.current_size(), FontSize::Large);

        bl.push_line_styled("说话人", FontSize::Small);
        bl.push_line("接着的对白"); // 继承 Large

        assert_eq!(bl.large(0), FontSize::Small, "显式小字必须压过 Large 标志");
        assert_eq!(bl.large(1), FontSize::Large);
    }

    /// 越界下标读位必须返回小字（`0x00426507` `cmp ecx, 0x64` 的越界分支
    /// `xor eax, eax`），**不能 panic**。
    #[test]
    fn large_out_of_range_returns_small_not_panic() {
        let bl = Backlog::new();
        assert_eq!(bl.large(RING), FontSize::Small);
        assert_eq!(bl.large(RING + 1000), FontSize::Small);
        assert_eq!(bl.large(usize::MAX), FontSize::Small);
    }

    /// 回绕后属性位跟着槽走：写满 100 槽再写 5 条，槽 0..4 应拿到**最近一次**写入的档位。
    #[test]
    fn large_bit_follows_slot_across_wrap() {
        let mut bl = Backlog::new();
        for i in 0..RING {
            bl.push_line(&format!("L{i}")); // 全小字
        }
        assert_eq!(bl.cursors(), (0, 0, true));

        bl.set_font_size(1);
        for i in 0..5 {
            bl.push_line(&format!("W{i}")); // 覆写槽 0..4 为大字
        }
        for i in 0..5 {
            assert_eq!(bl.large(i), FontSize::Large, "回绕后槽 {i} 应为大字");
        }
        assert_eq!(bl.large(5), FontSize::Small, "未覆写的槽 5 仍为小字");
        assert_eq!(bl.large(99), FontSize::Small, "未覆写的槽 99 仍为小字");
    }

    /// `visible_lines_styled` 的行数 / 顺序必须与 `visible_lines` **完全一致**，
    /// 只是每行多带一个档位（防止上游 zip 配对错位）。
    #[test]
    fn visible_lines_styled_matches_visible_lines() {
        let mut bl = Backlog::new();
        for i in 0..20 {
            if i % 3 == 0 {
                bl.push_line_styled(&format!("L{i}"), FontSize::Large);
            } else {
                bl.push_line_styled(&format!("L{i}"), FontSize::Small);
            }
        }
        assert!(bl.open());
        let plain = bl.visible_lines();
        let styled = bl.visible_lines_styled();
        assert_eq!(plain.len(), VISIBLE_LINES);
        assert_eq!(styled.len(), plain.len(), "带样式版本行数必须一致");
        for (i, (text, size)) in styled.iter().enumerate() {
            assert_eq!(text, &plain[i], "第 {i} 行文本必须一致");
            let src = 2 + i; // open() 后 read = write - 18 = 2
            let want = if src % 3 == 0 {
                FontSize::Large
            } else {
                FontSize::Small
            };
            assert_eq!(*size, want, "第 {i} 行（源 L{src}）档位不对");
        }

        // 回绕态：同样逐行对齐
        let mut wr = Backlog::new();
        for i in 0..105 {
            if i % 4 == 0 {
                wr.push_line_styled(&format!("W{i}"), FontSize::Large);
            } else {
                wr.push_line_styled(&format!("W{i}"), FontSize::Small);
            }
        }
        assert!(wr.open());
        let wp = wr.visible_lines();
        let ws = wr.visible_lines_styled();
        assert_eq!(ws.len(), wp.len());
        for (i, (text, size)) in ws.iter().enumerate() {
            assert_eq!(text, &wp[i], "回绕：第 {i} 行文本必须一致");
            assert_eq!(*size, wr.large((87 + i) % RING), "回绕：第 {i} 行档位不对");
        }
    }

    /// `push`（整页）也走 `push_line`，故同样继承当前标志。
    #[test]
    fn push_page_inherits_current_flag() {
        let mut bl = Backlog::new();
        bl.set_font_size(1);
        bl.push(&["甲".to_owned(), "乙".to_owned()]);
        // 两行 + 一个尾部分隔空槽
        assert_eq!(bl.cursors(), (3, 0, false));
        assert_eq!(bl.large(0), FontSize::Large);
        assert_eq!(bl.large(1), FontSize::Large);
    }

    /// 槽文本缓冲大小常量必须与反汇编的 `rep stosd ecx=0x80`（512 B）一致。
    #[test]
    fn slot_text_bytes_matches_rep_stosd_count() {
        assert_eq!(
            SLOT_TEXT_BYTES,
            0x80 * 4,
            "0x00424FCD: mov ecx, 0x80 ⇒ 128 dword = 512 B"
        );
        // 槽步进 0x204 = 516 比文本缓冲多 4 B（原版 wsprintfA 溢出余量，非字段）
        assert_eq!(0x204 - SLOT_TEXT_BYTES, 4);
    }

    /// `can_prev` / `can_next` 必须与 `prev()` / `next()` **逐步一致**，且不许动游标。
    ///
    /// # 为什么必须单独钉这一条
    ///
    /// 这两个谓词是 C 组 `↑`/`↓` 的**禁用判据**（`docs/93` §4.4 的
    /// `flags[1]`/`flags[2]` 置 `4`）。它们与真实移动函数是**两段独立代码**，
    /// 一旦边界判断抄错一格，症状是「箭头灰着但还能翻」或「箭头亮着但按了不动」——
    /// 两种都不会崩，只会被玩家看成「按钮显示不对」。
    ///
    /// 所以这里不只测「到端为 false」，而是**走遍整条游标轨道**：
    /// 每一格都拿谓词与真实 `prev()`/`next()` 的返回值比对，
    /// 并且每次比对前后断言 `read` 没被动过（谓词必须是纯函数式的）。
    #[test]
    fn can_prev_next_agree_with_real_moves() {
        // 覆盖：不足一页 / 恰好一页 / 超一页 / 刚好回绕 / 回绕后
        for n in [1usize, 2, 17, 18, 19, 40, 99, 101, 140] {
            let mut bl = Backlog::new();
            for i in 0..n {
                bl.push_line(&format!("L{i}"));
            }
            assert!(bl.open(), "n={n} 有内容就必须能打开");

            let mut steps = 0usize;
            loop {
                let read = bl.read;
                // ① 谓词是只读的
                let can_prev = bl.can_prev();
                assert_eq!(bl.read, read, "n={n} can_prev 不许移动游标");
                let can_next = bl.can_next();
                assert_eq!(bl.read, read, "n={n} can_next 不许移动游标");

                // ② 与真实移动的返回值一致
                let mut a = bl.clone();
                let moved_prev = a.prev();
                assert_eq!(
                    moved_prev, can_prev,
                    "n={n} read={read}：can_prev()={can_prev} 但 prev()={moved_prev}"
                );
                if moved_prev {
                    assert_ne!(a.read, read, "prev() 报成功就必须真的动了");
                } else {
                    assert_eq!(a.read, read, "prev() 报失败就不许动");
                }

                let mut b = bl.clone();
                let moved_next = b.next();
                assert_eq!(
                    moved_next, can_next,
                    "n={n} read={read}：can_next()={can_next} 但 next()={moved_next}"
                );
                if moved_next {
                    assert_ne!(b.read, read, "next() 报成功就必须真的动了");
                } else {
                    assert_eq!(b.read, read, "next() 报失败就不许动");
                }

                // ③ 一路往上翻到最旧端为止
                if can_prev {
                    bl.prev();
                    steps += 1;
                    assert!(steps <= RING + 1, "n={n} 翻了 {steps} 步还没到头");
                } else {
                    break;
                }
            }

            // 到最旧端之后：↑ 必须禁用，↓ 必须可用（除非只有一页）
            assert!(!bl.can_prev(), "n={n} 翻到头之后 ↑ 必须禁用");
            assert!(
                bl.can_next() || n <= VISIBLE_LINES + 1,
                "n={n} 翻到头之后 ↓ 应当可用（历史超过一页时）"
            );
        }
    }

    /// 进入 Backlog 时游标停在**最新端** ⇒ `↓` 必须立刻是禁用的。
    ///
    /// `docs/93` §4.4 第 3 步的 `flags[2] = 4`（`0x00425D38` 一带）就是这个事实：
    /// 原版一进 Backlog 就把 `↓` 置灰（显 `pabtn23b`）。
    #[test]
    fn freshly_opened_backlog_cannot_scroll_down() {
        for n in [5usize, 20, 60] {
            let mut bl = Backlog::new();
            for i in 0..n {
                bl.push_line(&format!("L{i}"));
            }
            assert!(bl.open());
            assert!(
                !bl.can_next(),
                "n={n}：刚打开时游标在最旧端的**对面**（最新端），↓ 必须禁用"
            );
            assert_eq!(bl.next(), false, "n={n}：↓ 在最新端不许移动");
        }
    }

    /// 只有一页历史时 `↑` 也必须禁用（`docs/93` §4.4：「仅 1 页不可上滚，显 `pabtn22b`」）。
    #[test]
    fn single_page_history_cannot_scroll_up() {
        let mut bl = Backlog::new();
        for i in 0..VISIBLE_LINES {
            bl.push_line(&format!("L{i}"));
        }
        assert!(bl.open());
        assert!(!bl.can_prev(), "只有 1 页时 ↑ 必须禁用");
        assert!(!bl.can_next(), "只有 1 页时 ↓ 也禁用（已在最新端）");
    }
}

/// Backlog「回跳」（★ enhancement：维护者新增功能，原版没有）的支撑判据。
///
/// 这里只测 [`Backlog`] 这一层：快照环回绕、行 → 页定位、截断、单击命中。
/// 「真的倒流」在 `adv_driver::rewind_tests` 与 `modes::adv` 的集成测试里。
#[cfg(test)]
mod rewind_tests {
    use super::*;
    use crate::adv_driver::AdvState;

    /// 造一份最小页快照（内容不重要，定位字段才是被测对象）。
    fn snap(page_ordinal: u32, row_ordinal: u64) -> PageSnapshot {
        PageSnapshot {
            scene_id: Some("0110#IDS0101".to_owned()),
            page_ordinal,
            // ★ enhancement（docs/123）：带回跳基准的续播行。
            resume_line: Some(1),
            rng_seed: 0x1234,
            vars: Vec::new(),
            state: AdvState::default(),
            font_large: false,
            font_color: None,
            awaiting_choice: false,
            row_ordinal,
            // ★ enhancement：回跳快照新增的两个字段（BGM 编号 / `\gCut` 档位）。
            // 这里的测试只关心游标与环回绕，所以取「没在放 BGM + 默认档位 1」。
            bgm: None,
            gcut: 1,
        }
    }

    /// 推入一页（1 行正文 + 页尾空槽 = 2 个槽），并带一份页快照。
    fn push_one(bl: &mut Backlog, page: u32) {
        let row_ordinal = bl.next_row_ordinal();
        let lines = vec![format!("P{page}")];
        bl.push_page_snapshotted(None, &lines, snap(page, row_ordinal));
    }

    /// ★ 快照环与文本槽**同步回绕**：写 101 页之后第 1 页的快照必须被淘汰。
    ///
    /// 钉住的决策：快照容量与文本环同为 [`RING`]（100），先进先出。
    ///
    /// 变异：把 `store_snapshot` 里的 `while ... pop_front()` 删掉
    /// （改成无限增长）⇒ 本条变红（`snapshot_count() == 101` 且首条是第 0 页）。
    #[test]
    fn snapshot_ring_wraps_in_step_with_text_ring() {
        let mut bl = Backlog::new();
        for page in 0..101u32 {
            push_one(&mut bl, page);
        }
        assert!(bl.cursors().2, "文本环必须已经回绕");
        assert_eq!(bl.len(), RING, "文本环保留最新 100 行");
        assert_eq!(bl.snapshot_count(), RING, "快照环也只能留 100 页");
        let kept: Vec<u32> = bl.snapshots().map(|s| s.page_ordinal).collect();
        assert_eq!(kept.first().copied(), Some(1), "第 0 页的快照必须被淘汰");
        assert_eq!(kept.last().copied(), Some(100), "最新一页必须在");
        assert_eq!(kept.len(), RING);
    }

    /// 页快照的 `row_ordinal` 必须等于「本页第一行的绝对序号」。
    ///
    /// 每页 2 个槽（1 行正文 + 页尾空槽），所以第 N 页的首行序号是 `2N`。
    /// 这条钉住的是「`next_row_ordinal()` 在**推入之前**取」—— 若在推入之后取，
    /// 整条「行 → 页」映射会整体偏移，玩家点第 3 行会跳到下一页。
    #[test]
    fn snapshot_row_ordinals_point_at_each_page_first_row() {
        let mut bl = Backlog::new();
        for page in 0..3u32 {
            push_one(&mut bl, page);
        }
        let rows: Vec<u64> = bl.snapshots().map(|s| s.row_ordinal).collect();
        assert_eq!(rows, vec![0, 2, 4]);
    }

    /// ★ 行 → 页：单击第 0 行落到第 0 页，单击第 2 行落到第 1 页（页的**正文**行）。
    #[test]
    fn click_row_maps_to_its_page_snapshot() {
        let mut bl = Backlog::new();
        for page in 0..2u32 {
            push_one(&mut bl, page);
        }
        assert!(bl.open());
        // 第 0 行 = 第 0 页正文；第 1 行 = 第 0 页页尾空槽；第 2 行 = 第 1 页正文。
        assert_eq!(bl.ordinal_of_visible_offset(0), Some(0));
        assert_eq!(bl.ordinal_of_visible_offset(2), Some(2));
        let p0 = bl
            .page_snapshot_at_or_before(0)
            .expect("第 0 行必须有页快照");
        assert_eq!(p0.page_ordinal, 0);
        let p1 = bl
            .page_snapshot_at_or_before(2)
            .expect("第 2 行必须有页快照");
        assert_eq!(p1.page_ordinal, 1, "单击第 2 行必须落到第 1 页");
    }

    /// ★ 历史截断：跳回第 1 条（0 起第 0 行）⇒ 长度恰为 1，之后的都没了。
    #[test]
    fn truncate_keeps_exactly_the_clicked_row_and_before() {
        let mut bl = Backlog::new();
        for page in 0..3u32 {
            push_one(&mut bl, page);
        }
        assert_eq!(bl.len(), 6, "3 页 × (1 行正文 + 1 空槽)");
        let kept = bl.truncate_through(1);
        assert_eq!(kept, 1);
        assert_eq!(bl.len(), 1, "跳回第 1 条之后历史长度恰为 1");
        assert_eq!(bl.history(), vec![("\\c(0)P0".to_owned(), false)]);
        // 快照环同步：只剩第 0 页。
        assert_eq!(bl.snapshot_count(), 1);
        assert_eq!(
            bl.snapshots().next().map(|s| s.page_ordinal),
            Some(0),
            "被截断的那些页的快照必须一起丢（否则确认后还能跳到一个不存在的未来）"
        );
    }

    /// 回绕之后截断：保留区的行必须**按时间顺序**重排到 0..keep。
    ///
    /// 这是 `truncate_through` 必须重排而不是只挪 `write` 的原因 ——
    /// 环回绕后「前 keep 行」在环里是两段，只挪游标会让 `wrapped` 与真实
    /// 行数脱钩（`prev`/`next`/渲染全部错位）。
    #[test]
    fn truncate_after_wrap_repacks_in_chronological_order() {
        let mut bl = Backlog::new();
        for page in 0..60u32 {
            push_one(&mut bl, page);
        }
        assert!(bl.cursors().2, "应有回绕");
        let before = bl.history();
        let kept = bl.truncate_through(5);
        assert_eq!(kept, 5);
        assert_eq!(bl.len(), 5);
        assert!(!bl.cursors().2, "重排之后环回到未回绕形态");
        assert_eq!(
            bl.history(),
            before[..5].to_vec(),
            "保留的必须是**最旧**那 5 行，且顺序不变"
        );
    }

    /// ★ 回绕之后截断：**段号 `slot_page` 必须跟着行一起重排**（不能留在旧下标上）。
    ///
    /// 这是真实玩家的「读完 60 页 → 打开 Backlog → 回跳到中段 → 再打开」路径：
    /// `truncate_through` 把保留的行按时间顺序搬回 0..keep，第三份并行数组
    /// `slot_page` 若没搬，就会给重排后的每一行贴上**旧下标住客**的段号。
    ///
    /// 每页 `push_one` = 正文 + 页尾空槽（2 行），60 页 = 120 行 ⇒ 回绕后
    /// 最旧行绝对序号 = 20。走到「打开 → 回跳到 ordinal 110」再重开：
    /// 可见的仍是 ordinal 93..109，它们的真实段号是 `ordinal / 2`
    /// （47..54）。变异：把 `truncate_through` 里 `self.slot_page[i] = pages[i];`
    /// 删掉 ⇒ `page_of_visible_offset(1)` 变成 `Some(37)`（旧下标 74 的住客），
    /// 第一条断言立刻变红；`visible_segments` 也会整体错成 37..44。
    #[test]
    fn truncate_after_wrap_repacks_segment_ids_with_the_rows() {
        let mut bl = Backlog::new();
        for page in 0..60u32 {
            push_one(&mut bl, page);
        }
        assert!(bl.cursors().2, "前提：文本环必须已经回绕");
        assert_eq!(bl.oldest_ordinal(), 20, "120 行、环 100 ⇒ 最旧行序号 20");
        assert!(bl.open());
        // 回跳落点：可见窗口第 8 行的绝对序号（由生产换算取得，不手写游标数学）。
        let target_ordinal = bl
            .ordinal_of_visible_offset(8)
            .expect("前提：打开后有第 8 个可见行");
        assert_eq!(target_ordinal, 110, "前提：回绕后第 8 行 = 绝对序号 110");
        let oldest = bl.oldest_ordinal();
        let keep = (target_ordinal - oldest + 1) as usize;
        assert_eq!(bl.truncate_through(keep), 91, "只保留到被点那一行为止");
        assert!(!bl.cursors().2, "重排之后环回到未回绕形态");
        assert_eq!(
            bl.oldest_ordinal(),
            20,
            "截断只丢未来：最旧行的绝对序号仍是 20（不能倒推成 total_rows - len = 29）"
        );
        assert_eq!(
            bl.next_row_ordinal(),
            111,
            "下一行的绝对序号 = 保留区末端（被点行 110 的下一条），新快照从这里续号"
        );

        // 与生产同一条重开路径（`open()` 重新定位读游标）。
        assert!(bl.open(), "截断后的历史必须还能打开");
        let read = bl.cursors().1;
        for offset in 0..17usize {
            let ordinal = bl
                .ordinal_of_visible_offset(offset)
                .unwrap_or_else(|| panic!("重开后第 {offset} 个可见行必须有绝对序号"));
            assert_eq!(
                ordinal,
                93 + offset as u64,
                "重开后第 {offset} 个可见行是槽 {read} + {offset}，绝对序号仍是原值"
            );
            // 每页 2 行（正文在前、空槽在后）⇒ 页号 = ordinal / 2，段号与页号同序。
            let page = (ordinal / 2) as u32;
            assert_eq!(
                bl.page_of_visible_offset(offset),
                Some(page),
                "重开后第 {offset} 个可见行（绝对序号 {ordinal}）的段号必须是 {page}，\
                 不能是重排前住在同一下标上的旧段号"
            );
            // 奇数序号是本页的页尾空槽：真实文字为空。
            if ordinal % 2 == 0 {
                assert_eq!(bl.history()[read + offset].0, format!("\\c(0)P{page}"));
            }
        }
        let lines = bl.visible_lines();
        let blank = crate::modes::adv::rewind::blank_rows(&lines);
        let segments = bl.visible_segments(&blank);
        assert_eq!(
            segments.len(),
            8,
            "重开后有字的行是 ordinal 94,96,…,108 共 8 行，每行各自成一页：{segments:?}"
        );
        assert_eq!(
            segments.first().map(|s| s.0),
            Some(47),
            "首个有字段必须是 ordinal 94 所属的 47，不是旧下标住客的 37：{segments:?}"
        );
        assert_eq!(
            segments.last().map(|s| s.0),
            Some(54),
            "最后一个有字段是 54（ordinal 108）：{segments:?}"
        );
        // 关键反例：旧实现下重开后第 1 个可见行（ordinal 94）的段号会错成 37。
        assert_ne!(
            bl.page_of_visible_offset(1),
            Some(37),
            "94 号行属于第 47 页；37 是重排前住在 74 号槽的旧行段号（错贴）"
        );
    }

    /// ★ 单击命中：纵向行盒 + **横向只认字的范围**。
    ///
    /// 版式常量来自 [`crate::adv_driver::DialogueLayout::BACKLOG`]
    /// （`x=92 / y0=36 / 行距 24 / 17 行`）。
    ///
    /// # 2026-12-14 改判（维护者：「可点击空间太多了」）
    ///
    /// 旧断言是「整行宽条 `x ∈ [92, 584)` 都算这一行」。现在 `row_at` 吃
    /// 一份**逐行文字范围**（`(x1, x2)`，由绘制同源的 advance 累加得出），
    /// 所以本测试里手造一份可辨认的 spans：
    ///
    /// | 行 | 字形范围 | 含义 |
    /// |---|---|---|
    /// | 全部 | `92 .. 92+200 = 292` | 一行 10 个汉字左右 |
    /// | 第 5 行 | `92 .. 92`（空行） | 页尾空槽：点不到 |
    ///
    /// 变异：把横向判断 `x < x1 || x >= x2` 删掉（退回整行宽条）⇒
    /// `row_at(400.0, 36.0)` 变成 `Some(0)`，本条变红；
    /// 把 `row >= layout.line_cap` 去掉 ⇒ 第 16 行以下也命中，变红。
    #[test]
    fn click_hit_test_covers_row_0_row_16_and_outside() {
        let spans: Vec<(f32, f32)> = (0..crate::adv_driver::DialogueLayout::BACKLOG.line_cap)
            .map(|row| if row == 5 { (92.0, 92.0) } else { (92.0, 292.0) })
            .collect();
        // 第 0 行（左上角）
        assert_eq!(row_at(92.0, 36.0, &spans), Some(0));
        assert_eq!(row_at(92.5, 59.9, &spans), Some(0), "第 0 行的下边界内");
        assert_eq!(row_at(291.9, 36.0, &spans), Some(0), "字的右边界内（左闭右开）");
        // 第 16 行（末行，y = 36 + 24*16 = 420）
        assert_eq!(row_at(92.0, 420.0, &spans), Some(16));
        assert_eq!(row_at(200.0, 443.9, &spans), Some(16), "末行下边界内");
        // ★ 字的范围之外：行尾右侧的空白不算这一行（旧实现会算）
        assert_eq!(row_at(292.0, 36.0, &spans), None, "字的右边界是开区间");
        assert_eq!(row_at(400.0, 36.0, &spans), None, "行尾空白（旧实现算第 0 行）");
        assert_eq!(row_at(570.0, 36.0, &spans), None, "C 组按钮那一片不许被行盒吃掉");
        // 空行（页尾空槽）：一个像素都没有 ⇒ 点不到
        assert_eq!(row_at(120.0, 36.0 + 24.0 * 5.0, &spans), None, "空槽不可点");
        // 行外的四种：x 太小 / x 太靠右 / y 在窗上方 / y 在末行之下
        assert_eq!(row_at(91.9, 36.0, &spans), None, "BS_WIN 内左边距不算任何一行");
        assert_eq!(row_at(584.0, 36.0, &spans), None, "BS_WIN 右边之外");
        assert_eq!(row_at(300.0, 35.9, &spans), None, "第 0 行上方");
        assert_eq!(row_at(200.0, 444.0, &spans), None, "末行下边界之外（17 行已满）");
        assert_eq!(row_at(200.0, 480.0, &spans), None, "画布底部");
        // y 是负数 / NaN 也不许 panic 或命中
        assert_eq!(row_at(200.0, -1.0, &spans), None);
        assert_eq!(row_at(f32::NAN, 36.0, &spans), None);
        assert_eq!(row_at(200.0, f32::NAN, &spans), None, "NaN 的 y 不许落到第 0 行");
        // spans 不够长（行数比可见行少）⇒ 没有这一行
        assert_eq!(row_at(200.0, 420.0, &spans[..3]), None);
    }

    /// ★ 段（页）划分：同一页的所有行并成一段，页尾空槽不算任何一段。
    ///
    /// 钉住的决策：高亮/命中的粒度是**段**（维护者：「要分成段」「更类似于选项」），
    /// 而段的来源是每个槽的 `slot_page`，**不是**页快照
    /// （`push` 不存快照，但它的行在画面上照样成段）。
    ///
    /// 变异：把 `push_line_styled` 的 `slot_page[write] = page_seq` 删掉 ⇒
    /// 所有槽恒为段 0 ⇒ 三页并成一段，本条变红。
    #[test]
    fn visible_segments_group_one_page_and_skip_the_separator_slot() {
        let mut bl = Backlog::new();
        for page in 0..3u32 {
            push_one(&mut bl, page);
        }
        assert!(bl.open());
        let lines = bl.visible_lines();
        let blank = crate::modes::adv::rewind::blank_rows(&lines);
        assert_eq!(
            blank,
            vec![false, true, false, true, false, true],
            "前提：每页一行正文 + 一个页尾空槽：{lines:?}"
        );
        assert_eq!(
            bl.visible_segments(&blank),
            vec![(0, 0, 0), (1, 2, 2), (2, 4, 4)],
            "三段，每段只有那一个**有字**的槽（空槽被剔除）"
        );
        assert_eq!(bl.segment_of_page(&blank, 1), Some((2, 2)));
        assert_eq!(bl.segment_of_page(&blank, 9), None, "不存在的段不许兜底到别的页");
    }

    /// `push_page`（不带快照）与 `push_page_snapshotted` 的**文本行为必须一致**：
    /// 快照只是多存一份，不许改变环里的行。
    #[test]
    fn snapshot_does_not_change_text_behaviour() {
        let mut with = Backlog::new();
        let mut without = Backlog::new();
        let lines = vec!["A".to_owned(), "B".to_owned()];
        for page in 0..3u32 {
            let row = with.next_row_ordinal();
            with.push_page_snapshotted(None, &lines, snap(page, row));
            without.push_page(None, &lines);
        }
        assert_eq!(with.history(), without.history());
        assert_eq!(with.cursors(), without.cursors());
        assert_eq!(with.snapshot_count(), 3);
        assert_eq!(without.snapshot_count(), 0, "不带快照的推入不占快照格");
    }

    /// ★ docs/123：`rewind_gate` 是**唯一**的「能不能回跳」判据 ——
    /// 四类结论逐一钉住（`Allow` / `NoSnapshot` / `CurrentPage` / `NoReplayBase`）。
    ///
    /// 变异：
    /// * 把 `idx + 1 == self.snapshots.len()` 这一句删掉（当前页也放行）⇒
    ///   第 3 条（当前页 = `CurrentPage`）变红；
    /// * 把 `has_rewind_base()` 判断删掉 ⇒ 缺基准那一类变红；
    /// * 把「没有快照」改成兜底到最早一条 ⇒ `NoSnapshot` 变红。
    #[test]
    fn rewind_gate_is_the_single_predicate_for_all_four_verdicts() {
        // ① 空历史 / 只有文本（读档恢复的历史行没有快照）⇒ NoSnapshot。
        let mut empty = Backlog::new();
        assert_eq!(empty.rewind_gate(0), RewindGate::NoSnapshot);
        let mut text_only = Backlog::new();
        text_only.push_line("读档恢复的历史行");
        assert_eq!(
            text_only.rewind_gate(0),
            RewindGate::NoSnapshot,
            "没有快照的历史行（读档恢复 / 回绕淘汰）一律 NoSnapshot"
        );

        // ② 三页都带快照（每页 1 行 + 页尾空槽 = 2 行，row_ordinal 0/2/4）。
        let mut bl = Backlog::new();
        for page in 0..3u32 {
            let ordinal = bl.next_row_ordinal();
            bl.push_page_snapshotted(
                None,
                &[format!("P{page}")],
                snap(page, ordinal),
            );
        }
        assert_eq!(bl.next_row_ordinal(), 6);
        // 旧页（快照 0/1）⇒ Allow，段内两行结论相同。
        assert_eq!(bl.rewind_gate(0), RewindGate::Allow, "旧页 0 的首行");
        assert_eq!(bl.rewind_gate(1), RewindGate::Allow, "旧页 0 的页尾空槽行");
        assert_eq!(bl.rewind_gate(2), RewindGate::Allow, "旧页 1 的首行");
        assert_eq!(bl.rewind_gate(3), RewindGate::Allow, "旧页 1 的页尾空槽行");
        // 最新快照（页 2）⇒ CurrentPage：画面上正在显示的那一页。
        assert_eq!(bl.rewind_gate(4), RewindGate::CurrentPage, "当前页首行");
        assert_eq!(bl.rewind_gate(5), RewindGate::CurrentPage, "当前页页尾空槽行");
        // 同一页的所有行结论一致（段首/段中/空槽行）。
        for row in [0u64, 1] {
            assert!(bl.rewind_gate(row).is_allowed());
        }
        for row in [4u64, 5] {
            assert!(!bl.rewind_gate(row).is_allowed());
        }

        // ③ 旧页但缺回跳基准 ⇒ NoReplayBase（当前页仍优先判 CurrentPage）。
        let mut no_base = Backlog::new();
        let mut without_line = snap(0, 0);
        without_line.resume_line = None;
        no_base.push_page_snapshotted(None, &["缺续播行".to_owned()], without_line);
        let ordinal = no_base.next_row_ordinal();
        no_base.push_page_snapshotted(None, &["当前页".to_owned()], snap(1, ordinal));
        assert_eq!(
            no_base.rewind_gate(0),
            RewindGate::NoReplayBase,
            "旧页但没有续播行 ⇒ 不可回跳"
        );
        assert_eq!(
            no_base.rewind_gate(ordinal),
            RewindGate::CurrentPage,
            "当前页的判定优先于基准检查"
        );

        // ④ 回跳截断后：落点那一页变成最新快照 ⇒ 又成 CurrentPage；
        //    更早的页仍是 Allow。
        let kept = bl.truncate_through(3); // 保留 0..=2（页 0 全部 + 页 1 首行）
        assert_eq!(kept, 3);
        assert_eq!(bl.rewind_gate(0), RewindGate::Allow, "更早的页仍可回跳");
        assert_eq!(
            bl.rewind_gate(2),
            RewindGate::CurrentPage,
            "截断后落点页（页 1）成为最新快照 ⇒ 当前页"
        );
    }

    /// `PageSnapshot::has_rewind_base` 的两项（场景 + 续播行）缺一不可。
    #[test]
    fn snapshot_needs_both_scene_and_resume_line_to_have_a_rewind_base() {
        let base = snap(1, 2);
        assert!(base.has_rewind_base());
        let mut no_line = base.clone();
        no_line.resume_line = None;
        assert!(!no_line.has_rewind_base(), "缺续播行 ⇒ 没有基准");
        let mut no_scene = base.clone();
        no_scene.scene_id = None;
        assert!(!no_scene.has_rewind_base(), "缺场景 ⇒ 没有基准");
        let mut empty_scene = base;
        empty_scene.scene_id = Some(String::new());
        assert!(!empty_scene.has_rewind_base(), "空场景串 ⇒ 没有基准");
    }
}

/// 红底的几何与像素拼图（`SpriteDraw::solid` 圆角矩形，enhancement）。
///
/// 单独一个测试模块而不是塞进 `rewind_tests`：那边管的是回跳/选中状态，
/// 这边管的是**画出来的矩形与像素**（普通单元测试，零 GPU、零资源）。
#[cfg(test)]
mod bar_tests {
    use super::*;

    // ───────── Backlog 每段一条红底（程序化圆角矩形，enhancement） ─────────

    /// ★ 维护者定稿（2026-12-15，方案 B）：**整段一个圆角条**。
    ///
    /// 两条决策叠在一起：
    ///
    /// | 维护者原话 | 落成的形状 |
    /// |---|---|
    /// | 「全都用同一种大小」 | 宽度恒 472（**不按文字拟合**） |
    /// | 「整段一个圆角条」 | **条数恒 1**（不是每行一条） |
    /// | —— | 高度 = 有字行数 × 行槽高 24（**随段变**） |
    ///
    /// 钉住的四个值（`472` / `88` / `24` / `36` **故意写成字面量**，
    /// 不引用 `BAR_W` / `BAR_X` / `line_height` / `y0`：引用等于「用常量
    /// 断言常量」，把常量改掉测试照样绿，而这里要钉的恰恰是那几个**值**）。
    ///
    /// 变异：把「有字行数」改回「整段行数」⇒ 第 4 组（段尾空槽）那条红。
    #[test]
    fn segment_bar_rects_are_one_per_segment_with_a_fixed_width() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        // 三行都有字，而且宽度差得很大（短行 140 vs 长行 560）：
        // 宽度若跟着文字走，`w` 就会三样；现在必须恒 472。
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        spans[2] = (92.0, 212.0);
        spans[3] = (92.0, 140.0);
        spans[4] = (92.0, 560.0);
        let bars = segment_bar_rects(2..5, &spans, dl);
        assert_eq!(
            bars.len(),
            1,
            "整段一个圆角条：3 行有字 ⇒ **恰好 1 条**（不是 3 条）：{bars:?}"
        );
        let bar = bars[0];
        assert_eq!(bar.w, 472, "红底宽度必须是固定常量 472，不按文字拟合");
        assert_eq!(bar.x, 88, "左缘固定：文字列起点 92 再内缩 4 px");
        assert_eq!(bar.right(), 560, "右缘固定 560（避让 C 组按钮 566）");
        assert_eq!(bar.y, 36 + 24 * 2, "上缘 = 第一个有字行的行盒上缘");
        assert_eq!(bar.h, 72, "高度 = 3 行 × 行槽高 24（**随段变**，不是 24）");
        assert_eq!(bar.bottom(), 36 + 24 * 5, "下缘 = 最后一个有字行的行盒下缘");

        // 单行段 ⇒ 同样只有一条，h = 24（不是 0、也不是 48）。
        let one = segment_bar_rects(4..5, &spans, dl);
        assert_eq!(one.len(), 1, "单行段也是一条（一条都不许少）");
        assert_eq!(
            (one[0].y, one[0].h, one[0].w),
            (36 + 24 * 4, 24, 472),
            "单行段：y=132、h=24、w 仍恒 472"
        );

        // 段首/段尾的空槽都不参与上缘与高度（只按有字行算）。
        let mut tail = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        tail[6] = (92.0, 300.0);
        tail[7] = (92.0, 300.0);
        let two = segment_bar_rects(6..9, &tail, dl);
        assert_eq!(two.len(), 1, "两行有字 + 一行空槽 ⇒ 还是一条");
        assert_eq!(
            (two[0].y, two[0].h),
            (36 + 24 * 6, 48),
            "h = 2 × 24 = 48 —— 空槽（第 8 行）不许把高度撑到 72"
        );
    }

    /// 两个**相邻段** ⇒ **两条**，各自按自己的字行数算高，且既不重叠也不合并。
    ///
    /// 这是「整段一个圆角条」最容易出错的邻居情形：若把相邻两段的 rows
    /// 并成一个区间，就会画成一条 h = 72 的大红底（两段被**合并**）；
    /// 若按行画，会变成 3 条。正确 = 2 条，上一条下缘 == 下一条上缘。
    ///
    /// 变异：`segment_bar_rects` 里改成「返回 rows 里每一行各一条」⇒ 条数变 3 ⇒ 红。
    #[test]
    fn two_adjacent_segments_get_two_separate_bars() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        spans[2] = (92.0, 400.0); // 段 A：1 行
        spans[3] = (92.0, 300.0); // 段 B：2 行
        spans[4] = (92.0, 500.0);
        // 生产调用方式就是「一次一段」：两段各调一次。
        let a = segment_bar_rects(2..3, &spans, dl);
        let b = segment_bar_rects(3..5, &spans, dl);
        assert_eq!(a.len(), 1, "段 A 一条");
        assert_eq!(b.len(), 1, "段 B 一条");
        let (a, b) = (a[0], b[0]);
        assert_eq!((a.y, a.h), (36 + 24 * 2, 24), "段 A：y=84、h=24");
        assert_eq!((b.y, b.h), (36 + 24 * 3, 48), "段 B：y=108、h=48");
        assert_eq!(a.w, b.w, "两条同宽（472）—— 宽度不随段变");
        assert_eq!(a.right(), b.right(), "两条右缘都对齐 560");
        assert!(
            a.bottom() <= b.y,
            "两条不许重叠：上一条下缘 {} 必须 ≤ 下一条上缘 {}",
            a.bottom(),
            b.y
        );
        assert_eq!(
            a.h + b.h,
            72,
            "两条加起来正好是一个 3 行段的面积 —— 说明既没漏也没重"
        );
        assert!(
            a.h != b.h,
            "高度按各自的字行数算（24 / 48），不是「两条都取最大值」"
        );
        // 合并成一个区间就会得到 1 条 h=72：这里显式排除那种形状。
        let merged = segment_bar_rects(2..5, &spans, dl);
        assert_eq!(merged.len(), 1, "（对照）合并区间确实只出一条 h=72");
        assert_eq!(merged[0].h, 72);
        assert!(
            merged[0].h != a.h,
            "两条分开画的高度必须区别于合并后那一条"
        );
    }

    /// 页尾空槽**不计入高度**：一条段红底只按有字的行撑高。
    ///
    /// 环缓冲里每一页都是 `[名字行][正文…][页尾空槽]`，空槽的 `span`
    /// 退化成 `(92, 92)`。★ 本轮关键：改成「整段一条」之后，高度是由
    /// **有字行数**算出来的 —— 只要空槽被算进去，一条 2 行段就会多撑
    /// 24 px（红底比字长出小半截）。
    ///
    /// 变异：把 `segment_bar_rects` 里 `if !(x2 > x1) { continue; }` 删掉
    /// （空槽也当有字）⇒ `h` 从 48 变 72、上缘也可能被空槽顶高 ⇒ 本条红。
    #[test]
    fn segment_bar_rects_do_not_count_the_blank_page_tail_slot() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        spans[5] = (92.0, 200.0);
        spans[6] = (92.0, 160.0);
        // 第 7 行是页尾空槽：(92, 92)，不许画、也不许算高。
        let bars = segment_bar_rects(5..8, &spans, dl);
        assert_eq!(bars.len(), 1, "两行有字 ⇒ 一条（空槽不再额外出一条）");
        let bar = bars[0];
        assert_eq!((bar.y, bar.h), (36 + 24 * 5, 48), "y=156、h=48（2 × 24）");
        assert_eq!(
            bar.bottom(),
            dl.y0 as i32 + dl.line_height as i32 * 7,
            "底边只到第 6 行行盒下缘（36 + 24*7 = 204）—— 空槽那 24 px 不许撑进来"
        );
        // 对照：整段行数（含空槽）会是 3 ⇒ 72。这里显式排除那 24 px。
        assert_ne!(bar.h, 72, "高度若按整段行数算就会是 72");

        // 空槽在段**首**时同理：不参与上缘锚点。
        let mut head_blank = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        head_blank[9] = (92.0, 200.0);
        head_blank[10] = (92.0, 160.0);
        let hb = segment_bar_rects(8..11, &head_blank, dl);
        assert_eq!(hb.len(), 1);
        assert_eq!(
            (hb[0].y, hb[0].h),
            (36 + 24 * 9, 48),
            "首行是空槽 ⇒ 上缘锚到第 9 行，高度仍只算 2 行"
        );
    }

    /// 全是空槽的一段 / 空区间 ⇒ **一条红底都没有**。
    ///
    /// 变异：把 `segment_bar_rects` 里 `if !(x2 > x1) { continue; }` 删掉
    /// ⇒ 空槽也会画出来 ⇒ 本条变红。
    #[test]
    fn segment_bar_rects_are_empty_when_the_segment_has_no_text() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        assert!(
            segment_bar_rects(0..3, &spans, dl).is_empty(),
            "全是空槽的段不许画红底"
        );
        assert!(
            segment_bar_rects(0..0, &spans, dl).is_empty(),
            "空区间没有段"
        );
        // 行号越出 spans 的长度（可见行比 17 少）⇒ 也不算有字。
        let mut short = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        short[0] = (92.0, 100.0);
        assert!(
            segment_bar_rects(5..8, &short[..3], dl).is_empty(),
            "越界行没有 span ⇒ 没有字"
        );
    }

    /// ★ 红底右缘与 **C 组按钮**的坐标关系（这条只钉「不许盖住按钮」）。
    ///
    /// C 组是竖排一列，实测矩形全是 `x = 566..588`（23 宽）：
    /// `↰` y=412、`↓` y=370、`↑` y=342（[`crate::modes::adv::ui_buttons`]
    /// 的几何表）。`BS_WIN` 右边是 584，所以「文字列整列宽」若一直顶到
    /// 584，第 12–15 行的红底就会横穿 `↑`/`↓` 两个按钮 —— 所以右缘收到 560。
    ///
    /// 变异：`BAR_RIGHT` 改回 `BS_WIN_RIGHT`(584) ⇒ 相交断言红。
    #[test]
    fn bar_column_clears_the_c_group_buttons_and_stays_inside_bs_win() {
        // 三个字面量（不引用 `BAR_*`）：钉的是**值**。
        assert_eq!(BAR_X, 88, "左缘 88 = 文字列 92 − 4");
        assert_eq!(BAR_RIGHT, 560, "右缘 560 = 按钮左缘 566 − 6（避让值，非排版常数）");
        assert_eq!(BAR_W, 472, "等宽常量 = 560 − 88");

        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        // C 组三个按钮的实测矩形：`(x, y, w, h)`，x 全是 566、23×23。
        const C_GROUP: [(i32, i32, i32, i32); 3] = [
            (566, 342, 23, 23), // ↑（pabtn23）
            (566, 370, 23, 23), // ↓（pabtn22）
            (566, 412, 23, 23), // ↰（pabtn21）
        ];
        let mut max_right = i32::MIN;
        for row in 0..dl.line_cap {
            let bar = bar_rect_for_row(row, dl).expect("17 行全都在 BS_WIN 里");
            max_right = max_right.max(bar.right());
            assert!(
                bar.x >= BS_WIN_LEFT && bar.right() <= BS_WIN_RIGHT as i32,
                "红底必须夹在 BS_WIN 内（x 61..584）：{bar:?}"
            );
            assert!(
                bar.y >= BS_WIN_TOP && bar.bottom() <= BS_WIN_BOTTOM,
                "红底必须夹在 BS_WIN 内（y 7..461）：{bar:?}"
            );
            for (bx, by, bw, bh) in C_GROUP {
                let overlap =
                    bar.right() > bx && bar.x < bx + bw && bar.bottom() > by && bar.y < by + bh;
                assert!(
                    !overlap,
                    "红底不许与 C 组按钮相交（按钮 x={bx}..{}, y={by}..{}）：{bar:?}",
                    bx + bw,
                    by + bh
                );
            }
        }
        assert_eq!(max_right, 560, "所有红底的右缘恒为 560（等宽）");
        assert!(
            max_right < 566,
            "红底右缘 {max_right} 必须严格小于按钮左缘 566"
        );
    }

    // ───────── ★ 程序化圆角矩形（不再切 `pasel.t32` 的像素，enhancement） ─────────

    /// 一条**生产尺寸的单行段**红底：`x = 88`、`w = 472`、`h = 24`。
    ///
    /// 走生产函数 [`segment_bar_rects`]（与真机同一条路径），不是手写
    /// `BarRect`：几何若变了，下面所有像素断言跟着变，不会出现
    /// 「测试还在验旧尺寸」。
    fn prod_rect() -> BarRect {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        spans[0] = (92.0, 500.0);
        let bars = segment_bar_rects(0..1, &spans, dl);
        assert_eq!(bars.len(), 1, "单行段 ⇒ 一条红底");
        bars[0]
    }

    /// 一条**生产尺寸的三行段**红底：`x = 88`、`w = 472`、`h = 72`。
    ///
    /// 「整段一个圆角条」定稿之后，这才是一条红底最常见的尺寸（名字行 +
    /// 2 行正文）。圆角 / 中间实心 / 13 次 solid 这三条像素判据都在它身上验
    /// —— 高度变了，形状不能跟着变差。
    fn prod_segment_rect() -> BarRect {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        for row in 2..5 {
            spans[row] = (92.0, 500.0);
        }
        let bars = segment_bar_rects(2..5, &spans, dl);
        assert_eq!(bars.len(), 1, "三行段 ⇒ 一条红底");
        bars[0]
    }

    /// 把红底精灵栅格化成 `w × h` 的**覆盖图**（单位：红底矩形内的像素）。
    ///
    /// 为什么不用「读贴图像素」：红底现在是纯色四边形（`SpriteDraw::solid`），
    /// 玩家看到某个像素有没有颜色，完全由这些矩形的**并集**决定。
    /// 把并集算出来，就是对「四角是不是圆的 / 中间是不是实心」最直接的断言。
    fn coverage(sprites: &[rt_gfx::SpriteDraw], rect: BarRect) -> Vec<Vec<bool>> {
        let mut grid = vec![vec![false; rect.w as usize]; rect.h as usize];
        for s in sprites {
            assert!(s.solid.is_some(), "覆盖图只接受纯色四边形：{s:?}");
            let (x0, y0) = (s.x as i32 - rect.x, s.y as i32 - rect.y);
            let (sw, sh) = s.size.expect("solid 必须显式给 size");
            for y in y0..y0 + sh as i32 {
                for x in x0..x0 + sw as i32 {
                    if y >= 0 && x >= 0 && (y as u32) < rect.h && (x as u32) < rect.w {
                        grid[y as usize][x as usize] = true;
                    }
                }
            }
        }
        grid
    }

    /// ★ 单行段（键盘 ↑/↓ 选中一行）：仍是**一条**，`h = 24`，
    /// 仍然 13 次 `solid`，四角照样圆 ——「高度随段变」不许把单行段画坏。
    ///
    /// 变异：把 `segment_bar_rects` 的最小高度写成 48（「至少两行」）
    /// ⇒ `h` 断言红。
    #[test]
    fn single_row_segment_still_gets_one_rounded_bar_of_height_24() {
        let rect = prod_rect();
        assert_eq!(
            (rect.x, rect.y, rect.w, rect.h),
            (88, 36, 472, 24),
            "单行段：x=88、y=36、w=472、h=24（四个值都是字面量）"
        );
        let sprites = bar_sprites(rect);
        assert_eq!(sprites.len(), 13, "单行段也是 13 次 solid（与高度无关）");
        let grid = coverage(&sprites, rect);
        assert!(!grid[0][1], "(1,0) 没有像素 —— 单行段四角仍是圆的");
        assert!(!grid[23][1], "(1,23) 没有像素");
        assert!(grid[0][6], "(6,0) 有像素");
        for x in 0..472 {
            assert!(grid[12][x], "中间行（y=12）第 {x} 列必须有像素");
        }
    }

    /// ★ **不再引用 `pasel.t32` 画红底** —— 源码结构 + 精灵两路一起钉。
    ///
    /// 维护者要的是「圆角」，而那张图的左端是「禁止」图标、右端是斜切尖角
    /// （`docs/103` §10.4），九宫格切不出圆角条。所以：
    ///
    /// 1. 生产代码里**不许再出现** `SEL_BAR2_RESOURCE` / `row_bar_surface`；
    /// 2. 红底精灵**全是 `solid`**，一个贴图句柄都没有
    ///    （`texture == TextureId(u32::MAX)` 是 `SpriteDraw::solid` 的哨兵，
    ///    会被 `Renderer` 当纯色画）。
    ///
    /// ⚠ 选项框（`choice`）里 `SEL_BAR2` 照旧用这张贴图 —— 那是**原版行为**
    /// （`0x42803B`），本测试只扫 Backlog 这条 enhancement 路径。
    ///
    /// 变异：把 [`bar_sprites`] 改回 `SpriteDraw::new(贴图句柄, …)`
    /// ⇒ 第一条（句柄哨兵）立刻红。
    #[test]
    fn red_bar_sprites_are_all_solid_and_never_sample_the_pasel_texture() {
        const SRC: &str = include_str!("backlog.rs");
        let cut = SRC.find("#[cfg(test)]").expect("backlog.rs 必须有测试区");
        let prod = &SRC[..cut];
        assert!(
            !prod.contains("SEL_BAR2_RESOURCE"),
            "Backlog 红底不许再取 `pasel.t32`（那是选项框的资源，不是圆角条）"
        );
        assert!(
            !prod.contains("row_bar_surface"),
            "九宫格/三切片拼图路径必须已删干净"
        );
        assert!(
            prod.contains("SpriteDraw::solid"),
            "形状必须由 `SpriteDraw::solid` 程序化绘制"
        );

        let rect = prod_segment_rect();
        let sprites = bar_sprites(rect);
        assert!(!sprites.is_empty(), "一条红底必须至少有一个精灵");
        for s in &sprites {
            assert_eq!(
                s.solid,
                Some(BAR_FILL_RGBA),
                "每个红底精灵都必须是 solid：{s:?}"
            );
            assert_eq!(
                s.texture,
                rt_gfx::TextureId(u32::MAX),
                "红底不许绑任何贴图句柄（`pasel.t32` 已彻底退出）"
            );
            assert_eq!(s.uv, [0.0, 0.0, 1.0, 1.0], "纯色四边形不采样 UV");
            assert_eq!(s.alpha, 255, "不透明度走颜色里的 A=217，不再二次相乘");
            assert!(!s.additive, "红底是普通 alpha 混合，不是加法混合");
        }
        // 颜色：实测 `pasel.t32` 纯色区众数，**字面量断言**（不引用常量 ——
        // 引用就成了「用常量断言常量」，改色测试照样绿）。
        assert_eq!(
            BAR_FILL_RGBA,
            [152, 43, 23, 217],
            "颜色来自 `pasel.t32` 纯色区实测值 (152,43,23,217)"
        );
    }

    /// ★ **四角是圆的**：最外一行的靠边处没有像素，内缩结束处必须有。
    ///
    /// 判据（`radius = 6`，**三行段**生产尺寸 `472×72` —— 高度变了，
    /// 圆角必须仍是 6，不许被「按 h 比例缩放」掉）：
    ///
    /// * `(x+1, y)` / `(x+1, y+h-1)` = `(x+1, y+71)` **没有**像素 —— 左端被圆角切掉；
    /// * `(x+6, y)` **有**像素 —— 弧线的水平切线落在这里；
    /// * 右端同理：`(x+w-2, y)` 空、`(x+w-1-6, y)` 有。
    ///
    /// ⚠ 半径 6 写成**字面量**而不是 `BAR_RADIUS`：要钉的是「半径的值」，
    /// 引用常量等于让「把半径改成 0」这件事测不出来。
    ///
    /// 变异：把 `bar_runs` 里的 `radius_inset` 恒返回 0（即画成直角矩形）
    /// ⇒ 四条「没有像素」断言一起红。
    #[test]
    fn bar_sprites_round_all_four_corners() {
        let rect = prod_segment_rect();
        assert_eq!((rect.w, rect.h), (472, 72), "前提：三行段 472×72");
        let sprites = bar_sprites(rect);
        let grid = coverage(&sprites, rect);
        let px = |x: i32, y: i32| grid[y as usize][x as usize];
        let (w, h) = (rect.w as i32, rect.h as i32);

        // h=72 时四角的具体坐标（字面量）：(1,0) / (1,71) 空，(6,0) 有。
        assert!(!px(1, 0) && !px(1, 71), "h=72：(1,0) 与 (1,71) 都必须没有像素");
        assert!(px(6, 0), "h=72：(6,0) 必须有像素（内缩 6 px 后圆弧开始）");

        for (x, y) in [(1, 0), (1, h - 1), (w - 2, 0), (w - 2, h - 1)] {
            assert!(
                !px(x, y),
                "({x},{y}) 不该有像素 —— 四个角必须是圆的，不是直角"
            );
        }
        for (x, y) in [(6, 0), (6, h - 1), (w - 7, 0), (w - 7, h - 1)] {
            assert!(
                px(x, y),
                "({x},{y}) 必须有像素 —— 内缩 6 px 之后圆弧就该开始"
            );
        }
        // 圆角之外（`x = radius..w-radius`）在最外一行必须是满的：
        // 否则就不是「圆角矩形」，而是「四周都缩了一圈」。
        for x in 6..(w - 6) {
            assert!(px(x, 0), "最外一行第 {x} 列必须在圆角条里");
            assert!(px(x, h - 1), "最下一行第 {x} 列必须在圆角条里");
        }
    }

    /// ★ **中间是实心**：`y = 36`（`h = 72` 的行中）整行 472 列**一个不差**都有像素。
    ///
    /// 这条同时钉住「中间一整块」这个推荐形状：中段由**一次**整宽 `solid`
    /// 铺满（不是逐行内缩拼出来的，那样 72 px 高就要 72 次调用）。
    ///
    /// 变异：把中间那块改成 `BAR_RADIUS..h-BAR_RADIUS` 开区间（少画 2 行）
    /// ⇒ 本条红。
    #[test]
    fn bar_sprites_fill_the_middle_row_edge_to_edge() {
        let rect = prod_segment_rect();
        assert_eq!(rect.h, 72, "前提：三行段 h=72 ⇒ 行中是 y+36");
        let grid = coverage(&bar_sprites(rect), rect);
        let w = rect.w as i32;
        for x in 0..w {
            assert!(
                grid[36][x as usize],
                "中间行（y+36）第 {x} 列必须有像素：红底中段是实心的"
            );
        }
        // 上下对称：第 0 行与第 h-1 行的覆盖必须逐列相同（镜像内缩）。
        for x in 0..w {
            assert_eq!(
                grid[0][x as usize],
                grid[(rect.h - 1) as usize][x as usize],
                "第 {x} 列在首行与末行的覆盖必须一致（上下四角对称）"
            );
        }
    }

    /// ★ 形状 = **中间一整块 + 上下各 `radius` 行**，共 `1 + 2*radius` 次
    /// `solid`（半径 6 ⇒ **13 次/条，与高度无关**：单行段 24 高、三行段
    /// 72 高都是 13 次）。
    ///
    /// 三种错误实现会被这条挡住：
    ///
    /// 1. 逐行画满 72 行（72 次/条）—— 次数断言红；
    /// 2. 每条带互相重叠（同色叠加在 alpha 217 下会变深）—— 面积断言红；
    /// 3. 画到矩形外（会把下一行的红底顶掉 / 盖住 C 组按钮）—— 越界断言红。
    ///
    /// 变异：`BAR_RADIUS` 改 8 ⇒ 次数变 17 ⇒ 本条红（同时圆角测试也会红）。
    #[test]
    fn bar_sprites_use_one_big_quad_plus_two_radius_bands() {
        let rect = prod_segment_rect();
        let sprites = bar_sprites(rect);
        assert_eq!(
            sprites.len(),
            13,
            "半径 6 ⇒ 中间 1 块 + 上下各 6 行 = 13 次 solid（逐行画就是 72 次）"
        );

        // 中段那一块：整宽、高 h-2r = 60、从 y+r 开始。
        let big = sprites
            .iter()
            .find(|s| s.size.expect("solid 有尺寸").1 > 1.0)
            .expect("必须有一块中间整块");
        assert_eq!(big.x as i32, rect.x, "中间块必须整宽（左缘贴齐）");
        assert_eq!(
            big.size.expect("有尺寸"),
            (rect.w as f32, (rect.h as i32 - 2 * 6) as f32),
            "中间块 = 472 × 60（h=72 − 2×6）"
        );
        assert_eq!(
            big.size.expect("有尺寸").1,
            60.0,
            "三行段的中间整块高 60（字面量）"
        );
        assert_eq!(big.y as i32, rect.y + 6, "中间块从 y + radius 开始");

        // 其余全是 1 px 高的行带。
        assert_eq!(
            sprites
                .iter()
                .filter(|s| s.size.expect("有尺寸").1 == 1.0)
                .count(),
            12,
            "上下两端各 radius 行、每行一条 1 px 带"
        );

        // 面积：并集面积必须等于各条带面积之和（不重叠），且小于整个矩形
        // （四角被切掉了）。
        let grid = coverage(&sprites, rect);
        let covered: usize = grid.iter().flatten().filter(|v| **v).count();
        let sum: usize = sprites
            .iter()
            .map(|s| {
                let (sw, sh) = s.size.expect("有尺寸");
                (sw as usize) * (sh as usize)
            })
            .sum();
        assert_eq!(
            covered, sum,
            "条带之间不许重叠（同色重叠会在 alpha 217 上叠得更深）"
        );
        assert!(
            covered < (rect.w * rect.h) as usize,
            "四角必须被切掉：覆盖面积必须小于整块 472×24"
        );
        // 越界：每条带都必须夹在红底矩形里。
        for s in &sprites {
            let (sw, sh) = s.size.expect("有尺寸");
            assert!(
                s.x as i32 >= rect.x
                    && s.y as i32 >= rect.y
                    && s.x as i32 + sw as i32 <= rect.right()
                    && s.y as i32 + sh as i32 <= rect.bottom(),
                "条带越出红底矩形：{s:?}"
            );
        }
    }

    /// 退化情形：零尺寸 ⇒ 一条都不画；矮条/窄条把半径夹到 `h/2` / `w/2`
    /// 之后仍然**不越界、不算出负宽**。
    ///
    /// 变异：`bar_runs` 里删掉 `.min(h / 2).min(w / 2)` ⇒ 窄条会得到负宽，
    /// `w as u32` 溢出成一个巨大矩形 ⇒ 越界断言红。
    #[test]
    fn bar_runs_clamp_the_radius_on_tiny_bars() {
        let zero = |w: u32, h: u32| BarRect { x: 0, y: 0, w, h };
        assert!(bar_runs(zero(0, 24)).is_empty(), "宽度 0 ⇒ 一条不画");
        assert!(bar_runs(zero(472, 0)).is_empty(), "高度 0 ⇒ 一条不画");

        for (w, h) in [(472u32, 24u32), (10, 24), (472, 4), (7, 3), (2, 2)] {
            let rect = zero(w, h);
            for run in bar_runs(rect) {
                assert!(run.w > 0 && run.h > 0, "({w}×{h}) 出现了零尺寸条带：{run:?}");
                assert!(
                    run.x >= rect.x
                        && run.y >= rect.y
                        && run.x + run.w as i32 <= rect.right()
                        && run.y + run.h as i32 <= rect.bottom(),
                    "({w}×{h}) 条带越界：{run:?}"
                );
            }
        }
        // 半径被夹到 h/2：4 px 高的条 ⇒ 半径 2 ⇒ 1 + 2*2 = 5 次。
        assert_eq!(
            bar_runs(zero(472, 4)).len(),
            4,
            "4 px 高时半径夹到 2(= h/2)、中间块高 0 ⇒ 只剩 4 条行带"
        );
    }
}

/// `var1+9496` 的 history 区 → [`Backlog::restore_saved`]（`docs/120`）。
#[cfg(test)]
mod restore_saved_tests {
    use super::*;

    fn saved(
        slots: &[(usize, &[u8])],
        wrapped: bool,
        write: u32,
        read: u32,
    ) -> fmt_save::SavedHistory {
        let mut all = vec![Vec::new(); RING];
        for (i, text) in slots {
            all[*i] = text.to_vec();
        }
        fmt_save::SavedHistory {
            wrapped,
            write,
            read,
            slots: all,
            large_bits: [0u8; fmt_save::VAR1_HISTORY_BITS_LEN],
        }
    }

    #[test]
    fn restore_saved_round_trips_text_bits_cursors_and_builds_segments() {
        let mut h = saved(
            &[
                (95, b"\\c(0)A"),
                (96, b"\\c(0)B"),
                (98, b"\\c(0)C"),
                (99, b"\\c(0)D"),
            ],
            true,
            95,
            7,
        );
        // 字体位：槽 96 置位（13 B 的 byte 12 bit 0 = 96/8, 96%8）。
        h.large_bits[12] = 1;
        let mut b = Backlog::new();
        b.restore_saved(&h, true);
        assert_eq!(b.cursors(), (95, 7, true), "wrapped/write/read 原样恢复");
        assert_eq!(b.len(), 100, "回绕后 len = RING");
        assert_eq!(b.oldest_ordinal(), 0, "total_rows 重锚 = len（最旧行序号 0）");
        assert_eq!(b.ordinal_of_slot(95), Some(0), "时间顺序最旧 = write");
        assert_eq!(b.ordinal_of_slot(94), Some(99), "write 前一个是最后一行");
        assert_eq!(b.large(96), FontSize::Large, "大字位来自 var1+51612 的 13 B");
        assert_eq!(b.large(95), FontSize::Small);
        assert_eq!(b.current_size(), FontSize::Large, "当前大字开关 = var1+9289");
        assert_eq!(b.snapshot_count(), 0, "var1 没有页快照可恢复");
        assert!(b.page_snapshot_at_or_before(0).is_none(), "恢复行没有快照 ⇒ 不能回跳");
        let hist = b.history();
        assert_eq!(hist.len(), 100);
        assert_eq!(hist[0], ("\\c(0)A".to_owned(), false), "时间序首行 = 槽 95");
        assert_eq!(hist[1], ("\\c(0)B".to_owned(), true), "时间序第 2 行 = 槽 96（大字位）");
        assert_eq!(hist[2], (String::new(), false), "槽 97 空槽是页尾分隔");
        assert_eq!(hist[3], ("\\c(0)C".to_owned(), false));
        assert_eq!(hist[4], ("\\c(0)D".to_owned(), false));
        assert_eq!(hist[99], (String::new(), false));
        // 段号（enhancement）：空槽结束一段。95..=97 一段，98..=0 一段。
        assert_eq!(b.slot_page[95], 0);
        assert_eq!(b.slot_page[96], 0);
        assert_eq!(b.slot_page[97], 0);
        assert_eq!(b.slot_page[98], 1);
        assert_eq!(b.slot_page[99], 1);
        assert_eq!(b.slot_page[0], 1, "槽 0 是空槽（页尾分隔），仍记在上一段");
        // 追加一行：写在 write=95（覆盖最旧的 A）；current_large=true ⇒ 大字位真。
        b.push_line("E");
        assert_eq!(b.cursors().0, 96);
        assert_eq!(b.large(95), FontSize::Large);
        assert_eq!(b.next_row_ordinal(), 101, "total_rows 100 → 101");
        assert_eq!(b.ordinal_of_slot(95), Some(100), "新行绝对序号 = 100");
        let after = b.history();
        assert_eq!(after[0], ("\\c(0)B".to_owned(), true), "最旧行滚到槽 96");
        assert_eq!(after[99], ("\\c(0)E".to_owned(), true), "新行在时间序末尾（槽 95）");
    }

    #[test]
    fn restore_saved_without_wrap_uses_write_as_length_and_open_reads_from_zero() {
        let h = saved(
            &[(0, b"\\c(0)a"), (1, b"\\c(0)b"), (2, b"\\c(0) ")],
            false,
            3,
            2,
        );
        let mut b = Backlog::new();
        b.restore_saved(&h, false);
        assert_eq!(b.cursors(), (3, 2, false));
        assert_eq!(b.len(), 3);
        assert!(!b.is_empty());
        assert_eq!(b.next_row_ordinal(), 3);
        assert_eq!(b.history().len(), 3);
        assert_eq!(b.history()[2].0, "\\c(0) ", "只剩 \\c(0) 空白的槽也原样保留文本");
        // 未回绕 open（sub_425BA0）：read = write.saturating_sub(18) = 0。
        assert!(b.open());
        assert_eq!(b.cursors().1, 0);
        assert_eq!(
            b.visible_lines(),
            vec!["\\c(0)a".to_owned(), "\\c(0)b".to_owned(), "\\c(0) ".to_owned()]
        );
        // 只剩 \c(0)/空白的槽算空槽（rewind::blank_rows 同一判据）；它是页尾分隔，
        // 仍属于上一段。
        assert_eq!(b.slot_page[0], 0);
        assert_eq!(b.slot_page[1], 0);
        assert_eq!(b.slot_page[2], 0, "末尾的空白槽仍属于上一段");
        assert!(b.page_seq >= 1, "page_seq 必须越过已用的段号（下一新页不复用 0）");
    }
}
