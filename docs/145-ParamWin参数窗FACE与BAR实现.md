# 145 · `\ParamWin` 参数窗 FACE + BAR 实现（docs/144 §3 P0）

> 2026-12-18 · 实现任务 `p18-paramwin-faces-bars`（claude 子代理 `impl-paramwin-faces-bars`）
> 基线 **HEAD = `230da00`**（工作区里另有其它代理对 `adv_driver.rs` / `audio/adv_audio.rs` /
> `adv/mod.rs` / `portrait.rs` / `map/*` 的未提交改动；本任务只改 `adv/param_win.rs` 与
> `adv/mod.rs` 中参数窗相关的最小 hunk）。
> **未启动任何游戏进程**、未跑 GPU 截图、未 commit/push/checkout/stash/add；
> 临时物在 `_tmp/impl-paramwin-faces-bars/`（`disasm_dll.py`、`vtable*.py`、`jt*.py`、`bars_hdr.py`、
> `full_bin_tests.log`、`behavior_evidence.log`）。
> 伪 C 行号是 `reverse/ida_pseudo/GA_chs_window.c`（可执行文件）与
> `reverse/ida_pseudo/Iks2DGrp.c`（Iks2DGrp）；机器码由 `tools/disasm.py`（exe）与
> `_tmp/impl-paramwin-faces-bars/disasm_dll.py`（DLL，pefile+capstone 只读）复核。

## 0. 结论速览

1. **玩家看到的 5 个"空面板"现在有内容了**：`AdvScene::start_param_win` 从
   `AdvDriver::save_mirror().trailer_records`（`[[u8; 48]; 6]`）取 6×48B 记录快照 → 纯函数
   `param_win::build_plan(&ParamTable, &records)` → `ParamWindow::with_plan(plan)`。
   `ParamWindow::ensure_loaded` 在**第一帧绘制**时用真 `Assets` 装载 5 张 FACE（`.rat` →
   `RatScene`，与 BASE/BASE2 同一 `scene_from_rat` 路径）与 `Σn` 颗 BAR（`.t32` 头解析 +
   像素解码 + `Renderer::upload`），并推进 / 绘制 / 回收。
2. **FACE**：`Psf%02d_%02d.rat`（225×177，`OpenGObj(...,1)` = `RatScene::new` 自带
   `SetEffect(1)`），随窗推进到 `fade_in = 23` tick 静止；`0x48AB/170` 退场时原版
   `sub_414170` 对 `[this+16]` 里每条 24B 记录的 `+0`（= FACE 句柄）调 `SetEffect(2,0)`
   ⇒ **FACE 与 BASE/BASE2 一起淡出**（先前"退场 FACE 如何消失"的未定项已由机器码/伪 C 解决：
   `0x4141B8..0x414259` 循环里 `*(*(*(this+16)+4)+v8)` 正是 Init `sub_414350` 存的 FACE 句柄）。
3. **BAR**：每角色 `n = clamp((11*record+0x10 − 1) / max(1, record+0x14), 0, 10)` 颗
   `pspmb%d_%d.t32`（7×6；坐标取 T32 头 `+0x0C/+0x10` 的 `posX/posY`）。`OpenGObj(...,0)`
   ⇒ 初始**隐藏**（`Show(0)` 置 `obj+8 & 1`）；BASE 到 `fade_in` 冻结（`0x4845` + `IsShow(BASE)`）
   才 `sub_414090(this,1)`：每角色 `v6=50`，第 k 颗 `SetEffect(1, v6)`，然后 `v6 += 50`（每角色重置）。
4. **★ 新的机器码结论：`50*(k+1)` 是淡入「时长」不是「延时」**。
   `CGMan::SetEffect(cman, obj, 1|2, k1, 0, 0)`（导出签名 `...GOBJ_EFFECT@@KKK@Z`）对
   `GetType()!=0x2000` 的 `CGTexObj` 把 effect 1/2 换成 mode `0x1000000`，经 vtable+0x14
   `CGTexObj::SetEffect`（`0x6208E2C0`）把 **`k1` 写进 `obj+0x40` = 时长**（`max(1,k1)`），
   同时写 `obj+0x44/+0x45` 起/止 α（`obj+0x3C` elapsed=0）——**没有"延时开始"的字段**。
   所以 Armed 那一刻所有 BAR 同时开始淡入（α=0），第 k 颗用 `50*(k+1)` ms 走完到自身 α；
   退场 `SetEffect(2, 50)` 是每颗 50ms 淡出。每帧 `sub_6208E910` 的 `0x1000000` 分支用
   `min(dt, 17)` 推进 elapsed 做整数线性插值；到终点 effect 1 保持可见、effect 2 置隐藏。
5. **层序**（同一个 CGMan 红黑树按 priority 升序）：BASE `psscr00.rat` = **49426**
   → BASE2 `psscr01.rat`（`pseff01.prm` 黑幕，全屏） = **49745** → FACE / BAR
   （原版 `OpenGObj` 后立刻 `CGMan::SetPriority(cman, obj, 0x20000)` = **131072**，覆盖
   FACE 文件头里的 49665 等值；同优先级按加入顺序：先 5 张 FACE，再 BAR）。`sprites()` 输出
   `BASE → BASE2 → FACE → BAR`（`docs/144` §2.4 的未定项 3 已按此落地）。
