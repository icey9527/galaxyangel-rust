# 181 · SLG 3D 首帧里程碑：`fmt-x` 真模型解析 + `rt-gfx` wgpu 3D 管线 + `--debug 3d` 真机 GPU 出图（2026-12-20）

> **⚠ 历史记录（已被 docs/183 更正）**：本文件 §1.1/§2 的 `ou02A_0.x`「1710 四边面 / 3420 三角」「展开顶点 10260」等数据与 §2 表中的全部截图 sha256 都建立在旧 `fmt-x` 对二进制 `Mesh` 面表的误读上（把每面顶点数当索引）；**这些拓扑数字与旧截图证据作废**，以 `docs/183` 的修正数据（`ou02A_0.x` = 1169 顶点 / 1710 三角 / 0 四边；新截图哈希）为准。本文件其余部分（`rt-gfx` 3D pass 设计、`--debug 3d` 管线、`GA_SHOT_DIR` 回读、LOD 是细节档而非部件等）仍有效。
>
> 用户 2026-12-20：「用临时占位感觉不太好……能不能一步到位？比如说 3d 什么的，什么时候做」。
> 本文件记录**第一步真实 3D 落地**：没有继续扩 2D 占位，而是把「真 `.mox/.x` 模型 + 真贴图 + 真投影 + 真 wgpu 深度/光照 pass + GPU 回读截图」跑通了。仍是**第一块**，不是完整 SLG 3D（原版相机/场景/特效/HUD/规则见 §4/§5）。
> 设计依据：docs/180（渲染接入设计，本次已实现）、docs/179（数据/相机/灯光侦察）、docs/178（`--debug slg` 自测沙箱与 GPU 回读约定）。

## 0. TL;DR

- 新 crate **`fmt-x`**（`crates/fmt-x/`，零外部依赖，仅 `fmt-tbl`）：`xof 0303bin` 静态网格子集解析 → 四边面三角化/逐角法线/UV/按材质拆分/Frame 变换；`.mox` 薄 schema（复用 `fmt_tbl::Iidx`）；24bpp BMP → top-down RGBA8。真实数据 4 条 golden 测试通过。
- **`rt-gfx` 加 3D 子模块**（`math3d.rs` + `renderer3d.rs`，`renderer.rs`/`lib.rs` 接线）：`MeshVertex/MeshHandle/Camera3d/Light3d/Material3d/MeshDraw` + `Renderer::{create_mesh3d, free_mesh3d, set_camera3d, set_lights3d, draw_mesh3d}`；有 3D 时先 3D pass（`Depth32Float` Clear 1.0 + color Clear）再 2D pass（Load）；`capture_frame_offscreen` 同步重放 3D；无 3D 时保持原单 pass 2D 路径。`cargo test -p rt-gfx` 175 lib + 4 doctest 全过（含 naga 校验、无窗口 GPU 3D 出图回读）。
- 新调试命令 **`--debug 3d`**（仅 `debug-tools` feature）：开真 640×480 GPU 窗口，按真实表链 `mp01_1_1.tbl → AW_UNIT MU100 → Unit_AW1.idx UN1001 幸运星 → ou02A.mox → ou02A_0.x (LOD0) → 2 张 256×256 BMP` 上传 GPU 并绘制；真实投影 `SCENE #960 = 30,50,188100`（fovY=30°、near=50、far=188100）；`GA_SHOT_DIR` 回读 PNG `slg3d_<unit>_<payload>.png`，成功退出码 0。
- **真机结果（release，见 §2 截图）**：`MU100` 的 3D 飞船（幸运星）在 640×480 中清晰出图——不是占位画布、不是纯色/黑屏，贴图（青/红/白涂装）与光照明暗可见；`MU101`（功夫战机 `ou03A.mox`）同样出图（不同模型）；背面机位（`--eye 0,12,-110`）明显更暗且形状不同 → 3D 几何/朝向/光照随视角变化；`--lod 1` 是同一飞船的低细节档 → 证实 `[Mesh] #0..#3` 是 **LOD 档**，不是 4 个应叠加的部件。

## 1. 本次实现

### 1.1 `crates/fmt-x`（新）

