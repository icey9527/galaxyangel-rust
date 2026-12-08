# BUG1 · GA_chs.exe 主框架布局 · 收口鼠标滚轮

- 模块: GA_chs.exe (session: ga-exe) + Iks2DGrp.dll（静态 asm/伪 C，未开 IDA 会话）
- 已确认: 15 / 存疑: 6
- 完成时间: 2026-12-08 04:59 (JST)
- 执行者: bug1-exe

> 取证方式：`tools/disasm.py`（pefile + capstone 直读原始机器码）、
> `reverse/ida_asm/GA_chs_window.exe.asm`、`reverse/ida_asm/Iks2DGrp.dll.asm`、
> 以及对 `GA_chs.exe`/`Iks2DGrp.dll`/`IksApp.dll` 的 PE 节原始 dword 转储。
> 本轮成功开启 `ga-exe` 会话，`disasm` 与 `decompile` 均可用；关键结论一律以
> capstone 直读机器码为准（伪 C 只作交叉参考，未被单独采信）。

---

## 一、滚轮完整链路（含 sink 实名）

### 1.1 从窗口消息到 sink 的 5 段

| # | 层 | 地址 | 关键机器码 |
|---|---|---|---|
| 1 | `CAppFrame::MsgProc` | `0x620E1410`（IksApp.dll） | `case 0x20A → call [eax+0x4C]`（B005 已核） |
| 2 | 派生框架类覆写槽 | `0x4D36CC + 0x4C = 0x4D3718` → **`0x004048E0`** | 见 1.2 |
| 3 | 字段门控 + 取"当前接收对象" | `0x4048E0` | `mov ecx,[eax]` / `mov ecx,[ecx+0x18]` |
| 4 | sink 的 `vtable[+0x54]` | 取决于当前场景类（见第二节） | `call dword ptr [edx+0x54]` @ `0x404914` |
| 5 | 真正消费 | 场景类 → 子对象 `scene+0x50` | `fimul` + `fmul 0.001f`（见 1.4） |

### 1.2 `0x4048E0` 全文（58 B，capstone 直读，含字节）

```
004048E0  F6 81 44 03 00 00 01   test  byte ptr [ecx+0x344], 1     ; 门控 bit0
004048E7  74 2E                  je    0x404917                   ; 关 → 直接返回
004048E9  8B 81 14 03 00 00      mov   eax, [ecx+0x314]           ; 接收者计数
004048EF  85 C0                  test  eax, eax
004048F1  74 24                  je    0x404917
004048F3  8B 81 10 03 00 00      mov   eax, [ecx+0x310]           ; 链表哨兵
004048F9  8B 08                  mov   ecx, [eax]                 ; 首节点
004048FB  8B 44 24 10            mov   eax, [esp+0x10]            ; 逆序压栈 pt.y
004048FF  50                     push  eax
00404900  8B 44 24 10            mov   eax, [esp+0x10]            ; pt.x
00404904  8B 49 18               mov   ecx, [ecx+0x18]            ; ★ 节点+0x18 = sink 对象
00404907  50                     push  eax
00404908  8B 44 24 10            mov   eax, [esp+0x10]            ; zDelta
0040490C  8B 11                  mov   edx, [ecx]                 ; sink 虚表
0040490E  50                     push  eax
0040490F  8B 44 24 10            mov   eax, [esp+0x10]            ; nFlags(wParam)
00404913  50                     push  eax
00404914  FF 52 54               call  dword ptr [edx+0x54]       ; ★ 转发
00404917  C2 10 00               ret   0x10                       ; 4 dword 参数
```

压栈顺序还原后实参为 `fn(nFlags, zDelta, pt.x, pt.y)`，与 `ret 0x10` 完全吻合。
`0x4048E0` 只做**转发**，不含任何滚轮业务数学。

### 1.3 相邻槽 `0x404920`（OnMouseMove）额外暴露了链表语义

