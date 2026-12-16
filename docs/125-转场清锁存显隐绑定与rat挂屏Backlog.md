# 125 — 转场清锁存时的显隐绑定 与 RAT 挂屏时 Backlog 可开

- 日期：2026-12-17
- 反馈（维护者，2026-12-17 00:44，附 Backlog 截图）：
  > 「我发现显示状态没绑定好啊，你这个转场的时候，虽然这个文本框和文本都消失了，都隐藏了，是那个头像和三个按钮没有跟着隐藏，你没绑定好」
  > 「还有 rat 在屏幕上的时候没法调用出 backlog，这个不知道为什么是原版就这样的吗？我记得原版显示动画的时候不可以调用，但是，动画结束后，挂在屏幕上的时候应该是可以的吧，你检查一下」
- 改动文件：`apps/desktop/src/modes/adv/mod.rs`、`apps/desktop/src/modes/adv/rat_layer.rs`（+ 本文件 + `docs/93` 末尾更正注记）。
- 没有启动任何游戏进程；只跑离线单元测试。没有提交 / 还原 / checkout。

---

## 一、清锁存（`adv+0x25CD`，我方 `AdvScene::text_latched`）时谁必须跟着隐藏

### 1. 原版证据（全部对 `D:\ga\GA_chs.exe` 机器码 / `reverse/ida_pseudo/GA_chs_window.c` 核对）

#### `sub_425370` @ `0x425370`（`GA_chs_window.c:28640-28683`）

```c
*(_BYTE *)(this + 9677) = a2;          // 0x42537A，adv+0x25CD = 0x25CD = 9677 = 文本锁存
... 清 17 槽（0x2614）或 3 槽（0x2604）的文字 ...
sub_427480(this, 1u);                  // 0x425460，立刻重算一次所有窗口/按钮显隐
```

调用点（"清锁存"的入口）：

| 入口 | 机器码 / 伪 C | 说明 |
|---|---|---|
| `\Chapter(n)` | `sub_429070`（`0x429070`）：`sub_425370(this, 0); sub_423FF0(this, 11);`（`GA_chs_window.c:31302-31327`；汇编 `0x429099 push 0 / call 0x425370`） | 状态写 11；清锁存后 `sub_427480(1)` 同步藏窗 |
| `\ParamWin` | `sub_428FF0` 态 0：`0x429019 push 0; call 0x425370`（`GA_chs_window.c:31264-31288`） | 清锁存；状态写 10 |
| `\gFade(1,…)` | `0x427719 mov byte [ebp+0x25cd], 0` | 只清锁存（对应我方 `sync_text_clear_latch`） |
| `\SceneChg` 换景 | `sub_424070` 第 4 步 `0x42433C call sub_425370`，`0x424353` 换图 | 淡出到黑时清（我方 `sync_scene_swap`） |

#### `sub_427480` @ `0x427480`（`GA_chs_window.c:30197-30338`）

这是「所有东西的显隐唯一出口」之一。逐对象读出来：

| 伪 C 位置 | 对象 | 显隐判据 |
|---|---|---|
| `:30224-30230` | `this+61564`（BG） | 无条件 `Show(v4, a2)` |
| `:30236-30240` | `v22 = *(DWORD*)(this+61772)`，若 `*(BYTE*)(this+61768)==0` 则 `v22=0` | `61772 = adv+0xF14C`（脚本 UI 允许，我方 `ui_visible` 语义的脚本侧）；`61768 = adv+0xF148`（玩家 UI 开关） |
| `:30241-30254` | `this+61684` 起 **两组各 3 个**对象（按 `*(DWORD*)(this+61596)` 选当前组） | 当前组 `Show(…, a2)`，另一组 `Show(…, 0)`。**不经过锁存位** ⇒ 立绘/人脸不随 `\Chapter` 隐藏（本次**未改** `push_portraits`） |
| `:30255-30270` | `this+61572` 起 2 个对象 = **`PLACE_WIN`**（`:26938-26939` `OpenGObj("PLACE_WIN")`）与 **`PLACE` 名条图**（`sub_424070` 里 `CopyGObj` 写入 `+61576`，`:27943-27967`） | `v22 == 1 ? a2 : 0`。**不看 `[adv+0x25CD]`** ⇒ 锁存清 0 时名条框/名字图**仍然显示** |
| `:30271` | `result = sub_42B210(a2)` | 所有按钮栏（含 ▼ 光标、Auto 层、C 组、选项栏）。公式见 `docs/93` §4.2：非 Choice(6)/Backlog(0x10) 时 `show = visible_ui && [adv+0x25CD] != 0` ⇒ 锁存 0 ⇒ 整栏 `ShowAll(0)` |
| `:30272-30336` | 仅当 `*(DWORD*)(this+304) != 16`（非 Backlog）：`v23 = a2 ? *(BYTE*)(this+9677) : 0`；若 `*(BYTE*)(this+9676) != 0`（`adv+0x25CC` = 普通对白 `@1(`）⇒ show **7 对象组** `9716..9740`（`v22 ? v23 : 0`），18 对象组 `9744..9812` 全 0；否则（旁白 `@0(`）⇒ 7 对象组全 0，18 对象组 `v22 ? v23 : 0` | **文本框、小头像、文字**都在这里被锁存位控制 |

