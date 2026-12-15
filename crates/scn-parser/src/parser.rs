//! 词法 + 语法解析。
//!
//! # 输入
//!
//! 输入是 `.scn` 的**原始 GBK 字节**（经 [`crate::text::bytes_to_text`] 无损映射）。
//!
//! # 一条决定全局的安全规则
//!
//! GBK 双字节字符的**尾字节范围是 `0x40..=0xFE`**，其中含 `[`、`\`、`]`、`@`、
//! `{`、`}`、`` ` ``、`|` 等 ASCII 符号。也就是说：**中文正文里的某个字，
//! 它的第二个字节可能正好是 `}` 或 `{`**。
//!
//! 所以本解析器遵守一条铁律：
//!
//! > **只在「行首」识别结构性符号**（`@` `\` `[` `]` `:` `>` `<` `{` `}` `/`），
//! > 以及在**任何位置**只识别 `,` `(` `)` `=`（它们的字节值都 `< 0x40`，
//! > 不可能是 GBK 尾字节）。
//!
//! 因为 GBK 前导字节恒 `>= 0x81`，行首的第一个字节必是单字节 ASCII，
//! 所以「行首」判断是绝对安全的。这条规则在 [`crate::text`] 的测试里被固化。

use crate::ast::{
    Arg, BinOp, ChoiceBlock, ChoiceItem, CmpOp, Command, DialogueBlock, Expr, Scene, Script, Stmt,
};
use crate::text;

/// 解析失败的原因。
///
/// ⚠ **绝大多数「看不懂」的情况不会返回 `Err`**：按项目约定，认不出的行一律
/// 进 [`Stmt::Raw`] 并计数，绝不丢弃、绝不猜。`Err` 只用于**结构层面**兜不住
/// 的情况（块没闭合）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 失败类别。
    pub kind: ParseErrorKind,
    /// 出错行号（1 起）。
    pub line: usize,
    /// 人话描述。
    pub message: String,
}

/// [`ParseError`] 的类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// 场景块没被 `}/` 闭合就到文件尾了。
    UnterminatedScene,
    /// 条件块 `[` 之后找不到 `]{` 就到文件尾了。
    UnterminatedCondition,
    /// 条件块开了没 `}` 收。
    UnclosedConditionBody,
    /// 对白块 `@N(` 之后找不到 `@@)`。
    UnterminatedDialogue,
    /// 选项块 `@(ss` 之后找不到 `@)ss`。
    UnterminatedChoice,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.kind {
            ParseErrorKind::UnterminatedScene => "场景块未闭合",
            ParseErrorKind::UnterminatedCondition => "条件块缺少 `]{`",
            ParseErrorKind::UnclosedConditionBody => "条件块缺少 `}`",
            ParseErrorKind::UnterminatedDialogue => "对白块缺少 `@@)`",
            ParseErrorKind::UnterminatedChoice => "选项块缺少 `@)ss`",
        };
        write!(f, "第 {} 行：{}（{}）", self.line, what, self.message)
    }
}

impl std::error::Error for ParseError {}

fn err(kind: ParseErrorKind, line: usize, message: impl Into<String>) -> ParseError {
    ParseError {
        kind,
        line,
        message: message.into(),
    }
}

/// 解析 **GBK 原始字节**。
///
/// 这是推荐入口：字节经 Latin-1 无损映射成文本后交给 [`parse`]，
/// 中文内容逐字节保留（详见 [`crate::text`]）。
pub fn parse_bytes(src: &[u8]) -> Result<Script, ParseError> {
    // 容忍 UTF-8 BOM（真实 `.scn` 里没有，但别让外部工具坑到）
    let body = src.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(src);
    parse(&text::bytes_to_text(body))
}

/// 解析已映射成文本的脚本。
///
/// `src` 应当来自 [`crate::text::bytes_to_text`]（Latin-1 逐字节映射），
/// 这样非 ASCII 内容能被无损还原。传真正的 UTF-8 文本也能解析，
/// 只是 [`crate::text::text_to_bytes`] 之后拿不回原始 GBK 字节。
pub fn parse(src: &str) -> Result<Script, ParseError> {
    let (lines, line_starts) = split_lines(src);
    let mut cur = Cursor { lines, pos: 0 };
    let mut scenes = Vec::new();

    while cur.pos < cur.lines.len() {
        let line = cur.peek().unwrap_or_default();
        let t = line.trim();

        if t.is_empty() {
            cur.pos += 1;
            continue;
        }

        match parse_scene_header(t) {
            Some(id) => {
                let header_line = cur.pos + 1;
                cur.pos += 1;
                // depth = 0：场景顶层，由 `}/` 收尾并消费掉
                let (body, stmt_lines) = parse_body(&mut cur, 0)?;
                scenes.push(Scene {
                    id,
                    body,
                    line: header_line,
                    stmt_lines,
                });
            }
            None => {
                // 不属于任何场景的散行：不能丢，塞进一个 id 为空的匿名场景里。
                //
                // 实测只有 1 处：`3E69D85A` 这份脚本在最后一个 `}/` 之后
                // 还留了一行 `\BGM(1,013,3,0,0)`（其余全是空行）。
                // 这行在原文件里确实在场景块之外，所以不能强行并进上一个场景 ——
                // 那样就是编造结构。如实保留成匿名场景，由统计看见。
                let header_line = cur.pos + 1;
                let mut body = Vec::new();
                let mut stmt_lines = Vec::new();
                while cur.pos < cur.lines.len() {
                    let l = cur.peek().unwrap_or_default();
                    let tt = l.trim();
                    if parse_scene_header(tt).is_some() {
                        break;
                    }
                    if !tt.is_empty() {
                        let l = cur.lineno();
                        body.push(parse_statement_single(&mut cur)?);
                        stmt_lines.push(l);
                    } else {
                        cur.pos += 1;
                    }
                }
                scenes.push(Scene {
                    id: String::new(),
                    body,
                    line: header_line,
                    stmt_lines,
                });
            }
        }
    }

    // 空文件 / 全空行：不要造一个空场景
    scenes.retain(|s| !s.id.is_empty() || !s.body.is_empty());

    Ok(Script {
        scenes,
        line_starts,
        byte_len: src.chars().count(),
    })
}

/// 按 `\n` 切行并去掉行尾 `\r`。
///
/// 安全：GBK 尾字节范围 `0x40..=0xFE` 不含 `0x0A`、`0x0D`，
/// 所以按字节切行不会把一个双字节字符劈开。
fn split_lines(src: &str) -> (Vec<&str>, Vec<usize>) {
    let mut out = Vec::new();
    let mut starts = Vec::new();
    // ⚠ 行首偏移必须是**原 `.scn` 字节口径**：`parse_bytes` 先把原始字节经
    // `bytes_to_text` 做 Latin-1 逐字节映射，每个非 ASCII 字节在 Rust `String`
    // 里占 **2** 个 UTF-8 字节，所以不能用 `src.as_bytes()` 的下标当字节偏移。
    // 这里按 char 计数 —— Latin-1 映射下 1 char == 1 原始字节。
    let mut str_start = 0usize; // 当前行在 src 里的 String 字节下标
    let mut orig_start = 0usize; // 当前行的字节偏移（原口径）
    let mut orig = 0usize; // 扫描到的字节偏移（原口径）
    for (bi, ch) in src.char_indices() {
        if ch == '\n' {
            starts.push(orig_start);
            let mut end = bi;
            if end > str_start && src.as_bytes()[end - 1] == b'\r' {
                end -= 1;
            }
            out.push(&src[str_start..end]);
            orig += 1; // '\n' 本身
            orig_start = orig;
            str_start = bi + 1;
        } else {
            orig += 1;
        }
    }
    if str_start < src.len() {
        starts.push(orig_start);
        let mut end = src.len();
        if end > str_start && src.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        out.push(&src[str_start..end]);
    }
    (out, starts)
}

