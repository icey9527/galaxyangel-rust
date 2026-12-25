# 277 — Round123：MU100 / WE100 接默认局的 go/no-go 确认（owner_type、weapon+64 类型字、UN1001 机动表）

> 2026-12-26，子代理 `verify-mu100-gates`，**只读 + 探针，零改码**；目标为 Round123 / goal 第 11 轮。
> 基线：HEAD `8ef4fa3`、开工 `git status --short` 为空；`target\release\desktop.exe` = 2026-12-26 01:53:16、10,906,624 B、SHA-256 前缀 `09D8E3CE`。
> **写入范围**：本文件 + `_tmp/round123_mu100_probe.py` / `.log` + `_tmp/round123_un1001_slots.py`（只读解析产物）。未改代码/测试/脚本/台账，未跑 cargo/游戏，未用 CUA 或任何真实鼠标/键盘自动化。
> 记号：**[源码]** = 本轮直接读 HEAD `8ef4fa3` 的 Rust 源码；**[伪C]** = `reverse/ida_pseudo/GA_chs_window.c`（本轮直接读行）；**[ASM]** = `reverse/ida_asm/GA_chs_window.exe.asm`（本轮直接读）；**[真表]** = 本轮 `_tmp/round123_mu100_probe.py` 只读解析 `D:\ga\Dat` 的 IIDX（`Unit_AW1.idx` / `Wepon1.idx`）或既有 `_tmp/mp0111_dump.txt`；**[未证]** = 无运行时证据。

## 0. 结论（先看这里）

1. **`owner_type`（= `unit+432`，479B50 真正读的字）MU100 = `0x1001`（确定）**，MU101 = `0x1002`。它不是 UN 类型码（那是 `unit+430`），而是 **pilot id 的数字**（`AW_UNIT #102` 的 `"PI1001"` → `0x1001`）。
2. **但 479B50 的这段分支不是“拒绝 0x1001/0x1005”，而是“对 0x1001/0x1005 放行”**——原版汇编的方向是：`目标活着(target+1192<=0)` **或** `owner_type∈{0x1001,0x1005}` **或** `weapon+64==ctx+24` → **才进入开火体**；否则直接 `ret`。**现有 Rust 的 `outer_ok` 三处（`weapon.rs` L1652-1655 / L2159-2162 / L2501-2504）把极性写反了**：对活着目标它要求 `owner_type∉{0x1001,0x1005}`，于是 **MU100（0x1001）会被现有代码恒判 `OuterGate`、零发**；而原版对活着目标是**放行**的。docs/230/245/276 的“外层门拒绝 0x1001/0x1005”是误读；**docs/231 §A 才是对的**（“存活门 `target+1192<=0.0` 或特殊 unit 类型/weapon+64==Q+24”）。
3. **`weapon+64` 四个类型字已由“命名推断”升为“代码+真表”确定**：`0x0100 / 0x0400 / 0x0810 / 0x0821`（`sub_448990` 把 WE 段 `#1` 名字交给 `sub_431CB0`（去前 2 字符 `sscanf "%x"`）写进炮塔块 `+8`，`sub_477E60` 再拷到 `weapon+64/+66`）。都不是 `ctx+24=0x104` → `special_weapon64=false`。
4. **UN1001 的 `MoveSpec` 真值已取全**（`Unit_AW1.idx` `#110..#134`）：正常档 `80..500`、ω `70°→10°`、备用档 `200..300`、ω `50°→25°`、耗油 `10/1000`、`A=100`、`far=4000`、`near=500`。与 UN1002 差别明显（尤其 `A` 只有一半、`near=500`、`ω` 曲线不同）。`un1002_from_world_rows` 只写死了 `MoveSpec::un1002()` 与 `type_1000=true`；**参数化给 UN1001 用完全可行**（`type_1000` 对 UN1001 也成立：`0x1001 & 0xF000 == 0x1000`）。
5. **go/no-go：对“默认开 / 默认可玩里 MU100 真开火”是 NO-GO（两条独立阻塞）；对“默认关的新开关 + 单元级垂直回归”是 CONDITIONAL GO**：
   - **阻塞 A（我们移植的 bug，必修）**：现有 `outer_ok` 极性反了，MU100 现在必然 `OuterGate`。修它是**改代码**，且要改 docs/230 遗留的 4 条“外层门失败”单测（它们钉的是反极性），须 lead 批准。
   - **阻塞 B（时间线，修门也绕不过）**：MU100 初距 `17210.752`，UN1001 的 `A=100`、`s_max=500`。**直线、不转向、不计状态机**的最早入 WE100 射程（`d=2000`）时刻 ≈ **32.92s**；先到 `far=4000`（进 state1）≈ **28.92s**；进 state1 后 Spare 档（≤300）到 `d=2000` ≈ **34.92s**、到 1800 ≈ **35.6s**。而默认 0111 在 **t=29.32s（f=1767）判全歼**（`_tmp/m2_selftest/default.log`）。**MU100 在 MU201 死亡前既进不了射程也拿不到武器交接**，所以“把 MU100 接进默认 0111 就能看到 WE100 开火”不成立。要看到真发弹，需要默认关的独立夹具/更长计时线，或改默认局目标/时间线（后者是产品决策，不是移植）。
   - **顺带更正**：MU100 不是靠 0x1001 自己的状态机（4511F0：4512C0→451300→4515A0→4517A0，docs/196 已证 `4515A0` 静态不可达/无伤害）开火；0x1001 的 `Update` `sub_451290` 末尾**无条件 `return sub_485A90(a2)`** → 基类 Update → `sub_47EAA0` 的“对每个武器 `sub_478690`”循环 → 479090 → 479B50。**docs/196 的“0x1001 无真实开火”结论需要按这条链重新审视**（本轮只到“479B50 对活着目标放行且每帧被驱动”，**没有**运行时 WE100 开火日志，仍属静态结论）。

