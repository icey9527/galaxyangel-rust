# IksBase — 函数摘要（Stage 1-A 基线）

> 自动生成：每个函数一句话。`certain`=有符号名可直接读，`evidence`=有字符串/虚表线索，`opaque`=待 Stage 1-B 深挖。

## 置信度分布

| 置信度 | 数量 |
|---|---:|
| `verified` | 200 |
| `library` | 567 |
| `thunk` | 132 |
| `opaque` | 17 |
| `certain` | 7 |
| `evidence` | 2 |

## 函数摘要

| VA | 大小 | 现名 | 摘要 | 置信 |
|---|---:|---|---|---|
| `0x62001000` | 38 | `??0CIdxRead@@QAE@XZ` | 默认构造。清 `+4`..`+0x18` 六个 dword，装 vftable，**调用 `InstallIPFProc()` 注册 IPF 的 MMIO IOProc**。 | verified |
| `0x62001050` | 84 | `sub_62001050` | 同结构，元素大小 **0x1C = 28 B**，析构函数 `CIdxRead::~CIdxRead`。 | verified |
| `0x620010B0` | 489 | `??0CIdxRead@@QAE@ABV0@@Z` | 深拷贝构造。复制 `+4`/`+8`/`+0xC`；`+0x18` 用 **`CMem` 拷贝构造（共享引用计数）**；`+0x10`/`+0x14` 两个 vector 各自 `sub_6200DBE0(n*size)` 深拷贝元素。 | verified |
| `0x620012A0` | 569 | `??4CIdxRead@@QAEAAV0@ABV0@@Z` | 赋值。与拷贝构造同构，先释放自身资源再逐项复制。 | verified |
| `0x620014E0` | 122 | `??1CIdxRead@@UAE@XZ` | 析构。重装 vftable → **`UnInstallIPFProc()`** → 虚调用释放 `+0x18` 的 `CMem`（`(**v2)(v2,1)`）→ 释放 `+0x10`、`+0x14` 两个 vector（先 `sub_6200DC70(begin)` 再释放头结构）。 | verified |
| `0x62001560` | 2315 | `?Open@CIdxRead@@QAEHPBD@Z` | **IPF 索引文件总解析器**。读取索引文件全文，用 `sub_62001EB0` 逐行切字段、`sub_62001E70` 算哈希，填充 `+0x10`/`+0x14` 两个 vector 与 `+0x18` 的 `CMem`。 | verified |
| `0x62001E70` | 62 | `sub_62001E70` | 对索引行字符串算 32 位哈希：滚动 `hash = c + (hash << 8)`，超 23 位则 `%= 0xFFF9D7`，末字节再叠一个"字符和"到高 8 位。 | verified |
| `0x62001EB0` | 289 | `sub_62001EB0` | 解析一行索引条目：`memset(out,0,0x1C)` 后，定位首字段，若行以 `'['`(0x5B) 开头则扫描到 `']'`(0x5D) 取下标段；否则按字段分隔继续。产出 `out+0x18` 等处共 7 个 dword。 | verified |
| `0x62001FE0` | 47 | `sub_62001FE0` | 位图查表判断字符是否为分隔符。`dword_62026234[c>>5] & (1 << (c & 0x1F))`，且排除 `c<=0`、`c==127`。 | verified |
| `0x62002010` | 66 | `sub_62002010` | 从当前位置用 `CharNextExA` 前进，直到遇到分隔符或到达上界。**MBCS 安全**（用 `CharNextExA` 而非 `++`）。 | verified |
| `0x62002060` | 64 | `sub_62002060` | 前进到 `'\n'`(0x0A) 之后一格；到上界返回 0。 | verified |
| `0x620020A0` | 47 | `sub_620020A0` | 把 `[a2, a3)` 区间的字节拷到 `a1` 并补 `'\0'`，返回写入结束后的指针。 | verified |
| `0x620020D0` | 234 | `sub_620020D0` | [库] CRT/STL 运行库代码（234B） | library |
| `0x620021C0` | 234 | `sub_620021C0` | [库] CRT/STL 运行库代码（234B） | library |
| `0x620022B0` | 398 | `?OpenFinalized@CIdxRead@@IAEHABVCMem@@@Z` | 从已解压到 `CMem` 的索引数据**直接构建**两个 vector（不经过文本解析）。按 `CMem` 内数据的布局：先读计数 `v4`，建 8 字节元素的表 A，再读计数 `v19`，建 24 字节元素的表 B。 | verified |
| `0x62002440` | 131 | `?Close@CIdxRead@@QAEXXZ` | 关闭。若 `bit0` 置位：虚删除 `+0x18` 的 `CMem` → 释放两个 vector → 最后清 `bit0`/`bit1`、`+0x0C`、`+4`。 | verified |
| `0x620024D0` | 239 | `?OpenSection@CIdxRead@@QBEHPBD@Z` | 定位到命名节。用**同一套自研哈希**（`v5 = c + (v5<<8)`，超 23 位模 `0xFFF9D7`）算节名键，再在 `+0x14` 的 vector 中二分/线性查找，命中则记入 `+0x0C` 并置 `bit1`。 | verified |
| `0x620025C0` | 230 | `?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z` | 按下标取字符串（内部实现）。先查 `+0x14` 表 A 拿偏移，再在 `+0x18` 的 `CMem` 数据里定位字符串。 | verified |
| `0x620026B0` | 111 | `?GetStrFromIdx@CIdxRead@@QBEHHPADK@Z` | 按下标取串并拷贝到调用者缓冲。带 `IsBadWritePtr` 与容量校验。 | verified |
| `0x62002720` | 271 | `?impl_GetStrFromKey@CIdxRead@@IBEPBDPBDPAK@Z` | 按字符串键查（内部实现）。**用自研哈希 `sub_62001E70(a2) | 0x80000000` 作为比较键**，在 `+0x10` 表 A 中查找。 | verified |
| `0x62002830` | 111 | `?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z` | 按键取串并拷到缓冲，同 `620026B0` 结构。 | verified |
| `0x620028A0` | 109 | `?GetIntFromIdx@CIdxRead@@QBEHH@Z` | 按下标取整数。取到字符串后 `strtol(..., 0)`（自动识别 0x 十六进制/0 八进制/十进制）；溢出时（`0x7FFFFFFF` 且 `errno==34`/`ERANGE`）改用 `strtoul`。 | verified |
| `0x62002910` | 109 | `?GetIntFromKey@CIdxRead@@QBEHPBD@Z` | 按键取整数，逻辑与 `GetIntFromIdx` 相同。 | verified |
| `0x62002980` | 19 | `sub_62002980` | `return this[1] ? (this[2] - this[1]) >> 3 : 0;` —— 8 B 元素 vector 的 `size()`。 | verified |
| `0x620029A0` | 222 | `sub_620029A0` | [库] CRT/STL 运行库代码（222B） | library |
| `0x62002A80` | 222 | `sub_62002A80` | [库] CRT/STL 运行库代码（222B） | library |
| `0x62002B60` | 588 | `sub_62002B60` | 元素 **8 字节**版本。用 `>> 3` 直接算个数（8 是 2 的幂，无需魔数）。 | verified |
| `0x62002DB0` | 3 | `nullsub_1` | [跳板] 转发到目标函数（3B） | thunk |
| `0x62002DC0` | 52 | `sub_62002DC0` | **8 字节元素的区间拷贝**。 | verified |
| `0x62002E00` | 33 | `sub_62002E00` | `return this[1] ? (this[2] - this[1]) / 24 : 0;` —— 24 B 元素 vector 的 `size()`。 | verified |
| `0x62002E30` | 829 | `sub_62002E30` | **元素 24 字节的 `std::vector` 批量插入**。 | verified |
| `0x62003170` | 12 | `?Is@CIdxRead@@IBEKK@Z` | `return a2 & (this+8)` —— 位域查询。 | verified |
| `0x62003180` | 15 | `?Set@CIdxRead@@IBEXK@Z` | `*(this+8) |= a2`。 | verified |
| `0x62003190` | 40 | `sub_62003190` | [库] CRT/STL 运行库代码（40B） | library |
| `0x620031C0` | 17 | `?Reset@CIdxRead@@IBEXK@Z` | `*(this+8) &= ~a2`。 | verified |
| `0x620031E0` | 10 | `?SetLastError@CIdxRead@@IBEXK@Z` | `*(this+4) = a2`。 | verified |
| `0x620031F0` | 14 | `sub_620031F0` | `*a2 = *this[1];` —— 取 `vector`/容器首元素到输出参数。返回 `a2`。 | verified |
| `0x62003200` | 8 | `?ResetLastError@CIdxRead@@IBEXXZ` | `*(this+4) = 0`。 | verified |
| `0x62003210` | 4 | `?GetLastError@CIdxRead@@QBEKXZ` | `return *(this+4)`。 | verified |
| `0x62003220` | 18 | `?CloseSection@CIdxRead@@QBEXXZ` | 关闭当前节：清 `bit1` 与 `+0x0C`。 | verified |
| `0x62003240` | 28 | `?GetStrFromIdx@CIdxRead@@QBEPBDH@Z` | 直接返回内部指针（不拷贝，不校验）。 | verified |
| `0x62003260` | 574 | `sub_62003260` | [库] CRT/STL 运行库代码（574B） | library |
| `0x620034A0` | 28 | `?GetStrFromKey@CIdxRead@@QBEPBDPBD@Z` | 直接返回内部指针，转调 `impl_GetStrFromKey`。 | verified |
| `0x620034C0` | 10 | `?SetLastError@CIpfRead@@IAEXK@Z` | 写状态字。`this->m_status = a2`。 | verified |
| `0x620034D0` | 8 | `?ResetLastError@CIpfRead@@IAEXXZ` | `*((_DWORD*)this + 1) = 0;` —— **把 `CIpfRead+0x04` 清零**，即清除最后的错误码。 | verified |
| `0x620034E0` | 4 | `?GetLastError@CIpfRead@@QAEKXZ` | 返回 `this->m_status`（`+4`）。 | verified |
| `0x620034F0` | 8 | `??_FCIpfRead@@QAEXXZ` | [跳板] 转发到目标函数（8B） | thunk |
| `0x62003500` | 14 | `??0CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | 临界区封装构造。`InitializeCriticalSection(this)`，返回 `this`。 | verified |
| `0x62003510` | 8 | `??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | 临界区包装类析构，直接转调 `DeleteCriticalSection`。 | verified |
| `0x62003520` | 22 | `??4CRITICAL_SECTIONEX@AdmCMem@@QAEAAU01@ABU01@@Z` | 临界区按值拷贝。`rep movsd` 搬 **6 个 dword = 0x18 字节**，返回 `this`。 | verified |
| `0x62003540` | 10 | `?SetLastError@CMem@@AAEXK@Z` | 写 `CMem::m_nLastError`（`+4`）。 | verified |
| `0x62003550` | 8 | `?ResetLastError@CMem@@AAEXXZ` | 清零 `CMem::m_nLastError`。 | verified |
| `0x62003560` | 4 | `?GetPtr@CMem@@QBEPAXXZ` | 返回 `CMem::m_pPtr`（`+0xC`）。 | verified |
| `0x62003570` | 4 | `?GetSize@CMem@@QBEIXZ` | 返回 `CMem::m_nSize`（`+0x10`）。 | verified |
| `0x62003580` | 4 | `?GetLastError@CMem@@QBEKXZ` | 返回 `CMem::m_nLastError`（`+4`）。 | verified |
| `0x62003590` | 40 | `sub_62003590` | [库] CRT/STL 运行库代码（40B） | library |
| `0x620035C0` | 14 | `sub_620035C0` | 与 `0x620031F0` **逐字节相同**：`*a2 = *this[1];` | verified |
| `0x620035D0` | 613 | `sub_620035D0` | [库] CRT/STL 运行库代码（613B） | library |
| `0x62003840` | 1021 | `sub_62003840` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x62003C40` | 59 | `sub_62003C40` | [库] CRT/STL 运行库代码（59B） | library |
| `0x62003C80` | 145 | `sub_62003C80` | [库] CRT/STL 运行库代码（145B） | library |
| `0x62003D20` | 613 | `sub_62003D20` | [库] CRT/STL 运行库代码（613B） | library |
| `0x62003F90` | 1021 | `sub_62003F90` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x62004390` | 59 | `sub_62004390` | [库] CRT/STL 运行库代码（59B） | library |
| `0x620043D0` | 145 | `sub_620043D0` | [库] CRT/STL 运行库代码（145B） | library |
| `0x62004470` | 625 | `sub_62004470` | [库] CRT/STL 运行库代码（625B） | library |
| `0x620046F0` | 86 | `sub_620046F0` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62004750` | 82 | `sub_62004750` | [库] CRT/STL 运行库代码（82B） | library |
| `0x620047B0` | 86 | `sub_620047B0` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62004810` | 27 | `sub_62004810` | `result = pool_alloc(0x18)`（24 B 节点）；写 `result+4 = a1`、`result+20 = a2`。 | verified |
| `0x62004830` | 81 | `sub_62004830` | [库] CRT/STL 运行库代码（81B） | library |
| `0x62004890` | 82 | `sub_62004890` | [库] CRT/STL 运行库代码（82B） | library |
| `0x620048F0` | 86 | `sub_620048F0` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62004950` | 27 | `sub_62004950` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x62004970` | 81 | `sub_62004970` | [库] CRT/STL 运行库代码（81B） | library |
| `0x620049D0` | 67 | `sub_620049D0` | [库] CRT/STL 运行库代码（67B） | library |
| `0x62004A20` | 67 | `sub_62004A20` | [库] CRT/STL 运行库代码（67B） | library |
| `0x62004A70` | 23 | `sub_62004A70` | 薄封装；被 2 处调用 | opaque |
| `0x62004A90` | 24 | `sub_62004A90` | 薄封装；被 2 处调用 | opaque |
| `0x62004AB0` | 23 | `sub_62004AB0` | `if (a1) { a1[0] = a2[0]; a1[1] = a2[1]; } return a1;` —— 8 字节二元组赋值。 | verified |
| `0x62004AD0` | 24 | `sub_62004AD0` | `if (a1) qmemcpy(a1, a2, 0x18);` —— 24 字节整块拷贝（带空指针保护）。 | verified |
| `0x62004AF0` | 34 | `sub_62004AF0` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x62004B20` | 432 | `sub_62004B20` | 调用 7 个内部函数；被 1 处调用 | opaque |
| `0x62004CD0` | 758 | `sub_62004CD0` | **元素 24 字节，但第 4 参是 `const void *a4`（单个元素源，非区间）** —— | verified |
| `0x62004FD0` | 43 | `sub_62004FD0` | 被 1 处调用 | opaque |
| `0x62005000` | 201 | `sub_62005000` | 被 3 处调用 | opaque |
| `0x620050D0` | 367 | `sub_620050D0` | **二分查找**。`v5 = (a3-a2)/24` 为区间元素数，循环取 `v5/2` 中点做 | verified |
| `0x62005240` | 112 | `?MakeFileID@AdmIpfRead@@YAKPBD@Z` | AdmIpfRead::MakeFileID | certain |
| `0x620052B0` | 378 | `sub_620052B0` | 打开 IPF 文件，读 8 字节头，**校验 FOURCC 是否为 `"IPF "`**，然后把 `12 * count` 字节的文件表读入 vector。 | verified |
| `0x62005440` | 295 | `sub_62005440` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x62005570` | 306 | `sub_62005570` | [库] CRT/STL 运行库代码（306B） | library |
| `0x620056B0` | 234 | `sub_620056B0` | [库] CRT/STL 运行库代码（234B） | library |
| `0x620057A0` | 323 | `sub_620057A0` | [库] CRT/STL 运行库代码（323B） | library |
| `0x620058F0` | 104 | `sub_620058F0` | 调用 4 个内部函数；被 2 处调用 | opaque |
| `0x62005960` | 8 | `sub_62005960` | [跳板] 转发到目标函数（8B） | thunk |
| `0x62005970` | 78 | `sub_62005970` | 调用 1 个内部函数；被 5 处调用 | opaque |
| `0x620059C0` | 22 | `sub_620059C0` | 薄封装；调用 CloseHandle（事件/同步对象操作）；被 2 处调用 | evidence |
| `0x620059E0` | 55 | `sub_620059E0` | 极简文件打开封装，句柄存 `this[1]`。 | verified |
| `0x62005A20` | 45 | `sub_62005A20` | 被 1 处调用 | opaque |
| `0x62005A50` | 39 | `sub_62005A50` | 释放一个条目：清 `a2[1]`/`a2[7]`/`a2[0]`/`a2[9]`（`+4/+0x1C/+0/+0x24`）， | verified |
| `0x62005A80` | 278 | `sub_62005A80` | [库] CRT/STL 运行库代码（278B） | library |
| `0x62005BA0` | 227 | `sub_62005BA0` | 调用 5 个内部函数；被 1 处调用 | opaque |
| `0x62005C90` | 459 | `sub_62005C90` | 调用 6 个内部函数；被 1 处调用 | opaque |
| `0x62005E60` | 230 | `sub_62005E60` | 调用 wsprintfA；调用 5 个内部函数；被 2 处调用 | evidence |
| `0x62005F50` | 108 | `sub_62005F50` | 调用 5 个内部函数；被 1 处调用 | opaque |
| `0x62005FC0` | 113 | `sub_62005FC0` | [库] CRT/STL 运行库代码（113B） | library |
| `0x62006040` | 35 | `sub_62006040` | 调用 2 个内部函数；被 1 处调用 | opaque |
| `0x62006070` | 115 | `sub_62006070` | [库] CRT/STL 运行库代码（115B） | library |
| `0x620060F0` | 105 | `sub_620060F0` | ★ **归档内文件指针定位**，返回 HRESULT 风格的负错误码。 | verified |
| `0x62006160` | 151 | `??0CIpfRead@@QAE@PBD@Z` | IPF 读取器构造。清 `+4/+8/+0C`，装 vftable，按 `ms_ref` 引用计数懒初始化全局临界区，加锁；若传入文件名则直接 `OpenIPF`。 | verified |
| `0x62006220` | 84 | `sub_62006220` | `(a2 & 2)` → `'eh vector destructor iterator'(this, 0x10, *(this-4), CIpfRead::~CIpfRead)`， | verified |
| `0x62006280` | 127 | `??1CIpfRead@@UAE@XZ` | 析构。重装 vftable 后加锁 `CloseIPF`，再 `InterlockedDecrement(ms_ref)`，减到 0 时再减一次并 `DeleteCriticalSection`。 | verified |
| `0x62006300` | 252 | `?OpenIPF@CIpfRead@@QAEHPBD@Z` | 打开 IPF 归档。加锁 → 若已有句柄先 `CloseIPF` → 内存池分配 `0x10` 字节目录对象 → 分配 `0x30` 字节并 `sub_62005A80` 构造数据流对象 → `sub_620052B0` 打开文件+解析头 → `sub_62005C90` 建索引 → 失败写 `ms_status` 返回 0，成功返回 1。 | verified |
| `0x62006400` | 153 | `?CloseIPF@CIpfRead@@QAEHXZ` | 关闭归档，两级释放。先释放 `+0xC` 数据流（`sub_62005BA0` 收尾 + 池释放）并清零；再释放 `+8` 目录索引（先池释放其 `+4` 子指针，再把 `+4/+8/+0xC` 清零，最后池释放对象本身）并清零。 | verified |
| `0x620064A0` | 167 | `?OpenInternalFile@CIpfRead@@QAEPAUtagInternalFile@AdmIpfRead@@PBD@Z` | 在归档内按文件名打开成员。加锁 → `sub_62005440` 用 `MakeFileID` 做**二分查找**（`imul` 幻数 `0x2AAAAAAB` 除以 12 = 每项 12 字节的排序数组）定位目录项 → `sub_62005E60` 建立成员读写上下文并回填 out 参数 → 成功返回 `tagInternalFile*`；查找失败写 `ms_status = 0xF1FFFFFF`（`-234881025`）返回 NULL。 | verified |
| `0x62006550` | 108 | `?CloseInternalFile@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@@Z` | 关闭归档内成员文件。加锁 → `sub_62005F50` 从成员表摘除并释放 → 返回码存 `m_status` → 返回 `(status == 0)`。 | verified |
| `0x620065C0` | 103 | `?LockInternalFile@CIpfRead@@QAEPAXPAUtagInternalFile@AdmIpfRead@@PAH@Z` | 把成员**整块读进内存**（"lock"=驻留）。加锁 → `sub_62005FC0`：引用计数 `[esi]` 自增，若由 0 变 1 则 `SetFilePointer` 归位、`CMem::Alloc(entry->size)` 分配整块、`ReadFile` 一次读完，并把 out 参数写为 `entry->size`；返回驻留缓冲指针。 | verified |
| `0x62006630` | 94 | `?UnlockInternalFile@CIpfRead@@QAEXPAUtagInternalFile@AdmIpfRead@@@Z` | 释放上一步的驻留块。加锁 → `sub_62006040` 把 `[esi]` 引用计数减一，减到 0 时释放缓冲并把成员上下文复位。返回 void。 | verified |
| `0x62006690` | 123 | `?ReadInternalFile@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@PAXKPAK@Z` | 从成员当前游标读一段。加锁 → `sub_62006070`：`SetFilePointer(hFile, streamBase + cursor)`，长度取 `min(请求, entry->size − cursor)`，`ReadFile` 后推进游标，返回码写 `ms_status`；本函数返回 `(status == 0)`。 | verified |
| `0x62006710` | 118 | `?SetInternalFilePointer@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@HH@Z` | 定位成员读写游标。加锁 → 三参转调 `sub_620060F0(m_pReader, file, offset, origin)` → 返回码存 `m_status` → 返回 `(status == 0)`。 | verified |
| `0x62006790` | 62 | `?GetInternalFileSize@CIpfRead@@QAEKPAUtagInternalFile@AdmIpfRead@@@Z` | 取成员原始大小。加锁 → 空指针返回 0，否则读 `(*[a2+0x20])+8` 即 `tagFileEntry.size`。 | verified |
| `0x620067D0` | 59 | `?GetInternalFilePointer@CIpfRead@@QAEJPAUtagInternalFile@AdmIpfRead@@@Z` | 取成员当前游标。加锁 → 空指针返回 0，否则返回 `a2+0x1C`。 | verified |
| `0x62006810` | 60 | `?EnumEntry@CIpfRead@@IAEPAUtagFileEntry@AdmIpfRead@@I@Z` | ★ **按索引取文件条目**，越界返回 `0`。 | verified |
| `0x62006850` | 41 | `?GetNumFileEntry@CIpfRead@@IAEIXZ` | ★ **归档内文件数量**。 | verified |
| `0x62006880` | 84 | `?InstallIPFProc@@YAHXZ` | 向 MMIO 子系统注册 IPF 两个扩展名。按 `Addend` 引用计数懒注册：首次注册 `'IPFE'`（`0x20465049`）与 `'PAK '`（`0x204B4150`），flags `0x10010000`；任一失败返回 0，否则 1。 | verified |
| `0x620068E0` | 445 | `?UnInstallIPFProc@@YAXXZ` | 反注册 IPF 并拆掉全局归档缓存。引用计数归零后：懒建全局 `std::map` 缓存 → 遍历所有缓存的 `CIpfRead*`，逐个「收尾子对象（`sub_62007740`）→ `~CIpfRead` → 池释放」→ 清空 map → `mmioInstallIOProcA(.., NULL, 0x20000)` 卸载两个扩展名 → 再按第二层引用计数释放 map 本体（`_Lockit` 保护下取 `dword_62030620` 全局块并释放）。 | verified |
| `0x62006AA0` | 193 | `pIOProc` | 调用 7 个内部函数；无内部调用者（入口/回调/导出） | opaque |
| `0x62006B70` | 994 | `sub_62006B70` | [库] CRT/STL 运行库代码（994B） | library |
| `0x62006F60` | 147 | `sub_62006F60` | ★ **关闭：按「是否有内存缓冲」两条路径释放**。 | verified |
| `0x62007000` | 620 | `sub_62007000` | [库] CRT/STL 运行库代码（620B） | library |
| `0x62007270` | 5 | `j_??1CMem@@UAE@XZ` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62007280` | 166 | `sub_62007280` | ★ **读取整个文件内容到 `CMem`**（`MMIO_EXISTS` 的实际语义其实是「取出内容」）。 | verified |
| `0x62007330` | 213 | `sub_62007330` | ★ **打开：从归档取出文件内容到内存**。 | verified |
| `0x62007410` | 169 | `sub_62007410` | ★ **定位**，同样两条路径，`a3` = `SEEK_SET/CUR/END`。 | verified |
| `0x620074C0` | 63 | `sub_620074C0` | [库] CRT/STL 运行库代码（63B） | library |
| `0x62007500` | 70 | `sub_62007500` | 从全路径里切出「目录部分 + 文件名」。拷贝到出参后找 `'+'`(0x2B) 并在此截断，返回其后的指针。 | verified |
| `0x62007550` | 357 | `?LoadToCMem@@YAKPBDPAVCMem@@@Z` | **把一个文件整个装进 `CMem`，若首字节是 `'Z'` 则当作 zlib 流解压后再装**。走 Win32 MMIO 而非裸 `CreateFile`：`mmioOpenA` → 先发 `MMIOM_` 私有消息 `0x8001`（若归档缓存里已有该成员则直接拷贝、跳过读盘）→ `mmioSeek` 取长度 → `CMem::Alloc` 分配 → `mmioRead` 读满 → 判 `'Z'` 决定是否 `ZUncompressMem2CMem` → 结果覆盖到出参 `CMem`。 | verified |
| `0x620076D0` | 62 | `??1?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAE@XZ` | [库] CRT/STL 运行库代码（62B） | library |
| `0x62007740` | 222 | `sub_62007740` | [库] CRT/STL 运行库代码（222B） | library |
| `0x62007820` | 279 | `sub_62007820` | `if (*(this+8) < a2) std::_Xran();` 然后处理引用计数、 | verified |
| `0x62007940` | 17 | `?_Eos@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEXI@Z` | [库] CRT/STL 运行库代码（17B） | library |
| `0x62007960` | 282 | `sub_62007960` | `std::string` 的容量管理。`this[1]` = `_Ptr`，`*(v4-1)` = **引用计数/容量字节**； | verified |
| `0x62007A80` | 72 | `?_Tidy@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEX_N@Z` | [库] CRT/STL 运行库代码（72B） | library |
| `0x62007AE0` | 816 | `sub_62007AE0` | 元素 **12 字节**版本。与 `0x62002E30` 同构，但拷贝用**逐字段赋值** | verified |
| `0x62007E10` | 3 | `nullsub_2` | [跳板] 转发到目标函数（3B） | thunk |
| `0x62007E20` | 14 | `sub_62007E20` | 与 `0x620031F0` **逐字节相同**。 | verified |
| `0x62007E30` | 1021 | `sub_62007E30` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x62008230` | 40 | `sub_62008230` | [库] CRT/STL 运行库代码（40B） | library |
| `0x62008260` | 577 | `sub_62008260` | [库] CRT/STL 运行库代码（577B） | library |
| `0x620084B0` | 1021 | `sub_620084B0` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x620088B0` | 14 | `sub_620088B0` | 与 `0x620031F0` **逐字节相同**。 | verified |
| `0x620088C0` | 574 | `sub_620088C0` | [库] CRT/STL 运行库代码（574B） | library |
| `0x62008B00` | 1021 | `sub_62008B00` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x62008F00` | 104 | `sub_62008F00` | [库] CRT/STL 运行库代码（104B） | library |
| `0x62008F70` | 67 | `sub_62008F70` | [库] CRT/STL 运行库代码（67B） | library |
| `0x62008FC0` | 156 | `sub_62008FC0` | `std::string` 的 `assign(const void*, size_t)`。 | verified |
| `0x62009060` | 264 | `sub_62009060` | **`std::string` 扩容/重分配的实际执行者**。被 `62007820`(erase)/`62007960`(reserve)/ | verified |
| `0x62009170` | 59 | `sub_62009170` | [库] CRT/STL 运行库代码（59B） | library |
| `0x620091B0` | 613 | `sub_620091B0` | [库] CRT/STL 运行库代码（613B） | library |
| `0x62009420` | 61 | `sub_62009420` | [库] CRT/STL 运行库代码（61B） | library |
| `0x62009460` | 59 | `sub_62009460` | [库] CRT/STL 运行库代码（59B） | library |
| `0x620094A0` | 145 | `sub_620094A0` | [库] CRT/STL 运行库代码（145B） | library |
| `0x62009540` | 614 | `sub_62009540` | [库] CRT/STL 运行库代码（614B） | library |
| `0x620097B0` | 82 | `sub_620097B0` | [库] CRT/STL 运行库代码（82B） | library |
| `0x62009810` | 86 | `sub_62009810` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62009870` | 206 | `sub_62009870` | [库] CRT/STL 运行库代码（206B） | library |
| `0x62009940` | 613 | `sub_62009940` | [库] CRT/STL 运行库代码（613B） | library |
| `0x62009BB0` | 82 | `sub_62009BB0` | [库] CRT/STL 运行库代码（82B） | library |
| `0x62009C10` | 25 | `sub_62009C10` | [库] CRT/STL 运行库代码（25B） | library |
| `0x62009C30` | 86 | `sub_62009C30` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62009C90` | 45 | `sub_62009C90` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62009CC0` | 81 | `sub_62009CC0` | [库] CRT/STL 运行库代码（81B） | library |
| `0x62009D20` | 27 | `sub_62009D20` | 分配 0x1C 字节 `_Tree` 结点。池分配 → 写 `[1]`=parent、`[5]`=0（红黑标志）→ 头尾自环。 | verified |
| `0x62009D40` | 81 | `sub_62009D40` | 初始化 `_Tree` 头：`dword_62030630` 哨兵懒创建 + `_Lockit` 保护 + `dword_62030620` 计数。与 `0x6200A3A0` 是**不同哨兵的两套**（此用 `0x62030630`+`0x62030620`）。 | verified |
| `0x62009DA0` | 59 | `sub_62009DA0` | [库] CRT/STL 运行库代码（59B） | library |
| `0x62009DE0` | 27 | `sub_62009DE0` | 分配 0x18 字节结点（比 `0x62009D20` 少 4 字节），写 `[1]`、`[5]`。 | verified |
| `0x62009E00` | 81 | `sub_62009E00` | [库] CRT/STL 运行库代码（81B） | library |
| `0x62009E60` | 67 | `sub_62009E60` | 把 `_Tree` 迭代器夹到合法范围（`_Nil` 时退回头结点）。`dword_6203061C`。 | verified |
| `0x62009EB0` | 67 | `sub_62009EB0` | 与 `0x62009D40` 同构的另一套初始化（`S30,S20,_Lockit,pool` 四项全中）。 | verified |
| `0x62009F00` | 317 | `sub_62009F00` | [库] CRT/STL 运行库代码（317B） | library |
| `0x6200A080` | 58 | `sub_6200A080` | 以 key 在 `_Tree` 中下探，返回命中结点或哨兵。 | verified |
| `0x6200A0C0` | 17 | `sub_6200A0C0` | 返回 `_Tree` 最左结点（`begin()` 的实现核心）。 | verified |
| `0x6200A0E0` | 29 | `sub_6200A0E0` | 返回 `_Tree` 最右结点。 | verified |
| `0x6200A100` | 23 | `sub_6200A100` | `_Tree` 迭代器合法性判定（`S20` + `_Lockit`）。 | verified |
| `0x6200A120` | 234 | `sub_6200A120` | [库] CRT/STL 运行库代码（234B） | library |
| `0x6200A210` | 168 | `sub_6200A210` | [库] CRT/STL 运行库代码（168B） | library |
| `0x6200A2C0` | 222 | `sub_6200A2C0` | [库] CRT/STL 运行库代码（222B） | library |
| `0x6200A3A0` | 40 | `sub_6200A3A0` | 在给定内存上就地初始化一个 `std::map` 壳：写三个字节位（`[0]`、`[1]`、`[8]`）后转 `sub_6200A3D0` 建哨兵与头结点。 | verified |
| `0x6200A3D0` | 145 | `sub_6200A3D0` | [库] CRT/STL 运行库代码（145B） | library |
| `0x6200A470` | 44 | `unknown_libname_1` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6200A4A0` | 1 | `nullsub_5` | [跳板] 转发到目标函数（1B） | thunk |
| `0x6200A4B0` | 116 | `?Open@CLog@@AAEJPBD@Z` | 打开日志文件。取 EXE 目录（`GetModuleFileNameA`）拼上文件名，`CreateFileA` 创建/截断，成功后 `SetEndOfFile` 清空。 | verified |
| `0x6200A530` | 67 | `sub_6200A530` | **完整伪 C 已读出，是"取模块路径并截断到目录"的工具函数**： | verified |
| `0x6200A580` | 30 | `?Close@CLog@@AAEJXZ` | 关日志文件。句柄非 `INVALID_HANDLE_VALUE` 时 `CloseHandle` 并复位为 `-1`；恒返回 0。 | verified |
| `0x6200A5A0` | 33 | `??0CLog@@QAE@XZ` | 日志器构造。仅按静态 `ms_ref` 做引用计数自增（初值 −1，首实例加到 0 时再补加一次），无成员初始化、无锁。 | verified |
| `0x6200A5D0` | 38 | `??1CLog@@QAE@XZ` | 日志器析构。`InterlockedDecrement(ms_ref)`，减到 0 再减一次并 `CLog::Close()` 关日志文件句柄。 | verified |
| `0x6200A600` | 30 | `?SetLogFileName@CLog@@QAEJPBD@Z` | 设置日志文件名（仅在尚未打开时）。若已有句柄返回 `0x0F1210201`（`-249495039`，已在用错误）；否则转 `CLog::Open(a2)`。 | verified |
| `0x6200A620` | 86 | `?Logging@CLog@@QAEJPBD@Z` | 写日志。若句柄无效则先尝试 `CLog::Open(appstate.log)`；然后格式化并写。 | verified |
| `0x6200A680` | 18 | `?Flush@CLog@@SAXXZ` | 刷日志缓冲。句柄有效则 `FlushFileBuffers`。 | verified |
| `0x6200A6A0` | 5 | `sub_6200A6A0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6200A6B0` | 253 | `sub_6200A6B0` | [库] CRT/STL 运行库代码（253B） | library |
| `0x6200A7B0` | 10 | `sub_6200A7B0` | CRT 静态初始化桩：调 `sub_6200A7C0` 初始化，再 `atexit(sub_6200A7E0)` 注册析构。 | verified |
| `0x6200A7C0` | 12 | `sub_6200A7C0` | 12 字节极小函数，位于 `CLog` 区块（`6200A4B0` Open / `6200A530` 路径拼接 / `6200A620` Logging 之间）。 | verified |
| `0x6200A7E0` | 32 | `sub_6200A7E0` | [库] CRT/STL 运行库代码（32B） | library |
| `0x6200A800` | 62 | `??0CMem@@QAE@XZ` | 默认构造。清 `+4`/`+8`/`+0xC`/`+0x10`，装 vftable，`CMem::ms_cs` 下 `++ms_ref`。 | verified |
| `0x6200A860` | 84 | `sub_6200A860` | 同 `0x62006220` 结构，元素大小 **0x14 = 20 B**，析构函数 `CMem::~CMem`。 | verified |
| `0x6200A8C0` | 180 | `??0CMem@@QAE@ABV0@@Z` | **浅拷贝 + 记账表引用计数自增**。拷贝指针/大小，然后在 `CMem::ms_cs` 下把记账 map 中该指针对应的**计数值 `++`**。 | verified |
| `0x6200A980` | 173 | `??4CMem@@QAEAAV0@ABV0@@Z` | 赋值。自赋值保护 → **先 `Free` 自己的旧块** → 拷指针/大小 → 记账表引用计数 `++`。 | verified |
| `0x6200AA30` | 105 | `??1CMem@@UAE@XZ` | 析构。重装 vftable → `CMem::ms_cs` 下 `Free()` → `--ms_ref`。 | verified |
| `0x6200AAA0` | 249 | `?Alloc@CMem@@QAEPAXI@Z` | **`CMem` 的核心分配**。加 `CMem::ms_cs` → 调自研池 `sub_6200DBE0` 取块 → 记录指针与大小 → 维护 `CMem` 内的 `std::map<void*,long>` 记账表（经 `sub_6200B090`/`sub_6200B630` 系列）。 | verified |
| `0x6200ABA0` | 228 | `?Free@CMem@@QAEXXZ` | 释放。加锁 → 从记账 map 查出该指针 → 池释放 `sub_6200DC70` → 从 map 摘除 → 清 `CMem` 的 `+0xC`/`+0x10`。 | verified |
| `0x6200AC90` | 1021 | `sub_6200AC90` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x6200B090` | 574 | `sub_6200B090` | [库] CRT/STL 运行库代码（574B） | library |
| `0x6200B2D0` | 82 | `sub_6200B2D0` | [库] CRT/STL 运行库代码（82B） | library |
| `0x6200B330` | 86 | `sub_6200B330` | [库] CRT/STL 运行库代码（86B） | library |
| `0x6200B390` | 613 | `sub_6200B390` | [库] CRT/STL 运行库代码（613B） | library |
| `0x6200B600` | 45 | `sub_6200B600` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6200B630` | 27 | `sub_6200B630` | 为 `CMem::ms_pMan`（`std::map<void*,long>`）分配 0x18 字节结点，写 key(`a1`) 与 value(`a2`)。用 `dword_62030660` 哨兵。 | verified |
| `0x6200B650` | 81 | `sub_6200B650` | [库] CRT/STL 运行库代码（81B） | library |
| `0x6200B6B0` | 67 | `sub_6200B6B0` | [库] CRT/STL 运行库代码（67B） | library |
| `0x6200B700` | 23 | `sub_6200B700` | 释放 `ms_pMan` 的结点（`if (a1) ...`）。 | verified |
| `0x6200B720` | 302 | `sub_6200B720` | [库] CRT/STL 运行库代码（302B） | library |
| `0x6200B850` | 234 | `sub_6200B850` | [库] CRT/STL 运行库代码（234B） | library |
| `0x6200B940` | 428 | `sub_6200B940` | [库] CRT/STL 运行库代码（428B） | library |
| `0x6200BAF0` | 181 | `sub_6200BAF0` | **在临界区内启动计时器线程**。 | verified |
| `0x6200BBB0` | 29 | `StartAddress` | **`CMMTimer` 工作线程的线程体**。先 `sub_6200BBD0`（启动多媒体定时器），成功则进 `sub_6200BCC0`（等待+派发主循环），返回 0。 | verified |
| `0x6200BBD0` | 183 | `sub_6200BBD0` | 启动 Win32 多媒体定时器。`timeGetDevCaps` 取最小周期并夹紧 → `timeBeginPeriod` → `timeSetEvent(uDelay, uResolution, [this+0x18], 0, 0x11)`（`0x11 = TIME_PERIODIC|TIME_CALLBACK_EVENT_SET`，周期触发 `[this+0x18]` 那个事件）→ 记录 `[this+0x20] = timerId`、置 `[this+0x50] |= 1`（运行标志）。三个失败点各返回自有错误码。 | verified |
| `0x6200BC90` | 45 | `sub_6200BC90` | 若运行标志 `[this+0x50] & 1` 则 `timeKillEvent([this+0x20])` + `timeEndPeriod([this+0x28])`，全程持锁。与 `0x6200BBD0` 严格配对。 | verified |
| `0x6200BCC0` | 68 | `sub_6200BCC0` | 等待计时器线程结束。`WaitForMultipleObjects` 返回 0/1 分流： | verified |
| `0x6200BD10` | 317 | `sub_6200BD10` | **定时器到期扫描与派发**。持 `this` 的临界区锁，取当前时间（毫秒），遍历内部「到期时间 → 定时器事件」有序表，把 `deadline <= now` 的条目逐个触发：有窗口句柄则 `PostMessageA`，否则有事件句柄则 `SetEvent`，两者皆无则只置一次性标志；触发后按一次性标志决定「删除该条」还是「deadline += 周期」重排，直到遇到第一个 `deadline > now` 的条目停止。 | verified |
| `0x6200BE50` | 303 | `sub_6200BE50` | [库] CRT/STL 运行库代码（303B） | library |
| `0x6200BF80` | 265 | `sub_6200BF80` | [库] CRT/STL 运行库代码（265B） | library |
| `0x6200C090` | 207 | `sub_6200C090` | [库] CRT/STL 运行库代码（207B） | library |
| `0x6200C160` | 209 | `sub_6200C160` | [库] CRT/STL 运行库代码（209B） | library |
| `0x6200C240` | 196 | `sub_6200C240` | [库] CRT/STL 运行库代码（196B） | library |
| `0x6200C310` | 205 | `sub_6200C310` | [库] CRT/STL 运行库代码（205B） | library |
| `0x6200C3E0` | 195 | `??0CMMTimer@@QAE@XZ` | 构造。先分配 1 字节占位标记（`sub_6200DBE0(1)`），按全局引用计数 `dword_6202B2E0` 懒创建**全局单例定时器核心**（`sub_6200DBE0(0x54)` + `sub_6200B720` 初始化，存 `dword_6203066C`）；若该核心尚未运行则 `sub_6200BAF0` 启动其工作线程。 | verified |
| `0x6200C4B0` | 205 | `??0CMMTimer@@QAE@ABV0@@Z` | 拷贝构造。复制 `m_nLastError`，再分配一个 1 字节标记，同样按 `dword_6202B2E0` 引用计数懒创建/复用全局核心。 | verified |
| `0x6200C580` | 17 | `??4CMMTimer@@QAEAAV0@ABV0@@Z` | 赋值。仅当非自赋值时复制 `m_nLastError`（`+0` 一个 dword），**不触碰核心指针**。 | verified |
| `0x6200C5A0` | 81 | `??1CMMTimer@@QAE@XZ` | 析构。`InterlockedDecrement(dword_6202B2E0)` 归零时 → `sub_6200B940`（清理全局核心：停表/关线程/清事件表/删临界区）→ 池释放核心 → `dword_6203066C = 0`；随后池释放本对象的 1 字节标记。 | verified |
| `0x6200C600` | 59 | `?SetTimerEvent@CMMTimer@@QAEPAXPAUHWND__@@IIJKH@Z` | CMMTimer::SetTimerEvent | certain |
| `0x6200C640` | 39 | `?SetTimerEvent@CMMTimer@@QAEPAXKH@Z` | CMMTimer::SetTimerEvent | certain |
| `0x6200C670` | 51 | `?ResetEventTime@CMMTimer@@QAEHPAXK@Z` | CMMTimer::ResetEventTime | certain |
| `0x6200C6B0` | 46 | `?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z` | CMMTimer::DeleteTimerEvent | certain |
| `0x6200C6E0` | 25 | `?ForceSignalEvent@CMMTimer@@QAEXPAX@Z` | CMMTimer::ForceSignalEvent | certain |
| `0x6200C700` | 34 | `?GetEventHandle@CMMTimer@@QAEPAXPAX@Z` | CMMTimer::GetEventHandle | certain |
| `0x6200C730` | 14 | `sub_6200C730` | `*a2 = *this[1]` —— 把 `this[1]` 指向的值拷到 `a2`。 | verified |
| `0x6200C740` | 574 | `sub_6200C740` | [库] CRT/STL 运行库代码（574B） | library |
| `0x6200C980` | 1021 | `sub_6200C980` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x6200CD80` | 67 | `sub_6200CD80` | [库] CRT/STL 运行库代码（67B） | library |
| `0x6200CDD0` | 9 | `?SetLastError@CMMTimer@@AAEXK@Z` | `*this = a2`（错误码存对象 `+0`）。 | verified |
| `0x6200CDE0` | 7 | `?ResetLastError@CMMTimer@@AAEXXZ` | `*this = 0`。 | verified |
| `0x6200CDF0` | 3 | `?GetLastError@CMMTimer@@QBEKXZ` | `return *this`。 | verified |
| `0x6200CE00` | 60 | `sub_6200CE00` | [库] CRT/STL 运行库代码（60B） | library |
| `0x6200CE40` | 59 | `sub_6200CE40` | [库] CRT/STL 运行库代码（59B） | library |
| `0x6200CE80` | 14 | `?Is@CTimeCounter@@ABEKK@Z` | `return a2 & ms_dwState` —— 位标志查询。 | verified |
| `0x6200CE90` | 21 | `?Set@CTimeCounter@@AAEXK@Z` | `ms_dwState |= a2`。 | verified |
| `0x6200CEB0` | 23 | `?Reset@CTimeCounter@@AAEXK@Z` | `ms_dwState &= ~a2`。 | verified |
| `0x6200CED0` | 613 | `sub_6200CED0` | [库] CRT/STL 运行库代码（613B） | library |
| `0x6200D140` | 6 | `?Start@CTimeCounter@@QAEXXZ` | 虚转发 → `(*(**this))(*this)`，即槽 `+0x00`。 | verified |
| `0x6200D150` | 7 | `?Reset@CTimeCounter@@QAEXXZ` | 虚转发 → 槽 `+0x04`。 | verified |
| `0x6200D160` | 7 | `?Stop@CTimeCounter@@QAEXXZ` | 虚转发 → 槽 `+0x08`。 | verified |
| `0x6200D170` | 7 | `?GetTime@CTimeCounter@@QAEMXZ` | 虚转发 → 槽 `+0x0C`。 | verified |
| `0x6200D180` | 7 | `?GetElapsedTime@CTimeCounter@@QAEMXZ` | 虚转发 → 槽 `+0x10`。 | verified |
| `0x6200D190` | 7 | `?GetAbsoluteTime@CTimeCounter@@QAEMXZ` | 虚转发 → 槽 `+0x14`。 | verified |
| `0x6200D1A0` | 4 | `?GetTimerType@CTimeCounter@@QBE?AW4CTIMECOUNTER_TYPE@@XZ` | 返回 `this[1]`（定时器类型）。 | verified |
| `0x6200D1B0` | 27 | `?SetDefaultTimerType@CTimeCounter@@SAHW4CTIMECOUNTER_TYPE@@@Z` | 设全局默认类型。`ms_DefaultType = a1`；若传入哨兵 `0x7FFFFFFF` 则强制为 `1`（= timeGetTime 后端）。 | verified |
| `0x6200D1D0` | 11 | `??_FCTimeCounter@@QAEXXZ` | ★ **VC6 的 default-constructor-closure**（`??_FC` 修饰符）。 | verified |
| `0x6200D1E0` | 82 | `sub_6200D1E0` | [库] CRT/STL 运行库代码（82B） | library |
| `0x6200D240` | 86 | `sub_6200D240` | [库] CRT/STL 运行库代码（86B） | library |
| `0x6200D2A0` | 27 | `sub_6200D2A0` | 分配 **0x14 = 20 字节**对象，写 `+4`/`+0x10` 两个字段。 | verified |
| `0x6200D2C0` | 81 | `sub_6200D2C0` | [库] CRT/STL 运行库代码（81B） | library |
| `0x6200D320` | 17 | `sub_6200D320` | `if (a1) *a1 = *a2; return a1;` —— 判空后单 dword 拷贝。 | verified |
| `0x6200D340` | 5 | `sub_6200D340` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6200D350` | 60 | `sub_6200D350` | `QueryPerformanceFrequency` 取频率存入全局 `qword_62030670`；失败则置 0。 | verified |
| `0x6200D390` | 29 | `sub_6200D390` | 被 1 处调用 | opaque |
| `0x6200D3B0` | 83 | `sub_6200D3B0` | [库] CRT/STL 运行库代码（83B） | library |
| `0x6200D410` | 73 | `sub_6200D410` | [库] CRT/STL 运行库代码（73B） | library |
| `0x6200D460` | 55 | `sub_6200D460` | [库] CRT/STL 运行库代码（55B） | library |
| `0x6200D4A0` | 94 | `sub_6200D4A0` | [库] CRT/STL 运行库代码（94B） | library |
| `0x6200D500` | 108 | `sub_6200D500` | [库] CRT/STL 运行库代码（108B） | library |
| `0x6200D570` | 55 | `sub_6200D570` | [库] CRT/STL 运行库代码（55B） | library |
| `0x6200D5B0` | 29 | `sub_6200D5B0` | **`CMMTimer` 的默认构造。** 清空六个 double 字段再写 vtable： | verified |
| `0x6200D5D0` | 55 | `sub_6200D5D0` | 取 `timeGetTime()` 毫秒值 → `*1000 的倒数`（`0.001`）转**秒**， | verified |
| `0x6200D610` | 71 | `sub_6200D610` | 见批次小结的计时器三函数对照表。取「起始秒到现在的总跨度」。 | verified |
| `0x6200D660` | 45 | `sub_6200D660` | `result = timeGetTime(); v3 = result * 0.001; this[1] = v3; this[3] = v3;` | verified |
| `0x6200D690` | 69 | `sub_6200D690` | 判定计时器是否在运行（读 `+0x18` 或 `+0x50` 的标志）。 | verified |
| `0x6200D6E0` | 82 | `sub_6200D6E0` | **取上次调用到现在的秒数**。 | verified |
| `0x6200D740` | 35 | `sub_6200D740` | `return (double)timeGetTime() * 0.001;` —— **取当前时间并转成秒**， | verified |
| `0x6200D770` | 27 | `??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z` | 构造。`*this = CreateTimer(a2)` —— 把定时器类型枚举直接转成内部 `CTimer` 实现对象指针。 | verified |
| `0x6200D790` | 10 | `??1CTimeCounter@@QAE@XZ` | 析构。`sub_6200DC70(*this)` —— 池释放内部 `CTimer` 对象。 | verified |
| `0x6200D7A0` | 283 | `?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z` | **按类型创建计时器实现，含单核绑核优化**。①`GetSystemInfo`，若多核则 `GetProcessAffinityMask` 取首个可用 CPU 并 `SetThreadAffinityMask` 绑核；②解析 `a2`（`0x7FFFFFFF` 哨兵 → 用 `ms_DefaultType`）；③查 `ms_dwState & 1` 全局开关；④按 `this[1]` 选后端：`1` → `sub_6200D5B0`（timeGetTime 版，`0x20` 字节）、`0` → `sub_6200D390`（QPC 版，`0x20` 字节）。 | verified |
| `0x6200D8C0` | 61 | `?Logging@@YAXPBD@Z` | **全局日志入口**。首次调用时用静态存储 `byte_62030680` 就地构造 `CLog` 并 `atexit` 注册析构；随后转 `CLog::Logging`。 | verified |
| `0x6200D900` | 10 | `unknown_libname_2` | [库] CRT/STL 运行库代码（10B） | library |
| `0x6200D910` | 18 | `?FlushDebugStr@@YAXXZ` | 刷日志句柄。等价 `CLog::Flush`。 | verified |
| `0x6200D930` | 10 | `sub_6200D930` | 极小 CRT 初始化桩，地址挂在 `.data:6202B014`。 | verified |
| `0x6200D940` | 666 | `sub_6200D940` | 一次性构造 6 个 size-class 池：每个池设 vtable、`InitializeCriticalSection`、`malloc` 整块内存、用 `do/while` 把块串成单链（`next` 在块尾 4 字节）、末块 `next = NULL`。返回池 1 的全局基址。 | verified |
| `0x6200DBE0` | 138 | `sub_6200DBE0` | 自研 size-class 池分配入口。按请求尺寸分派到 6 个专属池，任一池失败或尺寸 >0x4000 则回退 CRT `malloc`。 | verified |
| `0x6200DC70` | 110 | `sub_6200DC70` | 池释放分派。依次用 5 个「是否属于该池」的判定函数试探，命中则释放；都不命中则视作 CRT `malloc` 块，转 `sub_62017455`（`free` 封装）。 | verified |
| `0x6200DCE0` | 26 | `_DllMain@12` | `if (fdwReason == 1) OutputDebugStringA("IksBase.dll - (c) 2002 Ikusabune. All rights reserved."); return 1;` | verified |
| `0x6200DD00` | 61 | `sub_6200DD00` | 从 32 字节池弹出一个空闲块：空链或尺寸超限返回 0；否则加锁取 `+0x20` 头结点，头结点前移到 `[v3+28]`（`next`）。 | verified |
| `0x6200DD40` | 84 | `sub_6200DD40` | 尝试归还 32 字节块到池1。**三重校验**：①`a2 >= 池基址` ②`(a2 - 基址) % 32 == 0`（对齐到元素） ③`商 < 2048`（不超池容量）。任一失败返回 **`-1`**；全通过则加锁把块头指针入链，返回 **`0`**。 | verified |
| `0x6200DDA0` | 61 | `sub_6200DDA0` | 同构，`next` 在 `+60`。 | verified |
| `0x6200DDE0` | 84 | `sub_6200DDE0` | 同构，`div(...,64)`、`quot >= 4096`、`next` 在 `+60`。 | verified |
| `0x6200DE40` | 66 | `sub_6200DE40` | 同构，`next` 在 `+508`。 | verified |
| `0x6200DE90` | 90 | `sub_6200DE90` | 同构，`div(...,512)`、`quot >= 1024`、`next` 在 `+508`。 | verified |
| `0x6200DEF0` | 66 | `sub_6200DEF0` | 同构，`next` 在 `+2044`。 | verified |
| `0x6200DF40` | 88 | `sub_6200DF40` | 同构，`div(...,2048)`、`quot >= 32`、`next` 在 `+2044`。 | verified |
| `0x6200DFA0` | 66 | `sub_6200DFA0` | 同构，`next` 在 `+4092`。 | verified |
| `0x6200DFF0` | 88 | `sub_6200DFF0` | 同构，`div(...,4096)`、`quot >= 64`、`next` 在 `+4092`。 | verified |
| `0x6200E050` | 66 | `sub_6200E050` | 同构，`next` 在 `+16380`。**这是 B104 我指出「任务书遗漏的第六级」的实体。** | verified |
| `0x6200E0A0` | 88 | `sub_6200E0A0` | 同构，`div(...,0x4000)`、`quot >= 64`、`next` 在 `+16380`。 | verified |
| `0x6200E280` | 53 | `sub_6200E280` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6200E2C0` | 302 | `sub_6200E2C0` | [库] CRT/STL 运行库代码（302B） | library |
| `0x6200E3F0` | 169 | `sub_6200E3F0` | [库] CRT/STL 运行库代码（169B） | library |
| `0x6200E4C0` | 6 | `sub_6200E4C0` | [库] CRT/STL 运行库代码（6B） | library |
| `0x6200E4D0` | 309 | `sub_6200E4D0` | [库] CRT/STL 运行库代码（309B） | library |
| `0x6200E610` | 37 | `sub_6200E610` | [库] CRT/STL 运行库代码（37B） | library |
| `0x6200E640` | 505 | `sub_6200E640` | [库] CRT/STL 运行库代码（505B） | library |
| `0x6200E840` | 250 | `sub_6200E840` | [库] CRT/STL 运行库代码（250B） | library |
| `0x6200E940` | 115 | `sub_6200E940` | [库] CRT/STL 运行库代码（115B） | library |
| `0x6200E9C0` | 202 | `sub_6200E9C0` | [库] CRT/STL 运行库代码（202B） | library |
| `0x6200EA90` | 685 | `sub_6200EA90` | [库] CRT/STL 运行库代码（685B） | library |
| `0x6200ED40` | 47 | `sub_6200ED40` | [库] CRT/STL 运行库代码（47B） | library |
| `0x6200ED70` | 114 | `sub_6200ED70` | [库] CRT/STL 运行库代码（114B） | library |
| `0x6200EDF0` | 170 | `sub_6200EDF0` | [库] CRT/STL 运行库代码（170B） | library |
| `0x6200EEA0` | 431 | `sub_6200EEA0` | [库] CRT/STL 运行库代码（431B） | library |
| `0x6200F050` | 147 | `sub_6200F050` | [库] CRT/STL 运行库代码（147B） | library |
| `0x6200F0F0` | 343 | `sub_6200F0F0` | [库] CRT/STL 运行库代码（343B） | library |
| `0x6200F250` | 290 | `sub_6200F250` | [库] CRT/STL 运行库代码（290B） | library |
| `0x6200F380` | 113 | `sub_6200F380` | [库] CRT/STL 运行库代码（113B） | library |
| `0x6200F400` | 813 | `sub_6200F400` | [库] CRT/STL 运行库代码（813B） | library |
| `0x6200F730` | 367 | `sub_6200F730` | [库] CRT/STL 运行库代码（367B） | library |
| `0x6200F8A0` | 1066 | `sub_6200F8A0` | [库] CRT/STL 运行库代码（1066B） | library |
| `0x6200FCF0` | 539 | `sub_6200FCF0` | [库] CRT/STL 运行库代码（539B） | library |
| `0x6200FF10` | 59 | `sub_6200FF10` | [库] CRT/STL 运行库代码（59B） | library |
| `0x6200FF50` | 582 | `sub_6200FF50` | [库] CRT/STL 运行库代码（582B） | library |
| `0x62010210` | 177 | `sub_62010210` | [库] CRT/STL 运行库代码（177B） | library |
| `0x620102D0` | 559 | `sub_620102D0` | [库] CRT/STL 运行库代码（559B） | library |
| `0x62010500` | 332 | `sub_62010500` | [库] CRT/STL 运行库代码（332B） | library |
| `0x62010650` | 114 | `sub_62010650` | [库] CRT/STL 运行库代码（114B） | library |
| `0x62010700` | 84 | `sub_62010700` | [库] CRT/STL 运行库代码（84B） | library |
| `0x62010760` | 150 | `sub_62010760` | [库] CRT/STL 运行库代码（150B） | library |
| `0x62010900` | 182 | `sub_62010900` | [库] CRT/STL 运行库代码（182B） | library |
| `0x620109C0` | 332 | `sub_620109C0` | [库] CRT/STL 运行库代码（332B） | library |
| `0x62010B10` | 112 | `sub_62010B10` | [库] CRT/STL 运行库代码（112B） | library |
| `0x62010BC0` | 65 | `sub_62010BC0` | [库] CRT/STL 运行库代码（65B） | library |
| `0x62010C10` | 77 | `sub_62010C10` | [库] CRT/STL 运行库代码（77B） | library |
| `0x62010C60` | 43 | `sub_62010C60` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62010C90` | 267 | `sub_62010C90` | [库] CRT/STL 运行库代码（267B） | library |
| `0x62010DA0` | 123 | `sub_62010DA0` | [库] CRT/STL 运行库代码（123B） | library |
| `0x62010E20` | 160 | `sub_62010E20` | [库] CRT/STL 运行库代码（160B） | library |
| `0x62010EC0` | 3263 | `sub_62010EC0` | [库] CRT/STL 运行库代码（3263B） | library |
| `0x62011BC0` | 57 | `sub_62011BC0` | [库] CRT/STL 运行库代码（57B） | library |
| `0x62011C00` | 49 | `sub_62011C00` | [库] CRT/STL 运行库代码（49B） | library |
| `0x62011C40` | 13 | `sub_62011C40` | [库] CRT/STL 运行库代码（13B） | library |
| `0x62011C50` | 57 | `sub_62011C50` | [库] CRT/STL 运行库代码（57B） | library |
| `0x62011C90` | 1919 | `sub_62011C90` | [库] CRT/STL 运行库代码（1919B） | library |
| `0x62012440` | 20 | `sub_62012440` | [库] CRT/STL 运行库代码（20B） | library |
| `0x62012460` | 911 | `sub_62012460` | [库] CRT/STL 运行库代码（911B） | library |
| `0x620127F0` | 66 | `sub_620127F0` | [库] CRT/STL 运行库代码（66B） | library |
| `0x62012840` | 72 | `sub_62012840` | [库] CRT/STL 运行库代码（72B） | library |
| `0x62012890` | 270 | `sub_62012890` | [库] CRT/STL 运行库代码（270B） | library |
| `0x620129C0` | 1015 | `sub_620129C0` | [库] CRT/STL 运行库代码（1015B） | library |
| `0x62012DF0` | 130 | `sub_62012DF0` | [库] CRT/STL 运行库代码（130B） | library |
| `0x62012E80` | 196 | `sub_62012E80` | [库] CRT/STL 运行库代码（196B） | library |
| `0x62012F80` | 163 | `sub_62012F80` | [库] CRT/STL 运行库代码（163B） | library |
| `0x62013030` | 1225 | `sub_62013030` | [库] CRT/STL 运行库代码（1225B） | library |
| `0x62013500` | 393 | `sub_62013500` | [库] CRT/STL 运行库代码（393B） | library |
| `0x62013690` | 46 | `sub_62013690` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620136C0` | 306 | `sub_620136C0` | [库] CRT/STL 运行库代码（306B） | library |
| `0x62013800` | 153 | `sub_62013800` | [库] CRT/STL 运行库代码（153B） | library |
| `0x620138A0` | 287 | `sub_620138A0` | [库] CRT/STL 运行库代码（287B） | library |
| `0x620139C0` | 14 | `sub_620139C0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620139D0` | 43 | `sub_620139D0` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62013A00` | 108 | `sub_62013A00` | [库] CRT/STL 运行库代码（108B） | library |
| `0x62013A70` | 1 | `nullsub_3` | [跳板] 转发到目标函数（1B） | thunk |
| `0x62013A80` | 102 | `sub_62013A80` | [库] CRT/STL 运行库代码（102B） | library |
| `0x62013AF0` | 157 | `sub_62013AF0` | [库] CRT/STL 运行库代码（157B） | library |
| `0x62013B90` | 597 | `sub_62013B90` | [库] CRT/STL 运行库代码（597B） | library |
| `0x62013DF0` | 494 | `sub_62013DF0` | [库] CRT/STL 运行库代码（494B） | library |
| `0x62013FE0` | 563 | `sub_62013FE0` | [库] CRT/STL 运行库代码（563B） | library |
| `0x62014220` | 209 | `sub_62014220` | [库] CRT/STL 运行库代码（209B） | library |
| `0x62014300` | 545 | `sub_62014300` | [库] CRT/STL 运行库代码（545B） | library |
| `0x62014530` | 115 | `sub_62014530` | [库] CRT/STL 运行库代码（115B） | library |
| `0x620145B0` | 111 | `sub_620145B0` | [库] CRT/STL 运行库代码（111B） | library |
| `0x62014620` | 231 | `sub_62014620` | [库] CRT/STL 运行库代码（231B） | library |
| `0x62014710` | 613 | `sub_62014710` | [库] CRT/STL 运行库代码（613B） | library |
| `0x62014980` | 1397 | `sub_62014980` | [库] CRT/STL 运行库代码（1397B） | library |
| `0x62014F00` | 171 | `sub_62014F00` | [库] CRT/STL 运行库代码（171B） | library |
| `0x62014FB0` | 1083 | `sub_62014FB0` | [库] CRT/STL 运行库代码（1083B） | library |
| `0x620153F0` | 116 | `sub_620153F0` | [库] CRT/STL 运行库代码（116B） | library |
| `0x62015470` | 31 | `sub_62015470` | [库] CRT/STL 运行库代码（31B） | library |
| `0x62015490` | 139 | `sub_62015490` | [库] CRT/STL 运行库代码（139B） | library |
| `0x62015520` | 124 | `sub_62015520` | [库] CRT/STL 运行库代码（124B） | library |
| `0x620155A0` | 151 | `sub_620155A0` | [库] CRT/STL 运行库代码（151B） | library |
| `0x62015640` | 158 | `sub_62015640` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620156E0` | 613 | `?ZCompFn2Fn@@YAHPBD0H@Z` | 文件→文件压缩。算源文件长度与 CRC32（逐字节喂 `sub_6200E280`），写 `"Z0"` 头 + 大端大小 + 大端 CRC，再用 raw deflate 流式压缩（4 KB 缓冲）。 | verified |
| `0x62015950` | 662 | `?ZUncompFn2Fn@@YAHPBD0@Z` | 文件→文件解压。读头校验 `"Z0"`，读大端大小与 CRC，inflate 到 4 KB 缓冲流式写出，最后校验解压结果 CRC。 | verified |
| `0x62015BF0` | 685 | `?ZUncompressFn2Mem@@YAHPADPAPAEPAH@Z` | 文件→内存解压。读头 → **`malloc(Size)`** 一次性分配 → inflate 到该缓冲 → 返回缓冲与大小。 | verified |
| `0x62015EA0` | 346 | `?ZUncompressMem2CMem@@YAHQAEHAAVCMem@@@Z` | 内存→`CMem` 解压。校验魔数 → 读大小/CRC → `CMem::Alloc` → inflate → **重算解压后 CRC 并比对**，不匹配则 `CMem::Free` 并返回 `-6`。 | verified |
| `0x62016000` | 367 | `?ZUncompressMem2Mem@@YAHQAEHPAPAEPAH@Z` | 内存→内存解压。校验魔数 → 读大小/CRC → **`malloc`** → inflate → 校验 CRC。 | verified |
| `0x62016170` | 6 | `sub_62016170` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620161A0` | 19 | `sub_620161A0` | [库] CRT/STL 运行库代码（19B） | library |
| `0x620161C0` | 12 | `sub_620161C0` | [库] CRT/STL 运行库代码（12B） | library |
| `0x620161D0` | 6 | `CharNextExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620161D6` | 6 | `CharLowerBuffA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620161DC` | 6 | `wsprintfA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620161E2` | 6 | `CharPrevExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620161E8` | 6 | `PostMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620161EE` | 156 | `??0_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit构造 | library |
| `0x6201628A` | 21 | `??1_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit 析构 | library |
| `0x6201629F` | 90 | `?_Xlen@std@@YAXXZ` | [库] std::_Xlen | library |
| `0x620162F9` | 100 | `sub_620162F9` | `exception::exception(this, {"", ...})` 基类构造； | verified |
| `0x6201635D` | 13 | `sub_6201635D` | `result = this[4]; if (!result) return &dword_62026280; return result;` | verified |
| `0x6201636A` | 29 | `sub_6201636A` | `sub_620163E0(this); _CxxThrowException(pExceptionObject, &_TI2_AVlogic_error_std__);` | verified |
| `0x62016387` | 61 | `unknown_libname_3` | [库] CRT/STL 运行库代码（61B） | library |
| `0x620163C4` | 28 | `sub_620163C4` | `unknown_libname_3(this); if (a2 & 1) pool_free(this); return this;` | verified |
| `0x620163E0` | 93 | `sub_620163E0` | `exception::exception(this, a2)` 拷贝基类；`+12` 拷字节； | verified |
| `0x6201643D` | 61 | `unknown_libname_4` | [库] CRT/STL 运行库代码（61B） | library |
| `0x6201647A` | 29 | `sub_6201647A` | `sub_620164B3(this); _CxxThrowException(..., &_TI3_AVlength_error_std__);` | verified |
| `0x62016497` | 28 | `sub_62016497` | `unknown_libname_4(this); if (a2 & 1) pool_free(this);` | verified |
| `0x620164B3` | 24 | `sub_620164B3` | `sub_620163E0(this, a2); *(this) = &std::length_error::`vftable'; return this;` | verified |
| `0x620164CB` | 90 | `?_Xran@std@@YAXXZ` | [库] std::_Xran | library |
| `0x62016525` | 61 | `unknown_libname_5` | [库] CRT/STL 运行库代码（61B） | library |
| `0x62016562` | 29 | `sub_62016562` | `sub_6201659B(this); _CxxThrowException(..., &_TI3_AVout_of_range_std__);` | verified |
| `0x6201657F` | 28 | `sub_6201657F` | `unknown_libname_5(this); if (a2 & 1) pool_free(this);` | verified |
| `0x6201659B` | 24 | `sub_6201659B` | `sub_620163E0(this, a2); *(this) = &std::out_of_range::`vftable'; return this;` | verified |
| `0x620165B3` | 206 | `?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAEAAV12@ABV12@II@Z` | [库] CRT/STL 运行库代码（206B） | library |
| `0x620166B1` | 42 | `unknown_libname_6` | [库] CRT/STL 运行库代码（42B） | library |
| `0x620166DB` | 12 | `sub_620166DB` | [库] CRT/STL 运行库代码（12B） | library |
| `0x620166F3` | 1 | `nullsub_6` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620166F4` | 128 | `??_M@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（128B） | library |
| `0x62016774` | 94 | `?__ArrayUnwind@@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620167D2` | 22 | `unknown_libname_7` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620167E8` | 45 | `?_JumpToContinuation@@YGXPAXPAUEHRegistrationNode@@@Z` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6201681C` | 7 | `sub_6201681C` | [库] CRT/STL 运行库代码（7B） | library |
| `0x62016823` | 7 | `sub_62016823` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6201682A` | 7 | `sub_6201682A` | [库] CRT/STL 运行库代码（7B） | library |
| `0x62016831` | 79 | `?_UnwindNestedFrames@@YGXPAUEHRegistrationNode@@PAUEHExceptionRecord@@@Z` | [库] CRT/STL 运行库代码（79B） | library |
| `0x62016880` | 54 | `___CxxFrameHandler` | [库] CRT/STL 运行库代码（54B） | library |
| `0x620168B6` | 26 | `___CxxLongjmpUnwind@4` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620168D0` | 84 | `?_CallCatchBlock2@@YAPAXPAUEHRegistrationNode@@PBU_s_FuncInfo@@PAXHK@Z` | [库] _CallCatchBlock2 | library |
| `0x62016924` | 37 | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX2@Z` | [库] CatchGuardHandler | library |
| `0x62016949` | 182 | `?_CallSETranslator@@YAHPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2PBU_s_FuncInfo@@H1@Z` | [库] _CallSETranslator | library |
| `0x620169FF` | 117 | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUTranslatorGuardRN@@PAX2@Z` | [库] TranslatorGuardHandler | library |
| `0x62016A74` | 123 | `?_GetRangeOfTrysToCheck@@YAPBU_s_TryBlockMapEntry@@PBU_s_FuncInfo@@HHPAI1@Z` | [库] _GetRangeOfTrysToCheck | library |
| `0x62016AF0` | 32 | `__global_unwind2` | [库] CRT/STL 运行库代码（32B） | library |
| `0x62016B10` | 34 | `__unwind_handler` | [库] CRT/STL 运行库代码（34B） | library |
| `0x62016B32` | 104 | `__local_unwind2` | [库] CRT/STL 运行库代码（104B） | library |
| `0x62016B9A` | 35 | `__abnormal_termination` | [库] CRT/STL 运行库代码（35B） | library |
| `0x62016BBD` | 9 | `__NLG_Notify1` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62016BC6` | 24 | `__NLG_Notify` | [库] CRT/STL 运行库代码（24B） | library |
| `0x62016BDE` | 139 | `_atol` | [库] CRT/STL 运行库代码（139B） | library |
| `0x62016C74` | 186 | `__atoi64` | [库] CRT/STL 运行库代码（186B） | library |
| `0x62016D2E` | 23 | `_strtol` | [库] CRT/STL 运行库代码（23B） | library |
| `0x62016D45` | 517 | `_strtoxl` | [库] CRT/STL 运行库代码（517B） | library |
| `0x62016F4A` | 23 | `_strtoul` | [库] CRT/STL 运行库代码（23B） | library |
| `0x62016F61` | 115 | `__dosmaperr` | [库] CRT/STL 运行库代码（115B） | library |
| `0x62016FD4` | 9 | `__errno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62016FDD` | 9 | `___doserrno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62016FE6` | 126 | `__onexit` | [库] CRT/STL 运行库代码（126B） | library |
| `0x62017064` | 18 | `_atexit` | [库] CRT/STL 运行库代码（18B） | library |
| `0x62017076` | 47 | `___onexitinit` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620170A5` | 114 | `__mbsrchr` | [库] CRT/STL 运行库代码（114B） | library |
| `0x62017120` | 821 | `_memcpy` | [库] CRT/STL 运行库代码（821B） | library |
| `0x62017455` | 233 | `sub_62017455` | [库] CRT/STL 运行库代码（233B） | library |
| `0x6201753E` | 107 | `__beginthreadex` | [库] CRT/STL 运行库代码（107B） | library |
| `0x620175A9` | 101 | `__threadstartex@4` | [库] CRT/STL 运行库代码（101B） | library |
| `0x62017645` | 48 | `__endthreadex` | [库] CRT/STL 运行库代码（48B） | library |
| `0x62017677` | 23 | `__fpmath` | [库] CRT/STL 运行库代码（23B） | library |
| `0x6201768E` | 1 | `nullsub_4` | [跳板] 转发到目标函数（1B） | thunk |
| `0x6201768F` | 56 | `__cfltcvt_init` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620176C7` | 16 | `sub_620176C7` | `result = dword_62030784; dword_62030784 = a1; return result;` —— | verified |
| `0x620176D8` | 39 | `__ftol` | [库] CRT/STL 运行库代码（39B） | library |
| `0x620176FF` | 18 | `_malloc` | [库] CRT/STL 运行库代码（18B） | library |
| `0x62017711` | 44 | `__nh_malloc` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6201773D` | 252 | `sub_6201773D` | [库] CRT/STL 运行库代码（252B） | library |
| `0x62017839` | 37 | `_div` | [库] CRT/STL 运行库代码（37B） | library |
| `0x6201785E` | 34 | `_ftell` | [库] CRT/STL 运行库代码（34B） | library |
| `0x62017880` | 353 | `__ftell_lk` | [库] CRT/STL 运行库代码（353B） | library |
| `0x620179E1` | 243 | `__fdopen` | [库] CRT/STL 运行库代码（243B） | library |
| `0x62017AD4` | 49 | `__fsopen` | [库] CRT/STL 运行库代码（49B） | library |
| `0x62017B05` | 19 | `_fopen` | [库] CRT/STL 运行库代码（19B） | library |
| `0x62017B18` | 82 | `_sprintf` | [库] CRT/STL 运行库代码（82B） | library |
| `0x62017B6A` | 47 | `sub_62017B6A` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62017B99` | 266 | `_fwrite` | [库] CRT/STL 运行库代码（266B） | library |
| `0x62017CA3` | 49 | `_fclose` | [库] CRT/STL 运行库代码（49B） | library |
| `0x62017CD4` | 76 | `__fclose_lk` | [库] CRT/STL 运行库代码（76B） | library |
| `0x62017D20` | 47 | `sub_62017D20` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62017D4F` | 232 | `_fread` | [库] CRT/STL 运行库代码（232B） | library |
| `0x62017E37` | 81 | `_vsprintf` | [库] CRT/STL 运行库代码（81B） | library |
| `0x62017E90` | 47 | `__alloca_probe` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62017EBF` | 47 | `_fflush` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62017EEE` | 46 | `__fflush_lk` | [库] CRT/STL 运行库代码（46B） | library |
| `0x62017F1C` | 92 | `__flush` | [库] CRT/STL 运行库代码（92B） | library |
| `0x62017F78` | 9 | `sub_62017F78` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62017F81` | 164 | `_flsall` | [库] CRT/STL 运行库代码（164B） | library |
| `0x62018025` | 44 | `_fseek` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62018051` | 141 | `__fseek_lk` | [库] CRT/STL 运行库代码（141B） | library |
| `0x620180DE` | 100 | `_rewind` | [库] CRT/STL 运行库代码（100B） | library |
| `0x62018142` | 59 | `_fputc` | [库] CRT/STL 运行库代码（59B） | library |
| `0x6201817D` | 16 | `sub_6201817D` | [库] CRT/STL 运行库代码（16B） | library |
| `0x6201818D` | 120 | `_puts` | [库] CRT/STL 运行库代码（120B） | library |
| `0x62018205` | 45 | `__cinit` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62018232` | 17 | `_exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x62018243` | 17 | `__exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x62018254` | 15 | `__cexit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x62018263` | 15 | `__c_exit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x62018272` | 163 | `_doexit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x62018317` | 9 | `__lockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62018320` | 9 | `__unlockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62018329` | 26 | `__initterm` | [库] CRT/STL 运行库代码（26B） | library |
| `0x62018343` | 60 | `sub_62018343` | [库] CRT/STL 运行库代码（60B） | library |
| `0x6201837F` | 168 | `___initstdio` | [库] CRT/STL 运行库代码（168B） | library |
| `0x62018427` | 20 | `___endstdio` | [库] CRT/STL 运行库代码（20B） | library |
| `0x6201843B` | 47 | `__lock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x6201846A` | 35 | `__lock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x6201848D` | 47 | `__unlock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620184BC` | 35 | `__unlock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620184DF` | 17 | `sub_620184DF` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620184F0` | 11 | `sub_620184F0` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620184FB` | 65 | `sub_620184FB` | [库] CRT/STL 运行库代码（65B） | library |
| `0x6201853C` | 49 | `_fgetc` | [库] CRT/STL 运行库代码（49B） | library |
| `0x6201856D` | 11 | `_getc` | [库] CRT/STL 运行库代码（11B） | library |
| `0x62018578` | 317 | `sub_62018578` | [库] CRT/STL 运行库代码（317B） | library |
| `0x620186B5` | 217 | `__CRT_INIT@12` | [库] CRT/STL 运行库代码（217B） | library |
| `0x6201878E` | 157 | `DllEntryPoint` | [库] CRT/STL 运行库代码（157B） | library |
| `0x6201882B` | 48 | `__amsg_exit` | [库] CRT/STL 运行库代码（48B） | library |
| `0x6201886F` | 28 | `sub_6201886F` | `sub_62018931(this); if (a2 & 1) pool_free(this); return this;` | verified |
| `0x6201888B` | 61 | `??0exception@@QAE@ABQBD@Z` | [库] exception::exception构造 | library |
| `0x620188C8` | 74 | `??0exception@@QAE@ABV0@@Z` | [库] exception::exception构造 | library |
| `0x62018912` | 31 | `??4exception@@QAEAAV0@ABV0@@Z` | [库] exception::exception operator= | library |
| `0x62018931` | 22 | `sub_62018931` | `if (*(this+8) != 0) pool_free(*(this+4)); *(this) = &exception::\`vftable';` | verified |
| `0x62018947` | 13 | `?what@exception@@UBEPBDXZ` | [库] exception::what | library |
| `0x62018954` | 41 | `??1type_info@@UAE@XZ` | [库] type_info::type_info 析构 | library |
| `0x6201897D` | 28 | `??_Gtype_info@@UAEPAXI@Z` | [库] CRT/STL 运行库代码（28B） | library |
| `0x62018999` | 27 | `??8type_info@@QBEHABV0@@Z` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620189B4` | 28 | `??9type_info@@QBEHABV0@@Z` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620189D0` | 31 | `?before@type_info@@QBEHABV1@@Z` | [库] type_info::before | library |
| `0x620189EF` | 4 | `sub_620189EF` | [跳板] 转发到目标函数（4B） | thunk |
| `0x620189F3` | 11 | `sub_620189F3` | `*this = &type_info::`vftable'; return this;` | verified |
| `0x620189FE` | 5 | `sub_620189FE` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62018A10` | 123 | `_strlen` | [库] CRT/STL 运行库代码（123B） | library |
| `0x62018A8C` | 31 | `__EH_prolog` | [库] CRT/STL 运行库代码（31B） | library |
| `0x62018AAB` | 58 | `__CxxThrowException@8` | [库] CRT/STL 运行库代码（58B） | library |
| `0x62018AF0` | 821 | `_memcpy_0` | [库] CRT/STL 运行库代码（821B） | library |
| `0x62018E30` | 189 | `__except_handler3` | [库] CRT/STL 运行库代码（189B） | library |
| `0x62018EED` | 27 | `__seh_longjmp_unwind@4` | [库] CRT/STL 运行库代码（27B） | library |
| `0x62018F08` | 97 | `?terminate@@YAXXZ` | [库] terminate | library |
| `0x62018F69` | 24 | `?unexpected@@YAXXZ` | [库] unexpected | library |
| `0x62018F81` | 86 | `sub_62018F81` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62018FD7` | 155 | `___InternalCxxFrameHandler` | [库] CRT/STL 运行库代码（155B） | library |
| `0x62019072` | 435 | `?FindHandler@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@EH1@Z` | [库] FindHandler | library |
| `0x62019225` | 170 | `?FindHandlerForForeignException@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@HH1@Z` | [库] FindHandlerForForeignException | library |
| `0x620192CF` | 93 | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_ThrowInfo@@@Z` | [库] TypeMatch | library |
| `0x6201932C` | 158 | `___FrameUnwindToState` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620193CA` | 22 | `unknown_libname_8` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620193E0` | 123 | `?CatchIt@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@PBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_TryBlockMapEntry@@H1E@Z` | [库] CatchIt | library |
| `0x6201945B` | 283 | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PBU_s_FuncInfo@@PAXHK@Z` | [库] CallCatchBlock | library |
| `0x62019576` | 42 | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | [库] ExFilterRethrow | library |
| `0x620195A0` | 452 | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PBU_s_HandlerType@@PBU_s_CatchableType@@@Z` | [库] BuildCatchObject | library |
| `0x62019764` | 103 | `unknown_libname_9` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620197CB` | 35 | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | [库] AdjustPointer | library |
| `0x620197F0` | 76 | `__CallSettingFrame@12` | [库] CRT/STL 运行库代码（76B） | library |
| `0x6201983C` | 84 | `__mtinit` | [库] CRT/STL 运行库代码（84B） | library |
| `0x62019890` | 30 | `__mtterm` | [库] CRT/STL 运行库代码（30B） | library |
| `0x620198AE` | 19 | `__initptd` | [库] CRT/STL 运行库代码（19B） | library |
| `0x620198C1` | 103 | `__getptd` | [库] CRT/STL 运行库代码（103B） | library |
| `0x62019928` | 160 | `__freeptd` | [库] CRT/STL 运行库代码（160B） | library |
| `0x620199C8` | 6 | `GetCurrentThreadId` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620199CE` | 6 | `GetCurrentThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620199D4` | 117 | `__isctype` | [库] CRT/STL 运行库代码（117B） | library |
| `0x62019A50` | 52 | `__allmul` | [库] CRT/STL 运行库代码（52B） | library |
| `0x62019A84` | 8 | `__toupper` | [库] CRT/STL 运行库代码（8B） | library |
| `0x62019A8C` | 111 | `_toupper` | [库] CRT/STL 运行库代码（111B） | library |
| `0x62019AFB` | 204 | `_toupper_0` | [库] CRT/STL 运行库代码（204B） | library |
| `0x62019BC7` | 815 | `sub_62019BC7` | [库] CRT/STL 运行库代码（815B） | library |
| `0x62019EF6` | 238 | `sub_62019EF6` | [库] CRT/STL 运行库代码（238B） | library |
| `0x62019FE4` | 41 | `__mtinitlocks` | [库] CRT/STL 运行库代码（41B） | library |
| `0x6201A00D` | 108 | `__mtdeletelocks` | [库] CRT/STL 运行库代码（108B） | library |
| `0x6201A079` | 97 | `__lock` | [库] CRT/STL 运行库代码（97B） | library |
| `0x6201A0DA` | 21 | `__unlock` | [库] CRT/STL 运行库代码（21B） | library |
| `0x6201A106` | 1 | `nullsub_7` | [跳板] 转发到目标函数（1B） | thunk |
| `0x6201A107` | 429 | `__setmbcp` | [库] CRT/STL 运行库代码（429B） | library |
| `0x6201A2B4` | 74 | `_getSystemCP` | [库] CRT/STL 运行库代码（74B） | library |
| `0x6201A2FE` | 51 | `_CPtoLCID` | [库] CRT/STL 运行库代码（51B） | library |
| `0x6201A331` | 41 | `_setSBCS` | [库] CRT/STL 运行库代码（41B） | library |
| `0x6201A35A` | 389 | `_setSBUpLow` | [库] CRT/STL 运行库代码（389B） | library |
| `0x6201A4DF` | 16 | `__getmbcp` | [库] CRT/STL 运行库代码（16B） | library |
| `0x6201A4EF` | 28 | `___initmbctable` | [库] CRT/STL 运行库代码（28B） | library |
| `0x6201A510` | 39 | `_strrchr` | [库] CRT/STL 运行库代码（39B） | library |
| `0x6201A537` | 45 | `sub_6201A537` | `GetModuleHandleA(0)` 取自身句柄；校验 `*(WORD*)h == 23117`（**`0x5A4D` = `'MZ'`**）； | verified |
| `0x6201A564` | 328 | `sub_6201A564` | [库] CRT/STL 运行库代码（328B） | library |
| `0x6201A6AC` | 93 | `sub_6201A6AC` | [库] CRT/STL 运行库代码（93B） | library |
| `0x6201A709` | 168 | `sub_6201A709` | [库] CRT/STL 运行库代码（168B） | library |
| `0x6201A883` | 72 | `___sbh_heap_init` | [库] CRT/STL 运行库代码（72B） | library |
| `0x6201A8CB` | 43 | `___sbh_find_block` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6201A8F6` | 809 | `sub_6201A8F6` | [库] CRT/STL 运行库代码（809B） | library |
| `0x6201AC1F` | 777 | `___sbh_alloc_block` | [库] CRT/STL 运行库代码（777B） | library |
| `0x6201AF28` | 177 | `___sbh_alloc_new_region` | [库] CRT/STL 运行库代码（177B） | library |
| `0x6201AFD9` | 251 | `___sbh_alloc_new_group` | [库] CRT/STL 运行库代码（251B） | library |
| `0x6201B0D4` | 758 | `___sbh_resize_block` | [库] CRT/STL 运行库代码（758B） | library |
| `0x6201B49B` | 815 | `___sbh_heap_check` | [库] CRT/STL 运行库代码（815B） | library |
| `0x6201B7CA` | 6 | `sub_6201B7CA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6201B7EC` | 324 | `sub_6201B7EC` | **zlib 的 `window`/`state` 分配**。 | verified |
| `0x6201B930` | 86 | `sub_6201B930` | [库] CRT/STL 运行库代码（86B） | library |
| `0x6201B986` | 194 | `sub_6201B986` | [库] CRT/STL 运行库代码（194B） | library |
| `0x6201BA48` | 87 | `sub_6201BA48` | 在块链表里找到包含地址 `a1` 的块，再判断对齐与偏移量： | verified |
| `0x6201BA9F` | 69 | `sub_6201BA9F` | 把 `*a3`（块占用字节数）累加回块头 `*v3 += ...`，`*a3 = 0`， | verified |
| `0x6201BAE4` | 520 | `sub_6201BAE4` | [库] CRT/STL 运行库代码（520B） | library |
| `0x6201BCEC` | 292 | `sub_6201BCEC` | 在块表里找 `a3` 长度的连续空闲块。`a1` = 状态块指针， | verified |
| `0x6201BE10` | 169 | `sub_6201BE10` | **把 `a3` 处块与前一空闲块合并**。 | verified |
| `0x6201C017` | 318 | `__XcptFilter` | [库] CRT/STL 运行库代码（318B） | library |
| `0x6201C155` | 58 | `_xcptlookup` | [库] CRT/STL 运行库代码（58B） | library |
| `0x6201C18F` | 18 | `__setdefaultprecision` | [库] CRT/STL 运行库代码（18B） | library |
| `0x6201C1A1` | 62 | `__ms_p5_test_fdiv` | [库] CRT/STL 运行库代码（62B） | library |
| `0x6201C1DF` | 41 | `__ms_p5_mp_test_fdiv` | [库] CRT/STL 运行库代码（41B） | library |
| `0x6201C208` | 90 | `__forcdecpt` | [库] CRT/STL 运行库代码（90B） | library |
| `0x6201C262` | 78 | `__cropzeros` | [库] CRT/STL 运行库代码（78B） | library |
| `0x6201C2B0` | 24 | `__positive` | [库] CRT/STL 运行库代码（24B） | library |
| `0x6201C2C8` | 62 | `__fassign` | [库] CRT/STL 运行库代码（62B） | library |
| `0x6201C306` | 97 | `__cftoe` | [库] CRT/STL 运行库代码（97B） | library |
| `0x6201C367` | 194 | `__cftoe2` | [库] CRT/STL 运行库代码（194B） | library |
| `0x6201C429` | 85 | `__cftof` | [库] CRT/STL 运行库代码（85B） | library |
| `0x6201C47E` | 167 | `__cftof2` | [库] CRT/STL 运行库代码（167B） | library |
| `0x6201C525` | 147 | `__cftog` | [库] CRT/STL 运行库代码（147B） | library |
| `0x6201C5B8` | 81 | `__cfltcvt` | [库] CRT/STL 运行库代码（81B） | library |
| `0x6201C609` | 37 | `__shift` | [库] CRT/STL 运行库代码（37B） | library |
| `0x6201C62E` | 36 | `?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z` | [库] _set_new_handler | library |
| `0x6201C652` | 6 | `sub_6201C652` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6201C658` | 27 | `__callnewh` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6201C673` | 444 | `__ioinit` | [库] CRT/STL 运行库代码（444B） | library |
| `0x6201C82F` | 84 | `__ioterm` | [库] CRT/STL 运行库代码（84B） | library |
| `0x6201C883` | 101 | `__lseek` | [库] CRT/STL 运行库代码（101B） | library |
| `0x6201C8E8` | 115 | `__lseek_lk` | [库] CRT/STL 运行库代码（115B） | library |
| `0x6201C95B` | 200 | `__getstream` | [库] CRT/STL 运行库代码（200B） | library |
| `0x6201CA23` | 368 | `__openfile` | [库] CRT/STL 运行库代码（368B） | library |
| `0x6201CB93` | 280 | `__flsbuf` | [库] CRT/STL 运行库代码（280B） | library |
| `0x6201CCAB` | 1825 | `__output` | [库] CRT/STL 运行库代码（1825B） | library |
| `0x6201D3EC` | 53 | `_write_char` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6201D421` | 49 | `_write_multi_char` | [库] CRT/STL 运行库代码（49B） | library |
| `0x6201D452` | 56 | `_write_string` | [库] CRT/STL 运行库代码（56B） | library |
| `0x6201D48A` | 13 | `_get_int_arg` | [库] CRT/STL 运行库代码（13B） | library |
| `0x6201D497` | 16 | `_get_int64_arg` | [库] CRT/STL 运行库代码（16B） | library |
| `0x6201D4A7` | 14 | `_get_short_arg` | [库] CRT/STL 运行库代码（14B） | library |
| `0x6201D4B5` | 101 | `__write` | [库] CRT/STL 运行库代码（101B） | library |
| `0x6201D51A` | 395 | `__write_lk` | [库] CRT/STL 运行库代码（395B） | library |
| `0x6201D6A5` | 93 | `__close` | [库] CRT/STL 运行库代码（93B） | library |
| `0x6201D702` | 131 | `__close_lk` | [库] CRT/STL 运行库代码（131B） | library |
| `0x6201D785` | 43 | `__freebuf` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6201D7B0` | 220 | `__filbuf` | [库] CRT/STL 运行库代码（220B） | library |
| `0x6201D88C` | 101 | `__read` | [库] CRT/STL 运行库代码（101B） | library |
| `0x6201D8F1` | 473 | `__read_lk` | [库] CRT/STL 运行库代码（473B） | library |
| `0x6201DACA` | 147 | `__commit` | [库] CRT/STL 运行库代码（147B） | library |
| `0x6201DB5D` | 141 | `__stbuf` | [库] CRT/STL 运行库代码（141B） | library |
| `0x6201DBEA` | 42 | `__ftbuf` | [库] CRT/STL 运行库代码（42B） | library |
| `0x6201DC14` | 129 | `__fcloseall` | [库] CRT/STL 运行库代码（129B） | library |
| `0x6201DCA0` | 88 | `_memset` | [库] CRT/STL 运行库代码（88B） | library |
| `0x6201DCF8` | 185 | `__setenvp` | [库] CRT/STL 运行库代码（185B） | library |
| `0x6201DDB1` | 153 | `__setargv` | [库] CRT/STL 运行库代码（153B） | library |
| `0x6201DE4A` | 436 | `_parse_cmdline` | [库] CRT/STL 运行库代码（436B） | library |
| `0x6201DFFE` | 306 | `___crtGetEnvironmentStringsA` | [库] CRT/STL 运行库代码（306B） | library |
| `0x6201E130` | 57 | `__FF_MSGBANNER` | [库] CRT/STL 运行库代码（57B） | library |
| `0x6201E169` | 339 | `__NMSG_WRITE` | [库] CRT/STL 运行库代码（339B） | library |
| `0x6201E2F0` | 7 | `_strcpy` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6201E300` | 224 | `_strcat` | [库] CRT/STL 运行库代码（224B） | library |
| `0x6201E3E0` | 132 | `_strcmp` | [库] CRT/STL 运行库代码（132B） | library |
| `0x6201E464` | 70 | `?__CxxUnhandledExceptionFilter@@YGJPAU_EXCEPTION_POINTERS@@@Z` | [库] CRT/STL 运行库代码（70B） | library |
| `0x6201E4AA` | 17 | `sub_6201E4AA` | [库] CRT/STL 运行库代码（17B） | library |
| `0x6201E4BB` | 13 | `sub_6201E4BB` | [库] CRT/STL 运行库代码（13B） | library |
| `0x6201E4C8` | 23 | `_abort` | [库] CRT/STL 运行库代码（23B） | library |
| `0x6201E4DF` | 28 | `?_ValidateRead@@YAHPBXI@Z` | [库] _ValidateRead | library |
| `0x6201E4FB` | 28 | `?_ValidateWrite@@YAHPAXI@Z` | [库] _ValidateWrite | library |
| `0x6201E517` | 24 | `?_ValidateExecute@@YAHP6GHXZ@Z` | [库] _ValidateExecute | library |
| `0x6201E52F` | 329 | `___crtGetStringTypeA` | [库] CRT/STL 运行库代码（329B） | library |
| `0x6201E678` | 582 | `_setlocale` | [库] CRT/STL 运行库代码（582B） | library |
| `0x6201E8BE` | 283 | `__setlocale_set_cat` | [库] CRT/STL 运行库代码（283B） | library |
| `0x6201E9D9` | 185 | `__setlocale_get_all` | [库] CRT/STL 运行库代码（185B） | library |
| `0x6201EA92` | 280 | `__expandlocale` | [库] CRT/STL 运行库代码（280B） | library |
| `0x6201EBAA` | 3 | `sub_6201EBAA` | [库] CRT/STL 运行库代码（3B） | library |
| `0x6201EBAD` | 37 | `__strcats` | [库] CRT/STL 运行库代码（37B） | library |
| `0x6201EBD2` | 204 | `___lc_strtolc` | [库] CRT/STL 运行库代码（204B） | library |
| `0x6201EC9E` | 83 | `___lc_lctostr` | [库] CRT/STL 运行库代码（83B） | library |
| `0x6201ECF1` | 548 | `___crtLCMapStringA` | [库] CRT/STL 运行库代码（548B） | library |
| `0x6201EF15` | 43 | `_strncnt` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6201EF50` | 188 | `_strchr` | [库] CRT/STL 运行库代码（188B） | library |
| `0x6201F010` | 128 | `_strstr` | [库] CRT/STL 运行库代码（128B） | library |
| `0x6201F090` | 56 | `_strncmp` | [库] CRT/STL 运行库代码（56B） | library |
| `0x6201F0C8` | 19 | `__statusfp` | [库] CRT/STL 运行库代码（19B） | library |
| `0x6201F0DB` | 20 | `__clearfp` | [库] CRT/STL 运行库代码（20B） | library |
| `0x6201F0EF` | 53 | `__control87` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6201F124` | 22 | `__controlfp` | [库] CRT/STL 运行库代码（22B） | library |
| `0x6201F13A` | 43 | `__fpreset` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6201F165` | 146 | `__abstract_cw` | [库] CRT/STL 运行库代码（146B） | library |
| `0x6201F1F7` | 137 | `__hw_cw` | [库] CRT/STL 运行库代码（137B） | library |
| `0x6201F280` | 53 | `__abstract_sw` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6201F2B5` | 8 | `__tolower` | [库] CRT/STL 运行库代码（8B） | library |
| `0x6201F2BD` | 111 | `_tolower` | [库] CRT/STL 运行库代码（111B） | library |
| `0x6201F32C` | 203 | `_tolower_0` | [库] CRT/STL 运行库代码（203B） | library |
| `0x6201F3F7` | 73 | `__ZeroTail` | [库] CRT/STL 运行库代码（73B） | library |
| `0x6201F440` | 86 | `__IncMan` | [库] CRT/STL 运行库代码（86B） | library |
| `0x6201F496` | 140 | `__RoundMan` | [库] CRT/STL 运行库代码（140B） | library |
| `0x6201F522` | 27 | `__CopyMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6201F53D` | 12 | `__FillZeroMan` | [库] CRT/STL 运行库代码（12B） | library |
| `0x6201F549` | 27 | `__IsZeroMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6201F564` | 141 | `__ShrMan` | [库] CRT/STL 运行库代码（141B） | library |
| `0x6201F5F1` | 364 | `__ld12cvt` | [库] CRT/STL 运行库代码（364B） | library |
| `0x6201F75D` | 22 | `sub_6201F75D` | [库] CRT/STL 运行库代码（22B） | library |
| `0x6201F773` | 22 | `sub_6201F773` | [库] CRT/STL 运行库代码（22B） | library |
| `0x6201F789` | 122 | `__ld12told` | [库] CRT/STL 运行库代码（122B） | library |
| `0x6201F803` | 45 | `sub_6201F803` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6201F830` | 46 | `__atoldbl` | [库] CRT/STL 运行库代码（46B） | library |
| `0x6201F85E` | 45 | `sub_6201F85E` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6201F88B` | 119 | `__fptostr` | [库] CRT/STL 运行库代码（119B） | library |
| `0x6201F902` | 92 | `__fltout2` | [库] CRT/STL 运行库代码（92B） | library |
| `0x6201F95E` | 182 | `___dtold` | [库] CRT/STL 运行库代码（182B） | library |
| `0x6201FA14` | 7 | `__fptrap` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6201FA1D` | 291 | `__alloc_osfhnd` | [库] CRT/STL 运行库代码（291B） | library |
| `0x6201FB40` | 124 | `__set_osfhnd` | [库] CRT/STL 运行库代码（124B） | library |
| `0x6201FBBC` | 127 | `__free_osfhnd` | [库] CRT/STL 运行库代码（127B） | library |
| `0x6201FC3B` | 66 | `__get_osfhandle` | [库] CRT/STL 运行库代码（66B） | library |
| `0x6201FC7D` | 167 | `__open_osfhandle` | [库] CRT/STL 运行库代码（167B） | library |
| `0x6201FD24` | 95 | `__lock_fhandle` | [库] CRT/STL 运行库代码（95B） | library |
| `0x6201FD83` | 34 | `__unlock_fhandle` | [库] CRT/STL 运行库代码（34B） | library |
| `0x6201FDBC` | 719 | `__sopen` | [库] CRT/STL 运行库代码（719B） | library |
| `0x6202008B` | 68 | `__getbuf` | [库] CRT/STL 运行库代码（68B） | library |
| `0x620200CF` | 41 | `__isatty` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620200F8` | 89 | `_wctomb` | [库] CRT/STL 运行库代码（89B） | library |
| `0x62020151` | 105 | `__wctomb_lk` | [库] CRT/STL 运行库代码（105B） | library |
| `0x620201C0` | 104 | `__aulldiv` | [库] CRT/STL 运行库代码（104B） | library |
| `0x62020230` | 117 | `__aullrem` | [库] CRT/STL 运行库代码（117B） | library |
| `0x620202A5` | 137 | `___crtMessageBoxA` | [库] CRT/STL 运行库代码（137B） | library |
| `0x62020330` | 254 | `_strncpy` | [库] CRT/STL 运行库代码（254B） | library |
| `0x6202042E` | 386 | `_signal` | [库] CRT/STL 运行库代码（386B） | library |
| `0x620205B0` | 98 | `_ctrlevent_capture@4` | [库] CRT/STL 运行库代码（98B） | library |
| `0x62020612` | 386 | `_raise` | [库] CRT/STL 运行库代码（386B） | library |
| `0x62020794` | 61 | `_siglookup` | [库] CRT/STL 运行库代码（61B） | library |
| `0x620207DA` | 9 | `___pxcptinfoptrs` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620207E3` | 145 | `___init_time` | [库] CRT/STL 运行库代码（145B） | library |
| `0x62020874` | 846 | `__get_lc_time` | [库] CRT/STL 运行库代码（846B） | library |
| `0x62020BC2` | 400 | `__free_lc_time` | [库] CRT/STL 运行库代码（400B） | library |
| `0x62020D52` | 469 | `___init_numeric` | [库] CRT/STL 运行库代码（469B） | library |
| `0x62020F27` | 55 | `_fix_grouping` | [库] CRT/STL 运行库代码（55B） | library |
| `0x62020F5E` | 203 | `___init_monetary` | [库] CRT/STL 运行库代码（203B） | library |
| `0x62021029` | 290 | `__get_lc_lconv` | [库] CRT/STL 运行库代码（290B） | library |
| `0x6202114B` | 55 | `_fix_grouping_0` | [库] CRT/STL 运行库代码（55B） | library |
| `0x62021182` | 78 | `__free_lc_lconv` | [库] CRT/STL 运行库代码（78B） | library |
| `0x620211D0` | 581 | `___init_ctype` | [库] CRT/STL 运行库代码（581B） | library |
| `0x62021415` | 3 | `sub_62021415` | [跳板] 转发到目标函数（3B） | thunk |
| `0x62021420` | 62 | `_strcspn` | [库] CRT/STL 运行库代码（62B） | library |
| `0x62021460` | 58 | `_strpbrk` | [库] CRT/STL 运行库代码（58B） | library |
| `0x6202149A` | 381 | `___get_qualified_locale` | [库] CRT/STL 运行库代码（381B） | library |
| `0x62021617` | 88 | `_TranslateName` | [库] CRT/STL 运行库代码（88B） | library |
| `0x6202166F` | 135 | `_GetLcidFromLangCountry` | [库] CRT/STL 运行库代码（135B） | library |
| `0x620216F6` | 516 | `_LangCountryEnumProc@4` | [库] CRT/STL 运行库代码（516B） | library |
| `0x620218FA` | 86 | `_GetLcidFromLanguage` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62021950` | 189 | `_LanguageEnumProc@4` | [库] CRT/STL 运行库代码（189B） | library |
| `0x62021A0D` | 55 | `_GetLcidFromCountry` | [库] CRT/STL 运行库代码（55B） | library |
| `0x62021A44` | 134 | `_CountryEnumProc@4` | [库] CRT/STL 运行库代码（134B） | library |
| `0x62021ACA` | 26 | `_GetLcidFromDefault` | [库] CRT/STL 运行库代码（26B） | library |
| `0x62021AE4` | 102 | `_ProcessCodePage` | [库] CRT/STL 运行库代码（102B） | library |
| `0x62021B4A` | 31 | `_TestDefaultCountry` | [库] CRT/STL 运行库代码（31B） | library |
| `0x62021B69` | 98 | `_TestDefaultLanguage` | [库] CRT/STL 运行库代码（98B） | library |
| `0x62021BCB` | 54 | `_IsThisWindowsNT` | [库] CRT/STL 运行库代码（54B） | library |
| `0x62021C01` | 230 | `_crtGetLocaleInfoA@16` | [库] CRT/STL 运行库代码（230B） | library |
| `0x62021CE7` | 57 | `_LcidFromHexString` | [库] CRT/STL 运行库代码（57B） | library |
| `0x62021D20` | 33 | `_GetPrimaryLen` | [库] CRT/STL 运行库代码（33B） | library |
| `0x62021D41` | 33 | `___addl` | [库] CRT/STL 运行库代码（33B） | library |
| `0x62021D62` | 94 | `___add_12` | [库] CRT/STL 运行库代码（94B） | library |
| `0x62021DC0` | 46 | `___shl_12` | [库] CRT/STL 运行库代码（46B） | library |
| `0x62021DEE` | 45 | `___shr_12` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62021E1B` | 199 | `___mtold12` | [库] CRT/STL 运行库代码（199B） | library |
| `0x62021EE2` | 1185 | `___strgtold12` | [库] CRT/STL 运行库代码（1185B） | library |
| `0x620223B3` | 60 | `___STRINGTOLD` | [库] CRT/STL 运行库代码（60B） | library |
| `0x620223EF` | 659 | `_$I10_OUTPUT` | [库] CRT/STL 运行库代码（659B） | library |
| `0x620226DB` | 293 | `__chsize_lk` | [库] CRT/STL 运行库代码（293B） | library |
| `0x62022800` | 143 | `__Getdays` | [库] CRT/STL 运行库代码（143B） | library |
| `0x6202288F` | 149 | `__Getmonths` | [库] CRT/STL 运行库代码（149B） | library |
| `0x62022924` | 562 | `__Gettnames` | [库] CRT/STL 运行库代码（562B） | library |
| `0x62022B71` | 250 | `sub_62022B71` | [库] CRT/STL 运行库代码（250B） | library |
| `0x62022C6B` | 1007 | `__expandtime` | [库] CRT/STL 运行库代码（1007B） | library |
| `0x6202305A` | 39 | `__store_str` | [库] CRT/STL 运行库代码（39B） | library |
| `0x62023081` | 111 | `__store_num` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620230F0` | 73 | `__store_number` | [库] CRT/STL 运行库代码（73B） | library |
| `0x62023139` | 719 | `__store_winword` | [库] CRT/STL 运行库代码（719B） | library |
| `0x62023408` | 312 | `___getlocaleinfo` | [库] CRT/STL 运行库代码（312B） | library |
| `0x62023540` | 6 | `sub_62023540` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62023546` | 453 | `___crtGetStringTypeW` | [库] CRT/STL 运行库代码（453B） | library |
| `0x6202370B` | 45 | `__itoa` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62023738` | 92 | `_xtoa` | [库] CRT/STL 运行库代码（92B） | library |
| `0x62023794` | 42 | `__ltoa` | [库] CRT/STL 运行库代码（42B） | library |
| `0x620237BE` | 27 | `__ultoa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620237D9` | 49 | `__i64toa` | [库] CRT/STL 运行库代码（49B） | library |
| `0x6202380A` | 134 | `_x64toa@20` | [库] CRT/STL 运行库代码（134B） | library |
| `0x62023890` | 27 | `__ui64toa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620238B0` | 208 | `__strcmpi` | [库] CRT/STL 运行库代码（208B） | library |
| `0x62023980` | 257 | `__strnicmp` | [库] CRT/STL 运行库代码（257B） | library |
| `0x62023A81` | 544 | `___ld12mul` | [库] CRT/STL 运行库代码（544B） | library |
| `0x62023CA1` | 124 | `___multtenpow12` | [库] CRT/STL 运行库代码（124B） | library |
| `0x62023D76` | 97 | `__setmode_lk` | [库] CRT/STL 运行库代码（97B） | library |
| `0x62023DD7` | 46 | `___tzset` | [库] CRT/STL 运行库代码（46B） | library |
| `0x62023E05` | 22 | `__tzset` | [库] CRT/STL 运行库代码（22B） | library |
| `0x62023E1B` | 647 | `__tzset_lk` | [库] CRT/STL 运行库代码（647B） | library |
| `0x620240C3` | 428 | `__isindst_0` | [库] CRT/STL 运行库代码（428B） | library |
| `0x6202426F` | 320 | `_cvtdate` | [库] CRT/STL 运行库代码（320B） | library |
| `0x620243AF` | 275 | `___crtGetLocaleInfoW` | [库] CRT/STL 运行库代码（275B） | library |
| `0x620244C2` | 286 | `___crtGetLocaleInfoA` | [库] CRT/STL 运行库代码（286B） | library |
| `0x62024601` | 125 | `_getenv` | [库] CRT/STL 运行库代码（125B） | library |
| `0x6202467E` | 63 | `__mbsnbicoll` | [库] CRT/STL 运行库代码（63B） | library |
| `0x620246BD` | 110 | `___wtomb_environ` | [库] CRT/STL 运行库代码（110B） | library |
| `0x6202472B` | 637 | `___crtCompareStringA` | [库] CRT/STL 运行库代码（637B） | library |
| `0x620249A8` | 43 | `_strncnt_0` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620249D3` | 391 | `___crtsetenv` | [库] CRT/STL 运行库代码（391B） | library |
| `0x62024B5A` | 88 | `_findenv` | [库] CRT/STL 运行库代码（88B） | library |
| `0x62024BB2` | 103 | `_copy_environ` | [库] CRT/STL 运行库代码（103B） | library |
| `0x62024C19` | 151 | `__mbschr` | [库] CRT/STL 运行库代码（151B） | library |
| `0x62024CB0` | 43 | `__strdup` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62024CE0` | 6 | `mmioInstallIOProcA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024CE6` | 6 | `mmioRead` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024CEC` | 6 | `mmioClose` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024CF2` | 6 | `mmioSeek` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024CF8` | 6 | `mmioSendMessage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024CFE` | 6 | `mmioOpenA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D04` | 6 | `timeEndPeriod` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D0A` | 6 | `timeSetEvent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D10` | 6 | `timeBeginPeriod` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D16` | 6 | `timeGetDevCaps` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D1C` | 6 | `timeKillEvent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D22` | 6 | `timeGetTime` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D28` | 6 | `lstrcpynA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D2E` | 6 | `IsBadWritePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D34` | 6 | `InitializeCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D3A` | 6 | `DeleteCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D40` | 6 | `lstrlenA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D46` | 6 | `CloseHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D4C` | 6 | `ReadFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D52` | 6 | `CreateFileA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D58` | 6 | `SetFilePointer` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D5E` | 6 | `LeaveCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D64` | 6 | `EnterCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D6A` | 6 | `InterlockedIncrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D70` | 6 | `InterlockedDecrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D76` | 6 | `SetEndOfFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D7C` | 6 | `lstrcatA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D82` | 6 | `GetModuleFileNameA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D88` | 6 | `WriteFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D8E` | 6 | `FlushFileBuffers` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D94` | 6 | `CreateEventA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024D9A` | 6 | `WaitForSingleObject` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DA0` | 6 | `SetEvent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DA6` | 6 | `WaitForMultipleObjects` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DAC` | 6 | `QueryPerformanceFrequency` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DB2` | 6 | `QueryPerformanceCounter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DB8` | 6 | `SetThreadAffinityMask` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DBE` | 6 | `GetCurrentThread_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DC4` | 6 | `GetProcessAffinityMask` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DCA` | 6 | `GetCurrentProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DD0` | 6 | `GetSystemInfo` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DD6` | 6 | `OutputDebugStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DDC` | 6 | `Sleep` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DE2` | 6 | `InterlockedExchange` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DE8` | 6 | `RtlUnwind` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DEE` | 6 | `HeapFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DF4` | 6 | `GetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024DFA` | 6 | `CreateThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E00` | 6 | `GetCurrentThreadId_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E06` | 6 | `TlsSetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E0C` | 6 | `ExitThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E12` | 6 | `HeapAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E18` | 6 | `ExitProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E1E` | 6 | `TerminateProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E24` | 6 | `GetCommandLineA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E2A` | 6 | `GetVersion` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E30` | 6 | `RaiseException` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E36` | 6 | `TlsAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E3C` | 6 | `TlsFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E42` | 6 | `SetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E48` | 6 | `TlsGetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E4E` | 6 | `HeapReAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E54` | 6 | `HeapSize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E5A` | 6 | `FatalAppExitA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E60` | 6 | `GetCPInfo` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E66` | 6 | `GetACP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E6C` | 6 | `GetOEMCP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E72` | 6 | `GetModuleHandleA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E78` | 6 | `GetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E7E` | 6 | `GetVersionExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E84` | 6 | `HeapDestroy` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E8A` | 6 | `HeapCreate` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E90` | 6 | `VirtualFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E96` | 6 | `VirtualAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024E9C` | 6 | `UnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EA2` | 6 | `GetProcAddress` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EA8` | 6 | `SetHandleCount` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EAE` | 6 | `GetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EB4` | 6 | `GetFileType` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EBA` | 6 | `GetStartupInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EC0` | 6 | `FreeEnvironmentStringsA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EC6` | 6 | `FreeEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024ECC` | 6 | `WideCharToMultiByte` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024ED2` | 6 | `GetEnvironmentStrings` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024ED8` | 6 | `GetEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EDE` | 6 | `SetUnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EE4` | 6 | `IsBadReadPtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EEA` | 6 | `IsBadCodePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EF0` | 6 | `MultiByteToWideChar` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EF6` | 6 | `GetStringTypeA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024EFC` | 6 | `GetStringTypeW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F02` | 6 | `LCMapStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F08` | 6 | `LCMapStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F0E` | 6 | `SetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F14` | 6 | `LoadLibraryA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F1A` | 6 | `SetConsoleCtrlHandler` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F20` | 6 | `IsValidLocale` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F26` | 6 | `IsValidCodePage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F2C` | 6 | `GetLocaleInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F32` | 6 | `EnumSystemLocalesA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F38` | 6 | `GetUserDefaultLCID` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F3E` | 6 | `GetTimeZoneInformation` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F44` | 6 | `GetLocaleInfoW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F4A` | 6 | `CompareStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F50` | 6 | `CompareStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F56` | 6 | `SetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62024F5C` | 8 | `__fileno` | [库] CRT/STL 运行库代码（8B） | library |