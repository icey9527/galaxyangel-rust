# docs/218 SLG 真实 3D 画面增强：0x0121 真 au 帧矩阵 + 真资产太空元素第一版（ob20A 行星 DDS + ob60A/frea_01 加法光斑）

> 2026-12-21（用户指示恢复自动推进后，使用只读调研子代理 + 实现子代理完成）。用户希望“尽快看到精彩战斗”，本轮先落地两项**真资产/真数据**的可见画质增强：① 0x0121 的单位世界矩阵改读 STAGE #87 真实 `au01_2_1.x` 帧（不再用 UnitSpawn 回退）；② 0x0111 场景新增真实行星贴图 `ob20A_0.dds`（新 DDS 解码器）与真实 `ob60A.bmp` 加法光斑（位于 `frea_01` 的真实世界投影点），在 3D 之后、HUD 之前绘制；并加 `--cam-script horizon` 仅 debug-tools 真机验收机位。两项都诚实标注了近似（见 §3/§4）。

## 1. 0x0121：真实 au 帧矩阵接线（代码 `0404998`）

- 只读调研发现：`mp01_2_1.tbl STAGE #87 = au01_2_1.x`（fmt-slg `stage.stage.au_x`），`au01_2_1.x` 有 22 帧（`SCENE_ROOT` + 21 个单位，显示名含 `Elsior`、`ENEMY01..12`、`FRIENDLY01..03`、`GA001..005`）；此前 `real3d.rs` 仅对 payload==0x0111 读 au 帧，0x0121 全走 `UnitSpawn.matrix` 回退（相机目标/取景错误）。
- 改动 `apps/desktop/src/modes/slg/real3d.rs`：两关统一读 `stage.stage.au_x`（空/NULL/读取失败 → warning + 回退），按 `spawn.display_name.trim().to_ascii_uppercase()` 查帧 → `Mat4::from_rows`；新增 `au_hits`/`au_fallbacks` 诊断计数，0x0111 info 原样。
- 真实资产单测：`real_mp01_1_1_loads_30_asteroids_with_unit_models` 断言 0x0111 `au_hits=19` 回退0；`real_mp01_2_1_loads_160_asteroids_with_unit_models` 断言 0x0121 `au_hits=21` 回退0 无 au warning、MU201(ENEMY01) 世界平移约 `(-13900,2800,19800)`；新增 `real_mp01_2_1_units_use_stage87_au_frame_worlds` 逐一比对 21 个实例矩阵 == 对应显示名 au 帧矩阵，并确认 0x0111 仍 19/19。
- `cargo test -p desktop --bin desktop real3d`：**8 passed / 0 failed**；`... slg`：**76 passed**（合并 spacefx 后 79 passed）。
- 限制：仍是静态首帧矩阵，不含运行期移动/转向/LOD；0x0121 的既有真机基线截图哈希本轮未更新比对（见 §5），但默认 0111/0121 结果路线门禁仍全过。

## 2. 真资产太空元素第一版（代码 `de91788`）

### 2.1 新解码/解析（`crates/fmt-x`）
- 新增 `src/dds.rs`：最小严格 DDS 解码器（校验 128B 头、dwSize=124、flags 0xA1007、64×64、32bpp、无 FourCC/无压缩、RGBA 掩码 R=00FF0000 G=0000FF00 B=000000FF A=FF000000、数据长度严格 128+16384），BGRA8→RGBA8 输出 `fmt_image::Surface`；其它格式 Err。真实 `ob20A_0.dds` 64×64、alpha 0..255 实测解码通过。
- `mox.rs`：扩展 billboard mox（无 `#0..#N` 网格名、只有 `Mesh Num=1,Tex=...` 与 `Billboard` 段）最小解析，`MoxFile` 记录 `tex` 与 quad 尺寸描述；`ob20A.mox` Description 5000×5000、`ob60A.mox` 60000×30000（语义/用途见限制）。
- `cargo test -p fmt-x`：4 passed（dds 单元）+ real_data **12 passed**（含真实 DDS/mox 测试）+ text_synthetic 6 passed。

