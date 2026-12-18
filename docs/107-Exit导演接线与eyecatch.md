# 106 · `\Exit(n)` 的导演分派与 `\Exit(5)` 全屏 eyecatch 接线

> 任务：docs/104 Top10 #5/#6 的 `\Exit(n)`。本文回答 A 五问，记录 B 的接线
> （`modes/adv/eyecatch_scene.rs` + `modes/adv/mod.rs`）。
> 机器码来自 `tools/disasm.py` / `reverse/ida_pseudo/GA_chs_window.c`，数据侧来自
> 只读扫描 `D:\ga\Dat\gadat000..200.pak` 的 `.scn`。**本轮没有启动任何游戏进程**
> （任务铁律），所以没有 `GA_SHOT_DIR` 截图验收。

## 0. 结论速览

| 问题 | 结论 |
|---|---|
| `\Exit(n)` 是什么 | 一条**导演请求**的选码：`n` → `[save+0x31C].type` → `0x405C70` 建下一屏对象（`0x42363F` 的五路分派） |
| `n=1` | type 5 = `map`（ctor `0x40E9C0`，资源池同时含 ADV/MAP）。**时间推进不是 handler 做的**：脚本自己调用 `\TimeSet` 等，`\Exit(1)` 只是切回 map 画面 |
| `n=2` | type 2 = `slg`（ctor `0x4164D0`；仅名字来自 19 名表，画面未确证）。`payload=[adv+0x25A4]`；`w101` 给战后台本 |
| `n=3` | type 1（默认分支；语料 0 次；与 type 11 `new` 同 ctor `0x42B620`） |
| `n=4` | type 8 = `title`（ctor `0x41A2D0`）；`sub_420460` 另外按 `w004`/`w005` 置结局旗标 |
| `n=5` | type 6 = `eyecatch`（ctor `0x40DF40`，0x20 B，vtable `0x4D3C34`）。**独立场景替换**（`sub=1` 清空旧节点链表），不是覆盖层 |
| `\Exit` 后脚本还继续吗 | 一级 handler 不 halt（走 `0x4235D5` 的普通 `ret 4`），但二级把 `[adv+0x130]` 置 15 → 下一帧 `AdvScene::Update` 走 case 15 发请求换场景；旧 ADV 不再取指。仓库现状（docs/78 §4、rt-vm）选择「不终止、继续取指」，本轮**不动** |

---

## A1 · `n` → director 类型

**落点**：`AdvScene::Update` `0x423550` 按 `[adv+0x130]` 分派，code 15 → `0x42363F`
（docs/78 §1.1，`docs/78-exit参数语义.md:61-90`）。`0x42363F` 读 `[ebp+0x214]` = `n`，
`dec eax / cmp eax,4 / ja default`，跳表 `0x4237A0`：

| n | 指令 | type | ctor / 大小 | 语义（docs/81） |
|---:|---|---:|---|---|
| 1 | `0x42365F mov ecx,5` | 5 | `0x40E9C0` / `0x1370` | `map`：资源池含 SEMICOLON/MAP/PATH/CHARA/PLACE/… 与 ADV 段，`docs/81` §4 定性为「ADV 对话场景」，§7/§8.14 与 19 名表的 `map` 合解为同一类的两个侧面 |
| 2 | `0x423666 mov ecx,2` + `mov ax,[ebp+0x25A4]` | 2 | `0x4164D0` / `0x3ACC` | 19 名表 value 2 = `slg`；无资源段名锚点，画面未确证（`docs/81` §5.1） |
| 3 | `0x42368D mov ecx,1`（与 n>5/0 共用） | 1 | `0x42B620` / `0x127B0`（与 type 11 同一对象） | 语料 0 次；`docs/81` §5.2/§5.3 |
| 4 | `0x423686 mov ecx,8` | 8 | `0x41A2D0` / `0x4C` | `title`：`TITLE`/`TINY` + `LOGO_MOVIE`/`OP_MOVIE`（`docs/81` §3） |
| 5 | `0x423676 mov ecx,6` + `mov ax,[ebp+0x25A4]` | 6 | `0x40DF40` / `0x20` | `eyecatch`：`EyeCatch.tbl` → `dat\gadat032.pak+pescr%02d.rat`（`docs/81` §2） |

分支体原文见 `docs/78-exit参数语义.md:124-167`。写入 `[save+0x31C]` 的四元组是
`{type=ecx, sub=1, stage=1, payload=eax}`（`0x4236A7..0x4236AF`），其中 `n=2/5` 的
payload = `[adv+0x25A4]` 的低 16 位，`n=1/3/4` 为 0；同时把当前请求记录的 `state`
写成 4（`0x4236BB mov dword [ecx+8],4`），并 `inc [adv+0x134]`。

