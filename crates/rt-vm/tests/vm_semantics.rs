//! VM 语义单元测试。
//!
//! 每组测试对应任务书里的一条要求：
//! 1. goto（`>Lxxxx`）
//! 2. call / return（`<Lxxxx` 与裸 `/`）
//! 3. 条件为真 / 为假（`[ cond ]{ }`）
//! 4. 变量赋值（含复合赋值）
//!
//! 另外覆盖：跨场景跳转、跨文件跳转、多脚本装载、未知指令、
//! 防御性上限（不 panic、不死循环）。
//!
//! # 脚本语法注意
//!
//! 真实 `.scn` 的条件块是**四行式**（`scn-parser` 的 `condition_block` 测试即此形态）：
//!
//! ```text
//! [
//! flg0791 == 1
//! ]{
//! ...
//! }
//! ```
//!
//! `[` 和 `]{` 都必须**独占一行** —— 写成 `[ cond ]{` 一行的话解析器认不出，
//! 会落到 `Stmt::Raw`。本文件用 [`cond`] 生成正确形态，避免手写错。

use rt_vm::{Action, Limits, Vm, VmError};

/// 把脚本源码解析好交给 VM。
fn vm_of(src: &str) -> Vm {
    let script = scn_parser::parse(src).unwrap_or_else(|e| panic!("解析失败：{e}\n源码：\n{src}"));
    Vm::new(script)
}

/// 生成一个**真实语法**的条件块。
fn cond(expr: &str, body: &str) -> String {
    format!("[\r\n{expr}\r\n]{{\r\n{body}}}\r\n")
}

/// 跑到结束，收集所有动作。
///
/// **注意用 [`Action::Finished`] 作终止条件**，不是 `Exit` ——
/// `\Exit(n)` 不终止脚本（`docs/78` §4），只当普通指令收集。
fn run_all(vm: &mut Vm) -> Vec<Action> {
    let mut out = Vec::new();
    for _ in 0..10_000 {
        match vm.step().expect("step 出错") {
            f @ Action::Finished => {
                out.push(f);
                break;
            }
            other => out.push(other),
        }
    }
    out
}

/// 只取对白的文本行，便于断言。
fn dialogues(actions: &[Action]) -> Vec<Vec<String>> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Dialogue { lines, .. } => Some(lines.clone()),
            _ => None,
        })
        .collect()
}

// ----------------------------------------------------------------------
// 1. goto
// ----------------------------------------------------------------------

#[test]
fn restored_frames_return_by_slash_then_scene_end_without_repeating_calls() {
    let mut vm = vm_of(
        "IDS0001:{\r\n/\r\n}/\r\n\
         IDS0002:{\r\n<IDS0001\r\n\r\n@1(\r\nTOP\r\n@@)\r\n}/\r\n\
         IDS0003:{\r\n<IDS0002\r\n@1(\r\nBOTTOM\r\n@@)\r\n}/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let bottom = vm.frame_at_line("main#IDS0003", 13).unwrap();
    let top = vm.frame_at_line("IDS0002", 6).unwrap();
    assert_eq!((bottom.pc, top.pc), (1, 1));
    assert_eq!(vm.restore_call_stack(vec![bottom, top]), 0);
    for (scene, text, depth) in [("IDS0002", "TOP", 1), ("IDS0003", "BOTTOM", 0)] {
        assert!(matches!(vm.step().unwrap(), Action::Dialogue { lines, .. } if lines == [text]));
        assert_eq!(vm.current_scene_key().unwrap().scene, scene);
        assert_eq!((vm.pc(), vm.call_depth()), (2, depth));
    }
    assert!(matches!(vm.step().unwrap(), Action::Finished));
}

#[test]
fn restored_frames_keep_stack_top_and_allow_end_of_program() {
    let mut vm = vm_of("IDS0001:{\r\n/\r\n}/\r\nIDS0002:{\r\n<IDS0001\r\n}/\r\n");
    vm.start("IDS0001").unwrap();
    vm.set_limits(Limits {
        max_call_depth: 1,
        ..Limits::default()
    });
    assert!(vm.frame_at_line("missing", 1).is_none());
    let bottom = vm.frame_at_line("IDS0001", 2).unwrap();
    let top = vm.frame_at_line("IDS0002", 6).unwrap();
    assert_eq!(top.pc, 1);
    assert_eq!(vm.restore_call_stack(vec![bottom, top.clone()]), 1);
    assert_eq!(vm.call_stack(), &[top]);
    assert!(matches!(vm.step().unwrap(), Action::Finished));
}

#[test]
fn goto_skips_intervening_statements() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         @1(\r\n甲\r\n@@)\r\n\
         >L0001\r\n\
         @1(\r\n不该出现\r\n@@)\r\n\
         :L0001\r\n\
         @1(\r\n乙\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    let acts = run_all(&mut vm);
    let lines = dialogues(&acts);
    assert_eq!(lines.len(), 2, "只应有 2 段对白，实际 {lines:?}");
    assert_eq!(lines[0], vec!["甲".to_string()]);
    assert_eq!(lines[1], vec!["乙".to_string()], "goto 应跳过中间那段");
    assert_eq!(vm.stats().gotos, 1);
}

#[test]
fn goto_backwards_forms_a_loop_that_terminates_via_condition() {
    // 用一个变量计数，循环 3 次后跳出 —— 验证向后 goto 与条件配合正确
    let src = format!(
        "IDS0001:{{\r\n\
         w001 = 0\r\n\
         :L0001\r\n\
         w001 += 1\r\n\
         {}>L0001\r\n\
         :L0002\r\n\
         @1(\r\n完成\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }}/\r\n",
        cond("w001 >= 3", ">L0002\r\n")
    );
    let mut vm = vm_of(&src);
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["完成".to_string()]]);
    assert_eq!(vm.var("w001"), 3, "循环应执行 3 次");
}

// ----------------------------------------------------------------------
// 2. call / return
// ----------------------------------------------------------------------

#[test]
fn call_pushes_frame_and_slash_returns() {
    // 主体用裸 `/` 收尾（栈空 ⇒ 场景结束）。**不能用 `\Exit` 当终止符**：
    // `\Exit(n)` 不终止脚本（`docs/78` §4），它会继续落进下面的 `:L0001` 定义区。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         @1(\r\n调用前\r\n@@)\r\n\
         <L0001\r\n\
         @1(\r\n调用后\r\n@@)\r\n\
         /\r\n\
         :L0001\r\n\
         @1(\r\n子程序里\r\n@@)\r\n\
         /\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    // 第一段对白
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.call_depth(), 0);

    // 第二段：来自子程序，此时栈深 1
    match vm.step().unwrap() {
        Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["子程序里".to_string()]),
        other => panic!("应当是对白，实际 {other:?}"),
    }
    assert_eq!(vm.call_depth(), 1, "`<L` 应压入一帧");

    // 第三段：裸 `/` 返回后继续
    match vm.step().unwrap() {
        Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["调用后".to_string()]),
        other => panic!("应当回到调用方继续，实际 {other:?}"),
    }
    assert_eq!(vm.call_depth(), 0, "裸 `/` 应弹帧");
    assert_eq!(vm.stats().calls, 1);
    assert_eq!(vm.stats().returns, 1);

    assert!(matches!(vm.step().unwrap(), Action::Finished));
}

#[test]
fn nested_calls_return_in_lifo_order() {
    // 同上：主体用裸 `/` 收尾，不用 `\Exit` 当终止符（`docs/78` §4）。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         <L0001\r\n\
         @1(\r\n顶层\r\n@@)\r\n\
         /\r\n\
         :L0001\r\n\
         @1(\r\n一层\r\n@@)\r\n\
         <L0002\r\n\
         @1(\r\n一层续\r\n@@)\r\n\
         /\r\n\
         :L0002\r\n\
         @1(\r\n二层\r\n@@)\r\n\
         /\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(
        dialogues(&acts),
        vec![
            vec!["一层".to_string()],
            vec!["二层".to_string()],
            vec!["一层续".to_string()],
            vec!["顶层".to_string()],
        ],
        "嵌套调用的返回顺序必须是后进先出"
    );
    assert_eq!(vm.call_depth(), 0);
}

#[test]
fn slash_with_empty_stack_terminates_the_script() {
    // 裸 `/` 在栈空时 = 场景结束（docs/08 §3.3 的 seek_to_next_line）
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         @1(\r\n只有这段\r\n@@)\r\n\
         /\r\n\
         @1(\r\n不该出现\r\n@@)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["只有这段".to_string()]]);
    assert_eq!(vm.stats().returns_empty_stack, 1);
}

#[test]
fn call_depth_limit_is_enforced_without_panic() {
    // 无限递归调用自己必须报 CallDepthExceeded，而不是栈溢出。
    // 每轮先写一个变量：否则会先被「原地打转」检测抓住
    // （回到同一 `(场景, pc)` 且无变量变化 ⇒ 可证明的死循环），
    // 那样就测不到调用栈上限了。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 0\r\n\
         :L0001\r\n\
         w001 += 1\r\n\
         <L0001\r\n\
         }/\r\n",
    )
    .with_limits(Limits {
        max_instr_per_step: 100_000,
        max_call_depth: 32,
        max_actions: 10_000,
    });
    vm.start("IDS0001").unwrap();

    let err = loop {
        match vm.step() {
            Ok(Action::Finished) => panic!("不该正常结束"),
            Ok(_) => continue,
            Err(e) => break e,
        }
    };
    assert!(
        matches!(err, VmError::CallDepthExceeded { limit: 32, .. }),
        "应当是调用栈上限错误，实际 {err:?}"
    );
}

// ----------------------------------------------------------------------
// 3. 条件真 / 假
// ----------------------------------------------------------------------

#[test]
fn condition_true_runs_body() {
    let src = format!(
        "IDS0001:{{\r\nw001 = 5\r\n{}\\Exit(0)\r\n}}/\r\n",
        cond("w001 == 5", "@1(\r\n真分支\r\n@@)\r\n")
    );
    let mut vm = vm_of(&src);
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["真分支".to_string()]]);
    assert_eq!(vm.stats().conds, 1);
    assert_eq!(vm.stats().conds_false, 0);
}

#[test]
fn condition_false_skips_whole_body() {
    let src = format!(
        "IDS0001:{{\r\nw001 = 1\r\n{}@1(\r\n条件之后\r\n@@)\r\n\\Exit(0)\r\n}}/\r\n",
        // 块内藏一个 \Exit(9)：若条件为假却执行了 body，就会提前结束
        cond("w001 == 5", "@1(\r\n不该出现\r\n@@)\r\n\\Exit(9)\r\n")
    );
    let mut vm = vm_of(&src);
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["条件之后".to_string()]]);
    assert_eq!(vm.stats().conds_false, 1);
}

