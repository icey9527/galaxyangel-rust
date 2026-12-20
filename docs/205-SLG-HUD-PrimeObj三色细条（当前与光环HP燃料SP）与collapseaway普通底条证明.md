# docs/205 SLG 真实 HUD 第七轮：ShortCut 左列 PrimeObj 三色细条（当前/光环 HP、燃料、SP）+ collapseaway 普通 `pgcbt00` 真机证明

> 2026-12-20（Round 21）。补上 docs/185 §2.5 已取证但未做的 **PrimeObj 细条**（`sub_46FBC0` L76650-76831，`CreatePrimeObj` 的 6 槽 × 6 根 2px 实心竖条，不是 T32/RAT）。另加 `--cam-script collapseaway`：折叠后把鼠标从底条移开，真机验证折叠静息显示普通蓝色 `pgcbt00`（而非 hover 的 `pgcbt00f`）。只改 HUD 渲染/计数，不触碰 M2 规则与战斗数值。

## 1. 取证结论（回读伪 C；子代理核对后主控复核）

- `sub_46FBC0` L76650-76831 只有两个 PrimeObj：黄 `this+1536`、红 `this+1540`；颜色 `0xFFFFFF00`（黄）/`0xFFFF0000`（红），各 108 顶点 = 6 槽 × 18 顶点（每槽 3 根 × 6 顶点两个三角形）。
- 模板常量（L76652-76676）：槽底 `Y = 312, 342, 372, 402, 432, 462`（每槽 +30）；条宽 `2.0`；三根竖条的 x 起点 = `2, 7, 12`（即列 `x..x+2`）。每根矩形 `y∈[Y−20r, Y]`；比例 r 见下表（`this+1496+4i` 槽占用；槽 0 `v120==12184` 不画第 3 根；分母为 0 或空槽 → r=0）。
- 黄（prio **33026** = pgusel+2，画出时在红上面）：
  - x=2：`u[135]/u[134]` = 当前 HP / max HP（本实现 `hp/max_hp`）；
  - x=7：`u[211]/u[134]` = 光环 HP `+844` / max HP；
  - x=12（仅槽>0）：`u[139]*0.01` = 当前 SP `+556` × 0.01。
- 红（prio **33025** = pgusel+1，先画）：
  - x=2：`u[137]/u[136]` = 当前燃料 / max 燃料（`fuel/max_fuel`）；
  - x=7：`u[212]/u[136]` = 光环燃料 `+848` / max 燃料；
  - x=12（仅槽>0）：`u[213]*0.01` = 光环 SP `+852` × 0.01。
- 三条光环计数（docs/174 §2.5；L84463-84465 初始化 = 当前 `+540/+548/+556`；L88013-88041 衰减）：整数 dword；若 `halo > cur`，`d = (__int64)((halo-cur) * dt * 4.0)`，若 `d==0` 则取 `1`，`halo -= d`（原版无 clamp）。`dt` 是单位 update 的 `a2`（本实现 `step_units(dt)` 的平滑 dt `v`）。等待军方指令冻结期间单位不 Update → 光环不衰减；开打后按帧回落。
- 以上字段已在本轮 `M1Unit` 落字段：`halo_hp/halo_fuel/halo_sp` 初始 = 当前 `hp/fuel/sp`；`step_units` 开头先整体衰减三条光环，再走原有占位结算/伤害；`aw_slot_bars()` 取前 6 个 AW 槽的输入。

## 2. Rust 实现

- `hud.rs`：
  - `SlotBarInput { hp,max_hp,halo_hp,fuel,max_fuel,halo_fuel,sp,halo_sp }`、`PrimeBar { x, top, bottom }`、`SLOT_BAR_BOTTOMS = [312,342,372,402,432,462]`。
  - `prime_bar(x, base_y, ratio)`：矩形连续区间 `[Y−20r, Y]`，按 D3D 像素中心填充规则取整数行 `top = ceil(Y−20r−0.5)`、`bottom = Y`（不含），宽 2px；r≤0/非有限值不画；不封顶（光环可 > 当前，例如 200% 向上延伸 40px）。
  - `prime_bars_for_slot(slot,u) -> (yellow, red)`：按上表生成，槽 0 不生成 x=12；槽≥6/分母≤0/零值不画（与 r=0 一致）。
  - `#[cfg(test)] prime_bars_follow_sub_46fbc0_geometry_and_ratios`：槽0 → 黄[x2 top302,bottom312; x7 top292,bottom312]、红同（HP/燃料 50%、光环 100%）；槽1（底边342）→ 黄/红各 3 根（x2 332..342、x7 322..342、x12 322..342）；槽5（底边462）零值不画、光环 HP 200% → x7 422..462；槽6 不画。
