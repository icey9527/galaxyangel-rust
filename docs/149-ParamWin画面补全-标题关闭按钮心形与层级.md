# 149 · ParamWin 画面补全：标题「鲸之报」/ 关闭按钮 / 心形与粉柱 / 层级 —— 根因是 BASE 子对象没按贴图头 priority 画

> 2026-12-18 · 任务 `fix-paramwin-visuals`（子代理）
> 基线 **HEAD = `a07a4f1`**（= d6772e4 + 台账收口；18:10 release 的代码）
> 写入范围：**只改** `apps/desktop/src/modes/adv/param_win.rs`（+428/−2）与本文件。
> **未改** `modes/adv/mod.rs`（一个字节都没动）、`rat_layer.rs`、`rt-rat-scene`、`rt-gfx`、旧文档、台账；
> 未 commit/push/checkout/stash/add；**未启动任何游戏进程 / 没跑 GPU 截图**（本任务规则）。
> 临时物：`_tmp/fix-paramwin-visuals/`（`dump_tex.py` 只读解 T32/TBM→PNG、`compose.py` 离线参考合成、
> `psscr00_probe.txt`、`before_after_original.png` 对照图、`left_client.png`/`right_640.png` 等）。
> 伪 C：exe = `reverse/ida_pseudo/GA_chs_window.c`；DLL = `reverse/ida_pseudo/Iks2DGrp.c`（行号按本次读到的工作区）。

## 0. 结论速览

1. **根因不是文字层画布遮挡、不是缺资源、不是 `Rat::parse` 丢对象，而是 `RatScene` 按 `.rat`
   对象数组序画 `psscr00.rat` 的 32 个子对象 —— 原版是按子 CGMan 的 priority 红黑树（= 各贴图
   T32/TBM 头 `+0x08` 的 priority）升序画。** `psscr00` 的数组把顶/底暗色遮罩（`pseff03` obj10、
   `pseff05` obj12、`pseff06` obj14..31）排在标题（`pseff02` obj9）、关闭按钮（`psbtn00` obj6）与
   五个面板（`psfbase2..6` obj1..5）**之后**：数组序下这些不透明/写实遮罩把标题、关闭按钮、
   五个角色名条、底排两条「好感度」条……全部盖掉，画面也变暗（用户左图）。
2. **三样缺的东西都在 `psscr00.rat` 里，全是贴图（无字体/文本层/第二个 `.rat`）**：
   - 「鲸之报」= **obj9 `pseff02.t32`（198×26，加法混合，头 priority 0xC008，pt=(220,17)，静止帧 α=0xC8）**；
   - 「关闭」= **obj6 `psbtn00.t32`（140×38，头 priority 0xC111，pt=(251,417)，`buttonID=170`，静止帧 α=255）** ——
     就是 `param_win.rs` 已在用的关闭按钮 170（命中区本来就能点，**只是没画出来**：被 obj12 `pseff05` 盖住）；
   - 心形 + 「好感度」字 + 蓝色空槽：烤在 **`psfbase2..6.t32`（237×216）** 里，左图只露出上三块、下两块被
     `pseff05` 盖住；**粉色柱** = `pspmb%d_%d.t32`（7×6，BAR，头 priority 0xC200 → 运行时 `SetPriority(0x20000)`），
     解码色从 k=0 的 (254,254,254,α230) 渐变到 k=9 的 (254,104,147,α230)（**本身就是粉的，普通 alpha 混合**）。
3. **「粉色填充缺失」在左图那一帧是 BAR 还没开始画，不是层序/遮挡/颜色错误**：左图（640×480 客户区）
   的好感度条像素与 `psfbase*` 的空槽逐像素一致（全蓝 `(6,132,242)…(6,207,255)`，无粉色块）——
   既可能是截图抓在 `Armed` 那一帧（`sub_414090(this,1)` 刚签发 `SetEffect(1)`、α=0；k=9 要 500 ms 才到
   α=255），也可能是那次快照里 `bar_count=0`（镜像记录）。BAR 在 `sprites()` 里排在 BASE 之后（0x20000），
   不被任何东西盖；修复后只要 `n>0`，静止 0.5 s 内就会在蓝槽上出现粉柱（参考合成 §3）。