6. **测试**：新增 15 条（`param_win.rs` 13 + `adv/mod.rs` 2），全量
   `cargo test -p desktop --bin desktop`：**1406 passed / 0 failed / 7 ignored**；
   `cargo test -p desktop --test behavior_evidence`：**21 passed / 0 failed**。
   变异 M1/M2/M3 均红（§6）。

## 1. 原版证据（Init / 消息 / SetEffect）

### 1.1 Init `0x413680`（伪 C `GA_chs_window.c:15139-15600`）

| 伪 C 行 | 机器码要点 | 含义 |
|---:|---|---|
| 15389-15395 | `v26 = *(*(this+4)+776)`；`v27=*(v26+732)`；`v73=(*(v26+736)-v27)/48` | 角色记录向量 = `game+0x776` 的 6×48B = 我方 `SaveMirror::trailer_records` |
| 15396-15416 | `this[16]` 是 24B 记录的 vector：`+0` FACE 句柄、`+4` BAR 数、`+8/+12/+16` BAR 句柄 vector | `sub_414350(*(this+16)+8, 1, &v89)` 把 `{face, ...}` 记入 |
| 15464-15473 | `GetIntFromIdx(param, i)` → `v87`；`v40 = *(record+0)+2`；`wsprintfA(v96, FACE, v87, v40)` | FACE 名 = `Psf%02d_%02d.rat`，第二参 **record+0 + 2** |
| 15480-15488 | `OpenGObj(cman, v96, 1)`；失败 → `goto LABEL_84`（仍成功）；`SetPriority(cman, face, 0x20000)` | FACE = type 2000 `.rat`；**`OpenGObj(...,1)` 即 `SetEffect(1)`**；priority 被覆盖成 0x20000 |
| 15491-15511 | `v44 = (record+20 <= 1) ? 1 : record+20`；`v46 = (11*record+16 − 1)/v44`；`<=0 → 0`；`>=10 → 10` | 柱数公式（向零截断；分母 `max(1, record+20)`） |
| 15530-15557 | `for k in 0..v46`：`wsprintfA(v96, BAR, v87, k)`；`OpenGObj(cman, v96, 0)`；`SetPriority(..., 0x20000)` | BAR = 裸 `CGTexObj`，**`OpenGObj(...,0)` = 初始隐藏** |
| 15538-15540 | `v78 += 1`；`v75 += 48`；`v72 += 24`；`while v78 < v73` | 角色循环，每角色一条 24B 记录 |

- `param.tbl [PARAM]` 的 `PARAM#0..4 = 2 3 4 5 6`（`params.len()==5`）。`GetIntFromIdx` 取不到 →
  `wsprintfA(FACE, byte_4D36BC, ...)` 失败 → FACE `OpenGObj` 失败 → `goto LABEL_84`：
  **只做出前 5 个角色**（第 6 条记录不会产生 `PARAM#5`）——我方 `build_plan` 在
  `face_name(i, ..) == None` 时 `break` 即此语义。
- `OpenGObj` 第三参 `1`/`0` 的去向：`CGMan::OpenGObjFromCMem`（伪 C 7506）
  `(*(vtable+24))(obj, a4)` = `Show(obj, a4)`（CGTexObj `0x6208EC10`）：
  `a2=1` 清隐藏位；`a2=0` 置 `obj+8 |= 0x2001` 并 `SetEffect(0)` ⇒ 隐藏。

### 1.2 `sub_414090(this, a2)`（伪 C 15618-15678；exe 反汇编 `0x414090-0x414163` 核对）

```
v4 = (this[4].end - this[4].begin)/24          ; 24B 记录条数
for each 24B record (v11 = 0,24,...):
    v6 = 50                                    ; ★ 每角色重置
    for (k = 0; k < *(record+4); k++):
        bar = *(*(record+12) + 4*k)            ; BAR 句柄
        CGMan::SetEffect(cman, bar, 2 - (a2 != 0), v6, 0, 0)
        if (a2) v6 += 50                       ; a2=1 → 50,100,...,500 ；a2=0 → 固定 50
this[7] |= 1                                   ; flags bit0（入场完成）
```

- a2=1（Armed）：第 k 颗 effect=1、k1=`50*(k+1)`；a2=0（退场）：每颗 effect=2、k1=`50`。
- 反汇编 `0x414104-0x41410E`：`push 0 / push 0 / push ebp(v6) / push esi(effect 1|2) / push edx(bar)`，
  `ecx = *(this+0xc) = cman`，`call [0x4d30b8]`。

### 1.3 `sub_414170` 消息与 `sub_414260` Esc（伪 C 15682-15771；反汇编 `0x414170-0x4142AA` 核对）