```
00404936  8B 86 10 03 00 00   mov  eax,[esi+0x310]
00404942  8B 08               mov  ecx,[eax]          ; 首节点
0040494D  83 79 08 09         cmp  dword ptr [ecx+8], 9   ; ★ 节点+0x08 = 条目类型
00404951  74 0C               je   0x40495F
00404953  57 50 53            push edi/ebx/ebp
00404956  FF 15 E8 30 4D 00   call dword ptr [0x4D30E8]   ; IAT = ?OnMouseMove@CGMan@@SAX
0040496F  FF 52 58            call dword ptr [edx+0x58]   ; 再转发 sink +0x58
```

即：节点 `+0x08` 是**条目类型判别**，`type==9` 的条目不喂 `CGMan::OnMouseMove`。
这证明 `[frame+0x310]` 不是"一个 sink 指针"，而是**异构条目链表**。

### 1.4 真正的滚轮数学（消费端）

sink 的 `+0x54` 命中 `0x418140` 时**只是入队**，同帧/下一帧由场景 update 消费：

```
; 入队：0x418140 (55 B)
00418140  mov eax,[esp+4]        ; nFlags
00418149  mov [ecx+0x3a5c],eax
00418153  mov word ptr [ecx+0x3a60],dx   ; zDelta（注意只存 16 位）
0041815E  mov [ecx+0x3a64],eax   ; pt.x
0041816E  mov [ecx+0x3a68],edx   ; pt.y
00418164  mov dword ptr [ecx+0x3a58],1   ; pending 标志
00418174  ret 0x10
```

```
; 消费入口：0x417170 → 0x4174FA call 0x418180 ; 0x417501 call 0x418210
; 0x418180 (94 B)
00418187  cmp dword ptr [esi+0x3a58],0   ; pending?
00418195  mov bx,word ptr [esi+0x3a60]   ; zDelta
004181A6  cmp dword ptr [esi+0x31d8],0   ; 多个蒸汽阀
004181AE  cmp dword ptr [esi+0x31d4],0
004181B6  cmp dword ptr [esi+0x224],0
004181BE  push 0x12                      ; VK_MENU(Alt)
004181C0  call dword ptr [0x4d34fc]      ; GetKeyState
004181C6  test ah,0x80                   ; 按下 → edi=1（修饰键）
004181D5  call 0x44dfa0                  ; (this+0x50, zDelta, mod)
```

```
; 0x44DFA0 的滚动核心（215 B）
0044E004  movsx eax,word ptr [esp+4]     ; zDelta 符号扩展
0044E009  fld  dword ptr [edx+0x90]      ; scroll pos
0044E013  fimul dword ptr [esp+4]        ; * zDelta
0044E017  fmul dword ptr [0x4d41c8]      ; * 0.001f  ← 常量 = 0.001
0044E01D  fadd dword ptr [edx+0x90]      ; pos += ...
0044E023  fcom dword ptr [edx+0x94]      ; clamp 下界
0044E051  fcomp dword ptr [edx+0x98]     ; clamp 上界
0044E06A  mov dword ptr [ecx+0x1abc],0   ; 手动滚动 → 清自动滚动标记
```

结论：**一格滚轮 = `pos += zDelta * 0.001f`，再夹到 `[obj+0x94, obj+0x98]`**，
`obj = scene+0x50`，`obj+0x90` 是滚动位置。若 `Alt(VK_MENU)` 按下则走另一分支（见下）。

### 1.5 第二条消费路径（同一场景的"按键滚动"）

`0x418210` 读 `+0x3a6c` 类条目，按 `+0x3a70` 的 type 分派：

| type | 目标函数 |
|---|---|
| 2 | `0x44E1E0` |
| 1 | `0x44E4C0` |
| 其它 | `0x44E120` |

三者同属 `scene+0x50` 那套滚动/翻页引擎。**滚轮与按键共用同一个滚动引擎**，
这是"滚轮翻 backlog / 滚动文本窗"这条行为的实现位置。

---

## 二、sink 类定名

