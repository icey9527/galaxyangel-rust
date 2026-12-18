# 156 舰内游走 map 的 BGM（`w010` → `ADV_BGM`）与 Esc 菜单返回的 `4417` 语义

任务：`p20-map-bgm`（tree `tree-847974de4435f352`）。基线 `299d914`。
写域：`apps/desktop/src/modes/map/mod.rs`、`apps/desktop/src/modes/adv/mod.rs`（map 分支）、
`apps/desktop/src/audio/adv_audio.rs`、`apps/desktop/src/adv_driver.rs`（仅 `#[cfg(test)]` 注入）、本文件。

## 0. 结论先行（两处纠偏）

1. **原版 Esc 不会停止、也不会淡出地图 BGM。** `sub_412290`（0x412290..0x41246F）只保存/改写
   map 的相位与快照，然后请求暂停菜单 `{16,3,1,7}`；整个函数没有任何 `sub_4034xx` 调用。
   暂停菜单类（`sub_412740` / `sub_412840` 等）也不播 BGM。所以进暂停菜单期间 BGM 继续播，
   关掉菜单回地图也不会「重开」正在播的曲目。
2. **`4417` 在 Esc 路径上被复用为「Esc 当时是否静音」，不是播放标志。**
   `0x4123F2..0x412403`：`mov eax,[esp+0x2c]; cmp eax,ebx(=0); setne al; mov [ebp+0x1141],al`
   → `this+4417 = (config[6] != 0)`。`sub_412470`（菜单返回）只在
   `this+4417 == 1 && config[6] == 0` 时 `sub_4033B0(this+16, this+4418)` + `sub_403420(this+16, 1, 0, a2)`
   重开 BGM —— 即 **「Esc 时是静音 → 菜单里把 BGM 静音取消 → 返回地图」才重播**。
   原先在播、在菜单里被静音、或一直静音，返回时都不重播。

`4417` 在普通地图流程里仍是任务书写的「选事件时给正在播的 BGM 做淡出、淡完前不派发」的等待位
（见 §2.4）；两处共用同一个 `this+4417` 字段。

## 1. 取证的只读材料

- 伪 C：`reverse/ida_pseudo/GA_chs_window.c`。
- 反汇编摘录（本次生成于 `_tmp/impl-map-bgm-menu-restore/`）：
  `dis_412290.txt`（sub_412290）、`dis_412470.txt`（sub_412470）、`dis_40EB70.txt`（Init 附近）。
- 真数据探针：`_tmp/impl-map-bgm-menu-restore/probe_bgm.py` → `probe_bgm.txt`
  （用 `tools/iidx_dump.py` 读 `D:\ga\Dat`；列出 `ga_base.tbl BASE` 的 `BGM`/`ADV_SND`、
  `adv_sound.tbl [ADV_BGM]` 全部 ordinal 项、以及 `*.scn` 的 `w010 = N` 赋值）。
- 未修改原版数据；未启动游戏；测试不打开真实声卡（见 §4）。

## 2. 原版机器码语义

### 2.1 `this+16` = `*(game+820)`：全游戏共享的一个 BGM 包装对象

`sub_403360(app+816 的 CDS 包装, game+776 的配置块)` 在 app 初始化时建一个 0x114 字节对象，
存到 `game+820`；map 的 `this+16` 只是这个指针。title / album / ADV / map 用的是**同一个** BGM 槽。

字段/方法（伪 C 行号见 `GA_chs_window.c`）：

| 对象成员 | 含义 |
|---|---|
| `+0` CDS*、`+4` config*（`game+776`）、`+8` wave 句柄、`+12` flags、`+16` 路径缓冲 | 构造 `sub_403360` |
| `sub_4033B0(B, path)` | OpenWave：`config[6] != 0` 时早退返回 0；否则打开 `path` |
| `sub_403420(B, loop=1, a3=0, a4=0)` | 若已打开：`SetVolume(cds, wave, config[+20])` → `PlayWave(cds, wave, flags & ~0x10 [或 |4], a4)` |
| `sub_403490` / `sub_4034B0` / `sub_403520` | StopWave / CloseWave / IsPlaying |
| `sub_403540(B, ms)` | SetFadeOut(ms) |
| `sub_4035A0` | 应用配置：`config[6] != 0` → CloseWave 并清 wave；否则 SetVolume。由 `sub_4055D0`（配置应用，伪 C 3631 行）调用 |

