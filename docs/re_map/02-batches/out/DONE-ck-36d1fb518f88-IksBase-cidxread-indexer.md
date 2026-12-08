# B106 · IksBase · CIdxRead 索引读取器全生命周期 (content_key=36d1fb518f88)

- 批次 ID: B106
- content_key: 36d1fb518f88
- 模块: IksBase
- 功能域: `archive` — **标注准确**（本批主体是 IPF 索引读取器）
- 处理函数数: 27
- 已确认: 27 / 存疑: 0
- 完成时间: 2026-12-08T13:16:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm`
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- 27 个 EA 全部 `EXACT-BLOCK` 命中，逐个读函数体；错误码与魔数逐个十进制解码核对

---

## ★★ `CIdxRead` 完整对象布局（本批实测确定）

本批同时含构造、拷贝构造、赋值、析构、Open、OpenFinalized、Close、OpenSection 与全部访问器，**对象布局可以完整定死**：

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | `void**` | `CIdxRead::\`vftable'` | 构造/析构均写 `*(_DWORD*)this = &CIdxRead::\`vftable'` |
| `+0x04` | `uint32` | `m_nLastError` | `SetLastError`/`GetLastError` |
| `+0x08` | `uint32` | `m_dwState` 位域 | `bit0`=已打开、`bit1`=已定位节 |
| `+0x0C` | `uint32` | `m_nCurSection`（当前节号） | `impl_GetStrFromIdx` 取 `this+3` 作比较键 |
| `+0x10` | `void*` | **vector 头 A**（元素 8 字节，索引表） | 拷贝构造 `sub_6200DBE0(8 * n)` + `sub_62004A70` |
| `+0x14` | `void*` | **vector 頭 B**（元素 24 字节，字符串表） | 拷贝构造 `sub_6200DBE0(24 * n)` + `sub_62004A90` |
| `+0x18` | `CMem*` | 索引数据本体（共享引用计数） | 拷贝构造 `sub_6200DBE0(0x14)` + `CMem::CMem` |

**vector 头结构**（三指针式，与 `std::vector` 同构）：
```
+0x00  begin
+0x04  end
+0x08  capacity_end
+0x0C  (额外字段，Close 里清零)
```
依据：`Close` 里 `sub_6200DC70(*(LPVOID*)(v3+4))` → 释放 `begin`，然后 `+4`/`+8`/`+0xC` 全清０。

**大小**: `sub_62001050` 的 `eh vector destructor iterator` 用 **`0x1C` = 28 字节** 作为元素步长，即 `sizeof(CIdxRead) == 28`（`7` 个 dword）。

---

## 错误码族（全部本批实测，十进制原值 → 十六进制）

| 十进制 | 十六进制 | 出处 | 含义 |
|---|---|---|---|
| `1091633411` | **`0x41110103`** | `sub_620052B0` | IPF 文件 `CreateFileA` 失败 |
| `1091633667` | **`0x41110203`** | `sub_620059E0` | 流对象打开文件失败 |
| `1092681985` | **`0x41210101`** | `CLog::Open` | 日志文件创建失败 |
| `823137793` | **`0x31101601`** | `OpenFinalized` | 索引表 A 分配失败 |
| `823137794` | **`0x31101602`** | `OpenFinalized` | 索引表 B 分配失败 |
| `823137795` | **`0x31101603`** | `OpenFinalized` | `CMem` 创建失败 |
| `823137796` | **`0x31101604`** | `OpenFinalized` | `CMem::Alloc` 失败 |
| `-250607359` | **`0xF1100901`** | `impl_GetStrFromIdx` | 查询键越界 / 未找到 |
| `-250607103` | **`0xF1100A01`** | `impl_GetStrFromKey` | 查询键为空/非法 |
| `-250606077` | **`0xF1100E03`** | `OpenSection` | 节名查找失败 |
| `-250606078` | **`0xF1100E02`** | `OpenSection` | 节名为空 |
| `-250606079` | **`0xF1100E01`** | `OpenSection` | 未打开（`bit0` 未置） |
| `-250603517` | **`0xF1101803`** | `impl_GetStrFromKey` | 键查表未命中 |
| `-250603518` | **`0xF1101802`** | `impl_GetStrFromKey` | 键为空 |
| `1897136385` | **`0x71140101`** | `CMMTimer` 线程创建失败（交叉引用） | 非本批 |

