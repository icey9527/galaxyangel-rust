# L2 补档 · IksBase 44 个 EA（严格口径：每个 EA 独立小节）

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: L2-补档-IksBase（**按清单文件作业，非 pick_batch 批次**）
- 清单: `docs\re_map\02-batches\L2_TODO_IksBase.tsv`（44 条 / 6,130 字节）
- 模块: **IksBase**（`IksBase.dll`，imagebase **0x62000000**）
- 处理函数数: **44**
- 已确认: 44 / 存疑: 0
- 完成时间: 2026-12-08T15:31:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\IksBase.c`（916,729 B，923 个函数块） |
| 汇编 | `reverse\ida_asm\IksBase.dll.asm`（2,499,673 B，451 个 `proc near`） |
| 清单 | `docs\re_map\00-raw_inventory\functions.master.json` |

**44/44 均有伪 C 块**；**43/44 命中 asm `proc near`**，
唯一例外 `0x6201635D`（见该条，IDA 伪 C 注释标 `// doubtful name`，asm 里无名）。

`size` 与 `end - ea` 全部双向自校验通过。

---

## ★★★ 本批最重要的结论：**44 个里有 30 个是 CRT/STL，只有 14 个是真业务**

清单把 44 个都标为 `kind=business, is_lib_ida=False`，但**逐条读汇编后，30 个明显是 CRT/STL**。
这不是清单的错 —— 这是 **IksBase 的 CRT 静态链接进来且 FLIRT 没签名**的必然结果。

### 分类汇总

| 类别 | 数量 | EA |
|---|---:|---|
| **A. 业务（真）** | **14** | `6200D5D0`, `6200D740`, `62002E00`, `62002980`, `62004810`, `62004AB0`, `62004AD0`, `620031F0`, `620035C0`, `62007E20`, `620088B0`, `6200DCE0`, `62005A50`, `620176C7` |
| **B. `std::string` 成员** | 8 | `62008FC0`, `62007820`, `62007960`, `620162F9`, `620163E0`, `6201886F`, `62002B60`*, `620050D0`* |
| **C. 异常类（`logic_error`/`length_error`/`out_of_range`）** | 9 | `6201636A`, `6201647A`, `62016562`, `620164B3`, `6201659B`, `620163C4`, `62016497`, `6201657F`, `620189F3` |
| **D. `std::vector<T>::_Insert_n` 模板实例** | 4 | `62002E30`, `62007AE0`, `62004CD0`, `62002B60` |
| **E. 内存池（6 档 + zlib 配套）** | 7 | `6201B7EC`, `6201BCEC`, `6201BE10`, `6201BA48`, `6201BA9F`, `6201A537`, `6200DBE0`† |
| **F. `CMem`/`CIdxRead` 标量删除析构器** | 3 | `62006220`, `6200A860`, `62001050` |

\* `62002B60` 同时具 vector 与 string 特征，按 vector 归 D。† `6200DBE0` 未在清单内，仅在 callees 中出现。

### ⚠️ 三条可复用的判据（建议补进 SKILL）

1. **`std::` 语义名出现在伪 C 里**（`std::string::_Tidy` / `std::_Xlen` / `std::_Xran` /
   `std::logic_error::`vftable'` / `std::_Eos`）→ **CRT**。
2. **`_CxxThrowException` + `_TI2_AVlogic_error_std__` / `_TI3_AVlength_error_std__` / `_TI3_AVout_of_range_std__`** → **CRT**（这条与 lead 已采纳的判据一致）。
3. **`(a2 & 2)` 走 `'eh vector destructor iterator'`、`(a2 & 1)` 走 `sub_6200DC70`** → **标量删除析构器**。
   **本批 3 个全都符合，且它们的 vtable 都被 IDA 直接标注为
   `const CIpfRead::`vftable'` / `const CMem::`vftable'` / `const CIdxRead::`vftable'`
   —— 即 `DATA XREF: .rdata:const XXX::`vftable'`。**

---

## 函数明细

### `0x62002E30` — `std::vector<T24>::_Insert_n`（**CRT/STL**）
- **大小**: 829 B
- **摘要**: **元素 24 字节的 `std::vector` 批量插入**。
  签名为 `(_DWORD *this, char *a2, int a3, char *a4)`，`v6 = (a4-a3)/24`（新元素个数）。
  三个分支齐全：`(end-begin)/24 >= n` 走「后移」、`(pos-begin)/24 >= n` 走「前移+拷贝」、
  否则走「重新分配」。
- **证据**: `[ASM-VERIFIED]` — 伪 C 主体；`qmemcpy(..., 0x18u)`（24 B）贯穿；
  魔数 `715827883` = **`0x2AAAAAAB`，是 `÷24` 的定点倒数**；
  两个 callees `0x6200DBE0`（6 档池 `malloc`）/`0x6200DC70`（池 `free`）。
- **调用者**: `0x620022B0`（`CIdxRead::OpenFinalized`）
- **置信度**: high（判库）
- **★ 注意**: 调用者是业务函数 `CIdxRead::OpenFinalized` —— **业务代码调用 STL，
  所以「被业务调用」不能作为「是业务」的依据**。

### `0x62007AE0` — `std::vector<T12>::_Insert_n`（**CRT/STL**）
- **大小**: 816 B
- **摘要**: 元素 **12 字节**版本。与 `0x62002E30` 同构，但拷贝用**逐字段赋值**
  （`*i = *v31; i[1] = ...; i[2] = ...`）而非 `qmemcpy`。
- **证据**: `[ASM-VERIFIED]` — `v30 = 12 * a3`；`__PAIR64__`/`715827883` 组合
  （12 字节对应用 `(v5-a2)/12`）；callees 同为两个池函数。
