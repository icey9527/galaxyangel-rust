# 163 — GPU 常驻 LRU 缓存与其余上传点接入（`UploadCache` 常驻化 / `upload_cached` 全量接线）

> 任务 `impl-gpu-resident-cache`（代理 `impl-gpu-resident-cache`，2026-12-18）。
> 基线 **`HEAD = 45c645b`**（工作树当时干净）：`cargo test -p desktop --bin desktop` **1487 passed / 8 ignored**；
> `rt-gfx` 149 lib + 4 doc；`behavior_evidence` 21 passed。
> **没有启动任何游戏进程**（`GA_chs.exe` / `desktop*.exe` 一次都没跑）。没有 commit / push / checkout / stash / add。
> 临时输出：`_tmp/impl-gpu-resident-cache/`（`rt_gfx_lib.txt`、`desktop_tex_cache_tests.txt`、`full_desktop_1.txt`、
> `behavior_evidence.txt`、`mutation_A_no_self_ref.txt`、`mutation_B_evict_pinned.txt`、`mutation_C_clear_pinned.txt`、
> `renderer.rs.bak` 等）。
> 并行代理当时也在改 `adv/mod.rs`、`adv/menu.rs`、`adv/rat_layer.rs`、`adv_driver.rs`、`title/mod.rs`、`title/state.rs`、
> `modes/map/mod.rs`、`rt-gfx/input.rs`、`rt-gfx/window.rs` 等文件：`git diff` 里除本任务 hunk 之外的改动**不是本任务的**；
> 本任务的 hunk 都带 `docs/163` 注释。详见 §6。

## 0. 一句话结论

| 项 | 结论 |
|---|---|
| 缺口 | docs/160 的 `UploadCache` 是「活跃共享表」：表**不自持**引用，最后一个持有者 `free_texture` 后条目即移除并真删 GPU 槽位 → **单槽顺序**先加载 A、释放 A、再加载同 key 仍会重传；其余 15+ 上传点（menu / rewind_dialog / param_win / auto_layer / page_cursor / `.tan` 帧表 / title 放大图 / 光标 / ADV 背景·立绘·名条·小头像·按钮·选项框·遮罩）仍走独立 `renderer.upload(...)`。 |
| 修法 | `UploadCache` 升级为**常驻 LRU**：缓存自持 1 份引用（`insert_new` → `refs = 2`；场景 `free_texture` 后剩 `refs = 1`，GPU 贴图与 `TextureId` 保留，同 key 再 `upload_cached` 命中同一 id、零上传）。只在 LRU 淘汰 / `Renderer::clear_cached_textures()` / `Renderer` 析构时才真删。默认上限 **64 条 / 64 MiB**（估算 RGBA8 字节 `w*h*4`），`set_upload_cache_limits(max_entries, max_bytes)` 可配（参照 `tex_cache` 的同名默认值）。 |
| 仍被持有 | 淘汰 / 清空遇到 `refs > 1`（场景还持有）**不删**：从 `by_key` 摘除（不可再命中，不可 `update_texture`）并标 `retired`，等最后一次外部 `free_texture` 才 `LastReference` 让 `Renderer` 物理回收。 |
| `TextureId` 不复用 | 缓存上传走 `upload_raw_fresh`（新槽位，**不** pop `free_slots`）；缓存淘汰 / 清空 / `LastReference` 删除只 `slot.take()`，**不** push `free_slots`。旧 `upload` 的 `free_slots` 复用语义保持逐字不变。 |
| 接的点（docs/163 新接） | `.tan` 多帧：title `load_tan_anim` / adv `auto_layer::load_one` / adv `page_cursor::load_one`（key = `名字#tan{帧号}`）；`param_win::load_bar`；`adv/menu`；`adv/rewind_dialog`；`title/state::load_texture`（ALBUM 放大图）；`title/cursor_layer`（窗口级光标）；`adv/mod.rs` 的 `push_overlay` / `push_background` / `render_portrait` / `push_buttons` / `push_cursor` / `push_place` / `push_choice` / `render_miniface`。docs/160 已接的 `rat_layer::load_texture` / `title::load::load_one` / `load_t32_with_header` 不变（现在也享受常驻）。 |
| 所有权修复（接入的前提） | ① `MenuScene` / `DialogScene` 的 `ids` 与 `variant_ids` 会记录**同一个**句柄（变体名回填进 `ids` 同一下标），旧 `release_gpu` 两个表各 free 一次 → 引用计数下会多减；改为每场景一张 `owned: Vec<TextureId>`（每次成功 `upload_cached` push 一条，释放只遍历它）。② `Menu::close()`（`tick`/`handle`/`take_scene_request`）没有 `Renderer`，旧代码直接 `scene = None` 丢引用 → 新增 `Menu::retired: Vec<MenuScene>` 延迟到下一次 `sync` / `release_gpu` / `close_with_renderer` 释放；`AdvScene::release_gpu` 改调 `menu.release_gpu(renderer)`（不再遍历 `menu.sprites()`，那既漏又重复）。③ `\Exit(5)` 重置旧 ADV 节点时 `PageCursor` / `AutoLayer` 直接被新对象替换，旧 `.tan` 帧句柄从未归还 → 各加 `drain_textures()`，旧帧 id 进 `retired_textures`。④ title `.tan` 可能同一资源被 base 与变体各 `load_tan_anim` 一次并 `insert` 覆盖旧播放器 → 用 `tan_anims.contains_key` 守卫跳过第二次加载。 |
| 清缓存时机 | `AdvScene::release_gpu`：逐条 `free_texture`（含新加的 `menu.release_gpu` / `page_cursor.drain_textures` / `auto_layer.drain_textures`）之后 `renderer.clear_cached_textures()`，再 `crate::tex_cache::clear()`。title 退出：`StartAdv`×2、`OverlayLoadSave`、`OverlayToTitle` 在 `state.release_gpu`（与 `adv.release_gpu`）之后 `renderer.clear_cached_textures()`；`AdvToTitle` 由 `adv.release_gpu` 内清；`OverlayBackToAdv` **不清**（挂起的 ADV 还要用）；窗口关闭由 `Renderer` drop 释放。`tex_cache::clear()` 是纯 CPU，不碰 GPU 侧。 |
| 未接（有原因） | title `slot_text` 画布、title Movie 帧、ADV 文字层（`TextTexBackend::upload`）、map 文字画布、`modes/minimal.rs` / `modes/plain.rs`、`ui_layout::UiLayout::from_report`（`#[allow(dead_code)]` 的旧设计预览入口）。见 §3。 |
| 测试 | `rt-gfx --lib` **154 passed**（含本任务 9 条：8 条 `UploadCache` 纯逻辑 + 1 条 `Renderer` 源码护栏；基线 149，本任务 6→9 净 +3，其余 +2 来自并行代理的 input/window 测试）。desktop `tex_cache::tests` **20 passed**（新增 3：场景释放后再次 `upload_cached` 命中同 id 零新上传、GPU key 规则、上传点源码护栏；旧 docs/160 护栏按新语义重写）。全量 desktop / `behavior_evidence` 见 §4。 |
| 变异 | ① `insert_new` 的 `refs: 2` → `1`（缓存不自持）→ 6 红（含 resident-hit 主断言）；② `trim` 去掉 `if entry.refs <= 1` 守卫（连被持有的也删）→ `cached_upload_defers_eviction_of_entries_still_held_by_a_scene` 1 红；③ `clear` 去掉 `if entry.refs <= 1` 守卫 → `cached_upload_clear_deletes_resident_and_retires_still_held_entries` 1 红。三次均已还原（`MUTATION` 残留计数 0），还原后全绿。 |
| 未做/风险 | **没有真窗口 / 真 GPU 验证**（不启动游戏进程）；估算字节不含 wgpu 元数据；`retired` 条目不计入上限（已不在可命中集合，等最后一次 release）；`CursorLayer` 的窗口级引用让 `clear_cached_textures` 对这些条目只 `retired` 不删（设计如此，直到 `Renderer` drop）；缓存删除的 id 不回收 → `textures` Vec 随「不同 key 的历史上传次数」增长（每个 `None` 槽很小，但长会话不回落）；调用方若漏释放一次，该条目就被永久 pin 住（只有 `Renderer` drop 能回收）——`cached_texture_live_count()` 可诊断。详见 §7。 |