### 2.1 结论（核心答案）

> **sink 不是 `CGMan`，也不是 `CDShow` / `CD3DCursor`，而是"当前活动场景对象"
> ——即 `sub_405C70`（场景工厂/切场函数）在 scene id == 2 分支里
> `operator new(0x3ACC)` + 构造 `0x4164D0` 创建的那个类，
> 其虚表是 `0x4D415C`，`+0x54` 槽 = `0x418140`。**

- **vtable 地址**：`0x4D415C`（在 `.rdata`，由构造函数 `0x4164D0` 的
  `0x4165DB: mov dword ptr [esi], 0x4d415c` 安装）
- **该槽函数地址**：`vtable[+0x54] = 0x00418140`（`ret 0x10`，语义 = 滚轮入队）
- **真正的消费者**：`0x418140`（入队）→ `0x418180` / `0x418210`（帧内消费）
  → `0x44DFA0`（浮点滚动数学），对象是 `scene+0x50` 的子对象

### 2.2 定名依据（逐条机器码）

1. **`[frame+0x310]` 是链表哨兵，不是对象指针** —— 构造函数 `0x4039C0`：
   ```
   004039EE  push 0x2c            ; 节点大小 0x2C
   004039FA  call 0x403140        ;  CRT operator new（见 2.3）
   004039FF  mov dword ptr [eax],eax      ; next = self
   00403A01  mov dword ptr [eax+4],eax    ; prev = self
   00403A04  mov dword ptr [esi+0x310],eax ; ← 保存的是"哨兵"
   ```
   空链表 = 哨兵自指，`[eax] == eax`。所以 `[[frame+0x310]]` 是首节点，
   而不是对象本身。

2. **节点 `+0x18` 才是对象** —— 场景工厂 `0x405C70` 插入新条目：
   ```
   00406043  xor eax,eax / push 0x2c
   00406062  call 0x403140            ; 新节点
   0040607F  mov dword ptr [esi+4],eax ; 头插
   004060A3  inc dword ptr [ebp+0x314] ; ★ 计数 ++
   004060B0..004060C7  复制 9 个 dword 载荷（+0x08..+0x2B）
   004060C7  mov dword ptr [edx+0x10],ebx   ; edx=node+8 → ★ node+0x18 = 新对象
   004060F1  call dword ptr [edx+4]         ; node+8 上的虚表 [+4] = 引用/注册
   ```
   `ebx` 就是 `call 0x403140` 分配、`call 0x4164D0` 构造的场景对象。
   **这条链把 `[frame+0x310] → [+0x00] → [+0x18]` 完全闭合。**

3. **对象的虚表就是场景类虚表** —— `GA_chs.exe` 全 `.rdata` 虚表扫描
   （长度 ≥8、连续指向 `.text` 的 dword 串，共 62 个）中，只有 2 个虚表的
   `+0x54` 不是空桩：
   | 虚表 | 类构造 | 大小 | `+0x54` | 语义 |
   |---|---|---|---|---|
   | **`0x4D415C`** | `0x4164D0` | `0x3ACC`（scene id 2） | **`0x418140`** | 滚轮入队 ✔ |
   | `0x4D45EC` | `0x42B620` | `0x127B0`（scene id 1 / 11） | `0x42BA70` | 转 `0x423970(this+0x3538, 4 args)` |
   | 其余全部 | — | — | `0x412710` | `C2 10 00 ret 0x10` **空桩（吞掉滚轮）** |

   即：只有"ADV 场景类"和"3D/地图场景类"真的处理滚轮，其它场景类一律吞。

4. **`0x418140` 的字段布局反过来印证它属于场景类**：它写的
   `+0x3A58 / +0x3A5C / +0x3A60 / +0x3A64 / +0x3A68` 与构造函数
   `0x4164D0` 初始化的 `+0x3A58 = 0`（`0x4165B1`）、`+0x3A6C = 0`
   （`0x4165B7`）落在同一个对象内，且该对象尺寸 0x3ACC 覆盖这些偏移。

