# 183 · SLG 3D 第二批：二进制网格拓扑修正 + 文本 xof/Frame 世界矩阵 + 原版 cam1 首帧相机 + 真实灯光方向（2026-12-20）

> 接 docs/181（首帧里程碑）。本批把 3D 从「真数据能出图」推进到「**拓扑正确、单位位置用原版 au 帧、灯光方向取原版 Light 帧、相机用原版 cam1 首帧**」。
> 关键更正：docs/181 的「1710 四边面 / 3420 三角」与对应截图是**误读拓扑**的产物（见 §1.3）；本文件的数据与截图取代之。
> 相机/灯光证据：docs/182；数据侦察：docs/179；渲染接入：docs/180。

## 0. TL;DR

- **修了二进制 Mesh 拓扑 bug**：`.x` 的 `Mesh` 面表是 `[nFaces, c0, i…, c1, i…]`（每面带顶点数），旧 `fmt-x` 把 `c` 当成了第一个顶点索引。现改为两编码（bin/txt）同构忠实结构：`Mesh`/`MeshNormals` 都按每面 `c` 读、扇形三角化，`quad_count` 仅 `c==4`。**`ou02A_0.x` 实为 1169 顶点 / 1710 三角面（0 四边）/ 2 材质 / 2 贴图**，不是 1710 四边面。
- **`fmt-x` 新增文本 xof + Frame 世界矩阵提取**：`parse_xof` 同时支持 `xof 0303txt`/`xof 0303bin`（跳过 `template` 声明、注释、GUID…）；`extract_frame_worlds(&XFile) -> Result<Vec<XFrameWorld>, XError>`（`name: Option<String>`, `matrix: [f32;16]` 行主序/行向量，世界 = local·parent，平移 m[12..14]）。`cargo test -p fmt-x` **16 passed（10 real + 6 synthetic）**。
- **真实帧矩阵实测**：`au01_1_1.x` 20 帧（GA001…ENEMY13）；`aa01_1_1.x` 33 帧（30 小行星 + Light1/Light2）；`ao01_1_1.x` 3 帧（frea_01/planet_01）；`hk01_1_1.x` 为 `xof 0303txt`，2 帧 + 1 网格 8 顶点/4 四边面/8 三角可提；全库 39 个 txt 全部通过。
- **`GA001` au 帧平移 (1400,0,-5600)、yaw 小旋转；旧 `AW_UNIT #105` 是 (-21800,-500,-26000) 且旋转不同** → 单位世界矩阵应取 au 帧（原版 `sub_44BDD0` 优先显示名帧；19/19 命中）。`--debug 3d` 对 0x0111 **默认 `--matrix au`**，`--matrix unit` 可回退。
- **灯光方向取证**：`GetFrameWorldMatrix` 末参是 `Matrix&` 输出（伪 C 漏显），`v5` 被写满后 `v5[8..10]` 写入 `D3DLIGHT8.Direction` → 方向 = Light 帧世界矩阵第 3 行：Light1 `(-0.0896,-0.1478,-0.9849)`、Light2 `(-0.3211,0.5650,0.7601)`。`--debug 3d` 运行时从 `SCENE #1=aa01_1_1.x` 读取 Light1/Light2 帧取方向；仍待原版截图对照符号。
- **原版相机取证（docs/182）**：`sub_43E960` 返回 `cam+0xDC = LookAtLH(ringA[cur]=eye, ringB[cur]=target, up)`；`forward=(0,0,1)·Rx(pitch)·Ry(yaw)` = `(cos p·sin y, −sin p, cos p·cos y)`；cam1 初值 yaw=125°, pitch=−16°, distance=523（`STAGE #11`）；**首帧用 cam1**（B 级静态确定），焦点 `STAGE #10 = MU103`（FRIENDLY01 @ au 帧 (0,0,−12600)）。`--debug 3d --camera real` 实现了该最小首帧（eye=(−411.82,−144.16,−12311.64)、target=(0,0,−12600)、up=+Y）。
- **真机出图**：`--debug 3d --unit MU103 --camera real` 得到原版 cam1 首帧机位下的巴莫尔级巡洋舰（`UN1530`→`ou17A.mox` LOD0，3 parts/1146 展开顶点/382 三角，贴图 `ou17U_0.bmp`）；`--all --camera real` 19 单位同帧但 PNG 哈希与 MU103 单画**完全相同** → 其余 18 单位在该机位下不可见（真实位置太远/亚像素，见 §4 尺度讨论）。`--units MU100,MU101` 多单位绘制 + `--model-scale`（仅 debug 可视化）验证了两舰同时出图。

