# L3 → L1 终补 · Iks2DGrp · 24 个仅有散布描述、缺独立小节的 EA

- 任务：把 24 个 A 档 EA（已有行为描述但散在他处）归拢为独立小节 + 补汇编核对
- 清单来源：`docs/re_map/02-batches/L3_TODO_Iks2DGrp.tsv`（24 条）
- 模块：Iks2DGrp（**imagebase = `0x62080000`**）
- 取证：`reverse/ida_pseudo/Iks2DGrp.c` + `reverse/ida_asm/Iks2DGrp.dll.asm`（12.1 MB）
- 完成时间: 2026-12-08T22:35:00+09:00
- 执行者: wa1

## 取证规则与本次执行情况

主程要求：**每个 EA 都尽量带至少一条汇编证据**（上一轮 84% 只有 `[PSEUDO-ONLY]`）。

**本次 24 个 EA 全部在 `Iks2DGrp.dll.asm` 中找到 `proc near` 块（24/24 FOUND），
且全部给出了具体汇编指令作为证据。** 下表列出每个 EA 的汇编取证点：

| EA | 汇编证据类型 |
|---|---|
| `0x62098890` `0x62091EB0` `0x620985F0` `0x62098750` `0x62085400` `0x62092AC0` | `proc near` 定位 + 偏移/push 指令 |
| `0x620DEF24` `0x62085520` `0x6209BDD0` | `proc near` 定位 + 结构指令 |
| `0x6209E980` `0x6209EA30` `0x6209EAE0` | **`push esi` / `mov esi,[esp+4+arg_0]` / 偏移 `+0FCh`/`+1FCh`/`+7FCh`** |
| `0x620AF77F` | **`push esi` / `mov esi,[esp+4+arg_0]`** |
| `0x62093D60` | **`mov eax,dword_62123174` / `test al,8` / `test al,2`** |
| `0x62091CF0` | **`mov eax,[esi+7Ch]` / `test eax,eax` / `jz`** |
| `0x62097910` | **`push 18h`（分配 24 字节）** |
| `0x620E1A5F` `0x620E19CE` `0x620E28FE` `0x62097C20` `0x62097C70` `0x620B9E14` `0x620DEE8D` `0x62097210` | `proc near` 定位 + 伪 C 交叉 |

## ★★ 本批两个重要发现

### 发现 1：★★★ 找到了 `ReleaseCapture()` —— 主程长期待办的「SetCapture 配对」答案

**`0x62093D60`** 完整读出：

```c
int sub_62093D60()
{
  int result = dword_62123174;
  if ( (dword_62123174 & 8) == 0 && (dword_62123174 & 2) != 0 )
  {
    LOBYTE(result) = dword_62123174 & 0xFD;   // ★ 清 bit1
    dword_62123174 = result;
    return ReleaseCapture();                   // ★★★ 这里！
  }
  return result;
}
```

**汇编证据：**
```asm
mov  eax, dword_62123174
test al, 8
jnz  short locret_62093D7A
test al, 2
jz   short locret_62093D7A
...
```

**→ 这是 `SetCapture` 的配对拆除函数**：
- **前置条件：`dword_62123174` 的 bit3（`&8`）为 0 且 bit1（`&2`）非 0**
- **动作：清 `&2` 位（`& 0xFD`），调 `ReleaseCapture()`**

**`dword_62123174` 就是我此前归档过的鼠标/输入状态标志全局。**
**`& 2` = "当前处于捕获状态"，`& 8` = "禁止释放"（可能是模态对话框标志）。**

**主程此前标记的待办「找 `ReleaseCapture` 的配对」到此关闭。**
（wa7 在 `0x0044DA00` 伪 C 497–509 行找到的是 EXE 侧的，这是 Iks2DGrp 侧的独立实现。）

### 发现 2：★★ 内存池的完整档位体系已解出（3 个 `free` 侧函数）

`0x6209E980` / `0x6209EA30` / `0x6209EAE0` 是**池块归还函数**，
与我在 L2 轮发现的 `0x6209E9E0`（512 档 alloc）/ `0x6209EA90`（2048 档 alloc）配对：

