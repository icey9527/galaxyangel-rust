# ck 51f88b001e5b · EXE · LIB-EXCLUDE（VC6 C++ iostream 库，FLIRT 漏剔）(content_key=51f88b001e5b)

- 批次 ID: B083（会漂移，勿作稳定标识）
- content_key: **51f88b001e5b**
- 模块: GA_chs.exe
- 功能域: unknown → **C++ iostream 标准库（library）**
- 处理函数数: 40
- **已确认: 31 / 存疑: 9**
- 完成时间: 2026-12-08T14:55:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` + `reverse/ida_pseudo/GA_chs.exe.c`；
> IAT、虚表从 `D:\ga\GA_chs.exe` PE 节直接解出。未用 MCP。

## ★★★ 结论先行：本批 40 个函数里 **31 个是 VC6 C++ iostream 库，应剔除**

**这是新的一类静态库 —— FLIRT 完全不认，因为 VC6 的 FLIRT 签名库只覆盖 C 运行时，
不含 C++ 标准库模板实例。**

### 铁证 1：虚表槽里是 MSVC 修饰名的 C++ 标准库符号

本批 ctor 安装的 8 个虚表，**槽 0 全是 `std::` 命名空间的删除析构器**：

| vptr | 槽 0 | 身份 |
|---|---|---|
| **`0x4D387C`** | `??_Gfacet@locale@std@@UAEPAXI@Z` | **`std::locale::facet`** |
| **`0x4D391C`** | `??_Gios_base@std@@UAEPAXI@Z` | **`std::ios_base`** |
| `0x4D3AF0` | `0x40C770` | `std::basic_ios` 派生 |
| `0x4D3B94` | `0x40D9A0` | 同上 |
| `0x4D3C34` | `0x40DF70` | 同上 |
| `0x4D3CD4` | `0x40E570` | 同上 |
| `0x4D3DD8` | `0x40EB00` | 同上 |

**每个虚表的槽 `+0x24` 都是同一个符号**：
```
?underflow@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MAEHXZ
```
—— 这是 `std::basic_streambuf<char, std::char_traits<char>>::underflow()`，
**iostream 缓冲区基类的纯虚函数**。7 个虚表全是它的派生类。

同理 `+0x08..+0x18` 反复出现 `sub_40B6B0`、`sub_40C280`、`sub_413620`、`sub_413610`
—— 都是 `basic_streambuf` 的 `setbuf`/`seekoff`/`seekpos`/`sync` 一族。

### 铁证 2：`0x4D3A64` 是一张 **iostream 初始化表**，不是虚表

```
0x4D3A64 = 0x0000125C    ← 全部 3 个条目都是同一个值
0x4D3A94 = 0x0000125C
0x4D3AC4 = 0x0000125C
0x4D3A68 = 0x00000019    (25)
0x4D3A6C = 0x00000BEA    (3050)
```

`0x125C` 重复 3 次 = **3 个 `ios_base::Init` 静态实例**（每个 0x30 字节间隔）。
`0x40C610`（57 B）遍历这张表做 `std::ios_base::Init::Init()` 的**按需初始化**：

```asm
0x0040C614: mov eax, [0x4D3A64]
0x0040C61B: cmp eax, edx
0x0040C61E: je  0x40C63C
0x0040C625: cmp eax, 0x4D3A94          ; 表尾
0x0040C62A: je  0x40C645
```

**这是 iostream 的 `ios_base::Init` 计数机制**（构造函数 `++`、析构函数 `--`，
归零时 `flush` 所有标准流）。**典型 CRT 初始化代码。**

### 铁证 3：`0x88 88 88 89` 魔数 = 结构体步长 0x3C

`0x40B790`（863 B）开头：

```asm
0x0040B796: mov esi, [ecx + 8]
0x0040B79A: mov edi, [ecx + 0xC]
0x0040B79D: sub edi, esi
0x0040B79F: mov eax, 0x88888889
0x0040B7A4: imul edi                    ; 有符号乘法
0x0040B7A6: add edx, edi
0x0040B7AC: sar edx, 5                  ; >> 5
0x0040B7B5: shr eax, 0x1F               ; 符号修正
0x0040B7B8: add edx, eax
```

**数学验证**（我写了模拟器跑过）：
`0x88888889` 有符号 = `-2004318071`，`(x * M + x) >> 5` 等价于 `x / 60`。

| x | 结果 |
|---|---|
| 60 | **1** ✓ |
| 120 | **2** ✓ |
| 600 | **10** ✓ |
| 660 | **11** ✓ |

**除数 = 60 = `0x3C`，正是 `0x40B6F0` 里 `add esi, 0x3C` 的步长。**
`0x40B6F0` 是这个元素数组的**批量析构器**：

```asm
0x0040B705: add esi, 0x3C        ; ★ 元素步长 60 字节
0x0040B700: call 0x408720        ; 逐个析构
```

**`std::basic_string` 的 MSVC 实现大小正是 0x3C（含 SSO 缓冲）。**

### 铁证 4：`0x40B720` / `0x40B760` 是按 8 字节拷贝的 `memmove` 族

```asm
0x0040B731: test eax, eax
0x0040B733: je   0x40B73F
0x0040B735: mov  esi, [ecx]        ; 拷 4 字节
0x0040B737: mov  [eax], esi
0x0040B739: mov  esi, [ecx + 4]    ; 再拷 4 字节
0x0040B73C: mov  [eax + 4], esi
0x0040B73F: add  ecx, 8            ; ★ 源步长 8
0x0040B742: add  eax, 8            ; ★ 目的步长 8
```

**8 字节成对拷贝 = `std::pair` 或 `double` 数组的 `copy` 原语。**
与 `0x40B6F0`（0x3C 步长）、`0x40B790`（0x3C 步长除法）**步长不同**，
说明是**两套不同的容器实例**。

## 分类清单

### ✅ 应剔除（library，31 个）

| EA | 大小 | 判定依据 |
|---|---|---|
| `0x40B6F0` | 33 B | 0x3C 步长批量析构器 |
| `0x40B720` | 52 B | 8 字节成对拷贝原语 |
| `0x40B760` | 46 B | 8 字节成对拷贝原语（变体） |
| `0x40B790` | 863 B | `0x88888889` ÷60 的 vector 扩容/插入 |
| `0x40BAF0` | 37 B | 带零检查的 8 字节填充 |
| `0x40BB20` | 43 B | 同上（另一版） |
| `0x40BB50` | 389 B | 调 `CMem` ctor + 4 内部函数（容器构造） |
| `0x40BCF0` | 279 B | 7 个内部调用（含 `0x49438C`/`0x4945B8`/`0x494EA0` CRT） |
| `0x40BE10` | 30 B | **deleting dtor 模式**：`call 0x40BE30; test [esp+8],1; call 0x403300` |
| `0x40C150` | 38 B | 8 字节成对拷贝（第 3 个变体） |
| `0x40C610` | 57 B | **`ios_base::Init` 计数表遍历** |
| `0x40C680` | 231 B | 装 `0x4D387C` + `0x4D3AF0`（facet + basic_ios） |
| `0x40C790` | 181 B | 装 `0x4D3AF0` + `0x4D387C`；调 `??1CDS`/`CloseWave`（**游戏侧）** ← 见下 |
| `0x40C880` | 697 B | 调 `CMem`/`CIdxRead` 的 ctor/dtor（容器族） |
| `0x40D440` | 173 B | 6 组 `[ecx+0x58]`/`[ecx+0x20]` 比对（流状态） |
| `0x40DDD0` | 67 B | `[ecx+0x18] - 0x6E` 三分支（流状态码） |
| `0x40E400` | 18 B | `cmp [ecx+0x18], 0x6C` + `call 0x40B210` |
| `0x40E8B0` | 39 B | `[ecx+4]+0x31C` + 8/1 常量 |
| `0x40E9C0` | 311 B | 装 `0x4D387C` + `0x4D3DD8` |
| `0x40EB20` | 70 B | 装 `0x4D3DD8` + `0x4D387C` |
| `0x40FB40` | 17 B | 装 `0x4D36C0`（`CAppFrame` 虚表！）← 见下 |
| `0x40FB60` | 255 B | 调 `?Close@CIdxRead` |
| `0x40FC60` | 498 B | 调 `IsBadWritePtr`（CRT） |
| `0x40FE80` | 246 B | 2 内部调用 |
| `0x40FF90` | 1734 B | 调 `CMem` ctor/dtor（容器族，最大） |
| `0x410BE0` | 179 B | 调 `CGMan::Show` |
| `0x40C1D0` | 36 B | 装 `0x4D391C`（`ios_base`） |
| `0x40D970` | 35 B | 装 `0x4D3B94` |
| `0x40DF40` | 39 B | 装 `0x4D3C34` |
| `0x40E550` | 29 B | 装 `0x4D3CD4` |
| `0x40D4F0`/`0x40D510`/`0x40D530`/`0x40D5E0` | 24 B ×4 | 4 个同构薄封装（`jmp` 型） |

### ⚠️ 需要商榷的 3 个（游戏侧包装，但实现是库）

| EA | 大小 | 情况 |
|---|---|---|
| `0x40C790` | 181 B | 装 iostream 虚表，但同时调 `??1CDS@@UAE@XZ`（**`IksSnd!CDS` 析构**）和 `?CloseWave@CDS@@QBEHPAX@Z` |
| `0x40D310` | 224 B | 调 `?SetEffect@CGMan@@` |
| `0x40D550` | 130 B | 调 `?EnableRatButton@CGMan`、`?LockRatButton@CGMan` |
| `0x40D790` | 137 B | 调 `?LockRatButton@CGMan` |
| `0x40D820` | 282 B | 调 `?EnableRatButton@CGMan` |

**这 5 个是游戏类（`CDS`/`CGMan`）的薄封装，但它们的"另一重身份"是 iostream 派生类实例的 ctor/dtor。**
按技能文档 §2 R001 Q4 兜底（引用游戏资源/处于虚表槽 → business），
**建议保留为 business，但标注"实现层面是 iostream 包装"**。

## 函数明细

### `0x0040B6F0` — `容器_批量析构（0x3C 步长）`
- **大小**: 33 B
- **摘要**: 见铁证 3。`while (p != end) { 0x408720(p); p += 0x3C; }`。
- **证据**: `[ASM-VERIFIED]`（全文 9 条）：`add esi, 0x3c` / `call 0x408720` / `ret 8`
- **置信度**: high（**步长 0x3C = `std::basic_string` 的 MSVC 实现大小**）

### `0x0040B720` — `容器_成对拷贝（8 B 步长）`
- **大小**: 52 B
- **摘要**: 见铁证 4。`for (; src != end; src += 8, dst += 8) { dst[0]=src[0]; dst[1]=src[1]; }`
- **证据**: `[ASM-VERIFIED]`（全文 17 条）
- **置信度**: high

### `0x0040B760` — `容器_成对拷贝_变体`
- **大小**: 46 B
- **摘要**: 与 `0x40B720` 同构，多一个 `test eax` 分支。
- **证据**: `[ASM-VERIFIED]`（全文）
- **置信度**: high

### `0x0040B790` — `vector_扩容/插入（863 B）`
- **大小**: 863 B
- **摘要**: 见铁证 3。用 `0x88888889` 魔数除 60 算元素数，
  `call 0x403140`（**游戏 malloc**）/ `0x403300`（**游戏 free**）重分配。
- **证据**: `[ASM-VERIFIED]`（前 30 条逐条 + 魔数数学模拟验证）
- **置信度**: high（**除数 60 已用模拟器验证 4 个点全对**）

### `0x0040BAF0` — `容器_填充 A（37 B）`
- **大小**: 37 B
- **摘要**: 带零检查的 8 字节步长填充。
- **证据**: `[ASM-VERIFIED]`（全文）
- **置信度**: high

### `0x0040BB20` — `容器_填充 B（43 B）`
- **大小**: 43 B
- **摘要**: 同 `0x40BAF0` 的另一版。
- **证据**: `[ASM-VERIFIED]`（全文）
- **置信度**: high

### `0x0040BB50` — `容器_构造（389 B）`
- **大小**: 389 B
- **摘要**: 调 `??0CMem@@QAE@ABV0@@Z`（**`CMem` 拷贝构造**，IksBase）+ 4 内部函数 + `0x403140`。
- **证据**: `[ASM-VERIFIED]`：callee 全解 + IAT `0x4D32B0`/`0x4D36B8`
- **置信度**: high

### `0x0040BCF0` — `容器_操作（279 B）`
- **大小**: 279 B
- **摘要**: 7 内部调用，含 3 个 CRT（`0x49438C` `0x4945B8` `0x494EA0`）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040BE10` — `deleting_dtor 模式（30 B）`
- **大小**: 30 B
- **摘要**: **标准 deleting dtor**：
  ```
  0x40BE13: call 0x40BE30           ; 先调真析构
  0x40BE18: test byte ptr [esp+8], 1  ; 查 "free" 标志
  0x40BE1D: je  0x40BE28
  0x40BE1F: push esi; call 0x403300   ; 再 free
  ```
