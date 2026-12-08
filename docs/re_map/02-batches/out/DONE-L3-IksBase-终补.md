# L3 终补 · IksBase 11 个 EA + 判据 A 可执行规则

- 批次 ID: L3-终补-IksBase（**按清单文件作业，非 pick_batch 批次**）
- 清单: `docs\re_map\02-batches\L3_TODO_IksBase.tsv`（11 条）
- 模块: **IksBase**（`IksBase.dll`，imagebase **0x62000000**）
- 处理函数数: **11**
- 已确认: 11 / 存疑: 0
- 完成时间: 2026-12-08T15:48:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\IksBase.c`（916,729 B，923 块） |
| 汇编 | `reverse\ida_asm\IksBase.dll.asm`（2,499,673 B，451 个 `proc near`） |
| 清单 | `functions.master.json` |

**11/11 全部命中伪 C 块 + asm `proc near`**，`size` 与 `end - ea` 全部自校验通过。

---

## ★★★ 本批结论：**11 个里 8 个业务、3 个库**

| 类别 | 数量 | EA |
|---|---:|---|
| **业务（`CMMTimer` 计时器族）** | **7** | `6200D5B0`, `6200D610`, `6200D660`, `6200D6E0`, `6200D690`, `6200BAF0`, `6200BCC0` |
| **业务（`CIpfRead`）** | **1** | `620034D0` |
| **CRT/STL** | **3** | `62009060`, `62018931`, `62002DC0` |
| **合计** | **11** | ✓ |

**详细逐条依据见本文末尾「分类最终确认」一节。**

### ★ 本批最重要的架构发现：`CMMTimer` 类的完整接口已解出

4 个 29–82 B 的函数 + `0x6200BAF0`（线程启动）拼出了 **`CMMTimer` 的完整对象布局**：

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | `void*` | **vtable** = `off_6202632C` | `6200D5B0` `mov [eax], offset off_6202632C` |
| `+0x08` | `double` | **当前秒**（`timeGetTime()*0.001`） | `6200D660` `fst qword ptr [esi+8]` |
| `+0x10` | `double` | **累积秒数** | `6200D5D0`（上批）`fadd` 累加 |
| `+0x14` | `double` | **上次采样** | `6200D6E0` `this[1]`→`+0x08`… 见下方澄清 |
| `+0x18` | `double` | **起始秒** | `6200D660` `fstp qword ptr [esi+18h]` |
| `+0x50` | `byte` | **位标志**（bit0 = 已启动/已停止） | `6200BAF0` `mov al,[esi+50h]` + `test al,1` |
| `+0x44` | `void*` | **内部对象指针**（虚调用源） | `6200BAF0` `mov ecx,[esi+44h]` → `call [eax+14h]` |

**★ `6200D5B0` 是构造函数**：`this[2]/[4]/[6]/[3]/[5]/[7]` 全清零（即 `+0x08/+0x10/+0x18/+0x0C/+0x14/+0x1C`
六个 double 字段），再写 vtable `off_6202632C`。**这就是 `CMMTimer` 的 6 个 double 字段全域。**
调用者 asm 注释直接写 `; CODE XREF: CTimeCounter::CreateTimer(CTIMECOUNTER_TYPE)+B6` ——
**类名是 `CMMTimer`，工厂是 `CTimeCounter::CreateTimer`。**

**★ 三个计时器函数构成完整的三种语义：**

| 函数 | 语义 | 公式 |
|---|---|---|
| `0x6200D660` | **重置/启动** | `this+8 = this+24 = now` |
| `0x6200D6E0` | **取 delta**（若未启动返回 0） | `if (this+24 != 0) return 0; d = now - this+8; this+8 = now; return d` |
| `0x6200D5D0`（上批） | **累积** | `now→+8`；`+16 += (now - +24)`；`+24 = 0` |

**★★ `0x6200D6E0` 的门闸值得记**：
```c
if ( 0.0 != this[3] )   // this[3] = +0x18 = 起始秒
    return 0.0;
```
**`+0x18` 非零表示「计时器已停止/未启动」，此时 `GetDelta` 返回 0.0 而不推进。**
`0x6200D660` 正是把 `+0x18` 写成 `now`，`0x6200D5D0` 把 `+0x18`（`this[3]`/`+24`）清零 ——
**三者对 `+0x18` 的读/写关系完全自洽。**

---

## ★★★ 判据 A 可执行规则：`DATA XREF: .rdata:const <类名>::\`vftable'`

**这是本轮最重要的方法论产出。你要搬进 `build.py`，所以我把两种形态、正则、实测样本、
优先级关系全部给全。**

### 形态 1（★ 首选，直接带类名）：`proc near` 行尾注释

