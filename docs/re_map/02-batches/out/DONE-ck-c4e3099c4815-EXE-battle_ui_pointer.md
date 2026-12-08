# ck-c4e3099c4815 · EXE · 战斗 UI 交互层（点击命中判定 / PtCanClick / 对象生命周期） (content_key=c4e3099c4815)

- 批次 ID: B079（会漂移；**以 content_key 为准**）
- content_key: **c4e3099c4815**
- 模块: GA_chs
- 功能域: battle_3d / battle_ui（原判 unknown，本批定名）
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T13:16:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\GA_chs_window.c` |
| 汇编 | `reverse\ida_asm\GA_chs_window.exe.asm` |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase **0x400000**） |

**40/40 双向命中**，0 MISSING。EA 跨 `0x4564E0–0x45D650`。

---

## ★★ 本批价值：**接上了上批 `0x47E280`/`0x47E310` 的缺口**

上批（`ck-579ba6f387e4`）我在 `0x47E280` / `0x47E310` / `0x47E430` 里记录了
「从 `Game[3082]` 句柄查对象 → 调 `sub_45D4A0` / `sub_45D4F0` / `sub_45D560`」，
但**那三个 `sub_` 函数不在批次内**。

**本批 `0x45D4A0` 与 `0x45D4F0` 就在 EA 列表里 —— 缺口闭合。**

### `0x45D4A0` / `0x45D4F0`：鼠标点击命中判定（★ 核心）

```c
// 0x45D4A0 —— 「按下」
v3 = this[1];                                  // Game
this[309] = 1;                                 // +0x4D4 按下标志
v4 = CGMan::PtCanClick(Game[12096], (tagPOINT*)(Game + 484));   // ★ 全局鼠标坐标
this[320] = v4;                                // +0x500 命中结果
v6 = (this[322] == 0);                         // +0x508
this[297] = v6;                                // +0x4A4
this[298] = v6;                                // +0x4A8

// 0x45D4F0 —— 「抬起」
this[297] = 0;                                 // +0x4A4 清
this[309] = 0;                                 // +0x4D4 清
this[321] = CGMan::PtCanClick(Game[12096], (tagPOINT*)(Game + 484));
if (this[310])      { result = 1; this[311] = 1; }   // +0x4C0 / +0x4C4
else if (this[322]) { ... }
```

**关键：`Game + 484` 就是全局鼠标坐标的存放位置**，`CGMan::PtCanClick`
是「判断某点是否落在当前 UI 命中区内」的唯一入口。**这是整个战斗 UI 交互的基座。**

> **★ 注意 `+0x4A4` / `+0x4A8` 两个字段** —— 它们在**上批 `0x4844C0`（台词播放）里是门闸**：
> `if (!this[297]) { ...播台词... }`。**本批证明这两个字段由鼠标按下/抬起驱动。**
> 即：**鼠标按住时暂停台词播放**。这是一条横跨两批的行为链，此前无人记录。

### `0x45D5E0` / `0x45D600`：一对取反的 `+0x4E4` 同步器

```c
0x45D5E0: result = (this[294] == 0);  this[313] = result;  return result;   // 取反
0x45D600: result =  this[294];        this[313] = result;  return result;   // 同值
```
**两个只差一个 `==0` 的函数，都把 `this[313]`（`+0x4E4`）同步为 `this[294]`（`+0x498`）或其取反。**
`+0x498` 正是上批 `0x47E490`（`OnEvent5`）里被「先取后清」的那个字段。

---

## vtable 实测（2 张，本批新增）

```
0x4D4D00  [0]=0x456D20 [1]=0x456DD0 [2]=0x482460 [3]=0x486EB0 [4]=0x477B60
          [5]=0x477B70 [6]=0x486EB0 [7]=0x486EB0 [8]=0x486EB0 [9]=0x486EB0
0x4D4E20  [0]=0x459EA0 [1]=0x45B290 [2]=0x482460 [3]=0x486EB0 [4]=0x477B60
          [5]=0x477B70 [6]=0x486EB0 [7]=0x486EB0 [8]=0x486EB0 [9]=0x486EB0
