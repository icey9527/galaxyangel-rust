# B107 · IksBase · `std::exception` 拷贝赋值 — 库代码漏判报告 (content_key=0b5e5330222f)

- 批次 ID: B107
- content_key: 0b5e5330222f
- 模块: IksBase
- 功能域: 队列标注 `anim`；**实测为 VC6 CRT `std::exception`，与 anim 毫无关系**
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T11:58:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm` `43085–43144`（`sub_6201886F` / `sub_62018931` 及折叠函数注释区）
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c` `24612–24622`
- 结论基于 **COFF 折叠函数注释 + 地址差 + 符号表字符串** 三重证据，非推断

---

## ★ 结论：这是漏判的 VC6 CRT 库函数

本批唯一 EA `0x62018912` **不是业务代码**，它是 VC6 CRT 中 **`std::exception::operator=(exception const &)`** 的函数体。

### 证据链（三重，互相独立）

**证据 1 — IDA 折叠函数注释直接点名**

汇编 `43085–43113` 区域：

```
; [000000D9 BYTES: COLLAPSED FUNCTION _CRT_INIT(x,x,x)]
; [0000009D BYTES: COLLAPSED FUNCTION DllEntryPoint]
; [00000030 BYTES: COLLAPSED FUNCTION __amsg_exit]
; ---------------------------------------------------------------------------
                pop     ecx
                pop     ecx
                retn
; ---------------------------------------------------------------------------
                mov     eax, ecx
                and     dword ptr [eax+4], 0
                and     dword ptr [eax+8], 0
                mov     dword ptr [eax], offset ??_7exception@@6B@ ; const exception::`vftable'
                retn