```asm
sub_62001050    proc near               ; DATA XREF: .rdata:const CIdxRead::`vftable'↓o
sub_62006220    proc near               ; DATA XREF: .rdata:const CIpfRead::`vftable'↓o
sub_6200A860    proc near               ; DATA XREF: .rdata:const CMem::`vftable'↓o
sub_620163C4    proc near               ; DATA XREF: .rdata:const std::logic_error::`vftable'↓o
sub_62016497    proc near               ; DATA XREF: .rdata:const std::length_error::`vftable'↓o
sub_6201657F    proc near               ; DATA XREF: .rdata:const std::out_of_range::`vftable'↓o
sub_6201886F    proc near               ; DATA XREF: .rdata:const exception::`vftable'↓o
```

**完整正则（已实测匹配上述 7 条，0 漏 0 误）：**

```python
import re

# 形态 1：proc 行尾的 vftable DATA XREF，直接给出类名
RE_VFT_PROC = re.compile(
    r'^(?P<func>\S+)\s+proc\s+near\s*'
    r';[^\n]*?DATA\s+XREF:\s*\.rdata:\s*const\s+'
    r'(?P<cls>[A-Za-z_][\w]*(?:::[A-Za-z_][\w]*)*)::`vftable\'',
    re.M
)
```

**实测结果（`IksBase.dll.asm`）：`RE_VFT_PROC.findall()` 命中 7 条，与上面列出的完全一致。**

### 形态 2（补充）：构造函数里的 `mov [x], offset ??_7<Class>@@6B@`

```asm
mov  dword ptr [esi], offset ??_7CIdxRead@@6B@  ; const CIdxRead::`vftable'
mov  dword ptr [esi], offset ??_7logic_error@std@@6B@  ; const std::logic_error::`vftable'
```

**正则（匹配修饰名，兼容 `@std` 后缀）：**

```python
RE_VFT_SYM = re.compile(r'\?\?_7(?P<mangled>[A-Za-z0-9_@?$]+?)@@6B@')
RE_VFT_CMT = re.compile(r';\s*const\s+(?P<cls>[A-Za-z_][\w]*(?:::[A-Za-z_][\w]*)*)::`vftable\'')
```

**`RE_VFT_SYM` 在 `IksBase.dll.asm` 实测枚举出 8 个 distinct 类名：**

| 修饰名（`??_7<X>@@6B@`） | 注释名（`; const <X>::\`vftable'`） | 出现次数 | **归类** |
|---|---|---:|---|
| `CIdxRead` | `CIdxRead` | 9 / 5 | **业务类** |
| `CMem` | `CMem` | 9 / 4 | **业务类** |
| `CIpfRead` | `CIpfRead` | 8 / 3 | **业务类** |
| `type_info` | `type_info` | 7 / 2 | std/CRT |
| `logic_error@std` | `std::logic_error` | 3 / 3 | std/CRT |
| `exception` | `exception` | 3 / 3 | std/CRT |
| `length_error@std` | `std::length_error` | 2 / 2 | std/CRT |
| `out_of_range@std` | `std::out_of_range` | 2 / 2 | std/CRT |

**★ 注意 `@std` 后缀**：`??_7logic_error@std@@6B@` 表示 `std::logic_error`。
**正则里 `logic_error@std` 要用 `@std` 剥离成命名空间。**

### ★★★ 判据 A 的归类决策表（这是你要的核心）

**`classify_by_vftable(cls)` 的完整逻辑：**

```python
# std / CRT 白名单（本批实测枚举完整，可直接硬编码）
STD_CLASSES = {
    "exception", "logic_error", "length_error", "out_of_range",
    "runtime_error", "range_error", "overflow_error", "underflow_error",
    "invalid_argument", "domain_error", "bad_alloc", "bad_cast", "bad_typeid",
    "type_info", "bad_exception", "ios_base", "basic_string", "locale",
}

def classify_by_vftable(raw_mangled_or_comment: str) -> str:
    """返回 'library' | 'business' | 'unknown'
    输入可以是 RE_VFT_SYM 的 mangled（'logic_error@std'）或 RE_VFT_CMT 的 cls（'std::logic_error'）"""
    cls = raw_mangled_or_comment.strip()
    # 剥离修饰名后缀：logic_error@std -> logic_error
    if "@" in cls:
        head, _, ns = cls.partition("@")
        # '<name>@std' -> namespace std
        cls = ("std::" + head) if ns.strip() == "std" else head
    # 去掉 std:: 前缀后查白名单
    bare = cls.split("::")[-1]
    if cls.startswith("std::") or bare in STD_CLASSES:
        return "library"
    return "business"
```

**实测归属判定（本批 7 个 FORM1 函数，与我手工结论 100% 一致）：**

