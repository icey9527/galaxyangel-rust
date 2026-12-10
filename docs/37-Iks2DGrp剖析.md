# Iks2DGrp.dll 剖析

> 目标文件：`D:\ga\Iks2DGrp.dll`（708,671 字节，PE32 / i386，imagebase `0x62080000`）
> 分析数据：`target/ida_pseudo/Iks2DGrp.c`（IDA 9.1 全量反编译，2887 函数，0 失败）
> 本文只记录**能在反编译或汇编里直接指认**的事实。凡推断，一律标「推断」；凡没查到，一律写「未确定」。

---

## 0 结论速览

`Iks2DGrp.dll` 是**整个游戏的 2D 显示层**。`.text` 568 KB，占全项目游戏代码约 26%，
除战斗以外的所有画面（标题、ADV 对话、舰内漫游、设置）都由它绘制。

它对外只暴露**三个类**：

| 类 | 方法数 | 职责 | 复刻时 |
|---|---|---|---|
| `CGMan` | 71 | **2D 精灵/文本/RAT 动画的总管** | **必须复刻**，这是核心 |
| `CDShow` | 20 | **DirectShow 视频播放器**（不是动画，不是打字机） | 可丢 |
| `CD3DCursor` | 16 | 硬件光标（D3D 画的鼠标指针） | 可丢 |

外加 8 个 `??0`/`??1`/`??4` 构造/析构/赋值符号和 `??_7CGMan@@6B@`（`CGMan` 的 vtable 本身也导出），
以及若干 `?ms_*` 静态数据，共 **115 个导出**。

> `DllEntryPoint`（`0x620A040B`）**不是导出函数**，它是 PE 的 `AddressOfEntryPoint`。
> 导出表里 115 个名字**全部有名**，没有 anonymous ordinal。

导出构成明细：

| 分组 | 条数 |
|---|---|
| `CGMan` 成员 | 71 |
| `CDShow` 成员 | 20 |
| `CD3DCursor` 成员 | 16 |
| `??0`/`??1`/`??4`（三类各自的 ctor/dtor/copy-assign） | 7 |
| `??_7CGMan@@6B@`（vtable 数据） | 1 |
| **合计** | **115** |

（71+20+16 里已含 `?ms_*` 静态数据成员：`?ms_cs@CGMan`、`?ms_dwState@CD3DCursor` 等 6 个。）

**最重要的一条**：`rt-rat-scene` 现在假设「数组顺序 = 绘制顺序」，**这是错的**。
原版把对象存在一棵以 **`(u32)priority` 升序**为键的红黑树里，渲染和更新都按树的**中序遍历**进行。
详见 §4。

**owner 四个问题的简答**（证据分别在 §4 / §3.6 / §5 / §6）：

| # | 问题 | 答案 | 节 |
|---|---|---|---|
| 1 | `CGMan::Render` 的绘制顺序是数组序还是 priority 排序？ | **priority 排序**（红黑树中序，`u32` 无符号升序，小的先画=在下面） | §4 |
| 2 | alpha 混合公式？有加色吗？ | `SRCBLEND=SRCALPHA(5)` / `DESTBLEND=INVSRCALPHA(6)` / `BLENDOP=ADD(1)`；**另有逐对象加色分支**：`DESTBLEND=ONE(2)` 当 `obj flags bit1` 置位 | §3.6 §3.7 |
| 3 | `SetEffect(1)` / `SetEffect(2)` 是什么？ | `1` = **淡入**（α `0 → 当前α`），`2` = **淡出**（α `当前α → 0`）；第 5 个参数是**时长 ms**，exe 传 `0xC8`=200ms；**引擎不计时**，靠 `UpdateObjects` 每帧推进 | §5 |
| 4 | 缩放原点是左上角还是 `centerX/centerY`？ | **不是左上角**。锚点由 `flags` 掩码选（`0x01/0x02/0x04` + `0x10/0x20/0x40`），或 `0x100` 用调用方传的 `D3DXVECTOR3*`；`.rat` 一律传 `0x100` + `centerX/centerY` | §6 |

---

## 1 导出表（115 个，按功能分组）

### 1.1 `CD3DCursor` — 硬件光标（16）

| 导出 | 地址 | 说明 |
|---|---|---|
| `??0CD3DCursor` | `62081020` | 构造 |
| `??1CD3DCursor` | `62081050` | 析构 |
| `SetCursor` | `620810C0` | 设置光标形状 |
| `SetCursorPos` | `62081310` | 设置光标位置 |
| `Update` | `620813D0` | 每帧更新 |
| `Render` | `62081420` | 绘制 |
| `Show` | `62081450` | 显隐 |
| `ValidateDevice` / `InvalidateDevice` | `620814B0` / `620814E0` | 设备丢失恢复 |
| `FilpToGDICursor` | `62081500` | 切回 GDI 光标 |
| `Is` / `Set` / `Reset` | `620815D0` / `620815E0` / `62081600` | 状态 |
| `??4CD3DCursor` | `62081620` | 赋值 |
| `ms_lpCursor` | `62123088` | 静态数据：光标资源 |
| `ms_dwState` | `6212308C` | 静态数据：状态 |
| `ms_hWnd` | `62123090` | 静态数据：窗口句柄 |
| `ms_lpd3dVertexBuf` | `62123094` | 静态数据：顶点缓冲 |

### 1.2 `CDShow` — DirectShow 视频播放器（20）

**这是被误判最多的一个类。** 名字像「show / 显示」，实际是**播电影**的：

```c
// CDShow::Load @ 0x620817F0
lea   esi, [ebp + 0x2c]
push  esi                                    ; ppv
push  offset riid        ; {56A868A9-0AD4-11CE-B03A-0020AF0BA770}
push  3                                      ; CLSCTX_INPROC_SERVER|...
push  0                                      ; pUnkOuter
push  offset rclsid      ; {E436EBB3-524F-11CE-9F53-0020AF0BA770}
call  ds:__imp_CoCreateInstance               ; ← 建 DirectShow FilterGraph
```

- `rclsid = {E436EBB3-524F-11CE-9F53-0020AF0BA770}` = **`CLSID_FilterGraph`**
- `riid = {56A868A9-0AD4-11CE-B03A-0020AF0BA770}` = `IID_IGraphBuilder`
- 后续 `QueryInterface` 到 `{56A868B1-...}`=`IMediaControl`、`{36B73880-...}`=`IMediaSeeking`

| 导出 | 地址 | 说明 |
|---|---|---|
| `??0CDShow` / `??1CDShow` | `62081630` / `62081680` | 构造 / 析构 |
| `Release_impl` | `62081690` | 释放 filter graph |
| `SetParentState` | `620817C0` | 设置父状态 |
| `Load` | `620817F0` | **建 FilterGraph 并加载影片** |
| `RcWidth` / `RcHeight` | `62081B20` / `62081B30` | 视频矩形尺寸 |
| `GetMovieLoaded` | `62081BC0` | 是否已加载 |
| `Play` / `Pause` / `Stop` / `Abort` | `62081BD0` / `62081C50` / `62081C70` / `62081CE0` | 传输控制 |
| `EndMovie` | `62081D00` | 结束 |
| `MovieWork` | `62081D50` | 每帧泵消息（`IMediaEvent`） |
| `CamouflageFile` | `62081E90` | **伪装文件名**（把影片改名成看起来无害的名字） |
| `sub_62082020` | `62082020` | **3926 B，全 DLL 第 4 大函数** — 真正的影片播放/等待循环 |
| `SetLastError` / `ResetLastError` / `GetLastError` | `62081B40` / `62081B50` / `62081BB0` | 错误码 |
| `Is` / `Set` / `Reset` / `Release` | `62081B60` / `62081B70` / `62081B80` / `62081BA0` | 状态 |

**结论**：`CDShow` 是 Windows DirectShow 的封装，**与打字机、sprite 动画毫无关系**。
`docs/34` 里打字机的结论不受影响。复刻时整个类可以丢弃（或者用系统播放器/直接放弃视频）。

### 1.3 `CGMan` — 2D 引擎总管（71）

按功能分组：

| 分类 | 导出（地址） |
|---|---|
| **构造/析构** | `??0CGMan` `62087F30`、`??1CGMan` `62088180`、`??_7CGMan@@6B@` `6210C45C`(vtable) |
| **生命周期** | `Init` `620884C0`、`Release` `62088620` |
| **每帧驱动** | `UpdateObjects` `620886F0`、`Render` `62088790` |
| **设备丢失** | `InvalidateDevice` `62088820`、`ValidateDevice` `62088910` |
| **对象管理** | `OpenGObj` `62088B30`、`OpenGObjFromCMem` `62088C50`、`CopyGObj` `62088E90`、`CloseGObj` `62088F50`、`SetGObjToList` `62088310`、`EnumGObj` `62088380` |
| **显隐/命中** | `Show` `62089020`、`IsShow` `620890B0`、`SetClickMode` `62089140`、`PtCanClick` `62088A00`、`GetRect` `62089F00`、`GetType` `62089F90`、`GetState` `62089DD0` |
| **变换** | `Move` `620891D0`、`SetPriority` `620892F0`、`GetPriority` `62089400`、`EnableTransform` `62089490`、`SetScale` `62089510`、`SetRotate` `62089590`、`SetTransform` `62089610` |
| **颜色/混合** | `SetDiffuseColor` `62089670`、`GetDiffuseColor` `620896E0`、`GetTextureFormat` `62089770`、`SetColorOp` `62089800`、`GetColorOp` `62089940`、`SetAlphaOp` `62089A10`、`GetAlphaOp` `62089B50`、`SetSaturation` `62089E60`、`SetEffect` `62089C20` |
| **文本** | `CreateTextObj` `6208A020`、`ResetText` `6208A130`、`SetFontSmooth` `6208A1E0`、`IsFontSmooth` `6208A240`、`SetFontTable` `6208A280`、`SetFontDefaultColor` `6208A2F0`、`SetFont` `6208A360`、`GetTextMetricsA` `6208A420` |
| **3D 图元** | `CreatePrimeObj` `6208A460`、`GetPrimeInfo` `6208A580`、`LockPrimeVertex` `6208A610` |
| **RAT 动画** | `Play` `6208A6C0`、`Stop` `6208A760` |
| **按钮/RAT 交互** | `EnableRatButton` `6208A7E0`、`EnumRatButtonID` `6208A890`、`GetNumRatButton` `6208A930`、`LockRatButton` `6208A9D0`、`SetRatExclusiveMode` `6208AA80`、`IsRatExclusive` `6208AB20`、`SetFocusRat` `6208ABC0` |
| **输入事件** | `OnLButtonDown` `6208AC70`、`OnLButtonUp` `6208ACE0`、`OnMouseMove` `6208AD50`、`OnRButtonDown` `6208ADC0`、`OnKeyDown` `6208AE30` |
| **状态/调试** | `SetLastError` `6208B500`、`ResetLastError` `6208B510`、`Is` `6208B520`、`Set` `6208B530`、`Reset` `6208B540`、`GetLastError` `6208B560`、`GetHWND` `6208B570`、`TextureToBmp` `62088B10`(空函数)、`ReportGObjStatus` `62088B20`(空函数) |
| **静态数据** | `ms_ref` `6211B344`、`ms_cs` `621230C8`（临界区） |

> `TextureToBmp`（`62088B10`）和 `ReportGObjStatus`（`62088B20`）都是 **1 字节函数**（`ret`），
> 是 release build 里被掏空的调试桩。不用复刻。

---

## 2 `CGMan` 类结构

### 2.1 vtable `??_7CGMan@@6B@` @ `0x6210C45C`

24 个槽位，实测内容：

```
[ 0] 0x6208B500  SetLastError
[ 1] 0x62088120  ??1CGMan
[ 2] 0x00000000  (纯虚)
[ 3] 0x00000000
[ 4] 0x00000000
[ 5] 0x6209FAEB  _purecall
[ 6] 0x6208BDB0
[ 7] 0x6209FAEB  _purecall
[ 8] 0x6209FAEB  _purecall
[ 9] 0x6209FAEB  _purecall
[10] 0x6209FAEB  _purecall
[11] 0x6209FAEB  _purecall
[12] 0x6209FAEB  _purecall
[13] 0x6209FAEB  _purecall
[14] 0x6209FAEB  _purecall
[15] 0x6208C5F0
[16] 0x00000000
[17] 0xFFFFFFFF
[18] 0x6211B1FC
[19] 0x6211B1F0
[20] 0x6211B1E0
[21] 0x6211B1D8
[22] 0x6211B1D4
[23] 0x6211B1C8
```

`0x6209FAEB` 是 VC7 的 `_purecall` 桩，形如：

```asm
0x6209FAEB  6a19   push 0x19
0x6209FAED  e8b6.. call 0x620A04A8    ; _CxxThrowException / abort 路径
0x6209FAF2  59     pop ecx
0x6209FAF3  c3     ret
```

槽 18–23 指向 `.data` 里的地址（`0x6211B1xx`），是静态成员数组/字符串，不是函数。

### 2.2 实例字段（**经反编译+汇编双重确认**）

`CGMan` 的 `this` 是 `int*`，下面用**字节偏移**给：

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | vtable* | ← `off_6210C470` 起 | `sub_6208BD20` |
| `+0x04` | `u32` flags | **bit31 = 已 Init**；bit2 = 设备丢失 | `Render`: `test eax,0x80000000`；`Init`: `*((_DWORD*)this+1) \|= 0x80000000` |
| `+0x0C` | `IDirect3DDevice8*` | D3D 设备 | `Init`: `*((_DWORD*)this+3) = a3` |
| `+0x10` | `void*` | **顶点缓冲句柄**（`CreateVertexBuffer` 产物） | `Init`: 传给 `CreateVertexBuffer(..., this+16)` |
| `+0x18` | `HWND` | 窗口 | `Init`: `*((_DWORD*)this+6) = hWnd` |
| `+0x1C` | `Tree*` | **对象树根**（有序 map） | `Render`/`UpdateObjects` 都读它 |

> ⚠ **纠正**：`Render` 里 `if (*(_DWORD *)(v2 + 12))` 中的 `v2 = *(this+0x1C)`，
> 所以判断的是 `tree+0x0C`，**不是 `CGMan+0x1C` 的内容空不空**。`tree+0x0C` 是树的大小（size）。

### 2.2b GObj（对象）字段表

所有对象（`CGSpriteObj` / `CGTexObj` / `CGRatObj` / 文本对象…）共享前缀。
**基类构造函数 `sub_6208BD20` 把 `this` 直接当 `tagRECT*` 用**，这是最硬的布局证据：

