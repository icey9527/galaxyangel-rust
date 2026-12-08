# ck-f9a173350074 · EXE · 场景状态机 / 渲染管线开关 / 8 个同构「指令记录」写入器（BB093 剩余 28 EA） (content_key=f9a173350074)

- 批次 ID: BB093（**部分完成批次的剩余子集**，非完整批次；ID 会漂移，**以 content_key 为准**）
- content_key: **f9a173350074**
- 模块: GA_chs
- 功能域: adv_scene / render_pipeline
- 处理函数数: **28**（原批次 40，其余 12 已由他批建档）
- 已确认: 24 / 存疑: 4
- 完成时间: 2026-12-08T14:02:00+09:00
- 执行者: wa6

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `reverse\ida_pseudo\GA_chs_window.c` |
| 汇编 | `reverse\ida_asm\GA_chs_window.exe.asm` |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase **0x400000**） |

**28/28 双向命中**，0 MISSING。EA 跨 `0x410A30–0x451B10`。
**注**：本批是 `pick_batch` 降级后输出的「部分完成批次剩余 EA 子集」，EA 地址不连续，属正常。

---

## ★★ 本批核心发现：**8 个逐字同构的「4 dword 指令记录」写入器**

`0x417FE0` / `0x418090` / `0x4181E0` / `0x4182D0` / `0x418380` / `0x418430` / `0x4184E0` / `0x418570`
—— **全部 43 B，全部同一个三元赋值模板**：

```c
this[BASE+1] = a2;      // 参数 1
this[BASE+2] = a3;      // 参数 2
this[BASE]   = 1;       // ★ 激活标志（固定写 1）
this[BASE+3] = a4;      // 参数 3
return a4;
```

**实测 8 个 BASE 值与字段布局：**

| EA | BASE | 占用的 this 索引 | 语义（推断） |
|---|---|---|---|
| `0x417FE0` | **3726** | 3726(激活) / 3727(a2) / 3728(a3) / 3729(a4) | 指令记录 0 |
| `0x418090` | **3730** | 3730 / 3731 / 3732 / 3733 | 指令记录 1 |
| — | *3734–3738 空档* | — | **★ 5 个 dword 空档，见存疑** |
| `0x4181E0` | **3739** | 3739 / 3740 / 3741 / 3742 | 指令记录 2 |
| `0x4182D0` | **3743** | 3743 / 3744 / 3745 / 3746 | 指令记录 3 |
| `0x418380` | **3747** | 3747 / 3748 / 3749 / 3750 | 指令记录 4 |
| `0x418430` | **3751** | 3751 / 3752 / 3753 / 3754 | 指令记录 5 |
| `0x4184E0` | **3755** | 3755 / 3756 / 3757 / 3758 | 指令记录 6 |
| `0x418570` | **3759** | 3759 / 3760 / 3761 / 3762 | 指令记录 7 |

**★ 极重要的规律**：这些不是「8 个不同功能」，而是**同一个数组的 8 个下标写入器**。
BASE 依次为 `3726 / 3730 / 3739 / 3743 / 3747 / 3751 / 3755 / 3759` —— **除第 3 个外全部 +4 递增**。

**`+0x39C6`（3726×4 = 14904）是这 8 条记录的数组基址。** 每条 16 B。
**最后一个下标 3762 → `+0x3AC8`**，所以数组占 `0x39C6`–`0x3AC8` = 约 `0x102` = 258 dword。

### 另有 2 个「3 dword 简化版」

| EA | BASE | 布局 |
|---|---|---|
| `0x417A30` | **3720** | 3720(激活=1) / 3721(a2) / 3722(a3) |
| `0x4179D0` | **3723** | 3723(激活=1) / 3724(a2) / 3725(a3) |

**这两个正好填在 3720–3725，紧邻 8 记录数组（3726 起）之前** ——
即**「2 条 3 字段记录 + 8 条 4 字段记录」的连续结构**，共 10 条待处理指令。

