# 162 — type=5 读档直接回 map：restore-only（不建 ADV 节点 / 不取指 / 不写 tail[452]）与淡出时序核对

日期：2026-12-18。作者：`impl-type5-direct-restore`。任务树 `tree-847974de4435f352`（父：`lead`）。
基线 HEAD `45c645b`；工作树内并行代理的改动不属于本文。
机器码地址均为 `GA_chs_window.exe` 的 VA；`GA_chs_window.c` 行号指 `reverse/ida_pseudo/GA_chs_window.c`。
临时产物：`_tmp/impl-type5-direct-restore/`（`dis_42B730.txt`、`desktop_tests.log`）。
**未启动任何游戏进程**；未 commit / push / checkout / stash / add。

## 0. 结论速览

| # | 问题 | 原版机器码/伪 C 结论 | 本仓动作 |
|---|---|---|---|
| 1 | 读档请求是谁、何时发的 | `SAVELOAD` 确认 → `sub_415B00`（把槽写进 live `SaveData`，置 `this+28 |= 4`，调 `sub_415EC0` 对主 `.rat` + 11 槽文字发 `SetEffect(2)`）→ 主 `.rat` `Update` 到 `fade_out=50` 发 `18501` → `sub_416030`：`CGMan::IsShow==false && (flag&4)` → `sub_40B210(this, snapshot[452], 1, 1)`（请求 `{type=snapshot[452], sub=1, stage=1, payload=1}`）。请求**本帧写入**，**下一帧** `sub_404B20` 先消费：`sub_405C70` 建新节点 + Init，再 Update 新节点 | 我方 title 的 `finish_exit_fade` → `LoadDelivered` 已在 tick=50 的**下一帧** `apply_pending` 交包 → `PhaseTransition::StartAdv` → 新会话在同一帧建好并出精灵 —— 与原版「本帧写请求 / 下一帧消费」同拍（§1.1 / §4.1，**无需改 `state.rs`**） |
| 2 | type=5 的 Init 做什么 | `sub_405C70` case 5 → `sub_40E9C0`（ctor 只写 4B vtable，不挂旧节点）→ `sub_40EB70`：`payload!=0` → `local←live snapshot`（`sub_412600`，只读）→ `node+4964 = local[456]`；`payload==0` 才用 `state[3]`；再 `sub_40ED80`（读 `map.tbl`/`tbi_XX.tbl`，BGM 取 `snapshot+352`=w010）→ `request.stage=3` | 已有 `MapScene::open_snapshot_in_block(...)`（docs/158）不变；本任务把调用时机改成 restore-only 会话建立时（`start` 内部） |
| 3 | type=5 是否建 ADV 节点 / 跑 `sub_422700` / 取指 | **不建**。`sub_422700` 只由 `sub_422560` 调（`sub_42B730` 的 `else` 分支），type=5 的 dispatcher 根本不碰 `sub_42B730`/`sub_422560`/`sub_422700`/`sub_421D00`。`sub_40EB70` 只读快照，**不写回** ⇒ tail 保持 `[5, [456]]` | restore-only：不 `resume_plan`/不读剧本/不 `start*`/不 `restore_saved_scene`/不 `advance`；`AdvScene` 一次 `apply_advance` 都不跑（`initial_adv = None`） |
| 4 | type=1 读档怎么起播 | `sub_42B730`（ADV 节点 Init）：`payload!=0 && var2 非空` → `sub_41C920` + `sub_42A670`（大档：恢复 var2 头 + var1 那一页；**不跑** `sub_422700`，**不置** `this[4]=1`）；否则 → `sub_41C250`（w101→id.tbl→CODE 场景块）+ `sub_422560`（→`sub_422700`：快照 `[452]=1` 写回、保留 `[456]`；拷 backlog）→ `this[4]=1`；首个 `Update`（`sub_42B930`：`this[4]==1 && sub_421D00(this+5)`）**先 `sub_421D00` 取指一次**。大档首帧只画恢复页（不取指） | ADV 读档路径（`[452]!=5`）原逻辑保留：`driver.start/start_at_line` + `restore_saved_scene` + `driver.advance()` 一次；小档（`resume` 非 var2 SavedState）补上 `note_adv_init_from_snapshot()`（`sub_422700` 语义；`[1,block]` 时幂等） |
| 5 | restore-only 恢复哪些状态 | `sub_415B00` 在读档确认时已恢复 live `SaveData`：`GameData+144` 28B、`GameData+172` 460B 快照（含 flags + w 变量 + tail）、`GameData+632` 时钟 3B、`GameData+636` 92B blob、6×48B 记录（向量）；**`GameData+748` 起 0xC9AC 的 Backlog 环清零**。type=5 的 `sub_40EB70` 只读这些 | `AdvDriver::restore_only_from_progress`：`apply_save_flags` + `restore_save_mirror`（head28/blob/记录/w004..w118/tail）+ `restore_save_clock`；`save_data.load_from(progress)`；**不** `restore_saved_scene`（不种 var1 页/立绘/BGM/backlog —— 原版读档后 backlog 是空的） |
| 6 | 我方偏差 | 旧实现：先 `AdvSession::start`（正常 ADV 读档：restore + `start*` + `advance()` 一次）再 `enter_loaded_map_block()` 盖地图 ⇒ 首个 `advance` 的 `\TimeSet/\TimeAdd/赋值/取台词/音频` 副作用会先发生一次（类型 5 原版完全没有） | 已修：`AdvSession::start(..., restore_only_for_map = true)`；title 两路都按 `load_map_block.is_some()` 传该位 |

