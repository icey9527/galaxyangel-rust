# 285 — Round131：EF 侧机动垂切（UN2107/UN2110 MoveSpec + MF 攻击任务取证 + MU202 默认关只移动实例）

> Round131（goal 第 19 轮）· 子代理 `impl-ef-mobility-slice` · 2026-12-26 17:1x–18:0x（Asia/Tokyo）
> 开工：HEAD=`1b0aee5`，工作树干净；release 基线 `target\release\desktop.exe` 16:34:49，11,120,128 B，
> SHA256 `A52D6BEC4C051CA95D33E04F6AA79BCA01CDFC45140DCC4E8033B73CBFFCBAF2`。
> **零真实鼠标/键盘自动化**（只读文件 / 伪 C / 单测 / 既有日志；release 回归脚本只跑原 exe 自带无输入脚本路线）。
> 不 commit/push。未调任何数值、未放宽任何既有断言。
> 状态：A ✅ / B ✅（一处调用触发为 B 级，见 §B.1-6）/ C ✅（MU202 只移动实例，默认关）/ D 见 §D。

---

## 0. 总览（一句话）

- **A**：`MoveSpec::un2107()`（8/12°/160/3°、12/10°/140/4°、A=25、far=5000、near=1000）与 `MoveSpec::un2110()`（委托 `un1520()`）+
  `un2107_from_world_rows` / `un2110_from_world_rows`（`type_1000=false`，0x2000 类不扣油/不强制刹车）+ 2 条逐字段单测。
- **B**：原版 MF 0x2000 的「攻击」初始任务**就是** `4825E0` case 2（`#111=攻击` 索引 2）→ `sub_489DB0` 68B 攻击任务对象 →
  每帧 `sub_489E50`（47EAA0 L88121）。EF 的 UN2107/UN2110 有完整 `#110..#134`、`#111=攻击`、`#134` 使 `+1440 & 0x80` 置位、
  class 位门通过 → **原版里 MU201/202/206/207 会建攻击任务并走 489E50 的移动/开火链**。我们现有 `tick_489e50` **完全没驱动 EF**
  （只在 AW 实例 + debug 路线调用）；缺口见 §B.3。
- **C**：按 B 可行 → 新增默认关开关 **`M1_ENABLE_MU202_MOVE: bool = false`**：MU202（EF UN2107）→ MU100 的**只移动**实例
  （`MoveSpec::un2107` + `un2107_from_world_rows` + `tick_489e50` + `advance_motion_47eaa0`；无武器/无开火/无伤害）。
  夹具实测：初距 **20769.45** → **f=6158 进 state1（dist=4987.27 < far=5000）** → dist<4000 时仍在 state1（Spare 档 s=140）→
  **f=7868 进 state2 ATTACK-RUN（dist=988.82 < near=1000）**；fuel 恒 30000（0x2000 类不扣油）；MU202/MU100 HP 不变、零发弹。
- **D**：见 §D（全量单测、三形态 check、release 重编、三脚本、默认同哈希）。

---

## A. 阶段 A：`MoveSpec::un2107()` / `un2110()` + 两个 `*_from_world_rows` + 单测

### A.1 真值来源（只读复核）

`_tmp/_dump_unit_ef1.txt` 的键分组 dump 按 `[UN####]` 段重排后，`[UN2107]`/`[UN2110]` 的 `#110..#134` 原文（本轮只读抽取）：

| 键 | UN2107 原文 | UN2110 原文 |
|---|---|---|
| #110 | `'8'` | `'8'` |
| #111 | `'12'` | `'15'` |
| #112 | `'160'` | `'240'` |
| #113 | `'3'` | `'4'` |
| #114 | `'12'` | `'12'` |
| #115 | `'10'` | `'14'` |
| #116 | `'140'` | `'200'` |
| #117 | `'4'` | `'8'` |
| #118 | `'10'` | `'10'` |
| #119 | `'25'` | `'40'` |
| #120 | `'0x00000200'` | `'0x00000200'` |
| #130 | `'5000'` | `'4000'` |
| #131 | `'1000'` | `'500'` |
| #132/#133/#134 | `'0.20'` / `'0'` / `'1.00'` | 同左 |

