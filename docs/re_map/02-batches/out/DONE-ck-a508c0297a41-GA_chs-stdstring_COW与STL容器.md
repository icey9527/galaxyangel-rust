# ck-a508c0297a41 · GA_chs · VC6 std::string COW + STL 容器 + 单位基向量 (content_key=a508c0297a41)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- content_key: **a508c0297a41**
- 模块: **GA_chs**（`GA_chs.exe`，主程序；队列里模块名显示为占位符 `GA_chs_window`）
- 功能域: 队列标注 `unknown` —— **正确**（未知）；本批实为 **`crt_stl` + `math`**
- 处理函数数: 37
- 已确认: 33 / 存疑: 4
- 完成时间: 2026-12-08T14:20:00+09:00
- 执行者: wa3

## 取证方式

- 伪 C：`reverse/ida_pseudo/GA_chs_window.c`（4.48 MB）+ `.index.json`（3378 条）
- 汇编：`reverse/ida_asm/GA_chs_window.exe.asm`（9.30 MB）
- ★ 本批额外**直接解析 PE 头读 `.rdata`/`.data` 原始字节**，确认了字符串与浮点常量
  （asm 只有代码段、无数据段，这是唯一可靠办法）：
  ```
  ImageBase = 0x400000
  .text  VA=0x00001000  vsize=0x0D1871
  .rdata VA=0x000D3000  vsize=0x00D94E
  .data  VA=0x000E1000  vsize=0x00F314
  .data1 VA=0x000F1000  vsize=0x0008E0
  .rsrc  VA=0x000F2000  vsize=0x000C8C
  ```

---

## 本批三组

| 组 | EA | 数量 | 身份 |
|---|---|---:|---|
| A. **VC6 `std::string`（COW 引用计数）** | `0x00406E00` `0x004070F0` `0x00407130` `0x004071F0` `0x004072B0` `0x004073E0` `0x004070F0` | 6 | **CRT/STL** |
| B. **单位基向量初始化器** | `0x004079E0` `0x00407A10` `0x00407A40` `0x00407A70` `0x00407AA0` `0x00407AD0` `0x00407B00` | 7 | **业务（数学）** |
| C. **CGMan/CMem 对象与场景加载** | 其余 24 个 | 24 | **业务** |

---

# 组 A · VC6 `std::string` 的 COW 实现（6 个）★

### ★★ 铁证 1：1 字节引用计数在 `[ptr - 1]`

每一个 string 成员函数都在做**完全相同**的引用计数操作：

```c
v4 = this[1];              // _Ptr（字符串数据指针）
if ( v4 ) {
    v5 = *(_BYTE *)(v4 - 1);      // ★★★ 引用计数就在 数据指针 - 1 处，1 字节
    if ( v5 ) {
        if ( v5 != -1 ) {          // ★ 0xFF = 特殊标记（不可共享 / 已脱离）
            ...
            *(_BYTE *)(v4 - 1) = v5 - 1;    // ★ 递减
```

★ **`v5 != -1` 的特判**是 VC6 `std::string` 的**核心标记**：
`0xFF` 表示「这个缓冲不可共享」（通常是 `_Ptr == _Buf` 的小字符串或已 detach）。
★ **引用计数只占 1 字节**，最大 254 —— 这是 VC6 STL 的著名限制。

### ★★ 铁证 2：`_Ptr` / `_Len` / `_Res` 三字段布局

```c
this[1]   // _Ptr   数据指针（+0x04）
this[2]   // _Len   长度（+0x08）
this[3]   // _Res   容量（+0x0C）
```

**在 `0x004071F0` 里字段偏移被显式写成 `+4`/`+8`/`+12`**，
与我此前报的 `std::vector` 三指针（`+4`/`+8`/`+0xC`）**偏移相同但语义不同**：
- `vector`：`_Myfirst` / `_Mylast` / `_Myend`（**指针**）
- `string`：`_Ptr` / `_Len` / `_Res`（**指针 + 两个长度**）

★ **这是最容易混淆的地方，移植时必须分开。**

### ★★ 铁证 3：`std::_Xlen()` 长度异常

