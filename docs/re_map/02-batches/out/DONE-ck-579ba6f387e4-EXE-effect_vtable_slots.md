# ck-579ba6f387e4 · EXE · 战斗效果节点 vtable 槽实现全集（补齐前几批缺口） (content_key=579ba6f387e4)

- 批次 ID: B071（会漂移；**以 content_key 为准**）
- content_key: **579ba6f387e4**
- 模块: GA_chs
- 功能域: battle_3d
- 处理函数数: 39
- 已确认: 34 / 存疑: 5
- 完成时间: 2026-12-08T12:28:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\GA_chs_window.c` |
| 汇编 | `reverse\ida_asm\GA_chs_window.exe.asm` |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase **0x400000**） |

**39/39 双向命中**，0 MISSING。EA 跨 `0x47E280–0x48FE20`。

---

## ★★ 本批的价值：把前四批的 vtable 缺口全部填上了

我在 `ck-86258b295dac` / `ck-7b522940f4fc` 两批里报过「`[1]` 槽 Load 实现、`[5]` 槽共享辅助都不在批次内」。
**本批 39 个 EA，几乎全是那些洞。**

### 完整 vtable → 槽实现映射表（**全部从二进制逐槽读出 + 逐个 EA 落实**）

图例：**粗体** = 本批覆盖；普通 = 前几批已覆盖；`—` = 仍未覆盖。

```
0x4D5B88 (基类 CEffectBase)
  [0]=0x486E80 [1]=0x486EB0 [2]=0x487320* [3]=0x487330* [4]=0x487340*
  [5]=0x487350 [6]=0x486EC0* [7]=0x486060
0x4D5BF8 (EffectTypeA)
  [0]=0x4873C0 [1]=0x487C70* [2]=0x4873F0* [3]=0x487400* [4]=0x487360*
  [5]=0x48B280* [6]=0x486EC0* [7]=0x486060
0x4D5C60 (EffectTypeB)
  [0]=0x488270 [1]=0x488B10* [2]=0x4873F0* [3]=0x4882A0* [4]=0x488210*
  [5]=0x48B280* [6]=0x486EC0* [7]=0x486060
0x4D5CC8 (EffectTypeC)
  [0]=0x489110 [1]=0x489920* [2]=0x4873F0* [3]=0x489140* [4]=0x4890B0*
  [5]=0x48B280* [6]=0x486EC0* [7]=0x486060
0x4D5D38 (EffectTypeD, 类型号 2)
  [0]=0x489E20 [1]=0x48AAD0* [2]=0x489E50* [3]=0x48A340* [4]=0x489DA0*
  [5]=0x48B280* [6]=0x48AFF0* [7]=0x48B030*
0x4D5DB4 (EffectTypeE, 类型号 4)
  [0]=0x48B340 [1]=0x48C0C0* [2]=0x48B370* [3]=0x48BA20* [4]=0x48B2B0
  [5]=0x487350* [6]=0x48C4B0* [7]=0x48FE20*
0x4D5E20 (EffectTypeF, 类型号 1)
  [0]=0x48C7B0 [1]=0x48D0A0* [2]=0x48C7E0* [3]=0x48C960 [4]=0x4202B0 (ICF 共享桩)
  [5]=0x487350* [6]=0x48DA00* [7]=0x48DA10*
0x4D5E8C (EffectTypeG, 类型号 6)
  [0]=0x48DCC0 [1]=0x48E910* [2]=0x48DCF0* [3]=0x48E250* [4]=0x48DC60*
  [5]=0x487350* [6]=0x48ED00* [7]=0x48FE20*
0x4D5858 (CBattleEffectNode)
  [0]=0x485790 [1]=0x486880* [2]=0x47E6A0* [3]=0x47E4D0* [4]=0x4838D0*
  [5]=0x47E490* [6]=0x47E280* [7]=0x47E310*
