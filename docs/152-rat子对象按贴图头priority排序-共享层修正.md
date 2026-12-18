# 152. `.rat` 子对象按资源头 priority 排序 —— 共享层修正

> 一句话：原版 `CGRatObj::Render` 不是按 `.rat` 对象数组序画子对象，而是按子 `CGMan` 的
> priority 红黑树中序画；子对象的 priority 就是它自己资源头里的值（`.t32/.tbm` → 贴图头
> `+0x08`；`.prm` → 文件头 `+0x08` `aux`）。本移植的共享层（`rt-rat-scene` 的
> `TextureTable`/`PrmTable` + `plan_frame_dual_with_prm`，以及 `RatScene::sprites()`）以前
> 按数组序输出，`docs/149` 为参数窗在 `param_win.rs` 里加过局部 workaround，`docs/129` 为
> eyecatch 加过 `RatScene::sprites_for_eyecatch()` 专用分组。本文把排序**做进共享层**，
> 两个局部 workaround 一并删除；`docs/129` 的「子对象 priority 恒 0 / eyecatch 专用顺序」
> 结论作废（文末有更正段）。
>
> 基线：`HEAD 569ed4a`（未提交工作区改动）。本轮没有 commit / push / checkout / stash / add，
> 没有启动任何游戏进程；临时脚本与日志只在 `_tmp/impl-rat-priority-global/`（未入库）。

---

## 1. 原版证据

### 1.1 `CGRatObj::Render` 遍历的是子 `CGMan` 的树序

`reverse/ida_pseudo/Iks2DGrp.c`：

```c
/* ===== sub_62094E20 ===== */        // CGRatObj::Render，72 B
for ( i = CGMan::EnumGObj(*(CGMan **)(this + 140)); i; i = CGMan::EnumGObj(*(CGMan **)(this + 140)) )
    v3 += (*(int (__thiscall **)(int))(*(_DWORD *)i + 56))(i);      // 虚表 +0x38 = 每个子对象自己的 Render
```

`.c:19138-19139`（`this + 140` = `this + 0x8C`，即 `CGRatObj` 的子 `CGMan` 指针）。
`CGMan::EnumGObj` 按红黑树中序迭代：key = `(obj+0x0C u32 priority, obj+0x2C i32, 对象指针)`
升序（`docs/37` §4.2 的 comparator 取证，`docs/102` §1.2 也引用过）。它不是 `.rat`
对象数组序，也不是 `SetPriority` 没调就 `0`。

### 1.2 子对象 priority = 自己资源头里的值

| 子对象扩展名 | priority 来源 | 伪 C 证据 | 本库对象数 |
|---|---|---|---|
| `.t32` / `.tbm` | 贴图头 `+0x08`（`fmt_image::Header::priority`） | `CGTexObj::Load`（`sub_620981B0`）：`v3->bottom = v4[2]`（`.c:23204`），`v3` = 对象，`bottom` = `CGObj+0x0C`，`v4` = 已载入的贴图头 | 5844 `.t32` + 488 `.tbm` |
| `.prm` | `.prm` 文件头 `+0x08`（`fmt_prm::PrmFile::aux`） | `CPRMObj::Open`（`sub_62091970`）：`this->bottom = *(_DWORD *)(v5 + 8);`（`.c:15950`）。注：PRM ctor `sub_62091640` 先把 `+0x0C` 设成 `0x10000`，随后 `Open` 用文件头覆盖（`docs/98` §3、`docs/102`） | 106 |
| `.tan` | 头 `+0x14`（title loader 已用）——但本层不绘制 | TAN ctor `sub_620999E0` 只调基类 ctor `sub_6208C770`，未显式写 `+0x0C`；其 Load 是否把 `+0x14` 写进 `CGObj+0x0C` **本轮没有再验证** | 2 |

`.tan` 的两个对象在 `pxscr00.rat` 一类场景里，`RatScene` 对 `.tan` 不建贴图句柄（`ids = None`），
不进入 `sprites()`，因此不参与可见顺序；扫描时按头 `+0x14` 估算仅用于统计，**不是**已验证的原版写入路径。

### 1.3 同 priority 的 tie：原版是堆指针序，不可复现