## 1. 设计

### 1.1 `UploadCache`：从「活跃共享表」到「常驻 LRU」（`crates/rt-gfx/src/renderer.rs:64-390`）

```rust
pub enum ReleaseOutcome {
    NotCached,                // 不归表管（旧 upload 句柄 / 已释放的非缓存句柄）→ 旧语义立即回收槽位 + 还 free_slots
    NotHeld,                  // 归表管但调用方并未持有（refs 已只剩缓存自持的 1 份）→ 幂等空操作，不删不减
    StillReferenced(usize),   // 只减了引用（含缓存自持的 1 份；>= 1）→ 不回收 GPU 槽位
    LastReference,            // 缓存自持的那一份已放弃（条目已 retired）且最后一个外部持有者刚释放 → 物理回收
}

pub struct UploadCache {
    by_key: HashMap<String, TextureId>,    // 小写 key → 可命中的共享句柄（不含 retired）
    by_id: HashMap<TextureId, UploadEntry>, // 句柄 → 条目（含 retired 的延迟删除条目）
    bytes: usize,                          // 可命中条目的估算字节之和
    next_tick: u64,                        // 单调访问时钟（LRU 依据）
    max_entries: usize,                    // 默认 64
    max_bytes: usize,                      // 默认 64 MiB
    hits: u64, misses: u64, evictions: u64,
}
struct UploadEntry { key: String, refs: usize, bytes: usize, last_used: u64, retired: bool }
```

**`refs` 含缓存自持的那 1 份**（恒 `>= 1`）：`insert_new` 登记 `refs = 2`（缓存 1 + 首个调用方 1）；`acquire` 命中 `refs += 1` 并刷新 `last_used`；`release` 只在 `refs > 1` 时减 1。

| 操作 | 行 | 语义 |
|---|---:|---|
| `new` / `with_limits` | :176 / :181 | 空表；默认 `DEFAULT_UPLOAD_CACHE_MAX_ENTRIES = 64`（:79）、`DEFAULT_UPLOAD_CACHE_MAX_BYTES = 64 MiB`（:81） |
| `admits(bytes)` | :197 | `max_entries > 0 && max_bytes > 0 && bytes <= max_bytes`；否则调用方退化成普通 `upload`（关闭缓存 / 单张超上限不进缓存） |
| `acquire(key)` | :205 | 空 key → `None`；`by_key` 命中 → `refs += 1`、`last_used = ++tick`、`hits += 1`、返回同一 id；未命中（含已 `retired` 的 key）→ `None` |
| `insert_new(key, id, bytes)` | :228 | 空 key 不登记；登记 `refs = 2, bytes, last_used = ++tick, retired = false`、`misses += 1`，然后 `trim()`，返回**必须立即回收**的 id 列表 |
| `release(id)` | :266 | 见上表；核心：`refs 2→1` 时未 `retired` → `StillReferenced(1)`（常驻，不删）；已 `retired` → 移除 `by_id` 并 `LastReference`。`refs <= 1` → `NotHeld`（不动缓存自持那份）。不在表里 → `NotCached` |
| `set_limits(max_entries, max_bytes)` | :287 | 改上限后立刻 `trim()`，返回要删除的 id |
| `clear()` | :298 | 对每个未 `retired` 条目：摘 `by_key`、`retired = true`；`refs <= 1` → 从 `by_id` 移除并进返回值；`refs > 1` → 留在 `by_id` 等最后一次 `release`（`LastReference`）。`bytes = 0`；幂等 |
| `trim()`（私有） | :322 | `while by_key.len() > max_entries || bytes > max_bytes`：在**未 retired** 条目中取 `last_used` 最小者；摘 `by_key`、`retired = true`、`bytes -= entry.bytes`、`evictions += 1`；`refs <= 1` → 删 `by_id` 并入 trash；`refs > 1` → 留在 `by_id`（延迟删除，不进 trash）；如果全部已 retired 则退出循环 |
| `is_cached(id)` | :350 | `by_id.contains_key`（**含 `retired`**）—— `update_texture` 的守卫；`is_resident(id)`（:355）才是「可命中」 |
| `refs(key)` / `entry_refs(id)` | :361 / :367 | `refs(key)` 只查可命中项；`entry_refs` 含 `retired` |
| `len()` / `live_len()` / `bytes()` / `counters()` | :372 / :377 / :382 / :387 | 可命中条数 / `by_id` 总数（含 retired）/ 可命中字节 / `(hits, misses, evictions)` |

`evictions` 在条目**离开可命中集合**时记一次（立即删除或 `retired` 都算；之后真正删除不重复计）；`clear()` 不计 `evictions`（不是超限淘汰）。

### 1.2 `Renderer` 的接线（`crates/rt-gfx/src/renderer.rs:1069-1421`）

| 方法 | 行 | 改动 |
|---|---:|---|
| `upload(surf)` | :1069 | 不变：`upload_raw` → `upload_raw_inner(surf, true)`（允许复用 `free_slots`） |
| `upload_cached(key, surf)` | :1110 | ① 空 key → `return self.upload(surf)`（退化成普通单持有者）；② `upload_cache.acquire(key)` 命中 → 直接返回同一 id；③ `bytes = upload_cache_bytes(surf)`；`!admits(bytes)` → `return self.upload(surf)`；④ 未命中 → `upload_raw_fresh(surf)`（**新槽位**）→ `insert_new(key, id, bytes)` → `delete_cached_slots(trash)`（淘汰的未持有条目立即删） |
| `upload_raw(surf)` / `upload_raw_fresh(surf)` | :1131 / :1136 | 分别 `upload_raw_inner(surf, true/false)` |
| `upload_raw_inner(surf, reuse_freed_slots)` | :1145 | 槽位分配：`let reused_slot = if reuse_freed_slots { self.free_slots.pop() } else { None };` → 复用或 `textures.push`（新下标） |
| `delete_cached_slots(ids)` | :1234 | 每个 id `slot.take()`，**不** push `free_slots` |
| `free_texture(id)` | :1256 | 白图保护不变 → `match upload_cache.release(id)`：`StillReferenced(_) | NotHeld => return`；`LastReference => { delete_cached_slots([id]); return; }`；`NotCached` 才落到旧路径 `slot.take()` + `free_slots.push(id.0)` |
| `update_texture(id, surf)` | :1304 | 守卫 `if self.upload_cache.is_cached(id) { return false; }` 在写入之前（`retired` 也拒绝）；普通句柄语义不变 |
| `clear_cached_textures()` | :1407 | `let trash = upload_cache.clear(); delete_cached_slots(trash);` 返回立即删除数 |
| `set_upload_cache_limits(max_entries, max_bytes)` | :1392 | `let trash = upload_cache.set_limits(..); delete_cached_slots(trash);` |
| 诊断 | :1356-:1383 | `cached_texture_refs(key)`（**含缓存自持**：`Some(1)` = 仅常驻；`Some(2)` = 缓存 + 1 场景）、`cached_texture_key_count`（可命中数）、`cached_texture_bytes`、`cached_texture_live_count`（含 retired）、`cached_texture_counters`、`is_cached_texture(id)` |
| `upload_cache_bytes(surf)` | :87 | 估算字节 `max(1,w) * max(1,h) * 4`（饱和乘）；不含 wgpu 元数据 |
| `TextureId` | :59-61 | 追加派生 `PartialOrd, Ord`（纯 additive；并行代理的 `BTreeSet<TextureId>` 测试要用） |

