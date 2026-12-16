# 124 · Backlog「点红底即命中 / 选中即整段」与影片左键跳过

- 日期：2026-12-17（用户 00:31 截图 + 反馈）
- 共享 task：`p11-click-region`（任务 A）、`p11-movie-click`（任务 B）
- 基线：`HEAD = 2a5893c`（desktop bin 1293 passed / 7 ignored；behavior_evidence 21 passed；
  既有红灯 `no_unapproved_resource_literals` 豁免）
- 范围：`apps/desktop/src/modes/adv/mod.rs`、`apps/desktop/src/modes/adv/movie_scene.rs`、
  `apps/desktop/src/modes/title/state.rs`（影片输入函数及其测试）、`apps/desktop/src/modes/title/tests.rs`、本文件、docs/111 一行注记。
  **未改** `behavior_evidence.rs`、`backlog.rs` 的 `RewindGate` / `backlog::row_at` / `segment_bar_rects`；
  未启动任何游戏进程；未 commit / push。

## 1. 任务 A —— Backlog 点击区 & 选中高亮

### 1.1 用户反馈（截图 642×519，指针约 (265,388)）

> 「必须要点字才能跳，你这个判定区域可不对啊……要求不点字也可以挑，只要选中了就可以」
> 「为什么有时候他就会只选择下面这一部分」

截图里「雷斯特 / 不过，那黑色的舰队，到底是什么呢？」一段只有正文那一行亮红底
（名字行「雷斯特」不亮），指针落在红条下方的空隙里点不动。根因正是 docs/111 定下的两条旧约定：

1. **点击**只走 `backlog_hit`（= `backlog::row_at` 的文字范围），而**悬停**已经是
   「字 ∪ 该段红底外接矩形」⇒ 红底亮着的地方点不动；
2. **选中**（`rewind.selected_row()` 分支）只高亮**单行** `canvas_row_of_item` ⇒
   点中正文行时同页的名字行不亮。

### 1.2 改动（`apps/desktop/src/modes/adv/mod.rs`）

| 位置 | 函数 | 改动 |
|---|---|---|
| ~4905 | `backlog_segment_at(x, y)`（**新增**私有函数） | 把原 `backlog_hover_page` 的几何部分原样搬出：字的范围（`row_at` + `backlog_spans`）∪ 该段 `segment_bar_rects` 外接矩形（`canvas_row_range_of_items` 同一套折行循环）；**不看**回跳闸门。全仓库只有这一处几何判据。 |
| ~4990 | `backlog_hover_page(x, y)` | 改为 `let page = self.backlog_segment_at(x, y)?; self.backlog_page_rewindable(page).then_some(page)`；行为不变（仍只对可回跳段返回）。 |
| `handle_backlog_rewind` 的 `Click` 分支（~5333） | 按钮优先之后 | **不再** `let Some((_, item)) = self.backlog_hit(x, y)`；改为 `let Some(page) = self.backlog_hover_page(x, y)`（与 `PointerMove` 同一个函数）。`backlog_hit(x, y)` 只在字上时用于把落点细化到所点的槽项（折行/同页多行的「点的哪一项」），红底空白取该段首项 `first`；随后仍过 `backlog_rewind_verdict(item)` → `rewind.select(item, visible)` → `sync_backlog_page()` → `hover_page = Some(page)` → `open_rewind_dialog(item)`。 |
| 同上 `None` 分支 | 同上 | 红底之外（行间空槽、窗左边距、末行之下、C 组按钮一带）或不可回跳段（当前页 / 无快照 / 缺基准）：不选中、不弹框，事件仍被吞掉（模态层，不推进台词）。若几何落在不可回跳段上，补一行 `[Backlog] 第 {page} 段不能回跳：…` 原因日志。 |
| ~5080 | `backlog_highlight_rows()` 的 `selected_row` 分支 | 由单行改为**整段**：先 `backlog_rewind_verdict(row)` 闸门；段号取 `kb_page`（`sync_backlog_page` 在 select / ↑↓ / 滚轮钉回后写），`kb_page == None` 时用 `backlog.page_of_visible_offset(row)` 现算；`backlog_segment_of(page)` → `(first, last)`；`row` 不在 `[first, last]`（被滚出 / 被别的段接走）⇒ `None`；否则 `adv_text::canvas_row_range_of_items(&items, first, last, dl)`——与悬停分支**同一个**函数、同一段范围。 |
| 注释 | 字段 `kb_page` 文档、`backlog_hit` / `backlog_hover_page` / `handle_backlog_rewind` / `backlog_text_canvas` 注释 | 清除「点击仍只认字」「键盘选中=单行」的过期描述，标注 docs/124。 |

