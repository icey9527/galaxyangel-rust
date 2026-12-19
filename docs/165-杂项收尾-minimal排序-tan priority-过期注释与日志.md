# 165 · 杂项收尾：minimal 舞台 priority、`.tan` 头 priority、Rgb565 默认选项与过期注释/日志

> 基线：**HEAD = `45c645b`**（干净）；基线 `cargo test -p desktop --bin desktop` **1487 passed / 8 ignored**；
> `behavior_evidence` 21 passed；`input_audit` 11 passed。
> 写作用域：`apps/desktop/src/modes/minimal.rs`、`modes/adv/{bg,place}.rs`、`modes/adv/rat_layer.rs`（仅 `.tan` priority 相关）、
> `adv_driver.rs`（`exit_n_meaning` 日志文案 + 其测试）、`docs/{133,104,109,09,107}-*.md`（文末追加更正）、`docs/165-*.md`。
> **未启动任何游戏进程**；未 commit / push / checkout / stash / add；`.rs` 全部 LF。
> 临时脚本 / 日志 / 备份：`_tmp/impl-minor-residuals/`（`tan_scan.py/.out`、`test_*.log`、`mutation_*.log` 等，不入库）。
> 并行代理同时修改 `rat_layer.rs`、`adv_driver.rs`、`adv/mod.rs`、`tex_cache.rs`、`map/*`、`title/state.rs` 等；
> 本文只记录本代理的 hunk，行号是写入时读数（并行改动会让行号漂移，以符号名为准）。

## 0. 一句话结论

1. **`--minimal` 的 `RatStage` 已改成按贴图头 priority 排序**（补齐 docs/152 §6 的未做项）：`decode_texture`
   透出 `fmt_image::Header::priority`，`RatStage::load_with_assets` 改用 `TextureTable::insert_with_priority`；
   `plan_frame_with_prm` / `plan_frame` 的共享排序直接生效。新增 3 条测试（真 `psscr00.rat` + 真头 priority + 源码护栏）。
2. **`.tan` 的 priority 写入路径已确认**：原版 `CGTanObj::Load`（`sub_62099DE0`）**确实**把 TAN 头 `+0x14`
   写进 `CGObj+0x0C`（机器码 `mov ecx,[edi+14h]; mov [ebx+0Ch],ecx`），且 `.tan` 在原版**是可见绘制的**
   （`CGTanObj::Render` = vtable+0x38 = `sub_6209A4C0` 委托当前帧 `this[50]` 的 Render）。全库仅 2 个：
   `pxscr00.rat` 的 `pxbtn01.tan`、`cxscr00.rat` 的 `cxbtn01.tan`（均为 buttonID 196 的 ALBUM BGM 播放/暂停按钮，
   priority `0xA130`、1 帧 49×33 @(253,426)）。已在 `rat_layer.rs` 两处加载点（`RatLayer::load_into` 与
   `scene_from_rat`）直接按原版头布局读 TAN 头 `+0x14` 的 dword 登记进 `TextureTable`；共享 `rt-rat-scene` **无需改代码**
   （`plan_frame_dual_with_prm` 对非 solid quad 本来就查 `textures.priority_of(name)`）。本移植仍不画 `.tan` 帧
   （`ids=None`，可见输出暂不变），但 `plan.quads` 的排序键/次序已与原版一致。
3. **`adv/bg.rs`、`adv/place.rs` 去掉显式 `Rgb555`**：改传 `DecodeOptions::default()`（docs/155 起 = 原版
   `D3DFMT_R5G6B5`），删除 `decode_bg_options()` / `decode_place_options()`；`tex_cache` 键因选项=默认而不带
   `#tbm16=` 后缀，与默认调用方共享同一缓存项。bg/place/tex_cache 定向测试全绿（`bg` 8、`place` 11、`tex_cache` 18）。
4. **`adv_driver.rs::exit_n_meaning` 日志文案按现状改正**并更新 `exit_observability_tests` 两条测试：
   `\Exit(1)`→map 已实现、`\Exit(4)`→回标题已实现、`\Exit(5)`→eyecatch 已实现、`\Exit(3)`/超范围=default ADV 已实现；
   `\Exit(2)` 写明 **SLG 未实现、仍按 ADV 跳 `w101` 下一章**。
5. **文档过期点**：`docs/133`（3 处 `sprites_for_eyecatch()`）、`docs/104`、`docs/109`、`docs/09`、`docs/107`
   均在**文末追加更正段**（正文历史原样保留）。`docs/107` 含 NUL/控制字节，`edit` 工具识别为 binary，改用 Python
   按字节追加 UTF-8（前缀字节未动）。

---

## 1. `modes/minimal.rs` — `RatStage` 按贴图头 priority 排序

### 1.1 原版依据（docs/152 已取证）

- `CGRatObj::Render`（`sub_62094E20`）按子 `CGMan` 红黑树中序（`(obj+0x0C priority, obj+0x2C, 指针)` 升序）画子对象；
- `.t32/.tbm` 的 `obj+0x0C` 来自贴图头 `+0x08`（`CGTexObj::Load` `sub_620981B0`），`.prm` 来自文件头 `+0x08` `aux`
  （`CPRMObj::Open` `sub_62091970`）；`docs/152` §1.2。
- 共享层 `plan_frame_dual_with_prm` 已按 `(textures.priority_of(name).unwrap_or(0), source_object)` 稳定排序；
  `RatStage` 之前用 plain `insert(name, w, h)` 不登记 priority → `plan` 视为 0 → 数组序（docs/152 §3.7/§6 未做项）。

### 1.2 改动

- `decode_texture`（`apps/desktop/src/modes/minimal.rs:477`）：返回类型由 `(u32,u32,bool,Surface)` 改为
  `(u32,u32,bool,u32,Surface)`，第 4 项 = `header.priority`（`fmt_image::Header::parse` 已解析，直接透出）。
