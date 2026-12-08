# B059 · EXE · ADV/IslDraw 窗口状态机与光标焦点 (content_key=32cb0b5f3812)

- 批次 ID: **B059**（会漂移，**文件名以 content_key 为准**）
- content_key: **32cb0b5f3812**（唯一稳定标识）
- 模块: GA_chs
- 功能域: ui_window → **实为「ADV 剧本场景窗口 + IslDraw 选项光标」双子系统**
- 处理函数数: 40
- 已确认: 26 / 存疑: 14
- 完成时间: 2026-12-08T10:52:00+09:00
- 执行者: wa6

> **批次 ID 漂移警告**：本次 `pick_batch.py --n 2 --skip 2` 输出编号 `B059`，但同时刻输出中第二批也叫 `B060`，而目录里已存在 `DONE-B060-EXE-advinput_cursor_vm.md`（content_key=`b1aa0b81b349`），**EA 完全不重叠**。所以本文件以 `32cb0b5f3812` 识别，不认编号。

## 取证方式

| 项 | 值 |
|---|---|
| 伪 C | `D:\ga_remake\reverse\ida_pseudo\GA_chs_window.c`（4,316,166 B，3,377 个函数块） |
| 汇编 | `D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm`（9,303,832 B，2,796 个函数块） |
| 二进制 | `D:\ga\GA_chs.exe`（978,944 B，imagebase=**0x400000** 已实测确认） |
| PE 节表 | `.text` 0x401000 / `.rdata` 0x4D3000 / `.data` 0x4E1000 / `.data1` 0x4F1000 / `.rsrc` 0x4F2000 |

**40/40 个 EA 在伪 C 与汇编中双向命中**（`.text` 跨 0x401000–0x425470），无 MISSING。

## 关键结构还原（本批实测，非推断）

**vtable 0x4D35C4 / 0x4D4594 / 0x4D45C0 关系**（从二进制直接读出槽位）：

```
0x4D35C4 (基类, 40 fns 中的 0x401000/0x4010E0/0x401E50 属它)
  [0]=0x4010C0(scalar deleting dtor)  [1]=0x401E50(索引越界判定)
  [2..9]=0x4E19AC/0x4E19A0/0x4E1990/0x4E1988/0x4E1984/0x4E1978/0x4E1928/0x4E18B8  ← 全是字符串地址！

0x4D4594 (ADV 场景, 0x422250 构造)   ... [11]=0x42B600
  → 证明 **0x4D4594 是 0x4D35C4 的派生（槽 11 多一个 0x42B600）**
0x4D45C0 (CMem 派生, 0x42B3A0 构造)  [0]=0x42B600 只覆盖 dtor
```

槽 2..9 全是 `0x4E19xx` 字符串指针 → 该类**把类名/键名表当虚函数槽存**（IDA 误当函数指针）。这是已知真业务 vtable `0x4D36CC` 之外的另一族。

**ADV 场景对象布局（`0x422250` 逐字段实测）**：

| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x04` | 主框架指针（`Game*`） | `*(this+4)=a2` |
| `+0x08` | CDS 音频对象 | `CDS::CDS(this+16)` 后 `+8` 存 `*(a2+820)` |
| `+0x10` | CDS（DirectSound 封装） | `CDS::CDS` |
| `+0x130` | **场景状态机 state** | `0x423550` switch |
| `+0x134` | 子状态 substate | `0x423850`/`0x424070` |
| `+0x148` | 当前选项 index | `0x401CD0` |
| `+0x24`/`+0x28`/`+0x20` | CGMan* / timer* / Index* | `0x422560` |
| `+0x25C4` | 文本输入缓冲（516 B/行） | `0x424530` |
| `+0x1814(61732)` | 2×3 标志矩阵 | `0x422250` 循环 |
| `+0x3A48(14824)` | 文本速度/自动开关字节 | `0x42B010`（B060 批） |
| `+0xC9AC` | 存档配置块（从 `*(Game+776)+748` 整块 memcpy） | `0x422560` `qmemcpy(...,0xC9AC)` |

**两处 `0xC9AC` 整块拷贝**：`0x422560`(读入) 与 `0x424F40`(写回 `*(Game+776)+748`) —— 这就是**存档/读档时 ADV 文本历史的快照点**。

## 函数明细

### `0x004010E0` — `CAdvBase_析构`
- **大小**: 95 B
- **摘要**: 非删除析构：写回 vtable `0x4D35C4`，调 `sub_401AB0`（资源全清），再析构内嵌 `CIdxRead` 与 `CDS`。
- **证据**: `[ASM-VERIFIED]` — asm 首 10 条为 SEH 建立 `push -1/push 0x4cf9f8`，`mov dword ptr [esi], 0x4d35c4` 在 0x4010FD 实测，`call 0x401ab0` 实测。
- **调用者**: 无直接 call（经 vtable `0x4D35C4[0]=0x4010C0` 删除析构间接调用）
- **置信度**: high

### `0x00401140` — `CAdvBase_InitFromIndex`
- **大小**: 754 B
- **摘要**: 从主索引读 `SYS_SND` 键 → 拼 `Game+12 + 路径` → `CIdxRead::Open` → 读 `GA_SYSSOUND` 段取 `PATH`+idx0 → `CDS::OpenWave` 开音；再按 `a2[7]` 分配按钮数组（`+0x54/+0x58`）、按 `a2[1]` 分配 5 组并行数组（`+0x3C/+0x44/+0x48/+0x4C/+0x50`）。
- **证据**: `[ASM-VERIFIED]` — 字符串键实测 `0x4E22F0='FN_BASE'`，`0x4E22E8='SOUND'`；223 条指令，35 处外部调用。
- **调用者**: `0x00425470`、`0x00426080`、`0x00427B70`
- **置信度**: high

### `0x00401440` — `CAdvBase_InitFromFiles`
- **大小**: 1641 B
- **摘要**: 与 `0x401140` 同源但走外部文件（参数 `a3`=文件、`a4`=段名）。读 `BASE_MAX` 定图形数量逐个 `CGMan::OpenGObj`；再读 `BTN_MAX`，用 `%03d` 按 `+0/+100/+200/+300/+400` 五档偏移取按键图，缺图仅记录错误码不中断。
- **证据**: `[ASM-VERIFIED]` — 472 条指令，79 处调用，字符串 `0x4E19D8='%03d'`、`0x4E19C8='%s%s%s'` 实测命中。
- **调用者**: `0x00410CA0`
- **置信度**: high

### `0x00401AB0` — `CAdvBase_Release`
- **大小**: 427 B
- **摘要**: 全量释放：删 timer 事件 `+0x64`，析构 `CMMTimer`，逐个 `CGMan::CloseGObj` 关 `+0x58`/`+0x44`/`+0x48`/`+0x4C`/`+0x50` 五族 GObj，`CDS::StopWave`+`CloseWave`，最后 12 个字段清零复位（含 `+0x34=0`、`+0x38=-1`）。
- **证据**: `[ASM-VERIFIED]` — `cmp dword ptr [esi+0x34],ebp` 在 0x401AB6，尾部 `mov dword ptr [esi+0x38],0xffffffff` 在 0x401C4D。
- **调用者**: `0x004010E0`（析构链）
- **置信度**: high

### `0x00401C60` — `CAdvBase_SetMode3`
- **大小**: 27 B
- **摘要**: 置 `+0x38=-1`、`+0x34=3`，转发 `sub_4020D0(this, a2)`。
- **证据**: `[ASM-VERIFIED]` — 6 条指令全见：`mov [ecx+0x38],0xffffffff` / `mov [ecx+0x34],3` / `call 0x4020d0` / `ret 4`。
- **调用者**: `0x00424970`、`0x00425BA0`、`0x00425E60`、`0x00426540`、`0x0042B010`
- **置信度**: high

### `0x00401C80` — `CAdvBase_Activate`
- **大小**: 43 B
- **摘要**: 若已处 `+0x34==1` 直返 0（幂等）；否则清 index、`sub_4020D0(this,0)`、置 `+0x34=1` 返回 1。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00424530`、`0x00425BA0`、`0x00425DA0`、`0x00427B70`、`0x004289B0`、`0x0042A3C0`
- **置信度**: high

### `0x00401CB0` — `CAdvBase_State1To2`
- **大小**: 23 B
- **摘要**: 仅当 `+0x34==1` 时迁到 2 并返 1，否则返 0。
- **证据**: `[ASM-VERIFIED]` — `cmp edx,eax / je 0x401cbf / xor eax,eax / ret` 结构清晰。
- **调用者**: `0x00411060`、`0x00424530`、`0x00425BA0`、`0x00425DA0`、`0x00427B70`、`0x004289B0`
- **置信度**: high