| 消息 | 伪 C 行 | 行为 |
|---|---:|---|
| `0x4845`（18629，effect 完成）+ `a3 == BASE` + `IsShow(BASE)` 真 | 15690-15699 | `sub_414090(this, 1)`（只发一次；此后 flags bit0 已置位） |
| `0x4845` + `a3 == BASE` + `IsShow(BASE)` 假 | 15700-15705 | `req+8 = 5`、`req+12 = 0` ⇒ 节点出栈 |
| `0x48AB`（18603）+ `a3 == 170` | 15710-15739 | `sub_414090(this,0)`；`SetEffect(cman, BASE, 2, 0, 0, 0)`；`SetEffect(cman, BASE2, 2, 0, 0, 0)`；**对 `this[16]` 的每条 24B 记录：`SetEffect(cman, *(record+0) = FACE, 2, 0, 0, 0)`**；`flags &= ~1` |
| `0x414260`（OnKeyDown，vk=27 Esc） | 15750-15768 | 仅 `flags & 1` 时：清 bit0、`SysSE(2)`、`PostMessage(hwnd, 0x48AB, 170, 0)` |

⇒ **退场 FACE 怎么消失**（docs/144 §2.4 未定项 2）：不是"随窗一起消失"的近似，而是原版显式
`CGTexObj`→`CGRatObj::SetEffect(2, 0)`（FACE 是 `.rat`，`GetType()==0x2000`，`CGMan::SetEffect`
直接透传 effect=2）⇒ 从 `fade_in=23` 播到 `fade_out=55`、`Show(0)`。我方 `begin_leave()` 对
每个 `faces[i]` 调 `RatScene::start_fade_out()` 即此。

### 1.4 `CGMan::SetEffect`（DLL `0x62089C20-0x62089DA6`；伪 C 8072-8148）

- 导出名 `?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z` = `(hGObj, e, k1, k2, k3)`，`ret 0x14`。
- `GetType()==0x2000`（`CGRatObj`）→ **直接透传 `(obj, e, 0,0,0,0)`**（`0x62089C78-0x62089C85`）。
- 否则（`CGTexObj`，`GetType()==0x200`，见 `docs/92` 的虚表表）：
  - effect 1（`0x62089CC9`）：mode `eax=0x1000000`；`v11=0`（= `a4` 起始 α）；`a1=HIBYTE(obj+0x78)`（= `a5` 目标 α）；
  - effect 2（`0x62089CDE`）：mode `0x1000000`；`v11=HIBYTE(obj+0x78)`；`a1=0`；
  - 转发 `vtable+0x14(obj, mode, k2, v11, a1, k1)`（`0x62089D45-0x62089D5E`，第 1 个 push 是 `k1` = 内部第 6 参）。
  - 与 `docs/37` §5.2 的映射一致：内部 `(this, mode, a3=k2, a4=起始α, a5=目标α, a6=k1)`。

### 1.5 `CGTexObj::SetEffect`（DLL `0x6208E2C0-0x6208E8E5`；伪 C 12164-12555）

- 虚表 `0x6210C760` slots：`+0x14 = 0x6208E2C0`、`+0x18 = 0x6208EC10`(Show)、`+0x24 = 0x62099750`(GetType→0x200)、`+0x28 = 0x6208D580`(Update)。
- 开头（伪 C 12180-12183）：`obj+8 = (obj+8 & ~0x20) | 0x2010`。
- `case 0x1000000`（effect 1 / 2 都走这里，伪 C 12188-12251）：
  - `+69 (0x45) = a5`（目标 α）；`+68 (0x44) = +70 (0x46) = a4`（起始 α）；`+60 (0x3C) = 0`；
  - `+64 (0x40) = a6 ? a6 : 1`（**时长**，毫秒）；
  - `+72 (0x48) = obj+120 (0x78)`（对象自身 diffuse）；`+76 (0x4C) = (obj+0x78 & 0xFFFFFF) | (a4 << 24)`；
  - 机器码 `0x6208E81B-0x6208E825`：`and edx,0xffffff` / **`and al,0xFE`**（**清 `obj+8` bit0 隐藏位**）/ `or ecx,edx` / `mov [esi+8],eax`。
- ⇒ effect 1：α `0 → HIBYTE(obj+0x78)`，时长 `max(1,k1)`；effect 2：α `HIBYTE(obj+0x78) → 0`，时长 `max(1,k1)`。
- 结论：**`k1` 是时长**。`sub_414090` 传的 `v6=50*(k+1)` 使每颗 BAR 的淡入**时长**依次为
  50/100/…/500ms（同时开始），不是延时 50/100/…ms 后再开始。

### 1.6 effect 推进 `sub_6208E910`（DLL `0x6208E910-0x6208EC08`；伪 C 12559-12709）

`CGTexObj::Update`（vtable+0x28 `0x6208D580`）开头调 `(*vtable[0])(this, ms)` = `sub_6208E910`。

- 12579-12587：`(obj+8 & 0x10)==0` 或 `(obj+8 & 1)!=0` → `return 0`（没有 effect / 隐藏 不推进）。
- 12588-12594：`v4 = a2; if (a2 >= 17) v4 = 17;`（**每帧步长上限 17ms**）；
  `elapsed = min(elapsed + v4, duration)`。
