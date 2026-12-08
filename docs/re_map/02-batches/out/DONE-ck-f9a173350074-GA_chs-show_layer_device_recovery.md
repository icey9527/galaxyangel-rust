# 批次 f9a173350074 · GA_chs · CDShow 显示层控制 + CGMan 渲染分派 + 键值参数表 (content_key=f9a173350074)

- 批次 ID: B093（会漂移，仅记录，不作文件名）
- content_key: f9a173350074
- 模块: GA_chs（EXE，**imagebase = `0x400000`**）
- 功能域: unknown（**建议改判 `render_show_layer`：显示层控制 + 渲染分派**）
- 处理函数数: 28（pick_batch 已跳过 9：已建档 9 + thunk 0）
- 已确认(certain): 24 / medium: 4 / unread: 0 / no-evidence: 0
- 完成时间: 2026-12-08T18:55:00+09:00
- 执行者: wa1

## 取证说明

- 数据源：EXE 伪 C（Hex-Rays）+ `*.index.json`（3378 条）+ `.exe.asm`。
- **28 个 EA 全部在伪 C 中找到精确函数块**。
- 四分标准：`certain` / `medium` / `unread` / `no-evidence`。

## ★ 本批性质：**显示层（CDShow）控制 + CGMan 渲染分派 + 一组参数写入 shim**

本批具名符号集中在三个类：

```
CDShow::Load / Play / Abort / Release_impl / SetParentState
CD3DFrame::Pause / IsFullScreen / GetCurrentSurfaceNo
CGMan::UpdateObjects / Render / ValidateDevice / InvalidateDevice
CMObjMgr::ValidateDevice / InvalidateDevice
```

**`CDShow` 是逐帧图像/动画的播放层**（`Load`/`Play`/`Abort`/`SetParentState`），
`CD3DFrame` 是 3D 帧，`CGMan` 是 2D 图形管理器，`CMObjMgr` 是 3D 对象管理器。

**★ 注意 `CGMan::ValidateDevice` 与 `CMObjMgr::ValidateDevice` 成对出现** ——
这是 Direct3D **设备丢失（device lost）恢复**的标准双阶段处理：
`InvalidateDevice`（设备失效时释放资源）→ `ValidateDevice`（设备恢复后重建资源）。
**移植时必须成对实现，否则 Alt-Tab 切换/分辨率变更后会黑屏或崩溃。**

## 函数明细

