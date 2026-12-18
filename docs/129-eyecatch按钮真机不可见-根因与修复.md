# 129 · eyecatch 过场按钮真机不可见 —— 根因与修复

> 日期：2026-12-17　任务：`fix-eyecatch-buttons-visible`
> 基线：HEAD = `1629b84`（`1330 passed / 7 ignored`；`behavior_evidence` 21 passed）
> 写入：`apps/desktop/src/modes/adv/rat_layer.rs`、`apps/desktop/src/modes/adv/eyecatch_scene.rs`、本文档
> 未改：`title/*`、`behavior_evidence.rs`、`adv/mod.rs`、`crates/rt-rat-scene/*`、`fmt-*`
> 未 commit / 未 push / **未启动任何游戏进程**

---

## 0. 结论先行（一句话根因）

**`pescrNN.rat` 的对象数组把 5 个按钮面（obj0..4）排在全屏插画（obj6 `peyeNN.tbm`）之前；本移植的 `RatScene::sprites()`
按 `.rat` 文件的对象数组顺序产出 `SpriteDraw`，GPU 按列表顺序画 ⇒ 最后画的 640×480 插画把 5 个按钮整块盖住。
命中测试 (`click_button_at`) 走的是 plan 的几何、不看绘制顺序 ⇒ 「能点，但看不见」。**

不是 `load_texture` 失败、不是 `ids` 为 `None`、不是 `collect_textures` 丢名字、不是 `.prm` 遮罩、不是 `suppressed`、
不是 `build_sprites` 的 priority 分段（docs/128）、不是贴图 GC —— 逐条排除见 §3。

修复：eyecatch 不再用文件对象序，改走 `RatScene::sprites_for_eyecatch()`（插画底图最先 → 其余非按钮贴图 →
按钮面 → `.prm` 最后），只作用于 eyecatch。

---

## 1. 用户现象与数据对照

- 用户 2026-12-17 02:54 反馈「界面能点，但是按钮呢？？？」，642×519 截图（`_tmp/fix-title-buttons-visible/user_shot.png`）
  已确认是第 1 章 eyecatch 的 `peye01.tbm`（docs/127 §1、§5）。是**我们的** `windowed_game` 窗口（标题栏
  「Galaxy Angel」），场景是 `\Exit(5)` → `EyecatchScene`。
- `pescr01.rat` 真数据（`python tools/probe_rat.py --name pescr01.rat`）：`fps=60 frame=170 fade_in=102 fade_out=145
  priority=28961`，8 个对象 **按记录顺序**：

  | obj | 名字 | state | buttonID | 关键帧（静止帧 tick = fade_in = 102） |
  |---:|---|---:|---:|---|
  | 0 | `pebtn01.t32` | 0x3002 | 104 | t=101: alpha FF stretch 100 @ (452,276)，t=108 alpha 0 |
  | 1 | `pebtn00.t32` | 0x3002 | 105 | t=105: FF，t=113: 0，@ (452,312) |
  | 2 | `pebtn02.t32` | 0x3002 | 106 | t=107: FF，t=118: 0，@ (452,348) |
  | 3 | `pebtn03.t32` | 0x3002 | 107 | t=109: FF，t=123: 0，@ (452,384) |
  | 4 | `pebtn04.t32` | 0x3002 | 108 | t=111: FF，t=128: 0，@ (452,426) |
  | 5 | `peline.t32` | 0x3000 | -1 | 153×1 @ (460,423)；t=95 alpha 0 → t=103 FF（插值：t=102 → **alpha 223**） |
  | 6 | `peye01.tbm` | 0x3000 | -1 | **640×480 @ (0,0)**，全程 alpha FF |
  | 7 | `peeff00.prm` | 0x3010 | -1 | t=0 FF → t=10 0 → t=123 0 → t=144 FF（静止帧 tick 102 = **alpha 0**，不提交） |

  `pescr02..11` 结构相同（插画换成 `peye02..11.tbm`）。按钮贴图 172×36，x=452，y=276/312/348/384/426。

