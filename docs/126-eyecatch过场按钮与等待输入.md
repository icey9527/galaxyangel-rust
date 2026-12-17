# 126 · eyecatch 过场：按钮 104..108、等待输入与退场语义（docs/107 的更正与补齐）

> 日期：2026-12-17　任务：`p12-eyecatch`（timeline tree `tree-847974de4435f352`）
> 基线：HEAD = `dfb2d65`　不 commit / 不 push / **不启动任何游戏进程**
> 写入：`apps/desktop/src/modes/adv/eyecatch_scene.rs`（主战场）、`apps/desktop/src/modes/adv/mod.rs`
> （`take_scene_request` / `tick`·`handle`·`busy` 的 eyecatch 分支 / 文件末尾新 `mod eyecatch_buttons_tests`）、
> `title/{mod.rs,state.rs,tests.rs}`（GoNext 叠层的**授权**补接线，见 §5）、本文档。
> 未改：`behavior_evidence.rs`、`adv_button_visibility` / `button_visibility` / `push_miniface` /
> `rat_busy` / `adv_state` / `open_backlog` / backlog 点击高亮、`apps/desktop/src/modes/eyecatch.rs`
> （旧 windowed 路径，原样保留）。

---

## 0. 维护者反馈（2026-12-17 00:44）

> 「还是没修复，在这句话后面会有一个，转场的存档界面，结果这个背只显示个存档的背景，然后就突然跳过了，认真检查一下」

数据侧定位（只读扫描 `D:\ga\Dat\*.pak`，`_tmp/fix-eyecatch-buttons/find_user_line.py`）：

* 那句话在 **`gadat001.pak#29`**（`IDS…` 脚本）。末段：`@1(多谢，雷斯特。\n那，就让我们进行一场华丽的演出吧。@@)`
  → `\BGM(0,021,3,2.0,0)` → `\gFade(0,0,2)` → **`w102 = 12` / `w098 = 1` / `w004 = w098` / `w101 = 0106`** → **`\exit(5)`**
  → `>0160->IDS0106`（下一份脚本第一句就是「机库的天使队发来了通信！」）。
* 所以这一例是**第 1 章**（`w098 = 1`）→ `EyeCatch.tbl` 模板 → `pescr01.rat`。
* 原版此处应出现 `pescr01.rat` 的**全屏过场 + 5 个按钮**（104 读档 / 105 存档 / 106 设置 / 107 回标题确认 /
  108 下一章确认），并**停在静止帧等玩家点按钮**。

我方旧实现在两处与机器码相反：

| 旧行为 | 维护者看到的症状 |
|---|---|
| `tick` 一到 `fade_in` 冻结就自动 `start_fade_out()`（旧 `eyecatch_scene.rs` 模块头自述的「保守取舍」） | 画面只亮约 1.6 s，然后 0.7 s 内淡出跳走 → 「突然跳过」 |
| 不接 104..108 的点击 → 没有任何出口；因此只能自动播完 | 按钮的 `.t32` 四边形随自动淡出在 6..26 tick 内 alpha→0；加上旧文档认为「不画按钮」→ 「只显示个存档的背景」 |

**「不画按钮」是误判**：5 个按钮本来就作为 `.rat` 的 obj0..4 画着（见 §2）。只要不再自动淡出，它们在
`fade_in` 静止帧的 alpha 全为 `FF`，一直留在屏上。

---

## 1. 原版证据（逐条机器码，`tools/disasm.py` / `GA_chs.exe`）

### 1.1 对象与函数表

| 项 | 地址 | 内容 |
|---|---|---|
| ctor | `0x40DF40` | `[eax]=0x4D3C34`；`+0x0C=0`（CGMan）、`+0x10=0`（flags）、`+0x14=0`（hRatObj）、`+0x18=0xFFFFFFFF`（最后按钮号）、`+0x1C=0`（本章号） |
| `[1]` Init | `0x40E0B0` | 见 §1.2 |
| `[3]` Update | `0x40DFF0` | 见 §1.3 |
| `[13]` OnKeyDown | `0x412700` | `ret 8` 空桩 |
| `[16]` OnLButtonDown | `0x4126F0` | `ret 0xc` 空桩（**按钮不走这里**，走 CGMan 按钮管理器 → `0x48AB`） |
| `[26]` OnMsg | `0x40E420` | 见 §1.4 |
| 淡出完成 | `0x40E400` | `cmp [ecx+0x18], 0x6C / jne ret` → `sub_40B210(1,1,0)`（仅最后按钮==108 才回 ADV） |

### 1.2 Init `0x40E0B0`

```text
req = arg ; this+8 = req ; req+8 = 1                        ; 0x40E0D5..0x40E0D9
旧 CGMan 释放；new CGMan(0x1000)                              ; 0x40E0E3..0x40E146
OpenSection("TEX32"/"TEX16") → GetStrFromKey("EYECATCH")      ; 0x40E176..
CIdxRead::Open(EyeCatch.tbl) → OpenSection("EYECATCH") → GetStrFromKey("EYECATCH")   ; 0x40E1CA..0x40E203
if (!*(req+0x0C)) *(req+0x0C) = 1                            ; 0x40E2D9..0x40E2DE  ★ 翼章节 0→1
wsprintfA(buf, <模板>, *(req+0x0C))                          ; 0x40E2E5..0x40E2FC
CloseGObj(this+0x14) ; OpenGObj(buf, 1) → this+0x14           ; 0x40E302..0x40E32B  CGRatObj::Open 尾部无条件 SetEffect(1)
req+8 = 3 ; this+0x1C = *(req+0x0C)                          ; 0x40E3A1 / 0x40E3AA  （成功）
```