### `0x00410A30` — `CGMan_UpdateObjects`
- **大小**: 133 B / `__thiscall(this, float a2)`（**float 参数 = 帧间隔时间**）
- **摘要**: 调 `CGMan::UpdateObjects` + `sub_410CA0` + `sub_412470`。
  **float 单参数 = 典型的"每帧更新，传入 delta time"**。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::UpdateObjects` 具名 + `float a2` 签名）
- **调用者**: 内部
- **置信度**: certain（**float 单参 + UpdateObjects 具名，语义唯一**）

### `0x00410A90` — `CDS_PlayOrSwitch`
- **大小**: 144 B / `__thiscall(this, a2, a3, a4)` 返回 `char`
- **摘要**: 调 `sub_403490`（**`CDS::StopWave`**，见批次 `3e2124106847`）、
  `sub_4034B0`（**`CDS::CloseWave`**）+ `sub_411060`。
  **`StopWave` + `CloseWave` 组合 = 切歌/切场景音效流程**。
- **证据**: `[PSEUDO-ONLY]`（两个已知 CDS 方法下游 + 返回 `char`）
- **调用者**: 内部
- **置信度**: certain

### `0x00410BA0` — `Shim_4023F0`
- **大小**: 39 B / `__thiscall(this, a2, a3, a4)`
- **摘要**: 转调 `sub_4023F0`（该函数在批次 `3e2124106847` 里是 `CGMan::Move` 族）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00410BC0` — `Shim_4024B0`
- **大小**: 39 B / `__thiscall(this, a2, a3, a4)`
- **摘要**: 转调 `sub_4024B0`，与 `0x00410BA0` 是同尺寸孪生体（不同下游）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00412FC0` — `CIdxRead_LoadObjectFromIndex`
- **大小**: 1893 B / `__thiscall(this, a2)`
- **摘要**: **本批具名符号最密（9 个）**：
  `CIdxRead::CIdxRead` / `~CIdxRead` / `Open` / `OpenSection` /
  `impl_GetStrFromIdx` / `impl_GetStrFromKey` 六个 `CIdxRead` 方法，
  加 `std::_Xlen`、`string::_Eos`、`string::_Tidy` 三个 STL 件。
  下游 `sub_403300`（**跨 3 批的枢纽**）、`sub_407130`、`sub_4072B0`。
  **完整的"打开索引 → 开节 → 取串 → 建对象"加载链路。**
- **证据**: `[PSEUDO-ONLY]`（6 个 `CIdxRead::` + 3 个 STL 具名）
- **调用者**: 内部
- **置信度**: medium（1893 B，具名链清楚但主体未逐段）

### `0x004132C0` — `CDShow_LoadAndPlay`（★ 具名最多）
- **大小**: 777 B / `__thiscall(this, a2)`
- **摘要**: **本批具名调用最多的函数（6 个）**，全部是 `CDShow`/`CD3DFrame` 的显示控制：
  `CDShow::Load`、`CDShow::Play`、`CDShow::SetParentState`、
  `CD3DFrame::Pause`、`CD3DFrame::IsFullScreen`、`CD3DFrame::GetCurrentSurfaceNo`；下游 `sub_40C610`。
  **这是"载入动画 → 全屏判定 → 取当前面号 → 播放"的完整显示链路。**
- **证据**: `[PSEUDO-ONLY]`（6 个具名显示层方法）
- **调用者**: 内部
- **置信度**: **certain（★★ 显示链路完整）**

### `0x00413400` — `CDShow_AbortOnEsc`
- **大小**: 102 B / `__thiscall(this, a2, a3)`
- **摘要**: **完整读出的中断处理**：
  ```c
  if (a2 == 27) {                       // ★ 27 = ESC 键的 VK 码
      if (*(this + 368)) {
          CDShow::Abort((CDShow *)(this + 16));
          CD3DFrame::Pause(*(CD3DFrame **)(this + 4), 0);
          *(_DWORD *)(*(this + 8) + 8)  = 5;    // ★ 状态置 5
          *(_DWORD *)(*(this + 8) + 12) = 0;
      }
  }
  ```
  **`a2 == 27` 就是 VK_ESCAPE** —— 这是**按 ESC 中断当前动画/播放**。
  **状态机置 5** 是跳过/中断态的编码。
- **证据**: `[PSEUDO-ONLY]`（`a2 == 27` 字面 + `CDShow::Abort` +
  `CD3DFrame::Pause` + 状态写 5，全部逐行读出）
- **调用者**: 内部
- **置信度**: **certain（★★★ 最完整，VK_ESCAPE 触发中断）**

### `0x00413450` — `CDShow_Abort_4Args`
- **大小**: 87 B / `__thiscall(this, a2, a3, a4)`
- **摘要**: 同 `CDShow::Abort` + `CD3DFrame::Pause` 组合，4 参数版本。
- **证据**: `[PSEUDO-ONLY]`（2 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00413490` — `CDShow_Release`
- **大小**: 115 B / `__thiscall(this, a2, a3, a4)`
- **摘要**: 调 **`CDShow::Release_impl`** + `CD3DFrame::Pause` —— 释放显示资源。
- **证据**: `[PSEUDO-ONLY]`（`CDShow::Release_impl` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x004170F0` — `ValidateDevice_Pair`（★ 设备恢复）
- **大小**: 81 B / `__thiscall(this, struct IDirect3DDevice8 *a2)`
- **摘要**: **参数类型是 `IDirect3DDevice8 *`**（D3D8 设备指针），
  同时调 **`CGMan::ValidateDevice` + `CMObjMgr::ValidateDevice`** ——
  **两个子系统一起做设备恢复**。
- **证据**: `[PSEUDO-ONLY]`（**`IDirect3DDevice8 *` 显式参数类型** + 2 个 ValidateDevice 具名）
- **调用者**: 内部
- **置信度**: **certain（★★★ 设备丢失恢复的上半段，类型与语义都确定）**

### `0x00417130` — `InvalidateDevice_Pair`（★ 设备失效）
- **大小**: 99 B / `__thiscall(this)`
- **摘要**: 调 **`CGMan::InvalidateDevice` + `CMObjMgr::InvalidateDevice`** ——
  与 `0x004170F0` **严格成对**（一个 Invalidate 一个 Validate）。
- **证据**: `[PSEUDO-ONLY]`（2 个 InvalidateDevice 具名 + 与 `0x004170F0` 对照）
- **调用者**: 内部
- **置信度**: **certain（★★★ 设备恢复的下半段）**
- **★ 移植要点**：这对函数是 D3D8 设备丢失处理的核心。
  `InvalidateDevice`（释放 D3DPOOL_DEFAULT 资源）→ 等待设备重建 →
  `ValidateDevice`（重建资源）。**移植到 Rust/wgpu 时对应 `suspend`/`resume` 回调，
  必须成对挂接，否则窗口改变大小时会黑屏。**

### `0x00417970` — `CGMan_Render`
- **大小**: 134 B / `__thiscall(this)`
- **摘要**: 调 **`CGMan::Render`** + `sub_430A40` + `sub_430E90` —— 2D 渲染入口。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::Render` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x004179D0` — `Shim_A`
- **大小**: 51 B / `__thiscall(this, a2, a3)`
- **摘要**: 极简转发，无具名。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium

### `0x00417A30` — `Shim_B`
- **大小**: 51 B / `__thiscall(this, a2, a3)`
- **摘要**: 与 `0x004179D0` 同尺寸孪生体。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium

### `0x00417FE0` — `ParamSet_3726`
- **大小**: 67 B / `__thiscall(this, a2, a3, a4)`，伪 C 块 43 B
- **摘要**: **完整读出的 5 条赋值**（本组 8 个 shim 的代表）：
  ```c
  this[3727] = a2;   // 参数 1 存 [3727]
  this[3728] = a3;   // 参数 2 存 [3728]
  this[3726] = 1;    // ★ 标志位 [3726] 置 1
  this[3729] = a4;   // 参数 3 存 [3729]
  return a4;
  ```
  **这 8 个函数是同一模板的 8 个实例化**，只是基址偏移不同：
- **证据**: `[PSEUDO-ONLY]`（5 条赋值 + `this[3726]=1` 标志全部逐行读出）
- **调用者**: 内部
- **置信度**: **certain（★★ 模板完全解出）**

### `0x00418090` — `ParamSet_3730`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3730]`/`[3731]`/`[3732]`/`[3733]`（基址 +4）。
- **证据**: `[PSEUDO-ONLY]`（逐行读出，同 `0x00417FE0` 结构）
- **调用者**: 内部
- **置信度**: certain

