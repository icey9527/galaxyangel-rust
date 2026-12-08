# 批次 779a767b1e8d · Iks3DGrp · 3D 资源对象引用计数 / CMem 加载 / 链表节点回收 (content_key=779a767b1e8d)

- 批次 ID: B037（会漂移，仅记录，不作文件名）
- content_key: 779a767b1e8d
- 模块: Iks3DGrp（**imagebase = `0x10000000`**，**无伪 C，仅 asm**）
- 功能域: battle_3d
- 处理函数数: 8（pick_batch 已跳过 32：已建档 31 + thunk 1）
- 已确认(certain): 7 / medium: 1 / unread: 0 / no-evidence: 0
- 完成时间: 2026-12-08T17:00:00+09:00
- 执行者: wa1

## 取证说明

- **Iks3DGrp 无伪 C，全部证据来自汇编** `reverse/ida_asm/Iks3DGrp.dll.asm`，逐条读 `proc near` 块。
- **本批 8 个 EA 全部可见**（可见性过滤生效，无 `no-evidence` 项）。
- 四分标准：`certain`（逐指令核过且语义无歧义）/ `medium`（调用图或结构确定，主体未逐行）/
  `unread`（完全没读）/ `no-evidence`（asm 里不存在）。

## ★ 本批性质：**跨 DLL 资源加载 + COM 引用计数 + 侵入式链表回收**

8 个函数分成三组，每组的证据都很硬：

| 组 | EA | 涉及的外部符号 |
|---|---|---|
| **A. 跨 DLL 资源加载** | `0x10019490` `0x100193D0` | **`??0CMem@@QAE@XZ`**、**`?LoadToCMem@@YAKPBDPAVCMem@@@Z`**（**IksBase.dll 导入**） |
| **B. COM/引用计数释放** | `0x100193F0` `0x10019460` | `call dword ptr [ecx+8]`（COM `Release` 槽）+ SEH |
| **C. 链表节点回收** | `0x10019380` `0x1001BFB0` `0x1001C210` | `sub_100014D0`（释放）、`off_10068400`（vtable）、`lstrcpyA` |

### ★ 关键：本批确认了 Iks3DGrp → IksBase 的跨 DLL 依赖

`0x10019490` 里有两条**具名导入调用**：

```asm
call ds:??0CMem@@QAE@XZ              ; CMem::CMem(void)          ← IksBase.dll
call ds:?LoadToCMem@@YAKPBDPAVCMem@@@Z  ; LoadToCMem(char const*, CMem *) ← IksBase.dll
```

**这两个符号我在 Iks2DGrp 批次里已经归档过**（`CMem` 构造/析构/赋值、
`LoadToCMem` 是 IksBase 的 IAT 导入桩）。
**现在证明 Iks3DGrp 也用同一套 IksBase 资源加载设施** —— 两个模块共享同一套
"文件 → CMem 内存资源"的加载路径。**这是移植时可以直接复用的一块。**

## 函数明细

### `0x10019380` — `IntrusiveList_EraseRange`
- **大小**: 41 行 / `retn 0Ch`（3 参数）
- **摘要**: **侵入式双向链表的区间删除**（本批语义最完整的算法）。完整逻辑：
  ```asm
  ebx = arg_8 (结束节点);  esi = arg_4 (开始节点);  edi = ecx(this)
  cmp esi, ebx ; jz → 区间空则跳过
  loop:
    eax = esi              ; 保存当前节点
    esi = [esi]            ; esi = next（第一个 dword 是 next 指针）
    push eax
    ecx = [eax+4]          ; ecx = prev
    edx = [eax]            ; edx = next
    [ecx] = edx            ; prev->next = next      ← 从链表摘除
    ecx = [eax]            ; ecx = next
    edx = [eax+4]          ; edx = prev
    [ecx+4] = edx          ; next->prev = prev      ← 双向摘除完成
    call sub_100014D0      ; 释放节点
    cmp esi, ebx ; 循环直到到达结束节点
  ```
  **节点布局明确：`[0]` = next，`[4]` = prev**（标准 `std::list` 节点布局）。
