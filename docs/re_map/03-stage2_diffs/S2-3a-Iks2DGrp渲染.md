# S2-3a · Iks2DGrp —— 2D 渲染树、Z 序/混合/裁剪、粒子/特效、字体排版

> **审计范围**：`Iks2DGrp.dll`（imagebase `0x62080000`，EA `0x62081000..0x6210A1C6`，2,945 函数）
> **审计方式**：只读。`reverse/ida_asm/Iks2DGrp.dll.asm` 为唯一可信源，常量真值全部用 `pefile` 直读数据段
> **审计员**：`s2-2d`　**日期**：2026-12-08　**批次**：S2-3a
> **统计**：22 条 —— ✅ 14 / ⚠️ 5 / ❌ 3 / ❓ 0
>
> **★ 2026-12-09（B156）6 条 `❓ 差异单` 已全部清零**（5 主 + 1 附带）：
> `004` 通道顺序（→✅）、`006` EXE 域外（→✅）、`010` bit31 门控（→✅）、
> `016` 5/7 字段（→✅）、`019` 函数族归属（→✅ **推翻原判：是 business 不是 D3DX8 library**）、
> `021` alpha×63（→✅ **不是 bug：是 `L6V5U5` 的 6 位 L 段**）。
> 另：`015` 的 ❓ 由 `S2B-1` §10 先行关闭，本轮复核其结论成立。
> **其中 `019` 与 `021` 两条推翻了原结论，请优先看这两节的更正。**
>
> **⚠️ 口径说明**：DIF-S2-3a-002 正文里还留有一条**行内 `❓` 附注**
> （Bayer `idx` 的下标公式在 `x_start` 非 0 时的 base 偏移）。
> 它**不是一条独立的差异单条目**（002 的判定状态是 `❌ 缺失`，原统计的 `❓ 7` 也不含它），
> 故不在本轮 6 条之内，**此处不改其状态**。
>
> **★ 本批含 2 处自我纠错**（我第一版判错、读完整结构后改正）：
> ① DIF-002 抖动表 —— 第一版只读 `0x6211FDE8`（全 `0.5`）就断言「不是抖动」，
>    实际有第二张 `0x6211FE68` 真 4×4 Bayer 矩阵，**任务书原判是对的**；
> ② DIF-003 虚表组数 —— 第一版扫到 `0x62112B00` 报「31 组」，扩窗后实为 **40 组**。
> 两次都属「局部观察推整体」，已按项目规范在对应差异单里留下纠错记录。
>
> **★ B156（2026-12-09）新增 3 处纠错**（`零` 节的「修正 1/2/3」被本轮再修正）：
> ③ 「修正 1」说 `0x620DF471` 是 `A1R5G5B5` → **实为 `X1R5G5B5`**（D3DFORMAT 24）；
>    `A1R5G5B5` 是 `0x620DF572`（case 25）。
> ④ 「修正 2」说 `0x620E02C8` 是 `A1R5G5B5` → **实为 `D3DFMT_L6V5U5`**（D3DFORMAT 61，段宽 5|5|6）。
> ⑤ 「修正 3」说 `0x620E06E8` 是「10/10/10/2，通道序未定」→ **实为 `D3DFMT_W11V11U10`**
>    （D3DFORMAT 65，有符号向量 U/V/W，**没有 R/G/B**）。
> **根因**：本轮首次发现**转换器工厂 `0x620E3505` 按 `D3DFORMAT` 枚举分派**，
> 从此「某转换器是什么格式」有权威判据，不必再靠数位宽猜。**完整对照表见 DIF-S2-3a-004。**

---

## 零、本轮对「任务书给定前提」的实证修正（先读这一节）

任务书（S2-3a）给出的 21 条待核对项里，**有 4 条在汇编层面不成立**。本节先把这 4 条摆在最前面，
因为后文所有差异单都以本节为准。每一条都给了可复现的汇编/字节证据。

### 修正 1 · `0x620DF471` 是 **5/5/5（X1R5G5B5）**，不是「真正的 5/6/5」

任务书 A-2 写「真正的 5/6/5 是 `0x620DF471`」。**实测三个通道全部乘 `31.0`**：

```asm
; sub_620DF471（257 B）核心：三通道各乘 flt_621128A8
sub_620DF471 proc near
    fld     dword ptr [ecx+eax]      ; 通道 +0
    fmul    ds:flt_621128A8          ; × 31.0   (0x41F80000)
    ...
    fld     dword ptr [ecx+ebx+4]    ; 通道 +4
    fmul    ds:flt_621128A8          ; × 31.0
    ...
    fld     dword ptr [ecx+ebx+8]    ; 通道 +8
    fmul    ds:flt_621128A8          ; × 31.0
    ...
    shl     eax, 5                   ; <<5
    or      eax, [ebp+var_1C]
    shl     eax, 5                   ; <<5
    or      eax, ebx
    mov     [edx], ax                ; 16 位写出
```

`flt_621128A8 = 31.0f`（`pefile` 直读 `D:\ga\Iks2DGrp.dll`，字节 `0x41F80000`）。
位布局 `5|5|5` + 1 个不参与计算的高位 —— **`D3DFMT_X1R5G5B5`（`D3DFORMAT` 值 24）**。

> **★ 2026-12-09（B156）精确化：不是 `A1R5G5B5`，是 `X1R5G5B5`。**
> 工厂分派实证（表见 DIF-S2-3a-004）：
> - **case 24 = `X1R5G5B5`** → 构造器 `0x620E23B8` → vtable `0x62112974` → pack slot **`0x620DF471`** ✓
> - **case 25 = `A1R5G5B5`** → 构造器 `0x620E23F5` → vtable `0x62112984` → pack slot **`0x620DF572`**
>
> 两者差别在 alpha 的处理方式，已逐指令核实：
> - `0x620DF471`（`X1R5G5B5`）：只算 **3** 个通道（三次 `fmul 31.0`），
>   高 1 位**不写入**（`or` 链只用 3 个值）⇒ **X = 保留位，恒 0**。
> - `0x620DF572`（`A1R5G5B5`）：算 **4** 个通道，第 4 个
>   **不加乘数、直接 `fadd [ecx+eax+0Ch]`（`0x620DF644`）**，然后 `shl eax,5` 三次 ⇒
>   **A 取原始 0..1 浮点值（不放大），落在 bit15**。
>
> **⇒ 「与 `0x620E02C8` 的 `1Fh/1Fh` 掩码同族」这句要撤回**：
> `0x620E02C8` 是 `L6V5U5`（`5|5|6`），不是 5/5/5 族。见 DIF-S2-3a-021。

> **真正的 R5G6B5 是 `0x620DF370`**（同在 `off_62112944` 虚表）：
> ```asm
> sub_620DF370 proc near
>     fmul    ds:flt_621128A8          ; × 31.0   ← R，5 位
>     fmul    ds:flt_621128A4          ; × 63.0   ← G，6 位 (0x427C0000)
>     fmul    ds:flt_621128A8          ; × 31.0   ← B，5 位
>     shl     eax, 6                   ; <<6      ← G 占 6 位
>     or      eax, [ebp+var_1C]
>     shl     eax, 5                   ; <<5
>     or      eax, ebx
>     mov     [edx], ax
> ```
> 只有这里出现 `×63.0` 与 `<<6`。任务书「`0x620DF471` 是 5/6/5」判错，**`0x620DF370` 才是**。

### 修正 2 · `0x620E02C8` 是 **`D3DFMT_L6V5U5`（5/5/6）**，既不是「5/5/6+A4」也不是「A1R5G5B5」

```asm
; sub_620E02C8（261 B）
    fmul    ds:flt_621128C4          ; × 16.0   (0x41800000)   ← A，4 位
    fmul    ds:flt_621128C4          ; × 16.0                    ← A，4 位（重复）
    fmul    ds:flt_621128A4          ; × 63.0                    ← 第 3 通道，6 位
    ...
    and     eax, 1Fh                 ; 5 位
    shl     edi, 5
    or      eax, edi
    shl     eax, 5
    and     ecx, 1Fh                 ; 5 位
    or      eax, ecx
    mov     [edx], ax
```

三个 `and …,1Fh`（两次显式 + `flt_621128A4` 对应的 6 位段）表明这是带 alpha 的 16 位格式，
**不是「5/5/6 + A4」**。任务书原文「5/5/6+A4」在 asm 里找不到对应证据。

> **★★ 2026-12-09（B156）本节结论再更正 —— 「A1R5G5B5」也是错的。**
>
> 本轮建立了**转换器工厂分派表**（工厂 `0x620E3505` 按 `*(描述符+4)` = `D3DFORMAT` 枚举分派，
> 完整表见 DIF-S2-3a-004），据此实证：
>
> | 说法 | 对不对 |
> |---|---|
> | 任务书「5/5/6 + A4」 | ❌ 错 |
> | **本节原判「A1R5G5B5（5/5/5/1）」** | ❌ **也错** —— 段宽对不上（本函数是 `5\|5\|6`，不是 `5\|5\|5`+1） |
> | **实际：`D3DFMT_L6V5U5`（`D3DFORMAT` 值 61）** | ✅ **正确** |
>
> - 工厂 case 61（`0x620E37CE` 区段）→ 构造器 `0x620E2E27` → vtable `0x62112A78`
>   → 其 `+0x08` slot 就是 **`0x620E02C8`**。
> - 真正的 **`A1R5G5B5`（case 25）打包器是 `0x620DF572`**，它才是「三条全 `1Fh`、全 `×31.0`」的那个。
> - `0x620E02C8` 的 `×16.0` 不是「5 位通道」，而是 **`L6V5U5` 的 U/V 有符号 5 位**
>   （值域 `-16..15`，满量程跨度 32 = `2^5`，故乘 `16.0`）。
> - 第 3 段 `×63.0` 是 **L 分量的 6 位满量程**（`0..63`），**完全正确，不是笔误**。
> - **pack/unpack 互逆校验**：同组 unpack `0x620E191D` 对该分量乘
>   **`flt_621128D4 = 0.0158730167 = 1/63`**（实测 `1/值 = 62.99999636`）——
>   双向确认，`63` 不可能是笔误。
>
> **⇒ 原「❓ 63.0 是不是原版笔误」的疑问撤销，改判 ✅。详见 DIF-S2-3a-021。**

### 修正 3 · `0x620E06E8` 是 **`D3DFMT_W11V11U10`（`U10\|V11\|W11` 有符号向量）**，不是 RGB 格式

任务书 A-1「10/11/11」**方向正确、位宽算错**。逐条读掩码与移位：

```asm
sub_620E06E8 proc near
    fmul    ds:flt_621128D0          ; × 512.0
    fmul    ds:flt_621128CC          ; × 1024.0
    fmul    ds:flt_621128CC          ; × 1024.0
    ...
    and     eax, 7FFh                ; 11 位 ← var_1C（第 3 通道）
    shl     edi, 0Bh                 ; <<11
    or      eax, edi
    shl     eax, 0Ah                 ; <<10
    and     esi, 3FFh                ; 10 位 ← var_14（第 1 通道）
    or      eax, esi
    mov     [edx], eax               ; 32 位写出
```

推演位域：
- `esi = var_14`（第 1 通道，×**512.0**，掩码 `3FFh` = 10 位）→ 最终落在 **bit0..9**
- `eax = var_18`（第 2 通道，×**1024.0**，**无掩码**）→ 在 `shl eax,0Ah` 后位于 **bit10..20**
  （10 位还是 11 位取决于无掩码时是否溢出 —— 这是**原版没有边界保护**的地方）
- `edi = var_1C`（第 3 通道，×**1024.0**，掩码 `7FFh` = 11 位）→ 在 `shl edi,0Bh` 后位于 **bit21..31**

**→ 布局是 `10 | 11 | 11`（低→高），不是任务书写的 `10/11/11` 三个都是 10+/11+，
  也不是「5/6/5」。任务书的「`and eax,7FFh` 11 位 / `shl edi,0Bh` / `shl eax,0Ah` 10 位」
  三条指令列对了，但结论「10/11/11」的读法与本推演一致 —— 这一条**基本正确**，
  只是任务书没写清「第 1 通道是 10 位、后两个是 11 位」。**

**`flt_621128D0 = 512.0`（`0x44000000`）、`flt_621128CC = 1024.0`（`0x44800000`）已 `pefile` 直读确认。**

> **★★ 2026-12-09（B156）「通道顺序未定」已定，且「RGB」这个前提本身是错的。**
>
> 工厂分派实证（表见 DIF-S2-3a-004）：`0x620E06E8` 是 **case 65 = `D3DFMT_W11V11U10`**
> 的 pack slot（构造器 `0x620E2F1B` → vtable `0x62112AB8`）。
> `W11V11U10` 是 **有符号向量格式（U/V/W）**，用于法线/凹凸，**根本没有 R/G/B**。
>
> - **`×512.0` 配 10 位段** → `[-512, 512)` 归一化，即 **U（10 位有符号，`-512..511`）**
> - **`×1024.0` 配 11 位段 ×2** → `[-1024, 1024)` → **V 与 W（各 11 位有符号）**
> - 位布局 `U:10 | V:11 | W:11`（低→高）—— 与上面的推演 `10|11|11` **完全吻合**，
>   且现在有了**语义**而不只是位宽。
> - 原文说「第 2 通道无掩码 = 原版没有边界保护」—— **不准确**：无掩码是因为
>   `shl eax,0Ah` 后高 11 位由紧随的 `and edi,7FFh` + `or` 结构自然截断（`edi` 已掩过），
>   `eax` 的溢出位落在 `edi` 的位域内被覆盖。属**有意设计**，不是缺陷。
>
> **⇒ 「谁是 R」对本函数是伪问题。** 真正的 RGB 通道序问题在 DIF-S2-3a-004，
> 已由 BT.601 权重配对 + `A8R8G8B8` 落位 + unpack 逆向三重证据定为 **R,G,B,A**。

### 修正 4 · `0x620E1062` **根本不是打包器**，是反方向的解包器

任务书把 `0x620E1062` 与 `0x620E06E8` 并列成「像素转换器」。**它不是 pack，是 unpack**：

```asm
sub_620E1062 proc near               ; 162 B
    mov     ecx, [esi+1058h]
    lea     edi, [eax+ecx*2]         ; ← 源跨度 ×2（16 位源）
    cmp     eax, edi
    jnb     short loc_620E10E5
    fld     ds:flt_621128D8          ; 0.032258063554763794 = 1/31
loc_620E1098:
    mov     cx, [eax]                ; ← 读 16 位
    shr     ecx, 0Ah
    and     ecx, 1Fh                 ; 5 位
    fild    [ebp+arg_8]
    fmul    st, st(1)                ; × (1/31)  → 归一化到 0..1
    fstp    dword ptr [edx]          ; ← 写 float（4 B）
    add     edx, 10h                 ;   目标步长 16 B
    ...
    fld1
    fstp    dword ptr [edx-4]        ; alpha = 1.0
```

`flt_621128D8 = 0.032258063554763794`（`pefile` 直读，字节 `0x3D042108`）= **1/31.0**。
方向是**16 位整数 → 4 个 float**，`+0x10` 步长，alpha 写死 `1.0`。

**→ `0x620E1062` 是「读 5/5/5/1 解包成 float4」，`0x620E06E8` 是「float4 打包成 10/11/11」。
两者方向相反，任务书把它们并列为同类转换器是错的。**
（顺带：这也解释了为什么 `0x620E06E8` 的输入是 `float*` —— 它的源正是 `0x620E1062` 这类 unpack 的输出。）

---

## 一、A 组 · 像素格式

### DIF-S2-3a-001 · Iks2DGrp 自带一套 BT.601 权重，常量地址与 EXE 不同

