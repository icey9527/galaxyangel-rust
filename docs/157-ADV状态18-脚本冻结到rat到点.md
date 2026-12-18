# 157 — ADV 状态 18：脚本冻结到 `.rat` 到点（`X+0x10` 取指闸门 + `anim_flag/ceiling/counter`）

- 基线：`HEAD = 299d914`（干净）。工作树里同时有 map BGM / 读档 payload / title 转场 / GPU 上传缓存等并行任务的改动，本文只列本任务动到的范围。
- 铁律：**没有启动任何游戏进程**（`GA_chs.exe` / `desktop*.exe` 一次都没跑）；没有 commit / push / checkout / stash / add。
- 证据来源：`reverse/ida_pseudo/GA_chs_window.c`（下称 exe 伪 C）、`reverse/ida_pseudo/Iks2DGrp.c`（下称 DLL 伪 C）、`tools/disasm.py`（逐条核 `sub_423FF0 / sub_42B930 / sub_423550`）、`tools/probe_rat.py`、`docs/125`、`docs/128`、`docs/140`。
- 任务板：`p20-state18-freeze`（tree `tree-847974de4435f352`）。
- 上一轮：`docs/140`（Ctrl 快进把 ADV `.rat` 时间轴 ×10，有意偏离机器码；其 §五.1 明确登记「状态 18 的脚本阻塞未建模」）。

> 一句话结论：原版 `\RatShow(槽,1,id)` / `\RatClear(槽,1)` 先 `sub_423FF0(this,18)` 把 **取指闸门 `X+0x10` 关掉**，
> 由 `.rat` 自己走到 `fade_in`（Show）/ `fade_out`（Clear）时发 `PostMessage(0x4845)` → `sub_42A250`：
> `counter++`（**每条消息一次，不是每帧一次**）→ `anim_flag && ceiling <= counter` → `sub_423FD0` 开闸门（`X+0x10 ← 1`）才继续取指。
> 我方旧实现只把 `rat_blocking()=rat_layer.waiting()` 用在 `adv_state()`/Backlog 门禁上，**从不在 `advance()` 冻结**；
> 且 `RatLayer::tick` 把 `counter++` 做成每帧一次，导致 `\RatShow(ceiling=1)` 第一帧就「到点」、`\RatClear(ceiling=3)` 淡出刚起步就「到点」。
> 本轮两处都按机器码改了，并保留 docs/140 的 Ctrl ×10（冻结随播放头更快到点而解除）。

---

## 一、原版机器码：谁关闸门、谁开闸门、什么时候开

### 1.1 `\RatShow(槽, 标志, RAT号)` —— `sub_429F20`（exe 伪 C 32002 起）

```c
if ( *(_DWORD *)(this + 536) ) {                 // 参数 1 != 0
    sub_423FF0((_DWORD *)this, 18);              // ★ adv+0x130 = 18；[X+0x10] = 0（关取指闸门）
    *(_BYTE *)(this + 62052) = 1;                // anim_flag (adv+0xF264) = 1
    *(_DWORD *)(16*v4 + this + 61804) = 1;       // 该槽 ceiling (+0xF16C) = 1
} else {                                         // 参数 1 == 0
    *(_BYTE *)(this + 62052) = 0;                // anim_flag = 0
    *(_DWORD *)(16*v2 + this + 61804) = 0;       // ceiling = 0；不调 sub_423FF0
}
...
*(_BYTE *)(16 * (slot + 3863) + this) = 0;       // 该槽 counter (+0xF170) = 0（两支都做）
... CGMan::OpenGObj(...)                          // 开 .rat
if (gobj != NULL) return 0;                      // 成功：handler 返回 0
if (ceiling != 0) { sub_423FD0(this); ceiling = 0; }  // 打开失败：开闸门放行、清 ceiling
                                                 // ★ 机器码在这条失败分支没清 0xF264（anim_flag）；docs/125 登记本移植的等价分支一并清（见 §五）
```

### 1.2 `\RatClear(槽, 淡出)` —— `sub_42A140`（exe 伪 C 32079 起）

```c
if ( *(_DWORD *)(this + 536) ) {                 // 淡出 != 0
    sub_423FF0((_DWORD *)this, 18);              // ★ 状态 18、关 X+0x10
    *(_BYTE *)(this + 62052) = 1;                // anim_flag = 1
    *(_BYTE *)(16*(slot+3863) + this) = 2;       // counter = 2
    *(_DWORD *)(16*slot + this + 61804) = 3;     // ceiling = 3
} else {
    *(_BYTE *)(16*(slot+3863) + this) = 2;       // counter = 2（两支都做）
    *(_DWORD *)(16*slot + this + 61804) = 0;     // ceiling = 0；不写 0xF264、不调 sub_423FF0
}
CGMan::SetEffect(cm, gobj, 2, 0, 0, 0);          // 两支都调：SetEffect(2) = 进入淡出段
```

`SetEffect(2)`（DLL `sub_620947B0` e==2 分支，docs/140 §1.2）：清 bit0/1/3、置 bit4，把
effect 播放头 `+0xA0` 设回 `fade_in`（`+0x98`）→ 所以 **Clear 的等待终点是 `fade_out`（`+0x9C`）**。

### 1.3 `\RatWait(槽, N)` —— `sub_42A1E0`（exe 伪 C 32113 起）