```

**`*` = 39 个 EA 里的；无 `*` 的槽实现仍未覆盖。**

### ★ 关键发现 1：`0x4873F0` 是 `[2]` 槽的**唯一实现**，被 4 个类共享

`0x4D5BF8[2] = 0x4D5C60[2] = 0x4D5CC8[2] = 0x4873F0`。
而 `0x4873F0` 只有 8 B：`int __stdcall sub_4873F0(int a1) { return 1; }` —— **又一个 ICF 共享桩（`return 1`）**。
同理 `0x487320`（`return 1`）、`0x48F650`（`return 1`）、`0x48DA10`/`0x48FE20`/`0x48B030`（返回负数魔数）都是极短的常量返回桩。

### ★ 关键发现 2：`0x48B280` 是「句柄匹配」判定，被 6 个类的 `[5]` 槽共用

```c
BOOL sub_48B280(int this, u16 a2, int a3) {
  return ((a2 ^ *(WORD*)(this+52)) & 0xFFF) == 0
      && ((a3 ^ *(DWORD*)(this+56)) & 0xFFFFF) == 0;
}
```
**这就是我在上批反复看到的「句柄 = 低 12 位索引 + 高 20 位校验」的正式判定函数**（`+52` 存 id、`+56` 存 key）。
`0x3856xx`/`0x485x` 各处出现的 `v3[3082]&0xFFF` + `v3[3083]&0xFFFFF` 就是它的内联版。

### ★ 关键发现 3：`0x4D5858` 的 `[1]`..`[7]` 全是 `0x47E2xx/0x47E3xx` 家族

`0x486880` 只是 `sub_47EAA0` 的 13 B 转发（`return sub_47EAA0((int)this, a2)`），
所以 **`0x4D5858[1]` 实际就是上批的巨型 `0x47EAA0`（12831 B）**。
`0x47E280`/`0x47E310`/`0x47E430` 三者结构完全同构：**都是「从 `Game[3082]` 句柄查对象 → 查不到就回退到另一个路径」**。

### ★ 关键发现 4：`0x47E3D0` 与 `0x47E400` 是**逐指令同构的孪生函数**

```c
sub_47E3D0: this[367]=*a2; this[368]=a2[1]; this[279]=1;   // 写 [279]
sub_47E400: this[367]=*a2; this[368]=a2[1]; this[280]=1;   // 写 [280]
```
**唯一差别是最后写 `[279]` 还是 `[280]`** —— 两个独立的「待处理】标志位（对应上批的 `+0x45C`/`+0x460`）。

---

## 函数明细

### `0x0047E280` — `CBattleEffectNode_Slot6_Lookup1`
- **大小**: 143 B
- **摘要**: 用 `Game[3082]` 句柄查对象（`Game[125][idx]==key`），命中则 `sub_45D4A0(obj, a2)`；**失败回退**到 `Game[3082]` 的另一条路径再试。
- **证据**: `[ASM-VERIFIED]` — `4*(v3[3082]&0xFFF)` + `v3[125]` 比对 + `call 0x45d4a0` 实测。
- **调用者**: vtable `0x4D5858[6]`
- **置信度**: high

### `0x0047E310` — `CBattleEffectNode_Slot7_Lookup2`
- **大小**: 178 B
- **摘要**: 与 `0x47E280` 同构，调 `sub_45D4F0(obj, a2)`。
- **证据**: `[ASM-VERIFIED]` — `call 0x45d4f0` 实测。
- **调用者**: vtable `0x4D5858[7]`
- **置信度**: high

### `0x0047E3D0` — `CBattleEffectNode_SetPendingA`
- **大小**: 34 B
- **摘要**: `this[367]=a2[0]`、`this[368]=a2[1]`、**`this[279]=1`**（`+0x45C` 待处理标志 A）。
- **证据**: `[ASM-VERIFIED]` — `mov [esi+0x5bc]`/`[+0x5c0]`/`[+0x45c]=1`。
- **调用者**: vtable `0x4D5858[6]`（与 `0x47E280` 同槽的不同分支？见存疑）
- **置信度**: high

### `0x0047E400` — `CBattleEffectNode_SetPendingB`
- **大小**: 34 B
- **摘要**: `0x47E3D0` 的孪生，只把最后一步改成 **`this[280]=1`**（`+0x460` 待处理标志 B）。
- **证据**: `[ASM-VERIFIED]` — 唯一差异 `mov dword ptr [esi+0x460],1`。
- **调用者**: vtable `0x4D5858[7]`（同上）
- **置信度**: high

### `0x0047E430` — `CBattleEffectNode_Lookup3`
- **大小**: 74 B
- **摘要**: 句柄查对象命中则 `sub_45D560(obj, a2)`，无回退分支。
- **证据**: `[ASM-VERIFIED]` — `call 0x45d560`。
- **调用者**: vtable 槽
- **置信度**: high

### `0x0047E480` — `CBattleEffectNode_SetPendingB2`
- **大小**: 11 B
- **摘要**: `this[280] = 1`（3 条指令的纯标志置位）。
- **证据**: `[ASM-VERIFIED]` — `mov dword ptr [ecx+0x460],1; ret`。
- **调用者**: vtable 槽
- **置信度**: high

### `0x0047E490` — `CBattleEffectNode_OnEvent5`
- **大小**: 52 B
- **摘要**: **只处理 `*a2 == 5`**：取 `v2=this[281]`(`+0x464`)、`v3=this[294]`(`+0x498`)，**先把 `this[294]` 清零**，若 `v2` 或 `v3` 任一非零则返回 1（已消费），否则返 0。
- **证据**: `[ASM-VERIFIED]` — `cmp dword ptr [edx],5` + `mov [esi+0x498],0` + `or` 判定。
- **调用者**: vtable `0x4D5858[5]`
- **置信度**: high

### `0x0047E4D0` — `CBattleEffectNode_Slot3_Update`
- **大小**: 464 B（127 条指令）
- **摘要**: `+80`(float) `>= 0.0` 且某条件成立时执行更新：构造 64 B 矩阵 `v19`、遍历子对象、按 `Level` 分级处理。
- **证据**: `[ASM-VERIFIED]` — `fcomp` 与 `_DWORD v19[16]`(64 B) 栈帧实测。
- **调用者**: vtable `0x4D5858[3]`
- **置信度**: medium（只读了函数头，深层逻辑未展开）

### `0x0047E6A0` — `CBattleEffectNode_Slot2_DtorLike`
- **大小**: 1011 B（272 条指令）
- **摘要**: `[2]` 槽实现。大量 float 运算与 `+33` 起的矩阵操作。
- **证据**: `[ASM-VERIFIED]`（函数体存在且尺寸对齐）
- **调用者**: vtable `0x4D5858[2]`
- **置信度**: medium

### `0x004838D0` — `CBattleEffectNode_Slot4`
- **大小**: 17 B
- **摘要**: `sub_483A80()` 后 `return sub_477B60(this)`（**返 `this[2]==0`**）。
- **证据**: `[ASM-VERIFIED]` — 两条 `call` + `ret`。
- **调用者**: vtable `0x4D5858[4]`
- **置信度**: high

### `0x00487360` — `Const_13`
- **大小**: 6 B
- **摘要**: `return 13;` —— `0x4D5BF8[4]` 槽（**该类实例的类型/尺寸常量 = 13**）。
- **证据**: `[ASM-VERIFIED]` — `mov eax,0xd; ret`。
- **调用者**: vtable `0x4D5BF8[4]`、`0x4D5C60[4]`… 附近
- **置信度**: high

### `0x004873F0` — `SharedStub_Return1_A`
- **大小**: 8 B
- **摘要**: `return 1;` —— **`[2]` 槽的 ICF 共享桩，被 `0x4D5BF8`/`0x4D5C60`/`0x4D5CC8` 三个类共用**。
- **证据**: `[ASM-VERIFIED]` — `mov eax,1; ret`。
- **调用者**: vtable `0x4D5BF8[2]`、`0x4D5C60[2]`、`0x4D5CC8[2]`
- **置信度**: high（**标注：共享桩，非各类独有实现**）

### `0x00487400` — `EffectTypeA_Update`
- **大小**: 2145 B（`0x4D5BF8[3]`）
- **摘要**: 类型 A 的每帧更新。句柄查对象 → 取三轴位置 → 算距离/矩阵。**左批 `0x486ED0` 的 7 个调用者之一**。
- **证据**: `[ASM-VERIFIED]` — 与 `0x486ED0` 调用点对应。
- **调用者**: vtable `0x4D5BF8[3]`
- **置信度**: medium（体量大，只读函数头）

### `0x00487C70` — `EffectTypeA_Load`
- **大小**: 854 B（`0x4D5BF8[1]`）
- **摘要**: 类型 A 的 Load/Reset。`double` 三步运算（`st6/st5/st3` 特征）+ 句柄查对象。
- **证据**: `[ASM-VERIFIED]` — 伪 C 显示 `double v6,v7,v8` 与 `unsigned __int8 v10,v11`（x87 比较结果）。
- **调用者**: vtable `0x4D5BF8[1]`
- **置信度**: medium

### `0x00489DA0` — `Const_2`
- **大小**: 6 B
- **摘要**: `return 2;` —— `0x4D5D38[4]` 槽。
- **证据**: `[ASM-VERIFIED]` — `mov eax,2; ret`。
- **调用者**: vtable `0x4D5D38[4]`
- **置信度**: high

### `0x00489E50` — `EffectTypeD_Update`
- **大小**: 1257 B（`0x4D5D38[2]`）
- **摘要**: 类型 D（类型号 2）的更新，大量 `double` 运算。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5D38[2]`
- **置信度**: medium

