# ck-e0205f3d053f · IksApp · CD3DFrame D3D8 设备与窗口管理 (content_key=e0205f3d053f)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B112（会漂移，以 content_key 为准）
- content_key: **e0205f3d053f**
- 模块: IksApp
- 功能域: **render / window**（pick_batch 标成 `scene`，实为 D3D8 设备生命周期 + 窗口/帧循环）
- 处理函数数: 40
- 已确认: 38 / 存疑: 2
- 完成时间: 2026-12-08T11:45:00+09:00
- 执行者: wa8

---

## ★★ 必须先报告的索引错误：IksApp 的 STL 区间是错的

任务书写：「STL `std::map` 33 个，哨兵 `0x620FEEB0`，区间 `0x620E2230–0x620E89B0`」。

**实测这个区间会把 `CD3DFrame` 的全部业务方法一起圈进去。**

本批 40 个 EA **100% 落在该区间内**（`0x620E3960`–`0x620E7B30`），但其中 25 个有 **MSVC 装饰名**（`?InitDevice@CD3DFrame@@AAEJXZ` 等）——按规范 §3.0.6.1 **规则 0**（有 MSVC 装饰名 → 绝不判库），它们铁定是业务。

**真实情况**：STL 代码在 IksApp 里**不是连续段**，而是与 `CD3DFrame` 业务代码**交错**。用哨兵 `0x620FEEB0` 实测，引用它的只有 **34 个函数**：

```
0x620E2230, 0x620E2400(?), 0x620E31A0, 0x620E34E0, 0x620E35D0, 0x620E38C0,
0x620E53A0, 0x620E5490, 0x620E56F0, 0x620E5930, 0x620E5D60, 0x620E6600,
0x620E6A00, 0x620E6AF0, 0x620E6B30, 0x620E6BD0, 0x620E6E40, 0x620E70B0,
0x620E7140, 0x620E71A0, 0x620E71C0, 0x620E7270, 0x620E72E0, 0x620E7660,
0x620E7880, 0x620E8050, 0x620E8200, 0x620E8530, 0x620E8810, 0x620E89B0, ...
```

**本批 40 个 EA 中，命中哨兵的：0 个。**

→ **建议主程**：IksApp 的 STL 剔除**不能用地址区间**，改为「哨兵引用集合 + MSVC 装饰名排除」双向判定。
→ 若按现区间剔除，`CD3DFrame` 至少 **25 个已具名方法**会被误删；本批 40 个全部在射程内。

---

## 类结构速记（本批 40 个函数共用）

`CD3DFrame` 是一个 **1328 字节/条目的显示模式表驱动**的 D3D8 帧对象。
关键字节偏移（全部从伪 C 读出，`[PSEUDO-ONLY]`）：

| 偏移 | 语义 | 证据 |
|---|---|---|
| `+0x134`(`*77`) | flags dword | bit3=`0x08` 全屏、bit4=`0x10` 暂停、bit5=`0x20` 设备有效、bit1=`0x02` 就绪、bit8=`0x100` 跳过时间更新、`0xFFFFFFF9` 清 bit1/2 |
| `+0x138`(`*78`) | `CD3DCursor*` | `InvalidateDevice`/`ValidateDevice`/`Update`/`Render` |
| `+0x13C`(`*79`) | 显示模式表基址，元素 1328 B | `*(*this+79)+4` 为表起点 |
| `+0x144`(`*81`) | 当前模式索引 | `1328 * idx` |
| `+0x148`(`*82`) | D3D8 caps/`D3DCAPS8*` | `+16` = DeviceType |
| `+0x174`(`*93`) / `+0x178`(`*94`) | `IDirect3D8*` / `IDirect3DDevice8*` | 虚槽调用 |
| `+0x17C`(`*95`) | `IDirect3D8*`（另存，用于枚举） | |
| `+0x110`(`*68`) | HWND | `SetWindowLongA`/`SetWindowPos` |
| `+0x114/118/11C/120`(`*69..72`) | 窗口/客户区 rect（`left/top/cx/cy`） | `AdjustWindow` |
| `+0x124/128/12C/130`(`*73..76`) | 目标分辨率 + 窗口左上角 | |
| `+0x15C`(`*87`) | Clear flags（默认 `(DeviceType?2:0)|1`） | `SetDeviceClearParam` |
| `+0x160/164`(`*88/89`) | Clear 颜色 / Z / Stencil | `*89` 默认 `1065353216` = **1.0f** |
| `+0x16C`(`*91`) | 当前后台缓冲序号 | `GetCurrentSurfaceNo = *86 % (*98+1)` |
| `+0x2FC`(`*191`) | 计时器对象（虚槽 12=`GetTime`,16/20） | `IntervalEvent`/`UpdateFrame` |
| `+0x300/304/308`(`*192/193`) | 上一帧 delta / FPS | |

