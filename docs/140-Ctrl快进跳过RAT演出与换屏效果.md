# 140 — Ctrl 快进与 RAT 演出 / 换屏条纹效果（`.rat` 时间轴 ×10 + 原版 Ctrl 全量核对）

- 基线：`HEAD = 6bf7670`，工作树里另有并行任务（docs/138/139、map 表等）的改动，**未提交、未 push、未 checkout/stash/add**。
- 铁律遵守：**没有启动任何游戏进程**（`GA_chs.exe` / `GA_chs_window.exe` / `desktop.exe` 一次都没跑）；只做了无头单元测试。
- 取证来源：`reverse/ida_pseudo/GA_chs_window.c`、`reverse/ida_asm/GA_chs_window.exe.asm`、
  `reverse/ida_pseudo/Iks2DGrp.c`（渲染/图元 DLL）、`tools/probe_rat.py`、`docs/125`、`docs/128`、`docs/84`。
- 上一轮：`docs/128`（快进跳过动画，快进时 `\RatShow` 的 `.rat` 不 ×10 的结论）。

> 一句话结论：**机器码里 ADV 的 `\RatShow`/`\RatClear` 的 `.rat` 时间轴根本没有 Ctrl 分支**
> （`sub_423550` 状态 18 → default → `UpdateObjects(dt*1000)`；`CGRatObj::Update` 不轮询键盘）。
> 原版按住 Ctrl 真正能「瞬间通过」的只有 `sub_427AA0` 那条 1 ms 钳制（`\gFade` / `\SceneChg(1|2)` / 窗口淡入淡出），
> 这一条我方 `Effects` 已经在 `docs/128` 之后有了（`set_time_scale_clamp`）。
> 玩家指出的「换屏条纹 / 壁纸切换」实际是 `pvscr00..03.rat` 纯特效（`pveff00.t32` 竖条横扫），
> 由 `\RatShow(槽,1,80)` 等触发 —— 它的播放**不走 `Effects`**，所以 Ctrl 下仍按真实毫秒播。
> 本轮按玩家验收要求（「原版能跳过、要随快进加速」），**取原版其它 CGMan 导演的同一约定给 ADV 的 `.rat` 补上 ×10**；
> 这是**明确的、有意的时间轴偏差**（有机器码反证，见 §一.5），不是「从机器码抄来的」，文档如实标注。

---

## 一、原版机器码：Ctrl 到底动了什么

### 1.1 ADV 状态 5（对白页）里的 Ctrl —— 只翻页，不碰时间

`sub_424970`（`GA_chs_window.c:28237` 起；`docs/100`/`docs/128` 已有）代码 5 分支（伪 C 28456 附近）：

```asm
0x424CF1  push 0x11
0x424CF4  call [GetAsyncKeyState]      ; Ctrl
0x424CFA  test ah, ah
0x424CFD  je   0x424D1A
0x424D01  mov  ecx, ebp
0x424D03  call 0x4266c0                ; 只删「自动播页」计时器（adv+9696/9700）
0x424D08  push 0
0x424D0B  mov  ecx, ebp
0x424D0D  call 0x424f40                ; 完成当前页/翻页的子状态机
0x424D12  xor  eax, eax
0x424D14  ... ret
```

`sub_4266C0` 只释放一个定时器事件；`sub_424F40(this, 0)` 只推进 `adv+308` 的页面子状态
（2→3 时 `sub_4266C0` 藏字、3→4、之后 `sub_424970` case 4 → `sub_423FD0` 回状态 1）。
**没有 `dt*10`，没有 `SetEffect`，没有 RAT 槽/`anim_flag`/`ceiling` 的任何访问。**

### 1.2 `.rat` 在 ADV 里的阻塞与释放（状态 18）

- `\RatShow` `sub_429F20`（伪 C 32002 附近；`docs/125` §二.1 已逐行摘过）：
  `arg1 != 0` → `sub_423FF0(this, 18)`（`0x429F4F push 0x12`）+ `anim_flag(adv+0xF264)=1` + `ceiling=1`；
  `arg1 == 0` → 只清 `anim_flag`/`ceiling`。然后 `OpenGObj("ADV_RAT[n]")`。
