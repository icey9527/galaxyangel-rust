# 238 — SLG M2 `m2heavy` WE202 槽3 真实弹体可见绘制：`oe403A.mox` 真实 LOD0 3D 网格 + 06 跟拍近景

> 2026-12-22，子代理 `impl-we202mesh`。**只增 debug `m2heavy`**；不改规则/伤害/冷却/燃料/火控/旧路线；不 commit/push。
> HEAD `b351c3c`，工作树 5 个文件未提交。最终 exe 见 §7。前置：docs/181 §2.1（mox `[Mesh] #0..#N` = LOD 档）、docs/180、docs/236 §2/§7、docs/237。

## 0. 结论（TL;DR）

1. **用真实 3D 网格，不是 billboard/合成几何**：`oe403A.mox`（weapon 表 `#4`）→ `[Mesh] Num=4` → `oe403A_0..3.x`，按 docs/181 §2.1 是同一模型的 **LOD0..3**；只画 **LOD0 = `oe403A_0.x`**（最高细节：**2 part / 672 展开顶点 / 224 三角**，真实贴图 `oe403U00.bmp` 128×128、24bpp BMP → RGBA8 alpha=255）。`_1/_2` 为 LOD1/2（144/70 三角）**不叠加**，`_3.x` 是 16B 空 xof 头。骨架 `oe403A_frame.x`（`oe403 z=+9.9`、`oe403_nozzle_01 z=−7.1925`）。
2. **加载仅 debug m2heavy**：真实 3D 已含旧 31 个 `fx_models`（0..30 逐项不变）；`oe403A` 追加为 **`fx_models[31]`**。默认/旧 m2approach/m2gunfight 的 loader 不加载它、不重上传、不提交 draw。
3. **每 tick 每枚 active `We202Missile`**：世界矩阵 = 真实 `pos` + 速度 `dir`（局部 +Z→dir，+Y→世界 Y 投影；退化方向安全回退），真实尺度 **1.0**、普通**不透明受光**管线（`additive=false`，6 个旧 FX 的加法混合不影响它）；`age=0` 发射当 tick 起可见；命中/到期/目标死亡/判定后 `active=false` → 不画。
4. **06 真机可见**：`06_we202_missile_flight` 改在 **LAUNCH+48 tick = f=1580**（旧 f=1546）；t=26.208s、age=0.8000s、speed=450.00、pos=(-8644.619,594.017,3515.403)、dir=(-0.72321,0.00545,0.69060)。仅该窗口（f=1580..1584）侧后上方跟拍：eye=(-8557.04,615.85,3563.13)、look=(-8651.57,599.95,3522.04)、dist=104.30。`read_image` 目视：**640×480 画面中下部、HUD 顶栏/底栏之间清晰可见真实白蓝金属弹身+红色鼻锥/尾段+尾部喷口群，约 246×64 px**。新 06 SHA256 **`A9D00106DE130BFB3356071A2DFC8F86D229902B7F0FB1C4522E100EBD0A8DE5`**。
5. **真机**：`exit=0 PASS outcome=GameOver frames=3309 shots=18`（18 张，未增图）；`[SLG-WE202-MESH]` **329 行** = 1 启用 + 1 机位 + 326 逐帧 draw（f=1532..1857）+ 1 收尾；draw 计数 `0→2` 1 次、`2→2` 325 次、`2→0` 1 次（f=1858 命中 tick）。
6. **规则不变**（与 docs/237 一致）：WE200 would=86 fired=86 hits=82 hp_dmg=25800 formula=25830；WE202 would=1 fired=1 hits=1 dmg=4200 formula=4200 expired(maxAge/targetDead)=0/0；HP 30000→22125→17925→…→0、fuel=9149、killer=WE200、bridge_calls=0 beam_shots=0。
7. **哈希**：18 张里 **16 张与 docs/237 留档逐张同 SHA256**；DIFF 的是 06（预期）与 **03_state1、05_first_we202_launch_muzzle** —— 03 恰是 LAUNCH 当 tick f=1532（age=0），05 是 LAUNCH+2 f=1534（age=0.033s），真实弹体自 age0 起逐 tick 绘制，这两张也自然出现真实导弹（主代理确认保留此真实语义，不为旧哈希隐藏弹体）。**默认 5/5、旧 m2approach 15/15、旧 m2gunfight 20/20 逐张同哈希**，时点/机位/规则未动。
8. **测试**：`cargo test --offline -p desktop --bin desktop` → **1754 passed / 0 failed / 10 ignored**（基线 1751/10，+3 个新纯测试）；`cargo check --offline -p desktop --no-default-features` OK。