- `obj+0x2C`：基类 ctor `sub_6208BD20` 的 `SetRectEmpty(obj+0x20)` 把 `+0x20..+0x30` 清零；
  普通子对象没有 setter 再写 `+0x2C` ⇒ 恒 `0`。所以第二键不区分任何对象。
- 第三键是堆对象指针 ⇒ 每次运行/每次分配都可能不同，**没有可复现的语义**。
- 本实现约定：**同 priority 用 `.rat` 对象数组下标 `source_object` 稳定升序**代替指针序
  （`quads.sort_by_key(|q| (priority, q.source_object))`，Rust `slice::sort_by_key` 稳定）。
  这不是「原版 tie 的证明」，是文档化的确定性退化；哪些真数据受影响见 §2/§4。
- **未登记 priority**（`TextureTable::insert` 旧填法 / `.prm` 没有 `PrmTable`）与 **priority 真的为 0**
  同等对待 → 主键 `0`；若所有对象都未登记/全 0，就整体退回数组序。

---

## 2. 全库只读扫描（`gadat032` + `gadat042` 的 958 个 `.rat`）

脚本：`_tmp/impl-rat-priority-global/survey.py`（只读容器、只读头；输出 `survey.out`）。

- 958 个 `.rat`，子对象共 **6440**：`.t32` 5844、`.tbm` 488、`.prm` 106、`.tan` 2。
  每个对象都能从资源头取到 priority（无缺失）。
- **330 / 958 个 `.rat` 的「数组序」与「按 (头 priority, 数组下标) 稳定升序」不同** ⇒ 这些场景的
  可见层序会变（是否肉眼可见取决于该对象在该帧的 alpha / 是否被遮挡）。
- **没有任何一个 `.rat` 的全部子对象 priority 为 0**（所以「全 0 退回数组序」只能用合成数据测）。
- 含 `.prm` 的 rat：`pak32` 46 个、`pak42` 46 个。

代表性数据（`array` = `.rat` 对象数组序；`sorted` = 头 priority 升序，同值按数组下标）：

| 场景（文件） | 数组序（节选） | priority 升序 | 可见差异 |
|---|---|---|---|
| 参数窗 BASE `psscr00.rat`（32 对象/13 名） | psbase, psfbase2..6, psbtn00, …, pseff02, pseff03… | psbase 0xC000 → pseff04 0xC001 → pseff03 0xC002 → pseff05 0xC002 → pseff06×8 0xC004 → pseff02 0xC008 → pseff00 0xC010 → psfbase2..6 0xC100 → psbtn00 0xC111 | **变**：暗色遮罩从最后移到标题/面板/关闭按钮之前（`docs/149` 的症状） |
| 标题 `ptscr00.rat`（9 对象） | ptbase 0x8000, pteff03 0x8108, pteff01.prm, ptbtn00..04, pteff02.prm | 0 → 1 → 3,4,5,6,7 → 2 (0x8200) → 8 (0x8201)；即 `[0,1,3,4,5,6,7,2,8]` | 序号变；title 走自己的 `LoadedScene` + `push_scene_sprites`（本就有 priorities 排序），**画面不变** |
| CONFIG `poscr01.rat`（44 对象） | …pobtn34, poeff00.prm, poeff01..08 | `[0,1,2..=34, 36..=43, 35]`：poeff09.prm 0xA000 → pobase 0xA001 → 按钮 0xA110 → poeff01..08 0xA120 → poeff00.prm 0xA150（最后=最上） | 可见对象里 35 的 alpha 常为 0，静止帧次序恰与数组序一致；`poeff00.prm` 若可见时改在最后 |
| CONFIG `poscr04.rat`（46 对象，`poeff09.prm` 头） | 0..34, poeff00.prm, poeff01..08, poeff10/11 | poeff09.prm 0xA000 → pobase → 按钮 → 0xA120 光效 → 0xA148/0xA150 | **变**（静止帧就能看出来，见 §5 真数据测试） |
| eyecatch `pescr01..11.rat`（每份 8 对象）与 `cescr01..11.rat`（各 8） | 5 按钮(0..4) → peline(5) → 插画 peyeNN.tbm(6) → peeff00.prm(7) | peyeNN.tbm **0x7100** → pebtn00..04 / peline **0x7110**（同值按数组序：pebtn01, pebtn00, pebtn02, pebtn03, pebtn04, peline）→ peeff00.prm **0x7120** | **变**：插画不再盖住按钮（`docs/129` 的问题被共享层直接修掉） |
| chapter card `pkscr01.rat`（10 对象） | pkbase00 0x7000 → pkeff00.prm → pkchap01×4 0x7100 → pkttl01×4 0x7100 | pkbase00 → pkchap01×4, pkttl01×4 → pkeff00.prm（**最后**） | 静止帧 `.prm` alpha=0 不出；淡入期黑幕现在位于标题/章节字之上（原版语义） |
| ADV 菜单 `pqscr00.rat` | 本来已是 priority 升序（pqeff00.prm 最低） | 同数组序 | 不变（改由共享规则得到） |
| BASE2 `psscr01.rat` | 仅 1 个 `pseff01.prm`（aux 0xC250） | 同 | 不变 |

