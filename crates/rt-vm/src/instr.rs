//! 线性指令流：把 AST 的**树**摊平成 VM 真正执行的**数组**。
//!
//! # 为什么摊平
//!
//! 条件块在 AST 里是 `Stmt::Cond { expr, body }`（树）。真实引擎里条件块是
//! **字节偏移的前向扫描**（`docs/08` §5.3）：
//!
//! ```text
//! 条件真 → 执行 `{` 之后直到配对的 `}`（`}` 执行期是 no-op）
//! 任一条假 → 前向扫描 `[`+1 / `}`-1 直到深度 0，从 `}` 的下一行继续
//! ```
//!
//! 也就是说**条件块的两个分支都在同一条线性流里**，真假只差「往哪跳」。
//! 摊平成线性流 + 一个 `JumpIfFalse` 正好复刻这个结构，而且免费获得两个真实
//! 数据里确实存在的能力：
//!
//! 1. **跳进条件块内部**（实测 57 次跳转到定义在条件块里的标签）；
//! 2. **掉出条件块**（`}` 之后自然继续）。
//!
//! 用「递归执行 body」的树形解释器，这两点都要额外特判，且嵌套条件会变得很绕。
//!
//! # 摊平规则
//!
//! | AST | 指令流 |
//! |---|---|
//! | `Stmt::Cond { expr, body }` | `JumpIfFalse(假 → body 之后) + body…` |
//! | 其它 `Stmt` | 一一对应 |
//!
//! 条件块的 `}` 本身**不产生指令** —— 执行期它就是 no-op（`docs/08` §3.3）。

use scn_parser::ast::{Command, DialogueBlock, Expr, Scene, Stmt};

/// 一条线性指令。
#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    /// 标签定义。执行期**空操作**（`docs/08` §2.1：`:Lxxxx` 在跳转表里是 no-op），
    /// 只作为跳转目标存在。保留指令是为了 `pc` 与源码行号能对上，便于调试。
    Label(String),

    /// 无条件跳转（`>`）。`target` 已拆掉 `->` 的前半段。
    Goto {
        /// 目标名（本地标签名，或场景 ID）。
        target: String,
        /// 原文里的 `->` 后半段（由 `split_goto_target` 拆出）。
        section: Option<String>,
    },

    /// 调用（`<`）：压返回帧后跳到 `target`。
    Call {
        /// 目标名。
        target: String,
        /// `->` 后半段。
        section: Option<String>,
    },

    /// 返回（裸 `/`）。弹帧；栈空则结束场景。
    Return,

    /// 赋值（含复合赋值）。
    Assign {
        /// 目标变量名。
        var: String,
        /// 右值。
        value: Expr,
    },

    /// 条件跳转：条件为假时 `pc = target`。
    JumpIfFalse {
        /// 条件表达式（`Expr::And` 表示多行隐式 AND）。
        expr: Expr,
        /// 假时要跳到的 `pc`（= 条件块 body 之后的第一条指令）。
        target: usize,
    },

    /// 引擎指令 `\Name(args)`。
    Cmd(Command),

    /// 对白块 `@1(` … `@@)`。
    Dialogue(DialogueBlock),

    /// 选项块 `@(ss` … `@)ss`。
    Choice(scn_parser::ast::ChoiceBlock),

    /// 认不出来的原始行（`Stmt::Raw`，含裸 `/`）。
    ///
    /// ⚠ 裸 `/` **不是** Raw 语义上的「垃圾」：解析器把它落进 `Stmt::Raw`
    /// 是因为它不在「语法节点」里，但它在执行期是 **return**（`docs/08` §3.3）。
    /// 摊平时单独识别成 [`Instr::Return`]，其余才保留成 Raw。
    Raw(String),
}

impl Instr {
    /// 是否改变控制流（跳转/返回/条件跳转）。
    ///
    /// 统计「空转」时用：只有不改变控制流的指令才可能构成前进。
    #[allow(dead_code)]
    pub const fn is_control_flow(&self) -> bool {
        matches!(
            self,
            Self::Goto { .. } | Self::Call { .. } | Self::Return | Self::JumpIfFalse { .. }
        )
    }
}

/// 一条指令连同它的源码行号（便于报错/日志；1 起，拿不到时为 0）。
#[derive(Debug, Clone, PartialEq)]
pub struct Addr {
    /// 指令本体。
    pub instr: Instr,
    /// 源码行号（来自 `Scene.line` + 块内偏移估计；仅用于日志）。
    pub line: usize,
}

