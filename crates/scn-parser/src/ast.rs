//! 语法树。
//!
//! 结构完全依照 `docs/04-脚本与音频规格.md` §4.4 的实测语法，以及
//! `docs/07-脚本指令语义.md` §2 的「指令名大小写不敏感」结论。
//!
//! # 设计原则
//!
//! **只记录看得到的东西，不补语义。**
//!
//! - 已知语法 → 专用变体；
//! - 认得形状但不知道含义 → 保留原文 + 注明「未验证」；
//! - 完全不认识 → [`Stmt::Raw`]，**一个字都不丢**。
//!
//! 所有文本字段都是 GBK 字节的 Latin-1 无损映射（见 [`crate::text`]），
//! 逐字节可逆。

/// 一份完整的脚本文件。
///
/// 一个 `.scn` 文件里可以有**多个**场景块（实测 317 个文件共 786 个场景，
/// 最多的一份有 168 个）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Script {
    /// 场景块，按文件里的出现顺序。
    pub scenes: Vec<Scene>,
    /// 行首字节偏移表：`line_starts[i]` 是第 `i+1` 行行首在（去 BOM 后的）原始
    /// 解压字节流里的偏移。
    ///
    /// 读档恢复用：原版存档的 `var2` 头里存的是**解压流字节偏移**
    /// （`this+1768`，见 `docs/114`），要把它换算成我方 AST 的行号。
    /// 由 [`crate::parser::parse`] 填写；手工构造的 `Script` 可以是空表。
    pub line_starts: Vec<usize>,
    /// 脚本的总字节数（与 `line_starts` 同一口径：Latin-1 映射下 = char 数）。
    ///
    /// `line_at_byte` 用它把「超出末尾」的偏移判成 `None`（坏档的 PC 不应被
    /// 悄悄夹到最后一行去续播）。
    pub byte_len: usize,
}

/// 一个场景块：`IDS0740:{ ... }/`。
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// 场景 ID，即 `:{` 之前的那一段原文，例如 `IDS0740`、`ID0454001`、`ID93X0001`。
    ///
    /// ⚠ 实测存在 5 个**不遵循 `IDS####` 格式**的 ID（见 docs/04 §4.4 只写了
    /// `IDS<n>:{`，与真实数据不符）。这里按原文保存，不做规范化。
    pub id: String,

    /// 场景体内的语句；条件块内部的语句嵌套在 [`Stmt::Cond`] 的 `body` 里。
    pub body: Vec<Stmt>,

    /// 该场景在原文件里的起始行号（1 起）。
    pub line: usize,

    /// 每条**摊平后指令**对应的源码起始行号（1 起），顺序与
    /// `rt_vm::Program::compile` 生成的 `code` 完全一致。
    ///
    /// 条件块（`[` 行）产出一条 `JumpIfFalse`（记 `[` 那一行），随后是 body
    /// 里各语句的行号；对白块记 `@1(` 那一行、选项块记 `@(ss` 那一行。
    /// 读档时用「行号 → 指令下标」恢复执行位置（`docs/114`）。
    pub stmt_lines: Vec<usize>,
}

impl Script {
    /// 字节偏移 → 所在行号（1 起）。
    ///
    /// 偏移落在某行内（含行首）时返回该行；偏移小于第一行行首、
    /// 或 `offset >= byte_len`（超出脚本末尾）、或 `line_starts` 为空时返回 `None`。
    pub fn line_at_byte(&self, offset: usize) -> Option<usize> {
        if self.line_starts.is_empty() || offset >= self.byte_len {
            return None;
        }
        match self.line_starts.binary_search(&offset) {
            Ok(i) => Some(i + 1),
            Err(i) if i == 0 => None,
            Err(i) => Some(i),
        }
    }
}