## 1. 原版取证

### 1.1 读档确认 → 主 `.rat` 淡出 → 18501 → `sub_416030` → 请求 → 下一帧消费

| 事实 | 证据 |
|---|---|
| `sub_415B00`（LoadSlot）：`GameData+144 ← slot+32`（`qmemcpy 0x1C`）；`sub_412600(GameData+172, slot+60)`（460B 快照）；`*(u16*)(GameData+632)=*(u16*)(v2+488)`、`+634=*(v2+490)`（时钟）；`qmemcpy(GameData+636, v2+492, 0x5C)`（blob）；6×48B 记录拷进 `GameData+732` 向量；`memset(live+748, 0, 0xC9AC)`（**Backlog 清零**）；`this[7] |= 4`；`return sub_415EC0(this)` | 伪 C L16993-17050；关键行 L17012-17017（头/快照/时钟/blob）、L17036（记录）、L17043-17045（清 backlog）、L17047-17049（`\|=4` + `sub_415EC0`） |
| `sub_415EC0`：11 槽×3 个文字对象 `CGMan::SetEffect(handle, 2, 100, 0, 0)`；主 `.rat` `SetEffect(this[6], 2, 0, 0, 0)`（时长 0 ⇒ 用 `.rat` 自己的 `fade_out`）；`this[7] &= ~8` | 伪 C L17157-17188；机器码见 docs/139 §1.1 |
| `pfscr00.rat`（读档）`fps=60, frame=180, fade_in=17, fade_out=50`；`pfeff00.PRM` 全屏遮罩到 t=49 为不透明黑 | docs/139 §1.1；`tools/probe_rat.py` |
| `sub_416030(this, a2, a3, a4)`：`a2==18501 && a3==this+24`（主 `.rat` 句柄）时：若 `CGMan::IsShow(this+12, this+24)` 为真 → 给 6952/632 个文字对象 `SetEffect(1, 300)` 并 `flag \|= 8`；**否则若 `flag & 4`** → `sub_40B210(this, *gap0_snapshot[452], 1, 1)`；否则 → 写空请求 `{?, 5, 0}`（不切节点） | 伪 C L17246-17289；关键 L17252-17257（18501/IsShow）、L17270-17272（`flag&4` → `sub_40B210(this, snapshot+624→对应快照 [452], 1, 1)`） |
| `sub_404B20`（主循环 Update）：若 `this+796`（挂起请求）非 0 → 取走 16B 请求 → `sub_405C70(this, req)`；成功（返回 0）后**同一次调用**继续调当前（新）节点 `vtable+148` 的 Update；否则调 `CGMan::UpdateObjects(this+812, dt*1000)` | 伪 C L3087-3118（L3104 判挂起、L3114 `sub_405C70`、L3116 新节点 Update、L3181 旧节点更新） |
| 结论：`18501` 在**第 N 帧**旧节点 `Update` 里产生 → 写请求；第 N+1 帧 `sub_404B20` 一进来先消费请求（建新节点 + Init），再 Update 新节点 | 同上；docs/139 §1.1「等 `SetEffect(2)` 播完才写请求」 |

### 1.2 `sub_405C70` 分派与 type=5 `sub_40EB70`（map Init）

| 事实 | 证据 |
|---|---|
| `sub_405C70(this, a2)` 按 `*a2`（type）switch：`case 5` → `sub_403140(0x1370)` 分配 → `sub_40E9C0(v7, this)`（ctor）→ `LABEL_37` | 伪 C L3935-3970（case 5）、L4059-4124（Init 调用） |
| `LABEL_37`：`v9 = v6`（对象），若非空→入队（`sub=1` 时先清空旧节点链表再入队）、以 `v9->vtable+4(v9, request+8)` 调 Init；**Init 返回非 0 → 销毁新对象并弹出、`result = v31`（错误码）**；成功 → 置 `flag \|= 1`、`result = 0` | 伪 C L4059-4156（L4124 Init 调用；L4125-4139 失败销毁；L4140-4148 成功） |
| `sub_40E9C0`（map ctor）只写 vtable / 基类，不碰旧节点数据；实际初始化在 Init `sub_40EB70` | 伪 C `sub_40E9C0`（L11763 起）；docs/137 |
| `sub_40EB70(this, a2)`：`this[2]=a2`；释放旧 `CGMan(this+3)` → 新建 `CGMan` + `CGMan::Init(...,0x1000)`；`this[1100]=0`；**若 `*(a2+12)`（payload）!=0**：`sub_412570(v14)` → `sub_412600(v14, live_snapshot)`（只读拷贝）→ `this[1241] = v17`（= 局部快照 `[456]`）；**否则** `qmemcpy(v13, GameData+144, 0x1C)` → `this[1241] = v13[3]`（`state[3]`）；`sub_40ED80(this)`（读 map/tbi 表、按快照建按钮/文字）；成功 → `sub_410660(this)`（BGM 等）、`this[1099]=1`、`*(a2+8)=3`；返回 0 | 伪 C L11795-11884；关键 L11847-11863（payload!=0：只读快照 → `[456]`）、L11864-11873（payload==0：state[3]）、L11875-11881 |
| `sub_40EB70` **没有** `sub_412600` 写回快照、没有 `sub_422700`、没有 `sub_421D00` ⇒ `snapshot` 的 `[452]/[456]` 原样 `[5,block]`，没有任何取指/advance | 同上；`sub_412600` 只在 L11857 出现一次，方向是 live→local |
| `sub_40ED80` 的 BGM 选择读 `v59` = 局部快照 `+352`（= `w010`，`sub_412600(local, live_snapshot)` 之后）→ `ADV_BGM`；`config[6]` 等读 `SaveData+0..56` | 伪 C L12007 区域；本仓 `start_map_with_block` 已按 `driver.var("w010") & 0xffff` 传入（docs/156/158）；`restore_save_mirror` 把 `w010`（`unknown_146[24..28]`）写进 VM ⇒ restore-only 后 BGM 选择正确 |

