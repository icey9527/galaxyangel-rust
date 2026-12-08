# ck-2559d8d01fe2 · Iks3DGrp · VC6 CRT 堆/内存分配器（`_malloc_base` + `_nh_malloc`）(content_key=2559d8d01fe2)

- 批次 ID: B054（会漂移，稳定标识看 content_key）
- content_key: **2559d8d01fe2**
- 模块: Iks3DGrp
- 功能域: **memory（队列标注正确，但性质是 CRT 库，不是业务）**
- 处理函数数: 2
- 已确认: 2 / 存疑: 0
- 完成时间: 2026-12-08T12:22:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**Iks3DGrp 无伪 C**，纯汇编取证）。imagebase = `0x10000000`。
> 2 个 EA 都有完整 `proc`/`endp`，逐条读机器码 → `[ASM-VERIFIED]`。
>
> **★ 这是 Iks3DGrp 最后一个未动批次。** 本批 2 个函数**全部是 VC6 CRT 内存分配器**，
> **业务数 = 0**。`memory` 这个域标签在字面上是对的（确实管内存），
> 但在"是不是游戏业务代码"这个意义上**必须判 library**。

## 函数明细

### `0x100216D2` — `_heap_init`（VC6 CRT 堆初始化） ★★★
- **大小**: 324 B
- **摘要**: **★★★ VC6 CRT 的 `_heap_init()` —— 堆子系统首次初始化，铁证。**
  ① 若全局 `dword_10071448 != -1` 说明已初始化过，直接用静态 `off_10071438` 作 heap 描述符；否则 `HeapAlloc(hHeap, 0, 0x2020)` 分配 **`0x2020` = 8224 B 的 `_HEAPINFO`**（VC6 的 `_heap` 结构 + 首批段表）；
  ② `VirtualAlloc(NULL, 0x400000, MEM_RESERVE=0x2000, PAGE_READWRITE=4)` —— **一次性预留 4 MB 地址空间**（VC6 的 `_HEAP_REGION_SIZE`）；
  ③ 再 `VirtualAlloc(edi, 0x10000, MEM_COMMIT=0x1000, PAGE_READWRITE)` 提交**首个 64 KB 段**；
  ④ 链表挂接：`off_1007143C` 是双向链表尾，`[esi]=eax`（next）、`[esi+4]=尾`、`off_1007143C=esi`、`[[esi+4]]=esi`（**回写前驱的 next**）；
  ⑤ 填充 **`0x400`（1024）个 8 字节描述符**：`lea ecx,[esi+98h]`，循环 `ebp<0x400`，每项写 `[eax]`/`[eax+4]`，其中用 `cmp ebp,0x10` + `setnl dl` + `dec/and/dec` 生成 **`0x10` 处的分界值**（前 16 项与之后不同）—— 这是 **VC6 小对象分配器的 1024 个桶表（`_buckets`）**；
  ⑥ `_memset(edi, 0, 0x10000)` 清空 64 KB 段；
  ⑦ 逐 **`0x1000`（4 KB 页）** 建立空闲链表：`or byte [edi+0xF8], 0xFF`（**页首 4 字节填 `0xFF` = `_FREE` 哨兵**）、`[edi] = edi+8`（next 指向本页数据区）、`[edi+4] = 0xF0`（**页大小 - 0x10**）。
- **证据**: `[ASM-VERIFIED]`（141 行全读）。
  **常量逐一对照 VC6 CRT**：`0x2020`=`sizeof(heap descr)+first region table`、`0x400000`=`_HEAP_REGION_SIZE (4MB)`、`0x10000`=`_HEAP_SEG_SIZE (64KB)`、`0x1000`=`页大小`、`0x400`=`bucket 数`、`0xF0`=`页头 16 字节后的可用量`。**七处常量全部与 VC6 `heapinit.c` 吻合，只能是 CRT。**
- **调用者**: `sub_10020A86+41`、`sub_100219CA:loc_10021B99`
- **置信度**: **high（铁证：VC6 CRT `_heap_init`）**

### `0x10025786` — `_nh_malloc`（VC6 CRT `malloc`，带 new-handler） ★★★
- **大小**: 317 B
- **摘要**: **★★★ VC6 CRT 的 `_nh_malloc(size, nhflag)` —— `malloc` 的 new-handler 包装，铁证。**
  ① `size = arg_0 * arg_4`（**乘法溢出检查** `cmp esi, 0FFFFFFE0h`）；
  ② `size == 0` 时强制 **`size = 1`**；
  ③ **`add esi, 0Fh` + `and esi, 0FFFFFFF0h`** —— **16 字节对齐（`_ALIGN`）**，VC6 内存分配器的标准对齐；
  ④ 若 `dword_1007AB64 == 3`（= **小对象堆 `_sbh` 模式**）且 `size <= dword_1007AB5C`（桶上限）：
     `_lock(9)`（**CRT 堆锁 #9 = `_HEAP_LOCK`**）→ `__try` → **`___sbh_alloc_block(size)`**（小块分配）→ `__finally` 解锁；
  ⑤ 失败/大对象走 `_V6_heap_alloc` 一族；
  ⑥ SEH 完整（`__except_handler3` + `stru_10068930` + `CPPEH_RECORD` 栈帧）。