### 2.2 投影与绘制（`apps/desktop/src/modes/slg/real3d.rs`、`scene.rs`）
- `SlgReal3d::load` 额外读 `ao` 帧（`ao01_1_1.x`，仅 0x0111 有 `planet_01`、`frea_01`）与两张真实贴图；缺资产/解码失败记 warning 并禁用对应效果，不崩。
- `SlgReal3d::space_sprites(renderer) -> Vec<SpriteDraw>`：用当前相机 `view * projection(逻辑宽/高)` 将世界点投影；`clip.w>0`、NDC z∈[0,1]、中心在屏内才画。屏幕坐标按逻辑 640×480（`renderer.logical_size()`）。
  - **`planet_01` 行星**：真实 `ob20A_0.dds` 普通 alpha 贴图，屏幕尺寸按 5000×5000 世界尺寸随 view-depth 缩放（约 31–35px）；在 3D 后、HUD 前。
  - **`frea_01` 光斑**：真实 `ob60A.bmp`（64×64 24bpp，`fmt_x::decode_bmp`）以 `with_additive(true)` 加法混合绘制在 `frea_01` 世界点投影处；按 billboard mox 描述尺寸（60000×30000）随深度缩放到逻辑像素（实测约 354×177px），形成一束青蓝色水平光晕，视觉上叠加在行星上。
- `SlgScene::sprites()`：3D draw 成功后先取 HUD sprites，再把 `real3d.space_sprites()` 放在 HUD 之前返回（绘制顺序：3D → 太空元素 → HUD）；若 space 为空则原样返回 HUD（默认 cam1 两条路线通常为空 → 既有行为/哈希不变）。GPU 纹理随 `release_gpu` 释放（由 agent 实现，单测 `placeholder_sprites_upload_update_and_release_is_idempotent_without_gpu` 等通过）。
- 新增 `--cam-script horizon`（仅 debug-tools；`debug/slg.rs` + `debug/mod.rs` usage）：frame 3 注入 7×`InputEvent::Down`（cam2 pitch 0.35π → ≈−0.02044 rad，抬到地平线上方约1.17°）+ 14×`InputEvent::Wheel{delta:+1}` 拉近到 cam2 min=30000；原因：不拉近时 planet/frea 的 view 深度≈235k/242k > far=188100 会被 NDC z 裁剪，拉到 30000 后两点同时落在 640×480 屏内。两处新输入站点已在 `behavior_evidence.rs` 登记为 `Evidence::Unverified`（代理真机自测工具、仅 debug-tools），台账重钉基线 `de91788`（remap 50 条 37 漂移，behavior_evidence **21 passed**）。

## 3. 真机验收（最终 release exe 2026-12-21 00:58:11，9,746,432 B，SHA256 `AE578788DF9BA998DC515EA2FD34030BF56CFFA597F91AA6DBF07AA3336B31CD`，代码 `de91788`）

- 命令：`--debug slg --payload 0x0111 --auto confirm --expect advance --camera cam2 --cam-script horizon`（`GA_SHOT_DIR=D:\ga_remake\_tmp\slg_shots_horizon`，日志 `_tmp/slg_sandbox_horizon.log`）。
- 结果：**exit 0，PASS outcome=Some(Advance) phase=Done frames=857 shots=5**；日志 `[SLG-3D] 真实 3D 已接：单位实例 19（AW 6 + EF 13），背景小行星 30 实例（3 组，aa 帧矩阵，未含随机缩放/公转），模型 10，draws 23，展开顶点 53691，三角 17897`；`frame=3 相机输入脚本 horizon（21 个事件）`。
- 新截图哈希：`01_waiting=0B9E95AFFB85056C`、`02_after_command=4672E0BAAC94DE14`、`03_mid=2B19EC1B31DDCF9B`、`04_verdict=0C6974D6E00B3ABA`、`05_finished=213CD889AFDB79C8`（均为 640×480 PNG，位于 `_tmp/slg_shots_horizon/`）。
- **目视**（`read_image` 看过 `02_after_command.png` 与 `03_mid.png`）：黑底星空中出现**真实的灰蓝色环形/球状行星 `ob20A_0.dds`**（上方中央偏右，约 (360,125)，带 alpha 边缘），行星前方叠加**真实的青蓝色水平光晕/十字 flare `ob60A.bmp`**（约 (395,153) 为中心横向延展，像一束能量 / 星体光斑），多颗真实小行星（左上/左中/右下等）分布在黑暗太空里，底部前景是大型行星弧面；HUD 时间/按钮/左列槽位清晰压在最上层，未被光斑遮住；顶栏 M1 护栏文字仍在。整体从“黑底单舰近景”变成可见星体、行星、小行星与光晕的太空战场背景。
- 门禁：最终 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**（真机 beam 39/39、HUD 10 路线 102 断言均通过，既有截图哈希不变——说明默认 cam1 路线未受太空元素影响）。本轮未重跑全量 desktop（仅 `slg` 79 passed、`fmt-x` 全过、`rt-gfx` 未再跑；上一轮全量 1621 passed 在 `d24606a`）。