```c
ceiling = (N != 0) ? 3 : 1;
v3 = -(N != counter);  LOBYTE(v3) = v3 & 0xFE;  result = v3 + 3;  // 恒为 3 或 0x101，非 0
if ( result ) { *(_BYTE *)(this + 62052) = 0; } // anim_flag = 0（恒走这支）
else { ... sub_423FF0(this, 18); anim_flag = 1; } // 死代码，永不执行
```

⇒ **`\RatWait` 自身不写状态、不关闸门**，只设 ceiling 并清 `anim_flag`；它是 docs/125 已更正过的
「不是 sleep」。阻塞只来自它前面那条 `\RatShow(_,1,_)` / `\RatClear(_,1)`。
（语料 46 处 `\RatWait` 都紧跟 `\RatShow`，见 §五 未做的残余疑点。）

### 1.4 取指闸门 `X+0x10`

`sub_423FF0(this, a2)`（`0x423FF0..0x424007`，本轮用 `tools/disasm.py 0x423FF0 -n 8` 复核）：

```asm
00423FF0  mov eax, [esp+4]
00423FF4  mov dword ptr [ecx+0x130], eax   ; adv+0x130 = a2（18）
00423FFA  mov ecx, dword ptr [ecx+0x1c]    ; X
00423FFD  mov dword ptr [ecx+0x10], 0      ; ★ 关闸门
```

`sub_42B930(X, dt)`（`0x42B930..0x42B963`，51 B）：

```asm
0042B933  cmp dword ptr [esi+0x10], 1      ; ★ 取指闸门
0042B937  jne 0x42b94f                     ; != 1 ⇒ 不取指，直接落到 UpdateObjects
0042B939  lea ecx, [esi+0x14]
0042B93C  call 0x421d00                    ; 取指循环
...
0042B94F  mov eax, [esp+8]
0042B953  lea ecx, [esi+0x3538]
0042B959  push eax
0042B95A  call 0x423550                    ; 状态机/对象时间轴
```

`sub_423550(this=ADV, a2=dt)`（exe 伪 C 27212 起）：`switch (*(this + 304))`（= `adv+0x130`）的
`default:` 分支只做 `CGMan::UpdateObjects(*(CGMan**)(this+36), (__int64)(a2*1000.0))` ——
**状态 18 没有任何 Ctrl 缩放**，也不会调到状态 5 的 `sub_424970`（那个才轮询 Ctrl 只翻页，docs/140 §1.1）。

`sub_423FD0`（`0x423FD0..0x423FEB`）：

```asm
00423FD0  mov edx, dword ptr [ecx+0x1c]
00423FD3  mov eax, 1
00423FD8  mov dword ptr [ecx+0x130], eax   ; 状态 ← 1
00423FDE  mov dword ptr [edx+0x10], eax    ; ★ 开闸门 X+0x10 ← 1
00423FE1  mov dword ptr [ecx+0x15c], 0
00423FEB  ret
```

### 1.5 到点通知：`0x4845` 只在 `fade_in` / `fade_out` 各发一次

DLL 伪 C `CGRatObj::Update`（`sub_62094A10`，18881 起）里全函数只有两处 `PostMessageA(hWnd, 0x4845, id, 0)`：

| 行 | 时机 |
|---|---|
| `:19065` | 淡入段播放头 `+0xA0` 到达 `fade_in (+0x98)` → bit2（REACHED_REST）→ 同一次 Update 的 `if (v35 & 4)`：`bit2 → bit3(FROZEN)` + `PostMessageA(hWnd, 0x4845, id, 0)` |
| `:19097` | 淡出段播放头 `+0xA0 == fade_out (+0x9C)`：`PostMessageA(hWnd, 0x4845, id, 0)` + `Show(0)`（虚表 +24，`vtable[6]`） |

（`:19065` 由 `sub_62094EB0(this)` 之类只改全局标志位；`:19097` 返回 0 后对象 `Show(0)` 不再进渲染树。）

ADV 窗口收到 `0x4845`（18501）→ `sub_423850` → **`sub_42A250(this, GObj*)`**（exe 伪 C 32140 起，唯一调用点 `:27394`）：

```c
for ( i = this + 61800; *i != a2; i += 4 ) if (++v3 >= 16) return 0;  // 按 GObj 指针找槽
v6 = (u8*)(16*(v3+3863) + this);
v7 = (*v6) + 1;  *v6 = v7;                    // ★ counter++ —— 无条件（每条消息一次）
if ( anim_flag /* 0xF264 */ ) {
    if ( ceiling <= v7 ) {
        sub_423FD0(this);                     // 状态 ← 1、X+0x10 ← 1（开闸门）
        ceiling = 0;
        anim_flag = 0;
    }
}
if ( counter == 3 ) rat_id /* +0xF164 */ = 0; // 跳表只有 case 3 非空
... 更新按钮显隐（sub_42A360(0x10) → 灰显状态）
```

### 1.6 推出的完整时序表