#[test]
fn no_else_branch_exists() {
    // 条件没有 else：为假时既不执行 body，也不执行任何替代分支
    let src = format!(
        "IDS0001:{{\r\nw001 = 0\r\n{}{}@1(\r\nC\r\n@@)\r\n\\Exit(0)\r\n}}/\r\n",
        cond("w001 == 1", "@1(\r\nA\r\n@@)\r\n"),
        cond("w001 == 2", "@1(\r\nB\r\n@@)\r\n"),
    );
    let mut vm = vm_of(&src);
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["C".to_string()]]);
    assert_eq!(vm.stats().conds, 2);
    assert_eq!(vm.stats().conds_false, 2);
}

#[test]
fn multiline_condition_is_implicit_and() {
    // 多行条件 = 隐式 AND（docs/08 §5.2）
    let and_body = "@1(\r\n两条都成立\r\n@@)\r\n";
    let mk = |a: &str, b: &str| {
        format!(
            "IDS0001:{{\r\nw001 = 1\r\nw002 = 2\r\n{}\\Exit(0)\r\n}}/\r\n",
            cond(&format!("w001 == {a}\r\nw002 == {b}"), and_body)
        )
    };

    let mut vm = vm_of(&mk("1", "2"));
    vm.start("IDS0001").unwrap();
    assert_eq!(
        dialogues(&run_all(&mut vm)),
        vec![vec!["两条都成立".to_string()]],
        "两条都成立应执行 body"
    );

    let mut vm = vm_of(&mk("1", "3"));
    vm.start("IDS0001").unwrap();
    assert!(
        dialogues(&run_all(&mut vm)).is_empty(),
        "AND 有一条假就该跳过整块"
    );
}

#[test]
fn all_comparison_operators_evaluate_correctly() {
    // 逐个验证 6 个比较运算符（docs/08 §5.1 的 sub_41EB20）
    for (expr, expect_true) in [
        ("w001 == 3", true),
        ("w001 == 4", false),
        ("w001 != 4", true),
        ("w001 != 3", false),
        ("w001 >= 3", true),
        ("w001 >= 4", false),
        ("w001 <= 3", true),
        ("w001 <= 2", false),
        ("w001 > 2", true),
        ("w001 > 3", false),
        ("w001 < 4", true),
        ("w001 < 3", false),
    ] {
        let src = format!(
            "IDS0001:{{\r\nw001 = 3\r\n{}\\Exit(0)\r\n}}/\r\n",
            cond(expr, "@1(\r\n命中\r\n@@)\r\n")
        );
        let mut vm = vm_of(&src);
        vm.start("IDS0001").unwrap();
        let acts = run_all(&mut vm);
        assert_eq!(
            !dialogues(&acts).is_empty(),
            expect_true,
            "条件 `{expr}` 应为 {expect_true}"
        );
    }
}

// ----------------------------------------------------------------------
// 4. 变量赋值
// ----------------------------------------------------------------------

#[test]
fn unset_variables_default_to_zero() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    // 任务书：变量初值 0
    assert_eq!(vm.var("w001"), 0);
    assert_eq!(vm.var("flg1300"), 0);
    assert_eq!(vm.var("从未出现过的名字"), 0);
}

#[test]
fn simple_assignment_sets_variable() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w027 = 42\r\n\
         flg1300 = 7\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.var("w027"), 42);
    assert_eq!(vm.var("flg1300"), 7);
    assert_eq!(vm.stats().assigns, 2);
}

#[test]
fn assignment_from_variable_and_arithmetic() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 10\r\n\
         w002 = w001\r\n\
         w003 = w001 + 5\r\n\
         w004 = w001 * 2\r\n\
         w005 = w001 - 3\r\n\
         w006 = w001 / 3\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.var("w002"), 10, "变量读变量");
    assert_eq!(vm.var("w003"), 15);
    assert_eq!(vm.var("w004"), 20);
    assert_eq!(vm.var("w005"), 7);
    assert_eq!(vm.var("w006"), 3);
}

#[test]
fn compound_assignment_is_read_modify_write() {
    // `w001 += 5` 必须作用在**目标变量**上（真实数据 892 条复合赋值）
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 10\r\n\
         w001 += 5\r\n\
         w001 -= 3\r\n\
         w002 = 4\r\n\
         w002 *= 3\r\n\
         w002 /= 2\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.var("w001"), 12, "10 + 5 - 3 = 12");
    assert_eq!(vm.var("w002"), 6, "4 * 3 / 2 = 6");
    assert_eq!(vm.stats().compound_assigns, 4);
}

#[test]
fn division_by_zero_does_not_panic() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 0\r\n\
         w002 = 10 / w001\r\n\
         w003 = 10\r\n\
         w003 /= w001\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.var("w002"), 0, "除以 0 得 0，不 panic");
    assert_eq!(vm.var("w003"), 0);
}

// ----------------------------------------------------------------------
// 跨场景 / 跨文件
// ----------------------------------------------------------------------

#[test]
fn goto_to_another_scene_in_same_file() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         >L0002\r\n\
         \\Exit(0)\r\n\
         }/\r\n\
         IDS0002:{\r\n\
         :L0002\r\n\
         @1(\r\n第二个场景\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["第二个场景".to_string()]]);
    assert_eq!(vm.current_scene(), Some("IDS0002"), "应已切到第二个场景");
}

#[test]
fn goto_to_scene_id_by_name() {
    // 目标直接写场景 ID（真实数据 27 例这个形态）
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         >IDS0002\r\n\
         \\Exit(0)\r\n\
         }/\r\n\
         IDS0002:{\r\n\
         @1(\r\n按名跳转\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["按名跳转".to_string()]]);
}

#[test]
fn cross_file_jump_becomes_scene_change_when_target_not_loaded() {
    // `XXXX->IDSyyyy` 里目标不在已装载场景 ⇒ 交出控制权
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         >0100->IDS9999\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::SceneChange { file, target } => {
            assert_eq!(file.as_deref(), Some("0100"));
            assert_eq!(target, "IDS9999");
        }
        other => panic!("应当是 SceneChange，实际 {other:?}"),
    }
    assert!(vm.is_awaiting_load());
    // 交出控制权后不得再执行（否则会无限返回同一个 SceneChange）
    assert_eq!(vm.step().unwrap(), Action::Finished);
}

#[test]
fn loading_extra_script_makes_cross_file_jump_resolve() {
    const A: &str = "IDS0001:{\r\n\
                     @1(\r\nA 开头\r\n@@)\r\n\
                     >0100->IDS0100\r\n\
                     \\Exit(0)\r\n\
                     }/\r\n";
    const B: &str = "IDS0100:{\r\n\
                     @1(\r\nB 目标\r\n@@)\r\n\
                     \\Exit(0)\r\n\
                     }/\r\n";

    // 未装载 B 之前 ⇒ SceneChange
    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert!(matches!(vm.step().unwrap(), Action::SceneChange { .. }));

    // 装了 B 之后 ⇒ 直接穿过去执行
    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.add_script("0100", scn_parser::parse(B).unwrap());
    vm.start("IDS0001").unwrap();

    let acts = run_all(&mut vm);
    assert_eq!(
        dialogues(&acts),
        vec![vec!["A 开头".to_string()], vec!["B 目标".to_string()]],
        "装载目标脚本后应直接跳过去执行"
    );
    assert!(
        !acts.iter().any(|a| matches!(a, Action::SceneChange { .. })),
        "不该再有 SceneChange"
    );
}

#[test]
fn arrow_target_can_be_a_label_not_only_a_scene_id() {
    // 回归测试：`>1152->L1152001` 的 `->` 后半段是**标签**，不是场景 ID。
    // 真实数据里有 26 个这种跳转；漏掉这条规则时，装了全部脚本之后
    // 仍会误报 20 次 `SceneChange`。
    const A: &str = "IDS0001:{\r\n\
                     @1(\r\nA\r\n@@)\r\n\
                     >1152->L1152001\r\n\
                     \\Exit(0)\r\n\
                     }/\r\n";
    const B: &str = "IDS1152:{\r\n\
                     @1(\r\n不该从这里开始\r\n@@)\r\n\
                     :L1152001\r\n\
                     @1(\r\n跳到了标签\r\n@@)\r\n\
                     \\Exit(0)\r\n\
                     }/\r\n";

    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.add_script("1152", scn_parser::parse(B).unwrap());
    vm.start("IDS0001").unwrap();

    let acts = run_all(&mut vm);
    assert_eq!(
        dialogues(&acts),
        vec![vec!["A".to_string()], vec!["跳到了标签".to_string()]],
        "`->` 后半段是标签时应落到标签处，而不是场景开头"
    );
    assert!(
        !acts.iter().any(|a| matches!(a, Action::SceneChange { .. })),
        "不该产生 SceneChange"
    );
}

#[test]
fn shared_variables_across_scenes_and_scripts() {
    // 变量是跨场景、跨文件的状态（引擎对象上，不随换 buffer 重置）
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 99\r\n\
         >IDS0002\r\n\
         }/\r\n\
         IDS0002:{\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.var("w001"), 99, "换场景后变量必须保留");
}

// ----------------------------------------------------------------------
// 选项
// ----------------------------------------------------------------------

#[test]
fn choice_returns_all_options_and_choose_sets_flags() {
    let src = format!(
        "IDS0001:{{\r\n\
         @(ss\r\n\\SelStart(0)\r\n\"选项甲\"\r\n\"选项乙\"\r\n@)ss\r\n\
         {}{}\\Exit(0)\r\n}}/\r\n",
        cond("flg0000 == 1", "@1(\r\n选了甲\r\n@@)\r\n"),
        cond("flg0001 == 1", "@1(\r\n选了乙\r\n@@)\r\n"),
    );
    let mut vm = vm_of(&src);
    vm.start("IDS0001").unwrap();

    let options = match vm.step().unwrap() {
        Action::Choice { options } => options,
        other => panic!("应当是 Choice，实际 {other:?}"),
    };
    assert_eq!(options.len(), 2, "应解析出 2 个选项");
    assert!(options[0].contains("选项甲"));
    assert!(options[1].contains("选项乙"));

    // 选第 1 项（乙）
    vm.choose(1, 2);
    assert_eq!(vm.var("flg0000"), 0);
    assert_eq!(vm.var("flg0001"), 1);

    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["选了乙".to_string()]]);
}

// ----------------------------------------------------------------------
// 未知指令：必须产生 Unknown，不 panic，且继续执行
// ----------------------------------------------------------------------

#[test]
fn unknown_command_produces_action_and_execution_continues() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\utterlyUnknown(1,2)\r\n\
         @1(\r\n之后\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    match vm.step().unwrap() {
        Action::Unknown { name, args } => {
            assert_eq!(name, "utterlyUnknown");
            assert_eq!(args, vec!["1".to_string(), "2".to_string()]);
        }
        other => panic!("应当是 Unknown，实际 {other:?}"),
    }
    assert_eq!(vm.stats().unknowns, 1);

    // 关键：未知指令之后必须能继续跑
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["之后".to_string()]]);
}

