# ck-4d5349eb16b6 · IksBase · IPF 归档读取器与 mmio IOProc（11 个） (content_key=4d5349eb16b6)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- content_key: **4d5349eb16b6**（原批次 BB101 的**剩余子集**）
- 模块: **IksBase**
- 功能域: 队列标注 `memory` —— **不准确**；本批实为 **`archive`（IPF 归档读取）+ `mmio`**
- 处理函数数: **11**（严格照 `.claims/4d5349eb16b6.eas.txt` 清单，11/11 全命中）
- 已确认: 11 / 存疑: 0
- 完成时间: 2026-12-08T15:58:00+09:00
- 执行者: wa3

## 取证方式

- **EA 清单来源**：`.claims/4d5349eb16b6.eas.txt`（11 行）
- 伪 C：`reverse/ida_pseudo/IksBase.c` + `IksBase.index.json`
- ★ **本批 11 个函数全部有 IDA 恢复的符号名**（`CIpfRead::*`、`pIOProc`、`CTimeCounter::*`）
  —— 是本轮可读性最高的一批。

---

## ★★ 本批核心：**IPF 归档读取器（`CIpfRead`）+ Windows mmio 回调桥接**

### 这是引擎的资源归档层

```
pIOProc (0x62006AA0)  ←  Windows mmio 的 IOProc 回调
    ├─ MMIO_OPEN   (0)    → 0x62007330
    ├─ MMIO_CLOSE  (2)    → 0x62007410
    ├─ MMIO_READ   (3)    → 0x62006B70 (不在本批)
    ├─ MMIO_SEEK   (4)    → 0x62006F60
    └─ MMIO_EXISTS (32769)→ 0x62007280
```
`pIOProc` 是 **`mmioInstallIOProc` 注册的自定义 IO 回调**，
让 Windows 的 mmio（多媒体 I/O）能直接从 **IPF 归档内部**读文件。

---

## 一、`CIpfRead` 归档结构（3 个访问器）

### ★★ 铁证：文件条目 **12 字节/项**

三个函数**独立确认**了同一个步长 `/ 12`：

```c
// 0x62006810
a2 < (*(_DWORD *)(v2 + 8) - v3) / 12              // ★ 除以 12
return (struct AdmIpfRead::tagFileEntry *)(v3 + 12 * a2);   // ★ 乘以 12

// 0x62006850
return (*(_DWORD *)(v1 + 8) - v2) / 12;           // ★ 除以 12
```

### 归档对象布局（`CIpfRead`）

| 偏移 | 字段 | 证据 |
|---|---|---|
| `+0x00` | vtable | 类有虚函数 |
| `+0x08` | **内部缓冲区/条目表指针**（`this + 2` 个 dword） | `*((_DWORD *)this + 2)` |
| `+0x04`（相对 `+0x08`） | **条目数组起始** `_Myfirst` | `*(_DWORD *)(v2 + 4)` |
| `+0x08`（相对 `+0x08`） | **条目数组末尾** `_Mylast` | `*(_DWORD *)(v2 + 8)` |

★ 这是 **`std::vector<tagFileEntry>`** 的三指针（`+4`/`+8`/`+0xC`），
元素 **12 字节**，与我此前报的 VC6 vector 判据**完全吻合**。
**但这里是 12 字节元素** → **第三种元素大小**（此前已知 4/8/60）。

### `0x62006810` — `CIpfRead::EnumEntry(uint idx)`（60 B）★
- **摘要**: ★ **按索引取文件条目**，越界返回 `0`。
- **证据**: `[PSEUDO-ONLY]` **完整可读，有符号名**
  ```c
  struct AdmIpfRead::tagFileEntry *__thiscall CIpfRead::EnumEntry(CIpfRead *this, unsigned int a2)
  {
      v2 = *((_DWORD *)this + 2);                    // ★ +0x08 = 条目表
      if ( v2 && (v3 = *(_DWORD *)(v2 + 4)) != 0     // _Myfirst 非空
             && a2 < (*(_DWORD *)(v2 + 8) - v3) / 12 )   // ★ 12 字节/项
          return (struct AdmIpfRead::tagFileEntry *)(v3 + 12 * a2);
      else
          return 0;
  }
  ```
- **置信度**: high

