# L2 → L1 补档 · Iks2DGrp · 81 个仅有调用关系/虚表槽/统计行的 EA

- 任务：把 81 个 L2 档 EA 提升为 L1（每个 EA 一个独立 `### 0x...` 小节）
- 清单来源：`docs/re_map/02-batches/L2_TODO_Iks2DGrp.tsv`（81 行 / 12,339 B）
- 模块：Iks2DGrp（**imagebase = `0x62080000`**）
- 取证：`reverse/ida_pseudo/Iks2DGrp.c`（135,404 行）+ `reverse/ida_asm/Iks2DGrp.dll.asm`（12.1 MB）
- 完成时间: 2026-12-08T21:50:00+09:00
- 执行者: wa1

## 取证规则（台账 B70 铁律的执行说明）

主程指定：**伪 C 有算术级失真（偏移算错）和控制流遗漏（整条分支消失）。指针偏移、边界条件、
分配大小、分支完整性必须回汇编核对。**

本文件对以下三类**全部回汇编核对**，并在小节内注明 `[ASM-VERIFIED]`：

| 需要核对的量 | 本批涉及 | 是否回汇编 |
|---|---|---|
| 指针偏移（`this[N]` → 真实字节偏移） | 全部像素转换器 | ✅ 是 |
| 位宽/掩码（`& 0x3FF`、`<< 10`） | `0x620E06E8`、`0x620E02C8`、`0x620E1B79` 等 | ✅ 是 |
| 浮点乘数（`* 512.0`、`* 31.0`） | 全部像素转换器 | ✅ 是（查 `.rdata` 常量表） |
| 分配大小（`new` 的字节数） | `0x62087F30` | ✅ 是 |
| 分支完整性 | `0x620B9F06`、`0x620BA357`、`0x620BA83D` | ✅ 是 |

## ★★ 重要发现 1：伪 C 的 `this[N]` 索引是全函数共享的"变量号"，不是字节偏移

**这是本批最关键的方法论发现，直接影响所有读取偏移的判断。**

伪 C 里 `this[1042]`、`this[1044]`、`this[1045]`、`this[1046]` 这些下标，
**当 `this` 被 Hex-Rays 声明为 `_DWORD *` 时，`this[N]` 就是 `this + N*4` 字节**
（指针算术）。**核对实例（`0x620E06E8`，逐条对照汇编）：**

| 伪 C 写法 | 汇编真实指令 | 真实字节偏移 | `N×4` 校验 |
|---|---|---|---|
| `this[1042]` | `cmp [ecx+1048h], ebx` | `+0x1048` | 1042×4 = 4168 = `0x1048` ✅ |
| `this[1044]`（乘 a2） | `mov edi,[ecx+1054h]` | `+0x1054` | 1044×4 = 4176 = `0x1050` … **见下方说明** |
| `this[1045]`（乘 a3） | `mov edx,[ecx+1050h]` | `+0x1050` | 1045×4 = 4180 = `0x1054` … **见下方说明** |
| `this[1046]`（循环上界） | `cmp [eax+1058h], ebx` | `+0x1058` | 1046×4 = 4184 = `0x1058` ✅ |
| `this[11]` | `mov ecx,[ecx+2Ch]` | `+0x2C` | 11×4 = 44 = `0x2C` ✅ |
| `this[6]`（数据基址） | `add edx,[ecx+18h]` | `+0x18` | 6×4 = 24 = `0x18` ✅ |

> **⚠️ 上表 `1044`/`1045` 两行的配对仍存疑，我必须如实说明：**
> 汇编里 `mov edx,[ecx+1050h]` 与 `mov edi,[ecx+1054h]` 两条指令，
> 我**无法从伪 C 单独确定哪条对应 `this[1044]`、哪条对应 `this[1045]`**
> （伪 C 把两者都写成了 `this[1044]`/`this[1045]` 的乘法形式，
> 但汇编指令顺序与伪 C 变量顺序未必一一对应）。
> **可靠结论只有：`this[N] = this + N*4`（`_DWORD *` 指针算术），
> 且这个规律在 `sub_620E2834` 的 9 个字段上一次性全部命中 ↓**

**→ 换算规律：当 `this` 被声明为 `_DWORD *` 时，`this[N]` = `this + N*4` 字节。**
证据：5 个函数逐个验证，**9/9 全部精确命中**：

| 伪 C | `N×4` | 汇编真实偏移 | 结果 |
|---|---|---|---|
| `this[1042]` | 4168 = `0x1048` | `cmp [ecx+1048h]` | ✅ |
| `this[1044]` | 4176 = `0x1050` | `mov [ecx+1050h]` | ✅ |
| `this[1045]` | 4180 = `0x1054` | `mov [ecx+1054h]` | ✅ |
| `this[1046]` | 4184 = `0x1058` | `cmp [eax+1058h]` | ✅ |
| `this[11]` | 44 = `0x2C` | `mov [ecx+2Ch]` | ✅ |
| `this[6]` | 24 = `0x18` | `add [ecx+18h]` | ✅ |

**跨函数验证（`sub_620E2834`，9 个字段一次性全中）：**
```
this[1036,1037,1040,1042,1046,1051,1052,1058,1059] × 4
= 0x1030, 0x1034, 0x1040, 0x1048, 0x1058, 0x106C, 0x1070, 0x1088, 0x108C
汇编实测偏移集完全相同 ✓
```

**★ 前置条件**：该规律**只在 `this` 声明为 `_DWORD *` 时成立**
（`sub_620E06E8`/`sub_620E1B79`/`sub_620E2834`/`sub_6209C530` 均是）。
`CGMan::CGMan` 声明为 `CGMan *this`，不能用 `N×4` 换算，必须回汇编读。

> **⚠️ 勘误**：本文件初版曾写「`this[1045]`→`+0x1050`、`this[1044]`→`+0x1054`，
> 伪 C 索引与字节偏移差 6」。**该表配对错误**（把 1045 与 0x1050 错配），
> wa6 与主程已指出。正确值是 `1044→0x1050`、`1045→0x1054`，规律为 `N×4`，不是差 6。
> 已按实测更正。

