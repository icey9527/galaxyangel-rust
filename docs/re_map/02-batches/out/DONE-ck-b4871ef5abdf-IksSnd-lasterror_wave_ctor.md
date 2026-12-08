# ck-b4871ef5abdf · IksSnd · CDS 错误码存取 + wave 子对象构造 (content_key=b4871ef5abdf)

- 批次 ID: B117（会漂移，以 content_key 为准）
- content_key: **b4871ef5abdf**
- 模块: IksSnd
- 功能域: **audio**
- 处理函数数: **3**（已跳过 37：已建档 40 + thunk −3）
- 已确认: 3 / 存疑: 0
- 完成时间: 2026-12-08T13:45:00+09:00
- 执行者: wa8

---

## 函数明细

### `0x62041000` — `CDS::SetLastError`（10 B）
```c
void CDS::SetLastError(CDS *this, int a2) { *((_DWORD *)this + 1) = a2; }
```
- **大小**: 10 B（`62041000..6204100A`）｜ **证据**: `[ASM-VERIFIED]`
- **导出**: `?SetLastError@CDS@@ABEXH@Z`（`asm:24` `; Exported entry 43`）
- **置信度**: high

### `0x62041020` — `CDS::GetLastError`（4 B）
```c
unsigned int CDS::GetLastError(CDS *this) { return *((_DWORD *)this + 1); }
```
- **大小**: 4 B（`62041020..62041024`）｜ **证据**: `[ASM-VERIFIED]`
- **导出**: `?GetLastError@CDS@@QBEKXZ`（`asm:78` `; Exported entry 21`）
- **置信度**: high

### ★★ 这两个函数确认了一条早前的关键结论

`this[1]` = **`CDS+0x04`**。此前 `cds_device_lifecycle` 批已判定「**`CDS+4` 存的是 `0x510A10xx` 错误码，不是设备句柄**」，但当时是**从写入侧推断**的。本批给出**存取两侧的正面证据**：

```asm
; SetLastError
*((_DWORD *)this + 1) = a2;      // 写 +0x04
; GetLastError
return *((_DWORD *)this + 1);    // 读 +0x04
```

→ **`CDS+0x04` 是一个纯粹的自有错误码槽位，语义 = 「最近一次操作的 HRESULT/错误码」**。与 `CMusic::GetLastError`（`0x620464F0`，同样 `return this[1]`）**完全同构**，进一步印证 `CMusic ≡ CDS`。

**★ 移植要点**：`CDS` 每个方法失败时都会写 `*(this+4) = 错误码`（见 ck-e42d550ebed6 批所有 `CDS::Xxx` 的结尾 `*(CDS+4) = v; return v == 0;`）。**这是一个「错误码随最后一次调用覆盖」的隐式状态**，不是线程安全的，也不随对象复制。Rust 侧若用 `Result<>` 返回值就无需复刻；**若要与原版 EXE 的调用约定对齐（EXE 可能只查 `GetLastError()` 不看返回值），则必须保留这个槽位。**

---

### `0x62041030` — wave 子对象构造函数（96 B）

- **大小**: 96 B（`62041030..62041090`）｜ **证据**: `[ASM-VERIFIED]`（`asm:96-138` 全文逐条读过）
- **摘要**:
```c
_DWORD *__thiscall sub_62041030(_DWORD *this)   // ecx = 被构造的子对象
{
    this[0]  = 0;   // +0x00
    this[1]  = 0;   // +0x04
    this[3]  = 0;   // +0x0C
    this[4]  = 0;   // +0x10
    this[7]  = 0;   // +0x1C
    this[8]  = 0;   // +0x20
    CMem::CMem((CMem *)(this + 39));   // +0x9C
    CMem::CMem((CMem *)(this + 44));   // +0xB0
    return this;
}
```
- **汇编关键行**（`asm:105-136`）：
  ```
  105  push 0FFFFFFFFh / push offset SEH_62041030   ; ★ 标准 MSVC SEH 序言（因有 CMem 构造可能抛异常）
  117  lea ecx, [esi+9Ch]   ; CMem #1
  125  call ebx             ; ebx = __imp_??0CMem@@QAE@XZ
  126  lea ecx, [esi+0B0h]  ; CMem #2
  128  call ebx
  ```
