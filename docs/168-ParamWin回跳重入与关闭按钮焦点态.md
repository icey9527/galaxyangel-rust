# 168 · ParamWin 回跳/重入与关闭按钮焦点态

> 日期：2026-12-18 / 19（夜）
> 改的文件：`apps/desktop/src/adv_driver.rs`、`apps/desktop/src/modes/adv/mod.rs`、
> `apps/desktop/src/modes/adv/param_win.rs`（+ 本文件）。
> 未 commit / 未启动任何游戏进程；GPU 行为只做了无 GPU 句柄的 `RatScene` 级验证。

## 0. 结论（TL;DR）

用户两条报告，根因不同：

1. **「回跳到前面就不会重新进入这个模式了」/「进模式结果不会进入状态」**：
   `\ParamWin` 被我方做成了一条「**每个 ADV 节点只发一次**」的请求，而原版**每次取指到**
   `\ParamWin`（或 `\Chapter`）都会发一次新请求。三层叠加：
   * `adv_driver.rs` `Action::ParamWin` / `Action::Chapter` 用 `chapter_step == Idle` 当闸门
     ⇒ 同一节点第二条 `\ParamWin`（9997.scn「再让我看一遍吧」→ `>L9997042` 的真实路径）
     不再发请求；先 `\Chapter` 后 `\ParamWin` 的同一节点里参数窗永不开。
   * `AdvScene.param_win_started: bool` 起过一次就永不复位 ⇒ 即使驱动发了请求也不再起窗。
   * `AdvScene::apply_rewind` 不恢复这两个闸门 ⇒ 回跳到 `\ParamWin` **之前**的页并重放时，
     旧 bool 仍为 true ⇒ 窗被吞（用户报告的主路径）；反过来若游标被别的路径清掉、
     快照又在 `\ParamWin` 之后，则可能凭空弹窗。
   * 顺带：回跳后 `seen_text_clear_seq` / `seen_scene_chg_seq` 没拨回快照值，重放到
     `\gFade(1)` / `\SceneChg` 时 `sync_*_seq` 会因「序号 == seen」跳过；
     防御性地把回跳时可能仍在屏的 `param_win` / `chapter_card` 送 gc。
2. **「返回按钮没有选择/悬停态」**：
   原版 `psscr00.rat` 的按钮 170 确实**有焦点贴图**：悬停命中 → `SetFocus` → 切 `%sf`
   （容器里的 `psbtn00f.t32`，粉红/金色高亮「关闭」）；移开/离开窗口/退场回 `psbtn00.t32`
   常态。我方 `scene_from_rat` 已经装好变体、`RatScene::sprites()` 已经按
   `buttons.visual_for` 换图，**缺的是把 `PointerMove`/`PointerLeave` 喂给参数窗的按钮管理器**
   （`AdvScene::handle` 的 param_win 分支没有这两条臂，`ParamWindow` 也没有 hover 入口）。
   * 原版**没有「按下态」贴图**：`OnLButtonDown` 只置捕获位、不换图；`%sb` 是 Blocked、
     `%sl` 是 Locked，容器里也没有 `psbtn00l/b`。所以按下时只能保持焦点态/常态，
     没有第三张图可切（见 §2.3）。
   * 原版按钮管理器在 `SetEffect(1)`/`SetEffect(2)` 被 `sub_62092F60(btnmgr,0)` 停用、
     `fade_in` 到点才解禁 ⇒ 入场/淡出期不产生焦点、也不提交点击。
     所以旧测 `clicking_close_during_entry_still_leaves` 的前提是错的，已按原版更正。
   * 音量侧：悬停 `0x484A(0,0)`（`notify_flags & 0x1000`）、点击确认 `0x484A(1,1)`
     （`0x2000`）、Esc `sub_4055B0(2)` 都按原版补上了命名入口的 `sys_sfx` 调用。