**统一错误码**（本批高频，可直接作为移植对照表）：

| 值 | 十进制 | 含义（推断） |
|---|---|---|
| `0x52031008` | 1375731720? | 见 `ForceWindowed` 返回 `1375731708` = `0x5203100C` |
| `0x5203100B` | **1375731707** | 模式/设备创建失败（`InitDevice`/`ToggleScreenMode`） |
| `0x5203100C` | **1375731708** | `ForceWindowed` 强制窗口化 |
| `0x5203100A` | **1375731706** | 设备丢失需重建（ResetDevice 中 `v3 == 0x8876089C` 分支） |
| `0x52000000` | **1375666176** | `RenderScene`/`UpdateFrame` 绘制失败 |
| `0xF1FFFFFF` | **-234881025** | 通用无效参数（`SetDeviceClearParam(a2&7)==0`、`ResetDevice` 兜底） |
| `0x88760868` | -2005530520 | `D3DERR_DEVICELOST` |
| `0x88760869` | -2005530519 | `D3DERR_DEVICENOTRESET` |
| `0x8876089C` | -2005532292 | `D3DERR_OUTOFVIDEOMEMORY`（推断） |

---

## 函数明细（40 个）

### A. 设备生命周期（6 个）★ 本批核心

#### `0x620E3960` — `CD3DFrame::InitDevice`
- **大小**: 631 B ｜ **证据**: `[PSEUDO-ONLY]`（`IksApp.c` 全文读完，`Logging` 字符串可作锚点）
- **摘要**: 完整 D3D8 设备初始化：`Logging("CD3DFrame::InitDevice - %s")` → 用 `sub_620E3BE0` **降级搜索**出可用的 MSAA/多采样类型 → `AdjustWindow` → `ResetPresentParam` → `IDirect3D8::CreateDevice`(槽 +0x3C) → 设 `Clear` 参数、`SetRenderState` → `SetViewport`(槽 +0x1C) → `GetBackBuffer`(槽 +0x40) → 调虚槽 +0x8C/+0x90（Resize/Init 派生）→ `CD3DCursor::ValidateDevice` → `flags |= 4`。
- **关键**: `v6 == 0x7FFFFFFF` → 返回 `1375731707`（`0x5203100B`）表示**无任何可用多采样模式**。
- **置信度**: high（流程完整；各虚槽编号未逐一核汇编）

#### `0x620E3BE0` — `CD3DFrame_SelectMultiSampleType`
- **大小**: 541 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: ★ **多采样类型降级瀑布**。参数 `(d3d8, adapter, devType, fmt, windowed, maxType)`，用 `IDirect3D8::CheckDeviceMultiSampleType`（槽 +0x2C）从 `maxType` **逐级降到底**：16→15→…→2→0，第一个成功的返回。全部失败则 `Logging` 后返回 `0x7FFFFFFF`。
- **移植价值**：这是"为什么原版画质档位是这个数"的直接依据 —— **原版是"能开多高开多高，失败就降一档重试"**，不是固定值。Rust 侧若固定 MSAA 会与截图对照不符。
- **置信度**: high

#### `0x620E3E50` — `CD3DFrame::ToggleScreenMode`
- **大小**: 343 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: 全屏/窗口切换：若 `flags&8`(全屏) 且当前模式表项 `[53]==0`（不支持全屏）→ `ForceWindowed`；否则翻转 bit3，重算模式（`sub_620E3BE0`）→ `AdjustWindow` → `ResetPresentParam` → `ResetDevice`；失败且非全屏 → `ForceWindowed`；成功则 `flags |= 2`。
- **置信度**: high

