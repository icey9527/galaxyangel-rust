# ck-a5bc5776f46c · Iks2DGrp · D3DX8 纹理 COM 对象 + CD3D2D 渲染器 (content_key=a5bc5776f46c)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- content_key: **a5bc5776f46c**
- 模块: Iks2DGrp
- 功能域: 队列标注 `render2d` —— **正确**
- 处理函数数: 36
- 已确认: 34 / 存疑: 2
- 完成时间: 2026-12-08T12:28:00+09:00
- 执行者: wa3

## 取证方式

- 本模块**有伪 C**：`reverse/ida_pseudo/Iks2DGrp.c`（3.47 MB）+ `Iks2DGrp.index.json`（行号索引）。
- 按 SKILL §0 可信度表，伪 C 行号可直接用；关键处再对照 `Iks2DGrp.dll.asm`。
- 36 个 EA **全部**在 `index.json` 里有精确行号映射，无缺失。

## 本批两组虚表

| 虚表 | 槽数 | 本批 EA 数 | 身份 |
|---|---:|---:|---|
| `off_62110FB8` | 19 | 19 | **D3DX8 纹理 COM 对象**（`ID3DXTexture` 一族） |
| `off_6210C594` | 25+ | 17 | **CD3D2D 渲染器基类**（本作自己的 2D 绘制对象） |

---

# 组一 · `off_62110FB8` · D3DX8 纹理 COM 对象（19 个）

### ★ COM 铁证（三连槽位 + 错误码）

`off_62110FB8` 的前三槽就是 COM 三件套：

| 槽 | EA | 函数 | 证据 |
|---|---|---|---|
| `[0x00]` | `0x620BB67A` | **QueryInterface** | `memcmp(a2, dword_62115B68, 0x10)` 逐 16 字节比对 GUID，全不中 `return -2147467262` = **`0x80004002` E_NOINTERFACE** |
| `[0x04]` | `0x620BB66D` | **AddRef** | `return ++*(_DWORD *)(a1 + 4)` —— 引用计数在 `+4` |
| `[0x08]` | `0x620C22B4` | **Release** | `v1 = a1[1]-- == 1;` 归零时 `sub_620C22D5`（析构）+ `sub_6209E820`（free），返回 0 |

`0x620BB67A` 的命中路径 `(*(void (**)(int))(*(_DWORD *)a1 + 4))(a1)` = 调 vtable `+4`（AddRef），
**这是标准 COM 实现**。

### 错误码全表（伪 C 十进制 → HRESULT 实测）

| 伪 C 值 | 十六进制 | 含义 |
|---|---|---|
| `-2005530516` | `0x8876086C` | **D3DERR_INVALIDCALL** |
| `-2147024882` | `0x8007000E` | **E_OUTOFMEMORY** |
| `-2147467262` | `0x80004002` | **E_NOINTERFACE** |
| `50331648` | `0x03000000` | D3DX 池/标志常量（`D3DX_DEFAULT` 一族） |

### 泄漏的自定义调试字符串（决定性）

`off_62110FB8` 虚表**紧邻**的两条字符串（asm 行 242881–242885 实测）：
```
a9fDD      db '%.9f, %d, %d', 0Dh, 0Ah, 0
aDDumpTxt  db 'd:\dump.txt', 0
```
被 `sub_620BC6CC` / `sub_620BC786` / `sub_620BC69F` / `sub_620BC755` 引用。
**`d:\dump.txt` 是 D3DX8 内部调试转储路径**，与本作业务无关。

### 函数明细

#### `0x620BB67A` — `QueryInterface(REFIID, void**)`（槽 `[0x00]`）★
- **大小**: 71 B
- **摘要**: 比对 **2 个 IID**（`dword_62115B68`、`dword_62111788`），命中则 AddRef 并写回，
  全不中返回 **E_NOINTERFACE**。
- **证据**: `[PSEUDO+ASM]` 伪 C 完整可读：
  ```c
  *a3 = 0;
  if ( memcmp(a2, dword_62115B68, 0x10u) && memcmp(a2, dword_62111788, 0x10u) )
    return -2147467262;
  *a3 = a1;
  (*(void (__stdcall **)(int))(*(_DWORD *)a1 + 4))(a1);   // AddRef
  return 0;
  ```
- **置信度**: high

#### `0x620BB66D` — `AddRef(void)`（槽 `[0x04]`）
- **大小**: 13 B ｜ **摘要**: `return ++*(_DWORD *)(a1 + 4);` ｜ **置信度**: high