4. **脸大小 / 位置没有错**：FACE `.rat` 在 tick 23 就是 225×177、stretch=(100,100)、α=255、`pt` 为
   `(15,35)/(206,148)/(15,261)/(398,35)/(398,261)`；按正确的原版截图纵横比（800×625 客户区 = x×1.25、y×1.302）
   对齐后，原版里的脸与我们的 FACE 同一位置同一尺寸（区域平均差 7 左右），"脸小/面板空"是名条+面板框+好感度条
   被 `pseff03/05` 盖掉后的观感；**FACE 的几何没有改**。
5. **修复**（只在 `param_win.rs`，+428/−2 行）：新增 `BaseLayerOrder` / `base_layer_order()` /
   `order_base_sprites()`，`ParamWindow` 加 `base_order` 字段；`ensure_loaded` 为 BASE 读每个对象的贴图头
   priority + 真实宽高建表；`sprites()` 的 BASE 段先拿 `RatScene::sprites()`（数组序）再按 `(priority, 原下标)`
   稳定排序；FACE/BAR 仍在 BASE 之后。`RatScene` / `rt-rat-scene` 的共享路径未改（其它界面照旧），
   读不到头/有非贴图对象/数量对不上时**原样退回数组序**。
6. 测试：`param_win` 过滤 33 passed（原 29 + 新 4）；**全量 `cargo test -p desktop --bin desktop`：1438 passed /
   0 failed / 8 ignored**；`behavior_evidence`：**21 passed / 0 failed**。变异 M1（降序）1 红、M2（拆掉
   `ensure_loaded` 接线）1 红，均已还原。见 §4。

## 1. 左图到底缺什么、为什么（逐项）

### 1.1 用户左图是什么状态

`_tmp/fix-paramwin-visuals/user_shot_paramwin.png`（1470×675，左 = 我方 18:10 release，右 = 原版）。
把左边窗口的客户区裁成 **640×480**（`left_client.png`），按优先级离线重画 `psscr00.rat` 的静止帧
（tick=23；`compose_file.png`，数组序）后与用户左图逐块比对：
- 背景、暗色顶/底六边形、左上青色光斑、面板位置、空好感度槽、**顶中两行像「乱码小字」的青色小点**……
  全部吻合（好感度槽 6×70 区域平均差 6.63，只剩运行时循环对象位置差异）。
- 所以用户左图 = **FACE/BAR 已画、但 BASE 仍是 `.rat` 数组序**的样子。

### 1.2 逐项

| 左图现象 | 是什么对象（`psscr00.rat`） | 为什么没显示 / 为什么错 |
|---|---|---|
| 顶部中央没有「鲸之报」 | **obj9 `pseff02.t32`** 198×26，status `0x1000c02`（**加法混合**），头 priority **0xC008**，pt (220,17)，key t=15..24 α=0xC8、stretch 100×100 | 数组序里 obj9 后面还有 obj10 `pseff03.t32`（640×123，**α≈255 的暗蓝顶板**，priority 0xC002）→ 整块盖掉。原版头 priority 0xC002 < 0xC008，标题后画、在上面。 |
| 底部中央没有「关闭」 | **obj6 `psbtn00.t32`** 140×38，`buttonID=170`，头 priority **0xC111**（全表最大），pt (251,417)，t=22..24 α=FF、stretch 100×100 | 数组序 obj6 之后有 obj7/9/10/11/12/13/14…：obj12 `pseff05.t32`（640×127，α≈255 的暗蓝底板，priority 0xC002，pt (0,353)）把 y353..480 整条盖掉。按钮 170 **一直在**（`click_button_at` 命中区不受绘制次序影响，所以"能点但看不见"）。 |
| 每根柱末端的心形 / 粉柱 | 心形+「好感度」+蓝槽 = `psfbase2..6.t32` 自带；粉柱 = BAR `pspmb%d_%d.t32` 7×6 | 心形：上三块面板（psfbase2/3/5，y135/22/22）没被 pseff03（y0..123）盖 → 左图看得到；下两块（psfbase4/6，y248..464，条在 y=448）的**整个底栏**被 pseff05（y353..480）盖掉 → 左图下两块没有「好感度」条也没有心形。BAR 本身没被盖，左图那一帧**根本没画 BAR**（§0 第 3 条 / §5 第 2 条）。 |
| 五个角色名条都不见 | `psfbase2..6.t32` 顶部的名字板（贴图自带字：「梅尔优/兰花/薄荷/弗特/香草」） | 名条屏幕 y≈24..46 落在 `pseff03`（y0..123）覆盖区；数组序 pseff03 后画。原版 psfbase* 的 priority 0xC100 > 0xC002 → 名条在上面。 |
| 画面被压暗 / 蓝底不亮 | `pseff03/pseff05` 是暗蓝、α≈255 的**压暗板**，加 18 个 `pseff06`（加法）与 `pseff04` 光斑 | 数组序把暗板画在亮面板（psfbase*，0xC100）之后 → 面板全被压暗。原版次序：`psbase` → `pseff04/03/05/06`（压暗+点缀）→ `pseff02` 标题 → `pseff00` 底光 → `psfbase*` 亮面板 → `psbtn00` 按钮；亮点/面板把画面提亮。 |
| 脸看起来更小/面板空 | FACE `.rat`（225×177）+ psfbase 面板（237×216） | 几何本来正确（§1.4）。少了名条、面板内框、好感度条，且暗板盖着，观感变成"脸小、六边形空"。 |
| 顶中两行「乱码小字」 | **不是文字**：`pseff06.t32`（8×3 青色点，加法）的 18 个副本在 loop_tick=23 的位置（x≈294..342,y≈50..74） | 它本来就是星光点；tick 不同位置不同（原版右图同一区域也是这些小点）。 **与文字层无关**。 |