struct Cursor<'a> {
    lines: Vec<&'a str>,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.pos).copied()
    }
    /// 当前行号（1 起）。
    fn lineno(&self) -> usize {
        self.pos + 1
    }
}

/// 识别场景头 `IDS0740:{`。
///
/// 实测并不全是 `IDS####`：还有 `ID0454001:{`、`ID93X0001:{`、`ID94X0001:{`、
/// `ID95X0001:{`、`ID11A1001:{`、`ID0454001:{`。
/// 所以只要求：**ASCII 标识符 + `:{` 结尾**。
fn parse_scene_header(t: &str) -> Option<String> {
    let head = t.strip_suffix(":{")?;
    if head.len() < 3 || !head.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    // 必须至少含一个字母，避免把纯数字行误判
    if !head.bytes().any(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some(head.to_string())
}

/// 解析一组语句，直到遇到块结束符。
///
/// `depth == 0`：场景顶层，`}/` 结束（并由调用方消费）。
/// `depth >= 1`：条件块内部，`}` 结束（未消费，由调用方处理）。
fn parse_body(
    cur: &mut Cursor<'_>,
    depth: usize,
) -> Result<(Vec<Stmt>, Vec<usize>), ParseError> {
    let mut out = Vec::new();
    let mut out_lines = Vec::new();
    while cur.pos < cur.lines.len() {
        let line = cur.peek().unwrap_or_default();
        let t = line.trim();

        if t.is_empty() {
            cur.pos += 1;
            continue;
        }

        // 块结束
        if t == "}/" || t == "}" {
            if depth == 0 {
                if t == "}/" {
                    cur.pos += 1;
                    return Ok((out, out_lines));
                }
                // 顶层的孤立 `}`：认不出，原样保留，不结束场景
                out.push(Stmt::Raw(line.to_string()));
                out_lines.push(cur.lineno());
                cur.pos += 1;
                continue;
            }
            // 条件块内部：`}` 与 `}/` 都当结束符（未消费）
            if t == "}" {
                return Ok((out, out_lines));
            }
            // `}/` 出现在条件块里 —— 说明条件块少写了 `}`。不猜，按结束处理。
            return Ok((out, out_lines));
        }

        if t == "@1(" || is_dialogue_open(t) {
            out_lines.push(cur.lineno());
            out.push(parse_dialogue(cur)?);
            continue;
        }
        if t == "@(ss" {
            out_lines.push(cur.lineno());
            out.push(parse_choice(cur)?);
            continue;
        }
        if t == "[" {
            let (stmt, mut lines) = parse_condition(cur)?;
            out_lines.append(&mut lines);
            out.push(stmt);
            continue;
        }
        if t == "@)ss" || t == "@@)" {
            // 没有配对的收尾行：认不出，原样保留
            out_lines.push(cur.lineno());
            out.push(Stmt::Raw(line.to_string()));
            cur.pos += 1;
            continue;
        }
        if t == "]/{" {
            out_lines.push(cur.lineno());
            out.push(Stmt::Raw(line.to_string()));
            cur.pos += 1;
            continue;
        }

        out_lines.push(cur.lineno());
        out.push(parse_statement_single(cur)?);
    }

    if depth == 0 {
        // 场景没被 `}/` 收尾就到文件尾了
        Err(err(
            ParseErrorKind::UnterminatedScene,
            cur.lineno(),
            "文件末尾缺少 `}/`",
        ))
    } else {
        Ok((out, out_lines))
    }
}

/// 解析一条**单行**语句，并推进游标。
fn parse_statement_single(cur: &mut Cursor<'_>) -> Result<Stmt, ParseError> {
    let line = cur.peek().unwrap_or_default().to_string();
    let lineno = cur.lineno();
    let t = line.trim();
    cur.pos += 1;

    // 标签：`:L7090001`、`:R00001`、`:L04BL001`
    if let Some(rest) = t.strip_prefix(':') {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Ok(Stmt::Label(rest.to_string()));
        }
        return Ok(Stmt::Raw(line));
    }

    // 跳转：`>...` / `<...`
    if let Some(rest) = t.strip_prefix('>') {
        if !rest.is_empty() {
            return Ok(Stmt::Goto {
                forward: true,
                target: rest.trim().to_string(),
            });
        }
        return Ok(Stmt::Raw(line));
    }
    if let Some(rest) = t.strip_prefix('<') {
        if !rest.is_empty() {
            return Ok(Stmt::Goto {
                forward: false,
                target: rest.trim().to_string(),
            });
        }
        return Ok(Stmt::Raw(line));
    }

    // 指令：`\Name(...)` / `\Name`
    if t.starts_with('\\') {
        return match parse_command(t) {
            Some(cmd) => Ok(Stmt::Command {
                name: cmd.name,
                args: cmd.args,
            }),
            None => Ok(Stmt::Raw(line)),
        };
    }

    // 赋值：`w027 = 0`
    if let Some((var, value)) = parse_assign(t) {
        return Ok(Stmt::Assign { var, value });
    }

    let _ = lineno;
    Ok(Stmt::Raw(line))
}

fn is_dialogue_open(t: &str) -> bool {
    // `@1(` / `@0(`：@ + 数字 + (
    let Some(rest) = t.strip_prefix('@') else {
        return false;
    };
    let Some(num) = rest.strip_suffix('(') else {
        return false;
    };
    !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())
}