| 文件 | 内容 |
|---|---|
| `src/xof.rs` | `parse_xof`：DirectX xof 二进制 token 流（`NAME/STRING/INTEGER/GUID/INTEGER_LIST/FLOAT_LIST/OBRACE/CBRACE/...`，与 `_tmp/3d-assets/xof_probe.py` 同源格式）；`extract_static_mesh`/`load_static_x`：提取 `Frame`/`FrameTransformMatrix`/`Mesh`/`MeshNormals`/`MeshTextureCoords`/`MeshMaterialList`/`Material`/`TextureFilename`，四边面扇形三角化 `(0,k,k+1)`、逐角顶点（position/normal/uv）展开、按材质拆 part、法线缺失时回退几何法线、Frame 变换烘进顶点/法线（行向量、`Mat::normal_dir` 余子式）。`xof 0303txt`/模板定义/未知 token 明确 `Err`。 |
| `src/mox.rs` | `parse_mox`：`Iidx::parse` 后读 `[Mesh] #Num/#0..#/#Frame`、`[Description]` 6 标志、`[Motion] #Num`、`[LOD]`；真实 `ou02A.mox` 解析出 5 个 mesh 名、frame、motion=0、cull=3/light=1 等。 |
| `src/bmp.rs` | `decode_bmp`：24bpp `BI_RGB`、行 4 字节对齐、底向上/顶向下、BGR→RGBA、alpha=255；非 24bpp/压缩/截断明确 `Err`；允许尾随字节。 |
| `tests/real_data.rs` | 只读 `D:\ga\Dat`（`fmt-hub`，缺失环境自动跳过）：`ou02A.mox` schema；`ou02A_0.x` 1169 顶点/1710 四边面/3420 三角/2 材质/2 贴图；`_1/_2/_3` 顶点 464/194/68；`_4.x` 16B 头=合法空网格；8 张 BMP（256/128/64/32 各 2）解码且非纯色。**4 passed**。 |

`fmt-x` 已加入根 `Cargo.toml [workspace.dependencies]` 与 `apps/desktop/Cargo.toml`（`fmt-x.workspace = true`；根 members 用 `crates/*` 通配，无需改 `members`）。`Cargo.lock` 随新 crate 更新。

### 1.2 `crates/rt-gfx` 3D 子模块（按 docs/180 方案 A 实现）

- `src/math3d.rs`：`Mat4`（行主序/行向量，`from_rows/mul/transform_point/transform_dir/translation/look_at_lh/perspective_fov_lh/normal_matrix`）；CPU 行主序原样上传 uniform，WGSL 里 `M * vec4` 等价 D3D 行向量（不手动二次转置）。
- `src/renderer3d.rs`：`MeshHandle`（槽位+generation 防 ABA）、`MeshVertex`（pos/normal/uv，32B）、`Camera3d`、`Light3d`、`Material3d`、`MeshDraw`、`Gfx3d`（不透明管线 `Depth32Float`+`Less`+Write、`cull_mode=None`、`blend=None`、sample_count 1；双平行光 Lambert+ambient 最小 WGSL；object uniform 按 `min_uniform_buffer_offset_alignment` 动态偏移；mesh buffer 长期驻留）、`Stage3d`（每帧 CPU 提交，`begin_frame` 清空）。
- `src/renderer.rs`：`Renderer` 持 `gfx3d`/`stage3d`；新增 `create_mesh3d/free_mesh3d/set_camera3d/set_lights3d/draw_mesh3d`；`end_frame` 在 `stage3d` 有有效 draw+camera 时先录 3D pass（color Clear + depth Clear(1.0)，viewport/scissor=`image_rect()`），随后 2D pass 用 Load；无 3D 时保持旧单 pass 逐字节不变；`capture_frame_offscreen` 用同一编码函数重放 3D+2D（离屏 depth 按 logical 尺寸建）；surface resize/Outdated 时 depth 失效重建；capture 后才清 `stage3d`。
- `src/lib.rs`：re-export `Mat4`、`Camera3d/Light3d/Material3d/MeshDraw/MeshHandle/MeshVertex/MAX_LIGHTS3D`。
- 验证：`cargo test -p rt-gfx` → **175 lib tests + 4 doctests 全过**（含 naga 校验 WGSL、无窗口 GPU 3D 出图回读、viewport/pass/capture 源码护栏）。
- 范围限制（如实）：只做不透明静态网格 + Lambert/ambient；`specular/shininess` 字段保留未消费；无剔除、无 MSAA、无透明排序、无蒙皮/动画。