; =============== S U B R O U T I N E =======================================
sub_6201886F    proc near               ; DATA XREF: .rdata:const exception::vftable↓o
...
; [0000003D BYTES: COLLAPSED FUNCTION exception::exception(char const * const &)]
; [0000004A BYTES: COLLAPSED FUNCTION exception::exception(exception const &)]
; [0000001F BYTES: COLLAPSED FUNCTION exception::operator=(exception const &)]
```

IDA 在 `sub_6201886F` 之后**连续三条 COLLAPSED FUNCTION 注释**：
`exception::exception(char const* const&)`（0x3D）→ `exception::exception(exception const&)`（0x4A）→ **`exception::operator=(exception const&)`（0x1F = 31 字节）**。

**证据 2 — 地址差精确吻合（关键）**

- 伪 C 给 `??4exception@@QAEAAV0@ABV0@@Z` 的块头是 `/* 62018912..62018931  31 B */`
- 汇编里 `sub_62018931 proc near` 的起始地址正是 **`0x62018931`**
- `0x62018912 + 0x1F(=31) = 0x62018931` ✓ **严丝合缝**

即 `0x62018912` 就是那个 31 字节的 `exception::operator=` 的**函数入口**，它占据 `[0x62018912, 0x62018931)` 这段，而 IDA 在汇编里把它标成了「COLLAPSED FUNCTION」没有展开成 `proc near`，所以按 `proc near` 扫地址时**扫不到它** —— 这正是本批把 `0x62018912` 单独成批（1 个函数、域标 `anim`）的原因：它是一条孤立地址，无法与任何 `proc` 边界对齐。

**证据 3 — 符号表与 RTTI 全在**

- `??_7exception@@6B@` vftable（`48935`），槽位指向 `sub_6201886F`（析构）与 `?what@exception@@UBEPBDXZ`
- `??_R0?AVexception@@@8` 类型描述符，字符串 `'.?AVexception@@'`（`51168`、`51173`）
- `??_R1A@?0A@A@exception@@8` / `??_R2exception@@8` / `??_R3exception@@8` / `??_R4exception@@6B@` 完整 RTTI 层级
- `__CT??_R0?AVexception@@@8_620188C8` catchable type、多处 `catchable type 'class exception'`（`49875`/`49895`/`49929`）
- CRT 内部引用：`41983` `call ??0exception@@QAE@ABQBD@Z`、`42084` `call ??0exception@@QAE@ABV0@@Z`

**这是一整套标准 VC6 `<exception>` 实现，被链进 DLL 的 CRT 静态部分。**

### 函数语义（虽是库，仍记录以便核对）

- **大小**: 31 B
- **摘要**: `std::exception` 拷贝赋值。自赋值保护后，先 `sub_62018931`（= `_Doraise` 前的清理：重装 vftable，若 `[this+8] != 0` 则释放 `[this+4]`），再调拷贝构造。
- **证据**: `[ASM-VERIFIED]` — 伪 C `24614–24622`；`sub_62018931` 汇编 `43133–43144`：`cmp dword ptr [ecx+8],0 / mov dword ptr [ecx],offset ??_7exception@@6B@ / jz locret_62018946 / push dword ptr [ecx+4] / call sub_6200DC70`。
- **调用者**: VC6 CRT 内部（`unknown_libname_3+0x2B`、`unknown_libname_4+0x2B`，汇编 `43113` 与 `47603`/`47621` 的 `jmp sub_62018931`）；另有 `??1exception` 系列。
- **置信度**: high（函数身份）/ — （作为业务已排除）
- **注意**: `sub_62018931` 内部调用 `sub_6200DC70` —— 这是 **Ikusabu 自研池释放器**，说明这个 `exception` 的字符串缓冲是走自研池分配的。**这是 CRT 与自研分配器被交叉改写的痕迹**：VC6 原版 `exception` 用 `operator delete`，此处被重定向到 `sub_6200DC70`。这不改变「它是库代码」的结论，但说明**该 DLL 的 CRT 被定制过**，移植时对 `std::exception` 的分配假设不能照 VC6 原版来。

---

## 批次小结

- **已确认 1 / 存疑 0**（函数身份已定死；作为业务函数的价值为零）
- **本批是纯业务吗：不是 —— 是 100% 的库代码。**
  **漏判 EA：`0x62018912`**（`std::exception::operator=(exception const&)`，31 B，VC6 CRT）
- **为什么规则会漏掉它（根因，重要）**：
  1. 它在汇编里**不是 `proc near`**，而是被 IDA 标成 `COLLAPSED FUNCTION` 注释 —— 任何「按 `proc near` 枚举函数」的规则都扫不到它。
  2. 它没有落在任何已定义的剔除区间（zlib `0x6200E280–0x620156E0`、STL map `0x6200A6B0–0x6200B6B0`）内。
  3. 它不引用任何已知哨兵（`0x620306xx`）—— 因为它是纯 C++ 异常类，不碰容器。
  4. 新规则「`?Func@@YA` → 业务」也救不了它的判定：`??4exception@@QAEAAV0@ABV0@@Z` 是 `QAE`（实例方法）不是 `YA`（全局函数），且**名字里没有 Ikusabu 的类前缀**（`CIdxRead`/`CIpfRead`/`CMem`/`CLog`/`CMMTimer`/`CIdx...`）。
- **建议的新判据（可操作）**：凡是满足以下任一条的 EA，应判为 library：
  1. 类名 ∈ `{exception, bad_alloc, bad_cast, bad_typeid, logic_error, runtime_error, _Lockit, _Locinfo, _String_base}` 等 **C++ 标准库/CRT 异常与本地化类**
  2. 汇编里该 EA 位于 `COLLAPSED FUNCTION` 注释覆盖的字节范围内
  3. 符号含 `??_7`（vftable）/ `??_R`（RTTI）/ `__CT??`（catchable type）等 RTTI 前缀
- **关键线索**：
  1. **本 DLL 的 CRT 被定制过**：`std::exception` 的字符串缓冲释放走到了自研池 `sub_6200DC70`（`sub_62018931` 内）。移植时不能假设 `std::exception` 用标准 `operator delete`。
  2. `0x62018912` 这条「落单的 1 函数批次」本身就是**规则缺陷的信号** —— 正常业务函数不会孤立到无法与 `proc` 边界对齐。**建议把「批次只含 1 个函数、且其 EA 无对应 `proc near`」作为自动预警条件**，能捞出同类漏判。
- **需要主程跟进**：
  1. 将 `0x62018912` 从 IksBase 业务计数中剔除（258 → 257）。本批实际业务贡献 = **0**。
  2. 采纳上述「新判据」三条，特别是 **COLLAPSED FUNCTION 覆盖范围** 这条 —— 它可能是其他模块同类漏判的共同根因（建议全库扫一遍 `COLLAPSED FUNCTION` 注释里的 EA 是否被误分到业务批次）。
  3. **域标注错误（第四例）**：queue 标 `anim`，实际是 CRT 异常类。剔除后本批无任何 anim 内容。