→ 与 docs/284 §4.3 一致。UN2110 的 `#110..#131` 与 `MoveSpec::un1520()`（AW 斯帕德级）逐字段相同 → `un2110()` 直接委托 `un1520()`。
`#120` 是单位记录的指令可用掩码、不进 `MoveSpec`；`#132..#134` 同样不进 `MoveSpec`（沿用 docs/277 §3 口径）。

### A.2 代码改动（`apps/desktop/src/modes/slg/move.rs`）

- `MoveSpec::un2107()`：`8 / 12° / 160 / 3° | 12 / 10° / 140 / 4° | fuel_per_1000=10 | accel=25 | far=5000 | near=1000`；
  slope/intercept 按 ctor 同式 f32 `.to_radians()` 现算（`(ωmax−ωmin)/(s_max−s_min)`、`ωmin−slope·s_min`）。
- `MoveSpec::un2110()` = `Self::un1520()`（按位相等；注释写明 UN2110 的 `#120=0x200` 与 UN1520 的 `0x317` 不进 MoveSpec）。
- `MotionUnitState::un2107_from_world_rows(rows, fuel)` / `un2110_from_world_rows(rows, fuel)`：
  `from_world_rows_with_spec(rows, fuel, spec)` 后把 `type_1000` 置 **false**。
  - 依据：`type_1000 = ((unit+430 & 0xF000) == 0x1000)`（docs/277 §3；move.rs 字段注释）。
    UN2107/UN2110 的 `unit+430` 为 0x2107/0x2110 → `& 0xF000 == 0x2000` → **false**（0x2000 类 MF，docs/174 §2.6 类型表）。
  - 该字段只影响两个原版门：`47DBB0` L86070「`(this+430 & 0xF000)==0x1000 && fuel==0` → 强制 `a=-A`」与
    `47EAA0` L87534「`(v86 & 0xF000)==0x1000` 才累计位移/每 1000 扣油」。EF 两个门都不进（真表值，不是调参）。
  - 既有 AW 构造器仍走 `from_world_rows_with_spec`（`type_1000=true`），逐位不变。

### A.3 新增单测（move.rs `mod tests`）

1. `un2107_un2110_specs_match_ef1_table_truth_and_f32_slopes`：UN2107 逐字段 + 4 个 slope/intercept 按位 + 端点 ω +
   `profile()` + 与 5 个 AW spec / UN2110 spec 全部不等（UN1530 的 A/far/near 真值碰巧相同，s_max/ω 不同）；
   UN2110 逐字段 = UN1520 且 `e == a`、4 个 slope/intercept 按位相同、≠ UN2107。
2. `un2107_un2110_from_world_rows_initialize_spec_and_type_1000_false`：MU202 行（au `ENEMY02` 平移 -7600/-2100/13000）
   与 MU203 行（`ENEMY03` 平移 -1300/1400/11200）：pos/prev_pos/forward/s/accel/s_min/s_max/fuel/odometer/
   throttle_flags/accel_mode/throttle_enabled/attack_run 全断言；`type_1000 == false`；同 rows 的 UN1520 对照 `type_1000 == true`。

定向单测：`cargo test -p desktop --bin desktop --offline un2107_un2110` → **2 passed / 0 failed**（1933 filtered）。

---

## B. 阶段 B：MF 0x2000 的「攻击」任务是否经 4825E0→489DB0/489E50？

**结论：是。** 原版 MF 0x2000 的「攻击」初始任务与 AW 用**同一个工厂 `4825E0` case 2** → **同一个 68 B 攻击任务对象 `489DB0`**
（vtable `4D5D38`）→ **同一个每帧 `489E50`**（在 `47EAA0` 里由 `vtable+8(task, dt)` 调用）。EF 的 UN2107/UN2110 真表里
`#111=攻击`（索引 2）、目标 MU100/MU102 存在、class 位门通过、flags bit 0x80 置位 → 原版里它们会建攻击任务并走移动/开火链。

### B.1 伪 C 证据链（`reverse/ida_pseudo/GA_chs_window.c`，行号为本轮实读）

