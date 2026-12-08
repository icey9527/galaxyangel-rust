# ck-7e5c50a86853 · Iks2DGrp · CDShow 三个内联存取器补档 (content_key=7e5c50a86853)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- content_key: **7e5c50a86853**
- 模块: Iks2DGrp
- 功能域: 队列标注 `render2d` —— **正确**（DirectShow 全屏视频播放属 2D 渲染层）
- 处理函数数: 3（**注：见「★ 批次规模异常」一节**）
- 已确认: 3 / 存疑: 0
- 完成时间: 2026-12-08T13:02:00+09:00
- 执行者: wa3

## ★ 批次规模异常

`pick_batch.py` 打印 `函数数 : 3（已剔除 37 个 thunk）`，
但**实际 thunk 计数 = 0**（`functions.master.json` 里 40 个 EA 全是 `business`）。

核对 `out/*.md` 全文后确认：
- 40 个 EA 中 **37 个此前已被 `DONE-B007-Iks2DGrp-cdshow-video-playback.md` 建档**
- 只剩 **3 个**从未出现，正是本批的 3 个

→ 那「37 个」是**已建档 EA**，不是 thunk。
`pick_batch.py` 第 210–211 行的提示文案归因错误（已在我另一份文档 `ck-c3d5de5ea957` 报 EA）。

---

## 本批 3 个函数：`CDShow` 的内联存取器

这 3 个是上一份 `DONE-B007-Iks2DGrp-cdshow-video-playback.md`（覆盖
`0x62081690`–`0x62081E90`，18 个函数）**漏掉的尾部小函数**。
它们与 `DONE-B007` 里的 `SetLastError` / `Is` / `Set` / `Reset` 属于**同一组内联存取器**：

| 函数 | 大小 | 与 `DONE-B007` 里的对称项 |
|---|---|---|
| `?SetLastError@CDShow@@AAEXK@Z` | 9 B | 已建档 |
| **`?ResetLastError@CDShow@@AAEXXZ`** | **7 B** | **本批** |
| `?Is@CDShow@@AAEKK@Z` | 12 B | 已建档 |
| `?Set@CDShow@@AAEXK@Z` | 15 B | 已建档 |
| `?Reset@CDShow@@AAEXK@Z` | 17 B | 已建档 |
| **`?Release@CDShow@@QAEXXZ`** | **8 B** | **本批** |
| **`?GetLastError@CDShow@@QAEKXZ`** | **3 B** | **本批** |

---

## 函数明细

### `0x62081B50` — `CDShow::ResetLastError(void)`（`?ResetLastError@CDShow@@AAEXXZ`）
- **大小**: 7 B
- **摘要**: `*(_DWORD *)this = 0;` —— 错误码清零。**`AAE`** = private、`__thiscall`。
- **证据**: `[PSEUDO-ONLY]` 单行赋值；装饰名给出完整签名 `private: void __thiscall CDShow::ResetLastError(void)`。
- **置信度**: high
- **★** 与 `GetLastError`（返回 `*(this)`）构成 **get/reset 一对**，
  这是「错误码积压后读取并清除」的经典模式。

### `0x62081BA0` — `CDShow::Release(void)`（`?Release@CDShow@@QAEXXZ`）
- **大小**: 8 B
- **摘要**: `CDShow::Release_impl(this, 1);` —— **公开的 `Release` 是 `Release_impl(this, 1)` 的薄封装**。
- **证据**: `[PSEUDO-ONLY]` 单行转发；装饰名 `QAE` = public、`__thiscall`、`void`。
- **置信度**: high
- **★ 这是本批最有价值的一条**：它把 `Release_impl` 的**参数语义钉死了**。
  `Release_impl(this, 1)` 的分支（见 `DONE-B007` 与伪 C 实测）：
  ```c
  if ( a2 )   // ← 公开 Release 传 1
  {
      GetWindowRect(*((HWND *)this + 8), &Rect);
      SetWindowPos(*((HWND *)this + 8), 0, Rect.left, Rect.top,
                   Rect.right - Rect.left, Rect.bottom - Rect.top, 0x60u);
  }
  ```
  → **`a2 == 1` = 「恢复父窗口原位置与大小」（`SWP_* 0x60` = `SWP_NOZORDER|SWP_NOACTIVATE`）**，
  `a2 == 0` = 快速内部释放、不动窗口。
  **内部析构路径调 `Release_impl(this, 0)`，公开 `Release()` 调 `(this, 1)`**
  —— 这解释了为什么 `Load` 失败时走的是 `Release_impl(this, 0)`（不动窗口）。