## 1. `crates/fmt-x` 本批改动（仅 `crates/fmt-x/**`）

### 1.1 文本 xof（`src/xof_text.rs`）与 `parse_xof` 双编码

- `parse_xof(&[u8])`：`xof 0303bin`（原有）或 `xof 0303txt`（新增）→ 同一个 `XFile { header, nodes }`。
- Text：跳过 `template NAME {…}` / `header {…}`；`//` 与 `#` 注释；`"…"` 字符串；数据以 `;`/`,` 分隔（多余 `;` 容忍）；单值/int 列表/float 列表/字符串/GUID 按出现形态归入 `XValue`；`Frame`/`FrameTransformMatrix`/`Mesh`/`MeshNormals`/`MeshTextureCoords`/`MeshMaterialList`/`Material`/`TextureFilename`、`{ name }` Material 引用、内联/顶层 Material 均可；未支持：模板实例化非静态布局、蒙皮/动画、顶点色（如 `MeshVertexColors` 不参与静态提取也不报错）。
- 全库 39 个 `xof 0303txt` 均可 `parse_xof` + `extract_static_mesh` + `extract_frame_worlds`；`hk01_1_1.x` 3 个 template 被跳过，提取 1 网格 8 顶点/4 四边面/8 三角、材质 1、无贴图。

### 1.2 Frame 世界矩阵（`src/frames.rs`）

```rust
pub struct XFrameWorld { pub name: Option<String>, pub matrix: [f32;16] } // 行主序/行向量；世界=local·parent
impl XFrameWorld { pub fn translation(&self) -> [f32;3] } // [m12,m13,m14]
pub fn extract_frame_worlds(file: &XFile) -> Result<Vec<XFrameWorld>, XError> // 深度优先，所有 Frame（含嵌套）
```
- 顶层 Frame 无父（identity）；无 `FrameTransformMatrix` → identity；`FrameTransformMatrix` 不是 16 浮点 → Err；层级深度上限 64；只遍历 `Frame` 子节点（Mesh 等忽略）。
- `lib.rs` re-export `extract_frame_worlds`、`XFrameWorld`；`frames`/`xof_text` 模块公开。

### 1.3 拓扑 bug 与修复（`src/xof.rs`；文档/截图更正）

- 旧实现把 `Mesh` 的 `IntList` 当 `[nFaces, 扁平索引…]`，`per_face = idx.len()/n_faces`。真实二进制 `Mesh` 是 `[nFaces, c0, i0…i(c0−1), c1, …]`（每面带顶点数）；旧逻辑对 `ou02A_0.x` 取 `per_face=4`，把每组首值 `3` 当第 0 个顶点索引 → 每个三角的首角永远是顶点 3，并把 1710 个三角误读成 1710 个四边面→3420 三角。
- 修复：新增 `parse_face_counts`；`Mesh`/`MeshNormals` 均按 `[nFaces,c,i…]` 读；`c<3`、截断、末尾多余、下标越界、法线面表 `c` 与面表不一致、法线角数与面不一致 → 明确 Err；扇形 `(0,k,k+1)` 三角化；`quad_count` 只统计 `c==4`，`triangle_count` 累加 `Σ(c−2)`；法线/UV/材质索引逐面逐角对位（`MeshNormals` 的角点数与面表逐面一致）。
- 文本 `Mesh` 恢复忠实结构 `[nFaces, c…]`（不再压平丢计数）；`xof_text.rs::mesh_values` 同步；混合面数（c 不等）合法。
- 真实样本修正后 summary（vertices / faces / quads / triangles / materials / textures）：

