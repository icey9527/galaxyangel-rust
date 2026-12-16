# 128 — 快进下的界面 rat 动画 / 影片指针隐藏 / Backlog 与 `.rat` 层序

- 日期：2026-12-17
- 任务：`p13-fast-forward` / `p13-movie-cursor` / `p13-backlog-rat`
- 写入范围：`apps/desktop/src/modes/adv/{mod.rs, rat_layer.rs, menu.rs}`（章节卡/eyecatch/参数窗/贴图回收的接线在 `adv/mod.rs`）、本文件、旧文档**文末追加**注记 `docs/33`。
- 铁律遵守：未启动任何游戏进程（`GA_chs.exe` / `GA_chs_window.exe` / `desktop.exe` 一次都没运行）；未 commit / push / checkout / stash / add；未改 `title/`；未改 `behavior_evidence.rs`。
- 基线：HEAD `6585f1c`，`cargo test -p desktop --bin desktop` 1318 passed / 7 ignored；`behavior_evidence` 21 passed。

---

## 0. 结论摘要

| # | 用户反馈 | 原版结论（证据） | 我方改动 |
|---|---|---|---|
| ① | 快进时界面上的 rat 动画/转场不跟着快进 | **ADV 的 `\RatShow` `.rat` 对象原版不随 Ctrl 加速**（ADV Update `0x423550` 传 `dt*1000` 无 ×10；`CGRatObj::Update`/`CGMan::UpdateObjects` 不轮询 Ctrl）。原版 Ctrl 真正 ×10 / 跳过的界面层是：eyecatch `0x40DFF0`、菜单/GameOver `0x4127F0`、参数窗 `0x413630`、存读档 `0x414A70` 等；章节卡 `0x40C2A0` 是直接 `SetEffect(2)` 淡出。我方 eyecatch/章节卡/参数窗**已有**对应接线；**唯一缺口是菜单 `.rat` 没吃 ×10**（`Menu::tick` 无 Ctrl 入参），且菜单开着时 `SkipHeld` 不记账 | `menu.rs`：`Menu::tick(dt, ctrl_held)` Ctrl → dt×10（`0x4127F0`）；`adv/mod.rs`：`handle()` 在分派到各层**之前**无条件记账 `SkipHeld(held)`，`tick()` 把 `self.skip_held` 传给 `menu.tick`。**没有**给 `RatLayer::tick` 加 ×10（加 = 与机器码相反） |
| ① 回收 | 「快进时一些回收问题」 | 找到的是**句柄泄漏**，不是 double free：`tick()` 没有 `Renderer` 时直接把 `RatScene` 丢掉（`slot.scene = None` / `load_into` 覆盖 / `chapter_card = None`），其 `TextureId` 永不 `free_texture`；`release_gpu` 对 rat 层按「当前帧可见四边形」释放，会漏掉不可见对象的贴图。快速 Ctrl 滚过大量 `\RatShow`/`\RatClear` 时泄漏最明显 | `RatLayer` 新增 `gc: Vec<RatScene>` + `flush_gc(renderer)` + `drain_textures()`；`tick()` 的 `Show(0)` 进 gc、`load_into` 替换旧场景时当场 `free_texture`；`sprites()` 入口先 `flush_gc`；`release_gpu` 改按 `RatScene::ids` 释放。章节卡播完进 `chapter_card_gc`，在 `sprites()`/`release_gpu` 释放。**未发现双重 free**（`Renderer::free_texture` 幂等，见 §1.5） |
| ② | 放影片时鼠标不该显示 | type 9 影片 director 构造 `sub_412E30` 结束调 `CD3DCursor::Show(0)`（`GA_chs_window.c:14726-14728`），析构 `sub_412F00` 才 `Show(1)`（`:14747-14751`） | `AdvScene::sprites()` 末尾的统一 `push_cursor` 改为受 `cursor_shown_in_frame(self.movie.is_some())` 门控（影片在屏 → 不 push 任何指针精灵）。`PointerMove` 仍更新 `mouse_pos`；影片结束 `retire_movie` 后指针按最新鼠标位置恢复。其它界面（标题、eyecatch、章节卡、参数窗、菜单）全 exe 无 `CD3DCursor::Show(0)`，保持现状 |
| ③ | Backlog 打开时屏上的 `.rat`（蓝色 Briefing 面板）盖住 Backlog 窗口 | 原版 `.rat`、UI 窗口、按钮在**同一个 `CGMan` 红黑树**里按 `obj+0x0C`（= `.rat` 头 `+0x10` = T32 头 `+0x08`）全局升序。`BS_WIN`=6400、`TELOP_WIN`=6400、文字=61440；实测 372/382 条 `ADV_RAT` 在 4369..6166 ⇒ **应在 BS_WIN/文字之下、A 组按钮(4384..4386)之上**。我方旧 `build_sprites` 在 `sprites.extend(ui)`（全部窗口+按钮+▼）之后才 push `BelowText` 档 ⇒ 5201..6166 的 `.rat` 覆盖 `BS_WIN`/文字 | `rat_layer.rs` 新增 `sprites_in_priority_range(lo, hi)`；`adv/mod.rs` 把 UI 窗口按 T32 头 priority 分三段（`window_priority_band`），按钮/Auto 层按 priority 分两次 push（`push_buttons(lo, hi)` / `push_auto_layer(lo, hi)`），让 `.rat` 以 7 个 priority 区间插进对应 UI 段之间（详见 §3） |

---

## 1. ① 快进 / Ctrl / 回车 的原版证据

### 1.1 `Ctrl` 在哪些对象上是 ×10、哪些是直接跳到结束

全 exe Ctrl 轮询点见 `docs/31` §1.2（`GA_chs_window.c` 中 `GetAsyncKeyState(17)` 共 13 处，行号以伪 C 为准）：