### 1.3 `--debug 3d`（`apps/desktop/src/modes/debug/d3.rs` + `mod.rs` 注册）

```powershell
$env:GA_SHOT_DIR='D:\ga_remake\_tmp\3d_shots\m1_lod0'
.\target\release\desktop.exe --debug 3d --unit MU100
# 可选：--payload 0x0111|0x0121；--eye dx,dy,dz（默认 0,12,110）；--lod N（默认 0）
```

数据链（全部真实、只读 `Assets`）：

1. `mp01_1_1.tbl`（`--payload 0x0111`；`0x0121` → `mp01_2_1.tbl`）→ `fmt_slg::StageTable::parse`；按 `unit_id` 找 `AW_UNIT`（再找 `EF_UNIT`）；`STAGE #60` → `Unit_AW1.idx` → `fmt_slg::UnitIndex::parse` → `UnitDef.mox[0]`（A 档）。默认 `MU100 → GA001 / UN1001 幸运星 / ou02A.mox`。
2. `fmt_x::parse_mox`：5 个 mesh 名（`_0.._4`）、`[Motion] #Num=0`、`Description` 六标志。
3. **只取 `--lod` 档（默认 0）**：`ou02A_0.x` → `fmt_x::load_static_x` → parts=2（材质 0/1，贴图 `ou02U_0.bmp`/`ou02U_1.bmp`）。
4. 贴图：`Assets::read_path` → `decode_bmp` → `fmt_image::Surface` → `Renderer::upload`（GPU TextureId 0/1）。
5. 网格：展开顶点 4920+5340 → `Renderer::create_mesh3d`；世界矩阵 `Mat4::from_rows(AW_UNIT #105)`（平移 `-21800,-500,-26000`）；调试机位 `eye=target+[0,12,110]`、`look_at_lh(eye,target,+Y)`；投影来自 `SCENE #960="30,50,188100"` → fovY=30°、near=50、far=188100；灯光颜色取真实 Light1（diffuse 白、ambient 50/255）与 Light2（diffuse 0/85/107），**方向为测试方向**（docs/179 §4.3 原版 `dword_4EC370` 默认方向未解）。
6. 第 2 帧 `renderer.request_capture()` → 下一帧 `take_capture()` → `modes::save_captured_frame` → `GA_SHOT_DIR/slg3d_<unit>_<payload>.png`；随后 `free_mesh3d`/`free_texture` 并退出。未设 `GA_SHOT_DIR` 时只跑两帧成功退出（不伪造截图）。

单元测试：3 条纯解析（`--eye`/`--payload`/默认值与错误）；`modes::debug::d3` **3 passed**。

## 2. 真机证据（release）

> exe：手动 `cargo build --release -p desktop`（含 debug-tools 默认 feature），2026-12-20 01:39:31 版本；之后按收口流程由 `tools/build_release.ps1` 重建/复验。
> **最终 release 复验**：`tools/build_release.ps1` 构建的 exe（2026-12-20 01:46:27，9,341,952 B，脚本确认「比最后一次改动新」）复跑 `--debug 3d --unit MU100` → PASS（draws=2 verts=10260 tris=3420），`_tmp/3d_shots/final/slg3d_MU100_0111.png` 的 sha256 与下表 `e08b…` 相同；同一 exe 跑 `--debug slg --payload 0x0111 --auto confirm --expect advance` → PASS（617 帧/5 图，`_tmp/slg_sandbox_final2.log`）→ rt-gfx 3D 改动未回归无 3D 的 2D 路径。日志：`_tmp/d3_sandbox_final_exe.log`。
> 全部命令由代理自己启动真窗口、自己回读 PNG；日志在 `_tmp/d3_sandbox_*.log`，图在 `_tmp/3d_shots/`。