- `RatStage::load_with_assets`（`:209`）：贴图分支 `table.insert_with_priority(name, w, h, prio)`；
  非贴图/读取失败分支保持 plain `insert(name, 0, 0)`（未登记→0）。`.prm` 的 priority 由
  `crate::modes::collect_prms` 里的 `PrmTable::insert` 自动登记 `aux`，与旧行为一致（docs/152 §3.2）。
- 注释更新：`load_with_assets` 的贴图/非贴图两分支、`decode_texture` 文档都写明 priority 来源与登记方式。

### 1.3 测试（新增 `modes::minimal::tests`，3 条）

| 测试 | 钉住的判据 |
|---|---|
| `decode_texture_reports_real_header_priority` | 真 `psbase.tbm` / `pseff04.tbm` / `psbtn00.t32`：`decode_texture` 返回的 priority == `Header::priority` == 0xC000 / 0xC001 / 0xC111；尺寸/像素仍来自同一张图 |
| `real_psscr00_stage_sprites_follow_texture_header_priority` | 真 `psscr00.rat`（32 对象→13 个不同贴图名）：按生产同形拼表（`decode_texture`→`insert_with_priority`）→ `RatStage::for_test` → 推进到 `tick==fade_in==23` → `sprites()` 次序 == 独立从原始字节读 `header.priority`、闭包 `plan_quads_dual_with_prm`（数组序）取可见集合后按 `(priority, source_object)` 稳定排序的期望；20 个可见 sprite，且与数组序不同 |
| `production_stage_registers_texture_header_priority` | 源码护栏：`mod tests` 之前的生产段必须含 `table.insert_with_priority(name, w, h, prio);`、不得含旧 `table.insert(name, w, h);`、`decode_texture` 必须透出 `header.priority` |

结果见 §5。`--minimal` 五个模式（`menu`/`gameover`/`eyecatch`/`chaptertitle`/`param`）的既有测试用
`RatStage::for_test` 手工拼表（未登记 priority⇒0），行为不变；全量测试全绿（§5）。

---

## 2. `.tan` 的 `CGObj+0x0C` priority

### 2.1 原版证据（伪 C + 机器码，本轮补证）

| 步骤 | 位置 | 结论 |
|---|---|---|
| 1. magic 分派 | `CGMan::OpenGObjFromCMem` `0x62088C50`，伪 C `.c:7417-7444` | `v7 = *(CMem payload)`；`v7 == 541999444`（= `0x204E4154`，即 `"TAN "` little-endian）→ `sub_620999E0`（分配 `0xDC` 字节） |
| 2. 构造 | `sub_620999E0`，伪 C `.c:24385-24398` | 调基类 `sub_6208C770`，`*(this)=&off_6210C7F0`（vtable）。ctor 未显式写 `+0x0C`（旧疑问来源） |
| 3. Load 槽 | `off_6210C7F0`（asm `.rdata` 241238 起）：slot 0=6208E910, +4=62099A60, +8=6208D0B0, **+0x0C=62099DE0** | `OpenGObjFromCMem` 的 `(*(v8+12))(v8,a3,a2)` 调的就是 `sub_62099DE0`（`CGTanObj::Load`） |
| 4. **写 priority** | `sub_62099DE0`，伪 C `.c:24734`：`*((_DWORD *)this + 3) = v20[5];`；`v20` = `v71` = `*(CMem+12)` 即 TAN 头载荷 | `this+0x0C = TAN 头 +0x14`。asm（`sub_62099DE0` 内）逐字：`mov ecx,[edi+14h]` / `mov [ebx+0Ch],ecx`（edi=头载荷，ebx=this） |
| 5. 同步写坐标 | 伪 C `.c:24729-24730`：`*((_DWORD *)this + 12) = v20[6]; *((_DWORD *)this + 13) = v20[7];` | this+0x30/0x34 = TAN 头 `+0x18/+0x1C`（posX/posY）；本轮未改坐标（从 rat 关键帧走），仅记录 |
| 6. 可见性 | `off_6210C7F0` slot +0x38（第 14 项）= `sub_6209A4C0`（伪 C `.c:24968-24978`） | `CGTanObj::Render`：flags 允许时 `return (*(v2+56))(v2)`，`v2 = this[50]` = 当前帧对象（Load `.c:24727-24728` 设 `this[50] = frames[currentSeq]`，每个帧是内嵌 `T32 ` 贴图对象 `sub_62097FD0`）。**所以 `.tan` 不是不可见；原版会画它的当前帧**（之前 docs/152 把它当「本层不绘制」只是我们移植的现状） |

> 说明：`sub_6209A4F0`（vtable +0x34）是 3 字节 `return 0`，不是 Render；`+0x38` 的 `sub_6209A4C0` 才是委托
> 当前帧 Render 的槽。`CGTanObj::Load` 的优先写入是直接对 `this+3` 的 dword 写，不依赖基类 ctor 是否为 0。

### 2.2 真数据（全库 958 个 `.rat` 只读扫描，`_tmp/impl-minor-residuals/tan_scan.py/.out`）

- 子对象扩展名计数（docs/152 同口径）：`.t32` 5844、`.tbm` 488、`.prm` 106、**`.tan` 2**。
- 2 个 `.tan` 对象：

| `.rat` 条目 | hash | `.rat` 头 priority | 对象 index | 资源名 | buttonID | state | TAN magic/flags | seq/frame | 头 priority | pos | W×H |
|---|---|---:|---:|---|---:|---|---|---|---:|---|---|
| `pxscr00.rat` | `0x056BE8B3` | `0xA201` | 3 | `pxbtn01.tan` | 196 | 12291 | `TAN ` / `0x01020D00` | 1 / 1 | **`0xA130`** | (253,426) | 49×33 |
| `cxscr00.rat` | `0xF8141288` | `0xA201` | 3 | `cxbtn01.tan` | 196 | 12291 | `TAN ` / `0x00021D00` | 1 / 1 | **`0xA130`** | (253,426) | 49×33 |