| 文件 | 顶点 | 面 | 四边 | 三角 | 材质 | 贴图 |
|---|---|---|---|---|---|---|
| `ou02A_0.x` | 1169 | 1710 | **0** | **1710** | 2 | ou02U_0, ou02U_1 |
| `ou02A_1.x` | 464 | 502 | 0 | 502 | 2 | ou02S_0, ou02S_1 |
| `ou02A_2.x` | 194 | 192 | 0 | 192 | 2 | ou02M_0, ou02M_1 |
| `ou02A_3.x` | 68 | 88 | 0 | 88 | 2 | ou02L_1, ou02L_0 |
| `ou03A_0.x`（MU101 功夫战机） | 862 | 1120 | 0 | 1120 | 2 | ou03U_1, ou03U_0 |
| `ob41_0.x` | 24 | 12 | 0 | 12 | 1 | ob41A_0.bmp |
| `ob01_0.x` | 2103 | 2928 | 0 | 2928 | 1 | 无（MeshVertexColors，未消费） |
| `hk01_1_1.x`（txt） | 8 | 4 | 4 | 8 | 1 | 无 |

- 首面断言：`ou02A_0.x` 的 `[1710, 3, 250, 260, 281, 3, 260, 282, 281, …]`，首三角 = 顶点 250/260/281（不再是 3）。新增混合 c、坏计数、ou03A_0/ob41_0/ob01_0 测试。
- **docs/181 的旧数据作废**：`ou02A_0` 的 `quad_count=1710`、`triangle_count=3420`、展开顶点 10260/5130 等数字以及 docs/181 §2 的旧 sha256（`e08b…` 等）均属错误拓扑下的产物，不再作为依据；本文件 §4 的新截图/哈希为准。

### 1.4 真实帧矩阵（`tests/real_data.rs` 断言 + `_tmp/3d-assets-impl/REPORT.md`）

- `au01_1_1.x`（bin，2582B）：20 帧深度优先 = `SCENE_ROOT, FRIENDLY01..03, GA001, GA002, GA004, ENEMY01..13`。
  - `GA001`（MU100；带小 yaw）：`[-0.998342,0,0.057564,0, 0,1,0,0, -0.057564,0,-0.998342,0, 1400,0,-5600,1]`
  - `FRIENDLY01`（MU103）：平移 `(0,0,-12600)`，旋转 identity
  - `ENEMY01`：`[-0.873772,0,-0.486335,0, 0,1,0,0, 0.486335,0,-0.873772,0, -11300,600,6000,1]`
  - `GA004`：(−2300,900,−2600)；`ENEMY13`：(−4000,−4100,14500)。
  - **vs `AW_UNIT #105`**：`[0.618409,0,-0.785857,0, 0,1,0,0, 0.785857,0,0.618409,0, -21800,-500,-26000,1]` → 平移差 ~2 万，旋转不同，不能用作 mp01_1_1 单位位置。
- `aa01_1_1.x`（bin，4271B）：33 帧 = `SCENE_ROOT, ast01_01..05 (5), ast02_01..10 (10), ast03_01..15 (15), Light1, Light2`。Light1/2 平移 0、纯旋转：
  - Light1 world：`[-0.995884,0,0.090633,0, -0.013396,0.989016,-0.147201,0, -0.089637,-0.147809,-0.984945,0, 0,0,0,1]`
  - Light2 world：`[0.921185,0,0.389124,0, 0.219842,0.825113,-0.520440,0, -0.321071,0.564967,0.760082,0, 0,0,0,1]`
  - 方向候选（第 3 行）：Light1 `(-0.089637,-0.147809,-0.984945)`；Light2 `(-0.321071,0.564967,0.760082)`；均单位长。
  - 小行星示例：`ast01_01` 平移 `(2830.43,5737.00,22213.34)`；`ast02_01` `(-13843.41,-11250,10419.01)`；`ast03_15` `(-15374.20,9142.81,-1005.74)`。
