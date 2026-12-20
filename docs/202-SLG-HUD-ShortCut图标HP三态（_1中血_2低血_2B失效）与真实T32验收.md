# docs/202 SLG 真实 HUD 第五轮：ShortCut 图标 HP 三态 `_1`（中血）/`_2`（低血）/`_2B`（失效）+ 悬停 `_1f`/`_2f`

> 2026-12-20（Round 18）。按伪 C `sub_46E940` L76251-76461 取证，把左列 6 个快捷槽图标从固定 `pgubt{i}_0/_0f` 扩为按单位当前 HP 比例的真实三态 T32 变体；`pguem1/2`、`pgusel`、控制台淡入/焦点/手柄、时间不变。`pgured{i}.rat`/`pgumax{i}.rat` 与 PrimeObj 细血条仍未接（见 §4）。M2 战斗规则本轮无改动。

## 1. 取证（子代理 hud-bars2 核对伪 C；本模型复核 slgf32_assets.tsv 与渲染结果）

- 每槽图标组 7 张真 T32（ShortCut `key=100+7*i+k`，i=0..5）：`pgubt{i+1}_0/_0f/_1/_1f/_2/_2f/_2B`（26×26 @(16, 291+30i)，prio 33024 常态 / 33026 f 焦点态；见 `_tmp/hud-rev/slgf32_assets.tsv`）。
- `sub_46E2C0` L75953-75968 只载入 7 张，初始仅 `_0` 按占用 `this[1496+4*i]` 可见（docs/185 §2.3）。
- `sub_46E940` L76251-76461（每帧）：
  - 单位对象解析失败 → 只亮 **`_2B`**（L76372-76374，失效/坏数据态）。
  - 否则 `r = unit[135] / unit[134]`（**当前 HP / 最大 HP**；对应本实现 `unit+540/+536`）：
    - `r > 0.5` → `_0`；
    - `0.25 < r ≤ 0.5` → **`_1`（中血）**；
    - `r ≤ 0.25` → **`_2`（低血）**。
  - 非悬停显示上述偶数/基础态；鼠标悬停占用槽时亮对应奇数 **f** 态：`_0f/_1f/_2f`（选中光标仍是独立 `pgusel`；低燃料警告仍是独立 `pguem1/2`，L76296-76313）。
  - `pgured{i}.rat` 仅 `r ≤ 0.25` 时亮（L76276-76281）；`pgumax{i+1}.rat` 仅 `i>0` 且 `unit[139] ≥ 100` 时亮（L76317-76329）——它们是动画帧（`.rat`），**不是**图标三态；真 HP 细条是同函数 L76650-76831 的两个 PrimeObj（L76022/76032）按单位比值每帧画顶点。

## 2. Rust 实现

- `hud.rs`：
  - `SlgHud` 新增五组真 T32：`icons_mid`（`_1`）、`icons_mid_f`（`_1f`）、`icons_low`（`_2`）、`icons_low_f`（`_2f`）、`icons_broken`（`_2B`）；加载 ShortCut `102+10i..106+10i`（6 槽 × 5 张 = 30 张新贴图），缺/错仍记 `warnings`。
  - `hp_icon_state(hp, max_hp)`：`max_hp<=0 || hp<0 → 3`；`r>0.5→0`；`r>0.25→1`；否则 `2`。模块注释更新。
- `scene.rs`：新增 `aw_slot_hps()`（前 6 个 AW 的 `(hp, max_hp)`；每次渲染取当前值，含阵亡 `hp=0`）。
- `render.rs::build_real_hud` 图标循环：按 `aw_slot_hps()` 算 state 选基础贴图（`_0/_1/_2/_2B`）；悬停占用槽用 `state_tex(t,"f")` 找对应 `_0f/_1f/_2f`（`_2B` 无 f 回退）；`state_tex` 的 f 搜索扩展到 `icons_mid_f`/`icons_low_f`，并保留 5 项布局断言（slot0 `(16,291)`，y 步进 30，prio 33024/33026）。
- 未改 M2 规则、输入、相机、3D 或 HUD 其他层；渲染层仍只是把真实 T32 按原 priority 升序叠进同一条画布。

## 3. 测试与真机验收（最终 release exe）

- 最终 exe：**2026-12-20 20:03:12，9,673,728 B，SHA256 `35FB5234EB100D66A7135192EEF3D4CD2C7AE8E3AED6DF474A4A0285AE4A92D0`**；`build_release.ps1` 确认比代码 commit `9c9939f` 新。代码提交：`76908f5`（三态主体）→ `9c9939f`（悬停查找 `_1f/_2f` 修复）→ 台账 `6747aca`（基线 `9c9939f`，21 passed）。
- 单测：`hp_icon_state_thresholds_match_sub_46e940` 8 个边界（30000/15001→_0；15000/7501→_1；7500/0→_2；max=0/负 HP→_2B）；`real_slgf32_first_frame_textures_load` 追加 6 槽×5 变体 = 30 张真实 T32 名称/布局/prio 断言且 `warnings` 空；全量 `cargo test -p desktop --bin desktop` → **1611 passed / 0 failed / 10 ignored**（44.76s）；`rt-gfx` 176+4 passed。
- 自测脚本基线更新（docs/202 新像素哈希；逻辑断言不变）：`check_slg_m2_beam.py` **39/39**、`check_slg_hud.py` **18/18**、`check_slg_gate.py` 6 阶段 **6/6 PASS**（exit 0）。
- **真机逐像素变化只在左列图标 x=16..41/y=291..407**（对照旧 docs/200 exe 旧图，PIL `ImageChops.difference(...).getbbox()`）：

