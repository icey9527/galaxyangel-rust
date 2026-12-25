# SLG 真实化里程碑总账（Round 104）

> 本文件是总览；每一项的取证、日志原文、反汇编依据都在对应的编号文档里。

## 0. 一句话

默认可玩流程（真实 ADV -> \\Exit(2) -> SLG -> 玩家确认 -> 战斗 -> 判定 -> 回写/跳章）里：
**0x0111 的 MU101 <-> MU201 已经是真实战斗**（真实接近机动 + 真实 0x1002 光束 + MU201 槽0 WE670 真实还击）；
**0x0121 的 MU102 -> MU209 是真实的单向 0x1002**。其余单位仍是 M1 占位；真实判定/真结算只在 debug 的 m2realjudge 路线。

## 1. 默认可玩流程（默认构建）里已经真实的

| 项 | 状态 | 证据 |
|---|---|---|
| 真实 3D 场景（真实模型/相机/关键帧动画/背景） | 真实 | docs/186-223 |
| 真实 HUD（SLGF_32 资产/条件/图标 HP 三态/点击…） | 真实 | docs/187..215 |
| 0111 MU101 真实接近机动（真实 489E50 子集、加速度/上限） | 真实 | docs/254 |
| 0111 MU101→MU201 真实 0x1002（槽0 13999 + 槽1 16001 两发击毁） | 真实 | docs/254/257/261 |
| 0111 MU201 槽0 WE670 真实还击（真实骨架/火控门/9 发 2 中，345/发） | 真实 | docs/258/261 |
| 0121 MU102→MU209 真实 0x1002（13999 一发击毁） | 真实 | docs/257 |
| 存档成长（w041 等按原版 32 位有符号读 → 0.350/0.100） | 真实 | docs/261 |
| 成长存档下真实对仍成立（`--no-m`：两发击杀 + WE670 2 中） | 真实 | docs/260/261 |

## 2. 复现命令与期望（release 16:26:45 `4D4C69F0…`，10,854,400 B）

| 路线 | 命令 | 期望 |
|---|---|---|
| fresh 0111 | `target\\release\\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance` | exit 0；`PASS outcome=Some(Advance) phase=Done frames=1806 shots=5`；WE670 setup + 9 FIRE / 2 HIT（shot3、shot5 @28.69s 各 345）；MU101 HP 5000→4655→4310；MU201 被槽1 16001 击毁 @29.32s；五图 `01 E66A19EBB786A1DA / 02 62D46DAD91007D16 / 03 C195789FE8361E55 / 04 EDC8BC7EB2E41062 / 05 B1215782AC158322` |
| 0121 | `--debug slg --payload 0x0121 --auto confirm --expect result` | exit 0；`Result`；frames 2983、shots 7；无 WE670；MU102→MU209 一发击毁 |
| 真实 ADV→默认 SLG | `--debug adv-slg --no-m --max-frames 20000` | exit 0、内置断言 5/5；成长 0.70→0.350 / 0.20→0.100；槽0 13999 @28.28s → 槽1 16001 @29.28s 击毁；WE670 9 FIRE / 2 HIT；MU101 5000→4655→4310；跳 `0140.scn` |
| 真实战斗+真实判定 | `--debug adv-slg --realjudge` | exit 0、5/5；`m2realjudge 判定：code=1 win=Some(true) @~51.37s`；真回写 `blob[19]+750 / blob[21]+6`；跳 `0140.scn`（IDS0104） |
| 门禁 | `F:\\python311\\python.exe tools\\verify\\check_slg_gate.py`（`PYTHONIOENCODING=utf-8`） | 8/8 PASS（其中 `check_slg_m2_beam.py` 72 断言、`check_slg_hud.py` 102 断言） |
| 单测 | `cargo test --offline -p desktop --bin desktop` | 1844 passed / 0 failed / 10 ignored |

## 3. 仍是 M1 占位的（诚实清单）