**`this+9716` 起 7 个对象是什么**（从 `sub_422560` 初始化，`GA_chs_window.c:26854-26913` 逐个 `OpenGObj`）：

| 偏移 | 绝对 | 对象 | 证据 |
|---|---:|---|---|
| `9716` | `0x25F4` | `TALK_WIN` | `:26854` 取 `TALK_WIN` 键 → `:26863-26864 OpenGObj` → 写 `this+9716` |
| `9720` | `0x25F8` | `FACE_WIN` | `:26867` 取 `FACE_WIN` 键 → `:26871-26872` 写 `this+9720` |
| `9724` | `0x25FC` | **小头像图对象** | `sub_426E40`（`\Face` 链路 `sub_4266F0 → sub_426E40`）`:29938-29955` `OpenGObj("MINIFACE" 表里的图)` → 写 `this+9724`；`:29951-29955` 初始 Show = `[adv+0xF14C] ? [adv+0x25CD] : 0` |
| `9728` | `0x2600` | 名条文字（对白用） | `:26888-26889` `CreateTextObj(172,349)` |
| `9732,9736,9740` | `0x2604..` | 3 行对白文字 | `:26876-26887` `CreateTextObj(144, 384/408/432)` |

**`this+9744` 起 18 个对象**：`9744 = TELOP_WIN`（`:26893-26898` `OpenGObj("TELOP_WIN")` 写 `this+9744`），`9748..9812` = 17 行旁白文字（`:26902-26913` `CreateTextObj(96, 100..484)`，与 `sub_425370` 的 `v5 = this+9748, count 17` 一致）。

结论（**这是把「小头像」绑到锁存/FACE_WIN 的机器码依据**）：

- `sub_427480` 在 **锁存 0** 时把 7 对象组（`TALK_WIN`、`FACE_WIN`、**小头像图对象**、名条文字、3 行对白）和 18 对象组一起 `Show(0)`；
- 在 **普通对白 `@1(`** 时只显示 7 对象组、隐藏 18 对象组；在 **旁白 `@0(`** 时只显示 18 对象组、**连小头像图对象也隐藏**；
- 文本块入口 `sub_424530` 的尾部 `sub_423FF0(5)` 后紧接 `call sub_427480(1)`（`GA_chs_window.c:28190-28234`，`0x424927 push 5 / 0x42493B call sub_423FF0`，末尾 `0x42495F` 附近 `call sub_427480(1)`）⇒ 每次进入文本块都会用当时的 `adv+0x25CC`（版式）与锁存位重算这一组。

> ⚠ **旧注释/旧测试的更正**：`mod.rs` 原先写着「原版小头像只看 `\Face` 号，与 `@0(` 旁白版式无关（`sub_411480`）」，并有测试
> `narration_page_with_face_still_draws_miniface` 断言旁白页仍画小头像。
> 核对 `sub_411480`（`GA_chs_window.c:13519-13561`）发现它操作的是**另一个类**的对象（`this+4708` / 状态 `this+4972`），
> 不是 ADV 场景的 `adv+9724`；ADV 小头像对象是 `sub_426E40` 开在 `adv+9724` 的，属于 `sub_427480` 的 7 对象组，
> 旁白页被 `Show(0)`。旧断言的前提是错的 —— 已改为 `narration_page_with_face_hides_miniface_with_face_win`（见 §四）。
> 边界如实注明：`sub_426E40` 里 `OpenGObj(..., v8)` 的初始 Show 只看 `[0xF14C] && [0x25CD]`、不看 `0x25CC`；
> 若某脚本在**最后一次** `sub_427480` 之后（例如已是 `@0(` 页面等待中）才执行 `\Face`，原版会以 `Show(1)` 建出对象并保持到下一次
> `sub_427480`。这是 `\Face` 后置的窄边界，本次按维护者要求统一按 `FACE_WIN` 判据（后置 `\Face` 在旁白页也不画），未模拟该时序差。