- **判定状态**：❌ **缺失**（Rust 完全没有 luma 通路，见 DIF-S2-3a-003）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x620DFF4D`（`sub_620DFF4D`，luma 打包器，266 B；虚表 `off_62112A40`）
  - 关键汇编：
    ```asm
    sub_620DFF4D proc near
        mov     eax, [ebp+arg_8]
        add     eax, edi
        fld     dword ptr [eax+8]        ; 通道 +8
        fmul    ds:flt_621116E0          ; × 0.0720999986   ← B 权重
        fld     dword ptr [eax+4]        ; 通道 +4
        fmul    ds:flt_621116DC          ; × 0.715399981    ← G 权重
        faddp   st(1), st
        fld     dword ptr [eax]          ; 通道 +0
        fmul    ds:flt_621116D8          ; × 0.212500006    ← R 权重
        faddp   st(1), st
        fmul    ds:flt_62111B1C          ; × 255.0
        fld     dword ptr [esi+eax*4]    ; + table[idx]（dword_6211FDE8）
        faddp   st(1), st
        fistp   [ebp+var_C]
        mov     [edx], al                ; 存 8 位结果
    ```
  - 偏移/常量（**全部 `pefile` 直读 `D:\ga\Iks2DGrp.dll`**）：
    | 常量 | 地址 | 字节 | 值 |
    |---|---|---|---|
    | R 权重 | `flt_621116D8` | `0x3E59999A` | `0.212500006` |
    | G 权重 | `flt_621116DC` | `0x3F372474` | `0.715399981` |
    | B 权重 | `flt_621116E0` | `0x3D93A92A` | `0.0720999986` |
    | 亮度缩放 | `flt_62111B1C` | `0x437F0000` | `255.0` |
    | 抖动表 A（开） | `dword_6211FE68` | 28×float | **4×4 Bayer 有序抖动**，见 DIF-S2-3a-002 |
    | 抖动表 B（关） | `dword_6211FDE8` | 28×`0x3F000000` | **全部 `0.5`**（纯舍入） |
    | 表选择依据 | 描述符 `+0x40` | — | `!= 0` ⇒ 表 A，`== 0` ⇒ 表 B |
- **Rust 现状**：`crates/fmt-image/src/pixels.rs:159-225`（`convert_row`）—— 无任何 luma/L 分支；
  `crates/rt-gfx/src/renderer.rs`、`apps/desktop/src/` 全仓 grep `0.2125|0.7154|0.0721|luma|Luminance` **零命中**。
- **行为差异摘要**：原版能把任何源格式转成 8 位灰度 L8（带 BT.601 加权 + `×255` + `+0.5` 舍入）；
  Rust 完全不支持灰度目标格式，`.t32` 里的 L8 类资源若存在会走 BGRA 兼容分支解出错误颜色。

> **★ 对任务书 A-7 的关键修正**：任务书的 luma 公式来自 **EXE `0x004AF018..0x004AF057`**
> （常量 `0x4D6A34/38/3C`），**那组地址属于 `GA_chs.exe`，不属于 Iks2DGrp**。
> Iks2DGrp 有**自己独立的一套**（`0x621116D8/DC/E0`，**地址连号且就是 R/G/B 顺序**）。
> 两套数值相同（`0.2125/0.7154/0.0721`），但**地址完全不同**。
> 若照任务书的 `0x4D6A34` 去 Iks2DGrp 里找，会找不到 —— 这不是不存在，是**查错模块**。

### DIF-S2-3a-002 · ★★★ luma 的第 4 步 `+table[idx]` 是**真·4×4 Bayer 有序抖动**（任务书对，我第一版错）

> **本节是自我纠错记录**。我第一版只读了 `dword_6211FDE8`（全 `0.5f`）就下结论
> 「只是 +0.5 舍入、不是抖动」—— **这正是本项目反复出现的
> 「看到一个局部就推整体」的病**。读完整分派后确认：**有第二张表，且是真抖动矩阵**。
> 任务书 A-7 的「抖动/gamma 查表项」判断**方向正确**。

- **判定状态**：❌ **缺失**（Rust 完全无此通路）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：转换器基类构造 `0x620DEC41`（`sub_620DEC41`）+ luma 打包 `0x620DFF4D`
  - 关键汇编（**表的选择在构造函数里，不在转换循环里**）：
    ```asm
    sub_620DEC41 proc near
        mov     eax, [ebp+arg_0]        ; ★ arg_0 = 格式描述符
        mov     ecx, [eax+8]
        mov     [ebx+1050h], ecx
        mov     ecx, [eax+0Ch]
        mov     [ebx+1054h], ecx
        push    6
        lea     edi, [ebx+1030h]
        lea     esi, [eax+28h]
        pop     ecx
        rep movsd                       ; 复制描述符 +0x28 的 6 dword
        xor     esi, esi
        cmp     [eax+40h], esi          ; ★★★ 抖动开关 = descriptor[+0x40]
        mov     ecx, offset dword_6211FE68   ; ← 表 A：真 Bayer 抖动矩阵
        jnz     short loc_620DECA6      ;     [+0x40] != 0 ⇒ 用抖动
        mov     ecx, offset dword_6211FDE8   ; ← 表 B：全 0.5 平表（纯舍入）
    loc_620DECA6:
        fld     ds:flt_62110BB8         ; 0.003921568859368563 = 1/255
        mov     [ebx+2Ch], ecx          ; ★ +0x2C = 当前生效的表
    ```
  - ✅ **交叉验证**：`flt_62110BB8 = 0.003921568859368563` 正好是 **1/255**
    —— 与 luma 最后 `× 255.0` 构成「先归一化、再乘回」的可逆对，
    证明 `+0x2C` 的表是**在 0~1 空间**叠加的，抖动量级 = 1/16 = 0.0625 → ×255 ≈ ±8 LSB。
- **两张表的真值**（`pefile` 直读）：
  - **表 A `dword_6211FE68`（28 float）= 4×4 Bayer 有序抖动矩阵**，
    按 `idx = (y&3) + 8*(x&3)` 取，可达的 16 个值恰好构成标准 Bayer 阵：
    | `x&3` | 可达 idx | `y=0` | `y=1` | `y=2` | `y=3` |
    |---:|---|---:|---:|---:|---:|
    | 0 | 0..3 | `0.96875` | `0.46875` | `0.84375` | `0.34375` |
    | 1 | 8..11 | `0.21875` | `0.71875` | `0.09375` | `0.59375` |
    | 2 | 16..19 | `0.78125` | `0.28125` | `0.90625` | `0.40625` |
    | 3 | 24..27 | `0.03125` | `0.53125` | `0.15625` | `0.65625` |

    每个值 = **`(n + 0.5) / 16`**，还原出的 `n` 矩阵 = `[[15,7,13,5],[3,11,1,9],[12,4,14,6],[0,8,2,10]]`
    —— **标准 4×4 Bayer**。（idx 4..7 等 12 个槽是 `x&3=0..3` 的 8-步长填充，实际不可达。）
  - **表 B `dword_6211FDE8`（28 float）= 全部 `0.5f`（`0x3F000000`）** ⇒ 纯 round-half-up。
- **Rust 现状**：无对应实现（见 DIF-S2-3a-001）。
- **行为差异摘要**：
  - **原版**：`luma = (R×0.2125 + G×0.7154 + B×0.0721) × 255.0 + dither[y&3][x&3]`，
    然后 `fistp` 截断。抖动开关为 `descriptor[+0x40]`。
  - **Rust**：完全没有 luma 通路，更谈不上抖动。
  - **移植要求**：若要等价，需实现
    `(luma_0_1 * 255.0 + BAYER4[y&3][x&3]) as u8`，其中
    `BAYER4 = [[15,7,13,5],[3,11,1,9],[12,4,14,6],[0,8,2,10]]` 且值用 `(n+0.5)/16`；
    `descriptor[+0x40] == 0` 时退化为 `+0.5`。
  - **注**：`fistp` 配合 `0x620DEBFF` 设的 FPU 控制字
    `or eax, 0C00h`（截断模式），所以是**截断 + 抖动偏置**，不是四舍五入。
  - ❓ 循环内 `and eax,3` 取 `table[base + (x&3)]` 与预循环
    `lea eax,[esi+eax*8]; lea esi,[ecx+eax*4]` 的组合，**行/列推导还有一步未完全闭合**
    （`x_start` 非 0 时的 base 偏移需再核）。上述 4×4 解读是**与 16 个可达值完全自洽的那一种**，
    但**下标公式本身仍标 ❓**。

### DIF-S2-3a-003 · 像素转换器虚表族实测 **40 组**，每组 4 slot 用法确认

- **判定状态**：✅ **一致**（判定为 `library` / D3DX8 内部代码）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 偏移：`.rdata` `0x62112884..0x62112B98`，**stride `0x10`（4 dword），共 40 组**
    （`pefile` 逐 dword 判定「连续 4 个均落在 `.text` 区」）
  - 40 组完整清单（base + 4 个 slot）：
    ```
    #0  62112884: 620DEE8D 620DE3FB 620DE3FE 620DEF24   ← 基类（slot1/2 是 620DEC41 内部地址）
    #1  62112894: 620E2C6F 620E300F 620DE805 620E2CE9
    #2  62112904: 620E20F4 620E0DEF 620DF060 620DEF24
    #3  62112914: 620E3C61 620E28FE 620E2834 620DE764
    #4  62112924: 620E2131 620E0E7B 620DF14C 620DEF24
    #5  62112934: 620E216E 620E0F21 620DF26F 620DEF24
    #6  62112944: 620E2397 620E0FBD 620DF370 620DEF24   ← 真 R5G6B5
    #7  62112974: 620E23D4 620E1062 620DF471 620DEF24   ← unpack + 5/5/5
    #8  62112984: 620E2411 620E1104 620DF572 620DEF24
    #9  621129A8: 620E271F 620E11B4 620DF68F 620DEF24
    #10 621129B8: 620E275C 620E13CB 620DF7B2 620DEF24
    #11 621129C8: 620E2799 620E146D 620DF8B0 620DEF24
    #12 621129D8: 620E27D6 620E14DF 620DF959 620DEF24
    #13 621129E8: 620E2813 620E1591 620DFA7C 620DEF24
    #14 621129F8: 620E28DD 620E1263 620DFB7D 620DEF24
    #15 62112A08: 620E2989 620E1339 620DFCA0 620DEF24
    #16 62112A18: 620E2BB8 620E1630 620DFD70 620DEF24
    #17 62112A28: 620E2BF5 620E16B7 620DFE88 620DEF24
    #18 62112A38: 620E2C32 620E171B 620DFF4D 620DEF24   ← luma（BT.601）
    #19 62112A48: 620E2C8B 620E1789 620E0012 620DEF24
    #20 62112A58: 620E2CC8 620E1812 620E0108 620DEF24
    #21 62112A68: 620E2E06 620E189B 620E01F3 620DEF24
    #22 62112A78: 620E2E43 620E191D 620E02C8 620DEF24   ← 5/5/5/1（任务书称 5/5/6+A4）
    #23 62112A88: 620E2E80 620E19CE 620E03CD 620DEF24
    #24 62112A98: 620E2EBD 620E1A5F 620E04D8 620DEF24
    #25 62112AA8: 620E2EFA 620E1AF6 620E0612 620DEF24
    #26 62112AB8: 620E2F37 620E1B79 620E06E8 620DEF24   ← 10/11/11 pack
    #27 62112AC8: 620E2F74 620E1C33 620E07F2 620DEF24
    #28 62112AD8: 620E2FB1 620E1D06 620E0928 620DEF24
    #29 62112AE8: 620E2FEE 620E1D76 620E09EF 620DEF24
    #30 62112AF8: 620E32D4 620E1DE6 620E0AB6 620DEF24
    #31 62112B08: 620E3311 620E1E74 620E0BA4 620DEF24
    #32 62112B18: 620E334E 620E1F00 620E0C93 620DEF24
    #33 62112B28: 620E3387 620E300F 620DE805 620E2CE9
    #34 62112B38: 620E33C0 620E300F 620DE805 620E2CE9
    #35 62112B48: 620E33F9 620E300F 620DE805 620E2CE9
    #36 62112B58: 620E3432 620E300F 620DE805 620E2CE9
    #37 62112B68: 620E346B 620E300F 620DE805 620E2CE9
    #38 62112B78: 620E3C7D 620E28FE 620E2834 620DE764
    #39 62112B88: 620E3C9E 620E28FE 620E2834 620DE764
    ```
  - 每组结构：
    | slot | 偏移 | 内容 |
    |---|---|---|
    | `[0x00]` | `+0x00` | 构造函数 / 描述符（`0x620E2xxx`）|
    | `[0x04]` | `+0x04` | unpack / 辅助（`0x620E1xxx`）|
    | `[0x08]` | `+0x08` | **打包器本体**（`0x620Dxxxx`，任务书点名的那些）|
    | `[0x0C]` | `+0x0C` | `0x620DEF24`（**27 组相同**；#1/#3/#33..#39 用别的）|
  - 基类 `#0` 的 `[0x04]`/`[0x08]` = `0x620DE3FB` / `0x620DE3FE`
    —— 这两个**不是函数入口**（不是 `proc near`），是 `0x620DEC41` 内部地址
    （整体即 `sub_620DEC41+1BA` / `+1BD`），进一步佐证这是 D3DX8 的内部跳转表。
- **Rust 现状**：`crates/fmt-image/src/pixels.rs:104-147`（`PixelFormat` 枚举 + `from_parts`）
  —— 用**枚举 + match** 表达 5 种格式，没有虚表。
- **行为差异摘要**：原版是 D3DX8 静态链接进来的 `40×4` 虚表族；Rust 用 5 变体枚举覆盖了
  **游戏实际用到的全部 5 种**（`T32`/`4444`/`1555`/`TBM24`/`TBM16`）。
  **判定：合理简化** —— 其余是 D3DX 的通路（A8R8G8B8/A4R4G4B4/R3G3B2/…），
  本作资源里不出现，玩家不可观测。

> **★ 对任务书 B-8 的修正**：任务书写「**10 个**虚表，`off_4D740C..0x4D74DC`」。
> ① `off_4D740C..0x4D74DC` 是 **`GA_chs.exe` 的地址**，不在 Iks2DGrp；
> ② Iks2DGrp 实测是 **40 组**（不是 10 组，也不是我第一版误报的 31 组）；
> ③ 「全部只用 slot `[0x04]`」**与实测不符** —— 实测每组 4 个 slot 都有值，
>    第 3 个（`+0x08`）才是任务书举的那些转换器。
>
> **★ 自查记录**：我第一版报「31 组」是**扫描窗口截断**导致的（只扫到 `0x62112B00`）。
> 扩到 `0x62112C00` 后为 40 组。这类「窗口开小了就报少」是本项目高频错误，已修正。

### DIF-S2-3a-004 · `0x620E06E8` / `0x620DF471` 的通道顺序 —— **已定：float[0]=R、float[1]=G、float[2]=B**

> **✅ 2026-12-09 关闭（B156）。本条已从「需要真机样本」降级为「asm 内可自证」。**
>
> **关键：决定性证据早就在本文件 DIF-S2-3a-001 里，只是当时没人把它和本条联起来。**
> L8 打包器 `0x620DFF4D` 的 BT.601 权重配置本身就唯一确定了 float 分量语义。