## 1. 改动文件（5 个，全部工作树未提交；`git diff --numstat` +1080 / −20）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/real3d.rs` | +796/−6：`WE202_MISSILE_*` 常量、`We202MissileState`、`fx_we202_missile`/`fx_we202_missile_draws_last` 字段、`we202_missile_world`/`we202_missile_plan`、`load_we202_missile_model`/`load_we202_missile_layer`（LOD0+骨架+BMP+普通受光）、`load_with_missile`/`load_default_heavy`、`enable_we202_missile`（已加载后追加+一次重上传）、`debug_frame_m2we202_missile_closeup`、`draw_effects_with_weapons_and_missiles`（旧 `draw_effects_with_weapons` 转调空弹体输入，旧签名保留）；+3 个新单测（资产/姿态多枚/机位投影） |
| `apps/desktop/src/modes/slg/scene.rs` | +215/−5：`M2HEAVY_WE202_FLIGHT_SHOT_DELAY=48`、`..._WINDOW=4`、跟拍机位常量；`we202_missile_states()`（仅 active 的 We202Missile 只读投影；非 debug 恒空）；`sprites()` 传入弹体输入、计数并逐帧打 `[SLG-WE202-MESH]`（命中归零收尾一行；`[SLG-FX]` 仍只计 0x1002 层，弹体 draw 已从 fx_drawn 扣除）；仅 m2heavy setup 后首帧对已加载 real3d 惰性追加弹体；heavy 窗口 f=LAUNCH+48..+52 跟拍机位+日志；`ensure_real3d` 在 heavy 已置位时改走 `load_default_heavy` |
| `apps/desktop/src/modes/debug/slg.rs` | +11/−8：`M2HeavyShot::We202Flight` 到期条件 `f+14` → `f+M2HEAVY_WE202_FLIGHT_SHOT_DELAY(48)`（仍要求 target_alive / active>0 / hits==0）；注释与单测同步；其余 12 张 due 逻辑不动 |
| `apps/desktop/src/modes/slg/mod.rs` | +3/−1：导出 `M2HEAVY_WE202_FLIGHT_SHOT_DELAY` |
| `apps/desktop/src/modes/slg/tests/mod.rs` | +55：整局 m2heavy 测试逐 tick 追加断言（可视输入数 = `we202_active_shots`；pos/dir 有限、|dir|=1、0≤age<30、250≤speed≤800；命中后为空；记录 06 时点真实 pos/dir/speed/age；判定后为空） |

未改：`crates/fmt-x`（严格解析器/测试一行未动）、默认局、输入站点、伤害/冷却/燃料/火控/移动公式、`verify` 脚本、旧 01-05/07-13 时点与取景。

## 2. 只读资产核验（全部走 `_tmp/we202mesh_files` 只读解出的原始条目；未解包/回封 `D:\ga\Dat`）

容器条目（Python `we200fx_probe.lookup` 只读流式；gadat020.pak）：`oe403A.mox` #921 765 B；`oe403A_0.x` #12 17304 B；`_1.x` #24 11480 B；`_2.x` #41 7088 B；`_3.x` #59 **16 B**；`oe403A_frame.x` #3112 543 B；`oe403U00.bmp` #2209 49208 B；`oe403M00.bmp` #1922 12344 B；`oe403L00.bmp` #1887 3128 B。

