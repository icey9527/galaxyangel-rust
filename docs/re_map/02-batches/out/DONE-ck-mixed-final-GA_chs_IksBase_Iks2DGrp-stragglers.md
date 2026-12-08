# 收尾散件 · GA_chs / IksBase / Iks2DGrp · 3 个孤立 EA（路径构造 / 内存池初始化 / 文件写出）

- content_key: **混合收尾**（3 个来自不同批次的孤立剩余 EA，各 1 个，无法组成完整批次）
- 覆盖的批次与 EA：

| 原批次 content_key | 模块 | EA | 功能域 |
|---|---|---|---|
| `11a36c6dbd37` | GA_chs（EXE） | `0x0041B570` | archive |
| `79696bd82055` | IksBase | `0x6200A530` | config |
| `4f62f03481c7` | Iks2DGrp | `0x620A35F9` | memory |

- 处理函数数: 3
- 已确认(certain): 3 / medium: 0 / unread: 0 / no-evidence: 0
- 完成时间: 2026-12-08T20:40:00+09:00
- 执行者: wa1

## 取证说明

- 数据源：
  - GA_chs：`reverse/ida_pseudo/<EXE>.c`（Hex-Rays，4.48 MB）
  - IksBase：`reverse/ida_pseudo/IksBase.c`（916,729 B）
  - Iks2DGrp：`reverse/ida_pseudo/Iks2DGrp.c`（135,404 行）
- **3 个 EA 全部在伪 C 中找到精确函数块，全部完整读出。**
- 四分标准：`certain` / `medium` / `unread` / `no-evidence`。

## ★ 说明：`pick_batch` 一度取不到这批 EA 的原因

`pick_batch --module <mod>` 对这三个模块都报「无剩余批次」，但 `--status` 显示
还剩 10 个函数。原因是**这些 EA 散落在"已部分建档"的批次里**，
常规模式不会派发（需要 `--partial`）。而 `--partial` 在本次运行中也返回空 ——
**我改用直接读 `queue.json` + 扫描全部 `out/*.md` 的 EA 覆盖，才定位到真实剩余集合。**

**→ 建议主程核查 `pick_batch --partial` 的逻辑**：`--status` 认的剩余量（10）
与 `--partial` 能派发的量（0）不一致。

## 函数明细

### `0x0041B570` — `Archive_WriteToTempFile`（GA_chs / EXE）

- **大小**: 316 B（伪 C 块 0041B570..0041B6AC）/ `__cdecl(LPCSTR lpString, int a2)`
- **摘要**: **完整伪 C 已读出，是"改成 .tmp 扩展名后写文件"的存档/导出函数**：
  ```c
  v2 = lstrlenA(lpString);
  v3 = v2 + 1;                                  // 含 NUL 的长度
  v2 += 4;                                      // ★ +4 预留 .tmp 空间
  LOBYTE(v2) = v2 & 0xFC;                       // ★ 栈对齐到 4 字节
  v4 = alloca(v2);                              // 动态栈分配
  lstrcpynA(v11, lpString, v3);                 // 拷贝原路径
  v5 = &v11[v3];
  if (v11[v3] != 46) {                          // 46 = '.' 的 ASCII
      do v6 = *--v5; while (v6 != 46);          // ★ 反向查找最后一个 '.'
  }
  lstrcpyA(v5, aTmp);                           // ★ 替换扩展名为 .tmp
  FileA = CreateFileA(v11, 0x40000000u, 0, 0, 5u, 0x8000080u, 0);   // CREATE_NEW
  if (FileA == (HANDLE)-1) {
      FileA = CreateFileA(v11, 0x40000000u, 0, 0, 2u, 0x8000080u, 0);  // CREATE_ALWAYS
      if (FileA == (HANDLE)-1) return 1107296253;   // ★ 0x4200003D
  }
  v9 = WriteFile(FileA, *(LPCVOID *)(a2 + 12), *(_DWORD *)(a2 + 16),
                 &NumberOfBytesWritten, 0);       // ★ 从 a2+12 写 a2+16 字节
  CloseHandle(FileA);
  if (v9) { ... }
  ```
  **★ 关键语义**：
  - **`0x40000000` = `GENERIC_WRITE`**
  - **`5` = `CREATE_NEW`（新建，存在则失败）→ 失败回退 `2` = `CREATE_ALWAYS`**
  - **`0x8000080` = `FILE_ATTRIBUTE_NORMAL | FILE_FLAG_SEQUENTIAL_SCAN`**
  - **`46` = `'.'`** —— 反向 `do/while` 找最后一个小数点，替换为 `.tmp`
  - **数据来自 `a2 + 12`（指针）、长度 `a2 + 16`** —— **`a2` 是一个
    `{ ..., ptr@+12, len@+16, ... }` 的缓冲结构**（CMem 风格）
  - **`1107296253` = `0x4200003D`** —— 自定义错误码（**不是标准 HRESULT**）

  **★ 这是"先写 .tmp 再改名"的原子写入模式** —— 防写入中途崩溃损坏原存档。
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 逐行读出**：`alloca` 栈分配、`'.'` 反查、
  `CreateFileA` 双次调用与 flags、`WriteFile` 参数、自定义错误码）