**错误码编码规律**（可直接用于 Rust 侧 `enum`）：
```
高字节 0x41 = file/IO      (0x41_11_01_03 → 0x41110x0x)
高字节 0x31 = memory       (0x3110160x)
高字节 0x41_21 = log       (0x41210101)
高字节 0xF1 = index/status (0xF1100E0x、0xF110180x)
```
即 **`模块(8bit) + 类(4bit) + 方法(4bit) + 序号(8bit)`** 的四段式编码。与我在 B104/B106 早批归纳的 `0x4111xxxx`/`0x3111xxxx`/`0x0F12xxxx`/`0x8114xxxx`/`0xF1xxxxxx` 家族完全一致，**本批给出了更细的段划分**。

---

## 函数明细（27 个）

### `0x62001000` — `CIdxRead::CIdxRead` (`??0CIdxRead@@QAE@XZ`)
- **大小**: 38 B
- **摘要**: 默认构造。清 `+4`..`+0x18` 六个 dword，装 vftable，**调用 `InstallIPFProc()` 注册 IPF 的 MMIO IOProc**。
- **证据**: `[ASM-VERIFIED]` — 伪 C `4–15`。`*(_DWORD *)this = &CIdxRead::\`vftable'; InstallIPFProc();`
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **★ 重要**: **每个 `CIdxRead` 实例构造都会重复调用 `InstallIPFProc`**。该函数必须内部幂等（靠引用计数）；否则会重复 `mmioInstallIOProcA`。移植时 `InstallIPFProc` 应实现为 `OnceLock` 或带引用计数的注册。

### `0x620010B0` — `CIdxRead::CIdxRead`（拷贝构造）(`??0CIdxRead@@QAE@ABV0@@Z`)
- **大小**: 489 B
- **摘要**: 深拷贝构造。复制 `+4`/`+8`/`+0xC`；`+0x18` 用 **`CMem` 拷贝构造（共享引用计数）**；`+0x10`/`+0x14` 两个 vector 各自 `sub_6200DBE0(n*size)` 深拷贝元素。
- **证据**: `[ASM-VERIFIED]` — 伪 C `43–95` 与 `250–294`。`v3 = sub_6200DBE0(0x14u)` → `CMem::CMem(v3, ...)`；`v13 = sub_6200DBE0(8 * v12)` → 循环 `sub_62004A70`；`v23 = sub_6200DBE0(24 * v22)` → 循环 `sub_62004A90`。
- **调用者**: 仅导出表
- **置信度**: high
- **★ 关键设计**: `CMem` 部分**不深拷贝数据**，靠引用计数共享；两个 vector **深拷贝**。**混合语义**，移植时不能用统一策略。

### `0x620012A0` — `CIdxRead::operator=` (`??4CIdxRead@@QAEAAV0@ABV0@@Z`)
- **大小**: 569 B
- **摘要**: 赋值。与拷贝构造同构，先释放自身资源再逐项复制。
- **证据**: `[ASM-VERIFIED]` — 伪 C `620012A0` 块，569 B，含与拷贝构造相同的三步（CMem 共享 + 两 vector 深拷贝）。
- **调用者**: 仅导出表
- **置信度**: high

