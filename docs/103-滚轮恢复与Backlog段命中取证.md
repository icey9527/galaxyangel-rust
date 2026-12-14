# 103 · 滚轮恢复 / Backlog「段」高亮与字范围命中（2026-12-14 第二轮）

维护者这一轮的原话（逐字）：

> 首先是**滚轮没法触发 backup（Backlog）了**，还有我说的是，**在滚轮滚动这个界面的时候，
> 不触发跳转的光标**，明白吗？**不是说不触发滚轮**吗？还有，现在这个文字变色这个光标
> 怎么是**选中之后才行**的？这怎么**只有一句**啊，**要分成段**啊，还有**可点击空间太多了**吧，
> 我点击就旁边的两个按钮，结果都判断跳转了，能不能**用字来做判断**，也不是字吧，
> 就是**字的范围里面**吗？**字和字中间也是可以点的**，就是选中状态，选中状态指的是
> **鼠标拖拽到这个上面之后**，但是**同时不是不触发滚轮**，**刷滚轮的时候是没有这个状态的**，
> 就是**普通拖拽的时候**，它是会有一个**待点击状态**，就和主界面那个按钮选择状态是一样的，
> 明白吗？**更类似于选项**

拆成四条：R1 滚轮恢复、R2 滚轮不产生悬停态、R3 高亮按段、R4 命中按字的范围。

---

## 1. R1：滚轮照旧（推翻上一轮的「不触发」）

### 1.1 上一轮错在哪

上一轮把「还有滚动，为什么会触发？」读成「滚轮不该有反应」，于是
`InputEvent::Wheel { .. } => {}`。实际维护者指的是 **R2**（滚动时不该出现待点击态）。

### 1.2 机器码链条（成立，且从未被推翻）

```asm
.rdata 0x004D4640  →  0x0042BA70      ; 滚轮消息表第 0 项
0x0042BA84  add  ecx, 0x3538          ; this = 场景 + 0x3538
0x0042BA8A  call 0x423970             ; ← 滚轮分派（ecx = ADV 场景）
```

`sub_423970` 内部：

```asm
0x00423970  mov  eax, [ecx+0x130]     ; ADV 状态
0x00423976  add  eax, -5 / cmp eax, 0xb / ja 0x4239B2   ; 只处理状态 5..16
0x004239A5  cmp  word [esp+8], 0
0x004239AB  jl   0x4239B2             ; 只认 zDelta >= 0（往上滚）
0x004239AD  call 0x425BA0             ; ← ToggleBacklog（没开就开）
0x0042398D  cmp  word [esp+8], 0      ; （已开的那一路）
0x00423995  call 0x425970             ;   上滚 = 上翻一行
0x0042399D  call 0x425A70             ;   下滚 = 下翻一行
```

上一轮引用的 `[scene+0x31D8]` / `[scene+0x31D4]` 无写入点只否掉了**共用滚动引擎**
`0x418180 → 0x44DFA0` 那一条路，**没有**否定 `0x423970` 这张独立消息表；
维护者实机也证明它生效（「滚轮没法触发 backup 了」本身就是回归报告）。

### 1.3 落点

`apps/desktop/src/modes/adv/mod.rs::handle` 的 `InputEvent::Wheel { delta }`：

- `delta > 0`：未打开 ⇒ `open_backlog()`（同一套四道闸门）；已打开 ⇒ `backlog.prev()`
- `delta < 0` 且已打开 ⇒ `backlog.next()`
- 步数 `delta.unsigned_abs().min(20)`（与上一轮之前一致）

---

## 2. R2：滚轮**不许**产生「待点击/悬停」态

### 2.1 两个独立的量

| 字段 | 含义 | 谁能写 |
|---|---|---|
| `AdvScene::hover_page: Option<u32>` | 指针停在**哪一段**（段号） | **只有** `InputEvent::PointerMove` |
| `AdvScene::kb_page: Option<u32>` | 键盘选中行**当时**所在段 | open / 上下键 / 点击 / 滚轮钉回 |

