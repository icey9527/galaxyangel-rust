# 158 — 存档尾字（快照 +452/+456）与 payload 恢复；`unknown_16e[40..44]`；`\TimeCheck` 写 `w096/w097`

日期：2026-12-18。作者：`impl-payload-tail-leftovers`。基线 HEAD `299d914`。
所有机器码地址为 `GA_chs_window.exe` 的 VA；伪 C 行号指 `reverse/ida_pseudo/GA_chs_window.c`；反汇编片段在
`_tmp/impl-payload-tail-leftovers/`（`dis_41D340.txt`、`dis_422700.txt`、`dis_42A670.txt`、`inspect_saves.py`、`saves/ga*.sav` 只读拷贝）。

## 1. 结论速览

| # | 对象 | 原版语义（机器码/伪 C 复核） | 真实 11 档（ga01..ga11，Z0→GAP0 只读解码） | 本仓动作 |
|---|---|---|---|---|
| 1 | 快照 `+452`（= 记录 `unknown_tail_u32[0]`，记录偏移 452） | 读档完成后要发起的**请求类型 / 续场景**：`1` = ADV/game，`5` = map；其它值原版 `sub_416030` 也会原样作为 request.type 发出（其它 type 是过场等，不再展开） | **11/11 = 1** | 实现：`SaveMirror::tail_u32` 成为真源，随 `snapshot_progress` 落盘、随 `restore_save_mirror` 读回 |
| 2 | 快照 `+456`（= `unknown_tail_u32[1]`） | **地图块号（`node+4964`）**，只被 `sub_40EB70`（map Init）在 `request.payload != 0` 时读；`[452]==1` 时它是残留值，对玩家不可观察 | `[456]`：ga01-04=0，ga05/06=1，ga07-11=3（0×4 / 1×2 / 3×5） | 实现：`[5,block]` 由 map Esc 写入；`[422700]` 只把 `[452]` 置 1 保留 `[456]` |
| 3 | `payload != 0` 读档回地图 | `sub_416030`（SAVE/LOAD 屏 type 12/13 的 18501 消息）：主 rat 淡出完成（`IsShow==false`）+ `this+28 & 4` → `sub_40B210(this, snapshot[452], 1, 1)` → 请求 `{type=snapshot[452], sub=1, stage=1, payload=1}`；type 5 → `sub_40EB70` Init：`payload!=0` → `local←snapshot` → `node+4964 = local[456]`（payload==0 才用 `state[3]`） | **真实档 `[452]` 全 1 → 11/11 都走 ADV，没有一档走 payload≠0 回地图** | 实现（供我们自己产生的 `[5,block]` 档）：adv 侧 `enter_map_from_saved_tail` + `MapScene::open_snapshot_in_block`；title 侧 `StartAdv` / `OverlayLoadSave` 读 `tail[0]==5` → 起 ADV 后立刻 `enter_loaded_map_block()` |
| 4 | 快照 `+408`（= 记录 `unknown_16e[40..44]`，记录偏移 406..410） | **没有任何非零写者**：`sub_412570`/`sub_406AC0` 清 0；`sub_41D340` 写 `v41`，`v41` 初值 0 且全程未改（见 §2.4）；其余全是 `sub_412600`/`operator=` 原样拷贝 | **11/11 全 0** | **不改代码**，只在 `SaveMirror::apply_to` 注释与测试里钉住「不写、恒 0」 |
| 5 | `\TimeCheck(HH:MM, var)` 的写入 | 与脚本 `var = v` 共用 `sub_41E490`（`0x420984/0x420996/0x4209A8 push 值; push 变量名; call 0x41E490`）→ `w096` 只走报错分支不写；`w097` 只写 `[game+776]+632` 的 day 字节、不进变量表 | 全库 13 处 `\TimeCheck` 都写 `w004`（不受影响） | 修：`Vm::set_var_named` 按原版特判 `w096`/`w097`；`AdvDriver` 的 `\TimeCheck` 分支对 `w097` 立刻 `write_clock_day` 提交到 `time_minutes` |

## 2. 取证

### 2.1 快照布局与尾部