- **0111**：除 MU101 / MU201 外的 17 个单位（5 AW + 12 EF）——移动、开火、伤害仍是 M1 占位（`ceil(max_hp / shots_to_kill)`）。
- **0121**：除 MU102 / MU209 外的 19 个单位仍是占位；**0121 没有 WE670 还击**（docs/262 已核实不可行：四艘 UN2107 在占位战 1.01/2.51/3.51/1.01s 全灭，且 MU102 开火时最近炮塔→球面 13300 ≫ WE670 max_range 4000）。
- **判定**：默认局仍是 M1 七条（`M1_ENABLE_EXTRA_CODES = false`；code 2/3/4 未启用，code 4 未实现）。真实判定 / 真 finalize / 真回写只在 `m2realjudge` / `m2realjudgeloss` 两个 debug cam-script 与 `--realjudge` 路线。
- **slg-real 独立形态**：`cargo build --release --no-default-features --features slg-real` 编译通过（9,809,920 B `1685FE03…`，静态含 `[SLG-REAL] 默认可玩流程真实对已接通` / `[SLG-WE670] setup`，不含 `--cam-script` / `m2realjudge`），但**只到编译级**（无 debug CLI 入口，未运行级验证）；`--tests` 在该形态下仍编不过（50 errors）。
- **rt-vm**：变量与运算仍是 i64（原版 32 位回绕的其它潜在差异未动；本轮只修了读存档记录进 VM 的符号扩展边界）。

## 4. 这次会话（Round 96–103）大事记

| Round | 提交 | 内容 |
|---|---|---|
| 97 | `375e595` / `3d6b39f` / `ca64523` | docs/258：默认局 0111 接 WE670 真实还击（EfReturnFireDrive 抽取 + standoff 2500 + 火控门）；`hud_hp_probe` 豁免两个 HUD 三态探针 |
| 98 | `22fb85d` | docs/259：修 adv-slg `--realjudge --loss` 高倍 time-scale 观测窗假 FAIL（出栈快照 + 同帧出栈转阶段 + 04 门控）→ 64× 6/6 PASS |
| 99 | `7ebfaf2` / `511ddd7` | docs/260：核实 `--no-m` 路线，发现成长存档下 WE670 0 命中；纳入回归（case 4） |
| 100 | `0edaa63` / `39b5a62` | docs/261：修 w041 符号扩展 bug（原版 `sub_41DEF0` 读 32 位、`sub_41EB20` 有符号比较）→ 成长回 0.35，真实流程 WE670 9 发 2 中 |
| 101 | `499d397` | docs/262：0121 WE670 还击不可行（只写文档，不改代码） |
| 102 | `c7f22ca` / `a00c96c` | docs/263：18 处 cfg 门 `debug-tools` → `slg-real`，独立发布形态编译通过 |
| 103 | `9c88b0a` | 把 `adv-slg --realjudge` 纳入回归（beam 第 5 个 case，61→72 断言） |

## 5. 证据索引（本轮相关）

- 253 调研（真实战斗接入默认可玩流程的可行路径）
- 254 默认流程真实对 MU101→MU201（第一对真实）
- 255 默认局 WE670 还击尝试（discarded；其中的诊断后来被 258 纠错）
- 256 / 257 per-payload 表泛化 + 0121 改接 MU102→MU209
- 258 默认局 WE670 还击（EfReturnFireDrive / standoff 2500 / 火控门 / HP 诊断）
- 259 adv-slg `--loss` 高倍 time-scale 观测窗修复
- 260 `--no-m` 流程核实（成长存档下 WE670 0 命中）
- 261 w041 存档 dword 符号扩展核实与成长修复
- 262 0121 的 WE670 还击不可行
- 263 slg-real 独立发布形态编译通过

## 6. 版本