/// 一个场景摊平后的结果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Program {
    /// 线性指令流。
    pub code: Vec<Addr>,
    /// 标签名 → `pc`。
    pub labels: std::collections::HashMap<String, usize>,
}

impl Program {
    /// 把一个场景摊平。
    pub fn compile(scene: &Scene) -> Self {
        let mut p = Program::default();
        p.emit_body(&scene.body);
        // 读档恢复（docs/114）：`Scene::stmt_lines` 给出每条摊平指令对应的
        // 源码起始行号（1 起），顺序与 `code` 一一对应。长度匹配时覆盖
        // `Addr.line`（原来除 Dialogue/Choice 外全是 0，只能当日志用）。
        if scene.stmt_lines.len() == p.code.len() {
            for (addr, line) in p.code.iter_mut().zip(scene.stmt_lines.iter()) {
                addr.line = *line;
            }
        }
        p
    }

    fn emit_body(&mut self, body: &[Stmt]) {
        for stmt in body {
            self.emit_stmt(stmt);
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Label(name) => {
                // 同场景重名标签：真实数据里有 1 例（37ACDF03 / IDS1103 的 L1130001）。
                // 保留**第一个**定义（`entry` 不覆盖）—— 引擎的 IIDX 是
                // 键值流，后写会覆盖先写；但这里只有一个重复样本，无法判定，
                // 取第一个并在 `VmStats` 里计数，不静默。
                self.labels.entry(name.clone()).or_insert(self.code.len());
                self.code.push(Addr {
                    instr: Instr::Label(name.clone()),
                    line: 0,
                });
            }

            Stmt::Goto { target, .. } => {
                // ⚠ `forward` 只反映原字符是 `>` 还是 `<`，**不是**方向。
                // `docs/08` §3.1/§3.2：`>` = goto、`<` = call，与前后无关。
                let (first, section) = scn_parser::split_goto_target(target);
                let (first, section) = (first.to_string(), section.map(str::to_string));
                let instr = if is_call_syntax(stmt) {
                    Instr::Call {
                        target: first,
                        section,
                    }
                } else {
                    Instr::Goto {
                        target: first,
                        section,
                    }
                };
                self.code.push(Addr { instr, line: 0 });
            }

            Stmt::Assign { var, value } => {
                self.code.push(Addr {
                    instr: Instr::Assign {
                        var: var.clone(),
                        value: value.clone(),
                    },
                    line: 0,
                });
            }

            Stmt::Cond { expr, body } => {
                // 先占位，body 摊平完再回填「跳到 body 之后」
                let jump_at = self.code.len();
                self.code.push(Addr {
                    instr: Instr::JumpIfFalse {
                        expr: expr.clone(),
                        target: usize::MAX,
                    },
                    line: 0,
                });
                self.emit_body(body);
                let after = self.code.len();
                if let Instr::JumpIfFalse { target, .. } = &mut self.code[jump_at].instr {
                    *target = after;
                }
            }

            Stmt::Command { name, args } => {
                self.code.push(Addr {
                    instr: Instr::Cmd(Command {
                        name: name.clone(),
                        args: args.clone(),
                    }),
                    line: 0,
                });
            }

            Stmt::Dialogue(d) => {
                self.code.push(Addr {
                    instr: Instr::Dialogue(d.clone()),
                    line: d.line,
                });
            }

            Stmt::Choice(c) => {
                self.code.push(Addr {
                    instr: Instr::Choice(c.clone()),
                    line: c.line,
                });
            }

            Stmt::Raw(text) => {
                // 裸 `/` = return。**大小写无关也不相关**，这里精确比 `trim() == "/"`。
                // `}/` 已被解析器当成场景结束消费掉了，不会出现在这里。
                let instr = if text.trim() == "/" {
                    Instr::Return
                } else {
                    Instr::Raw(text.clone())
                };
                self.code.push(Addr { instr, line: 0 });
            }
        }
    }

    /// 指令条数。
    pub fn len(&self) -> usize {
        self.code.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }
}