**`fmt_x::parse_mox(oe403A.mox)`（现有严格 parser 直接解析，无新增/修改）**：
- `mesh_names = ["oe403A_0.x","oe403A_1.x","oe403A_2.x","oe403A_3.x"]`（`[Mesh] Num=4`，`oe403A.mox` 段：MeshModel(空)/Description/Mesh/LOD/Motion）
- `frame_name = Some("oe403A_frame.x")`；`tex=None`、`quad=None`、`particle_atlas=None`（不是 billboard）
- `motion_count = 0`（`[Motion] Num=0` → 无 motion，静态首帧真实网格）；`[LOD]` 原始值 `(0,"0.006400"),(1,"0.004000"),(2,"0.000510"),(100,"0.006200"),(101,"0.003900"),(102,"0.000500")`（未用）
- `description = {Mode:0, Cull:3, Specular:1, Overwrite:0, Gouraud:1, Light:1}` → 普通受光（Light=1）

**`oe403A_frame.x`（`parse_xof` + `extract_frame_worlds`）**：`SCENE_ROOT`(0) → `oe403_Root_01`(0) → 子帧 `oe403` 平移 **(0,0,9.9)**、`oe403_nozzle_01` 平移 **(0,0,−7.1925)**（二者同级；矩阵单位旋转）。`oe403_nozzle_01` 即武器表 #211 的喷口命名帧，真实存在；本次未单独绘制尾焰/nozzle。

**各 `[Mesh]` 档（`fmt_x::load_static_x_with_skeleton(mesh, frame)`；单测 `we202_missile_model_is_real_oe403a_mesh_at_real_scale` 直接复核）**：

| mesh | 文件 B | 原始顶点/面 | part | 展开顶点/三角 | 贴图（材质 0 / 1） | 说明 |
|---|---:|---|---:|---:|---|---|
| `oe403A_0.x` **(LOD0，绘制)** | 17304 | 271 / 224 | 2 | **672 / 224** | `oe403U00.bmp`(128²) / `oe403U00.bmp`(128²) | part0 96v/32t（x/y±3、z −4.1..9.4）+ part1 576v/192t（x/y±1.89、z −5.819..25.050） |
| `oe403A_1.x` (LOD1，不叠加) | 11480 | 179 / 144 | 2 | 432 / 144 | `oe403U00.bmp` / `oe403M00.bmp`(64²) | 96v/32t + 336v/112t |
| `oe403A_2.x` (LOD2，不叠加) | 7088 | 125 / 70 | 2 | 210 / 70 | `oe403U00.bmp` / `oe403L00.bmp`(32²) | 96v/32t + 114v/38t |
| `oe403A_3.x` (LOD3) | 16 | 0 / 0 | 0 | 0 / 0 | — | 仅 xof 空头 |

> 三档都含同一 96v/32t 基础件 + 逐档更少细节件、贴图 128²→64²→32² ⇒ 同一模型 LOD 阶梯（与 `ou02A.mox` 一致，docs/181 §2.1 已用 `--lod 1` 图证）；**只画 LOD0**，避免把 LOD1/2 叠在 LOD0 上重复绘制。

**真实尺度/朝向**（LOD0 骨架已烘焙）：x/y∈[−3,3]，z∈[−5.8185, 25.050] → 长 **30.8685** 世界单位、直径 **6.0**；AABB z 中点 **9.6157**。局部 **+Z = 弹头方向**（鼻端 +25.05，几何向 +Z 伸出），喷口帧在 −Z（z=−7.1925）；原点在尾部附近。`decode_bmp` 三贴图为 24bpp RGB→RGBA，alpha 恒 255：U 128×128 白/蓝金属+红色条纹；M 64×64、L 32×32 同款低细节贴图（LOD1/2 用，未加载）。**未见任何 alpha 混合需求** → 普通不透明受光管线（不是加法发光）。

**真实 billboard 降级（已核验，未采用）**：`oe250A.mox` gadat020 #924（349→564 B），段 `Description/Billboard/Mesh/LOD`；`parse_mox`：`tex=Some("oe250U00.bmp")`、`quad=Some([0,0,1,1,50,50])`、`mesh_names=[]`、`frame=None`、`desc={Mode:2,Cull:1,Light:0,Specular:0,Gouraud:1,Overwrite:0}`；贴图 `oe250U00.bmp` gadat020 #2207 12344 B BMP **64×64**（暗色，均值≈(17,13,6)）。`oe250B/C.mox` #934/#945 同为 564 B billboard；`oe403B.mox`(#930 635 B, 3 mesh) / `oe403C.mox`(#939 534 B, 2 mesh) 存在（weapon #5/#6，未被 DEBUG 读，本次不加载）。因 LOD0 真实 3D 网格可加载且真机清晰可见，**未使用 billboard**（保留为有据降级）。