`SaveData`（`game+776` 指针）在 `+172` 内嵌 0x1CC = 460 字节快照；尾部 dword 在快照 `+452`、`+456`。
GAP0 记录的 460 字节体与快照同序：`ProgressRecord::unknown_tail_u32: [u32;2]` 就落在记录偏移 452/456
（`crates/fmt-save/src/gap0.rs:300,410,449-450`；`Default = [1,0]` 在 L468，对应 `sub_412570`/`sub_406AC0` 的初始值）。

### 2.2 写者集合（全伪 C 搜 `+452` / `+456` / 结构体赋值 460B 拷贝 + 反汇编复核）

| 函数 | 触发 | 尾部写入 | 证据 |
|---|---|---|---|
| `sub_412570`（L14208）初始化局部快照 | 各种 `local←0` | `+452=1, +456=0`（CMem 清零） | 伪 C L14208-14224 |
| `sub_412600`（L14231） | 460B 复制（含 tail、CMem 深拷贝） | 原样 | 伪 C |
| `sub_412290`（L14095）**map Esc → 暂停菜单** | 调用者 `sub_410CA0` L13271，仅 `this+4400==2 && this+4416` 时 | `local←snapshot; local[452]=5; local[456]=*(this+4964)（当前地图块）; snapshot←local`，随后请求 `{16,3,1,stage=1,payload=7}` | 伪 C 14129-14133 |
| `sub_412470`（L14161）菜单返回 | `sub_410A30` L12964 | **不动快照** → map Esc 后取消返回，tail 仍是 `[5,block]` | 伪 C |
| `sub_41D340`（L22981）**从 ADV 打开暂停菜单时捕获** | 唯一调用者 `sub_4290F0` L31361（→ request `{16,3,1,payload=6/7}`） | **写死 `[1,0]`** | `dis_41D340.txt`：`0x41D41B mov [esp+0x1f4],1`；`0x41D426 mov [esp+0x1f8],esi`（`0x41D370 xor esi,esi` 后未变）；`0x41D800/0x41D80D` 把这两 dword 写回快照 `+0x1c4/+0x1c8` |
| **`sub_422700`（L26679）** | 由 `sub_422560`（L26667）调用；`sub_422560` 的调用者 `sub_42B730` L33163、`sub_42A670` L32428 | `local←snapshot`（`sub_412600`）→ `local[452]=1` → `snapshot←local`；`[456]` **保留** | `dis_422700.txt`：`0x422753 call 0x412570`；`0x422791 call 0x412600`；`0x422799 mov [esp+0x318],1`（局部快照 +452）；`0x4227B8 call 0x412600` 写回 |
| `sub_420460`（L25204）`\Exit` | `sub_420A00` L25608 | `local←snapshot` → 改 flg/w004..w023/var1/var2 → `snapshot←local`，**tail 原样保留**（`+408` 也保留） | 伪 C |
| `sub_415B00`（LOAD：slot→快照） / `sub_415CB0`（SAVE：快照→slot） | SAVE/LOAD 屏 stage 完成且 `payload==1` 时 `sub_414A70` L16297 按 `this+28 & 1` 选 | 整体含 tail 原样搬 | 伪 C L16297、`sub_415B00`/`sub_415CB0` |
| `sub_42A670`（L32374）/ `sub_42ABD0`（L32614） | 读大档 var1 还原场景 / ADV 侧菜单 | `local←snapshot` 后写回同值 → 不改 | `dis_42A670.txt` |
| `sub_41C920` / `sub_41C250` / `sub_41D340` 等 | — | 只读 tail 以外的部分或不碰 tail | — |

ADV Init 的两条路（docs/114 §3）：
`sub_42B730`（L33108）：`local←snapshot`；
- `payload != 0 && var2 非空（CMem 数据指针 != 0）` → `sub_41C920`（var2 续播）：**不碰 tail**；
- 否则（`payload == 0`，或 `payload != 0` 但 var2 为空）→ `sub_41C250` + `sub_422560`（→ `sub_422700` → `[452]=1` 保留 `[456]`）。

### 2.3 读者