- HEAD `9c88b0a`（main，已推）；工作树干净
- release `target\\release\\desktop.exe`：`2026-12-25 16:26:45`，10,854,400 B，SHA256 `4D4C69F0835202081A5AD7DBD136BB75AB71093D330A5334FD012CEEC42C7C6A`
- `check_slg_gate.py` 8/8 PASS；`cargo test` 1844 passed / 10 ignored

## 7. 建议的下一步（按价值）

1. **真实判定接进默认局**：先把 code 4（到达点取胜）实现出来（docs/250 D7），再谈 `M1_ENABLE_EXTRA_CODES`。
2. **把 WE200 / WE202 真实火控接进默认可玩流程**（目前只在 `--realjudge` 路线）。
3. 更多单位的真实武器子集（UN2107 的 WE670 在 0121 已证不可行；UN1002 的 WE200 等是候选）。
4. slg-real-only 形态的运行级验证（需要一个非 debug 的驱动入口，或接受只编译级）。
5. rt-vm 32 位运算回绕等其它语义差异。


---

## 8. Round 105–106 追加（2026-12-25 晚）

### 8.1 Round 105：MU101 的 WE200 机关炮 + WE202 中型导弹 真实火控接进默认局（docs/265）

- 默认局 0111 的 MU101 现在**三项真实武器都在打**：0x1002 光束槽0/槽1 + **WE200 槽0 机关炮** + **WE202 槽3 中型导弹**。
- 实测（release 18:01:28，10,904,576 B，`A1B6741C…`）：
  - WE200 **21 发 13 中 × 315 = 4095**（13 发全 `hpApplied=true`）；WE202 LAUNCH 1 枚 0 中。
  - MU201 HP：30000 →(WE200×4) **28740** →(槽0 13999) **14741** →(WE200×9) **11906** →(槽1 11906) **0**；仍 29.32s f=1767 被 0x1002 槽1 击毁，Advance / 1806 帧 / shots=5。
  - WE670 还击仍 9 发 2 中，MU101 5000→4655→4310；MU101 fuel 9684/9654。
  - 五图：01/02/03 不变；**04 `54D93D195E9C9AAD`**、**05 `2241F28C4B424F14`**（docs/258 时的 04/05 已被取代）。
  - 0121 不受影响（2983 帧 / 7 图同哈希 / 无 WE20x setup）。
  - `adv-slg --no-m` 5/5（WE200 21 发，命中 12 或 13——真实 dt 抖动；槽1 伤害 12221 或 11906）；`--realjudge` 5/5（code=1 win=true @51.448s，+750/+6）。
  - `cargo test` **1846 passed / 10 ignored**；`check_slg_m2_beam.py` **97 断言**（adv 路线改成数据驱动：`HIT ≥ 12`、槽1 伤害 == 槽1 前 HP、`30000 − 13999 − HIT数×315 − 槽1前HP == 0`）；`check_slg_hud.py` 102/0（16 条 04/05 哈希重钉）；gate 8/8。
  - 提交：`19eb5a6`（实现）→ `78d2662`（台账）→ `98a2b61`（抖动断言 + docs/265）。

### 8.2 Round 106：打开 `M1_ENABLE_EXTRA_CODES`（真实判定 code 2/3）的评估 —— 回滚，保持 false（docs/266）

- 0121 的 `target_list() = ["MU201"]`（`#202=MU201`，其余空）；`#201=ON` → 规则层 code 2 激活。0111 `#201=OFF` → 开不开一样（逐项同基线）。
- 开=true 实测：0121 **code=2 @3.01s f188**（原 code=1 @46.71s f2810），**361 帧/6 图**；MU102 的 0x1002 光束 **0 行**（MU201 于 f188 被 M1 占位伤害击毁 → 此时 MU209 仍活 → code 2 成立），**唯一真实对从未开火**。
- docs/250 只证规则层原版 0121 激活 code 2，**没有原版 0121 实跑 code/时刻证据**；M1 用 `alive`（HP 归 0 当帧）而非原版活链移除（D2）、缺 D5 分支 → 3.01s 是占位击杀驱动，不能宣称更真。
- 开=true 破 4 条单测 + beam 1 条（0121 resting 图 `BCD1…`）+ gate 7/8 → **回滚保持 `M1_ENABLE_EXTRA_CODES=false`**。
- 回滚后重建 release：**19:40:38，10,904,576 B，`4C8278D0…`**（源码同 HEAD）；`cargo test` 1846 passed / 10 ignored；gate 8/8；0111/0121 重跑逐项等于基线。提交 `fe76b34`（docs/266）。

