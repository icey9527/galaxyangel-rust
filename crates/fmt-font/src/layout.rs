//! 原版排版规则：**按字节**换行 + SJIS 禁则表 + 行内 `\c(n)` 字色转义。
//!
//! 全部依据 `docs/10-UI交互逻辑.md` §3.1~§3.3 的 IDA 结论，逐条对应：
//!
//! | 原版位置 | 行为 | 本模块 |
//! |---|---|---|
//! | `0x40EE0D` | `CreateFontA(-20, charset=0x86, "黑体")` | [`crate::font::BODY_CELL_HEIGHT`] |
//! | `0x421AC0` | 换行唯一实现（字节计数 + 双闸门） | [`wrap`] |
//! | `0x421580` | 44 项禁则 `strncmp(ptr, entry, 2)`（`0x4E30D8..0x4E3188`；`docs/10` §2 误记为 45） | [`is_kinsoku`] / [`KINSOKU`] |
//! | `0x41F650` | `\c(n)` 追加进行缓冲、**不计入**行宽 | [`parse_runs`] |
//! | `0x422C56` | 正文 `x=144`、`y=384/408/432`、行距 24 | [`BODY_LINES`] 等常量 |
//!
//! # 编码边界：全程 UTF-8，只在入口解一次 GBK
//!
//! 调用方先用 [`crate::gbk::decode_script_text`] 把脚本原始 GBK 字节解成
//! UTF-8 文本，本模块之后**只处理 `char`**。GBK 在这个文件里只出现在
//! [`is_kinsoku`] 的初始化处（禁则表本身存的是字节，必须转一次）。
//!
//! # 行宽为什么还是"字节"
//!
//! 原版行宽 `this+2836 = 46`，计数单位是**字节**（`0x421B6B` 每拷 1 字节 `+1`），
//! GBK 双字节再 `+1`（`0x421BA5`）。所以 46 字节 ≈ 23 个汉字。
//!
//! 但**这个"字节数"不需要 GBK 查表**：[`line_width`] 只需
//! `ASCII → 1，其余 → 2`，这与 GBK 的编码长度完全一致
//! （GBK 里所有非 ASCII 字符都是 2 字节），也正好等价于原版的 DBCS 判定。
//! 用 UTF-8 的 `len()`（汉字 3 字节）会得到 15 字/行，与原版不符。
//!
//! # 软闸门与硬闸门的真实效果（实测推算，不是文档的简化说法）
//!
//! `docs/10` 写"每行最多 46 字节 = 23 个汉字"，这句对，但**典型**行宽是 **44 字节
//! = 22 个汉字**：软闸门在"已用 >= 43 且当前字不是禁则"时换行，
//! 纯中文没有禁则字，所以第 23 个字会被推下去。只有行尾连续出现禁则字时
//! 才会吃满到 46 字节（由硬闸门 `已用 >= 45` 收尾）。
//! [`tests::pure_hanzi_wraps_at_22`] 与 [`tests::trailing_kinsoku_reaches_46`]
//! 把这两种情况都钉住了。

use std::sync::OnceLock;

/// 原版默认行宽（字节）。`this+2836` 初始 46（`0x41BFE4`）。
pub const LINE_BYTES: usize = 46;

/// 正文行数（`y = 384/408/432`）。
pub const BODY_LINE_COUNT: usize = 3;

/// 正文首行基线 y（`0x422C56`）。
pub const BODY_Y: u32 = 384;

/// 正文 x（`0x422C56`）。
pub const BODY_X: u32 = 144;

/// 正文行距（`0x422C5x`，`v32 += 24`）。
pub const BODY_LINE_HEIGHT: u32 = 24;

/// 说话人名字锚点 x（`docs/10` §2.2）。
pub const NAME_X: u32 = 172;

/// 说话人名字锚点 y。
pub const NAME_Y: u32 = 349;

/// 正文三行的 y 坐标，与 [`BODY_LINE_COUNT`] 对应。
pub const BODY_LINES: [u32; BODY_LINE_COUNT] = [
    BODY_Y,
    BODY_Y + BODY_LINE_HEIGHT,
    BODY_Y + BODY_LINE_HEIGHT * 2,
];

