# 115 · 游戏内 SAVELOAD 叠层「只显示背景按钮、闪一下」——入场帧定格对齐标题路径

> ⚠ **2026-12-16 20:55 已推翻（见 [docs/117](117-SAVELOAD入场动画还原与全界面转场审计.md)）**：
> 本文「把叠层定格到静止帧」的修复方向是**错的**。用户 20:22 反馈：入场动画是进入 SAVELOAD
> 模式的**固定动画**，标题入口与 ESC 菜单入口应该一样、都该播。本文引用的 `windowed_title`
> 只是 `--debug title` 截图预览（默认 `play=false`），不是真实标题入口（`windowed_game` 用
> `play=true`）。`5ab4cc9` 的 title 改动已全部还原，下面保留为历史记录，**不要再按本文定格叠层**。

日期：2026-12-16　任务：`p7-overlay-saveload`（timeline tree `tree-847974de4435f352`）
范围：`apps/desktop/src/modes/title/{mod.rs,state.rs,tests.rs}`

## 0. 维护者原话

> 「游戏的一些模式没做好，就是**转场存档界面**，现在**只显示了背景按钮，什么都没了，而且一闪而过**了」
> （2026-12-16 02:00 实测 `target/release/desktop.exe`，当时在 ADV 里、刚播完 `\movie(1)` 之后）

没有拿到那次的完整 stdout（只到 `[输入] Click`），以下全部是**代码 + 真实数据**的复现。

## 1. 登录路径（现状代码，行号按 f615851+本轮改动前）

```
ADV: Esc → pause menu (pqscr00.rat)
  Click 92「存档」 → Menu::confirm() → MenuEvent::Chosen(Save)
  → AdvScene::menu_request = SceneRequest::plain(SceneKind::Save)
外壳 `windowed_game`（title/mod.rs）:
  GamePhase::Adv → session.take_scene_request()（顺带 menu.close()）
  → PhaseTransition::OpenAdvOverlay { request }
  → router::resolve(Save) = SaveLoad.tbl:TEX32:SAVE = pfscr10.rat
  → load_scene(pfscr10.rat, renderer)
  → SceneState::new(loaded, None, true)      // ★ tick=0, playing=true, play_anims=true
  → set_overlay_mode(true)
  → Save: set_save_snapshot(adv.snapshot_progress(now))
  → enter_submode()                          // 扫 11 槽 + sync_button_states
  → started = now; prepare_gpu(renderer)     // refresh_slot_text: revealed = tick>=rest → false
  → sync_cursor_scene; compose_overlay_sprites; push_cursor; anim.set(true)
  → slot = GamePhase::Overlay { kind: SubScene, state, suspended_adv: Some(adv) }
```

`Load` 走同一条（`SaveLoad.tbl:TEX32:LOAD` = `pfscr00.rat`）。

## 2. 复现（无窗口，纯 `SceneState`，真实资源）

测试 `overlay_saveload_opens_complete_at_rest_and_does_not_exit_by_itself` 与
`overlay_saveload_cancel_returns_to_parent_after_fade_not_instantly` 的前半段
（见 `apps/desktop/src/modes/title/tests.rs` 末尾）走的就是上面这段初始化：

* `real_assets()` 可用时读真实 `pfscr10.rat` / `pfscr00.rat`；
* `enter_submode()` 用真实存档目录（`D:\ga\save`：11 槽非空）与临时目录各跑过；
* `build_slot_overlay()` 画出 11 行槽位文字（真实保存：286 个字形 / 32290 个不透明像素）。

**真实 `.rat` 头部**（`tools/probe_rat.py`）：`pfscr10.rat` / `pfscr00.rat`
`fps=60 frame=180 fade_in=17 fade_out=50`；`rest_tick_for` = `fade_in` = **17**。

**入场段逐 tick 的实际可见内容**（`state.sprites()`，`play=true`）：