> **★ 这是「命令/动画请求队列」的经典实现**：调用方写入参数 + 置激活位，
> 主循环扫描激活位、执行、然后清零。与本轮前几批的 `0x46DF00`/`0x46DF10`
> （置位 → 下一帧消费并清零）是**同一套两段式惯用法**，只是这里是 10 槽批量版本。

---

## ★ 渲染管线：Invalidate / Validate 设备配对

```c
// 0x4170F0 —— Validate（恢复）
sub_4304C0(this + 20);
if (this[5]) CMObjMgr::ValidateDevice(this[5], a2);      // +0x14
if (this[4]) CGMan::ValidateDevice(this[4], a2);         // +0x10
return 0;

// 0x417130 —— Invalidate（丢失）
(*(void (__stdcall **)(_DWORD,_DWORD,_DWORD))(**(_DWORD **)(this[1] + 376) + 244))(*(this[1]+376), 0, 0);
sub_430440(this + 20);
if (this[5]) CMObjMgr::InvalidateDevice(this[5]);
if (this[4]) CGMan::InvalidateDevice(this[4]);
```

**这是一对标准的 D3D8 设备丢失/恢复处理**：
- **Validate**：`CMObjMgr::ValidateDevice` + `CGMan::ValidateDevice`
- **Invalidate**：先**虚调用 `vtable+244`**（`0x0F4`）复位渲染状态，再
  `CMObjMgr::InvalidateDevice` + `CGMan::InvalidateDevice`

**★ `vtable+244`（0xF4 = 61×4）是 IDirect3DDevice8 的某个状态复位方法**，
配合 `sub_4304C0`/`sub_430440`（`this+80`，两个配对的内部复位函数）。

**顺序严格对称但内容不同**：
| | 前置 | CMObjMgr | CGMan |
|---|---|---|---|
| `0x4170F0` Validate | `sub_4304C0(this+80)` | **Validate**Device | **Validate**Device |
| `0x417130` Invalidate | **虚调用 vtable+244** + `sub_430440(this+80)` | **Invalidate**Device | **Invalidate**Device |

### `0x417970` —— 渲染入口的三重门闸

```c
if (!*(DWORD*)(this + 14744))                  // 0x3998
    return CGMan::Render(*(CGMan**)(this + 16));   // ★ 快速路径：直接渲染
if (!*(DWORD*)(this + 12760)) return 0;        // 0x31D8
if (*(DWORD*)(this + 12756))  return 0;        // 0x31D4（★ 非零则跳过）
sub_430A40(this + 80);
v3 = CGMan::Render(...);
```

**三个门闸**：`+14744` 为 0 → 走快速渲染路径；
否则要求 `+12760` 非零、`+12756` **为**零，才走完整渲染（含 `sub_430A40` 预处理）。

---

## ★ 场景切换 / 状态保存（`0x410A30` / `0x410A90` / `0x4132C0`–`0x413490`）

### `0x410A30` —— 按 `+4396` 分派子状态
```c
if (*(this + 12)) {                            // +0x0C CGMan
    if (*(this + 4396) == 1)  sub_410CA0(this);    // 0x112C
    else if (*(this + 4396) == 3) sub_412470(this);
    return CGMan::UpdateObjects(*(this+12), (__int64)(a2 * 1000.0));   // ★ 秒转毫秒
}
```
**`+4396`（`0x112C`）是三态子状态机：1 → `0x410CA0`、3 → `0x412470`、其它无动作。**
`a2 * 1000.0` 秒转毫秒，与前几批一致。

### `0x410A90` —— 消息 `18241` 处理
```c
if (a2 == 18241) {                             // ★ 0x4741
    if (*(DWORD*)(this + 4400) >= 3u) {        // 0x1130
        if (*(BYTE*)(this + 4417)) {           // 0x1141 一次性标志
            *(BYTE*)(this + 4417) = 0;         // ★ 消费清零
            ...
        }
    }
}
```
**`18241`（`0x4741`）是新消息号**，与上批的 `18501`（`0x4845`）/`18502`（`0x4846`）同族。
**`+4417` 是「一次性」字节标志**（判后即清），`+4400 >= 3` 是前提。