1. **`sub_4825E0`（L88982-89280，1373 B）= 初始任务工厂**：`switch (*(unit+1420))`（= 记录 `a4+156` = `#111` 文本索引；47A6C0 L84500）。
   - **case 2/3**（攻击/必杀，L89101-89145）：先按 `unit+1424`（记录 `a4+160` = `#112` 目标 MU id）在 `sub_43B940(ctx,&,4)` 链里
     找 `word[i+428] == word[unit+1424]` 的单位 `i`；校验 `byte[i+434] <= 0x80 && byte[unit+434] <= 0x80 &&
     ((unit434 ^ i434) & 0x10) != 0`；然后 `sub_4915E0(68)` → `sub_489DB0(this, ctx)` → `unit+1404 = task` →
     `sub_48AF00(*(i+20), *(i+24))`（L89124-89127）= 把目标的 handle low/high 写入 `task+52/+56`
     （`sub_48AF00` L89131 起：`*((_DWORD*)this+13)=a2; *((_DWORD*)this+14)=a3`）。
   - `sub_489DB0` = 68 B 攻击任务对象构造器（vtable `4D5D38`）；其 `+8` 槽 = `sub_489E50`（docs/174 §4.2 line 341）。
     `47EAA0` L88121-88123：每帧 `(*(vtable+8))(task, dt)`；返回 0 继续、非 0 则任务完成并 `sub_48EF80` 回待机（L88124-88146）。
   - 对照：`#111=待机`（索引 0）→ case 0 → `sub_48EF80`（40B 待机）；`#111=移动`（索引 1）→ case 1 → `sub_48C740`（240B 移动）。
2. **`47A6C0` 单位 ctor**（L84500-84506）：`unit+1420 = a4+156`（`#111` 索引）、`+1424 = a4+160`（目标 MU id）、
   `+1440 = a4+176`（flags）。同函数 L84507-84561 从 `a4+92..152` 读 `#110..#134` 建斜率/截距（`+908..+920`）与
   `+924..+956` —— **EF 与 AW 用同一个 ctor / 同一组字段**（UN2107/2110 的 EF 表有完整 `#110..#134`，见 §A.1）。
3. **记录装载器对 `#111` 与 flags 的解释**（`45E...` 装载函数内，L52443-52576）：
   - `+10` ON/OFF → `+176` bit 0x1；
   - `+14` 的 8 个 int（v41,v40,v42,v39,v43,v36,v37,v38）→ `+176` 位：v41→0x2、v40→0x4、v42==0→0x8、v39==0→0x210（==2→0x200）、
     v43==0→0x20、v36==0→0x40、**v37==0→0x80**、v38==0→0x100；
   - `+11`（行动文本）→ `+156` 索引：`待机→0、移动→1、攻击→2、护卫→4、补给→5、修理→6、被修理→7`（L52514-52559）；
   - `+12`（目标 MU 文本，以 `'MU'` 开头）→ `+160 = sub_431CB0(String)`（跳过前 2 字符 `%x` 解析，L52560-52568）。
   - **MU202 真记录**（`_tmp/mp0111_dump.txt` `[EF_UNIT]` #120..#136）：`#131='攻击'` → `+156=2`；`#132='MU100'` → `+160`；
     `#134='1,1,0,0,0,0,0,0'` → 第 7 个数 v37=0 → **bit 0x80 置位**（0x10/0x20/0x40/0x100/0x200 也都置位）；`#130='OFF'` → bit0x1 不置位。
     → `+1440 & 0x80 != 0`。
   - MU203 等「待机」：`#111='待机'` → 索引 0 → 待机任务。MU206 同 MU202（`#132='MU102'`，CL11→CL02 通过）；
     MU207（UN2110，`'攻击'`→2，目标 MU100，CL12=0x12 ^ 0x02 = 0x10 → 通过）。
4. **`47EAA0` 的入口门**（L87106）：`if (*(char *)(this+1440) < 0)`（即 `+1440 & 0x80`）。MU202 由 #3 → 该位为 1 → **进整段**。
   段内：执行器回调 `(*(this+1464))(this)`（L88043）；任务槽 `+1404` 每帧 `vtable+8(task, dt)`（L88121-88123）；完成则回待机。
   （段内那些 `(this+430 & 0xF000)==0x1000` 分支只影响 UI/`sub_484810` 等，不是任务更新的门。）
5. **MF 0x2000 的类 Update 只有 47EAA0**：`sub_486880(this,dt)`（L92356 起）只调 `sub_47EAA0(this, dt)`（docs/174 line 134/738）。
   → 0x2000 类单位同样在 47EAA0 里每帧更新 `+1404` 攻击任务 → **同样走 `sub_489E50`**；没有单独的 MF 武器状态机
   （docs/174 §2.6 / docs/245 §2.1）。
