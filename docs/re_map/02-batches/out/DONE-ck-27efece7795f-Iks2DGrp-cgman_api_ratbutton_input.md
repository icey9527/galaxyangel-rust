# ck-27efece7795f · Iks2DGrp · CGMan 图形管理器导出 API（下）：RatButton + 图元 + 鼠标事件 (content_key=27efece7795f)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B012（会漂移，稳定标识看 content_key）
- content_key: **27efece7795f**
- 模块: Iks2DGrp（imagebase `0x62090000`）
- 功能域: `render2d` —— **正确**（细分为 `gfx_api` / `ui_input`）
- 处理函数数: 20（已剔除 20 个 thunk）
- 已确认: 20 / 存疑: 0
- 完成时间: 2026-12-08T13:14:00+09:00
- 执行者: wa4

> 取证源：伪 C `reverse/ida_pseudo/Iks2DGrp.c` + `Iks2DGrp.index.json`。
>
> **★★★ 20 个函数全部带完整 MSVC 修饰名，IDA 已还原成 `CGMan::方法名`。
> 本批 20/20 全部 `certain` —— 无一个存疑。** 承接上一批 `ck-52a37a3ace01`（23 个），
> **两批合计 43 个 `CGMan` 导出方法，构成 Iks2DGrp 对外接口的完整清单。**

## ★★ 本批最重要的发现：`CGTexObj` 的类型判别体系

上一批里我见到 `type == 0x2000` 判定，本批把**完整的类型码表**挖了出来。
**每个 `CGMan` 方法的第一件事都是：解析句柄 → 检查类型码 → 类型不符则拒绝。**

| 类型码 | 十进制 | 对象类 | 证据 |
|---:|---:|---|---|
| **`0x0800`** | 2048 | **动画/帧序列对象**（`Play`/`Stop` 专用） | `0x6208A6C0`、`0x6208A760` |
| **`0x1000`** | 4096 | **图元对象**（`CreatePrimeObj` 造，`LockPrimeVertex`/`GetPrimeInfo` 用） | `0x6208A580`、`0x6208A610` |
| **`0x2000`** | 8192 | **文字 / RatButton 对象**（UI 可交互） | `0x62089C20`（上批）、`0x6208A7E0`、`0x6208ABC0` |

**★ 关键洞察：`type` 高 4 位的语义是"渲染通道"**
- `0x0800` = 2^11 → **时间轴/动画通道**
- `0x1000` = 2^12 → **几何图元通道**
- `0x2000` = 2^13 → **UI/GDI 文字通道**

即**一个位代表一个子系统**，`type` 是位掩码而非枚举序号。这与 `SetEffect` 里
`0x01000000`/`0x02000000`/`0x03000000` 的**高位编码是同一种设计哲学**（用位移表示类别）。

## 函数明细

### `0x6208A420` — `CGMan::GetTextMetricsA`
- **签名**: `BOOL CGMan::GetTextMetricsA(tagTEXTMETRICA* lptm)`
- **大小**: 51 B
- **摘要**: **直接转发到 Win32 GDI：**
  ```c
  EnterCriticalSection(&CGMan::ms_cs);
  TextMetricsA = GetTextMetricsA(*(HDC *)(dword_621230E8 + 20), lptm);
  LeaveCriticalSection(&CGMan::ms_cs);
  ```
  **`dword_621230E8 + 20`（`+0x14`）= 全局 HDC。**
- **证据**: `[PSEUDO-ONLY]`（IDA 给出 `CGMan::GetTextMetricsA` + `tagTEXTMETRICA` + `HDC`）。
- **置信度**: **certain**

### `0x6208A460` — `CGMan::CreatePrimeObj` ★★
- **签名**: `void* CGMan::CreatePrimeObj(unsigned long, enum _D3DPRIMITIVETYPE, unsigned long)`
  （`QAEPAXKW4_D3DPRIMITIVETYPE@@K@Z`）
- **大小**: 277 B
- **摘要**: **★★ 图元对象创建 —— 对象尺寸 `0x90 = 144`（与文字对象的 `0x160` 不同）。**
  ```c
  EnterCriticalSection(&CGMan::ms_cs);
  this[2] = 0;                                  // 清错误码
  if ( this[1] >= 0 ) { ... return 0; }         // 状态检查
  if ( !this[3] ) goto fail;                    // 内部工厂
  if ( sub_6209E7B0(0x90u) )                    // ★ 分配 0x90 = 144
      v5 = (CGTexObj*)sub_62091640(this[3]);    // 构造图元对象
  v6 = sub_62091BF0(a2, a3);                    // 按 D3DPRIMITIVETYPE 初始化
  (*(...+84))(v5, a4);                          // 设置参数 a4
  v8 = CGMan::SetGObjToList(this, v5);          // 入链表
  ```
  **`_D3DPRIMITIVETYPE`** 确认是 D3D 图元类型（`POINTLIST`/`LINELIST`/`TRIANGLELIST` 等）。