## 3. 实现要点

- **加载**：`load_we202_missile_model` 读 `oe403A.mox` → 仅取 `mesh_names[0]`（`oe403A_0.x`，LOD0）→ `load_static_x_with_skeleton(x, oe403A_frame.x)`（失败回退 `load_static_x` 并 warning）→ 按材质拆 2 part；`decode_bmp` 真实 `oe403U00.bmp` 缓存进 `textures`。材质 `diffuse/emissive/specular/power` 取真实 `.x` Material，`lighting=mox.description.light!=0=true`、`additive=false`、`ambient=[1,1,1]`。模型 `ModelCpu{parts, motion: None, skeleton: Some("oe403A_frame.x")}` 追加为 **`fx_models[31]`**（旧 31 个逐项不动）。
- **加载时机修复（首跑 03:52 无弹体的根因）**：沙箱第 1 帧 `SlgScene::sprites` 已用默认 loader 建好 real3d（此时 `m2heavy` 未置位，`real3d_tried=true`）；`--cam-script m2heavy` 到沙箱第 3 帧才 `debug_m2heavy_setup()`。修复：`SlgScene::sprites()` 开头仅 `m2heavy_demo_enabled()` 时，若 `r3d.we202_missile_model_index().is_none()` → `r3d.enable_we202_missile(renderer)` 追加模型+贴图，已上传则 `release_gpu(renderer)` 后本帧 `draw()` 完整重上传一次（含新模型）。直接 heavy 加载走 `load_default_heavy`→`load_with_missile(..., true)`。默认/旧路线不进该分支。
- **姿态**：`we202_missile_world(pos, dir) = fx_model_oriented_at(pos, dir, up=[0,1,0], scale=1.0)`：行主序，局部 +Z→`norm(dir)`，+Y→世界 Y 在垂直 dir 平面投影，+X=Y×Z；`dir` 与 Y 平行或零/NaN 时用 [1,0,0]/[0,0,1] 回退，不产生 NaN；原点=真实 `pos`。每 tick 读 `We202Missile { pos, dir, speed, age, born_frame, active }`（`we202_missile_states` 仅 `active==true`；判定后空）；**不读/不写物理字段**。
- **绘制**：`draw_effects_with_weapons_and_missiles(renderer, fx, kills, we200, we202, missiles)`（旧 5 参 `draw_effects_with_weapons` 转调，传 `&[]`）。`we202_missile_plan(model, missiles)` 每枚 1 条 `FxDrawCpu{model:31, world, tint:1.0, motion_t:None}`；实际提交循环遍历该模型 2 个 part，每个 part 有真实贴图 → 1 `renderer.draw_mesh3d`（`material.additive=false` → 不透明管线，深度写/Less；`tint=1.0`）。**每枚 active 导弹 = 2 mesh draws**；无活动导弹 = 0。单独计数 `fx_we202_missile_draws_last`，`[SLG-FX]` 仍只计 0x1002 层（弹体 draw 从总计数中扣回，旧计数日志不变）。
- **日志**：有弹体时**每帧一行** `[SLG-WE202-MESH] f=.. t=..s draw prev → now（真实弹体 fx_models[Some(31)] oe403A.mox：LOD0=oe403A_0.x…2 part…active=N 枚；shot#id pos=(x,y,z) dir=(dx,dy,dz) |dir|=1.0000 speed=.. age=..s；…未改弹道/规则）`；draw 归零时补一行 `活动 We202Missile=0：命中/到期/目标死亡/判定后不再绘制`；另有 1 行启用模型（含完整资产数值）与 1 行 06 机位。
- **06 跟拍**：`scene.rs` 常量 `M2HEAVY_WE202_FLIGHT_SHOT_DELAY=48`、`WINDOW=4`（窗口 f=LAUNCH+48..+52）、`WE202_MISSILE_CLOSEUP_BACK=40 / SIDE=95 / LIFT=22 / LOOK_SHIFT_PER_DEPTH=0.0558`；`debug_m2we202_missile_closeup`：`center=pos+dir×9.6157`（LOD0 AABB 中点，只做相机看点）、`right=norm(up×dir)`、`eye=center−dir×40+right×95+up×22`、`look=center+up×(dist×0.0558)`（弹体落到画面中心下方 ≈50px）、`set_framing_cameras(yaw,pitch,dist,look)`。每 tick 由该 tick 真实 `pos/dir` 重算 → 真正跟拍；窗口结束下一 tick 由既有标准机位覆盖。与 05（LAUNCH+2..+10）、07（HIT+8..+18）不重叠。