#### `sub_42B210`（`docs/93` §4.2，`0x42B210`）

```text
if [adv+0x148] == NULL: return
visible_ui = ([adv+0xF148] != 0) ? [adv+0xF14C] : 0
if [adv+0x130] == 6 (Choice) || [adv+0x130] == 0x10 (Backlog):
    show = visible_ui ? arg_show : 0          // ← 跳过锁存
else:
    show = (visible_ui && [adv+0x25CD] != 0) ? arg_show : 0
[adv+0x148]->ShowAll(show)
```

⇒ **Choice(6) 与 Backlog(0x10) 是不看锁存的特殊分支；其余（含 `\Chapter` 状态 11、`\ParamWin` 状态 10、`\gFade(1)` 状态 4）都是锁存 0 ⇒ 整栏隐藏。**
我方 `ui_buttons::Visible::for_adv` 已按这张表实现（`in_backlog` → C 组；`in_choice` → 跳过 `has_active_text` 检查；`!ui_visible` → NONE），本次**没改**它的分支，只改了喂给它的输入。

### 2. 我方根因

| 位置（改前） | 问题 |
|---|---|
| `adv_button_visibility(... has_lines, ...)`，`button_visibility()` 传 `!st.lines.is_empty()` | 用的是**瞬时量** `st.lines`。`\Chapter` / `\ParamWin` / 切场 / `\gFade(1)` 走 `text_latched = false`，但驱动层 `state().lines` 还保留着上一页 ⇒ `Visible::for_adv` 仍算出 A 组/B 组、Auto `l` 动画层、▼ 光标照画；`handle_button_click()` 用同一 `button_visibility()` ⇒ 透明按钮仍可命中 |
| `show_page_cursor()` 里 `&& !st.lines.is_empty()` | 同上：▼ 在锁存 0 时仍会画（原版 `flags[0]` 的置位要求 `[adv+0x134]==3 && [adv+0x25CD]!=0`，`0x424B22..0x424B4D`，`docs/93` §4.3） |
| `push_miniface()` 在 `if self.ui_visible` 内被无条件调用；`emit_miniface_sprite()` 只查 `face_layer.drawable()` + `face_tex` | 小头像只看 `\Face` 号。锁存 0 时 `TALK_WIN` / `FACE_WIN` 经 `dialogue_window_visibility()` 已隐藏，旧 `face_layer.showing` 还在 ⇒ 框没了，小头像图还浮着 |

### 3. 改法（`apps/desktop/src/modes/adv/mod.rs`，改动行号见交付/`git diff`）

1. `adv_button_visibility(...)`：参数 `has_lines` → **`text_latched`**；`has_active_text = !finished && text_latched`。分支逻辑完全复用 `Visible::for_adv`（Choice/Backlog 特殊分支、`!ui_visible`、旁白/台词分档不变）。
2. `button_visibility()`：把 `self.text_latched`（原版 `adv+0x25CD`）传进去（不再传 `!st.lines.is_empty()`）。
   - 自动跟随的调用点：`push_buttons()`（渲染）、`push_auto_layer()`/`auto_layer_targets()`（Auto `l` 动画层）、`button_states()`/`with_hover_adv`（悬停/状态）、`page_cursor_resource()`、`handle_button_click()`（命中）、`emit_button_sprites()`（测试用渲染替身）、`busy()` 之外的 `tick()` 保活判断（`auto_layer_targets(self.button_visibility())`）。
   - `button_visibility()` 里 `st` 仍用于 `st.finished` / `st.dialogue_kind`。