| 函数 | 伪 C 行 | 语义 | 证据 |
|---|---:|---|---|
| `sub_40AAA0` | 8041-8042 | `v3 = dt*1000; if Ctrl v3 *= 10; UpdateObjects` —— 某个导演的整棵树 ×10 | `GA_chs_window.c:8032-8062` |
| `sub_40C2A0`（章节卡 `[3] Update`） | 9644-9660 | Ctrl 且 `flags&1` → `flags|=2` → `CGMan::SetEffect(obj,2,0,0,0)`（**跳到退场**）；`UpdateObjects` 仍是 `dt*1000` 不乘 10 | `GA_chs_window.c:9637-9661`；docs/105 |
| `sub_40DFF0`（eyecatch `[3] Update`） | 11270-11274 | Ctrl → `v8 *= 10` → `UpdateObjects(cman, v8)`（**只改 dt**） | `GA_chs_window.c:11269-11274`；docs/107、126 |
| `sub_4127F0`（MENU / GAMEOVER 共用 `[3] Update`） | 14376-14381 | `v3 = dt*1000; if (GetAsyncKeyState(17)&0x8001) v3 *= 10; CGMan::UpdateObjects(v4, v3)` | `GA_chs_window.c:14369-14384`；docs/95:116、docs/98:243 |
| `sub_413630`（参数窗 `[3] Update`） | 15129-15134 | `!(flags&1)`（入场段）且 Ctrl → `v3 *= 10`；入场后不再加速 | `GA_chs_window.c:15124-15137`；docs/108 |
| `sub_414A70`（Save/Load） | 16319 | `this[7]&8 == 0` 且 Ctrl → ×10 | `GA_chs_window.c:16319`；docs/52 |
| `sub_41F5E0`（`\Wait`） | 24639 | Ctrl → 返回 2（立即完成等待） | docs/08:144、docs/10:481 |
| `sub_41F740`（文本显示） | 24736 | Ctrl → 逐字延时 = 0 | docs/31:204-212 |
| `sub_421D00`（自动播页等待闸门） | 26206 | Ctrl 时忽略 `GetTickCount() < deadline` | `GA_chs_window.c:26204-26209` |
| `sub_424970`（ADV state 5） | 28391 | Ctrl → `sub_4266C0`（收起当前行）+ `sub_424F40(this,0)`（**直接推进一屏**） | `GA_chs_window.c:28391..`；docs/31:214-223 |
| `sub_427660` / `sub_427AA0` / `sub_427B70` | 30409 / 30480 / 30654 | 指令驱动/切场计时/选单入场的 Ctrl 提前完成（`sub_427B70` 与 auto 同条件） | docs/31:225-233 |

**没有一处在 `sub_423550`（ADV 场景 `[3] Update`）里给 `CGMan::UpdateObjects` 乘 10：**

```c
// GA_chs_window.c:27214-27335  sub_423550(this, float a2)
switch (*(_DWORD *)(this + 304)) {           // adv+0x130 状态
  case 5:  v4 = sub_424970(this); ...        // 只有 state 5 的处理器里轮询 Ctrl（28391）
  ...
  default: LABEL_10:
    result = CGMan::UpdateObjects(*(CGMan **)(this + 36), (__int64)(a2 * 1000.0));  // :27325 ★ 无 ×10
}
```

`CGRatObj::Update`（`Iks2DGrp.c:18881-19106`，`sub_62094A10`）整个函数只吃入参 `a2`（delta ms），**没有任何 `GetAsyncKeyState` / Ctrl 判定**；`Iks2DGrp.c` 全文只有一处 `GetKeyState(16)`（Shift，行 18042），**没有 Ctrl**。`CGMan::UpdateObjects`（`0x620886F0`，`Iks2DGrp.c:7148-7178`）把 delta 原样交给 `sub_6208BD10(obj, delta)`，也不乘系数。

`\RatShow(槽,1,RAT号)` 的路径（`sub_429F20`，`GA_chs_window.c:32002-32075`）：

```c
if (*(_DWORD *)(this + 536)) {                 // 参数1 = 标志 != 0
    sub_423FF0((_DWORD *)this, 18);            // 状态 18 = 脚本挂起等 rat 到点
    *(_BYTE *)(this + 62052) = 1;              // 0xF264 全局 anim flag
    *(_DWORD *)(16*v4 + this + 61804) = 1;     // 槽 ceiling = 1
}
...
CGMan::OpenGObj(*(CGMan **)(this + 36), v14, 1);   // :32065 ★ 挂在 ADV 自己的 CGMan
```

`\RatShow`/`\RatClear` 的等待是 **状态 18**。`sub_423550` 的 switch 里没有 case 18 → 落 `default` → `CGMan::UpdateObjects(cman, a2*1000)`（`:27325`）。`CGRatObj::Update` 走到 `fade_in` 发 `PostMessageA(hWnd, 0x4845, ...)`（`Iks2DGrp.c:19065/19097`）→ ADV `sub_423850` 的 `a2 == 18501` 分支调 `sub_42A250`（`GA_chs_window.c:27392-27395`）→ `counter` 走到 `ceiling` 才 `sub_423FD0` 解除挂起（`:32153-32169`）。**这条链上没有任何 Ctrl 分支。**

### 1.2 结论：`\RatShow` 的 `.rat` 动画 **不** 随 Ctrl ×10

- 原版按住 Ctrl 时，`\RatShow`/`\RatClear` 的 `.rat` 对象仍按 `a2*1000` 的真实毫秒在 `CGRatObj::Update` 里走 `fade_in`/`fade_out`（`RatScene::advance` 的现行实现）。
- 所以 **`RatLayer::tick(ms)` 的 `ms` 不乘 10、也不直接跳到 ceiling**。本轮没有给 `RatLayer` 加任何 skip 缩放；加了反而与机器码相反。
- 玩家在原版看到的「Ctrl 过掉界面 rat 动画」是那些**各自 Update 里轮询 Ctrl 的场景**（eyecatch/菜单/参数窗/章节卡…，§1.1 表），不是 ADV 的 `\RatShow` 叠加层。
- 我方**已核对**的接线（本轮开始时已存在或已补）：
  - eyecatch：`adv/mod.rs:3760 eye.set_skip_held(self.skip_held); eye.tick(ms)`，`eyecatch_scene.rs:329-333` `delta_ms.saturating_mul(10)`；
  - 章节卡：`adv/mod.rs:3796 card.set_skip_held(self.skip_held)`，`chapter_card.rs:284` `if self.exit_requested || self.skip_held { begin_leave(); }`（只在 Holding 段 = 原版 `flags&1` 之后，等价 `0x40C2A0` 的 `flags & 1` 门）；入场段不加速，与机器码一致；
  - 参数窗：`adv/mod.rs:3820 win.tick(ms, self.skip_held)`，`param_win.rs:356-357` 只在 `Entering` 且 Ctrl 时 ×10；
  - `\gFade`/`\gFlash`/`SceneChg` 淡变：`adv/mod.rs:3937`（tick）与 `:7222` 附近（build_sprites）`effects.set_time_scale_clamp(self.skip_held || skip_transitions)`；
  - 影片：`set_ctrl_held` 只记账、不改时间轴（`movie_scene.rs:142-148`；docs/110:131-133、docs/113:185）—— 与 type 9 `0x4132C0` 只认 Esc 一致。