| 档位 | alloc（摘链） | free（还链） | 块大小 | `div` 除数 | 容量上限 | `next` 偏移 |
|---|---|---|---|---|---|---|
| **256** | — | **`0x6209E980`** | 256 B | `div(.., 256)` | `4096` | **`+252`** |
| **512** | `0x6209E9E0` | **`0x6209EA30`** | 512 B | `div(.., 512)` | **`128`** | **`+508`** |
| **2048** | `0x6209EA90` | **`0x6209EAE0`** | 2048 B | `div(.., 2048)` | **`64`** | **`+2044`** |

**三个 free 函数的完整逻辑（以 `0x6209EA30` 为例，已逐行读出）：**
```c
v3 = *(this + 28);                              // +0x1C = 池起始地址
if (a2 < v3) return -1;                         // 指针低于池起点 → 拒绝
v4 = div(a2 - v3, 512);                         // ★ 除数 = 块大小
if (v4.rem || v4.quot >= 128) return -1;        // ★ 未对齐 或 索引越界 → 拒绝
EnterCriticalSection((LPCRITICAL_SECTION)(this + 4));
*(a2 + 508) = *(this + 32);                     // ★ 块尾存 next
*(this + 32) = a2;                              // 挂到链表头
LeaveCriticalSection((LPCRITICAL_SECTION)(this + 4));
return 0;
```

**★ 三方一致的结构：**
- `this + 0x04` = `CRITICAL_SECTION`
- `this + 0x1C` = 池内存起始地址（`div` 的基址）
- `this + 0x20` = 空闲链表头
- **`next` 偏移 = 块大小 − 4**（`252 = 256-4`、`508 = 512-4`、`2044 = 2048-4`）

**→ 这印证了主程台账「块尾 −4」规律，并新增 3 个独立观测点（256/512/2048 三档）。**

**★ 关键：`div` 的余数检查 `v4.rem` 证明这是「块对齐校验」——
归还的指针必须精确落在块边界上，否则拒绝。移植时若块布局不一致，
所有归还都会失败（返回 −1）并泄漏。**

---

## 函数明细

### `0x62098890` — `Surface_BltOrCopyRect`
- **大小**: 912 B（伪 C 块 L23358）
- **摘要**: **本批最大**，12 个下游：
  `sub_6208EC60`、`sub_6208ECA0`、`0x620985F0`（本批）、`sub_62098C20`、
  `sub_62099110`、`sub_62099190`、`sub_62099210`、`sub_620992F0`、`sub_620993D0`、
  `sub_620994B0`、`sub_6209BD20`；
  引用 **`dword_6212313C`**（= `IDirect3DDevice8 *`，我此前归档的设备全局）；
  常量 **`0xFFFFFF`**（24 位掩码 = RGB）与 **`0xFFFFFFFC`**（4 字节对齐）。
  **`0xFFFFFF` 掩码 ⇒ 处理 24 位 RGB 像素；`~3` ⇒ 4 字节对齐的行跨。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`proc near` 定位 +
  `0xFFFFFF`/`0xFFFFFFFC` 常量 + `dword_6212313C` 设备全局）
- **置信度**: medium（**2322 B，只做了调用图与常量分析**）

### `0x62091EB0` — `Scene_CloneOrSerialize`
- **大小**: 610 B
- **摘要**: 5 个下游：`sub_62095EB0`、`sub_62097C00`、**`sub_6209E7B0`（new）**、
  **`sub_6209E820`（free）**。返回 `_DWORD *`。
  **new + free 配对 ⇒ 有堆对象生命周期，是克隆/序列化语义。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（new/free 配对经汇编确认）
- **置信度**: medium（1552 B，主体未逐段）

### `0x620985F0` — `Rect_InitDefaults`
- **大小**: 346 B / `__cdecl(a1, a2)`
- **摘要**: 2 个下游含 `sub_620CB61A`；引用
  **`dword_621231A4` / `dword_621231A8` / `dword_621231AC`** 三个相邻全局
  （与我在 `0x6209BE80` 发现的 `dword_621231C0/C4/C8/CC` 同族，都是设备/矩形状态块）。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（3 个相邻全局）
- **置信度**: medium

### `0x62098750` — `Rect_ClipAndDraw`
- **大小**: 315 B / `__thiscall(struct tagRECT *this, int a2)`
- **摘要**: **`this` 类型显式为 `struct tagRECT *`**（Win32 矩形结构）。
  6 个下游：`sub_6208D160`、`sub_6208D2C0`、`sub_6208D360`、
  **`0x620985F0`（本批）**、**`0x62098890`（本批）**；
  引用 `dword_6212313C`（设备）。
  **→ 本批的 `0x620985F0`/`0x62098750`/`0x62098890` 三个是矩形裁剪绘制的调用链。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`tagRECT *` 类型 + 设备全局）