---

## 2. 真 GPU 路径逐段核对（不用 GPU 也能核的都核了）

生产路径：`AdvScene::sprites`（`adv/mod.rs:7013-7028`，`self.eyecatch.is_some()` 分支）→
`Eye.ensure_loaded(assets, renderer)`（`eyecatch_scene.rs:448`）→ `rat_layer::scene_from_rat`（`rat_layer.rs:1803`）
→ `EyecatchScene::sprites()` → `RatScene::sprites*()`。

### 2.1 `collect_textures(&rat)`：8 个名字、5 个按钮都在

`rt_rat_scene::collect_textures`（`crates/rt-rat-scene/src/text.rs:88`）按「对象数组序、`lMaster` 解析后的像素来源名、
去重保首次出现顺序」收集。`pescr01.rat` 的 `lMaster` 全是 -1、8 个名字互不相同 ⇒ 实测
（新测试 `real_pescr_buttons_load_and_are_painted_above_the_illustration_at_rest` 的断言，10 章全过）：

```
["pebtn01.t32", "pebtn00.t32", "pebtn02.t32", "pebtn03.t32", "pebtn04.t32",
 "peline.t32",  "peyeNN.tbm",  "peeff00.prm"]          ← 下标 0..7
```

注意 `pebtn01`（读档 104）在 `pebtn00`（存档 105）之前 —— 与 `.rat` 记录序一致，没被去重/排序/大小写吃掉。
`SceneQuad::texture` 就是这个下标。

### 2.2 `load_texture`：5 个按钮都会走 `Ok(Some(..))`（读 + 头 + 解码无 GPU 实测通过）

`rat_layer::load_texture`（`rat_layer.rs:681`）只有三条路：非贴图扩展名（`NON_TEXTURE_EXTENSIONS = ["prm","tan"]`）→
`Ok(None)`；`assets.read_path(name)` 失败 / `Header::parse` / `Surface::decode` 失败 → `Err`（会 eprintln
`    {name}: {why}`）；否则 `Ok(Some((w, h, renderer.upload(&surface), header.is_additive())))`。
新测试对真实 `assets.read_path(name)` 做了与 `load_texture` 完全相同的前三步：

- `assets.read_path("pebtn*.t32")` 成功；
- `fmt_image::Header::parse` → 172×36、`is_additive() == false`；
- `fmt_image::Surface::decode` → 172×36、RGBA 字节数 `172*36*4`、**alpha 非零像素 > 一半**（实测 ~5.3k/6192）。

⇒ 真实路径里 `load_texture` 对 5 个按钮返回 `Ok(Some)`，`table` 有 172×36，`ids[0..5] = Some(id)`，
`additive[0..5] = false`。剩下的最后一步只有 `renderer.upload(&surface)`（本任务无 GPU 不可测），它是统一入口、
同一份 `Surface`，背景 `peyeNN.tbm`（921660 字节 TBM，同一函数上传）能显示 ⇒ 上传不是差异点。

### 2.3 `scene_from_rat`：prm 表有 `peeff00.prm`，但静止帧它是 alpha 0

`scene_from_rat`（`rat_layer.rs:1803-1840`）先 `collect_prms(assets, &names)` 再循环 `load_texture`，最后
`RatScene::new(rat, table, ids, additive, priority, entry)` + `scene.set_prm(prm)`。
新测试用 `crate::modes::collect_prms` 实测：`PrmTable` 有 1 条 `peeff00.prm`。但 `plan_frame_dual_with_prm` 在
tick 102 对 obj7 产出 `alpha = 0` ⇒ `visible == false`，不提交 solid。**`.prm` 不是遮住按钮的原因**；
另外 `state=0x3010` 的 obj7 也没有任何「按 effect 阶段」闸门（plan.rs §.prm 注释）。