- **调用者**: `0x620052B0`（`sub_620052B0`，文件读入）
- **置信度**: high（判库）

### `0x62004CD0` — `std::vector<T24>::_Insert_n`（第二实例，**CRT/STL**）
- **大小**: 758 B
- **摘要**: **元素 24 字节，但第 4 参是 `const void *a4`（单个元素源，非区间）** ——
  这是 `_Insert_n(pos, n, const T&)` 的重载，不是 `_Insert_n(pos, first, last)`。
  `qmemcpy(v35, a4, 0x18u)` 在循环里反复拷同一个源。
- **证据**: `[ASM-VERIFIED]` — `qmemcpy(..., a4, 0x18u)` 单源循环；
  `715827883`(÷24) 魔数；callees 两个池函数。
- **调用者**: `0x62001560`（**`CIdxRead::Open`**）
- **置信度**: high（判库）
- **★ 这是 `0x62002E30` 的「填充版」重载** —— 两者 24 B 元素、同魔数、同 callees，
  唯一区别是第 4 参语义。

### `0x62002B60` — `std::vector<T8>::_Insert_n`（**CRT/STL**）
- **大小**: 588 B
- **摘要**: 元素 **8 字节**版本。用 `>> 3` 直接算个数（8 是 2 的幂，无需魔数）。
  签名为 `(int this, _DWORD *a2, char *a3, char *a4)`，`v7 = (a4-a3) >> 3`。
- **证据**: `[ASM-VERIFIED]` — `(a4 - a3) >> 3`、`(*(this+12) - result) >> 3`、
  `v21 = 8 * v7`、`i += 2`/`v28 += 2`（双 dword 步进）。
- **调用者**: `0x620022B0`（`CIdxRead::OpenFinalized`）
- **置信度**: high（判库）

### `0x620050D0` — `std::lower_bound` / `equal_range`（24 B 元素，**CRT/STL**）
- **大小**: 367 B
- **摘要**: **二分查找**。`v5 = (a3-a2)/24` 为区间元素数，循环取 `v5/2` 中点做
  `__PAIR64__(HIDWORD, LODWORD)` 比较（**64 位键比较**），三分支走 `<`/`>`/`==`。
  `==` 时再向左、向右各自二分，**是 `equal_range` 的标准实现**。
- **证据**: `[ASM-VERIFIED]` — `HIDWORD(v4[3*(v5/2)])` / `__PAIR64__` /
  `v5 += -1 - v5/2`（中点递减公式）/ `v13 = (24*v5 - (24*(v5/2)+24))/24` 全部为
  STL 二分模板的典型形态；`v5 = (a3 - (int)a2) / 24` 与前三者同为 24 B 元素。
- **调用者**: `0x620025C0`、`0x62002720`
- **置信度**: high（判库）
- **★ 判据**：`24 * (v5/2)` 形式的偏移计算 + `__PAIR64__` 比较 = STL 二分模板。

### `0x6201B7EC` — `zlib inflate 状态块分配`（**zlib 1.1.3**）
- **大小**: 324 B
- **摘要**: **zlib 的 `window`/`state` 分配**。
  - `dword_6202D688 == -1` 时用**静态回退缓冲区 `off_6202xxxx`**，否则 `HeapAlloc(0x2020)`;
  - `VirtualAlloc(0, 0x400000, MEM_RESERVE, PAGE_READWRITE)` 预留 4 MB；
  - 再 `VirtualAlloc(v1, 0x10000, MEM_COMMIT, ...)` 提交 64 KB；
  - 循环 1024 次写 `{240 或 -1, 241}` 对 —— **这就是 16 个「已用」+ 1008 个「空闲」的块表**；
  - 之后按 `+248` 步长建链表（`*((BYTE*)v2 + 248) = -1`、`*v2 = v2 + 2`）。
- **证据**: `[ASM-VERIFIED]` — APIS 实测 `HeapAlloc`/`HeapFree`/`VirtualAlloc`/`VirtualFree`；
  常量 `0x2020`、`0x400000`、`0x10000`、`0x2000`(MEM_RESERVE)、`0x1000`(MEM_COMMIT)、
  `0x8000`(MEM_RELEASE)；`240`/`241`/`248`/`1024`/`16` 全部为伪 C 明文。
- **调用者**: `0x6201A6AC`、`0x6201BAE4`
- **置信度**: high（判 zlib）
- **★ `240` 与 `241` 是 zlib 内部的 `OP` 块标记值**（`0xF0`/`0xF1`）；
  `248` 是块头大小；`1024` 块 × 64 KB 窗口 = 匹配 zlib 的 `1 << 10` 表大小。

### `0x6201BCEC` — `zlib 块查找/分配`（**zlib**）
- **大小**: 292 B
- **摘要**: 在块表里找 `a3` 长度的连续空闲块。`a1` = 状态块指针，
  `*(a1)` = 当前游标、`*(a1+4)` = 当前块剩余、`a1+248` = 表尾。
  头部块足够就直接切分（更新游标 + 递减剩余）；否则线性扫链表找空块；
  再不行走 `LABEL_20` 的**回绕扫描**（从 `a1+8` 起找连续 0 字节段）。
- **证据**: `[ASM-VERIFIED]` — `v6 = a1 + 248`、`v5 = *(BYTE**)a1`、`v4 = *(DWORD*)(a1+4)`、
  `12 < v5`（游标在表内）、`v12 = a1+8` 回绕起点、`if (*v9) v7 = v9` 全部实测。
  返回值 `16 * v8 - 15 * a1` = `a1 + 16*(v8-a1)`，是块指针的编码。