### 8.3 更新后的状态

- **HEAD `fe76b34`**（main，已推）；工作树干净；release `2026-12-25 19:40:38`，10,904,576 B，`4C8278D0…`
- 默认局已真实：0111 的 MU101 ↔ MU201（真实机动 + 0x1002 槽0/槽1 + WE200 槽0 + WE202 槽3 + MU201 槽0 WE670 还击）；0121 的 MU102 → MU209 真实 0x1002。
- 仍占位：0111 其余 17 单位 / 0121 其余 19 单位；默认局 judge 的 code 2/3 未启用（本轮评估）、code 4 未实现；D1–D6 口径差仍在；slg-real-only 只到编译级；rt-vm 仍是 i64。


### 8.4 Round 108：0121 的 MU102 接 WE200/WE202 试验 —— 不可行（docs/267）

- 0121 的 MU102 是 UN1002 功夫战机（同 0111 的 MU101），UN 级武器槽：槽0 WE200、槽3 WE202，模型 ou03A_frame.x。
- 加表项 `(0x0121, "MU102", "MU209")` 后 WE200/WE202 setup 均成功，但 **0 FIRE / 0 LAUNCH / 0 HIT**（0x1002 不变、2983 帧 / 7 图同哈希）。
- 三重真值门：① `aw_state` 恒 0（0121 standoff=None，在 0x1002 距离门首帧 d=3991.3 就冻结，从未在 dist<4000 下跑 tick_489e50）；② WE200 真实射程门 [300,3500]，实测 turret→target.pos = 3990.97；③ WE202 类掩码 CL12→位值 8 & 0x04 = 0 → ClassMask 拒。
- 不改真值就没有开火路径 → 回滚，未改单测/脚本/断言。提交 `966aa82`（docs/267）。
- 回滚后重建 release：`20:12:45`，10,904,576 B，`394F9F32…`（源码同 HEAD）；09:xx 起在最终二进制上重跑 `check_slg_gate.py` **8/8 PASS**。


### 8.5 Round 111–113（新 goal）：真实判定补完 + 口径差

- **Round 111（docs/268，只写文档）**：code 4「到达点取胜」原版取证。语义：门 `#211 ON && ctx+744!=0 && ctx+8==-1`；名单 `ctx+7576+8i` ← STAGE `#212..#219`；存活门 `float[u+1192]<=0`（死亡计时）；几何 `mid=(P[a]+P[c])*0.5`、`d=normalize(mid−u.pos)`、要求 `dot(d,N[k])>0` 对所有四边形成立。**更正 docs/250/174**：`dot ≤ 0` 是整条放弃（不是命中）。数据源 STAGE `#82` → `hgXX_Y_Z.x`。5 张依赖图 payload：0x0411 / 0x0521 / 0x0711 / 0x0912 / 0x1111。未证：`lstrcmpA` 网格名失配 → 原版 `ctx+744` 可能恒 0（code 4 或为死代码）。
- **Round 112（docs/269）**：**落地 code 4** —— `crates/fmt-x/src/arrival.rs`（`ArrivalMesh`、`parse_arrival_mesh`、`edge_dots/contains`、`normalize3`）+ `StageRules.arrival_mus`（`#212..#219`）+ `check_arrival()`（照原版顺序，含「整条放弃」语义）+ `load_arrival_mesh()` + **独立开关 `M1_ENABLE_ARRIVAL_CODE4 = false`**。单测 +4 → 1850 passed。真机 code=4 未做（payload 白名单被单测钉死、开关默认关、5 图出生点全在区域外）。提交 `7286a33` → `e89f95b`。
- **Round 113（docs/270）**：修 docs/250 的 **D1 / D3 / D5** 口径差 —— `sub_431d30_is_true()` 精确 YES/ON/AND（区分大小写不 trim）；`#221` 缺失/空 → 保护名单整块不读；`M1Unit.chain_kind` + code 1 链头 `>0x7F` 直接胜 / code 2 空链分支。单测 +4 → **1854 passed**。0111/0121 行为与哈希未变。提交 `9d5fd17` → `411a4b4`。
- 当前 HEAD `411a4b4`；release `2026-12-25 22:36:38`，10,906,112 B，`A694924A…`；gate 8/8。
- 仍未做：D2（活链成员资格 vs alive，需死亡演出/出链建模）、D4（handle 比对）、D6（code 3 公式，仅 mp03_1_1）、D7 的剩余部分；更多单位真实武器子集（WE100/WE400/WE810/WE821 无取证）。