### 2.4 静止帧 `RatScene::sprites()` 的实测列表（修复前 = 根因指纹）

把真 `pescr01.rat` 用「除 `renderer.upload` 外与生产同形」的夹具（§4.3）跑到静止帧（`effect_tick == fade_in == 102`，
`is_frozen()`），**修复前**的 `RatScene::sprites()`（= `EyecatchScene::sprites()` 旧实现）输出 7 枚，顺序：

| # | texture | 位置/尺寸 | alpha | 是什么 |
|---:|---|---|---:|---|
| 0 | `TextureId(1000)` | (452,276) 172×36 | 255 | obj0 `pebtn01.t32`（104 读档） |
| 1 | `TextureId(1001)` | (452,312) 172×36 | 255 | obj1 `pebtn00.t32`（105 存档） |
| 2 | `TextureId(1002)` | (452,348) 172×36 | 255 | obj2 `pebtn02.t32`（106 设置） |
| 3 | `TextureId(1003)` | (452,384) 172×36 | 255 | obj3 `pebtn03.t32`（107 回标题） |
| 4 | `TextureId(1004)` | (452,426) 172×36 | 255 | obj4 `pebtn04.t32`（108 继续） |
| 5 | `TextureId(1005)` | (460,423) 153×1 | 223 | obj5 `peline.t32` |
| 6 | `TextureId(1006)` | **(0,0) 640×480** | 255 | **obj6 `peye01.tbm` 全屏插画（最后才画！）** |

GPU 按列表顺序画 ⇒ 第 6 枚 640×480 不透明插画把前 6 枚整个盖掉；自绘鼠标指针在 `AdvScene::sprites` 末尾
`push_cursor` 才压上去（`adv/mod.rs:7047-7049`），所以**指针可见**。这与用户截图逐项吻合：插画 + 指针可见、
5 个按钮 0 像素、点按钮位置能命中（`click_button_at` → `plan_frame_dual_with_prm` 的几何，与 `sprites()` 的
列表顺序无关；并且传的是真实 `table` 的 172×36，不是 `ids`）。

### 2.4b 全库扫描：只有 eyecatch 这一族是「按钮在前、全屏插画在后」

`_tmp/fix-eyecatch-buttons-visible/scan_order.py`（`probe_rat.iter_rat_payloads` 扫 gadat032/042 的全部 `.rat`，列出
含按钮对象的文件的对象序）：

- **`pescr01..11` / `cescr01..11`（gadat032/042 各 11 个）**：`obj0..4 = 按钮(0x3002, button 104..108)`，
  `obj5 = peline.t32`，`obj6 = peyeNN/ceyeNN.tbm`（全屏插画），`obj7 = peeff00.prm` —— **唯一**把按钮排在
  非 `.prm` 全屏贴图之前的一族。
- 标题 `ptscr00.rat`(gadat032) / `ctscr00`：`obj0 ptbase.tbm`(底图) → `obj1 pteff03` → `obj2 pteff01.prm` →
  `obj3..7 ptbtn00..04` → `obj8 pteff02.prm`（底图在前、按钮在后、`.prm` 压在最后，文件序本来就能显示按钮）。
- 暂停菜单 `pqscr00.rat`：`obj0 pqeff00.prm`（黑遮罩）→ `obj1 pqbase.t32` → `obj2..6 pqbtn00..04`（文件序正常）。
- 存读档 `pfscr00 / pfscr10`、设置 `poscr/p…`、鉴赏 `pxscr…`：按钮后面还有 `pfwin / pfeff*.tbm / pttl*` 等特效/文字对象，
  它们的文件序是既有约定，本轮不动（只给 eyecatch 换顺序）。

⇒ 修复只作用于 eyecatch 的 `RatScene::sprites_for_eyecatch()`，别的 `.rat` 界面零改动。
### 2.5 为什么上一轮无 GPU 测试全绿