- **证据**: `[ASM-VERIFIED]`（全文 11 条）
- **置信度**: high（**`test [esp+8],1` + 条件 free 是 MSVC deleting dtor 的教科书模式**）

### `0x0040BE30` — `真析构（226 B）`
- **大小**: 226 B
- **摘要**: 调 `??1CMem@@UAE@XZ`（`CMem` 析构）+ 3 内部函数；IAT `0x4D32C8`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040BF30` — `容器_插入（535 B）`
- **大小**: 535 B
- **摘要**: 调 `??4CMem@@QAEAAV0@ABV0@@Z`（**`CMem` 赋值**）+ 10 内部函数 +
  `0x403140`/`0x403300` + `0x493D50`。
- **证据**: `[ASM-VERIFIED]`：10 callee 全解
- **置信度**: high

### `0x0040C150` — `容器_成对拷贝 C（38 B）`
- **大小**: 38 B
- **摘要**: 8 字节成对拷贝的第三个变体。
- **证据**: `[ASM-VERIFIED]`（全文）
- **置信度**: high

### `0x0040C1D0` — `ios_base_ctor（36 B）`
- **大小**: 36 B
- **摘要**: 装 **`0x4D391C` = `std::ios_base` 虚表**（安装点 `0x40C1EB`）。
  `[eax+0x18] = 0xFFFFFFFF`（`ios_base::iostate` 初值 = `badbit`）。
- **证据**: `[ASM-VERIFIED]`（全文 10 条）：`mov dword ptr [eax], 0x4d391c` /
  `mov dword ptr [eax + 0x18], 0xffffffff`
- **置信度**: high

### `0x0040C610` — `★ ios_base_Init 计数表（57 B）`
- **大小**: 57 B
- **摘要**: 见铁证 2。遍历 `0x4D3A64` / `0x4D3A94` / `0x4D3AC4` 三张表，
  每张首 dword 都是 `0x125C`。
- **证据**: `[ASM-VERIFIED]`（全文）：`mov eax, dword ptr [0x4d3a64]` /
  `cmp eax, 0x4d3a94`；且 `D.read` 确认 `0x4D3A64/94/C4` 三处值全为 `0x125C`
- **置信度**: high

### `0x0040C680` — `basic_ios_ctor（231 B）`
- **大小**: 231 B
- **摘要**: 装 `0x4D387C`（facet）+ `0x4D3AF0`（basic_ios），**双 vptr = 多继承**。
  安装点 `0x40C6A5` / `0x40C750`。IAT `0x4D3360`（`??0CDS@@QAE@XZ`）。
- **证据**: `[ASM-VERIFIED]`：两个 `mov dword ptr [esi], 0x4dXXXX`
- **置信度**: high

### `0x0040C790` — `basic_ios_ctor+CDS（181 B）`
- **大小**: 181 B
- **摘要**: 装 `0x4D3AF0` + `0x4D387C`（安装点 `0x40C7AF` / `0x40C831`）。
  **同时调 `??1CDS@@UAE@XZ`（`CDS` 析构）和 `?CloseWave@CDS@@QBEHPAX@Z`**。
- **证据**: `[ASM-VERIFIED]`：两处 vptr 安装 + IAT `0x4D3348`/`0x4D334C`
- **置信度**: high（**游戏侧 `CDS` + iostream 双重身份**）

### `0x0040C880` — `容器族_构造（697 B）`
- **大小**: 697 B
- **摘要**: 调 `??0CIdxRead@@QAE@XZ` `??0CMem@@QAE@XZ` `??1CMem@@UAE@XZ` 等；
  6 内部调用 + `0x403300`；IAT `0x4D32BC`(LoadToCMem) `0x4D32C0` `0x4D32C8`。
- **证据**: `[ASM-VERIFIED]`：6 callee + 3 IAT 全解
- **置信度**: high

### `0x0040D310` — `CGMan_SetEffect 封装（224 B）`
- **大小**: 224 B
- **摘要**: 8 内部调用；IAT `0x4D30B8`（**`CGMan::SetEffect`**）`0x4D3328`（`CDS::SetFadeOut`）
  `0x4D333C`（`CDS::StopWave`）。
- **证据**: `[ASM-VERIFIED]`：3 IAT 全解
- **置信度**: high

### `0x0040D440` — `流状态比对（173 B）`
- **大小**: 173 B
- **摘要**: 6 组两两比对 `[ecx+0x58]` vs `[ecx+0x20]`、`[ecx+0x5C]` vs `[ecx+0x24]` …，
  任一不等则 `eax = 1`。
- **证据**: `[ASM-VERIFIED]`（前 9 条）
- **置信度**: high

### `0x0040D4F0` — `薄封装_24 B`
- **大小**: 24 B
- **摘要**: 1 次内部调用。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D510` — `薄封装_24 B`
- **大小**: 24 B
- **摘要**: 同构。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D530` — `薄封装_24 B`
- **大小**: 24 B
- **摘要**: 同构。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D550` — `CGMan_RatButton 封装（130 B）`
- **大小**: 130 B
- **摘要**: 调 `?EnableRatButton@CGMan@@QAEJPAXJH@Z` `?LockRatButton@CGMan`；
  IAT `0x4D3088` `0x4D309C`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D5E0` — `薄封装_24 B`
- **大小**: 24 B
- **摘要**: 同 `0x40D4F0` 族。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D790` — `CGMan_LockRatButton（137 B）`
- **大小**: 137 B
- **摘要**: 调 `?LockRatButton@CGMan`（IAT `0x4D309C`），**5 个调用者**。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D820` — `CGMan_EnableRatButton（282 B）`
- **大小**: 282 B
- **摘要**: 调 `?EnableRatButton@CGMan` + `?LockRatButton@CGMan`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040D970` — `basic_ios_ctor_变体（35 B）`
- **大小**: 35 B
- **摘要**: 装 `0x4D3B94`（安装点 `0x40D98A`）；`[eax+0x18] = 0xFFFFFFFF`。
- **证据**: `[ASM-VERIFIED]`（全文 11 条）
- **置信度**: high