/// 语句。
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// 标签定义：`:L7090001`。
    ///
    /// 实测标签名并不全是 `L` 开头：还有 `:R00001`、`:L04BL001`、`:L11C0001`、
    /// `:L0364019` 等。所以这里只去掉前导 `:`，其余原样保留。
    Label(String),

    /// 跳转：`>L7090002`（`forward = true`）/ `<L7090009`（`forward = false`）。
    ///
    /// `target` 是箭头符号之后的**全部原文**，可能不含 `->`，也可能含：
    ///
    /// | 原文 | `forward` | `target` | 实测条数 |
    /// |---|:---:|---|---:|
    /// | `>L7090002` | true | `L7090002` | 878 |
    /// | `>1010->IDS1001` | true | `1010->IDS1001` | 413 |
    /// | `>10A0->IDS1032` | true | `10A0->IDS1032` | 15 |
    /// | `>L11C0001` | true | `L11C0001` | 13 |
    /// | `<L7090009` | false | `L7090009` | 50 |
    /// | `<1152->L1152001` | false | `1152->L1152001` | 25 |
    /// | `<IDS3001` | false | `IDS3001` | 27 |
    ///
    /// ⚠ `>` 与 `<` 的**语义未验证**（docs/04 §12.2 第 13 条）。
    /// 这里只用 `forward`（写成 `>` 还是 `<`）区分，不代表「向前/向后跳」的结论。
    /// 需要拆分 `->` 请用 [`split_goto_target`]。
    Goto {
        /// 原文件里写的是 `>`（`true`）还是 `<`（`false`）。**只反映字符，不含语义。**
        forward: bool,
        /// 箭头之后的全部原文，可能是 `L7090002`、`1010->IDS1001`、`IDS3001` 等。
        target: String,
    },

    /// 赋值：`w027 = 0`、`flg1300 = 0`、`w029 = w030`。
    ///
    /// 复合赋值（`w033 += w012`、`w041 /= 2` 等）也归到这里，
    /// 区别体现在 [`Expr::Compound`] 上 —— 不会把 `+=` 悄悄改写成 `= x + y`。
    Assign {
        /// 目标变量名，原样保留（`w027`、`flg1300`）。
        var: String,
        /// 右值。复合赋值时是 [`Expr::Compound`]。
        value: Expr,
    },

    /// 条件块：
    ///
    /// ```text
    /// [
    /// flg0791 == 1
    /// ]{
    /// ...body...
    /// }
    /// ```
    ///
    /// ⚠ **实测没有 `else`**（1628 个条件块无一例外），条件全不成立时去哪
    /// **未验证**（docs/04 §12.2 第 14 条）。
    Cond {
        /// 条件表达式，通常是 [`Expr::Compare`]。
        expr: Expr,
        /// 条件成立时执行的语句。
        body: Vec<Stmt>,
    },

    /// 引擎指令：`\Voice(GAE01002,3)`，或无形参的 `\ParamWin`。
    ///
    /// `name` 保留**原始大小写**（实测 `\BGM` 与 `\bgm` 并存，1424 / 66 次）。
    /// 引擎侧用 `_strnicmp` 前缀匹配，大小写不敏感
    /// （docs/07 §2，`0x41F390`），所以比较请走 [`Command::is`]。
    Command {
        /// 指令名，**保留原始大小写**；比较请用 [`Command::is`]。
        name: String,
        /// 实参，按出现顺序；无形参时为空 `Vec`。
        args: Vec<Arg>,
    },

    /// 对白块：`@1(` … `@@)`。
    Dialogue(DialogueBlock),

    /// 选项块：`@(ss` … `@)ss`。
    Choice(ChoiceBlock),

    /// **无法识别**的原始行，一字不丢。
    ///
    /// 里面装的是该行的原文（已去掉行尾 CR）。解析器绝不静默丢弃任何一行。
    /// 具体都装了什么、各占多少，用 [`crate::stats::Stats`] 统计。
    Raw(String),
}

/// 对白块 `@1(` … `@@)`。
#[derive(Debug, Clone, PartialEq)]
pub struct DialogueBlock {
    /// `@` 与 `(` 之间的那段数字原文：实测只有 `"1"`（17977 次）和 `"0"`（29 次）。
    ///
    /// ⚠ 这两个数字**含义未验证**（docs/04 §12.2 第 4 条）。
    pub id: String,
    /// 正文各行，**逐字节保留**（含行首缩进与空行）。
    ///
    /// 不是 `String` 拼接：换行信息保留在 `Vec` 的分隔上，不额外造 `\r\n`。
    pub lines: Vec<String>,
    /// 该块在原文件里的起始行号（1 起）。
    pub line: usize,
}

/// 选项块 `@(ss` … `@)ss`。
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceBlock {
    /// 块内各行，按出现顺序。
    ///
    /// 实测结构恒为 `\SelStart(...)` 后跟 N 行纯文本（N = 2..5，257 个块无一例外），
    /// 这里不把它固化成一个「提示语 + 选项表」的结构 —— 那是语义推断，
    /// 未经证实（docs/04 §12.2 第 16 条）。
    pub items: Vec<ChoiceItem>,
    /// 该块在原文件里的起始行号（1 起）。
    pub line: usize,
}