- **本轮补上的缺口：菜单 `.rat`（`pqscr00.rat`）**。`MenuScene::advance` 原来只有 `dt`，`AdvScene::tick` 调 `self.menu.tick(dt)`，没有 Ctrl ⇒ Esc 打开菜单后按住 Ctrl，原版 `0x4127F0` 会把入场/退场 `.rat` 按 ×10 推进，我方按正常速度。改法与证据：
  - `menu.rs:850-864`：`Menu::tick(&mut self, dt: f32, ctrl_held: bool)`，`let dt = if ctrl_held { dt * 10.0 } else { dt };`。`MenuScene::advance` 的 `MAX_STEPS_PER_TICK = 3`（`menu.rs:269`）与原版 `CGRatObj::Update` 单次最多 3 tick 一致（`Iks2DGrp.c:18971-18975` `if (v9 >= 3) { v42=3; v9=3; }`）。
  - `adv/mod.rs:3836-3845`：`if self.menu.is_open() { self.menu.tick(dt, self.skip_held); ... }`。
  - **SkipHeld 记账**：旧实现只在各子层分支的 `InputEvent::SkipHeld` 臂里写 `self.skip_held`；菜单开着时 `handle` 把事件交给 `menu.handle()`（不认 `SkipHeld`）⇒ 菜单的 Ctrl 永远收不到。现在 `adv/mod.rs:4169-4175` 在 `handle()` 最前（PointerMove/leave 之后、menu/eyecatch/movie 分支之前）无条件 `if let InputEvent::SkipHeld(held) = event { self.skip_held = held; self.driver.set_skip_held(held); }`；各分支里的同名赋值保留（幂等）。松开 Ctrl 也同理复位，菜单关闭后不会残留旧状态。

### 1.3 回车（Confirm）

- 原版 Confirm（`Enter`/左键的同一语义）主要做「推进对话 / 确认选项 / 确认按钮」，**不是加速键**：`sub_424970` 的非 Ctrl 路径只看有无输入事件；`0x40DFF0` eyecatch 的 `OnKeyDown`（`0x412700`）是空桩，Confirm 不推进过场；type 9 影片 `OnKeyDown 0x413400` 只认 Esc(27)；参数窗只认 Esc/关闭按钮。
- 唯一的「Confirm 跳动画」是章节卡：`0x40C550` 的 Confirm 入口在 `flags & 1`（入场已完成）后 `flags |= 2` → 下一 tick `0x40C2A0` 调 `SetEffect(2)`（docs/105）。我方 `chapter_card.rs` 的 `request_exit` 只在 `Phase::Holding` 生效，等价。
- 结论：**回车不会、也不应该加速或跳过其它 `.rat`/转场动画**；用户反馈里「回车问题」在原版无对应机制。若实机仍看到回车导致动画异常，是另一类 bug，本轮未复现（见 §5 未做）。

### 1.4 仍然存在的已知差异（如实标注，本轮未改）

- 原版 `\RatShow(_,1,_)`/`\RatClear(_,1)` 后 ADV 是**状态 18（脚本挂起）**，等 `.rat` 走到 `fade_in`/`fade_out` 的 `0x4845` → `sub_42A250` 到 ceiling 才 `sub_423FD0` 恢复取指。我方 VM **不因 rat 挂起**：`adv/mod.rs:3882-3895` 的注释已写明「我们是照常等玩家回车」；`tick()` 的 `rat_layer.tick(ms)` 继续按真实毫秒推进。这是 `adv+0x130` 未建模的既有近似（docs/125 §二.4）。⇒ Ctrl 快进时我方文本可以越过正在播的 `.rat` 继续翻页（甚至提前发 `\RatClear`），而原版会在状态 18 停住直到动画自然到点。本轮不把它误改成「Ctrl ×10」；要真正对齐需在 VM/`advance()` 里按 `rat_layer.waiting()` 冻结取指并在到点时唤醒（超出本轮写作用域）。
- `.tan`（▼ 翻页光标 `pacsr.tan`、Auto `pabtn0Xl.tan`）换帧在 `CGTanObj` 的 Draw（`0x6209A290`）里按经过毫秒推进，不是 `CGMan::UpdateObjects`；原版 ADV 的帧间隔未乘 10，我方 `page_cursor.tick(ms, …)`/`auto_layer.tick(ms, …)` 保持原 ms。`docs/93` 承认「按钮 `.tan` 的时钟没有逆到」，本轮未动。
- 菜单正常退场自动关闭时 `MenuScene` 的贴图仍未释放（`Menu::tick` → `Menu::close()` 直接 `scene = None`，见 §1.5「未修」）。

### 1.5 「回收问题」的检查结果

**查到的真实问题（已修）**：

1. **`RatLayer` 槽替换/淡出丢弃句柄**（`rat_layer.rs`）
   - `RatLayer::tick` 在 `.rat` 走到 `fade_out`（`Show(0)`）时旧代码 `slot.scene = None;` —— `RatScene` 的 `ids: Vec<Option<TextureId>>` 随之 drop，`Renderer::free_texture` 从未被调；
   - `load_into`（`\RatShow` 复用同一槽/替换）旧代码 `self.slots[idx].scene = None;` 同样直接丢弃；原版 `sub_429F20` 在 `OpenGObj` 前 `CGMan::CloseGObj(old)`（`GA_chs_window.c:32050` 附近的 CloseGObj 分支）会释放旧对象；
   - 后果：每换一批 `\RatShow` 漏一批贴图；按住 Ctrl 快速滚过 614 条 `\RatShow`/613 条 `\RatClear` 时成批泄漏。
   - 修：`RatLayer` 增加 `gc: Vec<RatScene>`（`rat_layer.rs:1171`）；`tick` 的 hidden 分支改为把 `slot.scene.take()` 推入 `gc`（`:1685`）；`load_into` 先 `self.slots[idx].scene.take()` 再 `drain_textures()` + `renderer.free_texture`（`:1411`）；新增 `flush_gc(renderer)`（`:1697`）由 `AdvScene::sprites()`（`adv/mod.rs:6998`）每帧清；新增 `drain_textures()`（`:1711`）给 `release_gpu`（`adv/mod.rs:8940`）。