* `OpenGObj` 交给 `CGRatObj::Load`（`0x620942D0`）→ `LoadButtons`（`0x62094460`）：
  **按 `.rat` 每个对象的 `buttonID` 字段建按钮**（`CGRatBtnMgr::AddButton` `0x62092710`；docs/92 §2 Q3）。
  `pescr01..10.rat` 实测 obj0..4 的 `buttonID = 104..108`（§2）。
* **Init 不写 `this+0x10`（flags）**（全部 `[ebp+0x10]` 访问都是栈变量；`+0x10` 只有 ctor 写 0）。
* `CGRatObj::Open` 末尾 `SetEffect(1)`：置 bit0/bit1（`0x62094812` 段），并**禁用了按钮管理器**
  （`sub_62092F60(btnmgr,0)`；docs/92 §2 Q3.1、docs/117 行 75）。

### 1.3 Update `0x40DFF0`（完整）

```asm
0040DFF3  mov edx,[esi+0x10]
0040DFF6  and edx,0xFFFFFFFB        ; ★ 每 tick 开头清 flags&4（acted 只在本 Update 周期内有效）
0040DFFB  mov [esi+0x10],edx
0040DFFE  test al,1
0040E000  je   0x40e025
0040E002  and al,0xfe               ; flags &= ~1
0040E004  mov [esi+0x10],eax
0040E007  mov eax,[esi+8]           ; req
0040E00A  cmp [eax+0xc],1           ; ★ 仅 req+0x0C == 1（第 1 章）→ SetEffect(2)
0040E00E  jne 0x40e025
0040E010  mov ecx,[esi+0x14]        ; obj
0040E013  push 0/0/0/2
0040E01C  mov ecx,[esi+0xc]         ; cman
0040E01F  call [0x4d30b8]           ; SetEffect(cman, obj, 2,0,0,0)
0040E025  mov eax,[esi+0x10]
0040E028  test al,2
0040E02A  je   0x40e068
0040E02C  and al,0xfd               ; flags &= ~2
0040E031  mov eax,[esi+8]           ; req
0040E034  test byte [eax+0xc],8     ; req+0x0C & 8（无写入者 → 实际死分支）
0040E038  je   0x40e059
...       ; 0x40E03A..0x40E057：req+0x0C = this+0x1C ; req+8=1 ; Init(this,req)
0040E059  mov ecx,[esi+0x14] ; push 1 ; mov ecx,[esi+0xc] ; call [0x4d30dc]   ; Show(cman,obj,1)
0040E068  fld [esp+8] ; fmul [0x4d3778] ; call 0x494d2c          ; dt(ms)
0040E07A  mov edi,eax ; push 0x11 ; call [0x4d3504]              ; GetAsyncKeyState(17)
0040E082  test eax,0x8001
0040E087  je   0x40e08e
0040E089  lea edi,[edi+edi*4] ; shl edi,1                        ; ★ Ctrl: dt ×10 —— 只有这一处效果
0040E08E  mov ecx,[esi+0xc]
0040E091  test ecx,ecx ; je 0x40e0a1
0040E095  push edi ; call [0x4d30c4]                             ; UpdateObjects(cman, dtms)
```

**结论（推翻旧 docs/107 §A3 / docs/117 行 114 / 旧 `eyecatch_scene.rs` 模块头）**：

1. **入场完成不置 `flags&1`，也不会自动 `SetEffect(2)`**。`0x4845` 的 OnMsg 分支（§1.4）
   在 `IsShow` 为真时直接返回，不动 flags。`this+0x10` 的 bit0 在整个类里只有 `0x40E45C`（按钮 **108**）写。
   旧文「flags & 1（入场完成）」是把「108 置位」误当成「入场完成」。
2. **所有章（含第 1 章）入场到 `fade_in` 后都停在静止帧等按钮**。第 1 章的特殊只在
   `0x40E00A cmp [eax+0xc],1`：**按过 108、下一 tick** 才会把 eyecatch `SetEffect(2)` 淡出。
3. **`flags & 4` 不是永久拒绝**：`0x40DFF6` 每 tick 开头清掉；只在同一次 Update 之前（同一帧的
   多条 `0x48AB`）拒收。旧文「之后不再接受任何按钮」是误读。
4. **Ctrl 只把 `dtms` ×10**（`0x40E082..0x40E08C`），不调用 `SetEffect(2)`、不触发出场。
5. `flags & 2`（106 置）在下一 tick 被清并 `Show(obj,1)`：一帧的隐藏后恢复。

### 1.4 OnMsg `0x40E420`

```asm
0040E420  eax = msg ; eax -= 0x4845 ; je 0x40e4dd        ; 0x4845 分支
0040E432  sub eax,0x66 ; jne 0x40e4fd                    ; 0x48AB 分支（其余忽略）
0040E43B  mov eax,[esi+0x10] ; test al,4 ; jne 0x40e4fd  ; ★ if (flags & 4) 忽略
0040E446  mov ecx,[esp+0xc] ; mov [esi+0x18],ecx         ; this+0x18 = wparam（无条件）
0040E44D  add ecx,-0x68 ; cmp ecx,4 ; ja 0x40e4d1        ; 104..108
0040E455  jmp [ecx*4 + 0x40e504]                         ; 跳表（pefile 实读）
```

跳表 `0x40E504` 五个 dword：`0x40E4AB / 0x40E492 / 0x40E465 / 0x40E4C4 / 0x40E45C`：

