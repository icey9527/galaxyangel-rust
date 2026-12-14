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

---

## 10. 2026-12-14（第三轮）：把「只变字色」升级成 **选项那种整块高亮底**

维护者：

> 「要和**主界面那个按钮选择状态是一样的**，更类似于**选项**」
> 「如果那个区域能**变红**更好，**可能需要画图**？」

### 10.1 路线：**`pasel.t32` 贴图**（第三、四轮的历史路线 —— **第五轮已整条停用**，见 §10.6）

> ⚠ **已废弃**：这张图左端是「禁止」图标、右端是斜切尖角，九宫格怎么切都
> 不像圆角条。第五轮改成**程序化圆角矩形**（`SpriteDraw::solid`），
> 只保留它的**颜色**。本节与 §10.5 是当时的取证记录，映射函数
> `row_bar_surface` / 常量 `BAR_LEFT_CAP` 等**已删除**。

`pasel.t32`（`gadat032.pak`，375×25）就是选项选中行那条红底 —— 与
`choice` 模块的 `SEL_BAR2` **同一张资源**（复用
[`choice::SEL_BAR2_RESOURCE`]，不新增资源名字面量）。

探针实测（上一轮，`_tmp` 记录）：

| 区域 | 内容 | 能否拼 |
|---|---|---|
| `x=0..24` | 抗锯齿圆角 + 竖向高光，alpha 217 | **左帽**，只用这一份 |
| `x≈25..119` / `x≈250..349` | 纯色 `152,43,23,217`（逐像素 ±1~2 抖动） | 只有 `250..349` 用作**中段平铺源** |
| `x≈120..245` | 一道横向高光/渐变鼓包（R 从 152 爬到 254） | **绝不可**拉进中段 |
| `x≈350..375` | 亮度回升 + 10 px 斜切收尾 | **右帽** |
| `y=0` / `y=24` | alpha **255** 的不透明描边 | 上/下各 1 px，原样取 |
| `y=1..23` | alpha 217，而且**纵向是渐变**（R 152→254→152，绕 `y=12` 对称） | 第四轮起**近 1:1 逐行采样**（见 §10.5），不再「中间取一行平铺」 |

映射（`backlog::row_bar_surface`，逐像素拷贝、零插值）：

```text
列：x < 24         → 源 x
    x + 25 >= w    → 350 + (x - (w-25))     （右帽右侧对齐，斜切保留）
    其余           → 250 + ((x-24) % 100)   （100 px 周期平铺）
行：y == 0 → 源 y=0 ；y == h-1 → 源 y=24 ；其余 → 源 round(y*24/(h-1))
    （h=24 ⇒ 逐行 1:1，只舍掉与上下同色的源第 12 行；见 §10.5）
```

- 宽度不足时**截取不压缩**：`w <= 24` 取左帽前 `w` 列；`24 < w < 49` 右帽左移相接。
- **纵向不是九宫格**：第三轮曾用「中间取 `y=12` 平铺」，那正是第四轮被维护者
  否掉的「竖杆」来源（见 §10.5）。

### 10.2 几何：**整段一条、宽度恒定、高度随段**（第六轮定稿，§10.7；
> 第五轮是「每行一条、等宽」，第四轮以前是「整段一条、宽度随文字」）

`backlog::segment_bar_rects(rows, spans, DialogueLayout::BACKLOG)` →
`Vec<BarRect>`（`bar_rect_for_row` 给出单行矩形）：

| 量 | 来源 |
|---|---|
| `rows` | [`AdvScene::backlog_highlight_rows`]（悬停 = 整段；否则 = 键盘那一行） |
| 条数 | **整段恰好一条**：`rows` 里有字的行并成一条；页尾空槽 / 纯转义行（`x1 == x2`）既不画也不计高 |
| `x` | **固定 88** = 文字列起点 92 − 4（左帽柔边不压字），与文字宽度无关 |
| `w` | **固定 472** = 560 − 88（[`backlog::BAR_W`]，**唯一常量定义点**） |
| `y` | **第一个有字行**的行盒上缘 `y0 + 24·first`（`DialogueLayout::BACKLOG`） |
| `h` | **有字行数 × 行槽高 24**（1 行 ⇒ 24、3 行 ⇒ 72；不含页尾空槽） |
| 夹取 | 夹进 `BS_WIN`（`x 61..584`、`y 7..461`）；17 行 × 24 恒在窗内 |