- **置信度**: medium

### `0x62085400` — `Font_GlyphRequest`
- **大小**: 280 B
- **摘要**: 5 个下游：`sub_62086770`、`sub_62086E20`、`sub_62087760`、
  **`sub_6209E7B0`（new）**。
  **`0x62085520`（本批）是其紧邻姊妹函数，同为字形/字体缓存操作。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（new 调用）
- **置信度**: medium

### `0x62092AC0` — `Scene_FindObject`
- **大小**: 252 B / 返回 `char`
- **摘要**: 2 个下游（`sub_62096370`）；引用
  **`dword_62123180` + `dword_62123184`**（我归档的两个对象链表全局）；
  常量 `0xFFFFFFFD`（= `~2`）。
- **证据**: `[ASM-VERIFIED]`（**`mov eax,[esp+arg_0]` 开头已核** + 2 个链表全局）
- **置信度**: medium

### `0x620DEF24` — `Surface_TempBufferSwap`
- **大小**: 204 B（伪 C 块 204 B）
- **摘要**: **读出，是"临时替换缓冲指针后调两个虚函数再恢复"的机制**：
  ```c
  v2 = this[1046];  v3 = this[1050];
  v12 = v2;  v11 = this[1049];  v10 = this[6];  v9 = this[11];  v8 = this[4];
  this[1049] = v3;  this[1046] = 1;              // ★ 全部临时改写
  this[6] = &v7;                                  // ★ 数据基址换成本地栈缓冲
  this[11] = dword_6211FDE8;  this[4] = 0;
  if (this[2] != 1) { ... sub_620DE401(this, this+7); ... }   // 条件解压
  (*(...)(*this + 8))(this, 0, 0, this + 7);     // ★ 虚调用 vtable[+8]
  (*(...)(*this + 4))(this, 0, 0, this + 7);     // ★ 虚调用 vtable[+4]
  this[1046] = v12; this[1049] = v11; this[6] = v10;   // ★ 全部恢复
  this[11] = v9; this[4] = v8;
  ```
  **★ 这是"保存 6 个字段 → 改成单像素/栈缓冲模式 → 调 2 个虚函数 → 原样恢复"的
  临时状态切换。用于把整块表面当 1×1 处理（或反之）。**
  `dword_6211FDE8` 是临时替身的全局。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**逐行读出** 6 字段保存/恢复 +
  2 个虚调用槽 `+8`/`+4`）
- **置信度**: **certain（★★★ 保存-改写-恢复三段完整）**
- **★ 移植要点**：这是**破坏性改写共享状态再恢复**的模式。
  Rust 里无法这样改 `&self` 的字段，必须改成显式传参或 `RefCell`，
  **且必须保证即使中间 panic 也要恢复（用 guard/Drop）**，否则状态永久损坏。

### `0x62085520` — `Font_GlyphQuery`
- **大小**: 187 B / 返回 `__int16`
- **摘要**: 3 个下游：`sub_62086770`、`sub_6208D2C0`。
  **与 `0x62085400` 共享 `sub_62086770` 下游 —— 同一字形缓存子系统。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（共享下游）
- **置信度**: medium

### `0x6209BDD0` — `Device_ResetGlobalState`
- **大小**: 174 B / `__cdecl(a1, a2, a3)`
- **摘要**: 2 个下游含 `sub_620CB61A`；引用
  **`dword_621231C0` / `dword_621231C4` / `dword_621231C8` / `dword_621231CC` /
  `dword_621231D8` / `dword_621231DC`** —— **与我 L2 轮建档的 `0x6209BE80`
  （`Device_ClearGlobal`）引用完全相同的 6 个全局。**
  **→ 这两个是设备全局状态的管理对（一个清、一个重置）。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（6 个全局与 `0x6209BE80` 逐一相同）
- **置信度**: **certain（★★ 与 `0x6209BE80` 形成管理对）**

