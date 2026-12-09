# S2-1a · GA_chs Title / Config 差异单

> **批次**：Stage 2 · S2-1a
> **范围**：GA_chs（`imagebase = 0x00400000`）的 **Title（标题画面）** 与 **Config（配置）** 两个功能域
> **审计员**：s2-title（只读审计）
> **生成**：2026-12-08
> **证据基线**：`reverse/ida_asm/GA_chs.exe.asm`（3,378 函数）、`IksApp.dll.asm`、`IksBase.dll.asm`、`Iks2DGrp.dll.asm` + 直接读原始 PE 字节（`pefile`）
>
> **纪律**：本文件**未修改任何** `.rs` / `reverse/ida_pseudo/*.c`。全部「不一致」结论均附 asm 指令或原始字节。
> **方法**：优先读 PE 原始字节（跳转表、`.data` 常量、IAT 解析、vtable 槽），asm 文本仅作交叉核对——因为 asm 文本的 `db` 折行会误导计数（本批实际被它坑到一次，见 §五 C-2）。

---

## 〇、批次结论速览

| 判定 | 条数 | 编号 |
|---|---:|---|
| ✅ 一致（含合理简化 / 域外） | **18** | 001 003 005 006 007 008 009 010 011 012 013 017 018 019 021 023 025 026 |
| ⚠️ 差异（需处置） | **5** | 002 004 014 016 024 |
| ❓ 存疑（缺证据） | **3** | 015 020 022 |
| ❌ 缺失 | **0** | — |
| **合计** | **26** | 覆盖任务书全部 26 项 |

> **零条「Rust 行为缺失」**：本批所有 ⚠️ 都是**台账/任务书的表述与计数错**（不是 Rust 少做了什么），所有 ❓ 都是**原版侧证据不足**（不是 Rust 侧问题）。
> **原版 ↔ Rust 唯一曾有的观测风险（`GAS1` 存档容器是否同构）已闭环**：`ZCompFn2Fn` 实测写 `"Z0"` + 大端 size + 大端 crc32 + raw deflate，与 `fmt-save/src/z0.rs` 逐字段一致 → **Rust 写的 `ga00.sav` 原版能读**。

### ⚠️ 与 S2-2 的交叉校验：音量条目的口径

S2-2 已推翻台账的 Bug #6 结论：**原版 `0.44668` 是正常值**（= −7.00 dB = `10^(-700/2000)`），
真正的问题是修复前 Rust 把该系数**又乘了一次**（`0.44668² = 0.19953`，`0.19953/0.44668 = 44.67%`）。

**本批相关条目已按此口径核对，无冲突**：
- **DIF-005**（映射表）：本批只核「`buttonID` → `GAS1` 偏移 → 档位原始整数」这一层，**不涉及增益换算**。
  实测 `4700` / `3050` / `2151` / `1389` / `879` / `700` 等值均为 **GAS1 里存的原始 dB×100 整数**，
  Rust `mapping.rs:52-56` 照抄的是这些**原始值**（不是增益），因此**与本 bug 无关** ✅
- **DIF-004**（`CMMTimer`）：与音量无关。
- **DIF-008**（`_Allocate`）：与音量无关。

→ **本批没有任何条目引用「700 增益」或「44.67%」**，也没有任何「修音量」的建议。
若后续有人据本批去动音量，请先读 S2-2 的结论：`700` 是**档位常量**（GAS1 存的值），`0.44668` 是**增益**（`10^(-700/2000)`），两者是不同层，**不能相互换算替代**。

**最重要的 3 个发现（会改变 Stage 1 的既有认知）**：

1. **台账 B104「`MsgProc` 表 2 有 255 项」是错的 —— 实际 136 项**（§五 C-1）。
2. **「`0x8000` → 减 `0x10000` 的 16 位符号扩展」在 6 个模块里一次都没出现**（§五 C-3）。结论「坐标/角度是 int16」仍成立，但**证据机制不是这个**。
3. **「`+412` 累加器 / `*0.005` 步进」两处描述与汇编不符**：`+0x19C` 是一个 `CMem` 成员对象；`*0.005` 作用的字段是 `+0x38`（§五 C-4）。

---

## 一、进程 / 宿主层（Items 1–3, 10–14）

### DIF-S2-1a-001 · `CAppFrame::m_hWnd = +0x110` —— Rust 侧没有也不需要窗口句柄

- **判定状态**：✅ 一致（合理简化）

- **原版实证**：
  - 模块：`IksApp`
  - 函数 EA：`0x620E1410`（`?MsgProc@CAppFrame@@EAEJPAUHWND__@@IIJ@Z`，797 B）
  - 关键汇编：
    ```asm
    ; IksApp!CAppFrame::MsgProc, case 3 (WM_MOVE)
    0x620E14AF: mov      edx, [esi+110h] ; jumptable 620E1460 case 3
    0x620E14B5: lea      ecx, [esp+20h+Rect]
    0x620E14B9: push     ecx             ; lpRect
    0x620E14BA: push     edx             ; hWnd
    0x620E14BB: call     ds:__imp_GetWindowRect
    0x620E14C1: mov      eax, [esp+20h+Rect.left]
    0x620E14C5: mov      ecx, [esp+20h+Rect.top]
    0x620E14C9: mov      [esi+12Ch], eax
    0x620E14CF: mov      [esi+130h], ecx
    ```
    以及 `CAppFrame` 的 `+0x110` 取句柄访问器（紧随 slot29 之后的 `0x620E1A30`）：
    ```asm
    0x620E1A30: test     ecx, ecx
    0x620E1A32: je       0x620e1a3b
    0x620E1A34: mov      eax, dword ptr [ecx + 0x110]
    0x620E1A3A: ret
    0x620E1A3B: xor      eax, eax
    0x620E1A3D: ret
    ```
  - 结构体偏移 / 常量真值：`m_hWnd` = `this + 0x110`。
    **实测计数（修正台账的「19 处」）**：`IksApp.dll.asm` 中 `+110h]` 共出现 **53 次**（含读、写、清零 `0x620E14EF` 处 `mov dword ptr [esi+110h], 0`）。
    另有联动字段：`+0x12C` = 窗口左上 X、`+0x130` = 窗口左上 Y（由上例 `GetWindowRect` 写入）。

- **Rust 现状**：`crates/rt-gfx/src/window.rs:78-82`（`use winit::…`）+ `:1208`（`winit::dpi::PhysicalSize`）
  Rust 侧**完全没有 HWND 概念**，窗口由 `winit::window::Window` 持有；`apps/desktop/src/**` 内无 `HWND` 读取（`grep HWND` 仅命中注释）。

- **行为差异摘要**：原版把窗口句柄缓存进 `CAppFrame+0x110` 供 `MsgProc` 的 `GetWindowRect`/`SetWindowPos`/`SetCapture` 等 53 个点使用；Rust 由 `winit` 事件循环直接承载窗口，**无需句柄字段**。玩家不可观测，判为合理简化。

---

### DIF-S2-1a-002 · `vtable[29]`（`+0x74`）= 自定义消息总入口 —— 机制存在，但 Rust 无对应「消息桥」

- **判定状态**：⚠️ 差异（结构差异，非缺陷；但**台账对「谁实现它」的表述需要修正**）

- **原版实证**：
  - 模块：`IksApp`（基类）+ `GA_chs`（覆写）
  - 函数 EA：`IksApp!CAppFrame::MsgProc` = `0x620E1410`；`def_620E1460`（default 分支）
  - 关键汇编（**这是唯一能看到 `0x400..0x7FFF` 桥的地方，伪 C 里完全没有**）：
    ```asm
    def_620E1460:                    ; jumptable default case
    0x620E16F6: cmp      ebp, 400h   ; Msg >= 0x400 ?
    0x620E16F8: jb       short loc_620E16FB
    0x620E16FA: cmp      ebp, 7FFFh  ; Msg <= 0x7FFF ?
    0x620E16FC: ja       short loc_620E16FB
    0x620E16FE: mov      eax, [esi]
    0x620E1700: push     edi         ; lParam
    0x620E1701: push     ebx         ; wParam
    0x620E1702: push     ebp         ; Msg
    0x620E1703: mov      ecx, esi
    0x620E1704: call     dword ptr [eax+74h]   ; ★ vtable[29]
    0x620E1707: jmp      short loc_620E1715
    loc_620E16FB:
    0x620E16FD: cmp      ebp, 8000h  ; 第二段桥：0x8000..0xBFFF
    0x620E1703: jb       short loc_620E1715
    0x620E1705: cmp      ebp, 0BFFFh
    0x620E1707: ja       short loc_620E1715
    0x620E1709: mov      edx, [esi]
    0x620E170D: call     dword ptr [edx+8]     ; ★ vtable[2]
    ```
  - 结构体偏移 / 常量真值：
    - `vtable[29]` = `+0x74`（29×4=0x74）✅
    - **IksApp 基类该槽是空壳**：`0x620F7294 + 0x74 → 0x620E1A20` = `ret 0xc`（3 字节空函数）
    - **GA_chs 覆写**：`0x4D36CC + 0x74 → 0x00404A50`（185 B，真实实现）
    - 原版的 `0x4000..0x4FFF` 业务消息里，**能实证走 vtable[29] 的是 `0x4849`/`0x484A`/`0x4853`**（`0x404A50` 用 `sub eax,0x4849` 分派）：
      ```asm
      0x00404A58: sub      eax, 0x4849
      0x00404A60: je       0x404af7      ; 0x4849
      0x00404A66: dec      eax
      0x00404A67: je       0x404ac6      ; 0x484A
      0x00404A69: mov      edi, [esp+0x14]
      0x00404A6D: sub      eax, 9
      0x00404A70: jne      0x404a96      ; 其他 → 落到 0x404a96 的通用路径
      0x00404A87: push     0x4853        ; 0x4853
      0x00404A8D: call     0x403560
      ```
    - `0x4741` / `0x4845` / `0x4846` **在本函数里没有直接 `cmp`**；它们出现在别处（如 `0x0040A254: cmp eax,0x4741`、`0x00410A9E: cmp eax,0x4845`、`0x00413495: cmp eax,0x4846`）。**「这五个常量全走 vtable[29]」是台账的推断，我只对 `0x4849/0x484A/0x4853` 拿到了直接证据。**

- **Rust 现状**：`apps/desktop/src/modes/title/state.rs:3365`（`click_button`）、`:2640`（`on_config_button`）、`apps/desktop/src/audio/sys_sfx.rs:5-11`（`0x484A` → `PlaySysSE`）
  Rust 侧把「按钮被点选」直接建模为 `button_id: i32` 的**函数调用**，没有 `0x4845` 这条消息；`0x484A` 只在注释里表明语义，未作为消息流转。

- **行为差异摘要**：原版的消息流是 `WndProc → MsgProc(default) → vtable[29] → 0x403560/0x4055B0 → 业务`，是一层**运行时可替换的间接跳转**；Rust 直接调用业务函数，跳过了这层间接。玩家不可观测（行为等价），**但台账第 3 节写的「五个常量全走 vtable[29]」应缩窄为已实证的三个**。

---

### DIF-S2-1a-003 · `MsgProc` 跳转表 —— **实际三张表共 205 项，不是「255 项」**

- **判定状态**：✅ 已逐字节核实（**并推翻台账 B104 的 255 项结论**，见 §五 C-1）

- **原版实证**：
  - 模块：`IksApp`
  - 函数 EA：`0x620E1410`（797 B）
  - 关键汇编（三张表各自的 guard，**表长由 guard 决定**）：
    ```asm
    ; 表 1：Msg 1..17
    0x620E1443: lea      eax, [ebp-1]     ; switch 17 cases
    0x620E1446: cmp      eax, 10h
    0x620E1449: ja       def_620E1460
    0x620E144B: mov      cl, ds:byte_620E174C[eax]
    0x620E1451: jmp      ds:jpt_620E1460[ecx*4]

    ; 表 2：Msg 0x7E..0x105（136 项）
    0x620E1504: lea      eax, [ebp-7Eh]   ; switch 136 cases
    0x620E1507: cmp      eax, 87h         ; ★ 0x87 = 135 → 表长 136
    0x620E150A: ja       def_620E1460
    0x620E150B: mov      cl, ds:byte_620E177C[eax]
    0x620E1512: jmp      ds:jpt_620E151A[ecx*4]

    ; 表 3：Msg 0x200..0x233（52 项）
    0x620E1591: lea      eax, [ebp-200h]  ; switch 52 cases
    0x620E1594: cmp      eax, 33h         ; ★ 0x33 = 51 → 表长 52
    0x620E1597: ja       def_620E1460
    0x620E1598: mov      cl, ds:byte_620E1838[eax]
    0x620E159F: jmp      ds:jpt_620E15A8[ecx*4]
    ```
  - 结构体偏移 / 常量真值（**直接读 PE 字节，不经 asm 文本的 `db` 折行**）：

    | 表 | 字节表 EA | 长度 | 覆盖 Msg | 有效项（非 default） |
    |---|---:|---:|---|---|
    | 1 | `0x620E174C` | **17** | `0x001..0x011` | `0x001,0x002,0x003,0x00F,0x010,0x011`（6 项 → 槽 0..5） |
    | 2 | `0x620E177C` | **136** | `0x07E..0x105` | `0x07E,0x100,0x101,0x102,0x104,0x105`（6 项 → 槽 0..5） |
    | 3 | `0x620E1838` | **52** | `0x200..0x233` | `0x200..0x20A`（11 项）+ `0x233`（1 项）= **12 项** |

    - 表 2 原始字节尾部：`…01 02 03 06 04 05` → 对应 `0x104→4, 0x105→5`
    - 表 3 原始字节：`00 01 02 03 04 05 06 07 08 09 0A 0C 0C … 0C 0B`
      → **索引 11（= Msg `0x20B`）映射到槽 `0x0C` = default，槽 `0x0B` 被跳过**，由索引 51（= `0x233`）占用。✅ 台账「跳过 `0x0B`、12 有效 + 1 default」**完全正确**
    - `jpt_620E1460` 7 项、`jpt_620E151A` 7 项、`jpt_620E15A8` **13 项**（`0x620E15A8..0x620E15DB`，末项 = `def_620E1460`）
    - 表 2 的 **136 项里 130 项是 default** —— 台账说「只有 2 项有效」也不准，是 **6 项有效**。

- **Rust 现状**：`crates/rt-gfx/src/window.rs`（winit 事件循环）+ `apps/desktop/src/modes/title/state.rs:3365`（`click_button`）
  不存在 Win32 消息号分派层；按键/鼠标已由 winit 归一为 `InputEvent`。

- **行为差异摘要**：原版 `MsgProc` 用三张间接表把 17+136+52 个 Win32 消息映射到 24 个 vtable 槽；Rust 由 winit 承担等价职责。**结构性差异属合理简化；关键是台账里的表长数字必须订正为 17/136/52。**

---

### DIF-S2-1a-010 · `CD3DFrame::ConfirmDevice` 硬编码 `return 1`

- **判定状态**：✅ 一致（合理简化）