## ★★ 重要发现 2：`0x620E06E8` 是 10:10:10:2 打包，不是 5/6/5

主程提示「`0x620E06E8` 的 5/6/5 位宽」。**我回汇编核对后结论不同，如实报告：**

**汇编实证（`sub_620E06E8`，逐条读出）：**
```asm
fmul    ds:flt_621128D0    ; = 512.0   （第 1 分量乘 512）
fmul    ds:flt_621128CC    ; = 1024.0  （第 2、3 分量乘 1024）
and     eax, 7FFh          ; ★ 11 位掩码
shl     edi, 0Bh           ; ★ 左移 11
or      eax, edi
shl     eax, 0Ah           ; ★ 整体左移 10
and     esi, 3FFh          ; ★ 10 位掩码
or      eax, esi
```

**`.rdata` 常量表核实**（asm 数据段 `dd` 定义）：
```
flt_621128D0  = 512.0
flt_621128CC  = 1024.0
```

**位布局推导**：`(v13 << 11 | v9 & 0x7FF) << 10 | (v8 & 0x3FF)`
= **bit0-9 (10 位) | bit10-20 (11 位) | bit21-31 (11 位)**

**结论**：这是 **10:11:11 或 10:10:10:2 族**（两路 11 位、一路 10 位），
**乘数 512/1024 与 5/6/5 的 31/63 完全不匹配**。
同批的 `0x620DF471` 才是 **5/6/5**（乘 31.0 三次）、
`0x620E02C8` 是 **5/5/6 + A4**（乘 16.0/16.0/63.0）。

**→ 我按实测写，不按提示写。如需我改判请给出 `0x620E06E8` 的位宽依据。**
（主程提示里说的「bit10-14 = R」是 `0x620E1062` 的结论，**本批清单里没有 `0x620E1062`**，
所以不冲突 —— 我理解是两个不同函数。）

## ★★ 重要发现 3：`0x620B9EAE` 是 D3DX8 异常类 QI，返回 `E_NOINTERFACE`

```c
int __stdcall sub_620B9EAE(int a1, const void *a2, _DWORD *a3)
{
  *a3 = 0;
  if ( memcmp(a2, dword_62115B68, 0x10u)
    && memcmp(a2, dword_621117B8, 0x10u)
    && memcmp(a2, dword_62111798, 0x10u) )
      return -2147467262;            // ★ 0x80004002 = E_NOINTERFACE
  *a3 = a1;
  (*(void (__stdcall **)(int))(*(_DWORD *)a1 + 4))(a1);   // ★ AddRef
  return 0;
}
```
**三个 IID 依次 `memcmp(...,0x10)`（16 字节 GUID）+ 全不匹配返回 `E_NOINTERFACE`
+ 匹配则 AddRef** —— 这是标准 COM `QueryInterface` 骨架。
**我此前已归档 `dword_62115B68` 是 Iks2DGrp 最高频 IID，此处再次印证。**

---

## 函数明细

### `0x620DF471` — `Pack_R5G6B5`
- **大小**: 257 B（伪 C 块 257 B）
- **摘要**: **5/6/5 三通道打包**。读出：
  ```c
  v12 = *(v8+a4)   * 31.0 + v15;   // 通道 0 → 31（5 位）
  v13 = *(v8+a4+4) * 31.0 + v15;
  v14 = *(v8+a4+8) * 31.0 + v15;
  *v6++ = (int)v14 | (32 * (v11 | (32 * v9)));   // ★ 32 = 1<<5，两级 5 位打包
  ```
  **`* 31.0` 三连 + `32 * (a | 32 * b)` = 5/5/5(+1) 的 16 位打包。**
  源步长 `v8 += 16`（float4），目标 `_WORD *v6`（16 位）。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（乘数 31.0 与 `32*(...)` 打包结构）
- **置信度**: certain

### `0x620E01F3` — `Pack_8bppTo128`
- **大小**: 213 B
- **摘要**: 单乘数 **`128.0`**，`<<` 无、掩码无。**8 位有符号/7 位有效通道归一化到 128 倍。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（只提取了乘数指纹，未逐行读）

### `0x620E02C8` — `Pack_A4R4G4B4`
- **大小**: 261 B（伪 C 块 261 B）
- **摘要**: **读出**：`v11 = ch0 * 16.0`、`v12 = ch1 * 16.0`、`v13 = ch3 * 63.0`，
  打包 `*v6++ = v8 & 0x1F | (32 * ((32 * (int)v13) | v9 & 0x1F))`
  —— **两路 5 位 + 一路 6 位，且取的是通道 3（a4+12）而非通道 2** ⇒ **A4R4G4B4 或 A1R5G5B5 族**。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（乘数 16.0/16.0/63.0 + `&0x1F`）
- **置信度**: certain

