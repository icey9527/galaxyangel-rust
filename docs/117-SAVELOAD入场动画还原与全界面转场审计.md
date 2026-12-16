# 117 · SAVELOAD 入场动画还原（推翻 docs/115）与全界面进退场审计

日期：2026-12-16　任务：`p8-entrance`（timeline tree `tree-847974de4435f352`）
范围：`apps/desktop/src/modes/title/{mod.rs,state.rs,tests.rs}` + 本文档（另在 docs/115 顶部加「已推翻」横幅）
基线：HEAD = `5676266`（含 `5ab4cc9` 的 title 三文件改动）　不 commit / 不 push / 不起任何游戏进程

## 0. 维护者反馈（2026-12-16 20:22，针对 `5676266`）

> 「这个 **ESC 菜单打开读档界面会有，转场动画，怎么没了？** 我怀疑不是写在菜单里的这个转场动画，
> 你检查一下吧，应该都是**进入这种模式固定的动画**，就是在标题界面，打开从存档开始那个按钮和，
> ESC 菜单读档的那个实现的效果是一样的吧，应该都有进入界面的动画才对啊，但是为什么这两个现在效果不一样？
> 你排查一下**所有界面**，防止这种效果，建议**和原版统一成一样的**」

**结论：`5ab4cc9` 把「游戏内 SAVELOAD 叠层一进来就定格到静止帧」当成 bug 修，方向错了。**
入场 `SetEffect(1)` 是进入 SAVELOAD 模式（以及所有 `.rat` 界面）的固定动画：标题入口与游戏内菜单
入口都该播、播的是同一段。本轮已把 `5ab4cc9` 的 title 改动全部还原，并把「两条入口同播入场」
用测试钉住。

---

## 1. A：还原了什么

`git diff f615851..5676266 -- apps/desktop/src/modes/title/{mod.rs,state.rs,tests.rs}` 恰好就是
`5ab4cc9` 的三文件改动（`5676266` 只改了 `behavior_evidence.rs`）。所以按 `f615851` 恢复这三个
文件**再只追加本轮的新测试/新测试读取器**，就等价于 `git revert 5ab4cc9` 的 title 部分。

| 位置 | 5ab4cc9 加了什么 | 本轮处理 |
|---|---|---|
| `title/mod.rs` `OpenAdvOverlay`（原 `:947-953`） | `if matches!(request.kind, Load \| Save) { state.finish_saveload_entrance(); }` | **删除**（`git diff` 仅剩这 7 行删除） |
| `title/state.rs` `finish_saveload_entrance()`（原 `:3490-3528`） | tick 顶到 `rest_tick`、`playing=false`、`elapsed_secs` 重锚、`slot_text.revealed=true, fade_secs=0.3` | **删除**（整段文档+函数） |
| `title/state.rs` `slot_text_state_for_test()`（原 `:1687-1694`） | 只为旧测试 1 读 `finish` 后的层状态 | **删除** |
| `title/state.rs` `install_slot_text_layer_for_test()`（原 `:1696-1708`） | 只为旧测试 1 注入「入场起点层」再让 `finish` 改它 | **删除** |
| `title/tests.rs` 末尾 3 条 overlay 测试（原 `:4422-4651`） | 断言「打开即 tick=rest=17」「层立刻 (true,0.3)」「源码护栏要求调用 finish」 | **删除并按相反预期重写为 5 条**（见 §4） |
| `title/state.rs` 新增（本轮） | — | `#[cfg(test)] play_anims_for_test()`、`playing_for_test()` 两个只读 getter，以及 `attach_slot_text_layer_for_test(texture)`（按 `refresh_slot_text` 当前 tick 同式计算初始 `(revealed, fade_secs)` 挂层；只为让测试 5 能断言 `advance_by` 的显现/300ms 淡入状态机；与旧 `install_slot_text_layer_for_test` 的固定 `(false, 0.0)` 不同）——均放在原有 `#[cfg(test)] impl SceneState` 块 |
| `title/tests.rs` 新增（本轮） | — | 末尾 5 条新测试 + `overlay_saveload_state` / `plain_layer_keys` helper（见 §4） |

还原后 `title/state.rs`、`title/mod.rs` 与 `f615851` 的差异只有上述测试用读取器/helper 与 mod.rs 的 7 行删除；
旧的三个测试名已不存在。`finish_saveload_entrance` / `slot_text_state_for_test` /
`install_slot_text_layer_for_test` 三个标识符在 `apps/desktop/src` 已搜不到（护栏测试也钉住）。

---

## 2. B：标题入口 vs 游戏内 ESC 菜单入口 —— 核对结果：还原后一致

### 2.1 我方代码链（`windowed_game`，真实游戏路径）

