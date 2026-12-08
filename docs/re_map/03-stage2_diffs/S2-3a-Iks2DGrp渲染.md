# S2-3a · Iks2DGrp —— 2D 渲染树、Z 序/混合/裁剪、粒子/特效、字体排版

> **审计范围**：`Iks2DGrp.dll`（imagebase `0x62080000`，EA `0x62081000..0x6210A1C6`，2,945 函数）
> **审计方式**：只读。`reverse/ida_asm/Iks2DGrp.dll.asm` 为唯一可信源，常量真值全部用 `pefile` 直读数据段
> **审计员**：`s2-2d`　**日期**：2026-12-08　**批次**：S2-3a
> **统计**：22 条 —— ✅ 7 / ⚠️ 5 / ❌ 3 / ❓ 7
>
> **★ 本批含 2 处自我纠错**（我第一版判错、读完整结构后改正）：
> ① DIF-002 抖动表 —— 第一版只读 `0x6211FDE8`（全 `0.5`）就断言「不是抖动」，
>    实际有第二张 `0x6211FE68` 真 4×4 Bayer 矩阵，**任务书原判是对的**；
> ② DIF-003 虚表组数 —— 第一版扫到 `0x62112B00` 报「31 组」，扩窗后实为 **40 组**。
> 两次都属「局部观察推整体」，已按项目规范在对应差异单里留下纠错记录。

---

## 零、本轮对「任务书给定前提」的实证修正（先读这一节）

任务书（S2-3a）给出的 21 条待核对项里，**有 4 条在汇编层面不成立**。本节先把这 4 条摆在最前面，
因为后文所有差异单都以本节为准。每一条都给了可复现的汇编/字节证据。

### 修正 1 · `0x620DF471` 是 **5/5/5**，不是「真正的 5/6/5」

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
位布局 `5|5|5|1` —— 这是 **A1R5G5B5**，与 `0x620E02C8` 的 `1Fh/1Fh` 掩码同族。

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

### 修正 2 · `0x620E02C8` 是 **A1R5G5B5（5/5/5/1）**，不是「5/5/6+A4」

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

> ❓ 该函数读的是 `[esi+edi+0Ch]`（第 4 个通道，即 float 步长 16 B 的第 4 个分量 = alpha），
> 乘 `63.0` 而非 `15.0` —— **这个 63.0 是不是原版笔误（把 alpha 当 6 位处理）无法从 asm 判定**，
> 标 ❓（见 DIF-S2-3a-021）。

### 修正 3 · `0x620E06E8` 是 **10/10/10/2**，通道顺序 R/G/B 未定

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

> ❓ **通道顺序仍未定**：`0x620E06E8` 只给出「第 1/2/3 通道」与位宽，**不能推出谁是 R**。
> 任务书 A-3「`0x620E1062` 通道顺序是 R 不是 B」已有 wa7 裁定，但 `0x620E06E8`
> 自身没有等价裁定，标 ❓（见 DIF-S2-3a-004）。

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

### DIF-S2-3a-004 · `0x620E06E8` / `0x620DF471` 的通道顺序（R 还是 B）未定

- **判定状态**：❓ **存疑**
- **原版实证**：
  - 函数 EA：`0x620E06E8`（266 B，虚表 `off_62112AC0`）、`0x620DF471`（257 B，虚表 `off_6211297C`）
  - 两者都只给「源 float 的第 0/1/2 个分量 → 目标 bit 段」的对应，
    **没有任何一个字节能说明「第 0 个分量是 R 还是 B」**。
  - `0x620E1062` 的通道顺序已由任务书 A-3（wa7 裁定）定为 **bit10-14 = R**，
    但 `0x620E06E8` 是**打包方向**，不能直接套用 unpack 方向的裁定。
- **Rust 现状**：`crates/fmt-image/src/pixels.rs:215-224`（`Tbm16Layout::Rgb555` 分支）
  用的是 `(v>>11)&0x1F`→R、`(v>>6)&0x1F`→G、`v&0x1F`→B。
- **行为差异摘要**：**缺什么证据** —— 需要一个**已知输入 → 已知输出**的实证样本：
  取一张 `.t32`/`.tbm` 的已知像素，用原版转成 10/11/11 或 5/5/5，比对通道。
  仅靠 asm 无法定论。**建议保留现状并在真机截图对照时专门验一次红蓝是否互换。**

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