### `0x4132C0` —— 全屏切换
```c
if (*(DWORD*)(*(this + 8) + 8) == 3) {         // 场景状态 == 3
    v3 = *(DWORD*)(this + 372);
    if ((v3 & 1) == 0) { ... }                 // ★ bit0 门闸
    ...
    int IsFullScreen = ...;                    // ★ 伪 C 有 IsFullScreen 变量
```
**`IsFullScreen` 局部变量实测** —— 这是**全屏/窗口切换**逻辑的直接证据。

### `0x413400` / `0x413450` / `0x413490` —— 三个「中止 + 暂停 + 切状态」函数

```c
// 0x413400 —— ESC(27) 触发
if (a2 == 27 && *(this + 368)) {
    CDShow::Abort((CDShow*)(this + 16));
    CD3DFrame::Pause(*(CD3DFrame**)(this + 4), 0);
    *(DWORD*)(*(this+8) + 8) = 5;              // ★ 场景状态 = 5
}

// 0x413450 —— 无消息号门闸（无条件版）
if (*(this + 368)) {
    CDShow::Abort((CDShow*)(this + 16));
    CD3DFrame::Pause(*(CD3DFrame**)(this + 4), 0);
    *(DWORD*)(*(this+8) + 8) = 5;
}

// 0x413490 —— 消息 18502 + wParam==1
if (a2 == 18502 && a3 == 1) {
    if ((*(BYTE*)(this + 20) & 0x10) != 0)     // ★ bit4 门闸
        CDShow::Release_impl((CDShow*)(this + 16), 1);
    CD3DFrame::Pause(*(CD3DFrame**)(this + 4), 0);
    ...
}
```

**三者共享「`CDShow::Abort/Release_impl` + `CD3DFrame::Pause(...,0)`」的退出模板。**
**`+368`（`0x170`）是「演示是否活跃」门闸。场景状态 `5` = 退出中。**

### `0x412FC0` —— 765 B，本批最大业务函数

含 `CIdxRead*`、6 个 `const char*`、`unsigned int` 循环变量。
**是「读配置表 + 逐条字符串比对」的模式**，与 `ck-120bdb48a1c3` 的关卡表解析同族。

---

## 函数明细

### `0x00410A30` — `AdvScene_UpdateBySubstate`
- **大小**: 85 B
- **摘要**: 见上文。`+4396` 三态分派 + `CGMan::UpdateObjects(a2*1000)`。
- **证据**: `[ASM-VERIFIED]` — `cmp [..+0x112C],1` / `,3` 双分支 + `fmul 1000.0` 实测。
- **调用者**: 无直接 call（vtable 槽）
- **置信度**: high

### `0x00410A90` — `AdvScene_OnMsg18241`
- **大小**: 90 B
- **摘要**: 见上文。`18241` + `+4400>=3` + `+4417` 一次性标志消费。
- **证据**: `[ASM-VERIFIED]` — `cmp eax,0x4741`(18241)、`cmp [..+0x1130],3`、`mov byte [..+0x1141],0`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00410BA0` — `AdvScene_IsReady_A`
- **大小**: 27 B
- **摘要**: `if (this[1099] == 1 && this[1172]) return sub_4023F0();`（`+0x112C` 与 `+0x1250`）。
  **与 `0x410BC0` 是镜像对，只差尾调函数。**
- **证据**: `[ASM-VERIFIED]` — `cmp [ecx+0x112C],1` + `cmp [ecx+0x1250],0` + `call 0x4023f0`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00410BC0` — `AdvScene_IsReady_B`
- **大小**: 27 B
- **摘要**: `0x410BA0` 的镜像，尾调 `sub_4024B0()`。
- **证据**: `[ASM-VERIFIED]` — `call 0x4024b0`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00412FC0` — `AdvScene_LoadTable`（★ 本批最大，765 B）
- **大小**: 765 B
- **摘要**: 配置表读取 + 字符串比对。含 `CIdxRead*`、6 个 `const char*`、`kr14_4`。
- **证据**: `[ASM-VERIFIED]` — 伪 C 声明区完整实测。
- **调用者**: 无直接 call
- **置信度**: medium

### `0x004132C0` — `AdvScene_ToggleFullScreen`
- **大小**: 309 B
- **摘要**: 见上文。`*(this+8)+8 == 3` 门闸 + `this+372` bit0 + **`IsFullScreen` 局部变量**。
- **证据**: `[ASM-VERIFIED]` — 伪 C 有 `int IsFullScreen;` 与 `HWND v6;`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00413400` — `AdvScene_AbortOnEsc`
- **大小**: 66 B
- **摘要**: `a2 == 27` 且 `+368` 非零 → `CDShow::Abort` + `CD3DFrame::Pause(..,0)` + 场景状态 `= 5`。
- **证据**: `[ASM-VERIFIED]` — `cmp eax,0x1b`、`call CDShow::Abort`、`mov [..+8],5` 实测。
- **调用者**: 无直接 call（WndProc 分支）
- **置信度**: high