## 4. 真机运行（最终 release；`GA_SAVE_DIR=D:\ga`、`GA_SHOT_DIR=_tmp\slg_shots_m2we202mesh\m2heavy`）

命令：`target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000`
→ **exit=0、PASS outcome=Some(GameOver)、frames=3309、shots=18**、wall≈28.5s；日志 `_tmp\slg_m2we202mesh.log`。

- 装载：`[SLG-WE202-MESH] debug m2heavy 启用真实弹体 … fx_models[31] … LOD0：2 parts / 672 展开顶点 / 224 三角；真实 BMP 贴图 ["oe403u00.bmp"]（alpha=255）；lighting=2/2 additive=0/2 → 普通不透明受光管线；真实尺度 base_scale=1.0`。
- 首帧（f=1532 25.408s，age=0.0000、speed=250、pos=(-8443.324,592.500,3323.185)、dir=(-0.72970,0.00192,0.68376)）：`draw 0 → 2`。
- 飞行 f=1533..1857（325 帧）：`draw 2 → 2`；末帧 f=1857 t=30.825s age=5.4167s speed=800.00 pos=(-11136.384,612.792,5894.811) dir=(-0.72323,0.00545,0.69059)。
- HIT f=1858 t=30.841s：`draw 2 → 0（活动 We202Missile=0…不再绘制）`。
- 统计：`[SLG-WE202-MESH]` **329 行**：1 启用 + 1 机位 + `0→2`×1 + `2→2`×325 + `2→0`×1（其它 0 行）。飞行 326 tick 逐 tick 有日志。
- 06 机位日志：`t=26.208s f=1580 … shot#0 age=0.8000s speed=450.00 pos=(-8644.619,594.017,3515.403) dir=(-0.72321,0.00545,0.69060) eye=(-8557.04,615.85,3563.13) look=(-8651.57,599.95,3522.04) dist=104.30 … back=40,side=95,lift=22 … look_shift_per_depth=0.0558；看点=pos+dir×9.6157；真实尺度 1.0 不放大`。
- 规则账本（与 docs/237 一致，未变）：`WE200 would=86 fired=86 hits=82 HP实扣25800 formula=25830 ammo_fuel=430`；`WE202 would=1 fired=1 hits=1 HP实扣4200 formula=4200 expired(maxAge=0,targetDead=0) active=0`；目标 HP 30000→22125（WE200 累计）→**17925**（WE202 HIT f=1858，age=5.4333s、speed=800、traveled=3735.01、hitPos=(-11144.534,612.853,5902.593)、HP 22125→17925）→…→0（WE200 f=3089 HP 285→0）；fuel=9149；killer=WE200；`bridge_calls=0 beam_shots=0`；`state1_entries=2 state2_entries=1 reengage=1`；收尾夹具 f=3270、GameOver f=3308。

## 5. 06 新图与哈希