- **★ 归属已确认**：`asm:96` `CODE XREF: sub_620417F0+74↓p`，**唯一调用者**是 `sub_620417F0`（`asm:1024` `lea ecx, [esi+4Ch]` → `call sub_62041030`）。
  → 即 **`sub_62041030` 构造的是 wave 对象内偏移 `+0x4C` 处的一个内嵌子对象**，该子对象含 **2 个 `CMem` 成员**（分别在其 `+0x9C`、`+0xB0`，间隔 `0x14`=20 B，故 **`CMem` 尺寸 = 20 B**）。
- **★ 这里必须澄清一个陷阱**：函数名旁边的 `0x62041090` **不是析构函数**。我查了 `asm:145-165`，`sub_62041090` 的参数是 `LPSTR pszFileName` 且导入 `mmioOpenA`/`mmioDescend`/`mmioRead`/`mmioAscend`/`mmioSeek`/`mmioClose`（`asm:16482-16498`）—— **它是一个 WAV 文件加载器**（RIFF/MMIO 解析），只是紧邻在 `sub_62041030` 之后，按地址相邻误判成"构造/析构对"会出错。
- **置信度**: high

---

## 附：本批顺带确证的结构尺寸（跨批可复用）

从 `sub_620417F0` 的两处调用点（`asm:1751`、`asm:5379`）读到分配大小：

```asm
push 134h              ; Size = 0x134 = 308 B
call sub_620460E0      ; IksAlloc(308)
...
mov ecx, eax
call sub_620417F0      ; wave 对象构造函数
```

★★ **`CDS` 的 wave 对象大小 = `0x134` = 308 B**（`< 0x200`，所以走 IksSnd 三级池的第 3 档；见 ck-e42d550ebed6 批的档位 `0x20`/`0x80`/`0x200`）。

其内部布局（本批 + 调用点交叉得出）：

| 偏移 | 内容 | 证据 |
|---|---|---|
| `+0x00` `+0x04` `+0x08` `+0x10` `+0x14` | 初始化清零（`sub_620417F0`） | `asm:995-999` |
| `+0x3C` | 由一个字节参数写入（`var_15`） | `asm:1000` |
| `+0x40` | `IksAlloc(0x10)` 返回的 16 B 表 | `asm:993-1005` |
| `+0x44` `+0x48` | 指向 `+0x40` 表 + `0x10`（即尾部） | `asm:1019-1021` |
| `+0x4C` 起 | `sub_62041030` 构造的子对象（含 2×`CMem` @ `+0xE8`/`+0xFC`） | `asm:1022-1024` |
| `+0x124` | 字节字段 | `asm:1027` |
| `+0x128` `+0x12C` `+0x130` | 清零 | `asm:1026-1030` |
| **总大小** | **`0x134` = 308 B** | `asm:1751`/`5379` |

- **`0x40`/`0x44`/`0x48` 三指针 = 8 B 元素向量**（`+0x44 - +0x48` 差 `0x10` = 2 个 8 B 元素，`asm:1006` `mov ecx, 2` 循环填 2 项）。**与 ck-e42d550ebed6 批的「8 B 元素 `{u32, wave*}` 向量」完全一致**，证据链闭合。

---

## 批次小结

- **已确认 3 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务（3/3）**。全部是 `CDS` 成员方法 / wave 对象构造，有 MSVC 装饰名。**无漏剔库代码。**
- **关键线索**：
  1. ★★ **`CDS+0x04` 是自有错误码槽位**（`SetLastError`/`GetLastError` 的存取两侧正证），语义 = 「最近一次操作的错误码」。**不是句柄、不是 Win32 `GetLastError()`**。此前是从写入侧推断，现从读写两侧确认。
  2. ★★ **wave 对象大小 = `0x134` = 308 B**，内部 `+0x4C` 处有内嵌子对象（含 2×`CMem`，`CMem` = 20 B），`+0x40/44/48` 是 8 B 元素向量三指针。
  3. **`CMem` 尺寸 = 20 B**（由 `+0x9C` 与 `+0xB0` 间隔 `0x14` 推出）。
  4. **`sub_62041090` 是 WAV 加载器（mmio/RIFF 解析），不是析构器** —— 按地址相邻猜"构造/析构对"会出错，记此防坑。
- **需要主程跟进**：
  1. **错误码语义对齐**：若 `GA_chs.exe` 调用 `CDS` 时只查 `GetLastError()` 而不看返回值，Rust 侧必须保留 `last_error` 槽位并保证每个方法都写它。建议核 EXE 的调用点。
  2. wave 对象 308 B 的完整字段表仍需在 `sub_620417F0` 全文中补全（本批只覆盖到 `+0x130`）。