/// 解析对白块 `@1(` … `@@)`。
///
/// # 块是整体
///
/// `docs/45` 用全部 41 个 pak 实测：`@1(` 块共 **17977** 个，最大 3 行 ——
/// 3 行正好是对白窗口的物理容量（y=384/408/432，行距 24）。
/// 也就是说 **一个 `@1(` 块 = 一屏对白**，一次显示、整体推进，不逐行。
///
/// **真实正文行数**（去掉所有空白行后）分布：
///
/// ```text
/// 0 行正文:   79 块   ← 整块只有空格
/// 1 行正文: 5125 块
/// 2 行正文: 8851 块
/// 3 行正文: 3922 块
/// ```
///
/// # 空行：真实存在，共 1128 块（6.27%）
///
/// 早先的注释写「零空行」，那是**统计口径错误**：按 `\r\n` 切分后
/// `@@)` 前还有一个换行，会切出一个边界空串；把这个边界空串当成
/// 正文行之一，就会把「2 行正文 + 1 个真空行」数成「3 行」。
///
/// 去掉边界后重新统计（`blk-unit` 提出，lead 独立复算确认）：
///
/// ```text
/// 去边界后仍含空行   1128 块 / 17977 块 = 6.27%
/// 空行位置（块行数, 索引）→ 次数：
///   (2, 1) → 302     ← 2 行块里第 2 行是空行
///   (3, 2) → 826     ← 3 行块里第 3 行是空行
///   (3, 1) → 2       ← 极少见：中间行是空行
/// ```
///
/// 空行与纯空格行的处理见函数体内注释（已按 `sub_41DD70` 逆向确认）：
/// **真空行被吞掉，纯空格行保留**。
///
/// # 一个被证伪的推断（记录以免重犯）
///
/// 我曾从「原版预建 3 个文本框 + 按 `COM_1/COM_2/COM_3` 取内容」
/// （`GA_chs_window.c` L12204-12229、`sub_4115F0`）推断：`@1(` 块应该
/// 被切成 3 个 `COM_n` 槽 —— 并打算把 `lines: Vec<String>` 改成固定 3 槽。
///
/// **这个推断是错的。** 逆向确认（`docs/47`）：
///
/// - `COM_1/2/3` 是 `tbi_NN.tbl` 里的**预生成键**（舰内游走的分区介绍文本，
///   明文可在 `gadat000.pak#2` 等 12 个条目里读到），由 `sub_40FF90`
///   按 192 字节/块读入内存数组，再由 `sub_4115F0` 逐键取出。
/// - `@1(` 的文本走**完全不同的逐行路径**，从不经过 `COM_n`。
/// - `.scn` 里既无 `BLOCK` 也无 `COM_` 键（实测 16366 个条目里
///   `COM_` 的出现全部集中在 IIDX 表条目，不在脚本里）。
/// - `CIdxRead` 的 24 个成员函数**没有任何写接口**，exe 结构上不可能
///   运行时构造 IIDX。
///
/// ⇒ 两套机制无关。`Vec<String>` 是合适的数据模型，**不要**改成固定 3 槽。
/// 3 只是对白模式一屏的**文本框数量**（`y=384/408/432`），不是数据容量；
/// `@1(` 的运行时槽实际是 17 个 × 516 B（`sub_41EF70`，L24287）。
///
/// # 已知边界：`@0(` 块不受「最多 3 行」这条约束
///
/// 全量实测里另有 **29 个 `@0(` 块**（不是 `@1(`），其中 26 个超过 3 行
/// （最多 9 行）、1 个只有 1 行。它们的语义（是否是另一种窗口/分页）**尚未逆向**，
/// 按章程「D 级是停下，不是自己实现」，这里**不做任何特殊处理**，与 `@1(` 走同一条
/// 解析路径。空行/空格行的处理对它们同样适用。
///
/// # 那 79 个「0 行正文」的块
///
/// 它们不是空块，而是**只有空格**的行（`b' '` / `b'     '`）。
/// 原版语义**未确认**（可能是「点击继续」的停顿屏、排版占位、或作者残留）。
/// 按章程「D 级是停下，不是自己实现」，这里**不实现任何猜测语义** ——
/// 跳过空白行后它们得到 `lines = []`，推进逻辑照常前进。这是待验证的选择，
/// 已记入 `docs/27` D15。
///
/// 注意：只跳 `trim().is_empty()`；带缩进的正文行原样保留（实测 303 行带缩进，
/// 缩进有意义）。
///
/// # 已知边界：`@0(` 块不受「最多 3 行」这条约束
///
/// 全量实测里另有 **29 个 `@0(` 块**（不是 `@1(`），其中 26 个超过 3 行
/// （最多 9 行）、1 个只有 1 行。它们的语义（是否是另一种窗口/分页）**尚未逆向**，
/// 按章程「D 级是停下，不是自己实现」，这里**不做任何特殊处理**，与 `@1(` 走同一条
/// 解析路径。跳过空行对它们同样适用（空行不显示）。
fn parse_dialogue(cur: &mut Cursor<'_>) -> Result<Stmt, ParseError> {
    let open_line = cur.lineno();
    let head = cur.peek().unwrap_or_default().trim().to_string();
    let id = head
        .trim_start_matches('@')
        .trim_end_matches('(')
        .to_string();
    cur.pos += 1;

    let mut lines = Vec::new();
    while cur.pos < cur.lines.len() {
        let l = cur.peek().unwrap_or_default();
        let t = l.trim();
        if t == "@@)" || t == "@)" {
            cur.pos += 1;
            return Ok(Stmt::Dialogue(DialogueBlock {
                id,
                lines,
                line: open_line,
            }));
        }
        // 空行 vs 纯空格行：按原版读取器语义区分（已逆向确认）。
        //
        // `sub_41DD70`（`GA_chs_window.c` L23393 起，184 B）是原版取一行的函数：
        //
        //     v3 = 0;                              // 本行已累积的字节数
        //     if ( *v5 == 13 ) {                   // '\r'
        //         if ( v5[1] == 10 ) ...           // '\n'
        //         if ( v3 ) { ++pos; break; }      // 有内容 -> 结束这一行
        //     }                                    // v3 == 0（真空行）-> 不 break，继续读
        //     else { v2[v3] = *v5; ++v3; }         // 非 \r -> 存进缓冲，v3++
        //
        // ⇒ **真空行被读取器直接吞掉**（`v3 == 0` 时不 break，继续扫下一行）
        // ⇒ **纯空格行照常返回**（空格走 else 分支进了缓冲，`v3 > 0`）
        //
        // 所以这里必须用 `!l.is_empty()`（严格空串）而不是 `!t.is_empty()`
        // （trim 后空）。后者会把 `"   "` / `"　　 "` 这类纯空格行也吞掉，
        // 与原版不符 —— 实测数据里确有 79 个「整块只有空格」的块，
        // 原版会各自返回 1 行，我方原先会得到 `lines == []`。
        //
        // 旁证：原版另有 `asc_4E31F8 = "  "`（2 空格）与 `asc_4E3224 = " "`
        // （1 空格）两个特判常量（`sub_424490`，L28038），说明 1~2 个空格
        // 是「停顿」标记，≥3 个空格走普通空白行 —— 两者都**不是**空行。
        //
        // 注意 `split_lines` 已经剥掉了行尾 `\r`，所以 `l.is_empty()`
        // 只在真正的空行时为真，不会误判。
        //
        // 顺带：这行也吃掉了 `@1(\r\n` 与 `\r\n@@)` 因切行产生的边界空串
        // （它们本身也是真空行，原版同样吞掉）。
        if !l.is_empty() {
            // 正文逐字节保留（行首缩进与纯空格行都有意义：实测 303 行带缩进）
            lines.push(l.to_string());
        }
        cur.pos += 1;
    }

    Err(err(
        ParseErrorKind::UnterminatedDialogue,
        open_line,
        "对白块没有 `@@)` 收尾",
    ))
}

/// 解析选项块 `@(ss` … `@)ss`。
fn parse_choice(cur: &mut Cursor<'_>) -> Result<Stmt, ParseError> {
    let open_line = cur.lineno();
    cur.pos += 1;

    let mut items = Vec::new();
    while cur.pos < cur.lines.len() {
        let l = cur.peek().unwrap_or_default();
        let t = l.trim();
        if t == "@)ss" {
            cur.pos += 1;
            return Ok(Stmt::Choice(ChoiceBlock {
                items,
                line: open_line,
            }));
        }
        if t.is_empty() {
            cur.pos += 1;
            continue;
        }
        if t.starts_with('\\') {
            match parse_command(t) {
                Some(cmd) => items.push(ChoiceItem::Command(cmd)),
                None => items.push(ChoiceItem::Raw(l.to_string())),
            }
        } else if parse_scene_header(t).is_some()
            || t == "}/"
            || t == "["
            || t.starts_with(']')
            || is_dialogue_open(t)
        {
            // 块内出现结构符号 = 选项块没闭合。不猜，报错。
            return Err(err(
                ParseErrorKind::UnterminatedChoice,
                open_line,
                format!("选项块内遇到结构行 `{t}`，说明缺少 `@)ss`"),
            ));
        } else {
            items.push(ChoiceItem::Text(l.to_string()));
        }
        cur.pos += 1;
    }

    Err(err(
        ParseErrorKind::UnterminatedChoice,
        open_line,
        "选项块没有 `@)ss` 收尾",
    ))
}