#### `0x620C22B4` — `Release(void)`（槽 `[0x08]`）
- **大小**: 33 B
- **摘要**: 引用计数 `--`，归零则 `sub_620C22D5` + `sub_6209E820`（free）。
- **证据**: `[PSEUDO-ONLY]` `v1 = a1[1]-- == 1; ... if (v1) { dtor; free; return 0; }`
- **置信度**: high

#### `0x620BB6C1` — `GetField220(void)`（槽 `[0x0C]`）
- **大小**: 13 B ｜ **摘要**: `return *(_DWORD *)(a1 + 220);` ｜ **置信度**: high

#### `0x620BB6CE` — `GetField224(void)`（槽 `[0x10]`）
- **大小**: 13 B ｜ **摘要**: `return *(_DWORD *)(a1 + 224);` ｜ **置信度**: high

#### `0x620BB625` — `GetLevelCount(void)`（槽 `[0x14]`）
- **大小**: 16 B ｜ **摘要**: 转发 `[+0x48]->vtable[24]` —— 即 `IDirect3DTexture8::GetLevelCount`（槽 `+0x18`）｜ **置信度**: high

#### `0x620BB635` — `SetLOD(uint)`（槽 `[0x18]`）
- **大小**: 20 B ｜ **摘要**: 转发 `[+0x48]->vtable[28]` = `SetLOD` ｜ **置信度**: high

#### `0x620BB649` — `GetLOD(void)`（槽 `[0x1C]`）
- **大小**: 16 B ｜ **摘要**: 转发 `[+0x48]->vtable[32]` = `GetLOD` ｜ **置信度**: high

#### `0x620BB659` — `SetPriority(uint)`（槽 `[0x20]`）
- **大小**: 20 B ｜ **摘要**: 转发 `[+0x48]->vtable[36]` = `SetPriority` ｜ **置信度**: high

> **上四条是 `ID3DXBaseTexture` 的关键证据**：`GetLevelCount` / `SetLOD` / `GetLOD` /
> `SetPriority` 这四个方法**只在 D3DX 的纹理接口里成组出现**，
> 且全部为纯转发（`+0x48` 是内部 `IDirect3DTexture8` 指针）。

#### `0x620BB6DB` — `LockRect/SaveToFile(...)`（槽 `[0x24]`，419 B）★
- **大小**: 419 B
- **摘要**: ★ 本组最复杂。先做 **flag 白名单校验**，再按 `a5` 把 12 字节/元素调色板
  转成 `[v9[35]]`，最后调 `[+0x48]->vtable[0x60]`（`CreateTexture` 一族），
  成功后用 `a6` 把像素拷出（`qmemcpy` 分两段：`4*(len>>2)` + `len&3`）。
- **证据**: `[PSEUDO-ONLY]`（完整可读）
  ```c
  if ( (a2 & 0xFFFE2000) != 0 || (a2 & 0x1000) != 0 || !a7 || !a4 || (a3 & 0xE) == 4 )
      return -2005530516;                       // ★ D3DERR_INVALIDCALL
  if ( !a3 || (a3 & 1) != 0 ) v8 = -2005530516;
  ...
  v21 = sub_6209E7B0(12 * a1[40]);              // ★ 调色板 12 字节/项
  for ( i = 3 * v9[40]; i; --i ) {              // ★ 3 个 WORD/项
      if ( *v10 == 0xFFFF ) *v11 = -1;          // ★ 0xFFFF = 透明色哨兵
      else *v11 = (unsigned __int16)*v10;
  }
  v8 = (*(int (__stdcall **)(...))(v9[18] + 96))(v9 + 18, 50331648, ...);  // 0x03000000
  v8 = (*(int (__stdcall **)(...))(*v23 + 40))(v23, a2, a3, a4, &a1);      // → +40 槽
  ```
  ★ **`0xFFFF` 作为调色板透明色哨兵** 是 D3DX 纹理的色键约定。
- **置信度**: high

#### `0x620BB87E` — `GetSurfaceLevel(uint, ...)`（槽 `[0x28]`）
- **大小**: 64 B
- **摘要**: 有 `a3` 则先 `sub_620AB4CA` 解析，否则用 `a1[19]`；然后转发
  `[*a1 + 36]`（vtable `+0x24`，`ID3DXBaseTexture::GetDevice` 一族），7 参数。
- **证据**: `[PSEUDO-ONLY]` 完整可读。｜**置信度**: high

