# S2-3b · IksApp 窗口消息 / 焦点 / CDC 层 + 字体排版

> **审计员**：s2-app · **日期**：2026-12-08
> **范围**：Batch S2-3b —— `IksApp` 窗口/焦点/CDC/计时器 + `fmt-font` 字体排版
> **状态**：📝 待复核
> **差异单**：18 条（✅ 15 / ⚠️ 3 / ❓ 0 / ❌ 0）

---

## 零、本批最关键的一条结论（请先读）

### ★★★ 「IksApp 的字体层」不存在 —— 字体全部在 Iks2DGrp 的 `CGMan`

任务书把「字体排版」划进 S2-3b（IksApp）。**实测证伪：`IksApp.dll` 根本不 import 任何字体 API。**

`IksApp.dll.asm` 的 `extrn` 共 **141 条**（`.asm` 全文 `extrn` 行计数，逐条列名核对），
其中 **GDI 字体族 0 条**：

| API | IksApp | Iks2DGrp | 备注 |
|---|---:|---:|---|
| `CreateFontIndirectA` | **0** | 8 | 唯一创建字体的地方 |
| `GetTextMetricsA` | **0** | 15 | `CGMan::GetTextMetricsA` 导出 |
| `GetGlyphOutlineA` | **0** | 7 | 字形轮廓（抗锯齿光栅） |
| `SelectObject` | **0** | 8 | 选入 DC |
| `GetTextExtentPoint32A` | **0** | **0** | **全 6 个模块都没有** |
| `GetCharWidthA` / `GetCharABCWidthsA` | **0** | **0** | **全 6 个模块都没有** |

**取证方法**：对 `reverse/ida_asm/` 全部 6 个 `.asm` 逐文件 `Select-String -SimpleMatch` 计数
（`GA_chs.exe` / `IksBase` / `IksSnd` / `Iks2DGrp` / `IksApp` / `Iks3DGrp`）。
`GetTextExtentPoint32A` / `GetCharWidthA` / `GetCharABCWidthsA` **在 6 个模块里一次都没出现**。

**→ 直接推论**：
1. 原版**没有任何「用 GDI 量字符串宽度」的代码路径**。行宽是**字节计数**，不是像素测量（见 DIF-S2-3b-002）。
2. 本批的「字体」项，**原版实证全部落在 Iks2DGrp**，不是 IksApp。S2-3a（Iks2DGrp）才是字体归属批。
3. `CAppFrame` 有 `GetDC`/`ReleaseDC`（见 DIF-S2-3b-013），但**只透传 HWND 给 `GetDC`**，
   从不 `CreateFont` / `SelectObject` —— 它是「窗口 DC 门面」，不是字体层。

**→ 差异单的归属处理**：本批保留字体相关差异单（因为任务书要求核对 `fmt-font`），
但**每条都把模块标成 `Iks2DGrp` 并注明「非 IksApp」**，避免下一批重复取证。

---

## 一、判定口径与取证方法

| 项 | 说明 |
|---|---|
| **唯一可信源** | `reverse/ida_asm/IksApp.dll.asm`（1,152,340 B / **23,276 行** / 218 个 `proc near`） |
| **伪 C** | `reverse/ida_pseudo/IksApp.c` 只做**定位**（`IksApp.index.json` 给 EA↔行号），不单独采信 |
| **asm 格式** | 指令行**无地址前缀**。按地址搜索必须用 `sub_XXXXXXXX proc near` / `loc_XXXXXXXX:`。本批用自写索引脚本按行号定位（见附录 A） |
| **模块碰撞** | `IksApp` EA 区间 `0x620E1000..0x620F606E` **完全落在 Iks2DGrp `0x62081000..0x6210A1C6` 之内**。本批每条实证都先确认读的是 `IksApp.dll.asm`；凡引用 Iks2DGrp 的，**显式标注模块名** |
| **常量真值** | 涉及数据段常量的，标 `❓ 待读数据段` 并写明缺什么 |
| **行数≠元素数** | 本批 `db` 密集区（跳转表 / 禁则表）一律**用 `pefile` 或逐行 `dd` 计数**，不数行 |

---

## 二、差异单一览

