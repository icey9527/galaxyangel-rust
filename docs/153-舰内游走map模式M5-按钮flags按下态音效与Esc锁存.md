# 153 — 舰内游走（`map`）M5：按钮 flags / pressed 4–6 / 系统音 / Esc 锁存 / 4417 / 1ms 过渡 / CHARA 32×32

> 任务：`p19-map-m5-flags-sfx`（tree `tree-847974de4435f352`）；基线 **HEAD = `569ed4a`**。
> 写域：`apps/desktop/src/modes/map/*`、`apps/desktop/src/modes/adv/mod.rs`（只动 map 分支 + map_mode_tests）、
> `docs/153`；`audio/*` 无需改（复用现有 `SysSfx::play_hover/play_confirm`）。
> 临时文件/日志/备份：`_tmp/impl-map-m5-flags-sfx/`（`scan_hits.txt`、`test_*.log`、`mutate*.py`、`count565.py`、`chara.py`）。
> **禁止启动游戏进程**：本轮全部为无 GPU 真数据/源码测试，没有 release 截图；未 commit/add/checkout/stash。

## 0. 一句话结论

1. **按钮 flags 各位已按机器码全部定性并在 Rust 落地**：`&1` 矩形前缀、`&2`/`&8` 画 4xx、`&0x10` 禁用仍保留
   1xx、`&0x40` 点击音改按下时播、`&0x80` 静音、`0x80000000` 隐藏；**`&0x20` 与高 16 位在原版 EXE 无消费者**
   （高 16 位只是换块按钮的目标块号，恰等于按钮下标）。真实 4 块按钮 flags 只有
   `{0x4,0x12,0x520,0x10920,0x20620,0x30a20}`：**没有 `&1/&0x40/&0x80/&8/隐藏`**。
2. **按下态 4/5/6 没有专属贴图**（`300+i` 是禁用 `b` 层，不是 pressed 图）。已实现等价按钮管理器状态机：
   3→4 按下 / 焦点跟随鼠标 / 拖到别的按钮松开确认新的那个 / 拖到空白松开取消（回 3）→ 5→6 后
   `0x410CA0` 才 phase 3 淡出；淡入完成只到 phase 2 + 管理 2，下一帧轮询才 3。
3. **`sub_402DB0` 音效已接**：`a2=0` 悬停 = `ses_0001.wav` → `SysSfx::play_hover()`；`a2=1` 点击 = `ses_0003.wav`
   → `SysSfx::play_confirm()`。地图排队，`AdvScene` 在 tick/handle 的 map 分支用现有 `SysSfx` 消费。
4. **Esc 锁存 `this+4416` 已实现**：非 Armed 的 Cancel 只锁存；phase 2 第一个 Update（先于按钮轮询）消费 → `Menu`，
   不重播淡入；换块淡出期锁存跨重建保留（原版 4416 只在 `sub_412290`/构造函数清 0）。
5. **`4417` 不是 auto**：是「选事件时若 `this+16` BGM 在播 → `SetFadeOut(sub_4121F0(200))` 并置 4417，
   phase 4 等 `0x4741`（BGM 淡出完成）再 `sub_4110C0` 派发」。已实现等价 `bgm_fade_wait_ms`（默认 BGM 未播 →
   立即派发，行为不变）；**地图 BGM 播放器本身仍未移植**，所以 `4417` 运行时默认不置位。
   **`*(game+776)+8` 是真实配置位**：GAS1/GAS0 `GasSettings.unknown_00[2]`（结构 `+0x08`），配置界面按钮 16/17
   写入口存在；`==0` 即「关闭动画」，`sub_4121F0` 把 100/200ms 折成 **1ms** → 已接
   `runtime_config.skip_transitions` 到 `MapScene::set_skip_transitions`（start_map 一次 + 每帧同步）。
6. **`\Exit(1)` → `start_map` 失败回退**：新增真资源但 tbi_77 缺失的专门验收测试；日志 + 无半成品 map +
   同帧继续旧 ADV 取指 + 多帧 tick/再 advance 不卡死。
7. **右图 3 个约 44×44 小人脸不是另一套图**：`sub_411E80` 每个非零 CHAR 槽只从 `Map.tbl [CHARA]` 取一张
   `pmchrN_M.t32`，真数据 16 张全部是 **32×32 T32**，没有表情叠图 / 没有 `SetScale`；3 张 `pmchr1_*` 在容器缺失。
   右图看起来更大是原版窗口截图缩放：客户端约 772px 宽 / 逻辑 640 → 1.206×，32×1.206≈38.6px（加插值/边框~41px）；
   我方左窗客户端 638px ≈ 1.0× → 32px。且左图是 C 区 2 日 12:00、右图是 D 区 40 日 22:30，人物数量本身就不同。

---

## 1. 按钮 flags 各位（原版机器码/伪 C → Rust）

证据：`reverse/ida_pseudo/GA_chs_window.c`（下称 `pC`）`sub_401CD0` 532-583、`sub_401DF0` 599-622、
`sub_401E60` 633-…、`sub_401F00` 677-752、`sub_402070` 753-774、`sub_402130` 797-942、`sub_4023F0` 943-992、
`sub_4024B0` 996-1037、`sub_402670` 1096-1130、`sub_4026E0` 1131-…、`sub_4029F0` 1309-1333、`sub_402A60` 1334-…、
`sub_402AE0`、`sub_402DB0` 1500-1570。反汇编核对：`python tools/disasm.py 402130 -n 150`、`410CA0 -n 260`。