| 环节 | 标题入口（`windowed_game` 的 `GamePhase::Title`） | 游戏内 ESC 菜单入口（`OpenAdvOverlay`） |
|---|---|---|
| 创建 SAVELOAD 状态 | 标题 `windowed_game` 首次 `on_ready`：`SceneState::new(loaded, None, true)`（`title/mod.rs:1199`）→ `play_anims = true`；`enter_title`（GoTitle / `\Exit(4)`）同样 `SceneState::new(loaded, None, true)`（`:1115`） | `OpenAdvOverlay`：`SceneState::new(loaded, None, true)`（`title/mod.rs:918`） |
| 点读档 | 标题按钮 2 → `ConfirmAction::Jump("pfscr00.rat")` → `pending = Push(...)` → `apply_pending` 先播标题 `SetEffect(2)` 淡出到 `exit_fade_tick` → `adopt_scene(loaded, Push)`：`SceneState::new(loaded, None, self.play_anims)` + `next.play_anims = self.play_anims`（`state.rs:3798-3799`） | `GamePhase::Adv` → `AdvSession::take_scene_request()` → `OpenAdvOverlay` → `router::resolve` → `load_scene(pfscr00/pfscr10)` |
| 新状态 tick / playing / play_anims | `initial_tick(None, true, 17)` = `(0, true)`；`play_anims = true && true = true` | 同左 |
| `enter_submode` | 扫 11 槽、同步按钮态（不动 tick/playing/play_anims） | 同左（外加 `set_overlay_mode(true)` / Save 的 `set_save_snapshot`） |
| `prepare_gpu` → 文字层 | `refresh_slot_text`：`ready = !play_anims \|\| tick >= rest_tick` → `(false, 0.0)`（`state.rs:1399-1400`） | 同左 |
| 推进 | `advance_by`：tick 从 0 单调到 `rest_tick=17`，到线 `playing=false`；`layer.revealed` 在 `tick>=rest` 才置 true，再 300ms 把 `fade_secs` 推到 0.3 | 同左 |
| 退场 | 返回上级：按钮 222/242 或 Esc → `request_exit_with_fade`/`PendingJump::Pop` → `begin_fade_out` → 播 `SetEffect(2)` 到 `exit_fade_tick=50` 才切/退 | Esc → `request_cancel`（入场期被拦）→ `request_exit_with_fade` → `begin_fade_out` → 播到 50 → `take_overlay_exit() == Some(BackToParent)` |

**关键点：真实标题路径从来没有被钉在 rest_tick。** 上一轮 docs/115 §2「对照：标题路径为什么没有这个现象」
引用的是 `windowed_title`（`title/mod.rs:196`）——它**只被 `modes/debug/title.rs`（`--debug title`，
debug-tools feature）调用**，默认 `play=false` 是「开窗即定格完整画面」的截图预览工具，不是玩家会走的入口。
真实入口 `main.rs:130 Action::Default => modes::title::windowed_game(cli.mode)` 的 `on_ready` /
`enter_title` / `OpenAdvOverlay` 全是 `(loaded, None, true)`。`windowed_title` 的 `--tick` / `--play`
参数只是调试档位，本轮未改、也不应据此推断标题行为。

**结论：还原后两条路径 `tick=0 / playing=true / play_anims=true / entrance 进行中` 完全一致，
逐帧 tick、playing 与提交的普通图层逐项相同（测试 4 钉住）。**

### 2.2 原版依据（地址/伪 C）

| 事实 | 地址 / 位置 |
|---|---|
| 标题按钮 2（读档）写请求四元组 `{type=12, sub=3, stage=1, payload=0}` | `sub_41AD20`（`0x41AD20..0x41B03E`）case 2：`v6 = 12; v7 = 3; break;`，末尾写 `[this[1]+796] = {12,3,1,0}`（`reverse/ida_pseudo/GA_chs_window.c:21426-21452`） |
| 游戏内暂停菜单结果：读档 `'h'` 写 `{12,3,1,0}`；存档 `'i'` 写 `{13,2,1,0}` | `sub_40E420`（`0x40E420..0x40E501`）a2==18603：`case 'h': sub_40B210(this, 12, 3, 0)`；`case 'i': sub_40B210(this, 13, 2, 0)`（伪 C `:11432-11443`）；`sub_40B210`（`0x40B210..0x40B23C`）把 `{a2,a3,1,a4}` 写进 `[this[1]+796]`（伪 C `:8476-8488`） |
| ⇒ 标题读档与游戏内读档的请求**逐字段相同**（`{12,3,1,0}`），走同一个 type 12 SAVELOAD director、同一张 `pfscr00.rat`；游戏内存档是同一类的 type 13（`pfscr10.rat`） | 同上；另 `docs/97` 附表 `scene_id 12/13 = SAVELOAD（读/存）`、`docs/85:295-297` 路由 |
| 新 director 由 `0x404B20`（AdvScene OnUpdate）消费请求后 `call 0x405C70` 同步创建，没有按「来源」分支 | `docs/81` §11.1（`0x404CAA..0x404CD9`）；§5.10.3 表：标题 load/config/appendix/dialog 都走此路 |
| 任何 `CGRatObj::Open` 末尾**无条件** `SetEffect(1)`：tick 归 0、按钮管理器 `sub_62092F60(btnmgr, 0)` 禁用 | `Iks2DGrp.dll` `CGRatObj::Open` `0x620942D0`，`0x62094767..0x6209477F`；`SetEffect(1)` 分支 `0x62094812..0x62094848`（见 `title/anim.rs:51-100`） |
| 入场解禁在 `fade_in`：`CGRatObj::Update` `0x62094A10` 的 `0x62094BB5..0x62094BD2` → `0x62094D11 push 1 / 0x62094D16 call 0x62092F60` | 同上；`pfscr00/pfscr10.rat` 头 `fade_in=17, fade_out=50, frame=180, fps=60`（`tools/probe_rat.py`，docs/115 §2） |
| 槽位文字层：`18501`（`RAT_EFFECT_FINISHED`）且 `CGMan::IsShow`（`tick>=17`）后才对 11 槽 × 3 对象逐个 `SetEffect(1, 300, 0, 0)` 300ms 淡入；此前一直隐藏 | `sub_416030`（`0x416030..0x41611A`），伪 C `:17244-17289`；`docs/97` §4.4 第 9 条、`:17262-17265` |
| 入场未完 Esc 静默：`OnKeyDown` 要求 `flags & 8`（= 文字层已启动 / 入场完）才 `PlaySysSE(2)` + 模拟点击 222 | `sub_416120`（`0x416120..0x41614C`），伪 C `:17291-17304` |
| 退场：`sub_415EC0` 对 11 槽文本 `SetEffect(2, 100)`、主 `.rat` `SetEffect(2, 0)`，再清 `flags & 0xF7`；222/242 与 Esc 都走它 | `sub_415EC0`（`0x415EC0..0x415F62`）伪 C `:17155-17188`；`sub_415F70` 的 `case 222/242` |
| 正确做法 | 进入 SAVELOAD（无论标题按钮还是游戏内菜单）一律从 tick 0 播 `SetEffect(1)`；文字层 `tick>=17` 后 300ms 淡入；Esc 在 `<17` 时被忽略是原版行为 |