- `\RatClear` `sub_42A140`（伪 C 32079）：`counter=2`；`arg1 != 0` → 状态 18、`anim_flag=1`、`ceiling=3`；
  两支都 `CGMan::SetEffect(cman, gobj, 2, 0, 0, 0)`。
- `SetEffect(2)` 对 RAT GObj 就是 `sub_620947B0`（DLL 伪 C 18719，`a2 == 2` 分支）：
  `this[31] = this[31] & 0xFFFFFFE4 | 0x10`（清 bit0/1/3、置 bit4）、`this[40] = this[38]`（播放头设回 `fade_in`）、
  `this[42]=0`、`this[36]=0`。⇒ **淡出段从 `fade_in` 播到 `fade_out`**，不是硬切。
- `CGRatObj::Update` `sub_62094A10`（DLL 伪 C 18881 起）：毫秒累加器 + 双播放头；
  淡入到 `fade_in`（`this[38]`）置 bit2→bit3 并发 `PostMessageA(hWnd, 0x4845, gobj的id, 0)`（伪 C 19065），
  淡出到 `fade_out`（`this[39]`）在 `this[40]==this[39]` 时再发一次并 `Show(0)`（伪 C 19095-19098）。
- exe 的 `0x4845`(=18501) 处理 `sub_423850` → `sub_42A250`（伪 C 32140）：
  **按 GObj 指针找槽** → `counter++`（无条件）→ 若 `anim_flag && ceiling <= counter` → `sub_423FD0`、`ceiling=0`、`anim_flag=0`；
  `counter == 3` 清 RAT 号。
- `sub_423FD0`（`0x423FD0-0x423FEB`，28 B，本轮重看的 asm）：

```asm
0x423FD0  mov  edx, [ecx + 0x1c]      ; ADV+0x1c = 根对象 X（见 §1.3）
0x423FD3  mov  eax, 1
0x423FD8  mov  [ecx + 0x130], eax     ; 状态 ← 1
0x423FDE  mov  [edx + 0x10], eax      ; ★ X+0x10 = 1 → 开「取指闸门」
0x423FE1  mov  dword [ecx + 0x15c], 0
0x423FEB  ret
```

`sub_423FF0(this, a2)`（`0x423FF0-0x424007`）：`[ecx+0x130]=a2`；`ecx=[ecx+0x1c]`；`[ecx+0x10]=0`（关闸门）。

### 1.3 状态 18 期间：脚本**停止取指**，对象按**真实 dt** 推进（无 Ctrl）

`sub_42B930(X, a2)`（`0x42B930-0x42B963`，51 B，逐行 asm）：

```asm
0x42B930  push esi
0x42B931  mov  esi, ecx              ; esi = X（ADV 根对象）
0x42B933  cmp  dword [esi + 0x10], 1 ; ★ 取指闸门
0x42B937  jne  0x42b94f              ; 闸门 != 1 ⇒ 不取指
0x42B939  lea  ecx, [esi + 0x14]     ; reader
0x42B93C  call 0x421d00              ; 取指（读下一行 / 跑 \Wait 等）
0x42B941  cmp  eax, -1
0x42B944  jne  0x42b94f
0x42B946  mov  eax, 0xF0000000
0x42B94B  pop  esi / ret 4
0x42B94F  mov  eax, [esp + 8]        ; a2（主循环给的帧秒）
0x42B953  lea  ecx, [esi + 0x3538]   ; ★ sub_423550 的 this = X+0x3538
0x42B959  push eax
0x42B95A  call 0x423550
0x42B960  ret  4
```

- `*(ADV+0x1c)` 就是根对象 X：`sub_422560(this=ADV, a2, a3, a4)`（伪 C 26605）开头
  `*(this+32)=a2; *(this+28)=a4; *(this+24)=a3;`（0x422560 的调用方 `sub_42B730` 传 `a4 = X`）。
  ⇒ `sub_423FD0/FF0` 写的 `[*(ADV+0x1c)+0x10]` = `X+0x10`，**正是 `sub_42B930` 测的那个闸门**。
- 状态 18 时闸门 = 0（`\RatShow(_,1,_)`/`\RatClear(_,1)` 的 `sub_423FF0(this,18)` 关的），
  所以每帧只走 `call 0x423550(a2)`。
