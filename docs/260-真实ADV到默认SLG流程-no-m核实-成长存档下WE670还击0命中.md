# 260 — 真实 ADV→默认 SLG 流程（`--no-m`）核实：成长存档下 WE670 还击 0 命中

> **状态：只做验证 + 回归覆盖（2026-12-25）。未 commit / 未 push；release 未重编。**
> 改动仅两处：`tools/verify/check_slg_m2_beam.py`（新增 case 4 `advslg_no_m`，+14 条断言；既有 45 条一字未动）
> 与本文。**零 SLG 生产代码改动、零数值改动、零真实鼠标/键盘自动化**（全部是命令行 + 进程内 InputEvent）。

## 0. 一句话

`--debug adv-slg --no-m --max-frames 20000`（真实 ADV 读档 → 默认可玩 SLG，不按 M、无 preview）在
`target\release\desktop.exe`（2026-12-25 14:05:18，10,854,400 B，SHA256 `69D068A0…`）上 **两次都 exit 0 / 断言 5/5**。
成长存档把 MU101 的攻击从 fresh 的 **0.35** 抬到 **0.75**：`0x1002` 槽 0 一发 **30000** 在 **t≈28.27–28.28s**
就把 MU201（HP 30000）打掉，早于 WE670 的命中时刻（fresh 是 28.69s）→ MU201 的 WE670 虽然仍开火
**2 轮 × 3 管 = 6 发**，但 **0 命中**（`We670Hit×0`）。MU101 终局 HP 仍为 **5000**（无任何 HIT/KILL）。
这是存档成长带来的真实差异，**没有为好看调任何数值、没有压制火力**；回归里如实钉住 `We670Hit×0`。

## 1. 核实环境与命令

| 项 | 值 |
|---|---|
| release | `target\release\desktop.exe`，mtime **2026-12-25 14:05:18**，size **10,854,400 B** |
| SHA256 | `69D068A02D95EE992338244AA9125BCEFCF83532D1BE4B0363F24B2F2FFF3BE6` |
| HEAD | `22fb85dfc96244318b928a462a09a7a0bbb583cf`（工作树起始干净） |
| 命令 | `--debug adv-slg --no-m --max-frames 20000` |
| 环境 | `GA_SAVE_DIR=D:\ga`；`GA_SHOT_DIR=_tmp/nom260/run{1,2}/shots` |
| 存档 | `D:\ga\save\ga01.sav`，1431 B，SHA256 `F30417B6D7739C5A27A17484A72D267F5C435015BA0EC9F1B77CCA6A9B33F092`（跑前跑后相同） |
| 输入 | 全部是进程内 `InputEvent`（Confirm / SlgKey），**无 OS 鼠标键盘** |

日志：`_tmp/nom260/run1/stdout.log`、`run2/stdout.log`（stderr 均为 0 B；墙钟 34.72s / 34.93s）。
两次运行前后 `ga01.sav` 的 SHA256 不变（1431 B）。

### 1.1 `--no-m` 与 `--realjudge` 同时传：解析期报错，exit 1（如实记，不改）

`--help` 写明 `--realjudge … 与 --no-m 互斥`。实测
`--debug adv-slg --no-m --realjudge --max-frames 20000`：

* **exit 1**；stdout 0 B；stderr 118 B，原文：
  `--debug adv-slg: --realjudge 与 --no-m 互斥（前者装载真实战斗+真实判定，后者走默认 M1 直通）`
* 不进游戏、不开窗（`advslg::parse` 在启动前 `return Err`，`apps/desktop/src/modes/debug/advslg.rs:199-204`）。
* 另测 `--no-m --loss`：exit 1，`--loss 必须与 --realjudge 同用`（`advslg.rs:190-195`）。均未改。

## 2. 两次实测（默认特性 release）