**06** `_tmp\slg_shots_m2we202mesh\m2heavy\slg_0111_m2heavy_06_we202_missile_flight.png`（640×480，1229438 B）
- due **f=1580**（旧 1546）；battle_elapsed 26.208s；age=0.8000s；speed=450.00；pos/dir 见 §4；HIT 在 f=1858，故处于真实飞行中段。
- `read_image` 目视：深空星场 + 既有 debug 横幅/HUD；画面**中下部（约 x 189..435、y 264..329）清晰可见真实导弹本体**：蓝/白金属弹身、红色鼻锥与红色尾段、尾部喷口群；长轴沿速度方向斜向右上；真实纹理清晰（非发光团、非占位几何、非只有星空/舰体）；位于 HUD 顶栏 58..174 与底栏 425..480 之间，不遮 HUD。投影几何测试（同资产/同姿态/同相机）得 screen x∈[189.0,435.3]（宽 246.3px）、y∈[264.5,328.8]（高 64.3px）、depth∈[97.0,111.1]，全部 672 顶点在 near=50 之外且 NDC 内。
- **新 06 SHA256 = `A9D00106DE130BFB3356071A2DFC8F86D229902B7F0FB1C4522E100EBD0A8DE5`**（旧 06 `2421BC7DC1B7F65DD54751F555D14B68753E9A8C9E5C021F1A59BA8734A2C18F`，旧图无弹体）。

**全部 18 张（最终 run；`DIFF` 仅相对 docs/237 留档）**：

| 文件 | 状态 | SHA256 |
|---|---|---|
| `slg_0111_01_waiting.png` | same | `E66A19EBB786A1DA54AD18CF94FED50B453199A23D38CC471277E1E6B38F6CB4` |
| `slg_0111_02_after_command.png` | same | `42DF42E9564FAD1CBC49E1BD1C45FFCDC9D3F2CFAB6B5CC36347166F8A1FF61E` |
| `slg_0111_03_mid.png` | same | `46BD00F11F5359057D782709D2C727FF06D2099685BC9290D3AD3E4B9A772C52` |
| `slg_0111_04_verdict.png` | same | `C4FFACF1F2D5739935783CC87CABAB2A237EE1BEA76A29E41C0DFACE5C1EBB54` |
| `slg_0111_05_finished.png` | same | `02506AE94649DD0FA4719CE42E18EF41F0008A7855E7B62C8E152C6C919D2B81` |
| `slg_0111_m2heavy_01_start.png` | same | `1A8558399446C1797E70E250DB10C75409E13276930679345A4F33FAFEB20191` |
| `slg_0111_m2heavy_02_approach_mid.png` | same | `C3948A2FB5C63D43932D9F45D529AFFACBDC43FAB4CDA7C3D93CEA434ABEF9F6` |
| `slg_0111_m2heavy_03_state1.png` | **DIFF**（f=1532=LAUNCH tick age0 → 出现真实弹体） | `B6467CB2312FCE454007C04445F52DA484C9AF38DA3E40CEDEA1D6781DE0ED3D`（旧 `A8DF8F48EB6C7ECD1E038859436F3FFA90BAC5097D00307F99F2867A298AA3C2`） |
| `slg_0111_m2heavy_04_state2.png` | same | `83C06E43618B46FF949555D6DCBB88E4933615DA40D0C9C8B5276672E903F858` |
| `slg_0111_m2heavy_05_first_we202_launch_muzzle.png` | **DIFF**（f=1534=LAUNCH+2 age0.033s → 枪口近景中弹体已在舰旁） | `5C53E3DBBAF9C0DE14BFDF716631DE9C00331F5635BB8535258696CFDA23A785`（旧 `A8FC4B8C3CBEC5AB27D82C33B7CA997276C9E0610E399355AFAA34C9BC646DDB`） |
| `slg_0111_m2heavy_06_we202_missile_flight.png` | **DIFF**（预期：真实弹体跟拍） | `A9D00106DE130BFB3356071A2DFC8F86D229902B7F0FB1C4522E100EBD0A8DE5` |
| `slg_0111_m2heavy_07_we202_hit_explosion.png` | same | `73EE677489A963B10867C1C48480A2DE28098E63B5DA0BC0DF2998AA0709A316` |
| `slg_0111_m2heavy_08_turn_state0_reengage.png` | same | `F8A8616D61B7BBA792D439F8DC9426740D4EC1BC23CA6068AA306C476DC8424E` |
| `slg_0111_m2heavy_09_reengage_state1.png` | same | `8CB5EA672FA90EA4F4145AB8A081976180DE91717A31F60CE56E6535F8C00D1A` |
| `slg_0111_m2heavy_10_reengage_we200_fire.png` | same | `A53B49450D6729CA31F91ED6537A4A06211F0DB7C8C231EA6EAF078F4E5A7F4F` |
| `slg_0111_m2heavy_11_target_killed.png` | same | `E63D7B19D014376F668B713F28CD795A5A85439FFD5877386C7D460DAFBEE697` |
| `slg_0111_m2heavy_12_kill_explosion_mid.png` | same | `67059759FFAEB5E97429510B191DA537DBC075057F08B65CE8316DE154E8E858` |
| `slg_0111_m2heavy_13_finished.png` | same | `5049DB2DA787B8BE60476BFF47DC041D62E8B6FB471A1483D89AF7246F31FFE0` |

