# docs/197 SLG 真实 HUD 第三版：左列快捷槽低燃料警告 `pguem1`/`pguem2`

> 2026-12-20。在真实 HUD 静息贴图（docs/187）、焦点/按下态（docs/190）、控制台 200ms 淡入（docs/195）之后，新增 ShortCut 每槽的低燃料/EN 警告图标。纯真实 T32 贴图绘制，不改 M1 占位战斗规则，也不改 M2 UN1002 切片。仍不是完整 HUD：`pgusel`、`pgured/pgumax`、`pgcbt00`、B 禁用态、点击动作等未接。

## 1. 取证依据（子代理 hud-bt00 核对伪 C；docs/185 §1.1/§2.3）

- ShortCut 真实资源：`#5 pguem1.t32`、`#6 pguem2.t32`，均 **9×9 @(34,309)，prio 33280**（T32 头真值；`_tmp/hud-rev/slgf32_assets.tsv` 与 SLGF_32 实装校验）。
- 每槽相对定位：`Move(...,0,30*i,2)`（docs/185 §2.3）→ 槽 i=0..5 位于 **(34, 309+30i)**；槽 i 对应第 i 个 AW 单位（MU100..MU105 → i=0..5）。
- 条件（`sub_46E2C0` 区段伪 C L76242-76313）：`q = unit+548 / unit+544`；其中 `+548` = 当前燃料，`+544` = UN `#102` 最大燃料（docs/174 字段表；Rust `Unit.fuel` / `Unit.max_fuel` 同源）。**`q < 1e-4` → 显示 `pguem2`；`q < 0.25` → 显示 `pguem1`；否则不显示**。本实现用 `fuel as f64 / max_fuel as f64` 比较；`max_fuel<=0` 或 `fuel<0` 不显示（mp01 不存在 `+544=0`，不臆造除零行为）。
- 子代理同时校正了几处旧猜想，**均未实现**：
  - `this[952]/[956]` 首建是 `pgcbt01/01f`（不是 `pgcbt00`）；只有点击底条且淡出计时结束后才重建为 `pgcbt00/00f`（`sub_45B290` L63940-63987、63621-63764）。首帧/待令/下令后均显示 `pgcbt01`，不随 ctx/unit 换图 → `pgcbt00` 需要真实点击语义，暂不做。
  - `pgcbt04B/05B` 由相机 `cam[144]`、目标边界球半径、`ctx+7816` 等决定（`sub_43D840` L44668-44714）；`pgcpad0B` 由 `ctx+8872`、目标句柄有效且 `+80>0` 单位 `1408==0` 等决定（L63766-63812，待令禁平移）。都需要未接的相机/任务状态，暂不做。
  - `pgusel` 仅在悬停占用槽时置槽下标（`sub_46E940` L76341-76412），需真实槽 hover 语义；也暂不做。

## 2. Rust 实现

- `hud.rs`：
  - `SlgHud` 新增 `pub em1: Option<HudTex>`、`pub em2: Option<HudTex>`；`load()` 用 `load_tex(assets,&table,"ShortCut",5/6)` 读取真实 `pguem1.t32`/`pguem2.t32`，缺失只 warning；`info` 不变。
  - 新增 `pub(super) fn fuel_warning_level(fuel:i64, max_fuel:i64) -> Option<u8>`：按上述 `q` 阈值返回 `Some(2)`/`Some(1)`/`None`。
- `scene.rs`：新增 `pub(super) fn aw_slot_fuels(&self) -> Vec<(i64,i64)>`——与 `aw_slot_count` 同顺序（`units` 中前 6 个 AW，含阵亡，保持与现有槽图标一致）的 `(fuel,max_fuel)`。
- `render.rs::build_real_hud`：在快捷槽图标循环后，对每个槽 i 取 `fuel_warning_level(fuel,max_fuel)`；`Some(2)` 选 `hud.em2`、`Some(1)` 选 `hud.em1`，以真实贴图 priority 加入 layers，坐标 `(t.x, t.y + 30*i)`（即 34,309+30i）。无警告不加入，所以满燃料对局画面与 docs/195 完全一致。
- 仅 debug-tools：`scene.rs::debug_low_fuel()` + `--cam-script lowfuel`（debug/slg.rs 接受并调用；debug/mod.rs 用法补 `lowfuel`）：把 MU102 燃料 `20000→4000`（20%→pguem1）、MU103 `30000→0`（0%→pguem2），日志明示 `[HUD-调试]`，**不改 SP/HP/伤害或任何规则**；正常对局不走。

## 3. 测试