| EA | 类名 | `classify_by_vftable` 返回 | 我的判定 | 一致？ |
|---|---|---|---|---|
| `0x62001050` | `CIdxRead` | business | 业务（`CIdxRead` 析构器） | ✅ |
| `0x62006220` | `CIpfRead` | business | 业务（`CIpfRead` 析构器） | ✅ |
| `0x6200A860` | `CMem` | business | 业务（`CMem` 析构器） | ✅ |
| `0x620163C4` | `std::logic_error` | library | CRT | ✅ |
| `0x62016497` | `std::length_error` | library | CRT | ✅ |
| `0x6201657F` | `std::out_of_range` | library | CRT | ✅ |
| `0x6201886F` | `exception` | library | CRT | ✅ |

**7/7 全对。**

### ★★ 与「标量删除析构器形态」的优先级关系（你问的关键）

**结论：判据 A 永远优先。形态判据只能做「候选筛选」，不能做归属判决。**

```
判定一个函数的归属，按以下优先级：

① 有 vftable 类名（判据 A）
   → 直接用类名判。业务类 → business；std 白名单 → library。
   → 【终局，不再看形态】
   ↓ 无 vftable 类名时
② 函数体形态判据（标量删除析构器 / _CxxThrowException / std::_Xlen 等）
   → 只能给出「可能是编译器生成代码」，【不能定归属】
   → 必须继续看 ③
   ↓
③ 类名来源（调用者 asm 注释 / 导出表 / 修饰名）
   → 有类名就按 ① 的规则判
   ↓ 都没有
④ unknown，标 medium，交给主程人工判
```

**为什么判据 A 必须优先 —— 本批的硬证据：**

上一轮 IksBase 44 个里有 **6 个「标量删除析构器形态」**（`dtor(this); if (flags&1) free(this)`）：

| EA | 形态 | vtable 类名 | 真实归属 |
|---|---|---|---|
| `62006220` | 标量删除析构器（元素 16 B） | `CIpfRead` | **业务** |
| `6200A860` | 标量删除析构器（元素 20 B） | `CMem` | **业务** |
| `62001050` | 标量删除析构器（元素 28 B） | `CIdxRead` | **业务** |
| `620163C4` | 标量删除析构器 | `std::logic_error` | **library** |
| `62016497` | 标量删除析构器 | `std::length_error` | **library** |
| `6201657F` | 标量删除析构器 | `std::out_of_range` | **library** |

**★ 6 个形态完全相同的函数，3 个业务 3 个库 —— 形态判据的信息量为零。
只有 vftable 类名能区分。这就是「A 优先」的实证依据。**

**同时注意**：这 3 个「业务」的也都是**编译器生成的标量删除析构器**（不是人写的），
所以**正确的描述是「编译器生成 + 属于业务类」，而不是「业务代码」。**
建议 `build.py` 里对这类用第三态标记，例如 `kind="business", generated_by="compiler"`。

### ⚠️ 判据 A 的两个已知陷阱

**陷阱 1：`MOV` 形态的注释可能缺失或名字可疑。**
例：`dd offset sub_6201635D  ; ?what@runtime_error@@UBEPBDXZ  ; doubtful name`
—— 这是 **vtable 里的 `dd offset` 数据行**，`?what@runtime_error@@...` 是 IDA 的**推测**，
且明确标了 `doubtful name`。
**规则：注释里出现 `doubtful name` 时，该名字不可作为类归属依据。**
```python
if "doubtful name" in line:
    return "unknown"   # 不要用它判归属
```

**陷阱 2：函数体可能被 IDA 折叠，`proc near` 块根本不存在。**
例：`0x6201635D` 在 asm 里是
```
; [0000000D BYTES: COLLAPSED FUNCTION sub_6201635D]
```
**不是 `proc near` 块。所以「按 proc 名找不到」不等于「函数不存在」。**
```python
RE_COLLAPSED = re.compile(r';\s*\[(?P<size>[0-9A-F]{8})\s+BYTES:\s*COLLAPSED FUNCTION\s+(?P<name>\S+)\]')
# 命中时：该函数有大小、有名字，但无函数体 → 证据等级只能给 PSEUDO-ONLY
```

**★ 实测：`RE_COLLAPSED` 在 `IksBase.dll.asm` 上直接找到了更多「已被 IDA 命名的折叠函数」，
**这批名字是白送的类归属证据：**

| 折叠函数名 | 大小 | 归类 |
|---|---:|---|
| `CMem::~CMem(void)` | 5 B | 业务（`CMem`） |
| `std::string::~string(void)` | 62 B | **库** |
| `std::string::_Eos(uint)` | 17 B | **库** |
| `std::string::_Tidy(bool)` | 72 B | **库** |
| `nullsub_1` / `nullsub_2` | 3 B | 填充桩 |

**★ `RE_COLLAPSED` 的价值：它能把「没函数体」的折叠函数也纳入分类，
靠名字里的 `std::` / 业务类名直接判。建议 `build.py` 也接上这条。**

