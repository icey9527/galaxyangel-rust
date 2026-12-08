# 批次 e12644bef5c3 · Iks2DGrp · 「save_load」实为 IAT 导入跳转桩（假阳性）(content_key=e12644bef5c3)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B004（会漂移，仅记录，不作文件名）
- content_key: e12644bef5c3
- 模块: Iks2DGrp
- 功能域: **save_load（原判）→ 实为 `IksBase.dll` 的 IAT 导入跳转桩（thunk）**
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T11:48:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。数据源全部是仓库内本地静态导出件：
  - `reverse/ida_pseudo/Iks2DGrp.c`（Hex-Rays，135404 行）+ `reverse/ida_pseudo/Iks2DGrp.index.json`（EA→行号/结束 EA）
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（IDA 反汇编，含 `; Imports from ...` 区段）
- 未做 Rust 侧对照；文中名字是**本文件内的描述，未落库**。

## ★ 结论先行：本批不是业务函数，是 IAT 跳转桩

`0x6209EE4C` 的伪 C 原文只有两行：

```c
// attributes: thunk
unsigned int __cdecl LoadToCMem(const char *a1, struct CMem *a2)
{
  return __imp_?LoadToCMem@@YAKPBDPAVCMem@@@Z(a1, a2);
}
```

`reverse/ida_asm/Iks2DGrp.dll.asm` 第 240272 行起的 `; Imports from IksBase.dll` 区段里，
该符号带明确声明：

```
; __declspec(dllimport) unsigned long __cdecl LoadToCMem(char const *, class CMem *)
                extrn __imp_?LoadToCMem@@YAKPBDPAVCMem@@@Z:dword
                                        ; CODE XREF: CD3DCursor::SetCursor(...)+B3↑p
                                        ; sub_620870B0+49↑p ...
```

→ **`LoadToCMem` 的真实实现在 `IksBase.dll` 里，不在 `Iks2DGrp.dll`。**
`0x6209EE4C` 只是编译器为本 DLL 生成的、指向 IAT 槽的 6 字节跳转桩。

## ★ 为什么会漏判（pick_batch 的三处修复仍未覆盖这一种）

本批被判成 `业务 / save_load / 1 个函数`，但真相是 thunk。原因有三个，**逐个都能证伪**：

| pick_batch 的判据 | 本 EA 的实际情况 |
|---|---|
| ①「剔除 thunk（纯 `ret` 空桩）」 | 本 EA **不是** `ret` 空桩，它是 `jmp ds:__imp_xxx`（6 B）。判据只认 `ret`，漏了 `jmp [IAT]`。 |
| ②「MSVC 装饰名优先判业务」 | 本 EA 名字 `?LoadToCMem@@YAKPBDPAVCMem@@@Z` 是**教科书级的 MSVC 装饰名**，于是被判成业务。**但装饰名只说明"这是 C++ 符号"，不说明"这是本模块实现的"** —— `dllimport` 的导入符号同样是装饰名。 |
| ③「EA 列表只列真业务函数」 | EA 来自 `queue.json` 的批次切分，切分时未看函数的 6 B 尺寸与 `attributes: thunk` 标记。 |

**关键区分点（建议作为新判据）**：查看 `reverse/ida_asm/Iks2DGrp.dll.asm` 的
`; Imports from <DLL>` 区段，若符号以 `extrn __imp_<名字>:dword` 出现 ⇒ **该名字的实现在别的 DLL**，
本模块里同名的 6 B 函数一律是跳转桩，**不是业务函数，也不该进业务队列**。

## ★ 附带的第二个漏判：连「库」都不是，是"外部 DLL 边界"

本 EA 既不是业务代码，也**不是本模块的库代码**（既不属于 D3DX8 / libjpeg / STL / CRT）。
它是一条**跨 DLL 边界**：`Iks2DGrp.dll` → `IksBase.dll`。
所以它既不该计入业务量，也不该计入"库剔除"，应单列一档：**IMPORT-THUNK（外部依赖边界）**。

本仓这种桩有 **两个连续块，共 164 个**（用 `index.json` 中 `end - ea == 6` 且地址连续筛出）：

| 区间 | 数量 | 归属 |
|---|---|---|
| `0x6209ECC0–0x6209EEA0` | **80 个** | `IksBase.dll`（`CMem` / `CIdxRead` / `IPFProc` 那一套） |
| `0x621057F2–0x621059EA` | **84 个** | `KERNEL32` / `USER32` / `GDI32` / `ole32` / `ADVAPI32`（`Sleep`/`CreateThread`/`HeapAlloc`…） |

全 DLL 的 6 B 条目共 **262 个**，除上述两个连续块（164 个）外还有 98 个散落
（在 `0x6208xxxx`/`0x620Axxxx`/`0x620Cxxxx`/`0x620Dxxxx`/`0x620Exxxx`/`0x6210xxxx` 各区），
**建议一并核查**，其中大部分预计也是导入桩。