3. `show_page_cursor()`：`!st.lines.is_empty()` → **`self.text_latched`**（其余条件不变：`!in_backlog && ui_visible && !menu.is_open() && choice.is_none() && game_mode==Story && !finished && typing.is_page_done()`）。`push_page_cursor()` 直接调它。
4. 新增 **`miniface_visible()`**：取 `dialogue_window_visibility()` 里 `FACE_WIN` 那一格的布尔值（等价 `text_latched && !narration`，外加 `!in_backlog`）。
   在 `emit_miniface_sprite()` 开头加闸门 `if !self.miniface_visible() { return; }`。
   - `push_miniface()` **不动**：`face_layer.observe(face_id)`、`render_miniface()` 加载、`face_tex`/`face_pos` 记账照旧（`\Face` 号仍被记录，贴图句柄跨隐藏保留，重新可见时同一帧拿回旧贴图；`render_miniface` 成功时仍调 `face_layer.loaded`）。
   - `sprites()` 里 `if !self.in_backlog { push_miniface; push_place; }` 的调用位置保留；`emit_miniface_sprite` 自己的闸门保证「只 push 而不加载」与「不 push」分离。
   - 更正了 `sprites()` 里旧注释（删去错误的 `sub_411480` 说法）。
5. `push_place` / `PLACE_WIN`：**未改**。`sub_427480` 里 `61572`/`61576`（`PLACE_WIN` + `PLACE` 名条图）用的是 `v22 == 1 ? a2 : 0`，**不看 `[adv+0x25CD]`**；所以原版锁存清 0 时名条框/名字仍显示，与当前 `place_bar_visible()`（`ui_visible && \gCut==1 && 有名字`）的行为一致。用户说的「头像」按小头像/FACE 组处理，不是名条。
6. 立绘 `push_portraits()`：**未改**。`sub_427480` 的 `61684` 两组各 3 个对象按 `a2` 显示当前组，不经锁存位；`\Chapter` 清锁存不隐藏立绘（符合任务书）。
7. `rat_busy()` **未改**（仍 `!active_slots().is_empty()`），`apply_rat_busy`（✕ 灰显）与 `set_ui_visible()`（`sub_42A360(0x10)` 拒绝切 UI）两个调用点保持原样。详见 §二。

---

## 二、RAT 挂在屏上（动画已放完）时 Backlog 打不开

### 1. 原版结论：阻塞判据不是「槽里有对象」，而是 `adv+0x130 == 18`（= `0xF264` 动画标志置位期间）

`sub_425BA0`（`0x425BA0`，Backlog 入口）的闸门 ① 是 `adv+0x130 ∈ {5, 6}`（`0x425BA4..0x425BB2`，见 `docs/93` §4.4 与 `docs/100`）。所以问题等价于：**`\RatShow` / `\RatClear` 什么时候写状态、什么时候不写**。

#### `\RatShow` — `sub_429F20` @ `0x429F20`（伪 C `GA_chs_window.c:32042` 附近；`docs/48d` §1.5）

```asm
; 参数1（标志）!= 0 分支
00429F4F  push 0x12
00429F51  mov  ecx, ebp
00429F53  call 0x423ff0            ; ★ adv+0x130 = 18 (0x12)，同时关取指闸门
00429F5E  mov  byte [ebp+0xF264], 1 ; ★ 全局动画标志 = 1
00429F68  mov  dword [eax+ebp+0xF16C], 1 ; ★ 该槽 ceiling = 1
; 参数1 == 0 分支（0x429F76 起）
00429F78  mov  byte [ebp+0xF264], 0
00429F7F  mov  dword [eax+ebp+0xF16C], 0  ; 不调 sub_423FF0、不改状态
```

#### `\RatClear` — `sub_42A140` @ `0x42A140`（`docs/48d` §2.3）

```asm
; 参数1（淡出）!= 0 分支
0042A15C  push 0x12
0042A160  call 0x423ff0            ; ★ adv+0x130 = 18
0042A16B  mov  byte [esi+0xF264], 1 ; 全局动画标志 = 1
0042A17A  mov  byte [eax+esi], 2    ; 该槽 counter = 2
0042A187  mov  dword [ecx+esi+0xF16C], 3 ; ceiling = 3
; 参数1 == 0 分支：counter = 2、ceiling = 0，不调 sub_423FF0、不动 0xF264
```

#### `\RatWait` — `sub_42A1E0` @ `0x42A1E0`（`docs/48d` §3.3）

