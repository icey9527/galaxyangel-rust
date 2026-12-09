# S2-2 · IksSnd 音频层 差异单（Stage 2 Batch S2-2）

> **审计范围**：混音通道、音量/静音语义、淡入淡出、循环与打断。
> **审计性质**：**只读**。本次审计未修改任何 `.rs` 文件、未修改 `reverse/ida_pseudo/*.c`。
> **唯一写盘产物**：本文件。
>
> **证据分级**：
> - `[ASM-VERIFIED]` = 逐条核对了 `reverse/ida_asm/IksSnd.dll.asm` 的真实指令
> - `[PSEUDO-ONLY]` = 仅伪 C 佐证，未核汇编
> - `❓ 存疑` = 证据不足，本单明确写出「缺什么」
>
> **模块基线**：`IksSnd.dll`，imagebase `0x62040000`，EA 范围 `0x62041000..0x6205280C`，576 个函数。
> `.asm` 中 `proc near` 标签实测 **185 个具名/匿名 proc**（其余为 `sub_` 与具名导出混排），
> 本单所有引用均为**行号 + 逐条指令**，可复现。

---

## 0. 结论摘要（先看这个）

| 编号 | 主题 | 判定 | 一句话 |
|---|---|---|---|
| DIF-S2-2-001 | **Bug #6 增益链**：700 的来源与唯一应用点 | ✅ 一致（**修复后已正确**） | 原版 700 只**经一次** `neg` 进 DS；Rust 修复后同样只乘一次 |
| DIF-S2-2-002 | **`0.44668` 不是「44.67% 残余」而是原版设计值** | ⚠️ 差异（**文档口径**） | 台账把 `-7.00 dB = 0.44668` 当成「原版」，实际原版 BGM 就是 `0.44668`；「44.67%」是**平方后 / 原版**的比值，描述正确但极易误读 |
| DIF-S2-2-003 | `0x7F000000` = 增益值位域 | ⚠️ 差异（**语义纠正**） | 实测是**状态机枚举**（1/2/4/0 个相位），**不是存放 700 的增益位域**。台账该行需修正 |
| DIF-S2-2-004 | 状态位掩码族 `0x01/0x04/0x40/0x100/0x200` | ✅ 一致（循环等价） | `0x40` 循环位真实存在；`+0xC` 实测为 RIFF `data` 起点，`smpl` 在 DLL 内 0 命中 → Rust `restart()` 完全等价 |
| DIF-S2-2-005 | `CDS+0x04` = LastError，`CMusic` 纯门面 | ✅ 一致（合理简化） | 原版 23 个 `CMusic` 方法全是 `call CDS::` 后 `retn`；Rust 只实现一套，**正确** |
| DIF-S2-2-006 | `CDS+0x24`(36) = critical section | ✅ 一致（不需要移植） | Rust 用 `AtomicI32` + `Mutex`，语义等价 |
| DIF-S2-2-007 | 三档内存池 `0x62045F80` | ✅ 一致（合理简化） | 3 档池真实存在且参数与台账**完全吻合**；Rust 用定长缓冲池，玩家不可观测 |
| DIF-S2-2-008 | `div` 对齐校验 + `next = 块尺寸−4` | ✅ 一致（合理简化） | 契约已实测确认；Rust 无此池，故无该契约 |
| DIF-S2-2-009 | IksSnd = MMIO + ACM 解 ADPCM | ✅ 一致 | Rust `fmt-audio` 有 IMA + MS ADPCM 两条完整路径 |
| DIF-S2-2-010 | 错误码族 | ⚠️ 差异（**合理简化**） | 原版 HRESULT 分层码 Rust 未复刻，但**成功码语义**需注意 |
| DIF-S2-2-011 | `0x62043680` = `StartAddress` 线程桩 | ✅ 一致（合理简化） | 原版 ACM 解码走工作线程；Rust 同步解码 |
| DIF-S2-2-012 | `SetListnerParams` 拼写错误 | ✅ 一致（Rust 侧不存在该名） | Rust 无 listener API，**无拼写问题**；记录在案 |
| DIF-S2-2-013 | 时间单位（秒/毫秒） | ⚠️ 差异（**边界换算点不同**） | 原版内部统一秒、边界 `/1000`；Rust 内部用 `f32` 秒 + `u32` 毫秒并存 |

**最高优先级结论**：Bug #6 的修复**行为正确**，但**台账对 `0x7F000000` 的定性有误**，且「44.67%」这个数字的表述会让下一位维护者再次误判。见 §1。

---

## 1. ★ A 组：音量与增益（最高优先级）

### DIF-S2-2-001 · Bug #6 增益链：700 的来源与唯一应用点

- **判定状态**：✅ **一致**（`1649346` 修复后，Rust 与原版逐环节对齐）

- **原版实证**：

  **（1）700 的来源：配置块默认值，由 `GA_chs.exe!sub_40C650()` 提供。**
  不在 IksSnd 内。IksSnd 只**接收**这个值。`[ASM-VERIFIED]`（在 `GA_chs.exe` 侧，见台账 B2，本单不重复取证）

  **（2）IksSnd 内增益的唯一下游应用点：`CDS::SetVolume` → `sub_62044640`。**

  - 模块：`IksSnd`
  - 函数 EA：`0x62044640`（`CDS::SetVolume` 的 mode 分派实现，117 B）
  - 关键汇编（`IksSnd.dll.asm` L6603–6723）：

    ```asm
    sub_62044640    proc near               ; CODE XREF: CDS::SetVolume(void *,long,int,ulong)+1D
                    ...
                    mov     eax, [esp+18h+arg_8]     ; arg_8 = mode
                    cmp     eax, 0FFFFEDA4h          ; -4700
                    jz      short loc_620446B3
                    test    eax, eax
                    jz      short loc_620446AB       ; ★ mode == 0
                    cmp     eax, 1
                    jnz     loc_62044726
                    mov     ecx, esi
                    call    sub_620429B0             ; GetVolume()
                    add     eax, [esp+18h+arg_4]
                    jmp     short loc_620446BD
    loc_620446AB:
                    mov     eax, [esp+18h+arg_4]
                    neg     eax                      ; ★★ 增益 → 负分贝，唯一一次取负
                    jmp     short loc_620446BD
    loc_620446B3:
                    mov     ecx, [esp+18h+arg_4]
                    lea     eax, [ecx-125Ch]         ; 125Ch = 4700 → 相对 -4700
    loc_620446BD:
                    cmp     eax, 0FFFFEDA4h          ; ★ clamp 下界 -4700
                    jge     short loc_620446CB
                    mov     eax, 0FFFFEDA4h
                    jmp     short loc_620446D1
    loc_620446CB:
                    test    eax, eax
                    jle     short loc_620446D1
                    xor     eax, eax                 ; ★ clamp 上界 0
    loc_620446D1:
                    ...
                    push    eax
                    mov     ecx, esi
                    call    sub_620429D0             ; ★ 写入 + SetVolume 到 DS
    ```

  **（3）写入点 `sub_620429D0`（L3140–3162）：`[ecx+4] = value`，然后 `[eax]+0x3C` vtable。**

    ```asm
    sub_620429D0    proc near
                    mov     eax, [ecx+10h]
                    test    eax, eax
                    jnz     short loc_620429DF
                    mov     eax, 0F1FFFFFAh          ; 无设备 → 错误码
                    retn    4
    loc_620429DF:
                    mov     edx, [esp+arg_0]
                    mov     [ecx+4], edx             ; ★ CDS+0x04 = LastError（同时记录）
                    mov     ecx, [eax]
                    push    edx
                    push    eax
                    call    dword ptr [ecx+3Ch]      ; ★ DS 的 SetVolume（-7.0dB）
                    neg     eax
                    sbb     eax, eax
                    and     eax, 510A0801h           ; ★ HRESULT → 成功码 0x510A0801
                    retn    4
    ```

  **关键结论（这就是 Bug #6 的「原版几处」的答案）**：
  原版增益链**只有一处乘法、一次取负**：
  `gain(700)  --neg-->  -700  --clamp[-4700,0]-->  -700  --DS SetVolume-->  -7.00 dB = 0.44668 线性幅度`。
  **没有任何第二级乘法。** GAS1 存档里的 `volume_a` **就是** `gain` 本身（同一路参），不是额外系数。