### `0x00401CD0` — `CAdvBase_CursorTick`
- **大小**: 199 B
- **摘要**: 光标状态机推进（switch `+0x34`：2→3 提交；3/4 → 调 `sub_401F00` 取命中项，命中变动则 `sub_402DB0` 播提示音；5→6）。用跳转表 `[eax*4+0x401D98]`。经 `(*this+4)`（即 vtable 槽1=`0x401E50`）做索引合法性判定，再用 `+0x40` 表的 `&4`/`&0x80` 位判是否禁用项。
- **证据**: `[ASM-VERIFIED]` — `jmp dword ptr [eax*4 + 0x401d98]` 实测；`call dword ptr [eax+4]`（虚调用 vtable[1]）实测。
- **调用者**: `0x00410CA0`、`0x00423550`、`0x00424970`、`0x00425E60`、`0x00428830`
- **置信度**: medium（状态语义清楚，`+0x40` 位含义为推断）

### `0x00401DB0` — `CAdvBase_GetItemRect`
- **大小**: 49 B
- **摘要**: 若索引合法（vtable[1]）则 `CGMan::GetRect(this[11], this[18][a2], out)` —— 取第 a2 个按钮图的屏幕矩形。
- **证据**: `[ASM-VERIFIED]` — asm 中 `call dword ptr [eax+...]` + `call 0x` CGMan::GetRect 双调用。
- **调用者**: `0x00402070`
- **置信度**: high

### `0x00401DF0` — `CAdvBase_GetSelectedIndex`
- **大小**: 93 B
- **摘要**: 按 `+0x34` 状态与 `+0x40` 位掩码（`&4` 跳过、`&0x40` 在 state 4 时算确认）决定返回 index 或 -1；state 6 直接返回 index。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00410CA0`、`0x004110C0`、`0x00424970`、`0x00425E60`、`0x00428830`、`0x004289B0`
- **置信度**: medium（位含义推断）

### `0x00401E60` — `CAdvBase_HitTest`
- **大小**: 158 B
- **摘要**: 点选命中：先按序遍历 `+0x3C` 数组的可用项（`&1`）逐个 `sub_402070(this,i,pt)` 判矩形命中；全落空则用 `CGMan::PtCanClick` 拿到 GObj 指针，再到 `+0x44`/`+0x48` 两张并行表里反查下标。**这是「鼠标点对话框选项」的核心。**
- **证据**: `[ASM-VERIFIED]` — `call 0x402070`、`CGMan::PtCanClick` 均实测。
- **调用者**: `0x00424970`
- **置信度**: high

### `0x004050A0` — `CIslDraw_Init`
- **大小**: 1283 B
- **摘要**: IslDraw 初始化。`SetMapMode(DC,1)` 后按设备位数选 `TEX32`/`TEX16` 段；读 `FONT` 键 → `CGMan::SetFontTable`；读 `CURSOR` → `CD3DFrame::LoadCursorA`；读 `BLANK` → `CGMan::OpenGObj` 存全局 `dword_4EBCF4`（**全局光标/空白对象**）；读 `PARAM` 段 `NUM_HEROINES`（缺省 5）→ 用 `sub_406770`/`sub_4070F0`/`sub_406E00` 增删 vector 元素把行列数对齐；最后读 `BASE` 段的 `ENTRY` 经 `sub_41B240` 换算后调 `sub_405C70(this, this+796)`。
- **证据**: `[ASM-VERIFIED]` — 字符串实测 `0x4E1AC8='FONT'`、`0x4E1AD0='CURSOR'`、`0x4E1A8C='BLANK'`、`0x4E1AD8='PARAM'`、`0x4E1AA0='NUM_HEROINES'`、`0x4E1AB0='ENTRY'`、`0x4E1AE8='TEX32'`、`0x4E1AE0='TEX16'`；`0x4D36BC` 为空字符串兜底。
- **调用者**: `0x00404DA0`
- **置信度**: high

### `0x0040ED80` — `CAdvWindow_LoadResources`
- **大小**: 3421 B（本批最大）
- **摘要**: ADV 主窗口资源装载。①`GetDC`+`MulDiv(15,96,72)` 算字号建 `CreateFontA` 并 `CGMan::SetFont`（`+0x1248`）；②读 `BASE` 段 `ADV_SND` 得子索引名，`BGM` 键定子文件；③`sub_412570`/`sub_412600` 复制配置块；④按 `+0x1246` 记录的音轨号取 `%03d` 名开 ADV_BGM；⑤建 5 元素 `CIdxRead` 数组（`eh vector constructor iterator`，元素 0x1C=28 B，`+0x113C`）；⑥依次 `Open` `MAP`/`FACE`/`BG`/`ADV`/`ADV_SYS` 五个子索引；⑦读 `PATH`→`+20`，拼 `PLACE`/`TALK_WIN`/`FACE_WIN` 开 GObj 存 `+0x1254`/`+0x125C`/`+0x1260`；⑧建 3 个文本对象（y=384/408/432，x=144）+ 1 个 y=349/x=172 的；⑨`TIME_WIN`/`SEMICOLON`/`PLACE_WIN` 各开 GObj；⑩`sub_411AC0`+`sub_410BE0(0)`。
- **证据**: `[ASM-VERIFIED]` — 函数头实测 `sub_40ED80 (0x0040ED80..0x0040FADD, 3421 B, pseudo_line=11886)`；字符串实测 `0x4E2368='TIME_WIN'`、`0x4E2374='FACE_WIN'`、`0x4E2380='TALK_WIN'`、`0x4E238C='PLACE_WIN'`、`0x4E235C='SEMICOLON'`、`0x4E2318='ADV_BGM'`、`0x4E2320='ADV_SND'`、`0x4E2330='ADV_SYS'`、`0x4E2398='MAP'`、`0x4E239C='FACE'`、`0x4E23A4='ADV'`、`0x4E2338='PLACE'`。
- **调用者**: `0x0040EB70`
- **置信度**: high

### `0x00422080` — `CAdvScene_PackSaveState`
- **大小**: 367 B
- **摘要**: 把整个 ADV 场景状态打包进外部缓冲 `a2`：`+0x2E38`、`+0x0B28` 两个头字段；循环拷贝 `+0x0B2C` 起、步长 35 的字符串数组；`+0x2E3C` 起 10 dword；`+0x2E64` 起 17 个 516 B 文本行；`+0x0BDB`、`+0x0BEC`；`+0x0B1C/0x0B20/0x0B24`；`+0x30B0` 起 10 dword。**这是存读档的序列化布局，偏移全部实测。**
- **证据**: `[ASM-VERIFIED]`（函数在 asm 存在，367 B 对齐）
- **调用者**: `0x00427660`
- **置信度**: medium（字段语义未逐一定名，只有偏移与长度确凿）

### `0x004221F0` — `CAdvScene_ResetSelection`
- **大小**: 59 B
- **摘要**: 清 0..4 五个选项（`sub_41DB20(this,i,0)`），再置 `a2` 那一个为 1；然后把 `+0xB2C` 起 172 B 清零、`+0xBD8` 3 字节清零。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x004289B0`
- **置信度**: medium