## 1. 问题 1：`owner_type` 到底是什么

### 1.1 479B50 读的是 `owner+432` 的 word，并把它和 `0x1001/0x1005` 比较

**[伪C]** `GA_chs_window.c` L83649-83655（`sub_479B50` 入口）：

```
v5 = *(this+4);                                     // ctx
v6 = (*(WORD*)(this+64) == *(DWORD*)(*(ctx+12132)+24));   // weapon+64 == ctx+24
if ( *(float*)(a2+1192) <= 0.0
  || (v7 = *(_WORD*)(*(DWORD*)(this+8)+432), v7 == 4097)  // 4097 = 0x1001
  || v7 == 4101                                           // 4101 = 0x1005
  || *(WORD*)(this+64) == *(DWORD*)(*(ctx+12132)+24) )
{ ... 开火体 ... 末尾 L83851 sub_478A80(this, &event) ... }
```

**[ASM]** `GA_chs_window.exe.asm` 0x479B7E..0x479BAF（同一段，方向不会看错）：

```
0x479B7E: fld  dword ptr [ebp+0x4a8]        ; a2+1192
0x479B84: fcomp dword ptr [0x4d41cc]        ; 0.0
0x479B8C: test ah,0x41
0x479B8F: jne  0x479baf                     ; <=0 或 NaN → 开火体
0x479B94: mov  ax, word ptr [eax+0x1b0]     ; owner+432
0x479B9B: cmp  ax,0x1001
0x479B9F: je   0x479baf                     ; ==0x1001 → 开火体
0x479BA1: cmp  ax,0x1005
0x479BA5: je   0x479baf                     ; ==0x1005 → 开火体
0x479BA7: test edi,edi                      ; edi = (weapon+64==ctx+24)
0x479BA9: je   0x47a471                     ; 否则 → 返回（0x47a471 是 pop…ret 0xc 尾声）
0x479BAF: ... 开火体 ...
```

- `target+1192` 是**死亡计时**（docs/268 §2.5：活体 = 0 → `<=0` = 还活着；死亡置 1.0 起累加）。所以 `target+1192<=0` = **目标活着**。
- 语义：**活着 → 谁都能打；目标已死 → 只有 0x1001 / 0x1005 / 特殊武器还进得去**。0x1001/0x1005 是“对死目标也放行”的**豁免**，不是“被拒”的名单。
- 现有 Rust **[源码]** `ProfileFireControl::evaluate_candidate`（`weapon.rs` L2159-2162）写的是
  `outer_ok = target_1192_positive && owner_type != 0x1001 && owner_type != 0x1005 && !special_weapon64`，
  而 `target_1192_positive` 的调用方一律传 `units[target].alive`（`scene.rs` L3703/3840/7600/8630/8924）。即：Rust 的 `true` = 原版 `1192<=0` = 活着。**原版等价式应为**
  `outer_ok = target_1192_positive || owner_type == 0x1001 || owner_type == 0x1005 || special_weapon64`。
  同一反极性还在 `WeaponFireControl::evaluate_candidate`（L1652-1655）与 `We202FireControl::evaluate_candidate`（L2501-2504）。