- `sub_423550`（`0x423550`，伪 C 27212）：`mov eax,[adv+0x130]; dec eax; cmp eax,0xf; ja default`
  ⇒ **只有状态 1..16 进跳表；18 = default**。default 段 = `CGMan::UpdateObjects(cman, (int)(a2*1000.0))`
  然后返回——**a2 就是主循环的真实帧秒，没有 ×10，也没有任何 Ctrl 读取**。

### 1.4 DLL 侧 RAT 更新：读不到键盘

`CGRatObj::Update` `sub_62094A10` 只从形参取 delta（`v4 = a2`，毫秒；由 `CGMan::UpdateObjects` 分发），
全程没有 `GetAsyncKeyState`/`GetKeyState`/`GetTickCount` 分支决定速度。
DLL 里唯一的键盘 API 是 `GetKeyState(16)`（Shift）@ 伪 C 18042 的另一个类。  
exe 里 `GetAsyncKeyState(17)` 共 **13 处**：行 8041、9644、11270、14377、15130、16319、24639、26206、28391、30409、30480、30654。

| 站点 | 函数 / 语义 | 与 RAT 有关？ |
|---|---|---|
| 24639 | `sub_41F5E0` `\Wait`：Ctrl → 返回 2（状态 0、继续取指，不写 deadline `adv+0x2848/2852`） | 否（`docs/128` 已接） |
| 26206 | `sub_421D00` 取指前检查 `\Wait` deadline：Ctrl → 清 deadline 继续 | 否 |
| 28391 | `sub_424970` 状态 5：Ctrl → `sub_4266C0` + `sub_424F40(0)`，只翻页（§1.1） | 否 |
| 30480 | `sub_427AA0(this, ms)`：**Ctrl → 返回 1 ms**（另 `config+8 == 0` 也 1 ms） | 否（只给 `SetEffect`/计时用） |
| 30409 | `sub_427660` case 15/99（`\Exit`）：Ctrl → 调 `sub_403490/sub_4034B0` 停/关一条 SE，不是动画 | 否 |
| 30654 | `sub_427B70`（case 14 SelStart）—— 未细读 | 未判定 |
| 8041 | `sub_40AAA0`（type 15 `appendix` 导演）：`v3=dt*1000; if Ctrl v3*=10; UpdateObjects(v3)` | 否（appendix） |
| 9644 / 11270 / 14377 / 15130 / 16319 | 章节卡 / eyecatch / 菜单 / 参数窗 / 存读档 各自导演（`docs/128` §1.1 表：×10 或 `SetEffect(2)`） | 否（不是 ADV `.rat`） |

**`sub_427AA0` 的 Ctrl→1 ms 是本轮确认的「原版 Ctrl 跳过画面效果」的唯一正统机制**；
它的调用者：`sub_424010`（0x42401x，SceneChg 淡出 600 ms）、`sub_424070`（淡入 600 ms）、
`sub_427660` case 5/6（`gFade(0/1)`，`20*5*arg` / `100*arg`）、case 15/99（`\Exit` 600 ms）、
`sub_427000`（窗口对象 `SetEffect` 的时长）等。⇒ **`\gFade`、`\SceneChg(1|2)`、`\Exit(5)` 的淡变在 Ctrl 下变 1 ms。
ADV 的 `.rat` 不在这张表里。**

### 1.5 上一轮 `docs/128` 哪里不完整 / 本轮补了什么

`docs/128` §1.2 的机器码结论（ADV `\RatShow` 不 ×10）**核对无误，本轮不改口**。不完整之处：