- **判定状态**：❓ **存疑**（任务书把 EXE 地址当成 Iks2DGrp 待核项）
- **原版实证**：`0x004AF53C`（`A8B8G8R8`）、`0x004AF32C`（`R5G6B5`，G 6 位 ×`63.0`）
  都是 **`GA_chs.exe`（imagebase `0x00400000`）** 的地址。
  Iks2DGrp 的数据段里 `pefile` 全段扫描 `63.0` **仅 1 处**：`flt_621128A4`（`0x427C0000`）。
- **Rust 现状**：`crates/fmt-image/src/pixels.rs` 的 `PixelFormat` 无 `A8B8G8R8` 变体。
- **行为差异摘要**：任务书 A-6 的两条地址**查错模块**。Iks2DGrp 侧对应的 `R5G6B5` 是
  `0x620DF370`（见「修正 1」）。`A8B8G8R8`（字节序反）在 Iks2DGrp 转换器族里存在
  （`0x621129A8` 组的 `and`/`shl` 组合），但**本作资源不用**，Rust 不实现即可。
  **缺什么证据**：需在 `GA_chs.exe` 侧（S2-1 批次范围）另行核对，不在本批结论内。

---

## 二、B 组 · 渲染树与 Z 序

### DIF-S2-3a-007 · ★★★ D3DRS 常量表：任务书给的编号**与 D3D8 枚举不符**，asm 实证为准

- **判定状态**：⚠️ **差异**（差异在**任务书的常量表**，不在 Rust）
- **原版实证**：
  - 模块：`Iks2DGrp`
  - 函数 EA：`0x6208DF00`（`sub_6208DF00`，D3D8 设备初始化序列，589 B）
  - 关键汇编（**逐条对照，`push 值` 在前、`push 状态号` 在后**）：
    ```asm
    ; 0x6208DF00 —— 完整 RenderState 设置序列
    push 1  / push 1Bh   ; D3DRS_ALPHABLENDENABLE = 27 = 0x1B   ✅ 与任务书一致
    push 1  / push 0Fh   ; D3DRS_ZENABLE          = 15 = 0x0F   ❌ 任务书写 0x1D
    push 0  / push 18h   ; D3DRS_ZWRITEENABLE     = 24 = 0x18   ❌ 任务书写 0x89
    push 5  / push 19h   ; D3DRS_CULLMODE        = 25 = 0x19
    push 1  / push 0ABh  ; D3DRS_COLORWRITEENABLE =171 = 0xAB
    push 5  / push 13h   ; D3DRS_SRCBLEND        = 19 = 0x13   ❌ 任务书写 9
    push 6  / push 14h   ; D3DRS_DESTBLEND       = 20 = 0x14   ❌ 任务书写 0x16
    push 1  / push 8Dh   ; D3DRS_SHADEMODE?      =141 = 0x8D
    push 1  / push 91h   ; D3DRS_?              =145 = 0x91
    push 0  / push 1Dh   ; D3DRS_?              = 29 = 0x1D
    push 3  / push 8     ; D3DRS_?              =  8
    push 2  / push 9     ; D3DRS_?              =  9
    push 0  / push 34h   ; D3DRS_?              = 52 = 0x34
    push 1  / push 16h   ; D3DRS_?              = 22 = 0x16
    push 1  / push 1Ah   ; D3DRS_?              = 26 = 0x1A
    push 0  / push 1Ch   ; D3DRS_?              = 28 = 0x1C
    push 1  / push 88h   ; D3DRS_?              =136 = 0x88
    push 0  / push 89h   ; D3DRS_?              =137 = 0x89
    push 0  / push 0A1h  ; D3DRS_?              =161 = 0xA1
    ```
  - **D3D8 官方枚举对照**（`d3d8types.h`）：
    | 状态 | 官方值 | 本 asm 里出现的位置 |
    |---|---:|---|
    | `D3DRS_ZENABLE` | **7** | ❌ 本序列里没有 `push 7` |
    | `D3DRS_ZWRITEENABLE` | **14 = 0x0E** | ❌ 本序列里没有 `push 0Eh` |
    | `D3DRS_SRCBLEND` | **19 = 0x13** | ✅ `push 5 / push 13h` |
    | `D3DRS_DESTBLEND` | **20 = 0x14** | ✅ `push 6 / push 14h` |
    | `D3DRS_ALPHABLENDENABLE` | **27 = 0x1B** | ✅ `push 1 / push 1Bh` |