`crates/rt-gfx/src/lib.rs:101-104` 重新导出 `UploadCache`、`ReleaseOutcome`、`upload_cache_bytes`、两个默认上限常量（供 desktop 的无 GPU 测试直接驱动同一张纯逻辑表）。

**`TextureId` 永不复用**：
* 缓存上传只走 `upload_raw_fresh` → 总是 `textures.push(Some(..))` 取新下标，**不** pop `free_slots`；
* 缓存句柄被淘汰 / 清空 / `LastReference` 时只走 `delete_cached_slots`（只 `take`，不 push）；
* 所以 `free_slots` 只含旧 `upload` 释放的槽位；旧 `upload` 也只会从 `free_slots` 取，不可能取到任何缓存 id；缓存 fresh 下标也从未被任何旧句柄使用过。⇒ 任何被缓存淘汰 / 清空而删除的 `TextureId` 之后都不会被重新分配（旧 `upload` 的槽位复用语义不受影响）。
* 对照 docs/160：旧实现在 `LastReference` 后走旧回收路径会 `free_slots.push(id)`，缓存 id 会被后续上传复用；本任务已消除。

### 1.3 所有权正确性论证

记号：外部引用 = 调用方每次成功 `upload_cached` 取得的 1 份（`free_texture` 一次）。缓存自持引用 = 常驻条目固定多的那 1 份。

**不变量**
* **I1** 常驻条目 `refs = 1 + 外部引用数`（`refs >= 1`）。
* **I2** `retired` 且仍在 `by_id` 中的条目必有 `refs >= 2`（`refs == 1` 时在 `trim` / `clear` / `release` 里当场移除）。
* **I3** `by_key[k] = id ⇔ by_id[id].key == k ∧ !by_id[id].retired`；`bytes == Σ by_id[!retired].bytes`；`len == by_key.len()`。
* **I4** 任何缓存 id 都不在 `free_slots` 中，也不会被 `upload_raw_inner` 复用。
* **I5** `insert_new` / `set_limits` / `clear` 返回的 trash 恰是刚被移出 `by_id` 且 `refs == 1` 的条目；已从表移除 → 不会被再次返回或命中。

**安全（不误删仍被使用的贴图 / 不悬空）**
* 缓存句柄的 GPU 槽位只会在三种情况下 `take()`：① `release` 返回 `LastReference` —— 该条目先前已 `retired`（`by_key` 已摘除，不会再被 `acquire`），且外部引用刚减到 0（最后一个场景已放手），之后该 id 不在 `by_id` 也不会被命中；② `trim` / `clear` 对 `refs == 1` 的条目 —— 没有场景持有（只有缓存自持），同时该条目从 `by_key` / `by_id` 移除，不会再被 `acquire` 或 `free_texture` 二次处理；③ `Renderer` 析构。只要 `refs > 1`（任一场景还持有），`trim` / `clear` 只会 `retired`：GPU 槽位、`textures` 中那一项、`draw` 都继续有效；`is_cached` 仍为真所以 `update_texture` 仍拒绝覆盖；`retired` 条目不再可命中，因此不会把同一个 id 再交给新调用方后又删掉。
* 旧 `upload` 句柄（`NotCached`）走与改动前逐字相同的 `slot.take()` + `free_slots.push`；它们与缓存 id 池不相交（I4），`by_id` 不会出现旧句柄（除非已被缓存 fresh 复用为全新 id，那是新生命周期）。
* 场景的 `drain_textures` / `collect_texture_ids` / `drain` 每个句柄只交一次（见 §2 每行「释放配对」）；`free_texture` 对**多释放一次**缓存句柄返回 `NotHeld` 且不动 `refs`（幂等），不会把缓存自持的那份 / 其它场景的引用减掉。

**活性（不泄漏 / 不需要手工清）**
* 作为有界缓存的「不泄漏」= 可命中集合永远满足 `len <= max_entries ∧ bytes <= max_bytes`（`trim` 在每次 `insert_new`、`set_limits` 后维持；`retired` 已不在可命中集合，所以不会破坏这个界）；`retired` 条目只等最后的外部 `release`，它一到即 `LastReference` 删除。若某个场景漏释放一次，该条目就 `refs >= 2` 被永久 pin 住（最多不参与淘汰；`cached_texture_live_count()` 可见），只有 `Renderer` 析构能回收 —— 这是引用计数的预期代价，docs/160 的约定「每次 `upload_cached` 必须配且只配一次 `free_texture`」仍适用。
* 缓存条目被淘汰后同 key 再 `upload_cached` 会重新上传并得到**新 id**（旧 id 永不复用）；GPU 槽位由 `delete_cached_slots` 归还 wgpu 资源。

### 1.4 清缓存（teardown）时机

