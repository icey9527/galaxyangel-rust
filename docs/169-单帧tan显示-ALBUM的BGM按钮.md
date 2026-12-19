# 169 — 单帧 `.tan` 显示：ALBUM 的 BGM 按钮（`pxbtn01.tan` / `cxbtn01.tan`）

- 日期：2026-12-19（收尾轮；代理 `impl-tan-single-frame-render` 做到测试通过/变异后因服务错误中断，文档由 lead 按落盘代码与 `_tmp/impl-tan-single-frame-render/` 日志补写）
- 基线：`HEAD = aaefe1b`（干净）；本轮未提交前桌面全量 `cargo test -p desktop --bin desktop` = **1536 passed / 0 failed / 10 ignored**
- 相关：docs/152（RatScene 子对象按 priority 排序）、docs/155（TBM16 = Rgb565）、docs/160/163（GPU `upload_cached` + 常驻 LRU）、docs/165 §2（`.tan` 头 +0x14 priority；全库仅 2 个 `.tan`）

## 结论摘要

1. 原版 `CGTanObj` 对**单帧与多帧走同一条 Load**：`.tan` 的每一帧都是一张内嵌 `T32 `/`4444`/`1555`/`TBM ` 贴图，`this[50]` 指当前帧，`CGTanObj::Render`（`sub_6209A4C0`）直接委托它 Render。**单帧 `.tan` 就是一张要画的图**，不是「不是动画所以不画」。
2. docs/165 实测全库只有 2 个 `.tan` 子对象：`pxscr00.rat`/`pxbtn01.tan`（ALBUM 底栏）与 `cxscr00.rat`/`cxbtn01.tan`，都是对象数组 index 3、buttonID **196**（BGM 播放/暂停）、49×33 @ (253,426)、TAN 头 priority **0xA130**、`frameCount=1`。
3. 此前 `fmt_tan::Tan::parse` 对 `frameCount <= 1` 返回 `NotAnAnimation`，`rat_layer` 里 `.tan` 一律 `ids=None`（只登 priority、不画）→ **ALBUM 底栏的 BGM 按钮图标是缺的**。
4. 本轮：`fmt_tan` 新增 **`Tan::parse_any`**（允许单帧；`parse` 保持只收动画）；`title::load::decode_one_in` 改用 `parse_any` 按帧表切帧 0 并带 TAN 头 priority；`rat_layer` 新增 **`load_tan_texture`**（单帧 `.tan` → 帧 0 Surface → `upload_cached("名字#tan0")`）；`load_texture` 拆出可注入上传闭包的 `load_texture_with<U>`（生产闭包仍是 `renderer.upload_cached(key, surface)`）。
5. 真数据测试确认：`pxscr00.rat` / `cxscr00.rat` 的静止帧现在含 49×33 @ (253,426)、alpha 255、非加法的 tan sprite；`%sf`（`pxbtn01f.tan`/`cxbtn01f.tan`）与 `%sl`（`pxbtn01l.tan`/`cxbtn01l.tan`）单帧高亮变体同样能画；`%sb`（`pxbtn01b.tan`）是 **7 帧动画**，RatScene 这一层仍不播（见 §6）。

---

## 1. 原版证据（均见 docs/165 §2 与本轮复核）

| 项 | 证据 |
|---|---|
| `.tan` 对象由谁创建 | `CGMan::OpenGObjFromCMem` `0x62088C50`（伪 C `.c:7434-7440`）对 magic `0x204E4154`（`"TAN "`）→ `sub_620999E0`（`CGTanObj` ctor，vtable `off_6210C7F0`） |
| Load | vtable+0x0C = `sub_62099DE0`；伪 C `.c:24734` `*((_DWORD *)this + 3) = v20[5];` / asm `mov ecx,[edi+14h]; mov [ebx+0Ch],ecx` → **priority = TAN 头 +0x14** 写入 `CGObj+0x0C` |
| 帧对象 | `sub_62099DE0` 按 TAN 头 `+0x08/+0x0C/+0x10`（seqCount / frameCount / 默认序列）与 `+0x28` 起两张偏移表，对**每一帧**调 `sub_62097FD0` 分配 `0xC4` 字节内嵌贴图对象并 Load（`T32 `/`4444`/`1555`/`TBM `）；`this[50]`（+0xC8）= 当前帧 |
| Render | `CGTanObj::Render` = vtable+0x38 = `sub_6209A4C0`（伪 C `.c:24968-24978`，委托 `this[50]` 的 Render）→ 可见绘制 |
| 帧头覆盖 | Load 末尾用当前帧 `GetRect` 覆盖 TAN 头的 W/H（尺寸取**帧 0 自己的头**：49×33） |
| 单帧仍是合法数据 | 真数据 `frameCount=1`、`steps=[(0,1000)]`；`parse` 旧行为（只收动画）保留给 `load_tan_anim` 的动画调用方，新增 `parse_any` 给静态帧路径 |
| 优先级 | TAN 头 +0x14，不是内嵌帧头 +0x08（docs/165） |

