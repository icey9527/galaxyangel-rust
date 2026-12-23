# 242 — 正常 ADV 中到达 SLG 0x0111 的真机验证路径 与 正常 AdvScene 的 SLG 音效泵接入点

> 2026-12-22（Asia/Tokyo），子代理 `recon-adv-preview`，**只读调研**：未改任何 `.rs`、未启动/注入任何真机窗口、未 commit。
> 基线 HEAD `f21824a`（docs/239 与 `--slg-preview` 已在仓；docs/240 只读调研已入档）。
> **写作时 docs/241 正在落盘**：工作树未提交改动 `modes/slg/{scene,real3d,render}.rs`、`modes/slg/tests/mod.rs`、
> `modes/debug/slg.rs`、`crates/rt-gfx/src/input.rs`（预览状态 / 去 debug 皮肤 / 取消夹具 / 返回 M1 / Backspace）。
> 本文涉及其行为的描述是「写作时工作树」快照，行号会随该代理继续改动而漂移，**请以符号名定位**。
> 实际执行过的只读检查只有：`desktop.exe --help`、`--debug advrun 0130.scn --verbose`（无窗口、无 GPU、不注入）、
> 只读枚举 `D:\ga\save` / `D:\ga_remake\target\release\save`、只读解 `0130.scn`/`9998.scn` 的 GBK 文本（`tools/find_dialog_scripts.py` 的只读函数）。
> **没有在真机开窗、没有点过标题/读档、没有按过 M/Enter**；所有「预期日志」都是从源码/文档/已有单测摘出的，不是本次实测。

---

## 0. 核心结论（TL;DR）

1. **`\Exit(2)` 来自真实脚本 `0130.scn` 第 178–181 行**：`<9998->IDS3100`（内联逻辑块，无台词）→
   `w004 = 0273`（`0x0111`）、`w101 = 0104` → `\exit(2)`。`AdvDriver` 在 `adv_driver.rs:3142-3148` 把
   `(w101, w004 & 0xFFFF)` 存成 Exit 帧快照并返回 `Advance::Exit{2}`；`AdvScene::apply_advance`（`adv/mod.rs:7885-7895`）
   调 `start_slg()`（`:3886`）→ `SlgScene::start(assets, payload=0x0111)` → `mp01_1_1.tbl` 等待态（`awaiting_order=true`，冻结在 frame 0）。
2. **最短真机路径不需要改代码，但不在 `--adv` 里，而在默认入口**：
   `target\release\desktop.exe`（无参）→ 标题 → 读档 → 槽 **ga01**（`D:\ga\save\ga01.sav`，1431 B，与 `target\release\save\ga01.sav` SHA256 相同）
   → 恢复页「那么，战斗开始！」→ Enter → 「明白！」→ Enter → 2.0 s `\gFade` 转场 → `9998.scn IDS3100` 逻辑
   → `\Exit(2)` → SLG 等待态 → **M**（按下即触发 `SlgKey(0x4D)`）→ 装载真实预览但仍等待 → **Enter**（松开触发 `Confirm`）→ 真实子集预览运行。
   `docs/177 §7.1` 有「标题→读档槽 1→9998 `\Exit(2)`→`[SLG] 载入 mp01_1_1.tbl`」的旧版真机记录；M 预览段是 docs/239 后新增、**未见真机记录**。
3. **`--adv` 单独启动不读档**：`pick_script(None)` 取新游戏起点 `0000.scn`，一路到 `0130.scn` 很远；`--adv --script 0130.scn`
   （或 hash `0x36B963ED`）会从 `0130.scn` 的第一个场景 `IDS0103` 冷启动：本次 `--debug advrun 0130.scn --verbose` 实测
   到第一个 2 选项 `Choices` 前已有 **15 屏对白**（step 64），选项为「再确认一次」/「没那个必要」；选第二项后还有 3 屏才到 `\Exit(2)`。
   冷启动还可能缺前文 flag。**都不是最短路径**。
4. **`--slg-preview` 与 `--debug slg --cam-script m2key/m2heavy` 是独立 debug 沙箱（`Sandbox`），不是正常 AdvScene 上下文**；
   它们能响是因为 `Sandbox::drain_sfx_events`（`modes/debug/slg.rs:1339`）在消费事件。**正常 AdvScene 一条 SLG 音效都没接**。
5. **正常 `AdvScene` 无任何 SLG SFX 泵**：`AdvScene::tick` 的 SLG 分支（`adv/mod.rs:4442-4452`）只做 `slg.tick` + `take_outcome`，
   从不 `drain_sfx_events()`；`AdvScene` 里也没有 `SlgSfx` 字段（只有系统 UI 音 `sfx: Option<SysSfx>` 与驱动里的 ADV 音频 `ChannelSet`）。
   在 M 预览中 `push_sfx_event` 是真实被调用的（`debug_m2approach_step` 的 WE200/WE202/0x1002 分支），事件进 `sfx_events`
   但无人取走 → **无声**，队满 64 条后最旧的被静默丢掉。**默认 M1 占位路径不产生任何事件**（已有单测钉住）。
6. **最小接入点很小（小 ~1–2 h 含测试）**：把 `SfxTickPlan`/`plan_sfx_tick` 从 `modes/debug/slg.rs` 提到可共用处（或 `audio/slg_sfx.rs`），
   在 `AdvScene` 加 `#[cfg(feature="debug-tools")] slg_sfx: Option<crate::audio::slg_sfx::SlgSfx>`，在 `tick` 的 SLG 分支里
   `slg.tick` → `take_outcome` → `drain_sfx_events()` → 共用 `play_sfx_tick(&mut self.slg_sfx, &events)`；`apply_slg_outcome` 出栈时把 `slg_sfx = None`（Drop → stop/join）。
   空事件直接 return、不构造 `SlgSfx` → **默认 M1 零变化、零音频开销**（仍需逐帧空 drain，代价可忽略）。
7. **必须诚实说明的边界**：`SlgSfxEvent` 队列、`audio::slg_sfx` 模块、M 键、预览全部是 `debug-tools` 限定；`--no-default-features` 发布构建既没有 M 预览
   也没有 `SlgSfxEvent`，且默认 M1 永不发事件 → **泵在正式构建里无事可做**。是否「非 debug 构建也编译泵」见 §6.3（中，非当前必需）。
   另：docs/241 的 `PreviewSnapshot` 把 `sfx_events` 一起拍快照/恢复（`scene.rs:840`），泵每帧都取空队列后「恢复旧队列」才不会把已播事件复活/丢最后一批——见 §5.4。

---

## 1. 正常 ADV → SLG 0x0111 的触发链（源码事实）

### 1.1 入口分派

| 入口 | 去向 | 是否读存档 | 备注 |
|---|---|---|---|
| 无参数 `desktop.exe` | `Action::Default` → `modes::title::windowed_game(mode)`（`main.rs:136`） | 标题「读档」走 `LoadedSaveGame` → `AdvSession::start` | **唯一「正常玩家流程」入口**；标题/ADV 同窗无缝 |
| `--adv`（±`--script`/`--mode`） | `Action::Adv` → `modes::adv::windowed_adv(script, mode)`（`main.rs:127`，`adv/mod.rs:459`） | **否**（没有 `--save/--load` 参数；`cli.rs` 只认 `--script/--mode/--fullscreen/--logical-size/--encoding`） | `pick_script(None)`（`adv/mod.rs:350-409`）取 `id.tbl[ID_0001]` = `0000.scn`；`driver.start_first()` + 首屏 `advance()` |
| `--slg-preview` | `run_slg_preview` → `modes::debug::slg::run_preview`（`main.rs:145`） | 否；payload 固定 0x0111 | 独立 SLG 沙箱，不是正常 AdvScene 上下文；无 debug-tools 构建 exit 1 |
| `--debug slg …` | `modes::debug::slg::run` | 否；payload 由参数 | 独立 SLG 沙箱；`--cam-script m2key/m2heavy` 等 |
| `--debug advrun SCRIPT` | `DebugCmd::AdvRun` → `modes::debug::advrun::run` | 否；只跑 `AdvDriver`（无 AdvScene、无 GPU、无音频） | 诊断用；不 tick SLG；遇 `Choices` 不会自动选（会原地打转直到上限） |

- `--mode story|shipwalk|battle|cutscene` 只影响 `GameMode::ambient_windows`（UI 窗口集，`adv/mod.rs:734-742`），**不推进剧情、不改变脚本起点**；默认 `story`。
- `--script` 的解析见 `parse_script_arg`（`adv/mod.rs:340-374`）：接脚本名（`0130.scn` 或纯 4 位 `0130`）与 hash（`0x36B963ED` / `36B963ED`）。

### 1.2 `\Exit(2)` 的驱动层与 `start_slg`

1. `adv_driver.rs:3142-3148`（`exit_requests_slg(n)`）：取 `w101 = vm.var("w101")`、`payload = (vm.var("w004") & 0xFFFF) as u16`，
   `exit_slg_snapshot = Some((w101, payload))`、`exit_slg_next_script = Some(w101)`，`pending_exit = None`，返回 `Ok(Advance::Exit{ n: 2 })`。
   —— **不跳章、不预取 Exit 后文、`finished` 不置真**。
2. `AdvScene::apply_advance`（`adv/mod.rs:7885-7900` 附近）收到 `Advance::Exit{2}` → `self.start_slg()`。
3. `start_slg`（`adv/mod.rs:3886-3934`）：
   - `take_exit_slg_snapshot()` 取 `(w101, payload)`（一次性）；没有快照 / `self.assets` 为 `None` → 打日志并返回 `false`（留在 ADV 继续取指，不卡死）。
   - `SlgScene::start(assets, payload)`（`modes/slg/scene.rs`；`start_with` 载入 `mp01_1_1.tbl`/`mp01_2_1.tbl`）→ 成功则 `apply_save_pilot_growth`，打印
     `[SLG] \Exit(2) → SLG M1 开发占位（payload=0x0111 = w004&0xFFFF；Exit 帧快照 w101=104）：mp01_1_1.tbl；6 个我方 / 13 个敌方、计时 900s；**简化规则占位，非原版 1:1**（docs/177）`
     以及 `SlgScene::summary()` 的多行 `[SLG] …`；`reset_presentation_for_new_adv_node()`；`self.slg = Some(slg)`。
   - `SlgScene::start_with` 结束还会 `println!("[SLG] {init}")`：`[M1 开发占位] 载入 mp01_1_1.tbl (ST0111)：AW 6 存活 / 6 初始，EF 13 存活 / 13 初始；计时 900s（#20=15×60）；#26=OFF；规则 …`