> ★ **更正 docs/108 的一条结论**：docs/108 §A1/A2 曾把 `adv+0x134` 的 `0→1→2→释放`
> 说成「同一个 ADV 会话里到了 2 就永不回 0，后续同名指令只释放、不重发」。这是错的：
> 每次取指分发 `sub_427660` 在 `0x00427694 mov dword ptr [ebp+0x134], 0` **无条件清 0**，
> 然后才 `switch` 到动作码 19/25。`1 → 2 → sub_423FD0` 是**同一请求**在后续帧里
> 主状态机 `sub_423550`（case 0xA → `sub_428FF0`、case 0xB → `sub_429070`）重复调 handler
> 时的两态，不是跨指令、跨节点的「一次性闸门」。本文的修复以此为准。

---

## 1. 原版机器码证据

### 1.1 `adv+0x134` 在每次取指前被无条件清 0

`reverse/ida_pseudo/GA_chs_window.c`：

* `sub_427660`（取指分发一条动作，`:30431` 附近调 `sub_428FF0(this)`）里的
  **`0x00427694 mov dword ptr [ebp+0x134], 0`** 在按动作码分派**之前**；
  动作码 25 → `sub_429070`（`\Chapter`）、19 → `sub_428FF0`（`\ParamWin`）。
* `sub_423550(this, dt)`（`:27214`，主状态机）用 `switch (*(this+0x130))`：
  * `case 0xA: sub_428FF0(this);`（`:27254..27255`）
  * `case 0xB: sub_429070(this);`（`:27257..27258`）
  —— 即参数窗/章节卡在屏期间（主状态 10 / 11）每帧**再次进 handler**，这次才看到
  `adv+0x134 == 1`（→ 2）、下一帧 `== 2`（→ `sub_423FD0` 释放、恢复取指）。

`sub_428FF0`（`:31266` 起）摘要：

```text
eax = [esi+0x134]
0 → sub_425370(0)（FontClear(0)；其首条 mov byte [esi+0x25CD], 0 清锁存位）
    sub_423FF0(this, 10)          ; adv+0x130 = 10（主状态=参数窗）
    [game+0x31c..] = {10,2,1,0}   ; 场景请求记录（type=10 sub=2 stage=1 payload=0）
    [[adv+0x20]+8] = 4
    [esi+0x134] = 1
1 → [esi+0x134] = 2
2 → sub_423FD0                    ; 释放，恢复取指
≥3 → ret
```

`sub_429070` 同形（0 → 清锁存 + `sub_423FF0(…,11)` + `{7,2,1,章号}` + `+0x134=1`；1→2；2→释放）。

⇒ 结论：**只要脚本再次取指到 `\ParamWin`/`\Chapter`，`adv+0x134` 必为 0 ⇒ 必发新请求**。
「同一节点只用一次」不成立。

### 1.2 真脚本里的同节点第二次 `\ParamWin`（决定性旁证）

`9997.scn`（解出的文本：`_tmp/survey-mini-modes-affection/9997.txt`），`IDS0901`：

```text
我知道了。那么，请稍等一会儿。
\gfade(0,0,0.5)
\ParamWin
\SceneChg(3,24,0,0,0,0,0)
\gfade(1,0,0.5)
...
@(ss \SelStart(0) 再让我看一遍吧 / 不必了，谢谢你的好意 @)ss
  ↳ 选「再让我看一遍吧」→ 对白「不好意思，再让我看一遍吧。」→ >L9997042（同一节点内的标号）
  ↳ 回到 `我知道了。那么，请稍等一会儿。` 那段 → 再次 `\gfade(0,0,0.5)` → 再次 `\ParamWin`
```

即**同一个 ADV 节点内第二次 `\ParamWin` 是原版真实支持的路径**（玩家选「再让我看一遍」）。
旧实现两处（驱动闸门 + 场景 bool）正好把这条路径吞掉。

`0224.scn`（教程）：全文没有 `\Chapter`；`\ParamWin` 在 `IDS0212` 第 1044 行左右
（`_tmp/survey-mini-modes-affection/0224.txt`）。它走的是正常的单次路径，
不在本文的回归里直接跑（见 §6）。

### 1.3 `adv+0x134` 的写点很多，它是「主状态的子状态」