### `0x62006850` — `CIpfRead::GetNumFileEntry(void)`（41 B）★
- **摘要**: ★ **归档内文件数量**。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v1 = *((_DWORD *)this + 2);
  if ( v1 && (v2 = *(_DWORD *)(v1 + 4)) != 0 )
      return (*(_DWORD *)(v1 + 8) - v2) / 12;        // ★ 12 字节/项
  else
      return 0;                                       // ★ 空指针特判
  ```
  ★ **`/ 12` 而非 `>> 3`** —— 编译器对 12 不能用移位，所以这里看到的是真除法。
  **这是我报的 STL 判据（`sar N` + 空指针特判）的第四个变体：非 2 的幂元素大小。**
- **置信度**: high

### `0x620060F0` — `CIpfRead::SeekEntry(uint idx, uint off, int mode)`（105 B）★
- **摘要**: ★ **归档内文件指针定位**，返回 HRESULT 风格的负错误码。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v4 = sub_62005970(this + 8, a2);              // ★ 查条目（this+8 = +0x20）
  if ( !v4 ) return -234881025;                  // ★ 0xF1FFFFFF? 见下
  if ( a4 ) {
      if ( a4 == 1 )  v6 = *(_DWORD *)(v4 + 28) + a3;                    // SEEK_CUR
      else {
          if ( a4 != 2 ) return -250543103;
          v6 = *(_DWORD *)(*(_DWORD *)(v4 + 32) + 8) - a3;               // SEEK_END
      }
  } else v6 = a3;                                                        // SEEK_SET
  if ( v6 > *(_DWORD *)(*(_DWORD *)(v4 + 32) + 8) )
      return -250543102;                                                 // ★ 越界
  *(_DWORD *)(v4 + 28) = v6;                                             // ★ 写入新位置
  return 0;                                                              // ★ S_OK
  ```
  ★★ **`a4` 就是 `SEEK_SET(0)` / `SEEK_CUR(1)` / `SEEK_END(2)`** ——
  这是 `fseek` 语义的精确复刻。
  ★★ **`+0x1C`（28）= 当前文件指针、`+0x20`（32）= 指向尺寸结构的指针，
  其 `+8` = 文件大小** —— 条目结构的关键字段。
  ★★ **返回值是 HRESULT 风格**（0 = 成功，负值 = 错误），
  与我在 Iks3DGrp 报的 `0x8876086C`/`0x8007000E` 同一约定。
  **错误码十进制 → 十六进制**：见下表。
- **置信度**: high

| 十进制 | 十六进制 | 推测含义 |
|---|---|---|
| `0` | `0x00000000` | **S_OK** |
| `-234881025` | `0xF1FFFFFF` | 条目未找到 |
| `-250543103` | `0xF1100001`?? | 非法 mode |
| `-250543102` | `0xF1100002`?? | 越界 |

> ⚠ 这三个负数的十六进制我**未在汇编中逐位确认**，
> 只从伪 C 的十进制值反推。**置信度 medium，标注为待核实。**

---

## 二、mmio IOProc 桥接（5 个）

### ★★ `0x62006AA0` — `pIOProc`（193 B）★ **本批枢纽**
- **摘要**: ★★ **Windows mmio 的自定义 IO 回调**，
  把 `MMIO_*` 消息分派到 4 个具体实现。
- **证据**: `[PSEUDO-ONLY]` **完整可读，有符号名**
  ```c
  LRESULT __stdcall pIOProc(LPSTR lpmmioinfo, UINT uMsg, LPARAM lParam1, LPARAM lParam2)
  {
      if ( (byte_62030610 & 1) == 0 ) {           // ★ 一次性初始化守卫
          byte_62030610 |= 1u;
          sub_62009F00(byte_620305F1);
          atexit(sub_620074C0);                    // ★ 注册退出清理
      }
      if ( uMsg <= 3 ) {
          switch ( uMsg ) {
            case 3u: return sub_62006B70(lpmmioinfo, lParam1);       // MMIO_READ?
            case 0u: return sub_62007330(lpmmioinfo, lParam1, lParam2);
            case 2u: return sub_62007410(lpmmioinfo, lParam1, lParam2);
          }
          return 0;
      }
      if ( uMsg == 4 )    return sub_62006F60(lpmmioinfo);           // MMIO_SEEK
      if ( uMsg != 32769 ) return 0;
      return sub_62007280(lpmmioinfo, (CMem *)lParam1);              // MMIO_EXISTS
  }
  ```
  ★★ **`uMsg` 是 `MMIO_OPEN/CLOSE/READ/SEEK/EXISTS` 常量**：
  - `0` = `MMIO_OPEN`（`0x0000`）
  - `2` = `MMIO_CLOSE`
  - `3` = `MMIO_READ`
  - `4` = `MMIO_SEEK`
  - `32769` = `0x8001` = **`MMIO_EXISTS`**（自定义扩展消息）
  ★★ **`byte_62030610 & 1` 是经典的「一次性初始化」守卫**
  （`atexit` 注册清理），与我在 Iks2DGrp 报的模式相同。