4. 此后：
   - `AdvScene::tick`（`:4442-4452`）：`if self.slg.is_some()` → `slg.tick(dt)` → `slg.take_outcome()` → 有 outcome 则 `apply_slg_outcome` → `return`（ADV 全冻）。
   - `AdvScene::handle`（`:5021-5031`）：`if self.slg.is_some()` → `slg.handle(event)` → `take_outcome`（通常 None）→ `return`（输入全归 SLG，不穿透）。
   - `AdvScene::advance`（`:7685`）与 `sprites`（`:7535`/`:8132`）都有对应闸门。
   - `AdvScene::busy` 含 `self.slg` 保活（SLG 等待态 `busy()` 仍为 true：`SlgScene::busy` 在 `awaiting_order` 时保活）。
5. 胜利回写/路由在 `apply_slg_outcome`（`:3937-3990`）：`self.slg.take()` → 写回/打印 → `slg_gc.push(slg)` →
   `Advance`（type 1）→ `finish_slg_to_next_adv_chapter`（`:3994`，按 Exit 快照 `w101=104` 跳 `ID_0104 → 0140.scn`）。

### 1.3 真实脚本内容（只读解自 `D:\ga\Dat`，GBK）

`0130.scn`（容器 `gadat001.pak`，2642 B 解压后，共 183 行）；与本路径相关的尾部：

```text
 128: \Speaker(007)
 129: \Face(221,0,221,0)
 130: \Voice(198010_BL…)
 131: @1(
 132: 需要再次确认作战内容吗？
 133: @@)
 ...
 139: @(ss
 140: \SelStart(0)
 141: 再确认一次
 142: 没那个必要
 143: @)ss
 144: [
 145: flg0000 == 1
 146: ]{
 ...
 153: >L0130001
 154: }
 155: [
 156: flg0001 == 1
 157: ]{
 158: \Speaker(001) … @1(不，没这个必要。各位，做好准备了吗？@@)
 164: \Speaker(001) … @1(那么，战斗开始！@@)        ← L167
 169: \Speaker(099)                              ← ga01 的 var2 PC = 2473 = 本行行首
 170: \Face(0,0,0,0)
 171: \Voice(GA198011_BL,3)
 172: @1(
 173: 明白！
 174: @@)
 175: }
 176: \BGM(0,037,3,2.0,0)
 177: \gFade(0,0,2.0)
 178: <9998->IDS3100
 179: w004 = 0273
 180: w101 = 0104
 181: \exit(2)
 182: }/
```

`9998.scn` 第 1–28 行是 `IDS3100:{ … }/`：内部只调用 `<9998->IDS3000`/`IDS3001` 并给 `w004/w005..w008/w034/w045/w056/w067/w070` 等赋值，
**没有任何 `@1(` 台词、没有 `\Wait`/`\gFade`、没有找到 `\Exit`**。它紧跟在上面的 `\gFade(0,0,2.0)` 之后内联执行；执行完回到 `0130.scn` 第 179 行，
`w004=0273` 覆盖前面逻辑的结果、`w101=0104`，然后 `\exit(2)`。
- 关键：`w004`/`w101` 是在 `IDS3100` **之后**由 `0130.scn` 的 179/180 行写的 → 即使 `IDS3100` 把 `w004` 改成别的值，最终 payload 仍是 `0x0273 & 0xFFFF = 0x0111`。
- 选「再确认一次」(第一项) 会进入 `flg0000==1` 分支并 `>L0130001` 回到选择（循环）；选「没那个必要」(第二项) 才走上面直达 `\Exit(2)` 的路径。
  所以冷启动 `--adv --script 0130.scn` 若在 `Choices` 选错会回到同一处再问一次——不会坏档，但需要再选第二项。

### 1.4 存档与读档落点（只读核对，未泄露其它内容）

`D:\ga\save`（只读枚举；只列名/大小/时间）：

| 文件 | 大小 (B) | mtime | 说明 |
|---|---:|---|---|
| `ga00.sav` | 84 | 2026-12-18 18:20:32 | 设置档（GAS1），不是进度槽 |
| **`ga01.sav`** | **1431** | **2025-04-18 02:30:58** | **大档（GAP0，var2 有效）；本路径要读的** |
| `ga02.sav` … `ga09.sav`, `ga11.sav` | 294…1866 | 2025-03-24 | 其余进度槽（未使用） |
| `ga10.sav` | 350 | 2025-03-24 14:19:06 | 未使用 |

- `D:\ga\save\ga01.sav` SHA256 = `F30417B6D7739C5A27A17484A72D267F5C435015BA0EC9F1B77CCA6A9B33F092`；
  `D:\ga_remake\target\release\save\ga01.sav` 与它**逐字节相同**（同 SHA256、同 1431 B）。
- 但 `target\release\save\` 里另有 2026-12-18 写出的 `ga00.sav`(167 B)、`ga10.sav`(896 B) 等，**默认「最新槽」可能与 `D:\ga\save` 不同**。
  所以推荐显式 `GA_SAVE_DIR=D:\ga\save`（或鼠标点第一行槽），不要依赖 exe 旁边 `save\` 的默认焦点。
- 存档目录解析顺序（`modes/title/saveload/slots.rs:501-523` `default_save_dir`）：
  `GA_SAVE_DIR`（看起来像存档目录就用它，否则当根目录补 `save`）→ 可执行文件同级 `save\`（`target\release\save` 存在）→ 开发机 `D:\ga\save` → 相对 `./save`。
- `ga01.sav` 的续播（`docs/114/116`、`adv_driver.rs:10185-10236` 单测 `real_large_save_first_screen_is_the_page_saved_in_var1_then_pc_gives_the_next` 已钉住）：
  - `var2` 文件名 `0130.scn`、字节 PC `2473` = 第 169 行 `\Speaker(099)`；`var1+508` 页区是存盘时那一屏 **「那么，战斗开始！」**（说话人 001，背景 053，BGM 037）；
  - `AdvSession::start`（`adv/mod.rs:10238`）→ `prepare_adv_driver`（`:10337`）→ `resume_plan`（`SavedState`）→ `start_at_line` + `restore_saved_scene`；
  - 第 1 次 `advance()` 直接交出 `var1` 恢复页（不取指）；玩家下一次确认才从 PC（169 行）取指：
    `\Speaker(099)` `\Face`（FrameCost，同一两次推进内到下一屏）`\Voice` → **「明白！」**（speaker 099）；
  - 再确认一次 → 离开 `[flg0001==1]` 块 → `\BGM(0,037,…)`、`\gFade(0,0,2.0)`（`Advance::Transition 2000 ms`，转场期间输入被拒：
    `[转场] 淡变/换场进行中，点击与回车暂不推进（原版 \`adv+0x130 == 2\`）`，`adv/mod.rs:7052`）→ 2 s 后内联 `9998 IDS3100` + `w004=0273`/`w101=0104` → `\Exit(2)`。
- 读档恢复 log 关键串（`adv/mod.rs`）：`[读档恢复] 槽 1 → 脚本 0130.scn · 恢复 N 个 flag`（N 以实测为准）；`[读档恢复] var1：首屏 = 存盘时那一页（1 行）…`；
  `[读档续播] …`。之后 Exit 时出现 §1.2 的 `[SLG] …` 行。
- 为什么不用 `target\release\save` 的 ga10：其内容是 remake 侧 2026-12-18 写出的进度，不是本路径前提，且其存档内时间可能更新 → 读档默认焦点会落到它而不是 ga01。

### 1.5 SLG 等待态与 M 键（docs/239；含 docs/241 工作树改动）

- 进入后 `awaiting_order=true`：`SlgScene::tick` 在 `if self.awaiting_order { return; }` 之前只推 HUD 淡入/折叠/RAT 计时；`frame` 保持 0，不推进单位/计时。
  屏幕上仍是真实 3D + 真实 HUD + 等待提示（M1 占位）。**不按键会一直等，不会自动开打/自动失败**（docs/177 §4.6）。
- `SlgScene::handle`（`scene.rs:2462` 起）事件分派：`InputEvent::SlgKey(vk) => self.handle_slg_key(vk)`；`Confirm` 与 `Click`、`Cancel` 的默认语义。
- 物理键 → 事件（`crates/rt-gfx/src/input.rs:554` `slg_key_vk` + `:647-666`）：
  - **`M`（`KeyCode::KeyM`）只在 Pressed 产生 `SlgKey(0x4D)`**；自动重复被丢弃（M 不在 repeatable 列表）。**按下即触发**，不必等松开。
  - `Enter` 走既有语义表：**松开（Released）才产生 `InputEvent::Confirm`**（`input.rs:668-...`）；`Click` 在左键松开时由窗口层合成。
  - docs/241 工作树：`Backspace` 只在 Pressed 产生 `SlgKey(0x08)`（仅 SLG 预览返回用，Released 无事件）。
  - `Shift+M` 是 `0x804D`，`handle_slg_key` 用 `vk & 0x7FFF` → 同 `0x4D`（单测已覆盖）。
- `handle_slg_key`（`scene.rs:2685-2713` 工作树）：`0x08`（预览中 → `debug_preview_return("Backspace")`）；`0x43` C 切机位；小键盘平移/缩放；`0x4D` → `debug_preview_load_on_m()`。
- `debug_preview_load_on_m`（`scene.rs:2723` 工作树）触发条件：`awaiting_order && payload==0x0111 && debug_m2approach.is_none()`；
  动作：`ensure_real3d()` → 对会被改动的 M1 状态 + 3D 世界矩阵 + 相机拍 `PreviewSnapshot` → `debug_m2heavy_setup_impl(true,true,/*preview=*/true)` → `debug_m2approach_view()`；
  **保持 `awaiting_order=true`**（仍等 Enter/左键 Confirm）。重复 M / 其它 payload / 已开打 / 已启用路线 = no-op。
- 工作树的预览提示（`scene.rs:2778`）：`[SLG] 真实战斗预览已装载：MU101 对 MU201（WE200+WE202 单舰子集，非原版完整战斗）；按 Enter/左键 开始 · Backspace 取消并返回 M1 等待 · 预览不结算原版胜负/不回写剧情`；
  setup 仍会打 `[SLG-WE200]`/`[SLG-WE202]` setup 行（旧文 `[SLG-DEMO] m2heavy：` 横幅在 preview=true 时是否还在见 §2.4 的提醒）。
- Confirm/Click（`scene.rs:2589-2618` 工作树）：若预览活动且**未结束** → 直接 `return`（**不会**走 M1 `issue_all_attack`，也不会再次 `issue_all_attack` 注入任务；开打由 preview 状态自己驱动 `debug_m2approach_step`）；
  若**预览已结束** → `debug_preview_return("Enter（预览结束）")` / `Click`；只有**未装载预览**（默认 M1）才 `awaiting_order=false; issue_all_attack()`。
