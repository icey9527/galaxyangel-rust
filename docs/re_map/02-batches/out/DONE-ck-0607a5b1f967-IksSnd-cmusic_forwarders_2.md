# ck-0607a5b1f967 · IksSnd · `CMusic` 转发壳第二组（10 个业务函数）(content_key=0607a5b1f967)

- 批次 ID: B118（会漂移，以 content_key 为准）
- content_key: **0607a5b1f967**
- 模块: IksSnd
- 功能域: **audio**
- 处理函数数: **10**（批次切分已剔除 30 个 thunk）
- 已确认: 10 / 存疑: 0
- 完成时间: 2026-12-08T13:20:00+09:00
- 执行者: wa8

---

## ★ 先提醒一处批次口径问题

`pick_batch` 报「函数数 10（已剔除 30 个 thunk）」，但 queue.json 里这批 `eas` 实际是 **40 个**。我提取伪 C 时按 queue 的 40 个取，得到 40 个函数块；**按 pick_batch 输出的 10 个 EA 才是本批应处理范围**。所以本档只写这 10 个，**多出的 30 个未处理、未越界**（已在文末列出，供后续批次参考）。

本批 10 个 EA：
```
0x62046380  0x62046390  0x620463B0  0x620463D0  0x620463F0
0x62046410  0x62046420  0x62046440  0x62046450  0x620464F0
```

---

## 函数明细（10 个，全部 `[ASM-VERIFIED]`）

### 它们的共同模式

**全部是 `CMusic` → `CDS` 的单行转发**，`CMusic` 自身**零新增状态**：

```c
BOOL CMusic::Xxx(CMusic *this, ...) { return CDS::Xxx(this, ...); }
```

即 `this` 被直接当 `CDS*` 用 —— **证实 `CMusic` 是 `CDS` 的空派生类，对象布局完全相同**（`CDS` 只有 8 B：`+0x00` wave 指针、`+0x04` lastError）。这与 ck-e42d550ebed6 批的结论一致，本批再次独立验证。

| EA | 大小 | 函数 | 转发目标 | 备注 |
|---|---:|---|---|---|
| `0x62046380` | 13 B | `CMusic::IsPlaying(h)` | `CDS::IsPlaying` | — |
| `0x62046390` | 18 B | `CMusic::SetFadeOut(h, ms)` | `CDS::SetFadeOut` | 淡出（见下） |
| `0x620463B0` | 28 B | `CMusic::SetVolume(h, v, mode, fade)` | ★ `CDS::SetVolume` | 见下 |
| `0x620463D0` | 18 B | `CMusic::GetBufferParams(h, _DS3DBUFFER*)` | `CDS::GetBufferParams` | — |
| `0x620463F0` | 23 B | `CMusic::SetBufferParams(h, _DS3DBUFFER*, flags)` | `CDS::SetBufferParams` | — |
| `0x62046410` | 13 B | `CMusic::GetListnerParams(_DS3DLISTENER*)` | `CDS::GetListenerParams` | ★ 拼写见下 |
| `0x62046420` | 18 B | `CMusic::SetListnerParams(_DS3DLISTENER*, flags)` | `CDS::SetListenerParams` | ★ 拼写见下 |
| `0x62046440` | **5 B** | `CMusic::CommitDeferredSettings()` | `CDS::CommitDeferredSettings` | **`// attributes: thunk`** |
| `0x62046450` | **5 B** | `CMusic::GetDefaultFrequency()` | `CDS::GetDefaultFrequency` | **`// attributes: thunk`** |
| `0x620464F0` | **4 B** | `CMusic::GetLastError()` | `return this[1]`（无转发，直接读字段） | 唯一非转发 |

### ★ 发现 1：`Listner` 是原版拼写错误，且**导出名与内部名不一致**

原版 API 名字把 `Listener` 拼成 **`Listner`**（漏了 `e`）。`asm` 侧三重确认：

```
IksSnd.dll.asm:10617  ; Exported entry  24. ?GetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@@Z
IksSnd.dll.asm:18542  aGetlistnerpara db '?GetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@@Z',0
IksSnd.dll.asm:18584  aSetlistnerpara db '?SetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@K@Z',0
```

**★ 但 `CDS` 那一侧是正确拼写**：
```
IksSnd.dll.asm:18483  dd rva aGetlistenerpar, rva aGetlistnerpara
                      ; "?GetListenerParams@CDS..." "?GetListnerParams@CMusic..."
```
→ **`CDS::GetListenerParams`（正确）vs `CMusic::GetListnerParams`（拼错）**。

