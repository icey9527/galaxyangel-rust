# 146 — `.rat` 贴图解码缓存：去掉 `\RatShow` 换图 / 菜单 `.rat` 换屏的同步解码尖峰

- 基线：`HEAD = a07a4f1`（工作树干净）；`cargo test -p desktop --bin desktop` 基线 **1406 passed / 7 ignored**；`behavior_evidence` 21 passed。
- **没有启动任何游戏进程**（`GA_chs.exe` / `desktop*.exe` 一次都没跑）。全部测量在 `cargo test` 进程里完成（debug test profile，无 GPU、无窗口）。
- 临时目录 / 原始输出：`_tmp/impl-rat-decode-cache/`（`bench_after.txt`、`mutation.txt`、全量测试输出）。
- 未 commit / push / checkout / stash / add；台账由 lead 登记。
- 并行代理同时改着 `modes/map/*`、`adv_driver.rs`、`crates/rt-gfx`、`input_audit.rs`、`modes/adv/mod.rs`、`title/state.rs` 等；本文只记录本任务改动。`git status -s` 里的 `title/state.rs` 是另一条线的（docs/151），不是本任务。

## 0. 一句话结论

| 项 | 结论 |
|---|---|
| 尖峰在哪 | `\RatShow` → `RatLayer::load_into` 对每个贴图名调 `load_texture`：`Assets::read_path` + `Header::parse` + `Surface::decode` + `upload`；`pvscr00..03.rat` 四个不同 `rat_id` **共用同一张 `pveff00.t32`**，`same_rat` 只比 `rat_id`，换 id 就重解；`paiscrNN.rat`（1–15）共用 `paiwin.t32` 同理。title 菜单 `.rat` 换屏（`load_scene_with_assets` → `decode_one`）每次整张场景重解。 |
| 修法（最小且安全） | 新增 `apps/desktop/src/tex_cache.rs`：**进程级有界 LRU 缓存已解码的贴图**（`Arc<CachedImage>`，内含 `Arc<fmt_image::Surface>` + 头元数据）。键 = 贴图名 ASCII 小写。命中时**不再 `read_path` / `Header::parse` / `Surface::decode`**，只剩各场景自己的 `renderer.upload`。 |
| 所有权 | 缓存**不持有任何 `TextureId`**。每个 `RatScene` / `LoadedScene` 照旧自己 `upload`、自己 `drain_textures() → renderer.free_texture(id)`；`free_texture` 动不到缓存，缓存淘汰（`Arc` 归零）也动不到在用的 GPU 贴图。见 §2。 |
| 效果（真资产、debug、无 GPU） | `pvscr00` 第一次 load **21.09 ms** → 第二次 **0.19 ms**；`pvscr01..03` 首次 load 即 **0.09 ms**（命中共享的 `pveff00.t32`）。`paiscr01` 34.89 → 0.20 ms；`paiscr02` 22.03 → 0.16 ms（`paiwin.t32` 已是命中，只解 `paitm02.t32`），后续 `paiscr03..15` 首次 load 13.5–20.1 ms、二次 0.15–0.22 ms。见 §4。 |
| 未做 | GPU 上传结果（`TextureId`）缓存 / 跨场景 GPU 纹理引用计数；`.tan` 动画帧；`page_cursor` / `auto_layer` / `ui_buttons::load_surface` / `param_win::load_bar` 等零散解码点；预加载/后台线程；release 构建与真机截图。见 §7。 |

## 1. 定位（改前）