## 2. 真数据（离线 dump + 测试断言；脚本 `_tmp/impl-tan-single-frame-render/dump_tan.py`、`decode_png.py`、`list_prio.py`）

+`pxscr00.rat`/`cxscr00.rat` 对象 index 3 = `.tan`，buttonID 196，state 12291，`seq=1 frames=1`，pos (253,426)，49×33，TAN 头 priority 0xA130；rat 头 priority 0xA201。

| 名字 | 容器 | 内嵌帧 magic | TAN 头 priority | 帧中心像素 (24,16) RGBA | 不透明像素数 |
|---|---|---|---|---|---|
| `pxbtn01.tan` | `pxscr00.rat` 常态 | `T32 ` | 0xA130 | [150, 249, 255, 255] | 1519 |
| `pxbtn01f.tan` | `%sf` 焦点 | `T32 ` | 0xA132 | [255, 177, 255, 255] | 1519 |
| `pxbtn01l.tan` | `%sl` 锁定 | `T32 ` | 0xA131 | [255, 255, 175, 255] | 1519 |
| `cxbtn01.tan` | `cxscr00.rat` 常态 | `4444` | 0xA130 | [170, 255, 255, 255] | 1531 |
| `cxbtn01f.tan` | `%sf` | `4444` | 0xA132 | [255, 204, 255, 255] | 1531 |
| `cxbtn01l.tan` | `%sl` | `4444` | 0xA131 | [255, 255, 204, 255] | 1531 |
| `pxbtn01b.tan` | `%sb`（Blocked） | 多帧动画（7 帧） | — | 不属静态路径 | — |

离线 dump 的 PNG 在 `_tmp/impl-tan-single-frame-render/png/`（`pxbtn01.tan.f0.png`、`cxbtn01.tan.f0.png`、`cxbtn01b.tan.f0..f3.png` 等）——常态/焦点/锁定三态都是同一枚 49×33 的图标，颜色分别偏青/偏品红/偏黄（游戏自己调 `%sf`/`%sl` 的着色调）。

## 3. 我方改动

### 3.1 `crates/fmt-tan/src/lib.rs`
- 新增 **`Tan::parse_any(bytes)`**（`:119`）：允许 `frameCount == 1`（`frames.len()==1`、`steps` 为文件里唯一时间轴项，如 `[(0,1000)]`）；`frameCount == 0` 仍 `TanError::NotAnAnimation`；多帧结果与原 `parse` 逐字段相同。
- 原 `Tan::parse(bytes)`（`:218`）保留「只收动画」语义：内部调 `parse_any`，`frames.len() <= 1` → `Err(NotAnAnimation)`（`load_tan_anim` 的调用方不变）。
- 新增 `Tan::is_single_frame()`（`:229`）；模块文档新增「单帧 `.tan`」一节说明两个入口的分工。
- 真数据：`Tan::priority` 已在 docs/165 暴露；`Tan::pos`/`size`/`flags` 不动。

### 3.2 `apps/desktop/src/modes/title/load.rs`
- `decode_one_in`（`:307`）的 `.tan` 分支不再写死 `&bytes[0x40..]`（那只对 `seqCount=1 && frameCount=1` 的头部形状碰巧成立），改：
  - `fmt_tan::Tan::parse_any(&bytes)`（失败 → `Err("TAN 解析失败：{e}")`）；
  - `tan.frames.len() != 1` → `Ok(None)`（**多帧 `.tan` 不是静态贴图**，仍由 `load_tan_anim` 走 `TanAnim` 播全部帧）；
  - 帧 0 字节 = `tan.frames[0]`，再 `fmt_image::Header::parse` / `Surface::decode`；
  - 返回的 `priority` = **`tan.priority`（TAN 头 +0x14）**，不是内嵌帧头 +0x08；
  - `.tan` 不进 `tex_cache`（容器，不是单张贴图），照旧解码；尺寸取帧 0 头（49×33）。