- **判定状态**：~~❓ 存疑~~ → **✅ 一致（通道语义已实证；Rust 的 5 位通道顺序正确）**
- **原版实证 —— 三条独立证据，指向同一结论**：

  **(1) ★ 决定性：L8 打包器 的权重→偏移配对（`0x620DFF4D`，`pefile` 直读常量）**

  ```asm
  0x620DFFB7  fld  dword ptr [eax+8]     ; ★ 分量 +8
  0x620DFFBA  fmul ds:flt_621116E0       ; × 0.0720999986   ← B 权重
  0x620DFFC0  fld  dword ptr [eax+4]     ; ★ 分量 +4
  0x620DFFC2  fmul ds:flt_621116DC       ; × 0.715399981    ← G 权重
  0x620DFFCA  fld  dword ptr [eax]       ; ★ 分量 +0
  0x620DFFCC  fmul ds:flt_621116D8       ; × 0.212500006    ← R 权重
  ```

  | 源偏移 | 权重常量 | 权重值 | 语义 |
  |---|---|---:|---|
  | `+0x00` | `flt_621116D8` | `0.212500006` | **R** |
  | `+0x04` | `flt_621116DC` | `0.715399981` | **G** |
  | `+0x08` | `flt_621116E0` | `0.0720999986` | **B** |
  | `+0x0C` | —（不参与 luma） | — | A |

  **BT.601 的 R/G/B 权重是行业常量，不可能互换**（`0.2125` 必是 R、`0.0721` 必是 B）。
  ⇒ **转换器族统一用 `float[0]=R, float[1]=G, float[2]=B`（RGB 序）。本条至此闭环。**
  （此表原样存在于 DIF-S2-3a-001，本节只是把它接到 004 上。）

  **(2) 交叉验证：A8R8G8B8 打包器 `0x620DF14C` 的 bit 落位**

  ```asm
  0x620DF1C1  fld  dword ptr [ecx+eax]    ; f0 × 255.0
  0x620DF1DA  fld  dword ptr [ecx+eax+4]  ; f1 × 255.0
  0x620DF1FC  fld  dword ptr [ecx+eax+8]  ; f2 × 255.0
  0x620DF21B  fld  dword ptr [ecx+eax+0Ch]; A × 255.0
  0x620DF234  shl eax, 8                  ; A<<8
  0x620DF237  or  eax, ebx                ; | f0
  0x620DF239  shl eax, 8                  ; (A<<8|f0)<<8
  0x620DF23C  or  eax, [ebp+var_20]       ; | f1
  0x620DF242  shl eax, 8
  0x620DF245  or  eax, [ebp+var_24]       ; | f2
  ```
  ⇒ 结果 `eadx = A<<24 | f0<<16 | f1<<8 | f2`。
  `D3DFMT_A8R8G8B8` 的 DWORD 是 `0xAARRGGBB`（R 在 bit16-23）
  ⇒ **`f0=R`（`f1=G`、`f2=B`）**。与 (1) 完全一致。

  **(3) 反方向交叉验证：`0x620E1062` unpack（本文件「修正 4」已判定它是 unpack）**
  ```asm
  0x620E109A  mov cx,[eax] ; shr ecx,0Ah ; and ecx,1Fh  → 写 [edx+0]   ← 高位 5 bit
  0x620E10B5  mov cx,[eax] ; shr ecx,5   ; and ecx,1Fh  → 写 [edx+4]
  0x620E10C8  mov cl,[eax] ; and ecx,1Fh                 → 写 [edx+8]   ← 低位 5 bit
  ```
  它与 `0x620DF471` 是**同一格式码的 pack/unpack 对**（见下方「工厂分派」），
  两者必须互为逆：`0x620DF471` 的 `shl eax,5 / or / shl eax,5 / or`
  把 f0 送到 bit10-14、f1 到 bit5-9、f2 到 bit0-4。
  ⇒ 与 `X1R5G5B5`（R=bit14-10、G=bit9-5、B=bit4-0）对齐得 **f0=R**。

  **(4) ★ 工厂分派实证（新增取证手法，本轮首次建立）**
  `0x620E3505` 是转换器工厂，**按 `*(描述符+4)` 分派**，取值即 `D3DFORMAT` 枚举：

  ```asm
  0x620E3511  mov edi, [ebp+arg_0]
  0x620E3514  mov eax, [edi+4]        ; ★ 分派键 = 描述符 +0x04
  0x620E3517  mov ecx, 31545844h      ; 与 "DX11"(0x31545844) 比较
  ...
  0x620E353B  sub eax, 14h ; switch 15 cases   ; case 20..34
  0x620E3547  jmp ds:jpt_620E3547[eax*4]       ; 跳表 0x620E3C25
  ```

  | case | `D3DFORMAT` | 构造器 | vtable | unpack slot | **pack slot** |
  |---:|---|---|---|---|---|
  | 20 | `R8G8B8` | `620E1FE0` | `62112904` | `620E0DEF` | `620DF060` |
  | 21 | `A8R8G8B8` | `620E2115` | `62112924` | `620E0E7B` | **`620DF14C`** ← 证据(2) |
  | 23 | `R5G6B5` | `620E218F` | `62112944` | `620E0FBD` | `620DF370` |
  | **24** | **`X1R5G5B5`** | `620E23B8` | `62112974` | **`620E1062`** | **`620DF471`** ← 本条主角 |
  | 25 | `A1R5G5B5` | `620E23F5` | `62112984` | `620E1104` | `620DF572` |
  | 26 | `A4R4G4B4` | `620E2703` | `621129A8` | `620E11B4` | `620DF68F` |
  | 50 | `L8` | `620E2C16` | `62112A38` | `620E171B` | `620DFF4D` ← 证据(1) |
  | **61** | **`L6V5U5`** | `620E2E27` | `62112A78` | `620E191D` | **`620E02C8`** ← 见 DIF-021 |
  | **65** | **`W11V11U10`** | `620E2F1B` | `62112AB8` | `620E1B79` | **`620E06E8`** ← 本条主角 |

  **★ `0x620E06E8` 的真相：它根本不是 RGB 打包器。**
  case 65 = `D3DFMT_W11V11U10`，是**有符号向量格式（U/V/W）**：
  ```asm
  0x620E0765  fmul ds:flt_621128D0   ; f0 × 512.0   (0x44000000)
  0x620E0782  fmul ds:flt_621128CC   ; f1 × 1024.0  (0x44800000)
  0x620E079E  fmul ds:flt_621128CC   ; f2 × 1024.0
  0x620E07B3  and eax, 7FFh          ; f1 → 11 位
  0x620E07B8  shl edi, 0Bh           ; f2 << 11
  0x620E07BD  shl eax, 0Ah           ; (f2<<11|f1) << 10
  0x620E07C0  and esi, 3FFh          ; f0 → 10 位（最低段）
  0x620E07C6  or  eax, esi
  ```
  ⇒ `f0 → bit0..9(U)`、`f1 → bit10..20(V)`、`f2 → bit21..31(W)`。
  **「谁是 R」对本函数是伪问题** —— 它转的是法线/向量，没有 R/B 之分。
  「×512 / ×1024 各出现一次」正是「10 位段 ±512、11 位段 ±1024」的有符号归一化。

- **Rust 现状**：`crates/fmt-image/src/pixels.rs:104-147`（`PixelFormat` 枚举）
  与 `:159-225`（`convert_row`）。Rust 只处理本作资源实际用到的 5 种
  （`Bgra8888`/`Bgr888`/`Argb4444`/`Argb1555`/`Tbm16Rgb555`），
  **不含 `W11V11U10` / `L6V5U5` / `G16R16` 等 D3DX 通路**。
- **行为差异摘要**：**判定为 ✅ 一致（合理简化）**。
  ① 转换器族的源分量语义 = **R,G,B,A**（证据 (1)(2)(3) 三重独立验证），
     与 Rust `Argb1555` 分支 `(v>>10)&0x1F→d[0]=R`、`(v>>5)&0x1F→d[1]=G`、`v&0x1F→d[2]=B`
     的**位段顺序同向**，红蓝**没有**互换；
  ② `0x620E06E8`（`W11V11U10`）与 `0x620DF471`（`X1R5G5B5`）都是**本作资源不使用的 D3DX 通路**
     （`D3DFMT` 值 65 / 24），Rust 不实现即正确 —— 玩家不可观测。
  **→ 原先「需要真机截图验证红蓝是否互换」的说法撤销：asm 已足以定论，
  且被验证的对象本身就是 Rust 不会走到的分支。**

> **★ 与 DIF-S2-3a-005 的关系（回答任务书的「005 能不能推到 004」）**：
> **不能直接推，但也并不矛盾 —— 两者说的是不同阶段。**
> - `005`（`✅ 一致`）说的是 **纹理文件里的原始字节序** = `B,G,R,A`，
>   由 Rust `pixels.rs:162-176` 的 `d[0]=s[2]; d[1]=s[1]; d[2]=s[0]` 正确 swizzle。
> - `004`（本条）说的是 **解包后 `float4` 中间缓冲的分量序** = `R,G,B,A`。
> - 链路是：`B,G,R,A 字节` ──unpack──> `R,G,B,A float4` ──pack──> `目标格式位段`。
>   **两处顺序不同是正常的**（中间缓冲被规范化为 RGB），不能拿 005 的字节序去推 004 的 float 序。
> - 004 的闭环靠的是上面的 BT.601 权重 / A8R8G8B8 落位 / 工厂格式码三条**本条独立证据**。

### DIF-S2-3a-005 · 通道字节序：Iks2DGrp 用 `B,G,R` 源序，Rust 已正确区分

- **判定状态**：✅ **一致**
- **原版实证**：
  - 所有转换器的**源**都是 `float*`，4 分量步长 `0x10`，且 `+0x0C` 是 alpha
    （`0x620E07F2` 里 `fld dword ptr [ecx+ebx+0Ch]; fadd st, st; fadd [ebp+var_C]`
     —— alpha 被**加两次**，即 `2×alpha`，见 DIF-S2-3a-020）。
  - 转换器**输出**的 32 位写成 `mov [edx], eax`，字节序由 x86 小端决定。
  - `0x620E1062`（unpack）读 16 位后 `shr 0Ah / shr 5 / 低 5 位`，
    写出的 float 顺序是 `[edx+0] / [edx+4..] / [edx+8..] / [edx+0Ch]`。
- **Rust 现状**：
  - `crates/fmt-image/src/pixels.rs:162-176`：`Bgra8888` / `Bgr888` 分支明确做 `d[0]=s[2]; d[1]=s[1]; d[2]=s[0]`
  - `crates/fmt-image/src/lib.rs:19-23` 文档表明确写「PC 是 `B,G,R,A`，不是 ARGB」
  - `crates/rt-gfx/src/renderer.rs:537`（`swizzle_bgra_to_rgba_if_needed`）
    在 GPU 上传前按 `TextureFormat::Bgra8Unorm*` 再 swizzle 一次
- **行为差异摘要**：原版源是 **BGRA**、统一转到 **RGBA8** 画布；Rust 完全一致，
  且额外处理了 wgpu 的 `Bgra8Unorm` 表面格式。**这一条做对了。**

> 注：任务书 A-5 说「Iks3DGrp 是 BGRA」—— Iks3DGrp 不在本批范围，未核（属 S2-4）。
> 本批只确认 **Iks2DGrp = BGRA 源 + RGBA 画布**，Rust 一致。

### DIF-S2-3a-006 · `0x004AF53C`/`0x004AF32C` 属 EXE，不在 Iks2DGrp 范围

- **判定状态**：~~❓ 存疑~~ → **✅ 域外（不是缺失，也不是差异 —— 任务书把模块放错了）**
- **原版实证**（`pefile` 逐节核对，2026-12-09 复核）：
  ```
  GA_chs.exe 节表：
    .text   00401000-004D3000
    .rdata  004D3000-004E1000
    .data   004E1000-004F0314
    .data1  004F1000-004F2000
    .rsrc   004F2000-004F4000
  ⇒ 0x004AF53C  IN .text   （落在 00401000-004D3000 内）
  ⇒ 0x004AF32C  IN .text   （同上）
  ```
  两地址**都在 `GA_chs.exe` 的 `.text`**，而 `Iks2DGrp.dll` 的 EA 区间是
  `0x62081000..0x6210A1C6`（imagebase `0x62080000`）—— **数值上完全不重叠**。
- **补充交叉验证**：`Iks2DGrp` 全节字节扫描 `63.0f`（`0x427C0000`），
  **全 DLL 只有 1 处** `0x621128A4`（`.rdata`），即 R5G6B5 的 G 权重；
  EXE 侧的 `0x004AF32C`（任务书称 R5G6B5）在 DLL 里**没有对应物**。
- **Rust 现状**：`crates/fmt-image/src/pixels.rs` 的 `PixelFormat` 无 `A8B8G8R8` 变体。
- **行为差异摘要**：**无差异**（本条不涉及 Rust 与原版的行为对比）。
  「存疑」来自**分类错误**，不是技术缺口：
  ① 两条地址属 `GA_chs.exe`，**应移到 S2-1 批次核对**，不属 S2-3a；
  ② Iks2DGrp 侧对应的 `R5G6B5` 是 `0x620DF370`（`D3DFMT_R5G6B5` = case 23，见 DIF-004 的工厂表）；
  ③ `A8B8G8R8`（字节序反转）在 Iks2DGrp 转换器族里**存在**（`0x621129A8` 组，
     即 `D3DFMT_A4R4G4B4` 的 `and`/`shl` 组合），但**本作资源不使用**，Rust 不实现即正确。

---

## 二、B 组 · 渲染树与 Z 序

### DIF-S2-3a-007 · ★★★ D3DRS 常量表：任务书给的编号**与 D3D8 枚举不符**，asm 实证为准

- **判定状态**：⚠️ 差异（**在任务书与本节的编号↔名称对应表**，不在 Rust；Iks2DGrp 从不设 `ZENABLE`/`ZWRITEENABLE`，Rust `depth_stencil: None` 对 2D 精灵是正确的）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x6208DF00`（`sub_6208DF00`，D3D8 设备初始化序列，589 B）
  - 关键汇编（**逐条对照，`push 值` 在前、`push 状态号` 在后**）：
    ```asm
    ; 0x6208DF00 —— 完整 RenderState 设置序列
    push 1  / push 1Bh   ; 27 = D3DRS_ALPHABLENDENABLE      = 1  ✅
    push 1  / push 0Fh   ; 15 = D3DRS_ALPHATESTENABLE      = 1  （旧文档误标 ZENABLE）
    push 0  / push 18h   ; 24 = D3DRS_ALPHAREF             = 0  （旧文档误标 ZWRITEENABLE）
    push 5  / push 19h   ; 25 = D3DRS_ALPHAFUNC            = 5  （旧文档误标 CULLMODE；5 = D3DCMP_ALWAYS）
    push 1  / push 0ABh  ; 171 = D3DRS_BLENDOP             = 1  （旧文档误标 COLORWRITEENABLE，那是 168=0xA8）
    push 5  / push 13h   ; 19 = D3DRS_SRCBLEND             = 5  = D3DBLEND_SRCALPHA
    push 6  / push 14h   ; 20 = D3DRS_DESTBLEND            = 6  = D3DBLEND_INVSRCALPHA
    push 1  / push 8Dh   ; 141 = D3DRS_COLORVERTEX         = 1
    push 1  / push 91h   ; 145 = D3DRS_DIFFUSEMATERIALSOURCE = 1
    push 0  / push 1Dh   ; 29 = D3DRS_SPECULARENABLE      = 0
    push 3  / push 8     ;  8 = D3DRS_FILLMODE            = 3  = D3DFILL_SOLID
    push 2  / push 9     ;  9 = D3DRS_SHADEMODE           = 2  = D3DSHADE_GOURAUD
    push 0  / push 34h   ; 52 = D3DRS_STENCILENABLE       = 0
    push 1  / push 16h   ; 22 = D3DRS_CULLMODE            = 1  = D3DCULL_NONE
    push 1  / push 1Ah   ; 26 = D3DRS_DITHERENABLE        = 1
    push 0  / push 1Ch   ; 28 = D3DRS_FOGENABLE           = 0
    push 1  / push 88h   ; 136 = D3DRS_CLIPPING            = 1
    push 0  / push 89h   ; 137 = D3DRS_LIGHTING            = 0
    push 0  / push 0A1h  ; 161 = D3DRS_MULTISAMPLEANTIALIAS = 0
    ```
- **D3D8/D3D9 `D3DRENDERSTATETYPE` 权威值**（取自 `vendor/windows-0.58.0` 的 `D3DRS_*` 定义）：
    | 状态 | 官方值 | 本 asm 是否设置 |
    |---|---:|---|
    | `D3DRS_ZENABLE` | **7** | ❌ **本函数完全没设**（全 Iks2DGrp 内 `push 7` 也不在 `/C8` 槽前） |
    | `D3DRS_ZWRITEENABLE` | **14 = 0x0E** | ❌ **本函数完全没设** |
    | `D3DRS_ALPHATESTENABLE` | **15 = 0x0F** | ✅ `push 1 / push 0Fh` |
    | `D3DRS_ALPHAREF` | **24 = 0x18** | ✅ `push 0 / push 18h` |
    | `D3DRS_ALPHAFUNC` | **25 = 0x19** | ✅ `push 5 / push 19h`（`D3DCMP_ALWAYS`） |
    | `D3DRS_SRCBLEND` | **19 = 0x13** | ✅ `push 5 / push 13h` |
    | `D3DRS_DESTBLEND` | **20 = 0x14** | ✅ `push 6 / push 14h` |
- **行为差异摘要**：⚠️ **差异全部落在文档的编号↔名称对应上，Rust 侧无差异** —— 原表把状态名几乎全部错配：`0x0F` 是 `ALPHATESTENABLE` 而非 `ZENABLE`；`0x18` 是 `ALPHAREF` 而非 `ZWRITEENABLE`；`0x19` 是 `ALPHAFUNC` 而非 `CULLMODE`；**`0xAB` 是 `BLENDOP` 而非 `COLORWRITEENABLE`**（后者是 `0xA8`）。「任务书 3 处错」方向对，但它给出的替换值同样错，不能直接采信。关键事实订正：Iks2DGrp **从不设置 `ZENABLE`(7)/`ZWRITEENABLE`(14)**，故旧结论「原版 ZENABLE=0/ZWRITE=0」无依据；正确表述是「原版 2D 初始化对 Z 状态不作任何设置，沿用驱动默认」（`CreateDepthStencilSurface`/`EnableAutoDepthStencil` 在全部 6 个二进制内均 0 命中，佐证不建深度缓冲）。与 Rust 一致性：`renderer.rs:1485 depth_stencil: None` 对 2D 精灵**行为等价**，`SRCBLEND=5`+`DESTBLEND=6` 与 wgpu `ALPHA_BLENDING` **完全等价** ✅。
  - **原表把状态名几乎全部错配**：`0x0F` 是 `ALPHATESTENABLE` 而非 `ZENABLE`；`0x18` 是 `ALPHAREF` 而非 `ZWRITEENABLE`；
    `0x19` 是 `ALPHAFUNC` 而非 `CULLMODE`；**`0xAB` 是 `BLENDOP` 而非 `COLORWRITEENABLE`**（后者是 `0xA8`）。
    「任务书 3 处错」的说法方向对，但它给出的替换值同样错，不能直接采信。
  - **关键事实订正**：Iks2DGrp **从不设置 `ZENABLE`(7) / `ZWRITEENABLE`(14)**（全 Iks2DGrp 内这两个状态号都不在 `/C8` 槽前出现），
    因此旧结论「原版 ZENABLE=0/ZWRITE=0」**没有依据**；正确表述是「原版在 2D 初始化里对 Z 状态不作任何设置，沿用驱动默认」。
    （`CreateDepthStencilSurface` / `EnableAutoDepthStencil` 在全部 6 个二进制内均 0 命中，佐证本作不建深度缓冲。）
  - **与 Rust 的一致性**：`crates/rt-gfx/src/renderer.rs:1485 depth_stencil: None`、`:1428` 注释「无 depth」——
    对 2D 精灵渲染**行为等价**；`SRCBLEND=5`(`SRCALPHA`) + `DESTBLEND=6`(`INVSRCALPHA`) 与 Rust 的
    `wgpu::BlendState::ALPHA_BLENDING`(`SrcAlpha`/`OneMinusSrcAlpha`) **完全等价** ✅。
  - `push 5/push 13h` 与 `push 6/push 14h` 都是常量 ⇒ 此初始化只设一种混合模式；另一条加法混合路径在 `0x6208DBA0`（见 `DIF-S2-3a-008`）。

> **★ 这条差异单的价值**：任务书 B-9 的错表如果被下游代理当真，会去 Rust 里找
> 「`ZENABLE=0x1D` 为什么没实现」—— 那是把**别处的 D3DRS 用法**错记成 Iks2DGrp。
> 本批以 asm + D3D 枚举实证为准：**Iks2DGrp 不设 ZENABLE/ZWRITEENABLE；`SRCBLEND=0x13`、`DESTBLEND=0x14`、`BLENDOP=0xAB`、`ALPHATEST=0x0F`、`ALPHAREF=0x18`、`ALPHAFUNC=0x19`。**
> 另注：`Iks3DGrp` 的 `sub_10007C10`（asm L12472/L12912）设的 `1Dh`=29 是 **`SPECULARENABLE`**，
> 而 `docs/re_map/01-summaries/Iks3DGrp.md:202` 把它标成 `D3DRS_ZENABLE` —— 同一类误标，需一并订正（该文件不归本单改）。

### DIF-S2-3a-008 · 加法混合来自 `flags & 2`，Rust 已实现但只在 Title 接上

- **判定状态**：⚠️ **差异**（实现存在，ADV 路径未接线）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x6208DBA0`（`sub_6208DBA0`，对象渲染主循环，line 24179 起）
  - 关键汇编：
    ```asm
    sub_6208DBA0 proc near
        mov     edx, [ebx+8]
        and     edx, 2                   ; ★ flags & 2
        mov     [esp+48h+var_1C], edx    ; 存进栈变量
        ...
        mov     edx, [ebx+8]
        not     edx                      ; ★ 取反
        and     edx, 2                   ; ★ (~flags) & 2
        or      edx, 1                   ; | 1
        shl     edx, 1                   ; << 1
        push    edx
        push    14h                      ; D3DRS_DESTBLEND (20)
        push    eax
        call    dword ptr [ecx+0C8h]     ; SetRenderState
    ```
  - 偏移/常量：`[ebx+8]` 是对象 flags；`flags & 2 != 0` ⇒ `DESTBLEND = ((~flags&2)|1)<<1`。
    - `flags & 2 == 0` ⇒ `(2|1)<<1 = 6` = `D3DBLEND_INVSRCALPHA`（普通 alpha）
    - `flags & 2 != 0` ⇒ `(0|1)<<1 = 2` = `D3DBLEND_ONE`（**加法混合**）
  - `0x6208DBA0` 前有一段 `sub_6208C610` 做状态查重（`test al,al; jz` 跳过重复设置）