三者皆空（无悬停、无键盘选中）⇒ 红底与字色**都不出现**。

> **红底右缘与 C 组按钮的关系（数字）**：C 组 `↰/↓/↑` 实测 `x=566`、23 宽
> （`x ∈ 566..589`，y 分别 412 / 370 / 342）。红底右缘取 **560 = 566 − 6**，
> 与三个按钮矩形**都不相交**（`bar_column_clears_the_c_group_buttons_and_stays_inside_bs_win`
> 逐行验过）。560 是**避让值**，不是文字列右界；文字列的真右界仍是
> `BS_WIN_RIGHT` = 584（`pabwin.t32` 窗口内沿），`backlog_spans` 也照旧夹到 584。
> ⇒ 仅当 40 px 大字行按 46 字节折到上限时，墨迹可能越过红底右缘最多 24 px
> （584 − 560），这是既有边界，常规 20 px 正文行（上界约 552）不会发生。

### 10.3 层序：push 顺序即层序（在文字之下）

`build_sprites` 里唯一一处：

```text
背景 → if ui_visible { BS_WIN 窗底 + C 组按钮 + ... }   （已有）
     → push_backlog_highlight_bars(..)                  （★ 本函数：每段一条红底，§10.7）
     → match text_layer_action() { … 文字画布 … }         （已有）
     → push_above_text_layers(..)  （遮罩 / 菜单 / 回跳框）
```

`rt-gfx` 逐条画、后画的覆盖先画的，所以「在文字层 match 之前 push」==
「画在字下面」。与选项框同构：选项框是 `SEL_BAR2` 贴图在下、文字画布在上；
Backlog 红底（第五轮起是 `SpriteDraw::solid` 圆角矩形，见 §10.6）同样在下。

### 10.4 测试

| 测试 | 钉住 |
|---|---|
| `segment_bar_rects_are_one_per_segment_with_a_fixed_width` | **每段一条**（§10.7）+ `w` 恒 472 + `h` = 有字行数 × 24（字面量断言，不引用常量） |
| `segment_bar_rects_do_not_count_the_blank_page_tail_slot` | 页尾空槽既不画也**不计入高度**（首个空槽在段首时同样不参与上缘） |
| `two_adjacent_segments_get_two_separate_bars` | 相邻两段 ⇒ **两条**（24 / 48），不重叠、不合并成一条 h=72 |
| `single_row_segment_still_gets_one_rounded_bar_of_height_24` | 单行段 ⇒ 一条 `472×24`、13 次 solid、四角仍圆 |
| `segment_bar_rects_are_empty_when_the_segment_has_no_text` | 空槽段不画 / 空区间不画 / 越界行无字 |
| `bar_column_clears_the_c_group_buttons_and_stays_inside_bs_win` | 17 行红底全在 `BS_WIN` 内、右缘 560 **不与 C 组按钮相交** |
| `red_bar_sprites_are_all_solid_and_never_sample_the_pasel_texture` | ★ **不再引用 `pasel.t32`**：精灵全是 `solid`、`texture == TextureId(u32::MAX)`、颜色 `(152,43,23,217)` |
| `bar_sprites_round_all_four_corners` | ★ **h=72** 时四角仍是圆的：`(x+1,y)` / `(x+1,y+71)` **无**像素，`(x+6,y)` **有**；右端同理 |
| `bar_sprites_fill_the_middle_row_edge_to_edge` | ★ 中间是实心：**h=72 时 `y+36`** 整行 472 列一个不差；上下对称 |
| `bar_sprites_use_one_big_quad_plus_two_radius_bands` | ★ 形状 = 中间 1 块（`472×60`）+ 上下各 6 行 = **13 次 solid（与高度无关）**；条带不重叠、不越界 |
| `bar_runs_clamp_the_radius_on_tiny_bars` | 零尺寸不画；矮/窄条把半径夹到 `h/2`、`w/2` 后不越界、不出负宽 |
| `backlog_hovered_segment_gets_one_equal_width_bar_per_segment` | 悬停整段 ⇒ **1 条**、宽 472、`y` = 首个有字行行盒、`h` = 有字行数 × 24（本用例 72）、13 个 solid |
| `backlog_draws_no_red_bar_without_hover_or_selection` | 无选中 ⇒ 一条都没有（几何与精灵**双通道**为空）；单行选中 = 1 条 h=24、13 个 solid；悬停整段 = 1 条、13 个 solid |
| `backlog_red_bar_sprite_is_pushed_below_the_text_layer` | **sprite 顺序**：UI 之后、文字层之前，且 push 点唯一 |
| `backlog_red_bar_render_path_uses_no_texture_at_all` | ★ 渲染路径里 `bar_src` / `bar_tex` / `ensure_bar_source` 已彻底消失 |