### 1.3 type=1 的 ADV 读档：两条分支与 `sub_422700` 的准确位置

`sub_42B730(this, a2)`（ADV 节点 Init；伪 C L33106-33179，反汇编 `_tmp/impl-type5-direct-restore/dis_42B730.txt`）：

| 事实 | 证据 |
|---|---|
| 先 `sub_412570(local)` + `sub_412600(local, GameData+172)`（拷一份快照），`time(0)`/`srand` | 伪 C L33126-33132；asm `0x42B78A call 0x412570`、`0x42B7D2 call 0x412600` |
| 分支条件：`*(a2+12)`（payload）非 0 && `v12`（局部快照/var2 数据指针）非 0 → 大档 var2 分支：`sub_41C920(this+20)`（恢复 BGM/SE/说话人、脚本代码 buffer + 字节 PC 等）→ 成功则 `sub_42A670(this+0x3538, a2, this+20, this)`（恢复 var1 页/背景/立绘/BGM，并把快照原样写回） | 伪 C L33133-33154；asm `0x42B7E9..0x42B80F`（`0x42B7EE call 0x41c920`、`0x42B80F call 0x42a670`） |
| 否则（payload==0 新游戏/map→ADV，或 payload!=0 但 var2 为空的小档）→ `sub_41C250(this+20)`（w101→id.tbl→FILENAME/CODE 场景块、新游戏初值）→ `sub_422560(this+0x3538, a2, this+20, this)` | 伪 C L33155-33173；asm `0x42B858 call 0x41c250`、`0x42B89E call 0x422560` |
| **只有 else 分支成功后才 `this[4]=1`**（`0x42B8DB mov dword ptr [esi+0x10],1`）；var2 分支成功直接跳 `0x42B8E2`（`this[4]` 保持 0） | asm `0x42B8DB`/`0x42B8E2`（伪 C L33172 `this[4] = 1;` 只在 else 分支） |
| `sub_422560`：设 `this+32/+28/+24`、重建 `CGMan(this+36)` + timer；调 `sub_422700(this)`；随后 `qmemcpy(this+9900, GameData+748, 0xC9AC)`（新节点的 Backlog 环 ← live GameData，读档时已被 `sub_415B00` 清零）；`this+304=1`、`this+9676=1`、`this+61772=1`、`this+317=1`；`*(a2+8)=3` | 伪 C L26607-26677（L26667 `sub_422700(this)`、L26668-26670 backlog 拷贝） |
| `sub_422700` 前 7 行就是快照 tail 的写回：`sub_412570(v49)` → `sub_412600(v49, live_snapshot)` → **`v51[5] = 1`（局部快照 `[452]`）** → `sub_412600` 写回 live 快照；之后建 UI 对象/读 IDX（`ADV_RAT`/人名列等）——**本函数不取指/不 advance** | 伪 C L26735-26745；docs/158 §2.2 `dis_422700.txt`：`0x422799 mov [esp+0x318],1`、`0x4227B8 call 0x412600` |
| 首次 Update `sub_42B930(this, dt)`：`if (this[4] == 1 && sub_421D00(this+5) == -1) return -268435456; else return sub_423550(dt);` ⇒ **小档**首帧先 `sub_421D00` 取指一次（从 `sub_41C250` 定的场景头起，得到第一屏）；**大档**（`this[4]==0`）首帧不取指、只画 `sub_42A670` 恢复的 var1 那一页，等玩家推进 | 伪 C L33181-33189；asm `0x42B930..0x42B941`（`cmp dword ptr [esi+0x10],1` / `call 0x421d00`） |
| `sub_42A670` 内部还会调 `sub_422560`（当 `this+304==0`，即节点还没建好时走同一 Init：L32428）；对已建好的节点（`this+304!=0`）走 `sub_42A3C0`；末尾把快照原样写回（tail 不变） | 伪 C L32420-32438、L32549-32605 |

**结论**：type=1 的 `[452]=1` 语义 =「ADV 节点 Init」；只有「无 var2 的小档 / 新游戏 / map→ADV」才会执行 `sub_422700` 把 `[452]` 写回 1（`[456]` 保留）；带 var2 续播的大档根本不跑 `sub_422700`。我方 `AdvSession::start` 的 ADV 读档路径现在按同一条件补了 `driver.note_adv_init_from_snapshot()`（小档/非 SavedState），而 restore-only（type=5）分支完全不调用。

### 1.4 type=5 读档后的现场状态（与 type=1 的差别）

