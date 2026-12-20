# docs/208 SLG 真实 HUD 第十轮：`pgured0..5.rat` 低血红闪 + `pgumax1..5.rat` 满 SP 绿闪（真 `.rat` 关键帧 + 真 T32 + 缩放 alpha blit）

> 2026-12-20（Round 24）。接上 docs/207 预研的 ShortCut `.rat` 闪烁层：`pgured0..5.rat`（30×30 实心红方块，prio33121）在槽 HP/maxHP ≤0.25 时显示（低血红闪）；`pgumax1..5.rat`（22×22 实心绿方块，prio33153）在槽>0 且 SP≥100 时显示（满 SP 绿闪）。用 `fmt_rat::Rat::parse` 真解析 `.rat`，`rt_rat_scene::plan_frame` 按真实关键帧插值（alpha/stretch/pt），新 `blit_rat_quad` 做缩放 alpha 混合；HUD 时钟驱动 60fps、50 tick 循环。

## 1. 取证（回读 `sub_46E940` + 子代理 rat-logic 核对）

- `sub_46E940` 每槽块 `v4 = this+460`（6 槽 ×64B；占用门 `this+1496+4i`，L76239/76245-48/76335-40）。按资源表与 Show 条件对齐：
  - `v4+0` = **`pguem1`**、`v4+4` = **`pguem2`**（L76291-76314：先隐二者；`q=fuel/maxFuel < 1e-4` → Show(pguem2,1)；`q < .25` → Show(pguem1,1)；docs/197 已接，复核对齐）。
  - `v4+8` = **`pgumax{i}.rat`**（仅槽 i≥1；L76317-76329：`slot>0 && unit[139](SP) ≥ 100` → Show(…,1)，否则 Show(…,0)；槽0 无 `pgumax0.rat`，代码也不会访问）。
  - `v4+12` = **`pgured{i}.rat`**（L76262-76289：`r = unit[135]/unit[134] = HP/maxHP`；`r ≤ 0.25` → Show(…,1)；`r>0.5` 或 `.25<r≤.5` → Show(…,0)）。
  - `v4+16` = `pgubt` 基础图标（L76331-76333 占用槽恒 Show(…,1)；图标三态由 state 选择，docs/202）。
- `probe_rat.py` / `fmt-rat` 真值：
  - `pgured0.rat` 288B，fps60，frame=50，fade_in=0/fade_out=50，priority=**33121**，state16=0x8EEC；对象 `pgured.t32` 30×30 center=(15,15) pt=(14,289+30i)；关键帧：t0 alpha00 stretch86；t7 alpha00 stretch86；t28 alphaFF stretch97；t42 alphaFF stretch106；t50 alpha00 stretch136。探针 t=28 像素为**实心红方块**（`_tmp/ratprobe_pgured0_f28.png`）。
  - `pgumax1.rat` 248B，fps60，frame=50，priority=**33153**，state16=0x0102；对象 `pgumax.t32` 22×22 center=(11,11) pt=(18,323+30(i-1))；关键帧 t0/7 alpha00 stretch100；t28/t42 alphaFF stretch100（无 t50 键）。探针 t=28 为**实心绿方块**（`_tmp/ratprobe_pgumax1_f28.png`）。
  - ShortCut 表：`pgured{i}` = #108+10i（i=0..5）；`pgumax{i}` = #117+10(i-1)（i=1..5）。

## 2. Rust 实现

- `hud.rs`：
  - `pub(super) struct HudRat { rat: fmt_rat::Rat, surface: fmt_image::Surface }`；`HudRat::plan_quad(tick)`：`TextureTable::insert(obj.name,w,h)` → `rt_rat_scene::plan_frame(&rat, tick % rat.frame, &tt)` → 取第一个 `visible` 的 `SceneQuad`（已按真关键帧插值 pt/stretch/alpha）。
  - `load_rat(assets, table, "ShortCut", key)`：读 `.rat` 真字节 → `fmt_rat::Rat::parse` → 读其对象贴图名（`pgured.t32`/`pgumax.t32`）→ `fmt_image::Surface::decode`；缺/错记 warnings。
  - `SlgHud` 新增 `rats_red: Vec<Option<HudRat>>`（6 项，#108+10i）与 `rats_green: Vec<Option<HudRat>>`（6 项，槽0 None，#117+10(i-1)）；全部真资产载入成功（无新增 warning）。顶部与 info 文案更新（不再把已接项写成未接）。
- `scene.rs`：
  - 新增 `hud_rat_elapsed_ms: f32`（初值0）；`tick()` 在等待冻结 `return` 前按 raw dt 累加毫秒（HUD 时钟等待期照常走，与 hud_fade/console 一致）；`hud_rat_tick() = (ms*0.06) as u32`（60fps → 1 tick≈16.67ms）。
  - `#[cfg(feature="debug-tools")] debug_rat_sp_full()`：仅 `--cam-script ratgreen` 用，把 6 个 AW 的 `sp`/`halo_sp` 置 100（不改 HP/燃料/规则/结算）——因 `mp01_1_1` 的 AW 解析 SP 全为 0，正常玩法当前不会出现满 SP 绿闪。