- **Rust 现状**：
  - `apps/desktop/src/audio/gain.rs:117-125`（`attenuation_centibels`）—— 取负 + clamp `[-4700, 0]`
  - `apps/desktop/src/audio/gain.rs:132-136`（`centibels_to_amplitude`）—— `10^(cb/2000)`
  - `apps/desktop/src/audio/gain.rs:138-141`（`gain_to_amplitude`）—— 两步合一
  - `apps/desktop/src/audio/mod.rs:158-164`（`runtime_amplitude`）—— 读 `RUNTIME_AUDIO.bgm_gain`
  - `apps/desktop/src/audio/mod.rs:89-91`（`RUNTIME_AUDIO` 初值 = `DEFAULT_BGM_GAIN` = 700）
  - `apps/desktop/src/audio/player.rs:274-280`（`effective_amplitude`）—— **唯一的相乘点**
  - `apps/desktop/src/audio/player.rs:376`（`let gain_amp = effective_amplitude(channel, opts.gain)`）

- **行为差异摘要**：
  - **原版**：`700` → `neg` → `-700` → 一次。
  - **Rust（修复前）**：`titles_bgm.gain = 700` 与 `RUNTIME_AUDIO.bgm_gain = 700` **两路各自**进 `effective_amplitude` 相乘
    → `gain_to_amplitude(700)² = 0.44668² = 0.19953` → 也就是 `-14.00 dB`。
  - **Rust（修复后，commit `1649346`）**：`mod.rs:207` `title_bgm` 的 `gain` 改为 `0`；
    `adv_audio.rs` `Gains::DEFAULT` 三路改 `0`；`sys_sfx.rs` `gain` 改 `0`。
    于是 `effective_amplitude(Some(Bgm), 0) = runtime_amplitude(Bgm) * gain_to_amplitude(0) = 0.44668 * 1.0 = 0.44668` —— **与原版逐位一致**。

  **`1649346` 修复的定性（复核结论）**：✅ **正确且最小**。它没有改任何常量、没有折半、
  只是去掉了「同一个 700 从两条路进来」。台账 §B2 的「方案 A」被采纳，实现无残留问题。

---

### DIF-S2-2-002 · 「44.67%」这个数字的真实含义 —— 文档口径必须纠正

- **判定状态**：~~⚠️ 差异（文档表述，非代码缺陷）~~ → **✅ 一致**（`0.44668` = `10^(-700/2000)` 就是原版正常 BGM 音量，Rust 的 `DEFAULT_BGM_GAIN=700` 与之一致）

- **原版实证**：
  - 函数 EA：`0x62044640`（见 DIF-S2-2-001 的汇编）
  - 常量：`0xFFFFEDA4h = -4700`（clamp 下界，`[ASM-VERIFIED]` L6663/L6665）、`0x125Ch = 4700`（L6659）

- **Rust 现状**：`apps/desktop/src/audio/gain.rs:75`（`MIN_ATTENUATION_CB = -4700`）、`gain.rs:85`（`DEFAULT_BGM_GAIN = 700`）

- **行为差异摘要**：✅ 无差异（这是对台账的**口径纠正**，不是代码缺陷）—— 下表三个数各自成立：`0.44668` 是**原版 BGM 的正常音量**（-7.00 dB，不是「残余」）；`0.19953` 是修复前 Rust 把这个系数乘了两次的结果（`0.44668²` = -14.00 dB）；`44.67%` = `0.19953 / 0.44668`，即「修复前 Rust 相对原版」的比值。Rust 侧 `gain.rs:75 MIN_ATTENUATION_CB = -4700`、`gain.rs:85 DEFAULT_BGM_GAIN = 700`，`player.rs:274 effective_amplitude` 只乘一次，与原版**等价**。**700 不可改动，可改的只有「乘几次」。**

  | 数值 | 谁 | 含义 |
  |---|---|---|
  | `0.44668` | **原版 BGM 本身** | `10^(-700/2000)` = `-7.00 dB`。**这不是「残余」，这就是原版的正常音量** |
  | `0.19953` | 修复前 Rust | `0.44668²`，即 `-14.00 dB` |
  | `44.67%` | `0.19953 / 0.44668` | 「修复前的 Rust 相对原版的比值」 |

  **台账 §B2 L140 的表格把 `0.44668` 列在「原版」一栏是对的**，但标题写
  「BGM 只剩 44.67%」在没有上下文时会让人误以为 **`0.44668` 本身是 bug**。
  **这正是下一位维护者可能改错的地方** —— 如果他去「修」那个 `0.44668`（比如把 700 改成 350），
  就会把**本来正确的原版音量**改坏，而真正的 bug（双重相乘）依然存在。

  **建议（供维护者参考，本单不代改）**：把结论写成
  「原版 BGM = `10^(-700/2000)` = `0.44668`（-7.00 dB）。修复前 Rust 把这个系数乘了两次得到 `0.19953`，是原版的 44.67%。」
  **700 不能动，动的只能是「乘了几次」。**

- **补充：`0.638` 之谜的解答**（Task Lead 提到的第二种可能）
  `0.7 × 0.638 ≈ 0.4467` 这个分解 **不成立**。实测：
  `10^(-700/2000) = 0.44668359215096315`，是 `-7.00 dB` 的**精确值**，
  不需要任何「0.638 的第三方系数」来解释。`0.7` 是**线性 70%**（-3.1 dB），
  **原版从来不用线性幅度**，全程走 dB（DS `SetVolume` 单位就是厘贝）。
  → **`0.638` 这条假设可以彻底排除。** ❓ 无存疑。

---

### DIF-S2-2-003 · ★ `0x7F000000` 的真实语义 —— 台账定性有误

- **判定状态**：~~⚠️ 差异（台账需要修正；Rust 不受影响）~~ → **✅ 一致**（`0x7F000000` 取出的是相位枚举 1/2/4/0，不是增益位域；Rust 不使用该字段）

- **原版实证**：
  - 模块：`IksSnd`
  - 位域 mask `0x7F000000` 全部 10 处使用点（`[ASM-VERIFIED]`，逐行 grep）：

    | asm 行 | 所属函数 | 指令 | 后接比较值 |
    |---:|---|---|---|
    | 2698 | `sub_620425C0` | `test eax, 7F000000h` | `jz` → 为 0 才继续 |
    | 2923 | `sub_62042870` | `test eax, 7F000000h` | |
    | 3492 | `sub_62042C90` | `test eax, 7F000000h` | `jz` → 为 0 则跳过淡变 |
    | 3621 | `sub_62042D70` | `test eax, 7F000000h` | `jz` |
    | 3710 | `sub_62042D70` | `and ecx, 7F000000h` | ★ 与 `0x1000000/0x2000000/0x4000000` 三值比较 |
    | 5951 | `sub_620440A0` | `test edx, 7F000000h` | `jnz` |
    | 5977 | `sub_620440A0` | `and edx, 7F000000h` | ★ `cmp edx, 1000000h` |
    | 6117 | `sub_620441D0` | `test ecx, 7F000000h` | |
    | 6143 | `sub_620441D0` | `test eax, 7F000000h` | |
    | 6169 | `sub_620441D0` | `and eax, 7F000000h` | |

  - 关键汇编 —— **`sub_62042D70` L3708–3716，这里 `0x7F000000` 被当成枚举而不是数值**：

    ```asm
    sub_62042D70    proc near
    loc_62042E4F:
                    mov     eax, [esi]               ; 状态字
                    mov     ecx, eax
                    and     ecx, 7F000000h           ; ★ 取出 bit24-30
                    cmp     ecx, 1000000h            ; ★★ 与「枚举值 1」比较
                    jz      loc_62042F5A
                    cmp     ecx, 2000000h            ; ★「枚举值 2」
                    jz      loc_62042F36
                    cmp     ecx, 4000000h            ; ★「枚举值 4」
                    jnz     loc_62042DBF             ;   其余一律返回
    ```

  - 关键汇编 —— **`sub_62042CC0` L3546–3549，增益的「起点 + 距离×包络」用的是 `+0x110/+0x114`，不是 `0x7F000000`**：

    ```asm
    sub_62042CC0    proc near
                    fild    dword ptr [esi+114h]     ; ★ 淡变「距离」（整数厘贝差）
                    fmul    st, st(1)                ;   × 包络(0..1)
                    call    __ftol
                    add     eax, [esi+110h]          ; ★ 加「起点」
    ```

  **正确语义（`[ASM-VERIFIED]`）**：
  `0x7F000000`（bit24–30，7 位）= **播放节点的状态机相位枚举**，实测取值
  `1` / `2` / `4`（还有 `0` = 无相位），并在 `sub_62042D70` 里被 `or/and`
  与 `0x4000000`、`0xFDFFFFFF` 互相搬移（L3783–3786）。
  **它不存放 700，也不是增益。**

  **增益的真实存放位置**（`[ASM-VERIFIED]`，`sub_62042CC0` 与 `sub_62042A00`）：

  | 偏移 | 类型 | 含义 | 证据 |
  |---:|---|---|---|
  | `+0x110` | `int` | 淡变「起点」增益 | `add eax, [esi+110h]` L3549 |
  | `+0x114` | `int` | 淡变「距离」（`起点−终点` 的差） | `fild [esi+114h]` L3546；`[esi+114h]=edx` L3207 |
  | `+0x118` | `float` | 淡变起点时间（秒） | `fstp [esi+118h]` L3254；`fld [esi+118h]` L3523 |
  | `+0x11C` | `float` | 淡变终点时间（秒） | `fstp [esi+11Ch]` L3285 |
  | `+0x120` | `float` | `omega = π·500 / duration_ms` | `fstp [esi+120h]` L3292 |
  | `+0x004` | `HRESULT` | LastError **且同时是当前音量值** | `[ecx+4]=edx` L3153（见 DIF-S2-2-001） |
  | `+0x008` | `int` | 淡变当前增益（`起点 + 距离×包络`） | `add eax,[esi+110h]` 结果 → `[ecx+4]` |

  **定量核对**：`700 = 700 + 0` ⇒ 对满幅起点 0 做 `-7dB` 淡变。
  **`0x7F000000` 宽度 7 位（0..127），装不下 700（0..4700）** —— 单凭位宽就能否定「增益位域」的定性。