2. **`release_gpu` 按可见四边形释放**（`adv/mod.rs` 旧 8782-8786）
   - 旧：`for (_, tier_sprites) in self.rat_layer.sprites_by_tier() { for s { free_texture(s.texture) } }` —— 只释放「这一帧 `sprites()` 产出的四边形」用到的贴图。`.rat` 里当前帧 alpha=0/stretch=0 的对象、隐藏的对象对应贴图全部漏；同一张贴图被多个对象引用时同一 id 被 free 多次。
   - 修：`self.rat_layer.drain_textures()` 按 `RatScene::ids`（每个贴图名一个句柄）交出（槽 + gc），每个 id 恰一次（`:8940`）。
3. **章节卡播完丢弃贴图**（`adv/mod.rs` 旧 `self.chapter_card = None;`）
   - `tick()` 里卡片 `is_finished()` 后直接置 `None`：`ChapterCard.scene` 的 `RatScene` 被 drop，句柄丢失。原版章节卡析构 `0x40C220` 把 vtable 换回基类并 `vtable[1](cgman,1)` 销毁自己的 CGMan，GObj/贴图随 `Release` 释放（`chapter_card.rs:79`）。
   - 修：新增 `chapter_card_gc: Vec<ChapterCard>`（`adv/mod.rs:1533/2533`），`tick()` 里 `take()` 后 `push` 进 gc（`:3806-3808`）；`sprites()` 入口（`:7000`）与 `release_gpu`（`:8957`）`drain_textures()` 释放。

**未发现的问题**：

- **没有发现双重 free**：`Renderer::free_texture` 是幂等实现（`crates/rt-gfx/src/renderer.rs:811-825`：`slot.take()` 为 `Some` 才回收槽位；重复 id 第二次是 no-op）。`release_gpu` 是窗口关闭/切标题时的一次性全量释放，同一批内没有新的 `upload`，不会出现「旧 id 被重复释放时槽位已被复用」的窗口；`sprites()` 的 gc 释放发生在任何 `upload` 之前、且每个 `RatScene` 内部按贴图名去重。
- `eyecatch_gc` / `movie_gc` / `param_win_gc` 的顺序：`tick` 里只 `retire_*` 把完成对象挪入对应 gc（不 free），`sprites()` 入口先 drain gc 再 loading，`release_gpu` 也 drain 在屏 + gc；本轮未改其顺序，未发现重复释放或漏放。
- `skip_held` 的复位：松开 Ctrl 的早退路径现在在 `handle()` 最前统一处理（§1.2），各子层分支的 `SkipHeld(false)` 不再依赖事件是否到达那一层。

**发现但本轮未修（留给后续）**：

- `Menu::tick` 退场完成时调 `Menu::close()`（`menu.rs:862`），`Menu::close()` 直接 `self.scene = None`（`:704-711`），`MenuScene` 的 `ids`+`variant_ids` 贴图句柄丢失；`Esc` 的直接关闭（`handle` 里 `self.close()`）同样。`close_with_renderer` 已存在但全仓无调用（`menu.rs:718`，`#[allow(dead_code)]`）。修复需把 `Renderer` 或 gc 队列引到关闭路径，不在本轮三项反馈的证据链上，如实列出。
- `rewind_dialog` 为移植自带功能（原版无），其 `release_gpu` 按自身设计做，不在本轮对照范围。

---

## 2. ② 影片播放时鼠标指针隐藏

### 2.1 原版证据

- type 9 影片 director 构造函数 `sub_412E30`（`GA_chs_window.c:14709-14730`）结尾：
  ```c
  v4 = CD3DCursor::CD3DCursor((CD3DCursor *)&a2);
  CD3DCursor::Show(v4, 0);                       // :14727 ★ 隐藏
  CD3DCursor::~CD3DCursor((CD3DCursor *)&a2);
  ```
- 析构 `sub_412F00`（`:14734-14768`）：
  ```c
  CD3DCursor::Show(v2, 1);                       // :14749 ★ 恢复显示
  ```
- 即：**整个影片 director 对象存活期间指针都是隐藏的**（从 ctor 到 dtor），不是只在播放中某一帧。
- 全 exe `CD3DCursor::Show` 只有：`14727`（movie ctor，Show(0)）、`14749`（movie dtor，Show(1)）、`19263`（`sub_418630` 通用封装，被 `43177` 与 title `18470` 用）、`21170`（title update `0x41A970` 分支 Show(0)）、`21207/21221`（title，Show(0)/Show(1)）。`eyecatch 0x40DFF0`、章节卡 `0x40C2A0`、参数窗 `0x413630`、菜单 `0x4127F0` 的伪 C 里**没有** `CD3DCursor::Show` 调用 ⇒ 它们不隐藏指针，本轮也不动。
- 标题影片已有 `title/mod.rs pump_phase` 的 `if !state.movie_active() { push_cursor(...) }`（docs/113），保持现状。

### 2.2 我方改动

- `adv/mod.rs` 新增纯函数 `cursor_shown_in_frame(movie_active: bool) -> bool { !movie_active }`（`:2432`）。
- `AdvScene::sprites()` 末尾：
  ```rust
  if cursor_shown_in_frame(self.movie.is_some()) {
      self.push_cursor(&mut sprites, renderer);
  }
  ```
  （`:7047` 附近）。影片在屏时 `sprites()` 只返回影片帧（movie 分支在 `build_sprites` 之前），**不 push 自绘指针**。
- `handle()` 里 `PointerMove` 在分支之前更新 `mouse_pos`（既有），不受门控影响；影片结束 `retire_movie()` 后下一帧 `sprites()` 即按最新鼠标位置恢复指针 —— 移动鼠标不会绕过门控把指针带回来。
- 未改 `push_cursor` 本身，也未改 title / eyecatch / 章节卡 / 参数窗 / 菜单的指针行为。

### 2.3 测试