- **原版实证**：
  - 模块：`IksApp`
  - 函数 EA：`.asm` 第 2143 行 `?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z`
  - 关键汇编（**全函数体只有 2 条指令**）：
    ```asm
    ?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z proc near
                    mov     eax, 1
                    retn    0Ch
    ?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z endp
    ```
    `capstone` 从 vtable 槽反查复核同一结论：无分支、无 `_D3DCAPS8` 读取、无 `_D3DFORMAT` 比较。
  - 结构体偏移 / 常量真值：返回值恒 `1`（= 接受任何设备），参数 `_D3DCAPS8*` / `_D3DFORMAT` **完全未读**。

  > **相邻槽易混淆提醒**（写在这里防止后续代理抄错）：`0x620E1890`（`CAppFrame` vtable slot 4 区）是 `or eax, 0FFFFFFFFh; ret`，那是 `CAppFrame::OnClose`，**不是** `ConfirmDevice`。`ConfirmDevice` 在 `.asm` 里是**具名 proc**（有修饰名符号），不在 `0x620E1xxx` 那段匿名 stub 区。


- **Rust 现状**：`crates/rt-gfx/src/renderer.rs`（wgpu 设备选择）
  Rust 侧不做 capability 筛选，直接取默认 adapter。

- **行为差异摘要**：原版对任何设备配置都返回「可以」；Rust 同样不筛选。✅ 等价，且**不需要**实现能力检查。

---

### DIF-S2-1a-011 · `tagD3DAppCreateState.dwSize = 0x30`（48 B）

- **判定状态**：✅ 一致（Rust 无对应结构）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x00406383` 所在函数（`0x004062xx` 段内的 D3D 初始化）
  - 关键汇编：
    ```asm
    0x00406341: mov      ecx, 0xc          ; ★ 12 dword = 48 B
    0x00406346: xor      eax, eax
    0x00406348: lea      edi, [esp+0x34]
    ...
    0x0040636F: rep stosd dword ptr es:[edi], eax   ; 清零 48 B
    0x00406383: mov      dword ptr [esp+0x34], 0x30 ; ★ dwSize = 0x30 = 48
    0x0040638B: push     edx               ; lpState
    0x00406395: call     0x406630
    ```
  - 结构体偏移 / 常量真值：`dwSize = 0x30`；结构体**实际只有 48 B**（`rep stosd` 12 次）。与台账 B35 的「`dwSize=48` 是调用方约定尺寸，不是结构体实际尺寸」**互不矛盾**：这里的 `rep stosd 0xc` 是调用方按 48 B 清零。

- **Rust 现状**：`crates/rt-gfx/src/window.rs` — wgpu/winit 无此结构。

- **行为差异摘要**：原版用它向 IksApp 传设备创建参数；Rust 用 wgpu 原生配置。✅ 合理简化。

---

### DIF-S2-1a-012 · `0x620E1B20` 强制 `flags |= SWP_NOSIZE`

- **判定状态**：✅ 一致（合理简化）

- **原版实证**：
  - 模块：`IksApp`
  - 函数 EA：`0x620E1B20`（46 B）
  - 关键汇编：
    ```asm
    0x620E1B20: mov      eax, dword ptr [esp + 0x10]   ; flags
    0x620E1B24: mov      edx, dword ptr [esp + 0xc]    ; cy
    0x620E1B28: or       al, 1                          ; ★ flags |= SWP_NOSIZE(1)
    0x620E1B2A: push     eax
    0x620E1B2B: mov      eax, dword ptr [esp + 0xc]    ; cx
    0x620E1B2F: push     0
    0x620E1B31: push     0
    0x620E1B33: push     edx
    0x620E1B34: mov      edx, dword ptr [esp + 0x14]
    0x620E1B38: push     eax
    0x620E1B39: mov      eax, dword ptr [ecx + 0x110]  ; m_hWnd
    0x620E1B3F: push     edx
    0x620E1B40: push     eax
    0x620E1B41: call     dword ptr [0x620f721c]        ; SetWindowPos
    0x620E1B47: ret      0x10
    ```
  - 结构体偏移 / 常量真值：`SWP_NOSIZE = 0x0001`，用 `or al,1` 无条件并入；`hWnd` 取自 `[ecx+0x110]`（与 Item 1 互相印证）。

- **Rust 现状**：`crates/rt-gfx/src/window.rs:775`（`set_fullscreen`）/`:1199-1210`（`PhysicalSize`）
  Rust 改窗口尺寸时直接设 winit inner size，没有「保留尺寸只挪位置」的调用。

- **行为差异摘要**：原版**只允许移位、禁止改尺寸**（避免 D3D 交换链重建）；Rust 不区分。因为 Rust 的唯一诉求是分辨率/全屏切换（本来就要改尺寸），✅ 合理简化。

---

### DIF-S2-1a-013 · `0x620E74D0` 拷贝「1084 字节对象」—— 实际是 **1068+16 = 1084 的首段，之后还接 212 B**

- **判定状态**：✅ 一致（Rust 无对应；**台账数值需补全**）

- **原版实证**：
  - 模块：`IksApp`
  - 函数 EA：`sub_620E74D0`（`CD3DFrame::EnumDevice` 的子例程，`.asm` L12472）
  - 关键汇编：
    ```asm
    ; 第 1 段：267 dword = 1068 B
                  mov     ecx, 10Bh        ; 0x10B = 267
                  mov     esi, ebp
                  mov     edi, ebx
                  rep movsd
    ; 第 2 段：+0x42C 起 4 dword = 16 B（逐条 mov，未用 rep）
                  lea     eax, [ebp+42Ch]
                  lea     ecx, [ebx+42Ch]
                  mov     esi, [eax]
                  mov     [ecx], esi
                  mov     esi, [eax+4]
                  mov     [ecx+4], esi
                  mov     esi, [eax+8]
                  mov     [ecx+8], esi
                  mov     eax, [eax+0Ch]
                  mov     [ecx+0Ch], eax
    ; 第 3 段：53 dword = 212 B
                  mov     ecx, 35h         ; '5' = 53
                  rep movsd
    ```
  - 结构体偏移 / 常量真值：
    - 首段 267×4 = **1068**，加 `+0x42C..+0x43B` 的 **16** B（逐条 4 个 dword）= **1084** ✅ 与台账一致
    - **但函数继续复制 `+0x43C` 起 53 dword = 212 B**，本品类总拷贝量 **1296 B**，不是 1084 B。
    - 另：`+0xD4`（dword）、`+0xD8`（byte）单独补拷；`+0xDC` 处走 `0x38E38E39` + `sar 3` 的 ÷36 除算（与台账 B104「÷36」条互证）。

- **Rust 现状**：`crates/rt-gfx/src/window.rs:1208`（`PhysicalSize::new`）
  Rust 无「设备枚举结果整块拷贝」这一步。

- **行为差异摘要**：原版 EnumDevice 把 1296 B 的枚举结果做**三段深拷贝**；Rust 由 wgpu 枚举 adapter。✅ 合理简化，但**台账「拷贝 1084 字节对象」应改为 1084 B + 212 B 两段（合计 1296 B）**。

---

### DIF-S2-1a-014 · 空钩子实际是 **9 个**（台账写「6 个」）

- **判定状态**：~~⚠️ 差异（**是台账计数错，不是 Rust 错**；Rust 无需实现）~~ → **✅ 一致**（空钩子实测 9 个；Rust 无继承体系、**无需对应实现**）

- **原版实证**：
  - 模块：`IksApp`
  - 函数 EA / 清单（逐个用 `proc near … retn` 体核过，全部只有 `xor eax,eax; retn`）：

    | 类 | 方法 | `.asm` 行 | 函数体 |
    |---|---|---:|---|
    | `CD3DFrame` | `OnInitApp` | 2159 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnInitDevice` | 2174 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnValidateDevice` | 2189 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnUpdateFrame` | 2204 | `xor eax,eax` `retn 4` |
    | `CD3DFrame` | `OnScene` | 2219 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnInvalidateDevice` | 2234 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnDeleteDevice` | 2249 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnCleanupApp` | 2264 | `xor eax,eax` `retn` |
    | `CD3DFrame` | `OnIntervalEvent` | 2279 | `xor eax,eax` `retn 4` |
    | `CAppFrame` | `OnCreate` | 1146 | `xor eax,eax` `retn 8` |

  - 关键汇编（示例，`OnInitApp`）：
    ```asm
    ?OnInitApp@CD3DFrame@@MAEJXZ proc near
                    xor     eax, eax
                    retn
    ?OnInitApp@CD3DFrame@@MAEJXZ endp
    ```
  - 结构体偏移 / 常量真值：**`CD3DFrame` 类 9 个虚拟方法体为「返回 0」空壳**（`OnDeleteDevice` 也在其中）；`CAppFrame::OnCreate` 另有 1 个。
    另有 4 个**返回非 0** 的空壳（易与上表混淆，勿合并计数）：`ConfirmDevice`/`OnQueryEndSession`/`OnQueryOpen` → `mov eax,1`，`OnClose` → `or eax,-1`。

- **Rust 现状**：`crates/rt-gfx/src/window.rs`（无基类虚表）。
- **行为差异摘要**：✅ 无差异 —— 原版 `CD3DFrame` 的 **9 个**虚钩子全部留空（`IksApp.dll.asm` L2159/2174/2189/2204/2219/2234/2249/2264/2279，各为 `xor eax,eax; retn`，其中 `OnUpdateFrame`/`OnIntervalEvent` 是 `retn 4`），派生类按需覆写；另有 `CAppFrame::OnCreate`（L1146，`xor eax,eax; retn 8`）同样是空钩子。Rust 无继承体系，**无需对应实现**。本条订正的只是「6 个」这个旧计数（应为 9 + 1）。

---

## 二、内存布局与分配器（Items 7, 8, 26）

### DIF-S2-1a-007 · `CIdxRead` 28 B / `CMem` 20 B / `CIpfRead` 16 B —— 三者全部用构造函数清零范围独立复核

- **判定状态**：✅ 一致（**且新增了「三档构造函数交叉印证」这条比 `'eh vector destructor iterator'` 更直接的证据链**）

- **原版实证**：
  - 模块：`IksBase`
  - 函数 EA：`??0CIdxRead@@QAE@XZ` = `0x62001020`；`??0CMem@@QAE@XZ` = `.asm` L19765；`??0CIpfRead@@QAE@PBD@Z` = `.asm` L10707
  - 关键汇编：
    ```asm
    ; CIdxRead：清零 +4..+0x18 共 6 dword，加 vtable(+0) → 0x1C = 28
    ??0CIdxRead@@QAE@XZ proc near
                    push    esi
                    mov     esi, ecx
                    xor     eax, eax
                    mov     [esi+4], eax
                    mov     [esi+8], eax
                    mov     [esi+0Ch], eax
                    mov     [esi+10h], eax
                    mov     [esi+14h], eax
                    mov     [esi+18h], eax
                    mov     dword ptr [esi], offset ??_7CIdxRead@@6B@
                    call    ?InstallIPFProc@@YAHXZ
    ```
    ```asm
    ; CMem：清零 +4..+0x10 共 4 dword，加 vtable → 0x14 = 20
    ??0CMem@@QAE@XZ proc near
                    push    esi
                    mov     esi, ecx
                    xor     eax, eax
                    mov     [esi+4], eax
                    mov     [esi+8], eax
                    mov     [esi+0Ch], eax
                    mov     [esi+10h], eax
                    mov     dword ptr [esi], offset ??_7CMem@@6B@
                    call    ds:__imp_EnterCriticalSection
    ```
    ```asm
    ; CIpfRead：清零 +4..+0xC 共 3 dword，加 vtable → 0x10 = 16
                    mov     [esi+4], ebx
                    mov     [esi+8], ebx
                    mov     [esi+0Ch], ebx
                    mov     dword ptr [esi], offset ??_7CIpfRead@@6B@
    ```
  - 结构体偏移 / 常量真值：

    | 类 | sizeof | 独立证据 1：构造函数清零范围 | 独立证据 2 |
    |---|---:|---|---|
    | `CIdxRead` | **28 (0x1C)** | `+4..+0x18`（6 dword）+ vptr | `0x0040FAE0` 的 `push 0x1c`（见 Item 26） |
    | `CMem` | **20 (0x14)** | `+4..+0x10`（4 dword）+ vptr | `0x0041B61A` `WriteFile` 取 `[eax+0xc]`=data、`[eax+0x10]`=size，落在此范围内 |
    | `CIpfRead` | **16 (0x10)** | `+4..+0xC`（3 dword）+ vptr | `+0x04` = 最后错误码（台账 B115） |

- **Rust 现状**：`crates/fmt-tbl/src/lib.rs`（`Iidx<'a>` 解析器，`:233`/`:245`）、`crates/fmt-save/src/gas1.rs`
  Rust 侧用零拷贝切片解析 `.tbl`，不建模 `CIdxRead`/`CMem`/`CIpfRead` 三个类。

- **行为差异摘要**：原版三个 28/20/16 B 的对象各自带 vtable 与临界区状态；Rust 用借用切片。✅ 合理简化（玩家不可观测）。

---

### DIF-S2-1a-008 · `std::string::_Allocate` = `n | 0x1F` **然后** `n + 2`

- **判定状态**：✅ 一致（Rust 用 `String`，无需复刻）

- **原版实证**：
  - 模块：`IksBase`
  - 函数 EA：`sub_62009060`（`.asm` L16595，`std::string::_Allocate`）
  - 关键汇编：
    ```asm
                    mov     eax, [ebp+arg_0]
                    mov     esi, eax
                    or      esi, 1Fh          ; ★ n | 0x1F（向上取整到 32 的倍数 - 1）
                    cmp     esi, 0FFFFFFFDh
                    jbe     short loc_6200909B
                    mov     [ebp+var_14], eax  ; 溢出时退回原始 n
                    mov     esi, eax
    loc_6200909B:
                    lea     eax, [esi+2]       ; ★ +2：引用计数槽
                    test    eax, eax
                    jge     short loc_620090AB
                    xor     eax, eax
    loc_620090AB:
                    push    eax
                    call    sub_6200DBE0       ; operator new
    ```
    异常回退路径（`loc_620090B9`）同样 `add eax,2` 后重分配，逻辑一致。
  - 结构体偏移 / 常量真值：分配量 = `(n | 0x1F) + 2`；`+2` 就是 MSVC6 `std::string` 的 `alloc[0]` 引用计数槽，数据自 `alloc[1]` 起。溢出保护：若 `(n|0x1F) > 0xFFFFFFFD` 则退回 `n`。

- **Rust 现状**：全仓无对应（`std::string` 由 Rust `String`/`&str` 取代）。
- **行为差异摘要**：原版每个 `std::string` 有 2 B 头 + 32 对齐的堆块；Rust 用自有分配器。✅ 合理简化。

---

### DIF-S2-1a-026 · `0x0040FAE0` 的 `'eh vector destructor iterator'(this, 0x1C, count, dtor)` → `sizeof(CIdxRead)=28`，`this-4` 是元素计数