/// `Font.tbl` `FONT_COLOR` 段的原始色表。
///
/// # ⚠️ 这不是 `\c(n)` 的真实语义
///
/// `\c(n)` 在原版里**是 `FONT_EX` 字体索引，不是颜色**。
/// `Iks2DGrp.dll::sub_62090D80`（唯一的转义解析器）解析后执行：
/// ```asm
/// call _atoi
/// call sub_62084FD0        ; 查 FONT_EX 表
/// mov  [ebx+78h], eax      ; this[30] = 字体句柄（+0x78 = 120）
/// ```
/// 随后每个字形用 `vcall+84(..., this[30])` 应用该字体。
///
/// 真实字色来自 `FONT_COLOR` 配置节 + `CGMan::SetFontDefaultColor`
/// （`0x6208A2F0`），**与行内转义无关**。
///
/// 本表按 `\c(n)` 的 n 取色是**有意的近似**：`FONT_EX` 图标/字体切换
/// 不在 M3 范围，且 `FONT_COLOR` 在多数场景与 n 值一致。
/// 详见 `docs/12` §4.1–§4.4、`docs/10` §3.3、台账 B152。
///
/// 实测（`python tools/iidx_dump.py dump Font.tbl`）：
/// `0xffffff, 0xff0000, 0x0000ff, 0xff00ff, 0xffff00, 0x00ff00, 0x00ffff, 0x000000`
///
/// ⚠ 同一个 n **也**是 `FONT_EX` 段的键，那一侧把 n 映射到**图标**
/// （`HEART`/`RETURN`/`TALK`/`CIRCLE`/`TRIANGLE`），
/// 且 `TRIANGLE` 的 `OrgX/OrgY` 为 `(0,3)`、`RETURN` 为 `(1,6)`（相对单元格的像素偏移）。
/// 也就是说 `\c(n)` 除了换色，还可能让该位置画一个图标 —— 图标渲染不在本 crate
/// 范围内（M3 不需要），但色表与索引语义在这里如实记录。
pub const FONT_COLORS: [u32; 8] = [
    0x00FF_FFFF,
    0x00FF_0000,
    0x0000_00FF,
    0x00FF_00FF,
    0x00FF_FF00,
    0x0000_FF00,
    0x0000_FFFF,
    0x0000_0000,
];

/// 禁则表的原始字节，**直接来自 exe**（`GA_chs_window.exe` VA `0x4E30D8`，176 字节）。
///
/// 每项 4 字节，前 2 字节有效；`sub_421580` 对每项做 `strncmp(ptr, entry, 2)`
/// （`0x421587` 起 `push 2` + `call 0x495910`），所以比较的是**原始 2 字节**。
///
/// 表里的字节是 **Shift-JIS** 的标点/小假名（日文原版遗留）：
/// `81 78` 在 SJIS 是 `』`，在 **GBK 却是汉字「亁」**。
/// 中文汉化版把正文换成 GBK 但**没改这张表**，所以：
///
/// * 中文全角标点（GBK `A3 AC` 等）**不在表内** → 会被允许落在行首；
/// * 反过来，正文里若出现 GBK 的「亁」等特定汉字，**会被当成禁则字**。
///
/// 这是原版真实行为，重写版必须照抄，不能"顺手修正"成中文标点表。
pub const KINSOKU: [[u8; 2]; 44] = [
    [0x81, 0x78], // SJIS 』
    [0x81, 0x76], // SJIS 」
    [0x81, 0x84], // SJIS ＞
    [0x81, 0x7A], // SJIS 】
    [0x81, 0x74], // SJIS 》
    [0x81, 0x72], // SJIS 〉
    [0x81, 0x70], // SJIS ｝
    [0x81, 0x6E], // SJIS ］
    [0x81, 0x6C], // SJIS 〕
    [0x81, 0x6A], // SJIS ）
    [0x81, 0x58], // SJIS 々
    [0x81, 0x56], // SJIS 〃
    [0x81, 0x55], // SJIS ゞ
    [0x81, 0x54], // SJIS ゝ
    [0x81, 0x53], // SJIS ヾ
    [0x81, 0x52], // SJIS ヽ
    [0x81, 0x4B], // SJIS ゜
    [0x81, 0x4A], // SJIS ゛
    [0x81, 0x48], // SJIS ？
    [0x21, 0x3F], // ASCII "!?"  ← 表里真的是两个 ASCII 字节
    [0x81, 0x49], // SJIS ！
    [0x21, 0x21], // ASCII "!!"  ← 同上
    [0x81, 0x43], // SJIS ，
    [0x81, 0x42], // SJIS 。
    [0x81, 0x41], // SJIS 、
    [0x81, 0x45], // SJIS ・
    [0x81, 0x5B], // SJIS ー
    [0x83, 0x87], // SJIS ョ
    [0x83, 0x85], // SJIS ュ
    [0x83, 0x83], // SJIS ャ
    [0x83, 0x62], // SJIS ッ
    [0x83, 0x48], // SJIS ォ
    [0x83, 0x46], // SJIS ェ
    [0x83, 0x44], // SJIS ゥ
    [0x83, 0x42], // SJIS ィ
    [0x83, 0x40], // SJIS ァ
    [0x82, 0xE5], // SJIS ょ
    [0x82, 0xE3], // SJIS ゅ
    [0x82, 0xE1], // SJIS ゃ
    [0x82, 0xC1], // SJIS っ
    [0x82, 0xA7], // SJIS ぉ
    [0x82, 0xA5], // SJIS ぇ
    [0x82, 0xA3], // SJIS ぅ
    [0x82, 0xA1], // SJIS ぃ
];

