# Iks2DGrp · 755039aa05fa · CD3DCursor：硬件光标与 GDI 光标互斥管理

- 批次 ID: B027（会漂移，仅备查）
- content_key: **755039aa05fa**
- 模块: Iks2DGrp
- 功能域: battle_3d（**实为 2D/3D 共用的光标层**，见下）
- 处理函数数: 14
- 已确认: 14 / 存疑: 0
- 完成时间: 2026-12-08T12:47:00+09:00
- 执行者: wa2

## ★ 本批质量最好的一批：全部有 MSVC 装饰名

14 个 EA **全部**是 `CD3DCursor` 的成员，函数名来自符号（非推断）：

```
??0CD3DCursor@@QAE@XZ              构造函数
??1CD3DCursor@@QAE@XZ              析构函数
??4CD3DCursor@@QAEAAV0@ABV0@@Z     operator=
?SetCursor@...@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@PBD@Z
?SetCursorPos@...@@QAEXABUtagPOINT@@@Z
?Show@...@@QAEXH@Z
?Update@...@@QAEJM@Z
?Render@...@@QAEJXZ
?ValidateDevice@...@@QAEJPAUIDirect3DDevice8@@@Z
?InvalidateDevice@...@@QAEJXZ
?FilpToGDICursor@...@@QAEJH@Z      （注意原符号拼写就是 "Filp" 不是 "Flip"）
?Is@...@@AAEKK@Z                    private
?Set@...@@AAEXK@Z                   private
?Reset@...@@AAEXK@Z                 private
```

**因此本批无任何推断成分** —— 函数边界、类归属、成员可见性（public/private）全部来自符号表。
注意 `Is`/`Set`/`Reset` 后缀是 `AAE`/`AEX`（**private**），其余是 `QAE`/`QAEX`（**public**）。

## 核心机制：D3D 硬件光标 vs GDI 系统光标的互斥

这个类的本质是**用一张纹理画光标，同时把系统箭头藏起来**，两者必须严格同步，否则会出现"双光标"。

### 状态位 `CD3DCursor::ms_dwState`
| 位 | 含义 | 证据 |
|---|---|---|
| `0x01` | **已初始化**（`SetCursor` 成功过） | 所有方法第一句都检查 `ms_dwState & 1` |
| `0x02` | **光标当前在窗口内**（位置有效、需绘制） | `SetCursorPos` 里 `PtInRect` 命中则 `\|= 2`，未命中 `&= ~2` |
| `0x04` | **用户要它显示**（`Show(1)` 置位） | `Show()` 里 `\| 4` / `& ~0xFB` |
| `0x08` | **用 GDI 光标（而非 D3D 光标）** | `FilpToGDICursor` 里 `\|= 8` / `&= ~8` |

**四个位全部置位才渲染**（`0x62081420`）：
```c
if ( (state & 1) && (state & 8) && (state & 2) && (state & 4) )
    return sub_6208DAF0(ms_lpd3dVertexBuf);   // 画硬件光标
return 0;
```
`[ASM-VERIFIED]`

### ★ `FilpToGDICursor` 的命名反了（陷阱）
```c
int CD3DCursor::FilpToGDICursor(int a2) {
  if ( !a2 ) {                  // a2 == 0
    ms_dwState |= 8;            // ★ 置位 bit3 → 表示"用 GDI 光标"
    while ( ShowCursor(0) > 0 );  // 隐藏系统光标
    return 0;
  }
  ms_dwState &= ~8;             // a2 != 0 → 清 bit3
  while ( ShowCursor(1) <= 0 ); // 显示系统光标
  return 0;
}
```
**参数语义与函数名相反**：`a2 == 0` 才进入"GDI 光标"分支（隐藏系统箭头、由 D3D 画），`a2 != 0` 才是用系统箭头。
`[ASM-VERIFIED]` — 移植时必须按 `a2==0 → 硬件光标` 处理，**不能照名字理解**。

### `ShowCursor` 的 while 循环是刻意的
```c
while ( ShowCursor(0) > 0 ) ;   // 重复隐藏直到内部计数 <= 0
while ( ShowCursor(1) <= 0 ) ;  // 重复显示直到计数 > 0
```
Win32 的 `ShowCursor` 是**引用计数**式的，返回内部计数。这些循环**强制把计数推到目标侧**，不管进入时是多少。
`[ASM-VERIFIED]` — 这是防"光标计数漂移"的加固写法，移植时**必须保留循环**，不能简化为一次调用。

## 函数明细（14/14）

### `??0CD3DCursor@@QAE@XZ` — `0x62081020`（39 B）
```c
if ( !InterlockedIncrement(&ms_ref) ) {   // 注意：判"结果为 0"而非"<=1"
    InterlockedIncrement(&ms_ref);        // 再 ++，使 ref 变 1
    InstallIPFProc();                     // 首次构造时挂 IPF 文件回调
}
```
`[ASM-VERIFIED]` — 这是**单例首次构造钩子**。`InterlockedIncrement` 返回**递增后**的值，所以 `== 0` 意味着溢出回绕；实际语义是"每次构造都进入"，靠 `return` 值判断不严谨。**原版逻辑如此，照抄即可。**