- **证据**: `[ASM-VERIFIED]`（双向摘除的 4 条 `mov` 逐条读出 + `sub_100014D0` 释放 +
  `[0]`/`[4]` 偏移确认）
- **调用者**: `sub_1000D630+6A`（asm `CODE XREF` 明确）
- **置信度**: **certain（★★★ 全批最可靠，链表操作完全解出）**
- **★ 移植要点**：这是标准侵入式双向链表 `erase(begin, end)`。
  Rust 里对应 `LinkedList` 或手写双向链表；**注意 `[0]`=next、`[4]`=prev 的顺序**。

### `0x100193D0` — `ResourceObj_Ctor`
- **大小**: 16 行 / `retn 4`（1 参数）
- **摘要**: **资源对象构造**：
  ```asm
  [esi] = arg_0        ; 存第一个参数（源对象/ID）
  [esi+4] = 0          ; 清 +4
  [esi+8] = 0          ; 清 +8
  call ds:??0CMem@@QAE@XZ   ; ★ 构造内嵌 CMem（在 +0x28 处）
  ```
  **`CMem` 子对象位于 `+0x28`**（`lea ecx, [esi+28h]` 后调构造）。
- **证据**: `[ASM-VERIFIED]`（`??0CMem@@QAE@XZ` 具名导入 + `lea [esi+28h]` +
  `+4`/`+8` 清零，逐条读出）
- **调用者**: 内部
- **置信度**: **certain（★★ 构造 + CMem 子对象偏移都确定）**
- **★ 这条对结构定义很有用：资源对象 = `{ void* src; int f4; int f8; ... ; CMem mem@+0x28 }`**

### `0x100193F0` — `ResourceObj_Dtor`
- **大小**: 41 行 / `retn 0`，**含 SEH**
- **摘要**: **析构**，带 SEH 框架（`__unwind { // SEH_100193F0 }` +
  `FUNCTION CHUNK AT 100661B0`）：
  ```asm
  eax = [esi+4]        ; 取 +4 处的对象
  if (eax) {
      ecx = [eax]      ; 取 vtable
      call dword ptr [ecx+8]   ; ★ COM Release（vtable 槽 +8 = 第 3 槽）
      [esi+4] = 0      ; 置空
  }
  ```
  **`call [vtable+8]` = `IUnknown::Release`**（`+0`=QI, `+4`=AddRef, `+8`=Release）。
- **证据**: `[ASM-VERIFIED]`（SEH unwind 宏 + `call dword ptr [ecx+8]` +
  `[esi+4]` 取对象再置空）
- **调用者**: `sub_10019BA0+BE`（asm `CODE XREF`）
- **置信度**: **certain（★★ COM Release 槽位 + SEH 结构都确定）**

### `0x10019460` — `ResourceObj_ReleaseRef`
- **大小**: 23 行 / `retn 0`
- **摘要**: **引用计数递减 + 归零销毁**（本批第二个最清晰的函数）：
  ```asm
  eax = [esi+8]
  eax = eax - 1
  [esi+8] = eax
  if (eax != 0) return eax        ; 未归零，直接返回剩余计数
  ; 归零则：
  eax = [esi+4]
  if (eax) {
      ecx = [eax]
      call dword ptr [ecx+8]      ; COM Release
      [esi+4] = 0
  }
  call ds:??1CMem@@QAE@XZ         ; ★ 析构内嵌 CMem（+0x28）
  return [esi+8]
  ```
  **`+8` = 引用计数，`+4` = COM 接口指针，`+0x28` = 内嵌 CMem。**
- **证据**: `[ASM-VERIFIED]`（`dec` → `jnz` → COM Release → **`??1CMem` 具名导入**，
  逐条读出）
- **调用者**: 内部
- **置信度**: **certain（★★★ 引用计数语义完全解出）**
- **★ 注意**：`0x100193F0`（析构）与 `0x10019460`（ReleaseRef）**都做 COM Release + CMem 析构**，
  但入口不同 —— **一个无条件析构，一个走引用计数**。
  **移植时不能合并成一个**，否则会多释放。

