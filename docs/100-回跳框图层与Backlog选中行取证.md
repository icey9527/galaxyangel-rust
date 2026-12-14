# 100 — Backlog 回跳框的图层顺序、选中行变色与回跳检查清单

> 维护者实测报告三条（2026-12-14）：① 回跳弹窗被自己的压暗层盖住；② 选中行要像选项一样变色；
> ③ 「感觉跳转有 bug」。
>
> 本文记录这三条的取证结论、修法与证据等级。涉及的 `sub_*` 符号**全部是既有符号**
> （`sub_6208BC20` / `sub_6208DA00` / `CGObj::Render` / `CPRMObj::Open`），本轮没有新识别符号；
> 新增的只有**实测常数值**（下表）与本方测试名。

---

## 1 ① 压暗层盖住弹窗 —— 根因是**按对象下标画**，而原版按**文件头 `+0x08` 优先级**画

### 1.1 实测值（直读容器，非猜测）

工具：`_tmp/fix-rewind-visual/prio.py`（复用 `tools/probe_rat.py` 的只读 pak 流式读取）。

| `.rat` | 对象 | 文件 | 文件头 `+0x08` | 十进制 |
|---|---|---|---|---|
| `pdscr04.rat`（我方回跳框） | obj0 | `pdbase.t32` | `0x0000F001` | 61441 |
| `pdscr04.rat` | obj1 | `pdbtn00.t32` | `0x0000F100` | 61696 |
| `pdscr04.rat` | obj2 | `pdbtn01.t32` | `0x0000F100` | 61696 |
| `pdscr04.rat` | obj3 | `pdmes04.t32` | `0x0000F100` | 61696 |
| `pdscr04.rat` | **obj4** | **`pdeff00.prm`** | **`0x0000F000`** | **61440** |
| `pdscr00.rat`（原版「退出游戏」） | 同上，逐值相同 | | | |

`.rat` 自身头 `+0x10` 的 `priority` = `0xF001`（= 61697，`probe_rat.py` 打印值一致），
两只框都一样。

### 1.2 排序规则（机器码，[A]）

| 环节 | 机器码 | 事实 |
|---|---|---|
| 对象容器 | 红黑树，节点键 = `CGObj*` | MSVC `std::_Tree` 实例（`docs/re_map/01-summaries/Iks2DGrp.md` 0x6208AEA0） |
| 比较器 | `sub_6208BC20`（`Iks2DGrp.dll`，63 B） | `mov eax,[ecx+0Ch]` / `cmp eax,edx` / `jnb` ⇒ **升序**；相等再 `cmp` `[ecx+2Ch]`（有符号）；再相等比指针 |
| 渲染 | `sub_6208DA00` | 从 `_Myhead->left` 起树中序 → 每个对象 `vtable+0x38`（`CGObj::Render`，无 depth test） |
| `.t32/.tbm` 的 `+0x08` | `CGObj::Open` | 贴图头 `+0x08` → `CGObj+0x0C` |
| `.prm` 的 `+0x08` | `CPRMObj::Open` `0x62091970` | `this->right |= *(v5+4)`（`+0x04` → `CGObj+0x08`）、`this->bottom = *(v5+8)`（`+0x08` → `CGObj+0x0C`）；`this` 是 `tagRECT*` |

⇒ **`.prm` 头 `+0x08` 与 `.t32` 头 `+0x08` 是同一个量纲**（都写进 `CGObj+0x0C`，同一个比较主键），
不存在「量纲不同」的问题。`.rat` 对象数组下标**不参与**排序。

### 1.3 结论

`pdeff00.prm` = `0xF000` **低于** `pdbase.t32` = `0xF001` ⇒ **压暗层最先画，垫在最底下**。
所以原版「退出游戏」框是：四周压暗（压暗层在底）→ 底板 → 按钮 → 文字。
我方原先按 `plan_frame_with_prm(..).visible_quads()` 的顺序（= 对象下标）画，`pdeff00.prm` 是 obj4
⇒ **最后画 ⇒ 连框一起压暗** —— 与维护者的观察完全一致。