### 1.3 文字层画布有没有盖住参数窗？—— **没有**

- `AdvScene::sprites`（`modes/adv/mod.rs:7380-7428`）非 movie/eyecatch/map 时：`build_sprites()`（内部最后
  push 那张 640×480 的 `text_tex`）→ `push_chapter_card` → **`push_param_win`** → `push_cursor`。参数窗的
  全部 sprite 都在文字画布**之后** push，所以在最上层；`gpu_sprites` 最后一张 `text_tex` 是 ADV 的，不是
  参数窗的，也不是标题/按钮的载体。用户左图顶部两行"小字"经离线合成复现（仅 `pseff06` 18 点即可重现），
  与文字画布无关。
- 「鲸之报」「关闭」「好感度」「梅尔优…」全是**贴图自带字**（`pseff02.t32` / `psbtn00.t32` / `psfbase*.t32`），
  不经过字体栅格化，也不存在 `.t32` 之外的文本资源。`psscr00.rat` 32 个对象里没有 `.prm`/`.tan`/字体对象。
- 参数窗打开时 ADV 整帧冻结（`tick` 早退），文字画布内容不变；即便它不透明也已被 BASE 的 `psbase.tbm`
  （不透明 640×480，α≡255）盖住。

### 1.4 脸的大小/位置：正确，不修

- 5 张 FACE `.rat`（`Psf02_02`…`Psf06_02`）在一份真实 FACE 纹理上探到：fps=60、fade_in=23；唯一对象 key：
  t=0 `stretch=(120,0)`、t=16~18 从 (120,0) 展到 (100,100)、t=18..24 α=FF、t=25 α=00；静止（t=23）
  就是 100%×100%、α=255，`pt` = 贴图头 px/py（`Psf03_02` → (15,35)；`Psf02_02` → (206,148) 等）。
- 左图里 FACE 与这些矩形逐点吻合（模板匹配 `psf03_02` 最佳 (13..15,35) 差 1.0；`psf05_02` 0.03；
  `psf04_02` 0.04；`psf06_02` 0.03）。
- **原版右图的"更大/更往下"是截图比例问题**：右窗口客户区是 **800×625**（x 657..1456，y 33..657；宽高比
  1.25×1.302，原版把 640×480 非等比拉伸到 800×625）。最初按 800×600 等比缩放时，标题看起来 +1px、
  脸 +5..+16px、关闭按钮 +18px；按 **800×625 → 640×480** 重采后全部对齐：标题 (220,18)→(220,17)、
  按钮顶 y≈435→(251,417)、脸区 MAD 从 35~54 降到 6.4~7.1。**FACE 无缩放/偏移错误。**

