# 116 — 读档第一屏：`var1` 页区（存盘时那一页）+ 字节 PC 是「下一句」

> 轮次：`fix-load-offbyone2`（基于 `f615851`，接 `docs/114`）。
> 证据：`reverse/ida_pseudo/GA_chs_window.c`（下称「伪 C」）与真实存档
> `D:\ga\save\*.sav`、`D:\ga\save1\*.sav`（只读；探针 `_tmp/fix-load-offbyone2/probe/`）。
>
> 维护者反馈（2026-12-16 02:00 实测）：「读档……背景什么的，变量什么的，估计没完整，
> 而且句子好像也不对，但是在那附近了，嗯，准确来说**不是那句，而是下一句**」。

## 1. 一句话结论（A：差一句的根因）

**原版读档后的第一屏是存盘时屏幕上那一页（来自 `var1` 的 17×516 页区），不是
`var2` 字节 PC 之后的那一块。** `var2` 的字节 PC 指向「读完当前页最后一行
`@@)` 之后的下一条命令」（如 `\Speaker(099)`），是**玩家点下一句时**才从那里
继续取指的位置。

`docs/114` 的实现直接 `start_at_line(pc 所在行)` 从 PC 取指，于是把
`var1` 恢复出来的那一页跳过去了：维护者看到的是**下一句**（`0130.scn` 的
「明白！」），而不是存盘时屏幕上的那一句（「那么，战斗开始！」）。

## 2. 原版证据：PC 语义 + 读档还原链

### 2.1 主循环每读一行就把 PC 推到下一行行首

`sub_421D00`（`0x421D00`，L26238-26315）：

```c
while ( this[442]/*PC*/ <= this[443]/*end*/ ) {
  sub_41DD70(this);            // 读一行；返回时 PC = 下一行行首（L23412-23447）
  switch ( line[0] ) {
    case '\\': v9 = sub_420A00(this); ... if (v9) return 0/17...; break;
    case '@':  if (sub_41EFC0(this)) continue;      // @1( / @0( / @(ss / @)ss = no-op
               // 其他 '@' 行（即 @@)）：页已交出
               *(516*page+2536) = 1; state(+2820) = 3; return 9;
    ...
  }
}
```

* `sub_41DD70`（L23412-23447）逐字节读一行；遇 CRLF 把 `this[442]` 设为 CR+2
  （= **下一行行首**）。所以主循环处理「当前行」时，PC 已经指向下一行。
* `@@)` 不是四个前缀之一（`sub_41EFC0` 只看 `@(ss` / `@)ss` / `@1(` / `@0(`），
  它走 `case '@'` 的 0 分支：置页标志、`state = 3`、`return 9`。此刻 PC
  **已经是 `@@)` 的下一行行首**。
* 下一次 `sub_421D00` 的 `case 3`（L26216-26232）只做「停语音 → state=1 →
  `sub_41EF70` 清页区」，然后从 PC 继续读。什么时候再被调用由外层 ADV 的
  「等玩家点击」决定 —— 于是「停在一页上等点击」时，PC = 下一页的起点。

### 2.2 读档：PC 还原 + `var1` 页区还原（缺一不可）

`sub_42B730`（L33133-33153）大档分支：

1. `sub_41C920(this+5)`（L22606-22979）：
   * `this[442] = v65[88]`（= var2 头 **0x160**，不是 0x15C）→ 字节 PC（L22828）；
   * `this[705] = v65[92]` → `this+2820 = state`（真实档 = **3**，页已交出）（L22833）；
   * `this[711] = v65[90]` → `this+2844`（`@1(`=1 / `@0(`=0）（L22830）；
   * `*((u8*)this+904) = v65[91]` 低字节 → **说话人编号**，并
     `wsprintf("%03d"); GetStrFromKey(ADV_SYS, …)` 取人名（L22832、L22856-22857）；
   * `*(u16*)(this+470) = v65[0]` → BGM 槽；随即按 `ADV_BGM` 表用
     `sub_4033B0(prefix + name)` 重播（L22818、L22865-22879）；7 个 SE 槽同理重开（L22819、L22883-22924）；
   * `sub_42B3A0` 把 var2 的文件名装进 buffer（L22839），**不取指、不清页区**。