6. **`4825E0` 的调用点与链归属**：伪 C 里只有两处——`sub_45E820` 内 L65714-65718
   `for (v51 = 单位链; kind<=0x7F; v51=+40) { sub_484D90(v51); sub_4825E0(v51); }`，与 `sub_482470` thunk
   （L88921-88923 `return sub_4825E0(this);`；`482470` 是单位 `+1464` 执行器回调，`47E230(1)` / ctor 重置时写入，L84750、L86224）。
   循环从 `sub_43B940(ctx,&,4)` 取链头。**同一条槽 4 链在胜负判定里用于找「活着的敌单位」**（L36450-36473：
   `v113=sub_43B940(ctx,4)` → 沿 `+40` 找 `*(WORD*)(v115+434)<=0x80 && (word&0x10)!=0x10 && *(float*)(v115+80)>=0.0`，
   找不到才判全歼）→ **槽 4 链里同时有 AW 和 EF**（否则全歼判定开局即触发）。因此 L65714 的同一链循环同样会
   对 EF 单位调 `4825E0`。
   - **B 级未闭合**：`45E820` 本身没有静态直接调用者（IDA 调用表 0 条；可能 vtable/回调/被引用为函数指针）。
     「`45E820` = 开战/重置时调初始任务」沿用 docs/174 line 349/596 与 docs/182 line 165 的结论；本轮未新证其触发时机。
     但 `4825E0` 是唯一批量建初始任务的地点，且 `482470` thunk 是唯一另一入口（作为 `+1464` 回调）。
7. **class 位门实测推导**：`sub_431CB0("CL11")` → 跳过前 2 字符取 `"11"` 按 `%x` → **0x11**；`"CL02"` → **0x02**；`"CL12"` → 0x12。
   MU202（UN2107，`#4=CL11`）→ MU100（UN1001，`#4=CL02`）：`0x11 ^ 0x02 = 0x13`，`& 0x10 != 0` → **通过**。
   MU206 同（CL11→CL02）；MU207（UN2110，CL12=0x12 → 0x02）`0x10 & 0x10` → 通过。
   （docs/284 §2.1：UN2107 `#4=CL11`、UN2110 `#4=CL12`；MU100/102=`CL02`。）

### B.2 我们的 `tick_489e50` 现在对 EF 单位（kind 非 AW）怎么处理？

**现状（本轮改动前）：什么都不做 —— EF 单位没有任何 `MotionUnitState`/`MoveTask`/`aw_state`，也从不调用 `tick_489e50`。**
`tick_489e50`（move.rs L964）在 scene.rs 里改前的全部调用点只有 5 个真实 AW 实例 + 1 个 debug 路线：

| 调用点（改前行号） | owner | 说明 |
|---|---|---|
| `m1_real_approach_step` | MU101（AW） | 主实例；`m1_real: Option<M1RealApproach>` |
| `m1_real_mu100_step` | MU100（AW） | 默认关 `M1_ENABLE_MU100_WE100` |
| `m1_real_mu102_step` | MU102（AW） | 默认关 `M1_ENABLE_MU102_WE400` |
| `m1_real_mu103_step` | MU103（AW） | 默认关 `M1_ENABLE_MU103_WE810` |
| `m1_real_we821_step_one` | MU104/MU105（AW） | 默认关 `M1_ENABLE_MU104_WE821` |
| `debug_m2approach_step` | MU101（AW，仅 debug-tools） | `--cam-script m2approach` 系列 |

EF 单位在现有代码里只出现在：
- **M1 占位循环**（`step_units` 内，对所有活单位）：EF 的 `order=攻击` 且 `cooldown<=0` 时做 `ceil(target_max_hp/shots)` 的**占位**伤害
  （没有 489E50、没有 47DBB0、没有位移）；
- **EF 侧唯一的真实火控**：`EfReturnFire`（docs/258 的 MU201 槽0 WE670 还击；`m1_real_drive_ef_return_fire`）——**写死 MU201/槽0/目标 MU101**，
  是静止炮塔/枪口状态机，不含移动（docs/284 §2 已指出只有这一个 `Option`，不是 per-unit）；