`config[6]` 是 `*(game+776+24)` = `fmt_save::GasSettings::unknown_18`（默认 0）。
我方已有两处独立把它读成 **BGM 静音**：`audio/mod.rs` 的
`RUNTIME_AUDIO.bgm_muted.store(s.unknown_18 != 0)`，`modes/title/config/mapping.rs`
的 `Self::Bgm => s.unknown_18 != 0`。所以 `config[6] != 0` = BGM 关闭/静音；`0` = BGM 开。
（`docs/38 §3.6` 表里 `+24` 的旧标注与代码不一致，以代码/机器码为准。）
`config[+20]` = BGM 音量（默认 700），由 `sub_403420` 在每次起播时 `SetVolume` 进 CDS；
`sub_403542`（`sub_403540`）的淡出只作用在已播的 wave 句柄上。

### 2.2 地图 BGM 曲目 = VM `w010` → `adv_sound.tbl [ADV_BGM]`

`sub_40ED80`（map Init）在 0x40EF35 调 `sub_412600(local, snapshot)` 从 0x1CC 快照取数；
`mov eax,[esp+0x294]` → 快照 `+0x160` = `+352` = dword 89（`w004+24`）= **`w010`**（docs/148 的
快照字段表：+328..368 = w004..w013）。随后 `and eax,0xffff`，按 ordinal key 在
`adv_sound.tbl` 的 **`[ADV_BGM]`** 段查文件名（`GetStrFromIdx`）。

路径/表来源：`ga_base.tbl [BASE]`：`ADV_SND = adv_sound.tbl`；`BGM = dat\gadat010.pak+`（wav 容器
前缀）。`ADV_BGM` 是 ordinal 段（key 在 `Entry::key`），value 是拉丁 1 文件名。

真实 `adv_sound.tbl [ADV_BGM]` 摘录（`probe_bgm.txt`）：

| key | 文件 | 说明 |
|---|---|---|
| 1 | BGM_OP.wav | OP |
| 2 | BGM_ED.wav | ED |
| 20..36 | BGM_A01..A17.wav | 舰内/事件曲 |
| 38, 40, 41, 42 | BGM_A18.wav, BGM_A19.wav, **BGM_A20.wav**, BGM_A21.wav | 任务相关 |
| 26 | **BGM_A07.wav** | 多个章节末尾 |
| 39 | title.wav | 标题画面 |
| 43, 44 | BGM_S04.wav, BGM_S05.wav | |

真实剧本（`*.scn` 文本，十进制解析，`026` = 26）：

- `0220.scn` 尾部：`w100=04; w098=2; \TimeSet(00:00); w097=2; \TimeSet(12:00); w010=41; \exit(1)`
  → state[0]=2（`tbi_02`）、BLOCK1、**w010 = 41 → `BGM_A20.wav`**。
  该 label（`:L0220003`）的第一条命令是 `\BGM(0,020,3,1.0,0)`（ADV 的 `\Bgm(0)` → `sub_41F8C8`
  停旧 BGM）；所以进图前共享槽先被**停 1 次**（`bgm_stops=1`），随后 map Init 才 OpenWave/PlayWave。
- `1040.scn` / `1048.scn`：`w010=026; \exit(1)` → **w010 = 26 → `BGM_A07.wav`**。
- 共 94 处 `w010=` 赋值，24 处 `41`；其余大多是 999x 内部脚本里的 9000 等表外值 → 查不到则空串、不播。
- 两个文件都在 `D:\ga\Dat\gadat010.pak`：`BGM_A20.wav` 1237052B、`BGM_A07.wav` 4038716B。

### 2.3 `sub_40ED80` 的 BGM 初始化（12000 区，伪 C）

1. `memset(this+4418, 0, 0x104)`；打开 `ga_base.tbl [BASE]`、`adv_sound.tbl [ADV_BGM]`。
2. `w010` ← 快照 +352 低 16 位；`if (*(u16*)(this+4678) != w010)`（`this+4678` 初值 0）：
   存 id；查 `ADV_BGM` key → 文件名；`this+4418` = `BASE:BGM` 前缀 + 文件名；查不到 → `""`。
3. 拷 `config` 0x38 字节；**`if (!config[6])`**：若 `IsPlaying(this+16)` → `sub_403490` StopWave +
   `sub_4034B0` CloseWave；再 `if (sub_4033B0(this+16, this+4418)) sub_403420(this+16, 1, 0, a2)`
   → **loop（flags=1）、无淡入**。
4. 静音时路径仍写进 `this+4418`，只是不播。
5. `w010 == 0` 时整个 BGM 分支不执行：不会停掉此前可能还在播的共享 BGM，也不起播。

### 2.4 选事件时的 `4417`：200ms 淡出等待

`sub_410CA0` 的选事件分支（伪 C 13265-13287）：确认到有效事件（结果 ≥ 4）且 `sub_403520(this+16)`
（BGM 在播）时：

