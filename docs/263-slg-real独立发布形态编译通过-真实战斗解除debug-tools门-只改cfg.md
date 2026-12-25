# 263 — slg-real 独立发布形态编译通过：真实战斗解除 debug-tools 门（只改 cfg，不改行为/数值）

> **结论：`cargo check --offline -p desktop --no-default-features --features slg-real` exit 0。**
> 只把「默认可玩流程真实战斗」实际用到的 18 处 `#[cfg(feature = "debug-tools")]` 门改成
> `#[cfg(feature = "slg-real")]`（含 lead 已做的 6 处，保留）；**没有搬代码、没有改任何行为/数值/断言/日志**；
> **未重编默认 release**，`target\release\desktop.exe` 保持基线 `4D4C69F0…`（10,854,400 B / 16:26:45，改前改后同指纹）。
> HEAD=`499d397668064ed19e7c4bb140469f1ef511f82b`；**未 commit / 未 push**。
> 零真实鼠标/键盘自动化；gate 脚本按仓库既有方式启动未改动的 release exe 自测。
>
> 前置：`docs/254`（`slg-real` 层）、`docs/258`（默认局 WE670 还击）、`docs/230`/`docs/232`/`docs/245`（weapon / weapon_shot / WE670）。
> 证据目录：`_tmp/r102/`（三条 check 日志、独立构建日志、指纹、字符串对照）；gate 日志见 `_tmp/slg_gate/`、`_tmp/m2_selftest/`、`_tmp/slg_hud_selftest/`。

---

## 0. 一句话

`slg-real` 是比 `debug-tools` 更窄的一层：**带真实战斗、不带调试入口**。此前真实战斗的一部分
（WE670 还击、`weapon`/`weapon_shot` 火控与实弹模块、真实包围球）仍被 `debug-tools` 门着，导致
`--no-default-features --features slg-real` 编不过。本轮把默认局真实对实际用到的项改挂 `slg-real` 门；
`debug-tools ⇒ slg-real`，所以默认构建的项集合**完全不变**；不带任何 feature 的旧形态（`--no-default-features`）
也仍能编。三条 check 全 exit 0；默认构建 `cargo test` 1844 passed / 0 failed / 10 ignored；
三个 gate 脚本 61/0、102/0、8/8。另外在**独立 target 目录**实测了 slg-real-only 的 release 构建能产出 exe
（9,809,920 B / `1685FE03…`）——**只到编译级 + 静态字符串证据，运行级未验**。

---

## 1. 形态与目标（`apps/desktop/Cargo.toml`）

| 形态 | 命令 | feature 集合 | 说明 |
|---|---|---|---|
| 开发 / 默认（不动） | `cargo check -p desktop` / `cargo test -p desktop` | `default = ["debug-tools"]`，`debug-tools = ["slg-real", "rt-gfx/debug-tools"]` | 含调试入口 + 真实战斗；本轮**行为不变** |
| **slg-real-only（本轮目标）** | `cargo check --no-default-features --features slg-real` | `slg-real = []` | 真实战斗，无 `--debug` / `--cam-script` / `--slg-preview` 调试入口 |
| 无真实战斗旧形态（不动） | `cargo check --no-default-features` | 空 | 仍须可编 |

目标（全部达成）：上表三条 `cargo check` exit 0；默认 `cargo test` 不降；三个 gate 脚本通过；
独立 target 目编译 slg-real-only release exe 成功；默认 release 二进制**不重编、不覆盖**。

---

## 2. 改动清单：18 处 cfg 门，`debug-tools` → `slg-real`，仅此而已

`git diff --stat` = **3 files changed, 18 insertions(+), 18 deletions(-)**。逐行都是单 token 替换
`#[cfg(feature = "debug-tools")]` → `#[cfg(feature = "slg-real")]`；无其它改动。
「位置」= cfg 属性所在行（被门住的项在下一行，括注项的行号）。