**`0x6209EE4C` 恰好落在第一个块的中间**（前一个是 `??1CMem@@UAE@XZ_0` @`0x6209EE46`，
后一个是 `??0CMem@@QAE@XZ` @`0x6209EE52`），位置完美吻合"`IksBase.dll` 导入桩序列"。

## 函数明细

### `0x6209EE4C` — `ImportThunk_IksBase_LoadToCMem`
- **大小**: 6 B（`0x6209EE4C..0x6209EE52`）
- **摘要**: `IksBase.dll` 的 `LoadToCMem(char const*, CMem*)` 的 IAT 跳转桩：无条件跳到
  `__imp_?LoadToCMem@@YAKPBDPAVCMem@@@Z` 指向的导入槽，本 DLL 内**没有任何实现**。
  该 API 的语义（从 IPF/文件读资源并装入 `CMem`）在 `IksBase.dll` 侧，不在本批范围。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`
  - 伪 C 首行带 IDA 的 **`// attributes: thunk`** 标记，函数体只有一条
    `return __imp_?LoadToCMem@@YAKPBDPAVCMem@@@Z(a1, a2);`
  - asm 的 `; Imports from IksBase.dll` 区段有 `extrn __imp_?LoadToCMem@@YAKPBDPAVCMem@@@Z:dword`
    及 `__declspec(dllimport)` 注释；该 EA 自身在 asm 里**没有独立 `proc near` 块**（属 COLLAPSED/跳转桩区）
  - `index.json` 记录 `ea=0x6209EE4C, end=0x6209EE52`，差 6 B，与 `jmp ds:[IAT]` 指令长度吻合
- **调用者**: 本 DLL 内 5 处 `call ds:__imp_?LoadToCMem@@YAKPBDPAVCMem@@@Z`
  （`CD3DCursor::SetCursor(...)+B3`、`sub_620870B0+49`，及 asm 第 228 / 11592 / 14722 / 22941 / 36574 行所在调用点）
- **置信度**: high（**判定"它是 thunk"= high；判定"它属于 save_load 域"= 错误，已推翻**）

## 批次小结

- **已确认 1 / 存疑 0**（唯一那个 EA 已 100% 定性：导入桩）
- **本批是纯业务吗：不是，业务量为 0。** 本批唯一 EA 是 `IksBase.dll` 的 IAT 导入跳转桩，
  既非业务、也非本模块库，属**外部 DLL 依赖边界**。

- **需要主程跟进（这是本轮最重要的产出）**：
  1. **`pick_batch` 的 thunk 判据要扩**：现在只认"纯 `ret` 空桩"，
     必须**同时认 `attributes: thunk` 伪 C 标记** 和 **`jmp ds:__imp_*` / `call ds:__imp_*` 的 6 B 形态**。
     判据可以直接读伪 C 第 2 行的 `// attributes: thunk`，这是 IDA 白送的、最稳的信号。
     → 若采纳，本批 `e12644bef5c3` 这类批次会整体消失。
  2. **`MSVC 装饰名优先判业务` 这条会制造新假阳性**：`dllimport`/`extrn` 的符号也是装饰名。
     建议改为**三级判定**：
     ```
     若 name 出现在 asm 的 "Imports from <DLL>" 区段（extrn __imp_*）→ IMPORT-THUNK（外部边界，剔除）
     否则若 name 是 MSVC 装饰名                                      → 业务（优先）
     否则若含库特征（D3DX8 HRESULT / _Tree 哨兵 / libjpeg 串 / CRT vftable）→ 库（剔除）
     ```
     **顺序很重要：导入检查必须排在装饰名检查之前**，否则装饰名会把导入桩抢走。
  3. **批量复核 164 个导入桩**：`0x6209ECC0–0x6209EEA0`（80 个，IksBase）
     与 `0x621057F2–0x621059EA`（84 个，系统 DLL）。这 164 个 EA 应从业务队列整体剔除。
     另 98 个散落 6 B 条目建议同法扫一遍。
  4. **`IksBase.dll` 是本模块的真实依赖大头**：`CMem`（`??0/??1/??4/Alloc`）、`CIdxRead`
     （`Open`/`OpenSection`/`GetIntFromIdx`/`GetIntFromKey`/`impl_GetStrFrom*`）、
     `LoadToCMem`、`InstallIPFProc`/`UnInstallIPFProc` **全在 IksBase 里**。
     这解释了我在 B004(`61cf26d7c0a2`) 与 B005(`0f30dea980a4`) 两批里反复看到
     `CMem::CMem`/`CMem::Alloc`/`CIdxRead::OpenSection` 被当"本作自己的类"处理 ——
     **它们确实本作拥有，但实现不在这 6 个 DLL 的当前模块，需要连 IksBase 一起建桥接表**。
     建议进 `PROGRESS.md` 的跨 DLL 桥接表（我不改该文件，交主程）。