- **Rust 现状**：
  - `crates/rt-gfx/src/window.rs:144-158`、`:205`（`SpriteDraw::with_additive`）✅ 机制存在
  - `crates/rt-gfx/src/renderer.rs:663-680`（`additive_pipeline`，`src=SrcAlpha dst=One`）✅ 等价
  - `crates/rt-gfx/src/window.rs:1499-1500`（`if sprite.additive`）✅ 生效
  - **但**：只有 `apps/desktop/src/modes/title/load.rs:101-102,260` +
    `title/state.rs:3914,3930` 在**标题画面**接线
  - `apps/desktop/src/modes/adv/` 全目录 grep `additive` **零命中**
- **行为差异摘要**：原版**每个对象**独立判 `flags & 2` 决定混合模式；
  Rust 的 `SpriteDraw.additive` 字段完整实现了等价语义，但 **ADV 场景（`.rat` 图元、
  `pf`/`pt` 光效图）从未设置它** ⇒ 所有 ADV 里的黑底光效图会被画成黑块。
  **这正是 `iks-re-porting` Skill §6.1 记载的那个坑，当前仍未闭环。**

### DIF-S2-3a-009 · Z 序 = `priority` 红黑树全局排序，Rust 降级为 5 档分桶

- **判定状态**：⚠️ **差异**（已在 Rust 文档中如实标注，属已知有损近似）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x62088790`（`?Render@CGMan@@QAEJXZ`，131 B）
  - 关键汇编：
    ```asm
    ?Render@CGMan@@QAEJXZ proc near
        call    ds:__imp_EnterCriticalSection   ; CGMan::ms_cs
        mov     eax, [esi+4]
        test    eax, 80000000h          ; ★ bit31 门控
        jz      short loc_620887F6      ; 未置位 ⇒ 整个 Render 直接返回
        mov     ecx, [esi+1Ch]
        mov     eax, [ecx+0Ch]
        test    eax, eax
        jz      short loc_620887F6
        mov     eax, [esi+10h]
        test    eax, eax
        jz      short loc_620887F6
        push    eax
        push    ecx
        call    sub_6208D700            ; ← 遍历
        mov     eax, [esi+10h]
        mov     ecx, [esi+1Ch]
        push    eax
        push    ecx
        call    sub_6208DA00            ; ← 遍历 2
    ```
  - `0x6208D700`（137 B）内部：
    ```asm
    sub_6208D700 proc near
        mov     eax, [ebx]
        push    0
        push    ecx
        push    0
        push    0
        push    ebx
        call    dword ptr [eax+2Ch]     ; 虚表 +0x2C：BeginEnum
        test    eax, eax
        jl      short loc_6208D787
        mov     edi, [edx+4]
        mov     esi, [edi]              ; ★ 链表头
        cmp     esi, edi                ; ★ 自环 = 空
        jz      short loc_6208D77F
    loc_6208D729:
        mov     ecx, [esi+0Ch]
        call    dword ptr [eax+48h]     ; 虚表 +0x48：单个对象绘制
        shl     eax, 5                  ; ★ 返回值 ×32 = 顶点步长
        add     ecx, eax                ; 顶点缓冲推进
        mov     eax, [esi+8]
        mov     ecx, dword_621230F0     ; 哨兵/树根
        cmp     eax, ecx
        jz      short loc_6208D762
        mov     esi, eax                ; ★ 沿 +8 走树/链
    ```
  - `0x620892F0`（`?SetPriority@CGMan@@QAEHPAXK@Z`，264 B）证实 priority 写入对象 `+0Ch`：
    ```asm
    mov     eax, [esp+34h+arg_0]
    mov     edx, [esp+34h+arg_4]
    mov     [eax+0Ch], edx          ; ★ obj->priority = arg
    ```
    并且调用 `sub_6208AEA0` 重新插入容器（`lea ecx, [esp+34h+arg_0]` 双指针插入）
- **Rust 现状**：
  - `apps/desktop/src/modes/adv/rat_layer.rs:397-431`（`Tier::from_priority`，5 档）
  - `apps/desktop/src/modes/adv/mod.rs:3181,3194,3278,3279,3353,3395`（`push_rat_tier` 按档拼接）
  - `apps/desktop/src/modes/adv/rat_layer.rs:103-119` **Rust 自己已写明这是有损近似**：
    > 「原版是**一棵红黑树按 priority 全局排序**…… 所以只能把 `.rat` 按 priority 归到
    > 4 个档位、插到列表的对应位置 …… 要真正等价，得让渲染器接受
    > 「每条 sprite 自带 priority + 全局排序」」
- **行为差异摘要**：原版同屏多对象按 `priority` **全局**升序绘制；Rust 只有 5 个档
  （`<1280` / `1280..=4352` / `4353..=4368` / `4369..=61439` / `>=61440`），
  **同档内按槽号顺序**。实测 4 层同显样本 priority `5201/5377/5409/5382` 全落在
  `BelowText` 档 ⇒ **档内 5382 与 5409 的相对顺序可能与原版相反**
  （Rust 按 `rat_layer` 槽号，原版按 priority 数值）。
  **Rust 文档已如实标注，判定：已知有损近似，非隐瞒。**
  → 若要闭环，需 `SpriteDraw` 增加 `priority: u32` 并做稳定排序（按 priority、再按插入序）。

### DIF-S2-3a-010 · `CGMan::Render` 的 bit31 门控 —— **已定：`bit31` = 「设备已就绪(Init 成功且未 Invalidate)」**

> **✅ 2026-12-09 关闭（B156）。原文点名的三个函数全部读到，bit31 的写侧/清侧/查侧已完整闭环。**

- **判定状态**：~~❓ 存疑~~ → **✅ 一致（合理简化：语义是「设备失效则跳过绘制」，Rust wgpu 路径天然满足）**
- **原版实证 —— `[this+4]` 的 bit31 三处语义（全部机器码核对）**：

  **(1) 唯一的「置位」点：`?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z`（`0x620884C0`）**
  ```asm
  0x620884FD  mov  eax, [esi+4]
  0x62088500  test eax, 80000000h      ; ★ 已 Init 过 ⇒ 直接返回 F10D0000h
  0x62088505  jz   short loc_6208851C
  0x62088507  ... LeaveCriticalSection
  0x62088512  mov  eax, 0F10D0000h     ; ← 错误码：已初始化
  0x62088517  jmp  loc_620885FC
  ...
  0x62088524  call ds:__imp_IsWindow   ; ★ HWND 有效性
  0x6208852C  jnz  short loc_62088543
  0x62088539  mov  eax, 0F10D0001h     ; ← 错误码：HWND 无效
  ...
  0x6208854A  test eax, eax            ; ★ 设备指针非空
  0x6208854C  jnz  short loc_62088563
  0x62088559  mov  eax, 0F10D0002h     ; ← 错误码：设备为 NULL
  ...
  0x62088563  mov  [esi+18h], edi      ; +0x18 = HWND
  0x62088566  mov  [esi+0Ch], eax      ; +0x0C = IDirect3DDevice8*
  0x6208856C  call dword ptr [ecx+4]   ; AddRef()
  0x62088578  call dword ptr [edx+1Ch] ; GetDeviceCaps()
  0x6208857D  test [esp+0ECh+var_C4], 80h ; ★ 能力位
  0x62088587  or   edx, 4  / and al,0FBh   ; → +0x04 的 bit2（与 bit31 无关）
  ...
  0x620885C9  call dword ptr [edi+5Ch] ; CreateVertexBuffer 类
  0x620885CF  jge  short loc_620885E3
  0x620885DC  mov  eax, 510D0003h      ; ← 错误码：资源创建失败，★ 注意此处尚未置 bit31
  0x620885E3  mov  edx, [esi+4]        ; ★★★ 唯一的置位点
  0x620885E6  or   edx, 80000000h      ; ★ bit31 = 1
  0x620885EC  mov  [esi+4], edx
  0x620885F4  call ds:__imp_LeaveCriticalSection
  0x620885FA  xor  eax, eax            ; 返回 S_OK
  ```
  ⇒ **bit31 只在 `Init` 全部成功（HWND 有效 + 设备非空 + 资源创建成功）之后才置位。**
  所有失败路径都在置位**之前**返回错误码 ⇒ **`bit31` = 「Init 已成功完成」**。

  **(2) 唯一的「清位」点：`?Release@CGMan@@QAEXXZ`（`0x6208868E` 区段）**
  ```asm
  0x620886C2  mov eax, [esi+4]
  0x620886C5  and eax, 7FFFFFFFh       ; ★★★ 唯一的清位点（清 bit31）
  0x620886CA  mov [esi+4], eax
  0x620886D2  call ds:__imp_LeaveCriticalSection
  ```
  ⇒ **`bit31` = 「已 Init 且尚未 Release」= 设备就绪态。**
  （全 DLL 扫描确认：`or 80000000h` 到 `[..+4]` 仅 `0x620885E6` 一处，
   `and 7FFFFFFFh` 到 `[..+4]` 仅 `0x620886C5` 一处 —— 写侧只有这一对。）

  **(3) `?InvalidateDevice@CGMan@@QAEJXZ`（`0x62088820`）—— ★ 不清 bit31**
  ```asm
  0x62088853  mov eax, [esi+4]
  0x62088856  test eax, 80000000h
  0x6208885B  jnz short loc_6208887B   ; ★ bit31 未置位 ⇒ 直接返回（不做事）
  0x6208885D  ... LeaveCriticalSection
  0x62088869  xor eax, eax             ; 返回 S_OK
  0x6208887B  mov eax, [esi+0Ch]       ; 设备指针
  0x6208887E  cmp eax, edi
  0x62088880  jz  short loc_6208888B
  0x62088885  call dword ptr [ecx+8]   ; Release()
  0x62088888  mov [esi+0Ch], edi       ; ★ 清 +0x0C（设备指针 = NULL）
  0x6208888B  mov edx, [esi+1Ch]       ; 遍历对象树
  0x6208889F  call dword ptr [eax+4Ch] ; 逐对象 InvalidateDevice
  ```
  ⇒ **`InvalidateDevice` 只清 `+0x0C`（设备指针），`bit31` 保持置位。**

  **(4) `?ValidateDevice@CGMan@@QAEJPAUIDirect3DDevice8@@@Z`（`0x62088910`）—— ★ 也不动 bit31**
  ```asm
  0x62088945  mov eax, [edi+4]
  0x62088948  test eax, 80000000h
  0x6208894D  jz  loc_620889DA         ; ★ bit31 未置位 ⇒ 直接返回
  0x62088953  cmp [edi+0Ch], ebx
  0x62088956  jnz short loc_62088965
  0x62088958  mov eax, [esp+20h+arg_0]
  0x6208895C  mov [edi+0Ch], eax       ; ★ 重新装回设备指针 +0x0C
  0x62088962  call dword ptr [ecx+4]   ; AddRef()
  0x6208896F  call sub_62085860        ; 重建字体/资源
  0x6208898A  call dword ptr [edx+50h] ; 逐对象 ValidateDevice
  ```
  ⇒ **`ValidateDevice` 只是把 `+0x0C` 装回来并重建资源，`bit31` 始终不变。**

  **(5) 门控使用点（`bit31` 是「设备就绪」总闸）**
  ```asm
  ; ?Render@CGMan@@QAEJXZ（0x62088790）
  0x620887C4  mov  eax, [esi+4]
  0x620887C7  test eax, 80000000h      ; ★ bit31
  0x620887CC  jz   short loc_620887F6  ; ← 未就绪 ⇒ 跳过全部绘制，返回 S_OK
  0x620887CE  mov  ecx, [esi+1Ch]
  0x620887D1  mov  eax, [ecx+0Ch]
  0x620887D4  test eax, eax
  0x620887D6  jz   short loc_620887F6  ; ← 对象树为空 ⇒ 也跳过
  0x620887D8  mov  eax, [esi+10h]
  0x620887DB  test eax, eax
  0x620887DD  jz   short loc_620887F6
  0x620887E1  call sub_6208D700        ; 真正的绘制
  0x620887EE  call sub_6208DA00
  0x62088805  xor  eax, eax            ; ★ 跳过时返回 S_OK（不是错误码）

  ; ?UpdateObjects@CGMan@@QAEJK@Z（0x620886F0）
  0x62088725  mov  eax, [esi+4]
  0x62088728  test eax, 80000000h
  0x6208872D  jz   short loc_62088768  ; ← 未就绪 ⇒ 跳过更新
  ```
  **全 DLL 统计（`[[grep 80000000h]]` + `and 7FFFFFFFh`）：`CGMan` 的 10 个方法都用同一门控**
  —— `Init`/`Release`/`UpdateObjects`/`Render`/`InvalidateDevice`/`ValidateDevice`/
  `OpenGObj`(`0x62088B69`)/`CreateTextObj`(`0x6208A05E`)/`SetFont`(`0x6208A397`)/
  `CreatePrimeObj`(`0x6208A49E`)。**这是 CGMan 的全局「设备可用」前置条件，不是业务级暂停开关。**

- **Rust 现状**：
  - `crates/rt-rat-scene/src/plan.rs`、`rat_layer.rs` 无 CGMan 级可见性总开关（**也不需要**）。
  - `crates/rt-gfx/src/renderer.rs` 用 wgpu；设备丢失（`DeviceLost`）时由 wgpu 自身
    使提交失效，等价于原版的「设备不就绪则不提交 draw」。
- **行为差异摘要**：**✅ 一致 —— 语义等价，Rust 天然满足，不是缺失。**
  - **原版语义**：`bit31` = 「`Init` 成功 且 未 `Release`」= **D3D8 设备对象的生命周期就绪标志**。
    `InvalidateDevice`/`ValidateDevice`（D3D8 的 lost-device 恢复对）**故意不动 bit31** ——
    因为恢复期间设备对象仍然存在，只是被「失效/重装」。
  - **为什么原文三个候选里「设备已 Init」是对的**：
    「场景已激活」可排除（场景空时另有 `[+1Ch]+0Ch == 0` 的第二道判断，且返回 S_OK）；
    「未失效」可排除（`InvalidateDevice` 在 bit31 置位时才会执行，若 bit31 表示「未失效」
    则该函数永远无法工作 —— 逻辑自洽性直接否掉）。
  - **Rust 侧等价物**：wgpu 的 device 生命周期 + `DeviceLost` 处理。
    原版门控**只跳过绘制并返回 S_OK**，不报错、不改变游戏状态 ⇒
    Rust 在设备不可用时跳过 `submit` 即**行为等价**。
  - **玩家可观测性**：设备丢失时原版黑屏一帧然后恢复，Rust 同样黑屏一帧 —— 不可区分。
  - **判定**：✅ 一致（合理简化）。**无需在 Rust 里新增 `CGMan` 级 bit31 开关。**

> **★ 本条方法论价值**：原文把「`[esi+4]` 的 bit31 语义未定」当作缺口，
> 但它其实**只差读三个自己点名的函数**。读完发现写侧只有 2 条指令
> （`0x620885E6` 置位 / `0x620886C5` 清位），**语义立刻唯一确定**。
> 教训：位标志问题应**先穷举写侧**（`grep` 该位到该偏移的 `or`/`and`），
> 再反复读使用侧 —— 只读使用侧永远读不出语义。

### DIF-S2-3a-011 · `0x620DEF24` 破坏性改写实例状态后恢复（27 组虚表共用同一 slot）

- **判定状态**：❌ **缺失**（Rust 无对应实现，也无需实现 —— 但需说明其真实语义）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x620DEF24`（204 B，`.rdata:62112890` / `62112910` 等 **27 组虚表的 `+0x0C` slot 指向它**；
    `#1`/`#3`/`#33..#39` 共 13 组用 `0x620DE764` 或 `620E2CE9`）
  - 关键汇编（**保存 6 字段 → 改 → 调虚函数 → 恢复**）：
    ```asm
    sub_620DEF24 proc near
        mov     esi, ecx
        mov     eax, [esi+1058h]  ; 保存 ① 宽度/对象数
        mov     ecx, [esi+1068h]
        mov     [ebp+var_C], eax
        mov     eax, [esi+1064h]  ; 保存 ②
        mov     [ebp+var_10], eax
        mov     eax, [esi+18h]    ; 保存 ③ 目标基址
        mov     [ebp+var_14], eax
        mov     eax, [esi+2Ch]    ; 保存 ④ 调色板/表指针
        mov     [ebp+var_18], eax
        mov     eax, [esi+10h]    ; 保存 ⑤
        mov     [ebp+var_1C], eax
        xor     eax, eax
        inc     eax               ; eax = 1
        mov     [esi+1064h], ecx  ; ← 改：+1064 = 原 +1068
        cmp     [esi+8], eax      ; ★ 查 [+8] 是否 == 1
        lea     ecx, [ebp+var_24]
        mov     [esi+1058h], eax  ; ← 改：宽度强制为 1（单像素）
        mov     [esi+18h], ecx    ; ← 改：指向栈上临时色
        mov     dword ptr [esi+2Ch], offset dword_6211FDE8  ; ← 改：表指向 0.5×28
        mov     [esi+10h], ebx    ; ← 改：置 0
        jz      short loc_620DEFB0
        ; 非 1 时再临时改 +1048/+104C
    loc_620DEFB0:
        mov     eax, [esi]
        lea     edi, [esi+1Ch]
        push    edi
        push    ebx
        push    ebx
        mov     ecx, esi
        call    dword ptr [eax+8]   ; ★ 调虚表 slot 2
        mov     eax, [esi]
        push    edi
        push    ebx
        push    ebx
        mov     ecx, esi
        call    dword ptr [eax+4]   ; ★ 调虚表 slot 1
        ; —— 然后逐字段恢复 5 个（1058/1064/18/2C/10）
    ```
  - 偏移：保存/恢复的 5 个字段 = `+0x1058` / `+0x1064` / `+0x18` / `+0x2C` / `+0x10`