- `ao01_1_1.x`（bin，405B）：3 帧 `SCENE_ROOT, frea_01, planet_01`；`frea_01` 平移 `(12770.8936,17191.873,121568.922)`、`planet_01` `(-41852.4062,0,115131.852)`，均纯平移。
- `hk01_1_1.x`（txt，2098B）：2 帧 `Frame_SCENE_ROOT → Frame1_hk01_1_1_Layer1`（均 identity）；Mesh `hk01_1_1` 8 顶点/4 四边面/8 三角，顶点范围 ±16000×±5000×±16000，材质 1 无贴图。

测试：`cargo test -p fmt-x` → **16 passed（10 real + 6 synthetic），0 failed**（日志 `_tmp/fmtx_text_final_tests.log` 复跑见 §6）。

## 2. 原版相机取证（docs/182；A/B/C 分级见原文）

- `sub_43E960(cam, dt)` 无矩阵输出参，原地更新相机并返回 `cam+0xDC`；主路径 `view = LookAtLH(eye=ringA[cur], target=ringB[cur], up=cam+0x70)`；与 `rt-gfx::Mat4::look_at_lh` 逐项一致（行主序/行向量，平移在末行）。
- 期望 `eye = target − distance·forward`，`forward = (0,0,1)·Rx(pitch)·Ry(yaw) = (cos p·sin y, −sin p, cos p·cos y)`；`pitch = cam+0x19C`（−16°= −0.2792527 rad）、`yaw = cam+0x1A0`（125°= 2.1816616 rad）、`distance = cam+0x90`（523）。
- 首帧 **cam1**（B：`battle+10552=cam1`、`+7816=0`、`+10552→cam1`、首帧 `v114=1` 直接吸附；cam2 仅在切键 `sub_42DA20` 后）；cam2 的 `(0,80000,−30000)` 是初始 eye 环、`(0,0,0)` 是初始 target 环，不是稳定态。cam1 的 up = 目标世界矩阵第 2 行（FRIENDLY01 纯平移 → (0,1,0)）。
- **最小实现数值（docs/182 §6.1）**：target = MU103 = FRIENDLY01 的 au 帧平移 `(0,0,−12600)`；forward = `(0.787419,0.275637,−0.551357)`；eye = target − 523·forward = `(−411.820,−144.158,−12311.640)`；view 末行 `(−10321.3158,1992.0486,−6424.0989,1)`。
- **未含（C）**：目标边界球半径 r → `cam[0x94].min = max(100,min(3r,3W+r))` 对 distance 的 clamp、目标偏移 `MU103[0xA4..0xAC]·r·0.5`、地图盒碰撞、ring 平滑/震动；`W=battle[0x1E94]` 与 `r` 数值未解。首帧静态路径为 B，未动态验证；cam2 完整切换未实现。

## 3. 灯光方向取证更正（docs/179 §4.3 → 以本文件为准）