| tick | 画面 |
|---|---|
| 0 | `pfeff00.PRM` diffuse `FF000000`（全黑遮罩，alpha 从 FF 降到 00 到 t=8） |
| 0..7 | 黑遮罩盖住一切（`solids=1`） |
| 8..17 | 遮罩透明：只剩 `pfbase`（背景）+ 11 个 `pffbt00..10`（槽位按钮）；`pfwin` 的 yaw 在 t=10 前为 -90（宽 0 不可见）、`pfttl1` alpha 0..16、`pfbtn01` alpha 0..16 —— **窗口框 / 标题 / 返回键都没有**；`SlotTextLayer.revealed == false`（`refresh_slot_text`：`ready = !play_anims \|\| tick >= rest_tick`，state.rs:1396-1402） |
| 17 | `playing=false`，tick 钳在 `rest_tick`；`advance_by` 的 slot_text 分支（state.rs:1834-1846）此时才把 `revealed=true`、`fade_secs=0.0`；**再 300ms** alpha 才从 0 淡到 255（`push_overlays` state.rs:2241-2248） |

⇒ tick 8..17 的入场帧 = 「只显示了背景按钮，什么都没了」。整段约 0.28s（+0.3s 文字淡入）。

**入场门禁**：tick < rest_tick 时 `click_button`（state.rs:3868）、`confirm`（:2640）、
`select`（:2300）、`pointer_move`（:2447）都直接返回；`request_cancel` 对 SAVELOAD 在
`play_anims && tick < rest_tick` 时也静默返回（:2526-2531）。所以这 0.28s 内玩家点什么都没反应。

### 对照：标题路径为什么没有这个现象

`windowed_title`（`--title` / `--scene`，也是维护者验收标题 5 按钮与 SAVELOAD 截图走的路）
默认 `play=false`（mod.rs:196-201）。

```
SceneState::new(loaded, None, false) → initial_tick(None,false,rest) = (rest, false)
play_anims = play && tick.is_none() = false
→ tick = rest_tick = 17（定格在静止帧）；playing=false
→ refresh_slot_text: ready = !play_anims = true；fade_secs = 0.3 ⇒ alpha 255
→ 第一帧就是：pfbase + pfwin + pfttl1 + pfbtn01 + 11 槽按钮 + 槽位文字（满 alpha）
```

标题菜单点「读档」时 `adopt_scene` 继承的是 `self.play_anims`（state.rs:3798-3799）——
`--title` 下它是 `false`，因此新场景也钉在静止帧。

### `overlay_mode` 与 `set_save_snapshot` 排查结论（已排除）

* `overlay_mode` 在 `state.rs` 只有 5 处：`new`、`set_overlay_mode`、`adopt_scene` 继承、
  以及 `apply_dialog_resolution` 里 DIALOG 的 Cancel / ExitGame / ReturnToTitle 三处
  （:2812/:2833/:2844）。SAVELOAD 的打开 / 绘制 / 文字层 / 取消路径**都不读**它。
* `set_save_snapshot` 只写 `pending_save_mark` + `pending_save_snapshot`（:3472-3475），
  仅 `perform_dialog_action(SaveSlot)` 写盘时读取；不影响槽列表 / 按钮态 / 文字层。
* `enter_submode` 的 SAVELOAD 分支（:904-925）按 `scene.name` 识别：`pfscr10.rat` → `Save`、
  `pfscr00.rat` → `Load`（`router::resolve` 返回的 `entry()` 就是这两个名字，与标题路径同一来源）。
  真实目录探针：`Save 模式扫描 11 个非空槽`、`Load 模式扫描 11 个非空槽`，无 warning。
* `compose_overlay_sprites(SubScene, _, over)` 原样返回 `over`（mod.rs:612-623）——不丢层；
  `Dialog` 才垫 ADV 底图。