变异（逐条变红，实测输出见交付报告）：纵向中间行恒取 `y=12`（竖杆）/ 宽度按
文字拟合 / 高度 24→28 / `BAR_RIGHT` 560→584（压按钮）/ `backlog_highlight_rows()`
落空时兜底 `0..1` / 圆角内缩恒 0（直角）/ 半径 6→8（solid 次数 13→17）/
悬停音改成「一动就响」/ 把红底 push 挪到 `match` 之后。

### 10.5 2026-12-14（第四轮）：维护者说「**太丑了**」—— 红底改**每行一条、等宽、原生圆角**

维护者拿真机截图：

> 「**太丑了**，还有这个**框框为什么要限定大小**啊，**全都用同一种大小**，
> 然后**圆角**不就行了」

截图里红底是**一整条跨 3 行**的长条（名字行 + 2 行正文），三个症状：

1. 宽度**按该段文字宽度拟合**（宽窄随文字变）；
2. 端帽（`pasel.t32` 的圆角 + 竖向高光，按 **25 px 高**设计）被**纵向平铺 3 行**
   ⇒ 两端各拉出一根竖直「杆」，看着像拖拽手柄；
3. 有一行文字右边超出红底（分段宽度与文字宽度没对齐）。

修法（本轮）：

| 项 | 第三轮 | 第四轮 |
|---|---|---|
| 条数 | 整段 1 条 | **每行 1 条**（`segment_bar_rects`） |
| 宽度 | 段内文字并集 ± 4 | **固定 472**（`BAR_X` 88 → `BAR_RIGHT` 560） |
| 高度 | 段高 + 2+2 | **行槽高 24** |
| 纵向采样 | 首/末行取 `0`/`24`，**中间恒取 `12`**（竖杆） | **近 1:1**：`round(y*24/(h-1))`；`h=24` ⇒ 舍掉源第 12 行 |
| 右缘 | `BS_WIN_RIGHT` 584（压 C 组按钮） | **560**（避让按钮 566，留 6 px） |
| 端帽 | 纵向平铺 | **只在原生比例下使用**（横向仍是左帽 24 + 平铺 + 右帽 25，不拉伸） |

- 端帽纵向采样用的是**哪些行**：`h=24` 时 `y=0..11 → 源 0..11`、
  `y=12..22 → 源 13..23`、`y=23 → 源 24`；**被舍掉的是源第 12 行**。
  依据是实测：源第 11/12/13 行同色（`152,43,23`，纵向渐变平台），
  舍掉它视觉无损，且舍完后最长「整行相同游程」= 2（未舍是 3），
  满足「不存在连续 3 行完全相同」这条判据。