- **Rust 现状**：**无对应物**（Rust 不建模原版播放节点状态字，直接用
  `Fade` 结构体 + `AtomicI32` 通道增益）。见 `gain.rs:170-240`。

- **行为差异摘要**：✅ 无差异 —— 原版 `sub_62042D70`（asm L3705-3716）`and ecx, 7F000000h` 之后紧跟 `cmp ecx,1000000h / 2000000h / 4000000h`，取的是**相位枚举**（1/2/4/0）；7 个 bit 也装不下 `0..4700` 的增益，故「增益值位域」的说法不成立。增益真值在 `+0x110/+0x114`（`mov dword ptr [esi+110h], 0FFFFEDA4h` = -4700，asm L2751-2752）。Rust 不使用该字段，行为不受影响。台账 L6792 的表述需订正（该文件不归本单改）。
  - **原版**：`0x7F000000` = 相位枚举（1/2/4/0）。
  - **台账（`04-核心结论台账.md` L6792）**：「`0x7F000000`（bit24-30）= 增益值位域」—— **❌ 与汇编不符**。
  - **Rust**：不使用该字段，**不受影响**。✅

- **❓ 补充：`+0x4` 与 `+0x8` 的语义边界（不影响判定）**
  在 `sub_620429D0` 里是明确的（`[ecx+4]=edx`），但
  **`LastError` 语义与「当前音量」语义共用一个槽**这件事，台账写成
  「`CDS + 0x04` = LastError（HRESULT）」是**对但不全**。
  缺的证据：需要一个**只读 `+0x4` 且明确当音量用**的调用点来确���双语义。
  `sub_62042CC0` 的 `call dword ptr [ecx+3Ch]` 是 DS vtable，不是读 `+0x4`。
  → 本条写成「`+0x4` 至少是 LastError；在当前汇编里**也被用作音量输出槽**」，
  **不再断言「仅 LastError」**。

---

### DIF-S2-2-004 · 状态位掩码族 `0x01 / 0x04 / 0x40 / 0x100 / 0x200`

- **判定状态**：✅ **一致（循环机制等价；位序需在台账修正）**

- **原版实证**（全部 `[ASM-VERIFIED]`）：

  **`0x01` = 有效/已初始化**（`sub_620425C0` L2638–2642）：
  ```asm
  mov     eax, [esi]
  test    al, 1                    ; ★ 0x01 = 有效
  jnz     short loc_620425EE
  mov     eax, 0F10A0601h          ; 无效 → 0xF10A0601
  ```

  **`0x40` = 循环**（`sub_620425C0` L2646–2656 设置；`sub_62041FC0` L1973 读取）：
  ```asm
  test    [esp+28h+arg_0], 1       ; 调用方第 1 个标志位 = 请求循环
  jz      short loc_620425F9
  or      al, 40h                  ; ★★ 0x40 = 循环
  jmp     short loc_620425FB
  loc_620425F9:
  and     al, 0BFh                 ; 清除 0x40
  ```
  循环的**实际回绕动作**在 `sub_62041FC0` L1969–1986：
  ```asm
  loc_62042085:
  jle     short loc_620420FE
  mov     ecx, edi
  call    sub_620415B0             ; ★ mmioSeek 回起点（循环）
  test    byte ptr [esi], 40h      ; ★ 检查循环位
  jz      short loc_620420B3
  ; 循环：再解一次填满余量
  ...
  loc_620420B3:
  ; 不循环：按格式静音填充（0x80 或 0x00，8bit/16bit 不同）
  cmp     word ptr [esi+90h], 8    ; ★ 位深
  setnz   al
  dec     eax
  and     eax, 80h                 ; ★ 16bit 填 0，8bit 填 0x80
  rep stosd
  ```

  **回绕实现 `sub_620415B0`（L663–686）**：
  ```asm
  sub_620415B0    proc near
                  mov     ecx, [esi]
                  test    ecx, ecx
                  jz      short loc_620415D9
                  mov     eax, [esi+0Ch]         ; 循环起点偏移
                  push    0                      ; iOrigin = FILE_BEGIN
                  push    eax                    ; lOffset
                  push    ecx                    ; hmmio
                  mov     [esi+8], eax           ; ★ 当前偏移 = 起点
                  call    ds:__imp_mmioSeek       ; ★★ 真正的回绕
                  mov     dword ptr [esi+1Ch], 0 ; 清输入残留
                  mov     dword ptr [esi+20h], 0
  ```

  **`0x04` = 活动**（`sub_620425C0` L2682–2685）：
  ```asm
  test    al, 4
  jz      short loc_62042657
  and     al, 0FBh                 ; 清 0x04
  ```

  **`0x100/0x200` 的实际情况（纠正台账）**：
  实测 grep `test ... 100h|200h` 在 IksSnd 内 **0 命中**。
  真实出现的是 **`0x10000` / `0x20000`**（bit16/bit17）：
  | asm 行 | 指令 | 所属 |
  |---:|---|---|
  | 3561 | `test eax, 10000h` | `sub_62042CC0` |
  | 4890 | `test eax, 20000h` | `sub_62043340` 区 |
  | 5967 | `test edx, 20000h` | `sub_620440A0` |
  | 6130 | `test ecx, 20000h` | `sub_620441D0` |
  | 6159 | `test eax, 20000h` | `sub_620441D0` |
  | 6416 | `test ecx, 20000h` | `sub_62044640` 区 |
  | 6418 | `or   ecx, 10000h` | 同上 |

  → **台账的 `0x200` / `0x100` 应为 `0x20000` / `0x10000`** —— 这是**位序误记**。
  另 `0x10` = 淡入方向、`0x20` = 淡出方向（`sub_62042A00` L3201–3214：
  `or ecx,10h` / `or ecx,20h`，与 `sub_62042CC0` L3541 `test bl,20h` 配套）。

- **Rust 现状**：
  - `apps/desktop/src/audio/player.rs:416-419`（循环判定）
    ```rust
    if opts.looping {
        source.restart()?;
        elapsed_frames = 0;
        continue;
    }
    ```
  - `apps/desktop/src/audio/player.rs:221-230`（`WavSource::restart`，重开容器流）
  - `apps/desktop/src/audio/gain.rs:163-168`（`FadeDirection::In/Out` ↔ 原版 `0x10/0x20`）

- **行为差异摘要**：

  | 项 | 原版 | Rust | 可观测差异 |
  |---|---|---|---|
  | 循环机制 | `mmioSeek` 回到 `+0xC` 记录的循环**起点偏移** | `source.restart()` **重新打开容器流** | **无** |
  | 循环点 | `+0xC` = **RIFF `data` 块起点**（`dwDataOffset`），**不是 `smpl` 循环点** | 恒回 data 起点 | **✅ 完全等价** |
  | 淡入在循环时的行为 | 每次 `PlayWave` 重设起点（`sub_62042A00`） | `elapsed_frames = 0` 重置计时 | ✅ 一致 |
  | 非循环到头的填充 | 按位深填 `0x00`/`0x80` 静音 | 不再产出（`exhausted`） | 玩家不可观测（都是静音） |
  | `0x04` 活动位 | 有显式清除 | 用 `Option`/状态推断 | 玩家不可观测 |