| 位 | 原版语义（机器码/伪 C 行） | 真实数据（4 块全部） | 我方（M5） |
|---|---|---|---|
| `0x1` | `sub_401F00` 循环：`&4` 禁用跳过；`!(flags&1)` → **break** 转 `PtCanClick`；`&1` → `sub_402070` 判 `sub_401DB0` 的 `this[18][i]` = **`200+i` 图头矩形**，先命中者胜（`0x401E9D/0x401FE1`） | **无任何按钮设** → 原版真实走 `PtCanClick` 对象命中 | `hit_button` 加连续 `&1` 前缀矩形分支（`rect_hit_sprite()` = 仅 200+i）；真实走原近似。测试 `real_map_m5_flag_1_rect_prefix_wins_over_pt_can_click_approximation` |
| `0x2` | `sub_402130` 悬停/focused 分支才画 `400+i`（`flags&2`） | 可用非换块按钮 `0x12` 全部带；换块按钮不带 | `visible_sprites` focused 分支 `&2 → push(3)`（旧断言保持） |
| `0x4` | 禁用：只画 `300+i`（`b`），不可悬停/点击/键盘跳过 | 当前块按钮、空槽、静态槽 = `0x4` | 既有 `is_disabled_by_flag`/`is_enabled`；空槽 flags 整体覆盖为 4 |
| `0x8` | **非悬停 / 禁用**时画 `400+i`（`0x402341 and eax,8`；`sub_402130` 两处） | 无 | `visible_sprites` 非 focused/禁用分支 `&8 → push(3)` |
| `0x10` | **非悬停分支**显示 `100+i` 的条件之一：`!valid || !(flags&4) || (valid && flags&0x10)`（`0x4021CE and eax,0x10`）→ **`&4` 禁用时若 `&0x10` 置位仍画常态图** | 可用非换块按钮 `0x12` 带；真实不改变表现 | `visible_sprites` 禁用分支 `flags&0x10 → push(0)`。**更正 docs/93「0x10 死代码」** |
| `0x20` | **全 EXE 无消费者**：`0x401000..0x402fff` 反汇编无 `and reg,0x20` 作用于 flags；按钮管理器/地图类伪 C 也未见 | 全部可用换块按钮带（`0x520/0x10920/0x20620/0x30a20`） | 只记录（`MapButton` 文档 + 真实扫描断言）；不据此改逻辑 |
| `0x40` | `0x4023F0`：按下的鼠标命中焦点且 `&0x40` → `sub_4022DB0(1)` 播点击音；`0x4024B0` 松开时 `&0x40` 已播过→不再播。`sub_401DF0` 在 **state==4** 时对 `&0x40` 返回 focus，但 **Map 的 `0x410CA0` 要求 `this[13]==6`**（`0x410D42 cmp dword [ecx+0x34],6`，`0x410D4C call 401DF0`）→ **map 里不是 mouse-down 立即确认** | 无 | 实现点击音时机（`pointer_down` 播 / `pointer_up` 不播），按下不改变 phase；`real_map_m5_flags_0x40_and_0x80_sound_only` 钉住 |
| `0x80` | 静音：`0x401CD0` 换焦点到新按钮时 `(flags&0x80)==0` 才播 hover；`0x4023F0/0x4024B0/0x4029F0/0x402750` 同理 | 无 | `is_sfx_muted_by_flag` 在悬停、键盘导航、按下/松开、Enter 四处抑制；不改交互 |
| `0x100..0x800` | `sub_402750` 光标吸附象限（`&0x100/0x200/0x400/0x800` 对应左/右、上/下、四分之一）；本移植无光标吸附动画（M4 已记近似） | 换块按钮目标块 0/1/2/3 固定 `0x500/0x900/0x600/0xa00` | 真实扫描测试钉住这 4 个值；不改 |
| `0x80000000` | 隐藏：`sub_402130` 四层全 `Show(0)`（`0x402183 and eax,0x80000000`）；键盘导航 `flags & 0x80000004` 跳过 | 无 | `is_hidden_by_flag`：`visible_sprites` 返回空、`is_enabled` false；&1 矩形前缀按原版不跳隐藏（仅跳 `&4`） |
| 高 16 位 | **原版代码未读**：`0x410CA0` 把 `sub_401CD0` 返回的按钮下标 0..3 直接当目标块号；全 EXE 伪 C 无对 flags 高 16 位的移位/掩码消费 | 可用换块按钮 `flags>>16 == 按钮下标 == 目标块号 i`（0..3）；当前块那个 `&4` 不带 | `target_block_hi16()` 只作数据核对诊断；派发仍用下标（与原版等价） |

真实数据扫描（`real_map_m5_button_flags_scan_and_target_block_hi16`，真 `Map.tbl`）：
* 全部取值集合恰为 `[0x4, 0x12, 0x520, 0x10920, 0x20620, 0x30a20]`；
* `enabled_block == 12`（4 块 × 3 个其它块），`enabled_event == 21`（可用非换块按钮）；
* 无任何按钮带 `0x1 | 0x8 | 0x40 | 0x80 | 0x80000000`。

