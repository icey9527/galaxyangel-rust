# 278 — Round124：修正 479B50 外层门极性（weapon.rs 三处）+ owner_type 真值对齐（docs/277）+ 反极性单测重写与回归

> 2026-12-26（Round124 / goal 第 12 轮，子代理 `fix-outer-ok-polarity`，树 `tree-135b6a18ab638727`）。**未 commit / 未 push**。
> 起点：`HEAD=8b54932`（`8b5493254b4291caccae74adb06b29d160817180`），开工 `git status --short` 为空。
> **未使用任何真实鼠标/键盘自动化**；只跑离线单测、`cargo check/build`、release exe 自带 debug 沙箱/自动脚本（`GA_SHOT_DIR` GPU 回读）。
> 基线 release（重编前实测）：2026-12-26 01:53:16 / 10,906,624 B / `09D8E3CEB1543B601946CFC968094D3086EDE64B6ED7654D333FD4A6AD0041E2`。
> 本轮 release（最终重编后实测）：**2026-12-26 03:07:50 / 10,906,624 B / `9343F7C858B3F93CFACBAEE3F706D7CF79323D633EFCBE994B71C2E5BF14A038`**（同大小，mtime/SHA 已变；以 SHA 为准）。最终 release 是在注释打磨后重编的（见 §2.1 备注）；三条脚本回归 + gate 均对**这一份最终 exe**重跑。
> 改动文件：`apps/desktop/src/modes/slg/weapon.rs`、`apps/desktop/src/modes/slg/scene.rs`、`apps/desktop/src/modes/slg/weapon_shot.rs`、本文。未改验证脚本 / 台账 / 默认局路由 / 任何数值。
> 证据主源：`docs/277` §1.1/§1.3/§5.2 第 0 步（asm `0x479B7E..0x479BAF`）；`docs/231` §A（正确极性）。本轮直接复核 `reverse/ida_asm/GA_chs_window.exe.asm` 同段 11 行（见 §1.1），与 docs/277 逐字一致。

## 0. 结论（先看这里）

1. **三处 `outer_ok` 已按原版等价式改正**（`weapon.rs` 三处：WE200 `L1679-1682`、WE670/`ProfileFireControl` `L2190-2193`、WE202 `L2535-2538`）：
   `outer_ok = target_1192_positive || owner_type == 0x1001 || owner_type == 0x1005 || special_weapon64`。
   Rust 的 `target_1192_positive` 由调用方传 `units[target].alive`（true = 活着 = 原版 `target+1192 <= 0.0`）。
2. **`owner_type` 常量/字面量已按 docs/277 §1.3 真值对齐**（`unit+432` = pilot id 数字，不是 UN 类型码）：新增 `OWNER_TYPE_MU101=0x1002`、`OWNER_TYPE_MU201=0x2001` 与两个外层门豁免码常量；生产路径 5 处 `0x1000→0x1002`（MU101）、1 处 `0x2000→0x2001`（MU201）；切片单测夹具 MU100 `0x1000→0x1001`、MU102 `0x1000→0x1004`、MU104/105 `0x1000→0x1500`、MU201 `0x2107→0x2001`、MU101 `0x1000→0x1002`、MU103 保持 `0x1000`（补真值注释）。**没有为了让测试过而保留假值。**
3. **单测**：删除/重写 1 条反极性旧测试（`outer_gate_failures_are_counted_and_do_not_set_cooldown` → `outer_gate_dead_target_exempts_owner_0x1001_0x1005_and_special`）；**新增 7 条**（净 +6）：外层门活/死两侧、三处 `outer_ok` 各自的极性、WE100 夹具 MU100=0x1001 真值、`owner_type` 常量真值；另在 4 条既有 profile 表测试里各加 1 行夹具 `owner_type` 真值断言。
4. **回归全绿**：`cargo test -p desktop --bin desktop --offline` **1901 passed / 0 failed / 10 ignored**（基线 1895 → 净 +6）；`check_slg_m2_beam.py` **97/0**；`check_slg_hud.py` **102/0**；`check_slg_gate.py` **8/8 PASS**（含 behavior_evidence 21/21、input_audit 11/11、third_direction PASS）；三形态 `cargo check` exit 0（55/9/13 warnings，同基线）；`cargo build --release` exit 0（55 warnings）。
5. **默认局 0111/0121 行为与像素完全不变**：`0111 → Advance / frames=1806 / shots=5`，`0121 → Result / frames=2983 / shots=7`；0111 五图与 0121 六图（+result_01 由脚本钉住）哈希逐一与 docs/275 §4.3 基线相同。**未观察到台账漂移。**
6. **影响**：活目标下旧/新 `outer_ok` 都为 true（默认局全部走这一支）→ 零行为变化；仅“死目标 + `owner_type∈{0x1001,0x1005}` 或 `special_weapon64`”由旧误拒（`OuterGate`）改为放行（原版语义）；死目标 + 其它 owner_type 仍拒。MU100（`owner_type=0x1001`）对活目标不再被误拒，但**本轮没有把 MU100/WE100 接进默认局**，也没有运行时发弹证据（见 §4）。