- 相邻两行圆角之间**没有**出现难看锯齿，所以**没有**做「每行内缩 1 px」：
  离线用真实 `pasel.t32` 像素按本映射叠了 4 行（`_tmp/fix-redbar-shape/preview_real.png`），
  行与行之间是端帽自带的 1 px 亮描边相接，左帽圆角处只有 1 px 的透明缺口，
  视觉上就是「一条一条的圆角条」，不需要再改几何。
- 颜色/文字高亮不变：`choice::SELECTED_COLOR_INDEX` 的字色 + `pasel.t32` 的底。

### 10.6 2026-12-14（第五轮）：**`pasel.t32` 根本不能用** —— 改程序化圆角矩形

第四轮把这张图的真实像素按生产映射离线叠出来看（`_tmp/fix-redbar-shape/preview_real.png`）：

* **左端是一个「禁止」图标**（圆圈 + 斜杠）；
* **右端是斜切尖角**（不是圆角）；
* 中间是纯色 `152,43,23`。

⇒ 无论怎么切片都不像圆角条。维护者原话：「**圆角不就行了**」。所以本轮
**彻底不用 `pasel.t32` 的形状**，只保留它的**颜色**。

#### 形状：程序化圆角矩形（`SpriteDraw::solid`）

`backlog::bar_runs(rect)` 把一条 `472×24` 的红底拆成实心色带：

```text
y ∈ [r, h-r)   → 1 次 solid，整宽 472              （h-2r = 12 行）
y ∈ [0, r)     → 每行 1 次，宽 472 - 2*inset(y)
y ∈ [h-r, h)   → 同上，按镜像 y' = h-1-y 取内缩
```

**绘制次数：`1 + 2*r` = 13 次/条**（半径 6）—— ★ 与高度无关，见 §10.7
（逐行画满 24 行要 24 次，所以采用「中间一整块 + 两端逐行」这个推荐形状）。

#### 圆角半径与内缩算法

* `BAR_RADIUS = 6`：**审美选择，不是逆向常数**（原版没有 Backlog 高亮）。
  依据：行槽高 24 ⇒ 半径 = 高的 1/4 时四角合拢成一枚胶囊；6 px 在 640×480
  的 1:1 舞台上就是 6 个物理像素。
* 内缩 `inset(dy) = ceil(r - sqrt(r² - (r - dy)²))`，`dy` = 该端第几行（0 起）。
  **整数内缩、不引入浮点抗锯齿**：`ceil` 保证弧线只往里收，不会有某行
  比圆弧还宽把四角顶出去。半径 6 时的内缩序列：`6, 3, 2, 1, 1, 1`
  （两端镜像）。
* 半径先夹到 `min(h/2, w/2)`：矮条/窄条不会算出负宽（`bar_runs_clamp_the_radius_on_tiny_bars`）。

#### 颜色来源

`BAR_FILL_RGBA = [152, 43, 23, 217]` —— **取自 `pasel.t32` 纯色区实测值**
（源 `x ∈ [250,350)`、`y = 12` 一带的众数，±1~2 抖动），不是拍脑袋挑的红。
既然不再读资源，这 4 个字节就是一行常量 + 注释出处；若要跟着资源变，
得先把「源图纯色区均值」变成构建期产物，本轮不做。

#### 文字对比度（`choice::SELECTED_COLOR_INDEX` = 索引 4 = `(255,255,0)`）

WCAG 相对亮度：黄字 `L = 0.9278`，红底 `L = 0.0847`（`152,43,23`）
⇒ **对比度 ≈ 7.26 : 1**。

红底 alpha 是 217，实际压上的是合成色，按背景两头估算：

| 底下垫的 | 合成后底色 | 对比度 |
|---|---|---|
| 黑（Backlog 窗底最深的情况） | `(129,37,20)` | **8.86 : 1** |
| 中灰 | `(148,56,39)` | **6.85 : 1** |
| 白（最亮极限） | `(167,75,58)` | **5.28 : 1** |