```
this+4417 = (sub_401DF0(...) >= 4) && sub_403520(this+16) && (ms = sub_4121F0(200), sub_403540(this+16, ms))
```

即 `this+4417 = 1` 并给正在播的 BGM 设 `SetFadeOut(sub_4121F0(200))`。
`sub_4121F0(200)`：正常返回 200；`config[2] == 0`（`*(game+776)+8` = GAS1 `unknown_00[2]` =
`skip_transitions`，关过渡）时返回 **1ms**。

- 换块（结果 < 4）→ `4417 = 0`，**不**碰 BGM。
- 事件但 BGM 不在播 → `4417 = 0`，不等待（旧行为）。
- `sub_410A90` 处理 `0x4741`（CDS 淡出完成消息；伪 C 12977-13001）：若 subphase ≥ 3 且 `this+4417`
  → 清 4417、`sub_403490(B)` StopWave、`sub_4034B0(B)` CloseWave；之后 `sub_4110C0` 才派发。
  注意：开始淡出后 `IsPlaying` 会先变 false，但等待只由 `0x4741` 到达（200ms 计时）结束。
- 换块 `sub_4110C0`/`sub_410CA0` 不触碰 BGM（重建同一 map 对象、不重跑 `sub_40ED80`）。

我方 `MapScene::bgm_fade_wait_ms: Option<u32>` 就是 4417（`Some(ms)` = 还在等）。
`set_bgm_playing(false)` **不得**清掉这个等待（旧实现会清，已改）。

### 2.5 Esc → 暂停菜单（`sub_412290`，反汇编 `dis_412290.txt`）

按序（伪 C 14097-14159）：

1. `this+4408 = this+4400`（子相位）、`this+4404 = this+4396`（旧主相位）、`this+4396 = 3`（暂停菜单）、
   `this+4400 = 0`（随后置 1）、`this+4416 = 0`。
2. 取 0x1CC 快照；写 `+452 = 5`、`+456 = 当前块 (this+4964)`；发请求 `{16, 3, 1, 7}`。
3. `0x4123F2..0x412403`：**`this+4417 = (config[6] != 0)`**。
4. `this+4400 = 1`。返回。

**没有任何 `sub_4034xx`（BGM）调用。** 所以 BGM 在暂停菜单期间照旧播；没有「淡出/停止」。

### 2.6 菜单返回（`sub_412470`，反汇编 `dis_412470.txt`）

`if (this+4400 == 1) { this+4400 = 2; }`
`else if (this+4400 == 2) {`
  读当前配置副本 `v6[0..0x38]`（菜单里改的 config 已应用）；
  **`if (this+4417 == 1 && v6[6] == 0) { if (sub_4033B0(this+16, this+4418)) sub_403420(this+16, 1, 0, a2); }`**
  `this+4404 = 0; this+4408 = 0; this+4396 = 旧主相位; this+4400 = 旧子相位; }`

真值表（`4417` 是 Esc 时的 `config[6]` 快照）：

| Esc 时静音？(4417) | 返回时 config[6] | 返回动作 |
|---|---|---|
| 0（在播） | 0 | 无（BGM 一直没停） |
| 0（在播） | 1（菜单里静音） | 无重播；`sub_4055D0→sub_4035A0` 已把 wave 关掉（BGM 停） |
| 1（静音） | 1 | 无 |
| 1（静音） | 0（菜单里取消静音） | **重开**：`this+4418` 的路径 → OpenWave + PlayWave(loop, 无淡入) |

`this+4418` 是进图时（或上一次 Init）解析出的路径；Init 时静音从未播过也同样可被重播。

## 3. 实现（我方 Rust）

设计：`MapScene` 仍是纯状态机，不持有音频设备；它把原版 `sub_4033xx` 调用排成 [`MapBgmOp`]
队列，由宿主 `AdvScene::sync_map_bgm` 消费并落到 `AdvDriver` 的 `audio::adv_audio::ChannelSet`
（与 ADV `\Bgm` 共用同一个 BGM 槽 = 原版 `app+820` 的唯一 wave）。

### 3.1 `apps/desktop/src/modes/map/mod.rs`

- `MapSnapshot` 新增 `pub bgm_id: u16`（默认 0；= 快照 +352 的 `w010 & 0xffff`）。
- 新 `pub enum MapBgmOp { Play { id: u32, file: String, fade_out_ms: u32 }, FadeOut { ms: u32 }, Stop }`。
- `resolve_map_bgm_file(assets, id)`：读 `adv_sound.tbl`（`fmt_tbl::Iidx::parse`，段 `ADV_BGM`，
  跳过 `name.is_some()` 的命名项，按 `Entry::key == id` 找 `value_latin1()`），失败/空 → `None`。