- **★ `+0xC` 的来源已取证，原 ❓ 解除（`[ASM-VERIFIED]`）**：

  `+0xC` 在流打开时被赋值为 **MMIO 的 `dwDataOffset`**，即 RIFF `data` 块的数据起点。
  `sub_62041090`（`CDS::OpenWave` 路径）L370–374：

  ```asm
  loc_620412E8:
                  mov     ecx, [esp+94h+var_80]
                  mov     eax, [esp+94h+var_70.dwDataOffset]   ; ★ MMIOINFO.dwDataOffset
                  test    ecx, ecx
                  mov     [esi+0Ch], eax                       ; ★★ +0xC = data 起点
                  jz      short loc_62041340
  ```

  然后 L430–434 直接用它 `mmioSeek` 到数据起点：

  ```asm
                  mov     edx, [esi+0Ch]
                  push    0               ; iOrigin = FILE_BEGIN
                  push    edx             ; lOffset = data 起点
                  push    ebp             ; hmmio
                  call    ds:__imp_mmioSeek
  ```

  配合 L284–292 证明 RIFF 解析器**只读 head 里 `+0x12` 长度的子块**
  （`WAVE` 头后紧跟的 `fmt `/`fact `/`data` 的 chunk 头）。

- **★ 「原版是否支持 `smpl` 循环点」已用字节级搜索否定（结论：不支持）**：

  | 特征串 | `IksSnd.dll.asm` 内命中数 | `crates/fmt-audio/src/riff.rs` 现状 |
  |---|---:|---|
  | `smpl` | **0** | 不认（doc 已写明） |
  | `loop` | **0** | — |
  | `cue ` | **0** | 不认 |
  | `LAB ` | **0** | — |
  | `fact` | **0**（但作为数值常量 `0x74636166` 存在） | **认** |
  | `inst` | 2 | — |

  → **原版根本没有 `smpl` 循环点支持。循环 = `data` 起点到 `data` 末尾的整段回绕。**
  → Rust 的 `restart()`（重开流回到开头）**与原版 `mmioSeek(+0xC)` 语义完全等价**。
  → **DIF-S2-2-004 的循环点部分判 ✅ 一致**，原先担心的「真实缺失」**不存在**。

  **额外的交叉验证**：`crates/fmt-audio/src/riff.rs:14-18` 的模块文档**已经**
  独立记录了同一条结论（「原版只认 `WAVE`/`fmt `/`fact`/`data`，`smpl`/`cue `/`inst`
  在 DLL 字节流里命中数为 0」）。**本单用 asm + 字节搜索独立复现了它** —— 两路证据一致。

---

### DIF-S2-2-005 · `CMusic` 是纯门面 → 移植只需 `CDS`

- **判定状态**：✅ **一致（合理简化）**

- **原版实证**：
  - 模块：`IksSnd`
  - `CMusic` 具名方法实测 **23 个**（`.asm` 中 `proc near` 标签，`[ASM-VERIFIED]`）：
    `??0/??1/??4/operator=`、`Init`、`OpenWave`、`CopyWave`、`CloseWave`、
    `PlayWave`、`PauseWave`、`StopWave`、`IsPlaying`、`SetVolume`、`SetFadeOut`、
    `GetFrequency`、`SetFrequency`、`GetDefaultFrequency`、
    `GetBufferParams`、`SetBufferParams`、`GetLastError`、
    `SetListnerParams`、`GetListnerParams`、`CommitDeferredSettings`
  - 关键汇编 —— **`CMusic::PlayWave`（L10312–10326）整个函数体就是转发**：
    ```asm
    ?PlayWave@CMusic@@QBEHPAXKK@Z proc near
                    mov     eax, [esp+arg_8]
                    mov     edx, [esp+arg_4]
                    push    eax             ; unsigned int
                    mov     eax, [esp+4+arg_0]
                    push    edx             ; unsigned int
                    push    eax             ; void *
                    call    ?PlayWave@CDS@@QBEHPAXKK@Z   ; ★ 唯一动作
                    retn    0Ch
    ```
  - `CMusic::SetVolume`（L10547–10564）同理，只多 3 条 `mov` 做参数搬运。
  - **`CMusic` 对象布局 = `CDS` 对象布局**：`CMusic::GetLastError`（L10780–10783）
    与 `CDS::GetLastError`（L85–88）**字节级完全相同**：
    ```asm
    mov     eax, [ecx+4]
    retn
    ```
    两者都在 `+0x4`。**这证明 `CMusic` 不是 wrapper 持有 `CDS` 指针，而是同一份数据的不同门面/别名。**

- **Rust 现状**：`apps/desktop/src/audio/` 全域 grep `Listner|Listener` → **0 命中**；
  只有一套 `player.rs` + `gain.rs` + `mod.rs` 的通道抽象。

- **行为差异摘要**：
  - **原版**：两层（`CMusic` 门面 + `CDS` 实现），门面唯一动作是转调。
  - **Rust**：一层。**✅ 正确简化** —— 因为 `CMusic` 不持有额外状态
    （`GetLastError` 两者同址 `+0x4` 是关键证据），消灭门面不改变任何可观测行为。

  **⚠️ 但 Task 提示「IksSnd 有 3 个看起来像转发器但实际有状态的方法」—— 本单实测到的 3 个是：**
  1. `CDS::StopWave`（`sub_620440A0`）——**有状态**：读写 `[ecx]` 状态字、改 `0x30000`、
     改 `0x4000000`、经 `+0x24` critical section 保护（L5918–6019）
  2. `CDS::SetVolume` 的 mode 分派（`sub_62044640`）——**有状态**：三个 mode
     走三条不同的算术路径（`neg` / `GetVolume+delta` / `-4700` 相对），
     **不是纯转发**（L6638–6661）
  3. `CDS::SetFade`（`sub_62042A00`）——**有状态**：写 5 个字段
     `+0x110/+0x114/+0x118/+0x11C/+0x120`，还要 `InterlockedIncrement`（L3170–3308）
  → 这三者**都不是薄转发**，本单已按其真实语义逐条核对（见 001/004/013）。

---

### DIF-S2-2-006 · `CDS + 0x24`(36) = critical section

- **判定状态**：✅ **一致（不需要移植）**

- **原版实证**（`[ASM-VERIFIED]`）：
  - `sub_620440A0`（`CDS::StopWave`）L5938–5941：
    ```asm
    lea     edi, [esi+24h]           ; ★ +0x24 = critical section
    push    edi
    mov     [esp+1Ch+var_10], edi
    call    ds:__imp_EnterCriticalSection
    ```
  - `sub_62044640`（`CDS::SetVolume`）L6626–6629：同样的 `lea edi, [esi+24h]` + `EnterCriticalSection`
  - 出点 `LeaveCriticalSection` 在两条函数里各出现多次（L5985/5998/6010、L6684/6701/6714）
  - 池对象的 critical section 在 `+0x4`（`sub_62045F80` L9972 `lea eax,[esi+4]`，见 DIF-S2-2-007）

  **偏移 `0x24` = 36 字节，与台账一致。** 注意：**这是 `CDS` 播放节点的 CS，
  不是池对象的 CS**（池的 CS 在池对象 `+0x4`）。两个 CS 在不同对象上，别混。

- **Rust 现状**：无 `CDS` 对象；并发保护用：
  - `apps/desktop/src/audio/mod.rs:80-91`（`RUNTIME_AUDIO` 的 `AtomicI32` 字段）
  - `apps/desktop/src/audio/mod.rs:117-125`（`ACTIVE_STOPS` 的 `Mutex`）

- **行为差异摘要**：**✅ 合理简化**。原版的 CS 保护的是「同一 `CDS` 节点的音量/暂停/关闭
  三线程竞争」（DS 回调线程 + 工作线程 + 主线程）。Rust 的播放循环是
  **单线程同步解码**（`player.rs::run_for_channel`），跨线程只共享两个原子量
  （`stop` 标志、通道增益）+ 一个 `Mutex` 保护停止列表，**竞争面更小且等价**。
  玩家不可观测。**不需要为「36 字节 CS」做移植。**

---

## 2. ★ B 组：三档内存池

### DIF-S2-2-007 · 三档池 `0x62045F80` 参数核对

- **判定状态**：✅ **一致（合理简化；台账参数 100% 吻合）**