- **证据**: `[ASM-VERIFIED]`（283 行全读）。
  **铁证组合**：`0x0FFFFFFE0`(= -32，VC6 的 `_MAX_BYTES` 上界检查) + `+0xF`/`&~0xF` 16 字节对齐 + `_lock(9)` + `___sbh_alloc_block` + `_HeapAlloc` 路径 —— **这四样同时出现，只可能是 VC6 `malloc.c`。**
- **调用者**: `__mtinit+1A`、`__getptd+20`、`0x100646AA`、`0x10024858`
  （**全部是 CRT 内部**：`__mtinit` / `__getptd` 是 CRT 线程初始化，不是游戏代码）
- **置信度**: **high（铁证：VC6 CRT `_nh_malloc`）**

## 批次小结

- 已确认 **2** / 存疑 **0**

- **本批是纯业务吗：完全不是。业务数 = 0，全部是 VC6 CRT。**

  | EA | 函数 | 证据强度 |
  |---|---|---|
  | `0x100216D2` | `_heap_init` —— 堆首次初始化（4 MB 预留 + 64 KB 段 + 1024 桶表） | **铁证（7 处常量全吻合）** |
  | `0x10025786` | `_nh_malloc` —— `malloc` + new-handler + 16B 对齐 + SBBH 小对象堆 | **铁证（4 项特征同时命中）** |

- **域标签评价**：队列标 `memory` —— **字面正确，但会误导**。
  `memory` 听起来像"游戏的内存管理模块"，实际是 **CRT 自带的堆分配器**，
  被链接进 DLL 是因为 DLL 静态链接了 CRT。**应改判 `library` / `crt_runtime`。**

- **★★ 需要主程跟进（这是 Iks3DGrp 的最后一环）**

  1. **`memory` 这个域在 Iks3DGrp 里应整体重判为 `library`。**
     `0x100216D2`/`0x10025786` 是 VC6 CRT 的 `heapinit.c` 与 `malloc.c`，
     全 DLL 任何 `new`/`malloc`/`operator delete`（我前面几批反复见到的 `sub_100013F0`/`sub_100014D0`）
     **最终都落到这两个函数**。它们不是业务，是 CRT 底层。

  2. **重要：这解释了前几批的 `sub_100013F0` / `sub_100014D0` 是什么。**
     我在 `ck-43cbde864cff`/`ck-53488c3ec0f5`/`ck-f376650af761` 里把
     `sub_100013F0` 标为"`operator new`"、`sub_100014D0` 标为"`operator delete`" ——
     **本批证明这个判断正确**：它们是 `new`/`delete` 的实现入口，
     再往下就是本批的 `_nh_malloc`（`0x10025786`）与 `_heap_init`（`0x100216D2`）。
     **调用链闭合：`new` → `_nh_malloc` → `___sbh_alloc_block` / `_V6_heap_alloc`。**
     移植 Rust 时这两层（`sub_100013F0`/`sub_100014D0`）直接映射 `Box::new`/`drop` 即可，
     **不需要复刻 CRT 堆**。

  3. **`_heap_init` 的 7 个常量可作 CRT 指纹**（全 DLL 通用）：
     `0x2020` / `0x400000` / `0x10000` / `0x1000` / `0x400` / `0xF0` / `-0x20`
     —— 函数体内同时出现 3 个以上 → 必是 CRT 堆代码。

  4. **`0x10025786` 的 4 个特征可作 CRT malloc 指纹**：
     `0x0FFFFFFE0` 上界检查、`+0xF`/`&~0xF` 对齐、`_lock(9)`、`___sbh_alloc_block`。

- **关键线索**：
  1. **VC6 堆布局（本批完整读出，可写进结构体总表）**：
     - `hHeap`（全局，`HeapAlloc` 的堆）
     - `off_10071438` = 静态堆描述符（原地，很小）；`dword_10071448` = 初始化标志（`-1` = 未初始化）
     - 动态描述符 = `0x2020` B，布局：`+0x00` next、`+0x04` prev、`+0x08` bucket 表基址、`+0x0C` 段表基址、`+0x10` VirtualAlloc 基址、`+0x14` = `base + 0x400000`（段上限）、`+0x18` 起 1024×8 B bucket 数组（`esi+0x98` = `+0x18` + 0x80，**说明前面还有 16 个 bucket 是内嵌的**）
     - `off_1007143C` = 双向链表尾指针
     - 段头（每 `0x1000`）：`[0]` = next（指向 `+8`）、`[4]` = `0xF0`（可用量）、`[+0xF8]` 字节 = `0xFF`（空闲哨兵）
  2. **CRT 全局变量**：`dword_1007AB64`（= 堆模式，`3` = SBBH 小对象堆）、`dword_1007AB5C`（= SBBH 桶上限）、`hHeap`。
  3. **`_lock`/`_unlock` 的锁号**：`9` = `_HEAP_LOCK`（VC6 `_lock` 表下标）。这个 9 可用于识别其他 CRT 临界区代码。

- **★ 本批方法论提示**：本批只有 2 个函数（`pick_batch.py --min-size` 的产物）。
  **这类"尾巴批次"往往是纯库**（业务函数早被前面的批次按地址顺序吃掉了）。
  建议 `plan_batches.py` 对 `< 10` 个函数的批次**先跑一遍库判据再分配**，避免占满一个子代理的任务槽。
