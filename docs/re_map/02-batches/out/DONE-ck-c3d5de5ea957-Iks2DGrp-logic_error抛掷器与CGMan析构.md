# ck-c3d5de5ea957 · Iks2DGrp · std::logic_error 抛掷器 + CGMan 析构 + PE 头读取 (content_key=c3d5de5ea957)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- content_key: **c3d5de5ea957**
- 模块: Iks2DGrp
- 功能域: 队列标注 `render2d` —— **不符，见小结**
- 处理函数数: 5（**注：见「★ 批次规模异常」一节，本批实际应远大于 5**）
- 已确认: 4 / 存疑: 1
- 完成时间: 2026-12-08T12:55:00+09:00
- 执行者: wa3

## ★ 批次规模异常（必须先说明）

`pick_batch.py` 打印：
```
函数数    : 5（已剔除 33 个 thunk）
```
**但 `functions.master.json` 里这 38 个 EA 的 `kind` 全部是 `business`，
`thunk` 计数 = 0**（实测 `kinds: {'business': 38}`）。

我进一步核对 `docs/re_map/02-batches/out/*.md` 全文，发现：
- 38 个 EA 中 **35 个此前已被别的文档建档**
- 只剩 **3 个**（`0x620A2344`、`0x6208B500`、`0x6209F076`）从未出现

**结论：那「33 个」不是被剔除的 thunk，而是「已建档」的 EA。**
`pick_batch.py` 第 210–211 行的提示文字把 `len(b["eas"]) - len(biz_eas)`
（= 已建档 + thunk）**误标成「已剔除 N 个 thunk」**。

**这是一个提示文案 bug，不影响选批正确性**（`biz_eas` 本身算对了），
但会误导 worker 以为「这批被 FLIRT 大量过滤」。建议改为
`（已跳过 %d 个：已建档 %d + thunk %d）`。**报 EA，见小结。**

---

## 函数明细

### `0x62088120` — `CGMan::vector_deleting_destructor(unsigned)`（`(a2 & 2)` 分支）
- **大小**: 84 B
- **摘要**: ★ **MSVC 的 vector deleting destructor**。`a2 & 2` 为真时调
  `'eh vector destructor iterator'`（元素 **0x20 = 32 字节**，个数取 `[this-4]`），
  再按 `a2 & 1` 决定是否 `free(this-4)`；否则走标量析构 + 可选 `free`。
- **证据**: `[PSEUDO+ASM]` 伪 C 明确印出了编译器内建函数名：
  ```c
  `eh vector destructor iterator'(this, 0x20u, *((_DWORD *)this - 1),
                                  (void (__thiscall *)(void *))CGMan::~CGMan);
  if ( (a2 & 1) != 0 ) sub_6209E820((char *)this - 4);
  return (CGMan *)((char *)this - 4);
  ```
  asm 实测同构：`mov eax,[esi-4] / lea edi,[esi-4] / push offset ??1CGMan@@UAE@XZ /
  push eax / push 20h / push esi / call ??_I...`（vector dtor iterator）。
- **置信度**: high
- **★ 关键数据**：**`CGMan` 元素大小 = `0x20 = 32 字节`**，
  且数组前 4 字节存元素个数（`[this-4]`）—— 这是 `new CGMan[n]` 的布局。

### `0x6208B500` — `CGMan::SetLastError(unsigned long)`（`?SetLastError@CGMan@@MAEXK@Z`）
- **大小**: 10 B
- **摘要**: `*(this + 8) = a2;` —— 错误码存在 `+0x08`。
- **证据**: `[PSEUDO-ONLY]` 单行赋值，装饰名直接给出签名。
- **置信度**: high
- **★** 注意是 `MAEXK`（**虚函数**，`M` = 成员、`A` = `__thiscall`、
  `E` = `__thiscall` 导出、`X` = `void`）。说明 `CGMan` 有虚表，
  且 `SetLastError` 是**可重写的虚函数**。

### `0x6209F01C` — `std::logic_error 抛掷器`（`_CxxThrowException` 包装）
- **大小**: 29 B
- **摘要**: ★ **C++ 异常抛掷器**：在栈上构造 28 字节的
  `std::logic_error` 对象，然后 `_CxxThrowException(obj, &_TI2?AVlogic_error@std@@)`。
- **证据**: `[PSEUDO+ASM]`
  ```c
  _BYTE pExceptionObject[28];                 // [esp+0h] [ebp-1Ch]
  sub_6209F092(this);                          // 构造 logic_error
  _CxxThrowException(pExceptionObject, (_ThrowInfo *)&_TI2_AVlogic_error_std__);
  ```
  asm 实测：`push offset __TI2?AVlogic_error@std@@ / push eax / call __CxxThrowException@8`。
  ★ **`_TI2?AVlogic_error@std@@` 是 MSVC 的 `_ThrowInfo` 符号**，
  `?AVlogic_error@std@@` 就是 `std::logic_error` 的修饰名。
  ★ `pExceptionObject[28]` = **`std::logic_error` 对象大小 = 28 字节**。
- **置信度**: high（**CRT**）

### `0x6209F076` — `std::logic_error 的 scalar deleting destructor`
- **大小**: 28 B
- **摘要**: 调 `unknown_libname_13`（IDA 未识别的 CRT 析构）后按 `arg&1` `free`。
- **证据**: `[PSEUDO+ASM]` asm 的 `DATA XREF` 直接写着
  **`.rdata:const std::logic_error::\`vftable'`** ——
  即这个函数**就是 `std::logic_error` 虚表的第 0 槽**。
  `call unknown_libname_13 ; Microsoft VisualC 2-14/net runtime`
  （IDA 自己标注了这是 MSVC 运行时函数）。