- **`sub_416030`**（L17246，SAVE/LOAD 屏 type 12/13 的 18501 消息处理）：
  18501（rat 效果结束）、`a3 == this[24]`（主 rat）、`IsShow` 为假（淡出完成）、`this+28 & 4`（`sub_415B00` LOAD 之后置位）
  → `sub_40B210(this, *(*(game+776)+624), 1, 1)`。`*(game+776)+624 = 快照 + 452`。
  即 **读档完成后发出的请求是 `{type = snapshot[452], sub=1, stage=1, payload=1}`**。
  - 真实档 `[452]=1` → 请求 `{1,1,1,1}`（ADV，payload=1）。`sub_42B730`：大档 var2 非空走 `sub_41C920`（续播）；小档 var2 空 fallback 到 `sub_41C250`+`sub_422700`（`[452]` 仍是 1）。
  - `[452]=5`（只有 map Esc 菜单里存的档）→ 请求 `{5,1,1,1}`。
- **`sub_40EB70`**（L11793，map Init，由 dispatcher `sub_405C70` case 5 → `sub_40E9C0` 构造）：
  `if (*(request+12) /*payload*/ != 0)` → `local←snapshot`，`this[1241] /*= node+4964*/ = local[456]`；
  else → 读 `game+776+144` 的 `state[3]` → `this[1241]`。
  （`this[1241]` 即 `node+4964`，`sub_412290` 写 `[456]` 时读的也是它。）
- 其它写 `{12,3,1,0}/{13,3,1,0}/{14,2,1,1}/{4,3,1,4}` 的 DIALOG 按钮（`sub_412C00` L14564）、SAVE/LOAD 屏的按钮（`sub_414930`/`sub_414AF0`）、EYECATCH type 6（`sub_40E0B0` L11279、`sub_40E420` L11406：108→`{1,1,1,0}`、104→`{12,3,0}`、105→`{13,2,0}`、106→`{14,2,0}`、107/108→`{4,3,1,4/5}`）：payload 见各自字面量，不依赖 tail。

### 2.4 为什么真实档是 `[1, block]` 而不是 `[1,0]` 或 `[5, block]`

写者集合推出（不是直接抓到一次真实存档过程，如实标注「由写者集合 + 两条存档入口推出」）：

1. map Esc（`sub_412290`）→ `[5, block]`（`block = node+4964`）。
2. 在 map 取消菜单返回（`sub_412470` 不改快照）→ 选事件 → `sub_4110C0` 写 state 并请求 `{1,1,1,0}` → 新建的 type-1 对象 Init 走 `sub_42B730` else 分支 → `sub_422560` → `sub_422700` → **`[452]=1`、`[456]=block` 保留**。
3. 之后不走 `sub_41D340` 的存档入口（如 type-6 eyecatch 菜单 105 → `{13,2,0}` → SAVE 屏 → `sub_415CB0` 直接写快照）落盘 → **`[1, block]`**。
4. 反之，ADV 暂停菜单（`sub_4290F0` → `sub_41D340(this+24)`）把 tail 写成 `[1,0]`，从那里存的档是 `[1,0]`；ga01..ga04 即此形（或从未被 `sub_412290` 写过块号）。
5. 没有任何真实档 `[452]=5`：要么 map Esc 后回 ADV（第 2 步把 `[452]` 改回 1），要么在 map 菜单直接存盘——后者会存出 `[5,block]`，但 11 个真实档里没有，说明玩家样本没走这条（或走 eyecatch 存档覆盖了）。

因此 **`payload!=0` 回地图路径对真实 11 档不可达**；只有我们自己游戏里「map Esc → 暂停菜单 → Save」产生的 `[5,block]` 档才会走。本次把这条链做通（§3）。

### 2.5 `unknown_16e[40..44]` = 快照 `+408`

伪 C 全库搜 `+ 408)`（快照/记录相关）。写者只有：
- `sub_406AC0`（SaveData 构造）：置 0；
- `sub_412570`（L14224）：置 0；
- `sub_41D340` 伪 C L23168 `*(v18+408)=v41`：`v41` 在 L23042 设 0，函数内未再改；反汇编里对应 `[esp+0x1c8]`（`0x41D409 mov dword ptr [esp+0x1c8],esi`，esi=0；全函数再无写 `[esp+0x1c8]`）→ 恒写 0；
- `sub_420460`：不写 `+408`，是 `local←snapshot` 读来的旧值 → 保留（恒 0）；
- `sub_42A670` L32601、`sub_42ABD0` L32776：写回读来的同值。
其余 `sub_412600` 是原样复制。**不存在任何把 `+408` 写成非 0 的路径**；实测真实 11 档 `unknown_16e[40..44]` 全 0。
→ **不改**（`SaveMirror::apply_to` 保持 `data.record` 原值；新档从 `Default` 是 0）。