### 2.3 为什么不是 `CGMan`

- `Iks2DGrp.dll` 导出表（114 个符号）里 `CGMan` 只有
  `OnKeyDown / OnLButtonDown / OnLButtonUp / OnMouseMove / OnRButtonDown`
  五个静态输入入口，**确实没有 `OnMouseWheel`** —— B005 这一点对。
- `CGMan` 虚表（`??_7CGMan@@6B@ = 0x6210C45C`）的 `+0x54` 槽是
  `0x6211B1D8`（`.data` 里的 `"DirectX"` 一类 rodata 指针），不是函数。
- `CGMan::OnMouseMove` 在 `0x404920` 里是**直接 `call dword ptr [0x4D30E8]`
  静态调用**，不是虚表槽调用；滚轮这边没有对应导出，所以只能走场景类虚表。

### 2.4 类名（诚实说明）

`GA_chs.exe` **没有 RTTI**（全二进制只有 5 个 `.?AV...` 串，全是 `std::exception`
族），也没有导出；`Iks2DGrp` 的类名表里也没有这个类（它是 EXE 私有类）。
因此**无法给出原版 C++ 类名**。本文按功能称其为 **"ADV 场景类（scene id 2）"**，
若后续要写进符号表，建议命名为 `CAdvScene` 并标注 `[NAME-INFERRED]`。

---

## 三、三个字段的语义

| 偏移 | 类型 | 语义 | 依据（机器码） |
|---|---|---|---|
| `+0x310` | `ListHead*`（0x2C 字节节点的循环双向链表哨兵） | **当前活动"输入接收者"链表头**；`[+0x310]` 是哨兵，`[[+0x310]]` 是首节点，`[node+0x18]` 才是对象；`[node+8]` 是条目类型判别 | 写：`0x403A04 mov [esi+0x310],eax`（`new(0x2C)` 后自指，`0x4039FF/0x403A01`）；读：`0x4048F3 / 0x404936 / 0x404B58 / 0x405FD2 / 0x406057`；插入：`0x40602F`（先 head 插到 `+0x30C` 再 `0x40607F` 头插 `+0x310`）；遍历释放：`0x404FE4..0x405001` |
| `+0x314` | `int32`（计数，不是指针） | **`+0x310` 链表的存活条目数**；`!=0` ⇔ 有接收者。滚轮/鼠标门控写的是 `test eax,eax`（非空判定），不是指针判空 | 写：`0x403A0A mov [esi+0x314],edi`（=0 初始化）、`0x4060A3 inc [ebp+0x314]`（插入后 ++）、`0x405031` 与 `0x406136` 的 `dec [..+0x314]`（erase 后 --）；读：`0x4048E9`、`0x40492C`、`0x404B4C`、`0x405FC8` |
| `+0x344` | `uint32` 位标志（只用到 bit0 / bit3） | **bit0 = "输入分发已启用"**（场景对象创建成功后置位，切场/释放时清零）；bit3（`0x404638 test byte,8`）= `OnCommand` 的另一路开关 | 置位：`0x406159 mov eax,[ebp+0x344]; or al,1; mov [ebp+0x344],eax`（新场景创建成功后）；清零：`0x404FD5 and ecx,0xFFFFFFFE`（`0x404FD0` 释放输入目标）、`0x405C8E`（切场前）、`0x404C18`（`+0x314` 归零时）；读：`0x4048E0 / 0x404560 / 0x4045A0 / 0x4045D0 / 0x404600 / 0x404660 / 0x404690 / 0x4046C0 / 0x404710 / 0x404740 / 0x404780 / 0x4047D0 / 0x404820 / 0x404860 / 0x4048A0 / 0x404920 / 0x404980 / 0x4049C0 / 0x404A10 / 0x404A50` 等 20 处，全是 `test byte ptr [..+0x344],1` |

补充：`0x404FD0`（释放输入目标）把三者串起来，可作语义铁证：