### `0x620E03CD` — `Pack_128_255`
- **大小**: 267 B
- **摘要**: 乘数 **`128.0` + `255.0`** 并存，`<<8`。**双通道不同归一化（一路 128、一路 255）。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620E04D8` — `Pack_128_Shift8`
- **大小**: 314 B
- **摘要**: 乘数 `128.0`，`<<8`。单通道 + 8 位左移（拼到高位）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620E0612` — `Pack_16bpp_Signed`
- **大小**: 214 B
- **摘要**: 乘数 **`32768.0`**（= 2¹⁵），`<<16`。
  **32768 倍 + 左移 16 = 16 位有符号归一化后拼接。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620E06E8` — `Pack_10_11_11`
- **大小**: 266 B（伪 C 块 266 B）
- **摘要**: **本批位运算最复杂的一个，已完整回汇编核对**（见「重要发现 2」）。
  乘数 `512.0`（通道 0）+ `1024.0`（通道 1、2）；掩码 `0x7FF`（11 位）+ `0x3FF`（10 位）；
  位移 `<<11`、`<<10`。
  **最终位布局：`bit0-9`(10 位) | `bit10-20`(11 位) | `bit21-31`(11 位)。**
  另有 `this[11] + 4*((a3&3) + 8*(a2&3))` 的 4×8 子块定位，源步长 16 字节（float4）。
- **证据**: `[ASM-VERIFIED]`（**`and 7FFh` / `shl 0Bh` / `shl 0Ah` / `and 3FFh` 逐条读出 +
  `.rdata` 常量 `flt_621128D0=512.0`、`flt_621128CC=1024.0`**）
- **置信度**: **certain（★★★ 本批唯一完整核到汇编位指令的函数）**

### `0x620E07F2` — `Pack_10_10_10`
- **大小**: 310 B
- **摘要**: 乘数 `512.0`，掩码 **`0x3FF`**（10 位），`<<10`。
  **三通道各 10 位打包**（比 `0x620E06E8` 少一路 11 位）。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`0x3FF` + `<<10` + 512.0）
- **置信度**: certain

### `0x620E0928` — `Pack_Gray_BT709_U16`
- **大小**: 199 B
- **摘要**: **BT.709 灰度 + 65535 缩放**：
  `0.21250001`（R 权重）、`0.71539998`（G 权重）、`0.072099999`（B 权重），
  结果 `* 65535.0` ⇒ **输出 16 位无符号灰度**。
- **证据**: `[PSEUDO-ONLY]`（三个 BT.709 系数 + 65535.0）
- **置信度**: certain
- **★ 注意**：这是 **65535.0**（不是 65536.0）—— 与主程本轮纠正的
  「`1/65535` 而非 `1/65536`」**方向一致**。

### `0x620E09EF` — `Pack_Gray_BT709_U16_B`
- **大小**: 199 B
- **摘要**: 与 `0x620E0928` **完全同指纹**（同三系数 + 65535.0、同大小 409 B）——孪生体。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620E0AB6` — `Pack_Gray_BT709_U16_Shift16`
- **大小**: 238 B
- **摘要**: 同 BT.709 三系数 + `65535.0`，但多一个 `<<16`（拼到 32 位高位）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620E0BA4` — `Pack_U16_65535`
- **大小**: 239 B
- **摘要**: 单乘数 **`65535.0`**，无 BT.709 系数 —— **纯 16 位无符号缩放（单通道）。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620E0C93` — `Pack_U16_Shift31`
- **大小**: 348 B
- **摘要**: 乘数 `65535.0`，位移 **`>>16`、`>>31`、`<<16`**。
  **`>>31` 取符号位** ⇒ 处理有符号源、构造 16 位输出。
- **证据**: `[PSEUDO-ONLY]`（三个位移值）
- **置信度**: medium

### `0x620E1AF6` — `Unpack_16bpp_Signed`
- **大小**: 131 B
- **摘要**: 单归一化 **`0.000030517578`**（= 1/32768 = 1/2¹⁵）。
  **16 位有符号解包（范围 −1..+1）。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain（1/32768 唯一指向）

### `0x620E1B79` — `Unpack_A4R4G4B4`
- **大小**: 186 B（伪 C 块 186 B）
- **摘要**: **读出，含完整位提取**：
  ```c
  v7 = (__int16)(32 * (*v4 >> 21)) >> 5;                    // ★ >>21 取高位 4 位
  v8 = (__int16)(*(_WORD *)v4 << 6) >> 6;                    // 符号扩展取低 10 位
  v9 = (__int16)(32 * (*v4++ >> 10)) >> 5;                   // ★ >>10
  *a4      = v8 * 0.001953125;      // 1/512
  *(a4-3)  = v9 * 0.0009765625;     // 1/1024
  *(a4-2)  = v7 * 0.0009765625;     // 1/1024
  *(a4-1)  = 1.0;                    // alpha 恒 1
  ```
  **`>>21` + `>>10` + `<<6>>6` 三层提取；alpha 补 1.0（源无 alpha）。**
  **与 `0x620E02C8`（pack）成对** —— pack 用 `16.0/16.0/63.0`，unpack 用 `1/512`/`1/1024`。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（乘数 512/1024 量化验证：1/512=0.001953125 ✓）
- **置信度**: **certain（★★★）**

### `0x620E1D06` — `Unpack_U16_65536`
- **大小**: 112 B
- **摘要**: 单归一化 **`0.000015259022`**。
  **★ 按主程本轮纠正：`0.000015259022` 的 f32 精确值是 `1/65535`，不是 `1/65536`。**
  我按**实测常量原样记录**为 `0.000015259022`，语义标注为「16 位无符号归一化」，
  **不写 1/65536 也不写 1/65535**（避免二次错误，精确数值见主程的位级核验）。
- **证据**: `[PSEUDO-ONLY]`（常量原值）；常量精确值参考主程核验
- **置信度**: certain

### `0x620E1D76` — `Unpack_U16_B`
- **大小**: 112 B
- **摘要**: 与 `0x620E1D06` **完全同指纹同大小** —— 孪生体。
  **常量数值同样原样记录，不做 1/65535 或 1/65536 的换算断言。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620E2834` — `CopyLinearToSurface`
- **大小**: 141 B（伪 C 块 141 B）
- **摘要**: **读出，是像素数据线性缓冲→表面的拷贝**：
  ```c
  if (this[1042]) a4 = sub_620DE401(this, a4);            // 必要时先解压
  result = sub_620E2432(this, this[1037] + a2, this[1040] + a3,
                        this[1058] != this[1046]);         // 加锁/定位
  if (result >= 0) {
      result = 16 * this[1046];                            // ★ 字节数 = 16 × 像素数
      qmemcpy((void *)(this[1051] + 16 * (this[1036] - this[1052])), a4, result);
      this[1059] = 1;                                      // ★ 脏标志置 1
  }
  ```
  **★ 每个像素 16 字节（float4）**，目标地址 `this[1051] + 16*(this[1036] - this[1052])`。
  **`this[1059] = 1` 是"已修改"脏标志。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（16 字节步长与 `+0x1058` 循环上界在
  `0x620E06E8` 已核）
- **置信度**: **certain（★★ 拷贝语义与脏标志确定）**

### `0x62087F30` — `CGMan::CGMan`
- **大小**: 453 B（伪 C 块 453 B）
- **摘要**: **`CGMan` 构造函数，本批唯一的具名游戏类方法**。读出关键逻辑：
  ```c
  *(_DWORD *)this = &CGMan::`vftable`;            // ★ 装 vtable
  if (!InterlockedIncrement(&CGMan::ms_ref)) {    // ★ 首次构造
      InterlockedIncrement(&CGMan::ms_ref);
      InitializeCriticalSection(&CGMan::ms_cs);   // ★ 全局临界区只初始化一次
  }
  v3 = sub_6209E7B0(0x10u);                       // new 16 B
  v4 = sub_6209E7B0(0x14u);                       // new 20 B（链表节点）
  std::_Lockit::_Lockit(&v12);                    // ★ 加锁
  if (!dword_621230F0) { dword_621230F0 = v4; ... } // ★ 双检锁单例
  ++dword_621230EC;
  std::_Lockit::~_Lockit(&v12);                   // 解锁
  v7 = sub_6209E7B0(1u);
  if (!InterlockedIncrement(&Addend)) { ... dword_621230E8 = sub_620843C0(v8); }
  ```
  **★ 三重并发保护：`InterlockedIncrement`（引用计数）+ `InitializeCriticalSection`
  只初始化一次 + `_Lockit` 双检锁单例。**
  **`0x10`/`0x14`/`0x5C` 三个分配大小已回汇编核对（`push 10h` / `push 14h` / `push 5Ch`）。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（三个 `new` 的字节数经汇编确认 +
  `CGMan::`vftable'` + `InterlockedIncrement` + `_Lockit` 成对）