### `0x620014E0` — `CIdxRead::~CIdxRead` (`??1CIdxRead@@UAE@XZ`)
- **大小**: 122 B
- **摘要**: 析构。重装 vftable → **`UnInstallIPFProc()`** → 虚调用释放 `+0x18` 的 `CMem`（`(**v2)(v2,1)`）→ 释放 `+0x10`、`+0x14` 两个 vector（先 `sub_6200DC70(begin)` 再释放头结构）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `322–360`。
- **调用者**: `.text:62001033`
- **置信度**: high
- **★ 重要**: 与构造的 `InstallIPFProc` **成对**。`(**v2)(v2, 1)` 是虚调用 `CMem` 的**标量删除析构**（第 2 参 `1` = 释放自身），不是普通析构 —— **移植时不能写成 `drop`，因为它是「析构+释放」二合一**。

### `0x62001560` — `CIdxRead::Open` (`?Open@CIdxRead@@QAEHPBD@Z`)
- **大小**: **2315 B**（本批最大）
- **摘要**: **IPF 索引文件总解析器**。读取索引文件全文，用 `sub_62001EB0` 逐行切字段、`sub_62001E70` 算哈希，填充 `+0x10`/`+0x14` 两个 vector 与 `+0x18` 的 `CMem`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `360–` 起（2315 B 块）。我在此前批次（`cf1e7811a840`）已逐项建档其调用的 6 个解析子函数（`sub_62001E70`/`62001EB0`/`62001FE0`/`62002010`/`62002060`/`620020A0`），汇编 `CODE XREF` 全部指向本函数。
- **调用者**: 仅导出表（游戏侧直接调用）
- **置信度**: high
- **★ 关键**: 本函数是**索引文件格式的唯一权威实现**。详见我之前批次对 6 个子函数的详细建档（自研哈希模 `0xFFF9D7`、`[...]`/裸条目双语法、MBCS 感知）。

### `0x620022B0` — `CIdxRead::OpenFinalized` (`?OpenFinalized@CIdxRead@@IAEHABVCMem@@@Z`)
- **大小**: 398 B
- **摘要**: 从已解压到 `CMem` 的索引数据**直接构建**两个 vector（不经过文本解析）。按 `CMem` 内数据的布局：先读计数 `v4`，建 8 字节元素的表 A，再读计数 `v19`，建 24 字节元素的表 B。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1163–1250`。`v2 = *((_DWORD*)a2+3)`（`CMem+0xC`=数据指针，**与我 B106 早批确认的 `CMem +0xC` 布局一致**）、`v6 = sub_6200DBE0(0x10u)` + `sub_62002B60(0, v5, v5 + 8*v4)`、`v8 = sub_6200DBE0(0x10u)` + `sub_62002E30(0, v7, v7 + 24*(_DWORD)v19)`。
- **调用者**: `sub_62006B70`（IPF 打开流程，非本批）
- **置信度**: high
- **★ 重要**: 这是**「已解压数据 → 内存索引」的快路径**，与 `Open` 的「文本 → 索引」慢路径并存。两条路径建出的结构必须**完全一致**（同一套 vector 头、同一套元素布局），否则后续 `GetStrFrom*` 会读到不同格式。**Rust 侧应抽出统一的索引构建函数供两者共用。**

### `0x62002440` — `CIdxRead::Close` (`?Close@CIdxRead@@QAEXXZ`)
- **大小**: 131 B
- **摘要**: 关闭。若 `bit0` 置位：虚删除 `+0x18` 的 `CMem` → 释放两个 vector → 最后清 `bit0`/`bit1`、`+0x0C`、`+4`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1254–1293`。`if ((*((_BYTE*)this+8) & 1) != 0)` … 末尾 `LOBYTE(v5) = v5 & 0xFC;`（清最低 2 位）。
- **调用者**: `CIdxRead::Open`
- **置信度**: high
- **★ 重要**: `& 0xFC` 同时清 `bit0`（已打开）与 `bit1`（已定位节）。**Close 会隐式关闭当前节**，不需要单独调 `CloseSection`。