- `scene.rs`：`M1Unit` 新增三字段与初始值；`step_units(dt)` 开头按 L88013-88041 衰减（不改原有战斗计算顺序与结果）；`aw_slot_bars()`。
- `render.rs`：`build_real_hud` 在所有真实层 blit 之后、M1 护栏文字之前画：每槽 `red` 先 `fill_rect(x,top,2,bottom-top,[255,0,0,255])`，`yellow` 后 `fill_rect(...,[255,255,0,255])`。不透明覆盖（与 PrimeObj 纯色实心一致）；颜色/优先级按原版；与 T32 图标、pgusel/pguem 不重叠（条只占 x=2..14）。
- `tests/mod.rs`：`shortcut_halo_bars_start_at_current_values_and_decay_toward_current`：初始 halo=当前（MU100 hp/fuel/sp 7000…）；`debug_hp_states` 只改当前 HP → MU100 halo_hp 仍 7000、MU101 halo_hp 仍 5000；开打后一 tick（平滑 dt 小）halo_hp 变小且仍 >5600；燃料未变则 halo_fuel=fuel。

## 3. 真机验收

- **最终 release exe**：2026-12-20 20:59:24，9,700,352 B，SHA256 `99A2C2F771EEDE41CE358337E73D8E77E96336091B5304FA76AF62C76F1B0D88`（由 `399e534` 构建）；代码提交 `399e534`（含 `collapseaway` 脚本与已登记 debug 站点）；台账 `a50ecd2`（基线 `399e534`，21 passed）。
- 全量 `cargo test -p desktop --bin desktop`：**1615 passed / 0 failed / 10 ignored**（65.32s）；rt-gfx 176+4；`check_slg_gate.py` **6/6 PASS**（exit 0）；`check_slg_m2_beam.py` **39/39**；`check_slg_hud.py` **68 断言 / 7 路线全部通过**。

### 3.1 PrimeObj 细条目视（默认 0111 新截图）

- `_tmp/hud_bars_waiting_col.png`（新 `m2_selftest/default/01_waiting.png` 左列 y285..470 放大 4×）：等待态光环=当前（未衰减）→ 槽0 两根全高黄条（HP 覆盖红燃料、光环HP 覆盖红光环燃料），**槽0 没有第三根**；槽1..5 各有三根全高黄条（第三根=SP×0.01 黄盖红）。这正对应原版“槽0 无 `pgumax0`/第3根”的门控。
- `_tmp/hud_primebars_col.png`（新 default 03_mid x0..15 放大 8×）：开打后（mid）当前 HP 已降（MU100/101 等低血）→ x=2/7 列可见**红底向上的尾迹 + 底部较短黄条**（红=燃料/光环燃料满高，黄=当前/光环 HP 已回落）；槽1..5 第三根仍为黄 SP；各槽底部 `HES` 字样来自既有 `pgubar` T32，H 对应槽0（无 S），其余 HES。说明当前/光环三色条均真实绘制、衰减已发生、排序黄盖红。
- `_tmp/hud_bars_mid_col.png`、`_tmp/hud_bars_verdict_col.png`、`_tmp/hud_bars_lowfuelmid_col.png`：mid/verdict/lowfuel 均能看到竖条随 HP/燃料变化；等待与 mid 的差别仅左列条与图标 HP 态（同旧行为）。

### 3.2 `collapseaway`：折叠后移开鼠标 → 普通 `pgcbt00`

命令：`target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script collapseaway` → **exit 0，PASS Advance frames=857 shots=5**；日志 `_tmp/slg_sandbox_collapseaway.log`（frame3 `PointerMove(320,476)+Click` → `[HUD-折叠] 点击展开底条 pgcbt01…`；frame22 `鼠标移开底条（collapseaway：悬停 f → 普通 pgcbt00）`；之后 auto confirm 战斗照常）。截图 `_tmp/slg_shots_collapseaway/`：

| 截图 | 新哈希 | 与 default 差异 bbox | 与 collapse（悬停 00f）差异 bbox | 目视 |
|---|---|---|---|---|
| 01_waiting | `3FCE77E7C8B49479` | None | None | 与默认一致（含 PrimeObj 条） |
| 02_after_command | `CA2EAE8A7D3AB950` | (217,433,423,480) | None | 淡出中同 collapse（此时鼠标尚未移开） |
| 03_mid | `A90C10689637B5F0` | **(217,433,423,480)** | **(218,473,422,480)** 仅底条可见区 | `_tmp/hud_collapseaway03_bar.png`：只剩 **普通蓝色 `pgcbt00`（206×8，青蓝边+白/青箭头）**，console 全无 |
| 04/05_verdict/finished | `FECC258BBDC1DFA9` | (217,433,423,480) | (218,473,422,480) | 收尾保持折叠，普通蓝色 `pgcbt00` |

→ 折叠静息的非悬停状态已真机目视证实是普通 `pgcbt00`；悬停/点击再展开仍由 docs/204 的 collapse/collapseexpand 覆盖。