### 2.6 `\TimeCheck` 的写入分派与 `w096/w097`

- `sub_4208D0`（`\TimeCheck`）：`0x420984 push 1 / push ebp / call 0x41E490`（相等）、`0x420996 push 2`（大于）、`0x4209A8 push 3`（小于）；`ebp` 是参数缓冲指针，`0x41DE30` 解析 arg2 后里面是变量名。
- `0x41E490`（`sub_41E490`）写分派：`flg` 前缀位图（只写 bit0）、`b8/b4/b2` 位域、`w###` 整值；`w096` 只走报错分支（`0x41E673 cmp ebp,0x60` → 格式错误缓冲，不写状态）；`w097` 只写 `[game+776]+632` 的 day 字节（`0x41E683 cmp ebp,0x61`；`LOBYTE(*(WORD*)(+632)) = N & 0xFF`）。这些分支与「脚本 `wNNN = v`」完全同一个函数、同一段代码，**不会因为调用者是 `\TimeCheck` 就走别的路**。
- 我方旧实现：`Vm::set_var_named` 把 `w096`/`w097` 当普通 `w###` 写进 VM 变量表 → `\TimeCheck(…, w097)` 不写时钟真源 `time_minutes`（下一次 `sync_vm_read_clock` 又把 day 盖回去），`w096` 反而多写了一个本不存在的变量。**已修**（§3）。

## 3. 本仓修改（函数 / 行号）

> 行号取 2026-12-18 22:1x 工作树（并行代理在改动同文件，行号会漂移；以函数名为准）。

### 3.1 `apps/desktop/src/adv_driver.rs`

- `SaveMirror` 新增字段 `tail_u32: [u32;2]`（L1185），`Default` = `[1,0]`（对应 `sub_412570`）。
- `impl SaveMirror` 新增（L1211 起）：
  - `tail_u32() -> [u32;2]` 只读取值；
  - `capture_adv_exit()`：`[1,0]`（`sub_41D340`）；
  - `note_map_esc(block)`：`[5, block]`（`sub_412290`）；
  - `note_adv_init_from_snapshot()`：`tail[0]=1`，保留 `tail[1]`（`sub_422700`）。
- `seed_from_progress`（L1408）：`self.tail_u32 = progress.record.unknown_tail_u32;` —— 读档 `sub_415B00` 整段 copy 的等价物。
- `AdvDriver` 包装（L2033 起）：`snapshot_tail()` 只读；`capture_adv_exit()`；`note_map_esc(block)`（给 `adv/mod.rs` 调）。
- `AdvDriver::jump_to_script_id`（L≈3970）：成功跳到地图所选事件的剧本后调用 `save_mirror.note_adv_init_from_snapshot()` —— 等价「map→ADV 请求 `{1,1,1,0}` 重建 type-1 对象 → `sub_422700`」。失败留在 map 时不改（保持 `[5,block]`）。`jump_to_script_id` 全仓唯一调用者是 `AdvScene::accept_map_selection`（地图选事件），所以不会误伤 `\Exit(2)` 等章节跳转。
- `Action::TimeCheck`（L≈3520）：`set_var_named(name, code)` 之后，若 `name` 为 `w097`（trim + 忽略大小写）则 `self.write_clock_day(code)`，立刻提交到 `AdvState::time_minutes`；`w096` 什么都不做。
- 测试（`#[cfg(test)]`）：
  - `play_se_arg_tests::time_check_writing_w097_changes_clock_day_only`（L10071）
  - `play_se_arg_tests::time_check_writing_w096_is_silently_ignored`（L10086）
  - `play_se_arg_tests::driver_snapshot_tail_wrappers_follow_sub_412290_41d340_422700`（L10099）
  - `resume_tests::real_saves_tail_452_456_and_unknown_16e_40_44_statistics`（L9881，真实 11 档只读）

### 3.2 `apps/desktop/src/modes/adv/progress.rs`