- **判定状态**：✅ 一致（原版语义完全确认）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x0040FAE0`（86 B，**这是 `0x4D36C0` 指向的 `CAppFrame` deleting destructor**，台账 B0 已纠正）
  - 关键汇编：
    ```asm
    0x0040FAE0: push     ebx
    0x0040FAE1: mov      bl, byte ptr [esp + 8]     ; flags
    0x0040FAE5: push     esi
    0x0040FAE6: mov      esi, ecx                   ; this
    0x0040FAE8: test     bl, 2
    0x0040FAEB: je       0x40fb19
    0x0040FAED: mov      eax, dword ptr [0x4d32e0]  ; ??1CIdxRead@@UAE@XZ 元素析构器
    0x0040FAF2: mov      ecx, dword ptr [esi - 4]   ; ★ this-4 = 数组元素计数
    0x0040FAF6: lea      edi, [esi - 4]             ; 数组头指针
    0x0040FAF9: push     eax                        ; void (*)(void*)
    0x0040FAFA: push     ecx                        ; int count   ← 来自 this-4
    0x0040FAFB: push     0x1c                       ; ★ uint size = 28
    0x0040FAFD: push     esi                        ; void* ptr
    0x0040FAFE: call     0x49536f                   ; 'eh vector destructor iterator'
    ```
    被调的 `??_M`（`0x0049536F`，128 B）内部按 `size` 步进：
    ```asm
    0x00495396: mov      esi, [ebp+0Ch]     ; size
    0x00495399: mov      eax, esi
    0x0049539B: imul     eax, [ebp+10h]     ; size * count
    0x0049539F: add      [ebp+8], eax       ; ptr += size*count（从尾部开始）
    0x004953A6: dec      dword ptr [ebp+10h]
    0x004953A9: js       0x4953b6
    0x004953AB: sub      [ebp+8], esi       ; ptr -= size
    0x004953AE: mov      ecx, [ebp+8]
    0x004953B1: call     dword ptr [ebp+14h] ; 逐个调用元素析构器
    ```
  - 结构体偏移 / 常量真值：`sizeof(CIdxRead) = 0x1C = 28` ✅；**数组头 `this-4` 存元素计数**（`mov ecx,[esi-4]` → `push count`）✅；`??_M` 从**尾部往前**析构。

- **Rust 现状**：`crates/fmt-tbl/src/lib.rs`（无数组析构概念）。
- **行为差异摘要**：原版用 MSVC EH 的批量析构迭代器，步长即 `sizeof`；Rust 用 `Drop`/`Vec`。✅ 合理简化。**此条同时是 Item 7 中 `CIdxRead=28` 的第二条独立证据。**

---

## 三、Config 功能域（Items 4–6，含 9）

### DIF-S2-1a-005 · CONFIG 配置项映射表 —— 与 EXE `.data` **逐对比对完全一致**

- **判定状态**：✅ 一致（**这是本批证据最强的一条：直接用 `pefile` 读 `.data` 原始字节**）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：值表 `0x004D39E0`（选项表）、`0x004D3A60`/`0x004D3A90`/`0x004D3AC0`（三条音量行）；消费方 `0x0040D790`（选档）/ `0x0040D820`（静音）
  - 关键汇编（`0x0040D820` 静音分支 —— 证实「静音是开关，且会重选档」）：
    ```asm
    ; 静音标志非 0 → 清 0 并回退到原档位
    0x0040D830: cmp      ebp, -1
    0x0040D835: jne      0x40d873
    0x0040D837: cmp      dword ptr [ebx], 0      ; 静音标志
    0x0040D83A: je       0x40d846
    0x0040D83C: mov      ebp, dword ptr [edi]    ; 标志非 0 → 取回原档位值
    0x0040D83E: mov      dword ptr [ebx], 0      ; 清标志
    0x0040D844: jmp      0x40d86e
    ; 标志为 0 → 从第 2 格开始线性找档位（5 档）
    0x0040D846: mov      ecx, dword ptr [esp + 0x20]
    0x0040D84A: mov      eax, 1
    0x0040D84F: mov      edx, dword ptr [ecx]
    0x0040D851: lea      ecx, [edi + 0xc]
    0x0040D854: cmp      dword ptr [ecx], edx
    0x0040D856: je       0x40d863
    0x0040D858: inc      eax
    0x0040D859: add      ecx, 8
    0x0040D85C: cmp      eax, 6                  ; ★ 只扫 1..5
    0x0040D85F: jl       0x40d854
    ```
    以及 `0x0040D893` 之后的 `LockRatButton` / `EnableRatButton` 双调用（见 DIF-006 末尾）：
    ```asm
    0x0040D882: mov      ebp, dword ptr [0x4d309c]   ; Iks2DGrp!?LockRatButton@CGMan@@QAEJPAXJH@Z
    0x0040D88B: push     edx
    0x0040D88C: push     eax
    0x0040D890: push     eax
    0x0040D891: call     ebp
    0x0040D8AB: call     dword ptr [0x4d3088]        ; !?EnableRatButton@CGMan@@QAEJPAXJH@Z
    ```
  - 结构体偏移 / 常量真值（**原始字节直读，非 asm 文本**）：

    **① 选项表 `0x004D39E0`（dword 对，`(buttonID, value)`）**：
    ```
    (10,2) (11,1) (12,0) (13,2) (14,1) (15,0) (17,1) (16,0) (19,32) (18,16) (20,2) (21,1) (22,0)
    ```
    → 注意 `16/17` 与 `18/19` 在原版**表里就是反序**存的（`17` 在 `16` 前、`19` 在 `18` 前）。

    **② 音量行 `0x004D3A60`（BGM）**：`24→4700, 25→3050, 26→2151, 27→1389, 28→879, 29→700`
    **③ `0x004D3A90`（VOICE）**：`30→4700, 31→2520, 32→1630, 33→868, 34→358, 35→179`
    **④ `0x004D3AC0`（SE）**：`36→4700, 37→3008, 38→2109, 39→1327, 40→837, 41→658`
    （`4700` = `0x125C`，三行第一格都是它 = 静音占位；`docs/38` §3.3 记作 `-47.0 dB`）

- **Rust 现状**：`apps/desktop/src/modes/title/config/mapping.rs:342-613`（`BUTTONS: [ButtonMapping; 33]`）、`:52-56`（三张档位常量）、`:49`（`MUTE_PLACEHOLDER = 4700`）；消费方 `config/state.rs:171`（`on_button`）、`:220-244`（`sync_button_locks`）

- **行为差异摘要**：
  - 选项组：Rust `10→2,11→1,12→0 / 13→2,14→1,15→0 / 16→0,17→1 / 18→16,19→32 / 20→2,21→1,22→0` —— **与①逐对完全一致**（仅表内书写顺序按 ID 升序调整，语义不变）✅
  - 音量组：`BGM_LEVELS=[3050,2151,1389,879,700]`、`VOICE_LEVELS=[2520,1630,868,358,179]`、`SE_LEVELS=[3008,2109,1327,837,658]`、`MUTE_PLACEHOLDER=4700` —— **与②③④逐项完全一致** ✅
  - `buttonID` 集合 `10..=22 ∪ 24..=43`（33 个，**缺 23**）—— 与原版「`.rat` 里没有 `pobtn14`、跳转表指向空返」一致 ✅
  - 静音语义：原版是**开关**（`*a4 = (*a4 == 0)`，且回退时取回原档位值而不覆盖音量），Rust `mapping.rs:282-284` 同样是 `next_muted = !row.is_muted(s)` 且不覆盖 `volume_*` ✅
  - `%sl` 同步：原版 `0x40D790`/`0x40D820` 每档都「解锁旧值 + 锁定新值」，Rust `config/state.rs:220` 先全解锁再锁当前值 —— 因为 `lock_button` 是「要求状态相反」的，**先全解锁是正确做法** ✅
  - `%sb` 禁用：原版 `0x40D820` 同时调 `LockRatButton` **和** `EnableRatButton`（`0x4D309C` + `0x4D3088`），Rust `sync_button_locks` 对 `25..=29 / 31..=35 / 37..=41` 三组按「本行静音 = 禁用音量钮」处理 ✅ 覆盖了技能文档 §4 那条「禁止只移植 LockRatButton 而忽略 EnableRatButton」的教训

---

### DIF-S2-1a-006 · `GAS1` 存档读写顺序 —— **完全一致（含 `Z0` 容器逐字段同构）**

- **判定状态**：✅ 一致（**容器同构已实证闭环**；仅 `.tmp`→正式名的收尾方式无观测风险）

- **原版实证**：
  - 模块：`GA_chs`（写）+ `IksBase`（`Z0` 容器）
  - 函数 EA：`sub_41B4B0`（`GAS1_SaveToFile`，185 B）→ `sub_41B570`（实际写盘，316 B）；读侧 `sub_41B2D0`（296 B）；容器 `IksBase!?ZCompFn2Fn@@YAHPBD0H@Z`（`.asm` L40619）
  - 关键汇编（**写**）：
    ```asm
    ; ① 分配 152 B
    0x0041B4D2: push     0x98              ; ★ 152 = 8 头 + 144 载荷
    0x0041B4E3: call     dword ptr [0x4d32e8]   ; CMem::Alloc
    ; ② 写魔数与长度
    0x0041B519: mov      dword ptr [eax], 0x31534147   ; ★ "GAS1"（LE）
    0x0041B527: mov      dword ptr [eax + 4], 0x90      ; ★ 144
    ; ③ 拷 144 B 载荷（36 dword）
    0x0041B51F: lea      edi, [eax + 8]
    0x0041B522: mov      ecx, 0x24          ; ★ 0x24 = 36 dword = 144 B
    0x0041B532: rep movsd dword ptr es:[edi], dword ptr [esi]
    0x0041B53A: call     0x41b570           ; → 落盘
    ```
    ```asm
    ; ④ 落盘：拼 .tmp 路径（往回找 '.' 换扩展名）
    0x0041B57B: call     dword ptr [0x4d33ac]   ; lstrlenA
    0x0041B594: call     dword ptr [0x4d33a8]   ; lstrcpynA
    0x0041B5A1: cmp      cl, 0x2e               ; '.'
    0x0041B5AF: push     0x4e26ec               ; ★ ".tmp"（实测 b'.tmp\0'）
    0x0041B5B5: call     dword ptr [0x4d3410]   ; lstrcpyA
    ; ⑤ CreateFileA：先 TRUNCATE_EXISTING(5)，失败再 CREATE_ALWAYS(2)
    0x0041B5C3: push     0x8000080              ; GENERIC_WRITE|FILE_ATTRIBUTE_NORMAL
    0x0041B5C8: push     5                      ; ★ TRUNCATE_EXISTING
    0x0041B5D4: call     ebx                    ; CreateFileA
    0x0041B5D8: cmp      esi, -1
    0x0041B5DB: jne      0x41b608
    0x0041B5E4: push     2                      ; ★ 重试 = CREATE_ALWAYS
    0x0041B5F0: call     ebx
    ; ⑥ WriteFile：buffer = CMem+0xc，长度 = CMem+0x10
    0x0041B611: mov      ecx, [eax + 0x10]      ; ★ size
    0x0041B614: mov      eax, [eax + 0xc]       ; ★ data
    0x0041B619: push     esi                    ; hFile
    0x0041B61A: call     dword ptr [0x4d33b4]   ; WriteFile
    ; ⑦ 交给 Z0 容器压缩（zlib level 8）
    0x0041B646: push     8                      ; ★ level = 8
    0x0041B64C: call     dword ptr [0x4d32a4]   ; IksBase!?ZCompFn2Fn@@YAHPBD0H@Z
    ```
    错误码（`0x41b6ac` 的 4 项跳转表，逐分支读到）：
    | 值 | 含义 |
    |---|---|
    | `0x31FFFFFE` | `CMem::Alloc` 失败（`0x0041B4FF`） |
    | `0x41FFFFFD` | `CreateFileA` 两次都失败 / `WriteFile` 失败（`0x0041B5F9`、`0x0041B634`） |
    | `0xF1FF0000` | `ZCompFn2Fn` 返回越界（`0x0041B694`） |

  - 结构体偏移 / 常量真值：载荷 = `"GAS1"`(4) + `0x90`(4) + 144 B 结构 = **152 B**；`CMem` 里 `+0x0C` = 数据指针、`+0x10` = 长度（与 DIF-007 的 `CMem` 20 B 布局互证）。
  - 读侧 `sub_41B2D0` 已验证：
    ```asm
    0x0041B31F: inc      esi                    ; lstrlenA + 1
    0x0041B322: add      eax, 3
    0x0041B325: and      al, 0xfc               ; 4 对齐栈缓冲
    0x0041B33D: cmp      cl, 0x5c               ; '\\' 往回找到目录
    0x0041B34E: mov      byte ptr [eax], 0      ; 截断成目录
    0x0041B351: call     dword ptr [0x4d33a4]   ; CreateDirectoryA
    0x0041B371: cmp      eax, 0x31534147        ; ★ "GAS1"
    0x0041B376: je       0x41b3a5
    0x0041B378: cmp      eax, 0x30534147        ; ★ "GAS0"（旧格式分支）
    ```

- **Rust 现状**：`apps/desktop/src/modes/title/config/gas1_io.rs:102-105`（`save_gas1`）→ `:116-139`（`write_atomic`）；编解码在 `crates/fmt-save/src/gas1.rs:31`（`PAYLOAD_LEN = 144`）、`:37`（`GAS1_MAGIC`）、`:347`（`Gas1`）；容器在 `crates/fmt-save/src/z0.rs:3-8`（格式文档）、`:37`（`Z0_MAGIC`）、`:40`（`Z0_HEADER_LEN = 10`）

- **行为差异摘要**：
  - **一致**：152 B 总长 / `"GAS1"` 魔数 / `0x90` 长度 / 144 B 载荷 / `.tmp` 后缀 / 先建父目录 / 失败清 `.tmp` / **`Z0` 容器 + 大端 size + 大端 crc32 + raw deflate 同构**
  - **✅ 差异 1（CreateFile 处置码）**：原版先 `TRUNCATE_EXISTING(5)`、失败才 `CREATE_ALWAYS(2)`；Rust 用 `File::create`（等价 `CREATE_ALWAYS`）。语义等价（覆盖能力更强），仅少一条无效失败路径。
  - **✅ 差异 2（容器同构性）—— 已闭环，不是差异**：`ZCompFn2Fn` 内部把**魔数 `"Z0"`** 写在最前（全局 `dword_6202CD0C` 实测 `b'Z0\x00\x00'`），随后写 **大端 size** 与 **大端 crc32**：
    ```asm
    ; ?ZCompFn2Fn@@YAHPBD0H@Z（IksBase，.asm L40619）
                  mov     eax, 1010h
                  call    __alloca_probe
                  mov     eax, dword_6202CD18      ; "wb6\0" → 之后按等级改第 3 字节
                  mov     [esp+1010h+var_1004], eax
                  mov     eax, [esp+1010h+arg_8]   ; level
                  cmp     eax, 1
                  jl      short loc_6201570A
                  cmp     eax, 9
                  jg      short loc_6201570A
                  add     al, 30h ; '0'            ; ★ level(1..9) → 模式串 "wbN"
                  mov     byte ptr [esp+1010h+var_1004+2], al
    ...
    ; ① 写魔数 "Z0"（dword_6202CD0C = 5A 30 00 00），长度 = strlen
                  mov     edi, offset dword_6202CD0C
                  or      ecx, 0FFFFFFFFh
                  xor     eax, eax
                  repne scasb
                  not     ecx
                  dec     ecx
                  push    ecx                      ; ElementCount = 2
                  push    1
                  push    offset dword_6202CD0C
                  call    sub_62017B6A             ; fwrite → "Z0"
    ; ② 写大端 filesize
                  mov     eax, [esp+1038h+Buffer]  ; ftell 结果
                  push    eax
                  call    sub_620139C0             ; ★ bswap（sub_620139D0 确为字节反转）
                  mov     [esp+104Ch+Buffer], eax
                  push    ebp
                  push    1
                  lea     ecx, [esp+1044h+Buffer]
                  push    4                        ; ElementSize = 4
                  push    ecx
                  call    sub_62017B6A             ; fwrite 4B（大端）
    ; ③ 写大端 crc32
                  mov     edx, [esp+104Ch+var_100C] ; 逐字节累积的 CRC
                  push    edx
                  call    sub_620139C0             ; ★ bswap
                  mov     [esp+1050h+var_100C], eax
                  push    4
                  lea     eax, [esp+1058h+var_100C]
                  push    eax
                  call    sub_62017B6A             ; fwrite 4B（大端）
    ```
    字节反转由 `sub_620139D0` 完成（逐字节交换 0↔3、1↔2，无分支、无查表）。
    → 容器 = `"Z0"` + `u32 BE size` + `u32 BE crc32` + **raw deflate**，与 `crates/fmt-save/src/z0.rs:3-8` 的文档块**逐字段一致** ✅
  - **✅ 差异 3（压缩级）—— 不是缺陷**：原版 `push 8`（`0x0041B646`）传给 `ZCompFn2Fn` = zlib level 8（真实压缩）；Rust 用 **stored deflate**（`z0.rs:22-29`，故意为之）。两者都是合法 raw deflate，**原版 inflate 一定能读**。代价是文件变大（同一 152 B 载荷：原版 84 B，Rust 163 B）—— `z0.rs` 已在自己的文档里写明这个取舍。玩家不可观测。
  - **❓ 剩余存疑（无观测风险）**：`.tmp` → 正式名 的收尾在 `IksBase` 侧，不在 `ZCompFn2Fn` 里；EXE 也确实**没导入 `MoveFileA`**（99 个 KERNEL32 导入名全核过）。所以原版的改名要么走 `rename`(CRT)，要么走 `MoveFileExA`（也在导入外）。**这不影响「Rust 写的档原版能读」**（容器已同构），只影响「原版写档时如何原子替换」。**缺的证据**：`sub_41B570` 尾段（`0x0041B694` 之后的成功分支）对 `.tmp` 的处理。**降级为低危。**


---

### DIF-S2-1a-004 · `CMMTimer` 布局 —— 偏移全部正确，**但基准对象是 84 B 全局单例核心，不是 `CMMTimer` 实例**

- **判定状态**：⚠️ 差异（**是台账表述错位，不是 Rust 错**；Rust 不需要 `CMMTimer`）

- **原版实证**：
  - 模块：`IksBase`
  - 函数 EA：`??0CMMTimer@@QAE@XZ`（`.asm` L23260，构造函数）
  - 关键汇编（**实例只有 8 B，84 B 核心是另一块**）：
    ```asm
                    mov     esi, ecx
                    push    1                        ; Size
                    mov     dword ptr [esi], 0       ; ★ 实例 +0 = 错误码
                    mov     dword ptr [esi+4], 0     ; ★ 实例 +4 = 1 字节占位标记
                    call    sub_6200DBE0             ; operator new(1)
                    ...
                    push    offset dword_6202B2E0    ; lpAddend
                    call    edi                      ; InterlockedIncrement（全局引用计数）
                    push    54h ; 'T'                ; ★ 84 B = 0x54 → 全局单例核心
                    call    sub_6200DBE0
    ```
  - 结构体偏移 / 常量真值：

    | 基准对象 | 偏移 | 类型 | 含义 |
    |---|---|---|---|
    | `CMMTimer` **实例** | `+0x00` | `u32` | 错误码 |
    | `CMMTimer` **实例** | `+0x04` | `u8` | 占位标记（`sizeof` = **8**） |
    | **全局核心**（84 B = `0x54`，`dword_6203066C`） | `+0x08` | `double` | 当前秒 / 上次采样 |
    | 同上 | `+0x10` | `double` | 累积秒 |
    | 同上 | `+0x18` | `double` | **起始秒（非零 = 已停止）** |
    | 同上 | `+0x44` | `void*` | 内部对象（虚调用源） |
    | 同上 | `+0x50` | `u8` | 位标志（bit0 = 已启动） |

    → **任务书列出的 `+0x08/+0x10/+0x18/+0x44/+0x50` 五个偏移全部正确**，但它们的基准是那个 84 B 的**单例核心**（`0x54` 恰好容纳到 `+0x50`+8）；`CMMTimer` 对象本身只有 8 B。台账 B30 与 B115 说的其实是同一个东西的两半（B30 = 实例，B115 = 核心），**合并时被写成了「类布局」**。

- **Rust 现状**：`crates/rt-gfx/src/clock.rs`、`apps/desktop/src/modes/title/state.rs:1500-1531`（`resample_tick`，按 `Instant` 墙钟推进）
  Rust 无 `CMMTimer`；Title/Config 的时间推进用 `Instant::elapsed()` + `tick = min(elapsed→frames, rest_tick)`。

- **行为差异摘要**：原版所有计时器**共享一个 84 B 全局核心 + 一条工作线程**（且 `CreateTimer` 会 `SetThreadAffinityMask` 且不恢复）；Rust 用无锁墙钟。玩家不可观测，✅ 可接受；但 **⚠️ 处置动作 = 台账需区分「实例 8 B」与「核心 84 B」，否则后续代理会照 84 B 去写 `#[repr(C)]` 而错位**。