## 2. 原版证据（为什么子对象必须按贴图头 priority 排）

1. **`CGTexObj::Load`（`sub_620981B0`，DLL 伪 C 22985-23224）把 T32/TBM 头的 priority 写进 GObj 排序主键**：
   ```c
   // 23202-23205（magic T32/TBM 都走到 LABEL_49）
   right = v3->right;
   v3->bottom = v4[2];                 // obj+0x0C = 头第 2 个 dword = T32/TBM 头 +0x08 priority
   v3->right = v4[1] & 0xD02 | right;  // status → flags
   ```
   `v3` 是 GObj（`tagRECT*`），`v3->bottom` 正是 `+0x0C` = `docs/37` §4 的 priority 主键。
   `v4` 是贴图头 `u32[0..7]`：magic, status, **priority**, posX, posY, width, height, parts。
2. **`CGRatObj::Load`（`sub_620942D0`）把子对象开进自己的子 CGMan**：18591-18599
   `CGMan::OpenGObj(*((CGMan **)this + 35), String1, 1)` / `CopyGObj(...)`；`this+140 = +0x8C` 即子 CGMan。
3. **`CGRatObj::Render`（`sub_62094E20`，DLL 伪 C 19128-19141）按子 CGMan 的中序枚举画**：
   ```c
   for ( i = CGMan::EnumGObj(*(CGMan **)(this + 140)); i; i = CGMan::EnumGObj(*(CGMan **)(this + 140)) )
     v3 += (*(int (__thiscall **)(int))(*(_DWORD *)i + 56))(i);   // vtable+56 = 子对象 Render
   ```
   CGMan 是有序红黑树：`(obj+0x0C priority 无符号升序, obj+0x2C 有符号, 指针)`（比较器 `sub_6208BC20`，
   `docs/37` §4.2；中序 = Render 顺序 = 小先画）。所以 **“子对象 priority 恒为 0”是错的**：
   `docs/129` 只查了“DLL 里没有调用 `CGMan::SetPriority`”，但贴图子对象不需要调它 —— `CGTexObj::Load`
   直接写主键（`v3->bottom = v4[2]`）。`docs/129` 里 eyecatch 的按钮面要人工排到插画之后的补丁，很可能
   也是同一个原因（本次**不改**共享层，仅记录）。
4. **`CGMan::SetPriority`（DLL 伪 C 7700-7733）**：erase+insert，`a2[3] = a3`（`obj+0x0C = priority`）。
5. **ParamWin Init（exe 伪 C 15380-15557）**：
   - 15338 `*(this+20) = OpenGObj(cman, BASE, 1)`（`psscr00`，priority 头值 49426 = 0xC212）；
   - 15349 `*(this+24) = OpenGObj(cman, BASE2, 1)`（`psscr01`，49745）；
   - 15480-15488 每角色 `v42 = OpenGObj(cman, FACE, 1)` → **`SetPriority(cman, v42, 0x20000)`**（131072）；
   - 15551-15555 每颗 `v56 = OpenGObj(cman, BAR, 0)` → **`SetPriority(cman, v56, 0x20000)`**；
   - 所以父 CGMan 次序 = 整个 BASE（49426，一次递归画完它的 32 个子对象）→ BASE2（49745）→ FACE ×5 →
     BAR ×n（同 0x20000，先 OpenGObj 的 FACE 在前）。**我们的 `ParamWindow::sprites()` 顺序本来就是对的**
     （BASE→BASE2→FACE→BAR），错的是 BASE 内部没有按子对象 priority 排。
6. **为什么原版里 FACE 画在 BASE 之后、名条/好感度条却还看得见**：FACE 贴图顶边是透明缺口 ——
   `psf03_02.t32` 的 α 在行 0 全 0、行 1..14 只有列 140..166（一缕发饰）不透明，名条区域（贴图行 0..11、
   列 38..140）全透明；面板的「好感度」条在 FACE 矩形**下方**（如流花脸 y35..212、条在 y≈222；
   梅尔优脸 y148..325、条在 y≈335）。所以不需要把 psfbase 放到 FACE 之上（`SetPriority(0x20000)` 也不需要改）。