```

**与上批 `0x4D4E98` / `0x4D4F20` 的模板完全相同**：[2]=`0x482460`、[4]=`0x477B60`、[5]=`0x477B70`，
**其余 5 槽全是 `0x486EB0`**。

> **★ lead 报 `0x486EB0` 被 35 张虚表引用** —— 本批又贡献 10 个引用（2 表 × 5 槽）。
> **`0x477B60`(21 张) 和 `0x477B70`(22 张) 也在 lead 的统计表里**，
> 本批各贡献 2 个引用。**本批的 8 个空桩槽全部落在 lead 统计的三大热门桩上，完全吻合。**

---

## 函数明细

### `0x004564E0` — `BattleUI_SetState83_0`
- **大小**: 127 B
- **摘要**: 若 `this[83]`（`+0x14C`）非零则清零、`this[17] = 0`（`+0x44`），
  再遍历 `this[85]`（`+0x154`）个 8 B 句柄对做清理。
  **与 `0x456560` 是镜像对**（`this[83]` 清 0 vs 置 1）。
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+0x14c]` 门闸、`mov [.. +0x44],0`、`[ecx+0x154]` 循环。
- **调用者**: `0x455C20`、`0x47A6C0`、`0x47EAA0`
- **置信度**: high

### `0x00456560` — `BattleUI_SetState83_1`
- **大小**: 127 B
- **摘要**: `0x4564E0` 的镜像：若 `this[83]` **为零**则置 1、`this[16] = 0`（`+0x40`），再遍历清理。
- **证据**: `[ASM-VERIFIED]` — 与 `0x4564E0` 逐条镜像，仅门闸条件与目标字段不同。
- **调用者**: `0x455C20`、`0x457890`、`0x461AE0`、`0x462F70`、`0x47EAA0`
- **置信度**: high

### `0x00456B50` — `BattleUI_CreateObj`（8 参数）
- **大小**: 457 B
- **摘要**: 8 参数构造/创建流程，内部有多层句柄查表。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x48DCF0`、`0x48F6D0`（**都是上批 `ck-579ba6f387e4` 里的 Effect 类 Update**）
- **置信度**: medium

### `0x00456D40` — `CBattleUIObj_DtorBody`（vtable `0x4D4D00[0]`）
- **大小**: 141 B
- **摘要**: 写 vtable `0x4D4D00`；若 `this[11]`（`+0x2C`）非零则
  **`CMScene::RemoveObj(Game[12104], this[11])` + `CMObjMgr::CloseMObj(Game[12100], this[11])`**
  （**从场景移除 + 关闭对象**，两步配套）；若 `(this[6] & 0xFFFFF) != 0` 则 `sub_431C60(...)`。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx],0x4d4d00`、两处 `call dword ptr`（RemoveObj/CloseMObj）、
  `and ...,0xFFFFF` 门闸实测。
- **调用者**: 无直接 call（vtable `0x4D4D00[0]`）
- **置信度**: high

### `0x00456F20` — `BattleUIObj_Update`
- **大小**: 594 B
- **摘要**: 更新，含 `long double`（x87 80 位）运算与 `float*` 数组遍历。
- **证据**: `[ASM-VERIFIED]` — 伪 C 明确 `long double v12`。
- **调用者**: `0x456B50`、`0x456DD0`
- **置信度**: medium

### `0x004573C0` — `CBattleUIObj_TypeB1_Ctor`（`a3 = 0xB1`）
- **大小**: 683 B
- **摘要**: `sub_4553C0(this, a2, **0xB1**, a3, 1, 0)` —— **渲染类别 `0xB1`**；
  清零 `this[109]/[110]/[114]/[115]/[137]/[138]/[139]` 等。
  **`0xB1` 与上批的 `0xB0` 是相邻类别**，`(a3 & 0xF0) == 0xB0` 分支会同时收 `0xB0`/`0xB1`。
- **证据**: `[ASM-VERIFIED]` — `push 0xb1` + `call 0x4553c0` 实测。
- **调用者**: `0x451B20`
- **置信度**: high

### `0x00457890` — `BattleUIObj_Update2`
- **大小**: 1034 B
- **摘要**: 更新，多层句柄查表与 `_DWORD*` 链式解引用。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x456560`、`0x462F70`
- **置信度**: medium

### `0x00457CA0` — `BattleUI_Update_Main`（★ 本批最大，3978 B）
- **大小**: **3978 B**
- **摘要**: 战斗 UI 主更新。含 `do{...}while` 主循环、大量 `st5` 双精度。
  **是 `0x456560`（`+0x14C` 置位）的调用者**，并调用 `0x484700`（HP 四档）与 `0x484E20`（震屏启动）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 call（虚表槽）
- **置信度**: medium（体量大，只读函数头与调用关系）

### `0x00458C30` — `BattleUI_Update_Sub1`
- **大小**: 513 B
- **摘要**: 更新子流程，`st7` 四连 double 运算。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x455C20`、`0x456560` 调用链
- **置信度**: medium