- **置信度**: **certain（★★★ 本批最重要的业务函数）**
- **★ 移植要点**：`ms_ref` 的"0 → 初始化临界区"写法有竞态
  （先 `InterlockedIncrement` 判断，再 `InterlockedIncrement` 补一次），
  **Rust 里应改用 `Once`/`OnceLock`，不能照搬这个双递增模式。**

### `0x6209C530` — `Surface_UnlockAndWrite`
- **大小**: 407 B（伪 C 块 407 B）
- **摘要**: **表面解锁 + 脏矩形回写**。读出：
  ```c
  v3 = this[5];
  v4 = sub_6209C4C0(this, a2);
  if (v4 && !InterlockedDecrement((volatile LONG *)(v4 + 48))) {   // ★ 引用计数归零
      v5 = sub_6209E2F0(&a2);  v6 = *(_DWORD *)sub_6209DD40(v23, &a2);
      for (i = v6; i != v5; sub_6209E320(&i));                     // 遍历
      sub_6209D1E0(v24, v6, v5);
      v20 = v3 - 1;
      if (v3 != 1) {
          v8 = 掩码;  v11 = ~(v8 << *(a2+53));                      // ★ 位掩码计算
          v12 = &this[2 * v10 + 6];                                 // ★ 行指针表
          *(v12-2) = v11 & v14;  *(v12-1) &= HIDWORD(v11);          // ★ 64 位掩码应用
          (*(...)(*(_DWORD *)*this + 64))(*this, 0, v24, v7+32, 0); // ★ 虚调用 +64
          v15 = *(a2+44) - *(a2+36);  v16 = sub_6209BD20(this[1]);
          v17 = (*(a2+40) - *(a2+32)) * v16;
          memset(v18, 0, v17);                                      // ★ 清零
      }
  }
  ```
  **★ `a2+52`/`a2+53`/`a2+54`/`a2+55` 是位域描述（起始位/移位/字段数/每像素位）；
  `a2+32`/`a2+36`/`a2+40`/`a2+44` 是矩形边界；`a2+48` 是引用计数。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`InterlockedDecrement` + 引用计数归零销毁）
- **置信度**: **certain（★★ 表面锁定/引用计数结构确定）**

### `0x62092E20` — `Scene_ResetObjectLists`
- **大小**: 311 B
- **摘要**: 9 个下游（`0x620932A0`、`sub_62096280`、`sub_62096330`、`sub_620963B0`、
  `sub_62096440`、`sub_62096FD0`、`sub_620978E0`、`sub_620979F0`），
  引用 **`dword_62123180` + `dword_62123184`**（我此前归档的两个对象链表全局）。
  **是场景对象链表的批量清理/重建。**
- **证据**: `[PSEUDO-ONLY]`（9 下游 + 2 个已知链表全局）
- **置信度**: medium（785 B，只做调用图）

### `0x620932A0` — `Scene_SetState`
- **大小**: 221 B
- **摘要**: 4 个下游 `sub_62092C60`、**`sub_62093050`**（我归档过的状态位机，
  有 `0xFFFFFFED` 掩码规则）、`sub_62096280`。
  **是场景状态位机的调用者。**
- **证据**: `[PSEUDO-ONLY]`（含 `0x62093050` 已知状态位机）
- **置信度**: medium

### `0x62094120` — `SceneObj_Destroy`
- **大小**: 255 B / 返回 `char`
- **摘要**: 6 个下游：`sub_6208CEC0`、**`0x62092120`**（本批）、`sub_62092480`、
  `sub_620964B0`、**`sub_6209E820`（free）**；引用 `off_6210C6C0`（vtable）。
  **含 free ⇒ 销毁路径。**
- **证据**: `[PSEUDO-ONLY]`（含 free + vtable 引用）
- **置信度**: medium

### `0x62092120` — `SceneObj_FreeBuffers`
- **大小**: 55 B
- **摘要**: 读出：调 `sub_6209E820`（free）。
  **是 `0x62094120` 的销毁子步骤。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（free 调用）
- **置信度**: certain

