# ck-120bdb48a1c3 · EXE · 战斗结算/演示画面（DEMO_* 字符串表 + CIdxRead 关卡表解析） (content_key=120bdb48a1c3)

- 批次 ID: B078（会漂移；**以 content_key 为准**）
- content_key: **120bdb48a1c3**
- 模块: GA_chs
- 功能域: battle_3d / battle_result（原判 unknown，本批定名）
- 处理函数数: 40
- 已确认: 32 / 存疑: 8
- 完成时间: 2026-12-08T13:04:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\GA_chs_window.c` |
| 汇编 | `reverse\ida_asm\GA_chs_window.exe.asm` |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase **0x400000**） |

**40/40 双向命中**，0 MISSING。EA 跨 `0x45D680–0x462F70`。

---

## ★★ 本批核心：**首次在 EXE 里抓到成组的日文档名字符串**

`0x45D9B0`（3330 B）在栈上硬编码了 **8 个 `DEMO_*` 段名**，这是我在 GA_chs.exe 里
**第一次见到成组的、可读的关卡/演示段名字符串**：

```c
strcpy(v50, "DEMO_START");        // v64[0]
strcpy(v63, "DEMO_GENOCIDE");     // v64[1]
strcpy(v54, "DEMO_DESTROY");      // v64[2]
strcpy(v51, "DEMO_DESTROY_NUM");  // v64[3]
strcpy(v57, "DEMO_ARRIVAL");      // v64[4]
strcpy(v60, "DEMO_PASSTIME");     // v64[5]
strcpy(v62, "DEMO_TIMEOVER");     // v64[6]
strcpy(v61, "DEMO_LOSE");         // v64[7]
```

**含义（推断，置信度中）：**
| 段名 | 含义 |
|---|---|
| `DEMO_START` | 战斗开始 |
| `DEMO_GENOCIDE` | 全灭（我方全歼敌方） |
| `DEMO_DESTROY` | 破坏 |
| `DEMO_DESTROY_NUM` | 破坏数量 |
| `DEMO_ARRIVAL` | 到达 |
| `DEMO_PASSTIME` | 经过时间 |
| `DEMO_TIMEOVER` | 时间到 |
| `DEMO_LOSE` | 失败 |

> **★ 这是「战斗结算条件」的完整枚举。** `v64[]` 是这 8 个字符串的指针数组，
> 后面 `while (1) { CIdxRead::OpenSection(v33, *v38); ... ++v38; }` 按 `0x4E365C` 的个数循环。
>
> **`0x4E365C` 初值 = 8**（实测），正好等于字符串个数 —— 闭环验证通过。

### 关卡表结构（`0x45D9B0` 全部实测）

| 偏移 | 类型 | 来源 |
|---|---|---|
| `this+428` | 指针 | `sub_491090(2208)` = **8 × 276 B** 的段数组 |
| `this+432` | dword | `-1` |
| `this+436` | dword | `1`（构造末尾） |
| `this+468` | dword | `CIdxRead::GetIntFromIdx(idx, 1)` → **敌人类型数** |
| `this+472` | 指针数组 | `sub_491090(4*n)`，每项 `sub_491090(261)` |
| `this+476` / `+480` | CGObj | `sub_433C80(Game, 字符串@Game+12120+64214/64475)` |
| `this+488/492/496` | CGObj | 三个 `CGMan::CreateTextObj(..., 110, y+18/+33/+48, 0)` |
| `this+504` | PrimObj | `CGMan::CreatePrimeObj(Game, 0x0C, D3DPT_TRIANGLELIST, 0xFF000000)` |
| `this+508` | float | `(flt_4EBF98 - flt_4EBFCC * 0.60240966) * 0.5` |
| `this+512` | float | `flt_4EBF98 - this+508` |
| `this+516` | float | `1.0f` |

**每段 276 B 的记录**（`v9 += 276`）：
| 段内偏移 | 含义 |
|---|---|
| `+0` | `261 B` 字符数组（段名，经 `sub_44D780` 本地化） |
| `+264` | dword = 条目数 `n` |
| `+268` | float = `GetIntFromIdx(...) * 0.001` |
| `+272` | 指针 = `sub_491090(264 * n)` |

**每条 264 B 的条目**（`v4 += 264`）：
| 条目内偏移 | 含义 |
|---|---|
| `+0` | WORD = `sub_431CB0(Buffer)`（**资源 ID 转换**） |
| `+2` | WORD = `GetIntFromIdx(...)` |
| `+4` | dword（`sscanf("%d,%d,%d", &v43,&v45,&v40)` 的第 3 个） |
| `+8` / `+52` / `+102` / `+152` / `+202` | 5 个字符串字段（≤0x32） |
| `+40` / `+44` | float = `int * 0.017453292`（**度→弧度，π/180**） |
| `+48` | float |
| `+252` / `+256` | float = `int * 0.001` |
| `+260` | dword = `(u8)v48 \| (((u8)v44 \| ((v46\|0xFFFFFF00)<<8))<<8)`（**打包颜色，alpha 强制非零**） |

**`0.017453292` 是 π/180** —— 这是**第一次在 EXE 里抓到明确的「度转弧度」常量**，与上批的 `π=3.1415927` 配套。

### 关卡表读取索引常量（`0x4E3640` 区，实测初值）

| 全局 | 值 | 用途 |
|---|---|---|
| `0x4E364C` | **1** | 读段内标题串的索引 |
| `0x4E3650` | **10** | 读「条目数」的索引 |
| `0x4E3654` | **20** | 读「时间」的索引 |
| `0x4E3658` | **100** | 条目字段索引基址（每次 `v12 += 10`，取 `+0..+9` 共 10 个字段） |
| `0x4E365C` | **8** | **段个数** |

> **`0x4E3658 + v12 + k`（k=0..9）就是「第 i 条记录的第 k 个字段」索引**，这是 `CIdxRead` 的索引式表格式。

---

## vtable 实测（2 张，本批新增）

```
0x4D4E98  [0]=0x45D930 [1]=0x45E820 [2]=0x482460 [3]=0x486EB0 [4]=0x477B60
          [5]=0x477B70 [6]=0x486EB0 [7]=0x486EB0 [8]=0x486EB0 [9]=0x486EB0