| 脚本指令（参数 1） | 进入时（状态 / anim_flag / ceiling / counter / 播放头） | 解冻条件（第几条 0x4845） | 解冻后的可观察结果 |
|---|---|---|---|
| `\RatShow(槽, 1, id)` | 18 / 1 / 该槽=1 / 该槽=0；播放头 0→fade_in | 第 1 条：到 `fade_in` → counter 0→1 ≥ 1 | 清 ceiling=0、anim_flag=0、开闸门；**对象留在屏上**（冻结在 fade_in）；`counter==3` 未到，不清 RAT 号 |
| `\RatShow(槽, 0, id)` | 不改状态 / 0 / 该槽=0 / 该槽=0 | 不冻结 | 对象照常从 0 淡入到 fade_in；每次消息仍 counter++、`anim_flag==0` 时只做 `counter==3` 清号 |
| `\RatClear(槽, 1)` | 18 / 1 / 该槽=3 / 该槽=2；`SetEffect(2)` 把播放头设回 fade_in→朝 fade_out | 第 1 条：到 `fade_out` → counter 2→3 ≥ 3 | 清 ceiling=0、anim_flag=0、开闸门；**同一拍 `Show(0)`**；`counter==3` 清 RAT 号（`0x42A2D7`） |
| `\RatClear(槽, 0)` | 不改状态 / **不动** anim_flag / 该槽=0 / 该槽=2；同样淡出 | 无（不关闸门；若全局 anim_flag 正被别的阻塞槽置 1，则它自己的 0x4845 因 ceiling=0 会让 `0<=counter` 成立而放行 —— 原版全局标志语义） | 到 fade_out 的 0x4845：counter 2→3 清 RAT 号 + `Show(0)` |
| `\RatWait(槽, N)` | 不改状态 / **anim_flag=0** / 该槽 = N?3:1 / 不动 | 不冻结；它反而清全局标志 | 见 §五 疑点 |

**Ctrl（按住）在状态 18 下**：`sub_42B930` 的闸门 `jne` 使 `sub_421D00` 不被调用；`sub_423550` 状态 18
落 `default` → `UpdateObjects(dt*1000)` 原样（不乘 10）；Ctrl 翻页入口 `sub_424970` 只挂在状态 5 的 case。
⇒ 原版按住 Ctrl 时 `.rat` 照真实毫秒走、脚本仍冻结到它的 `fade_in`/`fade_out` 才继续。

---

## 二、我方旧近似哪里不对

### 2.1 `docs/125` 的 `rat_blocking()=rat_layer.waiting()` 只用在 Backlog 门禁

- `modes/adv/mod.rs` 的 `rat_blocking()` = `rat_layer.waiting()` = `anim_flag != 0`；唯一消费点 `adv_state()`：
  `if self.transition_in_progress() || self.rat_blocking() { return 3; }` ⇒ 只让 Backlog 在动画期间打不开。
- `AdvScene::advance()` **完全没有**取指闸门；`driver.advance()` 取到 `\RatShow`/`\RatClear` 后入队并**继续**取后面的
  `\SceneChg` / `\Face` / `\Wait` / 下一块 `@1(...)`，直到遇到文本块/帧成本/过渡才返回。所以「状态 18」在我方只是 Backlog 的一个判据近似。
- `tick()` 里 `rat_layer.tick(ms)` 的返回值只用来 `println!("  .rat 动画到点（原版此处会解除脚本挂起…）")`；
  源码注释明写「这是一个已知差异：原版 …停住、等 .rat 动画到点才继续；我们是照常等玩家回车」。

### 2.2 `RatLayer::tick` 的 `counter++` 是「每帧一次」——与 `0x4845` 消息驱动不符

旧 `tick(delta_ms)` 对每个 `scene.is_some()` 的槽**每帧** `counter = counter.wrapping_add(1)`，再判
`anim_flag && ceiling <= counter`。而原版 `sub_42A250` 只在 `.rat` 发 `0x4845` 时被调用（每条消息一次），
一个 `RatScene` 一生最多两条（fade_in、fade_out）。量化的差异（`pvscr00.rat`：fps 60 / fade_in=25 / fade_out=50）：

| 指令 | 旧实现「到点」时刻 | 原版 / 现在的「到点」时刻 |
|---|---|---|
| `\RatShow(0,1,80)` | 落地后**第 1 帧**（counter 0→1 ≥ ceiling 1） | 落地后第 **26** 帧（首帧强制 1 ms + 25 tick 到 fade_in，发出 0x4845） |
| `\RatClear(0,1)` | 落地后**第 1 帧**（counter 2→3 ≥ ceiling 3；淡出才刚开始） | 落地后第 **26** 帧（播放头 25→50 到 fade_out，Show(0) 同拍发 0x4845） |

（帧 = 16 ms；`RatScene::advance` 的毫秒累加器/首帧 `FORCE_ONE_TICK` 本来就已逐行对齐机器码，只是 counter 没接上它。）

### 2.3 旧测试里钉住旧近似的地方（已按原版更正）

- `rat_layer.rs::tests::clear_with_fade_plays_fade_segment_then_hides`：原断言 `clear(2,true)` 后**下一个**
  `tick(16)` 就返回 `true` 且 `scene` 仍在；改为循环推进到 `fade_out`（第 17 帧）才放行，并断言放行同拍 `Show(0)`→场景进 gc。
- `rat_layer.rs::tests::clear_without_fade_still_starts_fade_out`：同上（counter 到第 17 帧才 2→3）。
- `rat_layer.rs::tests::rat_show_ceiling_reached_keeps_scene`：原断言第一个 `tick(16)` 就 `true`；
  改为第 13 帧（pbs01_21: fade_in=12）才 `true`，且到点那一刻 `effect_tick()==12`、仍冻结、不隐藏。
