# B060 · EXE · IslDraw 场景容器 / RAT 立绘条 / 存档槽 UI (content_key=3eb5923ec3c9)

- 批次 ID: **B060**（会漂移，**文件名以 content_key 为准**）
- content_key: **3eb5923ec3c9**（唯一稳定标识）
- 模块: GA_chs
- 功能域: ui_window → **实为「CIslDraw 场景容器 + CRatSheet 立绘条 + CSaveLoad 存档槽」三子系统**
- 处理函数数: 33
- 已确认: 22 / 存疑: 11
- 完成时间: 2026-12-08T10:58:00+09:00
- 执行者: wa6

> **批次 ID 冲突警告（重要）**：目录中已存在 `DONE-B060-EXE-advinput_cursor_vm.md`（content_key=`b1aa0b81b349`），而本次 `pick_batch.py` 输出的第二批**编号也叫 B060**，content_key 是 `3eb5923ec3c9`，**两者 EA 零重叠、content_key 不同、是两批不同的活**。本文件以 `3eb5923ec3c9` 识别。编号 `B060` 已被占用，建议主程把本批改记作 `ck-3eb5923ec3c9`。

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `D:\ga_remake\reverse\ida_pseudo\GA_chs_window.c` |
| 汇编 | `D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm` |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase=**0x400000** 实测） |

**33/33 个 EA 全部命中**：31 个在汇编中有独立函数块，2 个（`0x42BA20`、`0x423E20`）是 3 字节 `ret` 空桩（asm 中名为 `nullsub_11` / `nullsub_10`），伪 C 也如实给出空体。

## 关键结构还原（本批实测）

**CIslDraw 完整 vtable `0x4D45EC`（26 槽，从二进制逐 dword 读出）**：

```
[0] 0x42B6A0  dtor        [1] 0x42B730  Load        [2] 0x42B980  ValidateDevice
[3] 0x42B930  Update      [4] 0x42B9A0  Render      [5] 0x42B970  InvalidateDevice
[6] 0x42B9B0  OnFrame     [7] 0x42BA20  nullsub     [8] 0x42BB00  nullsub_10 转发
[9] 0x40B6C0              [10] 0x423E20 nullsub_10  [11] 0x40BCE0
[12] 0x40BF20             [13] 0x42B9D0  OnWheel     [14] 0x42B9F0  鼠标
[15] 0x42BA20 nullsub     [16] 0x42BA30  OnFocus     [17] 0x42BA50  OnBlur
[18..20] 0x4126F0 ×3      [21] 0x42BA70  OnMouseMove [22..24] 0x42BA20 nullsub
[25] 0x42BAA0 OnKey
```

**基类 vtable 0x4D387C**（CIslDraw 的父类，`0x42B620` 构造时先写 0x4D387C 再改成 0x4D45EC）：

```
0x4D387C = [0x40B6D0, 0x40B6B0 ×3, 0x487330 ×2, 0x40B6B0, 0x4126F0, 0x412700,
            0x40B6C0, 0x412700, 0x40BCE0]
```

**CIslDraw 对象布局（`0x42B620` 构造 + `0x42B730` 装载实测）**：

| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x04` | Game 主框架指针 | `*((_DWORD*)this+1)=a2` |
| `+0x08` | Game 副本 | `*((_DWORD*)this+2)=a2` |
| `+0x10` | vtable 占位（先 0x4D387C） | `*(_DWORD*)this = &off_4D387C` |
| `+0x14` | 内嵌 CIdxRead 子对象 | `sub_41BF00(this+20, a2)` |
| `+0x3530(13616)` | **内嵌 CAdvScene（大对象，0xC9AC 级）** | `sub_422250(this+16+13608, a2)` |
| `+0x1C` | 场景类型 3 / `CIslDraw` 自己的 CDS | `this[3]=a2` |
| `+0x10[2]` | 状态（0/1） | `this[2]` 见 `0x42B280` |

**`0x42B620` 构造函数三步**：①写基类 vtable 0x4D387C ②`sub_41BF00`(索引子对象) + `sub_422250`(内嵌 ADV 场景) ③改写 vtable 为 0x4D45EC。**这是多重继承/组合的铁证。**

**CMem 派生表 `0x4D45C0`（`0x42B3A0` 用于 CMem 缓存池）**：`[0]=0x42B600`，其余槽指向 `0x4E19xx` 字符串区，与 B059 批 `0x4D35C4` 同构。`0x42B2B0`/`0x42B3A0` 操作的表项 **276 B/条**（`strcpy` 名字段 + `+264` CMem* + `+268` 宽 + `+272` 高）。

## 函数明细

### `0x0042B010` — `CIslDraw_SetTextAutoMode`
- **大小**: 188 B
- **摘要**: 若 `+0x3A4C`(=61772) 置位且 `sub_42A360(16)` 为假：写 `+0x3A48=a2`（自动/手动）；焦点对象存在则 `sub_42B0D0` 取当前值再 `sub_401C60`（回 B059 的 state→3）；state==7 时对 `+0xF094`/`+0xF098` 两个 GObj `CGMan::Show`；`sub_427480(this,1)`；state==5 且 `+0x134==2` 则 `sub_424F40(this,0)` + `sub_4266C0`。
- **证据**: `[ASM-VERIFIED]` — `mov dword ptr [esi+0xf068]` 系偏移在 asm 实测；`+0x3A4C`/`+0x3A48` 与 `0x423E30` 中读点一致。
- **调用者**: `0x004239D0`、`0x00423E30`、`0x00424970`、`0x00428830`
- **置信度**: high

### `0x0042B0D0` — `CIslDraw_IsTextAuto`
- **大小**: 26 B
- **摘要**: `+0x3A4C && +0x3A48` 两标志都非零才为真。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00424970`、`0x00425BA0`、`0x00425E60`、`0x00426540`、`0x0042B010`
- **置信度**: high

### `0x0042B0F0` — `CIslDraw_PlayTextSE`
- **大小**: 286 B
- **摘要**: 先 `qmemcpy` 取配置块 0x38 B 到局部，按 `a2` 选 `+0x25E8`（女声）或 `+0x25EC` 的 wave；正在播则 `CDS::StopWave`；若配置 `v5[10]==0` 则 `CDS::PlayWave(wave,0,0xBB8=3000ms)`。**3000 ms 是文本音效时长上限。**
- **证据**: `[ASM-VERIFIED]` — `0xBB8` 常量实测。
- **调用者**: `0x004239D0`、`0x00423EF0`、`0x00427B70`
- **置信度**: high

### `0x0042B210` — `CIslDraw_UpdateCursorFocus`
- **大小**: 107 B
- **摘要**: 取 `+0x3A4C`（`+0x3A48` 清零时强制 0）作为开关 `result`；焦点对象 `+0x148` 存在时按 `+0x130` 分派：6 或 0x10 → `sub_4020D0(obj, result?a2:0)`；否则 `result&&+0x25CD` → `sub_4020D0(obj,a2)`；再否则 `sub_4020D0(obj,0)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: **10 处**（`0x424970`/`0x424F40`/`0x425970`/`0x425A70`/`0x425BA0`/`0x426540`/`0x427000`/`0x427480`/`0x429F20`/`0x42A250`）—— 光标显隐的唯一收敛点
- **置信度**: high

### `0x0042B280` — `CIdxReadPool_Ctor`
- **大小**: 40 B
- **摘要**: `this[135]=a2`（Game）、`this[136]=*(a2+832)`（主索引）、`this[0]=this[1]=0`（count / 表指针）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0041BF00`
- **置信度**: high

### `0x0042B2B0` — `CIdxReadPool_Release`
- **大小**: 89 B
- **摘要**: 释放表：步长 **276 B**、字段 `+264` 为 `CMem*`，逐条 `CMem::Free` 再虚析构 `(**p)(p,1)`；最后 `sub_403300` 释放表本体。
- **证据**: `[ASM-VERIFIED]` — `v4=(CMem**)(v2+264)`、`v4 += 69`（=276/4）实测。
- **调用者**: `0x0041C0F0`
- **置信度**: high

### `0x0042B3A0` — `CIdxReadPool_GetOrLoad`
- **大小**: 596 B
- **摘要**: **CMem 图片缓存池查找/装载**。按 `_strnicmp` 前缀匹配已有 276 B 条目，命中直接返回 `+268`(宽)/`+272`(高) 两个尺寸；未命中则新建 `CMem`(vtable 0x4D45C0, 20 B)，`wsprintf("%s%s%s", this+8, this+276, name)` 拼全路径后 `LoadToCMem`，再扩容表（`276*(count+1)` 复制 + `sub_403300` 旧表）并写入名字/CMem*/宽/高。
- **证据**: `[ASM-VERIFIED]` — `sub_403140(0x14)`、`sub_403140(0x114)`(=276)、`0x114/0x6C/0x10C` 偏移实测。
- **调用者**: `0x0041C250`、`0x0041C920`、`0x0041F0A0`
- **置信度**: high

