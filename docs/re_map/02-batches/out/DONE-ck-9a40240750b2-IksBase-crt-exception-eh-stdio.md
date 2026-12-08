# B111 · IksBase · VC6 CRT 大面积漏判（异常族 / EH / stdio / heap）(content_key=9a40240750b2)

- 批次 ID: B111
- content_key: 9a40240750b2
- 模块: IksBase
- 功能域: 队列标注 `memory`；**实测为 VC6 CRT 运行时，与 Ikusabu 业务无关**
- 处理函数数: 33
- 已确认: 33 / 存疑: 0
- 完成时间: 2026-12-08T12:22:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm` `43085–43200` 及伪 C 全段交叉
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- 33 个 EA 全部命中伪 C 精确块；逐块读函数体 + 查 IDA 的 `COLLAPSED FUNCTION` 注释确认符号身份

---

## ★★ 结论：本批 33 个 EA 全部是 VC6 CRT，业务贡献 = 0

这是一个**整批被误判为业务**的 CRT 段。地址区间 `0x620163E0–0x6201F85E` 连续覆盖了 VC6 CRT 的六大子系统：

| 子系统 | 代表符号 | 说明 |
|---|---|---|
| C++ 异常类 | `std::exception`、`std::logic_error`、`std::length_error`、`_Xran`、`Xlen` | `_TI3_AVlength_error_std__` |
| 类型信息 | `type_info::~type_info`、`operator==`、`operator!=`、`before` | RTTI |
| 结构化异常处理 | `__EH_prolog`、`__except_handler3`、`___CxxFrameHandler`、`_CxxThrowException`、`_UnwindNestedFrames`、`_CallCatchBlock2`、`CatchGuardHandler`、`_CallSETranslator`、`TranslatorGuardHandler`、`_GetRangeOfTrysToCheck`、`_JumpToContinuation`、`__ArrayUnwind` | 完整 C++ EH |
| 数值/字符串转换 | `_atol`、`__atoi64`、`_strtol`、`_strtoxl`、`_strtoul`、`_mbsrchr`、`_strrchr`、`_strcpy`、`_strcat`、`_strcmp`、`_strchr`、`_strstr`、`_strncmp`、`_strncnt`、`_strlen` | |
| stdio | `_fopen`、`_fwrite`、`_fread`、`_fclose`、`_sprintf`、`_vsprintf`、`_fseek`、`_ftell`、`_fflush`、`_flsall`、`_fputc`、`_fgetc`、`_puts`、`__openfile`、`__getstream`、`__flsbuf`、`__output`（1825 B）、`__read_lk`、`__write_lk` | |
| 堆管理（SBH） | `___sbh_heap_init`、`___sbh_find_block`、`___sbh_alloc_block`、`___sbh_alloc_new_region`、`___sbh_alloc_new_group`、`___sbh_resize_block`、`___sbh_heap_check` | VC6 small-block heap |
| 进程/线程/区域 | `__beginthreadex`、`__threadstartex`、`__endthreadex`、`__CRT_INIT`、`DllEntryPoint`、`_setlocale`、`__setmbcp`、`_toupper`、`_tolower` | |

**这不是 zlib、也不是 STL map 区间** —— 它是 DLL 静态链接的 CRT 主体，散落在 `0x620163E0–0x6201F85E`（约 37 KB），完全落在所有已定义剔除区间之外。

### 与我上批报的 `std::exception` 是同一根因

我上批（`0b5e5330222f`）报的 `0x62018912`（`exception::operator=`）就在本批的地址区间**内部**，本批的 `0x6201888B` / `0x620188C8` / `0x62018931` 是它的紧邻兄弟：

```
; [0000003D BYTES: COLLAPSED FUNCTION exception::exception(char const * const &)]   ← 0x6201888B
; [0000004A BYTES: COLLAPSED FUNCTION exception::exception(exception const &)]      ← 0x620188C8
; [0000001F BYTES: COLLAPSED FUNCTION exception::operator=(exception const &)]      ← 0x62018912 (上批)
; [0000000D BYTES: COLLAPSED FUNCTION exception::what(void)]                        ← 0x62018947
; [00000029 BYTES: COLLAPSED FUNCTION type_info::~type_info(void)]                  ← 0x62018954
; [0000001C BYTES: COLLAPSED FUNCTION type_info::`scalar deleting destructor'(uint)]
; [0000001B BYTES: COLLAPSED FUNCTION type_info::operator==(type_info const &)]
; [0000001C BYTES: COLLAPSED FUNCTION type_info::operator!=(type_info const &)]
; [0000001F BYTES: COLLAPSED FUNCTION type_info::before(type_info const &)]
```

**地址完全连续、符号全部可读**。这证明上批我判定的「COLLAPSED 函数族」不是孤例，而是**一整个连续的 CRT 段**。上批我只能看到 1 个，本批看到了整段。

---

## 33 个 EA 逐个定性

全部为 **library（VC6 CRT）**，无一业务：

| EA | 大小 | 身份 |
|---|---|---|
| `0x620163E0` | 93 B | `std::logic_error` 拷贝构造（`vftable = &std::logic_error::vftable`） |
| `0x620164B3` | 24 B | `std::length_error` 构造（`vftable = &std::length_error::vftable`） |
| `0x6201659B` | 24 B | `std::length_error` 变体构造 |
| `0x620166DB` | 12 B | CRT 桩函数 |
| `0x62017455` | 233 B | `_memcpy` 相关 CRT helper（引用 `dword_62030C48`） |
| `0x620176C7` | 16 B | CRT 桩（`__ftol`/`_malloc` 邻接） |
| `0x62017B6A` | 47 B | `fwrite` 包装（`_lock_file`/`_unlock_file`） |
| `0x62017D20` | 47 B | `fread` 包装（同上） |
| `0x62017F78` | 9 B | `flsall(1)` 调用 |
| `0x6201817D` | 16 B | `fputc(Character, Stream)` |
| `0x62018343` | 60 B | `__output` 的 stdout 包装（`_stbuf`） |
| `0x620184DF` | 17 B | `sub_6201817D(Character, &File)` → `putchar` |
| `0x620184F0` | 11 B | `putchar` 转发 |
| `0x620184FB` | 65 B | `printf` 家族（`va_start`） |
| `0x62018578` | 317 B | **`_malloc`/`_nh_malloc` 的 SBH 分配入口**（`dword_62030C48==3` 分支、`(v2+15)&0xFFFFFFF0` 对齐到 16） |
| `0x6201888B` | 61 B | `exception::exception(char const* const&)` |
| `0x620188C8` | 74 B | `exception::exception(exception const&)` |
| `0x62018931` | 22 B | `exception` 清理 helper（重装 vftable，`if ([this+8])` 释放 `[this+4]`） |
| `0x620189F3` | 11 B | `type_info` 辅助桩 |
| `0x62018F81` | 86 B | `?terminate`/`?unexpected` 邻接的 CRT 桩 |
| `0x62019BC7` | 815 B | `__output` 族（引用 `dword_62030850/62030C40/62030C48`） |
| `0x6201A537` | 45 B | `_strrchr` 邻接 CRT helper |
| `0x6201A8F6` | 809 B | `___sbh_alloc_block`（SBH 核心，引用 `62030C28/C2C/C34/C38`） |
| `0x6201B7EC` | 324 B | SBH 相关（`dword_6203084C`） |
| `0x6201BA48` | 87 B | SBH 辅助 |
| `0x6201BA9F` | 69 B | SBH 辅助（`dword_6203084C`） |
| `0x6201BAE4` | 520 B | SBH region 管理 |
| `0x6201BCEC` | 292 B | SBH / heap 辅助 |
| `0x6201BE10` | 169 B | SBH / heap 辅助 |
| `0x6201F75D` | 22 B | `__ld12cvt` 族（long double 转换） |
| `0x6201F773` | 22 B | 同上 |
| `0x6201F803` | 45 B | `__atoldbl` 邻接 |
| `0x6201F85E` | 45 B | `__atoldbl` 邻接 |

---

## 批次小结

- **已确认 33 / 存疑 0**（全部定性为 CRT，身份由符号表直接确认）
- **本批是纯业务吗：不是 —— 是 100% 的 VC6 CRT。业务增量 = 0。**
- **漏判 EA 清单：本批全部 33 个**（见上表）
- **根因分析（比上批更完整）**：
  1. **连续 37 KB 的 CRT 段**完全落在已定义剔除区间之外。现有剔除靠「区间 + 已知库签名」，而 VC6 CRT 是**按符号识别**的，FLIRT 只认了一部分（如 `_memcpy`/`_strlen` 等常见符号认了，但 `exception`/`type_info`/`__sbh_*`/`__output` 这些没认全）。
  2. 上批我报的「COLLAPSED FUNCTION」根因在这里得到确认：**整段都是 COLLAPSED + 符号可读**。规则如果只看 `proc near` 就会整段漏掉或整段误收。
  3. 这批 EA 的**共同特征极强**：符号全在 `.rdata:off_62029918` 之外的 CRT 区、且大量是 `__`/`_` 前缀的 CRT 内部名。

- **★ 建议的剔除规则（可直接实现，覆盖整段）**：
  1. **按地址区间整段剔除** `0x620163E0–0x62020000`（CRT 主体）。这是最简单有效的办法 —— 本批 + 上批 + 相邻批次都会一次性解决。
  2. 或按符号前缀剔除：`_`/`__`/`_CRT`/`_Cxx`/`__sbh`/`__EH` 开头，且不含 Ikusabu 类名（`CIdx`/`CIpf`/`CMem`/`CLog`/`CMMTimer`/`CIdxRead`）。
  3. 或按符号精确名剔除：`exception`/`type_info`/`logic_error`/`length_error`/`bad_alloc`/`bad_cast`/`bad_typeid`/`_Lockit`/`_Locinfo`/`_String_base`/`_Xran`/`_Xlen`/`_Eos`/`_Tidy`/`_Grow`。

- **关键线索**：
  1. **本批有 `_malloc` 的 SBH 实现**（`0x62018578`，317 B，`(size+15)&~15` 对齐、`dword_62030C48==3` 分支）。这与 Ikusabu 自研 size-class 池 (`sub_6200DBE0`) **是两套完全不同的分配器**。**确认：IksBase 里 CRT malloc 与自研池并存** —— 移植时不要把两者混为一谈。
  2. `_memcpy` 出现**两个副本**（`0x62017120` 821 B、`0x62018AF0` 821 B），是 MSVC 的 `/Gy` 分段 + 不同编译单元各自内联所致。属正常现象，不必记为重复代码。
  3. 本批 `0x62017B6A`/`0x62017D20`（`fwrite`/`fread` 的 `_lock_file` 包装）说明 **CRT 层有完整文件锁**。而 Ikusabu 自己的 `CIpfRead` 用的是 `CRITICAL_SECTION`。**两套锁机制并存。**

- **需要主程跟进**：
  1. **强烈建议按 `0x620163E0–0x62020000` 整段剔除**。本批 33 个 + 我上批的 `0x62018912` 都在段内，预期一次性救回 33+ 个误判。
  2. **域标注错误（第六例）**：queue 标 `memory`，实际是 CRT。虽然 CRT 里有堆管理器（SBH）算"memory"，但那不是 Ikusabu 的内存池，域标注会误导移植时把 CRT 堆当成游戏内存系统。**建议 CRT 段统一标 `library-crt`，不参与业务域统计。**
  3. 修正计数：本批 **33 个全部剔除**，IksBase 业务数应再减 33（286 → 253，含上批 `0x62018912` 则 → 252）。