- 12595-12599：`v11 = (u8)(start + elapsed * (end − start) / duration)`（C 整数除法向零截断）。
- `0x1000000` 分支（12636-12663）：
  - `v11 == end` → 完成：`type = 0`；若 `HIBYTE(obj+0x78) == end`（effect 1 到自身 α）→
    保持可见结束；若 `end == 0`（effect 2）→ `obj+8 |= 1` **隐藏**；
  - 否则若 `v11 != obj+0x46` → `obj+0x46 = v11`、`obj+0x4C = (v11 << 24) | (obj+0x48 & 0xFFFFFF)`；
  - 标脏 `0x2000`。
- 注：`v11` 由 `start + elapsed*(end-start)/duration` 算出并在到 `end` 时直接返回 `end`
  （所以 16*255/50=81 这类整数截断是原版的）。

### 1.7 层序（priority）

| 层 | 资源 | priority | 依据 |
|---|---|---:|---|
| BASE | `psscr00.rat`（32 objects，`psbase.tbm` + …） | **49426** | `tools/probe_rat.py --name psscr00.rat` → `priority=49426`；与 `docs/144` 一致 |
| BASE2 | `psscr01.rat`（1 object `pseff01.prm`，全屏黑幕） | **49745** | `probe_rat.py` → `priority=49745` |
| FACE | `Psf02_02.rat` … | 文件头 49665 等 → **被 `SetPriority(...,0x20000)` 覆盖** | Init 15488；`probe_rat.py` 的 49665 是覆盖前的值 |
| BAR | `pspmb*.t32`（头 priority 0x0000C200 → 同样被覆盖） | **0x20000 = 131072** | Init 15555 |

⇒ 画序 = BASE → BASE2（黑幕）→ FACE → BAR（同 priority 按 Init 的加入顺序：先 5 张 FACE，
每角色再 BAR）。我方 `ParamWindow::sprites()` 按此顺序 push；`push_param_win` 仍把整个窗放在
ADV 层之后、自绘指针之前（既有测试 `paramwin_is_pushed_above_the_chapter_card_and_below_the_cursor`）。

## 2. 改动清单（文件 / 函数 / 行号，按本次交付时工作区）

### 2.1 `apps/desktop/src/modes/adv/param_win.rs`

| 行号 | 项 | 说明 |
|---:|---|---|
| 54-72 | 模块文档 | 删掉"不画 FACE/BAR"的旧边界；补 FACE/BAR 画什么、时序、`50*(k+1)` 是时长的结论 |
| 226 | `struct RecordFields` | `recent` / `trust` / `trust_max` 三个 i32 + `from_record(&[u8;48])`（只读 `+0` / `+0x10` / `+0x14`，小端） |
| 249 | `struct FacePlan` | `name` / `char_index` / `recent` |
| 260 | `struct BarPlan` | `name` / `char_index` / `k` / `fade_in_ms = 50*(k+1)` |
| 274 | `struct ParamPlan` | `faces: Vec<FacePlan>` + `bars: Vec<BarPlan>`（默认空） |
| 290 | `fn build_plan(&ParamTable, &[[u8;48]]) -> ParamPlan` | 纯函数；记录 → `face_name(i, recent)`（`None` ⇒ `break`）→ `bar_count` → 逐颗 `bar_name(i,k)` + `fade_in_ms` |
| 392-406 | `const BAR_FULL_ALPHA=255` / `BAR_MAX_STEP_MS=17` / `BAR_FADE_OUT_MS=50` / `enum BarEffect {None, FadeIn, FadeOut}` | `CGTexObj` effect 子集的常量与状态枚举 |
| 421 | `struct BarTile` | 名字/角色/序号/`pos`/`size`/`texture`/`hidden`/`effect`/`start_alpha`/`end_alpha`/`alpha`/`elapsed_ms`/`duration_ms`/`fade_in_ms` |
| 458-527 | `BarTile::{new, start_fade_in, start_fade_out, advance, sprite}` | 初始隐藏；`SetEffect(1, v6)` / `SetEffect(2,50)`；`advance` 用 `min(dt,17)` + 整数线性插值；`sprite()` 仅非隐藏且有句柄时产出（`SpriteDraw::new(tex,pos).with_alpha(alpha)`） |
| 536 | `fn load_bar(assets, renderer, plan) -> Result<BarTile, String>` | 读 T32 → `Header::parse` → `Surface::decode` → 尺寸一致检查 → `renderer.upload` → `BarTile::new(plan, (pos_x,pos_y),(w,h),id)` |
| 547-579 | `struct ParamWindow` 新字段 | `plan` / `faces: Vec<Option<RatScene>>` / `bars: Vec<BarTile>` / `details_loaded: bool`（原 `entries`/`rats`/`scenes`/`phase`/`frames_without_scene` 保留） |
| 598-614 | `with_plan` / `face_count` / `bar_count_planned` /（测试）`plan()` | 接线与诊断 |
| 673-720 | `tick` | FACE 每帧 `advance(delta)`；`Entering→Armed` 时对每颗 BAR `start_fade_in()`；`Armed`/`Leaving` 每帧 `bar.advance(delta)`；BASE `is_hidden` ⇒ `Finished`（逻辑不变） |
| 736 | `begin_leave` | BASE/BASE2 `start_fade_out()`（原有）+ 每张 FACE `start_fade_out()`（`sub_414170`）+ 每颗 BAR `start_fade_out()`（`SetEffect(2,50)`） |
| 788 | `ensure_loaded` | 守卫加 `&& self.details_loaded`；BASE 装上后调 `load_details`（只一次） |
| 827 | `load_details` | 逐 FACE：读 → `Rat::parse` → `scene_from_rat(..., &plan.name)`，失败 `None`；逐 BAR：`load_bar`，失败跳过并日志（不冻 ADV） |
| 854 | `sprites` | `BASE → BASE2 → FACE → BAR` |
| 871 | `drain_textures` | BASE/BASE2 + 每张 FACE（`RatScene::drain_textures`）+ 每颗 BAR（`texture.take()`） |
| 904 | `for_test_with_plan` | 无 GPU 测试构造（plan + faces + bars + `details_loaded=true`）；原 `for_test` 保留 |
| 1304-2010 | 13 条新测试 | 见 §4 |