1. **没有把「玩家说的换屏」落到具体资源**。本轮用 `tools/probe_rat.py` 实测四个 `pvscr`：

   | 文件 | fps/frame | fade_in / fade_out | 对象 | 关键帧位置（pt） |
   |---|---|---|---|---|
   | `pvscr00.rat` | 60 / 50 | **25 / 50** | 1 个 `pveff00.t32` 960×128，`stretch=(100,400)`（竖条拉满全高） | t0 (640,0) → t24 (-160,0) → t26 (-160,0) → t50 (-970,0)：**从右往左扫** |
   | `pvscr01.rat` | 60 / 50 | 25 / 50 | 同上 | t0 (-970,0) → t24 (-160,0) → … → t50 (640,0)：**从左往右扫** |
   | `pvscr02.rat` | 60 / 50 | **11 / 23** | 同上 | t0 640 → t10 -160 → t12 -160 → t22 -970（快版） |
   | `pvscr03.rat` | 60 / 50 | 11 / 23 | 同上 | t0 -970 → t10 -160 → t12 -160 → t22 640（快版） |

   `ADV_RAT` 表里键 80 = `pvscr00.rat`（脚本里用了 **207 次**），81/82/83 = `pvscr01/02/03`。
   真实脚本（`_tmp/fix-backlog-hover-jump/real_36B2FF23.latin1.scn` 等）里的典型序列：

   ```text
   \gCut(0)
   \RatShow(0,1,80)            ; pvscr00.rat = 竖条横扫（换屏/换壁纸的观感）
   \SceneChg(3,300,0,0,0,0,0)  ; type 3 = 瞬切（没有淡变）
   \Face(000,0,0,0)
   \Wait(0.3)
   \RatClear(0,1)              ; SetEffect(2) 淡出（从 fade_in 播到 fade_out）
   \SceneChg(1,8,0,0,0,0,0)    ; type 1 = 600 ms 黑场淡出+淡入（这一条 Ctrl 本来就会钳成 1 ms）
   \gCut(1)
   ```

   ⇒ 玩家说的「从左边到右边变黑 / 从右边到左边变亮的换屏效果」**就是 `\RatShow(_,1,80..83)` 的 `.pvscr` 条纹**，
   不是 `\SceneChg(1|2)` 的黑场淡变（后者早在 `docs/128` 就由 `Effects::set_time_scale_clamp` 钳成 1 ms，
   本轮重跑 `ctrl_skip_still_swaps_the_background_after_the_fade_out` 仍绿）。**`\SceneChg(3,…)` 是瞬切，本来就没有可加速的时长。**
2. **`docs/128` 只写了「不加 ×10」，没有给出「玩家会看到什么」的闭环**：因为状态 18 的阻塞我方没建模
   （`docs/125` §二.4 的既有近似），按住 Ctrl 时我方会**提前**发 `\RatClear`：淡入只播了几帧就被
   `SetEffect(2)` 把播放头拉回 `fade_in=25`，再按**真实时间**走完 25→50 的淡出（约 0.42 s）——
   画面上的观感就是「条纹还在慢慢扫，没有随快进加速」。这正是本轮要处理的症状。
3. `docs/128` 的「不 ×10」只对「照抄机器码」成立；玩家验收要求「必须加速」。本轮按**其它 CGMan 导演的 ×10 约定**
   （菜单 `0x4127F0`、eyecatch `0x40DFF0`、appendix `0x40AAA0` 都是 `UpdateObjects(dt*10)`；`CGRatObj` 单次最多 3 tick）
   给 ADV 的 `.rat` 时间轴接上 `skip_held`。

### 1.6 本轮仍未解决的原版行为（如实登记）

- **状态 18 的「脚本停住直到 `.rat` 到点」依然没有建模**：`RatLayer::tick` 的到点返回值只打日志
  （原版 `sub_42A250` → `sub_423FD0` → 状态 1 / 开闸门 → 下一帧继续取指）。要实现需把
  「`anim_flag != 0` 期间 `advance()` / `tick` 的 Ctrl 推进都停住，到点后再推」接进 `AdvScene`，
  范围大于本轮（且会改动既有测试口径），留给后续。
- `\RatClear(_,1)` 的淡出段仍是**真的播**（只是 ×10 加速），不是瞬切。原版 `SetEffect(2)` 也是从 `fade_in` 播到 `fade_out`。
- `sub_427B70`（SelStart，Ctrl @ 30654）与 `sub_427AA0` 的另外几个调用者（伪 C 29639/29883/30013/31109/31160）本轮未细读；
  它们与 ADV `.rat` 无关（不在 423550/429F20/42A140 的调用链上），不影响本改动。