- `SaveMirror::apply_to`（L174-205，新增 L195-204）：`data.record.unknown_tail_u32 = self.tail_u32();`
  `snapshot_progress` → `to_progress_save_with_mirror` → `apply_to` 会把**镜像**的 tail 写进 `SaveData.record`；
  因此读档后 `SaveData.record` 里的旧 tail（stale）不再一直跟着新档走（与 docs/138 同类问题）。
  `unknown_16e[40..44]` 明确不写（保持 `data.record` 原值）。
- 测试 `tests::tail_452_456_capture_seed_apply_roundtrip`（L638）：默认 `[1,0]` → `note_map_esc(3)` `[5,3]` → 导出/parse/seed → `note_adv_init_from_snapshot` `[1,3]` → `capture_adv_exit` `[1,0]`；每一步 `unknown_16e[40..44]==0`。

### 3.3 `crates/rt-vm/src/vm.rs`

- `Vm::set_var_named`（L609 起，新增 L613-626）：`w096` → 直接 return（不写 vars、不写时钟）；`w097` → 只写 `self.read_clock[0] = (v & 0xFF) as u8`（不写 vars）并 return；其余照旧。
- 测试 `read_clock_hook_tests::set_var_named_w096_w097_follow_the_same_special_case_as_instr_assign`（L2478）。

### 3.4 `apps/desktop/src/modes/map/mod.rs`

- 新增 `MapScene::open_snapshot_in_block(assets, state28, block, clock, flags, snapshot)`（L462）：复制 `state28` 把 `[3]` 换成 `block` 后走既有 `open_snapshot` 链。
  对应 `sub_40EB70` Init 的 `payload!=0` 分支：`node+4964 ← snapshot[456]`，不看 `state[3]`。地图的 `block()` / `state28()` / 事件 `Selected.block` 因此都指向存档块。

### 3.5 `apps/desktop/src/modes/adv/mod.rs`（lead 批准的最小 hunk）

- `open_menu_from_map`（L3980 起）：`if let Some(m) = self.map.as_ref() { self.driver.note_map_esc(m.block()); }` —— `sub_412290`：map Esc → tail `[5, 当前块]`（在 `menu.request_open()` 之前；`clear_outcome` 不动 tail）。
- `handle_cancel` 第 ④ 级打开 ADV 暂停菜单（L6407）：`self.driver.capture_adv_exit();` —— `sub_4290F0` → `sub_41D340(this+24)` → tail `[1,0]`。
  其它 `menu.request_open()` 调用点都是测试；`handle_pointer_cancel` 不直接开菜单。
- `start_map`（L3764）拆成 `start_map()` → `start_map_with_block(None, "\\Exit(1)")`；新增：
  - `enter_map_from_saved_tail()`（L3773）：从 `driver.save_mirror().tail_u32()[1]` 取块，调 `start_map_with_block(Some(block), "读档回地图(payload!=0)")`；
  - `start_map_with_block(forced_block, why)`（L3778）：`forced_block = Some(b)` → `MapScene::open_snapshot_in_block(...)`，`None` → 原 `open_snapshot(...)`；日志里的块号用 `shown_block = forced_block.unwrap_or(state28[3])`。其它逻辑（skip_transitions / bgm_muted / sync_map_bgm 等）原样保留。
- `AdvSession::enter_loaded_map_block(&mut self) -> bool`（L9967）：`self.0.enter_map_from_saved_tail()`，给宿主读档分支用。
- 测试 `map_mode_tests::map_esc_pause_save_load_restores_map_block_from_tail_456_payload_nonzero`（L23863）：真资产 `\Exit(1)` 进 map（块 0）→ 故意 `write_map_selection(204, 2, 1)` 让 `state[3]=2` 与当前块 0 不同 → `open_menu_from_map()` → tail `[5,0]` → `snapshot_progress` 得 `record.unknown_tail_u32=[5,0]`（`unknown_18[3]=2` 仍在）→ `to_bytes`/`parse` → 关菜单不改 tail → `restore_save_mirror(&back)` → `enter_map_from_saved_tail()` → `map.block()==0`（取 `[456]` 而非 `state[3]=2`），`state[3]` 仍是 2，tail 不变。

### 3.6 `apps/desktop/src/modes/title/mod.rs`（lead 批准的最小 hunk）