⇒ **够用**：最亮极限也有 5.28:1，高于 WCAG AA 正文 4.5:1，离 3:1 的
「大字/图形」下限更远。**本轮不改颜色**；若将来要和原版选项行完全一致，
可以再核一次原版 `\c(4)` 在真实 `pasel.t32` 上的观感，但没有可证据支持
「必须换成别的颜色」。

#### 测试（新增/改写）

| 测试 | 钉住 |
|---|---|
| `red_bar_sprites_are_all_solid_and_never_sample_the_pasel_texture` | ★ 源码里不再有 `SEL_BAR2_RESOURCE` / `row_bar_surface`；精灵全是 `solid`、`texture == TextureId(u32::MAX)`；颜色 = `(152,43,23,217)` 字面量 |
| `bar_sprites_round_all_four_corners` | ★ 四角切断/圆角起点（左右 × 上下） |
| `bar_sprites_fill_the_middle_row_edge_to_edge` | ★ `y=12` 整行实心 + 上下对称 |
| `bar_sprites_use_one_big_quad_plus_two_radius_bands` | ★ 13 次 solid、条带不重叠、不越界 |
| `bar_runs_clamp_the_radius_on_tiny_bars` | 退化尺寸不越界、不出负宽 |
| `backlog_red_bar_render_path_uses_no_texture_at_all` | ★ 渲染路径不再持有任何源图/贴图状态 |

改动落点：`backlog::{BAR_RADIUS, BAR_FILL_RGBA, BarRun, bar_runs, bar_sprites}`，
`AdvScene::{backlog_bar_sprites, push_backlog_highlight_bars}`；
**删掉** `row_bar_surface` / `BAR_LEFT_CAP` / `BAR_FLAT` / `BAR_RIGHT_CAP` /
`BAR_TOP_ROW` / `BAR_BOTTOM_ROW` / `BAR_NATIVE_H` 与 `bar_src` / `bar_src_tried` /
`bar_tex` / `ensure_bar_source`。
选项框（`choice`）里 `SEL_BAR2` 仍照原版用这张贴图（`0x42803B`），**未动**。

### 10.7 2026-12-15（第六轮）：维护者定稿「**整段一个圆角条**」（方案 B）

第四轮的「每行一条」与第五轮的「固定 472 宽」被维护者合并成一条定稿口径：

> 「**整段一个圆角条**」

于是 `segment_bar_rects` 从「`rows` 里每行各一条」改回「**整段恰好一条**」，
但**保留**第五轮的等宽决策 —— 两条决策分工明确：

| 维护者要的 | 落在哪 |
|---|---|
| 「全都用同一种大小」 | **宽度**恒 `BAR_W` = 472（`BAR_X` 88 → `BAR_RIGHT` 560） |
| 「整段一个圆角条」 | **条数**恒 1（不再每行一条） |
| （随之而来） | **高度随段变**：`h = 有字行数 × 行槽高 24` |

#### 几何（唯一的定义点：`backlog::segment_bar_rects`）

| 量 | 值 | 来源 |
|---|---|---|
| 条数 | 1（整段并成一条） | 维护者定稿 |
| `x` | `BAR_X` = 88 | 文字列 92 内缩 4 |
| `w` | `BAR_W` = 472 | **恒定，不随文字变** |
| `y` | 段内**第一个有字行**的行盒上缘 `36 + 24·first` | `bar_rect_for_row(first)` |
| `h` | `24 × (last_text − first_text + 1)` | 有字行跨度；段内无空行 ⇒ 即「有字行数 × 24」 |

#### 空槽怎么排除（本轮关键）

环缓冲每页是 `[名字行][正文…][页尾空槽]`，空槽的 `span` 退化成 `(92, 92)`
⇒ `x2 > x1` 不成立 ⇒ **既不当上缘锚点、也不计入高度**。
若把空槽算进去，一条 2 行段就会多撑 24 px（红底比字长出小半截）。
段内不会出现内部空行（`Backlog::visible_segments` 就是以空槽为界切段），
所以「跨度」与「有字行数」在生产数据上恒等；实现取**跨度**是为了
万一将来段内出现空行，也不会把最后一个有字行漏在红底外面。