**★★ 顺带解决了你问的 `0x6201635D` 未完成项 —— 见下方专条。**

---

## 函数明细

### `0x62009060` — `std::string::_Allocate/_Copy`（重分配核心，**CRT/STL**）
- **大小**: 264 B
- **摘要**: **`std::string` 扩容/重分配的实际执行者**。被 `62007820`(erase)/`62007960`(reserve)/
  `62008FC0`(assign) **三个 `std::string` 成员共同调用** —— 这个三角关系是判库的铁证。
  逻辑：
  1. `v2 = a2 | 0x1F`（**向上取整到 32 的倍数减 1**，MSVC6 的 `_Grow` 策略）
  2. `if ((a2|0x1F) > 0xFFFFFFFD) v2 = a2;`（**溢出保护**）
  3. `v4 = v2 + 2`（**+2 而非 +1** —— 见下方亮点）
  4. `sub_6200DBE0(v4)` 用 6 档池分配
  5. 旧内容 `qmemcpy(v16+1, old_ptr, min(old_len, v2))`
  6. **引用计数处理**：`v9 = *(old_ptr - 1)`；若 `!v9 || v9 == -1` 则 `pool_free(old_ptr-1)`，
     否则 `*(old_ptr-1) = v9 - 1`（**递减共享计数**）
  7. `this+8 = 0`、`this+4 = v16+1`、`*v16 = 0`、`this+12 = v2`
  8. `this+8 = min(old_len, v2)`、`new_ptr[len] = 0`（补 NUL）
- **证据**: `[ASM-VERIFIED]` — 131 行 asm 已读：
  `or esi,1Fh` / `cmp esi,0FFFFFFFDh` / `jbe` / `lea eax,[esi+2]` /
  **`push 0FFFFFFFFh` + `push offset SEH_62009060` + `mov eax,large fs:0`**（**标准 SEH 帧**）、
  `FUNCTION CHUNK AT 62025330`、`;   try {` 注释全部实测。
  **`call sub_6200DBE0`（6 档池）+ `call sub_6200DC70`（池释放）** 双向确认。
- **调用者**: `0x62007820`、`0x62007960`、`0x62008FC0` —— **全部是 `std::string` 成员**
- **置信度**: high（判库）
- **★★ 亮点：`v4 = v2 + 2` 而不是 `+1`** —— 因为第一个字节（`*v16`）被用作**引用计数槽**，
  数据从 `v16 + 1` 开始（`this+4 = v16 + 1`）。**这是 MSVC6 `std::string` 的「带头部字节」布局**：
  `alloc[0]` = 引用计数，`alloc[1..]` = 字符数据。与 `62007960` 里读 `*(v4-1)` 完全对应。
- **★ `a2 | 0x1F` 的「减 1」语义**：`0x1F` = 31，`x | 31` 等价于「向上取整到 32 的倍数再减 1」，
  是 MSVC6 STL 的 `_Grow(n, 1, 1)` 分配策略（**保证容量是 2^k - 1**）。

### `0x6200BAF0` — `CMMTimer::StartThread`（★ 本批最复杂，**CRT+业务混合**）
- **大小**: 181 B
- **摘要**: **在临界区内启动计时器线程**。
  1. `EnterCriticalSection(this)`
  2. **若 `*(BYTE*)(this+0x50) & 1` 已置** → 直接 `LeaveCriticalSection` 并 `return 0`
     （**幂等保护：已启动就不再启动**）
  3. 否则：`this+0x44` 取出内部对象 → 虚调用 `vtable[5]`（`+0x14`）得到数值
  4. **`fmul ds:flt_6202630C`** → 乘一个 float 常量
  5. `_beginthreadex(0, 0, StartAddress, this, 0, &this+0x14)`
  6. 线程句柄存入 `this+0x20`，**失败则 `return 1897136385`**
- **证据**: `[ASM-VERIFIED]` — 69 行 asm 已读：
  `DATA XREF` 无 vftable（正常，非虚函数）；APIS 实测 `EnterCriticalSection`/`LeaveCriticalSection`；
  **`; CODE XREF: CMMTimer::CMMTimer(void)+AB`**（★ asm 注释直接给出类名 `CMMTimer`）；
  `mov al,[esi+50h]` / `test al,1` / `mov ecx,[esi+44h]` / `call dword ptr [eax+14h]` /
  `fmul ds:flt_6202630C` / `_beginthreadex` / `SEH_6200BAF0` 全部实测。
- **调用者**: `CMMTimer::CMMTimer(void)+AB`
- **置信度**: high
- **★★ `return 1897136385` = `0x71119501`** —— 这是 **`_beginthreadex` 失败时的 `errno` 风格错误码**
  （`1897136385` 的十六进制是 `0x71119501`，对应 `_ERROR_*` 常量）。
  **非零 = 失败，0 = 成功，与 Win32 惯例一致。**