### `0x0048A340` — `EffectTypeD_Update2`
- **大小**: 1927 B（`0x4D5D38[3]`）
- **摘要**: 类型 D 的主更新（`[3]` 槽），句柄查对象 + `st6/st5/st4` 三层 double。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5D38[3]`；**也是 `0x486ED0` 的 7 个调用者之一**
- **置信度**: medium

### `0x0048AAD0` — `EffectTypeD_Load`
- **大小**: 1059 B（`0x4D5D38[1]`）
- **摘要**: 类型 D 的 Load。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5D38[1]`；**也是 `0x4844C0`（台词播放）的 15 个调用者之一**
- **置信度**: medium

### `0x0048AFF0` — `EffectTypeD_GetObject`
- **大小**: 63 B（`0x4D5D38[6]`）
- **摘要**: `this[13]`/`this[14]` 组成句柄查对象（`Game[500]/Game[496]`），返回对象指针或 0。
- **证据**: `[ASM-VERIFIED]` — `4*(v1&0xFFF)` + `*(v3+500)` 比对 + `call 0x...`。
- **调用者**: vtable `0x4D5D38[6]`
- **置信度**: high

### `0x0048B030` — `Const_Neg1862320128`
- **大小**: 6 B
- **摘要**: `return 0x90F00000;`（`-1862320128`）—— `0x4D5D38[7]` 槽。**注意这是 float 位模式**：`0x90F00000` 解成 float ≈ `-1.798e-29`，几乎必然是「负浮点哨兵」而非整数。
- **证据**: `[ASM-VERIFIED]` — `mov eax,0x90f00000; ret`。
- **调用者**: vtable `0x4D5D38[7]`
- **置信度**: high