`[adv+0x25A4]` 的语义仍未确认（`docs/78` §9.2 / §11.7、`docs/81` §8.10：七种存/取
形态穷举 0 处写点）。本轮**没有**用它做任何文件/章节映射。

全库计数（docs/78 §3 双正则复核）：`\Exit(5)` 54、`(2)` 25、`(1)` 26、`(4)` 2，共 107。

---

## A2 · `\Exit(5)`：独立场景（eyecatch），不是覆盖层

**请求**：type 6、`sub=1`、`stage=1`、payload=`[adv+0x25A4]&0xFFFF`。
`sub=1` 的读者在 `0x405FB5`：`mov eax,[edi+4] / cmp eax,1 / je 0x405FFA` ⇒
遍历节点链表、对每个节点调 vtable 清理，然后重建链表（`docs/81` §5.13.6，
`81-director类型语义.md:1650-1705`）。对比：`\Chapter` 写 `sub=2/3`
（`0x4290C7` 一带），`req[1]∈{2,3}` 只是往节点 `+0x1C` 写 4 个 dword、不销毁旧场景
⇒ 章节卡是压栈覆盖层（docs/105）。`req[2]`/`req[3]` 无读者；`sub` 原值必须照抄。

**eyecatch 类**（eyecatch.rs 模块文档 + 本轮独立复核）：

```asm
0040DF40  ctor:  mov [eax], 0x4d3c34 ; +0x18 = -1 ; +0x1c = 0 ; ret 4
vtable 0x4D3C34: [1]=0x40e0b0 (Init) [3]=0x40dff0 (Update)
                 [13]=0x412700 (ret 8, OnKeyDown) [16]=0x4126f0 (ret 0xc, OnLButtonDown)
                 [26]=0x40e420 (OnMsg)
0040E0B0  Init:  req=arg; req->+8=1; 旧 CGMan->vtable[1](1); 新建 CGMan(0x1000);
                 OpenSection("TEX32"/"TEX16"); GetStrFromKey("EYECATCH");
                 CIdxRead::Open(EyeCatch.tbl); OpenSection("EYECATCH");
                 GetStrFromKey("EYECATCH") → 模板; if (req->+0x0C == 0) req->+0x0C = 1;
                 wsprintfA(buf, 模板, req->+0x0C); OpenGObj(buf, 1); req->+8=3
```

数据侧实探（`tools/iidx_dump.py` / `tools/probe_rat.py`）：

```text
EyeCatch.tbl ← gadat000.pak #24, section EYECATCH
  EYECATCH = 'dat\gadat032.pak+pescr%02d.rat'
pescr01.rat: fps=60 frame=170 fade_in=102 fade_out=145, 8 objects
  buttonID 104..108；peye01.tbm 640x480；peeff00.prm 全屏黑场 t=0..144
pescr02/06.rat: fps=60 frame=170 fade_in=97 fade_out=140
```

（`docs/81` §2.3 引用的另一条 `dat\gadat042.pak+cescr%02d.rat` 不是
`EyeCatch.tbl` 里的这条模板；实际初始化 `0x40E186..0x40E203` 用的是
`EyeCatch.tbl` 的 `EYECATCH` 键。`modes/router/rule.rs` 路由同此结论。）

### eyecatch 要不要等输入？—— **原版等按钮，不自动播完**

| 槽/方法 | 地址 | 行为 |
|---|---|---|
| `[3]` Update | `0x40DFF0` | `0x40E07A` 轮询 `GetAsyncKeyState(17)`（Ctrl），`0x40E082 test eax,0x8001` 命中则 ×10（`0x40E089 lea/shl`）；`flags & 1` 且 `req->+0x0C == 1` 时 `SetEffect(2)`（`0x40E007..0x40E01F`）；`flags & 2` → `Show(1)`；末尾 `UpdateObjects` |
| `[13]` OnKeyDown | `0x412700` | `ret 8` 空桩（vtable 槽位 `0x4d3c34[13]`） |
| `[16]` OnLButtonDown | `0x4126F0` | `ret 0xc` 空桩（`0x4d3c34[16]`） |
| `[26]` OnMsg | `0x40E420` | `0x48AB`（= `0x4845+0x66`）按钮：`wparam-104 ∈ 0..4` → 104 Load `{12,3,0}`、105 Save `{13,2,0}`、106 Config `{14,2,0}`+`flags|=2`+`Show(0)`、107 dialog go_title `{4,3,4}`、108 dialog go_next `{4,3,5}`（`flags|=1`）；所有分支 `flags|=4`。`0x4845` 且 `wparam==obj` 且 `!IsShow` → `0x40E400`：仅当最后按钮 `this+0x18 == 0x6C`（108）才 `sub_40B210(1,1,0)` = 回 ADV |
| `[3]` Update 的冻结 | `CGRatObj::Update = sub_62094A10` | `OpenGObj(buf, 1)` = `SetEffect(1)`：播放头 `0→fade_in` 钳住冻结；到线 `PostMessage(0x4845)`（docs/105 A1）。此刻对象 `IsShow` 仍为真 ⇒ 0x40E420 不调 `0x40E400`，场景不结束 |