- `Cancel`（Esc）在预览活动时被忽略（工作树）；未装载时保持 M1「不下令开打看 GameOver」旧语义。`standalone --slg-preview` 的 Esc 由窗口层直接退出。
- 预览中按 **Backspace** → `debug_preview_return("Backspace")`：恢复 `PreviewSnapshot`（units/timer/frame/battle_elapsed/dt_ring/…/awaiting_order/sfx_events/3D 世界矩阵/相机）→ `awaiting_order=true`、`debug_m2approach=None`，等待态重新冻结；之后 Enter/左键走**默认 M1 占位**。

---

## 2. 最短真机路径（推荐：默认入口 → 读档 ga01 → 真实 Enter 到 SLG → M → Enter）

> 这条路 **不改代码**、走的是正常 `windowed_game → LoadSlot → AdvSession → AdvScene::handle/tick → start_slg → SlgScene` 生产代码。
> 前提：release exe 含 `debug-tools`（M 预览仅此时存在）。`target\release\desktop.exe`（10,488,832 B，2026-12-22 13:05:37，
> SHA256 `F62EEC89A286F512FD48A58EE16BDD4E90708E73759234AA5A8B2F2AA97A02C1`）的 `--help` 列出 `--debug` 与 `--slg-preview` → 含 debug-tools；
> 该二进制是 docs/241 落盘**之前**的构建，工作树改动未编进去（要验证 241 行为需重新构建）。

### 2.1 启动命令（PowerShell，从 `D:\ga_remake`）

```powershell
$env:GA_SAVE_DIR = 'D:\ga\save'          # 可选但推荐：让 LOAD 的默认「最新槽」= ga01（按存档内时间，不是文件 mtime）
& .\target\release\desktop.exe            # 无参数：默认玩家入口（title → load → ADV）；不要加 --adv / --debug
```

- 若不想设 `GA_SAVE_DIR`：不要直接回车，**用鼠标点第 1 行槽位（ga01）**。`target\release\save\ga01.sav` 与源档一致，但同目录还有更新的 ga10。
- 不要用 `--adv` 代替（不读档）；`--mode` 保持默认 `story`。
- 窗口为 640×480 逻辑分辨率；高 DPI 下物理像素可能放大（工具里用 logical 坐标/DPI-aware 换算）。

### 2.2 步骤卡（推荐「键盘即可」版；全部为真实窗口键，Enter=按下+松开）

**前提**：启动后等到标题入场动画结束（`ptscr00.rat` 的 `fade_in=59` 帧 ≈ 1 s；入场期 `entrance_in_progress()` 会忽略回车/导航）。按下面顺序：

| # | 操作 | 期望（屏幕） | 期望（stdout 关键串，按出现顺序） |
|---|---|---|---|
| 1 | 标题：`Down` ×1 → `Enter` | 选中「读档」（标题第 2 个按钮 `ptbtn01`，逻辑中心约 (320,308)），进入 `pfscr00.rat` | `回车 → 选中 buttonID 2 · …`（标题按钮 2 = load）；随后 `[SAVELOAD] Load 模式扫描 D:\ga\save：11 个非空槽`、`[SAVELOAD] 禁用空槽 …；最新槽锁定 Some(210)`（ga01 是时间最新） |
| 2 | 等入场结束（SAVELOAD `fade_in=17` ≈ 0.3 s；文字 300 ms；建议等 ~0.8–1.0 s） | 槽列表/底部按钮 Armed；当前逻辑选中槽 = ga01（button 210，第一行，矩形 (66,73)-(576,100)，中心 (321,86)） | —（按太早会打印「入场动画还没播完…忽略」） |
| 3 | `Enter`（若用鼠标：直接左键点第一行中心 (321,86)） | 弹出 `pdscr01.rat` 读档确认框 | `[DIALOG] … dialog.tbl type = … · LoadSlot { slot: 0 } …`（`PendingDialog` 的日志） |
| 4 | 等弹窗入场 `fade_in=12` ≈ 0.2 s（建议等 0.4 s；弹窗默认逻辑选中 = 按钮 110「是」，按钮按 id 升序）→ `Enter` | 弹窗淡出 → SAVELOAD 退场到黑 → 进入 ADV，显示存盘页「那么，战斗开始！」（说话人 001） | `[DIALOG] 按钮 110 → …`；`[读档恢复] 槽 1 → 脚本 0130.scn · 恢复 N 个 flag`；`[读档恢复] var1：首屏 = 存盘时那一页（1 行），背景 Some(53)，小头像 Some(3)，…，BGM Some(37)`；`[读档续播] …0130.scn…行 169…`；`音频：已开启…`（无声卡则「未开启 → 静音运行，剧情照常」） |
| 5 | 等这幅页文字打完（默认速度约几百 ms；若还没打完先按一次只会补全文字）→ `Enter` | 下一屏「明白！」（speaker 099，小头像/立绘清空） | 无 `[SLG]`；可能见 `[画面过渡]` 否；这是 `NextLine`（先 `Face` FrameCost 同两次推进内到位，约 1–2 帧） |
| 6 | 等「明白！」打完（该页通常 3 字很快）→ `Enter` **一次** | 画面过渡（2.0 s）→ 自动进入 SLG 等待态（真实 3D + HUD；冻结 frame 0） | `[画面过渡] 脚本暂停 2000 ms（原版此处不取指）`；若在 2 s 内抢按 Enter 会见 `[转场] 淡变/换场进行中，点击与回车暂不推进（原版 \`adv+0x130 == 2\`）`（**被拒，不算**）；2 s 后 `[跳转] → IDS3100（9998.scn）`（工作树/驱动日志，可能带「跳转」字样，具体以驱动为准）；然后：`[SLG] \Exit(2) → SLG M1 开发占位（payload=0x0111 …；Exit 帧快照 w101=104）：mp01_1_1.tbl；6 个我方 / 13 个敌方、计时 900s；**简化规则占位，非原版 1:1**（docs/177）`、`[SLG] [M1 开发占位] 载入 mp01_1_1.tbl (ST0111)：AW 6 存活 / 6 初始，EF 13 存活 / 13 初始；计时 900s（#20=15×60）；#26=OFF；规则 …`、以及多行 `summary()`（首行 `SLG M1 开发占位 · mp01_1_1.tbl (payload=0x0111, …, 非 1:1)`，含 `状态: 等待指令（未开打）…`、`busy=true`、`frame=0`） |
| 7 | **SLG 等待态下按 `M`（按下即触发，随后松开）** | 仍在等待态（画面/HUD 不变，直到 Enter）；SLG 日志出现装载提示 | `[SLG] 真实战斗预览已装载：MU101 对 MU201（WE200+WE202 单舰子集，非原版完整战斗）；按 Enter/左键 开始 · Backspace 取消并返回 M1 等待 · 预览不结算原版胜负/不回写剧情`（docs/241 工作树文案）；setup 行（`[SLG-WE200] …` / `[SLG-WE202] setup：…`）。**此期间没有任何 `[SLG-SFX] drain:` / `[SLG-WE200-SFX] … play` 输出 → 现状无声的铁证**（见 §5） |
| 8 | `Enter`（松开触发 Confirm） | 预览开始：MU101 真实移动子集接近 MU201、WE200 槽 0 机关炮 / WE202 槽 3 导弹开火；MU201 HP 30000 被真实扣减；无 debug 横幅，无 M1 占位夹击（待实现后按 241 视觉） | `[SLG] 真实战斗预览开始（收到确认）：MU101 对 MU201（WE200+WE202 单舰子集，非原版完整战斗）→ 真实移动/实弹/击毁爆炸；不进入 M1 占位开火/judge/finalize/outcome；按 Backspace 可随时结束预览并返回 M1 等待；预览不结算原版胜负、不回写剧情`（工作树文案）；随后 `[SLG-WE200] …` / `[SLG-WE202] …` 逐帧真实弹道/命中日志；**不应**出现 `[M1占位命令] … 全军攻击` 或 `判定 code=…` |
| 9 | （可选，不想等自然结束）中途按 `Backspace`；或等预览自然结束后按 `Enter`/左键 | 恢复 M1 等待态（回到「等待指令（未开打）」；MU201 HP 回 30000、MU103 未被夹具压血） | `Backspace`：`[SLG-PREVIEW] 预览返回（Backspace）：已恢复进入预览前的 M1 状态 → awaiting_order=true frame=0 timer=900.000s battle_elapsed=0.000s last_code=None outcome=None；debug_m2approach=None；预览帧数=… preview_finished=false；MU103 hp=… alive=true；按 Enter/左键 仍走默认 M1 占位（不结算原版胜负/不回写剧情）`（工作树文案，部分字段以实测为准）；自然结束：`[SLG-PREVIEW t=…s f=…] 真实战斗预览结束：MU201 被击毁（WE200/WE202真实子集；不结算原版胜负）｜killer=… MU201 hp=0 alive=false；MU103 hp=… alive=true（未被夹具改动）；last_code=None win=None outcome=None；不进入 M1 judge/finalize；按 Backspace 或 Enter/左键 返回 M1 等待`；结束帧再 Enter → `[SLG-PREVIEW] 预览返回（Enter（预览结束））：已恢复…` |
| 10 | （可选，验证 241 之后 M1 路径仍可通关）在恢复后的 M1 等待态再按 `Enter` | 默认 M1 全军攻击：约 9.5 s 后全歼 13 EF（code=1）→ 0.6 s 收尾 → 回 ADV `0140.scn` | `[SLG] [M1 开发占位] mp01_1_1.tbl 全军攻击：6 个我方 → [("MU100", Some("MU201")), …]`；`[SLG] [M1 开发占位] 判定 code=1（全歼敌军舰队（#200，敌方存活数 == 0））@t≈9.5s frame=… → 0.6s 收尾`；`[SLG] 收尾（code=1）：…`；`[SLG] → type 1（ADV）：STAGE #26=OFF（mp01_1_1 等）…`；`[SLG] 胜利回写（M1 最小集合，docs/175 §8）：…`；`[SLG] type 1：按 Exit(2) 快照 w101 跳到 0140.scn（驱动 jumps=…），恢复 ADV 取指（新章首屏）` |

**关于轮询/节奏**：本文用「等文字打完再 Enter」而不是固定毫秒数，因为真实窗口的 dt 由墙钟驱动、帧率不定（文档记录真机曾约 120 Hz）。
若一定要用固定帧：
- SLG 自身 `frame` 只在 Confirm 之后每 tick +1；等待态 `frame=0` 不动。
- 默认 M1 从 Confirm 到 code=1：`@t≈9.50–9.51 s` 游戏时间（60 fps 测试 `frame≈570`；120 Hz 真机 `frame≈1148`，docs/177 §7.1 实测 `@t=9.50s frame=1148`）；收尾 `>0.6 s` 后出栈。
- M 预览参考 `docs/239`：`--cam-script m2key`/m2heavy 在调试沙箱固定 60 fps 下 `PASS frames=3309`（≈55.15 s 游戏时间；`frame` 是渲染帧计数，含等待帧时会不同：真实窗口等待计入渲染帧但 SLG 的 `frame` 在 awaiting 冻结）。
  docs/241 自然结束的时点 = MU201 被击毁 + 击毁爆炸（3.0 s）播完，沙箱帧数相近，以实际日志为准。不等它就用 `Backspace` 立刻返回验证。