| 路线 | 画面 | 旧哈希 → 新哈希 | 新旧差异 bbox | 实际看到 |
|---|---|---|---|---|
| beamtest | 01_waiting | 69DA8DD12A3CBE30（不变） | — | 全满血 `_0` |
| beamtest | 02_after_command | 218EB98CA01D6EFB → **1B9F67169AE8C526** | (16,291,42,317) | 槽0 MU100 中血 **`_1` 黄/金框**（`_tmp/hud_hpicons_beam02.png` 已目视：旧蓝 `_0`、新黄 `_1`） |
| beamtest | 03_mid | 15346B5389B74806 → **F511D3F57F464CDD** | (16,291,42,377) | 槽0..2 低血/阵亡 **`_2` 红**；槽3..5 蓝 `_0` |
| beamtest | 04_verdict/05_finished | 098843A8C48D3EAD → **2FC6A48B343F0333** | (16,291,42,407) | 槽0..3 红 `_2`（AW2/6，槽4/5 存活蓝）；`PASS GameOver frames=317`、日志/伤害数值不变 |
| 默认 0111 | 02_after_command | C9DBC1530CF58074（不变） | — | 开场全满血 `_0` |
| 默认 0111 | 03_mid | F23BD67F4A371EFD → **638E9B633DEDB161** | (16,291,42,377) | `_tmp/hud_hpicons_mid.png` 已目视：槽0..2 红 `_2`、槽3..5 蓝 `_0` |
| 默认 0111 | 04_verdict/05_finished | 5A464C40677A9D19 → **2ECD71F1E01FEAE5** | (16,291,42,377) | `read_image` 新 verdict：AW 3/6 EF 0/13 code=1（勝）、时间014:46.49、真实舰船模型正常；槽0..2 红（阵亡/低血）、槽3..5 蓝存活 |
| 0121 result | 全部 7 张 | 7751…/79A7…/7C3A…/0A3F…/378E…/875D…/DC95…（全部不变） | — | 该路线未出现中/低血槽 |
| lowfuel | 02 | 5DF7866F53C97EDE（不变） | — | pguem1/2 仍叠加在槽2/3（`_0`） |
| lowfuel | 03_mid | CAAED75A1FEA5559 → **D184444E6F81AFE4** | 相对新默认：pguem 区仍在 | pguem 黄/红 E + HP 三态同时生效 |
| lowfuel | 04_verdict/05_finished | 73B5102743FCADFC → **77A0ED2E162D148E** | — | 低燃料警告在冻结画面仍保留 |
| hoverslot | 02 | 9E094A3F26C048CB（不变） | — | 槽0 满血 `_0f` + pgusel 同旧基线 |
| hoverslot | 03_mid | BF6BB7C1F9A63F60 → **487FFB964F89E421** | 相对新默认 (16,291,52,317) | 槽0 低血悬停 **`_2f`**（x16..41）+ `pgusel`（x42..52，y295..317） |
| hoverslot | 04_verdict/05_finished | AC17EEF6F6CD0FF4 → **7374C49B868B7350** | 相对新默认 (16,291,42,317) | 冻结后仅槽0 `_2f` 焦点图标保留、pgusel 消失（与旧行为一致） |

- 关键对照：修复 `9c9939f` 前 hoverslot verdict 曾与默认 verdict 同哈希（`_2` 找不到 `_2f` 回退）；扩展搜索后 hoverslot 03/04 正确显示真实 `pgubt1_2f.t32` 并产生上述 (16,291,52,317)/(16,291,42,317) 差异。

## 4. 边界与未接

- 本轮只接 **T32 图标三态 + 对应 f 态**；`_2B` 的“对象解析失败/失效”仅由 `hp_icon_state` 的 `max_hp<=0 || hp<0` 映射并在单测覆盖，正常三路线未触发（我方单位始终在表且 HP≥0）；阵亡单位 `hp=0` 按原公式落在 `_2` 红，不是 `_2B`（默认局 verdict 已目视验证）。
- **未接**：PrimeObj 真实 HP 细条（L76650-76831，两个三角形条按当前/最大 HP 每帧顶点）；`pgured{i}.rat`（`r≤0.25` 时亮）；`pgumax{i+1}.rat`（`i>0 && SP≥100`）；`pguem` 已在 docs/197 接；图标以外左列文字等。`pgured/pgumax` `.rat` 需接 `.rat` 50 帧播放（仓库有 fmt-rat，但 HUD 目前只有 T32 路径），与 PrimeObj 条应分开做，不能用静态图代替动画。
- 仍缺（p3g active）：SP 回充/再次开火与三标志门控/最后攻击者（docs/196）、槽1目标重取细节、射界/提前量/朝向、真实光束对象/轨迹/特效、AI/移动/任务；0x1001（docs/196）与 0x1004（docs/201）已证不能按武器做。
- 提交：`76908f5` + `9c9939f` + 台账 `6747aca` + 本轮 docs/202 与脚本更新（后续 commit）；已推送 `origin/main`。最终 release exe 为 `9c9939f` 构建的 20:03:12 版本。