- 对既有默认行为的影响：默认 0111/0121 的目标始终活着（`target_1192_positive=true`），改正后 `outer_ok` 仍为 true；只有 `owner_type∈{0x1001,0x1005}` 或 `special` 时结果改变（原来误拒，改为放行）。所以**改正不会动 0111 旧基线**，但会把 docs/230 遗留的“外层门失败”单测（`weapon.rs` L3229-3236 一带的 `for (owner_type, special) in [(0x1001,false),(0x1005,false),(0x1000,true)]`）变成反例，需要同步改。

### 1.2 `unit+432` 的真实来源：pilot id，不是 UN 类型码

链路（全部 **[伪C]/[ASM]**，本轮逐行核对）：

1. `sub_44BDD0`（单位记录状态机，L52264 起）第二步（`v18==0`，L52369-52372）：
   `GetStrFromIdx(a2, v14+2, String2, 8)`（`v14=100` → 读 `AW_UNIT #102`），然后
   **`*(_WORD *)v16 = sub_431CB0(String2)`**，其中 `v16 = v13 + 1050` = 记录块 **+4200**（pilot 附加块）。`String2` 即 `"PI1001"`。
   **[ASM]** 0x44C45B..0x44C488 同序：`call [0x4d32ac]`（GetStrFromIdx）→ `call 0x431cb0` → `mov word ptr [ebp], ax`。
2. `sub_431CB0`（L37693-37716）：取串长 `i`（≤6），**丢掉前 2 个字符**，`sscanf(Buffer,"%x",&a1)`。`"PI1001"` → `"1001"` → `0x1001`。同一函数对 `"UN1001"`→`0x1001`、`"WE100"`→`0x100`、`"MU201"`→`0x201`（这就是 docs/174 说它“把 MU201/UN2107 解析成 word”的真相）。
3. `sub_47A6C0`（单位 ctor）L84431-84435：
   `unit+428 = *(WORD*)a4`（MU id）、`unit+430 = *(WORD*)(a4+2)`（UN 类型码）、**`unit+432 = *(WORD*)a5`**（a5 = `a3[1]` = 记录 +4200 = pilot 附加块的首字，即第 1 步写的 pilot 数字）、`unit+434 = *(WORD*)(a4+4)`（`CL02` 之类的 class 串经 `sub_431CB0` 得到的 word）、`unit+436 = *(WORD*)(a4+6)`。
   → **docs/174 §2.5 的“`+432` = `a4+4`（另一 id）”是错的**；`a4+4` 去的是 `+434`（class），`+432` 来自 pilot 块。`a4+2`→`+430` 才是 UN 类型码。
4. 全伪 C 对 `+432` 的写入只有 ctor 的 0 初始化与 L84433 这一处；479B50 读的是 `*(_WORD*)(owner+432)`。

### 1.3 真表 → 每个 AW/EF 的 `owner_type`

`AW_UNIT #100/#102` 等（**[真表]** `_tmp/mp0111_dump.txt`，与 docs/271 L155 互证）→ `sub_431CB0`：

| 单位 | UN 类型码 `unit+430` | pilot（`AW_UNIT #102+20k`） | **`unit+432` = owner_type** | 目标活着时原版 479B50 | 现有 Rust `outer_ok` |
|---|---|---:|---:|---|---|
| **MU100** | UN1001 → `0x1001` | `PI1001` | **`0x1001`** | **放行** | **误拒（OuterGate）** |
| MU101 | UN1002 → `0x1002` | `PI1002` | `0x1002` | 放行 | 放行（现填 0x1000 也放行） |
| MU102 | UN1004 → `0x1004` | `PI1004` | `0x1004` | 放行 | 放行 |
| MU103 | UN1530 → `0x1530` | `PI1000` | `0x1000` | 放行 | 放行 |
| MU104 | UN1520 → `0x1520` | `PI1500` | `0x1500` | 放行 | 放行 |
| MU105 | UN1520 → `0x1520` | `PI1500` | `0x1500` | 放行 | 放行 |
| MU201 | UN2107 → `0x2107` | `PI2001` | `0x2001` | 放行 | 放行（`special_weapon64=false`） |

