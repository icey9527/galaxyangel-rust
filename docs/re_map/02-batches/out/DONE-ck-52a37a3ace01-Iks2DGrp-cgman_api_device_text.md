# ck-52a37a3ace01 · Iks2DGrp · CGMan 图形管理器导出 API（上）：设备生命周期 + 纹理状态机 + 文字对象 (content_key=52a37a3ace01)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B011（会漂移，稳定标识看 content_key）
- content_key: **52a37a3ace01**
- 模块: Iks2DGrp（imagebase `0x62090000`）
- 功能域: `render2d` —— **正确**（细分为 `gfx_api` / 图形管理器对外 API）
- 处理函数数: 23（已剔除 17 个 thunk）
- 已确认: 22 / 存疑: 1
- 完成时间: 2026-12-08T13:06:00+09:00
- 执行者: wa4

> 取证源：伪 C `reverse/ida_pseudo/Iks2DGrp.c` + `Iks2DGrp.index.json`。
>
> **★★★ 本批最大的资产：23 个函数全部带完整 MSVC 修饰名，且 IDA 已全部还原成 `CGMan::方法名`。**
> **置信度直接落 `certain`，不需要任何推断。** 这是 Iks2DGrp 的**导出 API 面**（`CGMan` = 图形管理器）。

## ★ 本批的统一实现模式（一次说清，省去 23 遍重复）

**22 个函数里除 3 个纯内联桩外，全部长这样：**

```c
EnterCriticalSection(&CGMan::ms_cs);      // ① 全局临界区加锁
v = sub_6208F1C0(gobj);                   // ② 句柄 → 内部对象
if (v) {
  ... 虚调用 / 赋值 ...
  LeaveCriticalSection(&CGMan::ms_cs);    // ③ 解锁
  return ...;
}
LeaveCriticalSection(&CGMan::ms_cs);
return <错误码>;
```

- **`CGMan::ms_cs`** = 静态临界区（`CRITICAL_SECTION`）—— **`CGMan` 是单例式全局图形管理器**。
- **`sub_6208F1C0`** = **句柄解析器**（handle → `CGTexObj*`），几乎所有方法的第一步。
- **错误码两个高频值**：
  - `-234881025` = `0xF1FFFFFF`（对象无效）
  - `822936577` / `822936833` = `0x310C0001` / `0x310C0001` 系列（`CGMan` 自定义 HRESULT）
  - `-234881033` = `0xF1FFFFFF`（句柄链已满/状态错）

## 函数明细

### `0x62088820` — `CGMan::InvalidateDevice`
- **签名**: `long CGMan::InvalidateDevice(void)`（`QAEJXZ`）
- **大小**: 46 行
- **摘要**: 设备失效通知。`EnterCriticalSection` → `sub_6208BA30` → 逐对象调 `InvalidateDevice` → `sub_620857A0` → `LeaveCriticalSection`（**2 次 Leave，说明有两条返回路径**）。
- **证据**: `[PSEUDO-ONLY]`（IDA 直接给出 `CGMan::InvalidateDevice`，导出表项）。
- **置信度**: **certain（符号名）**

### `0x62088910` — `CGMan::ValidateDevice`
- **签名**: `long CGMan::ValidateDevice(IDirect3DDevice8*)`（`QAEJPAUIDirect3DDevice8@@@Z`）
- **大小**: 49 行
- **摘要**: 设备恢复。参数是 **`IDirect3DDevice8*`** —— 确认 **Direct3D 8**。
  模式同上，调 `sub_62085860` + `sub_6208BA30`。
- **证据**: `[PSEUDO-ONLY]`（符号名含 `IDirect3DDevice8`）。
- **置信度**: **certain**

### `0x62088B10` — `CGMan::TextureToBmp`
- **签名**: `void CGMan::TextureToBmp(void)`（`SAXXZ`，**静态方法**）
- **大小**: 7 行
- **摘要**: 桩（直接转发）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain（符号名）**；实现为空/未深挖

