# 185 · SLG 原版 HUD（SLGF_32）布局与战斗输入取证（只读；2026-12-20）

> 范围：只读取证，不改 `.rs/.toml`、不 git；临时脚本与产出在 `_tmp/hud-rev/`。主 EXE 伪 C 行号为
> `reverse/ida_pseudo/GA_chs_window.c`，DLL 为 `reverse/ida_pseudo/Iks2DGrp.c`。
> 记号：**A** = 机器码/资源/常量直证；**B** = 静态推断；**C** = 未定。`ctx` = `battle` 对象（`slg+0x50`）。

## 0. TL;DR

- **首帧 HUD = 透明底上的若干独立 T32 贴图**，原版**没有**全屏 HUD 底图。`pgcbase`（控制台，206×47 @217,433）、`pgtbase`+7 个 `pgtime` 数字（时间，右上 @486,13 / 数字 y=13）、左列 6 个 `pgubt*` 快捷槽、右上 `pgwin/pgfwin` 消息窗、雷达 `pgrbase`（默认 @517,43，**显隐时从 x=640 滑入/滑出**）等。
- **`pubase.tbm`（640×480）不是战斗 HUD 底图**，而是整屏「机体情报」页（`MachineInfo` 段，含 `pubtn0/1/2` 标签）；`pibase.t32`（640×480）是整屏「作战情报 Map View」页（`MapInfo` 段）。两者是**模态全屏页**，千万别当首帧 HUD 背景（已解码出图核对：`_tmp/hud-rev/pubase.png`、`pibase_t32.png`）。
- **贴图落点直接来自 T32/TBM 头**：`0x0C posX / 0x10 posY / 0x14 w / 0x18 h`。`CGTexObj::init`（DLL `sub_620981B0`，伪 C 23206）：
  `SetRect(this+0x20, hdr[3], hdr[4], hdr[3]+hdr[5], hdr[4]+hdr[6])`；`+0x04 status & 0xD02` → 对象 flags；`+0x08` → 排序 priority（伪 C 23204）。控制台/时间/快捷栏/消息窗的构造函数**不调 Move**（时间数字除外），所以首帧坐标 = 头内 pos。**A**（公式）/ **B**（首帧未被后续状态改写，部分元素除外）。
- 布局 mock（按头内 pos + 可见态拼的参考图）：`_tmp/hud-rev/mock_hud.png`；控制台单独 `mock_console.png`；时间数字 7 槽校验 `mock_time_zoom.png`；资源表 `_tmp/hud-rev/slgf32_assets.tsv`、`slgf32_inventory.json`；名字池偏移→资源 `_tmp/hud-rev/hud_offsets.json`。
- 输入：键盘经 `sub_417A60`（0x417A60）的 `keycode switch` → 指令路由 `sub_44FF40` / 相机函数；鼠标经 `CGMan::PtCanClick(ctx+484)` 命中控制台两只手柄 `pgcpad0`（平移）/`pgcpad1`（旋转），按住拖动改变相机。详见 §4。

## 1. SLGF_32 资源清单与类型（A）

- 表：`gadat002.pak #357 SLGF_32.tbl`，14 段 / 282 记录（`gadat002` 内 `#357`）。255 个字面资源名（t32×238、rat×14、bmp×2、tbm×1），252 存在，3 缺失（`RMenu` 的 `prbtn07B/08B/09B.T32`）。
- 段：`Paths(12), UnitStatus(14), TimeFont(13), ShortCut(64), MachineInfo(46), Cursor(11), Font(11), MapInfo(9), Message(5), Console(27), SLGTexture(3), RMenu(53), Radar(8), BossMarker(6)`。
- 贴图位置：t32 几乎全在 `gadat032.pak`；`beamS/beamL.bmp` 在 `gadat020.pak`（32×32，非首帧 HUD）。
- 解析：`tools/iidx_dump.py`（IIDX/容器，只读）；t32 头 `magic,status,priority,posX,posY,w,h,parts`；rat 头 `fps,frame,fadeIn,fadeOut,priority`；tbm(minfo) 在 `gadat032`。
- 尾注：hud 资源名在 EXE 里**不是字符串字面量**——`sub_43FE60(this, ctx, path)` 把 SLGF_32 各段读进一个 **261 字节步长的字符串池**（对象基址 = `ctx+12120` 所指），各段偏移固定。定位资源名 = `池基址 + offset`；`ctx+12120` 在伪 C 里写成 `*(_DWORD *)(*(_DWORD *)(ctx + 0x…))`，见 `_tmp/hud-rev/hud_offsets.json`（本次已按 `sub_43FE60` 的全部 dest 复原，并用引用点校验，94/95 精确命中，4 个未映射是路径 buffer/循环临时）。