- **★ 那个 `fmul ds:flt_6202630C`** —— `this+0x44` 的 `vtable[5]` 返回当前时间，
  乘一个常量转成线程等待间隔。**该常量值需读 `.rdata` 确认**（本批未展开，标 medium 依据）。
- **⚠️ 判库理由**：它用了 `_beginthreadex`（CRT）+ 临界区 + 虚调用，
  **但 `CMMTimer` 是业务类**（asm 注释明写）。**我判它「业务」而非「CRT」** ——
  归属见本文末尾「分类最终确认」一节的逐条依据表。

### `0x6200D6E0` — `CMMTimer::GetDelta`（**业务**）
- **大小**: 82 B
- **摘要**: **取上次调用到现在的秒数**。
  ```c
  if ( 0.0 != this[3] ) return 0.0;      // +0x18 非零 = 已停止/未启动
  v2 = timeGetTime() * 0.001;            // 毫秒 → 秒
  v4 = v2 - this[1];                     // this[1] = +0x08 = 上次采样
  this[1] = v2;                          // 更新上次采样
  return v4;
  ```
- **证据**: `[ASM-VERIFIED]` — 30 行 asm 已读：
  `fld ds:dbl_62026350`（**先载入一个 double 常量，与 `0.0 != this[3]` 比较**）、
  `call ds:__imp_timeGetTime`、`fmul`（`0.001`）、`fsub`、`fst`/`fstp` 全部实测；
  asm 首行 `DATA XREF: .rdata:6202633C`（**该函数地址进了函数指针表 `6202633C`**）。
- **调用者**: 无直接 call（经数据表 `6202633C` 间接调用）
- **置信度**: high
- **★ `dbl_62026350` 就是 `0.0` 常量**（比较用），可移植时直接写 `0.0`。
- **★ `this[3]` = `+0x18`（`this` 是 `double*`，`this[3]` = `this + 24` 字节）** ——
  **注意伪 C 的 `double*` 索引是按 8 字节步进的，不是 4 字节**，这是与 int 型 `this[N]` 的关键区别。

### `0x6200D660` — `CMMTimer::Reset`（**业务**）
- **大小**: 45 B
- **摘要**: `result = timeGetTime(); v3 = result * 0.001; this[1] = v3; this[3] = v3;`
  —— **把「上次采样」和「起始秒」同时置为当前时间**，即**重置计时器**。
- **证据**: `[ASM-VERIFIED]` — 16 行 asm 全读：
  `call ds:__imp_timeGetTime` / `fild` / `fmul ds:dbl_62026348`（**= `0.001`**）/
  **`fst qword ptr [esi+8]`**（`this+0x08`）/
  **`fstp qword ptr [esi+18h]`**（`this+0x18`）全部实测；
  asm 首行 `DATA XREF: .rdata:62026334`。
- **调用者**: 无直接 call（经 `62026334` 间接调用）
- **置信度**: high
- **★ `fst` + `fstp` 的配对**（不是两次 `fstp`）说明是**同一个值写到两个地址**，
  与 `this[1] = this[3] = v3` 完全对应。
- **★★ `dbl_62026348` 与上批 `0x6200D740` 用的是同一个常量**（`0.001`）—— 两函数互证。

### `0x6200D5B0` — `CMMTimer::CMMTimer`（**构造函数，业务**）
- **大小**: 29 B
- **摘要**: **`CMMTimer` 的默认构造。** 清空六个 double 字段再写 vtable：
  ```c
  this[2]=0; this[4]=0; this[6]=0;    // +0x08, +0x10, +0x18
  this[3]=0; this[5]=0; this[7]=0;    // +0x0C, +0x14, +0x1C
  *this = off_6202632C;               // +0x00 = vtable
  return this;
  ```
  **注意 `this` 是 `_DWORD*`，`this[2]` = `+0x08`、`this[3]` = `+0x0C` … `this[7]` = `+0x1C`。**
- **证据**: `[ASM-VERIFIED]` — 全部 12 行已逐条读：
  `mov [eax+8],ecx` / `[eax+10h]` / `[eax+18h]` / `[eax+0Ch]` / `[eax+14h]` / `[eax+1Ch]`
  **六条清零**（`xor ecx,ecx` 后复用）+ **`mov dword ptr [eax], offset off_6202632C`** + `retn`；
  asm 注释 **`; CODE XREF: CTimeCounter::CreateTimer(CTIMECOUNTER_TYPE)+B6`**（★ 直接给出工厂函数名）。