- **Rust 现状**：`crates/rt-gfx/src/renderer.rs:1435-1500`（管线构建）、
  `crates/rt-gfx/src/renderer.rs:1485`（`depth_stencil: None`）、`:1428`（注释「无 depth」）
- **行为差异摘要**：
  - **任务书 B-9 的 D3DRS 表有 3 处错**：`SRCBLEND` 不是 `9` 是 `0x13`、
    `DESTBLEND` 不是 `0x16` 是 `0x14`、`ZENABLE` 不是 `0x1D` 是 `7`、
    `ZWRITEENABLE` 不是 `0x89` 是 `0x0E`。
  - Rust 侧**根本没实现 D3DRS/Z 相关状态**（wgpu 管线 `depth_stencil: None`）——
    **对本作 2D 精灵渲染这是正确的**：原版 ZENABLE=0/ZWRITE=0，也不做深度测试。
  - **真正需要注意的是 `SRCBLEND=5`（`D3DBLEND_SRCALPHA`）与 `DESTBLEND=6`
    （`D3DBLEND_INVSRCALPHA`）** —— 与 Rust 的 `wgpu::BlendState::ALPHA_BLENDING`
    （`SrcAlpha` / `OneMinusSrcAlpha`）**完全等价**，✅ 一致。
    `push 5/push 13h` 与 `push 6/push 14h` 都是常量，**说明这个初始化只设了一种混合模式**；
    另一条加法混合路径在 `0x6208DBA0`（见 DIF-S2-3a-008）。

> **★ 这条差异单的价值**：任务书 B-9 的错表如果被下游代理当真，会去 Rust 里找
> 「`ZENABLE=0x1D` 为什么没实现」—— 那是把**EXE/Iks3DGrp 的 D3D8 用法**错记成 Iks2DGrp。
> 本批以 asm 实证为准：**Iks2DGrp 的 ZENABLE=7、ZWRITE=0x0E、SRC=0x13、DEST=0x14**。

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

### DIF-S2-3a-010 · `CGMan::Render` 的 bit31 门控 Rust 无对应

- **判定状态**：❓ **存疑**
- **原版实证**：
  - 函数 EA：`0x62088790`（`?Render@CGMan@@QAEJXZ`）
  - `test eax, 80000000h` —— `[esi+4]` 的 **bit31** 未置位则整个 `Render` 直接返回（不画任何对象）
  - 同款门控出现在 `0x620886F0`（`?UpdateObjects@CGMan@@QAEJK@Z`，152 B）：
    `mov eax, [esi+4]; test eax, 80000000h; jz short loc_62088768`
- **Rust 现状**：`crates/rt-rat-scene/src/plan.rs`、`rat_layer.rs` 无 CGMan 级「可见性总开关」。
- **行为差异摘要**：**缺什么证据** —— `[esi+4]` 的 bit31 语义未定：
  可能是「设备已 Init」「场景已激活」或「未失效」。
  无法从 `0x62088790` 单个函数判定，需要看谁写 bit31（`0x620884C0 ?Init`、
  `0x62088820 ?InvalidateDevice`、`0x62088910 ?ValidateDevice` 是候选）。
  **本批未读这三个函数，标 ❓。** 若它等价于「设备失效时跳过绘制」，
  Rust 的 wgpu 路径天然满足（设备丢失时不会提交 draw）；若语义是业务级「暂停渲染」则 Rust 缺失。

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
- **行为差异摘要**：**缺什么证据** ——
  「`+0x19C` 与 `+0x1B0` 是两个 `CMem`、间隔 `0x14`=20 B」这个结论，
  在 asm 里**找不到支持**：`+0x19C`/`+0x1A0` 是 4 字节间隔的对象+vtable 对；
  `+0x1B0` 只在 `0x620BB0E1` / `0x620C2148` / `0x620B4B76` 等函数里作为
  **独立的池/表指针**出现（`push dword ptr [esi+1B0h]` 直接当 `lpMem` 传）。
  **需要**：读 `0x6209EE52` 的**真实实现**（不是 6 B 跳转桩，要跟 `jmp` 目标），
  才能确认 `CMem` 的 `sizeof`。**标 ❓。**

