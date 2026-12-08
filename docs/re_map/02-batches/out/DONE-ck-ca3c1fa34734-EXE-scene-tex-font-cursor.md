# B057 · EXE · scene 资源切换（TEX32/16 + FONT + CURSOR + BLANK）(content_key=ca3c1fa34734)

- 批次 ID: B057（会漂移，勿作稳定标识）
- content_key: ca3c1fa34734
- 模块: GA_chs.exe
- 功能域: scene（含混入的 13 个库函数）
- 处理函数数: 19
- 已确认: 6 / 存疑: 0（另 13 个判定为库/跳板，见下）
- 完成时间: 2026-12-08T11:05:00+09:00
- 执行者: wa5

> 取证说明：本节所有断言均用 `reverse/ida_asm/GA_chs.exe.asm` 逐条核对机器码，
> 并从 `D:\ga\GA_chs.exe` 的 PE 节里直接解出 IAT 名字与 `.rdata` 字符串，
> 不依赖 MCP，也不依赖 `calls[]` 摘要。字符串一律给出"指针 VA → 目标串"两级证据。

## ★ 本批不是纯业务：13/19 是库代码（漏剔，必须修规则）

| EA | 判定 | 判据 |
|---|---|---|
| `0x00494344`…`0x00494386`（12 个，各 6 B） | **库跳板（import thunk）** | 全部形如 `jmp dword ptr [0x4D32xx]`，且落在连续块 `0x493D30..0x4943E6`（该块含 XMath 的 `?TestHit@Sphere@XMath@@` 等已命名导入桩） |
| `0x004CF794`（505 B） | **库：MSVC delay-load helper（`__delayLoadHelper2`）** | `LoadLibraryA`+`GetProcAddress`+`RaiseException(0xC06D007E/0xC06D007F)`+`InterlockedExchange` 换入模块句柄+`LocalAlloc(0x40,8)` 串 `0x4EEF2C` 链表；唯一调用者 `0x4CF451 SymGetModuleBase_thunk`，实参 `&IMAGEHLP_dll_import_table` |

**规则缺口（报主程）**：`0x4CF451..0x4CF98D` 整段是 IMAGEHLP 的 delay-load 桩 + helper，
不在任务书给的任何库区间（`0x4A282A–0x4CF451` / `0x494000–0x4A1510` / `0x4A1510–0x4A27F0`）内，
因为上界 `0x4CF451` 恰好把它切在外面。
同段之后还跟着 **名字已经在、但 kind=business 的 CRT**：
`0x4CF520 _strrchr`、`0x4CF548 _longjmp`、`0x4CF5C4 __setjmp3`、`0x4CF63F _floor`、
`0x4CF710 __aullshr`、`0x4CF72F __rt_probe_read4@4`。
→ 建议把 EXE 库区间续到 `0x4CF98D`，或直接以 `0x4CF451` 起按"delay-load 桩块"整段剔除。

## 函数明细

### `0x00494344` — `CD3DFrame_PostClose`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp dword ptr [0x4D3248]` → `IksApp.dll!?PostClose@CD3DFrame@@UBEXXZ`，纯转发
- **证据**: `[ASM-VERIFIED]`：单条 `jmp dword ptr [0x4d3248]`；`0x4D3248` 从 PE 导入表解出 = IksApp.dll `?PostClose@CD3DFrame@@UBEXXZ`
- **调用者**: 无直接调用（被 `0x4D36CC+0x80` 虚表槽引用）
- **置信度**: high（**库/跳板，不移植**）

### `0x0049434A` — `CD3DFrame_Run`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3294]` → `IksApp.dll!?Run@CD3DFrame@@UAEJXZ`
- **证据**: `[ASM-VERIFIED]`：`0x4D3294` = IksApp.dll `?Run@CD3DFrame@@UAEJXZ`；占 `0x4D36CC+0x7C` 槽
- **调用者**: 无（虚表槽）
- **置信度**: high（**库/跳板**）

### `0x00494350` — `CAppFrame_Create`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D329C]` → `IksApp.dll!?Create@CAppFrame@@UAEJPAUtagAppCreateState@@@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D329C` = IksApp.dll `?Create@CAppFrame@@...`；占 `0x4D36CC+0x78` 槽
- **置信度**: high（**库/跳板**）