**`&1`/`PtCanClick` 剩余近似（如实记）**：真实数据无 `&1` → 原版走 `CGMan::PtCanClick` 的逐对象虚函数
`[vtbl+0x1C]`（docs/80 §2.2，图元级命中），不是框矩形。我方 `hit_button` 的路径②仍用「可见候选按钮的
`200+i` 没有则 `100+i` 图头矩形 + priority 最大者」近似（`button_hit_rects`），没有像素/对象表级命中；
这是已知近似，未在真实数据上观察到误判（M2 旧测试保持），本轮不冒充已实现 `PtCanClick`。

## 2. 按钮管理器状态机 4/5/6 与 `MapPhase` 的融合

### 2.1 原版（pC / disasm）

| 环节 | 原版 | 伪 C/机器码 |
|---|---|---|
| 打开地图 | `this[13]=1`（Idle）；`sub_401440` 建完 = 1 | `sub_401C60/401440` |
| 淡入 100ms 完成（18501） | `sub_411060`：主 phase 1→2，`sub_401CB0(mgr)`：1→2（Ready） | `0x411060`；`sub_401CB0` pC 519-528 |
| phase 2 第一次 Update | `sub_401CD0` case 2：`sub_4020D0(1); this[13]=3`（Armed） | pC 539-543；`0x410D12 call 401cd0` |
| state 3/4 每帧鼠标轮询 | `sub_401F00`：命中变化 → 改 `this[14]`、`sub_4020D0(1)`；命中 `-1` 则清焦点不播音；新目标非 `&0x80` → `sub_402DB0(0)` hover | pC 544-573 |
| OnLButtonDown | 仅 state==3：`this[13]=4`；若焦点 `!=-1` SetCapture；`&0x40` 且当前命中==焦点且未静音 → 点击音 | `sub_4023F0` pC 943-992 |
| OnLButtonUp | 仅 state==4：ReleaseCapture；`this[14]==-1` 或 `sub_401F00()!=this[14]` 或 disabled → `this[13]=3` 取消返回 -1；否则（非 `&0x40` 且非 `&0x80`）播点击音，`this[13]=5` | `sub_4024B0` pC 996-1037 |
| 下一次轮询 | case 5 → `this[13]=6`；case 6 不动返回 `this[14]` | pC 574-580 |
| 键盘 Enter | `sub_4029F0`：仅 state==3；焦点有效非 `&4`；未静音播点击音；`this[13]=5` | pC 1309-1333 |
| 键盘方向/Tab | `sub_402670/4026E0`：仅 state==3；跳过 `flags&0x80000004`；末尾 `sub_402750` 对有效焦点且非 `&0x80` 播 hover 音 | pC 1096-…；`sub_402750` |
| 何时进淡出 | `0x410CA0`：`this[13]==6 && sub_401DF0(mgr)!=-1` → `this[4400]=3` + `0x411250(this,2,100,0,0)` | `0x410D42..0x410D74` |
| 贴图 | `sub_402130` 只看 `flags` 与 `this[14]`（焦点），**不看 `this[13]` 状态** → pressed 4/5/6 没有新图；仍是 focused 的 `100+i + 200+i (+400+i if &2)` | `0x402130` |

### 2.2 我方实现

* 新增 `MapButtonState { Idle=1, Ready=2, Armed=3, Pressed=4, Released=5, Clicked=6 }`（`map/mod.rs:151`）。
* `is_ready()` 现在要求 `phase==Armed && manager==Armed && outcome==None`。
  淡入完成 tick → `phase=Armed, manager=Ready`；下一次 `tick_ms`（即使 `dt=0`）`poll_manager()` → `Armed`。
  **旧 M4 测试 `real_map_m4_fade_phase_timeline_alpha_and_input_gate` 中「到 100ms 立刻 is_ready」已按原版更正**：
  增加 `manager==Ready`、`!is_ready()`、`tick_ms(0)` 后 `Armed`；并**移除该测试在淡入期按 Cancel 的旧断言**
  （旧 M4 把 Esc 也吃了；M5 按原版锁存后该测试会被 4416 在 Armed 首帧带进 Menu，专测见 M5 Esc 测试）。
* `tick_ms` 在 `phase==Armed` 先消费 `esc_latched`，否则 `poll_manager()`；`poll_manager` 实现
  Ready→Armed、Armed/Pressed 指针重算焦点、Released→Clicked 后按 `sub_401DF0` 调 `begin_fade_out`/`select`。
  合法路径不会把 6 + 无效焦点变得卡死（恢复 3）。
* `pointer_down(x,y)` / `pointer_up(x,y)` 是公开的等价 down/up 入口；`handle(Click{x,y})` = down+up+poll
  （现宿主 `rt-gfx` 的 `InputEvent` 只有合并 `Click`，没有单独 down/up 事件 → 真实窗口的「按住中间图」
  与拖出取消只能由 `Tick` 轮询/未来输入扩展驱动；本轮未改 `rt-gfx` 输入枚举，保持写域）。
  `handle(PointerMove)` 在 `manager==Pressed` 时也放行（原版 state 4 继续 `sub_401F00` 轮询）。
* `pointer_move` 在相对空白处 → 焦点 `-1`；Pressed 下拖到另一个按钮 → 焦点跟过去，松开确认新的那个；
  松开时 `hit != focus` → 取消回 3、不播音；Pressed→Released 后 phase 仍是 Armed，下一次 tick 轮询到 6
  才 phase 3。`handle(Click)`/`handle(Confirm)` 为了匹配宿主「一次语义事件 = 本帧处理」的旧行为，
  在调用内合并了下一次轮询（5→6→phase 3）；与外部逐帧 `pointer_down`/`tick` 路径只差这一拍。