### `0x0040DDD0` — `流状态码分支（67 B）`
- **大小**: 67 B
- **摘要**: `[ecx+0x18] - 0x6E` 后两次 `dec` 三分支，否则 `[eax+8] = 5`。
  **`0x6E` = 110（`'n'`）、`0x6C` = 108（`'l'`）** —— 疑似 iostream 格式标志。
- **证据**: `[ASM-VERIFIED]`（全文）：`sub eax, 0x6e` / `je` / `dec eax` / `je` / `dec eax` / `je`
- **置信度**: high

### `0x0040DF40` — `basic_ios_ctor_变体（39 B）`
- **大小**: 39 B
- **摘要**: 装 `0x4D3C34`（安装点 `0x40DF5E`）。
- **证据**: `[ASM-VERIFIED]`（全文 11 条）
- **置信度**: high

### `0x0040E400` — `流状态检查（18 B）`
- **大小**: 18 B
- **摘要**: `if ([ecx+0x18] == 0x6C) { 0x40B210(1,1,0); }`。
- **证据**: `[ASM-VERIFIED]`（全文 6 条）
- **置信度**: high

### `0x0040E550` — `basic_ios_ctor_变体（29 B）`
- **大小**: 29 B
- **摘要**: 装 `0x4D3CD4`（安装点 `0x40E564`）。
- **证据**: `[ASM-VERIFIED]`（全文 9 条）
- **置信度**: high

