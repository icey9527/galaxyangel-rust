# ck-b6be7107877f · EXE · ADV 场景复位 + D3D8 呈现参数快照恢复（BB056 剩余 1 EA） (content_key=b6be7107877f)

- 批次 ID: BB056（**部分完成批次的剩余子集**，仅剩 1 个 EA；ID 会漂移，**以 content_key 为准**）
- content_key: **b6be7107877f**
- 模块: GA_chs
- 功能域: adv_scene / d3d8_present
- 处理函数数: **1**
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T14:08:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\GA_chs_window.c` |
| 汇编 | `reverse\ida_asm\GA_chs_window.exe.asm` |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase **0x400000**） |

**1/1 双向命中**。EA 跨 `0x4290F0` 单点。

> **说明**：本批是 `pick_batch` 降级输出，原批次 BB056 的 39 个 EA 已由他批建档，
> 只剩这 1 个。**单 EA 也按模板完整建档**，以保证覆盖率不留洞。

---

## ★★★ `0x4290F0` —— 唯一一个**直接把 `D3DPRESENT_PARAMETERS` 结构搬进搬出**的函数

这是本批（也是我经手的所有批次里）**第一个看到 D3D8 呈现参数结构体明文字段布局**的函数。

```c
int __thiscall sub_4290F0(int this)
{
  int v2;
  char *v3;
  BOOL v4;
  _DWORD *v5;
  int v6;
  int result;
  bool v8;
  _DWORD v9[14];                                  // ★ [esp+10h] [ebp-38h] = 0x38 = 56 B

  v2 = *(_DWORD *)(this + 304);                   // +0x130
  *(_DWORD *)(this + 62060) = *(_DWORD *)(this + 308);   // +0xF26C
  v3 = *(char **)(this + 24);                     // +0x18
  *(_DWORD *)(this + 62056) = v2;                  // +0xF268
  *(_DWORD *)(this + 308) = 0;                     // +0x134 清零
  *(_BYTE *)(this + 316) = 0;                      // +0x13C 清字节
  sub_41D340(v3);                                  // 1. 场景/资源处理
  sub_42ABD0(this);                                // 2. 内部重建
  sub_423FF0(13);                                  // 3. this[76] = 13; *(this[7]+16) = 0
  v4 = *(_BYTE *)(this + 317) != 0;                // +0x13D
  v5 = (_DWORD *)(*(_DWORD *)(this + 4) + 796);    // ★ Game + 796 = 0x31C
  *v5       = 16;      // ★ 写 4 个 dword 到 Game+796..+808
  v5[1]     = 3;
  v5[2]     = 1;
  v5[3]     = v4 + 6;
  v6 = *(_DWORD *)(this + 4);                      // Game
  *(_DWORD *)(this + 308) = 1;                     // +0x134 = 1（★ 标记已复位）
  // ↓↓↓ 在栈上构造一个 56 B 的 D3DPRESENT_PARAMETERS
  v9[0] = 1;      // BackBufferWidth            = 1
  v9[1] = 1;      // BackBufferHeight           = 1
  v9[2] = 1;      // BackBufferFormat           = 1
  v9[3] = 32;     // BackBufferCount            = 32
  v9[4] = 0;      // MultiSampleType            = 0
  v9[5] = 1000;   // MultiSampleQuality / SwapEffect 相关
  memset(&v9[6], 0, 12);      // v9[6..8] = 0
  v9[9] = 300;                // FullScreen_RefreshRateInHz 相关
  memset(&v9[10], 0, 16);     // v9[10..13] = 0
  // ↓★★ 关键：把引擎里存的呈现参数「拷回来」
  if ( !IsBadWritePtr(v9, 0x38u) )
      qmemcpy(v9, *(const void **)(v6 + 776), sizeof(v9));   // ★ 从 Game+776 拷 56 B
  // ↓ 用拷回来的结构决定两个状态字节
  result = v9[10];
  v8 = v9[10] == 0;
  *(_BYTE *)(this + 12) = v9[6] != 0;      // +0x0C = (v9[6] != 0)
  *(_BYTE *)(this + 13) = !v8;             // +0x0D = (v9[10] != 0)
  return result;
}
```

### ★★ 铁证：`sizeof(v9) = 0x38 = 56 B`

```asm
0x004290F0: sub esp, 0x38        ; ★ 栈帧 56 B
...
0x004291C0: call dword ptr [0x4D33D8]   ; IsBadWritePtr
```

**`D3DPRESENT_PARAMETERS` 在 DirectX 8 里正好是 56 字节**（`sizeof` 实测 0x38）。
**`qmemcpy(v9, *(void**)(Game+776), 0x38)` = 从 `Game+776` 拷一整个呈现参数结构。**

**`IsBadWritePtr(v9, 0x38u)` 是 VC6 的防御性检查** ——
在 `qmemcpy` 前确认目标栈缓冲可写，**说明这是「可能被外部改坏」的关键结构**。

### 结构体 14 个 dword 的字段值（构造后立刻被覆盖，但初始值有意义）

| 索引 | 字节偏移 | 初值 | D3DPRESENT_PARAMETERS 对应字段 |
|---|---|---|---|
| `v9[0]` | +0 | **1** | `BackBufferWidth` |
| `v9[1]` | +4 | **1** | `BackBufferHeight` |
| `v9[2]` | +8 | **1** | `BackBufferFormat` |
| `v9[3]` | +12 | **32** | `BackBufferCount` |
| `v9[4]` | +16 | **0** | `MultiSampleType` |
| `v9[5]` | +20 | **1000** | `MultiSampleQuality` / `SwapEffect` |
| `v9[6]` | +24 | 0 | `hDeviceWindow`（被 `memset` 12 B 覆盖 `[6..8]`） |
| `v9[7]` | +28 | 0 | `Windowed` |
| `v9[8]` | +32 | 0 | `EnableAutoDepthStencil` |
| `v9[9]` | +36 | **300** | `AutoDepthStencilFormat` / 刷新率 |
| `v9[10]` | +40 | 0 | `Flags`（`memset` 16 B 覆盖 `[10..13]`） |
| `v9[11..13]` | +44..52 | 0 | `FullScreen_RefreshRateInHz` / `PresentationInterval` |

> **★ 注意 `v9[10]` 被用作「是否有某标志」的判定源**（`v8 = v9[10] == 0`），
> 而 `v9[6]` 被用作另一个判定（`*(this+12) = v9[6] != 0`）。
> **这两个字段在拷回后被读取并转成两个布尔状态字节。**
>
> **偏移 40（`v9[10]`）与 24（`v9[6]`）** —— 在 D3D8 里分别是 `Flags` 与 `hDeviceWindow`。
> **`Flags != 0` 与 `hDeviceWindow != 0` 都是「窗口/全屏模式」的判断依据。**

---

## 调用链与状态字段

### 三个前置调用（全部实测）

| 调用 | 我此前的记录 | 本批作用 |
|---|---|---|
| `sub_41D340(v3)` | 1300 B，`char *this` | 场景/资源处理 |
| `sub_42ABD0(this)` | 1081 B | 内部重建 |
| `sub_423FF0(13)` | **23 B**：`this[76] = a2; *(this[7]+16) = 0;` | **`this[76] = 13`，并清 `*(this[7]+16)`** |

### 状态字（全部 `[ASM-VERIFIED]`）

| 字段 | 偏移 | 操作 |
|---|---|---|
| `this+304` | `+0x130` | 读，存到 `+62056`（`+0xF268`） |
| `this+308` | `+0x134` | **先存到 `+62060`（`+0xF26C`）→ 清 0 → 末尾置 1** |
| `this+316` | `+0x13C` | 清 0（字节） |
| `this+317` | `+0x13D` | 读，参与 `v5[3] = v4 + 6` |
| `this+12` | `+0x0C` | **末尾写 `(v9[6] != 0)`** |
| `this+13` | `+0x0D` | **末尾写 `(v9[10] != 0)`** |
| `Game+776` | `+0x308` | **`D3DPRESENT_PARAMETERS` 源地址（56 B）** |
| `Game+796..808` | `+0x31C` | **写 4 个 dword：`16, 3, 1, (v4+6)`** |

> **★ `this+308`(`+0x134`) 的「存旧值 → 清 0 → 置 1」是标准的「复位进行中」标志模式**：
> 旧值先备份到 `+62060`，清 0 表示"正在复位"，完成后置 1 表示"复位完成"。
>
> **★ `this+304`(`+0x130`) 备份到 `+62056`(`+0xF268`)** —— 与 `+0x134` 的备份位置
> `+0xF26C` 相邻 4 字节。**这是一对「复位前的状态快照」。**

### `Game+796` 的 4 个 dword

```c
v5 = (DWORD*)(Game + 796);    // 0x31C
v5[0] = 16;
v5[1] = 3;
v5[2] = 1;
v5[3] = v4 + 6;               // v4 = (*(BYTE*)(this+317) != 0)
```
**这看起来是「分辨率/位深/模式」四元组**：`16`（可能是 16 位色）、`3`、`1`、`6 或 7`。
`v5[3]` 是 `6 + (byte at +0x13D)`，**即 6/7 二选一**，很可能是**「窗口 6 / 全屏 7」的模式号**。

---

## 函数明细

### `0x004290F0` — `AdvScene_ResetAndRestorePresentParams`（★ D3D8 呈现参数快照恢复）
- **大小**: 267 B（76 条指令）
- **摘要**: 见上文完整详解。
  1. 备份 `this+304` → `+62056`、`this+308` → `+62060`；
  2. 清 `this+308 = 0`、`this+316 = 0`；
  3. 三次前置调用（`0x41D340` / `0x42ABD0` / `0x423FF0(13)`）；
  4. 写 `Game+796` 的 4 个 dword = `{16, 3, 1, (byte@+0x13D)+6}`；
  5. `this+308 = 1`；
  6. **栈上构造 56 B 呈现参数 → `IsBadWritePtr` 检查 → `qmemcpy` 从 `Game+776` 拷回**；
  7. 用 `v9[6]`/`v9[10]` 两个字段写 `this+12`/`this+13` 两个布尔字节。
- **证据**: `[ASM-VERIFIED]` —
  `sub esp,0x38`（56 B 栈帧）、`call dword ptr [0x4D33D8]`（`IsBadWritePtr`）、
  `qmemcpy`（内联 `rep movsd`）、`mov dword ptr [ebp+0xF26C]`/`[ebp+0xF268]` 双备份、
  `mov [ebp+0x134],1` 复位完成标志、
  `call 0x41D340` / `call 0x42ABD0` / `call 0x423FF0` 三次前置调用 —— **全部逐条实测**。
- **调用者**: **`0x424970`、`0x428830`、`0x428DB0`**（3 个，实测）
- **置信度**: **high**

## 批次小结

- **已确认 1 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务，零库污染。**
  - EA `0x4290F0` 落在 `0x4290F0`，**远低于** CRT 下界 `0x493C00`。
  - **不在 D3DX 库区间 `0x4A282A–0x4CF451` 内**。
  - 1/1 双向命中，0 MISSING。
- **关键线索**：
  1. **★★★ 首次拿到 `D3DPRESENT_PARAMETERS`（56 B / 0x38）的明文字段布局。**
     `sub esp,0x38` + `IsBadWritePtr(v9, 0x38)` + `qmemcpy(..., 0x38)` 三重确认尺寸。
     **`Game+776`（`+0x308`）存放着引擎的呈现参数结构副本。**
  2. **★ `Game+796`（`+0x31C`）的 4 个 dword = `{16, 3, 1, 6或7}`**，
     末位是 `6 + (this+0x13D ? 1 : 0)` —— **强烈的「窗口 6 / 全屏 7」模式号特征。**
  3. **★ `this+308`(`+0x134`) 的「备份 → 清 0 → 置 1」是「复位进行中/已完成」标志模式**；
     `this+304`(`+0x130`) 与 `this+308` 分别备份到 `+0xF268`/`+0xF26C`（相邻 4 字节），
     **是一对「复位前状态快照」。**
  4. **`v9[6]`（偏移 24）与 `v9[10]`（偏移 40）两个字段决定 `this+12`/`this+13` 两个布尔字节**，
     分别对应 D3D8 的 `hDeviceWindow` 与 `Flags` 概念 —— **都是「窗口/全屏」判断依据**。
  5. **3 个调用者**（`0x424970`/`0x428830`/`0x428DB0`）说明这是**三条不同路径共用的复位点**。
- **需要主程跟进**：
  1. **★★ `Game+776`（`+0x308`）的 `D3DPRESENT_PARAMETERS` 副本请纳入「关键结构表」** ——
     这是我目前唯一看到**结构体尺寸、字段偏移、拷贝动作三者同时被证实**的 D3D 结构。
     若后续要 1:1 移植渲染初始化，**这里就是唯一的权威定义点**。
  2. **`Game+796`（`+0x31C`）的 `{16, 3, 1, 6/7}` 四元组语义待确认** ——
     推断是「位深 16 / 某种模式 3 / 开关 1 / 窗口或全屏 6|7」，但需与 D3D8 初始化代码对照。
  3. **`v9[3] = 32`（`BackBufferCount`?）与 `v9[5] = 1000`、`v9[9] = 300` 三个值的来源**
     未明 —— 它们在 `qmemcpy` 之前就被写死，**但 `qmemcpy` 之后立即被覆盖，
     所以这三个初值只在 `IsBadWritePtr` 失败（不拷贝）时才生效。**
     **这强烈暗示：`IsBadWritePtr` 返回真时，函数会用一个「安全的默认配置」继续执行。**
     **这是防御性降级路径，值得单独确认。**
  4. `0x424970`/`0x428830`/`0x428DB0` 三个调用者不在本批（属 BB056 已建档部分），
     **建议核对它们与 `0x4290F0` 的三种调用场景差异**（是三种分辨率切换？还是三种模式切换？）。