| 运行 | 日志 | 结果 | PNG（640×480 RGBA，1,229,438 B 未压缩 PNG） | sha256 |
|---|---|---|---|---|
| `--unit MU100`（LOD0） | `_tmp/d3_sandbox_mu100_lod0_run1.log` | PASS：mox=ou02A.mox lod=0 draws=2 verts=10260 tris=3420 frames=3 exit 0；`ou02A_0.x` parts=2、`ou02U_0.bmp`/`ou02U_1.bmp` 256×256 | `_tmp/3d_shots/m1_lod0/slg3d_MU100_0111.png` | `e08b66431d11fd33880cd49eb5d9116cee7ee287fc0a4038a402d82b87e2283e` |
| `--unit MU100 --lod 1` | `_tmp/d3_sandbox_lod1.log` | PASS：`_1.x` 464 原始顶点、draws=2 verts=3012 tris=1004 | `_tmp/3d_shots/m1_lod1/slg3d_MU100_0111_lod1.png` | `8b51e54cc1c66bf74a54b0a6f19275b238d346084814acc5e6ffe405d8595894` |
| `--unit MU100 --eye 0,12,-110` | `_tmp/d3_sandbox_back.log` | PASS：背面机位，verts/tris 同上 | `_tmp/3d_shots/m1_back/slg3d_MU100_0111.png` | `73c5e5685f35330636dccce1123c5f55f0556a16b88d819e0670de9742d45cec` |
| `--unit MU101` | `_tmp/d3_sandbox_mu101.log` | PASS：`MU101 → UN1002 功夫战机 → ou03A.mox` lod0 draws=2 verts=6720 tris=2240 | `_tmp/3d_shots/m1_mu101/slg3d_MU101_0111.png` | `1343e85c1944c38c6d55bec273a3c41ac931c55e4906d3cec8d8d26851940b22` |
| 反例（修复前，全部 mesh 叠加） | `_tmp/d3_sandbox_mu100_run1.log` | PASS 但 8 draws/4984 tris：把 `_0.._3` 四档全画在一起 → 同一飞船叠影/穿帮 | `_tmp/3d_shots/m1/slg3d_MU100_0111.png` | `6e56febe33ecc5c0fd46328e2ca50e00a998e2ac213fa61ace9337c52ba09071` |

### 2.1 目视（代理本人看真机 GPU 回读 PNG）

- **`slg3d_MU100_0111.png`（LOD0）**：640×480 深色清屏底上是一架完整的青/白/红涂装飞船，左右机翼/尾翼/中央机身可辨，贴图色块连续（真实 BMP 采样），表面有受光/背光渐变；位置居中、大小约占画面 65% 宽 × 50% 高；没有黑屏、全屏三角形、UV 拉伸或整片缺失。模型轮廓可辨为「幸运星」；与原版截图（无 3D 原版基准，见 §4）尚不能做像素/朝向对齐。
- **`slg3d_MU101_0111.png`**：另一架（功夫战机）红/黑/青涂装的飞船，明显不同于 MU100 → 真实不同模型/贴图链，不是同一模型换名。
- **背面机位**：同一飞船从 `z-110` 方向看，整体明显更暗（测试主光从前方来）、可见后部结构与不同面片 → 法线/光照/3D 朝向确实参与，不是固定 2D 图。
- **LOD1**：同一艘幸运星低细节版本（464 原始顶点/1004 三角），轮廓一致但细节更少 → 证实 `_0.._3` 是同一模型的 LOD 档；**首版只画最高档 `_0.x`**。`ou02A_4.x` 为 16B xof 头（空网格），不画。
- **反例图**：把 4 档叠画会产生大量穿插/重影（如上表），这是首版 `--lod` 修复前的教训；docs/180 §4.4 步骤 3 曾把 4 个 mesh 当作「4 个部件」，**现更正为 LOD 档，不应叠加**。

## 3. 里程碑边界（哪些是真实、哪些还不是）