```c
// sub_6208BD20  6208BD20..6208BDA2 (130 B)
struct tagRECT *__thiscall sub_6208BD20(struct tagRECT *this)
{
  this->right = 0;                          // +0x08
  this->bottom = 0;                         // +0x0C
  LOBYTE(this[1].left) = v3;                // +0x10
  this[1].top = 0;    this[1].right = 0;    // +0x14 / +0x18
  this[1].bottom = 0;                       // +0x1C
  SetRectEmpty(this + 2);                   // ★ +0x20..+0x2F = tagRECT（GetRect 的那个）
  this[3].left = 0;  this[3].top = 0;       // +0x30 / +0x34
  this[3].right = 0; this[3].bottom = 0;    // +0x38 / +0x3C
  this[4].left = 0;                         // +0x40
  LOBYTE(this[4].top) = 0; BYTE1/HIBYTE...  // +0x44..+0x47
  this[4].right = -1;                       // +0x48 = -1
  this[4].bottom = -1;                      // +0x4C = -1
  this[5].left = 0;                         // +0x50
  this->left = (LONG)&off_6210C470;         // +0x00 vtable
  InterlockedIncrement(&dword_6211B39C);
  this->top = (LONG)this;                   // ★ +0x04 = 自指针
  return this;
}
```

`sub_62087330` 里的 `SetRect` 调用**证明了 RECT 的 right/bottom 存的是宽高**：

```c
SetRect((LPRECT)(this + 32), 0, 0, v26, v24);   // SetRect(&rect@0x20, 0,0, W, H)
v25 = *(_DWORD *)(this + 36);
*(_DWORD *)(this + 48) = *(_DWORD *)(this + 32);   // +0x30 ← +0x20
*(_DWORD *)(this + 52) = v25;                      // +0x34 ← +0x24
```

`SetRect` 的第 4/5 参数是 `right`/`bottom`，这里传的是**宽 `v26` 和 高 `v24`**
（来自 `this+132`/`this+136`，即图片尺寸）⇒ **`rect.right`/`rect.bottom` 是宽/高**，
`+0x30/+0x34` 是它们的副本（`left`/`top` 的副本同理）。

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | vtable* | 派生类 vtable | `sub_6208BD20` |
| `+0x04` | `GObj*` | **自指针**（`this->top = this`） | `sub_6208BD20` |
| `+0x08` | `u32` flags | bit0=剔除；bit1=**加色混合**；`0x10`=自定义矩阵；`0x1000`=可见；`0x2000`=需重建；`0x200000`=清标志 | §3.3 / §3.7 / `sub_6208E2C0` |
| `+0x0C` | **`u32` priority** | **排序主键** | `GetPriority` 直接 `return [obj+0xC]`；比较器 `sub_6208BC20` |
| `+0x10` | `u8` | flags 高位 / 小字段 | `LOBYTE(this[1].left) = v3` |
| `+0x14`..`+0x1C` | — | 清零 | `sub_6208BD20` |
| `+0x20` | **`tagRECT`** | `{left, top, right, bottom}`，**`right`/`bottom` = 宽/高** | `SetRectEmpty(this+2)`；`SetRect(&@0x20, 0,0,W,H)`；`GetRect`(slot8) 拷 16 字节 |
| `+0x30` | `i32` | = `rect.left`（`+0x20` 的副本） | `*(this+48) = *(this+32)` in `sub_62087330` |
| `+0x34` | `i32` | = `rect.top`（`+0x24` 的副本） | `*(this+52) = *(this+36)` |
| `+0x38` | `i32` | = `rect.right` = **宽** | `this[3].right` |
| `+0x3C` | `i32` | = `rect.bottom` = **高** | `this[3].bottom` |
| `+0x40` | `i32` | 独立字段（`this[4].left`） | `sub_6208BD20` |
| `+0x44`..`+0x47` | `u8[4]` | **effect 起止 α 字节** | §5.1 |
| `+0x48` | `i32` | **初始 = `-1`**；运行时 = 当前 diffuse / 声音或状态 | `this[4].right = -1`；`0x6208E2FE` |
| `+0x4C` | `i32` | **初始 = `-1`**；运行时 = 目标 diffuse | `this[4].bottom = -1` |
| `+0x54`..`+0x5C` | `u32` | 纹理阶段状态缓存 | `sub_6208DF00` |
| `+0x6C` | `void*` | **变换结构指针**（`blk`） | `sub_6208EEE0` / `sub_6208EF80` |
| `+0x70` | `u32` | 子对象计数/标志（`GetType` 类小函数返回它） | `0x62087B60`：`mov eax,[ecx+0x70]; ret` |
| `+0x74` | `std::vector<void*>` | **shape 数组**（`CGSpriteObj` 用） | `sub_6208D7D0`：`[obj+0x74]+4/+8` = begin/end |
| `+0x78` | `u32` | **diffuse 颜色（ARGB，高字节 = α）** | `SetEffect`: `HIBYTE(v6[30])` |
| `+0x7C` | `u32` | flags（RAT：1=重算 2=播放中 4=到终点 8=一次性） | §7.3 |
| `+0x80` | `void*` | 变换矩阵块（`blk+0x50` = `D3DXMATRIX`，`sub_6208EEE0` 输出） | `sub_6208EEE0`：`v2+80` |
| `+0x8C` | `CGColl*` | **子对象集合**（`CGRatObj` 用） | `sub_62094DC0`：`[obj+0x8C]` → `EnumGObj` |

> `+0x48/+0x4C` 初值是 `-1` 而不是 0，这解释了为什么 `sub_620950C0` 里
> `v43[7] > -1` 用作「有没有 soundID」的判据（§8.3）—— 同一个 -1 哨兵模式。

### 2.3 对象树（**不是数组**）

`+0x1C` 指向一个 `std::map`-风格的红黑树。**节点布局（已用汇编逐条确认）**：

```
struct Node {          // 每个节点，从 sub_6208D700 的汇编读出
    Node* left;        // +0x00
    Node* parent;      // +0x04
    Node* right;       // +0x08
    void* obj;         // +0x0C   ★ 真正的 GObj 指针（不是键！）
};
```

**证据 —— `sub_6208D700` 的汇编（`0x6208D71A`–`0x6208D77D`）**：

```asm
0x6208D71A  mov  edx, [esp+8]        ; edx = a1 = 树
0x6208D720  mov  edi, [edx+4]        ; edi = 树+0x04 = head 节点
0x6208D723  mov  esi, [edi]          ; esi = head->left = 第一个节点（最左 = 最小）
0x6208D725  cmp  esi, edi            ; 回到 head 就是遍历结束
0x6208D729  mov  ecx, [esi+0xc]      ; ★ ecx = node+0x0C = GObj 指针
0x6208D730  push edx
0x6208D731  mov  eax, [ecx]          ; eax = GObj->vtable
0x6208D733  call [eax+0x48]          ; ★ 对 GObj 调 vtable+0x48
0x6208D73A  shl  eax, 5              ; 返回值 * 32 = 字节数
0x6208D73D  add  ecx, eax            ; 顶点写出指针 += 字节数
```

后续（`0x6208D743`–`0x6208D77D`）是标准的红黑树**中序后继**：

```asm
0x6208D743  mov  eax, [esi+8]        ; right
0x6208D746  mov  ecx, [0x621230f0]   ; nil 哨兵
0x6208D74C  cmp  eax, ecx
0x6208D74E  je   0x6208D762          ; right 是 nil → 向上找
0x6208D750  mov  esi, eax            ; 否则一路向左到底
0x6208D752  mov  eax, [esi]
...
0x6208D762  mov  eax, [esi+4]        ; parent
0x6208D765  cmp  esi, [eax+8]        ; 若我是父的右子 → 继续上溯
...
```

**中序遍历 = 升序 = `priority` 从小到大。**

树头（`tree+0x04` = head 节点）的 `left` = 最左（最小），`right` = 最右（最大），
`parent` = 根；nil 哨兵是全局 `dword_621230F0`。这是 MSVC 7.0 `std::map` 的标准实现。

### 2.4 生命周期

```c
// CGMan::Init @ 0x620884C0  (伪代码，已核对汇编)
int CGMan::Init(CGMan *this, HWND hWnd, IDirect3DDevice8 *a3, unsigned a4)
{
    EnterCriticalSection(&CGMan::ms_cs);
    if ( *((int *)this + 1) >= 0 ) {              // 未初始化
        if ( IsWindow(hWnd) ) {
            if ( a3 ) {
                *((_DWORD *)this + 6) = hWnd;     // +0x18
                *((_DWORD *)this + 3) = a3;       // +0x0C
                a3->AddRef();                      // vtable+4
                a3->GetDeviceCaps(caps);           // vtable+28
                if ( caps.RasterCaps 合法 ) {      // v8[28] >= 0
                    flags &= ~4;  pool = 2;
                } else {
                    flags |= 4;   pool = 1;
                }
                // 建顶点缓冲：<> 452 = FVF
                a3->CreateVertexBuffer(a4 * dword_621230E0, 8, 452, pool,
                                       (IDirect3DVertexBuffer8**)this + 4);  // → +0x10
                flags |= 0x80000000;               // ★ 标记已初始化
                return 0;
            }
            return -250806270;                     // 0xF10B0402
        }
        return -250806271;                         // 0xF10B0401
    }
    return -250806272;                             // 0xF10B0400
}
```

**`FVF = 452 = 0x1C4`** = `D3DFVF_XYZRHW(0x04) | D3DFVF_DIFFUSE(0x40) | D3DFVF_SPECULAR(0x80) | D3DFVF_TEX1(0x100)`
⇒ 顶点是**屏幕空间预变换**的：`{ float x,y,z,w; DWORD diffuse; DWORD specular; float u,v; }` = **32 字节**。

这是理解整条绘制管线的钥匙：**原版不在 GPU 做变换，几何体在 CPU 侧烤好成屏幕坐标再塞进顶点缓冲。**

---

## 3 绘制管线

### 3.1 两趟结构

```c
// CGMan::Render @ 0x62088790  —  只有 131 字节，确实是壳
int CGMan::Render(CGMan *this)
{
    EnterCriticalSection(&CGMan::ms_cs);
    if ( *((int *)this + 1) < 0 ) {                    // +0x04 & 0x80000000
        v2 = *((_DWORD *)this + 7);                    // +0x1C  树
        if ( *(_DWORD *)(v2 + 12) ) {                  // tree+0x0C = size != 0
            if ( *((_DWORD *)this + 4) ) {             // +0x10  顶点缓冲
                sub_6208D700(v2, *((_DWORD *)this + 4));   // ★ 第 1 趟：填顶点
                sub_6208DA00(*((_DWORD *)this + 7), *((_DWORD *)this + 4)); // ★ 第 2 趟：画
            }
        }
    }
    LeaveCriticalSection(&CGMan::ms_cs);
    return 0;
}
```

注意 `sub_6208DA00(a1=tree, a2=vb)` —— 第 2 趟才需要顶点缓冲。

### 3.2 第 1 趟 `sub_6208D700` — 按 priority 顺序烤顶点

```c
int sub_6208D700(int tree, int vb)
{
    result = (*(vb_vtbl + 44))(vb, 0, 0, &a2, 0);      // IDirect3DVertexBuffer8::Lock
    if ( result >= 0 ) {
        v4 = *(tree + 4);                               // root
        v5 = *v4;
        while ( v5 != v4 ) {                            // 中序遍历
            v6 = (*(obj_vtbl + 72))(obj, a2);           // vtable+0x48 → 写 6 顶点/quad，返回顶点数
            a2 += 32 * v6;                              // ★ 32 字节/顶点
            /* ...标准红黑树中序后继... */
        }
        return (*(vb_vtbl + 48))(vb);                   // Unlock
    }
    return result;
}
```

**这是「绘制顺序」的唯一真相**：
所有对象的顶点按 `priority` 升序**依次 memcpy 进同一个顶点缓冲**，然后**一次** `DrawPrimitive` 提交。
没有逐对象的 z 排序、没有按对象分趟绘制、没有深度缓冲排序 ——
**顺序完全由顶点写入顺序（= priority 升序）决定**，后面的覆盖前面的。

### 3.3 单个 sprite 的顶点生成 `sub_6208D7D0`

```c
int __thiscall sub_6208D7D0(_DWORD *this, char *dest)
{
    v2 = this[2] & 0xFFDFFFFF;          // 清 bit 0x00200000
    this[2] = v2;
    if ( (v2 & 1) != 0 || (v2 & 0x1000) == 0 )
        return 0;                        // ★ bit0=剔除 / bit0x1000=可见，否则不画
    v3 = this[29];                       // +0x74  shape 数组
    v6 = *(_DWORD *)(v3 + 4);            // begin
    if ( v6 ) v12 = (*(_DWORD *)(v3 + 8) - v6) >> 2;   // (end-begin)/4 = 元素个数
    for ( i = 0; i < v12; ++i ) {
        v10 = *(*(this[29] + 4) + 4 * i) + 76;         // shape + 0x4C  顶点数据
        qmemcpy(dest + 0,   v10 + 0,   0x20);          // V0
        qmemcpy(dest + 32,  v10 + 32,  0x20);          // V1
        qmemcpy(dest + 64,  v10 + 64,  0x20);          // V2
        qmemcpy(dest + 96,  v10 + 32,  0x20);          // V1  (重复)
        qmemcpy(dest + 128, v10 + 64,  0x20);          // V2  (重复)
        qmemcpy(dest + 160, v10 + 96,  0x20);          // V3
        result += 6;
        dest += 192;
    }
    return result;                       // 返回顶点总数
}
```

**每个 shape = 1 个 quad = 4 个源顶点 → 展开成 6 个顶点**（三角形 `(0,1,2)` + `(1,2,3)`），
即 `DrawPrimitive(D3DPT_TRIANGLELIST)` 语义，不用索引缓冲。

> 6 个 `qmemcpy` 是 4 个源顶点的**交织复制**，顺序是 `0,1,2,1,2,3`。这是 quad 拆两三角形的标准做法。

### 3.4 单个对象入口 `vtable+0x48`

`sub_6208D7D0` 是 **T32/TAN 系（贴图精灵）** 的 `vtable+0x48` 实现（见 `0x6210C4CC` vtable 的 slot 18 附近）。

`CGRatObj` 的 `vtable+0x48` 是 `0x62094DC0`，逻辑是**递归**：

```c
int __thiscall CGRatObj_draw(int this, int dest)
{
    flags = *(this + 8);
    flags &= 0xFFDFFFFF;
    *(this + 8) = flags;
    if ( (flags & 1) != 0 ) return 0;             // 剔除
    if ( (flags & 0x1000) == 0 ) return 0;        // 不可见
    ecx = *(this + 0x8C);                         // 子对象集合 CGColl
    eax = CGMan::EnumGObj(ecx);                   // 取第一个子对象
    esi = 0;
    while ( eax ) {
        v = (*(eax_vtbl + 0x48))(eax, dest + esi * 32);   // ★ 子对象自己写顶点
        esi += v;
        eax = CGMan::EnumGObj(ecx);               // 下一个
    }
    return esi;
}
```