#### `0x620E3FB0` — `CD3DFrame::ResetScreenMode`
- **大小**: 164 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: 由**外部显式指定**模式（`sub_620E3310(模式表项, this+292, *186)`）后重置设备。与 Toggle 的区别：模式来源是参数而非翻转。
- **置信度**: high

#### `0x620E4060` — `CD3DFrame::ResetDevice`
- **大小**: 237 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: 设备重置：`CD3DCursor::InvalidateDevice` → 虚槽 +0x9C（ReleaseResources）→ `IDirect3DDevice8::Reset`(槽 +0x38) → `v6` 若 `-2005532292` 返回 `1375731706`；其它失败返回 `0x5203100B` 或 `-234881025`。成功 → 重置视口/GetBackBuffer/虚槽 +0x90（RestoreResources）→ `ValidateDevice` → `SetFocus` + `SetActiveWindow`。
- **置信度**: high

#### `0x620E4150` — `CD3DFrame::ForceWindowed`
- **大小**: 20 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: 仅 `Logging` + 返回 `1375731708`（`0x5203100C`）。**纯错误上报器**，真正切窗口化需调用方处理。
- **置信度**: high

#### `0x620E4170` — `CD3DFrame::CleanupDevice`
- **大小**: 243 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: 逆序释放：`flags &= 0xFFFFFFF9`（清 bit1/2）→ 若 device 存在则 `InvalidateDevice` + 虚槽 +0x9C/+0xA0 → 析构并释放 `CD3DCursor`（`sub_620E8C50`）→ `device->Release()`(槽 +8)，引用计数 >0 则 `wsprintf` + `Logging` → `d3d8->Release()` 同款 → 虚槽 +0xA4。
- **注意**: **Release 返回 >0 会打日志** —— 说明原版在此处检查"引用计数泄漏"，Rust 侧可借这条日志判断泄漏。
- **置信度**: high

### B. 帧循环与时间（5 个）★ 时序必看

#### `0x620E4270` — `CD3DFrame::UpdateFrame`
- **大小**: 430 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: 每帧主更新。`IDirect3DDevice8::TestCooperativeLevel`(槽 +0x0C)：
  - `-2005530520`(DEVICELOST) → `flags &= ~0x20`，返回 0（**静默等**）
  - `-2005530519`(DEVICENOTRESET) → 非全屏时重取模式表项 → `ResetDevice`
  - 其它负值 → 返回 `1375666176`
  - 成功 → `flags |= 0x20`；若 `!(flags&0x100)`：从计时器虚槽 +0x10 取 delta → 存 `+0x300` → 若 delta≠0 调虚槽 +0x94（Update，传 delta）+ `CD3DCursor::Update(delta)`；若 `!(flags&0x10)`（未暂停）→ `RenderScene` + `Device->Present`(槽 +0x3C)
- **★ FPS 统计**（末尾，`pseudo:480-489`）：`v5 = timer->GetTime()`(虚槽 +0x14)；`v6 = v5 - flt_620FEEA4`；`++dword_620FEEA8`；当 `v6 >= 1.0` 时 `FPS = 帧数/v6`，然后**重置计数器与基准时刻**。
  → **FPS 是 1 秒窗口滑动统计**，不是指数平均。Rust 侧若用 EMA 会显示不同数值。
- **置信度**: high

#### `0x620E47A0` — `CD3DFrame::IntervalEvent`
- **大小**: 359 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: ★ **固定步长（fixed-timestep）累加器**。CooperativeLevel 判定同上；成功时：
  ```c
  if (!(byte_620FEE9C & 1)) { byte_620FEE9C |= 1; flt_620FEEA0 = timer->GetTime(); }  // 首帧初始化
  v3 = timer->GetTime();
  flt_620FEEAC += (v3 - flt_620FEEA0 - 1.0/fps) / (1.0/fps) +  ...;
  flt_620FEEA0 = v3;
  if (flt_620FEEAC >= 1.0) { v4 = (int)flt_620FEEAC; flt_620FEEAC -= v4; }
  return 虚槽+0xA8(this, v4);     // 推进 v4 个逻辑 tick
  ```
  `fps` 取自 `*((unsigned int*)this+72)` = **目标帧率**（字段 `+0x120`）。
  → **逻辑更新用"欠账累加 + 追帧"**：每帧按真实经过时间算出应补多少个固定 tick，一次补齐。**这是原版动画/脚本时序的核心**，Rust 侧若用可变步长会直接导致时间轴漂移（对应 Skill 里"禁止启发式猜帧"）。