| 项 | run1 | run2 | 参考：lead `_tmp/v99_nom.log` |
|---|---|---|---|
| exit | **0** | **0** | 0 |
| 墙钟 | 34.72s | 34.93s | — |
| 内置断言 | **5/5 通过** | **5/5 通过** | 5/5 |
| frames（会抖动） | **3894** | **3921** | 3937 |
| 截图 / 最终阶段 | 2 张 / **Done** | 2 张 / **Done** | 2 张 / Done |
| 0x1002 槽0 发射 | t=25.27s，距离 3997.1 | t=25.27s，距离 3997.4 | — |
| 0x1002 槽0 命中 | **t=28.28s** | **t=28.27s** | t=28.26s |
| 命中伤害 | **HP 30000→0，伤害 30000**（raw=30000.00000，攻击 **0.75**） | 同左（攻击 0.75） | 同左 |
| 判定 code | **code=1** @t=28.28s **frame=3344** | **code=1** @t=28.27s **frame=3381** | code=1 @28.26s frame=3384 |
| outcome | 收尾完成 → **Advance（code=1）** | Advance（code=1） | Advance |
| 跳章 | w101=104 → **0140.scn（IDS0104）** → 9999.scn（IDS2000） | 同左 | 同左 |
| `[SLG-WE670] setup（默认可玩流程真实对）` | 有 | 有 | 有 |
| WE670 火控门打开 | t=25.05s f=2974（最短距 3995.86） | t=25.05s f=3002（3998.23） | — |
| WE670 FIRE | **6 发**：25.10s f=2978（shot 0,1,2）、27.11s f=3206（shot 3,4,5） | **6 发**：25.11s f=3009、27.21s f=3257 | **6 发**（FIRE 行计数） |
| WE670 HIT / KILL | **0 / 0** | **0 / 0** | **0 / 0** |
| WE670 EXPIRE | 3 发 `end=range` @27.77s f=3286 | 3 发 `end=range` @27.77s f=3324 | 3 发 |
| `We670Fire×N / We670Hit×N` | **2 条 drain，各 `We670Fire×3 We670Hit×0`** → 累计 **Fire 6 / Hit 0** | 同左 | 同左（`We670Hit×0` 出现 2 次） |
| MU101 最终 HP | **5000**（setup 5000/5000；0 HIT、0 KILL） | 5000 | 5000 |

run1 关键原文（`_tmp/nom260/run1/stdout.log`）：

```
[SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.750 防 0.20→0.500
[SLG-WE670] setup（默认可玩流程真实对）：MU201 槽0 真实 WE670「电磁轨道炮」还击 MU101｜…｜MU101 HP 5000/5000 → 需 23 发击毁（ceil(max/225，**未调数值**）｜4751E0：raw=225.000 → dmg=225（与 preview 逐项同源）｜…
[SLG] [M2-0x1002 t=25.27s] MU101 光束槽0发射（sub_451E30）→ MU201「巴莫尔级巡洋舰」：距离3997.1∈(1000,4000)，…预计命中伤害 raw=30000.00000→30000…
[SLG] [M2-0x1002 t=28.28s] MU101 光束槽0命中 MU201「巴莫尔级巡洋舰」：HP 30000→0，伤害 30000（raw=30000.00000 = (SP倍率1.00+1)×基数20000×攻击0.75 − (目标SP倍率0.00+1)×防御0.00×装甲0；距离2628.7∈(1000,4000)；飞行3.007s≥Q+760×0.001 3.000s；当前燃料9760；SP 0，倍率1.00）
[SLG] [M1 开发占位] mp01_1_1.tbl 判定 code=1（全歼敌军舰队（#200，敌方存活数 == 0））@t=28.28s frame=3344 → 0.6s 收尾
[SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → Advance（code=1）
  [退出] \Exit(2) SLG 快照 → 章节推进：w101=104 → 0140.scn → 场景 IDS0104
  [跳转] → IDS0104（0140.scn）
  [跳转] → IDS2000（9999.scn）
[adv-slg] ✓ m1_advance：跳转台账含 IDS0104=true（期望 true）| 当前 script=9999.scn | EF存活=0 | slg=false
[adv-slg] 断言 5/5 通过；帧数 3894；截图 2 张；最终阶段 Done
[adv-slg] PASS：真实 AdvScene→SLG→M 预览→返回 M1→默认 M1 Advance→0140.scn 全链路通过（exit 0；仅 debug-tools 自测）
```

> 注：末行 PASS 文案里的「M 预览→返回 M1」是三条路线共用的固定文案（`advslg.rs`）；`--no-m` 实际**没有按 M、没有装载 preview**
> （日志开头有 `[adv-slg] --no-m：不按 M，直接走默认 M1 占位（对照组路径）`）。文案未改（不改生产代码）。

### 2.1 如实纠正：WE670 实发 **6 发**（2 轮 × 3 管），不是 3 发