- 两个名字由 `probe_rat.filehash` 反查：`pxscr00.rat → 0x056BE8B3`、`cxscr00.rat → 0xF8141288`（对应 `pxbase.tbm`/
  `cxbase.tbm` 为首对象的 ALBUM BGM 场景；按钮 196 是 BGM 播放/暂停，技能文档 §4 记 `pxbtn01b.tan` 为其 `%sb` 变体）。
- 同 rat 兄弟按钮 `pxbtn00.t32`(0xC3) / `pxbtn02.t32`(0xC5) … 的 priority 需按各自贴图头（本轮测试用
  `raw_header_priority` 逐名读原始字节）。

### 2.3 我方改动（仅 `apps/desktop/src/modes/adv/rat_layer.rs`，最小 hunk）

- 新增 `fn tan_header_priority(assets: &Assets, name: &str) -> Option<u32>`（写入时 `:750` 附近／收尾读数 `:807`）：
  仅对 `.tan` 读容器字节；校验 `bytes.len() >= 0x28 && &bytes[0..4] == b"TAN "` 后直接返回
  `u32::from_le_bytes(bytes[0x14..0x18])`；非 `.tan`/读不到/头不合法 → `None`。
  **不能改用 `fmt_tan::Tan::parse().priority`**：它是动画解析器，对 `frameCount <= 1` 返回
  `TanError::NotAnAnimation { frames: n_fr }`（`crates/fmt-tan/src/lib.rs:119-124`），而真数据这 2 个
  `.tan` 的 `frameCount` 都 = 1（单帧 `.tan`，原版仍是 `CGTanObj`，Load 照样写 `+0x0C`、Render 照样画那帧）。
  这是本轮实跑测试撞出来并写进 helper 文档/测试的坑。
  文档写明原版写入路径、真数据与「仍不画帧、仅登记排序键」的边界。
- `RatLayer::load_into`（收尾读数 `:1780`）的 `Ok(None) | Err(_)` 分支：`match tan_header_priority(assets, tex_name)`
  → `Some(prio)` 用 `tex_table.insert_with_priority(tex_name, 0, 0, prio)`；`None` 保持 plain `insert`。
- `scene_from_rat`（收尾读数 `:2262-2272`）的 `Ok(None)` 分支：先 `prm_priorities`（`.prm` 的 aux），否则
  `tan_header_priority` → `table.insert_with_priority(name, 0, 0, prio)`，否则 plain `insert`。
- `RatScene::sprites()` 的上方文档（`:1133-1137`）把「`.tan` 未登记 priority（按 0）」改成「TAN 头 `+0x14` 登记后
  仍 `ids=None` 不进入 sprites，但 plan 四边形排序与原版一致」；测试夹具 `raw_header_priority` 的 `"tan" => None`
  改为 `"tan" => tan_header_priority(assets, name)`（收尾读数 `:4306`；与生产同一个头读取函数）。
- **`crates/rt-rat-scene` 没有改动**：`TextureTable::insert_with_priority` / `priority_of` 与
  `plan_frame_dual_with_prm` 的排序逻辑已存在（docs/152 §3.1/§3.2）。`.tan` 的 priority 来源就是调用方把
  TAN 头 `+0x14` 读出的 dword 经 `insert_with_priority` 写进 `TextureTable`；`.prm` 继续走
  `PrmTable::insert` 的 aux。
- `modes/title/*` 未改：其 loader 早已用 `tan.priority`（`title/load.rs:339` `tan_prio.unwrap_or(header.priority)`），
  本轮确认与 rat_layer 现在的做法同源一致。
- `minimal.rs` 的 `.tan` 仍按占位处理（minimal 的 5 个场景没有 `.tan`，文档已注明；本轮未给它加 tan 头解析）。

### 2.4 影响面 / 边界

- 当前 `RatScene` 对 `.tan` 仍 `ids=None`、表登记 `(0,0)` → `plan` 把它标 `visible=false`、不进入 `sprites()`、不进入
  `build_click_targets`（只取 `visible_quads()`）→ **本轮不改变任何可见输出/点击命中**。
- 改动的是 `plan.quads` 的全部 quad 次序与 `TextureTable::priority_of(tan)`：原先 `None`→排序主键 0（可能排最前），
  现在 `0xA130`（位于它真实应在的层序）。将来若给 `.tan` 接通帧渲染，排序已经正确、不需要再改共享层。
- 原始 `.tan` 帧绘制（`pxbtn01.tan` 的呼吸模糊/7 帧动画，及 `pxbtn01b.tan` 等 `%sb/%sf` tan 变体）仍是未接项：
  本任务只做 priority 路径，不改 `.tan` 绘制。`title` 自己的 `tan_anims` 不受影响。

### 2.5 测试（新增 2 条在 `modes::adv::rat_layer::tests`）

| 测试 | 钉住的判据 |
|---|---|
| `real_tan_children_register_tan_header_priority_and_plan_order` | 真 `pxscr00.rat`/`cxscr00.rat`：原始字节 magic `TAN `、`+0x0C` frameCount==1、`+0x14` == `0xA130`；`fmt_tan::Tan::parse` 对这两个单帧文件必须返回 `Err(NotAnAnimation { frames: 1 })`；`tan_header_priority` 同值；非 `.tan`/缺失返回 None；tan 是对象数组 index 3、buttonID 196；按生产同形拼表后 `table.priority_of(tan)==Some(0xA130)`；`plan_frame_dual_with_prm` 的全部 quad 次序 == 独立从原始头 priority 稳定排序的期望，tan quad 的 key == `(0xA130, 3)`；对照旧 plain `insert`（priority None→0）排列不同（测得出修复）；`sprites().len() == plan.visible_quads().count()`（`.tan` 仍不画） |
| `production_rat_loaders_register_tan_header_priority` | 源码护栏：生产段（`mod tests` 前）`tan_header_priority(assets, ` 恰 2 次调用（`load_into` + `scene_from_rat`）、helper 体必须校验 `TAN ` magic 并含 `Some(u32::from_le_bytes(bytes[0x14..0x18].try_into().ok()?))`、两处登记都必须出现 `insert_with_priority` |