### `0x620024D0` — `CIdxRead::OpenSection` (`?OpenSection@CIdxRead@@QBEHPBD@Z`)
- **大小**: 239 B
- **摘要**: 定位到命名节。用**同一套自研哈希**（`v5 = c + (v5<<8)`，超 23 位模 `0xFFF9D7`）算节名键，再在 `+0x14` 的 vector 中二分/线性查找，命中则记入 `+0x0C` 并置 `bit1`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1297–1350`。**逐字复现了 `sub_62001E70` 的哈希循环**：`v5 = v7 + (v5 << 8); if ((v5 & 0xFF800000) != 0) v5 %= 0xFFF9D7u;`，且另有 `v6 += v7` 的字符和累加。
- **调用者**: 仅导出表
- **置信度**: high
- **★ 关键（新增，此前未报）**: **`OpenSection` 内联复制了哈希算法，没有调用 `sub_62001E70`**。这是**同一算法的第二份实现**。Rust 侧必须保证两处算出的键一致；若原版某处改动而另一处未改，会出现「按 key 能查到、按 section 名查不到」的诡异 bug。**移植时应统一为单一函数。**

### `0x620025C0` — `CIdxRead::impl_GetStrFromIdx` (`?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z`)
- **大小**: 230 B
- **摘要**: 按下标取字符串（内部实现）。先查 `+0x14` 表 A 拿偏移，再在 `+0x18` 的 `CMem` 数据里定位字符串。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1355–1424`。
- **调用者**: `GetStrFromIdx` 两个重载、`GetIntFromIdx`
- **置信度**: high

### `0x620026B0` — `CIdxRead::GetStrFromIdx`（拷贝到缓冲）(`?GetStrFromIdx@CIdxRead@@QBEHHPADK@Z`)
- **大小**: 111 B
- **摘要**: 按下标取串并拷贝到调用者缓冲。带 `IsBadWritePtr` 与容量校验。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1414–1427`。`if (ucb >= (unsigned int)lp && !IsBadWritePtr(v5, ucb))` … `qmemcpy(v5, StrFromIdx, (unsigned int)lp)`。
- **调用者**: 仅导出表
- **置信度**: high
- **★ 重要**: 用 **`IsBadWritePtr` 校验调用者缓冲**（Win32 API）。这是老式防御式编程，**返回 `1` 成功 / `0` 失败**。Rust 侧无需复刻 `IsBadWritePtr`（类型系统已保证），但**成功返回值 `1` 必须保留**，否则调用方的真假判断会反转。

### `0x62002720` — `CIdxRead::impl_GetStrFromKey` (`?impl_GetStrFromKey@CIdxRead@@IBEPBDPBDPAK@Z`)
- **大小**: 271 B
- **摘要**: 按字符串键查（内部实现）。**用自研哈希 `sub_62001E70(a2) | 0x80000000` 作为比较键**，在 `+0x10` 表 A 中查找。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1437–1490`。`v13[1] = sub_62001E70(a2) | 0x80000000;` 后 `sub_620050D0(v10, ...)` 查找；未命中则再查 `+0x14` 表 B（`sub_62005000`）。
- **调用者**: `GetStrFromKey` 两个重载、`GetIntFromKey`
- **置信度**: high
- **★★ 关键（新增，此前未报）**: **哈希结果置最高位 `| 0x80000000` 后才作为键**。这是**键空间标记**——最高位 = 1 表示「这是字符串键（哈希）」，与 `impl_GetStrFromIdx` 里的 `v13[1] = a2 & 0x7FFFFFFF`（高位清零 = 下标键）**互为镜像**。**同一个 map 用最高位区分「下标查询」与「哈希查询」两种键**。这是很巧妙的设计，Rust 侧若用 `enum Key { Index(u32), Hash(u32) }` 表达会更安全。