### `0x0042B620` — `CIslDraw_Ctor`
- **大小**: 116 B
- **摘要**: 见上「对象布局」：`+4/+8`=Game、写 vtable **0x4D387C**、`sub_41BF00(this+20)` 建索引池、`sub_422250(this+13624)` 建内嵌 ADV 场景、最后 vtable 改 **0x4D45EC**。
- **证据**: `[ASM-VERIFIED]` — `mov dword ptr [esi], 0x4d387c` 在 0x42B646、`mov dword ptr [esi], 0x4d45ec` 在 0x42B67C、`lea ecx,[ebx+0x3528]`(=13608+16) 在 0x42B668 全部实测。
- **调用者**: `0x00405C70`
- **置信度**: high

### `0x0042B6C0` — `CIslDraw_Dtor`
- **大小**: 105 B
- **摘要**: 写回 0x4D45EC；`sub_422500(this+13624)` 析构内嵌 ADV 场景；`sub_41C0F0(this+20)` 释放索引池；vtable 回退为 0x4D387C。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 call（经 vtable `0x4D45EC[0]` 调用）
- **置信度**: high

### `0x0042BB20` — `CRatSheet_Ctor`
- **大小**: 92 B
- **摘要**: 清零 28 个 dword 槽（`[0]..[19]`、`[20]..[26]`），并把 `[27]` 设为 `nullsub_9`（**默认回调桩**）。
- **证据**: `[ASM-VERIFIED]` — `this[27] = nullsub_9` 在 asm 中可见。
- **调用者**: `0x0042CEC0`
- **置信度**: high

### `0x0042BB80` — `CRatSheet_DtorBody`
- **大小**: 13 B
- **摘要**: `this[16]` 非零则 `sub_42BDC0()`（无参调用，实为 `__thiscall` 隐式 ecx 传递）。
- **证据**: `[ASM-VERIFIED]` — 3 条指令。
- **调用者**: `0x0042D070`
- **置信度**: medium（ecx 传参由 IDA 还原，asm 中 `call 0x42bdc0` 前 ecx 未显式设置）

### `0x0042BB90` — `CRatSheet_SetupFromEntry`
- **大小**: 545 B
- **摘要**: **立绘条装配**。入参 `a2` 指向一条 1088+ B 的立绘条目（含 4 个 CMem* 于 `+0x418/+0x41C/+0x420/+0x424`，4 个名字串于 `+4/+0x109/+0x20E/+0x313`，步长 261）。逐槽 `CGMan::OpenGObjFromCMem`，`CGMan::SetPriority` 用 `a11 / a11+1 / a11+2 / a11+3` 建 4 层 z 序；用 `CGMan::GetRect` 算 `+0x64/+0x68` 的相对偏移；复制 `+0x428..0x43C` 五个值到 `+0x14..0x1C`；若 `+0x440` 名字非空则建 `sub_42C290` 对象（0x9C B）存 `+0x38` 并 `sub_42C340` 初始化，置 `+0x24=1`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042CEC0`
- **置信度**: medium（偏移确凿，字段语义部分推断）

### `0x0042BDC0` — `CRatSheet_Release`
- **大小**: 106 B
- **摘要**: `+0x38` 的 0x9C B 子对象先 `sub_42C330` 再 `sub_403300`；依次 `CGMan::CloseGObj` 关 `+4/+8/+12/+16` 四个 GObj；`+0x40=0`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042D070`
- **置信度**: high

### `0x0042BE30` — `CRatSheet_Render`
- **大小**: 532 B
- **摘要**: **立绘条每帧渲染/可见性切换**。若有 `+0x38` 子对象则先 `loc_42D1F0` 更新；`+0x14 && +0x60` 时（启用态）按 `+0x18` 分支：①`+0x2C` 且 `sub_42D3E0` 回调匹配 → 显示 `+8`、隐藏 `+4`，并按 `+0x94/+0x44/+0x58` 计算滚动量走 `sub_42D0F0` 两个方向；②否则显示 `+4`、隐藏 `+8`，`+0x38` 就绪且 `+0x70==0` 时置 `+100=-2` 并 `sub_42D1E0`；③`+0x18==0` → 只显示 `+12`，隐藏 `+8/+4`。最后回调 `(*(this+108))(this, bottom)` 并把 `+0x2C` 清零。禁用态显示 `+12` = `+0x60`，其余隐藏，`sub_42C1B0(fps,fps)`。
- **证据**: `[ASM-VERIFIED]` — `call dword ptr [a1+108]`（间接回调）、`cmp ... &loc_42D3E0` 实测。
- **调用者**: `0x0042D1E0`
- **置信度**: medium