7. **对照合成（离线）证明 priority 序就是原版画面**：`compose.py` 解码 T32/TBM（`dump_tex.py`：BGRA/RGB/BGR555，
   tile 按 `fmt-image` 规则）、从 `probe_rat.py` 文本采样 tick 23 的 pt/stretch/α、按 α 混合/加法（status&2）叠加。
   按 `(头 priority, 数组下标)` 稳定排序后 640×480 合成 vs 原版右图（800×625→640×480）：
   - 整体平均绝对差 **9.31**（数组序合成 vs 原版：**65.12**）；
   - 区域：脸(psf03) 7.1 / 脸(psf02) 7.0 / 脸(psf05) 6.4 / 关闭按钮 4.0 / 标题 8.1（数组序：106.8/95.4/82.5/57.4/93.5）；
   - 均值 RGB：左图(18:10) (79.9,106.8,128.5) → 修复后合成 (81.5,119.0,145.0)；原版 (84.5,118.5,143.4)。
   - 对照图：`_tmp/fix-paramwin-visuals/before_after_original.png`（BEFORE 用户左图 | EXPECTED AFTER 离线合成 | ORIGINAL 右图）。
   - 五个 `psfbase*(0xC100)` 同 priority：稳定保持数组序（2,3,4,5,6）；把 tie 反转后合成逐像素无差
     （重叠区被 FACE 或相同内容覆盖），所以 tie 取数组序即可（原版 tie 兜底是堆指针序，任何实现都不能保证）。

## 3. 改动（只 `apps/desktop/src/modes/adv/param_win.rs`，+428/−2）

| 位置（改后行号） | 内容 |
|---|---|
| `:559-590` 文档 + `struct BaseLayerOrder` | `priorities: Vec<u32>`（与 `.rat` 对象数组同下标 = 贴图头 priority）、`sizes: rt_rat_scene::TextureTable`（真实宽高，重算 plan 用） |
| `:593-616` `fn base_layer_order(rat, assets) -> Option<BaseLayerOrder>` | 对每个对象 `assets.read_path(name)` → `fmt_image::Header::parse` 取 `priority/width/height`；**任一失败（读不到/非贴图 `.prm`/`.tan`）→ `None`**（调用方退回数组序）；同名贴图只 insert 一次（副本共用） |
| `:619-661` `fn order_base_sprites(rat, effect_tick, loop_tick, &BaseLayerOrder, Vec<SpriteDraw>) -> Vec<SpriteDraw>` | 用 `rt_rat_scene::plan_frame_dual_with_prm(rat, effect_tick, loop_tick, &order.sizes, &PrmTable::new())` 重算 plan → 取 `visible` quad 的 `source_object` → priority；`keys.len() != sprites.len()` ⇒ 原样返回；否则 `idx.sort_by_key(|&i| keys[i])`（稳定，ties 保数组序）→ 重排 |
| `:674` `ParamWindow.base_order: Option<BaseLayerOrder>`；`:692` `new()` 里 `None` | 窗口持有 |
| `:920-929` `ensure_loaded`（`:889`） | BASE 装上后（`base_order.is_none() && scenes[0].is_some()`）调 `base_layer_order(&self.rats[0], assets)`，成功挂 `self.base_order = Some(order)`，失败打日志退回 |
| `:971-998` `sprites()` | 枚举 `self.scenes`：`i==0` 且有 `base_order` ⇒ `out.extend(order_base_sprites(&self.rats[0], scene.effect_tick(), scene.loop_tick(), order, scene.sprites()))`；其它照旧。之后 FACE、BAR 顺序不变 |

**没改**：FACE/BAR 计划、状态机、关闭按钮命中（170）、`adv/mod.rs`（`push_param_win` 已在 `build_sprites` 文字层之后、chapter card 之后、cursor 之前）、`rt-rat-scene`/`rat_layer.rs` 共享数组序（其它界面不在本任务范围）。
只读开销：`base_layer_order` 在装载 BASE 时读 32 个贴图头（不做像素解码）；`order_base_sprites` 每帧重算一次 32 对象 plan（与 `RatScene::sprites()` 内部同一函数，开销同量级，可忽略）。

## 4. 测试（新增 4 条，全部在 `param_win.rs::tests`）