### `0x00494356` — `CAppFrame_OnSysKeyUp`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3298]` → `IksApp.dll!?OnSysKeyUp@CAppFrame@@MAEXHJ@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D3298` = IksApp.dll `?OnSysKeyUp@CAppFrame@@MAEXHJ@Z`；占 `0x4D36CC+0x70` 槽
- **置信度**: high（**库/跳板**）

### `0x0049435C` — `CAppFrame_OnSysKeyDown`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D324C]` → `IksApp.dll!?OnSysKeyDown@CAppFrame@@MAEXHJ@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D324C` = IksApp.dll `?OnSysKeyDown@CAppFrame@@MAEXHJ@Z`；占 `0x4D36CC+0x6C` 槽
- **置信度**: high（**库/跳板**）

### `0x00494362` — `CAppFrame_OnQueryOpen`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3290]` → `IksApp.dll!?OnQueryOpen@CAppFrame@@MAEHXZ`
- **证据**: `[ASM-VERIFIED]`：`0x4D3290` = IksApp.dll `?OnQueryOpen@CAppFrame@@MAEHXZ`；占 `0x4D36CC+0x5C` 槽
- **置信度**: high（**库/跳板**）

### `0x00494368` — `CAppFrame_OnQueryEndSession`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D328C]` → `IksApp.dll!?OnQueryEndSession@CAppFrame@@MAEHXZ`
- **证据**: `[ASM-VERIFIED]`：`0x4D328C` = IksApp.dll `?OnQueryEndSession@CAppFrame@@MAEHXZ`；占 `0x4D36CC+0x58` 槽
- **置信度**: high（**库/跳板**）

### `0x0049436E` — `CAppFrame_OnPaint`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3288]` → `IksApp.dll!?OnPaint@CAppFrame@@MAEXXZ`
- **证据**: `[ASM-VERIFIED]`：`0x4D3288` = IksApp.dll `?OnPaint@CAppFrame@@MAEXXZ`；占 `0x4D36CC+0x54` 槽
- **置信度**: high（**库/跳板**）

### `0x00494374` — `CAppFrame_OnDropFiles`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3284]` → `IksApp.dll!?OnDropFiles@CAppFrame@@MAEXI@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D3284` = IksApp.dll `?OnDropFiles@CAppFrame@@MAEXI@Z`；占 `0x4D36CC+0x24` 槽
- **置信度**: high（**库/跳板**）

### `0x0049437A` — `CAppFrame_OnDisplayChange`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3280]` → `IksApp.dll!?OnDisplayChange@CAppFrame@@MAEXKKK@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D3280` = IksApp.dll `?OnDisplayChange@CAppFrame@@MAEXKKK@Z`；占 `0x4D36CC+0x20` 槽
- **置信度**: high（**库/跳板**；注意它是 `0x4055D0` 系列的上游消息来源）

### `0x00494380` — `CAppFrame_OnCreate`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D327C]` → `IksApp.dll!?OnCreate@CAppFrame@@MAEHPAUHWND__@@PAUtagCREATESTRUCTA@@@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D327C` = IksApp.dll `?OnCreate@CAppFrame@@...`；占 `0x4D36CC+0x18` 槽
- **置信度**: high（**库/跳板**）

### `0x00494386` — `CD3DFrame_MsgProc`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp [0x4D3278]` → `IksApp.dll!?MsgProc@CD3DFrame@@EAEJPAUHWND__@@IIJ@Z`
- **证据**: `[ASM-VERIFIED]`：`0x4D3278` = IksApp.dll `?MsgProc@CD3DFrame@@EAEJPAUHWND__@@IIJ@Z`；占 **`0x4D36CC+0x00`（虚表第 0 槽）**
- **置信度**: high（**库/跳板**；顺带证实 `0x4D36CC` 是正确的虚表基址——第 0 槽就是 `MsgProc`，与任务书一致）

### `0x004055D0` — `CAppFrame派生_scene_重新载入画面资源`
- **大小**: 1253 B（`0x4055D0..0x405AB5`）
- **摘要**: 场景/画面模式切换的核心装载器：把 56 B(`rep movsd ecx=0xE`) 的显示模式块拷进 `this+0x308`，
  比对 `this+0x2E8` 与新模式决定是否重建；取全局帧单例 `dword_4EBE00`（`sub_403140(0x348)` 分配 840 B），
  写模式 → `ResetScreenMode` → 按位深选 `TEX32`/`TEX16` 段并 `OpenSection` →
  读 `FONT` 键 → `CGMan::SetFontTable(this+0x32C)` → 读 `CURSOR` 键 → `CD3DCursor` ctor + `CD3DFrame::LoadCursorA` →
  读 `BLANK` 键 → `CGMan::OpenGObj` 存 `dword_4EBCF4`。全程用 `InterlockedIncrement/Decrement(&Addend)` 给单例做引用计数。