- `MapScene` 新字段：`bgm_id`、`bgm_file: Option<String>`（≈ `this+4418`）、`bgm_muted`（`config[6]`）、
  `bgm_init_pending ≈ this+4678`、`esc_bgm_muted`（菜单挂起时复用 4417）、`in_menu`（主相位 3）、
  `bgm_ops: Vec<MapBgmOp>`。`open_with_snapshot` 解析 `bgm_file` 并把 `bgm_init_pending` 置为
  `bgm_file.is_some()`。
- 访问器：`bgm_id()`、`bgm_file()`、`bgm_playing()`、`bgm_muted()`、`set_bgm_muted()`、`in_menu()`、
  `drain_bgm_ops()`。
- `begin_initial_bgm()`（原版 `0x40ED80` 的起播决定，只一次）：`bgm_init_pending` 取走；
  `!bgm_muted` 且 `bgm_file` 有值 → 排 `Play { id, file, fade_out_ms: configured_fade_ms(200) }`
  （`skip_transitions` → 1ms）。静音/无曲目 → 不排（路径仍留在 `bgm_file`）。
- `begin_fade_out(pending)`（`0x410D84..0x410DB5`）：仅 `MapPending::Event` 且 `self.bgm_playing`
  → `ms = configured_fade_ms(MAP_BGM_FADE_MS)`，排 `FadeOut { ms }`，`bgm_fade_wait_ms = Some(ms)`；
  换块/无 BGM → `None`，不排 op。
- `tick_ms` 的 4417 等待到点分支（`0x4741`）：清等待，`bgm_playing = false`，排 `Stop`，随后
  `dispatch_pending()`（同一 tick 的 phase 4 派发）。`set_bgm_playing` 不再清等待。
- `on_menu_open(bgm_muted)`（`sub_412290`）：`esc_bgm_muted = bgm_muted; in_menu = true`；
  **不动** `bgm_playing`/不排 op。
- `on_menu_return(bgm_muted) -> bool`（`sub_412470`）：仅首帧（`in_menu` 为真）生效并清 `in_menu`；
  `reopen = esc_bgm_muted && !bgm_muted && bgm_file.is_some()`；`esc_bgm_muted = false`；
  `reopen` → 排 `Play { id, file: bgm_file, fade_out_ms: configured_fade_ms(200) }`；返回 `reopen`。

### 3.2 `apps/desktop/src/modes/adv/mod.rs`（map 分支最小 hunk）

- `AdvScene` 新字段 `bgm_muted: bool`（构造 `false`）；`apply_runtime_config(settings)` 末尾
  `self.bgm_muted = settings.unknown_18 != 0;`（标题/存档读回等所有调用点自动同步；未改 `settings.rs`）。
  若这次应用把 BGM 设为静音且地图正处菜单挂起（`map.in_menu()`）→ **当场** `ch.stop_bgm()`
  （原版 `sub_4055D0 → sub_4035A0` 在配置应用那一刻 CloseWave；菜单仍开着 BGM 已停）。
  取消静音这里只同步音量状态，不重播（重播只在 `sub_412470` 的菜单返回）。
- `start_map`：快照加 `bgm_id: (self.driver.var("w010") & 0xffff) as u16`；
  `m.set_bgm_muted(self.bgm_muted)`；`self.map = Some(m)` 之后 `self.sync_map_bgm()`。
- 新 `sync_map_bgm(&mut self)`（每帧/每次处理输入后调用）：
  1. `m.set_bgm_muted(muted)`；若 `muted` 且 `ch.is_bgm_playing()` → `ch.stop_bgm()`（≈ `sub_4035A0`）。
  2. 若 `m.in_menu()` → `m.on_menu_return(muted)`（`sub_412470`，只一次）。
  3. `m.begin_initial_bgm()`（`0x40ED80`，只一次）。
  4. `for op in m.drain_bgm_ops()`：
     - `Play { id, file, fade_out_ms }` → 若在播先 `stop_bgm()`；`ch.play_map_bgm(id, fade_out_ms)`；
       打印 `[地图] BGM 起播：w010=… → ADV_BGM[…] = …（loop；淡出 …ms；config[6]=…）`。
     - `FadeOut { .. }` → 若在播 `stop_bgm()`（线程按起播时记下的 200/1ms 在后台淡出，不 join）。
     - `Stop` → 若在播 `stop_bgm()`（此时通常已在淡出、非播放态 → 实际为空操作）。
  5. `playing = !muted && driver.audio().is_some_and(|c| c.is_bgm_playing())`；`m.set_bgm_playing(playing)`。
