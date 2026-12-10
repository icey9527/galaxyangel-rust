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

/// 原版环形缓冲槽位数（`100 * 516 B` @ `this+9916`）。
pub(crate) const RING: usize = 100;

/// Backlog 画面一次最多显示的行数（`sub_425BA0` `v12 = 17`）。
pub(crate) const VISIBLE_LINES: usize = 17;

/// 原版每槽的文本缓冲大小（`rep stosd` 清 `0x80` 个 dword = 512 B）。
///
/// 槽步进 `0x204`（516）比它多 4 B —— 那 4 B 是给无上限 `wsprintfA` 的溢出余量，
/// **不是字段**。见模块级文档「槽宽 516 B 的构成」。
pub(crate) const SLOT_TEXT_BYTES: usize = 512;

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
            current_large: false,
            wrapped: false,
            write: 0,
            read: 0,
        }
    }

    /// 缓冲是否为空（对应 `sub_425BA0`: `!wrapped && write == 0 && slots[0].is_empty()`）。
    pub(crate) fn is_empty(&self) -> bool {
        !self.wrapped && self.write == 0 && self.slots[0].is_empty()
    }

    /// 推入一整页对白行（`sub_424F40:28533-28572`）：
    /// 逐行加 `\c(0)` 前缀写入，并在末尾追加 1 个空行作为段落分隔。
    pub(crate) fn push(&mut self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        for line in lines {
            self.push_line(line);
        }
        // 原版在整页推完后会额外写一个空槽分隔各页对白
        self.slots[self.write].clear();
        self.advance_write();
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
        if self.write >= Self::RING {
            self.write = 0;
            self.wrapped = true;
        }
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