```asm
0042A1FF  mov dword [eax+esi+0xF16C], ecx ; ceiling = 参数1 ? 3 : 1
...
0042A22D  mov byte [esi+0xF264], 0        ; 清全局动画标志
; 0x42A236 的 sub_423FF0(this, 18) 是死代码（0x42A22B je 永不跳转）；全文不写 adv+0x130
```

⇒ **`\RatWait` 本身不构成阻塞**（它只设某槽 ceiling、清 `0xF264`；`0xF264=0` 后 `sub_42A250` 的到点分支连 `test cl,cl / je` 都不进）。阻塞来自它前面那条 `\RatShow(_,1,_)`（或 `\RatClear(_,1)`）写的状态 18 / `0xF264=1`。

#### 到点释放 — `sub_42A250` @ `0x42A250`（`docs/48d` §3.3/§3.4）

```asm
0042A27F  mov dl, [eax+esi]        ; counter
0042A285  inc dl / mov [ebp], dl   ; ★ 无条件 +1
0042A28A  mov cl, [esi+0xF264]     ; 全局动画标志
0042A290  test cl, cl / je skip    ; 标志 0 ⇒ 跳过释放判定
0042A2AE  cmp ecx, eax             ; ceiling vs counter
0042A2B0  ja skip                  ; ceiling > counter ⇒ 还没到点
0042A2B4  call 0x423FD0            ; ★ 放行脚本
0042A2B9  mov [ebx], 0             ; ceiling = 0
0042A2BF  mov [0xF264], 0          ; 全局标志 = 0
0042A2CB  cmp eax, 3 / ja          ; 跳表只有 case 3 非空
0042A2D7  mov [edi+esi+0xF164], 0  ; counter == 3：清 RAT 号
```

核对 `sub_423FD0` @ `0x423FD0`（机器码）：

```asm
00423FD8  mov dword ptr [ecx+0x130], 1   ; ★ 状态 ← 1（不是 5/6）
00423FDE  mov dword ptr [edx+0x10], 1    ; 开取指闸门
```

`sub_423FF0(a2)` @ `0x423FF0`：`mov [ecx+0x130], a2` + `mov [ecx+0x1c]+0x10 = 0`（关取指闸门）。

⇒ **原版时序**：`\RatShow(_,1,_)` / `\RatClear(_,1)` → 状态 18（不在 5/6 白名单 ⇒ Backlog 打不开）；`sub_42A250` 走到 `ceiling <= counter` → `sub_423FD0` → 状态 1（仍不是 5/6）→ 脚本继续 → 下一条文本块 `sub_424530` 尾 `sub_423FF0(5)`（`0x424927 push 5`、`0x42493B call`，伪 C `:28227`）→ 状态 5 ⇒ **Backlog 能开**。
而 `.rat` **对象本身在到点后仍留在屏上**（`0x42A2D7` 只清 RAT 号，不关 GObj；要等 `\RatClear` 走到 `fade_out` 才 `Show(0)`）⇒ **「挂在屏上」与「能开 Backlog」在原版是同时成立的两个事实**。

> 结论：任务书里「`\RatShow`/`\RatWait` 期间 `adv+0x130` 是 9..15」的写法与机器码不符 —— 实际写入的是 **18（0x12）**（`0x429F4F push 0x12`、`0x42A15C push 0x12`）；到点回 1，再下一条文本块到 5。功能结论（演出中不能开、演出放行后挂屏能开）成立。

`sub_42A360(0x10)` @ `0x42A360`（机器码）——**另一条语义，保持不动**：

```asm
0042A395  xor edx, edx
0042A397  lea eax, [ecx+0xF170]
0042A39D  mov ecx, [eax-8]        ; 槽 +4 = GObj*
0042A3A0  test ecx, ecx / je next ; 空槽跳过
0042A3A4  cmp byte ptr [eax], 3   ; 槽 +12 = counter
0042A3A7  jne found               ; counter != 3 ⇒ 返回 1
...
0042A3B7  mov al, 1
```

用途：✕ 按钮 `flags[3] = sub_42A360(0x10) ? 4 : 0`（灰显禁用）、`sub_42B010`（切 UI 显隐）前置 `sub_42A360(0x10) == 0` 才允许。它看的是**槽里有没有对象（且 counter != 3）**，与 Backlog 白名单的「状态是否 5/6」是两套判据，不可互相替代。

### 2. 我方根因