- `modes::adv::priority_layer_order_tests::cursor_is_suppressed_only_while_a_movie_is_on_screen`：`cursor_shown_in_frame(true)==false`、`false==true`；源码层面 `sprites()` 的 `push_cursor` 唯一调用点被 `if cursor_shown_in_frame(self.movie.is_some()) {` 门控，movie 分支自身不含 `self.push_cursor(`。
- 原有的 `movie_wiring_layer_order_and_gates_are_pinned` 保留「movie 分支在 build_sprites 之前、『指针仍在最后压顶』」，更新了「统一 push_cursor」那条断言为「受门控的 push_cursor」（旧断言表达的是 bug 行为）。

---

## 3. ③ Backlog 与 `.rat` 层序

### 3.1 根因

`AdvScene::build_sprites` 旧顺序（`adv/mod.rs` 旧 7141-7419）：

```text
push_background      (BG priority 0)
push_rat_tier(BelowPortrait)       // <1280
push_portraits
push_rat_tier(AbovePortrait)       // 1280..=4352
if ui_visible {
    layout.sprites()（全部可见窗口 + BS_WIN…）           // 含 BS_WIN=6400
    push_miniface / push_place (4368)
    push_buttons (A 4384..4386 + B/C 6416..6418) / auto / page cursor (6416)
}
push_rat_tier(AboveUi)             // 4353..=4368
push_rat_tier(BelowText)           // ★ 4369..=61439 ← 全部压在窗口、按钮、▼ 之后
push_choice (4368..4370)
push_backlog_highlight_bars
text layer (61440)
push_above_text_layers (AboveText + overlay 0xFFFF + menu + rewind)
```

`.rat` 是 `.rat` 头 `+0x10` 的 priority（模块文档实测 16 档：1046 ×10、4352 ×4、**4369 ×22**、5201 ×23、5217 ×5、5377 ×40、5382 ×55、5409 ×121、5425、5457、5505、5633、5649、6150 ×5、6161 ×3、6166 ×5；`rat_layer.rs:2170-2187`）。`BelowText` 这一段实际上同时包含 4369（应在 A 组按钮/TIME_WIN 之前）到 6166（应在 BS_WIN 6400 之下）——**一个插入点无法满足**。旧实现把它放在**所有** UI 之后，于是 5201..6166 的 `.rat` 盖住 `BS_WIN`(6400)、`TELOP_WIN`(6400)、B/C 组按钮(6416..6418)、▼(6416) —— 与 priority 顺序相反。

Backlog 打开时 `build_sprites` 的可视窗口是：`PLACE_WIN/FACE_WIN/TALK_WIN/TIME_WIN/SEL_WIN1/2/TELOP_WIN` 全 `false`，只有 `BS_WIN=true`（`set_visible("BS_WIN", true)`，`adv/mod.rs:7339`；`sub_425BA0` 里 `ShowAll(0)` 后切到 C 组，docs/125 §一/§二）；`ui_visible` 仍为 true，所以屏上仍有 `BS_WIN`(6400) + C 组按钮(6416/6418) + 文字画布(61440)。旧顺序下 `BelowText` 的 `.rat` 在 BS_WIN 与文字画布之间 ⇒ 面板盖窗口底；文字画布（整张 640×480 RGBA，透明底）画在最上，所以用户看到「文字还在面板之上或混在一起」。

### 3.2 「Briefing」是哪个资源 / 哪一档 priority

- 截图中的蓝色「Briefing」面板（Cruiser / Destroyer / Angel Wing / AREA: CRIOM 雷达图）对应 `ADV_RAT` 的 **`pbs11_*` 组**（`pbs` = briefing 画面组；组号 01..11 → `pbwinNN.t32`，docs/84 §4.3 `pbs11_01 → pbwin20.t32 + pbp401i.t32`）。
- 实测的 4 层同时显示样本 `hash 0x3683BA0D`（docs/48d:110-112；docs/48efg:335）：
  `\RatShow(0,1,1100)` / `\RatShow(1,0,1101)` / `\RatShow(2,0,1102)` / `\RatShow(3,1,1103)`
  → **`pbs11_01.rat` priority 5201、`pbs11_02.rat` 5377、`pbs11_03.rat` 5409、`pbs11_04.rat` 5382**（`ADV_RAT[1100..=1103]` 实测：`rat_layer.rs:2110-2113`；priority/frame/fade_out/对象数表 `rat_layer.rs:2265-2268`：`pbs11_01` frame=74 fade_out=28 15 objects、`pbs11_02` 35/19 1、`pbs11_03` 110/102 48、`pbs11_04` 35/19 10）。
- 这 4 档全部在 **4369..6166（旧 `BelowText` 档）**，在原版全局 priority 里**低于** `BS_WIN` 6400 与文字 0xF000=61440 ⇒ Backlog 打开时 `BS_WIN` 与文字必须盖住它。
- 说明：截图本身无文件名标注，我无法在不运行游戏的前提下逐像素确证截图就是 `pbs11_*`（内网截图 642×519）。「`pbs11_*` 是最可能来源」的判据是：① 它是我方 `ADV_RAT` 中唯一实测 4 层同时显示、含窗口+图标/雷达式多层叠加的样本；② priority 5201..5409 正落在「旧实现压在 BS_WIN(6400) 之上」的区间；③ 组名 `pbwinNN` 与 Briefing 面板相符。即便截图是别的 `pbs*`/`pbs01_21`（`pbwin06.t32`，priority 5409 → 同样在旧 `BelowText` 档；`rat_layer.rs:2900`），根因与修法相同。
- `sub_425BA0`（进 Backlog）对 `.rat` 对象**没有**改 priority/关闭它们的动作（`GA_chs_window.c:28368` 附近只做状态/输入切换与 `0x401C80 Deactivate`），所以不是靠 Backlog 特判，而是全局 priority 排序本来就该让 `BS_WIN` 压住它们。

### 3.3 原版 priority 全表（本轮排序依据）