```
00404FD5  and ecx,0xfffffffe ; +0x344 &= ~1
00404FE4  mov ebx,[edi+0x310] ; 哨兵
00404FF0  mov ecx,[esi+0x18]  ; 首节点 → 对象
00404FFB  call dword ptr [eax] ; 对象 vtable[0]，push 1 → Release
00405031  dec ecx             ; +0x314--
```

---

## 四、`0x4D36C0` 前 3 槽

### 4.1 先纠正一处前提（重要）

任务书里写「CAppFrame 虚表下标 k ↔ EXE 虚表下标 k+3」。
**实测是 1:1 对应（k ↔ k），不是 k+3。** 证据（`0x4D36CC + 4k` 对照
`IksApp!0x620F7294 + 4k`）：

| k | EXE `0x4D36CC+4k` | 值 | IksApp `+4k` | 说明 |
|---|---|---|---|---|
| 0 | `0x4D36CC` | `0x494386` = `jmp [0x4D3278]`（`CD3DFrame::MsgProc` IAT）× | `0x620E1410` MsgProc | 槽 0 = MsgProc ✔ |
| 19 | `0x4D3718` | **`0x4048E0`** | `0x620E1980` OnMouseWheel | ✔ |
| 21 | `0x4D3720` | `0x49436E` = thunk `OnPaint` | `0x620E19A0` OnPaint | ✔ |
| 22 | `0x4D3724` | `0x494368` = thunk `OnQueryEndSession` | `0x620E19B0` | ✔ |
| 23 | `0x4D3728` | `0x494362` = thunk `OnQueryOpen` | `0x620E19C0` | ✔ |
| 27 | `0x4D3738` | `0x49435C` = thunk `OnSysKeyDown` | `0x620E1A00` | ✔ |
| 28 | `0x4D373C` | `0x494356` = thunk `OnSysKeyUp` | `0x620E1A10` | ✔ |

7 个独立锚点全对，1:1 成立。之前的 k+3 是**把 `0x4D36C0` 当成了 vptr** 才产生的
偏移假象：用 `0x4D36C0` 当基址算 `[0x4C]` 会落到 `0x4D370C = 0x4048A0`，
那是 **slot 16 = OnMButtonUp**，不是 OnMouseWheel。**vptr 必须取 `0x4D36CC`。**

### 4.2 那 3 个 dword 是什么

```
0x4D36C0 = 0x0040FAE0
0x4D36C4 = 0x004942F0
0x4D36C8 = 0x00403C30
0x4D36CC = 0x00494386   ← vptr（= slot 0 MsgProc，见 4.1）
```

- **`0x4D36C0 = 0x40FAE0`**：`scalar/vector deleting destructor`。
  `0x40FAE8 test bl,2` → 有 `0x40FAFE call 0x49536F`（vector dtor 循环）；
  `0x40FB1B call dword ptr [0x4D32E0]`（IAT = `??1CIdxRead`，实为类析构链入口）；
  且 `0x403C30`/`0x403C10` 这类 `deleting dtor` 调的是 `0x403C50`。
  `0x40FAE0` 内部 `0x40FAFB push 0x1c; push esi; call 0x49536F` 是 CRT
  "vector dtor 循环"模板，随后转 `dword ptr [0x4D32E0]`。
  → 判定为**本类（`0x4D36CC` 虚表所属类）的 deleting destructor**，
  在 MSVC 布局里通常出现在 `vftable[-1]` 或独立 dtor 槽区。
- **`0x4D36C4 = 0x4942F0`**：`FF 25 34 30 4D 00` = `jmp [0x4D3034]` =
  IAT → `?SetLastError@CGMan@@MAEXK@Z`（Iks2DGrp.dll）。
- **`0x4D36C8 = 0x403C30`**：`call dword ptr [0x4D30F0]`（IAT = `??1CGMan`）+ 条件
  `0x403300`（operator delete）→ **`CGMan` 的 deleting destructor**。