`Wheel` 分支里**唯一**允许的动作是 `self.hover_page = None;`（清掉），
永远不调用 `backlog_hit`。这就是「刷滚轮的时候没有这个状态」的那一行。

### 2.2 段号（不是行号）是关键

段号来自 `backlog::Backlog::slot_page`（每个环槽一条 `u32`，只增不减）。
滚轮只动 `read` 游标 ⇒
- 若拿「窗口行号」当身份，滚完就指到别的段；
- 拿「段号」当身份，滚完还是同一段（段被滚出窗口时**整段不亮**，而不是落到隔壁段）。

### 2.3 键盘光标钉回同一段

滚轮/PageUp/PageDown 每翻一格都走
`backlog_anchor()` → `prev()/next()` → `restore_backlog_anchor()`：
记下「段号 + 段内相对位置」，翻完按新窗口把光标放回**同一段的同一位置**。

---

## 3. R3：高亮按**段**（一页），不是一行

### 3.1 「行 → 页」映射怎么建

`Backlog` 新增两条并行字段：

| 字段 | 作用 |
|---|---|
| `slot_page: Vec<u32>` | 与 `slots` **同下标**，记录该槽属于第几段 |
| `page_seq: u32` | 下一段的编号，`push_page_inner` 收尾时 +1，**永不复用** |

- `push_line_styled` 写入时盖章：`slot_page[write] = page_seq`
- `push_page_inner` 的页尾空槽也盖本页章（空槽没有字，永不亮/不可点，但保持段连续）

由此得到：

- `page_of_visible_offset(offset)` —— 第 `offset` 个可见行属于哪一段
- `visible_segments(&blank)` —— 可见窗口切成 `(段号, 首槽项, 尾槽项)`，**空槽剔除**
- `segment_of_page(&blank, page)` —— 反查

> 为什么不用 `snapshots`（页快照的 `row_ordinal`）当段的来源：
> `push` / `push_line` 不存快照，但它们的行在画面上照样成段；
> 拿快照当来源，这些行就「没有段」⇒ 悬停上去不变色。

### 3.2 高亮范围

`adv_text::canvas_row_range_of_items(lines, first_item, last_item, dl)`：
按与 `body_lines_with_layout` **同一个折行循环**把槽项区间换成画布行区间
（`[第一个有字的行, 该页最后一个有字的行)`，不含页尾空槽）。

颜色仍复用 `choice::SELECTED_COLOR_INDEX`（`Font.tbl` 第 4 项 = `0x00FF_FF00`），
**没有新造颜色**；语义等同「选项被选中」。

---

## 4. R4：命中范围 = **字的范围**

### 4.1 度量口径（与绘制**同源**）

新增 `adv_text::body_row_spans` / `row_spans`，逐字复刻 `draw_body_lines_typed`：

```text
x = dl.x as i32
for ch in 该行所有字符:
    x += (f.advance(ch) * DRAW_SCALE).round() as i32
```

其中 `f` 是**该行选中的字体**（大字行走 `big`，其余走 `font`）——
与绘制逐行选字体的规则是同一段代码。

- 复用现有能力：`fmt_font::SystemFont::advance(ch) -> f32`（`crates/fmt-font/src/font.rs:243`）。
- **没有**用 `SystemFont::measure()`（`font.rs:341`）：它是 `Σ advance` 后**整段向上取整**，
  而绘制是**逐字取整再累加**，半角字多时会差几像素 —— 恰好就是
  「点字尾点不到 / 点空白却选中」那种症状。
- 右边界再夹到 `backlog::BS_WIN_RIGHT`（`BS_WIN` 右边 584）：40 px 大字的行按 46 **字节**
  折行会比窗口还宽，不夹就会伸到窗口外压住 C 组按钮。

### 4.2 命中矩形最终形状