- 未做真机截图/窗口运行验证（铁律禁止启动游戏进程；本轮全部为无头单测）。
- **`.rat` ×10 倍率不是从 ADV `.rat` 的机器码推出来的**（机器码相反）：它是按玩家验收要求做的移植取舍，
  口径取「同类导演的 ×10」。若以后要求严格照抄机器码，只需把 `RatLayer::frame_ms` 的 `skip_held` 分支去掉
  （见 §三 变异 M2，测试会明确变红）。

---

## 二、改动（文件 / 函数 / 行号）

| 文件 | 位置 | 改动 |
|---|---|---|
| `apps/desktop/src/modes/adv/rat_layer.rs` | `impl RatLayer`，行 **1872** `SKIP_SPEEDUP: u32 = 10`；行 **1877-1883** `pub(crate) fn frame_ms(delta_ms: u32, skip_held: bool) -> u32` | 按住 Ctrl 时把喂给 `.rat` 时间轴的毫秒 ×10（`saturating_mul`）；不按 Ctrl 原样返回。文档写明依据是菜单/eyecatch 的同类 ×10 约定，并明示 ADV `.rat` 机器码无 Ctrl。 |
| 同上 | 测试模块，行 **3167-3231** `ctrl_skip_speeds_up_rat_timeline_x10` | 新测试（真 `pvscr00.rat`，无 GPU）。见 §三。 |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvScene::tick()`，行 **4143** | `let ms = rat_layer::RatLayer::frame_ms((dt * 1000.0).max(0.0) as u32, self.skip_held);` 替换原来的 `let ms = (dt*1000.0) as u32;`；上方注释（行 4133-4142）说明机器码反证与取舍。`self.rat_layer.tick(ms)` 不变。 |
| 同上 | 测试模块，行 **11830-11846** `adv_tick_feeds_skip_held_into_the_rat_timeline` | 源码护栏：`tick()` 里必须出现 `RatLayer::frame_ms(…, self.skip_held)`。字面量拆两段 `concat()`，避免 `include_str!("mod.rs")` 自匹配导致变异假绿。 |
| `docs/140-…md` | 本文件 | 新增。 |

**没有改** `effects.rs`（`\gFade`/`\SceneChg(1|2)`/`\Exit(5)` 的 1 ms 钳制在 `docs/128` 已在位，本轮只重跑其测试）、
没有改 `adv_driver.rs`、`rat_layer.rs` 的时间轴/到点判定、`eyecatch_scene.rs`、`menu.rs`、章节卡。

行为：按住 Ctrl 时 `.rat` 的 `Update` 收 `dt*1000*10`；`CGRatObj` 单次最多 3 tick（`MAX_TICKS_PER_UPDATE`），
所以实际是**每帧 3 tick**（正常 60 fps 下 1 tick/帧）。对 `pvscr00`（fade_in 25 / fade_out 50）：
淡入 25 tick 由约 25 帧 → **10 帧**（首帧 bit0 force-1ms 不推进 + 9 帧×3 tick）；淡出同理 10 帧。
播放头仍然走到 `fade_in=25` 再冻结（不是硬切），淡出仍从 `fade_in` 走到 `fade_out` 后 `Show(0)`。

---

## 三、测试与变异（全部实际跑过）

命令（在 `D:\ga_remake`；未杀任何 `desktop*` 进程 —— 只跑自己的 cargo）：

```text
cargo test -p desktop --bin desktop ctrl_skip_speeds_up_rat_timeline_x10
   → test modes::adv::rat_layer::tests::ctrl_skip_speeds_up_rat_timeline_x10 ... ok  (1 passed)
cargo test -p desktop --bin desktop adv_tick_feeds_skip_held_into_the_rat_timeline
   → test modes::adv::scene_order_latch_tests::adv_tick_feeds_skip_held_into_the_rat_timeline ... ok  (1 passed)
cargo test -p desktop --bin desktop
   → test result: ok. 1378 passed; 0 failed; 7 ignored  (43.17s；基线 1369 → 并行任务 +7、本任务 +2)
cargo test -p desktop --test behavior_evidence
   → test result: ok. 21 passed; 0 failed; 0 ignored  (28.21s)