| # | 位置（cfg 行 → 项 / 行） | 项 | 为什么默认局真实战斗要用它 | 来源 |
|---|---|---|---|---|
| 1 | `apps/desktop/src/modes/slg/mod.rs:32` → `mod weapon;` (34) | WE200/WE670 普通武器火控子集（`ProfileFireControl` / `SkeletonFrames` / `WeaponStats` / `WE670`） | `EfReturnFire` 的字段 / `m2approach_build_ef_return_fire` 的构造 / `ef_return_fire_step` 的 `fc.tick` | lead WIP |
| 2 | `apps/desktop/src/modes/slg/mod.rs:36` → `mod weapon_shot;` (38) | 实弹飞行 / 真实包围球近似命中 / `4751E0` 伤害 | `EfReturnFire` 用 `WeaponShots` / `TargetSphere` / `We200TargetCoeffs` / `DamageGate`；`ef_return_fire_step` 推进弹体并扣血 | lead WIP |
| 3 | `apps/desktop/src/modes/slg/scene.rs:277` → `const M2APPROACH_TRACE_EVERY` (278) | 周期日志间隔 30 tick | `ef_return_fire_step` 里 `ef.next_periodic_log_frame = frames + M2APPROACH_TRACE_EVERY`（首次驱动/发弹重置） | 本轮 |
| 4 | `apps/desktop/src/modes/slg/scene.rs:452` → `M1RealApproach.ef_return_fire` (453) | 默认局 WE670 还击运行态字段（`Option<EfReturnFire>`） | `m1_real_approach_init` 建态、`m1_real_drive_ef_return_fire` 每 tick `take`/`step`/写回 | 本轮 |
| 5 | `apps/desktop/src/modes/slg/scene.rs:553` → `struct We200FxInstance` (555) | 枪口/命中 CEffect 实例 | `We200FxRuntime.muzzles/hits/...` 的元素类型；`EfReturnFire.fx` 链 | 本轮 |
| 6 | `apps/desktop/src/modes/slg/scene.rs:573` → `struct We200FxRuntime` (575) | CEffect 运行态（计数 / 首事件 / 列表） | `EfReturnFire.fx: We200FxRuntime`（`We200FxRuntime::default()` 在 `m2approach_build_ef_return_fire`） | 本轮 |
| 7 | `apps/desktop/src/modes/slg/scene.rs:589` → `impl We200FxRuntime` (590) | `record_muzzle` / `record_hit` / `prune` 等 | `ef_return_fire_step` 发弹/命中时 `ef.fx.record_*`、每 tick `ef.fx.prune`、周期日志读 `ef.fx.*` 计数 | 本轮 |
| 8 | `apps/desktop/src/modes/slg/scene.rs:675` → `struct EfReturnFire` (676) | WE670 还击运行态（火控 + 弹体 + 包围球 + FX + 统计） | `M1RealApproach.ef_return_fire: Option<EfReturnFire>`、`m1_real_build_ef_return_fire -> Option<EfReturnFire>`、`ef_return_fire_step(slot: &mut Option<EfReturnFire>, ..)` | 本轮 |
| 9 | `apps/desktop/src/modes/slg/scene.rs:1165` → `fn m2approach_unit_world_rows` (1166) | 由移动子集 rot/pos 拼 4×4 行主序世界矩阵（3D 读不到时兜底） | `m1_real_drive_ef_return_fire` 的 `mover_world_rows: m2approach_unit_world_rows(&st.unit)` | 本轮 |
| 10 | `apps/desktop/src/modes/slg/scene.rs:1259` → `struct EfReturnFireDrive` (1260) | 还击驱动输入快照 | `m1_real_drive_ef_return_fire` 构造并传给 `ef_return_fire_step(drive: EfReturnFireDrive, ..)` | lead WIP |
| 11 | `apps/desktop/src/modes/slg/scene.rs:1294` → `fn m2approach_build_ef_return_fire` (1295) | 建 WE670 运行态（真实 `ou36A_frame.x` / `Wepon1.idx` / 系数 / `345/发`） | `m1_real_build_ef_return_fire` 调它（与 preview 同一份实现） | 本轮 |
| 12 | `apps/desktop/src/modes/slg/scene.rs:2750` → `let ef_return_fire = ...`（局部，2751） | 默认局建态时决定并构建 WE670 态 | 传给 `M1RealApproach { ef_return_fire, .. }`；内部调 `m1_real_build_ef_return_fire` | 本轮 |
| 13 | `apps/desktop/src/modes/slg/scene.rs:2773` → 结构体字面量字段 `ef_return_fire,` (2774) | `M1RealApproach` 初始化字段 | 与 #4 / #12 配套 | 本轮 |
| 14 | `apps/desktop/src/modes/slg/scene.rs:2784` → `fn m1_real_build_ef_return_fire` (2785) | 默认局建 WE670 还击态（取 MU101 真实包围球、目标系数 → 调 build） | `m1_real_approach_init` 调它；用 `debug_unit_bounding_sphere` / `m2approach_build_ef_return_fire` | lead WIP |
| 15 | `apps/desktop/src/modes/slg/scene.rs:3027` → `fn m1_real_drive_ef_return_fire` (3028) | 每 tick 驱动 WE670 还击（含位姿冻结后） | `m1_real_approach_step` 调它；用 `EfReturnFireDrive` / `m2approach_unit_world_rows` / `ef_return_fire_step` | lead WIP |
| 16 | `apps/desktop/src/modes/slg/scene.rs:6337` → `fn ef_return_fire_step` (6338) | WE670 还击**共用驱动**（preview 与默认局真实对同一份） | `m1_real_drive_ef_return_fire` 与 `debug_ef_return_fire_step` 同调；用 `EfReturnFire` / `M2APPROACH_TRACE_EVERY` / `debug_unit_bounding_sphere` | lead WIP |
| 17 | `apps/desktop/src/modes/slg/real3d.rs:199` → `struct DebugBoundingSphere` (201) | 真实模型顶点 × 当前实例世界矩阵的世界 AABB / 外接球 | `debug_unit_bounding_sphere` 返回类型；真实命中几何（火控门 / 线段-球） | 本轮 |
| 18 | `apps/desktop/src/modes/slg/real3d.rs:6025` → `fn debug_unit_bounding_sphere` (6026) | 按 `unit_id` 取该单位真实包围球（AABB 中心 + 顶点最大距离半径） | `m1_real_build_ef_return_fire` 建态取球、`ef_return_fire_step` 每 tick 重算 | 本轮 |