约束保持：
- 段/行数据层 `kb_page`、`backlog_anchor`、`restore_backlog_anchor`、`selected_row` 仍是**行粒度**（只高亮按段）；
  滚轮翻页仍把选中行钉回同一段，段被滚出 ⇒ 不画高亮（`None`）；
- 不可回跳（`rewind_gate != Allow`）⇒ 不悬停、不选中、不弹框、不红（docs/123 语义未回归）；
- `backlog_hit` 保留（Click 里做「点中的是哪一项」细化；`click_between_two_glyphs_still_hits_the_segment` 仍直接测它）；
  `backlog::row_at`、`segment_bar_rects`、`BAR_X=88`、`BAR_RIGHT=560`、`BAR_W=472` 未改；
- **未改** `backlog.rs`（`RewindGate` 等）。

### 1.3 docs/111 注记

`docs/111-回跳鼠标判定与回跳后错页取证.md` 的「点击仍只认字」旧约定处加了一行
「**已被 docs/124 取代**」的注记（历史正文不改）。

### 1.4 测试（`apps/desktop/src/modes/adv/mod.rs` 的 `#[cfg(test)] mod tests`）

新语义/改写（**不删断言，只按新语义改写**）：

| 测试 | 覆盖 |
|---|---|
| `hover_and_click_cover_the_whole_red_bar_and_click_opens_the_dialog`（原 `hover_covers_the_whole_red_bar_but_click_still_needs_text` 改名） | 悬停：红底内字外（行尾右 `x2+4`、左内缩、右下角）都是同一段；红底逐像素 [88,560) 稳定；红底外（左 87 / 右 560 / 底缘下空槽）`None`；相邻可回跳段不串。★ **点击**：同样三个红底外点不弹框、不选中、不推进；**红底内字外** `x2+4` 点击 → `backlog_hover_page==Some(page)` → 弹框、`selected_row==Some(first_item)`（段首项）、`hover_page==Some(page)`、整段红底 (x=88,y=bar.y,w=472,h=48)、不推进台词；取消后点字仍弹框且 selected=点中项。 |
| `screenshot_current_page_is_not_red_and_not_clickable`（docs/123） | 当前页字上/名字右侧红底：`hover_page=None`、无红底/无选中色/无悬停音；点字与 **★点红底空白（266,409）** 都不弹框、不选中、不写 `hover_page`、不推进；旧页 3 照旧整段高亮 11..14 + h=72，点字弹框；键盘第一次 ↑ 跳到 13，**高亮 `11..14`（整段）**，红底 `(1, line_y(11), 72)`，回车弹框；外部注入当前页 `selected_row=16` 仍 `None` 不红不弹框。 |
| `pointer_moved_while_rewind_dialog_is_open_is_rehovered_after_cancel` | 选中行 4（旧页 1）⇒ 高亮 `3..6`、红底 `(1,88,line_y(3),472,72)`（原单行 4..5 / 24 改为整段）；弹窗开着冻结；取消后指针在旧页 2 ⇒ `hover_page=Some(2)`、高亮 7..10；路径 B 点击→移走→取消重算同前；路径 C 点旧页 1 → 指针移当前页 → 取消 ⇒ `hover_page=None`、高亮退回选中行 4 所属整段 `3..6`、红底 `(1,line_y(3),72)`（不在当前页 15..17）。 |
| `wheel_scroll_keeps_the_highlight_pinned_to_its_page` | 滚轮后 `kb_page` 不变、选中行仍在该段；高亮 = `canvas_row_range_of_items(items, first, last)`（整段 3 行），不再断言单行；原「不在别的段」循环保留。 |
| `backlog_draws_no_red_bar_without_hover_or_selection` | 刚打开：无红底/无精灵；第一次 ↓：选中最新可回跳行所属段（名字+1 行正文）⇒ 一条红底、`y=段首行、h=48`（原 24 改 48）；指针移到红底外 ⇒ 退回选中段整段（同几何 h=48，不是 24）。 |
| `backlog_has_no_highlight_on_open_and_the_first_arrow_lights_the_newest_line` | 3 页（名字+2 行正文+空槽）；打开零选中色；第一次 ↑ 落最新可回跳行，高亮 = 该行所属整段 3 行（名字+2 正文）；同段内再 ↑ 只移动选中行、高亮不缩成单行；↓ 回原处仍整段；继续 ↑ 跨段后高亮换成上一段且旧段行不带亮；↓ 回原段整段高亮回来。 |
| `backlog_highlight_lands_on_the_wrapped_canvas_row` | 长句折成 2 行（初始页占槽 0、1 后，本段槽项 2..=4 对应画布行 2、3、4、5）；`rewind.select(item)` 后 `canvas_row==4` 在 `hits` 里，且 `hits == [2,3,4,5]`（整段所有折行画布行）。 |
| `click_on_blank_inside_the_backlog_advances_nothing` | 空白点改为真正的**红底外**：`BAR_X-1=87`、`BAR_RIGHT=560`、`600`、`(tx,460)`、`(10,10)`；仍要求被 `handle_backlog_rewind` 吞掉、不弹框、不推进、不改游标/历史/选中、无选中色。 |