* 本轮 run1/run2 与 lead 的 `_tmp/v99_nom.log` 都是：`^\[SLG-WE670 t=.* FIRE\]` **6 行**、`HIT` **0 行**、`EXPIRE` **3 行**、`KILL` **0 行**；
  `[SLG-WE670-SFX] drain:` 有 **2 条**，每条都是 `We670Fire×3 We670Hit×0`（`plan` 是**每 tick** 计数，`audio/slg_sfx.rs:864-872`，不是累计值）。
* 两轮：第一轮 25.10s（shot 0,1,2）→ 27.77s 三发 `EXPIRE end=range`（提前量打空，与 fresh 同因）；
  第二轮 27.11s（shot 3,4,5）→ 发射时 MU201 还活着，弹体飞到约 28.69s 才到命中时刻，但 MU201 已在 **28.28s** 被 `0x1002` 击毁，
  之后日志没有任何这 3 发的 HIT/EXPIRE 行（未结算）。
* 第三轮（fresh 里 29.11s）在成长档根本来不及发：MU201 28.28s 就死了。
* 所以「还击 0 命中」成立；但「3 发」是只读了最后一条 drain 的误读，**实际开火 6 发**。回归断言按累计 6 发 / 0 中写。

### 2.2 MU101 最终 HP

日志**没有**直接打印终局 MU101 HP。可核证据链：setup 行写明 `MU101 HP 5000/5000`；全日志 `[SLG-WE670 t=… HIT]` 0 行、
`KILL` 0 行、无任何 `MU101 HP …→…` 扣血行；MU101 的 HP 只有 WE670 会扣（docs/258 §2.2）→ 终局仍 **5000**，存活。
（对比 fresh：`5000→4655→4310`，两发 345 命中。）

### 2.3 截图

| 图 | run1 | run2 | lead v99 |
|---|---|---|---|
| `advslg_slot0_01_slg_waiting.png` | `EDA8032D250E1E8E` | `EDA8032D250E1E8E` | `EDA8032D250E1E8E` |
| `advslg_slot0_07_back_to_adv.png` | `0DFD3F6CA49A4948` | `8DAB483BDA27BB6B` | `0DFD3F6CA49A4948` |

（SHA256 前 16 位。）01 稳定；**07 随实时 dt 抖动**（回归重跑又得到 `0DFD3F6CA49A4948`），所以回归**只断 2 张 + 文件名，不断哈希**。
已用 `read_image` 目视：01 是真实 3D + HUD 的 SLG 等待态（AW 6/6、EF 13/13、时间 015:00.00、M1 占位横幅）；
07 是跳章后 ADV 新章首屏（「巡洋舰·舰桥」）。均为 640×480。

## 3. 为什么 adv 流程是 attack 0.75（fresh 0.35 vs 成长 0.75）

### 3.1 读入点 / 字段（代码）

| 步 | 位置 | 说明 |
|---|---|---|
| ① 读档 | `apps/desktop/src/modes/adv/progress.rs:171-206` / `adv_driver.rs:1425-1434` `seed_from_progress` | `GAP0` 尾部 `ProgressTrailer` 的 6×48B `records` → `SaveMirror.trailer_records` |
| ② 写回 VM | `adv_driver.rs:2169-2174` `restore_save_mirror` → `vm_bindings()`（`:1460-1495`） | `w027..w095` ↔ 6×48B 记录；`w038..w048` = `records[1]` 的 11 个 dword（映射表 `FIELDS=[0,2,1,3,5,4,6,7,9,10,11]`） |
| ③ 进入 SLG | `apps/desktop/src/modes/adv/mod.rs:3956` `start_slg`；`:3971-3974` | `let records = self.driver.save_mirror().trailer_records; slg.apply_save_pilot_growth(&records);` |
| ④ 合并 | `modes/slg/scene.rs:5046-5052` → `rules.rs:293-301` `apply_save_growth` → `rules.rs:157-165` `growth_axes` / `:169-179` `merge_pilot_coeff` | `g = 机师 #14 - 1`（MU101 `#14=2` → **g=1**）；`a5 = clamp(records[g].dword7 @+28, -2, 2)`；`a6 = clamp(records[g].dword1 @+4, 0, 20)`；`val = clamp01(0.5*(base + a6*0.01 + TABLE_A[a5+2]))`，`TABLE_A=[-0.8,-0.4,0,0.4,0.8]` |
| ⑤ 日志 | `adv/mod.rs:3977-3980` | `[SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.750 防 0.20→0.500`（本次 run1/run2 原文） |
| fresh 路径 | `SlgScene::start` 直连（`--debug slg` 沙箱）无存档上下文 → `CombatStats::new`（`rules.rs:244-290`）按 `a5=a6=0` 合并 | 0.5×0.70=**0.35**、0.5×0.20=**0.10**（docs/192 §1.1、§2.1） |