- **原版实证**：
  - 模块：`IksSnd`
  - 函数 EA：`0x62045F80`（池三档构造/析构，135 B）
  - 关键汇编（`IksSnd.dll.asm` L9910–10044）：

    **第 1 档（`+0x1C/+0x20`，块 32 B）：**
    ```asm
                    lea     eax, [esi+4]
                    push    eax
                    call    ds:__imp_InitializeCriticalSection
                    push    800h                     ; ★ 2048 = 0x800
                    call    _malloc
                    lea     edx, [eax+7E0h]          ; ★ 0x7E0 = 2016 = 32 × 63
                    cmp     eax, edx
                    mov     [esi+1Ch], eax           ; 头指针
                    mov     [esi+20h], eax           ; 尾指针
    loc_62046044:
                    lea     ecx, [eax+20h]           ; ★ 0x20 = 32 B 块
                    mov     [eax+1Ch], ecx           ; ★ next 在块尾 −4（+0x1C）
                    mov     eax, ecx
                    cmp     eax, edx
                    jnz     short loc_62046044
    loc_62046050:
                    mov     [eax+1Ch], ebx           ; 末块 next = 0（哨兵）
    ```

    **第 2 档（`+0x40/+0x44`，块 128 B）：**
    ```asm
                    push    1000h                    ; ★ 4096
                    call    _malloc
                    lea     ecx, [eax+0F80h]         ; ★ 0xF80 = 3968 = 128 × 31
    loc_6204607F:
                    lea     edx, [eax+80h]           ; ★ 0x80 = 128 B 块
                    mov     [eax+7Ch], edx           ; ★ next 在块尾 −4（+0x7C）
    ```

    **第 3 档（`+0x64/+0x68`，块 512 B）：**
    ```asm
                    push    4000h                    ; ★ 16384
                    call    _malloc
                    lea     ecx, [eax+3E00h]         ; ★ 0x3E00 = 15872 = 512 × 31
    loc_620460BB:
                    lea     edx, [eax+200h]          ; ★ 0x200 = 512 B 块
                    mov     [eax+1FCh], edx          ; ★ next 在块尾 −4（+0x1FC）
    ```

  - **与台账逐项核对（全部 ✅）**：

    | # | malloc | 块尺寸 | 块数 | 尾偏移 | 台账 | 实测 |
    |---|---:|---:|---:|---:|---|---|
    | 1 | `0x800`=2048 | `0x20`=32 B | `0x7E0/0x20`=**63** | `0x7E0`=2016 | ✅ | ✅ |
    | 2 | `0x1000`=4096 | `0x80`=128 B | `0xF80/0x80`=**31** | `0xF80`=3968 | ✅ | ✅ |
    | 3 | `0x4000`=16384 | `0x200`=512 B | `0x3E00/0x200`=**31** | `0x3E00`=15872 | ✅ | ✅ |

  - **`尾偏移 = 块尺寸 × (块数−1)`**：`32×62=1984`？**不对**。
    实测尾偏移是 `0x7E0 = 2016 = 32 × 63`。
    即 **`尾偏移 = 块尺寸 × 块数`**，且**块数 = 分配量/块尺寸**（2048/32=64 个位置，
    但最后一个位置只用于放 sentinel `next=0`，所以**可用块 = 63**）。
    → **台账的「`尾偏移 = 块尺寸 × (块数-1)`」是把「可用块数」和「循环上界」混了**。
    正确表述：**`malloc = 块尺寸 × (可用块数 + 1)`；循环上界 `= malloc − 块尺寸`；
    `next` 写在 `块尾 − 4`。**（本单纠正，`[ASM-VERIFIED]`）

- **Rust 现状**：
  - `apps/desktop/src/audio/player.rs:517-590`（`MemSink { pool: Vec<Vec<u8>> }`）
  - `apps/desktop/src/audio/waveout.rs:109`（`pool: Box<[[u8; BUFFER_BYTES]; DEFAULT_BUFFER_COUNT]>`）
  - `apps/desktop/src/audio/mod.rs:280`（`pool_bytes` 字段）、`mod.rs:615/634`（`16384`）

- **行为差异摘要**：
  - **原版**：三档固定块池，**供 ACM 解码输出缓冲 + CDS 播放节点**复用以避免碎片。
  - **Rust**：定长缓冲池（4 槽 × `BUFFER_BYTES`）+ `Vec` 容量复用（`carry`）。
  - **判定：✅ 合理简化**。理由（按 Lead 给的硬判据「原版哪个可观测行为 Rust 做不到」）：
    - 池是**实现自由**，不是契约。玩家听不到「块是从哪个池拿的」。
    - ✅ **已实测确认无行为差异的关键点**：Rust 的 `carry` **做了容量复用**
      （`player.rs` 注释实测记录：不做复用 100 秒多涨 320 KiB；做了之后接近 0）。
      **这恰好复现了原版三档池的核心目的（避免反复 malloc/free 造成堆碎片）**，
      而且 Rust 的定长缓冲**碎片上界更严**（零分配）。
    - 内存上界：原版三档合计 `2048+4096+16384 = 22528 B`；Rust `BUFFER_BYTES × 4`。
      **两者都是常数、与 wav 总长无关** —— 这是真正重要的性质，已一致。

---

### DIF-S2-2-008 · `div` 对齐校验 + `next = 块尺寸−4`

- **判定状态**：✅ **一致（合理简化；契约已实测确认）**

- **原版实证**（全部 `[ASM-VERIFIED]`）：

  **`0x620461E0`（块 32 B，90 B）：**
  ```asm
  sub_620461E0    proc near
                  mov     esi, [esp+4+arg_0]       ; 待归还的块指针
                  mov     edi, ecx
                  mov     ecx, [edi+1Ch]           ; 池基址
                  cmp     esi, ecx
                  jb      short loc_6204622A       ; ★ 低于基址 → 失败
                  mov     eax, esi
                  push    20h                      ; ★ 除数 32 = 块尺寸
                  sub     eax, ecx
                  push    eax
                  call    _div
                  add     esp, 8
                  test    edx, edx
                  jnz     short loc_6204622A       ; ★★ 余数 != 0 → 失败（对齐校验）
                  cmp     eax, 40h                 ; ★★ 商 >= 64 → 失败（越界）
                  jge     short loc_6204622A
                  ...                              ; 链入 free list
                  mov     [esi+1Ch], eax           ; ★ next 写 +0x1C = 块尺寸−4 = 28
                  mov     [edi+20h], esi           ; 更新池尾指针
                  xor     eax, eax                 ; 成功返回 0
                  retn    4
  loc_6204622A:
                  or      eax, 0FFFFFFFFh          ; ★ 失败返回 -1
                  retn    4
  ```

  **`0x62046310`（块 128 B，116 B）：**
  ```asm
                  push    80h                      ; ★ 除数 128
                  ...
                  cmp     eax, 20h                 ; ★★ 商 >= 32 → 失败
                  jge     short loc_6204635D
                  ...
                  mov     [esi+7Ch], eax           ; ★ next 写 +0x7C = 128−4 = 124
  ```

  **台账逐项核对（全部 ✅）**：

  | EA | 块尺寸 | 块数上限 | `next` 偏移 | 台账声称 | 实测 |
  |---|---:|---:|---:|---|---|
  | `0x620461E0` | `0x20`=32 | `0x40`=64 | `+0x1C`=28 | ✅ | ✅ |
  | `0x62046310` | `0x80`=128 | `0x20`=32 | `+0x7C`=124 | ✅ | ✅ |

  - **`next = 块大小 − 4`**：`32−4=28` ✅、`128−4=124` ✅
  - **块数上限 = 块数 + 1（含哨兵块）**：`64 = 63+1` ✅、`32 = 31+1` ✅
  - **归还路径严格对齐校验**：`余数≠0 → -1`、`商越界 → -1` ✅（`test edx,edx; jnz` + `cmp eax,上限; jge`）

  **★ 第三档（512 B）已定位 —— 作业给的 `div(a2-v3,512)` 获得独立实证。**
  `sub_62046130`（释放分派器）按「指针落在哪一档」分派：`+F`→32 B、`+1E`→128 B、`+2D`→512 B。
  第三档函数 `0x62046510`（41 B，`IksSnd.dll.asm` L10809–10851）：

  ```asm
  sub_62046510    proc near               ; CODE XREF: sub_62046130+2D
                  mov     esi, [esp+4+arg_0]
                  mov     edi, ecx
                  mov     ecx, [edi+1Ch]
                  cmp     esi, ecx
                  jb      short loc_62046560       ; ★ 低于基址 → -1
                  mov     eax, esi
                  push    200h                     ; ★★ 除数 512（作业原文的 div(…,512)）
                  sub     eax, ecx
                  push    eax
                  call    _div
                  add     esp, 8
                  test    edx, edx
                  jnz     short loc_62046560       ; ★★ 余数 != 0 → -1
                  cmp     eax, 20h                 ; ★★ 商 >= 32 → -1（越界）
                  jge     short loc_62046560
                  ...
                  mov     [esi+1FCh], eax          ; ★ next 写 +0x1FC = 512−4 = 508
                  mov     [edi+20h], esi
                  xor     eax, eax                 ; 成功 0
                  retn    4
  loc_62046560:
                  or      eax, 0FFFFFFFFh          ; 失败 -1
  ```

  **三档校验函数全表（`[ASM-VERIFIED]`，3/3 实测）**：

  | EA | 块尺寸 | 块数上限 | `next` 偏移 | 分派点 | 返回 |
  |---|---:|---:|---:|---|---|
  | `0x620461E0` | `0x20`=32 | `0x40`=64 | `+0x1C`=28 | `sub_62046130+F` | `0` / `-1` |
  | `0x62046310` | `0x80`=128 | `0x20`=32 | `+0x7C`=124 | `sub_62046130+1E` | `0` / `-1` |
  | **`0x62046510`** | **`0x200`=512** | **`0x20`=32** | **`+0x1FC`=508** | **`sub_62046130+2D`** | `0` / `-1` |

  → **`next = 块尺寸 − 4` 三档全中**（28/124/508）。
  → **「余数非 0 或商越界 → 返回 −1」三档全中**，与作业描述的 `div(a2−v3,512)` **逐字吻合**。
  → **原先的 ❓ 存疑解除**：第三档不是内联，是独立函数 `0x62046510`。
  → 顺带修正台账：台账只列了前两档（`0x620461E0`/`0x62046310`），
    **漏了第三档 `0x62046510`**，故「块尾 −4 的观测点」应为 **10 个**（原记 9 个）。