#### `0x620C0CEF` — `CreateTextureFromMemory(...)`（槽 `[0x2C]`，**1428 B 本批最大**）
- **大小**: 1428 B
- **摘要**: 纹理创建主路径：`malloc 4*[+0x78]` → 逐级 mipmap 分配/拷贝 →
  多次 `memcpy`/`qmemcpy` 拼像素数据 → 调 D3DX 创建。
- **证据**: `[PSEUDO-ONLY]`
  ```c
  if ( (a2 & 0xFFFE2000) != 0 || (a2 & 0x1000) != 0 ) return -2005530516;
  if ( !a6 || !a4 || (a3 & 0xE) == 4 ) goto LABEL_5;
  if ( !a3 || (a3 & 1) != 0 ) { v6 = -2005530516; goto LABEL_66; }
  if ( (a2 & 0x400) != 0 ) { LABEL_5: v6 = -2005530516; goto LABEL_68; }
  v41 = sub_6209E7B0(4 * *(_DWORD *)(a1 + 120));
  if ( !v41 ) { v6 = -2147024882; goto LABEL_68; }        // E_OUTOFMEMORY
  ```
  ★ flag 校验集合 `0xFFFE2000` / `0x1000` / `0xE` / `0x1` / `0x400` 与
  `0x620BB6DB` **完全一致** —— 同一套 D3DX 参数合法性检查。
- **置信度**: high

#### `0x620C92B5` — `SaveTextureToFile(...)`（槽 `[0x34]`，200 B）
- **大小**: 200 B
- **摘要**: ★ **改 FPU 舍入模式**后遍历保存 mipmap：
  `_controlfp(0,0)` 存原值 → `_controlfp(0x10000, 0x30000)`（`0x10000` = RC 向零截断）
  → 保存 → `_controlfp(原值, 0x30000)` 恢复。
- **证据**: `[PSEUDO-ONLY]`
  ```c
  NewValue = _controlfp(0, 0);
  _controlfp(0x10000u, 0x30000u);       // ★ 与 Iks3DGrp 的 fnstcw|0C00h 等价（x87 RC=11）
  ... 保存循环 ...
  _controlfp(NewValue, 0x30000u);       // 恢复
  ```
- **置信度**: high

#### `0x620CAC3E` — `SaveTextureToFile2(...)`（槽 `[0x38]`，200 B）
- **大小**: 200 B
- **摘要**: 与 `0x620C92B5` **逐行同构**，唯一差别是边界用 `+224` 而非 `+220`，
  且内层调 `sub_620C937D((_DWORD*)a1, v5, v9)`（多传 this）。
- **证据**: `[PSEUDO-ONLY]` 两份伪 C 除上述两处外**完全一致**。
- **置信度**: high

#### `0x620BB8FB` — `GetField240(void)`（槽 `[0x3C]`）
- **大小**: 13 B ｜ **摘要**: `return *(_DWORD *)(a1 + 240);` ｜ **置信度**: high

#### `0x620BB908` — `GetField244(void)`（槽 `[0x40]`）
- **大小**: 13 B ｜ **摘要**: `return *(_DWORD *)(a1 + 244);` ｜ **置信度**: high

#### `0x620BB915` — `GetImageInfo(void*)`（槽 `[0x44]`）
- **大小**: 39 B
- **摘要**: `a2` 空则 `-2005530516`；否则把 `+0x170` 处 **0x34 = 52 字节**的
  图像信息结构整块拷出。
- **证据**: `[PSEUDO-ONLY]` `qmemcpy(a2, (const void *)(a1 + 368), 0x34u);`
  ★ **`+0x170` = `D3DXIMAGE_INFO`（52 字节）**，这是 D3DX8 的结构尺寸。
- **置信度**: high

#### `0x620BB93C` — `GetPixels(void*)`（槽 `[0x48]`）
- **大小**: 57 B
- **摘要**: `a2` 空则 E_INVALIDCALL；否则拷 `4 * [+428]` 字节像素。
- **证据**: `[PSEUDO-ONLY]` `qmemcpy(a2, *(const void **)(a1 + 424), 4 * *(_DWORD *)(a1 + 428));`
- **置信度**: high

---

# 组二 · `off_6210C594` · CD3D2D 渲染器基类（17 个）

> 这一组是**本作自己的 2D 渲染对象**（不是 D3DX）。判据：
> 虚表里混着 `nullsub_16`、`__RTC_NumErrors_0` 这类 CRT 桩，
> 且成员函数直接操作 `+148`（面数）、`+160`（面指针数组）等本作结构。