### 3.2 0.75 的成长值从哪来（ADV 脚本在 \Exit(2) 之前写入）

* **磁盘上的 `ga01.sav`**（`Z0` inflate 后 `GAP0` 62385 B，trailer version=3 / blob_len=92 / count=6 / elem_size=48）：
  `records[1].dword1 = 0`、`records[1].dword7 = 0`（`records[1]` 的 12 个 dword：`0,0,100,0xFFFFFFFE,0,80,0,0,0,0,0,0`）。
  → 若只按磁盘记录算，a5=0、a6=0 → 0.35 / 0.10。**所以 0.75 不是直接从磁盘 dword7 读出来的。**
* **读档续播**：`var2` 续播点 `0130.scn @ 2473`（日志 `[读档续播] var2 续播点：0130.scn @ 字节偏移 2473`；docs/242 §1.4）。
  `0130.scn` 第 178 行 `<9998->IDS3100` 内联 `9998.scn` 的逻辑块（只读解包、GBK 解码，用 `tools/find_dialog_scripts.py` 的 `iter_entries/z0_decompress/filehash`，不落盘）。
* **`9998.scn` 第 1–28 行 `IDS3100`**（原文节选）：
  ```
  IDS3100:{
  <9998->IDS3000
  w004 = w030
  w005 = 3 / w006 = 1 / w007 = -2 / w008 = -3
  <9998->IDS3001
  w034 = w013
  <9998->IDS3000
  w004 = w041
  w005 = 3 / w006 = 0 / w007 = -3 / w008 = -4
  <9998->IDS3001
  w045 = w013
  w056 = 0
  …
  ```
  `IDS3001`（`9998.scn:1524-1561`）按 `w004` 与 `w005..w008` 的阈值给 `w013` 分档（`w004>=w005 → 2`，`>=w006 → 1`，…）。
* **本档取值**（按脚本分档规则推演，与实测合并值 0.75/0.50 吻合）：`w041` = `records[1].dword3` = **0xFFFFFFFE**；
  `vm_bindings` 用 `u32 as i64` → `w041 = 4294967294`；`IDS3100` 以 `w004=w041`、`w005=3` 调 `IDS3001` → `w013=2` → **`w045 = 2`**。
* **`w045` 的落点**：`SaveMirror::apply_write`（`adv_driver.rs:1318-1365`）中 `w045`（组 1，`j=7`）→ `record_put(1, 7, a3)`，
  即 **`records[1].dword7 (+28) = 2`**；`w040`（`j=2` → `records[1].dword1`）未被该脚本改写，仍 0 → **a6=0**。
  下一次 `advance()` 末尾 `sync_save_mirror` 把赋值落进镜像；随后 `\Exit(2)`（`0130.scn:181`）→ `start_slg` 读到的就是 `records[1].dword7=2`。
* **合并结果**：a5=2 → `TABLE_A[4]=0.8`；`0.5*(0.70+0+0.8)=0.75`；`0.5*(0.20+0+0.8)=0.50` —— 与实测日志逐位吻合。

> 结论：**0.75 是「当前存档数据 + 进战前 ADV 脚本（9998.scn IDS3100/IDS3001）现场算出的成长分档」**，
> 不是常量、不是数值调整，也不是磁盘上已存的 dword7。

### 3.3 0.75 如何变成「一发 30000 秒杀」

`raw = (SP倍率+1) × 基数20000 × 攻击0.75 − (目标SP倍率+1)×防御0.00×装甲0 = 2×20000×0.75 = 30000` → 截断 30000。
MU201 HP 30000 → 30000−30000=0 → **一击击毁 @t≈28.27–28.28s**（frame 3344/3381/3384/3342，随 dt 抖动）。
槽 1 虽在 26.27s 触发，但 3.0s 飞行要到 ~29.27s 才结算，MU201 已死 → 未命中（日志无槽1命中行）。

### 3.4 fresh vs 成长对照