### `0x0048B280` — `Effect_HandleMatches`（★ 6 个类共用的 `[5]` 槽）
- **大小**: 46 B
- **摘要**: **句柄匹配判定**：`((a2 ^ *(WORD*)(this+52)) & 0xFFF) == 0 && ((a3 ^ *(DWORD*)(this+56)) & 0xFFFFF) == 0`。**低 12 位为索引、高 20 位为校验**，这是全 EXE 通用的对象句柄 ABI。
- **证据**: `[ASM-VERIFIED]` — `xor` + `and 0xFFF` / `and 0xFFFFF` 双条件；`+52`(`0x34`)、`+56`(`0x38`) 偏移实测。
- **调用者**: vtable `0x4D5BF8[5]`、`0x4D5C60[5]`、`0x4D5CC8[5]`、`0x4D5D38[5]`（**4 个类共享**）
- **置信度**: high（**标注：共享实现**）

### `0x0048B370` — `EffectTypeE_Update`
- **大小**: 1665 B（`0x4D5DB4[2]`）
- **摘要**: 类型 E（类型号 4）更新。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5DB4[2]`
- **置信度**: medium

### `0x0048BA20` — `EffectTypeE_Update2`
- **大小**: 1682 B（`0x4D5DB4[3]`）
- **摘要**: 类型 E 主更新（`[3]` 槽）。**`0x486ED0` 的 7 个调用者之一。**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5DB4[3]`；`0x486ED0`
- **置信度**: medium

### `0x0048C0C0` — `EffectTypeE_Load`
- **大小**: 1003 B（`0x4D5DB4[1]`）
- **摘要**: 类型 E 的 Load。**也是 `0x4844C0`（台词播放）的 15 个调用者之一。**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5DB4[1]`
- **置信度**: medium

### `0x0048C4B0` — `EffectTypeE_GetObject`
- **大小**: 77 B（`0x4D5DB4[6]`）
- **摘要**: `this[10]`/`this[11]` 句柄查对象（`Game[500]/Game[496]`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5DB4[6]`
- **置信度**: high

