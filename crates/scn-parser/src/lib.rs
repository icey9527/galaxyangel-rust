//! 《银河天使》初代 `.scn` 脚本的**词法 + 语法解析器**。
//!
//! > **只做解析，不做执行。**
//! > 执行语义（`>`/`<` 到底怎么跳、条件不成立去哪、指令参数含义）在逆向结论
//! > 出来之前一律不实现 —— 见 `docs/07-脚本指令语义.md` §4 的未完成清单。
//!
//! # 这是什么格式
//!
//! `.scn` 是**明文文本脚本 + 自定义指令集**，不是字节码，不需要 VM 解释器
//! （`docs/04-脚本与音频规格.md` §0）。编码是 **GBK/GB18030 简体中文**
//! （§4.3，实测确认已汉化，不是日文 Shift-JIS、不是 UTF-8）。换行是 CRLF。
//!
//! # 快速上手
//!
//! ```no_run
//! use scn_parser::{parse_bytes, Stats};
//!
//! // raw 是 .scn 的原始 GBK 字节
//! # let raw: Vec<u8> = b"IDS0001:{\r\nw027 = 0\r\n}/\r\n".to_vec();
//! let script = parse_bytes(&raw)?;
//! for scene in &script.scenes {
//!     println!("场景 {}：{} 条语句", scene.id, scene.body.len());
//! }
//!
//! // 统计（`Stmt::Raw` 占比是这个项目的核心诚实指标）
//! let stats = Stats::collect([&script]);
//! println!("{}", stats.report());
//! # Ok::<(), scn_parser::ParseError>(())
//! ```
//!
//! # 三个必须知道的约定
//!
//! ## 1. 编码：不解码中文，只做无损映射
//!
//! 零外部依赖，所以不背 GBK 映射表。原始字节经
//! [`text::bytes_to_text`] 做 **Latin-1 逐字节映射**：一个字节 = 一个 `char`，
//! 完全可逆。中文在 `String` 里看着像乱码，但它**就是原始 GBK 字节**，
//! 用 [`text::text_to_bytes`] 取回来再交给 UI 层的 GBK 解码器即可。
//!
//! 这样做之所以安全，是因为 **GBK 尾字节范围 `0x40..=0xFE` 不含任何语法分隔符**
//! （`,` `(` `)` `=` `<` `>` `:` 都在 `0x40` 以下），解析器只在**行首**
//! 识别结构性符号。详见 [`text`] 模块文档里的表。
//!
//! ## 2. 认不出的东西进 [`Stmt::Raw`]，绝不丢弃、绝不猜
//!
//! [`ParseError`] 只用于**结构兜不住**的情况（块没闭合）。所有「这一行
//! 我看不懂」都变成 [`Stmt::Raw`] 保留原文，并由 [`Stats`] 统计占比。
//!
//! ## 3. 指令名大小写不敏感
//!
//! 引擎用 `_strnicmp` 做前缀匹配（`docs/07-脚本指令语义.md` §2，`VAsub_41F390`）。
//! 实测 `\BGM` 与 `\bgm`、`\exit` 与 `\Exit` 并存。
//! AST 里**保留原始大小写**（统计用），比较请用 [`ast::Command::is`]。
//!
//! # 已知的、有意为之的「不实现」
//!
//! | 项 | 状态 | 依据 |
//! |---|---|---|
//! | `>` / `<` 的跳转语义 | 只记录方向符号，不解释 | docs/04 §12.2-13 |
//! | 条件块无 else 时的行为 | 不实现 | docs/04 §12.2-14 |
//! | `&&` / `\|\|` 复合条件 | 词法上不支持（1628 样本里 0 例） | docs/04 §4.4 |
//! | `@1` / `@0` 数字含义 | 原样保留为字符串 | docs/04 §12.2-4 |
//! | 指令参数语义 | 只做词法分类（Int/Float/Time/Word） | docs/04 §4.5 末 |
//! | 复合赋值 `+=` 的含义 | 单独变体，不展开成 `x = x + y` | 无证据 |

#![forbid(unsafe_code)]
// 公开 API 与**全部字段**都写了文档 —— 字段文档说明「这里装的是什么」，
// 不是为消警告写的占位。
#![deny(missing_docs)]

pub mod ast;
pub mod parser;
pub mod stats;
pub mod text;

pub use ast::{
    count_stmts, split_goto_target, visit, Arg, BinOp, ChoiceBlock, ChoiceItem, CmpOp, Command,
    DialogueBlock, Expr, Scene, Script, Stmt,
};
pub use parser::{parse, parse_bytes, parse_inline_command_prefix, ParseError, ParseErrorKind};
pub use stats::{raw_shape, Stats};
pub use text::{bytes_to_text, escape_for_log, has_non_ascii, text_to_bytes};

/// 一次解析 + 统计的便捷结果。
#[derive(Debug, Clone)]
pub struct ParsedFile {
    /// 解析出的语法树。
    pub script: Script,
    /// 该文件的语法统计。
    pub stats: Stats,
}

/// 解析一份字节并顺手统计。
pub fn parse_and_stat(src: &[u8]) -> Result<ParsedFile, ParseError> {
    let script = parse_bytes(src)?;
    let mut stats = Stats::default();
    stats.files = 1;
    stats.scenes = script.scenes.len();
    for scene in &script.scenes {
        stats.add_body(&scene.body);
    }
    Ok(ParsedFile { script, stats })
}

impl Stats {
    /// 从若干份脚本统计（便捷别名）。
    pub fn collect<'a>(scripts: impl IntoIterator<Item = &'a Script>) -> Self {
        stats::collect(scripts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_to_end_smoke() {
        let src = b"IDS0740:{\r\nflg0010 = 0\r\n:L7090001\r\n[\r\nflg0791 == 1\r\n]{\r\n@(ss\r\n\\SelStart(0)\r\nA\r\nB\r\n@)ss\r\n}\r\n}/";
        let parsed = parse_and_stat(src).expect("应当解析成功");
        assert_eq!(parsed.script.scenes.len(), 1);
        assert_eq!(parsed.script.scenes[0].id, "IDS0740");
        assert_eq!(parsed.stats.assigns, 1);
        assert_eq!(parsed.stats.conds, 1);
        assert_eq!(parsed.stats.choices, 1);
        assert_eq!(parsed.stats.raw, 0);
    }

    #[test]
    fn public_api_is_exposed() {
        // 确保验收要求的签名都在
        let _: fn(&str) -> Result<Script, ParseError> = parse;
        let _: fn(&[u8]) -> Result<Script, ParseError> = parse_bytes;
        let script = Script {
            scenes: vec![],
            line_starts: vec![],
            byte_len: 0,
        };
        let _: Vec<Scene> = script.scenes;
        let _ = Stmt::Label("L1".into());
        let _ = Stmt::Goto {
            forward: true,
            target: "L2".into(),
        };
        let _ = Stmt::Raw("x".into());
    }
}