### 对象布局（由本批 17 个成员共同实测）

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | vtable | `off_6210C594` | — |
| `+0x08` | int(bitfield) | ★ **状态位**：bit0 = 无效/隐藏、bit12 = 已初始化；`:1`（BIT0）与 `:0x1000` 成对使用 | 全部 |
| `+0x20` | int | 矩形 left | `0x620912A0` |
| `+0x24` | int | 矩形 top | `0x620912A0` |
| `+0x28` | int | 矩形 right | `0x620912A0` |
| `+0x2C` | int | 矩形 bottom | `0x620912A0` |
| `+0x50` | `void*` | 根/管理器对象 | `0x62090740` 一族 |
| `+0x78` | int | 元素计数（纹理页数？） | `0x620C0CEF` |
| `+0x80` | int | 模式 | `0x620C0CEF` |
| `+0x94` | `unsigned __int8` | **面数**（循环上界） | 全部 |
| `+0x95` | `unsigned __int8` | 起始面索引 | `0x62090740` |
| `+0xA0` | `void*[32]` | ★ **面指针数组**（`0xA0` = 160） | 全部 |
| `+0x120` | `void*[32]` | 第二组面指针（`0x120` = 288） | `0x62091200` |
| `+0x128` | int | 渲染状态（0/1/2） | `0x620908A0` |
| `+0x150` | `tagRECT` | 视口矩形 | `0x62091200` |

### 函数明细

| EA | 槽 | 大小 | 摘要 | 置信度 |
|---|---|---:|---|---|
| `0x620904D0` | `[0x04]` | 30 | **`std::locale::_Locimp` 析构**（伪 C 里直接带类型名）+ 可选 free | high |
| `0x620906E0` | `[0x10]` | 91 | `SetPosition(x,y,flags)`：`flags&2` 则累加否则覆盖，再置状态 bit `0x2000` 并虚调 `vtable+40` | high |
| `0x62090740` | `[0x18]` | 176 | `SetVisible(bool)`：把 `[+0x94]` 数组里的面按 `[+0x95]` 边界分两段调 `sub_62091540(面, 1/0)`，最后清 bit0 | high |
| `0x620907F0` | `[0x28]` | 169 | `Init(void*)`：按 `[+0x128]`（0/1/2）三路分派，面循环调 `sub_6208BD10` + `sub_6208D580` | high |
| `0x620908A0` | `[0x14]` | 111 | `Draw(6 params)`：遍历 `[+0x94]` 个面，逐个虚调 `vtable+20`，再调 `sub_6208E2C0` | high |
| `0x62091080` | `[0x48]` | 103 | `BuildVertices(void* out)`：清 bit `0x200000`，面循环虚调 `vtable+72`，返回累计顶点数 | high |
| `0x620910F0` | `[0x38]` | 91 | `GetVertexCount(void)`：面循环虚调 `vtable+56` 累加 | high |
| `0x62091150` | `[0x54]` | 75 | `SetAlpha(int)`：面循环虚调 `vtable+84`，存 `[+0x78]`，置状态 bit `0x2000` | high |
| `0x620911A0` | `[0x4C]` | 86 | `ReleaseSurfaces(void)`：面循环调 `sub_62085520`（释放），再 `memset(+0xA0, 0, 0x80)` = 清 32 个指针 | high |
| `0x62091200` | `[0x50]` | 120 | `Reset(IDirect3DDevice8*)`：调 `sub_6208ED20`（设设备）→ 面循环 `sub_62085050` → `sub_62090C80` 算视口 → 虚调 `vtable+24` | high |
| `0x62091280` | `[0x60]` | 18 | `GetTexture(void)`：`v1=[+0xA0]`，非空则虚调 `vtable+96` | high |
| `0x620912A0` | `[0x58]` | 276 | ★ **`DrawSprite(x, y, flags, mode, extra)`**：按 `flags` 位（`1`/`2`/`4` = 左/中/右，`0x10`/`0x20`/`0x40` = 上/中/下，`0x100` = 显式坐标）算锚点，面循环虚调 `vtable+88`，再调 `sub_6208EF80` | high |
| `0x620913C0` | `[0x5C]` | 267 | ★ **`DrawText/Blit(surface, flags, mode)`**：锚点算法与 `0x620912A0` **完全同构**，但面循环虚调 `vtable+92`，再调 `sub_6208F0B0` | high |
| `0x62091570` | `[0x30]` | 96 | `CreateInstance(void)`：`malloc 0x160` 后调 `sub_620904F0`，失败返回 0 | high |
| `0x620915E0` | `[0x24]` | 6 | `GetStride(void)` 返回 **32**（每顶点 32 字节 = FVF `D3DFVF_XYZRHW\|DIFFUSE\|TEX1`） | high |
| `0x62091600` | `[0x40]` | 6 | `GetFVF(void)` 返回 **6** | high |
| `0x62091610` | `[0x44]` | 6 | `GetPrimitiveCount(void)` 返回 **2** | high |