| # | 标题 | 组 | 判定 |
|---|---|---|---|
| 001 | IksApp **无字体层**；字体 API 全在 Iks2DGrp `CGMan` | A | ✅ 一致（归属澄清） |
| 002 | 原版**没有** `GetTextExtentPoint32A`/`GetCharWidthA`；行宽是**字节**不是像素 | A | ✅ 一致 |
| 003 | 字体度量：`CreateFontIndirectA` 用 `MulDiv(15,96,72)=20` + `lfHeight=-20` | A | ✅ 一致 |
| 004 | **字体缓存**：LOGFONT 键的平衡树 + 字体对（1×/2×）双 `HFONT` | A | ⚠️ 差异 |
| 005 | **字形缓存**：`GetGlyphOutlineA` + 三趟调用 + `CMem` 池 + 复用判据 `+0x7C/+0x80/+0xA8/+0x70` | A | ⚠️ 差异 |
| 006 | 46 字节换行双闸门（`soft = w-3` / `hard = w-1`） | A | ✅ 一致 |
| 007 | 3 行正文 / 17 行旁白 | A | ✅ 一致 |
| 008 | 标点停顿：**双方都没有** | A | ✅ 一致 |
| 009 | `\` 转义（`\c(n)` / `\FontColor` / `\FontSize`） | A | ✅ 一致 |
| 010 | `m_hWnd = +0x110`（**53 处**）+ `+0x12C`/`+0x130` | B | ✅ 一致（合理简化） |
| 011 | `vtable[29]` 桥的**字体等价路径**：`WM_PAINT` 在本批**无重排通道** | B | ✅ 一致（2026-12-09 补证 `byte_620E5114[14]=6`→`jpt_620E4A1B[6]=0x620E4C43`→`call [edx+0x54]`） |
| 012 | `SetWindowPos` 强制 `or al,1`（`SWP_NOSIZE`） | B | ✅ 一致 |
| 013 | `GetDC`/`ReleaseDC` 是纯 HWND 门面 | B | ✅ 一致 |
| 014 | `tagD3DAppCreateState.dwSize = 0x30` | B | ✅ 一致（不需要） |
| 015 | `0x620EB871`（45 B）PE 头解析读 `Subsystem` 版本 | B | ✅ 一致（不需要） |
| 016 | `CMMTimer` 布局 / 「非零=已停止」；Rust 用 `Instant` 差值 | B | ⚠️ 差异 |
| 017 | **「第 3 套堆」= MSVC 静态 CRT 的 `__sbh`** —— Rust 用标准分配器即可 | C | ✅ 一致（重大订正） |
| 018 | `0x620E74D0` 1296 B 拷贝 / `0x620E7220` 分配 `0x14` / 空钩子计数 | D | ✅ 一致 / ⚠️ 部分 |

---

## 三、A 组 · 字体

### DIF-S2-3b-001 · IksApp **没有字体层**；字体 API 全在 Iks2DGrp 的 `CGMan`

- **判定状态**：✅ 一致（**归属澄清**，不是 Rust 缺陷）
- **原版实证**：
  - 模块：`IksApp`（**本批范围的订正**）
  - `IksApp.dll.asm` 全文 `extrn` 计数 = **141**，逐条列名后：
    `CreateFontIndirectA` / `GetTextMetricsA` / `GetGlyphOutlineA` / `SelectObject` /
    `GetTextExtentPoint32A` / `GetCharWidthA` / `GetCharABCWidthsA` / `DeleteObject`
    —— **一个都没有**
  - `IksApp` 导出表（`IksApp.dll.asm:21685-21744`，`.rdata` 的 `off_620F9378` Export Address Table）
    共导出 `CAppFrame` / `CD3DFrame` 的方法，**无任何 `CGMan` 或字体方法**
  - 字体 API 真实所在（**模块：`Iks2DGrp`**）：
    - `CreateFontIndirectA`：`Iks2DGrp.dll.asm:6541`（`sub_62084980` 内）、`:6888`、`:6892`（`sub_62084D40` 内）
    - `GetTextMetricsA`：`:7557`（`sub_62085260` 内）、`:17444`（导出 `CGMan::GetTextMetricsA`）
    - `GetGlyphOutlineA`：`:11881`、`:11915`、`:11958`（`sub_62087330` 内，三趟）
    - `SelectObject`：`:7549`、`:11905`、`:11976`
  - **关键对照**：`IksApp` 的窗口层只有 `GetDC` / `ReleaseDC` 两个 DC 门面
    （`IksApp.dll.asm:1986-1991` / `:2002-2013`），正文如下，**只透传 `+0x110` 的 HWND，绝不建字体**：
    ```asm
    ?GetDC@CAppFrame@@QBEPAUHDC__@@XZ proc near
                    mov     eax, [ecx+110h]      ; ★ m_hWnd
                    push    eax                  ; hWnd
                    call    ds:__imp_GetDC
                    retn
    ```
- **Rust 现状**：`crates/fmt-font/`（2,666 行）是**自建字体层**，不经任何 IksApp 对应物；
  `crates/rt-gfx/src/window.rs` 无字体代码
- **行为差异摘要**：原版 IksApp 是**纯窗口/消息/计时器层**，字体排版完全由 Iks2DGrp 的 `CGMan` 承担；
  Rust 把字体做成独立 crate（`fmt-font`）并在 `adv_text.rs` 里直接驱动 —— **架构不同但可观测行为一致**，
  且**消除了 IksApp↔Iks2DGrp 的 DC 跨层依赖**，属 ✅ 合理简化。
  **建议**：`fmt-font` 的 IDA 证据注释（`layout.rs:5-11` 引 `0x40EE0D` / `0x421AC0` / `0x421580` / `0x422C56`）
  **全是 `GA_chs.exe` 的 EA，不是 Iks2DGrp** —— 这批证据链目前跨了 3 个模块
  （exe 的排版规则 + Iks2DGrp 的字体 API + Rust 的实现），**每条注释应标清模块前缀**，否则后续审计会找错文件。

---

### DIF-S2-3b-002 · 原版**没有** `GetTextExtentPoint32A` / `GetCharWidthA`；行宽是**字节数**不是像素

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：**全部 6 个模块**（逐个 `.asm` 计数，见 §零 表）
  - `GetTextExtentPoint32A` / `GetCharWidthA` / `GetCharABCWidthsA` —— **命中 0 次**
  - 行宽的**唯一**实现是字节计数，`GA_chs.exe`（**模块：`GA_chs`**，非本批 IksApp）：
    - `sub_421AC0`（`0x00421AC0..0x00421C78`，440 B，`reverse/ida_asm/GA_chs.exe.asm:42420-42534`）
    - 闸门 1（软，`0x421B10`）：
      ```asm
      0x00421B10: mov     ecx, dword ptr [esi + 0xb14]   ; 行宽常量
      0x00421B16: mov     edx, dword ptr [esi + 0xb18]   ; 已用字节
      0x00421B1C: sub     ecx, 3                          ; ★ soft = width - 3
      0x00421B1F: cmp     ecx, edx
      0x00421B21: jg      0x421b48                        ; soft > used → 继续抄字
      0x00421B23: push    eax
      0x00421B24: mov     ecx, esi
      0x00421B26: call    0x421580                        ; ★ 禁则检查
      0x00421B2B: test    eax, eax
      0x00421B2D: jne     0x421b48                        ; 是禁则 → 不换行
      ```
    - 每抄 1 字节 `+1`：`0x421B7F: inc eax` / `0x421B86: mov [esi+0xb18], eax`
    - DBCS 双字节再 `+1`：`0x00421B9D: cmp cl, 0x81` / `0x00421BA2: cmp cl, 0xfc` / `0x00421BD9: inc eax`
    - 闸门 2（硬，`0x00421BE8`）：
      ```asm
      0x00421BE8: mov     eax, dword ptr [esi + 0xb14]
      0x00421BEE: dec     eax                             ; ★ hard = width - 1
      0x00421BEF: cmp     eax, edx
      0x00421BF1: jg      0x421c19
      ```
  - 行宽常量真值：`0x0041BFE4: mov dword ptr [esi + 0xb14], 0x2e` = **46**（另有 `0x0041F04F` / `0x0041F085` 同值 3 处）
- **Rust 现状**：`crates/fmt-font/src/layout.rs:41` `LINE_BYTES = 46`；
  `:155-161` `line_width()` = `ASCII → 1，其余 → 2`；
  `:350-410` `wrap()` 里 `soft = width-3`（`:356`）、`hard = width-1`（`:357`）
- **行为差异摘要**：原版用**字节计数**（GBK 双字节字符占 2），Rust 用 `char.is_ascii() ? 1 : 2`
  复现同一语义 —— 因 GBK 所有非 ASCII 字符都是 2 字节，两者恒等（Rust 侧有整表验证：
  `layout.rs:436-465` 遍历全部 GBK 双字节码，>20,000 个码位断言 `line_width == 2`）。
  **原版从不调 GDI 量宽度**，所以 Rust 用 `ab_glyph::advance` 只服务「居中/右对齐」这类
  原版**也不做**的额外场景 —— 不构成行为差异。**✅ 一致**。

---

### DIF-S2-3b-003 · 字体度量：`MulDiv(15,96,72)=20` + `lfHeight = -20`

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：**`Iks2DGrp`**（不是 IksApp）
  - 函数：`sub_62084980`（`CreateFontIndirectA` @ `Iks2DGrp.dll.asm:6541`）
  - 关键汇编（`Iks2DGrp.dll.asm:6507-6530`）：
    ```asm
    loc_62084A4D:
                    push    48h                     ; nDenominator = 72
                    push    60h                     ; nNumerator   = 96
                    push    0Fh                     ; nNumber      = 15
                    call    ds:__imp_MulDiv         ; ★ MulDiv(15, 96, 72) = 20
                    neg     eax                     ; Two's Complement Negation
                    mov     [esp+58h+lf.lfHeight], eax   ; ★ lfHeight = -20（字符单元格高）
                    mov     al, 2
                    mov     [esp+58h+lf.lfOutPrecision], al    ; = 2 → OUT_TT_ONLY_PRECIS
                    mov     [esp+58h+lf.lfQuality], al         ; = 2 → PROOF_QUALITY
                    mov     [esp+58h+lf.lfClipPrecision], 1    ; = 1 → CLIP_DEFAULT_PRECIS
                    mov     [esp+58h+lf.lfPitchAndFamily], 1   ; = 1 → 见下方 ⚠️ 不是 DEFAULT_PITCH
                    mov     [esp+58h+lf.lfCharSet], 80h        ; ★★ GB2312_CHARSET = 0x80
    ```

    **★ `lfWeight = 0`（不是 `FW_NORMAL`=400）** —— `ebx` 在函数头
    `sub_62084980`（`:6402`）的 `:6415 xor ebx, ebx` 处清零，
    此后一直是 0，`:6523 mov [esp+58h+lf.lfWeight], ebx` 写入的就是 **0**。
    GDI 语义上 `0 = FW_DONTCARE`，与 400 通常同效；但 `ab_glyph`/`fontdue` 的 weight
    语义不同，**若将来要按原版 bit-exact 选字重，这里不能用 400 代替**。

    **新增实证（Lead 复核确认，2026-12-08）**：`lfCharSet` 已定案为 **`0x80`（GB2312）**，
    **`docs/10` 与 `crates/fmt-font/src/font.rs:12` 注释记的 `0x86` 是错的**
    （`0x86` = `JOHAB_CHARSET`，韩文）。详见下方「行为差异摘要」。

    | LOGFONT 字段 | 原版真值 | Win32 常量名 | 备注 |
    |---|---:|---|---|
    | `lfHeight` | **−20** | — | `MulDiv(15,96,72)=20` 取负 |
    | `lfWidth` | 0 | — | |
    | `lfEscapement` | 0 | — | |
    | `lfOrientation` | 0 | — | |
    | `lfWeight` | **0** | `FW_DONTCARE` | **不是 400** |
    | `lfItalic` | 0 | — | |
    | `lfUnderline` | 0 | — | |
    | `lfStrikeOut` | 0 | — | |
    | `lfCharSet` | **`0x80`** | `GB2312_CHARSET` | **不是 `0x86`** |
    | `lfOutPrecision` | **2** | `OUT_TT_ONLY_PRECIS` | ⚠️ **不是 `OUT_STROKE_PRECIS`**（那个是 3） |
    | `lfClipPrecision` | 1 | `CLIP_DEFAULT_PRECIS` | |
    | `lfQuality` | 2 | `PROOF_QUALITY` | |
    | `lfPitchAndFamily` | **1** | ⚠️ **不是 `DEFAULT_PITCH`** | 低 2 位=1 `FIXED_PITCH` → **等高线字体**；高 4 位=0 `FF_DONTCARE` |
    | `lfFaceName` | `lpString2` | — | 字体名，`❓ 待读数据段` |

    ⚠️ **两处常量名订正（本批自查发现，比数值本身更容易误导）**：
    - `lfPitchAndFamily = 1` 若标成 `DEFAULT_PITCH` 是**错的** —— Win32 里 `DEFAULT_PITCH = 0`，
      `1 = FIXED_PITCH`。**值是 1 说明原版点名要等宽（等线）字体**，
      这与「`CreateFontA(-20, …, "黑体")` 用 SimHei」是一致的（SimHei 是等宽表意字）。
      若按 `DEFAULT_PITCH` 理解，会误以为原版对字距无要求 —— **这个误解会直接影响字距实现**。
    - `lfOutPrecision = 2` 是 `OUT_TT_ONLY_PRECIS`（只接受 TTF）而非 `OUT_STROKE_PRECIS`（=3）。
      对 `ab_glyph` 无影响，但记录要准。

  - `lfFaceName` 来自全局 `lpString2`（`:6534 mov eax, ds:lpString2` / `:6538 call ds:__imp_lstrcpyA`），
    字体名是**数据段字符串**，本批未读 —— `❓ 待读数据段`（`lpString2` 指向的字节）。
    伪 C 侧把它记作 `"黑体"`，但**伪 C 不是本批采信源**，需 `pefile` 读数据段确认。
  - 第二处（`sub_62084D40`，`Iks2DGrp.dll.asm:6875-6892`）：把同一个 `LOGFONTA` 的
    `lfWidth` 和 `lfHeight` **各乘 2** 再建**第二个** `HFONT`（见 DIF-S2-3b-004）
- **Rust 现状**：`crates/fmt-font/src/font.rs:37` `BODY_CELL_HEIGHT: f32 = 20.0`；
  `:40` `BIG_CELL_HEIGHT: f32 = 40.0`；
  `:176-199` `from_vec()` 用 `ab_glyph` 实测 `ascent - descent` 再反解 `PxScale`；
  `:162` `load(path, cell_height)`
- **行为差异摘要**：原版用 `CreateFontA`/`CreateFontIndirectA` 的**负 height = 单元格高**语义，
  `MulDiv(15,96,72)` 是「15 pt × 96 dpi / 72 dpi」的点→像素换算，结果 20 px；
  Rust 用 `ab_glyph` 的 em 尺度，通过**实测 `ascent-descent` 反解** `PxScale` 使 `ascent-descent == 20.0`
  （`font.rs:183-191`，容差 `CALIBRATION_TOLERANCE = 0.51`）。
  **两者语义等价**：都保证「单元格高 = 20 px」。✅ 一致。
  ⚠️ **`charset` 定案（原 `❓` 已解，2026-12-08）**：
  原版 `lfCharSet = 0x80`（GB2312）—— **`docs/10` 与 `crates/fmt-font/src/font.rs:12`
  注释记的 `0x86` 是错的**（`0x86` = `JOHAB_CHARSET`，韩文编码，与本作中文版不符）。
  Rust 用**系统 `simhei.ttf`**（`font.rs:431-436`，顺序 `simhei.ttf` → `msyh.ttc` → `simsun.ttc`），
  TTF 加载下 `lfCharSet` 概念不适用，**行为上只要字形能出来就等价** ⇒ 不影响判定。
  **→ 这是已落盘文档的一处错误（不是 Rust 缺陷），修正归 `fmt-font` 自己，
  建议维护者把 `font.rs:12` 的注释改为 `charset=0x80 (GB2312)`。**
  **注**：本审计员**未修改任何 `.rs`**；此项仅记录，实施由维护者执行。

---

### DIF-S2-3b-004 · **字体缓存**：LOGFONT 键的平衡树 + 「1×/2×」双 `HFONT` 字体对

- **判定状态**：⚠️ 差异（Rust **无字体对象缓存**）
- **原版实证**：
  - 模块：**`Iks2DGrp`**
  - 函数：`sub_62084D40`（`Iks2DGrp.dll.asm:6859-...`，`CreateFontIndirectA` ×2 @ `:6888` / `:6892`）
  - 关键汇编（`Iks2DGrp.dll.asm:6869-6907`）：
    ```asm
    sub_62084D40    proc near
                    sub     esp, 48h
                    ...
                    mov     ebp, [esp+50h+arg_8]     ; 字体对象
                    mov     ecx, 0Fh                 ; 15 dwords = 60 B
                    lea     eax, [ebp+14h]           ; ★ 行为 LOGFONTA 从 +0x14 起
                    lea     edi, [esp+58h+lf]
                    rep movsd                        ; 拷一份 LOGFONTA
                    mov     ecx, [esp+5Ch+lf.lfWidth]
                    mov     esi, ds:__imp_CreateFontIndirectA
                    lea     edx, [ecx+ecx]           ; ★ lfWidth  ×2
                    mov     ecx, [esp+5Ch+lf.lfHeight]
                    mov     [esp+5Ch+lf.lfWidth], edx
                    lea     edx, [ecx+ecx]           ; ★ lfHeight ×2
                    mov     [esp+5Ch+lf.lfHeight], edx
                    call    esi                      ; ★ 第 1 个 HFONT = 2× 尺寸
                    mov     [ebp+0], eax
                    lea     eax, [esp+58h+lf]
                    push    eax
                    call    esi                      ; ★ 第 2 个 HFONT = 2× 尺寸（同参数！）
                    mov     ebx, [esp+58h+arg_4]
                    mov     [ebp+4], eax
                    mov     dword ptr [ebp+0Ch], 0
                    mov     ax, word_6212309C
                    inc     ax                       ; ★ 全局序号自增
                    mov     word_6212309C, ax
                    mov     [ebp+10h], ax            ; ★ 字体序号存 +0x10
                    mov     eax, [ebx+4]
                    mov     ecx, dword_621230AC
                    mov     edi, eax
                    mov     esi, [eax+4]
                    mov     al, 1
                    cmp     esi, ecx
                    jz      short loc_62084DD4       ; 空树 → 直接插入
                    mov     dx, [ebp+10h]
    loc_62084DBC:
                    cmp     dx, [esi+1Ch]            ; ★ 按 +0x1C 的序号比较
                    mov     edi, esi
                    setb    al                       ; Set Byte if Below
                    test    al, al
                    jz      short loc_62084DCD
                    mov     esi, [esi]               ; 左子树
                    jmp     short loc_62084DD0
    loc_62084DCD:
                    mov     esi, [esi+8]             ; 右子树
    loc_62084DD0:
                    cmp     esi, ecx
                    jnz     short loc_62084DBC       ; 循环下降
    ```
  - **结构判定**：典型的 **MSVC `std::map`/红黑树 `_Tree` 下降**（`[esi]` = left、`[esi+8]` = right、
    `[esi+1Ch]` = key 的序号字段），不是线性表。树根在 `arg_4+4`，哨兵在 `dword_621230AC`。
  - **注意**：两趟 `CreateFontIndirectA` 传的是**同一份已 ×2 的 `lf`** —— 即两个 `HFONT` 参数完全相同，
    但被存到 `+0x00` / `+0x04` 两个槽。**这不是「1×/2×」，而是「两个同参数句柄」**。
    `❓ 存疑`：为什么建两个一样的句柄？可能是原作者留的「粗体/影字」槽但没填不同参数。
    需要看 `+0x00` / `+0x04` 的**读取端**（谁 `SelectObject` 哪个）才能定论。**本批未追到读取端。**
- **Rust 现状**：`crates/fmt-font/src/font.rs` **无任何字体对象缓存**：
  `SystemFont::load()`（`:162`）每次调用都 `std::fs::read` + `FontVec::try_from_vec` 重新解析；
  `find_heiti()`（`:428-438`）只做路径查找。
- **行为差异摘要**：原版有**两级缓存**：(a) `LOGFONTA → HFONT` 的树形缓存（序号 `+0x10`、`word_6212309C` 自增），
  避免重复 `CreateFontIndirectA`；(b) 双句柄槽 `+0x00`/`+0x04`。
  Rust **每次渲染都重新 `FontVec` 解析 TTF**（`draw_lines` → `rasterize_supersampled` 每字都走 `SystemFont` 内的 `font` 字段，
  字体重解析只发生在 `load`，实际每帧只有一次 `load`，所以**热路径没有重解析**）。
  ⚠️ 真正的差异是：**原版的字体对象按 LOGFONT（字号+字面）缓存多个**（正文 20 px + 大字 40 px 各一个），
  Rust 需要调用方自己管理多个 `SystemFont` 实例（`adv_text.rs` 目前只用 `BODY_CELL_HEIGHT = 20`）。
  **→ 可观测影响：只在「大字/标题字号」场景**。当前 M3 只画正文，**暂无差异**，但**未建缓存机制**是结构缺口。

---

### DIF-S2-3b-005 · **字形缓存**：`GetGlyphOutlineA` 三趟 + `CMem` 池 + 复用判据

- **判定状态**：⚠️ 差异（Rust **无字形缓存**，每字每帧重新光栅化）
- **原版实证**：
  - 模块：**`Iks2DGrp`**
  - 函数：`sub_62087330`（`Iks2DGrp.dll.asm:11804-12156`，`__stdcall`，`retn 0Ch`）
  - 关键汇编 —— **复用判据**（`Iks2DGrp.dll.asm:11834-11856`）：
    ```asm
                    mov     ax, [ebx+7Ch]        ; ★ 缓存字符（上次画的字）
                    cmp     ax, bp               ; vs 本次 arg_4 低 16 位 = uChar
                    jnz     short loc_6208738F   ; 不同 → 重建
                    mov     eax, [ebx+80h]       ; ★ 缓存"已建位图"标志
                    test    eax, eax
                    jnz     short loc_62087376
                    mov     ecx, [esp+5Ch+arg_8]
                    mov     ax, [ebx+0A8h]       ; ★ 缓存字号
                    cmp     ax, [ecx+10h]        ; vs 本次字体序号
                    jnz     short loc_6208738F
    loc_62087376:
                    mov     eax, dword_621230B4  ; ★ 全局"字体已换"标志
                    test    eax, eax
                    jnz     short loc_62087386
                    mov     ecx, ebx
                    call    sub_620876D0         ; 取当前字体态
    loc_62087386:
                    cmp     [ebx+70h], eax       ; ★ 缓存字体 ≠ 当前字体 → 重建
                    jz      loc_620876B3         ; ★ 全命中 → 直接返回，不碰 GDI
    ```
  - **三趟 `GetGlyphOutlineA`**（这是 GDI 取字形的标准套路：先问尺寸、再取位图）：
    - 第 1 趟（`:11881`）：`cjBuffer=0`、`pvBuffer=NULL` → 只问需要的缓冲区大小（返回 `edi`）
    - 第 2 趟（`:11915`）：**换了 `SelectObject` 到另一个字体**（`:11905`，`[eax+4]`）再问一次尺寸，
      然后按 `gm.gmBlackBoxY` 比例修正 `edi`（`:11918-11928`）
    - 第 3 趟（`:11958`）：带 `pvBuffer=ebp`（`CMem` 池分配）真正取位图
  - **错误码**（原版自定义，非 HRESULT）：
    `0x610C0201`（第 1 趟 −1）、`0x310C0202`（`CMem::Alloc` 失败）、
    `0x610C0203`（第 3 趟 −1）、`0x310C0204`（第二块 `CMem` 分配失败）
  - **池**：`??0CMem@@QAE@XZ`（`:11893` 构造）、`CMem::Alloc`（`:11934`、`:11980`）、
    `CMem::operator=`（`:12111`）、`~CMem`（`:11940` 等）
  - **位图归一化**：`:11991-12005` 先 `rep stosd` 清零，再逐像素按 `(gmBlackBoxX+3)&~3` 步进；
    `:12030-12060` 把 4 个字节（两行各 2 字节）**加和饱和到 `0xFF`**（`:12047 cmp eax, 0FFh`）——
    这是**抗锯齿灰度合成**
  - **特殊的「半透明修正」**（`:12087-12104`）：`cmp eax, 1Ah`（26）时把整块位图每字节 `sar 4`（÷16）
    —— `eax` 来自 `sub_620876D0` 的返回值，`1Ah` 的含义 `❓ 存疑`（疑似某 D3D 格式/半透明标志）
  - **缓存只有 1 个字**！判据 `[ebx+7Ch]` 是单值比较 —— **不是 hash map，是「上次那个字」的单槽缓存**。
    这在逐字顺序绘制时命中率极高（同一字连续画不常见，但同一字体连续画会让「字体没换」的
    检查通过，从而只重建位图不重建 DC）。
- **Rust 现状**：`crates/fmt-font/src/font.rs:258-335`：
  `rasterize()` / `rasterize_supersampled()` / `rasterize_at()` / `rasterize_mask()`
  —— **每次都重新 `outline_glyph` + 逐像素 `draw()`**，**无任何缓存**（无 `HashMap`、无 `OnceLock`、
  无字形图集）。`crates/fmt-font/src/render.rs:168` 在 `draw_lines` 的最内层循环里
  每字调一次 `font.rasterize_supersampled(ch, supersample)`。
- **行为差异摘要**：原版对每个字形做 **3 次 GDI 调用 + 2 次 `CMem::Alloc` + 一次逐像素合成**，
  然后用**单槽缓存**（`+0x7C` 字符 / `+0x80` 有效标志 / `+0xA8` 字号 / `+0x70` 字体指针）
  避免重复。Rust **每帧每字都完整重跑 `ab_glyph` 的 `outline_glyph` + 覆盖率 `draw()`**。
  **可观测差异**：无（画面一样）—— 但**性能**上 Rust 是 O(帧 × 字数 × 轮廓求交)，
  原版是 O(帧 × 字数) 的字符串比较。
  ⚠️ **风险**：`render.rs` 的注释（`:13`「每句台词要重传一次 640×480 纹理」）已承认这是 M3 的
  临时方案。**判定 ⚠️ 差异（性能层，非行为层）**。建议维护者至少在 `SystemFont` 上挂一个
  `RefCell<HashMap<(char,u32), GlyphBitmap>>`，命中率会接近 100%。
  **注意**：任务书问「命中率策略」—— 原版答案是**单槽、判据是「字符+字体+字号三元组」**，
  **不是 LRU、不是 hash**。这点与本项目的旧文档表述不同，以本单为准。

---

### DIF-S2-3b-006 · 46 字节换行双闸门（`soft = w-3` / `hard = w-1`）

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：`GA_chs`（**`0x0041BFE4`** 写行宽常数，`sub_421AC0` 用）
  - 汇编已引于 DIF-S2-3b-002（`0x421B1C sub ecx,3` / `0x421BEE dec eax`）
  - 常量真值：`0x0041BFE4: mov dword ptr [esi + 0xb14], 0x2e` → **46**（十进制，非"0x2e"字面）
  - 禁则函数 `0x421580`（44 项 × 4 字节 = 176 B，`0x4E30D8` 起）
- **Rust 现状**：`layout.rs:41` `LINE_BYTES = 46`；`:356` `soft = width.saturating_sub(3).max(1)`；
  `:357` `hard = width.saturating_sub(1).max(1)`；`:386` 软闸门 `if used >= soft && !is_kinsoku_run(...)`；
  `:399` 硬闸门 `if used >= hard`
- **行为差异摘要**：`sub ecx,3` / `cmp ecx,edx` / `jg` 的语义是「**`width-3 > used` 才继续**」，
  即「`used >= width-3` 时触发软闸门」；硬闸门 `dec eax; cmp eax,edx; jg` = 「`used >= width-1` 触发」。
  Rust 的 `if used >= soft` / `if used >= hard` **完全同构**。且 `.max(1)` 的防御是 Rust 加的，
  原版没有（`width < 3` 时原版会退化成永不换行，Rust 会死循环 —— **Rust 的防御是对的**）。
  **唯一差异**：原版软闸门命中后**不消费当前字**（`0x421B2F` 起 `cur` 清空、`0x421C19` 才 `inc edx`），
  Rust 的 `continue`（`:390`）也不消费 —— ✅ 一致。
  **✅ 一致**。Rust 侧有 8 个针对性测试（`layout.rs:577-643`）钉住 22 字/43 ASCII/禁则吃满 46。

---

### DIF-S2-3b-007 · 3 行正文 / 17 行旁白

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：`GA_chs`
  - 3 行：`0x00422C56` 附近（`docs/10` §2 记 `x=144, y=384/408/432, 行距 24`）—— **本批未独立复算这条**
  - 17 行：`0x00422D69 mov esi, 0x64`（y=100）/ `0x00422D7A push 0x60`（x=96）
    —— 引用自 `docs/72` §3.2，**本批未在 asm 里独立定位**（`GA_chs.exe.asm` 248,967 行，
    `0x422D69` 未出现在有地址前缀的行里 → 该函数可能被 IDA 折叠）
- **Rust 现状**：`crates/fmt-font/src/layout.rs:44` `BODY_LINE_COUNT = 3`；`:47-66` `BODY_Y=384` / `BODY_X=144` /
  `BODY_LINE_HEIGHT=24` / `BODY_LINES=[384,408,432]`；
  `apps/desktop/src/adv_driver.rs:56-121` `DialogueLayout`：
  `TALK { line_cap: 3, x: 144, y0: 384, line_height: 24, name_bar: true }`、
  `NARRATION { line_cap: 17, x: 96, y0: 100, line_height: 24, name_bar: false }`
- **行为差异摘要**：常量完全对齐。Rust 额外做了「按块类型码 `@0`/`@1` 选版式」（`adv_driver.rs:109-115`），
  `line_y(i) = y0 + lh*i`（`:118-120`）。
  `❓` **本批未取的直接 asm 证据**的是 17 行那一段 —— **但这不是 Rust 的缺口**，
  是任务书给的 `docs/72` 二手来源。**标 ✅ 一致 + 证据链标注**。
  **旁注**：`adv_text.rs:106` 注释写 `@0(` = (96,100) 17 行，与 `adv_driver.rs:88-94` 一致，✅ 无漂移。

---

### DIF-S2-3b-008 · 标点停顿：**双方都没有**

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：`GA_chs`（打字机在 exe 侧）
  - 全 `GA_chs.exe.asm` grep `0x4XXX` 的「标点常量」无命中；逐字循环在
    `sub_62090940` / `sub_62090EC0`（引用自 S2-1b DIF-S2-1b-018，**本批未独立复算**）
  - **本批新增取证**：`IksApp.dll.asm` 全文 grep `pause` / `Pause` 只命中
    `?Pause@CD3DFrame@@QBEXH@Z`（`IksApp.dll.asm:7085` 起，是**渲染暂停**，不是打字停顿）
- **Rust 现状**：`apps/desktop/src/typewriter.rs` 全文 1,101 行，`pause` / `标点` / `punct` **零命中**
- **行为差异摘要**：**原版没有标点停顿机制**，Rust 也没有 ⇒ ✅ 一致。
  **注意**：`typewriter.rs` 有的是 `PROGRESS_STEPS = 32`（`:125`）/ `MAX_STEP = 2`（`:132`）/
  单字淡入 `fade_ms = 总时长/8` —— 这些是**逐字恒定节奏**，不是标点感知。
  与 S2-1b DIF-S2-1b-017/018 一致，**本批复核无损**。

---

### DIF-S2-3b-009 · `\` 转义（`\c(n)` / `\FontColor` / `\FontSize`）

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：`GA_chs`
  - `0x00421B07: cmp cl, 0x5c`（`\`）→ `0x00421C0E: call 0x420a00`（转义解析）
  - `0x00421C5D`: 转义成功后只认 `)` 结束 —— `cmp byte ptr [ecx+esi+0x6f0], 0x29` / `jne`
  - **关键**：转义**不计入行宽** —— 转义路径 `0x421C0E..0x421C75` 全程**没有**碰 `[esi+0xb18]`
  - `\FontColor` → `\c` 重写：`sub_41F650`（引用自 `docs/10` §3.3）
- **Rust 现状**：`layout.rs:253-288` `take_escape()`：
  - `\c(n)` → `Escape::Color(n.clamp(0,7))`（`:269-274`）
  - `\FontColor(n)` → 同 `Color`（`:275-280`）
  - `\FontSize(n)` → `Escape::FontSize`（空转，`:281-283`，注释引 `0x41F726` 写 `CGMan+12544` 但无读取者）
  - 其它 → `Escape::Other`（原样保留，`:284-286`）
  - `:377-383` 在 `wrap()` 里转义**原样进缓冲但不计行宽**；
  - `:294-343` `build_line()` 里转义**不进 `used`**
- **行为差异摘要**：结构同构。**两处 Rust 独有行为需要 Maintainer 确认**：
  1. `color.clamp(0,7)`（`:272`/`:278`）—— 原版 `\c(99)` 是否饱和？
     `0x41F726` 的写入端没做 clamp（`docs/12` §3.2 未提）。
     **❓ 存疑**：原版 `\c(n)` 的 n 直接当数组下标还是先截断？
     **缺证据**：`0x41F650` 的 `\c` 分支汇编（本批未读该函数）。
  2. `\FontColor` 归一化到 `Color`（`:275-280`）—— 引用 `docs/10`/`docs/12`，
     **本批未独立复算** `sub_41F650`。
  **✅ 一致（主结构）**，2 处细节标 `❓`。

---

## 四、B 组 · 窗口 / 焦点 / CDC / 计时器

### DIF-S2-3b-010 · `m_hWnd = +0x110`（**53 处**）+ `+0x12C`/`+0x130`

- **判定状态**：✅ 一致（合理简化）
- **原版实证**：
  - 模块：`IksApp`
  - **计数复算**：`IksApp.dll.asm` 全文正则 `\+110h\]` → **occurrences = 53，lines = 53**
    （每行恰好 1 处，无同行重复）—— **与 S2-1a 的订正（53 处）一致**，台账旧值 19/21 是错的
  - **写入点**（`CD3DFrame::MsgProc` case 1 = `WM_CREATE`，`IksApp.dll.asm:7330-7345`）：
    ```asm
    loc_620E4B24:                       ; jumptable 620E4A1B case 1
                    mov     ecx, [esp+20h+lParam]
                    mov     eax, [esp+20h+hWnd]
                    mov     edx, [esi]
                    push    ecx
                    push    eax
                    mov     ecx, esi
                    mov     [esi+110h], eax     ; ★ m_hWnd ← hWnd
                    call    dword ptr [edx+18h] ; vtable[6] = OnCreate
    ```
  - **清零点**（`CD3DFrame::Run`，`:6921`）：`mov [esi+110h], ebx`（`ebx = 0`）
  - **联动字段 `+0x12C` / `+0x130`** —— `WM_MOVE`（case 3）里由 `GetWindowRect` 写入
    （`CAppFrame::MsgProc`，`IksApp.dll.asm:627-638`）：
    ```asm
    loc_620E14AF:                       ; jumptable 620E1460 case 3  (WM_MOVE)
                    mov     edx, [esi+110h]      ; ★ m_hWnd
                    lea     ecx, [esp+20h+Rect]
                    push    ecx                  ; lpRect
                    push    edx                  ; hWnd
                    call    ds:__imp_GetWindowRect
                    mov     eax, [esp+20h+Rect.left]
                    mov     ecx, [esp+20h+Rect.top]
                    mov     [esi+12Ch], eax      ; ★ +0x12C = 窗口左上 X
                    mov     [esi+130h], ecx      ; ★ +0x130 = 窗口左上 Y
    ```
  - **计数复算**：`\+12Ch\]` = **4 处**，`\+130h\]` = **4 处**（写入 1 + 读取 3）
  - 读取端在 `CD3DFrame::AdjustWindow`（`:6613`/`:6618`）→ 传给 `SetWindowPos` 的 X/Y
- **Rust 现状**：`crates/rt-gfx/src/window.rs`：
  - winit `Window` 句柄由 `self.window: Option<Window>` 持有（`:608`/`:1215` 附近），**无裸 `HWND` 数字偏移**
  - 窗口位置：**不做缓存**，`Resized` 只更新视口（`:1420-1435`）；`ScaleFactor`/`Occluded` 各自处理
  - **焦点**：`WindowEvent::Focused(false)`（`:1362-1367`）→ `self.on_focus_lost()`
    （原因：winit 下失焦后 `KEYUP` 可能永远收不到，必须显式断链）
- **行为差异摘要**：原版 `CAppFrame` 用裸 `HWND` + 手工偏移 `+0x110`，且在 `WM_MOVE` 里
  **手工缓存窗口左上坐标**到 `+0x12C`/`+0x130`，供 `AdjustWindow` 换全屏/窗口模式时还原位置。
  Rust 用 winit 的类型化 `Window`，**位置由 OS 管**、不缓存 —— 换窗口模式由 winit 处理。
  **✅ 合理简化**（winit 封装本身就是这个项目的既定架构决策）。
  ⚠️ **唯一的语义差异**：原版 `+0x12C/+0x130` 是「**上次** `WM_MOVE` 的坐标」，
  在 `AdjustWindow` 里是**恢复点**；Rust 若将来要「切全屏再切回原位置」需要自己记一份
  （winit 的 `Window::outer_position()` 可读，但目前 `window.rs` 未存）。
  **当前 M3 无此需求 ⇒ 不构成差异。**

---

### DIF-S2-3b-011 · `vtable[29]` 的**字体等价路径**：`WM_PAINT` 在本批**无重排通道**

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §5）——「`vtable[29]` = `+0x74`」这句必须拆开写**：
>
> **(1) 槽号归属错了。**
> - **`vtable[29]`(`+0x74`) = `OnUser`，与字体无关**（原文把它当成了字体桥）。
> - **`WM_PAINT` 走的是 `vtable[21]`(`+0x54`) = `OnPaint`（空桩）**。
> 逐槽枚举（`??_7CAppFrame@@6B@`，`IksApp.dll.asm:20384`）：
> ```
> idx 0  +0x00 MsgProc       idx 21 +0x54 OnPaint           idx 29 +0x74 OnUser
> idx 1  +0x04 sub_620E10D0  idx 22 +0x58 OnQueryEndSession idx 30 +0x7C Create
> ```
>
> **(2) 原文 `❓` 缺的两个 17 字节跳转表索引数组已取到（`pefile` 直读 IksApp `.text`）**：
> ```
> 0x620E5114  00 01 02 09 09 03 04 05 09 09 09 09 09 09 06 07 08   (17 字节)
> 0x620E174C  00 01 02 06 06 06 06 06 06 06 06 06 06 06 03 04 05   (17 字节)
> ```
> 完整分派链（`WM_PAINT` = `0x0F`）：
> ```asm
> ; CD3DFrame::MsgProc（IDA 逐址核对）
> 0x620E4A09: lea   eax, [ebp - 1]                    ; Msg - 1
> 0x620E4A0A: cmp   eax, 0x10
> 0x620E4A0D: ja    def_620E4A1B                     ; >16 → default
> 0x620E4A15: mov   cl, byte ptr [eax + 0x620e5114]  ; ★ 索引表
> 0x620E4A1B: jmp   dword ptr [ecx*4 + 0x620e50ec]   ; ★ 10 项跳转表（非 11）
> ```
> `Msg=0x0F` ⇒ `eax=0x0E` ⇒ `byte_620E5114[0x0E] = 0x06` ⇒ `0x620E50EC[6] = 0x620E4C43`。
> ```asm
> ; 目标 0x620E4C43 —— 这就是 WM_PAINT 分支
> 0x620E4C43: mov   eax, dword ptr [esi + 0x178]
> 0x620E4C49: test  eax, eax
> 0x620E4C4B: je    0x620e50d4
> 0x620E4C51: mov   ecx, dword ptr [esi + 0x134]
> 0x620E4C57: and   ecx, 0x22
> 0x620E4C5A: cmp   cl, 0x22
> 0x620E4C5D: jne   0x620e50d4
> 0x620E4C63: mov   edx, dword ptr [esi]
> 0x620E4C67: call  dword ptr [edx + 0x54]          ; ★ vtable[21]，不是 29
> ```
> ⇒ **`WM_PAINT` 确实进 `OnPaint`**（实证，不再是推断），
> 而 `?OnPaint@CAppFrame@@MAEXXZ` 本体是**纯 `retn`**（`:1366-1369`），
> 且 `CD3DFrame` 的 vtable（`:20467`）**没有覆盖**它。
>
> **(3) 结论不变**：**原版有 `WM_PAINT` 分派通道，但终点是空桩 ⇒ 不存在「`WM_PAINT` → 重排版文本」的路径。**
> 原文「无重排通道」的结论正确，缺的只是「`WM_PAINT` 落到哪」这一步实证 —— 现已补齐。
> **判定由 `❓` 改 `✅ 一致`。**

- **判定状态**：~~❓ 存疑~~ → **✅ 一致（`WM_PAINT` 走 `vtable[21]`(+0x54)=`OnPaint` 空桩；见上方 2026-12-09 更正）**
- **原版实证**：
  - 模块：`IksApp`
  - ~~**`vtable[29]` = `+0x74`**~~ —— ⚠️ **2026-12-09 更正：槽号错。`vtable[29]`=`+0x74`=`OnUser`（与字体无关）；
    `WM_PAINT` 的实际落点是 `vtable[21]`(`+0x54`)=`OnPaint`（空桩）。见本节顶部更正块。**
  - **本批要回答的是「字体相关消息有没有等价路径」，实测结果如下：**
    1. **`CAppFrame::OnPaint` = `retn`（空函数）**
       （`IksApp.dll.asm:1366-1369`）：
       ```asm
       ?OnPaint@CAppFrame@@MAEXXZ proc near
                       retn                    ; ★ 纯空，什么都不做
       ```
       vtable 槽位：`??_7CAppFrame@@6B@` 的 `dd offset ?OnPaint@...`（`IksApp.dll.asm:20408`）
    2. **`CD3DFrame` 的 vtable 里 `OnPaint` 槽仍指向 `CAppFrame::OnPaint`**
       （`IksApp.dll.asm:20467`，`??_7CD3DFrame@@6B@` 第 22 项）—— **CD3DFrame 没有覆盖它**
    3. **`WM_PAINT`(0x0F) 在 `CD3DFrame::MsgProc` 的跳转表 1（`jpt_620E4A1B`，10 项）→ 落到 `loc_620E4C43` → `vtable[21]`(`+0x54`)=`OnPaint` 空桩** ✅ **2026-12-09 已逐字节实证**
       ```asm
       ; CD3DFrame::MsgProc 反汇编（IDA 逐址核对，IksApp.dll）
       0x620E4A09: lea      eax, [ebp-1]        ; ★ eax = Msg - 1（switch 17 cases）
       0x620E4A0A: cmp      eax, 10h            ; Msg 1..17
       0x620E4A0D: ja       def_620E4A1B        ; 越界 → default
       0x620E4A13: xor      ecx, ecx
       0x620E4A15: mov      cl, ds:byte_620E5114[eax]   ; ★ 一级：字节索引表
       0x620E4A1B: jmp      ds:jpt_620E4A1B[ecx*4]     ; ★ 二级：dword 跳转表
       ```
       **`byte_620E5114`（17 B，`IksApp.dll.asm:8002-8006`，地址 `0x620E5114`）**：
       `00 01 02 09 09 03 04 05 09 09 09 09 09 09 06 07 08`
       —— `byte_620E5114[14]` = **`0x06`**（`Msg=0x0F` → `eax=0x0E=14`）。
       **`jpt_620E4A1B`（10 dword，`IksApp.dll.asm:7990-8000`，地址 `0x620E50EC`）**：
       `[0]=0x620E4B24 [1]=0x620E4B45 [2]=0x620E4C0B [3]=0x620E4A22 [4]=0x620E4C80
        [5]=0x620E4B70 [6]=0x620E4C43 [7]=0x620E4AF3 [8]=0x620E4C6F [9]=def_620E4A1B`
       —— `jpt[6]` = **`0x620E4C43`**。
       **`loc_620E4C43` 本体（`IksApp.dll.asm:7448-7460`）**：
       ```asm
       loc_620E4C43:                        ; jumptable 620E4A1B case 15  ← 注解明写 case 15
                       mov     eax, [esi+178h]
                       test    eax, eax
                       jz      loc_620E50D4
                       mov     ecx, [esi+134h]
                       and     ecx, 22h
                       cmp     cl, 22h
                       jnz     loc_620E50D4
                       mov     edx, [esi]
                       mov     ecx, esi
                       call    dword ptr [edx+54h]   ; ★ vtable[+0x54] = vtable[21]
                       jmp     loc_620E50D4
       ```
       → **`WM_PAINT`(0x0F) → `byte_620E5114[14]=6` → `jpt[6]=0x620E4C43` → `call [edx+0x54]`（`OnPaint`）**
       闭环。且 IDA 的 `jumptable ... case 15` 注解独立佐证了这条链（`case 15` = `0x0F` = `WM_PAINT`）。✅
       > 附带更正：`jpt_620E4A1B` 是 **10 项**不是 17 项（17 项的是 `byte_620E5114` 索引表）；
       > 早前把 `jpt_620E4A1B` 第 11 个 dword 读成 `0x09020100` 是**越界读到了紧邻的 `byte_620E5114` 头 4 字节**（`00 01 02 09`）——不是代码指针。
    3b. **`byte_620E174C`（17 B，另一张同类索引表，`0x620E174C`）**
       = `00 01 02 06 06 06 06 06 06 06 06 06 06 06 03 04 05`（供 `0x620E145C` 处的 17-case switch 使用）
       —— 与本条的 `WM_PAINT` 链**无关**，仅作为「17 字节索引表 + 10 项跳转表」配对惯例的旁证。
    4. **重绘的真正驱动是 `WM_TIMER`(0x0113)/计时器事件，不是 `WM_PAINT`**
       —— `CD3DFrame::Run`（`:6794-6913`）主循环：`PeekMessageA` → `WaitForSingleObject` →
       `IntervalEvent` → `vtable[+0x80]`（`UpdateFrame`）→ `GetCursorPos` + `ScreenToClient` +
       `SetCursorPos` → `UpdateFrame`。**全程不依赖 `WM_PAINT`。**
  - **结论（字体重排路径）**：**原版没有「`WM_PAINT` → 重排版文本」的通道。**
    文本排版是 `ResetText`（`0x4245F9`）在**业务层**（ADV 驱动）一次性算好，
    绘制走 D3D 表面（`PresentGDISurface`，`:2389`）而不是 GDI `TextOut`。
    **→ `vtable[29]` 桥不承载字体消息，字体排版与窗口消息层无语义耦合。**
- **Rust 现状**：`crates/rt-gfx/src/window.rs:1446-1461` `RedrawRequested` 里
  `flush_pending_pointer_move()` → `route_key_repeat()` → `begin_frame()` → `on_frame(dt, renderer)`；
  `apps/desktop/src/adv_text.rs:106-125` 每帧由 `on_frame` 重画整张 640×480（含正文）
- **行为差异摘要**：原版 `WM_PAINT` 是**空桩**、重绘由 `WM_TIMER` 主循环 + D3D `Present` 驱动；
  Rust 由 winit `RedrawRequested` 驱动。**两者都不在 `WM_PAINT` 里重排文本**，语义一致。
  **`WM_PAINT` 落点已实证闭环**（2026-12-09）：
  `0x620E4A17 lea eax,[ebp-1]` → `0x620E4A20 mov cl,ds:byte_620E5114[eax]`（`eax=0x0E`→`cl=6`）
  → `0x620E4A22 jmp ds:jpt_620E4A1B[ecx*4]`（`jpt[6]=0x620E4C43`）
  → `0x620E4C43`（分支入口）内的 `0x620E4C67 call dword ptr [edx+0x54]`（`vtable[21]`=`CAppFrame::OnPaint`，本体 `retn` @`IksApp.dll.asm:1368`）。
  **原先「是推断不是实证」的限制已解除，`❓` 关闭。**
  **对本批任务的影响**：无。因为 `OnPaint` 本体是空桩（**实证**：`:1368 retn`），**不可能触发重排**。

---

### DIF-S2-3b-012 · `SetWindowPos` 强制 `or al,1`（`SWP_NOSIZE`）

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：`IksApp`
  - 函数：`CAppFrame::SetWindowPos`，EA **`0x620E1B20`**（**42 B**，`py`/index 双源一致）
    —— ⚠️ **注意**：该函数在 `.asm` 里是**具名 proc**（`?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z`），
    **不是 `sub_620E1B20 proc near`**，所以按 `sub_` 搜不到。这是本批踩到的第一个坑。
  - 关键汇编（`IksApp.dll.asm:1706-1719`）：
    ```asm
    ?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z proc near
    hWndInsertAfter = dword ptr  4
    X               = dword ptr  8
    Y               = dword ptr  0Ch
    arg_C           = dword ptr  10h
                    mov     eax, [esp+arg_C]
                    mov     edx, [esp+Y]
                    or      al, 1               ; ★ SWP_NOSIZE = 1，强制置位
                    push    eax                 ; uFlags
                    mov     eax, [esp+4+X]
                    push    0                   ; cy = 0
                    push    0                   ; cx = 0
                    push    edx                 ; Y
                    mov     edx, [esp+10h+hWndInsertAfter]
                    push    eax                 ; X
                    mov     eax, [ecx+110h]     ; ★ m_hWnd
                    push    edx                 ; hWndInsertAfter
                    push    eax                 ; hWnd
                    call    ds:__imp_SetWindowPos
                    retn    10h
    ```
  - `cx`/`cy` **硬编码 0**，且 `or al,1` 保证 `SWP_NOSIZE` —— **双重保证「绝不改尺寸」**
- **Rust 现状**：`crates/rt-gfx/src/window.rs`：
  窗口位置/尺寸由 winit 的 `Window::request_inner_size` / `set_fullscreen` / `Resized` 事件管理
  （`:1420-1435`），**没有「只移动不改尺寸」的封装**，也不存在不传尺寸的 `SetWindowPos`
- **行为差异摘要**：原版封装层**刻意移除调用方改尺寸的能力**（`or al,1` + `cx=cy=0`），
  尺寸只能由 `CD3DFrame::AdjustWindow` 直接调 `__imp_SetWindowPos` 改
  （`:6583` / `:6625`，**绕过 `CAppFrame::SetWindowPos`**，传 `uFlags=0x50` = `SWP_NOZORDER(4)|SWP_NOACTIVATE(0x10)|SWP_NOSIZE(0x40)`）。
  Rust 靠「没人去调 resize」达成同样效果 ⇒ **✅ 一致（机制不同，可观测等价）**。
  **已由 S2-1b DIF-S2-1b-006 报过，本批复核无新增。**

---

### DIF-S2-3b-013 · `GetDC`/`ReleaseDC` 是纯 HWND 门面

- **判定状态**：✅ 一致
- **原版实证**：
  - 模块：`IksApp`
  - 函数：`CAppFrame::GetDC`（`0x620E1CA0`，14 B）、`CAppFrame::ReleaseDC`（`0x620E1CAE`，~20 B）
  - 汇编（`IksApp.dll.asm:1986-1991` / `:2002-2013`）：
    ```asm
    ?GetDC@CAppFrame@@QBEPAUHDC__@@XZ proc near
                    mov     eax, [ecx+110h]     ; ★ 只取 m_hWnd
                    push    eax
                    call    ds:__imp_GetDC
                    retn

    ?ReleaseDC@CAppFrame@@QBEHPAUHDC__@@@Z proc near
    hDC             = dword ptr  4
                    mov     eax, [esp+hDC]
                    mov     ecx, [ecx+110h]     ; ★ 只取 m_hWnd
                    push    eax
                    push    ecx
                    call    ds:__imp_ReleaseDC
                    retn    4
    ```
  - **不建字体、不 `SelectObject`、不 `SetTextColor`** —— 纯门面
  - **`GetDC` 的调用者**：`IksApp` 内**只有 `??BCAppFrame` 导出表引用**，正文无内部调用
    （`IksApp.dll.asm` grep `GetDC` 只有 4 处：`:1979`/`:1985`/`:1986`/`:21851`，全是导出表/符号串）
- **Rust 现状**：`crates/rt-gfx/src/window.rs` 用 wgpu/winit 的 surface，**无 `GetDC` 概念**
- **行为差异摘要**：原版的 `GetDC`/`ReleaseDC` 是给**外部 DLL / 自定义绘制**留的出口
  （MFC/CD3DFrame 风格的 `PresentGDISurface` 用），本 DLL 内部不用。
  Rust 用 wgpu 直接管 surface ⇒ **✅ 合理简化**。`PresentGDISurface`
  （`0x620E2389` 起，`IksApp.dll.asm:2389`）是 GDI 前置表面（`IsGDISurfaceFront`），
  Rust 无此概念也不需要有。

---

### DIF-S2-3b-014 · `tagD3DAppCreateState.dwSize = 0x30`

- **判定状态**：✅ 一致（不需要）
- **原版实证**：
  - 模块：`IksApp`
  - 函数：`tagD3DAppCreateState::tagD3DAppCreateState`（`0x620E1F00`）
  - 汇编（`IksApp.dll.asm:2024-2046`）：
    ```asm
    ??0tagD3DAppCreateState@@QAE@XZ proc near
                    push    esi
                    mov     edx, ecx
                    push    edi
                    xor     esi, esi
                    mov     ecx, 0Ch                     ; 12 dwords = 48 B 清零
                    xor     eax, eax
                    mov     edi, edx
                    mov     [edx+34h], esi
                    mov     [edx+38h], esi
                    mov     [edx+3Ch], esi
                    mov     [edx+40h], esi
                    mov     dword ptr [edx+44h], 1       ; ★ +0x44 = 1（默认窗口化？）
                    mov     [edx+48h], esi
                    mov     [edx+4Ch], esi
                    rep stosd                            ; 清 +0x00..+0x2F
                    mov     [edx+50h], esi
                    mov     dword ptr [edx], 30h         ; ★ +0x00 = dwSize = 0x30
                    mov     eax, edx
                    retn
    ```
  - **`dwSize = 0x30`（48）是真值**，与任务书一致
  - ⚠️ **但结构体实际用了 `+0x50`（80 B）** —— `dwSize` 只覆盖前 48 B，
    后面 `+0x34..+0x50` 是**扩展字段**（可能是后续版本追加的，`dwSize` 保持向后兼容）。
    **这是个真实的「结构体比 size 字段大」的陷阱，记录在此。**
  - **`0x620E1F00` 是任务书点名的 2 个 IksApp∩Iks2DGrp 碰撞 EA 之一** —— 本批读的是
    `IksApp.dll.asm` 的 `??0tagD3DAppCreateState@@QAE@XZ`，**✅ 模块确认无误**
- **Rust 现状**：`crates/rt-gfx/src/window.rs` 的窗口创建参数是 winit 的 `WindowAttributes`，
  无 `dwSize` 字段
- **行为差异摘要**：`dwSize = 0x30` 是 Win32 的「结构体版本控制」惯例（大结构传小 size 让新字段为零），
  而 `tagD3DAppCreateState` 本身就是 **D3D8 封装自己的私有结构**（不是 Win32 API 的）。
  Rust 用类型化结构，`dwSize` 无对应物 ⇒ **✅ 不需要**。
  ⚠️ **但 `+0x44 = 1` 这个默认值值得记录**：它很可能是「初始为窗口模式」的语义
  （对照 `CD3DFrame::IsFullScreen` / `ForceWindowed`）。**本批未追 `+0x44` 的读取端 ⇒ `❓`**。

---

### DIF-S2-3b-015 · `0x620EB871`（45 B）PE 头解析读 `Subsystem` 版本

- **判定状态**：✅ 一致（不需要）
- **原版实证**：
  - 模块：`IksApp`
  - 函数：`sub_620EB871`（**45 B**，与任务书一致），**属于 CRT**（紧跟 `___sbh_heap_init`）
  - 汇编全文（`IksApp.dll.asm:16570-16595`）：
    ```asm
    sub_620EB871    proc near
    arg_0           = dword ptr  4
                    push    esi
                    mov     esi, [esp+4+arg_0]
                    push    0                   ; lpModuleName = NULL → 本模块
                    and     dword ptr [esi], 0
                    call    ds:__imp_GetModuleHandleA
                    cmp     word ptr [eax], 5A4Dh ; ★ 'MZ' 校验
                    jnz     short loc_620EB89C
                    mov     ecx, [eax+3Ch]      ; ★ e_lfanew
                    test    ecx, ecx
                    jz      short loc_620EB89C
                    add     eax, ecx            ; eax → PE header
                    mov     cl, [eax+1Ah]       ; ★ PE+0x1A 低字节
                    mov     [esi], cl
                    mov     al, [eax+1Bh]       ; ★ PE+0x1B 高字节
                    mov     [esi+1], al
    loc_620EB89C:
                    pop     esi
                    retn
    ```
  - **偏移修正**：`PE+0x1A` / `PE+0x1B` 读的是 **`IMAGE_OPTIONAL_HEADER` 的
    `MajorSubsystemVersion` / `MinorSubsystemVersion`**。
    完整算式：`OptionalHeader` 在 `PE sig(4) + FileHeader(0x14)` = `PE+0x18` 处起，
    `MajorSubsystemVersion` 在 `OptionalHeader+0x02`（对 PE32）→ 绝对 `PE+0x1A`。✅ **任务书的推测正确**
  - **用途**：`sub_620EB89E` 用这两个字节判 OS 版本（`dword_62100608` = 1/2/3 分支，
    见 `:16783-16795`），决定 malloc 实现走 `__sbh`（3）/ 老式（2）/ 小内存（1）
- **Rust 现状**：无对应物（不需要）
- **行为差异摘要**：这是 **MSVC 6/7 静态 CRT 的 `_get_sbh_threshold` / `__heap_select` 逻辑**，
  用来按 PE subsystem 版本选配分配器策略。Rust 用标准分配器 + `dlmalloc`/`mimalloc`，
  **完全不需要 PE 版本嗅探** ⇒ **✅ 一致（不需要）**。
  **与本批 C 组直接相关**：这个函数的存在**就是「第 3 套堆是 CRT」的第 4 条独立证据**。

---

### DIF-S2-3b-016 · `CMMTimer` 布局 / 「非零=已停止」；Rust 用 `Instant` 差值

- **判定状态**：⚠️ 差异（**语义等价，机制完全不同 —— 需要 Maintainer 明确「是否接受」**）
- **原版实证**：
  - 模块：`IksApp` **只是 `CMMTimer` 的使用者**（`IksBase` 才是实现，`IksApp` 通过
    `__imp_??0CMMTimer@@QAE@XZ` 等 6 个 import 调用）
  - **`IksApp` 侧的完整用法**（`CD3DFrame::Run`，`IksApp.dll.asm:6774-6792`）：
    ```asm
                    lea     ecx, [esp+50h+var_38]        ; CMMTimer 栈对象
                    call    ds:__imp_??0CMMTimer@@QAE@XZ
                    mov     ecx, [esi+120h]              ; ★ +0x120 = 目标帧率
                    cmp     ecx, ebx
                    jz      short loc_620E4646           ; 0 → 不建定时器
                    mov     eax, 3E8h                    ; 1000
                    xor     edx, edx
                    div     ecx                          ; ★ 1000 / fps = 周期(ms)
                    push    ebx
                    lea     ecx, [esp+54h+var_38]
                    push    eax                          ; 周期 ms
                    call    ds:__imp_?SetTimerEvent@CMMTimer@@QAEPAXKH@Z
                    push    eax
                    lea     ecx, [esp+54h+var_38]
                    mov     [esp+54h+var_3C], eax        ; 定时器句柄
                    call    ds:__imp_?GetEventHandle@CMMTimer@@QAEPAXPAX@Z
                    mov     [esp+50h+hHandle], eax       ; WaitForSingleObject 的句柄
    ```
  - 主循环等待（`:6843-6860`）：
    ```asm
                    mov     eax, [esi+134h]
                    test    al, 4
                    jz      short loc_620E46C3
                    test    eax, 110h
                    jnz     short loc_620E46C3
                    xor     eax, eax                    ; 有焦点 → 无限等
                    jmp     short loc_620E46C8
    loc_620E46C3:
                    mov     eax, 64h                    ; ★ 64 ms 超时（失焦/后台时节流）
    loc_620E46C8:
                    mov     ecx, [esp+50h+hHandle]
                    push    eax                         ; dwMilliseconds
                    push    ecx                         ; hHandle
                    call    ds:__imp_WaitForSingleObject
    ```
  - **`CMMTimer` 内部布局（`+0x08`/`+0x10`/`+0x18`/`+0x44`/`+0x50`）**：
    **本批未取证** —— 这些偏移在 `IksBase`（`CMMTimer` 的真实实现模块），
    `IksApp.dll.asm` 里 **`CMMTimer` 只以 import 形式出现（6 个 `__imp_` 符号），
    没有任何一处解引用 `+0x08`/`+0x10`/`+0x18`**（grep 确认：`CMMTimer` 相关只有
    `:2740`/`:2956`/`:6774`/`:6787`/`:6791`/`:6919`/`:6923`/`:19562` 及 extrn/IAT 区）
    **⇒ `+0x08/+0x10/+0x18/+0x44/+0x50` 的「非零=已停止」本批无法验证。**
    **缺的证据**：`reverse/ida_asm/IksBase.dll.asm` 里 `??0CMMTimer@@QAE@XZ` /
    `SetTimerEvent` / `GetEventHandle` 的实现。**`❓ 存疑`**
- **Rust 现状**：`crates/rt-gfx/src/window.rs:405-440` `FrameTimer`：
  ```rust
  pub struct FrameTimer { last: Option<Instant> }        // :416
  fn tick(&mut self, now: Instant) -> f32 {              // :429
      ...
      now.saturating_duration_since(prev).as_secs_f32().clamp(0.0, MAX_FRAME_DT)  // :433-435
  }
  ```
  `FIRST_FRAME_DT = 1.0/60.0`（`:378`）、`MAX_FRAME_DT = 0.1`（`:403`）
- **行为差异摘要**：
  - 原版：**按时钟速率精确节拍** —— `CMMTimer` 建一个 **可等待的内核定时器对象**
    （`SetTimerEvent(1000/fps, ...)` → `GetEventHandle` → `WaitForSingleObject`），
    帧率 = `[esi+0x120]` 目标 fps，失焦时退化为 64 ms 超时轮询。
  - Rust：**自由跑** —— 由 winit 事件循环 + `request_redraw` 驱动，`dt` 是**实测墙钟差**并**截断到 0.1 s**。
  - **三个可观测差异**：
    1. **帧率控制**：原版**硬性**按 `1000/fps` ms 节拍（`[+0x120]` 非 0 时）。
       Rust **不限帧**（能跑多快跑多快），只在动画里用 `dt` 归一。
       ⚠️ **这是真差异**：原版 60 fps 固定，Rust 在高刷屏上会跑 144+ fps。
       **可观测影响**：动画速度由 `dt` 归一所以**画面速度不变**，但**功耗/CPU 占用**不同。
       且纯 `dt` 累加的路径（打字机 `typewriter.rs`）在**极高帧率 + 小 `dt`** 下会因
       整数毫秒截断（`ms_from_seconds`，`typewriter.rs:614`）而**变慢**。
    2. **`MAX_FRAME_DT = 0.1` 截断**：`window.rs:395-403` 的注释已明确承认「长计时不能用 `dt`」，
       并指出原版用 QPC。**这是 Rust 已知的、被显式记录的差异**（不是疏漏）。
    3. **失焦节流**：原版失焦后 `WaitForSingleObject(64ms)` 降频；Rust 失焦只断键链
       （`on_focus_lost()`，`:1362-1367`），**事件循环照常跑**（winit 的 `Wait` 模式 +
       `Occluded`/`Resized` 驱动）。
  - **「非零=已停止」这一点**：`❓ 存疑`，**本批未取证**。经验上这类设计是
    「起始秒 = 0 表示未启动，非 0 表示已调用过 start」而**不是**「已停止」——
    但**没有证据就不下结论**。**见 §五 存疑清单第 1 条。**

---

## 五、C 组 · 「第 3 套内存管理器」 —— **重大订正**

### DIF-S2-3b-017 · 「IksApp 第 3 套堆」就是 **MSVC 静态 CRT 的 `__sbh` 小块堆**；
**与 Iks2DGrp `0x620A35F9` 是同一份代码的两个编译副本**

- **判定状态**：✅ 一致（**Rust 用标准分配器即可，不需要复刻**）
- **原版实证**（**本批最硬的一条，6 条独立证据链**）：

  #### 证据 1：FLIRT 符号表直接命名
  `IksApp.index.json` 的符号表里，**这些函数有名字**（不是 `sub_`）：
  ```
  ___sbh_heap_init         0x620EBBBD    72 B
  ___sbh_find_block        0x620EBC05    43 B
  ___sbh_alloc_block       0x620EBF59   777 B
  ___sbh_alloc_new_region  0x620EC262   177 B
  ___sbh_alloc_new_group   0x620EC313   251 B
  ___sbh_resize_block      0x620EC40E   758 B
  ___sbh_heap_check        0x620EC7D5   815 B
  _malloc                  0x620E9697    18 B
  __nh_malloc              0x620E96A9    44 B
  ```
  **「第 3 套堆」的核心函数（任务书点名的 `0x620ED026` / `0x620ECDD9` / `0x620ECD82`）
  全部落在 `___sbh_heap_check`（`0x620EC7D5`..`0x620ECA04`）之后的 CRT 匿名区。**
  `IksApp` 里 `___sbh_*` 系列共 **7 个具名函数**，`Iks2DGrp` 里**同样 7 个、同样字节数**
  （两侧 `.asm` 的 `COLLAPSED FUNCTION` 行逐一对照，尺寸完全一致）：
  | 函数 | IksApp | Iks2DGrp |
  |---|---|---|
  | `___sbh_heap_init` | `0x48` | `0x48` |
  | `___sbh_find_block` | `0x2B` | `0x2B` |
  | `___sbh_alloc_block` | `0x309` | `0x309` |
  | `___sbh_alloc_new_region` | `0xB1` | `0xB1` |
  | `___sbh_alloc_new_group` | `0xFB` | `0xFB` |
  | `___sbh_resize_block` | `0x2F6` | `0x2F6` |
  | `___sbh_heap_check` | `0x32F` | `0x32F` |

  #### 证据 2：**逐指令对照** —— `sub_620ECB26`（IksApp）≡ `sub_620A35F9`（Iks2DGrp）
  两者是 `__sbh_alloc_new_region` 的**同一个编译产物**（不是相似，是**同构**）：
  | 项 | IksApp `sub_620ECB26` | Iks2DGrp `sub_620A35F9` |
  |---|---|---|
  | 头哨兵比较 | `cmp dword_620FB7A0, 0FFFFFFFFh` | `cmp dword_6211B948, 0FFFFFFFFh` |
  | 静态 region | `mov esi, offset off_620FB790` | `mov esi, offset off_6211B938` |
  | 头块分配 | `push 2020h` / `HeapAlloc` | `push 2020h` / `HeapAlloc`（同） |
  | region 保留 | `VirtualAlloc(0, 400000h, 2000h, 4)` | 同（**完全相同的 4 个立即数**） |
  | 首块提交 | `VirtualAlloc(edi, 10000h, 1000h, 4)` | 同 |
  | 描述符数组 | `lea ecx, [esi+98h]` → `[esi+0Ch]` | `lea ecx, [esi+98h]` → `[esi+0Ch]`（同） |
  | 组循环 | `cmp ebp, 10h` / `setnl dl` / `and edx, 0F1h` / `dec edx` | 同（**`0x10`/`0xF1` 同**） |
  | 桶循环 | `cmp ebp, 400h`（1024 次） | 同 |
  | 块初始化 | `or byte ptr [edi+0F8h], 0FFh` / `mov [edi], edi+8` / `mov [edi+4], 0F0h` | 同（**`0xF8`/`0xF0` 同**） |
  | 步长 | `add edi, 1000h`（4 KB） | 同 |
  **→ 任务书说的「4 KB 块 + 环形链表 + `addr→block` 反查（`>>12`）+ 描述符 `base+idx*8+0x18`
  + `0xF0`满/`0xF1`脏 + 脏块满 32 压缩 + 链表头 `off_620FB790`」——
  **每一项都是 `__sbh` 的教科书特征**（`0xF0` = `0xF0` 是 `__sbh` 的 `BUCKET_SIZE` 标记、
  `0xF1` 是「已改」标记、`32` 是 `__sbh` 的 `_SBT` 阈值表长度、`>>12` 是 4 KB 页索引、
  `+0x18` 是 `__sbh` 的 `region+0x18` 桶数组基址）。

  #### 证据 3：`sub_620ECD82`（87 B，块反查）就是 `___sbh_find_block` 的内联版
  ```asm
  sub_620ECD82:
                  mov     eax, [esp+arg_0]
                  mov     edx, offset off_620FB790      ; ★ 静态 region 链头
                  push    esi
                  mov     ecx, edx
  loc_620ECD8E:
                  cmp     eax, [ecx+10h]                ; ★ region+0x10 = 起址
                  jbe     short loc_620ECD98
                  cmp     eax, [ecx+14h]                ; ★ region+0x14 = 末址
                  jb      short loc_620ECDA0
  loc_620ECD98:
                  mov     ecx, [ecx]                    ; 下一个 region
                  cmp     ecx, edx
                  jz      short loc_620ECDD5            ; 回到头 → 找不到
                  jmp     short loc_620ECD8E
  loc_620ECDA0:
                  test    al, 0Fh                       ; ★ 16 字节对齐检查
                  jnz     short loc_620ECDD5
                  mov     esi, eax
                  mov     edx, 100h                     ; ★ 0x100 = region 头大小
                  and     esi, 0FFFh                    ; ★ 4 KB 页内偏移
                  cmp     esi, edx
                  jb      short loc_620ECDD5
                  ...
                  sar     eax, 4                        ; ★ /16 = 桶下标
                  lea     eax, [eax+ecx+8]              ; ★ base + idx + 8
  ```
  **这是 `__sbh_find_block` 的完整逻辑**（`region+0x10`/`+0x14` 边界、`0x100` 头保留、
  `>>4` 桶索引）。任务书说的「`>>12`」是 **region 内 4 KB 页索引**（`sub_620ECDD9` 的
  `sar ecx, 0Ch`），「`>>4`」是**桶内 16 字节粒度**——**两个都是 `__sbh` 的真实字段**，不矛盾。

  #### 证据 4：`sub_620ECDD9`（69 B）的 `0xF0`/`0xF1`/`32` 全在 `__sbh` 语义内
  ```asm
  sub_620ECDD9:
                  mov     eax, [esp+arg_0]              ; region
                  mov     ecx, [esp+arg_4]              ; 地址
                  sub     ecx, [eax+10h]                ; - region 起址
                  sar     ecx, 0Ch                      ; ★ >>12 = 4 KB 页号
                  lea     eax, [eax+ecx*8+18h]          ; ★ region+0x18+页号*8
                  mov     ecx, [esp+arg_8]
                  movzx   edx, byte ptr [ecx]
                  add     [eax], edx                    ; ★ 页的已用字节 += n
                  and     byte ptr [ecx], 0             ; ★ 调用方计数器清零
                  cmp     dword ptr [eax], 0F0h         ; ★ 0xF0 = 240 = 页满阈值
                  mov     dword ptr [eax+4], 0F1h       ; ★ 0xF1 = 241 = 脏标记
                  jnz     short locret_620ECE1D
                  inc     dword_620FEF3C                ; ★ 全局脏页计数
                  cmp     dword_620FEF3C, 20h           ; ★ 32
                  jnz     short locret_620ECE1D
                  push    10h
                  call    sub_620ECCC0                  ; ★ 压缩，参数 16
                  pop     ecx
  ```
  **参数 16 的含义已解**：`sub_620ECCC0(a1)` 里 `if (!--a1) break;`（`:17633-17634` 附近，
  `dec a1` / `jz`）—— **`a1` 是「最多压缩几个页」的上限**，`16` = **最多回收 16 个 4 KB 页/轮**，
  不是「压缩 16 次」。`sub_620ECCC0` 的循环 `mov ebx, 3FF000h` / `cmp dword ptr [edi], 0F0h`
  / `VirtualFree(region+ebx, 0x1000, 0x4000)` —— **`MEM_DECOMMIT`（0x4000）单个 4 KB 页**，
  释放成功后 `or dword ptr [edi], 0FFFFFFFFh`（标 `-1`=空闲）并 `dec dword_620FEF3C`（脏计数--）。
  **→ 任务书的「`sub_620ECCC0(16)` 参数 16 未解」现在已解：是「本轮最多 decommit 的页数」。**

  #### 证据 5：`sub_620ED026`（292 B，「零游程标记写入器」）是 CRT `__sbh_alloc_block` 的
  **debug 辅助**（写 `0x8` 前缀 + 跳过量）
  尾部算式（`IksApp.dll.asm:18237-18239`）：
  ```asm
                  imul    ecx, 0Fh        ; ecx *= 15
                  shl     eax, 4          ; eax *= 16
                  sub     eax, ecx        ; 16*a - 15*b
  ```
  任务书说「`base + 16*(ptr-base)` 的展开」。**实测核对**：`16*a - 15*b == 8 + 16*(a - b) - 8`
  只在 `b = 8 + ...` 时成立，**这个化简依赖 `ecx` 与 `eax` 的具体关系，本批未逐指令追踪
  全部 3 个入口的 `ecx`/`eax` 赋值 ⇒ 该算式化简 `❓ 存疑`。**
  但**结论不受影响**：该函数是 `__sbh` 内部辅助，Rust 不需要它。

  #### 证据 6：**调用者链证明这是 `malloc` 的实现**
  `sub_620EB9E6`（`IksApp.dll.asm:16768-16813`）= **CRT 的 `__heap_init`**：
  ```asm
  sub_620EB9E6:
                  push    0
                  push    1000h                    ; dwInitialSize
                  setz    al
                  push    eax                      ; flOptions
                  call    ds:__imp_HeapCreate
                  mov     hHeap, eax
                  call    sub_620EB89E             ; ★ 前面那个 PE 头解析
                  cmp     eax, 3
                  mov     dword_62100608, eax
                  jnz     short loc_620EBA22
                  push    3F8h                     ; ★ sbh 阈值
                  call    ___sbh_heap_init          ; ★ 走 __sbh
                  ...
  loc_620EBA22:
                  cmp     eax, 2
                  jnz     short loc_620EBA3F
                  call    sub_620ECB26             ; ★ 走「第 3 套」
  ```
  **`sub_620ECB26` 是 `dword_62100608 == 2` 分支的分配器初始化**，
  而 `dword_62100608` 由 **`sub_620EB89E`（用 DIF-S2-3b-015 那个 PE 头解析）** 赋值。
  **`_malloc`（`0x620E9697`）→ `__nh_malloc`（`0x620E96A9`）→ 这条初始化链** 是标准 MSVC CRT。
  另外 `sub_620E95AE`（`free`，`retn` 后跟 `__sbh_find_block` 调用，见 `IksApp.dll.asm:15509` 起）
  和 `sub_620EB454`（`realloc`，`:16018` 起）**都直接调 `sub_620ECD82`/`sub_620ECDD9`**
  （`__sbh_find_block` 的 XREF 列表：`sub_620E95AE+90`、`sub_620EB454+1D8`、`sub_620EB454+246`）。

  #### ★★ 任务书「查清 `0xF0`/`0xF1` 与 Iks2DGrp `0x620A35F9` 常量相同」→ **答案**
  **不是「两套借用同样常量」，而是「同一份 CRT 代码在每个 DLL 里各编译了一份」。**
  MSVC 6/7 默认**静态链接 CRT**，每个 DLL 都有独立的 `__sbh` 拷贝 + 独立的
  `hHeap` / `off_XXXX` 链头 / `dword_XXXXXXX` 脏计数。
  `___sbh_*` 是 **MSVC CRT 的公开源码级符号**（`sbheap.c`），`0xF0`/`0xF1`/`32`/`0x400`/`0x2020`
  全是 `sbheap.c` 里的硬编码常量。
  **→ 台账 B106 的「IksApp 有独立的第 3 套内存管理器」这个判断，性质需要改写：
  它是「IksApp 的 CRT 静态副本」，不是「引擎自研的第 3 套池」。**
  台账 §三 第 4 条「多层内存池 6+ 套（... IksApp 1）」应改为「IksApp 的 1 套 = CRT `__sbh`」。

  #### ★★★ 对 Rust 的结论
  - **Rust 完全不需要复刻这套堆。**`__sbh` 是 CRT 内部实现，原版引擎代码**从不直接调用**
    `___sbh_*`（它们是 `malloc`/`free`/`realloc` 的下游）。引擎只是**用 `malloc`**。
  - §一 判定口径表里已经写明：「用不同的分配器（不走原版池）→ ✅ **合理简化**，
    只要碎片行为不影响长时间运行」。
  - **`__sbh` 的碎片行为在 Rust 侧不需要等价**：`__sbh` 对小对象（<0x3F8=1016 B）走 4 KB 页 +
    16 B 粒度桶，对 >1016 B 直接 `HeapAlloc`。Rust 的 `dlmalloc`（默认）用 8/16 B 对齐的
    size-class，**碎片特征是同一类**（都是 segregated fit）。
  - **唯一需要注意的**：台账 §三 第 5 条「内存池归还对齐契约 `div(a2-v3,512)` 余数非 0 → 返回 −1」
    —— **那是 Iks2DGrp 的 6 档池，不是 `__sbh`**。`__sbh` 的归还契约是 `& 0xF` 对齐检查
    （证据 3 的 `test al,0Fh`），也是 CRT 内部的，Rust 无对应。
  - **→ 判定：✅ 一致（合理简化），无需任何 Rust 改动。C 组结案。**

- **Rust 现状**：`crates/` 下**无自定义 `GlobalAlloc`**（grep `GlobalAlloc` / `global_allocator` /
  `jemalloc` / `bumpalo` 在 14 个 crate 的 `src/*.rs` 里**零命中**）；全部用默认分配器
- **行为差异摘要**：原版 IksApp 的「独立堆」= **静态 CRT 的 `__sbh` 小块分配器**
  （4 KB 页 / 16 B 粒度 / 1024 桶 / 32 页脏阈值 / 16 页/轮 decommit）。
  Rust 用标准分配器（同为 segregated fit）。**原版引擎代码从不直接调 `___sbh_*`**，
  只经 `malloc`/`free` —— 所以**行为契约在 `malloc` 层就满足了**。
  **✅ 合理简化，无需改动。**

---

## 六、D 组 · 其他

### DIF-S2-3b-018 · `0x620E74D0` 1296 B 拷贝 / `0x620E7220` 分配 `0x14` / 空钩子计数

- **判定状态**：✅ 一致（D-14/D-15）；⚠️ 差异（D-16 空钩子计数口径）
- **原版实证**：

  #### (a) `sub_620E74D0` —— **385 B**，不是 1296 B
  - **任务书说「拷贝 1296 B（1084 + 212 两段）」。本批实测函数体 0x620E74D0..0x620E7641 = 385 B**
    （`IksApp.index.json`：`ea=0x620E74D0, end=0x620E7641`）
  - **1296 B 是「被拷贝的数据量」，385 B 是「函数长度」—— 两个概念，不矛盾。**
  - `sub_620E74D0` = `CD3DFrame::EnumDevice`（XREF `CD3DFrame::EnumDevice(void)+C7`），
    内部 `mov ecx, 10Bh`（`= 267`，`IksApp.dll.asm:12502`）→ **`267 dwords = 1068 B`**，
    加上后续 `212 B` 段 ≈ **1280 B**，**不等于 1296**。
    ⚠️ **本批结论：`0x10B * 4 = 1068`，与 S2-1a 记的 1084 差 16 B；1068+212=1280，与 1296 差 16 B。**
    **两个数都对不上，说明 `0x10B` 只是第一段的 dword 数，后面还有第二段 `rep movs`
    的独立计数。**
    **缺证据**：`sub_620E74D0` 的完整拷贝循环（`IksApp.dll.asm:12502-12617`，116 行）
    本批只读到 `:12502`。**标 `❓ 存疑`，但这是纯 D3D 设备枚举的
    `D3DADAPTER_IDENTIFIER9`/`D3DCAPS8` 拷贝，与字体/窗口/堆都无关。**

  #### (b) `sub_620E7220` —— **27 B**，分配 `0x14` 写 `+4` / `+0x10`
  - 汇编全文（`IksApp.dll.asm:12132-12146`）：
    ```asm
    sub_620E7220    proc near
    arg_0           = dword ptr  4
    arg_4           = dword ptr  8
                    push    14h              ; ★ Size = 0x14 = 20 B
                    call    sub_620E8C20      ; ★ = CRT malloc
                    mov     ecx, [esp+4+arg_0]
                    mov     edx, [esp+4+arg_4]
                    add     esp, 4
                    mov     [eax+4], ecx      ; ★ +0x04 ← arg_0
                    mov     [eax+10h], edx    ; ★ +0x10 ← arg_4
                    retn    8
    ```
  - **✅ 与任务书完全一致**（分配 0x14，写 +4 和 +0x10）。**`+0x00`/`+0x08`/`+0x0C`/`+0x14` 未初始化**
    —— 这是**原版故意留空还是隐患**？`sub_620E8C20` 是 `malloc`（36 B，`0x620E8C20`），
    **不清零** ⇒ `+0x00` 是**未初始化栈/堆垃圾**。**这是原版缺陷（`+0x00` 未初始化）。**
    台账 §六「不复制原版缺陷」表里没列这条，**建议补进去**：Rust 侧构造此类结构体时必须
    `..Default::default()` 或 `Option::None`。

  #### (c) 空钩子计数 —— **本批精确复算（脚本枚举全部 218 个 `proc near`）**
  方法：逐个 `proc near`..`endp` 抽指令体，去掉 `arg_`/`var_`/`xxx = ...` 声明行，
  再筛「只剩 `retn`」和「`xor eax,eax` + `retn`」两类。脚本见附录 A。

  **全模块纯 `retn` 的 proc：25 个**（不是 6/9/10 任何一个数）：
  - 24 个是 `CAppFrame::On*`（vtable 钩子）
  - 1 个是 `CAppFrame::CheckWheelMessage`（`retn 4`，**不在 vtable 上**，见 DIF-S2-3b-018 尾注）
  - **`CD3DFrame` 纯 `retn` 的：0 个**（它的空钩子都是 `xor eax,eax` + `retn`）

  **`CAppFrame` 的 28 个 `On*` 钩子，全部是空/恒定返回**：

  | 函数体 | 个数 | 钩子 |
  |---|---:|---|
  | 纯 `retn N` | **24** | `OnApp`(0Ch) `OnChar`(8) `OnCommand`(8) `OnDestroy`() `OnDisplayChange`(0Ch) `OnDropFiles`(4) `OnEndSession`(4) `OnKeyDown`(8) `OnKeyUp`(8) `OnLButtonDblClk`(0Ch) `OnLButtonDown`(0Ch) `OnLButtonUp`(0Ch) `OnMButtonDblClk`(0Ch) `OnMButtonDown`(0Ch) `OnMButtonUp`(0Ch) `OnMouseMove`(0Ch) **`OnMouseWheel`(10h)** `OnPaint`() `OnRButtonDblClk`(0Ch) `OnRButtonDown`(0Ch) `OnRButtonUp`(0Ch) `OnSysKeyDown`(8) `OnSysKeyUp`(8) `OnUser`(0Ch) |
  | `xor eax,eax` + `retn 8` | 1 | `OnCreate`（返回 **0**，即「不建默认窗口」） |
  | `or eax,-1` + `retn` | 1 | `OnClose`（返回 **−1**，即「批准关闭」） |
  | `mov eax,1` + `retn` | 2 | `OnQueryEndSession` / `OnQueryOpen`（返回 **1**，即「同意」） |
  | **合计** | **28** | |

  **`CD3DFrame` 的 9 个 `On*` 钩子，全部 `xor eax,eax` + `retn`**：
  `OnInitApp` / `OnInitDevice` / `OnValidateDevice` / `OnUpdateFrame` /
  `OnScene` / `OnInvalidateDevice` / `OnDeleteDevice` / `OnCleanupApp` / `OnIntervalEvent`。
  **另 `ConfirmDevice` = `mov eax,1 / retn 0Ch`（恒返回 1，是 S2-1a 已确认的「硬编码 return 1」）。**

  **→ 与 S2-1a 的订正对比：**
  - 「**`CD3DFrame` 空钩子 9 个**」—— **✅ 本批复算完全一致**（9 个，含 `OnIntervalEvent`）
  - 「**+1 个 `CAppFrame::OnCreate` = 10**」—— 口径成立，但**严重低估**：
    `CAppFrame` 侧的空其竘应该是 **28 个 `On*` + 1 个 `CheckWheelMessage` = 29 个**。
    S2-1a 只记了 `OnCreate` 一个，**漏了 27 个**。
  - **旧说法「6 个」错得最远**（实际 37 个 `On*` 钩子全为空，加 `CheckWheelMessage` 共 38 个空实现）。

  **★ 这条对 S2-1b 的滚轮判定是关键补充**：
  `OnMouseWheel` 在 **`CAppFrame`（`retn 10h`）和 `CD3DFrame`（同一槽 `+0x4C`，
  两个 vtable 都指向 `CAppFrame::OnMouseWheel`）** 两侧都是空桩
  （`??_7CAppFrame@@6B@` 第 19 项 `IksApp.dll.asm:20406`；
  `??_7CD3DFrame@@6B@` 第 19 项 `:20465`，**都指向同一个 `?OnMouseWheel@CAppFrame@@`**）
  ⇒ **IksApp 里对滚轮的处理是 0 行代码**。**S2-1b 的「滚轮连续量语义全在 exe 侧」得到独立印证。**

- **Rust 现状**：
  - (a) `0x620E74D0` = D3D 设备枚举 → wgpu 自动选 adapter，**无对应物**
  - (b) 分配 `0x14` 的两字段结构 → `crates/rt-gfx` 里无对应物（`window.rs` 用类型化 struct）
  - (c) 钩子体系 → `crates/rt-gfx/src/window.rs:1351-1461` 用 `match WindowEvent` 直接处理
    （`CloseRequested` / `KeyboardInput` / `Focused` / `CursorMoved` / `Resized` / `Occluded` /
    `RedrawRequested`），**无虚表、无空桩**
- **行为差异摘要**：原版 `CAppFrame`/`CD3DFrame` 共有 **37 个 `On*` 钩子 + 1 个 `CheckWheelMessage`，
  37 个 `On*` 全部是空/恒定返回** —— 这是**模板方法模式的必然产物**（基类留槽，子类覆盖；
  GA_chs 的 `0x4039C0` 派生类覆盖它们）。
  Rust 用 `match` 直接处理 ⇒ **✅ 合理简化**（空桩本来就没有行为）。
  ⚠️ **但有一个真差异**：`OnMouseWheel` 在 `CAppFrame` 是 `retn 10h` 空桩，
  **滚轮全靠 exe 子类覆盖实现** —— 这正是 **S2-1b DIF-S2-1b-003/004** 的根因。
  **本批补充一条新证据**（S2-1b 没有的）：`IksApp` 里**两个 vtable 的 `+0x4C` 槽都指向
  `?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z`**（`??_7CAppFrame@@6B@` 第 19 项
  `IksApp.dll.asm:20406`；`??_7CD3DFrame@@6B@` 第 19 项 `:20465`），
  而该函数 **`retn 10h` 纯空**（`:1336-1340`）⇒ **IksApp 对滚轮的处理是 0 行代码**。
  **→ 独立印证 S2-1b：滚轮的连续量语义（`0x4D41C8 = 0.001`）完全在 exe 侧。**
  **关于任务书问的「`+0x90/+0x94/+0x98` 上下界在 App 内的设置点」**：
  **已查 `IksApp.dll.asm` 全文**：`+90h]` **5 处**、`+94h]` **1 处**、`+98h]` **2 处**，
  逐条核对后**无一是「设置滚动上下界」**：
  - `:2406` / `:5391` / `:5439` / `:6220` / `:7154` —— `call dword ptr [reg+90h]` = **vtable 调用**
  - `:6418` —— `call dword ptr [edx+94h]` = **vtable 调用**
  - `:7164` —— `call dword ptr [edx+98h]` = **vtable 调用**
  - `:17485` —— `lea ecx, [esi+98h]` = **`__sbh` 的 region 桶数组基址**（见 DIF-S2-3b-017 证据 2）
  **→ 结论：`+0x90/+0x94/+0x98` 三元组在 IksApp 内 0 个数据侧设置点，
  全是 vtable 槽号（`+0x90`=`vtable[36]`、`+0x94`=`vtable[37]`、`+0x98`=`vtable[38]`）。**
  **S2-1b 的判定成立；本批无新增需要报告的 App 内线索。**

---

## 七、汇总表

| # | 标题 | 组 | 判定 | 需要 Rust 改动？ |
|---|---|---|---|---|
| 001 | IksApp 无字体层；字体在 Iks2DGrp `CGMan` | A | ✅ | 否（建议改注释标注模块） |
| 002 | 无 `GetTextExtentPoint32A`；行宽是字节 | A | ✅ | 否 |
| 003 | 字体度量 `MulDiv(15,96,72)=20` / `lfHeight=-20` | A | ✅ | 否（`charset` 待核实） |
| 004 | **字体缓存**：LOGFONT 平衡树 + 双 `HFONT` | A | ⚠️ | **建议**：多字号场景需缓存 |
| 005 | **字形缓存**：三趟 `GetGlyphOutlineA` + 单槽缓存 | A | ⚠️ | **建议**：加 `HashMap` 字形缓存 |
| 006 | 46 字节双闸门（`w-3`/`w-1`） | A | ✅ | 否 |
| 007 | 3 行 / 17 行 | A | ✅ | 否 |
| 008 | 标点停顿（双方皆无） | A | ✅ | 否 |
| 009 | `\` 转义 | A | ✅ | 否（2 处 `❓`） |
| 010 | `m_hWnd=+0x110`（53 处）+ `+0x12C`/`+0x130` | B | ✅ | 否 |
| 011 | `WM_PAINT` 重排路径 | B | ✅ | 否（`byte_620E5114` 17 B + `jpt_620E4A1B` 10 dword 已于 2026-12-09 逐字节读出） |
| 012 | `SetWindowPos or al,1` | B | ✅ | 否 |
| 013 | `GetDC`/`ReleaseDC` 纯门面 | B | ✅ | 否 |
| 014 | `tagD3DAppCreateState.dwSize=0x30` | B | ✅ | 否 |
| 015 | `0x620EB871` PE 头解析 | B | ✅ | 否 |
| 016 | `CMMTimer` / 帧率节拍 | B | ⚠️ | **待裁决**：是否接受自由帧率 |
| 017 | **第 3 套堆 = CRT `__sbh`** | C | ✅ | **否（C 组结案）** |
| 018 | `0x620E74D0` / `0x620E7220` / 空钩子 | D | ✅/⚠️ | 否（建议补录 28+9 个空钩子） |

### 精确计数（18 条差异单，按主判定）

| 判定 | 条数 | 差异单 |
|---|---:|---|
| ✅ 一致 | **15** | 001 002 003 006 007 008 009 010 011 012 013 014 015 017 018 |
| ⚠️ 差异 | **3** | 004 005 016 |
| ❓ 存疑 | **0** | — |
| ❌ 缺失 | **0** | — |

**→ ✅ 15 / ⚠️ 3 / ❓ 0 / ❌ 0 = 18 条。**
（018 主判定 ✅，但其 (c) 小节含一条 ⚠️ 口径订正，已在正文标出；
009 的 2 处细节标 `❓`，已并入 §八 存疑清单第 3 条，不单列差异单。）

---

## 八、❓ 存疑清单（缺什么证据，写清楚）

| # | 存疑点 | 缺的证据 | 影响 |
|---|---|---|---|
| 1 | **`CMMTimer` 的 `+0x08/+0x10/+0x18/+0x44/+0x50` 布局，尤其「非零=已停止」** | `reverse/ida_asm/IksBase.dll.asm` 里 `??0CMMTimer@@QAE@XZ` / `SetTimerEvent` / `GetEventHandle` 的实现。**`IksApp.dll.asm` 里 `CMMTimer` 只有 6 个 `__imp_` import，零处解引用内部偏移**（已 grep 确认） | 只影响「计时器语义是否等价」的精确判定；当前 ⚠️ 判定基于**行为**（节拍 vs 自由跑），不依赖内部字段 |
| 2 | ~~**`WM_PAINT`(0x0F) 在 `CD3DFrame::MsgProc` 跳转表 1 里的目标**~~ | **✅ 2026-12-09 已取证关闭**：`byte_620E5114` = `00 01 02 09 09 03 04 05 09 09 09 09 09 09 06 07 08`（`0x620E5114`，17 B）；`jpt_620E4A1B` = `[0x620E4B24 0x620E4B45 0x620E4C0B 0x620E4A22 0x620E4C80 0x620E4B70 0x620E4C43 0x620E4AF3 0x620E4C6F def_620E4A1B]`（`0x620E50EC`，**10 dword**）。`Msg=0x0F`→`eax=0x0E`→`cl=6`→`jpt[6]=0x620E4C43`→`call [edx+0x54]` | 无（已闭环） |
| 3 | **`\c(n)` 越界是否 clamp** | `sub_41F650` 的 `\c` 分支汇编（`GA_chs.exe.asm`，本批未读） | Rust `clamp(0,7)` 可能是「加固」而非「复刻」；色号 >7 在真实脚本里的出现频率未知 |
| 4 | ~~`lfCharSet` 是 `0x80` 还是 `0x86`~~ **已解（2026-12-08，Lead 复核确认）** | — | **定案 `0x80`（GB2312）**。`docs/10` / `font.rs:12` 记的 `0x86` 是错的。详见 DIF-S2-3b-003。**残留子项**：`lpString2` 的字体名字符串仍需 `pefile` 读 `Iks2DGrp` `.data` 段确认（伪 C 记作 `"黑体"`，未采信） |
| 5 | **`sub_620E74D0` 的精确拷贝量 1068 还是 1084** | `IksApp.dll.asm:12502-12617` 完整拷贝循环（本批只读到 `:12502`） | 纯 D3D 设备枚举，与字体/窗口/堆无关，优先级最低 |
| 6 | **`tagD3DAppCreateState +0x44 = 1` 的语义** | `+0x44` 的读取端（`CD3DFrame::Create` 起，`IksApp.dll.asm:2883`） | 疑似「初始窗口化标志」，不影响本批 |
| 7 | **`sub_620ED026` 尾部 `16*a - 15*b` 的化简** | 该函数 3 个入口的 `ecx`/`eax` 赋值全追踪 | 不影响结论（CRT 内部辅助，Rust 不需要） |
| 8 | **`sub_62084D40` 为何建两个参数相同的 `HFONT`** | `+0x00`/`+0x04` 的**读取端**（谁 `SelectObject` 哪个） | 影响 DIF-S2-3b-004 的「双句柄」判断 |

---

## 九、建议 Maintainer 优先处理

1. **DIF-S2-3b-005（字形缓存）** —— 唯一有实际性能收益的一条。`render.rs:168` 每帧每字重跑
   `ab_glyph::outline_glyph`。**键必须是三元组 `(char, size_px, font_id)`，不能漏 `font_id`**
   —— 原版四元组里字体（`+0x70`）和字号（`+0xA8`）是**两个独立维度**。
   **原版的「单槽缓存」绝对不能照抄**：它是为「GDI `GetGlyphOutlineA` 过内核、单次极慢」设计的；
   `ab_glyph` 是纯内存路径，单槽在逐字绘制下**每帧都 miss**，比不缓存更差。
   → Rust 用 `HashMap` 不是「学原版」，是「原版的缓存策略直接移植会变成瓶颈」。
2. **DIF-S2-3b-016（帧率）** —— **建议拆成两条报**（Lead 已采纳此拆分）：
   - **2a 帧率策略**：接受自由帧率（原版硬节拍是 2002 年节能手段，今天不是约束）。
     若仍要限帧，`window.rs` 加 `ControlFlow::WaitUntil` + 60 fps。
   - **2b 打字机整数截断（独立缺陷）**：`typewriter.rs:614` 的 `ms_from_seconds` 是截断点。
     **量化**：60 Hz 下 `dt≈16.67 ms` → 截断为 16（少 0.67 ms/帧）；
     **144 Hz 下 `dt≈6.94 ms` → 截断为 6（少 0.94 ms/帧）** ——
     **144 Hz 的相对误差更大**，且累积方向与 60 Hz 不同。
     这条与「帧率策略」无关，是**高刷屏下打字速度偏慢**的独立 bug。
3. **DIF-S2-3b-001 的注释修正** —— `fmt-font/src/layout.rs:5-11` 的证据表**混了 3 个模块**：
   `0x40EE0D`/`0x421AC0`/`0x421580`/`0x422C56` 是 **GA_chs.exe**；
   字体 API 在 **Iks2DGrp**；行宽/禁则也在 **GA_chs.exe**。
   **每条应加模块前缀**，否则后续审计会照错误文件找。
   **（本条属 `fmt-font` 自身，不要推给 S2-3a。）**
4. **`fmt-font/src/font.rs:12` 的 `charset=0x86` 应改为 `0x80 (GB2312)`** ——
   已定案的真错误（见 DIF-S2-3b-003）。**同样属 `fmt-font` 自身。**
   建议同时补记 `lfWeight = 0`（非 400）与 `lfPitchAndFamily = 1`（`FIXED_PITCH`，非 `DEFAULT_PITCH`）。
5. **台账 B106 改写** —— 「IksApp 有独立的第 3 套内存管理器」应改为
   「IksApp 的 1 套 = 静态 CRT 的 `__sbh` 副本，与 Iks2DGrp `0x620A35F9` 同源同构」。
   **这条不修会让下一批继续把它当「引擎自研池」浪费时间。**
   ⚠️ **改写时 `___sbh_*` 函数数请写 7 个**（两侧均是 7，字节数 72/43/777/177/251/758/815 逐一同）。
   **`___sbh_heapmin` 是 `___sbh_heap_check` 尾部的一个标签，不是独立 `proc`，不要计入。**
6. **补录 38 个空钩子** —— 台账只记了「6/9/10 个」，本批精确复算：
   **`CAppFrame` 28 个 `On*` 全部空/恒定返回 + `CheckWheelMessage` 1 个纯 `retn`
   + `CD3DFrame` 9 个 `xor eax,eax` 空钩子 = 38 个空实现**。
   旧数「6 个」偏离 6 倍以上，「9+1=10」也只覆盖了 `CAppFrame` 侧的 1/28。
7. **台账 §六「不复制原版缺陷」补一条** —— `sub_620E7220` 分配的 `0x14` 字节里
   `+0x00/+0x08/+0x0C/+0x14` **未初始化**（`sub_620E8C20` 是不清零的 `malloc`）。

---

## 附录 A · 取证方法（可复现）

```powershell
# ① 字 API 全模块普查（结论：字体 API 只在 Iks2DGrp）
Get-ChildItem D:\ga_remake\reverse\ida_asm\*.asm | ForEach-Object {
  foreach ($p in @('GetTextExtentPoint32A','GetCharWidthA','GetCharABCWidthsA',
                   'GetTextMetricsA','GetGlyphOutlineA','CreateFontIndirectA',
                   'SelectObject','DeleteObject')) {
    $n = (Select-String -Path $_.FullName -Pattern $p -SimpleMatch).Count
    if ($n) { "$($_.Name)  $p  $n" }
  }
}
# → Iks2DGrp.dll.asm  GetTextMetricsA 15 / GetGlyphOutlineA 7 / CreateFontIndirectA 8
#   其余模块全部 0；GetTextExtentPoint32A / GetCharWidthA / GetCharABCWidthsA 全模块 0

# ② m_hWnd 计数（结论：53，与 S2-1a 订正一致）
python -c "import io,re;L=io.open(r'D:\ga_remake\reverse\ida_asm\IksApp.dll.asm',encoding='utf-8',errors='replace').readlines();print(sum(len(re.findall(r'\+110h\]',l)) for l in L))"
# → 53

# ③ 各偏移计数
# +12Ch] = 4   +130h] = 4

# ④ 空 proc 枚举（结论：53 个「≤3 指令」，其中窗口钩子 25 个纯 retn）
#   脚本见 _tmp/proc_index.txt 生成逻辑（已删）

# ⑤ IksApp 无自定义分配器
Select-String -Path D:\ga_remake\crates\*\src\*.rs -Pattern 'GlobalAlloc|global_allocator|jemalloc|bumpalo'
# → 零命中

# ⑥ CRT __sbh 符号表（结论：7 个具名 ___sbh_*，与 Iks2DGrp 尺寸逐一同）
python -c "import json,io;d=json.load(io.open(r'D:\ga_remake\reverse\ida_pseudo\IksApp.index.json',encoding='utf-8'));[print(k,hex(v['ea']),v['end']-v['ea']) for k,v in d.items() if 'sbh' in k]"
```

**asm 定位要点（本批踩坑记录）**：
- `IksApp.dll.asm` 指令行**无地址前缀**；且**相当一部分函数是具名 proc**
  （`?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z proc near`），
  **按 `sub_620E1B20` 搜不到** —— 必须先用 `IksApp.index.json` 拿 EA→符号名，再按符号名搜。
- `.text` 段的具名 proc 与 `sub_` 混排；`loc_XXXXXXXX:` 是函数内标签，可直接搜。
- **`IksApp` 与 `Iks2DGrp` 的 EA 区间重叠**，`0x620E1F00`（`tagD3DAppCreateState` 构造）
  与 `0x620E2110` 两处 EA 在两侧都存在但**是不同函数**。本批读 `0x620E1F00` 时
  确认是 `IksApp.dll.asm:2024` 的 `??0tagD3DAppCreateState@@QAE@XZ`。