- `rat_layer.active_slots()` = 所有 `scene.is_some()` 的槽（等价 `sub_42A360` 的「槽里有对象」那一半）。
- `adv_state()` 里 `if self.transition_in_progress() || self.rat_busy() { return 3; }` 用了 `rat_busy()`（`!active_slots().is_empty()`）；
- `open_backlog()` ① `if !matches!(self.adv_state(), 5 | 6) { return; }`
- ⇒ 只要屏上留着 `.rat`（`\RatShow` 之后还没 `\RatClear`，或动画放完仍挂屏），`adv_state()` 恒 3，**Backlog 永远打不开**，即使原版状态早已回到 5。这就是用户反馈的 bug。

### 3. 改法

1. `rat_layer.rs`：`RatLayer::waiting()`（既有、原本 `#[allow(dead_code)]` 预留）= `anim_flag != 0`，即 `0xF264`（到点由 `sub_42A250` 清、`\RatWait` 也清）。去掉 `#[allow(dead_code)]`，补文档（对应 `sub_423FF0(this,18)` → `sub_423FD0` 的「脚本被 rat 挂起」区间）。
2. `mod.rs`：新增 `rat_blocking() -> bool { self.rat_layer.waiting() }`；`adv_state()` 改为 `if self.transition_in_progress() || self.rat_blocking() { return 3; }`。
   - **`rat_busy()` 字面不改**；`apply_rat_busy(self.rat_busy())`（`button_states`）与 `set_ui_visible()` 的 `if self.rat_busy() { return; }`（`sub_42A360(0x10)` 等价）保持原语义。`RatShow(_,1,_)` 到点后槽仍 active ⇒ 这两处仍为 true（✕ 仍灰、切 UI 仍被拒），与 `open_backlog()` 新判据互不影响。
3. `RatLayer::show()` 加载失败分支：原来只清 `ceiling`。`sub_429F20` 失败尾段（`0x42A107 call 0x423fd0`、`0x42A117 mov [ceiling], 0`）把状态从 18 放回 1，但机器码**没清** `0xF264`。本移植把 `anim_flag` 当作「脚本是否被 rat 挂起」的等价量；资源缺失且没有别的槽到点时 `anim_flag` 会永远留 1（`tick` 对无 scene 槽 `continue`）⇒ Backlog 永久打不开。故在失败分支「已到 `ceiling != 0` ⇒ 放行」的同一处一并 `self.anim_flag = ANIM_FLAG_OFF;`。**这是已登记的等价处理**（可观察状态 = 放行），不是新语义；正常路径不受影响。

### 4. 边界（如实标注，不在本轮改）

- `\RatWait` 的「阻塞」是任务书假设，机器码不是（见上）。因此**没有**把 `wait()` 做成阻塞；新测试 `rat_wait_itself_clears_the_blocking_flag_per_machine_code` 钉住它的真实语义。
- 原版 `\RatShow(_,1,_)` 到点后状态先回 **1**（不是 5），要等**下一条文本块**到 5 才能开 Backlog；本移植 `adv_state()` 是「由表现层字段推」（`typing.phase() != Idle ⇒ 5`），没有独立状态字，rat 放行后就直接回到 5 —— 若脚本在 `\RatShow(_,1,_)` 后还有 `\Wait`/若干帧成本指令再进文本块，我方会比原版早几帧允许 Backlog。这是 `adv_state()` 既有的推导近似（`docs/93`/`docs/100` 已登记 `adv+0x130` 不重建），本次未扩大改动。
- `rat_busy()` 的既有近似：`sub_42A360` 看 `counter != 3`，我方 `active_slots()` 只看 `scene.is_some()`（含 counter 已到 3、仍等 `\RatClear` 淡出的对象）；为不改 `sub_42A360` 调用点语义，本轮**不动**。
- `\Wait(t)` 不改 `adv+0x130`（原版停顿期间仍可能是 5）—— `adv_state()` 的既有处理未动。

---

## 三、测试

新测试在 `apps/desktop/src/modes/adv/mod.rs` 文件末尾新开的 `mod transition_binding_tests`（8 条，`#[cfg(test)]`，不与其它测试模块混写）。测试桩 `RatLayer::install_slot_for_test(slot, animate)` 在 `rat_layer.rs` 的 `#[cfg(test)]` 区（合成 `.rat` 空壳 `scene_without_gpu` + `begin_show` 写 `anim_flag/ceiling/counter`，不碰 GPU；槽 0 的 `scene.is_some()` 就是「挂在屏上」）。