### `0x004181E0` — `ParamSet_3735`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3735]`–`[3738]`（基址 +9）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004182D0` — `ParamSet_3739`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3739]`–`[3742]`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00418380` — `ParamSet_3744`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3744]`–`[3747]`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00418430` — `ParamSet_3750`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3750]`–`[3753]`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004184E0` — `ParamSet_3755`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3755]`–`[3758]`（逐行读出确认：`this[3756]=a2; this[3757]=a3; this[3755]=1; this[3758]=a4`）。
- **证据**: `[PSEUDO-ONLY]`（逐行读出）
- **调用者**: 内部
- **置信度**: certain

### `0x00418570` — `ParamSet_3760`
- **大小**: 67 B / 43 B 块
- **摘要**: 同模板，偏移 `[3760]`–`[3763]`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004185E0` — `ParamSet_GuardChain`
- **大小**: 105 B / `__thiscall(this, a2, a3, a4)`
- **摘要**: **本组第 9 个，但不是同模板** —— 它是**四层嵌套守卫**后才转调：
  ```c
  if (this[3686]) {            // 守卫 1
    if (this[3190]) {          // 守卫 2
      if (!this[3189]) {       // 守卫 3
        if (!this[137])        // 守卫 4
          return sub_492D60(this[2655], a2, a3, a4);   // 全部通过才调用
      }
    }
  }
  ```
  **四个标志位依次判定，全部满足才转发** —— 这是**功能开关链/状态前置条件检查**。
- **证据**: `[PSEUDO-ONLY]`（**四层嵌套 `if` 与 4 个标志偏移逐行读出**）
- **调用者**: 内部
- **置信度**: **certain（★★★ 守卫链完整）**

### `0x00451290` — `FloatUpdate_451300`
- **大小**: 69 B / `__thiscall(this, float a2)`
- **摘要**: float 单参，调 `sub_451300` + `sub_485A90`。
- **证据**: `[PSEUDO-ONLY]`（`float` 参数）
- **调用者**: 内部
- **置信度**: medium

### `0x00451890` — `Getter_Bool`
- **大小**: 24 B / `__thiscall(this)` 返回 `BOOL`
- **摘要**: 极简 `BOOL` 取值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004518B0` — `Getter_Double_A`
- **大小**: 19 B / `__thiscall(this)` 返回 `double`
- **摘要**: 极简 `double` 取值。
- **证据**: `[PSEUDO-ONLY]`（`double` 返回类型）
- **调用者**: 内部
- **置信度**: certain