**鼠标版等价**：标题左键点击读档按钮中心 ~(320,308)（`ptbtn01`，182×30 @ (229,293)）；SAVELOAD 左键点第一行 (321,86)；
确认框用 Enter（或点「是」按钮）；ADV 页可左键 Click 等价 Enter；SLG 里左键 Click 等价 Confirm（但要避开底部 HUD 折叠条、相机手柄区）。
键盘版的好处是不依赖 DPI/窗口位置，推荐自动化优先键盘。

### 2.3 预期关键日志汇总（按阶段，可直接 `Select-String`）

- 读档：`\[读档恢复\]`、`\[SAVELOAD\] Load 模式扫描`、`最新槽锁定`、`\[DIALOG\] .*LoadSlot`。
- 到 Exit2：`\[SLG\] \\Exit\(2\) → SLG M1 开发占位`、`\[SLG\] \[M1 开发占位\] 载入 mp01_1_1\.tbl \(ST0111\)`、`payload=0x0111`。
- 等待：`状态: 等待指令（未开打）`、`frame=0`。
- M 装载：`真实战斗预览已装载`（工作树文案以最终为准）。
- 开打：`真实战斗预览开始（收到确认）`（工作树文案）；**不应**有 `\[M1占位命令\]`/`判定 code=`。
- 结束/返回：`\[SLG-PREVIEW`。
- （泵合入后新增）`\[SLG-SFX\] drain: BeamStart×…`、`\[SLG-WE200-SFX\] fire04 attempt/play`、`\[SLG-WE202-SFX\] …`（见 §5/§6）。

### 2.4 当前工作树里预览结束时序的注意点（docs/241 在写）

- 旧 `--debug slg --cam-script m2heavy` 仍是 debug 横幅 + MU103 夹具 + GameOver（`debug_m2heavy_setup_impl(..., preview=false)`）；
  M 键 / `--slg-preview` / m2key 走 `preview=true`。**两种路线共用同一套 `debug_m2approach_step` 真实子集**，仅皮肤/收尾/返回不同。
  若在正常 ADV 的 M 预览里看到 `[SLG-DEMO] m2heavy：` 横幅或 `[SLG-SFX]` 缺失，先确认 `preview` 标志/构建时间。
- 预览结束帧不会产生 `SlgOutcome`（`take_outcome()` 对预览恒 None？至少源码注释明确「不进入 M1 judge/finalize/outcome」），所以 `apply_slg_outcome` 不会被预览触发；
  返回 M1 等待后才可能由默认 M1 触发 Advance。**不要**把「预览不 GameOver」当成失败/卡死。
- 预览中确认后 `awaiting_order=false`，`SlgScene::tick` 会正常推进 `frame`、`dt_ring`；返回时快照把它们恢复为进入前的值。
- 由于 `PreviewSnapshot` 含 `sfx_events`（工作树 `scene.rs:840`），接泵后「先 tick 后 drain」的时序是正确性的前提，见 §5.4。

### 2.5 常见坑

1. **没有 `--load`/`--save` CLI**，`--adv` 不能读档；只有默认入口的标题读档能拿到 ga01 的 var1 页/var2 PC/flags/BGM 恢复。
2. **不要省掉「等入场/等转场」**：标题 59 帧、SAVELOAD 17 帧、弹窗 12 帧入场期输入被吞；`\gFade(0,0,2.0)` 的 2 s 期间 Enter 被拒（有明确日志）。
   连按 Enter 不会「攒着」，只是多打印几条拒绝/忽略。
3. 用 `GA_SAVE_DIR=D:\ga\save` 时读档默认焦点就是 ga01（按 `SlotTable::newest_slot_index` 的**存档内时间**，不是文件 mtime）；
   不设时 exe 旁边 `target\release\save` 会被选中，默认焦点可能是 ga10。
4. SLG 画面内**先确认等待态日志已出现**再按 M；若 M 在 ADV/转场期间按只会被 ADV 当普通键吞掉（不报错）。
5. **M 是按下触发，Enter 是松开触发**；用脚本发键须发「down + up 成对」（`tools/send_key.ps1` 的 `keybd_event` down/up 即如此）。长按 M 不会重复装载（自动重复被丢弃/`debug_m2approach.is_some()` 二次保护）。
6. 预览中 Enter/左键在结束前**不会**开打/不会重装；Esc 在正常 SLG 预览中被忽略（不要用 Esc 企图取消；取消用 Backspace）。
7. 预览结束后回 M1 等待；若还要验证默认 M1 通关需**再按一次 Enter**。
8. 真机没有音频设备：`[SLG-SFX] warning: … → silent` 一次性、不 panic；`--adv` 的 ADV 音频也会打印「音频：未开启…静音运行」。

---

## 3. 其它入口评估（为什么不是最短）

- **`--adv`**：`windowed_adv` → `pick_script(None)` = `0000.scn`（新游戏）；到 0130 要过 0000→0100→0110（OP `\movie`、长篇旁白）→…，不是最短。且 `windowed_adv` 没有 `loaded_save` 路径，不能复用 `AdvSession::prepare_adv_driver` 的读档恢复。
- **`--adv --script 0130.scn`（hash `0x36B963ED`）**：从 `IDS0103` 首场景冷启动。本次只读实测：
  - `--debug advrun 0130.scn --verbose --max-steps 800 --list-scenes`：`场景数：1`、`IDS0103`；step 2…63 有 **15 次 `NextLine`**，step 64 起 `Choices | 2 个选项`（停在「这个嘛……」）；
  - 逐行解脚本：选项「再确认一次」/「没那个必要」；选第二项后 3 屏「不，没这个必要。各位，做好准备了吗？」「那么，战斗开始！」「明白！」→ `\BGM`/`\gFade` → `IDS3100` → `\Exit(2)`。
  - 因此最少 **15 次 Confirm + 选第二项（Down + Enter 或点） + 3 次 Confirm**，还得等 2 s 转场；且缺存档 flags；`windowed_adv` 没有 `--auto`，全手动。仅当不想碰标题/存档时的备用。
  - 说明：`advrun` 遇 `RatHold` 会自动放行（无 .rat 时间轴），`Wait` 会连打；其 step 数≠真实窗口按键数。
- **`--slg-preview`**：`run_preview` → debug `Sandbox`（payload 0x0111，cam_script `m2key`，auto=none，max_frames=200000，窗口标题「真实预览」）；它从 `SlgScene::start` 直接开始（**没有经过 `\Exit(2)`/`start_slg`/AdvScene**），`Sandbox` 自己消费 SFX → 有声。适合验证 SLG 预览视觉/声音/241 行为，但**不能**证明「正常 AdvScene 上下文」。
- **`--debug slg --cam-script m2key/m2heavy/m2approach/…`**：同上，独立沙箱，非正常上下文；旧 m2heavy 仍是 debug 皮肤+夹具+GameOver。
- **`--debug advrun`**：只跑 `AdvDriver`，不构造 AdvScene、不 tick SLG、不处理音频/输入；仅用于脚本/跳转诊断（本次用它证实 0130 冷启动 15 屏 + Choices）。

---

## 4. 若必须无人值守：debug-only 真机测试命令/env（仅方案，未改代码）

目标：跳过「标题→读档」的鼠标/时序，让真实窗口里的 `AdvScene` 从**真实存档**出发走到 `\Exit(2)` → `SlgScene`，然后仍用**真实窗口键**（OS 级 SendInput/keybd_event）发 M/Enter 走 `AdvScene::handle → SlgScene::handle`。
（没有现成开关可用：`debug_hooks.rs` 只读 `GA_SHOT_DIR/GA_SHOT_EVERY/GA_DUMP_WAV/GA_DUMP_OUT/GA_BTN_DEBUG/GA_LIST`；`GA_PREVIEW_AUTO_CONFIRM` 只在 `debug run_preview` 读；`adv/mod.rs` 不读任何 env。）

### 4.1 方案 D1（推荐，改动最小）：在 `windowed_adv` 加 debug-only 存档起点

- 现状：`windowed_adv`（`adv/mod.rs:459`）自己 `pick_script` → `AdvDriver::new` → `enable_audio` → `start_first` → `advance` → `pending` → `App` 闭包 → `AdvScene::new`。
- 改法（`#[cfg(feature="debug-tools")]` 分支，不影响正常构建）：
  1. `debug_hooks.rs` 加查询（沿用「debug_hooks 有非 debug 桩」设计）：
     `GA_ADV_TEST_SAVE_SLOT`（`usize` 槽号，如 `0` = `ga01.sav`；或直接 `GA_ADV_TEST_SAVE_PATH`）；
     可选 `GA_ADV_TEST_STOP_AT_SLG=1`（到 SLG 等待态后只观察）。
  2. `windowed_adv` 的「1) 脚本 / 2) 首屏」段改为：若读到槽号 →
     `let dir = crate::modes::title::saveload::default_save_dir();`
     `let loaded = crate::modes::title::saveload::load_slot(&dir, slot).map_err(|e| e.to_string())?;`
     `let (driver, initial_adv) = AdvSession::prepare_adv_driver(script, Some(&loaded), false)?;`
     —— `prepare_adv_driver`（`:10337`）已经完整做 `resume_plan` → `restore_save_mirror/apply_save_flags/restore_save_clock` → `start_at_line` → `restore_saved_scene` → `enable_audio` → `advance`（返回的 `initial_adv` 为 `Some`），**不要**再调 `start_first/advance` 覆盖；
     并在 `AdvScene` 构造后像 `AdvSession::start` 那样 `scene.save_data` 从 `loaded.progress` 初始化（检查 `AdvSession::start` 对应几行）。
  3. 其它保持原样：`windowed_adv` 的 `App::new("GA — ADV 实景")`、on_ready/on_input/on_frame 回调全部照旧；`Accumulator`/dt 逻辑照旧 → 走的就是正常 AdvScene 上下文。
  4. 测试脚本（外部）：启动 `desktop.exe --adv`（+env 槽 0）→ 真实窗口里发两次 Enter（等 2s 转场）等 `[SLG] …` 日志 →
     `send_key.ps1 -TitleContains "GA" -Vk 0x4D` → 等装载日志 → 发 Enter → 看预览日志/听声音/按 Backspace 回 M1 等。