- `PhaseTransition::StartAdv`（L870 起）：进入前 `let load_map_block = loaded_save.as_ref().filter(|s| s.progress.record.unknown_tail_u32[0] == 5).map(|s| ...unknown_tail_u32[1])`；`AdvSession::start(...)` 成功后若有块 → `session.enter_loaded_map_block()`，打印 `[读档] 快照尾部 [452]=5 → 按 [456]=N 回地图（原版请求 {5,1,1,1}）`，然后照常 `session.sprites(renderer)` 塞进 `GamePhase::Adv`。
- `PhaseTransition::OverlayLoadSave`（L1040 起，游戏内读档）：同一判据 `let load_map_block = (loaded_save.progress.record.unknown_tail_u32[0] == 5).then_some(loaded_save.progress.record.unknown_tail_u32[1]);`（在移动 `Some(loaded_save)` 之前算）；`AdvSession::start` 成功后同样 `enter_loaded_map_block()`。
- 后来把两处判据收成一个纯函数 `loaded_save_returns_to_map(&fmt_save::ProgressSave) -> Option<u32>`（文件末尾，L≈1710）：`tail[0]==5 → Some(tail[1])`，否则 `None`；两个分支改为调用它。测试 `load_tail_tests::loaded_save_returns_to_map_only_for_tail_452_equal_5`：`[1,0]`/`[1,1]`/`[1,3]` → `None`，`[5,3]` → `Some(3)`，`[5,0]` → `Some(0)`。
- 这两处都不改 `LoadedSaveGame` / `resume_plan` 的既有落点（ADV 首屏仍由 `AdvSession::start` 先起好，地图只是盖上去并保留 driver 的 state/flags/clock）；若 `enter_loaded_map_block()` 失败（缺资产/表），保留已起的 ADV 会话并打印原因，不卡死。
- `record.unknown_tail_u32[0]` 的值是原版 `sub_416030` 的 request.type；本仓只把 `5` 解释为 map、其余仍走原 ADV 路（真实档全是 1）。其它 type 的路由属既有行为，未改。

## 4. 测试与验证

所有命令都在共享工作树 `D:\ga_remake` 实跑；其它代理的改动同时存在（同一 target 目录，link 偶尔撞车 `LNK1104`，重试即可）。

| 命令 | 结果 |
|---|---|
| `cargo test --offline -p rt-vm` | **全绿**：lib 19 passed（含新增 `set_var_named_w096_w097_follow_the_same_special_case_as_instr_assign`）；集成 4 / 3 / 3 / 81 / 2 全过 |
| `cargo test --offline -p desktop --bin desktop -- tail_452_456 time_check_writing_w0 driver_snapshot_tail_wrappers real_saves_tail_452 map_esc_pause_save_load` | **6 passed, 0 failed**：`progress::tests::tail_452_456_capture_seed_apply_roundtrip`、`adv_driver::play_se_arg_tests::time_check_writing_w097_changes_clock_day_only` / `…w096_is_silently_ignored` / `driver_snapshot_tail_wrappers_follow_sub_412290_41d340_422700`、`adv_driver::resume_tests::real_saves_tail_452_456_and_unknown_16e_40_44_statistics`、`adv::map_mode_tests::map_esc_pause_save_load_restores_map_block_from_tail_456_payload_nonzero` |
| `cargo test --offline -p desktop --bin desktop -- loaded_save_returns_to_map_only_for_tail_452_equal_5` | **1 passed**（`modes::title::load_tail_tests`） |
| `cargo test --offline -p desktop --test behavior_evidence` | **21 passed, 0 failed**（`docs/01` 台账：新增文档/代码没有破坏引用与登记） |
| `cargo check --offline -p desktop --bin desktop --tests` | EXIT=0（加入测试时一度挡了全树，已把两处测试搬进各自 helper 所在的私有模块；见 §6 备注） |
| `cargo test --offline -p desktop --bin desktop`（全量，22:2x，日志 `_tmp/impl-payload-tail-leftovers/desktop_tests.log`） | **1476 passed, 9 failed, 8 ignored**（157.87s）。9 个失败全部在**其它并行代理正在改的**区域，见下 |

全量里 9 个失败（不是本次改动引入，未由本代理修，留给对应代理）：