- 所以 `scene.rs` L3705/3842/8632/8926 的 `owner_type: 0x1000 // UN1002` **不是真值**：MU101 实际是 `0x1002`。数值碰巧都过门，**默认行为不受影响**；但注释与文档应改（否则下一轮 MU103 用 0x1000 又是巧合）。
- **`owner_type=0x1001` 的确定答案**：来自真表 `AW_UNIT #102 = "PI1001"` + `sub_431CB0`（去前 2 字符 `%x`）+ `sub_44BDD0` 写 pilot 块首字 + `sub_47A6C0` 拷到 `unit+432` + 479B50 读 `owner+432`。**整条是静态链，不是运行时打印**；本轮没有跑游戏/没有 CUA。
- **“有没有别的门”**：本轮读了 4847C0（L90579-90602，仅 `weapon+40==0` 才调 479090，无类型门）、479090（L83133-83297 只有 `ctx+452/448` 暂停与 `weapon+384/324/mask/+56`，无 owner 类型门）、478690（目标有效性/索敌，无 owner 类型门）。479B50 内另一处按类型走的是 `(owner+430 & 0xF000)==0x1000`（L83848，只影响事件标志 `v54`，UN1001 与 UN1002 同为 0x1000 类）与 `weapon+64==0x300`（WE100=0x100 不走）。**没有第二道会拒 0x1001 的门。**

### 1.4 0x1001 的 Update 仍然会驱动普通武器链（与 docs/196 的关系）

- **[伪C]** `sub_451290`（0x1001 的 vtable `+4`，L56333-56339）：`(*(this+1800))(dt); if (*(this+1160)) sub_451300(this); return sub_485A90(dt);` —— **无条件调基类 Update**。
- `sub_485A90`（L91626…，L91663）→ `sub_47EAA0(this, dt)`；`sub_47EAA0` L88193-88194：`for k < *(this+1764): sub_478690(*(*(this+1768)+4k), dt, this)` → 479090 → 479B50。
- 即：MU100 每帧被基类 Update 驱动所有武器；479B50 对**活着目标**放行 0x1001。**WE100 走的就是通用链，不需要 4515A0**。docs/196 的“0x1001 不可达开火门/无伤害入口”说的是 4515A0 那条类私有状态机，**不等于普通武器链不开火**；docs/196 的“决定：不实现 0x1001 真实开火/伤害”应据此重审（本轮没有运行时发弹日志，仍是静态结论，标 **[未证-运行]**）。
- 尚未闭合的小项（不影响 go/no-go）：原版同一帧可被 `4847C0`（state1/2 交接）与 `478690`（自动索敌）各驱动一次 479090；MU100 在 state0 里 `478690` 的自动索敌分支是否会自行锁到 MU201，本轮未逐行读（`sub_43B940` 候选表）。

## 2. 问题 2：`weapon+64` 四个类型字（确定）

**[伪C]** `sub_448990`（UN 表 → 单位记录）读槽 0（`v18=0`，`v93=300`）：

- L51381-51390：`GetStrFromIdx(v9, 308, this+8)`（UN 槽 `#308` = `WE100`）→ `OpenSection(Wepon1, "WE100")` → `GetStrFromIdx(v21, 1, String2)`（WE 段 `#1` = `WE100`）→ 比较相等 → **`*(_WORD*)(turret_block+8) = sub_431CB0(String2)`**。
- L51405-51407：再读 `#1` → **`*(_WORD*)(turret_block+10) = sub_431CB0(...)`**（同值，`weapon+66`）。
- `sub_477E60`（武器 ctor）L82554-82555：`*(_WORD*)(this+64) = *(_WORD*)(a4+8); *(WORD*)(this+66) = *(WORD*)(a4+10);`（a4 = 该炮塔块）。

**[真表]** `Wepon1.idx`（`_tmp/round123_mu100_probe.log`）四段 `#1` 均为自身名字：

| WE 段 | `#1` | `sub_431CB0(#1)` = `weapon+64` | `weapon+66` | 与 `ctx+24=0x104` | 与已知值对照 |
|---|---|---:|---:|---|---|
| WE100 | `'WE100'` | **`0x0100`** | `0x0100` | ≠ → `special_weapon64=false` | — |
| WE400 | `'WE400'` | **`0x0400`** | `0x0400` | ≠ | — |
| WE810 | `'WE810'` | **`0x0810`** | `0x0810` | ≠ | — |
| WE821 | `'WE821'` | **`0x0821`** | `0x0821` | ≠ | — |
| WE200（对照） | `'WE200'` | `0x0200` | `0x0200` | ≠ | 与 docs/231/245 已知 0x200 一致 |
| WE670（对照） | `'WE670'` | `0x0670` | `0x0670` | ≠ | 与 docs/245 已知 0x670 一致 |