- 工作量：**中**（~0.5–1 h：env 读取 + windowed_adv 分支 + 单测/构建；不碰 title/玩家路径）。
- 优点：仍是**真实窗口输入**验收 AdvScene→SLG（M/Enter）；不依赖标题 UI 坐标/时序；可重复。
- 风险：`windowed_adv` 构造函数参数多、`pending` 元组/首屏打印依赖 `initial_adv`，改错会让 `--adv` 正常路径回归——必须给 `--adv` 原路径加护栏测试（无 env 时逐字同旧行为）；只 debug-tools 编译。

### 4.2 方案 D2：新增独立 debug 子命令 `--debug adv-save --slot 0`

- 复制 `windowed_adv` 的窗口骨架（或把它抽成可复用函数），在 `on_ready` 里用 `AdvSession::start(None, GameMode::Story, renderer, exiter, sys_sfx, Some(loaded), false, false)` 建真实会话；
  可选 `--auto-to-slg`（在帧回调里最多 N 次注入 `Confirm`，到 `slg.is_some()` 即停）与 `--auto-m`（注入一次 `SlgKey(0x4D)`）/`--auto-enter`（再 Confirm）。
- 工作量：**中–大**（~1.5–3 h；`AdvSession::start` 需要 Renderer/ExitHandle，与 `windowed_adv` 的 App 闭包形状不同，容易复制出第二套帧循环；且「进程内注入」不如真实键证据强）。
- 优点：不碰 `--adv` 玩家路径；可以完全脚本化（auto 到 SLG 后仍可只发真实 M/Enter）。
- 缺点：代码重复、维护两套窗口循环；auto 注入需要帧数/时序知识，容易与转场/入场耦合。

### 4.3 外部真键驱动（完全不改代码）

用 `tools/send_key.ps1 -TitleContains "GA" -Vk <vk>`（`keybd_event` down/up，`SetForegroundWindow`）或 `jump_shot.ps1` 的按键能力 + §2.2 键盘序列：
- title `Down`(0x28) → `Enter`(0x0D)；SAVELOAD `Enter`；弹窗 `Enter`；ADV 两次 `Enter`；等 2.5 s；SLG `M`(0x4D)；`Enter`；`Backspace`(0x08)；`Enter`。
- 需要以 stdout/日志与 `[SLG]` 行为准（日志重定向 `*> run.log`），不要只看固定 sleep；可用窗口标题包含 `ptscr00`/`pfscr00`/`pdscr`/`GA` 辅助定位。
- 风险：焦点被抢/DPI/入场期输入丢失；需要在每步之间轮询日志里上一阶段的 marker。这就是 §2 的手工路径自动化版本。

### 4.4 建议

- **优先做完 §2 的真实手工/半自动路径并留日志/截图**（零代码、证据最强、已足以验收「正常 ADV 上下文 M 预览」）；
- 只有需要每日/CI 无人值守时再上 **D1**（debug-only env 存档起点），并保留「真实窗口 M/Enter 由外部发」的部分，不要用进程内注入替代最终证据。

---

## 5. 正常 AdvScene 的 SLG 音效泵：现状、缺口、接入点

### 5.1 事件生产者 / 队列 / 唯一消费者

| 环节 | 位置 | 事实 |
|---|---|---|
| 事件类型 | `modes/slg/scene.rs:192-210` `pub(crate) enum SlgSfxEvent`（**定义本身无 cfg**） | `BeamStart`/`BeamHit`（真实 0x1002 `step_beam_unit`，含 m2watch/m2battle）；`We200Fire`/`We200Hit`（WE200 槽 0 开火/命中）；`We202Fire`/`We202Hit`/`We202Fly`（WE202 槽 3） |
| 入队 | `scene.rs` `push_sfx_event`（工作树 :2968-2981，`#[cfg(debug-tools)]` 内真实入队，否则 no-op） | 64 条上限，满则 `pop_front`（静默丢最旧）；`push` 调用点只在 `step_beam_unit` 与 `debug_m2approach_step` 的真实 WE200/WE202 成功/命中分支（工作树 :~4680/4820/5150/5400 附近，符号为准） |
| 队列字段 | `scene.rs:1379` `#[cfg(feature="debug-tools")] sfx_events: VecDeque<SlgSfxEvent>` | 只有 debug-tools 构建存在 |
| 取出 | `scene.rs:2988-2997` `pub fn drain_sfx_events(&mut self) -> Vec<SlgSfxEvent>` | debug-tools：`drain(..).collect()` 一次取空；非 debug：恒空 `Vec::new()`；**纯数据、不碰 audio、不阻塞** |
| 唯一消费者 | `modes/debug/slg.rs:1339-1377` `Sandbox::drain_sfx_events`（在 `Sandbox` 的 `on_frame` 里 `scene.tick(1/60); self.drain_sfx_events()`，工作树 :1812/:1820） | 空事件直接 return，**懒** `self.sfx.get_or_insert_with(SlgSfx::open)`；打印 `[SLG-SFX] drain: …`；按 `plan_sfx_tick` 调 `play_hit/play_start/play_we200_*/play_we202_*` |
| 正常 AdvScene | `modes/adv/mod.rs:4442-4452` | `slg.tick(dt.max(0))` → `slg.take_outcome()` → （有 outcome 才 `apply_slg_outcome`）→ `return`。**没有 drain、没有 SlgSfx 字段/调用**（全文搜 `slg_sfx|SlgSfx|drain_sfx_events|SLG-SFX` 零命中） |

**事件在 `adv/mod.rs` 的 M 预览里确实会产生**：M → `debug_m2heavy_setup_impl(true,true,preview=true)` 设 `debug_m2approach=Some(M2ApproachDemo{heavy,gunfight,preview,..})`；
Confirm 后（预览活动则 `handle` 早退，不调 `issue_all_attack`；`awaiting_order=false`）→ `tick` → `step_units` 见 `if self.debug_m2approach.is_some() { self.debug_m2approach_step(dt); return; }`（工作树 ~:1875）→ 真实 WE200/WE202 发弹/命中时 `push_sfx_event`。
⇒ 队列有事件，**没人取**；队满 64 后每多一条丢最旧一条。**所以「正常 ADV 驱动的真实预览无声」不是 `SlgSfx` 坏，是 AdvScene 没接泵。**
默认 M1（未按 M）：`issue_all_attack` 走占位开火，从不 `push_sfx_event` → 队列恒空（单测 `slg::tests::slg_sfx_events_default_m1_0111_are_empty` 等）。

### 5.2 `audio::slg_sfx` 播放器（现成，直接可复用）

- `audio/slg_sfx.rs:761` `pub struct SlgSfx`；`open()`（:809，读 `Library::open_default()` + 真实 `SLG_SE.tbl`/`SESm2Nm.tbl` → 解码 wav 缓存）；
  `open_with(lib)`；`open_with_backend(lib, Arc<dyn HitSink>)`（:819，测试注入假后端，不开声卡）。
  **任何失败只记诊断/打一次 warning，不返回 Err、不 panic**（`play_hit` :1113 的 `warned_hit_unavailable`；WE200/WE202 的 `skipped_unavailable`/`failed_once`）。
- `HitSink`（:656）：`WaveOutSink`（:662）生产后端 = `waveout::WaveOut::open(sample_rate)` + `player::run_for_channel(..., Some(AudioChannel::Se))` → 受运行期 SE 静音/增益约束；
  `stop` 置位后在缓冲边界 100 ms 淡出退出。测试后端（`open_with_backend`）可计数且不碰设备。
- 播放接口（均**非阻塞**、后台线程、`stop()`/`Drop` 停并 `join`）：
  - `play_hit()`（:1113）/ `play_start()`（:1206 附近）：0x1002 SE21（`seb_0711.wav`，单槽 `#1=1`，60 ms 去重）/ SE20（`seb_0712.wav` 真实资源不存在 → 只打一次 `[SLG-SFX] se20 missing seb_0712.wav → silent`，不伪造）。
  - `play_we200_fire()`（:1214）/ `play_we200_hit()`（:1221）：符号 `SLGSE_fire04_`→SE38→`seb_0504.wav`（#1=2，45 ms 去重）；`SLGSE_hit05_`→SE60→`seb_0605.wav`（#1=2）；各有 `We200Voice` 实例池（上限 2、硬上限 `WE200_POOL_CAP=4`；池满跳过不排队）。
  - `play_we202_fire()`（:1227）/ `play_we202_hit()`（:1232）/ `play_we202_flying()`（:1239）：`SLGSE_fire15_`→SE49→`seb_0515.wav`（#1=1）；`SLGSE_hit03_`→SE58→`seb_0603.wav`（#1=2）；`SLGSE_flying07_`→SE33→`seb_0307.wav`（#1=2；飞行 SE 触发点仍是近似——发射成功时各请求一次）。
  - `stop()`（:1349）停并 join 全部（命中单槽 + 5 个 voice 池）；`Drop`（:1363）调 `stop()`。
  - 只读访问器：`diagnostics()`、`we200_fire_counts()`/`we200_hit_counts()`/`we202_*_counts()`（`(requested, started, deduped, skipped_busy, skipped_unavailable, skipped_muted)`）、`*_active()`、`hit_sound()` 等。
- 模块编译门槛：`audio/mod.rs:45-47` `#[cfg(feature="debug-tools")] pub mod slg_sfx;`；`modes/slg/mod.rs:41-42` 只在 debug-tools 重导出 `SlgSfxEvent`。
- 日志前缀（既有）：`[SLG-SFX]`（命中/发射/池）、`[SLG-WE200-SFX]`、`[SLG-WE202-SFX]`；`play_hit`/`play_start` 与各 voice 的 attempt/play 行在各自函数/线程里 `println!`（**adv 泵合入后无需改这些**）。

### 5.3 `AdvScene` 现有音频对象（不要接错）

| 对象 | 位置 | 用途 | 能否用于 SLG SFX |
|---|---|---|---|
| `AdvDriver.audio: Option<AudioDriver{channels: Option<ChannelSet>, error}>`（`adv_driver.rs:1804-1809`；`enable_audio` :1879；`audio()` :1903；`audio_mut()` :1930） | 驱动内部 | ADV `\Bgm`/`\Se`/`\Voice`（`adv_sound.tbl`，7 路 SE+语音+BGM，软混语义） | **不能**：编号/文件名是 `adv_sound.tbl` 的；SLG 音是 `SLG_SE.tbl` + `SESm2Nm.tbl`，且需要每武器实例池/去重。复用 `SlgSfx` 才是同一套语义 |
| `AdvScene.sfx: Option<SysSfx>`（`adv/mod.rs:2279`；`attach_sfx` :2802；`take_sfx` :2810；`windowed_adv` 里 `start_sys_sfx` + `report_sys_sfx` :909） | AdvScene | 引擎级按钮 hover/确认/取消音（`PlaySysSE`，`ga_syssnd`） | 不能（不同表和生命周期） |
| `SlgScene` 自身 | `modes/slg/` | **刻意不依赖 audio**；只产纯数据事件 | 保持；不在 `SlgScene` 内播 |
| `Sandbox.sfx: Option<SlgSfx>`（`modes/debug/slg.rs:1187`） | debug 沙箱 | 已经是「空事件懒初始化 + plan + play」正确形状，**照抄它** | 参考实现 |