| wparam | 跳转 | 机器码 | 请求（`sub_40B210(type,arg1,arg3)` 写 `app+0x31C = {type,arg1,1,arg3}`） | flags |
|---:|---|---|---|---|
| 104 | `0x40E4AB` | `push 0; push 3; push 0xC; call 0x40B210` → `or al,4` | `{12,3,1,0}` = Load | `|=4` |
| 105 | `0x40E492` | `push 0; push 2; push 0xD` → `or al,4` | `{13,2,1,0}` = Save | `|=4` |
| 106 | `0x40E465` | `or al,2; mov [esi+0x10],eax; Show(cman,obj,0)` → `push 0; push 2; push 0xE` → `or al,4` | `{14,2,1,0}` = Config | `|=2`、`|=4` |
| 107 | `0x40E4C4` | `push 4; push 3; push 4` → `or al,4` | `{4,3,1,4}` = dialog GoTitle | `|=4` |
| 108 | `0x40E45C` | `or al,1; push 5; mov [esi+0x10],eax; jmp 0x40E4C6` → `push 3; push 4` → `or al,4` | `{4,3,1,5}` = dialog GoNext | `|=1`、`|=4` |
| 其他 | `0x40E4D1` | `mov eax,[esi+0x10]; or al,4; mov [esi+0x10],eax` | 不写请求 | `|=4` |

`sub_40B210`（`0x40B210..0x40B239`）：`req[0]=type; req[1]=arg1; req[2]=1; req[3]=arg3`（`mov edi,1` @ `0x40E229`）。

`0x4845` 分支（`0x40E4DD..0x40E4FA`）：`if (wparam == this+0x14 && !IsShow(cman,obj)) sub_40E400(this)`。
`0x40E400`：`if (this+0x18 == 108) sub_40B210(1,1,0)`（`{1,1,0}`=ADV，`req[2]` 硬编码 1）。只有
**淡出播完把 rat `Show(0)` 隐藏**之后才会进这里，所以 108 是唯一能把 eyecatch 交还给 ADV 的按钮。

### 1.5 按钮从哪来（**更正「取自 peyeNN.tbm / 独立按钮表」**）

* `pescrNN.rat`（NN=01..10）实测（`tools/probe_rat.py`）各 **8 对象**：
  obj0..4 = `pebtn01.t32 / pebtn00.t32 / pebtn02.t32 / pebtn03.t32 / pebtn04.t32`
  （**172×36**，`state=0x3002`，`buttonID = 104..108`）、obj5 `peline.t32`（153×1）、obj6 `peyeNN.tbm`
  （640×480 整屏背景）、obj7 `peeff00.prm`（全屏黑场）。
* `buttonID` 是 `.rat` 对象记录里的字段（`fmt_rat::Object::button_id`，记录偏移 +44，`fmt-rat/src/lib.rs:370`）。
  原版 `CGRatObj::LoadButtons` 从**当前 rat 的对象**注册按钮。**不存在** `peyeNN.tbm` 作为按钮表这回事：
  `peyeNN.tbm` 是背景；按钮贴图是 rat 自己的 `pebtn*.t32` 四边形。
* 关键帧（`probe_rat.py`）：`pescr01` fade_in=102 时 5 个按钮 alpha=FF（104:101..103、105:92..105、
  106:83..107、107:74..109、108:65..111）；`pescr02..10` fade_in=97 时同样全 FF。静止帧的
  `plan_frame_dual_with_prm` 产出 5 个可见按钮四边形 = `(452,276/312/348/384/426,172,36)`。
* 命中：`RatButtonManager::from_rat(&rat)` + `hit_test` / `click_at`（`rt-rat-scene/src/buttons.rs`，
  `CGMan::PtCanClick` 的移植）。**不需要另造按钮精灵/按钮表**。
* 入场淡入期间按钮不可点：`CGRatObj::Play` 置全局 `g_mouse_flags` bit3、`Update` 到稳态清零
  （docs/92 §2 Q3.1）。`EyecatchScene::click` 以 `RatScene::is_frozen()` 作同一道门。
* 悬停：rat 里只有 5 个常态 `pebtn*.t32`，没有 `%sf`/`%sl`/`%sb` 变体（`AddButton` 对每按钮
  `sprintf("%sf%s")` 再 `OpenGObj`；不存在则回退常态，docs/92 §2 Q3.4 / docs/97 §1.3）。

### 1.6 `pescr01.rat` 时间轴（真数据）

fps 60（16 ms/帧）、frame 170、fade_in 102、fade_out 145、priority 28961。`SetEffect(1)`（`0→fade_in`）
= 1.6 s 入场（按钮在 0.7..1.7 s 间依次滑出/显形），然后**冻结**；`SetEffect(2)`（`fade_in→fade_out`）
= 43 tick ≈ 0.69 s 淡出（按钮 103..128 依次 alpha→0，`peeff00.prm` 123..144 变黑）。

---

## 2. 改动清单

### 2.1 `apps/desktop/src/modes/adv/eyecatch_scene.rs`（主战场；模块头整段按 §1 重写）

