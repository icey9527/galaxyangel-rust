# docs/228 SLG M2 mox 骨架合并：单位子网格按 `[Mesh] #Frame`（`*_frame.x`）世界矩阵摆放（静态姿势修复）

> 2026-12-21（Round 58，子代理 `impl-shipmotion`；**未 git commit / 未 push**）。基线 HEAD `ff7295a`（docs/226）。
> 背景：主代理批准「motion 本身不用写（默认 paused 是 1:1），优先修 `#Frame` 骨架合并的静态姿势缺陷」。范围仅 `crates/fmt-x`、`apps/desktop/src/modes/slg/real3d.rs` 与测试；未改规则/伤害/相机/FX/音频/默认逻辑/`tools/verify/check_slg_*.py`。

## 1. 只读调研结论（为什么不动 motion）

- 默认局两图单位 mox（0111：`UN1001,1002,1004,1530,1520` + `UN2107,2110`；0121 增加 `UN1000,1003,1005` 等）中，全 75 个 `Unit_AW1.idx`/`Unit_EF1.idx` mox **只有 `UN1004`（快感扳机，ou05A/B/C.mox）有 `[Motion] Num=2`**（`ou05A_motion_0.x`/`_1.x`，1 AnimationSet / 33 Animation / 99 AnimationKey，0..1000ms，非循环）；其余船 `Num=0`、mesh `.x` 无 AnimationSet。小行星 ob80A/81A/82A 各 `Num=1`。
- 原版 `Iks3DGrp.dll`：`OpenMObj`→`sub_1000FFF0` 读 mox `[Motion]` 调 `sub_10011AD0`；其 ctor `sub_1001B990` 写动画对象 `[+0x50]=1`（mode=1 **paused**）、`[+0x54]=0`、`[+0x58]=1.0`。`UpdateMotion`（`sub_1001BF70`）mode==1 直接 return，不推进时间也不写姿态；`sub_1001BFB0` 0=play/1=pause/2=reset。
- `GA_chs_window.c` 中仅 `0x1004`（UN1004）单位类状态机 `sub_454330`（+ `sub_4548B0`）会对单位主模型句柄（`unit+72`）调用 SetAnimation；该状态机对应 UN1004 变形/特殊攻击，docs/201 记为未实现。**结论：默认静态姿势=原版默认 paused，1:1；不加 `battle_elapsed` 自动播放 motion。** 未接 motion 的缺口只记录：`UN1004` 特殊状态动画不可播、小行星 `[Motion]` 未播（与旧版一致）。

## 2. 缺陷与修复

- 原 `real3d.rs::load_model` 只取 `mox.mesh_names.first()` 并 `load_static_x`（只烘焙 mesh `.x` 自身 Frame 矩阵），忽略 `mox.frame_name` 指向的 `*_frame.x` 骨架。真实单位的多子网格 mesh `.x` 顶层 Frame 常常是单位阵（`ou05_laser_1/2`、`ou17_cannon_1/2` 等），真实位置/旋转在骨架里。→ 炮塔/激光器/机炮被画在舰体原点（嵌进船体）。
- 原版 `sub_1000FFF0`：先加载 `[Mesh] #Frame` 建 Frame 层级，再把 mesh `.x` 按同名 Frame 挂上（world = local·parent，row-vector `p'=p*M`）。
- 新 `fmt_x::load_static_x_with_skeleton(mesh_bytes, skeleton_bytes) -> Result<XStaticMesh, XError>`（`crates/fmt-x/src/xof.rs`，并在 `lib.rs` re-export）：
  - `parse_xof` 骨架 → `frames::extract_frame_worlds` → `name.trim()` → `Mat(world)`（同名先到先得，无名跳过），ASCII 大小写不敏感匹配；
  - mesh 先 `reset_all_frame_matrices` 得局部几何，再 `extract_animated_mesh`（复用既有 part/texture 语义）；
  - 每个 part 按 `part_frames[i]` 在骨架里找世界矩阵：位置 `world.point(p)`，法线 `normalize(world.normal_dir(n))`（世界矩阵 det=1 正交，逆转置=旋转，仅需归一）；
  - part 的 Frame 名为空 / 不在骨架里 → 返回 `XError`（错误信息含缺失 Frame 名），不静默画到原点。
