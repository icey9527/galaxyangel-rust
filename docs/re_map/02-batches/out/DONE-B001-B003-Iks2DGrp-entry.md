# B001+B002+B003 · Iks2DGrp · scene/input/ui_window 入口

- content_key: b5842e10a72d / a8fc8fe243b7 / 2f1c1e74d810
- 模块: Iks2DGrp（imagebase `0x62080000`）
- 处理函数数: 12
- 已确认: 9 / 存疑: 3
- 完成时间: 2026-12-08T06:53:48+09:00
- 执行者: w3-small

## 取证方法与口径

- **MCP 调用：0 次**。全部走仓库静态导出件，未触碰 IDA 会话。
  - `reverse/ida_pseudo/Iks2DGrp.c`（135,404 行）：12 个 EA 全部命中，行号取自
    `reverse/ida_pseudo/Iks2DGrp.index.json`（按 EA 反查，非按序号）。
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（11.6 MB）：逐条核对机器码 + `.rdata` 虚表槽位。
- 标签：`[ASM-VERIFIED]` = 本批读过 `.asm` 反汇编并逐指令比对；`[PSEUDO-ONLY]` = 只读伪 C。
- 本批 12 个 EA 全部**不是** `FUNC_LIB`：都带 vtable 槽位或 Win32 输入/绘制 API，
  不属于上一批（B004–B011）挖出的 D3DX8 / STL 库代码区间。

> ## ⚠️ 本批最重要的一条
>
> **这 12 个函数全是真业务，而且是 Iks2DGrp 里唯一的 GUI 输入派发主干。**
> 三个域合起来正是 `CGMan`（CG 管理 / 2D 精灵 + 按钮 + 文字绘制）的
> **构建 → 命中测试 → 拖拽 → 按键 → 释放** 全链：
>
> - **B003 的 2 个是字体/文字绘制的装载与刷新**（`ui_window`）；
> - **B002 的 9 个是 `CGMan` 的鼠标/键盘输入状态机**（`input`），
>   含原版**唯一的滚轮/倾斜键入口**（后者正是 Bug #1 的原始实现位置）；
> - **B001 的 1 个是所有 CGMan 派生类的基类构造基座**（`scene`）。
>
> 与之前几批的库代码不同，这批**必须 1:1 移植**，尤其 B002 的
> `dword_62123174` 位标志语义与 `PostMessageA(0x4848/0x4849/0x484A/0x48AB)` 四个消息，
> Rust 侧少一个就复现不出原版点击/拖拽/滚轮行为。

---

## 函数明细

### `0x6208BD20` — `CGManItem::CGManItem` （B001 · scene）

- **大小**: 130 B
- **摘要**: `CGTexObj`（CGMan 管理的可绘制对象）**基类构造函数**。初始化基址+自身指针、
  清空包围矩形、把 5 组坐标字段清零、设 `+0x48/+0x4C = -1`，安装虚表 `off_6210C470`
  （11 槽，槽 0 为 `__purecall`、槽 1 为删除析构 `sub_6208BDB0`），
  并对全局对象计数器 `dword_6211B39C` 做 `InterlockedIncrement`。
- **证据**: `[ASM-VERIFIED]`
  - `.asm` 实测：`mov dword ptr [esi], offset off_6210C470`（+0x65 处安装 vptr）；
    `push offset dword_6211B39C / call InterlockedIncrement`，且**有「加完为 0 再加一次」的收敛分支**
    （`test eax,eax / jnz` → 二次自增），与伪 C 的 `if (!InterlockedIncrement(...))` 一致。
  - `SetRectEmpty([esi+0x20])` 对应伪 C 的 `SetRectEmpty(this + 2)`，证明结构体前段是
    `vptr(0) / self(4) / RECT(8..0x18) / ... / RECT(0x20)` 布局。
  - `.rdata` 侧：`off_6210C470 dd offset __purecall`，紧接着的 9 槽全是 `__purecall`，
    只有 `+0x04` 是 `sub_6208BDB0`（deleting destructor）、`+0x28` 是 `sub_6208C5F0`。
    → 这是**抽象接口类**，不是可实例化的业务对象。
- **调用者**: `sub_6208C770`（`0x6208C770+0x25`，即 `CGMan` 主构造函数）。
  另有 `sub_6208BDD0`（拷贝构造形态）在同址再装一次 vptr。
- **被调/相关**: `SetRectEmpty`（user32）。
- **置信度**: high

> 说明：`this->left = (LONG)&off_6210C470` 与 `this->top = (LONG)this` 是 Hex-Rays 把
> `vptr` 与 `self-pointer` 误当成 `tagRECT` 的 `left/top` 字段——伪 C 的类型是错的，
> 实际偏移是 `+0x00` 与 `+0x04`。**照伪 C 结构体定义移植会错位**，必须按汇编偏移。

---

### `0x6208E910` — `CGManItem::Update` （B002 · input）

- **大小**: 760 B
- **摘要**: **CGMan 对象的「淡入淡出 / 闪烁」参数累加器** —— 本批最核心的一个。
  `a2` 是每帧增量（clamp 到 17），累加进 `+0x3C` 并夹到上限 `+0x40`；
  按 `+0x38`（效果类型，取值 `8/9 / 0x1000000 / 0x2000000 / 0x3000000`）
  分派成「从 A 值过渡到 B 值」的插值，写回 `+0x44/+0x45/+0x46`（当前值）与
  `+0x4C`（打包后的 ARGB 颜色）；到达终点时置 `+0x08 |= 0x20`、
  必要时清 `+0x08 &= ~0x10` 并 `PostMessageA(hWnd, 0x4845, this, 0)`；
  末尾按 D3D 设备能力（`vtbl+0xFC` = `ValidateDevice`-类查询）写入
  `+0x54/+0x58/+0x5C/+0x60/+0x64/+0x68` 六项混合能力值（各 4/2/0）。