| 项 | 行（approx） | 说明 |
|---|---|---|
| `Phase` | 109 | `PlayingIn`（含 rest 静止帧）/ `PlayingOut` / `Finished`；注释更正 |
| `EyecatchScene` 字段 | 135.. | 新增 `next_requested`（flags&1）、`suppressed`（flags&2）、`acted`（flags&4）、`last_button`（+0x18）、`pending_request` |
| `busy()` | 244 | 静止等按钮 → `false`；入场未到 fade_in / `acted` / `next_requested` / `suppressed` / 淡出中 → `true`；Finished → false |
| `tick()` | 293 | 开头清 `acted`（0x40DFF6）；`next_requested` → `start_fade_out`（§3 口径）；`suppressed` → 清；fps==0 仍兜底 Finished；Ctrl 只 `dt×10`；`PlayingIn` 不再自动转段 |
| `click(x,y)` | 386 | 只 `PlayingIn && is_frozen() && !acted && !suppressed` 才 `RatScene::click_button_at`；命中 → `on_button` |
| `on_button()` | 414 | `this+0x18=button`；`EyecatchOutcome::from_button`；106→`suppressed=true`；108→`next_requested=true`；`pending_request = Some(outcome.request())`；`acted=true`（未知按钮也置） |
| `take_request()` | 440 | 一次性取走 `pending_request`（`sub_40B210`→`0x404CAA` 清零的等价物） |
| `sprites()` | 469 | `suppressed` 时返回空（`Show(0)`）；否则 `RatScene::sprites()`（5 个按钮四边形就在里面） |
| `resolve_entry` | 581 | 原路由入口不变 |
| 测试 | 640.. | 15 条（见 §4） |

旧 **`modes::eyecatch::EyecatchState`**（`windowed_eyecatch --scene eyecatch` CLI 用）保持原样，其
`acted` 是永久的（与游戏内 `EyecatchScene` 的「每 tick 清」不同）——它不在 `AdvScene` 路径上，
本次**未改**（见 §7 局限）。

### 2.2 `apps/desktop/src/modes/adv/mod.rs`

| 行 | 函数 | 改动 |
|---:|---|---|
| 2656 | `AdvScene::take_scene_request` | 先取 `menu_request`（原逻辑不变）；否则 `self.eyecatch.as_mut().and_then(|eye| eye.take_request())` → 同一个出口交给宿主 `OpenAdvOverlay` |
| 3707 | `tick` 的 eyecatch 分支 | 逻辑不变（`eye.tick(ms)`，`is_finished()` → `retire_eyecatch()` + `advance()`）；只改日志措辞 |
| 4166 | `handle` 的 eyecatch 分支 | `Click{x,y}` → `eye.click(x,y)`（命中才打印）；`SkipHeld` 继续记账；其它全部吞掉，不穿透 |
| 6439 | `busy()` 的 eyecatch 分支 | `if let Some(eye) = self.eyecatch.as_ref() { return eye.busy(); }`（不再无条件 true → 静止等按钮时宿主 `anim.set(false)` → 不空转） |
| 1543 | 字段 `eyecatch` 文档 | 补 docs/126 语义 |
| 20509.. | `mod eyecatch_buttons_tests`（`mod` 声明在 20527） | 6 条新测试（见 §4） |
| 18379..18418 | `exit_5_starts_...`（既有测试改写语义，不删断言） | 30 帧后不再期望自动播完：等到 rest、长 tick 3000 帧仍 PlayingIn/busy=false/pages 不变 → 用真表点 108 → `take_scene_request()` 得 Dialog GoNext → 下一 tick PlayingOut → 淡出到 eyecatch None → L2 显示 |

`sprites()` 的 eyecatch 分支、`advance()` 闸门、`release_gpu` 的 eyecatch 回收**无需改**（原样）。

### 2.3 Host（lead 授权的最小改动）

| 文件:行 | 改动 |
|---|---|
| `title/mod.rs:947` | `OpenAdvOverlay` 的 `SceneKind::Dialog` match 新增 `Some(router::DialogVariant::GoNext) => state.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, DEFAULT_TITLE_SCENE)`。此前只认 GoTitle → GoNext 落进 `enter_submode` 的 `ReturnToTitle` 兜底（确认 = 回标题）。 |
| `title/state.rs:2956` | `perform_dialog_action` 的 `DialogAction::GoNext`：`if self.overlay_mode { overlay_exit_kind = Some(OverlayExit::BackToParent); request_exit_with_fade(); }`；非 overlay（标题模态）保持旧逻辑。此前 overlay 下走 `leave_via_history_or` 只设 `pending`、永不产生 `OverlayExit`。 |
| `title/tests.rs:2912 / 2965` | 新增 2 条：`overlay_go_next_confirm_and_cancel_both_return_to_suspended_adv`（确认/取消都 `BackToParent`，各只取一次）；`open_adv_overlay_wires_go_next_to_a_pending_go_next_dialog`（源码护栏：OpenAdvOverlay 必须显式接 GoNext） |

链路：过场点 108/107/104/105/106 → `take_scene_request()` → `pump_phase` 的 `OpenAdvOverlay` →
Overlay（`SubScene` 或 `Dialog`，`suspended_adv = Some(ADV)`，过场仍在其中，**不 tick**）→
`OverlayBackToAdv`：`adv.sprites(renderer)` 仍返回过场四边形、`anim.set(adv.busy())`：
* 106：`suppressed=true` ⇒ busy=true ⇒ 下一 tick `Show(1)`；
* 104/105/107：`acted=true` ⇒ busy=true ⇒ 下一 tick 清 acted，回到静止；再按别的按钮仍有效；
* 108：`next_requested=true` ⇒ busy=true ⇒ 下一 tick `SetEffect(2)` → PlayingOut（busy=true 直到 Finished）
  → `retire_eyecatch()` + `advance()` → 下一章/同块后文继续；