- `sub_444A90`（Light1）与 `sub_444E30`（Light2）先 `qmemcpy(&light, &dword_4EC370, 0x40)`（默认模板），随后调用 `GetFrameWorldMatrix(scene_x, frame_name, &v5)`——其末参是 `XMath::Matrix&` 输出（伪 C 漏显该 out 参数，`docs/re_map/01-summaries/Iks3DGrp.md:229` 符号可证），**v5 被写满**，接着 `v5[12..14]→light+52..60`（Position）、`v5[8..10]→light+64..72`（Direction）。所以方向来自 Light Frame 世界矩阵第 3 行，不是静态默认 `dword_4EC370`；docs/179 的「GetFrameWorldMatrix 未写回/方向仍是默认」保留意见撤回。
- Light1 方向 `(-0.0896,-0.1478,-0.9849)`、Light2 方向 `(-0.3211,0.5650,0.7601)`（传播方向候选；符号/轴约定若原版实测相反，取反）。颜色仍按 docs/179：Light1 diffuse (1,1,1,1)、specular 0、ambient 50/255；Light2 diffuse (0,85,107)/255、ambient 0。
- `rt-gfx` 目前只消费 diffuse+ambient（Lambert+ambient），specular/shininess 保留未用；方向正确性待原版 3D 基准截图对照（先 C）。
- 顺带：`0x4EC370` 那 16 个 float 实测为 `[0.074947×4, 0.1666678×4, 1×4, 1,0.1666678,1,0.1666678]`，是 D3D 默认材质/模板常量（被 `qmemcpy` 到灯光后又被 v5 覆写方向/位置），不是相机常量；相机文件镜像 `0x4EC088` 是旧数据，运行时是单位阵（docs/182 §1）。

## 4. `--debug 3d` 本批新增参数与真机结果

```
--debug 3d [--unit MU100 | --units A,B | --all] [--payload 0x0111|0x0121]
           [--matrix auto|au|unit] (默认：0x0111=au；0x0121=unit)
           [--camera debug|real] (默认 debug；real=原版 cam1 首帧最小实现)
           [--eye dx,dy,dz] [--dist D] [--lod N] [--model-scale S]
```
- `--units A,B`：多单位同帧（各自真实世界矩阵；AW/EF 均可）；`--all`：表里全部 19 单位（6 AW + 13 EF）。
- `--model-scale S`：**仅 debug 可视化**，把每个单位本地模型等比放大 ×S，世界位置不变（默认 1.0；用于近看多单位遮挡；日志/文档标注，不冒充原版比例）。
- 真机 release（2026-12-20 02:2x 手动 `cargo build --release -p desktop`；最终由 `build_release.ps1` 重建成 exe）：

> **最终 release 复验**：`tools/build_release.ps1` 构建的 exe（2026-12-20 02:38:25，9,474,560 B，脚本确认「比最后一次改动新」）复跑 `--debug 3d --unit MU103 --camera real` → PASS，`_tmp/3d_shots/m3_final_mu103_real/slg3d_MU103_0111.png` sha256 `14bf195b…`（与下表一致）；复跑 `--debug 3d --unit MU100` → `m3_final_mu100_au/slg3d_MU100_0111.png` sha256 `2ba73e52…`（一致）；同 exe `--debug slg --payload 0x0111 --auto confirm --expect advance` → PASS 617 帧/5 图（`_tmp/slg_sandbox_final3.log`）。日志：`_tmp/d3_sandbox_final_mu103_real.log`、`_tmp/d3_sandbox_final_mu100_au.log`。代码提交 `7be9afe`、台账 `da683ab`。