| priority | 对象 | 来源 |
|---:|---|---|
| 0 | 背景（未显式 SetPriority） | docs/33 §2.4 |
| 1046 | `.rat`（10 条） | 模块文档实测 |
| 1280 / 4358 / 4362 / 4368+… | FACE 立绘 `base+{3,1,5}`（实测 base 1280 或 4368） | docs/33 §2.4、§6 |
| 4352 | `.rat` ×4；`FACE_WIN`、`ITEM_WIN` | `ui_layout.rs:88-96` 实测 T32 头 |
| 4353..4368 | `.rat` 空档（实测 0 条，保留） | rat_layer 模块文档 |
| 4368 | `TALK_WIN`、`PLACE_WIN`、`SEL_WIN1/2`、小头像、名条；选择框 Window(4368) | `ui_layout.rs:88-96`；docs/33 §2.4 `0x1110`；choice.rs:768-774 |
| 4369 / 4370 | `.rat` ×22（4369）；选择框 Background(4369)/Highlight(4370) | 同上 |
| 4384 / 4386 | `TIME_WIN`(4384)；A 组按钮 normal 4384 / f 4386 | `ui_layout.rs:88-96`；`ui_buttons.rs:26-36` |
| 4385 | `SEMICOLON`；A 组 Auto `l` `.tan`（`pabtn03l`） | 同上；`ui_buttons.rs:102-103` |
| 5201..6166 | `.rat`（372 条实测全部在这段：5201/5217/5377/5382/5409/5425/5457/5505/5633/5649/6150/6161/6166） | rat_layer 模块文档 |
| 6400 | `BS_WIN`、`TELOP_WIN`（模态大窗） | `ui_layout.rs:88-96` |
| 6416 / 6418 | B/C 组按钮 normal/f；▼ 翻页光标 6416 | `ui_buttons.rs:26-36`；docs/57:730 |
| 6417 | B 组 Auto `l` `.tan`（`pabtn13l`） | `ui_buttons.rs:102-103` |
| 61440 = 0xF000 | 文字对象（含台词、选择项文字、Backlog 文字画布） | docs/37 §4.3（`CreateTextObj` 后 `SetPriority(0xF000)`，`0x422C88`） |
| 65535 = 0xFFFF | `\gFade`/`\gFlash`/`\gCut` 全屏遮罩 | docs/33 §2.4；adv/mod.rs `push_overlay` |
| （我方扩展）| 菜单（原版是独立场景，整体在 ADV 之上）、回跳确认框 `pdscr04.rat` 61697（原版无此功能，按我方既有约定压遮罩之上） | menu.rs、rewind_dialog.rs |

> ⚠ **更正旧文档**：`docs/33` §2.4 的「UI 窗口（`PLACE_WIN` 等） priority = 0xF000 @ `0x422C8E` …」是误读——那几个地址是 `CreateTextObj` 之后的**文字对象**（`asc_4E31F8 = " "` 占位），不是窗口（`GA_chs_window.c:30739-30747`；`docs/37` §4.3 已写对）。已在 docs/33 **文末追加**更正注记（不改正文行号）。因此「普通 ADV 时 `TALK_WIN` 窗口高于 priority 5201 的 rat」是**不成立**的（4368 < 5201）：TALK_WIN 在 5201 的 `.rat` 之下；**高于 5201 `.rat` 的是文字(61440)、BS_WIN/TELOP_WIN(6400)、B/C 组按钮(6416..6418)、▼(6416)**。Task 书括号里那句是基于旧 docs/33 的误读，本轮以 T32 头实测值为准。

### 3.4 改法（`adv/mod.rs` / `rat_layer.rs`）

1. `rat_layer.rs` 新增 `RatLayer::sprites_in_priority_range(lo, hi) -> Vec<SpriteDraw>`（`:1764`）：只取 `scene.priority()` 落在闭区间内的槽；7 个区间恰好覆盖 `0..=u32::MAX`，每个场景输出一次。`Tier`/`sprites_by_tier()` 原样保留（旧测试仍用），不再被 `build_sprites` 调用。
2. `adv/mod.rs` 新增 `window_priority_band(priority) -> u8`（`:2415`）：`<=4368` 低段（4352/4368 窗口）、`4369..=4386` 中段（4384/4385 窗口）、`>=4387` 高段（6400）。`build_sprites` 把 `layout.sprites()` 与 `layout.windows.iter().filter(|w| w.visible)` 按顺序 zip，用每个窗口 T32 头的 `rect.priority` 分装到 `win_low` / `win_mid` / `win_high`，在对应位置 `extend`。
3. `push_buttons(sprites, renderer, lo, hi)`（`:8195`）按 `ButtonSprite.priority`（T32 头）过滤后上传/push；`push_auto_layer(sprites, renderer, lo, hi)`（`:8311`）按组 priority（A=4385、B=6417，`pabtn03l/pabtn13l`）过滤。
4. `push_choice` 从「全部 UI 与 `.rat` 之后」挪到低段 UI 之后、`4369..=4383` `.rat` 之前（`SEL_WIN 4368 / SEL_BAR1 4369 / SEL_BAR2 4370`）；隐藏条件仍 `!in_backlog`（外层 `if self.ui_visible` 内）。
5. 新的 `build_sprites` 顺序（对应代码行 `adv/mod.rs:7273-7486`）：

```text
push_background
push_rat_priority_range(0, 1279)             // 立绘之下
push_portraits
push_rat_priority_range(1280, 4352)          // 立绘之上
if ui_visible {
    sprites.extend(win_low)                  // 4352/4368 窗口 (ITEM/FACE/TALK/PLACE/SEL)
    push_rat_priority_range(4353, 4368)      // AboveUi（空档）
    push_miniface / push_place               // 4368
    push_choice                              // 4368..4370（!in_backlog）
    push_rat_priority_range(4369, 4383)      // 4369 ×22
    sprites.extend(win_mid)                  // TIME_WIN 4384, SEMICOLON 4385
    push_buttons(0, 4386) / push_auto_layer(0, 4386)      // A 组 4384..4386 / 4385
    push_rat_priority_range(4384, 6399)      // ★ 52201..6166 的 Briefing 面板等 372 条
    sprites.extend(win_high)                 // ★ BS_WIN / TELOP_WIN 6400
    push_buttons(4387, u32::MAX) / push_auto_layer(4387, u32::MAX)  // B/C 6416..6418 / 6417
    push_page_cursor                         // ▼ 6416
    push_rat_priority_range(6400, 61439)     // 空档（实测没有）
} else {
    push_rat_priority_range(4353, 61439)
}
push_backlog_highlight_bars                  // 我方扩展：红底在 BS_WIN/C 按钮之上、文字之下
match text_layer_action()                    // 文字画布 0xF000
push_above_text_layers {
    push_rat_priority_range(61440, u32::MAX) // AboveText（空档）
    push_overlay (0xFFFF) → menu → rewind_dialog
}
```

   - 同一 priority 的先后（如 4368 的 TALK_WIN 与 4368 的 `.rat`/小头像；4369 的 `.rat` 与 SEL_BAR1；6400 的 `BS_WIN` 与 6400 的 `.rat`）原版由 `obj+0x2C`（普通对象恒 0）→ 堆地址决定，不可复现（`docs/37` §4.2）；我方按固定顺序，不引入不稳定。
   - 保持不变的既有约定：`\gFade` 遮罩仍 0xFFFF 最顶（在 AboveText `.rat` 之后）；menu 与 rewind dialog 在 `push_above_text_layers` 内、仍压在遮罩之上（`build_sprites_appends_dialog_sprites_after_the_text_layer` 护栏保留）；章节卡与参数窗仍由 `sprites()` 在 `build_sprites` 之后、指针之前 push；影片在屏仍整段替换。
   - Backlog 特判**没有**加：修的是全局 priority 分段；`in_backlog` 只走既有的可见窗口/C 组按钮路径，`BS_WIN`(6400) 自然排在 `4384..=6399` 的 `.rat` 之后。
   - UI 关着（空格）时：`win_*`/按钮/选项框/▼ 全不画，把 `4353..=61439` 两档合并为一段；`\gFade` 遮罩照旧（`push_overlay`，既有的 early-return 路径未改）。