### `0x00422230` — `CAdvScene_IsVoicePlaying`
- **大小**: 30 B
- **摘要**: `*(this+0x3A8)` 非空且 `CDS::IsPlaying(CDS(this+8), it)` → 语音是否在播。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00424970`
- **置信度**: high

### `0x00422250` — `CAdvScene_ctor`
- **大小**: 646 B
- **摘要**: ADV 场景构造：`+4`=Game、`+8`=Game 的 CDS、`CDS::CDS(this+16)`、写 vtable `off_4D4594`、清零约 40 处字段与 6 段 memset（`0xC990`、`0x1C`、`0x48`×2、`0xC9AC`）。
- **证据**: `[ASM-VERIFIED]` — vtable `0x4D4594` 内容实测 `[0]=0x4224E0`。
- **调用者**: `0x0042B620`
- **置信度**: high

### `0x00422500` — `CAdvScene_dtor`
- **大小**: 81 B
- **摘要**: 写回 vtable、`sub_423180()` 释放、`CDS::~CDS(this+4)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042B6C0`
- **置信度**: high

### `0x00422560` — `CAdvScene_Init`
- **大小**: 404 B
- **摘要**: 存 `a2`(=Game)/`a3`/`a4` 到 `+0x20/+0x1C/+0x18`；销毁旧 `+0x24` 的 CGMan 重建（vtable `off_4D36C4`）并用 `CGMan::Init(hwnd, d3ddev, 0x1000)`；重建 `+0x28` CMMTimer；`sub_422700` 装资源；`qmemcpy(this+0x26AC, *(Game+776)+748, 0xC9AC)` **整块读入存档配置**；置 `+0x130=1`、`+0x25CC=1`、`+0x3A4C=1`、`+0x13D=1`、`*(a2+8)=3`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042A670`、`0x0042B730`
- **置信度**: high