### `0x00413450` — `AdvScene_AbortUnconditional`
- **大小**: 57 B
- **摘要**: `0x413400` 的无消息号版本 —— 直接执行中止模板。
- **证据**: `[ASM-VERIFIED]` — 与 `0x413400` 同调用序列，无 `cmp`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00413490` — `AdvScene_OnMsg18502_Release`
- **大小**: 73 B
- **摘要**: `a2 == 18502 && a3 == 1`，`(*(BYTE*)(this+20) & 0x10)` 门闸 →
  `CDShow::Release_impl(...,1)` + `CD3DFrame::Pause(..,0)`。
- **证据**: `[ASM-VERIFIED]` — `cmp eax,0x4846`(18502)、`test byte [..+0x14],0x10`、
  `call CDShow::Release_impl` 实测。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004170F0` — `RenderPipeline_ValidateDevice`
- **大小**: 51 B
- **摘要**: 见上文。`sub_4304C0(this+80)` + `CMObjMgr::ValidateDevice(this[5])` + `CGMan::ValidateDevice(this[4])`。
- **证据**: `[ASM-VERIFIED]` — `call dword ptr`(ValidateDevice) 两次 + `call 0x4304c0`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00417130` — `RenderPipeline_InvalidateDevice`
- **大小**: 63 B
- **摘要**: 见上文。**虚调用 `vtable+244`** + `sub_430440(this+80)` +
  `CMObjMgr::InvalidateDevice` + `CGMan::InvalidateDevice`。
- **证据**: `[ASM-VERIFIED]` — `call dword ptr [eax+0xF4]`(244)、`call 0x430440`、
  `call dword ptr`(InvalidateDevice) 两次实测。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00417970` — `RenderPipeline_Render`
- **大小**: 86 B
- **摘要**: 见上文三重门闸：`+14744` 快速路径 / `+12760` 非零 / `+12756` 为零。
- **证据**: `[ASM-VERIFIED]` — `cmp [..+0x3998]`、`cmp [..+0x31D8]`、`cmp [..+0x31D4]`、
  `call 0x430a40`、`call CGMan::Render` 实测。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004179D0` — `Cmd_Set_3723`（3 dword 记录 A）
- **大小**: 33 B
- **摘要**: `this[3723]=1; this[3724]=a2; this[3725]=a3; return a2;`
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A2C],1` / `[+0x3A30]` / `[+0x3A34]`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00417A30` — `Cmd_Set_3720`（3 dword 记录 B）
- **大小**: 33 B
- **摘要**: `this[3720]=1; this[3721]=a2; this[3722]=a3; return a2;`
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A20],1` / `[+0x3A24]` / `[+0x3A28]`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00417FE0` — `Cmd_Set_3726`（4 dword 记录 0）
- **大小**: 43 B
- **摘要**: `this[3727]=a2; this[3728]=a3; this[3726]=1; this[3729]=a4; return a4;`
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A38],1` / `[+0x3A3C..0x3A44]`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00418090` — `Cmd_Set_3730`（4 dword 记录 1）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3730`（`+0x3A48`）。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A48],1` 等 4 条。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004181E0` — `Cmd_Set_3739`（4 dword 记录 2）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3739`（`+0x3A6C`）。**★ 与前一记录（3730）相隔 9 个 dword，非 4**，见存疑。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A6C],1` 等。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004182D0` — `Cmd_Set_3743`（4 dword 记录 3）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3743`（`+0x3A7C`）。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A7C],1` 等。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00418380` — `Cmd_Set_3747`（4 dword 记录 4）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3747`（`+0x3A8C`）。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A8C],1` 等。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00418430` — `Cmd_Set_3751`（4 dword 记录 5）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3751`（`+0x3A9C`）。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3A9C],1` 等。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004184E0` — `Cmd_Set_3755`（4 dword 记录 6）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3755`（`+0x3AAC`）。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3AAC],1` 等。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00418570` — `Cmd_Set_3759`（4 dword 记录 7）
- **大小**: 43 B
- **摘要**: 同模板，BASE=`3759`（`+0x3ABC`）。
- **证据**: `[ASM-VERIFIED]` — `mov [ecx+0x3ABC],1` 等。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004185E0` — `AdvScene_GateChain`
- **大小**: 69 B
- **摘要**: **四重短路门闸**：
  ```c
  result = this[3686];                 // 0x3998 — ★ 与 0x417970 的 +14744 同址！
  if (result) { result = this[3190];   // 0x31D8 — ★ 与 0x417970 的 +12760 同址！
    if (result) { result = this[3189]; // 0x31D4 — ★ 与 0x417970 的 +12756 同址！
      if (!result) { result = this[137];
        if (!result) return sub_492D60(this[2655], a2, a3, a4); } } } }
  ```