| 位置 | 原行为 |
|---|---|
| `crates/rt-rat-scene/src/lib.rs` | 纯函数计划层（`plan_frame*`），**不**读文件、不解码、不持有贴图；本任务不动。 |
| `apps/desktop/src/modes/adv/rat_layer.rs` `load_texture` | `read_path(name)` → `Header::parse` → `Surface::decode` → `renderer.upload(&surface)`；`origin` 从原始字节 `[0x0C..0x14]` 取。`load_into` / `scene_from_rat` 每个贴图名各调一次。 |
| 同文件 `RatLayer::show` / `same_rat` | 只在 `scene.is_some() && slots[idx].rat_id == rat_id` 时不重载；**换 id 同一槽就重新 `load_into`**。`pvscr00..03` 是 80/81/82/83 四个 id → 每次都解 `pveff00.t32`。 |
| 同文件 `scene_from_rat` | 章节标题卡 `chapter_card.rs:327`、过场 `eyecatch_scene.rs:551`、参数窗 `param_win.rs:804/833` 用；同样走 `load_texture`。 |
| `apps/desktop/src/modes/title/load.rs` `decode_one` / `load_one` / `load_scene_with_assets` | title 菜单换屏：`PendingJump` → `apply_pending` → `load_scene_cached`（只复用 `Assets` 句柄，**没有**贴图缓存）→ 每张静态贴图重新 `read_path + decode` + `upload`；`decode_origin_for_rat` 还再 `read_path` 一次取两个 origin 字节。 |
| `apps/desktop/src/modes/adv/menu.rs` `load_texture`、`rewind_dialog.rs` `load_texture` | 暂停菜单 / 回跳确认框各自一份同样的 `read_path + decode + upload`（`pqscr00.rat` 等）。 |
| `paiscrNN` | `ADV_RAT` 表（`adv_rat.tbl`，`RatTable::lookup`）里的序号 1–15：`paiscr01..05, paiscr07..11, paiscr13..15`（表内文件名见 §4 表）；不是 title 文件。 |

## 2. 方案与所有权

### 2.1 缓存什么

`apps/desktop/src/tex_cache.rs`（新文件，`main.rs:59 mod tex_cache;`）：

```rust
pub(crate) struct CachedImage {
    pub surface: Arc<fmt_image::Surface>, // 统一 RGBA8，960×128 等
    pub width: u32, pub height: u32,      // 头 +0x14/+0x18
    pub priority: u32,                    // 头 +0x08（title 用）
    pub additive: bool,                   // 头 +0x04 status & 2
    pub origin: (i32, i32),               // 头 +0x0C/+0x10 = pos_x/pos_y（t32 对齐 + title 原点）
}

pub(crate) struct DecodedTextureCache {             // 有界 LRU（HashMap + 逻辑时钟 last_used）
    entries: HashMap<String, Entry>,                // 键 = 贴图名 ASCII 小写
    max_entries: usize, max_bytes: usize,           // 默认 64 条 / 64 MiB
    bytes: usize, clock: u64, hits: u64, misses: u64, evictions: u64,
}
```

- **入口**：`decode_image_into(&mut cache, assets, name)`（可注入独立缓存，测试/基准）；生产用进程级单例 `decode_image(assets, name)`（`OnceLock<Mutex<DecodedTextureCache>>`，默认 64 条 / 64 MiB）。
- **未命中**（`decode_uncached`，`tex_cache.rs:233`）：`read_path` → `Header::parse` → `Surface::decode`，报错文案与改前两处逐字一致（`容器里找不到它（…）` / `头解析失败：…` / `像素解码失败：…`）。**错误不缓存**。
- **命中**：`Arc::clone` 直接返回；`hits += 1`、更新 `last_used`。`misses` 只计真正走了 decode 的次数；`evictions` 计条数/字节上限淘汰。
- **淘汰**：每插一项后 `while len > max_entries || bytes > max_bytes` 去掉 `last_used` 最小者；单张就超过 `max_bytes` 或上限为 0 时**不缓存**（照常返回，不撑破预算）。同键重插会替换旧项，字节只计一次。
- **键**：贴图名小写（`PVEFF00.T32` 与 `pveff00.t32` 同一项）；`.prm` / `.tan` 不是静态贴图（`rat_layer::NON_TEXTURE_EXTENSIONS`），不进缓存。
- **`.tan`**：title `decode_one_in` 仍按原逻辑从 `bytes[0x40..]` 解嵌入首帧（它不是 T32/TBM 头，且 `load_tan_anim` 另有逐帧路径）；**不进**本缓存。rat 侧本来就把 `.tan` 当非贴图跳过。

### 2.2 所有权：与 `free_texture` 的关系（关键约束）

```text
DecodedTextureCache（进程级，CPU）
  └─ Arc<CachedImage> ── Arc<Surface>           ← 只有像素与头元数据，**没有 TextureId**
RatScene / LoadedScene（每个场景自己一份）
  ├─ ids: Vec<Option<TextureId>>                ← 每次 load 都自己 renderer.upload(&surface) 得到的新句柄
  ├─ variants: BTreeMap<..., TextureId>         ← 变体同样自己 upload
  └─ drain_textures() / free_texture(id)        ← 只回收自己这一份句柄
```