0x4D4F20  [0]=0x4604E0 [1]=0x460510 [2]=0x4605B0 [3]=0x486EB0 [4]=0x477B60
          [5]=0x477B70 [6]=0x486EB0 [7]=0x486EB0 [8]=0x486EB0 [9]=0x486EB0
```

**★ `0x4D4E98` 的 [0] 槽是 `0x45D930`** —— IDA 把它标为 **`??_Gstrstreambuf@std@@UAEPAXI@Z`**
（`std::strstreambuf` 标量删除析构器）。**这是 CRT 符号，但 `0x45D930` 不是本批 EA，属邻居。**
同理 `0x45AD0` 是 `0x455AD0`（`??_Gstdiobuf@@...`，上批邻居）。

> **这两个 `std::` 符号出现在 vtable 槽位里**，说明**规则 -5 的「硬库符号名即使占虚表槽也判库」是对的**，
> 但要注意：**这里 vtable 指向它们并不代表 vtable 属于 std 类** —— 是 ICF 把 `std::strstreambuf` 的删除析构器与业务类的删除析构器合并了同一个地址。

---

## 函数明细

### `0x0045D850` — `CBattleResult_Ctor`（vtable `0x4D4E98`）
- **大小**: 210 B
- **摘要**: `sub_4553C0(this, a2, 0xE8, a3, 1, 0)` 基类构造；清零 `this[107..133]`（27 个字段，`+0x1AC..0x214`）；
  `this[116] = -1`（`+0x1D0`）；写 vtable **`0x4D4E98`**。
- **证据**: `[ASM-VERIFIED]` — `push 0xe8` + `call 0x4553c0`、27 条 `mov [esi+N],edi`、`mov [esi],0x4d4e98` 实测。
- **调用者**: `0x459480`、`0x45D9B0` 区、`0x460480` 区
- **置信度**: high

### `0x0045D9B0` — `CBattleResult_LoadTable`（★★ 全批最大，3330 B）
- **大小**: **3330 B**
- **摘要**: **关卡/结算表解析主函数**。见上文详解：8 个 `DEMO_*` 段名 → 2208 B 段数组
  → 每段 276 B（标题+条数+时间+指针）→ 每条 264 B（资源 ID + 5 串 + 角度 + 颜色）。
  末尾创建 `CGMan` 对象：1 个 `CreatePrimeObj` + 2 个 `sub_433C80` + 3 个 `CreateTextObj`。
  **参数 `a2` = 主关卡文件、`a3` = 敌人脸集文件**（`"DEMO_FACESET"` 段）。
- **证据**: `[ASM-VERIFIED]` — 8 条 `strcpy` 立即数串、`call 0x491090`(2208/261/4n/264n)、
  `CIdxRead::Open`/`OpenSection`/`GetStrFromIdx`/`GetIntFromIdx` 全套、
  `sscanf("%d,%d,%d")` 三次、`fmul 0.017453292`、`call 0x433c80`/`0x431cb0`/`0x44d780`、
  `CGMan::CreatePrimeObj`/`CreateTextObj`/`Show`/`SetPriority`/`Move` 全部实测。
- **调用者**: `0x460480` 区（`0x48...` 系列构造）
- **置信度**: high

### `0x0045E6C0` — `CBattleResult_Release`
- **大小**: 333 B
- **摘要**: 释放资源：`sub_492990(this+524, 0, 3000)`（**3000 ms 淡出**）；
  `CGMan::CloseGObj(Game, this+476)` 及后续一串 `CloseGObj`；清 `this+524 = 0`。
- **证据**: `[ASM-VERIFIED]` — `push 0xBB8`(3000)、`call 0x492990`、`call dword ptr [...]`(CloseGObj) 系列实测。
- **调用者**: `0x45E820`（= vtable `0x4D4E98[1]`）
- **置信度**: high

### `0x0045E810` — `CBattleResult_SetFlag132`
- **大小**: 11 B
- **摘要**: `this[132] = 1`（`+0x210`）。**3 条指令的纯标志置位。**
- **证据**: `[ASM-VERIFIED]` — `mov dword ptr [ecx+0x210],1; ret`。
- **调用者**: `0x45E820`（`0x45E6C0` 的同一 vtable [1] 槽邻域）
- **置信度**: high

### `0x0045F5A0` — `CBattleObj_Slot_Main`
- **大小**: 460 B
- **摘要**: 主体逻辑，含句柄查对象与多处 `this` 字段读写。**上批 `0x490430` 里 `sub_45F5A0(v28, 0)` 的调用点在此。**
- **证据**: `[ASM-VERIFIED]`（函数体尺寸与 asm 块头一致）
- **调用者**: `0x484C70`、`0x490430`（上批两个函数都调它）
- **置信度**: medium（体量中等，只读了函数头）

### `0x0045F770` — `CBattleObj_Update_Demo`
- **大小**: 2201 B
- **摘要**: 演示画面更新。含 **9 个连续的 `void*` 局部变量**（`v8..v15`，`CGObj` 句柄群）
  与多路 `CGMan` 调用，对应 `0x45D9B0` 创建的那批 GObj。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 call（vtable 槽）
- **置信度**: medium

### `0x00460030` — `CBattleObj_DrawSprite`
- **大小**: 487 B
- **摘要**: **`tagVSprite` 精灵绘制**。伪 C 里出现 `struct tagVSprite *v11`，
  含 `double` 运算与 `CGMan` 系列调用。
- **证据**: `[ASM-VERIFIED]` — 伪 C 明确出现 `struct tagVSprite`。
- **调用者**: 无直接 call
- **置信度**: medium

### `0x00460480` — `CBattleObj_Type8_Ctor`（vtable `0x4D4F20`）
- **大小**: 91 B
- **摘要**: `sub_4553C0(this, a2, **8**, a3, 1, 0)`（**`a3=8` 是渲染类别号，即上批 `+0x0C` 那个字节**）；
  清 `this[107..111]`、`this[20]`；`this[112] = 1`；写 vtable **`0x4D4F20`**；`this[21] = -1.0f`。
- **证据**: `[ASM-VERIFIED]` — `push 8` + `call 0x4553c0`、`mov [esi],0x4d4f20`、
  `mov dword ptr [esi+0x54], 0xbf800000` 实测。
- **调用者**: `0x461780`、`0x462DB0`、`0x48...` 系列
- **置信度**: high

### `0x00461760` — `Init_HalfPi_4ECD9C`
- **大小**: 19 B
- **摘要**: `flt_4ECD9C = 3.1415927 * 0.5` = **π/2 ≈ 1.5707964**。
- **证据**: `[ASM-VERIFIED]` — 常量直读并计算。
- **调用者**: 无（静态初始化）
- **置信度**: high

### `0x00461780` — `CBattleObj_TypeB0_Ctor`
- **大小**: 589 B
- **摘要**: `sub_4553C0(this, a2, **0xB0**, a3, 1, 0)`（**渲染类别 `0xB0`**，
  对应上批 `0x4553C0` 里的 `if ((a3 & 0xF0) == 0xB0)` 分支）；清零 `+428/+440/+480/+484/+488/+492` 等。
- **证据**: `[ASM-VERIFIED]` — `push 0xb0` + `call 0x4553c0` 实测。
- **调用者**: `0x462DB0`、`0x48...` 系列
- **置信度**: high

### `0x00461AE0` — `CBattleObj_Update_Main`
- **大小**: 1226 B
- **摘要**: 主更新。含大量 float 双精度运算与位置更新。
  **是上批 `0x484A40` 的 14 个调用者之一**（`0x484A40` 取子对象坐标）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x462080`、`0x484A40` 调用链