`_tmp/fix-paramwin-rewind-close/map308.py`（伪 C 里 `adv+308`=`adv+0x134` 的写入点 → 函数名）
列出几十处写点（对白页 `sub_424530`/`sub_424F40`、过渡 `sub_424070`、
`\RatShow`/`\RatClear`/`\Movie` 等都会改它）。进一步说明它不是 `\Chapter`/`\ParamWin`
专用的「一次性 latch」。

---

## 2. 原版 `psscr00.rat` 返回按钮（170）的状态

### 2.1 真实数据（gadat032.pak）

| 项 | 实测 |
|---|---|
| 按钮对象 | `psscr00.rat` 仅 1 个按钮：obj6 `psbtn00.t32`，`buttonID = 170`，`state = 0x3002`，T32 头 priority `0xC111`，`pt = (251, 417)`，**140×38** |
| 焦点变体 | 容器里**存在** `psbtn00f.t32`（gadat032.pak #2028，hash `0xf4fb1c1a`，140×38，priority `0xC113`，`pt = (251, 417)`） |
| 不存在的变体 | 没有 `psbtn00l.t32`、`psbtn00b.t32`、`psbtn00.tan`；没有 `psbtn01*`/`psbtn02*` |
| `notify_flags` | `state & 0x7000 = 0x3000` ⇒ `0x1000` 悬停音（`0x484A(0,0)` → `PlaySysSE(0)` / `ses_0001.wav`）+ `0x2000` 点击确认音（`0x484A(1,1)` → `PlaySysSE(1)` / `ses_0003.wav`） |
| 视觉差 | 解 PNG 对比：常态蓝色「关闭」；焦点 `psbtn00f` **粉红/金色高亮**，4635 像素不同（max channel 255） |

PNG 证据（临时目录）：`_tmp/fix-paramwin-rewind-close/tex/psbtn00.png`、
`tex/psbtn00f.png`、对比图 `btn_normal_vs_focus.png`；脚本 `find_psbtn.py` / `dump_tex.py` / `cmp_btn.py`。
（`cmp_btn.py` 的 4635 差异数见 handoff 记录；本目录留存了产物。）

### 2.2 原版状态机（docs/97 §1.3 / docs/133 §2 已逐条核过）

| 事件 | 机器码 | 效果 |
|---|---|---|
| `SetEffect(1)`（Open / 入场） | `0x62094848` → `call 0x62092F60(btnmgr, 0)` | KillFocus + 清激活位 ⇒ 入场期不悬停、不提交 |
| `Update` 追平 `fade_in` | `0x62094D16 push 1; call 0x62092F60(btnmgr,1)` | 解禁；`sub_620932A0` 只重算显示状态，**不**命中静止指针（不会自动亮） |
| `OnMouseMove` 命中可聚焦按钮 | `0x62093E10` → `SetFocus` `0x62093A70` | 置 bit1(Focus)、把该按钮的显示对象切到 `%sf`（`psbtn00f.t32`）；`flags & 0x1000` → `PostMessage(0x484A,0,0)` 悬停音 |
| `OnMouseMove` 未命中 | `KillFocus` `0x62093AE0` | 清 bit1、按 `%sb > %sl > 常态` 恢复显示（此按钮没有 `%sl/%sb` ⇒ 回 `psbtn00.t32`）；清全局焦点 |
| `OnLButtonDown` | `0x6208AC70` → `0x62093C50` | 只置捕获位；**不换图**（没有 pressed 贴图） |
| `OnLButtonUp` 提交 | `0x62093CA0` | 焦点按钮是 170 ⇒ `0x48AB / wparam = 170` |
| `OnMsg 0x48AB/170` | `sub_414170` | `SetEffect(2)` 淡出 BASE/BASE2/FACE/BAR（`sub_414090(this,0)`）→ `0x620947B0` 分支里 `sub_62092F60(btnmgr,0)` **KillFocus** → 回常态，随其它层一起淡出 |
| Esc | `sub_414260`（`flags & 1` 门槛）内 `sub_4055B0(2)` | 取消音（`PlaySysSE(2)` / `ses_0002.wav`），合成 `0x48AB/170` |
| 移出窗口 / 指针离开 | `CGMan::OnMouseMove` 未命中或 KillFocus | 回常态（同「未命中」） |