| 位置 | 行 | 做什么 / 为什么安全 |
|---|---:|---|
| `AdvScene::release_gpu` | `apps/desktop/src/modes/adv/mod.rs:9785` | 先 `retired_textures`、各贴图槽、`menu.release_gpu(renderer)`（:9832，按 `owned` + 旧 `retired` 场景）、`rewind_dialog.release_gpu`、章节卡/参数窗/map/过场/影片（含各 `_gc` 队列）、`page_cursor.drain_textures()`、`auto_layer.drain_textures()` —— **每条持有引用恰好 `free_texture` 一次**；然后 `renderer.clear_cached_textures()`（:9905）再 `crate::tex_cache::clear()`（:9909）。此刻本场景所有条目回到 `refs == 1` → 真删；任何漏网仍被别处持有的条目只会 `retired`（不删）。 |
| title → ADV（读档 / 新游戏） | `apps/desktop/src/modes/title/mod.rs:733/738`、`:749/751` | `state.release_gpu(renderer)` 已释放 title 场景 / 影片 / AlbumBar / AlbumZoom / `slot_text` / modal → `renderer.clear_cached_textures()`。`tex_cache`（CPU）**不**在此清（同一窗口的 ADV 阶段接着用）。 |
| `OverlayLoadSave`（overlay → 新 ADV） | `title/mod.rs:1081-1085` | `suspended_adv.release_gpu` + `state.release_gpu` 之后 `renderer.clear_cached_textures()`，再 `AdvSession::start` 起新会话。 |
| `OverlayToTitle`（overlay → 标题） | `title/mod.rs:1133-1137` | 同上，两者都释放后清，再 `enter_title`。 |
| `AdvToTitle`（`\Exit(4)` → 标题） | `title/mod.rs:1161` → `AdvScene::release_gpu` | 由 `adv.release_gpu(renderer)` 内部 `clear_cached_textures()`（:9905）完成。 |
| `OverlayBackToAdv`（overlay → 回到挂起的 ADV） | `title/mod.rs:1043` | **故意不清**：挂起的 ADV 会话还要回来继续用同一批贴图（`state.release_gpu` 只还 title 那一份引用；`adv` 的引用一直在）。源码护栏钉住该分支不含 `clear_cached_textures`。 |
| 窗口关闭（`app.run()` 返回） | `title/mod.rs:1318`（`crate::tex_cache::clear()`） | 那里拿不到 `Renderer`；`Renderer` 随 `windowed_game` 作用域结束被 drop，`textures` 与 `UploadCache` 一起释放。 |
| `tex_cache::clear()` | `adv/mod.rs:9909`、`title/mod.rs:1318` | 纯 CPU 解码 LRU；它不持有 GPU 句柄，也不接触 `Renderer`。GPU 侧的清由上面带 `Renderer` 的调用点负责。 |

## 2. 接入的上传点（逐文件）

> 所有 key 都经 `tex_cache::gpu_cache_key(name, DecodeOptions::default())` 归一为**小写贴图名**（当前这些贴图都用默认解码选项；`bg.rs` / `place.rs` 在 docs/155 之后也是默认 `DecodeOptions::default()`）。非默认选项会带 `#tbm16=…` 后缀（纯逻辑单测钉住）。`.tan` 帧一律 `tex_cache::tan_frame_gpu_key(name, index)` = `小写名字#tan{帧号}`（:310）。`entry_name_from_full_path`（:318）从 `dat\\gadatNNN.pak+<entry>` 取条目名，使 `bg/place/face/portrait` 与按名上传的其它路径共用同一个 key 空间。

| 文件 / 函数（行） | GPU key | acquire ↔ release 配对 |
|---|---|---|
| `modes/title/load.rs::load_tan_anim`（:253，key :278） | `tan_frame_gpu_key(name, index)` | 每帧 `upload_cached` 一次并放进 `TanFrame{id}`；`LoadedScene::collect_texture_ids`（:167）遍历 `tan_anims.values()` 的每帧（`seen` 去重只是防御）。帧 key 与嵌入首帧的按名 key 不同 → 不会同 id 多次记账。`:616/:624` 的 `tan_anims.contains_key` 守卫防止同一 `.tan` 被 base 与变体重复加载覆盖旧播放器而泄漏旧帧引用。 |
| `modes/adv/auto_layer.rs::load_one`（:275-276）；`drain_textures`（:225） | `tan_frame_gpu_key(name, index)` | 帧 id 进 `TanAnim`；`AutoLayer::drain_textures` 逐帧交出 → `AdvScene::reset_presentation_for_new_adv_node`（`adv/mod.rs:3818-3822`）把旧帧 id 推进 `retired_textures`（下一次 `sprites()` / `release_gpu` free）；`AdvScene::release_gpu` 也直接 drain 一次。 |
| `modes/adv/page_cursor.rs::load_one`（:278-279）；`drain_textures`（:237） | `tan_frame_gpu_key(name, index)` | 同上（`page_cursor` 的 `drain_textures` 清 `loaded`、`header_pos`、`failed`、`blinking`）。 |
| `modes/adv/param_win.rs::load_bar`（:542-543） | `gpu_cache_key(&plan.name, default)` | 每颗 `BarTile.texture` 一份；`ParamWindow::drain_textures()` 的 `bar.texture.take()` 恰好一次；`AdvScene::release_gpu` 的 `param_win` + `param_win_gc` 都 drain。 |
| `modes/adv/menu.rs::load_texture`（:1421-:1438） | `name`（默认 → 小写名） | 每次成功 load → `owned.push(id)`（`load_menu` :1278 的常态循环、:1327 的变体循环）；`MenuScene::release_gpu`（:342）只遍历 `owned`（不再遍历 `ids` + `variant_ids`）。`Menu::close()`（:732）把场景挪进 `Menu::retired`；`sync`（:857）/ `close_with_renderer`（:749）/ `Menu::release_gpu`（:767）在拿到 `Renderer` 时 `flush_retired`（:759）释放；`AdvScene::release_gpu` 调 `self.menu.release_gpu(renderer)`（`adv/mod.rs:9832`）。 |
| `modes/adv/rewind_dialog.rs::load_texture`（:794 → :811） | `name`（默认） | `load_dialog` 的常态循环（:687）与变体循环（:721）每次成功 → `owned.push(id)`；`DialogScene::release_gpu`（:203）只遍历 `owned`；`RewindDialog::release_gpu` / `sync`（原有 :508 / :520 附近）在场景关闭 / teardown 时调它一次。 |
| `modes/title/state.rs::load_texture`（:5030，调用 :5061） | `name`（默认） | ALBUM 放大图：每次成功 = `AlbumZoom.texture` 或 `prev` 一份；`AlbumZoom::collect_texture_ids`（原有）随换图 / 淡出结束 / `SceneState::release_gpu` 交回一次（`stale_textures` 或直接 `free_texture`）。 |
| `modes/title/cursor_layer.rs::CursorLayer::texture`（:428） | `resource`（默认） | 窗口级单例，最多 10 张光标图，随窗口关闭由 `Renderer` drop 释放。没有逐场景 drain；它持有的引用使 `clear_cached_textures` 对这些条目只 `retired`（`self.textures` 里的 id 仍有效可画）。索引表先命中 `self.textures`，不会重复 acquire 同一 resource。 |
| `modes/adv/mod.rs::push_overlay`（:8571，调用 :8595） | `@adv-overlay:{color_idx}:{rrggbb}`（`COLOR_TABLE[color_idx]` 是固定表色；`@` 前缀不会撞真实贴图名） | `overlay_tex[color_idx]` 每个槽一份引用；`release_gpu` 逐槽 `take` 一次。 |
| `modes/adv/mod.rs::push_background`（:8688，调用 :8749） | `gpu_cache_key(entry_name(full_path), default)` | 只在 `bg_shown != bg_loaded` 的离散换图帧加载：先 `upload_cached` 新 key，再 `free_texture(old bg_tex)`；`bg_tex` 在 `reset_presentation_for_new_adv_node`（进 `retired_textures`）与 `release_gpu` 释放一次。不再 `update_texture` 原地覆盖。 |
| `modes/adv/mod.rs::render_portrait`（:8957，调用 :9000） | `@portrait:{entry_lower}#{canvas_w}x{canvas_h}`（合成画布像素只由脸 + 画布尺寸决定；`@portrait:` 与裸名隔离） | `portrait_tex[slot]` 每槽一份；换人 / 换槽先 acquire 新 key 再 free 旧槽句柄；`release_gpu` 逐槽 `take` 一次。 |
| `modes/adv/mod.rs::push_buttons`（:9080，调用 :9131） | `resource`（默认） | `button_tex` map 每个 resource 一份；首次用到才上传（`entry` API），`release_gpu` `drain` 一次。 |
| `modes/adv/mod.rs::push_cursor`（:9404，调用 :9429） | `resource`（默认） | `cursor_tex` map 每个 resource 一份；`release_gpu` `drain` 一次。 |
| `modes/adv/mod.rs::push_place`（:9497，调用 :9525） | `gpu_cache_key(entry_name(full_path), default)` | 只在 bg_id 变化时加载：先 acquire 新 key 再 free 旧 `place_tex`；`reset_presentation_for_new_adv_node` / `release_gpu` 释放。 |
| `modes/adv/mod.rs::push_choice`（:9645，调用 :9676） | `res`（默认） | `choice_tex` map 每个 resource 一份；`release_gpu` `drain` 一次。 |
| `modes/adv/mod.rs::render_miniface`（:9723，调用 :9752） | `gpu_cache_key(entry_name(full_path), default)` | 离散换脸：先 acquire 新 key 再 free 旧 `face_tex`；`reset_presentation_for_new_adv_node` 不清 `face_tex`（原来的语义：保住供下次复用）——它一直在 `face_tex` 里被本场景持有，`release_gpu` 释放一次；换脸旧图在 acquire 新图后 free。 |
| `adv/rat_layer.rs::load_texture`（docs/160 已接） | `name` | 不变（`RatScene::ids` / `RatLayer` 槽 / 变体各自按原有 `drain_textures` 释放一份）。 |
| `title/load.rs::load_one` / `load_t32_with_header`（docs/160 已接） | `name` | 不变（`LoadedScene::ids` 原样保留 + `collect_texture_ids` 只补 `ids` 里没出现过的变体 / `.tan` 帧）。 |