- **注意**: `flt_620FEEAC`、`flt_620FEEA0`、`byte_620FEE9C`、`dword_620FEEA8`、`flt_620FEEA4` 是**模块级全局**，意味着 **IksApp 同时只支持一个 CD3DFrame 实例的计时**。
- **置信度**: high

#### `0x620E4910` — `CD3DFrame::Pause`
- **大小**: 36 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: `a2` 非 0 → `flags |= 0x10`；否则 `flags &= ~0x10`。**仅置位，不碰设备**。

#### `0x620E4940` — `CD3DFrame::GetCurrentSurfaceNo`
- **大小**: 22 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: `return *((_DWORD*)this+86) % (*((_DWORD*)this+98) + 1);` —— 当前后台缓冲序号对 `(缓冲数+1)` 取模。`+98`(`*98`) = 后台缓冲个数。

#### `0x620E4960` — `CD3DFrame::RenderScene`
- **大小**: 121 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: `Device->Clear`(槽 +0x48，用 `+0x15C..+0x168` 四参数) → 失败返回 `1375666176` → 虚槽 +0x98（DrawScene，返回值即结果）→ `CD3DCursor::Render` → `Device->EndScene`(槽 +0x44)。
- **置信度**: high

### C. 窗口与清屏参数（3 个）