### 1.4 修法（最小、局部、不动 title/menu）

`apps/desktop/src/modes/adv/rewind_dialog.rs`

1. `DialogScene` 新增 `priorities: BTreeMap<String, u32>`（贴图名小写 → 文件头 `+0x08`）：
   `.t32/.tbm` 取 `fmt_image::Header::priority`，`.prm` 取 `collect_prms` 顺带回来的 `prm.aux`
   （**同一份** `+0x08`，不是第二套判据）。
2. `sprites()` 改成 `(优先级, 提交序号, SpriteDraw)` 三元组，`sort_by_key` 后输出 ——
   与已验收的 `title/state.rs::push_scene_sprites` **同一套**。
3. 同优先级时按提交顺序（原版次键 `obj+0x2C` 未逆向，`docs/98` §5 已标注为**约定**）。

**只改回跳框这一处**；`title` / `menu` 的绘制顺序一个字都没动。

---

## 2 ② 选中行变色 —— 复用选项的**色号常量**

### 2.1 选项高亮是什么机制

`apps/desktop/src/modes/adv/choice.rs`（`docs/32` §2/§7，机器码 `0x42803B` / `0x428183` / `0x4281DF`）：

| 通道 | 实现 |
|---|---|
| 红条 | `pasel.t32`（375×25 **红色实心条**），x=136，`y = 锚点 - 3` |
| 背景条 | `pasbar.t32`（360×20，淡青下划线），x=139，`y = 锚点` |
| **文字变色** | `\c(4)`：`SELECTED_COLOR_INDEX = 4` → `Font.tbl` 色表第 4 项 = `0x00FF_FF00` |

即「换贴图 + 改字体色号」两条通道，**不是**改 RGB。

### 2.2 我方复用的是哪一处

Backlog 行是**纯文字画布**（`BS_WIN` 上 17 个文本对象，`0x00422E4B` / `0x00422E56`），
没有行底衬贴图对象 ⇒ 只走第二条通道：

* `adv_text::render_adv_layer_typed_sized_with_layout_highlighted(..)` 新增 `highlight: Option<(row, color_index)>`，
  该行所有字形改用 `render::color_for_index(color_index)`；
* `backlog_text_canvas` 传入 `(self.rewind.selected_row(), choice::SELECTED_COLOR_INDEX)` ——
  **与 `choice::label_runs(text, selected=true)` 同一个常量**，没有新颜色字面量。

### 2.3 红色（`pasel.t32`）为什么这一轮没做

红条是**选项框版式**的常量（375×25 / x=136 / `锚点-3`）。Backlog 行盒是
`x=92 / y0=36 / 行距 24 / 17 行`，两者几何不同；把 375×25 的条硬贴到 Backlog 行上
需要一份 **Backlog 专用**的条几何，**尚未逆向**。按「不猜」的规矩留作缺口，
不凭空造颜色值（`0xFF0000` 这种字面量全仓一处都不许出现）。

> 若维护者要「整行红底」，最省事的下一步是：确认 Backlog 是否也该复用 `pasel.t32`
> （375 宽 vs 行盒 92..584 = 492 宽，宽度对不上，说明大概率需要另一张图）。

### 2.4 缓存（这轮的核心靶子）

`TextLayerKey.backlog` 第五元 = `rewind::RewindState::selected_row()`。
上下键**只**改它：`AdvState` / `TypeProgress` / 环缓冲 `(write, read, wrapped)` 全都不变 ——
少了这一元，按上下键五路输入完全一致 ⇒ 缓存命中 ⇒ 复用旧画布 ⇒ **选中行永远不变色**。
测试 `selection_change_invalidates_the_text_cache` 钉住它。

---

## 3 ③ 「感觉跳转有 bug」逐条结论