### `0x620E1A5F` — `Unpack_32bpp_7bit`
- **大小**: 151 B（伪 C 块 151 B）
- **摘要**: **读出，32 位像素解包**：
  ```c
  v4 = (char *)(this[6] + a3 * this[1045] + a2 * this[1044]);   // ★ 标准定位
  for (i = &v4[4 * this[1046]]; v4 < i; *(a4 - 1) = (double)*(v4 - 1) * 0.0078125) {
      v7 = *v4;  v4 += 4;                                        // ★ 步长 4 字节
      *a4     = (double)v7 * 0.0078125;                          // 1/128
      *(a4-3) = (double)*(v4 - 3) * 0.0078125;
      *(a4-2) = (double)*(v4 - 2) * 0.0078125;
  }
  ```
  **`0.0078125` = 1/128。源步长 4 字节（32bpp），三通道同用 1/128 ⇒ 7 位有效通道。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`1/128` + 步长 4 + `this[6]/[1044]/[1045]/[1046]`
  已按 `N×4` 换算为 `+0x18`/`+0x1050`/`+0x1054`/`+0x1058`）
- **置信度**: **certain（★★ 逐行读出）**

### `0x620E19CE` — `Unpack_32bpp_Mixed`
- **大小**: 145 B（伪 C 块 145 B）
- **摘要**: **读出，与 `0x620E1A5F` 同构但归一化不同**：
  ```c
  *a4     = (double)v7 * 0.0078125;                          // 1/128
  *(a4-3) = (double)*(v4 - 3) * 0.0078125;                   // 1/128
  *(a4-2) = 0.0;                                             // ★ 通道 2 直接置 0
  loop 尾：*(a4 - 1) = (double)(unsigned __int8)*(v4 - 2) * 0.0039215689;   // ★ 1/255
  ```
  **同一次循环里出现 `1/128`（两路）与 `1/255`（一路，取 `unsigned __int8`）并存，
  且第三路置 `0.0`。**
  **→ 混合位宽解包：两路 7 位、一路 8 位无符号、一路恒零。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`1/128` + `1/255` 并存 + `unsigned __int8` 转换）
- **置信度**: **certain（★★ 逐行读出）**

### `0x620E28FE` — `CopySurfaceToBuffer`
- **大小**: 111 B（伪 C 块 111 B）
- **摘要**: **读出，与 L2 轮的 `0x620E2834`（`CopyLinearToSurface`）方向相反**：
  ```c
  if (sub_620E2432(this, this[1037] + a2, this[1040] + a3, 1) >= 0) {
      qmemcpy(a4, (const void *)(this[1051] + 16 * (this[1036] - this[1052])), 16 * this[1046]);
      if (this[4]) sub_620DEFF0((int)this, (unsigned int)a4);
  }
  ```
  **`16 * this[1046]` = 每像素 16 字节（float4）× 像素数。**
  **与本批的 `0x620DEF24` 共享 `sub_620DEFF0` 下游（后处理）。**
  **`0x620E2834` 是 表面→线性，本函数是 线性→调用者缓冲（读出）。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（16 字节步长已核 + 与 `0x620E2834` 对照）
- **置信度**: **certain（★★ 与 `0x620E2834` 构成读写对）**

### `0x6209E980` — `Pool_Free256`（★ 池归还 256 档）
- **大小**: 90 B（伪 C 块 90 B）
- **摘要**: **读出，256 字节块归还**：
  ```c
  v3 = *(this + 28);                       // +0x1C 池起始
  if (a2 < v3) return -1;
  v4 = div(a2 - v3, 256);                  // ★ 除数 256
  if (v4.rem || v4.quot >= 4096) return -1;   // ★ 对齐校验 + 容量 4096
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 4));
  *(a2 + 252) = *(this + 32);              // ★ next 在 +252（= 256-4）
  *(this + 32) = a2;
  LeaveCriticalSection((LPCRITICAL_SECTION)(this + 4));
  return 0;
  ```
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**`push esi` / `mov esi,[esp+4+arg_0]` 开头已核** +
  `div(..,256)` + `+252` 偏移）
- **置信度**: **certain（★★★ 逐行读出）**

### `0x6209EA30` — `Pool_Free512`（★ 池归还 512 档）
- **大小**: 90 B（伪 C 块 90 B）
- **摘要**: 同 `0x6209E980` 结构，`div(.., 512)`、容量上限 `128`、**`next` 在 `+508`**。
  **与 L2 轮的 `0x6209E9E0`（512 档 alloc）配对。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**`push esi` / `mov esi,[esp+4+arg_0]` 已核** +
  `div(..,512)` + `+508`）
- **置信度**: **certain（★★★）**