## 1. 改动

### 1.1 三处 `outer_ok`（`weapon.rs`）

原版汇编本轮直接复核（`reverse/ida_asm/GA_chs_window.exe.asm`，与 docs/277 §1.1 引用一致）：

```
0x00479B7E: fld      dword ptr [ebp + 0x4a8]   ; a2+1192 死亡计时
0x00479B84: fcomp    dword ptr [0x4d41cc]      ; 0.0
0x00479B8C: test     ah, 0x41                  ; <=0 或 NaN
0x00479B8F: jne      0x479baf                  ; 活着 → 开火体
0x00479B94: mov      ax, word ptr [eax + 0x1b0]; owner+432 = owner_type
0x00479B9B: cmp      ax, 0x1001
0x00479B9F: je       0x479baf                  ; ==0x1001 → 开火体（豁免）
0x00479BA1: cmp      ax, 0x1005
0x00479BA5: je       0x479baf                  ; ==0x1005 → 开火体（豁免）
0x00479BA7: test     edi, edi                  ; edi = (weapon+64 == ctx+24)
0x00479BA9: je       0x47a471                  ; 否则 → ret
0x00479BAF: ...                                 ; 开火体
```

→ 原版等价式：`outer_ok = alive || owner_type == 0x1001 || owner_type == 0x1005 || special_weapon64`（活着谁都能打；死了才只有豁免码/特殊武器进得去）。

| # | 函数（`weapon.rs`） | 行（改后） | 改前 | 改后 |
|---|---|---|---|---|
| 1 | `WeaponFireControl::evaluate_candidate`（WE200） | `L1679-1682` | `alive && owner!=0x1001 && owner!=0x1005 && !special` | `alive \|\| owner==0x1001 \|\| owner==0x1005 \|\| special` |
| 2 | `ProfileFireControl::evaluate_candidate`（WE670 等 profile） | `L2190-2193` | 同上反极性 | 同上正极性 |
| 3 | `We202FireControl::evaluate_candidate`（WE202） | `L2535-2538` | 同上反极性 | 同上正极性 |

改后三处逐字相同（常量名见 §1.2）：

```rust
let outer_ok = inp.target.target_1192_positive
    || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1001
    || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1005
    || inp.special_weapon64;
```

改前三处逐字相同（反极性）：

```rust
let outer_ok = inp.target.target_1192_positive
    && inp.owner_type != 0x1001
    && inp.owner_type != 0x1005
    && !inp.special_weapon64;
```

- 门序不变：`outer_ok` 仍是第一道；`!outer_ok → RejectReason::OuterGate`，仍先于射程门/角度门；候选仍计入 `candidates_seen`；拒绝不写冷却、不扣燃料、不生成弹。
- 输入字段 `target_1192_positive` 的**名字保留**（避免动 5 处调用点与既有文档记号），但 doc 注释已写明：Rust 实传 `alive`，true = 活着 = 原版 `1192<=0`；名字里的 `positive` 指原版 `+1192` 死亡计时字段为正（已死）。调用点复核：`scene.rs` 5 处全部传 `alive`（`self.units[target_idx].alive` ×4、`mu101_alive` ×1），本轮未改这些传值。

### 1.2 `owner_type` 常量 / 字面量对齐 docs/277 §1.3

真值（docs/277 §1.3；`owner_type = unit+432` = pilot id 数字，经 `sub_431CB0` 去前 2 字符 `%x`；**不是** `unit+430` 的 UN 类型码）：

| 单位 | pilot | `owner_type` 真值 | 改前代码里的值 |
|---|---|---:|---:|
| MU100 | PI1001 | **0x1001** | 0x1000（WE100 夹具） |
| MU101 | PI1002 | **0x1002** | 0x1000（生产 5 处 + 夹具） |
| MU102 | PI1004 | **0x1004** | 0x1000（WE400 夹具） |
| MU103 | PI1000 | **0x1000** | 0x1000（值正确，注释说“未取证”→ 已更新） |
| MU104 / MU105 | PI1500 | **0x1500** | 0x1000（WE821 夹具） |
| MU201 | PI2001 | **0x2001** | 0x2000（生产 1 处）/ 0x2107（夹具 3 处） |