### 2.3 逐项排除「哪里被置 false / 钉 tick / `tick.is_none()`」

- `SceneState::new(..., None, true)` → `initial_tick(None, true, rest)` = `(0, true)`；`play_anims = play && tick.is_none()` = `true`。
- `adopt_scene`：`SceneState::new(loaded, None, self.play_anims)` 再 `next.play_anims = self.play_anims`（标题真实
  入口 `self.play_anims=true`）→ 子界面继承为真。
- `apply_pending` 的模态：`SceneState::new(loaded, None, self.play_anims)` 再 `m.play_anims = self.play_anims` → 继承为真。
- `enter_submode`：只复位 `slot_text=None`、`gpu_prepared=false` 并重扫槽/按钮态，**不写** `tick` / `playing` / `play_anims`。
- `OpenAdvOverlay`：还原后没有任何对 tick/playing/文字层的手动改写；`Config / Dialog / Album / Load / Save` 全部同构造。

---

## 3. C：全界面进退场审计表

审计手法：非测试代码全文 grep `play_anims | rest_tick | initial_tick | finish_ | snap | tick = |
play && | entrance | SetEffect | skip_.*fade | reset()`，逐个界面核对构造点与退场路径。
"原版应该" 一栏只写有地址/文档依据的；不确定项明说。