- `decode_origin_for_rat`（`:365`）的 `.tan` 分支改 `Tan::parse_any` + `tan.frames.first()` 取帧 0 的 origin（(`+0x0C/+0x10`)，真数据 0）。
- 说明：title 的 `LoadedScene`（ALBUM 主场景）本来就靠 `decode_one` 为每个贴图名字建纹理与 priority → **title 路径上单帧 `.tan` 此前其实走的是碰巧的 `0x40` 切片**（对单帧成立）；本轮改成按帧表正规解析，并对 `%sf/%sl/%sb` 变体正确区分（见测试）。

### 3.3 `apps/desktop/src/modes/adv/rat_layer.rs`（`\RatShow`、param_win、eyecatch 等共享的 `RatScene` 路径）
- `load_texture`（`:713`）保留签名，内部改为 `load_texture_with(assets, name, |key, surface| renderer.upload_cached(key, surface))`。
- 新增 **`load_texture_with<U>`**（`:731`，`U: FnMut(&str, &Surface) -> TextureId`）：真实分发代码（扩展名 → `.tan` 分流 → `tex_cache::decode_image` → `upload` → 返回 `(w,h,id,additive,origin,priority)`）；生产与无 GPU 测试共用（fake sink 记录 key/尺寸/像素）。
- 新增 **`load_tan_texture<U>`**（`:810`）：`read_path` → `Tan::parse_any` → `frames.len() != 1` → `Ok(None)`（不 acquire 任何帧句柄）→ 帧 0 `Header::parse` + `Surface::decode` → `upload(&tan_frame_gpu_key(name,0), &surface)` → 返回 `(帧头 w,h, id, 帧头 additive, Some(帧头 origin), tan.priority)`。GPU key = `名字#tan0`（与 title `load_tan_anim` 的 `名字#tan{帧号}` 同族，按名静态贴图不碰撞）。
- `load_into` / `scene_from_rat` 的两处贴图登记（docs/165 已加 `.tan` 头 priority）：现在 `load_texture` 对单帧 `.tan` 返回 `Some(...)` → 进入 `TextureTable`/`ids`/`priorities`，`RatScene::sprites()` 按 `plan_frame_dual_with_prm` 的 `(priority, source_object)` 排序把 tan quad 画出来（句柄由 `drain_textures → free_texture` 恰好释放一次）；多帧 `.tan` 仍走 `Ok(None)` + `tan_header_priority` 只登 priority（占位 0 面积）。
- 测试用 helper `raw_header_priority` 等不改语义。

### 3.4 `apps/desktop/src/modes/title/state.rs`
- 生产代码无改动（`LoadedScene::plan_frame` 已按名字的 `priorities` 排序，tan 的 priority 由 `decode_one` 给出）。
- 新增测试模块 `album_tan_tests`（`:5162`）：用**生产同形的 `LoadedScene`**（唯一差别是 GPU 句柄用 `1000+下标` 假 id）加载真 `pxscr00.rat`/`cxscr00.rat`，断言静止帧的 tan sprite。

### 3.5 `apps/desktop/src/tex_cache.rs`（台账守卫随重构更新）
- 源码护栏 `gpu_upload_points_use_upload_cached_source_guard` 原先断言 `rat_layer::load_texture` 文本里含 `renderer.upload_cached(name, &img.surface)`；重构后生产闭包是 `renderer.upload_cached(key, surface)`（`load_texture` → `load_texture_with`），守卫改为断言该闭包 + 新增 `load_tan_texture` 用 `tan_frame_gpu_key(name, 0)` / `upload(&key, &surface)` 且无裸 `renderer.upload(`。其余上传点守卫不变。

## 4. 测试与结果