> 统计口径：`survey.py` 把 `.rat` 的每个对象按 `pixel_source` 取资源名、读头 priority，
> 再比较「对象数组序」与「(priority, index) 稳定序」的对象下标序列；`priority` 对 `.tan` 用
> 头 `+0x14` 估计（本层不画 `.tan`，对可见顺序无影响，见 §1.2）。

---

## 3. 共享层改动（逐文件）

### 3.1 `crates/rt-rat-scene/src/table.rs`

- `TextureTable` 新字段 `priorities: Vec<Option<u32>>`（`with_capacity` 同步初始化，line 65）。
- `insert(name, w, h)` 行为保持：已有行只更新尺寸、**保留已有 priority**；新行 priority = `None`（未登记）。
- 新增 `insert_with_priority(name, w, h, priority) -> usize`（line 108）：同 `insert` 且写 `Some(priority)`。
- 新增 `priority_of(name) -> Option<u32>`（line 115）、`priority(index) -> Option<u32>`（line 120）。
- 新单测 `priority_is_optional_and_travels_with_the_name`（line 230）：`insert` → None；带 priority 插入后
  再 `insert` 同名只改尺寸不改 priority；名字大小写不敏感（表内部 key 同 `insert`）。

### 3.2 `crates/rt-rat-scene/src/plan.rs`

- `PrmTable` 新字段 `priorities: BTreeMap<String, u32>`（line 221）。`insert(name, prm)` 成功后自动记
  `prm.aux`（`.prm` 文件头 `+0x08`）；新增 `insert_priority`（line 251）与 `priority_of`（line 256）。
  `insert_quad`（测试/几何直填）不设 priority。
- `plan_frame_dual_with_prm`（line 516）末尾新增（line 536-544）：

  ```rust
  quads.sort_by_key(|q| {
      let name = &names[q.texture];
      let priority = if q.solid.is_some() {      // .prm 实色图元
          prms.priority_of(name)
      } else {
          textures.priority_of(name)
      };
      (priority.unwrap_or(0), q.source_object)
  });
  ```

  函数文档重写：原版子 CGMan 树序、`.t32/.tbm` 与 `.prm` 的 priority 来源、tie 用 `source_object`
  代替不可复现的 `(+0x2C=0, 指针)`、未登记按 0。`plan_frame_with_prm`（line 580）与
  `plan_frame_dual_with_prm` 同一条路径。
- **闭包形态 `plan_quads_dual_with_prm`（line 317）仍输出数组序**（它拿不到 `TextureTable`/`PrmTable`），
  文档已注明；测试用它当「旧数组序」的对照/指纹。
- `lib.rs` 模块文档「它明确不做的事」删掉顺序不负责的话；「已知未实现/未验证」表「绘制顺序」一行改为
  [A] 并写证据；`ScenePlan.quads` 文档写排序规则。

### 3.3 `apps/desktop/src/modes/adv/rat_layer.rs`（`RatScene` 实际在这里）

- `load_texture`（line 690）返回类型末尾加 `u32 priority`（`img.priority`）。
- `RatLayer::load_into`（line 1628）：`Ok(Some((w,h,id,add,_origin,prio)))` → `tex_table.insert_with_priority(...)`。
- `scene_from_rat`（line 2076）：
  - 贴图分支 `table.insert_with_priority(name, w, h, prio)`；
  - `let (prm, prm_priorities) = collect_prms(...)`；`Ok(None)`（非贴图）分支若 `prm_priorities` 有该名字
    → `insert_with_priority(name, 0, 0, aux)`；否则 plain `insert`（`.tan`/未知 → None）；
  - 变体贴图（`%sf` 等）仍 plain `insert`（不是独立子对象，不参与排序主键，只换贴图句柄/尺寸）。
