# `apps/desktop/src/modes/slg/` 模块导览

SLG 战斗模式（director type 2）的 Rust 实现目录。主干仍在逐步从 M1 占位过渡到 1:1 原版规则，**默认开关未放开前不改变默认局行为**。

## 文件职责与体量

| 文件 | 大致职责 | Feature 门控 | 维护提示 |
| --- | --- | --- | --- |
| `mod.rs` | 模块声明与跨层公共契约（`SlgResultSoa`、`SlgVictoryWrite`、`SlgOutcome`） | 常驻 | 稳定接口，改动需同步 driver / 结算画面 |
| `hud.rs` | `SLGF_32.tbl` 贴图与 `.rat` 动画只读加载、阈值纯函数（燃料警告、HP 三态、PrimeObj 细条、缩放禁用态 `B`） | 常驻 | 体积小、纯逻辑，优先在这里补 HUD 单测 |
| `render.rs` | `build_overlay` / `build_real_hud`（CPU 预乘 alpha blit + 占位护栏）与旧 2D 回退画面 `build` | 常驻 | 与 `hud.rs` 配合 |
| `rules.rs` | STAGE/M1 规则读取与判定辅助 | 常驻 | — |
| `move.rs` | 无避碰单舰真实移动子集（`489E50` / `47DBB0` / `47EAA0` / `455C20`） | `slg-real` | 纯计算，无 GPU 依赖 |
| `weapon.rs` | 武器火控候选子集 | `slg-real` | — |
| `weapon_shot.rs` | 实弹飞行、包围球命中、`4751E0` 伤害公式 | `slg-real` | — |
| `real3d.rs` | 真实 3D 模型/小行星/贴图加载、cam1/cam2 相机、`SlgReal3d` | 常驻（部分调试访问器受 `slg-real`/`debug-tools` 门控） | 体量较大（约 9.9k 行），后续可按相机/特效/加载拆分 |
| `scene.rs` | `SlgScene` 主状态机、tick 调度、输入处理与 EF/AW 垂直切片 | 常驻 | **最大文件（约 16.7k 行）**；前部 10199–10284 行附近有 13 条 `behavior_evidence.rs` 行号锚点，改动前部后须同步重钉台账 |
| `scene/hud_state.rs` | `SlgScene` 的 HUD 状态机、控制台点击分派、快捷槽与缩放禁用态访问器（自 `scene.rs` 末尾拆出） | 常驻 | 与 `scene.rs` 零行号漂移协作 |
| `tests/mod.rs` | SLG 集成与垂直切片单元测试 | `#[cfg(test)]` | 体量较大（约 10.3k 行） |

## 常用校验命令

不要 source `tools/env.ps1`（`vendor/` 缺 `encoding_rs`）；直接走本机 Cargo offline 缓存：

```powershell
# HUD 纯函数与资源加载单测
cargo test --offline -p desktop --bin desktop modes::slg::hud::tests

# 三 profile 编译检查
cargo check --offline -p desktop
cargo check --offline -p desktop --no-default-features
cargo check --offline -p desktop --no-default-features --features slg-real

# 全量 SLG 门禁（需先 release 构建）
cargo build --offline --release -p desktop
$env:PYTHONIOENCODING='utf-8'; python tools/verify/check_slg_gate.py
```

## 当前默认关总开关（位于 `scene.rs`）

- `M1_ENABLE_MU202_MOVE` / `M1_ENABLE_MU202_FIRE`（MU202 与 MU206 共用）
- `M1_ENABLE_MU100_WE100` / `M1_ENABLE_MU102_WE400` / `M1_ENABLE_MU103_WE810` / `M1_ENABLE_MU104_WE821`
- `M1_ENABLE_ARRIVAL_CODE4` / `M1_ENABLE_EXTRA_CODES`

## 台账提交规则

见仓库根目录 `CONTRIBUTING.md`：代码提交后，独立提交 `apps/desktop/tests/behavior_evidence.rs`（更新 `LEDGER_BASELINE_COMMIT` 并在有行号漂移时 remap），确保 `behavior_evidence` 21/21 通过。