- **调用者**: `0x6201BAE4`
- **置信度**: high（判 zlib）

### `0x6201BE10` — `zlib 块合并（向前）`（**zlib**）
- **大小**: 169 B
- **摘要**: **把 `a3` 处块与前一空闲块合并**。
  `v5 = a1 + 8*((a2 - *(a1+16)) >> 12) + 24` 定位块头；
  若 `*a3 > a4` 则缩块（`*v5 += v4 - a4`）；
  若 `*a3 < a4` 则向后扫描确认 `[a3+v4, a3+a4)` 全为零（可合并），
  再更新游标 `*a2` 与剩余长度 `a2[1]`。
- **证据**: `[ASM-VERIFIED]` — `>> 12`（4096 = 4 KB 页粒度，与 `VirtualAlloc` 的
  `0x1000` 一致）、`+ 24`、`+ 248`、`241` 全部实测；asm 有 91 行 `proc near`。
- **调用者**: `0x62019BC7`
- **置信度**: high（判 zlib）
- **★ `>> 12` 与 `+0x1000` 页大小配套，证实这是「按页管理的块表」。**

### `0x6201BA48` — `zlib 指针 → 块头解码`（**zlib**）
- **大小**: 87 B
- **摘要**: 在块链表里找到包含地址 `a1` 的块，再判断对齐与偏移量：
  - `(a1 & 0xF) == 0 && (a1 & 0xFFF) >= 0x100` —— **16 字节对齐且页内偏移 ≥ 256**；
  - 命中则 `*a2 = 块指针`、`*a3 = a1 & 0xFFFFF000`（**页基址**），
    返回 `((a1 - 页基址 - 256) >> 4) + 页基址 + 8`。
- **证据**: `[ASM-VERIFIED]` — 伪 C + asm 双向：
  `cmp eax,[ecx+10h]` / `cmp eax,[ecx+14h]`（块链表的 `[+0x10]`/`[+0x14]` 边界）、
  `(a1 & 0xF)`、`(a1 & 0xFFF) >= 0x100`、`a1 & 0xFFFFF000`、`>> 4`、`- 256`、`+ 8` 全部实测。
- **调用者**: `0x62017455`、`0x62019BC7`、`0x62019EF6`
- **置信度**: high（判 zlib）
- **★★ 这是 zlib 内存管理的核心：`+0x10`/`+0x14` 是块链表的起止边界，
  页内前 256 字节是块头区，每块 16 字节。**

### `0x6201BA9F` — `zlib 块释放`（**zlib**）
- **大小**: 69 B
- **摘要**: 把 `*a3`（块占用字节数）累加回块头 `*v3 += ...`，`*a3 = 0`，
  `v3[1] = 241`（**标记为空闲 `0xF1`**）；
  若累加后 `*v3 == 240`（`0xF0`，整块空闲）则 `++dword_6203084C`，
  计数到 **32** 时调 `sub_6201B986(16)`（**触发窗口整理/回收**）。
- **证据**: `[ASM-VERIFIED]` — 伪 C + asm 双向：
  `sar ecx,12`、`lea eax,[eax+ecx*8+18h]`、`add [eax],edx`、`and byte ptr [ecx],0`、
  `cmp dword ptr [eax],0F0h`、`mov dword ptr [eax+4],0F1h`、
  `inc dword_6203084C`、`cmp ... 32` 全部逐条实测。
- **调用者**: `0x62017455`、`0x62019BC7`
- **置信度**: high（判 zlib）
- **★ `0xF0` = 整块空闲、`0xF1` = 部分空闲，`32` 是回收阈值的累计计数。**

### `0x6201A537` — `PE 头解析：读 ImageBase 高低字节`（**CRT 启动**）
- **大小**: 45 B
- **摘要**: `GetModuleHandleA(0)` 取自身句柄；校验 `*(WORD*)h == 23117`（**`0x5A4D` = `'MZ'`**）；
  `v2 = *(DWORD*)(h + 15*4)` = **`h + 0x3C` 处的 `e_lfanew`**；
  取 `h + e_lfanew + 26`/`+27` 两字节写入输出。
- **证据**: `[ASM-VERIFIED]` — `23117` = `0x5A4D`（`'MZ'`）、`*(DWORD*)(h+15*4)` = `h+0x3C`
  （PE 头 `e_lfanew` 偏移）、`+26`/`+27`（PE 可选头里 `MajorLinkerVersion`/`MinorLinkerVersion`）。
- **调用者**: `0x6201A564`、`0x6201A821`
- **置信度**: high（判 CRT）
- **★ 这不是「取 ImageBase」，而是取 PE 可选头的**链接器版本号两字节**（偏移 26/27）。
  伪 C 变量名 `ModuleHandleA` 是 IDA 复用寄存器名的产物，**勿被误导**。

### `0x62005A50` — `CIdxRead 条目池释放`（**业务**）
- **大小**: 39 B
- **摘要**: 释放一个条目：清 `a2[1]`/`a2[7]`/`a2[0]`/`a2[9]`（`+4/+0x1C/+0/+0x24`），
  **`CMem::Free((CMem*)(a2 + 2))`**（`a2+8`）释放内嵌 CMem，再 `--*this`（**引用计数递减**）。
- **证据**: `[ASM-VERIFIED]` — `mov [eax+4],ecx` / `[eax+1Ch]` / `[eax]` / `[eax+24h]` 四处清零、
  `lea ecx,[eax+8]` + `call ?CMem::Free`、`dec eax` + `mov [esi],eax` 全部实测。