- `rat_layer.rs::tests::counter_advances_unconditionally_even_when_global_flag_is_eaten`：原用「下一帧」；
  改为真 `phscr12.rat`（fade_in=9）第 10 帧两条消息同帧到达：槽 0 吃全局标志，槽 1 的 counter 照常 2→3 清 RAT 号。
- `mod.rs::transition_binding_tests` 三条（`backlog_opens_after_…`、`rat_clear_fade_blocks_…`、`transition_still_blocks_…`）：
  原来 `scene.tick(0.016)` 一帧就期待 `waiting()==false`；改为循环到真实 `fade_in`（合成 rat fade_in=20 → 第 21 帧）/
  `fade_out`（合成 fade_in=20..fade_out=40 → 第 21 帧）。
- `mod.rs::busy_tests::every_time_driven_state_forces_busy`：时间驱动清单 13 → **14**（新增 `driver.rat_held()` 项）。
- `adv_driver.rs::frame_cost_tests::frame_cost_codes_match_the_machine_code_table`：原来拿**阻塞形式** `\RatShow(0,1,2)` 钉
  「返回 FrameCost(22)」，以及参数个数不足的 `\RatWait(0)` / `\RatClear(0)`（解析失败落回帧成本）。改为合法且**非阻塞**的形式
  `\RatShow(0,0,2)` / `\RatWait(0,1)` / `\RatClear(0,0)` 仍钉 22/24/23；新增
  `blocking_rat_show_and_clear_report_rathold` 专钉阻塞形式返回 `Advance::RatHold`（`side_effects` 仍 1、重复 `advance()` 幂等、`release_rat_hold()` 后才取 `@1`）。
- `adv_driver.rs::tests::exit_2_reaches_w101_chapter_in_real_data`（原 `Ok(_) => {}`）与 `resume_tests::advance_to_page`
  （原只跳过 `FrameCost`）：真实脚本里含阻塞性 `\RatShow`/`\RatClear`，这个 headless 循环若不认 `RatHold` 会一直卡在冻结上；
  各加一支 `Advance::RatHold => { d.release_rat_hold(); }`（到点即放行，与 run_chain 等一致）。

> 这些旧断言并非「不冻结」的直接断言（当时还没有冻结），而是钉住了「counter 每帧 +1」这个错误的到点时刻。特此注明。

---

## 三、实现（文件 / 函数 / 行号，行号以最终工作树为准）

> 工作树里有并行任务同时改 `adv/mod.rs`、`adv_driver.rs`、`rat_layer.rs`（map BGM、读档、GPU 缓存等）；
> 以下行号是 2026-12-18 收尾时用 `Select-String` 取的，别的代理再改可能平移。

### 3.1 `apps/desktop/src/adv_driver.rs`

| 位置 | 改动 |
|---|---|
| `enum Advance`（`RatHold` @ **:378**） | 新增变体 `Advance::RatHold`（文档：机器码链、为何当场停取指、与 `Movie` 同形、表现层收到后什么都不改）。 |
| `struct AdvDriver`（`:1618`） | 新字段 `rat_hold: bool`（= 原版 `X+0x10 != 1`，状态 18 的取指闸门）；`new` 里 `false`（`:1793`）。 |
| `AdvDriver::rat_held()` @ **:2467** | 只读：报告闸门是否关着。 |
| `AdvDriver::release_rat_hold()` @ **:2475** | 开闸门（`sub_423FD0` 的等价物；幂等）。 |
| `AdvDriver::advance()` @ **:2570**，闸门 @ **:2589** | 在 `deferred` / `restored_page_pending` 之后加：`if self.rat_hold { return Ok(Advance::RatHold); }` —— 置位期间**不再消费任何指令**（真正的不取指，重复调幂等）。 |
| `AdvDriver::advance_inner()` 的 `Action::Other` 分支 @ **:3637–3649** | 解析出 `RatCommand` 后：`let closes_gate = cmd.blocks_fetch();` push；若 `closes_gate` → `self.side_effects += 1; self.rat_hold = true; return Ok(Advance::RatHold);`（本条已执行完/已入队/已计数，**后面的指令一条都不取**；在 `frame_cost_of` 的 FrameCost 判定之前返回）。 |
| 复位点 | `start` / `start_first` / `start_at_line`（`:1899/:1910/:1925`）、`rewind_to`（`:2332`）、`reset_adv_node_state`（`:4096`）里 `self.rat_hold = false;`（新场景/回跳/新 ADV 节点不继承旧闸门）。 |
| 单测 helper 穷举 match | `collect_chain`（`:4658`）、`new_game_chain_crosses_multiple_scripts` 循环（`:4839`）、`run_chain`（`:8271`）、`exit_2_reaches_w101_chapter_in_real_data`（`:5383`）、`advance_to_page` helper（`:9487` 起）：headless 无 `.rat` 时间轴 ⇒ `release_rat_hold()`（到点即放行）。`frame_cost_tests` 的表与新增 `blocking_rat_show_and_clear_report_rathold`（`:6668`）见 §2.3。 |

### 3.2 `apps/desktop/src/modes/adv/rat_layer.rs`