- 结论：**`WE100_TYPE_CODE=0x0100`、`WE400=0x0400`、`WE810=0x0810`、`WE821=0x0821` 现在有“伪 C 赋值点 + 真表 `#1`”双证**（不再是纯命名推断）；仍不是运行时打印，建议接线时把 `weapon+64` 打到 setup 日志做最终互证。docs/272/273/274/275 §5 的“未证”可改为“静态已证、运行时待打印”。
- 四把武器的 `weapon+64` 都不是 `0x300`（479B50 内唯一按 `+64` 数值的显式分支 L83759/L83778）也不是 `0x104`（`ctx+24`）。

## 3. 问题 3：UN1001 的机动表（`Unit_AW1.idx` `#110..#134`）

**[真表]** `_tmp/round123_mu100_probe.log`（`Unit_AW1.idx` ← gadat002.pak #252，UN1001 200 条 / UN1002 176 条）。字段落点取自 `47A6C0` L84507-84531（**伪C**）与 docs/227 §1。

| key | 落点 | 含义 | **UN1001（MU100）** | UN1002（MU101，对照） |
|---|---|---:|---:|---:|
| `#100` | +536 | max HP | 7000 | 5000 |
| `#102` | +544 | 初始燃料 | 10000 | 10000 |
| `#104` | rec+92 | float（全表 0） | 0 | 0 |
| `#110` | +876 | `s_min_normal` | **80** | 100 |
| `#111` | +880 | ω @ s_min_normal（°） | **70** | 100 |
| `#112` | +884 | `s_max_normal` | **500** | 650 |
| `#113` | +888 | ω @ s_max_normal（°） | **10** | 25 |
| `#114` | +892 | `s_min_spare` | **200** | 250 |
| `#115` | +896 | ω @ s_min_spare（°） | **50** | 70 |
| `#116` | +900 | `s_max_spare` | **300** | 400 |
| `#117` | +904 | ω @ s_max_spare（°） | **25** | 40 |
| `#118` | +928 | 每 1000 距离耗油 `fuel_per_1000` | **10** | 15 |
| `#119` | +924 | 油门/减速度 `A`（`accel`） | **100** | 200 |
| `#120` | +992 | 指令掩码 | `0x0000033f` | `0x0000033f` |
| `#130` | +936 | `far`（0→1 / 2→0） | **4000** | 4000 |
| `#131` | +940 | `near`（1→2） | **500** | 800 |
| `#132` | +944 | 未映射进 `MoveSpec`；语义未证 | **0.60** | 0.95 |
| `#133` | +948 | 同上 | **100** | 100 |
| `#134` | +952 | 同上 | **0.70** | 1.00 |
| `#190` | — | 武器槽数 | 6 | 4 |
| `#20` | — | mox | `ou02A.mox` | `ou03A.mox` |
| 槽0 | `#300..#311` | 炮塔/帧/WE | `ou02_Turret_01`, `#301..304=0,0,0,0`, `#305=OFF`→`weapon+40=0`, `#306=100`→错峰 0.10s, `#308=WE100`, `#309=2`, `muzzle01_1/2` | `ou03_Turret_01`, WE200, 2 管 |

**派生量（`MoveSpec` 未存的 slope/intercept，按 ctor 的 f32 顺序手算，° 制与 rad 制并列）**：

- UN1001 正常档：`ω(s) = 81.428571° − 0.142857°·s`（rad：`1.421191 − 0.0024931·s`）；s=80→70°/s，s=500→10°/s。
- UN1001 备用档：`ω(s) = 100° − 0.25°·s`（rad：`1.745329 − 0.0043633·s`）；s=200→50°/s，s=300→25°/s。
- 对照 UN1002 正常：`113.636° − 0.136364°·s`；备用：`120° − 0.2°·s`。
- `type_1000 = ((unit+430 & 0xF000) == 0x1000)`：UN1001 `0x1001 & 0xF000 = 0x1000` → **true**（与 UN1002 同）。`fuel` 初值 10000（`#102`），`M1Unit.fuel` 默认局 setup 已是 10000。