### `0x62081BB0` — `CDShow::GetLastError(void)`（`?GetLastError@CDShow@@QAEKXZ`）
- **大小**: 3 B
- **摘要**: `return *(_DWORD *)this;` —— 返回 `+0x00` 的错误码。
- **证据**: `[PSEUDO-ONLY]` 单行 return；装饰名 `QAEK` = public、`__thiscall`、`unsigned long`。
- **置信度**: high

---

## 批次小结

- 已确认 **3 / 存疑 0**。这 3 个都是 3–8 字节的内联存取器，语义无歧义。
- **本批是纯业务吗**：**是**。3 个全部属于 `CDShow`（本作自己的 DirectShow
  全屏视频播放封装类），**无 CRT、无 D3DX、无第三方库痕迹**。
  判据：装饰名为 `?Xxx@CDShow@@...` 且类名 `CDShow` 为本作自有前缀（`C` + `DShow`）。
- **域标签是否正确**：**正确**。`render2d` 合理（全屏视频叠加属 2D 渲染层）。
  ⚠ 细微之处：`CDShow` 实际是 **DirectShow + 窗口管理**（`GetWindowRect`/`SetWindowPos`/
  `CloseHandle`），严格说偏 `platform`/`video`，但归 `render2d` 不离谱。

### 关键线索

1. **★ `Release()` = `Release_impl(this, 1)`，`a2` 语义已钉死**：
   - `a2 == 1` → 先 `GetWindowRect` + `SetWindowPos(..., SWP_NOZORDER|SWP_NOACTIVATE (0x60))`
     恢复父窗口原位置，**再**释放 COM/句柄
   - `a2 == 0` → 直接释放，不动窗口
   **移植时必须区分这两条路径**，否则退出全屏视频时窗口位置会错。
2. **`CDShow` 状态字在 `+0x00`（错误码）与 `+0x04`（标志位）**：
   - `+0x00` = `HRESULT` 错误码（`GetLastError`/`ResetLastError`/`SetLastError`）
   - `+0x04` bit `0x10` = 已初始化、bit `0x20` = 文件被伪装（`CamouflageFile`）、
     bit `0xEF` 掩码 = 清除「释放中」标记
3. **`+0x40` = 文件名缓冲**（`(LPCSTR)this + 64`），长度上限 `325-64 = 261` 字节
   —— 与 `MAX_PATH` 一致（`Load` 里的 `for` 循环找 `.` 扩展名分隔符）。
4. **`CamouflageFile(this, path, mode)` 的 `mode`**：
   - `mode == 0` → 伪装（加密/改扩展名），并置 `+0x04` bit `0x20`
   - `mode == 1` → 还原，并清 `+0x04` bit `0x20`
   **这是本作防拷/资源保护机制的入口**，值得单独建档。
5. **`CoCreateInstance(&rclsid, 0, 3, &riid, ...)`（`CLSCTX_ALL = 3`）**
   + 紧接三次 `QueryInterface`（`dword_6210F5E8` / `dword_6210EF78` / `dword_6210F598`）
   —— 典型 DirectShow 图构建（`IGraphBuilder` → `IMediaControl` → `IMediaEvent`…）。
   **这 3 个 IID 需要查 DirectShow 头文件确认**（见下）。

### 需要主程跟进

1. **★ 3 个 DirectShow IID 待确认**（`Load` 里实测）：
   `dword_6210F5E8`、`dword_6210EF78`、`dword_6210F598`，
   另有 `rclsid` / `riid` 两个全局 GUID。
   按调用顺序与槽位用法推断应为
   `CLSID_FilterGraph` / `IID_IGraphBuilder` / `IID_IMediaControl` / `IID_IMediaEvent`，
   但**我无法离线确认**，只标注推断不定论。
2. **`CamouflageFile` 建议单独建档**（`0x62081E90`，391 B）——
   这是本作的资源保护机制，跨模块可能复用。
3. **`DONE-B007-Iks2DGrp-cdshow-video-playback.md` 可补 3 个漏项**：
   `0x62081B50` / `0x62081BA0` / `0x62081BB0`。本批已给出，
   建议 `DONE-B007` 作者把「18 个」更新为「21 个」并补上 `Release` 的参数语义。