### 8.6 Round 114–116：更多 AW 武器子集（WE100 切片）

- **Round 115（docs/271，只读侦察）**：WE100 / WE400 / WE810 / WE821 都是 `Wepon1.idx` 的普通 WE### 武器，共用 `479090→479B50→478A80→4748C0→4751E0` 通用链，**都不是 0x1002**。
  - WE100（MU100 幸运星 槽0）：VA1F 普通高速弹，同 WE200 族；威力 150、冷却 0.20s、弹速 2500、射程 500–2000、2 管错峰 0.10s；`ou02A_frame.x` 的 `ou02_Turret_01` / `muzzle01_1,2` 已确认存在 → **最容易先做**。
  - WE810（MU103）：普通高速弹 1500，3 管，威力 500，冷却 2s，射程 1000–4000（`v17=0.20` 非确定）。
  - WE400（MU102）：零弹速即时命中（`+184=0`），威力 2000，冷却 3s，射程 3500–5000，单管。
  - WE821（MU104/105）：MS2F 制导导弹，弹速 300、转向 20°/s、两管错峰 0.33s、冷却 5s、威力 3000。
  - 最大风险：默认局 MU100 初始待机、距 MU201 约 11361 ≫ WE100 射程 2000 → 武器切片与默认局接入必须分两步。
- **Round 116（docs/272）**：**WE100 独立垂直切片** —— `weapon.rs` 新增 WE100 真值 `WeaponProfile` + `WeaponProfile` 的 4 个 FX 字段（`muzzle_ceffect`/`fire_se`/`hit_ceffect`/`hit_se`）；`weapon_shot.rs` 的 `from_profile_candidate` 不再写死 WE670。未改 `scene.rs` / `M1_REAL_AW_WEAPONS` / 默认局。
  - 实测：真 `ou02A_frame.x` 解析出 turret + 两个 muzzle；两发 `raw=150.0 → dmg=150`，合计扣 300（HP 30000→29700）；错峰实测 0.0990002s（=0.10−dt）、冷却 0.20s；射程 499 拒 / 500 过 / 2000 过 / 2001 拒。
  - 单测 +7 → **1861 passed**；三形态 cargo check exit 0；beam 97/0；hud 102/0；gate 8/8；0111/0121 哈希不变。WE100 无 `--debug slg` 入口 → 只能单测观察；`WE100_TYPE_CODE=0x0100` 未证（单测不断言）。
  - 提交 `45fb2a7` → `ffe0044`；release `23:24:21`，10,906,112 B，`E828D33A…`。
- 下一步（未做）：WE100 接默认局（需先有 MU100 的真实接敌/移动驱动）；WE400/WE810/WE821 切片。