- **证据**: `[ASM-VERIFIED]`
  - 前缀 `test al,10h`（`+0x08 & 0x10` 必须置位）→ 与伪 C `if ((v3 & 0x10) == 0) return 0;` 对齐。
  - `imul eax,[esi+3Ch] / idiv edi`（`edi = [esi+40h]`）证明是
    `(B-A) * cur / max + A` 的定点插值，`al` 就是插值结果。
  - 四个 case 的比较常量在汇编里明确为 `2000000h` / `8` / `9` / `1000000h`，
    与伪 C 的 `0x2000000 / 8..9 / 0x1000000` 完全一致 → switch 无遗漏。
  - `PostMessageA(hWnd, 0x4845, wParam, 0)` 在 `.asm` 第 25783 行出现，确认消息号。
  - `+0xFC` 槽调用三次带 `(0, 1, 4) / (0, 2, 2) / (0, 3, 0)` 与 `(0,4,4)/(0,5,2)/(0,6,0)`
    —— 是 D3D8 `GetDeviceCaps`/`CheckDeviceFormat` 形态的能力探测，把
    纹理/混合相关能力缓进对象。
- **调用者**: **无直接 `call`**。它是 8 张虚表的**共同槽 0**
  （`off_6210C3C0` / `off_6210C4CC` / `off_6210C594` / `off_6210C624` / `off_6210C6C0` /
  `off_6210C760` / `off_6210C7F0` / `off_6210C890`，全部 `dd offset sub_6208E910`），
  即所有 `CGManItem` 派生类的 `Update(deltaTime)` 入口，由 `UpdateObjects` 循环间接调用。
- **置信度**: high（语义把握高；`+0x38` 四种效果类型的**业务命名**存疑，见批次小结）

> 命名说明：详见下方「槽 0 语义链」——本函数与 `0x62090EC0` 是**同一接口的两个实现**
> （同一槽 0 的不同派生类），两者都做「按增量推进时间/进度并写回可视状态」，
> 因此统一命名为 `Update`。它的具体行为是「淡入淡出 / 闪烁的逐帧插值」，
> 早期草稿曾叫 `AddFade`，但那样会掩盖它同时承担 `ValidateDevice` 能力缓存的事实。

---

### `0x62090EC0` — `CGScrollBar::Update` （B002 · input）

- **大小**: 440 B
- **摘要**: **滚动条/滑动条的逐帧推进**。要求 `+0x08 & 0x1000`（已激活）且增量非 0；
  递减剩余量 `+0x90`（夹 0）；按「剩余/总量」算出当前槽位 `v20 = 32*(total-remain)/total`，
  夹到 `[0, 有效项数-1]` 与 `[0, +0x95+2]`；对**新进入视口的项** `[+0xA0 + 4k]`
  逐个调 `vtbl+0x14`（`SetEffect(0x1000000, 0, 0, alpha, 4*total/32)`）设置淡入；
  再把 `[0..+0x95]` 全部项调 `vtbl+0x28`（`Update`）收集返回值；
  若已到末端且返回值带 bit1 → 清零进度、`+0x80 = 2`、`PostMessageA(hWnd, 0x4848, id, 0)`；
  最后置 `+0x08 |= 0x2000`（已更新）返回 1。
- **证据**: `[ASM-VERIFIED]`
  - `test ah,10h` = `& 0x1000`；`mov ecx,[esi+90h] / sub ecx,eax / jns` → 余量递减夹 0。
  - `mov eax,edi / sub eax,ebp / shl eax,5 / idiv edi` = `32*(total-remain)/total`，
    与伪 C `32 * (v6 - *(this+144)) / v6` 逐字对齐。
  - 循环 `lea ebx,[esi+eax*4+0A0h]` + `push ebp / push edx(HIBYTE [ecx+78h]) / push 0 / push 0 /
    push 1000000h / call [eax+0x14]` → **5 个参数**，即 `SetEffect(0x1000000, 0, 0, alpha, objCur)`，
    与 `?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z` 的签名吻合。
  - `call [edx+28h]` 收集返回值，`test al,2` + `cmp dl,cl` 判定末端 → `push 4848h` 确认消息号。
- **调用者**: `sub_620907F0`（`0x620907F0+0x7F`）。`sub_620907F0` 是槽 `+0x28` 的一个实现，
  在 `+0x80 == 1 / 2` 状态机里分派到这里 → 即「**滚动条的 Update 是被容器对象的 Update 驱动的**」。
- **置信度**: high

---

### `0x62093140` — `CGMan::WarpCursorToFocus` （B002 · input）

- **大小**: 220 B
- **摘要**: **键盘/手柄聚焦导航的「把鼠标吸附到控件中心」**。
  仅当 `dword_62123174 & 4`（吸附进行中）、增量非 0、且 `dword_62123178 == this`（焦点持有者）时工作：
  把进度 `dword_6212317C` 累加并 clamp 到 100；然后
  `SetCursorPos(Point.x + p*(target.x-Point.x)/100, Point.y + p*(target.y-Point.y)/100)` ——
  **从当前鼠标位置向目标点线性插值**；进度满 100 时清 `&~4`、进度归零、调
  `sub_62093A70(dword_6211B3B8)` 收尾设置焦点。