即 **`CGRatObj` 是容器，本身不产生顶点，把活派给 `+0x8C` 的子对象集合**。
这解释了 `.rat` 一个动画对象如何持有多个 sprite。

### 3.5 第 2 趟 `sub_6208DA00` — 设状态并提交

```c
// 汇编 0x6208D9E8..0x6208DB38
IDirect3DDevice8 *sub_6208DA00(int tree, int vb)
{
    result = *(tree + 12);
    if ( result && dword_6212313C ) {                  // dword_6212313C = 设备单例
        sub_6208D8D0(1);                                // 开批
        (*(dev_vtbl + 0x14C))(dword_6212313C, 0, vb, dword_62123138);  // ★ 提交图元
        for ( 每个对象 ) (*(obj_vtbl + 0x38))(obj);     // vtable+0x38 → 收尾/统计
        if ( *(dword_62123140 + 12) ) { /* 处理 overlay 层 */ }
        return sub_6208D8D0(0);                         // 关批
    }
    return result;
}
```

**提交调用（`0x6208DA33`）的精确形态**：

```asm
0x6208DA25  mov  edx, [0x62123138]   ; ★ 顶点数
0x6208DA2B  mov  eax, [0x6212313C]   ; 设备
0x6208DA31  mov  ecx, [eax]          ; vtable
0x6208DA33  push edx                 ; arg3 = 顶点数
0x6208DA34  push [esp+0Ch+arg_4]     ; arg2 = 顶点缓冲
0x6208DA38  push 0                   ; arg1 = 0（PrimitiveType 之外的占位）
0x6208DA39  push eax                 ; this = 设备
0x6208DA3A  call [ecx+0x14C]         ; ★ DrawPrimitive
```

- `dword_62123138` = **本帧累计顶点数**。只在 `0x6208DA25`、`0x6208DB1B` 两处被读，**全 DLL 无写入点**
  ⇒ 它是**外部（exe 或别的 DLL）直接改的内存**，属于隐式全局契约。
- 调用形态是 `(dev, 0, vb, count)` 4 参数，但 D3D8 的 `DrawPrimitive` 是 4 参数
  `(PrimitiveType, MinVertexIndex, NumVertices)` —— 参数位置对不上，说明 `dev` 是 `+0x20` 偏移的包装对象，
  且这个 dispatch 可能绑定到别的方法（如 `DrawPrimitiveUP` 变体）。**具体绑定未确定**（§14 #11）。

`dword_62123140` 是一个 12-dword 的状态块，`sub_6208D8D0` 在开批时填
（`0x6208D941`–`0x6208D976`，与会话缓存做比较以实现状态去重）：

```c
*(blk + 0x00) = 0;  *(blk + 0x04) = 4;   *(blk + 0x08) = 0;
*(blk + 0x0C) = 0;  *(blk + 0x10) = 0;   *(blk + 0x14) = 0;
*(blk + 0x18) = 4;  *(blk + 0x1C) = 2;   *(blk + 0x20) = 0;
*(blk + 0x24) = 4;  *(blk + 0x28) = 2;   *(blk + 0x2C) = 0;
```

`sub_6208DF00` 结尾的 `SetTextureStageState` 序列（`dev+0xFC`）。
汇编形态是 `push value ; push type ; push stage ; push dev ; call [ecx+0xFC]`
（`0x6208E09C`–`0x6208E1B6`，全部 `stage = 0`）：

| 地址 | stage | type | value | D3DTSS 常量 | 含义 |
|---|---|---|---|---|---|
| `0x6208E0AA` | 0 | 1 | 4 | `COLOROP` | `D3DTOP_MODULATE` |
| `0x6208E0BE` | 0 | 2 | 2 | `COLORARG1` | `D3DTA_TEXTURE` |
| `0x6208E0D2` | 0 | 3 | 0 | `COLORARG2` | `D3DTA_DIFFUSE` |
| `0x6208E0E6` | 0 | 4 | 4 | `ALPHAOP` | `D3DTOP_MODULATE` |
| `0x6208E0FA` | 0 | 5 | 2 | `ALPHAARG1` | `D3DTA_TEXTURE` |
| `0x6208E10E` | 0 | 6 | 0 | `ALPHAARG2` | `D3DTA_DIFFUSE` |
| `0x6208E12D` | 0 | 13 | 动态 | `TEXTURETRANSFORMFLAGS` | `(flags & 4 \| 2) >> 1` |
| `0x6208E14C` | 0 | 14 | 动态 | `TEXCOORDINDEX` | 同上 |
| `0x6208E160` | 0 | 17 | 2 | `COLORARG0`? | 未确定 |
| `0x6208E174` | 0 | 16 | 2 | `ALPHAARG0`? | 未确定 |
| `0x6208E188` | 0 | 18 | 0 | `RESULTARG`? | 未确定 |
| `0x6208E19C` | 0 | 20 | 0 | — | 未确定 |
| `0x6208E1B0` | 0 | 19 | 0 | — | 未确定 |

⇒ **颜色 = 纹理 × 顶点色（`MODULATE`），Alpha = 纹理.α × 顶点.α**。
这就是 sprite 的 tint/alpha 生效处 —— 顶点 diffuse 的 α 直接来自 `[obj+0x78]` 的高字节。

> 注：type 13/14/17/18/19/20 的常量名按 D3D8 `D3DTSS_*` 排序推断，
> 但 type 16/17 传 2、18/19/20 传 0 的语义**未确定**（见 §14 #3）。
> 不影响 `MODULATE × DIFFUSE` 这个主结论。

### 3.6 混合状态 `sub_6208DF00`（724 B，纯 SetRenderState 序列）

**这就是 alpha 混合公式的答案。** 全部 20 次 `SetRenderState`（通过 `dev+0xC8`），
参数由 `target/r2d/rsargs.py 0xc8` 从汇编直接抽出（`push Value ; push State ; push this`）：

| 调用地址 | D3DRS | 值 | 常量名 |
|---|---|---|---|
| `0x6208DF40` | 27 | **1** | `ALPHABLENDENABLE = TRUE` ★ |
| `0x6208DF52` | 15 | **1** | `ALPHATESTENABLE = TRUE` ★ |
| `0x6208DF64` | 24 | **0** | `ALPHAREF = 0` ★ |
| `0x6208DF76` | 25 | **5** | `ALPHAFUNC = D3DCMP_GREATER` ★ |
| `0x6208DF8B` | 171 | **1** | `BLENDOP = D3DBLENDOP_ADD` ★ |
| `0x6208DF9D` | 19 | **5** | `SRCBLEND = D3DBLEND_SRCALPHA` ★ |
| `0x6208DFAF` | 20 | **6** | `DESTBLEND = D3DBLEND_INVSRCALPHA` ★ |
| `0x6208DFC4` | 141 | 1 | `TEXTUREFACTOR` 相关 |
| `0x6208DFD9` | 145 | 1 | `TEXTURESTAGESTATE` 相关 |
| `0x6208DFEB` | 29 | **0** | `SPECULARENABLE = FALSE` |
| `0x6208DFFD` | 8 | 3 | `FILLMODE = D3DFILL_SOLID` |
| `0x6208E00F` | 9 | 2 | `SHADEMODE = D3DSHADE_GOURAUD` |
| `0x6208E021` | 52 | 0 | `STENCILENABLE = FALSE` |
| `0x6208E033` | 22 | 1 | `CULLMODE = D3DCULL_NONE` |
| `0x6208E045` | 26 | 1 | `DITHERENABLE = TRUE` |
| `0x6208E057` | 28 | 0 | `FOGENABLE = FALSE` |
| `0x6208E06C` | 136 | 1 | 纹理过滤/寻址 |
| `0x6208E081` | 137 | 0 | 纹理过滤/寻址 |
| `0x6208E096` | 161 | 0 | 未确定（`?161`） |

> ⚠ 早期我按「`+0x20` 偏移」推过一版映射，把 state 号和值对错了。**上表是脚本从
> 汇编 `push` 序列直接读出来的，是准的**（`0x6208DF40` 那行 `pushed: 1 ; 0x1b` ⇒
> `Value=1, State=0x1b=27`，即 `ALPHABLENDENABLE=1`）。

**结论（确认，非推断）**：

```
ALPHABLENDENABLE = TRUE              (27 = 1)
SRCBLEND         = D3DBLEND_SRCALPHA     (19 = 5)
DESTBLEND        = D3DBLEND_INVSRCALPHA  (20 = 6)
BLENDOP          = D3DBLENDOP_ADD        (171 = 1)
ALPHATESTENABLE  = TRUE              (15 = 1)
ALPHAFUNC        = D3DCMP_GREATER    (25 = 5)
ALPHAREF         = 0                 (24 = 0)
CULLMODE         = D3DCULL_NONE      (22 = 1)
ZENABLE          = 默认（未显式设置）
```

即 **标准 `src_alpha / one_minus_src_alpha` 线性插值**。
`alpha == 0` 的像素被 alpha test 整片丢弃（`GREATER 0`）。

> **关于深度测试**：`sub_6208DF00` 里**没有** `ZENABLE`（27 号是 `ALPHABLENDENABLE`，不是 `ZENABLE`）。
> 原版靠 **priority 顺序 + 顶点自带 z/w（`XYZRHW`）** 实现遮挡，**不靠 z-buffer 排序**。
> 具体是否开 `ZENABLE`、是否写深度，**未确定** —— 需要把 `dev+0xD8` / `dev+0x130`
> 等非 `+0xC8` 的设备调用也逐个解出来（见 §14 #11）。

### 3.7 加色路径：存在，且是**逐对象**的

`0x6208DCB3` 附近，位于**逐对象绘制路径内**（同函数里 `0x6208DC87` 调 `SetTexture` `+0xF4`，
`0x6208DCA7` 调 `DrawIndexedPrimitive` `+0x118`）：

```asm
0x6208DCB3  ...                        ; if ([stateblock+0x14] != [esp+0x2C])
0x6208DCB7  mov  edx, [obj+8]
0x6208DCBA  not  edx
0x6208DCBC  and  edx, 2                ; edx = (~flags) & 2
0x6208DCBF  or   edx, 1                ; edx |= 1
0x6208DCC2  shl  edx, 1                ; edx = ((~flags & 2) | 1) << 1
0x6208DCC5  push edx
0x6208DCC6  push 20                    ; D3DRS_DESTBLEND
0x6208DCC8  call [dev+0xC8]            ; SetRenderState
```

推演：

| `flags & 0x02` | `edx` | `DESTBLEND` | 效果 |
|---|---|---|---|
| **0**（普通） | `((1\|1)<<1)=4`… → 实际取 `((~0 &2)=2 \|1)=3 <<1 = 6` | **6 = `INVSRCALPHA`** | 标准 alpha 混合 |
| **1**（置位） | `((~2&2)=0 \|1)=1 <<1 = 2` | **2 = `D3DBLEND_ONE`** | **加色 `SRC=SRCALPHA, DEST=ONE`** |

> ⚠ 上表第一行里 `~0 & 2 = 2`，`2|1 = 3`，`3<<1 = 6` ✓；第二行 `~1 & 2`：`flags&2` 为真时
> `~flags` 的 bit1 为 0，`0|1=1`，`1<<1=2` ✓。两边都自洽。

`SRCBLEND`（19）在这一段**不动**，仍是 `SRCALPHA`。

⇒ **加色混合的开关是对象 `[obj+8]` 的 bit 1（`0x02`）**，
即 `SetEffect` 家族里 effect 3/5 设的 `v9 = 0x2000000 / 0x3000000`（见 §5）。
`rt-gfx` 若要支持 `SetEffect(3..6)`，必须实现这条 `SRCALPHA / ONE` 分支。

---

## 4 绘制顺序（**owner 问题 1 的答案**）

### 4.1 结论

**「数组顺序 = 绘制顺序」是错的。**

原版**没有数组**。所有 GObj 存在一棵有序红黑树里，排序主键是对象自己的 **`u32 priority`**（在 GObj 的偏移 **`+0x0C`**）。

- `CGMan::Render` → `sub_6208D700` 中序遍历树 ⇒ **`priority` 升序依次写顶点**
- `CGMan::UpdateObjects` 中序遍历**同一棵树** ⇒ **更新顺序也等于 priority 顺序**

**`priority` 小 = 先画 = 在下面（被覆盖）。`priority` 大 = 后画 = 在上面。**

### 4.2 比较器 `sub_6208BC20`

**关键**：比较器的两个输入**都是 GObj 指针**（不是树节点）。
`sub_6208BC20(ecx = objA, [esp+8] = objB)`：

```asm
0x6208BC20  mov  eax, [ecx+0x0C]     ; ★ objA->priority
0x6208BC24  mov  esi, [esp+8]        ; esi = objB
0x6208BC28  mov  edx, [esi+0x0C]     ; ★ objB->priority
0x6208BC2B  cmp  eax, edx
0x6208BC2D  jae  0x6208BC35          ; ★ 无符号比较
0x6208BC2F  mov  al, 1 ; ret 4       ; a < b
0x6208BC35  jbe  0x6208BC3D
0x6208BC37  xor  al, al ; ret 4      ; a > b

; ---- 主键平手，看次键 ----
0x6208BC3D  mov  eax, [ecx+0x2C]     ; ★ objA->+0x2C
0x6208BC40  mov  edx, [esi+0x2C]     ; ★ objB->+0x2C
0x6208BC43  cmp  eax, edx
0x6208BC45  jge  0x6208BC4D          ; ★ 有符号比较
0x6208BC47  mov  al, 1 ; ret 4
0x6208BC4D  jle  0x6208BC55
0x6208BC4F  xor  al, al ; ret 4

; ---- 次键也平手，退化为对象地址比较 ----
0x6208BC55  cmp  ecx, esi
0x6208BC57  sbb  eax, eax
0x6208BC5A  neg  eax                 ; 返回 0 / 1
0x6208BC5C  ret  4
```

所以排序键是：

| 优先级 | 字段 | 类型 | 位置 |
|---|---|---|---|
| 主键 | **`obj + 0x0C`** = **priority** | `u32` 无符号 | `GetPriority` 直接 `return [obj+0xC]` |
| 次键 | `obj + 0x2C` | `i32` 有符号 | 见下 |
| 兜底 | 对象指针 `objA < objB` | 指针 | 堆地址，不可预测 |

**`obj+0x0C` 就是 priority 的直接证据 —— `CGMan::GetPriority`（`0x62089400`）**：

```asm
0x62089436  call 0x6208f1c0          ; 句柄 → 对象
0x62089443  mov  esi, [eax+0x0c]     ; ★ 直接读 obj+0x0C
0x62089451  mov  eax, esi            ; 作为返回值
0x62089462  ret  4
```

对比 `CGMan::SetPriority`（`0x620892F0`）：它不直接写 `obj+0x0C`，而是
**erase + 重新 insert**（`sub_6208BC80` 删、`sub_6208AEA0` 插），因为 `+0x0C` 是红黑树的排序键，
就地改会破坏树序。这就是为什么 `Move`（`0x620891D0`）也要走同样的 erase+insert —— 参 §4.4。