```

新测试 `ctrl_skip_speeds_up_rat_timeline_x10` 断言（全部落在真数据上）：
1. `frame_ms(17,false)==17`、`frame_ms(17,true)==170`、`frame_ms(u32::MAX,true)==u32::MAX`（饱和乘不溢出）；
2. 同一 `pvscr00.rat` 两份 `RatScene`，17 ms/帧：
   - 正常：第 **25** 帧到 `fade_in`（`is_frozen()`），播放头 25；
   - Ctrl：第 **10** 帧到 `fade_in`，播放头同样 25（不是被跳过/硬切到 fade_out）；
3. `start_fade_out()`（`\RatClear(_,1)` 的 `SetEffect(2)`）后：
   - 正常：第 **25** 帧 `is_hidden()`；
   - Ctrl：第 **10** 帧 `is_hidden()`。

### 变异（都做了「改坏 → 实跑变红 → 还原 → 复跑绿」）

| 变异 | 改法 | 结果 | 还原后 |
|---|---|---|---|
| **M1**（生产调用点） | `mod.rs` `tick()` 行 4143 改回 `let ms = (dt * 1000.0).max(0.0) as u32;`（不传 `skip_held`） | `adv_tick_feeds_skip_held_into_the_rat_timeline ... FAILED`（panicked at mod.rs:11840） | 已还原；复跑 ok |
| M1′（假绿修正） | 最初源码护栏把整行写成一个字面量 → `src.contains(字面量)` 命中**测试自己**，M1 下仍 ok（假绿） | 发现后改为两段 `concat()` 再 `contains(call.as_str())`；**重做 M1 再跑 → 确实 FAILED** | 同上 |
| **M2**（倍率本体） | `rat_layer.rs` `frame_ms` 改成 `if skip_held && false { … } else { delta_ms }` | `ctrl_skip_speeds_up_rat_timeline_x10 ... FAILED`（`left: 17, right: 170`） | 已还原；复跑 ok |

---

## 四、`git status -s`（本轮收尾时；工作树与其他并行任务共享）

```text
 M apps/desktop/src/adv_driver.rs                  ← 其他并行任务（docs/138）
 M apps/desktop/src/modes/adv/mod.rs               ← 本任务（行 4143 / 11830-11846）+ 其他任务
 M apps/desktop/src/modes/adv/progress.rs          ← 其他任务（docs/138）
 M apps/desktop/src/modes/adv/rat_layer.rs         ← 本任务（行 1872-1883 / 3167-3231）
 M apps/desktop/src/modes/map/table.rs             ← 其他任务
 M apps/desktop/src/modes/title/state.rs           ← 其他任务（docs/139）
 M apps/desktop/src/modes/title/tests.rs           ← 其他任务（docs/139）
 M crates/fmt-save/src/gap0.rs                     ← 其他任务（docs/138）
 M docs/112… / docs/114… / docs/116…               ← 其他任务（只在文末追加）
?? docs/138-…  ?? docs/139-…                       ← 其他任务
?? docs/140-Ctrl快进跳过RAT演出与换屏效果.md        ← 本任务（新增）
```

本任务只动了 `apps/desktop/src/modes/adv/mod.rs`、`apps/desktop/src/modes/adv/rat_layer.rs`，并新增本文件。
未 commit / push / checkout / stash / add。

---

## 五、未做 / 未验证（如实）

1. **状态 18 的脚本阻塞未建模**（§1.6）。所以按住 Ctrl 时我方仍可能比原版更早到达 `\RatClear`
   （条纹淡入还没播完就被拉进淡出）；本轮只保证 `.rat` 时间轴本身 ×10。
2. `\RatClear(_,1)` 的淡出仍是播放（加速后约 10 帧），不是瞬间清除；原版也不是瞬清。
3. **`.rat` ×10 无 ADV 机器码依据**（§1.5-3）：是玩家验收要求下的有意偏差，文档与代码注释均已标注。
4. 未在真实窗口/GPU 上跑过、未截图对照（铁律：不启动游戏进程）。
5. 全量 `cargo test -p desktop --bin desktop` 在本轮收尾时绿（1378 passed / 0 failed / 7 ignored）；
   最终串行全量由 lead 复跑。
6. `cargo test -p desktop --test behavior_evidence`：**21 passed; 0 failed; 0 ignored**（与基线相同）。