```
每行： x ∈ [92, min(92 + Σ逐字advance, 584))     y ∈ [36+24k, 36+24k+24)
段  ： 该段所有有字的行的并集（名字行 + 正文各行）
```

- 字与字**中间仍可点**（矩形连续，不按字形 ink 挖洞）
- 行尾右侧空白、行间空隙、窗左边距、末行之下、空槽 ⇒ **不选中、不弹框、不推进**
- 没有字体（部署缺 simhei）⇒ 一个像素都不画 ⇒ 没有任何可点范围（`backlog_spans` 返回空）

### 4.3 与 C 组按钮的关系（维护者「点旁边两个按钮都跳转了」的根因）

| 矩形 | 来源 | 实测 |
|---|---|---|
| C 组 `↑` | `Adv.tbl[21]` = `pabtn22.t32` 的 `dest` | `x=566, y=342`（`w×h` 由 T32 头给出） |
| C 组 `↓` | `Adv.tbl[22]` = `pabtn23.t32` 的 `dest` | `x=566, y=370` |
| **旧**行盒 | `x ∈ [92, 584)`、`y = 36 + 24k` | 第 12 行 `y=324..348`、第 13 行 `348..372` |
| **新**行盒 | `x ∈ [92, 92+字宽)` | 英文/短行只到 122–152，够不到 566 |

⇒ 旧行盒与按钮矩形**本来就重叠**（`x=566..584` 同时属于两者）。
修法两层：① 命中改成字的范围（大多数行根本到不了 566）；
② `handle_backlog_rewind` 的 `Click` **先按钮、后文字**——
命中按钮就吃掉这次点击，绝不落到文字命中。

按钮与文字之间的空白：既不是按钮、也不是字 ⇒ 什么都不做
（测试 `backlog_bottom_bar_button_pages_instead_of_jumping` 的反证段）。

---

## 5. 悬停 vs 键盘选中：**两个量**，不是同一个

| 状态 | 范围 | 写入点 |
|---|---|---|
| `hover_page` | **整段**（待点击态，等同主界面按钮的 hover） | 只有 `PointerMove`（+ 滚轮/离开画面清空） |
| `rewind.selected_row` + `kb_page` | **单行**（键盘光标，跳转落点） | 上下键 / 点击 / 打开 Backlog |

为什么**不合成一个量**：

1. 合成之后「键盘选中」与「鼠标悬停」只能二选一地表达 ——
   而维护者明确「拖拽进来才有待点击态」「和主界面按钮一样」；
2. 合成之后滚轮翻页会让那个量「不变但内容滚了」⇒ 高亮指到别的段
   （`wheel_scroll_keeps_the_highlight_pinned_to_its_page` 钉住的就是这条）；
3. 键盘光标保持**逐行**，上一轮钉住的
   `backlog_highlight_is_visible_on_open_and_follows_the_arrow_keys` 与
   `backlog_highlight_lands_on_the_wrapped_canvas_row` 语义完全不变
   （悬停为 `None` 时高亮就是那一行）。

高亮取值：`hover_page` 有值 ⇒ 整段；否则 ⇒ 键盘那一行。

---

## 6. 测试与变异

| 测试 | 钉住 |
|---|---|
| `wheel_up_opens_backlog_and_wheel_down_scrolls_it` | R1：上滚开/上翻、下滚下翻、不许推进台词 |
| `wheel_never_creates_a_hover_state` | R2：PointerMove 才有悬停；滚轮清掉且照旧翻页 |
| `pointer_over_a_page_colors_every_row_of_that_page` | R3：整段变色 + 段边界不越界 |
| `pointer_right_of_the_text_does_not_select` | R4：行尾空白/左边距/末行之下不选、不弹框、不推进 |
| `click_between_two_glyphs_still_hits_the_segment` | R4：`[x1,x2)` 逐像素连续（字缝可点、两侧不中） |
| `wheel_scroll_keeps_the_highlight_pinned_to_its_page` | 滚轮后高亮仍在**同一段、同一句话**上 |
| `backlog_bottom_bar_button_pages_instead_of_jumping` | 按钮优先，点按钮=翻页、不弹回跳框 |
| `visible_segments_group_one_page_and_skip_the_separator_slot` | 段划分与页尾空槽剔除 |