新增/改动测试（真资产、无 GPU）：
- `crates/fmt-tan/src/tests.rs`：`parse_any_accepts_single_frame_tan_while_parse_still_rejects_it`、`parse_any_still_rejects_zero_frame_tan`、`parse_any_equals_parse_for_multi_frame_tan`、`single_frame_tan_anim_stays_on_frame_zero` → **14 passed**。
- `modes::adv::rat_layer::tests`（`:4571` `real_single_frame_tan_children_decode_and_are_drawn_in_priority_order`：真 `pxscr00.rat`/`cxscr00.rat` 的 plan 含 tan quad、pos (253,426)、49×33、priority 0xA130、绘制序在 `(priority, source_object)` 中正确、`sprites().len()==visible_quads`；`:4892` `real_load_texture_with_fake_sink_uploads_single_frame_tan_under_tan_frame_key`：fake sink 断言 key=`pxbtn01.tan#tan0`、普通贴图仍按名；`:4974` `single_frame_tan_button_variants_render_focus_and_locked_states`：`%sf`/`%sl` 单帧变体各画正确颜色）→ 定向 5 passed。
- `modes::title::load`（`:964` `real_single_frame_tan_button_frames_decode_from_the_frame_table`）：六个单/变体 `.tan` 的 magic、TAN 头 priority、像素、不透明数；`pxbtn01b.tan` 多帧 `decode_one` 返回 `Ok(None)`。
- `modes::title::state::album_tan_tests::album_bar_stationary_frame_draws_the_single_frame_tan_bgm_button`（`:5255`）：`pxscr00.rat`/`cxscr00.rat` 静止帧 sprite 列表含 `pxbtn01.tan`/`cxbtn01.tan`：button 196、49×33 @ (253,426)、alpha 255、非加法、颜色 [150,249,255]/[170,255,255]。
- `crates/rt-rat-scene`：79+14+3 passed；`rt-gfx --lib` 155 passed（含默认上限测试）。
- 全量合并树（lead 串行）：**desktop 1536 passed / 0 failed / 10 ignored**（本轮其它代理新增的 map/预取测试也在内；ignored 含 2 个 bench）。

变异（`_tmp/impl-tan-single-frame-render/mutation_m1.log`）：M1 把 `parse_any` 改回拒绝单帧 → `fmt-tan` FAILED **2 passed/2 failed**（`parse_any_accepts_single_frame...`、`single_frame_tan_anim_stays_on_frame_zero`：`NotAnAnimation { frames: 1 }`）；还原后 14 passed。另一记录 `mutation_m2.log` → 还原 `mutation_m2_restored.log`（rat_layer 定向 5 passed）。当前树无 `MUTATION` 残留。

## 5. 行号表（收尾快照）

| 文件 | 位置 |
|---|---|
| `crates/fmt-tan/src/lib.rs` | `parse_any` :119、`parse` :218、`is_single_frame` :229；模块文档「单帧 `.tan`」 |
| `apps/desktop/src/modes/adv/rat_layer.rs` | `load_texture` :713、`load_texture_with<U>` :731、`load_tan_texture<U>` :810、`tan_header_priority` :902；测试 :4571/:4892/:4974 |
| `apps/desktop/src/modes/title/load.rs` | `decode_one_in` :307、`decode_origin_for_rat` :365、测试 :964 |
| `apps/desktop/src/modes/title/state.rs` | `mod album_tan_tests` :5162、测试 :5255 |
| `apps/desktop/src/tex_cache.rs` | 守卫 `gpu_upload_points_use_upload_cached_source_guard`（约 :981 起，rat_layer 段） |

## 6. 未做 / 边界

1. **多帧 `.tan` 仍不在 `RatScene` 播**：`load_tan_texture` 对 `frames.len()!=1` 返回 `Ok(None)`，`load_into`/`scene_from_rat` 只登 priority（占位 0 面积）。因此 `%sb`（Blocked，`pxbtn01b.tan` 7 帧）在 ALBUM/BGM 按钮被锁定时仍不画——需要 `RatScene` 级 tan 帧时间轴（另开任务）。多帧 `.tan` 在 title 的 `load_tan_anim`（光标等）照旧播。
2. **ALBUM BGM 按钮「播放中」状态**：未发现独立贴图切换的证据——196 按钮的常态/焦点/锁定是成品变体贴图；播放/暂停逻辑（BGM 开关）由既有按钮通知驱动，未改。
3. `RatScene` 里 `.tan` 的 `origin` 取帧 0 头（真数据 0）；`is_additive` 取帧头（`pxbtn01` 非加法）。
4. 无真机 GPU 截图（禁起进程）；像素/颜色由离线 PNG dump + 无 GPU `LoadedScene`/plan 测试断言。建议真机复核：进入 ALBUM（`pxscr00`/`cxscr00`）看底栏 BGM 按钮图标是否出现，悬停/锁定是否有粉红/黄色变体。
5. 本次改动未动 `rt-rat-scene` 与 `fmt-image` 代码；`fmt-image` 只改了一行测试注释（docs/172）。