#[test]
fn raw_statement_produces_unknown_and_does_not_panic() {
    // 解析器的 `Stmt::Raw` 有两类：裸 `/`（已是 return）和 `\` + GBK。
    // 这里造一个不带 ASCII 命令名、也不是 `/` 的原始语句。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\\u{81}\u{a4}\r\n\
         @1(\r\n之后\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Unknown { name, .. } => assert!(name.starts_with('\\')),
        other => panic!("应当是 Unknown，实际 {other:?}"),
    }
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["之后".to_string()]]);
}

#[test]
fn known_but_unmapped_command_becomes_other_not_unknown() {
    // 找一个**仍然**没有专用动作的已知指令来验证 Other 通道。
    //
    // ⚠ 这里原来用的是 `\SceneChg`，它现在已经是 `Action::SceneChg` 了。
    // 换成 `\ICatch`：它在 `KNOWN_COMMANDS` 里（`docs/08` 有），
    // 原版为空实现，没有任何专用动作，所以仍然走 Other。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\ICatch(2)\r\n\
         @1(\r\n之后\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Other { name, args } => {
            assert_eq!(name, "ICATCH");
            assert_eq!(args.len(), 1);
        }
        other => panic!("应当是 Other，实际 {other:?}"),
    }
    assert_eq!(vm.stats().unknowns, 0, "已知指令不该计入 Unknown");
}

// ----------------------------------------------------------------------
// 指令到动作的映射
// ----------------------------------------------------------------------

#[test]
fn dialogue_returns_all_lines_of_one_block_together() {
    // 任务要求：`@1(...@@)` 块的所有行**一起**返回
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         @1(\r\n第一行\r\n第二行\r\n第三行\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Dialogue { lines, .. } => {
            assert_eq!(lines.len(), 3, "一个块 3 行要一次返回完");
            assert_eq!(lines[0], "第一行");
            assert_eq!(lines[2], "第三行");
        }
        other => panic!("应当是对白，实际 {other:?}"),
    }
}

#[test]
fn speaker_carries_into_dialogue() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Speaker(7)\r\n\
         @1(\r\n谁在说话\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Dialogue { speaker, .. } => assert_eq!(speaker, Some(7)),
        other => panic!("应当是对白，实际 {other:?}"),
    }
}

#[test]
fn wait_converts_seconds_to_milliseconds() {
    // 真实数据 783/784 是 float 秒
    for (src, want) in [
        ("\\Wait(1.0)", 1000u32),
        ("\\Wait(0.3)", 300),
        ("\\Wait(0.6)", 600),
        ("\\Wait(2)", 2000),
        ("\\Wait(0)", 0),
    ] {
        let script_src =
            format!("IDS0001:{{\r\n{src}\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}}/\r\n");
        let mut vm = vm_of(&script_src);
        vm.start("IDS0001").unwrap();
        match vm.step().unwrap() {
            Action::Wait { ms } => assert_eq!(ms, want, "{src} 应换算成 {want}ms"),
            other => panic!("应当是 Wait，实际 {other:?}"),
        }
    }
}

#[test]
fn face_bgm_se_voice_map_to_their_real_argument_indices() {
    // 每个动作取哪个实参都有 docs 依据，改动前必须重新核对 docs/04 §7.3
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Face(223,0,0,0)\r\n\
         \\Bgm(1,037,3,0,0)\r\n\
         \\Se(0,0,0,12)\r\n\
         \\Voice(GAE01002,3)\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    assert!(matches!(
        vm.step().unwrap(),
        Action::ShowFace { id: 223, slots: [0, 0, 0] }
    ));
    assert!(
        matches!(vm.step().unwrap(), Action::PlayBgm { id: 37, .. }),
        "BGM 编号取第 2 个实参（020 → BGM_A20.wav）"
    );
    assert!(
        matches!(vm.step().unwrap(), Action::PlaySe { slot: 0, id: 12, gate: 0, looping: false }),
        "SE 编号取第 4 个实参；槽号取第 1 个实参（这里是 0，即原版会整体跳过的无效槽）"
    );
    match vm.step().unwrap() {
        Action::PlayVoice { name, arg2 } => {
            assert_eq!(name, "GAE01002");
            assert_eq!(arg2, Some(3));
        }
        other => panic!("应当是 PlayVoice，实际 {other:?}"),
    }
}

#[test]
fn face_portrait_slots_come_from_arg2_3_4() {
    // `\Face` 的 4 个实参分属**两个表段**，这是 `docs/33` §3.3 的结论：
    //   arg1 → MINIFACE（小头像）
    //   arg2/3/4 → FACE 三槽（大立绘），槽位顺序 = 参数顺序
    //
    // 实测 18287 次调用里跨段错配 0 个，所以这里也要断言「不串段」：
    // 221 只出现在 arg3（槽 1），不会被当成 arg1 或别的槽。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Face(236,0,221,0)\r\n\
         \\Face(181,271,0,346)\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    // 最常见的形态：只有中间槽有立绘。
    assert!(
        matches!(
            vm.step().unwrap(),
            Action::ShowFace { id: 236, slots: [0, 221, 0] }
        ),
        "arg2 空、arg3=221 应落在槽 1（居中），arg4 空"
    );

    // 三槽都有值，且顺序不能颠倒。
    assert!(
        matches!(
            vm.step().unwrap(),
            Action::ShowFace { id: 181, slots: [271, 0, 346] }
        ),
        "槽顺序必须严格按 arg2/arg3/arg4，不能重排"
    );
}

// ----------------------------------------------------------------------
// 防御性：不 panic、不卡死
//
// 注意这里**不再**断言「纯空转被判定为死循环」—— 那个机制（`StalledLoop`）
// 是我方发明的、原版没有的，已删除（见 `Vm::step` 的文档与 `docs/45`）。
// 现在纯空转由**开发期兜底** `StepLimitExceeded` 拦下，且该兜底不改变
// 正常脚本的推进语义。
// ----------------------------------------------------------------------

#[test]
fn tight_infinite_loop_hits_step_limit_not_a_stalled_error() {
    // `:L1 >L1` —— 纯空转。原版会一直转；我们不能卡死进程，
    // 所以由单步配额拦下。关键：**不允许**出现任何「死循环判定」式的错误，
    // 也不允许把「回到同一 pc」本身当成错误。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         :L0001\r\n\
         >L0001\r\n\
         }/\r\n",
    )
    .with_limits(Limits {
        max_instr_per_step: 500,
        max_call_depth: 64,
        max_actions: 100,
    });
    vm.start("IDS0001").unwrap();
    let err = vm.step().unwrap_err();
    assert!(
        matches!(err, VmError::StepLimitExceeded { .. }),
        "纯空转应由单步配额拦下，实际 {err:?}"
    );
}

#[test]
fn revisiting_the_same_pc_with_unchanged_vars_is_not_an_error() {
    // 这是 `7090.scn` `IDS0740` 的真实形状：一个状态门控中枢，
    // 门控标志由**别的场景/存档**写入。单独启动时一个分支都不成立，
    // 于是回到同一标签重扫。
    //
    // 原版没有死循环检测 ⇒ 我们必须**不报错**（除了开发期的配额兜底）。
    // 然后用「外部写入门控标志」证明：同一个 pc 被反复访问之后，
    // 状态一变就能正常走出去 —— 说明「重复访问同一 pc」本身不是错误。
    let body = format!(
        "IDS0001:{{\r\n\
         :L0001\r\n\
         {}\
         >L0001\r\n\
         :L0002\r\n\
         @1(\r\n终于出来了。\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }}/\r\n",
        cond("flg0791 == 1", ">L0002\r\n")
    );
    let mut vm = vm_of(&body).with_limits(Limits {
        max_instr_per_step: 10_000,
        max_call_depth: 64,
        max_actions: 100,
    });
    vm.start("IDS0001").unwrap();

    // 第一次 step：门控全 0，会一直空转到配额用尽。
    // 这本身**不是**「可证明的死循环」—— 不应当出现任何「打转判定」式错误。
    let err = vm.step().unwrap_err();
    assert!(
        matches!(err, VmError::StepLimitExceeded { .. }),
        "门控全 0 时应由配额兜底（而不是任何「死循环判定」），实际 {err:?}"
    );

    // 外部把门控标志写上（等价于「刚才那个场景写好了 flg0791」），
    // 再 step 就必须一路走到对白 —— 证明同一个 pc 被反复访问**不会**被误判。
    vm.set_var("flg0791", 1);
    let act = vm.step().unwrap();
    match act {
        Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["终于出来了。".to_string()]),
        other => panic!("门控满足后应当直接出对白，实际 {other:?}"),
    }
}

#[test]
fn loop_that_changes_variables_is_not_flagged_as_stalled() {
    // 变量在变 ⇒ 不是死循环，直到配额用尽
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 0\r\n\
         :L0001\r\n\
         w001 += 1\r\n\
         >L0001\r\n\
         }/\r\n",
    )
    .with_limits(Limits {
        max_instr_per_step: 500,
        max_call_depth: 64,
        max_actions: 100,
    });
    vm.start("IDS0001").unwrap();
    let err = vm.step().unwrap_err();
    assert!(
        matches!(err, VmError::StepLimitExceeded { .. }),
        "变量在变应触发配额，实际 {err:?}"
    );
}

#[test]
fn starting_a_missing_scene_reports_available_scenes() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    match vm.start("不存在的场景") {
        Err(VmError::SceneNotFound { id, available }) => {
            assert_eq!(id, "不存在的场景");
            assert!(available.contains(&"main#IDS0001".to_string()));
        }
        other => panic!("应当报 SceneNotFound，实际 {other:?}"),
    }
}

#[test]
fn start_clears_call_stack_but_keeps_variables() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Speaker(3)\r\n\
         w001 = 55\r\n\
         <L0001\r\n\
         :L0001\r\n\
         @1(\r\n占位\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    assert_eq!(vm.call_depth(), 1);
    assert_eq!(vm.var("w001"), 55);

    // 重新 start：栈清空、pc 归零，但**变量保留**
    // （变量是引擎对象上的存档状态，docs/08 §7 的 flg 位图与 w 数组都不随换场景重置）
    vm.start("IDS0001").unwrap();
    assert_eq!(vm.call_depth(), 0, "start 应清空调用栈");
    assert_eq!(vm.pc(), 0, "start 应把 pc 归零");
    assert_eq!(vm.var("w001"), 55, "start 不应清变量");
}

#[test]
fn empty_scene_ends_immediately() {
    let mut vm = vm_of("IDS0001:{\r\n}/\r\n");
    vm.start("IDS0001").unwrap();
    assert_eq!(vm.step().unwrap(), Action::Finished);
    // 幂等：再调还是 Finished
    assert_eq!(vm.step().unwrap(), Action::Finished);
}