⇒ 结论：**`AdvScene` 侧新增一个独立的 `slg_sfx: Option<SlgSfx>`**，不要混进 `ChannelSet` 或 `SysSfx`。

### 5.4 docs/241 的交互注意点（重要）

工作树 `PreviewSnapshot`（`scene.rs:816-851`）含 `sfx_events: VecDeque<SlgSfxEvent>`（:840）；`debug_preview_return`（:2830 起，具体恢复 :2863 附近）会 `self.sfx_events = snap.sfx_events`。

- 若 AdvScene 在**每帧 tick 后** drain 并只派发当帧事件，则进入 M 时快照里的 `sfx_events` 必然是空的（默认 M1 无事件 + 泵已清空），返回恢复空队列 = 正确，不会把已播事件复活。
- 若泵只在某些帧 drain（例如只在 `outcome` 前）或不 drain，则 `PreviewSnapshot` 会保存一串未消费事件；Backspace 返回后这些事件会被恢复进队列，下一次（若有 pump）会在离开预览后**补播旧预览的枪声**——错误。
- **推荐顺序**（`AdvScene::tick` 的 SLG 分支）：`slg.tick(dt)` → `let outcome = slg.take_outcome(); let events = slg.drain_sfx_events();` → 派发 `events`（空则 no-op）→ `if let Some(out)=outcome { self.apply_slg_outcome(out); }` → `return`。
  这样：
  - 预览自然结束、Backspace、Enter 返回的当帧之前，上一 tick 的事件已全部派发；返回时队列为空；
  - 默认 M1 `outcome=Advance` 的最后一帧若产生事件（不会）也会先派发；
  - `apply_slg_outcome` 里把 `slg_sfx=None`，不把 SLG 声音带进下一章。
- 预览结束的 `preview_finished` / `preview_finished=true` 冻结分支（tick 最前面）也要保证上一帧已 pump；只要 pump 在 SLG 分支的末尾无条件执行即可。
- 已有 `--slg-preview` 沙箱的 `Sandbox::drain_sfx_events` 不动；它 `stop_sfx` 在退出/收尾时调用（`modes/debug/slg.rs`），AdvScene 的 `slg_sfx` 用 `Option::take()/None` 触发 `Drop → stop()` 达到同样效果。
- 若 docs/241 最终把 M 预览结束改成别的路由（如自动回 M1），泵的「每 tick 空转 + 出栈停」仍成立；**唯一必须遵守的是 tick 后立刻 drain**。

---

## 6. 最小实现草案（方案 S1，推荐；只 debug-tools 生效；未改实际文件）

### 6.1 方案 S1：抽共享 plan/dispatch + AdvScene 懒加载泵

**为什么抽共享**：`plan_sfx_tick`/`SfxTickPlan` 现在私有在 `modes/debug/slg.rs:1111-1138`，正常 AdvScene 用不到（debug 模块只在 debug-tools 编译；adv 不应依赖 debug 沙箱模块）。
把纯数据归并 + 派发提到 `audio/slg_sfx.rs`（它本来就依赖 `SlgSfxEvent` 的使用者，且模块已 debug-tools 限定），debug 沙箱与 AdvScene 共用，避免两份 7 臂 match 漂移。

**改 1 — `apps/desktop/src/audio/slg_sfx.rs`（+约 60–75 行）**

```rust
// 新增：从 modes/debug/slg.rs 原样搬来的纯数据归并（并加上 pub(crate)）
use crate::modes::slg::SlgSfxEvent;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SfxTickPlan {
    pub(crate) hit: bool,
    pub(crate) start: bool,
    pub(crate) we200_fire: u32,
    pub(crate) we200_hit: u32,
    pub(crate) we202_fire: u32,
    pub(crate) we202_hit: u32,
    pub(crate) we202_fly: u32,
}

pub(crate) fn plan_sfx_tick(events: &[SlgSfxEvent]) -> SfxTickPlan {
    let mut plan = SfxTickPlan::default();
    for ev in events {
        match ev {
            SlgSfxEvent::BeamStart => plan.start = true,
            SlgSfxEvent::BeamHit => plan.hit = true,
            SlgSfxEvent::We200Fire => plan.we200_fire += 1,
            SlgSfxEvent::We200Hit => plan.we200_hit += 1,
            SlgSfxEvent::We202Fire => plan.we202_fire += 1,
            SlgSfxEvent::We202Hit => plan.we202_hit += 1,
            SlgSfxEvent::We202Fly => plan.we202_fly += 1,
        }
    }
    plan
}

impl SlgSfx {
    /// 按一帧归并结果真正派发；调用顺序与 debug 沙箱原 `drain_sfx_events` 一致：
    /// hit → start → we200 fire/hit → we202 fire/hit/fly。
    pub(crate) fn play_plan(&mut self, plan: &SfxTickPlan) {
        if plan.hit { self.play_hit(); }
        if plan.start { self.play_start(); }
        for _ in 0..plan.we200_fire { self.play_we200_fire(); }
        for _ in 0..plan.we200_hit { self.play_we200_hit(); }
        for _ in 0..plan.we202_fire { self.play_we202_fire(); }
        for _ in 0..plan.we202_hit { self.play_we202_hit(); }
        for _ in 0..plan.we202_fly { self.play_we202_flying(); }
    }
}

/// 一帧事件 →（空则直接返回，不构造 SlgSfx）→ 打 drain 日志 → 懒建/复用播放器 → 派发。
/// 两个宿主（debug Sandbox、正常 AdvScene）共用。
pub(crate) fn play_sfx_tick(slot: &mut Option<SlgSfx>, events: &[SlgSfxEvent]) {
    if events.is_empty() { return; }
    let plan = plan_sfx_tick(events);
    let hits = events.iter().filter(|e| **e == SlgSfxEvent::BeamHit).count();
    let starts = events.iter().filter(|e| **e == SlgSfxEvent::BeamStart).count();
    // ↓ 与 modes/debug/slg.rs 现有那一行 println! 的格式、参数顺序、空格**逐字相同**
    println!(
        "[SLG-SFX] drain: BeamStart×{starts} BeamHit×{hits} → play_start={} play_hit={}（同 id #1=1 合并）；[SLG-WE200-SFX] drain: We200Fire×{} We200Hit×{} → play_we200_fire×{} play_we200_hit×{}（SE38/SE60 #1=2 实例池）；[SLG-WE202-SFX] drain: We202Fire×{} We202Hit×{} We202Fly×{} → play_we202_fire×{} play_we202_hit×{} play_we202_flying×{}（SE49 #1=1 / SE58 #1=2 / SE33 #1=2，独立 voice 池）",
        plan.start, plan.hit, plan.we200_fire, plan.we200_hit, plan.we200_fire, plan.we200_hit,
        plan.we202_fire, plan.we202_hit, plan.we202_fly, plan.we202_fire, plan.we202_hit, plan.we202_fly
    );
    slot.get_or_insert_with(SlgSfx::open).play_plan(&plan);
}
```

**改 2 — `apps/desktop/src/modes/debug/slg.rs`（约 −45/+5 行，净减）**

- 删本地 `struct SfxTickPlan`/`fn plan_sfx_tick`（`:1111-1138`）与 `use` 里的 `SlgSfxEvent` 仅保留 drain 用；改为
  `use crate::audio::slg_sfx::{play_sfx_tick, SlgSfx};`（若其它处还用 `SlgSfxEvent` 保留 import）。
- `Sandbox::drain_sfx_events`（`:1339`）改成：

```rust
fn drain_sfx_events(&mut self) {
    let Some(scene) = self.scene.as_mut() else { return; };
    let events = scene.drain_sfx_events();
    play_sfx_tick(&mut self.sfx, &events);
}
```

- 现有单测 `sfx_tick_plan_coalesces_same_frame_multi_ship_events`（`modes/debug/slg.rs` 内）跟着 import `plan_sfx_tick`（或把该测试搬到 slg_sfx.rs）。**stdout 顺序逐字不变**（空事件不打印；非空打印同一行再同名同序调用）。
- ⚠ 检查 `SlgSfx` 的 `#[allow(dead_code)]` 是否覆盖新增的 `pub(crate)` 项；`SfxTickPlan` 字段若只在 crate 内用，`dead_code` 告警需 `pub(crate)` 使用到（被 plan/println 读）即可。

**改 3 — `apps/desktop/src/modes/adv/mod.rs`（约 +45 行）**

1. `struct AdvScene` 字段（`slg` 附近，`adv/mod.rs:1576`）：

```rust
    /// docs/242：正常 ADV 驱动 SLG 的音效泵（仅 debug-tools）。M 键真实预览会往
    /// `SlgScene::sfx_events` 产事件，原调试沙箱以外的第一消费点。默认 M1 零事件 →
    /// 懒初始化（`None` 时从不构造 SlgSfx），Drop 时由 SlgSfx::drop 停线程。
    #[cfg(feature = "debug-tools")]
    slg_sfx: Option<crate::audio::slg_sfx::SlgSfx>,
```

2. 构造函数（`new_with_exit4_policy_opt`，`adv/mod.rs:2647` 的 `slg: None,` 下一行）：

```rust
            #[cfg(feature = "debug-tools")]
            slg_sfx: None,
```

（只有这一个构造器真正初始化字段；`new`/`new_with_exit4_policy` 都委托它。）

3. `AdvScene::tick` 的 SLG 分支（`adv/mod.rs:4442-4452`）改为：

```rust
        if self.slg.is_some() {
            let (outcome, events) = {
                let slg = self.slg.as_mut().expect("刚判过 is_some，这里必有值");
                slg.tick(dt.max(0.0));
                (slg.take_outcome(), slg.drain_sfx_events())
            };
            // docs/242：tick 后立刻取空并派发（默认 M1 / 等待态零事件 → 空 slice 直接返回、不建 SlgSfx）。
            // 必须在 handle 可能触发 preview_return 恢复快照之前清空队列（见 docs/242 §5.4）。
            #[cfg(feature = "debug-tools")]
            crate::audio::slg_sfx::play_sfx_tick(&mut self.slg_sfx, &events);
            #[cfg(not(feature = "debug-tools"))]
            let _ = events;
            if let Some(out) = outcome {
                self.apply_slg_outcome(out);
            }
            return;
        }
```

4. `apply_slg_outcome`（`adv/mod.rs:3937`；在 `self.slg_gc.push(slg);` 之前或之后均可，push 前更清晰）：