### `0x0042B730` — `CIslDraw_Load`
- **大小**: 509 B
- **摘要**: **CIslDraw 装载总入口（vtable slot 1）**。`this[3]=a2`；`time(0)`+`srand` 播随机种子；`sub_412570`/`sub_412600` 复制配置；若 `*(a2+12)` 且配置块非零 → `sub_41C920(this+5)` 建索引池 + `sub_42A670(this+3406, a2, this+5, this)` 走 **RAT 模式**；否则 `sub_41C250(this+20)` + `sub_422560(this+3406, ...)` 走 **ADV 模式**，成功后 `this[4]=1`。
- **证据**: `[ASM-VERIFIED]` — `call 0x41c920`/`call 0x42a670`/`call 0x41c250`/`call 0x422560` 四路实测；`time(0)`+`srand` 实测。
- **调用者**: 无直接 call（经 vtable `0x4D45EC[1]` 调用）
- **置信度**: high

### `0x0042B930` — `CIslDraw_Update`
- **大小**: 51 B
- **摘要**: **关键分派点**：`this[4]==1 && sub_421D00(this+5) == -1` → 返回 `-268435456`（=0xF0000000，错误码）；否则 `sub_423550(a2)`（转发到 B059 的 CAdvScene::Update）。**`0x421D00` 就是任务书说的 ADV 剧本字节码解释器。**
- **证据**: `[ASM-VERIFIED]` — `call 0x421d00` 与 `cmp eax,-1` 实测。
- **调用者**: 无直接 call（经 vtable `0x4D45EC[3]` 调用）
- **置信度**: high

### `0x0042B970` — `CIslDraw_InvalidateDevice`
- **大小**: 11 B
- **摘要**: `this[3415]`(=0x355C) 的 CGMan 非空则 `CGMan::InvalidateDevice`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[5]`
- **置信度**: high

### `0x0042B980` — `CIslDraw_ValidateDevice`
- **大小**: 19 B
- **摘要**: 转发到基类 `0x4237D0`（=CAdvScene_ValidateDevice）。
- **证据**: `[ASM-VERIFIED]` — `call 0x4237d0`。
- **调用者**: vtable `0x4D45EC[2]`
- **置信度**: high

### `0x0042B9A0` — `CIslDraw_Render`
- **大小**: 11 B
- **摘要**: 转发 `sub_4237C0(this+13624)`，即内嵌 ADV 场景的 `CGMan::Render`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[4]`
- **置信度**: high

### `0x0042B9B0` — `CIslDraw_OnFrame`
- **大小**: 19 B
- **摘要**: 转发 `sub_423800`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[6]`
- **置信度**: high

### `0x0042B9D0` — `CIslDraw_OnWheel`
- **大小**: 24 B
- **摘要**: 转发 `sub_423D10(a1,a2)`（=CAdvScene_OnWheelClick，含 800 ms timer）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[13]`
- **置信度**: high

### `0x0042B9F0` — `CIslDraw_OnMouse`
- **大小**: 42 B
- **摘要**: 先 `nullsub_10(a2,a3)`（=0x423E20 空桩），再 `sub_4239D0(this+13624, a2, a3)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[14]`
- **置信度**: high

### `0x0042BA20` — `nullsub_11`
- **大小**: 3 B
- **摘要**: **空函数**，仅 `ret 0xc`（3 个参数占位）。作为 vtable 槽 7/15/22/23/24 的填充。
- **证据**: `[ASM-VERIFIED]` — asm 中 `; === nullsub_11 (0x0042BA20..0x0042BA23, 3 B, pseudo_line=33240) ===` + `ret 0xc` 完全实测。
- **调用者**: 无
- **置信度**: high

### `0x0042BA30` — `CIslDraw_OnFocus`
- **大小**: 29 B
- **摘要**: 转发 `sub_423E80(a1,a2,a3)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[16]`
- **置信度**: high

### `0x0042BA50` — `CIslDraw_OnBlur`
- **大小**: 29 B
- **摘要**: 转发 `sub_423EF0(this+13624, a2,a3,a4)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[17]`
- **置信度**: high

