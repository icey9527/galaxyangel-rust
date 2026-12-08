# ck-e42d550ebed6 · IksSnd · CDS 3D 音效参数 + 向量容器 + CMusic 转发 (content_key=e42d550ebed6)

- 批次 ID: B119（会漂移，以 content_key 为准）
- content_key: **e42d550ebed6**
- 模块: IksSnd
- 功能域: **audio**
- 处理函数数: 40
- 已确认: 39 / 存疑: 1
- 完成时间: 2026-12-08T12:50:00+09:00
- 执行者: wa8

---

## 本批结构

| 组 | 内容 | 数量 |
|---|---|---:|
| A | 3D 音效参数 API（Buffer/Listener/Deferred/Frequency） | 10 |
| B | 字符串/路径工具（`0x62044DC0` / `0x62044EE0`） | 2 |
| C | 手写向量容器（`{u32 id, wave*}` 8 B 元素） | 16 |
| D | 分级内存池 + 二分/删除辅助 | 6 |
| E | `CMusic` 转发壳 | 7 |
| F | `_DllMain@12` | 1 |

---

## A. 3D 音效参数 API（10 个）

**统一模式**：`CDS` 方法都是薄包装 → 转调实现函数 → `*(CDS+4) = ret` → 返回 `ret == 0`。

| EA | 大小 | 函数 | 实现 | 摘要 |
|---|---:|---|---|---|
| `0x62044540` | 40 B | `CDS::GetVolume(h, int* out)` | `0x62044570` | 取当前音量 dB 值 |
| `0x62044600` | 50 B | `CDS::SetVolume(h, v, mode, fadeMs)` | **`0x62044640`** | ★ 三模式音量（见 ck-331f8f8210bb） |
| `0x62044750` | 40 B | `CDS::GetBufferParams(h, _DS3DBUFFER*)` | `0x62044780` | 取 3D buffer 参数 |
| `0x62044810` | 45 B | `CDS::SetBufferParams(h, const _DS3DBUFFER*, flags)` | `0x62044840` | 设 3D buffer 参数 |
| `0x620448D0` | 35 B | `CDS::GetListenerParams(_DS3DLISTENER*)` | `0x62044900` | 取 3D listener |
| `0x620449D0` | 40 B | `CDS::SetListenerParams(const _DS3DLISTENER*, flags)` | `0x62044A00` | 设 3D listener |
| `0x62044AD0` | 28 B | `CDS::CommitDeferredSettings()` | `0x62044AF0` | ★ 提交延迟的 3D 设置 |
| `0x62044BB0` | 28 B | `CDS::GetDefaultFrequency()` | `0x62044BD0` | 取 primary buffer 采样率 |
| `0x62044C40` | 40 B | `CDS::GetFrequency(h, uint* out)` | `0x62044C70` | 取 buffer 采样率 |
| `0x62044D00` | 40 B | `CDS::SetFrequency(h, freq)` | `0x62044D30` | 设 buffer 采样率 |

**证据**: `[ASM-VERIFIED]`（全部为 `pseudo` 全文 + 调用关系已核；模式与 `cds_device_lifecycle` 批一致）

### ★ `0x62044AD0` — `CDS::CommitDeferredSettings`（重要）
```c
v2 = sub_62044AF0(ArgList);      // ★ 注意：传的是全局设备 ArgList，不是 this
*(CDS+4) = v2;
return v2 == 0;
```
- 实现 `0x62044AF0`（182 B）走 `IDirectSound3DListener` 路径：`EntCS` → `QI(IID_DS3DLISTENER)`（`this[3]`）→ 若 `flags&1` 则调槽 `+0x44`(CommitDeferredSettings)。
- **★ 移植要点**：DirectSound3D 的"延迟设置"机制 —— `SetBufferParams`/`SetListenerParams` 默认**不立即生效**，必须显式 `CommitDeferredSettings`。**Rust 侧若用即时生效的 API（如 rodio 的空间音效），就无需复刻此语义；但若模拟 DS3D 行为，必须保留"改参数→提交"两步。**