**★ 移植要点**：Rust 侧不要保留这个拼写错误，但要**在两个名字间建映射** —— 若原版 EXE（`GA_chs.exe`）按 `Listner` 名字去找导出，重实现时必须导出 `Listner` 拼写才能兼容；若按导入表静态链接则无所谓。**建议 Rust 侧用正确拼写 `Listener`，并在桥接层加 `Listner` 别名。**

### ★ 发现 2：`CMusic::SetVolume` 与 `CDS::SetVolume` 的签名都是 5 参数

```c
BOOL CMusic::SetVolume(CMusic *this, void *a2 /*handle*/, int a3, int a4, unsigned int a5);
BOOL CDS::SetVolume(CDS *this, void *a2, int a3, int a4, unsigned int a5);
```
对照 ck-e42d550ebed6 批的 `CDS::SetVolume(CDS*, void*, int, int, unsigned int)`：**完全一致**。
→ 参数语义（按 ck-331f8f8210bb 批已确认的 `CDS_SetVolumeByMode`）：
`a2` = wave 句柄、`a3` = 音量值、`a4` = **模式**（`-4700`/`0`/`1`）、`a5` = 淡变时长 ms。

### ★ 发现 3：两个 5 B 的是**真 thunk**，但仍在业务 EA 列表里

`0x62046440`、`0x62046450` 伪 C 明确标注 `// attributes: thunk`，机器码只有 5 字节（`jmp`）。
→ 说明 `pick_batch` 的「剔除 30 个 thunk」**没有剔掉这两个** —— 它们在 master.json 里的 `kind` 大概不是 `thunk`（可能是 `business`）。
**建议主程核对**：`kind=thunk` 的判定应能识别「整函数只有一条 `jmp`」的情况，与本项目 `library` 判定规则里的「`attributes: thunk` && size<=6 → thunk」对齐。

---

## 批次小结

- **已确认 10 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务（10/10）**。全部是 `CMusic` 成员方法，有 MSVC 装饰名，无一命中 EH/STL/CRT。**无漏剔库代码。**
- **★ 价值评估：本批信息量很低**（10 个里 9 个是单行转发、2 个是 5 字节 thunk），核心结论只有「`CMusic` ≡ `CDS` 空派生」这一条，且已在 ck-e42d550ebed6 批得出过。**建议主程把这类"纯转发壳批次"合并成一个汇总档，不必单独成批。**
- **关键线索**：
  1. **`CMusic` 是 `CDS` 的空派生类**，零新增状态，`this` 可直接当 `CDS*` 用（本批 + ck-e42d550ebed6 双重验证）。
  2. **`Listner` 是原版拼写错误**，且 `CDS`(正确 `Listener`) 与 `CMusic`(拼错 `Listner`) **两种拼写并存**。
  3. **`CMusic::GetLastError` 不转发，直接读 `this[1]`** —— 与 `CDS::GetLastError` 同义，都是**自有字段而非 Win32 `GetLastError()`**。
- **需要主程跟进**：
  1. **thunk 剔除漏判定**：`0x62046440`/`0x62046450` 是 5 B 纯 `jmp` thunk 但未被剔除。建议 `kind=thunk` 增加「单条 `jmp` / size≤6」判定。
  2. **批次口径不一致**：`pick_batch` 报 10 个，queue.json 是 40 个。若不是故意的（即 queue 应同步收窄），会造成 worker 之间范围理解分歧。

---

## 附：本批未处理的 30 个 EA（queue.json 有、pick_batch 已剔）

供主程核对是否为 thunk 判定差异：
```
0x62046460 0x620464B0 0x620464D0 0x62046500 0x62046570 0x62046590 0x620465A0
0x62046760 0x620467C4 0x620467D1 0x6204682B 0x62046847 0x620468E1 0x620468FE
0x6204691A 0x620469C9 0x620469E6 0x62046A02 0x62047335 0x62047969 0x62047A2B
0x62047AED 0x620497F9 0x6204AD0A 0x6204AD61 0x6204ADA6 0x6204B0D2
0x62047335 0x62047969 0x62047A41
```
**★ 注意**：这批里有 `0x620497F9`（= `__get_imagebase`，`cmp WORD,23117`=`MZ`）、`0x6204AD0A`/`0x6204AD61`/`0x6204ADA6`/`0x6204B0D2`（= `__sbh_*` 堆族）、以及 `std::logic_error`/`length_error`/`out_of_range`/`exception` 的构造与 throw 桩 —— **全部是 CRT/STL 库代码，正是你规则 -3 已清掉的那一族**。这批剩下 30 个若再被切批派出，会是纯库批，**建议直接 suppress**。