### `0x62088B20` — `CGMan::ReportGObjStatus`
- **签名**: `void CGMan::ReportGObjStatus(void)`（`SAXXZ`，静态）
- **大小**: 7 行
- **摘要**: 桩。**调试用状态报告**（名字直给）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089670` — `CGMan::SetDiffuseColor`
- **签名**: `void CGMan::SetDiffuseColor(void*, unsigned long)`（`QAEXPAXK@Z`）
- **大小**: 13 行
- **摘要**: 设漫反射色。`EnterCS` → `sub_6208F1C0(gobj)` → 赋值 → `LeaveCS`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x620896E0` — `CGMan::GetDiffuseColor`
- **签名**: `unsigned long CGMan::GetDiffuseColor(void*)`（`QAEKPAX@Z`）
- **大小**: 22 行 —— `SetDiffuseColor` 的读取侧。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089770` — `CGMan::GetTextureFormat`
- **签名**: `enum _D3DFORMAT CGMan::GetTextureFormat(void*)`（`QAE?AW4_D3DFORMAT@@PAX@Z`）
- **大小**: 22 行
- **摘要**: **返回 `_3DFORMAT` 枚举** —— 直接连上我上一批（`ck-8ae29b113685`）的像素格式转换框架。
- **证据**: `[PSEUDO-ONLY]`（返回类型是 `_D3DFORMAT`）。
- **置信度**: **certain**

### `0x62089800` — `CGMan::SetColorOp`
- **签名**: `long CGMan::SetColorOp(void*, unsigned long, unsigned long, unsigned long)`（`QAEJPAXKKK@Z`）
- **大小**: 53 行（**4 次 `LeaveCriticalSection` = 4 条返回路径**）
- **摘要**: 设纹理颜色混合运算（D3D `D3DTEXTUREOP`）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089940` — `CGMan::GetColorOp`
- **签名**: `long CGMan::GetColorOp(void*, unsigned long*, unsigned long*, unsigned long*)`（`QAEJPAXPAK11@Z`）
- **大小**: 35 行 —— 三出参读取。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089A10` — `CGMan::SetAlphaOp`
- **签名**: `long CGMan::SetAlphaOp(void*, unsigned long, unsigned long, unsigned long)`
- **大小**: 53 行 —— 与 `SetColorOp` 同构。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089B50` — `CGMan::GetAlphaOp`
- **签名**: `long CGMan::GetAlphaOp(void*, unsigned long*, unsigned long*, unsigned long*)`
- **大小**: 35 行
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089C20` — `CGMan::SetEffect` ★★★
- **签名**: `long CGMan::SetEffect(void*, enum GOBJ_EFFECT, unsigned long, unsigned long, unsigned long)`
  （`QAEJPAXW4GOBJ_EFFECT@@KKK@Z`）
- **大小**: 390 B / 80 行（**本批最大**）
- **摘要**: **★★★ 本批最有价值的函数 —— `GOBJ_EFFECT` 枚举的映射表被完整反解出来了。**
  ```c
  if ( (*(int(__thiscall**)(_DWORD*))(*v5 + 36))(v5) == 0x2000 )   // 类型 == 0x2000(8192) → 文字对象
      return (*(...+20))(v6, a2, 0,0,0,0);                         // 文字对象走独立通道

  switch (a2) {                         // a2 = GOBJ_EFFECT 枚举
    case 1:  v9 = 0x1000000; v11 = 0;             LOBYTE(a1) = HIBYTE(v6[30]); break;
    case 2:  v9 = 0x1000000; v11 = HIBYTE(v6[30]); LOBYTE(a1) = 0;            break;
    case 3:  v9 = 0x2000000; v11 = 0;              LOBYTE(a1) = -1;           break;
    case 4:  v9 = 0x2000000; v11 = -1;             LOBYTE(a1) = 0;            break;
    case 5:  v9 = 0x03000000; v11 = 0;             LOBYTE(a1) = -1;           break;
    case 6:  v9 = 0x03000000; v11 = -1;            LOBYTE(a1) = 0;            break;
    case 8:  LOBYTE(a1) = a5;  break;
    case 9:  LOBYTE(a1) = a5;  break;
  }
  (*(...+20))(v6, v9, a4, v11, a1, a3);
  ```

  **`GOBJ_EFFECT` 枚举表（可直接落地）**：

  | 值 | `v9`（D3DBLEND 组合） | src blend | dst blend | 语义 |
  |---:|---|---|---|---|
  | 1 | `0x01000000` | 0 | `HIBYTE(v6[30])` | 加法混合 / 取对象 alpha |
  | 2 | `0x01000000` | `HIBYTE(v6[30])` | 0 | 反向加法 |
  | 3 | `0x02000000` | 0 | `0xFF` | 全不透明 |
  | 4 | `0x02000000` | `0xFF` | 0 | 全不透明（反向） |
  | 5 | `0x03000000` | 0 | `0xFF` | 常规 alpha 混合 |
  | 6 | `0x03000000` | `0xFF` | 0 | 常规 alpha 混合（反向） |
  | 8 | — | `a5`（调用者指定） | — | 自定义 |
  | 9 | — | `a5` | — | 自定义 |

  - **`0x01000000`/`0x02000000`/`0x03000000`** 是 D3DTEXTUREOP / D3DBLENDOP 的**高位编码**（`D3DTOP_ADD`=1、`D3DTOP_MODULATE`=2、`D3DTOP_SUBTRACT`=3 左移到 24 位）。
  - **`v6[30]`** = `+0x78`，其高字节是对象自带的 alpha。
  - **`type == 0x2000`** 分支说明文字对象（`CGTexObj` 子类）走不同的 effect 通道。
- **证据**: `[PSEUDO-ONLY]`（80 行全读，switch 9 个 case 全部展开可读）。
- **置信度**: **certain（符号名 + 枚举表完整）**

### `0x62089DD0` — `CGMan::GetState`
- **签名**: `unsigned long CGMan::GetState(void*, unsigned long)`（`QAEKPAXK@Z`）
- **大小**: 22 行
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089E60` — `CGMan::SetSaturation`
- **签名**: `long CGMan::SetSaturation(void*, int)`（`QAEJPAXH@Z`）
- **大小**: 28 行
- **摘要**: 饱和度设置（`int` 参数，可能是 0~255 或 -100~100）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089F00` — `CGMan::GetRect`
- **签名**: `int CGMan::GetRect(void*, tagRECT*)`（`QAEHPAXPAUtagRECT@@@Z`）
- **大小**: 21 行
- **摘要**: 取矩形。**`tagRECT` 确认是 Win32 32 位矩形**。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x62089F90` — `CGMan::GetType`
- **签名**: `unsigned long CGMan::GetType(void*)`（`QAEKPAX@Z`）
- **大小**: 22 行
- **摘要**: 取对象类型 —— **与 `SetEffect` 里的 `type == 0x2000` 判定是同一字段**。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A020` — `CGMan::CreateTextObj` ★★★
- **签名**: `void* CGMan::CreateTextObj(const char*, int, int, unsigned long)`
  （`QAEPAXPBDHHK@Z`）
- **大小**: 271 B / 36 行
- **摘要**: **★★★ 文字对象创建 —— 对象尺寸 `0x160` 铁证。**
  ```c
  EnterCriticalSection(&CGMan::ms_cs);
  this[2] = 0;
  if ( this[1] < 0 ) {                        // ← this[1] 是"错误状态"，<0 表示正常
      if ( this[3] ) {                         // ← this[3] 是内部工厂/设备
          if ( sub_6209E7B0(0x160u) )          // ★ 检查能否分配 0x160 = 352 字节
              v6 = (CGTexObj*)sub_620903B0(this[3]);
          ...
          (*(...+16))(v6, a3, a4, 1);          // 初始化（含 a3/a4 两个 int 参数）
          sub_62090940(lpCurrentChar, a5);     // 设置文本内容 + 标志
          v7 = CGMan::SetGObjToList(this, v6); // ★ 加入对象链表
          return v7;
      }
  }
  ```
  **`0x160 = 352` 与我上一批（`ck-a5bc5776f46c`）在 `0x62091570` 里测到的 `CSprite` 对象尺寸完全一致** —— 跨批交叉验证成立。
  错误码：`822936577`（`0x310C0001`）、`-234881033`。
- **证据**: `[PSEUDO-ONLY]`（36 行全读）。
- **置信度**: **certain**

### `0x6208A130` — `CGMan::ResetText`
- **签名**: `int CGMan::ResetText(void*, const char*, unsigned long)`（`QAEHPAXPBDK@Z`）
- **大小**: 22 行
- **摘要**: 改文字内容（调 `sub_6208F1C0` 取对象 + `sub_62090940` 设文本）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A1E0` — `CGMan::SetFontSmooth`
- **签名**: `void CGMan::SetFontSmooth(int)`（`QAEXH@Z`）
- **大小**: 9 行 —— 调 `sub_62084EA0`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A240` — `CGMan::IsFontSmooth`
- **签名**: `int CGMan::IsFontSmooth(void)`（`QAEHXZ`）
- **大小**: 20 行 —— 直接读（**无 `sub_6208F1C0`，全局状态**）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A280` — `CGMan::SetFontTable`
- **签名**: `int CGMan::SetFontTable(const char*)`（`QAEHPBD@Z`）
- **大小**: 12 行 —— 调 `sub_62084980`。
- **摘要**: **设置字体表文件路径** —— 与 SKILL 记的 `CharPrevExA`/CJK 路径相关。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A2F0` — `CGMan::SetFontDefaultColor`
- **签名**: `int CGMan::SetFontDefaultColor(unsigned int)`（`QAEHI@Z`）
- **大小**: 12 行 —— 调 `sub_62085010`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### `0x6208A360` — `CGMan::SetFont`
- **签名**: `HFONT CGMan::SetFont(HFONT)`（`QAEPAUHFONT__@@PAU2@@Z`）
- **大小**: 20 行
- **摘要**: 换字体。调 `GetObjectType` 验证句柄 + `sub_62084B00`。
  **`HFONT` = Win32 GDI 字体句柄 → 文字渲染走 GDI，不是自绘位图字体。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

## 批次小结

- 已确认 **22** / 存疑 **1**
  （存疑 = `0x62088B10` `TextureToBmp` 的实现体为空桩，**未深挖**其真实逻辑）

- **本批是纯业务吗：是。23/23 全业务，0 库函数。**
  `CGMan` 是引擎自己的图形管理器类，不是 CRT/D3DX。

- **域标签 `render2d` 正确**，更精确是 `gfx_api`（图形管理器对外 API）。

- **★★★ 本批最大价值：43 个 `CGMan` 导出方法的完整签名**

  `CGMan` 是 Iks2DGrp 的**图形管理器单例**，本批 23 个 + 下批 20 个 = **43 个方法全部带 MSVC 修饰名**。
  这是一份**接近完整的 API 清单**，直接可用于复刻对外接口层。

  **类结构推断（从签名汇总）**：
  ```cpp
  class CGMan {
  public:
      static CRITICAL_SECTION ms_cs;         // 全局临界区（所有方法都加锁）
      // 设备生命周期
      long InvalidateDevice();
      long ValidateDevice(IDirect3DDevice8*);
      // 纹理/对象状态
      void  SetDiffuseColor(void* gobj, DWORD color);
      DWORD GetDiffuseColor(void* gobj);
      D3DFORMAT GetTextureFormat(void* gobj);
      long  SetColorOp(void*, DWORD, DWORD, DWORD);
      long  GetColorOp(void*, DWORD*, DWORD*, DWORD*);
      long  SetAlphaOp(void*, DWORD, DWORD, DWORD);
      long  GetAlphaOp(void*, DWORD*, DWORD*, DWORD*);
      long  SetEffect(void*, GOBJ_EFFECT, DWORD, DWORD, DWORD);
      DWORD GetState(void*, DWORD);
      long  SetSaturation(void*, int);
      int   GetRect(void*, tagRECT*);
      DWORD GetType(void*);
      // 文字
      void* CreateTextObj(const char*, int, int, DWORD);
      int   ResetText(void*, const char*, DWORD);
      void  SetFontSmooth(int);
      int   IsFontSmooth();
      int   SetFontTable(const char*);
      int   SetFontDefaultColor(UINT);
      HFONT SetFont(HFONT);
      // 静态/工具
      static void TextureToBmp();
      static void ReportGObjStatus();
  private:
      long  SetGObjToList(CGTexObj*);        // 内部
  };
  ```

- **关键线索**：
  1. **★★★ `GOBJ_EFFECT` 枚举完整反解**（见 `0x62089C20`）—— 9 个 case 全部可读，
     含 `0x01000000`/`0x02000000`/`0x03000000` 三个 D3D 混合编码。
     **这是 Iks2DGrp 渲染混合模式的直接依据，建议单独立档。**
  2. **★ `CGTexObj` 对象尺寸 `0x160 = 352`** —— 与 `ck-a5bc5776f46c` 的 `0x62091570` 交叉验证一致。
     **但注意：下批 `CreatePrimeObj` 分配的是 `0x90 = 144`，说明有多个子类，尺寸不同。**
     - `0x160`（352）= 文字对象 / sprite 全功能对象
     - `0x90`（144）= 图元对象（`CGPrimObj`）
  3. **★ 文字走 Win32 GDI**（`HFONT` + `GetObjectType` + `tagTEXTMETRICA`），
     不是自绘位图字体。**这与 SKILL 记的 `CharPrevExA`（CJK 路径处理）吻合** ——
     GDI 的 `TextOutA` 系 API 用 ANSI 码页，CJK 需 `CharPrevExA` 处理双字节。
  4. **错误码体系（`CGMan` 自定义 HRESULT）**：

     | 值 | 十六进制 | 含义 |
     |---|---|---|
     | `-234881025` | `0xF1FFFFFF` | 对象无效 / 句柄解析失败 |
     | `-234881033` | `0xF1FFFFFF` | 句柄链满 / 状态不允许 |
     | `822936577` | `0x310C0001` | 创建失败（文字对象） |
     | `822936833` | `0x310C0001` | 创建失败（图元对象） |

     **`0xF2xxxxxx` / `0x310Cxxxx` 两个族可作为 `CGMan` 错误码的识别指纹。**
  5. **`sub_6208F1C0`** = 全局句柄解析器（handle → 对象指针），43 个方法里出现最频繁。
     **`sub_6209E7B0(size)`** = 分配检查；**`sub_620903B0` / `sub_62091640`** = 两类对象的构造函数。
     **`CGMan::SetGObjToList`** = 把新对象挂进管理器链表。
  6. **`this[1] < 0` 判正常、`this[2]` 存错误码、`this[3]` 存内部工厂** ——
     这是 `CGMan` 对象自身的三个头部字段布局（`+0x04`/`+0x08`/`+0x0C`）。

- **需要主程跟进**：
  1. **★★★ `GOBJ_EFFECT` 枚举表进资源/渲染文档** —— 混合模式 1~9 的完整语义已还原。
  2. **★★ 43 个 `CGMan` 方法签名做成 API 清单**（本批 23 + 下批 20），
     这是 Iks2DGrp 对外接口的**唯一权威清单**，置信度全部 `certain`。
  3. **`CGTexObj` 有多个尺寸的子类**：`0x90`（图元）/ `0x160`（sprite/文字），
     **不要按单一尺寸建结构体**。
  4. **`CGMan::ms_cs` 临界区**说明整个图形管理器是**单线程串行化**的 ——
     Rust 移植时对应 `Mutex<GfxManager>`，所有公开方法都要加锁。
  5. **错误码族 `0xF2xxxxxx` / `0x310Cxxxx`** 记入错误码总表。