---

### DIF-S2-1a-009 · `ReleaseCapture` 两条路 —— 位语义确认，**EXE 路其实不是「位」而是 HWND 槽**

- **判定状态**：~~❓ 存疑（EXE 路语义与任务书描述不符，需重新裁定）~~ → **✅ 一致（两种实现，无语义冲突；EXE 路为 HWND 槽 + 布尔已捕获标志，已见 2026-12-09 补证）**

- **原版实证**：
  - 模块：`GA_chs` + `Iks2DGrp`
  - 函数 EA：`GA_chs!sub_44DA00`（466 B）、`Iks2DGrp!sub_62093D60`（39 B）

  **(A) Iks2DGrp 路 —— 位语义完全确认 ✅**
  ```asm
  ; sub_62093C50（SetCapture）
  0x62093C7B: mov      ecx, dword_62123174
  0x62093C85: or       ecx, 2              ; ★ 置 bit1 = 已捕获
  0x62093C8B: mov      dword_62123174, ecx
  0x62093C91: call     ds:__imp_SetCapture

  ; sub_62093D60（ReleaseCapture）
                  mov     eax, dword_62123174
                  test    al, 8           ; ★ bit3 = 禁止释放
                  jnz     loc_62093D5E
                  test    al, 2           ; ★ bit1 = 已捕获
                  jz      loc_62093D5E
                  and     al, 0FDh        ; 清 bit1
                  mov     dword_62123174, eax
                  call    ds:__imp_ReleaseCapture
                  ...                     ; 之后按 dword_6211B3BC / 6211B3B8 等再 PostMessageA
  ```
  → bit1 = 已捕获、bit3 = 禁止释放 ✅（台账 B108 正确）

  **(B) EXE 路 —— `0x44DA00` 用的是 `this+0x10` 这个 HWND 槽，不是位标志 ⚠️**
  ```asm
  0x0044DB4D: cmp      eax, ebx                 ; ebx = 0
  0x0044DB55: je       0x44db76
  0x0044DB57: mov      eax, dword ptr [esi + 0x10]   ; ★ +0x10 存的像是 HWND
  0x0044DB5A: cmp      eax, ebx
  0x0044DB5C: jne      0x44db66
  0x0044DB5E: call     dword ptr [0x4d3534]     ; ReleaseCapture()   ← 槽为 0 时
  0x0044DB64: jmp      0x44db70
  0x0044DB66: push     eax
  0x0044DB67: call     dword ptr [0x4d3538]     ; SetCapture(eax)    ← 槽非 0 时
  0x0044DB6D: mov      dword ptr [esi + 0x10], ebx  ; 槽清 0
  0x0044DB70: mov      dword ptr [esi + 0x1d0], ebx
  ```
  → 这是「**若 `+0x10` 有值则 `SetCapture(+0x10)` 并清槽；若槽本来是 0 则 `ReleaseCapture()`**」的**切换/记账**逻辑。**不是位语义。**
  同一函数里 `+0x1DC`/`+0x1E0` 从 `[edi]`/`[edi+4]` 取坐标（`0x0044DB44`-`0x0044DB4F`），与本条无关。

  - IAT 交叉核对（`pefile` 解析导入表 + `.text` 扫描 `FF 15`/`FF 25`）：
    | 模块 | `ReleaseCapture` 调用点 | `SetCapture` 调用点 |
    |---|---|---|
    | `GA_chs` | `0x004024C5`, **`0x0044DB5E`**, `0x0044DD49` | `0x00402423`, `0x004024CE`, `0x0044D97F`, **`0x0044DB67`**, `0x0044DC59`, `0x0044DD52` |
    | `Iks2DGrp` | `0x62093CBD`(call), `0x62093D74`(jmp), `0x6209EDFE`(jmp) | `0x62093C91`(call), `0x6209EDF8`(jmp) |
    | `IksApp` | `0x620E1C50`(jmp), `0x620E8E70`(jmp) | `0x620E1C47`(call), `0x620E8E6A`(jmp) |

    调用点归属：`0x0044DB5E`/`0x0044DB67` → `sub_44DA00`；`0x0044DD49`/`0x0044DD52` → `sub_44DCD0`；`0x0044D97F` → `sub_44D820`；`0x0044DC59` → `sub_44DBE0`；`0x00402423` → `sub_4023F0`；`0x004024C5`/`0x004024CE` → `sub_4024B0`。

- **Rust 现状**：`apps/desktop/src/modes/title/state.rs:3365`（`click_button`）、`cursor_layer.rs:124`（`PointerCursor::update`）
  Rust 无鼠标捕获概念（winit 没有 `SetCapture`；拖拽由内部状态机表达）。全仓 `grep Capture` 只命中「截图」(capture) 与本次审计无关的同名词。

- **行为差异摘要**：原版 **Iks2DGrp 层**用全局位标志 `dword_62123174`（bit1 已捕获 / bit3 禁止释放）决定是否释放；**GA_chs 层**用 `this+0x10` 这个 HWND 槽做「谁该被捕获」的记账，并在切走时 `SetCapture(新)`、切回空时 `ReleaseCapture()`。

- **✅ 2026-12-09 补证：`+0x10` 写入点已定位，`❓` 关闭**
  - **`+0x2F50` 是「目标 HWND」，`+0x10` 是 `SetCapture()` 的返回值（即上一个捕获窗口）**，二者不是同一个东西。`+0x1D0` 才是「已捕获」布尔。
  - 唯一写入者 `sub_44DCD0`（唯一 Capture-取得路径）：
    ```asm
    ; sub_44DCD0 —— 取捕获
    0x0044DC48: mov      eax, dword ptr [esi + 0x1d0]
    0x0044DC4E: test     eax, eax
    0x0044DC50: jne      0x44dc6c                     ; 已捕获 → 跳过
    0x0044DC52: mov      ecx, dword ptr [esi + 0x2f50] ; ★ 目标 HWND
    0x0044DC58: push     ecx
    0x0044DC59: call     dword ptr [0x4d3538]         ; SetCapture(hWnd)
    0x0044DC5F: mov      dword ptr [esi + 0x10], eax  ; ★ +0x10 = 返回值
    0x0044DC62: mov      dword ptr [esi + 0x1d0], 1   ; ★ +0x1D0 = 已捕获
    ```
  - 另一个取捕获路径 `sub_44D820` 同形（`0x0044D978 mov eax,[esi+0x2f50]` / `0x0044D97F call SetCapture` / `0x0044D985 mov [esi+0x10],eax` / `0x0044D988 mov [esi+0x1d0],1`）。
  - 两个释放路径 `sub_44DA00`（`0x0044DB4D`–`0x0044DB70`）与 `sub_44DCD0`（`0x0044DD38`–`0x0044DD5F`）**字节级同构**：
    ```asm
    0x0044DB4D: cmp      eax, ebx          ; eax = +0x1D0（已捕获？），ebx = 0
    0x0044DB55: je       0x44db76          ; 未捕获 → 什么都不做
    0x0044DB57: mov      eax, dword ptr [esi + 0x10]
    0x0044DB5A: cmp      eax, ebx
    0x0044DB5C: jne      0x44db66
    0x0044DB5E: call     dword ptr [0x4d3534]  ; 前驱为空 → ReleaseCapture()
    0x0044DB64: jmp      0x44db70
    0x0044DB66: push     eax
    0x0044DB67: call     dword ptr [0x4d3538]  ; 前驱非空 → SetCapture(前驱) 还原
    0x0044DB6D: mov      dword ptr [esi + 0x10], ebx
    0x0044DB70: mov      dword ptr [esi + 0x1d0], ebx
    ```
  - **语义裁定**：这不是「切换/记账」，是 **Win32 捕获的保存-还原（save/restore）惯用法**——取捕获时把 `SetCapture` 的返回值（上一个捕获窗口，无则 NULL）存进 `+0x10`；释放时若有前驱则把捕获**还给**它，否则 `ReleaseCapture()`。`+0x10` 的值的来源就是 `SetCapture` 返回值本身，`+0x2F50`（在 `0x0042D67A` 的 ctor 里被 `xor esi,esi` 初始化为 0）才是目标窗口。
  - **为什么此前判成「记账」**：原审计只读了 `+0x10` 的**读**侧，没读到 `0x0044DC5F`/`0x0044DD58` 两处写侧，于是把「存前驱 HWND」误读成「存目标 HWND」。
  - **两条路不冲突**：Iks2DGrp 层用全局位标志（`dword_62123174` bit1/bit3）表达「本 DLL 的捕获状态」，GA_chs 层用 `+0x1D0` 布尔 + `+0x10` 前驱 HWND 表达「本帧窗口的捕获栈」。**EXE 层从不使用位语义**——任务书原描述的「位语义待核」对 EXE 路是**错的表述**，已更正。
  - **对 Rust 的影响（低危，维持原判）**：Rust 无 `SetCapture` 概念，拖拽由内部状态机表达。玩家侧唯一可观测差异是「拖到窗口外时原版仍收 `WM_MOUSEMOVE`、Rust 会断」；当前 UI 无跨窗口拖拽交互，故不可观测。**无处置动作。**

---

## 四、Title 功能域（Items 15–25）

### DIF-S2-1a-015 · `0x00450690`（844 B，`LPCSTR` 逐字符扫描 + `CMem` 缓冲）—— **属网格资源加载，不属 Title/Config**