- **置信度**: high（**CRT**）

### `0x620A2344` — `ReadPESubsystemVersion(unsigned short* out)` ★
- **大小**: 45 B
- **摘要**: ★ **读自身 PE 头的 Major/MinorSubsystemVersion**。
  `GetModuleHandleA(NULL)` → 校验 `e_magic == 0x5A4D`（`"MZ"`）→ 取
  `e_lfanew`（`+0x3C`）→ 在 `PE + 0x1A` 读出两个字节写到 `out[0]`/`out[1]`。
- **证据**: `[ASM-VERIFIED]` **逐条可读**
  ```asm
  and dword ptr [esi], 0
  call ds:__imp_GetModuleHandleA
  cmp word ptr [eax], 5A4Dh          ; ★ "MZ" 魔数
  jnz 返回
  mov ecx, [eax+3Ch]                 ; ★ e_lfanew
  test ecx, ecx / jz 返回
  add eax, ecx                       ; → PE 头
  mov cl, [eax+1Ah]                  ; ★ IMAGE_OPTIONAL_HEADER.MajorSubsystemVersion
  mov [esi], cl
  mov al, [eax+1Bh]                  ; ★ MinorSubsystemVersion
  mov [esi+1], al
  ```
  ★ **`0x1A`/`0x1B` 相对 `IMAGE_NT_HEADERS` 起点**：`Signature(4) + FileHeader(20) = 24 = 0x18`，
  再 `+2` = `MajorSubsystemVersion`（`0x1A`），`+1` = `MinorSubsystemVersion`（`0x1B`）。
  **偏移完全吻合 PE 规范。**
- **置信度**: high
- **调用者**: `sub_620A2371+136`、`0x620A262E` —— 都在 `sub_620A2371` 一族里。
  **用途推测**：读子系统版本以判断运行环境（Win9x/NT），
  是典型的 **兼容层/OS 探测代码**，不是游戏业务。

---

## 批次小结

- 已确认 **4 / 存疑 1**。存疑的是 `0x620A2344` 的**调用目的**
  （PE 版本读取本身确定无疑，但「读出来给谁用、判什么」只有调用者能回答，
  而调用者 `sub_620A2371` 不在本批）。
- **本批是纯业务吗**：**不是**。
  - `0x6209F01C` + `0x6209F076` = **2 个 `std::logic_error` CRT 实现**（含 `_ThrowInfo` 符号）
  - `0x620A2344` = **PE 头解析 / OS 探测**（CRT 或 D3DX 基础设施）
  - `0x62088120` + `0x6208B500` = **`CGMan` 类**（本作业务，2 个）
  → **业务数 = 2（`CGMan`），CRT = 3。**
- **域标签是否正确**：**不正确**。`render2d` 与 `std::logic_error` 抛掷、
  PE 头读取毫无关系。本批是「CRT 基础设施 + CGMan 类」的杂批。

### ★★ 需要主程跟进（报 EA）

**1. `pick_batch.py` 提示文案 bug（第 210–211 行）**