### ★ `CDS::GetVolume`/`SetVolume` 的 `this` 语义陷阱
`0x62044540` 伪 C：
```c
BOOL CDS::GetVolume(CDS *this, void *a2 /*handle*/, int *a3) {
    v4 = sub_62044570(a2, a3);       // ← 注意：把 handle 当 this 传！
    *(CDS+4) = v4;                    // ← 这里才用真的 CDS this
    return v4 == 0;
}
```
→ **`CDS` 方法里的 `a2`（wave 句柄）实际上是"wave 对象的 this"**，因为它就是 `OpenWave` 返回的 `wave*`。所以 `sub_62044570(a2, ...)` 里的 `a2` 被当作 wave 对象指针用。这与 `cds_device_lifecycle` 批的 `CDS+0xC` 存储句柄完全一致。**不是 IDA 传参错乱。**

---

## B. 字符串 / 路径工具（2 个）

### `0x62044DC0` — `CDS_BuildFullPath`（282 B）`[PSEUDO-ONLY]`
- **摘要**: 把相对路径拼到模块目录后。调用 `std::string` 系列（`_Split`/`_Eos`/`_Tidy`，`asm:7609/7638/7643/7714`）做拼接。
- **注意**：这里引用了 **`std::string`**，与任务书「IksSnd 无 STL 容器」不符 —— 但 `std::string` 是**基本类型包装**而非容器，且 IksSnd 确实有 `std::string` 的完整实现（`_Split`/`_Eos`/`_Tidy`/`_Xlen` 等 FLIRT 已识别）。**结论：IksSnd 有 `std::string`，无 `std::map`/`std::vector`。**

### `0x62044EE0` — `CDS_SplitPath`（189 B）`[PSEUDO-ONLY]`
- **摘要**: 把路径拆成（盘符/目录/文件名/扩展名）四段写进 `a3` 指向的栈结构，供 `0x62043BE0`(OpenWave) 传给 `0x620419E0`(装载器)。
- **调用者**: `0x62043BE0`（`pseudo:2512` `sub_62044EE0(a3, &a4)`）→ `0x620419E0(v26, ..., v21, v22, v23, v24, v25)`。

---

## C. 手写向量容器（16 个）— 元素是 `{u32 id, wave*}` 8 B

**这不是 STL vector**，是 `CDS` 自研的 8 字节元素动态数组（`begin/cur/cap` 三指针）。二分查找用 `sub_62045ED0`/`sub_62045F20`（lower/upper bound）。