⇒ **原版：入场 `fade_in` 后停在静止帧，等鼠标点过场按钮 104..108**；键盘与裸左键
都是空桩。第 1 章会在 `flags & 1`（即 `0x4845` 到达后的下一次 Update）自动
`SetEffect(2)`，其它章不自动。没有「`.rat` 播到底自动回 ADV」这条原版路径。

**我方取舍（保守选择，非机器码结论）**：ADV 层还没接 104..108 五个按钮的输出，
若照原版停在 `fade_in` 等玩家点按钮 = 无按钮可点 = 脚本永久冻死。所以
`EyecatchScene` 在 `is_frozen()` 时自动 `start_fade_out()`（= `SetEffect(2)`），
播放头 `fade_in → fade_out`（`end_tick`）后 `is_hidden()` ⇒ Finished。时长全部来自
`.rat` 头（`fps` / `frame` / `fade_in` / `fade_out`），无毫秒常量：

```text
入场 = fade_in × (1000/fps)
淡出 = (end_tick - fade_in) × (1000/fps)
整段 = end_tick × (1000/fps)       // end_tick = fade_out，0 时 frame-1（fmt-rat 文档：过场「播到底」用它）
```

`pescr01.rat`：入场 102×16=1632 ms，淡出 43×16=688 ms，整段 145×16=2320 ms
（fps 60，每帧 16 ms，全部来自文件头）。**未做**：鼠标点中按钮 104..108 的
Load/Save/Config/go_title/go_next 场景请求（`modes/eyecatch.rs` 里
`EyecatchOutcome` 已有四元组，ADV 侧未接）；键盘跳过也没有（原版也是空桩）。

---

## A3 · `\Exit(1)` 的「时间推进」具体是什么

**不是 handler 推进 `time_minutes`，也不是 director 计时。** `sub_420460` 的一级
handler 对 `n != 4` 完全同构（`0x4205E2 cmp eax,4 / jne 0x420685`，docs/78 §1.3、
`docs/30` §2.6）：只做存档快照 + 置 `adv+0x3B2` 闩锁。时钟是脚本自己在前面改的：

```text
0220.scn L90..L102（docs/30 §3.2 / docs/78 §5）：
  w004 = 2            ← 26/26 处全是 2
  w100 = 04
  w098 = 2            ← 章节
  \TimeSet(00:00)
  w097 = 2
  \TimeSet(12:00)     ← 两次 TimeSet：把时钟改到次日
  w010 = 41           ← 下一场景号/失败标记
  \exit(1)
```

`\TimeSet` = `sub_420700`、`\TimeAdd` = `sub_4207B0`（`docs/48d` §8、`docs/104` §1.4
的时钟表）。`w097` 是引擎时间结构（`docs/48d` §8.3：`this[0x308]+0x278`），
`\TimeCheck` 是章节入口的「是否太晚」三态检查；不满足时脚本走 `<9998->IDS3202` →
`w004 = 2`、`w010 = 41`、`\Exit(1)`「没收本章」（`docs/48d` §8.4，
`48d-指令语义-资源动画与时间.md:1287-1314`）。

`\Exit(1)` 的导演效果 = type 5 `map`。`docs/81` §4 的资源池同时含 `MAP` 与
`ADV` 段（`0x4D3D68..0x4D3DD4`，`docs/81` §8.14 已结案：表名 `map` 与「ADV 对话
场景」是同一个 type 的两个侧面）。本仓的 `map` 场景**没有实现**（`adv_text::GameMode::ShipWalk`
只多画两个窗口框），所以 `\Exit(1)` 只报告、脚本按现状继续 ADV。**不造假场景**。

---

## A4 · `\Exit(2)` 跨场景移交给谁