/// 解析条件块。
///
/// ```text
/// [
/// flg0791 == 1
/// ]{
///       ...body...
/// }
/// ```
///
/// ⚠ 实测 1628 个条件块**内部都只有一行表达式**，没有 `&&` / `||` 的样本
/// （docs/04 §4.4 已注明「不要假设支持」）。这里按「可能多行，用空格拼起来」
/// 处理，多行时拼出来的表达式如果解析不了，会落到 [`Expr::Raw`]，不会硬套。
fn parse_condition(cur: &mut Cursor<'_>) -> Result<(Stmt, Vec<usize>), ParseError> {
    let open_line = cur.lineno();
    cur.pos += 1; // 吃掉 `[`

    let mut expr_parts: Vec<String> = Vec::new();
    let mut found_body = false;
    while cur.pos < cur.lines.len() {
        let l = cur.peek().unwrap_or_default();
        let t = l.trim();
        // `]{` 是实测形态；`]`、`] {`、`]}` 等变体一并容忍 ——
        // 只要求「以 `]` 开头且后面跟或不跟 `{`」，判不了就让上层落 Raw，不猜。
        if t.starts_with(']') && t.chars().all(|c| c == ']' || c == '{' || c == ' ') {
            found_body = true;
            cur.pos += 1;
            break;
        }
        if t == "[" {
            return Err(err(
                ParseErrorKind::UnterminatedCondition,
                open_line,
                "条件块里又遇到 `[`，说明缺少 `]{`",
            ));
        }
        if !t.is_empty() {
            expr_parts.push(t.to_string());
        }
        cur.pos += 1;
    }

    if !found_body {
        return Err(err(
            ParseErrorKind::UnterminatedCondition,
            open_line,
            "条件块没有 `]{`",
        ));
    }

    // 条件表达式：实测有两种形态
    //
    // 1. 单行（1578 个）：`flg0791 == 1`
    // 2. 多行（50 个）：每行一个独立条件，**没有 `&&` / `||` 连接符**，
    //    语义是隐式 AND —— docs/08 §0 已用 IDA（`sub_41ED80`）确认。
    //
    // ⚠ 绝不能把多行 `join(" ")` 成一行：`flg0453 == 0 flg0455 == 0` 解析必然失败，
    // 会把**本来能看懂的东西**错判成 `Expr::Raw`。这是本 crate 修过的一个真 bug。
    let expr = if expr_parts.len() == 1 {
        match parse_condition_expr(&expr_parts[0]) {
            Some(e) => e,
            None => Expr::Raw(expr_parts[0].clone()),
        }
    } else if expr_parts.is_empty() {
        Expr::Raw(String::new())
    } else {
        Expr::And(
            expr_parts
                .iter()
                .map(|part| match parse_condition_expr(part) {
                    Some(e) => e,
                    None => Expr::Raw(part.clone()),
                })
                .collect(),
        )
    };

    let (body, body_lines) = parse_body(cur, 1)?;

    // 吃掉结尾的 `}`
    if let Some(l) = cur.peek() {
        let t = l.trim();
        if t == "}" {
            cur.pos += 1;
        } else if t == "}/" {
            // 条件块少写了 `}`，直接碰上了场景结尾。不猜，不消费，交给上层。
            return Err(err(
                ParseErrorKind::UnclosedConditionBody,
                open_line,
                "条件块缺少 `}`（遇到了 `}/`）",
            ));
        } else {
            return Err(err(
                ParseErrorKind::UnclosedConditionBody,
                open_line,
                "条件块缺少 `}`",
            ));
        }
    } else {
        return Err(err(
            ParseErrorKind::UnclosedConditionBody,
            open_line,
            "文件在条件块内结束",
        ));
    }

    let mut stmt_lines = Vec::with_capacity(body_lines.len() + 1);
    stmt_lines.push(open_line);
    stmt_lines.extend(body_lines);
    Ok((Stmt::Cond { expr, body }, stmt_lines))
}

// ----------------------------------------------------------------------
// 指令
// ----------------------------------------------------------------------

/// 解析 `\Name(args)` 或 `\Name`。
///
/// 返回 `None` 表示形状不认识（例如实测里的 `\仱` —— 反斜杠后面直接跟了
/// 一个 GBK 汉字，56 次），调用方会把它放进 [`Stmt::Raw`]。
fn parse_command(t: &str) -> Option<Command> {
    let rest = t.strip_prefix('\\')?;

    // 有形参
    if let Some(open) = rest.find('(') {
        if !rest.ends_with(')') {
            return None;
        }
        let name = &rest[..open];
        if !is_cmd_name(name) {
            return None;
        }
        let inner = &rest[open + 1..rest.len() - 1];
        let args = parse_args(inner);
        return Some(Command {
            name: name.to_string(),
            args,
        });
    }

    // 无形参（实测只有 `\ParamWin`）
    let name = rest.trim();
    if !is_cmd_name(name) {
        return None;
    }
    Some(Command {
        name: name.to_string(),
        args: Vec::new(),
    })
}

/// 从行内任意 `\` 位置尝试解析一个前缀指令 `\Name(args)` 或 `\Name`。
///
/// 与 [`parse_command`] 的区别在于允许命令后紧跟正文或下一条指令；
/// 返回 `(Command, consumed_utf8_bytes)`，供 VM 展开对话块内的行内指令
/// （对齐原版 `sub_421AC0` 写字主循环遇 `0x5c` 触发 `sub_420A00` 的行为）。
///
/// 若参数括号不闭合或指令名非法则返回 `None`。
pub fn parse_inline_command_prefix(t: &str) -> Option<(Command, usize)> {
    let rest = t.strip_prefix('\\')?;
    let name_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric())
        .count();
    let name = &rest[..name_len];
    if !is_cmd_name(name) {
        return None;
    }

    let after_name = &rest[name_len..];
    if let Some(after_open) = after_name.strip_prefix('(') {
        let bytes = after_open.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'{' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                if let Some(close) = after_open[i + 2..].find("}}") {
                    i = i + 2 + close + 2;
                    continue;
                }
            }
            if bytes[i] == b')' {
                let inner = &after_open[..i];
                let consumed = 1 + name_len + 1 + i + 1;
                return Some((
                    Command {
                        name: name.to_string(),
                        args: parse_args(inner),
                    },
                    consumed,
                ));
            }
            i += utf8_len(bytes[i]);
        }
        return None;
    }

    // 无形参指令：若紧跟 ')' 则一并消费（对应原版 0x421C63）。
    let extra_paren = usize::from(after_name.starts_with(')'));
    let consumed = 1 + name_len + extra_paren;
    Some((
        Command {
            name: name.to_string(),
            args: Vec::new(),
        },
        consumed,
    ))
}

/// 指令名必须是纯 ASCII 字母数字。
///
/// 引擎用 `_strnicmp` 做前缀匹配（docs/07 §2），指令名本身全 ASCII，
/// 所以出现非 ASCII 就说明这一行不是正常指令。
///
/// # 关于实测里的 `\` + 两个非 ASCII 字节（56 处）
///
/// 真实数据里有 56 行形如 `\` 后跟字节 `81 A4`：
///
/// - 按 **GBK** 解是「仱」（`U+4EF1`），看不出是哪个指令；
/// - 按 **Shift-JIS** 解是「▽」—— 这是个可疑线索，但**只是形状上的巧合**，
///   本项目没有「脚本里含 SJIS 残留」的其它证据，**不据此下结论**。
/// - docs/07 §1.2 的指令指针表里，索引 7 就是**单独一个 `\`**。
///   引擎的 `_strnicmp(buf, "\\", 1)` 只比 1 个字节，所以 `\仱` 会被匹配成
///   指令 #7（无形参）。这是**从匹配函数语义推出的**，需要逆向确认后
///   才能把这类行归成指令。
///
/// 在拿到结论之前，这 56 行一律进 [`Stmt::Raw`]，**不硬套成 `Command("\")`**。
fn is_cmd_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 32 && name.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// 切参数。
///
/// 只在 `,` 上切，并且**不切进 `{{ ... }}` 里**
/// （实测 `\Voice(GAE01001,3)`）。
fn parse_args(inner: &str) -> Vec<Arg> {
    let inner = inner.trim();
    if inner.is_empty() {
        return Vec::new();
    }

    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let bytes = inner.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        // `{{` ... `}}` 整体当作一个参数
        if bytes[i] == b'{' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
            if let Some(close) = inner[i + 2..].find("}}") {
                cur.push_str(&inner[i..i + 2 + close + 2]);
                i = i + 2 + close + 2;
                continue;
            }
        }
        if bytes[i] == b',' {
            parts.push(cur.trim().to_string());
            cur.clear();
            i += 1;
            continue;
        }
        // 注意：不能按字符边界切，中文是 Latin-1 单字节映射，这里按字节安全
        let ch_len = utf8_len(bytes[i]);
        cur.push_str(&inner[i..i + ch_len]);
        i += ch_len;
    }
    parts.push(cur.trim().to_string());

    parts.iter().map(|p| classify_arg(p)).collect()
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >> 5 == 0b110 {
        2
    } else if b >> 4 == 0b1110 {
        3
    } else if b >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