| 项 | type=1 小档 | type=1 大档 | **type=5 map** |
|---|---|---|---|
| live `SaveData`（head28/快照/flags/时钟/blob/记录） | `sub_415B00` 恢复 | 同左 | 同左（`sub_415B00` 已恢复） |
| Backlog 环 `GameData+748` | `sub_415B00` 清零；`sub_422560` 拷进新节点（空） | 清零；`sub_42A670` 从 var1 拷回（有内容） | **清零**，且没有新节点拷贝（`sub_40EB70` 不碰） |
| ADV 节点 / 脚本 buffer / VM PC | 新建（`sub_422560` + `sub_41C250`） | 新建（`sub_422560` 在 `sub_42A670` 内被调，或 `sub_41C920`） | **没有** |
| `sub_422700` / `[452]←1` | 跑 | 不跑（`[452]` 原值） | **不跑**（`[452]` 保持 5） |
| `sub_421D00` 首次取指 | 首帧一次 | 不取（等玩家） | **不跑** |
| `restore_saved_scene`（var1 页/立绘/BGM/SE） | 不适用 | `sub_42A670` | **不跑**（var1/var2 被忽略；BGM 由 map Init 按 `w010` 起） |
| `node+4964`（当前块） | — | — | `snapshot[456]`（payload!=0） |

## 2. 实现

### 2.1 `adv_driver.rs`：restore-only driver 构造

* `AdvDriver::restore_only_from_progress_with_script(progress, script)`（新）：`AdvDriver::new(script)` → `apply_save_flags(&progress.record)` → `restore_save_mirror(progress)`（head28/blob/6×48B 记录/w004..w118/tail → VM 变量）→ `restore_save_clock(progress)`。**没有** `start*` / `restore_saved_scene` / `advance` / `note_adv_init_from_snapshot`。
* `AdvDriver::restore_only_from_progress(progress)`（新，生产入口）：上一函数传 `scn_parser::Script::default()` —— 原版 type=5 没有 ADV 节点/脚本 buffer；VM 停在未起播态（`current_scene()==None`、`pc()==0`、`current_line()==None`）。`AdvDriver::new` 仍会读 `id.tbl`（之后地图选事件 `jump_to_script_id` 要用）并开 `Assets`。
* `AdvDriver::note_adv_init_from_snapshot()`（新包装，转 `SaveMirror::note_adv_init_from_snapshot`）：供 `AdvSession` 的 ADV 读档路径补 `sub_422700` 语义。

### 2.2 `modes/adv/mod.rs`：`AdvSession::start` 的 restore-only 分支

* `AdvSession::prepare_adv_driver(script, loaded_save: Option<&LoadedSaveGame>, restore_only_for_map) -> Result<(AdvDriver, Option<Advance>), String>`（新，**无 Renderer 依赖**，测试直接打这条）：
  * `restore_only_for_map == true`：`AdvDriver::restore_only_from_progress(&loaded.progress)` → `enable_adv_audio_reported(&mut driver)`（开音频；失败静音继续）→ **`return Ok((driver, None))`**。不 `resume_plan`、不 `pick_script`、不 `restore_saved_scene`、不 `advance`、不写 tail。
  * `false`：原 `start` 的驱动准备段**逐字搬入**：`resume_plan`→`pick_script`→`resolve_resume_point`→`apply_save_flags`/`restore_save_mirror`/`restore_save_clock`→`enable_audio`→`start*`→（`!SavedState` 分支）`note_adv_init_from_snapshot()`→（var2 分支）`restore_saved_scene`→`advance()` 一次 → `Ok((driver, Some(initial_adv)))`。
* `AdvSession::start(..., returns_to_title, restore_only_for_map: bool)`：新增末参；先 `prepare_adv_driver`，再走原样的 UI 装配；构造调用改 `AdvScene::new_with_exit4_policy_opt(..., initial_adv)`；尾部 `apply_runtime_config` 之后：
  ```rust
  let mut session = Self(scene);
  if restore_only_for_map && !session.enter_loaded_map_block() {
      return Err("读档回地图失败：type=5 map Init（资源/表缺失）".to_owned());
  }
  Ok(session)
  ```
  失败即 `Err`（等价原版 `sub_405C70` L4124-4138 销毁并弹出新节点、把错误码交回主循环）；成功则地图在**会话建立时**已在屏，不再由 title 事后覆盖。
* `AdvScene::new_with_exit4_policy_opt(..., initial_adv: Option<Advance>, exit4_policy)`（新）：原 `new_with_exit4_policy` 改为转调它并传 `Some(initial_adv)`（既有调用方/测试签名不变）；`initial_adv == None` 时**不调 `apply_advance`**（连续状态锁存/帧成本都不跑）。
* `enter_loaded_map_block()` 保留，但现在只由上面的 restore-only 路径调用；`enter_map_from_saved_tail` / `start_map_with_block` / `MapScene::open_snapshot_in_block` 未改。

### 2.3 `modes/title/mod.rs`：两路读档改走 restore-only

* `StartAdv { loaded_save, sfx }` 与 `OverlayLoadSave { loaded_save, sfx }`：计算 `load_map_block = loaded_save_returns_to_map(...)` 后调用
  `AdvSession::start(None, adv_mode, renderer, exiter.clone(), sfx, loaded_save, true, load_map_block.is_some())`；
  成功后不再调 `session.enter_loaded_map_block()`，只打日志（`[452]=5 → 按 [456]={block} 回地图（原版请求 {5,1,1,1}；type=5 不建 ADV 节点）`）。
  `[452]!=5` 时第 8 实参为 `false` ⇒ 原 ADV 读档/新游戏路径逐字不变。