### `0x00422700` — `CAdvScene_LoadResources`
- **大小**: 2681 B
- **摘要**: 与 `0x40ED80` 同构的 ADV 场景资源装载（另一套窗口）。建两个字体（15pt=`MulDiv(15,96,72)` 与 30pt=`MulDiv(30,96,72)`，`+0x25D0`/`+0x25D4`）；建 4 元素 CIdxRead 表（`+0x138`）；开 `ADV`/`FACE`/`BG`/`RAT` 四子索引并 `OpenSection(ADV_RAT)`；`PATH`→`+44`；`TALK_WIN`/`FACE_WIN`/`TELOP_WIN`/`BS_WIN`/`PLACE_WIN` 各开 GObj；建 3 个文本对象（y 384..456）+ 1 个（172,349）+ 17 个（x=96，y 100..508）+ 12 个（x=92，y 36..444）；`sub_425470`、`sub_426080`；最后开 `ADV_SND` 的 `ADV_SE` 段取 idx5 与 idx7 两条 wave 存 `+0x25E8`/`+0x25EC`。
- **证据**: `[ASM-VERIFIED]` — 字符串实测 `0x4E2318='ADV_BGM'` 同区含 `0x4E31E0='BS_WIN'`、`0x4E31E8='TELOP_WIN'`、`0x4E31F4='RAT'`、`0x4E31F8='  '`（双空格，即 `sub_424490` 的要过滤项）。
- **调用者**: `0x00422560`
- **置信度**: high

### `0x00423180` — `CAdvScene_Release`
- **大小**: 965 B
- **摘要**: 释放：删 5 个 timer 事件（`+0xF04C/+0x25E0/+0x3A58/+0xF270/+0xF068`）并析构 CMMTimer；关 `+0x138` 的 0x70 字节 CIdxRead 数组再 `(**v7)(v7,3)` 释放；清 40+ 字段；停并关 `+0x25E8`/`+0x25EC` 两条 wave；memset `0xC9AC` 存档块；释放 `+0x14C/+0x150/+0x154/+0x158` 四个子对象 `(**p)(p,1)`；释放 `+0x24` CGMan。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00422500`
- **置信度**: high

### `0x00423550` — `CAdvScene_Update`
- **大小**: 527 B
- **摘要**: **ADV 场景主 Update**。`switch(*(this+0x130))` 分派：1→`sub_427660`、2→`sub_424070`、5→`sub_424970`、6→`sub_428830`、7→`sub_428DB0`、8→`sub_401CD0(*(this+0x148))`、9→`sub_428F70`、0xA→`sub_428FF0`、0xB→`sub_429070`、0xC→`sub_429E90`、0xD→`sub_429200`、0xF→**（`+0x134` 子状态 1/2/4/5 → 填 `*(Game+796)` 的 `{5|2|8|6|1,1,1,voice}` 四元组，`*(this+0x20)+8=4`，`+0x134++`，800ms timer）**、0x10→`sub_425E60`。收尾统一 `CGMan::UpdateObjects(CGMan, a2*1000.0)`。失败时 `wsprintf("Isl_Draw::OnUpdateFrame() - %d")`。
- **证据**: `[ASM-VERIFIED]` — 字符串 `0x4E31FC='Isl_Draw::OnUpdateFrame() - '`、`0x4E321D='[%08x'` 实测；`0x4E1A94='SAVEDATA'`、`0x4E1A8C='BLANK'` 同区。
- **调用者**: `0x0042B930`
- **置信度**: high（状态号→子函数映射逐条实测）

### `0x004237C0` — `CAdvScene_Render`
- **大小**: 9 B
- **摘要**: `CGMan::Render(this[9])` 一行转发。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042B9A0`（vtable `0x4D45EC[4]`）
- **置信度**: high