新增常量（`weapon.rs` `L1227/1229/1232/1234`，生产路径全部有使用，未新增 dead_code 警告）：

```rust
pub(crate) const OWNER_TYPE_MU101: u16 = 0x1002;
pub(crate) const OWNER_TYPE_MU201: u16 = 0x2001;
pub(crate) const OUTER_GATE_DEAD_TARGET_EXEMPT_1001: u16 = 0x1001;
pub(crate) const OUTER_GATE_DEAD_TARGET_EXEMPT_1005: u16 = 0x1005;
```

（其余单位只在切片单测夹具出现，用字面量 + docs/277 注释，并在单测里断言真值；避免为测试专用常量引入非测试构建的 dead_code 警告。）

逐处改动（改后行号）：

| 文件:行 | 场景 / 单位 | 改前 | 改后 |
|---|---|---:|---:|
| `scene.rs:3706` | `m1_real_drive_aw_weapons` WE200 owner MU101 | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `scene.rs:3843` | 同函数 WE202 owner MU101 | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `scene.rs:7605` | `ef_return_fire_step` WE670 owner MU201 | 0x2000 | `OWNER_TYPE_MU201` = 0x2001 |
| `scene.rs:8636` | `debug_m2approach_step` WE200 owner MU101 | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `scene.rs:8930` | 同函数 WE202 owner MU101 | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `weapon_shot.rs:1987` | WE200 弹体单测夹具 owner MU101 | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `weapon_shot.rs:2841` | WE202 弹体单测夹具 owner MU101 | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `weapon.rs:2609` | `we670_inputs`（WE670 / MU201） | 0x2107 | `OWNER_TYPE_MU201` = 0x2001 |
| `weapon.rs:2989` | `tests::straight_inputs`（WE200 / MU101） | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `weapon.rs:3572` | `we202_tests::straight_inputs`（WE202 / MU101） | 0x1000 | `OWNER_TYPE_MU101` = 0x1002 |
| `weapon.rs:4098` | `we672_profile_would_be_class_blocked_even_if_driven`（MU201） | 0x2107 | `OWNER_TYPE_MU201` = 0x2001 |
| `weapon.rs:4157` | `we100_inputs`（WE100 / MU100） | 0x1000 | **0x1001** |
| `weapon.rs:4521` | `profile_hit_fx_is_per_profile_we670_keeps_its_own_symbols`（MU201） | 0x2107 | `OWNER_TYPE_MU201` = 0x2001 |
| `weapon.rs:4586` | `we810_inputs`（WE810 / MU103） | 0x1000 | 0x1000（值不变；注释补 PI1000 真值） |
| `weapon.rs:5106` | `we400_inputs`（WE400 / MU102） | 0x1000 | **0x1004** |
| `weapon.rs:5590` | `we821_inputs`（WE821 / MU104、MU105） | 0x1000 | **0x1500** |

> 说明：`scene.rs` 的 5 处与 `weapon_shot.rs` 的 2 处是**生产路径**（前者驱动真机火控，后者是单测模块里的弹体夹具）。生产 `owner_type` 数值改动本身对默认局无行为影响：旧公式下 0x1000/0x1002/0x2001 都是“非豁免普通码”且活目标通过；新公式下活目标一律通过；死目标下 0x1002/0x2001 仍非豁免（仍拒）。真正改变语义的只有 §1.1 的极性。

### 1.3 注释 / 文档字符串同步（只改与 docs/277 不符的）

- `weapon.rs` 模块 doc `L34-37`：`target+1192>0`/`owner 类型 !=0x1001/0x1005` 的旧说法 → 改为原版“活着 **或** 0x1001/0x1005 **或** special 才进开火体；否则 ret”。
- `WeaponTarget::target_1192_positive`（`L1246-1250`）：写明 true = 活着 = 原版 `1192<=0`，字段名里的 positive 指死亡计时字段为正（已死）。
- `WeaponTickInputs::owner_type`（`L1284-1285`）与 `ProfileTickInputs::owner_type`（`L1873-1874`）：旧“单位类型字（UN1002=0x1000 / UN2107=0x2107，不等于 0x1001/0x1005）” → “`owner_type` = `unit+432` = pilot id 数字；0x1001/0x1005 是外层门对死目标的**豁免码**，不是拒绝名单”。
- 三处 `outer_ok` 上方注释：写明原版 asm 区间与等价式、Rust 传值口径。
- 夹具注释：`we100_inputs`（0x1001 = PI1001）、`we400_inputs`（0x1004 = PI1004）、`we821_inputs`（0x1500 = PI1500）、`we810_inputs`（PI1000 → 0x1000，旧“未取证”已补全）、`we670_inputs`（0x2001 = PI2001）、`straight_inputs` ×2（0x1002 = PI1002）。