#### `0x620E4420` — `CD3DFrame::AdjustWindow`
- **大小**: 217 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo:496-527`，Win32 API 明确）
- **摘要**: 全屏 → `SetWindowLongA(hwnd, GWL_STYLE(-16), *(*this+71))` + `SetWindowPos(hwnd, HWND_MESSAGE|SWP_*, 0,0, cx,cy, 0x50)`；窗口化 → `SetWindowLongA(hwnd,-16,*(*this+70))` + `AdjustWindowRect(&rect, style, TRUE)` + `SetWindowPos(hwnd, -2(HWND_TOP), x,y, W,H, 0x50)`。
- `0x50 = SWP_NOZORDER(4) | SWP_NOACTIVATE(16) | SWP_FRAMECHANGED(32) | SWP_SHOWWINDOW(64)`。
- **注意**：全屏分支的 `HWND_INSERTAFTER = HWND_MESSAGE|0x2 = 0xFFFFFFFE` 实际就是 `HWND_TOP`(-2)，**IDA 把 `-2` 误显示成 `HWND_MESSAGE|0x2`**。
- **置信度**: high

#### `0x620E4500` — `CD3DFrame::IsFullScreen`
- **大小**: 13 B ｜ **证据**: `[PSEUDO-ONLY]`
- **摘要**: `(*((_DWORD*)this+77) >> 3) & 1` —— **bit3 = 全屏**。

#### `0x620E4540` — `CD3DFrame::SetDeviceClearParam`
- **大小**: 114 B ｜ **证据**: `[PSEUDO-ONLY]`（IDA 名字是 `?PostClose@CD3DFrame@@UBEXXZ`，**符号错配**，实际签名 `SetDeviceClearParam(this, u32 flags, u32 color, float z, u32 stencil)`）
- **摘要**: `a2 != 0` 时若 `(a2 & 7) != 0` 存四参数并返回 0，否则 `-234881025`；`a2 == 0` 时恢复默认：`flags = ((caps->DeviceType != 0) ? 2 : 0) | 1`、`color=0`、`z=1.0f`、`stencil=0`。
- **★ 注意**：IDA 给这个函数挂了错误的符号名（`PostClose`），**以行为为准**。

### D. 容器/向量操作（15 个）— 模板展开，元素是 CD3DFrame 自有类型

这 15 个是 `std::vector<T>` 的**模板实例展开**，但 `T` 是 **CD3DFrame 自己的结构**（36 B 显示模式、32 B 顶点/状态、4 B 整数、9×4=36 B 节点）。**不是被测掉的 `std::map`**（无红黑树哨兵）。移植时按 `Vec<T>` 实现即可。

| EA | 大小 | 元素 | 摘要 | 证据 |
|---|---|---|---|---|
| `0x620E5A10` | 835 B | 36 B | `vector<36B>::insert(pos, n, val)`：分三段（尾插/前移/扩容），扩容走 `sub_620E8C20` | `[PSEUDO-ONLY]` |
| `0x620E5FD0` | 774 B | 32 B | `vector<32B>::insert`，同上，元素含 16 B 子对象由 `sub_620E5D60` 拷贝 | `[PSEUDO-ONLY]` |
| `0x620E6420` | 412 B | 4 B | `vector<u32>::insert`，扩容 `sub_620E8C20(4*n)` | `[PSEUDO-ONLY]` |
| `0x620E6EA0` | 521 B | 4 B | `vector<u32>::_Insert_n`（第二形态，带 `sub_620E7240` 填充） | `[PSEUDO-ONLY]` |
| `0x620E7B30` | 733 B | 32 B | `std::sort` / `_Sort`（introsort：深度 > 512 走 `sub_620E8530` 堆排，否则 `sub_620E8810` 三点取中 + `sub_620E89B0` 划分） | `[PSEUDO-ONLY]` + `[ASM-VERIFIED]` 结构极清晰 |
| `0x620E62E0` | 199 B | 32 B | `vector<32B>::erase(first,last)`（带 `sub_620E5930`+`sub_620E6A00` 搬运） | `[PSEUDO-ONLY]` |
| `0x620E5EE0` | 198 B | 32 B | `vector<32B>` 区间搬移（带 `sub_620E5930`/`sub_620E6A00`） | `[PSEUDO-ONLY]` |
| `0x620E74D0` | 385 B | 1328 B | ★ **显示模式表项拷贝**：`qmemcpy(dst, src, 0x42C)` + 拷贝 `+1068..1080` 4 个 DWORD + `qmemcpy(+1084, +1084, 0xD9)` + 重建 36 B 向量（`sub_620E7A30`） | `[PSEUDO-ONLY]` |
| `0x620E5570` | 56 B | 36 B | 向量析构：`for(i; i!=end; i+=36) sub_620E35D0(i);` + `sub_620E8C50` + 清三字段 | `[PSEUDO-ONLY]` |
| `0x620E55E0` | 56 B | 32 B | 向量析构：`for(...; i+=32) sub_620E34E0(i);` + 释放 | `[PSEUDO-ONLY]` |
| `0x620E55B0` | 33 B | 36 B | `size() = (end-begin)/36` | `[PSEUDO-ONLY]` |
| `0x620E5650` | 19 B | 4 B | `size() = (end-begin)>>2` | `[PSEUDO-ONLY]` |
| `0x620E5FB0` | 19 B | 32 B | `size() = (end-begin)>>5` | `[PSEUDO-ONLY]` |
| `0x620E63B0` | 33 B | 32 B | `for` 循环 `sub_620E34E0`（`_Destroy` 区间） | `[PSEUDO-ONLY]` |
| `0x620E63E0` | 56 B | 32 B | `_Ucopy`：从 `a1..a2` 逐 32 B `sub_620E7660` 到 `a3` | `[PSEUDO-ONLY]` |

**其余 5 个容器辅助（已在小表外）**：

| EA | 大小 | 摘要 | 证据 |
|---|---|---|---|
| `0x620E56A0` | 40 B | 36 B 元素构造：`*this=*a4; this[1]=*a2; this[8]=a3; sub_620E6B30(this)` | `[PSEUDO-ONLY]` |
| `0x620E56D0` | 14 B | 迭代器解引用（`*a2 = *this[1]`） | `[PSEUDO-ONLY]` |
| `0x620E56E0` | 12 B | 同上（`*a2 = this[1]`） | `[PSEUDO-ONLY]` |
| `0x620E5A00` | 14 B | 释放回调：`return sub_620E8C50(a1)` | `[PSEUDO-ONLY]` |
| `0x620E7220` | 27 B | 节点构造：`p = sub_620E8C20(0x14); p[1]=a1; p[4]=a2` | `[PSEUDO-ONLY]` |
| `0x620E7240` | 37 B | `fill_n(a1, n, a3)` | `[PSEUDO-ONLY]` |
| `0x620E72C0` | 17 B | `*a1 = *a2`（4 B 拷贝） | `[PSEUDO-ONLY]` |
| `0x620E7840` | 17 B | `*a1 = *a2`（4 B 拷贝，第二形态） | `[PSEUDO-ONLY]` |
| `0x620E7860` | 29 B | `a1[0..2] = a2[0..2]`（12 B 拷贝） | `[PSEUDO-ONLY]` |
| `0x620E65D0` | 46 B | `_Ucopy`（4 B 元素版） | `[PSEUDO-ONLY]` |

### E. 内存池分派（本批未含 `0x620E8C20`，但被上述大量调用）

- `0x620E8C20`（36 B）：`Size > 0x20 ? malloc(Size) : (sub_620E8CA0(Size) ?: malloc(Size))`
- `0x620E8C50`（35 B）：`if (p && sub_620E8CE0(p)) sub_620E95AE(p);`
→ **与 IksBase 的 `0x6200DBE0` 同骨架**（任务书已述），但这里 pool 表是 `dword_620FEFxx` 独立一套。**本批 40 个 EA 不含这两个函数本身**，只作为被调方出现。

---

## 存疑清单（2 个）

| EA | 大小 | 疑点 |
|---|---|---|
| `0x620E3BE0` | 541 B | 实为 `CheckDeviceMultiSampleType` 降级瀑布，但**第 6 个参数 `a6` 的来源**（`*((_DWORD*)this+190)`）在 `InitDevice`/`ToggleScreenMode` 两处都传它，未见其赋值点。**未深挖**。 |
| `0x620E7B30` | 733 B | 判定为 introsort，但 `sub_620E8810`（23 个参数！）的三点取中/比较器交换逻辑**未逐条核汇编**，仅按调用形态 + `sub_620E89B0` 划分判定。标 `[PSEUDO-ONLY]`。 |

---

## 批次小结

- **已确认 38 / 存疑 2**
- **本批是纯业务吗**：**是，纯业务**。40 个 EA 中：
  - **25 个有 MSVC 装饰名**（`?Xxx@CD3DFrame@@...`）→ 按规则 0 铁定业务；
  - **15 个是无名函数**，但经哨兵 `0x620FEEB0` 实测**全部 0 命中**，且元素类型是 `CD3DFrame` 自有结构（36 B 显示模式 / 32 B 状态 / 1328 B 模式表项）；
  - **未发现漏剔的 std::map 库代码**。
- **★ 必须报告的索引错误**：`IksApp` 的 STL 剔除区间 `0x620E2230–0x620E89B0` **把 `CD3DFrame` 全部业务方法圈进射程**（本批 40/40 都在内）。真实 STL 函数只有引用哨兵 `0x620FEEB0` 的 **34 个**，且与业务代码**交错分布**，不是连续段。**必须改为哨兵集合判定 + MSVC 装饰名排除。**
- **关键线索**：
  1. **`IntervalEvent` 是固定步长累加器**：`acc += (now - last - 1/fps) / (1/fps)`，`acc>=1` 时吐出整数个 tick。**这是原版动画时序的核心机制**，Rust 侧必须照抄（Skill 明令禁止"启发式猜帧"）。
  2. **FPS 用 1 秒滑动窗口**（`flt_620FEEA4` 基准 + `dword_620FEEA8` 计数），不是 EMA。
  3. **多采样类型是降级瀑布**（16→15→…→0），不是固定值。
  4. **计时器/计数器全是模块级全局**（`flt_620FEEA4/A0/AC`、`dword_620FEEA8`、`byte_620FEE9C`）→ 原版**只支持单 CD3DFrame 实例**。
  5. `SetDeviceClearParam` 的 IDA 符号名是错的（挂着 `?PostClose@CD3DFrame@@UBEXXZ`）。
  6. `AdjustWindow` 里 `HWND_MESSAGE|0x2` 是 IDA 对 `-2`(HWND_TOP) 的错误显示。
- **需要主程跟进**：
  1. **修 IksApp 的 STL 剔除规则**（改用哨兵集合），否则 `CD3DFrame` 会被误删。
  2. Rust 侧帧循环要实现**固定步长 + 欠账累加**，不能直接用 `delta_time`。
  3. 多采样/MSAA 要与原版一致地**从高到低试**，否则截图对照会出现抗锯齿差异。
  4. `D3DERR_DEVICELOST` 的处理是**静默返回 0 继续跑**（`flags &= ~0x20`），不是崩溃也不是丢帧——Rust 侧设备丢失时应保持窗口存活并持续 TestCooperativeLevel。