* `take_overlay_exit()` 只在 `exit_requested` 为真时返回 `Some`（state.rs:3449-3455）；
  `exit_requested` 的写点只有 `request_exit_with_fade` / `request_new_game_with_fade` /
  `apply_pending` 的 `pending_exit` 收尾 / `close_config`（CONFIG 根场景）/ `request_cancel`
  根场景。SAVELOAD 打开后**没有任何自动写它**的路径：90 帧无输入 `take_overlay_exit()`
  恒为 `None`、`pending` 全空、tick 停在 17不越过。
  ⇒ **S2「自动一闪而过（叠层自己退出）」在状态层与 host 分支都复现不出来**；
  能复现的是 S1（入场前半段只有背景+按钮、什么都没有），叠加门禁吞输入，
  观感上就是「闪一下（黑遮罩 → 背景按钮 → 消失/没反应）」。

## 3. 根因

* **S1**：游戏内 SAVELOAD 叠层用 `SceneState::new(loaded, None, true)`（tick=0, 入场）
  打开（`title/mod.rs:904` 原行，`OpenAdvOverlay` 分支），而 `.rat` 的入场序列在
  tick 8..17 只画背景+槽位按钮（窗口框/标题/返回键还在 alpha 0 / yaw -90），
  槽位文字层 `revealed=false` 要等 tick>=rest_tick 再 300ms 淡入
  （`state.rs:1396-1402`, `1834-1846`, `2241-2248`）——与「只显示了背景按钮，什么都没了」逐项吻合。
  标题路径（`windowed_title` / `--title` 默认 `play=false`）不受影响是因为它在
  `initial_tick` 里直接钉在 `rest_tick`。
* **S2**：没有找到「叠层自己退出」的代码路径（见 §2 已排除）；能确认的是入场期
  （tick<rest_tick）`click_button`/`confirm`/`select`/`pointer_move`/`request_cancel`
  全部被入场门禁吞掉——玩家在这 0.28s 内的点击/回车/Esc 无反应。
  与 S1 同一根因（叠层进了入场段），不是 `take_overlay_exit` / `OverlayBackToAdv` 的误触发。

## 4. 修复（最小改动，只动 title 写作用域）

1. `state.rs` 新增 `SceneState::finish_saveload_entrance()`（放在 `set_overlay_exit_kind`
   之后）：`tick → rest_tick`、`playing=false`、`elapsed_secs` 锚到 `tick*ms_per_frame/1000`
   （让随后的 `begin_fade_out` 退场起点不再从 0 计），并把已上传的
   `slot_text` 置为 `revealed=true, fade_secs=0.3`（= alpha 255）。
   只改入场；`play_anims` 保持 `true`，退场 `SetEffect(2)` 到 `exit_fade_tick`（50）不变。
2. `mod.rs` 的 `PhaseTransition::OpenAdvOverlay`：在 `state.prepare_gpu(renderer)` 之后，
   对 `SceneKind::Load | SceneKind::Save` 调 `state.finish_saveload_entrance()`。
   只影响 Load/Save 叠层；Config / Dialog / Album 以及标题路径、`\Exit(4)`、标题影片不动。
3. `state.rs` 加两个 `#[cfg(test)]` 辅助：`slot_text_state_for_test()`、
   `install_slot_text_layer_for_test(texture)`（无 GPU 测试造不出 `Renderer::upload`，
   用与 `refresh_slot_text` 的 `None` 分支逐字相同的 (revealed, fade_secs) 形状挂层）。

效果：叠层第一帧 `sprites()` 的非加法图层与标题路径定格帧逐项相同（`pfwin` 596×438、
`pfttl1`、`pfbtn01`、11 个槽位按钮、背景）+ 槽位文字层 alpha 255；无入场门禁期
（tick 已 = rest_tick，点击/Esc 立刻生效）。

## 5. 新增测试（`apps/desktop/src/modes/title/tests.rs` 末尾）