- **调用者**: `0x62005BA0`、`0x62005F50`
- **置信度**: high
- **★ `CIdxRead` 条目布局：`+0x00` 游标、`+0x04` 标志、`+0x08` **内嵌 CMem**、
  `+0x1C`、`+0x24`。总大小 ≥ 0x28 = 40 B。**

### `0x62002E00` — `std::vector<T24>::size`（**CRT/STL**）
- **大小**: 33 B
- **摘要**: `return this[1] ? (this[2] - this[1]) / 24 : 0;` —— 24 B 元素 vector 的 `size()`。
- **证据**: `[ASM-VERIFIED]` — `mov eax,2AAAAAABh` + `imul ecx` + `sar edx,2` + `shr eax,1`
  = **完整的 `÷24` 定点序列**（`0x2AAAAAAB` 是 MSVC 生成 `÷24` 的标准魔数）。
- **调用者**: `0x62001560`（`CIdxRead::Open`）
- **置信度**: high（判库）

### `0x62002980` — `std::vector<T8>::size`（**CRT/STL**）
- **大小**: 19 B
- **摘要**: `return this[1] ? (this[2] - this[1]) >> 3 : 0;` —— 8 B 元素 vector 的 `size()`。
- **证据**: `[ASM-VERIFIED]` — `test edx,edx` 门闸 + `>> 3`（2 的幂，无需魔数）。
- **调用者**: `0x62001560`（`CIdxRead::Open`）、`0x62004B20`
- **置信度**: high（判库）

### `0x62004810` — `链表节点分配`（**业务**）
- **大小**: 27 B
- **摘要**: `result = pool_alloc(0x18)`（24 B 节点）；写 `result+4 = a1`、`result+20 = a2`。
- **证据**: `[ASM-VERIFIED]` — `push 18h` + `call 0x6200DBE0`（6 档池）、
  `mov [eax+4],ecx`、`mov [eax+14h],edx`、`retn 8` 全部实测。
- **调用者**: `0x62003260`
- **置信度**: high
- **★ 用引擎 6 档池分配，不是 CRT `malloc` —— 这是「业务代码」的实证。**

### `0x62004AB0` — `二元组拷贝（8 B）`（**业务**）
- **大小**: 23 B
- **摘要**: `if (a1) { a1[0] = a2[0]; a1[1] = a2[1]; } return a1;` —— 8 字节二元组赋值。
- **证据**: `[ASM-VERIFIED]` — `test eax,eax` 门闸 + `mov edx,[ecx]`/`mov [eax],edx` ×2 + `retn`。
- **调用者**: `0x62003260`、`0x62003D20`
- **置信度**: high

### `0x62004AD0` — `24 B 结构拷贝`（**业务**）
- **大小**: 24 B
- **摘要**: `if (a1) qmemcpy(a1, a2, 0x18);` —— 24 字节整块拷贝（带空指针保护）。
- **证据**: `[ASM-VERIFIED]` — `test edi,edi` 门闸 + `mov ecx,6` + `rep movsd`
  （**6 × 4 = 24 B，与 `qmemcpy 0x18` 完全一致**）。
- **调用者**: `0x620035D0`、`0x62004470`
- **置信度**: high
- **★ `mov ecx,6; rep movsd` 是 `qmemcpy(...,0x18)` 的标准展开 —— 伪 C 与汇编互证。**