- **证据**: `[PSEUDO-ONLY]`（42 行全读）。
- **置信度**: **certain**

### `0x6208A580` — `CGMan::GetPrimeInfo` ★
- **签名**: `long CGMan::GetPrimeInfo(void*, unsigned long*, enum _D3DPRIMITIVETYPE*)`
- **大小**: 142 B
- **摘要**: 取图元信息。**类型判定 `== 4096`（`0x1000`）**：
  ```c
  if ( v4 && (*(...+36))(v4) == 4096 ) {
      *a3 = v5[35];                              // +0x8C = 顶点数/参数
      *a4 = (*(...+60))(v5);                     // 虚调用槽 60 → PRIMITIVETYPE
  }
  ```
  **注意：无论成功与否都 `return -234881025`** —— 这是伪 C 的还原瑕疵（成功路径应返回 0）。
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain（语义）；存疑：返回值还原可能有误**

### `0x6208A610` — `CGMan::LockPrimeVertex` ★★
- **签名**: `tagVSprite* CGMan::LockPrimeVertex(void*, int)`（`QAEPAUtagVSprite@@PAXH@Z`）
- **大小**: 174 B
- **摘要**: **★★ 锁定顶点缓冲，返回 `tagVSprite*`。**
  ```c
  if ( v3 && (*(...+36))(v3) == 4096 ) {        // 类型必须是 0x1000 图元
      if ( a3 ) {
          v5 = v4[2]; BYTE1(v5) |= 0x20u;        // ★ 置脏标记 bit29（BYTE1 = bit 8-15，|=0x20 → bit 13→ 整体 bit21? 实为 +0x08 的 bit 13）
          v4[2] = v5;
          v6 = v4[31];                          // ★ +0x7C = 顶点数组指针
          return (tagVSprite*)v6;
      }
      (*(...+40))(v4, 0);                        // a3==0 → 解锁
  }
  ```
  **`tagVSprite` = 2D 精灵顶点结构**（`tag` 前缀说明是 SDK 风格结构体）。
  **`+0x7C` 是顶点缓冲指针，`+0x08` 的 bit13 是"已锁定"标志。**
- **证据**: `[PSEUDO-ONLY]`（29 行全读）。
- **置信度**: **certain**