未改但继续通过的相关测试：`backlog_selected_row_takes_the_option_color_and_restores_when_it_moves`
（每页只有 1 行时段=单行，自然通过）、`click_between_two_glyphs_still_hits_the_segment`、
`backlog_hovered_segment_gets_one_equal_width_bar_per_segment`、`backlog_hover_sound_fires_only_when_entering_another_segment`、
`pointer_leaving_the_text_leaves_no_selected_pixels`、`confirm_without_a_selection_does_not_open_the_dialog`、
`opening_the_backlog_leaves_no_selection_and_arms_the_newest_rewindable_line`、
`enter_confirms_the_hovered_segment_without_a_prior_click`、`second_rewind_after_wrap_lands_on_the_clicked_page_not_a_later_one`、
`click_row_selects_when_the_dialog_is_closed`（点首段首项字，selected 仍是该字项）、`backlog_bottom_bar_button_pages_instead_of_jumping` 等。

## 2. 任务 B —— 影片左键点击跳过

### 2.1 原版证据（只读静态，`D:\ga\GA_chs.exe`）

**vtable `0x4D3F24`（type 9 movie director，`ctor 0x412E30` 在 `0x412E9E` 写入）用 pefile 直接读 32 项：**

```
[0]=0x412ee0  [1]=0x412fc0(init)  [2]=0x40b6b0  [3]=0x4132c0(update)
[4]=0x487330  [5]=0x487330        [6]=0x40b6b0  [7]=0x4126f0
[8]=0x412700  [9]=0x40b6c0        [10]=0x412700 [11]=0x40bce0
[12]=0x40bf20 [13]=0x413400       [14]=0x412700 [15]=0x4126f0
[16]=0x413450 [17]=0x4126f0       [18]=0x4126f0 [19]=0x4126f0
[20]=0x4126f0 [21]=0x412710       [22..25]=0x4126f0  [26]=0x413490
```

（脚本：`_tmp/fix-backlog-click-movie-skip/vtable.py`。）

**`vtable[13]` OnKeyDown `0x413400`**（`tools/disasm.py 413400` / 伪 C `GA_chs_window.c:14964-14988`）：
`a2 == 27 && *(this+368) != 0` → `CDShow::Abort(this+16)` + `CD3DFrame::Pause(*(this+4), 0)` + `state[+8]=5; state[+12]=0`；其它键不跳。

**`vtable[16]` OnLButtonDown `0x413450`**（机器码，`tools/disasm.py 413450`）：