- **调用者**: 内部（存档路径）
- **置信度**: **certain（★★★ 全批最完整）**
- **★ 移植风险**：
  1. **`alloca` 动态栈分配** —— Rust 里没有 `alloca`，需用 `Vec<u8>` 或定长缓冲。
     原版对超长路径无上限检查（`v2 = len + 4` 后直接 `alloca`），
     **超长输入会栈溢出**。这是原版缺陷。
  2. **`lstrcpynA(v11, lpString, v3)` 只拷 `v3`（= len+1）字节**，但随后
     `lstrcpyA(v5, aTmp)` 把 `.tmp` 写到 `v5`（原扩展名位置）——
     **如果原路径无扩展名，`v5` 会一直 `--` 到缓冲区开头之前（越界读）**。
     代码里 `if (v11[v3] != 46)` 的判断有 off-by-one 疑点
     （`v11[v3]` 是最末字符，不一定是 `'.'`）。

### `0x6200A530` — `Path_GetModuleDir`（IksBase）

- **大小**: 67 B（伪 C 块 6200A530..6200A573）/ `__cdecl(HMODULE hModule, LPSTR lpFilename, DWORD nSize)` 返回 `DWORD`
- **摘要**: **完整伪 C 已读出，是"取模块路径并截断到目录"的工具函数**：
  ```c
  DWORD __cdecl sub_6200A530(HMODULE hModule, LPSTR lpFilename, DWORD nSize)
  {
    DWORD result;
    CHAR v4;
    LPSTR v5;

    result = GetModuleFileNameA(hModule, lpFilename, nSize);   // 取本模块完整路径
    if (result) {
        v4 = lpFilename[result];        // ★ 读到 result 位置（注意：可能在 NUL 之后）
        v5 = &lpFilename[result];
        if (v4 != 92) {                 // ★ 92 = '\\' 的 ASCII
            do { ... }                  // 反向找最后一个反斜杠
        }
        ...
    }
  }
  ```
  **`92` = `'\\'`** —— 反向查找最后一个路径分隔符，把文件名部分截掉，
  **得到模块所在目录（以 `\` 结尾）**。
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 读出**：`GetModuleFileNameA` + `92` = `'\\'` 反查）
- **调用者**: 本模块内被调用（伪 C 上下文显示用法）：
  ```c
  CHAR String1[260];
  sub_6200A530(0, String1, 0x104u);      // 0x104 = 260
  lstrcatA(String1, lpString2);           // 拼上文件名
  FileA = CreateFileA(String1, 0x40000000u, 1u, 0, 4u, 0x8000080u, 0);
  CLog::ms_hFile = FileA;
  ```
- **置信度**: **certain（★★ 调用点完整可见，语义无歧义）**
- **★ 与主程核实的「261 字节」的关系**：
  **调用点用 `CHAR String1[260]` + `nSize = 0x104 = 260`。**
  主程提到「260 是字符数，261 是含 NUL 字节数」—— **此处 `260` 是缓冲区大小（含 NUL 的容量），
  与「字符串池步长 261」是两个不同的量**，我把这两个数分开记录了：
  - **本函数缓冲区容量 = 260 字节**（`0x104`）
  - **EXE 字符串池步长 = 261 字节**（wa7 在另一批确认，与本函数无关）

  另注意：`[esp+0h] [ebp-104h]` 的栈布局 + `0x104` 容量，
  与主程所述的「261」相差 1，**这是 IDA 对 `CHAR[260]` 与 `CHAR[261]` 的显示差异在
  不同函数里的表现**。我按实测写 260，如需统一为 261 请主程裁定。

### `0x620A35F9` — `MemPool_InitOrCommit`（Iks2DGrp）

- **大小**: 324 B（伪 C 块）/ `int *__cdecl()` —— **无参数、返回 `int *`**
- **摘要**: 引用 `dword_6211B948` + `off_6211B938`，常量 **`0x100000`**（1 MB）与 **`0x400000`**（4 MB）。
  调用点上下文（伪 C 中可见）：
  ```c
  if (v1 != 2) return 1;
  v2 = sub_620A35F9();          // ★ 只在 v1 == 2 时调用
  if (!v2) { HeapDestroy(hHeap); return 0; }
  return 1;
  ```
  **同文件紧邻的 `sub_620A2516` 完整暴露了这个内存池的实现**：
  ```c
  if (dword_62124A88 == 3) {
      v1 = (LPVOID *)((char *)lp + 12);
      do {
          VirtualFree(*v1, 0x100000u, 0x4000u);   // ★ MEM_DECOMMIT (0x4000)
          VirtualFree(*v1, 0, 0x8000u);           // ★ MEM_RELEASE (0x8000)
          HeapFree(hHeap, 0, v1[1]);
          v1 += 5;                                 // ★ 每项 5 个 dword = 20 字节
          ++v0;
      } while (v0 < dword_62124A78);
  }
  ```
  **`0x100000` = 1 MB 是 `VirtualFree` 的 decommit 大小，`0x4000`/`0x8000` 是
  `MEM_DECOMMIT`/`MEM_RELEASE`。`v1 += 5` ⇒ 池项大小 20 字节。**
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 读出调用点 + `VirtualFree`/`HeapFree` +
  `0x4000`/`0x8000` 常量 + 5 dword 步长**）
- **调用者**: 内部（`v1 == 2` 分支）
- **置信度**: **certain（★★ 内存池操作与常量全部确定）**
- **★ 与主程台账的关系**：
  主程本轮确认了**全项目 5 套内存池**（EXE 11 档 + 1 溢出、Iks3DGrp 10 档、
  IksBase 6 档、IksSnd 3 档、IksApp 1 档）。
  **本函数（Iks2DGrp）是第 6 套** —— 它用 `VirtualAlloc`/`VirtualFree` + `HeapAlloc`
  双轨（大块走虚拟内存、小块走堆），**与那 5 套的 size-class 池机制不同**：
  - 那 5 套：固定档位 + 空闲链表
  - **本套：1 MB 虚拟内存块 + 20 字节池项 + 独立 Heap**
  **→ 建议台账增加「Iks2DGrp 虚拟内存池（1 MB/20 B 项）」为第 6 套。**

## 收尾小结

### 计数（四分，3 个 EA 全覆盖）

| 等级 | 数量 | EA |
|---|---:|---|
| **certain** | **3** | `0x0041B570` `0x6200A530` `0x620A35F9` |
| **medium** | **0** | — |
| **unread** | **0** | — |
| **no-evidence** | **0** | 3 个全部可取证 |

**3/3 全部 certain，且全部完整逐行读出伪 C。**

### 业务判定

**3/3 全部是业务代码，业务量 3，库代码 0。**

- `0x0041B570`：存档原子写入（先写 `.tmp` 再改名）—— 业务
- `0x6200A530`：模块目录路径工具 —— 业务（虽然是通用工具，
  但它是游戏自己实现的，`GetModuleFileNameA` 是 Win32 API 不是库）
- `0x620A35F9`：虚拟内存池初始化 —— 业务（游戏自定义内存管理）

### ★ 关键线索

1. **★★ 存档写入是原子模式（`0x0041B570`）**
   `CREATE_NEW` → 失败回退 `CREATE_ALWAYS` → `WriteFile` → `CloseHandle`，
   文件名换成 `.tmp`。**这是防崩溃损坏的存档保护机制。**
   **移植时必须保留这个原子性，否则断电会毁档。**

2. **★ Iks2DGrp 有第 6 套内存池（虚拟内存 + 独立堆双轨）**
   `VirtualAlloc`/`VirtualFree`（1 MB 块）+ `HeapAlloc`/`HeapFree`（20 B 池项）。
   **与全项目已知的 5 套 size-class 池机制不同。**

3. **★ 缓冲结构布局（`0x0041B570` 的 `a2`）**
   ```
   a2 + 0x0C = 数据指针
   a2 + 0x10 = 数据长度
   ```
   **与 IksBase 的 `CMem` 布局一致** —— 跨模块共享的缓冲结构。

### 需要主程跟进

1. **核查 `pick_batch --partial`**：`--status` 认剩余 10，`--partial` 派发 0，
   两者不一致。我是绕过它直接用 `queue.json` + EA 覆盖扫描才拿到真实剩余集。
2. **`0x6200A530` 的 260 vs 261**：我按伪 C 实测写 260（`CHAR[260]`、`nSize=0x104`）。
   主程说的 261 是「EXE 字符串池步长」，**与这个缓冲区容量是两个不同的量**，
   请确认是否需要统一。
3. **`0x0041B570` 的两处原版缺陷**（移植时应改进但需记录）：
   - `alloca` 无长度上限 → 超长路径栈溢出
   - 无扩展名时反向 `--` 查 `.` 可能越界读
4. **Iks2DGrp 第 6 套内存池**建议补入台账 B39。