- 3D 渲染/HP 账；`step_beam_unit` 只对 0x1002 类 AW（MU101）生效。
改后：EF 已有**一个**调用点——`m1_real_mu202_step`（仅当默认关开关被测试夹具打开）。

### B.3 要 EF 单位真「动起来 / 开火」还缺什么（本轮补了哪些 / 还缺哪些）

| 条件 | 原版依据 | 本轮状态 |
|---|---|---|
| ① 运动真值 `MoveSpec::un2107`/`un2110` + `from_world_rows` | `47A6C0` L84507+ 读 `#110..#134`；Unit_EF1.idx 有完整字段 | ✅ 已加（§A），`type_1000=false` |
| ② 三状态任务对象 `489E50`（MoveTask）+ 位移 `47DBB0/E0B0/E170`/`47EAA0` | `4825E0` case 2 → `489DB0` → `489E50`；`47EAA0` L88121 | ✅ move.rs 早就有（AW 用同一份）；本轮 EF 实例首次驱动它 |
| ③ 初始任务建立（task 槽 `+1404`） | `4825E0`（`#111` 索引 → 工厂），`order=攻击` + `target_mu` | 🟡 子集：EF 实例直接 `MoveTask::new(target_pos)` 并在 `route()` 里钉 `order==3 && target_mu==MU100`；未建通用 `+1404` 槽/`4825E0` 等价物 |
| ④ 目标解析 + 目标坐标桥 | `4825E0` 在槽4链查 `word[+428]==target`；`48AF00` 写 handle `+52/+56`；`489E50` 用目标 `+88..96`（Lead 用 `+112` 速度） | 🟡 子集：`m1_real_mu202_init` 按 MU id 在 `self.units` 里找 MU100，并把它的 pos/matrix 同步 au `GA001`（静止，speed=0）；未做 handle 表/代际 |
| ⑤ `unit+1440` flags（bit0x80 才进 47EAA0；bit0x1 允许指令；bit0x8 移动/攻击门） | 装载器 L52443-52509；`47EAA0` L87106；docs/174 §2.5 | 🟡 未在 Rust `M1Unit` 里建 `+1440`；本实例直接驱动 489E50（等价于已知 bit0x80 为真），`order/target_mu` 来自 `[EF]` 记录 |
| ⑥ `owner_type`（`unit+432` = pilot 数字：MU202=PI2001→0x2001；MU208/209..=PI2003→0x2003） | 47A6C0（docs/277 §1）；docs/284 §1 | ⛔ 移动不需要；**开火**要（WE670 还击的现有 `EfReturnFire` 写死 0x2001，docs/284） |
| ⑦ EF 火控 per-owner 泛化 + 交接点 | `489E50` state1/2 → `4847C0(owner,target,dt)` 每帧（move.rs `TaskStep.handoff` 已有标记，但 EF 实例不消费）；`EfReturnFire` 现只 MU201/槽0/目标 MU101 | ⛔ 下一步：把 `EfReturnFire` 泛化成 per-owner（MU202 同 UN2107/同 `ou36A_frame.x`/槽0 WE670/owner_type 0x2001），目标 MU100（CL02，在 WE670 mask 0x0F 内）；按 `aw_state`/state1/2 交接（docs/284 评估：机制可行，但静止 MU202 打不到 MU100：初距 20769 > max_range 4000）——**本轮机动实例把 MU202 送进 state1/2，正是为下一步开火铺路**；本轮**不做**开火 |
| ⑧ `unit+1400/+1396` 内部指令号、`+1464` 执行器、`+120` 掩码门（EF `0x200` 只允许 8/9/10，玩家改令被 4841C0 拒） | docs/174 §4.3/§4.4；`4825E0` L89034/L89278 | ⛔ 未建模；移动切片不需要（初始 `#111` 直接给 order=3） |
| ⑨ 目标 MU100 自身也会动 | MU100 的 `#111=移动` 在 `45E820` 里同走 4825E0 case 1 → `48C740` | ⛔ 本轮 MU100 保持静止于 au `GA001`（speed=0）；原版双舰都动，Lead 才有意义 |
| ⑩ 只移动、不开火 | 原版 489E50 state1/2 会调 `4847C0` 武器交接 | ✅ 本实例明确**忽略 handoff**、不建任何武器、不调用 `step_beam_unit`、不调用 `4847C0` |