* GoTitle 确认：`ReturnToTitle` → `OverlayExit::ToTitle` → `enter_title`（旧流程）；取消 → BackToParent。
* Load 读完：`OverlayLoadSave` → 新 ADV session（旧 ADV 含 eyecatch 被释放）；Save/Config 返回 → 过场原位。

---

## 3. 第 2..10 章的出口：**取舍**（不是原版结论）

静态代码里 eyecatch 能写 `SetEffect(2)` 的只有 `0x40E01F` 一处，而它被 `0x40E00A cmp [eax+0xc],1 /
jne 0x40e025` 门住 → **只有 `req+0x0C == 1`（第 1 章）**。我逐个检查过：
`0x40DFF0`（Update 全文）、`0x40E420`（OnMsg 的两条消息）、`0x40E400`、`0x40E0B0`（Init）、
`0x40DF40`（ctor）、`0x40DF70`（析构）、vtable `0x4D3C34` 的其它槽（`0x40c280/0x413620/0x413610/
0x40b6b0/0x40b6c0/0x40bce0/0x40bf20/0x412710` 是基类共用/空桩）、`sub_40B210` 的 11 个调用点
（docs/81 §5.13.5）——**没有**第二处写 `this+0x10 bit0`、也没有第二处把 eyecatch 淡出。
`0x4845` 的 `IsShow` 为真时直接返回。`0x40E034 test byte [eax+0xc],8` 分支只做 `Init` 重进本章，
而 `req+0x0C` 的 bit3 写入者在全库未见。

⇒ 原版第 2..10 章的 eyecatch 按下 108 之后怎么离开，**从这些函数里推不出来**（可能另有壳层/对话框
结果处理机制，本次没追到）。**本移植的统一口径**：

> 108（任一章）→ `flags|=1` + 请求 `{4,3,1,5}` → GoNext 对话框关闭回到 eyecatch 后，下一 `tick`
> 消费 `next_requested` → `SetEffect(2)` → `Finished` → `advance()` 回 ADV。

* **第 1 章与机器码逐条一致**（`0x40E00A..0x40E01F` → `0x40E400`）；
* 第 2..10 章是**可玩性取舍**：否则 `w098=2..10` 的 50 处 `\Exit(5)`（扫描：w098 计数 2:4,3:4,4:4,5:4,6:4,
  7:2,8:1,9:16,10:1）会停在过场里只能 Load/回标题。**没有**用「原版如此」掩盖；
* 在没按 108 之前，**所有章都停在 `fade_in` 静止帧等按钮**（不自动播完）。

---

## 4. 测试

### 4.1 新增/改写（`cargo test --offline -p desktop --bin desktop eyecatch` → **38 passed / 0 failed**）

`eyecatch_scene::tests`（15 条，含旧改写）：

| 测试 | 钉住什么 |
|---|---|
| `waits_at_rest_forever_and_never_auto_plays_out` | 合成 rat 5 个章号（1,2,3,5,10）各长 tick 5000 帧：仍 PlayingIn/at rest、不 busy、无请求 |
| `go_next_108_requests_dialog_then_fades_out_and_finishes` | 108（章 1,2,5,10）→ DialogGoNext 请求 + flags&1；下一 tick PlayingOut；淡出走完 Finished |
| `buttons_104_to_107_request_overlay_and_keep_the_eyecatch_at_rest` | 104 Load / 105 Save / 106 Config / 107 GoTitle 的 SceneRequest；tick 后仍在静止帧、acted 已清、不 busy |
| `config_hides_the_rat_until_the_next_update_tick` | 106 → `hidden_by_config`、`sprites()` 空、隐藏期点不动；tick 后复原、可再点 |
| `acted_rejects_a_second_button_only_within_the_same_update_tick` | 同 tick 第二击无请求/不改 last_button；tick 后恢复（变异 M3 红） |
| `clicks_are_ignored_until_fade_in_has_frozen` | 合成 fade_in=40：未冻结前点击全被吞；冻结后同一击点生效（变异 M5 红） |
| `ctrl_only_speeds_up_and_never_starts_fade_out` | 入场与淡出都因 Ctrl ×10 明显变快；静止帧按住 Ctrl 1000 帧仍 PlayingIn（变异 M4 红） |
| `duration_comes_from_the_rat_not_from_constants` | 时长公式（fade_in/fade_out/fps/end_tick） |
| `malformed_fps_zero_finishes_instead_of_hanging` | fps==0 仍直接 Finished，不冻脚本 |
| `real_route_and_pescrNN_wait_for_buttons_instead_of_auto_finishing` | **真数据**：第 1..10 章路由 → 读 `.rat` → 真尺寸表 → 入场到 rest；每章长 tick 5000 帧仍 PlayingIn/不 busy/无请求；点 108 → DialogGoNext → 淡出帧数 ≈ `end_tick - fade_in` → Finished |
| `real_buttons_come_from_the_rat_quads_and_hit_test_matches` | **真数据 1..10 章**：静止帧 5 个按钮四边形 buttonID=104..108、名字 `pebtn*.t32`、alpha==255、rect=(452,276/312/348/384/426,172,36)；`RatButtonManager::from_rat` 5 个、中心/左边界命中、右边界外/空白不命中 |
| `clicking_outside_the_buttons_does_nothing` | 合成：按钮外各点无请求、不置 acted、不推进 |
| `production_code_has_no_rat_filename_literal` / `production_code_does_not_hardcode_button_ids` | 生产代码无 `.rat` 名、无 104..108 字面量 |