```asm
00413450  push esi
00413451  mov  esi, ecx
00413453  mov  eax, dword ptr [esi + 0x170]   ; skippable == HIWORD(req[3]) != 0
00413459  test eax, eax
0041345B  je   0x413485                         ; ← 为 0 直接返回（不跳）
0041345D  lea  ecx, [esi + 0x10]                ; &CDShow (this+16)
00413460  call dword ptr [0x4d3064]             ; CDShow::Abort
00413466  mov  ecx, dword ptr [esi + 4]
00413469  push 0
0041346B  call dword ptr [0x4d3254]             ; CD3DFrame::Pause(this+4, 0)
00413471  mov  eax, dword ptr [esi + 8]
00413474  mov  dword ptr [eax + 8], 5           ; state = 5（弹栈结束）
0041347B  mov  ecx, dword ptr [esi + 8]
0041347E  mov  dword ptr [ecx + 0xc], 0         ; req[12] = 0
00413485  pop  esi
00413486  ret  0xc
```

伪 C（`GA_chs_window.c:14989-15007` 附近 `sub_413450`）一致：
`result = *(_DWORD *)(this + 368); if (result) { CDShow::Abort(...); CD3DFrame::Pause(...,0); state[+8]=5; state[+12]=0; }`。

**`this+0x170`（=368）的来源**：`sub_412FC0` init @ `0x412FE5..0x412FF1`：

```asm
00412FE5  mov ecx, dword ptr [eax + 0xc]   ; req[3]（a2+12）
00412FE8  shr ecx, 0x10
00412FEB  neg ecx
00412FED  sbb ecx, ecx
00412FEF  neg ecx                          ; ecx = (HIWORD(req[3]) != 0)
00412FF1  mov dword ptr [ebp + 0x170], ecx
00412FF7  mov dx, word ptr [eax + 0xc]     ; LOWORD(req[3]) = movie.tbl id
```

**调用来源（WM_LBUTTONDOWN → vtable+0x40 = slot 16）**：
- `reverse/ida_pseudo/IksApp.c:3453`：`CAppFrame::MsgProc` 的 `if (Msg == 513)`（0x201 = `WM_LBUTTONDOWN`）→
  `(*(*(_DWORD*)this + 56))(this, wParam, lParam...)`（外层虚槽 `+0x38` = `0x404780`，docs/67 的 WM 映射表同结论）；
- `GA_chs_window.exe 0x404780`：`0x4047B7 mov ecx, [eax] ... 0x4047BC mov ecx, [ecx+0x18] ... 0x4047BF mov edx, [ecx] ... 0x4047C1 call dword ptr [edx + 0x40]`
  → 内层 director 的虚槽 `+0x40` = **slot 16 OnLButtonDown**；
- `docs/98 §6`、`docs/107` 的槽位约定：`[13]` OnKeyDown / `[16]` OnLButtonDown / `[26]` OnMsg；
  0x412700（ret 8）/ 0x4126F0（ret 0xc）是空桩，type 9 的 `[16]` 是 `0x413450` 而非空桩；
- 消息 `18502`（0x4846，播放完成）→ `vtable[26]` OnMsg `0x413490`（既有实现，未动）。

**请求负载（为何 `\movie` 恒可跳过）**：
- ADV `\movie(n)`：`0x429EEB..0x429EFD` 写 `{9,2,1,n|0x10000}`（`adv_driver.rs:2258/3204` 的既有取证/注释）；
- 标题 LOGO：`0x41A9F3` 写 `{9,2,1,0x10000|LOGO_MOVIE}`；鉴赏 Movie：`0x407E6B RequestScene(9,2,0x10000|movie_id)`；
  ⇒ 高 16 位 = 1 ⇒ `this+0x170 = 1` ⇒ **Esc 与左键同一个门，均可跳过**。

### 2.2 docs/113 的两处更正（原文未改，在此更正）