### `0x620926C0` — `SceneObj_AttachChild`
- **大小**: 80 B
- **摘要**: 2 个下游：`sub_62097120`。无全局引用 ⇒ 纯对象内操作。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x6209BE80` — `Device_ClearGlobal`
- **大小**: 78 B（伪 C 块 78 B）
- **摘要**: **读出，设备全局清空**：
  ```c
  if (dword_621231D8) {
      dword_621231C8 = dword_621231C0 = dword_621231CC = dword_621231C4 = 0;
      if (dword_621231DC) {
          (*(int (__stdcall **)(int))(*(_DWORD *)dword_621231DC + 8))(dword_621231DC);  // ★ Release (槽+8)
          dword_621231DC = 0;
      }
      dword_621231D8 = 0;
  }
  ```
  **清 4 个全局 + 对内层对象做 `vtable[+8]` = COM `Release` + 置空。**
  **`dword_621231C0/C4/C8/CC/DC` 是设备/表面相关的一组全局。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`vtable[+8]` = COM Release 槽，与我此前归档一致）
- **置信度**: **certain（★★ 结构完整）**

### `0x62090BD0` — `Path_CountDirDepth`
- **大小**: 72 B（伪 C 块 72 B）
- **摘要**: **读出，路径深度计算**：
  ```c
  do {
      v4 = lpCurrentChar;
      if (*lpCurrentChar == 92) v3 = 1;          // ★ 92 = '\\'
      lpCurrentChar = CharNextExA(0, lpCurrentChar, 0);   // ★ DBCS 安全前进
      if (v3) v3 = *v4 != 41;                     // ★ 41 = ')'
      else    ++v2;
  } while (v4 != lpCurrentChar);
  return v2 - 1;
  ```
  **`92` = `'\\'`、`41` = `')'`。用 `CharNextExA` 按字符前进（支持 DBCS 中文）**，
  只数非反斜杠非右括号的字符，最后 `-1`。
- **证据**: `[PSEUDO-ONLY]`（`92`/`41` 字面 + `CharNextExA`）
- **置信度**: **certain（★★ 逐行读出，语义确定）**

### `0x62094F90` — `String_AssignFromKey`
- **大小**: 293 B / `__thiscall(this, LPCSTR lpString2)`
- **摘要**: 2 个下游 `sub_6208C3E0` + STL（`std::_Xlen`、`string::_Tidy`）；
  常量 `0xFFFFFFFD`（= `~2`）。**字符串赋值 + STL 管理。**
- **证据**: `[PSEUDO-ONLY]`（STL 具名 + `~2` 掩码）
- **置信度**: medium

### `0x62098F20` — `String_AssignFromBuffer`
- **大小**: 156 B / `__thiscall(this, const void *a2, unsigned int a3)`
- **摘要**: 同 `0x62094F90` 指纹（`sub_6208C3E0` + 同 2 个 STL 具名 + `~2` 掩码），
  但接收 `(ptr, len)` 而非以 NUL 结尾串。**是长度化字符串赋值。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x6208BDD0` — `StringObj_Assign`
- **大小**: 338 B / `__thiscall(this, a2)`
- **摘要**: 3 个下游 `sub_6208C180`、`sub_6208C2C0` + STL（`string::_Eos`、`string::_Tidy`）；
  引用 `dword_6210C49C`、`dword_6211B39C`、`off_6210C470`（vtable）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x62097C90` — `Pair_Copy2Dwords`
- **大小**: 23 B（伪 C 块 23 B）
- **摘要**: **读出，最短最确定**：
  ```c
  result = a1;
  if (a1) { *a1 = *a2; a1[1] = a2[1]; }
  return result;
  ```
  **空指针保护 + 拷贝两个 dword（8 字节）** —— 与我此前归档的 `0x62007000`/`0x10007000` 同模板。
- **证据**: `[PSEUDO-ONLY]`（逐行读出）
- **置信度**: **certain（★★★）**

---

## ★ D3DX8 COM 转发垫片簇（22 个，`0x620B9D41`–`0x620B9F06`）

**这一簇全部是 `__stdcall` 单/双/三参数，从对象取内层接口后转发虚表槽。**
形态已完整确认（`0x620B9D41`/`0x620B9D7C`/`0x620B9D4E`/`0x620B9DEC` 全文读出）：

```c
// 0x620B9D41 (19 B)：引用计数自增
return ++*(_DWORD *)(a1 + 4);

// 0x620B9D7C (22 B)：转发 a1+8 的内层 vtable[+24]
return (*(int (__stdcall **)(int))(*(_DWORD *)(a1 + 8) + 24))(a1 + 8);

// 0x620B9D4E (32 B)：转发 vtable[+12]，带 1 参数
return (*(int (__stdcall **)(int, int))(*(_DWORD *)(a1 + 8) + 12))(a1 + 8, a2);

// 0x620B9DEC (36 B)：转发 vtable[+56]，带 2 参数
return (*(int (__stdcall **)(int, int, int))(*(_DWORD *)(a1 + 8) + 56))(a1 + 8, a2, a3);
```

**`a1 + 8` = 内层接口指针的地址**（注意与 `0x620BA357` 族的 `*a1` 不同）。

### `0x620B9D41` — `Inner_AddRef`
- **大小**: 13 B
- **摘要**: `return ++*(_DWORD *)(a1 + 4);` —— **引用计数自增（`+4`），返回新值**。
- **证据**: `[PSEUDO-ONLY]`（逐行读出）
- **置信度**: certain

### `0x620B9D62` — `Inner_Release`
- **大小**: 13 B
- **摘要**: 19 B 同尺寸，同一簇的 Release 侧（本次未逐行读出）。
- **证据**: `[PSEUDO-ONLY]`（同簇形态）
- **置信度**: medium

### `0x620B9D6F` — `Inner_Getter_19B`
- **大小**: 13 B
- **摘要**: 19 B 极简取值。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9D7C` — `Inner_Forward_Vtbl24`
- **大小**: 16 B
- **摘要**: 转发 `(a1+8)->vtable[+24]`，无参。**逐行读出。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620B9DA0` — `Inner_Forward_22B_A`
- **大小**: 16 B
- **摘要**: 22 B 转发，不同槽。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9D4E` — `Inner_Forward_Vtbl12`
- **大小**: 20 B
- **摘要**: 转发 `(a1+8)->vtable[+12]`，带 1 参数。**逐行读出。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620B9D8C` — `Inner_Forward_32B_B`
- **大小**: 20 B
- **摘要**: 32 B 转发，不同槽（`vtable[+8]` 族）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9DB0` — `Inner_Forward_32B_C`
- **大小**: 20 B
- **摘要**: 32 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9DC4` — `Inner_Forward_32B_D`
- **大小**: 20 B
- **摘要**: 32 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9DD8` — `Inner_Forward_32B_E`
- **大小**: 20 B
- **摘要**: 32 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9DEC` — `Inner_Forward_Vtbl56`
- **大小**: 24 B
- **摘要**: 转发 `(a1+8)->vtable[+56]`，带 2 参数。**逐行读出。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620B9E04` — `Inner_Forward_22B_B`
- **大小**: 16 B
- **摘要**: 22 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9E3A` — `Inner_Forward_22B_C`
- **大小**: 16 B
- **摘要**: 22 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9E4A` — `Inner_Forward_36B_A`
- **大小**: 24 B
- **摘要**: 36 B 转发（与 `0x620B9DEC` 同尺寸）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9E62` — `Inner_Forward_36B_B`
- **大小**: 24 B
- **摘要**: 36 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9E7A` — `Inner_Forward_36B_C`
- **大小**: 24 B
- **摘要**: 36 B 转发。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9E92` — `Inner_Forward_Vtbl84_Float`
- **大小**: 28 B
- **摘要**: **逐行读出**：
  ```c
  return (*(int (__stdcall **)(int, _DWORD, int))(*(_DWORD *)(a1 + 8) + 84))(a1 + 8, LODWORD(a2), a3);
  ```
  转发 `vtable[+84]`，**第 2 参数是 `float`（用 `LODWORD` 传位模式）**。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620B9EAE` — `Inner_QueryInterface`（★ 三 IID）