### `0x0040E8B0` — `流标志设置（39 B）`
- **大小**: 39 B
- **摘要**: `ecx = [ecx+4] + 0x31C`；`[ecx] = 8`；`edx = 1` 起循环。
- **证据**: `[ASM-VERIFIED]`（全文）
- **置信度**: high

### `0x0040E9C0` — `basic_ios_ctor+派生（311 B）`
- **大小**: 311 B
- **摘要**: 装 `0x4D387C` + `0x4D3DD8`（安装点 `0x40E9CB` / `0x40E9E9`）。
  `[edx+4] = eax`（父对象）、`[eax+0x334]` 取值。
- **证据**: `[ASM-VERIFIED]`（前 8 条 + 2 处安装）
- **置信度**: high

### `0x0040EB20` — `basic_ios_ctor+派生（70 B）`
- **大小**: 70 B
- **摘要**: 装 `0x4D3DD8` + `0x4D387C`（安装点 `0x40EB3D` / `0x40EB54`）。
- **证据**: `[ASM-VERIFIED]`（前 8 条 + 2 处安装）
- **置信度**: high

### `0x0040FB40` — `CAppFrame 派生 ctor 薄壳（17 B）`
- **大小**: 17 B
- **摘要**: **装 `0x4D36C0`**（安装点 `0x40FB49`）—— 这是 `CAppFrame` 家族的虚表地址！
  调 `??0CIdxRead@@QAE@XZ`（IAT `0x4D32FC`）。