| 位置 | 改动 |
|---|---|
| `Command::blocks_fetch()` @ **:474** | `RatShow{animate}` → `*animate`；`RatClear{fade}` → `*fade`；`RatWait` → `false`。 |
| `RatScene::advance()` @ **:1272** | 返回类型 `()` → **`u8`**：本次 `Update` 发出的 `0x4845` 条数（`0`，或到 `fade_in` 冻结那一拍 `1`，或到 `fade_out` → `hidden=true` 那一拍 `1`）。其余逻辑逐字未动；所有旧调用方忽略返回值即可。 |
| `RatLayer::tick()` @ **:1953** | 改为：对每个在屏槽先 `let messages = scene.advance(delta_ms);`，然后 `for _ in 0..messages { counter = counter.wrapping_add(1); /* 无条件 */ if anim_flag != 0 && ceiling <= counter { ceiling=0; anim_flag=0; advanced=true; } if counter==3 { rat_id=0; } }`；最后 `hidden → 进 gc`。返回值语义不变（`true` = 本帧有槽到点/放行一次），但现在只在真正的 `0x4845` 到点时出现。 |
| `RatLayer::rat_id(slot)` @ **:1532** | 测试/诊断用访问器（原版 `+0xF164`）。 |
| `#[cfg(test)] RatLayer::apply_without_gpu_for_test()` @ **:2270** | 单测专用的 `apply()` 替身：`\RatShow` 走**同一个** `begin_show` / `same_rat` 复用分支 / 失败放行，加载走真 `prepare`（ADV_RAT 查表 + 真 `.rat` 解析）后构造成 `scene_without_gpu`（贴图表/句柄空，只跳过 GPU 上传）；`RatClear`/`RatWait` 直接调生产的 `clear`/`wait`。生产路径不变。 |
| 文档注释 | 模块表 `+12 counter`、`Slot.counter`、`RatLayer::tick`、`RatScene::advance` 的说明按 `0x4845` 消息驱动更新；旧「每帧一次」明确标注为 docs/125 时代的近似并给出机器码证据。 |
| 旧测试更正 | 见 §2.3（5 个 rat_layer 测试 + 3 个 mod.rs 测试）。 |

### 3.3 `apps/desktop/src/modes/adv/mod.rs`

| 位置 | 改动 |
|---|---|
| `AdvScene::advance()` @ **:7179**，闸门 @ **:7215** | 在 `state_ended` 返回之后：`if self.driver.rat_held() { return; }` —— 闸门关着时不调 `driver.advance()`（`X+0x10 != 1` 的等价物）。所有 `advance()` 入口（tick 的 Ctrl/auto/帧成本/过渡、`advance_from_input`、释放分支…）都经它。 |
| `AdvScene::apply_advance()` @ **:7230**，`RatHold` 早退 @ **:7285** | `FrameCost` 分支之后新增：`if let adv_driver::Advance::RatHold = adv { return; }` —— 不重开页、不动 `lines`/打字机/`auto_left_ms`（与 `FrameCost` 同一类只报告事实的变体；也满足 `advance_variant_coverage_tests` 的逐变体覆盖）。 |
| `AdvScene::tick()` 的 rat 块 @ **:4354–4390** | `let ms = RatLayer::frame_ms(dt_ms, self.skip_held);` 不变；`rat_layer.tick(ms)`（**:4376**）的 `true` 日志改为「→ sub_423FD0：状态 18 → 1、开取指闸门」。之后新增**解除闸门**（**:4382–4388**）：`if self.driver.rat_held() && self.driver.state().rat_commands.is_empty() && !self.rat_layer.waiting() { self.driver.release_rat_hold(); self.advance(); }`。 |
| `AdvScene::busy()` @ **:7046**，新增项 @ **:7129** | 大 OR 里加 `|| self.driver.rat_held()` —— 冻结期间保活帧循环；覆盖「阻塞命令已入队、`build_sprites` 还没落地、`active_slots()` 仍为空」的那一帧，也覆盖加载失败前的一帧。 |
| `busy_tests` | 时间驱动状态清单 13 → 14（新增 `driver.rat_held()` 项）+ 计数断言 14。 |
| 旧测试更正 | 见 §2.3：`transition_binding_tests` 三条的 tick 次数。 |
| 新增 `mod adv_state18_rat_freeze_tests` @ **:24232** | 见 §四。 |

`apply_pending_rat_commands` / `build_sprites` 的落地路径**没改**：`\Rat*` 指令仍由驱动排队 →
`build_sprites` 开头 `apply_pending_rat_commands(renderer)` 调 `RatLayer::apply` 执行（要 `Renderer` 上传贴图）。
冻结解除的第三个条件 `driver.state().rat_commands.is_empty()` 就是保证「命令还没落地」时不误放行。

### 3.4 写作用域外的最小改动（lead 已同意）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/sweep.rs` @ **:322–328** | `match driver.advance()` 增 `Ok(Advance::RatHold) => { driver.release_rat_hold(); }`（headless sweep 无 `.rat` 时间轴 ⇒ 到点即放行；否则所有含阻塞 rat 的脚本会永久停在第一条上、被误报 Looped）。 |
| `apps/desktop/src/modes/debug/advrun.rs` @ **:201–203 / :408 / :427** | `kind_of` / `detail_of` 增 `Advance::RatHold` 两支；主循环拿到 `RatHold` 后 `driver.release_rat_hold()`（同上，headless）。 |