**能不能参数化给 UN1001 用？能。** `MotionUnitState::un1002_from_world_rows`（`move.rs` L158-181）只写死两处：`MoveSpec::un1002()` 与 `type_1000: true`。所需字段 = `MoveSpec` 现有 12 项（`s_min_normal/omega_normal_at_min_deg/s_max_normal/omega_normal_at_max_deg/s_min_spare/omega_spare_at_min_deg/s_max_spare/omega_spare_at_max_deg/fuel_per_1000/accel/far/near`）+ 两条斜率/截距（由前 8 项现算）。最小改法：加 `MoveSpec::un1001()`（按上表填）与 `MotionUnitState::from_world_rows_with_spec(rows, fuel, spec)`（或 `un1001_from_world_rows`），`un1002_from_world_rows` 改为调它并保持逐位不变。`MoveTask` 用 `owner.spec.far/near`，自动跟随。`advance_motion_47eaa0` 的耗油/accel 也取 `unit.spec`，无需改。
（`#132/#133/#134` 目前不在 `MoveSpec`，UN1001 下值不同；若将来有用须另取语义，本轮不动。）

## 4. 问题 4：距离、停点、时间线

- **初距**：MU100 au 帧 `GA001` 平移 `(1400,0,-5600)`（docs/276 §1，`_tmp/d3_sandbox_m3_real_all.log`）→ MU201 `(-11300,600,6000)`：`sqrt(12700²+600²+11600²) = 17210.752`。本轮未重算该值（沿用 docs/276 的复算）。
- **WE100 门**（`weapon.rs` L245-252）：`+160 max_range=2000`、`+164 min_range=500`、`+152` 容差 4°、`+156` 散布 1°、`+184` 弹速 2500、`+52` 错峰 0.10s、`+168` 冷却 0.20s、`+172` 威力 150、`+180` 燃料 1、`mask 0x1C`。射程门量的是 **炮塔帧位置 → target.pos**（`weapon.rs` L2141/2163），炮塔局部偏移只改几个单位。
- **现有 standoff 逻辑**（`scene.rs`）：`M1_REAL_STANDOFF=2500`（L395）按 **payload** 取（`m1_real_standoff_for_payload` L401-406，只有 0111 → 2500）；停止条件 `m1_real_beam_gate(owner_idx,dist) && reached_standoff`（L3242-3244），`dist` 是 **单位原点** 到 target（L3237-3241），门是 0x1002 的 `(1000,4000)`（`m1_real_beam_gate` L2738）。**2500 > WE100 max 2000 → 停在那里永远过不了 WE100 射程门**。而且它是 per-payload，不是 per-unit。
- **建议停点（我方设计值，不是原版数值）≈ 1800**：`500 < 1800 < 2000`，离 max 留 200 给炮塔/枪口偏移，离 min 留 1300；`1800 < far=4000` 且 `> near=500` → 能停在 state1 并由 state1 交接武器。停点必须在“本 tick 先判停、再 tick 状态机”的顺序下 `< far`，否则重演 docs/267。**MU100 不能调用 `m1_real_beam_gate`（0x1002 专属）；停点判据应改成 per-unit 的 `dist <= stop`（或 `dist ∈ [500,2000] && dist<=stop`）。**
- **角度门注意**：UN1001 槽0 `#301..304=0` → `weapon+24=0`，479560 立即返回、**炮塔不转**，两枪口固定随机体朝向；4° 容差（每管按 muzzle 前向算 θ）要求机体大致正对目标。原版 `47DBB0` 每帧把机体转向 Lead 点，接上后应自然对齐；冻结那一 tick 的朝向必须已对齐（验收时看候选 `theta_deg`）。
- **时间线（关键，手算 + 既有日志，不是跑 Rust）**：
  - `integrate_455c20`：`step = dt·accel`，`P += F·(dt·old_s)` → `accel` 是 units/s²。
  - UN1001 `A=100`：0→500 需 5s、走 1250；此后 500/s。
  - 到 `dist=4000`（state0→1）：`5 + (17210.752−4000−1250)/500 = 28.92s`。
  - 到 `dist=2000`（WE100 max）：`5 + (17210.752−2000−1250)/500 = 32.92s`。
  - 到 `dist=1800`：`33.32s`。
  - 若按原版 state1 用 Spare 档（s_max=300）：28.92s 时 dist=4000，先由 500 减到 300（2s，走 800）→ 30.92s 时 dist=3200，再 `1200/300=4s` → **34.92s 到 2000**；到 1800 ≈ **35.6s**。
  - **默认 0111 判定**：`_tmp/m2_selftest/default.log`：`判定 code=1（全歼敌军舰队）@t=29.32s frame=1767 → 0.6s 收尾`，`frame=1805 outcome=Advance`（1806 帧）。WE200 首发 t=26.19s（docs/276）。
  - ⇒ **MU100 进 WE100 射程的最早时刻（32.92s，直线/不转向/不限档）晚于默认局结束（29.32s）约 3.6s**；按 state1 Spare 更晚到 34.92s。**即使门修好、外循环全接，当前默认 0111 里也看不到 WE100 开火**（只会看到 MU100 一路飞、在 ~28.9s 进 state1、然后战斗结束）。
  - 若要让 MU100 在默认局真开火，必须改默认时间线/目标/初距之一（例如把 MU201 的 HP/还击时点或全局计时改长，或让 MU100 有更近的敌人）。**这是产品/关卡设计决策，不是移植，本轮不建议动。**