- **Rust 现状**：无（`crates/fmt-image` 与 `rt-gfx` 都没有「临时改状态再恢复」的模式）。
- **行为差异摘要**：这是 D3DX8 的 **1×1 单像素转换器**惯用法 ——
  把转换器临时配置成「处理 1 个像素、源数据在栈上、目标在栈上」，
  调完再恢复。**语义等价于「把单个 float4 转成目标格式」，Rust 用
  `PixelFormat::bytes_per_pixel()` + 逐像素 `convert_row` 天然避开了这个 trick。**
  **判定：合理简化**，但要注意任务书 D-15「Rust 必须用 RAII guard」——
  **本批实测该函数并不「修改全局共享状态」**：它改的是**实例字段**（`esi` 即 `this`），
  且 `0x6208DF00` 已在 `EnterCriticalSection` 保护下。
  → 任务书 D-15 描述有偏差：**它保护的是实例状态，不是全局状态**，Rust 无需 RAII。

---

## 三、C 组 · 内存池

### DIF-S2-3a-012 · 六档池的块数与 `div` 对齐校验（Rust 用通用分配器）

- **判定状态**：✅ **一致**（判定为合理简化）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x6209E510`（`sub_6209E510`，六档池构造，657 B）
  - 关键汇编（**`pefile` 交叉验证 `malloc` 尺寸`**）：
    ```asm
    sub_6209E510 proc near
        ; 档 1：8 B
        push 2000h              ; 8192 = 8 × 1024  ← 实际块数 1024，不是 1023
        call _malloc
        lea  edx, [eax+1FF8h]   ; 8192-8 = 8184 = 8×1023  ← 末块指针
        mov  [eax+4], ecx       ; next 在 +4
        ; 档 2：32 B
        push 20000h             ; 131072 = 32 × 4096  ← 实际块数 4096
        lea  ecx, [eax+1FFE0h]  ; 131072-32
        lea  edx, [eax+20h]     ; 步长 32
        mov  [eax+1Ch], edx     ; ★ next 在块尾 −4（32-4 = 0x1C）
        ; 档 3：64 B
        push 18000h             ; 98304 = 64 × 1536   ← 实际块数 1536
        lea  ecx, [eax+17FC0h]
        lea  edx, [eax+40h]
        mov  [eax+3Ch], edx     ; ★ 64-4 = 0x3C
        ; 档 4：256 B
        push 100000h            ; 1048576 = 256 × 4096 ← 实际块数 4096
        lea  ecx, [eax+0FFF00h]
        lea  edx, [eax+100h]
        mov  [eax+0FCh], edx    ; ★ 256-4 = 0xFC
        ; 档 5：512 B
        push 10000h             ; 65536 = 512 × 128    ← 实际块数 128
        lea  ecx, [eax+0FE00h]
        lea  edx, [eax+200h]
        mov  [eax+1FCh], edx    ; ★ 512-4 = 0x1FC
        ; 档 6：2048 B
        push 20000h             ; 131072 = 2048 × 64   ← 实际块数 64
        lea  ecx, [eax+1F800h]
        lea  edx, [eax+800h]
        mov  [eax+7FCh], edx    ; ★ 2048-4 = 0x7FC
    ```
  - **块数修正**（`malloc 总量 ÷ 块尺寸`）：
    | 块尺寸 | malloc | 任务书块数 | **实测块数** | 差 |
    |---:|---:|---:|---:|---:|
    | 8 B | `0x2000` = 8192 | 1,023 | **1,024** | +1 |
    | 32 B | `0x20000` = 131072 | 4,095 | **4,096** | +1 |
    | 64 B | `0x18000` = 98304 | 1,535 | **1,536** | +1 |
    | 256 B | `0x100000` = 1048576 | 4,095 | **4,096** | +1 |
    | 512 B | `0x10000` = 65536 | 127 | **128** | +1 |
    | 2048 B | `0x20000` = 131072 | 63 | **64** | +1 |
  - `next` 位置：**块尾 −4**（`+0x1C` / `+0x3C` / `+0xFC` / `+0x1FC` / `+0x7FC` 全部吻合）
    —— 任务书 C-13「next 在块尾 −4」✅
  - `div` 对齐校验（`0x6209E980` 256 档 free）：
    ```asm
    sub_6209E980 proc near
        mov     ecx, [edi+1Ch]      ; 池基址
        cmp     esi, ecx
        jb      short loc_6209E9D2  ; 低于基址 ⇒ 拒绝
        mov     eax, esi
        push    100h                ; ★ 除数 256
        sub     eax, ecx            ; (ptr - base)
        push    eax
        call    _div
        test    edx, edx            ; ★ 余数 != 0 ⇒ 拒绝
        jnz     short loc_6209E9D2
        cmp     eax, 1000h          ; ★ 索引 >= 4096 ⇒ 拒绝
        jge     short loc_6209E9D2
    ```
    同款：`0x6209E9E0`(512 档 alloc, `cmp eax,200h`) / `0x6209EA30`(512 档 free, `div 200h`, `cmp 80h`)
    / `0x6209EA90`(2048 档 alloc, `cmp 800h`) / `0x6209EAE0`(2048 档 free, `div 800h`, `cmp 40h`)
    —— **除数 = 块尺寸、上界 = 块数**，与上表**完全自洽**（如 512 档：128 块 ⇒ `cmp 80h` = 128 ✅）
- **Rust 现状**：无专用池。`crates/rt-gfx` / `fmt-image` 全部用 `Vec`/`Box`。
- **行为差异摘要**：**无差异**。Rust 用 `Vec`/`Box` 通用分配器，原版用六档定长池，
  属「合理简化」—— 玩家不可观测，只要 Rust 分配器不因碎片导致长跑退化。

  > **⚠️ 本条的「各少 1」说的是任务书 C-11 的数字，不是 Rust 与原版的差异**
  > （原写「任务书 C-11 的六个块数各少 1」，容易被读成「Rust 比原版少 1」）。
  > 用 `malloc 总量 ÷ 块尺寸` 才是真块数；任务书疑似用了
  > `(总量-块尺寸)/块尺寸`，那是**末块指针偏移除以步长**，不是块数。
  > 本节自身的 `div` 对齐证据（`div 100h` / `cmp 1000h` 等六档全部自洽）
  > 已证明**原版与 Rust 的判定一致**，只是任务书的中间数字要更正。
  任务书 C-13 的「`div` 余数非 0 → 返回 −1」✅ 确认，且**上界检查 `cmp idx,块数` 同样会返回 −1**。

---

## 四、D 组 · 已知竞态与缺陷

### DIF-S2-3a-013 · `CGMan::CGMan` 双 `InterlockedIncrement` 竞态 —— Rust 无对应单例

- **判定状态**：✅ **一致**（Rust 架构上不产生该竞态）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x62087F30`（`??0CGMan@@QAE@XZ`，453 B）
  - 关键汇编（**竞态窗口就在这里**）：
    ```asm
    ??0CGMan@@QAE@XZ proc near
        mov     edi, ds:__imp_InterlockedIncrement
        push    offset ?ms_ref@CGMan@@0JA     ; ★ 全局引用计数
        call    edi                            ; 第 1 次 ++
        test    eax, eax
        jnz     short loc_62087F89             ; ★ 非 0 就跳过初始化
        push    offset ?ms_ref@CGMan@@0JA
        call    edi                            ; ★ 第 2 次 ++（此时值 = 1）
        push    offset ?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A
        call    ds:__imp_InitializeCriticalSection  ; ★ 到这里才初始化 CS
    loc_62087F89:
        push   10h
        call   sub_6209E7B0                    ; 池分配
    ```
  - 竞态：线程 A 走到 `push offset ms_ref` 与 `test eax,eax` 之间时，
    线程 B 也可能看到 `ms_ref == 0` 并进入同一分支 ⇒ **`InitializeCriticalSection` 被调两次**，
    且第 2 次会把正在使用的 CS 重置。
  - 另有**第二处同款**（`Addend` 而非 `ms_ref`）：
    ```asm
    push    offset Addend
    call    edi                    ; InterlockedIncrement(Addend)
    test    eax, eax
    jnz     short loc_620880C5
    push    offset Addend
    call    edi                    ; 再次 ++
    push    5Ch
    call    sub_6209E7B0
    ```
- **Rust 现状**：
  - `crates/rt-gfx/src/lib.rs:127`（注释「为什么是 `AtomicU32` 而不是 `static mut`」）
  - `crates/rt-gfx/src/window.rs:95`（`AtomicBool` for `START_FULLSCREEN`）
  - `crates/rt-gfx/src/window.rs:1858`（`static FULLSCREEN_TEST_LOCK: Mutex<()>`，仅测试）
  - 全仓无 `OnceLock`/`Once` 用于设备/渲染器单例（`fmt-image/tests`、`fmt-font/layout.rs`
    的 `OnceLock` 是字表缓存，与 CGMan 无关）
- **行为差异摘要**：原版有「双递增 + 延迟初始化 CS」的经典竞态；
  Rust 的 `Renderer` 由 `&mut self` 独占，**没有全局可变单例 ⇒ 结构上不可能出现该竞态**。
  **判定：✅ 一致（以更强的语言级保证替代）**，不需引入 `Once`/`OnceLock`。

### DIF-S2-3a-014 · `0x62097C20` 返回未初始化值

- **判定状态**：✅ **一致**（Rust 用 `Option`/`Result` 显式表达）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x62097C20`（67 B）
  - 关键汇编：
    ```asm
    sub_62097C20 proc near
        push    0FFFFFFFFh
        push    offset SEH_62097C20
        mov     eax, large fs:0
        push    eax
        mov     large fs:0, esp
        push    ecx
        mov     ecx, [esp+10h+arg_0]
        mov     [esp+10h+var_10], ecx
        test    ecx, ecx
        mov     [esp+10h+var_4], 0
        jz      short loc_62097C54      ; ★ arg_0 == NULL ⇒ 跳过，直接走 epilogue
        mov     eax, [esp+10h+arg_4]
        push    eax
        call    sub_62091DB0
    loc_62097C54:
        mov     ecx, [esp+10h+var_C]
        mov     large fs:0, ecx
        add     esp, 10h
        retn                            ; ★ 返回时 eax 未定义（应为 void，但有 SEH 残留）
    ```
  - **实测结论**：`arg_0 == NULL` 时函数**不写 `eax`** 就 `retn`。
    但该函数**没有显式返回值约定**（`retn` 前无 `mov eax,`），
    ⇒ 它是 `void` 函数，`eax` 残留值**不被调用方使用**。
    **任务书 D-16「返回未初始化值」方向对，但实际是 `void` 函数 + SEH 残留，
    不是「调用方会读到垃圾返回值」。**
- **Rust 现状**：`Option`/`Result` 显式建模（如 `crates/fmt-image/src/lib.rs` 的
  `Result<Canvas, ImageError>`），无未初始化返回。
- **行为差异摘要**：原版 `arg_0 == NULL` 时静默跳过；Rust 用 `Option::None`。
  **判定：✅ 一致**（Rust 语义更严格，但玩家不可观测差异）。

### DIF-S2-3a-015 · `CGMan` 的 `+0x19C` / `+0x1B0` 是两个对象（间隔 `0x14` 待确认）