- `RatScene::sprites()`（line 1079）与私有 `sprites_with_source()`（line 1090）文档重写：绘制顺序 =
  共享 plan 的头 priority 升序；tie = 数组序；`sprites_for_eyecatch()` **整块删除**。
- 测试夹具 `scene_for_test`（line 3233）也改用 `insert_with_priority`（与生产同形；仍无 `PrmTable`，
  `.prm` 只是不可见占位）。
- 新真数据测试 `real_rats_follow_resource_header_priority_and_ties_keep_array_order`（line 3965）：见 §5。

### 3.4 `apps/desktop/src/modes/adv/param_win.rs`

- **删除** `docs/149` 的本地 workaround：`BaseLayerOrder` 结构、`base_layer_order()`、`order_base_sprites()`、
  `ParamWindow.base_order` 字段、`new()` 里的 `base_order: None`、`ensure_loaded()` 的
  `if self.base_order.is_none() …` 装配块。
- `ParamWindow::sprites()`（line 884）：BASE/BASE2 都直接 `out.extend(scene.sprites())`
  （`RatScene::sprites()` 已按头 priority 排序）。FACE/BAR 的 `SetPriority(0x20000)` 外层顺序不变。
- `tests::real_texture_table`（line 1271）改 `insert_with_priority(name, h.width, h.height, h.priority)`
  （`.prm/.tan` 仍 `insert(name,0,0)`）；4 条 `docs/149` 测试改写/改名（见 §5），数量不降。
- 注意：`param_win.rs` 同时被 `docs/154`（BAR 解码 LRU）代理改过 `load_bar`/`decode_bar_in`，两边改动共存，
  互不覆盖；`param_win` 过滤测试 34 通过（原 33 = 原 29+4；另一代理新增 1 条 BAR 缓存测试）。

### 3.5 `apps/desktop/src/modes/adv/eyecatch_scene.rs`

- `EyecatchScene::sprites()`（line 583）改为 `self.scene.as_ref().map(RatScene::sprites)`；doc 重写：
  pescr 的 0x7100 / 0x7110 / 0x7120 分层来自资源头，旧 `sprites_for_eyecatch` 分组已删；
  与旧分组唯一差别是 `peline`(0x7110) 与按钮同值，按数组序排在 5 按钮之后而不是之前
  （不重叠：peline y=423..424、x=460..613；按钮 y=276..420 与 426..462 ⇒ 像素无差别）。
- `real_texture_table`（line 728）与 `real_table` 辅助改 `insert_with_priority`。
- `real_pescr_buttons_load_and_are_painted_above_the_illustration_at_rest`（line 1420）按新次序更新断言
  （保留原断言强度：7 枚、第 0 枚插画、按钮 1..=5、peline 第 6、`raw == eye.sprites()` 同序、
  每个按钮中心可命中）。

### 3.6 `apps/desktop/src/modes/adv/menu.rs`

- `load_texture`（line 1279）返回第 5 项 `img.priority`；`load_menu`（line 1111）用
  `insert_with_priority` 登记（变体仍 plain `insert`）。
- 测试夹具 `scene_without_gpu`（line 1517）按生产同形登记贴图 priority 与 `.prm` aux
  （原 `tests::menu_enter_exit_animation_and_pqeff00_mask_alpha` 的 `plan0.quads[0]` 依赖 pqeff00.prm
  为最低 priority 0xF000；夹具旧填法让它变 0 而失败，改夹具后通过；生产路径不受该失败影响）。
- `pqscr00.rat` 本已升序 ⇒ 画面不变，只是改由共享规则得到。

### 3.7 没有改 / 没接的路径

- **`modes/title/*` 未改**：标题的 `LoadedScene`/`push_scene_sprites` 本来就用自带的
  `priorities` 表排序（`docs/102`），`ptscr00` 已是原版序；本轮共享层改动不影响其画面（title 测试全绿）。
  共享 `RatScene` 对 `ptscr00` 在 t=0/静止帧的次序见 §2 表。