| 界面（`.rat`） | 原版应该 | 我方现状（还原后） | 结论 |
|---|---|---|---|
| **TITLE** `ptscr00.rat` 首进 / GoTitle 回标题 / `\Exit(4)` 回标题 | 新建 title director → `CGRatObj::Open` 无条件 `SetEffect(1)`（`fade_in=60`）；首进与 `\Exit(4)`（payload=0）先播 LOGO_MOVIE、影片 director 在栈顶时标题暂停，影片结束继续入场；GoTitle（`RequestScene(8,1,1)` payload=1）不播 LOGO | `windowed_game` `on_ready`：`SceneState::new(loaded, None, true)` → `start_logo_movie()`；`enter_title(..., play_logo_movie=true/false)`：同样 `(None, true)`。play=true 时 tick 0→59（`TITLE_REST_TICK`），`play_anims=true` | ✅ 有入场；**已知既有偏差（只报告，未改）**：`rest_tick=59` 比 `fade_in=60` 早 1 帧解禁（`anim.rs:16, 37-40`，已由 `entry_end_tick_is_each_interfaces_real_fade_in` 钉住） |
| TITLE **退场**（点按钮换场 / 新游戏 / 退出 / GoTitle 确认） | `SetEffect(2)` 播到 `fade_out=120`（`0x620947B0` 分支） | `pending`/`request_exit_with_fade`/`request_new_game_with_fade` 都走 `begin_fade_out` → 播到 `exit_fade_tick`（play_anims=true） | ✅ 无定格 |
| **标题 → 子界面**（CONFIG / ALBUM / SAVELOAD） | `sub_41AD20` case 2/3/4 写 `{12,3,1,0}` / `{14,2,1,0}` / `{15,1,1,0}` → 新 director → `.rat` Open `SetEffect(1)` | `apply_pending` 先播标题淡出；`adopt_scene` 继承 `self.play_anims=true` → 新场景 tick=0、playing=true → 入场 | ✅（测试 4 行为级钉住标题→SAVELOAD；CONFIG/ALBUM 同一函数） |
| **子界面 → 回到 TITLE**（Esc/返回 Pop `ptscr00.rat`） | 原版是 director 栈：标题在被 CONFIG/ALBUM/SAVELOAD 盖住时没有销毁（`0x405C70` 建的子 director 结束是节点 state=5 弹栈，见 `sub_416030` 的 `else` 分支）；标题的 `CGRatObj` 已到过 `fade_in` 进入停驻（`state&4`），恢复后是否**重播**入场未在本轮从汇编证实 | 我方 `adopt_scene(Pop)` 会 `SceneState::new(loaded, None, true)` 新建 → **从 tick 0 重播标题入场**（与「刚进游戏」同形） | ⚠ **只报告、未改**：行为=「回来时标题动画重播一次」。用户抱怨的是缺动画；此为可能的方向③差异（原版可能停在已播完的静止帧）。若需修需先确认原版栈恢复语义，超出本轮「还原+一致」范围 |
| **CONFIG** `poscr01..04.rat` | 标题 case 3 / 游戏内 menu `'j'` 同写 `{14,2,1,0}` → 新 director；`fade_in=27`、`fade_out=55`；关闭按钮 42/43 → 退场 | 标题路径 `adopt_scene` 继承 play_anims=true；游戏内 `OpenAdvOverlay` 用 `(None, true)` → tick=0 入场 27 帧；`on_config_button` 的 `ConfigOutcome::ConfirmAndSave / CancelAndRevert` → `close_config()` → 挂 `pending` → `apply_pending` 播 `SetEffect(2)` 到 55 再切（期间 `flush_pending_config_*` 延后到退场后/关窗时） | ✅ 无定格；既有测试 `entrance_gate_blocks_...`（poscr01）覆盖 |
| **ALBUM** `pxscr02`（选人 55/70）/ `pxscr03..08`（分类 52）/ `pxscr09`（48）/ 底栏 `pxscr00`（55/105）/ 遮罩 `pxscr01` | 标题 case 4 → `{15,1,1,0}` → 新 director；主场景、底栏 `pxscr00`、遮罩 `pxscr01` 是各自独立的 `CGRatObj`，各有自己的 `fade_in`/`fade_out`；`18501 + IsShow` 后曲名/曲号 200ms（`sub_409A50/409D30`）、分类缩略图/页码 200ms（`sub_4087B0`）；放大图 200ms（`sub_408A20/409040/409120`）；退出按各层 `SetEffect(2)` 等最慢层（`0x40B1C0` 逐句柄） | 主场景由 `adopt_scene`（继承 play_anims=true）/`OpenAdvOverlay` 的 `(None,true)` 从 tick 0；`new_album_bar` 在 `self.play_anims=true` 时 `(tick=0, playing=true)`，`bgm_revealed/page_revealed=false` 等 `rest_tick` 后再 0.2s 淡入；`album_zoom.fade_secs` 从 0 起 0.2s；`exit_fade_tick` 取三层最大值（105）；`album_exit_in_progress` 区分页内换图与退出 | ✅ 无定格；既有 `album_bar_entrance_gate_is_its_own_fade_in_not_the_main_scenes`、`entrance_gate_blocks_...`（pxscr02）覆盖 |
| **SAVELOAD（标题入口，Load）** `pfscr00.rat` | 标题按钮 2 `{12,3,1,0}` → 新 type 12 director → `.rat` Open `SetEffect(1)` 17 帧 → 文字 300ms；Esc/222 `SetEffect(2)` 到 50 | `adopt_scene`：`SceneState::new(loaded, None, self.play_anims=true)` → tick=0/playing=true/play_anims=true | ✅ **本轮修复（恢复）**（测试 4 逐帧对比） |
| **SAVELOAD（游戏内叠层，Load/Save）** `pfscr00` / `pfscr10` | 菜单 `'h'` `{12,3,1,0}` / `'i'` `{13,2,1,0}` → 同一 type 12/13 director 类 → 同一张 `.rat` 同样 `SetEffect(1)` 17 帧 → 文字 300ms；Esc 入场期静默（`sub_416120`） | `OpenAdvOverlay`：`SceneState::new(loaded, None, true)`；上一轮 `finish_saveload_entrance()` 调用已删 | ✅ **本轮修复（还原）**（测试 1、2） |
| **DIALOG** `pdscr00..05.rat`（标题模态 / 游戏内 GoTitle·GoNext 叠层 / 独立 `--scene`） | `sub_40DA30` 在父窗口内新建子 `CGMan`，`OpenGObj` 即 `SetEffect(1)`（`fade_in=12`、`fade_out=20`）；GoTitle 确认走 `0x40B3C0 RequestScene(8,1,1)`（payload=1，不播 LOGO） | 标题模态 `apply_pending`：`SceneState::new(loaded, None, self.play_anims)`（真实=true）→ tick 0；游戏内 `OpenAdvOverlay` Dialog → `(None, true)`；模态自带入场门禁（`handle_modal_input` 的 `modal.entrance_in_progress()`）；确认/取消后 `modal.fading_out=true` 播到 `fade_out_target` 再执行 action（`apply_pending`）；Esc 取消同样先播退场 | ✅ 无定格；既有 `dialog_modal_has_its_own_entrance_gate_at_fade_in_12`、`entrance_gate_blocks_...`（pdscr00）覆盖 |
| DIALOG 的 **GoTitle 确认** 特例 | 未核：`sub_40B3C0 RequestScene(8,1,1)` 直接盖新标题；对话框自身是否播完 `SetEffect(2)` 待证 | `handle_modal_input` 的 `skip_modal_fade`：`GoTitle` 的确认**跳过模态自身的淡出**，由 `OverlayToTitle → enter_title` 的新标题入场（从 tick 0）接上 | ⚠ **只报告、未改**（既有行为，源自 `f3990db`，无详细依据；不影响标题入场照播） |
| **ADV 暂停菜单 MENU** `pqscr00.rat` | 新 director（`sub_40E420` 系，`docs/95 §1.3`）：`SetEffect(1)` 11 帧 → 停驻 → `SetEffect(2)` 到 23；入场期 `sub_62092F60(0)` 禁按钮 | `adv/menu.rs::load_menu`：`MenuScene { phase: Entering, tick: 0, enter_end: fade_in=11, exit_end: 23 }`；`advance` 到 11 → `Ready`；`start_exit` 从 11 播到 23 才通知关闭；入场期点击/悬停被挡（`menu.rs:934..`，测试 `menu.rs:2014`） | ✅ 无跳过 |
| **参数窗 param win**（`psbase/…`，`param_win.rs`） | Init `OpenGObj(...,1)=SetEffect(1)` `0→fade_in=23` → 等输入 → `SetEffect(2) fade_in→fade_out=55` → `Show(0)`；入场期按住 Ctrl 按原版加速（`0x41364C GetAsyncKeyState(17)`） | `ParamWindow::new`：`Phase::Entering`，tick 0；`tick(delta, ctrl)`：Entering→(delta)…→Armed；`begin_leave` → Leaving `SetEffect(2)` → Finished；Ctrl 只在 Entering 生效 | ✅ 无跳过；既有 param_win 单测覆盖（含 Ctrl） |
| **章节卡 chapter card**（`pbs01..` 等，`chapter_card.rs`） | Init `OpenGObj(...,1)` → `fade_in` → 等输入 → 输入/左键/Ctrl `flags|=2` → `SetEffect(2)` `fade_in→fade_out` → `Show(0)` | `ChapterCard::new`：`Phase::Entering` tick 0；`tick` 走到 `fade_in` 停驻等输入；输入/`Ctrl` → `start_fade_out()` 由 `fade_in` 播到 `fade_out` → Finished | ✅ 无跳过；既有单测覆盖 |
| **eyecatch 过场**（`\Exit(5)` → `eyecatch_scene.rs`） | `\Exit(5)` → type 6 (eyecatch) director；整段 `PlayingIn`（`fade_in`）→ `PlayingOut`（`fade_out`）→ 结束；Ctrl 为原版跳过 | `start_eyecatch` → `EyecatchScene::new`：`Phase::PlayingIn` tick 0；`tick` 自动走 fade in → fade out → Finished；`advance` 期间 ADV 冻结，结束 `retire_eyecatch` | ✅ 无跳过；既有 `exit_5_starts_eyecatch_from_route_and_freezes_then_resumes` 等 |
| **Backlog 回跳确认框**（`pdscr04.rat` 样式，*enhancement*，原版没有回跳功能） | 无原版对应（维护者新增功能）；弹窗本身按 DIALOG 惯例：`fade_in=12` 入场、`fade_out=20` 退场、入场期按钮不可点 | `rewind_dialog::load`：`DialogPhase::Entering, tick: 0`；`request_open` 复位到 Entering/0；按钮取消/确认 → `close()` → `start_exit` 播到 `fade_out`；`tick` 到终点才 `open=false` | ✅ 正常路径有入场+退场；**只报告**：`RewindDialog::reset()`（`adv/mod.rs:4641`，关整个 Backlog 时调用）直接丢弃场景、**不播退场**——enhancement，无原版对照，本轮未改 |
| **Backlog / 回跳框本体**（*enhancement*） | 原版是另一套 2D 绘制（`BS_WIN`）；无 `.rat` 式入场淡入证据 | 本轮未逐行审计（在 `adv/backlog.rs`，并行代理范围） | — 不在 `.rat` 进退场审计内；只报告 |
| **影片**：标题 LOGO（gadat100）/ 鉴赏 Movie / ADV `\Movie` | type 9 movie director：全屏直接播，无 `.rat` 式淡入；Esc 跳过（`sub_413400` 只认 VK 27），Ctrl 不加速 | `start_logo_movie` / `play_album_movie_for_test` / `movie_scene`：影片在屏全屏替换并冻结底层 tick；Esc 跳过；`advance_by` 只在 movie 在屏时推进影片 | ✅ 无涉 `SetEffect`；未改（并行代理范围） |
| **`--debug title` / `windowed_title`（仅调试）** 所有可预览界面 | 不适用（调试预览，非原版路径） | 默认 `play=false` 钉 `rest_tick` 定格；`--play` 从 0 推；`--tick N` 钉；`--scene` 指定任意 `.rat` | ✅ 刻意保留（截图/排查工具）；**不是玩家入口**，不能作为「标题路径没有入场」的依据 |
| ADV 场景过渡（文本场景 `\Exit` 等） | 场景切换有 600ms 淡出/淡入（`0x429c40` 等 `SetEffect`） | `adv/mod.rs` 的 `Effects` 路径；本轮仅 grep 无 `finish/snap/定格` 类代码，未逐函数重审 | — 只报告：超出本轮 title 范围，未发现同形「跳入场」 |

