# B099 · IksBase · CRITICAL_SECTIONEX 析构 —— 补齐高危家族 (content_key=15f3ba4d4209)

- 批次 ID: B099
- content_key: 15f3ba4d4209
- 模块: IksBase
- 功能域: `audio` — **严重错标**（本批是临界区包装类析构，与音频无关）
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T13:40:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm` `4724–4735`（符号 + 指令逐条核对）
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c` `2451–2463`
- 导出表：`.rdata:off_62029918`（`Exported entry 16`）

---

## ★★★ 本批虽只有 1 个函数，但补齐了一个高危家族的最后一环

`0x62003510` 是 `AdmCMem::CRITICAL_SECTIONEX::~CRITICAL_SECTIONEX`。

**这个类我此前在建档中重点报告过**（`0x62003520` `CRITICAL_SECTIONEX::operator=` 用 `rep movsd` 拷贝 24 字节的已初始化 `CRITICAL_SECTION`，Win32 明确不支持）。**本批抽到了它的析构函数，三个成员现已齐全。**

### `CRITICAL_SECTIONEX` 完整家族（三个成员，全部有导出名）

| EA | 符号 | 大小 | 实现 |
|---|---|---|---|
| `0x62003500` | `??0CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | 14 B | `InitializeCriticalSection` |
| **`0x62003510`** | **`??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ`** | **8 B** | **`DeleteCriticalSection`（本批）** |
| `0x62003520` | `??4CRITICAL_SECTIONEX@AdmCMem@@QAEAAU01@ABU01@@Z` | 22 B | **`rep movsd` 拷贝 24 字节** |

三者均从 `.rdata:off_62029918` 导出表导出（`Exported entry 9 / 16 / 21`），并在导出名表中相邻出现（汇编 `50393–50398`）：

```
dd rva ??0CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ, rva ??0CTimeCounter@@...
dd rva ??1CMMTimer@@QAE@XZ, rva ??1CMem@@UAE@XZ, rva ??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ
dd rva ??4CRITICAL_SECTIONEX@AdmCMem@@QAEAAU01@ABU01@@Z
```

### ★★★ 为什么这是高危机型（本项目对 Rust 移植最重要的警示之一）

`CRITICAL_SECTION` 是**不可拷贝**的 Win32 对象：
- 内含内核对象句柄（`LockSemaphore`）与 `DebugInfo` 指针，指向系统维护的调试链表；
- 拷贝后两份结构**指向同一个内核信号量**，且**释放任一份都会让另一份悬垂**；
- `DeleteCriticalSection` 对**被复制的副本**调用 → 双重释放内核对象 / 堆损坏。

而原版**明确提供了拷贝赋值运算符**（`operator=`），且类型 `CRITICAL_SECTIONEX` 被用作**全局静态成员**：

```
?ms_cs@CMem@@0UCRITICAL_SECTIONEX@AdmCMem@@A  _RTL_CRITICAL_SECTION <0>   ; 汇编 52067
```

`CMem::ms_cs` 的类型是 `AdmCMem::CRITICAL_SECTIONEX`（不是裸 `_RTL_CRITICAL_SECTION`），**即 `CMem` 的全局锁是可被拷贝赋值的封装类**。

**对 Rust 侧的含义**：
- Kubernetes 式的「`Mutex` 不可拷贝」在这里**不是可选优化，而是必须的修正**；
- Rust 的 `Mutex<T>` 天然满足（不可 `Clone`），**照抄 Rust 语义是对的，不要为了「1:1」去实现可拷贝的锁**；
- **原版这份 `operator=` 大概率是从未被调用过的死代码**，或是仅在「对象整体搬迁」这类未触发的场景下生效。**移植时应直接省略，不要复刻。**

---

## 函数明细（1 个）

### `0x62003510` — `AdmCMem::CRITICAL_SECTIONEX::~CRITICAL_SECTIONEX` (`??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ`)
- **大小**: 8 B
- **摘要**: 临界区包装类析构，直接转调 `DeleteCriticalSection`。
- **证据**: `[ASM-VERIFIED]` — 汇编逐条：
  ```asm
  ??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ proc near ; DATA XREF: .rdata:off_62029918↓o
                  push    ecx                              ; lpCriticalSection
                  call    ds:__imp_DeleteCriticalSection    ; Indirect Call Near Procedure
                  retn
  ??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ endp
  ```
  伪 C `2460–2463`：`void __thiscall AdmCMem::CRITICAL_SECTIONEX::~CRITICAL_SECTIONEX(LPCRITICAL_SECTION lpCriticalSection) { DeleteCriticalSection(lpCriticalSection); }`
- **调用者**: 仅 `.rdata:off_62029918` 导出表（无 CODE XREF —— 说明**当前代码库无显式调用点**，可能仅由 C++ 析构语义在静态对象销毁时隐式触发，或从未被调用）
- **置信度**: high
- **备注**: `push ecx` 是 `__thiscall` 传 `this` 的惯用写法（把 `ecx` 里的 `this` 压栈变成 `__stdcall` 的第 1 参）。这也是 `__thiscall` 不可变参的体现。

---

## 批次小结

- **已确认 1 / 存疑 0**
- **本批是纯业务吗：属于「自研 C++ 包装类」但接近库代码** —— `CRITICAL_SECTIONEX` 是项目自建的 Win32 封装（非 CRT/STL），但因功能完全等同 `DeleteCriticalSection`，**移植时无需实现独立类型**。
- **域标注 `audio` 严重错标（第九例）**：本批是临界区包装类析构，与音频**毫无关系**。建议改 `memory-pool` 或 `threading`。

### 关键线索

1. **`CRITICAL_SECTIONEX` 三件套齐全**：`0x62003500` ctor / `0x62003510` dtor / `0x62003520` 拷贝赋值。
2. **`CMem::ms_cs` 的类型就是这个可拷贝封装**（汇编 `52067` 数据定义实证），不是裸 `_RTL_CRITICAL_SECTION`。
3. **本函数无任何 CODE XREF** —— 说明它在当前二进制里**没有显式调用点**。这进一步支持「`operator=` 与整个 `CRITICAL_SECTIONEX` 拷贝语义是从未使用的死代码」的判断。

### 需要主程跟进

1. **在台账里把 `CRITICAL_SECTIONEX` 记为「Rust 侧不实现、直接省略」**。它是 Win32 不支持语义的包装，复刻只会带进未定义行为。**Rust 的 `Mutex` 不可拷贝是正确的，不要改。**
2. **`CMem::ms_cs` 的类型标注应更正**为 `AdmCMem::CRITICAL_SECTIONEX`（此前可能记为 `_RTL_CRITICAL_SECTION`）。
3. **域标注改 `threading` 或 `memory-pool`**。
4. 本批只有 1 个函数（`pick_batch.py` 报「已跳过 11：已建档 11」），**属于切批粒度过细**。建议后续把 `0x62003500`~`0x62003580` 这一整段（`CRITICAL_SECTIONEX` + `CMem` 访问器）合并成一批，而不是散成多个单函数批。
