# docs/231 SLG M2 普通武器链（WE200 火控/发弹）只读规格 + 小行星 motion 更正

> 2026-12-21（Round 59，子代理 `recon-weaponchain`、`impl-asteroidmotion` 只读调研，未改代码）。两条结论：(A) MU101 普通武器链真值/流程，供 WE200 火控子集实现；(B) 更正 docs/228 记录：原版所有正式关卡小行星 animation 名为 `NULL`，motion 分支不执行，静态首帧是 1:1，**不要自动播放小行星 motion**。

## A. MU101 普通武器链（UN1002，4 个武器实例 / 9 管）

- 偏移纠正：`weapon+52` 是 float **逐管开火错峰秒**（来自 UN+700=UN#306×0.001），**不是管数**；管数是 `weapon+56`。
- **MU101 所有炮塔角速度参数 `+24` 均为 0**（UN#301..304=0）→ `479560` 一进门 `fabs(weapon+24)<=1e-4` 立刻返回，不旋转炮塔、不写 `+224`。但**炮口位置/朝向仍必须取真实 mox Frame 矩阵**（`ou03_Turret_01..04`、`muzzle01_1/2` 等；行主序，位置第3行 M[12..14]、前向第2行 M[8..10]、上向第1行 M[4..6]）。不能用机体原点/机体朝向代替。
- **WE200 真值（槽0）**：WE200 机关炮，turret `ou03_Turret_01`，2 管 muzzle `muzzle01_1,muzzle01_2`（`+56=2`），`+52=0.1s`，`+148` 兵种掩码 **0x1C**（class11→bit2=4，MU201 class11→通过），`+168` 冷却 **0.15s**，`+180` 每发燃料 **5**（不是弹药数），`+172=300` 威力，`+184=2000` 弹速，`+152` 瞄准容差 WE#10=**4°**（0.06981317 rad；不是 0.15°），`+156` 散布半角 WE#30=**2°**（0.034906585 rad），`+160=3500` 最大射程，`+164=300` 最小射程，`+216=3.0s`；初值 `+324=0`（冷却可用）、`+384=0`（预热计一份/武器，不按管）、`+388` 每管计时初值 **95000.0**（0x47B98C00），`+392=1`，`+40=0` 可用，`+224=0`。无弹匣/余弹字段。
- 其余槽：槽1/2 WE201 近程导弹（3管，冷却10，燃料1，威力500，弹速500，容差35°）、槽3 WE202 中型导弹（1管，冷却20，燃料1，威力4000，弹速250，容差10°）。本轮火控只需槽0 WE200。
- **每帧流程**：`489E50` 状态1/2 每帧 `4847C0(owner,target,dt)` → 对 `+40==0` 的 weapon 调 `479090(weapon,target,dt)`；随后 `47EAA0` 尾部对每个 weapon 调 `478690(weapon,dt,owner)`：先 `weapon+324=max(0,+324−dt)`（所有武器含禁用），再处理已记录目标（有效且距离∈[300,3500] → 写回句柄并调 `479090`）/自动索敌/清理目标；所以完整原版同一帧可有两次 `479090`（状态驱动一次+478690 一次），最小 debug 子集若只固定 MU201 做一次 479090 必须标注偏差。
- **479090**（L83131–83297）：
  1. 瞄准点 `weapon+372..380`：WE200 走常规提前量分支，`aim(t)=target.pos+target.forward*(target.speed*t)`，`t∈[0,3.0s]` 二分10次解 `norm(aim(t)−turretPos)−weapon+184*t` 的零点（|err|<=1 早停）；MU201 静止时 aim=当前位置，但仍走公式。然后调 `479560`（MU101 立即返回）。
  2. 门：`ctx+452==0 && ctx+448==0`；`weapon+384 += dt`，`<0.1` 跳过重装；`>=0.1` 先 `−=0.1`，再查 `+324<=1e-4`、`mask & class !=0`、`+56>0`。**只有全过才重装**：`timer[i]=(+52>=1e-4)? i*(+52) : 0.0`（WE200→[0.0,0.1]）。`+384` 冷却未结束也累计、不清零；暂停只压重装不冻结已武装计时器。
  3. 每次调用都跑计时表循环：每管若 `timer[i]<90000.0` 则 `-=dt`；若 `<1e-4`：先写哨兵 **95000.0**，再调 `479B50(weapon,target,dt,i)`。同帧可多管到期，无“全武器一帧一发”限制。成功事件后 `+324=+168=0.15s`，下一轮需 `+384` 再次凑 0.1 且冷却结束才重新武装→持续按住是自动连射，非一次消耗。