> **✅ 已关闭**：间隔 `0x14` 属 EXE 的 `CScene`（内嵌 `CMem`），`0x04` 属 Iks2DGrp 的 `CGMan`（指针槽）。
> 见下方 2026-12-09 更正 + `S2B-1` §10。**B156（2026-12-09）复核该结论成立。**

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §10）—— 本条的「间隔 `0x04`」与「主语是 `CGMan`」两处都错**：
>
> **(1) 间隔 `0x04` 与 `0x14` 都对，但说的是两个模块的不同类，不可互证。**
> - **EXE 侧**（`GA_chs` 的 `sub_406AC0` 所属类，`0x00406AE2`）：
>   `+0x19C` / `+0x1B0` 是**内嵌 `CMem` 对象**，间隔 **`0x14` = `sizeof(CMem)`**。
>   ```asm
>   0x00406AE2: lea   ebp, [esi + 0x19c]
>   0x00406AEE: call  edi                        ; CMem::CMem(&this->+0x19C)
>   0x00406AF0: lea   ebx, [esi + 0x1b0]
>   0x00406B00: call  edi                        ; CMem::CMem(&this->+0x1B0)
>   ```
>   `0x4D32C0` 经 `pefile` 导入表直读 = `IksBase.dll!??0CMem@@QAE@XZ`（不是 6 B thunk，
>   且在 `.rdata` `0x4D3000..0x4D394E`，非可执行）。
>   **`sizeof(CMem) = 0x14 = 20` 有逐字节实证**：构造函数体（`IksBase.dll.asm:19765`）只写
>   `+0x00`(vftable) 与 `+0x04/+0x08/+0x0C/+0x10` 四个 dword ⇒ 对象尾 = `0x10+4 = 0x14`。
> - **Iks2DGrp 侧**（`CGMan`，`sub_620EE679` 内 `loc_620EE6FA`，`Iks2DGrp.dll.asm:198443`）：
>   `+0x198/+0x19C/+0x1A0` 是**指向多态对象的指针**（`sizeof` 恒 4），故相邻槽间隔 `0x04`。
>   ```asm
>   loc_620EE6FA:
>           mov   eax, [esi+198h]
>           push  esi
>           call  dword ptr [eax]        ; ← +0x198 当 vtable 指针（sizeof 4）
>           mov   eax, [esi+1A0h]
>           push  esi
>           call  dword ptr [eax]        ; ← +0x1A0 当 vtable 指针
>   loc_620EE723:
>           mov   eax, [esi+19Ch]
>           push  esi
>           call  dword ptr [eax]        ; ← +0x19C 当 vtable 指针
>   ```
>
> **(2) 判别口诀（这条能一刀切开 90% 同类争论）**：
> - `lea reg, [this+X]` + `call ??<类名>` ⇒ **内嵌对象**，间隔由该类 `sizeof` 决定
> - `mov reg, [this+X]` + `call [reg]` ⇒ **指针/虚表**，间隔恒为 4
>
> **交叉验证**：EXE 侧同类的 `lea [esi+0x19C]` 有 **10+ 处**（`0x406AE2`/`0x406C25`/`0x406CE4`/
> `0x406DDA`/`0x410189`/`0x4125D3`/`0x4126A4`/`0x4126B1`/`0x4152AA`/`0x4156C6`），**全部是 `lea` 形态**；
> 反之 Iks2DGrp 的 `[esi+19Ch]` 有 4 处，**全部是 `mov + call [eax]`**。两侧形态泾渭分明。
>
> **(3) 结论**：本条的**主语写错了** —— 「`CGMan` 的 `+0x19C`/`+0x1B0` 是两个 `CMem`」
> 应改为 **「EXE 的 `sub_406AC0` 所属类（`CScene`）的 `+0x19C`/`+0x1B0` 是两个内嵌 `CMem`，间隔 `0x14`」**；
> `CGMan` 根本没有内嵌 `CMem` 成员。**判定由 `❓` 改 `✅ 矛盾已解决`。**
>
> **(4) 原条目的「缺什么证据」也随之关闭**：不需要再跟 `0x6209EE52` 的 `jmp` 目标才能定 `sizeof(CMem)` ——
> 已在 `IksBase` 的构造函数体里逐字节读出 `0x14`。

- **判定状态**：~~❓ **存疑**~~ → **✅ 矛盾已解决（`0x14` 对 EXE 的 CScene、`0x04` 对 Iks2DGrp 的 CGMan；见上方 2026-12-09 更正）**
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 关键汇编（**`+0x19C` 与 `+0x1A0` 是「对象 + 其虚表」对**）：
    ```asm
    ; sub_620EE679（198380 行起）
    mov     eax, [esi+198h]
    push    esi
    call    dword ptr [eax]         ; ★ [obj+198h] 是虚表指针，call [vt+0]
    mov     eax, [esi+184h]
    push    esi
    call    dword ptr [eax+8]       ; ★ [obj+184h] 是虚表，call [vt+8]
    mov     eax, [esi+1A0h]
    push    esi
    call    dword ptr [eax]         ; ★ [obj+1A0h] 是虚表，call [vt+0]
    mov     eax, [esi+19Ch]
    push    esi
    call    dword ptr [eax]         ; ★ [obj+19Ch] 是虚表，call [vt+0]
    mov     eax, [esi+1A4h]
    xor     ecx, ecx
    mov     cl, [edi+8]
    push    ecx
    push    esi
    ```
  - **实证结论**：`+0x19C` 与 `+0x1A0` 是**成对**的（前者是对象指针、后者是其虚表指针，
    或反之），`+0x198`/`+0x19C`/`+0x1A0`/`+0x1A4` 构成**两组**「对象 + vtable」。
    间隔 **`0x04`**（不是 `0x14`），且 `+0x1B0` 是**另一套**（独立于 19C 组）。
  - `0x6209EE52`（`??0CMem@@QAE@XZ`，6 B）等 CMem 方法**都是 6 字节的跳转桩**，
    说明 `CMem` 的真实实现在别处 —— 因此**无法用 `call ??0CMem` 直接验证 `+0x19C` 是 CMem**。
- **Rust 现状**：无对应（CGMan 对象模型 Rust 侧未 1:1 建模）。
- **行为差异摘要**：~~**缺什么证据**~~ → **✅ 缺口语义已由上方 2026-12-09 更正与 `S2B-1` §10 关闭（B156 复核成立）**。
  保留以下**未受影响的事实**作为 `CGMan` 侧正向证据：
  - `+0x198`/`+0x19C`/`+0x1A0`/`+0x1A4` 构成**两组**「对象 + vtable」指针对，间隔 **`0x04`**；
  - `+0x1B0` 是**另一套**独立指针（在 `0x620BB0E1` / `0x620C2148` / `0x620B4B76` 里
    作为池/表指针 `push dword ptr [esi+1B0h]` 直接当 `lpMem` 传）；
  - `0x6209EE52`（`??0CMem@@QAE@XZ`）等 CMem 方法是 6 B 跳转桩。
  - **不再需要**：跟 `0x6209EE52` 的 `jmp` 目标 —— `sizeof(CMem) = 0x14` 已在
    `IksBase` 构造函数体里逐字节读出（见上方更正 (1)）。

### DIF-S2-3a-016 · `0x62096xxx` 族的裁剪与「破坏性改写」再确认

> **✅ 2026-12-09 关闭（B156）。「再确认」的两件事都已查清，且原文的字段数描述已逐条复核。**

- **判定状态**：~~❓ 存疑~~ → **✅ 一致（合理简化：原版 trick 的语义已被 Rust 逐像素 `convert_row` 覆盖）**
- **「再确认」具体指什么**（读原文正文归纳，共 2 件）：
  1. **`0x620DEF24` 到底保存了几个字段** —— 任务书 D-15 说 6 个，质疑是 5 个；
  2. **被改写的是「全局共享状态」还是「`this` 实例字段」** ——
     关系到任务书 D-15 要求的「Rust 必须用 RAII guard」是否成立。

- **原版实证 —— 逐指令核对 `0x620DEF24`（204 B）**：
  ```asm
  0x620DEF24  push ebp / mov ebp,esp / sub esp,24h
  0x620DEF2E  mov eax,[esi+1058h]  ; ① 宽度/像素数      → [ebp+var_C]
  0x620DEF34  mov ecx,[esi+1068h]  ; （读出来备用，不单独存栈）
  0x620DEF3D  mov eax,[esi+1064h]  ; ② 源跨度           → [ebp+var_10]
  0x620DEF46  mov eax,[esi+18h]    ; ③ 目标基址         → [ebp+var_14]
  0x620DEF4C  mov eax,[esi+2Ch]    ; ④ 抖动表指针       → [ebp+var_18]
  0x620DEF52  mov eax,[esi+10h]    ; ⑤ （混合/标志）    → [ebp+var_1C]
  0x620DEF58  xor eax,eax / inc eax       ; eax = 1
  0x620DEF5B  mov [esi+1064h], ecx        ; ← 改② = 原 +1068
  0x620DEF63  cmp [esi+8], eax            ; ★ 判 [+8] == 1
  0x620DEF6A  mov [esi+1058h], eax        ; ← 改① 宽度强制 = 1（单像素！）
  0x620DEF70  mov [esi+18h], ecx          ; ← 改③ 指向栈上临时色 [ebp+var_24]
  0x620DEF73  mov dword ptr [esi+2Ch], offset dword_6211FDE8
                                          ; ← 改④ 表强制指向「全 0.5」平表
  0x620DEF7A  mov [esi+10h], ebx          ; ← 改⑤ 置 0
  0x620DEF7D  jz  short loc_620DEFB0
  0x620DEF7F  lea edi,[esi+1048h] / mov ecx,[edi] / mov [ebp+var_4],ecx
  0x620DEF8D  lea ebx,[esi+104Ch] / mov ecx,[ebx] / mov [ebp+var_8],ecx
  0x620DEF92  mov [edi], eax              ; ← 改⑥ +1048 = 1
  0x620DEF9D  mov [ebx], eax(lea esi+1Ch) ; ← 改⑦ +104C = &(this+0x1C)
  0x620DEF9F  call sub_620DE401
  0x620DEFA4  mov [edi], [ebp+var_4]      ; ← 恢复⑥
  0x620DEFAC  mov [ebx], [ebp+var_8]      ; ← 恢复⑦
  0x620DEFB0  mov eax,[esi] / lea edi,[esi+1Ch]
  0x620DEFBA  call dword ptr [eax+8]      ; ★ 调虚表 slot 2（pack）
  0x620DEFBD  mov eax,[esi]
  0x620DEFC4  call dword ptr [eax+4]      ; ★ 调虚表 slot 1（unpack）
  0x620DEFC7  mov eax,[ebp+var_C] / mov [esi+1058h],eax   ; ← 恢复①
  0x620DEFD3  mov eax,[ebp+var_10]/ mov [esi+1064h],eax   ; ← 恢复②
  0x620DEFDC  mov eax,[ebp+var_14]/ mov [esi+18h],eax     ; ← 恢复③
  0x620DEFE2  mov eax,[ebp+var_18]/ mov [esi+2Ch],eax     ; ← 恢复④
  0x620DEFE9  mov eax,[ebp+var_1C]/ mov [esi+10h],eax     ; ← 恢复⑤
  ```
  **字段数定论**：**常驻保存/恢复 5 个**（`+1058`/`+1064`/`+18`/`+2C`/`+10`），
  条件分支内（`[esi+8] != 1` 时）**额外临时改并恢复 2 个**（`+1048`/`+104C`）。
  ⇒ 任务书的「6 个」和原文的「5 个」**都不完整**，准确说法是
  **「5 + 条件 2（共 7）」**。**原文的「5 个」在 `[esi+8] == 1` 快速路径下正确。**

- **性质定论：改的是 `this` 实例字段，不是全局共享状态。**
  `esi = ecx`（`0x620DEF2C: mov esi, ecx`，`this` 指针），
  全部 `mov [esi+X], ...` 都落在**本对象**内；
  且入口 `0x6208DF00` 已在 `EnterCriticalSection` 保护下（见 DIF-011）。
  ⇒ **任务书 D-15「必须用 RAII guard」的前提不成立** —— 它不是全局状态。

- **语义定论：这是 D3DX8 的「1×1 单像素转换器」惯用法。**
  把转换器临时配成「宽度=1、源跨度=原 +1068、目标指向栈上 `[ebp+var_24]`、
  抖动表指向全 0.5 平表、混合标志=0」，依次调 pack(slot2) 与 unpack(slot1)，
  完成**单个 float4 ↔ 目标格式**的双向转换，然后逐字段恢复。

- **Rust 现状**：无对应（`crates/fmt-image` / `crates/rt-gfx` 都没有「临时改状态再恢复」的模式）。
- **行为差异摘要**：**✅ 一致（合理简化）。**
  该 trick 的**可观测语义** = 「把单个 `float4` 转成目标像素格式（再转回）」。
  Rust 用 `PixelFormat::bytes_per_pixel()` + 逐像素 `convert_row`（`pixels.rs:159-225`）
  直接覆盖同一语义，**不需要**保存/改写/恢复 7 个字段，也**不需要** RAII guard。
  **玩家不可观测** ⇒ 判合理简化。
  **Rust 无需新增任何代码。**

> **★ 与 DIF-S2-3a-011 的关系**：011 已给出该函数的完整汇编并判定「改的是实例字段」。
> 本条原先唯一未决的是「5 还是 7 个字段」，现已逐条闭合：
> **常驻 5 + 条件 2**。011 的结论无需修改。

---

## 五、E 组 · `ReleaseCapture` 位语义

### DIF-S2-3a-017 · ★★★ `0x62093D60` 的 `bit1`/`bit3` 语义 —— Rust `suppressed` 判据错误

- **判定状态**：⚠️ **差异**
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x62093D60`（27 B，`ReleaseCapture` 包装）
  - 关键汇编（**逐字节读**）：
    ```asm
    sub_62093D60 proc near
        mov     eax, dword_62123174
        test    al, 8                  ; bit3
        jnz     short locret_62093D7A  ; ★ bit3 置位 ⇒ 直接返回，不释放
        test    al, 2                  ; bit1
        jz      short locret_62093D7A  ; ★ bit1 未置位 ⇒ 也直接返回
        and     al, 0FDh               ; ★ 清 bit1（0xFD = ~0x02）
        mov     dword_62123174, eax
        jmp     ds:__imp_ReleaseCapture
    locret_62093D7A:
        retn
    ```
  - 常量：`dword_62123174` 初值 `0`（asm 尾部 `dword_62123174 dd 0`，250295 行）
  - **`bit3` 的完整语义**（`0x62093400` 与 `0x62093E??` 两处）：
    ```asm
    ; 34975（sub_62093B80 内）
    test    byte ptr dword_62123174, 8
    jnz     loc_620934BA           ; bit3 ⇒ 跳过整个鼠标移动处理

    ; 36089（sub_62093E10 内，鼠标消息主入口）
    test    byte ptr dword_62123174, 0Ch   ; ★ bit2 | bit3
    jnz     loc_62093F56                   ; 任一置位 ⇒ 跳过
    ```
    ⇒ **`bit3` = 「整个鼠标输入被抑制」的总开关**，不只是「禁止释放捕获」。
    任务书 E-18 说「bit3 = 禁止释放」**不完整** —— 它同时抑制 `OnMouseMove` 与消息分发。
- **Rust 现状**：
  - `crates/rt-rat-scene/src/buttons.rs:753-762`（`on_mouse_move` 的 `suppressed` 参数）
  - `crates/rt-rat-scene/src/buttons.rs:797-808`（`on_mouse_move_reported`）
  - `crates/rt-rat-scene/src/buttons.rs:890-898`（`on_lbutton_down`）
  - `crates/rt-rat-scene/src/buttons.rs:904-915`（`on_lbutton_up`）
  - `crates/rt-rat-scene/src/buttons.rs:920-926`（`on_rbutton_down`）
  - **文档字符串自己写着**（`buttons.rs:753`）：
    > 「**M1 边界条件**：`suppressed` 仅对应 `[0x62123174]` 的 `bit2 | bit3`」
    —— **只映射了 bit2|bit3，漏了 bit1**
- **行为差异摘要**：
  - **原版**：`OnMouseMove` 检查 `bit2|bit3`（`0x62093E10` 的 `test ...,0Ch`）；
    `ReleaseCapture` 检查 `bit3`（禁释放）+ `bit1`（已捕获）。
  - **Rust**：`on_mouse_move` / `on_lbutton_down` / `on_lbutton_up` / `on_rbutton_down`
    全部只接一个 `suppressed: bool`，**把 bit2|bit3 折叠成一个 bool，且 bit1 由内部
    `lbutton_captured` 字段另存**。
  - **关键差异**：原版 **bit3 置位时 `OnLButtonUp` 不清 `bit1`**（因为消息入口
    `test 0Ch` 就 return 了，根本没进 `OnLButtonUp`）。Rust 的 `on_lbutton_up` 在
    `suppressed == true` 时也 `return None` 且**不清 `lbutton_captured`** ✅ ——
    行为**碰巧一致**。
  - **但**：`crates/rt-rat-scene/src/buttons.rs:905` 的条件是
    `if !self.active || suppressed || !self.lbutton_captured { return None; }` ——
    `suppressed` 同时代表 bit2 与 bit3。原版里 **bit2（键盘平滑插值）不影响
    `OnLButtonUp`**（`0x62093CA0` 只看 bit1）。⇒ **若 bit2 置位时会误吞点击提交**。
- **需验证**：`bit2` 的确切语义（`0x62093E10` 的 `test 0Ch` 把 bit2/bit3 并在一起，
  但 `0x62093D60` 只看 bit3）。**Rust 把两者合并成一个 `suppressed` 是有损的**：
  应拆成 `suppress_move: bool`（bit2|bit3）与 `forbid_release: bool`（仅 bit3）两个参数。

### DIF-S2-3a-018 · `.sb` 禁用态可点击判据 `flags & 0x100`

- **判定状态**：✅ **一致**
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x62093050`（`sub_62093050`，40 B，按钮调度）
  - 关键汇编：
    ```asm
    sub_62093050 proc near
        mov     eax, [esp+arg_0]
        mov     ecx, [eax+18h]        ; obj->res（资源指针）
        test    ecx, ecx
        jnz     short loc_62093071
        mov     ecx, [eax+4]          ; obj->state
        and     ecx, 0FFFFFFEDh       ; 清 bit1|bit4（0xED = ~(0x02|0x10)）
        test    cl, 4                 ; ★ bit2
        mov     [eax+4], ecx
        jz      short loc_6209306D
        mov     eax, [eax+14h]        ; ★ bit2 ⇒ 返回 +0x14（禁用态对象）
        retn
    loc_6209306D:
        mov     eax, [eax+0Ch]        ; 否则返回 +0x0C（普通对象）
        retn
    loc_62093071:
        mov     edx, [ecx+8]          ; ★ res->flags
        test    dh, 1                 ; ★ dh & 1 = flags & 0x100
        mov     edx, [eax+4]
        jz      short loc_6209308B
        or      edx, 10h              ; ★ flags&0x100 ⇒ 置 bit4
        test    dl, 2                 ; bit1
        mov     [eax+4], edx
        jz      short loc_6209309A
        mov     eax, [eax+10h]        ; ★ bit1 ⇒ 返回 +0x10（Focus 对象）
        retn
    ```
  - 偏移：`test dh, 1` == `flags & 0x100`（`dh` = 高字节 bit8）。✅ 与任务书一致。