- `modes::slg::hud::tests::fuel_warning_thresholds_match_pguem_evidence`：0→em2；1/30000≈3.33e-5→em2；3/30000=1e-4→em1（不小于 1e-4 但 <0.25）；0.2499→em1；0.25 边界→隐；满燃料→隐；beamtest 84%→隐；max_fuel=0→隐。
- `real_slgf32_first_frame_textures_load` 扩展：`em1/em2` 均加载成功，`(x,y,w,h,priority)=(34,309,9,9,33280)`，名称 `pguem1.t32`/`pguem2.t32`，`warnings.is_empty()`。
- `cargo test -p desktop --bin desktop` → **1609 passed / 0 failed / 10 ignored**（45.97s）；`behavior_evidence` 21 passed（基线 `427d79d`）；`input_audit` 11 passed；`rt-gfx` 176+4 passed；方向③ exit 0；一键门禁 `check_slg_gate.py` → 5/5 PASS，exit 0；`check_slg_m2_beam.py` → 31 通过/0 失败。

## 4. 真机复验（最终 release exe）

- 最终 exe：**2026-12-20 19:07:48，9,660,416 B，SHA256 `0E583B59A1A671FDC181F56751150D4BFB823EA8C4FF0E6B2F667998FF882EA6`**；`build_release.ps1` 确认比代码 commit `427d79d` 新。台账提交 `e697228`（基线 `427d79d`，35 条检查/22 条行号漂移，21 passed）。
- **正常三路线零回归**（`_tmp/m2_selftest/`）：自测脚本 31/31 PASS；默认 0111 `PASS Advance frames=857 shots=5`，哈希 `01=69DA8DD12A3CBE30 / 02=C9DBC1530CF58074 / 03=F23BD67F4A371EFD / 04=05=5A464C40677A9D19`（与 docs/195 一致）；beamtest PASS GameOver frames=227（01/02/04/05 同 docs/195）；0121 PASS Result frames=421。满燃料单位不触发 pguem，画面未变。
- **lowfuel 真机验证**：`--debug slg --payload 0x0111 --auto confirm --expect advance --cam-script lowfuel`；日志 `_tmp/slg_sandbox_hud_lowfuel.log`；截图 `_tmp/slg_shots_hud_lowfuel/`。
  - 日志：`[SLG] [HUD-调试] MU102 燃料 20000→4000（20% → pguem1；仅 --cam-script lowfuel，用于真机验证 pguem1/2 警告图标，不改战斗规则）`；`[SLG] [HUD-调试] MU103 燃料 30000→0（0% → pguem2；…）`；`判定 code=1 @t=13.51s frame=818 → PASS outcome=Some(Advance) phase=Done frames=857 shots=5`，exit 0（M1 占位流程不受燃料影响）。
  - 截图哈希：`01_waiting=69DA8DD12A3CBE30`（与正常 waiting 相同：首张 waiting 截取时 lowfuel 尚未生效/未显示 pguem）；`02_after_command=5DF7866F53C97EDE`；`03_mid=CAAED75A1FEA5559`；`04_verdict=05_finished=73B5102743FCADFC`（正常基线分别是 C9DB…/F23D…/5A46…，差异全部来自新增警告图标）。
  - **像素级定位**：对正常 `03_mid` 与 lowfuel `03_mid` 做 PIL `ImageChops.difference`，差异包围盒 **`(34, 369, 43, 408)`**——恰好是槽 i=2 的 9×9 (34,369..377) 与槽 i=3 的 9×9 (34,399..407)，其余像素完全相同。
  - **目视**：`_tmp/hud_pguem_zoom.png`（左=正常，右=lowfuel，左列 6 槽 3× 放大）已 `read_image`：右侧槽 2（MU102）图标右下出现真实黄色 **E** 警告（`pguem1`），槽 3（MU103）出现真实红色 **E** 警告（`pguem2`），槽 0/1/4/5 无变化；图标为真实 T32 贴图，无缩放/自绘/错位。
- 说明：lowfuel 是 **debug 专用** 的燃料预置，只为在有限帧内稳定看到 pguem1/2；正常开局满燃料、当前 M2 beam 发射后 MU101 燃料 84%（>25%）都不会触发显示，真实低燃料来源（移动/战斗消耗到 <25%）仍待移动/任务规则接入。

## 5. 收口与剩余

- 提交：代码 `427d79d`；台账 `e697228`；docs/197 为后续 docs commit。
- HUD 已接：静息 10 张控制台/时间/图标、焦点 f/按下 L、开场淡入、pguem1/2。未接：`pgusel`、`pgured/pgumax`（.rat 50 帧）、`pgcbt00` 点击折叠态、B 禁用态（相机/任务条件）、按钮点击动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor。
- 其它：M2（p3g active）槽1/SP回充/0x1001 等卡点见 docs/193/196；3D 背景（p3d）见 docs/186 与 Round 13 结论。