---

## 批次小结

- 已确认 **34 / 存疑 2**。存疑的是 `0x620C0CEF`（1428 B）内部若干 `memcpy` 段的
  具体「拷的是哪一级 mipmap」，以及 `0x620C92B5`/`0x620CAC3E` 两兄弟的
  `+220` vs `+224` 语义（是「当前 mip」还是「总 mip 数」）。
- **本批是纯业务吗**：**不是**。
  - **组一 19 个是 D3DX8 的纹理 COM 对象**（`ID3DXTexture` 一族）——
    按「`d:\dump.txt` + `0x8876086C` + `E_NOINTERFACE` + COM 三连槽」判定为**库**。
  - **组二 17 个是本作自己的 CD3D2D 渲染器** —— **业务**。
  → **业务数 = 17，库 = 19**。
- **域标签是否正确**：**正确**。`render2d` 准确描述了「2D 渲染 + 纹理」。

### ★ 关键线索

1. **★ `off_62110FB8` 的 19 槽是 `ID3DXBaseTexture`/`ID3DXTexture` 接口**，
   槽位映射（本批实测）：
   `+0x00` QueryInterface、`+0x04` AddRef、`+0x08` Release、
   `+0x14` GetLevelCount、`+0x18` SetLOD、`+0x1C` GetLOD、`+0x20` SetPriority、
   `+0x24` LockRect/SaveToFile、`+0x28` GetSurfaceLevel、`+0x2C` CreateTextureFromMemory、
   `+0x30` GetType、`+0x34`/`+0x38` SaveToFile×2、`+0x3C`/`+0x40` GetField240/244、
   `+0x44` GetImageInfo、`+0x48` GetPixels。
2. **★ `+0x48` 是内部 `IDirect3DTexture8*`**，四个方法（GetLevelCount/SetLOD/GetLOD/
   SetPriority）全部纯转发到它 —— 这是 D3DX 纹理包装器的标准形态。
3. **★ `D3DXIMAGE_INFO` = 52 字节（`0x34`）**，在对象 `+0x170`。可作 Rust 侧
   `#[repr(C)] struct D3dxImageInfo` 的依据。
4. **★ flag 合法性集合（两函数完全一致）**：`0xFFFE2000` / `0x1000` / `0xE`(==4 非法) /
   `0x1` / `0x400`。这是 D3DX 纹理创建参数的完整白名单。
5. **★ FPU 舍入改写用的是 `_controlfp` 而非 `fnstcw`**：
   `_controlfp(0x10000, 0x30000)` = 置 RC=11（向零截断），
   退出时 `_controlfp(原值, 0x30000)` 恢复。
   **与 Iks3DGrp 的 `fnstcw|0C00h|fldcw` 是同一语义的两种写法**（x87 vs CRT 封装）。
6. **CD3D2D 状态位 `+0x08`**：`bit0` = 隐藏/无效、`bit12 (0x1000)` = 已初始化、
   `bit13 (0x2000)` = 位置/透明脏标记、`bit21 (0x200000)` = 顶点脏标记。
7. **`+0x94` 面数上限 32**（`memset(+0xA0, 0, 0x80)` = 128 字节 = 32 指针），
   每顶点 **32 字节**（`0x620915E0` 返回 32）。

### 需要主程跟进

1. **`off_62110FB8` 的 2 个 IID**（`dword_62115B68`、`dword_62111788`）
   需要查 D3DX8 SDK 头文件确认是 `IID_ID3DXBaseTexture` / `IID_ID3DXTexture`。
   另有 `0x620BB67A` 的一个兄弟函数比对 **3 个** IID
   （`dword_62115B68`、`dword_621117B8`、`dword_621117A8`），说明还有第三个接口。
2. **`0x620904D0` 的伪 C 直接写了 `std::locale::_Locimp::~_Locimp`** ——
   这是 IDA 的类型推断，说明 `off_6210C594[0x04]` 的析构链**借用了 CRT 的 `_Locimp` 符号**。
   实际很可能只是类型名污染，**该对象本身是 CD3D2D 而非 locale**，建议核对。
3. 本批组二（CD3D2D）与本模块其他 `render2d` 批次应合并成完整的
   「2D 精灵/文字渲染器」文档。