- **`modes/minimal.rs` 的 `RatStage`**（旧 `--minimal` 辅助舞台）仍用 plain `insert` → 未登记 priority → 数组序；
  未在本轮写入范围内接通（见 §6）。
- **`modes/adv/rewind_dialog.rs` 未改**：它有自己的 `priorities` 表并在 `sprites()` 里按
  `(优先级, 提交序号)` 重排；其 `TextureTable` 仍是 plain `insert`（贴图未登记 priority，`plan_frame_with_prm`
  里只有 `.prm` 的 aux 生效），但最终绘制由它自己的排序决定 ⇒ 行为不变（全量测试绿）。同理
  `title::cursor_layer`/`title::anim` 等自建表的路径不受影响。
- 老的 `modes/{menu,param,gameover,chaptertitle,eyecatch}.rs` 不用 `plan_frame`，无关。
- `docs/129` 的三处旧结论在文末追加了更正；`docs/149` 未改正文（其 workaround 已被本文取代，见其
  「§2 局部修复」在本文 §3.4 的删除说明）。

---

## 4. 影响面

- **画面会变的场景**（按 §2 扫描 330 个 `.rat` 中肉眼相关的）：参数窗 BASE（`docs/149` 已描述：遮罩不再
  盖住标题/按钮/面板/角色名条/好感度条）；eyecatch（`pescrNN/cescrNN`：插画不再盖住 5 个按钮，`docs/129`）；
  chapter card（`pk*`：黑幕 `.prm` 0x7200 移到章节字/标题之后=最上，淡入期语义正确）；album/config
  等 `px*`/`po*`（光效/遮罩按头 priority 归位）；`pbp*` 等对战/头像族（`0x1500 < 0x1505 < …` 层序修正）。
- **eyecatch 结论更正（替代 `docs/129` §2/§4/§5/§7）**：`docs/129` 的「子对象 priority 恒 0 / 只有堆指针序 /
  因此需要 eyecatch 专用分组」不成立；见 §1 与扫描。`docs/129` 当时对症状的观察（按钮被插画盖住）与
  「按 priority 应让插画先画」的结论在效果上是对的，但依据的 priority 来源错了；现在由共享层按真实头
  priority 得到同一结果，专用分组与 `sprites_for_eyecatch()` 已无存在理由并被删除。
- **不变**：参数窗 FACE/BAR 相对 BASE 的外层次序；`RatScene` 外层（`.rat` 自身在父 CGMan 中的 priority，
  `rat.priority`/`RatLayer` 五档分层）不动；`title`；`pqscr00`。
- **risk / 边界**：同值 tie 用数组序而非指针序，个别重叠且同 priority 的对象（如 `psscr00` 的 5 个
  psfbase 0xC100、18 个 pseff06 0xC004；eyecatch 的 5 按钮+peline 0x7110；`ptscr00` 按钮组）可能出现与原版
  不同的相对次序；`docs/149` 已用真图合成对照过 psfbase 重叠区任何 tie 序像素一致，epsc 按钮/peline 不重叠，
  pteff06 是加法光点（可交换）。其余同值组未逐个做像素级核对。

---

## 5. 测试

### 5.1 `cargo test -p rt-rat-scene --offline` → **79 unit + 14 real_data + 3 doc-tests 全绿**

- `table.rs`：`priority_is_optional_and_travels_with_the_name`（新）。
- `plan_tests.rs`（新/改）：
  - `quads_sort_by_registered_texture_header_priority_ascending`（新）
  - `equal_priority_uses_object_array_order_as_the_documented_tie_fallback`（新，含全 0/未登记）
  - `prm_file_header_priority_joins_the_same_sort_as_textures`（新，含 `insert_quad` 无 priority 按 0）
  - `closure_based_plan_quads_stays_in_object_array_order`（新：闭包形态不排序）
  - `prm_draws_below_a_panel_with_higher_header_priority`（改自 `prm_quad_keeps_its_object_list_position`：
    back.prm 0xE000 / panel 0xE001 / front.prm 0xE002）
  - `prm_additive_bit_reaches_the_quad`（改：图元 priority 不再是 0 而是 prm aux）