/// 给一个参数做**词法**分类（不含任何语义解释）。
fn classify_arg(s: &str) -> Arg {
    if s.is_empty() {
        return Arg::Raw(String::new());
    }
    // 整数（保留前导零：`\BGM(1,020,3,0,0)` 的 `020` 若转成 20 就丢信息了）
    if is_int_literal(s) {
        return match s.parse::<i64>() {
            Ok(v) => Arg::Int {
                value: v,
                text: s.to_string(),
            },
            Err(_) => Arg::Word(s.to_string()),
        };
    }
    // 浮点
    if is_float_literal(s) {
        return match s.parse::<f64>() {
            Ok(v) => Arg::Float {
                value: v,
                text: s.to_string(),
            },
            Err(_) => Arg::Word(s.to_string()),
        };
    }
    // `hh:mm`（`00:00`、`12:19`）
    if is_time_literal(s) {
        return Arg::Time(s.to_string());
    }
    // 单词：`GAE01002`、`GAE01001`、`w004`、`R00001`
    if s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Arg::Word(s.to_string());
    }
    if s.starts_with("{{") && s.ends_with("}}") {
        return Arg::Word(s.to_string());
    }
    if s.bytes().all(|b| b >= 0x80 || b.is_ascii_graphic()) {
        return Arg::Word(s.to_string());
    }
    Arg::Raw(s.to_string())
}

fn is_int_literal(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit())
}

fn is_float_literal(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    let Some((a, b)) = body.split_once('.') else {
        return false;
    };
    !a.is_empty()
        && !b.is_empty()
        && a.bytes().all(|x| x.is_ascii_digit())
        && b.bytes().all(|x| x.is_ascii_digit())
}

fn is_time_literal(s: &str) -> bool {
    let Some((a, b)) = s.split_once(':') else {
        return false;
    };
    !a.is_empty()
        && a.len() <= 2
        && b.len() == 2
        && a.bytes().all(|x| x.is_ascii_digit())
        && b.bytes().all(|x| x.is_ascii_digit())
}

// ----------------------------------------------------------------------
// 赋值
// ----------------------------------------------------------------------

fn is_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .next()
            .map(|b| b.is_ascii_alphabetic() || b == b'_')
            == Some(true)
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// 解析赋值行。返回 `None` 表示不是赋值。
fn parse_assign(t: &str) -> Option<(String, Expr)> {
    // 找赋值运算符。顺序要紧：`+=` 之类必须先于 `=`；`==` 是条件，不是赋值。
    let bytes = t.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            // `==` → 这可能是一行条件表达式，不是赋值
            if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                return None;
            }
            if i > 0 {
                let prev = bytes[i - 1];
                let compound = match prev {
                    b'+' => Some(BinOp::Add),
                    b'-' => Some(BinOp::Sub),
                    b'*' => Some(BinOp::Mul),
                    b'/' => Some(BinOp::Div),
                    b'!' | b'<' | b'>' => return None,
                    _ => None,
                };
                let var_end = if compound.is_some() { i - 1 } else { i };
                let var = t[..var_end].trim();
                if !is_ident(var) {
                    return None;
                }
                let rhs_text = t[i + 1..].trim();
                if rhs_text.is_empty() {
                    return None;
                }
                let rhs = parse_expr_whole(rhs_text);
                return match compound {
                    Some(op) => Some((
                        var.to_string(),
                        Expr::Compound {
                            op,
                            rhs: Box::new(rhs),
                        },
                    )),
                    None => Some((var.to_string(), rhs)),
                };
            }
            return None;
        }
        i += 1;
    }
    None
}

// ----------------------------------------------------------------------
// 表达式
// ----------------------------------------------------------------------

/// 解析条件表达式（含比较运算符）。
fn parse_condition_expr(t: &str) -> Option<Expr> {
    if t.is_empty() {
        return None;
    }
    // 找比较运算符（两字符优先）
    let bytes = t.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let two = if i + 1 < bytes.len() {
            Some((bytes[i], bytes[i + 1]))
        } else {
            None
        };
        let op = match two {
            Some((b'=', b'=')) => Some((CmpOp::Eq, 2)),
            Some((b'!', b'=')) => Some((CmpOp::Ne, 2)),
            Some((b'>', b'=')) => Some((CmpOp::Ge, 2)),
            Some((b'<', b'=')) => Some((CmpOp::Le, 2)),
            Some((b'>', _)) => Some((CmpOp::Gt, 1)),
            Some((b'<', _)) => Some((CmpOp::Lt, 1)),
            _ => None,
        };
        if let Some((op, width)) = op {
            let lhs_text = t[..i].trim();
            let rhs_text = t[i + width..].trim();
            if lhs_text.is_empty() || rhs_text.is_empty() {
                return None;
            }
            let lhs = parse_expr_whole(lhs_text);
            let rhs = parse_expr_whole(rhs_text);
            return Some(Expr::Compare {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            });
        }
        i += 1;
    }
    // 没有比较运算符：整个当作一个普通表达式
    let e = parse_expr_whole(t);
    if e.is_raw() {
        None
    } else {
        Some(e)
    }
}

struct ExprParser<'a> {
    s: &'a str,
    b: &'a [u8],
    pos: usize,
    ok: bool,
}

/// 解析整个字符串；有多余字符就判失败（返回 [`Expr::Raw`]）。
///
/// 独立成自由函数是为了避免 `Self` 的 `'a` 被 `parse_whole` 的实参绑死。
fn parse_expr_whole(s: &str) -> Expr {
    let mut p = ExprParser::new(s);
    let e = p.expr();
    p.skip_ws();
    if !p.ok || p.pos != p.b.len() {
        return Expr::Raw(s.to_string());
    }
    e
}