/// 一个字符占多少个**原版字节**（用于行宽计数）。
///
/// 委托给当前代码页的 [`codepage::CodePage::byte_width`]：
/// GBK 下非 ASCII 恒为 2 字节；CP932 下半角假名（`U+FF61..=U+FF9F`）为 1 字节。
#[inline]
pub fn line_width(ch: char) -> usize {
    codepage::get().byte_width(ch)
}

/// 一段文本占多少个原版字节。
pub fn byte_width(text: &str) -> usize {
    text.chars().map(line_width).sum()
}

/// 禁则字符集（惰性构造，GBK 只在这里转一次）。
fn kinsoku_chars() -> &'static Vec<char> {
    static TABLE: OnceLock<Vec<char>> = OnceLock::new();
    TABLE.get_or_init(|| {
        // 唯一的 GBK 边界：表里存的是 2 字节码，判定要按 UTF-8 的 char 来比
        let mut v = crate::gbk::decode_pairs_to_chars(&KINSOKU);
        v.sort_unstable();
        v.dedup();
        v
    })
}

/// 该字符是否是禁则字（**不许出现在行首**）。
///
/// 按 GBK 解码后的字符判定，因此复现原版"拿 GBK 缓冲区字节去和 SJIS 码表 `strncmp`"
/// 的真实效果：GBK 里编码为 `81 78` 的「亁」会命中，而 `』`（GBK 无此字）不会。
///
/// 两个 ASCII 项（`!!` / `!?`）是**序列**，单字符无法命中，见 [`is_kinsoku_run`]。
pub fn is_kinsoku(ch: char) -> bool {
    kinsoku_chars().binary_search(&ch).is_ok()
}

/// 判断一段文本的**行首**是否命中禁则。
///
/// 覆盖两类情况：单字符命中（GBK 解码后的禁则项）、
/// 以及 ASCII 序列 `!!` / `!?`。
pub fn is_kinsoku_run(chars: &[char]) -> bool {
    let Some(&first) = chars.first() else {
        return false;
    };
    if let Some(&second) = chars.get(1) {
        if first == '!' && (second == '!' || second == '?') {
            return true;
        }
    }
    is_kinsoku(first)
}

/// 行内转义的类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Escape {
    /// `\c(n)` 的 n（近似当作 `FONT_COLOR` 下标；真实语义是 `FONT_EX` 字体索引，
    /// 见 [`FONT_COLORS`] 的说明）。
    Color(u8),
    /// `\FontSize(n)`：原版把 n 存进 `this+12544`（视觉影响未确认）。
    FontSize(i32),
    /// 其它 `\Name(args)` 形态，原样保留。
    Other(String),
}

/// 一段同色文本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    /// 字色索引（`FONT_COLOR` 段的下标），默认 0。
    pub color: u8,
    /// 该段的文字（**已解码的 Unicode**）。
    pub text: String,
}

/// 一行排版结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// 该行内容（**转义已剥离**的纯文本；比对可用 [`Line::raw`]）。
    pub raw: String,
    /// 该行计入换行判定的字节数（**不含**转义序列 —— 原版 `\c(n)` 不计入）。
    pub used_bytes: usize,
    /// 该行实际要绘制的文本片段（按字色分组）。
    pub runs: Vec<TextRun>,
}