> 03/05 的时点/机位/取景/规则一行未动；变化只来自“自 age0 起每枚 active 导弹绘制真实弹体”。已 `read_image` 目视 03（舰体+弹体）与 05（枪口近景+弹体在舰旁），主代理确认保留。

## 6. 测试与回归（最终 exe）

- **新增纯测试**（`real3d.rs tests`，均无 GPU）：
  1. `we202_missile_model_is_real_oe403a_mesh_at_real_scale`：默认 loader `fx_models.len()==31`、`we202_missile_model_index()==None`；heavy loader `==32`、`Some(31)` 且旧 0..30 逐项 part 数/顶点/索引/motion 绑定不变；`parse_mox` 核验 Num=4/Frame/Motion=0/Light=1；LOD1/2/3 只读核验（144/70/0 三角）且不叠加；LOD0 2 part/672 展开顶点/224 三角；真实 BMP 尺寸 128²、alpha 恒 255；`additive=false`、`lighting=true`；bbox x/y ±3、z −5.8185..25.050、中点=9.6157；`WE202_MISSILE_SCALE==1.0`。
  2. `we202_missile_pose_follows_pos_dir_and_supports_multiple`：局部原点=pos、+Z→dir、+Y⊥dir 且以世界 Y 为参考、三基向量长度 1；沿 +Z 长 30.8685；垂直/零/NaN dir → 全有限矩阵且仍锚定 pos；两枚活动导弹 → 2 条 draw（model=31、tint=1.0、motion_t=None），各自世界矩阵对应各自 pos/dir；空/NaN 输入 → 0。
  3. `we202_missile_follow_camera_frames_real_hull_inside_hud_safe_band`：真实 heavy 加载 + 真实 672 顶点 × 真实姿态 → 同 Renderer 的 view·proj 投影；全部 depth∈[97.0,111.1] > near=50、NDC 内、screen x∈[189.0,435.3]、y∈[264.5,328.8]（HUD 安全区 174..425，宽≥180px）；eye 公式；垂直俯冲退化方向仍可建机位；NaN → None。
- **整局测试强化**：`m2heavy_real_run_we200_we202_kill_mu201_with_real_counts_and_fuel` 逐 tick 断言 `we202_missile_states().len()==we202_active_shots`、pos/dir 有限、|dir|=1、0≤age<30、250≤speed≤800；命中后为空；06 时点（LAUNCH+48）实测 `f=1580 age=0.8000s speed=450.00 pos=(-8644.619,594.017,3515.403) dir=(-0.72321,0.00545,0.69060)`；326 个在飞 tick；结束后为空。规则数值不变。
- **`debug/slg.rs`**：`m2heavy_due_events_drive_13_shots` 更新为 `+47` 不触发、`+48` 触发 `We202Flight`；`m2heavy_cam_script_parses_and_shot_names` 不变（18 图命名/数量不变）。
- **全量**：`cargo test --offline -p desktop --bin desktop` → **1754 passed; 0 failed; 10 ignored**（日志 `_tmp\slg_fulltests_we202mesh.log`；基线 docs/237 为 1751/10，+3）。
- **`cargo check --offline -p desktop --no-default-features`** → OK（0 error）。
- **真机回归（最终 exe，env `GA_SAVE_DIR=D:\ga`；与 docs/237 留档 `_tmp\slg_shots_m2heavy\regress_*` 对比）**：