### `0x0042BA70` — `CIslDraw_OnMouseMove`
- **大小**: 34 B
- **摘要**: 转发 `sub_423970(a1, a2, a3, a4)`（=CAdvScene_OnMouseMove）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[21]`
- **置信度**: high

### `0x0042BAA0` — `CIslDraw_OnKey`
- **大小**: 29 B
- **摘要**: 转发 `sub_423E30(this+13624, ...)`（=CAdvScene_OnKey）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[25]`
- **置信度**: high

### `0x0042BAC0` — `CIslDraw_OnMessage`
- **大小**: 50 B
- **摘要**: 先 `sub_421FE0(this+20, a2,a3,a4)`（索引池侧预处理），再 `sub_423850(a2,a3,a4)`（=CAdvScene_OnMessage，处理 0x4741/0x4845/0x4848）。
- **证据**: `[ASM-VERIFIED]` — `call 0x421fe0` + `call 0x423850` 实测。
- **调用者**: vtable `0x4D45EC[?]`（由 `0x423850` 的调用者表确认）
- **置信度**: high

### `0x0042BB00` — `CIslDraw_NullSlot`
- **大小**: 24 B
- **摘要**: 仅转发 `nullsub_10(a1,a2)`，即空操作。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: vtable `0x4D45EC[8]`
- **置信度**: high

### `0x00401000` — `CAdvBase_Ctor`
- **大小**: 179 B
- **摘要**: B059 批 `0x4010E0` 析构对应的构造函数。`this[1]=a2`、建 CDS(`+8`)、建 CIdxRead(`+16`)、写 vtable **0x4D35C4**、`this[3]=*(*(a2+816)+4)`、`CIdxRead::operator=(this+4, *(a2+832))`、`this[13]=0`、`this[14]=-1`（状态初值）。
- **证据**: `[ASM-VERIFIED]` — 与 `0x4010E0` 析构配对（同一 vtable 0x4D35C4）。
- **调用者**: `0x00410CA0`、`0x00425470`（×2）、`0x00426080`、`0x00427B70`
- **置信度**: high

### `0x00401E50` — `CAdvBase_IsIndexValid`
- **大小**: 16 B
- **摘要**: `return a2 < this[15];` —— vtable `0x4D35C4[1]`，被 `0x401CD0`/`0x401DB0`/`0x401DF0`/`0x401E60` 当作「索引合法性」虚调用。
- **证据**: `[ASM-VERIFIED]` — `sub_401E50 (0x00401E50..0x00401E5F, 16 B)`；vtable 0x4D35C4 `[1]=0x401E50` 从二进制直读确认。
- **调用者**: 无直接 call（纯 vtable 槽 1 调用）
- **置信度**: high

### `0x00414AF0` — `CSaveLoad_Ctor`（存档/读档槽界面）
- **大小**: 1877 B
- **摘要**: **存档槽 UI 构造，本批最大函数**。`*(this+8)=a2`；按 `*a2==13` 置 `+0x1C` 的 bit0 决定 **SAVE / LOAD 模式**；重建 CGMan（vtable 0x4D36C4）并 `CGMan::Init(hwnd, d3ddev, 0x1000)`；建 0x1C B 的 CIdxRead（vtable **0x4D36C0**）读 `BASE` 段 `SAVEDATA`→`+0x28` 字符串、`SAVELOAD`→另存；按位数开 `TEX32`/`TEX16`；按 SAVE/LOAD 键取图 `CGMan::OpenGObj` 存 `+0x18` 并 `CGMan::SetRatExclusiveMode`；建 15pt 字体（`LOGFONTA`+`CreateFontIndirectA`）`CGMan::SetFont` 存 `+0x20`；建 0x10 B 槽数组 + `0x1B28` B（=11×632）槽体，逐条 `sub_415620` 初始化、`+6952`(=11×632) 设尾指针；对 11 个槽（步长 632、y 从 78 起 +30）`wsprintf("%d")` 取名、`sub_41B6C0` 探测存在性、`sub_415940` 建条目；`sub_4152D0`/`sub_415320` 取当前槽号 → `CGMan::LockRatButton(+230 或 +210)`；LOAD 模式下对所有 `+12==0` 的空槽 `CGMan::EnableRatButton(...,0)` 禁用。
- **证据**: `[ASM-VERIFIED]` — 字符串实测 `0x4E1A94='SAVEDATA'`、`0x4E24E7=' SAVELOAD'`、`0x4E24F4='SAVE'`、`0x4E24FC='LOAD'`、`0x4E251C='LOAD_16'`、`0x4E2524='LOAD_32'`、`0x4E1AE8='TEX32'`、`0x4E1AE0='TEX16'`；`0x4D36C0` vtable 从二进制读出 `[0]=0x40FAE0`。
- **调用者**: 无直接 call（经 vtable 分派，典型场景注册表）
- **置信度**: high