2. `sub_42A670(this+3406, …)`（L32374-32548）：
   * `qmemcpy(this+852, v8+508, 0x2244)`（L32486）→ **17×516 的页区**从
     `var1` 拷回场景对象：屏幕上的当前页就是它；
   * `*(this+536) = *(v8+9296)`（L32463）→ 背景号；`sub_424010/424070`
     据此重设背景（随后 `this+532..572` 又被 `v8+188..228` 的保存态覆盖，见 L32484）；
   * `sub_426E40(*(v8+9292))`（L32455）→ 小头像 MINIFACE 号；
   * `this+548/552/556 = v8+9312/9316/9320`（L32466-32468）→ 立绘三槽；
   * `this+9900 ← v8+9496`（0xC9AC）→ history / backlog 区（仍未消费）；
   * `this+304/308 ← v8+0/4`（L32541-32542）→ 场景对象状态机。

⇒ 原版：**先显示 `var1` 页区（存盘时那一页）；玩家点下一句才从 PC 取指。**

### 2.3 `var1` 字段表（本轮新认的偏移，`sub_42A670`/`sub_42ABD0` 双端对照）

| `var1` 偏移 | 长度 | 去处/用途 | 真实样本验证 |
|---:|---:|---|---|
| `+0x000` | 4 | `this+304`（场景状态） | ga01=5、ga03=6 … |
| `+0x004` | 4 | `this+308`（写时被 `this+62060` 覆盖） | |
| `+0x1FC` (=508) | 17×516 | `this+852` **文本页区**（记录 = 4 B flag + 512 B NUL 结尾 GBK 文本） | 6/6 大档页区 = 存盘时屏幕那一句 |
| `+9280` | 4 | `this+9624` | |
| `+9284` | 4 | `this+61772` = `adv+0xF14C`：**`\gCut(n)` 档位**（不是「当前页号」；`docs/120` §2.5 更正，`sub_42A670` L32454 / `0x42A794`）。同时是 `open_backlog` 第 ④ 道闸门。**已消费**：`SavedSceneSnapshot::gcut_mode` → 构造 `AdvScene` 时 `Effects::apply(Command::Cut)`（`docs/120`） | 6/6 大档 = 1 |
| `+9288/+9289` | 1+1 | `this+9677/9678`：`+9288` = 文本已填槽锁存位（`text_latched`，6/6 = 1）；`+9289` = **当前「大字体」开关**（`text_large`，6/6 = 0）。**已消费**：`text_large` → `Backlog::current_large`；`text_latched` 仅解析（恢复页 `begin_page` 会重算，`docs/120` §2.5） | 6/6 |
| `+9292` | 4 | 小头像 MINIFACE 号（`sub_426E40`） | ga01=3、ga09=491、ga02=221、ga03=4、ga07=221、ga11=4 |
| `+9296` | 4 | **背景 BG 号**（`this+536`，`sub_424010/424070` 用） | ga09=5（9360 第 2 行 `\SceneChg(3,5,…)`）、ga02=53（0140 第 9 行 `\SceneChg(1,053,…)`）、ga03/ga07/ga11=5（各自 `\SceneChg(…,5,…)`）；ga01=53（0130 自身无 SceneChg，沿用前文） |
| `+9300/9304` | 4+4 | `this+540/544`（BG x/y） | 6/6 全 0 |
| `+9312/9316/9320` | 4×3 | `this+548/552/556` 立绘三槽 | ga02=[0,223,0] 对 `\Face(221,0,223,0)`；ga03/ga11=[0,221,0]；ga01/ga09=[0,0,0] |
| `+9344` | 4 | `this+62056`（`this+304` 的保存副本） | |
| `+9496` | 0xC9AC | **Backlog 环的整块拷贝**（`this+9900`：wrapped u8 / write u32 / read u32 / 100 槽 × 516 B，末 13 B 为 100 位「大字体」位图，与槽 99 的 4 B 余量重叠）。**已消费**：`docs/120`（`SavedHistory` → `Backlog::restore_saved`；读档后打开 Backlog 看到的就是这一环） | 6/6 大档 `wrapped=1`，`write/read` = (29,0)/(2,75)/(41,0)/(75,0)/(1,81)/(19,13)；非空槽 72/75/72/75/73/71；位图全 0 |