- **Rust 现状**：`crates/rt-rat-scene/src/buttons.rs:377-380`（`notify_flags` 注释
  明确写「对应 `sub_62093050` 中 `v1->flags & 0x100`，如 `pxbtn01b.tan`」）、
  `:434-437`（`click_sound_index` 用 `NOTIFY_CLICK_SOUND_1/2`）
- **行为差异摘要**：原版 `flags & 0x100` 决定 `.sb` 禁用态是否仍响应点击（置 bit4）；
  Rust 用 `notify_flags` 的对应位 + `%sb` 分支建模。**✅ 一致。**

---

## 六、F 组 · 未解项

### DIF-S2-3a-019 · `sub_62099110`–`sub_620994B0` —— **★ 原判「D3DX8 library」是错的：这是本作自己的纹理像素解码器（business）**

> **✅ 2026-12-09 三重取证定论（B156）。结论与原文相反，原文的「倾向判 library」被推翻。**

- **判定状态**：~~❓ 存疑（倾向 D3DX8 library）~~ → **✅ 一致（business；Rust `fmt-image` 已有等价覆盖）**
- **性质定论：这 6 个函数是 `Iks2DGrp` 自己的纹理解码器族，不是 D3DX8 库代码。**

  **(1) ★★★ 决定性证据：唯一调用者 `sub_62098890` 按本作纹理 magic（FourCC）分派**
  ```asm
  ; sub_62098890（纹理解码主循环，738 B）
  0x620988A8  mov eax, [ebp+7Ch]          ; ★ 格式标识 = this+0x7C
  0x620988AB  cmp eax, 20323354h          ; ★ "T32 "（0x54 0x32 0x33 0x20 小端）
  0x620988B5  jnz short loc_620988BF
  ...
  0x62098951  cmp ecx, 20323354h          ; "T32 "
  0x62098957  jz  loc_62098A95
  0x6209895D  cmp ecx, 34343434h          ; ★ "4444"
  0x62098963  jz  loc_62098A05
  0x62098969  cmp ecx, 35353531h          ; ★ "1555"
  0x6209896F  jnz loc_62098C06            ; 其它 ⇒ 直接返回错误
  ```
  **`0x20323354 = "T32 "`、`0x34343434 = "4444"`、`0x35353531 = "1555"`** ——
  这三个串正是**本作纹理文件头 magic**，与 Rust `crates/fmt-image/src/header.rs:10` 记录的
  `0x00 char[4] magic "T32 " | "4444" | "1555" | "TBM "` **逐字节相同**。

  **(2) Ghidra 第二意见（独立反编译器，逐分支确认同一结论）**
  ```c
  int __thiscall FUN_62098890(void *this, uint param_1, uint *param_2, int *param_3)
  {
    if (*(int *)((int)this + 0x7c) == 0x20323354) {   // "T32 "
      uVar5 = param_2[2] << 2;                        // 32bpp：跨度 = 宽 << 2
      param_2 = param_2 + 4;
    } else {
      uVar5 = (int)*puVar4 * 2 + 3U & 0xfffffffc;     // 16bpp：跨度按 2B/px 并对齐 4
      ...
    }
    ...
    if (iVar2 == 0x20323354) { uVar7 = puVar3[2]; ... } // T32 分支
  ```
  Ghidra 给出的 `this+0x7c == 0x20323354` 与 IDA 汇编**完全一致**，且它独立识别出
  「32bpp 走 `<<2`、16bpp 走 `*2` 再 4 对齐」的跨度计算 —— **这是纹理逐行解码，不是 D3DX 通用像素处理**。

  **(3) 6 个叶函数的**签名完全一致**（7 个参数 `arg_0..arg_1C`），是同一「解码器 ABI」**
  | EA | 大小 | 角色 | 分支归属 |
  |---|---:|---|---|
  | `0x62099110` | 113 B | 32bpp 掩码拷贝（源/目标步长 4，`and eax,esi`） | `T32 ` 路径（`0x62098B23`） |
  | `0x62099190` | 117 B | 16bpp 掩码拷贝（源/目标步长 2，`and eax,esi`） | `4444`（`0x62098A8B`）与 `1555`（`0x620989FB`） |
  | `0x62099210` | 213 B | `4444` → 32bpp 展开（无掩码） | `4444` 路径（`0x62098BC9`） |
  | `0x620992F0` | 224 B | `4444` → 32bpp 展开（带掩码 `and ebx,esi`） | `4444` 路径（`0x62098BFE`） |
  | `0x620993D0` | 213 B | `1555` → 32bpp 展开 | `1555` 路径（`0x62098B65`） |
  | `0x620994B0` | 224 B | `1555` → 32bpp 展开（变体） | `1555` 路径（`0x62098B9E`） |

  **`1555` → 8888 展开的位运算（`0x620993D0`，逐条核对）**：
  ```asm
  0x620993E8  mov ax,[ecx]     ; 读 16 位源像素
  0x620993EE  and eax,0FFFFh
  0x620993FA  and ebx,0FFFF8000h   ; A 位（bit15）
  0x62099400  and ebp,7C00h        ; ★ R：bit10-14（5 位）
  0x62099406  shl ebx,7            ; A → bit22
  0x6209940D  shl ebx,3
  0x62099410  and ebp,3E0h         ; ★ G：bit5-9（5 位）
  0x62099416  and eax,1Fh          ; ★ B：bit0-4（5 位）
  0x6209941B  shl ebx,3 / or ebx,ebp
  0x62099420  shl ebx,3 / or ebx,eax  ; → 0xAARRGGBB
  ```
  ⇒ **`1555` = A1R5G5B5**（A=bit15, R=bit10-14, G=bit5-9, B=bit0-4），
  展开成 `AARRGGBB` —— 与 Rust `PixelFormat::Argb1555`
  （`d[0]=(v>>10)&0x1F→R`、`d[1]=(v>>5)&0x1F→G`、`d[2]=v&0x1F→B`）**位段完全一致**。
  `4444` 分支同理（`62099210`：`and 0FFFFF000h` / `and 0F00h` / `and 0F0h` / `and 0Fh`，
  四次 `<<4` 交错展开 4 个 4 位段）= **ARGB4444**，与 Rust `PixelFormat::Argb4444` 一致。

- **Rust 现状**：
  - `crates/fmt-image/src/header.rs:10-20`：`ImageKind::T32 / T32_4444 / T32_1555 / Tbm`
    与 FourCC magic 解析 —— 对应原版 `this+0x7C` 的分派键。
  - `crates/fmt-image/src/pixels.rs:159-225`（`convert_row`）：
    `Bgra8888`（T32）/ `Argb4444`（`4444`）/ `Argb1555`（`1555`）三个分支
    —— 对应原版这 6 个叶函数。**语义等价。**
- **行为差异摘要**：**✅ 一致。**
  - 原版：纹理加载器 `sub_62098890` 读 `this+0x7C` 的 FourCC，
    按 `T32 `/`4444`/`1555` 分派到 6 个专用叶函数，做「拷贝 + 掩码 + 16→32 位展开」。
  - Rust：`PixelFormat` 枚举 + `convert_row` 的 match 分支做同一件事。
  - **结构不同（虚表/函数族 vs 枚举/match）但逐像素结果相同**，玩家不可观测。
  - **★ 需要修正的上游结论**：原文说「属 D3DX8 像素处理库，不是业务子系统」——
    **这是误判**。判据是 `this+0x7C` 存的是**本作自己的纹理 magic**，
    且这三个 magic 只有本作使用（D3DX 不认识 `"T32 "`）。**应归类为 business。**
  - **对建档口径的影响**：这 6 个函数（+ `sub_62098FC0` 330 B、`sub_620995C0` 257 B）
    在 `functions.master.json` 里若被标成 `library`，属**误剔**，
    建议 lead 在合并台账时把 `0x62099110..0x620994B0` 与 `0x62098890`/`0x62098FC0` 改判 `business`
    （不影响移植结论 —— Rust 已覆盖，只影响业务函数统计口径）。

> **★ 本条方法论教训**：「连号 + 在 `.rdata` 转换器区段」被当成「同属 D3DX8」的证据，
> 这是**用地址邻近推语义归属** —— 本项目已因此错过多次（见技能 §6.2 规范 1「地址相邻 ≠ 语义相邻」）。
> 正确判据是**读调用者的分派键**：`this+0x7C` 存的是本作 magic ⇒ 业务代码。
> 对一个「疑似库」的函数族，**看谁调它、用什么键分派**，比看它长什么样可靠得多。

### DIF-S2-3a-020 · `0x620B9EAE` 三 IID `QueryInterface` 已实证（返回 `E_NOINTERFACE`）

- **判定状态**：✅ **一致**（判定为 library，Rust 无 COM）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x620B9EAE`（88 B，`.rdata:off_62110ED0`）
  - 关键汇编：
    ```asm
    sub_620B9EAE proc near
        mov     eax, [ebp+arg_8]
        and     dword ptr [eax], 0    ; ★ *ppv = NULL
        mov     esi, [ebp+arg_4]      ; ★ riid
        push    4
        pop     ecx                   ; 比较 4 dword = 16 B = sizeof(IID)
        mov     edi, offset dword_62115B68
        repe cmpsd                    ; ★ 比对 IID #1
        jz      short loc_620B9EEC
        mov     edi, offset dword_621117B8   ; IID #2
        repe cmpsd
        jz      short loc_620B9EEC
        mov     edi, offset dword_62111798   ; IID #3
        repe cmpsd
        jnz     short loc_620B9EFB
    loc_620B9EEC:
        mov     ecx, [ebp+arg_0]
        mov     [eax], ecx            ; *ppv = this
        mov     eax, [ecx]
        push    ecx
        call    dword ptr [eax+4]     ; ★ AddRef (vtable slot 1)
        xor     eax, eax              ; S_OK
        jmp     short loc_620B9F00
    loc_620B9EFB:
        mov     eax, 80004002h        ; ★ E_NOINTERFACE
        retn
    ```
  - **实测**：三个 IID 全部命中时返回 `S_OK` + `AddRef`；否则返回 `0x80004002`
    （`E_NOINTERFACE`，**不是**任务书写的「三 IID 都返回 E_NOINTERFACE」）。
    任务书 F-20「返回 `E_NOINTERFACE`」应理解为「**不匹配时**返回」。
- **Rust 现状**：无 COM/DirectShow 实现（`crates/rt-gfx` 用 wgpu）。
- **行为差异摘要**：原版是一个最小 `IUnknown` 实现（3 个 IID 白名单）；
  Rust 无 COM 层。**判定：合理简化**（本作是 2D 游戏，不走 DirectShow 播放路径）。
  **✅ 一致。**

### DIF-S2-3a-021 · `0x620E02C8` 的 alpha 乘 `63.0` —— **已定：不是 bug，是 `D3DFMT_L6V5U5` 的 U 通道**

> **✅ 2026-12-09 关闭（B156）。原文说「需要确认 `+0x1068` 的 D3D 格式枚举」——
> 现已通过工厂分派实证：`0x620E02C8` 是 `D3DFMT_L6V5U5`（格式码 61）的打包器，
> 乘 `63.0` 的那个分量是 **U**（第 3 通道），不是 alpha。**

- **判定状态**：~~❓ 存疑（疑似原版缺陷）~~ → **✅ 一致（合理简化；**不是**原版 bug，Rust 无对应通路亦正确）**
- **原版实证**：

  **(1) 工厂分派定格式：`0x620E02C8` = `D3DFMT_L6V5U5`（case 61）**
  ```asm
  ; 工厂 0x620E3505，分派键 = *(描述符+4) = D3DFORMAT
  0x620E38F4  sub eax, 3Fh            ; 0x3F = 63
  0x620E38F7  jz  loc_620E39BC        ; 63 → case 63 = Q8W8V8U8
  0x620E38FD  dec eax / jz loc_620E3992 ; 64 → V16U16
  0x620E3904  dec eax / jz short loc_620E3968 ; 65 → W11V11U10
  0x620E3907  dec eax / dec eax / jz loc_620E393E ; 67 → A2W10V10U10
  ; ——case 61 走独立比较链——
  0x620E38CA  push 106Ch / call sub_6209E7B0
  0x620E38DC  mov [ebp+var_4], 14h    ; 内部类型号 0x14 = 20
  0x620E38EA  call sub_620E2E64       ; ★ case 61 的构造器
  ```
  构造器 `0x620E2E64` → `0x620E2E80` 安装 vtable **`0x62112A88`** = 本文件 DIF-003
  40 组虚表清单里的 **#23 `62112A88`: `620E2E80 620E19CE 620E03CD 620DEF24`**。
  而 **`0x620E02C8` 正是 `62112A78` 组（#22）的 `+0x08` slot**，其构造器 `0x620E2E27`
  对应 **case 61**（`0x620E37CE..0x620E37EE`，`mov [ebp+var_4],13h`）。

  ⇒ **`0x620E02C8` 的目标格式 = `D3DFMT_L6V5U5`（`D3DFORMAT` 值 61）。**
  `L6V5U5` = **16 位有符号凹凸贴图格式**：`L:6 | V:5 | U:5`。

  **(2) 三通道落位与 `63.0` 的唯一解释**
  ```asm
  0x620E0342  fld dword ptr [esi+eax]        ; f0（第 1 通道）× flt_621128C4 = 16.0
  0x620E0355  fistp [ebp+var_14]             ; → ecx
  0x620E035B  fld dword ptr [esi+eax+4]      ; f1（第 2 通道）× 16.0
  0x620E0371  fistp [ebp+var_18]             ; → eax
  0x620E0377  fld dword ptr [esi+edi+0Ch]    ; ★ f3（第 4 分量）
  0x620E037E  fmul ds:flt_621128A4           ; ★ × 63.0
  0x620E038D  fistp [ebp+var_1C]             ; → edi
  0x620E0393  and eax, 1Fh                   ; f1 → 5 位
  0x620E0396  shl edi, 5                     ; f3 << 5
  0x620E0399  or  eax, edi                   ; 高 11 位 = f3<<5 | f1
  0x620E039B  shl eax, 5                     ; 再 <<5
  0x620E039E  and ecx, 1Fh                   ; f0 → 5 位
  0x620E03A1  or  eax, ecx
  0x620E03A3  mov [edx], ax                  ; 16 位
  ```
  ⇒ 位域：**`f0 → bit0..4`（5 位）、`f1 → bit5..9`（5 位）、`f3 → bit10..15`（6 位）**。

  | 通道 | 位宽 | 乘数 | 常量地址 | 对应 `L6V5U5` 字段 |
  |---|---:|---:|---|---|
  | 源 `+0x00` | 5 | `× 16.0` | `flt_621128C4` (`0x41800000`) | **U** |
  | 源 `+0x04` | 5 | `× 16.0` | `flt_621128C4` | **V** |
  | 源 `+0x0C` | **6** | **`× 63.0`** | `flt_621128A4` (`0x427C0000`) | **L**（亮度/高度） |

  **⇒ `63.0` 完全正确，不是笔误。**
  `D3DFMT_L6V5U5` 的 L 段就是 **6 位（`0..63`）**，`63.0` 正是 6 位满量程。
  原文的困惑来自「`+0x0C` 在 RGB 语境里是 alpha，alpha 该乘 `15.0`」这个**错误前提** ——
  但本函数根本不是 ARGB 格式，`+0x0C` 在 D3DX 的 `L6V5U5` 输入约定里是 **L 分量**。

  **(3) 交叉验证：同一组的 unpack 侧 `0x620E191D`（case 61 的 slot2）**
  ```asm
  0x620E1954  mov bl,[eax] / shl bl,3 / sar bl,3     ; ★ 有符号取 bit0-4（U，5 位）
  0x620E1990  shr cx,0Ah                              ; ★ 取 bit10 以上
  0x620E199C  fild / fmul ds:flt_621128D4             ; ★ × 0.0158730167 = 1/63
  0x620E19A7  fstp dword ptr [edx-4]                  ; ← 写第 4 分量
  ```
  **unpack 侧对第 4 分量乘 `1/63`（`flt_621128D4 = 0.01587301678955555`，
  实测 `1/值 = 62.99999636`），与 pack 侧 `×63.0` 构成完美的可逆对。**
  ⇒ **`63` 是被双向确认的常量，不可能是笔误。**
  （另：`shl bl,3 / sar bl,3` 是**有符号截断**，正说明 U/V 是**有符号**分量 ——
   与 `L6V5U5` 作为凹凸贴图格式的定义一致。）

  **(4) 为什么 `×16.0` 配 `and 1Fh`（5 位）看起来「丢 1 位」—— 也是对的**
  `16.0` 而非 `31.0`：`L6V5U5` 的 U/V 是**有符号 5 位**（`-16..15`），
  值域跨度 = 32 = `2^5`，故归一化乘数取 `16.0`（`[-1,1] → [-16,16)`），
  再 `and 1Fh` 取低 5 位 = 有符号补码表示。**逻辑自洽，无精度缺陷。**

- **Rust 现状**：`crates/fmt-image/src/pixels.rs` 无 `L6V5U5` 变体（`PixelFormat` 5 个变体里没有它）。
  `:188-196` 的 `Argb1555` 分支与 `0x620E02C8` **没有关系** ——
  `1555` 纹理走的是 `0x620993D0`/`0x620994B0`（见 DIF-019），不是这个 packer。
- **行为差异摘要**：**✅ 一致（合理简化）。**
  - `0x620E02C8` 是 **D3DX8 的 `D3DFMT_L6V5U5` 通路**，用于**凹凸/法线贴图**（`U/V/L` 有符号向量）。
  - **本作资源不使用该格式**：Rust `ImageKind` 只有 `T32 `/`4444`/`1555`/`TBM ` 四种 magic
    （`crates/fmt-image/src/header.rs:10`），**没有 L6V5U5 类型的纹理文件**。
  - ⇒ **Rust 不实现 `L6V5U5` 打包器是正确的**，玩家不可观测。
  - **★ 撤销原文的「疑似原版缺陷」猜测**：`63.0` 是正确的 6 位满量程，且被 unpack 侧
    `1/63` 双向确认。**不需要记为「原版缺陷」，也不需要「Rust 不复刻」。**

> **★ 原条目 `and 1Fh` 两个、`shl 5` 两处的困惑来源**：
> 原文按「ARGB1555 应该是 3×5+1」去套，但实际是 **5+5+6 = 16**（`L6V5U5`），
> 所以最后一段是 6 位、不是 1 位 alpha。**没有第三条 `and 1Fh` 是因为第三段是 6 位**
> （用 `shl edi,5` 直接进入高位，不掩码 —— 已在 `0x620E0396` 核实）。
> 这与 DIF-004 里 `0x620DF471`（真 `X1R5G5B5`，三条都 5 位）形成鲜明对照：
> **同样是 16 位输出，段宽分配不同 = 不同 D3DFORMAT。**

### DIF-S2-3a-022 · 字体排版：原版走 GDI `CreateFontA`+`GetObjectA`，Rust 走 TTF 光栅化

- **判定状态**：⚠️ **差异**（字体来源完全不同，但这是有意的架构替换）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x6208A1E0`（`?SetFontSmooth@CGMan@@QAEXH@Z`，93 B）
    → `0x62084EA0`（`sub_62084EA0`）
  - 关键汇编：
    ```asm
    ?SetFontSmooth@CGMan@@QAEXH@Z proc near
        call    ds:__imp_EnterCriticalSection
        mov     ecx, dword_621230E8      ; ★ 全局字体对象
        push    [esp+10h+arg_0]
        call    sub_62084EA0
        call    ds:__imp_LeaveCriticalSection

    sub_62084EA0 proc near
        test    [ebp+4], al              ; 标志位
        mov     eax, [ebp+38h]
        mov     eax, [eax+8]             ; 当前平滑档
        cmp     edx, eax
        jz      loc_62084FC4             ; ★ 值未变 ⇒ 整个函数跳过
        mov     ecx, [ebp+38h]
        mov     eax, [ecx]               ; ★ HFONT
        lea     edx, [esp+0C4h+pv]
        push    edx                      ; pv
        push    3Ch                      ; c = 0x3C = sizeof(LOGFONTA)
        push    eax                      ; h（HFONT）
        call    ds:__imp_GetObjectA      ; ★ 取 LOGFONTA
        mov     al, [esp+0C4h+var_AD]    ; ★ LOGFONTA.lfQuality
        ...
        rep movsd                        ; 复制 0x15 dword
        mov     ecx, 16h
    ```
  - **实测结论**：原版字体 = **GDI `HFONT` + `LOGFONTA`**，
    「平滑」（smooth）通过改 `lfQuality`（`CLEARTYPE_QUALITY` /
    `ANTIALIASED_QUALITY` / `NONANTIALIASED_QUALITY`）实现。
    `GetObjectA(hfont, 0x3C, &logfont)` 的 `0x3C` = `sizeof(LOGFONTA)` ✅。
  - `CGMan::CreateTextObj`（`0x6208A020`，271 B）、`CGMan::ResetText`（`0x6208A130`，162 B）、
    `CGMan::SetFont`（`0x6208A360`，185 B）都围绕这个 `dword_621230E8` 全局字体。