| 项 | fresh：`--debug slg --payload 0x0111 --auto confirm`（无存档上下文） | 成长：`--debug adv-slg --no-m`（ga01.sav + 9998.scn） |
|---|---|---|
| records[1] | 零记录（`CombatStats::new` 默认 a5=0,a6=0） | 进战后 `dword7=2`、`dword1=0` → a5=2,a6=0 |
| MU101 攻击 | **0.35** | **0.75** |
| MU101 防御 | 0.10 | **0.50** |
| 0x1002 槽0 raw / 伤害 | 13999.99976 → **13999** | **30000.00000 → 30000** |
| 槽0 命中 | t=28.31s：HP 30000→**16001** | t=28.27–28.28s：HP 30000→**0**（击毁） |
| 槽1 | t=29.32s：HP 16001→0，伤害 16001（击毁） | 未结算（MU201 已死） |
| MU201 死亡 | **t=29.32s**（槽1，frame 1767） | **t≈28.27–28.28s**（槽0，frame 3344/3381/3384/3342） |
| 判定 / outcome | code=1 @29.32s → Advance | code=1 @28.27–28.28s → Advance |
| WE670 单发 raw → dmg | **345** → 345（T+980=0.10） | **225** → 225（T+980=0.50；setup 原文） |
| WE670 发弹 | **9 发**（3 轮 × 3 管：25.11 / 27.11 / 29.11s） | **6 发**（2 轮 × 3 管：25.10–25.11 / 27.10–27.21s；第 3 轮来不及） |
| WE670 命中 | **2 发**（shot 3 / shot 5 @28.69s，各 345） | **0 发**（`We670Hit×0`） |
| MU101 HP | 5000 → **4655** → **4310** | **5000**（无 HIT/KILL） |
| frames（参考） | 1806 | 3894 / 3921 / 3896 / 3946（抖动） |
| 证据 | `_tmp/m2_selftest/default.log`（本次 release 复跑）、docs/258 §3 | 本文 §2、`_tmp/nom260/run{1,2}/stdout.log` |

### 3.5 附带发现：WE670 单发在成长档是 225（不是 345）

成长不只抬了 MU101 的攻击，也把它的**防御**从 0.10 抬到 0.50，直接进入 `4751E0` 的目标项：
`raw = ((A+564+1)*500*A+988 − (T+564+1)*100*T+980) * (A+964+1) * v53`
= `(1*500*0.50 − 2*100*0.50) * 1.5 * 1.0 = (250−100)*1.5 = 225`（fresh：`(250−20)*1.5=345`）。
setup 行原文 `MU101 HP 5000/5000 → 需 23 发击毁（ceil(max/225…）｜4751E0：raw=225.000 → dmg=225` 与之一致。
这进一步说明「0 命中」与伤害数值无关（就算命中，也是 225/发），纯粹是 **MU201 活不到 WE670 命中时刻**。

### 3.6 待核（本轮不改，交 lead 决定是否另立取证）

> **（docs/261 已结案，2026-12-25）**：已核实原版 VM 按 **i32 有符号**读 `w041`（−2）并用 32 位有符号比较
> （`sub_41EB20` `setle/setge`）；Rust `u32 as i64` 零扩展是 bug，已在 `vm_bindings` 修为 `as i32 as i64`。
> 修后成长回到 0.35/0.10、槽0+槽1 两发击毁、WE670 9 发 2 中、MU101 HP 5000→4655→4310。
> 下文「0.75 / 一发 30000 / We670Hit×0」是**修前旧 release 的实测记录**，保留作历史对照。

`w041`（`records[1].dword3`）磁盘值是 `0xFFFFFFFE`。Rust 侧 `vm_bindings` 用 `u32 as i64` → **4294967294**，于是
`w004 >= w005(3)` 成立 → `w013=2` → `w045=2` → a5=2 → 0.75。若原版 VM 把该 dword 按 **i32 有符号**读成 −2，
则 `−2 >= 3` 不成立、分档会落到 0 → a5=0 → 0.35。**本轮只核实 Rust 实机链路「为何是 0.75」**，没有核对原版
`sub_41C920` 读回 w 变量时是否符号扩展；也没有改任何代码。如果 lead 认为这是移植问题，应另开一轮取证/修复，
不应通过改 verify 断言或调数值来掩盖。

## 4. 纳入回归覆盖（目标①：命令自测工具）

### 4.1 改了什么