**次键 `obj+0x2C`**：对普通 RAT/T 系对象，只找到基类构造 `sub_6208BD20` 的清零
（它把 `+0x20..+0x2C` 当 `tagRECT` 一起 `SetRectEmpty`），没有找到专门 setter
⇒ 实际恒为 0 ⇒ 次键不起作用 ⇒ 同 priority 时退化为**指针序（受堆地址影响）**
⇒ **同一 priority 的多个对象之间的绘制顺序不保证稳定。**

> 注意 `obj+0x2C` 对基类 `CGSpriteObj` 是 `RECT.bottom`（= 高），不是「优先级次键」。
> 比较器复用了这个字段，但普通对象从不设它，所以恒 0。见 §13 陷阱 2。

### 4.3 exe 实际用的 priority 值

`GA_chs_window.exe` 里有 89 处 `SetPriority` 调用，其中硬编码常量（经 IDA 查证）：

| 调用点 | 立即数 | 用途 |
|---|---|---|
| `0x408AC1` | `0x70000000` | 大图/背景层 |
| `0x408BA1` | `0x70000000` | 3D 图元（`CreatePrimeObj` 之后） |
| `0x4090D5` | `0x70000000` | 同上 |
| `0x4090F9` | `0x30000000` | 叠加层 |
| `0x422C8E` | `0x0000F000` | **文本对象**（`CreateTextObj` 之后） |
| `0x422CD3` | `0x0000F000` | **文本对象** |

```asm
0x00422C6E  push    offset asc_4E31F8       ; "  "
0x00422C71  call    ds:?CreateTextObj@CGMan@@...
0x00422C85  mov     ecx, [ebp+24h]
0x00422C88  push    0F000h                  ; ★ priority = 0xF000
0x00422C8D  push    eax
0x00422C8E  call    ebx                     ; CGMan::SetPriority
```

⇒ 文本永远在 `0xF000`，图片/图元在 `0x30000000`/`0x70000000`。
**数值是 32 位「层号左移」，不是小整数**，这解释了 `rt-rat-scene` 看到的「`0x7201`/`0x8202`/`0xDA01` 形状可疑」—— 那本来就不是设计成连续小整数的。

### 4.4 `.rat` 头里的 `priority` 就是它

`docs/28` 已确认 `CGRatObj::Open` 里 `this[3] = *(u32*)(v6 + 16)`（`.rat` 头 `+0x10`）。
`this[3]` = **`+0x0C`** —— 与比较器主键**完全一致**。

⇒ **`.rat` 头的 `priority` 直接决定该 RAT 对象在全局绘制顺序中的位置。**
这不是「不透明元数据」，它是**关键渲染参数**。

---

## 5 `SetEffect` 的语义（**owner 问题 3 的答案**）

### 5.1 签名与实现

```c
// CGMan::SetEffect @ 0x62089C20   导出名：
//   ?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z
//   = SetEffect(void* hGObj, GOBJ_EFFECT e, unsigned k1, unsigned k2, unsigned k3)
int __stdcall CGMan::SetEffect(int a1, int a2, int a3, int a4, char a5)   // IDA 参数命名错位
{
    EnterCriticalSection(&CGMan::ms_cs);
    v5 = sub_6208F1C0(a1);              // 句柄 → 对象
    if ( !v5 ) { Leave; return 0xF1FFFF03; }   // -234881025
    if ( (*(v5_vtbl + 36))(v5) == 0x2000 ) {   // GetType()==0x2000 ⇒ 3D prime object
        v7 = (*(v5_vtbl + 20))(v5, a2, 0,0,0,0);   // 直接转发
        Leave; return v7;
    }
    v9 = a2;      // 默认：效果号 → 参数1
    v11 = 0;      // 参数2
    LOBYTE(a1) = 0; // 参数3
    switch ( a2 ) {
      case 1: v9=0x1000000; v11=0;              LOBYTE(a1)=HIBYTE(v6[30]); break;  // +0x78 的 α
      case 2: v9=0x1000000; v11=HIBYTE(v6[30]); LOBYTE(a1)=0;              break;
      case 3: v9=0x2000000; v11=0;              LOBYTE(a1)=0xFF;           break;
      case 4: v9=0x2000000; v11=0xFF;           LOBYTE(a1)=0;              break;
      case 5: v9=0x3000000; v11=0;              LOBYTE(a1)=0xFF;           break;
      case 6: v9=0x3000000; v11=0xFF;           LOBYTE(a1)=0;              break;
      case 8: LOBYTE(a1)=a5;  break;           // a5 = 调用者的 k3 低字节
      case 9: LOBYTE(a1)=a5;  break;
      default: break;
    }
    v10 = (*(v5_vtbl + 20))(v5, v9, a4, v11, a1, a3);
    Leave; return v10;
}
```

跳转表 `0x62089DA8`（9 项）：`[0]=0x62089CC9 [1]=0x62089CDE [2]=0x62089CF3 [3]=0x62089D03
[4]=0x62089D13 [5]=0x62089D23 [6]=0x62089D45(no-op) [7]=0x62089D33 [8]=0x62089D3D`

### 5.2 参数映射（**`k1` 是时长，但它是第 3 个导出参数 / 第 6 个内部参数**）

导出签名（`QAE` = `__thiscall`，`ret 0x14` = 5 个栈参数）：

```
?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z
  = long SetEffect(void* hGObj, GOBJ_EFFECT e, unsigned k1, unsigned k2, unsigned k3)
```

IDA 把 `this` 折进了 `a1`，所以伪代码里的 `a1..a5` 分别对应
`hGObj, e, k1, k2, k3`。内部转发调用在 `0x62089D45`–`0x62089D5E`：

```asm
0x62089D45  mov  ecx, [esp + 0x28]
0x62089D4B  push ecx                  ; 第 1 个 push → arg6
0x62089D4C  mov  ecx, [esp + 0x24]
0x62089D50  push ecx                  ; arg5
0x62089D51  mov  ecx, [esp + 0x10]
0x62089D55  push ecx                  ; arg4
0x62089D56  mov  ecx, [esp + 0x38]
0x62089D5A  push ecx                  ; arg3
0x62089D5B  push eax                  ; eax = v9 = mode → arg2
0x62089D5E  call [edx + 0x14]         ; vtable+0x14 = sub_6208E2C0
```

**x86 `__stdcall` 最后一个 push 才是 arg2**，所以展开为：

```
vtable+0x14( obj, mode, k2, alphaEnd, alphaStart, k1 )
                     └arg2 └arg3 └arg4    └arg5     └arg6
```

被调方 `sub_6208E2C0(this, a2=mode, a3, a4, a5, a6)` 的字段写入证实了这套对应：

| 内部参数 | 写入 | 含义 |
|---|---|---|
| `a3` | `*(this+72) = a3` | **颜色 ARGB**（= 导出参数 `k2`） |
| `a4` | `*(this+68) = a4; *(this+70) = a4` | **起始 α** |
| `a5` | `*(this+69) = a5` | **目标 α** |
| `a6` | `*(this+64) = a6 ? a6 : 1` | **时长**（默认 1，= 导出参数 `k1`） |

⇒ **时长是导出参数 `k1`（第 3 个）**，在内部作为第 6 个参数传入。
`k2` = 颜色，`k3` 只在 effect 8/9 用到（取其低字节作起始 α）。

exe 侧 `SetEffect` 调用统计（390 个引用点）：

| 效果号 | 调用点数 | 典型参数 |
|---|---|---|
| **2** | **117** | `k1=0xC8(200), k2=0, k3=0` |
| **1** | **79** | `k1=0xC8(200), k2=0, k3=0` |
| 10 (`0x0A`) | 23 | 三参都来自变量 |
| 4 / 5 | 2 / 1 | — |

⇒ **游戏里真正用到的只有 effect 1 和 2，外加 10。** 3/4/5/6/8/9 基本没用到。

### 5.3 effect 1 / 2 到底是什么

`SetEffect` 只决定 **起点 α / 终点 α / 时长 / 颜色**，真正的写入在 `sub_6208E2C0`（`vtable+0x14`）。
三个 mode 分支的**开头几行完全相同**：

```c
// sub_6208E2C0, case 0x1000000 / 0x2000000 / 0x3000000 共通前缀
*(_BYTE  *)(this + 0x45) = a5;           // ★ 目标 α
*(_BYTE  *)(this + 0x46) = a4;           //   起始 α（dst 侧）
*(_BYTE  *)(this + 0x44) = a4;           //   起始 α（src 侧）
*(_DWORD *)(this + 0x3C) = 0;            //   已用时间 = 0
v15 = a6 ? a6 : 1;
*(_DWORD *)(this + 0x40) = v15;          // ★ 时长（ms），0 → 1
LOBYTE(v9) = v9 & 0xFE;                  //   清 obj+8 bit0
*(_DWORD *)(this + 8)    = v9;
*(_DWORD *)(this + 0x4C) = <由 a3/a4 拼出的 ARGB>;
```

⇒ **`mode` 选的是「目标颜色怎么拼」，不是「淡入还是淡出」；淡入淡出由 `a4`(起点) 与 `a5`(终点) 决定。**

| effect | mode | 起始 α (`a4`) | 终点 α (`a5`) | 含义 |
|---|---|---|---|---|
| **1** | `0x1000000` | `0` | `HIBYTE(obj+0x78)` | 从**透明**到对象自身 α ⇒ **淡入** |
| **2** | `0x1000000` | `HIBYTE(obj+0x78)` | `0` | 从对象自身 α 到**透明** ⇒ **淡出** |
| 3 | `0x2000000` | `0` | `0xFF` | 淡入到全不透明 |
| 4 | `0x2000000` | `0xFF` | `0` | 从全不透明淡出 |
| 5 | `0x3000000` | `0` | `0xFF` | 同 3，但颜色来源不同 |
| 6 | `0x3000000` | `0xFF` | `0` | 同 4，但颜色来源不同 |

三个 mode 的差别（**只到「颜色从哪来」这一层，具体表达式未逐个展开**）：

> ⚠ **IDA 伪代码里这些字段偏移是十进制**，与 §2.2b 的十六进制对应关系：
> `60`=`0x3C` `64`=`0x40` `68`=`0x44` `69`=`0x45` `70`=`0x46`
> `72`=`0x48` `76`=`0x4C` **`120`=`0x78`**

| mode | 目标色 `*(obj+0x48)` | `*(obj+0x4C)` 的写法 |
|---|---|---|
| `0x1000000` | `*(obj+0x78)`（**对象自身 diffuse**，忽略 `k2`） | `(obj+0x78 & 0xFFFFFF) \| (a4 << 24)` |
| `0x2000000` | `a3`（= `k2`，**调用方给的颜色**） | `(-16777216*(a4+1)) \| a3 & (65793*a4)` |
| `0x3000000` | `a3` | `a3 & ((65793*a4) \| 0xFF000000)` |

`65793 = 0x10101` = 把单字节 α 铺到 RGB 三通道的掩码。
**`0x1000000` 忽略 `k2`、只保留对象原色**，这解释了为什么 exe 调 `SetEffect(1)/(2)` 时
`k2` 一律传 0 —— 那两个效果根本不用它。

⇒ **`SetEffect(1)` = 淡入，`SetEffect(2)` = 淡出，二者都保留对象原色**。
这正是标题淡出用 `SetEffect(2)` 能对上的原因 —— 不需要传颜色。

> **未确定**：`65793` = `0x10101`，是「把单字节 α 铺到 RGB 三个通道」的经典掩码，
> 但三种 mode 与 `k2`（颜色）的确切换算我没逐个化简。这不影响 1/2 的结论。

### 5.4 引擎不负责计时

**关键**：`SetEffect` 只是设了起止值和时长，`sub_6208E2C0` 里没有定时器、没有 tick。
每帧插值靠 `vtable+0x10`（`0x6208E2C0`）在 `UpdateObjects` 里被反复调用推进。
⇒ **调用方只要设一次 `SetEffect`，之后每帧由 `UpdateObjects` 自动推进，不需要重复调用。**

---

## 6 缩放/旋转锚点（**owner 问题 4 的答案**）

### 6.1 「左上角锚定」是错的

`rt-rat-scene` 的「缩放是左上角锚定的 `[C]`」结论**可以证伪**。

`CGMan::SetScale` 的导出签名本身就带锚点：

```c
// ?SetScale@CGMan@@QAEXPAXMMIPBUD3DXVECTOR3@@PBUD3DXQUATERNION@@@Z
void __thiscall CGMan::SetScale(
        CGMan *this, void *a2,          // 句柄
        float a3, float a4,             // 缩放 X / Y
        unsigned a5,                    // ★ flags（锚点选择掩码）
        const D3DXVECTOR3 *a6,          // ★ 锚点向量
        const D3DXQUATERNION *a7);      // 旋转四元数
```

`SetScale` 只是转发到 `vtable+0x58` = `sub_6208EF80`。真正的实现：

```c
void __thiscall sub_6208EF80(int this, int a2, int a3, __int16 a4, _DWORD *a5, _DWORD *a6)
{
    if ( (*(_BYTE *)(this + 8) & 4) == 0 )           // 未启用自定义变换矩阵
    {
        blk = *(int *)(this + 0x6C);                 // 变换块
        *(float*)(blk + 0x1C) = a2;                  // scaleX
        *(float*)(blk + 0x20) = a3;                  // scaleY
        *(float*)(blk + 0x24) = 1.0f;                // scaleZ = 1

        if ( (a4 & 0x100) != 0 ) {                   // ★ 显式锚点/四元数路径
            if ( a5 ) { *(blk+0x00..0x08) = a5[0..2]; }   // blk+0x00 = scalingCenter ← 传入的锚点
            if ( a6 ) { *(blk+0x0C..0x18) = a6[0..3]; // blk+0x0C = scalingRotation ← 传入的四元数
                        sub_6208EEE0(this); return; }
            sub_6208EEE0(this); return;
        }

        // ★★ 否则 flags 决定 X 锚点，候选值来自对象自己的 RECT：
        //    obj+0x20 = RECT.left  obj+0x24 = RECT.top
        //    obj+0x28 = RECT.right obj+0x2C = RECT.bottom
        if      ( a4 & 1  )  v8 = (double)*(int *)(this + 32);                        // left
        else if ( a4 & 2  )  v8 = (double)(*(int*)(this+32) + *(int*)(this+40)) *0.5; // (left+right)/2
        else if ( a4 & 4  )  v8 = (double)*(int *)(this + 40);                        // right
        *(float*)(blk + 0x00) = v8;                  // blk+0x00 = scalingCenter.x

        if      ( a4 & 0x10 ) *(float*)(blk+0x04) = (float)*(int *)(this + 36);              // top
        else if ( a4 & 0x20 ) *(float*)(blk+0x04) = (*(int*)(this+36)+*(int*)(this+44))*0.5; // (top+bottom)/2
        else if ( a4 & 0x40 ) *(float*)(blk+0x04) = (float)*(int *)(this + 44);              // bottom
        *(float*)(blk + 0x08) = 0;                   // scalingCenter.z = 0
        sub_6208EEE0(this);
    }
}
```