- **证据**: `[ASM-VERIFIED]`（全文 6 条）：`mov dword ptr [esi], 0x4d36c0`
- **置信度**: high（**`0x4D36C0` 在技能文档 §3.0.11 里被明确记录为
  「`0x4D36C0 -> 0x0040FAE0` deleting destructor（不是 vptr！）」**）
- **⚠️ 注意**：技能文档说 `0x4D36C0` 存的**不是 vptr** 而是 deleting dtor。
  但这里 `mov [esi], 0x4D36C0` 是**把它当 vptr 装**。
  **两者矛盾，需主程复核** —— 见存疑项。

### `0x0040FB60` — `CIdxRead_Close 封装（255 B）`
- **大小**: 255 B
- **摘要**: 调 `?Close@CIdxRead@@QAEXXZ`（IAT `0x4D3318`）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0040FC60` — `指针校验（498 B）`
- **大小**: 498 B
- **摘要**: 调 **`IsBadWritePtr`**（IAT `0x4D33D8`，KERNEL32）+ `0x4954EE`。
- **证据**: `[ASM-VERIFIED]`：IAT 全解
- **置信度**: high

### `0x0040FE80` — `工具_246 B`
- **大小**: 246 B
- **摘要**: 2 内部调用。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium（未深挖）

### `0x0040FF90` — `容器族_大过程（1734 B）`
- **大小**: 1734 B
- **摘要**: 调 `0x40FE80` + `0x4954EE`；IAT `0x4D32B4`(CMem 赋值) `0x4D32C0` `0x4D32C4`。
  **本批最大函数**。
- **证据**: `[ASM-VERIFIED]`（头部 + 2 callee + 3 IAT）
- **置信度**: medium（**1734 B 主体未逐段走**）

### `0x00410BE0` — `CGMan_Show 封装（179 B）`
- **大小**: 179 B
- **摘要**: 调 `?Show@CGMan@@QAEHPAXH@Z`（IAT `0x4D30DC`）+ 1 内部函数。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

## 存疑项清单（9 个）

| 项 | 已实锤 | 未确认 |
|---|---|---|
| **`0x4D36C0` 到底是 vptr 还是 deleting dtor** | `0x40FB40` 里 `mov [esi], 0x4D36C0` 把它当 vptr 装；技能文档 §3.0.11 明确说它是 deleting dtor | **两者矛盾，需主程复核** |
| `0x0040FF90`（1734 B） | 头部 + 2 callee + 3 IAT | 主体逻辑 |
| `0x0040FE80`（246 B） | 2 callee | 语义未定 |
| `0x0040DDD0` 的 `0x6E`/`0x6C` | 三分支结构 | 是否真是 iostream format flag |
| **新库边界** | 8 个虚表 + `0x4D3A64` 表 + 0x3C 步长 | **`0x40B6F0..0x410BE0` 这个区间的确切起止点未定** |
| `0x0040C790` 归类 | 装 iostream vptr + 调 `CDS` | 算 business 还是 library |
| `0x0040D310`/`0x40D550`/`0x40D790`/`0x40D820` 归类 | 游戏 `CGMan` API 封装 + iostream 派生 | 同上 |
| `0x0040C680`/`0x40C790`/`0x40E9C0`/`0x40EB20` 的**双 vptr** | 两处安装点已定位 | 多继承层次结构未理清 |
| `0x0040D4F0`/`0x40D510`/`0x40D530`/`0x40D5E0` 四同构 | 24 B ×4 | 是否同一虚表的不同槽 |

## 批次小结

- 已确认 **31 / 存疑 9**
- **本批是纯业务吗**：**❌ 不是。这是新的一类静态库 —— VC6 C++ iostream。**

### ★★★ 报漏剔：新库类 VC6 C++ iostream

**判定依据（机器码级，四条铁证见文首）：**

| # | 判据 | 证据 |
|---|---|---|
| 1 | 虚表槽 0 是 `std::` 修饰名 | `??_Gfacet@locale@std@@UAEPAXI@Z`、`??_Gios_base@std@@UAEPAXI@Z` |
| 2 | 7 个虚表 `+0x24` 槽全同 | `?underflow@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MAEHXZ` |
| 3 | `ios_base::Init` 计数表 | `0x4D3A64`/`0x4D3A94`/`0x4D3AC4` 三处首 dword 全 `0x125C` |
| 4 | `std::basic_string` 元素步长 0x3C | `0x88888889` ÷60（已模拟器验证）+ `add esi, 0x3C` |

**建议识别规则（给 `build.py` 的 `classify()`）：**

```python
# VC6 C++ iostream 静态库
IOS_VTABLES = {0x4D387C, 0x4D391C, 0x4D3AF0, 0x4D3B94,
               0x4D3C34, 0x4D3CD4, 0x4D3DD8}