### 2.4 `var2` 头偏移更正（`docs/114` §4 的表少算了一个 dword）

`sub_41C920` 的 `v65` 是 `_DWORD[95]`，所以 `v65[88]` = 字节 **352 = 0x160**：

| 偏移 | 字段 |
|---:|---|
| `0x058` | 文件名 260 B（到 0x15C 结束；0x15C 那个 dword 是空位 dword 87） |
| `0x160` | **字节 PC**（`v65[88]` → `this[442]`；`ResumeState::pc()` 一直按 352 读，正确） |
| `0x164` | `this[706]` = `this+2824`（`v65[89]`） |
| `0x168` | `this[711]` = `this+2844`：`@1(`=1 / `@0(`=0（`v65[90]`，本轮新增 `dialogue_flag()`） |
| `0x16C` | 低字节 = `this+904`：**说话人编号**（`v65[91]`，本轮新增 `speaker_id()`） |
| `0x170` | `this[705]` = `this+2820`：解释器状态（样本恒 3；本轮新增 `vm_state()`） |
| `0x174` | `this[704]` = count（`v65[93]`） |
| `0x178` | `this[225]` = `this+900`（BGM 音量档；`v65[94]`） |

（`ResumeState::bgm_index()` 早已在 `+0`；本轮补了注释与真档测试。）

### 2.5 六份大档的真档对照（全部 6/6 吻合）

| 存档 | `var2` = 脚本@PC（所在行） | PC 所在行内容 | `var1` 页区（存盘时屏幕） | 播放器/小头像/立绘槽/BGM（var2/var1） |
|---|---|---|---|---|
| `save/ga01` | `0130.scn@2473`（L169） | `\Speaker(099)` | 「那么，战斗开始！」 | spk=1, face=3, slots=[0,0,0], bg=53, bgm=37 |
| `save/ga09` | `9360.scn@1149`（L71） | `\Speaker(007)` | 「另外还有，那5架大型战斗机。」/「正在急速接近中！」 | spk=16, face=491, slots=[0,0,0], bg=5, bgm=21 |
| `save1/ga02` | `0140.scn@263`（L17） | `\Speaker(015)` | 「不过，那黑色的舰队，到底是什么呢？」 | spk=7, face=221, slots=[0,223,0], bg=53, bgm=21 |
| `save1/ga03` | `0160.scn@8352`（L547） | `]{` | 「这个嘛……」 | spk=1, face=4, slots=[0,221,0], bg=5, bgm=37 |
| `save1/ga07` | `0330.scn@4115`（L280 行内） | `\Speaker(017)` 的第 12 字节 | 「阿尔茉，在显示器上展示周围的情况。」 | spk=7, face=221, slots=[0,223,0], bg=5, bgm=37 |
| `save1/ga11` | `04BL.scn@7594`（L500 行内） | `flg0000 == 1` 的 `g` | 「这个嘛……」 | spk=1, face=4, slots=[0,221,0], bg=5, bgm=37 |

每一行的 PC 都落在存盘页 `@@)` 之后的下一条命令（或其后条件行）上；`var1` 页区
则是 `@@)` 之前那一块 `@1(...@@)` 的文本。`var2+0x16C` 的说话人编号、`var1+9292`
的小头像、`var1+9296` 的背景都与页区那一句的 `\Speaker`/`\Face`/`\SceneChg` 一致。

## 3. 本轮实现（A + B 的一部分）