### 3.3 新哈希总表（旧哈希全部因左列新增 PrimeObj 条而变；脚本已更新并全过）

| 路线 | 01_waiting | 02_after_command | 03_mid | 04_verdict | 05_finished |
|---|---|---|---|---|---|
| beam | `3FCE77E7C8B49479` | `5EB0933ACDFF5CFB` | `AFFF4963DBE8B17F` | `E3F677F5A87CC259` | `E3F677F5A87CC259` |
| default 0111 | `3FCE77E7C8B49479` | `E485B08F9A5601FC` | `5858425B6DA87864` | `4042D79F297DAA6C` | `4042D79F297DAA6C` |
| lowfuel | `3FCE77E7C8B49479` | `22E4BFDAC46E5A0D` | `C54593BDA0188216` | `559E49CAE912F513` | `559E49CAE912F513` |
| hoverslot | `3FCE77E7C8B49479` | `228641CE4C236359` | `72B1956C441A923F` | `CDB7E4784B72096F` | `CDB7E4784B72096F` |
| hpstates | `3FCE77E7C8B49479` | `AD88F0FBA3906C2C` | `AE80539C493EBD50` | `435724B6600148B3` | `435724B6600148B3` |
| hpstateshover | `3FCE77E7C8B49479` | `EC9AC56BCD3D9669` | `5B69172340E42F4B` | `C3FF8F9CEA1F9348` | `C3FF8F9CEA1F9348` |
| collapse | `3FCE77E7C8B49479` | `CA2EAE8A7D3AB950` | `0405F8B565BDEAED` | `8A01FBFDB9803121` | `8A01FBFDB9803121` |
| collapseexpand | `3FCE77E7C8B49479` | `CA2EAE8A7D3AB950` | `16897706FC187CE4` | `9EE9E5C777BAE9F2` | `9EE9E5C777BAE9F2` |
| collapseaway | `3FCE77E7C8B49479` | `CA2EAE8A7D3AB950` | `A90C10689637B5F0` | `FECC258BBDC1DFA9` | `FECC258BBDC1DFA9` |
| result0121 | `EC219E67F154209B` | `4F09FC0F6709A7BC` | `424D33984225AA1E` | `708E282AD6158A49` | —（结算页哈希不变：`rest 378EA9AF25553C8D` / `fading 875D67D68A3CE5AB` / `done DC95508A57EB86D5`） |

- 0121 的 01..04 是战斗 HUD 新截图；结算界面不画 HUD 所以结果页三哈希与旧版一致。
- 与旧版零回归的判据：同路线 01_waiting 全员统一为 `3FCE…`（只多左列条）；除 01 外全部路线仍 PASS 相同 outcome/frames/timing；PIL diff 仅出现在预期左列条与控制台矩形，不涉及 3D 场景/时间/图标；`check_slg_gate.py` 6 阶段全 PASS。

## 4. 边界与剩余（诚实）

- PrimeObj 细条现在**完全来自原版常量与比例**（不是猜测），但仍有两点工程近似：
  1. 原版是 D3D 浮点三角形光栅化；本实现按像素中心规则取整为整数矩形，亚像素舍入在个别比例下可能与原版差 1 行；
  2. 原版每条 `u[134]/u[136]` 是整数 dword；我们以 `i64` 存/算，比例用 `f32`；光环衰减用 `f64` 仅中间乘后在 0 时补 1（与原版 `__int64` 截断一致），但 `dt` 用本实现的平滑帧 dt（`v`），不是原版 `a2` 的同一来源（节奏目标一致，极端卡顿帧下可能有细小差异）。
- 未做：`pgcbt02` 相机切换点击动作（子代理确认 L64348 `sub_42DA20(ctx,0)` 翻 `ctx+7816` 并换 `ctx+10552` = cam1↔2，可复用现有 C 键回调；本轮未接，留下一步）、`pgcbt03..07` 的其余动作（`ctx+6848` 循环无读者、`04/05` 需目标/句柄、`06/07` 为约 1.9KB 状态机，不单独硬造）、手柄纯点击无动作（仅拖动，已覆盖）、`pgcbt00/00f/01f` 底条音效、`pgured/pgumax` `.rat` 50 帧动画、雷达/消息窗/UnitStatus/BossMarker/整屏页/自定义 Cursor、PrimeObj 的 `+1180` 等输入门控细节。
- 仍未接：M2 的 SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束对象/轨迹/特效、AI/移动/任务；0x1001/0x1004 已证不可按武器做；3D 背景的行星/CFlare/ob41/ob01/hk/星空同前（p3d pending）。
- 提交：`399e534`（代码：PrimeObj + collapseaway）→ `a50ecd2`（台账）→ docs/205 + 两个 check 脚本哈希与第 7 路线（后续 commit）；已推送 origin/main。最终 exe 为 20:59:24 版本（`399e534`）。