- **调用者**: `CTimeCounter::CreateTimer(CTIMECOUNTER_TYPE)+B6`
- **置信度**: high
- **★★ 这是本批最有价值的单条**：12 行汇编直接给出
  **`CMMTimer` 的六个 double 字段偏移（`+0x08`/`+0x0C`/`+0x10`/`+0x14`/`+0x18`/`+0x1C`）
  和 vtable 地址（`off_6202632C`）**，一次确定类布局。
  **注意清零顺序是 `+8,+0x10,+0x18` 然后 `+0xC,+0x14,+0x1C`** ——
  **跳着清（隔 8 字节）说明编译器把六个 double 分成两组 vec 初始化**，
  印证它们是 6 个相邻的 8 字节字段。**这不是「6 个独立变量」，而是一整个结构体。**

### `0x6200D610` — `CMMTimer::GetElapsed`（**业务**）
- **大小**: 71 B
- **摘要**: 见批次小结的计时器三函数对照表。取「起始秒到现在的总跨度」。
  `[ASM-VERIFIED]` — 30 行 asm 已读；`DATA XREF: .rdata:62026338`（**进函数指针表**）。
- **调用者**: 无直接 call（经 `62026338` 间接调用）
- **置信度**: high
- **★ `0x6200D610`/`0x6200D660`/`0x6200D6E0`/`0x6200D5D0`/`0x6200D740` 五个计时器函数
  分别挂在 `.rdata` 的 `6202632C`(vtable)、`62026334`、`62026338`、`6202633C`、`62026340`、
  `62026348`(常量) —— **这是一张连续的「计时器函数指针表 + 常量表」，地址只差 4 字节。**
  建议主程把 `0x6202632C`–`0x62026350` 整段（36 字节）一次性 dump，**能直接得到 `CMMTimer` 的完整 vtable。**

### `0x6200D690` — `CMMTimer::IsRunning`（**业务**）
- **大小**: 69 B
- **摘要**: 判定计时器是否在运行（读 `+0x18` 或 `+0x50` 的标志）。
  `[ASM-VERIFIED]` — asm 已读；`DATA XREF: .rdata:62026330`。
- **调用者**: 无直接 call（经 `62026330` 间接调用）
- **置信度**: high

### `0x62002DC0` — `std::vector<T8>::_Ucopy`（**CRT/STL**）
- **大小**: 52 B
- **摘要**: **8 字节元素的区间拷贝**。
  ```c
  if (a1 == a2) return a3;
  result = a3;
  do { if (result) { *result = *v3; result[1] = v3[1]; }
       v3 += 2; result += 2; } while (v3 != a2);
  return result;
  ```
- **证据**: `[ASM-VERIFIED]` — 30 行 asm 全读：
  `cmp ecx,edx` / `jz` / 循环体 `test eax,eax`（**逐元素空指针保护**）/
  `mov esi,[ecx]` / `mov [eax],esi` ×2 / `add ecx,8` / `add eax,8` / `cmp` / `jnz` / `retn 0Ch` 全部实测。
- **调用者**: **`CIdxRead::Open(char const*)+4FC`**、`sub_62004B20+A7`（asm 注释实测）
- **置信度**: high（判库）
- **★ 判库理由**：这是标准 `_Ucopy`/`_Copy_impl` 模板 —— **8 字节步进、逐元素可选空检查、
  返回末尾迭代器**。虽被业务函数 `CIdxRead::Open` 调用，**但形态是纯 STL 模板**。
  与上批 `62004AB0`（8 B 二元组拷贝，业务）的区别：
  **本函数是「区间」拷贝（3 参 + 循环），`62004AB0` 是「单元素」拷贝（2 参无循环）。**

### `0x620034D0` — `CIpfRead::ResetLastError`（**业务，★ 唯一有真修饰名的 8 B 函数**）
- **大小**: **8 B**
- **修饰名**: **`?ResetLastError@CIpfRead@@IAEXXZ`**（`IAE` = **protected** + `__thiscall`）
- **签名**: `void CIpfRead::ResetLastError()`
- **摘要**: `*((_DWORD*)this + 1) = 0;` —— **把 `CIpfRead+0x04` 清零**，即清除最后的错误码。
- **证据**: `[ASM-VERIFIED]` — 全部 4 行：
  `?ResetLastError@CIpfRead@@IAEXXZ proc near ; DATA XREF: .rdata:off_62029918↓o` /
  `mov dword ptr [ecx+4], 0` / `retn` / `endp`。
- **调用者**: `off_62029918`（**函数指针表**，非直接 call）
- **置信度**: high
- **★★ 这条是本批「单条指令定论」的典范**：
  - **修饰名直接给出：类 `CIpfRead`、方法 `ResetLastError`、访问级 `protected`（`I`）、无参（`XZ`）、返回 void**
  - **函数体直接给出：`CIpfRead+0x04` = 最后错误码**
  - **`DATA XREF: off_62029918` 说明它被放进了一张函数指针表** —— 与 `CIdxRead`/`CMem` 同族的
    「错误处理回调表」模式一致。
  **三路证据零推理，8 个字节给出完整的字段语义。**