---

## 4. 测试 / 变异 / 输出

### 4.1 新增与改写的测试

| 测试 | 文件 | 钉住什么 |
|---|---|---|
| `rat_layer::tests::priority_range_selects_exactly_the_scenes_in_that_range` | rat_layer.rs:3143 | 5 个代表档（1046/4352/5201/6400/61440）的合成场景按 7 段取，各段只取到自己 priority 的场景、合起来恰好不重不漏；5201 在 0..=6399 内、6400 的 `.rat` 在 61440 文字之前 |
| `rat_layer::tests::retired_or_replaced_scenes_hand_their_texture_ids_to_gc` | rat_layer.rs:3195 | 淡出到 `Show(0)` 的场景离开槽后进 gc；`drain_textures()` 交出全部句柄（含在屏槽），每 id 恰一次，gc 清空 |
| `priority_layer_order_tests::window_priority_bands_match_measured_header_values` | mod.rs:21069 | 4352/4368→低段、4384/4385→中段、6400→高段 |
| `priority_layer_order_tests::rat_priority_bands_are_interleaved_with_ui_in_priority_order` | mod.rs | `build_sprites` 源码顺序：`win_low → rat 4353..4368 → choice → rat 4369..4383 → win_mid → A 组按钮 → rat 4384..6399 → win_high → B/C 按钮/auto/▼ → rat 6400..61439 → 高亮条 → 文字分派`；`push_rat_tier` 已从该函数移除 |
| `priority_layer_order_tests::cursor_is_suppressed_only_while_a_movie_is_on_screen` | mod.rs | `cursor_shown_in_frame(true)==false` / `false==true`；`sprites()` 唯一 `push_cursor` 调用被影片门控、movie 分支不自 push |
| `priority_layer_order_tests::adv_tick_passes_ctrl_state_to_the_menu` | mod.rs | `if self.menu.is_open()` 后 `self.menu.tick(dt, self.skip_held);` |
| `priority_layer_order_tests::skip_held_is_recorded_even_while_the_menu_is_open` | mod.rs | 真实场景：菜单开着时 `SkipHeld(true)` 使 `scene.skip_held==true`、`pages_shown` 不变、菜单仍开；`SkipHeld(false)` 复位且 `driver.skip_held()==false` |
| `priority_layer_order_tests::finished_chapter_card_goes_to_gc_instead_of_being_dropped` | mod.rs | 生产源码无 `self.chapter_card = None;`；`chapter_card_gc.push(finished)`；`sprites()` 入口在该分支之前回收 gc |
| `menu::tests::ctrl_held_speeds_up_menu_enter_and_exit_animation_x10` | menu.rs:2134 | 合成菜单 16 ms：不按 Ctrl 入场 tick=1；Ctrl tick=3（×10 后被 CGRatObj 的单次上限 3 钳住）；退场 11→12 vs 11→14；Ctrl 下 t=21 一帧到 23 关闭、不按还开着 |

改写的旧测试（不删断言，按新语义更新）：
- `movie_wiring_layer_order_and_gates_are_pinned`（mod.rs 约 19430-19448）：原断言「movie 分支之后必须走统一的 push_cursor」表达的正是被修掉的 bug 行为；改为「movie 分支之后走受 `if cursor_shown_in_frame(self.movie.is_some())` 门控的 push_cursor」。
- `backlog_red_bar_sprite_is_pushed_below_the_text_layer`（mod.rs 约 16256）：原来找 `sprites.extend(ui);`（该变量已被 `win_low/mid/high` 分装替代），改为找 `sprites.extend(win_high);`（BS_WIN 的 push 点）并保留「红底在 BS_WIN 之后、文字分派之前」两条断言。
- `menu_phase_enter_exit_and_click_gating` 两处 `menu.tick(0.05)` → `menu.tick(0.05, false)`（签名变化，断言语义不变）。
- 新增/改写的测试里 `rat_layer.rs` 两个 `RatLayer { slots, anim_flag, table }` 字面量补 `gc: Vec::new()`。

### 4.2 运行结果（2026-12-17）

- `cargo test -p desktop --bin desktop`：**1329 passed; 0 failed; 7 ignored**（基线 1318 + 新增 11 = 1329）。日志 `_tmp/fix-adv-skip-cursor-rat-order/full_test.log`。
- `cargo test -p desktop --bin desktop rat_layer`：40 passed / 0 failed。
- `cargo test -p desktop --bin desktop priority_layer_order_tests`：6 passed / 0 failed。
- `cargo test -p desktop --bin desktop ctrl_held_speeds_up_menu`：1 passed / 0 failed。
- `cargo test -p desktop --test behavior_evidence`（**只跑不改**）：**21 passed; 0 failed**；没有报行为位置漂移 / 扫描 missing。日志 `_tmp/fix-adv-skip-cursor-rat-order/behavior.log`。
- 既有豁免灯 `no_unapproved_resource_literals` 状态未变（本轮未新增/删除资源字面量；新测试用 `"pkbase00.tbm"` 与既有 `synthetic_rat` 同款合成名，`pbs11_*` 名只写在注释里，未出现在断言字面量）。