| 测试 | 钉住什么 |
|---|---|
| `real_psscr00_children_follow_texture_header_priority_not_array_order`（:2179） | 真资产真 `psscr00.rat` 推到静止帧（tick 23，断言 `effect_tick==23`、`loop_tick==23`）。头 priority 断言：psbase 0xC000、pseff04 0xC001、pseff03/05 0xC002、pseff06 0xC004、pseff02 0xC008、pseff00 0xC010、psfbase3 0xC100、psbtn00 0xC111。**数组序**下断言 psbtn00 在 pseff05 前、pseff02 在 pseff03 前（复现 bug）；`order_base_sprites` 后 20 个可见 sprite 名字序列**逐个等于** `psbase, pseff04, pseff03, pseff05, pseff06×8, pseff02, pseff00, psfbase2..6, psbtn00`；句柄多重集不变；标题/关闭/五面板都排在 pseff03、pseff05 之后；关闭按钮最后、psbase 最先。 |
| `param_window_sprites_use_priority_ordered_base_then_faces_then_bars`（:2286） | `ParamWindow::sprites()`：BASE 段 == 重排结果（20）；随后是 1 张真 FACE（`Psf03_02.rat` 推到静止帧）的 sprite；最后 10 颗 BAR（句柄 7000..7009，`start_fade_in` 后）；总长 20+1+10；标题在 BASE 段内。 |
| `base_layer_order_is_none_when_a_child_is_not_a_texture_and_mismatch_passes_through`（:2376） | 合成 rat（`psbase.tbm` + 不存在的 `no_such_texture.t32`）→ `base_layer_order` 为 `None`；`priorities` 长度对不上 ⇒ `order_base_sprites` 原样返回数组序。 |
| `ensure_loaded_and_sprites_are_wired_to_the_base_priority_order`（:2420） | 无 GPU 无法跑 `ensure_loaded`（要 `&mut Renderer`）：源码守卫——生产段（切到 `#[cfg(test)]\nmod tests {` 之前）必须含 `self.base_order = Some(order)` 与 `(0, Some(order)) => out.extend(order_base_sprites(`。（第一次写成 `split("#[cfg(test)]")` 会把生产段切在 `#[cfg(test)] pub(crate) fn plan()` 处导致假绿，已修正并在注释里说明。） |

原有 29 条 `param_win` 测试**未删未改**（`sprites_are_ordered_base_base2_faces_then_bars` 用 `for_test`、`base_order=None` ⇒ 仍走原数组序，继续绿）。

### 命令与结果

```
cargo test -p desktop --bin desktop param_win --offline
  -> test result: ok. 33 passed; 0 failed; 0 ignored  (1413 filtered out)
cargo test -p desktop --bin desktop --offline
  -> test result: ok. 1438 passed; 0 failed; 8 ignored; 0 measured
cargo test -p desktop --test behavior_evidence --offline
  -> test result: ok. 21 passed; 0 failed; 0 ignored
```

（改前 `param_win` 过滤 29 条；新增 4 条 → 33。全量：加完前 3 条时跑过一次是 1437，再加第 4 条守卫后 1438；
即基线为 1434 + 新增 4。两条命令都在只改 `param_win.rs` 的同一状态下跑。）

### 变异（均临时改、测完还原，现工作区为还原后）

| 变异 | 改动 | 红 |
|---|---|---|
| **M1** 降序 | `idx.sort_by_key(|&i| keys[i]);` → `std::cmp::Reverse(keys[i])` | `real_psscr00_children_follow_texture_header_priority_not_array_order` 红（`BASE 子对象必须按贴图头 priority 升序…`）；32 passed/1 failed |
| **M2** 拆掉 `ensure_loaded` 接线 | `Some(order) => self.base_order = Some(order),` → `Some(order) => { let _ = order; }` | `ensure_loaded_and_sprites_are_wired_to_the_base_priority_order` 红（`ensure_loaded 必须把 base_layer_order 的结果挂到 ParamWindow::base_order`）；32 passed/1 failed |

（M1 只红测试①，因测试②的期望值也是调 `order_base_sprites` 算的，不是独立 oracle；顺序的独立断言在①里。）

## 5. 未做 / 局限（如实）