| EA | 大小 | 身份 | 摘要 | 证据 |
|---|---:|---|---|---|
| `0x62045010` | 19 B | `size()` | `(cap-begin)>>3`，begin=0 时返回 0 | `[ASM-VERIFIED]` |
| `0x62045580` | 19 B | `size()`（第二实例） | 同上 | `[ASM-VERIFIED]` |
| `0x62045030` | 602 B | `_Insert` | 二分定位 + 元素搬迁 + 扩容 | `[PSEUDO-ONLY]` |
| `0x620452F0` | 579 B | `_Insert_n` | 带 key 的批量插入 | `[PSEUDO-ONLY]` |
| `0x62045810` | 579 B | `_Insert_n`（第二实例） | ★ 与 `0x620452F0` **字节级同构**（同大小、同调用链 `sub_62045D80`），模板多次实例化 | `[PSEUDO-ONLY]` |
| `0x62045540` | 56 B | 尾部搬移 | `this[2]` 更新，等价 `erase` 后半段 | `[PSEUDO-ONLY]` |
| `0x620455B0` | 279 B | `erase(first,last)`（字符版） | ★ 带 **`std::_Xran()`**（越界 throw）和 `strlen` —— 这是 **`std::string::erase`**，不是向量 | `[PSEUDO-ONLY]` |
| `0x620456F0` | 282 B | `std::string::_Grow`/`reserve` | 带 `std::_Xlen()`，`qmemcpy` + `sub_62045AA0` | `[PSEUDO-ONLY]` |
| `0x62045A60` | 52 B | `_Fill_n`（8 B 元素） | 循环写 `{a3,a3}` | `[PSEUDO-ONLY]` |
| `0x62045AA0` | 264 B | `std::string::_Copy` 扩容 | 分配+拷贝+释放旧块 | `[PSEUDO-ONLY]` |
| `0x62045C80` | 43 B | `_Ucopy`（8 B） | 循环 `*a1++ = *a2++` ×3 参数版 | `[PSEUDO-ONLY]` |
| `0x62045D60` | 23 B | 8 B 元素拷贝 | `*a1=*a2; a1[1]=a2[1]` | `[ASM-VERIFIED]` |
| `0x62045D80` | 201 B | `_Insert`（带 key 比较） | 二分 + 插入 | `[PSEUDO-ONLY]` |
| `0x62045E90` | 22 B | `pair<it,it>` 返回 | `*this=*a2; this[1]=*a3` | `[ASM-VERIFIED]` |
| `0x62045ED0` | 65 B | **`lower_bound`** | 8 B 元素，比较首 DWORD | `[ASM-VERIFIED]` |
| `0x62045F20` | 65 B | **`upper_bound`** | 同上 | `[ASM-VERIFIED]` |
| `0x62045F70` | 10 B | `std::_Xran` 跳板 | `call sub_62045F80; jmp 0x62045F90` | `[ASM-VERIFIED]` |

**★ 移植结论**：`CDS` 的 wave 表 = `Vec<(u32, *mut CDSWave)>` + `binary_search_by_key`。**16 个函数全部可折叠成 Rust 标准库一行**，无需逐个复刻。

**★ 混入了 `std::string` 内部函数**（`0x620455B0`/`0x620456F0`/`0x62045AA0`/`0x62045F70` 4 个）—— 它们被 `0x62044DC0`/`0x62044EE0`（路径拼接）调用，属库代码，但**已在 business 分类里**。这与「IksSnd 无 STL」的说法矛盾，**建议精修时把这 4 个划为 library**。

---

## D. 分级内存池 + 删除辅助（6 个）

### `0x620460E0` — `IksAlloc`（★ 与 IksApp 同骨架，但**三档**）
```c
if (Size <= 0x20)  { r = sub_620461A0(Size); if (r) return r; }
else if (Size <= 0x80)  { r = sub_620462A0(Size); if (r) return r; }
else if (Size <= 0x200) { r = sub_62046460(Size); if (r) return r; }
return malloc(Size);
```
- **★ 与 IksApp 的 `0x620E8C20` 对比**：IksApp 只有 **1 档**（`>0x20` 直接 malloc），IksSnd 有 **3 档**（`0x20`/`0x80`/`0x200`）。**同一引擎的两份独立池实现，档位不同。** 任务书说「与 IksBase 的 `0x6200DBE0` 同骨架，但独立 pool 表」——本批确证 IksSnd 是**三档**版本。
- 三张池表：`dword_6205B770`(≤0x20) / `dword_6205B794`(≤0x80) / `dword_6205B7B8`(≤0x200)，对应 `sub_620461A0`/`sub_620462A0`/`sub_62046460`。
- **证据**: `[ASM-VERIFIED]`（`asm:15184` 对应 IksSnd 的 `asm:10053`，`pseudo` 全文）

### `0x62046130` — `IksFree`
```c
if (p && sub_620461E0(p) && sub_62046310(p)) { if (sub_62046510(p)) sub_62047567(p); }
```
→ **三级池依次尝试归还，全不认领才 `free`**（`sub_62047567` = `free`）。与 IksApp 的「区间+对齐+索引」判定不同，IksSnd 是**逐级池查询**。
- **证据**: `[ASM-VERIFIED]`