| 运行 | 日志 | 结果 | PNG（640×480，1,229,438B）sha256 | 备注 |
|---|---|---|---|---|
| `--unit MU100`（默认 au/debug 相机） | `_tmp/d3_sandbox_mu100_fixed_run1.log` | PASS：`ou02A_0.x` 1169 顶点/1710 三角（0 四边）/2 部件；展开 5130 顶点/1710 三角；2 draws | `_tmp/3d_shots/m2_lod0_au/slg3d_MU100_0111.png` → `2ba73e521f214823e60ab3f60a2feb5730905f53a59434c7d673c2bbb3856ca8` | 修复后同一飞船呈对称双舱战机，无旧版“首角=顶点3”的乱穿 |
| `--unit MU103 --camera real` | `_tmp/d3_sandbox_m3_real_mu103.log` | PASS：MU103=FRIENDLY01→UN1530 巴莫尔级巡洋舰→`ou17A.mox` LOD0（`ou17A_0.x` parts=3，582 原始顶点/382 三角，3 材质，`ou17U_0.bmp`）；3 draws/1146 展开顶点/382 三角 | `_tmp/3d_shots/m3_real_mu103/slg3d_MU103_0111.png` → `14bf195bc2a05b70e87e5dd7d1f88a86a9f4007dfc6635ce76fcf617facf7fe1` | 真实 cam1：eye=(−411.82,−144.16,−12311.64)，target=(0,0,−12600)，up=(0,1,0)；青蓝条纹/灰白舰体/黄绿舰艏清晰，左翼略出画（目标偏移/距离 clamp 未实现所致） |
| `--all --camera real` | `_tmp/d3_sandbox_m3_real_all.log` | PASS：19 单位/56 draws/27801 顶点/9267 三角；截图哈希与上一条**相同** | `_tmp/3d_shots/m3_real_all/slg3d_19units_0111.png` → `14bf195b…`（同上） | 真实 cam1 距离 523 只看得到焦点 MU103；其余 18 单位在该机位不可见（位置真实、非丢画；见下尺度说明） |
| `--units MU100,MU101 --model-scale 12` | `_tmp/d3_sandbox_m3_multi_scale.log` | PASS：2 单位/4 draws/8490 顶点/2830 三角；auto 相机 dist≈6309.7，center=(2100,300,−6200) | `_tmp/3d_shots/m3_multi_scale/slg3d_2units_0111.png` → `5845c06ed35691a710081a87ade4052143c4cb719292385996329a886c55b536` | 仅 debug 缩放 ×12：两舰（MU100 红涂装左上、MU101 灰/青右下）在各自真实位置同时可见 |
| `--units MU100,MU101`（真实比例） | `_tmp/d3_sandbox_m2_units2.log` | PASS：2 单位/4 draws/8490 顶点/2830 三角；auto dist≈4407.9 | `_tmp/3d_shots/m2_units2/slg3d_2units_0111.png` → `f28e1618949ffcce34ee4d6f644be97323b10a61b0e7aa0c56164ab29fa6b376` | 真实比例下两舰相距 ~1600、舰体仅 ~几十单位 → 画面上仅两个小点；说明真实战斗视角必须靠近目标（cam1 即如此） |
| `--all`（debug 相机自动取景） | `_tmp/d3_sandbox_m2_all.log` | PASS：19 单位/56 draws/27801 顶点/9267 三角；dist≈82185 | `_tmp/3d_shots/m2_all/slg3d_19units_0111.png` → `b21d89862ad2ffdf6dba08e6cbd9ee4b52b19d9e5b692d7b2adc0a19cbcc7120` | 同上：全图取景时各舰亚像素化，不能当战斗画面 |

### 4.1 尺度观察（下一步必须解，不是本次失败）

- `GA001` (1400,0,−5600) 与 `GA002` (2800,600,−6800) 真实相距 ~1600；单位模型世界尺度只有几十单位（`ou02A_frame.x` 的挂点平移如 −16.5…+24.6，局部顶点范围约 ±30；全 25 帧无缩放）。真实 cam1 距离 523、fovY30°，画面横向约 ±140 单位 → 只能容纳焦点 MU103（巴莫尔级巡洋舰，舰体较大、左翼略出画）。
- 因此「多舰同屏」不是靠把相机拉到 8 万（那样舰体亚像素），而要靠原版相机控制：环绕焦点/缩放/平移（`sub_42DA20` 等）或 LOD/缩放语义（`a2+14252` 变体选择、LOD 阈值未解）。`--model-scale` 只是临时的 debug 观察手段，不代表原版比例；docs/182 的 cam1 首帧实现与焦点 target 在真实数据下自洽。
- 同样，`aa01_1_1.x` 小行星在 ±15000 范围、`ao01` 行星在 12 万远处 → 真实 cam1 首帧看不到背景小行星/行星是符合预期的（近景机位）；接入场景背景要等实现相机切换/远景/背景物体渲染。