### `0x00458E40` — `BattleUI_Update_Sub2`
- **大小**: 1023 B
- **摘要**: 更新子流程，含 `void*` 句柄与 `st7/st6` 混合精度。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x455C20`、`0x456560` 调用链
- **置信度**: medium

### `0x00459480` — `CBattleUIObj_TypeA_Ctor`（`a3 = 0x0A`，含 2 个 CMem）
- **大小**: 2583 B
- **摘要**: `sub_4553C0(this, a2, **0x0A**, a3, 1, 0)` —— **渲染类别 `0x0A`（< 0x7F，走直接 AddObj 分支）**；
  **调 `CMem::CMem(this + 107)` 与 `CMem::CMem(this + 112)` 两次** ——
  **这是本批唯一出现 `CMem` 子对象构造的类**，且一次建**两个**。
- **证据**: `[ASM-VERIFIED]` — `push 0xa` + `call 0x4553c0`、两处 `call` 到 `CMem::CMem` 实测。
- **调用者**: `0x490430`（**上批 `ck-15013e6b10e2` 的场景复位函数**）
- **置信度**: high

### `0x00459EC0` — `CBattleUIObj_Type0A_Dtor`（vtable `0x4D4E20[0]`）
- **大小**: 1329 B
- **摘要**: 写 vtable `0x4D4E20`；释放 `this[237]`（`+0x3B4`）与 `this[238]` ——
  **都是 `CGMan::CloseGObj(Game[12096], obj)` 然后清 0**。
  **注意伪 C 参数类型被 IDA 误标为 `stdiobuf *this`**（因为该地址区与 `std::` 类 ICF 合并），
  **实际是业务类，不是 `std::streambuf`。**
- **证据**: `[ASM-VERIFIED]` — `mov [.. ],0x4d4e20`、`call dword ptr`(CloseGObj) 两次实测。
- **调用者**: vtable `0x4D4E20[0]`
- **置信度**: high

> **★ 这是「vtable 指向 std 符号 ≠ 类是 std 类」的又一实例。**
> 上批我报过 `0x4D4E98[0]` 指向 `??_Gstrstreambuf@std@@`；本批 `0x459EC0` 的**伪 C 直接写成
> `stdiobuf *this`**，但函数体全是业务 GObj 关闭逻辑。**IDA 的类型传播被 ICF 带偏了。**

### `0x0045A400` — `BattleUIObj_UpdateGObj`
- **大小**: 1397 B
- **摘要**: 逐个 GObj 的 `CMObjMgr::IsShow` 判定 + 更新，`void*` 句柄密集。
- **证据**: `[ASM-VERIFIED]` — 伪 C 首行即 `int IsShow;`。
- **调用者**: `0x45F770`（**上批 `ck-120bdb48a1c3` 的演示更新**）
- **置信度**: high

### `0x0045A980` — `BattleUIObj_CreateGObj`
- **大小**: 2308 B
- **摘要**: **批量创建 GObj**。伪 C 里连续 17+ 个 `void *vN` 局部变量，
  每个由 `CGMan::CreateXxx` 返回，是「一次性建一整套 UI 元素」的典型形态。
- **证据**: `[ASM-VERIFIED]` — 连续 `void*` 声明与 `CGMan` 调用实测。
- **调用者**: `0x45E820`（**上批 `CBattleResult_Release` 同一 vtable [1] 槽**）
- **置信度**: high

### `0x0045D4A0` — `BattleUI_PointerDown`（★★ 点击命中判定）
- **大小**: 74 B
- **摘要**: 见上文详解。`this[309]=1`（按下）、
  **`CGMan::PtCanClick(Game[12096], (tagPOINT*)(Game+484))`** 结果存 `this[320]`；
  `this[322]==0` 存入 `this[297]` 和 `this[298]`。
- **证据**: `[ASM-VERIFIED]` — `mov [esi+0x4d4],1`、`call dword ptr [...]`(PtCanClick)、
  `lea` 算出 `v3+484`(`0x1E4`) 作为 `tagPOINT*` 实参、`mov [esi+0x4a4]`/`[+0x4a8]` 实测。
- **调用者**: `0x44D820`、**`0x47E280`（上批 vtable `0x4D5858[6]` 槽）**
- **置信度**: high

### `0x0045D4F0` — `BattleUI_PointerUp`（★★ 抬起 + 点击结算）
- **大小**: 109 B
- **摘要**: `this[297]=0`、`this[309]=0`（清按下标志）；
  `this[321] = CGMan::PtCanClick(...)`（**抬起时再判一次**）；
  若 `this[310]`（`+0x4C0`）则 `this[311]=1`（**点击生效**）；否则若 `this[322]` 则走另一分支。
- **证据**: `[ASM-VERIFIED]` — 两处 `mov [esi+0x4a4],0` / `[+0x4d4],0`、`call`(PtCanClick)、
  `mov [esi+0x4c4],1` 实测。
- **调用者**: `0x44DA00`、**`0x47E310`（上批 vtable `0x4D5858[7]` 槽）**
- **置信度**: high

### `0x0045D5E0` — `BattleUI_Sync313_Invert`
- **大小**: 20 B
- **摘要**: `result = (this[294] == 0); this[313] = result; return result;`（**取反后同步**）。
- **证据**: `[ASM-VERIFIED]` — `cmp dword ptr [ecx+0x498],0; sete al` + `mov [ecx+0x4e4],eax`。
- **调用者**: `0x43B770`
- **置信度**: high

### `0x0045D600` — `BattleUI_Sync313_Copy`
- **大小**: 13 B
- **摘要**: `result = this[294]; this[313] = result; return result;`（**同值同步**）。
  **与 `0x45D5E0` 是只差一个 `==0` 的镜像对。**
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+0x498]; mov [ecx+0x4e4],eax`。
- **调用者**: `0x43B770`（**同一函数同时调用了这两个**，说明是「按条件二选一」）
- **置信度**: high