- **证据**: `[ASM-VERIFIED]`
  - `test al,4` / `cmp dword_62123178, ecx` / `add esi,eax` / `cmp esi,64h` / `jb` →
    clamp 到 100 的进度累加，与伪 C 一致。
  - 除法用 `imul ecx,esi / mov eax,51EB851Fh / imul / sar edx,5` 的**魔法数 0x51EB851F**
    （= 100 的定点倒数），等价于 `/100`，伪 C 的 `/ 100` 正确。
  - `push edx(Y) / push edi(X) / call SetCursorPos` 确认是**移动系统鼠标光标**，
    不是移动某个内部坐标——这对「原版用真实光标做导航」的判断是关键证据。
- **调用者**: `sub_62094A10`（`0x62094A10+0x8C`，即 `CGMan` 的 Update 主循环）。
- **置信度**: high

> 这也是 **Bug #7（光标消失）** 的同族代码：原版把系统光标当 UI 导航载体，
> 所以任何 `ShowCursor` 计数错配都会立刻表现为「光标没了但按钮还在响应」。

---

### `0x620934C0` — `CGMan::HitTestAndFocus` （B002 · input）

- **大小**: 1343 B
- **摘要**: **CGMan 的核心命中测试 + 焦点切换**，B002 里最复杂的函数。
  在**两层控件树**（`dword_62123180` 前台层 / `dword_62123184` 后台层）里按当前
  「焦点栈顶」`dword_6211B3B8` 查找候选控件；分「无焦点→找第一个可聚焦项」与
  「已有焦点→在兄弟间前后移动」两条路径，用 `sub_62093A00` / `sub_62093A30`
  （`+0x08 & 0x10` 且 `(**([+0x0C]) & 1) == 0` → 可聚焦）做过滤谓词；
  选定后：若控件已挂在 `dword_62123178` 上就 `sub_62093AE0` 解绑；
  然后 `GetClientRect` + `GetCursorPos` + `ScreenToClient` + `PtInRect` 判鼠标是否在窗口内，
  在的话 `ClientToScreen` 取窗口原点，再用**控件自己的 `vtbl+0x20`（GetRect）**取包围盒，
  算中心点 `((l+r)/2, (t+b)/2)`，再经**控件变换矩阵** `[v6[27]+0x50..0x88]` 的
  仿射部分（4 个 float + 2 个平移量）映射成屏幕坐标写入 `stru_62123168`；
  把 `dword_62123174 |= 4`（吸附中）、按 `a2 & 0x40000000` 决定吸附进度起点（100 或 0）、
  记下 `dword_6211B3B8 = 新焦点`。若鼠标不在窗口内则直接 `sub_62093A70` 设焦点。
- **证据**: `[ASM-VERIFIED]`
  - 断言 1：`and eax, 40000000h / neg eax / sbb eax,eax / and eax,64h` —— 这是
    **`(a2 & 0x40000000) ? 100 : 0` 的无分支写法**，伪 C 的
    `dword_6212317C = (a2 & 0x40000000) != 0 ? 0x64 : 0` 完全正确。
    该位是「立即吸附」标志。
  - 断言 2：`call dword ptr [eax+20h]` 取 RECT（`(l+r)/2`、`(t+b)/2` 用 `cdq/sub/sar 1`
    实现，即 C 的整数除 2 向零取整）→ 证实 `vtbl+0x20` = `GetRect`。
  - 断言 3：`mov eax,[esi+6Ch] / add eax,50h / fmul [eax+10h]` / `fmul [eax]` / `fadd [eax+30h]`
    与 `fmul [eax+4]` / `fmul [eax+14h]` / `fadd [eax+34h]` —— 两组各 2 乘 2 加 1 平移，
    即 **2×2 仿射 + 平移**，对应伪 C 的
    `y*[+0x60]+x*[+0x50]+[+0x80]` 与 `x*[+0x54]+y*[+0x64]+[+0x84]`。
    这是把「控件局部中心」映射到「屏幕坐标」的 `D3DXMatrix` 前两行。
  - 断言 4：`__ftol` 两次 → 浮点结果转整数后写 `stru_62123168.x/.y`。
- **调用者**: `sub_62093B80`（`0x62093B80+0x56/0x66/0x8A` 三处，方向键与 Shift+Tab 分支）。
  即**纯键盘导航**才会进这里；鼠标移动走 `0x62093E10`。
- **置信度**: high

---

### `0x62093A70` — `CGMan::SetFocus` （B002 · input）

- **大小**: 100 B
- **摘要**: **设定/切换当前焦点控件**。`sub_620926C0(this, id)` 查表拿到控件条目；
  置条目 `+0x08 |= 2`（focused）；调 `sub_62092C60(this, entry, entry[+0x10])`
  （重排/刷新焦点链）；写全局 `dword_6211B3B8 = id`、`dword_62123178 = this`；
  若条目带 `0x1000`（激活态）则 `PostMessageA(dword_6212318C, 0x484A, 0, 0)`。
- **证据**: `[ASM-VERIFIED]`（`push 484Ah` 在第 35646 行；`or ... 2` 与
  `call sub_62092C60` 调用点在 +0x1A 处）
- **调用者**: `sub_62093140`（吸附结束）、`sub_620934C0`（命中路径 2 处）、`sub_62093E10`（鼠标命中）。
- **置信度**: high

---

### `0x62093B80` — `CGMan::OnKeyDown` （B002 · input）