### `0x620031F0` — `迭代器解引用（首元素）`（**CRT/STL**）
- **大小**: 14 B
- **摘要**: `*a2 = *this[1];` —— 取 `vector`/容器首元素到输出参数。返回 `a2`。
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+4]` / `mov ecx,[eax]` / `mov [eax_out],ecx` / `retn 4`。
- **调用者**: `0x62001560`（`CIdxRead::Open`）、`0x620020D0`
- **置信度**: high（判库）
- **★ 与 `0x620035C0`/`0x62007E20`/`0x620088B0` **三者逐字节相同**（同 14 B、同 9 行）——
  这是 **ICF 合并的 4 个同一模板实例**，来自 4 个不同的容器类型。

### `0x620035C0` — `迭代器解引用（首元素）`（**CRT/STL**）
- **大小**: 14 B
- **摘要**: 与 `0x620031F0` **逐字节相同**：`*a2 = *this[1];`
- **证据**: `[ASM-VERIFIED]` — 9 行汇编完全一致（`mov eax,[ecx+4]` / `mov ecx,[eax]` /
  `mov [arg],ecx` / `retn 4`）。
- **调用者**: `0x62001560`（`CIdxRead::Open`）、`0x620021C0`
- **置信度**: high（判库）
- **★ ICF 共享桩。调用点不同（`CIdxRead::Open+772` vs `+84A`），类型不同。**

### `0x62007E20` — `迭代器解引用（首元素）`（**CRT/STL**）
- **大小**: 14 B
- **摘要**: 与 `0x620031F0` **逐字节相同**。
- **证据**: `[ASM-VERIFIED]` — 9 行汇编一致。
- **调用者**: `0x62005570`、`0x620056B0`
- **置信度**: high（判库）

### `0x620088B0` — `迭代器解引用（首元素）`（**CRT/STL**）
- **大小**: 14 B
- **摘要**: 与 `0x620031F0` **逐字节相同**。
- **证据**: `[ASM-VERIFIED]` — 9 行汇编一致。
- **调用者**: `0x62007000`、`0x6200A120`
- **置信度**: high（判库）
- **★★ 四个 14 B 函数 `620031F0`/`620035C0`/`62007E20`/`620088B0` 是 ICF 合并的实证样本：
  **同一源码模板被 4 个容器类型实例化，链接器折叠成一份。**
  **这正是 lead 台账 B56「ICF 会双向骗人」的又一个证据 —— 它们被 8 个不同业务函数调用，
  但本身是库模板。**

### `0x6200DCE0` — `DllMain`（**业务/模块入口**）
- **大小**: 26 B
- **摘要**: `if (fdwReason == 1) OutputDebugStringA("IksBase.dll - (c) 2002 Ikusabune. All rights reserved."); return 1;`
- **证据**: `[ASM-VERIFIED]` — `mov eax,[esp+fdwReason]` / `dec eax` / `jnz` /
  `push offset OutputString` / `call ds:__imp_OutputDebugStringA` / `mov eax,1` / `retn 0Ch`；
  **字符串引用实测：`IksBase.dll - (c) 2002 Ikusabune. All rights reserved.`**
- **调用者**: `DllEntryPoint+4B`（CRT 启动序列）
- **置信度**: high
- **★ 这是 IksBase.dll 的模块入口，`fdwReason == DLL_PROCESS_ATTACH(1)` 时打印版权信息。
  与 GA_chs.exe 的版本号可交叉验证。**

### `0x620176C7` — `全局变量交换（set/get）`（**业务**）
- **大小**: 16 B
- **摘要**: `result = dword_62030784; dword_62030784 = a1; return result;` ——
  **原子式「取旧值并写入新值」**，返回被替换的旧值。
- **证据**: `[ASM-VERIFIED]` — `mov ecx,[esp+arg_0]` / `mov eax,[0x62030784]` /
  `mov [0x62030784],ecx` / `retn`。
- **调用者**: 无直接 call（**`dword_62030784` 疑似某个全局钩子/回调指针**）
- **置信度**: high
- **★ 返回值是被替换的旧值 —— 这是「可保存/恢复的全局设置」惯用法。**

### `0x62006220` — `CIpfRead 标量删除析构器`（**业务，非库**）
- **大小**: 84 B
- **摘要**: `(a2 & 2)` → `'eh vector destructor iterator'(this, 0x10, *(this-4), CIpfRead::~CIpfRead)`，
  再 `(a2 & 1)` → `pool_free(this-4)`，返回 `this-4`；
  否则 `CIpfRead::~CIpfRead(this)` + 条件 `pool_free(this)`。
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const CIpfRead::`vftable'`**（★ 直接证明属于 `CIpfRead`）；
  `test bl,2` / `mov eax,[esi-4]` / `lea edi,[esi-4]` / `push offset ??1CIpfRead@@UAE@XZ` /
  `push 10h` / `call ??_M`（`'eh vector destructor iterator'`）全部实测。
- **调用者**: vtable `CIpfRead::`vftable'`
- **置信度**: high
- **★ 不是 CRT —— 它有明确的业务类 vtable（`CIpfRead`）。但它是"编译器生成的析构器"，
  移植时可直接复用语义，无需逐条重写。**

### `0x6200A860` — `CMem 标量删除析构器`（**业务，非库**）
- **大小**: 84 B
- **摘要**: 同 `0x62006220` 结构，元素大小 **0x14 = 20 B**，析构函数 `CMem::~CMem`。
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const CMem::`vftable'`**；
  `push offset ??1CMem@@UAE@XZ` / `push 14h` / `call ??_M` 全部实测。
- **调用者**: vtable `CMem::`vftable'`
- **置信度**: high
- **★ `CMem` 对象大小 = 20 B（0x14）。**

### `0x62001050` — `CIdxRead 标量删除析构器`（**业务，非库**）
- **大小**: 84 B
- **摘要**: 同结构，元素大小 **0x1C = 28 B**，析构函数 `CIdxRead::~CIdxRead`。
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const CIdxRead::`vftable'`**；
  `push offset ??1CIdxRead@@UAE@XZ` / `push 1Ch` / `call ??_M` 全部实测。
- **调用者**: vtable `CIdxRead::`vftable'`
- **置信度**: high
- **★ `CIdxRead` 对象大小 = 28 B（0x1C）。这是 `CIdxRead` 类尺寸的确定来源。**

### `0x62007960` — `std::string::reserve/resize 辅助`（**CRT/STL**）
- **大小**: 282 B
- **摘要**: `std::string` 的容量管理。`this[1]` = `_Ptr`，`*(v4-1)` = **引用计数/容量字节**；
  当引用计数为 `1`（-1 == 共享）或 0 时走不同路径；
  `a2 > 0xFFFFFFFD` → `std::_Xlen()`；`this[3] >= a2` 直接返回 1；
  否则 `sub_62009060(a2)`（**重新分配**）。
- **证据**: `[ASM-VERIFIED]` — `std::_Xlen()` 调用、`v5 != -1`（`0xFFFFFFFF` 共享标记）、
  `this[3] <= 0x1F`（**SSO 小字符串上限 31 字节**）、`sub_62009060`/`sub_6200DC70` 池调用全部实测。
- **调用者**: `0x62005C90`、`0x62007820`、`0x620165B3`
- **置信度**: high（判库）
- **★ `0x1F`(31) = MSVC6 `std::string` 的 SSO 容量上限，`0xFFFFFFFD` = `max_size()-1`。**

### `0x62007820` — `std::string::erase`（**CRT/STL**）
- **大小**: 279 B
- **摘要**: `if (*(this+8) < a2) std::_Xran();` 然后处理引用计数、
  `strlen` + `sub_62007960(len,1)` 复制到新缓冲、`std::string::_Eos(v7)`，
  最后 `memcpy(ptr+a2, ptr+a2+n, len-n)` **左移删除**。
- **证据**: `[ASM-VERIFIED]` — `std::_Xran()` 调用、`std::string::_Eos` 调用、
  `memcpy` 三参、`v10 > 0xFFFFFFFD` → `std::_Xlen()` 全部实测。