变异验证（逐条变红，见交付报告）：`Wheel` 改回空实现 / 删 `hover_page = None` /
悬停只亮段首行 / `row_at` 退回整行宽条（两条）/ `restore_backlog_anchor` 变成空操作 /
删按钮优先 / `slot_page` 不再盖章。

---

## 7. 附带修正

`selected_color_rows`（测试辅助）原先按 **RGB 全等**找选中色，但
`Canvas::blend` 存的是**预乘 alpha**（`dst.rgb = color * a / 255`），覆盖率 < 255 的
字形像素存下来是 `color * a / 255`。实测「行0」那一行恰好没有一个覆盖率 = 255 的
像素，于是「整段变色」被误判成漏一行。现在先按 alpha 除回去再比（±1 容差）。

---

## 8. 台账（`behavior_evidence.rs`）为什么**本轮没改**

`apps/desktop/tests/behavior_evidence.rs` 的两条门禁测试
（`behavior_locations_are_real` / `scanned_sites_are_all_registered`）核对的是
**`read_lines_at_head()`** —— 也就是 **HEAD 的源码行**，不是工作区。

本会话被明确要求**不许 commit**，所以：

- 若在工作区把 HEAD 那条「ADV：滚轮 → 不改变任何状态」改成新措辞，
  它的 `location`（`mod.rs:3558`）与 HEAD 的 `InputEvent::Wheel` 对不上 ⇒ 门禁红；
- 若不改，台账比代码晚一轮 —— 这**正是上一轮留下的状态**，也必须如实标注。

⇒ 本轮**不动台账**，把「提交那一轮要逐字替换的三条」记在这里：

1. **替换** HEAD 里那条 `what: "ADV：滚轮**不改变任何状态**…"`（`location` 保持在 HEAD 的
   `apps/desktop/src/modes/adv/mod.rs:3558`，因为门禁按 HEAD 行号核对），新措辞：

   ```text
   what: "ADV：滚轮 → 未开 Backlog 时上滚打开（`sub_423970` `0x4239AD call sub_425BA0`），
          Backlog 内上滚上翻一行（`sub_425970`）、下滚下翻一行（`sub_425A70`）；
          任何情况下都不推进台词、不产生悬停态"
   evidence: Evidence::MachineCode {
       doc: "103-滚轮恢复与Backlog段命中取证.md",
       line: 40,
       addr: "0x425BA0",
   }
   ```