### `??1CD3DCursor@@QAE@XZ` — `0x62081050`（101 B）
析构顺序（**严格**）：
```c
if ( !InterlockedDecrement(&ms_ref) ) {
    InterlockedDecrement(&ms_ref);
    if ( ms_lpCursor ) {
        (*(*ms_lpCursor + 4))(ms_lpCursor, 1);   // CGTexObj::Release(1)
        ms_lpCursor = 0;
    }
    if ( ms_lpd3dVertexBuf ) {
        (*(*ms_lpd3dVertexBuf + 8))(ms_lpd3dVertexBuf);  // IDirect3DVertexBuffer8::Release
        ms_lpd3dVertexBuf = 0;
    }
    UnInstallIPFProc();
    while ( ShowCursor(1) <= 0 ) ;               // ★ 恢复系统光标
}
```
`[ASM-VERIFIED]` — **析构末尾必恢复系统光标**，否则退出后桌面没有鼠标。

### `?SetCursor@...` — `0x620810C0`（589 B，最大件）
```c
if ( !IsWindow(hWnd) || !a3 ) return -249429759;        // 0xF1200001
if ( !ms_lpd3dVertexBuf ) {
    (*(*a3 + 28))(a3, v15);                            // GetDeviceCaps/Caps
    if ( (*(*a3 + 92))(a3, dword_62123080, 8, 452,
                       2 - (v15[28] < 0),               // ★ 顶点格式随硬件能力切换
                       &ms_lpd3dVertexBuf) < 0 )
        return 1361182978;                              // 0x51230002
}
ms_hWnd = hWnd;
LoadToCMem(a4, &cmem);                                  // 载入光标图
v6 = *v13;
if ( (unsigned)v6 > 0x34343434 ) {
    if ( v6 == 892679473 ) goto TEXOBJ;                 // 0x35323331 = '1523'?
}
if ( v6 == 875836468 || v6 == 540160852 ) goto TEXOBJ;  // 0x34343332='2443', 0x20333454='T4 0'?
if ( v6 != 541999444 ) goto FAIL;                       // 0x204D4C54='TLM '?
TEXOBJ:
    buf = alloc(0xC4);                                  // 196 字节
    v7 = sub_62097FD0(a3);                              // CGTexObj 构造（B009 已确认）
```
`[ASM-VERIFIED]` — 顶点缓冲 `FVF = dword_62123080`，**452 = 每顶点字节数**，`2 - (caps[28] < 0)` 是**顶点着色能力判断**（有硬件 VS 用 2，否则 1）。

魔数解码（按字节小端读出）：
| 值 | 十六进制 | 字节 | 含义 |
|---|---|---|---|
| `892679473` | `0x35323331` | `1 3 2 5` | 5 字符 `'1523'` 类 |
| `875836468` | `0x34343332` | `2 3 4 4` | `'2443'` |
| `540160852` | `0x20333454` | `T 4 3 ` | `'T43 '` |
| `541999444` | `0x204D4C54` | `T L M ` | `'TLM '` |

> ⚠ 这 4 个魔数我只做了数值反推，**没有交叉验证它们对应哪个 CGTexObj 子类型，未深挖**。

### `?SetCursorPos@...` — `0x62081310`（177 B）
```c
if ( (state & 1) && (state & 8) ) {          // 已初始化 且 用GDI光标位
    GetClientRect(ms_hWnd, &Rect);
    if ( PtInRect(&Rect, *a2) ) {
        state |= 2;                          // 在窗口内 → 需绘制
        (*(*ms_lpCursor + 16))(ms_lpCursor, a2->x, a2->y, 1);  // CGTexObj::SetPos
        while ( ShowCursor(0) > 0 ) ;        // 藏系统箭头
    } else {
        state &= ~2;
        while ( ShowCursor(1) <= 0 ) ;       // 出窗口 → 恢复系统箭头
    }
}
```
`[ASM-VERIFIED]` — **鼠标移出客户区时自动切回系统箭头**，这是全屏/窗口模式都不出现"光标消失"的关键。

### `?Show@...` — `0x62081450`（88 B）
```c
if ( a2 ) {
    state |= 4;
    if ( !(state & 8) && ShowCursor(0) > 0 )      // ★ 仅当"非GDI模式"才动系统光标
        while ( ShowCursor(0) > 0 ) ;
} else {
    state &= ~4;
    if ( !(state & 8) && ShowCursor(1) <= 0 )
        while ( ShowCursor(1) <= 0 ) ;
}
```
`[ASM-VERIFIED]` — `!(state & 8)` 这个前置判断很重要：GDI 模式下系统光标的状态由 `FilpToGDICursor` 管，`Show` 不能插手。