- 调用点：`start_map`（起播）；`tick` 的 `if self.map.is_some()` 分支在 `tick_ms`+`play_map_sounds`
  之后、`apply_map_outcome` 之前；`handle` 的 `if self.map.is_some() && !self.menu.is_open()`
  分支在 `play_map_sounds` 之后、`apply_map_outcome` 之前。
- `open_menu_from_map`：`m.clear_outcome(); m.on_menu_open(self.bgm_muted);`（不改任何 BGM 句柄）。

### 3.3 `apps/desktop/src/audio/adv_audio.rs`

- `ChannelSet` 新字段 `pending_bgm_fade_out_ms: Option<u32>`（仅 `play_map_bgm` 设置，`build_bgm_request`
  消费后回默认 `STOP_FADE_OUT_MS = 100`）；`build_bgm_request` 由 `&self` 改 `&mut self`（现有同文件测试
  一处 `let set` → `let mut set`）。同号去重早退时清 `pending` 避免残留。
- `pub fn is_bgm_playing(&self) -> bool`：`self.bgm.as_ref().is_some_and(|ch| !ch.is_finished())`
  （≈ `sub_403520`）。
- `pub fn play_map_bgm(&mut self, id: u32, fade_out_ms: u32)`：设 `pending_bgm_fade_out_ms = Some(fade_out_ms)`，
  `play_bgm_with_fade(id, Some(0), None)` → loop=true、fade_in=0ms；走现有 `resolve_bgm`（`ADV_BGM`
  ordinal key → 文件名）与 BGM 通道（`gains.bgm` / `AudioChannel::Bgm` 的运行时音量 = 700 默认/GAS1 BGM 音量）。
- 测试替身（全部 `#[cfg(test)]`，不打开 waveOut / 不读资源）：
  - `VoiceChannel::test_only_dummy(label)`：永不结束的假线程（等 `request_stop`）。
  - `ChannelSet::test_only_with_bgm_map(&[(id, file)])`：空表 + 指定 BGM 映射 + `test_only_fake_audio: true`
    → `spawn` 直接装假线程并 `started += 1`。
  - `ChannelSet::test_only_install_playing_bgm(id)`、`test_only_last_bgm_fade_out_ms()`（`last_bgm_fade_out_ms`
    在 `build_bgm_request` 记录）。
  - 生产结构仅多两个 `#[cfg(test)]` 字段（`test_only_fake_audio`、`last_bgm_fade_out_ms`）。

### 3.4 `apps/desktop/src/adv_driver.rs`（仅测试 hunk）

- `#[cfg(test)] pub(crate) fn attach_channels_for_test(&mut self, channels: ChannelSet)`：把替身通道塞进
  `AdvDriver.audio`，供宿主接线测试走真实的 `AdvScene::sync_map_bgm → ChannelSet::play_map_bgm`。

## 4. 测试

### 4.1 `modes::map::tests`（真资产，无音频设备）

内加 helper `real_scene_with_bgm(clock, bgm_id)`（`open_snapshot`，state28 `[1,1,1,0,0,0,0]`）。

1. `real_map_bgm_w010_resolves_adv_bgm_table_and_init_play_action`
   - w010=41 → `bgm_file()==Some("BGM_A20.wav")`；w010=26 → `Some("BGM_A07.wav")`；
     0 / 9999 → `None`；open 不直接排 op。
   - 未静音 `begin_initial_bgm()` → `[Play{id:41, file:"BGM_A20.wav", fade_out_ms:200}]`，再调无 op。
   - 静音 → 无 op 但 `bgm_file` 仍为 `Some("BGM_A20.wav")`。
   - `set_skip_transitions(true)` → `Play{…, fade_out_ms:1}`。
2. `real_map_bgm_4417_waits_200ms_only_while_real_playing_then_emits_fadeout_and_stop`
   - 起播 op → `set_bgm_playing(true)` → Armed；换块按钮 1：`!bgm_fade_pending()`、无 op、BGM 仍在播；
     换块后 BGM 仍在播。
   - BLOCK2 事件按钮 5 → `bgm_fade_pending()`、`[FadeOut{ms:200}]`；`set_bgm_playing(false)` 后等待仍在。
   - 6×17ms → Dispatch 但仍 pending；再 11×17ms 仍 pending 无 Stop；第 12 个（总第 18 tick）→
     `Selected` 且 `[Stop]`、`bgm_playing()==false`。
3. `real_map_without_bgm_keeps_4417_immediate_dispatch`
   - w010=0 → 无 Play、`bgm_playing==false`；事件 → 不设 4417、无 op；6×17ms → Dispatch；下一 tick
     立即 `Selected`（旧行为）。