2. **新增**（悬停）：
   ```text
   what: "ADV/Backlog：`PointerMove` 落在某段文字范围内 → 该段整段进入「待点击」态"
   evidence: Evidence::Unverified { reason: "原版没有 Backlog 悬停高亮……见 docs/103 §2" }
   location: 提交那一轮的 `handle_backlog_rewind` 里 `InputEvent::PointerMove { x, y } => {` 行
   ```

3. **新增**（按钮优先）：
   ```text
   what: "ADV/Backlog：左键先过 C 组按钮命中，未命中才按「字的范围」选中并弹回跳框"
   evidence: Evidence::Unverified { reason: "…C 组 ↑ 的 dest x=566,y=342 与旧行盒重叠，见 docs/103 §4.3" }
   location: 提交那一轮的 `handle_backlog_rewind` 里 `if self.handle_button_click(x, y)` 行
   ```

⚠ 提交那一轮还必须把 `LEDGER_BASELINE_COMMIT` 一起推进，否则「基准」仍指向旧的台账快照。

---

## 9. 2026-12-14（第二轮）：**没有选中就没有光标** + 空白点击的调用链核对

### 9.1 Q1 结论：点 Backlog 空白**不会**推进台词，也不会关窗（但必须吞掉）

维护者「点错了 ⇒ 光标是默认的」里，「点错了」被拆成两件事分别核对：

| 猜测 | 实测（`8d86322`） |
|---|---|
| 点空白 ⇒ 落回原版推进分支 ⇒ **推进台词** | **不成立**。`advance_from_input` 首行 `if self.in_backlog \|\| self.choice.is_some() { return; }` 直接挡掉 |
| 点空白 ⇒ **关掉 Backlog** | **不成立**。关闭只走 `Cancel` / C 组 ↰（`close_backlog`），与 `Click` 无关 |
| 点空白 ⇒ 选中/弹框变了 | **不成立**。`b8962c8` 起 `backlog_hit` 落空即 `return true`（吞掉） |

⇒ 调用链（`modes/adv/mod.rs`）：

```text
handle → if in_backlog && handle_backlog_rewind(event) { return; }   // ①
       → Click: handle_button_click(..) / advance_from_input()        // ②③
advance_from_input: if self.in_backlog { return; }                    // ④ 兜底门禁
```

所以「点错」的可观测症状其实是**高亮一直停在默认位置**（见 §9.2），不是脚本推进。
即便如此，① 仍然必须 `return true`：否则同一次点击会被 ① 与 ③ 各判一次按钮命中，
且「Backlog 是模态层」只剩 ④ 一道兜底。`click_on_blank_inside_the_backlog_advances_nothing`
直接断言 `handle_backlog_rewind` 对空白点击返回 `true`（变异回 `false` ⇒ 红）。

### 9.2 Q2：选中状态改成 `Option`（`selected` + `anchor`）

| 量 | 位置 | 谁写 |
|---|---|---|
| `RewindState::selected: Option<usize>` | 键盘显式选中行 | 第一次 ↑/↓、点击文字、滚轮钉回 |
| `RewindState::anchor: Option<usize>` | 键盘起点 = 最新一处**有字**行 | `open_backlog` 的 `arm_at_newest`，**不点亮** |
| `AdvScene::hover_page: Option<u32>` | 指针悬停段 | 只有 `PointerMove` |

高亮 = `hover_page`（整段）优先；否则 `selected`（单行）；**两者都 `None` ⇒ 不画高亮**。

- 打开 Backlog：`arm_at_newest` 只记起点 ⇒ 屏幕零选中色；
- 第一次按 ↑/↓：`selected = anchor`（方向不参与），之后才逐行移动；
- 回车：`selected == None` ⇒ **不弹回跳框**（但仍吃掉事件，模态层不许穿透）；
- `Esc` / 关窗 / 回跳完成：`reset()` 同时清 `selected` / `anchor` / 弹窗。

三处「语义变更」（**不是删断言**，旧的「打开即高亮」被就地改成「打开无高亮」）：
`select_last_lands_on_the_last_line_with_text` →
`arm_at_newest_marks_the_start_without_lighting_it`；
`backlog_highlight_is_visible_on_open_and_follows_the_arrow_keys` →
`backlog_has_no_highlight_on_open_and_the_first_arrow_lights_the_newest_line`；
`opening_the_backlog_puts_the_selection_on_the_newest_line` →
`opening_the_backlog_leaves_no_selection_and_arms_the_newest_line`。

### 9.3 台账（提交那一轮补）

除 §8 那三条外，**再加一条**（位置取提交那一轮的真实行号）：

```text
what: "ADV/Backlog：没有指针悬停、也没有键盘选中时**不画任何高亮**；
       第一次按 ↑/↓ 才点亮「最新一处有字行」；没有选中时回车不弹回跳框"
evidence: Evidence::Unverified { reason: "原版没有 Backlog 回跳/高亮，纯 enhancement，见 docs/103 §9" }
location: 提交那一轮的 handle_backlog_rewind 里 `InputEvent::Confirm => {` 行
```

同时推进 `LEDGER_BASELINE_COMMIT`。