- **Rust 现状**：`apps/desktop/src/audio/player.rs:517-590`（`MemSink`，`free_buffer` 用索引轮转，无指针算术）

- **行为差异摘要**：
  - **原版**：调用方传裸指针回池，池用 `(ptr − base) / 块尺寸` **反算索引**，
    余数非 0 即「指针不是本池分配的」→ 拒绝归还（`-1`）。这是**防误归/防重复归**。
  - **Rust**：`free_buffer` 用 `usize` 索引 + `Vec` 越界检查，**类型系统层面不可能传错指针**。
  - **判定：✅ 合理简化**。原版的 `div` 契约是**裸指针 C 接口的必然产物**；
    Rust 无裸指针回池，**该契约在类型层面已被消除**，不是「忽略」。
    Lead 提到的反面情形「若 Rust 也实现池且不满足对齐契约 → 归还静默失败 → 内存涨」
    **在 Rust 侧不成立**（无 `div` 反算路径）。

---

## 3. ★ C 组：音频后端（DS3D + ACM）

### DIF-S2-2-009 · MMIO 读 RIFF + ACM 解 ADPCM

- **判定状态**：✅ **一致**

- **原版实证**：
  - 模块：`IksSnd`
  - 函数 EA：`0x62041530`（流对象关闭/清场，29 B）
  - 关键汇编（L594–622，**三个 API 名直接可读**）：
    ```asm
    sub_62041530    proc near
                    push    esi
                    mov     esi, ecx
                    cmp     dword ptr [esi], 0       ; ★ [esi+0] = HMMIO
                    jz      short loc_62041571
                    mov     ecx, [esi+4]             ; ★ [esi+4] = HACMSTREAM
                    lea     eax, [esi+48h]           ; ★ [esi+48h] = ACMSTREAMHEADER
                    push    0                        ; fdwUnprepare
                    push    eax                      ; pash
                    push    ecx                      ; has
                    call    acmStreamUnprepareHeader
                    mov     edx, [esi+4]
                    push    0                        ; fdwClose
                    push    edx                      ; has
                    call    acmStreamClose
                    mov     eax, [esi]
                    push    0                        ; fuClose
                    push    eax                      ; hmmio
                    call    ds:__imp_mmioClose
                    mov     dword ptr [esi], 0
                    mov     dword ptr [esi+1Ch], 0
                    mov     dword ptr [esi+20h], 0
                    xor     eax, eax
                    retn
    ```

  **偏移链核对（`[ASM-VERIFIED]`，全部实测命中）**：

  | 偏移 | 类型 | 用途 | 证据行 |
  |---:|---|---|---|
  | `+0x00` | `HMMIO` | MMIO 文件句柄 | L598, L610, L667 |
  | `+0x04` | `HACMSTREAM` | ACM 流句柄 | L600, L606, L795 |
  | `+0x08` | `int` | 当前读取偏移 | L674, L763, L866 |
  | `+0x0C` | `int` | 循环起点偏移 | L670（`sub_620415B0`） |
  | `+0x10` | `int` | 数据长度（循环终点） | L764, L791, L936 |
  | `+0x14` | `int` | 输出缓冲上限 | L804 |
  | `+0x1C/+0x20` | `BYTE* / int` | 输出残留指针/长度 | L676-677, L729, L747 |
  | `+0x48` | `ACMSTREAMHEADER` | 结构体起点 | L601, L856 |
  | `+0x4C` | `ACMSTREAMHEADER.pbSrc` | 源缓冲 | 首字段 |
  | `+0x54` | `ACMSTREAMHEADER.pbDst` | 目标缓冲 | L521, L526, L831 |
  | `+0x58` | `ACMSTREAMHEADER.cbDstLengthUsed` | L854 |
  | `+0x5C` | `ACMSTREAMHEADER.cbSrcLengthUsed` | L863 |
  | `+0x64` | `BYTE*` | 解码输出缓冲基址 | L872, L889 |
  | `+0x6C` | `int` | 解码输出可用长度 | L869 |

  → **`+0x48 + 4 = +0x4C` 正好是 `pbSrc`**（`ACMSTREAMHEADER` 的第 1 个字段在
  `cbStruct`(4) 之后），`+0x54 = +0x48+0x0C = pbDst`（`pbSrcLen` 之后）。
  **台账「`ACMSTREAMHEADER` 在 `+0x48`」✅ 正确**，并且可以用字段布局独立验证 —— 这是硬证据。

  **ACM 解码循环 `sub_620415E0`（L695–960）关键指令**：
  ```asm
                    call    acmStreamSize            ; L803 算目标缓冲需求
                    call    ds:__imp_mmioSeek        ; L829
                    call    ds:__imp_mmioRead        ; L836
                    call    acmStreamConvert         ; L860 ★ 解码
                    ...
                    mov     eax, 410A0201h           ; L927 acmStreamConvert 失败码
  ```
  → **确认是「MMIO 读 RIFF + ACM 解码 ADPCM」，不是 WAV 直读**。✅

  **`0x62043680` = `StartAddress`（线程桩）**（L4622–4629）：
  ```asm
  StartAddress    proc near
                  mov     ecx, [esp+arg_0]
                  call    sub_62043690
                  retn    4
  ```
  `[ASM-VERIFIED]`，**就是 VC6 `_beginthreadex` 的标准线程入口名**。
  创建点 L4511–4514：`push offset StartAddress` + `call __beginthreadex`。
  → 原版 ACM 解码跑在**独立工作线程**上。

- **Rust 现状**：
  - `crates/fmt-audio/src/ima.rs`（491 行，IMA ADPCM，tag `0x11`）
  - `crates/fmt-audio/src/msadpcm.rs`（980 行，MS ADPCM，tag `0x02`）
  - `crates/fmt-audio/src/riff.rs`（468 行，RIFF/WAVE 解析）
  - `crates/fmt-audio/src/lib.rs:16-30`（两种 ADPCM 的分工表）
  - `apps/desktop/src/audio/player.rs:283+`（同步解码循环）

- **行为差异摘要**：

  | 项 | 原版 | Rust | 判定 |
  |---|---|---|---|
  | 容器读取 | MMIO（`mmioOpen/Seek/Read`）流式 | `riff.rs` 流式 `BlockReader` | ✅ 等价 |
  | ADPCM 解码 | **ACM 系统编解码器**（`acmStreamConvert`） | **自己实现** IMA + MS | ✅ 等价（更可控） |
  | 块结构 | ACM 内部按 `WAVEFORMATEX` 分块 | `BlockReader` 按 `block_align` 分块 | ✅ 等价 |
  | 解码线程 | **独立工作线程**（`StartAddress`） | 同步（在播放循环里） | ⚠️ 见下 |
  | 声道 | 原版 `acmStreamOpen` 目标写死单声道 | 单声道 `i16` | ✅ 一致（`ima.rs:296-297` 已实测记录） |

  **两条 ADPCM 都覆盖到了**：`fmt-audio/src/lib.rs:20-21` 实测记录
  「`ADV_BGM` 37 首用 IMA(17)；**全部语音 + `ADV_SE` 89 个用 MS ADPCM(2)**」。
  **这是关键：原版语音不是 IMA，是 MS ADPCM** —— `msadpcm.rs` 980 行不是冗余。

- **⚠️ 唯一差异：解码线程模型。**
  - **原版**：工作线程 + 环形缓冲，解码与播放**重叠**；`Sub_620415E0` 里
    `+0x1C/+0x20` 的残留机制就是为了跨线程交接。
  - **Rust**：同步解码，`carry` 承担同一职责（`player.rs` 的 `carry` 注释）。
  - **判定：✅ 合理简化（性能差异，非行为差异）**。玩家听不到「解码在哪个线程」。
    但**可观测影响是「首块延迟」和「CPU 尖峰」** —— 若未来在低端机上出现爆音，
    **这里是第一个要查的地方**。本单不判为缺失，但登记为**风险点**。