```rust
        // docs/242：SLG 已出栈 → 立即停掉并回收 SLG 音效线程（不把预览/战斗枪声带进下一章）。
        // `SlgSfx::drop` = `stop()`：置停止标志并 join；只在 debug-tools 构建存在。
        #[cfg(feature = "debug-tools")]
        {
            self.slg_sfx = None;
        }
```

5. （仅测试可见性，可选）在 `impl AdvScene` 加：

```rust
    #[cfg(all(test, feature = "debug-tools"))]
    pub(crate) fn attach_slg_sfx_for_test(&mut self, sfx: crate::audio::slg_sfx::SlgSfx) {
        self.slg_sfx = Some(sfx);
    }
```

（`slg_m1_integration_tests` 是 `modes::adv` 的子模块，本来也能直接写私有字段；加个方法更清楚。）

6. 顺手把 `scene.rs` 里 `push_sfx_event` / `drain_sfx_events` 的文档注释从「只服务 debug 沙箱」改成「debug 沙箱 + AdvScene 泵」——纯注释。

**不需要改**：`SlgScene` 的事件生产/队列/`drain_sfx_events` 类型、`audio::slg_sfx` 的播放器逻辑/pools/日志格式、`--slg-preview`/debug 沙箱的命令行、`AdvScene::handle`、`AdvSession`/title。**不改 `.rs` 是本文现状**；以下是给实现代理的草案。

### 6.2 方案 S0（备选，改动更小但会分叉）：只在 `adv/mod.rs` 内联

如果不想动 `debug/slg.rs`：在 `adv/mod.rs` 里按 `SfxTickPlan` 同样写一个 `fn pump_slg_sfx(&mut self)`（match 7 臂 + 7 个调用），并在 `tick` 分支后调它；`debug/slg.rs` 保持原样。
代价：两份 plan/派发逻辑并存，未来新增事件类型（如 0x1002 槽 1、其它武器 SE）要改两处；不推荐（+40 行重复）。工作量小（~30 min），但技术债。

### 6.3 方案 S2（可选，非当前必需）：让非 debug 构建也编译泵

如果希望「正式构建（`--no-default-features`）将来真实规则产生 SLG 事件时也能响」：

| 文件 | 去门槛改动 |
|---|---|
| `audio/mod.rs:45-47` | 去掉 `#[cfg(feature="debug-tools")]`，始终 `pub mod slg_sfx;` |
| `modes/slg/mod.rs:41-42` | 始终 `pub(crate) use scene::SlgSfxEvent;` |
| `modes/slg/scene.rs` | `sfx_events` 字段/初始化、`push_sfx_event` 的 body（保留 `delta` 64 上限）、`drain_sfx_events` 的 body 去掉 debug-tools cfg（当前生产者在 debug 函数内所以队列恒空；`#![allow(dead_code)]` 已在 `slg/mod.rs`） |
| `modes/adv/mod.rs` | `slg_sfx` 字段/初始化/`play_sfx_tick` 调用/`apply_slg_outcome` 的 `None` 去掉 `#[cfg(feature="debug-tools")]` |
| `modes/slg/tests`/`debug` | 不变（`modes/debug` 仍 debug-only） |

- 工作量：**中**（0.5–1 h；要验证 `cargo build -p desktop --no-default-features` 无告警/不链接调试模块；release 二进制会变大几 KB；没有事件源时零行为变化）。
- 建议：**现在不做**；等 SLG 真实规则/武器链进正式构建并开始 `push_sfx_event` 时再做，届时泵已在正确位置。现在做只有「结构更统一」的好处，不改变可听结果。

---

## 7. 测试计划（不依赖声卡；给实现代理）

### 7.1 纯函数 / 播放器（已有 + 搬移后保留）

- `modes/debug/slg.rs::tests::sfx_tick_plan_coalesces_same_frame_multi_ship_events`（列了 6×BeamStart、6×BeamHit、WE200/WE202 混合计数）：搬 `plan_sfx_tick` 后必须仍绿（改 import 即可）。
- `audio/slg_sfx.rs` 既有假后端单测：`hit_single_instance_and_short_dedupe_without_sound_card`、`backend_failure_is_silent_and_counted`、`we200_voice_pool_caps_at_two_dedupes_and_recycles_without_sound_card`、`missing_library_degrades_silently`、`we200_missing_sound_degrades_silently` —— 证明无设备/坏资源不 panic、池/去重语义正确。
- `modes/slg/tests`：`slg_sfx_events_default_m1_0111_are_empty`（默认 M1 确认后全程队列空）、`slg_sfx_events_real_beamtest_two_starts_and_two_hits_in_order`、`slg_sfx_events_slot0_kill_pushes_hit_then_slot1_retarget_hit_pushes_again`、`slg_sfx_events_m2battle_six_ships_emit_six_per_tick_over_four_ticks`（生产者语义不变，作为基线）。

### 7.2 新增：AdvScene 泵接线（`modes/adv/mod.rs` 的 `slg_m1_integration_tests` 或新 `mod`）

用一个 **`HitSink` 计数假后端**（不打开 waveOut）：

```rust
#[cfg(test)]
struct CountingSink(std::sync::Arc<std::sync::atomic::AtomicUsize>);
#[cfg(test)]
impl crate::audio::slg_sfx::HitSink for CountingSink {
    fn play(&self, _sound: &crate::audio::slg_sfx::HitSound, _stop: std::sync::Arc<std::sync::atomic::AtomicBool>)
        -> Result<crate::audio::slg_sfx::HitPlayReport, String>
    {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(crate::audio::slg_sfx::HitPlayReport::default())
    }
}
```

1. **`adv_slg_sfx_pump_noop_on_default_m1`**（回归护栏）：
   - 复用 `start_exit2_scene(104, 273)`（合成脚本 → 真资源）→ `scene.advance()` → `slg.is_some()`；
   - `scene.handle(InputEvent::Confirm)`；循环 `scene.tick(1.0/60.0)` 到 `scene.slg.is_none()`（≤120 s 游戏时间）；
   - 断言 `scene.slg_sfx.is_none()`（从未构造）、全程 `scene.slg.as_ref().unwrap().drain_sfx_events().is_empty()`?（注意 drain 会清队列；只可在 tick 之后检查队列为空——更好：不加额外断言，靠 `slg_sfx.is_none()` + 假注入不触发）；
   - 断言结果仍 `Advance`/跳 `IDS0104`/回写与旧测试一致；本测试跟现有 `exit_2_real_mp01_1_1_plays_to_advance_...` 并行不冲突（不改已有测试，新增一条）。
2. **`adv_slg_sfx_pump_consumes_m_preview_events_without_audio_device`**（接线 + 降级）：
   - 同样 `start_exit2_scene(104, 273)` → `advance()` → SLG waiting；
   - `let counter = Arc::new(AtomicUsize::new(0));` `let sfx = SlgSfx::open_with_backend(Err("test: no audio device".into()), Arc::new(CountingSink(counter.clone())));`（或 `Ok(Library::open_default()?)` + 假后端以让 hit 声音可解码；无设备场景用 `Err` 更直接）；
   - `scene.attach_slg_sfx_for_test(sfx)`；
   - `scene.handle(InputEvent::SlgKey(0x4D));` → 断言 `scene.slg.as_ref().unwrap().awaiting_order()` 仍 true；
   - `scene.handle(InputEvent::Confirm);` → 循环 `scene.tick(1.0/60.0)` 例如 600 帧（10 s 游戏时间；WE200 首发/WE202 首发在 setup 后应已发生——若首发更晚可放宽到直到 `scene.slg_sfx.as_ref().unwrap().we200_fire_counts().0 > 0` 或 ≤4000 帧）；
   - 断言：`scene.slg_sfx.as_ref().unwrap().we200_fire_counts().0 > 0`（证明事件被 drain → plan → 调到 `play_we200_fire`），`counter` 仍 0（后端 unavailable 不调用、无 panic ⇒ 无设备降级）；若使用 `Ok(lib)+假后端` 则 `counter` 最终 > 0（播放调用真的发生，仅设备被替换）；
   - 此外可在循环中 `assert!(scene.slg.as_ref().unwrap().drain_sfx_events().is_empty())` —— 不，这会掩盖问题；应通过计数/队列状态间接证明。可给 `SlgScene` 加 `#[cfg(test)] pub(crate) fn pending_sfx_event_count(&self) -> usize { self.sfx_events.len() }`，在每次 `scene.tick` 后断言 `== 0`（**泵已取空**的直接证据）。这是很小的测试辅助（方案里可加）。
   - 再用 `scene.handle(InputEvent::SlgKey(0x08))`（Backspace）→ 断言回到等待且 `awaiting_order=true`，`scene.slg_sfx...` 仍存在（停/清在出栈时才做）；继续默认 Enter/tick 到 Advance → 断言 `scene.slg_sfx.is_none()`（出栈后已释放）。
3. （可选）**`adv_slg_sfx_pump_plays_when_backend_available`**：`SlgSfx::open_with_backend(Ok(Library::open_default()?), fake)` → 跑若干 tick → `counter > 0` 且 `we200_fire_counts().1 > 0`（started），证明 `play` 真被调用、与日志 `[SLG-WE200-SFX]`/`[SLG-WE202-SFX]` 一致。用 `poll` 等待后台线程计数（≤1 s 墙钟）。
4. 测试环境无 `D:\ga\Dat`：与现有 real_* 测试一致 `let Ok(assets) = Assets::open_default() else { eprintln!("跳过"); return; };`；无位置时跳过不算失败。

### 7.3 合并后的回归清单（给实现代理）

- `cargo test --offline -p desktop` 全量（重点 `slg_m1_integration_tests`、`slg::tests::slg_sfx_events_*`、`debug::slg::tests::sfx_tick_plan_*`、`audio::slg_sfx::tests::*`）。
- `cargo build --offline -p desktop --no-default-features`（S1 不应碰它，确认仍绿）。
- 既有 `--debug slg --cam-script m2key` / `--slg-preview` 的 stdout 过滤 SFX 行后与 docs/239 基线比对（S1 只把相同 log/play 搬到共享函数，文字与调用顺序必须不变；非空时 `Sandbox` 的 `[SLG-SFX] drain:` 应逐字相同）。
- 真机：§2 路径看 `[SLG-SFX] drain:`/`[SLG-WE200-SFX] fire04 attempt… play…`/`[SLG-WE202-SFX]` 出现（预览有声音）→ Backspace/自然结束 → Enter 默认 M1 无 `[SLG-SFX]` 新增 → 胜利回 ADV；再跑一次不按 M 的默认路径，确认完全无声、日志/画面与改动前一致。

---

## 8. 风险 / 工作量 / 对默认 M1 的影响