* `loaded_save_returns_to_map` 语义不变（`tail[0]==5 → Some(tail[1])`），只更新文档注释（时序 + restore-only）。

### 2.4 淡出 / 请求时序核对（结论：**已等价，未改 `title/state.rs`**）

原始时序（帧号 N 为旧 SAVELOAD 节点最后一次 Update）：

| 时刻 | 原版 | 我方（`pump_phase` Title 分支 `PhaseDrive::Frame(dt)`） |
|---|---|---|
| 确认读档 | `sub_415B00`：写 live `SaveData`、`flag\|=4`、`sub_415EC0` → 主 `.rat` `SetEffect(2)`（tick 从 `fade_in` 起） | `DialogAction::LoadSlot` 成功 → `pending_load_save = Some(loaded)`、`pending_exit = true`、`begin_fade_out()`；`frame_sprites`：`apply_pending`（`waiting_for_exit_fade`：tick<50 → 不交包）→ `advance_by(dt)` |
| 帧 N（tick 首次到 50） | `.rat` Update 到 50：发 `18501` → `sub_416030`：`IsShow==false && flag&4` → `sub_40B210(...snapshot[452],1,1)` 写请求。本帧仍画 SAVELOAD 全黑帧 | `advance_by` 把 tick 推到 50（cap=`exit_fade_tick`=50），本帧 `sprites()` 是全黑 `pfeff00`；`finish_exit_fade` 尚未跑 → `take_loaded_save()` 为 `None` |
| 帧 N+1 开头 | `sub_404B20`：`this+796` 非 0 → 取走请求 → `sub_405C70` 建新节点 + Init（type 5 → `sub_40EB70` payload!=0 → `node+4964=[456]`；或 type 1 → `sub_42B730`）→ **同一帧** Update 新节点 | `frame_sprites`：`apply_pending` → `waiting_for_exit_fade()` false → `finish_exit_fade()` → `LoadDelivered`（把 `pending_load_save` 交给 `loaded_save`）→ `advance_by`（tick 仍 50）→ sprites；随后 `take_loaded_save()` → `StartAdv` → `AdvSession::start(..., restore_only_for_map)` 在同一次 `pump_phase` 里建好 map 并出 `session.sprites()` |
| 帧 N+1 画面 | 新节点（map）首帧 | map 首帧（`MapScene::open_snapshot_in_block` 刚建好，fade-in 从 0 开始） |

⇒ 两边都是「N 画 SAVELOAD 全黑；N+1 换新节点画面」，**没有多等一帧**也**没有提前**；`18501/IsShow==false` 的到点由 `waiting_for_exit_fade()`（`tick < exit_fade_tick == fade_out == 50`）等价表达，`flag&4` 由「只有真的走了 `LoadSlot` 成功分支才有 `pending_load_save`」等价表达（`finish_exit_fade` 只在 `pending_load_save` 有值且淡出播完后才返 `LoadDelivered`；否则走既有 NewGame/退出分支）。新增 `title::tests::type5_load_delivers_only_after_saveload_fade_to_black_and_routes_to_block_456` 把 type=5 包也钉在这条通道上。

## 3. 测试与变异

新增（无 GPU、真资产；无资源目录时 `eprintln!("跳过")` 早退，与既有测试同形）：