> `blk+0x00` 是 **`scalingCenter`**（不是 translation）—— 推导见 §6.2。

### 6.2 变换块布局与矩阵合成 —— **锚点语义的正解**

`obj+0x6C` 指向一块变换结构，`sub_6208EEE0` 把它合成为 D3DX 矩阵。
**先看调用点（汇编硬证据）**：

```asm
; sub_6208EEE0  0x6208EEEA..0x6208EF08
0x6208EEEA  mov  eax, [edi + 0x6c]        ; eax = blk
0x6208EEEF  lea  ecx, [eax + 0x44]        ; ecx = blk+0x44
0x6208EEF2  lea  edx, [eax + 0x34]        ; edx = blk+0x34
0x6208EEF5  push ecx                      ; ← 第 6 个 push  = arg7
0x6208EEF6  lea  ecx, [eax + 0x28]        ; ecx = blk+0x28
0x6208EEF9  push edx                      ; arg6
0x6208EEFA  push ecx                      ; arg5
0x6208EEFB  lea  edx, [eax + 0x1c]        ; edx = blk+0x1C
0x6208EEFE  lea  ecx, [eax + 0x0c]        ; ecx = blk+0x0C
0x6208EF01  push edx                      ; arg4
0x6208EF02  push ecx                      ; arg3
0x6208EF03  push eax                      ; arg2 = blk+0x00
0x6208EF04  add  eax, 0x50                ; 输出矩阵
0x6208EF07  push eax                      ; ← 第 1 个 push  = arg1
0x6208EF08  call sub_620D0478             ; D3DXMatrixTransformation
```

> **⚠ 关键：x86 `__stdcall` 是「最后 push 的 = 第一个参数」。**
> 所以 `arg1 = blk+0x50`（输出矩阵），`arg2 = blk+0x00`，`arg3 = blk+0x0C`，
> `arg4 = blk+0x1C`，`arg5 = blk+0x28`，`arg6 = blk+0x34`，`arg7 = blk+0x44`。

`sub_620D0478` 的 7 参数形态与
**`D3DXMatrixTransformation(pOut, pScalingCenter, pScalingRotation, pScaling,
pRotationCenter, pRotation, pTranslation)`** 逐位对应，代入得：

| 偏移 | 类型 | 字段 | D3DX 形参 |
|---|---|---|---|
| `+0x00` | `D3DXVECTOR3` | **scalingCenter**（缩放锚点） | `pScalingCenter` |
| `+0x0C` | `D3DXQUATERNION` | **scalingRotation** | `pScalingRotation` |
| `+0x1C` | `D3DXVECTOR3` | **scaling**（缩放） | `pScaling` |
| `+0x28` | `D3DXVECTOR3` | **rotationCenter**（旋转锚点） | `pRotationCenter` |
| `+0x34` | `D3DXQUATERNION` | **rotation**（旋转四元数） | `pRotation` |
| `+0x44` | `D3DXVECTOR3` | **translation**（平移） | `pTranslation` |
| `+0x50` | `D3DXMATRIX` | 输出矩阵 | `pOut` |

**用写入者交叉验证，结论唯一自洽**：

`sub_6208EF80`（= `SetScale` 目标，`vtable+0x58`）：

```asm
0x6208EF8A  mov  eax, [ecx + 0x6c]        ; blk
0x6208EF8D  mov  edx, [esp + 4]           ; arg2 = scaleX（float 位模式）
0x6208EF92  mov  [eax + 0x1c], edx        ; blk+0x1C = scaleX   ★ 正是 pScaling
0x6208EF9C  mov  [eax + 0x20], edx        ; blk+0x20 = scaleY
0x6208EFA2  mov  [eax + 0x24], 0x3F800000 ; blk+0x24 = 1.0f  (scaleZ)
0x6208EFAD  test ah, 1                    ; flags & 0x100
0x6208EFBA  mov  edx, [ecx + 0x6c]        ; blk
0x6208EFBF  mov  [edx + 0x00], esi        ; ★ 第 1 个 D3DXVECTOR3 参数 → blk+0x00
```

`sub_6208F0B0`（= `SetRotate` 目标，`vtable+0x5C`）：

```asm
0x6208F0C6  mov  edx, [ecx + 0x6c]
0x6208F0CC  add  edx, 0x34                ; ★ quat → blk+0x34 = pRotation
0x6208F0FD  add  edx, 0x28                ; ★ vec3 → blk+0x28 = pRotationCenter
```

⇒ **`blk+0x1C` 是缩放、`blk+0x34` 是旋转四元数、`blk+0x28` 是旋转锚点**，
与上表的 D3DX 参数序完全吻合。**表是准的。**

### 6.3 锚点掩码表（**这就是答案**）

`SetScale` / `SetRotate` 的 `flags` 参数决定锚点从哪里取。
`sub_6208EF80` 写 `blk+0x00`（= `scalingCenter`），`sub_6208F0B0` 写 `blk+0x28`（= `rotationCenter`）：

| flag | X 分量取自 | flag | Y 分量取自 |
|---|---|---|---|
| `0x01` | `rect.left` | `0x10` | `rect.top` |
| `0x02` | `(left+right)/2` **居中** | `0x20` | `(top+bottom)/2` **居中** |
| `0x04` | `rect.right` | `0x40` | `rect.bottom` |
| `0x100` | **不用 RECT**，直接用调用方传入的 `D3DXVECTOR3*` | | |

`rect` 就是 `obj+0x20` 的 `tagRECT`（`CGMan::GetRect` 返回 `tagRECT*`），
⇒ **`obj+0x20..0x2C` = `{left, top, right, bottom}` 第三次得到印证**，
且 `right`/`bottom` 存的是**宽/高**（否则 `(left+right)/2` 不是中心）。

**`.rat` 动画走的是 `0x100` 分支** —— 见 §6.4。

### 6.4 那 `centerX/centerY` 去哪了？

RAT 对象的 `centerX/centerY`（`.rat` 记录 `+0x30/+0x34`）在 `sub_62094A10` 里作为 `a3` 指针
传给了关键帧求值函数 `sub_620950C0` 的 **第 3 个参数**：

```c
// sub_620950C0(this, a2=keyframe, a3=center ptr, a4=time)
v50[2] = 0.0;
v50[0] = (float)*a3;          // ★ centerX
v50[1] = (float)a3[1];        // ★ centerY
// …构造欧拉角 → 四元数…
sub_620D11D4(&quat, eulerZ, eulerY, eulerX);         // Euler → D3DXQUATERNION
(*(obj_vtbl + 92))(obj, &quat, 256, v50);            // ★ SetRotate(quat, 0x100, center)
(*(obj_vtbl + 88))(obj, stretchX/100, stretchY/100, 256, v50, 0);  // ★ SetScale(sx, sy, 0x100, center, NULL)
(*(obj_vtbl + 84))(obj, diffuse);                    // SetDiffuseColor
CGMan::Move(cgman, obj, v43[8], v43[9], 1);          // 位置 = 插值出来的 ptX/ptY
```

**决定性证据**：flags 参数**写死是 `0x100`**（`256`），
而 `0x100` 正是 §6.2 里「**用调用方传入的 `D3DXVECTOR3*` 作锚点**」那一位。

⇒ **`.rat` 对象的缩放和旋转锚点 = `centerX/centerY`，不是左上角，也不是 `w/2`。**
`docs/28` 说「`centerX/Y` 绝不能自己算 `w/2`，要原样读出来用」—— **这条是对的，而且现在有了锚点语义的确证**。

### 6.5 关键帧插值与单位

```c
v43[5] = 100;  v43[6] = 100;                       // 默认缩放 100%
v43[5] = 两关键帧 stretchX 线性插值;
v43[6] = 两关键帧 stretchY 线性插值;
v38 = (double)v43[5] * 0.0099999998;   // = stretchX / 100.0f  ★ 百分比 → 倍率
v39 = (double)v43[6] * 0.0099999998;
```

⇒ `.rat` 里 `stretchX/Y` 是**百分比**（100 = 原尺寸），引擎除以 100 后交给 `SetScale`。
`rt-rat-scene` 的 `base * percent / 100` **方向是对的**，但要注意原版是 **float 除法**，
不是整数 floor；`scaled_side()` 用 floor 会在非整除时产生 1 px 偏差。

旋转：

```c
v44 = (v6        + (v6        < 0 ? 0x168 : 0)) * 0.017453292;  // 度 → 弧度
v45 = (v43[3]    + (v43[3]    < 0 ? 0x168 : 0)) * 0.017453292;
v40 = (v43[4]    + (v43[4]    < 0 ? 0x168 : 0)) * 0.017453292;
sub_620D11D4(&quat, v44, v45, v40);   // D3DXQuaternionRotationYawPitchRoll 之类
```

`0x168 = 360`，负数加一圈保证 `[0,360)`。`0.017453292 = π/180`。
⇒ **`yaw/pitch/roll` 单位是度**，`key[+8]/[+0xC]/[+0x10]` 依次对应 `v6 / v43[3] / v43[4]`。

---

## 7 动画系统

### 7.1 两类动画

| 类型 | 载体 | 驱动 | 适用 |
|---|---|---|---|
| **RAT 关键帧动画** | `CGRatObj` | `UpdateObjects(delta)` | UI 动效、按钮、开场 |
| **逐帧/文本动画** | `CGTexObj` 系 + 派生 | 同一个 `UpdateObjects` | 打字机、精灵帧 |

两者共用同一个循环：`CGMan::UpdateObjects(ulong deltaMs)`。

### 7.2 `UpdateObjects` — 一次遍历驱动一切

```c
// CGMan::UpdateObjects @ 0x620886F0
int __thiscall CGMan::UpdateObjects(CGMan *this, unsigned int a2)
{
    EnterCriticalSection(&CGMan::ms_cs);
    if ( (*((int *)this + 1) & 0x80000000) != 0 ) {
        tree = *((_DWORD *)this + 7);            // +0x1C
        if ( *(_DWORD *)(tree + 12) && a2 ) {     // 有对象 且 delta != 0
            for ( 中序遍历 tree ) {
                sub_6208BD10(node->obj, a2);      // ← jmp [vtable+0x28]
                sub_6208B660(&iter);              // 中序后继
            }
        }
    }
    LeaveCriticalSection(&CGMan::ms_cs);
    return 0;
}
```

```asm
; sub_6208BD10  —— 只有 3 条指令
0x6208BD10  8b01     mov eax, [ecx]        ; vtable
0x6208BD12  ff6028   jmp [eax + 0x28]      ; vtable+0x28 = 逐对象 update
```

⇒ **每个对象的每帧更新入口是 `vtable+0x28`。**
- 文本对象：`vtable+0x28` = `sub_620907F0`（见 §8）
- RAT 对象：`vtable+0x28` = `sub_62094A10`（930 B）

**`a2` 单位是毫秒**（`docs/34` 已确认 exe 在 `0x4235D5` 传 `(__int64)(dt*1000.0)`）。

### 7.3 RAT 动画推进 `sub_62094A10`

```c
int __thiscall CGRatObj_update(void *this, int deltaMs)
{
    v3 = *((_DWORD *)this + 31);          // +0x7C  flags
    if ( (v3 & 1) != 0 ) {                // ★ bit0 = 强制重算（Play/Stop 时置位）
        v3 &= ~1;
        *((_DWORD *)this + 31) = v3;
        deltaMs = 1;  v4 = 1;
    } else {
        if ( !deltaMs ) return 0;
        v4 = deltaMs;
    }
    if ( (*((_BYTE *)this + 8) & 1) != 0 ) goto LABEL_54;   // 剔除则不推进

    v6 = *((_DWORD *)this + 43);          // +0xAC  每帧毫秒 = 1000/fps（fps=60 ⇒ 16）
    v7 = v4 + *((_DWORD *)this + 42);     // +0xA8  累加器 += delta
    *((_DWORD *)this + 36) = v4;          // +0x90  本帧 delta
    *((_DWORD *)this + 42) = v7;

    v9 = 0;
    while ( v7 >= v6 ) { v7 -= v6; ++v9; }  // ★ 算出本帧跨了多少「帧」
    *((_DWORD *)this + 42) = v7;            // 余数留到下帧
    ...
}
```

- `+0xAC` = **每帧毫秒数** = `1000/fps`（`docs/28` 已确认 `.rat` 头 `+0x04` fps 恒 60 ⇒ **16**）
- `+0xA8` = 累积余数（毫秒）
- 本帧推进的「tick 数」= `(余数 + delta) / 每帧毫秒`
- `+0x7C` bit0 = 强制重算标志

**这跟打字机是同一套时间模型**：毫秒累积器，不是 Windows 定时器。

#### 7.3.1 ★ 播放头钳位点 = `fade_in`，不是 `fade_out`（2026-12-10 补）

`sub_62094A10` 里两处相关的**独立**函数，过去混淆过，这里分清：

| 符号 | 作用 | 关键机器码 |
|---|---|---|
| `sub_62094A10` | RAT 对象每帧推进（vtable `+0x28`） | `test byte [esi+7Ch],8 / jz` |
| `sub_620947B0` | `SetEffect(e)` 状态机（装载尾 `call [eax+14h]` 会调它） | `e==1`: `flags=(flags&0xFFFFFFE7)\|3`；`e==2`: `flags=(flags&0xFFFFFFF4)\|0x10`，`+0xA0 = +0x98` |
| `sub_620942D0` | RAT 对象装载/初始化（设置 `.rat` 头字段） | 装载尾 `push 1;push 0;push 0;push 0; call [eax+14h]` ⇒ `SetEffect(1)` |

**推进逻辑（`sub_62094A10`，asm 行 37445 / 37552-37560 / 37684-37689）：**

```text
37445: test byte [esi+7Ch],8 ; jz     ← flags bit3（淡入完成）置位 ⇒ 整段
                                         effect 播放头逻辑【跳过】，值冻结
37552: test al,2                      ← bit1（正在播）
       cmp  edx,[esi+98h]             ← 播放头+ticks >= fade_in(+0x98)
       or   al,4                      ← 置 bit2
       ⇒ 钳在 fade_in
37684: test al,4 / and al,0FBh
       or   al,8                      ← 到 fade_in 终点 ⇒ 置 bit3（淡入完成）
                                         + PostMessage(0x4845)
37567: mov ecx,[esi+9Ch]              ← +0x9C = fade_out
       ⇒ 播放头 == fade_out 才 Show(0) 隐藏（这才是淡出段的终点）
```