结果见 §5。

---

## 3. `adv/bg.rs` / `adv/place.rs`：Rgb555 → `DecodeOptions::default()`（Rgb565）

### 3.1 原版 & docs/155 依据

- 原版 `sub_6209B010` 对 `colorBits == 16` 选 `D3DFMT_R5G6B5`（23），`sub_6209B240` 原样上传 16 位字；
  TBM16 没有 alpha；全量 421 张 TBM16、71,587,836 像素字 bit5 恒 0（docs/155 §1/§2）。
- `fmt-image` 自 docs/155 起默认 feature `tbm16-rgb565`，`DecodeOptions::default()` = `Tbm16Layout::Rgb565`
  （与旧默认 `A1R5G5B5` 相反；`Rgb555` 保留为显式对照/近似，非原版 D3D 格式）。
- 旧 `bg.rs`/`place.rs` 显式 `Rgb555` 的写法在旧默认 A1 时是正确的「绕开 alpha 误判」，但 docs/155 之后
  默认已与原版一致，继续显式 Rgb555 会让像素 G 比原版高 0..4/255、且让 `tex_cache` 键带 `#tbm16=Rgb555`
  后缀，无法与默认调用方共享缓存项。

### 3.2 改动

- `adv/bg.rs`：
  - `load_bg_in`（`:292`）调 `decode_image_into_detailed(cache, assets, name, fmt_image::DecodeOptions::default())`；
  - 删除 `fn decode_bg_options()`；原函数文档块改写为「背景的解码选项 = 默认 Rgb565（原版 R5G6B5）、历史与缓存键说明」；
  - 测试 `real_background_decodes_to_a_full_640x480_opaque_canvas`（`:578`）：注释更新，并新增逐像素断言
    `img.surface.pixels == fmt_image::Surface::decode(&raw_of_pjbk005i).pixels`（钉住与默认解码完全同一份像素）；
  - 测试 `real_second_load_bg_hits_decode_cache_with_rgb555_pixels` → 改名
    `real_second_load_bg_hits_decode_cache_with_default_pixels`（`:665`）：像素断言改为 == 默认解码；新增用默认选项
    `decode_image_into_detailed(..., "PJBK005I.TBM", DecodeOptions::default())` 查缓存 `Arc::ptr_eq` 为真、
    且 `(misses, entries)==(1,1)`（证明默认键无后缀、共享缓存项）。
- `adv/place.rs`：
  - `load_place_in`（`:409`）改传 `fmt_image::DecodeOptions::default()`；
  - 删除 `fn decode_place_options()`；原函数文档块改写为「PLACE 47/47 全 T32，默认 Rgb565 即原版、不再显式 Rgb555，
    键为默认形态」；
  - 测试 `real_second_load_place_hits_decode_cache`（`:1044`）新增：对首个可达名条，`pixels == Surface::decode(默认)`；
    用默认选项直接查同一缓存 `Arc::ptr_eq` 为真且 `entries == 1`（无选项后缀）。
- `crates/fmt-image` 未改（默认值/行为保持 docs/155）。
- `tex_cache` 未改：`cache_key`（`tex_cache.rs`）已有「选项==默认 → 小写名字（无后缀）；否则 `#tbm16={:?}`」逻辑；
  显式 `Rgb555` 选项的缓存隔离测试 `real_explicit_rgb555_option_is_a_separate_cache_entry_and_honored` 仍保留通过
  （它测的是缓存机制本身，不再代表 bg/place 的生产选项）。

### 3.3 全仓 `Rgb555` / `A1R5G5B5` / 「默认 A1」注释清查结论

- **已改（写域内）**：`adv/bg.rs`、`adv/place.rs`（见上）；它们保留的 `A1R5G5B5`/`Rgb555` 字样全部是历史说明。
- **仍合法保留（不改）**：
  - `crates/fmt-image/src/pixels.rs`、`lib.rs`、`header.rs`、`tests.rs`、`tests/real_data.rs`：`Tbm16Layout::A1R5G5B5`/
    `X1R5G5B5`/`Rgb555`/`Rgb565` 枚举、feature、互斥编译检查、显式对照测试（docs/155 指定保留）。
  - `apps/desktop/src/modes/map/mod.rs`：`DecodeOptions::with_tbm16(A1R5G5B5)` 仅用于测试里复现旧 bug
    （305303/307200 透明），生产 `decode_map_surface` 已是显式 Rgb565（docs/155 已改，注释也说明了历史）。
  - `apps/desktop/src/tex_cache.rs` 的 `real_explicit_rgb555_option_is_a_separate_cache_entry_and_honored` 测试：
    验证显式非默认选项进缓存键、按该选项解码，合法。