- 目的地：type 2 = `slg`（19 名表 value 2）—— 战棋；ctor `0x4164D0`，0x3ACC B，
  `req[1]=1`（销毁旧场景）。画面内容未确证（`docs/81` §5.1 只有名字证据）。
- `payload` 同 `[adv+0x25A4]` 低 16 位（`0x42366D`）。
- 脚本侧：`n=2` 25/25 处把 `w101` 写成下一场景号（例 `1120.scn`：
  `<9998->IDS3120`、`w004=4369`、`w101=1103`、`\Exit(2)`，docs/30 §3.3）。战后
  回到 ADV 场景时由 `0x42B730` 的 Init 读 `w101`（`game+0x308+0x90` 的 `[2]`，
  `buf[2] = SCE_ID`，`0x41C2BF..0x41C35A` 拼 `ID_%04d` → `id.tbl` 的 `FILENAME`，
  `docs/81` §5.11.2）。我方驱动层现有逻辑在 `Action::Finished` 时按 `w101` →
  `ScenarioTable::by_number` → 读 `.scn` 跳转（`adv_driver::jump_to_next_chapter`），
  真实数据测试 `exit_2_reaches_w101_chapter_in_real_data` 已钉住 `1120.scn` →
  `IDS1103`/`1130.scn`。
- **未做**：type 2 `slg` 场景本身（战斗系统），所以只有驱动层换到 w101 这一幕本，
  没有战斗画面。`\Exit(2)` 也不起 eyecatch（见测试
  `exit_1_and_exit_2_do_not_start_eyecatch_and_still_continue`）。

---

## A5 · `\Exit` 之后脚本还继续吗

- **一级 handler**：`sub_420460` 返回，`0x4235D5` 是普通每帧收尾（`fld ... ftol` →
  `CGMan::UpdateObjects` → `ret 4`），**没有 halt**（docs/78 §4，
  `docs/78-exit参数语义.md:336-355`）。
- **二级**：`0x4278CF push 0xF / call 0x423FF0` 把 `[adv+0x130] = 15`。`AdvScene::Update`
  下一次按 `[+0x130] == 15` 走 `0x42363F`（case 15）；
- **本轮新增核实（自己 disasm `0x42363F..0x423742`）**：case 15 写完
  `[save+0x31C]`（`0x4236A7..0x4236AF`）、`[adv+0x20]+8 = 4`（`0x4236BB`）、
  `inc [adv+0x134]`（`0x4236CB..0x4236CD`）后只调 `0x4034e0` 然后
  `jmp 0x4235D5`。**整段没有把 `[ebp+0x130]` 写回 1 的指令**；请求由
  `0x404B20`（`0x404CAA` 消费，`docs/81` §11.1）交给 `0x405C70` 建新场景，
  `sub=1` 清空旧节点 ⇒ 旧 ADV 之后不会再有 `Update`，也就不会再取指。
- **数据**：107 处里 21 处在同一 `{ }` 块内 `\exit` 后面还有内容（docs/78 §4 统计）；
  本轮独立按块尾 `}/` 统计 `Exit(5)` 54 处，38 处块内紧接 `}/`、16 处块内还有内容
  （其中 8 处是 `\SceneChg` + `\Speaker` + `\Face` + `@1(...)` 的整段片尾）。
- **仓库现状**：`docs/78` §4 / `rt-vm` 的 `EXIT` 分支选择「不终止、继续取指」，
  现有测试 `exit_does_not_swallow_the_dialogue_after_it` /
  `exit_5_does_not_swallow_the_ending_scene` 钉着；**本轮不动**。因此本移植在
  `\Exit(5)` 同块后文存在时，顺序是「过场 → 后文（deferred）→ 块尾 `Action::Finished`
  → w101 跳转」。原版若在发请求的同一帧末销毁旧场景，后文实际不会演 —— 这是
  继承自驱动层的已知差异，不是本层引入的（如实记在这里）。

### `:5665` 注释核实（「场景已由驱动层切好（读 w101 → 查 id.tbl → 换脚本）」）

只对典型 `\Exit(5) }/` 成立，且要区分「脚本已换好」与「显示层已换好」：

1. `advance()` 外层在 `advance_inner()` 返回后，**先**把 `pending_exit` 作为
   `Advance::Exit { n }` 交出去，真实结果放 `deferred`（`adv_driver.rs:1723-1766`）。