- **证据**: `[ASM-VERIFIED]`
  - `004055F2: mov edi,[ebp+0x308]` / `004055F8: mov ecx,0xE` / `004055FD: rep movsd`（0x38 B）
  - `004056A2: call dword ptr [0x4d325c]` → PE 导入名 `IksApp.dll!?ResetScreenMode@CD3DFrame@@IAEJXZ`
  - `004056B1: mov eax,[0x4d3638]`（= `0x4E1AE8` → 串 `"TEX32"`）/ `004056BB: mov eax,[0x4d363c]`（= `0x4E1AE0` → `"TEX16"`）
  - `004056C7: call [0x4d3314]` → `IksBase.dll!?OpenSection@CIdxRead@@QBEHPBD@Z`
  - `00405759: call [0x4d30a8]` → `Iks2DGrp.dll!?SetFontTable@CGMan@@QAEHPBD@Z`；`0x4D364C` → `"FONT"`
  - `004057E6: call [0x4d302c]` → `Iks2DGrp.dll!??0CD3DCursor@@QAE@XZ`；`0x4D3648` → `"CURSOR"`
  - `00405807: call [0x4d3260]` → `IksApp.dll!?LoadCursorA@CD3DFrame@@QAEJPBD@Z`
  - `0x4D3668` → `"BLANK"`；`CGMan::OpenGObj` 结果存 `dword_4EBCF4`
- **调用者**: `0x40C790`、`0x40D290`、`0x40D600`、`0x40D690`、`0x40D710`（5 处；后三者由 `0x40D310` 汇合，明确是"显示模式/分辨率变更"处理链）
- **置信度**: high

### `0x004083B0` — `CAppFrame派生_画廊_THUMB_MOVIE_列表装配`
- **大小**: 870 B（`0x4083B0..0x408716`）
- **摘要**: 回想/画廊（CG·影片）界面的可用项目装配。`wsprintfA` 拼 key 后 `OpenSection`，
  用 `GetIntFromIdx` 循环读 id 列表；按 **`id-500`** 查 `*(dword_4EBE00+776)+80+quot*4` 的 32 位标记位
  （`div(x,32)`，`quot>=0x10` 视为恒可用）过滤；再用 `GetIntFromKey("MOVIE")` 按 **`id-1`** 查
  `*(…+776)+64+quot*4`（`quot>=4` 视为恒可用）；通过后 `sub_4067F0` 组项 + `impl_GetStrFromKey("THUMB")` 取缩略图路径 + `LoadToCMem`。
- **证据**: `[ASM-VERIFIED]`（字符串两级核对）
  - `0x4D37C8 → 0x4E228C = "MOVIE"`；`0x4D37C4 → 0x4E2294 = "THUMB"`
  - `div(IntFromIdx - 500, 32)` 后 `1 << rem & *(_DWORD *)(*(_DWORD *)(v9 + 776) + 4*quot + 80)`
  - `div(IntFromKey - 1, 32)` 后 `1 << rem & *(_DWORD *)(*(_DWORD *)(v13 + 776) + 4*quot + 64)`，`quot>=4u` 短路
  - `USER32!wsprintfA` + `IksBase!?LoadToCMem@@YAKPBDPAVCMem@@@Z`
- **调用者**: `0x4081A0`（1 处；`0x4081A0` 又被 `0x4096A0`/`0x4096F0`/`0x40AB10` 调用）
- **置信度**: high

### `0x00408CF0` — `CAppFrame派生_按编号装载背景CG`
- **大小**: 845 B
- **摘要**: 按编号取背景图：选 `TEX32`/`TEX16` 段 → 读 `"BG"` 键拼当前目录 → 用嵌套 `CIdxRead::Open` + `OpenSection("BG")`
  读 `"PATH"` → `wsprintfA("%03d", a2)` 用编号作键取文件名 → 拼全路径 → `CGMan::OpenGObj(this->[0]+0xC, path, 0)`。
- **证据**: `[ASM-VERIFIED]`：`0x4D37B4 → 0x4E1AE8 "TEX32"`、`0x4D37B8 → 0x4E1AE0 "TEX16"`、
  `0x4D37F0 → 0x4E1850 "PATH"`、`wsprintfA(..., "%03d"@0x4E19D8, a2)`、`Iks2DGrp!?OpenGObj@CGMan@@QAEPAXPBDH@Z`