* 换块派发/直接 `switch_block`/`apply_block` → `manager=Idle`（重建新按钮管理器，焦点回到 -1）。
* `is_enabled` 加隐藏位过滤；真实扫描无隐藏/`&8`，不影响旧数据断言。

## 3. 点击 / 悬停音（`sub_402DB0`）

* `sub_402DB0(this, a2)`（pC 1500-1570）：
  * `a2=0` 悬停：重播 `this+92`（`sub_401440` 在 240-254 用 `ga_base.tbl [SYS_SND]` → `ga_syssnd.idx`
    `[GA_SYSSOUND] [PATH]` + `GetStrFromIdx(0)` 打开的 wave）= 第 0 条 = **`ses_0001.wav`**；
  * `a2=1` 点击：同一 idx 的 `GetStrFromIdx(1)` = 第 1 条 = **`ses_0003.wav`**；两者都受 `config[10]` 与
    "正在播且已设过音量" 条件约束（`v15[10]` = `GAS0 +0x28`，默认 0）。
* 现有 `crate::audio::sys_sfx`：`SYS_SE_HOVER=0 → ses_0001.wav → play_hover()`；
  `SYS_SE_CONFIRM=1 → ses_0003.wav → play_confirm()`（`sys_sfx.rs` 85-88、371-383）。无需改 `audio/*`。
* `MapScene` 只排队 `Vec<MapSound> { Hover, Confirm }`：
  * 指针悬停：焦点**变化**且新焦点存在、非 `&0x80` → `Hover`（`0x401CD0`）；
  * 键盘 Tab/BackTab/方向：`move_focus` 后对有效焦点且非 `&0x80` → `Hover`（`sub_402750`）；
  * 鼠标点击：`&0x40` 且按下命中焦点 → 按下播 `Confirm`，松开不播；否则松开命中有效焦点且非 `&0x80` → `Confirm`；
  * 键盘 Enter：焦点有效、非 `&0x80` → `Confirm`（`sub_4029F0`）。
* `AdvScene::play_map_sounds(sfx, map)`（`adv/mod.rs:3809`）消费队列：`Hover → sfx.play_hover()`，
  `Confirm → sfx.play_confirm()`；在 tick 的 map 分支（`adv/mod.rs:4158-4161`）和 handle 的 map 分支
  （`adv/mod.rs:4550`）调用；无 `SysSfx` 时丢弃队列不影响状态机。
* 测试 `map_hover_and_confirm_drive_syss_sfx_hover_and_confirm_channels`：静音 `SysSfx::open_with(Err)` 计数
  `(hover,confirm,cancel)==(1,1,0)`，同时断言地图队列已被宿主清空。

## 4. 淡入期 Esc 锁存 `this+4416`

原版：`sub_410AF0` case 27（pC 13026-13031）在 `this[4396]==1` 时只写 `this+4416=1`，不看子相位；
`0x410CA0` 13269-13273 只在 phase 2 检查 4416 → `sub_412290` 开菜单并清 4416；`sub_412470` 菜单返回时
主相位保持/恢复 2、不重播淡入。

实现：`MapScene.esc_latched`：`handle(Cancel)` 在 `phase==Armed && manager==Armed` 直接 `Menu`；
其他情况（淡入、淡出、Armed 但管理器 Ready/Pressed）只置锁存。`tick_ms` 在 `phase==Armed` **最先**检查
锁存 → 清锁存、`outcome=Menu`（先于 `poll_manager`，与原版 `0x410CA0` 顺序一致）；`clear_outcome()` 后
下一次 `tick_ms(0)` 轮询 2→3 恢复 Armed，`fade_elapsed_ms` 保持 100（不重播淡入）。
测试 `real_map_m5_esc_latch_during_fade_in_is_consumed_on_first_armed_frame`：
淡入期 Cancel 不立即开菜单/不改 phase；85ms 仍无；100ms 变 Armed(Ready) 仍无；下一帧 `tick_ms(0)` → Menu，
锁存清、alpha 仍 255；`clear_outcome`+`tick_ms(0)` → Armed；另钉住「换块淡出期 Esc 锁存跨重建，新块
Armed 后第一帧 Menu，且 block==1 已生效」。

## 5. `4417` / 200ms 与 `*(game+776)+8 == 0`

### 5.1 `4417` = 等 BGM 淡出，不是 auto

机器码 `0x410D79..0x410DB5`（`sub_410CA0` phase 2 选事件分支）：
```
call sub_401DF0; cmp eax,4; jb clear_4417
ecx=[esi+0x10]; call sub_403520         ; BGM 播放器 this+16 是否在播
test eax,eax; je clear_4417
call sub_4121F0(200)                     ; 200ms（关闭动画时 1ms）
ecx=[esi+0x10]; push eax; call sub_403540 ; CDS::SetFadeOut(BGM,ms)
test eax,eax; je clear_4417
mov byte [esi+0x1141],1                  ; this+4417 = 1
```
`0x410CA0` 13265-13266：`phase==4 && !4417` 才 `sub_4110C0` 派发。
`sub_410A90`（pC 12977-13002）：`msg==18241 (0x4741)` 且 `phase>=3 && 4417` → 清 4417，`sub_403490` 停 BGM，
`sub_4034B0` 关 wave。`0x4741` 是 CDS fade-out 完成/点击消息（docs/38 §4.8、docs/10 §4.1）。
`sub_403520` = `CDS::IsPlaying(wave)`（pC 1901-1907），`sub_403540` = `CDS::SetFadeOut(wave,ms)`（pC 1911-1917）。
**所以不是 auto 计时，是给正在播的地图 BGM 做退场，等音频完成消息再切 ADV。**