- **Rust 现状**：
  - `crates/fmt-font/src/font.rs:1-9`（模块文档：「系统 TTF 光栅化 —— 与原版
    `CreateFontA` 等价的字形来源」，`CreateFontA(cHeight = -20, ...)` @`0x40EE0C`）
  - `crates/fmt-font/src/font.rs:160-172`（`GlyphSource::load` 按 `cell_height` 标定）
  - `crates/fmt-font/src/font.rs:258-267`（`rasterize` / `rasterize_supersampled`）
  - `crates/fmt-font/src/render.rs:51-76`（`Canvas::blend`，coverage 作为 alpha）
- **行为差异摘要**：
  - **原版**：GDI `HFONT` 光栅化，`lfQuality` 控制平滑档；字形位图由 GDI 直接产出，
    `SetFontSmooth(0/1)` 切 `NONANTIALIASED` / `ANTIALIASED`。
  - **Rust**：系统 TTF 用 `ab_glyph`（或同类）自行光栅化，`cell_height` 标定到
    原版 `-20`，用 `coverage` 做 alpha 混合；**没有「平滑开关」**（始终抗锯齿）。
  - **可观测差异**：`SetFontSmooth(0)`（关闭平滑，部分 UI 需要像素级锐利字）
    在 Rust 里**无法表达** ⇒ 若原版某处关平滑后有清晰的点阵字效果，Rust 会是模糊的。
  - **需验证**：`crates/fmt-font` 是否有 `smooth` 开关的等价物（本批 grep
    `smooth|Smooth` 在 `render.rs` 只命中 `blend` 注释，`font.rs` 无）。
  - **判定**：⚠️ 差异，**但属已知的架构替换**（用 TTF 替代 GDI）。
    若真机截图发现文字比原版模糊/锐利不一致，需补一个「关平滑 = 阈值化 coverage」的开关。

---

## 七、汇总与优先级建议

### 7.1 需 Maintainer 立刻处理的（可观测行为）

| 优先级 | 差异单 | 问题 | 玩家可观测症状 |
|---|---|---|---|
| **P0** | DIF-S2-3a-008 | ADV 路径未接 `additive` | **所有黑底光效图（`pfeff01..06.tbm`/`pteff01.prm`）画成黑块** |
| **P0** | DIF-S2-3a-017 | `suppressed` 把 bit2/bit3 合并 | 键盘平滑移动期间点击被误吞 |
| **P1** | DIF-S2-3a-009 | Z 序降级为 5 档分桶 | 同档多 `.rat` 叠加时前后关系可能与原版相反 |
| **P1** | DIF-S2-3a-001/003 | 无 luma/L8 通路 | 若存在 L8 类 `.t32` 会解成错误颜色 |
| **P2** | DIF-S2-3a-022 | 无字体平滑开关 | 部分 UI 文字比原版模糊 |

### 7.2 任务书前提的修正（务必回写上游文档）

1. `0x620DF471` = **X1R5G5B5**（`D3DFORMAT` case 24，三通道全乘 `31.0`）；
   真正的 **R5G6B5 是 `0x620DF370`**（case 23，`×63.0` + `<<6`）
2. **★ 2026-12-09 更正（B156）**：`0x620E02C8` **不是** `A1R5G5B5`，是
   **`D3DFMT_L6V5U5`（`D3DFORMAT` 值 61）** —— 段宽 `5|5|6`，第 3 段 6 位乘 `63.0` 是**正确的**。
   真正的 `A1R5G5B5`（case 25）打包器是 **`0x620DF572`**。
   详见 DIF-S2-3a-021（原「疑似原版缺陷」结论已撤销）。
3. `0x620E1062` 是 **unpack**（16 位 → float4，`×1/31`），与 `0x620E06E8`（pack）**方向相反**；
   **★ 2026-12-09 补充**：`0x620E1062` 是 case 24（`X1R5G5B5`）的 unpack slot；
   `0x620E06E8` 是 case 65（`W11V11U10`）的 pack slot —— **两者其实不是同一格式的 pack/unpack 对**，
   而是「跨格式的 unpack/pack」，原文「方向相反」的说法需按此精确化。
4. Iks2DGrp 的 BT.601 常量在 **`0x621116D8/DC/E0`**，不在 EXE 的 `0x4D6A34/38/3C`；
   luma 的 `+table[idx]` 在 `descriptor[+0x40] != 0` 时是**真 4×4 Bayer 抖动**
   （`0x6211FE68`，`(n+0.5)/16`），关抖动时才是纯 `+0.5`（`0x6211FDE8`）
   → **任务书 A-7「抖动/gamma 查表项」方向对**（我第一版判「只是舍入」是错的，见 DIF-002 自我纠错）
   **★ 2026-12-09 补充**：这组权重（R=`0.2125`@`+0x00`、G=`0.7154`@`+0x04`、B=`0.0721`@`+0x08`）
   **同时也是 DIF-S2-3a-004 的决定性证据** —— 它唯一确定了转换器族 `float` 分量的语义序为 **R,G,B,A**。
5. 像素转换器虚表族是 **31 组**（`.rdata 0x62112884..0x62112B0C`），不是「10 个 `off_4D740C`」
6. 六档池块数应为 **1024/4096/1536/4096/128/64**，任务书每个都少 1
7. 像素转换器虚表族是 **40 组**（`.rdata 0x62112884..0x62112B98`），不是「10 个 `off_4D740C`」
   （第 5 条已被第 7 条取代；保留作演进记录）
8. D3DRS：`SRCBLEND=0x13`、`DESTBLEND=0x14`、`ZENABLE=7`、`ZWRITEENABLE=0x0E`
   （任务书的 `9/0x16/0x1D/0x89` 是错误对照）
9. `bit3` 是**整个鼠标输入抑制**总开关（`test ...,0Ch` 同时含 bit2），不只是「禁止释放捕获」
10. **★ 2026-12-09 新增（B156）**：转换器工厂 **`0x620E3505` 按 `*(描述符+4)` = `D3DFORMAT` 枚举分派**。
    这是本文件后续所有「某转换器是什么格式」问题的**权威判据**，一览表见 DIF-S2-3a-004。
    **凡是问「这个 `0x620Dxxxx`/`0x620Exxxx` 打包器对应什么像素格式」，查那张表即可，不必再猜位宽。**
11. **★ 2026-12-09 新增（B156）**：`sub_62099110`–`sub_620994B0` 族（含 `0x62098890`/`0x62098FC0`）
    **是本作自己的纹理解码器（business），不是 D3DX8 库代码**。
    判据：`sub_62098890` 按 `this+0x7C` 分派 `"T32 "`/`"4444"`/`"1555"` —— **本作纹理 magic**。
    见 DIF-S2-3a-019。**若 `functions.master.json` 把它们标成 `library`，属误剔，建议改判 `business`。**

### 7.3 本批未覆盖（留待 S2-3b / S2-4）

- `0x004AF53C`/`0x004AF32C`/`0x4D6A34` 等 **EXE 侧**像素常量（属 S2-1）
  → **★ 2026-12-09（B156）**：`0x004AF53C`/`0x004AF32C` 已 `pefile` 逐节确认落在
  `GA_chs.exe` 的 `.text`（`00401000-004D3000`），**DIF-S2-3a-006 已改判 `✅ 域外`**。
  仍需 S2-1 侧核对的是这两条 EXE 地址的**实际格式语义**（不在 S2-3a 结论内）。
- Iks3DGrp 的 `off_4D740C..0x4D74DC` 虚表（属 S2-4）
- ~~`CGMan::Init`/`InvalidateDevice`/`ValidateDevice`（bit31 语义，DIF-S2-3a-010）~~
  → **✅ 已在本轮读完**（`0x620884C0` / `0x62088820` / `0x62088910`）。
  bit31 = 「Init 成功且未 Release」；写侧仅 `0x620885E6` 置位、`0x620886C5` 清位。
- ~~`0x62099110`–`0x620994B0` 逐函数精读（DIF-S2-3a-019）~~
  → **✅ 已在本轮读完 6 个叶函数**（`0x62099110`/`0x62099190`/`0x62099210`/
  `0x620992F0`/`0x620993D0`/`0x620994B0`）+ 分派者 `0x62098890`（IDA + Ghidra 双引擎）。
- `CMem` 真实实现（6 B 跳转桩的 `jmp` 目标，DIF-S2-3a-015）
  → 该缺口已由 `S2B-1` §10 从 `IksBase` 构造函数体侧闭环（`sizeof(CMem) = 0x14`），
  无需再跟 `jmp`。**本轮复核成立。**

### 7.4 本轮（B156）新增的可复用取证手法

| 手法 | 怎么做 | 解决什么 |
|---|---|---|
| **工厂分派表法** | 找「按格式码 switch 到一堆 `0x620Dxxxx` 构造器」的函数，把 `case` 值对照 `D3DFORMAT` 枚举 | 一次性确定整个转换器族的**格式语义**，不必逐个猜位宽 |
| **写侧穷举法** | 位标志语义不明时，先 `grep` 「该位 & 该偏移」的全部 `or`/`and`，再读使用侧 | `bit31` 语义（DIF-010）—— 只读使用侧永远读不出 |
| **分派键溯源法** | 判「疑似库函数族」时，读**调用者的分派键**，看它是不是本作自定义 magic | DIF-019 推翻「D3DX8 library」误判 |
| **pack/unpack 互逆校验** | pack 乘 `63.0`、unpack 乘 `1/63` ⇒ 常量被双向确认，不可能是笔误 | DIF-021 撤销「原版 bug」猜测 |
| **BT.601 权重反推分量序** | `0.2125/0.7154/0.0721` 与源偏移的配对唯一确定 R/G/B | DIF-004（比真机截图更硬的证据） |

---

## 附录 · 取证脚本说明

**脚本目录说明**：本轮脚本**没有**留在 `reverse/` 下，符合任务书红线。
因 `_tmp/` 曾被其他代理（`s2-app`）误删，我把脚本写在仓库根的
`docs/re_map/03-stage2_diffs/_tmp_s22d_*.py`（`_tmp/` 之外的独立前缀，避免再被当成别人的目录清掉），
**收尾后已全部删除**。本文档中的**全部汇编与常量数据均已在删除前后各验证一次**，结论不受影响。

关键复现命令（读取常量真值）：

```python
import pefile, struct
pe = pefile.PE(r'D:\ga\Iks2DGrp.dll', fast_load=True)
IB = 0x62080000
def f(va): return struct.unpack('<f', pe.get_data(va-IB, 4))[0]

print(f(0x621116D8))   # 0.212500006   ← R 权重
print(f(0x621116DC))   # 0.715399981   ← G 权重
print(f(0x621116E0))   # 0.0720999986  ← B 权重
print(f(0x62111B1C))   # 255.0         ← luma ×255
print(f(0x62110BB8))   # 0.003921568859368563 = 1/255
print(f(0x621128A4))   # 63.0          ← R5G6B5 的 G
print(f(0x621128A8))   # 31.0          ← 5 位的通道
print(f(0x621128C4))   # 16.0          ← 4 位的通道
print(f(0x621128C8))   # 32768.0
print(f(0x621128CC))   # 1024.0
print(f(0x621128D0))   # 512.0
print(f(0x621128D8))   # 0.032258063554763794 = 1/31
# 抖动表 A（真 4×4 Bayer）：6711FE68
print([f(0x6211FE68 + k*4) for k in range(28)])
# 抖动表 B（全 0.5）：6211FDE8
print([f(0x6211FDE8 + k*4) for k in range(28)])
```