- `real3d.rs::load_model`（非 effect 分支）：`mox.frame_name` 非空且非 `NULL` 时读 `*_frame.x` 并走新 API；读/解析失败或 part 不在骨架 → `warnings.push("…回退 … 静态")` 并回退旧 `load_static_x`。构建 `ModelCpu { parts, motion: None, skeleton: Some(frame_file) | None }`；`info` 追加 `模型骨架合并 N/M（…docs/228）`。FX 路径（effect=true、`attach_fx_motion`、`load_static_x_animated`）完全未改。
- 效果：骨架世界矩阵 identity 的单位/小行星几何位置逐位不变；只有真实在骨架里带平移/旋转的子网格移动。所有 11 种单位 stem（ou01A/02A/03A/04A/05A/06A/17A/22A/34A/36A/39A）骨架合并成功、无 warning；ou05A/17A/22A/34A/36A/39A 的子网格被修复：

| mox | 修复的 part | 世界中心（骨架后） |
|---|---|---|
| ou05A (UN1004) | `ou05U_laser` ×2（在 ou05_Turret_05/06 下） | (−15.525, −6.776, −11.075) / (15.45, −6.776, −11.075)（旧：两门都叠在原点附近） |
| ou17A (UN1530) / ou36A | `ou17U_cannon`/`ou36U_cannon` ×2（Turret_01/02） | (0.114, 16.343, 133.994) / (−0.114, −24.843, 150.964)（Turret_02 带 180° 绕 Z → 腹下炮） |
| ou22A / ou39A | cannon ×2（±90° 绕 Z，±52 平移） | (56, 0, 10) / (−56, 0, 10) |
| ou34A | cannon1/cannon5 ×3/pod ×2 | (±70.3, 50, −84)；(0, 66.2, 128.984)/(0, 74.8, 50.638)/(0, 69, −136.955)；(±44, −22.006, 60.095) |

（`ou02A` 单网格骨架 identity → 与旧 `load_static_x` summary/positions 逐位一致；`ob80A` 小行星同理。`ou34A/36A/39A` 在 0121 的模型池中。）

## 3. 测试

- `crates/fmt-x/tests/real_data.rs` 新增 2 测试：`real_ou05a_laser_submeshes_follow_frame_skeleton_turret_05_06`（旧路径两 laser 中心≈(0,0,−7)；合并后 ±15.5/−6.776/−11.075、body 仍 ±15.52、法线归一、错骨架报错含 `ou05_body`）；`real_units_place_cannon_submeshes_on_skeleton_turrets_and_identity_units_match_old`（ou17A cannon 世界中心、ou22A ±56/10、ou02A/ob80A identity 等价、ou34A/36A/39A 成功合并）。
- `real3d.rs` 新增 `real_unit_models_merge_mox_frame_skeleton_into_static_parts`：`SlgReal3d::load_default(0x0111)` 10/10、`0x0121` 14/14 模型 `skeleton.is_some()`、info `模型骨架合并 10/10`、`14/14`、无骨架 warning；MU102/MU104 的 ou05A 两 laser 中心 ≈(−15.525,−6.776,−11.075)/(15.45,−6.776,−11.075)；MU103 的 ou17A 机炮 z≈133.994/150.964、无原点附近炮 part。
- 结果：`cargo test -p fmt-x --offline` **37 passed / 0 failed**（real_data 17、text_synthetic 7、其它 13）；`cargo test -p desktop --bin desktop slg --offline` **117 passed / 0 failed**；`behavior_evidence` **21 passed**；`input_audit` **11 passed**。

## 4. 真机（release `target\release\desktop.exe`，18:34:15 build）