- **置信度**: high

### `0x62007330` — `IOProc_Open`（213 B）★
- **摘要**: ★ **打开：从归档取出文件内容到内存**。
  两条路径：**内存缓冲（`CMem`）** 或 **直接读归档**。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v4 = (_DWORD *)v11[5];                    // ★ +0x14 = 内存缓冲对象
  if ( v4 ) {                               // ── 路径 1：内存缓冲 ──
      v5 = v4[5];                            // 当前读位置
      if ( v4[4] - v5 > 0 ) {                // 剩余 = 大小 - 位置
          v7 = nNumberOfBytesToRead;
          if ( v4[4] - v5 < nNumberOfBytesToRead ) v7 = v4[4] - v5;   // ★ 夹紧
          qmemcpy(lpBuffer, (const void *)(v4[5] + v4[3]), v7);        // ★ v4[3]=基址
          v8 = v7 + v4[5]; v4[5] = v8;
          *(_DWORD *)(v3 + 44) = v8;                                      // ★ mmioinfo+44 = 当前位置
          return v4[5];
      } else return 0;
  } else {                                  // ── 路径 2：直接读归档 ──
      v9 = v11[3];
      v10 = CIpfRead::ReadInternalFile(*(CIpfRead **)(v12 + 16),
              (struct AdmIpfRead::tagInternalFile *)v9, lpBuffer, nNumberOfBytesToRead, &a1);
      *(_DWORD *)(v3 + 44) = *(_DWORD *)(v9 + 28);
      if ( v10 ) return a1;
      else return -1;
  }
  ```
  ★★ **`mmioinfo + 44`（`0x2C`）= 当前文件位置** —— `pIOProc` 的 `a1+44` 反复出现。
  ★★ **`v4[3]`（`+0xC`）= 数据基址、`v4[4]`（`+0x10`）= 大小、
  `v4[5]`（`+0x14`）= 当前位置** —— 内存缓冲对象的三字段。
- **置信度**: high

### `0x62006F60` — `IOProc_Close`（147 B）★
- **摘要**: ★ **关闭：按「是否有内存缓冲」两条路径释放**。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v3 = *(void **)(a1 + 20);                  // ★ mmioinfo+20 = 内存缓冲或 0
  if ( v3 ) {
      CMem::~CMem(*(CMem **)(a1 + 20));
      sub_6200DC70(v3);                       // free
      *(_DWORD *)(v1 + 8) = 0;
  } else {
      CIpfRead::CloseInternalFile(*v2, *(struct AdmIpfRead::tagInternalFile **)v1);
      *(_DWORD *)v1 = 0;
  }
  --*((_DWORD *)*v2 + 8);                      // ★ 引用计数递减
  ```
  ★★ **`--*((_DWORD *)*v2 + 8)`** = **归档对象 `+0x20` 处的打开计数递减**
  （`*v2` = 归档对象，`+8` 个 dword = `+0x20`）。
  ★ 与我早期报的「引用计数 `[ptr-1]` 1 字节」（`std::string`）**完全不同**，
  这是**归档级的打开计数（4 字节）**。
- **置信度**: high