| 项 | 现状 |
|---|---|
| 模型/贴图数据 | ✅ 真实 `ou02A.mox`/`ou03A.mox` 的 LOD0 三角网格 + 8 张 BMP（仅 24bpp）真实上传/采样。 |
| 投影 | ✅ 硬证据 `SCENE #960` → fovY 30°、near 50、far 188100，aspect 640/480。 |
| 3D 渲染 | ✅ 真 wgpu 3D pass：深度测试/写入、贴图、UV、光照（Lambert+ambient 近似）、viewport/capture；不透明/无剔除/无 MSAA。 |
| 模型位置 | ⚠ `AW_UNIT #105` 16-float 兜底；原版优先 `au01_1_1.x` 同名帧（text xof，fmt-x 未支持）→ **未做**。 |
| 相机 | ❌ 不是原版相机：`sub_43E960` 视图矩阵未解码；`STAGE #11=125,-16,523` 是 yaw/pitch/distance（docs/179 §4.2），首帧 cam1/cam2 未定。当前是明确标注的 debug look-at。 |
| 灯光方向 | ❌ 测试方向；颜色取真实 Light1/Light2；原版 `dword_4EC370` 默认方向/雾参数未解；镜面光未做。 |
| 场景/背景 | ❌ 未画 `aa01_1_1.x` 小行星/灯光帧、`ao01_1_1.x` 行星/光斑、`hk01_1_1.x`、`ob41/ob01.mox`；仅黑清屏底。 |
| LOD/变体 | ⚠ LOD 固定 #0（原版选择阈值/当前档未解）；模型固定 A 档（`a2+14252` 未找到）。 |
| 标线与裁剪 | ⚠ `cull_mode=None`（未按 `Description.Cull=3` 校映射）；未做雾/透明/加法混合；单位世界矩阵旋转/转置未用汇编核。 |
| 接 SLG | ❌ 未接 `SlgScene`、未改 M1 占位/规则/存档；`--debug 3d` 独立沙箱。 |
| 原版像素基准 | ❌ 没有原版 SLG 3D 真机截图/录屏可对照（docs/171/179 已列为高风险）；当前只能证明「真数据 + 真 3D 管线 + 真出图」，不能宣称 1:1 画面。 |

## 4. 下一步（按此顺序；每步都走 `--debug 3d`/`GA_SHOT_DIR` 真机截图验收）

1. **fmt-x 扩到 text xof 与 frame 树**：`au01_1_1.x`（单位出生帧矩阵，替换 #105 兜底）、`aa01_1_1.x`（Light1/Light2 帧世界矩阵 → 真光方向；小行星 Frame）、`ao01_1_1.x`（行星/光斑定位）、`hk01_1_1.x`（场景盒）；`hk` 是 `xof 0303txt`，需要文本 lexer/parser + 模板声明跳过。验收：解析出 Light1/Light2 世界方向并与 `dword_4EC370` 对照（仍需反汇编/真机截图）。
2. **多单位/场景出图**：`--debug 3d` 支持多个 unit（真实世界矩阵，先 #105，后 au 帧）与背景 `.mox`（ob41/ob01）→ 验证深度遮挡/顺序无关/近远裁剪；再校 `Cull=3/1` 映射、透明/雾/双灯 specular。
3. **原版相机**：反汇编 `sub_43E960`（2829 B）与 `sub_42DA20` 切换，确定 cam1（yaw 125°/pitch -16°/distance 523）与 cam2（eye (0,80000,-30000) → target 0）的视图矩阵生成与首帧选哪台；把 debug 机位替换为真机位，才谈构图 1:1。
4. **替换 SLG 占位画面**：给 `SlgScene` 加真实渲染模式（3D 场景/单位 → 真实 HUD `SLGF_32`）；先保留 M1 规则做视觉壳，等规则线（M2：移动/攻击/伤害/命中/AI/任务）按机器码接管后删除占位文案/提示条/画布。`--debug slg` 的自动注入+截图回路直接复用到真实画面验收。
5. **原版基准**：用户/环境若能提供原版 SLG 运行截图或录屏（第一帧、开战、结算），用来做相机/朝向/灯光的最终对齐——当前仓库没有该基准，是 1:1 验收最大缺口。

## 5. 复现/证据索引

- 设计：`docs/180-SLG3D渲染管线接入设计.md`（实现状态见本文件；LOD 更正在 §2.1）；数据：`docs/179-SLG3D数据层侦察与首帧资源清单.md`。
- 代码：`crates/fmt-x/{Cargo.toml,src/lib.rs,src/xof.rs,src/mox.rs,src/bmp.rs,tests/real_data.rs}`；`crates/rt-gfx/src/{math3d.rs,renderer3d.rs,renderer.rs,lib.rs}`；`apps/desktop/src/modes/debug/{d3.rs,mod.rs}`。
- 测试日志：`_tmp/fmtx_final_tests.log`、`_tmp/rtgfx_final_tests.log`、`_tmp/d3_full_tests.log`、`_tmp/d3_parse_tests1.log`、`_tmp/ev_d3_1.log`。
- 真机日志/截图：`_tmp/d3_sandbox_{mu100_lod0_run1,lod1,back,mu101,mu100_run1}.log`；`_tmp/3d_shots/{m1_lod0,m1_lod1,m1_back,m1_mu101,m1}/*.png`。