### 3.1 审计结论

- **有问题的只有上一轮 `5ab4cc9` 的 SAVELOAD 叠层定格**（以及它把真实标题入口误判成
  `windowed_title` 预览态）——已还原。
- **其它 `.rat` 界面（CONFIG / ALBUM / SAVELOAD 标题入口 / DIALOG / MENU / param win / chapter
  card / eyecatch / 回跳确认框）的入场全部从 tick 0 按各自 `.rat` 头的 `fade_in` 起播、退场播
  `fade_out`**；没有找到第二处「跳过/定格入场」或「少播淡出」的生产代码（`grep` 命中仅剩
  `skip_modal_fade` 与 `RewindDialog::reset` 两处，均只报告，见上表）。
- 只报告、未改的三项：① 回子界面再回标题时我方**重播**标题入场（原版栈恢复语义未证）；
  ② GoTitle 确认跳模态自身淡出（既有 `skip_modal_fade`）；③ enhancement 的
  `RewindDialog::reset()` 关 Backlog 时不播退场。另 ④ TITLE `rest_tick=59` vs `fade_in=60`
  的 1 帧早解禁是既有特判。

---

## 4. 新测试（`apps/desktop/src/modes/title/tests.rs` 末尾；5 条）

| # | 测试名 | 钉住什么 |
|---|---|---|
| 1 | `overlay_saveload_opens_at_tick_zero_plays_entrance_and_does_not_exit_by_itself` | 真实 `pfscr10.rat`（Save）与 `pfscr00.rat`（Load）：叠层打开即 `tick=0`、`rest_tick=17`、`play_anims=true`、`playing=true`、`entrance_in_progress()`；11 行槽位内容 + 字形 > 0（有字库时）；t=0 `sprites()` 含全屏黑纯色遮罩 `[0,0,0,0xFF]`；入场期 `request_cancel()==None` 且不起退场；逐帧 tick 单调增、到 17 停驻、`playing=false`、全程 `take_overlay_exit()==None`；播完后的静止帧非加法图层与 `SceneState::new(..., None, false)`（标题入口定格参考态）逐项相同；t=0 入场帧 != 静止帧；静止帧无纯色遮罩残留；之后再推 90 帧无输入：`take_overlay_exit()==None` 且 tick 恒 17 |
| 2 | `overlay_saveload_cancel_returns_to_parent_after_fade_not_instantly` | 打开时 tick=0；入场期 Esc 静默（`request_cancel()==None`、不 `is_fading_out()`、不挂 `pending_exit`）；推进入场到 17 后 Esc：`is_fading_out()`、`is_fading_out_to_exit()`、`waiting_for_exit_fade_for_test()` 为真、`exit_fade_tick_for_test()==50`、期间 `take_overlay_exit()==None`；步进到 tick=50 门禁关闭（frames>0）；合成 `play_anims=false` 场景的立即可退出路径 `take_overlay_exit()==Some(BackToParent)` 且一次性 |
| 3 | `open_adv_overlay_starts_saveload_at_tick_zero_with_entrance_animations` | 源码护栏：`OpenAdvOverlay` 中 `let mut state = SceneState::new(loaded, None, true);` → `enter_submode()` → `prepare_gpu(renderer)` 顺序，且不含 `finish_saveload_entrance` / `self.tick = self.rest_tick` / `initial_tick(` / 旧的 Load\|Save 专门分支；`state.rs` 不含 `fn finish_saveload_entrance`、`slot_text_state_for_test`、`install_slot_text_layer_for_test`；`SceneState::new` 保留 `play_anims: play && tick.is_none(),`；`refresh_slot_text` 保留 `ready = !self.play_anims \|\| self.tick >= self.rest_tick` 与 `(ready, if !self.play_anims { 0.3 } else { 0.0 })`；`advance_by` 中 `if !layer.revealed && self.tick >= self.rest_tick` 与 `layer.fade_secs = (layer.fade_secs + dt.max(0.0)).min(0.3);`；`adopt_scene` 的 `SceneState::new(loaded, None, self.play_anims);` + `next.play_anims = self.play_anims;`；`apply_pending` 模态同样继承；`windowed_game` 的 `on_ready` 与 `enter_title` 都是 `SceneState::new(loaded, None, true)`（前者还有 `state.start_logo_movie()`） |
| 4 | `saveload_entrance_is_identical_from_title_entry_and_in_game_overlay` | 行为级两入口对比：标题态 `SceneState::new(ptscr00.rat, None, true)`（与 `windowed_game` 的 `on_ready`/`enter_title` 同形）→ 播到 rest 59 → 选按钮 2 → `confirm()` 排 `pending_jump_for_test()==Some("pfscr00.rat")` → `adopt_scene(real pfscr00, Push)`；游戏内叠层同形构造；两者打开后均 tick=0/rest=17/play_anims=true/playing=true/entrance 中；t=0 帧普通图层相同；同步推进到 17：逐帧 tick、playing、普通图层逐项相同 |
| 5 | `saveload_slot_text_layer_stays_hidden_during_entrance_then_fades_in_300ms` | 槽位文字层的行为：真实 `pfscr10`/`pfscr00` 叠层用 `attach_slot_text_layer_for_test` 按入场起点形状 `(revealed=false, fade_secs=0.0)` 挂层后，tick 0..16 的 `sprites()` 全都不含文字层；刚跨到 tick=17 的那一帧仍不显现（时间轴先于 tick 更新/OnMsg 下一拍到）；再下一帧显现且首帧 alpha 很小（>0,<40）；之后逐帧 alpha 单调上升到 255，约 18 帧（0.3s）完成、期间 tick 恒 17；文字层位于 (0,0) |