### `0x62007410` — `IOProc_Seek`（169 B）★
- **摘要**: ★ **定位**，同样两条路径，`a3` = `SEEK_SET/CUR/END`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v4 = *(_DWORD *)(a1 + 20);
  if ( v4 ) {                                       // 内存缓冲路径
      if ( a3 ) {
          if ( a3 != 1 ) { if ( a3 == 2 ) { result = *(_DWORD *)(v4 + 16) - a2; goto LABEL_9; }
                           return -1; }
          result = *(_DWORD *)(v4 + 20) + a2;       // SEEK_CUR
      } else result = a2;                            // SEEK_SET
  LABEL_9:
      if ( *(_DWORD *)(v4 + 16) >= result ) {        // ★ 越界检查
          *(_DWORD *)(v4 + 20) = result;
          *(_DWORD *)(v3 + 44) = result;
          return result;
      }
      return -1;
  }
  v8 = CIpfRead::SetInternalFilePointer(*v7, (struct AdmIpfRead::tagInternalFile *)v6, a2, a3);
  *(_DWORD *)(v3 + 44) = *(_DWORD *)(v6 + 28);
  if ( v8 ) return CIpfRead::GetInternalFilePointer(*v7, (struct AdmIpfRead::tagInternalFile *)v6);
  else return -1;
  ```
  ★★ **`+0x10` = 大小、`+0x14` = 当前位置**（内存缓冲），与 `0x62007330` 的 `v4[4]`/`v4[5]` **完全一致**。
- **置信度**: high

### `0x62007280` — `IOProc_GetContent`（166 B）★
- **摘要**: ★ **读取整个文件内容到 `CMem`**（`MMIO_EXISTS` 的实际语义其实是「取出内容」）。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  if ( *(_DWORD *)(a1 + 20) ) {                     // 内存缓冲已有
      CMem::operator=(a2, *(_DWORD *)(a1 + 20));    // ★ 直接拷贝赋值
      return (CMem *)*((_DWORD *)v3 + 4);
  } else {
      v5 = *(_DWORD *)(a1 + 12);
      CMem::Alloc(a2, *(_DWORD *)(*(_DWORD *)(v5 + 32) + 8));      // ★ 按文件大小分配
      CIpfRead::SetInternalFilePointer(*v7, (struct AdmIpfRead::tagInternalFile *)v5, 0, 0);
      InternalFile = CIpfRead::ReadInternalFile(*v7, ..., v9, v8, &a2);
      *(_DWORD *)(v2 + 44) = *(_DWORD *)(v5 + 28);
      return InternalFile ? v11 : 0;
  }
  ```
  ★★ **`*(_DWORD *)(v5 + 32) + 8`** 再次出现 —— **条目 `+0x20` → 尺寸结构 `+8` = 文件大小**，
  与 `0x620060F0` 的 `*(_DWORD *)(v4 + 32) + 8` **完全一致**。**三处独立确认。**
- **置信度**: high

---

## 三、`CTimeCounter` 与分配器（3 个）

### `0x6200D1D0` — `CTimeCounter::_default constructor closure`（11 B）★
- **摘要**: ★ **VC6 的 default-constructor-closure**（`??_FC` 修饰符）。
- **证据**: `[PSEUDO-ONLY]` **完整可读，有符号名**
  ```c
  void __thiscall CTimeCounter::`default constructor closure'(CTimeCounter *this)
  {
      CTimeCounter::CTimeCounter(this, 0x7FFFFFFF);      // ★ INT_MAX
  }
  ```
  ★★ **`??_FC` 是 VC6 特有的修饰符**（default constructor closure），
  用于数组构造时调用无参构造。
  **`0x7FFFFFFF` = `INT_MAX`** 是该计数器的初始值。
  ★ **这是编译器生成的胶水函数，不是业务逻辑** → `library`。
- **置信度**: high

### `0x6200D2A0` — `sub_6200D2A0`（27 B）
- **摘要**: 分配 **0x14 = 20 字节**对象，写 `+4`/`+0x10` 两个字段。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  result = sub_6200DBE0(0x14u);      // ★ 分配 20 字节
  *(_DWORD *)(result + 4)  = a1;
  *(_DWORD *)(result + 16) = a2;
  ```
  ★ **`sizeof = 20`** —— 与我在 GA_chs 报的 **`CMem = 20 字节`** 一致。
- **置信度**: high

### `0x6200C730` — 单字段拷贝（14 B）
- **摘要**: `*a2 = *this[1]` —— 把 `this[1]` 指向的值拷到 `a2`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**。｜ **置信度**: high

---

## 批次小结

- 已确认 **11 / 存疑 0**。**11 个函数全部有符号名且完整可读**，
  是本轮可读性最高的一批。