## 5. go / no-go 与下一轮最小改动清单

### 5.1 判定

| 目标 | 判定 | 理由 |
|---|---|---|
| 现在就把 MU100/WE100 打开成默认可玩、期望看到 WE100 真发弹 | **NO-GO** | 阻塞 A（现有 `outer_ok` 反极性 → MU100 恒 OuterGate，零发）+ 阻塞 B（最早入射程 32.92s > 默认局结束 29.32s） |
| 默认关的新开关下做 MU100/WE100 第二实例 + 单元级垂直回归（真发、真中、真扣 HP） | **CONDITIONAL GO** | 武器内核已备；`owner_type=0x1001` 在原版是放行的；UN1001 机动表已取全；停点可参数化。**前置：先经 lead 批准修正 `outer_ok` 极性并更新 4 条反极性单测**（零行为变化，除 0x1001/0x1005/special 在死目标上的情形） |
| 把 MU100 接成默认开并重钉 0111 基线 | **暂缓** | 见阻塞 B；需先决定时间线/目标；且默认开后会动 MU201 HP 账与占位让位（docs/276 §6） |

### 5.2 下一轮最小改动清单（默认关、条件 GO）

0. **先修正外层门极性（必须，单独一步，先跑回归）**
   - `weapon.rs` L1652-1655 / L2159-2162 / L2501-2504：`outer_ok = target_1192_positive || owner_type == 0x1001 || owner_type == 0x1005 || special_weapon64`（Rust 的 `target_1192_positive` = 原版 `1192<=0` = 活着）。
   - 同步注释/文档：`owner_type` = `unit+432` = pilot id 数字（MU101=`0x1002`、MU100=`0x1001`），不是 `0x1000`；docs/230/245/276 的“拒绝 0x1001/0x1005”改为“对死目标的豁免名单”；`scene.rs` L3705/3842/8632/8926 的常量改真值 `0x1002`（MU101）。
   - 单测：`weapon.rs` L3229-3236 的 4 个反例（0x1001 / 0x1005 / special 在活目标下被判 OuterGate）改为“放行”；新增“死目标 + 普通 owner → OuterGate；死目标 + 0x1001 → 放行”。docs/230 遗留的 `outer_gate_failures_are_counted_and_do_not_set_cooldown` 名字/断言要改。
   - 回归：默认关下 0111 `1806 帧 / 5 发 / Advance`、0121 2983、m2_beam 97、HUD 102、behavior_evidence 21（会因 `weapon.rs` 行数变化要重钉）、slg gate 8/8 必须原样绿。