**为什么 `click` 加 `phase == Armed` 门槛**：`0x414170` 的 `0x48AB/170` 分支确实**没有**
`test al,1` 门槛（docs/108 §A3），但 `0x48AB` 是 `CGRatBtnMgr` 在解禁后提交出来的；
入场期管理器停用，根本没有消息可收。旧测 `clicking_close_during_entry_still_leaves`
只看了 OnMsg 分支就断言「入场也能点」，是漏了前半条链 —— 已按上述证据更正。

### 2.3 「按下态」：原版**没有**

* `OnLButtonDown`（`0x62093C50`）只写 `lbutton_captured`（bit1），不改任何按钮的显示对象；
* 四态贴图的优先级 `Blocked(%sb) > Locked(%sl) > Focus(%sf) > Normal`（docs/97 §1.3(3)），
  其中 `%sb` 是**被禁用**（`block`），不是「按下」；`%sl` 是 `Locked`。
* 容器里也没有 `psbtn00l/b`（§2.1），`RatButtonManager::visual_for` 无图可切。
* ⇒ 本次**不造**「按下高亮/下沉」贴图；按下时外观维持 `%sf`（若指针仍在按钮上）或常态。
  这是忠实还原，不是漏做。

---

## 3. 我方改法（逐处）

> 行号是本文写就时（2026-12-19 00:3x）的；工作区有多代理并行改动，以函数名为准。

### 3.1 `apps/desktop/src/adv_driver.rs`（驱动：请求序号）

* `AdvState` 新字段（随 `#[derive(Default)]` 从 0 起、随 `Clone` 进快照）：
  * `chapter_title_seq: u64`（L677）——每次取到 `\Chapter` +1（wrapping）；
  * `param_win_seq: u64`（L695）——每次取到 `\ParamWin` +1。
    二者是「请求序号」，`param_win: bool` / `chapter_title: Option<u32>` 保持粘性语义
    （这个节点发过什么），**是否还有未消费的新请求**看序号。
* `Action::Chapter`（L~3533-3539）：删掉 `if chapter_step == Idle { … } else { advance }`。
  每次都：`chapter_step = Shown`、`chapter_title = Some(n)`、`chapter_title_seq += 1`、
  `text_clear_seq += 1`、`side_effects += 1`。注释里写明 `0x427694` 的清零证据与
  docs/108 更正。
* `Action::ParamWin`（L~3570-3576）：同上，每次 `param_win = true`、`param_win_seq += 1`、
  `text_clear_seq += 1`、`chapter_step = Shown`、`side_effects += 1`。
* `rewind_to` 原有的 `chapter_step = ChapterStep::Idle`（L2420）保留：回跳后重新取到
  `\Chapter`/`\ParamWin` 时 handler 会像首次一样发请求。`state` 整份覆盖为快照
  （含 `param_win`/`param_win_seq`/`chapter_title_seq`/`text_clear_seq`/`scene_chg_seq`）。
* `reset_adv_node_state`（L4185 一带 `chapter_step = Idle`）不变。

**旧测试按原版更正**（原断言编码了错误前提，已在注释里说明并给出机器码依据）：

| 旧名 | 新名 | 新断言 |
|---|---|---|
| `second_chapter_does_not_overwrite_the_first` | `second_chapter_is_a_fresh_request_and_sets_the_new_chapter` | `chapter_title == Some(9)`、`chapter_title_seq == 2`、`text_clear_seq == 2`、`Shown` |
| `second_paramwin_does_not_reissue_the_request` | `second_paramwin_is_a_fresh_request` | `param_win_seq == 2`、`text_clear_seq == 2`、`Shown` |
| `paramwin_after_chapter_does_not_reissue` | `paramwin_after_chapter_is_a_fresh_request` | `param_win == true`、`param_win_seq == 1`、`text_clear_seq == 2`、`chapter_title_seq == 1` |

### 3.2 `apps/desktop/src/modes/adv/mod.rs`（场景：序号游标 + 回跳对齐 + 输入）

* 字段（`AdvScene`）：
  * `param_win_started_seq: u64`（L1556，原 `param_win_started: bool`）——已起过窗的请求序号；
  * `chapter_card_started_seq: u64`（L1606，原 `chapter_card_started: bool`）——已起过卡的请求序号；
  * 构造（L~2617-2619）都从 0 起。