**所以 `0x4D36C4..0x4D36C8` 是一张 2 槽的 `CGMan` 兼容 vftable
（`{SetLastError, deleting dtor}`）**，它夹在"本类 deleting dtor"和"主 vftable"
之间。这**不是** `CAppFrame` 的表头，也**不是** B005 说的"43 槽 CD3DFrame 表"
的一部分。

### 4.3 往前再退 3 个 dword —— 是 CRT 数据，别误吞

```
0x4D36B0 = 0x004078E0
0x4D36B4 = 0x004078A0
0x4D36B8 = 0xFFFFFFFF
0x4D36BC = 0x00000000
```

- `0x4D36B4` 被 **`0x403140`（CRT 小块堆分配器 / `operator new`，含
  `0x20/0x80/0x400/0x2000` 四档 bucket 与 `_RTL_CRITICAL_SECTION`）
  在 `0x4031F8 mov dword ptr [esi], 0x4d36b4` 写入** —— 那是堆控制结构的
  内部 vtable 指针，和框架类无关。
- `0x4D36B8 = 0xFFFFFFFF` 与 `0x4D36BC = 0`：后者被多处当作
  "空 CString/空串"使用（如 `0x40391F mov eax,0x4d36bc` 作为默认路径指针）。
- 相邻的 `0x4D3670..0x4D36AC` 是一串 `0..0x10` 的小整数（`0,2,3,4,...`），
  是 CRT/调试表的索引数据。

**因此：`0x4D36C0` 之前的 12 字节不属于任何类表头；`0x4D36CC` 才是 vptr；
`0x4D36C0` 是本类的 deleting dtor；`0x4D36C4/0x4D36C8` 是一张 2 槽 `CGMan`
兼容表。**

---

## 五、对 Rust 移植的具体建议

### 5.1 现状（我在仓库里核到的）

| 位置 | 现状 | 问题 |
|---|---|---|
| [`crates/rt-gfx/src/input.rs:202`](crates/rt-gfx/src/input.rs) | 已定义 `InputEvent::Wheel { delta: i32 }` | 定义正确 ✔ |
| [`crates/rt-gfx/src/input.rs:709`](crates/rt-gfx/src/input.rs) | `wheel_to_lines()` 折算行数 | 原版是**绝对值 0.001 系数**，不是行数；折算可以，但下游必须按原版换算 |
| [`crates/rt-gfx/src/window.rs:1397`](crates/rt-gfx/src/window.rs) | `MouseWheel → dispatch(InputEvent::Wheel)` | 对应 MsgProc 层，**正确** ✔ |
| [`apps/desktop/tests/behavior_evidence.rs:443`](apps/desktop/tests/behavior_evidence.rs) | 账本引用 `addr: "0x004048A0"` | **引用错槽**：`0x4048A0` 是 slot 16 / OnMButtonUp；滚轮是 **`0x4048E0`**。且该条与上一条（`window.rs:1402`）重复指向同一地址，应当拆分并更正 |
| `apps/desktop/src/**` | **全仓没有任何 `InputEvent::Wheel` 消费者**（只在 `behavior_evidence.rs` 里出现过） | **这就是 Bug #1 在我们侧的真正根因：事件发出来了，没人接** |

### 5.2 应该在哪里实现（按原版分层，禁止靠继承）

原版是**两层**，Rust 必须同样分两层，**不要**塞进 `rt-gfx`（那是 MsgProc 的对应层），
也不要试图用 trait 继承模拟虚表转发：

1. **窗口层（已有，保持不动）**：`rt-gfx::window` 把 winit 的 `MouseWheel`
   变成 `InputEvent::Wheel`。对应 `0x620E1410` + `0x4048E0` 的"只转发"语义。