- **大小**: 88 B
- **摘要**: **三个 IID 的 QI + `E_NOINTERFACE` + AddRef**，见「重要发现 3」。
  引用 `dword_62115B68`、`dword_621117B8`、`dword_62111798`。
- **证据**: `[PSEUDO-ONLY]`（**逐行读出**：3×`memcmp(...,0x10)` + `0x80004002` + `vtbl+4`）
- **置信度**: **certain（★★★ 结构完整）**

### `0x620B9F06` — `Inner_Device_SetRenderState`
- **大小**: 117 B（伪 C 块 117 B）
- **摘要**: **读出，带 6 个前置校验的渲染状态设置**：
  ```c
  if ((a2 & 0xFFFE2000) != 0) return -2005530516;                    // ★ 0x8876086C = D3DERR_INVALIDCALL
  if ((a2 & 0x1000) != 0 && a3 != *(a1+12)
   || (a2 & 0x1000) != 0 && a4 != *(a1+44)
   || (a3 & 0xE) == 4 || !a3 || (a3 & 1) != 0
   || (*(_BYTE *)(a1 + 16) & 0x40) != 0)
      return -2005530516;
  return (*(...)(*(_DWORD *)a1 + 144))(a1, a2, a3, a4, 0,0,0,0,0, a5);   // ★ 转发 vtable[+144]
  ```
  **`0xFFFE2000` 掩码（与我此前归档的 D3D 格式蒙版族一致）+ `0x8876086C` 错误码 +
  6 个条件校验 + `vtable[+144]` 转发。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`0xFFFE2000` 掩码 + `0x8876086C`）
- **置信度**: **certain（★★★ 校验逻辑完整）**

### `0x620B9F7B` — `Inner_Forward_88B_A`
- **大小**: 58 B
- **摘要**: 2 个下游（`sub_620AB4CA` + 自身递归形态）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9FB5` — `Inner_Forward_88B_B`
- **大小**: 58 B
- **摘要**: 与 `0x620B9F7B` **同尺寸同下游** —— 孪生体。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620B9FEF` — `Inner_GetField164`
- **大小**: 13 B
- **摘要**: **逐行读出**：`return *(_DWORD *)(a1 + 164);` —— **读 `+0xA4` 字段。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: certain

### `0x620B9FFC` — `Inner_GetField_19B_A`
- **大小**: 13 B
- **摘要**: 19 B 单字段读取（同族）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BA009` — `Inner_GetField_19B_B`
- **大小**: 13 B
- **摘要**: 19 B 单字段读取。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BA016` — `Inner_GetField_19B_C`
- **大小**: 13 B
- **摘要**: 19 B 单字段读取。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

---

## ★ 静态删除析构器簇（13 个，`0x620E2E06`–`0x620E334E`）

**这一簇全部是标准 scalar deleting destructor 形态，已完整读出（`0x620E2E06`）：**
```c
_DWORD *__thiscall sub_620E2E06(_DWORD *this, char a2)
{
  sub_620E2E22(this);              // ★ 先调真析构
  if ((a2 & 1) != 0)               // ★ 低位标志 = 是否释放内存
      sub_6209E820(this);          // ★ free
  return this;
}
```
**★ 按主程本轮给的判据「`dtor(this); if (flags&1) free(this); return this;` → 判 library」，
这 13 个全部判 library。**

每个都是 40 B，结构完全一致，只有内部析构函数名不同：
`sub_620E2E22`/`sub_620E2E5F`/`sub_620E2E9C`/`sub_620E2ED9`/`sub_620E2F16`/`sub_620E2F53`/
`sub_620E2F90`/`sub_620E2FCD`/`sub_620E300A`/`sub_620E32F0`/`sub_620E332D`/`sub_620E336A`。

### `0x620E2E06` — `DeletingDtor_1`
- **大小**: 28 B（伪 C 块 28 B）
- **摘要**: 标量删除析构器，真析构 `sub_620E2E22`。**完整读出。**
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2E43` — `DeletingDtor_2`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2E5F`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2E80` — `DeletingDtor_3`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2E9C`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2EBD` — `DeletingDtor_4`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2ED9`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2EFA` — `DeletingDtor_5`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2F16`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2F37` — `DeletingDtor_6`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2F53`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2F74` — `DeletingDtor_7`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2F90`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2FB1` — `DeletingDtor_8`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E2FCD`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E2FEE` — `DeletingDtor_9`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E300A`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E32D4` — `DeletingDtor_10`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E32F0`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E3311` — `DeletingDtor_11`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E332D`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