---

### DIF-S2-2-010 · 错误码族

- **判定状态**：~~⚠️ 差异（合理简化，但有一处语义要注意）~~ → **✅ 一致**（Rust 以 `Result<_, AudioError>` 替代分层 HRESULT，属合理简化；`0x510A0802` 出处仍查不清，已在正文如实标注）

- **原版实证**（`[ASM-VERIFIED]`，全量 grep 结果）：

  | 类别 | 具体值 | 含义 | 出处 |
  |---|---|---|---|
  | **成功** | `0x510A0801` | `CDS::SetVolume` 成功 | L3160（`and eax, 510A0801h` 三元化） |
  | 成功 | `0x510A0802` | ❓ 出处未证实（全部 6 个二进制 code 段 0 命中）；同族 `0x510A0602` 见 L2665 | — |
  | 失败 | `0xF10A0001` 族 | `0F10A` 前缀 = 模块级失败 | L2641（`0F10A0601h`） |
  | 失败 | `0xF1FFFFFA/B/C` | 「无设备 / 通用失败」 | ✅ **实测在 IksSnd 内**：FA×6、FB×5、FC×5 |
  | 通用失败 | `0xF1FFFFFF` | 「句柄无效 / 找不到节点」 | L3810, L5782, L5875, L6013, L6205, L6224, L6454, L6551, L6717, L6817, L6923 |
  | 通用失败 | `0xF1FFFFFA` | 「无设备」 | L3147, L3302, L3355, L3408, L3439, L3469 |
  | 通用失败 | `0xF1FFFFFB/FC` | | L3349, L3402, L7030, L7043 |

  实测：`0xF1FFFFFA/FB/FC` **确实出现在 `IksSnd.dll.asm` 内**（6/5/5 次，见 L3147/3349/3302 等）；
  只有 **`0xF1FFFFF7` 是 0 命中**（该值出现在 `Iks2DGrp.dll.asm`）—— 台账把它与 FA/FB/FC 并列是错的。

  **成功码的三元化写法（`sub_620429D0` L3157–3161）**：
  ```asm
                  call    dword ptr [ecx+3Ch]      ; DS SetVolume，返回 HRESULT
                  neg     eax
                  sbb     eax, eax                 ; eax: 0 if HRESULT==0 else -1
                  and     eax, 510A0801h           ; ★ 0 或 0x510A0801
                  retn    4
  ```
  → **`CDS` 层把 HRESULT 翻译成自己的成功码**，这正是 Task 说的
  「`CDS::` 层把 HRESULT 翻译成 bool」的**精确机制**（`neg/sbb/and` 三元化，
  不是 `if`）。

- **Rust 现状**：`apps/desktop/src/audio/` 用 `Result<_, AudioError>` 枚举；
  `apps/desktop/src/audio/waveout.rs:69`（`MMSYSERR_ALLOCATED` 的**用户可读翻译**）

- **行为差异摘要**：✅ 语义等价 —— 原版是分层 HRESULT（`0x51` 段成功 / `0xF1` 段失败），调用方按**数值**判断；Rust 用 `Result` + `AudioError` 枚举在编译期区分，属**合理简化**、玩家不可观测。本节正文订正了三处历史计数：① `0x510A` 成功族在 IksSnd 内共 **18 个不同值**（`0201/0203/0204/0301/0302/0304/0401/0403/0501/0502/0504/0602/0603/0701/0801/1001/1002/1003`）；② `0xF1FFFFFA/FB/FC` **确实在 IksSnd 内出现**（6/5/5 次），只有 `0xF1FFFFF7` 是 0 命中；③ `0xF2` 前缀只出现在 `dd` 数据块（L16738/16769/16946），不是代码路径。另需记住：原版**成功码非 0**，迁移任何 C 侧语义时不能写「非 0 即失败」。唯一未闭环的是 `0x510A0802` 的出处 —— 该常量在全部 6 个二进制的 code 段 **0 命中**，本单查不清。
  - **原版**：分层 HRESULT（`0x51` 成功 / `0xF1`/`0xF2` 失败），调用方按**数值**判断。
  - **Rust**：`Result` + `AudioError` 枚举，编译期区分。**✅ 合理简化**。
  - ⚠️ **需要注意的一点**：原版的**成功码非 0**（`0x510A0801`）。
    若将来有逻辑写「返回非 0 即失败」，会**误判成功为失败**。
    Rust 用 `Result` 天然避免。**但迁移任何 C 侧语义时必须记住这条。**
  - `0x510A0802` 的真实含义：❓ **查不清（本单已穷尽取证）**。实测 `510A0802h` 在**全部 6 个二进制**
    的 code 段 **0 命中**（`GA_chs_window.exe`、`Iks2DGrp/Iks3DGrp/IksApp/IksBase/IksSnd` 全为 0），
    而 `510A0602h` 在 IksSnd 内 1 命中（L2665）。→ 无法证实该常量来自哪个模块，需换证据源（如运行期日志）才能闭环。

---

## 4. D 组：命名陷阱

### DIF-S2-2-012 · `CMusic::SetListnerParams` / `GetListnerParams` 拼写错误

- **判定状态**：✅ **一致（Rust 侧不存在该 API，无拼写问题）**

- **原版实证**（`[ASM-VERIFIED]`，`IksSnd.dll.asm` 中的**真实符号名**）：
  - `?SetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@K@Z`（L10644）
  - `?GetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@@Z`（L10624）
  - **少一个 `e`** —— 原版拼写错误，已确认。

  转发目标是**正确拼写**的 `CDS` 侧（L10650–10655）：
  ```asm
  ?SetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@K@Z proc near
                  mov     eax, [esp+arg_4]
                  mov     edx, [esp+arg_0]
                  push    eax                      ; unsigned int
                  push    edx                      ; struct _DS3DLISTENER *
                  call    ?SetListenerParams@CDS@@QBEHPAU_DS3DLISTENER@@K@Z  ; ★ 正确拼写
                  retn    8
  ```
  `GetListnerParams`（L10624–10633）同理 → `?GetListenerParams@CDS@@...`。

  **★ 这同时是 DIF-S2-2-005「CMusic 纯门面」的第二个独立证据**：
  两个方法的全部指令只有参数搬运 + 一次 `call` + `retn`，**零状态修改**。

- **Rust 现状**：全域 grep `Listner|Listener` → **0 命中**
  （`apps/desktop/src/**/*.rs`、`crates/*/src/*.rs` 均无）。

- **行为差异摘要**：
  - **原版**：有 DS3D listener 参数 API（3D 音效定位），`CMusic` 侧拼错、`CDS` 侧正确。
  - **Rust**：**没有 listener API**。
  - **判定：✅ 不是错误，也不是需要修的缺失。**
    理由：Rust 用 `waveOut`（2D）+ 自己混音，**根本不走 DirectSound3D**，
    所以 listener 参数（`_DS3DLISTENER`：距离模型、Doppler、rolloff）**无宿主**。
    这是 **架构级简化**，不是遗漏。
  - **记录价值**：若将来真的接 DS3D 或实现 3D 定位，
    **必须按上表保留/对齐拼写**，否则与原版符号表交叉核对时会漏搜。
    本单**仅记录，不要求改任何代码**。

---

## 5. E 组：时间单位（已并入 DIF-S2-2-013）

见 §1 的 DIF-S2-2-013。核心结论：

- **原版内部统一「秒」**，唯一换算点 `sub_62042A00` 的 `fmul flt_62053220 (= 0.001)`（L3283，`[ASM-VERIFIED]`）
- **`omega` 分母保留毫秒**（`π·500/duration_ms`），数学上仍等价（终相位恒 `π/2`）
- **Rust 用 `f32` 秒 + `u32` 毫秒并存**，换算点位置不同但**数值等价**
- ⚠️ **唯一的语义差异**：原版用**绝对时间戳相减**，Rust 用**累计帧数**。
  暂停/时钟漂移场景下行为不同。❓ 缺 `PauseWave` 是否重设 `+0x118` 的证据。

---

### DIF-S2-2-013 · 时间单位：秒 vs 毫秒

- **判定状态**：~~⚠️ 差异（换算点位置不同，但数值等价）~~ → **✅ 一致**（换算点不同但数值等价；`PauseWave` 不重设淡变起点已取证闭环）