- **写域外仍过时的注释（未改，已报 lead 派给对应并行代理）**（**2026-12-19 清理记录，docs/172**：下列 `face.rs`、`portrait.rs`、`adv/mod.rs`、`docs/155`、`docs/136` 已由 docs/172 清掉；`tex_cache.rs:286/:402` 与 `docs/03`/`docs/06` 仍未改，见 docs/172 §未改清单）：
  - `apps/desktop/src/tex_cache.rs:286`（例子「如 `bg`/`place` 的 `Rgb555`」）与 `:402`（「`bg` / `place` 用
    `DecodeOptions::with_tbm16(Tbm16Layout::Rgb555)`」）——现在 bg/place 都用默认选项；`:298` 的 `name#tbm16=Rgb555`
    作为显式选项示例仍成立。
  - `apps/desktop/src/modes/adv/face.rs:53-55`（「`super::bg` 里有一段 `DecodeOptions::with_tbm16(Tbm16Layout::Rgb555)`」）
    ——已不存在；`face` 自己是 T32、不需要选项的结论不变。
  - `apps/desktop/src/modes/adv/portrait.rs:418`、`modes/adv/mod.rs:9585`（「背景…Rgb555 补偿」措辞）——历史提法，
    背景现在用默认 Rgb565；T32 不需布局补偿的结论不变。
  - `docs/155-fmt-image-TBM16布局全局修正.md:123-126` 的「bg.rs/place.rs 仍显式 Rgb555」——历史快照，已被本文更正。
  - `docs/03`/`docs/06` 的旧 TBM16 结论 docs/155 §5 已记，未在本轮写域。

---

## 4. `exit_n_meaning` 日志文案 + 过期文档

### 4.1 `apps/desktop/src/adv_driver.rs`（仅 `exit_n_meaning` 区块 + 其测试）

- `pub fn exit_n_meaning(n: u8)`（收尾读数 `adv_driver.rs:4611`）新文案（`exit_requests_next_chapter` 逻辑未动，仍 `matches!(n, 2 | 5)`）：

| n | 旧文案要点 | 新文案 |
|---:|---|---|
| 1 | 已实现 map（docs/137） | 不变（已实现：`\Exit(1)` → MapScene，不跳 w101） |
| 2 | 「已实现『切到 w101』」 | **`SLG 未实现（docs/136 §1.2）：仍按 ADV 跳 w101 指向的下一章（跳过战斗）`** |
| 3 | 「default 分支 —— 数据里 0 次」（无实现标注） | `default 分支（director 1 / adv）—— 已实现：继续按 ADV 演；数据里 0 次` |
| 4 | 「未实现：写结局旗标，需换 director」 | **`已实现（docs/109）：写结局旗标并回标题`** |
| 5 | 「已实现『切到 w101』」 | `已实现（docs/107）：跳到 w101 下一章并播 eyecatch 过场` |
| 其它 | 「未实现」 | `超出 1..=5，走 default 分支（director 1 / adv）—— 已实现：继续按 ADV 演` |

- 函数上方原「⚠ 本移植没有实现 director 切换（eyecatch / slg / map / title）」整段改写为「当前实现状态」表
  （1/4/5 已实现，2 的 SLG 未实现，3 同 default），仍在 `exit_n_meaning` 文档里。
- `exit_observability_tests` 模块文档「本章节推进未实现」改为现状说明。
- 测试更新：
  - `every_n_has_a_readable_meaning`（收尾读数 `:8120`）：`n ∈ {1,3,4,5}` 必须含「已实现」；`n=1` 含 `map`/`MapScene`；
    `n=4` 含「标题」；`n=5` 含 `eyecatch`；`n=2` 必须含「未实现」+`w101`+`ADV` 且**不含**「已实现」；
    `exit_requests_next_chapter` 取值集合断言保留（仍 `n==2||n==5`）。
  - `out_of_range_n_does_not_panic`（收尾读数 `:8178`）：0/6/7/99/255 必须含「已实现」+`default`+`ADV` 且不含「未实现」。
  - 该测试模块 7 条全过（§5）。
- 写域限制：`adv_driver.rs` 里其它历史文档注释（如 `last_exit_n` 上方「本章节推进未实现」、`Advance::Exit` 上方
  「真正的 director 切换未实现」、`ExitRequest` 等，约在 `:304-335`、`:577-592`、`:1640`）与 `modes/debug/advrun.rs:445`
  的简化 `exit_meaning` 属于并行代理写域/旧注释，本轮未改（仅报 lead）。
- `docs/136` §1.2 表还记着 `exit_n_meaning(4)`「仍写未实现」为过时文案 —— 那是 2026-12-17 的调研快照；本轮已改代码文案。

### 4.2 文档文末追加（正文历史原样保留）

- `docs/133-rat按钮焦点选中态通用修复-过场确认框.md`：新增 §7「文末更正（2026-12-18，docs/152 / docs/165）」，
  逐条标注正文 3 处 `sprites_for_eyecatch()`（§0 第 16 行、§3.1 第 82 行、第 4 节第 150 行）已删除，现行
  `RatScene::sprites()` 走共享层 priority 排序（docs/152 §3.3/§3.5）；`%sf`/焦点/`scaled_variant_size` 等结论不变。
- `docs/104-覆盖盘点-指令与场景.md`：新增 §7「文末更正（2026-12-18，docs/165）」，指向 `docs/136` §1/§1.3 对
  Save / `\Exit(5)`→eyecatch / `\Chapter` / `\Movie`（视频不再 0%）/ `\ParamWin` / `\TimeCheck` / `\Exit(4)` 回标题 /
  Ending 枚举等旧结论的更正；map 已实现且只是 2D（无 3D/行走/碰撞）；SLG 仍 0；TBM16 旧结论见 docs/155。
- `docs/109-Exit4回标题与模式缺口盘点.md`：新增 §6「文末更正（2026-12-18，docs/136 / docs/165）」：Ending 枚举已后来
  补上但运行期仍零；GameOver/独立 Param 仍缺口；`\Exit(4)` 回标题仍成立；`exit_n_meaning(4)` 过时文案已改；
  map 已实现、SLG(2)/SLG_RESULT(3) 仍未实现（`\Exit(2)` 仍走 ADV 下一章）；行号以符号名为准。