1. **MoveSpec / 运动初始化**：`MoveSpec::un1001()`（上表 12 值）；`MotionUnitState::from_world_rows_with_spec(rows, fuel, spec)`；`un1002_from_world_rows` 委托给它、逐位不变。单测：UN1001 的 `far=4000/near=500/A=100/fuel10/slope/intercept`；`type_1000=true`。
2. **per-unit 停点**：把 `m1_real_standoff_for_payload(payload)` 扩成 per-(owner_mu,target_mu)（或按单位），MU100→1800、MU101 保持 2500；MU100 的停进判据用 `dist<=stop`，不调 `m1_real_beam_gate`/`step_beam_unit`。
3. **per-unit 运行态**：`m1_real: Option<M1RealApproach>` 保持原样给 MU101；新增默认关的扩展（单个 `M1RealWe100` 或 `Vec`/`BTreeMap`），自带 `owner_idx/target_idx/unit/task/aw_state/stopped/weapon_runtime`；au 帧 `GA001` 读入并把 MU100 的 `M1Unit.pos/matrix` 与 3D 实例同步到 `(1400,0,-5600)`（MU201 只同步一次、HP 账共享一份）。占位让位集合、`issue_all_attack` 显式钉 MU100→MU201。
4. **WE100 生产运行态 `M1RealWe100`**：`ProfileFireControl::from_profile(WE100_SLOT, WE100)` + `WeaponShots` + 目标真实包围球/系数快照 + `DamageGate` + 日志；`ProfileTickInputs { owner_type: 0x1001, special_weapon64:false, target_1192_positive: alive, owner_rng_threshold_sum: 从 CombatStats 取（零成长 PI1001=1.50）, fuel: M1Unit.fuel, .. }`；炮塔/两枪口取 `ou02A_frame.x` 的 `ou02_Turret_01`/`muzzle01_1/2` 与本 tick MU100 世界矩阵；驱动顺序同 `M2ApproachWeapon`：先 `advance` 旧弹，再 state1/2 调 `tick`，对 `fired` 走 `spawn_from_profile_candidate`，命中写 `M1Unit.hp`。
5. **验收点（默认关）**：MU100 初始化 `(1400,0,-5600)`、初距 17210.75；`aw_state` 进 state1 时 `dist<4000`（约 t≈28.9s，直线手算，以实际为准）；停点 `dist≈1800`（`θ<=4°` 两管候选）；≥1 FIRE、≥1 HIT、每发 raw=150（零成长，走 CombatStats 不写死）、MU201 HP 每次掉血有真实日志；MU100 不被占位重复结算；`step_beam_unit` 零调用。**时间线提示**：当前默认局 29.32s 就结束，MU100 走不到射程，验收要么用更长计时的 debug/单测夹具，要么明确只验“进 state1 / 停点 / 零发弹”；默认开需另议。
6. **默认开（另议）**：须先决定是否延长默认局或给 MU100 更近目标；开时旧 1806/5 图/97/102 不再是真值，需另立基线并经 lead 审批。

## 6. 本轮产出与证据索引

- 本文件 `docs/277-…md`（唯一文档写入）。
- `_tmp/round123_mu100_probe.py` / `_tmp/round123_mu100_probe.log`：只读 `Unit_AW1.idx`（UN1001/UN1002 `#1..#8,#20..#24,#100..#140,#180..#199`）+ `Wepon1.idx`（WE100/WE400/WE810/WE821/WE200/WE670 全字段）。
- `_tmp/round123_un1001_slots.py`：只读 `Unit_AW1.idx` UN1001 `#300..#372` 槽位。
- 伪 C 行号（`reverse/ida_pseudo/GA_chs_window.c`）：`sub_431CB0` 37693-37716；`sub_44BDD0` 52264 起（pilot 块首字 52369-52372）；`sub_47A6C0` 84431-84435、84507-84531；`sub_477E60` 82554-82555；`sub_448990` 51381-51390、51405-51407；`sub_479B50` 83493-83855（入口 83649-83655）；`sub_451290` 56333-56339；`sub_485A90` 91626、91663；`sub_47EAA0` 88193-88194；`sub_4847C0` 90579-90602。
- ASM 行（`reverse/ida_asm/GA_chs_window.exe.asm`）：0x479B7E..0x479BAF（门）、0x47A471（ret 尾声）、0x44C45B..0x44C4A8（pilot 块首字）。
- 既有真值：`_tmp/mp0111_dump.txt`（`AW_UNIT #100/#102/#120/#122/#140/#142/#160/#162/#180/#182/#200/#202`）；`_tmp/m2_selftest/default.log`（`判定 code=1 @t=29.32s frame=1767`、`frame=1805 outcome=Advance`）。

## 7. 未证清单

- **没有运行时打印**：本轮零 CUA、未跑游戏；`owner_type=0x1001`、`weapon+64` 四值、UN1001 机动表均是“真表 + 伪 C/ASM”静态结论。接线时 setup 日志必须打出 `owner_type/weapon+64`。
- MU100 在原版里实际发过 WE100 弹：静态链通（0x1001 Update→基类→47EAA0→478690→479090→479B50 对活目标放行），但没有原版运行时发弹证据；`478690` 自动索敌是否会在 state0 自锁 MU201 未逐行读。
- `#132/#133/#134`（`+944/+948/+952`）的语义未证；本轮只取值，不进 `MoveSpec`。
- MU100 实际飞行轨迹/进 state1 时刻/停点距离/两管 θ 是否 ≤4°：全是手算，未跑 Rust。
- docs/196 “0x1001 无真实开火/伤害”的旧结论是否应整体撤回，需另轮用运行证据定；本轮只给出“通用武器链对 0x1001 放行且被每帧驱动”的静态反证线索。