| # | 检查项 | 结论 |
|---|---|---|
| 1 | `open_rewind_dialog(row)` 的 `row` 是绝对行号还是可见行下标 | **可见行下标**，两处（`row_at` 命中与 `selected_row()`）**一致**；函数内部用 `ordinal_of_visible_offset` 换算成绝对序号 ✅ |
| 2 | `row_at(x,y)` 的坐标系 | `Click` 事件由 `rt-gfx` 的 `Viewport::to_game` 转成 **640×480 设计坐标**（`crates/rt-gfx/src/input.rs:755`），与 `DialogueLayout::BACKLOG`（`y0=36`）同一空间；画布也是 640×480 全屏，**无额外偏移** ✅ |
| 3 | 跳回后 `in_backlog` 是否清、`read` 游标是否重定位 | `apply_rewind` 置 `in_backlog = false`；`truncate_through` 把 `read = 0`，下次 `open()` 按 `write` 重算 ✅ |
| 4 | `truncate_through(keep)` 与 `row_ordinal` 在**回绕后**的关系 | `keep = row_ordinal - oldest + 1`；`history()` 按时间顺序展开，`all[row_ordinal-oldest]` 正是被点那一行 ✅（`oldest` 在 `truncate_through` 内重算，两次一致） |
| 5 | 重放遇 `\SceneChg` / `\Movie` / `\SelStart` 是否死循环/落错页 | 循环有 `REPLAY_STEP_LIMIT` 硬上限；`\Movie`/阻塞项在重放期走 `pending_*` 后清空（`rewind_to` ② 步），不会卡住；选项按快照回填的 `flgNNNN` 选回同一条分支。**未发现死循环** ✅（真机未验，见 §5） |
| 6 | 跳回后 BGM 恢复是否真的执行 | `apply_rewind` ❸ 调 `restore_audio_after_rewind` → `PageSnapshot::bgm_restore`（同号不重播），随后 `play_bgm_with_fade` ✅ |

### 3.1 找到并修掉的确定 bug

`RewindState::select_last` 的文档写着「打开 Backlog 时调」，但**全仓只有测试调它**，
生产路径一次都没有 ⇒ `selected_row` 停在 `0`，即**可见窗口最上面那一行 = 最旧的那句**。

* 玩家症状：一进 Backlog 就试图「回车确认」时，弹的是「要跳回**很久以前**那句吗」；
  本轮加了选中行高亮之后更直观 —— 高亮条压在窗口顶端最旧那一行。
* 修法：`open_backlog` 里 `backlog.open()` 成功之后 `self.rewind.select_last(visible)`。
* 回归：`opening_the_backlog_puts_the_selection_on_the_newest_line`。

---

## 4 本轮新增测试（4 条）与变异结果

| 测试 | 钉住的决策 | 变异（去掉后变红） |
|---|---|---|
| `rewind_dialog::tests::dim_layer_sorts_before_the_frame` | `sprites()` 按**文件头 `+0x08` 升序**排；`pdeff00.prm`=0xF000 < `pdbase.t32`=0xF001 < `pdmes04.t32`=0xF100 | 删掉 `items.sort_by_key(..)` ⇒ **FAILED** |
| `modes::adv::tests::backlog_selected_row_takes_the_option_color_and_restores_when_it_moves` | 选中行用 `choice::SELECTED_COLOR_INDEX` 上色；挪走后恢复正文色 | `Some((selected_row, ..))` → `Some((0usize, ..))` ⇒ **FAILED** |
| `modes::adv::tests::selection_change_invalidates_the_text_cache` | `TextLayerKey` 必须含选中行 | 键第五元恒 `0` ⇒ **FAILED** |
| `modes::adv::tests::opening_the_backlog_puts_the_selection_on_the_newest_line` | 打开 Backlog 时 `select_last` | 删掉 `select_last` 调用 ⇒ **FAILED** |

---

## 5 未验证 / 缺口（诚实标注）

* **真机画面未验收**：本任务禁止启动任何游戏进程，四条 `.rat`/画布判据只有单测与真实资源断言。
* **`pasel.t32` 红条**在 Backlog 上未实现（见 §2.3），几何未逆向。
* 原版 `CGObj+0x2C`（比较器次键）语义未核；我方同优先级按提交顺序 —— **约定**。
* 重放路径（③-5）只做了代码级审查 + 既有单测，未做真机「跳回后继续读」验证。