**双时间轴（asm 行 37527 / 37660）：**

| 字段 | 谁吃 | 行为 |
|---|---|---|
| `+0xA4` | `state & 8` 的对象 | 按 `frame` 取模、**永远在动**（循环/闪烁段） |
| `+0xA0` | 其余对象 | 淡入钳 `fade_in`、淡出钳 `fade_out`、完成后冻结 |

**⇒ 结论：`\RatShow` 之后播放头应停在 `fade_in`（静止帧）并冻结；
`fade_out` 段只有 `\RatClear`（`SetEffect(2)`，它把 `+0xA0` 重置回 `+0x98`）
之后才开始播。**

移植侧曾把上限错写成 `end_tick()`（= `fade_out`），后果是播放头冲过静止帧、
一路播进作者写的淡出段，最终停在 alpha=0 的一帧 —— 表现为「叠加层闪一下就
永久消失」。踩坑实例与修复见 `docs/DSH-往来` 与 `crates/fmt-rat` 的
`Rat::rest_tick()`。

### 7.4 进度 / 淡入淡出 / 循环

| 字段 | 含义 | 证据 |
|---|---|---|
| `+0xA4` (`this[41]`) | 当前 tick（一次播放） | `v12 = v9 + *((_DWORD*)this + 41)` |
| `+0xA0` (`this[40]`) | 当前 tick（循环/淡入淡出用） | `*((_DWORD*)this + 40) = v26` |
| `+0x98` (`this[38]`) | **fadeIn 结束 tick** | `if (..., v9 + this[40] >= v23) this[40] = v23;` |
| `+0x9C` (`this[39]`) | **fadeOut 起点 tick** | `v25 = *((_DWORD*)this + 39)` |
| `+0x94` (`this[37]`) | **`frame` 总长** | `this[43] = 1000 / fps` 的邻居 |
| `+0x7C` (`this[31]`) | flags：`1`=重算 `2`=正在播 `4`=已到终点 `8`=一次性 | 见上 |

推进逻辑（省略细节）：

```c
if ( (v22 & 2) != 0 && (v23 = this[38], v9 + this[40] >= v23) ) {
    // 到达 fadeIn 终点
    v22 |= 4;
    this[40] = v23;
    // → 进入淡出阶段
}
v25 = this[39];                       // fadeOut 起点
v26 = v9 + this[40];
this[40] = v26;
if ( v26 > v25 ) this[40] = v25;      // 钳到 fadeOut 起点
```

配合 `docs/28`：`fadeOut == 0` 时引擎用 `frame-1` 兜底（`this[39] = v7 - 1`）。

### 7.5 关键帧内存布局

```c
sub_620950C0( ptr + 72 * idx, &center, timeMs );
//                 ↑ 72 字节步长
```

- 关键帧集合按对象索引寻址，**每项 72 字节**
- `.rat` 文件里 `Key` 是 **40 字节**（`docs/28` §5）
- `72 = 40 + 32`：引擎在解析时把 40 字节的磁盘 `Key` 展开成 72 字节的内存结构，
  多出的 32 字节放**下一关键帧指针 / 插值缓存**（`*(_DWORD*)(a2+28)` 是"当前帧容器"指针，
  `*(_DWORD*)(a2+24)` 是占用数，都是运行时才有的东西）

⇒ 复刻时**不要在 `.rat` 格式里找 72 字节结构**，它是内存态，不是文件态。

### 7.6 关键帧求值 `sub_620950C0`（1412 B）

```c
v43[0] = timeMs;                      // 时间
v43[1] = diffuse;                     // ARGB
v43[2] = yaw;  v43[3] = pitch;  v43[4] = roll;
v43[5] = stretchX;  v43[6] = stretchY;
v43[7] = soundID;                     // -1 = 无
v43[8] = ptX;  v43[9] = ptY;

// 线性插值（整数除法！）
v43[1] = LOBYTE(v49[1]) + ... ;                                    // α 插值
v43[5] = v49[5] + (a4 - v49[0]) * (v51[5] - v49[5]) / (v51[0] - v49[0]);
v43[6] = v49[6] + (a4 - v49[0]) * (v51[6] - v49[6]) / (v51[0] - v49[0]);
v43[3] = v49[3] + (a4 - v49[0]) * (v51[3] - v49[3]) / (v51[0] - v49[0]);
v43[4] = v49[4] + (a4 - v49[0]) * (v51[4] - v49[4]) / (v51[0] - v49[0]);
v43[8] = v49[8] + ...;
v43[9] = v49[9] + ...;

// 应用
quat = EulerToQuat(yaw, pitch, roll);          // 度→弧度→四元数
SetRotate(obj, &quat, 0x100, center);          // ★ 锚点 = centerX/centerY
SetScale(obj, stretchX/100, stretchY/100, 0x100, center, NULL);
SetDiffuseColor(obj, diffuse);
CGMan::Move(cgman, obj, ptX, ptY, 1);

// 音效
if ( v43[7] > -1 && *(u32*)(keyframe+32) != v43[0] )
    PostMessageA(hWnd, 0x4849u, v43[7], 0);    // ★ 0x4849 = "HI" = 播声音
```

**重要**：
- **插值是整数除法**（`/ (v51[0] - v49[0])`，`int` 运算）⇒ 复刻时用 `i32` 而不是 `f32` 才能逐像素一致
- **`ptX/ptY` 是 `Move()` 的屏幕坐标**，但 `v43[8]/[9]` 初值还要加上一个**修正量**
  `[ebp+0x30] - [a2+0x14]`（见 §7.7，**语义未确定**）
- **`soundID > -1` 时用 `PostMessageA(hWnd, 0x4849, soundID, 0)` 通知 exe 播声音**
  —— 这是 `docs/34` 之外的新发现：**DLL 自己不放音，靠消息通知 exe**。

### 7.7 `ptX/ptY` 的偏移修正（**未确定**）

伪代码在把关键帧值交给 `Move()` 之前，对 `ptX/ptY` 做了两处加法修正：

```c
// sub_620950C0，qmemcpy 把 40 字节关键帧拷进 v43 之后
v10 = *(_DWORD *)(a2 + 24);
v43[8] += *(_DWORD *)(LODWORD(v5) + 48) - *(_DWORD *)(a2 + 20);   // ptX
v43[9] += *(_DWORD *)(LODWORD(v5) + 52) - v10;                    // ptY
```

**汇编原文（唯一可靠的部分）** —— `0x62095137`–`0x62095155`：

```asm
0x62095137  mov  edx, [ebp + 0x30]     ; ★ 基址是 ebp，不是 ecx(this)
0x6209513A  mov  esi, [ebx + 0x14]     ; ebx = a2（调用方传的 &v44）
0x6209513D  mov  ecx, [esp + 0x38]     ; = v43[8] = ptX
0x62095141  mov  edi, [ebx + 0x18]     ; = a2+0x18
0x62095144  sub  edx, esi              ; edx = [ebp+0x30] - [a2+0x14]
0x6209514A  add  ecx, edx              ; ptX += 上式
0x6209514C  mov  [esp + 0x38], ecx
0x62095150  mov  ecx, [ebp + 0x34]     ; ★
0x62095153  sub  ecx, edi              ; ecx = [ebp+0x34] - [a2+0x18]
0x62095155  add  esi, ecx              ; ptY += 上式（存回 esp+0x3C）
```

函数入口 `0x620950D0` 是 `mov ebp, [ebx]` —— **`ebp` 是 `a2` 指向的第一个 dword**，
即 `ebp = *a2`，**不是 `this`，也不是 `a2` 本身**：

```asm
0x620950C7  mov  ebx, [esp + 0xb8]     ; ebx = a2
0x620950D0  mov  ebp, [ebx]            ; ★ ebp = *(u32*)a2
0x620950D4  cmp  ebp, edi              ; edi=0
0x620950D6  jne  ...                   ; *a2 == 0 直接 return 0
```

**为什么这条标「未确定」**：

1. 调用方把 `&v44` 当 `a2` 传进来，而 `v44/v45` 是**两个 float 坐标**
   （`v44 = keyframe_blk[+12] + rect.left`，`v45 = keyframe_blk[+16] + rect.top`，
   见 `sub_62094A10` 的 `v44 += v46; v45 = v47 + v19;`）。
2. 但 `[ebp+0x30]` 又要求 `*a2`（一个 float 的**位模式**）是**合法可解引用的指针**。
   把 `100.0f`（`0x42C80000`）当指针解引用必然崩溃 ⇒ **两者不可能同时为真**。
3. 结论：**IDA 对 `v44/v45` 的类型推断（`float`）是错的**，这段必须手读汇编才能定性。
   我**不**根据伪代码去猜「`obj+0x30` = 宽」—— 那与 §2.2b 里 `SetRect(&@0x20,0,0,W,H)`
   和 `*(this+48) = *(this+32)`（`+0x30` 是 `rect.left` 的副本）**直接矛盾**。

**已确定的部分（可以据以写代码）**：

- `ptX/ptY` **不是**直接当屏幕坐标用，讲到底还有一次加法修正
- 修正是 `[某对象字段] - [关键帧某字段]` 的形式，**同量纲相减**（不是白算）
- `keyframe+0x14`/`+0x18` 在 40 字节磁盘 `Key` 里是 `stretchX`/`stretchY`，
  所以「对象字段」大概率也是**尺寸类**字段。按 §2.2b，尺寸在 `obj+0x38`(宽)/`obj+0x3C`(高)，
  但汇编读的是 `[ebp+0x30]`/`[ebp+0x34]` —— **偏移对不上，故不下结论。**

**对 `rt-rat-scene` 的建议**：`dest.x = key.pt_x` 先按 `docs/28` 的几何证明走（那是有实测 PNG 支持的），
这条修正量**先不实现**，只在 `SceneQuad` 上留注释。等攒到能对比的画面差再回来查。

---

## 8 打字机（`docs/34` 补充，不重复）

`docs/34` 已经把打字机行为讲透了（46.9 / 125 / 0 ms 每字、无标点停顿、按键跳过、
累积器驱动、`PostMessageA(0x4848)` 完成通知）。这里只补**它挂在引擎的哪个钩子上**：

### 8.1 文本对象在引擎里的位置

文本对象有自己的 vtable `off_6210C594`（24 槽）：

```
[ 0] 0x6208E910     [ 1] 0x620904D0     [ 2] 0x6208D0B0     [ 3] 0x62087B40
[ 4] 0x620906E0     [ 5] 0x620908A0     [ 6] 0x62090740     [ 7] 0x62090260
[ 8] 0x62090270     [ 9] 0x620915E0(*)  [10] 0x620907F0 ★   [11] 0x62087B50
[12] 0x62091570     [13] 0x620915D0     [14] 0x620910F0     [15] 0x620915F0
[16] 0x62091600     [17] 0x62091610     [18] 0x62091080     [19] 0x620911A0
[20] 0x62091200     [21] 0x62091150     [22] 0x620912A0     [23] 0x620913C0
```

- `[9]` = `+0x24` = `GetType` → `0x620915E0` 返回 **`0x20`** ⇒ **文本对象类型码 = `0x20`**
- `[10]` = `+0x28` = **`sub_620907F0`** = 逐对象 update ⇒ **正是 §7.2 里 `UpdateObjects` 调的那个槽**

⇒ **打字机是 `UpdateObjects` 的一个普通消费者，不是特殊通道。**
它和 RAT 动画、按钮共用同一个 `priority` 有序遍历、同一个毫秒 delta。

### 8.2 调用链

```
exe IksDraw::OnUpdateFrame (0x423550)
  → dt(秒) → (__int64)(dt*1000.0) @ 0x4235D5        [docs/34 已确认]
  → CGMan::UpdateObjects(deltaMs)  @ 0x620886F0
      → 中序遍历 priority 树
          → jmp [vtbl+0x28]        ; sub_6208BD10
              → sub_620907F0 (文本对象状态机)
                  → sub_62090EC0 (打字机核心)      [docs/34 已确认]
```

**关键推论**：打字机的推进速度**受 priority 影响**（只影响遍历先后，不影响总量），
且**同一帧内所有文本对象的 delta 完全相同** —— 多个对话框不会互相拖慢。

### 8.3 `0x4849` 消息（**新发现**）

`docs/34` 记录了 `0x4848`（文本显示完成）。这里补充：**`0x4849` 是「播放音效」**。

```c
// sub_620950C0，RAT 关键帧应用完之后
if ( v43[7] > -1 && *(u32*)(keyframe + 32) != v43[0] )
    PostMessageA(hWnd, 0x4849u, v43[7], 0);
```

- `v43[7]` = 关键帧 `soundID`（`Key+0x1C`，`-1` = 无）
- 只在 **`soundID > -1` 且关键帧位置变了**时发一次（去重）
- `wParam` = `soundID`

⇒ `.rat` 的 `soundID` 字段**确实会用**，实现方式同样是 **DLL → exe 的 `WM_APP` 消息**，
与 `0x4848` 同一族。复刻时：**RAT 关键帧要能触发音效事件**。

---

## 9 exe ↔ DLL 接口边界

### 9.1 规模

`GA_chs_window.exe` **只用到 115 个导出里的 54 个**（47%）。
其余 61 个是「引擎内部也导出、但 exe 不直接调」的。

### 9.2 exe 实际使用的 54 个

| 类 | 导出 |
|---|---|
| `CGMan` 核心 | `??0CGMan` `??1CGMan` `Init` `Release` `UpdateObjects` `Render` `InvalidateDevice` `ValidateDevice` |
| `CGMan` 对象 | `OpenGObj` `OpenGObjFromCMem` `CloseGObj` `CopyGObj` `SetGObjToList` `CreateTextObj` `CreatePrimeObj` `LockPrimeVertex` |
| `CGMan` 属性 | `Show` `IsShow` `Move` `SetPriority` `GetPriority` `SetScale` `SetRotate` `SetTransform` `SetDiffuseColor` `SetSaturation` `SetEffect` `GetRect` `GetType` `GetState` `SetClickMode` `PtCanClick` `SetParentState` |
| `CGMan` 文本 | `ResetText` `SetFont` `SetFontTable` `SetFontSmooth` `GetTextMetricsA` |
| `CGMan` RAT | `Play` `Stop` `EnableRatButton` `LockRatButton` `SetRatExclusiveMode` |
| `CGMan` 输入 | `OnKeyDown` `OnLButtonDown` `OnLButtonUp` `OnMouseMove` `OnRButtonDown` |
| `CGMan` 杂 | `SetLastError` `Is` `Set` `Reset` `Abort` `GetType` |
| `CDShow` | `??1CDShow`（只用析构，**一个方法都没调**） |
| `CD3DCursor` | `??0CD3DCursor` `??1CD3DCursor` `Show` |

> **`CDShow` 只被 exe 用来析构** —— 这进一步说明它是可选/几乎没启用的功能（可能只在特定版本有片头动画）。
> 复刻时**整类可丢**。