**没有 `renderer.upload(` 的列表文件**（任务书列出的同一批，逐个看过）：
* `modes/adv/bg.rs`、`modes/adv/place.rs`、`modes/adv/face.rs`、`modes/adv/portrait.rs` 只做资源表查找 + `tex_cache` 解码（`BgImage` / `PlaceImage` / `MinifaceImage` / `Portrait`），不含任何 GPU 上传调用；实际上传在 `adv/mod.rs` 的 `push_background` / `push_place` / `render_miniface` / `render_portrait`（上表已接）。
* `modes/adv/ui_buttons.rs` 只提供按钮槽位定义与 `resource` 名（`ButtonPlan`）；上传在 `adv/mod.rs::push_buttons`（已接）。

## 3. 未接点与原因

| 位置 | 为什么不能接 `upload_cached` |
|---|---|
| `modes/title/state.rs::refresh_slot_text`（`update_texture(layer.texture, ..)` :1448-1449 一带）/ `SlotTextLayer` | **可变画布**：槽位扫描结果变了就重画整张文字层并 `update_texture` 原地覆盖（尺寸固定）；内容随存档列表实时变化，没有稳定 key；`update_texture` 对缓存句柄返回 `false`。保持普通 `upload` + `update_texture`（旧句柄由 `stale_textures` / `collect_all_texture_ids` 正常释放）。 |
| `modes/title/movie.rs::TitleMovie::sprites`（:246 / :253） | **每帧新内容**：`MoviePlayer` 每解码一帧就给新 surface，首帧 `upload`、后续 `update_texture` 原地覆盖；像素逐帧变、尺寸固定（同 `update_texture` 理由）。保持普通 `upload` + `update_texture`；`collect_all_texture_ids` 把 `movie.texture_id()` 交回一次。 |
| `modes/adv/mod.rs::upload_or_reuse_text_tex`（:1043-1059，`TextTexBackend::upload` 调 `Renderer::upload` :1039） | ADV 文字层是**每帧/每次打字重画的文字画布**（`update_texture` 复用一张，尺寸变化才 `upload` 新的）；key 不稳定。保持普通 `upload` / `update_texture`；`text_tex` 在 `release_gpu` 释放一次。 |
| `modes/map/mod.rs` 文字画布（`self.upload(surface)` :2025 附近） | 同上——地图文字层（焦点/块变化时 `update_texture` 原地覆盖）；且属 map 代理写域。保持不变。 |
| `modes/minimal.rs:210`、`modes/plain.rs:65` | `minimal` 是调试/最小驱动路径、`plain` 是旧布局调试路径（杂项代理写域）；不在本任务的正式游戏上传点清单。保持普通 `upload`。 |
| `ui_layout.rs::UiLayout::from_report`（:567） | 标了 `#[allow(dead_code, reason = "留给 M3 之后的整合管线")]` 的旧设计预览入口，正式帧循环不走它（`UiLayout::load` 同）；接口签名也不接受 key。未动（不在本任务写域）。 |

## 4. 测试、变异与验收

### 4.1 `rt-gfx --lib`（`crates/rt-gfx/src/renderer.rs:3520-3950`；**154 passed / 0 failed**）

新增 / 重写 9 条（纯逻辑，不需要 GPU）：
1. `cached_upload_resident_hit_after_all_holders_freed_returns_same_id` — 同 key 共享 `refs 2→3`；两个场景都释放后 `refs == 1` 仍 `is_cached` / `is_resident`；再次 `upload_cached` → 同 id、`next` 上传计数不增；多余一次 `release` → `NotHeld` 不动缓存自持那份；`clear()` → 交出句柄、表空；此后同 key 重新上传得新 id。**（任务书主断言：resident hit after all holders freed → same TextureId）**
2. `cached_upload_evicts_lru_resident_entry_when_over_entry_limit` — `with_limits(2, …)`；命中刷新 `last_used`；插入第 3 条淘汰最旧常驻条目并返回 trash；淘汰后不可命中；计数 `(hits, misses, evictions)`。
3. `cached_upload_defers_eviction_of_entries_still_held_by_a_scene` — 最旧条目 `refs == 2` 超限：从 `by_key` 摘除、`retired`、**不删 / 不进 trash**、`bytes` 不计它、`entry_refs == Some(2)`、不可命中；`release` 后 `LastReference` 才移除；`b` 没被误淘汰；`evictions` 只记一次。**（evict 跳过 / defer 仍被持有）**
4. `cached_upload_evicts_by_estimated_bytes_and_lowered_limits` — 字节上限淘汰 + `set_limits(64,16)` 降上限 + `set_limits(0,0)` 全清 + `admits`（单张超上限 / 上限 0 / 恰好等于上限）。
5. `cached_upload_clear_deletes_resident_and_retires_still_held_entries` — `clear()` 立即交出 `refs == 1` 的，`refs > 1` 的只 `retired`（`is_cached` 真、`is_resident` 假、`live_len == 1`、`bytes == 0`），最后一次外部 `release` → `LastReference`；二次 `clear` 幂等。**（clear）**
6. `cached_upload_legacy_ids_and_extra_releases_are_not_cached` — 旧 `upload` 句柄 → `NotCached`（旧回收路径）；缓存句柄二次 `release` → `NotHeld`（不是 `NotCached`，Renderer 不会回收它）。
7. `cached_upload_empty_key_falls_back_to_untracked_upload` — 空 key 不共享、不登记、`release` → `NotCached`。
8. `cached_upload_counts_hits_misses_and_evictions` — 计数。
9. `renderer_upload_cache_wiring_source_guard` — 源码护栏：`upload` 不碰缓存；`upload_raw(true)` vs `upload_raw_fresh(false)`；`upload_cached` 顺序（空 key → acquire → admits → upload_raw_fresh → insert_new → delete_cached_slots）；`free_texture` 的 `StillReferenced | NotHeld => return`、`LastReference` 走 `delete_cached_slots([id])` 且 `return`、只有 `NotCached` 才 `slot.take()` + `free_slots.push(id.0)`；`delete_cached_slots` 不含 `free_slots.push`；`upload_raw_inner` 只有 `reuse_freed_slots` 才 pop `free_slots`；`clear_cached_textures` / `set_upload_cache_limits` 都经表并 `delete_cached_slots(trash)`；`update_texture` 在 `write_texture` 之前对 `is_cached` 返回 `false`。

