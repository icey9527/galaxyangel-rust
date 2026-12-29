# 114 — 读档落点：`this+442`、`var1`/`var2` 与原版续播对齐

> 轮次：`fix-load-resume`（基于 `0172019`）。`docs/112` §8 缺口 3「`SCE_OFFSET[CODE] → this+442`
> 是否用于 `.scn` 内续播未核实」由本文关闭。
> 证据全部来自 `reverse/ida_pseudo/GA_chs_window.c`（下称「伪 C」）与 22 份真实存档
> `D:\ga\save\*.sav`、`D:\ga\save1\*.sav`（只读）。

## 1. 一句话结论

**`this+442` 不是字节偏移 442，而是伪 C 的 `*((_DWORD *)this + 442)` = 字节 `this+0x6E8` = `this+1768`：
脚本解释器的字节 PC。** 原版读档**不是**从 `.scn` 开头起播：

| 存档 | `var2` | 实际续播点 | `w101 → id.tbl` |
|---|---|---|---|
| `save/ga01`（大档，62385 B） | `0130.scn @ 2473` | `0130.scn` 第 169 行 `\Speaker(099)` → 首屏「明白！」 | w101=102 → `0120.scn`（**另一个文件**） |
| `save/ga09` | `9360.scn @ 1149` | `9360.scn` 第 71 行 `\Speaker(007)` | w101=9304 → `9340.scn` |
| `save1/ga05`（小档，881 B） | 空 | `0260.scn` 的 `IDS0241` 场景块（@2803） | w101=241 → IDS0241 |

- **大档**（`var2` 非空）：`sub_41C920` 把 `var2` 头里的**文件名 + 字节 PC** 原样写回
  `this+1500` / `this+1768`（伪 C L22823/L22828），再从 PC 所在行续播。
- **小档**（`var2` 为空）：`sub_41C250` 走 `w101 → id.tbl[ID_%04d].FILENAME / CODE →
  SCE_OFFSET[CODE] → this+1768`（伪 C L22415-22458）。22/22 真实样本的
  `SCE_OFFSET[CODE]` 都精确指向该 `.scn` 里的 `IDSxxxx:{` **场景头**（如 `save1/ga05` 的
  `0260.scn@2803 = IDS0241:{`，不是文件头），所以小档从 **CODE 对应场景**起播，
  不是我方之前的 `start_first()`（文件第一个场景）。
- 原版**从不**凭 `w101` 决定大档的文件名；`w101` 只在小档（无 `var2`）与
  「新游戏」路径（`sub_41C250`）上使用。

## 2. `this+442` 就是 `this+1768`（字节 PC）

所有写入点（伪 C 行号）：

| 行 | 函数 | 作用 |
|---:|---|---|
| L22214 | `sub_41BF00`（构造）| `this[442] = 0` |
| L22458 | `sub_41C250`（小档/新游戏）| `this[442] = CIdxRead::GetIntFromKey(SCE_OFFSET 表, CODE)` |
| L22828 | `sub_41C920`（大档读档）| `this[442] = v65[88]`（= `var2` 头 +0x15C） |
| L23412-23445 | `sub_41DD70`（读一行）| `this[442]` 逐字节前进，遇 CRLF 跳出 → 指向**下一行行首** |
| L24266 | `sub_41EF20`（跳过块后找下一个 `ID` 行）| 归零后重扫 |
| L24164 | `sub_41EC60`（弹出 `<` 返回帧）| 从帧 +264 恢复字节 PC |
| L24405-24406 | `sub_41F1D0`（`<` 压帧）| 帧 +264 = 当前 PC；+268 之后是 buffer 指针（只在内存） |
| L24368 | `sub_41F0A0`（`>` 跳转）| `SCE_OFFSET[当前文件段][标签]` → `this[442]` |

`sub_41C920` 的 L22828 与 `sub_41D340` 的 L23056（`v47[88] = this[442]`）是同一字段的读/写两端；
`sub_41DD70` 的 L23416 起就是用它做 `buffer + PC` 的取行指针（`this+1764` = buffer 基址、
`this+1772` = 末尾）。跳转/返回也直接改它（`sub_41EC60` / `sub_41F0A0`），
所以它是**字节 PC**，不是缓存或别的偏移。

> 伪 C 里 `*((_DWORD *)this + 442)` 的 442 是 **dword 下标**（= 1768 字节），
> 不要和 `this+442` 字节偏移混。`docs/112` L123/L131 的写法沿用了这个歧义，本文更正。