### 9.3 exe → DLL 的入口点

| exe 侧 | 说明 |
|---|---|
| `0x423550` `IksDraw::OnUpdateFrame` | 每帧 → `UpdateObjects(deltaMs)` |
| `0x424970` `sub_424970` | ADV 状态机（`docs/34`） |
| `sub_422700` | 另一条 ADV 路径（`TELOP_WIN`/`BS_WIN`/`PLACE`） |

### 9.4 DLL → exe 的两条消息

| 消息 | 含义 | 出处 |
|---|---|---|
| `PostMessageA(hWnd, 0x4848, textObjHandle, 0)` | **文本显示完成** | `docs/34`（`sub_62090EC0` 尾部） |
| `PostMessageA(hWnd, 0x4849, soundID, 0)` | **播放音效**（本文字新发现） | `sub_620950C0` `0x6209...` |

两者都是 `WM_APP` 区（`0x8000+`）的自定义消息。**这就是 DLL 让 exe 干活的唯一方式**
（DLL 没有任何音频 import，见 §11.1）。

### 9.5 依赖方向

```
GA_chs_window.exe
   └─ Iks2DGrp.dll        ← 2D 全部
        ├─ IksBase.dll    ← CMem / CIdxRead / LoadToCMem / IPF 驱动
        ├─ D3D8.DLL       ← 直接拿 IDirect3DDevice8*
        ├─ GDI32/USER32   ← 字体栅格化、窗口、消息
        └─ ole32          ← 只为 CDShow 的 DirectShow
```

**`Iks2DGrp` 直接吃 `IDirect3DDevice8*`**（`Init(hWnd, device, ...)` 第 2 参数），
不自己创建设备 ⇒ 设备归 exe 管，DLL 只管画。

---

## 10 `rt-gfx` / `rt-rat-scene` 与原版的行为差异

**这是本文最有用的部分。** 按危害排序。

### D1 ★★★ 绘制顺序：`rt-rat-scene` 用错了键

| | `rt-rat-scene` 现状 | 原版 |
|---|---|---|
| 存储 | `Vec<SceneQuad>` 数组 | 红黑树，键 `(u32)priority` 升序 |
| 顺序 | **数组下标顺序** | **`priority` 升序** |
| `priority` | **明确声明「不用于排序」** | **就是唯一的排序键** |
| 同优先 | n/a | 退化到指针序（不稳定） |

`crates/rt-rat-scene/src/plan.rs` 的注释说
「`priority`（`+0x10`）显式**不**用于排序，因为形状可疑（`0x7201`/`0x8202`/`0xDA01`），语义未确认」，
并引用 `docs/22` 说「`docs/22` 已记过『priority 不能用于排序』」。

**这两条都错了**：

1. **语义已确认**：`.rat` 头 `+0x10` → `CGRatObj` 的 `+0x0C` → 比较器主键（§4.2、§4.4）。
   `CGMan::GetPriority` 直接 `return [obj+0xC]`，`sub_6208BC20` 用无符号比较它。

2. **「形状可疑」是误判**：它是 **32 位层号**，不是小整数。exe 自己传的是
   `0x70000000` / `0x30000000` / `0x0000F000`（§4.3），所以 `0x7201`/`0x8202`/`0xDA01`
   这个量级**完全正常** —— 它们只是比 `0xF000` 大、比 `0x70000000` 小的一层。

   > 另外要澄清 `docs/09` 的那句「priority **不能**用于排序：`BS_WIN`/`TELOP_WIN` 是 6400 的全屏模态窗」：
   > 那是**脚本层窗口**的字段（`map.tbl`/`Adv.tbl` 里的窗口定义），**不是** `CGMan` 的对象 priority。
   > 两者同名不同层，不能互相引用。`docs/22` 的原始记载也属这一层。

**修法**：`ScenePlan` 里按 `priority` **稳定排序**后再输出 `quads`
（或把 `priority` 带到 `SceneQuad` 上让渲染器排）。
同一 `priority` 时**保持文件内对象顺序**作为稳定兜底
（原版退化到结构指针序，不可复刻，但文件序更可预测）。

> ⚠ 仍未验证：`.rat` 头部 `priority` 的实际取值分布（`docs/28` 统计过对象记录，但没统计这个字段）。
> 在 `docs/28` 的 `tools/probe_rat.py` 上加一行统计即可，成本很低，**建议先做这个再加排序**。

### D2 ★★★ 缩放锚点：`rt-rat-scene` 的「左上角锚定」是错的

| | `rt-rat-scene` | 原版 |
|---|---|---|
| 缩放锚点 | **左上角 `[C]`** | **`SetScale(sx, sy, 0x100, centerX/centerY, NULL)`** ⇒ 锚在 `centerX/centerY` |
| `centerX/centerY` | 「完全未使用」，注释为「旋转中心，纹理局部坐标」，并警告「永远不要当 w/2」 | **缩放和旋转都用它**（flags 写死 `0x100`） |

`plan.rs` 说 `center_x/center_y` **完全未使用**，只在文档里提「是旋转中心」。
实际反编译显示它同时是**缩放锚点**（§6.3）。

**修法（分两步，第一步现在就能做）**：

1. **立刻可做**：把 `center_x`/`center_y` 加进 `SceneQuad` 并原样透传。
   不管最终公式怎样，丢了这个字段就**不可能**算对，而保留它零风险。
2. **公式要谨慎**：不要写成简单的 `dest.x = pt_x + centerX`。
   原版的路径是
   `SetScale(sx, sy, 0x100, &center, NULL)` → 写 `blk+0x00`（`scalingCenter`）
   → `D3DXMatrixTransformation` 用 `blk+0x44`（`translation`）做平移。
   **`scalingCenter` 和 `translation` 是两个独立量**，所以
   「锚点 = 屏幕坐标」或「锚点 = 纹理局部坐标」这两种解释都还没被排除。

> **未确定**：`ptX/ptY`（→ `translation`）与 `centerX/centerY`（→ `scalingCenter`）
> 是否同一坐标系。§7.7 的修正量说明这里确实有一次换算，但没读通。
> 在搞清之前，**只透传不换算**，并在渲染层留一个可切换的开关。

### D3 ★★ `scaled_side()` 用整数 floor

```rust
// rt-rat-scene: base * percent / 100, 整数除法，percent<=0 返回 0
```
原版：
```c
v38 = (double)stretchX * 0.0099999998;   // float 除法 → SetScale 拿到 float
```
⇒ 原版**全程 float**，缩放后的宽高由 D3D 在光栅化时算，不存在「取整」这一步。
`floor` 会累积 1 px 偏差。**修法**：`SceneQuad` 里宽高存 `f32`，或在最终建 quad 时才取整。

### D4 ★★ `visible` 判据不完整

```rust
// rt-rat-scene: visible = alpha != 0 && !dest.is_empty()
```
原版 `sub_6208D7D0`：
```c
if ( (flags & 1) != 0 || (flags & 0x1000) == 0 ) return 0;   // 不画
```
⇒ **真正的可见性判据是 `flags bit0 == 0` 且 `flags bit0x1000 == 1`**，
`alpha == 0` 只是「画了但被 alpha test 丢掉」（`ALPHAFUNC=GREATER, ALPHAREF=0`，见 §3.6），
效果等价但**不是同一个判据**；`dest.is_empty()` 在原版没有对应。

**修法**：`SceneQuad` 需要暴露 `flags`，判定改成 `(flags & 1) == 0 && (flags & 0x1000) != 0`。

### D5 ★★ 混合模式：只实现了「普通 alpha」

`rt-gfx` 现在按 `src_alpha / one_minus_src_alpha` 混合 —— 这对 `flags bit1 == 0` 的对象**是正确的**（§3.6/§3.7）。

但原版还有一条 `DESTBLEND = ONE` 的**加色**分支（`flags bit1 == 1`，§3.7）。
`SetEffect(3..6)` 会打开它。
⇒ 若游戏里有「发光」类效果，`rt-gfx` 会渲染成普通半透明。**优先级取决于美术资源里 bit1 用得多不多**（未统计）。

### D6 ★ 旋转完全没实现

`plan.rs` 记录 `yaw/pitch/roll` 在 44821/44833 关键帧里是 0，2284 帧（5%）`roll ∈ {45,-135,180}`。

原版是**真旋转**：`EulerToQuat(deg) → SetRotate(quat, 0x100, center)`，走 D3D 世界矩阵。
⇒ **5% 的帧在 `rt-rat-scene` 里会被画成不转**。这是个已知缺口，不是新发现，但现在有了精确的复刻方式。

### D7 ★ `lMaster` 语义确认无误，但 `lParent` 有遗漏

`plan.rs` 说 `lParent` = 分组、无变换继承 —— **这部分对**（§3.4 证实 `CGRatObj` 递归画子对象，不传变换）。

但漏了一点：**子对象的顶点是 `dest + esi*32` 追加到同一个缓冲**，
即**父子顺序影响绘制顺序**（父先占位，子随后）。若 `rt-rat-scene` 把父子拆成独立 quad 且不保序，会出现遮挡错误。

### D8 ★ `priority` 之外还有个 `+0x2C` 次键，但实际恒 0

§4.2 说了：`(i32)[obj+0x2C]` 是次键，但普通对象没有 setter，恒 0。
**不要**去 `.rat` 里找对应字段（`+0x2C` 在 `.rat` 记录里是 `buttonID`，两者不同层）。
复刻时忽略次键即可，但要接受「同 priority 顺序不稳定」这一事实。

### D9 ★ 顶点是 `XYZRHW`（预变换屏坐标），不是 3D 管线

`FVF = 452 = 0x1C4`（§2.4），顶点含 `x,y,z,w`（`w` 用于 RHW 的 1/z）。
⇒ 原版**没有**模型/视图/投影矩阵，坐标就是屏幕像素。
`rt-gfx` 若走标准 3D 管线，要注意 `w` 分量和半像素对齐（D3D8 `XYZRHW` 有 `-0.5` 像素约定）。

---

## 11 必须复刻 vs 可丢

### 11.1 必须复刻（游戏跑不起来 / 画面不对）

| 项 | 地址 | 理由 |
|---|---|---|
| **`CGMan` 生命周期** | `Init` `620884C0`、`Release` `62088620` | 一切前提 |
| **对象树 + priority 排序** | 比较器 `6208BC20`、`Insert` `6208AEA0`、`Erase` `6208BC80` | 决定全部绘制顺序（§4） |
| **`UpdateObjects` 毫秒驱动** | `620886F0` | 所有动画/打字机的时间源 |
| **两趟渲染** | `62088790` → `6208D700` + `6208DA00` | 主绘制 |
| **quad 展开** | `6208D7D0` | 4 顶点 → 6 顶点（两条三角形） |
| **混合状态 20 条** | `6208DF00` | alpha/alpha test/无深度写（§3.6） |
| **加色分支** | `0x6208DCB3` | `flags bit1` 时 `DEST=ONE`（§3.7） |
| **`SetScale`/`SetRotate` 锚点掩码** | `6208EF80` / `6208F0B0` | §6.2，锚点语义 |
| **`SetEffect` 1..9** | `62089C20` / `6208E2C0` | 淡入淡出，exe 用 200 ms（§5） |
| **RAT 动画推进** | `62094A10` | fps→每帧毫秒、累积器、fadeIn/Out |
| **关键帧插值** | `620950C0` | **整数除法**，浮点会不一致（§7.6） |
| **文本对象 + 打字机** | `620907F0` / `62090EC0` | `docs/34` 已详述 |
| **`0x4848` / `0x4849` 消息** | — | DLL→exe 的唯一通道（§9.4） |
| **字体表 / `SetFont` / `GetTextMetricsA`** | `6208A280`..`6208A420` | 文本排版尺寸 |
| **`PtCanClick` / 按钮命中** | `62088A00` + `PtInRect` | 交互 |
| **顶点缓冲 + FVF 452** | `Init` | 管线格式 |

### 11.2 可丢（Windows/GDI/DirectShow 特定，或用现代替代）

| 项 | 地址 | 理由 / 替代 |
|---|---|---|
| **`CDShow` 整类** | `62081630`–`6208201F` | DirectShow 视频。exe 只调它的析构（§9.2）。**用系统播放器或直接砍掉** |
| **`CD3DCursor` 整类** | `62081020`–`6208162F` | 硬件光标。**用 OS 光标** |
| **GDI 字体栅格化** | `CreateFontIndirectA` `GetGlyphOutlineA` `CreateCompatibleDC` `GetTextMetricsA` | **用矢量字体 / FreeType / 系统字体**。只需保留 metrics 语义（行高、字宽） |
| **`TextureToBmp`** | `62088B10` | 1 字节空函数（调试桩） |
| **`ReportGObjStatus`** | `62088B20` | 同上 |
| **临界区 `ms_cs`** | `621230C8` | 单线程重写可去掉（但要注意原版遍历时是持锁的） |
| **`IsBadWritePtr` / `IsBadReadPtr`** | 导入 | 现代无用，且是 2002 年的防御性检查 |
| **`CreateThread` / `TlsSetValue` / `ExitThread`** | 导入 | CRT 内部，DLL 本身不用线程 |
| **`RegOpenKeyA` / `RegQueryValueExA`** | 导入 | 读注册表（大概是配置），改成配置文件 |
| **`CamouflageFile`** | `62081E90` | 影片文件伪装，无意义 |
| **`GetTempPathA` / `GetTempFileNameA` / `DeleteFileA`** | 导入 | 临时文件，配合 `CDShow` |
| **`DllEntryPoint`（`AddressOfEntryPoint`，非导出）** | `620A040B` | 加载/卸载钩子，Rust cdylib 不需要 |

### 11.3 静态 CRT 是可丢的大头

| 区域 | 函数数 | 代码量 | 说明 |
|---|---|---|---|
| `< 0x620C0000` | 1553 | `0x3c17a` (240 KB) | 游戏代码 |
| `>= 0x620C0000` | 1334 | `0x4437a` (273 KB) | **静态链接的 MSVC 7.0 CRT + STL** |
| `>= 0x62100000` | 262 | — | CRT 尾部 + 导入跳板 |

**273 KB 的 CRT 可以整个丢掉**，只保留 17 个被游戏代码调用的：
`RtlUnwind`、`_sprintf`、`_qsort`、`??_L@YGXPAXIHP6EX0@Z1@Z`（`operator new[]` 的 EH 帮助）、
以及其余 13 个未命名但明显是 `_ftol` / `__EH_prolog` / `_setlocale` / `__strdup` / `memcpy` 之类。

⇒ **真正要复刻的游戏代码只有约 240 KB**，占 DLL `.text` 的 42%，占全项目约 11%。**这大幅降低了工作量估计。**

---

## 12 知识库候选条目

按「名称 / 地址 / 一句话」格式，可直接进 `rev.db`：