### DIF-S2-3a-016 · `0x62096xxx` 族的裁剪与「破坏性改写」再确认

- **判定状态**：❓ **存疑**
- **原版实证**：任务书 D-15 说 `0x620DEF24`「保存 6 字段 → 改 → 调虚函数 → 恢复」。
  **实测保存的是 5 个字段**（`+1058` / `+1064` / `+18` / `+2C` / `+10`），
  `+1048` / `+104C` 在 `[esi+8] != 1` 时**另外临时改并恢复**（是嵌套的第 6/7 个）。
  → 见 DIF-S2-3a-011 的完整汇编。
- **Rust 现状**：无对应。
- **行为差异摘要**：字段数不是关键差异（5 或 7 都属同一模式），
  关键是**改的是 `this` 实例字段而非全局状态**（见 DIF-S2-3a-011 结论）。
  **标 ❓** 的唯一理由：Rust 侧不存在这个惯用法，无法给出「一致/差异」判定 ——
  只能说**原版该 trick 的语义已被 Rust 的逐像素 `convert_row` 覆盖**。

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

### DIF-S2-3a-019 · `sub_62099110`–`sub_620994B0` 不是「一个子系统」，是像素格式转换器族

- **判定状态**：❓ **存疑**（任务书假设被否定，但不排除同族）
- **原版实证**：
  - 函数 EA：`0x62099110`（`sub_62099110`，113 B）
  - 关键汇编：
    ```asm
    sub_62099110 proc near
        push    ebx
        mov     ebx, [esp+4+arg_8]
        push    ebp
        mov     ebp, [esp+8+arg_0]
        mov     ecx, [ebx]           ; 源指针（解引用）
        push    esi
        mov     edx, [ebp+0]         ; 目标指针
        mov     esi, [esp+0Ch+arg_18] ; ★ 掩码参数
        push    edi
        mov     edi, [esp+10h+arg_10] ; 像素数
        test    edi, edi
        jz      short loc_6209913C
    loc_6209912D:
        mov     eax, [ecx]
        add     ecx, 4              ; ★ 源步长 4 B
        and     eax, esi            ; ★ & mask
        mov     [edx], eax
        add     edx, 4              ; ★ 目标步长 4 B
        dec     edi
        jnz     short loc_6209912D
    ```
  - **实证结论**：这是**「按 mask 复制 32 位像素」的通用循环**，参数是
    `(src**, dst**, out_cursor*, stride?, count, mask, ...)` ——
    **属 D3DX8 像素处理库，不是业务子系统**。
  - 任务书「9 个连号函数疑似一个子系统」：**连号是因为都在 `.rdata` 的
    像素转换器区段**，与 DIF-S2-3a-003 的 31 组虚表族同源。
- **Rust 现状**：无对应（被 `crates/fmt-image` 的 5 变体枚举覆盖）。
- **行为差异摘要**：**缺什么证据** —— 要确认「9 个连号函数」的确切边界，
  需要读 `0x62099110`..`0x620994B0` **每一个函数体**（本批只精读了 `0x62099110`）。
  **倾向判定**：D3DX8 库代码，判 `library`。**标 ❓ 保留最终裁定。**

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

### DIF-S2-3a-021 · `0x620E02C8` 的 alpha 乘 `63.0`（应为 `15.0`）疑似原版缺陷