Rust：新增 `MAP_BGM_FADE_MS=200`、`bgm_playing: bool`（默认 false）、`bgm_fade_wait_ms: Option<u32>`、
`set_bgm_playing()`、`bgm_fade_pending()`。`begin_fade_out` 只在 `MapPending::Event` 且 `bgm_playing` 时设
等待（`configured_fade_ms(200)` → 200 或 skip 时 1）；`tick_ms` 的 `Dispatch` 分支按 `dt_ms` 递减，未到点返回，
到点清等待并派发。换块不设等待。
真数据/现状：**我方 `map` 尚无 `this+16` BGM 播放器**（`start_map` 未起 BGM，`bgm_playing` 默认 false）→
运行时 4417 分支不会触发，派发行为与 M4 相同；等价逻辑用 `set_bgm_playing(true)` 测试钉住：
`real_map_m5_4417_waits_for_event_bgm_fade_but_not_block_switch`（换块不等待；事件进入 Dispatch 后前 11 个
17ms tick 仍等待、第 12 个清 4417 并给出 Selected）与 `...skip_transitions...`（1ms → 1 tick）。
**缺口如实记**：地图 BGM 播放/菜单返回恢复（`sub_412290` 把 4417 覆写成 `config[6]!=0`；`sub_412470`
在 `4417==1 && config[6]==0` 时 `sub_4033B0/403420` 重开 `this+4418` 的 BGM wave）未做，原因同上（无 BGM 播放器）。

### 5.2 `game+776+8` 是真实设置（不是没有写入口）

* `*(game+776)` = 144 字节 GAS0/GAS1 设置块（docs/38 §3.6）。`+8` = `GasSettings.unknown_00[2]`。
* `sub_4121F0`（pC 14067-14093）读 `*(game+776)` 前 0x38；`if (!v4[2]) return 1; if (a2<=1) return 1; return a2;`
  → 0 = 关动画（1ms），1 = 正常时长。
* 真实写入口：设置界面单选按钮 16/17 → `OptionSlot::Unknown08`（`title/config/mapping.rs:65`），
  `unknown_00[2]`（0/1）；`RuntimeConfig::from_gas`：`skip_transitions: g.unknown_00[2] == 0`
  （`adv/settings.rs:85,117`；注释引用原版 `sub_427AA0` 的同一 `if (!v4[2]) return 1`）。真实 GAS1 默认
  `[1,1,1]` → 默认正常 100ms。**旧 M4 文档「我方无该开关」已不成立**（开关存在，只是地图未接）。
* Rust：`MapScene.skip_transitions`、`set_skip_transitions()`、`configured_fade_ms()`、`fade_duration_ms()`；
  `fade_alpha` 与 `tick_ms` 用 `fade_duration_ms()`；`AdvScene::start_map` 开始时传
  `runtime_config.skip_transitions`（`adv/mod.rs:3776`），tick 每个 map 帧同步一次（`adv/mod.rs:4158`），
  菜单改设置后立即生效。默认 false → 100ms 所有旧测试不变。测试
  `real_map_m5_skip_transitions_uses_one_ms_fade_and_bgm_wait`：`fade_duration_ms()==1`，淡入1 tick、
  淡出1 tick、BGM 等待1ms需 dt≥1。

## 6. `\Exit(1)` 后 `start_map` 失败回退验收

M1 已有 `exit_1_without_assets_or_tables_falls_back_to_adv_without_sticking`（assets=None）与
`real_assets_but_wrong_tbi_falls_back_to_adv`（真资源 + `w098=77`）。本轮新增
`exit_1_real_assets_missing_tbi_logs_and_falls_back_without_sticking`（adv/mod.rs:23062）：
真 assets + `w098=77`（`tbi_77.tbl` 不存在）→ `start_map` 的 eprintln 日志路径返回 false；断言
`map.is_none()`、`map_gc.is_empty()`、`!menu_open`、`last_exit_n==Some(1)`、同一 `advance()` 后
`lines==["AFTER"]`、`pages_shown` 增加；16 次 `tick(0.017)` 无 panic 且 map 不复现；再 `advance()` 能取到
`STILL_RUNNING`。结论：明确回退为「旧 ADV 节点继续取指」（非留地图、非卡死）。

## 7. 右图 3 个小人脸 `CHARA` 核对

* `sub_411E80`（pC 13885-14051；docs/141 §2.1 已核对）：对 `v7` = 该行非零 CHAR 数 >0 的事件行，取
  `BLOCKn` 的 `1004+100*v7+row` 坐标串；每个非零槽：`v==4 → "0_0"`，否则 `"{slot+1}_{v}"`；在
  `Map.tbl [CHARA]` 查名 → `OpenGObj(game+12, game+12前缀 + this+20前缀 + name, 1)` → 成功才
  `CGMan::Move(obj,x,y,1)`。**没有别的图源、没有表情叠加层、没有 SetScale/SetEffect 缩放**；
  `MINIFACE`（102×120）是 `0x411480` 的另一个对象路径（FACE_WIN 里一张），不是小人脸。