- **调用者**: `0x408A20`、`0x409040`
- **置信度**: high

### `0x00409810` — `CAppFrame派生_BGM_PARTS_资源枚举`
- **大小**: 567 B
- **摘要**: 打开 `"BGM"` 段，把"当前目录 + PATH 键"拼成基路径存进本对象 `this[19..21]`（std::string 三字段），
  再以 `PARTS` 为格式串从 0 起循环 `wsprintfA` + `OpenSection` 数段数 → `this[2] = 段数`；
  最后 `sub_40B290(197, 0)` 投递一条消息（197 = 0xC5，窗口自定义消息）。
- **证据**: `[ASM-VERIFIED]`：`off_4E2234 → "BGM"`（`0x4D3804` 指向它）、
  `aParts @0x4D37FC → 0x4E223C = "PARTS"`、`aPath @0x4D37F0 → 0x4E1850 = "PATH"`、
  `while ( CIdxRead::OpenSection(v2, v16) ) { this[2]++; wsprintfA(v16, v9, this[2]); }`、
  `sub_40B290(197, 0)`
- **调用者**: `0x40AB10`（`0x40B330` 同族窗口类的方法）
- **置信度**: high

### `0x0044BDD0` — `场景_3D关键帧矩阵文本解析`
- **大小**: 2116 B（`0x44BDD0..0x44C614`）
- **摘要**: 把一段文本格式的 3D 模型关键帧数据解析进场景对象。首次调用时 `sub_403140(0x2A68)`（=10856 B）建工作区，
  置 `*v12=100`、`v12[1]=1`；随后按 `v13[1]` 分派多路解析，用 `CIdxRead::GetStrFromIdx` 取行、
  `lstrcmpA(buf,"NULL")` 判空、`GetFrameIndex`/`GetFrameWorldMatrix` 取帧索引与世界矩阵；
  数值用 `"%1d,%1d,…(×8)"`、`"%f,%f"`、`"%f,…(×16)"`（=4×4 矩阵一行）三套格式。
- **证据**: `[ASM-VERIFIED]`（字符串表直接命中）
  - `"NULL"@0x4E327C`、`"%1d,%1d,%1d,%1d,%1d,%1d,%1d,%1d"@0x4E3450`、`"%f,%f"@0x4E3470`、
    `"%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f"@0x4E3478`
  - `Iks3DGrp!?GetFrameIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@PBD@Z`
  - `Iks3DGrp!?GetFrameWorldMatrix@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@KAAVMatrix@XMath@@@Z`
  - `KERNEL32!lstrcmpA`、`KERNEL32!WaitForSingleObject`、`InterlockedIncrement`
- **调用者**: `0x44BD30`（又被 `0x447710` 调用）
- **置信度**: medium（语义方向明确；2116 B 内多路分支的每一路未逐一走完，未深挖 IF 的具体字段含义）

### `0x0040B330` — `窗口类_OnMessage`（虚表 `0x4D3810+0x68`）
- **大小**: 624 B（`0x40B330..0x40B5A0`）
- **摘要**: 窗口消息处理：先过两道过滤器 `sub_40A250`/`sub_4096F0`，再按消息号分派三条：
  **`0x4845`（18501，淡变完成）** → 若 `*(this+20)+4` 指向的对象正在显示则 `sub_409A50(0)`；
  **`0x48AB`（18603，按钮抬起）** 且 wParam==200 → 走 `sub_40B1C0` / `sub_409250` / `sub_409D30` 收尾，
  并按 `(*(v20+4) & 2)` 用 `sub_403540(dword_4EBE00+820, 0xC8)` + `sub_407860` 修正画面，
  再 `CMMTimer::SetTimerEvent(hwnd, 0x7400, 5, 0, 0x190, 1)`；
  **`0x7400`（29696）** → 按 `wParam-3` 分三路：`==0` 全显示、`==1` 全隐藏、`==2` 调 `sub_40B210(8,1,1)`，
  前后两路都是遍历 `this+20` 的 handle 数组逐项 `CGMan::Show(...,1)`。