1. **没跑 GPU 真机截图**（任务规则：禁止启动任何游戏进程；本环境也只允许无头取证）。"修复后画面"是
   离线参考合成 `compose_prio_faces.png`（与 Rust 改动的排序规则同一套 `(priority, 下标)`，用真贴图/真 keyframe），
   不是 release 二进制的 GPU 回读。**建议 lead 在真机用 `GA_SHOT_DIR` 对 0224 / 9997 的 `\ParamWin` 复验**
   （重点：标题、关闭按钮可点、五条名条/好感度、粉柱）。
2. **BAR 的「粉色填充」在左图那一帧缺席**：左图好感度槽 = psfbase 空槽，没有 BAR 像素。本任务没有改 BAR 的
   时序/加载/颜色（已由既有机台测试钉住：`bars_stay_hidden_entering_then_fade_in_over_50ms_steps_after_armed`、
   真实资产像素解码）。**无法从单张截图区分**是「抓在 Armed 帧 α=0」还是「该存档 `bar_count=0`」；若真机静止
   0.5 s 后仍无粉柱，请查 `start_param_win` 打印的 `N BAR` 与存档记录的 `+16/+20`（w032/w031）。
3. **未改共享层**：`rt-rat-scene::plan_quads_*`/`RatScene::sprites()` 对**所有** `.rat` 仍按数组序。本任务只给
   参数窗 BASE 打补丁（写入范围限制）。`CGTexObj::Load` 把 T32/T32 头 priority 写进 `obj+0x0C` 是普适证据 ⇒
   其它 `.rat`（如 eyecatch 的 `pescrNN.rat`、docs/129 的人工分组）可能同样应按子对象头 priority 排序；
   建议 lead 另开任务在 `rt-rat-scene` 共享层统一修（会影响大量已有截图/测试，风险需单独评审）。
4. tie（同 priority）原版是堆指针序、不稳定；本实现稳定用数组序。`psscr00` 只有同值组 `psfbase2..6`（0xC100）
   与 `pseff06×18`（0xC004，加法可交换）；前者 tie 反转后合成逐像素无差，所以无可见影响。
5. `base_layer_order` 假设 BASE 的每个对象都是 T32/TBM 贴图（当前 32/32 成立）；将来若 `psscr00` 加 `.prm`/`.tan`
   会整体退回数组序（有日志、有测试③）。
6. 用户左图两张"小字"= `pseff06` 星点，属于原版光点（tick 决定位置）；未改。
7. `docs/129` §「子对象 priority 恒为 0」的结论与本次机器码不符（`CGTexObj::Load` 直接写主键）；本任务不改旧文档，
   在此记录供 lead 收口。

## 6. 交付时 `git status -s`（本任务相关；其它条目是并行代理的改动）

```
 M apps/desktop/src/adv_driver.rs                      （其它代理）
 M apps/desktop/src/main.rs                            （其它代理）
 M apps/desktop/src/modes/adv/menu.rs                  （其它代理）
 M apps/desktop/src/modes/adv/mod.rs                   （其它代理；本任务未改，CRLF=0）
 M apps/desktop/src/modes/adv/param_win.rs             （本任务，+428/−2，CRLF=0）
 M apps/desktop/src/modes/adv/progress.rs              （其它代理）
 M apps/desktop/src/modes/adv/rat_layer.rs             （其它代理）
 M apps/desktop/src/modes/adv/rewind_dialog.rs         （其它代理）
 M apps/desktop/src/modes/interactive.rs               （其它代理）
 M apps/desktop/src/modes/map/mod.rs                   （其它代理）
 M apps/desktop/src/modes/title/*                      （其它代理）
 M apps/desktop/tests/input_audit.rs                   （其它代理）
 M crates/rt-gfx/src/{input,window}.rs                 （其它代理）
 M crates/rt-vm/src/vm.rs                              （其它代理）
?? apps/desktop/src/tex_cache.rs                       （其它代理）
?? docs/146,147,148,150,151-…md                        （并行代理）
?? docs/149-ParamWin画面补全-标题关闭按钮心形与层级.md  （本任务）
```
（未 commit/push/add/stash/checkout；未动 `behavior_evidence.rs`/台账。）