`eyecatch_scene_tests`（`adv/mod.rs`）：`exit_5_starts_...` 按新语义改写；`exit_5_delivery_...` /
`exit_1_and_exit_2_...` / `exit_branch_...` / `eyecatch_sprites_replace_...` 保持绿。

`eyecatch_buttons_tests`（`adv/mod.rs` EOF，6 条新）：

| 测试 | 钉住什么 |
|---|---|
| `every_eyecatch_button_reaches_take_scene_request_with_the_right_kind` | 章 1/3/9 × 5 按钮：`AdvScene::handle(Click{x,y})`（x,y 由真表四边形中心算）→ `take_scene_request()` 得 Load/Save/Config/Dialog(GoTitle/GoNext)；一次性；过场仍在；104..107 tick 后仍在静止帧、可再按；变异 M2 红 |
| `chapter_1_user_report_waits_for_buttons_and_advances_only_after_108` | 用户报告链（w098=1）：静止 2000 帧不动/不 busy；108 → Dialog GoNext → PlayingOut → Finished → L2 显示 |
| `clicks_outside_buttons_and_keyboard_produce_nothing` | 空白点、Confirm/Cancel/方向/滚轮/PointerMove/PointerLeave：无请求、500 tick 不推进 |
| `second_click_without_tick_is_ignored_then_works_after_tick` | AdvScene 层 acted 语义 |
| `eyecatch_stays_alive_across_an_overlay_roundtrip` | take_scene_request(Load) 后过场仍在原位/同帧；回来后 tick 仍静止不 busy；再按 108 走完 → deferred 消费（对应 `OverlayBackToAdv`） |
| `wiring_is_pinned_by_source_guards` | 源码护栏：handle `eye.click(x,y)` / take_scene_request `eye.take_request()` / busy `return eye.busy()` / tick `eye.tick(ms)`+`retire_eyecatch`+`advance` |

`title::tests` 新增 2 条（§2.3）。

### 4.2 实跑输出

```text
$ cargo test --offline -p desktop --bin desktop
test result: ok. 1317 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 66.77s
（日志：_tmp/fix-eyecatch-buttons/cargo-test-desktop.log；基线 1294 + 并行 docs/125 代理新增 + 本次新增/改写）

$ cargo test --offline -p desktop --test behavior_evidence
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 65.76s
（日志：_tmp/fix-eyecatch-buttons/cargo-test-evidence.log；无 missing —— 本任务的台账条目留给 lead 登记，见 §6）
```

### 4.3 变异验证（`_tmp/fix-eyecatch-buttons/run_mutations.py`，每个变异跑目标测试后**立即还原原文件**；日志 `mutation-*.log`）

| 变异 | 改哪 | 结果 |
|---|---|---|
| M1 `tick` 恢复自动淡出（`if scene.is_frozen() { start_fade_out(); phase=PlayingOut }`） | `eyecatch_scene.rs` PlayingIn 分支 | **红**：`waits_at_rest_forever...` FAILED；`chapter_1_user_report...` FAILED |
| M2 `from_button(105)` 映射成 Load | `modes/eyecatch.rs` | **红**：`buttons_104_to_107...` FAILED；`every_eyecatch_button...` FAILED；`eyecatch::tests::buttons_104_to_108...` FAILED |
| M3 `on_button` 里的 `self.acted = true` 去掉 | `eyecatch_scene.rs` | **红**：`acted_rejects_a_second_button...` FAILED；`second_click_without_tick...` FAILED |
| M4 Ctrl 分支加 `start_fade_out()` | `eyecatch_scene.rs` | **红**：`ctrl_only_speeds_up...` FAILED |
| M5 `click` 去掉 `!scene.is_frozen()` 门 | `eyecatch_scene.rs` | **红**：`clicks_are_ignored_until_fade_in_has_frozen` FAILED |
| M6 `OpenAdvOverlay` 的 GoNext 分支清空 | `title/mod.rs` | **红**：`open_adv_overlay_wires_go_next_to_a_pending_go_next_dialog` FAILED |
| M7 `state.rs` GoNext 去掉 `overlay_mode` 分支 | `title/state.rs` | **红**：`overlay_go_next_confirm_and_cancel...` FAILED |

（M6 是源码护栏型，证实接线被钉住；M7 是行为测试。）

---

## 5. 更正表（旧文哪里错、正确是什么）

| 旧文位置 | 旧说法 | 正确（§1 地址） |
|---|---|---|
| docs/107 §A3 行 93-96、行 100-115、行 252-267 | `flags & 1` = 入场完成；第 1 章入场后自动 `SetEffect(2)`；其它章「尚未接按钮所以自动播完是保守取舍」；108 之后 eyecatch 如何退没说清 | `flags&1` 只由 108 置（`0x40E45C`）；所有章入场后都等按钮；108 → flags&1 →（回本场景后）第 1 章 `SetEffect(2)`（`0x40E00A..0x40E01F`）→ 隐藏 → `0x40E400` → ADV `{1,1,0}`；第 2..10 章见 §3 取舍 |
| docs/107 行 93 | 「所有分支 `flags|=4`，之后不再接受任何按钮」 | `flags&4` 每 tick 开头清（`0x40DFF6`），只拒收同 tick 第二条（`0x40E43B`） |
| docs/107 §B 行 252 | `tick` 自动走入场→淡出→`Finished` | 入场→静止等按钮；108 后才淡出 |
| docs/117 行 114 | 「整段 PlayingIn → PlayingOut → 结束；`tick` 自动走」 | 同上（行 75 的「Open 末尾 SetEffect(1)+禁用按钮」是对的，也正是入场门禁依据） |
| docs/117 行 109 | 「游戏内 GoTitle·GoNext 叠层」已有 | GoTitle 已有；GoNext 原先没在 `OpenAdvOverlay` 设 pending（会兜底 ReturnToTitle）——本次补齐（§2.3） |
| 旧 `eyecatch_scene.rs` 模块头 | 「自动播完（保守选择）」「未做 104..108」「flags&1 入场完成」「acted 永久」「取自 peyeNN.tbm/按钮表」 | 本文 §1–§3；模块头已整段重写 |
| 旧 `eyecatch_scene.rs` 的 `Phase` 注释 | `PlayingOut`「我方自动转段；原版仅第 1 章自动」 | 已改：按过 108 后 `next_requested` 消费时转段 |