- `EyecatchScene::for_test_with_table` → `rat_layer::scene_with_table_without_gpu`（`rat_layer.rs:1884`）把
  `ids = vec![None; n]`、`prm` 为空表。`RatScene::sprites()` 对贴图四边形是
  `let Some(Some(id)) = self.ids.get(quad.texture) else { continue; }`（`rat_layer.rs:959`）⇒ **`eye.sprites()` 恒为空**
  （`real_route_and_pescrNN_…` 里只断言了 `eye1.sprites().is_empty()`）。
- `real_buttons_come_from_the_rat_quads_and_hit_test_matches`（`eyecatch_scene.rs:1154`）与
  `real_route_and_pescrNN_…` 断言「静止帧 5 个按钮可见」用的是 **`plan_frame_dual_with_prm(...).visible_quads()`**
  —— plan 层可见四边形确实含 5 个按钮（alpha FF、172×36、位置正确），**但从没检查 `RatScene::sprites()` /
  `EyecatchScene::sprites()` 的实际绘制列表与顺序**。plan 可见 ≠ 最后画在屏幕上可见。

---

## 3. 逐条排除（任务书怀疑点）

| # | 怀疑点 | 实证结论 |
|---:|---|---|
| 1 | `collect_textures` 是否收齐 5 个 `pebtn*.t32` | 收齐，8 个名字（§2.1），无去重/大小写问题 |
| 2 | `load_texture` 对 172×36 t32 返回什么 | 读/头/解码无 GPU 实测全过（§2.2）⇒ 真实路径 `Ok(Some)`；不会走 `Err` 日志行 |
| 3 | `RatScene::new` 的 `ids`：真上传 `Some` vs 替身 `None` | 是测试替身的差异：替身全 `None` 让 `sprites()` 直接跳过每个贴图四边形 → 空列表，测不出任何东西。**生产路径 `ids[0..6] = Some(..)`**（除 prm/tan），不是按钮缺失的原因 |
| 4 | `AdvScene::sprites` / `build_sprites` 的 eyecatch 分支过滤 | `adv/mod.rs:7013-7028`：`self.eyecatch.is_some()` 时直接 `ensure_loaded` + `eye.sprites()` 并**跳过 `build_sprites`**；不经过 docs/128 的 `sprites_in_priority_range` 分段。无过滤。指针由外层 `push_cursor` 追加 |
| 5 | `suppressed` / `peeff00.prm` 遮罩 | `suppressed` 只在 106 点击后到下一 tick 为真；静止帧 false。`peeff00.prm` 在 tick 102 alpha=0、不提交（§2.3）；t=144 才全黑（那是淡出终点，按钮早已 0） |
| 6 | 窗口被遮挡 | 不考虑（用户其余画面正常） |
| 7 | `flush_gc` / `drain_textures` 误回收 | eyecatch 的 `RatScene` 由 `EyecatchScene.scene` 独占，`AdvScene::sprites` 只在 `eyecatch_gc` 回收（播完 `retire_eyecatch` 后才进），在屏期间 `drain_textures` 不被调。且用户说 aa4f07f 之前就看不见 |
| — | 贴图层序 / priority | **真根因**：见 §0/§2.4 |

---

## 4. 原版应然 + 修复

### 4.1 原版怎么画一个 `CGRatObj` 的子对象（反证「文件数组序」）

- `CGRatObj::Load`（`sub_620942D0`，Iks2DGrp.c:18452 起）：非按钮对象 `CGMan::OpenGObj(*((CGMan**)this+35), name, 1)`
  （`this+140 = +0x8C` 子 `CGMan`）；按钮对象（`buttonID != -1`）走 `sub_62092710`（`AddButton`），把 base / `%sf` / `%sl` /
  `%sb` 用 `CGMan::OpenGObj(*(CGMan**)(btnmgr+20), …)` 打开——而 `CGRatObj` 构造函数（`sub_62093F80` 末尾）调
  `sub_62092680(btnmgr, this+140 的 CGMan, this)` 把 `btnmgr+20` 绑成**同一个子 `CGMan`** ⇒ 按钮和插画是同一个
  子 `CGMan` 的兄弟，不存在「按钮单独后画」的机制。