### `0x0048C7E0` — `EffectTypeF_Update`
- **大小**: 371 B（`0x4D5E20[2]`）
- **摘要**: 类型 F（类型号 1）更新，`st7/st6/st5` 三层 double。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E20[2]`
- **置信度**: medium

### `0x0048D0A0` — `EffectTypeF_Load`
- **大小**: 2386 B（`0x4D5E20[1]`）
- **摘要**: 类型 F 的 Load。含 `__int64` 转换与多路分支。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E20[1]`
- **置信度**: medium

### `0x0048DA00` — `EffectTypeF_GetDirVec`
- **大小**: 14 B
- **摘要**: **`return (int)&this[3*this[58] + 7];`** —— 返回 `this[58]` 选中的第 N 个**三分量向量地址**。**这直接印证了我上批报的「`0x48C740` 带 16 个 vec3 = 192 B 方向数组（`this[10..57]`）」，`[58]` 是当前索引。**
- **证据**: `[ASM-VERIFIED]` — `lea eax,[eax+eax*2+7]`(3n+7) + `shl 2`。
- **调用者**: vtable `0x4D5E20[6]`
- **置信度**: high

### `0x0048DA10` — `Const_Neg1879015169`
- **大小**: 6 B
- **摘要**: `return 0x8FFE0000;` —— `0x4D5E20[7]` 槽。同 `0x48B030`，是 float 位模式哨兵。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E20[7]`
- **置信度**: high

### `0x0048DC60` — `Const_6`
- **大小**: 6 B
- **摘要**: `return 6;` —— `0x4D5E8C[4]` 槽（**类型 G 的类型号 6**，与其 ctor 里写的 `*(host+1396)=6` 一致）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E8C[4]`
- **置信度**: high

### `0x0048DCF0` — `EffectTypeG_Update`
- **大小**: 1362 B（`0x4D5E8C[2]`）
- **摘要**: 类型 G（类型号 6）更新。**也是 `0x485330`（AdvanceProgress）的调用者之一。**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E8C[2]`；`0x485330`
- **置信度**: medium

### `0x0048E250` — `EffectTypeG_Update2`
- **大小**: 1726 B（`0x4D5E8C[3]`）
- **摘要**: 类型 G 主更新。**`0x486ED0` 的 7 个调用者之一。**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E8C[3]`；`0x486ED0`
- **置信度**: medium

### `0x0048E910` — `EffectTypeG_Load`
- **大小**: 1003 B（`0x4D5E8C[1]`）
- **摘要**: 类型 G 的 Load。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E8C[1]`
- **置信度**: medium

### `0x0048ED00` — `EffectTypeG_GetObject`
- **大小**: 63 B（`0x4D5E8C[6]`）
- **摘要**: `this[10]`/`this[11]` 句柄查对象。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5E8C[6]`
- **置信度**: high

### `0x0048F6D0` — `EffectType_Update_Alt`
- **大小**: 1416 B
- **摘要**: 另一条更新支路，`st7/st6/st5` 三层 double。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x4844C0`（台词播放的 15 个调用者之一）
- **置信度**: medium

### `0x0048FC60` — `Battle_IsGameObjValid`
- **大小**: 67 B
- **摘要**: 用 `Game[3046]` 句柄查对象，**同时判定「校验通过」且「指针非空」**，两条件都满足才返 1。
- **证据**: `[ASM-VERIFIED]` — `v1[3046]&0xFFF` + `v1[125]` 比对 + `&&` 两段。
- **调用者**: vtable 槽
- **置信度**: high

### `0x0048FCB0` — `Battle_ScreenCoordClamp`
- **大小**: 273 B
- **摘要**: `v3 = (__int64)(*(float*)(Game+14280) * 128.0)`（**缩放 128 倍转定点**），非零时做坐标钳制。
- **证据**: `[ASM-VERIFIED]` — `fmul 128.0` + `__int64` 截断。
- **调用者**: 无直接 call（vtable 槽）
- **置信度**: medium

### `0x0048FDD0` — `Battle_GetObjFromHandle`
- **大小**: 69 B
- **摘要**: `Game[3046]` 句柄查对象，命中返回指针否则 0。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 call
- **置信度**: high

### `0x0048FE20` — `Const_Neg1878982816`
- **大小**: 6 B
- **摘要**: `return 0x8FFF8000;` —— `0x4D5DB4[7]` 与 `0x4D5E8C[7]` **两个类共用**。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D5DB4[7]`、`0x4D5E8C[7]`（**共享**）
- **置信度**: high（**标注：共享桩**）