### `0x10019490` — `ResourceObj_LoadFromFile`
- **大小**: 55 行 / `retn 4`
- **摘要**: **从文件加载资源**（含 SEH，`FUNCTION CHUNK AT 100661D0`）：
  ```asm
  ??0CMem@@QAE@XZ                        ; 栈上构造临时 CMem
  ecx = arg_0 (文件名)
  push &tempCMem ; push ecx
  ?LoadToCMem@@YAKPBDPAVCMem@@@Z         ; ★ LoadToCMem(文件名, &CMem)
  ...
  ```
  **这是 Iks3DGrp 的"文件 → 内存资源"入口**，用的正是 IksBase 的 `LoadToCMem`。
- **证据**: `[ASM-VERIFIED]`（两条具名导入调用 + 栈上 `var_20` 临时 CMem + SEH unwind）
- **调用者**: 内部
- **置信度**: **certain（★★★ 跨 DLL 依赖明确）**

### `0x1001BA40` — `ResourceMgr_BatchProcess`
- **大小**: **196 行** / `retn 4`（本批最大）
- **摘要**: **本批唯一有 13 处虚调用的函数**：
  `call [ecx+14h]`、`call [ecx+0Ch]`、`call [ecx+8]`、`call [edx+0Ch]`、`call [edx+18h]`
  等多个槽；引用 `dword_10067780` + `dword_100683B4` 两个全局；
  含 `ge`/`l` 有符号比较；常量 `0xFFFFFFFF`。
  下游还有个 `sub_1001BC10`。
- **证据**: `[ASM-VERIFIED]`（13 处虚调用槽位全部记录 + 2 个全局 + 1 个 call）
- **调用者**: 内部
- **置信度**: medium（**196 行 + 13 个虚调用，只做了调用图分析，主体未逐行**）

### `0x1001BFB0` — `ResourceObj_SetState3`
- **大小**: 23 行 / `retn 4`
- **摘要**: **完整读出的 3 值状态机**：
  ```asm
  eax = arg_0
  if (eax == 0) { [ecx+50h] = 0; return; }        ; 状态 0
  if (eax == 1) { [ecx+50h] = 1; return; }        ; 状态 1
  else          { [ecx+54h] = 0; }                ; 其它：清 +0x54
  ```
  **`+0x50` = 主状态（0/1），`+0x54` = 其它路径的清零点。**
- **证据**: `[ASM-VERIFIED]`（`dec/jz` 三路分支 + `[ecx+50h]`/`[ecx+54h]` 逐条读出）
- **调用者**: `sub_10011A90+33`（asm `CODE XREF`）
- **置信度**: **certain（★★ 3 值分支完全解出）**

### `0x1001C210` — `ResourceObj_InitWithName`
- **大小**: 71 行 / `retn 4`
- **摘要**: **构造 + 字符串拷贝 + 大范围清零**（本批信息量最大的函数）：
  ```asm
  [esi+0C4h] = 0 ; [esi+0C8h] = 0 ; [esi+0CCh] = 0
  [esi] = offset off_10068400        ; ★ 装 vtable
  lstrcpyA(&esi[0xD0h], arg_0)       ; ★ 名字拷到 +0xD0（Win32 API）
  eax = 3F800000h                    ; ★ = 1.0f（浮点位模式）
  [esi+7Ch..48h] = 0                 ; 连续清 11 个 dword（+0x48 到 +0x7C）
  ```
  **结构布局**：vtable 在 `+0`，浮点区 `+0x48..+0x7C`（11 个 dword 清零），
  状态位 `+0xC4/+0xC8/+0xCC`，**名字缓冲在 `+0xD0`**。
  `3F800000h` = **`1.0f`** 的 IEEE-754 位模式。
- **证据**: `[ASM-VERIFIED]`（vtable 装载 + `lstrcpyA` 具名导入 + `3F800000h` 常量 +
  11 个清零 `mov` 逐个确认）