| 测试 | 文件 | 钉住什么 |
|---|---|---|
| `type5_loaded_save_restores_state_only_and_enters_tail_456_block` | `modes/adv/mod.rs` `restore_only_map_load_tests` | 合成 GAP0（`tail=[5,2]`、`state28=[2,21,241,3,1,4,5]`、时钟 day2 14:30、flags {1,5,9,300}、w004..w023/blob/记录）字节往返 → `loaded_save_returns_to_map == Some(2)` → `prepare_adv_driver(.., true)`：`initial_adv==None`、`tail==[5,2]`、时钟 2/14/30、flags 与 flg####、w004..w118 快照值（含 w010=41、w027/w082 记录、w103 blob）、28B 原样、`current_scene==None`/`current_line==None`/`pc==0`/`script_name` 空/`lines` 空/`jumps` 空 → 建 `AdvScene`（`initial_adv=None`）+ `enter_loaded_map_block()`：`map.block()==2`（≠ `state[3]=3`）、`tbi_no()==2`、map 时钟 2/14/30 → tick 30 帧后仍在 map、driver 时钟/变量/tail/无台词/未起播不变 → `snapshot_progress` 再存档 tail 仍 `[5,2]`、state28/时钟/flags 一致 |
| `restore_only_never_advances_even_if_the_loaded_script_would_mutate_state_on_first_advance` | 同上 | 构造脚本 `\TimeSet(23:59)` + `\TimeAdd(01:00)` + `w010=99` + `w027=4242` + `w101=999` + `@1(SIDE EFFECT LINE)`。对照组（同存档恢复 + `start_first` + `advance`）证明确实改时钟/变量/取到台词；`restore_only_from_progress_with_script(progress, script)` 之后：时钟仍是 2/14:30、`w010==41`、`w027==0x6666001b`、`w101==241`、`current_scene==None`、`current_line==None`、`pc==0`、`lines` 空、tail `[5,2]` |
| `tail_1_block_still_takes_the_original_adv_load_path_with_first_advance` | 同上 | 合成小档 `tail=[1,2]`、w101=241 → `loaded_save_returns_to_map==None` → `prepare_adv_driver(.., false)`：`initial_adv.is_some()`（首屏 advance 一次）、`current_scene().is_some()`、tail 仍 `[1,2]`、时钟恢复、`w101==241`、`w010==41`；`note_adv_init_from_snapshot` 幂等；另造 `[5,3]` driver → 调 `note_adv_init_from_snapshot()` → `[1,3]`（`sub_422700` 语义：`[452]=1` 保留 `[456]`） |
| `restore_only_source_guard_has_no_fetch_no_advance_and_no_tail_write` | 同上 | 源码护栏：`prepare_adv_driver` 的 `if restore_only_for_map` 分支不得出现 `.advance(`/`.start(`/`.start_first(`/`.start_at_line(`/`.restore_saved_scene(`/`note_adv_init_from_snapshot(`/`pick_script(`/`resume_plan(`，必须走 `restore_only_from_progress(&loaded.progress)` 且以 `return Ok((driver, None))` 结束；`start` 必须 `prepare_adv_driver(...)` → `AdvScene::new_with_exit4_policy_opt(` → `if restore_only_for_map && !session.enter_loaded_map_block()`；`adv_driver::restore_only_from_progress_with_script` 体内不得有起播/取指/restore/写 tail 调用，且三恢复调用齐全 |
| `type5_load_delivers_only_after_saveload_fade_to_black_and_routes_to_block_456` | `modes/title/tests.rs` | 写盘一份 `tail=[5,2]` + `state28=[2,21,241,3,1,4,5]` 的槽 → `SceneState` 进 SAVELOAD → 确认 `LoadSlot`: 当帧不交包、`is_fading_out` / `pending_exit` / `waiting_for_exit_fade`（tick 17 < 50）；逐帧 tick 到 50 期间 `take_loaded_save()==None`、不置退出位；tick==50 仍不交（`sprites()` 画的是该帧黑屏）；`finish_exit_fade()==LoadDelivered` 后 `take_loaded_save()` 得到包、`unknown_tail_u32==[5,2]`、`unknown_18==[2,21,241,3,1,4,5]`、`loaded_save_returns_to_map==Some(2)`、无退出/新游戏位、读一次即清 |
| `type5_tail_routes_both_title_load_arms_into_restore_only_start` | `modes/title/tests.rs` | 源码护栏：`StartAdv` / `OverlayLoadSave` 两段都含 `AdvSession::start(`、`load_map_block.is_some(),`、`loaded_save_returns_to_map(`，且不再含 `session.enter_loaded_map_block()` |

变异（人工临时改、跑后已还原；`MUTATION-TEST` 注释已清）：

| 变异 | 结果 |
|---|---|
| M1：`restore_only_from_progress_with_script` 里加 `let _ = driver.start_first(); let _ = driver.advance();`（模拟「恢复后又起播取指」） | `restore_only_never_advances_...` **红**：`时钟必须是存档值（没跑 \TimeSet/\TimeAdd）left: Some(4379) right: Some(3750)`（23:59+1h=day3? 1499+2880 → 4379 分钟）；还原后绿。注意生产 `restore_only_from_progress`（空脚本）下这一变异不产生副作用 —— 所以行为断言专门走 `_with_script` 注入的「首个 advance 有副作用」脚本 |
| M2：`prepare_adv_driver` 的 restore-only 分支里加 `driver.note_adv_init_from_snapshot();`（模拟误跑 `sub_422700`） | `type5_loaded_save_restores_state_only_and_enters_tail_456_block` **红**：`sub_422700 不跑：tail 保持 [5,2]（不得被改成 [1,2]）left: [1, 2] right: [5, 2]`；还原后绿 |

回归（定向）：
* `cargo test --offline -p desktop --bin desktop restore_only` → 5 passed（含 `type5_tail_routes_both_title_load_arms_into_restore_only_start`；`type5_load_delivers_...` 另跑 1 passed）。
* `adv_session_start_restores_clock_from_loaded_save`（docs/138 源码护栏，`start`..`handle` 段首行 `driver.enable_audio()` 仍是 ADV 路径那一处 —— restore-only 的音频开在 `impl` 外的 `enable_adv_audio_reported`）→ ok。
* `windowed_game_phase_machine_can_cycle_adv_to_title_and_start_a_new_game_again`（docs 既有 title 源码护栏，仍见 `AdvSession::start(` 与 `true,`）→ ok。
* `map_esc_pause_save_load_restores_map_block_from_tail_456_payload_nonzero` → ok。
* `cargo test --offline -p desktop --test behavior_evidence` → **21 passed / 0 failed**（**只跑不改**；无 missing，无需登记新 `InputEvent::*` 行 —— 本轮未新增/移动任何 `InputEvent::*`）。
* 全量 `cargo test --offline -p desktop --bin desktop`：见 §6 收尾结果（并行代理持续改树，结果以最后一次为准）。

## 4. 仍属近似 / 未做