impl Line {
    /// 该行要绘制的纯文本（转义已剥离）。
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    /// 该行是否为空行。
    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|r| r.text.is_empty())
    }
}

/// 从字符流里抽出一个转义（若当前位置是 `\`）。
///
/// 返回 `(Escape, 消耗的字符数)`；不是合法转义时返回 `None`。
/// 注意：转义是**纯 ASCII**，所以按字符处理与按字节处理等价。
fn take_escape(chars: &[char]) -> Option<(Escape, usize)> {
    if chars.first() != Some(&'\\') {
        return None;
    }
    let open = chars.iter().position(|&c| c == '(')?;
    let name: String = chars[1..open].iter().collect();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let close = chars.iter().position(|&c| c == ')')?;
    if close < open {
        return None;
    }
    let arg: String = chars[open + 1..close].iter().collect();
    let lower = name.to_ascii_lowercase();

    let esc = if lower == "c" {
        match arg.trim().parse::<i32>() {
            // 色索引越界时饱和到 0..=7（FONT_COLOR 只有 8 项）
            Ok(n) => Escape::Color(n.clamp(0, 7) as u8),
            Err(_) => Escape::Other(format!("\\{name}({arg})")),
        }
    } else if lower == "fontcolor" {
        // 原版 sub_41F650 在文本流里把 \FontColor(n) 改写为 \c(n)（docs/10 §3.3 / docs/12 §3.1）
        match arg.trim().parse::<i32>() {
            Ok(n) => Escape::Color(n.clamp(0, 7) as u8),
            Err(_) => Escape::Other(format!("\\{name}({arg})")),
        }
    } else if lower == "fontsize" {
        // 刻意保持空转：0x41F726 写入 CGMan+12544，但渲染 DLL 侧无读取者（docs/12 §3.2 / docs/10 §3.4）
        Escape::FontSize(arg.trim().parse::<i32>().unwrap_or(0))
    } else {
        Escape::Other(format!("\\{name}({arg})"))
    };
    Some((esc, close + 1))
}

/// 把一行字符解析成「可绘制片段」，同时算出计入行宽的字节数。
///
/// 转义**不计入**行宽（原版 `sub_41F650` 只 `strcat` 到行缓冲，
/// 不动 `this+2840` 的已用字节计数）。
fn build_line(chars: &[char]) -> Line {
    let mut runs: Vec<TextRun> = Vec::new();
    let mut cur_color: u8 = 0;
    let mut buf = String::new();
    let mut used = 0usize;
    let mut plain = String::new();

    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' {
            if let Some((esc, len)) = take_escape(&chars[i..]) {
                if let Escape::Color(c) = esc {
                    // 换色 → 切段
                    if !buf.is_empty() {
                        runs.push(TextRun {
                            color: cur_color,
                            text: std::mem::take(&mut buf),
                        });
                    }
                    cur_color = c;
                }
                i += len;
                continue;
            }
        }
        buf.push(chars[i]);
        plain.push(chars[i]);
        used += line_width(chars[i]);
        i += 1;
    }
    if !buf.is_empty() {
        runs.push(TextRun {
            color: cur_color,
            text: buf,
        });
    }

    if runs.is_empty() {
        runs.push(TextRun {
            color: 0,
            text: String::new(),
        });
    }

    Line {
        raw: plain,
        used_bytes: used,
        runs,
    }
}