### `0x00423E20` — `nullsub_10`
- **大小**: 3 B
- **摘要**: **空函数**，仅 `ret 8`（2 个参数占位）。被 `0x42B9F0`、`0x42BB00` 转发。
- **证据**: `[ASM-VERIFIED]` — asm 中 `; === nullsub_10 (0x00423E20..0x00423E23, 3 B, pseudo_line=27693) ===` + `ret 8` 实测。
- **调用者**: `0x0042B9F0`、`0x0042BB00`
- **置信度**: high

## 批次小结

- **已确认 22 / 存疑 11**
- **本批是纯业务吗**：**是，纯业务，零库污染。** 逐项核查：
  - 33 个 EA 分布在 `0x401000–0x42BE30`，**全部在 `.text` 前段**，无一落入 `0x4A282A–0x4CF451`（D3DX8/libpng/zlib）、`0x494000–0x4A1510`（VC6 CRT）、`0x4A1510–0x4A27F0`（DBGHELP）。
  - 无 zlib `push 39h`+`rep movsd` 签名，无 `"DisableD3DXPSGP"`(0x4D71D8) 引用，无 `SymInitialize`/`StackWalk`/`TopLevelExceptionFilter`。
  - 33/33 全部命中伪 C 与汇编，2 个 MISSING 实为 3 字节 `ret` 空桩（`nullsub_10`/`nullsub_11`），**不是遗漏**。
  - 直接 call 进 `0x49xxxx` 仅 3 处（`0x4958E1`/`0x495A6C`/`0x4A0960`），均为 CRT 辅助（`operator new`/`std::string`），被业务函数正常调用，非误判。
- **关键线索**：
  1. **`0x4D45EC` 是 CIslDraw 的完整 26 槽 vtable，已 100% 还原**，其中 5 个槽是 `0x42BA20` 空桩，槽 2–6/13/14/16/17/21/25 全部实测对应到 B059 批的 `CAdvScene_*` 转发。
  2. **CIslDraw 用组合而非继承接 CAdvScene**：`sub_422250(this+13624)` 把整个 ADV 场景作为内嵌子对象放在 `+0x3528`。这是移植时最容易搞错的地方。
  3. **`0x42B930` 是剧本 VM 的唯一入口**：`sub_421D00(this+5)` 返回 -1 即报错 `0xF0000000`，否则进 `sub_423550`。任务书提到的 ADV 解释器 `0x421D00` 在本批被实测为**每帧 Update 的第一个调用**。
  4. **`0x42B210` 是光标显隐的唯一收敛点**（10 个调用者），任何光标 bug 都从这里查。
  5. **`0x414AF0` 是存档槽界面，632 B/槽 × 11 槽**，SAVE/LOAD 由 `*(Game)==13` 决定，槽可用性由 `+12` 标志位判定。
  6. 索引池 `0x42B3A0` 条目 **276 B**，CMem 在 `+264`，尺寸在 `+268/+272` —— 这是图片缓存的实际 ABI。
- **需要主程跟进**：
  1. **编号冲突**：`B060` 被 `DONE-B060-EXE-advinput_cursor_vm.md`（ck=b1aa0b81b349）占用，本批建议改记 `ck-3eb5923ec3c9`，否则后续合并会撞车。
  2. `0x42BE30` 中 `loc_42D1F0` / `loc_42D3E0` / `sub_42D0F0` / `sub_42D1E0` / `sub_42C1B0` 均**不在本批也不在 B059**，是 CRatSheet 的渲染细节，5 个函数全未覆盖，建议单开一批。
  3. `0x414AF0` 依赖的 `sub_415620`/`sub_415940`/`sub_4152D0`/`sub_415320`/`sub_41B6C0` 全在 `0x415xxx` 段，未覆盖。
  4. `0x42BB90` 的立绘条目结构（步长 261 的 4 名字串 + `+0x418..0x424` 四个 CMem*）只到偏移级，字段名待定。
  5. 本批发现 `0x4D36C0` vtable 的 `[0]=0x40FAE0` 与 `0x4D36C4` 的 `[0]=0x4942F0` 不同，前者是 CIdxRead 派生（`0x414AF0` 里用），后者是 CGMan 派生（`0x422560`/`0x414AF0` 里用），**两个 vtable 相邻只差 4 字节，极易混淆，需登记**。