- exe（**最终**，注释把误用的 docs/227 改为 docs/228 后于 18:48:54 重建）：mtime `2026-12-21 18:48:54.917`、size `10,086,912`、SHA256 `5a226a91c8c00794c9c75ae63f8d20a24849a8aca33bcd3e49f0b2a665c54091`。重建前 18:34:15 的 exe（SHA256 `f114eb129f093899ecbc49a42e302c6e5bc347b326cf2e88eb5c9ea235799929`）完成下方全部真机/哈希取证；重建后复跑 0111/0121 默认路线，exit 0、frames/shots 相同，全部截图哈希与重建前逐一相同（`_tmp/shipmotion/shots_0111_final`、`shots_0121_final`）。
- 默认 0111：`--debug slg --payload 0x0111 --auto confirm --expect advance` → exit 0，`PASS outcome=Some(Advance) phase=Done frames=857 shots=5`（图 `_tmp/shipmotion/shots_0111_default/`，日志 `_tmp/shipmotion/run_0111_default.log`）。
- 默认 0121：`--payload 0x0121 --auto confirm --expect result` → exit 0，`PASS outcome=Some(Result) phase=Done frames=421 shots=7`（`_tmp/shipmotion/shots_0121_default/`）。
- `--cam-script m2watch --expect gameover --max-frames 650` → exit 0，`PASS outcome=Some(GameOver) phase=Done frames=377 shots=9`（`_tmp/shipmotion/shots_m2watch/`；相机因 AABB 变化重算 d=2451.0）。
- `--cam-script m2battle --expect gameover --max-frames 650` → exit 0，`PASS outcome=Some(GameOver) phase=Done frames=357 shots=10`（`_tmp/shipmotion/shots_m2battle/`）。
- 目视：0111 cam1 waiting（MU103=ou17A）旧图炮在船体内部不可见，新图机炮出现在甲板炮位（上甲板一门 + 腹下 180° 那门），与船体同旋转同位移、无飞散/错位；0121 cam1 两艘大舰（UN1530/UN2105）炮位随船体、无悬空部件；m2watch/m2battle 多舰屏无飞散。对比图 `_tmp/shipmotion/crop_0111_old_top_new_bottom.png`、`crop_0121_old_top_new_bottom.png`。A/B 旧基线：`_tmp/m2_selftest`（18:07 旧 exe）、`_tmp/slg_hud_selftest`（旧）、`_tmp/slg_shots_particlefx_final/{m2watch,m2battle}`（18:06 旧）。
- 哈希变化只在 3D 舰体可见像素：小行星/结果屏/淡出黑屏相同。`check_slg_hud.py` 旧基线下 45 个哈希断言失配、其余 57 断言通过（脚本末尾打印 `✗` 时因 GBK 控制台 UnicodeEncodeError 崩溃，非功能失败）；`check_slg_m2_beam.py` 7 个哈希失配，其余 32 断言通过。

### 受影响的固定哈希（旧 → 新；`*` = 未变）

`check_slg_m2_beam.py`（`_tmp/m2_selftest/<case>`）：
- beam：waiting `3FCE77E7C8B49479 → E66A19EBB786A1DA`；02 `5EB0933ACDFF5CFB → 8044D0D3B213288E`；03_mid `AFFF4963DBE8B17F → 1D23288B3928FC95`；04 `4EBA656C68A9B343*`；05 `D97D923838F6595C*`
- default：waiting `3FCE77E7C8B49479 → E66A19EBB786A1DA`；02 `E485B08F9A5601FC → 458F308AF2D39BD8`；03 `5858425B6DA87864 → 3BA4AE06A46788A9`；04 `C389A8471A0EED56 → 8142111D2AAD7B32`
- result0121：resting `378EA9AF25553C8D*`