- **479560**（L83299–83489）：入口 `fabs(+24)<=1e-4` 立即 return。非零武器的两轴累积角/限位/改写 `+224` 等未在 MU101 执行；不要把这些当 MU101 必需。
- **479B50**（L83491–83855，真签名 weapon,target,dt,gunIndex）：
  - 存活门 `target+1192<=0.0` 或特殊 unit 类型/weapon+64==Q+24（WE200=0x200 ≠ Q+24=SPAPARAM#104=0x104，不走特殊）→ WE200 只走正常存活门。
  - 射程门：炮塔帧位置到 target.pos 的 3D 距离 `300<=d<=3500`。
  - 取当前管枪口世界矩阵 `muzzlePos/fwd/up`；`dirRaw=normalize(aim−muzzlePos)`；`θ=acos(clamp(dot(fwd,dirRaw)))`（散布前角度）。
  - 散布 RNG（伪 C 83694–83705）：`ctx+508=(ctx+508+1)&0xFFF` 两次，均从 `ctx+504` 表读同一最终 index 的 byte；`s=(0.5−(byte+1)/256)*weapon+156`（WE200 ±约1°，半角2°）；`4A4145(R,s,s,0)` 构旋转矩阵，`4A2D84` 把 dirRaw 旋成 dirSpread。**即使 θ 被容差拒绝也已消耗 RNG**。
  - 瞄准门：`θ <= weapon+152=4°`（或特殊码）才接受；否则返回。
  - 填 284B 事件 E：E+0 WORD=0x200，+4 mask 0x1C，+8 威力300，+16 燃料5，+20 弹速2000，+24=0，+48=3.0s；+52..64 句柄；+76..112 源/目标系数；+116 muzzlePos、+120 dir、+124 up、+128=3500*dirSpread、+132 muzzle frame id、+136=3500、+140=weapon+320=0、+144=(owner+1156==0 && weapon+392!=0)=1、+148 命中 CEffect、+152 命中 SE、+208=0、+272 二级指针（WE200 count0）。最后调 `478A80(weapon,E)`。
- **478A80**（L82850–83129）：AW 源比较 fuel 与 weapon+180=5，足则 `unit+548 -=5`；MU101 E+208=0（AW）→ `weapon+324=weapon+168=0.15s`；RNG 分支（原始 PI1002 的 owner 系数 0+0.30+1.0=1.30>随机阈值）必走 else → E+68=1,E+72=1，调 `4838F0(owner句柄)`，`owner+1444|=4`；用 E+120/+124 造正交基，在 muzzlePos 播 `weapon+260` 枪口 CEffect、用 `weapon+68` 播开火 SE；`4915E0(748)` 分配 `4748C0(proj,ctx,0xA0,E)` 建飞行弹。**478A80 不扣目标 HP、不做碰撞**。
- **普通链是实弹火器/导弹，不是 0x1002 两槽光束**：`weapon+392` 不是“普通/光束选择器”，只是 `E+144=!owner+1156 && weapon+392` 传给 `proj+592`，在命中时给攻击者回 SP/成长（owner+1156!=0 或 392=0 抑制）。
- **4751E0 命中/伤害**（L80452–81230）：CShot 更新碰撞约 L80975；内联公式 L80990–81004：
  ```
  if 碰撞:
    hp_ratio=T.HP/T.maxHP
    v53=(hp_ratio>ctx+13292)? T[+952]:1.0
    raw=((A[+564]+1)*W[+172]*A[+988] − (T[+564]+1)*(int)T[+948]*T[+980])
        * ((E[+72]?A[+964]:0)+1) * v53
    if E[+68]==0: raw*=0.1
    raw=max(raw,10.0); dmg=trunc(raw)
  ```
  扣血 L81159–81193，且门 `ctx+8852==0 && (T+1440&0x20)!=0 && T+1180==0`（MU201 该位未逐位取证）；命中处 `proj+612=weapon+264` 命中 CEffect + 命中 SE。真表代入新档：~~约 262~~ → **docs/232 更正为 315/发**（A+964 是机师 #6 原值 **0.50**，`sub_44B2B0` 对 #5/#6 不合并；本节原估 262 误用了成长合并后的 0.25。另：ASM 0x475C1F..0x475CB8 是 x87 **单精度**，伪 C 的 double 是 IDA 推断；f32 下 600f×0.35f=210f，×1.5=315f → dmg 315。不成长原始系数 630 同样是 f32 舍入结果）；**不能当瞬发/直接扣血**。实现/实测见 docs/232。