### 1.1 名称池关键偏移（`pool + N`，A：sub_43FE60 伪 C 46334-46628；N→资源名由 SLGF_32 实表校验）

| 段 | 偏移（键） |
|---|---|
| Console | `+8` 段头路径(未用)；`+269` pgcbase(#2)、`+530` pgcbt00(#3)、`+791` pgcbt00f(#4)、`+1052` pgcbt01(#5)、`+1313` pgcbt01f(#6)、`+1574` pgcbt02(#7)、`+1835` pgcbt02f(#8)、`+2096` pgcbt03(#9)、`+2357` pgcbt03f(#10)、`+2618` pgcbt04(#11)、`+2879` pgcbt04f(#12)、`+3401` pgcbt05(#13)、`+3662` pgcbt05f(#14)、`+4184` pgcbt06(#15)、`+4445` pgcbt06f(#16)、`+4706` pgcbt07(#17)、`+4967` pgcbt07f(#18)、`+5228` pgcpad0(#19)、`+5489` pgcpad0f(#20)、`+5750` pgcpad0L(#21)、`+6011` pgcpad1(#22)、`+6272` pgcpad1f(#23)、`+6533` pgcpad1L(#24)、`+6794` pgcpad0B(#25)、`+3923` pgcbt05B(#26)、`+3140` pgcbt04B(#27) |
| TimeFont | `+60038` pgtbase(#5)、`+60299` pgsrc30.rat(#6)、`+60560+261*i` pgtime0..9(#10..19) |
| ShortCut | `+22454+261*(k-100)`（k=100..159，前 7 个=pgubt1_0..pgubt1_2B，107 为空，108=pgured0.rat，109=pgubar0.t32…）；`+38114` pguem1、`+38375` pguem2、`+38636` pgusel |
| Radar | `+65519` pgrbase(#2)、`+65780/66041` pgrbtn0/0f(#3/4)、`+66302/66563` pgrbtn1/1f(#5/6)、`+66824/67085` pgrbtn2/2f(#7/8) |
| Message | `+64214` pgwin(#5)、`+64475` pgfwin(#6)、`+64736` pgfred.rat(#7)、`+64997` pgfnz.rat(#8) |
| BossMarker | `+67346` pgmbos1(#2)、`+67607` pgmbos0(#3)、`+67868/68129/68390/68651` pgmpnt0..3(#10..13) |
| Font | `+69173+261*i` pgnum0..9(#2..11) |
| UnitStatus | `+56123+261*i` pguawin, pguaset0..5, pguact00,01,02,05,06,07 (#10..22) |
| MachineInfo | `+7316` pubase.tbm、`+7577/7838` pubtn2/2f、`+8621/8882` pubtn1/1f、`+9143/9404` pubtn0/0f、`+9665+261*i` puan01/00/02/01/03/04/05(#100..106)、`+11492+261*i` keys20..50（punum0..9,punums0..9,pualp5,pualp0..4,pus0..4） |
| MapInfo | `+20105` pibase、`+20366/20627` pibtn0/0f、`+20888..21671` pitgt0..3、`+21932` piptgt |
| SLGTexture | `+63431` beamS.bmp、`+63692` beamL.bmp |

## 2. 首帧 HUD：画哪些、画在哪（A 公式 / 头内坐标）

> 所有坐标是 640×480 左上原点、像素单位。`w×h` = T32 头 0x14/0x18。`prio` = 头 0x08（数值小先画，**B**：沿用 CG 对象 priority 升序）。`status` = 头 +0x04 原值（位含义未完全解）。
> 贴图初始可见态来自构造时 `OpenGObjFromCMem(...,a4)` 第 4 参：A（`sub_62088C50` 末 `vtable[6]=sub_6208EC10(v9, a4)`；a4=1 → `sub_6208EC10` 置 flags，a4=0 → 置 0x2001 隐藏）。

### 2.1 控制台 Console（底部中央，`sub_459480` 构造 @0x459480；每帧 `sub_45B290` @0x45B290，vtable `0x4D4E20`+4）

构造（伪 C 62476-62633）：加载全部 26 张；**初始 a4=1（可见）**：`pgcbase`、`pgcbt02`、`pgcbt03`、`pgcbt04`、`pgcbt05`、`pgcbt06`、`pgcbt07`、`pgcpad0`、`pgcpad1`、`pgcbt01`（另外 `pgcbase`/`pgcbt01` 走 `SetEffect(1,200ms)` 淡入）。**a4=0（隐藏）**：所有 `f`（焦点）、`B`（禁用）、`L` 态和 `pgcbt00/00f`（运行时才开）。

| 资源 | 尺寸 | 头内 pos (x,y) | prio | 首帧 | 备注 |
|---|---|---|---|---|---|
| `pgcbase.t32` | 206×47 | 217,433 | 32768 | 可见 | 控制台面板（this[237]） |
| `pgcbt01.t32` / `pgcbt01f.t32` | 204×7 / 204×7 | 218,473 / 218,473 | 33024 | 01 可见(200ms 淡入) / f 隐 | 底部细条 this[238]/[239] |
| `pgcbt02.t32` / `pgcbt02f.t32` | 20×20 / 22×22 | 222,450 / 221,449 | 33024 | 02 可见 | 左 1 按钮（this[240]/[241]） |
| `pgcbt03.t32` / `pgcbt03f.t32` | 20×20 / 22×22 | 246,450 / 245,449 | 33024 | 03 可见 | 左 2 按钮（this[242]/[243]） |
| `pgcpad1.t32` / `1f` / `1L` | 37×37 / 39×39 / 37×37 | 270,434 / 269,433 / 270,434 | 33024 | 1 可见；1f/1L 隐 | **左摇杆=旋转相机**（this[258]/[259]/[260]） |
| `pgcbt04.t32` / `04f` / `04B` | 20×15 / 22×17 / 20×15 | 310,434 / 309,433 / 310,434 | 33024 | 04 可见 | this[247]/[248]/[249] |
| `pgcpad0.t32` / `0f` / `0L` / `0B` | 37×37 / 39×39 / 37×37 / 37×37 | 333,434 / 332,433 / 333,434 / 333,434 | 33024 | 0 可见；余隐 | **右摇杆=平移相机**（this[254]..[257]） |
| `pgcbt05.t32` / `05f` / `05B` | 20×15 / 22×17 / 20×15 | 310,456 / 309,455 / 310,456 | 33024 | 05 可见 | this[244]/[245]/[246] |
| `pgcbt06.t32` / `06f` | 20×20 / 22×22 | 374,450 / 373,449 | 33024 | 06 可见 | this[250]/[251] |
| `pgcbt07.t32` / `07f` | 20×21 / 22×23 | 398,450 / 397,449 | 33024 | 07 可见 | this[252]/[253] |
| `pgcbt00.t32` / `00f` | 206×8 / 206×8 | 217,472 / 217,472 | 33024 | 隐（运行时 `sub_45B290` 内按状态开关） | 动态 this[952]/[956] |

> 焦点/拖动时的更大 f 图整体外扩 1px（x-1,y-1），无居中缩放。A（头内 pos 与尺寸）。

### 2.2 时间 TimeFont（右上，`sub_44D420` @0x44D420，伪 C 53238-53393；每帧 `sub_42E920` 35949-36028）

| 资源 | 尺寸 | 位置 | prio | 说明 |
|---|---|---|---|---|
| `pgtbase.t32` | 118×18 | 486,13 | 32768 | 时间底（含「时间」与冒号、小数点底纹），ctx+68 |
| `pgtime0..9.t32` | 13×20 各 | **y=13**，7 槽 x = **529, 541, 553, 574, 586, 606, 618** | 32784 | 7 组×10 张拷贝（ctx+72..108 原件；+112.. 为 6 组拷贝；共 70 张，`Show` 每组只亮一张） |

- 槽位 x 来源：`unk_4D48B8` 处 7 个 dword（EXE 静态数据 `[529,541,553,574,586,606,618]`，下界 `dword_4D48D4`；伪 C 53323-53338），`CGMan::Move(ctx, obj, x_i, 13, 1)`；`Move(...,1)` 为**绝对**定位（DLL `sub_6208E1E0`：mode&2=0 时 `dx=x-left, dy=y-top`；mode=2 才是相对偏移）。**A**。
- 数值→槽：`ctx+352..376` 七个数（`sub_42E920` 35963-35981）：`v352=⌊t/6000⌋`(百分钟位), `v356=⌊t/600⌋`(0..9,十位分), `v360=⌊(t%600)/60⌋`, `v364=⌊(t%60)/10⌋`, `v368=t%10`, `v372=⌊frac*10⌋`, `v376=⌊(frac-v372*0.1)*100⌋`（十分位、百分位）。显示格式 `"000:00.00"` → 例 `053:12.46`（已用真图合成校验，`mock_time_zoom.png`）。`ctx+452==0` 时显示时间；`ctx+452!=0` 时显示 `pgsrc30.rat`（this+380，50 帧 rat，prio 33025）并隐藏时间（B：源/模式切换）。数字 `Show(gman, obj, (digit==value && groupEnabled) && ctx+452==0)`。
- `pgcbt01` 的 `SetEffect(1,200)` 与时间数字是首帧就有的元素（A 构造/每帧调用；首帧计时值来自 STAGE `#20`，见 docs/174）。

### 2.3 左列快捷槽 ShortCut（`sub_46E2C0` @0x46E2C0，this 大小 1552B；伪 C 75930-76040）

- 6 组槽位 i=0..5，行距 30px；图标组 7 张/槽（0/1/2 + f/B），`OpenGObj(name[100+7*i+k], 可见标志)`；`v18 = (k==0) ? this[1496+4*i] : 0` → 只有每槽的 **`pgubt{i+1}_0`** 可能初始可见（当该槽有对应单位，`this[1496+4i]`）。其余全部 0。

| 资源（i=0..5） | 尺寸 | 头内 pos | prio |
|---|---|---|---|
| `pgubt{i+1}_0.t32`（f/1/2/f/2B 同坐标） | 26×26 | (16, **291+30i**) → y=291,321,351,381,411,441 | 33024（f=33026） |
| `pgubar{i}.t32` | 10×28(i=0) / 15×28(其余) | (1, 291+30i) | 32768 |
| `pgusel.t32` | 10×18 | 42,295 | 33024（光标框 this+1456；PrimeObj 黄色框在其上层 +2） |
| `pguem{i+1}.t32`（em1/em2 拷贝到每槽） | 9×9 | 34,309 然后 `Move(...,0,30*i,2)` 相对偏移 | 33280 |
| `pgured0.rat` / `pgumax1..5.rat` | 288B / 248B rat | 50 帧，fade 0/50，prio 33121 / 33153 | 红条/爆发最大条动画（用槽组 1..5 的 pgumax，槽 0 用 pgured0） |

- 槽组 0 的 24281 偏移为空串（无 pgumax0.rat）。`pgured/pgumax` 是 `.rat`，需 fmt-rat/rt-rat-scene 或按帧播。

### 2.4 雷达 Radar（右上，`sub_46A860` 构造 @0x46A860；`sub_46B120` 显示、`sub_46B530` 滑入终点）

- 构造时只加载 CMem；**只创建 `pgrbtn0/0f`（a4=0 隐藏）**；`pgrbase/pgrbtn1/1f/pgrbtn2/2f` 到显示时才 `OpenGObjFromCMem`。显示路径：`sub_46B120` 先 `OpenGObjFromCMem(pgrbase)` 并 `Move(ctx, pgrbase, **640**, 43, 1)`（屏外）→ `SetEffect(1,200ms)` → **`sub_46B530` 73851：`Move(ctx, pgrbase, 517, 43, 1)`** 滑入到 517；隐藏（73921/73760）再 Move 回 640。→ 稳态位置 = 头内 pos。**首帧是否显示 = C**（由雷达 5164B 状态机决定；显式显示入口已证）。

| 资源 | 尺寸 | 头内 pos | prio | 说明 |
|---|---|---|---|---|
| `pgrbase.t32` | 123×127 | 517,43 | 32768 | 雷达面板（this+142，显示时滑入） |
| `pgrbtn0.t32` / `0f` | 9×122 | 631,43 | 33024 | 右边竖条按钮（this+143/144） |
| `pgrbtn1.t32` / `1f` | 8×120 | 632,44 | 33024 | 右竖条内芯（this+145/146） |
| `pgrbtn2.t32` / `2f` | 20×18 | 609,151 | 33024 | 雷达右下小按钮 |

- 雷达本体不是贴图绘制：构造时用 32 段 cos/sin(`π/16`)×100 的圆环顶点表（伪 C 73482-73514）+ `sub_43F6D0` 线精灵 @(594,133)（A 代码；具体绘制在 `sub_46B890` 后续状态，未逐行读，C）。

### 2.5 单位悬浮 HUD UnitStatus（动态；`sub_47EAA0` @0x47EAA0，伪 C 87114-87900；预载 `sub_47A6C0` 84563+）

- 由 `sub_433C80(ctx, name)` 缓存/拷贝：`ctx+612`=pguawin(#10)、`616/620/624`=pguaset0/1/2、`632/636/640`=pguaset3/4/5、`648/652/656/660/664/668`=pguact00/01/02/05/06/07（#17..22 六种动作状态；#23 pguawin? 实为 pguawin 之后 14 张全列出）。先全部 `Show(...,0)`（87312-87392），再每帧按单位状态显示。
- 定位（A 伪 C 87782-87865）：`Move(pguawin, unit+856, unit+860, 1)`；`Move(pguaset0, unit+856+unit+864, unit+860+unit+868, 1)`；`Move(pguact*, unit+856-13, unit+860-9, 1)`（this+708 对应 pguact?）；`SetPriority(…, 4*unit_slot + 32512/32513/32515/32514)`。`unit+856/860` = 单位投影屏幕坐标（`sub_433E20` 用相机高度算，docs/174 §2.5）。
- HP/EN/SP 条不是 T32：`CreatePrimeObj` 6/18 顶点三角形（黄 0xFFFFFF00、红 0xFFFF0000，this+576/580/592/596，故障 87219-87238），按 `unit+540/548/556` 与 `+844/848/852` 光环条画（docs/174 §2.5）。

| 资源 | 尺寸 | 头内 pos（仅默认，运行期 Move 覆盖） | prio |
|---|---|---|---|
| `pguawin.t32` | 57×25 | 580,454 | 33024 |
| `pguaset0..2.t32` | 20×18 | 594,390 | 32784 |
| `pguaset3..5.t32` | 20×18 | 614,390 | 32784 |
| `pguact00/01/02/05/06/07.t32` | 46×14 | 586,463 | 33040 |

### 2.6 消息窗 Message（左上；`sub_45D9B0` @0x45D9B0，伪 C 65001-65318）

- `sub_433C80(ctx, pgwin)`→this+476；`sub_433C80(ctx, pgfwin)`→this+480；构造末尾：
  `off = (flt_4EBF98 − flt_4EBFCC*0.60240966)*0.5 = (480 − 640*0.60240966)/2 = 47.23…`（浮点常量，屏宽/高由 `sub_416760` 写入 `flt_4EBFCC=640, flt_4EBF98=480`；A）
  `Move(pgwin, 0, (int)off, 2)`、`Move(pgfwin, 0, (int)off, 2)`（mode=2 → **相对偏移**）：pgwin→(92, 9+47=56)、pgfwin→(11, 8+47=55)。**A 公式 / B 首帧**（之后有滑动/淡入状态机，见 `sub_460030` 黑色淡入遮罩用 this+516/+520；this+508 是动画偏移量）。
- 4 个文本对象（`CreateTextObj`，系统字，不是 pgnum）：x=**110**，y=off+**18,33,48,63** → 65,80,95,110（第一行 18px 行距 15）。this+488/492/496/500。**文字内容来自消息表/事件**（待查）。
- `pgfred.rat`/`pgfnz.rat`（this+?，64736/64997 偏移）只在 `sub_469190`/`sub_469D00` 引用（另一 UI：脸部/台词？未读）。**首帧消息窗是否可见：C**（构造时是 `sub_433C80` 返回已打开对象，之后 Show 由消息事件驱动）。

### 2.7 首帧"确定/高置信"元素汇总（供先画的最小集）

1. `pgcbase` @217,433 206×47；`pgcbt01` @218,473 204×7（200ms 淡入）。
2. `pgcbt02` @222,450 20×20、`pgcbt03` @246,450 20×20、`pgcbt04` @310,434 20×15、`pgcbt05` @310,456 20×15、`pgcbt06` @374,450 20×20、`pgcbt07` @398,450 20×21。
3. `pgcpad1` @270,434 37×37（左，旋转）、`pgcpad0` @333,434 37×37（右，平移）。
4. `pgtbase` @486,13 118×18；`pgtime{d}` @y=13、x=529/541/553/574/586/606/618（13×20）。
5. 左列 `pgubt{1..6}_0` @16, 291+30i 26×26 + `pgubar{0..5}` @1, 291+30i（有单位的槽才亮图标；B）。
6. 消息窗 `pgfwin`@11,~56 76×76 + `pgwin`@92,~56 305×75（条件显示，C）。
7. 雷达 `pgrbase`@517,43 123×127 + 按钮（显示状态 C；显示时 x 从 640→517 滑入）。

（以上"首帧可见"依据 = 构造函数 a4 标志 A + 逐帧 Show/SetEffect 调用点 A；是否被战斗开场状态（`ctx+8852`/`ctx+452` 等）隐藏或触发流程另计，标 B/C。）

## 3. 资源解码/加载：字段与既有能力

- T32 头（`fmt-image` 已实现，`crates/fmt-image/src/header.rs`）：`0x00 magic "T32 "`、`0x04 status`、`0x08 priority`、`0x0C i32 posX`、`0x10 i32 posY`、`0x14 u32 w`、`0x18 u32 h`、`0x1C u32 parts`、`0x20 u32[parts]` 块偏移；块头 `x,y,w,h` + 像素（BGRA8888，pitch=(w*4+3)&~3）。TBM：`0x20 colorBits(24)`、`0x24 reserved`、`0x28 u32[parts]`；24bpp BGR，pitch=(w*3+3)&~3。**A**（fmt-image 注释 + `tools/probe_icons.py::decode_t32` 实测；本次 Python 合成图正常）。
- 仓库已有：`crates/fmt-image::decode()`（T32/TBM→`Surface{width,height,pixels RGBA8}`）；`crates/fmt-slg::ui::UiTable::parse()`（SLGF_32/RMenu32：段→键→字符串，已有单测）；`crates/fmt-tan`（`.tan` 多帧，Stretch）、`crates/fmt-rat`/`rt-rat-scene`（`pgured/pgumax` 的 rat）；`apps/desktop/src/modes/adv/cursor.rs` 有读 SLGF_32 Cursor 并解码 T32 的现成范例。**无需新写 t32/tbm 解码器**。
- 现状：`apps/desktop/src/modes/slg/render.rs` 的 M1 占位 HUD 走 `fmt_font::render::Canvas`（640×480 预乘 RGBA）→ `scene.rs::sprites_with_sink_mode` 用 `unpremultiply` 成一张 `fmt_image::Surface` → `SlgTextureSink::slg_upload` → 单个 `SpriteDraw::new(tex,0,0)`（真实 3D 时只提交这一张透明叠层）。`rt-gfx::window::SpriteDraw` 支持 `x,y,size,uv,alpha,additive`（可多精灵）。**缺口**：SlgScene 只有 1 张 2D 画布纹理/1 个 Sprite；没有把 HUD 资源解码后贴入 Canvas 的 blit；没有多纹理/逐层路径。

## 4. 输入映射（A：伪 C + 常量；`sub_417A60` 0x417A60，18622-18831）

入口：`sub_417A60(this)`（`this` = 主 app 对象；SLG ctx = `this+20` dword = +0x50 字节）。`this[3720]` 非 0 才处理；`v3 = this[3721]` 为键码（VK）；`this+20` 为 ctx。`this[14]` = 修饰位（VK 16 Shift 置 1；B：组合键修饰）。共同前提：`this[137]==0`（某模态）且 `sub_43BF70(this+20)` 为真（选中单位/对象的有效状态，C）。

| 键（VK） | 调用 | 动作（证据级别） |
|---|---|---|
| **C (67)** | `sub_42DA20(0)` | **切换 cam1↔cam2**：翻 `ctx+7816`，更新 `ctx+10552` 当前相机；`ctx+8852`（`ctx[2213]`）非 0 时锁住（A；docs/182 §5.2） |
| ↑(38)/↓(40)/←(37)/→(39) | `sub_44FC50/44FA40/44FAF0/44FBA0` | 默认**旋转相机** `sub_44E6B0(dx,dy)`：↑(0,+32)、↓(0,-32)、←(+32,0)、→(-32,0)；`pitch(cam+412)+=dy*0.005` 且 `|pitch|<0.4π`；`yaw(cam+416)+=dx*0.005` 对 2π 取模。若有选中单位（`ctx[3078/3079]` 单位 `+788`）→ `sub_468E30(unit)`（单位 HUD 坐标/闪烁）；若有另一选中（`+1712`）→ `sub_467130/467240`（单位 HUD 标记）；均非相机。前提 `ctx[2214]==0`（A） |
| Numpad 2/4/6/8 (98/100/102/104) | `sub_44FD00/44FD90/44FE20/44FEB0` | 默认**平移相机** `sub_44E2F0(dx,dy)`：2→(0,+32)、4→(+32,0)、6→(-32,0)、8→(0,-32)（移动 ringB 对焦点；A）。选中单位时走 `sub_467130/468E30` 同分支 |
| Numpad + (107) / − (109) | `sub_44E080(-96.0)` / `sub_44E080(+96.0)` | **缩放**：`cam[0x90] += cam[0x90]*a*0.001`，夹 `[cam+0x94, cam+0x98]`（A） |
| **Space (32)** | `sub_44F950(ctx)` | **对焦选中单位 / 清除对焦**：`sub_434540(ctx, unit, …)`；无选中则 `sub_434540(ctx,0,0,0,1)`；`ctx[2213]` 非 0 不处理（A） |
| **Enter (13)** | `sub_450240(ctx)` | 选中单位 `+1712` → `sub_467350(unit)`（单位 HUD 标记）；选中单位 `+788` → `sub_468F00(unit)`；否则 `ctx[3183]++`（上限 2；`ctx[278]`/`ctx[3183]==1` 被单位 Update 读取，语义 **C**） |
| **Esc (27)** | `sub_450180(ctx)` | 若返回 0 → 写请求槽 `app+796 = {16,3,1,0}` 退出 SLG（模式 16/type 3；**B**：退出战斗/返回上级）；返回 1 时由 `sub_450180` 内部（`ctx[172]&0x100` 命中对象 vtable+60 / `ctx[2213]` 时 `sub_45E810`）处理（C） |
| PageUp (33) / PageDown (34) | `sub_44F1A0(ctx)` / `sub_44E9E0(ctx)` | 各 400 行状态机，**待查**（疑选中列表/上下单位/翻页） |
| Home (36) / End (35) | `sub_43B720(0,0)`→`sub_43DB10(ctx[1954],0)` / `(1,0)`→`sub_43D960(ctx[1954],0)` | 相机/视图状态函数（**待查**；`ctx[1954]`=cam2 标志，`ctx[2638]`=当前相机） |
| **0..5 (48..53)** | `sub_44E860(0..5)` | 选中 AW 槽 `ctx+12184+8*n` 的单位（先查 `ctx+12184` 令牌表，`sub_43BEF0`/`sub_434540` 对焦；A） |
| H(72)/M(77)/A(65)/F(70)/G(71)/S(83)/R(82) | `sub_44FF40(cmd)` | 下达指令 cmd：**H=1(待机)/Shift+H=11；M=2(移动)/Shift+M=12；A=3(攻击)/Shift+A=13；F=4(必杀)；G=5(护卫)/Shift+G=15；S=6(补给)/Shift+S=16；R=7(修理)**（`this[14]` 决定 alt）。11..16 的中文语义：11=待机(同0)、12/13 任务对象 `sub_4890C0`/`sub_487370` **C**、15=同5、16→内部15=补给（docs/174 §4.1-4.2） |
| I(73) / O(79) | `sub_44FF40(9)` / `sub_44FF40(10)` | 9=命令环/详细信息（`sub_465BE0`）、10=打开 RMenu（`sub_4686C0`）（docs/174 §4.5；B 名称） |
| W(87) | `sub_43BAB0(ctx)` | 选中单位（`ctx[3078/3083]` 句柄，`+592` 非 0）→ 置 `unit+5152=1`（单位指令标志；语义 **C**） |
| P(80) / Pause(19) | （内联） | `ctx[2234]==0` 时 `ctx[133] = ctx[134] & (ctx[133]==0)`（开关某状态，**C**） |
| Shift(16) | 内联 | `this[14]=1`（修饰位；B） |
| F2..F8 (113..119) | `sub_4503B0(n,1)` 经 `sub_4641A0(n,1)` | F2: 翻 `ctx[3193]` 后 1/0；F3: `sub_450320(ctx)` ? 2:3；F4: `!ctx[1974]` 时 `sub_450370` ? 4:5；F5: `ctx[1732]=(+1)%3` → 6/7/8；F6: `sub_43BA50` ? 9:10；F7: `sub_43B770(ctx,1)` ? 11:12；F8: `sub_43BF50` ? 13:14。**动作本体在 `sub_4641A0`，待查**（疑视角/显示模式/摄像机预设）。A 为分派，C 为语义 |

**鼠标（A：`sub_45B290` 64546-64700 / 63873-63903）**
- 每帧 `CGMan::PtCanClick(gman, ctx+484)`（ctx+484 为当前鼠标坐标 POINT）得到悬浮对象 `v146`；`this+1280` 记上一帧对象。
- 悬停 **`pgcpad1` 组**（this+1032/1036/1040 = pgcpad1/1f/1L）→ `this+1224=1`；按住（`this+1236` 按下态且 `this+1188==0`）→ `this+1240=1`、记录光标 `this+1256/1260` 并把系统光标居中；每帧用增量 `this+1264/1268` 直接改相机：`pitch += dy*0.005`（|pitch|<0.4π）、`yaw += dx*0.005` mod 2π → **旋转相机**。
- 悬停 **`pgcpad0` 组**（this+1016/1020/1024 = pgcpad0/0f/0L）→ `this+1220=1`；拖动结束/每帧 `sub_44E2F0(ctx, dx, -dy)` → **平移相机**。
- 松开/结束（1248 消退）用 `SetCursorPos(ClientToScreen(1256,1260))` 还原光标（窗口外框偏移 16/24 在 `sub_434410` 里换算）。
- `pgcbt02..07` 等按钮点击后的动作在 `sub_45B290` 状态机（`v146==this+968/972/988/992/996/…` 分支）——**待查**（首版不接）。滚轮缩放：未在 `sub_417A60` 见 VK，可能由 `OnMouseWheel` 走 CGMan 队列——**待查**。

## 5. 最小可落地实现路径（给 lead）

1. **数据**：`SlgScene::start` 已有 `Assets`，用 `assets.read("SLGF_32.tbl")` + `fmt_slg::ui::UiTable::parse` 拿 `[Console] [TimeFont] [ShortCut] [Radar] [Message] [UnitStatus] …` 的 `(段,key)→名字`；路径前缀用段 #1（`Dat\gadat032.pak+`）。与本次 Python 表一致即可回归。
2. **解码**：`fmt_image::decode(payload)` 得 RGBA `Surface`（直通 alpha）；T32 头 pos 直接用 `fmt_image` 解析结果或读 `payload[0x0C..0x1C]`（若 `Surface` 未暴露 pos）。`gadat032` 资源通过现有 `Assets` 读取。
3. **先 CPU blit 到现有 HUD 画布（改动最小）**：`render.rs::build_overlay` 在透明 Canvas 上按 §2.7 顺序：`pgcbase`(217,433) → `pgcbt01..07`、`pgcpad0/1` → `pgtbase`(486,13)+7 个 `pgtime` 数字（x 表、y=13，显示格式 `000:00.00`）→ 左列 `pgubt{i}_0`+`pgubar` →（条件）`pgfwin/pgwin`、`pgrbase`+按钮。把 `Surface` 按 alpha 预乘后 `alpha_over` 到 Canvas（Canvas 是预乘 RGBA，见 `render.rs` 顶部 unpremultiply 注释）。整个 640×480 纹理上传路径不变，真实 3D 半透明叠层自然露出背景。**优先只画 §2.7 的 1-5（确定项），别画 `pubase`/`pibase`**。
4. **层序**：按 T32 头 priority 升序（32768 底 → 32784 pgtime → 33024 按钮/pgubt/unit → 33280 pguem → 33792 pgnum），同 prio 稳定序；f/B/L 态是同位置替换（f 图普遍比常态大 1~2px、左上 -1；不要缩放原图）。
5. **动画/条件**：`pgcbt01` 200ms 淡入；`pgred/pgumax` 与 `pgfred/pgfnz` 为 `.rat`；`pgcbt00`、焦点态 f、`UnitStatus pguaset/pguact`、`pguem/pgusel` 第二期接；状态读取 `ctx+452`、`ctx+7816`（cam2）等见 §2。
6. **输入**：先把已证实的接上：`C` 切 cam1/cam2（复用 docs/182 的 cam 公式）、方向键旋转 `sub_44E6B0`（↑/↓ pitch ±32、←/→ yaw ±32）、小键盘 2/4/6/8 平移 `sub_44E2F0`、小键盘 ± 缩放 `sub_44E080`、Space 对焦、0..5 选 AW、H/M/A/F/G/S/R/I/O 指令码。鼠标拖动先可只做"悬停 pgcpad0/1 + 左键拖动"两路。不要接 Enter=占位"全军攻击"（原版 Enter 是单位/UI 确认分支，非简单开打）。
7. **缺口/待查（C）**：`pgcbt02..07` 点击动作语义、F2..F8 的 `sub_4641A0`、PgUp/PgDn/Home/End、`W`/`P`、`ctx[3183]`；雷达/消息窗/UnitStatus 的首帧显隐与完整状态机；`MachineInfo`/`MapInfo` 两整屏页的按钮与显示条件；`BossMarker pgmbos/pgmpnt`（`sub_47EAA0` 87202 引用，世界→屏投影位置未读）；`Cursor` 段（pcsr00..04 指针，可用 adv/cursor.rs 已有实现）；`RMenu` 53 条（`sub_46D800`/`sub_465BE0`，非首帧）；鼠标滚轮；`status` 位语义（仅按 `&0xD02` 进对象 flags，未逐位解）；`T32` 头 pos 对 `pgcbt00`/动态拷贝是否被 `Move(mode 1)` 覆盖。
8. **证据边界**：所有坐标/尺寸/优先级 = A（资源头）+ A（构造函数 Move/Open 实参）；"首帧一定可见" = A（a4 标志/构造调用点）→ 仍以实机截图对照为准（本次未开原版窗口，只做了资源合成 mock）。`mock_hud.png` 为头内坐标合成参考，不是原版运行截图。

## 6. 复现产物（`_tmp/hud-rev/`）

- `inv.py` → `slgf32_inventory.json`、`slgf32_assets.tsv`（282 记录 + 256 资源头/rat 头）
- `map_offsets.py` → `hud_offsets.json`（池偏移→段/键/资源名；引用点见脚本输出）
- `compose.py` → `pubase.png`、`pibase_t32.png`、`mock_hud.png`、`mock_console.png`、`mock_time_zoom.png`、`pgwin_t32.png`、`pgfwin_t32.png`、`pgrbase_t32.png`
- `va.py` / `vt.py`（PE 读 vtable / 常量）