| docs/113 原文 | 实测更正 |
|---|---|
| line 161-162：`vtable 0x4D3F24: ... [12]=0x413400 (OnKeyDown) [13]=0x412700 (空桩)`；line 184 `0x413400（vtable[12]）` | vtable 表项整体错位 1 槽：`[12]=0x40bf20`，**`[13]=0x413400`（OnKeyDown）**，`[14]=0x412700`，`[15]=0x4126f0`，**`[16]=0x413450`（OnLButtonDown）**，`[17..20]=0x4126f0` 空桩，`[26]=0x413490`（OnMsg）。`0x413400` 是 **vtable[13]**，不是 [12]。 |
| line 187：`0x413450（另一入口）同样 Abort + 状态 5（不看 [+0x170]）` | **错**。`0x413450` 开头 `mov eax,[esi+0x170]; test eax,eax; je 0x413485` 明确先判 skippable 门（伪 C `if (result)` 同一事实）；只有 `this+0x170 != 0` 才 `CDShow::Abort` + `Pause(0)` + 状态 5。`0x413450` 不是「另一入口」，而是 **vtable[16] OnLButtonDown**。 |

（`docs/113` 的 §1.2 LOGO 请求、§2.1 init 的 `HIWORD(req[3])` 计算、§2.3 返回路径均复核正确，未改。）

### 2.3 实现

| 文件 / 位置 | 改动 |
|---|---|
| `adv/movie_scene.rs`（`skippable()`，约 :122-131；`request_skip` 文档；模块文档表） | 新增 `pub(crate) fn skippable(&self) -> bool { true }`：`\movie(n)` 请求恒为 `{9,2,1,n\|0x10000}` ⇒ `HIWORD(req[3]) != 0`；Esc 与左键共用这一个门。`request_skip()` 文档注明 Esc `0x413400` / 左键 `0x413450` 同一入口。 |
| `adv/mod.rs` `handle` 的 `if self.movie.is_some()` 分支（约 :4076-4130） | `Cancel` 分支加 `if movie.skippable()` 并更新日志为 vtable[13]/`0x413400`/`[+0x170]`；**新增 `InputEvent::Click { .. }` 分支**：`if movie.skippable()` → 打印 `[影片] 左键 → 跳过（原版 vtable[16] OnLButtonDown sub_413450，同 Esc 的 skippable 门 [+0x170]）` → `movie.request_skip()`。分支最后仍 `return;` ⇒ 不穿透到 ADV / 界面；`SkipHeld` 仍只记账；Confirm/方向/右键/其它落 `_ => {}` 吞掉。 |
| `title/state.rs` `handle_movie_input`（约 :1582-1637） | `Cancel` 保留 `skippable()` 门（日志更新）；**新增 `InputEvent::Click { .. }`** 同样 `skippable()` → `request_skip()`（日志同上）；`SkipHeld` 仍只打印；`_ => {}` 吞掉；末尾 `retire_movie_if_finished()` 不变（跳过 → `is_finished` → 收影片回标题/鉴赏）。`start_movie_with_skippable_for_test`（`#[cfg(test)]`，约 :1503-1519）只为造 `skippable=false` 的反例。 |
| `title/state.rs` 其余 | 只改与影片输入相关的注释/日志文本（`movie` 字段文档、「只响应 Esc」、`sprites()` 前的路由注释、`start_movie` / `retire` 日志）。 |

`InputEvent::Click` 是左键（`crates/rt-gfx/src/input.rs:612`：左键 → Click；右键 → PointerCancel），
`\movie`/标题/鉴赏的 Click 走各自 director 入口��不落到下层按钮；Confirm、方向、右键、Ctrl 仍不跳过也不加速。

### 2.4 测试

- `adv/mod.rs::movie_scene_tests::movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame`：
  原「Click 被吞」改为 Confirm/Up/Down/PointerCancel 不跳过、不推进（`!skip_requested`）；
  新增真影片段：`skippable()` 为真 → `Click{320,240}` → `skip_requested()`、当拍 `pages_shown` 不变 →
  `tick(0.016)` → `movie.is_none()` 且 `pages_shown > pages_before`（回 ADV 显示 L2）。Esc 跳过与播到结尾两条原路径保留。
- `adv/mod.rs::movie_scene_tests::movie_wiring_layer_order_and_gates_are_pinned`（源码护栏）：
  要求 movie 输入段同时含 `InputEvent::Cancel` 与 `InputEvent::Click { .. }`、含 `movie.skippable()`、
  `request_skip()` 恰好 2 处；不含 `InputEvent::Confirm` / `InputEvent::PointerCancel`。层序/tick/advance 断言未动。
