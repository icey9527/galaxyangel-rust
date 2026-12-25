# 276 — Round122：把 AW 武器切片接进默认局的切口侦察

> 2026-12-26，子代理 `recon-default-multi-aw`，**只读侦察**；目标为 Round122 / goal 第 10 轮。
> 基线实测：HEAD `4570727`、开工 `git status --short` 为空；`target\release\desktop.exe` = 2026-12-26 01:53:16、10,906,624 B、SHA-256 前缀 `09D8E3CE`。
> **本文件是唯一写入。** 未改代码/测试/脚本/台账，未跑 cargo、未跑游戏/验证脚本、未使用 CUA 或任何真实鼠标/键盘自动化。以下源码行号均指 HEAD `4570727` 的工作树。
> 记号：**[源码]** = 本轮直接读当前源码；**[真表/真资产]** = 既有文档或 `_tmp` 只读解析产物；**[未证]** = 本轮没有运行时证据，不能当已证。

## 0. 一句话结论

**四个切片的“武器内核”已经够用，但默认局缺的不是再写一条 profile，而是“每单位真实外循环”：目标/出生帧表、per-unit 机动状态、按武器自己的停点、生产运行态包装、占位让位集合。** 当前默认 0111 只有 `MU101→MU201` 一份 `Option<M1RealApproach>`；其余 AW 不会创建 489E50 任务，也就没有 `aw_state`。**推荐先接 MU100（WE100），但放在默认关闭的新开关下，按第二实例/多实例路径做；不要把 MU101 旧路径直接改成 Vec，也不要只往现有表追加一行。** 工作量：**中**（武器内核小；默认外循环接入中）。开工前先做两个零改码运行时确认：MU100 的 `owner_type` 与 `weapon+64`；其中 `owner_type` 若真是 `0x1001`，会被现有 479B50 外层门直接拒绝，是 go/no-go 项（§3.5）。

## 1. 先纠正一个会误导排期的数字：初始距离

`docs/271 §7.2` 记的“MU100≈11361、MU102≈13746、MU103≈14061、MU104≈13753”是**约数且与本轮可复算的 au 平移对不上**。本轮直接取 `_tmp/d3_sandbox_m3_real_all.log` 中 `au01_1_1.x` 真实帧世界矩阵的平移（[日志 L5/L9/L14/L18/L21/L24/L26](D:/ga_remake/_tmp/d3_sandbox_m3_real_all.log)），以 MU201=`(-11300,600,6000)` 做三维欧氏距离：

| 单位 | au 帧 | au 出生平移 | 到 MU201 初始距离 | docs/271 约数 | 差 |
|---|---|---|---:|---:|---:|
| MU100 | GA001 | `(1400,0,-5600)` | **17210.752** | 11361 | +5849.8 |
| MU101（基线） | GA002 | `(2800,600,-6800)` | **19043.37** | — | 与 docs/254/258 一致 |
| MU102 | GA004 | `(-2300,900,-2600)` | **12451.907** | 13746 | −1294.1 |
| MU103 | FRIENDLY01 | `(0,0,-12600)` | **21771.771** | 14061 | +7710.8 |
| MU104 | FRIENDLY02 | `(-3300,1100,-10300)` | **18164.251** | 13753 | +4411.3 |
| MU105 | FRIENDLY03 | `(4200,-1200,-14600)` | **25842.794** | 未给 | — |
| MU201 | ENEMY01 | `(-11300,600,6000)` | 0 | — | — |

例：MU100 `sqrt((−11300−1400)^2+(600−0)^2+(6000+5600)^2)=17210.752`。MU101/MU201 与 docs/254 §3.5、docs/258 的 `19043.37` 互证；MU103 与 docs/182 L275-277 的 `(0,0,−12600)` 互证。**docs/271 的约数来源未证（可能混了非 au 坐标）；排期一律用上表 au 距离，不要用 11361。**