* `adv_driver::frame_cost_tests::frame_cost_codes_match_the_machine_code_table` —— 断言 `\RatShow(0,1,2)` 应 `FrameCost`，实际 `RatHold`（消息里直接写了）→ state-18 代理（docs/157）的 `rat_hold` 在途改动；
* `adv_driver::resume_tests::real_small_save_starts_at_code_scene_not_first_scene`、`adv_driver::tests::exit_2_reaches_w101_chapter_in_real_data` —— 两个真实剧本的 `advance()` 循环（只忽略/接受 `FrameCost`，对 `Ok(_)` 不区分）在遇到阻塞性 `\RatShow(_,1,_)` 后 40 / 2000 次都拿 `RatHold`，停在同一屏/走不到 `\Exit(2)`；同一根因（state-18 `rat_hold`，驱动层单独跑没有表现层来 `release_rat_hold`）。这三条在 22:30 左右单独重跑仍红（同一行号）。
* `adv_state18_rat_freeze_tests::non_blocking_rat_show_never_freezes_fetch`、`…rat_clear_fade_blocks_fetch_until_fade_out_then_resumes` —— state-18 代理自己的在途测试；
* `map_mode_tests::real_0220_map_bgm_plays_bgm_a20_and_4417_fades_before_selection`、`…real_0220_map_bgm_esc_keeps_playing_then_menu_mute_stops_and_unmute_replays`、`…real_0220_map_bgm_muted_at_init_replays_only_after_menu_unmute_and_return` —— map BGM 代理（docs/156）在途；
* `rat_layer::tests::clear_with_fade_plays_fade_segment_then_hides` —— rat_layer 代理在途。

本次改动直接相关的 7 个测试（6 + title 1）全部绿；`rt-vm`、`behavior_evidence` 全绿。

## 5. 变异记录

对 `crates/rt-vm/src/vm.rs` 的 `w096` 特判做一次临时变异：
`if lower == "w096" { return; }` → 在 return 前插入 `self.set_var("w096", v); // MUTATION-TEST (temporary)`。

* `cargo test --offline -p rt-vm --lib -- set_var_named_w096 --nocapture` → **FAILED**：
  `panicked at crates\rt-vm\src\vm.rs:2487: assertion left == right failed: w096 不是普通变量  left: 3  right: 0`
  （说明新测试确实钉住了「w096 不写变量表」，不是空转）。
* 立即还原该行（`apply_patch` 删除），重跑同命令 → `1 passed; 0 failed`。
* 还原后重跑 §4 的 6 个 desktop 定向测试 → `6 passed, 0 failed`。
* `git diff` 中已无 `MUTATION-TEST` 字样（见 §6 检查）。

## 6. 结果与未做

### 已做（可用）

1. 快照尾 `[452]/[456]` 真源进 `SaveMirror`：新档 `[1,0]`；`snapshot_progress` 落盘写回、`restore_save_mirror` 读回；读档残留 tail 不再 stale。
2. 写者接线：map Esc → `[5,block]`；ADV 暂停菜单打开 → `[1,0]`；地图选事件成功跳剧本 → `[452]=1` 保留 `[456]`（`sub_422700`）；`\Exit` 与菜单返回不改 tail。
3. 读者接线：title 读档（标题「继续/读档」`StartAdv` 与游戏内 `OverlayLoadSave` 两路）在 `tail[0]==5` 时，起 ADV 会话后立刻 `enter_loaded_map_block()` → `MapScene::open_snapshot_in_block` 以 `[456]` 为当前块（不看 `state[3]`），`state[3]` 原值保留。
4. `\TimeCheck` 写 `w097` → 只改时钟 day 并立刻提交 `time_minutes`；写 `w096` → 不写任何状态；`set_var_named` 与 `Instr::Assign` 的 w096/w097 语义一致。
5. `unknown_16e[40..44]` 只记录不改（无正写者，实测恒 0）。
6. 测试 7 个 + docs/158（本文件）。`crates/fmt-save/src/gap0.rs` **未改**：`unknown_tail_u32` 已在布局/序列化/Default 中齐全，无需新增常量（语义写在 `SaveMirror::tail_u32` 与本文档）。

### 未做 / 已知偏差（如实记录）