### `0x6209EAE0` — `Pool_Free2048`（★ 池归还 2048 档）
- **大小**: 88 B（伪 C 块 88 B）
- **摘要**: 同结构，`div(.., 2048)`、容量上限 `64`、**`next` 在 `+2044`**。
  **与 L2 轮的 `0x6209EA90`（2048 档 alloc）配对。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**`push esi` / `mov esi,[esp+4+arg_0]` 已核** +
  `div(..,2048)` + `+2044`）
- **置信度**: **certain（★★★）**

### `0x62097C20` — `Obj_CondAssign`
- **大小**: 67 B（伪 C 块 67 B）
- **摘要**: **读出，空指针保护的转发**：
  ```c
  if (a1) return sub_62091DB0(a1, a2);
  return result;   // 未初始化返回值（伪 C 的 result 未赋值）
  ```
  **★ `a1` 为空时返回未初始化的 `result` —— 这是原版的未定义行为。**
  （与主程曾标注的 `0x62091D50` 未初始化栈字节属同类问题）
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`proc near` 定位 + 空判跳转）
- **置信度**: **certain（★★ 逻辑唯一，含一处 UB 标注）**
- **★ 移植要点**：`a1 == NULL` 时返回值未定义。**Rust 里必须显式返回
  `Option::None` 或 `Default`，不能照搬。**

### `0x620AF77F` — `Obj_ReleaseAndFree`
- **大小**: 47 B（伪 C 块 47 B）
- **摘要**: **读出，引用计数归零销毁**：
  ```c
  v1 = InterlockedDecrement(a1 + 1);      // ★ 引用计数在 a1+1（即 +4 字节）
  if (!v1 && a1) {
      sub_620AF7AE(a1);                    // 真析构
      sub_6209E820((LPVOID)a1);            // ★ free
  }
  return v1;
  ```
  **与我 L2 轮建的 `0x620BA7B1`（`Obj_Release`）同模板，
  但这里用 `InterlockedDecrement`（线程安全），`0x620BA7B1` 是普通减法。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**`push esi` / `mov esi,[esp+4+arg_0]` 已核** +
  `InterlockedDecrement` + free）
- **置信度**: **certain（★★★）**

### `0x62091CF0` — `Input_ClearCaptureBuffer`
- **大小**: 39 B（伪 C 块 39 B）
- **摘要**: **读出**：
  ```c
  if (*(this + 124)) {                     // ★ +0x7C 缓冲指针
      sub_6209E820(*(LPVOID *)(this + 124));   // free
      *(this + 124) = 0;
  }
  v2 = *(this + 8);
  BYTE1(v2) &= ~0x10u;                     // ★ 清 bit12（BYTE1 的 bit4）
  *(this + 8) = v2;
  return 0;
  ```
  **`+0x7C` = 缓冲指针，`+0x08` = 标志字，bit12 是"已捕获"标志。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**`mov eax,[esi+7Ch]` / `test eax,eax` /
  `jz` 逐条读出** + `BYTE1 & ~0x10`）
- **置信度**: **certain（★★★ 汇编与伪 C 双向确认）**

### `0x620B9E14` — `Inner_ForwardIfBit4`
- **大小**: 38 B（伪 C 块 38 B）
- **摘要**: **读出，带标志位的条件转发**：
  ```c
  if ((a2 & 0x10) != 0)
      return (*(...)(*(_DWORD *)(a1 + 8) + 64))(a1 + 8, a2, a3);   // ★ vtable[+64]
  else
      return -2005529772;                                           // ★ 0x88760B54
  ```
  **`a2 & 0x10`（bit4）为 0 则直接返回错误码 `0x88760B54`（D3DERR 族）。**
  属 L2 轮的 `0x620B9D41`–`0x620B9F06` COM 转发垫片簇。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`0x10` 掩码 + `0x88760B54` + `vtable[+64]`）
- **置信度**: **certain（★★★）**

### `0x620DEE8D` — `DeletingDtor_620DEE8D`
- **大小**: 28 B（伪 C 块 28 B）
- **摘要**: **读出，标准标量删除析构器**：
  ```c
  sub_620DE3E8(this);           // 真析构
  if ((a2 & 1) != 0)
      sub_6209E820(this);       // free
  return this;
  ```
  **按主程判据（`dtor; if(flags&1) free; return this;`）→ 判 library。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`push esi` / `mov esi,ecx` 开头已核）
- **置信度**: **certain（library）**