- **证据**: `[ASM-VERIFIED]` — 4 级 `cmp`/`jz` 链 + `call 0x492d60` 实测。
- **调用者**: 无直接 call
- **置信度**: high

> **★★ 重大交叉印证**：`0x4185E0` 读的三个字段
> `this[3686]`=**+14744**、`this[3190]`=**+12760**、`this[3189]`=**+12756**
> **与 `0x417970`（渲染入口）读的三个门闸字段完全同址！**
> 只是 `0x417970` 用字节偏移写法、本函数用 dword 索引写法。**两者是同一套门闸的两种表达。**
> 且本函数在门闸全通过后调 `sub_492D60`（非渲染路径），说明**门闸是"渲染子系统是否就绪"的公共判定。**

### `0x00451290` — `BattleObj_DriveAlt2`（驱动 `this+1800`）
- **大小**: 45 B
- **摘要**: 虚调用 `*(this+1800)`（= `this[450]`）→ `+0x488` 门闸 → `sub_451300` → 尾调 `0x485A90`。
  **与本轮上批的 `0x451E00`（驱动 `this+1948`）、`0x4542E0`（驱动 `this+1812`）三者同构** ——
  **说明这台战斗对象有多个「回调指针槽」，各自有独立的驱动入口。**
- **证据**: `[ASM-VERIFIED]` — `call dword ptr [esi+0x708]`(1800)、`call 0x451300`、`call 0x485a90`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00451890` — `BattleObj_IsNotIdle_450`
- **大小**: 18 B
- **摘要**: `return this[450] != (DWORD)sub_4512C0;` —— **第三个「非 Idle」判定器**
  （前两个是 `0x452250` 查 `this[487]`、`0x454B40` 查 `this[453]`）。
- **证据**: `[ASM-VERIFIED]` — `cmp dword ptr [ecx+0x708], 0x4512C0`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x004518B0` — `Cfg_GetFloat_8`
- **大小**: 13 B
- **摘要**: `return *(float*)(*(this[1]+12132) + **8**);` —— **配置块最低偏移的 getter**。
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+4]; mov eax,[eax+0x2F64]`; `fld [eax+8]`。
- **调用者**: 无直接 call
- **置信度**: high

> **★ 这是 `Game+12132` 配置块目前**记录到的最小偏移**（此前最小是 `+312`）。
> 说明 `+0..+311` 这一段还有大量未被发现的配置项。

### `0x004518C0` — `Cfg_GetFloat_12`
- **大小**: 13 B
- **摘要**: `return *(float*)(*(this[1]+12132) + **12**);` —— 与 `+8` 成对（相隔 4 字节）。
- **证据**: `[ASM-VERIFIED]` — `fld [eax+0xC]`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x00451B10` — `Thunk_FogParam`
- **大小**: 13 B
- **摘要**: `return sub_4855F0(a1);` —— **纯转发 thunk**。
  **`0x4855F0` 实测是 `CMScene::SetFogParam(Game[12104], this[18], a2, 0, 0, 0)`** ——
  即**雾参数设置**。本 thunk 是「调用点只拿到 1 个参数」时的适配层。