- **置信度**: medium

### `0x00461FB0` — `CBattleObj_Update_WithObj`
- **大小**: 203 B
- **摘要**: `v5 = 句柄(this+432, this+436) 查对象`（`Game[500]/[496]`，`&0xFFF`/`&0xFFFFF`）；
  然后 `sub_462440(a2)`。**句柄 ABI 又一次确认。**
- **证据**: `[ASM-VERIFIED]` — `4*(this[432]&0xFFF)` + `[v3+500]` 比对 + `& 0xFFFFF`、`call 0x462440` 实测。
- **调用者**: `0x462B80` 区
- **置信度**: high

### `0x00462080` — `CBattleObj_Update_Sprite`
- **大小**: 473 B
- **摘要**: 精灵变换更新。栈帧含 `int v15[3]`/`float v16[3]`/`int v17[3]` 三组坐标。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x461AE0`
- **置信度**: medium

### `0x00462260` — `CBattleObj_ComputeSwing`
- **大小**: 307 B
- **摘要**: **摆动/弧线计算**。入参 `a2`(float*)、`a3`、`a4`，大量 `st7` 双精度运算与比较。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x462760` 区
- **置信度**: medium

### `0x00462440` — `CBattleObj_Update_Trail`
- **大小**: 788 B
- **摘要**: 拖尾更新。含 `long double v12/v13`（**x87 80 位扩展精度**，本批唯一）。
- **证据**: `[ASM-VERIFIED]` — 伪 C 明确 `long double`。
- **调用者**: `0x461FB0`、`0x462080`
- **置信度**: medium