### 4.2 desktop 无 GPU 测试（`apps/desktop/src/tex_cache.rs` 测试段）

* `resident_upload_cache_hits_after_scene_release_without_new_upload`（:836）— 用 `rt_gfx::{UploadCache, ReleaseOutcome, TextureId}` + fake sink（每真上传一次 `next_upload += 1`）：场景 A 上传 1 次 → `free_texture` 后 `StillReferenced(1)` 常驻 → 场景 B 同 key（大小写变体）再次 `upload_cached` 同一 id、`next_upload == 1`、`counters == (1, 1, 0)`；双场景共享 `refs 3→2→1`；多释放 `NotHeld`；`clear()` 后重新上传才 +1 且 id 不同。
* `gpu_cache_keys_match_cpu_keys_and_tan_frames_are_distinct`（:893）— 默认 key == `cache_key`（小写名）；显式 `Rgb555` → `name#tbm16=Rgb555` 且 != 默认；`tan_frame_gpu_key` → `pabtn03l.tan#tan0` / `#tan1` 互异、且都 != 按名 key；`entry_name_from_full_path`。
* `gpu_upload_points_use_upload_cached_source_guard`（:940，重写 docs/160 的旧护栏）— 逐函数体断言：`rat_layer::load_texture`、`title::load::{load_one, load_t32_with_header, load_tan_anim}`、`param_win::load_bar`、`auto_layer::load_one` + `drain_textures`、`page_cursor::load_one` + `drain_textures`、`menu::load_texture` + `MenuScene::release_gpu` 只走 `owned` + `owned.push(id)` 恰 2 处、`rewind_dialog` 同、`title::state::load_texture`、`title/cursor_layer`、`AdvScene::{push_overlay, push_background, render_portrait, push_buttons, push_cursor, push_place, push_choice, render_miniface}` 都含 `upload_cached` 且不含 `renderer.upload(`；背景 / 立绘 / 名条 / 小头像不含 `renderer.update_texture(`；`AdvScene::release_gpu` 用 `menu.release_gpu` 且 `page_cursor/auto_layer.drain_textures` → `clear_cached_textures` → `tex_cache::clear` 的顺序；`reset_presentation_for_new_adv_node` 先 drain 再替换；`title/mod.rs` 恰 4 处 `clear_cached_textures`，`OverlayBackToAdv` 不清，`OverlayToTitle` 清，两条 `StartAdv` 都清。

### 4.3 变异（全部已还原；`Select-String MUTATION crates/rt-gfx/src/renderer.rs` 计数 = 0）

| # | 变异 | 结果 | 记录 |
|---|---|---|---|
| A | `insert_new` 的 `refs: 2` → `refs: 1`（缓存不自持引用） | `cargo test -p rt-gfx --lib cached_upload`：**2 passed / 6 failed**（`resident_hit…` 在 `refs Some(2)` 处红；其余在 `release` 期望 `StillReferenced(1)` 实际 `NotHeld` 处红） | `_tmp/impl-gpu-resident-cache/mutation_A_no_self_ref.txt` |
| B | `trim` 的 `if entry.refs <= 1` → `if true`（忽略引用，连仍被持有的也删） | `cached_upload`：**7 passed / 1 failed**（`cached_upload_defers_eviction_of_entries_still_held_by_a_scene`：`live_len` left 2 right 3） | `_tmp/impl-gpu-resident-cache/mutation_B_evict_pinned.txt` |
| C | `clear` 的 `if entry.refs <= 1` → `if true`（清空时直接删仍被持有的） | `cached_upload_clear`：**0 passed / 1 failed**（trash 实际 `[1,2,3]`，期望 `[1,3]`） | `_tmp/impl-gpu-resident-cache/mutation_C_clear_pinned.txt` |

还原后：`rt-gfx --lib` 154 passed / 0 failed（`_tmp/impl-gpu-resident-cache/rt_gfx_lib.txt`）。

### 4.4 全量回归（2026-12-19 00:00 左右工作树；并行代理彼时仍在迭代）

| 命令 | 实测 |
|---|---|
| `cargo check -p desktop --bin desktop --tests` | **Finished, EXIT 0** |
| `cargo test -p rt-gfx --lib` | **154 passed / 0 failed**（`_tmp/impl-gpu-resident-cache/rt_gfx_lib.txt`；基线 149：本任务 6→9 净 +3，并行 input/window +2） |
| `cargo test -p desktop --bin desktop` | **1522 passed / 2 failed / 9 ignored**（`_tmp/impl-gpu-resident-cache/full_desktop_3.txt`；基线 1487 passed / 8 ignored）。**2 条 failed 均不属于本任务、与本任务对象（cache / upload）无关**：① `modes::adv::param_win::tests::real_close_button_hover_shows_psbtn00f_and_leave_restores_normal`（`param_win.rs:1275`：静帧 `scene.sprites().last()` 必须是 `psbtn00.t32` 常态贴图，实际 id 不等于 `1000+idx` —— sprite priority 排序 / 并行 rat_layer 改动）；② `modes::title::tests::real_saveload_slot_highlight_and_focus_clear_when_the_exit_fade_starts`（`title/tests.rs:7209`：`state.saveload_selected_for_test()` 期望 `None` —— 并行 `fix-selection-animation-binding` 的 clear_focus 语义 / 测试同步）。已于 00:02 前把这两条及归属报给 `lead`。 |
| 本任务模块定向测试 | `tex_cache::tests` **20 passed**（`_tmp/impl-gpu-resident-cache/desktop_tex_cache_tests.txt`）；`modes::title::load::tests` 6 passed；`modes::title::cursor_layer::tests` 11 passed；`modes::adv::rewind_dialog::tests` 13 passed；`modes::adv::auto_layer::tests` 5 passed；`modes::adv::page_cursor::tests` 9 passed；`modes::adv::param_win::tests` 29 passed / 1 failed（上面那条并行 hover 测试）；`modes::adv::menu::tests` 在最终全量 run 中全绿（并行代理改 `with_buttons_for_test` / `select()` Ready 门禁期间曾闪红 `escape_without_loaded_scene_is_swallowed`、`selection_wraps_at_both_ends`、`confirm_on_close_returns_close`，随后由其修复；本任务未改 `select()` / `handle()` 语义）。中途个别 `cargo test` 遇过 `LNK1104`（并行 cargo 占着同一个 `desktop-*.exe` 测试二进制）与并行代理瞬时编译错，重试即过。 |
| `cargo test -p desktop --test behavior_evidence --quiet` | **21 passed / 0 failed**（`_tmp/impl-gpu-resident-cache/behavior_evidence.txt`；**只运行，未改台账**） |
| `git diff --check` | 无本任务文件的 whitespace 报错（见 §8） |