| 项 | 评估 |
|---|---|
| 工作量（S1） | **小**：shared plan/dispatch 搬移（~60–75 行，含 10 行文档）+ adv 字段/构造/3 行 tick 调用/outcome 清理（~25 行）+ 测试（~100–160 行）。实现 ~30–60 min，编译+测试+真机 ~1 h 内可完（不含等预览自然结束的 55 s）。 |
| 工作量（S2 非 debug 也编译） | 中：4 处 cfg 门槛放宽 + no-default-features 构建/测试验证（~0.5–1 h）；当前不必。 |
| 风险 1：首帧卡顿 | `SlgSfx::open()` 在**首次非空事件**时才同步读表/解码 wav（`Library::open_default()` 可能 ~几十 ms 到几百 ms，视容器）。M 预览第一发（约进入后 ~1–2 s）可能掉 1 帧；可接受。若想避免：在 M 装载成功后预热点（例如 AdvScene 在 handle 后检测 `preview` 状态并 `slg_sfx.get_or_insert_with(SlgSfx::open)`，用**输入线程**首次 M 的代价换渲染线程）——属可选优化，**不建议**为此扩大本次 diff。默认 M1 永不触发首建（`slg_sfx.is_none()`）。 |
| 风险 2：出栈/关窗时 `join` 阻塞 | `apply_slg_outcome` 里 `slg_sfx=None` / `Drop` 会 `stop()` join 各线程；线程在 ≤1 个缓冲 + 100 ms 淡出后退出（`player` 语义），最坏 ~0.1–0.3 s 渲染线程阻塞（章节切换那一帧/关窗时）。旧沙箱在退出时也 `stop_sfx`。可接受；若在意可 `take()` 后丢给后台线程 drop，但会引入 detached 线程生命周期问题，不推荐。 |
| 风险 3：多线程打印交错/刷屏 | `SlgSfx` 的 play 日志在线程内 `println!`；正常 AS IS（沙箱同款）。`[SLG-SFX] drain:` 只在有事件帧打印；预览中 WE200 最高约每 0.15 s 一发 + hit 事件，量级 ~几十至上百行；正常，不是错误。 |
| 风险 4：gating/构建回归 | S1 全部新代码在 `#[cfg(feature="debug-tools")]` 内；非 debug 构建 `events` 未使用需 `let _ = events;` 防 warning（或把 `drain_sfx_events` 调用也放 cfg 里）。`Audio::slg_sfx` 模块只 debug 编译 → adv 字段 cfg 必须一致，否则 --no-default-features 编不过。 |
| 风险 5：与 docs/241 快照交互 | 见 §5.4：必须每 tick 后 drain；否则 `PreviewSnapshot.sfx_events` 恢复会补播/丢事件。Backspace 返回后队列应空；若实现成「只在预览结束后 drain」会错。 |
| 风险 6：`SlgSfx::play_plan` 后重复事件 | `plan` 对 `BeamStart/BeamHit` 用 bool 合并同帧多条（`#1=1`），与沙箱一致；WE200/WE202 按条数循环，池/45 ms 去重由 voice 自己处理。不要自己再加去重，否则与沙箱/原版语义漂移。 |
| **对默认 M1 的影响** | **零行为变化**：默认 M1 全程 `sfx_events` 空（单测已钉）→ `play_sfx_tick` 首行 `if events.is_empty() { return; }` → 不构造 `SlgSfx`、不打印、不建线程、不读容器；只多一次每帧 `Vec` 空 drain（`VecDeque::drain(..).collect::<Vec<_>>()` 空时无堆分配）+ 一次函数调用。`SlgScene` 流程/截图/哈希/回写/日志全不变。**没有 `[SLG-SFX]` 行**即默认路径正确；有即说明事件源被误触发。预览按 Backspace/结束回 M1 后 `debug_m2approach=None`，后续默认 M1 同样零事件。 |
| 对 `--slg-preview`/debug `m2key`/m2heavy 的影响 | S1 下：stdout 与调用序列逐字一致（同计划函数同 println 同播放顺序）；既有沙箱行为不变；空事件不新建 SlgSfx 的懒加载语义不变。需要回归一遍 m2key/m2heavy 日志（过滤 SFX 行同哈希属 docs/239 已有流程）。 |

---

## 9. 建议的下一步

1. **真机验收（不改代码，先做）**：用 §2 路径跑一次正常 ADV → ga01 → SLG → M → Enter，保存控制台日志与截图；
   这是 docs/239 的 M 预览第一次在「正常 AdvScene 上下文」被真机走通。重点确认：`[SLG] \Exit(2) … mp01_1_1.tbl`（正常 start_slg）、等待态 `frame=0`、按 M 后「真实战斗预览已装载」且仍在等待、Enter 后「真实战斗预览开始（收到确认）」、**全程无 `[SLG-SFX]`/`[SLG-WE200-SFX]`**（现状无声证据）、Backspace/自然结束返回 M1 后日志与状态。
2. **实现泵（S1，推荐）**：按 §6.1 diff 草案落 4 个文件 + §7.2 三条测试；然后重跑 §2 路径，确认 `[SLG-SFX] drain:` 与 `play` 日志出现在预览开打后、默认 M1 路径（不按 M）无任何新增输出/行为不变。
   这是**值得做**的：约 1 h、低风险、让正常 ADV M 预览与 `--slg-preview` 听觉对齐，并把「每帧 drain」的正确形状固化；不做则预览一直无声且事件队满后静默丢弃（当前现状）。
3. **暂不做**：S2（非 debug 编译泵，等正式构建有真实事件源时再做）；D1/D2 自动化 harness（等确实需要 CI 每日跑正常 ADV→SLG 时，再按 §4 上 debug-only env）。
4. **文档同步**：docs/241 落盘后，若它改了预览提示/返回文案，以 docs/241 为准；本文 §2 的日志引用注明「工作树快照」。

---

## 10. 取证索引与未验证边界

**只读证据（代码/数据/文档）**
- 源码（工作树快照，HEAD `f21824a` + docs/241 未提交改动）：
  - `apps/desktop/src/main.rs:122-137`（分派）；`cli.rs:62-110,117-129,377-380`
  - `apps/desktop/src/modes/adv/mod.rs:350-409`（pick_script）、`:459`（windowed_adv）、`:1393-1580`（AdvScene/slg 字段）、`:2515-2650`（构造器）、`:3886-3990`（start_slg/apply_slg_outcome）、`:4442-4452`（tick SLG）、`:5021-5031`（handle SLG）、`:7685`（advance 闸门）、`:7885-7895`（Exit(2) 分支）、`:10238-10520`（AdvSession）、`:10337`（prepare_adv_driver）、`:27069-27138`（exit_2 真资源集成测试）、`:10357-10465`（读档恢复日志/流程）
  - `apps/desktop/src/adv_driver.rs:3126-3148`（Exit(2) 快照）、`:5746+`（真数据 Exit2 测试 + `run_until_exit_2` 对 Choices 选末项）、`:10185-10236`（ga01 真档恢复测试）
  - `apps/desktop/src/modes/slg/scene.rs`：`:192-210`（SlgSfxEvent）、`:1379`（sfx_events）、`:2723`（M 装载）、`:2830+`（预览返回）、`:2968-2997`（push/drain）、`:4106`（debug_m2heavy_setup）、`:4509`（debug_m2approach_view）、`:4562+`（debug_m2approach_step）、`:7015-7034`（预览开始确认日志）、`:7104-7114`（M1 全军攻击日志）
  - `apps/desktop/src/audio/slg_sfx.rs:1-136, 761-1370`（播放器/pools/接口/日志/stop/Drop）；`audio/mod.rs:45-47`；`modes/slg/mod.rs:40-42`
  - `apps/desktop/src/modes/debug/slg.rs:1111-1138`（SfxTickPlan/plan）、`:1339-1384`（Sandbox drain/stop）、`:1812-1820`（tick→drain）
  - `crates/rt-gfx/src/input.rs:554-580, 647-666, 668+`（SlgKey/Confirm 边沿；docs/241 的 Backspace 在 556 附近）
  - `apps/desktop/src/modes/title/saveload/slots.rs:381-473,501-523`（最新槽/默认目录）；`modes/title/state.rs:925-980, 2837+`（SAVELOAD 扫描/默认选中/confirm）
- 真实数据（只读）：
  - `D:\ga\save` 枚举（见 §1.4）；`D:\ga\Dat` 容器内 `0130.scn`（183 行，`gadat001.pak`）与 `9998.scn`（1608 行，`IDS3100` 1–28 行）——用 `tools/find_dialog_scripts.py::iter_entries/z0_decompress/filehash` 在内存中解出，未写盘、未解包落盘。
  - `target\release\desktop.exe`：10,488,832 B / 2026-12-22 13:05:37 / SHA256 `F62EEC89…A02C1`；`--help` 正常（含 `--debug`、`--slg-preview`）；`--debug advrun 0130.scn --verbose --max-steps 800` 正常退出 0（输出摘要见 §3）。
- 既有文档/单测：docs/114、116、120、133（相关）、177 §7.1（旧版真机：标题→读档→9998 `\Exit(2)`→`[SLG] 载入 mp01_1_1.tbl`）、239（M/m2key/slg-preview 实测日志）、240（默认 M2 缺口、audio 缺失结论）、237/238（SE 池实测）；单测 `slg_sfx_events_*`、`exit_2_real_mp01_1_1_plays_to_advance_and_returns_to_next_chapter`、`real_large_save_...`。

**本次已验证（只读）**
- `0130.scn` 真实文本行号与 `IDS3100` 无台词；`--advrun 0130.scn` 冷启动 15 屏 + `Choices(2)`（step 64）。
- 存档文件枚举/大小/SHA 相同；`desktop.exe --help`；源码中的分派/锚点。

**未验证（诚实边界）**
- **没有**真正启动窗口跑 §2（受「只读、不真机注入」约束）；§2 的按键次数/等待时长/日志顺序是源码+文档推导，实际可能因动画/打字机/帧率/输入焦点略有差异；
- 没有跑 `--adv --script 0130.scn` 窗口（只 headless 跑了 advrun，未走 `AdvScene`）；`--adv` 不读档是代码事实，未实测其窗口画面；
- 没有实测 M 预览在正常 AdvScene 下的画面/声音（现状无声由「无 drain 调用 + 无 SFX 字段」的代码事实推出，非本次听测）；
- docs/241 尚在工作树变化中（写本文时 `scene.rs` 行数从 7181→7581 多次变动）：预览提示/返回日志/是否自然结束以落盘后的 docs/241 为准；本文摘的「工作树文案」可能微调；
- 泵合入后的行为/性能/日志未实现、未编译、未测试（§6/§7 是草案）；
- `--no-default-features` 构建的泵（S2）未改、未验证；默认 M1 哈希回归也未在本次重跑（由实现代理按 §7.3 完成）。