1. **我方仍用 `AdvSession`（`AdvScene`）这个外壳承载地图**：原版 type=5 是独立的 director 对象（`sub_40E9C0`，无 ADV 节点、无脚本、无 CGMan 的对话框对象）。我们建了一份 restore-only 的 `AdvDriver`（空脚本）+ `AdvScene`，`map: Some` 时 `tick`/`sprites`/`handle` 早退到地图分支（既有逻辑）；`save_data` 仍 `load_from(progress)` 以便再存档。可观察状态等价（时钟/变量/flags/记录/tail/backlog 空），但对象图不等价。
2. **`restore_only_from_progress` 不读剧本**：若存档 `w101` 指向的脚本缺失，原版 type=5 仍能进地图（不碰剧本），我方 restore-only 也不会因此失败（`resume_plan`/`pick_script` 都不跑）——比旧的「先起 ADV 再盖 map」更接近原版。
3. **Backlog**：原版读档 `sub_415B00` 清空 `GameData+748` 的环；type=5 不建节点、不拷贝。我方 restore-only 不调 `restore_saved_scene`，`AdvScene::backlog` 从空开始，`save_data.load_from` 只把旧 `var1` 原样装进 `SaveData`（不消费、不再存档时 `snapshot_progress` 会 `.clear()` var1/var2，docs/138）——与「读档后现场 backlog 为空」一致。**未**把 var1 里的历史塞回 `scene.backlog`（那是 type=1 大档 `sub_42A670` 的行为）。
4. **`sub_422700` 的其余副作用**（建 17+17 个文字对象、读 `ADV_RAT`/`ADV` 表、`this+304=1` 等）在 type=5 不需要；type=1 小档路径里我方仍由 `AdvScene` 构造 + `advance` 等价，不是逐指令移植。`note_adv_init_from_snapshot` 只补 tail 写回这一笔。
5. **未真开窗目视**（任务禁止启动任何游戏进程）：无 `GA_SHOT_DIR` GPU 回读 PNG；`map` 画面首帧、BGM 起播（w010=41 → `BGM_A20.wav`）靠既有真资产状态机测试（本次日志已见 `[地图] BGM 起播：w010=41 → ADV_BGM[41] = BGM_A20.wav`）；观感验收留给 lead 整合后开窗看「读档 → 渐黑 → map 原块（不是旧 ADV 画面闪现一帧）」。
6. **测试用的合成地图块**：`tbi_02.tbl` BLOCK3 在 02:14:30 无有效事件（日志 `0 个事件按钮有效`），只用于证明「进的是 `[456]=2` 的块」；真实档块号来自 `D:\ga\save\ga*.sav`（`[452]` 全 1，无一走此路径，docs/158）。
7. **未改 `title/state.rs`**：淡出判据 `tick < exit_fade_tick`（= `fade_out`=50）+ `pending_load_save` 已与 `18501/IsShow==false/flag&4` 同拍（§2.4），无需改；`exit_fade_tick` 对 SAVELOAD 仍取 50（`pfscr00.rat`；多层的 ALBUM 105 既有逻辑不变）。
8. 并行代理同时改了 `adv/mod.rs`（状态18/章节卡序号 docs/157/168）、`title/mod.rs`/`title/tests.rs`（docs/163 GPU 缓存）、`adv_driver.rs`（advance/frame_cost）、`map/mod.rs` 等；本代理每次 edit 前重读，只动 §5 所列 hunk。全量测试在并行改树期间曾多次遇到他人在编的编译错误（`menu.rs`/`map/mod.rs`/`adv/mod.rs` 的 `chapter_card_started` 改名），最终结果见 §6。

## 5. 改动文件 / 函数 / 行号（收尾时以 `git diff` 与 `git status -s` 为准）