| 用例 | 命令（GA_SHOT_DIR=`_tmp\slg_shots_m2we202mesh\<dir>`） | 结果 | 对比 |
|---|---|---|---|
| 默认 0111 | `--debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 1200` → `regress_default0111` | exit=0 PASS Advance frames=857 shots=5 | **5/5 同 SHA256**（E66A19EB…/458F308A…/3BA4AE06…/8142111D…/37434A59…） |
| 旧 m2approach | `… --expect gameover --cam-script m2approach --max-frames 3500` → `regress_m2approach` | exit=0 PASS GameOver frames=2479 shots=15 | **15/15 同 SHA256** |
| 旧 m2gunfight | `… --expect gameover --cam-script m2gunfight --max-frames 10000` → `regress_m2gunfight` | exit=0 PASS GameOver frames=3410 shots=20 | **20/20 同 SHA256** |

## 7. 最终产物

- **最终 exe**：`target\release\desktop.exe`，mtime **2026-12-22 04:07:50**（本地），size **10,491,392 B**，SHA256 **`A3D720984DFBA60DA3A17879DFDADD8747CAC1B7011E93D38D667AB038D9658E`**（比基线 docs/237 的 03:12:11/10,458,112 B/`5C45C8FA…` 新；生效于本次全部真机 run）。
- 真机日志 `_tmp\slg_m2we202mesh.log`；截图 `_tmp\slg_shots_m2we202mesh\m2heavy\`（18 张）；回归日志 `_tmp\slg_default0111_we202mesh_regress.log`、`_tmp\slg_m2approach_we202mesh_regress.log`、`_tmp\slg_m2gunfight_we202mesh_regress.log`；回归截图 `_tmp\slg_shots_m2we202mesh\regress_{default0111,m2approach,m2gunfight}\`；全量测试日志 `_tmp\slg_fulltests_we202mesh.log`；只读资产探针 `_tmp\we202mesh_files\`、`_tmp\we202mesh_probe\`（均不入库）。
- 文件：`docs/238-SLG-M2-m2heavy-WE202真实弹体oe403A-3D网格-06跟拍-真机可见.md`（本文件）。

## 8. 限制 / 诚实边界

1. **仅 LOD0**：按 docs/181 §2.1 只画 `oe403A_0.x`；原版按距离的 LOD 切换阈值未实现（跟拍近景用最高细节，合理但不是完整 LOD 系统）。LOD1/2 贴图 `oe403M00/L00` 已核验但未加载。
2. **无 motion/尾焰**：`oe403A.mox [Motion] Num=0`，静态首帧；`oe403_nozzle_01` 帧存在但**未单独绘制尾焰/喷口特效**（只画带喷口纹理的实体弹身）。WE202 已有枪口/命中 CEffect 与飞行 SE 不受影响。
3. **无原版 CShot 几何/碰撞**：绘制只读 debug `We202Missile` 的 pos/dir；导弹物理仍是 docs/237 的 debug 包围球近似（wobble/随机偏移等限制同 docs/237）。
4. **06 时点后移**：仅 06 由 f=1546 → f=1580（LAUNCH+48，≈0.80s）；新 06 是侧后跟拍（back=40/side=95/lift=22），机位只在 f=1580..1584 生效；其余 12 张 heavy 时点/机位不变；03/05 因 age0 起画真实弹体而自然变化（§5）。
5. **每枚 2 draw**（LOD0 两材质 part）；缓存/上传：每场景最多在 m2heavy 启用时重上传一次；不新增每帧分配（每帧只读 active 列表 + Vec 计划）。
6. **加载时机**：真实 3D 若在 heavy setup 之前已加载，会在 setup 后首帧 `enable_we202_missile` 追加并 `release_gpu` 重上传一次；若 heavy 已置位则直接 `load_default_heavy`。默认/旧路线不加载 `oe403A`（`fx_models.len()==31`、不可见）。
7. **纹理 alpha**：24bpp BMP → alpha=255，普通不透明受光；无 additive；灯光/环境光沿用 real3d 的既有 `self.lights` 与 mox Light=1。夜间/背光面自然偏暗（06 亦受光清晰）。
8. **oe250A billboard**：只读核验完成（64×64 暗色图、quad 50×50、Light=0），未采用；`oe403B/C` 未读/未用。