impl<'a> ExprParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            s,
            b: s.as_bytes(),
            pos: 0,
            ok: true,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.b.len() && (self.b[self.pos] == b' ' || self.b[self.pos] == b'\t') {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }

    /// `expr := term (('+'|'-') term)*`
    fn expr(&mut self) -> Expr {
        let mut lhs = self.term();
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some(b'+') => BinOp::Add,
                Some(b'-') => BinOp::Sub,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.term();
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        lhs
    }

    /// `term := factor (('*'|'/') factor)*`
    fn term(&mut self) -> Expr {
        let mut lhs = self.factor();
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some(b'*') => BinOp::Mul,
                Some(b'/') => BinOp::Div,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.factor();
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        lhs
    }

    /// `factor := ['-'] (数字 | 浮点 | 标识符)`
    fn factor(&mut self) -> Expr {
        self.skip_ws();
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
            self.skip_ws();
        }
        let neg = self.pos > start;

        let begin = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if begin == self.pos {
            self.ok = false;
            return Expr::Raw(self.s[start..].to_string());
        }
        let token = &self.s[begin..self.pos];

        if is_int_literal(token) {
            let v: i64 = token.parse().unwrap_or(0);
            return Expr::Int(if neg { -v } else { v });
        }
        if is_float_literal(token) {
            let v: f64 = token.parse().unwrap_or(0.0);
            return Expr::Float(if neg { -v } else { v });
        }
        if is_ident(token) {
            if neg {
                // `-w004` 没有实测样本，判为看不懂
                self.ok = false;
                return Expr::Raw(self.s[start..self.pos].to_string());
            }
            return Expr::Var(token.to_string());
        }
        self.ok = false;
        Expr::Raw(self.s[start..self.pos].to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实 `.scn` 的换行是 CRLF，测试里统一用 `\r\n` 拼，更贴近真实输入。
    fn crlf(s: &str) -> String {
        s.replace('\n', "\r\n")
    }

    #[test]
    fn minimal_file() {
        let src = crlf("IDS0001:{\nw027 = 0\n}/");
        let script = parse(&src).expect("应当解析成功");
        assert_eq!(script.scenes.len(), 1);
        assert_eq!(script.scenes[0].id, "IDS0001");
        assert_eq!(
            script.scenes[0].body,
            vec![Stmt::Assign {
                var: "w027".into(),
                value: Expr::Int(0)
            }]
        );
    }

    #[test]
    fn multiple_scenes_in_one_file() {
        let src = crlf("IDS2000:{\nw030 = 0\n}/\nIDS2001:{\nw041 = 0\n}/\n");
        let script = parse(&src).expect("应当解析成功");
        assert_eq!(script.scenes.len(), 2);
        assert_eq!(script.scenes[0].id, "IDS2000");
        assert_eq!(script.scenes[1].id, "IDS2001");
    }

    #[test]
    fn non_ids_scene_header_is_accepted() {
        // 实测存在 `ID0454001:{`、`ID93X0001:{`
        let src = crlf("ID0454001:{\nw001 = 0\n}/");
        let script = parse(&src).unwrap();
        assert_eq!(script.scenes[0].id, "ID0454001");
    }

    #[test]
    fn labels_include_non_l_forms() {
        let src = crlf("IDS0001:{\n:L7090001\n:R00001\n:L04BL001\n}/");
        let script = parse(&src).unwrap();
        assert_eq!(
            script.scenes[0].body,
            vec![
                Stmt::Label("L7090001".into()),
                Stmt::Label("R00001".into()),
                Stmt::Label("L04BL001".into()),
            ]
        );
    }

    #[test]
    fn gotos_keep_arrow_suffix_verbatim() {
        let src = crlf("IDS0001:{\n>L7090002\n<L7090009\n>1010->IDS1001\n<IDS3001\n}/");
        let script = parse(&src).unwrap();
        assert_eq!(
            script.scenes[0].body,
            vec![
                Stmt::Goto {
                    forward: true,
                    target: "L7090002".into()
                },
                Stmt::Goto {
                    forward: false,
                    target: "L7090009".into()
                },
                Stmt::Goto {
                    forward: true,
                    target: "1010->IDS1001".into()
                },
                Stmt::Goto {
                    forward: false,
                    target: "IDS3001".into()
                },
            ]
        );
        // 拆开看也提供工具函数
        if let Stmt::Goto { target, .. } = &script.scenes[0].body[2] {
            assert_eq!(
                crate::ast::split_goto_target(target),
                ("1010", Some("IDS1001"))
            );
        }
    }

    #[test]
    fn compound_assignment_is_not_expanded() {
        let src = crlf("IDS0001:{\nw033 += w012\nw041 /= 2\n}/");
        let script = parse(&src).unwrap();
        assert_eq!(
            script.scenes[0].body[0],
            Stmt::Assign {
                var: "w033".into(),
                value: Expr::Compound {
                    op: BinOp::Add,
                    rhs: Box::new(Expr::Var("w012".into()))
                }
            }
        );
        assert_eq!(
            script.scenes[0].body[1],
            Stmt::Assign {
                var: "w041".into(),
                value: Expr::Compound {
                    op: BinOp::Div,
                    rhs: Box::new(Expr::Int(2))
                }
            }
        );
    }

    #[test]
    fn arithmetic_expression() {
        let src = crlf("IDS0001:{\nw010 = w020 + w030 * 2\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Assign { value, .. } = &script.scenes[0].body[0] else {
            panic!("应当是赋值");
        };
        // `+` 优先级低于 `*`：期望 w020 + (w030 * 2)
        let Expr::Binary {
            op: BinOp::Add,
            rhs,
            ..
        } = value
        else {
            panic!("顶层应当是加法，实际 {value:?}");
        };
        assert!(matches!(**rhs, Expr::Binary { op: BinOp::Mul, .. }));
    }

    #[test]
    fn condition_block() {
        let src = crlf("IDS0001:{\n[\nflg0791 == 1\n]{\nw030 = 1\n>L1000001\n}\n}/");
        let script = parse(&src).unwrap();
        let body = &script.scenes[0].body;
        assert_eq!(body.len(), 1);
        let Stmt::Cond { expr, body } = &body[0] else {
            panic!("应当是条件块");
        };
        assert_eq!(
            *expr,
            Expr::Compare {
                op: CmpOp::Eq,
                lhs: Box::new(Expr::Var("flg0791".into())),
                rhs: Box::new(Expr::Int(1))
            }
        );
        assert_eq!(body.len(), 2);
    }

    #[test]
    fn all_four_observed_comparison_operators() {
        for (text, op) in [
            ("w001 == 1", CmpOp::Eq),
            ("w001 >= 1", CmpOp::Ge),
            ("w001 <= 1", CmpOp::Le),
            ("w001 < 1", CmpOp::Lt),
        ] {
            let src = crlf(&format!("IDS0001:{{\n[\n{text}\n]{{\n}}\n}}/"));
            let script = parse(&src).unwrap();
            let Stmt::Cond { expr, .. } = &script.scenes[0].body[0] else {
                panic!("应当是条件块");
            };
            let Expr::Compare { op: got, .. } = expr else {
                panic!("应当是比较");
            };
            assert_eq!(*got, op, "输入 {text}");
        }
    }

    #[test]
    fn nested_condition_blocks() {
        let src = crlf("IDS0001:{\n[\nw001 == 1\n]{\n[\nw002 == 2\n]{\nw003 = 3\n}\n}\n}/");
        let script = parse(&src).unwrap();
        assert_eq!(script.stmt_count(), 3);
    }

    #[test]
    fn dialogue_block_keeps_indent_but_skips_blank_lines() {
        // 缩进有意义（实测 303 行带缩进）⇒ 保留；
        // **真空行**被原版读取器吞掉（`sub_41DD70`，v3==0 时不 break）⇒ 跳过。
        let src = crlf("IDS0001:{\n@1(\n  第一行\n\n  第二行\n@@)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert_eq!(d.id, "1");
        assert_eq!(d.lines, vec!["  第一行", "  第二行"]);
    }

    #[test]
    fn dialogue_block_keeps_space_only_lines() {
        // 纯空格行**不是**空行，原版照常返回一行。
        //
        // 证据：`sub_41DD70`（`GA_chs_window.c` L23393）里，空格会走
        // `else` 分支存进缓冲区并把 `v3` 加一，于是 `v3 > 0`，
        // 遇到 `\r\n` 时 `if (v3) { ++pos; break; }` 正常结束这一行。
        // 只有 `v3 == 0`（真空行）才会「不 break、继续扫」。
        //
        // 实测数据里确有 79 个「整块只有空格」的块，它们的行必须被保留，
        // 否则会退化成 `lines == []`（我方原先用 trim 判空就有这个 bug）。
        //
        // 旁证：另有 `asc_4E31F8 = "  "`（2 空格）和 `asc_4E3224 = " "`
        // （1 空格）两个特判常量（`sub_424490`，L28038），说明 1~2 个空格
        // 是「停顿」标记 —— 更不可能是空行。
        let src = crlf("IDS0001:{\n@1(\n第一行\n \n　　 \n@@)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert_eq!(
            d.lines,
            vec!["第一行", " ", "　　 "],
            "纯空格行必须保留：原版 sub_41DD70 只在 v3==0 时吞行"
        );
    }

    #[test]
    fn dialogue_block_of_only_spaces_keeps_one_line() {
        // 实测里那 79 个「整块只有空格」的块，取其中一个的原始形态：
        //   @1(\r\n<空格>\r\n@@)
        // 原版会得到 1 行，不是 0 行。
        let src = crlf("IDS0001:{\n@1(\n \n@@)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert_eq!(d.lines, vec![" "], "整块只有空格时仍是 1 行，不是 0 行");
    }

    #[test]
    fn dialogue_trailing_blank_line_is_skipped() {
        // `7090.scn` `IDS0740` 的真实形态：2 行正文 + 末尾 1 个真空行。
        // 空行必须不进 `lines`，否则会白白占掉对白窗口的一行屏位（物理容量 3 行）。
        let src = crlf("IDS0001:{\n@1(\n第一行\n第二行\n\n@@)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert_eq!(d.lines, vec!["第一行", "第二行"]);
    }

    #[test]
    fn dialogue_all_blank_body_yields_empty_lines() {
        // 极端情形：块里全是空行 ⇒ `lines` 为空（不是错误，原版就是「什么都不显示」）。
        let src = crlf("IDS0001:{\n@1(\n\n\n@@)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert!(d.lines.is_empty(), "全空行应得到空列表，实际 {:?}", d.lines);
    }

    #[test]
    fn dialogue_id_zero_is_kept() {
        let src = crlf("IDS0001:{\n@0(\n正文\n@@)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert_eq!(d.id, "0");
    }

    #[test]
    fn choice_block() {
        let src = crlf("IDS0740:{\n@(ss\n\\SelStart(0)\n选项一\n选项二\n@)ss\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Choice(c) = &script.scenes[0].body[0] else {
            panic!("应当是选项块");
        };
        assert_eq!(c.items.len(), 3);
        assert!(matches!(&c.items[0], ChoiceItem::Command(cmd) if cmd.is("SelStart")));
        assert!(matches!(&c.items[1], ChoiceItem::Text(t) if t == "选项一"));
    }

    #[test]
    fn commands_with_and_without_parens() {
        let src = crlf(
            "IDS0001:{\n\\Voice(GAE01002,3)\n\\ParamWin\n\\gFade(0,0,1.0)\n\\TimeSet(00:00)\n\\RatClear()\n}/",
        );
        let script = parse(&src).unwrap();
        let body = &script.scenes[0].body;

        let Stmt::Command { name, args } = &body[0] else {
            panic!("应当是指令");
        };
        assert_eq!(name, "Voice");
        assert_eq!(
            args,
            &vec![
                Arg::Word("GAE01002".into()),
                Arg::Int {
                    value: 3,
                    text: "3".into()
                }
            ]
        );

        let Stmt::Command { name, args } = &body[1] else {
            panic!("应当是指令");
        };
        assert_eq!(name, "ParamWin");
        assert!(args.is_empty());

        let Stmt::Command { args, .. } = &body[2] else {
            panic!("应当是指令");
        };
        assert!(
            matches!(&args[2], Arg::Float { value, .. } if (*value - 1.0).abs() < f64::EPSILON)
        );

        let Stmt::Command { args, .. } = &body[3] else {
            panic!("应当是指令");
        };
        assert_eq!(args, &vec![Arg::Time("00:00".into())]);

        let Stmt::Command { args, .. } = &body[4] else {
            panic!("应当是指令");
        };
        assert!(args.is_empty());
    }

    #[test]
    fn leading_zeros_are_preserved_in_args() {
        let src = crlf("IDS0001:{\n\\BGM(1,020,3,0,0)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Command { args, .. } = &script.scenes[0].body[0] else {
            panic!("应当是指令");
        };
        assert_eq!(
            args[1],
            Arg::Int {
                value: 20,
                text: "020".into()
            }
        );
    }

    #[test]
    fn voice_arg_with_mustache_is_one_arg() {
        let src = crlf("IDS0001:{\n\\Voice(GAE01001,3)\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Command { args, .. } = &script.scenes[0].body[0] else {
            panic!("应当是指令");
        };
        assert_eq!(args.len(), 2);
        assert_eq!(args[0], Arg::Word("GAE01001".into()));
    }

    #[test]
    fn non_ascii_command_name_goes_to_raw() {
        // 实测 56 次：反斜杠后直接跟一个 GBK 汉字
        let src = crlf("IDS0001:{\n\\\u{00A4}\u{00B1}\n}/");
        let script = parse(&src).unwrap();
        assert!(matches!(&script.scenes[0].body[0], Stmt::Raw(_)));
    }

    #[test]
    fn unrecognized_lines_are_kept_as_raw() {
        let src = crlf("IDS0001:{\n/\n随便什么垃圾 ???\n}/");
        let script = parse(&src).unwrap();
        let body = &script.scenes[0].body;
        assert_eq!(body.len(), 2);
        assert_eq!(body[0], Stmt::Raw("/".into()));
        assert_eq!(body[1], Stmt::Raw("随便什么垃圾 ???".into()));
    }

    #[test]
    fn raw_keeps_trailing_whitespace_verbatim() {
        let src = crlf("IDS0001:{\n垃圾  \n}/");
        let script = parse(&src).unwrap();
        assert_eq!(script.scenes[0].body[0], Stmt::Raw("垃圾  ".into()));
    }

    #[test]
    fn unclosed_scene_is_an_error() {
        let src = crlf("IDS0001:{\nw001 = 0");
        let e = parse(&src).unwrap_err();
        assert_eq!(e.kind, ParseErrorKind::UnterminatedScene);
    }

    #[test]
    fn unclosed_dialogue_is_an_error() {
        let src = crlf("IDS0001:{\n@1(\n没有收尾\n}/");
        let e = parse(&src).unwrap_err();
        assert_eq!(e.kind, ParseErrorKind::UnterminatedDialogue);
    }

    #[test]
    fn unclosed_choice_is_an_error() {
        let src = crlf("IDS0001:{\n@(ss\n选项一\n}/");
        let e = parse(&src).unwrap_err();
        assert_eq!(e.kind, ParseErrorKind::UnterminatedChoice);
    }

    #[test]
    fn multiline_condition_is_implicit_and() {
        // 实测 50 个块是这种写法：每行一个独立条件，**没有连接符**
        let src = crlf("IDS0001:{\n[\nflg0453 == 0\nflg0455 == 0\n]{\nw001 = 1\n}\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Cond { expr, .. } = &script.scenes[0].body[0] else {
            panic!("应当是条件块");
        };
        let Expr::And(items) = expr else {
            panic!("多行条件应当解析成 And，实际 {expr:?}");
        };
        assert_eq!(items.len(), 2);
        assert!(matches!(
            &items[0],
            Expr::Compare {
                op: CmpOp::Eq,
                lhs,
                rhs
            } if **lhs == Expr::Var("flg0453".into()) && **rhs == Expr::Int(0)
        ));
        assert!(matches!(
            &items[1],
            Expr::Compare {
                op: CmpOp::Eq,
                lhs,
                rhs
            } if **lhs == Expr::Var("flg0455".into()) && **rhs == Expr::Int(0)
        ));
        // 关键：绝不能落成 Raw
        assert!(!expr.is_raw());
    }

    #[test]
    fn four_line_condition_is_implicit_and() {
        // 实测里最长的一例：4 行条件
        let src = crlf(
            "IDS0001:{\n[\nflg0227 == 1\nflg0234 == 1\nflg0236 == 1\nflg0237 == 1\n]{\nw001 = 1\n}\n}/",
        );
        let script = parse(&src).unwrap();
        let Stmt::Cond { expr, .. } = &script.scenes[0].body[0] else {
            panic!("应当是条件块");
        };
        let Expr::And(items) = expr else {
            panic!("4 行条件应当解析成 And");
        };
        assert_eq!(items.len(), 4);
        assert!(items.iter().all(|e| !e.is_raw()));
    }

    #[test]
    fn single_line_condition_is_not_wrapped_in_and() {
        // 单行条件不应被包成 And，保持原始的 Compare
        let src = crlf("IDS0001:{\n[\nflg0791 == 1\n]{\nw001 = 1\n}\n}/");
        let script = parse(&src).unwrap();
        let Stmt::Cond { expr, .. } = &script.scenes[0].body[0] else {
            panic!("应当是条件块");
        };
        assert!(matches!(expr, Expr::Compare { .. }));
    }

    #[test]
    fn empty_input_gives_empty_script() {
        assert!(parse("").unwrap().scenes.is_empty());
        assert!(parse("\r\n\r\n").unwrap().scenes.is_empty());
    }

    // ------------------------------------------------------------------
    // GBK 尾字节陷阱：中文里出现 `{` `}` `\` `@` 这些 ASCII 字节时不能误判
    // ------------------------------------------------------------------

    #[test]
    fn gbk_trail_bytes_do_not_break_structure() {
        // 构造一段含 0x5B/0x5C/0x5D/0x40/0x7B/0x7D 等「危险尾字节」的 GBK 字节
        let gbk: &[u8] = &[
            0x49, 0x44, 0x53, 0x30, 0x30, 0x30, 0x31, 0x3A, 0x7B, 0x0D, 0x0A, // IDS0001:{\r\n
            0x81, 0x5C, 0x81, 0x5D, 0x81, 0x40, 0x81, 0x7B, 0x81, 0x7D, 0x0D,
            0x0A, // 危险字节行
            0x7D, 0x2F, 0x0D, 0x0A, // }/\r\n
        ];
        let script = parse_bytes(gbk).expect("应当解析成功");
        assert_eq!(script.scenes.len(), 1);
        let body = &script.scenes[0].body;
        assert_eq!(body.len(), 1);
        let Stmt::Raw(line) = &body[0] else {
            panic!("应当是 Raw");
        };
        // 一个字节都不许丢
        let back = text::text_to_bytes(line).unwrap();
        assert_eq!(
            back,
            vec![0x81, 0x5C, 0x81, 0x5D, 0x81, 0x40, 0x81, 0x7B, 0x81, 0x7D]
        );
    }

    #[test]
    fn gbk_bytes_inside_dialogue_survive_everywhere() {
        let gbk: &[u8] = &[
            b'I', b'D', b'S', b'0', b'0', b'0', b'1', b':', b'{', 0x0D, 0x0A, b'@', b'1', b'(',
            0x0D, 0x0A, 0x81, 0x7B, 0x81, 0x7D, 0x0D, 0x0A, b'@', b'@', b')', 0x0D, 0x0A, b'}',
            b'/', 0x0D, 0x0A,
        ];
        let script = parse_bytes(gbk).unwrap();
        let Stmt::Dialogue(d) = &script.scenes[0].body[0] else {
            panic!("应当是对白块");
        };
        assert_eq!(
            text::text_to_bytes(&d.lines[0]).unwrap(),
            vec![0x81, 0x7B, 0x81, 0x7D]
        );
    }

    #[test]
    fn bom_is_tolerated() {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(b"IDS0001:{\r\nw001 = 0\r\n}/\r\n");
        let script = parse_bytes(&bytes).unwrap();
        assert_eq!(script.scenes[0].id, "IDS0001");
    }

    #[test]
    fn lf_only_newlines_are_tolerated() {
        let script = parse("IDS0001:{\nw001 = 0\n}/\n").unwrap();
        assert_eq!(script.scenes[0].body.len(), 1);
    }
}

/// 读档位置换算需要的两张表：行首字节偏移（`Script::line_starts`）与每条摊平
/// 指令的源码行（`Scene::stmt_lines`）。见 `docs/114`。
#[cfg(test)]
mod position_tests {
    use super::*;

    const SRC: &str = "IDS1:{\r\nw1 = 1\r\n@1(\r\n中文\r\n@@)\r\n[\r\nw1 == 1\r\n]{\r\nw2 = 2\r\n}\r\n}/\r\n";

    #[test]
    fn line_starts_are_byte_offsets_into_the_original_script() {
        let s = parse(SRC).unwrap();
        assert_eq!(
            s.line_starts,
            vec![0, 8, 16, 21, 25, 30, 33, 42, 46, 54, 57],
            "每行的偏移按 char 计（Latin-1 映射后 1 char = 1 个原字节；真 UTF-8 的「中文」是 2 char，不是 6 字节）"
        );
        assert_eq!(s.line_at_byte(0), Some(1));
        assert_eq!(s.line_at_byte(8), Some(2), "第二行行首");
        assert_eq!(s.line_at_byte(21), Some(4), "正文行首（中文）");
        assert_eq!(s.line_at_byte(23), Some(4), "行内偏移仍归该行");
        assert_eq!(s.line_at_byte(25), Some(5), "@@) 行首");
        assert_eq!(s.line_at_byte(30), Some(6), "[ 行首");
        assert_eq!(s.line_at_byte(100_000), None, "超出脚本末尾（byte_len）→ None，不偷偷夹到最后一行");
        assert_eq!(s.line_at_byte(s.byte_len - 1), Some(11), "最后一个字节仍属最后一行");
        assert_eq!(Script::default().line_at_byte(0), None, "空表返回 None");
    }

    #[test]
    fn parse_bytes_with_gbk_reports_raw_byte_offsets() {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"IDS1:{\r\nw1 = 1\r\n@1(\r\n");
        raw.extend_from_slice(&[0xD6, 0xD0, 0xCE, 0xC4]); // GBK "中文"
        raw.extend_from_slice(b"\r\n@@)\r\n}/\r\n");
        let s = parse_bytes(&raw).unwrap();
        assert_eq!(s.line_starts, vec![0, 8, 16, 21, 27, 32], "GBK 双字节各占 1 字节");
        assert_eq!(s.line_at_byte(21), Some(4), "正文行首");
        assert_eq!(s.line_at_byte(26), Some(4), "正文最后一个字节");
        assert_eq!(s.line_at_byte(27), Some(5), "@@) 行首");
    }

    #[test]
    fn stmt_lines_follow_program_order_including_condition_marker_and_nested_body() {
        let s = parse(SRC).unwrap();
        let sc = &s.scenes[0];
        // 2 w1=1, 3 @1(, 6 '[' → JumpIfFalse, 9 w2=2
        assert_eq!(sc.stmt_lines, vec![2, 3, 6, 9]);
        assert_eq!(sc.line, 1);
    }

    #[test]
    fn stmt_lines_cover_dialogue_and_choice_as_single_lines() {
        let s = parse("IDS1:{\r\n@(ss\r\nA\r\nB\r\n@)ss\r\n@1(\r\nx\r\n@@)\r\n}/\r\n").unwrap();
        assert_eq!(s.scenes[0].stmt_lines, vec![2, 6]);
    }
}