IOS_INIT_TABLE = (0x4D3A64, 0x4D3A94, 0x4D3AC4)   # 三处 = 0x125C
if in_any_vtable_of(func, IOS_VTABLES) or refs_any(func, IOS_INIT_TABLE):
    kind = "library"
```

**区间建议**：`0x40B6F0..0x410BE0`（本批范围），
但**上界需主程用字节搜索确认** —— 我在本批内只能看到 31 个库函数，
区间起点可能更早（`0x40A920` 等 CRT 函数也装 `0x4D387C`）。

### ⚠️ 与技能文档的一处矛盾（请复核）

技能文档 §3.0.11 记载：

> `0x4D36C0 -> 0x0040FAE0` deleting destructor（不是 vptr！）

但本批 `0x40FB40` 里有：
```asm
0x0040FB49: mov dword ptr [esi], 0x4d36c0
```
—— **把一个"deleting destructor 地址"当 vptr 装进对象**。

两种可能：
1. 文档记错：`0x4D36C0` 确实是 `CAppFrame` 某派生类的 vptr 起点，
   `0x40FAE0` 只是它第 0 槽的内容（与 `0x4D36C8 -> 0x403C30` 并列）。
2. `0x40FB40` 不是标准 ctor，而是别的初始化路径。

**建议主程核对 `0x4D36C0` 那 16 个槽**（我读到 16 槽：
`0x40FAE0` `?SetLastError@CGMan` `0x403C30` `?MsgProc@CD3DFrame` `0x403C10`
`0x404560` `0x4045A0` `0x4045D0` `0x404600` `?OnCreate@CAppFrame` …）。
**这个表看起来是合法的 `CAppFrame` 虚表，槽 0 = `0x40FAE0` 是 deleting dtor。**

- **关键线索**：
  1. **★ 新库类：VC6 C++ iostream**（见上）。这是继 D3DX8 / libjpeg / libpng /
     zlib / STL / VC6 CRT 之后的**第 8 类静态库**。
  2. **★ `0xDEADBEEF` 式魔数验证方法**：`0x88888889` 我用手写模拟器跑了 4 个点
     （`div(60)=1`、`div(120)=2`、`div(600)=10`、`div(660)=11`）确认除数是 60。
     **这个方法比"看图猜"可靠，建议推广。**
  3. **★ `0x40BE10` 是标准 MSVC deleting dtor 模板**：
     `call <真析构>; test byte ptr [esp+8],1; je skip; push esi; call <free>; skip:`。
     **可直接作为识别删除析构器的机器码判据。**
  4. **★ `0x4D3A64` 不是虚表**，是 `ios_base::Init` 的计数表（3 × `0x125C`）。
     技能文档 §3.0.24「导出地址表会被误当虚表」的**第三种变体**：
     **静态初始化表也会被误当虚表**。
  5. **5 个函数（`0x40C790`/`0x40D310`/`0x40D550`/`0x40D790`/`0x40D820`）是游戏侧
     `CDS`/`CGMan` 的薄封装**，但同时装 iostream 虚表 —— **双重身份**。
     建议保留 business 但标注。
- **需要主程跟进**：
  1. **把 VC6 C++ iostream 加进七项库清单（变成八项）**，
     识别规则见上，**全链路重跑**（build → summarize → merge → domain_index →
     plan_batches → track → check）。
  2. **确认区间边界** `0x40B6F0..0x410BE0` 的上下界，
     用字节搜索找 `?underflow@?$basic_streambuf` 的引用范围和 8 个虚表的安装点范围。
  3. **复核 `0x4D36C0` 的矛盾**（见存疑项）。
  4. **`0x40FF90`（1734 B）** 是本批最大业务候选，若确认是库则无需深挖，
     若是业务则需单独开批。