#[test]
fn advancing_to_next_scene_in_same_file() {
    // 一个场景自然走完 ⇒ 引擎 `sub_41EF20` 推到下一个 `ID` 行
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w001 = 1\r\n\
         }/\r\n\
         IDS0002:{\r\n\
         @1(\r\n第二个\r\n@@)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert_eq!(dialogues(&acts), vec![vec!["第二个".to_string()]]);
    assert_eq!(vm.stats().scene_advances, 1);
}

// ----------------------------------------------------------------------
// 画面变换指令（A 组：`\SceneChg` / `\gFade` / `\gCut` / `\gFlash` /
//                `\gShakeStart` / `\gShakeOff`）
//
// 每个指令一测，**参数用真实语料里的形状**（`docs/48abc` §1 的样本），
// 而不是随手编的数：参数形状错了，解析器/VM 的边界就测不到位。
//
// 这一组的共同约定：VM 只做「脚本原值 → 动作」的转写，
// 颜色表、钳制、坐标换算全部留给表现层。所以断言的是**原值**。
// ----------------------------------------------------------------------

#[test]
fn scene_chg_parses_seven_positional_args() {
    // 语料里 891/1306 次是 `\SceneChg(3,BG,0,0,0,0,0)` 这种「瞬切 + 清立绘」。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\SceneChg(3,5,0,0,0,0,0)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::SceneChg {
            transition,
            bg,
            x,
            y,
            slots,
        } => {
            assert_eq!(transition, 3);
            assert_eq!(bg, 5);
            assert_eq!((x, y), (0, 0));
            // **全 0 = 清空三槽**，不是「沿用上一组」。这条语义几乎影响
            // 每一次换背景（1283/1306 次全 0），所以断言写死在这里。
            assert_eq!(slots, [0, 0, 0]);
        }
        other => panic!("应当是 SceneChg，实际 {other:?}"),
    }
    // 它不是跨文件跳转，不该污染 `scene_changes` 统计
    assert_eq!(vm.stats().unknowns, 0);

    // 带非零立绘槽的形状（语料 23 次）
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\SceneChg(1,120,0,0,7,8,9)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(
        vm.step().unwrap(),
        Action::SceneChg {
            transition: 1,
            bg: 120,
            x: 0,
            y: 0,
            slots: [7, 8, 9],
        }
    );
}

#[test]
fn scene_chg_and_scene_change_are_different_actions() {
    // `\SceneChg`（演出）与 `->IDSxxxx`（跨文件跳转）在脚本里长得很像，
    // 但语义完全不同。用同一份脚本同时产出两者，钉住它们不串。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\SceneChg(3,5,0,0,0,0,0)\r\n\
         >0100->IDS0003\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    assert!(
        matches!(acts.first(), Some(Action::SceneChg { .. })),
        "第一条应是 SceneChg，实际 {:?}",
        acts.first()
    );
    assert!(
        acts.iter()
            .any(|a| matches!(a, Action::SceneChange { target, .. } if target == "IDS0003")),
        "跨文件跳转应当仍然是 SceneChange：{acts:?}"
    );
}

#[test]
fn g_fade_out_and_in_keep_their_own_parameter_meaning() {
    // 淡出：`\gFade(0, 颜色, 秒)` —— 颜色**有效**。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gFade(0,2,1.0)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(
        vm.step().unwrap(),
        Action::GFade {
            fade_in: false,
            color: 2,
            ms: 1000,
        }
    );

    // 淡入：`\gFade(1, 颜色, 秒)` —— 颜色**被丢**（引擎写死 0 = 黑），
    // 但字段里保留脚本原值，因为「丢了什么」这件事本身是信息。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gFade(1,5,2.0)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(
        vm.step().unwrap(),
        Action::GFade {
            fade_in: true,
            color: 5,
            ms: 2000,
        }
    );
}

#[test]
fn g_fade_treats_any_nonzero_direction_as_fade_in() {
    // handler `sub_41F520` 是 `if (v2) ... return v2;`，不是 `== 1`。
    // 按 `== 1` 判会把 `\gFade(2,...)` 静默当成淡出（并且不阻塞）。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gFade(2,0,0.5)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::GFade { fade_in, ms, .. } => {
            assert!(fade_in, "非 0 方向必须走淡入分支");
            assert_eq!(ms, 500);
        }
        other => panic!("应当是 GFade，实际 {other:?}"),
    }
}

#[test]
fn g_fade_is_blocking_but_g_cut_is_not() {
    // 这是任务书点名的语义差别，用 `is_blocking()` 钉住。
    //
    // `\gFade`：handler 返回 5/6 ⇒ `sub_421D00` 本帧不再取指 ⇒ 阻塞。
    // `\gCut` ：handler 返回 8，但 `sub_429930` 内部 `return 0`
    //           ⇒ 同一帧继续往下跑 ⇒ **不阻塞**。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gFade(0,0,1.0)\r\n\
         \\gCut(1)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    let fade = acts
        .iter()
        .find(|a| matches!(a, Action::GFade { .. }))
        .expect("应当有 GFade");
    let cut = acts
        .iter()
        .find(|a| matches!(a, Action::GCut { .. }))
        .expect("应当有 GCut");
    assert!(fade.is_blocking(), "\\gFade 必须阻塞");
    assert!(!cut.is_blocking(), "\\gCut 不许阻塞");
}

#[test]
fn g_cut_keeps_raw_mode_without_normalizing() {
    // 全库实测分布（355 次静态出现，244 个脚本）：
    //   `0` 243 次（68.5%）/ `1` 109 次（30.7%）/ `2` **3 次**（0.8%）
    //
    // 三个档位都必须能原样解析出来：
    //   · `1` = 显示名条
    //   · `0` / `2` = 隐藏，在**全部已知读取点**上等价
    //     （`sub_427480` 只判 `== 1`，全库 30 处 `61772` 命中里没有 `== 2` 分支）
    //
    // 但 `2` 与 `0` 的**用途**不同：那 3 次 `\gCut(2)` 全部紧邻 `\SceneChg`
    // （换景前收名条），而 `\gCut(0)` 没有这种固定搭配。
    // 所以**不折叠成布尔** —— 折叠会丢掉「作者想表达什么」。
    for mode in [0i32, 1, 2] {
        let src = format!("IDS0001:{{\r\n\\gCut({mode})\r\n\\Exit(0)\r\n}}/\r\n");
        let mut vm = vm_of(&src);
        vm.start("IDS0001").unwrap();
        assert_eq!(
            vm.step().unwrap(),
            Action::GCut { mode },
            "\\gCut({mode}) 必须原样保留档位"
        );
    }
    // 只有 1 个参数：多写的参数原版无视（handler 只解析 1 个），这里同样不读。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gCut(1,99)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(vm.step().unwrap(), Action::GCut { mode: 1 });
}

#[test]
fn g_flash_parses_color_and_count_and_keeps_unused_arg2() {
    // 语料标准形状：`\gFlash(1,1,1)`（64 次），1 = 白。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gFlash(1,1,1)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(
        vm.step().unwrap(),
        Action::GFlash {
            color: 1,
            count: 1,
            arg2: Some(1),
        }
    );

    // 多次闪：`count` 是闪烁次数（每次 100 ms）。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gFlash(1,3,0)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::GFlash { color, count, arg2 } => {
            assert_eq!((color, count), (1, 3));
            assert_eq!(arg2, Some(0));
        }
        other => panic!("应当是 GFlash，实际 {other:?}"),
    }
}

#[test]
fn g_shake_start_keeps_raw_amplitude_and_period() {
    // 语料标准形状：`\gShakeStart(32,32,0,0.5)`（12 次）。
    //
    // VM 层**不做** `max(_,2)` / `max(100×,50)` 钳制 —— 那是表现层的事。
    // 这里断言的就是脚本原值，钳制由 effects 层负责并有自己的测试。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gShakeStart(32,32,0,0.5)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(
        vm.step().unwrap(),
        Action::GShakeStart {
            amp_x: 32,
            amp_y: 32,
            period: 0,
            // handler 存 `int(atof(0.5) × 10)` = 5
            arg3_x10: Some(5),
        }
    );

    // `0.9` 走的是 int 解析器，小数部分被丢 ⇒ period 实际 0（⇒ 50 ms）。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gShakeStart(12,12,0.9,0.1)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::GShakeStart {
            amp_x,
            amp_y,
            period,
            arg3_x10,
        } => {
            assert_eq!((amp_x, amp_y), (12, 12));
            // 语料里的 `0.9`：解析器按 int 截断（`sub_41DEF0`），所以是 0
            assert_eq!(period, 0, "`0.9` 被 int 解析器截断成 0");
            assert_eq!(arg3_x10, Some(1), "`0.1 × 10` = 1");
        }
        other => panic!("应当是 GShakeStart，实际 {other:?}"),
    }
}

#[test]
fn g_shake_off_takes_no_args_and_starts_no_shake() {
    // 0 个参数、连 handler 都没有（`sub_420A00` 的 `case 3: return 4;`）。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gShakeOff()\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(vm.step().unwrap(), Action::GShakeOff);

    // 脚本多写参数也不能让它变成别的动作 —— 原版根本不解析。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\gShakeOff(7)\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(vm.step().unwrap(), Action::GShakeOff);
}

#[test]
fn visual_commands_do_not_fall_into_other() {
    // 回归钉子：这 6 条指令曾经**全部**掉进 `Action::Other`（那时 `Action`
    // 只有 12 个变体），被静默丢弃 —— 于是「换背景不换立绘」「淡入淡出没反应」
    // 这类问题永远查不出来。现在它们必须各自产出专用动作。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\SceneChg(3,5,0,0,0,0,0)\r\n\
         \\gFade(0,0,1.0)\r\n\
         \\gCut(1)\r\n\
         \\gFlash(1,1,1)\r\n\
         \\gShakeStart(32,32,0,0.5)\r\n\
         \\gShakeOff()\r\n\
         \\Exit(0)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = run_all(&mut vm);
    let kinds: Vec<&str> = acts.iter().map(Action::kind).collect();
    assert_eq!(
        kinds,
        vec![
            "SceneChg",
            "GFade",
            "GCut",
            "GFlash",
            "GShakeStart",
            "GShakeOff",
            "Exit",
            // `\Exit(0)` 不终止脚本（`docs/78` §4），跑完 `}` 才收哨兵。
            // 这一条是**行为证据**，不是为了让测试好过而补的：
            // 若这里不再出现 `Finished`，说明 `\Exit` 又被当成终止符了。
            "Finished"
        ],
        "六条画面指令必须各自成为专用动作，不许退化成 Other"
    );
    assert_eq!(vm.stats().others, 0, "不该有任何一条落到 Other");
    // 而且它必须是**真 `\Exit` 指令**，不是哨兵冒充的
    assert!(
        acts.iter().any(|a| a.is_exit()),
        "`\\Exit(0)` 必须产出 Action::Exit{{n:0}}"
    );
}