## 4. 诚实限制（重要）

- `frea_01` **不是完整 CFlare**：只是把整张真实 `ob60A.bmp` 以加法混合按世界锚点投影成一张静态大 sprite；没有原版 CFlare 的五瓣偏移/距离视角衰减/Shiny 与 FlareInc/Dec 动态强度/顶点色/AA/精确混合状态。尺寸用 `ob60A.mox` 的 Billboard 描述（60000×30000）近似，**该尺寸/用途语义未反汇编证实**；如果原版实际更小或采用其它布局，需要后续反汇编/原版截图对照校正。
- `planet_01`：DDS 贴图与世界坐标是真实资产；但用当前统一相机直接投影 + 普通 alpha 2D sprite，尺寸按 mox Description 的 5000×5000（实验值，语义未证），**不是**原版第二 `CMScene`/专用 Billboard 管线（零平移视图、精确朝屏/深度混合仍缺）。
- 太空元素仅在 0x0111 有 `ao01_1_1.x` 的 `planet_01/frea_01`；0x0121 未接（若无 ao 帧则无效果）。
- `horizon` 相机仅 debug-tools 验收用；正式玩法默认 cam1 看 MU103 近景时 planet/frea 在相机背后/出屏，所以**普通玩家默认开局看不到这些新背景**，需按 C 切 cam2 再手动旋转/拉近（或后续把正式相机/玩家输入接得更好）。这是当前“看精彩战斗”体验的最大缺口之一。
- 画面仍是静态单位矩阵、无移动/转向/AI/真实光束/爆炸；M2 默认局仍是 M1 占位伤害（仅 beamtest 走真实 0x1002 计时/命中）。

## 5. 未完成/下一刀

- **M2 观测机位 + 关键时刻截图**：已同时派发实现子代理 `impl-m2watch`（`--cam-script m2watch`：debug_beam_test 后把相机对准 MU101↔MU201，在发射/槽1请求/槽0命中/槽1击毁各存一帧）——待其返回后主代理审查/真机验收/提交。
- 0x0121 视觉：真实 au 帧已接入，但 `check_slg_m2_beam.py` 的 result0121 路线只断言结果画面；未建立 0x0121 waiting/mid 新哈希基线（旧文档中的 0121 四图哈希是接入前 fallback 画面，不再代表当前）。
- 真实可见光束/命中爆炸需 CEffect 层（EffectsA/B/C→oe*.tbl→mox/motion 动画），调研（只读）确认对应真实资源：`SLG_EFFECT_MUZZLE_SmallLaser000`→130 (`oe130A/B/C`,`oe130A01/02.mox`)、`SLG_EFFECT_SPATTACK_GA002_000`→520 (`oe521A01..06.mox`)、`SLG_EFFECT_HIT_MiddleExplosion000`→50 (`oe050A01..03.mox`)、命中特效 `#215`；现有 `fmt_slg` 未解析 effects 表，`rt-gfx` 只有静态不透明三角形管线，需新增 effect 层，不是小改。
- 原版再开火需命令 4（F，SP==100、燃料非0、命令掩码 bit3）+ 准备任务成功 + 两槽状态机 1→2→3→0 收尾；SP 回充运行期常量未证，不臆造。默认局要自然打完整真实战争还需真实移动/任务/其它武器类别。

提交链：`0404998`（0x0121 au 帧）→ `de91788`（太空元素 + horizon）→ `aa9bae0`（台账/输入登记）→ docs/218（后续 commit），已推送 `origin/main`（`b3c2040..` 后续；以 push 结果为准）。