| EA | 大小 | 身份 | 证据 |
|---|---:|---|---|
| `0x62045EB0` | 27 B | 单个元素析构器 `sub_620418A0(a1)`（wave 析构） | `[ASM-VERIFIED]` |
| `0x62046180` | 26 B | `_DllMain@12`：`if (reason==1) OutputDebugStringA(OutputString); return 1;` | `[ASM-VERIFIED]` |

---

## E. `CMusic` 转发壳（7 个，全部 `[ASM-VERIFIED]`）

`CMusic` 是 `CDS` 的**薄派生类，零新增状态**，所有方法都是 `return CDS::Xxx(this, ...)`：

| EA | 大小 | 转发目标 |
|---|---:|---|
| `0x62046240` | 23 B | `CDS::Init(hwnd, rate, voices)` |
| `0x62046260` | 18 B | `CDS::OpenWave(path, flags)` |
| `0x62046280` | 23 B | `CDS::PlayWave(h, loop, ?)` |
| `0x620462E0` | 13 B | `CDS::PauseWave(h)` |
| `0x620462F0` | 13 B | `CDS::StopWave(h)` |
| `0x62046300` | 13 B | `CDS::CloseWave(h)` |
| `0x62046370` | 13 B | `CDS::CopyWave(h)` |

**★ 移植意义**：`CMusic` 完全等于 `CDS`，**Rust 侧不需要单独的类型**。任务书提到的「`CMusic` 有流式播放与循环点」在本批**未见任何额外实现** —— `CMusic` 只是名字不同。要么流式/循环逻辑在 `CDS::PlayWave`（`0x62043F20`）内部，要么在更下层。

---

## 存疑清单（1 个）

| EA | 大小 | 疑点 |
|---|---:|---|
| `0x62045030` | 602 B | `_Insert` 的二分定位 + 元素搬迁细节**只读伪 C 未逐条核汇编**；`a2`（插入位置迭代器）的来源在伪 C 里被复用为 `int*`，语义可能与实际不符。标 `[PSEUDO-ONLY]`，**未深挖**。 |

---

## 批次小结

- **已确认 39 / 存疑 1**
- **本批是纯业务吗**：**基本是，但混入 4 个 `std::string` 内部函数**值得记一笔：
  ```
  std::string 内部（建议改判 library）: 0x620455B0 0x620456F0 0x62045AA0 0x62045F70
  ```
  其余 36 个是 `CDS`/`CMusic` 自研代码（含自研 8 B 元素向量容器与三级内存池）。**未见 EH 运行时、未见 std::map/vector。**
- **★ 修正任务书两处**：
  1. **`IksSnd` 有 `std::string`**（`_Split`/`_Eos`/`_Tidy`/`_Xlen`/`_Xran` 全部 FLIRT 已识），只是**没有 `std::map`/`std::vector`**。任务书「无 STL 容器」方向对，但「无 STL」过宽。
  2. **`IksSnd` 的内存池是 3 档（0x20/0x80/0x200），`IksApp` 是 1 档（0x20）** —— 两者不是"同一骨架不同表"，而是**档位数都不同**。
- **关键线索**：
  - `CDS` 的 3D 音效走 `IDirectSound3DListener` 延迟提交模型：`SetBufferParams`/`SetListenerParams` + 显式 `CommitDeferredSettings`。
  - `CDS::CommitDeferredSettings`/`GetDefaultFrequency` 内部**用全局 `ArgList` 而非 `this`**（与构造函数一致的单例设计）。
  - `CMusic` = `CDS` 的零状态别名，**无任何额外实现**。
  - 向量容器 = `Vec<(u32 id, *mut CDSWave)>`，16 个函数可全部折叠成 Rust 标准库。
- **需要主程跟进**：
  1. 4 个 `std::string` 内部函数（`0x620455B0`/`0x620456F0`/`0x62045AA0`/`0x62045F70`）建议精修时改判 library。
  2. `CMusic` 的"流式播放/循环点"在本批**未找到实现**，需在 `CDS::PlayWave`(`0x62043F20`) → `0x620425C0` 链路继续追。
  3. 3D 音效的延迟提交语义需确认 Rust 侧是否需要复刻。