- `tests/real_data.rs`：
  - `ptscr00_quads_follow_resource_header_priority`（改名并改断言：带 prm 表时 order
    `[0,1,3,4,5,6,7,2,8]`，并钉住各头 priority 值；`plan.textures` 仍是 `collect_textures` 的数组序）
  - `ptscr00_table_without_priorities_still_falls_back_to_object_array_order`（新：旧 `insert` 填法不登记
    priority ⇒ `priority_of == None` ⇒ `plan_frame` 给出 `(0..9)` 数组序）
  - `ptscr00_prm_objects_stay_listed_but_invisible`（保留 `plan_frame` 无 prm 表路径：obj2/obj8 按 0 排最前，不可见）
  - `plan_frame_and_plan_quads_agree_on_real_data`（改：按 `(priority, source_object)` 重排后与 plan_frame 比较，
    再按 source_object 归位逐字段相等）
  - `poscr01_config_black_backplate_is_obj0`（改：最终 order `[0,1,2..=34,36..=43,35]`，last==35=poeff00.prm 最上）

### 5.2 `cargo test -p desktop --bin desktop --offline` → **1461 passed; 0 failed; 8 ignored**

（基线 1438 passed / 8 ignored；差值来自本代理与并行代理新增/改写的测试。完整日志
`_tmp/impl-rat-priority-global/full-test-3.log`。）

- `modes::adv::rat_layer` **46 passed / 1 ignored**（含新真数据测试
  `real_rats_follow_resource_header_priority_and_ties_keep_array_order`：`pescr01.rat`、`cescr01.rat`、
  `poscr04.rat` 的 `RatScene::sprites()` 次序逐项等于「从原始字节读头 priority + 闭包 plan 可见集合稳定排序」
  的独立期望，且与数组序不同；不经过 `TextureTable/PrmTable::priority_of`）。
- `modes::adv::param_win` 过滤 **34 passed**（原 33 条 + 另一代理 `docs/154` 新增的
  `real_bar_decode_hits_tex_cache_and_keeps_origin_size`）。其中 `docs/149` 的 4 条：
  - `real_psscr00_children_follow_texture_header_priority_not_array_order`（改）：用真 `psscr00` 对共享
    `scene.sprites()` 断言 20 个可见 sprite 的 priority 升序序列（`psbase…psbtn00`）；用闭包
    `plan_quads_dual_with_prm` 复现旧数组序指纹（关闭按钮/标题在遮罩之前）。
  - `param_window_sprites_use_priority_ordered_base_then_faces_then_bars`（改）：去掉
    `base_order`/`order_base_sprites` 调用，`ordered_base` 直接取 `base_scene.sprites()`；FACE + 10 BAR 顺序断言保留。
  - `shared_priority_sort_falls_back_to_array_order_when_headers_have_no_priority`（新名，取代
    `base_layer_order_is_none_…`）：合成 3 贴图数组序 = priority 降序（psbtn00 0xC111 > pseff02 0xC008 >
    psbase 0xC000），(a) 未登记 priority → `[1000,1001,1002]` 数组序；(b) 头 priority 全 0 → 数组序；
    (c) 真实头 priority → `[1002,1001,1000]`。
  - `param_window_sprites_delegate_to_shared_rat_scene_without_a_local_reorder`（新名，取代
    `ensure_loaded_and_sprites_are_wired_to_the_base_priority_order`）：生产段（`include_str!` 切到 `mod tests` 前）
    不含 `base_order`/`order_base_sprites`/`BaseLayerOrder`，且含 `out.extend(scene.sprites());`。
- `modes::adv::eyecatch_scene` **25 passed**；`modes::adv::menu::tests` **37 passed**。
- `cargo test -p desktop --test behavior_evidence --offline` → **21 passed; 0 failed**（只跑不改台账；日志
  `_tmp/impl-rat-priority-global/behavior-evidence.log`）。

> 备注：并行代理同时修改 `adv/{bg,face,mod,place,portrait,ui_buttons}.rs`、`map/*`、`title/state.rs`、
> `tex_cache.rs`、`fmt-image/*` 等；全量测试跑的是这些工作区改动 + 本改动的合集。某次用私有
> `CARGO_TARGET_DIR` 的试验因 `target/test_tmp` 的 ACL/并发冲突出现 60+ 条 title/save 类 `PermissionDenied`
> 失败（与本改动无关；共享 target 下全绿），该次结果不采用。