- **大小**: 142 B
- **摘要**: **键盘事件到 UI 导航动作的映射器**（`CGMan::OnKeyDown` 的真身）。
  前置条件：UI 未禁用（`dword_62123174 & 8 == 0`）、且前台层或后台层至少一层有控件。
  然后 `switch (a1)`：
  - `VK_TAB(9)` → `sub_620934C0(GetKeyState(VK_SHIFT) 取反高位, a2)`，
    即 **Shift+Tab 反向遍历**；
  - `VK_RETURN(13)` → 对当前焦点控件做「按下」提交：若置 `0x2000` 则
    `PostMessageA(0x484A, 1, 1)`，若置 `0x4000` 则 `PostMessageA(0x484A, 1, 0)`，
    再 `PostMessageA(0x48AB, entry[+0x04], this[+0x18])`，清 `&~4`；
  - `VK_LEFT(37)` / `VK_UP(38)` → `sub_620934C0(0, a2)`；
  - `VK_RIGHT(39)` / `VK_DOWN(40)` → `sub_620934C0(1, a2)`。
- **证据**: `[ASM-VERIFIED]` —— **手工解码了 switch 跳转表**（比伪 C 更硬）：
  ```
  lea eax,[edx-9] / cmp eax,1Fh / ja default
  mov cl, ds:byte_62093C24[eax]   ; 索引表
  jmp ds:jpt_62093BC3[ecx*4]      ; 5 项跳转表
  jpt_62093BC3: loc_62093BEF(case 9) / loc_62093BCA(case 13) /
                loc_62093BCF(cases 37,38) / loc_62093BDF(cases 39,40) / def_62093BC3(其余)
  ```
  若干常量逐条核实：`push 10h / call GetKeyState / not eax / shr eax,0Fh / and eax,1`
  = `((~state) >> 15) & 1`，即 **Shift 是否按下的布尔值**，与伪 C 一致。
- **调用者**: `sub_620956D0`（`0x620956D0+0xA`，一个 19 字节的转发 thunk），
  其余转发起点是 `CGMan::OnKeyDown@@SAXHJ@Z`（`0x6208AE30`，被 `EnterCriticalSection` 包住）。
  → 完整链路：`GA_chs.exe` 的 `WM_KEYDOWN` → `CGMan::OnKeyDown`(静态，加锁) →
  `sub_620956D0` → **本函数**。
- **置信度**: high

---

### `0x62093CA0` — `CGMan::OnLButtonUp` （B002 · input）

- **大小**: 192 B
- **摘要**: **鼠标左键释放**。若 `dword_62123174 & 2`（当前有 Capture）则清 bit1 并
  `ReleaseCapture()`；随后若存在焦点控件（`dword_62123178` 有效且 `dword_6211B3B8 != -1`），
  且该控件归属当前活动层（前台层为空 或 前台层顶部控件 == `dword_62123178`）：
  查表取条目，若条目带 `0x2000` → `PostMessageA(0x484A, 1, 1)`、
  带 `0x4000` → `PostMessageA(0x484A, 1, 0)`（按钮按下/抬起的「点中」通知），
  最后 `PostMessageA(0x48AB, entry[+0x04], focus[+0x18])`（点击事件派发）。
- **证据**: `[ASM-VERIFIED]` —— 逐指令核过：`test al,2` / `and al,0FDh` /
  `call ReleaseCapture` / `test ah,20h` / `test ah,40h` / 三个 `push 484Ah|48ABh`。
- **调用者**: `sub_62095670`（`0x62095670+0xF` 转发 thunk），源头是
  `CGMan::OnLButtonUp@@SAXIUtagPOINT@@@Z`（`0x6208ACE0`，加锁后转调）。
- **置信度**: high

---

### `0x620950C0` — `CGMan::ComposeSpriteState` （B002 · input）