- `CGRatObj::Render` = 虚表槽 14（`sub_62094E20`）：`CGMan::EnumGObj(*(CGMan**)(this+140))` 按**子 `CGMan` 的树序**
  逐个调子对象 Render。树序 = `(priority, +0x2C, 指针)` 升序（比较器 `sub_6208BC20`，docs/37 §4.2）。
- 这些子对象由 `CGMan::OpenGObj` → `OpenGObjFromCMem` → `SetGObjToList` 插入；基类构造 `sub_6208BD20` 把 `+0x0C`
  清 0；全 `Iks2DGrp.c` 里 `CGMan::SetPriority(` 只出现定义本身，`CGRatObj::Load` / `AddButton` / `ApplyVisual` 都没调它
  ⇒ **子对象 priority 恒为 0，原版同层顺序退化为堆指针序**（docs/37 D1）。`.rat` 对象数组序不是原版的绘制键；
  本移植拿不到指针序，`RatScene::sprites()` 用文件对象序兜底 —— 在 `pescrNN.rat` 上正好把插画排在最后。
- `state = 0x3002` 不是「不绘制」标志（docs/35 §5.3 的旧推断来自 `probe_rat.py` 在 **t=11** 出图：那时 5 个按钮关键帧
  alpha 本来就是 0；docs/126 §1.6 已指出）。`AddButton` 存的是 `a3 & 0x7000 | 0x11`（低位 `0x2` 被掩掉）；
  `sub_620950C0`（按槽位取关键帧、更新 GObj）只读 `state & 0x08` 选 loop_tick；构造函数/加载/Render 均不读 `0x2`。
  0x3002 的按钮在 `pfscr00` 存读档、`pxscr00` 鉴赏等界面同样出现并正常工作。
- 原版在 `fade_in` 稳态时调 `sub_62092F60(btnmgr, 1)` 解禁按钮（`sub_62094A10` 尾部），按钮可悬停（`%sf`、
  `OnMouseMove` → `SetMouseFocus`）、可点（`0x48AB` + 按下音效）⇒ 它们是压在插画上的菜单面，不该被插画盖住。
  用户视角与原版设计一致：**应该看得见这 5 枚按钮**。

### 4.2 改动

| 文件 | 位置（改后行号） | 内容 |
|---|---|---|
| `apps/desktop/src/modes/adv/rat_layer.rs` | 917-976 | `RatScene::sprites()` 拆出私有 `sprites_with_source() -> Vec<(usize /*source_object*/, SpriteDraw)>`（plan→SpriteDraw 换算只此一份）；`sprites()` = 去掉下标（**行为不变**，其它 .rat 界面零影响） |
| 同上 | 978-1043 | 新增 `pub(crate) fn sprites_for_eyecatch(&self) -> Vec<SpriteDraw>`：把 `sprites_with_source()` 的结果稳定分成 4 组后输出 —— ①**全屏不透明贴图**（`size >= 640×480` 且 `alpha == 255`，即插画底图）最先；②其余非按钮贴图（`peline` 等）按文件序；③**按钮面**（`objects[source].button_id >= 0`）按文件序；④`.prm` 实色图元最后。doc 注释写明原版子 `CGMan`/指针序证据与「只给 eyecatch 用」 |
| `apps/desktop/src/modes/adv/eyecatch_scene.rs` | 475-483 | `EyecatchScene::sprites()` 改调 `RatScene::sprites_for_eyecatch`（原来 `RatScene::sprites`）；doc 注释说明为什么不用文件序 |
| `apps/desktop/src/modes/adv/rat_layer.rs` | 1988-2034 | `#[cfg(test)] pub(crate) fn scene_like_gpu_without_upload(rat, table, prm, entry) -> RatScene`：按 `scene_from_rat` 的形状装场景，只跳过 `renderer.upload` —— 名字按 `collect_textures` 下标、表用真尺寸、`.prm`/`.tan` 槽 `None`、其余槽 `Some(TextureId(1000+i))`、`set_prm(真实 PrmTable)` |
| `apps/desktop/src/modes/adv/eyecatch_scene.rs` | 1213-1365 | 新回归测试 `real_pescr_buttons_load_and_are_painted_above_the_illustration_at_rest`（见 §5） |