1. 缓存里**没有** `TextureId` 字段（类型上保证）：`sprites()` / `drain_textures()` / `flush_gc()` 对一个场景 `free_texture(id)` 时，缓存的 CPU 像素不受任何影响。同一张贴图被多个槽 / 场景显示时，每个场景各自上传一份 GPU 纹理、各自释放，**互不引用**。
2. 缓存淘汰只丢缓存持有的 `Arc`；若调用方正在 `upload`（持有 `Arc<CachedImage>`），`Arc` 会把它保活到调用方释放，不存在悬空（测试 `real_cache_eviction_does_not_break_in_use_surface` / `lru_evicts_least_recently_used_and_holder_keeps_surface_alive`）。
3. 不存在「缓存持有 GPU 贴图被某槽 GC 释放」的路径 —— 因为缓存从不持有 GPU 贴图。这是选择「解码结果缓存」而不是「GPU 纹理引用计数缓存」的原因：改动面小、无生命周期耦合。
4. **清理**：`AdvScene::release_gpu`（`modes/adv/mod.rs:9430`，ADV 会话收尾）与 `windowed_game` 在 `app.run()` 返回后（`modes/title/mod.rs:1293`，窗口关闭/进程退出）调 `tex_cache::clear()`，清掉全部 CPU 像素（有界内存，最多 64 MiB）。
   - **有意不在** `title::SceneState::release_gpu` 里清：`PhaseTransition::OverlayBackToAdv`（`title/mod.rs:1018`）也会调它，而挂起的 ADV 会话随后继续使用同一张缓存；在那里清只是把刚预热的条目丢掉（正确性不受影响）。窗口退出路径已覆盖纯 title 会话。
5. **相对原版**：原版没有这层 CPU 缓存（每个 `CGObj` 自己持有贴图对象、`CloseGObj` 才释放）。这是为了消除「同一资源重复解码」的**工程差异**，不改变原版时序/绘制/状态机：`RatScene` 的 tick、`\RatShow` 的 `SetEffect(1)`、`same_rat` 的「同 id 不重载只重置」等逻辑**一行没改**。第 ③ 方向检查：`cache` 关键字此前在 `rat_layer.rs` / `title/load.rs` 不存在；本差异已登记在此。

## 3. 改动的文件 / 函数 / 行号