`#[allow(dead_code)]` 从 `face_name` / `bar_name` / `bar_count` / `render_template` 去掉（已在生产
路径被调用）。production 代码仍**没有** `.rat`/`.t32` 文件名字面量（既有测试
`paramwin_entries_come_from_the_table_not_a_literal` 通过）。

### 2.2 `apps/desktop/src/modes/adv/mod.rs`

| 行�� | 项 | 说明 |
|---:|---|---|
| 3601-3614 | `AdvScene::start_param_win` | `let records = self.driver.save_mirror().trailer_records;`（Copy 出 6×48B 快照）→ `let plan = param_win::build_plan(&table, &records);` → `ParamWindow::new(entries, rats).with_plan(plan)`；日志多打 `N FACE / M BAR` |
| 19154-19270 | 测试 `real_scripts_0224_and_9997_reach_paramwin_with_nonzero_mirror_records` | 真 `0224.scn` / `9997.scn` 解码文本找 `\ParamWin` 行 → 所在 `IDS` 场景 → `start_at_line(scene, pw_line-1)` 从 `\gfade` 起播经真指令流到 `\ParamWin` → 断言 `state.param_win` + `text_clear_seq==1` + `trailer_records` 的 `RecordFields` + 真 `param.tbl` 上 `build_plan` 的 FACE/BAR 名 |
| 19272-19317 | 测试 `start_param_win_builds_faces_and_bars_from_the_mirror_records` | 带真 `Assets` 的 `AdvScene` + 写非零 w027/w031/w032/w038/w042/w043 的合成脚本 → `advance_to_param_win` → `tick(0.016)` → `win.plan() == build_plan(&table, &mirror.trailer_records)`；5 FACE / 11 BAR；`Psf02_04.rat`、`Psf03_00.rat`、`pspmb2_0.t32`、`pspmb3_0.t32` |

未改 `AdvScene` 的输入处理（`on_input` 的 `param_win` 分支原样）⇒ **没有新增 `InputEvent::*` 扫描站点**。

## 3. 时序（实现后）

```
Init（start_param_win，tick 里请求到达）: 读 param.tbl → 读/解析 BASE、BASE2 → 记录快照 → build_plan → ParamWindow::with_plan
第一帧 sprites(): ensure_loaded()
     ├─ 读 BASE/BASE2 → scene_from_rat（RatScene::new = SetEffect(1)，effect_tick=0）
     ├─ 每张 FACE：读 .rat → RatScene（SetEffect(1)，effect_tick=0）
     └─ 每颗 BAR：读 .t32 → Header/Surface → upload → BarTile::new（hidden=true，无 effect）
Entering（每帧 tick(dt, ctrl)）:
     delta = dt*1000（Ctrl 按住时 ×10）
     BASE/BASE2.advance(delta)；每个 FACE.advance(delta)
     BAR 全部 hidden，不产出精灵
     BASE.is_frozen()（effect_tick == fade_in == 23）→ Armed：对每颗 BAR start_fade_in()
        （= sub_414090(this,1)：SetEffect(1, 50*(k+1))；hidden=false；start=0,end=255,elapsed=0,duration=50*(k+1)）
Armed（每帧）:
     每颗 BAR.advance(dt) : step=min(dt,17); elapsed=min(elapsed+step,duration)
         alpha = start + elapsed*(end-start)/duration（整数、向零截断）
     BAR 可见（含 alpha=0 的帧），依次随各自 duration 到 255 后保持可见、effect=None
     输入：Esc 仅 Armed 才 press_escape()；点中 170 任何时候都 begin_leave()
Leaving（Esc / 170）:
     begin_leave(): BASE/BASE2.start_fade_out()；每个 FACE.start_fade_out()；每颗 BAR.start_fade_out()
         （= SetEffect(2, 50)：start=255,end=0,elapsed=0,duration=50,hidden=false）
     每帧：scenes/FACE advance(delta)；BAR.advance(delta)（固定 50ms → 4 帧到 0 → hidden）
     BASE.is_hidden() → Finished（BASE/FACE 因同一 fade_in=23 / fade_out=55 同时到 Show(0)；
        32 帧到达 fade_out，下一帧 `loc_62094BD4` 置 hidden → 第 33 帧 Finished）
Finished → param_win 出栈到 param_win_gc → 下一次有 Renderer 时 drain_textures → free_texture
```