- **WE200 视觉/音效资产**：WE 字段 #8=`SLGSE_fire04_`（开火 SE）、#9=`SLGSE_hit05_`（命中 SE）；#50=`SLG_EFFECT_MUZZLE_SmallShell000`（枪口 CEffect）、#52=`SLG_EFFECT_HIT_SmallShell000`（命中 CEffect）；#4/#5/#6=NULL、无飞行弹体 mox、无尾迹扩展数组。**都是普通链资产，不能拿 0x1002 光束的 oe130/oe521 冒充 WE200 开火**。
- **最小落地建议**：先做“debug 普通火控候选日志”到 `θ<=4°`/would-fire + 冷却/预热/计时/射程/角度真实值，**不生成弹体、不结算命中、不扣血/不扣燃料**，明确标注；把 `4847C0` 在状态1/2 每帧调用、`478690` 冷却递减+固定 MU201 目标合并为每 tick 一次 479090（省略自动索敌全分支/同帧第二次调用，须记录偏差）。不要做“开火立即扣 262 还声称 1:1”。之后才是 748B CShot 飞行/碰撞、4751E0 伤害、muzzle/hit CEffect/SE、RNG 表、完整 478690 自动索敌。WE200 与现有 0x1002 特殊束 debug bridge 必须分开标注（旧 bridge 仅画面/收尾）。

## B. 小行星 motion 更正（原版实际不播）

- recon-shipmotion 的“小行星 SetAnimation+随机 TimeScale 播放”只读了分支体，漏了 `GetAnimationIndex(...) != -1` 守卫与表里的 `NULL`。
- 真资产：SCENE #101/#111/#121 → `ob80A/81A/82A.mox`，各有 `[Motion] #0=ob80X_motion_0.x`：1 AnimSet/1 Animation/1 AnimationKey 4 keys rotation-only，`AnimationOptions=[0,0]`（closed）；ob80 绕 +Z 一整圈 288s，ob81 绕 −Z 200s，ob82 绕 −Z 128s；Frame `RootNull_ob80/81/82` 是 mesh part 父级，骨架匹配。
- 原版 `sub_445810`（伪 C L49098–49302）：L49188 读 **SCENE #(104+10g)** 作为 animation 名到 record+0x20D；L49212 `GetAnimationIndex(handle, name)`；**L49216 `if != -1` 才 `SetAnimation/SetTimeScale`；ASM 0x445B39 cmp eax,-1 / 0x445B40 je 0x445BDA 跳过整段**。`GetAnimationIndex`（`sub_10011A20`）逐字节比较 channel 名，不等返回 −1，没有 NULL 通配；`SetAnimation` 0=play、1=pause；`OpenMObj` 只注册 channel（mode=1 paused），不自动播放。
- **全部 22 张 mp*.tbl、63 个 asteroid group：SCENE #104 全是 `'NULL'`**；mp01_1_1 的 #104/#114/#124 也是 `'NULL'` → 守卫失败，`SetAnimation/SetTimeScale` 从未调用，channel 保持 paused t=0 identity。其他 SetAnimation 点（灯光/背景/行星、UN1004 特殊状态）不碰小行星 handle 数组。故 **原版 0111/0121（及全部正式关卡）小行星就是静态首帧**，Rust 现状是 1:1，**不要启用自动小行星 motion**（否则违背原版并无意义改哈希）。每实例随机缩放是另一既有缺口，与 motion 无关。
- 证据：`_tmp/slg_shots_asteroidmotion/REPORT.md`、`probe_asteroid_motion.py`、`probe_output.txt`。本轮无代码改动、工作区保持干净。

后续建议：下一轮可据 §A 实现 debug WE200 火控候选日志（不假装发弹/命中），再评估 748B CShot 的最小实现；完整默认局真实移动/普通武器仍是大工程。