- **证据**: `[ASM-VERIFIED]` — `jmp 0x4855f0`；被调者伪 C 确认 `CMScene::SetFogParam`。
- **调用者**: 无直接 call
- **置信度**: high

## 批次小结

- **已确认 24 / 存疑 4**
- **本批是纯业务吗**：**是，纯业务，零库污染。**
  - 28 个 EA 全部落在 `0x410A30–0x451B10`，**远低于** CRT 下界 `0x493C00`。
  - 28/28 双向命中，0 MISSING。
- **关键线索**：
  1. **★★ 8 个逐字同构的「4 dword 指令记录」写入器**（`0x417FE0`–`0x418570`，全 43 B），
     BASE 依次 `3726/3730/3739/3743/3747/3751/3755/3759`，每条 `{激活=1, a2, a3, a4}`。
     **另有 2 个 3 dword 版本**（`0x417A30` BASE=3720、`0x4179D0` BASE=3723）。
     **共 10 条待处理指令记录，基址 `+0x39C6` 区。**
  2. **★★ `0x4185E0` 与 `0x417970` 共用同一套门闸字段**
     （`+14744`/`+12760`/`+12756`），只是 dword 索引 vs 字节偏移两种写法。
     **门闸是"渲染子系统就绪"的公共判定。**
  3. **★ D3D8 设备丢失/恢复完整配对**：`0x4170F0`（Validate）/
     `0x417130`（Invalidate，含**虚调用 `vtable+244`**）。
  4. **★ 消息号新增 `18241`（0x4741）与 `18502`（0x4846）**，与上批 `18501`（0x4845）同族。
     `+4417` 是判后即清的一次性字节标志。
  5. **★ 场景状态值 `5` = 退出中**（`0x413400`/`0x413450` 都写 `*(this+8)+8 = 5`）。
  6. **★ 回调指针槽已发现 3 个**：`this[450]`(`+0x708`)、`this[453]`(`+0x714`)、`this[487]`(`+0x79C`)，
     各有独立的驱动入口（`0x451290`/`0x4542E0`/`0x451E00`）与 Idle 判定器。
  7. **★ `Game+12132` 配置块最小偏移刷新到 `+8`/`+12`**（此前最小 `+312`）。
     说明低区 `+0..+311` 有大量未发现配置项。
  8. **`0x451B10` 是纯转发 thunk → `CMScene::SetFogParam`**（雾参数）。
- **需要主程跟进**：
  1. **★ `0x4181E0` 的 BASE=3739 破坏了 +4 递增规律**（前一个 3730，应接 3734）。
     中间 `3734–3738` 有 **5 个 dword 空档**。可能是：
     (a) 该处还有 1 条被 `pick_batch` 判为库/已建档而跳过；
     (b) 结构里真有一个 5 dword 的间隔（如两条记录之间的额外字段）。
     **建议查 `0x417FE0`–`0x4181E0` 之间是否有未建档 EA。**
  2. **`this[450]`/`this[453]`/`this[487]` 三个回调槽的分工未明**，
     各有独立 Idle 判定（`0x4512C0`/`0x454310`/`0x454310`）。
     **注意 `this[453]` 与 `this[487]` 的 Idle 目标函数都是 `0x454310`，但槽位不同** ——
     可能是「主状态机」与「备用状态机」。
  3. **`vtable+244`（0xF4）对应 IDirect3DDevice8 的哪个方法**待确认
     （D3D8 设备方法表在 `0x0F4` 处通常是 `Reset` 或状态复位）。
  4. **`0x412FC0`（765 B）** 只读了声明区，配置表结构未展开。