- `render.rs`：
  - 新 `blit_rat_quad(c, rat, quad)`：按 `SceneQuad.dest`（pt/stretch 插值后整数矩形）最近邻采样，源 RGB×tint（q.tint=0xFFFFFF 时不变）、源 A×q.alpha/255，再按 `blit_hud_tex` 同一 alpha 合入画布。
  - `build_real_hud`：`slot_bars = scene.aw_slot_bars()` / `rat_tick = scene.hud_rat_tick()`；条件收集：
    - `HP/maxHP ≤ 0.25`（`max_hp>0` 时按 f64 比值；max_hp=0 视为 0）→ `pgured{i}`；
    - `slot>0 && u.sp ≥ 100` → `pgumax{i}`；
    按 `(rat.priority, slot-order)` 排序，与 T32 层同一绘制次序：在第一个 `priority > rat.priority` 的 T32 层前绘制（红33121/绿33153 在图标33024/33026 之上、pguem33280 之下；同优先级 red 先、green 后 → 绿盖红）；所有层后补画剩余 rat；PrimeObj 三色细条仍最后画（x2..14 不重叠）。
  - `HudRat::plan_quad` 的 tick 取模 frame=50：t42→t50 的 alpha 从 FF 插值到 00（t49 接近透明）再回 t0 alpha0；`pgumax` 无 t50 键，t42..49 保持 FF，t0 跳回 alpha0。
- `debug/slg.rs`：新增 `--cam-script ratgreen`（frame3 调 `debug_rat_sp_full`；0 个输入事件）；usage/`debug/mod.rs` 更新。

## 3. 测试与真机验收

- 新单测 `real_pgured_pgumax_rats_load_and_plan_from_real_keyframes`（真资产）：6 红 + 5 绿（槽0 None）全部载入；priority 33121/33153；frame50/fps60；surface 30×30/22×22；对象名 `pgured.t32`/`pgumax.t32`；t0 `plan_quad(0)==None`（alpha00）；t28 红 `alpha=255`、dest 约 29×29@(14,289+30i)；绿 `alpha=255`、22×22@(18,323+30(i-1))。
- 全量 `cargo test -p desktop --bin desktop`：**1617 passed / 0 failed / 10 ignored**（45.21s，在 rats 代码 `2dcc0fc` 上；之后仅加 debug 探针 ratgreen，未改产品逻辑）；`behavior_evidence` 21 passed（基线 `eff71df`）；`check_slg_gate.py` **6/6 PASS**；`check_slg_m2_beam.py` **39/39**；`check_slg_hud.py` **102 断言 / 10 路线全部通过**。
- **最终 release exe**：2026-12-20 21:48:23，9,722,880 B，SHA256 `16301384D0D7F74ECF40C3481D26B18F4AB9721D542875E60132EC15F53CBA1D`；由 `eff71df` 构建（`2dcc0fc` HUD rats 主体 + `eff71df` ratgreen debug 探针）；台账 `355cab1`（基线 `eff71df`）。

### 3.1 低血红闪（红方块 `pgured`，自动触发）

- 默认 0111 verdict 新哈希 `C389A8471A0EED56`（旧 `4042D79F297DAA6C`；finished 不变）；放大裁切 `_tmp/hud_rats_default_verdict_col.png`（x0..50,y285..475）目视：**槽0/1/2 整块图标区被半透明红色方块覆盖**（这三个槽低血/阵亡 → HP 比例≤0.25），底下的舰船图标透出呈红/橙；槽3..5 无红闪保持原蓝青图标。红闪 alpha 随全局 tick 处于中段（约 140/255），对应 pgured 关键帧插值。
- `hpstates` after_command 由旧 `AD88F0FBA3906C2C` → 新 `75C99ADA99765CCF`，裁切 `_tmp/hud_rats_hpstates_after_col.png`：槽1（MU101 10% HP → `_2` 低血）被红方块叠成粉/紫色；槽0（80%→debug后受击落 `_1` 黄）无红闪保持金黄；槽2（`_2B` 深蓝，max_hp=0 比值按 0）在 t≈10 的初始低 alpha 下仍偏深蓝带微红；validates 条件只在 r≤0.25。
- 相位相关零变化：default waiting `3FCE…`、mid `5858425B6DA87864`、beam 02 `5EB0…`/03 `AFFF…`、0121 四图哈希不变（这些时刻 rat tick 落在 alpha≈0 的帧段），符合逐帧动画预期而非全局改色。

### 3.2 满 SP 绿闪（绿方块 `pgumax`，`ratgreen` 探针）