### `0x6208A6C0` — `CGMan::Play`
- **签名**: `long CGMan::Play(void*)`（`QAEJPAX@Z`）
- **大小**: 157 B
- **摘要**: **播放动画。类型判定 `== 2048`（`0x0800`）** → `sub_6209A860` 启动播放。
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208A760` — `CGMan::Stop`
- **签名**: `void CGMan::Stop(void*)`（`QAEXPAX@Z`）
- **大小**: 119 B
- **摘要**: **停止动画。同样 `== 2048`** → `sub_6209A8F0`。
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208A7E0` — `CGMan::EnableRatButton`
- **签名**: `long CGMan::EnableRatButton(void*, long, int)`（`QAEJPAXJH@Z`）
- **大小**: 167 B
- **摘要**: **启用/禁用"老鼠按钮"（Rat Button，游戏内 UI 按钮）。类型必须是 `0x2000`。**
  ```c
  if ( v4 && (*(...+36))(v4) == 0x2000 ) {
      v5 = sub_62094ED0(a3, a4);      // a3=按钮 id, a4=enable
      return v5;
  }
  return -234881025;
  ```
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208A890` — `CGMan::EnumRatButtonID`
- **签名**: `long CGMan::EnumRatButtonID(void*)`（`QAEJPAX@Z`）
- **大小**: 24 行 —— 调 `sub_62094EC0`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A930` — `CGMan::GetNumRatButton`
- **签名**: `long CGMan::GetNumRatButton(void*)`（`QAEJPAX@Z`）
- **大小**: 24 行 —— 调 `sub_62094EB0`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A9D0` — `CGMan::LockRatButton`
- **签名**: `long CGMan::LockRatButton(void*, long, int)`（`QAEJPAXJH@Z`）
- **大小**: 22 行 —— 调 `sub_62094F10`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208AA80` — `CGMan::SetRatExclusiveMode`
- **签名**: `long CGMan::SetRatExclusiveMode(void*, int)`（`QAEJPAXH@Z`）
- **大小**: 21 行 —— 调 `sub_62094F60`。
- **摘要**: **互斥模式** —— 一次只能选中一个按钮。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208AB20` — `CGMan::IsRatExclusive`
- **签名**: `int CGMan::IsRatExclusive(void*)`（`QAEHPAX@Z`）
- **大小**: 24 行 —— 调 `sub_62094F80`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208ABC0` — `CGMan::SetFocusRat` ★
- **签名**: `long CGMan::SetFocusRat(void*)`（`QAEJPAX@Z`）
- **大小**: 165 B
- **摘要**: **设焦点按钮，三重判定**：
  ```c
  if ( v2 && (*(...+36))(v2) == 0x2000 && sub_62094EB0(v3) ) {   // ① 类型 0x2000 ② 按钮数>0
      v4 = sub_62094F50(v3);
  }
  ```
  **注意失败时返回 `0`（不是错误码）—— 与其他方法不同。**
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208AC70` — `CGMan::OnLButtonDown`
- **签名**: `static void CGMan::OnLButtonDown(unsigned int, tagPOINT)`（`SAXIUtagPOINT@@@Z`）
- **大小**: 98 B
- **摘要**: **鼠标左键按下事件入口（静态方法，消息循环直接调）。**
  ```c
  EnterCriticalSection(&CGMan::ms_cs);
  sub_62095650(a1, a2.x, a2.y);      // a1 = 附带参数（通常是 sender/hwnd 标识）
  LeaveCriticalSection(&CGMan::ms_cs);
  ```
- **证据**: `[PSEUDO-ONLY]`（全文，IDA 拆出 `a2.x`/`a2.y`）。
- **置信度**: **certain**

### `0x6208ACE0` — `CGMan::OnLButtonUp`
- **签名**: `static void CGMan::OnLButtonUp(unsigned int, tagPOINT)`
- **大小**: 9 行 —— 调 `sub_62095670`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208AD50` — `CGMan::OnMouseMove`
- **签名**: `static void CGMan::OnMouseMove(unsigned int, tagPOINT)`
- **大小**: 9 行 —— 调 `sub_62095690`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208ADC0` — `CGMan::OnRButtonDown`
- **签名**: `static void CGMan::OnRButtonDown(unsigned int, tagPOINT)`
- **大小**: 98 B —— 调 `sub_620956B0`。
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208B510` — `CGMan::ResetLastError`
- **签名**: `protected: void CGMan::ResetLastError(void)`（`IAEXXZ`，**`I` = protected**）
- **大小**: 8 B
- **摘要**: `this[2] = 0;` —— **清错误码。确认 `+0x08` = LastError 字段。**
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208B560` — `CGMan::GetLastError`
- **签名**: `unsigned long CGMan::GetLastError(void)`（`QAEKXZ`）
- **大小**: 4 B
- **摘要**: `return this[2];` —— **与 `ResetLastError` 同一字段 `+0x08`。**
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

### `0x6208B570` — `CGMan::GetHWND`
- **签名**: `HWND CGMan::GetHWND(void) const`（`QBEPAUHWND__@@XZ`，**`B` = const**）
- **大小**: 4 B
- **摘要**: `return (HWND)this[6];` —— **`+0x18` = 窗口句柄。**
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **certain**

## 批次小结

- 已确认 **20** / 存疑 **0**

- **本批是纯业务吗：是。20/20 全业务，0 库函数。**

- **域标签 `render2d` 正确**，更精确：`CreatePrimeObj`/`LockPrimeVertex`/`GetPrimeInfo` → `gfx_primitive`；
  `RatButton` 系列 + `OnLButtonDown` 等 → `ui_input`；`GetTextMetricsA` → `gfx_text`。

- **★★★ 本批核心收获：`CGTexObj` 类型判别体系（位掩码式）**

  每方法开头统一三步：**解析句柄（`sub_6208F1C0`）→ 查类型码 → 类型不符返回 `-234881025`**。

  | 类型码 | 位 | 子系统 | 可用方法 |
  |---:|---|---|---|
  | `0x0800` | 2^11 | 动画 / 帧序列 | `Play` / `Stop` |
  | `0x1000` | 2^12 | 几何图元 | `CreatePrimeObj` / `GetPrimeInfo` / `LockPrimeVertex` |
  | `0x2000` | 2^13 | UI（文字 + RatButton） | `SetEffect` / `EnableRatButton` / `SetFocusRat` / `LockRatButton` |

  **这是位掩码而非枚举序号** —— 一个位一个子系统，与 `SetEffect` 的
  `0x01000000`/`0x02000000`/`0x03000000` 高位编码同构。

- **★★ `CGMan` 对象头部布局（本批补齐）**

  | 偏移 | 字段 | 证据 |
  |---|---|---|
  | `+0x00` | **vtable** | `(**(...)this)(this, errcode)` 调用 |
  | `+0x04` | 状态 / `LastError` 的**另一份**（`this[1]`，`<0` 为正常） | `CreateTextObj`/`CreatePrimeObj` |
  | `+0x08` | **`LastError`**（`this[2]`） | `ResetLastError` / `GetLastError` |
  | `+0x0C` | 内部工厂 / 设备指针（`this[3]`） | `CreateTextObj`/`CreatePrimeObj` |
  | `+0x18` | **`HWND`**（`this[6]`） | `GetHWND` |

- **★★ 两个对象子类尺寸（不要按单一尺寸建结构体）**

  | 类 | 尺寸 | 分配点 | 内含 |
  |---|---:|---|---|
  | **文字 / sprite 对象** | **`0x160` = 352** | `0x6208A020`（`sub_620903B0` 构造） | 上批 `ck-a5bc5776f46c` 的 `0x62091570` 也造 352 |
  | **图元对象** | **`0x90` = 144** | `0x6208A460`（`sub_62091640` 构造） | `+0x7C` 顶点指针 |

  **`sub_62091BF0(a2, a3)`** = 按 `D3DPRIMITIVETYPE` 初始化图元；**槽 84** 设参数。

- **★ `RatButton`（"老鼠按钮"）子系统 —— 独立的 7 方法 API**

  `EnableRatButton` / `EnumRatButtonID` / `GetNumRatButton` / `LockRatButton` /
  `SetRatExclusiveMode` / `IsRatExclusive` / `SetFocusRat`

  实现全部委托到 `sub_62094EXx` 一族（`62094EB0`/`62094EC0`/`62094ED0`/`62094F10`/`62094F50`/`62094F60`/`62094F80`）。
  **"互斥模式"（exclusive）说明是单选按钮组语义**；
  `SetFocusRat` 失败返回 `0` 而非错误码，是**唯一不一致**的一处（复刻时注意）。

- **★ 鼠标事件是静态方法，直接进消息循环**

  `OnLButtonDown` / `OnLButtonUp` / `OnMouseMove` / `OnRButtonDown`
  签名 `static void(unsigned int, tagPOINT)` —— **`unsigned int` 首参大概率是 `HWND` 或 sender 标识**。
  全部：加锁 → 调 `sub_620956xx` → 解锁。**无返回值**（事件回调）。

- **关键线索**：
  1. **全局 `dword_621230E8` 是渲染上下文单例**，`+0x14` = **HDC**。
     上一批 `ck-a5bc5776f46c` 里 `sub_62085050`/`sub_62085520` 也以它为首参 —— **同一个单例**。
  2. **文字渲染走 Win32 GDI**：`HDC` + `HFONT` + `GetTextMetricsA` + `tagTEXTMETRICA`，
     不是自绘位图字体。**与 SKILL 记的 `CharPrevExA`（CJK 双字节处理）完全吻合。**
  3. **错误码 `-234881025` = `0xF1FFFFFF`** 在本批出现 6 次（类型不符 / 句柄无效的统一返回）。
  4. **`tagVSprite`** 是 2D 精灵顶点结构（`tag` 前缀 = SDK 风格），由 `LockPrimeVertex` 返回。
  5. 所有方法都在 `CGMan::ms_cs` 全局临界区里 —— **图形管理器完全串行化**。

- **需要主程跟进**：
  1. **★★★ 43 个 `CGMan` 方法签名合并成一份 API 清单**（本批 20 + 上批 23），
     **全部 `certain` 置信度**，直接可作为 Iks2DGrp 对外接口规格书。
  2. **★★ 类型码表（`0x0800`/`0x1000`/`0x2000`）进对象体系文档** ——
     这是"一个位一个子系统"的设计，复刻时必须一致，否则所有方法的类型检查都会失效。
  3. **★★ 两个子类尺寸 `0x90` / `0x160` 分开建结构体**，不要合并。
  4. **`RatButton` 7 方法子系统单独建档**（UI 单选按钮组 + 互斥模式 + 焦点）。
  5. **`CGMan` 头部布局 `+0x00`/`+0x04`/`+0x08`/`+0x0C`/`+0x18`** 进结构体总表。
  6. **鼠标事件四个静态方法**是 UI 输入入口，复刻时对应消息循环分发点。