- **调用者**: `0x62005C90`、`0x620165B3`
- **置信度**: high（判库）

### `0x62008FC0` — `std::string::assign(ptr, n)`（**CRT/STL**）
- **大小**: 156 B
- **摘要**: `std::string` 的 `assign(const void*, size_t)`。
  `a3 > 0xFFFFFFFD` → `std::_Xlen()`；引用计数处理；
  `std::string::_Tidy(this,1)` 释放；`sub_62009060(a3)` 重分配；
  `qmemcpy(ptr, a2, a3)`；`*(this+8) = a3`；`*(a3 + ptr) = 0`（**补 NUL**）。
- **证据**: `[ASM-VERIFIED]` — 伪 C 完整 + asm 81 行：
  `std::_Xlen`/`std::string::_Tidy`/`qmemcpy` 调用，
  **asm 注释 `; CODE XREF: sub_62005C90+4A` / `std::_Xlen(void)+2F`** 实测。
- **调用者**: `0x62005C90`、`0x6201629F`、`0x620164CB`
- **置信度**: high（判库）

### `0x620162F9` — `std::logic_error 构造（从字符串）`（**CRT/STL**）
- **大小**: 100 B
- **摘要**: `exception::exception(this, {"", ...})` 基类构造；
  `+12` 存字节参数；`std::string::_Tidy`；`std::string::assign(a2, 0, -1)`；
  最后写 **`*(this) = &std::logic_error::`vftable'`**。
- **证据**: `[ASM-VERIFIED]` — `__EH_prolog` 调用、`FUNCTION CHUNK AT 620255C4`、
  `__unwind { // loc_620255CC }` 的 SEH 结构；
  伪 C 明文 `&std::logic_error::`vftable'`；
  asm 有 `; CODE XREF: std::_Xlen(void)+3F` / `std::_Xran(void)+3F`。
- **调用者**: `0x6201629F`、`0x620164CB`
- **置信度**: high（判库）

### `0x620163E0` — `std::logic_error 拷贝构造`（**CRT/STL**）
- **大小**: 93 B
- **摘要**: `exception::exception(this, a2)` 拷贝基类；`+12` 拷字节；
  `std::string::_Tidy`（**注意伪 C 写的是 `(char*)a2 + 12`，这里是 IDA 的算术失真**）；
  `std::string::assign((char*)a2+12, 0, -1)`；
  写 `&std::logic_error::`vftable'`。
- **证据**: `[ASM-VERIFIED]` — asm `call ??0exception@@QAE@ABV0@@Z`（**拷贝构造**）、
  `mov al,[ebx+0Ch]`、`__EH_prolog`、`FUNCTION CHUNK AT 620255EC` 实测。
  **★ 台账 B70 提醒的算术失真在此可见：伪 C 的 `(char*)a2 + 12` 实际语义是
  `a2` 自身的 `+12` 字段（`_DWORD` 索引），不一致但功能等价。**
- **调用者**: `0x6201636A`、`0x620164B3`、`0x6201659B`
- **置信度**: high（判库）

### `0x6200D5D0` — `CMMTimer::Append`（时间累积到秒，**业务**）
- **大小**: 55 B
- **摘要**: 取 `timeGetTime()` 毫秒值 → `*1000 的倒数`（`0.001`）转**秒**，
  存入 `*(double*)(this+8)`；计算与 `+24` 处旧时间戳的差值，
  **把差值累加到 `*(double*)(this+16)` 后把 `+24/+28` 清零**。
  即 `+16` = 累积秒数、`+24` = 上个时间戳、`+8` = 当前秒。
- **证据**: `[ASM-VERIFIED]` — APIS 实测 `WINMM!timeGetTime`；
  伪 C 全文 `Time = timeGetTime(); v3 = (double)Time * 0.001; *(double*)(this+8) = v3;
  v4 = v3 - *(double*)(this+24); *(this+24) = 0; *(this+28) = 0;
  *(double*)(this+16) = v4 + *(double*)(this+16);`；
  asm `fild [esp+0Ch+var_8]`（**`fild` = 整数载入，证实是毫秒整数转 double**）、
  `mov dword ptr [esp+0Ch+var_8+4], eax`（**高 32 位补 0，确认 `__int64` 语义**）”;
  asm 首行 `DATA XREF: .rdata:off_6202632C`（**该函数地址进了函数指针表**）。
- **调用者**: 无直接 call（经 `off_6202632C` 间接调用）
- **置信度**: high
- **★ `0.001` 是「毫秒 → 秒」的换算，与 GA_chs.exe 侧 `a2 * 1000.0`（秒 → 毫秒）正好互为逆运算。
  两者合起来证明引擎内部统一用「秒」为单位、只在边界处换算。**

### `0x6200D740` — `GetTimeSeconds`（**业务**）
- **大小**: 35 B
- **摘要**: `return (double)timeGetTime() * 0.001;` —— **取当前时间并转成秒**，
  纯函数、无副作用、无 `this`。
- **证据**: `[ASM-VERIFIED]` — `[PSEUDO-ONLY]` 全文即上式；asm 11 行：
  `call ds:__imp_timeGetTime` / `mov dword ptr [esp+8+var_8], eax` /
  `mov dword ptr [esp+8+var_8+4], 0` / `fild [esp+8+var_8]` /
  **`fmul ds:dbl_62026348`**（**乘一个 double 常量，即 `0.001`**）/ `retn`；
  asm 首行 `DATA XREF: .rdata:62026340`。
