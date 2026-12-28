# docs/288 Round 134 —— 控制台缩放禁用态 `B`（`pgcbt04B` / `pgcbt05B`）

> 2026-12-28（Round 134）。接续 `docs/203 §3` 对 `sub_43D840` 的取证，接入 `SLGF_32` 控制台缩放按钮的两个禁用态贴图：`pgcbt04B`（#27，拉近禁用）与 `pgcbt05B`（#26，拉远禁用）。`pgcpad0B`（#25，依赖未接入的 `ctx+8872` / 目标选择柄）继续标未接，不硬造条件。

## 1. 改动范围

- `apps/desktop/src/modes/slg/hud.rs`
  - `SlgHud` 新增 `disabled: Vec<HudTex>`，从 `SLGF_32 [Console]` 加载 `#27 pgcbt04B` 与 `#26 pgcbt05B`。
  - 新增纯函数 `zoom_disabled_flags(cam_dist, is_cam2, target_radius) -> (bool, bool)`：
    - `pgcbt04B`（拉近禁用）：`(is_cam2 ? 30000.1 : 3.1 * R) > cam_dist`（`R` 无效/缺失时取原版回退 `40.0`，即 `cam1` 默认 `124.0`）；
    - `pgcbt05B`（拉远禁用）：`cam_dist > 129999.0`；
    - 非有限 `cam_dist` 返回 `(false, false)`。
  - 新增 2 条单测：`zoom_disabled_flags_match_sub_43d840_thresholds`、`console_zoom_disabled_textures_load_from_slgf32`。
- `apps/desktop/src/modes/slg/scene.rs`
  - 末尾新增 `SlgScene::hud_zoom_disabled(&self) -> (bool, bool)`（置于既有方法尾部，**零漂移** `behavior_evidence.rs` 13 条输入行号）：
    - 未绑定目标选择柄时，`target_radius` 传 `None` 走原版 `40.0` 回退；`cam_dist` 与 `is_cam2` 直接取自 `SlgReal3d::camera_pose()` / `camera_is_cam2()`。
- `apps/desktop/src/modes/slg/render.rs`
  - `build_real_hud` 的 `state_tex` 查询链追加 `hud.disabled.iter()`；
  - 控制台按钮绘制时，禁用态 `B` 优先级高于按下态 `L` 与悬停态 `f`。

## 2. 边界与诚实口径

- 已接入：`pgcbt04B` / `pgcbt05B` 真实 T32 资源与 `sub_43D840` 阈值条件。
- 仍未接入：`pgcpad0B`（平移手柄禁用，缺 `ctx+8872` 与目标选择柄 `+1408==0`）；`cam1` 下目标单位真实包围球半径 `R` 待目标选择柄接入后替换 `None` 回退。
- 无 M2 战斗规则改动；未改动任何默认开关。

## 3. 验证结果

- 单测：`cargo test --offline -p desktop --bin desktop modes::slg::hud::tests` → **10 passed / 0 failed**（0.04s，含新增 2 条）。
- 三 profile `cargo check --offline -p desktop`：default（55 warnings）/ `--no-default-features`（9 warnings）/ `--no-default-features --features slg-real`（13 warnings），全部 exit 0，零新增警告。
- Release 构建：`target\release\desktop.exe`（`2026-12-28 12:59:38`，`11,154,432` B，SHA-256 `F4E1CD4441C8E90CA1BE64D11D078CA8502F40188D7F7F39178D1BAF1EF75F13`）。
- 全量 SLG 门禁 `python tools/verify/check_slg_gate.py` → **8/8 PASS**：
  - `slg_m2_beam_selftest`（97 通过 / 0 失败）
  - `slg_hud_selftest`（102 通过 / 0 失败）
  - `behavior_evidence`（PASS）
  - `input_audit`（PASS）
  - `hud_fade_unit`（PASS）
  - `hud_unit`（PASS）
  - `rat_clock_unit`（PASS）
  - `third_direction`（PASS）
- 环境备注：本地验证未 source `tools/env.ps1`（因 `vendor/` 缺 `encoding_rs`），直接运行 `cargo ... --offline` 走本机 registry 缓存。