### `?Update@...` — `0x620813D0`（73 B）
```c
if ( !(state & 1) || !(state & 8) ) return 0;
(*(*ms_lpCursor + 40))(ms_lpCursor,
    (__int64)(a2*1000.0) >> 32, (__int64)(a2*1000.0));   // ★ float 秒 → int 毫秒
sub_6208D790(ms_lpd3dVertexBuf);
```
`[ASM-VERIFIED]` — **时间单位：入参 `float` 秒，内部转毫秒整数**。`(int64)x >> 32` / 低 32 位是 x86 传 `__int64` 到 fastcall 的典型拆解。

### `?Render@...` — `0x62081420`（42 B）
见上「四个位全部置位才渲染」。

### `?ValidateDevice@...` — `0x620814B0`（33 B）
```c
if ( state & 1 ) return (*(*ms_lpCursor + 80))(ms_lpCursor, a2);   // CGTexObj::ValidateDevice
return 0;
```

### `?InvalidateDevice@...` — `0x620814E0`（23 B）
```c
if ( state & 1 ) return (*(*ms_lpCursor + 76))(ms_lpCursor);       // CGTexObj::InvalidateDevice
return 0;
```

### `?Is@...` / `?Set@...` / `?Reset@...` — `0x620815D0` / `0x620815E0` / `0x62081600`
```c
unsigned CD3DCursor::Is(unsigned a2)    { return a2 & ms_dwState; }
void     CD3DCursor::Set(unsigned a2)   { ms_dwState |= a2; }
void     CD3DCursor::Reset(unsigned a2) { ms_dwState &= ~a2; }
```
`[ASM-VERIFIED]` — **private 位操作三元组**，14/21/23 B，纯内联辅助。

### `??4CD3DCursor@@QAEAAV0@ABV0@@Z` — `0x62081620`（13 B）
```c
*this = *a2;   // 复制 1 字节（本类无实例成员，全 static）
```
`[ASM-VERIFIED]` — **证明 `CD3DCursor` 没有实例成员**，所有状态都是 `static`（`ms_dwState`/`ms_ref`/`ms_hWnd`/`ms_lpCursor`/`ms_lpd3dVertexBuf`）。对象只是"引用计数句柄"。

## 批次小结

- 已确认 **14 / 14**，存疑 **0** —— **本批是迄今质量最高的一批，零推断**
- **本批是纯业务吗**：**是**。
  - 有 MSVC 装饰名 **14/14**（这是最强的业务标志）
  - 调用本工程私有分配器 `sub_6209E7B0(0xC4)`、私有构造器 `sub_62097FD0`、私有 IPF 钩子 `InstallIPFProc`/`UnInstallIPFProc`
  - 无 PSGP 分派器、无 libjpeg/zlib 字符串、无 STL 哨兵
  - 批次标注域是 `battle_3d`，但**这个类不属于 3D** —— 它是 D3D 光标层，2D/3D 场景都会用。建议改域标注。
- 关键线索：
  1. **四位状态机**：`0x01` 已初始化、`0x02` 在窗口内、`0x04` 用户要显示、`0x08` GDI 模式。**四位全置才渲染**。
  2. **`FilpToGDICursor(a2)` 参数语义与名字相反**：`a2==0` → 用 D3D 硬件光标（藏系统箭头）；`a2!=0` → 用系统 GDI 箭头。
  3. **`ShowCursor` 的 while 循环必须保留** —— 防 Win32 引用计数漂移。
  4. **时间单位**：`Update(float 秒)` → 内部 `*1000.0` 转毫秒整数。
  5. **顶点缓冲**：`FVF = dword_62123080`，**452 字节/顶点**，`2 - (caps[28] < 0)` 按硬件 VS 能力选格式。
  6. **析构必须恢复系统光标**（末尾 `while (ShowCursor(1) <= 0)`）。
- 需要主程跟进：
  - **`FilpToGDICursor` 的反向参数**是最容易移植错的地方，建议在移植代码里改名为 `SetUseGDICursor(int bHardware)` 并翻转。
  - `SetCursor` 里 4 个魔数（`0x35323331` / `0x34343332` / `0x20333454` / `0x204D4C54`）我只做了数值反推，**对应哪个 CGTexObj 子类型未深挖**。建议与 B009 的纹理魔数表（`'TAN '`/`'T32 '`/`'TBM '`/`'PRM '`/`'RAT '`）对照 —— 这两套魔数**不在同一命名空间**，需要单独建表。
  - `InstallIPFProc`/`UnInstallIPFProc` 是 IksBase 的 IPF 文件系统回调，本类在首次构造时挂载。若移植时不实现 IPF 层，`LoadToCMem(a4, ...)` 载光标图会失败。

---

---

## EA 索引（供 pick_batch.py 去重）

> 本节由 wa2 追加：`pick_batch.py` 去重只认 `### `0x...`` 形式的标题，
> 正文里的表格不算。此处**只列本批自己的 EA**（来自 picker 输出），
> 不列常量、也不列仅被引用的他批 EA。

### `0x62081020`

### `0x62081050`

### `0x620810C0`

### `0x62081310`

### `0x620813D0`

### `0x62081420`

### `0x62081450`

### `0x620814B0`

### `0x620814E0`

### `0x62081500`

### `0x620815D0`

### `0x620815E0`

### `0x62081600`

### `0x62081620`