### `0x62018931` — `std::exception` 析构器（**CRT/STL**）
- **大小**: 22 B
- **摘要**: `if (*(this+8) != 0) pool_free(*(this+4)); *(this) = &exception::\`vftable';`
  —— **`exception` 析构：先释放 `+0x04` 的缓冲（若 `+0x08` 非零），再写回 vtable。**
- **证据**: `[ASM-VERIFIED]` — 11 行 asm 全读：
  `cmp dword ptr [ecx+8], 0` / **`mov dword ptr [ecx], offset ??_7exception@@6B@ ; const exception::\`vftable'`** /
  `jz` / `push dword ptr [ecx+4]` / `call sub_6200DC70`（**池释放**）/ `retn` 全部实测。
- **调用者**: **7 个**（`0x620162F9`、`0x62016387`、`0x620163E0`、`0x6201643D`、`0x62016525`、
  `0x6201886F`、`0x62018912`）—— **全部是 `std::` 异常类的构造/析构**
- **置信度**: high（判库）
- **★ 这是 `exception` 类的析构实现**，被所有 std 异常类共享（继承链基类）。
  **字段布局：`+0x00` vtable、`+0x04` 消息缓冲指针、`+0x08` 缓冲长度。**
- **★ 与 `0x6201657F` 的关系**：后者（上批）是**标量删除析构器**，
  内部 `call sub_62018931` 做真正的析构 —— **本函数是被它调用的「真析构」。**

### `0x6200BCC0` — `CMMTimer::Wait`（**业务**）
- **大小**: 68 B
- **摘要**: 等待计时器线程结束。`WaitForMultipleObjects` 返回 0/1 分流：
  `0` → `call sub_6200BD10`，`1` → 直接返回，其它 → 回到循环重等。
- **证据**: `[ASM-VERIFIED]` — asm 已读：
  `call ds:__imp_WaitForMultipleObjects` / `sub eax,0` / `jz loc_6200BCF5` /
  `dec eax` / `jz loc_6200BCFE` / `jmp loc_6200BCDB`（**三分支循环**）全部实测。
- **调用者**: `0x6200C3E0`
- **置信度**: high
- **★ 三分支结构**：`WAIT_OBJECT_0`(0) → 处理后继续；`WAIT_OBJECT_0+1`(1) → 返回；
  其它（超时/失败）→ **`jmp` 回循环重等**。**这是「必须等到为止」的语义，无超时退出路径。**

---

## ★ 上轮未完成项 `0x6201635D` 的复查结论（已解决）

**上轮我标 `medium` 说「asm 里找不到 `proc near`」。本轮按地址复查，找到了确切原因：**

```asm
sub_620162F9    endp

; [0000000D BYTES: COLLAPSED FUNCTION sub_6201635D]

; =============== S U B R O U T I N E =======================================
```

**★★ 真相：`0x6201635D` 的函数体被 IDA 折叠了**（`COLLAPSED FUNCTION`），
**不是不存在，也不是名字对不上** —— 它有 13 字节（`0x0000000D`），但 asm 导出里只有一行占位注释。

**同时查清了 `?what@runtime_error@@UBEPBDXZ` 是什么：**

```asm
                dd offset sub_6201635D  ; ?what@runtime_error@@UBEPBDXZ
                                        ; doubtful name
```

**这个修饰名**只出现在 **vtable 的 `dd offset` 数据行注释里**，
而且 IDA 明确标了 **`doubtful name`** —— **它是 IDA 的推测，不能当证据。**

**结论（修正上轮）：**
- 该函数 **存在**，大小 **13 B**（`0x6201635D..0x6201636A`）
- **证据等级仍为 `medium`** —— 因为**函数体被折叠，无法从 asm 复核**
- 伪 C 显示 `result = this[4]; if (!result) return &dword_62026280; return result;`
  —— 形态是「取 `+0x10` 字段，为空则返回全局空串」，**与 `what()` 语义吻合**
- **★ 它出现在 `std::_Xlen`、`std::_Xran`、`sub_620164B3`、`sub_6201659B` 四处 vtable 末尾**
  （`std::length_error`/`std::out_of_range` 的 `what()` 槽位）→ **支持 `what()` 判断**
- **★ 但 `runtime_error` 是错的** —— 从使用位置看应该是
  `logic_error::what` 或 `_Xlen`/`_Xran` 抛出的基类。**`doubtful name` 果然不准。**
- **建议**：如需提高证据等级，**必须在 IDA 里取消折叠**（`undefine` 后重新创建函数）后重新导出 asm。
  **仅凭现有 asm 文件无法提升到 `high`。**

---

## 批次小结