// ----------------------------------------------------------------------
// 9. `\Exit(n)` 的参数语义与「不终止脚本」
//
// 全部依据 `docs/78-exit参数语义.md`：
//   - §1.2   `0x42363F` 读 `[adv+0x214]`，经跳转表 `0x4237A0` 分派五种 director
//   - §4     `\Exit` **不终止脚本**（出口 `0x4235D5` 是普通 `ret 4`，无 halt）
//   - §3     指令名大小写不敏感（`0x4A0960` 折叠 A-Z），全库 107 处里
//            大写 `\Exit` 仅 13 处、小写 `\exit` 94 处
// ----------------------------------------------------------------------

#[test]
fn exit_carries_its_parameter_n() {
    // 单一值：`\Exit(5)` 必须原样交出 5，不许被丢掉
    let mut vm = vm_of("IDS0001:{\r\n\\Exit(5)\r\n}/\r\n");
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Exit { n } => assert_eq!(n, 5, "`\\Exit(5)` 的 n 必须是 5"),
        other => panic!("应当是 Exit{{n:5}}，实际 {other:?}"),
    }
}

#[test]
fn exit_parameter_takes_all_observed_values() {
    // 全库实测的四个值（`docs/78` §3）：1×26、2×25、4×2、5×54。
    // 每一个都必须**逐个**取出来，不能有任何两个被压成同一个数。
    for n in [1u8, 2, 4, 5] {
        let src = format!("IDS0001:{{\r\n\\Exit({n})\r\n}}/\r\n");
        let mut vm = vm_of(&src);
        vm.start("IDS0001").unwrap();
        match vm.step().unwrap() {
            Action::Exit { n: got } => {
                assert_eq!(got, n, "`\\Exit({n})` 应解析出 n={n}，实际 {got}")
            }
            other => panic!("`\\Exit({n})` 应当是 Exit，实际 {other:?}"),
        }
    }
}

#[test]
fn exit_does_not_terminate_the_script() {
    // ★ 本组最重要的回归测试。
    //
    // 原版 `\Exit` 跑完就返回，没有 halt；数据侧全库 107 处 `\exit(`
    // 有 21 处后面还有指令（`docs/78` §4）。旧实现置 `RunState::Finished`
    // 会把那一段**整块吞掉**。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Exit(5)\r\n\
         @1(\r\nExit 之后还要说的话\r\n@@)\r\n\
         w001 = 42\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    // 第 1 步：拿到 Exit 动作
    match vm.step().unwrap() {
        Action::Exit { n } => assert_eq!(n, 5),
        other => panic!("应当是 Exit{{n:5}}，实际 {other:?}"),
    }

    // 第 2 步：**脚本必须继续跑**，产出后面的对白
    match vm.step().unwrap() {
        Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["Exit 之后还要说的话".to_string()]),
        other => panic!("`\\Exit` 之后应当继续执行对白，实际 {other:?}"),
    }

    // 第 3 步：后面的赋值也必须生效
    assert!(matches!(vm.step().unwrap(), Action::Finished));
    assert_eq!(vm.var("w001"), 42, "`\\Exit` 之后的赋值必须真的执行");
}

#[test]
fn exit_inside_conditional_block_lets_the_block_finish() {
    // 真实形态（`gadat001.pak#150` 那类）：`\exit` 在 `{ }` **内部**，
    // 块后面还有指令。「块内中途退出」不等于「脚本结束」。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         [\r\n\
         w001 == 0\r\n\
         ]{\r\n\
         \\Exit(2)\r\n\
         }\r\n\
         @1(\r\n块之后\r\n@@)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();

    match vm.step().unwrap() {
        Action::Exit { n } => assert_eq!(n, 2, "条件块里的 `\\Exit(2)` 也该带出 2"),
        other => panic!("应当是 Exit{{n:2}}，实际 {other:?}"),
    }
    match vm.step().unwrap() {
        Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["块之后".to_string()]),
        other => panic!("条件块关闭后应当继续执行，实际 {other:?}"),
    }
}

#[test]
fn exit_name_is_case_insensitive() {
    // `docs/78` §3：名字匹配走 `0x4A0960`，它把 A-Z 折成 a-z 再比。
    // 全库实例以**小写 `\exit` 为主**（94 处），大写 `\Exit` 只有 13 处 ——
    // 只认大写会漏掉 88% 的调用点。
    for name in ["Exit", "exit", "EXIT", "eXiT"] {
        let src = format!("IDS0001:{{\r\n\\{name}(4)\r\n}}/\r\n");
        let mut vm = vm_of(&src);
        vm.start("IDS0001").unwrap();
        match vm.step().unwrap() {
            Action::Exit { n } => assert_eq!(n, 4, "`\\{name}(4)` 的 n 必须是 4"),
            other => panic!("`\\{name}(4)` 应当被识别成 Exit，实际 {other:?}"),
        }
    }
}

#[test]
fn exit_without_argument_defaults_to_zero() {
    // `docs/78` §1.2：原版 `[adv+0x214]` 未赋值时初值 0，`dec` 后 -1
    // 走默认分支。所以 `\Exit` 不给参数 ⇔ n = 0，**不 panic、不归一化**。
    let mut vm = vm_of("IDS0001:{\r\n\\Exit\r\n}/\r\n");
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Exit { n } => assert_eq!(n, 0, "无参数时 n 应为 0"),
        other => panic!("应当是 Exit{{n:0}}，实际 {other:?}"),
    }

    // 显式写 0 与省略参数必须**取值相同**（都是 0）
    let mut vm = vm_of("IDS0001:{\r\n\\Exit(0)\r\n}/\r\n");
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Exit { n } => assert_eq!(n, 0),
        other => panic!("应当是 Exit{{n:0}}，实际 {other:?}"),
    }
}

#[test]
fn exit_out_of_range_is_kept_verbatim() {
    // 不归一化：原版把 n 当下标，`n>5` 走默认分支，但**输入值仍是原值**。
    // 若我们把它改写成 3（默认分支对应的那个），就再也看不出脚本写了什么。
    for n in [0u8, 3, 6, 99, 255] {
        let src = format!("IDS0001:{{\r\n\\Exit({n})\r\n}}/\r\n");
        let mut vm = vm_of(&src);
        vm.start("IDS0001").unwrap();
        match vm.step().unwrap() {
            Action::Exit { n: got } => {
                assert_eq!(got, n, "`\\Exit({n})` 必须原样保留，实际 {got}")
            }
            other => panic!("应当是 Exit，实际 {other:?}"),
        }
    }
}

#[test]
fn finished_sentinel_is_not_an_exit_action() {
    // 两种语义必须分得开：`Finished` 没有 n，`Exit{n}` 有 n。
    let mut vm = vm_of("IDS0001:{\r\n}/\r\n");
    vm.start("IDS0001").unwrap();

    let a = vm.step().unwrap();
    assert!(a.is_finished(), "空场景应当给出 Finished，实际 {a:?}");
    assert!(!a.is_exit(), "Finished 不能冒充 Exit，否则 n 无从谈起");
    assert_eq!(a.exit_n(), None, "Finished 没有 n");
    assert_eq!(a.kind(), "Finished");
    assert_eq!(a.to_string(), "Finished");
}

#[test]
fn randjump_visits_all_unvisited_labels_and_falls_back() {
    let src = concat!(
        "IDS0001:{\r\n",
        ":LOOP\r\n",
        "\\RandJump(R00001,flg0011,3)\r\n",
        ":R00001\r\n",
        "@1(\r\nA\r\n@@)\r\n",
        ">END\r\n",
        ":R00002\r\n",
        "@1(\r\nB\r\n@@)\r\n",
        ">END\r\n",
        ":R00003\r\n",
        "@1(\r\nC\r\n@@)\r\n",
        ">END\r\n",
        ":END\r\n",
        "}/\r\n",
    );
    let mut vm = vm_of(src);
    vm.set_rng_seed(42);

    let mut seen = Vec::new();
    for _ in 0..3 {
        vm.start("IDS0001").unwrap();
        match vm.step().unwrap() {
            Action::Dialogue { lines, .. } => seen.push(lines[0].clone()),
            other => panic!("expected Dialogue, got {other:?}"),
        }
    }
    seen.sort();
    assert_eq!(seen, vec!["A", "B", "C"], "must visit all 3 branches without repeat");
    assert_eq!(vm.var("flg0011"), 1);
    assert_eq!(vm.var("flg0012"), 1);
    assert_eq!(vm.var("flg0013"), 1);

    // 4th run: all visited -> fallback to 1..=3
    vm.start("IDS0001").unwrap();
    match vm.step().unwrap() {
        Action::Dialogue { lines, .. } => {
            assert!(["A", "B", "C"].contains(&lines[0].as_str()));
        }
        other => panic!("expected fallback Dialogue, got {other:?}"),
    }
}

#[test]
fn getrand_writes_var_with_original_quirk() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\GetRand(w001,2,6)\r\n\
         \\GetRand(w002,0,1)\r\n\
         @1(\r\nok\r\n@@)\r\n\
         }/\r\n",
    );
    vm.set_rng_seed(12345);
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    let v1 = vm.var("w001");
    assert!((2..8).contains(&v1), "v1={v1} out of [2, 8) range for rand()%6 + (2 if <2)");
    assert_eq!(vm.var("w002"), 0);
}

#[test]
fn exit_4_records_ending_flags_and_latch() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         w004 = 3\r\n\
         w005 = 1\r\n\
         \\Exit(4)\r\n\
         w004 = 5\r\n\
         \\Exit(2)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert!(!vm.is_exit_latched());

    assert_eq!(vm.step().unwrap(), Action::Exit { n: 4 });
    assert!(vm.is_exit_latched());
    assert_eq!(vm.ending_flags_3c(), 0x08);
    assert_eq!(vm.ending_flags_38(), 0x02);

    // n == 2 must not modify ending flags
    assert_eq!(vm.step().unwrap(), Action::Exit { n: 2 });
    assert_eq!(vm.ending_flags_3c(), 0x08);
    assert_eq!(vm.ending_flags_38(), 0x02);
}