* `chapter_card_should_start()`（L3578）：
  `st.chapter_title.is_some() && st.chapter_title_seq != self.chapter_card_started_seq`。
* `param_win_should_start()`（L3663）：
  `st.param_win && st.param_win_seq != self.param_win_started_seq`。
* `tick`：
  * L4290：`self.chapter_card_started_seq = self.driver.state().chapter_title_seq;` 然后 `start_chapter_card()`；
  * L4314：`self.param_win_started_seq = self.driver.state().param_win_seq;` 然后 `start_param_win()`。
  （原来是在这里 `= true`。）
* `reset_presentation_for_new_adv_node`（L~3777-3778）：两个游标归 0（新节点 `AdvState` 也全 0）。
* `apply_rewind`（在 `self.resume_after_skip = false;` 之后、`println!("  [Backlog] 已回跳…")` 之前，L~6462-6492）：
  ```rust
  {
      let st = self.driver.state();
      self.param_win_started_seq = st.param_win_seq;        // 游标 = 快照那一刻已消费到的序号
      self.chapter_card_started_seq = st.chapter_title_seq;
      self.seen_text_clear_seq = st.text_clear_seq;          // 清锁存 / 换场的消费序号同样拨回
      self.seen_scene_chg_seq = st.scene_chg_seq;
  }
  if let Some(win) = self.param_win.take() { self.param_win_gc.push(win); }   // 防御性：在屏旧窗进 gc
  if let Some(card) = self.chapter_card.take() { self.chapter_card_gc.push(card); }
  ```
  * 为什么不是「一律清 0」：快照若在 `\ParamWin` **之后**（`state.param_win == true`、
    序号已 = 1），清 0 会把粘性请求当成新请求而**凭空弹窗**；设成快照序号才是正确语义。
  * 快照在 `\ParamWin` **之前**（序号 0）：游标 = 0；重放到 `\ParamWin` 时驱动把序号加到 1
    ⇒ `1 != 0` ⇒ 起窗。
  * `param_win_gc` 的释放走既有 `release_gpu` / `sprites()`，没有新分配路径。
* `handle()` 的 param_win 分支（L4936-4997）：
  * `InputEvent::Cancel`（L4938）：`win.press_escape()` 返回 true（= Armed 且开始退场）→
    `sfx.play_cancel()`（原版 `sub_4055B0(2)`）；
  * `InputEvent::Click { x, y }`（L4950）：`win.click(x, y)` 提交 → 查
    `notify_flags(170)` 经 `rt_rat_scene::click_sound_index` == `SYS_SE_CONFIRM` →
    `sfx.play_confirm()`（原版 `0x484A(1,1)`）；
  * **新增 `InputEvent::PointerMove { x, y }`（L4970）**：`win.pointer_move(x, y)` 返回
    `FocusChange`；`change.should_play_hover() && change.entered()` 的按钮
    `notify_flags & NOTIFY_HOVER_SOUND != 0` → `sfx.play_hover()`。与 eyecatch 分支同形。
  * **新增 `InputEvent::PointerLeave`（L4988）**：`win.pointer_leave()` → `KillFocus`。
  * 其余臂（`SkipHeld`、`_`）不变；`handle()` 开头的 `self.mouse_pos` 更新照旧。
  * ★ 新增的 `InputEvent::*` 行号：`adv/mod.rs:4970`（PointerMove）、`adv/mod.rs:4988`（PointerLeave）。
    `tests/input_audit.rs` 未改，重跑仍 11/11 绿。

### 3.3 `apps/desktop/src/modes/adv/param_win.rs`（ParamWindow 的 hover/点击门禁）

* `click()`（L799）：`if self.phase != Phase::Armed { return false; }`（原 `matches!(Leaving|Finished)`）；
  命中仍走 `scenes[0].click_button_at(x,y) == Some(BUTTON_CLOSE)` → `begin_leave()`（既有逻辑）。