> 因此本轮 C 的定位：**用已验证的原版任务模型 + EF 真表机动，让 MU202 在夹具下真实动起来**；开火按任务书留给下一步（需 ⑦ 的 per-owner 泛化）。
> 「EF 的任务模型与我们 AW 不同」这一否决条件**不成立**（同一工厂/同一任务类型/同一 Update），且 C 可控（只移动），所以做了。

---

## C. 阶段 C：默认关的 MU202（EF UN2107）→ MU100「只移动」实例

### C.1 改动清单（`apps/desktop/src/modes/slg/scene.rs`）

| 行号（改后） | 内容 |
|---|---|
| L563 | `pub(crate) const M1_ENABLE_MU202_MOVE: bool = false;`（**默认关**） |
| L568 | `M1_REAL_MU202_PAIR = (0x0111, "MU202", "MU100")` + `m1_real_mu202_for_payload` |
| L717-792 | `struct M1RealMu202Mover`（owner_idx/target_idx/unit/task/target_pos/target_forward/frames/stopped/stopped_at/first_state1/first_state2）+ `M1RealMu202Snapshot`（+ s/accel/s_min/s_max/type_1000/fuel/attack_run） |
| L1288 | `read_m1_real_au_rows_any`：owner/target 各自在 AW+EF 出生记录里找（EF owner → AW target） |
| L2749-2756 | 场景字段 `m1_real_mu202_au / m1_real_mu202 / m1_mu202_move_on` |
| L2799 | 仅测试夹具 `m1_mu202_only_fixture` |
| L2840+ | `start_with_opts[..., enable_mu202]`（`start_with` 传 `M1_ENABLE_MU202_MOVE`）；只有 `enable_mu202 && payload==0x0111` 才读 au 帧 `ENEMY02`/`GA001`（默认关：不读、`None`、`files_read` 不变） |
| L4734-4797 | `m1_real_mu202_route`：开关开 + 非 finished/last_code/hud 探针/debug 路线 + payload 0x0111 + MU202 存活且 `order==攻击`、`target_mu==MU100` + MU100 存活；其它「只有 X 真实」夹具激活时返回 false |
| L4800-4913 | `m1_real_mu202_step`：每 tick `tick_489e50(&mut task,&mut unit,&MoveTarget{pos:target_pos,speed:0,forward:target_forward,valid:true,flag_48:0},dt)` → `advance_motion_47eaa0(&mut unit, dt)`；写回 `M1Unit.pos/fuel/matrix` + `real3d.debug_set_unit_world`；**忽略 step.handoff；不建武器/不开火/不扣血**；owner/target 阵亡则停并记日志 |
| L4915-5026 | `m1_real_mu202_init`：`MotionUnitState::un2107_from_world_rows(ENEMY02 rows, MU202.fuel=30000)`；`MoveTask::new(MU100 au pos)`；坐标桥（MU100→GA001、MU202→ENEMY02）；setup 事件日志 |
| L3489 | `step_units`：在 `m1_real_we821_step(dt)` 之后调用 `self.m1_real_mu202_step(dt)`（默认关 → 空操作） |
| L3528 / 占位循环 | `m1_ef_move_owner`：MU202 建态后占位循环跳过它（不当占位攻击者、也不被占位结算） |
| L8440 | `pub fn m1_real_mu202_snapshot()` |
| L8924-8955 | 仅测试：`enable_m1_mu202_only_fixture_for_test`、`force_m1_mu202_move_for_test`、`start_mu202_move_for_test` |
| fixture 排斥 | `m1_mu202_only_fixture` 加进 `m1_real_approach_step` 早退、`m1_real_mu100_route`/`mu102_route`/`mu103_route`/`m1_real_we821_route_for`、`placeholder_damage_suppressed`（只留 MU202 实例） |
| 既有测试构造器 | `start_*_for_test` 的 `start_with_opts(...)` 末尾补 `false`（行为不变） |

**没有**改数值/阈值/断言；`MoveSpec::un2107` 的 far=5000、near=1000、A=25、s_max=160/140 全部来自真表。
**没有停点**：原版 489E50 没有 standoff；本实例不人为设停点 → 进 state1 后继续用 Spare 档飞向 MU100，<near 进 state2（ATTACK-RUN / 满油门），
之后若远离到 ≥far 会按原版回 state0（回环）。只移动 → 不产生任何伤害。