#[test]
fn dedicated_actions_for_real_commands() {
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Chapter(3)\r\n\
         \\TimeSet(12:00)\r\n\
         \\TimeAdd(00:30)\r\n\
         \\TimeCheck(12:19,w004)\r\n\
         \\SaveEnable(1)\r\n\
         \\FontColor(2)\r\n\
         \\FontSize(24)\r\n\
         \\SaveLabel(SL01)\r\n\
         \\ItemWin(1)\r\n\
         \\ParamWin\r\n\
         \\bMove(1,2,3)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    let acts = vm.run();
    assert_eq!(
        acts,
        vec![
            Action::Chapter { chapter: 3 },
            Action::TimeSet {
                time: "12:00".into()
            },
            Action::TimeAdd {
                delta: "00:30".into()
            },
            Action::TimeCheck {
                time: "12:19".into(),
                var: Some("w004".into())
            },
            Action::SaveEnable { value: 1 },
            Action::FontColor { color: 2 },
            Action::FontSize { size: 24 },
            Action::SaveLabel {
                label: "SL01".into()
            },
            Action::ItemWin { value: 1 },
            Action::ParamWin,
            Action::BMove { args: [1, 2, 3] },
            Action::Finished,
        ]
    );
    assert_eq!(vm.stats().others, 0);
}

#[test]
fn randjump_flag_and_label_agree() {
    let src = concat!(
        "IDS0001:{\r\n",
        "\\RandJump(R00001,flg0000,3)\r\n",
        ":R00001\r\n",
        "w020 = 1\r\n",
        ">END\r\n",
        ":R00002\r\n",
        "w020 = 2\r\n",
        ">END\r\n",
        ":R00003\r\n",
        "w020 = 3\r\n",
        ">END\r\n",
        ":END\r\n",
        "}/\r\n",
    );
    for seed in 1u64..=64 {
        let mut vm = vm_of(src);
        vm.set_rng_seed(seed);
        vm.start("IDS0001").unwrap();
        let acts = vm.run();
        assert!(matches!(acts.last(), Some(Action::Finished)));

        let set_flags: Vec<usize> = (0..3)
            .filter(|&k| vm.var(&format!("flg{k:04}")) == 1)
            .collect();
        assert_eq!(set_flags.len(), 1, "seed={seed}: exactly one flag must be set");
        let k = set_flags[0];
        assert_eq!(
            vm.var("w020") as usize,
            k + 1,
            "seed={seed}: branch taken (w020) must agree with flagged index k+1"
        );
    }

    // Exhausted branch: all flags already set -> must stay in 1..=3 (never count+1).
    for seed in 1u64..=32 {
        let mut vm = vm_of(src);
        vm.set_rng_seed(seed);
        vm.set_var("flg0000", 1);
        vm.set_var("flg0001", 1);
        vm.set_var("flg0002", 1);
        vm.start("IDS0001").unwrap();
        let acts = vm.run();
        assert!(matches!(acts.last(), Some(Action::Finished)));
        let w = vm.var("w020");
        assert!(
            (1..=3).contains(&w),
            "seed={seed}: exhausted branch must jump to 1..=3, got {w}"
        );
    }
}

#[test]
fn se_volume_is_arg2_and_looping_is_arg3() {
    // 原版 `sub_41FD10`（docs/122）：arg2 = 音量档位兼闸门（`this+11840`，0 只清槽）、
    // arg3 = looping（`this+11844`）。真实脚本形如 `\Se(1,3,0,900)`（一次性、档位 3）。
    let mut vm = vm_of(
        "IDS0001:{\r\n\
         \\Se(1,0,0,900)\r\n\
         \\Se(2,3,0,901)\r\n\
         \\Se(3,3,1,902)\r\n\
         \\Se(4,5)\r\n\
         }/\r\n",
    );
    vm.start("IDS0001").unwrap();
    assert_eq!(
        vm.step().unwrap(),
        Action::PlaySe {
            slot: 1,
            id: 900,
            gate: 0,
            looping: false
        }
    );
    assert_eq!(
        vm.step().unwrap(),
        Action::PlaySe {
            slot: 2,
            id: 901,
            gate: 3,
            looping: false
        }
    );
    assert_eq!(
        vm.step().unwrap(),
        Action::PlaySe {
            slot: 3,
            id: 902,
            gate: 3,
            looping: true
        }
    );
    assert_eq!(
        vm.step().unwrap(),
        Action::PlaySe {
            slot: 4,
            id: 0,
            gate: 5,
            looping: false
        }
    );
}


// ----------------------------------------------------------------------
// 跨文件 call / return（`<XXXX->IDSyyyy`）
// ----------------------------------------------------------------------

/// 跨文件 `<` 调用之后，被调场景的 `}/` 必须**弹回原文件的 call 之后**。
///
/// # 原版依据（帧结构 + 装载器都不碰栈）
///
/// `sub_41F1D0`（`0x41F1D0`，`<` 的 handler）在换 buffer **之前**压帧：
///
/// ```asm
/// 0041F1xx  strcpy(帧+0, this+1500)      ; 返回文件名
/// 0041F1xx  mov [帧+264], [this+1768]    ; 返回偏移
/// 0041F1xx  mov [帧+268], [this+1764]    ; 旧 buffer 基址
/// 0041F1xx  mov [帧+536], [this+1772]    ; 旧 buffer 末尾
/// 0041F1xx  ++[this+0xB00]               ; 深度 +1
/// 0041F1xx  call sub_41F0A0              ; ← 尾调 `>` 的装载
/// ```
///
/// 装载器 `sub_42B3A0`（`0x42B3A0`）只按名字查缓存 / `LoadToCMem` 追加记录，
/// **完全不碰** `+0xB00` 与帧数组 ⇒ 换完 buffer 帧仍然有效。
///
/// ⇒ 「换 buffer 会丢返回点」是实现 bug，不是引擎限制。
///
/// # 反向锚（这条测试会因哪些错误实现而失败）
///
/// * 跨文件 call 不压帧 ⇒ `lib` 的 `}/` 弹空栈 ⇒ 落到「同文件下一场景」，
///   `AFTER_CALL` 永远不出现；
/// * `start()` 清调用栈 ⇒ 同上（这正是修复前的实际症状）；
/// * `}/` 在栈非空时**不**弹帧 ⇒ 停在 `LIB` 里出不来。
#[test]
fn cross_file_call_returns_to_the_caller() {
    // A 调用 B 的 IDS0100，返回后必须接着播 AFTER_CALL
    const A: &str = "IDS0001:{\r\n\
                     @1(\r\nBEFORE_CALL\r\n@@)\r\n\
                     <0100->IDS0100\r\n\
                     @1(\r\nAFTER_CALL\r\n@@)\r\n\
                     }/\r\n";
    // B 的 IDS0100 以 `}/` 结束（= 场景结束 = 返回），后面**还有**一个场景，
    // 用来证明「弹回调用者」而不是「落到同文件下一个场景」。
    const B: &str = "IDS0100:{\r\n\
                     @1(\r\nINSIDE_LIB\r\n@@)\r\n\
                     }/\r\n\
                     IDS0101:{\r\n\
                     @1(\r\nNEXT_SCENE_NOT_CALLER\r\n@@)\r\n\
                     }/\r\n";

    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.add_script("0100", scn_parser::parse(B).unwrap());
    vm.start("IDS0001").unwrap();

    let acts = run_all(&mut vm);
    let texts: Vec<String> = dialogues(&acts).into_iter().flatten().collect();
    assert_eq!(
        texts,
        vec![
            "BEFORE_CALL".to_string(),
            "INSIDE_LIB".to_string(),
            "AFTER_CALL".to_string(),
        ],
        "跨文件调用必须返回调用点，而不是落穿到被调脚本的下一个场景"
    );
    assert_eq!(
        vm.call_depth(),
        0,
        "返回之后调用栈必须清空（否则后续 `}}/` 会弹到错的地方）"
    );
    assert!(
        !texts.contains(&"NEXT_SCENE_NOT_CALLER".to_string()),
        "不许把被调脚本的下一个场景当成返回点"
    );
}

/// 跨文件调用在**没装载目标脚本**时，压的帧必须留住：
/// 上层装好脚本继续跑之后，仍然要能返回调用点。
///
/// 引擎里「压帧」与「换 buffer」是两件事（`0x41F1D0` 先压帧再调
/// `sub_41F0A0`），所以「先交出控制权、稍后装载」这个分解是合法的。
#[test]
fn cross_file_call_keeps_frame_across_deferred_load() {
    const A: &str = "IDS0001:{\r\n\
                     @1(\r\nBEFORE_CALL\r\n@@)\r\n\
                     <0100->IDS0100\r\n\
                     @1(\r\nAFTER_CALL\r\n@@)\r\n\
                     }/\r\n";
    const B: &str = "IDS0100:{\r\n\
                     @1(\r\nINSIDE_LIB\r\n@@)\r\n\
                     }/\r\n";

    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.start("IDS0001").unwrap();
    assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
    match vm.step().unwrap() {
        Action::SceneChange { file, target } => {
            assert_eq!(file.as_deref(), Some("0100"));
            assert_eq!(target, "IDS0100");
        }
        other => panic!("应当是 SceneChange，实际 {other:?}"),
    }
    // 交出控制权的那一刻，返回帧**已经**压好了（原版就是这个顺序）
    assert_eq!(
        vm.call_depth(),
        1,
        "跨文件 call 在交出控制权之前就应压好返回帧（`0x41F1D0` 先压帧再换 buffer）"
    );

    // 上层装载目标脚本，用 `start_continuing` 接着跑（保留帧）
    vm.add_script("0100", scn_parser::parse(B).unwrap());
    vm.start_continuing("IDS0100").unwrap();
    assert_eq!(vm.call_depth(), 1, "`start_continuing` 不许清掉返回帧");

    let acts = run_all(&mut vm);
    let texts: Vec<String> = dialogues(&acts).into_iter().flatten().collect();
    assert_eq!(
        texts,
        vec![
            "INSIDE_LIB".to_string(),
            "AFTER_CALL".to_string()
        ],
        "被调脚本结束之后必须弹回调用点"
    );
    assert_eq!(vm.call_depth(), 0);
}

/// `start()`（新上下文）必须清调用栈，`start_continuing()`（换 buffer）必须不清。
///
/// 这两处的机器码依据不同，不能混：
///
/// * 构造器 `0x41BF8E`：`mov [esi+0xB00], edx`（edx = 0）—— **清零**；
/// * `\exit` `0x4204BD`：`mov [ebp+0xB00], edi`（edi = 0）—— **清零**；
/// * 换 buffer `sub_42B3A0`：函数体内没有 `+0xB00` 访问 —— **不清**。
#[test]
fn start_clears_stack_but_start_continuing_keeps_it() {
    const A: &str = "IDS0001:{\r\n\
                     <L0001\r\n\
                     /\r\n\
                     :L0001\r\n\
                     @1(\r\nIN\r\n@@)\r\n\
                     /\r\n\
                     }/\r\n";

    // `start` = 新上下文 ⇒ 清栈
    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.start("IDS0001").unwrap();
    assert_eq!(vm.call_depth(), 0, "刚 start 完，栈必须是空的");

    // 压一帧，再用 `start` 重来 ⇒ 应被清掉
    let mut vm2 = Vm::new(scn_parser::parse(A).unwrap());
    vm2.start("IDS0001").unwrap();
    vm2.step().unwrap(); // 走完 `<L0001`，已压帧
    assert_eq!(vm2.call_depth(), 1);
    vm2.start("IDS0001").unwrap();
    assert_eq!(
        vm2.call_depth(),
        0,
        "`start` 代表新上下文（构造器 `0x41BF8E` / `\\exit` `0x4204BD`），必须清栈"
    );

    // 同样的情形用 `start_continuing` ⇒ 保留
    let mut vm3 = Vm::new(scn_parser::parse(A).unwrap());
    vm3.start("IDS0001").unwrap();
    vm3.step().unwrap();
    assert_eq!(vm3.call_depth(), 1);
    vm3.start_continuing("IDS0001").unwrap();
    assert_eq!(
        vm3.call_depth(),
        1,
        "`start_continuing` 代表换 buffer（`sub_42B3A0` 不碰 `+0xB00`），必须保留帧"
    );
}