- 入场中（Entering）就点 170：`sub_414090(this,0)` 在真机上也会对**每颗** BAR 调
  `SetEffect(2,50)`（`CGTexObj::SetEffect` 清隐藏位），所以 BAR 会以 α=255 出现再 50ms 淡出；
  本实现 `start_fade_out()` 同样 `hidden=false, alpha=255`（测试 ⑩ 钉住）。这是原版行为，不是 bug。
- 不复制 Ctrl 对 effect 的加速：原版 `ms *= 10` 只在 `!(flags&1)`（Entering）时发生；Armed 后
  Ctrl 不加速；且 `sub_6208E910` 每帧把步长钳在 17ms。我方 `delta` 仅在 Entering ×10，BAR 的
  `advance` 内再 `min(dt,17)`。
- 未复刻的细节：`SetEffect` 完成时 `sub_6208E910` 会 `PostMessage(0x4845, bar)`；参数窗的
  `0x414170` 只认 `a3 == BASE`，BAR 的完成消息被忽略 ⇒ 我方不给 BAR 发消息、不依赖它。
- 未复刻的细节：`sub_414090(this,0)` 末尾按伪 C 也已 `flags |= 1`；若 Leaving 期间再按 Esc 原版会
  再次合成 `0x48AB/170` 重播退场；我方 `press_escape`/`click` 在 `Leaving` 时直接返回 false
  （与本次改动前一致，不是 FACE/BAR 引入的）。

## 4. 测试（无 GPU、真数据）

新增 15 条（全部离线）

`apps/desktop/src/modes/adv/param_win.rs`（`modes::adv::param_win::tests`）：

| 行 | 测试 | 钉住什么 |
|---:|---|---|
| 1304 | `record_fields_read_offsets_0_16_20_as_signed_i32` | `+0/+0x10/+0x14` 小端 i32（负值符号扩展；其它字节垃圾不影响） |
| 1331 | `build_plan_initial_records_give_five_faces_and_one_bar` | 初始记录（w027=0，w031=60，w032=6,4,5,4,2）→ 5 张 `Psf02_02..Psf06_02.rat` + `[pspmb2_0.t32, char 0, k 0, 50ms]`；第 6 条记录不产生角色 |
| 1368 | `build_plan_face_suffix_covers_all_five_levels` | `recent = -2..=+2` → `_00.._04`，逐角色逐档 25 种名字 |
| 1388 | `bar_count_formula_zero_negative_and_cap_edges` | `(55,60)=10`、`(0,60)=0`、负分子→0、分母 `max(1,·)`（含负数/0）、中间值、截断到 10 |
| 1436 | `build_plan_fade_in_ms_is_50_ms_steps_reset_per_character` | 每角色内 `fade_in_ms = 50*(k+1)`（50..500），**每角色重置**；n=0 角色不产生；n 截 10；`PARAM#5` 缺 → 5 角色 |
| 1500 | `real_face_assets_25_are_readable_and_land_on_the_documented_rest_positions` | 真容器 25 张 FACE 全部可读可解析（fps 60/fade_in 23/fade_out 55、1 贴图 225×177）；静止帧 `plan_frame_dual_with_prm(rat, 23, 23, …)` 位置 = `(206,148)/(15,35)/(15,261)/(398,35)/(398,261)`、尺寸 225×177、α 255 |
| 1567 | `real_bar_assets_50_are_readable_with_t32_header_coordinates` | 真容器 50 块 BAR：名字 `pspmb{2+i}_{k}.t32`，T32 头 7×6，`posX = 起点+7k`、`posY` 固定（起点 `(302,335)/(111,222)/(111,448)/(494,222)/(494,448)`），非加色，解码 7×6 有非零 α；`BarTile::new` 用头坐标 |
| 1633 | `bars_stay_hidden_entering_then_fade_in_over_50ms_steps_after_armed` | Entering 全隐藏且 sprites 无 BAR；Armed 那一帧 11 颗都 `FadeIn`/`elapsed=0`/α=0，duration 50..500/重置 50；第 1 帧 α=81/40/8（**同时开始**）；4 帧后 k=0 到 255 其余 163/32；第 32 帧全部完成；单帧 1000ms 被钳 17ms |
| 1702 | `escape_fades_face_and_base_512ms_and_every_bar_out_over_fixed_50ms` | Esc（Armed 后）：每颗 BAR `FadeOut`、α=255、duration=50；FACE 与 BASE 同 tick 开始淡出；一帧后 174（固定 50 不随 k）；4 帧后 BAR 全部隐藏、sprites 无 BAR 且 phase 仍 Leaving；第 33 帧 Finished 且 FACE 隐藏 |
| 1756 | `close_during_entry_still_fades_bars_out_over_50ms` | Entering 中 `begin_leave`（= 0x48AB/170）：每颗 BAR `FadeOut`、α=255、未隐藏；FACE 从 fade_in 进 SetEffect(2)；4 帧后隐藏 |
| 1786 | `sprites_are_ordered_base_base2_faces_then_bars` | 合成"像 GPU 一样"的场景：x 序列 `[0,100 | 0,100,200 | 0…300 | 0…300 | 302,309]` = BASE→BASE2→FACE→BAR；Armed 时 BAR α=0，下一帧 81/40 |
| 1866 | `drain_textures_returns_every_scene_face_and_bar_handle_once` | 2+3+4+4+2=15 个句柄一次交清（含 7000/7001），第二次为空，之后 sprites 为空 |
| 1931 | `real_initial_snapshot_drain_count_is_base_plus_base2_plus_five_faces_plus_one_bar` | 真数据（初始记录）：`BASE 13 + BASE2 0 + FACE 5 + BAR 1 = 19` 个贴图句柄（BASE2 只有 `pseff01.prm` 无句柄）；切到 `scene_like_gpu_without_upload`（真 `.rat` + 真尺寸表 + 真 PrmTable）逐层 drain 计数一致 |