说明：旧测试里「与标题定格帧逐项相等」的断言**保留但改成在播完入场后**（测试 1）；
「打开即 tick=rest」的断言改成相反的 `tick=0 / playing=true / play_anims=true`（测试 1、4）。
旧测试 2 的退场断言全部保留（测试 2），仅把「Esc」放在入场播完之后（符合原版 `sub_416120`）；
旧测试 3 的源码护栏改为护栏「没有定格捷径 + 构造/继承正确」（测试 3）。

未新增任何键鼠映射；未改 `behavior_evidence.rs`。

---

## 5. 变异验证（改 `apps/desktop/src/modes/title/` 后只跑相关 filter；每次已还原并核对哈希）

| 变异 | 命令（filter） | 结果 |
|---|---|---|
| M1：`OpenAdvOverlay` 的 `SceneState::new(loaded, None, true)` 改成 `false`（复现「叠层定格」） | `cargo test -p desktop --bin desktop --offline open_adv_overlay` | `open_adv_overlay_starts_saveload_at_tick_zero_with_entrance_animations ... FAILED` @ `tests.rs:4690`：`OpenAdvOverlay 必须以 SceneState::new(loaded, None, true) 打开（tick=0/play_anims=true）`。注：1/2/4 是直接构造状态测 `SceneState` 语义，**不**经 mod.rs，所以该变异只有源码护栏变红——所以护栏必须保留 |
| M2：`adopt_scene` 的 `SceneState::new(loaded, None, self.play_anims)` 改成 `false`（标题→SAVELOAD 定格） | `cargo test ... saveload_entrance_is_identical` / `open_adv_overlay` | `saveload_entrance_is_identical_from_title_entry_and_in_game_overlay ... FAILED` @ `tests.rs:4859`：`标题入口: 打开时 tick=0`（left 17, right 0）；护栏 `FAILED`：`adopt_scene 必须继承来源场景的 play_anims` |
| M3：`refresh_slot_text` 的 `let ready = !self.play_anims \|\| self.tick >= self.rest_tick;` 改成 `true`（文字层提前显现，复现「刚进就显示文字、不等入场」） | `cargo test ... open_adv_overlay` | `FAILED` @ `tests.rs:4738`：`槽位文字层必须等入场播完（tick>=rest_tick）才 revealed` |
| M4：`advance_by` 的 `if !layer.revealed && self.tick >= self.rest_tick {` 改成 `if !layer.revealed {`（文字层入场第 1 帧就显现） | `cargo test ... saveload_slot_text_layer` | `saveload_slot_text_layer_stays_hidden_during_entrance_then_fades_in_300ms ... FAILED` @ `tests.rs:4932`：`pfscr10.rat: tick=1 仍在入场，不得提前显示槽位文字`（源码护栏 3 也会红） |
| （上一轮 docs/115 的 M：删 `finish` 里 tick/播放头 → 3 条旧测试红） | — | 旧测试已删，不再适用 |