- **调用者**: `sub_1000DEE0+1B8`（asm `CODE XREF`）
- **置信度**: **certain（★★★ 结构布局 + 字符串 API + 浮点常量全部确定）**
- **★ 移植要点**：`+0xD0` 处的名字用 `lstrcpyA` 拷贝 —— **无长度检查的 `strcpy` 家族**。
  移植到 Rust 必须换成有界拷贝（`strncpy` / `copy_from_slice` 带长度），
  否则原版的缓冲区溢出面会原样保留甚至扩大。

## 批次小结

### 计数（四分，8 个 EA 全覆盖）

| 等级 | 数量 | EA |
|---|---:|---|
| **certain** | **7** | `0x10019380` `0x100193D0` `0x100193F0` `0x10019460` `0x10019490` `0x1001BFB0` `0x1001C210` |
| **medium** | **1** | `0x1001BA40` |
| **unread** | **0** | — |
| **no-evidence** | **0** | 可见性过滤生效 |

7 + 1 = 8，与「函数明细」逐条一致。

### 业务判定

**是纯业务。8/8 全部是游戏 3D 资源对象管理，业务量 8，库代码 0。**

- 调用了库（`CMem`/`LoadToCMem`/`lstrcpyA`），但**函数本身是业务逻辑**（自己定义的资源对象
  生命周期、引用计数、链表回收）。
- 这正是主程本轮强调的那条原则的实例：**"调库"不等于"是库"**。

### 关键线索（给主程）

1. **★★★ 3D 资源对象的完整结构布局已解出**（合并 4 个函数的证据）：

   | 偏移 | 内容 | 证据来源 |
   |---|---|---|
   | `+0x00` | vtable（`off_10068400`） | `0x1001C210` |
   | `+0x04` | COM 接口指针（Release 用 `vtable[+8]`） | `0x100193F0`/`0x10019460` |
   | `+0x08` | **引用计数** | `0x10019460` |
   | `+0x28` | **内嵌 `CMem` 子对象** | `0x100193D0`/`0x10019460` |
   | `+0x48`–`+0x7C` | 11 个 dword 浮点/参数区 | `0x1001C210` |
   | `+0x50` | 主状态（0/1） | `0x1001BFB0` |
   | `+0x54` | 次状态清零点 | `0x1001BFB0` |
   | `+0xC4`/`+0xC8`/`+0xCC` | 三个状态位 | `0x1001C210` |
   | `+0xD0` | **名字缓冲**（`lstrcpyA` 目标） | `0x1001C210` |

   **这张表可以直接写进 Rust 的 `#[repr(C)]` 结构定义**，是本批最实用的产出。

2. **★★ 跨 DLL 依赖确认**：`0x10019490` 调 `LoadToCMem`（IksBase 导入）。
   **Iks2DGrp 与 Iks3DGrp 共用同一套 IksBase 资源加载设施** ——
   移植时 `CMem`/`LoadToCMem` 只需实现一次。

3. **★ 引用计数有两个入口，不能合并**：
   `0x100193F0`（无条件析构）vs `0x10019460`（引用计数归零才析构）。
   **合并会导致多释放 / 提前释放。**

4. **★ `lstrcpyA` 无界拷贝**（`0x1001C210` 的 `+0xD0` 名字字段）：
   移植必须换有界拷贝，这是**原版就存在的缓冲区溢出风险**，不能照搬。

5. **侵入式双向链表布局确认**：节点 `[0]`=next、`[4]`=prev（`0x10019380`）。

### 需要主程跟进

1. 本批下游未展开：`sub_100014D0`（**又是它，现已跨 4 批、13+ 调用者**，
   **强烈建议确名为 `free`**）、`sub_1001BC10`、`sub_10011A90`、`sub_1000D630`、`sub_1000DEE0`。
2. **`off_10068400` 这张 vtable 值得单独归档一批** —— 它是本批资源对象的实际接口表，
   拿到全槽就能确定这个类的完整方法集（**只用于分批，不用于判库**）。
3. **IksBase 的 `CMem` / `LoadToCMem` 已在 Iks2DGrp 批次归档过**，
   建议主程建立**跨模块共享记录**，避免我在 Iks3DGrp 重复建档同一批库函数。