`apps/desktop/src/modes/adv/mod.rs`（`modes::adv::param_win_overlay_tests`）：

| 行 | 测试 | 钉住什么 |
|---:|---|---|
| 19163 | `real_scripts_0224_and_9997_reach_paramwin_with_nonzero_mirror_records` | 真 `0224.scn` / `9997.scn`：解码文本找 `\ParamWin` → 所在 `IDS` 场景 → `start_at_line(scene, line-1)` 从 `\gfade` 起播 → `AdvDriver::advance` 到 `state.param_win`（并 `text_clear_seq==1`）；把镜像种成非零（组 0：`w027=+2,w031=60,w032=55`；组 1：`w038=-2,w042=80,w043=10`）后断言 `trailer_records` 的 `RecordFields`（2/55/60、-2/10/80、其余 4 组为 0）；真 `param.tbl` 上 `build_plan` = `Psf02_04 / Psf03_00 / Psf04_02 / Psf05_02 / Psf06_02` + `pspmb2_0..9`(50..500ms) + `pspmb3_0`(50ms) |
| 19276 | `start_param_win_builds_faces_and_bars_from_the_mirror_records` | 真 `Assets` + 合成脚本（写 w027/w031/w032/w038/w042/w043）→ `advance_to_param_win` → `tick(0.016)` → 生产 `start_param_win` 起了参数窗；`win.plan() == build_plan(&table, &driver.save_mirror().trailer_records)`；5 FACE / 11 BAR；名字与顺序 |

实跑（本次工作区；此时另有代理的未提交改动，数字以日志为准）：

- `cargo test -p desktop --bin desktop param_win` → **29 passed / 0 failed**（`param_win::tests` 23 + `param_win_overlay_tests` 6；原有 14 条全保留）。
- `cargo test -p desktop --bin desktop` → **1406 passed / 0 failed / 7 ignored**（`_tmp/impl-paramwin-faces-bars/full_bin_tests.log`）。
  基线任务说明是 1381/7（`230da00`）；增量 = 本轮新增 15 条 + 其它代理并发新增的条目。
- `cargo test -p desktop --test behavior_evidence` → **21 passed / 0 failed**（`_tmp/impl-paramwin-faces-bars/behavior_evidence.log`）。
  `print_behavior_summary`：扫描 180 个 `.rs` 文件、216 处键鼠映射 / 178 个位置；台账 213 条，152 条有证据、61 条未验证；
  **无 missing / 未登记站点**（`scanned_sites_are_all_registered` 绿），**本任务没有新增 `InputEvent::*` 站点**。
  另有代理在本次 diff 的 `adv/mod.rs` 里新增了 1 处 `InputEvent::Confirm`（`portrait` 测试，非本任务）。

真实资产输出（`--nocapture`）：`[docs/145] 初始快照句柄数：BASE 13 + BASE2 0 + FACE 5 + BAR 1 = 19`。
（生产 `scene_from_rat` 还会给 BASE 的按钮 170 上传 `%sf/%sl/%sb` 变体，句柄数会再多若干个；
那条既有路径未改，无 GPU 单测用 `scene_like_gpu_without_upload` 不含变体。）

## 5. 变异测试（全部已还原）

| 变异 | 改动 | 结果 |
|---|---|---:|
| M1 | `ParamWindow::sprites()` 里删掉 BAR 输出循环 | `sprites_are_ordered_base_base2_faces_then_bars` FAILED（"层序必须是 BASE → BASE2 → FACE → BAR"），28 passed / 1 failed |
| M2 | `ParamWindow::sprites()` 里删掉 FACE 输出循环 | 同一条 FAILED，28 passed / 1 failed |
| M3 | `build_plan` 的 `fade_in_ms: 50*(k+1)` → 恒 `50` | 3 条 FAILED：`build_plan_fade_in_ms_is_50_ms_steps_reset_per_character`（[50×10] ≠ [50,100,…,500]）、`bars_stay_hidden_entering_then_fade_in_over_50ms_steps_after_armed`（50 ≠ 500）、`real_scripts_0224_and_9997_…`（50 ≠ 500）；26 passed / 3 failed |