## 5. 改动文件 / 函数 / 行号（交付时工作树；行号会随并行代理后续改动漂移）

| 文件 | 本任务 hunk |
|---|---|
| `crates/rt-gfx/src/renderer.rs` | `ReleaseOutcome` 四态（:64）；默认上限 + `upload_cache_bytes`（:79-:95）；`UploadCache` 常驻 LRU（:131-:390）；`TextureId` + `PartialOrd, Ord`（:59-61）；`Renderer.upload_cache` 注释（:802）；`upload_cached`（:1110）、`upload_raw` / `upload_raw_fresh` / `upload_raw_inner`（:1131-:1232）、`delete_cached_slots`（:1234）、`free_texture`（:1256）、`update_texture` 守卫注释（:1304）、诊断 getter（:1356-:1383）、`set_upload_cache_limits`（:1392）、`clear_cached_textures`（:1407）；测试（:3515-:3950，9 条） |
| `crates/rt-gfx/src/lib.rs` | 重导出 `upload_cache_bytes, ReleaseOutcome, UploadCache, DEFAULT_UPLOAD_CACHE_MAX_BYTES, DEFAULT_UPLOAD_CACHE_MAX_ENTRIES`（:101-104） |
| `apps/desktop/src/tex_cache.rs` | 模块文档（:15-:52 附近）；`gpu_cache_key`（:300）、`tan_frame_gpu_key`（:310）、`entry_name_from_full_path`（:318）；测试 helper `method_body`（:805）/ `between`（:817）+ 3 条测试（:836 / :893 / :940） |
| `apps/desktop/src/modes/title/load.rs` | `load_tan_anim` 帧 key + `enumerate`（:253-:275）；`tan_anims` 去重守卫（:603-:620）；`collect_texture_ids` 文档（:156-:172） |
| `apps/desktop/src/modes/adv/auto_layer.rs` | `drain_textures`（:225）；`load_one` 帧 key + `upload_cached`（:262-:270） |
| `apps/desktop/src/modes/adv/page_cursor.rs` | `drain_textures`（:237）；`load_one` 帧 key + `upload_cached`（:265-:272） |
| `apps/desktop/src/modes/adv/param_win.rs` | `load_bar` key + `upload_cached`（:539-:543） |
| `apps/desktop/src/modes/adv/menu.rs` | `MenuScene.owned`（:313-:317）；`MenuScene::release_gpu` 只走 `owned`（:338-:345）；`Menu.retired`（:632-:646）；`Menu::new` 初始化 `retired`（:667）；`close` 摘进 `retired`（:732-:739）；`close_with_renderer` + `flush_retired`（:749-:762）；`Menu::release_gpu`（:767）；`sync` 开头 `flush_retired`（:857-:859）；`load_menu` 的 `owned` 变量 + 两处 push（:1267-:1278、:1327）+ 结构体字面量 `owned`（:1368 附近）；`load_texture` 的 `upload_cached(name, …)`（:1438）；测试字面量的 `owned: Vec::new()`（:1698 / :2114 / :2212）与 `retired: Vec::new()`（:2097 等 5 处） |
| `apps/desktop/src/modes/adv/rewind_dialog.rs` | `DialogScene.owned`（:176-:180）；`DialogScene::release_gpu` 只走 `owned`（:200-:207）；`load_dialog` 的 `owned` 变量 + 两处 push（:678-:687、:721）+ 结构体 `owned`（:760 附近）；`load_texture` 的 `upload_cached(name, …)`（:811）；测试构造器 `owned: Vec::new()`（:852） |
| `apps/desktop/src/modes/title/cursor_layer.rs` | `texture()` 的 `upload_cached(resource, &surface)`（:428） |
| `apps/desktop/src/modes/title/state.rs` | `load_texture` 的 `upload_cached(name, &image.surface)`（:5030-:5065） |
| `apps/desktop/src/modes/title/mod.rs` | `clear_cached_textures()` 4 处：StartAdv 读档（:738）、StartAdv 新游戏（:751）、OverlayLoadSave（:1085）、OverlayToTitle（:1137）；`OverlayBackToAdv`（:1043 附近）不清 |
| `apps/desktop/src/modes/adv/mod.rs` | `reset_presentation_for_new_adv_node` 旧 `.tan` 帧 drain 进 `retired_textures`（:3814-:3824）；`push_overlay`（:8588-:8596）；`push_background`（:8738-:8752）；`render_portrait`（:8985-:9004）；`push_buttons`（:9128-:9133）；`push_cursor`（:9426-:9431）；`push_place`（:9514-:9529）；`push_choice`（:9674-:9678）；`render_miniface`（:9742-:9755）；`release_gpu`：`self.menu.release_gpu(renderer)`（:9832）、`page_cursor` / `auto_layer` drain（:9893-:9901 附近）、`renderer.clear_cached_textures()`（:9905）、`tex_cache::clear()` 注释（:9904-:9909） |
| `docs/163-GPU常驻LRU缓存与其余上传点接入.md` | 本文件 |

## 6. 并行代理与工作树

基线 `HEAD = 45c645b` 干净；本任务开工后，并行代理同时改了：

* ADV state-18 / type=5 恢复：`apps/desktop/src/adv_driver.rs`、`apps/desktop/src/modes/adv/mod.rs`（`AdvSession::start` 一带）、`apps/desktop/src/modes/adv/rat_layer.rs`、`apps/desktop/src/modes/title/{mod,state,tests}.rs`；
* map 精确点击：`apps/desktop/src/modes/map/mod.rs`、`crates/rt-gfx/src/input.rs`、`crates/rt-gfx/src/window.rs`（及其测试）；
* 杂项：`apps/desktop/src/modes/minimal.rs`、`apps/desktop/src/modes/interactive.rs`、`docs/161` / `docs/165` 等；
* `fix-selection-animation-binding`：`apps/desktop/src/modes/adv/menu.rs` 的 Entering 焦点 / `start_exit` clear_focus / `docs/167`（其 `select()` 的 Ready 门禁有一小段与本任务同一文件；本任务只改自己的 `owned` / `retired` / `release_gpu` hunk）。

`git diff` 中这些文件的其它 hunk 不属于本任务。交付时 `git status -s` 见 §8（未 commit / push / add）。

## 7. 未做 / 风险