- 命令：`--debug slg --payload 0x0111 --auto confirm --expect advance --cam-script ratgreen` → **exit 0，PASS Advance frames=857 shots=5**；日志 `_tmp/slg_sandbox_ratgreen.log`：`[HUD-调试] AW 6 槽 SP（+556）与光环SP（+852）置 100 → 槽1..5 应显示 pgumax1..5 真 .rat 绿闪（仅 --cam-script ratgreen）`、`frame=3 相机输入脚本 ratgreen（0 个事件）`；战斗 timing 与默认一致（`code=1 @t=13.51s frame=818`）。
- 新哈希 `_tmp/slg_shots_ratgreen/`：`01=3FCE77E7C8B49479 / 02=0BA68E57586CA9BF / 03=A3788EB7A9CDA823 / 04=4750A7FA1555F48F / 05=171847B05C84E5A7`。
- 目视 `_tmp/hud_rats_green_04_verdict_col.png`：verdict 左列 **槽1..5 被半透明绿色方块覆盖**（槽3..5 蓝青图标变绿；槽1/2 因同时低血先叠红再叠绿 → 呈棕黄/橄榄色，绿 prio33153 盖在红33121 之上）；槽0 无 pgumax0（仍只见低血红闪）。同帧 PrimeObj 细条在槽1..5 出现第3根黄色满 SP 条（slot0 仍只有两根）——与 SP≥100 条件互相印证。`_tmp/hud_rats_green_02_after_command_col.png`（t≈10，绿 alpha 尚小）图标只带轻微偏绿/无明显绿块，说明 alpha 随 keyframe 渐入而非常亮。

### 3.3 新哈希总表（只列有变化的项；未列者保持 docs/207 值）

| 路线 | 02_after_command | 04_verdict | 05_finished |
|---|---|---|---|
| beam | — | `4EBA656C68A9B343` | `D97D923838F6595C` |
| default 0111 | — | `C389A8471A0EED56` | — |
| lowfuel | — | `6B7B3E2CBC050FA4` | — |
| hoverslot | — | `F57CB2775521FA21` | — |
| hpstates | `75C99ADA99765CCF` | `E26C335643820588` | — |
| hpstateshover | `50114654BD4A7124` | `5E3A78A0290580A5` | — |
| collapse | — | `B8CB6AD34653E9FA` | — |
| collapseexpand | — | `B5BAB3BF8ACBF9C3` | — |
| collapseaway | — | `FF2AD6BBBDAFA01E` | — |
| cambutton | — | `EE6A77BFA9052C61` | — |
| cambuttontwice | — | `BC9C04A513D05900` | — |
| ratgreen（新路线） | `0BA68E57586CA9BF` | `4750A7FA1555F48F` | `171847B05C84E5A7` |
| 0121（beam 内 result 回归） | 全部不变：01 `EC219E67F154209B` / 02 `4F09FC0F6709A7BC` / 03 `424D33984225AA1E` / 04 `708E282AD6158A49`；结算 `378EA9AF25553C8D/875D67D68A3CE5AB/DC95508A57EB86D5` | | |

（ratgreen 的 01 与所有路线 01 均为 `3FCE77E7C8B49479`；其余未列出的 02/03/05 与 docs/207 相同。）

## 4. 诚实限制（务必与真机结论区分）

- **未证实的引擎语义**：`CGRat::Show/Update` 所在实现不在现有伪 C（子代理查 `ida_pseudo` 无 CGRat::Show/Update 定义，symbols 仅构造/Open）；因此“Show(1) 是否重置时间轴、播完 50 tick 是停末帧还是循环”没有直接反汇编证据。本实现取最符合资产关键帧的假设：**全局 raw-dt 时钟从 HUD 启动累计、tick 对 frame=50 取模循环、Show 只控制可见性**（等待冻结期钟照走）。若原版实际是 Show 重置或停帧，红/绿闪的相位/出现时刻会与本实现不同；需要后续反汇编 `Iks2DGrp.dll` 的 CGRat 更新/Show 或做单 rat 采样实验来校正（docs/207 §3 已列步骤）。
- 采样用最近邻（30×30→26..40px 与 22×22 纯色块，视觉无色差；若带 alpha 细节的其它 rat 需线性过滤）；tint 实现在但这两张 rat 的 RGB 为白（色彩来自 T32 本身红/绿）；不含 rat 音效；`pgured` 在阵亡槽（HP=0）同样按 r=0≤0.25 显示（与伪 C 的 Show 条件一致）；`pgumax` 需要 SP≥100 才显示（正常 mp01_1_1 AW 解析 SP=0，只有 ratgreen 探针/未来 SP 回充后可触发）。
- 仍未接：`pgcbt03..07` 其余动作（不硬造）、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效、`pgsrc30.rat`；M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。
- 提交链：`2dcc0fc`（HUD rats 主体）→ `2387a1c`（台账）→ `eff71df`（ratgreen debug 探针）→ `355cab1`（台账）→ docs/208 + `check_slg_*` 哈希/第 10 路线（后续 commit）；已推送 `origin/main`。最终 exe 为 21:48:23 版本（`eff71df`）。