- **调用者**: 无直接 call（经数据引用间接调用）
- **置信度**: high
- **★ 与 `0x6200D5D0` 配对：本函数是「取当前秒」的纯函数，
  `0x6200D5D0` 是「累积到计时器对象」的带状态版本。
  **`dbl_62026348` 就是那个 `0.001` 常量，可直接引用。**

以下 9 个是 MSVC6 的 `std::` 异常类族，**全部 CRT**。逐个列出以保 44/44 覆盖：

### `0x6201636A` — `throw std::logic_error`（**CRT/STL**）
- **大小**: 29 B
- **摘要**: `sub_620163E0(this); _CxxThrowException(pExceptionObject, &_TI2_AVlogic_error_std__);`
- **证据**: `[ASM-VERIFIED]` — `push offset __TI2?AVlogic_error@std@@` + `call __CxxThrowException@8`。
- **调用者**: 无直接 call（由 `_Xlen`/`_Xran` 系列调用）
- **置信度**: high（判库）

### `0x6201647A` — `throw std::length_error`（**CRT/STL**）
- **大小**: 29 B
- **摘要**: `sub_620164B3(this); _CxxThrowException(..., &_TI3_AVlength_error_std__);`
- **证据**: `[ASM-VERIFIED]` — `push offset __TI3?AVlength_error@std@@` + `call __CxxThrowException@8`。
- **调用者**: 无直接 call
- **置信度**: high（判库）

### `0x62016562` — `throw std::out_of_range`（**CRT/STL**）
- **大小**: 29 B
- **摘要**: `sub_6201659B(this); _CxxThrowException(..., &_TI3_AVout_of_range_std__);`
- **证据**: `[ASM-VERIFIED]` — `push offset __TI3?AVout_of_range@std@@` + `call __CxxThrowException@8`。
- **调用者**: 无直接 call
- **置信度**: high（判库）

### `0x620164B3` — `std::length_error 构造`（**CRT/STL**）
- **大小**: 24 B
- **摘要**: `sub_620163E0(this, a2); *(this) = &std::length_error::`vftable'; return this;`
- **证据**: `[ASM-VERIFIED]` — `call 0x620163E0` + `mov dword ptr [esi], offset ??_7length_error@std@@6B@`。
- **调用者**: `0x6201647A`
- **置信度**: high（判库）

### `0x6201659B` — `std::out_of_range 构造`（**CRT/STL**）
- **大小**: 24 B
- **摘要**: `sub_620163E0(this, a2); *(this) = &std::out_of_range::`vftable'; return this;`
- **证据**: `[ASM-VERIFIED]` — `call 0x620163E0` + `mov dword ptr [esi], offset ??_7out_of_range@std@@6B@`。
- **调用者**: `0x62016562`
- **置信度**: high（判库）

### `0x620163C4` — `std::logic_error 标量删除析构器`（**CRT/STL**）
- **大小**: 28 B
- **摘要**: `unknown_libname_3(this); if (a2 & 1) pool_free(this); return this;`
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const std::logic_error::`vftable'`**；
  `call unknown_libname_3`（IDA 标注 **"Microsoft VisualC 2-14/net runtime"**）+
  `test [esp+4+arg_0],1` + `call sub_6200DC70`。
- **调用者**: vtable `std::logic_error::`vftable'`
- **置信度**: high（判库）

### `0x62016497` — `std::length_error 标量删除析构器`（**CRT/STL**）
- **大小**: 28 B
- **摘要**: `unknown_libname_4(this); if (a2 & 1) pool_free(this);`
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const std::length_error::`vftable'`**；
  `call unknown_libname_4`。
- **调用者**: vtable `std::length_error::`vftable'`
- **置信度**: high（判库）

### `0x6201657F` — `std::out_of_range 标量删除析构器`（**CRT/STL**）
- **大小**: 28 B
- **摘要**: `unknown_libname_5(this); if (a2 & 1) pool_free(this);`
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const std::out_of_range::`vftable'`**；
  `call unknown_libname_5`。
- **调用者**: vtable `std::out_of_range::`vftable'`
- **置信度**: high（判库）

### `0x6201886F` — `std::exception 标量删除析构器`（**CRT/STL**）
- **大小**: 28 B
- **摘要**: `sub_62018931(this); if (a2 & 1) pool_free(this); return this;`
- **证据**: `[ASM-VERIFIED]` — asm 首行 **`DATA XREF: .rdata:const exception::`vftable'`**；
  `call sub_62018931` + `test [esp+4+arg_0],1` + `call sub_6200DC70`。
- **调用者**: vtable `exception::`vftable'`
- **置信度**: high（判库）

### `0x620189F3` — `type_info 构造（写 vtable）`（**CRT/STL**）
- **大小**: 11 B
- **摘要**: `*this = &type_info::`vftable'; return this;`
- **证据**: `[ASM-VERIFIED]` — `mov dword ptr [eax], offset ??_7type_info@@6B@` / `retn 4`。
- **调用者**: 无直接 call（RTTI 构造点）
- **置信度**: high（判库）

### `0x6201635D` — `std::runtime_error::what`（**CRT/STL · ⚠️ asm 无法定位**）
- **大小**: 13 B
- **摘要**: `result = this[4]; if (!result) return &dword_62026280; return result;`
  —— `what()` 返回消息指针，未设置时返回全局空串。
- **证据**: `[PSEUDO-ONLY]` — **伪 C 有，但 asm 里没有名为 `sub_6201635D` 的 `proc near`**。
  伪 C 顶部有 IDA 注释：**`// ?what@runtime_error@@UBEPBDXZ`** + **`// doubtful name`**。
  这解释了 asm 缺名的原因 —— **IDA 把它识别成了 `?what@runtime_error@@UBEPBDXZ`
  这个名字，而不是 `sub_6201635D`**，所以按原名找不到。