`tools/verify/check_slg_m2_beam.py`：在 `main()` 末尾新增第 4 个 case `advslg_no_m`（原 3 个 case 与 45 条断言**原样保留**；
只把进度打印 `[1/3]..[3/3]` 改成 `[1/4]..[4/4]`、docstring 补第 4 条路线、`import re`）：

```python
rc, log, h = run_case("advslg_no_m", ["--debug", "adv-slg", "--no-m", "--max-frames", "20000"])
```

`check_slg_gate.py` **未改**：它的第 1 个 stage `slg_m2_beam_selftest` 调用的就是 `check_slg_m2_beam.py`，
所以新 case 自动进入 gate（stage 数仍 8；只是 stage 1 多跑 ~35s）。也可把 `advslg_no_m` 单列为第 9 个 stage，
本轮没这样做（避免改 gate 结构）。

### 4.2 新增的 14 条断言（`must`）

| # | 断言 |
|---|---|
| 1 | 退出码 == 0 |
| 2 | 日志含 `断言 5/5 通过` |
| 3 | 日志含 `最终阶段 Done` |
| 4 | 日志含 `[adv-slg] PASS：真实 AdvScene→SLG` |
| 5 | 日志含 `判定 code=1` 且 `收尾完成 → Advance（code=1）` |
| 6 | 成长日志原文 `[SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.750 防 0.20→0.500` |
| 7 | `MU101 光束槽0命中 MU201` + `HP 30000→0，伤害 30000` + `攻击0.75` |
| 8 | `跳转台账含 IDS0104=true` 且 `0140.scn` |
| 9 | `[SLG-WE670] setup（默认可玩流程真实对）` |
| 10 | 日志含 `We670Hit×0` |
| 11 | `Σ We670Fire×N == 6`（2 轮 × 3 管，证明没有压制火力） |
| 12 | `Σ We670Hit×N == 0` |
| 13 | 无 `^\[SLG-WE670 t=.* HIT\]` 行（0 命中） |
| 14 | 截图恰 2 张且文件名为 `advslg_slot0_01_slg_waiting.png` / `advslg_slot0_07_back_to_adv.png` |

**不断言**：frames 具体数字、判定帧号、命中/发射的具体秒数、截图哈希（07 会抖）。既有 45 条断言一字未改（不放宽）。

### 4.3 实测

`check_slg_m2_beam.py`：**通过断言 59，失败 0**（45 → 59，+14；exit 0）。新 case 在两次独立重跑中均通过：
首次 `_tmp/nom260/beam_after.log`（frames 3946）、gate 重跑 `_tmp/m2_selftest/advslg_no_m.log`（frames 3896）。
日志副本：`_tmp/nom260/advslg_no_m_gate.log`。

## 5. 回归结果（最终 release `69D068A0…`，未重编）

| 项 | 结果 |
|---|---|
| `check_slg_m2_beam.py` | **59 通过 / 0 失败**（exit 0；含新 case 4） |
| `check_slg_hud.py` | **102 通过 / 0 失败**（exit 0；163.7s） |
| `check_slg_gate.py` | **7 PASS / 1 FAIL**：`slg_m2_beam_selftest` PASS（59/0，含新 case）、`slg_hud_selftest` PASS（102/0）、`input_audit` PASS（11）、`hud_fade_unit` PASS（1）、`hud_unit` PASS（8）、`rat_clock_unit` PASS（1）、`third_direction` PASS；**`behavior_evidence` FAIL（预存，见下）** |
| `cargo test -p desktop --bin desktop --offline` | **1843 passed / 0 failed / 10 ignored**（136.9s；与基线一致，未减少） |
| `cargo check --no-default-features --offline` | **exit 0**（绿） |

### 5.1 `behavior_evidence` 失败是 HEAD 上预存的台账漂移（与本次改动无关，未修）

`_tmp/slg_gate/behavior_evidence.log`：**17 passed / 4 failed**（`ledger_matches_head`、`behavior_locations_are_real`、
`non_behavior_sites_are_real`、`scanned_sites_are_all_registered`）。第一条原文：

```
台账基准是 `375e595`，当前 HEAD 是 `22fb85d`，两者之间有 **2 个代码文件变了**：
  · apps/desktop/src/modes/adv/mod.rs
  · apps/desktop/src/modes/debug/advslg.rs
```