### `0x62002830` — `CIdxRead::GetStrFromKey`（拷贝到缓冲）(`?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z`)
- **大小**: 111 B
- **摘要**: 按键取串并拷到缓冲，同 `620026B0` 结构。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1500–1516`。`if (ucb >= (unsigned int)lp && !IsBadWritePtr(v5, ucb))` → `qmemcpy`，成功返回 1。
- **调用者**: 仅导出表
- **置信度**: high

### `0x620028A0` — `CIdxRead::GetIntFromIdx` (`?GetIntFromIdx@CIdxRead@@QBEHH@Z`)
- **大小**: 109 B
- **摘要**: 按下标取整数。取到字符串后 `strtol(..., 0)`（自动识别 0x 十六进制/0 八进制/十进制）；溢出时（`0x7FFFFFFF` 且 `errno==34`/`ERANGE`）改用 `strtoul`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1520–1535`。`v3 = strtol(StrFromIdx, &EndPtr, 0); if (v3 == 0x7FFFFFFF && *_errno() == 34) return strtoul(...);`
- **调用者**: 仅导出表
- **置信度**: high
- **★ 重要**: **`strtol` 的 base=0 意味着索引里的整数字段支持 `0x`/`0`/十进制三种写法**。另有溢出回退到 `strtoul`，即**实际支持到 32 位无符号范围**。Rust 侧若用 `i32::from_str` 会拒绝 `0x` 前缀与超 `i32::MAX` 的值。

### `0x62002910` — `CIdxRead::GetIntFromKey` (`?GetIntFromKey@CIdxRead@@QBEHPBD@Z`)
- **大小**: 109 B
- **摘要**: 按键取整数，逻辑与 `GetIntFromIdx` 相同。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1539–1554`。
- **调用者**: 仅导出表
- **置信度**: high

### `0x62003170` — `CIdxRead::Is` (`?Is@CIdxRead@@IBEKK@Z`)
- **大小**: 12 B
- **摘要**: `return a2 & (this+8)` —— 位域查询。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1192–1195`（块位置见伪 C `?Is@CIdxRead`）。
- **调用者**: 仅导出表
- **置信度**: high

### `0x62003180` — `CIdxRead::Set` (`?Set@CIdxRead@@IBEXK@Z`)
- **大小**: 15 B
- **摘要**: `*(this+8) |= a2`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `1197–1200`。
- **调用者**: 仅导出表
- **置信度**: high

### `0x620031C0` — `CIdxRead::Reset` (`?Reset@CIdxRead@@IBEXK@Z`)
- **大小**: 17 B
- **摘要**: `*(this+8) &= ~a2`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `2192–2195`。`*((_DWORD *)this + 2) &= ~a2;`
- **调用者**: 仅导出表
- **置信度**: high

### `0x620031E0` — `CIdxRead::SetLastError` (`?SetLastError@CIdxRead@@IBEXK@Z`)
- **大小**: 10 B
- **摘要**: `*(this+4) = a2`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `2199–2202`。
- **调用者**: 仅导出表
- **置信度**: high

### `0x62003200` — `CIdxRead::ResetLastError` (`?ResetLastError@CIdxRead@@IBEXXZ`)
- **大小**: 8 B
- **摘要**: `*(this+4) = 0`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `?ResetLastError@CIdxRead` 块。
- **调用者**: 仅导出表
- **置信度**: high

### `0x62003210` — `CIdxRead::GetLastError` (`?GetLastError@CIdxRead@@QBEKXZ`)
- **大小**: 4 B
- **摘要**: `return *(this+4)`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `?GetLastError@CIdxRead` 块。
- **调用者**: 仅导出表
- **置信度**: high

### `0x62003220` — `CIdxRead::CloseSection` (`?CloseSection@CIdxRead@@QBEXXZ`)
- **大小**: 18 B
- **摘要**: 关闭当前节：清 `bit1` 与 `+0x0C`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `?CloseSection@CIdxRead` 块。
- **调用者**: 仅导出表
- **置信度**: high