* 真 `Map.tbl (TEX32)` `[CHARA]` 19 条：`0_0=pmchr0_0.t32` + 18 个 `N_M=pmchrN_M.t32`。
  实测逐张 `find_file` + T32 头：**存在 16 张，全部 `32×32`、`T32 `、prio=512、pos=(0,0)`**；
  缺失 3 张：`pmchr1_1.t32`、`pmchr1_0.t32`、`pmchr1_2.t32`（表里 `1_1/1_2/1_3` 指向它们）。
  原版 `OpenGObj` 对这些返回 0 → `sub_411E80` 失败返回不画（不是缩放/小头像替代）。
* 用户对比图 `_tmp/impl-map-mode-m4/user_shot_map_grid.png`（1471×696）：右侧原版窗口客户端约 x=665..1437
  → 宽 **772px**；若逻辑 640×480 → 显示比例 **1.206×**，32×1.206≈**38.6px**（加 1px 边框/重采样≈40–42px）；
  左侧我方窗口约 x=18..656 → 宽 **638px ≈ 1.0×** → 原生 **32px**。视觉差来自窗口缩放（原版截图是放大后的窗口），
  不是图源尺寸。左图状态是 C 区/2 日 12:00（无人物），右图是 D 区/40 日 22:30（3 个活跃 CHAR），
  故左图无人脸也是数据状态不同，不是漏画。
* 测试 `real_map_m5_chara_images_are_native_32x32_from_chara_table_only`：读真 `Map.tbl`，`chara.len()==19`，
  存在 16 张逐张解码 `(w,h)==(32,32)` 且 magic `T32 `，缺失名单恰为 `pmchr1_0/1_1/1_2.t32`；真实场景
  Armed 后所有 `MapRole::Character` 精灵 `(w,h)==(32,32)`。

## 8. 改动文件 / 函数 / 行号（写文档时工作区；并行代理会让 `adv/mod.rs` 继续漂移）

| 文件 | 函数/项 | 行号 |
|---|---|---|
| `apps/desktop/src/modes/map/table.rs` | `MapButton` flags 文档 + 常量判据 `rect_hit_by_flag`/`is_disabled_by_flag`/`is_hidden_by_flag`/`is_sfx_muted_by_flag`/`plays_click_on_mouse_down`/`keeps_normal_when_disabled`/`target_block_hi16`/`rect_hit_sprite` | 138-211 |
| 同上 | `MapButton::visible_sprites(focused, disabled, empty_row)`（`&0x10`/`&2`/`&8`/隐藏/空槽覆盖；3 参） | 232-… |
| `apps/desktop/src/modes/map/mod.rs` | `MapButtonState` / `MapSound` / `MAP_BGM_FADE_MS` | 138-181 |
| 同上 | `MapScene` 新字段 `manager/pointer/sounds/esc_latched/skip_transitions/bgm_playing/bgm_fade_wait_ms` | 245-… |
| 同上 | getters `manager_state`/`esc_latched`/`skip_transitions`/`set_skip_transitions`/`set_bgm_playing`/`bgm_fade_pending`/`drain_sounds`/`is_ready`/`fade_duration_ms`/`configured_fade_ms`/`fade_alpha` | 625-685 |
| 同上 | `tick_ms`（4417 Dispatch 等待 / Armed 4416 + poll / FadeIn 1→2 / skip 1ms） | 724-770 |
| 同上 | `poll_manager` / `poll_hover_from_pointer` / `button_sfx_muted` / `button_plays_click_on_down` / `keyboard_hover_sound` | 772-850 |
| 同上 | `dispatch_pending`（换块 manager=Idle）/ `begin_fade_out`（4417 条件） | 860-900 |
| 同上 | `is_enabled`（隐藏位）/ `handle_tab`（manager==Armed + hover 音）/ `is_enabled` 相关 | 945-985 |
| 同上 | `hit_button`（&1 矩形前缀 + PtCanClick 近似） | 1027-1085 |
| 同上 | `handle`（Esc Cancel 锁存优先 / Pressed PointerMove / Click down+up+poll / Confirm / 方向键盘 hover 音） | 1096-1178 |
| 同上 | `pointer_move`（记录位置/ Armed|Pressed 轮询）/ `pointer_down`（0x4023F0）/ `pointer_up`（0x4024B0） | 1181-1255 |
| 同上 | `switch_block` / `apply_block`（manager=Idle / 清 bgm 等待） | 1257-1290 |
| 同上 | `sprites` 调用 `visible_sprites(focused, disabled, empty_row)` | 1320-1365 |
| 同上 | `decode_map_surface` 改 `Tbm16Layout::Rgb565`（按 lead 协调请求，跟随 docs/154） | 1660-1670 |
| 同上 | M5 测试 ×10 + `button_center` 助手 | 2770-3234 |
| 同上 | M4 旧测试按原版更正（manager Ready、`tick_ms(0)`、淡入期不按 Cancel） | 2606-2657 |
| `apps/desktop/src/modes/adv/mod.rs` | `start_map`：`Ok(mut m)` + `m.set_skip_transitions(...)` | 3755-3800（3776） |
| 同上 | `play_map_sounds` 关联函数（队列 → `SysSfx::play_hover/play_confirm`） | 3809-3826 |
| 同上 | map tick 分支：同步 skip_transitions + tick 后消费声音 | 4153-4168 |
| 同上 | map handle 分支：结果前消费声音 | 4545-4554 |
| 同上 | 新测试 `exit_1_real_assets_missing_tbi_logs_and_falls_back_without_sticking` | 23062-23090 |
| 同上 | 新测试 `map_hover_and_confirm_drive_syss_sfx_hover_and_confirm_channels` | 23093-23145 |
| `apps/desktop/src/modes/map/mod.rs` 文档头 | 更新 M5 实现 / 仍未做 / Rgb565 | 28-45 |
| `apps/desktop/src/modes/map/mod.rs` 测试 | `real_map_m4_pmbase...`：旧默认显式 `with_tbm16(A1R5G5B5)`、`decode_map_surface`=Rgb565、`red==11_466` | 2530-2600 |
| `audio/*` | **未改**（复用 `SysSfx`） | — |

（`decode_map_surface` 按协调信息：`fmt-image` 默认已改 `Rgb565`（R5G6B5，原版 D3DFMT_R5G6B5），
地图仍显式指定；旧 `A1R5G5B5` bug 对照改为显式 `DecodeOptions::with_tbm16(A1R5G5B5)`；PMBASE 红像素
Rgb565/Rgb555 同为 11466，已加精确断言。）

## 9. 测试与变异

### 9.1 新增/更新测试

* `modes::map::tests::real_map_m5_button_flags_scan_and_target_block_hi16`（真 Map.tbl）
* `modes::map::tests::map_button_m5_visible_sprites_and_flag_predicates_match_show_slot`（合成 flags）
* `modes::map::tests::real_map_m5_pressed_state_follows_mouse_drag_cancel_and_system_sounds`（真场景）
* `modes::map::tests::real_map_m5_flags_0x40_and_0x80_sound_only`
* `modes::map::tests::real_map_m5_keyboard_nav_and_confirm_system_sounds`
* `modes::map::tests::real_map_m5_esc_latch_during_fade_in_is_consumed_on_first_armed_frame`
* `modes::map::tests::real_map_m5_4417_waits_for_event_bgm_fade_but_not_block_switch`
* `modes::map::tests::real_map_m5_skip_transitions_uses_one_ms_fade_and_bgm_wait`
* `modes::map::tests::real_map_m5_flag_1_rect_prefix_wins_over_pt_can_click_approximation`
* `modes::map::tests::real_map_m5_chara_images_are_native_32x32_from_chara_table_only`
* `modes::adv::map_mode_tests::exit_1_real_assets_missing_tbi_logs_and_falls_back_without_sticking`
* `modes::adv::map_mode_tests::map_hover_and_confirm_drive_syss_sfx_hover_and_confirm_channels`
* 更新旧测试：`real_map_m4_fade_phase_timeline_alpha_and_input_gate`（按原版 manager 2→3 多一拍；
  移走淡入期 Cancel 旧断言，由 M5 Esc 锁存专测替代）；`real_map_m4_pmbase...`（Rgb565/显式 A1R5G5B5）。
* 既有旧断言未删（除上述 M4 Cancel 旧断言按原版更正并在测试注释/本文说明）。

### 9.2 变异（改坏 → 目标测试红 → 还原字节哈希一致）

1. `map/mod.rs` 的 `if self.esc_latched {` → `if false && self.esc_latched {`：
   `cargo test ... real_map_m5_esc_latch_during_fade_in_is_consumed_on_first_armed_frame`
   → **FAILED**（`assertion left==right`，expected `Menu` got `None`），exit 101；还原后 SHA256 相同。
2. `button_sfx_muted` 的 `.is_none_or(|b| b.is_sfx_muted_by_flag())` → `.is_none_or(|_b| false)`：
   `cargo test ... real_map_m5_flags_0x40_and_0x80_sound_only` → **FAILED**，exit 101；还原后 SHA256 相同。
   还原后 `apps/desktop/src/modes/map/mod.rs` SHA256 =
   `d82209f0c3b13d7979712a010576e2fb038acb48778288f7b38958c7f78fe22e`（本轮两次变异后一致）。

### 9.3 本轮实际命令与结果

* `cargo check -p desktop --bin desktop`：通过（并行代理改动过程中曾短暂受 `param_win/sprites_for_eyecatch` 等
  非本轮文件影响，已由各自代理恢复）。
* `cargo test -p desktop --bin desktop modes::map::tests -- --test-threads=1`：**22 passed / 0 failed**
  （M5 新增 10 + 旧 12）。
* `cargo test -p desktop --bin desktop map_mode_tests -- --test-threads=1`：**9 passed / 0 failed**。
* `cargo test -p desktop --bin desktop`（全量）：见 §11 最终结果（首跑 1460 passed / 1 failed / 8 ignored，
  唯一失败是并行代理 `modes::adv::rat_layer::tests::real_rats_follow_resource_header_priority_and_ties_keep_array_order`
  的 `poscr04.rat priority=-1` 排序；该测试随后单跑已 ok，系并行代理修 `rat_layer` 过程中间态，最终复跑见 §11）。
* `cargo test -p desktop --test behavior_evidence`：**21 passed / 0 failed**（99.75s）。
* `cargo test -p desktop --test input_audit`：**11 passed / 0 failed**。

## 10. 输入扫描行号（供主程台账；`behavior_evidence` / `input_audit` 均已全绿，无需新增登记）

当前生产段（`mod tests` 之前）`InputEvent::*` 命中（`_tmp/impl-map-m5-flags-sfx/scan_hits.txt`，脚本按
`behavior_evidence::scan_input_sites` 的剥 `//` 注释 + `mod tests` 截断复刻；`adv/mod.rs` 被并行代理继续
编辑，行号以其最终提交为准）：

* `apps/desktop/src/modes/map/mod.rs`（production 1..1714）：**本轮新增/移动后的行号**
  * `1103 Cancel`（`handle` 的 Esc 锁存入口，新语义）
  * `1118 PointerMove`（Pressed 仍放行的 `matches!` 判定）
  * `1127 PointerMove`、`1128 PointerLeave`、`1134 Click`、`1144 Confirm`、`1160 Cancel`（unreachable 分支，已在门槛处处理）、
    `1163 Down|Right`、`1168 Up|Left`、`1173 Tab`、`1174 BackTab`
  * （旧 M4 的 map 生产命中行号已因新增字段/函数整体后移；没有引入新的 `InputEvent` 变体名。）
* `apps/desktop/src/modes/adv/mod.rs`：仅整体行号漂移（map 分支 4484 → 4545 附近；`play_map_sounds`
  插入使后续 +~27 行；并行代理另有改动），完整命中清单见 `_tmp/impl-map-m5-flags-sfx/scan_hits.txt`。
  本轮未新增 ADV 生产 `InputEvent::` 分支。

## 11. 最终全量测试 / `git status -s`

* `cargo test -p desktop --bin desktop`（最终复跑，并行代理的 `rat_layer` 中间态已修复）：**1461 passed / 0 failed / 8 ignored**（60.67s）。相对基线 1438 passed 的增量 = 本轮 map M5 新增 10 + adv M5 新增 2 + 并行代理新增测试。
* `cargo test -p desktop --test behavior_evidence`（文档写完后的最终复跑）：**21 passed / 0 failed**（87.51s）。
* `cargo test -p desktop --test input_audit`（最终复跑）：**11 passed / 0 failed**。

本轮写域三个文件的 `git diff --stat`（`map/mod.rs`、`map/table.rs` 为本轮独占；`adv/mod.rs` 的 146 行里
含并行代理早先的 `tex_cache::decode_image` 替换 hunk，本轮只加 map 分支/新测试约 100 行）：
```
 apps/desktop/src/modes/adv/mod.rs   | 146 +++++-
 apps/desktop/src/modes/map/mod.rs   | 989 +++++++++++++++++++++++++++++++++---
 apps/desktop/src/modes/map/table.rs |  88 +++-
 3 files changed, 1113 insertions(+), 110 deletions(-)
```

`git status -s`（写文档时的工作区快照；含所有并行代理改动，`docs/153` 为本轮新增；`_tmp/` 未跟踪不出现在默认输出；未 commit/add/checkout/stash）：
```
 M apps/desktop/src/modes/adv/bg.rs
 M apps/desktop/src/modes/adv/eyecatch_scene.rs
 M apps/desktop/src/modes/adv/face.rs
 M apps/desktop/src/modes/adv/menu.rs
 M apps/desktop/src/modes/adv/mod.rs
 M apps/desktop/src/modes/adv/param_win.rs
 M apps/desktop/src/modes/adv/place.rs
 M apps/desktop/src/modes/adv/portrait.rs
 M apps/desktop/src/modes/adv/rat_layer.rs
 M apps/desktop/src/modes/adv/ui_buttons.rs
 M apps/desktop/src/modes/map/mod.rs
 M apps/desktop/src/modes/map/table.rs
 M apps/desktop/src/modes/title/state.rs
 M apps/desktop/src/tex_cache.rs
 M crates/fmt-image/Cargo.toml
 M crates/fmt-image/src/header.rs
 M crates/fmt-image/src/lib.rs
 M crates/fmt-image/src/pixels.rs
 M crates/fmt-image/src/tests.rs
 M crates/fmt-image/tests/real_data.rs
 M crates/rt-rat-scene/src/lib.rs
 M crates/rt-rat-scene/src/plan.rs
 M crates/rt-rat-scene/src/plan_tests.rs
 M crates/rt-rat-scene/src/table.rs
 M crates/rt-rat-scene/tests/real_data.rs
 M "docs/129-eyecatch\346\214\211\351\222\256\347\234\237\346\234\272\344\270\215\345\217\257\350\247\201-\346\240\271\345\233\240\344\270\216\344\277\256\345\244\215.md"
?? "docs/152-rat\345\255\220\345\257\271\350\261\241\346\214\211\350\264\264\345\233\276\345\244\264priority\346\216\222\345\272\217-\345\205\261\344\272\253\345\261\202\344\277\256\346\255\243.md"
?? "docs/153-\350\210\260\345\206\205\346\270\270\350\265\260map\346\250\241\345\274\217M5-\346\214\211\351\222\256flags\346\214\211\344\270\213\346\200\201\351\237\263\346\225\210\344\270\216Esc\351\224\201\345\255\230.md"
?? "docs/155-fmt-image-TBM16\345\270\203\345\261\200\345\205\250\345\261\200\344\277\256\346\255\243.md"
```