2. `advance_inner` 在 `\Exit(5)` 后继续取指；到块尾 `}`/→ `Action::Finished` 时，
   `if pending_chapter_jump { jump_to_next_chapter(); ... }`（`adv_driver.rs:2126-2144`）
   会**在同一轮里**读 `w101` → `id.tbl` → `jump_to_script` 换脚本，并在新脚本里一直
   跑到下一个 `Advance`（于是进 `deferred`）。所以 `Advance::Exit{n:5}` 交付时
   `driver.script_name()` 已经是下一章文件（测试
   `exit_5_delivery_has_already_switched_the_script_via_w101` 用真 `id.tbl`
   `w101=102` 钉住）。
3. 但显示层（`AdvScene`）此时还停在旧页（`pages_shown` 未增）—— 驱动层的 `state.lines`
   已是下一屏。⇒ 本层要做的是：起过场、冻住、播完再消费 `deferred` 把那屏显示出来。
4. 同块后文有对白（21/107 情形）时，`Exit` 交付时 `Action::Finished` 尚未发生、
   `deferred` 是同块后文的下一屏而非下一章 —— 「已切好」不成立。本层两种都兼容
   （过场播完 `advance()` 拿 deferred，内容不丢）。

---

## B · 接线（`modes/adv/eyecatch_scene.rs` + `modes/adv/mod.rs`）

### 形状：AdvScene 内的全屏独立场景状态（不是覆盖层）

单窗口移植没有原版的场景栈；`sub=1` 的「销毁旧场景」在表现层等价于
「旧画面整个消失」。所以 `AdvScene` 新增：

```rust
eyecatch: Option<eyecatch_scene::EyecatchScene>,  // 单实例，过场在屏
eyecatch_gc: Vec<eyecatch_scene::EyecatchScene>,  // 已播完、等有 Renderer 时释放贴图
```

`EyecatchScene` 与 `chapter_card::ChapterCard` 同形但语义相反：

| 时段 | `tick(dt)` | `sprites(renderer)` | `handle(event)` |
|---|---|---|---|
| 过场在屏 | **只推进过场**，然后 `return`（ADV 全部时间轴冻住） | **只画过场四边形 + 指针**；不 `build_sprites`、不垫底图、不叠章节卡 | 全部吞掉；只记账 Ctrl（×10） |
| 过场结束 | `retire_eyecatch()` → `advance()`（消费 `deferred`）→ `return` | 先 GC 已播完过场的贴图，再正常画 ADV | 正常 |

- **起点**：`apply_advance` 的 `Advance::Exit { n }` 分支里，`n == 5` 调
  `start_eyecatch()`；成功就 `return`（**不**递归 `advance()`，保留 `deferred`）。
  起不来（无 assets / 路由失败 / 读不到 / 解析失败）打日志后照旧 `self.advance()` ——
  缺一张图不该把脚本永久冻住。
- **`start_eyecatch()` 三步**���`driver.var("w098")` 取章号（0 → 1，原版 Init
  `0x40E2DC`）→ `eyecatch_scene::resolve_entry(chapter)`
  （`modes::minimal::resolve_entry(SceneRequest::plain(SceneKind::Eyecatch), Some(chapter))`，
  `ga_base.tbl [TEX32] EYECATCH` → `EyeCatch.tbl [EYECATCH]` 模板）→
  `assets.read_path(&entry)` + `fmt_rat::Rat::parse` → `EyecatchScene::new`。
  生产代码里没有 `pescr` 字面量（`eyecatch_scene::tests::production_code_has_no_rat_filename_literal`
  与结构测试钉着）。
- **章号数据核实**：全库 54 处 `\Exit(5)`，**44 处**在同一脚本 `\Exit(5)` 之前显式写
  `w098 = 1..10`（值分布 1..10），其余 10 处该脚本不写 `w098`（`w101`/`w102` 有写），
  依赖同一 VM 里前一份脚本留下的 `w098`。`driver.var("w098")` 读同一 VM 变量，
  可读；若为 0 按原版请求字段兜底 `0→1`。这是本轮对 lead「54/54 写 w098」说法的
  修正（61/54 不对；实际 44/54 写在本脚本内）。
- **冻结闸门**：`advance()` 开头 `if self.eyecatch.is_some() { return; }` —— 挡住
  「上一帧 `resume_after_skip` / `frame_cost_pending` / Ctrl 快进遗留的同帧 advance」
  提前消费 deferred；`busy()` 加 `if self.eyecatch.is_some() { return true; }` 保活
  帧循环（否则过场停在第一帧 + ADV 在后面冻住 = 黑屏，docs/01 事故 7 同形）。