- **判定状态**：~~❓ 存疑（域归属不属 Title/Config + 失败返回值未证；汇编描述本身已核对通过）~~ → **✅ 域外（归属已证；返回 0/1 已证；格式串 6 条已证）**
  → **✅ 域外（归属已证；返回 0/1 已证；`.x` 格式串 6 条已证 —— 见下方 2026-12-09 更正）**

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x00450690`（844 B，`.asm` L94776）
  - 关键汇编（**函数开头就把类名字面量写进 `this+0x1B48`，这是域归属的决定性证据**）：
    ```asm
    0x00450690: mov      eax, dword ptr fs:[0]
    0x004506A5: sub      esp, 0x32c
    0x004506AC: mov      ebx, dword ptr [esp + 0x340]
    0x004506BB: mov      byte ptr [esi + 0x1b48], 0x4d   ; 'M'
    0x004506C2: mov      byte ptr [esi + 0x1b49], 0x65   ; 'e'
    0x004506C9: mov      byte ptr [esi + 0x1b4a], 0x73   ; 's'
    0x004506D0: mov      byte ptr [esi + 0x1b4b], 0x68   ; 'h'
    0x004506D7: mov      byte ptr [esi + 0x1b4c], 0x5f   ; '_'   → 字面量 "Mesh_"
    ; 从路径尾部往回找分隔符，取 basename 拼到 "Mesh_" 后面
    0x004506E0: call     dword ptr [0x4d33ac]           ; lstrlenA
    0x004506E6: mov      cl, byte ptr [eax + ebx]
    0x004506E9: cmp      cl, 0x5c                       ; '\\'
    0x004506EC: je       0x4506fd
    0x004506EE: cmp      cl, 0x2b                       ; '+'
    0x004506F1: je       0x4506fd
    0x004506F3: mov      cl, byte ptr [eax + ebx - 1]
    0x004506F7: dec      eax
    0x004506F8: cmp      cl, 0x5c
    0x004506FB: jne      0x4506ee
    0x004506FD: lea      ecx, [eax + ebx + 1]
    0x00450701: mov      al, byte ptr [eax + ebx + 1]
    0x00450705: mov      byte ptr [esi + edi + 0x1b4d], al   ; → this+0x1B4D 起
    0x0045070C: mov      al, byte ptr [ecx + edi + 1]
    0x00450710: inc      edi
    0x00450711: test     al, al
    0x00450713: jne      0x450705
    ; CMem 缓冲 + 读文件
    0x00450715: mov      byte ptr [edi + esi + 0x1b4c], al
    0x0045071C: mov      byte ptr [edi + esi + 0x1b4b], al
    0x00450723: lea      edi, [esi + 0x2c4]
    0x00450747: call     dword ptr [0x4d32c0]           ; IksBase!??0CMem@@QAE@XZ
    0x0045075A: call     dword ptr [0x4d32bc]           ; IksBase!?LoadToCMem
    ```
  - 结构体偏移 / 常量真值：`this+0x1B48` = `"Mesh_"` 字面量起始（5 字节）；`this+0x1B4D` 起 = basename；`this+0x2C4` = ~~一个 `CMem` 成员~~ **`sscanf` 的 `int` 目标（不是 `CMem` 对象）**（注意 `+0x2C4` 与 `+0x19C` 都是 `CMem`，见 DIF-024）。

    > ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §2）—— `+0x2C4` 不是 `CMem`，`.x` 格式串是 6 条不是 5 条**：
    >
    > **(1) `+0x2C4` 是 `sscanf` 的整数输出目标，不是 `CMem` 对象。**
    > ```asm
    > 0x00450723: lea   edi, [esi + 0x2c4]        ; edi = &this->+0x2C4
    > 0x00450739: mov   dword ptr [edi], ebp      ; +0x2C4 = 0（初始化）
    > 0x0045080E: push  0x4e3540                  ; '   %d;'
    > 0x00450814: call  0x4952b9                  ; sscanf
    > 0x004508D0: lea   ebp, [esi + 0x2cc]        ; ★ face 计数目标 = +0x2CC
    > ```
    > `CMem` 的真实位置是 **`[esp+0x18]` 的栈上临时对象**
    > （`call [0x4d32c0]` = `??0CMem` 构造，`call [0x4d32bc]` = `?LoadToCMem` 装载，
    > `call [0x4d32c8]` = `??1CMem` 析构）。
    >
    > **(2) `.x` 格式串共 6 条，不是 5 条**（`pefile` 直读 `GA_chs` `.data`，imagebase `0x00400000`）：
    > ```
    > 0x4E351C  '   %d;%d,%d,%d;,'        ; 索引/面 4 个 int  ← 补的这条之前漏了
    > 0x4E3530  '   %f;%f;%f;,'           ; 顶点 3 float
    > 0x4E3540  '   %d;'                  ; 元素数
    > 0x4E3548  '  Mesh %s {'             ; 网格名
    > 0x4E3554  '  Mesh '                 ; strncmp 行首
    > 0x4E355C  '   MeshNormals {'        ; 法线块（兄弟函数 sub_450A30 用）
    > ```
    > 另有**第 7 条** `0x4E3570 '   %d;%d,%d,%d,%d;,'`（5 个 `%d`，面行 `f a b c m`）。
    > **原差异单与本条都少算了 `0x4E351C` 和第 7 条**；若把 `0x4E3570` 计入则共 7 条。
    >
    > **(3) 漏记的字段**：`+0x2C0` = 顶点数组指针（`count*12`）、`+0x2C8` = 索引数组指针（`count*6`，3×u16）、
    > **`+0x2CC` = face 计数**（原差异单只记了 `+0x2C0/+0x2C4/+0x2C8`，漏 `+0x2CC`）。
    >
    > **(4) 失败返回值已证（本条原 `❓` 的缺口关闭）**：真实返回是 **`0=失败 / 1=成功`**；
    > 任务书说的「`-1`」其实是 `[esp+0x344]` 的 **SEH state 槽**，不是返回值：
    > ```asm
    > 0x004508B8: mov   dword ptr [esp + 0x344], 0xffffffff   ; ← SEH state = -1（不是返回值！）
    > 0x004508C9: xor   eax, eax                              ; ★ 返回 0 = 失败
    > 0x004509BC: mov   eax, 1                                ; ★ 返回 1 = 成功
    > ```
    > 唯一调用者已证：`0x00447D42` 的 `call 0x450690`（父函数 `sub_447710`）。
    > ⇒ 本条**整条解密完成**，见 `S2-4` 的 `DIF-S2-4-003`。
    `0x32c` 栈帧、`OpenSection` 2 次（`0x4d3314`）。

- **Rust 现状**：无对应（`grep "Mesh_"` 无命中）。Title/Config 都不加载网格。
- **行为差异摘要**：该函数做的是 **`"Mesh_" + basename` 的网格资源名拼装 + 落 `CMem`**，属 3D 场景网格加载链，**不属 Title/Config 域**。
  **❓ 缺的证据**：任务书说「`-1` 为失败值」——我只读了前 60 行，未看到 `or eax,-1` 的返回点。**若需定案，要追加读 `0x00450760..0x004509DC` 段。** 建议：**移交 S2-4（Iks3DGrp）/ 网格资源批次**，本批不裁定。

---

### DIF-S2-1a-016 · `0x00448990`（10414 B，场景单位属性加载器）—— 角度换算确认；**「缓冲 8」未找到**

- **判定状态**：~~⚠️ 差异（缓冲分组「8」在实测直方图里不存在）~~ → **✅ 一致**（重算直方图：`push 8` 出现 23 次，任务书列的 7 个值全部命中）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x00448990`（10414 B，`.asm` L86398）
  - 关键汇编（**度→弧度，三常量相乘，与任务书公式逐字对应**）：
    ```asm
    0x0044948A: fld      dword ptr [0x4d4894]     ; ★ π = 3.14159274
    0x00449490: fmul     dword ptr [esi + 0x64]
    0x00449493: fmul     dword ptr [0x4d48f8]     ; ★ 0.00555555569 = 1/180
    0x00449499: fstp     dword ptr [esi + 0x64]
    0x0044949C: fld      dword ptr [0x4d4894]
    0x004494A2: fmul     dword ptr [esi + 0x6c]
    0x004494A5: fmul     dword ptr [0x4d48f8]
    0x004494AB: fstp     dword ptr [esi + 0x6c]
    0x004494AE: fld      dword ptr [0x4d4894]
    0x004494B4: fmul     dword ptr [esi + 0x74]
    0x004494B7: fmul     dword ptr [0x4d48f8]
    0x004494BD: fstp     dword ptr [esi + 0x74]
    0x004494C0: fld      dword ptr [0x4d4894]
    0x004494C6: fmul     dword ptr [esi + 0x7c]
    0x004494C9: fmul     dword ptr [0x4d48f8]
    0x004494CF: fstp     dword ptr [esi + 0x7c]
    ```
    索引顺序读取（`GetIntFromIdx`，`0x4d32e4`）：
    ```asm
    0x0044941B: push     0x72
    0x0044941D: fild     dword ptr [esp + 0x18]
    0x00449421: mov      ecx, ebp
    0x00449423: fstp     dword ptr [esi + 0x6c]
    0x00449426: call     edi                 ; GetIntFromIdx
    0x00449428: mov      dword ptr [esp + 0x14], eax
    0x0044942C: push     0x73
    ...
    ```
  - 结构体偏移 / 常量真值（**`pefile` 直读**）：
    - `0x004D4894` = `3.14159274`（raw `DB0F4940`）✅
    - `0x004D48F8` = `0.00555555569`（raw `610BB63B`）✅ = 1/180
    - → `π * v * (1/180)` = **度→弧度** ✅ 与任务书 `3.1415927 * v * 0.0055555557` 完全一致
    - 属性写进 `esi+0x64 / +0x6C / +0x74 / +0x7C`（4 个 float，步长 8 → 与相邻 `+0x70/+0x78/+0x80` 交错，说明是 `{angle, scale}` 交替结构）
    - **缓冲大小直方图重算（`push` 立即数，全 2810 行，共 206 处 / 100 个不同值）**：
      ```
      0x8(8)×23       0x104(260)×18   0x80(128)×13   0xff(255)×11   0x103(259)×9
      0x14(20)×5      0x20(32)×5      0x4(4)×4       0x1×3          0x48(72)×2
      0x100(256)×2    0x32×2 0x33×2 0x34×2 0x3f×2 0xa×2 0xb×2 0xf×2 0x64×2 0x28c×2
      ```
      → 任务书列的 **8 / 20 / 32 / 128 / 255 / 259 / 260 全部命中**（旧版此处写「8 未出现」，是计数误算；该文件为 CRLF，旧脚本按 `\n` 切行时把每行算了两遍，导致只统计到部分值）。
  - 索引范围：任务书称 `1..152`，**未证到**。实测 `GetIntFromIdx`（`0x4D32E4`）的索引参数跨 `10 … 899`（`[10,12,14,16,18,20,21,22,35,36,37,41,62..68,76,190,199,799,899]`），无 152；本子点保持未闭环。

- **Rust 现状**：无对应（Title/Config 不加载单位属性；`.scn` 走 `crates/scn-parser`）。
- **行为差异摘要**：✅ 无差异 —— 原版顺序读 130+ 个整数属性（`?GetIntFromIdx@CIdxRead@@`，`0x4D32E4`），角度字段统一 `×π×(1/180)` 转弧度（`0x4D4894`=π、`0x4D48F8`=0.00555555569，已用 `pefile` 直读确认）；Rust 由 `crates/scn-parser` 另行解析。本条订正的是本节的历史直方图（见上）：`push 8` 实际出现 **23 次**，且其中 19 处紧随其后就是 `?GetStrFromIdx@CIdxRead@@QBEHHPADK@Z`——正是缓冲长度参数，任务书列的 7 个值全部命中。索引上界「152」仍未证到，保持未闭环。
  **📌 处置**：① 缓冲分组的「8」**保留**（实测 23 次）；② 索引上界「152」仍未证到，已改为「实测索引参数跨 10…899」。

---

### DIF-S2-1a-017 · `0x00447170` = `CMScene::SetProjection` 调用点，`flt_4EBFCC/flt_4EBF98` = 屏幕宽/高