### 1.4 单测改动（`weapon.rs`）

**重写 1 条（旧反极性测试）**：`tests::outer_gate_failures_are_counted_and_do_not_set_cooldown`（旧 L3218-3239）删除，改为
`tests::outer_gate_dead_target_exempts_owner_0x1001_0x1005_and_special`（`L3328`）：
- 旧 4 例 → 新语义：① 旧“死目标（默认 owner 0x1000）→ OuterGate”：移到新测试 `outer_gate_dead_target_with_ordinary_owner_type_is_rejected`（死目标 + 0x1002/0x1000/0x1004/0x1500/0x2001/0xFFFF → `OuterGate`、候选计数 1、不写冷却）；②③④ 旧“活目标 + 0x1001 / 0x1005 / special → OuterGate”是反极性：改为**死目标** + 0x1001 / 0x1005 / special → 过外层门（用射程外目标 100.0 让它停在 `Range`，证明确实是“过了外层门”而不是“没到外层门”）。

**新增 7 条**（净 +6）：

| 测试（`modes::slg::weapon::…`） | 行 | 钉什么 |
|---|---:|---|
| `tests::owner_type_constants_match_docs277_truth` | `L3313` | `OWNER_TYPE_MU101==0x1002`、`OWNER_TYPE_MU201==0x2001`、豁免码 0x1001/0x1005；`we670_inputs`/`straight_inputs` 夹具真值 |
| `tests::outer_gate_dead_target_exempts_owner_0x1001_0x1005_and_special` | `L3328` | 重写旧反极性测试：死目标 + 0x1001/0x1005/special → 过外层门（`Range`，非 `OuterGate`） |
| `tests::outer_gate_alive_target_passes_for_any_owner_type` | `L3356` | **活目标任何 owner_type 都过外层门**：0x1001/0x1005/0x1002/0x1000/0x1004/0x1500/0x2001/0xFFFF × special∈{false,true} → `reject=None && would_fire`（WE200） |
| `tests::outer_gate_dead_target_with_ordinary_owner_type_is_rejected` | `L3382` | **死目标普通 owner_type 被拒**：6 个普通码 → `OuterGate`、不写冷却（WE200） |
| `tests::we670_outer_gate_polarity_matches_original_479b50` | `L2858` | 第二处 `outer_ok`（`ProfileFireControl`）：活目标 5 个 owner×2 special 全过；死目标普通拒、0x1001/0x1005/special 放行；夹具真值 0x2001 |
| `we202_tests::we202_outer_gate_polarity_matches_original_479b50` | `L3630` | 第三处 `outer_ok`（`We202FireControl`）：同上；夹具真值 0x1002 |
| `we100_tests::we100_mu100_owner_type_is_0x1001_and_outer_gate_matches_original` | `L4356` | WE100 夹具 MU100=**0x1001**（不是 0x1000）：活目标 → 实发；死目标 + 0x1001 → 仍实发（豁免）；死目标 + 0x1002 → `OuterGate` |

**既有测试加夹具真值断言（不新增测试）**：
`we100_tests::we100_profile_matches_real_table`（0x1001）、`we810_tests::we810_profile_matches_real_table`（0x1000）、`we400_tests::we400_profile_matches_real_table`（0x1004）、`we821_tests::we821_profile_matches_real_table`（0x1500）各加 1 条 `assert_eq!(weXXX_inputs(..).owner_type, 真值, "docs/277 §1.3…")`。

## 2. 回归（新 release 实跑）

### 2.1 单测 / 三形态 / 构建 / release