---

## 四、测试 / 变异

### 4.1 新增 `adv_state18_rat_freeze_tests`（4 条，真 `ADV_RAT` 表 + 真 `pvscr00.rat`，无 GPU 贴图上传）

`pvscr00.rat`（`tools/probe_rat.py`）：`fps=60 frame=50 fade_in=25 fade_out=50 priority=4352`，1 个对象 `pveff00.t32`。
夹具：`eyecatch_scene_tests::make_scene_with_assets(src, assets)`（真 `Assets`）→ `scene.rat_layer = RatLayer::with_assets(...)`；
驱动排队的 `\Rat*` 用 `apply_queued_rat_commands_without_gpu`（drain → `apply_without_gpu_for_test`）落地。
脚本台词用 ASCII `L1/L2/L3`（驱动把 `.scn` 文本按 GBK 解码，UTF-8 中文字面量在测试里会胡；不是被测逻辑）。

| 测试（`mod.rs` 行号） | 钉住的判据 |
|---|---|
| `rat_show_blocks_fetch_until_real_pvscr00_reaches_fade_in` @ **:24293** | 脚本 `@1(L1)` → `\RatShow(0,1,80)` → `@1(L2)`。① 一次 `advance()` 后 `driver.rat_held()==true`、`lines==["L1"]`、`rat_commands.len()==1`；**此时 `active_slots()` 为空而 `busy()==true`**（命令未落地那一帧）② 无 GPU 落地后 `anim_flag=1 / ceiling=1 / counter=0 / waiting()`、槽 0 有真 pvscr00 场景 ③ 帧 1..25：`rat_held` 恒真、`lines` 不变、`pages_shown` 不变、`waiting()`、`counter==0`、`busy()==true`；每帧再显式 `scene.advance()` 也被闸门挡住 ④ 第 26 帧：`lines==["L2"]`、`pages_shown+1`、`!rat_held`、`!waiting`、`ceiling==0`、`counter==1`、槽仍挂着、`busy()==true`。 |
| `ctrl_skip_shortens_the_freeze_but_does_not_bypass_the_gate` @ **:24398** | 同一脚本 + 真 pvscr00；`skip_held=true`（场景与 driver 都置位）→ 前 9 帧 `rat_held`、`lines` 仍 L1、`waiting`、`busy`、`counter==0`；**第 10 帧** `lines==["L2"]`（×10 → fade_in=25 在 1+⌈25/3⌉=10 帧到：首帧强制 1 ms + 9 帧×3 tick）→ `!rat_held`、`counter==1`。正常 26 帧 vs Ctrl 10 帧。 |
| `non_blocking_rat_show_never_freezes_fetch` @ **:24451** | `\RatShow(0,0,80)`：第一次 `advance()` 后 `!rat_held`、`lines==["L1"]`（RatShow 自身的既有帧成本码 22 吃 1 帧，`frame_cost_pending==true`）、`rat_commands.len()==1`；再 `advance()`（不冻结）→ `lines==["L2"]`。落地后 `anim_flag==0 / ceiling==0 / !waiting`、但槽 0 仍在屏淡入；随后 `advance()` 直接取到 `L3`（不必等 fade_in）；再推 40 帧到 fade_in 也不会置 `anim_flag`/`rat_held`。 |
| `rat_clear_fade_blocks_fetch_until_fade_out_then_resumes` @ **:24517** | `\RatShow(0,0,80)` + `\RatClear(0,1)`：① 第一次 `advance()` 只吃掉非阻塞 `\RatShow(0,0,80)`（`FrameCost`，`!rat_held`，入队 1 条）② 第二次 `advance()` 读到 `\RatClear(0,1)` → `rat_held`、`lines` 仍 L1、`rat_commands.len()==2`、`busy()` ③ 两条落地后 `counter==2 / ceiling==3 / anim_flag==1 / waiting()`、`rat_id==80` ④ 前 25 帧冻结（`rat_held`、`lines` 不变、`pages_shown` 不变、`counter==2`、`waiting`、`busy`）⑤ 第 26 帧 `lines==["L2"]`、`pages_shown+1`、`!rat_held`、`!waiting`、`counter==3`、`ceiling==0`、`rat_id==0`、`active_slots` 空（Show(0) 同拍）。 |

（实测帧数：`pvscr00.rat` fade_in=25：正常 26 帧、Ctrl 10 帧；fade_out=50：clear 后 26 帧。全部通过。）

### 4.2 旧测试更正

见 §2.3。除此之外**没有**改任何旧断言（`rat_wait_itself_clears_the_blocking_flag_per_machine_code`、
`ctrl_skip_speeds_up_rat_timeline_x10`、`frame_ms` 等保持原样且通过）。

### 4.3 变异（2 组，均按预期变红，已还原；日志在 `_tmp/impl-adv-state18-rat-freeze/mutation_M1.txt` / `mutation_M2.txt`）