- **自动播放（保守取舍）**：`EyecatchScene::tick`：入场 `RatScene::advance` 直到
  `is_frozen()`（`fade_in` 冻结线）→ 自动 `start_fade_out()`（= `SetEffect(2)`）→
  继续 `advance` 到 `is_hidden()`（`fade_out`）→ `Phase::Finished`。`Ctrl` 按住时
  `dt × 10`（`0x40E089..0x40E08C`）。`fps == 0` 畸形数据直接 Finished（不挂死）。
  贴图装卸：第一帧 `sprites()` 调 `ensure_loaded`；`frames_without_scene` 上界 120 帧
  （异常兜底，不是时长）；播完进 `eyecatch_gc`，下一次 `sprites()`/`release_gpu()`
  `free_texture`。
- **GPU 释放**：`release_gpu` 增补在屏过场 + `eyecatch_gc` 的 `drain_textures()`。

### 没有做的事

1. `\Exit(1)` → type 5 `map`、`\Exit(2)` → type 2 `slg`：本仓**没有**这两个场景
   实现，只报告、不改代码（也没有给它们造假的 eyecatch / 黑屏 / 空场景）。
2. 过场按钮 104..108 的鼠标命中 → Load/Save/Config/dialog 请求：未接（原版是
   `0x40E420` + `0x40B210` 的四元组）。因此也不能按原版「点按钮 108 → dialog
   go_next → 回 ADV」；用自动播完替代。
3. 原版第 1 章自动 `SetEffect(2)` 与其它章等按钮的差异：我方统一自动淡出。
4. 同块后文（21/107）在 `\Exit(5)` 后的播放顺序是**过场 → 后文 → 跳章**（继承
   驱动层「不终止」语义，原版疑似过场即销毁旧场景，后文不演）。
5. 真机截图验收（`GA_SHOT_DIR`）：本轮铁律禁止启动 `desktop.exe`，只跑了单测
   （含真 `Assets`/路由/真 `pescr01/03.rat` 头的测试）。无 GPU 的测试用同一份
   `.rat` 的 `scene_without_gpu` 替身，贴图上传/绘制未肉眼核对。

---

## 测试（新增 12 条：1192 passed / 7 ignored = 1199 total，基线 1187）

`apps/desktop/src/modes/adv/eyecatch_scene.rs`（7）：

| 测试 | 钉住的决策 |
|---|---|
| `duration_comes_from_the_rat_not_from_constants` | 入场/淡出/整段时长 = `(fade_in / fade_out - fade_in / fade_out)` × `(1000/fps)`；改 `fade_out`/`fps` 结果变；`fade_out==0` 用 `frame-1` |
| `auto_playback_runs_fade_in_then_fade_out_and_finishes` | 相位机：PlayingIn → 冻结时自动 SetEffect(2) → PlayingOut → hidden ⇒ Finished，约 `end_tick` 帧 |
| `ctrl_speeds_up_playback` | Ctrl ×10（`0x40E082..0x40E08C`） |
| `malformed_fps_zero_finishes_instead_of_hanging` | 畸形 `.rat` 不冻结 ADV |
| `chapter_zero_falls_back_to_one_like_the_original_init` | `0→1`（`0x40E2DC`）；非 0 原样 |
| `real_route_and_pescr03_timeline_come_from_the_file` | 真 `Assets`：路由填出第 3 章条目；`pescr01.rat` 头 fps 60/frame 170/fade_in 102/fade_out 145 → 2320 ms；sprites 空句柄不 panic |
| `production_code_has_no_rat_filename_literal` | 生产代码无 `.rat` 名字面量 |

`apps/desktop/src/modes/adv/mod.rs` `mod eyecatch_scene_tests`（4）：

| 测试 | 钉住的决策 |
|---|---|
| `exit_5_starts_eyecatch_from_route_and_freezes_then_resumes` | 真资源：`\Exit(5)` ⇒ eyecatch 出现、`eye.chapter()==3`（来自 `w098=3`）、`eye.entry()==resolve_entry(3)`（路由，非字面量）；过场期 `tick`/`handle`/直接 `advance()` 都不推进驱动与 `pages_shown`（冻结闸门）；播完自动 `advance()` 消费 deferred，L2 页显示出来（继续、不卡死） |
| `exit_5_delivery_has_already_switched_the_script_via_w101` | 真 `id.tbl`：`w101=102` 时 `Exit` 事件交付时 `driver.script_name()` 已是 `ID_0102` 的文件、`jumps()` 含其 CODE（`:5665` 注释属实的边界） |
| `exit_1_and_exit_2_do_not_start_eyecatch_and_still_continue` | `\Exit(1)`/`\Exit(2)` 不起 eyecatch、`last_exit_n` 照记、脚本照旧继续到 L2（只报告、不造假场景） |
| `exit_branch_starts_eyecatch_only_for_five_and_returns` | 结构护栏：`n == 5` 分支才调 `start_eyecatch()` 并紧接着 `return`；`start_eyecatch` 读 `driver.var("w098")`、不含 `.rat` 字面量 |
| `eyecatch_sprites_replace_adv_instead_of_overlaying_it` | 结构护栏：`sprites()` 的 eyecatch 分支在 `build_sprites` 之前、不调 `build_sprites`/`push_chapter_card`、指针最后 |