### C.2 夹具与验收数字（真资产，本机确定性；`tests/mod.rs` 末尾）

- 夹具 1：`m1_mu202_ef_mobility_switch_is_default_off_and_placeholder_still_attacks`
  - `M1_ENABLE_MU202_MOVE == false`；`SlgScene::start(&assets, 0x0111)` 与 `0x0121`：首帧/120 tick 后 `m1_real_mu202_snapshot()` 恒 `None`、
    日志无 `[SLG-EF-MOVE`、MU202 的 pos/matrix 不变（0111 的 MU202 仍占位开火；0121 的 MU202 是护卫 order=5，占位行为照旧）。
- 夹具 2：`m1_mu202_ef_un2107_mobility_only_vertical_slice`
  - 构造：`SlgScene::start_mu202_move_for_test(0x0111, assets.read_path)`（只打开 MU202 开关）→
    `enable_m1_mu202_only_fixture_for_test()` → `issue_all_attack()` → `tick(1/60)`。
  - 首帧（f=1）：owner_idx=7、target_idx=0；MU202 pos=`(-7600,-2100,13000)`（au ENEMY02）；MU100 pos=`(1400,0,-5600)`（au GA001）；
    **dist=20769.45**；`task_state=0`；`s=0.026041668, accel=-25`（转向支路）、`s_min=8,s_max=160`；`type_1000=false`；`fuel=30000`。
  - Normal 档：f=500 时 `s=160.0, a=25.0, s_min=8, s_max=160`；加速段每 tick `Δs = 25/60 = 0.4166667`（真表 A=25）；
    最高速度 160.0834（f32 积分器允许一步越过 s_max 再收敛 160.0）；dist：20769.45 → f500 20071.79 → f6000 5405.94（单调降）。
  - **state1：f=6158，dist=4987.2725 < far=5000**（⚠ **UN2107 的 far 是 5000，不是任务书括号里的 4000**；未改数值）。
    进入 Spare 档 → f=6500：`s=140.0, a=25.0, s_min=12, s_max=140`、dist=4178.44、state=1。
  - **dist<4000 时仍在 state1**：约 f=6600 一带，`s=140.0, s_min=12, s_max=140`；满足「进 state1（且 dist<4000）」的真值口径。
  - **state2：f=7868，dist=988.82385 < near=1000**；当帧 pos≈`(971.79,-99.96,-4716.93)`、`s=140, a=25`；
    迁移当帧仍走旧状态 Spare（`attack_run=false`）；**下一帧 f=7869 进入 ATTACK-RUN 分支 → `attack_run=true`**（`+1184=1`），
    仍 `task_state=2`、MU100 HP=7000 不变、MU202 shots_fired=0。
  - **无开火/无伤害**：MU202 HP 30000、MU100 HP 7000（真表满血）全程不变；`MU202.shots_fired=0`（占位已让位，本实例不调用武器）、
    `MU100.shots_fired=0`、`hits_taken` 均 0；`living()==(6,13)`；日志无 `[SLG-WE670`/`[SLG-WE100`/`[SLG-WE821`/` LAUNCH]`/` HIT]`。
  - **type_1000=false 的燃料表现**：fuel 恒 30000（0x2000 类不进 `47EAA0` L87534 的扣油门）。
  - 夹具隔离：MU100/MU102/MU103/WE100/WE400/WE810/WE821（含 MU105）运行态快照全部 `None`。
  - 日志：`[SLG-EF-MOVE] setup（MU202 EF 侧真实机动实例；…**只移动、不含开火**）` 恰好 1 条；state1/state2 各 1 条事件级日志。

> 说明：任务书验收写「进 state1（dist<4000）」。按 `Unit_EF1.idx` 真表，UN2107 的 far（`#130`）= **5000**、near（`#131`）＝**1000**，
> 所以 state1 在 dist<5000 就进（实测 4987.27），dist<4000 时仍在 state1（Spare 档 140 飞），再 <1000 进 state2。**没有为了凑 4000 改数值**。
> 初始直距 20769.45 与任务书「20769」一致。

---

## D. 阶段 D：回归

### D.1 单测 / 三形态 / 构建 / release