还原后 `Select-String MUTATION` 无命中、`cargo test -p desktop --bin desktop param_win` 又回到 29 passed。

## 6. 未定 / 未做（诚实记账）

1. **没有 GPU 截图验收**：任务明确"禁止启动任何游戏进程 / 无 GPU 测试"。`ensure_loaded` → `scene_from_rat`
   / `load_bar` → `renderer.upload` 的**真 GPU 路径**（以及 `GA_SHOT_DIR` 真机截图对照 0224/9997 两处）
   未在本任务跑；请主控按 `iks-re-porting` §2 真机核对：5 张表情、各角色柱数/位置/淡入、黑幕与关闭按钮。
   离线测试只到"读 → 解析 → 解码 → 尺寸/坐标/计划/状态机/句柄计数"。
2. **`BAR_FULL_ALPHA = 255` 是推断**：`CGMan::SetEffect` 的 effect 1/2 用 `HIBYTE(obj+0x78)`
   （`CGTexObj` 自身 diffuse）。T32 头只有 `status/priority/posX/posY/W/H/parts`（`docs/03` §3.2），
   我在 `sub_620981B0`（T32 解析）与基类 ctor 的伪 C 里**没找到**对 `+0x78` 的显式写入（不排除漏读）；
   取 255 与"柱块按贴图原样不透明绘制"一致。若真机发现柱块偏暗，先查这个常量。
   （`BAR_MAX_STEP_MS = 17` 与 `BAR_FADE_OUT_MS = 50` 分别来自 `sub_6208E910` 伪 C 与 `sub_414090` 的 `v6=50`。）
3. **`sub_6208E910` 的 `min(dt,17)` 来自伪 C（12588-12589）**，我用 `disasm_dll.py` 核了 1.4/1.5 的
   关键指令，但没逐条反汇编 1.6 的 17ms 钳制（伪 C 与 `docs/37` 一致：`sub_6208E2C0` 不 tick，
   `vtable+0x10`/`sub_6208E910` 在 Update 里推进）。正常 60fps（16ms）不受影响；Ctrl 在 Entering 段
   才会 ×10 且 BAR 在 Armed 后才开始，所以此钳制只在卡顿帧有可见差异。
4. **T32 `status` 的加色位**：`BarTile` 一律普通 alpha 混合（`SpriteDraw::additive=false`）。50 块
   `pspmb*` 实测 `status=0x01000C00`，`Header::is_additive()` 为 false（测试 ⑦ 逐块断言），符合。
5. **`build_plan` 是纯函数（不查容器）**：`w027` 超出 `-2..=2` 时模板会渲染出 `_05..` 之类不存在的
   FACE 名；原版 `OpenGObj` 失败会 `goto LABEL_84` 中止后续角色，我方是在 `load_details` 时把这张
   记为 `None` 并继续后面的角色（合法存档/脚本只写 -2..+2，不触发）。同理若某张贴图缺失，
   我方只跳过该块，不中止整窗（刻意不冻 ADV）。
6. **FACE 在退场时由 `SetEffect(2,0)` 淡出已核实并实现**（不是"随窗一起消失"近似）；FACE/BAR 的
   `SetPriority(0x20000)` 未改 `RatScene.priority` 字段，而是用 `sprites()` 的输出顺序复刻。
7. **Leaving 期间重复 Esc/点击**：原版 `sub_414090(this,0)` 也会把 `flags |= 1`，重复 0x48AB/170 会重播
   退场（`SetEffect(2)` 重置 elapsed）；我方 `press_escape`/`click` 在 `Leaving` 直接返回 false（旧行为未动）。
8. **独立 `SceneKind::Param`（`modes/param.rs`）** 仍是 dead code、未接路由（docs/144 §3 明确不做）。
9. 没改 `behavior_evidence.rs`、没登记新台账条目（没有新增扫描站点）；没 commit/push/add/stash/checkout。
   工作区里 `adv_driver.rs` / `adv_audio.rs` / `adv/mod.rs` 其它 hunk / `portrait.rs` / `map/*` 的改动
   是其它代理的，不在本任务交付范围。

## 7. 本任务 `git status -s`（交付时点，取自工作区）

```
 M apps/desktop/src/adv_driver.rs          （其它代理）
 M apps/desktop/src/audio/adv_audio.rs     （其它代理）
 M apps/desktop/src/modes/adv/mod.rs       （本任务 + 其它代理）
 M apps/desktop/src/modes/adv/param_win.rs （本任务）
 M apps/desktop/src/modes/adv/portrait.rs  （其它代理）
 M apps/desktop/src/modes/map/mod.rs       （其它代理）
 M apps/desktop/src/modes/map/table.rs     （其它代理）
?? docs/142-…（其它代理）
?? docs/143-…（其它代理）
?? docs/144-…（调研，基线已存在）
?? docs/145-ParamWin参数窗FACE与BAR实现.md （本任务）
?? apps/desktop/src/modes/adv/zz_effect_stall_bench.rs（其它代理）
```