（合计 7 + 5 = 12 条新增；全量 `cargo test -p desktop --bin desktop` = **1192 passed / 7 ignored**，
基线 ff2fecc 为 1180 passed / 7 ignored；`behavior_evidence` 21 passed。）

## 变异验证

每条都只改一处、跑对应测试、然后从备份恢复（`_tmp/wire-exit-director/mutation-*.log`）：

| # | 变异 | 结果 |
|---|---|---|
| M1 | `if n == 5 {` → `if n == 250 {`（`n==5` 不再起过场） | `eyecatch_scene_tests` **3 failed / 2 passed**（`exit_5_starts_...`、`exit_5_delivery_...`、`exit_branch_starts_...` 红；`exit_1_and_exit_2...` 仍绿——它本来就不该受影响） |
| M2 | 删掉 `advance()` 开头的 `if self.eyecatch.is_some() { return; }` 闸门 | `exit_5_starts_eyecatch_from_route_and_freezes_then_resumes` **FAILED**（过场期直接 `advance()` 提前消费 deferred） |
| M3 | 删掉过场播完后的 `self.advance();` | 同上 **FAILED**（deferred 不被消费，L2 不显示） |
| M4 | `driver.var("w098")` → 常量 `1` | `eyecatch_scene_tests` **2 failed**（章号/路由条目断言 + 结构护栏） |
| M5 | `entry_ms` 的 `fade_in` 换成常量 `1000` | `duration_comes_from_the_rat_not_from_constants` **FAILED** |
| M6 | `if self.eyecatch.is_some()` → `if false && ...`（过场期退化为叠加在 ADV 上） | `eyecatch_sprites_replace_adv_instead_of_overlaying_it` **FAILED** |
| M7 | 去掉 Ctrl ×10（`let dt = delta_ms;`） | `ctrl_speeds_up_playback` **FAILED** |
| M8 | 去掉冻结时自动 `start_fade_out()` / 转 PlayingOut | `auto_playback_runs_fade_in_then_fade_out_and_finishes` **FAILED**（永不 Finished） |

8/8 全被抓住。恢复后 `Get-FileHash` 与备份一致，最终全量 + 台账两门全绿。

---

## ⚠ 2026-12-17 更正/补齐（见 [docs/126](126-eyecatch过场按钮与等待输入.md)）

本文 §A3 / §B 关于 eyecatch 的以下说法已被机器码复核**推翻**，历史正文保留不动、仅作存档：

* 「`flags & 1` = 入场完成 → 自动 `SetEffect(2)` 播完」：错。`this+0x10` bit0 在整个类里只有
  `0x40E45C`（按钮 **108**）写；入场到 `fade_in` 后**所有章**都停在静止帧**等按钮**，没有自动淡出。
  第 1 章只在「按过 108 之后的下一 tick」才 `SetEffect(2)`（`0x40E00A cmp [eax+0xc],1 / jne`）；
* 「`flags & 4` 之后永久拒收按钮」：错。每 tick 开头 `0x40DFF6 and edx,0xFFFFFFFB` 清掉，只在同一
  Update 周期内拒收第二条 `0x48AB`（`0x40E43B`）；
* 「未接 104..108 / 按钮取自 `peyeNN.tbm` 按钮表」：错。104..108 是 `.rat` obj0..4 的 `buttonID`
  （`pebtn01/00/02/03/04.t32`，172×36，位置 452,276/312/348/384/426），命中经
  `RatButtonManager`（`CGMan::PtCanClick` 的移植）；请求分别为
  `{12,3,1,0}/{13,2,1,0}/{14,2,1,0}/{4,3,1,4}/{4,3,1,5}`；
* Ctrl 只把 `dtms` ×10（`0x40E082..0x40E08C`），不触发出场；
* 第 2..10 章 108 后的出口在静态代码里没有第二条路径；本次统一「108 → GoNext 框关闭回 eyecatch →
  下一 tick `SetEffect(2)` → Finished → ADV」是**可玩性取舍**（不是原版结论），见 docs/126 §3。