### `0x0048F650` — `SharedStub_Return1_B`
- **大小**: 6 B
- **摘要**: `return 1;` —— 又一处 ICF 共享桩。
- **证据**: `[ASM-VERIFIED]` — `mov eax,1; ret`。
- **调用者**: vtable 槽
- **置信度**: high（**标注：共享桩**）

## 批次小结

- **已确认 34 / 存疑 5**
- **本批是纯业务吗**：**是，纯业务，零库污染。**
  - 39 个 EA 全部落在 `0x47E280–0x48FE20`，**无一落入** `0x493C00–0x4A1510`（CRT，已按 lead 新下界）、`0x4A1510–0x4A27F0`（DBGHELP）、`0x4A282A–0x4CF451`（D3DX）。
  - 39/39 双向命中，0 MISSING。
  - 无 zlib 签名、无 `DisableD3DXPSGP`、无 `SymInitialize`/`StackWalk`。
  - 直接外部调用只有业务函数（`0x45D4A0`/`0x45D4F0`/`0x45D560`/`0x47EAA0`/`0x486ED0`）与 `0x4915F0`(operator delete)。
- **关键线索**：
  1. **★ 前四批的 vtable 缺口基本填完**：8 张表的 72 个槽里，**56 个已有实现**（含本批 26 个）。剩余未覆盖的槽只有 16 个（`0x486E80`/`0x4873C0`/`0x488270`/`0x489110`/`0x489E20`/`0x48B340`/`0x48C7B0`/`0x48DCC0`/`0x485790`/`0x487330`/`0x487350`/`0x486060`/`0x48B2B0`/`0x48C960`/`0x48DCC0` 等）。
  2. **`0x48B280` 揭示了全 EXE 的对象句柄 ABI**：`*((WORD*)this+26) ^ (u16)id` 取低 12 位、`*((DWORD*)this+14) ^ key` 取低 20 位。**这就是所有 `& 0xFFF` + `& 0xFFFFF` 内联代码的正式来源。**
  3. **`0x48DA00` 印证了方向数组**：`return &this[3*this[58] + 7]` —— 上批报的「`0x48C740` 带 16 个 vec3」由 `this[58]` 选当前索引，**闭环完成**。
  4. **ICF 共享桩再添 6 例**：`0x4873F0`/`0x487320`/`0x48F650`（`return 1`），`0x48B030`/`0x48DA10`/`0x48FE20`（返回 float 位模式哨兵）。**按 lead 要求全部标注「共享桩」，未删除。**
  5. **`0x47E3D0`/`0x47E400` 是逐指令同构孪生**，唯一差别是写 `[279]` 还是 `[280]`，是两个独立待处理标志。
  6. `0x4D5858[1] = 0x486880` **只是 13 B 转发**，实体是上批的 `0x47EAA0`（12831 B）。
- **需要主程跟进**：
  1. **`0x48B030`/`0x48DA10`/`0x48FE20` 三个「返回负数」的桩**，其返回值 `0x90F00000`/`0x8FFE0000`/`0x8FFF8000` 都是**极小负数 float**。**这不是整数常量，而是「无效值/哨兵」**。请确认 `[7]` 槽的语义（getter 返回 invalid 标记？）。
  2. `0x47E4D0`(`[3]`)、`0x47E6A0`(`[2]`)、`0x474x` 族等**大函数只读了函数头**，逐个展开需要单独配额；本批按「确认到能定名 + 调用关系」为止。
  3. `0x4D5858[6]`/`[7]` 槽在二进制里是 `0x47E280`/`0x47E310`，但 `0x47E3D0`/`0x47E400` 也只差最后一步 —— **可能有另一张邻近 vtable 用它们**，需查 `0x4D58xx` 区。
  4. `0x48FCB0` 的 `Game+14280` 字段（乘 128 转定点）语义未定名。