修复后，同一夹具在静止帧的 `EyecatchScene::sprites()`（10 章实测）：

```
[0] TextureId(1006) (0,0)     640×480 alpha 255  ← 插画先画
[1] TextureId(1005) (460,423) 153×1   alpha 223  ← peline
[2] TextureId(1000) (452,276) 172×36  alpha 255  ← btn104
[3] TextureId(1001) (452,312) 172×36  alpha 255  ← btn105
[4] TextureId(1002) (452,348) 172×36  alpha 255  ← btn106
[5] TextureId(1003) (452,384) 172×36  alpha 255  ← btn107
[6] TextureId(1004) (452,426) 172×36  alpha 255  ← btn108（最后画 = 最上）
```

淡出段（108 → `SetEffect(2)`）对象 7 `peeff00.prm` 在 t=123..144 渐亮成全黑，按本顺序它仍在最上（`.prm` 组），
而 5 个按钮关键帧 t=108..128 已逐个 alpha→0，peline 153×1 在按钮之上但在黑场之下 —— 与文件序的差别仅在
「插画从最后挪到最前（按钮/线不再被盖）」，其余相对顺序与 `.prm` 压顶都保持。

---

## 5. 回归测试（新增 1 条，真数据 10 章）

`eyecatch_scene::tests::real_pescr_buttons_load_and_are_painted_above_the_illustration_at_rest`
（`eyecatch_scene.rs:1228`，循环 `chapter = 1..=10`，每章都做）：

1. `collect_textures(&rat)` 长度 8，前 5 名逐一等于 `pebtn01/pebtn00/pebtn02/pebtn03/pebtn04.t32`，第 6 `peline.t32`，
   第 7 以 `.tbm` 结尾，第 8 `peeff00.prm`。
2. 对 5 个按钮名逐个 `assets.read_path` → `fmt_image::Header::parse`（172×36、非 additive）→
   `fmt_image::Surface::decode`（172×36、`172*36*4` 字节、alpha 非零像素 > 一半）——即 `load_texture` 除
   `renderer.upload` 外的全部步骤。
3. `collect_prms` 真表 `len == 1` 且 `get("peeff00.prm").is_some()`。
4. 用 `scene_like_gpu_without_upload(rat, real_texture_table, prm, entry)` 装 `EyecatchScene`，tick 到 `is_at_rest()`：
   `effect_tick() == fade_in`；`eye.sprites().len() == 7`；`[0]` = `TextureId(1006)`（= `1000 + names 里 .tbm 的下标`）
   at (0,0) 640×480 alpha 255 非 solid；`[1]` = `TextureId(1005)` (460,423) 153×1 peline（alpha 0<..<255）；
   `[2..6]` = `TextureId(1000..1004)` x=452 y=276/312/348/384/426 172×36 alpha 255 非加色非 solid；
   并且每一枚按钮的下标都 > 插画的下标。每条失败消息带完整 `desc` 列表便于定位。
5. 根因指纹：同一场景的**通用** `RatScene::sprites()` 仍输出 7 枚，但 `raw[..5]` 全是 172×36 按钮、`raw[6]` 才是
   `TextureId(1006)` 的 640×480 插画 ⇒ 文件对象序会把插画排在最后盖住按钮（修复前的 `EyecatchScene::sprites()`
   就是它）。