即 HEAD（docs/259 的 commit，14:25）改了 `adv/mod.rs`（+41）与 `debug/advslg.rs`（+261），但没有同步
`apps/desktop/tests/behavior_evidence.rs` 的 `LEDGER_BASELINE_COMMIT` 与行号（`git show --stat HEAD` 只含这 2 个 .rs + docs/259）。
旁证：本 session 之前 13:38 的 `_tmp/gate_r97b.log` 还是 8/8（当时 HEAD 更早）；本轮工作树起始干净、HEAD=22fb85d 时就已如此。
本轮改动只有 `tools/verify/check_slg_m2_beam.py`（Python，`behavior_evidence` 不读它）与本文；**没有修台账**
（超出「只改 verify 脚本」范围，且 remap 是独立的大改）。因此 gate 本轮为 **7/8**，不是 8/8；`slg_m2_beam_selftest`
这一 stage（含 `advslg_no_m`）与 HUD stage 都是 PASS。

## 6. 未改数值声明

* 没有改 `apps/desktop/src/**`、`crates/**` 任何一行；没有改 release（未重编，仍是 14:05:18 / `69D068A0…` / 10,854,400 B）。
* 没有调攻击/防御/HP/伤害/冷却/射程/standoff；没有压制 WE670（实测仍开火 6 发）；没有放宽既有断言。
* 回归只是**如实记录**真值：成长档 0.75 → 30000 一发击毁 → `We670Hit×0`；fresh 沙盒仍 0.35 → 13999/16001 两发。
* `git status`：仅 `M tools/verify/check_slg_m2_beam.py` + 新增 `docs/260-…md`（未 commit/push）。

## 7. 限制（必须如实读）

1. `--no-m` 是**真实可玩流程的对照组**，不是主回归 gate 的独立 stage：它现在在 gate 的 stage 1（`check_slg_m2_beam.py`）里跑，
   gate 仍是 8 个 stage；如果以后 gate 时长吃紧，可考虑拆成单独 stage。
2. 该 case 依赖 `GA_SAVE_DIR`（默认 `D:\ga`）下的 `ga01.sav`（1431 B，var2 → `0130.scn @2473`）与真实 `9998.scn/0130.scn` 数据；
   换档/换数据后 0.75、30000、6 发 0 中这些断言可能（应该）变红——这是有意的钉住，不是通用断言。
3. 0.75 来自 **ADV 脚本现场分档**（`w045=w013`），不是磁盘 `records[1].dword7` 直读；见 §3.2、§3.6。
4. MU101 终局 HP 是「setup 5000 + 0 HIT/KILL」推断，日志没有终局 HP 直印。
5. 截图只钉数量/文件名，不钉 07 哈希；07 随真实 dt 抖动。
6. 只验证 `debug-tools` 默认特性 release；`--no-default-features` 无 `adv-slg`/真实对，不在范围。
7. `--realjudge` 与 `--no-m` 互斥仅做了命令行实测（exit 1 / stderr 文案），未改任何解析逻辑。

## 8. 证据文件

| 文件 | 内容 |
|---|---|
| `_tmp/nom260/run1/stdout.log`、`run2/stdout.log` | 两次 `--no-m` 完整日志（stderr 空） |
| `_tmp/nom260/run1/shots/`、`run2/shots/` | 两次截图（各 2 张） |
| `_tmp/nom260/both_stderr.log` | `--no-m --realjudge` 的 exit 1 原文 |
| `_tmp/nom260/beam_after.log` | 改脚本后首次 `check_slg_m2_beam.py`（59/0） |
| `_tmp/nom260/advslg_no_m_gate.log` | gate 重跑时新 case 的日志副本（frames 3896） |
| `_tmp/nom260/hud_after.log` | `check_slg_hud.py`（102/0） |
| `_tmp/nom260/gate_after.log` | `check_slg_gate.py`（7/8，behavior_evidence 预存红） |
| `_tmp/nom260/cargo_test_desktop.log` | `cargo test -p desktop --bin desktop --offline`（1843/0/10） |
| `_tmp/nom260/cargo_check_nodefault.log` | `cargo check --no-default-features --offline`（exit 0） |
| `_tmp/slg_gate/*.log` | gate 各 stage 原始日志（本轮） |
| `_tmp/m2_selftest/advslg_no_m.log` | 新 case 的日志（gate 重跑，frames 3896） |
| `_tmp/m2_selftest/default.log` | 本次 release 上 fresh 沙盒 0111 的对照日志（0.35 / 13999 / 345 / 9 发 2 中） |