- **证据**: `[ASM-VERIFIED]`（汇编用"减法链"实现 switch，逐条核对）
  - `0040B388: sub ebx,0x4845` / `0040B38E: je 0x40b565`
  - `0040B394: sub ebx,0x66`（0x4845+0x66=**0x48AB**）/ `0040B397: je 0x40b44c`
  - `0040B39D: sub ebx,0x2b55`（0x48AB+0x2B55=**0x7400**）/ `0040B3A3: jne 0x40b58b`
  - `0040B545: push 0x7400` / `0040B543: push 5` / `0040B541: push 0` → `0040B54F: call [0x4d32b8]`（`CMMTimer::SetTimerEvent`）
  - 虚表：从 PE 直接读 `0x4D3810+0x68 = 0x0040B330`（同表 `+0x00=0x40A900`、`+0x04=0x40AB10`）
  - `CGMan::IsShow` / `CGMan::Show`（Iks2DGrp）
- **调用者**: 无内部调用者 —— **它是虚函数（`0x4D3810+0x68` 槽），由消息泵回调**，不是死代码
- **置信度**: high

## 批次小结

- 已确认 **6 / 存疑 0**（另 13 个判定为库，已在上文单独列出）
- **本批不是纯业务**。漏剔的库代码（务必加规则）：
  - `0x00494344 0x0049434A 0x00494350 0x00494356 0x0049435C 0x00494362 0x00494368 0x0049436E 0x00494374 0x0049437A 0x00494380 0x00494386`
    —— IksApp.dll 导入跳板（block `0x493D30..0x4943E6`）
  - `0x004CF794` —— `__delayLoadHelper2`（delayimp）
  - 区间建议：`0x4CF451..0x4CF98D` 整段剔除；紧随其后的 `0x4CF520 _strrchr`、`0x4CF548 _longjmp`、
    `0x4CF5C4 __setjmp3`、`0x4CF63F _floor`、`0x4CF710 __aullshr`、`0x4CF72F __rt_probe_read4@4`
    虽有 CRT 真名但 `kind=business`，也应剔除
- 关键线索：
  1. **全局帧单例 `dword_4EBE00`** 是本批 4 个大函数的公共锚（`0x4055D0`/`0x4083B0`/`0x408CF0`/`0x409810` 全用它），
     分配尺寸 `0x348`(840 B)，构造 `sub_4039C0`，用 `InterlockedIncrement/Decrement(&Addend)` 做引用计数。
     它的 `+0x308` 是 56 B 显示模式块、`+0x32C` 是 `CGMan*`、`+0x334` 是另一子对象、`+0x340` 是 `CIdxRead*`。
  2. **`"TEX32"`/`"TEX16"` 双套资源**由位深 `+0x308[0xC] == 32` 决定，三处（`0x4055D0`/`0x408CF0`）
     重复同一分支 —— 移植时应收敛成一个 helper。
  3. `0x40B330` 的自定义消息号经汇编实锤为 **`0x4845` / `0x48AB` / `0x7400`**，
     与任务书给出的 `0x4845`（淡变完成）、`0x48AB`（按钮抬起）吻合；本函数**不含** `0x4848/0x4849/0x484A`。
  4. 虚表 `0x4D36CC` 已逐槽 dump 核对：`+0x00 MsgProc`、`+0x18 OnCreate`、`+0x20 OnDisplayChange`、
     `+0x24 OnDropFiles`、`+0x54 OnPaint`、`+0x58 OnQueryEndSession`、`+0x5C OnQueryOpen`、
     `+0x6C OnSysKeyDown`、`+0x70 OnSysKeyUp`、`+0x78 Create`、`+0x7C Run`、`+0x80 PostClose`。
     上界 `+0xA8` 有效（`0x404D20`），`+0xAC` 是 `0x447A0000 = 1000.0f` 而非函数指针 —— **证实虚表到 `+0xA8` 结束**。
- 需要主程跟进：
  1. 修 `0x4CF451..0x4CF98D` 的库区间，并把 6 个"有名 CRT"的 `kind` 从 business 改回 library；
  2. `0x4055D0` 的错误码语义（返回值来自 `*(this+0x340)+4` / `*(this+0x32C)+8` / LoadCursorA 结果）需要和
     `0x40C790/0x40D290` 一侧的成功判定对齐，才能在 Rust 侧 1:1 复现"资源缺失时返回什么"；
  3. `0x44BDD0` 的文本关键帧格式（8 个 int + 16 个 float）建议单独开一个批次深挖
     `0x44BD30/0x447710` 调用方，确认它是 `.mob`/`.mot` 还是内嵌在 `.scn` 里。