| 文件 | 位置 | 改动 |
|---|---|---|
| `apps/desktop/src/tex_cache.rs`（新） | 全文件（`CachedImage:55`、`DecodedTextureCache:96`、`decode_uncached:233`、`decode_image_into:251`、`decode_image:270`、`peek:276`、`with_cache:286`、`clear:292`；测试 `mod tests` 14 条） | 缓存实现 + 单测/真资产测/基准无关（基准在 rat_layer） |
| `apps/desktop/src/main.rs` | `:59 mod tex_cache;` | 模块声明 |
| `apps/desktop/src/modes/adv/rat_layer.rs` | `fn load_texture:685` | `read_path+Header::parse+Surface::decode+origin 字节` → `tex_cache::decode_image`；`origin` 仅 `t32` 取 `img.origin`（与原来 `bytes[0x0C..0x14]` 同源）；`renderer.upload(&img.surface)` 不变 |
| 同上 | `fn resolve_texture_in:720`（`#[cfg(test)]`） | 无 GPU 的同一前一半（扩展名过滤 + `decode_image_into`），给测试/基准用 |
| 同上 | 测试 `real_pvscr_shared_texture_decodes_once_across_four_rat_ids:3776`、`real_paicr_shared_window_hits_but_item_textures_stay_distinct:3809`、`real_cache_eviction_does_not_break_in_use_surface:3849`、`real_drain_textures_hands_out_scene_ids_without_touching_decode_cache:3878`、`#[ignore] rat_decode_cache_bench:3905` | 新增 4 条真资产单测 + 1 条基准 |
| `apps/desktop/src/modes/title/load.rs` | `fn decode_one:262` → 拆 `fn decode_one_in:271`；`decode_origin_for_rat:324`；`fn load_t32_with_header:374`；测试 `title_decode_one_reuses_cached_surface_across_scene_loads:805` | 静态贴图走 `decode_image`（生产）/ `decode_image_into`（测试注入）；`.tan` 保持原解析；`decode_origin_for_rat` 先 `tex_cache::peek` 取 `img.origin`（命中后不再重读容器）；`load_t32_with_header` 也走缓存；返回类型 `Surface` → `Arc<Surface>`（旧断言取 `.width/.pixels` 经 `Deref` 不变） |
| `apps/desktop/src/modes/adv/menu.rs` | `fn load_texture`（`:1292` 调用处） | 暂停菜单贴图走 `tex_cache::decode_image` |
| `apps/desktop/src/modes/adv/rewind_dialog.rs` | `fn load_texture`（`:750` 调用处） | 回跳确认框贴图走 `tex_cache::decode_image`（`priority` 取自同一缓存项） |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvScene::release_gpu` `:9430` | 末尾 `crate::tex_cache::clear();`（1 行 + 3 行注释；该文件另有并行代理改动，行号以当前树为准） |
| `apps/desktop/src/modes/title/mod.rs` | `windowed_game` `:1293` | `app.run()` 返回后 `crate::tex_cache::clear();` |
| `docs/146-…md`（新） | — | 本文 |

> 没有修改 `crates/rt-rat-scene/*`（纯函数层）、`crates/rt-gfx`、`adv_driver.rs`、`input_audit.rs`、`modes/map/*`；没有新增 `InputEvent::*` 行。

## 4. 热路数据（真资产、debug test profile、无 GPU）

命令：`cargo test -p desktop --bin desktop rat_decode_cache_bench -- --ignored --nocapture --test-threads=1`
（原始：`_tmp/impl-rat-decode-cache/bench_after.txt`）。基准口径：**同一张共享缓存**从空开始，对每个 rat 号做两次「`RatLayer::prepare`（读 `.rat`+解析+列名）+ 对全部贴图取 `resolve_texture_in`（未命中 = `read_path + Header::parse + Surface::decode`；命中 = 查表 `Arc::clone`）」，**不含 `renderer.upload`**。load1/load2 单位 ms。

| rat 号 | 文件 | load1（ms） | load2（ms） | 贴图 |
|---:|---|---:|---:|---|
| 80 | pvscr00.rat | **21.092** | **0.187** | pveff00.t32 |
| 81 | pvscr01.rat | 0.094 | 0.084 | pveff00.t32（命中 80 的缓存） |
| 82 | pvscr02.rat | 0.093 | 0.093 | pveff00.t32（命中） |
| 83 | pvscr03.rat | 0.086 | 0.081 | pveff00.t32（命中） |
| 1 | paiscr01.rat | **34.894** | **0.197** | paiwin.t32, paitm01.t32 |
| 2 | paiscr02.rat | 22.029 | 0.155 | paiwin.t32（命中）, paitm02.t32 |
| 3 | paiscr03.rat | 20.052 | 0.163 | paiwin.t32（命中）, paitm03.t32 |
| 4 | paiscr04.rat | 16.753 | 0.157 | paiwin.t32（命中）, paitm04.t32 |
| 5 | paiscr05.rat | 17.622 | 0.152 | paiwin.t32（命中）, paitm05.t32 |
| 8 | paiscr07.rat | 14.491 | 0.162 | paiwin.t32（命中）, paitm07.t32 |
| 9 | paiscr08.rat | 13.520 | 0.156 | paiwin.t32（命中）, paitm08.t32 |
| 10 | paiscr09.rat | 18.402 | 0.149 | paiwin.t32（命中）, paitm09.t32 |
| 11 | paiscr10.rat | 14.056 | 0.152 | paiwin.t32（命中）, paitm10.t32 |
| 12 | paiscr11.rat | 18.900 | 0.159 | paiwin.t32（命中）, paitm11.t32 |
| 13 | paiscr13.rat | 15.829 | 0.224 | paiwin.t32（命中）, paitm13.t32 |
| 14 | paiscr14.rat | 19.529 | 0.150 | paiwin.t32（命中）, paitm14.t32 |
| 15 | paiscr15.rat | 17.100 | 0.149 | paiwin.t32（命中）, paitm15.t32 |

`cache: entries=15 bytes=2994100 hits=45 misses=15 evictions=0`（60 次取图，15 次真解码：1 张 pveff00 + 1 张 paiwin + 13 张 paitmNN）。

**读法 / 口径**：
- **改前**：每个 rat 号每次 load 都付上表「load1」那一列（80/81/82/83 各 ≈ 自己那份 read+decode ⇒ docs/142 的 27.6–31.5 ms/次 ×4；paiscr 每号都重解 paiwin + 自己 paitm）。**改后**：每个贴图名只在进程内第一次出现时付 load1；其余是 load2 量级（≈ 0.08–0.22 ms，主要是 `prepare` 的 `.rat` 读+解析，说明书里 `prepare avg 0.086–0.18 ms` 一致）。
- 上表 load1 是**当前机器当前次**的实测（与 docs/142 的 27.6–31.5 ms 同量级、有系统噪声）；load2 的 0.15–0.22 ms 含两次 `prepare`（每轮一次），纯 `resolve_texture_in` 命中约 0.001 ms 量级。
- **不含 `renderer.upload`**（GPU 上传需要窗口；没有开游戏进程）。所以本修复去掉的是 CPU 的 `read_path + decode` 尖峰；每次新场景的 `upload` 仍会同步发生 —— 见 §7 未做。
- 基准测的是 `resolve_texture_in`（与生产 `load_texture` 共用 `tex_cache::decode_image_into` / `decode_image`）；生产 `load_texture` 多的一步只有 `renderer.upload(&img.surface)`。

## 5. 测试

### 5.1 新增（无 GPU）

`tex_cache::tests`（14 条，纯逻辑 + 真资产）：
- 纯逻辑：`same_key_decodes_once_and_returns_same_arc`（decoder 只调一次、`Arc::ptr_eq`、`misses=1 hits=1`）、`key_is_case_insensitive`、`different_keys_decode_separately`、`lru_evicts_least_recently_used_and_holder_keeps_surface_alive`（淘汰 b 后调用方手里的 `Arc` 仍 16 字节有效）、`byte_budget_evicts_and_accounting_stays_exact`、`oversized_image_is_not_cached`、`zero_capacity_is_a_passthrough`（= 关缓存的等价形态）、`errors_are_not_cached`、`reinserting_same_key_replaces_and_accounts_bytes_once`、`clear_drops_entries_and_next_lookup_decodes_again`。
- 真资产（无 `D:\ga\Dat` 时整条 `return` 跳过）：`real_pveff00_second_decode_hits_cache_and_keeps_pixels`（960×128、`Arc::ptr_eq`、`hits+1`、大小写变体命中）、`real_different_textures_are_distinct_and_correct`（pveff00 960×128 vs ptbase.tbm 640×480、priority/additive/origin 与 `Header::parse` 一致）、`real_missing_texture_is_an_error_not_cached`、`global_decode_smoke`（进程级 `decode_image` 冒烟：尺寸正确、第二次不 miss）。

`modes::adv::rat_layer::tests`（4 条真资产 + 1 条 `#[ignore]` 基准）：
- `real_pvscr_shared_texture_decodes_once_across_four_rat_ids`：真 `pvscr00..03.rat` 的 `collect_textures` → `resolve_texture_in`；四张的 `pveff00.t32` 同一 `Arc`，`misses/hits/entries == (1,3,1)`。
- `real_paicr_shared_window_hits_but_item_textures_stay_distinct`：真 `prepare(1)`/`prepare(2)` 的 `paiwin.t32` 命中同一 `Arc`，`paitm01.t32` ≠ `paitm02.t32`；`misses=3 hits=2`（含重复取 paiwin）。
- `real_cache_eviction_does_not_break_in_use_surface`：条数上限 1：解 pveff00 后解 paiwin 把它淘汰，调用方手里的 `held` 仍 960×128/491520 字节且下次重新解码尺寸正确；`evictions=1 misses=3`。
- `real_drain_textures_hands_out_scene_ids_without_touching_decode_cache`：`scene_for_test("pvscr00.rat")`（假 `TextureId(1000)`）`drain_textures()` 交出恰一个 id、再调为空、场景 `hidden`；随后缓存取 `pveff00.t32` 仍 `Arc::ptr_eq` 且像素完整（声明：缓存不持有 TextureId）。
- `#[ignore] rat_decode_cache_bench`：§4 的基准。

`modes::title::load::real_title_texture_tests`（1 条真资产）：
- `title_decode_one_reuses_cached_surface_across_scene_loads`：`decode_one_in(&mut 独立 cache, "ptbase.tbm")` 两次 → `Arc::ptr_eq`、640×480、`misses/hits/entries=(1,1,1)`；`ptbtn00.t32` 182×30 各自不同 Arc；缓存项 origin 与 `decode_origin_for_rat` 单读字节一致；`.prm` 仍 `None`；`.tan`（`pxbtn01.tan`）不进缓存、不计 miss。

**未删任何旧断言**；旧测试全部按原样通过（`decode_one` 返回 `Arc<Surface>` 经 `Deref` 兼容 `.width/.pixels`）。

### 5.2 变异（关缓存 → 红）

原始输出：`_tmp/impl-rat-decode-cache/mutation.txt`。做法：临时把 `DecodedTextureCache::get_or_insert_with` 里的命中分支（`if let Some(hit) = self.get(&key) { return Ok(hit); }`）注释掉（未命中后仍 `insert`，即「每次都重新 decode，不查缓存」），跑：

`cargo test -p desktop --bin desktop -- real_pvscr_shared real_pveff00_second real_paicr_shared real_cache_eviction real_drain_textures_hands title_decode_one_reuses same_key_decodes different_keys_decode lru_evicts byte_budget clear_drops reinserting`

结果 **5 passed / 7 failed**（7 条红）：
- `real_pvscr_shared_texture_decodes_once_across_four_rat_ids`：`pvscr01.rat:pveff00.t32 必须命中同一个缓存项（同一 Arc）`
- `real_paicr_shared_window_hits_but_item_textures_stay_distinct`：`paiwin 第二次取必须命中缓存`
- `real_drain_textures_hands_out_scene_ids_without_touching_decode_cache`：`drain/free_texture 只回收场景句柄，缓存里的解码结果必须还在`
- `title_decode_one_reuses_cached_surface_across_scene_loads`：`第二次取 ptbase.tbm 必须命中缓存（同一 Arc）`
- `real_pveff00_second_decode_hits_cache_and_keeps_pixels`：`第二张共用 pveff00 的 .rat 必须命中缓存`
- `same_key_decodes_once_and_returns_same_arc`：`二次解码必须返回缓存里同一个 Arc`
- `lru_evicts_least_recently_used_and_holder_keeps_surface_alive`：`Arc::ptr_eq(&a, &a_again)` 失败

恢复命中分支后重跑同组 → **19 passed / 0 failed**（`_tmp/impl-rat-decode-cache/targeted_after_restore.txt`）；`grep MUTATION apps/desktop/src/tex_cache.rs` 无残留。

## 6. 全量验证

| 命令 | 结果 |
|---|---|
| `cargo test -p desktop --bin desktop` | **1425 passed; 0 failed; 8 ignored**（`running 1433 tests`；59.32 s）。基线 1406/7 + 本任务新增 19 passed + 1 ignored（`rat_decode_cache_bench`） = 1425/8。原始：`_tmp/impl-rat-decode-cache/full_desktop_after.txt` |
| `cargo test -p desktop --test behavior_evidence` | **21 passed; 0 failed; 0 ignored**（33.75 s）。只跑不改。原始：`_tmp/impl-rat-decode-cache/behavior_evidence.txt` |
| `cargo test -p desktop --test behavior_evidence print_behavior_summary -- --nocapture` | 扫描 180 个 `.rs`、217 处键鼠映射（179 个位置）；台账 213 条（有证据 152 / 未验证 61）；非行为位置 17 处。**missing 清单：空**（`behavior_locations_are_real` / `evidence_citations_are_real` / `scanned_sites_are_all_registered` 全绿 ⇒ 没有「台账写了但代码不在 / 行号漂移 / 新扫描站点未登记」）。**新扫描行：0**（本任务没有新增 `InputEvent::*`、没有新增键鼠映射分支）。原始：`_tmp/impl-rat-decode-cache/behavior_evidence_summary.txt` |

> 注：全量跑完后 `git status` 里另有并行代理的 `title/state.rs`、`title/tests.rs`、`docs/151`、`adv/mod.rs` 的 `tmp_choice_latch_scan` 等改动，不是本任务；本任务恢复变异后只重跑了上表同组 19 条（全绿），未再重跑全量（源码与全量时的本任务部分逐字相同）。
>
> 收尾时又给 `tex_cache.rs` 的纯诊断/测试接口（`CacheStats` / `len` / `bytes` / `stats`）加了 `#[allow(dead_code, reason = "诊断/测试接口")]`（只为消掉非 test 构建的 dead_code 警告，无行为变化）。之后 `cargo check -p desktop --bin desktop --tests` 重新 **Finished**（tex_cache 无警告）。
>
> **收尾时的全量重跑（并行树在动）**：`cargo test -p desktop --bin desktop` 又跑了一次（`_tmp/impl-rat-decode-cache/full_desktop_final.txt`）→ **1406 passed; 21 failed; 8 ignored**。21 条失败全部落在**并行代理的作用域**（不在本任务改的 8 个文件里）：`modes::adv::*` 的源码结构守卫（`函数体必须能定位到结尾` / `` `AdvScene::new` 包装器必须存在 `` / `菜单 tick 调用点必须还在` 等，均在 `adv/mod.rs` 内含 `include_str!("mod.rs")` 的测试）13 条、`modes::map::tests::*` 7 条（`map/mod.rs` 正在改的 Tab/焦点/块切换行为，如 `next：从 -1 起 → 0 禁用 → 1`）、`modes::title::tests::overlay_back_to_adv_forwards_the_dialog_result_to_the_suspended_adv` 1 条（源码字符串守卫 `adv_src.contains("pub(crate) fn on_overlay_dialog_result…self.0.on_overlay_dialog_result(result);")`，`adv/mod.rs` 该包装器被并行代理改了）。期间还两次遇到并行代理半改导致的编译错误（`map/mod.rs` 的 `apply_block` / `MapSprite.alpha`、`adv_driver.rs` 的 `sync_vm_read_clock`、`InputEvent::Tab/BackTab`），与本次改动无关；等它们落定后再次 `Finished`。**本任务相关的 19 条定向测试 + 4 条旧 `rat_layer` 测试在全绿快照（1425/8）与恢复变异后的定向重跑中均为 ok。**

## 7. 未做 / 边界（如实）

1. **GPU 上传缓存 / 预加载未做**：命中缓存后仍每次 `renderer.upload(&surface)`（GPU 上传成本未能无窗口测量）。如果真机 `upload` 仍构成尖峰，下一步是在 `rt-gfx` 加 `TextureId` 引用计数 / 跨场景纹理表，再把 `RatScene::drain_textures` 的 `free_texture` 改为递减引用计数；本轮未动 `rt-gfx`（也有并行代理在改它）。
2. **`.tan` 动画帧**（`load_tan_anim` / `decode_one_in` 的 `.tan` 分支）未缓存：它是多帧、另有 `fmt_tan` 解析，不是本次 `pveff00.t32` / `paiwin.t32` 尖峰来源。
3. **其它零散解码点未接入**（仍各自 `read_path + decode`）：`adv/page_cursor.rs`、`adv/auto_layer.rs`、`adv/ui_buttons.rs::load_surface`（仅调试预览）、`adv/param_win.rs::load_bar`（小柱块 T32）、`title/state.rs` 内部 `load_texture`（槽位文字贴图）、`adv/portrait.rs` / `face.rs` / `place.rs` / `bg.rs` 等。全局缓存已就绪，后续把各自的 `Surface::decode` 换成 `tex_cache::decode_image` 即可共享。
4. **没有做后台预加载**：首次命中仍同步解码（这是原始行为）；本修复只消除「同一贴图名重复解码」。
5. **缓存容量选择**：64 条 / 64 MiB（单张 960×128 ≈ 0.49 MiB、640×480 ≈ 1.2 MiB；实测 15 张共用贴图合计 2.99 MB）。未做运行时自适应/统计上报（`tex_cache::stats()` 可查）。
6. **release 构建未测**；**真机 / `GA_SHOT_DIR` 截图未做**（按任务约束未启动任何游戏进程）；`upload` 与 GPU 侧成本未测。
7. **`Free` 语义 / 原版对照**：原版无此缓存；`same_rat` 只比 `rat_id` 的语义未改（同 id 复用仍不重传，换 id 重新 `RatScene::new` 但贴图走缓存）。
8. **多代理并行**：`apps/desktop/src/modes/adv/mod.rs` 的 `release_gpu` 加了 1 行 `tex_cache::clear()`，若该文件被其他代理重排，行号请以 `grep -n tex_cache` 为准。

> **后续（docs/160，2026-12-18）**：本条「GPU 上传缓存 / refcount 未做」已被 docs/160 部分实现：`Renderer::upload_cached(key, surface)` 活跃共享表 + 引用计数（`.rat` 的 `load_texture` 与 title 的 `load_one`/`load_t32_with_header` 已接；释放即删、并非常驻 LRU；其余上传点仍走旧 `upload`）。