1. **没有真机 GPU / 窗口验证**（任务硬约束：禁止启动任何游戏进程；`GA_shot` 对比未跑）。`Renderer` 的真 wgpu 资源生命周期只由纯逻辑表测试 + 源码护栏 + `cargo check` 保证；`delete_cached_slots` / `upload_raw_fresh` 在真设备上的行为未实测。**建议后续开窗跑一遍 title → ALBUM 放大 → 回 title → 新游戏 → 背景/立绘反复切换 → 回标题 → 再进 ADV，确认无 `wgpu` validation error、无黑图、无内存飙升。**
2. **估算字节**只是 RGBA8 像素（`w*h*4`），不含 `Texture` / `TextureView` / `BindGroup` / 驱动对齐 / 采样器等；上限 64 MiB 对应的真实显存占用可能略高。与 `tex_cache` 的 CPU 字节口径一致，便于对照。
3. **`retired` 条目不计入上限**：它们在 `by_key` 之外，已不可命中，但 GPU 槽位还在直到最后一个外部持有者释放；如果某场景长期持有（例如窗口级光标），这部分显存会持续占用到 `Renderer` drop。这是「不误删仍被持有的贴图」与「硬上限」之间不可避免的取舍；`cached_texture_live_count()` 可观察。
4. **漏释放会被永久 pin 住**：`refs` 只有调用方 `free_texture` 才减；漏一次则该条目无法被淘汰删除（只 `retired` 等释放），直到 `Renderer` 析构。`live_len()` 可诊断；本任务已补齐 menu / rewind / page_cursor / auto_layer 的释放配对，但无法在类型层强制「每次 acquire 恰好一次 release」。
5. **`Textures` Vec 只增不减**（不同 key 的历史上传次数）：因为「被删的 `TextureId` 永不复用」，缓存淘汰 / 清空只把槽位置 `None`，不回收下标。`Option<GpuTexture>` 的 `None` 槽很小（约一个指针大小），大量不同 key 的长会话（例如把全部立绘 / 背景 / 缩略图都看一遍，数百~数千）会留下等量 tombstones；显存本身已释放。若将来要回收下标，需要把 `TextureId` 改成带代际（generation）的句柄。
6. **缓存只在三个时机淘汰**：`insert_new`（未命中新上传后）、`set_upload_cache_limits`、`clear_cached_textures`。命中 / 释放不触发 `trim`（常驻集合在命中时不会变大；释放可能把 pinned 条目变 unpinned，但该 pinned 条目早已 `retired`，其删除由释放本身 `LastReference` 完成）。
7. **`update_texture` 对缓存句柄仍返回 `false`**：任何把 `upload_cached` 句柄塞给 `update_texture` 的旧逻辑都会每帧落到「free 旧 + upload 新 key」的回退（现在回退会命中同 key 同一 id、refs 先 -1 再 +1，不会重传，但会虚增 hits 计数；本任务已把 bg / place / face / portrait 四处原地覆盖改成按内容 key 的 `upload_cached`，不再有这条回退）。
8. **key 以「像素内容」为准的约定仍是调用方责任**：命中时不比较 `surf` 内容 / 尺寸。本任务所有 key 都带解码选项（默认就是小写名；非默认 `#tbm16=…`），`.tan` 帧带帧号，合成画布（`@portrait:`）带尺寸 + 前缀，1×1 遮罩带颜色 + 前缀；将来新增上传点必须同样遵守。
9. **`clear_cached_textures` 与 `tex_cache::clear` 不同步是设计**：CPU 缓存清空后 GPU 常驻缓存仍可能在（直到 teardown 清），不会悬挂 —— GPU 纹理是独立的 wgpu 资源，不依赖 CPU `Arc<Surface>`；`tex_cache` 的 CPU key 与 GPU key 同规则但生命周期各自独立。
10. `.tan` 多帧现在按 `名字#tan{帧号}` 常驻缓存（每帧一张 GPU 贴图）；换场后再次加载同一 `.tan` 可命中同一批 id、不再重传；`LoadedScene::collect_texture_ids` 的 `seen` 去重与「每帧 id 只对应一次 acquire」相容（帧 key 与按名 key 不碰撞）。**未**改 `.tan` 的解码路径（`Surface::decode` 直接解帧，不进 `tex_cache` CPU LRU）——仍是原有行为。
11. 既有的 docs/160 风险仍成立：`cached_texture_refs` / `cached_texture_key_count` 等是诊断接口，**不**是游戏逻辑依赖；`UpdateCache` 的 `counters` / `evictions` 是启发式诊断，不断言精确命中率。

## 8. 交付快照

`git status -s`（交付时工作树；`M`/`??` 里同一文件可能同时含并行代理 hunk；**未 commit / push / checkout / stash / add**）：

```text
 M apps/desktop/src/adv_driver.rs
 M apps/desktop/src/modes/adv/auto_layer.rs
 M apps/desktop/src/modes/adv/bg.rs
 M apps/desktop/src/modes/adv/menu.rs
 M apps/desktop/src/modes/adv/mod.rs
 M apps/desktop/src/modes/adv/page_cursor.rs
 M apps/desktop/src/modes/adv/param_win.rs
 M apps/desktop/src/modes/adv/place.rs
 M apps/desktop/src/modes/adv/rat_layer.rs
 M apps/desktop/src/modes/adv/rewind_dialog.rs
 M apps/desktop/src/modes/interactive.rs
 M apps/desktop/src/modes/map/mod.rs
 M apps/desktop/src/modes/minimal.rs
 M apps/desktop/src/modes/title/cursor_layer.rs
 M apps/desktop/src/modes/title/load.rs
 M apps/desktop/src/modes/title/mod.rs
 M apps/desktop/src/modes/title/state.rs
 M apps/desktop/src/modes/title/tests.rs
 M apps/desktop/src/tex_cache.rs
 M apps/desktop/tests/input_audit.rs
 M crates/rt-gfx/src/input.rs
 M crates/rt-gfx/src/lib.rs
 M crates/rt-gfx/src/renderer.rs
 M crates/rt-gfx/src/window.rs
 M docs/09-交接状态.md
 M docs/104-覆盖盘点-指令与场景.md
 M docs/107-Exit导演接线与eyecatch.md
 M docs/109-Exit4回标题与模式缺口盘点.md
 M docs/133-rat按钮焦点选中态通用修复-过场确认框.md
?? docs/161-ADV状态18残留-阻塞后同帧取指与多槽消息序.md
?? docs/162-type5读档直接回map-恢复不起播与淡出时序.md
?? docs/163-GPU常驻LRU缓存与其余上传点接入.md
?? docs/164-map精确点击命中与真窗口pointer-down-up.md
?? docs/165-杂项收尾-minimal排序-tan priority-过场注释与日志.md
?? docs/167-选中态与界面动画绑定-全按钮体检.md
```

**本任务（`impl-gpu-resident-cache`）自己改的文件**（其余均为并行代理）：

* `crates/rt-gfx/src/renderer.rs`、`crates/rt-gfx/src/lib.rs`
* `apps/desktop/src/tex_cache.rs`
* `apps/desktop/src/modes/adv/{mod.rs,menu.rs,rewind_dialog.rs,param_win.rs,auto_layer.rs,page_cursor.rs}`
* `apps/desktop/src/modes/title/{load.rs,cursor_layer.rs,state.rs,mod.rs}`
* `docs/163-GPU常驻LRU缓存与其余上传点接入.md`

其中 `adv/mod.rs`、`adv/menu.rs`、`title/{mod,state}.rs` 与并行代理同文件不同 hunk；`docs/161/162/164/165/167` 及上表其它 `M` 文件不是本任务产物。临时文件全部在 `_tmp/impl-gpu-resident-cache/`（未加入版本库）。