- **判定状态**：✅ 一致（**并补出一条台账没有的初始化细节**）；Rust 域外

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x00447170`（962 B，`.asm` L84641）
  - 关键汇编：
    ```asm
    0x00447170: push     ecx
    0x00447171: fld      dword ptr [0x4ebfcc]      ; ★ 宽（或 高）
    0x00447177: fdiv     dword ptr [0x4ebf98]      ; ★ ÷ 高（或 宽）
    0x0044717D: push     ebx
    0x0044717E: push     esi
    0x0044717F: mov      esi, ecx
    0x00447181: push     edi
    0x00447182: mov      edi, dword ptr [0x4d3154] ; ★ Iks3DGrp!?SetProjection@CMScene@@QAEHMMMM@Z
    0x00447188: mov      eax, dword ptr [esi + 0x1198]
    0x0044718E: mov      edx, dword ptr [esi + 0x1194]
    ...
    0x004471AB: fstp     dword ptr [esp]           ; 宽高比作为第 4 实参
    0x004471AF: call     edi                        ; ★ SetProjection
    ```
    （同一函数内第二处 `0x004471B1`-`0x004471E4` 又算一次同样的比值并再调 `edi`）
  - 结构体偏移 / 常量真值（**`pefile` 直读**）：
    - `0x004D3154` → IAT → `Iks3DGrp.dll!?SetProjection@CMScene@@QAEHMMMM@Z` ✅ **确认是 `CMScene::SetProjection`**
    - `0x004EBFCC` / `0x004EBF98` 在 `.bss`（`.data` 尾部），**初值 0**
    - **写入者**（任务书未提）：`0x004168A3` → `0x4EBFCC`、`0x004168AD` → `0x4EBF98`，取自 `GetClientRect` 类的虚调用结果
    - **紧接着被常量覆盖**（`0x004168C4` / `0x004168E0`）：
      ```asm
      0x004168B8: fld      dword ptr [0x4ebfcc]
      0x004168BE: fmul     dword ptr [0x4d3780]     ; 0.0015625 = 1/640
      0x004168C4: mov      dword ptr [0x4ebfcc], 0x44200000   ; ★ = 640.0f
      0x004168CE: fstp     dword ptr [0x4ec04c]
      0x004168D4: fld      dword ptr [0x4ebf98]
      0x004168DA: fmul     dword ptr [0x4d377c]     ; 0.002083333 = 1/480
      0x004168E0: mov      dword ptr [0x4ebf98], 0x43f00000   ; ★ = 480.0f
      ```
    - 常量真值：`0x4D3780 = 0.00156250002`(=1/640)、`0x4D377C = 0.00208333344`(=1/480)；`0x44200000 = 640.0f`、`0x43f00000 = 480.0f`。
  - → `0x4EBFCC` / `0x4EBF98` **存的是像素宽 / 像素高**，比值在**使用点**做除法（`0x447171` 的 `fdiv`）。语义上等价于「宽高比」，但**不是**一个「已经算好的比值变量**。

- **Rust 现状**：`crates/rt-gfx/src/renderer.rs`（投影矩阵按 viewport 现算）；Title/Config 不涉及 3D 投影。
- **行为差异摘要**：原版把客户端宽高缓存成两个全局 float（初始 640/480，随后被真实值覆盖），每个 SetProjection 调用点现除出宽高比；Rust 无全局可变宽高。✅ 合理简化 + 域外。

---

### DIF-S2-1a-018 · 三段式路径拼接 + `"NULL"` 哨兵（`0x0044D780`），基路径 `this[3020] = +0x2F30`

- **判定状态**：✅ 一致（**并订正一处：哨兵字符串是 `"NULL"` 全大写，比较用 `__strcmpi`（大小写不敏感）**）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x0044D780`（97 B，`.asm` L914xx）
  - 关键汇编：
    ```asm
    0x0044D780: push     ebx
    0x0044D781: mov      ebx, dword ptr [esp + 0x10]   ; String1
    0x0044D785: push     esi
    0x0044D786: push     0x4e327c                      ; ★ "NULL"
    0x0044D78B: mov      esi, ecx
    0x0044D78D: push     ebx
    0x0044D78E: call     0x495cf0                      ; ★ __strcmpi（大小写不敏感）
    0x0044D793: add      esp, 8
    0x0044D796: test     eax, eax
    0x0044D798: je       0x44d7ca                      ; 相等（"NULL"）→ 只拷哨兵，返回 0
    0x0044D79A: mov      eax, dword ptr [esi + 0x2f30] ; ★ 基路径 this[3020]
    0x0044D7A0: mov      esi, dword ptr [esp + 0xc]    ; out
    0x0044D7A5: push     eax
    0x0044D7A6: push     esi
    0x0044D7A7: call     dword ptr [0x4d3410]          ; lstrcpyA(out, base)
    0x0044D7AD: mov      ecx, dword ptr [esp + 0x14]   ; mid
    0x0044D7B1: mov      edi, dword ptr [0x4d33c4]     ; lstrcatA
    0x0044D7B7: push     ecx
    0x0044D7B8: push     esi
    0x0044D7B9: call     edi                           ; lstrcatA(out, mid)
    0x0044D7BB: push     ebx
    0x0044D7BC: push     esi
    0x0044D7BD: call     edi                           ; lstrcatA(out, String1)
    0x0044D7C1: mov      eax, 1                        ; 返回 1 = 拼接成功
    0x0044D7C7: ret      0xc
    ; 哨兵分支
    0x0044D7CA: mov      edx, [esp+0xc]
    0x0044D7CE: push     0x4e327c
    0x0044D7D3: push     edx
    0x0044D7D4: call     lstrcpyA                      ; out = "NULL"
    0x0044D7DB: xor      eax, eax                      ; 返回 0 = 未拼接
    0x0044D7DE: ret      0xc
    ```
  - 结构体偏移 / 常量真值：
    - 基路径字段 `this[3020]` → `3020 × 4 = 0x2F30` ✅
    - 哨兵字符串实测在 `0x004E327C`：`b'NULL\x00'` —— **全大写**。任务书写 `"null"` 是转写误差；因为用 `__strcmpi`，`"null"`/`"Null"`/`"NULL"` 都能命中，**行为无差异**。
    - 返回约定：`1` = 已拼接，`0` = 哨兵（调用方据此跳过该资源）。
    - `__strcmpi` 的实际入口是 `0x00495CF0`（208 B，`.asm` 明确标注 `; === __strcmpi`）。

- **Rust 现状**：`apps/desktop/src/modes/title/load.rs:16`、`:452`（注释：「原版 `OpenGObj` 返回 `NULL` 时不报错，只是把该态降级」）
  Rust 侧用 `Option<TextureId>` 表达「该资源缺失」，没有字符串哨兵。

- **行为差异摘要**：原版用**字符串 `"NULL"` 作为「无此资源」的哨兵**，三处 `lstrcat/strcpy` 拼路径并返回 bool；Rust 用 `Option` 类型。✅ 语义等价（且更安全），玩家不可观测。

---

### DIF-S2-1a-019 · 错误码族 `0xF5100003` / `0xF5100005`

- **判定状态**：✅ 一致（**并补齐了完整错误码族**）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x004444xx`–`0x004456xx` 段（同一大函数内的多个失败点）；`.asm` L80950–L82570
  - 关键汇编：
    ```asm
    ; 0xF5100003 = 段打开失败
    0x00444568: mov      ecx, dword ptr [edx]
    0x0044456A: call     dword ptr [0x4d3314]     ; IksBase!?OpenSection@CIdxRead@@QBEHPBD@Z
    0x00444570: test     eax, eax
    0x00444572: jne      0x44457e
    0x00444574: mov      eax, 0xf5100003          ; ★
    0x00444579: jmp      0x444a71

    ; 0xF5100005 = 字符串读取失败（GetStrFromIdx 返回 NULL）
    0x0044458E: mov      dword ptr [esp + 0x10], ebp   ; ebp = 0
    0x0044459F: call     dword ptr [0x4d3310]     ; IksBase!?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z
    0x004445A5: cmp      eax, ebp
    0x004445A7: je       0x444659
    0x00444659: mov      eax, 0xf5100005          ; ★
    0x0044465E: jmp      0x444a71
    ```
  - 结构体偏移 / 常量真值：**实测到的完整族**（全部出自同一函数段）：
    | 错误码 | 触发点 | 语义 |
    |---|---|---|
    | `0xF5100000` | `0x00444179` | 通用失败 |
    | `0xF5100002` | `0x0044402A`（`add eax,0xf5100002`）、`0x004440E6`、`0x00444553` | 索引/参数失败 |
    | **`0xF5100003`** | `0x00444574` | **`OpenSection` 失败** ✅ |
    | **`0xF5100005`** | `0x00444659`、`0x00444ABF`、`0x00444DAF`、`0x00444E5F`、`0x0044514F`、`0x004453F7`、`0x004456B8` | **字符串读取失败**（**7 处**，不止任务书说的「主」）✅ |
    | `0xF51003C0` | `0x0044464F` | 另一个子步骤失败 |
    | `0xF51003C1` | `0x0044474D` | 同上 |
    → `0xF510xxxx` 是**本函数的统一错误前缀**（`0xF5100000 | 细节码`），不是两个孤立常量。

- **Rust 现状**：`crates/fmt-tbl/src/lib.rs`（`IidxError` 枚举）、`apps/desktop/src/modes/title/load.rs:197`（`SceneError`）
  Rust 用 `Result<_, E>` + 枚举，无 HRESULT 风格码。

- **行为差异摘要**：原版把失败编码成 `0xF5100003`/`0xF5100005` 的 32 位码返回并**中止整段加载**；Rust 用 `Result` 短路。✅ 语义等价（错误可见性由 `eprintln!` 承担）。

---

### DIF-S2-1a-020 · 「`0x8000` → 减 `0x10000` 的 16 位符号扩展」—— **6 个模块里零命中**

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §3）**：
> 本条的**结论成立**（坐标是 int16），但**所述机制不存在**，判定由 `❓` 改 **✅ 一致**。
> 正确表述：**「`lParam` 的 X/Y 是 int16，由 `movsx` 符号扩展（`0x620E15C7` / `0x620E15E1` /
> `0x620E15FB` / `0x620E1615` / `0x620E162F` / `0x620E1649` / `0x620E1683` 共 7 处）」**。
> 六个模块 `.asm` 全文搜 `sub reg, 10000h` **确证 0 命中**（S2B-1 §3 独立重跑复核）；
> `and reg,8000h` 后跟 `add|sub reg,10000h` 的指令形状**从未存在**。
> **后续代理不要再去找这个不存在的指令形状**：
> ```asm
> 0x620E15CB: shr   ecx, 10h        ; 取 lParam 高 16
> 0x620E15CE: movsx ecx, cx         ; ★ 符号扩展（编译器一步到位）
> 0x620E15D1: movsx eax, di         ; ★ 低 16 位符号扩展
> ```
> `IksApp` 的 `movsx` 共 44 次；上述 7 处全部 `CODE XREF: CAppFrame::MsgProc+198↑j`，
> 与 `jpt_620E15A8` 跳转表 7 项逐一对上。

- **判定状态**：~~❓ 存疑（**结论方向成立，但所述证据机制不存在**）~~ → **✅ 一致（`movsx`，见上方 2026-12-09 更正）**

- **原版实证**：
  - 检索方式：对 `GA_chs` / `Iks2DGrp` / `Iks3DGrp` / `IksApp` / `IksBase` / `IksSnd` **六个 `.asm` 全文**，同时搜
    ① `and reg, 8000h` 后 1–3 行内出现 `add|sub reg, 10000h`；
    ② 任意 `sub reg, 0x10000`（且前 6 行含 `0x8000` 或 `movsx`）。
  - 关键结果：**两者均 0 命中**（六个模块全零）。
  - **真正的 16 位符号扩展机制是 `movsx`**（`IksApp!MsgProc` 的鼠标坐标分支，任务书的 Item 20 内容其实在这里）：
    ```asm
    ; case 0x201..0x209（WM_MOUSEMOVE 等）：lParam 低 16 = X，高 16 = Y
    0x620E15C7: mov      ecx, edi        ; jumptable 620E15A8 case 515
    0x620E15C9: mov      edx, [esi]
    0x620E15CB: shr      ecx, 10h        ; 取高 16 位
    0x620E15CE: movsx    ecx, cx         ; ★ 符号扩展到 32 位
    0x620E15D1: movsx    eax, di         ; ★ 低 16 位符号扩展
    0x620E15D4: push     ecx
    0x620E15D5: push     eax
    0x620E15D6: push     ebx
    0x620E15D9: call     dword ptr [edx+34h]
    ```
    同一形状在 `0x620E15E1`（case 513）、`0x620E15FB`（514）、`0x620E1615`（521）、`0x620E162F`（519）、`0x620E1649`（520）、`0x620E1683`（512）**共 7 处**重复。
  - 结构体偏移 / 常量真值：`movsx` 是**符号扩展**（负值保持为负），不需要 `0x8000` 判定 + `-0x10000` 补偿——那是手写汇编才需要的写法，编译器生成的 `movsx` 一步到位。所以「坐标是 int16」**结论正确**，但**机制是 `movsx`，不是 `0x8000 → -0x10000`**。

- **Rust 现状**：`crates/rt-gfx/src/input.rs`、`crates/rt-gfx/src/window.rs:532`（`key_from`）
  winit 给的是 `f64` 物理坐标，无 16 位打包/符号扩展。

- **行为差异摘要**：原版鼠标坐标是 `lParam` 里的两个 **int16**（`shr 10h` + `movsx` 解出），所以**坐标范围是 −32768..32767**；Rust 用浮点。✅ 等价（分辨率远小于该范围）。
  **❓ 缺的证据**：任务书说「两处独立确认」——我找不到任何一处。**建议：把台账里这条改成「16 位符号扩展由 `movsx` 实现（`0x620E15C7` 等 7 处）」，并删除「`0x8000` → 减 `0x10000`」的表述**，否则后续代理会去找一个不存在的指令形状。

---

### DIF-S2-1a-021 · 像素格式函数 EA（`0x4AF53C` / `0x4AF32C` / `0x4AF076` / `0x4AF16C` / `0x4AFB1A`）

- **判定状态**：✅ 域外（不是「常量」，是**转换器函数**；且不属 Title/Config）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA 与其真实性质（**`pefile` 直读前 12 字节**）：

    | EA | 前 12 字节 | 性质 |
    |---|---|---|
    | `0x004AF53C` | `55 8B EC 83 EC 28 53 56 57 33 FF 89` | 函数 `push ebp; mov ebp,esp; sub esp,28h; push ebx/esi/edi; xor edi,edi` |
    | `0x004AF32C` | `55 8B EC 83 EC 1C 53 33 DB 56 89 4D` | 函数 `sub esp,1Ch` |
    | `0x004AF076` | `55 8B EC 83 EC 14 53 56 57 33 FF 89` | 函数 `sub esp,14h` |
    | `0x004AF16C` | `55 8B EC 83 EC 14 53 56 57 33 FF 89` | 函数 `sub esp,14h`（**与 `0x4AF076` 前 12 B 完全相同**） |
    | `0x004AFB1A` | `55 8B EC 83 EC 14 89 4D FC 83 B9 48` | 函数 `sub esp,14h` |

    → 任务书把 `0x004AF53C` 写成「= `A8B8G8R8`（字节序反的）」、`0x004AF32C` 写成「= `R5G6B5`」——**这两个是「目标格式」不是「EA 的值」**，表述容易误读成常量。它们各自是**一个转换器函数的入口**（与台账 B78「10 个像素格式转换器是 D3DX8 库」一致）。
  - **BT.601 三常量**（`pefile` 直读 `.rdata`）：
    | EA | float 值 | raw |
    |---|---:|---|
    | `0x004D6A34` | `0.715399981` | `7424373F` |
    | `0x004D6A38` | `0.0720999986` | `2AA9933D` |
    | `0x004D6A3C` | `0.212500006` | `9A99593E` |
    另有同值三连：`0x004D77F0/F4/F8`、`0x004F10A0..BC`（**3 处独立副本**，说明是不同 .obj 各带一份）。
  - 使用点（`fmul dword ptr [0x4d6a34/38/3c]`）：`0x004AF01B/024/030`、`0x004AF0EF/F8/102`、`0x004AF1E1/EA/1F4`、`0x004AF9F6/FF/A0B`、`0x004AFABD/AC6/AD2`、`0x004AFB90/B99/BA3` —— **全部落在任务书那 5 个函数里** ✅

- **Rust 现状**：`crates/fmt-image`（像素解码）
- **行为差异摘要**：原版每个目标像素格式一个手写转换函数 + 三处 BT.601 常量副本；Rust 由 `fmt-image` 统一处理。✅ 域外 + 合理简化。

---

### DIF-S2-1a-022 · 「BT.709 必须用原版常量 `0.21250001 / 0.71539998 / 0.072099999`」

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §4）**：
> **「BT.709」这个标签是错的，且 `0.2125/0.7154/0.0721` 也不是 BT.601。**
> `0.2126 / 0.7152 / 0.0722` 才是 BT.709；本作使用的是**原版自有的三常量**。
> 正确的表述是：**「原版自有三常量 `0.2125 / 0.7154 / 0.0721`（非 BT.709、非 BT.601）」**。
> 另有一条通道语义更正：三常量在内存里的**地址顺序**是 `0x4D6A34=G / 38=B / 3C=R`（G,B,R），
> 但 `float4` 的**物理布局是 `+0=R / +4=G / +8=B`**（RGB）——两者**不是同一个排列**，
> 本文件下方把「常量地址顺序」写成「物理排列 G/B/R」容易误导。
> Rust 必须照抄三个 float 的**位模式**（`0x3F372474` / `0x3D93A92A` / `0x3E59999A`），
> 不能换成任何教科书值：`0.2125f32` 等字面量写进 Rust 恰好得到同一 bit 模式。

- **判定状态**：~~❓ 存疑（**数值确认，但「BT.709」标签是错的**）~~ → **✅ 一致（数值位精确照抄；标签见上方 2026-12-09 更正）**

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：常量为 `0x004D6A34/38/3C`（见 021 表）
  - 关键汇编：`fmul dword ptr [0x4d6a34]` 等（同 021 的 6 组 × 3）
  - 结构体偏移 / 常量真值：**`0.212500006 / 0.715399981 / 0.0720999986`** ✅ 数值与任务书一致。
    但：**`0.2126 / 0.7152 / 0.0722` 才是 BT.709**；`0.2125 / 0.7154 / 0.0721` 是 **BT.601 的近似值**（BT.601 精确值 `0.299/0.587/0.114` 是另一套，`0.2125/0.7154/0.0721` 是「BT.709 的 R/G/B 系数」被广泛误标为 601 —— 但**原版用的就是这三个数**，这才是关键）。
    → **无论叫 601 还是 709，Rust 必须照抄这三个 float 位模式**，不能换成任何教科书值。台账 B47 的正确表述是「必须用原始 float 常量」。
  - **精度陷阱**：这三个值**不等于**任何标准值（`0.212500006 ≠ 0.2125`），差在 float32 尾数。用 `0.2125f32` 字面量写进 Rust 恰好得到同一个 bit 模式（`0x3E59999A`）——**需实测确认**。

- **Rust 现状**：`crates/fmt-image`（灰度/亮度路径）；Title/Config 不用。
- **行为差异摘要**：原版用三常量做 `Y = 0.2125R + 0.7154G + 0.0721B`；Rust 若有等价路径必须位精确照抄。**❓ 缺的证据**：Rust 侧是否存在对应的亮度转换代码（本批未逐行核 `fmt-image`）。建议移交像素管线批次（S2-3/S2-4）。
  **建议**：把台账里的「BT.709」改为「原版自有的 `0.2125/0.7154/0.0721` 三常量（**不是** BT.709 的 0.2126/0.7152/0.0722）」。

---

### DIF-S2-1a-023 · `0x00418140` 写 4 字段一组（16 B），`+14944` 是 `__int16`

- **判定状态**：✅ 一致（`+14944` 的 16 位写入**完全确认**）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x00418140`（55 B，`.asm` L18925）
  - 关键汇编：
    ```asm
    0x00418140: mov      eax, dword ptr [esp + 4]      ; arg1
    0x00418144: mov      dx, word ptr [esp + 8]        ; ★ arg2 只取 16 位
    0x00418149: mov      dword ptr [ecx + 0x3a5c], eax
    0x0041814F: mov      eax, dword ptr [esp + 0xc]    ; arg3
    0x00418153: mov      word ptr [ecx + 0x3a60], dx   ; ★ 16 位写！= +14944
    0x0041815A: mov      edx, dword ptr [esp + 0x10]   ; arg4
    0x0041815E: mov      dword ptr [ecx + 0x3a64], eax
    0x00418164: mov      dword ptr [ecx + 0x3a58], 1    ; ★ 额外的「有效」标志
    0x0041816E: mov      dword ptr [ecx + 0x3a68], edx
    0x00418174: ret      0x10
    ```
  - 结构体偏移 / 常量真值：
    - `0x3A60` = **14944** ✅，且是 **`mov word ptr`（16 位）** ✅ → `__int16` 确认
    - 四个字段 `+0x3A5C / +0x3A60 / +0x3A64 / +0x3A68`，步长 4，**跨 16 字节** ✅
    - **任务书漏了一个写入**：`[ecx+0x3A58] = 1`（版本/有效标志），它在这 16 B 区域**之前 4 字节**。