---

## ⚠ 2026-12-17 19:42 补充（docs/134）

§0 的「\Exit 后脚本还继续吗：仓库现状选择不终止、继续取指，本轮不动」与 §A2/A3 关于 eyecatch 淡出后
「回 ADV 恢复」的说法，以 docs/134-继续之后双箭头与回旧章末屏-根因与修复.md 为准：

- 原版 AdvScene::Update case 15（ x42363F）对 \Exit(5) 写 {type=6, sub=1, stage=1} →  x405C70 的
  sub=1（ x405FB5 cmp eax,1 / je 0x405FFA）清空旧节点链表 ⇒ **旧脚本 \Exit(5) 同块尾巴（8 处
  「■第N章 结束■」章末屏 + 6 处 >XXXX->IDS）永不执行**。本移植已在 dv_driver.rs 对 
==5 当场兑现
  w101 章节跳转，旧尾巴不再进 deferred（
==2/1/4 仍按旧路）。
- eyecatch 淡出  x40E400 → sub_40B210(1,1,0) 后新 ADV（type 1）按 w101 直接起下一章；eyecatch 章号取
  \Exit(5) 那一帧的 w098 快照（下一章脚本开头的 w098 = N+1 不能改写它）。
- eyecatch / 叠层阶段只画一套指针（docs/134 §1/§3）。


---

## ⚠ 2026-12-17 21:25 补充更正（docs/135）

- §A2/§B：`sub=1` 清旧节点后被 `0x40E400 → sub_40B210(1,1,0)` 新建的 type 1 ADV 是**全新零状态节点**
  （ctor `0x42B620` → 子对象 `0x422250` 清零 `0x3264` 字节；`adv+0x134 = 0`）。原版 `w101/w098` 在全局 SaveData
  （`game+0x308`，`0x41C250` 读）里所以新节点仍能续章；但旧节点的对白/立绘/背景/章节三态/`.rat` 槽表随节点销毁。
- 本移植跨章复用 `AdvScene`，docs/134 只做了「旧尾巴不执行 + w101 换脚本」，没有清零节点状态 ⇒ 过场后旧章末页
  回屏 1000 ms + 第 2 章起章节卡丢失。修复：docs/135 §5（`reset_adv_node_state` / `reset_presentation_for_new_adv_node` /
  `retire_all_for_new_adv_node`）。§A2 的「新 ADV 按 w101 从 w101 起播」仍成立；补「新节点零状态」。


---

## ⚠ 2026-12-18 补充更正（docs/136 / docs/137 / docs/109 / docs/165）

**正文是 2026-12-17 当时的状态快照，保留历史；下面几点已被后续实现/文档取代：**

- **§「没有做的事」第 1 条「`\Exit(1)` → type 5 `map`、`\Exit(2)` → type 2 `slg`：本仓没有这两个场景实现」**：
  `\Exit(1)` → 舰内游走 `map` 已实现（`docs/136` §2 的范围 → docs/137 起的 `modes/map/`；测试与实现见
  `adv_driver.rs`/`adv/mod.rs` 的 map 入口）。`\Exit(2)` 的 SLG(director 2) **仍未实现**，仍只报告并按 ADV
  跳 `w101` 下一章（跳过战斗）。
- **`\Exit(4)` → 回标题（director 8 / title）已实现**（`docs/109`：`Exit4Policy::ReturnToTitle` →
  宿主 `AdvToTitle`）。
- **过场按钮 104..108 / 自动淡出**：后续实现细节以 `docs/129`/`docs/133`/docs/135 为准；`docs/133` 文末更正说明
  `RatScene::sprites_for_eyecatch()`（docs/133 正文旧称）已删除，排序改由 `docs/152` 的共享层 priority 完成。
- **`adv_driver.rs::exit_n_meaning` 的过时日志文案已更新（docs/165）**：现在 `n=1`（map）、`n=4`（回标题）、
  `n=5`（eyecatch）标「已实现」，`n=2` 明确写「SLG 未实现；仍按 ADV 跳 w101」，`n=3`/超范围写 default ADV
  已实现；`exit_observability_tests::every_n_has_a_readable_meaning` / `out_of_range_n_does_not_panic` 同步更新。
- `TBM16` 的旧结论（默认 A1 / Rgb555）见 `docs/155`：原版是 `D3DFMT_R5G6B5`，`adv/bg.rs`/`adv/place.rs` 现在用
  `DecodeOptions::default()`（docs/165）。