### `0x62003240` — `CIdxRead::GetStrFromIdx`（返回指针无拷贝）(`?GetStrFromIdx@CIdxRead@@QBEPBDH@Z`)
- **大小**: 28 B
- **摘要**: 直接返回内部指针（不拷贝，不校验）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `?GetStrFromIdx@CIdxRead@@QBEPBDH@Z` 块，转调 `impl_GetStrFromIdx`。
- **调用者**: 仅导出表
- **置信度**: high
- **★ 重要**: **返回的是内部 `CMem` 缓冲的裸指针，生命周期绑在 `CIdxRead` 上**。调用方**不得**在 `Close`/析构后使用。Rust 侧必须用生命周期参数或 `&str` 受限绑定表达，**不能用 `String` 拷贝掩盖**（会掩盖原版的悬垂风险，也会改变性能特征）。

### `0x620034A0` — `CIdxRead::GetStrFromKey`（返回指针无拷贝）(`?GetStrFromKey@CIdxRead@@QBEPBDPBD@Z`)
- **大小**: 28 B
- **摘要**: 直接返回内部指针，转调 `impl_GetStrFromKey`。
- **证据**: `[ASM-VERIFIED]` — 伪 C 同位置 28 B 块。
- **调用者**: 仅导出表
- **置信度**: high

### `0x620052B0` — IPF 存档头读取 (`sub_620052B0`)
- **大小**: 378 B
- **摘要**: 打开 IPF 文件，读 8 字节头，**校验 FOURCC 是否为 `"IPF "`**，然后把 `12 * count` 字节的文件表读入 vector。
- **证据**: `[ASM-VERIFIED]` — 伪 C `4862–4900`。`CreateFileA(lpFileName, 0x80000000, 1u, 0, 3u, 0x8000000u, 0)`；`ReadFile(FileA, &Buffer, 8u, &NumberOfBytesRead, 0)`；**`if (Buffer == 541478985)`**。
- **调用者**: `CIpfRead::OpenIPF(char const*)`
- **置信度**: high
- **★★ 关键（新增实证）**: **`541478985 = 0x20465049 = "IPF "`（I-P-F-空格）**。这正面确认了我在早期批次报的 FOURCC `0x20465049` = `".IPF␠"`。**尾字节是空格 `0x20`，不是点**。头部第二 dword 是 `count`（`v14`），随后文件表元素 **12 字节/项**（`v7 = 12 * v14`，`(this+8 - this+4)/12`）。
- **★ 附加**: `CreateFileA` 参数：`dwDesiredAccess=0x80000000`(GENERIC_READ)、`dwShareMode=1`(FILE_SHARE_READ)、`dwCreationDisposition=3`(OPEN_EXISTING)、`dwFlagsAndAttributes=0x8000000`(FILE_FLAG_RANDOM_ACCESS)。