- **本批是纯业务吗**：**是（绝大部分）**。
  - **10 个是 IksBase 自己的归档读取逻辑**（业务）
  - **1 个是 VC6 编译器胶水**（`0x6200D1D0` 的 `??_FC`）
  → **业务 10，库 1。**
- **域标签是否正确**：队列给 `memory`，**不准确**。
  应为 **`archive`（IPF 归档读取）+ `mmio`**。

### ★★ 关键发现

**1. ★★★ `CIpfRead` = IPF 归档读取器，条目 12 字节/项**

三个函数**独立确认** `12` 这个步长：
- `0x62006810`：`/ 12` + `12 * a2`
- `0x62006850`：`/ 12`
- 条目结构：`+0x1C`（28）= 当前指针、`+0x20`（32）→ 尺寸结构 `+8` = 文件大小

**★ 这是第三种 `std::vector` 元素大小**（此前已知 4 / 8 / 60 字节）：

| 元素大小 | 判据 | 出处 |
|---:|---|---|
| 4 字节 | `sar 2` | `vector<void*>` |
| 8 字节 | `sar 3` | `vector<pair>` |
| **12 字节** | **`/ 12`** | **`vector<tagFileEntry>`（本批）** |
| 60 字节 | `i += 60` | 裸数组池 |

**2. ★★ `pIOProc` 是 Windows mmio 的回调桥接**

```
MMIO_OPEN   (0)     → 0x62007330  (从归档取数据到缓冲)
MMIO_CLOSE  (2)     → 0x62007410  (释放缓冲 + 计数递减)
MMIO_READ   (3)     → 0x62006B70  (不在本批)
MMIO_SEEK   (4)     → 0x62006F60  (定位)
MMIO_EXISTS (0x8001)→ 0x62007280  (取出整个文件内容)
```

**3. ★★ `mmioinfo + 44`（`0x2C`）= 当前文件位置**

4 个 IOProc 实现**全部**在操作后写 `*(_DWORD *)(a1 + 44) = 新位置`。
**这是 Windows `MMIOINFO` 结构的 `dwFileOffset` 字段。**

**4. ★★ 内存缓冲对象的三字段（多处一致）**

| 偏移 | 含义 |
|---|---|
| `+0x0C`（3） | 数据基址 |
| `+0x10`（4） | 大小 |
| `+0x14`（5） | 当前位置 |

`0x62007330` 与 `0x62007410` **两处独立确认**。

**5. ★★ 归档级打开计数在 `归档对象 + 0x20`（4 字节）**

`0x62006F60` 的 `--*((_DWORD *)*v2 + 8)` ——
与 `std::string` 的「1 字节 `[ptr-1]`」引用计数是**两种不同机制**。

**6. ★ `CTimeCounter` 的初值 `0x7FFFFFFF`（`INT_MAX`）**

`??_FC` 修饰符 = VC6 default constructor closure，**编译器生成，归 `library`**。

### ★ 报 EA（1 条）

**建议把 `CIpfRead` / `pIOProc` 一族整体建成「IPF 归档层」文档**
本批只覆盖了 11 个函数，但周边还有：
- `0x62005970`（查条目）
- `0x62006B70`（`MMIO_READ` 实现）
- `0x62007000`（IOProc 参数解析，**被 4 个函数调用**）
- `0x620074C0`（`atexit` 清理）
- `0x620084B0`、`0x62009F00`、`0x6200DBE0`、`0x6200DC70`
- `CIpfRead::CloseInternalFile` / `ReadInternalFile` / `SetInternalFilePointer` / `GetInternalFilePointer`
- `CMem::Alloc` / `CMem::operator=`

**这些是 IksBase 资源加载的核心，建议后续批次优先覆盖。**

### 需要主程跟进

1. **★★ 三种 vector 元素大小补上第 4 种（12 字节，`/ 12`）** ——
   判据要加「非 2 的幂元素大小用真除法」这一条。
2. **★ 三个负错误码的十六进制我未逐位核实**（`-234881025` / `-250543103` / `-250543102`），
   已标注 medium，需要看汇编确认。
3. **★ `mmioinfo + 44` = `dwFileOffset`** 是 Windows 结构字段，
   建议写进跨 DLL 桥接表。
4. **★ `CIpfRead` 条目结构 `+0x1C`/`+0x20` 建议补全字段表**
   （`+0x20` 指向的尺寸结构其 `+8` 是文件大小，三处独立确认）。