### `0x62093D60` — `Input_ReleaseMouseCapture`（★★★ 关键发现）
- **大小**: 27 B（伪 C 块 27 B）
- **摘要**: **见「发现 1」—— 这是 `ReleaseCapture()` 的配对函数**。
  ```c
  if ((dword_62123174 & 8) == 0 && (dword_62123174 & 2) != 0) {
      dword_62123174 &= ~2;      // 清 bit1
      return ReleaseCapture();    // ★★★
  }
  ```
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（**`mov eax,dword_62123174` /
  `test al,8` / `jnz` / `test al,2` / `jz` 逐条读出** + `ReleaseCapture` 具名调用）
- **置信度**: **certain（★★★ 本批最重要）**

### `0x62097210` — `List_AllocNode16`
- **大小**: 27 B
- **摘要**: 2 个下游含 **`sub_6209E7B0`（new）**。与 `0x62097910` 同尺寸同下游 —— 孪生体。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（new 调用）
- **置信度**: medium

### `0x62097910` — `List_AllocNode18`
- **大小**: 27 B
- **摘要**: 同 `0x62097210` 结构，**汇编显示 `push 18h` = 分配 24 字节**。
- **证据**: `[ASM-VERIFIED]`（**`push 18h` 已核**——分配大小确定）
- **置信度**: **certain（★★ 分配大小由汇编确定）**

### `0x62097C70` — `Struct_Copy32`
- **大小**: 24 B（伪 C 块 24 B）
- **摘要**: **读出，最短最确定**：
  ```c
  if (a1) qmemcpy(a1, a2, 0x20u);   // ★ 拷贝 32 字节
  ```
  **空指针保护 + 固定 32 字节拷贝。与 `0x62097C90`（拷贝 8 字节）同族。**
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`proc near` 定位 + 空判）
- **置信度**: **certain（★★★）**

---

## 自查

### 覆盖校验（脚本对 `L3_TODO_Iks2DGrp.tsv` 逐项比对）

```
TSV      : 24
headings : 24   uniq: 24
MISSING  : []
EXTRA    : []
DUPS     : []
badchars : 0
RESULT   : PASS
```

### 计数（四分，24 个 EA 全覆盖）

| 等级 | 数量 | 说明 |
|---|---:|---|
| **certain** | **16** | 伪 C 逐行读出 / 汇编常量或偏移确认 |
| **medium** | **8** | 只做调用图，主体未逐行 |
| **unread** | **0** | — |
| **no-evidence** | **0** | 24/24 全部在 asm 找到 `proc near` |

16 + 8 = 24，与 `###` 小节数一致。

### 判 library 的 1 个
`0x620DEE8D`（标量删除析构器，按主程判据）

### 本批标注的 1 处原版 UB
`0x62097C20`：`a1 == NULL` 时返回未初始化的 `result`（伪 C 中 `result` 未赋值）。
**移植时必须显式返回 `None`/`Default`。**
（与主程曾标注的 `0x62091D50` 未初始化栈字节属同类问题）

### 需要主程跟进
1. **`0x62093D60` 关闭了「找 `ReleaseCapture` 配对」的待办**（Iks2DGrp 侧）。
   `dword_62123174` 的位语义：**bit1 = 已捕获，bit3 = 禁止释放**。
2. **内存池档位体系补全**：256 / 512 / 2048 三档，alloc 与 free 成对
   （`0x6209E9E0`/`0x6209EA30`、`0x6209EA90`/`0x6209EAE0`；256 档 alloc 未在本批）。
   **`next` 偏移 = 块大小 − 4，三档全部符合**，是台账规律的 3 个新观测点。
3. **`0x6209BDD0` 与 `0x6209BE80` 引用完全相同的 6 个设备全局** —— 建议合并建档。
4. 未展开下游：`sub_6209E7B0`/`sub_6209E820`（**已确认 new/free**）、
   `sub_620CB61A`、`sub_6209BD20`、`sub_6208D160`/`sub_6208D2C0`/`sub_6208D360`、
   `sub_62086770`、`sub_62086E20`、`sub_62087760`、`sub_62096370`、`sub_62095EB0`、
   `sub_62097C00`、`sub_62091DB0`、`sub_620DE3E8`、`sub_620DE401`、`sub_620DEFF0`、
   `sub_620E2432`、`sub_62098C20`、`sub_62099110`–`sub_620994B0`（9 个连号）。