- `docs/09-交接状态.md`：文末追加「文末更正（2026-12-18，docs/136 / docs/152 / docs/155 / docs/165）」：整体现状
  （§0–§4）已过时；§8 优先级 4「舰内游走（地图/行走/碰撞）」已被 docs/136 证明为 2D 点选地图并已实现；
  §10「TBM 16bit 是 R5G5B5」已被 docs/155 更正为 D3DFMT_R5G6B5（默认 Rgb565）。
- `docs/107-Exit导演接线与eyecatch.md`：文末追加「⚠ 2026-12-18 补充更正（docs/136 / docs/137 / docs/109 / docs/165）」：
  §没有做的事 第 1 条 `\Exit(1)`→map 已实现、`\Exit(2)`→SLG 仍未实现；`\Exit(4)` 回标题已实现（docs/109）；
  过场按钮/自动淡出后续见 docs/129/133/135；`exit_n_meaning` 文案已更新；TBM16 见 docs/155。

---

## 5. 测试与变异

### 5.1 定向测试（本轮实跑）

| 命令/过滤 | 结果 | 日志 |
|---|---|---|
| `cargo test --offline -p desktop --bin desktop modes::adv::bg` | **8 passed / 0 failed** | `_tmp/impl-minor-residuals/test_bg.log` |
| `... modes::adv::place` | **11 passed / 0 failed** | `test_place.log` |
| `... tex_cache::` | **18 passed / 0 failed** | `test_tex_cache.log` |
| `... modes::minimal` | **3 passed / 0 failed**（新 3 条） | `test_minimal.log` |
| `... exit_observability_tests` | **7 passed / 0 failed** | `test_exit_observability.log` |
| `... real_tan_children` / `production_rat_loaders` | 见 §5.2 | `test_tan_priority.log` |
| `... modes::menu / gameover / eyecatch / chaptertitle / param`（`--minimal` 五模式） | 见 §5.2 | `test_minimal_modes.log` |

> 过程中并行代理改 `adv/menu.rs`（缺 `retired` 字段）、`adv/mod.rs`（测试缺 `AdvDriver` imports）、
> `map/mod.rs`（`HitRect`/`hit_masks`）、`interactive.rs`/`title/state.rs`（新 `InputEvent::PointerDown/PointerUp`
> 未穷尽）等瞬时 WIP 曾导致编译失败；这些都不是本代理改动，待各自修复后重跑，最终结果见 §5.2。

### 5.2 全量 / 门禁（本轮实跑；受并行代理 WIP 影响，如实记录）

- **全量** `cargo test --offline -p desktop --bin desktop --no-fail-fast`（2026-12-18 23:55 JST 起跑 98.92s）：
  **1520 passed / 4 failed / 9 ignored**（共 1533 tests；日志 `_tmp/impl-minor-residuals/full_test_final.log`）。
  本代理的全部新增/改动测试均通过（3 minimal + 2 tan + 7 exit + 8 bg + 11 place + 18 tex_cache 中除下述并行项外都过）。
  **4 条失败全在并行代理正在改的模块（非本代理 hunk）**：
  1. `modes::adv::adv_state18_rat_freeze_tests::rat_wait_after_blocking_rat_show_runs_only_after_unfreeze_and_costs_its_own_frame`
     —— `adv/mod.rs:25404`：`left ["L2"] right ["L1"]`（状态18 残余代理）；
  2. `modes::adv::map_mode_tests::adv_map_gate_routes_pointer_down_up_and_drops_synthesized_click`
     —— `adv/mod.rs:23524`：没有跳到 `ID_0205`（map 精确点击/真窗口 pointer 代理）；
  3. `modes::adv::menu::tests::escape_without_loaded_scene_is_swallowed`
     —— `adv/menu.rs:1653`：`left Close right Ignored`（state18/type5 代理正在改 `adv/menu.rs`）；
  4. `modes::adv::param_win::tests::real_close_button_hover_shows_psbtn00f_and_leave_restores_normal`
     —— `param_win.rs:1242`：静帧最后 sprite `left 1012 right 1006`（GPU 常驻缓存代理的 variant 上传/句柄相关，未在本代理写域）。
  编译过程中多次撞到并行代理瞬时 WIP（`adv/menu.rs` 缺 `retired` / `phase`、`adv/mod.rs` 缺 `chapter_card_started`/
  `param_win_started` 字段与测试 import、`map/mod.rs` `HitRect`/`hit_masks`、`interactive.rs`/`title/state.rs`
  未穷尽 `InputEvent::PointerDown/PointerUp`、`auto_layer.rs:264`/`title/load.rs:266` `Vec<_>` 推断等），
  均为等待其修复后重跑；非本代理改动。
- **重跑全量**（2026-12-19 00:07 JST 起跑 143.25s，`_tmp/impl-minor-residuals/full_test_retry2.log`）：
  **1523 passed / 3 failed / 9 ignored**（共 1535 tests）。上一轮 4 条已被并行代理修掉 3 条（state18/map gate/menu）
  并新增测试；剩余 3 条失败仍全在并行代理正在改的模块：
  1. `modes::adv::param_win::tests::real_close_button_hover_shows_psbtn00f_and_leave_restores_normal`
     —— `param_win.rs:1242` 静帧最后 sprite `1012 vs 1006`（GPU 常驻缓存代理的 variant/句柄；不是本代理 hunk）；
  2. `modes::adv::param_win_overlay_tests::rewind_to_before_paramwin_reopens_on_replay_and_after_does_not`
     —— 并行代理正在改的 param_win/overlay 重开时序（非本代理）；
  3. `modes::title::tests::real_saveload_slot_highlight_and_focus_clear_when_the_exit_fade_starts`
     —— 「SetEffect(2) → sub_62092F60(btnmgr,0) → KillFocus：悬停焦点必须清空」（title/GPU 代理 WIP，非本代理）。
  本代理相关的 31 条定向测试（minimal 3 + exit_observability 7 + bg 8 + place 11 + tan 2）在重跑前最后
  定向运行 **31 passed / 0 failed**（`test_targeted_final.log`）；tex_cache 18 条在重跑全量里不在失败列表。