为什么安全：

- `debug-tools = ["slg-real", "rt-gfx/debug-tools"]` ⇒ 打开 `debug-tools` 必打开 `slg-real`。把门从
  `debug-tools` 放宽到 `slg-real`，**默认/调试构建下启用的项集合逐项不变**（没有删除任何东西）；
  仅新增「`slg-real` 开、`debug-tools` 关」时的可用项。
- `--no-default-features`（两者都关）：仍按原样编译（这些项不参与）→ 旧形态不受影响。
- 没有触碰任何 `#[cfg(not(feature = "debug-tools"))]` 分支、`#[cfg(feature = "debug-tools")]` 的调试入口、
  测试或脚本；没有改任何代码体、常量、断言、日志文本。

未动的（仍是 `debug-tools` 门，属真正调试专属）：`M2ApproachWeapon` / `M2ApproachSphereInfo` / `M2ApproachDemo` /
`We202Runtime` / `m2approach_build_weapon` / 调试相机、`--debug`、`--cam-script`、`--slg-preview`、
`we200_fx_states` / `we670_fx_states` / `we202_fx_states` 的调试可视实现及其 `not(debug-tools)` 空 stub 等。

---

## 3. 三条 `cargo check`

均在本工作树（含上述 18 处改动）实跑，离线；日志存 `_tmp/r102/`。

| 命令 | exit | 结果（尾部） | 日志 |
|---|---|---|---|
| `cargo check --offline -p desktop --no-default-features --features slg-real` | **0** | `Finished dev profile ... in 0.22s`；`desktop` 13 warnings（改前 11 errors / 13 warnings → 0 errors / 13 warnings） | `_tmp/r102/check_slgreal.log` |
| `cargo check --offline -p desktop`（default = `debug-tools`） | **0** | `Finished dev profile ... in 0.23s`；55 warnings | `_tmp/r102/check_default.log` |
| `cargo check --offline -p desktop --no-default-features` | **0** | `Finished dev profile ... in 0.23s`；9 warnings | `_tmp/r102/check_nodefault.log` |

改前 slg-real-only 的 11 条错误（`--message-format short`）对应关系：`EfReturnFire` 类型 2、`M2APPROACH_TRACE_EVERY` 2、
`debug_unit_bounding_sphere` 2、`m2approach_build_ef_return_fire` 1、`m2approach_unit_world_rows` 1、
`M1RealApproach.ef_return_fire` 字段 3；另有局部 `ef_return_fire` 变量 1（改 `ef_return_fire` 字段后发现）。
逐项由 #3–#18 消掉，无新增 warning（13 warnings 与改前相同）。

---

## 4. `cargo test`（默认构建 = debug-tools）