/// `\exit` 必须**释放调用帧栈**（原版 `0x4204AF` / `0x4204B7` / `0x4204BD`）。
///
/// # 这条在防什么
///
/// 修复前，`<9999->IDS2100` 这类跨文件调用落到 `\exit` 之后，
/// 那个「陈旧的返回帧」还活着，被后续 `}/` 弹出来就能把控制流
/// 搬回**已经离开的**脚本。原版 `sub_420460` 在快照之后立刻
/// `free(帧数组)` + 深度清零，就是为了堵这条路。
///
/// 所以 `\exit` 之后即使再写 `}/`，也只能「落到下一个 ID 行」或
/// 「整份脚本结束」，**绝不能**返回调用点。
#[test]
fn exit_releases_the_call_stack() {
    // A 调用 B；B 里 `\exit(2)` 之后是 `}/`。
    // 若 `\exit` 没清栈，那个 `}/` 会弹回 A 的 AFTER_CALL。
    const A: &str = "IDS0001:{\r\n\
                     <0100->IDS0100\r\n\
                     @1(\r\nAFTER_CALL_MUST_NOT_APPEAR\r\n@@)\r\n\
                     }/\r\n";
    const B: &str = "IDS0100:{\r\n\
                     @1(\r\nINSIDE_LIB\r\n@@)\r\n\
                     \\Exit(2)\r\n\
                     }/\r\n";

    let mut vm = Vm::new(scn_parser::parse(A).unwrap());
    vm.add_script("0100", scn_parser::parse(B).unwrap());
    vm.start("IDS0001").unwrap();
    // 目标脚本已装载 ⇒ `<` 走 `Resolution::Local`，压帧后直接进去。
    let first = vm.step().unwrap();
    assert!(
        matches!(first, Action::Dialogue { .. }),
        "第一条指令 `<0100->IDS0100` 执行后应当直接进被调场景，got {first:?}"
    );
    assert_eq!(vm.call_depth(), 1, "`<0100->IDS0100` 应压一帧");

    let mut acts = run_all(&mut vm);
    acts.insert(0, first);
    let texts: Vec<String> = dialogues(&acts).into_iter().flatten().collect();
    assert!(
        texts.contains(&"INSIDE_LIB".to_string()),
        "被调场景应当执行，实际 {texts:?}"
    );
    assert!(
        !texts.contains(&"AFTER_CALL_MUST_NOT_APPEAR".to_string()),
        "`\\exit` 之后不许弹回调用点（原版 `0x4204BD` 已把深度清零），实际 {texts:?}"
    );
    assert_eq!(
        vm.call_depth(),
        0,
        "`\\exit` 执行完，调用栈必须已被释放"
    );
    // `\Exit` 动作确实产出了（不是被静默吞掉）
    assert!(
        acts.iter().any(|a| matches!(a, Action::Exit { n: 2 })),
        "应当产出 `Action::Exit {{ n: 2 }}`，实际 {acts:?}"
    );
}

// ----------------------------------------------------------------------
// DIF-S2B-2-031：指令参数取「数值 word 变量」
// ----------------------------------------------------------------------
//
// 原版所有**整数**参数最终都落到 `sub_41DEF0`（`0x41DEF0`），它按
// 字面量 → `flg` / `b2` / `b4` / `b8` → `w###` → 报错 的顺序求值。
// 而走 `sub_41F350`（`atof` @ `0x495948`）的那几个参数位**不认变量名**。
// 下面两组分别钉这两件事。

/// 每个脚本只跑 `body` 里的一条指令，返回它产出的第一个动作。
fn action_of(body: &str) -> Action {
    let src = format!("IDS0001:{{\r\n{body}\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}}/\r\n");
    let mut vm = vm_of(&src);
    vm.start("IDS0001").unwrap();
    loop {
        match vm.step().unwrap() {
            // 赋值语句不产出动作，继续找下一条
            Action::Other { .. } => continue,
            a => return a,
        }
    }
}

#[test]
fn integer_args_read_word_variables_not_just_literals() {
    // `sub_41DEF0` 第二条分支：`w###` ⇒ 变量区的值。
    let cases: &[(&str, fn(&Action) -> i32, i32)] = &[
        (
            "w001 = 500\r\n\\Chapter(w001)",
            |a| match a {
                Action::Chapter { chapter } => *chapter,
                _ => i32::MIN,
            },
            500,
        ),
        (
            "w004 = 7\r\n\\ItemWin(w004)",
            |a| match a {
                Action::ItemWin { value } => *value,
                _ => i32::MIN,
            },
            7,
        ),
        (
            "w005 = 3\r\n\\SaveEnable(w005)",
            |a| match a {
                Action::SaveEnable { value } => *value,
                _ => i32::MIN,
            },
            3,
        ),
        (
            "w002 = 2\r\n\\gCut(w002)",
            |a| match a {
                Action::GCut { mode } => *mode,
                _ => i32::MIN,
            },
            2,
        ),
        (
            "w003 = 16\r\n\\FontSize(w003)",
            |a| match a {
                Action::FontSize { size } => *size,
                _ => i32::MIN,
            },
            16,
        ),
    ];
    for (body, get, want) in cases {
        let act = action_of(body);
        assert_eq!(get(&act), *want, "脚本 {body:?} 应当解析出 {want}，实际 {act:?}");
    }
}

#[test]
fn literal_still_wins_over_variable_lookup() {
    // 原版第一条分支就是字面量（`0x41DEF7`），必须先于所有变量名判定。
    let act = action_of("\\Chapter(42)");
    assert!(
        matches!(act, Action::Chapter { chapter: 42 }),
        "字面量必须原样取，实际 {act:?}"
    );
    // `w001` 未赋值时是 0 —— 与「变量初值 0」一致，不是解析失败
    let act = action_of("\\Chapter(w001)");
    assert!(
        matches!(act, Action::Chapter { chapter: 0 }),
        "未赋值变量应为 0，实际 {act:?}"
    );
}

#[test]
fn multi_arg_commands_resolve_each_position_independently() {
    // `\Bgm` 前 3 参是整数（认变量），后 2 参是 atof 秒（不认变量）。
    let act = action_of("w001 = 1\r\nw002 = 12\r\nw003 = 3\r\n\\Bgm(w001,w002,w003,0.5,0.25)");
    match act {
        Action::PlayBgm {
            enabled,
            id,
            volume,
            fade_in_x10,
            fade_out_x10,
        } => {
            assert!(enabled, "arg0 = w001 = 1 ⇒ enabled");
            assert_eq!(id, 12, "arg1 = w002");
            assert_eq!(volume, 3, "arg2 = w003");
            assert_eq!(fade_in_x10, Some(5));
            assert_eq!(fade_out_x10, Some(2));
        }
        other => panic!("应当是 PlayBgm，实际 {other:?}"),
    }
}

#[test]
fn scene_chg_reads_variables_in_all_seven_positions() {
    let act = action_of(
        "w000 = 3\r\nw001 = 5\r\nw002 = 0\r\nw003 = 0\r\nw004 = 1\r\nw005 = 2\r\nw006 = 3\r\n\
         \\SceneChg(w000,w001,w002,w003,w004,w005,w006)",
    );
    match act {
        Action::SceneChg {
            transition,
            bg,
            x,
            y,
            slots,
        } => {
            assert_eq!((transition, bg, x, y), (3, 5, 0, 0));
            assert_eq!(slots, [1, 2, 3], "立绘三槽也要认变量");
        }
        other => panic!("应当是 SceneChg，实际 {other:?}"),
    }
}

#[test]
fn flg_and_bitfield_args_are_read_as_bit_values() {
    // `flg` → `sub_41DBD0`（取 1 位）；`b2/b4/b8` → `sub_41DCD0`（取 N 位）。
    // 这里只钉「能读到」；位域本身的宽度语义由变量层保证。
    let act = action_of("flg0007 = 1\r\n\\Chapter(flg0007)");
    assert!(
        matches!(act, Action::Chapter { chapter: 1 }),
        "`flg0007` 应当读成 1，实际 {act:?}"
    );
    // 大小写不敏感：原版用 `_strnicmp`（`sub_4A0960` @ `0x4A0960`）
    let act = action_of("FLG0007 = 1\r\n\\Chapter(FLG0007)");
    assert!(
        matches!(act, Action::Chapter { chapter: 1 }),
        "`FLG0007` 也应能读（原版 `_strnicmp` 大小写不敏感），实际 {act:?}"
    );
}

#[test]
fn unknown_word_arg_is_not_guessed_as_zero() {
    // `sub_41DEF0` 对既不是字面量也不是变量的词会 `wsprintf` 错误并返回
    // `-4096`。移植侧不猜 0：`resolve_arg` 返回 `None`，调用点的兜底是 0
    // —— 结果同样是 0，但**来源不同**（这里钉的是「不当成能解析的值」）。
    //
    // `\gFlash` 的 arg2 是 `Option<i64>`，正好能区分「解析到 0」与「没解析到」。
    let act = action_of("\\gFlash(1,2,NOT_A_VARIABLE)");
    match act {
        Action::GFlash { arg2, .. } => {
            assert_eq!(arg2, None, "无法解析的词不许当成 0（原版这里报 -4096）");
        }
        other => panic!("应当是 GFlash，实际 {other:?}"),
    }
}