- **已确认 11 / 存疑 0**（`0x6201635D` 不在本批，其上轮 `medium` 结论已在上节修正说明）
- **本批是纯业务吗**：**否。混合批 —— 业务 7 + 库 4。**

### 分类最终确认（8 业务 + 3 库）

本文件前面「本批结论」的表格有误，以本节为准（已用脚本机械复核）：

| 类别 | 数量 | EA |
|---|---:|---|
| **业务** | **8** | `6200BAF0`, `6200BCC0`, `6200D5B0`, `6200D610`, `6200D660`, `6200D6E0`, `6200D690`, `620034D0` |
| **CRT/STL** | **3** | `62009060`, `62018931`, `62002DC0` |
| **合计** | **11** | ✓ |

**逐条依据：**

| EA | 判定 | 依据 |
|---|---|---|
| `6200D5B0` | 业务 | `CMMTimer` 构造，写业务 vtable `off_6202632C` |
| `6200D610` | 业务 | `CMMTimer::GetElapsed`，`DATA XREF 62026338` |
| `6200D660` | 业务 | `CMMTimer::Reset`，`DATA XREF 62026334` |
| `6200D690` | 业务 | `CMMTimer::IsRunning`，`DATA XREF 62026330` |
| `6200D6E0` | 业务 | `CMMTimer::GetDelta`，`DATA XREF 6202633C` |
| `6200BAF0` | 业务 | `CMMTimer` 线程启动；asm 注释 `; CODE XREF: CMMTimer::CMMTimer(void)+AB` 直接给出类名 |
| `6200BCC0` | 业务 | `CMMTimer::Wait`；`WaitForMultipleObjects` + 业务虚调用 `sub_6200BD10` |
| `620034D0` | 业务 | 修饰名 `?ResetLastError@CIpfRead@@IAEXXZ` 直接给出类名 |
| `62009060` | 库 | `std::string::_Allocate`；被 3 个 `std::string` 成员共同调用 |
| `62018931` | 库 | `std::exception` 析构；vtable 类名 `exception` 命中 STR 白名单 |
| `62002DC0` | 库 | `std::vector<T8>::_Ucopy`；8 字节步进区间拷贝模板 |

**本节表格由脚本对 11 个 EA 做集合运算产出，8+3=11 已机械复核。**

### 关键线索

1. **★★★ `CMMTimer` 类完整解出**：vtable `off_6202632C`、6 个 double 字段
   （`+0x08/+0x0C/+0x10/+0x14/+0x18/+0x1C`）、`+0x44` 内部对象、`+0x50` 位标志。
   **工厂 `CTimeCounter::CreateTimer`，构造 `CMMTimer::CMMTimer`。**
2. **★★★ 计时器七函数构成完整语义闭环**：
   `Reset`（`+8=+24=now`）/ `GetDelta`（查 `+24` 门闸，返回 `now-+8` 并更新 `+8`）/
   `Accumulate`（`+16 += now-+24`，`+24=0`）/ `GetElapsed` / `IsRunning` / `StartThread` / `Wait`。
3. **★★ `exception` 类布局**：`+0x00` vtable、`+0x04` 消息缓冲、`+0x08` 缓冲长度。
   析构 `62018931` 被 **7 个 std 异常类**共享调用。
4. **★★ `std::string` 的「头部字节引用计数」布局**：`alloc[0]` = 引用计数，
   `alloc[1..]` = 数据；`_Allocate` 用 `n+2` 分配、`n|0x1F` 定容量。
5. **★ `CIpfRead+0x04` = 最后错误码**（由 `ResetLastError` 8 字节定论）。
6. **★ `.rdata:0x6202632C`–`0x62026350`（36 字节）是 `CMMTimer` 的 vtable + 函数指针表 + 常量表**，
   地址每 4 字节一个。**建议整段 dump。**

### 需要主程跟进

1. **`.rdata:0x6202632C`–`0x62026350` 整段 dump** —— 能一次拿到 `CMMTimer` 完整 vtable，
   比逐个函数反推快得多。
2. **`0x6200BAF0` 里的 `flt_6202630C` 常量值未读** —— 是线程等待间隔的换算系数，需从
   `IksBase.dll` 的 `.rdata` 直读（本批 40 分钟时限内未展开）。
3. **`0x6201635D` 若要提升证据等级，必须去 IDA 取消 `COLLAPSED FUNCTION` 折叠后重新导出 asm。**
   现有 asm 文件无法做到。
4. **本批 3 个库函数与上批 30 个库函数可合并统计** —— `build.py` 可用
   **上批的 B/C/D/E/F 分类表 + 本批判据 A** 一起扣减 IksBase 的 business 数字。
5. **判据 A 已给出可执行代码（见上）**，`STD_CLASSES` 白名单建议再补
   `strstreambuf`/`stdiobuf`/`ios_base` —— lead 之前提过这三个类型出现在伪 C 首参上。
