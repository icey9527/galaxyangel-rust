# B106 · IksBase · zlib 文件格式 wrapper + CMem 生命周期 (content_key=0a658ecbf8cb)

- 批次 ID: B106
- content_key: 0a658ecbf8cb
- 模块: IksBase
- 功能域: 队列标注 `memory`；**实测为 zlib 文件封装（5 个 wrapper）+ `CMem` 生命周期（4 个）+ 日志/调试（2 个）+ 异常/STL 剔除物（11 个）**
- 处理函数数: 22
- 已确认: 22 / 存疑: 0
- 完成时间: 2026-12-08T12:38:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm`
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- 22 个 EA 全部读函数体；对关键常量回查 `.data` 定义取真值

---

## ★★★ 本批解决了一个悬了两批的疑点：`'Z'` 压缩判据

我在 B104 报过「`LoadToCMem` 用首字节 `'Z'`(0x5A) 判压缩，不是 zlib 标准头 0x78，为何是 'Z' 不敢定论」。

**本批的 `ZUncompressMem2CMem` + `ZCompFn2Fn` 给了完整答案。**

### 魔数头与真值

数据区实证（汇编 `51126`、`51136`）：

```
dword_6202CD0C  dd 305Ah        ; 0x0000305A
dword_6202CD18  dd 366277h      ; 0x00366277
```

按小端字节展开：

| 全局 | 值 | 小端字节 | ASCII | 含义 |
|---|---|---|---|---|
| `dword_6202CD0C` | `0x305A` | `5A 30 00` | **`"Z0"`** | 文件魔数头（2 字符 + NUL，`strlen`=2） |
| `dword_6202CD18` | `0x366277` | `77 62 36` | **`"wb6"`** | 模式串 `fopen` 用；`6` = **默认压缩级别 6** |

所以 **`'Z'` 是自研封装格式的首字符**，不是 zlib 流头。zlib 流被包在 `"Z0"` 头之后。

### 完整文件格式（`ZUncompressMem2CMem` 汇编逐字读出）

```
偏移  长度  内容
----  ----  ---------------------------------------------
0x00   2    "Z0"                     魔数（strlen(magic)=2）
0x02   4    未压缩大小  (大端)         sub_620139D0 字节序转换后使用
0x06   4    CRC32      (大端)         同上
0x0A   ..   zlib 压缩流               起始 = v3 + v5 + 7 （v5 = strlen+1 = 3）
```

证据：伪 C `21755–21765`
- `qmemcpy(&v10, a1, strlen((const char*)&dword_6202CD0C))` → 取 2 字节比对魔数
- `v5 = strlen(...) + 1` → **3**（魔术长度 +1，含 NUL 计入偏移）
- `v6 = sub_620139D0(*(_DWORD*)&v3[v5 - 1])` → 读 `[+2..+5]` 并转字节序 → **未压缩大小**
- `v11 = sub_620139D0(*(_DWORD*)&v3[v5 + 3])` → 读 `[+6..+9]` 并转字节序 → **CRC32**
- `sub_62015640(v7, &v10, &v3[v5 + 7], a2 - (v5 - 1 + 8))` → 压缩流从 **`+10`** 开始，输入长度 = 总长 − 10

`sub_620139D0` 是**4 字节字节序反转**（汇编 `mov cl, [var+1] / mov [var+3], al / mov al, [arg+3] / mov [var], al ...`），即**大端存储、小端读取**（或反之）。`sub_620139C0` 是它的 `__cdecl` 包装。

**这彻底解释了 `LoadToCMem` 的 `cmp byte ptr [ebp+0], 5Ah` —— 它在查这个自研格式的魔数首字节。**

---

## zlib wrapper（5 个，任务书点名的业务边界）

### `0x620156E0` — `ZCompFn2Fn` (`?ZCompFn2Fn@@YAHPBD0H@Z`)
- **大小**: 613 B
- **摘要**: 文件→文件压缩。算源文件长度与 CRC32（逐字节喂 `sub_6200E280`），写 `"Z0"` 头 + 大端大小 + 大端 CRC，再用 raw deflate 流式压缩（4 KB 缓冲）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `21426–21484`。`v15 = dword_6202CD18`（`"wb6"`），`if (a3 >= 1 && a3 <= 9) BYTE2(v15) = a3 + 48;` → **压缩级别用 ASCII 数字替换 `'6'`**，即 `a3` 参数即 level 1–9。`v13 = -1` 起算 CRC（`sub_6200E280` 是 zlib 的 `crc32` 增量版）。
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **重要**: 级别不是数值直接传 deflate，而是**拼进 `"wb6"` 的第三个字符**（`a3+48` → `'1'`..`'9'`）。移植时要么保留这份字符串协议，要么直接映射到 `deflateInit` 的 level。
- 缓冲区：源/目标各一个 **4096 字节**（`v16[4096]`、`Buffer`）。

### `0x62015950` — `ZUncompFn2Fn` (`?ZUncompFn2Fn@@YAHPBD0@Z`)
- **大小**: 662 B
- **摘要**: 文件→文件解压。读头校验 `"Z0"`，读大端大小与 CRC，inflate 到 4 KB 缓冲流式写出，最后校验解压结果 CRC。
- **证据**: `[ASM-VERIFIED]` — 伪 C `21521–21549+`。`v14 = 0; v15 = 0;` 后 `sub_62017D20(&v14, ...)` 读头比对。
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high

### `0x62015BF0` — `ZUncompressFn2Mem` (`?ZUncompressFn2Mem@@YAHPADPAPAEPAH@Z`)
- **大小**: 685 B
- **摘要**: 文件→内存解压。读头 → **`malloc(Size)`** 一次性分配 → inflate 到该缓冲 → 返回缓冲与大小。
- **证据**: `[ASM-VERIFIED]` — 伪 C `21625–21668`。`sub_62017D20(&Buffer,...)` 读魔数 → `strcmp` 校验 → `sub_62017D20(&Size,4,1,v3)` + `sub_620139D0` 转序 → `sub_62017D20(&v18,1,4,v3)` 读 CRC → **`v5 = malloc(Size)`** → `*a2 = v5; *a3 = Size;`。
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **★ 重要**: 这里用 **`malloc`（CRT 堆）**，而 `ZUncompressMem2CMem` 用 **`CMem::Alloc`（自研池）**。**同一个 zlib 层暴露两种分配策略，调用方必须用配套的释放函数**（`free` vs `CMem::Free`），混用会崩。

### `0x62015EA0` — `ZUncompressMem2CMem` (`?ZUncompressMem2CMem@@YAHQAEHAAVCMem@@@Z`)
- **大小**: 346 B
- **摘要**: 内存→`CMem` 解压。校验魔数 → 读大小/CRC → `CMem::Alloc` → inflate → **重算解压后 CRC 并比对**，不匹配则 `CMem::Free` 并返回 `-6`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `21741–21787`。返回码谱系：`-4`（魔数不符）、`-3`（`CMem::Alloc` 失败）、`-6`（CRC 不符）、`1`（inflate 失败，已 Free）、**`0` = 成功**。
- **调用者**: `sub_62006B70+0x320`（IPF 打开流程）、`LoadToCMem`（B104 已建档，`0x62007550`）
- **置信度**: high
- **★ 重要（三批前提到的坑，现在闭环）**: **返回 0 才是成功**。B104 我标注过「`test eax,eax / jnz` 非 0 才跳过赋值」，本函数返回码表正面确认：0=成功、负数=各类失败、1=inflate 失败。**移植时极易写反。**

### `0x62016000` — `ZUncompressMem2Mem` (`?ZUncompressMem2Mem@@YAHQAEHPAPAEPAH@Z`)
- **大小**: 367 B
- **摘要**: 内存→内存解压。校验魔数 → 读大小/CRC → **`malloc`** → inflate → 校验 CRC。
- **证据**: `[ASM-VERIFIED]` — 伪 C `21793–21830+`（367 B 块）。与 `ZUncompressMem2CMem` 同构，仅分配器与出参形式不同。
- **调用者**: 仅导出表（无直接 `call`）
- **置信度**: high

---

## `CMem` 生命周期（4 个）

### `0x6200A800` — `CMem::CMem` (`??0CMem@@QAE@XZ`)
- **大小**: 62 B
- **摘要**: 默认构造。清 `+4`/`+8`/`+0xC`/`+0x10`，装 vftable，`CMem::ms_cs` 下 `++ms_ref`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `10692–10702`。
- **调用者**: `CIdxRead::Open+0x2E`、`LoadToCMem`（栈上临时对象）
- **置信度**: high

### `0x6200A8C0` — `CMem::CMem`（拷贝构造）(`??0CMem@@QAE@ABV0@@Z`)
- **大小**: 180 B
- **摘要**: **浅拷贝 + 记账表引用计数自增**。拷贝指针/大小，然后在 `CMem::ms_cs` 下把记账 map 中该指针对应的**计数值 `++`**。
- **证据**: `[ASM-VERIFIED]` — 伪 C `10727–10749`。`sub_6200B090(v5, v4)`（在 `ms_pMan` 中查找/插入该指针的结点）后 `++*(_DWORD *)(v5[0] + 16);`。
- **调用者**: `CIdxRead::CIdxRead(CIdxRead const&)`
- **置信度**: high
- **★ 记账结构的精确含义（比 B108 更准确）**：
  - `CMem::ms_pMan` 类型是 **`std::map<void*, long>`**（数据区符号 `?ms_pMan@CMem@@0PAV?$map@PAXJU?$less@PAX@std@@V?$allocator@J@2@@std@@A` 已证实）。
  - `sub_6200B090` 返回 `_Tree` 结点，`node + 0x10` 是 **`_Tree` 的 mapped value 槽**，而这个 value 类型就是 `long` —— **即「引用计数」是 map 的值本身**，不是结点里另开的字段。
  - `CMem::Alloc` 里 `*(_DWORD *)(v8[0] + 16) = 1;`（首次置 1）、`CMem::operator=` 里 `++`、析构里由 `Free` 递减 —— 三处一致。
  - **与 `CMem object +0x10` 完全是两回事**：对象 `+0x10` 存大小（`GetSize` 返回 `this[4]`，`Alloc` 写 `*((_DWORD*)this+4) = Size`）；记账 map 的 value `long` 存引用计数。**两个 `+0x10` 分属不同对象，移植时不可混淆。**

### `0x6200A980` — `CMem::operator=` (`??4CMem@@QAEAAV0@ABV0@@Z`)
- **大小**: 173 B
- **摘要**: 赋值。自赋值保护 → **先 `Free` 自己的旧块** → 拷指针/大小 → 记账表引用计数 `++`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `10753–10778`。`if (a2 != this) { if (*((_DWORD*)this+3)) CMem::Free(this); ... ++*(_DWORD*)(v6[0]+16); }`
- **调用者**: `sub_62007280+0x37`（`0x8001` 缓存路径）、`LoadToCMem`、`sub_6200A8xx`
- **置信度**: high

### `0x6200AA30` — `CMem::~CMem` (`??1CMem@@UAE@XZ`)
- **大小**: 105 B
- **摘要**: 析构。重装 vftable → `CMem::ms_cs` 下 `Free()` → `--ms_ref`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `10783–10790`。
- **调用者**: `CIdxRead::Open+0x8B`、`LoadToCMem`（临时对象）、`sub_6200A860`（vector 析构闭包）
- **置信度**: high

---

## 日志 / 调试（2 个）

### `0x6200D8C0` — `Logging` (`?Logging@@YAXPBD@Z`)
- **大小**: 61 B
- **摘要**: **全局日志入口**。首次调用时用静态存储 `byte_62030680` 就地构造 `CLog` 并 `atexit` 注册析构；随后转 `CLog::Logging`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14151–14160`。`CLog::CLog((CLog*)&byte_62030680)` + `atexit(unknown_libname_2)`。
- **调用者**: 游戏各模块（全局 API）
- **置信度**: high
- **备注**: `CLog` 对象**没有堆分配**，落在 `.data` 的 `byte_62030680` 处。`unknown_libname_2`（`0x6200D900`，10 B）= `CLog::~CLog(&byte_62030680)`。