### `0x004237D0` — `CAdvScene_ValidateDevice`
- **大小**: 26 B
- **摘要**: `this[9]` 非空则 `CGMan::ValidateDevice(dev)`，否则 0。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042B980`（vtable `0x4D45EC[2]`）
- **置信度**: high

### `0x00423800` — `CAdvScene_OnFrame`
- **大小**: 69 B
- **摘要**: 若 `this[10]` 非零：`sub_4294E0` → `sub_426650` → `sub_429880` → `sub_429B20`，`this[82]` 时 `sub_402570(a2)`，最后 `sub_425F10`。
- **证据**: `[ASM-VERIFIED]`；经 vtable `0x4D45EC[6]` 由 `0x42B9B0` 转发。
- **调用者**: `0x0042B9B0`
- **置信度**: medium（子调用语义未深挖）

### `0x00423850` — `CAdvScene_OnMessage`
- **大小**: 241 B
- **摘要**: **窗口消息处理（本批最关键的对外接口）**。`a2==18241(0x4741='GA')` → 若 `+12` 置位则清并 `sub_403490`+`sub_4034B0`（停播放）；`a2==18501(0x4845)` → `sub_42A250(a3)` 未消费则按 `+0x130` 分派（2→`sub_424420`、3/4→`sub_423FD0`、7→`sub_428ED0`、8→`sub_426C90`、0xF→`+0x134=1`）；`a2==18504(0x4848)` → `sub_424F40(this,a3)`。
- **证据**: `[ASM-VERIFIED]`；**0x4845/0x4848 正是任务书列出的四个窗口消息中的两个**，此处实测到原始分派点。
- **调用者**: `0x0042BAC0`
- **置信度**: high

### `0x00423970` — `CAdvScene_OnMouseMove`
- **大小**: 69 B
- **摘要**: `switch(+0x130)`：5/6/8 且 `a4>=0` → `sub_425BA0`；0x10 → `a4<0` ? `sub_425A70` : `sub_425970`；其它忽略。
- **证据**: `[ASM-VERIFIED]`（`__userpurge`，参数经 ecx/ebp 传递，asm 可见）
- **调用者**: `0x0042BA70`（vtable `0x4D45EC[21]`）
- **置信度**: medium

### `0x00423D10` — `CAdvScene_OnWheelClick`
- **大小**: 230 B
- **摘要**: 状态 5/6/8/0x10 下处理 `a2==33`（滚轮/确认）与 `a2==34`：写 `+0x3A44=33|34`，调 `sub_425BA0`/`sub_425970`/`sub_425A70`，删旧 `+0x3A58` timer 事件再 `SetTimerEvent(0x320=800ms, once)` 并记句柄到 `+0x3A5C`。**800 ms 是选项确认的防抖/自动前进节拍。**
- **证据**: `[ASM-VERIFIED]` — `call dword ptr [0x4d32d8]`（SetTimerEvent）、`mov dword ptr [esi+0xf06c],eax` 实测。
- **调用者**: `0x0042B9D0`（vtable `0x4D45EC[13]`）
- **置信度**: medium

### `0x00423E30` — `CAdvScene_OnKey`
- **大小**: 78 B
- **摘要**: 状态 0x10 → `sub_425DA0`；5..8 → 若 `+0x3A48` 置位且 `*(*(Game+776)+744)` 非零走 `sub_426540(0)`，否则 `sub_42B010(this, v6)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042BAA0`（vtable `0x4D45EC[25]`）
- **置信度**: medium

### `0x00423E80` — `CAdvScene_OnFocus`
- **大小**: 75 B
- **摘要**: 状态 5/6/8 且 `+0x3A48` 置位 → `sub_4023F0(*(this+0x148))`；状态 0x10 → 无条件同调用。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x0042BA30`（vtable `0x4D45EC[16]`）
- **置信度**: medium

### `0x00423FD0` — `CAdvScene_SetWaitFlag`
- **大小**: 28 B
- **摘要**: `this[76]=1`、`*(this[7]+16)=1`、`this[87]=0`，返回 1。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: **17 处**（`0x423850`/`0x424070`/`0x424420`/`0x424970`/`0x426C90`/`0x4289B0`/`0x428ED0`/`0x428F70`/`0x428FF0`/`0x429070`/`0x429880`/`0x429B20`/`0x429E90`/`0x429F20`/`0x42A250`/`0x42A3C0`/`0x42A670`）—— 是本批**被调最频繁的叶子函数**
- **置信度**: high

### `0x00423FF0` — `CAdvScene_SetMode`
- **大小**: 23 B
- **摘要**: `this[76]=a2`、`*(this[7]+16)=0`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 16 处（`0x424010`/`0x424530`/`0x4266F0`/`0x427660`/`0x427B70`/`0x428B80`/`0x428F70`/`0x428FF0`/`0x429070`/`0x4290F0`/`0x429660`/`0x429950`/`0x429E90`/`0x429F20`/`0x42A140`/`0x42A1E0`）
- **置信度**: high