| 项 | 结果 | 日志 |
|---|---|---|
| 改后全量 `cargo test -p desktop --bin desktop --offline` | **1901 passed / 0 failed / 10 ignored**（最终源码重跑 119.35s；基线 1895 passed → **净 +6**） | `_tmp/round124_full_test_final.log`（首次全量 `_tmp/round124_full_test.log` 亦 1901/0/10） |
| 定向 `cargo test -p desktop --bin desktop --offline outer_gate -- --nocapture` | **6 passed / 0 failed**（1905 filtered） | `_tmp/round124_targeted_outer_gate.log` |
| 定向 `owner_type` | 4 passed / 0 failed | 同上命令输出 |
| 定向 `profile_matches_real_table` | 6 passed / 0 failed | 同上命令输出 |
| `cargo check -p desktop --offline` | exit 0；**55 warnings**（同基线，无新增） | `_tmp/round124_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0；**9 warnings**（同基线） | `_tmp/round124_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0；**13 warnings**（同基线） | `_tmp/round124_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | exit 0；Finished release in 37.97s；55 warnings；新 exe **2026-12-26 03:07:50 / 10,906,624 B / `9343F7C858B3F93CFACBAEE3F706D7CF79323D633EFCBE994B71C2E5BF14A038`**（基线 10,906,624 B / `09D8E3CE…`，同大小、SHA 变） | `_tmp/round124_build_release.log` |

`git diff --check` 通过；未做全仓 `cargo fmt`；改动仅 3 个 Rust 源文件 + 本文。

> 构建备注：首次 release 重编得到 `02:48:18 / 288C2EF1…`；随后只改 `weapon.rs` 两处注释措辞（`RejectReason::OuterGate` 的 doc 与模块 doc，不改代码、不改行数、不改任何测试断言），cargo 重新链接后 exe 变为 **`03:07:50 / 9343F7C8…`**（同大小 10,906,624 B）。之后三条脚本与 gate 均对最终 `9343F7C8…` 重跑、全量单测与三形态 `cargo check` 也对最终源码重跑（55/9/13 warnings，exit 0），结果同表；两次二进制在默认局 0111/0121 的 outcome/frames/shots 与全部截图哈希上完全一致。

### 2.2 脚本回归

| 脚本 | 结果 | 日志 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 97，失败 0**，exit 0；日志 sha256 前缀 `9343f7c858b3f93c…` 对应最终 exe | `_tmp/round124_check_slg_m2_beam.log`、`_tmp/m2_selftest/` |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0 | `_tmp/round124_check_slg_hud.log` |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（slg_m2_beam_selftest / slg_hud_selftest / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/round124_check_slg_gate.log`、`_tmp/slg_gate/` |

- `behavior_evidence`：**21 passed / 0 failed**；`input_audit`：**11 passed / 0 failed**；`hud_fade_unit` 1、`hud_unit` 8、`rat_clock_unit` 1；`third_direction.py --strict`：PASS（“方向 ③ 全部已登记”）。
- **台账漂移：未观察到**。`git status --short` 只有 `weapon.rs`、`scene.rs`、`weapon_shot.rs` 三项 M（加本文 ??）；未改任何台账 / 验证脚本 / 默认局路由文件。
- 备注：首次直接运行 `check_slg_m2_beam.py` 时，脚本 5 个 case 与 97/0 断言已全部跑完，但末尾打印 `✅` 时因当前 PowerShell 管道默认 GBK 编码报 `UnicodeEncodeError`（exit 1，纯终端编码问题）；设 `PYTHONIOENCODING=utf-8` 重跑后 exit 0。`check_slg_gate.py` 自身为子进程设了 UTF-8，不受影响。

### 2.3 0111 / 0121 默认局逐项同哈希

新 release 实跑（`check_slg_m2_beam.py` 的默认 case；截图 SHA-256 前 16 位）：

| 路线 | 实测结果 | 与 docs/270 / 274 / 275 §4.3 基线 |
|---|---|---|
| 0111 `--debug slg --payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5` | 同 outcome / frames / shots |
| 0121 `--debug slg --payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) phase=Done frames=2983 shots=7` | 同 outcome / frames / shots |

**0111 五图**（`_tmp/m2_selftest/default/`）：`01=E66A19EBB786A1DA` / `02=62D46DAD91007D16` / `03=C195789FE8361E55` / `04=54D93D195E9C9AAD` / `05=2241F28C4B424F14` —— **逐一与 docs/275 §4.3 相同**。

**0121**（`_tmp/m2_selftest/result0121/`）：`01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` / `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5`；`result_01` 由脚本 `expect_hash` 钉住并 PASS —— **与 docs/275 §4.3 相同**。

→ 0111/0121 行为与像素逐项未变（与 docs/277 §1.1 的预期一致：默认局目标始终活着，`outer_ok` 改前改后都为 true）。

## 3. 影响分析