2. **框架层（新增，薄）**：一个 `InputRouter`（对应 `frame+0x310/+0x314/+0x344`）
   - 字段：`targets: Vec<InputTarget>`（对应 `+0x310` 链表，含 `kind: u8` 对应 `node+8`）、
     `active: bool`（对应 `+0x344` bit0）、
   - 默认态 = `active = false` + 空表 ⇒ **`Wheel` 直接丢弃**（与原版空链表/门控关的行为一致）。
   - 建议落点：`apps/desktop/src/modes/mod.rs` 或新建
     `apps/desktop/src/modes/router/input_route.rs`（**注意**：`router/` 已被
     界面路由占用，加文件前先看 `mod.rs` 是否已被 `pub use` 撑满，别抢名字）。

3. **场景层（真正的消费者，按场景 id 分派）**：
   - **ADV 场景**（对应 `0x4D415C` / ctor `0x4164D0`）：
     在 `apps/desktop/src/modes/adv/` 里新增一个 **pending 输入队列**
     （对应 `+0x3A58 / +0x3A5C / +0x3A60 / +0x3A64 / +0x3A68`）：
     ```
     struct PendingWheel { n_flags: u32, z_delta: i16, pt: (i32,i32) }
     ```
     `handle_event(Wheel{delta})` 只入队、置 `pending = true`（对齐 `0x418140`）；
     **在 `tick()` 里消费**（对齐 `0x417170` → `0x418180`），不要在处理事件时
     立即滚动 —— 原版就是"入队 + 帧内消费"，提前滚会导致一帧滚多格。
   - 消费时套用原版数学（对齐 `0x44DFA0`）：
     ```
     scroll_pos += (z_delta as f32) * 0.001f;          // fmul [0x4D41C8] = 0.001
     scroll_pos = scroll_pos.clamp(min_0x94, max_0x98); // fcom/fcomp
     auto_scroll = false;                               // +0x1ABC = 0
     ```
   - `scroll_pos` 落在 ADV 的滚动子对象上（对应 `scene+0x50`、字段 `+0x90`）；
     若该子对象就是 backlog，则接到
     [`apps/desktop/src/modes/adv/backlog.rs`](apps/desktop/src/modes/adv/backlog.rs)
     的 `prev/next`（对应 `0x425970` / `0x425A70`），**一格滚轮 = 一次 `prev/next`**
     仅在确认 `+0x90` 的 clamp 量级后成立（见 §6 存疑 3）。
   - **3D/地图场景**（`0x4D45EC`）：`+0x54 = 0x42BA70` → 转发
     `0x423970(this+0x3538, nFlags, zDelta, x, y)`。Rust 若已有 3D 场景模块，
     需在同一层加同签名入口；若尚未移植该场景，显式写 `// 未移植：原版 0x42BA70`
     并**丢弃**（不得静默当成 ADV 滚轮）。
   - **其它场景**：`+0x54 = 0x412710` 是 `ret 0x10` 空桩 ⇒ **吞掉**。
     Rust 侧应为每个场景显式返回"未处理"，**不要**做"没人处理就全局翻页"的兜底。

4. **禁止项**（对应 Skill §9 铁律）：
   - ❌ 不要在 `rt-gfx` 里直接改 backlog/scroll —— 那里没有场景概念；
   - ❌ 不要用 `trait InputHandler { fn on_wheel(..) }` + 继承链模拟原版虚表；
     原版是"链表 + 场景对象虚表槽"，用 `enum SceneKind` 显式 `match` 更接近
     原版语义且可测；
   - ❌ 不要保留 `behavior_evidence.rs` 里 `0x004048A0` 那条错证据，
     应改为 `0x004048E0` 并把"转发"与"消费"拆成两条账本。

---

## 六、存疑项

1. **sink 类的原版 C++ 类名 = 未知**。`GA_chs.exe` 无 RTTI（仅 5 个 std 异常串）、
   无导出、`Iks2DGrp` 类名表也无此类。只能按功能称"ADV 场景类（scene id 2，
   vtable `0x4D415C`，ctor `0x4164D0`，size `0x3ACC`）"。**我没有它真名的任何证据，
   不编。**