还原后相关 filter 全绿：`overlay_saveload` 2 passed；`saveload_entrance_is_identical` 1 passed；
`open_adv_overlay` 1 passed；`saveload_slot_text_layer` 1 passed；`modes::title::tests::` 95 passed / 0 failed。
（注意：变异后用文件拷贝还原可能保留旧 mtime 让 cargo 复用变异后的测试二进制——本轮踩过一次，
最终以「重建后的二进制 + 重新跑」的结果为准，并核对 `state.rs`/`tests.rs` 与备份哈希一致。）

---

## 6. 实际测试输出（2026-12-16 20:54–21:05 本机）

### 6.1 全量 `cargo test -p desktop --bin desktop --offline`（本工作树，含并行代理未提交改动）

第一次（20:57 左右，并行代理还在改 `adv_driver.rs` / `movie_scene.rs` 时）：
`test result: FAILED. 1265 passed; 1 failed; 7 ignored` —— 唯一失败是
`modes::adv::movie_scene_tests::movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame`
（`modes/adv/mod.rs:17990`：`驱动层已取到 deferred 的 L2`，`left:["L1"] right:["L2"]`），
不在本轮写入范围，是并行代理的中间态。

**第二次（并行代理继续落改动后复跑）**：`test result: ok. 1274 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 44.36s`（`_tmp/fix-entrance-anim2/cargo-test-bin2.log`）。