| 测试 | 钉住的判据 / 变异靶子 |
|---|---|
| `pure_visibility_uses_latch_and_keeps_choice_and_backlog_branches` | `adv_button_visibility`：锁存 0⇒NONE、锁存 1⇒A/B；Choice(6) 与 Backlog(0x10) 跳锁存仍显示 A/B 尾槽、C 组；`!ui_visible`⇒NONE |
| `cleared_latch_hides_button_bar_auto_layer_and_page_cursor_while_lines_remain` | 场景级：`st.lines` 非空 + `text_latched=false` ⇒ `button_visibility()==NONE`、`show_page_cursor()==false`、`auto_layer_targets(vis)` 空、`emit_button_sprites` 0 个、`handle_button_click` 同一位置不命中（Auto 不被关）；`text_latched=true` ⇒ 三枚按钮 3 个、Auto `l` 1 个、▼ true、点击命中；指针移开后再断言 `l` 层（悬停会按原版隐藏 `l`，改显 `f`） |
| `miniface_sprite_follows_face_win_latch_and_keeps_loading_state` | `face_layer.loaded(1)` + `face_tex=Some`：`text_latched=true` ⇒ `emit_miniface_sprite` push 1；`text_latched=false`（lines 仍非空）⇒ 0 个且 `face_layer.drawable()==Some(1)`、`face_tex.is_some()`（加载记账未被破坏）；恢复 ⇒ 1 个；旁白页 ⇒ `miniface_visible()==false`、0 个 |
| `chapter_card_hides_buttons_cursor_and_miniface_then_restores_after_card` | `@1(L1) → \Chapter(3) → @1(L2)`：`\Chapter` 消费后 `text_latched==false`、`st.lines==["L1"]`（旧判据仍真）；卡片前/卡片在屏 40 帧（`ChapterCard::for_test` 合成卡）每帧按钮组 NONE、▼ false、Auto `l` 无目标、按钮 0 个、小头像 0 个；卡片结束后 L2 到达 ⇒ A 组恢复（`text_latched=true`）、`skip_page` 后 ▼ true、Auto `l` 1 个、三枚按钮 3 个、小头像 1 个 |
| `backlog_opens_after_rat_animation_ends_while_slot_stays_on_screen` | `install_slot_for_test(0,true)`（`\RatShow(0,1,_)` 状态字）：`rat_busy()==true`、`waiting()==true`、`adv_state()==3`、`open_backlog()` 失败；`tick(0.016)` 到点后 `active_slots()` 仍含槽 0、`rat_busy()==true`、`waiting()==false`、`adv_state()==5` ⇒ `open_backlog()` 成功 `in_backlog==true`、`adv_state()==16`、C 组可见；`set_ui_visible(false)` 仍被 `rat_busy()` 拒绝；关掉再开仍成功 |
| `rat_clear_fade_blocks_backlog_until_ceiling_reached_and_show_without_flag_never_blocks` | `\RatShow(0,0,_)`：`rat_busy()` true 但 `waiting()` false ⇒ `adv_state()==5`、Backlog 能开；随后 `clear(0,true)`（`\RatClear(0,1)`）⇒ `waiting()` true、`adv_state()==3`、Backlog 拒绝；`tick` 到点 ⇒ `adv_state()==5`、能开 |
| `rat_wait_itself_clears_the_blocking_flag_per_machine_code` | `wait(0,1)` 后 `ceiling(0)==3`、`waiting()==false`、`adv_state()==5`（`\RatWait` 不写 `adv+0x130`，`0x42A22D` 清 `0xF264`） |
| `transition_still_blocks_backlog_even_when_rat_is_done` | rat 到点后 `apply_advance(Transition{800})` ⇒ `transition_in_progress()` true、`adv_state()==3`、`open_backlog()` 拒绝、`transition_pending` 仍挂 |

另：旧测试 `narration_page_with_face_still_draws_miniface` 前提错误（引 `sub_411480`，是另一类的对象），已原位更正为
`narration_page_with_face_hides_miniface_with_face_win`（断言改为旁白页不画小头像，且 `face_layer` 记账 `requested()==Some(221)`/`drawable()==Some(221)` 仍在）。没有删断言。

### 运行结果（2026-12-17）