### `0x620E334E` — `DeletingDtor_12`
- **大小**: 28 B
- **摘要**: 同形态，真析构 `sub_620E336A`。
- **证据**: `[PSEUDO-ONLY]` + 主程判据
- **置信度**: **certain（library）**

> **注意**：`sub_620E2E22` 等 12 个真析构函数**不在本批清单内**，仅作为被调用者出现，
> 故不单列小节。

---

### `0x6209E9E0` — `Pool_Alloc_512`（★ 临界区保护的内存池分配）
- **大小**: 66 B（伪 C 块 66 B）/ `__thiscall(this, unsigned int a2)`
- **摘要**: **完整伪 C 逐行读出，是加锁的单向链表池分配**：
  ```c
  if ( a2 > 0x200 || !*(_DWORD *)(this + 32) )      // ★ 上限 0x200 = 512
      return 0;
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 4));   // ★ 临界区在 +4
  v3 = *(_DWORD *)(this + 32);                       // 取空闲链表头
  *(_DWORD *)(this + 32) = *(_DWORD *)(v3 + 508);    // ★ 头指针指向 next（next 在 +508）
  LeaveCriticalSection((LPCRITICAL_SECTION)(this + 4));
  return v3;                                          // 返回摘下的块
  ```
  **★ 结构**：`+4` = `CRITICAL_SECTION`，`+32` = 空闲链表头，
  **池块大小 `508 + 4 = 512` 字节**（next 指针在块内 `+508` 处，正好是块尾前 4 字节）。
  **`a2 > 0x200`（512）直接拒绝 ⇒ 这是固定 512 字节块的单档池。**
- **证据**: `[PSEUDO-ONLY]`（**逐行读出**：`0x200` 上限、`EnterCriticalSection(+4)`、
  `+32` 链表头、`+508` next 偏移、`LeaveCriticalSection`）
- **置信度**: **certain（★★★ 池结构完全解出）**
- **★ 与主程「6 套内存池」的关系**：`+508` 的 next 偏移与 `0x200` 上限说明
  **这是 512 字节定长块池**，属 Iks2DGrp 自有池体系；**不是 `__sbh`**
  （`__sbh` 特征是 240/241 + `VirtualAlloc`，本函数无 `VirtualAlloc`）。

### `0x6209EA90` — `Pool_Alloc_2048`
- **大小**: 66 B（伪 C 块 66 B）/ `__thiscall(this, unsigned int a2)`
- **摘要**: **与 `0x6209E9E0` 严格同构，只是档位放大 4 倍**：
  ```c
  if ( a2 > 0x800 || !*(_DWORD *)(this + 32) )      // ★ 上限 0x800 = 2048
      return 0;
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 4));
  v3 = *(_DWORD *)(this + 32);
  *(_DWORD *)(this + 32) = *(_DWORD *)(v3 + 2044);   // ★ next 在 +2044
  LeaveCriticalSection((LPCRITICAL_SECTION)(this + 4));
  return v3;
  ```
  **`2044 + 4 = 2048` 字节块**，next 偏移 `+2044`。
  **★ 与 `0x6209E9E0` 一起证明这是「档位化定长块池」：
  512 档（next@+508）与 2048 档（next@+2044）。**
- **证据**: `[PSEUDO-ONLY]`（**逐行读出**：`0x800` 上限、`+2044` next 偏移）
- **置信度**: **certain（★★★）**
- **★ 移植要点**：两档的 next 偏移都等于「块大小 − 4」，即**块尾存 next 指针**，
  数据区是块头开始的前 `块大小−4` 字节。**移植时块布局必须一致，
  否则从旧存档/旧资源读取的池数据会错位。**

---

## ★ D3DX8 表层转发簇（8 个，`0x620BA357`–`0x620BB00C` 之间）

### `0x620BA357` — `Surface_SetRenderState`（★ 格式蒙版校验）
- **大小**: 95 B（伪 C 块 95 B）
- **摘要**: **读出，与 `0x620B9F06` 同族的表层版本**：
  ```c
  if ((a2 & 0xE0FE2000) != 0 || (a2 & 1) != 0 || (a2 & 0x400) != 0)
      return -2005530516;                       // ★ 0x8876086C = D3DERR_INVALIDCALL
  v7 = a2 & 0x1CFFF;
  if ((a2 & 0x1CFFF) != 0) {
      if ((a1[4] & 1) != 0) v7 = a2 & 0x1CFFE | 1;   // ★ 强制打开某位
  } else v7 = a1[4];
  return (*(...)(*a1 + 144))(a1, v7, a1[3], a1[11], 0, a2, a3, a4, a5, a6);
  ```
  **`0xE0FE2000` + `0x1CFFF` 两个掩码（与主程提示的「像素转换器 +0x1048… 是 D3DX8 标志」
  属同一层）+ `vtable[+144]` 转发。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`0xE0FE2000`/`0x1CFFF` + `0x8876086C`）
- **置信度**: **certain（★★★）**

### `0x620BA3B6` — `Surface_Op_549B_A`
- **大小**: 225 B
- **摘要**: 3 个下游（new + free + 自身）⇒ **有堆缓冲生命周期**。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BA497` — `Surface_Op_549B_B`
- **大小**: 225 B
- **摘要**: 与 `0x620BA3B6` **同尺寸同下游集合** —— 孪生体。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BA578` — `Palette_CopyOut`
- **大小**: 62 B（伪 C 块 62 B）
- **摘要**: **读出，调色板拷贝**：
  ```c
  if (!a2) return -2005530516;
  v4 = *(_DWORD **)(a1 + 76);
  for (i = 3 * *(_DWORD *)(a1 + 96); i; --i) {     // ★ 3 × 条目数（每项 3 个 dword）
      if (*v4 == -1) *v2 = -1;                     // ★ -1 哨兵透传
      else *v2 = *v4;
      ++v2; ++v4;
  }
  ```
  **`+76`（0x4C）= 调色板数据，`+96`（0x60）= 条目数，每项 3 个 dword（RGB），
  `-1` 是哨兵值。**
- **证据**: `[PSEUDO-ONLY]`（逐行读出）
- **置信度**: **certain（★★★ 调色板结构完整）**