- **共享层未改，确认全绿**：`cargo test --offline -p rt-rat-scene` → **79 unit + 14 real_data + 3 doc-tests passed**
  （`_tmp/impl-minor-residuals/test_rt_rat_scene.log`）；`TextureTable::insert_with_priority` / `priority_of` 与
  `plan_frame_dual_with_prm` 的排序无需改动即可接住 `.tan` 头 priority。
- **`cargo test --offline -p desktop --test behavior_evidence --quiet`（只跑不改台账）：21 passed / 0 failed**
  （101.11s；`_tmp/impl-minor-residuals/behavior_evidence.log`）；无 missing / 未改任何新/移 `InputEvent::*` 行号。
- **`cargo test --offline -p desktop --test input_audit`：10 passed / 1 failed**
  （`_tmp/impl-minor-residuals/input_audit.log`）。失败仅 `right_click_has_its_own_event_and_goes_through_the_state_machine`
  （`input_audit.rs:464`「右键必须产出 `PointerCancel`」，并行 map 精确点击代理改了 `rt-gfx/src/input.rs` /
  `input_audit.rs` 的 WIP；基线是 11 passed）。本代理未改 `rt-gfx`/`input_audit.rs`。
- `--minimal` 五个模式 + minimal 过滤：`modes::menu::` / `gameover::` / `eyecatch::` / `chaptertitle::` / `param::` /
  `modes::minimal` → **59 passed / 0 failed**（`test_minimal_modes.log`）。
- 定向测试最终一次：`modes::minimal`、`exit_observability_tests`、`modes::adv::bg`、`modes::adv::place`、
  `tex_cache::`、`real_tan_children`、`production_rat_loaders` → 51 tests；本代理相关 49 过；
  `tex_cache::tests::gpu_upload_points_use_upload_cached_source_guard` 当时失败（`tex_cache.rs:1145`
  「AdvScene::push_background 已改走 upload_cached，不得再对缓存句柄调 update_texture」）——是 GPU 代理改
  `bg`/上传点后自己的源码护栏 WIP，非本代理；`tex_cache` 其余 17 条（含显式 Rgb555 选项测试、默认键）通过。
  （`test_targeted_all.log`；后续全量里 tex_cache 18 条全过。）
- 说明：全量/门禁是在并行代理仍在持续改文件的窗口里跑的，4 条 desktop 失败与 1 条 input_audit 失败不属于本代理
  hunk 覆盖的测试；本代理相关测试在其最近一次运行中全绿（见上）。终态合并/提交前由 lead 在并行代理收敛后重跑全量。

### 5.3 变异验证（手工改 → 跑定向 → 还原；`_tmp/impl-minor-residuals/mutate.py`，只替换小段、不整文件回滚）

| 变异 | 改法 | 结果 / 日志 |
|---|---|---|
| **M1**（minimal 生产回退） | `minimal.rs` `table.insert_with_priority(name, w, h, prio);` → `table.insert(name, w, h); // MUTATION M1` | `cargo test ... -- modes::minimal`：**FAILED 2 passed / 1 failed** —— `production_stage_registers_texture_header_priority` 在 `minimal.rs:910` panic（源码护栏抓到生产退回 plain insert）。注意 `real_psscr00_stage_sprites_follow_texture_header_priority` 仍 green：该测按生产同形自建表，不执行 `load_with_assets` 的 GPU 上传分支，所以**生产回退只由源码护栏捕获**（文档如实说明此局限）。还原后 SHA256 回到 `df49fdb78d…`，重跑 3 passed。日志 `mutation_m1.log` / `mutation_m1_restored.log`（首次尝试遇 LNK1104 共享 exe 被占，重试成功；另一次编译被并行代理 WIP 挡住，均不计结果） |
| **M2**（tan 头 priority 归零） | `rat_layer.rs` helper 的 `Some(u32::from_le_bytes(bytes[0x14..0x18].try_into().ok()?))` → `Some(0u32) // MUTATION M2` | `cargo test ... -- real_tan_children production_rat_loaders`：**FAILED 0 passed / 2 failed** —— `production_rat_loaders_register_tan_header_priority` 在 `rat_layer.rs:4623` panic（源码护栏），`real_tan_children_register_tan_header_priority_and_plan_order` 在 `:4459` panic：`left: Some(0) right: Some(41264)`（`41264 == 0xA130`）。还原后 SHA256 回到 `7b9aac82c1…`。日志 `mutation_m2.log` |
| **M3**（未计入有效） | 尝试把 `scene_from_rat` 的 `tan_header_priority(...)` 调用改成 `None::<u32>` | 编译撞上并行代理 WIP（`auto_layer.rs:264` / `title/load.rs:266` `Vec<_>` 推断 `E0282`，非本变异），未得到运行时红/绿；已还原（SHA256 回到 `7b9aac82c1…`），不计入。M1/M2 已覆盖 ≥1 变异还原红 |

还原校验：M1 后 `minimal.rs` SHA256 与变异前一致（`df49fdb78d21197c…`）；M2 后 `rat_layer.rs` SHA256 与变异前一致
（`7b9aac82c1d212ef…`，注：该文件还被并行 GPU 代理改过，这些是含其改动的文件级哈希；本代理只还原自己的小段）。
变异后没有留下 `MUTATION M` 字样（`Select-String -Path apps/desktop/src -Pattern 'MUTATION M'` 零命中，见交付）。

---

## 6. 改动文件 / 函数 / 行号（本代理 hunk）