## 3. 两条路的选择：`sub_42B730`（伪 C L33133-33173）

```c
if ( *(_DWORD *)(a2 + 12) /* 读档标志 */ && v12 /* SaveData.record 的 var2 指针 */ )
{
  if ( sub_41C920(this + 5) ) { ... return; }            // 大档：var2
  sub_42A670(this + 3406, a2, this + 5, this);            //   再用 var1 还原场景对象
}
else
{
  if ( sub_41C250(this + 20) ) { ... return; }            // 小档/新游戏：w101 → id.tbl → SCE_OFFSET
  sub_422560(this + 3406, a2, this + 5, this);
  this[4] = 1;
}
```

`v12` 是 `sub_412600(本地记录 ← SaveData.record)` 拷贝里 `record+444`（= `var2` 这个 CMem 的
数据指针，见 `sub_41BE00` 的 `a2[111]`/`a2[112]`）。所以判据是「读档 && `var2` 非空」。

## 4. `var2` = 脚本解释器续播状态（380 B 头 + `count×268` B 回跳帧）

写：`sub_41D340`（伪 C L23033-23177，由 `sub_4290F0` 在打开存档界面时调用，
`sub_41D340(this+24)` → 之后 `sub_42ABD0`）。
读：`sub_41C920`（L22673-22979）。

| `var2` 偏移 | 长度 | 源/去处（`this` = 解释器子对象） | 含义 |
|---:|---:|---|---|
| +0x000 | 2 | `this+470` | BGM 槽 index |
| +0x002 | 84 | `this+816`（7×12） | SE 槽状态 |
| +0x058 | 260 | `this+1500` | **当前 `.scn` 文件名**（NUL 结尾） |
| +0x15C | 4 | `this+1768` | **字节 PC**（`this[442]`） |
| +0x160 | 4 | `this+2824` | 保留（我方不消费） |
| +0x164 | 4 | `this+2844` | 保留 |
| +0x168 | 1 | `this+904` | 保留 |
| +0x16C | 4 | `this+2820` | 保留 |
| +0x174 | 4 | `this+2816` | 回跳帧数 `count` |
| +0x178 | 4 | `this+900` | 保留 |
| +0x17C | count×268 | `this+2812` 的 540 B 帧 → 只存前 268 B | `[文件名 260B][PC u32]`（`sub_41F1D0`：`v4`+264=PC；`sub_41D340` L23080-23093 摘出；`sub_41C920` L22945-22970 还原并 `sub_42B3A0` 重载每个文件） |

真实样本（只读探针 `_tmp/fix-load-resume/probe2.txt`）：6 个带 `var2` 的档全是
`count=0`、`var2=380 B`；结构/偏移由 `fmt-save/src/resume.rs` 的 `ResumeState` 解析。

## 5. `var1` = 61124 B 的 ADV 场景对象运行时快照

- 写：`sub_42ABD0`（伪 C L32614-32786，`sub_4290F0` 里紧跟 `sub_41D340` 之后调用）：
  `CMem::Alloc(v36, 0xEEC4)` = **61124 B**；`v3 = v37` 填
  `this+304/308`、`this+356..`（0xAF）、`this+532..`（0x28）、`this+572..`（0x116）、
  `this+852..`（0x2248）、`this+9677..`、`this+61552..`、`this+9900` 的 **0xC9AC = 51628 B**
  history 区（L32723）等，最后 `CMem::operator=(SaveData.record+412, v36)`（L32777）。
  即 **不是紧凑 backlog 列表**，是引擎 scene 对象内存快照（其中含 17×516 的文本页区与
  history 区，GBK 文本肉眼可见）。
- 读：`sub_42A670`（L32372-32547：`v8 = v38` 即 `var1` 数据；按 `v8+9284/9288/9292/...`、
  `v8+9496` → `this+9900` 逐段还原场景对象）。同时 `sub_415B00`（LoadSlot，L16993-17050）
  把 `SaveData.record` 拷进 `engine[776]+172` 并**清零 `engine[776]+748` 的 0xC9AC 区**
  （L17045）——读档先清 history 再靠 `var1` 还原。