现状：
```python
print("函数数    : %d（已剔除 %d 个 thunk）"
      % (len(biz_eas), len(b["eas"]) - len(biz_eas)))
```
`len(b["eas"]) - len(biz_eas)` = **已建档 EA + thunk**，不只是 thunk。

**本批实测证据**：`c3d5de5ea957` 报「已剔除 33 个 thunk」，
但 `functions.master.json` 里该批 **thunk 计数 = 0**，33 全是已建档 EA；
`7e5c50a86853` 报「37 个 thunk」，实际 thunk = 0，37 全是已建档 EA。

**建议改为**：
```python
n_doc = len(b["eas"]) - len(new_eas)          # 已建档
n_thunk = len(new_eas) - len(biz_eas)         # 真 thunk
print("函数数    : %d（已跳过 %d：已建档 %d + thunk %d）"
      % (len(biz_eas), n_doc + n_thunk, n_doc, n_thunk))
```
**为什么不影响正确性**：`biz_eas` 的集合运算本身是对的，
只是打印的分母归因错了。

**2. `CGMan` 类需要独立建档（报 EA）**
- **元素大小 32 字节**（`0x20`），数组前置 4 字节存个数
- **有虚表**（`SetLastError` 是 `MAEXK` 虚函数，`??1CGMan@@UAE@XZ` 是虚析构）
- 错误码存在 `+0x08`
- 本批只碰到 2 个成员，**`CGMan` 的完整虚表未在本批出现**，需后续批次补全。

**3. `0x6209F01C` 印证了我上一轮报的 CRT EH 判据（报 EA）**
本函数是 **`std::logic_error` 的抛掷器**，属你已修复的 **规则 -3** 覆盖范围，
但请注意它**同时带了另一条更硬的判据**：
```
push offset __TI2?AVlogic_error@std@@   ; ★ MSVC _ThrowInfo 符号
call __CxxThrowException@8
```
**`__TI2?AV...` / `__CTA...` / `__CT?...` 系列是 MSVC 的 RTTI/异常类型描述符**，
**只由 CRT 生成，业务代码不可能自己产生**。
建议把这条补进规则 -3：
```python
# MSVC 异常/RTTI 类型描述符（前缀即可判定）
CRT_EH_PREFIXES = ('__TI', '__CTA', '__CT', '_TI2?A', '_TI2?U', '_TI2?V')
# 判据：函数体内 'push offset __TI' 或 'push offset __CTA'
```
另外 **`_CxxThrowException` 本身也是 CRT 导出**，函数体调用它的基本都是 CRT 抛掷器。

### 关键线索

1. **`std::logic_error` 对象大小 = 28 字节（`0x1C`）**（`pExceptionObject[28]`）。
2. **`CGMan` 元素大小 = 32 字节（`0x20`）**，`new CGMan[n]` 布局：`[count][elem0]...`。
3. **`0x6209F076` 的 `DATA XREF` 标明它是 `const std::logic_error::\`vftable'` 的槽 0**
   —— IDA 已经替我们确认了类归属，**这类 `vftable` 注释是判 CRT 的一等证据**，
   建议 SKILL 里加一条：`.rdata:\`vftable'` 注释中出现 `std::` 前缀 → 直接判 CRT。
4. **PE 头偏移 `0x1A`/`0x1B`** = `Major/MinorSubsystemVersion`，
   `0x3C` = `e_lfanew`，`0x5A4D` = `"MZ"`，`0x4550` = `"PE\0\0"`（本函数未校验 PE 签名，
   只校验了 MZ，**这是个轻微的分类缺陷但不影响结果**）。
5. **`sub_6209E820` = 全局 free，`sub_6209E7B0` = 全局 malloc**
   —— 这两个在本模块反复出现，已在 `ck-8ae29b113685` 记为跨模块堆封装，本批再次确认。

### 需要主程跟进

1. **修 `pick_batch.py` 提示文案**（见上，1 行改动）。
2. **`CGMan` 类建档**：需要后续批次找到它的完整虚表。
3. **`__TI2?AV*` RTTI 前缀判据**建议补进规则 -3。
4. **`0x620A2344` 的用途**：请在该批做完 `sub_620A2371` 后回填
   —— 它很可能是 **Win9x/NT 兼容分支选择器**，若是则应归 `library`/`platform` 而非业务。