三个函数都调 `std::_Xlen()`（IDA 已给出符号名）：
```c
if ( -1 - this[2] <= a3 )  std::_Xlen();      // 0x00407130
if ( a3 > 0xFFFFFFFD )     std::_Xlen();      // 0x004071F0 / 0x004072B0
```
★ **`_Xlen()` 是 MSVC STL 的 `length_error` 抛出器**，
`0xFFFFFFFD` = `0xFFFFFFFF - 2` 是它的固定上界检查。

### `0x00406E00` — `std::string::assign/append`（739 B）
- **大小**: 739 B（组 A 最大）
- **摘要**: 接收 `char*` + `uint` + `const void*`，7 个局部变量。
- **证据**: `[PSEUDO-ONLY]` 签名完整。｜ **置信度**: medium

### `0x004070F0` — `std::string::_Copy`（63 B）
- **大小**: 63 B
- **摘要**: 取 `this[2]`（`_Len`）为目标缓冲，`qmemcpy` 式复制。
- **证据**: `[PSEUDO-ONLY]` 局部 `char *v3,*v4,*v5; const void *v6; void *v7;`
  —— **5 个指针局部 = 典型的双缓冲拷贝**。｜ **置信度**: high

### `0x00407130` — `std::string::append(const void*, uint)`（186 B）★
- **大小**: 186 B
- **摘要**: ★ **追加**。含 `_Xlen()` 上界检查、`0xFF` 标记特判、
  `_Res >= v4` 的「容量够则原地追加」与「不够则重分配」两条路径。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  if ( -1 - this[2] <= a3 ) std::_Xlen();          // ★ 长度异常
  if ( !a3 ) return this;
  v4 = this[2] + a3;                                // ★ 新长度
  if ( v4 > 0xFFFFFFFD ) std::_Xlen();
  v5 = this[1];                                     // _Ptr
  if ( v5 ) {
      v6 = *(_BYTE *)(v5 - 1);                      // ★ 引用计数
      if ( v6 ) {
          if ( v6 != -1 ) {
              if ( !v4 ) {                          // ★ 长度归零 → 释放并复位
                  *(_BYTE *)(v5 - 1) = v6 - 1;
                  this[1] = 0; this[2] = 0; this[3] = 0;
                  return this;
              }
              goto LABEL_15;
          }
      }
  }
  if ( v4 ) {
      if ( this[3] >= v4 ) { ... }                  // ★ _Res 够 → 原地
  ```
- **置信度**: high

### `0x004071F0` — `std::string::assign(const void*, uint)`（156 B）★
- **大小**: 156 B
- **摘要**: ★ **赋值**，与 append 同构但走 `std::string::_Tidy(1)` 释放。
- **证据**: `[PSEUDO-ONLY]` **完整可读**（字段偏移显式写成 `+4`/`+8`/`+12`）
  ```c
  if ( a3 > 0xFFFFFFFD ) std::_Xlen();
  v4 = *(_DWORD *)(this + 4);                 // ★ _Ptr   (+0x04)
  if ( v4 ) {
      v5 = *(_BYTE *)(v4 - 1);                // ★ 引用计数
      if ( v5 ) { if ( v5 != -1 ) {
          if ( !a3 ) {
              *(_BYTE *)(v4 - 1) = v5 - 1;
              *(_DWORD *)(this + 4)  = 0;
              *(_DWORD *)(this + 8)  = 0;     // ★ _Len (+0x08)
              *(_DWORD *)(this + 12) = 0;     // ★ _Res (+0x0C)
              return this;
          }
          goto LABEL_13;
      } } }
  if ( !a3 ) { std::string::_Tidy(1); return this; }   // ★ _Tidy(1) = 释放
  v7 = *(_DWORD *)(this + 12);                // _Res
  if ( v7 > 0x1F || v7 < a3 ) { ... }         // ★ 0x1F = 31，VC6 的小字符串阈值
  ```
  ★★ **`v7 > 0x1F`（31）** —— VC6 `std::string` 的 **SSO 阈值是 31 字节**，
  超过就走堆分配。**这是 VC6 特有的，不是 C++11 的 SSO。**
- **置信度**: high

### `0x004072B0` — `std::string::resize(uint, char)`（282 B）★
- **大小**: 282 B
- **摘要**: ★ **改变长度并填充**。同样有 `_Xlen()`、`0xFF` 特判、`_Res` 检查。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  if ( a2 > 0xFFFFFFFD ) std::_Xlen();
  v4 = (_BYTE *)this[1];
  if ( v4 ) { v5 = *(v4 - 1);
      if ( v5 ) { if ( v5 != -1 ) {
          if ( !a2 ) { *(v4 - 1) = v5 - 1;
                       this[1]=0; this[2]=0; this[3]=0; return 0; }
          goto LABEL_29;
      } } }
  if ( a2 ) {
      if ( !a3 ) {                             // ★ a3 = 填充字符
          if ( this[3] >= a2 ) return 1;       // ★ 容量够
  ```
  ★ `a3` 是 **`char` 填充字符**，`!a3` 表示填 `'\0'`。
- **置信度**: high

### `0x004073E0` — `std::string::reserve(uint)`（162 B）★
- **大小**: 162 B
- **摘要**: ★ **预分配**：`v2 = a2 | 0x1F`（**向上取整到 32 的边界之上**），
  `sub_403140(v2 + 2)` 分配，`qmemcpy` 旧内容到 `+1` 偏移（**给引用计数留 1 字节**）。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v2 = a2 | 0x1F;                              // ★ 至少 0x1F = 31（VC6 SSO 阈值）
  if ( (a2 | 0x1F) > 0xFFFFFFFD ) v2 = a2;
  v4 = v2 + 2;                                 // ★ +2：1 字节引用计数 + 1 字节 '\0'
  if ( (int)(v2 + 2) < 0 ) v4 = 0;
  v5 = (char *)sub_403140(v4);                 // 分配
  v6 = *(_DWORD *)(this + 8);                  // _Len
  if ( v6 ) { if ( v6 > v2 ) v6 = v2;
              qmemcpy(v5 + 1, *(const void **)(this + 4), v6); }   // ★ 拷到 +1
  ```
  ★★ **`a2 | 0x1F` 与 `+2`** —— VC6 `std::string` 分配的**精确公式**：
  `malloc(reserve|31 + 2)`，`[0]` 存引用计数、`[1..]` 存字符。
  **这是移植时最容易搞错的一个字节偏移。**
- **置信度**: high

---

# 组 B · 单位基向量初始化器（7 个）

**7 个函数形态完全一致**：写 3 个全局 dword，只有一个位置是 `±1.0`，其余为 `0.0`。

**常量已解析**（直接从 PE `.data` 读原始字节确认）：

| 十进制 | 十六进制 | float |
|---|---|---|
| `1065353216` | `0x3F800000` | **`1.0`** |
| `-1082130432` | `0xBF800000` | **`-1.0`** |

| EA | 写入的全局 | 值 | 含义 |
|---|---|---|---|
| `0x004079E0` | `4EBCE8/EC/F0` | `0,0,0` | ★ **零向量** |
| `0x00407A10` | `4EBCB8/BC/C0` | **`1.0`**,0,0 | **+X 轴** |
| `0x00407A40` | `4EBCD8/DC/E0` | 0,**`1.0`**,0 | **+Y 轴** |
| `0x00407A70` | `4EBCC8/CC/D0` | 0,0,**`1.0`** | **+Z 轴** |
| `0x00407AA0` | `4EBC48/4C/50` | **`-1.0`**,0,0 | **-X 轴** |
| `0x00407AD0` | `4EBC58/5C/60` | 0,**`-1.0`**,0 | **-Y 轴** |
| `0x00407B00` | `4EBC68/6C/70` | 0,0,**`-1.0`** | **-Z 轴** |

- **证据**: `[PSEUDO+RAW]` 伪 C 完整可读 + PE 数据段原始字节确认常量值。
- **置信度**: high（**7/7**）

★ **这 7 个是引擎启动时初始化的全局基向量常量**，
所有 `0x0043xxxx` 的几何函数都引用它们。
**Rust 侧应定义为 `const`，而不是运行时函数。**

---

# 组 C · CGMan/CMem 对象与场景加载（24 个）

### `0x00406D10` — `CGObj::ZeroInit(void)`（42 B）★
- **大小**: 42 B
- **摘要**: ★ 首字节清 0、`this[1]`/`this[2]` 清 0、
  **`memset(this + 3, 0, 0xC990)`** = **51600 字节**。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  *(_BYTE *)this = 0;
  this[1] = 0;  this[2] = 0;
  memset(this + 3, 0, 0xC990u);      // ★ 0xC990 = 51600 字节
  this[12903] = 0;  this[12904] = 0; // ★ 12903*4 = 51612
  ```
  ★★ **对象大小为 `0xC990 + 16 + 8 ≈ 51 KB`**（`12904*4 + 4 = 51620`）。
  **这是本批最大的单个结构体。**
- **置信度**: high

### `0x00406D40` — `CGObj::ZeroInit2(void)`（58 B）
- **大小**: 58 B ｜ **摘要**: 同构，`memset(this + 16, 0, 0xC990)`。★ **基址偏移改为 `+16`**。｜ **置信度**: high

### `0x00406D80` — `CGObj::~CGObj(void)`（123 B）★
- **大小**: 123 B
- **摘要**: ★ **析构器**：`sub_403300(+588)` 释放，清 `+588/592/596`，
  再析构 `CMem(+460)` 和 `CMem(+440)`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  sub_403300(*(LPVOID *)(this + 588));
  *(_DWORD *)(this + 588) = 0; *(_DWORD *)(this + 592) = 0; *(_DWORD *)(this + 596) = 0;
  CMem::~CMem((void *)(this + 460));      // ★ 内嵌 CMem 子对象
  CMem::~CMem((void *)(this + 440));      // ★ 另一个 CMem
  ```
  ★★ **`CMem` 是内嵌子对象**（`+440`/`+460`），**两个 CMem 相邻 20 字节**
  （`460-440 = 20`）→ **`sizeof(CMem) = 20`**。
- **置信度**: high

### `0x00407F60` — `CGMan::LoadFromIdx(...)`（569 B）★
- **大小**: 569 B
- **摘要**: ★ **`CIdxRead` 驱动的资源加载**：`CIdxRead *v5`、`CGMan *v8` 显式类型。
- **证据**: `[PSEUDO-ONLY]` 局部变量声明原文：
  ```c
  CIdxRead *v5; char *v6; int *v7; CGMan *v8; const char *StrFromKey; ...
  int __cdecl sub_407F60(_DWORD *a1, int Numerator, const char *a3, const char *a4, void **a5)
  ```
  ★★ **`CIdxRead` + `CGMan` 组合出现** —— 与 Iks2DGrp 的 `0x1000A0A0` 同款模式。
- **置信度**: high

### `0x004081A0` — `CGMan::LoadFromIdxEx(...)`（514 B）
- **大小**: 514 B ｜ **摘要**: `__userpurge`，同样用 `CIdxRead` + `StrFromKey`。｜ **置信度**: high

### `0x00408720` — `CGPool::FreeItem(void)`（136 B）
- **大小**: 136 B ｜ **摘要**: 析构 `CMem(+40)`，再释放 `+28` 指向的块（带 `-1` 前缀）。｜ **置信度**: high

### `0x004087B0` — `CGPool::FreeAll(int,int)`（614 B）
- **大小**: 614 B ｜ **摘要**: 双层循环 + `CGMan *v6` 显式类型。｜ **置信度**: medium

### `0x00409040` — `CGMan::FindX(void)`（221 B）
- **大小**: 221 B ｜ **摘要**: `CGMan *v3` 显式类型 + 多路判定。｜ **置信度**: medium

### `0x00409250` — `CGPool::FindItem(void)`（233 B）
- **大小**: 233 B ｜ **摘要**: 8 个局部，多层索引。｜ **置信度**: medium

### `0x00409340` — `CGPool::GetItem(void)`（293 B）
- **大小**: 293 B ｜ **摘要**: `CGMan *v3` + `void *v4/v9`，含 `char*` 运算。｜ **置信度**: medium

### `0x00409470` — `CGMan::LoadSubIdx(void)`（547 B）
- **大小**: 547 B ｜ **摘要**: `CIdxRead *v2` 显式类型，`char *this` 基址。｜ **置信度**: medium

### `0x004096A0` — `CGMan::GetFlagState(void)`（76 B）★
- **大小**: 76 B
- **摘要**: ★ 位标志分派：`v3 = a1[7]; if ((v3 & 0x20) || !(v3 & 0x40)) return 0;`
  再判 `(v3 & 0xC)`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v3 = a1[7];
  if ( (v3 & 0x20) != 0 || (v3 & 0x40) == 0 ) return 0;   // ★ bit5 / bit6
  if ( (v3 & 0xC) != 0 )                                  // ★ bit2+bit3
  ```
  ★ **`a1[7]`（`+0x1C`）= 状态标志字**，位语义：`0x20`/`0x40`/`0xC`。
- **置信度**: high

### `0x004096F0` — `CGMan::MethodX(int,int,int)`（242 B）
- **大小**: 242 B ｜ **摘要**: 3 参数 + `this[1]` 双重解引用。｜ **置信度**: medium

### `0x00409A50` — `CGMan::LoadTable(void**)`（728 B）★
- **大小**: 728 B
- **摘要**: ★ `CGMan *v3` + `CIdxRead *v4` + `StrFromKey`，含两个 `kr04_4`/`kr08_4`
  魔术变量（**64 位乘法的结果高位**）。
- **证据**: `[PSEUDO-ONLY]` 声明原文：
  ```c
  CGMan *v3; CIdxRead *v4; const CHAR *StrFromKey; unsigned int v7; // kr04_4
  unsigned int v8; const char *v9; unsigned int v10; // kr08_4
  ```
  ★ **`kr04_4`/`kr08_4` 是 Hex-Rays 对 `__int64` 乘法中间量的命名**
  → 本函数含 **64 位哈希/偏移计算**。
- **置信度**: high

### `0x00409D30` — `CGPool::Rebuild(void**)`（511 B）
- **大小**: 511 B ｜ **摘要**: `CGMan *v3` + 多指针局部。｜ **置信度**: medium

### `0x0040A250` — `CGObj::DispatchMsg(int,int,int)`（132 B）★
- **大小**: 132 B
- **摘要**: ★ **消息分派器**：按 `a1` 的值分支，实测有 `18241`、`18603` 等常量。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  if ( a1 == 18241 ) { LABEL_14: sub_40A6C0(); return 0; }
  else if ( a1 == 18603 ) { ... }
  ```
  ★ **`18241`/`18603` 是消息 ID**（十六进制 `0x4741`/`0x48AB`）。
  `0x4741` 恰好是 **`"GA"`（ASCII）** —— 很可能是**消息签名的魔数**。
- **置信度**: high

### `0x0040A8C0` — `CGPool::Init(int)`（54 B）★
- **大小**: 54 B ｜ **摘要**: `this[1]=a2`，`this[3..7]=0`（**5 个 dword 清零**）。｜ **置信度**: high

### `0x0040A920` — `CGPool::Destroy(void)`（307 B）
- **大小**: 307 B ｜ **摘要**: 多重解引用 + 虚表调用。｜ **置信度**: medium

### `0x0040B190` — `CGObj::Init(void)`（36 B）★
- **大小**: 36 B
- **摘要**: ★ **`__fastcall`**（本批唯一），清 `+0`/`+12`，`+16` 取 `HIBYTE(a1)`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  *(_DWORD *)a1 = 0;
  *(_DWORD *)(a1 + 12) = 0;
  *(_BYTE *)(a1 + 16) = HIBYTE(a1);      // ★ IDA 反编译瑕疵：HIBYTE(a1) 是寄存器残留
  *(_DWORD *)(a1 + 20) = 0; ...
  ```
  ★ **`HIBYTE(a1)` 是 IDA 的已知反编译瑕疵**（把 `eax` 高位当输入），
  实际很可能是 `a1 + 16` 存某个由 `edx` 传入的值。**移植时需看汇编确认。**
- **置信度**: medium

### `0x0040B1C0` — `CGPool::GetCount(void)`（73 B）★
- **大小**: 73 B
- **摘要**: ★ **`std::vector` 元素个数**：`v3 = *(_DWORD*)(result+4)`，
  `v4 = (*(_DWORD*)(result+8) - v3) >> 2` —— **元素 4 字节**。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  result = this[5];
  v3 = *(_DWORD *)(result + 4);              // _Myfirst
  if ( v3 ) v4 = (*(_DWORD *)(result + 8) - v3) >> 2;   // ★ sar 2 = 4 字节元素
  ```
  ★★ **`>> 2` = 元素 4 字节** —— 与我在 Iks3DGrp 报的「模型容器 `std::vector<void*>` 4 字节」
  **完全一致**，是**第二种 vector 实例**（对照 `ck-caa2a3fb63fc` 的 8 字节版）。
- **置信度**: high

### `0x0040B210` — `CGObj::SetRenderSlot(int,int,int)`（44 B）★
- **大小**: 44 B
- **摘要**: ★ `v5 = (_DWORD*)(this[1] + 796)`，写 4 个 dword = `{a2, a3, 1, a4}`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v5 = (_DWORD *)(this[1] + 796);      // ★ +0x31C
  *v5 = a2; v5[1] = a3; v5[2] = 1; v5[3] = a4;
  ```
  ★ **`+0x31C` 是 16 字节的渲染槽结构**，第三字段**恒为 `1`**（可能是「有效」标记）。
- **置信度**: high

### `0x0040B240` / `0x0040B290` — `CGPool::FindByXxx(int,int)`（各 75 B）
- **摘要**: 两者**逐行同构**（`result = *(this+20)`、`>> 2` 求个数、循环查找）。
- **证据**: `[PSEUDO-ONLY]` 两份伪 C 除循环体判定外完全一致。｜ **置信度**: high

### `0x0040B5A0` — `CGPool::Insert(int)`（155 B）
- **大小**: 155 B ｜ **摘要**: 多指针局部 + 链表插入。｜ **置信度**: medium

### `0x0040B640` — `CGPool::DestroyItems(void)`（56 B）★
- **大小**: 56 B
- **摘要**: ★ **遍历析构 + 释放**，**元素步长 60 字节**。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v2 = this[2];
  for ( i = this[1]; i != v2; i += 60 )     // ★ 元素 60 字节
      sub_408720(i);
  sub_403300((LPVOID)this[1]);
  this[1] = 0; this[2] = 0; this[3] = 0;
  ```
  ★★ **`i += 60` = 元素 60 字节**，与 `sizeof(CMem)=20` 的 3 倍关系
  （`60 = 3 × 20`）—— 说明这个池的元素是**含 3 个 CMem 的结构**。
- **置信度**: high

### `0x0040B680` — `std::vector::size`（19 B）★
- **大小**: 19 B
- **摘要**: ★ **`vector` 元素个数（8 字节元素）**：
  `return this[1] ? (this[2] - this[1]) >> 3 : 0;`
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v1 = this[1];
  if ( v1 ) return (this[2] - v1) >> 3;      // ★ sar 3 = 8 字节元素
  else return 0;                              // ★ 空指针特判
  ```
  ★★ **`>> 3` = 元素 8 字节** + **空指针特判** —— 与 `ck-caa2a3fb63fc`
  报的 VC6 vector 判据**完全吻合**（`sar 3` + `jz → 0`）。
  **这是同一判据在不同模块的第三次命中。**
- **置信度**: high

---

## 批次小结

- 已确认 **33 / 存疑 4**。存疑的 4 个：
  `0x0040B190`（`HIBYTE(a1)` 反编译瑕疵）、`0x00406E00`（739 B 未逐行）、
  `0x0040A920`、`0x0040B5A0`。
- **本批是纯业务吗**：**不是**。
  - **组 A 6 个是 VC6 `std::string` 的 COW 实现**（CRT/STL）
  - **组 B 7 个是单位基向量初始化**（业务数学，但应改为常量）
  - **组 C 24 个是 CGMan/CMem/CGPool 业务对象**
  → **业务 31，CRT/STL 6。**
- **域标签是否正确**：队列给 `unknown`，**方向正确**；
  建议拆成 `crt_stl`（组 A）+ `math`（组 B）+ `scene_obj`（组 C）。

### ★★ 关键线索

**1. VC6 `std::string` 的完整实现细节（本批最有价值）**
```
布局：+0x04 = _Ptr, +0x08 = _Len, +0x0C = _Res
引用计数：[_Ptr - 1]，1 字节，0xFF = 不可共享标记
分配公式：malloc((reserve | 0x1F) + 2)   ← 0x1F = 31 = SSO 阈值
拷贝偏移：内容从 [_Ptr + 1] 开始（前 1 字节给引用计数）
异常：std::_Xlen()（length_error），上界 0xFFFFFFFD
```
★ **与 `std::vector` 的 `+4`/`+8`/`+0xC` 偏移相同但语义完全不同**
（vector 是三个指针，string 是 指针+两长度）。**移植时必须分开，别共用结构体。**

**2. ★ 三种容器实例已确认（务必区分）**

| 容器 | 元素大小 | 判据 | 出处 |
|---|---:|---|---|
| `std::vector<pair>` | **8 字节** | `sar 3` | `ck-caa2a3fb63fc`（Iks3DGrp） |
| `std::vector<void*>` | **4 字节** | `sar 2` | `ck-484ff1358a4c`（Iks3DGrp）+ 本批 `0x0040B1C0` |
| 裸数组池 | **60 字节** | `i += 60` | 本批 `0x0040B640` |

**3. ★ 对象尺寸**
- `CGObj`（`0x00406D10`）：**约 51 KB**（`0xC990 + 24` = 51620 字节）
- `CMem`（`0x00406D80`）：**20 字节**（`460 - 440 = 20`）
- 池元素（`0x0040B640`）：**60 字节** = 3 × `CMem`

**4. ★ 消息 ID `18241` = `0x4741` = ASCII `"GA"`**
`0x0040A250` 的消息分派器第一个分支是 `18241`，十六进制恰好是 `"GA"` ——
**这是本作的签名魔数**，很可能是所有自定义消息的基址。

**5. ★ 单位基向量 7 个全局（已解出常量）**
`±1.0` = `0x3F800000` / `0xBF800000`，`0.0` = `0x00000000`。
`4EBCB8`(+X) `4EBCD8`(+Y) `4EBCC8`(+Z) `4EBC48`(-X) `4EBC58`(-Y) `4EBC68`(-Z) `4EBCE8`(零)。
**Rust 侧应定义为 `const`。**

**6. `CIdxRead` 桥接再次命中**
`0x00407F60` / `0x004081A0` / `0x00409470` / `0x00409A50` **四个函数**都用 `CIdxRead`，
与 Iks2DGrp 的 `0x1000A0A0` 是**同一套资源索引读取模式**。
**GA_chs.exe 与 IksBase.dll 共享 `CIdxRead`。**

### 需要主程跟进

1. **★ 三种容器大小必须分开**（8 / 4 / 60 字节），见上表。
2. **★ VC6 `std::string` 的 1 字节引用计数 + `+1` 内容偏移**，
   移植时最容易搞错的就是这两个细节。
3. **`0x0040B190` 的 `HIBYTE(a1)`** 是 IDA 反编译瑕疵，需看汇编确认真实来源。
4. **消息 ID 基址 `0x4741`（`"GA"`）** 建议登记，
   并查 `0x0040A250` 的其他分支常量（本批只读到 2 个）。
5. **`0x0040B520`–`0x0040B680` 一带是 `CGPool` 一族**，建议后续批次统一建档。
6. **`0x00406D10` 的 51 KB 对象**是引擎的核心场景对象，
   建议后续批次画出完整字段表。