### 5.3 变异验证（在 `crates/rt-rat-scene/src/plan.rs` 的 `sort_by_key` 键上手工改，跑完已逐字节还原）

| 变异 | 结果 |
|---|---|
| **M1**：`(priority.unwrap_or(0), q.source_object)` → `(0u32, q.source_object)`（= 数组序） | `cargo test -p rt-rat-scene --offline` **红**：`plan_tests` 3 条（`quads_sort_by_registered…`、`equal_priority_uses…`、`prm_file_header_priority_joins…`）失败 |
| **M2**：→ `(!priority.unwrap_or(0), q.source_object)`（= 降序） | `--no-fail-fast` **红**：`--lib` 5 条失败；`--test real_data` 5 条失败（`ptscr00_quads_follow_resource_header_priority`、`ptscr00_prm_objects_stay_listed_but_invisible`、`poscr01_config_black_backplate_is_obj0`、`plan_frame_and_plan_quads_agree_on_real_data`、`every_prm_object_yields_a_solid_quad_and_nothing_else_does`）；doc-tests 3 通过 |
| 还原 | `plan.rs` 与备份 `_tmp/impl-rat-priority-global/plan.rs.bak` **逐字节相等**；随后 `cargo test -p rt-rat-scene --offline` 79+14+3 全绿 |

（另：desktop 侧若把 `scene_from_rat` 的 `insert_with_priority` 改回 `insert`，真数据测试
`real_rats_follow_resource_header_priority…` / `real_psscr00_…` / `real_pescr_…` 会因 priority 缺失退回数组序而红；
本轮未单独跑这条 desktop 变异，只实跑了上面的共享层 M1/M2。）

---

## 6. 未做 / 局限

- **`modes/minimal.rs` 的 `RatStage` 未接**：它自己的 `decode_texture` 仍返回 `(w,h,add,surface)`、表用
  plain `insert`，所以旧 `--minimal` 辅助舞台仍是数组序。它是 CLI 辅助路径，不属游戏主路径（主路径
  `adv` 已全部改完）；`decode_texture`/`RatStage` 的改动超出本代理写范围且牵涉该模块自带的测试，本轮未做。
- **`.tan` 子对象**：本层不绘制（`ids=None`），其 `CGObj+0x0C` 的原版写入路径未继续验证；仅 2 个对象。
- **同值 tie**：按数组序代替原版堆指针序（不可复现）；只在 `docs/149` 做过 psfbase 重叠区的真图合成对照，
  其他同值组未逐一像素核对。
- **没有真机运行 / GPU 截图**：铁律禁止启动游戏进程；本环境无 `Renderer`。所有真数据验证都是
  `scene_like_gpu_without_upload`（假句柄、真表/真 prm）的 `sprites()` 列表层面，`renderer.upload`
  未在测试中走。`docs/149`/`docs/129` 记录的真机截图是这轮改动前的基线现象。
- `docs/129` 只在文末追加更正，未改其正文（保留历史；正文里的旧「priority 恒为 0 / 堆指针序 / 特例分组」
  结论以本文 §1 与文末更正为准）。`docs/149` 同理未改正文。
- title 的 `LoadedScene` 自带排序路径未收敛到共享层（它本来就对，不属本轮改动范围）。

---

## 7. 本轮改动的文件（`git status -s` 的相关子集；完整列表见交付消息）

```
 M apps/desktop/src/modes/adv/eyecatch_scene.rs
 M apps/desktop/src/modes/adv/menu.rs
 M apps/desktop/src/modes/adv/param_win.rs      （与 docs/154 代理的改动共存）
 M apps/desktop/src/modes/adv/rat_layer.rs
 M crates/rt-rat-scene/src/lib.rs
 M crates/rt-rat-scene/src/plan.rs
 M crates/rt-rat-scene/src/plan_tests.rs
 M crates/rt-rat-scene/src/table.rs
 M crates/rt-rat-scene/tests/real_data.rs       （共享层测试，受影响的真数据断言更新）
?? docs/152-rat子对象按贴图头priority排序-共享层修正.md
 M docs/129-eyecatch按钮真机不可见-根因与修复.md   （文末追加更正）
```