### 4.3 变异验证（逐个改动→红→还原；备份在 `_tmp/fix-adv-skip-cursor-rat-order/`）

| 变异 | 目标 | 结果 |
|---|---|---|
| **M1** `menu.rs` 删 Ctrl 缩放：`let dt = if ctrl_held { dt * 10.0 } else { dt };` → `let dt = dt; let _ = ctrl_held;` | `ctrl_held_speeds_up_menu_enter_and_exit_animation_x10` | **红**：`left: 1 right: 3`（Ctrl 16 ms → 仍 1 tick）→ 还原后绿 |
| **M2** `adv/mod.rs` `if cursor_shown_in_frame(self.movie.is_some()) {` → `if true {`（= 恢复旧行为：影片在屏仍 push_cursor） | `cursor_is_suppressed_only_while_a_movie_is_on_screen` | **红**：`sprites 末尾的 push_cursor 必须被影片门控` → 还原后绿 |
| **M3** `adv/mod.rs` 把 `sprites.extend(win_high);` 挪到 `push_rat_priority_range(4384, 6399, …)` 之前（= 恢复旧「rat 在 BS_WIN 之上」顺序） | `rat_priority_bands_are_interleaved_with_ui_in_priority_order` | **红**：`★ 4384..=6399 的 rat … 必须在高段窗口 BS_WIN/TELOP_WIN(6400) 之前` → 还原后绿 |

> 关于任务书写的「rat Ctrl 缩放删掉→红」：**本轮没有给 `\RatShow` 的 `RatLayer::tick` 加 ×10**（§1.1/§1.2 的机器码证据：ADV Update + `CGRatObj::Update` + `CGMan::UpdateObjects` 均无 Ctrl 缩放）。因此不存在可删的「rat Ctrl 缩放」；与 Ctrl 缩放最接近的界面 `.rat` 是菜单 `.rat`，M1 已证明其缩放被测试钉住。若硬加 `RatLayer` ×10 会与机器码相反，属于把用户猜测当证据，本轮不做。

### 4.4 还原核对

- 变异后均从 `_tmp/fix-adv-skip-cursor-rat-order/{menu.rs.bak, mod.rs.bak}` 原样拷回；最终全量 1329/0/7 与 behavior 21/21 就是还原后的代码跑出的结果。
- 备份文件在 `_tmp/` 下，不进交付。

---

## 5. `git status -s`（本轮结束时）

```text
 M apps/desktop/src/modes/adv/menu.rs
 M apps/desktop/src/modes/adv/mod.rs
 M apps/desktop/src/modes/adv/rat_layer.rs
 M docs/33-背景与立绘.md                     （仅文末追加 9 行注记）
?? docs/128-快进跳过动画-影片指针-Backlog与rat层序.md
```

（并行 title 代理的文件 `apps/desktop/src/modes/title/load.rs`、`.../title/tests.rs` 及其 `_tmp_fix_title_*` 文件也在工作区，**不是本轮改动**；本轮未碰 `title/`、未碰 `behavior_evidence.rs`、未 commit/push/checkout/stash/add。）

---

## 6. 未做 / 未确认清单

1. **未做真机截图验收**：铁律禁止启动任何游戏进程（`GA_chs*.exe` / `desktop.exe` 都没跑）；`GA_SHOT_DIR` 实机画面对照（Backlog 打开后 Briefing 层不再盖 BS_WIN、影片时无指针、菜单 Ctrl 快进）留给 lead 在可运行窗口的环境补做。本轮全部是无 GPU 的生产判据 + 源码结构护栏测试。
2. **未改 ADV 的 rat 状态 18 挂起**（§1.4）：原版 `\RatShow(_,1,_)`/`\RatClear(_,1)` 期间脚本冻结到 `.rat` 到点，我方 VM 不冻结。这是 docs/125 已登记的既有近似；修正需要 VM/`advance()` 的「按 `waiting()` 停取指 + 到点唤醒」。因此「快进时 rat 动画与文本的相对节奏」仍非 1:1（原版：动画自然到点后才继续；我方：文本先翻、rat 继续按真实速度播）。
3. **未给 `RatLayer::tick` 加 Ctrl ×10**：证据相反，故意不加；`docs/128` 与 `rat_layer.rs` 模块文档已写明。
4. **未修 `Menu::close()` 的贴图泄漏**（§1.5 末尾）：每次菜单关闭丢 `MenuScene.ids`/`variant_ids`；`close_with_renderer` 存在但无调用。不在本轮三项反馈的证据链上，未动以免扩大写面。
5. **未对 `TALK_WIN` 4368 与 5201 `.rat` 的实际像素遮挡做对照验收**：按 T32 头与全局树推导，普通 ADV 里 5201..6166 的 `.rat` 在 `TALK_WIN`(4368) 之上、文字(61440) 之下；如果实机看到 `\RatShow` 与对话窗的相对关系与原版不同，先核对对应 `.rat` 头里的 priority（`tools/probe_rat.py --name <file>`）。
6. **未逐项核实 `docs/33` 之外是否还有旧文档写「UI=0xF000」**：`docs/09:189` 的「priority 不能用于排序」是旧说法（`docs/37` §4.4 末尾已澄清）；本轮只给直接误导层序的 `docs/33` §2.4 追加了更正注记，其它文档未动。
7. **Briefing 截图 → 资源名是强推断**（§3.2）：`pbs11_01..04.rat`（priority 5201/5377/5409/5382）；没有截图/资源名的机器可读对应关系，无法 100% 确证。无论截图是哪张 `ADV_RAT`，只要 priority ∈ 4369..6166，本次的分段排序都把它放到 `BS_WIN`/文字之下。
8. **`Confirm`（回车）相关**：原版全量 Ctrl 清点 + 各 director 的按键入口里没有「Confirm 加速/跳过 `.rat`/转场」的机制（§1.3）；本轮未复现「回车导致的回收问题」。若用户有具体复现步骤（哪个场景、按了哪些键），需另行取证。
9. **`title/`、Album、Config、SaveLoad 等其它场景的 Ctrl 行为**不在本轮写范围（另一代理并行改 title）；§1.1 表仅作证据清点。