- **变异 M1（去掉取指闸门）**：`Command::blocks_fetch()` 恒 `false`（于是 `advance_inner` 不再置 `rat_hold`、不再返回 `RatHold`）。
  实跑：`adv_state18_rat_freeze_tests` **1 passed / 3 failed** ——
  `rat_show_blocks_fetch_until_real_pvscr00_reaches_fade_in`（`assert!(scene.driver.rat_held())` 在 mod.rs:24290 红）、
  `ctrl_skip_shortens_the_freeze_but_does_not_bypass_the_gate`（:24390 红）、
  `rat_clear_fade_blocks_fetch_until_fade_out_then_resumes`（:24530 红）；`non_blocking_...` 仍绿（它本就不该依赖阻塞）。
  `adv_driver::frame_cost_tests::blocking_rat_show_and_clear_report_rathold` 也红（adv_driver.rs:6672）。
  （只删 `AdvScene::advance()` 的早退或只删 `AdvDriver::advance()` 的早退都不够——两道闸门互为兜底，所以 M1 直接从源头 `blocks_fetch` 下手。）
- **变异 M2（退回每帧 counter++）**：`RatLayer::tick` 里 `let messages = scene.advance(delta_ms);` → 忽略返回值、每位在屏槽每帧 `messages = 1`。
  实跑：`rat_layer::tests` **42 passed / 4 failed / 1 ignored** ——
  `clear_with_fade_plays_fade_segment_then_hides`、`clear_without_fade_still_starts_fade_out`、
  `counter_advances_unconditionally_even_when_global_flag_is_eaten`、`rat_show_ceiling_reached_keeps_scene` 红；
  `adv_state18_rat_freeze_tests` **1 passed / 3 failed**（三条冻结测试红、`non_blocking_...` 绿）；
  `modes::adv::transition_binding_tests` **6 passed / 2 failed**（`backlog_opens_after_...`、`rat_clear_fade_blocks_...` 红；
  第三条 `transition_still_blocks_...` 只测过渡/槽挂屏，不碰 rat 到点时刻，仍绿）。
- 还原后重跑：`adv_state18_rat_freeze_tests` 4 passed、`rat_layer::tests` 46 passed / 1 ignored、`transition_binding_tests` 8 passed、
  `frame_cost_tests` 6 passed；随后全量绿（§4.4）。

### 4.4 实跑结果（工作树，2026-12-18 约 22:40）

| 命令 | 结果 |
|---|---|
| `cargo test -p desktop --bin desktop`（全量，日志 `_tmp/impl-adv-state18-rat-freeze/full_test3.txt`） | **`test result: ok. 1487 passed; 0 failed; 8 ignored; 0 measured; 0 filtered out; finished in 101.32s`**（exit 0）。基线 HEAD `299d914` 是 1461 passed / 8 ignored；增量 = 本任务新增 4 条（`adv_state18_rat_freeze_tests`）+ 1 条（`blocking_rat_show_and_clear_report_rathold`）+ 并行任务新增（map BGM、读档 payload、title、GPU 缓存等）。 |
| `cargo test -p desktop --test behavior_evidence` | **`test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 105.22s`**（与基线 21 一致）。 |
| 定向：`adv_state18_rat_freeze_tests` | 4 passed / 0 failed |
| 定向：`modes::adv::rat_layer::tests` | 46 passed / 0 failed / 1 ignored |
| 定向：`modes::adv::transition_binding_tests` / `modes::adv::busy_tests` / `modes::adv::advance_variant_coverage_tests` | 8 passed / 4 passed / 3 passed |
| 定向：`adv_driver::frame_cost_tests`（含新 `blocking_rat_show_and_clear_report_rathold`） | 6 passed / 0 failed |
| 定向重跑：`adv_driver::resume_tests::real_small_save_starts_at_code_scene_not_first_scene`、`adv_driver::tests::exit_2_reaches_w101_chapter_in_real_data` | 各 1 passed |

过程记录（如实）：第一次全量（22:20 左右）是 `1473 passed; 12 failed`：其中 3 条是 `adv_driver` 的
`frame_cost_codes_match_the_machine_code_table`（拿阻塞 `\RatShow(0,1,2)` 钉 FrameCost）、`exit_2_reaches_w101_chapter_in_real_data`
与 `resume_tests::advance_to_page`（headless 循环没认 `RatHold`）—— 已按 §2.3 更正/补 arm；其余 9 条是并行 title 代理
（docs/159）改动中途的失败，非本任务。另遇到几次并行 `cargo test` 抢同一 test exe 的 `LNK1104`（重试即过）与一次
把测试 exe 拷到 `_tmp` 直跑导致 title 临时目录 `PermissionDenied` 的假红（非本任务、未计入）。最终以 `full_test3.txt` 为准。
另：一次 tests 编译一度被并行代理的 `adv_audio.rs` / `adv_driver.rs`(docs/158) / `progress.rs` 半成品挡着，等它们收尾后恢复；本任务未改那些地方。

---

## 五、未做 / 残余差异（如实）