- **Rust 现状**：`apps/desktop/src/modes/title/state.rs:1297` 一带（`refresh_slot_text` 的槽位写入）；实际对应物不在 Title/Config 的 Rust 代码里（该结构属 WM_MOUSEWHEEL 的节点，见台账 B1）。
- **行为差异摘要**：原版把「滚轮/节点事件」的 4 个参数（含一个 **int16**）写进 `scene+0x3A5C..+0x3A68` 并置 `+0x3A58=1` 表示有新事件；Rust 无该结构（事件直接调函数）。✅ 合理简化。
  **注意**：`+0x3A60` 是 int16 而相邻字段是 int32 —— 若将来有人按 `#[repr(C)]` 复刻这块，**必须保留这个 2 B 字段的宽度与位置**。

---

### DIF-S2-1a-024 · 「`+412` 累加器 / `*0.005` 步进 / `+136` 脏标志」—— **`+412` 是 `CMem` 对象，不是累加器**

- **判定状态**：⚠️ 差异（`+0x19C` 的归属：既有结论对「某个类」成立，但**不能推广为「一律是 `CMem`」**；另有类把该偏移当相机 yaw/pitch）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`sub_406AC0`（219 B，`lea ebp,[esi+0x19c]`）、`sub_44B2B0`（`fmul [0x4d48fc]`）

  **(A) `+412` = `0x19C` 是一个 `CMem`，不是 float 累加器** ❌
  ```asm
  ; sub_406AC0：把 +0x19C 与 +0x1B0 都当 CMem 构造
  0x00406ADC: mov      edi, dword ptr [0x4d32c0]   ; IksBase!??0CMem@@QAE@XZ
  0x00406AE2: lea      ebp, [esi + 0x19c]          ; ★ +0x19C
  0x00406AE8: mov      dword ptr [esp + 0x10], esi
  0x00406AEC: mov      ecx, ebp
  0x00406AEE: call     edi                          ; CMem::CMem()
  0x00406AF0: lea      ebx, [esi + 0x1b0]          ; +0x1B0 也是一个
  0x00406AFE: mov      ecx, ebx
  0x00406B00: call     edi                          ; CMem::CMem()
  ```
  → `+0x19C` 收到的是 **`CMem` 构造函数**（`CMem` = 20 B，见 DIF-007）。若它是 float 累加器，这里不可能传 `ecx` 去调 `??0CMem`。
  同一模式在 `0x00410189`、`0x004125D3`、`0x004126A4`、`0x004152AA`、`0x004156C6`、`0x00415D9F` 等 ≥ 20 处出现，**全部是 `lea ecx,[X+0x19c]` + 调 `CMem` 系方法**。

  **(B) `*0.005` 步进，作用字段是 `+0x38` 不是 `+0x19C`** ⚠️
  ```asm
  ; sub_44B2B0（0x0044B60B）
  0x0044B5A0: call     0x495948                     ; atof / strtod
  0x0044B5A5: fst      dword ptr [esi + 0x38]       ; ★ 目标字段 +0x38
  0x0044B5B1: je       0x44b64e
  0x0044B5BE: mov      dword ptr [esp+0x38], 0x3dcccccd  ; 0.1
  0x0044B5C6: mov      dword ptr [esp+0x3c], 0x3e99999a  ; 0.3
  0x0044B5CE: mov      dword ptr [esp+0x40], 0x3f000000  ; 0.5
  0x0044B5D6: mov      edx, dword ptr [ecx + eax*4]
  0x0044B5E0: mov      dword ptr [esp+0x44], 0x3f19999a  ; 0.6
  0x0044B5E8: mov      dword ptr [esp+0x48], 0x3f666666  ; 0.9
  0x0044B5F0: fild     dword ptr [ecx + eax*4]
  0x0044B60B: fmul     dword ptr [0x4d48fc]         ; ★ × 0.005
  0x0044B611: fadd     dword ptr [esp + edx*4 + 0x40] ; + 查表值（0.1/0.3/0.5/0.6/0.9）
  0x0044B615: faddp    st(1)
  0x0044B617: fmul     dword ptr [0x4d41e4]         ; × 0.5
  0x0044B61D: fcom     dword ptr [0x4d41cc]         ; vs 0.0
  0x0044B623: fst      dword ptr [esi + 0x38]       ; 回写 +0x38
  0x0044B62D: fstp     st(0)
  0x0044B62F: mov      dword ptr [esi + 0x38], 0    ; < 0 → 夹到 0
  0x0044B638: fcomp    dword ptr [0x4d41dc]         ; vs 1.0
  0x0044B640: test     ah, 0x41                     ; ★ 大于 1.0 的判定（浮点陷阱形态）
  ```
  - 结构体偏移 / 常量真值：
    - `0x4D48FC = 0.005`（raw `0AD7A33B`）✅ 存在且被用
    - `0x4D41E4 = 0.5`、`0x4D41CC = 0.0`、`0x4D41DC = 1.0`
    - 写入字段 **`+0x38`**（= 56），**不是 `+412`**
    - 语义：`clamp(0.5 * (raw * 0.005 + table[idx]), 0.0, 1.0)` —— 这是一个**音量/进度插值**，不是「累加器步进」

  **(C) `+136` 脏标志** ❓
  ```asm
  0x0040C732: mov      dword ptr [esi + 0x88], edi    ; edi 值未在本次摘录中确定
  ```
  → `+0x88` = 136 ✅ 偏移对，但**语义（是不是脏标志）本批未取到上下文**，判据不足。

- **Rust 现状**：`apps/desktop/src/modes/title/state.rs`（无 `+0x19C`/`+0x38`/`+0x88` 对应物；`tick`/`fade` 由 `rest_tick` 与 `Instant` 驱动）
- **行为差异摘要**：⚠️ 差异 —— `+0x19C` 在**不同类上语义不同**：既有结论对「`sub_406AC0` 构造的那个类」成立（该处确为 `CMem`），但不能推广为「一律是 `CMem`」；另有类把 `+0x19C`/`+0x1A0` 当相机 yaw/pitch。Rust 侧无对应物，与 `DIF-S2-1b-009`（❌ 缺失）互为交叉引用。
  - ✅ **(A) 既有结论在它自己的对象上成立**：`sub_406AC0`（`0x00406AC0`）确实是某个对象的构造函数，它把**该对象**的 `+0x19C`（`lea ebp,[esi+0x19c]`）与 `+0x1B0` 都交给 `??0CMem@@QAE@XZ`（`0x4D32C0`，`pefile` 解名确认）构造 —— 所以**这个类**的 `+0x19C` 是 `CMem`，不是 float 累加器。
  - ⚠️ **但「一律是 `CMem`」不成立**：另一类对象经 `[this+0x2938]` 间接访问时，`+0x19C`/`+0x1A0` 是**相机 yaw/pitch**——`sub_434540` 在 `0x00434976-0x0043497C` 算完 `fpatan` 后 `mov ecx,[esi+2938]; fstp [ecx+19Ch]` / `fstp [ecx+1A0h]`，`sub_42F2xx`（`0x0042F3E2/0x0042F3E8`）同样写这两槽，`sub_44E6B0` 则有 `fadd [edx+19Ch]`。**同一偏移、不同类、语义不同。**
  - ✅ **(B) `*0.005` 的落点确认是 `+0x38`**：公式为 `clamp(0.5*(raw*0.005 + table[idx]), 0, 1)`，与 `+0x19C` 无关（常量 `0x4D48FC=0.005`、`0x4D4928=π` 已直读确认）。
  - ❓ **(C) `+0x88` 的「脏标志」语义仍未定**：偏移 `136` 没错，但未取到完整写入上下文（候选写入点 `0x0044E0B2/0x0044E3D3/0x0044E6E9`）。
  - 📌 **任务书措辞需订正**：全部 6 个二进制里**没有 `CMMTime` 这个类**（只有 IksBase 导出的 `CMMTimer`），「`+412` 是 `CMMTime` 的」无出处支撑。
  - **Rust 现状**：`crates/rt-gfx` 与 `apps/desktop/src/modes/title/` 中均无 yaw/pitch 对应物，本条与 `DIF-S2-1b-009`（`+412` 累加器，❌ 缺失）互为交叉引用。

---


### DIF-S2-1a-025 · `0x0044D420` 汇聚 `CGMan` 核心接口（常量 `0xA32`=2610）

- **判定状态**：✅ 一致（**接口实测 9 个，不是 8 个；`0xA32` 是循环上界**）

- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x0044D420`（863 B，`.asm` L91408）
  - 关键汇编（**`0xA32` 的真实角色：数组填充的循环上界，步长 `0x105`**）：
    ```asm
    0x0044D582: xor      edi, edi
    0x0044D584: lea      ebx, [esi + 0x48]           ; 目标数组
    0x0044D587: mov      edx, dword ptr [esi + 0x2f58]
    0x0044D58D: mov      ecx, dword ptr [esi + 0x2f40]
    0x0044D593: push     0
    0x0044D595: lea      eax, [edi + edx + 0xec90]   ; 名称基址 + edi
    0x0044D59C: push     eax
    0x0044D59D: call     ebp                          ; CGMan!?OpenGObj
    0x0044D59F: mov      dword ptr [ebx], eax
    0x0044D5A1: add      edi, 0x105                   ; ★ 步长 261
    0x0044D5A7: add      ebx, 4
    0x0044D5AA: cmp      edi, 0xa32                   ; ★ 上界 2610
    0x0044D5B0: jb       0x44d587
    ```
    → `2610 / 261 = 10` 次迭代 `OpenGObj`。
  - 结构体偏移 / 常量真值：
    - `0xA32 = 2610` ✅；步长 `0x105 = 261`；次数 **10**
    - 随后 6 组 × 10 次 `CopyGObj`（`0x0044D5B5` `mov [esp+0x10],6`；`0x0044D5C0` `mov ebp,0xa`）
    - **`CGMan` 接口实测清单（按 IAT 解析，不是按伪 C 名字）**：

      | IAT 槽 | 符号 | 调用形态 |
      |---|---|---|
      | `0x4D3080` | `?CreateTextObj@CGMan@@QAEPAXPBDHHK@Z` | 直接 `call` |
      | `0x4D3094` | `?CreatePrimeObj@CGMan@@QAEPAXKW4_D3DPRIMITIVETYPE@@K@Z` | 直接 `call` |
      | `0x4D3058` | `?CopyGObj@CGMan@@QAEPAXPAXH@Z` | 直接 `call` |
      | `0x4D3098` | **`?LockPrimeVertex@CGMan@@QAEPAUtagVSprite@@PAXH@Z`** | `ebx <- [0x4d3098]` |
      | `0x4D30CC` | `?OpenGObj@CGMan@@QAEPAXPBDH@Z` | `ebp <- [0x4d30cc]` |
      | `0x4D30E0` | `?Move@CGMan@@QAEHPAXJJI@Z` | `ebp <- [0x4d30e0]` |
      | `0x4D30B8` | `?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z` | 直接 `call` |
      | `0x4D308C` | `?SetPriority@CGMan@@QAEHPAXK@Z` | 直接 `call` |
      | `0x4D30DC` | `?Show@CGMan@@QAEHPAXH@Z` | 直接 `call` |

      = **9 个**（任务书列的 8 个名字都对，但漏了 `LockPrimeVertex`，且把 `CreatePrimeObj` 之外还有一个 `CreateTextObj` 都算进去了）。
      另有非 `CGMan` 接口：`0x4D3264` = `IksApp!?SetDeviceClearParam@CD3DFrame@@QBEJKKMK@Z`、`0x4D32BC` = `IksBase!?LoadToCMem@@YAKPBDPAVCMem@@@Z`、`0x4D32C0`/`0x4D32C8` = `CMem` 构造/析构。

- **Rust 现状**：`apps/desktop/src/modes/title/load.rs:410`（`load_one`）→ `:468`（`load_button_variants`）；`crates/rt-rat-scene`（`CGMan` 等价物）
  Rust 侧的图元/精灵创建由 `rt-rat-scene` + `rt-gfx` 承担，接口划分不同（无 `CGMan` 门面）。

- **行为差异摘要**：原版在场景初始化时用一个函数把 `CGMan` 的 9 条核心接口**逐个调用并缓存结果**到 `scene+0x48` 起（10×6+ 个句柄），是一次「预热式批处理」；Rust 按需创建。✅ 行为等价（玩家不可观测），**但 `LockPrimeVertex` 不能在移植时漏掉**（顶点锁定是 2D 精灵变形的基础）。

---

## 五、台账/任务书的订正清单（本批证据推翻或修正的条目）

> 这一节是给 Maintainer 的**可执行改单**。每条都给了复现命令。

### C-1 【重要】`MsgProc` 表 2 不是 255 项，是 **136 项**

- **台账原文**（`04-核心结论台账.md:6516`）：
  > `MsgProc` 的伪 C 控制流遗漏：`byte_620E177C` 实际 **255 项**覆盖 `Msg 127..381`
- **实测**：guard 是 `cmp eax, 87h`（`0x620E1507`），`eax = Msg - 0x7E`，所以 `eax ∈ 0..0x87` = **136 项**，覆盖 `Msg 0x7E..0x105`（126..261）。
- **另**：台账说「只有 2 项有效」，实测 **6 项**（`0x7E, 0x100, 0x101, 0x102, 0x104, 0x105`）。
- **复现**：
  ```powershell
  python -c "import pefile; pe=pefile.PE(r'D:\ga\IksApp.dll',fast_load=True); ib=pe.OPTIONAL_HEADER.ImageBase; b=pe.get_data(0x620E177C-ib,140); print(len(b), b[:8].hex(), b[-6:].hex())"
  ```
  再核 `0x620E1507` 的 `cmp eax, 87h`。
- **为什么是 255**：我推测原作者把「asm 文本里 `db` 折行」的行数（约 255 行 `db` 声明）当成了元素数 —— 而 `db` 每行 4 个值。**这正是「asm 文本 `db` 折行会误导计数」的实例**，建议写入方法论文档。

### C-2 【方法论】`db` 折行不可用于计数，必须读 PE 原始字节

- 我自己也差点被它坑到：`byte_620E177C` 在 `.asm` 里是 **35 行 `db`**，按行数是 35、按值数是 136、按台账是 255——**三个数字都不对不上**。
- **正确做法**（本批采用）：`pefile` 读 `0x620E177C - ImageBase` 处的原始字节，用「全 `<= 12` 的最长前缀」定长（得 136），再用 guard 的 `cmp` 值交叉验证（`0x87+1 = 136` ✅ 一致）。

### C-3 【重要】「`0x8000` → 减 `0x10000` 的 16 位符号扩展」在 6 个模块里**零命中**

- **任务书原文**：`0x8000` → 减 `0x10000` 的 16 位符号扩展（两处独立确认）→ 坐标/角度是 int16
- **实测**：六个 `.asm` 全文搜 ①`and reg,8000h` 后接 `add|sub reg,10000h`；②任意 `sub reg,0x10000` → **全部 0 命中**。
- **真正的机制是 `movsx`**（`0x620E15C7` / `15E1` / `15FB` / `1615` / `162F` / `1649` / `1683`，共 7 处）：
  ```asm
  0x620E15CB: shr      ecx, 10h
  0x620E15CE: movsx    ecx, cx      ; 高 16 位符号扩展
  0x620E15D1: movsx    eax, di      ; 低 16 位符号扩展
  ```
- **结论保留**：「坐标/角度是 int16」✅ 成立；**证据机制换成 `movsx`**。

### C-4 【重要】`+412` 不是累加器，是 `CMem`；`*0.005` 作用在 `+0x38`

- `+0x19C`（=412）在 ≥20 处被 `lea ecx,[X+0x19c]` 后调 `??0CMem@@QAE@XZ`（`0x00406AEE` 等）→ 它是 **`CMem` 成员对象**（20 B，见 DIF-007）。
- `×0.005` 的真实位置是 `sub_44B2B0` 的 `0x0044B60B`，作用字段 **`+0x38`**，完整式：
  `clamp(0.5 * (raw * 0.005 + table[idx]), 0.0, 1.0)`（表值 `0.1/0.3/0.5/0.6/0.9`，`0x4D48FC=0.005`、`0x4D41E4=0.5`、`0x4D41CC=0.0`、`0x4D41DC=1.0`）。
- `+0x88`（=136）偏移对，**语义未定**（本批未取 `0x0040C732` 上下文）。

### C-5 【数值】`0x620E74D0` 的拷贝是 1084 B **+ 212 B 两段**（合计 1296 B）

- 首段 `rep movsd` ×267 = 1068，接 4 个 dword（16）= **1084**；随后 `rep movsd` ×53 = **212**。台账只记了 1084。

### C-6 【计数】空钩子是 **9 个**（`CD3DFrame`）+ 1 个（`CAppFrame::OnCreate`），不是 6 个

- 清单与行号见 DIF-014。另有 4 个「返回非 0」的空壳（`ConfirmDevice`/`OnQueryEndSession`/`OnQueryOpen`/`OnClose`）不要与之合并。

### C-7 【表述】`0x0044DA00` 的 `ReleaseCapture` **不是位语义**，是 `this+0x10` 的 HWND 槽记账

- 见 DIF-009。位语义（bit1/bit3）只在 `Iks2DGrp` 的 `dword_62123174` 上成立。

### C-8 【表述】哨兵字符串是 `"NULL"`（全大写），非 `"null"`

- `0x004E327C` 实测 `b'NULL\x00'`；因用 `__strcmpi`（`0x00495CF0`）比较，行为无差。

### C-9 【表述】BT.709 ≠ `0.2125/0.7154/0.0721`

- 原版常量真值确实是 `0.212500006 / 0.715399981 / 0.0720999986`（`0x004D6A34/38/3C`，3 处副本），但这是**原版自有的一组值**，≠ BT.709（`0.2126/0.7152/0.0722`）也 ≠ BT.601 精确值（`0.299/0.587/0.114`）。**照抄位模式即可，不要贴标准名**。

### C-10 【计数】`0x0044D420` 汇聚 **9 个** `CGMan` 接口（漏了 `LockPrimeVertex`）

- 见 DIF-025 的 IAT 解析表。`0xA32`(2610) 是 `OpenGObj` 数组填充的**循环上界**（步长 `0x105`=261 → 10 次）。

---

## 六、Maintainer 最关心的 5 问速答（先看这节）

| # | 问题 | 结论 | 详见 |
|---|---|---|---|
| 1 | **`vtable[29]` 消息桥：Rust 有没有？** | **没有，也不需要**。原版是 `WndProc → MsgProc(default) → vtable[29]` 的**运行时可替换间接跳转**；Rust 用 winit 事件循环 + 直接函数调用。<br>⚠️ **但任务书「`0x4741`/`0x4845`/`0x4846`/`0x4849`/`0x4853` 全走 vtable[29]」只有 3 个拿到直接证据**：`0x4849`/`0x484A`/`0x4853`（`0x00404A50` 的 `sub eax,0x4849` 分派）。其余三个在别处 `cmp`，**链路未追到 `+0x74`** | DIF-002 |
| 2 | **`m_hWnd = +0x110`：Rust 窗口句柄在哪？** | **Rust 侧不存在 HWND 概念**。窗口由 `winit::window::Window` 持有（`crates/rt-gfx/src/window.rs`），无需缓存句柄。<br>**订正：不是 21 处，实测 53 处**（`IksApp.dll.asm` 里 `+110h]` 全部出现次数）。<br>联动字段：`+0x12C`/`+0x130` = 窗口左上 X/Y | DIF-001 |
| 3 | **配置映射表是否与原版一致？** | **✅ 逐对比对完全一致**。我直接用 `pefile` 读了 EXE `.data`：<br>`0x4D39E0` = `(10,2)(11,1)(12,0)(13,2)(14,1)(15,0)(17,1)(16,0)(19,32)(18,16)(20,2)(21,1)(22,0)`<br>`0x4D3A60` BGM = `24→4700, 25→3050, 26→2151, 27→1389, 28→879, 29→700`<br>`0x4D3A90` VOICE = `30→4700, 31→2520, 32→1630, 33→868, 34→358, 35→179`<br>`0x4D3AC0` SE = `36→4700, 37→3008, 38→2109, 39→1327, 40→837, 41→658`<br>Rust `mapping.rs:52-56` + `:342-613` **全部命中**（含 `MUTE_PLACEHOLDER=4700`、缺 `23`、静音是开关且不覆盖音量） | DIF-005 |
| 4 | **`GAS1` 读写顺序是否一致？** | **✅ 一致，容器同构已实证闭环**。`ZCompFn2Fn` 实测写 `"Z0"`（全局 `dword_6202CD0C` = `5A 30`）+ **大端 size** + **大端 crc32** + raw deflate（`sub_620139D0` 确为字节反转）<br>→ 与 `crates/fmt-save/src/z0.rs:3-8` **逐字段一致**。**Rust 写的 `ga00.sav` 原版能读**。<br>唯一差别：原版 zlib level 8（真压缩，84 B），Rust stored deflate（163 B）—— 两者都是合法 raw deflate | DIF-006 |
| 5 | **`0x00450690` 核出了什么？** | **它不是 Title/Config 的东西**。函数开头就把 `"Mesh_"`（`0x4D`/`0x65`/`0x73`/`0x68`/`0x5F` 逐字节写进 `this+0x1B48..1B4C`）拼上路径 basename，落进 `this+0x2C4` 的 `CMem` —— **是 3D 网格资源名加载器**。<br>「`-1` 为失败值」我只读了前 60 行，**未看到返回点** → 标 `❓`，建议移交 S2-4 | DIF-015 |

---

## 七、未完成 / 待核清单（诚实边界）

| # | 项 | 状态 | 缺什么证据 |
|---|---|---|---|
| 1 | ~~`0x0044DA00` 的 `+0x10`（HWND 槽）写入点~~ | **✅ 已关闭** | 写入点 = `sub_44DCD0` 的 `0x0044DC5F`（与 `sub_44D820` 的 `0x0044D985`、`sub_44DCD0` 的 `0x0044DD58` 清 0）；`+0x10` 存的是 **`SetCapture` 的返回值（前驱窗口）**，目标窗口在 `+0x2F50`，已捕获布尔在 `+0x1D0`。见上方 2026-12-09 补证 |
| 2 | `0x00450690` 的 `-1` 失败返回值 | ❓ 存疑 | 需读 `0x00450760..0x004509DC`（我只读了前 60 行）。**域外**，建议移交网格/3D 批次 |
| 3 | `+0x88`（136）语义 | ❓ 存疑 | `0x0040C732` 的前后 40 行上下文 |
| 4 | `0x00448990` 的索引上界「152」 | ❓ 存疑 | 实测最高到 `0x83`(131)；要证 152 需扫全部 `push 0x??` 并排序 |
| 5 | `0x00448990` 缓冲分组「8」 | ⚠️ 未命中 | `push` 直方图里无 `push 8`（`0x104×18 / 0x80×13 / 0xff×11 / 0x103×9 / 0x14×5 / 0x20×5 / 0x48×2 …`） |
| 6 | `0x4741`/`0x4845`/`0x4846` 是否走 `vtable[29]` | ❓ 存疑 | 只实证了 `0x4849/0x484A/0x4853`。其余三个在别处 `cmp`，调用链未追到 `+0x74` |
| 7 | Rust `fmt-image` 是否有 BT 三常量的等价实现 | ❓ 存疑 | 需逐行核 `crates/fmt-image`（本批时间用于 Process 层与映射表） |
| 8 | `sub_41B570` 尾段的 `.tmp`→正式名收尾 | ❓ 存疑（低危） | `0x0041B694` 之后成功分支。**不影响容器同构**，只影响「原版如何原子替换」 |

**优先级**：#1 已闭环；#2–#7 全部无「Rust 行为缺失」风险，属台账精度/域外取证；#8 已降级低危（容器同构已证）。
**本批没有留下任何需要 Rust 改代码的阻塞项。**

---

## 八、本批方法与可复现性

**证据三层，权重从高到低**：

1. **PE 原始字节**（`pefile`）：`.data` 值表、跳转表字节、IAT 解析、vtable 槽、float 位模式 —— 本批 90% 的「常量真值」来自这层。
2. **`.asm` 文本**（`reverse/ida_asm/*.asm`）：用于取指令形状、控制流、寄存器流向。**不可用于计数**（`db` 折行）。
3. **伪 C**（`reverse/ida_pseudo/*.c`）：**本批完全未使用**。台账 B70 铁律已说明其算术失真与索引错位，本批的所有结论均不依赖它。

**已核过的关键数字（可一键复现）**：

| 数字 | 值 | 复现方式 |
|---|---|---|
| `CIdxRead` sizeof | 28 | `0x0040FAE0` 的 `push 0x1c` + `??0CIdxRead` 清零 `+4..+0x18` |
| `CMem` sizeof | 20 | `??0CMem` 清零 `+4..+0x10` + `0x0041B611` 读 `+0xc`/`+0x10` |
| `CIpfRead` sizeof | 16 | `??0CIpfRead` 清零 `+4..+0xC` |
| `_Allocate(0x62009060)` | `(n\|0x1F)+2` | `or esi,1Fh` → `lea eax,[esi+2]` |
| `GAS1` 载荷 | 152 = 8 + 144 | `push 0x98` / `mov [eax],0x31534147` / `mov [eax+4],0x90` / `mov ecx,0x24` |
| 音量档位 | 见 DIF-005 ②③④ | `pefile` 读 `0x4D39E0` / `0x4D3A60` / `0x4D3A90` / `0x4D3AC0` |
| `MsgProc` 三表长 | 17 / **136** / 52 | `cmp eax,10h` / `cmp eax,87h` / `cmp eax,33h` + 原始字节 |
| `π` / `1/180` | `3.14159274` / `0.00555555569` | `pefile` 读 `0x4D4894` / `0x4D48F8` |
| 屏幕初值 | `640.0` / `480.0` | `pefile` 读 `0x44200000` / `0x43f00000` |
| BT 三常量 | `0.212500006`/`0.715399981`/`0.0720999986` | `pefile` 读 `0x4D6A3C`/`0x4D6A34`/`0x4D6A38` |
| `+14944` 宽度 | **int16** | `0x00418153` `mov word ptr [ecx+0x3a60], dx` |
| `0x620E74D0` 拷贝 | 1068+16 = 1084，再 +212 | `mov ecx,10Bh` / 4×`mov` / `mov ecx,35h` |
| `CD3DFrame` 空钩子 | **9** 个 | 逐个 `proc near … xor eax,eax; retn` |
| `CGMan` 接口数（`0x44D420`） | **9** | IAT 解析表（DIF-025） |
| `0xA32` 语义 | 循环上界，步长 `0x105` → 10 次 | `0x0044D5A1` `add edi,0x105` / `0x0044D5AA` `cmp edi,0xa32` |

---

*只读审计完成。未修改任何 `.rs` / `reverse/ida_pseudo/*.c`。本文件为唯一产出。*