4. `real_map_bgm_esc_keeps_playing_and_menu_return_reopens_only_muted_to_unmuted`
   - 在播 Esc（`on_menu_open(false)`）：`in_menu`、仍在播、无 op；`on_menu_return(false)==false`、无 op。
   - 在播 Esc → `on_menu_return(true)`：不重开。
   - 静音 Esc → `on_menu_return(true)`：不重开。
   - 静音 Esc → `on_menu_return(false)==true`：`[Play{41,"BGM_A20.wav",200}]`，再调不重复。
   - Init 时静音（从未播）同样可被重开；w010=0 时即使 latch 也不重开。

### 4.2 `modes::adv::map_mode_tests`（真 `0220.scn` 尾部 + 替身 `ChannelSet`）

helper `real_0220_tail_scene()`（复用真 0220 `:L0220003` 尾部切片，注入
`test_only_with_bgm_map(&[(41,"BGM_A20.wav"),(26,"BGM_A07.wav")])`）、`tick_map_to_ready`。

1. `real_0220_map_bgm_plays_bgm_a20_and_4417_fades_before_selection`
   - `scene.advance()`（消费 `w010=41; \exit(1)`）后：`map.bgm_id()==41`、`bgm_file()==Some("BGM_A20.wav")`、
     `bgm_playing()==true`；通道 `current_bgm_id()==Some(41)`、`bgm_label()==Some("BGM BGM_A20.wav")`、
     在播、`counts().0==1`、`bgm_stops==0`、`test_only_last_bgm_fade_out_ms()==Some(200)`。
   - 淡入至 Armed → 点事件按钮 5：`FadeOut` 态、`bgm_fade_pending()`、`!bgm_playing()`；
     通道 `bgm_stops==1`、`current_bgm_id()==None`、不在播。
   - 前 17 个 0.017s tick：`map` 仍在（第 17 tick 时 `Phase::Dispatch` 且 pending）；第 18 tick：
     `map.is_none()`（→ Selected → ADV 跳转）、`script_name` 非空。
2. `real_0220_map_bgm_muted_at_init_replays_only_after_menu_unmute_and_return`
   - `GasSettings::default()` 置 `unknown_18=1` → `apply_runtime_config` → `scene.advance()`：
     `bgm_file` 已解析、`bgm_playing()==false`、通道 `counts().0==0`、`current_bgm_id()==None`。
   - Armed → `handle(Cancel)` → 菜单开、`map.in_menu()`、`bgm_muted()`。
   - 菜单开着时 `unknown_18=0` + `apply_runtime_config`；`tick(0.016)`（菜单分支）后 `counts().0` 仍 0。
   - `menu.close()` + 下一 `tick(0.016)` → `!in_menu()`、`bgm_playing()==true`、`counts().0==1`、
     `current_bgm_id()==Some(41)`、`bgm_label()==Some("BGM BGM_A20.wav")`、在播、`bgm_stops==0`。
3. `real_0220_map_bgm_esc_keeps_playing_then_menu_mute_stops_and_unmute_replays`
   - 在播 Esc：菜单开、`in_menu`；通道仍在播 `current_bgm_id()==Some(41)`、`counts().0==1`、`bgm_stops==0`。
   - 关菜单 + tick：`!in_menu`、仍在播、`counts().0==1`、`bgm_stops==0`（原曲没停过、没重播）。
   - Esc → 菜单里 `unknown_18=1` → `apply_runtime_config` 当刻（`sub_4055D0→sub_4035A0`）：
     `!is_bgm_playing()`、`bgm_stops==stops0+1`（stops0=1 来自尾部 `\BGM(0)`），菜单仍开着；
     菜单 tick 期间地图不 Update、BGM 保持停；关菜单 + tick：
     `!bgm_playing()`、`bgm_muted()`、`bgm_stops==stops0+1`、`!is_bgm_playing()`、`current_bgm_id()==None`、
     `counts().0==1`（4417=0 不重开）。
   - 静音中 Esc → 菜单里 `unknown_18=0` → 关菜单 + tick：`bgm_playing()`、`!bgm_muted()`、
     `counts().0==2`（重开 1 次）、`current_bgm_id()==Some(41)`、在播、`bgm_stops==1`。

### 4.3 命令与结果

- `cargo check -p desktop --bin desktop --offline` → 退出 0（生产代码）。
- `cargo test -p desktop --bin desktop map_bgm --offline` → 见下「执行记录」。
- `cargo test -p desktop --bin desktop --offline`（全量）、`cargo test -p desktop --test behavior_evidence --offline`、
  `input_audit` → 见「执行记录」。

### 4.4 变异验证

见「执行记录」（把关键判据临时改错，确认对应新测试变红，再恢复）。