```
CGMan::Render                / 0x62088790 / 2D 主绘制，拿到设备后调 sub_6208D700 与 sub_6208DA00
CGMan::UpdateObjects         / 0x620886F0 / 每帧毫秒驱动，按 priority 中序遍历调用 vtable+0x28
CGMan::SetPriority           / 0x620892F0 / 改 priority 靠 erase+reinsert 有序树，不是原地改键
CGMan::GetPriority           / 0x62089400 / 直接 return [obj+0xC]，证明 priority 就在这个偏移
CGMan::SetEffect             / 0x62089C20 / 效果 1=淡入 2=淡出，k1 是时长毫秒（exe 传 200）
CGMan::SetScale              / 0x62089510 / 6 参数带锚点掩码，0x100=用调用方传的 D3DXVECTOR3
CGMan::SetRotate             / 0x62089590 / 同锚点掩码语义，写四元数到 blk+0x34
CGMan::Init                  / 0x620884C0 / 建 FVF=452 的顶点缓冲，置 flags bit31 = 已初始化
CGMan::GetRect               / 0x62089F00 / 返回 tagRECT，'right/bottom' 是宽高不是右下角
CGMan::Move                  / 0x620891D0 / 改 rect 后 erase+reinsert 树（因为 priority 是键）
CGMan::Release               / 0x62088620 / 释放顶点缓冲与对象树
render_pass1_build_vertices  / 0x6208D700 / Lock 顶点缓冲，中序遍历把每对象 6 顶点/quad 追加进去
render_pass2_draw            / 0x6208DA00 / 开批、DrawPrimitive、vtable+0x38 收尾、关批
sprite_quad_emit             / 0x6208D7D0 / 4 顶点展开 6 顶点（0,1,2,1,2,3），32 字节 XYZRHW
rat_container_draw           / 0x62094DC0 / CGRatObj 不产顶点，递归让 +0x8C 的子对象各写自己的
setup_blend_states           / 0x6208DF00 / 20 条 SetRenderState，SRCALPHA/INVSRCALPHA + ALPHATEST
additive_blend_branch        / 0x6208DCB3 / flags bit1 时 DESTBLEND 改 ONE，切加色混合
obj_update_dispatch          / 0x6208BD10 / 3 条指令 jmp [vtable+0x28]，逐对象 update 入口
rat_animate_tick             / 0x62094A10 / 毫秒累积器 → tick，fps 经 +0xAC 转每帧毫秒
rat_keyframe_eval            / 0x620950C0 / 整数除法线性插值，SetRotate/SetScale 锚点传 centerX/Y
rat_keyframe_step            / 72         / 内存关键帧结构 72 字节（磁盘是 40，运行期展开）
map_comparator               / 0x6208BC20 / 排序主键 (u32)[+0xC]=priority 升序，次键 [+0x2C] 恒 0
obj_ctor_base                / 0x6208BD20 / 对象基类构造，obj+0x04 自指针，obj+0x20 是 tagRECT
xform_blk                    / obj+0x6C   / 变换块：+00 scalingCenter +0C scalingRot +1C scale +28 rotCenter +34 rot +44 translation +50 矩阵
d3dx_matrix_transformation   / 0x620D0478 / 7 参数 = D3DXMatrixTransformation，由 sub_6208EEE0 调用
open_gobj_from_cmem          / 0x62088C50 / 按 CMem 首 dword 的 ASCII tag 分派构造（'T32 ' 等）
msg_text_done                / 0x4848     / DLL→exe WM_APP 消息，文本显示完成
msg_play_sound               / 0x4849     / DLL→exe WM_APP 消息，请 exe 播声音（RAT soundID）
CDShow_Load                  / 0x620817F0 / CoCreateInstance(CLSID_FilterGraph) 建 DirectShow
fvf_sprite                   / 452        / 0x1C4 = XYZRHW|DIFFUSE|SPECULAR|TEX1，顶点 32 字节
```

---

## 13 实现陷阱

1. **`GetRect` 的 `right`/`bottom` 是宽高，不是右下角坐标**
   `sub_6208EF80` 里 `(left + right) * 0.5` 求中心 —— 只有 `right` 是宽才成立。
   把它当 `RECT` 的下标用会算错锚点和点击区域。

2. **`+0x2C` 有一个字段两种用途，最容易串**
   - 对**普通 GObj**：`+0x2C` = `tagRECT.bottom` = **高**（`SetRectEmpty` 初始化，`GetRect` 读取）
   - 对**比较器**：`sub_6208BC20` 把 `obj+0x2C` 当**次键（有符号）**用
   - 对 `.rat` **文件记录**：`+0x2C` = `buttonID`

   三者是不同层的东西。比较器「复用」了 `RECT.bottom` 当次键，这是原版的实现细节 ——
   因为普通对象从不主动设它（构造时清 0），所以次键恒 0、实际不参与排序。
   **不要**因为它名叫「次键」就去 `.rat` 里找字段。

3. **`priority` 是 32 位层号，不是小整数**
   exe 用 `0x70000000`（背景）、`0x30000000`（叠加）、`0x0000F000`（文本）。
   排序时**必须无符号比较**（`jae`/`jbe`），用 `i32` 会把 `0x70000000` 排到最后变成最底。

4. **同 priority 顺序不稳定**
   原版退化到指针序（受堆地址影响）。**不要写测试断言同 priority 的固定顺序。**

5. **关键帧插值是整数除法**
   `(a4 - v49[0]) * (v51[5] - v49[5]) / (v51[0] - v49[0])` 全是 `int`。
   换成 `f32` 会有 ±1 像素漂移，累积到动画末尾就明显了。

6. **`stretchX/Y` 是百分比，除 100 用 float**
   `* 0.0099999998f`，不是 `/100` 的整数 floor。

7. **`yaw/pitch/roll` 单位是度，负数要先 +360**
   `(v6 + (v6 < 0 ? 360 : 0)) * π/180`。少了这步，负数角度插值会反向转。

8. **`ptX/ptY` 前面还有一个修正量**
   `v43[8] += [ebp+0x30] - [a2+0x14]`。直接当屏幕坐标会偏。
   （语义未确定，见 §7.7 —— 不要照着伪代码实现）

9. **`UpdateObjects(0)` 什么都不做**
   `if (*(tree+12) && a2)` —— delta 为 0 直接跳过。跑测试时别传 0 然后以为坏了。

10. **打字机和 RAT 动画共用同一个 delta**
    一帧内所有对象拿到**同一个** `a2`。不要给每个对象单独计时。

11. **`SetEffect` 只设一次，不要每帧调**
    它只写起止值和时长，推进靠 `UpdateObjects`。每帧调会一直重置起点（永远不动）。

12. **加色分支要看 `flags bit1`，不是 `SetEffect` 的返回值**
    `SetEffect` 只是间接设 `flags`；真正的混合切换在 `0x6208DCB3` 读 `[obj+8] & 2`。

13. **`vtable+0x28` 是「每帧更新」，`vtable+0x48` 是「产出顶点」，别搞混**
    - `+0x28` 由 `UpdateObjects` 调，参数是 delta 毫秒
    - `+0x48` 由 `sub_6208D700` 调，参数是顶点缓冲写指针，返回**写入的顶点数**（不是字节数）
    - `+0x38` 由 `sub_6208DA00` 在绘制后调，做收尾

14. **`CGRatObj` 本身不画，画的是它的子对象**
    `+0x8C` 是子对象集合，`+0x74` 是 shape 数组（`CGSpriteObj` 用）。
    对 `CGRatObj` 调 `+0x48` 只会得到「所有子对象顶点数之和」。

15. **不要把 273 KB 的 CRT 算进工作量**
    `>= 0x620C0000` 全是静态 MSVC 7.0 CRT/STL，游戏代码只有约 240 KB。

---

## 14 未确定

诚实清单。这些**没有**足够证据，任何据此写的代码都要标注「待验证」。

| # | 项目 | 现状 | 需要什么才能确认 |
|---|---|---|---|
| 1 | 比较器**次键 `obj+0x2C` 的真实来源** | 主键 `obj+0x0C`=priority 已确认（`GetPriority` 直接读它）。次键只找到基类构造的清零，无专门 setter | 全量搜 `[reg+0x2C]` 写入点并逐个排除（已排除 2 处，可能还有） |
| 2 | `SetTextureStageState` **type 16/17/18/19/20 的语义** | 已确认 1..6 号是 `COLOROP/COLORARG1/COLORARG2/ALPHAOP/ALPHAARG1/ALPHAARG2`，值 4/2/0/4/2/0（`MODULATE × TEXTURE/DIFFUSE`）。16/17 传 2、18/19/20 传 0 的含义未定 | 对照 `d3d8types.h` 的 `D3DTSS_*` 枚举顺序，或跑起来抓状态 |
| 3 | `SetEffect` mode `0x2000000` vs `0x3000000` **各是哪一位** | 都切到加色，但控制 `flags` 的 `0x1000`/`0x10`/`0x200000` 中的哪个没拆开 | 手读 `sub_6208E2C0` case 3..6 的完整汇编（约 1573 B 里的 4 个分支） |
| 4 | `ptX/ptY` 的**修正量**语义 | §7.7：汇编是 `v43[8] += [ebp+0x30] - [a2+0x14]`，但 `ebp = *(u32*)a2` 而 `a2` 指向两个 float 坐标 ⇒ IDA 对 `v44/v45` 的类型推断与解引用矛盾，无法定性 | 手读 `sub_620950C0` 入口到 `0x62095155` 的完整汇编 + `sub_62094A10` 里 `v44/v45` 的构造，确认 `ebp` 真正的来源 |
| 5 | `+0xA4` vs `+0xA0` **两个 tick 计数器的分工** | 看到 `this[41]` 和 `this[40]` 各自累加，`this[40]` 用于 fadeIn/Out，`this[41]` 用途未完全追 | 追 `this[41]` 的所有读点 |
| 6 | `0x4848` / `0x4849` 之外**是否还有别的 WM_APP 消息** | 只找到这两条 | 搜 DLL 内所有 `PostMessageA` 调用点（USER32 导入，应该只有几处） |
| 7 | 对象类型码 `0x400`/`0x404`/`0x411`/`0x412`/`0x800`/`0x804`/`0x1000`/`0x2000` 的**具体含义** | 只确认了 `0x20`=文本、`0x2000`=3D prime、`0x800`=TBM（`OpenGObjFromCMem` 里 `'TBM '` → ctor `6209AD70` → GetType 返回 `0x800`） | 把 18 个类型码和 7 个 ctor 一一对上 |
| 8 | `.rat` `state16` 的**其余 15 位** | `docs/28` 说只用 bit0 | 继续往上追 `sub_62092AC0` |
| 9 | 加色路径在**实际美术资源里的使用率** | 只确认代码存在 | 统计所有 `.rat` 的 `Key.diffuse` 与对象 flags bit1 |
| 10 | **设备 vtable 的 disp → D3D8 方法名映射** | 已知设备对象相对裸 `IDirect3DDevice8` **偏移 +0x20**（`raw = disp - 0x20`），`+0xC8`=SetRenderState、`+0xFC`=SetTextureStageState、`+0xF4`=SetTexture 已确认；但 `+0x14C`（提交图元）、`+0x130`（传 FVF 452）、`+0xD8`、`+0xE0` 未逐个对上 | 用 D3D8 SDK 的 `IDirect3DDevice8Vtbl` 顺序算：`raw/4` = 方法索引，逐个核名 |
| 11 | `dword_62123138`（本帧顶点数）**由谁写** | 全 DLL 只有 2 处读、0 处写 ⇒ 必然被 exe 或其他 DLL 直接改 | 在 `GA_chs_window.exe` 里搜对 `0x62123138` 的引用（它 import 了 DLL，但导出表里没这个全局，可能走硬编码地址） |
| 12 | 变换结构 `blk` 的**最终归属**：`.rat` 对象和 T32 对象共不共用同一套 `blk` 布局 | `sub_6208EEE0` 读的是 `blk+0x00..0x44` 并调 `D3DXMatrixTransformation`（§6.2 已验证）。但 `sub_6208EF80/6208F0B0` 只写 `blk+0x00/0x1C/0x28/0x34`，`blk+0x44` 由谁写没找到 | 搜 `blk+0x44` 的写入点（`[reg+0x44]` 里不属于对象 `+0x44` 的那些） |
| 13 | `blk+0x00..0x08` 与 `blk+0x44..0x4C` **哪个是真正的平移** | 按 D3DX 参数序 `+0x00`=`scalingCenter`、`+0x44`=`translation`，但 `SetScale` 只写 `+0x00`，从没写 `+0x44` ⇒ `translation` 可能另有来源（可能是 `Move` 走的另一条路） | 追 `Move` 的 `vtable+0x10`(`sub_6208E2C0`) 是否最终写 `blk+0x44` |
| 14 | `sub_620D0478` 指向的**具体 D3DX 函数** | 7 参数 + 参数序与 `D3DXMatrixTransformation` 完全吻合，但它是 `off_6211EA5C` 间接跳转（`0x6211EA5C` 的值是 `0x620D0467`），实际目标在 CRT 区 | 读 `0x620D0467` 的完整实现，确认是 `D3DXMatrixTransformation` 还是自写等价物 |

---

## 15 附录：分析数据来源

| 数据 | 路径 | 说明 |
|---|---|---|
| 全量反编译 | `target/ida_pseudo/Iks2DGrp.c` | 3,474,676 B，2887 函数段，IDA 9.1 Hex-Rays |
| 函数索引 + 调用图 | `target/ida_index/Iks2DGrp.json` | 2887 函数 / 116 导出 / 165 导入 |
| 导出表 | `target/exports.json` | 115 条 `[name, ea]` |
| 导入表 | `target/imports.json` | 按模块分组，165 条 |
| 查询工具 | `tools/asm_query.py 2d ...` | `overview` / `class` / `fn` / `callers` / `callees` / `sigs` / `big` |
| 工具说明 | `docs/逆向工具说明.md` | — |

自制辅助脚本（在 `target/r2d/`，非交付物）：

| 脚本 | 用途 |
|---|---|
| `xdis.py` | capstone 按 VA 反汇编 |
| `sym.py` | 带 IAT/导出名注释的反汇编 |
| `ptrs.py` | 转储 32 位指针表（读 vtable 用） |
| `findoff.py` | 找所有写 `[reg+offset]` 的指令 |
| `rsargs.py` | 提取 `SetRenderState(State, Value)` 实际参数 |
| `vcall.py` | `call [reg+disp]` 频次直方图 |
| `refs.py` | 引用某绝对地址的所有指令 |
| `callers.py` | 直接 call/jmp 交叉引用 |
| `peimp.py` | 列 PE 导入 |
| `vtables.py` | 扫 `.rdata` 找 vtable 并读 GetType 槽 |
| `typecodes.py` | 扫 `mov eax,imm32; retn` 恢复类型码枚举 |