- `adv/movie_scene.rs::tests`：`real_movie_table_maps_ids_and_reports_gaps`、`real_gadat100_plays_by_frame_rate_and_finishes_at_duration`、
  `real_gadat100_not_finished_before_the_last_frame_duration_and_esc_skips`、`missing_or_gap_movie_falls_back_with_error` 未改、全过。
- `title/tests.rs`：`real_title_logo_movie_only_esc_skips_and_other_input_is_swallowed` 改名
  `real_title_logo_movie_esc_skips_and_confirm_direction_are_swallowed`（只改名/文档，Esc、Ctrl、Confirm/Down 断言未动）；
  **新增** `real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc`：
  Confirm/Down/PointerCancel 不跳 → `Click` 立刻跳过（`handle_movie_input` 返回 true、`movie_active()==false`、标题四边形恢复提交）；
  `start_movie_with_skippable_for_test(0,false)` → Click 不跳、Esc 不跳、影片仍在屏 → 播完 5 s 自动收掉。
  `TitleMovie::open(0, assets, false)` 可直接构造不可跳影片（`skippable()` 为假）。

## 3. 验证（本轮实测）

见交付报告 / 本文件末尾测试输出（命令：`cargo test -p desktop --bin desktop --offline`、
`cargo test -p desktop --test behavior_evidence --offline --quiet`）。测试前按约定先清残留
`desktop.exe` / `desktop-*`；未启动任何 `GA_chs.exe` / `GA_chs_window.exe` / `desktop.exe` 游戏进程。
`behavior_evidence` 的 `no_unapproved_resource_literals` 为既有红灯（豁免），其余 21 条应通过。

## 4. 变异验证

本轮时间受限（lead 要求收尾、不做新变异），**没有执行**新增变异运行；以下是按代码推出的变异靶点（供后续复核）：

- A：`Click` 改回 `backlog_hit`（只认字）⇒ `hover_and_click_cover_the_whole_red_bar_and_click_opens_the_dialog` 第 ⑤ 条（红底空白 `x2+4` 点击不弹框）红；
- A：`backlog_highlight_rows` 的 selected 分支改回 `canvas_row_of_item(row)..+1` ⇒ `screenshot_current_page...` ⑤（期望 11..14 得 13..14）、`pointer_moved...`（期望 3..6 得 4..5）、`backlog_draws_no_red_bar...`（h=48 得 24）、`backlog_has_no_highlight...`（3 行得 1 行）红；
- A：`backlog_hover_page` 去掉 `backlog_page_rewindable` 门 ⇒ `screenshot_current_page...` ②/③（当前页 hover/点击被拒）红；
- A：`backlog_segment_at` 红底右缘写成旧行盒 584 ⇒ `hover_and_click...` ③ 的红底右缘外 560 命中 ⇒ 红；
- B：删掉 `handle_movie_input` 的 `InputEvent::Click` 分支 ⇒ 标题左键测试红；去掉 `if movie.skippable()` 门 ⇒ 不可跳过影片的 Click/Esc 断言红；
- B：删掉 ADV `handle` 的 Click 分支 ⇒ 真影片点击跳过测试（skip_requested）红；把 `skippable()` 改 false ⇒ 真影片点击段红。

## 5. 未做 / 边界

- 未做真机 GPU 截图验收（沙盒内禁止启动游戏进程；本次为输入/高亮语义，本文件测试均为无 GPU 的真字体/真 rat 几何
  + 真影片解码，未跑 `GA_SHOT_DIR` 窗口回读）；
- 影片黑边（`to_game_coords` 在画面外返回 `None` 不产生 `InputEvent::Click`）上的左键不会到达本层；原版 `0x413450`
  挂在窗口消息上。`\movie` 为 4:3 全屏时无黑边，非 4:3 影片黑边点击跳过**未做**（未改 `rt-gfx`，超出本轮范围）；
- 未改 `behavior_evidence.rs`；未改 `backlog.rs` / `RewindGate` / `adv_driver.rs` / `rt-gfx`；未 commit / push；
- 临时文件：`_tmp/fix-backlog-click-movie-skip/`（vtable 脚本、测试日志）。