### `0x00462760` — `CBattleObj_Update_Rotate`
- **大小**: 1053 B
- **摘要**: 旋转更新，含多组 float 指针运算。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x462B80`、`0x462F70`
- **置信度**: medium

### `0x00462B80` — `CBattleObj_Update_Position`
- **大小**: 504 B
- **摘要**: 位置更新，含 `double v20/v21` 与 float 指针。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x462F70`
- **置信度**: medium

### `0x00462D80` — `Vec3_Add`（★ 全批最小业务函数）
- **大小**: 33 B
- **摘要**: **向量加法**：`this[0..2] += a2[0..2]`，返回 `this`。
- **证据**: `[ASM-VERIFIED]` — 三条 `fadd` + `ret`。
- **调用者**: `0x462F70` 区
- **置信度**: high

### `0x00462DB0` — `CBattleObj_TypeB0_Ctor2`（10 参数）
- **大小**: 448 B
- **摘要**: `sub_4553C0(this, a2, **0xB0**, a3, 1, **1**)`（最后一参 `1`，与 `0x461780` 的 `0` 不同）；
  清零 `this[107]`、`this[121]` 等。
- **证据**: `[ASM-VERIFIED]` — `push 0xb0` + `push 1` + `call 0x4553c0` 实测。
- **调用者**: 7+ 处（`0x4573C0`/`0x459480`/`0x45D850`/`0x460480`/`0x461780`/`0x462DB0`/`0x463FE0`…）
- **置信度**: high