`docs/107`、`docs/117` 已在**文末**各加一段「已被 docs/126 更正/补齐」的注记（放文末是为了不移动
既有行号：`behavior_evidence.rs` 的 `evidence_citations_are_real` 按「文档 + 行号 + 地址」核对，
在文首插字曾使两条引用失败，已改回文末并复跑通过）；历史正文未改。

---

## 6. 给 lead 的 `behavior_evidence.rs` 台账条目（我不改该文件）

`cargo test --test behavior_evidence` 无 missing（21/21）。以下为新行为/现有条目行号漂移，请登记：

| 源码位置（当前行） | 行为 | 证据 |
|---|---|---|
| `adv/mod.rs:4166..4192`（handle eyecatch 分支；原台账的 4127 已漂移） | eyecatch 在屏：`Click{x,y}` 交 `EyecatchScene::click` → 命中 104..108 → 请求；其余输入吞掉；`SkipHeld` 记账 | `0x40E420`（`0x48AB`）/ `0x40E43B` / 跳表 `0x40E504`；空桩 `0x412700`/`0x4126F0`；Ctrl `0x40E082`；docs/126 §1.3–1.4 |
| `adv/mod.rs:4181` | 命中按钮才写请求（`eye.click` 内部 `RatButtonManager`） | `0x40E44D..0x40E4D6` |
| `adv/mod.rs:2667` | eyecatch 请求经 `AdvScene::take_scene_request` 交出（与暂停菜单同出口） | `sub_40B210` `0x40B210`；`0x404CAA..0x404CD9` 取走清零；docs/126 §2.2 |
| `eyecatch_scene.rs:386`（`click`） | 入场未到 `fade_in` 不接；acted 同 tick 拒收；106 隐藏期间不命中 | docs/92 §2 Q3.1（`g_mouse_flags` bit3）；`0x40E43B`、`0x40E473` |
| `eyecatch_scene.rs:414`（`on_button`） | 104 Load/105 Save/106 Config(+hide)/107 GoTitle/108 GoNext(+flags&1)；最后按钮 +0x18；一律 flags&4 | `0x40E446..0x40E4D6`；docs/126 §1.4 |
| `eyecatch_scene.rs:299`（`tick` 开头） | 每 tick 清 `flags&4`；`flags&1` → 108 已按 → `SetEffect(2)`；`flags&2` → 复显 | `0x40DFF6`、`0x40DFFE..0x40E01F`、`0x40E025..0x40E062` |
| `eyecatch_scene.rs:244`（`busy`） | 静止等按钮不保活；入场/淡出/acted/next_requested/suppressed 保活 | docs/126 §1.3 / §2.1 |
| `eyecatch_scene.rs:469`（`sprites`） | 106 `Show(0)` 期间空；其余由 RatScene 画 5 按钮 | `0x40E465..0x40E473`（`Show`）；docs/92 §2 Q3.3 |
| `title/mod.rs:947` | `OpenAdvOverlay` 的 GoNext → `pending_dialog(GoNext, GoNext)` | `0x40E45C` 写 `{4,3,1,5}`；dialog variant 5 = go_next（docs/97 §5.1） |
| `title/state.rs:2956` | overlay 下 GoNext 确认 → `BackToParent` + `request_exit_with_fade` | 同上一行；docs/126 §2.3 |

---

## 7. 未做 / 局限（如实）

1. **没有实机截图验收**（铁律：不启动任何游戏进程；本次环境也无 `Renderer`）。真 `.rat` 的「5 个按钮
   四边形在静止帧可见 + 命中矩形」是用 `plan_frame_dual_with_prm` + 真 `fmt_image::Header` 尺寸表
   在无 GPU 测试里钉住的；**GPU 上传/最终像素**沿用既有 `RatScene::sprites()` 路径（未改）。
2. **第 2..10 章 108 后统一淡出是取舍**（§3）：原版这些章怎么离开静态代码未见出口。
3. **悬停 `%sf` 未做**：rat 没有变体贴图（原版 `OpenGObj` 也回退常态）；`PointerMove` 被吞。
4. **淡出开始后不再接受按钮**：本移植 `PlayingOut/Finished` 时 `click` 返回 None；原版 `flags&4` 清后
   若此时按钮几何仍可命中，理论上可再发 `0x48AB`（未证）。不影响 108 的唯一出口（`0x40E400` 只看最后按钮）。
5. **`flags & 2` 的 `req->+0x0C & 8` 重进本章分支未做**（看起来无写入者的死分支）。
6. **请求的 `+8` 三态（1→3→5）握手未复刻**：宿主用 `Option<SceneRequest>` 表达；`scene` 在宿主
   `suspended_adv` 里保持。