| 测试 | 钉住的决策 |
|---|---|
| `overlay_saveload_opens_complete_at_rest_and_does_not_exit_by_itself` | 真实 `pfscr10/pfscr00` 叠层打开后 tick=rest=17；11 行槽位内容 + 文字层有字形；`install` 的入场起点层经 `finish_saveload_entrance` 变 (true,0.3)；`sprites()` 里文字层 alpha=255 且 (0,0)；非加法图层与 `SceneState::new(..., false)` 标题定格帧逐项相等（窗口框/标题/返回键/11 槽都在）；90 帧无输入 `take_overlay_exit()==None` 且 tick 不越过 17 |
| `overlay_saveload_cancel_returns_to_parent_after_fade_not_instantly` | 根叠层 Esc：`request_cancel()` 返回 None 但 `is_fading_out_to_exit()`、`waiting_for_exit_fade_for_test()` 为真、`exit_fade_tick_for_test()==50`；退场期间 `take_overlay_exit()==None`；步进到 tick=50 门禁关闭；同构合成场景立即路径 `take_overlay_exit()==Some(BackToParent)` 且一次性 |
| `open_adv_overlay_pins_saveload_to_rest_after_gpu_prepare` | 源码结构：`OpenAdvOverlay` 对 `router::SceneKind::Load \| Save` 在 `state.prepare_gpu(renderer)` **之后**调 `state.finish_saveload_entrance()`；函数体含 tick/playing/revealed/fade_secs 四项 |

## 6. 变异验证

变异（`state.rs` 的 `finish_saveload_entrance`）：删掉 `self.tick = self.rest_tick;` 并把
`layer.revealed = true; layer.fade_secs = 0.3;` 改回 `false / 0.0`：

```
overlay_saveload_cancel_returns_to_parent_after_fade_not_instantly ... FAILED
overlay_saveload_opens_complete_at_rest_and_does_not_exit_by_itself ... FAILED
  assertion failed: pfscr10.rat: 叠层打开后必须已在静止帧（否则就是入场段「只有背景按钮」）
open_adv_overlay_pins_saveload_to_rest_after_gpu_prepare ... FAILED
test result: FAILED. 0 passed; 2 failed  /  FAILED. 0 passed; 1 failed
```

还原后 3 条全绿。（另：把 `mod.rs` 的调用注释掉时，源码护栏因仍能匹配到注释里的
`state.finish_saveload_entrance()` 而未变红——测试匹配的是子串，已注意；真正的行为
由前两条状态测试钉住。）

## 7. 未做 / 已知边界

* 没开窗真机目视（铁律：不许启动游戏进程 / desktop.exe）。以上用真实 `.rat` + 真实
  存档目录的无窗口状态驱动代替；**GPU 侧的 `renderer.upload` 那一步未跑**（用
  `build_slot_overlay` 的软件画布 + 字形数 + 层状态同形代替）。
* 若维护者的「一闪而过」实际是**程序自己退回 ADV**（而非入场帧观感），本轮已排除的
  路径见 §2（`take_overlay_exit` 自动置位、`compose_overlay_sprites` 丢层、mode 识别、
  snapshot 影响）。仍缺的下一步：拿到那次运行的完整 stdout（`[叠层]`/`[SAVELOAD]`/`[菜单]`/
  `Esc →` 行）后，再按行对照 `OpenAdvOverlay` / `OverlayBackToAdv`。
* `\movie(1)` 之后 `movie_gc` 的贴图回收 / `free_slots` 复用：`adv.sprites(renderer)`
  在 SubScene 叠层期间**不被调用**（`adv_sprites` 只对 Dialog 取，`title/mod.rs:812-816`），
  `movie_gc` 要等 `OverlayBackToAdv` 后第一次 `adv.sprites` 才 drain；`free_texture`
  回收的槽位 id 与叠层新 `upload` 的 id 即使复用也无活引用——本轮未发现别名问题。
* `menu.close()`（`take_scene_request` 里）不释放 `MenuScene` 贴图（泄漏，非本症状）。