2. **`0x4D36C4/0x4D36C8` 这张 2 槽 `CGMan` 表为什么贴在主 vftable 前**，未查清。
   可能解释有二：(a) 本类是 `CAppFrame` 派生且**多重继承**了 `CGMan`；
   (b) 这是 `CGMan` 子对象的次级 vftable 被链接器紧邻排放。
   我没有找到"本类对象在哪个偏移上放 `CGMan` 子对象"的证据，**判为未查清**。
   （但已确认它**不是** `CAppFrame` 的"表头"，也**不是** 43 槽 CD3DFrame 表。）
3. **`scene+0x50` 那个滚动子对象是什么类、`+0x90` 的物理单位是什么**，未查清。
   已知 `+0x90..+0x98` 是"当前值/下界/上界"三连 float，系数 0.001；
   若 `+0x90` 是归一化 `[0,1]`，一格滚轮 = 0.001 显然过小（需 1000 格走满），
   所以它更可能是"行号 / 瓦片坐标"之类的量纲。**据此无法判定"一格滚轮 =
   backlog 翻一行"是否成立**，§5.2 里那条是按 `prev/next` 行为的推测，
   **标 `[INFERRED]`，未用机器码证实**。
4. **`+0x3A70` 的 type 值域（1/2/其它）分别代表什么按键语义**，未查清。
   只知道三条分派到 `0x44E4C0` / `0x44E1E0` / `0x44E120`。
5. **`node+0x08` 类型判别中，除 `9` 以外的取值**（尤其滚轮条目本身的类型值）
   未逐一定名。已确认 `type==9` 时跳过 `CGMan::OnMouseMove`。
6. **`0x4D45EC`（3D/地图场景类，ctor `0x42B620`，size `0x127B0`）为什么不直接把
   滚轮送到 `0x418140`，而是转 `0x423970(this+0x3538)`**，未查。
   `0x423970` 内部未读；只能确认它是 4 参数入口。

---

## 附：本轮用到的关键地址速查

| 地址 | 内容 |
|---|---|
| `0x4D36CC` | 派生主框架类 vptr（slot 0 = MsgProc thunk `0x494386`） |
| `0x4D36C0` | 本类 deleting dtor `0x40FAE0` |
| `0x4D36C4/0x4D36C8` | 2 槽 `CGMan` 兼容表（`SetLastError` / `??1CGMan` dtor） |
| `0x4D3718` | `[vptr+0x4C]` = `0x4048E0` OnMouseWheel 覆写 |
| `0x4039C0` | 派生主框架类构造函数（建 `+0x310` 哨兵、清 `+0x314`/`+0x344`） |
| `0x403C50` | 派生主框架类析构（`+0x344` bit0 时调 `0x404FD0` 释放输入目标） |
| `0x4048E0` | OnMouseWheel 覆写：门控 → 取链表首节点 → `[node+0x18]` → `vtable[+0x54]` |
| `0x404FD0` | 释放全部输入目标（`+0x344 &= ~1`、逐条 Release、`+0x314--`） |
| `0x405C70` | 场景工厂/切场（18 个 scene id → 18 个类；id 2 = `new(0x3ACC)` + `0x4164D0`） |
| `0x4164D0` | **ADV 场景类构造**，`0x4165DB: mov [esi],0x4D415C` |
| `0x4D415C` | **ADV 场景类虚表**，`[+0x54] = 0x418140` |
| `0x418140` | 滚轮入队（`+0x3A58` pending、`+0x3A60` zDelta(word)） |
| `0x418180` | 帧内消费滚轮 → `0x44DFA0` |
| `0x418210` | 帧内消费按键滚动 → `0x44E4C0` / `0x44E1E0` / `0x44E120` |
| `0x44DFA0` | **滚动数学**：`pos += zDelta * 0.001f`，夹 `[obj+0x94, obj+0x98]` |
| `0x4D41C8` | `float 0.001f`（滚轮系数） |
| `0x412710` | `C2 10 00 ret 0x10` —— 大多数场景类 `+0x54` 的**空桩** |
