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
//! 注：本模块当前尚未接入 `modes/adv/mod.rs`，故部分方法先以 `#[allow(dead_code)]` 保留。

#![allow(dead_code, reason = "Backlog 已实现，将在后续步骤接入 modes/adv/mod.rs")]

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
        self.snapshots
            .iter()
            .rev()
            .find(|snap| snap.row_ordinal <= ordinal)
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
    /// 绝对序号（`total_rows`）**不减**：截断只丢弃「未来」，不改变
    /// 已发生行的编号，否则快照里的 `row_ordinal` 全部要重算。
    ///
    /// 返回实际保留的行数。
    pub(crate) fn truncate_through(&mut self, keep: usize) -> usize {
        let oldest = self.oldest_ordinal();
        let all = self.history();
        let keep = keep.min(all.len());
        for i in 0..keep {
            self.slots[i] = all[i].0.clone();
            self.large_bits[i] = all[i].1;
        }
        for i in keep..Self::RING {
            self.slots[i].clear();
            self.large_bits[i] = false;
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

    /// 向上翻一行（`sub_425970`，PageUp）。
    ///
    /// 移动成功返回 `true`；已在最旧边界（`0` 或 `(write + 1) % 100` / `write`）时保持不动并返回 `false`。
    pub(crate) fn prev(&mut self) -> bool {
        let old = self.read;
        let next = if old == 0 {
            if self.wrapped {
                Self::RING - 1
            } else {
                0
            }
        } else {
            old - 1
        };

        if self.wrapped && next == self.write {
            return false;
        }
        self.read = next;
        self.read != old
    }

    /// 向上翻**还会不会动**（只读，不改游标）—— C 组 `↑` 按钮的禁用判据。
    ///
    /// # 为什么要单独一个只读谓词，而不是「调一次 `prev()` 看返回值」
    ///
    /// 因为 `prev()` 会移动游标。按钮状态是**每帧**都要重算的
    /// （`AdvScene::button_states` → `push_buttons`），拿它去试探就会
    /// 每帧翻一行 —— 玩家看到的画面会自己滚动。
    ///
    /// # 与原版判据的对应
    ///
    /// `docs/93` §4.4 第 3 步：进入 Backlog 时 `↑` 槽 `flags[1]` 按
    /// 「历史是否超过 1 页」置 `0x40`（可滚 + 长按连发）或 `4`（禁用，显 `pabtn22b`）。
    /// 等价说法就是「`prev()` 还能不能前进一格」，所以这里与 [`Backlog::prev`]
    /// 的边界判断**必须逐步一致**（有 `can_prev_next_agree_with_real_moves` 钉住）。
    pub(crate) fn can_prev(&self) -> bool {
        if self.is_empty() {
            return false;
        }
        let old = self.read;
        let next = if old == 0 {
            if self.wrapped {
                Self::RING - 1
            } else {
                0
            }
        } else {
            old - 1
        };
        if self.wrapped && next == self.write {
            return false;
        }
        next != old
    }

    /// 向下翻**还会不会动**（只读，不改游标）—— C 组 `↓` 按钮的禁用判据。
    ///
    /// 进入 Backlog 时游标已经停在最新一端，所以原版 `flags[2]` 一进来就是 `4`
    /// （`docs/93` §4.4 第 3 步）⇒ 玩家看到的 `↓` 是**灰的**
    /// （`pabtn23b`）。边界判断与 [`Backlog::next`] 逐步一致。
    pub(crate) fn can_next(&self) -> bool {
        if self.is_empty() {
            return false;
        }
        let old = self.read;
        let cand = (old + 1) % Self::RING;
        if cand == self.write {
            return false;
        }
        if self.wrapped {
            if self.write == (cand + VISIBLE_LINES) % Self::RING {
                return false;
            }
        } else if self.write <= cand + VISIBLE_LINES {
            return false;
        }
        cand != old
    }

    /// 向下翻一行（`sub_425A70`，PageDown）。
    ///
    /// 移动成功返回 `true`；到达 `write` 或 `read + 17` 底部边界时保持不动并返回 `false`。
    pub(crate) fn next(&mut self) -> bool {
        let old = self.read;
        let cand = (old + 1) % Self::RING;
        if cand == self.write {
            return false;
        }
        if self.wrapped {
            if self.write == (cand + VISIBLE_LINES) % Self::RING {
                return false;
            }
        } else if self.write <= cand + VISIBLE_LINES {
            return false;
        }
        self.read = cand;
        true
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

// ─────────────── 段高亮红底（`pasel.t32` 九宫格，enhancement） ───────────────

/// 红底相对**段内文字矩形**的横向内边距（px）。
///
/// ⚠ 这是**审美选择**，不是逆向出来的常数：原版没有 Backlog 高亮这回事
/// （回跳/高亮整套都是 enhancement，见 `docs/103`）。取 4 px 是因为
/// 红条左右各露出一小圈底衬才像「选项那种整块高亮」，正好也把
/// `pasel.t32` 左帽（24 px 抗锯齿圆角）最外侧那一两像素的柔边带出去，
/// 不至于让圆角被字的墨迹压住。
pub(crate) const BAR_PAD_X: i32 = 4;

/// 上下内边距（px）。同样是**审美选择**。
///
/// 行高 24、字形实际高度约 20 ⇒ 上下各 2 px 就是「字在条子里居中」，
/// 而且 `pasel.t32` 的上/下各 1 px 是 alpha 255 的不透明描边（y=0 / y=24），
/// 留 2 px 才不会让描边紧贴字的顶/底。
pub(crate) const BAR_PAD_Y: i32 = 2;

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

/// 「当前高亮的段」该垫一条多大的红底。
///
/// # 几何：段文字矩形 + 内边距（不另算一套度量）
///
/// * 横向：`spans[row]` 是此刻**真的画出来的字**的范围
///   （[`crate::adv_text::body_row_spans`]，与绘制同一套 `advance` 累加），
///   段 = 这些行的并集 ⇒ `[min x1, max x2)`；
/// * 纵向：`rows` 里**有字**的首/末画布行，行盒取自
///   [`crate::adv_driver::DialogueLayout::BACKLOG`]（`y0 + 24k`），
///   所以「画在哪」与「红底垫在哪」不可能错开一格。
///
/// 没有字的行（页尾空槽 / 纯转义行，`spans[row]` 退化成 `x1 == x2`）
/// **不参与并集**：否则页尾那个空槽会把红底往下多撑 24 px。
///
/// # 为什么 `None`
///
/// `rows` 为空 / 全是空行 ⇒ 没有「段」可垫 ⇒ 一个像素都不画。
/// 没有悬停、也没有键盘选中时
/// [`crate::modes::adv::AdvScene::backlog_highlight_rows`] 返回 `None`，
/// 红底自然也不存在（维护者：「这个光标**应该是不存在**才对」）。
///
/// # 夹到 `BS_WIN`
///
/// 内边距加完可能越出 `pabwin.t32`（40 px 大字的一行本来就能顶到 584），
/// 这里按窗口四条边夹一次 —— 夹完若退化（宽或高 <= 0）也不画。
pub(crate) fn segment_bar_rect(
    rows: core::ops::Range<usize>,
    spans: &[(f32, f32)],
    layout: crate::adv_driver::DialogueLayout,
) -> Option<BarRect> {
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    let mut first: Option<usize> = None;
    let mut last = 0usize;
    for row in rows {
        let Some(&(x1, x2)) = spans.get(row) else {
            continue;
        };
        // 没有字（页尾空槽 / 纯转义行）⇒ 不参与并集，也不撑高。
        if !(x2 > x1) {
            continue;
        }
        if first.is_none() {
            first = Some(row);
        }
        last = row;
        left = left.min(x1);
        right = right.max(x2);
    }
    let first = first?;

    let line_h = layout.line_height as i32;
    let top = layout.y0 as i32 + line_h * first as i32;
    let bottom = layout.y0 as i32 + line_h * (last as i32 + 1);

    // 字形范围向外取整到像素，再各加内边距：这样「红底一定包住墨迹」，
    // 不会因为 advance 是 f32 而漏掉右边缘那半个像素。
    let x1 = left.floor() as i32 - BAR_PAD_X;
    let x2 = right.ceil() as i32 + BAR_PAD_X;
    let y1 = top - BAR_PAD_Y;
    let y2 = bottom + BAR_PAD_Y;

    let x1 = x1.max(BS_WIN_LEFT);
    let x2 = x2.min(BS_WIN_RIGHT as i32);
    let y1 = y1.max(BS_WIN_TOP);
    let y2 = y2.min(BS_WIN_BOTTOM);
    if x2 <= x1 || y2 <= y1 {
        return None;
    }
    Some(BarRect {
        x: x1,
        y: y1,
        w: (x2 - x1) as u32,
        h: (y2 - y1) as u32,
    })
}

/// `pasel.t32`（375×25）实测可用的三段横向切片，下标都是**源图像素列**。
///
/// 依据（`docs/103` §10 的探针表）：这张图**内部不均匀**，
/// 整张拉伸会把 `x≈120..245` 那道横向高光鼓包和右侧斜切拉成一片糊。
///
/// | 名字 | 列范围 | 内容 |
/// |---|---|---|
/// | [`BAR_LEFT_CAP`] | `[0, 24)` | 抗锯齿圆角 + 竖向高光（唯一允许出现在左端的） |
/// | [`BAR_FLAT`] | `[250, 350)` | 纯色 `152,43,23,217`（±1~2 抖动）⇒ **唯一可平铺段** |
/// | [`BAR_RIGHT_CAP`] | `[350, 375)` | 亮度回升 + 10 px 斜切收尾 |
pub(crate) const BAR_LEFT_CAP: (u32, u32) = (0, 24);
pub(crate) const BAR_FLAT: (u32, u32) = (250, 350);
pub(crate) const BAR_RIGHT_CAP: (u32, u32) = (350, 375);

/// 纵向三段：上/下各 1 px 是 alpha 255 的不透明描边，中间取一行平铺。
pub(crate) const BAR_TOP_ROW: u32 = 0;
pub(crate) const BAR_MID_ROW: u32 = 12;
pub(crate) const BAR_BOTTOM_ROW: u32 = 24;

/// 把 `pasel.t32`（375×25）按**九宫格**拼成 `w × h` 的红底。
///
/// # 为什么必须九宫格，不许整张拉伸
///
/// 这张图是「选项那一行」的实心红条（375×25），**内部不均匀**：
/// 左端是抗锯齿圆角 + 竖向高光，中段偏左有一道横向高光鼓包（R 从 152 爬到
/// 254），右端亮度回升并以 10 px 斜切收尾。整张缩放到段宽（最短的一段只有
/// 几十 px）会把圆角压成一条竖线、把斜切糊成噪点 —— 维护者要的是
/// 「像选项那种整块高亮」，不是一块红色糊糊。
///
/// # 映射规则（逐像素拷贝，没有任何插值/缩放）
///
/// ```text
/// 列：x < 24        → 源 x            （左帽，原样）
///     x + 25 >= w   → 350 + (x-(w-25))（右帽，右侧对齐 ⇒ 斜切收尾保留）
///     其余          → 250 + ((x-24) % 100)（中段**平铺**，周期 100）
/// 行：y == 0        → 源 y=0          （1 px 不透明描边）
///     y == h-1      → 源 y=24         （1 px 不透明描边）
///     其余          → 源 y=12         （纯色行平铺，行高随意）
/// ```
///
/// 宽度不够（`w <= 49`）时右帽左移与左帽相接，**只截取不压缩**；
/// `w <= 24` 时直接截左帽的前 `w` 列。
///
/// 返回 `None`：源图不是实测的 375×25（或更小），或 `w`/`h` 为 0。
pub(crate) fn nine_slice_bar(
    src: &fmt_image::Surface,
    w: u32,
    h: u32,
) -> Option<fmt_image::Surface> {
    if w == 0 || h == 0 {
        return None;
    }
    if src.width < BAR_RIGHT_CAP.1 || src.height <= BAR_BOTTOM_ROW {
        return None;
    }
    let (cap_l, cap_r) = (BAR_LEFT_CAP.1, BAR_RIGHT_CAP.1 - BAR_RIGHT_CAP.0);
    let flat_len = BAR_FLAT.1 - BAR_FLAT.0;
    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..h {
        let sy = if y == 0 {
            BAR_TOP_ROW
        } else if y + 1 == h {
            BAR_BOTTOM_ROW
        } else {
            BAR_MID_ROW
        };
        for x in 0..w {
            let sx = if w <= cap_l || x < cap_l {
                // 左帽；比左帽还窄时截前几列（绝不压缩圆角）。
                x
            } else if x + cap_r >= w {
                // 右帽右侧对齐（含 `w` 刚好放下左右两帽的退化情形）。
                BAR_RIGHT_CAP.0 + (x - (w - cap_r))
            } else {
                BAR_FLAT.0 + (x - cap_l) % flat_len
            };
            let si = ((sy as usize) * (src.width as usize) + (sx as usize)) * 4;
            let di = ((y as usize) * (w as usize) + (x as usize)) * 4;
            pixels[di..di + 4].copy_from_slice(&src.pixels[si..si + 4]);
        }
    }
    Some(fmt_image::Surface {
        width: w,
        height: h,
        pixels,
    })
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

}

/// 段高亮红底的几何与九宫格拼图（`pasel.t32`，enhancement）。
///
/// 单独一个测试模块而不是塞进 `rewind_tests`：那边管的是回跳/选中状态，
/// 这边管的是**画出来的矩形与像素**（普通单元测试，零 GPU、零资源）。
#[cfg(test)]
mod bar_tests {
    use super::*;

    // ───────── Backlog 段高亮红底（`pasel.t32` 九宫格，enhancement） ─────────

    /// 段高亮红底 = **该段文字矩形 + 内边距**（左/右 4、上/下 2）。
    ///
    /// 四个数各一条断言：任何一条变了（比如左右取 2、上下取 0），
    /// 维护者看到的红条就会「贴字」或「离字太远」。
    ///
    /// 变异：`BAR_PAD_X` 改成别的值 / `segment_bar_rect` 用整行宽条
    /// ⇒ 左右两条断言立刻红。
    #[test]
    fn segment_bar_rect_pads_the_segment_text_box_by_four_and_two() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        // 第 2、3 行有字，宽度不同 —— 段矩形取并集 `[92, 212)`。
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        spans[2] = (92.0, 212.0);
        spans[3] = (92.0, 140.0);
        let bar = segment_bar_rect(2..4, &spans, dl).expect("段里有字 ⇒ 必须有红底");
        // ⚠ 这四条里的 `4` / `2` **故意写成字面量**，不引用 `BAR_PAD_X` /
        // `BAR_PAD_Y`：引用了就等于「用常量断言常量」，把常量改成 2 / 0
        // 测试照样绿。要钉住的恰恰是「内边距是 4 / 2 这个**值**」。
        assert_eq!(bar.x, 92 - 4, "左内边距必须正好 4 px");
        assert_eq!(bar.right(), 212 + 4, "右内边距必须正好 4 px");
        assert_eq!(
            bar.y,
            (dl.y0 as i32 + dl.line_height as i32 * 2) - 2,
            "上内边距必须正好 2 px（行盒上缘 36 + 24*2）"
        );
        assert_eq!(
            bar.bottom(),
            (dl.y0 as i32 + dl.line_height as i32 * 4) + 2,
            "下内边距必须正好 2 px（末行行盒下缘 36 + 24*4）"
        );
    }

    /// 页尾空槽**不撑高**红底：只按有字的行算并集。
    ///
    /// 环缓冲里每一页都是 `[名字行][正文…][页尾空槽]`，空槽的 `span`
    /// 退化成 `(92, 92)`。若把它也算进并集，红条会往下多出整整 24 px ——
    /// 玩家看到的是「高亮带底下空了一大截」。
    #[test]
    fn segment_bar_rect_does_not_take_the_blank_page_tail_slot() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let mut spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        spans[5] = (92.0, 200.0);
        spans[6] = (92.0, 160.0);
        // 第 7 行是页尾空槽：(92, 92)，不许参与并集。
        let bar = segment_bar_rect(5..8, &spans, dl).expect("段里有字 ⇒ 必须有红底");
        assert_eq!(
            bar.bottom(),
            dl.y0 as i32 + dl.line_height as i32 * 7 + 2,
            "空槽不参与并集：红底底边只到第 6 行行盒下缘（204）+ 2"
        );
    }

    /// 全是空槽的一段 / 空区间 ⇒ **一条红底都不画**。
    ///
    /// 变异：把 `segment_bar_rect` 里 `if !(x2 > x1) { continue; }` 删掉
    /// ⇒ 空槽也会给出 `x == 92` 的退化并集 ⇒ 本条变红（画出了一条空的红带）。
    #[test]
    fn segment_bar_rect_is_none_when_the_segment_has_no_text() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let spans = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        assert_eq!(
            segment_bar_rect(0..3, &spans, dl),
            None,
            "全是空槽的段不许画红底"
        );
        assert_eq!(segment_bar_rect(0..0, &spans, dl), None, "空区间没有段");
        // 行号越出 spans 的长度（可见行比 17 少）⇒ 也不算有字。
        let mut short = vec![(dl.x as f32, dl.x as f32); dl.line_cap];
        short[0] = (92.0, 100.0);
        assert_eq!(
            segment_bar_rect(5..8, &short[..3], dl),
            None,
            "越界行没有 span ⇒ 没有字"
        );
    }

    /// 造一张**和实测 `pasel.t32` 同构**的假源图（375×25），用可辨认标记
    /// 取代真实像素，这样「拼出来的每一列到底来自源图哪一段」可以逐像素断言。
    ///
    /// | 源列 | R 通道标记 | 含义 |
    /// |---|---|---|
    /// | `< 24` | `x` 本身（0..23） | 左帽（圆角 + 竖向高光） |
    /// | `24..120` | `0xDD` | 左帽与高光之间（**不可平铺**） |
    /// | `120..246` | `0xBB` | 那道**横向高光鼓包**（**绝不许被拉进中段**） |
    /// | `246..350` | `0xAA` | 纯色平铺区（实测 `152,43,23` 那一段） |
    /// | `>= 350` | `0xE0 + (x-350)` | 右帽（亮度回升 + 斜切） |
    ///
    /// G 通道记「这一行是第几类行」：`y=0` → 1（上描边）、`y=24` → 2（下描边）、
    /// 其余 → 0（中间平铺行）。
    fn synthetic_pasel() -> fmt_image::Surface {
        let (w, h) = (375u32, 25u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let row_tag = if y == BAR_TOP_ROW {
                1
            } else if y == BAR_BOTTOM_ROW {
                2
            } else {
                0
            };
            for x in 0..w {
                let r = if x < BAR_LEFT_CAP.1 {
                    x as u8
                } else if x < 120 {
                    0xDD
                } else if x < 246 {
                    0xBB
                } else if x < BAR_FLAT.1 {
                    0xAA
                } else {
                    0xE0 + (x - BAR_RIGHT_CAP.0) as u8
                };
                let i = ((y * w + x) * 4) as usize;
                pixels[i] = r;
                pixels[i + 1] = row_tag;
                pixels[i + 2] = 0;
                pixels[i + 3] = if row_tag == 0 { 217 } else { 255 };
            }
        }
        fmt_image::Surface {
            width: w,
            height: h,
            pixels,
        }
    }

    fn pixel(s: &fmt_image::Surface, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * s.width + x) * 4) as usize;
        [
            s.pixels[i],
            s.pixels[i + 1],
            s.pixels[i + 2],
            s.pixels[i + 3],
        ]
    }

    /// 九宫格拼出来的红底：左右帽原样、**中段只许来自平铺区 `[250,350)`**、
    /// 上/下各 1 px 描边、中间行取源 `y=12`。
    ///
    /// 这条同时排掉三种错误实现：
    ///
    /// 1. 整张拉伸（段宽 ≠ 375 时中段必然出现插值/非平铺像素）；
    /// 2. 中段取 `x=120..245` 那道高光鼓包（会命中 `0xBB`）；
    /// 3. 纵向整张缩放（上/下描边行不会是源 `y=0` / `y=24` 的原样）。
    ///
    /// 变异：把中段源起点从 `BAR_FLAT.0` 改成 `BAR_LEFT_CAP.1`（24）
    /// ⇒ 中段像素变成 `0xDD`/`0xBB`，第二条断言立刻红。
    #[test]
    fn nine_slice_bar_tiles_the_flat_region_and_never_stretches_the_highlight() {
        let src = synthetic_pasel();
        let (w, h) = (200u32, 60u32);
        let bar = nine_slice_bar(&src, w, h).expect("375×25 的源图必须能拼");
        assert_eq!((bar.width, bar.height), (w, h));

        // ① 左帽原样（源列 0..24），② 右帽右侧对齐（源列 350..375）。
        assert_eq!(pixel(&bar, 0, 30)[0], 0, "最左一列必须是源 x=0");
        assert_eq!(pixel(&bar, 23, 30)[0], 23, "第 24 列必须是源 x=23");
        assert_eq!(
            pixel(&bar, w - 1, 30)[0],
            0xE0 + 24,
            "最右一列必须是源 x=374（斜切收尾保留）"
        );
        assert_eq!(pixel(&bar, w - 25, 30)[0], 0xE0, "右帽左端 = 源 x=350");

        // ③ ★ 中段**每一列**都必须来自平铺区（`0xAA`），绝不许是插值，
        //    也绝不许把 `x=120..245` 那道高光鼓包（`0xBB`）拉进来。
        for x in BAR_LEFT_CAP.1..(w - 25) {
            assert_eq!(
                pixel(&bar, x, 30)[0],
                0xAA,
                "中段第 {x} 列必须来自平铺区 [250,350)，不许插值/拉伸"
            );
        }
        assert!(
            bar.pixels.chunks(4).all(|p| p[0] != 0xBB),
            "整条红底里一个高光鼓包像素都不许出现（说明没有被横向拉伸）"
        );
        // ④ 平铺周期 100：x=24 与 x=124 同源。
        assert_eq!(
            pixel(&bar, BAR_LEFT_CAP.1, 30),
            pixel(&bar, BAR_LEFT_CAP.1 + 100, 30),
            "中段必须是 100 px 周期的平铺"
        );

        // ⑤ 纵向：首/末 1 px 描边取源 y=0 / y=24，其余取 y=12。
        assert_eq!(pixel(&bar, 30, 0)[1], 1, "上边 1 px 必须原样取源 y=0");
        assert_eq!(pixel(&bar, 30, h - 1)[1], 2, "下边 1 px 必须原样取源 y=24");
        assert_eq!(pixel(&bar, 30, 1)[1], 0, "第 2 行起取中间平铺行 y=12");
        assert_eq!(pixel(&bar, 30, h - 2)[1], 0, "倒数第 2 行也是中间平铺行");
        assert_eq!(pixel(&bar, 30, 0)[3], 255, "上描边 alpha 255");
        assert_eq!(pixel(&bar, 30, 30)[3], 217, "中间行 alpha 217");
    }

    /// 段很窄时**截取**而不是压缩：`w <= 24` 取左帽前 `w` 列，
    /// `24 < w < 49` 时右帽左移与左帽相接。
    ///
    /// 变异：把 `w <= cap_l` 那一支改成按比例缩放 `x * 375 / w`
    /// ⇒ 第一条断言（源列 x 本身）立刻红。
    #[test]
    fn nine_slice_bar_truncates_a_narrow_segment_instead_of_squeezing_it() {
        let src = synthetic_pasel();
        // 比左帽还窄：只取左帽前 10 列，源列 == 输出列。
        let tiny = nine_slice_bar(&src, 10, 28).expect("窄段也要能拼");
        for x in 0..10 {
            assert_eq!(
                pixel(&tiny, x, 5)[0],
                x as u8,
                "窄段的第 {x} 列必须原样取源 x={x}（截取，不压缩）"
            );
        }
        // 40 宽：左帽 24 + 右帽 16（右侧对齐 ⇒ 源 359..374）。
        let narrow = nine_slice_bar(&src, 40, 28).expect("窄段也要能拼");
        assert_eq!(pixel(&narrow, 23, 5)[0], 23, "左帽照旧到源 x=23");
        assert_eq!(
            pixel(&narrow, 24, 5)[0],
            0xE0 + 9,
            "右帽右侧对齐：第一列取源 x=359（不去拉伸圆角）"
        );
        assert_eq!(pixel(&narrow, 39, 5)[0], 0xE0 + 24, "最后一列仍是源 x=374");
    }

    /// 源图尺寸不对 / 宽高为 0 ⇒ 不拼（`None`），别硬拿别的图当红条。
    #[test]
    fn nine_slice_bar_rejects_a_source_that_is_not_the_measured_one() {
        let small = fmt_image::Surface {
            width: 350,
            height: 25,
            pixels: vec![0u8; 350 * 25 * 4],
        };
        assert_eq!(nine_slice_bar(&small, 100, 30), None, "源图不足 375 列");
        let flat = fmt_image::Surface {
            width: 375,
            height: 20,
            pixels: vec![0u8; 375 * 20 * 4],
        };
        assert_eq!(nine_slice_bar(&flat, 100, 30), None, "源图不够 25 行");
        let ok = synthetic_pasel();
        assert_eq!(nine_slice_bar(&ok, 0, 30), None, "宽度 0");
        assert_eq!(nine_slice_bar(&ok, 100, 0), None, "高度 0");
    }
}