| 项 | 结果 | 日志 |
|---|---|---|
| 定向：`cargo test -p desktop --bin desktop --offline un2107_un2110` | 2 passed / 0 failed | 本会话输出 |
| 定向：`… --offline m1_mu202` | 2 passed / 0 failed（1935 filtered） | 本会话输出 |
| 全量：`cargo test -p desktop --bin desktop --offline` | **1927 passed / 0 failed / 10 ignored**（finished 157.33s；基线 1923 → **+4**：move.rs 2 条 + tests/mod.rs 2 条；零删除、零新增 ignore） | `_tmp/round131_full_test.log` |
| `cargo check -p desktop --offline` | exit 0；`generated 55 warnings`（与 Round129 同计数，无新增） | `_tmp/round131_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0；`generated 9 warnings`（同基线） | `_tmp/round131_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0；`generated 13 warnings`（同基线） | `_tmp/round131_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | exit 0；`Finished release profile [optimized] target(s) in 1m 03s` | `_tmp/round131_build_release.log` |

**release 基线 → 本轮**：`target\release\desktop.exe`
- 基线（开工实测）：2026-12-26 16:34:49 / 11,120,128 B / SHA-256 `A52D6BEC4C051CA95D33E04F6AA79BCA01CDFC45140DCC4E8033B73CBFFCBAF2`
- **本轮（重编后实测）：2026-12-26 17:48:00 / 11,129,856 B / SHA-256 `277BD8620875E818A80DCCCB40BD48472334DA37B97C7668807A3D058AB9A21E`**

### D.2 脚本回归（在本轮 release `277BD862…` 上实跑；`PYTHONIOENCODING=utf-8`）

| 项 | 结果 | 日志 |
|---|---|---|
| `python tools\verify\check_slg_m2_beam.py` | exit 0；**通过断言 97，失败 0** | `_tmp/round131_verify_m2beam.log` |
| `python tools\verify\check_slg_hud.py` | exit 0；**通过断言 102，失败 0** | `_tmp/round131_verify_hud.log` |
| `python tools\verify\check_slg_gate.py` | 【待回填】 | `_tmp/round131_verify_gate.log` |

### D.3 开关关时 0111 / 0121 逐项同哈希（release 实跑，`_tmp/m2_selftest/`）

- 0111：`PASS outcome=Some(Advance) phase=Done frames=1806 shots=5`（同 docs/283 基线）。
  五图 SHA-256 前 16 位：`01_waiting=E66A19EBB786A1DA` / `02_after_command=62D46DAD91007D16` / `03_mid=C195789FE8361E55` /
  `04_verdict=54D93D195E9C9AAD` / `05_finished=2241F28C4B424F14` —— **与 docs/283 §6.3 基线逐一相同**。
- 0121：`PASS outcome=Some(Result) phase=Done frames=2983 shots=7`（同基线）。
  `01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` /
  `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5` —— 与 docs/283 §6.3 基线相同；`result_01` 由脚本 `expect_hash` 钉住并 PASS（脚本 exit 0）。
- 默认日志：`[SLG-EF-MOVE` 出现 **0** 次（`default.log`、`result0121.log` 实算）；`[SLG-WE821`/`[SLG-WE810`/`[SLG-WE400`/`[SLG-WE100` 仍 0。

### D.4 改了什么（文件）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/move.rs` | +193 行：`MoveSpec::un2107()`/`un2110()`、`MotionUnitState::un2107_from_world_rows`/`un2110_from_world_rows`、2 条单测 |
| `apps/desktop/src/modes/slg/scene.rs` | +557/-6 行：默认关常量/表、`M1RealMu202Mover`/`Snapshot`、`read_m1_real_au_rows_any`、场景字段、`start_with_opts` 第 7 参数、`m1_real_mu202_route/step/init`、`step_units` 调用与占位让位、快照、测试构造器/夹具、fixture 排斥 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | +325 行：末尾 2 条新测试（默认关护栏、MU202 只移动垂直夹具） |
| `docs/285-…md` | 本文 |

未改：其它 `M1_ENABLE_*` 开关（仍 false）、`M1_REAL_PAIRS`/standoff 表、`weapon.rs`、`move.rs` 既有构造器、任何验证脚本、任何台账文件、`Cargo.toml`/lock；未 commit/push。