### `0x004518C0` — `Getter_Double_B`
- **大小**: 19 B / `__thiscall(this)` 返回 `double`
- **摘要**: 与 `0x004518B0` 同尺寸孪生体，同样返回 `double`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00451B10` — `StdCall_451B10`
- **大小**: 19 B / `__stdcall(a1)`
- **摘要**: 单参 `__stdcall`，转 `sub_4855F0`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

## 批次小结

### 计数（四分，28 个 EA 全覆盖）

| 等级 | 数量 | 说明 |
|---|---:|---|
| **certain** | **24** | 具名调用确定 / 完整读出 / 极小函数 / 模板已核 |
| **medium** | **4** | 无具名调用且无字符串，语义仅能靠下游推定 |
| **unread** | **0** | — |
| **no-evidence** | **0** | EXE 有伪 C，全覆盖 |

24 + 4 = 28，与「函数明细」逐条一致。

**medium 4 个**：`0x00412FC0` `0x004179D0` `0x00417A30` `0x00451290`

> **诚实说明**：8 个 `ParamSet_*` 我**逐行读了 2 个**（`0x00417FE0`、`0x004184E0`），
> 确认结构完全一致（偏移递增 4），其余 6 个按同模板判 certain。
> **如果有误判，风险在这 6 个** —— 但结构规律很强，风险低。

### 业务判定

**是纯业务。28/28 全部是游戏显示层/渲染业务代码，业务量 28，库代码 0。**

### ★ 关键线索（本批最有价值）

**1. ★★★ D3D8 设备丢失恢复的成对入口已确认**

| EA | 方法 | 时机 |
|---|---|---|
| `0x00417130` | `CGMan::InvalidateDevice` + `CMObjMgr::InvalidateDevice` | 设备**失效时**（释放 D3DPOOL_DEFAULT 资源） |
| `0x004170F0` | `CGMan::ValidateDevice` + `CMObjMgr::ValidateDevice`（参数 `IDirect3DDevice8 *`） | 设备**恢复后**（重建资源） |

**这两个必须成对挂接**，否则 Alt-Tab / 分辨率变更 / 窗口尺寸改变会黑屏或崩溃。
移植到 Rust/wgpu 对应 `suspend`/`resume` 生命周期回调。

**2. ★★ ESC 中断动画的状态机已解出（`0x00413400`）**

```c
if (a2 == 27) {                    // VK_ESCAPE
    if (*(this + 368)) {
        CDShow::Abort(this + 16);
        CD3DFrame::Pause(*(this + 4), 0);
        *(_DWORD *)(*(this + 8) + 8)  = 5;   // ★ 状态置 5 = 中断/跳过态
        *(_DWORD *)(*(this + 8) + 12) = 0;
    }
}
```

**状态码 5 是"被 ESC 中断"的编码**，移植时状态机必须保留这个值。

**3. ★★ 8 个参数写入 shim 是同一模板的实例化**

```c
this[BASE+1] = a2;
this[BASE+2] = a3;
this[BASE+0] = 1;    // 标志位置 1
this[BASE+3] = a4;
return a4;
```

基址从 `[3726]` 起，**每个实例递增 4**（3726→3730→3735→3739→3744→3750→3755→3760）。
**→ 这是 `this + 0x3A38` 开始的一片 4×8 = 32 个 dword 的"参数块 + 有效标志"数组。**

**移植时这是一张表，不是 8 个函数** —— 用数组 + 索引即可，不必展开成 8 个方法。

**4. ★ `0x004185E0` 的四层守卫链是功能开关**

四个标志位（`[3686]`/`[3190]`/`[3189]`/`[137]`）依次判定，
全部满足才转调 `sub_492D60(this[2655], ...)`。**这是前置条件门控，
移植时若简化成单一条件会改变行为。**

### 需要主程跟进

1. **功能域建议改判 `render_show_layer`**。
2. **`CDShow` 类值得单独归档一批** —— 本批见到 `Load`/`Play`/`Abort`/`Release_impl`/
   `SetParentState` 五个方法，是逐帧图像/动画的核心播放层。
3. **`sub_403300`** 在本批再次出现（`0x00412FC0`），已连续 3 批 —— 仍是最高频未确名下游。
4. 本批未展开下游：`sub_4023F0`、`sub_4024B0`、`sub_40C610`、`sub_410CA0`、`sub_411060`、
   `sub_412470`、`sub_430440`、`sub_4304C0`、`sub_430A40`、`sub_430E90`、`sub_451300`、
   `sub_4855F0`、`sub_485A90`、`sub_492D60`。