6. 命中不受绘制顺序影响：静止帧对 5 个按钮中心（`real_button_center`，由真 table + plan 算出）逐个
   `click_button_at` → `Some(104..108)`。

既有测试全部保留：`eyecatch_scene` 模块 16 passed（原 15 + 新 1）、`rat_layer` 模块 40 passed；
docs/127 的标题测试与 docs/126 的 eyecatch 行为测试未动。

---

## 6. 变异验证（实做、已还原）

**变异 A**：把 `eyecatch_scene.rs:481` 的 `RatScene::sprites_for_eyecatch` 改回 `RatScene::sprites`
（= 修复前的文件对象序），其余不动：

```
test modes::adv::eyecatch_scene::tests::real_pescr_buttons_load_and_are_painted_above_the_illustration_at_rest ... FAILED
thread '…' panicked at apps\desktop\src\modes\adv\eyecatch_scene.rs:1315:13:
assertion `left == right` failed: pescr01.rat：第一枚必须是插画 [
  left: TextureId(1000)
 right: TextureId(1006)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1337 filtered out
```

还原：`eyecatch_scene.rs:481` 回 `.map(RatScene::sprites_for_eyecatch)`（全文件搜 `MUTATION-TEST` 计数 0），
重跑本测试 → `1 passed`；随后全量见 §7。

---

## 7. 测试结果（最后一次全量，2026-12-17 04:33–04:42 +09:00）

跑前 `Get-Process | Where-Object { $_.ProcessName -match '^desktop' } | Stop-Process -Force`（无残留）。

- `cargo test --offline -p desktop --bin desktop` →
  `test result: ok. 1331 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 76.37s`
  （基线 1330 passed + 本任务新增 1 条；0 failed）
- `cargo test --offline -p desktop --test behavior_evidence` →
  `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 71.13s`
- `cargo test --offline -p desktop --bin desktop modes::adv::eyecatch_scene::` → `16 passed; 0 failed`
- `cargo test --offline -p desktop --bin desktop modes::adv::rat_layer::` → `40 passed; 0 failed`

日志：`_tmp/fix-eyecatch-buttons-visible/full_test.out`、`behavior_evidence.out`（gitignore）。

### `git status -s`（收尾）

```
 M apps/desktop/src/modes/adv/eyecatch_scene.rs
 M apps/desktop/src/modes/adv/rat_layer.rs
?? docs/129-eyecatch按钮真机不可见-根因与修复.md
```

（临时脚本/日志只在 `_tmp/fix-eyecatch-buttons-visible/`，未入库；`adv/mod.rs`、`title/*`、`behavior_evidence.rs`、
`crates/*` 均未改。）

---

## 8. 没做到 / 边界

- **没有真机运行、没有 GPU 截图对照**（铁律：不许启动任何游戏进程；本环境也无 `Renderer`）。验证是「真
  `pescr01..10.rat` + 真 `Assets` 读/头/解码 + 与生产同形的 `table`/`ids`（非 None）/`PrmTable`」下的
  `EyecatchScene::sprites()` 列表顺序与字段，不是屏幕像素。`renderer.upload` 那一步仍是唯一未在测试里走的部分。
- **原版同层顺序的真相是指针序**：本修复没有（也无法）复刻堆指针序；eyecatch 的顺序是本文档写明的确定性规则
  （插画底图最先 → 其它非按钮贴图 → 按钮面 → `.prm`），依据是「按钮管理器在 `fade_in` 解禁、可悬停可点、
  `state` 低位不控制绘制」+ 用户与原版「按钮应可见」的预期。其它 `.rat` 界面（标题 / 暂停菜单 / 存读档 / 鉴赏…）
  仍走 `RatScene::sprites()` 的文件序，**本轮没有改动**；`ptscr00` 等按文件序排的是「底图在前、按钮在后」，
  不受本问题影响（docs/127 标题相关测试保留、未触碰 `title/`）。