* 新增 `pointer_move(&mut self, x, y) -> FocusChange`（L825）：
  `phase == Armed` 才调 `scenes[0].hover_button_at(x, y)`（`RatScene` 既有方法，
  `plan_frame_dual_with_prm` + `RatButtonManager::on_mouse_move_reported`，
  与 `click_button_at`/绘制同一份命中几何）；否则 `FocusChange::None`。
* 新增 `pointer_leave(&mut self)`（L836）：`scenes[0].clear_button_focus()`。
* 新增 `#[cfg(test)] focused_button()`（L842）、`button_notify_flags(id)`（L849）。
* `#[cfg(test)] attach_gpu_free_base_for_test(&mut self, assets)`（L991）：
  测试里给一个已 `new` 的参数窗挂上真 `psscr00.rat` 的无 GPU `RatScene`
  （与生产 `ensure_loaded → scene_from_rat` 同一数据链：`collect_textures` +
  贴图头 w/h/priority 的 `TextureTable` + `collect_prms` + `scene_like_gpu_without_upload`
  + `attach_real_button_variants_for_test`）。
* **复用了既有行为**（未改 `rat_layer.rs`）：`RatScene::sprites()` 已经按
  `buttons.visual_for(id)` 切变体（`psbtn00 → psbtn00f`，`scaled_variant_size` +
  `variant_origin_offset`）；`RatScene::start_fade_out()`（`SetEffect(2)`）已经 `clear_focus()`；
  `restart_effect()` 也一样。所以退场一开始焦点就清、回常态淡出。
* 测试：
  * 旧 `clicking_close_during_entry_still_leaves` → 改名
    `clicking_close_during_entry_is_ignored_until_armed`（L1212）：入场期 `win.click` 返回
    false、phase 仍 Entering、Esc 也无效；`advance_until_armed` 后同一点 `win.click` 返回 true → Leaving。
  * 新 `real_close_button_hover_shows_psbtn00f_and_leave_restores_normal`（L1315）：
    真 `psscr00` 静帧 Armed（中心 (321,436)）→ `PointerMove` → `FocusChange::Entered(170)`、
    `focused_button == Some(170)`、`sprites()` 含 `psbtn00f.t32` 的 id（140×38）、
    不含常态；同一位置再 hover 不重复报告；移到空白/`PointerLeave` → 焦点 None、回常态。
    常态 id 由「被 `%sf` 替换掉的那一张 quad」动态得出（**不依赖 sprite 排序位置**：
    并行改动后 `sprites().last()` 已不是 psbtn00）。断言悬停只替换恰好一张 quad。
  * 新 `close_button_hover_is_ignored_entering_and_cleared_while_leaving`（L1378）：
    入场期 hover → None、无焦点、不出现 `%sf`、click 不提交；Armed 后 hover → 焦点；
    点击 → Leaving 瞬间 `focused_button == None`、sprite 回常态、淡出期 hover/click 无效；
    Finished 后无 sprite、hover/click 无效。
  * `button_notify_flags(170) == 0x3000` 也被断言（悬停音 + 点击音）。

---

## 4. 新增回归测试（`modes::adv::param_win_overlay_tests`）

辅助：`attach_real_base`（L19880）、`row_of_page`（L19889）、`tick_until_window_gone`（L19899）、
`pump_until_window(scene, want_seq)`（L19914，只走玩家路径：`tick(16ms)` + `InputEvent::Confirm`，
不直接 `scene.advance()`，否则会绕过 `param_win_should_start` 起窗）。

1. **`second_paramwin_in_the_same_node_reopens_the_window_and_script_resumes`**（L19948）
   合成脚本 `@1(P0) → \ParamWin → @1(L1) → \ParamWin → @1(L2)`，真 `Assets`：
   第一扇窗走生产 `start_param_win`（真 `param.tbl`），挂真 `psscr00` 无 GPU BASE →
   `run_until_armed` → `handle(PointerMove{321,436})` ⇒ 焦点 170 → `handle(Click)` ⇒ Leaving →
   tick 到出栈 ⇒ 脚本恢复，`lines == ["L1"]`；再 `pump_until_window(2)` ⇒
   `driver.state().param_win_seq == 2`、`text_clear_seq == 2`、`param_win.is_some()`、
   `param_win_started_seq == 2`；第二扇窗 Armed 后 `handle(Cancel)` 退场 → `lines == ["L2"]`。