- 我方（窗口/文本页/history 是我方自有结构，没有这张内存布局）**无法原样还原 `var1`**：
  读档时不消费它（文案回归、backlog 仍为空）；存盘仍写空 `var1/var2`。
  > ★ 2026-12-18 **docs/138 更正**：上面「读→写保留正确」的前提不成立 —— 读过档后再存盘，
  > 若快照原样克隆 `SaveData`，`var1/var2` 是**第一次读档**的页/PC（原版由 `sub_42ABD0`
  > 在 ADV 离场时用当前现场重写）。现已由快照清空 `var1/var2`（见 docs/138）；
  > live 捕获 `sub_42ABD0` 仍未移植，故新档仍走小档 `w101 → id.tbl → CODE`。
  ⚠ 不能只写 `var2` 不写 `var1`：原版见到 `var2` 非空就会走 `sub_41C920 → sub_42A670`，
  而 `var1` 空会让场景对象还原失败（`sub_42A670` L32443-32450 直接返回 0）。

## 6. 我方实现（本轮改动）

| 文件 | 改动 |
|---|---|
| `crates/scn-parser/src/ast.rs` | `Script.line_starts`（行首偏移，char 口径 = Latin-1 字节口径）、`Script.byte_len`、`Script::line_at_byte`；`Scene.stmt_lines` |
| `crates/scn-parser/src/parser.rs` | `split_lines` 同时给出**原字节口径**行首（不能用 UTF-8 `String` 下标：GBK 映射后一个原字节是 1 char = 2 UTF-8 字节）；`parse_body` 记录每条摊平指令的源码行（`[` 记 `[` 行、对白块 `@1(` 行、选项块 `@(ss` 行） |
| `crates/rt-vm/src/instr.rs` | `Program::compile` 用 `Scene.stmt_lines` 填满 `Addr.line`（原来只有 Dialogue/Choice 有行号） |
| `crates/rt-vm/src/vm.rs` | `Vm::start_at_line(scene, line)`：取 `Addr.line != 0 && <= line` 的最后一条指令为 pc（无则 0）；`Vm::current_line()` |
| `crates/fmt-save/src/resume.rs` | `ResumeState::parse / script_name / pc / frames / to_bytes`、`build_resume_header`、`ResumeFrame`、偏移常量 |
| `apps/desktop/src/modes/title/saveload/resume_plan.rs` | `resume_plan(progress)`：`var2` 合法且脚本存在 → `SavedState{pc}`；否则 `script_for_save`（w101→id.tbl）精确命中 → `SceneBlock{scene_id=CODE}`；否则 `ChapterHead` 回退 |
| `apps/desktop/src/adv_driver.rs` | `start_at_line(scene,line)`、`current_line()`、`pc()` |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvSession::start`：先 `resume_plan`；`resolve_resume_point(plan, &parsed)` → `var2.pc → line_at_byte → 覆盖场景` → `start_at_line(scene,line)`；小档 → `start(CODE)`；仅回退/`--script` 覆盖时才 `start_first()`。`--script` 覆盖脚本时忽略 `var2.pc`（PC 属于另一份脚本） |

未改 `apps/desktop/src/modes/title/mod.rs`。

## 7. 新测试（钉住哪个决策）

- `adv_driver::resume_tests::real_large_save_resumes_from_var2_filename_and_byte_pc`：
  真档 `save/ga01.sav` → `var2=0130.scn@2473`（w101=102 指向 `0120.scn`）→
  `0130.scn` 第 169 行 → `IDS0103` → `start_at_line` 得 `pc=104`、`current_line=169`，
  首屏「明白！」/speaker 99；对照 `start_first()` 首屏不同。
- `adv_driver::resume_tests::real_small_save_starts_at_code_scene_not_first_scene`：
  真档 `save1/ga05.sav`（无 var2）→ `resume_plan` = `SceneBlock{IDS0241,241}` / `0260.scn`
  → `start("IDS0241")`（不是 `start_first()`：0260.scn 第一个场景 ≠ IDS0241）→
  首屏「那好吧。/ 塔克特，我现在说明一下现状与作战目标。/ 你好好听着。」/speaker 7。
- `modes::adv::resume_point_tests::*`（6 条，合成脚本）：`SavedState` → `(场景, 行)`；
  正文行内的 PC 归到该行不跳场景；第二场景的 PC 选第二个场景；`SceneBlock` → `(CODE, None)`；
  `ChapterHead` → `None`；超范围 PC → `None` 不 panic。
- `modes::title::saveload::resume_plan::tests::*`（4 条）：var2 压过 w101；空 var2 → CODE 场景块；
  var2 指向不存在的脚本 → 回退 w101；全 0 标记仍报错。
- `fmt_save::resume::tests::*`（4 条）：var2 头/帧读写偏移与往返、短/空 var2、坏 count 不越界。
- `rt_vm::resume_at_line_tests::*`（4 条）：行→pc 映射（含对白块内行回到 `@1(` 指令、第二场景、未知场景报错）。
- `scn_parser::position_tests::*`（4 条）：行首偏移按原字节（含 GBK 字节流）、`stmt_lines` 与摊平顺序一致、
  `byte_len` 越界返回 None。

## 8. 变异验证（手工）

1. 把 `resolve_resume_point` 的 `SavedState` 分支改成 `None`（等于忽略 var2 → `start_first()`）⇒
   `real_large_save_resumes_from_var2_filename_and_byte_pc` 的 `current_line == Some(169)`/首屏「明白！」
   转红（`start_at_line` 仍可直接调用的那条单测不依赖本函数；`resume_point_tests` 的 3 条 SavedState
   断言同时转红）。
2. 把 `resume_plan` 的 var2 分支删掉（总走 `script_for_save`）⇒
   `var2_wins_over_w101_even_when_w101_points_elsewhere`（0130.scn ≠ 0120.scn）与
   `real_large_save_resumes_from_var2_filename_and_byte_pc` 的 `assert_eq!(state.script_name(), Some("0130.scn"))`
   仍绿但 `resume_plan` 相关断言转红。
3. 把 `Vm::start_at_line` 的 `rposition` 换成 `unwrap_or(0)`（总从场景头起）⇒
   `real_large_save_...` 的 `pc == 104` / `current_line == 169` 与
   `resume_point_tests::saved_state_pc_maps_to_line...` 转红。
4. 把小档的 `SceneBlock` 改回 `ChapterHead`（`start_first()`）⇒
   `real_small_save_starts_at_code_scene_not_first_scene`（首屏 / current_scene）与
   `empty_var2_falls_back_to_w101_scene_block_code` 转红。
5. 把 `split_lines` 的行首改回 `String` 字节下标（GBK 映射后 2 字节/char）⇒
   `line_starts_are_byte_offsets_into_the_original_script` 与 `parse_bytes_with_gbk_reports_raw_byte_offsets` 转红。

## 9. 未修 / 缺口（如实）

1. **`var1` 不消费也不写**（见 §5）：读档后 Backlog（回看）仍为空，历史区的
   `sub_41D340 → sub_42ABD0 → sub_41C920 → sub_42A670` 还原链没有对应实现。
2. **存盘不写 `var2`**：因为 `var1` 写不出来（§5 的 ⚠），只写 `var2` 会让原版读
   我方存档时走大档分支而 `var1` 为空。故存盘仍写空 `var1/var2`，原版读我方存档
   走 `sub_41C250` 小档路径（w101 → CODE 场景块），不会崩。要给原版写 `var2`，
   必须先能把 `var1` 的 61124 B 快照按 `sub_42ABD0` 布局写出来——未做。
3. **已实现**（docs/122、290）：`var2` 的 BGM 与 7 个 SE 槽按门卫重开；即使 `var1`
   缺失或页空，也恢复音频、说话人和对话类型。未识别的保留字段仍原样保留。
4. **已实现**（docs/290）：`var2` 的回跳帧按栈底到栈顶接入 `Vm::call_stack`，坏帧跳过，
   超深保留栈顶。真实 6 个大档 `count` 全为 0，非空栈由合成用例覆盖。
5. 两个真实样本的字节 PC 落在**行中间**（`save1/ga07` 在 `\Speaker` 参数的最后一个数字前、
   `save1/ga11` 在 `flg...` 条件行第 3 个字节）——原因未查清（原版 `sub_41DD70` 只会
   把 PC 停在行首；推测与这两份档的生成环境/脚本版本有关）。我方统一取「包含该字节的
   那一行」= `line_at_byte`，再取「起始行 `<=` 该行的最后一条指令」；对
   `ga11` 这类行内 PC 会从条件块的 `JumpIfFalse` 重新求值（而非原版从半个 token 读行）。
6. 既有缺口不变：`sub_4110C0`（战斗结算 `head[2..6]`）、尾部 `word/byte` 未镜像；
   `w` 赋值覆盖问题（读档 `restore_save_mirror` 后从续播点执行脚本，原版同样会让
   续播点之后的赋值覆盖 `w`；续播点之前的赋值不再执行，与原版对齐）。