- 基线（`dfb2d65`，接手时）：`cargo test -p desktop --bin desktop` = **1294 passed / 7 ignored**。
- 本轮只含我的改动时（并行 eyecatch 代理改动落地前）：`cargo test -p desktop --bin desktop` = **1302 passed; 0 failed; 7 ignored**（基线 + 8 新测试；原 1 条旧断言改正后仍 1 条）。
- 合并并行代理 `fix-eyecatch-buttons` 的改动后（最终树，我的 4 项变异全部还原后复跑）：`cargo test -p desktop --bin desktop` = **1318 passed; 0 failed; 7 ignored**（1302 + eyecatch 新增 16 条）；`cargo test -p desktop --test behavior_evidence` = **21 passed; 0 failed**（未改 `behavior_evidence.rs`）。
- 以上均为离线单元测试；未启动任何游戏进程。

### 变异验证（逐条实做：每次只改 `mod.rs` 一处、跑 `cargo test -p desktop --bin desktop <filter>`，确认红后立即用 `apply_patch` 还原并 grep 确认无 `MUTATION` 残留）

| # | 变异（临时） | 运行过滤器 | 实际结果 |
|---|---|---|---|
| 1 | `button_visibility()` 的 `self.text_latched` → `!st.lines.is_empty()` | `transition_binding_tests` | **6 passed / 2 failed**：`cleared_latch_hides_button_bar_auto_layer_and_page_cursor_while_lines_remain`、`chapter_card_hides_buttons_cursor_and_miniface_then_restores_after_card` |
| 2 | `show_page_cursor()` 的 `self.text_latched` → `!st.driver.state().lines.is_empty()` | `transition_binding_tests` | **6 passed / 2 failed**：同上两条（`chapter_card_…`、`cleared_latch_…`） |
| 3 | `emit_miniface_sprite()` 删掉 `if !self.miniface_visible() { return; }` | `transition_binding_tests` | **6 passed / 2 failed**：`miniface_sprite_follows_face_win_latch_and_keeps_loading_state`、`chapter_card_…`；另跑 `narration_page_with_face` = **0 passed / 1 failed**（`narration_page_with_face_hides_miniface_with_face_win`） |
| 4 | `adv_state()` 的 `self.rat_blocking()` → `self.rat_busy()` | `transition_binding_tests` | **4 passed / 4 failed**：`backlog_opens_after_rat_animation_ends_while_slot_stays_on_screen`、`rat_clear_fade_blocks_backlog_until_ceiling_reached_and_show_without_flag_never_blocks`、`rat_wait_itself_clears_the_blocking_flag_per_machine_code`、`transition_still_blocks_backlog_even_when_rat_is_done` |

（第 4 项同时证明 `rat_wait_itself_…` 确实在钉「`\RatWait` 后不再阻塞」：退回 `rat_busy()` 时该条也红。）

---

## 四、未做 / 未确认

- **未做真机截图验收**：铁律禁止启动任何游戏进程（`GA_chs*.exe` / `desktop.exe`），本轮只用无 GPU 的生产判据单测验证；`GA_SHOT_DIR` 实机画面对照由 lead 在可跑窗口的环境补做。
- `push_place` / `PLACE_WIN`：已核对 `sub_427480` 中 `61572/61576` 不受锁存位控制 ⇒ **未改**（结论见 §一.1 表）。
- 立绘 `61684` 两组：`sub_427480` 用 `a2` 显示当前组、不经锁存 ⇒ **未改**（原版 `\Chapter` 清锁存时立绘仍在）。
- `btn` C 组（`in_backlog`）、choice 态、`ui_visible=false` 路径：判据分支未动，仅输入改为锁存位；新测试覆盖 Choice/Backlog 不受锁存影响。
- `sub_42A360(0x10)` 的 `counter != 3` 细化未做（`rat_busy()` 保持既有近似）。
- 原版 `\RatShow(_,1,_)` 放行后到下一文本块之间的「状态 1」窗口未建模（既有推导近似，见 §二.4）。
- `\Face` 后置在旁白页的初始 `Show` 时序边界未模拟（见 §一.1 末尾注明）。
- `behavior_evidence.rs` 按任务要求未动；新增的是 `#[cfg(test)]` 测试，不是 `InputEvent::` 生产行为，预计台账无需改（若测试报告 missing 行号由 lead 登记）。