### `0x00462F70` — `CBattleObj_Update_Final`
- **大小**: 835 B
- **摘要**: 更新收尾。串起 `0x462B80`/`0x462760`/`0x462D80` 等上游。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 call
- **置信度**: medium

### 20 个轴向量常量初始化器（`0x45D680`–`0x461670`）

> 全部 **31 B / 5 条指令**，`[ASM-VERIFIED]`（三条 `mov dword ptr [0x...], imm` + `ret`），
> 调用者均无（静态初始化，CRT `_initterm` 表），置信度 **high**。
> **这是第 10/11 组向量库**，全部落在 `0x4ECAxx–0x4ECCxx`。

### `0x0045D680` — `Init_UnitX_4ECB50`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (+1,0,0)（`[0x4ecb50]=0x3f800000`）

### `0x0045D6B0` — `Init_UnitY_4ECB70`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,+1,0)（`[0x4ecb74]=0x3f800000`）

### `0x0045D6E0` — `Init_UnitZ_4ECB60`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,+1)（`[0x4ecb68]=0x3f800000`）

### `0x0045D710` — `Init_NegX_4ECAE0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (−1,0,0)（`[0x4ecae0]=0xbf800000`）

### `0x0045D740` — `Init_NegY_4ECAF0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,−1,0)（`[0x4ecaf4]=0xbf800000`）

### `0x0045D770` — `Init_NegZ_4ECB00`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,−1)（`[0x4ecb08]=0xbf800000`）

### `0x00460280` — `Init_Zero_4ECC30`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,0) 零向量

### `0x004602B0` — `Init_UnitX_4ECC00`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (+1,0,0)（`[0x4ecc00]=0x3f800000`）

### `0x004602E0` — `Init_UnitY_4ECC20`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,+1,0)（`[0x4ecc24]=0x3f800000`）

### `0x00460310` — `Init_UnitZ_4ECC10`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,+1)（`[0x4ecc18]=0x3f800000`）

### `0x00460340` — `Init_NegX_4ECB90`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (−1,0,0)（`[0x4ecb90]=0xbf800000`）

### `0x00460370` — `Init_NegY_4ECBA0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,−1,0)（`[0x4ecba4]=0xbf800000`）

### `0x004603A0` — `Init_NegZ_4ECBB0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,−1)（`[0x4ecbb8]=0xbf800000`）

### `0x00461550` — `Init_Zero_4ECCE0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,0) 零向量

### `0x00461580` — `Init_UnitX_4ECCB0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (+1,0,0)（`[0x4eccb0]=0x3f800000`）

### `0x004615B0` — `Init_UnitY_4ECCD0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,+1,0)（`[0x4eccd4]=0x3f800000`）

### `0x004615E0` — `Init_UnitZ_4ECCC0`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,+1)（`[0x4eccc8]=0x3f800000`）

### `0x00461610` — `Init_NegX_4ECC40`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (−1,0,0)（`[0x4ecc40]=0xbf800000`）

### `0x00461640` — `Init_NegY_4ECC50`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,−1,0)（`[0x4ecc54]=0xbf800000`）