7. **旧 `modes::eyecatch::EyecatchState`（`windowed_eyecatch` CLI）** 仍是旧的永久 `acted` / 自动播完
   语义；不在 `AdvScene` 游戏路径上，未改（其 9 条旧测试仍绿）。
8. **`title` overlay 的实机开合**只做了 `SceneState` 级行为测试 + 源码护栏，没跑 `windowed_title`
   主循环（无窗口）。
9. 旧 docs/107 的变异表/测试名里「自动播完」相关的历史叙述未改（顶部有更正注记）。

---

## 追加更正（2026-12-17 白天 · docs/131，任务 `p14-dialog-no-continues`）

> 只在文末追加，不改上文任何一行（上文行号保持原样，供既有引用核对）。

- **§1.2 行 60–63 / §1.3 行 84 / §3 行 233–251 把 `req+0x0C` 当成「章节号」是误读**。`req+0x0C` 是父场景请求帧的
  通用载荷：eyecatch 创建时确实是章节号（Init 读它拼 `pescrNN.rat`，随后存进 `this+0x1C`，`0x40E3AA`），但
  dialog 出栈时 `sub_404B20` 在 `0x404BEA mov dword ptr [eax+0x14], ebx` 把对话框结果（`sub_40DDD0`：110/112→1、
  111→2，同时 stage=5）写回**父（eyecatch）请求帧 +0x0C**（父节点 `+0x14 = req+0x0C`，`ebx = 结束节点 req+0x0C`）。
  所以 `0x40E00A cmp dword ptr [eax+0xC], 1` 的含义是「对话框点了**是**」，**不是「第 1 章」**。
- ⇒ **所有章一致**：108 → dialog go_next → 确认（1）→ 回 eyecatch 后下一 tick `0x40DFFE` 清 `flags&1` 且
  `req+0x0C == 1` → `SetEffect(2)` → 淡出到 `Show(0)` → `0x40E400` → `{1,1,0}` ADV；
  **取消（111 → 2）→ `jne 0x40E025` 跳过 `SetEffect(2)`**，`flags&1` 照样在下一 tick 被清但不生效，eyecatch
  留在静止帧等按钮（可再按 108 / 107 / 其它）。**§3 的「第 2..10 章静态未见出口 / 统一淡出是取舍」不成立，撤销该取舍。**
- **§0 上下文 / §2.3 行 224–225 的「确认/取消都 BackToParent，过场保留，随后 next_requested 下一 tick 触发
  `SetEffect(2)`」只在确认时成立**：`BackToParent` 本身没错（两者都回 suspended ADV），但取消时宿主必须把 dialog
  结果 `2` 交回过场（`overlay_dialog_result` → `AdvSession::on_overlay_dialog_result` → `EyecatchScene::on_parent_result`），
  过场据此不淡出。修复前不转交结果 → 取消也淡出 → 用户报告「点击否，为什么会直接继续」。
- **107（go_title）本来就不置 `flags&1`**（`0x40E4C4..0x40E4D6` 只 `flags|=4`）；确认在 `sub_40DE20`
  `0x40DE75..0x40DEAF` 直接写 `{8,1,1,1}` TITLE 请求（不走 eyecatch 的 `SetEffect(2)`），取消 → 2 写回也不触发
  （`flags&1` 没置）→ 留在原地。取消不会「继续」。
- §2.1 行 185（`next_requested`）、行 187（`on_button`）、§2.3 行 216/224–225 的细节以 docs/131 为准；本次代码改动见
  `docs/131-确认框点否却继续-根因与修复.md` §3，测试/变异见 §5/§6。

---

## ⚠ 2026-12-17 19:42 补充（docs/134）

- §2.3 表「108 → … → Finished → dvance() → 下一章/同块后文继续」里的**「同块后文继续」不成立**：
  原版 \Exit(5) 同块尾巴永不执行（case 15 → {6,1,1} →  x405C70 sub=1 清旧节点链表），
  eyecatch 淡出后  x40E400 → sub_40B210(1,1,0) 的新 ADV 按 w101 直接起下一章。
  本移植已在 dv_driver.rs 对 
==5 当场兑现 w101 跳转、不再把旧尾巴暂存 deferred；8 处章末屏
  （■第N章 结束■）不再在过场后闪回。详见 docs/134-继续之后双箭头与回旧章末屏-根因与修复.md §2。
- 叠层 Dialog 底图改用 dv.sprites_without_cursor(renderer)（原来 dv.sprites 自带 ADV 自绘指针 +
  宿主 push_cursor(cursor,…) = 同帧两个箭头）；叠层期间指针坐标同步给被挂起 ADV；ADV 阶段也喂窗口级
  CursorLayer。详见 docs/134 §1/§3。


---

## ⚠ 2026-12-17 21:25 补充更正（docs/135）

- §1.2/§1.4 的 `0x40E400 → sub_40B210(1,1,0)` 建的新 ADV 是**零状态新节点**：ctor `0x42B620` 的子对象 `0x422250`
  有 `mov ecx,0x3264 / xor eax,eax` 清零循环（docs/81 §5.3.2）。本移植 `AdvScene` 跨章复用，必须手动做等价清零
  （docs/135 §5）；否则过场淡出后旧章末页整张回屏 1 秒（下一章 `\gfade(0,0,1)` 的 1000 ms），且 `adv+0x134` 不归零会让
  第 2 章起 `\chapter(N)` 不出卡。
- docs/134 的「过场后直接进下一章、不再出现旧画面」仅指旧脚本尾巴被作废；旧章末页自身的回闪是 docs/135 修复的。