### 4.2 目视（代理本人看真机 GPU 回读 PNG）

- `slg3d_MU100_0111.png`（修复后）：深色底上完整的幸运星飞船，左右对称双舱/机翼、白灰机体、红/青涂装，贴图连续、受光面与背光面分明；不再是旧版“多出以顶点3为顶点的三角”的破碎外观。
- `slg3d_MU103_0111.png`：巴莫尔级巡洋舰近景——灰白装甲、左侧青蓝条纹、右侧黄绿舰艏、若干炮管/天线，3 个 part 的贴图与材质均正常；左翼超出画面左缘（最小相机未含目标偏移/d_min 修正，留待下一步）。
- `slg3d_2units_0111.png`（multi_scale=12）：左上 MU100（红/黑/灰）与右下 MU101（灰/青）两艘不同舰船同时出图、互不遮挡、位置关系与 au 帧一致（MU101 在 MU100 的右下）。
- `--all --camera real` 与 MU103 单图字节级相同：真实 cam1 下其余 18 单位不可见；说明多单位绘制在真实比例/机位下不会凭空多画或漏画焦点舰。

## 5. 仍未做（按优先级）

1. **接入 `SlgScene`**：把真实 3D（au 帧单位位置 + 真实 cam1 + 真实灯光）接进实际 M1 战斗画面，替换 2D 占位底（保留 M1 规则占位 HUD 为半透明/独立护栏，标注非 1:1）；`--debug slg` 的自动注入+截图复用到真实画面。本次仍只在 `--debug 3d` 沙箱。
2. **场景背景**：`aa01_1_1.x` 30 个小行星（`ob80A/81A/82A.mox` 实例、随机缩放/旋转 + `GetFrameWorldMatrix`）、`ao01_1_1.x` 行星公告板 `ob20A.mox`、`frea_01` 光斑（`ob60A.tbl` CFlare）、`STAGE #77/#78` `ob41/ob01.mox`、`hk01_1_1.x` 盒子（text 网格已能提取，但 `MeshVertexColors` 未消费）。
3. **相机完整化**：MU103 边界球半径 r / 目标偏移 `0xA4..0xAC` / `min(3r,3W+r)` clamp / 盒碰撞 / 平滑环；cam2 切换与输入控制；变体选择 A/B/C 与 LOD 选择阈值。
4. **渲染逼近**：Cull 枚举映射（`Description.cull=3`）、雾、透明/加法混合、specular/Gouraud、MSAA、顶点色（ob01/hk）、小行星/行星的公告板；模型 `*_frame.x` 25 帧挂点层级对网格的挂接（当前只画 LOD0 的单网格 + 顶点烘焙，`frame.x` 只用于确认无缩放/挂点；尚未把各 frame 的变换用于部件）。
5. **规则 M2 / 真实 HUD / 原版基准截图**：M1 仍是占位规则；SLGF_32 真实 HUD 未接；原版 3D 运行截图/录屏基准仍缺，无法宣称 1:1。

## 6. 测试与证据索引

- `cargo test -p fmt-x` → 16 passed（10 real + 6 synthetic）（`_tmp/fmtx_text_final_tests.log`）。
- `cargo test -p desktop --bin desktop` → 见收口记录（本批新增 d3 解析测试；全量约 158x passed）。
- `cargo test -p rt-gfx` → 175 lib + 4 doctest（未改 rt-gfx）。
- 真机日志/截图见 §4 表；数据报告 `_tmp/3d-assets-impl/REPORT.md`（含 §6 拓扑缺陷证据与修法、§8 修复后）、相机取证 `_tmp/camera-rev2/` 与 docs/182。
- docs/182 证据：`reverse/ida_asm/GA_chs_window.exe.asm`、`tools/disasm.py` 复核、`_tmp/camera-rev2/*.asm`。