`check_slg_hud.py`（`_tmp/slg_hud_selftest/<case>`；每行 01 waiting / 02 after_command / 03 mid / 04 verdict / 05 finished）：
- lowfuel：`E66A19EBB786A1DA / D321AD4465C0A489 / 84BCA63BAB2BE79B / 386E802825195A22 / 7636BA0785E7CC01`
- hoverslot：`E66A19EBB786A1DA / E9AB1B788691098D / E708DEAC1E7977B0 / 79EAACDCBF2C6888 / 8D236DF86B8F7AD3`
- hpstates：`E66A19EBB786A1DA / A88420F8DB837E5D / 2F79C05930C20B00 / 22A387861787480D / FB9A1D2BB0011C42`
- hpstateshover：`E66A19EBB786A1DA / 7AD8A96A48DE8032 / 411B5ADB7C60915D / 18346F8DCF1EE808 / F986723089BE1002`
- collapse：`E66A19EBB786A1DA / 2D695C7AE91D7AA0 / 5A0297E00AB33AD9 / F35026C625A2E25B / 04A92FFA245EA750`
- collapseexpand：`E66A19EBB786A1DA / 2D695C7AE91D7AA0 / BA72CE9BED70D911 / 90353C0442A690C7 / B69279E7759B289A`
- collapseaway：`E66A19EBB786A1DA / 2D695C7AE91D7AA0 / 936FDA7775E0EA58 / F3963EFEFD8386A1 / 68CD6E3AC04A8110`
- cambutton：waiting `E66A19EBB786A1DA`；02/03/04/05 `58A73F0FE6BC39F4* / 6A8FA50EF7F50D33* / EE6A77BFA9052C61* / A5A119EB24CA5DE1*`（cam2 远景，不变）
- cambuttontwice：`E66A19EBB786A1DA / 58A73F0FE6BC39F4* / 5CB924ADD146C85A / 0554C7FD62C70364 / 342E827A6A428859`
- ratgreen：`E66A19EBB786A1DA / 3F7A5E2D4769C04C / 237F23A066CAF641 / B407AD304243F2C4 / AD52F60E50C1C4E5`
（全部 50 条中 5 条 SAME：cambutton 的 02..05，其余 45 CHANGED；完整机器生成表 `_tmp/shipmotion/hash_table_out.txt`。）

debug 展示路线（无固定哈希文件，供主代理更新文档用）：
- m2watch（旧 `_tmp/slg_shots_particlefx_final/m2watch` → 新 `_tmp/shipmotion/shots_m2watch`）：waiting `3FCE77E7C8B49479 → E66A19EBB786A1DA`；02 `F2115A05AA416659 → AA7903133446B87C`；03 `8490AEBFC2923F94 → 14882832E73CB6BB`；04 `DE9E4CCBE4D499C4*`；05 `B0348A039F6AD22C*`；m2watch_01 `1AE919895D7B31E7 → EDBB28C781B7B171`；_02 `B61802D0A32D477C → 71882C9A19176A07`；_03 `5484C42DEB696F10 → 76D08424F31E4060`；_04 `9990FDA87681E14F*`。
- m2battle（旧 `_tmp/slg_shots_particlefx_final/m2battle` → 新 `_tmp/shipmotion/shots_m2battle`）：waiting `3FCE77E7C8B49479 → E66A19EBB786A1DA`；02 `F22F9B362AFA6E55 → 6B6DEF8BD984BB11`；03 `CE6E21B3C90FB037 → 3278A174A7463AE1`；04 `AD128F29B54A1646 → 0B980EC2394C4B6F`；05 `330D4489E412D4AD → A65C6AD3FA755AD5`；m2battle_01 `C5E6DDEA4354326F → DB6AC446D66134FF`；_02 `C7E54872F7EC989B → E930E3DAFD571D12`；_03 `EC09A8B9FB96C7AF → 20B07333D807F529`；_04 `B1EEF3C48FE6F428 → 91FD277075625D9F`；_05 `7DCBB35AE6E43ACE → 0F8E29A6177817EC`。

## 5. 限制 / 未做