| 文件 | 函数/位置 | 说明 |
|---|---|---|
| `apps/desktop/src/adv_driver.rs` | `AdvDriver::note_adv_init_from_snapshot`（L2089）、`AdvDriver::restore_only_from_progress_with_script`（L2182）、`AdvDriver::restore_only_from_progress`（L2199） | 新增；`SaveMirror::note_adv_init_from_snapshot`（L1272）未改 |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvScene::new_with_exit4_policy_opt`（L2574；`new_with_exit4_policy` 转调它）、`enable_adv_audio_reported`（L9919，`impl AdvSession` 前）、`AdvSession::start` 新增 `restore_only_for_map` 末参（L9933）、`AdvSession::prepare_adv_driver`（L10032）、`enter_loaded_map_block` 文档、`restore_only_map_load_tests`（L25469 起到文件末；4 条测试 L25606/L25744/L25829/L25893） | 原 `start` 的驱动准备段搬进 `prepare_adv_driver`；UI 装配与尾部保持 |
| `apps/desktop/src/modes/title/mod.rs` | `StartAdv` 分支（~L882-905；传参在 L896）、`OverlayLoadSave` 分支（~L1084-1104；传参在 L1097）、`loaded_save_returns_to_map` 文档（L1721-1733，函数 L1733） | 两路传入 `load_map_block.is_some()`；去掉事后 `enter_loaded_map_block()` |
| `apps/desktop/src/modes/title/tests.rs` | `type5_load_delivers_only_after_saveload_fade_to_black_and_routes_to_block_456`（L6909）、`type5_tail_routes_both_title_load_arms_into_restore_only_start`（L7011） | 新增测试（该文件另有并行代理 docs/163 的改动） |
| `docs/162-type5读档直接回map-恢复不起播与淡出时序.md` | 本文 | 新增 |

未改：`modes/title/state.rs`、`modes/map/*`、`behavior_evidence.rs`、`crates/*`。

## 6. 全量测试 / 收尾

### 6.1 收尾记录（2026-12-18 23:49 首次跑通全量时）

`cargo test --offline -p desktop --bin desktop`（日志 `_tmp/impl-type5-direct-restore/desktop_tests.log`）：

```
test result: FAILED. 1517 passed; 4 failed; 9 ignored; 0 measured; 0 filtered out; finished in 98.66s
```

4 条失败**不在本任务改动范围内**，全部落在并行代理正在改的文件/新测试里（同刻 `git diff --stat` 显示
`menu.rs`/`param_win.rs`/`rat_layer.rs`/`map/mod.rs`/`tex_cache.rs` 等都在被改；本代理未改这些文件）：

| 失败测试 | 位置 | 失败点 |
|---|---|---|
| `modes::adv::menu::tests::escape_without_loaded_scene_is_swallowed` | `adv/menu.rs:1653` | `left: Close right: Ignored`（menu 代理 docs/163 改动区） |
| `modes::adv::param_win::tests::clicking_close_during_entry_still_leaves` | `adv/param_win.rs:1206` | 新测试（param_win/gpu 缓存代理） |
| `modes::adv::rat_layer::tests::same_tick_messages_follow_cgman_tree_priority_not_slot_number` | `adv/rat_layer.rs:3813` | `anim_flag` 槽残留断言（rat_layer 代理） |
| `modes::adv::map_mode_tests::adv_map_gate_routes_pointer_down_up_and_drops_synthesized_click` | `adv/mod.rs:23524`（map 代理新增 docs/164 测试） | `scene.driver.script_name()` 期望 `"IDS0001"` 实得 `""`（`AdvDriver::new`/`start_first` 从不设 `script_name`，与本任务无关；`map_scene_with_assets` 是既有 helper） |

本任务相关的全部测试（5 条 `restore_only`/`type5_tail_routes...` + `type5_load_delivers...` + 既有
`adv_session_start_restores_clock_from_loaded_save` / `windowed_game_phase_machine_can_cycle_...` /
`map_esc_pause_save_load_restores_map_block_...`）在其时的编译产物里均通过。

### 6.2 第二次全量（2026-12-18 23:59，并行代理继续改树后）

编译恢复后再跑：`1517 passed; 7 failed; 9 ignored`（同一日志文件覆盖）。失败集合变了 ——
`rat_layer` 那条已转绿，`adv_driver` 新增 3 条失败（状态 18 代理正在改 `advance`/`frame_cost`），
`param_win` 的失败测试名也换成另一条：

| 失败测试 | 位置 | 归属（并行） |
|---|---|---|
| `adv_driver::frame_cost_tests::blocking_rat_show_and_clear_report_rathold` | `adv_driver.rs:6780` | 状态 18 代理（`advance`/`frame_cost`） |
| `adv_driver::frame_cost_tests::rat_commands_end_the_frame_before_a_following_zero_status_command` | `adv_driver.rs:6872` | 同上 |
| `adv_driver::tests::implemented_rat_commands_are_not_counted_as_unimplemented` | `adv_driver.rs:6400` | 同上 |
| `modes::adv::map_mode_tests::adv_map_gate_routes_pointer_down_up_and_drops_synthesized_click` | `adv/mod.rs:23574` | map 精确点击代理（docs/164 新测试） |
| `modes::adv::menu::tests::escape_without_loaded_scene_is_swallowed` | `adv/menu.rs:1653` | menu/GPU 缓存代理 |
| `modes::adv::param_win::tests::real_close_button_hover_shows_psbtn00f_and_leave_restores_normal` | `adv/param_win.rs:1242` | param_win 代理 |
| `modes::map::tests::map_textures_go_through_tex_cache_with_default_gpu_key_and_keep_pixels` | `map/mod.rs:3914` | GPU 缓存 / map 代理 |

本任务的 6 条新测试 + 3 条既有护栏/回归在同一次全量里全部 `ok`（见日志）。
`cargo test --offline -p desktop --test behavior_evidence`：**21 passed / 0 failed**（160.14s，复跑；
仍无 missing / 无新增 ledger 行——本轮没有新增或移动任何 `InputEvent::*`）。

### 6.3 最终说明

两次全量的失败集合不同（4 条 → 7 条，且 `rat_layer` 一条已转绿、`param_win` 换了名字），说明它们都是
并行代理在编中的代码；`adv_driver.rs` 内本任务只新增 `note_adv_init_from_snapshot` 包装与两个
`restore_only_*` 构造（在 `restore_save_clock` 之后），没有改 `advance`/`frame_cost`。
全量跑完后并行代理仍在编辑（`page_cursor.rs` / `auto_layer.rs` / `title/load.rs` 的 `Vec<_>` 类型
错误、`menu.rs` 等），工作树在 23:49 之后再次出现临时编译错误；因此最终交付以各代理收口后 lead 的
合并树全量跑为准。本任务未 commit / push / checkout / stash / add。

`git status -s`（本任务相关的 5 个路径，收尾时）：

```
 M apps/desktop/src/adv_driver.rs
 M apps/desktop/src/modes/adv/mod.rs
 M apps/desktop/src/modes/title/mod.rs
 M apps/desktop/src/modes/title/tests.rs
?? docs/162-type5读档直接回map-恢复不起播与淡出时序.md
```

（`git status -s` 里其余 M 项为并行代理的改动；`.rs` 五文件 CRLF=0。）