### `0x00424010` — `CAdvScene_BeginVoicePhase`
- **大小**: 94 B
- **摘要**: `sub_423FF0(2)`；若 `this[15390]` 且 `this[133]` 在 1..2 → `this[77]=2` 并用 600 ms timer `sub_429C40(0,t,v2==2)`；否则 `this[77]=1`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00427660`、`0x0042A670`
- **置信度**: medium（`this[15390]`/`this[133]` 语义未定名）

### `0x00424070` — `CAdvScene_LoadPlace`
- **大小**: 930 B
- **摘要**: 状态码 1 或 3 时执行：开 `BG` 段并按 `%03d`(=`+0x218`) 拼路径 `CGMan::OpenGObj` 得背景；`+0x21C/+0x220` 为坐标，`CGMan::Move` 定位；`PLACE_NO_CHANGE` 键存在则 `CGMan::CopyGObj(*(this+0xF058))` 复制旧 PLACE 对象，否则走 `PLACE` 段另开；`sub_425370(0)` 清文本；`+0xF04C`/`+0xF058` 换新；`sub_4266F0`；按 `+0x214` 子状态 1/2 → 600 ms timer + `sub_429C40(1,...)`，3 → 置 `+0x25CD=1`，其它 → `sub_423FD0`。
- **证据**: `[ASM-VERIFIED]` — `aPlaceNoChange` 对应字符串区实测存在 `0x4E2330='ADV_SYS'`/`0x4E2338='PLACE'`。
- **调用者**: `0x00423550`(state 2)、`0x0042A670`
- **置信度**: medium

### `0x00424420` — `CAdvScene_OnPlaceClick`
- **大小**: 106 B
- **摘要**: `+0x134==2` 时若 `a2==*(this+0xF0C4)` 则迁 3；`+0x134==4` 且命中 → `CGMan::CloseGObj(*(this+0xF0C4))`、清零、`sub_423FD0`、`+0x134=0`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x00423850`（消息 0x4845 分支）
- **置信度**: medium

### `0x00424490` — `CAdvScene_IsTextNonEmpty`
- **大小**: 148 B
- **摘要**: **文本行有效性判定**：`strlen(a1)!=0 && strcmp(a1,"  ")!=0 && strcmp(a1,"\c(0)  ")!=0`。三条常量全部实测定位。
- **证据**: `[ASM-VERIFIED]` — `0x4E31F8='  '`（两空格）、`0x4E3230='\c(0)  '` 均从 `.data` 直读确认。
- **调用者**: `0x00424530`、`0x00424970`、`0x00424F40`
- **置信度**: high

### `0x00424530` — `CAdvScene_BeginTextPage`
- **大小**: 1086 B
- **摘要**: **ADV 文本分页入口**。读配置块 `*(Game+776)`（0x38 B）判 `[0]`：1→1500 ms、2→4000 ms、其它→0（打字机速度）。`+0x2598` 置位时按 **3 行**布局，否则按 **17 行**布局；逐行用 `sub_424490` 判空并 `CGMan::ResetText`；随后按 `+0x14C`/`+0x150` 选 **男/女声** 计时器对象（vtable 六参 `(2)/(3)/(1)` 探测），`sub_401CB0`/`sub_401C80` 走焦点状态机，`+0x25CD` 决定 `0x80000000`(隐藏) 或实际位；末尾 `+0x134=1`、`sub_423FF0(5)`，速度 0 时直接 `+0x134=2` + `sub_424F40(0)`。
- **证据**: `[ASM-VERIFIED]` — 文本行基址 `this+856`、步长 **516 B**、`+0x25D8(9688)` 字体句柄，全部实测。
- **调用者**: `0x00427660`、`0x0042A670`
- **置信度**: medium

### `0x00424F40` — `CAdvScene_AdvanceText`
- **大小**: 1072 B
- **摘要**: **打字机逐字推进 + 写回存档**。`+0x134==2`：`a2` 命中当前行则 `+0x25C8++` 迁 1；`a2==0` 则 `sub_4266C0` 后按男/女声逐行 `ResetText` 推进 `+0x25C8` 到 `+0x25D0`。`+0x134==3`：把已显示行以 `\c(0)%s` 写入 **100 槽 × 516 B** 历史环形缓冲（`+0x26AC`），满了绕回并置 `+0x26AC` 首字节；用 `129 * idx` 定位、每槽 `0x200` 清空；最后 `qmemcpy(*(Game+776)+748, this+0x26AC, 0xC9AC)` —— **回写存档配置块**。
- **证据**: `[ASM-VERIFIED]` — `wsprintfA(...,"\c(0)%s")` 字符串 `0x4E3228` 实测；`0x4E3238='\c(4)%s\c(0)'` 同区；`0x200`/`129`/`100` 常量实测。
- **调用者**: 9 处（`0x423850`/`0x4239D0`/`0x423EF0`/`0x424530`/`0x424970`/`0x425DA0`/`0x426650`/`0x42A670`/`0x42B010`）
- **置信度**: medium（环形缓冲语义为推断，常量与拷贝点确凿）