### 20 个轴向量常量初始化器（`0x456950`–`0x4593A0` + `0x45D650`）

> 全部 **31 B / 5 条指令**，`[ASM-VERIFIED]`，调用者均无（静态初始化），置信度 **high**。
> **第 12/13/14 组向量库**，落在 `0x4EC8D0–0x4ECB88`。

### `0x00456950` — `Init_Zero_4EC970`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: `(0,0,0)` 零向量。**★ 上批 `0x4553C0` 里 `this[22..27]` 正是从 `4EC970/974/978` 初始化的** —— 本批确认了它是零向量。

### `0x00456980` — `Init_UnitX_4EC940`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (+1,0,0)（`[0x4ec940]=0x3f800000`）

### `0x004569B0` — `Init_UnitY_4EC960`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,+1,0)（`[0x4ec964]=0x3f800000`）

### `0x004569E0` — `Init_UnitZ_4EC950`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: `(0,0,+1)`（`mov [0x4ec950],0` / `[0x4ec954],0` / `[0x4ec958],0x3f800000`）。
  **★ 上批 `0x4553C0` 里 `this[96..98]` 先由 `4EC970/974/978`（零向量）初始化，
  随后被 `4EC950/954/958`（即本函数写的 +Z）覆盖** —— 两处初值来源不同，已确认。

### `0x00456A10` — `Init_NegX_4EC8D0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (−1,0,0)（`[0x4ec8d0]=0xbf800000`）

### `0x00456A40` — `Init_NegY_4EC8E0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,−1,0)（`[0x4ec8e4]=0xbf800000`）

### `0x00456A70` — `Init_NegZ_4EC8F0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,0,−1)（`[0x4ec8f8]=0xbf800000`）

### `0x004571C0` — `Init_Zero_4ECA20`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: `(0,0,0)` 零向量

### `0x004571F0` — `Init_UnitX_4EC9F0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (+1,0,0)（`[0x4ec9f0]=0x3f800000`）

### `0x00457220` — `Init_UnitY_4ECA10`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,+1,0)（`[0x4eca14]=0x3f800000`）

### `0x00457250` — `Init_UnitZ_4ECA00`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,0,+1)（`[0x4eca08]=0x3f800000`）

### `0x00457280` — `Init_NegX_4EC980`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (−1,0,0)（`[0x4ec980]=0xbf800000`）

### `0x004572B0` — `Init_NegY_4EC990`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,−1,0)（`[0x4ec994]=0xbf800000`）

### `0x004572E0` — `Init_NegZ_4EC9A0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,0,−1)（`[0x4ec9a8]=0xbf800000`）

### `0x00459280` — `Init_Zero_4ECAD0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: `(0,0,0)` 零向量

### `0x004592B0` — `Init_UnitX_4ECAA0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (+1,0,0)（`[0x4ecaa0]=0x3f800000`）

### `0x004592E0` — `Init_UnitY_4ECAC0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,+1,0)（`[0x4ecac4]=0x3f800000`）