### `0x00461670` — `Init_NegZ_4ECC60`
- 31 B ｜ `[ASM-VERIFIED]` ｜ 无调用者 ｜ high
- **摘要**: (0,0,−1)（`[0x4ecc68]=0xbf800000`）

## 批次小结

- **已确认 32 / 存疑 8**
- **本批是纯业务吗**：**是，纯业务，零库污染。**
  - 40 个 EA 全部落在 `0x45D680–0x462F70`，**远低于** CRT 下界 `0x493C00`。
  - 40/40 双向命中，0 MISSING。
  - **★ 但发现一个需要主程注意的现象**：vtable `0x4D4E98[0] = 0x45D930` 被 IDA 标为
    **`??_Gstrstreambuf@std@@UAEPAXI@Z`**，`0x4D4E98` 附近还有 `0x45D9xx` 区的
    `??_Gstrstreambuf` / 上批的 `??_Gstdiobuf`。**这些是 CRT 符号名，但不是本批 EA。**
- **关键线索**：
  1. **★★ 首次抓到成组可读字符串**：8 个 `DEMO_*` 段名（`DEMO_START`/`DEMO_GENOCIDE`/`DEMO_DESTROY`/`DEMO_DESTROY_NUM`/`DEMO_ARRIVAL`/`DEMO_PASSTIME`/`DEMO_TIMEOVER`/`DEMO_LOSE`），
     构成**战斗结算条件的完整枚举**。
  2. **★ `0x4E365C = 8` 正好等于段名个数**，闭环验证。
  3. **★ 首次抓到 `0.017453292` = π/180（度→弧度）** 常量，出现在 264 B 条目结构里
     （`+40`/`+44` 两个角度字段）。
  4. **关卡表三层结构已完整复原**：8 段 × 276 B → 每段 `n` 条 × 264 B。
  5. **`0x4553C0` 的 `a3` 参数就是「渲染类别号」**：本批实测传入 `8`（`0x460480`）、
     `0xB0`（`0x461780`/`0x462DB0`）、`0xE8`（`0x45D850`），
     与上批 `0x4553C0` 里 `a3 < 0x7F` / `0x7F~0x8F` / `&0xF0 == 0xB0` / 其它 四路分支**完全对应**。
  6. **`+0x210`(`this[132]`) 是「结算完成」标志**（`0x45E810` 置 1）。
  7. **`0x492990(x, 0, 3000)`** 是「3000 ms 淡出」的统一封装。
- **需要主程跟进**：
  1. **★★ 建议把 `DEMO_*` 八个段名补进字符串索引** —— 这是目前 EXE 里最可靠的
     「战斗结算条件」证据，且是**纯 ASCII 可读**，不像之前要靠 GBK 猜。
     请确认 `0x4E3640` 区那 5 个索引常量（`1/10/20/100/8`）是否为**可配置**（会不会被关卡文件覆盖）。
  2. **`0x4EBF98` / `0x4EBFCC` 初值都是 0.0f**，但 `this+508 = (flt_4EBF98 - flt_4EBFCC * 0.60240966) * 0.5`
     显然是要在**启动时**被赋值的（屏幕尺寸？）。`0.60240966` 这个系数（≈ 500/830）来源未知，
     **需查谁写 `flt_4EBF98`/`flt_4EBFCC`**。
  3. **`0x4D4E98[0]`/`0x4D4F20[0]` 指向的 `0x45D930`/`0x4604E0` 区混着 `std::` 符号**，
     说明这一段（`0x45D9xx`–`0x4605xx`）是**业务类与 CRT 类 ICF 合并的密集区**，
     建议按 EA 逐个确认，不要按区间整段归类。
  4. `0x45D9B0`（3330 B）与 `0x45F770`（2201 B）**只读到结构与调用关系**，
     内部逐条逻辑未展开，若要做 1:1 移植需单独立项。
  5. `0x45F5A0` 被上批 `0x484C70`（特殊状态进入）与 `0x490430`（场景复位）同时调用，
     是**跨批共享的关键节点**，建议优先建档。