- `state = 0x3002` 的 bit `0x2` 在 `Iks2DGrp.dll` 里没找到读取点（`AddButton` 掩掉、`sub_620950C0` 只读 `0x08`）；
  它的原始语义（如果有）未进一步追到 exe 以外。docs/35 §5.3「3002 = 不绘制」的旧结论应视为被 docs/126 §1.6 与
  本文推翻（`docs/35` 不在本任务写入范围，未改）。
- 未改 `crates/rt-rat-scene` / `fmt-*`：根因在 `adv/rat_layer` 的绘制顺序选择，plan 层「文件序输出」是文档化的
  现状，改动它会影响所有 `.rat` 界面。

---

## 9. 更正（`docs/152`，后续取证）—— 本文的 priority 结论作废

> 追加更正，不改正文（保留当时的判断过程）。以 `docs/152-rat子对象按贴图头priority排序-共享层修正.md` 为准。

1. **「子对象 priority 恒为 0」不成立。** 原版子对象的 priority 就是自己资源头里的值：
   `.t32/.tbm` 取贴图头 `+0x08`（`CGTexObj::Load` `sub_620981B0`：`v3->bottom = v4[2]`，伪 C `.c:23204`）；
   `.prm` 取文件头 `+0x08`（`CPRMObj::Open` `sub_62091970`：`this->bottom = *(_DWORD *)(v5 + 8)`，`.c:15950`）。
   原版 `CGRatObj::Render`（`sub_62094E20`，`.c:19138-19139`）按子 `CGMan` 的 priority 红黑树中序画
   （`docs/37` §4.2 comparator）。
2. **eyecatch 真实头值**（`pescr01..11.rat` / `cescr01..11.rat`，8 对象）：插画 `peyeNN.tbm` = **0x7100**；
   5 个按钮 `pebtnNN.t32` + `peline.t32` = **0x7110**；`peeff00.prm` = **0x7120**。所以原版本来的层序就是
   「插画最先 → 按钮/分隔线在其上 → `.prm` 最后」——**不需要 eyecatch 专用分组**；当年「按钮不可见」的根因是
   共享层按 `.rat` 数组序（按钮 obj0..4 在插画 obj6 之前）画，不是原版规则如此。
3. **`RatScene::sprites_for_eyecatch()` 的专用分组已删除**（`docs/152` §3.3/§3.5）：共享层
   `TextureTable`/`PrmTable` 登记资源头 priority 后，`plan_frame_dual_with_prm` 按
   `(priority, source_object)` 稳定升序排序，`RatScene::sprites()` 与 `EyecatchScene::sprites()` 同序。
   与旧分组唯一差别：`peline`(0x7110) 与 5 按钮同值，原版同值 tie 是堆指针序不可复现，本实现按数组序
   把它排在按钮**之后**（旧分组在之前）；两者矩形不重叠（peline y=423..424、x=460..613；按钮 y=276..420
   或 426..462），像素无差别。
4. **其它界面不「仍走文件序」**：全库 958 个 `.rat` 中 330 个的数组序与头 priority 序不同，已由共享层统一
   修正（参数窗 BASE、chapter card、CONFIG、album 等）；title 本来就有自己的 priorities 排序、不变；
   `param_win.rs` 里 `docs/149` 的本地 `order_base_sprites`/`BaseLayerOrder` workaround 也已删除。
5. 本文 §8 的「未改 `crates/rt-rat-scene` / `fmt-*`」只描述当时那轮修复；`docs/152` 那轮已改
   `crates/rt-rat-scene` 的 `table.rs`/`plan.rs`/`lib.rs` 及其测试，并改了 `adv/rat_layer.rs`、
   `adv/eyecatch_scene.rs`、`adv/param_win.rs`、`adv/menu.rs`。