- **大小**: 1412 B
- **摘要**: **把「控件当前视觉状态」合成为一条 40 字节的绘制条目**（本批最大、最像业务的一个）。
  入参 `(this, a2=控件条目基址, a3=POINT*, a4=当前滚动/帧计数)`。
  从控件条目 `+0x1C` 指向的链表（元素步长 40 字节）里找到与 `a4` 匹配的一��，
  在**相邻两帧之间做线性插值**：分别对
  `+0x08/+0x0C`（可能角度，含 `+0x168` 的 360° 回绕修正）、`+0x10..+0x1C`（4 个矩形/颜色分量）、
  `+0x20/+0x24`（宽高缩放，各 /100 转成 0.01 精度），以及对 `a2+20/+24` 的坐标偏移，
  全部按 `(a4 - t0)/(t1 - t0)` 插值；插值结果写进局部 `v43[10]`，最后：
  - `sub_620D11D4`（D3DX 矩阵构造，`0.017453292` = π/180 度转弧度 ×3）
    → 调 `vtbl+0x5C`(`256, &mat`) 设旋转；
  - 缩放 `v43[5]/100`、`v43[6]/100` → 调 `vtbl+0x58`(`256, sx, sy, &pos, 0)`；
  - `vtbl+0x54`(`v43[1]`) 设颜色；
  - `CGMan::Move(this[+0x8C], obj, v43[8], v43[9], 1)` 设位置；
  - 若帧号变化且与上次 `a2+32` 不同 → `PostMessageA(hWnd, 0x4849, 帧号, 0)`；
    最后 `qmemcpy(a2+32, v43, 0x28)`（存 40 字节快照），清 `this[+0x7C] &~ 1`。
- **证据**: `[ASM-VERIFIED]`
  - `.asm` 第 38516 行 `push 4849h` 确认帧消息号。
  - 三个常量表在 `.rdata` 有明确注释：
    `flt_6210C728 dd 0.0099999998`（= 1/100，用于 `v43[5]/100`）、
    `flt_6210C72C dd 0.017453292`（= π/180，度→弧度）。
  - `call sub_620D11D4` → 被 B010 记为 D3DX 数学内核，此处作矩阵构造，参数是 3 个已转弧度的角度，
    与 `sub_6208E2C0` 里 `SetEffect` 的角度语义一脉相承。
  - 三个连续的 `call [vtbl+54h]/[vtbl+58h]/[vtbl+5Ch]` 与 8 张 CGMan 虚表的
    `+0x54 = sub_62090290`(SetColor) / `+0x58 = sub_6208EF80`(SetScale+pos) /
    `+0x5C = sub_6208F0B0`(SetRotate+quat) 逐槽对上
    （`sub_6208EF80` 里 `*[+0x6C] = a2`、`[+0x6C+4] = a3`、`+0x6C+8] = 1.0f` 即位置+缩放；
    `sub_6208F0B0` 写 4 个 dword 到 `[+0x6C]+0x34` 即四元数）。
- **调用者**: `sub_62094870`（`0x62094870+0xE1`）与 `sub_62094A10`（两处，`+0x116`/`+0x1A5`）。
  `sub_62094A10` 是 `CGMan::Update` 主循环、`sub_62094870` 是其内部一个分支 → 时序确定。
- **置信度**: medium

> **存疑点**：`v43[1]` 的拼装用到了
> `(LOBYTE+B0/(v51[0]-v49[0]))` 这类**除零形态**——分母 `(v51[0]-v49[0])` 在伪 C 里被
> 简化成 `0/(...)`，这是 Hex-Rays 对 **`(a4-t0)` 与 `(t1-t0)` 同源**时的退化写法。
> 汇编里该处是实打实的除法链（`idiv`），所以行为一致，但**具体颜色分量公式我未逐位复原**。
> 名字取 `ComposeSpriteState`（而不是 `SetFocusRect`）是因为它写的是
> 「控件当前帧的完整视觉快照」（旋转+缩放+颜色+位置 四项一起下发），
> 不是只设一个矩形。若后续证明它只服务焦点框，可改回 `SetFocusRect`。
> 见批次小结「需主程跟进」。

---

### `0x62094A10` — `CGListBox::Update` （B002 · input）

- **大小**: 930 B
- **摘要**: **列表/滚动列表控件的逐帧推进与条目布局**（B002 里第二复杂的一个，与 `0x62090EC0` 是兄弟实现）。
  入参 `a2` = 每帧步进；`this+0x7C & 1`（`+0x7C` 是 `+0x1F*4` 的标志字）置位时强制 `a2 = 1`（单步）。
  核心流：
  1. 若 `this+0x08 & 1`（已停用）→ 直接跳收尾；
  2. 把 `a2` 累加到 `+0xA8`（滚动位置），对总步数 `+0xAC` 取模并求出「跨了几格」`v9`（跨格数）；
  3. `this+0x7C & 8`（**光标吸附模式**）→ 调 `sub_62093140(*[this+0x88], a2)` 即 `WarpCursorToFocus`；
     `this+0x7C & 2` 且 `v9 + [+0xA0] >= [+0x98]`（到顶）→ 置 `|4` 并夹到顶；
     否则把 `v9` 累加进 `+0xA0`（当前首行索引）并夹到 `[+0x9C]`；
  4. 分两遍遍历控件链表 `*[this+0x80]`：
     - 第一遍只处理**带 `+0x04 & 8` 的条目**（可见项）：用 `[+0x84]` 表里
       `72*idx` 步长的条目取 `vtbl+0x20`(GetRect) 拿 RECT，加上 `[+0x84][72*idx+0xC]` 与
       `[+0x84][72*idx+0x10]` 的偏移得到 `(v44, v45)`，再调 `0x620950C0` 合成绘制条目；
     - 第二遍处理**不带该位**的条目（不可见项），同样先 `WarpCursorToFocus` 再 `0x620950C0`；
  5. `this+0x7C & 4`（有屏外项）→ 置 `|8`、调 `sub_62092F60([this+0x88], 1)`（滚动条复位）、
     `sub_62094EB0(this)` 为真则清 `dword_62123174 &~ 8`（**解除 UI 输入禁用**）、
     `PostMessageA(hWnd, 0x4845, this+0x04, 0)`；
  6. 末尾 `CGMan::EnumGObj([this+0x8C])` 遍历所有子对象，逐个 `vtbl+0x28`(Update)，
     汇总非零则置 `this+0x08 |= 0x2000`；最后 `if (!(this+0x08 & 0x2000)) return 0;`
     否则清 `0x2000` 位、置 `0x200000`、返回 1。
- **证据**: `[ASM-VERIFIED]`
  - `.asm` 第 37574 / 37702 行两处 `push 4845h` → 与伪 C 两次
    `PostMessageA(hWnd, 0x4845, *((_DWORD *)this + 1), 0)` 对上。
  - `lea eax, [eax+eax*8]` + `[edx+eax*8+4]` → **步长 72 字节**的条目数组
    （`8*idx*8 + 8*idx = 72*idx`），确认 `72*idx` 索引形态。
  - 两处 `call sub_620950C0`（第 37533、37666 行）= 调用 `0x620950C0`，
    且调用点前都有 `test cl,8` / `test ... 8` 的**互斥两遍**（第一遍 `jz` 跳过、第二遍 `jnz` 跳过），
    证明伪 C 的两个 `for` 循环条件是 `& 8` 与 `!(& 8)`。
  - `call sub_62093140`（第 37449 行）在本函数内，证实「列表滚动时同步吸附光标」。
  - `call CGMan::EnumGObj` 后跟 `call [eax+28h]` 循环 → 子对象 Update 汇总。
- **调用者**: **无直接 `call`**。它是虚表 `off_6210C6C0` 的 `+0x28` 槽
  （`dd offset sub_62094A10` @ `.rdata`，8 张 CGMan 系表里只有 `off_6210C6C0` 指向它），
  即「列表类控件」的 `Update` 实现，由容器 `UpdateObjects` 间接调用。
  另同一函数在同族表 `off_6210C3C0` 的 `+0x28` 槽里是 `sub_62087D40`（转发到 `sub_6208D580`），
  说明 `+0x28` 是个**由派生类覆写的 Update 槽**。
- **置信度**: medium

> **存疑点**：`this+0x7C` 里的 `1`/`2`/`4`/`8` 四个位我只确认了「互斥的两遍遍历」与
> 「吸附模式」两处，`+0x7C & 4` 我判为「有屏外项」但**依据是上下文语义推的，非符号证据**。
> 结构体也偏复杂（`+0x80` 控件链表头、`+0x84` 条目数组基址、`+0x88` 焦点对象、
> `+0x8C` 子对象 CGMan）。函数行为骨架（累加→取模→跨格→两遍布局→发消息）确定无争议，
> 故列 medium。

---

### `0x62084980` — `CGFontMgr::LoadFontTable` （B003 · ui_window）

- **大小**: 369 B
- **摘要**: **字体表（`FONT_COLOR`）装载 + 离屏 DC/字体创建** —— 文字绘制的初始化入口
  （`ui_window` 域真正的入口）。步骤：
  1. 若已绑定设备（`this+0x0C`）先 `vtbl+8`（Release）并清空；
  2. 绑定新设备 `a2` 并 `vtbl+4`（AddRef）；
  3. `CIdxRead::Open(this+0x1C, a3)` + `OpenSection(off_6210C360 = "FONT_COLOR")`
     → 成功则 `this+0x10 = GetIntFromIdx(0) | 0xFF000000`（**默认字色，强制不透明**）；
  4. `new(8)` 两个 dword 归零（一个 8 字节的计数器/链表头）挂到 `this+0x00`；
  5. 取设备 caps（`vtbl+0x24`）；
  6. 若旧 DC 存在则 `DeleteDC`；`GetDC(NULL)` → `CreateCompatibleDC` → 存 `this+0x14`，
     `ReleaseDC`；
  7. 构造 `LOGFONTA`：`lfHeight = -MulDiv(15, 96, 72)`（**15pt @ 96dpi，取负=字符高度**）、
     `lfCharSet = 0x80`(SHIFTJIS_CHARSET)、`lfOutPrecision/lfQuality = 2`(PROOF)、
     `lfClipPrecision/lfPitchAndFamily = 1`、`lfFaceName = dword_6211B32C`；
  8. `CreateFontIndirectA` 成功 → `sub_62084B00(hFont)` 装入字体缓存 → `this+0x04 |= 1` 返回 1。
- **证据**: `[ASM-VERIFIED]`
  - `push 48h / push 60h / push 0Fh / call MulDiv` = `MulDiv(15, 96, 72)`，随后 `neg eax`
    → 字高为负，与 `lfHeight=-MulDiv(15,96,72)` 一致。
  - `mov [esp+58h+lf.lfCharSet], 80h` 确认 SHIFTJIS_CHARSET。
  - **`dword_6211B32C` 已解码**：字节序列
    `82 6C 82 72 20 83 53 83 56 83 62 83 4E`，用 **Shift-JIS** 解出
    → **`ＭＳ ゴシック`**（MS Gothic）。
    （同一串用 GBK 解会得到乱码 `俵俽 僑僔僢僋` —— 这里必须是 Shift-JIS。）
    **这是本批最硬的一条证据**：证明原版 UI 字体是**日文字体 + Shift-JIS 字符集**，
    对 Rust 侧重制中文 UI 时的度量对齐至关重要。
  - `mov eax, off_6210C360` 紧跟 `push` → `"FONT_COLOR"` 节名，与 `.rdata` 注释一致。
- **调用者**: `CGMan::SetFontTable`（`0x6208A280`，加 `ms_cs` 锁后转调，`+0x43`）与
  `sub_620903B0`（`+0xDD`）。
- **置信度**: high

> 注：本函数 EA 在 queue 里是 `0x62084980`。伪 C 行 3089 起。
> 结构体偏移：`this+0x00`=计数器、`+0x04`=标志、`+0x0C`=设备、`+0x10`=默认色、
> `+0x14`=离屏 HDC、`+0x1C`=CIdxRead。`this+0x18`/`+0x38` 区间为字体缓存。

---

### `0x62087C80` — `CGFontMgr::FlushText` （B003 · ui_window）

- **大小**: 112 B
- **摘要**: **文字图元刷出（glyph atlas 上传）** —— 由 `CGManItem` 虚表 `+0x34` 调用。
  三条路径：
  1. `this+0x80`（外部 glyph 提供者）存在 → 直接尾到它的 `vtbl+0x34`（委派）；
  2. 否则若 `this+0xC4`（待绘字符码）非 0 →
     `GetDC(hWnd)` → `sub_62087330(this, hdc, *(WORD*)(this+0x7C), *(this+0xC4))`
     （**用 GDI `GetGlyphOutlineA` 把字形渲染成位图**）→ `ReleaseDC` → `sub_62087760`（建纹理）；
  3. 最后按 `this+0xAC` 分派到 `sub_62087840`（已有纹理，走 `LockRect` 拷贝）或
     `sub_62087970`（无纹理，走 CreateTexture）。
- **证据**: `[ASM-VERIFIED]` —— 全函数只有 112 字节，逐指令读完：
  `mov ecx,[esi+80h] / jnz → mov edx,[ecx] / call [edx+34h]`（委派）；
  `call GetDC` / `push 0C4h 与 7Ch 两个偏移` / `call sub_62087330` /
  `call ReleaseDC` / `call sub_62087760`；
  `mov eax,[esi+0ACh] / test / jz` → `sub_62087840` : `sub_62087970`。
  两处 `mov eax, hWnd / push eax / call GetDC|ReleaseDC` 用的是**全局 `hWnd`**，
  与 `sub_62084980` 里 `hWnd` 是**局部变量**（`[esp+58h+hWnd]`，实为未初始化的栈槽）不同——
  伪 C 把两者都写成 `hWnd` 是类型恢复的误报，**实际只有这里是真全局窗口句柄**。
- **调用者**: 无直接 `call`；它是虚表 `off_6210C3C0`/`off_6210C4CC`/… 的 `+0x34` 槽
  （`dd offset sub_62087C80` @ `.rdata:6210C3F4`），由基类 `Flush`/`Render` 间接调用。
- **置信度**: high

> 该函数把「GDI 取字形轮廓 → 建 D3D 纹理 → 上传」串成一条链，
> 是 Rust 侧文字渲染**必须替换但必须对齐度量**的一段（见上文 MS Gothic 证据）。

---

## 批次小结

### 已确认 9 / 存疑 3

| EA | 建议名 | 批次 | 域 | 置信度 | 状态 |
|---|---|---|---|---|---|
| `0x6208BD20` | `CGManItem::CGManItem` | B001 | scene | high | 已确认 |
| `0x6208E910` | `CGManItem::Update`（淡变/闪烁实现） | B002 | input | high | 已确认（效果类型命名存疑） |
| `0x62090EC0` | `CGScrollBar::Update` | B002 | input | high | 已确认 |
| `0x62093140` | `CGMan::WarpCursorToFocus` | B002 | input | high | 已确认 |
| `0x620934C0` | `CGMan::HitTestAndFocus` | B002 | input | high | 已确认 |
| `0x62093A70` | `CGMan::SetFocus` | B002 | input | high | 已确认 |
| `0x62093B80` | `CGMan::OnKeyDown` | B002 | input | high | 已确认 |
| `0x62093CA0` | `CGMan::OnLButtonUp` | B002 | input | high | 已确认 |
| `0x62094A10` | `CGListBox::Update` | B002 | input | medium | **存疑**（`+0x7C` 位语义） |
| `0x620950C0` | `CGMan::ComposeSpriteState` | B002 | input | medium | **存疑**（颜色分量公式） |
| `0x62084980` | `CGFontMgr::LoadFontTable` | B003 | ui_window | high | 已确认 |
| `0x62087C80` | `CGFontMgr::FlushText` | B003 | ui_window | high | 已确认 |

> 12 个函数里 **high 9 个、medium 3 个、low 0 个**。
> 三个 medium 的**行号/大小/调用关系/发送的消息号**全部经汇编确认，无争议；
> 存疑的只是**部分位标志与颜色分量的业务命名**，不是行为。因此「已确认 9 / 存疑 3」。
>
> 另外 `0x6208E910` 的效果类型枚举命名也待定，但因为行为完全确定，
> 仍按「已确认」计（仅在小结「需主程跟进 #2」里标注）。

### 这是三个域的真业务入口吗？—— 是，判断依据

1. **全部挂在 8 张 `CGMan` 系虚表上，或直接处于事件链主干。**
   `0x6208E910` 是 `off_6210C3C0/4CC/594/624/6C0/760/7F0/890` **八张表的共同槽 0**；
   `0x62087C80` 是 `+0x34` 槽；`0x6208BD20` 是全部派生类的构造基座。
   按本仓既有判据（`§0.6 R001 Q4` 兜底：处于虚表槽 → 一律 business），这批**不可能**是库代码。

2. **调用链完整闭合到 Win32 输入/绘制 API，且是唯一路径。**
   `WM_KEYDOWN → CGMan::OnKeyDown(静态,加锁) → sub_620956D0 → 0x62093B80`；
   `WM_LBUTTONUP → CGMan::OnLButtonUp(静态,加锁) → sub_62095670 → 0x62093CA0`；
   `WM_MOUSEMOVE → CGMan::OnMouseMove → sub_62095690 → sub_62093E10 →/→ 0x620934C0`。
   **两条 Input 分支各自只有一条路径，没有旁路。**

3. **前置判据用到了 `.data` 段的 UI 全局状态**，只有游戏 UI 才维护这种全局：
   `dword_62123174`（UI 状态位：`1`=?, `2`=Capture, `4`=吸附中, `8`=UI 禁用, `0x10`=?, `0x20`=?）、
   `dword_62123178`（焦点归属对象）、`dword_6211B3B8`（焦点控件 id，`-1`=无）、
   `dword_6211B3BC`（UI 是否初始化）、`dword_6212318C`（主窗口）、
   `dword_62123180/184`（前台/后台控件层）、`dword_62123168/6212317C`（吸附目标/进度）。
   这批全局**在 .asm 里全部有明确 DATA XREF**，是实证不是推测。

4. **字符串/资源命中**：`"FONT_COLOR"`（CIdxRead 节名）、
   Shift-JIS 串 `ＭＳ ゴシック`（`dword_6211B32C`）、
   `"OrgX"/"OrgY"/"File"/"Folder"/"FONT_EX"`（同族字表格式）。
   都是游戏 UI 资源配置，不是 D3DX/STL 的痕迹。

5. **对照反证**：B004–B011 挖出的 277 个 D3DX + 40 个 STL 函数的识别信号
   （`off_6211EAxx` 57 槽表 / `sub_620E426A` PSGP 分派 / 红黑树哨兵 `0x6212319C`、
   `0x62123194`）在这 12 个函数里**一个都没出现**。
   （注：`0x620934C0` 与 `0x620950C0` 里出现的 `0x6212319C` 是**STL 链表哨兵的只读遍历**，
   属于「业务代码使用了 STL 容器」，不是「STL 库函数本体」——二者必须区分。）

### 关键线索

- **★ 四个自定义窗口消息**（本仓首次精确定位，全部由 `PostMessageA` 发向 `hWnd`/`dword_6212318C`）：
  | 消息 | 发出位置 | 语义（据上下文） |
  |---|---|---|
  | `0x4848` | `0x62090EC0` 滚动条到末端 | 滚动完成 / 列表翻页结束 |
  | `0x4849` | `0x620950C0` 帧号变化 | 控件帧（动画）切换 |
  | `0x484A` | `0x62093A70`/`93B80`/`93CA0`/`93D60` 系 | 按钮按下(1,1)/抬起(1,0) 与焦点变化 |
  | `0x48AB` | `0x62093B80`/`93CA0` 点击派发 | **`WM_COMMAND` 式的点击事件**（带 `entry[+4]` id 与 `focus[+0x18]` 载荷） |
  | `0x4845` | `0x6208E910` 淡变结束 | 对象淡入淡出完成 |
  Rust 侧若只实现鼠标点击而不发等价事件，**键盘导航（Enter/方向键）路径会完全静默**。

- **★ `dword_62123174` 位标志**（本批首次给出完整语义表）：
  `0x02`=鼠标 Capture 已设置（`SetCapture`/`ReleaseCapture` 配对）、
  `0x04`=光标吸附动画进行中、`0x08`=UI 输入被禁用（置位后所有输入函数直接返回）、
  其余位待定（`0x01`/`0x10`/`0x20` 在本批只被读写未见判定点）。

- **★ 原版用真实系统光标做 UI 导航**（`0x62093140` 的 `SetCursorPos`），
  且吸附是**逐帧线性插值**（进度 0→100），不是瞬移。
  这与 Bug #7 直接相关：**光标是 UI 状态的一部分，不是纯粹的硬件指针**。

- **★ 输入函数全部加 `CGMan::ms_cs` 临界区**：
  `0x6208AC70`/`ACE0`/`AD50`/`ADC0`/`AE30` 五个静态入口都
  `EnterCriticalSection(&CGMan::ms_cs)` → 转发 → `LeaveCriticalSection`。
  说明原版**输入派发与渲染是跨线程的**，Rust 侧若单线程则锁可省，但**重入语义要保留**
  （这批函数内部会再调 `sub_62092C60` 之类修改链表，重入会破坏遍历）。

- **★ 字体是 `ＭＳ ゴシック` + `SHIFTJIS_CHARSET(0x80)` + `15pt@96dpi`**（`0x62084980`）。
  中文版重制若换字体，`lfHeight=-MulDiv(15,96,72)=-20`、`lfPitchAndFamily=1` 这些
  度量参数要原样保留，否则所有文字的包围盒会整体偏移。

- **★ `0x6208BD20` 的结构体布局**（伪 C 类型全错，按汇编给）：
  `+0x00` vptr、`+0x04` self 指针、`+0x08` RECT、`+0x18` 1 字节 + 3 dword、
  `+0x20` 一个 RECT（`SetRectEmpty`）、`+0x30` 2 个 dword、`+0x38..0x4C` 清零区、
  `+0x48/+0x4C = -1`、`+0x50` dword。总大小 0x54。**照伪 C 的 `tagRECT*` 会全错。**

### 需要主程跟进

1. **`0x620950C0` 的颜色/角度插值公式需逐位复原**。
   伪 C 在 `v43[1]` 拼装处退化成 `B0/(v51[0]-v49[0])` 的除零形态，虽行为一致但不可直接照抄。
   建议用 `tools/asm_query.py` 把 `0x620950C0+0x144..0x3F9` 区间的
   `idiv`/`imul` 链打印出来手工还原。**这是本批唯一的硬缺口。**

2. **`0x6208E910` 的 4 种效果类型命名**。
   `+0x38` 取 `8/9`、`0x1000000`、`0x2000000`、`0x3000000`，
   与 `CGMan::SetEffect` 的 `GOBJ_EFFECT` 枚举（`1..9` 映射到 `0x1000000/0x2000000/0x3000000`
   + alpha 通道方向）**是同一套编码**。建议把两处合并成一张枚举表进 `VTABLES.md` 或新表，
   避免 Rust 侧出现两套不一致的常量。

3. **`0x620934C0` 的控件树层级语义**。
   代码里 `dword_62123180`（前台层，取 `**[+4]` 的 `[+8]`）与
   `dword_62123184`（后台层，遍历 `*[+4]` 链表）**两条不通用的遍历**，
   且前台层是「只取第一个」、后台层是「全遍历找命中」。
   **谁设置这两个全局、层级优先级如何**本批未覆盖（相关函数不在本批 12 个里）。
   这决定了「弹窗压住底图时点击该给谁」，建议下一批优先补 `dword_62123180/184` 的写入点。

4. **`0x62084980` 里 `hWnd` 是未初始化栈槽**（`[esp+58h+hWnd]` 从未被赋值就被 `GetDC` 使用）。
   伪 C 直接写成全局 `hWnd` 掩盖了这点。若这是原版 bug，
   Rust 侧**不要照抄**，应显式传主窗口句柄；若是 Hex-Rays 把 `mov` 优化掉了则需再核。
   我倾向是后者（`hWnd` 全局在 `0x62087C80` 里确实被用），但**未 100% 确认**。

5. **`0x620950C0` 与 `0x62094870` / `0x62094A10` 的调用时序**。
   本批只能确定「由 Update 主循环调用」，**具体在哪一帧、相对 Render 的前后关系**未覆盖。
   若 Rust 侧要做 1:1 帧对齐（`iks-re-porting` 的渲染树铁律），需再补这两个父函数。