#### 绘制次数与形状

一条红底仍是「中间一整块 + 上下各 6 行逐行内缩」= **13 次 `solid`，
与高度无关**（`h=24` 是 13 次，`h=72` 也是 13 次；逐行画满 3 行段才是 72 次）。
中段整块 = `472 × (h − 12)` ⇒ `h=72` 时是 `472×60`，从 `y + 6` 开始。
半径仍 `BAR_RADIUS = 6`、仍夹到 `min(h/2, w/2)`；颜色、右缘 560、
层序（文字之下）、「无选中不画」**全部不变**。

#### 测试（本轮改写/新增）

| 测试 | 钉住 |
|---|---|
| `segment_bar_rects_are_one_per_segment_with_a_fixed_width` | 3 行段 ⇒ **1 条**、`w` 472、`y=36+24·first`、`h=72`；单行段 ⇒ 1 条 h=24；**段尾空槽不算高** |
| `segment_bar_rects_do_not_count_the_blank_page_tail_slot` | 空槽不计高（`h=48` 而非 72）；空槽在段首也不当上缘 |
| `two_adjacent_segments_get_two_separate_bars` | 相邻两段 ⇒ 两条（24 / 48）、不重叠、也不合并成一条 h=72 |
| `single_row_segment_still_gets_one_rounded_bar_of_height_24` | 单行段 4 个几何值是字面量、13 次 solid、四角仍圆、`y=12` 整行实心 |
| `backlog_hovered_segment_gets_one_equal_width_bar_per_segment` | 场景级：悬停 3 行段 ⇒ 1 条 h=72、13 个 solid |
| `bar_sprites_round_all_four_corners` / `bar_sprites_fill_the_middle_row_edge_to_edge` / `bar_sprites_use_one_big_quad_plus_two_radius_bands` | 像素判据全部改到 **h=72** 上验（四角 / `y+36` 整行实心 / 13 次、中块 472×60） |

变异（实测见交付报告）：

* `h` 改回「整段行数（含页尾空槽）」⇒ 上表前两条红；
* 改回「每行一条」⇒ `backlog_hovered_…` 与 `backlog_draws_no_red_bar_…` 红。

---

## 11. 悬停音：照主界面 `SetFocus` 的口径

- 主界面按钮：`SetFocus`（`0x62093A70`）才 `PostMessageA(hwnd, 0x484A, 0, 0)`
  → `PlaySysSE(0)`（`ses_0001.wav`）；`KillFocus`（`0x62093AE0`）**不发**
  （`docs/97` §1.3(1)(4)）。即
  [`rt_rat_scene::buttons::FocusChange::should_play_hover`]：
  「新获得焦点」才响，「焦点没变 / 变空」不响。
- Backlog 的段不是按钮、没有 `CanFocus` 链，所以把「焦点」落到**段号**上：
  [`rewind::hover_enters_segment(previous, current)`] ——
  `None → Some(x)` 或 `Some(a) → Some(b)`（`a != b`）⇒ 响一次；
  同段内换行、移出文字 ⇒ 不响。
- 播放入口 [`crate::audio::sys_sfx::SysSfx::play_hover`]（`se_id = 0`），与
  `menu` / `title` 走同一个命名入口，`play_counts()` 分得清三路。
- 计数 [`AdvScene::backlog_hover_sounds`] 记「决定要响」的次数：`SysSfx` 在单测里
  常常是 `None`，听感不可断言 —— 计数让「跨段才响一次」可测，另有一条用
  `SysSfx::open_with(Err(..))` 的静音音效对账「真的只走了悬停入口 2 次」。

测试：`backlog_hover_sound_fires_only_when_entering_another_segment`
（进入 = 1 次；同段内移动仍 1；移出文字仍 1；进入另一段 = 2；`play_counts() == (2,0,0)`）。