#[test]
fn wait_uses_atof_and_does_not_resolve_variables() {
    // ⚠ 这是**原版的怪癖**，必须照实复刻：
    // `\Wait` 的 handler `sub_41F5E0` 走 `sub_41F350` ⇒ `atof`
    // （`0x41F35E push esi` / `0x41F35F call sub_495948`），
    // 而 `atof("w001") == 0.0`。所以 `\Wait(w001)` 在原版是等 **0 秒**，
    // 不是等 `w001` 毫秒。
    let script_src = "IDS0001:{\r\nw001 = 500\r\n\\Wait(w001)\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}/\r\n";
    let mut vm = vm_of(script_src);
    vm.start("IDS0001").unwrap();
    let mut saw_wait = false;
    for _ in 0..20 {
        match vm.step().unwrap() {
            Action::Wait { ms } => {
                saw_wait = true;
                assert_eq!(
                    ms, 0,
                    "原版 `atof(\"w001\") == 0.0`，`\\Wait(w001)` 必须是 0ms；\
                     解析成 500 就与原版不符"
                );
            }
            Action::Finished => break,
            _ => {}
        }
    }
    assert!(saw_wait, "应当碰到一条 \\Wait");
}

#[test]
fn atof_positions_do_not_resolve_variables_either() {
    // `\gFade` 的第 3 参、`\gShakeStart` 的第 4 参都走 `sub_41F350`（atof），
    // 变量名在这里同样只值 0.0 —— 不是「没实现」，是原版如此。
    let act = action_of("w001 = 500\r\n\\gFade(1,0,w001)");
    match act {
        Action::GFade { fade_in, color, ms } => {
            assert!(fade_in);
            assert_eq!(color, 0);
            assert_eq!(ms, 0, "`atof(\"w001\") == 0.0` ⇒ 0ms");
        }
        other => panic!("应当是 GFade，实际 {other:?}"),
    }
    let act = action_of("w001 = 500\r\n\\gShakeStart(1,2,3,w001)");
    match act {
        Action::GShakeStart { arg3_x10, .. } => {
            assert_eq!(arg3_x10, Some(0), "第 4 参走 atof ⇒ 0");
        }
        other => panic!("应当是 GShakeStart，实际 {other:?}"),
    }
}

#[test]
fn exit_reads_variable_arg() {
    // `sub_420460` 走 `sub_41F370` ⇒ 认变量名。
    let act = action_of("w001 = 5\r\n\\Exit(w001)");
    assert!(
        matches!(act, Action::Exit { n: 5 }),
        "`\\Exit(w001)` 应取到 5，实际 {act:?}"
    );
}

#[test]
fn speaker_and_face_read_variable_args() {
    // `sub_4203F0` / `sub_4206F0` 都走 `sub_41F410(N)` ⇒ 认变量名。
    let act = action_of("w001 = 2\r\n\\Speaker(w001)\r\n\\Face(1,2,3,4)");
    assert!(
        matches!(act, Action::ShowFace { .. }),
        "应当是 ShowFace，实际 {act:?}"
    );
    let act = action_of("w000 = 9\r\nw001 = 1\r\nw002 = 2\r\nw003 = 3\r\n\\Face(w000,w001,w002,w003)");
    match act {
        Action::ShowFace { id, slots } => {
            assert_eq!(id, 9, "`\\Face` 的 id 也要认变量");
            assert_eq!(slots, [1, 2, 3]);
        }
        other => panic!("应当是 ShowFace，实际 {other:?}"),
    }
}

// ----------------------------------------------------------------------
// DIF-S2B-2-032：8 条「无专用动作」里，哪些是真空转
// ----------------------------------------------------------------------
//
// 一级跳转表（`0x420A9A` → `jpt_420A9A`，37 项）里**直接返回常量、
// 不解析参数、不写任何状态**的只有 4 条：
//   `\gShakeOff` case 3 @ `0x420AF2` = `mov eax,4`
//   `\ICatch`    case 27 @ `0x420DDD` = `xor eax,eax`
//   `\ParamWin`  case 28 @ `0x420D33` = `mov eax,0x13`
//   `\FontClear` case 34 @ `0x420DB3` = `mov eax,0x1A`
// 但**一级空转 ≠ 整条指令空转** —— 二级 `sub_427660` 还会按状态码再分派
// （98 字节索引表 `0x427A30` → 25 项跳转表 `0x4279CC`）。下面逐条钉。

#[test]
fn calc_form_is_not_a_no_op_it_sets_observable_state() {
    // `\CalcForm` = 一级 `sub_420280`（`0x420296 mov [esi+0B08h], eax`），
    // 一级返回 status 0 ⇒ 二级走默认槽 24（空操作）。
    // 所以唯一效果就是 `[+0x0B08]`；读者 `sub_421240` @ `0x42129B`
    // 用它决定对白里 `%d` 的**全角/半角**。
    //
    // ⚠ `[+0x25CE]` 是**另一件事**：那是 `\FontSize`（status 10 → slot 9
    // `sub_427B50`）写的全角字形选择标志，与 `\CalcForm` 无关。
    //
    // ⚠ 用「跑到底再看状态」而不是「step 一次」，因为 `step()` 只在
    // 产出动作时返回，`\CalcForm` 这种纯状态指令不会让 step 停住。
    fn run(src: &str) -> Vm {
        let mut vm = vm_of(src);
        vm.start("IDS0001").unwrap();
        for _ in 0..30 {
            match vm.step().unwrap() {
                Action::Finished => break,
                _ => {}
            }
        }
        vm
    }

    let vm = run("IDS0001:{\r\n\\CalcForm(1)\r\n\\Exit(0)\r\n}/\r\n");
    assert!(vm.calc_form(), "`\\CalcForm(1)` 必须置位");

    let vm = run("IDS0001:{\r\n\\CalcForm(1)\r\n\\CalcForm(0)\r\n\\Exit(0)\r\n}/\r\n");
    assert!(!vm.calc_form(), "`\\CalcForm(0)` 必须清零");

    // 非 0 非 1 也算开（原版 `[+0x0B08] = [+0x214]`，只看「是不是 0」）
    let vm = run("IDS0001:{\r\n\\CalcForm(7)\r\n\\Exit(0)\r\n}/\r\n");
    assert!(vm.calc_form(), "任何非 0 值都算开");

    // 冷启动默认关
    let mut vm = vm_of("IDS0001:{\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}/\r\n");
    vm.start("IDS0001").unwrap();
    assert!(!vm.calc_form(), "初值必须是 false（原版 `+0x0B08` 冷启动 0）");
}

#[test]
fn calc_form_reads_variable_arg() {
    // 参数走 `sub_41F410(1)` ⇒ 认变量名（031 的解析器）
    let src = "IDS0001:{\r\nw001 = 1\r\n\\CalcForm(w001)\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}/\r\n";
    let mut vm = vm_of(src);
    vm.start("IDS0001").unwrap();
    for _ in 0..10 {
        if vm.calc_form() {
            break;
        }
        vm.step().unwrap();
    }
    assert!(vm.calc_form(), "`\\CalcForm(w001)` 必须读到 1");
}

#[test]
fn calc_form_crosses_scenes_like_other_engine_state() {
    // 原版 `+0x0B08` 是 ADV 对象上的字段，换场景不清零。
    let src = "IDS0001:{\r\n\\CalcForm(1)\r\n\\Exit(0)\r\n}/\r\n\
               IDS0002:{\r\n@1(\r\n第二场\r\n@@)\r\n\\Exit(0)\r\n}/\r\n";
    let mut vm = vm_of(src);
    vm.start("IDS0001").unwrap();
    let _ = vm.step();
    vm.start("IDS0002").unwrap();
    assert!(vm.calc_form(), "换场景不该清掉 `+0x0B08`");
}

#[test]
fn icatch_selnum_paramwin_really_are_no_ops() {
    // 三条**确实**空转，Rust 不实现是正确的。这里钉住「不写状态、不产动作」。
    //
    // `\ICatch`   一级 case 27 @ `0x420DDD` = `xor eax,eax`；status 0 → 默认槽
    // `\SelNum`   一级 `sub_4202B0` = 6 字节 `mov eax,1; retn`；status 12 → 默认槽
    // `\ParamWin` 一级 case 28 @ `0x420D33` = `mov eax,0x13`
    //
    // ⚠ `\ParamWin` 的二级 status 19 → slot 16 `sub_428FF0` 会写
    // `[+0x134]`/`[+0x8]` 等**表现层**状态机（`sub_425370(0)` + `sub_423FF0(10)`），
    // 那属于「打开参数窗口」的演出，本 crate 不持有窗口，故如实记 `Other`。
    // ⚠ `\ParamWin` 已由 `Action::ParamWin` 专用变体承接（不是 `Other`），
    // 所以这里只钉 `\ICatch` / `\SelNum` 两条 —— 它们才是真正没有变体的。
    for cmd in ["\\ICatch(1)", "\\SelNum(3)"] {
        let src = format!("IDS0001:{{\r\n{cmd}\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}}/\r\n");
        let mut vm = vm_of(&src);
        vm.start("IDS0001").unwrap();
        match vm.step().unwrap() {
            Action::Other { name, .. } => {
                let want = cmd.trim_start_matches('\\').split('(').next().unwrap();
                assert_eq!(
                    name.to_ascii_uppercase(),
                    want.to_ascii_uppercase(),
                    "{cmd} 应记进 Other"
                );
            }
            other => panic!("{cmd} 应当是 Other，实际 {other:?}"),
        }
        // 不许偷偷改状态
        assert!(!vm.calc_form(), "{cmd} 不该动 `+0x0B08`");
    }
}

#[test]
fn font_clear_is_idempotent_so_recording_it_as_other_loses_nothing() {
    // `\FontClear` 的原版净效果 = 「用当前字体状态重刷文字层」，**幂等**：
    // 一级 case 34 @ `0x420DB3` 不取参数，二级 slot 22 @ `0x4276DD` 把
    // `[+0x25CD]` 读出来**又写回自己**（`sub_425370` 第一句
    // `0x42537A mov [esi+25CDh], al`），再 `CGMan::SetFont`+`ResetText`。
    //
    // 所以重刷前后字体与文本完全相同 ⇒ 本 crate（不持有文字层）里没有
    // 可观测对应物。这里钉「跑它不改变任何本 crate 能观测的状态」。
    let src = "IDS0001:{\r\nw001 = 42\r\n\\CalcForm(1)\r\n\\FontClear()\r\n\
               \\Chapter(1)\r\n@1(\r\n占位\r\n@@)\r\n\\Exit(0)\r\n}/\r\n";
    let mut vm = vm_of(src);
    vm.start("IDS0001").unwrap();
    let mut acts = Vec::new();
    for _ in 0..20 {
        match vm.step().unwrap() {
            Action::Finished => break,
            a => acts.push(a),
        }
    }
    assert!(
        acts.iter()
            .any(|a| matches!(a, Action::Other { name, .. } if name.eq_ignore_ascii_case("FONTCLEAR"))),
        "`\\FontClear` 应当出现在 Other 里，实际 {acts:?}"
    );
    // 变量与 calc_form 状态都不受影响
    assert_eq!(vm.var("w001"), 42);
    assert!(vm.calc_form(), "`\\FontClear` 不该动 `+0x0B08`（那是 `\\CalcForm` 的事）");
}