| 文件 | 改动 |
|---|---|
| `crates/fmt-save/src/resume.rs` | `ResumeState::{speaker_id,dialogue_flag,vm_state,set_bgm_index}`；`SavedSceneSnapshot` + `parse_scene_snapshot(var1)`（页区 17×516、bg=`+9296`、miniface=`+9292`、三槽=`+9312..`、page_index=`+9284`）；偏移常量；模块文档更正 var2 表 |
| `crates/fmt-save/src/lib.rs` | 导出新类型/常量 |
| `apps/desktop/src/adv_driver.rs` | 新字段 `restored_page_pending` + `advance()` 最前面一次性返回 `Advance::NextLine`；新方法 `restore_saved_scene(&ProgressSave) -> bool`：页区 GBK 字节 → Latin-1 字节串 → 同一条 `layout_lines_with_cap` 解码/换行写入 `state.lines`；`state.speaker=var2[0x16C]`；`state.dialogue_kind`；`state.face_id=var1+9292`；`state.portrait_slots=var1+9312..`；`state.scene_chg=BG(var1+9296)`；`audio.play_bgm_with_fade(var2+0, None, None)` |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvSession::start`：`start_at_line` 之后、`driver.advance()` 之前，若 `resume` 是 `SavedState`（有行）且 `restore_saved_scene` 成功 → 打日志。VM 仍停在 PC 上；首次 `advance()` 交出恢复页，第二次才取指 |

**B（背景等）**：
* 背景：从 `var1+9296` 恢复（`state.scene_chg = Some(SceneChange{bg_id,x:0,y:0})`；
  `push_background` 在 `scene_swap.is_none()` 时一帧采纳，立即换图，无过渡）。
* 小头像：`var1+9292` → `state.face_id`；立绘三槽：`var1+9312/9316/9320` → `state.portrait_slots`。
* BGM：`var2+0` 槽 → `ChannelSet::play_bgm_with_fade(idx, None, None)`。
* **后续已补**（`docs/120`）：`var1+9496` 的 history/backlog → `AdvScene::backlog`
  （原样 100 槽；恢复页本身按原版时序延迟到玩家推进才入环）；`var1+9284`
  （= `\gCut` 档位，原 docs/116 的「page_index」）→ `Effects::cut_mode`；
  `var1+9289` 大字开关 → `Backlog::current_large`。
* **仍未还原**：`var2+2` 的 7×12 B SE 槽（重开 SE 未接）、
  选项态（`@(ss` 列表在解释器 `this+2860`，不在 `var1`/`var2` 里）、`var1+188/228` 等其余场景字段；BGM 用无淡入
  （原版 `sub_4033B0` + `sub_4034E0(this[225],0,0)` 的淡入参数未逐位复刻）。
* 仅当读的是**大档**（`var2` 被解析为 `SavedState` 且脚本未被 `--script` 覆盖）时
  才恢复 `var1`；小档（`var1` 为空）仍走 `w101 → CODE 场景块` 起播。

## 4. C（变量）：查到了什么、改没改

* `flg`：`apply_save_flags` 对 2048 位里每个 1 位 `set_var("flgNNNN", 1)`；读档是
  新建 `AdvDriver`（VM 变量表从空开始），不存在「旧值残留」。**全恢复，无需改**。
* `w` 变量：`restore_save_mirror` 已把 `sub_41E490` 会写回 `SaveData` 的全部变量反绑：
  `w024..026`/`w103..118` ← 92 B blob、`w027..095` ← 6×48 B 记录、`w098/w099/w100/w101/w102`
  ← `head28[0]/[6]/[5]/[2]/[1]`。原版**没有另一张反绑表**：`sub_41DEF0` 读 `wNNN`
  读的就是 `SaveData`/engine 字段本身（docs/08 §7）；`sub_415B00` 把 record 拷进
  `engine[776]+172` 后这些字段即为存档值。`w000..w023` 在解释器对象 `this+12448`，
  **`sub_41E490` 不写 SaveData、var1（场景对象）与 var2（只含文件名/PC/头）也都不含它们**
  ⇒ 原版读档同样丢，不是我方缺口。`w096/w097`（BCD 日期）同理不在记录块里。
* 「读档后又被脚本开头覆盖」：修复后 VM 从 PC 起播（不再从场景头/文件头重放），
  PC 之前的赋值不会再执行；PC 之后的赋值照原版覆盖。恢复页本身只写 `AdvState`/
  音频槽，**不碰 VM 变量**。**C 本轮无代码改动**；新增测试里顺带钉住
  「恢复页/背景不覆盖 `w101`」。

## 5. 新测试

- `adv_driver::resume_tests::real_large_save_first_screen_is_the_page_saved_in_var1_then_pc_gives_the_next`
  （真档 `save/ga01.sav`）：var2 头字段（pc=2473、speaker=1、bgm=37、flag=1）、
  `var1` 页区/bg=53/miniface=3/slots=[0,0,0]、首屏 `advance()` = `NextLine` 且
  `state.lines == ["那么，战斗开始！"]`、speaker=Some(1)、face=Some(3)、bg=53、
  `pc()==104`、`current_line()==Some(169)`、`w101==102`；下一句才是「明白！」/speaker 99。
  **钉住决策**：读档第一屏来自 `var1` 页区；字节 PC 留给下一次取指。
- `adv_driver::resume_tests::real_ga09_save_restores_two_line_page_bg_and_then_pc_next_block`
  （真档 `save/ga09.sav`）：两行页区、speaker=16、face=491、bg=5、`pc()==43`、
  `current_line()==Some(71)`；下一屏「战斗机？/又是那些家伙啊。」speaker 7。
- `fmt_save::resume::tests::header_scene_fields_are_read_at_v65_dword_offsets`：
  var2 头新字段的偏移（0x160 PC / 0x168 flag / 0x16C speaker / 0x170 state / +0 bgm）。
- `fmt_save::resume::tests::var1_snapshot_pages_bg_miniface_and_slots_are_parsed_at_original_offsets`：
  `parse_scene_snapshot` 的 17×516 页区记录（跳过空记录）、`+9296/+9292/+9312..`、
  长度不对/空 `var1` ⇒ `None`。
- 既有 `adv_driver::resume_tests::real_large_save_resumes_from_var2_filename_and_byte_pc`
  保留（只测 `start_at_line` 的 PC→行→指令映射，不再代表完整读档路径）。

## 6. 变异验证（手工，均已还原）

1. `restore_saved_scene` 里把 `self.state.lines = self.layout_lines_with_cap(&raw_lines, cap)`
   改成 `self.state.lines = Vec::new()` ⇒ 两条新真档测试 FAILED
   （`assertion failed: 首屏 = var1 页区里存盘时那一页`）。
2. `VAR1_BG_OFFSET` 从 `9296` 改成 `9292` ⇒
   `fmt_save::resume::tests::var1_snapshot_...` FAILED（`背景号来自 var1+9296`）。
3. （第一次把 `VAR1_PAGES_OFFSET` 508→504 的变异无效：页正文在 `base+4`，-4
   恰好仍读到 508，因此不能靠它判死；改用上面两条。）

## 7. 未修 / 缺口（如实）

1. ~~`var1` 的 history/backlog 区（`+9496`，0xC9AC）仍未消费：读档后回看仍为空。~~
   **已由 `docs/120-读档恢复Backlog历史.md` 消费**：`var1+9496` 的 100 槽环 →
   `Backlog::restore_saved`（刚读档 `history()` 与 var1 环逐项相等；打开 Backlog
   17 行与 var1 槽一致）；6 份大档真档测试通过。`var1+9284` 的「page_index」
   一词亦系误认，实为 `\gCut` 档位（同 docs/120 §2.5）。
2. `var2` 的 7×12 B SE 槽（`+2`）未重开；`var1` 里 `this+188/228` 区域中除
   上述已认字段以外的 UI/文本框状态未消费。
3. 存盘仍不写 `var1/var2`（同 docs/114 §9.2）：我方存的档仍为小档，走 `w101`。
   ★ 2026-12-18 docs/138：快照必须**清空**读档遗留的 `var1/var2`（与旧时钟 trailer.word/byte），
   否则读档后继续玩再存会把第一次读档的页/PC 写回；live 捕获 `sub_42ABD0` 仍未移植。
4. 行内 PC 两份（`save1/ga07` 在 `\Speaker(017)` 行内、`save1/ga11` 在
   `flg0000 == 1` 行内）：按「包含该字节的行」处理（docs/114 §9.5 不变）；
   本轮不解释其为何不在行首。`save1/ga03` 的 PC 落在 `]{` 行 → 映射到
   `JumpIfFalse`，用恢复后的 flg 重算，与原版「条件已真 → 执行 body」等价。
5. 本轮的 `var1` 恢复只读 `adv_driver` 能表达的字段；原版 `sub_42A670` 中
   `sub_424530`/`sub_424F40`/`sub_429F20`/`sub_429450` 等对窗口/历史/场景的
   重建步骤未逐位复刻。