/// 按原版 `sub_421AC0` 的逻辑切行。
///
/// `width` 是行宽（原版字节），默认 [`LINE_BYTES`]。
/// 软闸门 = `width - 3`，硬闸门 = `width - 1`（均按 `>=` 比较）。
/// `width == 0` 表示不换行（整段一行）。
pub fn wrap(text: &str, width: usize) -> Vec<Line> {
    let chars: Vec<char> = text.chars().collect();
    if width == 0 {
        return vec![build_line(&chars)];
    }
    // 防御：width 太小时闸门会退化成 0，导致空行死循环
    let soft = width.saturating_sub(3).max(1);
    let hard = width.saturating_sub(1).max(1);

    let mut lines: Vec<Line> = Vec::new();
    let mut cur: Vec<char> = Vec::new();
    let mut used = 0usize;
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];

        // 强制换行（原版的行读取器在 \r\n 处结束一行）
        if ch == '\r' || ch == '\n' {
            lines.push(build_line(&cur));
            cur.clear();
            used = 0;
            i += 1;
            continue;
        }

        // 转义：原样进缓冲，但**不计入**行宽
        if ch == '\\' {
            if let Some((_, len)) = take_escape(&chars[i..]) {
                cur.extend_from_slice(&chars[i..i + len]);
                i += len;
                continue;
            }
        }

        // ① 软闸门：已用 >= width-3 且当前字不是禁则 → 换行（不消费当前字）
        if used >= soft && !is_kinsoku_run(&chars[i..]) {
            lines.push(build_line(&cur));
            cur.clear();
            used = 0;
            continue;
        }

        // ② 抄一个字符，计数 = 它在原版编码下的字节数
        cur.push(ch);
        used += line_width(ch);
        i += 1;

        // ④ 硬闸门：已用 >= width-1 → 换行
        if used >= hard {
            lines.push(build_line(&cur));
            cur.clear();
            used = 0;
        }
    }

    if !cur.is_empty() || lines.is_empty() {
        lines.push(build_line(&cur));
    }
    lines
}