### `0x6200D910` — `FlushDebugStr` (`?FlushDebugStr@@YAXXZ`)
- **大小**: 18 B
- **摘要**: 刷日志句柄。等价 `CLog::Flush`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14172–14176`。`if (CLog::ms_hFile != (HANDLE)-1) FlushFileBuffers(CLog::ms_hFile);`
- **调用者**: 仅导出表
- **置信度**: high
- **备注**: 与 B108 建档的 `?Flush@CLog@@SAXXZ`（`0x6200A680`）**功能完全相同**，是两个不同符号指向同一逻辑 —— `FlushDebugStr` 是全局自由函数，`CLog::Flush` 是静态成员。**Ikusabu 留了两个入口，移植时合并即可。**

---

## 剔除物（11 个，非业务）

| EA | 身份 | 依据 |
|---|---|---|
| `0x62001050` | `CIdxRead` vtable 析构闭包 | `.rdata:const CIdxRead::vftable` |
| `0x62006220` | `CIpfRead` vtable 析构闭包 | `.rdata:const CIpfRead::vftable` |
| `0x6200A860` | `CMem` vtable 析构闭包 | `.rdata:const CMem::vftable` |
| `0x6201635D` | CRT 桩（13 B） | 无调用者 |
| `0x6201636A` | `std::logic_error` 构造 | `.rdata:620274E4`、EXC |
| `0x620163C4` | `std::logic_error` 删除析构 | `.rdata:const std::logic_error::vftable` |
| `0x6201647A` | `std::length_error` 抛出 | `_CxxThrowException`+`_TI3_AVlength_error_std__` |
| `0x62016497` | `std::length_error` 删除析构 | `.rdata:const std::length_error::vftable` |
| `0x62016562` | `std::out_of_range` 构造 | `.rdata:620274F4` |
| `0x6201657F` | `std::out_of_range` 删除析构 | `.rdata:const std::out_of_range::vftable` |
| `0x6201886F` | `exception` 标量删除析构 | `.rdata:const exception::vftable` |

> 这 11 个印证了您新加的规则 -3（`??4exception@` 等符号表判定）和规则 -4（CRT 骨架）。**本批这 11 个都已被现有规则覆盖，未产生漏判。**

---

## 批次小结

- **已确认 22 / 存疑 0**
- **本批是纯业务吗：不是，但业务含量是近期最高的一批。** 真业务 **11 个**（5 zlib wrapper + 4 `CMem` 生命周期 + 2 日志），剔除物 11 个。

- **★ 关键线索（本批最高价值）**：
  1. **自研压缩格式完整还原**：`"Z0"`(2B) + 未压缩大小(4B 大端) + CRC32(4B 大端) + zlib 流。头部 **10 字节**。`sub_620139D0` 做 4 字节字节序反转。
  2. **默认压缩级别 = 6**，写在 `"wb6"` 字符串里；`ZCompFn2Fn` 的第 3 参 `1–9` 通过 `a3+48` 替换该字符。**这是字符串协议而非数值协议**，移植易错。
  3. **zlib 层暴露两套分配策略**：`ZUncompressFn2Mem`/`ZUncompressMem2Mem` 用 **`malloc`**，`ZUncompressMem2CMem` 用 **`CMem::Alloc`（自研池）**。**配错释放函数必崩。**
  4. **`ZUncompressMem2CMem` 返回 0 = 成功**（负数各类失败、1 = inflate 失败）。三批前我在 B104 标注的坑，此处由返回码表闭环确认。
  5. **`CMem` 是共享引用计数的**：拷贝构造/赋值都做 `++记账结点[+0x10]`，析构做 `Free` + `--ms_ref`。**即 `CMem` 可安全浅拷贝共享同一块**，由记账表引用计数保护。这是 B108 我称它「带记账表的管理器」的精确机制。
  6. **`Logging` 与 `FlushDebugStr` 是两个入口指向同一 `CLog` 静态实例**（`byte_62030680`，无堆分配）。

- **需要主程跟进**：
  1. **`CMem` 记账结构的两处 `+0x10` 不要混淆**：`CMem object +0x10` = 大小；`ms_pMan`（`std::map<void*, long>`）结点的 value 槽 = 引用计数。B108/B110 我说「`+0x10`=大小」指的是对象本身，正确；本批补充：**引用计数存在 map 的 value 里**。
  2. **域标注偏差（第七例）**：queue 标 `memory`，实际是 zlib 文件格式封装（主体）+ CMem + 日志。建议改 `compression / zlib-wrapper`。
  3. **`ZCompFn2Fn` 的级别字符串协议**需要打包工具侧确认（`"wb6"` 是否被 zlib 之外的代码解析）。本批只确认了它是 `fopen` 的 mode 参数 —— 但 `"wb6"` 不是合法 fopen mode（多余字符），**说明 `Mode` 变量被复用作「级别载体」**，真正传给 `fopen` 时可能只取前 2 字符或被 zlib 包装层解析。**此点存疑，请主程结合 `sub_6200FF10`（deflate 初始化）确认。** 我已标注但未下定论。