```
cargo test -p desktop --bin desktop --offline
test result: ok. 1844 passed; 0 failed; 10 ignored; 0 measured; 0 filtered out; finished in 90.81s
```

= 任务给定基线 **1844 passed / 0 failed / 10 ignored**（持平，未降）。本测试为默认 feature（含 `debug-tools`），
同时被下方 `check_slg_gate.py` 的 `behavior_evidence` 阶段再跑一遍。

---

## 5. 三个 gate 脚本（对**未重编的基线 release exe**）

脚本自身打印的 exe 指纹：`target\release\desktop.exe`，`sha256=4d4c69f0835202081a5ad7dbd136bb75ab71093d330a5334fd012ceec42c7c6a`
（= 基线 `4D4C69F0…`，16:26:45，10,854,400 B；本轮**没有**重编它）。

| 脚本 | 结果 | exit |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 61，失败 0**（4 条路线全过） | 0 |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**（10 条路线全过） | 0 |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**：`slg_m2_beam_selftest`、`slg_hud_selftest`、`behavior_evidence`、`input_audit`、`hud_fade_unit`、`hud_unit`、`rat_clock_unit`、`third_direction` | 0 |

日志：`_tmp/m2_selftest/`、`_tmp/slg_hud_selftest/`、`_tmp/slg_gate/`（含各 stage 输出）。
因为默认构建的启用项集合逐项不变、且源码改动只有 `cfg` 门，gate 针对基线 exe 通过 = 默认构建行为无回归的旁证。

---

## 6. slg-real-only 独立 release 构建（只到编译级 + 静态字符串证据）

在**独立 target 目录**（不触碰 `target\release`）：

```
$env:CARGO_TARGET_DIR='D:\ga_remake\_tmp\slgreal_target'
cargo build --release --offline -p desktop --no-default-features --features slg-real
→ Finished `release` profile [optimized] target(s) in 2m 14s   (exit 0)
```

产物（**未**复制/替换 `target\release\desktop.exe`）：

| 项 | 值 |
|---|---|
| 路径 | `_tmp\slgreal_target\release\desktop.exe` |
| 大小 | **9,809,920 B** |
| mtime | **2026-12-25 16:59:53** |
| SHA256 | **`1685FE0335661B180F1CF4107CC9CFEDF3BD419DACB183AFA06DA81CA1FAC10A`** |

对照基线默认 release：`target\release\desktop.exe` = 10,854,400 B / 16:26:45 / `4D4C69F0835202081A5AD7DBD136BB75AB71093D330A5334FD012CEEC42C7C6A`
（改前/改后指尖完全一致）。日志：`_tmp/r102/build_slgreal_only.log`。

**「确实带真实战斗」的静态证据**（UTF-8 字节扫描，`_tmp/r102/strings_compare.txt`，脚本 `strings_compare.py`）：

| 字符串 | slg-real-only exe | 默认 debug-tools release |
|---|---|---|
| `[SLG-WE670] setup（默认可玩流程真实对）`（`m1_real_build_ef_return_fire`） | PRESENT ×1 | PRESENT ×1 |
| `[SLG-REAL] 默认可玩流程真实对已接通`（`m1_real_approach_init`） | PRESENT ×1 | PRESENT ×1 |
| `[SLG-WE670-FX]`（`ef_return_fire_step`） | PRESENT ×3 | PRESENT ×3 |
| `m2approach_build_ef_return_fire 已校验 turret 帧存在`（`ef_return_fire_step` 的 `.expect`） | PRESENT ×1 | PRESENT ×1 |
| `--cam-script`（调试 CLI） | **ABSENT (0)** | PRESENT ×25 |
| `m2realjudge`（调试 CLI） | **ABSENT (0)** | PRESENT ×51 |
| `此构建不含预览`（无 debug-tools 的 fallback 文案） | PRESENT ×2 | ABSENT (0) |

即：该 exe 内嵌了默认局真实对的建态/驱动日志文案与 WE670 事件/FX 文案，且不带 `--cam-script` / `m2realjudge`
调试入口（同时保留了无 debug-tools 构建才有的 fallback 文案）。**注意这只是编译级 + 静态字符串证据**：
没有运行它（没有 `--debug slg` CLI，`--slg-preview` 在无 debug-tools 时按其设计打印「此构建不含预览」并失败），
**运行级未验**；它也没有替换 `target\release\desktop.exe`。