/// 选项块里的一行。
#[derive(Debug, Clone, PartialEq)]
pub enum ChoiceItem {
    /// 纯文本行（通常是一个选项的文字）。
    Text(String),
    /// 指令行，例如 `\SelStart(0)`。
    Command(Command),
    /// 认不出来的行，原文保留。
    Raw(String),
}

/// 指令调用。
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    /// 指令名，**保留原始大小写**。
    pub name: String,
    /// 实参，按出现顺序；无形参时为空 `Vec`。
    pub args: Vec<Arg>,
}

impl Command {
    /// 大小写不敏感地比较指令名（等价于引擎侧的 `_strnicmp` 完全匹配）。
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// 规范化（全大写）的指令名，便于统计与打印。
    pub fn canonical(&self) -> String {
        self.name.to_ascii_uppercase()
    }
}

/// 指令的一个实参。
///
/// 参数**语义**全部未知（docs/04 §4.5 末：`[未知]` 每个指令的参数个数/类型/语义）。
/// 这里只做**词法分类**，并且每个数字都留着原文，避免前导零丢失
/// （`\BGM(1,020,3,0,0)` 的 `020` 若当成 `20` 就丢掉信息了）。
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// 十进制整数。`value` 是数值，`text` 是原文（含前导零）。
    Int {
        /// 解析出的数值（`020` → 20）。
        value: i64,
        /// 原文字面量（`020`、`006`），保留前导零。
        text: String,
    },
    /// 浮点（`1.0`、`0.3`、`2.0`）。
    Float {
        /// 解析出的数值。
        value: f64,
        /// 原文字面量（`1.0`），保留小数点后的写法。
        text: String,
    },
    /// `hh:mm` 形式的时间（`00:00`、`12:19`）。
    ///
    /// ⚠ 它到底是时间还是别的编号，未验证；只是形状上是 `数字:数字`。
    Time(String),
    /// 其余单词：`GAE01002`、`GAE01001`、`w004`、`R00001`。
    Word(String),
    /// 认不出来的参数原文。
    Raw(String),
}

/// 表达式。
///
/// 只覆盖实测出现过的形状。任何超出范围的写法都会落到 [`Expr::Raw`]，
/// 不会去猜。
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// 整数字面量（含负号）。
    Int(i64),
    /// 浮点字面量。
    Float(f64),
    /// 变量引用（`w027`、`flg1300`）。
    Var(String),
    /// 二元运算：`w010 = w020 + w030`、`w010 = w020 / 3`。
    Binary {
        /// 运算符。
        op: BinOp,
        /// 左操作数。
        lhs: Box<Expr>,
        /// 右操作数。
        rhs: Box<Expr>,
    },
    /// **复合赋值**的右值：`x += y` / `x -= y` / `x *= y` / `x /= y`。
    ///
    /// 单独开一个变体而不是展开成 `x = x + y`，因为「复合赋值」与「读改写」
    /// 在字节码层面未必等价，实测也拿不出等价性证据。
    Compound {
        /// 运算符（`+=` 对应 [`BinOp::Add`]）。
        op: BinOp,
        /// 右操作数（左操作数隐含就是 [`Stmt::Assign`] 的 `var`）。
        rhs: Box<Expr>,
    },
    /// 比较：用做 [`Stmt::Cond`] 的条件（`w004 >= w006`、`flg0791 == 1`）。
    Compare {
        /// 比较运算符。
        op: CmpOp,
        /// 左操作数。
        lhs: Box<Expr>,
        /// 右操作数。
        rhs: Box<Expr>,
    },
    /// **多行条件的隐式 AND**。
    ///
    /// 实测有 50 个条件块写成多行，每行一个独立条件、**没有任何连接符**：
    ///
    /// ```text
    /// [
    /// flg0453 == 0
    /// flg0455 == 0
    /// ]{
    /// ```
    ///
    /// `docs/08-脚本控制流.md` §0 已用 IDA 确认：**不支持 `&&` / `||`**，
    /// 但「多行条件 = 隐式 AND」（`sub_41ED80`）。真实数据里 `&&` / `||` 出现 0 次。
    ///
    /// 这里如实表达成 AND 而不是拼接成一行 —— 拼接会让表达式解析失败落进
    /// [`Expr::Raw`]，把**能看懂的东西当成看不懂的**。
    And(Vec<Expr>),
    /// 认不出来的表达式原文。
    Raw(String),
}