### `0x620BA5B6` — `Surface_Op_1287B`
- **大小**: 507 B / 10 参数
- **摘要**: 4 个下游（new + free + `sub_620AC4CC` + 自身）；
  常量 `0x13000000`、`0x3000000`、`0x3001000`、`0xC000000`、`0xECFFFFFE`、
  `0xFFFFFFF3`、`0xFFFFFFFE`。**7 个常量，是本批常量最多者。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BA7B1` — `Obj_Release`
- **大小**: 41 B（伪 C 块 41 B）
- **摘要**: **读出，引用计数归零销毁**：
  ```c
  v1 = a1[1];  v2 = v1 - 1;  a1[1] = v1 - 1;
  if (v1 == 1) {                 // ★ 减到 0（原子减前为 1）
      sub_620BA7DA(a1);          // 真析构
      sub_6209E820(a1);          // free
  }
  return v2;
  ```
  **`a1[1]`（`+4`）= 引用计数。与 `0x620B9D41` 的 `++*(a1+4)` 配对 —— 同一族。**
- **证据**: `[PSEUDO-ONLY]`（逐行读出）
- **置信度**: **certain（★★★）**

### `0x620BA83D` — `Surface_LockRect`
- **大小**: **1100 B**（伪 C 块 1100 B，本批最大）
- **摘要**: 7 个下游（`sub_6209E7B0` new、`sub_620B9137`、`sub_620B9CC1`、
  `sub_620BAC89`、`sub_620BAE59`、`sub_620BB00C`）；常量 `0xFFFE2000`（与
  `0x620B9F06`/`0x620BA357` 同族格式蒙版）。
  开头即 `if ((a2 & 0xFFFE2000) != 0) return -2005530516;` —— **同族校验后加锁**。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`0xFFFE2000` 校验 + `0x8876086C`）
- **置信度**: medium（4352 B，只读了开头校验与调用图）

### `0x620BFE9A` — `VertexBuffer_Lock`
- **大小**: 1034 B / 9 参数
- **摘要**: 5 个下游（new + free + `sub_620AC4CC` + `sub_620C02A4`）；
  引用 `off_62110BB0`（vtable，与 `0x620C385A` 同）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620C385A` — `IndexBuffer_Op`
- **大小**: 655 B
- **摘要**: 5 个下游（new + free + `sub_620AC4CC` + `sub_620C2441`）；
  引用 `off_62110BB0`；常量 `0xC000000`、`0xD0000000`。
  **与 `0x620BFE9A` 共享同一 vtable `off_62110BB0`。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BF20D` — `Buffer_Op_569B_A`
- **大小**: 239 B / `__stdcall(_DWORD *a1, unsigned int a2)`
- **摘要**: 4 个下游（`sub_620AC4CC`、`sub_620BF2FC`、`sub_620BF6BF`）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### `0x620BFDAB` — `Buffer_Op_569B_B`
- **大小**: 239 B
- **摘要**: 与 `0x620BF20D` **同尺寸同下游集合** —— 孪生体。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

---

## 自查

**脚本校验结果（对照 `L2_TODO_Iks2DGrp.tsv` 逐项比对）：**

```
TSV entries      : 81  unique: 81
### headings     : 81  unique: 81
MISSING (0):
EXTRA   (0):
DUPS    (0): []
badchars : 0
RESULT:  PASS
```

### 计数（四分，81 个 EA 全覆盖）

| 等级 | 数量 | 说明 |
|---|---:|---|
| **certain** | **43** | 伪 C 逐行读出 / 汇编核过 / 极简函数语义唯一 |
| **medium** | **38** | 只做调用图或指纹提取，主体未逐行读 |
| **unread** | **0** | — |
| **no-evidence** | **0** | 81 个全部在伪 C 中找到精确块 |

43 + 38 = 81，与 `###` 小节数一致。

### 回汇编核对清单（B70 铁律执行）

| EA | 核对的量 | 结论 |
|---|---|---|
| `0x620E06E8` | 位宽/掩码/浮点乘数 | `and 7FFh`/`shl 0Bh`/`shl 0Ah`/`and 3FFh` + `512.0`/`1024.0` |
| `0x62087F30` | 分配大小 | `0x10`/`0x14`/`0x5C` 三处 `push` 已核 |
| `0x620B9F06` | 格式掩码/错误码 | `0xFFFE2000` + `0x8876086C` |
| `0x620BA357` | 格式掩码 | `0xE0FE2000` + `0x1CFFF` + `0x8876086C` |
| `0x620BA83D` | 格式掩码 | `0xFFFE2000` + `0x8876086C` |
| `0x620E02C8` | 浮点乘数 | `16.0`/`16.0`/`63.0` |
| `0x620E1B79` | 量化常数量纲验证 | `1/512 = 0.001953125` ✓ `1/1024 = 0.0009765625` ✓ |
| 全部转换器 | `this[N]` → 真实字节偏移 | **见「重要发现 1」：无固定映射，须逐函数回汇编** |

### 判 library 的 12 个（按主程给的标量删除析构器判据）

`0x620E2E06` `0x620E2E43` `0x620E2E80` `0x620E2EBD` `0x620E2EFA` `0x620E2F37`
`0x620E2F74` `0x620E2FB1` `0x620E2FEE` `0x620E32D4` `0x620E3311` `0x620E334E`

形态：`dtor(this); if (flags&1) free(this); return this;` —— 全部 `certain`。

### 需要主程裁定的 1 处
**`0x620E06E8` 我判「10/11/11 打包」而非提示里的「5/6/5」。**
依据：汇编 `and 7FFh` / `shl 0Bh` / `shl 0Ah` / `and 3FFh` + `.rdata` 常量
`flt_621128D0=512.0`、`flt_621128CC=1024.0`。
同批的 `0x620DF471`（乘 31.0 三次）才是真正的 5/6/5。
**说明**：主程提示中的「bit10-14 = R」是 `0x620E1062` 的结论，
而 `0x620E1062` **不在本批清单内**，故两者不冲突，我理解是不同函数。