## 5. 未做 / 边界 / 已知差异

- **未在真声卡上听音验证**（本任务环境无音频设备；不启动游戏）。播放请求路径（`ADV_BGM` 解析 →
  `PlayRequest` → 循环 BGM 线程）由既有 `adv_audio` 单测与本任务替身计数覆盖；淡出 200ms 是我方
  BGM 线程的既有线性淡出时长（起播时写入 `PlayRequest.fade_out_ms`），map 的 4417 等待是独立的
  逻辑毫秒计时（不依赖音频线程回信）。
- 音量：原版在每次 `sub_403420` 里 `SetVolume(config[+20]=700)`；我方走共享 `AudioChannel::Bgm`
  的运行时增益（`GAS1` BGM 音量，默认 700），没有在 map 每次起播再单独 `SetVolume`。
- 原版「`config[6]` 改静音 → `sub_4035A0` CloseWave」：地图在暂停菜单挂起时，`apply_runtime_config`
  当刻执行；`sync_map_bgm` 每帧还做一次兜底（地图在屏非菜单时也生效）。从 ADV/title 等 map 不在屏的
  界面改静音，由既有的 `audio::apply_gas_settings` → `RUNTIME_AUDIO.bgm_muted` 管（未改）。
- 标题/ADV 与 map 共用 BGM 槽是原版行为（`*(game+820)`）；map 退出（`Selected` 时 4417 已 Stop/Close）
  后新 ADV 脚本若自带 `\Bgm` 由既有 ADV 逻辑处理，本任务未改 ADV `\Bgm`。
- `MapSnapshot` 增加 `bgm_id` 属结构体字面量破坏性变更：仓内两处字面量已同步
  （`map/mod.rs` 测试 `..MapSnapshot::default()`、`adv/mod.rs::start_map`）。
- 没有新增/移动 `InputEvent::*`（input_audit 无需更新）。
- `docs/38 §3.6` 的 `+24` 标注未改（不属于本任务写域；本文件 §2.1 已给出代码/机器码依据）。

## 6. 执行记录

基线（任务开始时）：`cargo test -p desktop --bin desktop` 1461 passed / 8 ignored；
`behavior_evidence` 21 passed；`input_audit` 11 passed。以下是收尾时实际运行结果（2026-12-18 22:27-22:34 JST）：

| 命令 | 结果 |
|---|---|
| `cargo check -p desktop --bin desktop --offline` | 退出 0（生产代码；仅既有 warnings） |
| `cargo check -p desktop --bin desktop --tests --offline` | 退出 0（待其他代理修好其并发测试后） |
| `cargo test -p desktop --bin desktop map_bgm --offline` | **6 passed, 0 failed**（6 个新测试，见 §4.1/§4.2） |
| `cargo test -p desktop --bin desktop real_map_without_bgm --offline` | 1 passed |
| `cargo test -p desktop --bin desktop real_map_m5 --offline` | **9 passed**（既有 M5 测试无回归） |
| `cargo test -p desktop --bin desktop audio::adv_audio --offline` | **29 passed, 0 failed, 4 ignored**（ignored 为原有需真声卡/手工对拍） |
| `cargo test -p desktop --test behavior_evidence --offline` | **21 passed, 0 failed** |
| `cargo test -p desktop --test input_audit --offline` | **11 passed, 0 failed** |
| `cargo test -p desktop --bin desktop --offline`（全量，22:39 最终树） | **1487 passed, 0 failed, 8 ignored**。中间一次全量（22:32）曾有 1 个非本任务的 title 失败（`modes::title::tests::saveload_save_confirm_refreshes_in_place_without_replaying_entrance`，`left: Some("pfscr10.rat") right: None`，标题 `.rat` 入场重播，title 代理 docs/159 的并发改动），对方修好后最终全量 0 failed。 |

### 6.1 变异验证（已恢复源文件，不残留变异）

- **变异 A（去掉 Esc latch 条件）**：`MapScene::on_menu_return` 里
  `let reopen = self.esc_bgm_muted && !bgm_muted && self.bgm_file.is_some();`
  临时改成 `let reopen = !bgm_muted && self.bgm_file.is_some();`（即「只要回到地图且未静音就重播」的
  错误近似）。结果：
  - `real_map_bgm_esc_keeps_playing_and_menu_return_reopens_only_muted_to_unmuted` **FAILED**
    （`map/mod.rs:3621`：在播→Esc→返回 时错误地 `on_menu_return(false)==true`）；
  - `real_0220_map_bgm_esc_keeps_playing_then_menu_mute_stops_and_unmute_replays` **FAILED**
    （`adv/mod.rs:23805`（当时行号，现 :23815）：`未停过 → 返回不重播`，`left: 2`（起播次数）`right: 1`）。
  恢复后两测试通过。