| 情形 | 旧 `outer_ok` | 新 `outer_ok` | 是否变化 |
|---|---|---|---|
| 目标活着（任意 owner_type、任意 special） | true | true | **不变**（默认 0111/0121 全部走这一支；活目标原先被 `owner_type==0x1001/0x1005` 或 special 误拒的 bug 已修） |
| 目标已死 + `owner_type==0x1001`（MU100） | false → `OuterGate` | **true** | **变了**：现在可进开火体（原版豁免；docs/277 的阻塞 A） |
| 目标已死 + `owner_type==0x1005` | false | **true** | **变了**：原版豁免 |
| 目标已死 + `special_weapon64`（`weapon+64==ctx+24`） | false | **true** | **变了**：原版豁免 |
| 目标已死 + 其它 owner_type（0x1002/0x1000/0x1004/0x1500/0x2001/…） | false | false | 不变 |

- **默认 0111/0121 无行为变化**：`scene.rs` 的 WE200/WE202 驱动外层还有 `state != 0 && target_alive`，WE670 有 `mu101_alive && mu201_alive`；默认局从未对死目标调用 `evaluate_candidate`，且活目标新旧都为 true。截图哈希与 outcome/frames/shots 已实证不变。
- **对 MU100/WE100 的意义**：`we100_inputs` 旧夹具填 0x1000 是假值；按真值 0x1001 后，旧极性下活目标会被误拒（`OuterGate`），新极性下活目标放行——这正是 docs/277 阻塞 A 的修复。但**本轮只修门与真值，不接默认局**；MU100 在默认 0111 里仍然不参战（时间线阻塞 B 未动）。
- **没有调数值、没有放宽断言**：除极性、owner_type 真值与对应测试/注释外，其余逻辑与常量逐字未动。

## 4. 限制 / 未证 / 明确未做

1. **没有运行时发弹证据**：本轮只跑离线单测 + release exe 的既有 debug 沙箱自动脚本；未接入 MU100/WE100 运行态，没有原版或 Rust 的“MU100 对活目标真发 WE100”日志。原版汇编/真表链的证据来自 docs/277（本轮复核了 asm 门段，未重跑 IDA 伪 C/真表探针）。
2. **未改默认局**：`M1_REAL_AW_WEAPONS`、默认 0111/0121 流程、停点/时间线/占位让位均未动；本轮不声称 MU100 可玩。
3. **未改 docs/230、docs/245、docs/276 的旧“拒绝 0x1001/0x1005”表述**（历史轮次文档，已被 docs/277/278 推翻；按 lead 指示不跟随、不扩散，本轮只在本文记录更正）。`docs/230` 中旧测试名 `outer_gate_failures_are_counted_and_do_not_set_cooldown` 已不存在。
4. **字段名 `target_1192_positive` 保留**：为免扩大改动面未重命名；语义已在 doc 注释与单测中钉死（true = 活着）。若后续要改名，应另轮全量替换并同步文档记号。
5. **未用 CUA / 真实鼠标键盘**：没有任何 UI 自动化；`GA_SHOT_DIR` 的 PNG 由 release exe 自带 `--debug slg` 自动脚本输出。
6. **未 commit / 未 push**。

## 5. 证据索引

- 本文件 `docs/278-Round124-修正479B50外层门极性-owner_type真值对齐-反极性单测重写与回归.md`。
- 代码：`apps/desktop/src/modes/slg/weapon.rs`（三处 `outer_ok`、常量 `L1227-1234`、单测 `L2858/3313/3328/3356/3382/3630/4356`）、`scene.rs`（`L3706/3843/7605/8636/8930`）、`weapon_shot.rs`（`L1987/2841`）。
- 原版证据：`reverse/ida_asm/GA_chs_window.exe.asm` `0x00479B7E..0x00479BAF`（本轮直接读）；`docs/277` §1.1/§1.3/§5.2；`docs/231` §A。
- 回归日志：`_tmp/round124_full_test_final.log`、`_tmp/round124_targeted_outer_gate.log`、`_tmp/round124_check_default.log`、`_tmp/round124_check_nodefault.log`、`_tmp/round124_check_slgreal.log`、`_tmp/round124_build_release.log`、`_tmp/round124_check_slg_m2_beam.log`、`_tmp/round124_check_slg_hud.log`、`_tmp/round124_check_slg_gate.log`、`_tmp/slg_gate/`、`_tmp/m2_selftest/`。
- 基线对照：`docs/275` §4.3（0111 五图 / 0121 六图哈希、outcome/frames/shots）。