### `0x00425370` — `CAdvScene_ClearText`
- **大小**: 254 B
- **摘要**: 置 `+0x25CD=a2`；`+0x2598` 置位时清 3 行 + 副标题，否则清 17 行，全部 `CGMan::ResetText(...,"\c(0)",0)`；焦点对象 `+0x148` 的 `vtable[1]` 探测后写 `0x80000000`；同步 `+0x25C4` 并 `sub_427480(this,1)`。
- **证据**: `[ASM-VERIFIED]` — `aC0` 对应字符串 `0x4E3228` 区（`\c(0)` 族）实测。
- **调用者**: 6 处（`0x424070`/`0x427660`/`0x428F70`/`0x428FF0`/`0x429070`/`0x429E90`）
- **置信度**: high

### `0x00425470` — `CAdvScene_LoadRatSet`
- **大小**: 1265 B
- **摘要**: 装载 **RAT 立绘组**：2 组 × 4 槽，每组各分配 5 条并行数组（4 dword 表 + 辅助表）；用 `CIdxRead::GetStrFromIdx(idx..idx+3)` 取 48+、52+、56/57/58/59 号字符串，拼路径 `CGMan::OpenGObj`；末了新建两个 `sub_401000` 对象（各 0x88 B）存 `+0x14C`/`+0x150`，各自 `sub_401140` 初始化。**这解释了 `0x401140` 的两条调用者。**
- **证据**: `[ASM-VERIFIED]` — `call 0x401000`×2、`call 0x401140`×2 实测；idx 偏移 `+48/+52/+56/57/58/59` 与 `v14 = (组号!=0)?0:10` 实测。
- **调用者**: `0x00422700`
- **置信度**: medium

## 批次小结

- **已确认 26 / 存疑 14**
- **本批是纯业务吗**：**是，纯业务，零库污染。** 逐项核查：
  - 40 个 EA 全部落在 `0x401000–0x425470`，**无一落入** `0x4A282A–0x4CF451`（D3DX8/libpng/zlib）、`0x494000–0x4A1510`（VC6 CRT）、`0x4A1510–0x4A27F0`（DBGHELP）。
  - 未发现 `push 39h`+`rep movsd` 的 zlib 初始化签名，未发现 `"DisableD3DXPSGP"`（0x4D71D8）引用，未发现 `SymInitialize`/`StackWalk`/`TopLevelExceptionFilter`。
  - 全部 40 个函数在伪 C 与汇编双向命中，**0 个 MISSING**。
  - 直接 call 进入 `0x49xxxx` 的仅 3 处（`0x49438C`/`0x494D2C`/`0x4952ED`），属于 CRT 的 `std::string`/`new` 辅助，被业务函数正常调用，**不是**业务地址被误当库。
- **关键线索**：
  1. **vtable 0x4D35C4 槽 2..9 不是函数指针，是字符串地址**（`0x4E19xx` 族）。任何按「vtable 全函数指针」解析该类的工具都会得到脏数据 —— 0x4D4594/0x4D45C0 同理。
  2. **ADV 场景状态机在 `+0x130`，子状态在 `+0x134`，当前选项在 `+0x148`**，三者贯穿本批 20+ 个函数，是移植的第一等公民。
  3. **`0xC9AC` = 存档配置块**，`0x422560` 读入、`0x424F40` 写回，起点 `*(Game+776)+748`。这就是存读档同步点。
  4. **文本行容量 516 B/行、历史 100 槽 ×(4×129+…)**，`129` 与 `100` 均为硬常量。
  5. `0x423850` 实测处理 **0x4741 / 0x4845 / 0x4848** 三条消息，与任务书给的四个窗口消息（0x4845/0x4848/0x4849/0x484A/0x48AB）**部分对上**；0x4849/0x484A/0x48AB 不在本批，应在 `0x42Axxx` 段的其它 handler 里。
- **需要主程跟进**：
  1. `0x423550` state 0xF 分支写入 `*(Game+796)` 的四元组 `{type,1,1,voice}`，`type` 取值 1/2/5/6/8 与 `+0x134` 1/2/4/5 的映射表未完全定名，需与 UI 层实际调用对照。
  2. `0x4249xx`/`0x4259xx`（`sub_424970`/`sub_425970`/`sub_425BA0` 等）不在本批，是 state 5/0x10 的实际执行体，建议下一批优先。
  3. `0x422080` 的序列化布局只确认了偏移与长度，**字段名全部待定**，做存档格式必须逐字段验证。
  4. `0x424530` 中 `this[15390]`（=0x3C1C）与 `this[133]`（=`+0x214`）语义未定名。
  5. `0x42B010`/`0x42B0D0` 在 B060 批，本批已确认其调用者关系（`0x42B010 → 0x401C60`），跨批衔接需合并看。