| 文件 | 函数/位置（改后行号） | 改动 |
|---|---|---|
| `apps/desktop/src/modes/minimal.rs` | `RatStage::load_with_assets`（:209） | `table.insert_with_priority(name, w, h, prio)` |
| 同上 | `decode_texture`（:477，返回 `header.priority` 在 :501） | 返回元组加 `u32 priority` |
| 同上 | `mod tests`（:787 起）3 条新测试（:793 / :823 / :904） | 见 §1.3 |
| `apps/desktop/src/modes/adv/rat_layer.rs` | `tan_header_priority`（写入时 :750 附近；收尾 :807） | 新增：校验 `TAN ` + 直接读头 `+0x14` dword（不用拒绝单帧的 `fmt_tan::Tan::parse`） |
| 同上 | `RatLayer::load_into`（收尾 :1780-1788） | `.tan` → `tex_table.insert_with_priority(tex_name, 0, 0, prio)` |
| 同上 | `scene_from_rat`（收尾 :2262-2272） | `.tan` → `table.insert_with_priority(name, 0, 0, prio)`（在 `.prm` aux 之后） |
| 同上 | `RatScene::sprites` 文档（:1133-1137） | `.tan` priority 来源改为 TAN 头 `+0x14`（仍 `ids=None` 不进入 sprites） |
| 同上 | `tests::raw_header_priority`（收尾 :4298/:4306） | tan → `tan_header_priority(assets, name)` |
| 同上 | `tests::real_tan_children_register_tan_header_priority_and_plan_order`（收尾 :4422）、`production_rat_loaders_register_tan_header_priority`（收尾 :4612） | 新 2 条测试 |
| `apps/desktop/src/modes/adv/bg.rs` | `load_bg_in`（:292）、删除 `decode_bg_options`、文档（:330-353）、测试（:578、:665） | 默认选项 Rgb565 / 像素与缓存键断言 |
| `apps/desktop/src/modes/adv/place.rs` | `load_place_in`（:409）、删除 `decode_place_options`、文档（:448-459）、测试（:1044 起） | 默认选项 Rgb565 / 像素与缓存键断言 |
| `apps/desktop/src/adv_driver.rs` | `exit_n_meaning`（收尾 :4611）及上方文档 | 日志文案按现状（map/title/eyecatch 已实现；SLG 未实现） |
| 同上 | `exit_observability_tests::every_n_has_a_readable_meaning`（收尾 :8120）、`out_of_range_n_does_not_panic`（收尾 :8178）、模块文档 | 断言更新 |
| `docs/133-*.md` | 文末 §7 | 3 处 `sprites_for_eyecatch()` 已删除更正 + 指向 docs/152 |
| `docs/104-*.md` / `docs/109-*.md` / `docs/09-*.md` / `docs/107-*.md` | 文末更正段 | 只加注，不改正文历史 |
| `docs/165-杂项收尾-minimal排序-tan priority-过期注释与日志.md` | 新文件 | 本文 |

未改：`crates/fmt-image/**`、`crates/rt-rat-scene/**`、`crates/fmt-tan/**`、`tex_cache.rs`、`face.rs`、`portrait.rs`、
`modes/adv/mod.rs`、`behavior_evidence.rs`、`reverse/**`、任何资源/存档；未启动任何游戏/桌面进程。

---

## 7. 未做 / 局限

1. **`.tan` 仍不被 `RatScene`/`minimal` 帧渲染**：本轮只补 priority 登记与 plan 排序一致性。`pxbtn01.tan`/
   `cxbtn01.tan`（及 `%sf/%sl/%sb` 的 tan 变体）在当前 `RatScene::sprites()` 仍不显示；`title` 自带的 `.tan` 动画层
   不受影响。若需真帧显示，另开任务（解析 `fmt_tan::Tan` 帧、上传、按 `TanAnim` 推进、`%sf` 变体）。
2. **未做 GPU/真机截图验收**：铁律禁止启动游戏进程；本轮为无窗口单测/源码护栏层面验证。`RatStage::load_with_assets`
   的 `renderer.upload` 分支未在测试中实际执行 GPU（沿用 `for_test` 假句柄 + 源码护栏，和 rat_layer 既有做法一致）。
3. **A1/Rgb565 无 header 自动判定**：docs/155 已证全量 421 张 TBM16 bit5 恒 0、无 A1 资源，本轮沿用不做自动检测，
   仅把 bg/place 改为默认 Rgb565。
4. ~~**写域外过时注释/文档**~~ **已清（2026-12-19，docs/172）**：§3.3 列出的 `face.rs:53-55`（另 `:900` 的测试文档）、
   `portrait.rs:418`（另模块文档/`CANVAS_WIDTH` 的 GPU 缓存旧说法）、`adv/mod.rs` 的 `Rgb555` 注释（现 :9670 附近；
   另 `Backlog 未实现`/eyecatch「尚未接这 5 个按钮」/GPU 缓存「没有回收 API」等过时注释）、`docs/155:123-126`
   （其后追加更正）、`docs/136:75/286`（文末追加「后续进展（docs/137-170）」）已由 docs/172 清理（只改注释/文档）。
   **仍未改**：`tex_cache.rs:286/:402`（在缓存写域；截至本轮收尾仍写旧选项）、`adv_driver.rs` 其它「未实现」历史注释、
   `modes/debug/advrun.rs:445` 简化表、`adv/mod.rs` 的运行时日志字符串「Backlog 尚未实现」等 —— 见 docs/172 §未改清单。
5. **同 priority tie**：仍按 `.rat` 对象数组序代替原版不可复现的堆指针序（docs/152 §1.3），本轮未变。
6. **变异只做了定向测试级别**，没有对每个并行代理的改动跑变异；全量结果受并行代理 WIP 影响，以最终一次重跑为准。