- **变异 B（恢复旧行为：`bgm_playing=false` 时清等待）**：`MapScene::set_bgm_playing` 临时加回
  `if !playing { self.bgm_fade_wait_ms = None; }`。结果：
  - `real_map_bgm_4417_waits_200ms_only_while_real_playing_then_emits_fadeout_and_stop` **FAILED**
    （`map/mod.rs:3552`：宿主执行 FadeOut 后 `set_bgm_playing(false)` 把 4417 等待清掉）；
  - `real_0220_map_bgm_plays_bgm_a20_and_4417_fades_before_selection` **FAILED**
    （`adv/mod.rs:23682`（当时行号，现 :23692）：点击后等待未保持）。
  恢复后 6/6 新测试通过。

### 6.2 构建期间的并发噪声（记录，非本任务遗留）

- 21:57-22:15 期间 `cargo check --tests` 曾因其他代理尚未落地的并发改动失败：
  `adv_driver.rs` 的 `note_map_esc`/`capture_adv_exit`（随后被对方补上）、`resume_tests` helper 可见性、
  `progress.rs::SaveData::to_bytes`、以及 docs/158 测试被临时追加进 `adv_state18_rat_freeze_tests` 模块
  导致 `map_scene_with_assets` 不可见。对方修复后 `--tests` 编译退出 0；本任务未改这些行。

## 7. `git status -s`

（22:34 JST；本仓多代理并行，故包含其他任务的文件）

```text
 M apps/desktop/src/adv_driver.rs
 M apps/desktop/src/audio/adv_audio.rs
 M apps/desktop/src/modes/adv/mod.rs
 M apps/desktop/src/modes/adv/progress.rs
 M apps/desktop/src/modes/adv/rat_layer.rs
 M apps/desktop/src/modes/adv/rewind_dialog.rs
 M apps/desktop/src/modes/debug/advrun.rs
 M apps/desktop/src/modes/map/mod.rs
 M apps/desktop/src/modes/sweep.rs
 M apps/desktop/src/modes/title/anim.rs
 M apps/desktop/src/modes/title/load.rs
 M apps/desktop/src/modes/title/mod.rs
 M apps/desktop/src/modes/title/state.rs
 M apps/desktop/src/modes/title/tests.rs
 M apps/desktop/src/tex_cache.rs
 M crates/rt-gfx/src/renderer.rs
 M crates/rt-vm/src/vm.rs
?? docs/156-舰内游走BGM与Esc菜单返回恢复.md
?? docs/157-ADV状态18-脚本冻结到rat到点.md
?? docs/158-存档尾字与payload恢复-tail452-456-16e.md
?? docs/159-界面转场审计留待-存档后入场与回标题等.md
?? docs/160-GPU纹理上传缓存与引用计数.md
```

**本任务直接改动的文件**（其余为其他代理的并发改动）：

- `apps/desktop/src/modes/map/mod.rs`：`MapSnapshot.bgm_id`（:264）、`MapBgmOp`（:274）、
  `resolve_map_bgm_file`（:298）、`begin_initial_bgm`（:794）、`on_menu_open`（:811）、
  `on_menu_return`（:821）、`tick_ms` 的 4417/`0x4741` 分支（`Stop` op :926）、`begin_fade_out`（:1071）、
  `MapScene` 新字段/访问器、测试 :3460/:3511/:3575/:3608。
- `apps/desktop/src/modes/adv/mod.rs`：`AdvScene.bgm_muted`（:1624，构造 :2581）、
  `apply_runtime_config` 同步 + 即时静音停播（:2740 起）、`start_map` 的 `bgm_id`（:3807）/mute/sync、
  `sync_map_bgm`（:3885）、`open_menu_from_map` 的 `on_menu_open`（:4014）、
  `tick` map 分支（sync :4303）/`handle` map 分支（sync :4712）、
  测试 :23625/:23658/:23722/:23782。
- `apps/desktop/src/audio/adv_audio.rs`：`pending_bgm_fade_out_ms`（:435）、`build_bgm_request`（:667）、
  `is_bgm_playing`（:696）、`play_map_bgm`（:710）、测试替身 `test_only_with_bgm_map`（:1301）等。
- `apps/desktop/src/adv_driver.rs`：仅 `#[cfg(test)] attach_channels_for_test`（:1853）。
- `docs/156-舰内游走BGM与Esc菜单返回恢复.md`（本文件）。

`_tmp/impl-map-bgm-menu-restore/` 下的取证脚本/输出为未跟踪临时文件（不进交付）。