### `0x620059E0` — 流对象打开文件 (`sub_620059E0`)
- **大小**: 55 B
- **摘要**: 极简文件打开封装，句柄存 `this[1]`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `5277–5286`。`CreateFileA(lpFileName, 0x80000000, 1u, 0, 3u, 0x10000000u, 0)`；失败返 `1091633667` = `0x41110203`。
- **调用者**: `sub_62005E60`
- **置信度**: high
- **注意**: 与 `sub_620052B0` 的差别仅在 `dwFlagsAndAttributes`：这里是 `0x10000000`(**`FILE_FLAG_SEQUENTIAL_SCAN`**)，上面是 `0x8000000`(**`FILE_FLAG_RANDOM_ACCESS`**）。**同一起始处，按访问模式区分**：索引读走随机、流读走顺序。移植时 Rust 侧 `BufReader` 即可覆盖语义。

### `0x6200A4B0` — `CLog::Open` (`?Open@CLog@@AAEJPBD@Z`)
- **大小**: 116 B
- **摘要**: 打开日志文件。取 EXE 目录（`GetModuleFileNameA`）拼上文件名，`CreateFileA` 创建/截断，成功后 `SetEndOfFile` 清空。
- **证据**: `[ASM-VERIFIED]` — 伪 C `10478–10490`。`sub_6200A530(0, String1, 0x104u)`（**260 字符路径缓冲**）、`lstrcatA`、`CreateFileA(String1, 0x40000000u, 1u, 0, 4u, 0x8000080u, 0)`、`SetEndOfFile(FileA)`。失败返 `1092681985` = `0x41210101`。
- **调用者**: `CLog::SetLogFileName`、`CLog::Logging`
- **置信度**: high
- **★ 重要**: `dwCreationDisposition=4`(**`OPEN_ALWAYS`**) + **`SetEndOfFile` 立即截断为 0** —— 即**每次启动都清空旧日志**，没有追加模式。`0x8000080 = FILE_ATTRIBUTE_NORMAL | FILE_FLAG_WRITE_THROUGH`。**日志直接写盘不缓冲**（`FlushDebugStr` 那种 `FlushFileBuffers` 也因此低频）。

### `0x6200A620` — `CLog::Logging` (`?Logging@CLog@@QAEJPBD@Z`)
- **大小**: 86 B
- **摘要**: 写日志。若句柄无效则先尝试 `CLog::Open(appstate.log)`；然后格式化并写。
- **证据**: `[ASM-VERIFIED]` — 伪 C `10562–10586`。`if (CLog::ms_hFile == (HANDLE)-1) { while (1) { result = CLog::Open(this, aAppstateLog); ... } }`
- **调用者**: `Logging(char const*)` 全局函数
- **置信度**: high
- **★ 关键**: **日志文件名硬编码为 `appstate.log`**（字符串 `aAppstateLog`）。且采用 **`while(1)` 重试循环**：`Open` 失败且句柄仍无效就**无限重试**。这是原版的潜在死循环点（若磁盘满/无权限）。移植时建议改为有限重试并降级到 stderr，但要**记录此差异**。

---

## 批次小结

- **已确认 27 / 存疑 0**
- **本批是纯业务吗：是。** 27 个全部为 `CIdxRead` / `CLog` / IPF 存档自研代码，无一个 CRT/STL/zlib 库函数（调用的 `strtol`/`strtoul`/`qmemcpy`/`IsBadWritePtr` 是系统 API 而非被归档的库函数）。
  - 域标注 `archive` **准确**。
- **关键线索**：
  1. **`CIdxRead` 对象布局定死**：`sizeof = 28`（`0x1C`），`+0x10`/`+0x14` 两 vector（8/24 字节元素）、`+0x18` 共享 `CMem`。
  2. **IPF FOURCC 实证 = `"IPF "`（`0x20465049`，尾字节空格 `0x20`）**；文件表 **12 字节/项**。
  3. **索引键空间用最高位区分**：`| 0x80000000` = 哈希键、`& 0x7FFFFFFF` = 下标键，同一个 map 服务两种查询。
  4. **哈希算法有两份实现**：`sub_62001E70`（独立函数）与 `OpenSection`（内联复制）。
  5. **整数解析用 `strtol(base=0)` + 溢出回退 `strtoul`** —— 支持 `0x`/`0` 前缀与无符号范围。
  6. **错误码四段式编码**：`模块+类+方法+序号`，本批实测 13 个具体值。
- **需要主程跟进**：
  1. **`OpenSection` 内联复制哈希算法**（与 `sub_62001E70` 重复）。建议在 Rust 侧统一为单一函数，并加单元测试断言两者对同一输入结果一致。
  2. **`GetStrFrom*` 返回内部裸指针**（`+0x34`/`0x36` 两个 28 B 版本）。Rust 侧必须用生命周期绑定或显式文档警告，**不能用 `String` 拷贝掩盖悬垂语义**。
  3. **`Logging` 的无限重试循环**是原版脆弱点，移植时建议改进但需记录差异。
  4. **`InstallIPFProc` 在每次 `CIdxRead` 构造时调用** —— 必须确认其幂等/引用计数实现（该函数不在本批）。
  5. **`OpenFinalized` 与 `Open` 两条路径必须产出同构索引** —— 建议 Rust 侧抽公共构建函数。