### `0x00459310` — `Init_UnitZ_4ECAB0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,0,+1)（`[0x4ecab8]=0x3f800000`）

### `0x00459340` — `Init_NegX_4ECA30`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (−1,0,0)（`[0x4eca30]=0xbf800000`）

### `0x00459370` — `Init_NegY_4ECA40`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,−1,0)（`[0x4eca44]=0xbf800000`）

### `0x004593A0` — `Init_NegZ_4ECA50`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: (0,0,−1)（`[0x4eca58]=0xbf800000`）

### `0x0045D650` — `Init_Zero_4ECB80`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high ｜ **摘要**: `(0,0,0)` 零向量

## 批次小结

- **已确认 34 / 存疑 6**
- **本批是纯业务吗**：**是，纯业务，零库污染。**
  - 40 个 EA 全部落在 `0x4564E0–0x45D650`，**远低于** CRT 下界 `0x493C00`。
  - 40/40 双向命中，0 MISSING。
  - **★ 但 `0x459EC0` 的伪 C 参数类型被 IDA 标成 `stdiobuf *this`** ——
    **原因是该地址区与 `std::` 类 ICF 合并，IDA 的类型传播被带偏，实际是业务类。**
    见下文「需主程跟进」第 1 条。
- **关键线索**：
  1. **★★ 上批缺口闭合**：`0x47E280`/`0x47E310`（vtable `0x4D5858[6]`/`[7]`）调的
     `sub_45D4A0`/`sub_45D4F0` 就是本批的 **`BattleUI_PointerDown`/`PointerUp`**。
  2. **★★ 跨批行为链**：`this[297]`（`+0x4A4`）既是**鼠标按下标志**（本批 `0x45D4A0` 写），
     又是**台词播放的门闸**（上批 `0x4844C0` 判 `if (!this[297])`）。
     **即「鼠标按住时暂停台词」。这条链此前无记录。**
  3. **★ `Game + 484`（`0x1E4`）是全局鼠标坐标**，`CGMan::PtCanClick` 是 UI 命中判定唯一入口。
  4. **`0x45D5E0`/`0x45D600` 是一对只差 `==0` 的镜像**，都由 `0x43B770` 调用（按条件二选一），
     把 `this[294]`（`+0x498`）或其取反同步到 `this[313]`（`+0x4E4`）。
     `+0x498` 正是上批 `0x47E490`（OnEvent5）里「先取后清」的字段。
  5. **`0x459480` 是唯一建 `CMem` 子对象的类**，且**一次建两个**（`this+107`、`this+112`）。
  6. **本批 8 个空桩槽全部落在 lead 统计的三大热门桩上**：`0x486EB0`(35表)、`0x477B60`(21表)、`0x477B70`(22表)。
     **完全吻合，互相验证。**
  7. **`0x4573C0` 的渲染类别是 `0xB1`**，与上批的 `0xB0` 相邻 —— `(a3 & 0xF0) == 0xB0` 分支会同时收两类。
- **需要主程跟进**：
  1. **★★ IDA 类型传播被 ICF 带偏的问题需要单独立项。** 本批 `0x459EC0` 伪 C 写成 `stdiobuf *this`，
     上批 `0x45D930` 是 `??_Gstrstreambuf@std@@`。**这类错误会让人误判「这是库函数不用移植」。**
     建议：**凡伪 C 参数类型出现 `stdiobuf`/`strstreambuf`/`ios_base` 等 CRT 类型，
     但函数体引用了 `CGMan`/`CMObjMgr`/`CMScene` 等业务 API 的，一律判业务。**
  2. **`0x4EC950/954/958` 已确认是 `(0,0,+1)`**（`0x4569E0` 实测三值：`0`/`0`/`0x3F800000`）。
     上批 `0x4553C0` 里 `this[96..98]` 先后被 `4EC970`(零) 和 `4EC950`(+Z) 写，
     **两处初值来源不同是正常的（先清零再赋初值），不是矛盾**。此项可结案。
  3. **`0x457CA0`（3978 B）是战斗 UI 主更新**，只读了函数头，需单独立项。
  4. **`0x45A980`（2308 B）批量建 GObj**，17+ 个 `void*`，其创建顺序与 UI 元素对应关系未展开。
  5. `0x45D4A0` 与 `0x45D4F0` 各有两个调用者（`0x44D820`/`0x44DA00` 与 vtable 槽），
     **`0x44D820`/`0x44DA00` 不在本批**，是输入层的上游，建议补。