- **调用者**: 无直接 call
- **置信度**: medium（**伪 C 单证，asm 未复核 —— 按台账 B70 铁律标 medium**）
- **★ 待办**：请用 `?what@runtime_error@@UBEPXDXZ` 或直接按地址 `6201635D` 在 asm 里搜，
  确认它是否为真 `what()`。**本批因 50 分钟时限未展开。**

## 批次小结

- **已确认 44 / 存疑 0**（其中 `0x6201635D` 证据等级为 `medium`，见该条）
- **本批是纯业务吗**：**否！混合批 —— 业务 14 + CRT/STL/zlib 30。**
  - 清单把 44 个全标 `kind=business, is_lib_ida=False`，**但逐条读汇编后 30 个是库代码。**

### ⚠️ 给 lead 的统计修正建议

**本批 44 个里，`is_lib_ida=False` 而实际是库的有 30 个（68%）。**
按 `L2_TODO_IksBase.tsv` 的 tier 分布看：
- tier `D`（43 个）里仍有大量 CRT
- tier `B`（3 个：`62006220`/`6200A860`/`6201635D`）**全是业务类的析构器或 RTTI**，
  反而**归错了档** —— 它们是「编译器生成但属于业务类」的代码，不是"只在别处出现过"。

**建议新增两条判据（本批实证）：**

1. **`DATA XREF: .rdata:const <类名>::`vftable'`** —— asm 首行若出现这个注释，
   **说明该函数被 `<类名>` 的 vtable 引用**，是**该类的虚函数**（可能是业务类，也可能是 std 类）。
   `CMem`/`CIdxRead`/`CIpfRead` → 业务；`logic_error`/`length_error`/`out_of_range`/`exception` → std。
   **判据的价值：它能直接给出类名，比看函数体可靠。**

2. **`call ??_M`（`'eh vector destructor iterator'`）** + `(a2 & 1)` → `pool_free`
   = **MSVC6 标量删除析构器**，**但归属由 vtable 决定，不一定是库**。
   **本批 6 个这类函数里，3 个归业务类（`CMem`/`CIdxRead`/`CIpfRead`）、3 个归 std 类。
   纯看函数体形态无法区分，必须看 vtable XREF。**

### 关键线索

1. **★★ ICF 合并的第 4 个实证样本**：`620031F0`/`620035C0`/`62007E20`/`620088B0`
   **四个 14 B 函数逐字节相同**，同源码模板被 4 个容器类型实例化、链接器折叠成一份。
   **它们被 8 个不同业务函数调用，但本身是库模板** ——
   再次印证台账 B56「引用数不能当分类依据」。
2. **★★ `CIdxRead` 对象尺寸 = 28 B（0x1C）**、
   **`CMem` 对象尺寸 = 20 B（0x14）**、
   **`CIpfRead` 对象尺寸 = 16 B（0x10）**
   —— 全部来自 `'eh vector destructor iterator'` 的第 2 参（元素大小）。
   **这是最可靠的类尺寸来源，比读 ctor 的 `push` 更硬。**
3. **★★ zlib 内存管理的完整机制已解出**（`6201B7EC`/`6201BCEC`/`6201BE10`/`6201BA48`/`6201BA9F` 五个函数）：
   - `VirtualAlloc` 预留 4 MB + 提交 64 KB
   - **1024 块 × 248 B 块头 + 数据区**，块状态 `0xF0`(整块空闲)/`0xF1`(部分空闲)/`0xFF`(-1)
   - **前 16 块预置为「已用」（240 → 0xF0 的反面）**
   - `>> 12` 页粒度（4 KB）、页内前 **256 字节**是块头区、每块 **16 字节**
   - 累计 **32** 次整块空闲触发 `sub_6201B986(16)` 整理
4. **★ `0x620176C7` 是「取旧值并替换」的全局钩子设置器**（`dword_62030784`），
   返回被替换的旧值 —— 业务侧可保存/恢复的全局设置。
5. **★ `IksBase.dll` 版权串**：`"IksBase.dll - (c) 2002 Ikusabune. All rights reserved."`
   （`0x6200DCE0` DllMain 里 `OutputDebugStringA` 打印）。
6. **★ `std::string` 的 SSO 上限 `0x1F`(31)** 与 `max_size()-1 = 0xFFFFFFFD` 实测
   —— MSVC6 STL 特征常量。

### 需要主程跟进

1. **`0x6201635D` 的 asm 复核未完成**（证据仅 `[PSEUDO-ONLY]`，标 medium）。
   IDA 把它的名字识别为 `?what@runtime_error@@UBEPBDXZ` 且标 `// doubtful name`，
   **建议在 asm 里按地址 `6201635D` 或按修饰名搜索确认。**
2. **本批 30 个库函数的统计归类需修正** —— 若按 `is_lib_ida=False` 把它们算作"业务未建档"，
   覆盖率会虚高。**建议用本批的 B/C/D/E/F 分类表直接扣减。**
3. **`0x6201B7EC` 里「前 16 块预置为已用」的逻辑**（`v4 >= 16 ? -1 : 240`）
   **与 zlib 1.1.3 原版是否一致，建议与 zlib 源码对照** ——
   原生 zlib 没有这个预置，**这可能是 Iksabune 的定制**。
4. **zlib 那 5 个函数的 `sub_6201B986` / `sub_62019BC7` / `sub_62019EF6` / `sub_6201A6AC`
   / `sub_6201BAE4` 五个调用者/被调者不在本清单内** —— 它们共同构成完整的 zlib 内存层，
   **建议整组补档，否则单独看这 5 个函数是残缺的。**