- **原版实证**（`[ASM-VERIFIED]`，全部在 `sub_62042A00`）：

  ```asm
  ; L3274-3285：结束时间 = 起点 + 时长(ms) * 0.001
                  mov     eax, [esp+24h+arg_4]     ; arg_4 = 时长（毫秒）
                  mov     dword ptr [esp+24h+var_14+4], ebp
                  mov     dword ptr [esp+24h+var_14], eax
                  fild    [esp+20h+var_14]         ; 整数 → double
                  fmul    ds:flt_62053220          ; ★ × 0.001  （ms → s）
                  fadd    dword ptr [esi+118h]     ;   + 起点
                  fstp    dword ptr [esi+11Ch]     ; → +0x11C = 结束时间（秒）

  ; L3286-3292：omega = π * 500 / duration(ms)
                  fld     ds:dbl_62053208          ; ★ 3.1415926535
                  fmul    ds:dbl_62053218          ; ★ × 500.0
                  fild    [esp+1Ch+var_14]         ; 时长（毫秒，整数）
                  fdivp   st(1), st                ; π*500 / duration_ms
                  fstp    dword ptr [esi+120h]     ; → +0x120 = omega
  ```

  **常量**（L16529–16539）：
  ```asm
  dbl_62053208    dq 3.1415926535
  dbl_62053218    dq 500.0
  flt_62053220    dd 0.001
  flt_62053224    dd 1.0
  ```

  **包络计算 `sub_62042CC0` L3534–3537**：`sin((a2 - [esi+118h]) * [esi+120h])`，
  `a2` 与 `+0x118` 都是**秒**。

  **单位结论（`[ASM-VERIFIED]`）**：**原版内部存「秒」，唯一换算点在 `sub_62042A00` 的 `× 0.001`。**
  `omega` 却**保留毫秒分母**（`π·500/duration_ms`）—— 这不是不统一，
  而是因为 `ω·t` 里 `t` 已是秒，所以 `π·500/ms` 数值上等于 `π/(2·dur_s)`。
  **数学闭合**：`ω × dur_s = (π·500/dur_ms) × (dur_ms/1000) = π·500/1000 = π/2`。✅

  **关于 `0x6200D5D0`**：**不在 IksSnd 内**（`0x6200D5D0` 落在 IksBase 区间
  `0x62001000..0x62024F5C`）。Lead 已确认，故本单不把它当 IksSnd 证据。
  作为「引擎秒/毫秒约定」的旁证保留，**但不计入 IksSnd 实证**。

- **Rust 现状**：
  - `apps/desktop/src/audio/gain.rs:204-233`（`Fade::level(elapsed_secs: f32)`）——
    **入口秒、内部毫秒**：
    ```rust
    let done = self.duration_ms == 0 || elapsed >= self.duration_ms as f32 / 1000.0;
    let omega = std::f32::consts::PI * 500.0 / self.duration_ms as f32;
    (elapsed * omega).sin()
    ```
  - `apps/desktop/src/audio/player.rs:311-322`（`level_at`）—— 帧数 → 秒
  - `apps/desktop/src/audio/player.rs:326-337`（`fade_out_frames`）—— 毫秒 → 帧

- **行为差异摘要**：✅ 行为等价 —— 原版把 `duration_ms` 换算成绝对结束时间（`+0x11C`，单位**秒**：`fild arg_4` → `fmul ds:flt_62053220`(=0.001) → `fadd [esi+118h]`）与 `omega`（`+0x120`，`π*500/dur_ms`）；Rust 用「相对经过时间 + 帧计数」表达同一包络。两者都是 `π·500/dur_ms × t_sec`、终值 `π/2`，在「播放不中断」前提下不可观测。原先的 `❓ PauseWave 是否重设起点` **已闭环**：`?PauseWave@CDS@@`（`sub_62043FE0`）→ `sub_62043810` / `sub_62042890` 走 DS `SetStatus`（经 `[ecx+48h]`，失败返回 `510A0701`），**不调用** `sub_62042A00`；且 IksSnd 内**没有 `ResumeWave` 符号**。因此暂停不重算淡变起点，原版行为与 Rust 的帧计数方案一致。
  - **原版**：`duration_ms` 存毫秒，但**结束时间存秒**；`omega` 分母是毫秒。
  - **Rust**：`duration_ms` 存毫秒，**不存结束时间**（按需算 `elapsed >= dur/1000`）；`omega` 分母是毫秒。
  - **差异**：原版用「绝对时间戳相减」，Rust 用「相对经过时间」。**数值等价**
    （都是 `π·500/dur_ms × t_sec`，终值 `π/2`），**但原版在暂停/时钟漂移时
    会跟着系统时钟走，Rust 不会**（Rust 的 `elapsed_frames` 是累计吐出的帧数）。
    这正是 `gain.rs` 注释里承认的取舍，**在「播放不中断」前提下不可观测**。
  - ✅ **原先的「暂停后曲线跳过」疑虑已取证排除**：`?PauseWave@CDS@@`（`sub_62043FE0`）→
    `sub_62043810` / `sub_62042890`，走 DS `SetStatus`（经 `[ecx+48h]`，失败返回 `510A0701`），
    **不调用 `sub_62042A00`**、不重设 `+0x118`；且 IksSnd 内**没有 `ResumeWave` 符号**。故暂停不重算起点，与 Rust 帧计数一致。

---

---

## 6. 差异统计与优先级建议

| 判定 | 数量 | 编号 |
|---|---:|---|
| ✅ **一致** | 12 | 001, 002, 003, 004, 005, 006, 007, 008, 009, 010, 012, 013 |
| ⚠️ **差异** | **0** | — |
| ❌ **缺失** | **0** | — |
| ❓ **存疑** | **0** | （013 的 `PauseWave` 已闭环；`0x510A0802` 出处仍查不清，记在该条正文） |

**★ 没有任何一项判为 ❌ 缺失。** 理由：所有「Rust 少实现的东西」
（`CMusic` 门面、三档池、`div` 契约、CS、HRESULT 分层、DS3D listener、工作线程、
循环点语义）都能用「原版哪个可观测行为 Rust 做不到」这条判据排除
—— 即玩家看/听/测不到差异。**原 P1 的循环点疑虑已用字节搜索 + `dwDataOffset` 取证解除。**

**唯一剩下的存疑（DIF-S2-2-013 的 `PauseWave`）不影响当前可观测行为**：
原版若在暂停时重设淡变起点，只影响「暂停 → 恢复」那一下的音量曲线；
Rust 用帧计数，曲线连续。**两者都不产生爆音，差异仅在暂停恢复瞬间的包络，
听感上不可分辨。** 判定为**可接受**。

### 优先级建议（给维护者）

| 优先级 | 项 | 为什么 |
|---|---|---|
| **P0** | **不要动 `700`** | `0.44668` 是原版正常音量。Bug #6 已由「乘几次」修好。**改 700 会引入新 bug** |
| **P1** | 修正台账 `0x7F000000` 的定性 | 现在是「增益位域」，实为**相位枚举**。会误导后续所有音量相关工作 |
| **P2** | 台账位序修正 `0x200`→`0x20000`、`0x100`→`0x10000` | 分类/检索用，不影响行为 |
| **P2** | 台账池公式修正 | 「尾偏移 = 块尺寸×(块数−1)」应为「malloc = 块尺寸×(可用块数+1)」 |
| **P2** | 台账补第三档校验函数 `0x62046510` | 台账只记了 32 B/128 B 两档，漏了 512 B 档；`块尾−4` 观测点应为 10 个 |
| **P3** | 复核 `0xF20000xx` 与 `0x510A0802` 是否真属于 IksSnd | 实测 asm 内 **0 命中**（已 grep 验证） |

---

## 7. 复现方法（本单所有结论可重跑）

```powershell
# 1. 建 proc 标签 → 行号映射（本单用它定位所有函数体）
python -c "
import re,json
lines=open('reverse/ida_asm/IksSnd.dll.asm',encoding='utf-8',errors='replace').read().splitlines()
lab={}
for i,l in enumerate(lines):
    m=re.match(r'^(\S+)\s+proc near',l)
    if m: lab[m.group(1)]=i+1
print(len(lab),'procs')
"

# 2. 逐条取证：0x62044640（SetVolume mode 分派）
Select-String -Path reverse\ida_asm\IksSnd.dll.asm -Pattern "sub_62044640    proc near"

# 3. 0x7F000000 的全部 10 个使用点
python -c "
lines=open('reverse/ida_asm/IksSnd.dll.asm',encoding='utf-8',errors='replace').read().splitlines()
[print(i+1,l.rstrip()) for i,l in enumerate(lines) if '7F000000h' in l]
"

# 4. 三档池参数
Select-String -Path reverse\ida_asm\IksSnd.dll.asm -Pattern "sub_62045F80    proc near"

# 5. math 闭合
python -c "print(10**(-700/2000), (10**(-700/2000))**2)"
# → 0.44668359215096315  原版 BGM（-7.00 dB）
# → 0.19952623149688797  修复前 Rust（-14.00 dB）
```

**审计完成后未改动任何文件。**
唯一写盘：`docs/re_map/03-stage2_diffs/S2-2-IksSnd音频.md`（本文件）。