/// 简化接口：只返回每行的纯文本。
pub fn wrap_to_strings(text: &str, width: usize) -> Vec<String> {
    wrap(text, width).into_iter().map(|l| l.text()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hanzi(n: usize) -> String {
        "中".repeat(n)
    }

    #[test]
    fn constants_match_original() {
        assert_eq!(LINE_BYTES, 46);
        assert_eq!(BODY_X, 144);
        assert_eq!(BODY_LINES, [384, 408, 432]);
        assert_eq!(BODY_LINE_HEIGHT, 24);
        assert_eq!((NAME_X, NAME_Y), (172, 349));
        assert_eq!(BODY_LINES.len(), BODY_LINE_COUNT);
    }

    #[test]
    fn line_width_matches_gbk_encoding_length() {
        // 关键不变量：line_width 必须等于真实 GBK 编码长度，
        // 否则行宽会与原版不一致。用整张表验证，而不是抽样。
        for (bytes, text) in [(&[0xD6u8, 0xD0][..], "中"), (&[0xBA, 0xDA], "黑")] {
            assert_eq!(crate::gbk::decode(bytes), text);
            assert_eq!(line_width(text.chars().next().unwrap()), bytes.len());
        }
        // 全表对照：每个有效 GBK 双字节码都应算出 2
        let mut checked = 0usize;
        for lead in crate::gbk::GBK_LEAD_MIN..=crate::gbk::GBK_LEAD_MAX {
            for trail in crate::gbk::GBK_TRAIL_MIN..=crate::gbk::GBK_TRAIL_MAX {
                if trail == crate::gbk::GBK_TRAIL_SKIP {
                    continue;
                }
                let s = crate::gbk::decode(&[lead, trail]);
                for ch in s.chars() {
                    if ch == '\u{FFFD}' {
                        continue;
                    }
                    assert_eq!(
                        line_width(ch),
                        2,
                        "GBK 双字节 {lead:02X}{trail:02X} 解出的「{ch}」宽度应为 2"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 20_000, "对照的码位太少：{checked}");
    }

    #[test]
    fn ascii_width_is_one() {
        for ch in "aZ0 !?\\()[]{}".chars() {
            assert_eq!(line_width(ch), 1, "「{ch}」应是 1 字节");
        }
        assert_eq!(byte_width("abc"), 3);
        assert_eq!(byte_width("中文"), 4);
        assert_eq!(byte_width("a中b"), 4);
    }

    #[test]
    fn width_matches_real_gbk_bytes() {
        // 逐句验证：byte_width(解码后文本) == 原始 GBK 字节数
        let raw: &[u8] = &[
            0xA1, 0xAD, 0xA1, 0xAD, 0xB2, 0xBB, 0xB9, 0xFD, 0xA3, 0xAC, 0xCB, 0xE4, 0xCB, 0xB5,
            0xCC, 0xEC, 0xCA, 0xB9, 0xB6, 0xD3, 0xCA, 0xDC, 0xC8, 0xCB, 0xD6, 0xF6, 0xC4, 0xBF,
            0xCA, 0xC7, 0xC0, 0xED, 0xCB, 0xF9, 0xB5, 0xB1, 0xC8, 0xBB, 0xB5, 0xC4, 0xA3, 0xAC,
        ];
        let (text, _) = crate::gbk::decode_script_text(raw);
        assert_eq!(
            byte_width(&text),
            raw.len(),
            "字节宽度必须等于原始 GBK 长度"
        );
        assert_eq!(std::mem::size_of_val(text.as_str()), text.len());
        assert!(
            text.len() > raw.len(),
            "UTF-8 内存长度确实比 GBK 长（3 vs 2）"
        );
    }

    #[test]
    fn kinsoku_table_has_44_entries_matching_exe() {
        // exe 里 0x4E30D8 起 176 字节，每项 4 字节 = 44 项
        assert_eq!(KINSOKU.len(), 44);
        assert_eq!(KINSOKU.len() * 4, 176);
    }

    #[test]
    fn every_kinsoku_entry_is_recognized() {
        let chars = kinsoku_chars();
        for pair in KINSOKU {
            // ASCII 项是序列，不走单字符判定
            if pair[0].is_ascii() {
                continue;
            }
            let decoded = crate::gbk::decode(&pair);
            for ch in decoded.chars() {
                if ch == '\u{FFFD}' {
                    continue;
                }
                assert!(
                    chars.binary_search(&ch).is_ok(),
                    "禁则项 {pair:02X?}（{ch}）应在字符集里"
                );
                assert!(is_kinsoku(ch));
            }
        }
    }

    #[test]
    fn non_kinsoku_chars_do_not_match() {
        for ch in ['中', '文', '黑', '体', 'a', 'Z', 'あ'].iter() {
            // 注：'あ' 的 GBK 编码不在表内
            if crate::gbk::decode_pairs_to_chars(&KINSOKU).contains(ch) {
                continue;
            }
            assert!(!is_kinsoku(*ch), "「{ch}」不该是禁则");
        }
        assert!(!is_kinsoku_run(&[]));
    }

    #[test]
    fn chinese_fullwidth_punctuation_is_not_kinsoku() {
        // GBK 的 ，。、？！ 不在 SJIS 表内 —— 这是原版遗留，必须保持
        for ch in ['，', '。', '、', '？', '！', '：', '；'] {
            assert!(
                !is_kinsoku(ch),
                "中文全角标点「{ch}」在原版里**不算**禁则（SJIS 表遗留）"
            );
        }
    }

    #[test]
    fn sjis_punctuation_chars_are_not_kinsoku() {
        for ch in ['』', '」', '＞', '】'] {
            assert!(!is_kinsoku(ch), "SJIS「{ch}」在 GBK 下不命中");
        }
    }

    #[test]
    fn gbk_hanzi_colliding_with_sjis_code_hits_kinsoku() {
        // 81 78 在 GBK 是「亁」：原版拿 GBK 字节去比 SJIS 码表，会命中。
        let (text, _) = crate::gbk::decode_script_text(&[0x81, 0x78]);
        assert_eq!(text.chars().count(), 1);
        assert!(
            is_kinsoku(text.chars().next().unwrap()),
            "GBK 里编码为 8178 的汉字必须被判为禁则（这是原版真实行为）"
        );
    }

    #[test]
    fn ascii_bang_sequences_hit_kinsoku() {
        assert!(is_kinsoku_run(&['!', '!']));
        assert!(is_kinsoku_run(&['!', '?']));
        assert!(!is_kinsoku_run(&['!', 'a']));
        assert!(!is_kinsoku_run(&['a', '!']));
    }

    #[test]
    fn pure_hanzi_wraps_at_22() {
        // 软闸门：已用 >= 43 且非禁则 → 换行。纯汉字 22 个 = 44 字节，
        // 第 23 个字在 44 字节处触发软闸门 → 每行 22 字。
        let lines = wrap(&hanzi(23), LINE_BYTES);
        assert_eq!(lines.len(), 2, "23 个汉字应分成 2 行");
        assert_eq!(lines[0].text().chars().count(), 22, "首行应是 22 个汉字");
        assert_eq!(lines[0].used_bytes, 44);
        assert_eq!(lines[1].text().chars().count(), 1);
    }

    #[test]
    fn pure_hanzi_never_exceeds_byte_width() {
        for n in 1..60 {
            let text = hanzi(n);
            let lines = wrap(&text, LINE_BYTES);
            for line in &lines {
                assert!(
                    line.used_bytes <= LINE_BYTES,
                    "{n} 个汉字时行宽 {} 超过 46",
                    line.used_bytes
                );
                // used_bytes 必须等于独立算出的 byte_width
                assert_eq!(line.used_bytes, byte_width(&line.text()));
            }
            let joined: String = lines.iter().map(|l| l.text()).collect();
            assert_eq!(joined, text, "{n} 个汉字换行后丢失内容");
        }
    }

    #[test]
    fn trailing_kinsoku_reaches_46_bytes() {
        // 第 23 个位置是禁则字：前 22 个汉字把 used 推到 44，
        // 第 23 个字是禁则 → 软闸门被阻止 → 吃满到硬闸门。
        let (kinsoku_char, _) = crate::gbk::decode_script_text(&[0x81, 0x78]);
        let text = format!("{}{}", hanzi(22), kinsoku_char);
        let lines = wrap(&text, LINE_BYTES);
        assert_eq!(lines[0].used_bytes, 46, "禁则字应允许吃满 46 字节");
        assert_eq!(lines[0].text(), text);
    }

    #[test]
    fn ascii_counts_one_byte_each() {
        let text = "a".repeat(100);
        let lines = wrap(&text, LINE_BYTES);
        for line in &lines {
            assert!(line.used_bytes <= LINE_BYTES);
        }
        // 43 字节软闸：每行 43 个 ASCII 字符
        assert_eq!(lines[0].text().chars().count(), 43);
        let joined: String = lines.iter().map(|l| l.text()).collect();
        assert_eq!(joined, text);
    }

    #[test]
    fn mixed_ascii_and_hanzi_respects_byte_budget() {
        let text = "ABC中文DEF".repeat(10);
        let lines = wrap(&text, LINE_BYTES);
        for line in &lines {
            assert!(
                line.used_bytes <= LINE_BYTES,
                "行宽 {} 超限",
                line.used_bytes
            );
        }
        let joined: String = lines.iter().map(|l| l.text()).collect();
        assert_eq!(joined, text);
    }

    #[test]
    fn explicit_newline_forces_break() {
        let lines = wrap("第一行\n第二行", LINE_BYTES);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text(), "第一行");
        assert_eq!(lines[1].text(), "第二行");
    }

    #[test]
    fn empty_text_yields_one_empty_line() {
        let lines = wrap("", LINE_BYTES);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text(), "");
        assert!(lines[0].is_empty());
        assert_eq!(lines[0].used_bytes, 0);
    }

    #[test]
    fn zero_width_disables_wrapping() {
        let text = hanzi(50);
        let lines = wrap(&text, 0);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text(), text);
    }

    #[test]
    fn tiny_width_does_not_hang() {
        for w in 1..=4 {
            let lines = wrap("中文abc", w);
            assert!(!lines.is_empty());
            let joined: String = lines.iter().map(|l| l.text()).collect();
            assert_eq!(joined, "中文abc");
        }
    }

    // ---------------------------------------------------------- \c(n) 字色

    #[test]
    fn color_escape_splits_runs_and_does_not_count_toward_width() {
        let lines = wrap("\\c(4)高亮\\c(0)正常", LINE_BYTES);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.runs.len(), 2);
        assert_eq!(line.runs[0].color, 4);
        assert_eq!(line.runs[0].text, "高亮");
        assert_eq!(line.runs[1].color, 0);
        assert_eq!(line.runs[1].text, "正常");
        // 4 个汉字 = 8 字节，转义不计数
        assert_eq!(line.used_bytes, 8);
        assert_eq!(line.text(), "高亮正常");
    }

    #[test]
    fn color_escape_does_not_trigger_wrap() {
        let plain = hanzi(30);
        let escaped = format!("\\c(0){}", hanzi(30));
        let a = wrap_to_strings(&plain, LINE_BYTES);
        let b = wrap_to_strings(&escaped, LINE_BYTES);
        assert_eq!(a.len(), b.len(), "转义不应影响行数");
        assert_eq!(a, b);
    }

    #[test]
    fn game_own_escape_pattern_parses() {
        // 游戏自己用的两种写法："\c(0)%s" 与 "\c(4)%s\c(0)"
        let line = &wrap("\\c(0)  两个空格缩进", LINE_BYTES)[0];
        assert_eq!(line.runs[0].color, 0);
        assert_eq!(line.runs[0].text, "  两个空格缩进");

        let hi = &wrap("\\c(4)重点\\c(0)", LINE_BYTES)[0];
        assert_eq!(hi.runs[0].color, 4);
        assert_eq!(hi.runs[0].text, "重点");
        assert_eq!(hi.text(), "重点");
    }

    #[test]
    fn fontsize_escape_is_parsed() {
        let chars: Vec<char> = "\\FontSize(2)abc".chars().collect();
        let (esc, len) = take_escape(&chars).expect("应识别");
        assert_eq!(esc, Escape::FontSize(2));
        assert_eq!(len, 12);
    }

    #[test]
    fn fontcolor_is_rewritten_to_color_index() {
        let chars: Vec<char> = "\\FontColor(3)abc".chars().collect();
        let (esc, len) = take_escape(&chars).expect("应识别");
        assert_eq!(esc, Escape::Color(3));
        assert_eq!(len, 13);

        let line = &wrap("\\FontColor(3)重点\\FontColor(99)尾", LINE_BYTES)[0];
        assert_eq!(line.runs[0].color, 3);
        assert_eq!(line.runs[0].text, "重点");
        assert_eq!(line.runs[1].color, 7);
        assert_eq!(line.runs[1].text, "尾");
    }

    #[test]
    fn unknown_escape_is_preserved_as_other() {
        let chars: Vec<char> = "\\Movie(1)".chars().collect();
        let (esc, _) = take_escape(&chars).expect("应识别");
        assert_eq!(esc, Escape::Other("\\Movie(1)".to_string()));
    }

    #[test]
    fn bare_backslash_is_literal() {
        let line = &wrap("a\\b", LINE_BYTES)[0];
        assert_eq!(line.text(), "a\\b");
    }

    #[test]
    fn color_index_is_clamped() {
        let line = &wrap("\\c(99)x", LINE_BYTES)[0];
        assert_eq!(line.runs[0].color, 7, "越界色号应饱和到 7");
    }

    // ---------------------------------------------------------- 端到端

    #[test]
    fn decode_then_layout_matches_original_bytes() {
        // 验收要求：GBK 字节 → UTF-8 → 行宽，结果与原版逐字节一致
        let raw: &[u8] = &[
            0xA1, 0xAD, 0xA1, 0xAD, 0xB2, 0xBB, 0xB9, 0xFD, 0xA3, 0xAC, 0xCB, 0xE4, 0xCB, 0xB5,
            0xCC, 0xEC, 0xCA, 0xB9, 0xB6, 0xD3, 0xCA, 0xDC, 0xC8, 0xCB, 0xD6, 0xF6, 0xC4, 0xBF,
            0xCA, 0xC7, 0xC0, 0xED, 0xCB, 0xF9, 0xB5, 0xB1, 0xC8, 0xBB, 0xB5, 0xC4, 0xA3, 0xAC,
        ];
        let (text, offsets) = crate::gbk::decode_script_text(raw);
        assert_eq!(text.chars().count(), offsets.len());

        let lines = wrap(&text, LINE_BYTES);
        let joined: String = lines.iter().map(|l| l.text()).collect();
        assert_eq!(joined, "……不过，虽说天使队受人嘱目是理所当然的，");
        for l in &lines {
            assert!(l.used_bytes <= LINE_BYTES);
        }
        // 这句 42 字节（21 个汉字）放得下一行 —— 恰好验证"44 字节以内不换行"
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].used_bytes, 42);
        assert_eq!(lines[0].text().chars().count(), 21);
    }

    #[test]
    fn utf8_text_is_not_double_decoded() {
        // 传入已经是 UTF-8 的中文，必须原样排版（不能再当 GBK 解）
        let text = "中文渲染正常";
        let lines = wrap(text, LINE_BYTES);
        assert_eq!(lines[0].text(), text);
        assert_eq!(lines[0].used_bytes, 12);
    }

    #[test]
    fn offsets_map_back_to_original_bytes() {
        let raw: &[u8] = &[0xD6, 0xD0, b'A', 0xCE, 0xC4];
        let (text, offsets) = crate::gbk::decode_script_text(raw);
        assert_eq!(text, "中A文");
        assert_eq!(offsets, vec![0, 2, 3]);
        // 用偏移取回原始字节
        assert_eq!(
            &raw[offsets[0] as usize..offsets[0] as usize + 2],
            &[0xD6, 0xD0]
        );
        assert_eq!(
            &raw[offsets[2] as usize..offsets[2] as usize + 2],
            &[0xCE, 0xC4]
        );
    }
}