/// `Stmt::Goto` 里 `forward == false` 表示**原文写的是 `<`** ⇒ call。
///
/// 名字起得刻意直白：`forward` 这个字段名有误导性（它只是字符形状），
/// 真正决定 goto/call 的是**写的是 `>` 还是 `<`**（`docs/08` §3.1/§3.2）。
fn is_call_syntax(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Goto { forward, .. } => !*forward,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(src: &str) -> Scene {
        let s = scn_parser::parse(src).expect("解析失败");
        s.scenes.into_iter().next().expect("无场景")
    }

    #[test]
    fn cond_becomes_jump_if_false_over_body() {
        let sc = scene("IDS1:{\r\n[\r\nw1 == 1\r\n]{\r\nw2 = 5\r\n}\r\nw3 = 7\r\n}/\r\n");
        let p = Program::compile(&sc);
        // 0: JumpIfFalse, 1: Assign w2, 2: Assign w3
        assert_eq!(p.code.len(), 3);
        match &p.code[0].instr {
            Instr::JumpIfFalse { target, .. } => assert_eq!(*target, 2, "假应跳到 body 之后"),
            other => panic!("第 0 条应是条件跳转，实际 {other:?}"),
        }
    }

    #[test]
    fn nested_cond_targets_are_correct() {
        let sc = scene(
            "IDS1:{\r\n[\r\nw1 == 1\r\n]{\r\n[\r\nw2 == 2\r\n]{\r\nw3 = 3\r\n}\r\nw4 = 4\r\n}\r\nw5 = 5\r\n}/\r\n",
        );
        let p = Program::compile(&sc);
        // 0 JumpIfFalse(→4) 1 JumpIfFalse(→3) 2 w3 3 w4 4 w5
        assert_eq!(p.code.len(), 5);
        let t0 = match &p.code[0].instr {
            Instr::JumpIfFalse { target, .. } => *target,
            other => panic!("{other:?}"),
        };
        let t1 = match &p.code[1].instr {
            Instr::JumpIfFalse { target, .. } => *target,
            other => panic!("{other:?}"),
        };
        assert_eq!(t0, 4, "外层假应跳到最外 body 之后");
        assert_eq!(t1, 3, "内层假应跳到内层 body 之后");
    }

    #[test]
    fn bare_slash_becomes_return_but_other_raw_stays() {
        let sc = scene("IDS1:{\r\n/\r\n随便什么\r\n}/\r\n");
        let p = Program::compile(&sc);
        assert!(matches!(p.code[0].instr, Instr::Return));
        assert!(matches!(p.code[1].instr, Instr::Raw(_)));
    }

    #[test]
    fn gt_is_goto_and_lt_is_call() {
        // `>` = goto（不压栈），`<` = call（压栈）
        let sc = scene("IDS1:{\r\n>L0001\r\n<L0002\r\n}/\r\n");
        let p = Program::compile(&sc);
        assert!(matches!(p.code[0].instr, Instr::Goto { .. }));
        assert!(matches!(p.code[1].instr, Instr::Call { .. }));
    }

    #[test]
    fn label_line_is_a_label_not_a_jump() {
        // 标签行以 `:` 开头：`:L0001`
        let sc = scene("IDS1:{\r\n>L0001\r\n:L0001\r\nw1 = 1\r\n}/\r\n");
        let p = Program::compile(&sc);
        assert!(matches!(p.code[1].instr, Instr::Label(_)));
        assert_eq!(p.labels.get("L0001"), Some(&1));
    }

    #[test]
    fn label_with_non_alnum_chars_falls_back_to_raw() {
        // 解析器只把 `:` 后**全是字母数字或下划线**的行当标签
        // （见 `scn-parser` 的 `labels_include_non_l_forms`）。
        // 真实数据里没有这种行（`Stmt::Raw` 只有裸 `/` 和 `\`+GBK 两类），
        // 这里记录「不猜」的行为。
        let sc = scene("IDS1:{\r\n:1000->IDS9999\r\n}/\r\n");
        let p = Program::compile(&sc);
        assert!(
            matches!(p.code[0].instr, Instr::Raw(_)),
            "含 `-` `>` 的「标签」应原样保留为 Raw，实际 {:?}",
            p.code[0].instr
        );
    }

    #[test]
    fn label_inside_cond_is_indexed_at_its_position() {
        let sc = scene("IDS1:{\r\n[\r\nw1 == 1\r\n]{\r\n:L0001\r\nw2 = 2\r\n}\r\n}/\r\n");
        let p = Program::compile(&sc);
        // 0 JumpIfFalse, 1 Label(:L0001), 2 Assign
        assert_eq!(p.labels.get("L0001"), Some(&1));
    }

    #[test]
    fn split_arrow_is_decomposed() {
        let sc = scene("IDS1:{\r\n>1010->IDS1001\r\n}/\r\n");
        let p = Program::compile(&sc);
        match &p.code[0].instr {
            Instr::Goto { target, section } => {
                assert_eq!(target, "1010");
                assert_eq!(section.as_deref(), Some("IDS1001"));
            }
            other => panic!("{other:?}"),
        }
    }
}