1. **同一帧内「阻塞指令之后的零状态指令」**：原版 `sub_421D00` 的 `\` 分支是
   `if (v9 || *(this+2820) != 1) return 0; goto LABEL_41;` —— `sub_429F20` 成功返回 0，
   所以按字面它可能还继续吃同帧后面的零状态指令（如瞬切 `\SceneChg(3,…)` / `\Speaker`），
   直到第一条非 0 状态码（`\Face`/`\Wait`/文本块）才停；本移植选择在**阻塞的 `\RatShow`/`\RatClear` 处当场停**
   （与 `\movie` 同形），所以那些同帧后随指令改为**解冻后**才执行（最多差 1 帧的生效时机）。
   副作用：语料里大量 `\RatShow(_,1,_)` 后紧跟 `\RatWait`（`\RatWait` 清 `anim_flag` 且不写状态）；若原版同帧继续执行到
   `\RatWait` 会清掉放行标志却保留状态 18/闸门 0 ⇒ 永不释放，与原版可运行矛盾。本移植「当场停」保证不踩这个坑。
   该矛盾未在真机动态验证（铁律：不启动游戏进程）；`\RatWait` 的真实语义仍以 docs/125 的机器码读法为准。
2. `\RatWait` 的死代码分支（`sub_42A1E0` 的 `else` 永不执行）只是照现有伪 C 读法；未再做逐指令复核。
3. **多槽同帧消息的顺序**：`RatLayer::tick` 按槽号 0..15 处理本帧所有 `0x4845`；原版是窗口消息队列逐条
   调 `sub_42A250`，顺序取决于 PostMessage 到达次序（UpdateObjects 遍历对象树的顺序，未必等于槽号）。
   对「谁吃掉全局 anim_flag」这类边界可能有差异；单槽/单消息场景等价。
4. **Ctrl ×10 仍是 docs/140 的有意偏差**：机器码里状态 18 的 `UpdateObjects(dt*1000)` 不乘 10。
   本轮按任务要求保留 `frame_ms(skip_held)`；区别是**冻结时长**现在也会随 ×10 缩短（`pvscr00` 26 帧 → 10 帧）。
   原版 Ctrl 在状态 18 下既不能翻页也不能缩短 `.rat`；我方冻结期间 Ctrl 不能提前取指（闸门仍在），只是 `.rat` 更快到点。
5. `adv_state()` 仍未独立建模 `adv+0x130`：放行后回到 5 是由 `typing.phase()` 推的（docs/125 既有近似）；本轮不动。
6. 未在真 GPU 窗口 / 真机截图验证（铁律）；无 GPU 测试的 `RatShow` 走 `apply_without_gpu_for_test`（跳过贴图上传），
   生产路径 `apply_pending_rat_commands` / `RatLayer::show` 未改。`build_sprites` 的 `apply_pending_rat_commands`
   在真帧循环里与 `tick` 的先后（`tick` 在 `on_frame`，`sprites` 在 RedrawRequested）依赖现有调度，未做真窗验证。
7. `sweep.rs` / `debug/advrun.rs` 的 headless 兜底是「到点即放行」，不反映真实 `.rat` 时长（这些工具本来就没有时间轴）。
8. 全量测试的数字见 §4.4；工作树有并行任务在改同一批文件，收尾时 `cargo test` 的编译状态受它们影响。
9. **帧成本口径（既有，不变）**：`adv_driver::frame_cost_of` 把 `RatShow/RatClear/RatWait`（`Action::Other`）分别记成状态码
   22/23/24（`docs/94` P1-17 / `frame_cost_tests`）。本任务只让**阻塞形式**在 `frame_cost_of` 判定之前返回 `Advance::RatHold`
   （原版 `sub_429F20` 成功后 `return 0`；且阻塞时本就不该再取后面指令）；**非阻塞** `\RatShow(_,0,_)` / `\RatClear(_,0)` / `\RatWait`
   仍走既有码 22/23/24 吃一帧。这一既有近似的对错不在本任务范围，未改其测试期望（只把表里的 RatShow/RatClear 行换成合法非阻塞参数）。
10. 真资源测试只覆盖了 `pvscr00.rat`（主流程）+ `phscr12.rat`/`pbs01_21.rat`（rat_layer 旧测）；其它 `.rat` 的 `fade_in/fade_out` 数值
   由 `tools/probe_rat.py` 抽查（见上），未逐个 `.rat` 跑新冻结测试（逻辑与具体数值无关，测试次数以 `pvscr00` 为准）。

---

## 六、收尾 `git status -s`（2026-12-18 约 22:42，`HEAD = 299d914` + 并行任务工作树；未 commit/add）

```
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
?? docs/156-…md   ?? docs/157-ADV状态18-脚本冻结到rat到点.md   ?? docs/158-…md   ?? docs/159-…md   ?? docs/160-…md
```

本任务动到：`adv_driver.rs`、`modes/adv/mod.rs`、`modes/adv/rat_layer.rs`、`modes/sweep.rs`、`modes/debug/advrun.rs`、`docs/157-…md`
（以及临时目录 `_tmp/impl-adv-state18-rat-freeze/` 下的测试/变异日志，未纳入版本控制）。
其它文件都是并行代理的（map BGM / 读档 payload / title / GPU 缓存等），**不是本任务改的、也没有回退它们任何一行**。
5 个 `.rs` 文件均验证为纯 LF（CR 计数 0）。无新 `InputEvent::*`。没有启动任何游戏/desktop 窗口进程；没有 commit / push / checkout / stash / add。

## 补充符号：`sub_429F4F`

`rat_layer.rs` 注释所引 `sub_429F4F` 是 `\RatShow`（`sub_429F20` 起）内部一条指令地址：`push 0x12 / call 0x423FF0`（状态 18、关取指闸门），与本节 `sub_423FF0(this,18)` 的证据一致（见 docs/140、docs/125）。