2. **`rewind_to_before_paramwin_reopens_on_replay_and_after_does_not`**（L20052）
   脚本 `@1(BEFORE) → \ParamWin → @1(AFTER) → \ParamWin → @1(AFTER2)`：
   * BEFORE 页快照 `param_win == false, seq == 0`；进第一扇窗并用按钮关掉 → `AFTER` 页
     （`param_win == true, seq == 1`）；
   * `apply_rewind(before_row)`（从 AFTER 页回跳到 BEFORE 页）：`param_win.is_none()`、
     游标 == 0、`state.param_win == false`、`seq == 0`、`lines == BEFORE`、`text_latched == true`、
     `seen_text_clear_seq == state.text_clear_seq`、`seen_scene_chg_seq == state.scene_chg_seq`；
   * 重放到 `\ParamWin`：**窗重新出现**（`pump_until_window(1)`），`seq == 1`、游标 == 1；
     关掉 → `AFTER` 页；该页快照 `param_win == true, seq == 1`；
   * 继续到第二个 `\ParamWin`（seq 2）→ Esc 关掉 → `AFTER2` 页；
   * `apply_rewind(after_row)`（回跳到 `\ParamWin` **之后**的 `AFTER` 页）：游标 == 1、
     `state.param_win == true`；tick 60 帧 **不弹窗**、`lines == AFTER`、`text_latched == true`；
   * 从 `AFTER` 页继续：第二个 `\ParamWin` 仍能起（`pump_until_window(2)`，游标 == 2）。

---

## 5. 测试 / 变异证据（本轮实际跑过）

| 命令 / 过滤 | 结果 | 日志 |
|---|---|---|
| `cargo check -p desktop --bin desktop --tests --offline` | EXIT 0 | `_tmp/fix-paramwin-rewind-close/check1.log` |
| `cargo test -p desktop --bin desktop --offline param_win` | **38 passed; 0 failed**（1535 filtered） | `_tmp/fix-paramwin-rewind-close/test-pw3.log` |
| `cargo test -p desktop --bin desktop --offline`（全量） | **1526 passed; 0 failed; 9 ignored; 92.49s** | `_tmp/fix-paramwin-rewind-close/test-full1.log` |
| `cargo test -p desktop --test input_audit --offline` | 11 passed; 0 failed | `_tmp/fix-paramwin-rewind-close/test-input-audit.log` |
| `cargo test -p desktop --test behavior_evidence --offline` | 21 passed; 0 failed | `_tmp/fix-paramwin-rewind-close/test-behavior-evidence.log` |
| `cargo test -p desktop --test no_hardcoded_resources --offline` | 7 passed; **1 failed**（见下） | `_tmp/fix-paramwin-rewind-close/test-no-hardcoded.log` |

* `no_hardcoded_resources::no_unapproved_resource_literals` 红：报 74 处**未登记**资源字面量，
  分布在 `audio/sys_sfx.rs`、`modes/map/*`、`modes/title/*`、`router/request.rs` 等
  **并行改动/既有基线**；与 my 新代码无关（日志里 `param_win.rs` 无资源字面量项；
  `modes/adv/mod.rs` 仅两处既有的 10089 `"{w}.scn"`、10128 `"0000.scn"`）。未改 audit 白名单，仅报告 lead。
* 全量日志 `test-full1.log` 之后仅又给 `focused_button` 加了 `#[cfg(test)]`（消 dead_code warning），
  不再影响逻辑；`cargo check --tests` 已再次通过（见最终汇报）。

### 5.1 变异（逐条改 → 跑定向 → 还原；还原后 SHA-256 与改前逐字节相同）

文件 SHA-256 前 16 位（变异前 = 还原后）：`adv_driver.rs F3FB74F5B4FF042D`、
`mod.rs 8908796BC03BEB5E`、`param_win.rs 1E76D03E451E300D`。