/// 算术运算符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// 加 `+`
    Add,
    /// 减 `-`
    Sub,
    /// 乘 `*`
    Mul,
    /// 除 `/`
    Div,
}

/// 比较运算符。
///
/// 实测只出现过 `==` / `>=` / `<=` / `<`。`!=` 与 `>` 一并实现了词法识别，
/// 但真实数据里**一次都没出现**（docs/04 §4.4 已注明「可能未覆盖全」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    /// 等于 `==`（实测 1552 次）
    Eq,
    /// 不等于 `!=`（实测 0 次）
    Ne,
    /// 大于等于 `>=`（实测 34 次）
    Ge,
    /// 小于等于 `<=`（实测 27 次）
    Le,
    /// 大于 `>`（实测 0 次）
    Gt,
    /// 小于 `<`（实测 15 次）
    Lt,
}

impl CmpOp {
    /// 该运算符的源码写法。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Ge => ">=",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Lt => "<",
        }
    }
}

impl BinOp {
    /// 该运算符的源码写法。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
        }
    }
}

/// 把 [`Stmt::Goto`] 的 `target` 拆成 `(第一段, 可选的 `->` 之后的第二段)`。
///
/// 纯字符串操作，不解释含义。
pub fn split_goto_target(target: &str) -> (&str, Option<&str>) {
    match target.split_once("->") {
        Some((a, b)) => (a.trim(), Some(b.trim())),
        None => (target.trim(), None),
    }
}

// ----------------------------------------------------------------------
// 遍历辅助
// ----------------------------------------------------------------------

impl Stmt {
    /// 该语句是不是「落在 [Stmt::Raw] 里」的东西。
    pub const fn is_raw(&self) -> bool {
        matches!(self, Self::Raw(_))
    }

    /// 若是指令语句，取出 `(名字, 实参)`。
    pub fn as_command(&self) -> Option<(&str, &[Arg])> {
        match self {
            Self::Command { name, args } => Some((name, args)),
            _ => None,
        }
    }
}

impl Expr {
    /// 该表达式是不是没有被解析出来。
    pub const fn is_raw(&self) -> bool {
        matches!(self, Self::Raw(_))
    }
}

impl Script {
    /// 按 ID 找场景（第一个命中）。
    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    /// 全部语句总数（含条件块内部的嵌套语句，递归计）。
    pub fn stmt_count(&self) -> usize {
        self.scenes.iter().map(|s| count_stmts(&s.body)).sum()
    }
}

/// 递归统计一组语句的数量。
pub fn count_stmts(body: &[Stmt]) -> usize {
    let mut n = 0usize;
    for stmt in body {
        n += 1;
        if let Stmt::Cond { body, .. } = stmt {
            n += count_stmts(body);
        }
    }
    n
}

/// 递归遍历所有语句（含条件块内部）。
pub fn visit<'a>(body: &'a [Stmt], f: &mut impl FnMut(&'a Stmt)) {
    for stmt in body {
        f(stmt);
        if let Stmt::Cond { body, .. } = stmt {
            visit(body, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_goto_handles_both_forms() {
        assert_eq!(split_goto_target("L7090002"), ("L7090002", None));
        assert_eq!(
            split_goto_target("1010->IDS1001"),
            ("1010", Some("IDS1001"))
        );
        assert_eq!(split_goto_target("IDS3001"), ("IDS3001", None));
    }

    #[test]
    fn command_match_is_case_insensitive() {
        let cmd = Command {
            name: "bgm".into(),
            args: vec![],
        };
        assert!(cmd.is("BGM"));
        assert!(cmd.is("bgm"));
        assert!(cmd.is("Bgm"));
        assert!(!cmd.is("BGMX"));
        assert_eq!(cmd.canonical(), "BGM");
    }

    #[test]
    fn count_stmts_recurses_into_cond() {
        let body = vec![
            Stmt::Label("L1".into()),
            Stmt::Cond {
                expr: Expr::Compare {
                    op: CmpOp::Eq,
                    lhs: Box::new(Expr::Var("flg0001".into())),
                    rhs: Box::new(Expr::Int(1)),
                },
                body: vec![Stmt::Raw("x".into()), Stmt::Raw("y".into())],
            },
        ];
        assert_eq!(count_stmts(&body), 4);
    }
}