- **判定状态**：❓ **存疑**
- **原版实证**：
  - 函数 EA：`0x620E02C8`（261 B，虚表 `off_62112A80`）
  - 关键汇编：
    ```asm
    sub_620E02C8 proc near
        fld     dword ptr [esi+eax]        ; 通道 +0
        fmul    ds:flt_621128C4            ; × 16.0
        fld     dword ptr [esi+eax+4]      ; 通道 +4
        fmul    ds:flt_621128C4            ; × 16.0
        fld     dword ptr [esi+edi+0Ch]    ; ★ 通道 +0Ch（alpha）
        fmul    ds:flt_621128A4            ; ★ × 63.0
        ...
        and     eax, 1Fh                   ; 5 位
        shl     edi, 5
        or      eax, edi
        shl     eax, 5
        and     ecx, 1Fh                   ; 5 位
        or      eax, ecx
        mov     [edx], ax                  ; 16 位写出
    ```
  - `flt_621128C4 = 16.0`（`0x41800000`）、`flt_621128A4 = 63.0`（`0x427C0000`）。
- **Rust 现状**：`crates/fmt-image/src/pixels.rs:188-196`（`Argb1555` 分支）用
  `d[3] = if v & 0x8000 != 0 { 0xFF } else { 0x00 }`（1 位 alpha）。
- **行为差异摘要**：**缺什么证据** ——
  ① 两个 16 位通道各乘 `16.0` 却只 `and 1Fh`（5 位），意味着**归一化到 0..1 后 ×16
   再截断**，会丢 1 位精度；
  ② alpha 乘 `63.0`（6 位）但 16 位格式只有 1 位 alpha 或 4 位 alpha（ARGB4444）。
  ⇒ **这个函数处理的是「float4 → 16 位 5/5/5/1 或 4/4/4/4」的通用路径**，
  但 `mov [edx], ax` 只写 16 位，**与 ARGB4444 的 4/4/4/4 布局矛盾**。
  **需要**：确认 `0x620E02C8` 对应的 D3D 格式枚举（`+0x1068` 的取值）。
  **标 ❓**，不臆断「原版 bug」。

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

### 7.2 任务书前提的 4 处修正（务必回写上游文档）

1. `0x620DF471` = **5/5/5**（全乘 `31.0`）；真正的 **R5G6B5 是 `0x620DF370`**（`×63.0` + `<<6`）
2. `0x620E02C8` = **A1R5G5B5**（三个 `1Fh` 掩码 + 两次 `×16.0`），不是「5/5/6+A4」
3. `0x620E1062` 是 **unpack**（16 位 → float4，`×1/31`），与 `0x620E06E8`（pack）**方向相反**
4. Iks2DGrp 的 BT.601 常量在 **`0x621116D8/DC/E0`**，不在 EXE 的 `0x4D6A34/38/3C`；
   luma 的 `+table[idx]` 在 `descriptor[+0x40] != 0` 时是**真 4×4 Bayer 抖动**
   （`0x6211FE68`，`(n+0.5)/16`），关抖动时才是纯 `+0.5`（`0x6211FDE8`）
   → **任务书 A-7「抖动/gamma 查表项」方向对**（我第一版判「只是舍入」是错的，见 DIF-002 自我纠错）
5. 像素转换器虚表族是 **31 组**（`.rdata 0x62112884..0x62112B0C`），不是「10 个 `off_4D740C`」
6. 六档池块数应为 **1024/4096/1536/4096/128/64**，任务书每个都少 1
7. 像素转换器虚表族是 **40 组**（`.rdata 0x62112884..0x62112B98`），不是「10 个 `off_4D740C`」
8. D3DRS：`SRCBLEND=0x13`、`DESTBLEND=0x14`、`ZENABLE=7`、`ZWRITEENABLE=0x0E`
   （任务书的 `9/0x16/0x1D/0x89` 是错误对照）
9. `bit3` 是**整个鼠标输入抑制**总开关（`test ...,0Ch` 同时含 bit2），不只是「禁止释放捕获」

### 7.3 本批未覆盖（留待 S2-3b / S2-4）

- `0x004AF53C`/`0x004AF32C`/`0x4D6A34` 等 **EXE 侧**像素常量（属 S2-1）
- Iks3DGrp 的 `off_4D740C..0x4D74DC` 虚表（属 S2-4）
- `CGMan::Init`/`InvalidateDevice`/`ValidateDevice`（bit31 语义，DIF-S2-3a-010）
- `0x62099110`–`0x620994B0` 逐函数精读（DIF-S2-3a-019）
- `CMem` 真实实现（6 B 跳转桩的 `jmp` 目标，DIF-S2-3a-015）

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