| 变异 | 内容 | 应红 / 实测红 |
|---|---|---|
| M1 | `adv_driver.rs` 注释掉 `param_win_seq += 1` | 驱动 `second_paramwin_is_a_fresh_request`、`paramwin_after_chapter_is_a_fresh_request` + 两条 e2e 全部红（**4 failed**）；`mut-M1.log` |
| M2 | `param_win_should_start()` 改回旧一次性语义 `self.param_win_started_seq == 0 && st.param_win` | `second_paramwin_in_the_same_node…`、`rewind_to_before_paramwin…` 红（`param_win_overlay_tests` 6 passed / **2 failed**）；`mut-M2.log` |
| M3 | `apply_rewind` 注释掉 `self.param_win_started_seq = st.param_win_seq;` | `rewind_to_before_paramwin…` 红（「游标拨回快照时的请求序号（0）」left: 1）；`mut-M3.log` |
| M4 | `ParamWindow::pointer_move` 开头直接 `return FocusChange::None;` | `real_close_button_hover_shows_psbtn00f…`、`close_button_hover_is_ignored_entering…` 红（`param_win::tests` 28 passed / **2 failed**）；`mut-M4.log` |

---

## 6. 未做 / 需真机（有窗口 + GPU）复核

1. **未启动游戏**（任务铁律），所以本轮的绘制只在无 GPU 句柄的 `RatScene` 上验证
   （假 `TextureId`，真几何/priority/变体表）。**真窗**上请复核：
   * `9997.scn` 选「再让我看一遍吧」→ 同节点第二次进参数窗（现在应能进，且关得掉）；
   * 回跳：在 `\ParamWin` 之后的页打开 Backlog → 回跳到 `\ParamWin` 之前 → 继续读 →
     参数窗应再次出现；回跳到 `\ParamWin` 之后的页不应凭空弹窗；
   * 鼠标移到 / 移开「关闭」按钮：应看到蓝色渐变 → 粉红/金边高亮（`psbtn00f.t32`）
     → 回蓝；入场淡入中与退场淡出中不应亮；按住左键不产生额外贴图（原版无按下态）；
   * 悬停音（`ses_0001.wav`）、点击确认音（`ses_0003.wav`）、Esc 取消音（`ses_0002.wav`）——
     本轮补了 `sys_sfx` 调用，但无音频设备/真窗可听；需真机确认音量/时机；
   * 静止指针不自动亮（解禁不重测鼠标）：进窗后要**动一下鼠标**才出现焦点高亮（原版如此）。
2. `0224.scn` 教程整段没有在本轮自动化里跑；只确认了它 `IDS0212` 的 `\ParamWin` 行与
   「全文没有 `\Chapter`」。
3. 「卡死」一词：代码层面旧实现不会死循环 —— 旧缺陷的实际表现是**静默吞掉参数窗请求**
   （脚本照常往下走、模式不再出现）；若回跳再点 `\ParamWin` 后仍有整机卡住，需要真机
   日志另查（ADV 主状态 `adv+0x130` 是否停在 10/11、场景栈栈顶是谁）。本轮修的是
   「不再进入/重开」与「重入后的续播」。
4. 本轮**未改** `rat_layer.rs` / `rt-rat-scene`（复用已有 `hover_button_at`、`clear_button_focus`、
   `visual_for`、`scaled_variant_size`、`variant_origin_offset`、`click_sound_index`）。
5. 未改 `docs/108` 正文（只在本文记录更正）；`docs/108` 里「一次性」的表述以 docs/168 为准。

---

## 7. 改动文件（`git status -s` 只列本轮相关）

```text
 M apps/desktop/src/adv_driver.rs
 M apps/desktop/src/modes/adv/mod.rs
 M apps/desktop/src/modes/adv/param_win.rs
?? docs/168-ParamWin回跳重入与关闭按钮焦点态.md
```

工作区同一时间还有其它代理的改动（`auto_layer.rs` / `bg.rs` / `menu.rs` / `page_cursor.rs` /
`place.rs` / `rat_layer.rs` / `rewind_dialog.rs` / `map/*` / `title/*` / `rt-gfx/*` / `tex_cache.rs` /
`docs/161..167` 等），**都不是本轮的**；本轮只在上述 3 个 `.rs` 里做最小 hunk（每处 edit 前重读）。
所有 `.rs` 保持 LF。