**最终（追加槽位文字层行为测试后，21:08 前后重建二进制再跑）**：

```
test result: ok. 1275 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 62.06s
```

（`_tmp/fix-entrance-anim2/cargo-test-bin3.log`；全量 1275 passed 包含并行代理新增的测试，
其中 `modes::title::tests::` 95 条、0 失败。隔离到 HEAD + 本轮改动应为 1261 passed / 7 ignored：
基线 1259 + 删 3 条旧测试 + 加 5 条新测试 = 净 +2。）

- 本轮涉及模块全绿：`cargo test -p desktop --bin desktop --offline modes::title::tests::` →
  `test result: ok. 95 passed; 0 failed; 0 ignored; 0 measured; 1187 filtered out`（`cargo-test-title-final2.log`）。
- 五个新测试单独结果：`overlay_saveload` 2 passed；`saveload_entrance_is_identical` 1 passed；
  `open_adv_overlay` 1 passed；`saveload_slot_text_layer` 1 passed。

### 6.2 `behavior_evidence` / 台账

`cargo test -p desktop --test behavior_evidence --offline` → **`test result: ok. 21 passed; 0 failed;
0 ignored`**（`_tmp/fix-entrance-anim2/cargo-test-behavior.log`）。

未改 `behavior_evidence.rs`（本轮无新键鼠映射，无新资源字面量）。新测试没有新增写死的资源名/路径常量：
场景名用既有真实资源测试的写法（`real_scene(&assets, "pfscr10.rat")` 等既有字面量）传入。

---

## 7. 缺口 / 需 lead 收口时注意

1. 全量在并行工作树最终复跑是绿的（§6.1 第二次：1274 passed / 7 ignored，`behavior_evidence` 21/21）。
   合并后请在整合树再跑一次 `cargo test -p desktop --bin desktop` 与 `behavior_evidence` 确认。
2. 没有开窗目视：任务铁律「绝对不许启动任何游戏进程」，本轮没有启动 `desktop.exe` / 游戏，
   所以没有 `GA_SHOT_DIR` 真机截图；GPU 上传（`renderer.upload` / `refresh_slot_text` 的实际贴图）未在
   单测中执行（用 `build_slot_overlay` 的软件画布 + 真实 `.rat` 的 `sprites()` 逐 tick 状态代替）。
   **观感验收仍需 lead 在整合后真开窗看一眼**：ESC 菜单 → 读档/存档 与 标题 → 读档 都应看到
   「全黑 → 背景+槽位按钮 → 窗口框/标题/返回键淡入 → 槽位文字 300ms 淡入」。
3. **docs/115 是错误结论**：已在 docs/115 顶部加「已推翻，见 docs/117」横幅；docs/115 的正文保留作
   历史记录，不要再按它把叠层定格。
4. 只报告未改的 4 项见 §3.1（重播标题入场、GoTitle skip_modal_fade、RewindDialog::reset、
   TITLE rest 59 vs fade_in 60 既有特判）。
5. 改动文件（相对 HEAD 5676266，仅本轮范围）：
   - `apps/desktop/src/modes/title/mod.rs`：-7（删 `finish_saveload_entrance()` 调用）
   - `apps/desktop/src/modes/title/state.rs`：删 `finish_saveload_entrance` + 2 个旧辅助；加 2 个测试 getter + 1 个槽位文字层测试挂载 helper
   - `apps/desktop/src/modes/title/tests.rs`：删 3 条旧 overlay 测试；加 5 条新测试 + `overlay_saveload_state` / `plain_layer_keys` 两个 helper
   - `docs/117-…md`（本文）；`docs/115-…md`（仅顶部横幅）
   - 未 commit / 未 push；未碰 `modes/adv/**`、`adv_driver.rs`、`crates/**`、`title/movie.rs`、`behavior_evidence.rs`。

---

## 注（2026-12-17，见 [docs/126](126-eyecatch过场按钮与等待输入.md)）

* 行 114「eyecatch 过场：整段 PlayingIn → PlayingOut → 结束；`tick` 自动走 fade in → fade out →
  Finished」是**旧实现**：原版入场到 `fade_in` 后停在静止帧等按钮 104..108，只有按 108 之后
  （下一 tick）才转 `SetEffect(2)`；旧 `tick` 的自动淡出正是维护者报告「过场只显示背景然后突然
  跳过」的原因。
* 行 109「游戏内 GoTitle·GoNext 叠层」：`OpenAdvOverlay` 此前只把 `DialogVariant::GoTitle` 翻成
  `pending_dialog`，GoNext 会落进 `enter_submode` 的 `ReturnToTitle` 兜底；docs/126 已补 GoNext →
  `GoNext / DialogAction::GoNext`，并在 `perform_dialog_action` 的 overlay 分支回 `BackToParent`。