边界：这是**单位原点到 MU201 原点的 au 距离**，不是火控射程门的实测值。479B50 的射程门用**炮塔帧位置到 `target.pos`**（[weapon.rs L2141、L2163](D:/ga_remake/apps/desktop/src/modes/slg/weapon.rs#L2141)）；炮塔局部偏移会改几个单位，下表留了余量，但“能过门”仍须接线后实测。

另：当前默认流程只把 MU101/MU201 的 `M1Unit.pos/matrix` 同步为 au；其余 AW 的规则层坐标还是旧兜底值（如 docs/269 的 MU100 `(-25100,0,-26300)`），3D 实例则用 au。**接新单位时必须把该单位的规则层与 3D 一起同步到 au**，不能拿旧兜底坐标算距离。

## 2. 默认局现在真实到了哪

- 真源表仍是 `M1_REAL_AW_WEAPONS = &[(0x0111,"MU101","MU201")]`（[scene.rs L432](D:/ga_remake/apps/desktop/src/modes/slg/scene.rs#L432)）；查表用 `.find(payload)` 返回**第一项**（L436-441）。同一个 payload 再加第二项，查表永远取不到。
- 真实接近的源是另一张表 `M1_REAL_PAIRS`：0111=`MU101→MU201`、0121=`MU102→MU209`（L370-373）。`m1_real_route()` 只检查这张表的 owner 已下攻击令（L2678-2708）；`m1_real_approach_init()` 也只初始化这一个 owner（L2754-2895）。**只改 `M1_REAL_AW_WEAPONS` 不会让 MU100 动，也不会给它建 `aw_state`。**
- 载入时 `m1_real_au` 只是**一对** `Option<([f32;16],[f32;16])>`（L1901、L2246-2252），只读 owner/target 两帧。第二个单位没有出生矩阵入口。
- `M1RealApproach` 是 `SlgScene` 的**单个 `Option`**（L1905；结构 L448 起），字段只有一个 `owner_idx/target_idx/unit/task/target_pos/aw_state/aw_weapon/ef_return_fire`。它不是 per-unit，不是 Vec，也没有“其他单位任务列表”。
- 武器侧：`WE100/WE810/WE400/WE821` 的 `WeaponProfile` 已存在（[weapon.rs L277/L383/L480/L573](D:/ga_remake/apps/desktop/src/modes/slg/weapon.rs#L277)），但生产默认局没有调用它们；四个切片都明确“只在 `#[cfg(test)]`/纯模块”（docs/272 §2.3/§5、docs/273 §2.3/§5、docs/274 §2.2/§5、docs/275 §2.2-2.3/§5）。默认局现有 `M2ApproachWeapon` 是 WE200 的 `WeaponFireControl` + `WeaponShots` + 可选 `We202Runtime`，不是通用的 `ProfileFireControl` 容器；`m1_real_build_aw_weapons`（scene.rs L3009）与 `m1_real_drive_aw_weapons`（L3398）都写死 MU101 的 WE200/WE202、`ou03A_frame.x` 和对应日志。
- 现有验证基线（docs/275 §4，HEAD 前一个同源码状态；本轮未重跑）：0111 `Advance / 1806 帧 / 5 发`；五图 `E66A19EBB786A1DA / 62D46DAD91007D16 / C195789FE8361E55 / 54D93D195E9C9AAD / 2241F28C4B424F14`；m2_beam 97/0、HUD 102/0、behavior_evidence 21/0、slg gate 8/8。

## 3. 问题 1：MU100（WE100）要真实开火，缺什么

### 3.1 状态：MU100 现在根本没有 489E50 任务，不是“停在 state 0”

`aw_state` 只在 `M1RealApproach` 内，初始化 0（[scene.rs L2892](D:/ga_remake/apps/desktop/src/modes/slg/scene.rs#L2892)）；每 tick 只有在 `tick_489e50(&mut st.task,&mut st.unit,…)` 返回后才从 `TaskAction` 映射 `Spare→1 / FullThrottle→2 / 其它→0`，并保留最后一个非 0 值（L3302-3313）。驱动火控前要求 `state != 0`（L3405 起；与 docs/265 的 state1/2 交接一致）。MU100 没有 `M1RealApproach`、没有 `MoveTask`，所以**既没有 state0，也不会进 state1/2**；它的 `M1Unit` 上也没有 `aw_state` 字段。

若将来给它一个真实任务，状态机语义（UN1002 已取证实现，[move.rs L675-684](D:/ga_remake/apps/desktop/src/modes/slg/move.rs#L675)）是：

- 建任务 `TaskState::Approach`；每帧 `task.clock += dt`，`dist=|target.pos−owner.pos|`，`Lead=Tpos+2·vT·FT`（目标静止 → Lead=Tpos）。
- 每累计 ≥0.1s 消费一次节拍做迁移；**迁移当帧仍按迁移前状态动作**。state0（APPROACH）：`dist < owner.spec.far` → state1；动作 `TurnAndThrottle(Normal)`，不交接武器。
- state1（TRANSITION）：`dist < near || target.flag_48*4 > dist` → state2；动作 `TurnAndThrottle(Spare)` + 交接。`flag_48` 在当前实现恒 0（L611-613、scene L3300），所以**只能靠 `dist < near` 进 state2**。
- state2（ATTACK-RUN）：`owner.attack_run=1`；`dist >= far` → 回 state0；动作 `FullThrottle` + 交接。
- 对 UN1002：`far=4000、near=800、Normal 100..650、Spare 250..400、A=200、耗油15/1000`（[move.rs L59-93](D:/ga_remake/apps/desktop/src/modes/slg/move.rs#L59)）。**这组数是 UN1002 的，不是 UN1001 的。** MU100 的真实 `#110..#134`/`MoveSpec` 本轮没有取证；若直接套 UN1002，只能叫“用 UN1002 机动当替身”，不能叫真实 MU100 接敌。

docs/267 是这条门的反例：0121 在 `d≈3991.3` 就冻结，`tick_489e50` 从未在 `dist<4000` 下跑一帧，任务全程 APPROACH、`aw_state=0`，WE200/WE202 零驱动零发弹。**“有建态/有日志”不等于会进 state，也不等于会开火。**

### 3.2 命令/移动：初始确实“待机”，但玩家确认后会变占位“攻击”；仍然不移动

- 载入时 6 艘 AW 全 `待机(1)`（当前默认日志 [_tmp/m2_selftest/default.log L11-L16](D:/ga_remake/_tmp/m2_selftest/default.log)，与 docs/271 §7.2 同口径）。
- 玩家 Enter/左键确认后 `issue_all_attack()` 把**全部存活我方**写 `ORDER_ATTACK`（[scene.rs L10712-L10718](D:/ga_remake/apps/desktop/src/modes/slg/scene.rs#L10712)），日志 L38 明列 MU100…MU105 六个都攻击、初始目标 MU201。所以“默认局 MU100 全程待机”不准确：**开打后它是 M1 占位攻击者**。
- 随后占位循环对 `m1_pair=(MU101,MU201)` 让位（L2493、L2506-2515）；MU100 不在真实对里，仍进占位循环，但不能再把 MU201/MU101 当目标，会被重选到别的 EF，按固定 0.5s 冷却、`ceil(max_hp/shots_to_kill)` 占位伤害打（L2443-2448、L2502 起）。**这段没有位移、没有 489E50、没有真实弹道。**
- 仓内生产路径驱动 AW 移动的只有这一个单实例 `m1_real_approach_step`；另有 debug-tools 的 `m2approach` 单舰夹具，也不是通用 per-unit AI。**结论：我们这边没有驱动 MU100 移动的代码；原版通用 489E50 存在，但把它接到 UN1001 的 `MoveSpec` 与目标任务本轮未证。**

### 3.3 射程：初始 17210.75，WE100 [500,2000]；现有 standoff 2500 太远

WE100 表值 `max_range=2000、min_range=500`（weapon.rs L250-252、L277 起；docs/272 §1.1）。从 au 初始位置算：

- 到 max 边界的**径向缺口** = `17210.752 − 2000 = 15210.752`；真实路径有转向/加减速，只会更长。
- 现有 `M1_REAL_STANDOFF=2500` 是 docs/258 为 MU101 的 0x1002∩WE200∩WE670 选的，**不是 WE100 的交战距离**；2500 > WE100 max 2000，停在那里永远过不了射程门。
- 若给 MU100 单独选停点，必须 `< 2000` 且 `> 500`，并给炮塔/枪口偏移留余量；本报告只建议一个**我方设计值**（不是原版真值）**约 1800**，对应径向至少走 `17210.752−1800≈15410.752`。停点仍须**严格小于 state1 的 far**，否则会重演 docs/267“先冻结、从未 tick 到 state1”；若暂用 UN1002 `far=4000`，1800 满足。

### 3.4 现有 M1RealApproach 能不能给 MU100 用？

**状态机代码的形状能复用，原样实例化不能算真实。** 三个硬绑定：

1. `MotionUnitState::un1002_from_world_rows` 写死 `MoveSpec::un1002()`、`type_1000=true`（move.rs L155-181）。没有 `un1001_from_world_rows`/`MoveSpec::un1001`。先取 UN1001 的机动表真值，才能说“真实接近”。
2. 停进谓词写死 `m1_real_beam_gate(owner_idx,dist)`（0x1002 的 `(1000,4000)`）且 `dist <= payload standoff`（scene L3234-3244、L2733-2743、L401-406）。MU100 不是 0x1002 类，不能拿 0x1002 门当停点；需要 per-unit stop（WE100 自己的射程+余量）。
3. 驱动写死 WE200/WE202 运行态；MU100 要另一套 WE100 运行态与日志，不能塞进 `M2ApproachWeapon.weapon`（那是旧 `WeaponFireControl`）。

### 3.5 两个必须先打日志的 go/no-go（切片文档没有闭合）

1. **`owner_type`**：`ProfileFireControl::evaluate_candidate` 的外层门明确拒绝 `owner_type==0x1001` 或 `0x1005`（[weapon.rs L2159-L2162](D:/ga_remake/apps/desktop/src/modes/slg/weapon.rs#L2159)）。`ProfileTickInputs.owner_type` 注释说它是 `unit+432`、UN1002=`0x1000`（L1262）；但 WE100 单测把 UN1001 也硬填成 `0x1000`（L3936）——**这是夹具输入，不是运行时打印**。同时 docs/174 L738 的构造分发写 `UN1001→0x1001、UN1002→0x1002`（可能是另一个字段 `+430`，两处未必矛盾）。**UN1001 的 479B50 `owner_type` 实际值本轮未证。** 若是 `0x1001`，WE100 即使接好外循环也会恒 `OuterGate`、零发；这时应先查原版外层门/字段语义，**不能把门删掉或改夹具值冒充通过**。MU102/103/104/105 的真实 `owner_type` 同样未运行时确认（docs/273 L250 已声明 UN1530 未取证）。
2. **`weapon+64` 类型字**：`WE100_TYPE_CODE=0x0100`、`WE400=0x0400`、`WE810=0x0810`、`WE821=0x0821` 都是命名规律推断（weapon.rs L230/L329/L433/L523；docs/272/273/274/275 §5 均列“未证”）。只影响事件 `E+0`/日志，不影响是否发弹，但接默认局前应从真实武器对象打印确认，不能写成已证表值。

## 4. 问题 2：MU102 / MU103 / MU104 / MU105 的距离、射程、状态

四者状态与 MU100 同型：**无 per-unit 任务/aw_state；初始待机，确认后变 M1 占位攻击者、静止；无真实外循环。** 差别在武器射程与运行态：

| 单位 | 武器/切片 | 射程 [min,max] | au 初距 | 进 max 门至少径向走 | 现 standoff 2500 是否在射程 | 主要额外缺口 |
|---|---|---|---:|---:|---|---|
| MU102 UN1004 | WE400 零弹速，docs/274 | [3500,5000] | 12451.907 | 7451.907 | **太近**（2500<3500，Range 拒） | 停点须在 [3500,4000) 才既进 WE400 门又能 tick 到 state1；UN1004 机动真值未取；零速 CShot 的逐帧 muzzle 刷新未建模（docs/274 §5-2/3） |
| MU103 UN1530 | WE810 三管，docs/273 | [1000,4000] | 21771.771 | 17771.771 | 在射程内（2500∈[1000,4000]） | UN1530 机动未取；炮塔转向是既有近似、不回写真实 3D 网格；RNG 按 1/1 替代；**它是 protected 旗舰，移动/被击毁会碰 code7 与全局平衡** |
| MU104 UN1520 | WE821 制导，docs/275 | [2000,4000] | 18164.251 | 14164.251 | 在射程内 | 独立 `We821Missiles` 生产运行态；UN1520 机动未取；RNG/目标偏移是确定性替身；飞行 FX/模型未接 |
| MU105 UN1520 | WE821 同型 | [2000,4000] | 25842.794 | 21842.794 | 在射程内 | 同上，且必须第二个 per-unit 实例；两艘同打 MU201 时目标 HP 是共享账 |

补充：

- 若暂用 UN1002 `far=4000` 做机动原型，MU103/MU104/MU105 的 2500 停点在射程内且 `<4000`；MU102 必须另选约 **3800**（我方设计值，∈[3500,4000)，留 300 到 min、200 到 far）；1800 的 MU100 同理。**这些停点是我们这条接近步的设计值，不是原版数值。** 真实 UN1001/1004/1530/1520 的 far/near/速度可能不同，取到真值后要重算。
- MU102 的 WE400 只到 state1 也够交接；state2 的 `dist<near=800` 在 WE400 最小射程 3500 内不可能达到，不能把“必须进 ATTACK-RUN state2”当门槛。docs/265 的 WE200/WE202 在 state1 就已实发，已证 state1 可驱动。
- MU104/105 的 WE821 是 `We821Missiles`（[weapon_shot.rs L1631](D:/ga_remake/apps/desktop/src/modes/slg/weapon_shot.rs#L1631)），不是 `WeaponShots` 普通弹；MU103 的 WE810 虽走 `WeaponShots`，还要真实炮塔/三管姿态；MU102 的 WE400 走 `WeaponShots::advance` 的零速分支（L738 起）。三者不能共用 MU101 的 `M2ApproachWeapon` 包装。
- WE810/WE821 的 `v17<1`：当前 `ProfileFireControl` 仍会发弹，但 `rng_substituted=true` 是**确定性替代**（weapon.rs L2155-2157、L2201-2204；docs/273 §5-2、docs/275 §5-2/3）。接默认可玩时必须显式打日志/口径，不能宣称原版随机 1:1。

## 5. 问题 3：最小切口、要改什么、工作量

### 5.1 推荐顺序

**第一且唯一推荐的最小切口：MU100（WE100），新开关默认关，作为第二个 per-unit 真实单位。** 理由：四者里武器内核最接近已跑通的普通高速弹；无炮塔转向、无零速/制导新状态；零成长新档 150/发、两管、0.1s 错峰、0.2s 冷却（docs/272 §3）；目标仍是现成的 MU201 静态包围球/系数。**但总工作量是“中”而非“小”**：真正的工作在默认外循环，不在武器。

不要先做 MU103/104/105：一个碰 protected 旗舰/全局平衡，两个要独立制导运行态。MU102 比 MU103/104/105 更接近第二顺位（普通 `WeaponShots` 已支持零速分支），但停点窗窄、UN1004 机动未取、零速 muzzle 刷新未建模，整体应排在 MU100 后。

### 5.2 接 MU100 的最小改动清单（下一轮实施；本轮未做）

**A. 第 0 步零行为探针（先做）**

- 从真实 MU100/武器对象打印/确认 `owner_type`（479B50 用）、`weapon+64`；若 `owner_type=0x1001` 被外层门拒，暂停接线，先查原版门。顺带记录 UN1001 机动表 `#110..#134` 与真实 `far/near/速度/耗油/type_1000`，或明确写“本轮用 UN1002 替身、未证”。

**B. 表与出生帧 per-unit 化**

- 保留旧 `M1_REAL_PAIRS`/旧单实例路径给 MU101（至少默认关时原样）；新增**按 payload 列出多个单位**的表，例如 `(payload, owner_mu, target_mu, kind)`，kind=`We100`。不要往现 `M1_REAL_AW_WEAPONS` 追加同 payload 第二项靠 `.find` 查。
- 读 au 帧不能只取 owner/target 两矩阵；为 MU100（GA001）读世界矩阵并加入 per-unit 表。初始化时把 MU100 的 `M1Unit.pos/matrix` 与 3D 实例一起同步 au；MU201 只同步一次。

**C. 运行态 per-unit 化**

- 长期正解：`M1RealApproach` → `Vec<M1RealAwUnit>`（顺序稳定即可；HashMap 非必要）或 `BTreeMap<unit_id,…>`，每项自带 `owner_idx/target_idx/unit/task/aw_state/stopped/weapon_runtime/frames`。目标 MU201 的 HP/包围球/朝向/WE670 还击应是**一份共享目标态**，不是每个 AW 各建一份；`ef_return_fire` 仍只 MU201→MU101 一份，不能给 MU100 再建一份 WE670。
- 为降低旧路径风险，也可先保留 `m1_real: Option<M1RealApproach>` 完全不碰，另加 `m1_real_ext`（Vec 或单个 MU100 运行态）；但这只是过渡，最终应 per-unit。无论哪种，`m1_real_au`、init、step、snapshot、stats 都不能再假设全局只有一对。
- `m1_real_approach_step` 的 `if none { init }`、`take()`、`return`（L3192-3205、L3231/3291/3339）要改成遍历；每单位各自 `tick_489e50`、各自 `advance_motion`、各自写回 `M1Unit`/3D。停点检查保持“本 tick 先判停、再 tick 状态机”，因此 stop 必须 `< far`。
- 停进谓词改为 per-unit：MU101 继续用 0x1002 gate+2500（逐字不动）；MU100 用 WE100 射程/自定义 stop≈1800，不再调用 `m1_real_beam_gate`。**MU100 不调用 `step_beam_unit`**；0x1002 仍只属于 MU101。

**D. WE100 生产运行态包装（新，小到中）**

- 新增独立 `M1RealWe100`（或泛化 enum）持有 `ProfileFireControl::from_profile(WE100_SLOT, WE100)`、`WeaponShots`、目标真实包围球/系数快照、`DamageGate`、日志/统计。可仿照 `M2ApproachWeapon` 的驱动顺序：先推进旧弹 `advance`，再在 state1/2 组 `ProfileTickInputs` 调 `ProfileFireControl::tick`，对 `fired` 候选 `spawn_from_profile_candidate`，命中写回 `M1Unit.hp`。
- 炮塔/两枪口姿态必须来自真实 `ou02A_frame.x` 的 `ou02_Turret_01`、`muzzle01_1/2` 与**本 tick 的 MU100 世界矩阵**（与 WE200 的 `frame_world_pose` 同法），不能用 docs/272 的直线夹具姿态。目标类 CL11→选择表17→位值4、WE100 mask0x1C 通过；`owner_rng_threshold_sum` 用 PI1001 真值 1.50（零成长；实际存档从 `CombatStats` 取，不能写死150伤害）。`owner_type` 以第0步实测为准。
- `M2ApproachWeapon`/`m1_real_drive_aw_weapons` 不要硬塞 WE100；保留 MU101 旧驱动，新驱动只服务新运行态。FX/SE：切片仅符号级，先不要宣称音画 1:1；若接，应另取映射并验证（docs/272 §5-3）。

**E. 占位让位集合**

- 现在 `placeholder_pair()` 只返回 `(MU101,MU201)`，`m1_real_active_pair()` 只看单 `m1_real`（L2713-2730）。MU100 真实化后必须进“真实 owner 不得占位开火/不得被占位选为击杀目标”的集合；MU201 仍对所有占位排除。否则 MU100 会同时按 M1 占位发伤害，或别的单位继续占位打它/打 MU201。
- `issue_all_attack` 现在只把 `m1_real_pair()` 的 owner 目标显式钉到 MU201（L10744-10757）。MU100 初始最近敌是 MU201 只是当前数据巧合；新表应显式钉 MU100→MU201，不能靠最近敌重选。

**F. 测试/验收点（下一轮）**

- 表：0111 允许 MU100/MU101；0121 与表外 payload 完全无新路径。
- 初始化：MU100 的 `M1Unit.pos/matrix` 与 3D 同步到 `(1400,0,-5600)`，初始距离 17210.75；MU101 初始距离/快照仍 19043.37。
- 状态：至少跑出 MU100 的 state1 `aw_state=1`；停点前后距离≈1800；不调用 `step_beam_unit`；目标活着且 state1/2 前零真实 WE100 发弹。
- 实弹：真实 `ou02A_frame.x` 两枪口建态；≥1 FIRE、≥1 HIT、每发走同一 `raw_4751e0_with`/`damage_4751e0_int`（零成长新档150/发；不要写死实际存档伤害）；MU201 的每次掉血都有真实日志，且 MU100 不被占位重复结算。
- A/B：开关关时逐项同旧值（见 §6）；开关开时钉新的 outcome/frames/各武器计数/截图哈希为**新基线**，与旧基线分开命名，不覆盖旧断言后声称“没变”。
- 回归：默认关先跑 `check_slg_gate.py`（含 m2_beam/HUD/behavior_evidence）与三形态构建；默认开另立回归条目并取得 lead 对新真值的确认。

### 5.3 工作量估计

| 切口 | 武器内核 | 默认外循环/新运行态 | 总计（到真实发弹+命中+回归） |
|---|---|---|---|
| **MU100 WE100** | 已完成（docs/272） | per-unit 结构、UN1001 机动证据、停点、包装、占位让位、回归 | **中** |
| MU102 WE400 | 已完成（docs/274） | 同框架 + UN1004 机动、窄停点窗、零速运行时；框架在则增量中等 | **中～大** |
| MU103 WE810 | 已完成（docs/273） | 同框架 + 真实炮塔姿态/UN1530 机动/protected 规则/RNG 口径 | **大** |
| MU104+MU105 WE821 | 已完成纯模块（docs/275） | 同框架×2 + `We821Missiles` 包装/UN1520 机动/制导与 RNG 口径/共享目标账 | **大** |

## 6. 问题 4：风险与隔离

### 6.1 会动到哪些已钉真值

1. **0111 默认 `1806 帧 / shots=5 / Advance` 与五图哈希**：docs/275 §4.3 的当前真值。只要 MU100 真实机动/发弹/命中、或它的 `M1Unit.fuel/pos/HP` 写回导致 HUD/3D 画面变化，帧数、判定时刻、截图 SHA 都可能变。即便它因路程远而在 MU201 死亡前未开火，**setup 日志、占位分配、燃料/位置、HUD 读数也可能变**；“没在29秒前打中就绝不影响旧哈希”是未证推断，不能先当结论。
2. **m2_beam 的 97 断言**：`check_slg_m2_beam.py` 精确钉了 MU201 HP 账 `30000 − WE200 13×315 − 槽0 13999 − 槽1 11906 == 0`、WE200 首发 `t=26.19s f=1579`、21发/13中、槽0命中前 HP=28740、槽1前 HP=11906、WE670 9发2中、MU101 HP 5000→4655→4310、光束日志恰6行等（L150-234）。MU100 若在 MU201 死亡前命中，**这条 HP 账、槽0/槽1 的 before/after、死亡时刻、WE670 发数/命中数都会失配**；若它只是移动也可能改 MU201 的 WE670 目标选择/占位平衡。因此默认开前必须把 97 条当“旧基线”对待，不能边改边放宽。
3. **HUD 102**：`check_slg_hud.py` 多条 case 钉 `frames=1806 shots=5` 与大量截图哈希（L95-233），其中低燃料/HP 调试直接改 MU100/MU102/MU103 字段。新真实路径若读写这些字段或改绘制/HUD 光环，会漂。默认关应原样通过。
4. **behavior_evidence 21**：包含行为台账/行号位置/证据引用与 HEAD 台账一致性检查（`apps/desktop/tests/behavior_evidence.rs` 的 `behavior_locations_are_real`、`ledger_matches_head` 等）。在 `scene.rs` 插入大量代码会移动已登记行号；即使默认行为未变，也要跑 21 条并按台账规则核对/更新，不能假定“逻辑不变就自动绿”。若默认开成新可玩行为，应按规则新增/更新行为登记（仅经 lead 确认）。
5. **默认单测**：`m1_real_aw_weapons_are_per_payload_only_0111` 逐字断言 `M1_REAL_AW_WEAPONS == [(0x0111,"MU101","MU201")]` 且 0121/表外=None（[tests/mod.rs L6498-L6520](D:/ga_remake/apps/desktop/src/modes/slg/tests/mod.rs#L6498)）；任何表结构/内容改动都会先红。`m1_real_approach_snapshot`/`m1_real_aw_stats` 只读单个 `m1_real` 的 MU101（scene L3969-4025），多个测试钉 MU101 距离/快照/占位公式。这些是下一轮必须显式更新的测试，不是顺手删。

### 6.2 怎么隔离

- **唯一可靠隔离是“新扩展默认关”**：新表项/新运行态由新的显式开关（编译 feature 或仅 debug/测试入口的 runtime flag，默认 false）控制；开关关时不建 MU100 任务、不同步 MU100 规则坐标、不创建 WE100 运行态、不进入占位让位集合，**旧 MU101 代码路径保持原样**。这样才可要求 0111 的 1806/5图、0121 的 2983、97/102/21/8-of-8 全部原样通过。现有 `m1_real_off` 是“全关”测试钩子，不能当玩家可选的局部扩展开关。
- **开关开时不承诺旧基线不变**：MU101 的代码可以逐字节不动，但 MU201 的 HP、占位分配、全局胜负/计时都是共享状态；只要 MU100 真实化并让位，旧哈希就不应再作为默认开真值。正确做法是新旧两套基线分开，开模式的新结果经 lead 审批后重钉；不能拿旧断言删改来“消红”。
- 结构上尽量把新类型/新函数放在新代码块，旧 `M1_REAL_PAIRS`/旧 `M1RealApproach` 默认关时照旧；公共 `scene.rs` 只做最小接线。每次改 `scene.rs` 后跑 behavior_evidence 行号审计。不要把 `M1_REAL_AW_WEAPONS` 旧常量直接改语义来“顺便”支持多单位——先加新表/新 API，旧表留给旧路径，降低 0121 与 WE200/WE670 回归面。
- 不要用“改射程/删外层门/把 0x1002 借给 MU100/传送 MU100 到射程内/占位代打”作为默认接法；这些都会把未证或伪造行为混进真实账。需要调试夹具时单独命名、只读诊断，不能计作默认可玩。

## 7. 未证清单（接线前保留）

- `owner_type`（479B50）对 UN1001/UN1004/UN1530/UN1520 的真实值；WE100 单测的 `0x1000` 只是夹具。若 MU100 实测 `0x1001`，现有外层门直接拒绝。
- 四武器 `weapon+64` 真值（0x0100/0x0400/0x0810/0x0821 全是推断）。
- UN1001/UN1004/UN1530/UN1520 的机动 `MoveSpec`（`#110..#134`）、`far/near/速度/耗油/type_1000`；目前只有 UN1002 已取证。
- MU100 真实飞行/进入 state1/首发时刻/是否在 MU201 死亡前开火/旧哈希是否变化：本轮没有运行，全部未证。
- 各武器 FX/SE 只到符号级；没有真机 WE100/WE400/WE810/WE821 画面/音效验收（docs/272-275 §5）。
- WE400 零速 `CShot+500/+488` 逐帧刷新、WE810 炮塔真实网格回写、WE821 制导后半/目标偏移/二级数组/模型渲染、WE810/WE821 原版 RNG 序列均未闭合（docs/274/273/275 §5）。
- 多单位同帧处理顺序、共享目标 HP 的“先手/同 tick 死亡”规则、目标死亡后的已发弹体归属，需在新 Vec 设计里明确并用单测钉；当前只有单 owner，未有此语义。

## 8. 推荐下一步（给 lead）

1. 接受本报告的口径修正：排期用 au 距离（MU100=17210.75，不是 11361）；把 MU100 标成“武器切片已备、外循环未接、owner_type 待确认”。
2. 下一轮先做**默认关的 MU100/WE100 第二实例接入**：第0步实测 `owner_type`/`weapon+64`/UN1001 机动表；随后按 §5.2 A–F 实施。若时间盒只够一项，优先做“真实 WE100 运行态包装 + 默认关 MU100 接近/停点/state1/首发/命中”的单元级垂直回归，不改默认 0111 的任何旧断言。
3. 等默认关模式能稳定证明 MU100 真发、真中、真扣 HP，且旧 0111/0121 全绿后，再由 lead 决定是否开默认、是否重钉 1806/五图/97/102 等新真值。MU102 之后；MU103/104/105 不抢跑。