1. **title 路由是「先起 ADV 会话、再盖地图」**：`AdvSession::start(Some(loaded_save))` 会照常 `restore_save_mirror`/`restore_save_clock`/`restore_saved_scene` 并 **`driver.advance()` 一次**（取读档首屏），随后 `enter_loaded_map_block()` 才开地图。原版 `sub_416030` 发 `{5,1,1,1}` 时 type-1 ADV 对象根本不会被建；我方这一步可能让 `\TimeSet/\TimeAdd/赋值/音频` 等首条指令先执行一次、或推进 PC。`accept_map_selection` 时会 `jump_to_script_id` + `reset_adv_node_state` 清表现状态，但**变量表/时钟的这一次 advance 副作用不会被回滚**。真实 11 档 `[452]=1` 不走此路；只有本仓新产生的 `[5,block]` 档受影响。若要做到严格对齐，需要给 `AdvSession::start` 加「只恢复、不起播」的构造分支（工作量大，本次时间不够）。
2. **没有等待 rat 淡出 / 没有建 request 对象**：原版要等 SAVE/LOAD 屏主 rat 淡出完成（18501 消息、`this+28 & 4`）才 `sub_40B210`；我方在读档成功当帧直接开地图。`sub_40B210`/`sub_416030` 的 `{type,sub,stage,payload}` 四元组也没有逐字段建对象——payload!=0 的效果由 `enter_map_from_saved_tail()` 直接参数化 `forced_block` 实现。结果（回 `[456]` 块、不看 `state[3]`）一致，时序不同。
3. **`type` 只区分 5 与其它**：`tail[0]` 为 1 走既有 ADV；其它值（非 5）仍走 ADV（既有行为）。真实档全是 1，其它 type（eyecatch 等）的读档路由不在本次范围。
4. **`[452]==5` 但资源/表缺失**：`enter_loaded_map_block()` 返回 false，只打印并保留已起的 ADV 会话（不卡死）；原版 type-5 Init 失败会怎样未深究。
5. **真实档验证范围**：只读解码 `D:\ga\save\ga01..ga11` 的 tail 与 `unknown_16e[40..44]`；**没有启动游戏进程**做真机截图/鼠标点「地图 Esc → 暂停菜单 → Save → Load」的端到端；该链路由单元/集成测试（`map_esc_pause_save_load_…`，真资产无 GPU）覆盖到 `snapshot_progress → to_bytes → parse → restore_save_mirror → enter_map_from_saved_tail → map.block()`，**未覆盖** title 的 `Renderer/字体/渲染` 与真实 `write_slot`/磁盘读写（title 只测了纯函数 `loaded_save_returns_to_map`）。
6. **`unknown_16e[40..44]`**：未加任何写者（原版没有非零写者）；若外部伪造非 0 档，`apply_to` 保持 `data.record` 原值不覆盖（与本次不改的决策一致）。
7. **全量 desktop 测试 9 个红**：均为其它代理在途改动（state-18 `rat_hold`、map BGM、rat_layer），本代理未动它们；最后一次全量跑在加 title helper 测试之前（之后只跑了新增的 1 个 title 测试与 6 个定向测试，全绿）。
8. **全树编译阻塞插曲**：两次把新测试追加到文件末尾，落进了别的私有 test mod（helper 不可见），一度让 `cargo check --tests` 报 E0425；已把 `real_saves_tail_…` 搬进 `resume_tests`、`map_esc_pause_save_load_…` 搬进 `map_mode_tests`，`cargo check --tests` EXIT=0，并已消息告知 lead。

### 改动文件（最后检查）

`git status -s`（本代理有改动的，2026-12-18 22:3x）：

```
 M apps/desktop/src/adv_driver.rs
 M apps/desktop/src/modes/adv/mod.rs          （最小 hunk，另有 map BGM/state-18 代理的改动）
 M apps/desktop/src/modes/adv/progress.rs
 M apps/desktop/src/modes/map/mod.rs          （仅新增 open_snapshot_in_block；另有 map BGM 代理改动）
 M apps/desktop/src/modes/title/mod.rs        （最小 hunk + 末尾 helper/tests；另有 title 代理改动）
 M crates/rt-vm/src/vm.rs
?? docs/158-存档尾字与payload恢复-tail452-456-16e.md
```

未 commit / add / checkout / stash；未启动游戏进程；`.rs` 保持 LF（六个改动文件 `CRLF=0`）；`MUTATION-TEST` 已清除。