---

## 7. 限制 / 未做

1. **运行级未验（slg-real-only exe）**：只证明「能 release 编译产出 exe + 内嵌真实战斗文案 + 不含 `--cam-script` /
   `m2realjudge` 文案」。没有以该 exe 跑默认局实测帧/伤害/HUD；要运行级证据需要另想办法（例如给它加真实对
   运行入口/日志落盘，但那会超出「只改 cfg」并改变发布形态）。如实说：**只到编译级**。
2. **没有重编默认 release**：`target\release\desktop.exe` 保持基线 `4D4C69F0…` / 10,854,400 B / 16:26:45。
   默认 feature 的项集合不变（`debug-tools ⇒ slg-real`）是逻辑等价的依据；`cargo test` 1844 与三个 gate
   （针对未变 exe 61/0、102/0、8/8）是旁证。
3. **slg-real-only 的 test target 仍编不过（既有问题，本轮未处理、超出要求）**：
   `cargo check --offline -p desktop --no-default-features --features slg-real --tests` → 50 errors，全部是既有测试代码
   直接调用 `debug-tools` 专属方法（如 `debug_frame_m2watch` / `debug_frame_m2battle` / `debug_beam_test` /
   `debug_hp_states` / `debug_m2approach_snapshot` 等），如 `real3d.rs:8313/8362/8371/8486/9785/9859/9873` 与
   `tests/mod.rs:1460…4179`。本轮要求的三条 `cargo check`（普通 bin target）与默认 `cargo test` 不受影响；
   未去改测试的 cfg 门（面大且会牵出大量测试项），如实留档。若将来要 `cargo test --no-default-features --features slg-real`，
   需另立任务给测试加门。
4. **可视 FX 层仍是 `debug-tools` 门**：`we200_fx_states` / `we670_fx_states` / `we202_fx_states` 的真实现仍在
   `debug-tools` 后（在 slg-real-only 下走既有的 `#[cfg(not(feature = "debug-tools"))]` 恒空 stub）。这些真实现只读
   `self.debug_m2approach.ef_return_fire`（调试 preview 态），不是默认局 `self.m1_real.ef_return_fire`；
   即默认局真实对在默认 debug-tools 构建下也没有从这三个 accessor 取 FX。本轮按「最小编译解除」没动它们，也未改其 stub。
   如果发布形态要显示 WE670 真实 CEffect，需另立任务改可视输入来源（不是本轮 cfg 范围）。
5. **注释仍写「仅 debug-tools」**：为把 diff 压到纯 cfg 行，未改上述项旁边的旧文档注释（如 `EfReturnFire` 的
   「仅 debug-tools，仅 preview=true」）；这些注释在 slg-real-only 下语义已略过时，行为以本表 cfg 门为准。
6. **无提交**：未 `git commit` / `git push`；未动 `Cargo.toml`（lead 的 WIP 已在工作树里）；未动任何测试/断言/数值。
7. 未做 3D 目视逐帧核对（本轮无渲染/行为改动，只做 cfg 门编译解除）。

---

## 8. 给 lead 的交接（一句话版）

`--no-default-features --features slg-real` 已 **exit 0**；改动 = 18 处 `#[cfg(feature = "debug-tools")]` → `#[cfg(feature = "slg-real")]`
（`mod.rs` 2、`scene.rs` 14、`real3d.rs` 2；含你已做的 6 处保留），无任何逻辑/数值/断言改动。三条 check 0/0/0；
`cargo test -p desktop --bin desktop --offline` = 1844 passed / 0 failed / 10 ignored；`check_slg_m2_beam.py` 61/0、
`check_slg_hud.py` 102/0、`check_slg_gate.py` 8/8（对未重编的基线 exe `4D4C69F0…`）；**未重编默认 release**。
另有独立 target 的 slg-real-only release exe（`_tmp\slgreal_target\release\desktop.exe`，9,809,920 B，`1685FE03…`）：
能编出、内嵌 WE670 真实对文案、无 `--cam-script`/`m2realjudge` 文案 → **只到编译级，运行级未验**；未替换基线。
已知但未处理：slg-real-only 的 `--tests` 仍 50 个既有错误（测试调 debug-tools 专属方法，超出本轮要求）；
三个 `*_fx_states` 可视 accessor 仍在 debug-tools 后（slg-real-only 走空 stub）。详见 `docs/263`。