- 未实现 motion 播放（按原版默认 paused 1:1）；`UN1004` 特殊状态动画与 `[Motion]` 未接。
- 骨架合并只处理非 effect 的静态 LOD0 模型（`mox.mesh_names.first()`，与旧版一致；未展开 LOD1/LOD2 或 mip/细节层级）；`attach_fx_motion`/FX 未动。
- 骨架缺失/解析失败/part 无同名 Frame → 回退旧路径并记 warning（不 panic）；本轮真实资产 10/10、14/14 全部成功，无回退。
- 未改 `tools/verify/check_slg_*.py`（哈希由主代理更新）；未 `git commit`/`push`。
- 改动文件：`crates/fmt-x/src/xof.rs`、`crates/fmt-x/src/lib.rs`、`crates/fmt-x/tests/real_data.rs`、`apps/desktop/src/modes/slg/real3d.rs`、新增本文件。

## 主代理复核收口（2026-12-21 18:52 后）

- 代码提交 `bd84081`（mox Frame 骨架合并；remap 自 `e45e3a4` 0 漂移）；台账/verify 哈希提交 `a4bc619`：重钉 `LEDGER_BASELINE_COMMIT=bd84081`，按最终截图真实重算并更新 `tools/verify/check_slg_m2_beam.py`（10 条断言 7 变 3 不变）与 `tools/verify/check_slg_hud.py`（50 条断言 45 变 5 不变）；`behavior_evidence` 21 passed。docs/227（recon-movechain 移动/武器交接只读调研）与本文件一起提交推送。
- 主代理用提交后代码重建最终 release exe：**2026-12-21 18:52:49，10,086,912 B，SHA256 `BA7B745DF10545C2ACDC0CFF6A1C545F33234E746D08DEDFBC755677D74C8021`**（build_release 判定新于 `bd84081`）。
- 最终 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**（`_tmp/gate_shipmotion_final2.log`）：`slg_m2_beam_selftest` PASS（39 断言，default 0111 新哈希 E66A19EBB786A1DA / 458F308AF2D39BD8 / 3BA4AE06A46788A9 / 8142111D2AAD7B32，0121 result 378EA9AF25553C8D 等）；`slg_hud_selftest` PASS（102 断言，十场景 50 张新哈希全部通过）；`behavior_evidence` 21 PASS；input_audit 11 PASS；hud_fade_unit 1；hud_unit 8；rat_clock_unit 1；third_direction --strict PASS。
- 测试：`fmt-x` **37 passed**（新 2：load_static_x_with_skeleton 位置/法线/错骨架）；`slg` **117 passed**（新 1：生产路径骨架真实顶点中心）；默认 0111/0121、m2watch/m2battle 真机均 exit 0/PASS（agent 18:34→18:48 重建前后逐位一致；主代理重建 18:52 后 gate 全绿）。
- 主代理目视 `_tmp/shipmotion/crop_0111_old_top_new_bottom.png` / `crop_0121_old_top_new_bottom.png` / `crop_m2watch_old_top_new_bottom.png` 与 `_tmp/shipmotion/shots_0111_final/slg_0111_01_waiting.png`：旧图机炮画在船体内部/原点；新图 OU17A 上甲板炮与腹下 180° 炮随船体正确旋转位置、ou05A 两门 laser 归位到 Turret_05/06、ou22A 舰炮在两侧 (±56,0,10)、大舰无悬空/飞散。**默认 0111/0121 与 HUD 场景哈希改变是修复真实静态姿势的预期结果**，verify 固定哈希已更新。
- 诚实边界：仅非 effect 的静态 LOD0 首个 mesh 做骨架合并（真实资产 10/10、14/14 成功、0 回退、0 warning）；group/FX/attach_fx_motion 未动；单位 motion **不自动播放**（原版 OpenMObj 建动画对象默认 paused mode=1，仅 0x1004 特殊状态机播放 → 保持静态首帧是 1:1；UN1004 变身动画、小行星 [Motion] 仍未接）；docs/227 更正：真实前进积分器是 455C20（非 47CBA0/462260），47DBB0 仅转向/油门、47E0B0 加速、47E170 刹车、47CBA0 避碰修正、4847C0 仅分发普通武器；489E50 不写 1160/1156，默认真实移动/普通武器链仍未实现，现有 m2watch/m2battle 0x1002 光束切片属于 451E30→4520C0 特殊光束路径的 debug 桥接，不能称默认局真实接近开火。
