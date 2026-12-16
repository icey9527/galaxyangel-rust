//! 执行器交给上层（渲染 / 音频 / UI）的**动作**。
//!
//! 一个 [`Action`] = 「脚本要求引擎做一件可观测的事」。
//! 只有这些动作会让 [`crate::Vm::step`] 返回；赋值、标签、条件求值、
//! `\Speaker` 这类纯状态更新**不会**单独变成一条动作。

use std::fmt;

/// 脚本要求引擎执行的一次动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// 一段对白块（`@N(` … `@@)`，一次返回整块的**所有行**）。
    Dialogue {
        /// 说话人编号，来自最近一次 `\Speaker(n)`。
        ///
        /// `None` = 进入本场景后还没遇到过 `\Speaker`。
        /// 实测 `\Speaker(0)` 出现 8 次，这里**如实保留 `Some(0)`** ——
        /// 0 的含义未验证（推测是「无说话人」），不做静默改写。
        speaker: Option<u32>,
        /// 正文各行，逐字节保留（Latin-1 映射的 GBK 原文），含空行与行首缩进。
        lines: Vec<String>,
        /// 块头类型码原文，即 `@` 与 `(` 之间的部分：`"0"` / `"1"` / `"ss"` / …
        ///
        /// # 为什么必须透传（`docs/73`）
        ///
        /// `scn-parser` 已经把它解析进 [`scn_parser::ast::DialogueBlock::id`]，
        /// 但**原先在 `Action` 这一层被丢弃**，导致渲染层无法区分块类型。
        /// 实测全库 `@` 只有三种形态：
        ///
        /// | 形态 | 次数 | 含义 |
        /// |---|---:|---|
        /// | `@1(` | 17717 | 普通台词 |
        /// | `@(ss` | 253 | 选项块（与 `\SelStart` 次数一一对应，走 `ChoiceBlock`） |
        /// | `@0(` | 29 | 旁白/叙述：无 `\Speaker` 前缀、多行、含大量空行 |
        ///
        /// # ⚠ 目前**只透传，不解释**
        ///
        /// `@0` 是否渲染到**独立的旁白窗口**仍**未确认**（`docs/72` 在查）。
        /// 在拿到证据前，渲染层**一律按普通台词排版** ——
        /// 即本字段存在不等于本字段已经被正确处理。
        ///
        /// 这样做的价值：将来改渲染时不必再动解析层与 VM 层，
        /// 且「29 次 `@0` 被当 `@1` 画」这个事实**在代码里是可见的**，
        /// 而不是隐没在一个丢字段的动作里。
        kind: String,
    },

    /// 换小头像：`\Face(a,b,c,d)`。
    ///
    /// `docs/10` §6.1：**只有第 1 个参数是 MINIFACE 编号**（`%03d`），
    /// b/c/d 语义未知。这里只交 `a`，不猜 b/c/d。
    ShowFace {
        /// MINIFACE 区编号（`\Face` 的第 1 个实参）。
        id: u32,
        /// 立绘三槽的 FACE 号（`\Face` 的 arg2/arg3/arg4，`0` = 空槽）。
        ///
        /// ⚠ **与 `id` 分属两个段**：`id` 查 `MINIFACE`，这三槽查 `FACE`。
        /// 实测 18287 次调用：arg1 命中 MINIFACE 17792/17792、
        /// arg2/3/4 命中 FACE 13499/13499，**跨段错配 0 个**（见 `docs/33` §3.3）。
        ///
        /// 槽位顺序就是参数顺序（`sub_427660` case 17 以 `&args[1]` 为基址，
        /// 即 `a2 + 4*slot`）：`slots[0] → x-160`、`slots[1] → x+0`、`slots[2] → x+160`。
        ///
        /// 这里只做「实参原样转写」，**不含任何渲染决定** —— 画在哪由 `modes/adv` 定。
        slots: [u32; 3],
    },

    /// 播放 BGM：`\Bgm(a,b,c,d,e)`。
    ///
    /// # 🔴 2026-12 结构更正：`\Bgm` 有 **5 个参数**，我们曾经丢掉两个
    ///
    /// 旧实现只取了「第 2 个实参当编号」+ 两个淡入淡出，**丢掉了 arg0 和 arg2**。
    /// `docs/64-VM指令逐条核实.md` §2.14 用机器码补全后改为 4 个字段。
    PlayBgm {
        /// **arg0：开关**。`0` = 查询/停播分支，非 `0` = 正常播放。
        ///
        /// # 机器码证据（`docs/64` §2.14）
        ///
        /// ```text
        /// 0041F8BD  39 AB 3C 2E 00 00   cmp  [ebx + 0x2E3C], ebp   ; arg0 == 0 ?
        /// 0041F8C3  75 57                jne  0x41F91C            ; ≠0 → 继续播
        /// 0041F8C5  8B 4B 04             mov  ecx, [ebx + 4]
        /// 0041F8C8  E8 53 3C FE FF       call 0x403520             ; ==0 → 查 BGM 是否在播
        /// ```
        ///
        /// `[ebx+0x2E3C]` 就是 arg0：传递链 `VM+0x2E3C+4i` → `状态槽+0xB8+4i`
        /// → `AdvScene+0x214+4i`，`i = 0` 即 arg0。
        ///
        /// `0x403520` 内部调 `CDS::IsPlaying`，即「当前 BGM 在播吗」的查询。
        ///
        /// **实测取值**：`0` ×261、`1` ×110。把 `\Bgm(0,...)` 当正常播放是
        /// 已确证的行为差异（`docs/64` §3 B1）。
        enabled: bool,

        /// **arg1：BGM 编号**。对应 `BGM_Axx.wav` 的编号（`docs/04` §7.3）。
        ///
        /// ⚠ 引擎以 **16 位** 写入（`66 8B 8B 40 2E 00 00` = `mov cx, word [ebx+0x2E40]`），
        /// 见 `docs/64` §2.14。这里仍用 `u32` 承载，因为脚本里是十进制文本。
        id: u32,

        /// **arg2：音量系数**，传给 `sub_41FB00(this, arg2, 3)`（通道号 3）。
        ///
        /// 旧实现**完全丢弃**了这个参数（`docs/64` §3 B1）。
        /// 实测取值全是 `3`。
        volume: i32,

        /// 第 4 个实参（arg3）：淡入时长，单位 **0.1 秒**（脚本里是浮点秒，这里避开浮点）。
        ///
        /// # 依据（`docs/60` §三 H5，机器码证实）
        ///
        /// `docs/48efg` §5.1 和 `docs/49` 曾写「`\Bgm` 只读前 3 参，后 2 参引擎
        /// 根本不看」—— **那是错的**。机器码：
        ///
        /// ```text
        /// 0041F74E  call 0x41F410        ; 3 个整数（编号等）
        /// 0041F7F9  call 0x41F350        ; ← 第 4 参
        /// 0041F84C  call 0x41F350        ; ← 第 5 参
        /// ```
        ///
        /// 而 `0x41F350` 内部 `0041F35F call 0x495948`，`0x495948` 是 **atof**
        /// 的浮点解析例程。⇒ 引擎**真的读了**这两个参数，且按**浮点秒**解析。
        ///
        /// 实测取值 `2.0` / `3.0` / `1.5`。
        ///
        /// `None` = 脚本没给该参数（多数调用是短形式）。
        fade_in_x10: Option<i64>,

        /// 第 5 个实参（arg4）：淡出时长，单位 **0.1 秒**。依据同 [`Self::PlayBgm::fade_in_x10`]。
        fade_out_x10: Option<i64>,
    },

    /// 播放语音：`\Voice(name,n)`。
    ///
    /// ⚠ **这里偏离了任务书草稿里的 `PlayVoice { id: u32 }`**：真实数据的
    /// 第 1 个实参是**文件名基名**（`GAE01002`、`GA198010_BL`、
    /// `GAE01001`，实测 10224 种不同取值），装不进 `u32`。
    /// `docs/04` §7.3 已打通链路：`\Voice(GAE01002,3)` → `GAE01002.wav` → hash。
    PlayVoice {
        /// 语音文件名基名（不含扩展名），原文保留。
        name: String,
        /// 第 2 个实参（实测 10280 次里绝大多数是 `3`，含义未验证）。
        arg2: Option<i64>,
    },

    /// 播放音效：`\Se(slot, gate, looping, id)`。
    ///
    /// 语义已由伪 C 钉死（`sub_41FD10` @ `0x41FD10`、`docs/50`、`docs/122`）：
    /// - `arg1` = **槽号 1..7**，越界**整体跳过**（不是钳位）
    /// - `arg2` (`gate` / `this[11840]`) = 音量档位；`0` 时仅清槽不播；非 0 才播
    ///   （原版 `if (*(DWORD*)(this + 11840))` 闸门，随后 `sub_41FB00(level, 1)` 定音量）
    /// - `arg3` (`looping` / `this[11844]`) = `1` 才 `PlayWave(..., 1, 0)` 循环，否则单次
    /// - `arg4` = 音效号，引擎里是 **16 位 WORD**
    ///
    /// 同一个槽内是「先停旧的、再放新的」—— 7 个槽就是 7 路并发声道，
    /// 每个槽独占一路，这是原版的并发模型。
    PlaySe {
        /// 槽号 1..7。`0` 或 `>7` 表示原版会整体跳过。
        slot: u8,
        /// 音效号（取第 4 个实参）。
        id: u32,
        /// 门控/音量档位（第 2 个实参 `args[1]`，缺省 `1`；`0` 表示仅清槽不播）。
        gate: i32,
        /// 是否循环（第 3 个实参 `args[2]` 非 0）。
        looping: bool,
    },

    /// 音效状态切换：`\SeStateChg(slot)`。
    ///
    /// ⚠ **它不播放、也不停止任何声音**，只是把第 `slot` 路的
    /// 「正在播」标志清零（伪 C：`if (n && n <= 7) this[3*n + 203] = 0;`，
    /// `sub_4209D0` @ `0x4209D0`）。
    ///
    /// 那个标志正是 `\Se` 播放成功后写的 `1`。原版**不调用** `CDS::StopWave`，
    /// 所以实现侧也只能标记空闲、**不能真去停** —— 真停比原版激进。
    /// 详见 `docs/50` §二。
    SeStateChg {
        /// 槽号 1..7。越界忽略。
        slot: u8,
    },

    /// 等待：`\Wait(t)`，单位毫秒。
    ///
    /// `docs/10` §3.6 已确认 `\Wait` 用 `GetTickCount` 记账、按 Ctrl 可跳过，
    /// 参数按 `atof` 当**秒**解析（`docs/08` §1.3）。
    Wait {
        /// 毫秒数（`t * 1000`，四舍五入）。
        ms: u32,
    },

    /// 选项框：`@(ss` … `@)ss` 块。
    ///
    /// 上层把选择结果通过 [`crate::Vm::choose`] 回填，VM 据此写 `flg0000+k`
    /// （`docs/08` §6.4：选项序号 ↔ `flg0000+k` 一一对应）。
    Choice {
        /// 选项文本，按脚本里的顺序；已去掉行首尾空白。
        ///
        /// ⚠ 原文里的引号**保留**（实测选项行普遍写成 `"对天使队伸出援手！"`，
        /// 引擎的选项收集 `sub_4202C0` 是整行拷贝，没有去引号的证据）。
        options: Vec<String>,
    },

    /// 脚本级跨文件跳转：`>` / `<` 的 `->` 目标不在已装载的场景里。
    ///
    /// 触发者：`XXXX->IDSyyyy` 里 `IDSyyyy` 与 `XXXX` 都不是已装载的场景
    /// （见 [`crate::Vm`] 模块文档的解析顺序 4）。上层应当装载 `XXXX.scn`
    /// 并用 [`crate::Vm::add_script`] 追加，然后 `start("IDSyyyy")`。
    ///
    /// ⚠ 这**不是** `\SceneChg` 指令 —— `\SceneChg(3,5,0,0,0,0,0)` 的实参是纯数字，
    /// 是演出指令（handler `sub_41F460` 返回状态码 1），归入 [`Action::Other`]。
    SceneChange {
        /// 需要装载的脚本名主干（`XXXX->` 里的 `XXXX`，引擎拼成 `XXXX.scn`）。
        /// 无前缀时为 `None`。
        file: Option<String>,
        /// 目标键（通常是场景 ID，形如 `IDS1001`）。
        target: String,
    },

    /// 换背景：`\SceneChg(过渡种类, BG号, BG X, BG Y, 立绘槽0, 立绘槽1, 立绘槽2)`。
    ///
    /// ⚠ **与 [`Action::SceneChange`] 不是一回事**：那个是 `->IDSyyyy` 的跨文件
    /// 跳转；这个纯数字实参的 `\SceneChg` 是**演出指令**（handler `sub_41F460`，
    /// 返回状态码 1，见 `docs/48abc` §1.1）。
    ///
    /// # 为什么字段全是 `i32` 而不是「过渡枚举 + `u32` 背景号」
    ///
    /// 过渡种类实测只有 `1`（415 次）与 `3`（891 次），但代码里 `2`（白场）
    /// 走的分支是通的、只是**语料里 0 个样本**，`>=4` 更是没测过
    /// （`sub_424010` 的 `if (v2 && v2 <= 2)`）。提前收成枚举就等于把
    /// 「没验证过的值」判死。同理 BG 号是 `Bg.tbl` 的键，负数没有意义，
    /// 但「脚本写了负数该怎么办」是**表现层**的降级决定，不该由 VM 替它做。
    SceneChg {
        /// 过渡种类（`sub_424010`/`sub_424070` 的 `adv+532`）：
        /// `1` = 黑场过渡，`2` = 白场过渡，`3` = 瞬切，其他 = 瞬切。
        transition: i32,
        /// `Bg.tbl:[BG]` 的键（`sub_424070` 的 `adv+536`）。
        bg: i32,
        /// 背景左上角 X（`adv+540`）。实测 1306/1306 全为 0（`docs/33` §2.3）。
        x: i32,
        /// 背景左上角 Y（`adv+544`）。同上。
        y: i32,
        /// 立绘三槽（`adv+548/552/556`）的 FACE 号，**0 = 空槽**。
        ///
        /// ⚠ **全 0 的含义是「清空三槽」，不是「沿用上一组」**。
        /// 依据是机器码而不是伪 C：`0x42436E` 的 `push ecx`（`ecx = adv+548`）
        /// 证明 `sub_4266F0` 的 `a2` 不是 NULL，而 `sub_4266F0` 在
        /// `0x42677E` **无条件**关掉旧对象、`0x4267A9` 在值为 0 时直接跳过重画
        /// （见 `apps/desktop/src/adv_driver.rs` 的 `parse_scene_chg_slots` 注释）。
        ///
        /// 实测 1283/1306 次是全 0 —— 所以这条语义几乎影响每一次换背景。
        slots: [i32; 3],
    },

    /// 全屏色块淡变：`\gFade(方向, 颜色, atof秒)`。
    ///
    /// # 它是**阻塞**的
    ///
    /// handler `sub_41F520` 在 `arg0 != 0` 时返回 `arg0` 本身（= 1）、
    /// 在 `arg0 == 0` 时返回 0；引擎拿到 5/6 之后跑 3/4 号子状态，
    /// 期间 VM 主循环 `sub_421D00` 的 `case '\\'` 因为
    /// `*(this+2820) != 1` 直接 `return 0`（**本帧不再取指**，见 `docs/48abc` §0.1）。
    /// 所以调用方**必须等动画跑完**才能继续，不能像 `\gCut` 那样立刻往下走。
    GFade {
        /// `arg0 != 0` = 淡入（引擎 `sub_429C40(1, dur, 0)`），`0` = 淡出。
        fade_in: bool,
        /// 颜色索引 `arg1`（`sub_429C40` 的颜色表：1 白 / 2 红 / 3 蓝 / 4 绿 /
        /// 5 品红 / 6 黄 / 7 青 / 其他 黑）。
        ///
        /// ⚠ **只在淡出时生效**：淡入路径 `sub_429C40(1, dur, 0)` 的第 4 参写死 0，
        /// 而颜色表只在 `a2 == 0` 时被查 —— 淡入用的是**上一次淡出**设的颜色
        /// （`docs/48abc` §1.1.2）。所以淡入时本字段只是「脚本写了什么」的记录。
        color: i32,
        /// 时长（毫秒）= `秒 × 1000`。
        ///
        /// 三个常数串起来正好还原：handler 存 `秒×10`、`sub_422080` 原样搬到
        /// `adv+532/536`、引擎淡出算 `20 × (5 × 槽)` = `100 × 槽`、
        /// 淡入算 `100 × 槽` ⇒ 两条路径都是 `秒 × 1000` ms。
        ///
        /// 原版还会经 `sub_427AA0` 钳制：关动画（`config[2]==0`）/ 按住 Ctrl /
        /// 时长 `<= 1` 时变成 **1 ms**（`docs/33` §5.1）。VM 层**不做**这个钳制
        /// —— 那是表现层读配置与按键的事。
        ms: u32,
    },

    /// 场景名条显隐档位：`\gCut(档位)`（**只有 1 个参数**）。
    ///
    /// # 它到底切什么（按伪 C 逐个读出来，不按直觉）
    ///
    /// `sub_429930`：`adv+61772 = arg0; sub_427480(this, 1)`。
    /// `sub_427480` 里唯一读 `adv+61772` 的地方是 `adv+61572/61576` **两个对象**：
    ///
    /// ```c
    /// v22 = *(this + 61772);            // \gCut 设的档位
    /// if ( !*(this + 61768) ) v22 = 0;  // 空格键的 UI 总开关关掉 ⇒ 视为 0
    /// ...
    /// if ( v22 == 1 ) v12 = a2; else v12 = 0;   // ← 只有 ==1 显示
    /// CGMan::Show(this+36, *v10, v12);
    /// ```
    ///
    /// 那两个对象就是 **`PLACE_WIN` 底框 + 名条文本对象**
    /// （`adv+61572` = `PLACE_WIN`，见 `docs/29` 的窗口偏移表；
    /// `adv+61576` 是 `sub_424070` 里 `CopyGObj(adv+61576)` 复制出来的名条）。
    /// 背景与三张立绘在 `sub_427480` 里是用**它自己的实参** `a2` 开关的，
    /// 跟 `adv+61772` 无关 —— 所以 `\gCut` **不是**「画面全黑」。
    ///
    /// ⇒ **`1` = 显示名条，其余（`0`/`2`/…）= 隐藏名条，且没有过渡**
    /// （`sub_427480` 只调 `Show`，不调 `SetEffect`）。
    ///
    /// # 它**不阻塞**
    ///
    /// `sub_429930` 返回 0 ⇒ `sub_421D00` 的 `case '\\'` 走 `goto LABEL_41`，
    /// 同一帧继续取指。与 [`Action::GFade`] 的阻塞语义相反，**不许合并实现**。
    GCut {
        /// `adv+61772` 的原始值。
        ///
        /// # 全库实测分布（355 次静态出现，244 个脚本）
        ///
        /// | 实参 | 次数 | 占比 |
        /// |---:|---:|---:|
        /// | `0` | 243 | 68.5% |
        /// | `1` | 109 | 30.7% |
        /// | `2` | **3** | 0.8% |
        ///
        /// # `0` 与 `2` 在全部已知读取点上等价，但用途不同
        ///
        /// `sub_427480` / `sub_42B0D0` / `sub_42B210` / `sub_42B010` /
        /// `sub_426E40` 都只判「非 0」或「== 1」，`seek "61772"` 全库 30 处命中里
        /// **没有任何 `== 2` 分支** —— 所以画面上 `0` 与 `2` 无法区分。
        ///
        /// 但那 3 次 `\gCut(2)` **全部**紧邻 `\SceneChg`
        /// （`0x390EAA9D` 的 `@703`/`@1852`/`@6958`，下一条分别是
        /// `\SceneChg(3,530,…)` / `\SceneChg(1,696,…)` / `\SceneChg(3,301,…)`），
        /// 而 `\gCut(0)` 的 243 次没有这种固定搭配。
        /// ⇒ `2` 是**脚本作者用来表达「换景前收名条」的写法**，
        /// 与 `0` 的「一般隐藏」语义相近但语境不同。
        ///
        /// 结论：**原值照留**。折叠成布尔会丢掉「作者想表达什么」，
        /// 而目前也没有任何代码证据支持给 `2` 一个独立行为。
        mode: i32,
    },

    /// 闪屏：`\gFlash(颜色, 次数, arg2)`（3 个 int）。
    ///
    /// `sub_429660`：建全屏矩形（priority `0xFFFF`）→ `SetEffect(1, 50ms)` 淡出 →
    /// 起 50 ms 定时器 → 回调 `sub_429880` 每 tick 累加，`(tick & 1) + 1` 选
    /// 淡出/淡入，`tick >> 1 < 次数` 才继续 ⇒ **一次闪 = 2 tick = 100 ms**
    /// （50 ms 淡出 + 50 ms 淡入），共 `次数 × 100 ms`。
    ///
    /// 与 [`Action::GFade`] 共用同一个全屏矩形对象（`adv+61780`）：
    /// 任一方开始都会 `CloseGObj` 掉旧的（`sub_429660` 开头、`sub_429C40` 里）。
    GFlash {
        /// 颜色索引 `arg0`（同 [`Action::GFade::color`] 的表）。
        color: i32,
        /// 闪几次（`adv+536`，回调里的 `v3`）。实测 1（64）/ 2（7）/ 3（1）。
        count: i32,
        /// `arg2`（`adv+540`）。**【未确认】原版没有任何消费点**：
        /// `sub_429660` 只读 `adv+532`（颜色）与 `adv+536`（次数），
        /// 全文不引用 `adv+540`；`sub_429880` 也不引用。
        /// 保留它只是「不丢信息」，调用方应当忽略。
        arg2: Option<i64>,
    },

    /// 开始画面震动：`\gShakeStart(振幅X, 振幅Y, 周期, atof秒)`。
    ///
    /// `sub_429450`：
    /// * `adv+61748 = max(arg0, 2)`、`adv+61752 = max(arg1, 2)` —— **振幅下限 2**
    /// * `adv+61764 = max(100 * arg2, 50)` ms —— **周期下限 50 ms**，再拿去起定时器
    /// * `srand(time(0))` 播种
    ///
    /// 每个周期回调 `sub_4294E0`：
    /// `dx = rand() % amp_x - amp_x / 2`、`dy = rand() % amp_y - amp_y / 2`，
    /// 然后 `CGMan::Move` 背景**和三个立绘槽**（UI 不动）。
    ///
    /// # 为什么钳制不在这里做
    ///
    /// 这里交的是**脚本写下的原值**，钳制规则（`max(_, 2)` / `max(100×, 50)`）
    /// 归表现层的 [`crate`] 消费者实现 —— VM 只做转写，和
    /// [`Action::ShowFace`] 不做渲染决定是同一条边界。
    GShakeStart {
        /// `arg0`（振幅 X，原值；引擎按 `max(x, 2)` 用）。
        amp_x: i32,
        /// `arg1`（振幅 Y，原值）。实测**恒等于** `amp_x`（32/16/8/12/1）。
        amp_y: i32,
        /// `arg2`：周期的 0.1 秒单位数（引擎按 `max(100 × 它, 50)` ms 用）。
        ///
        /// 实测 `0`×48 / `0.9`×12 / `1`×12 / `3`×1。`0.9` 走的是 int 解析器
        /// `sub_41DEF0`，小数部分被丢 ⇒ 实际是 `0` ⇒ 50 ms（20 Hz 抖动）。
        period: i32,
        /// `arg3`：handler 里 `int(atof(参数) × 10)` 的**结果**，即原版写进
        /// `adv+11848` 的那个整数（`sub_41F4D0`：`this[2962] = (__int64)(v3 * 10.0)`）。
        ///
        /// 存 ×10 之后的整数而不是 `f64`：一是与引擎存的**是同一个值**
        /// （不引入任何舍入差异），二是 `Action` 要能 `Eq`
        /// （[`crate::Vm`] 的测试与上层都用 `PartialEq` 比较动作）。
        ///
        /// **【未确认】无消费点**：`sub_429450`/`sub_4294E0`/`sub_4295D0` 全文
        /// 不读 `adv+11848`（`seek "11848"` 只命中 `sub_41FD10` 的 `\Se` 音效号，
        /// 是另一个语义在共用同一地址）。保留它供将来核对，调用方应当忽略。
        arg3_x10: Option<i64>,
    },

    /// 停止画面震动：`\gShakeOff()`（**0 个参数，连 handler 都没有**）。
    ///
    /// `sub_420A00` 里 `case 3: return 4;`（不解析、不校验），
    /// 引擎 `sub_427660 case 4 → sub_4295D0`：删定时器、清周期，
    /// 再把背景与三个立绘**复位到基准坐标**（`adv+61552/61556` 与各槽 base）。
    /// **幂等**：没有定时器时只做位置还原。
    GShakeOff,

    /// 脚本里的 **`\Exit(n)` 指令本身**，`n` 原样保留。
    ///
    /// # ⚠ 这个动作**不终止脚本**
    ///
    /// 原版 `sub_420460`（`\Exit` 的一级 handler）跑完就直接返回，
    /// `AdvScene::Update` 的 case 15（`0x42363F`）也只是写一个过渡请求结构，
    /// **没有任何 halt**；case 的出口 `0x4235D5` 是普通每帧收尾
    /// （`CGMan::UpdateObjects` + `ret 4`）。所以脚本会继续往下执行。
    ///
    /// 数据佐证：全库 107 处 `\exit(`，其中 **21 处**在同一个 `{ }` 块内
    /// 后面还有指令（`gadat001.pak#150` 的 `\exit(5)` 之后还有整段片尾）。
    /// 详见 `docs/78-exit参数语义.md` §4。
    ///
    /// # `n` 的语义（`docs/30-Exit参数.md` §0-§2）
    ///
    /// **`n` 不是 director 类型号。** `sub_420460` 只有一个参数槽位，且全文只在
    /// `0x4205F6`（`cmp eax, 4`）读过一次 `n`：
    ///
    /// - 无论 `n` 为何值，`sub_420460` 都无条件快照 VM 状态并置「本场景已 Exit」
    ///   闩锁 `this+946 = 1`（原版 `sub_421FE0` 见此闩锁后会抑制后续常规对白推进；
    ///   本移植暂保留继续推进后续指令的行为以待后续仲裁）。
    /// - **仅当 `n == 4`** 时，`sub_420460` 额外读取 `w004`（1..=5 → `flags_3c` 位 1..=5）
    ///   与 `w005`（非 0 → `flags_38` 位 1）记录结局旗标并落盘。
    /// - `n ∈ {1, 2, 5}` 在 `sub_420460` 内**没有任何分支**；差异全在脚本预先写入的
    ///   `w010` / `w101` / `w098` / `w102` 等全局变量：
    ///
    /// | `n` | 全库出现 | `sub_420460` 内部分支 | 脚本侧典型上下文 |
    /// |---|---|---|---|
    /// | 1 | 26 次 | 无（仅快照 + 闩锁） | `w004=2`、`\TimeSet`、`w010`（下一场景） |
    /// | 2 | 25 次 | 无（仅快照 + 闩锁） | `\gFade`、`<9998->IDS31xx`、`w101`（下一场景） |
    /// | 4 | 2 次 | **唯一分支**：写 `+0x3C` / `+0x38` 结局旗标 | `w004` / `w005`（结局达成位） |
    /// | 5 | 54 次 | 无（仅快照 + 闩锁） | `w102`、`w098`、`w004=w098`、`w101`（下一场景） |
    ///
    /// `n == 0` 表示**未给参数**。**不做归一化**：`n>5` 也如实保留。
    ///
    /// [`Action::Finished`] 才是「VM 已经跑完」的哨兵，两者不是一回事。
    Exit {
        /// `\Exit` 的第 1 个实参，原样保留。`0` = 未给参数。
        n: u8,
    },

    /// 立绘移动：`\bMove(a, b, c)`（`docs/64` §2.5：3 个 int，状态码 7）。
    BMove {
        /// 三个整数参数原文值。
        args: [i32; 3],
    },

    /// 字体颜色：`\FontColor(color)`（`docs/64` §2.12：1 个 int，状态码 0）。
    FontColor {
        /// 颜色编号。
        color: i32,
    },

    /// 字体大小：`\FontSize(size)`（`docs/64` §2.13：1 个 int，状态码 10）。
    FontSize {
        /// 字号参数。
        size: i32,
    },

    /// 存档点标签：`\SaveLabel(label)`（`docs/64` §2.18：1 个字符串，状态码 0）。
    SaveLabel {
        /// 标签文本。
        label: String,
    },

    /// 道具窗口：`\ItemWin(value)`（`docs/64` §2.23：1 个 int，状态码 16）。
    ItemWin {
        /// 开关/模式参数。
        value: i32,
    },

    /// 设置时间：`\TimeSet(time)`（`docs/64` §2.25：1 个字符串，状态码 0）。
    TimeSet {
        /// 时间字符串（如 `12:00`）。
        time: String,
    },

    /// 增加时间：`\TimeAdd(delta)`（`docs/64` §2.25：1 个字符串，状态码 0）。
    TimeAdd {
        /// 时间增量字符串。
        delta: String,
    },

    /// 参数窗口：`\ParamWin`（`docs/64` §2.27：0 参数，状态码 19）。
    ParamWin,

    /// 时间检查：`\TimeCheck(time[, var])`（`docs/64` §2.25：状态码 0）。
    TimeCheck {
        /// 目标时间字符串（如 `12:19`）。
        time: String,
        /// 可选输出变量名（如 `w004`）。
        var: Option<String>,
    },

    /// 章节号：`\Chapter(chapter)`（`docs/64` §2.29：1 个 int，状态码 25）。
    Chapter {
        /// 章节编号。
        chapter: i32,
    },

    /// 存档可用性开关：`\SaveEnable(value)`（`docs/64` §2.31：1 个 int，状态码 27）。
    SaveEnable {
        /// 开关值（非 0 允许存档，0 禁止）。
        value: i32,
    },

    /// **VM 已经跑完、没有更多可执行内容**的哨兵返回值。
    ///
    /// 这**不是**脚本里的指令，而是 [`crate::Vm::step`] 在下列情况下返回的：
    ///
    /// - 执行器状态已不是 `Running`（已经结束过，或正等上层装载新脚本）；
    /// - `}/` 或裸 `/` 在调用栈为空时，本条脚本**没有**下一个场景。
    ///
    /// # 为什么必须和 [`Action::Exit`] 分开
    ///
    /// 改动前两者共用一个 `Action::Exit`，导致「真的遇到了 `\Exit` 指令」
    /// 与「VM 没东西可跑了」无法区分 —— 前者有真实的 `n`，
    /// 后者根本没有 `n`。把两种语义塞进一个变体（例如 `Option<u8>`）会让
    /// 哨兵那一侧的 `n` 成为一个**编造的值**，正是 `docs/01` 事故 7
    /// 「判据语义混用」的翻版。
    Finished,

    /// 已确认存在、但本 crate 没有专用 [`Action`] 的指令（演出 / 音频状态类）。
    ///
    /// 出现在这里的指令**都是 `docs/07`/`docs/08` 表里的已知指令**，只是参数
    /// 语义未验证（`\SceneChg`、`\gFade`、`\gCut`、`\RatShow`、`\Movie`、
    /// `\TimeAdd`、`\SeStateChg` …）。保留它们是为了「不丢信息」：
    /// 上层可以选择忽略，也可以自己按参数解释。
    Other {
        /// 指令名，**规范化成大写**（便于匹配）。
        name: String,
        /// 每个实参的**原文**（保留前导零，如 `020`），按出现顺序。
        args: Vec<String>,
    },

    /// 认不出来的东西：`Stmt::Raw`（除裸 `/`）、或不在 37 条指令表里的 `\Name`。
    ///
    /// 按任务书要求：产生动作并记录，**绝不 panic、绝不静默跳过**。
    Unknown {
        /// 认不出来的名字/原文。
        /// - 未识别的指令：指令名原文（保留大小写）
        /// - `Stmt::Raw`：整行原文（例如 `\` + 两个 GBK 字节）
        name: String,
        /// 实参原文；`Stmt::Raw` 恒为空。
        args: Vec<String>,
    },
}

impl Action {
    /// 动作种类名（统计与日志用，稳定不随字段变化）。
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Dialogue { .. } => "Dialogue",
            Self::ShowFace { .. } => "ShowFace",
            Self::PlayBgm { .. } => "PlayBgm",
            Self::PlayVoice { .. } => "PlayVoice",
            Self::PlaySe { .. } => "PlaySe",
            Self::SeStateChg { .. } => "SeStateChg",
            Self::Wait { .. } => "Wait",
            Self::Choice { .. } => "Choice",
            Self::SceneChange { .. } => "SceneChange",
            Self::SceneChg { .. } => "SceneChg",
            Self::GFade { .. } => "GFade",
            Self::GCut { .. } => "GCut",
            Self::GFlash { .. } => "GFlash",
            Self::GShakeStart { .. } => "GShakeStart",
            Self::GShakeOff => "GShakeOff",
            Self::Exit { .. } => "Exit",
            Self::BMove { .. } => "BMove",
            Self::FontColor { .. } => "FontColor",
            Self::FontSize { .. } => "FontSize",
            Self::SaveLabel { .. } => "SaveLabel",
            Self::ItemWin { .. } => "ItemWin",
            Self::TimeSet { .. } => "TimeSet",
            Self::TimeAdd { .. } => "TimeAdd",
            Self::ParamWin => "ParamWin",
            Self::TimeCheck { .. } => "TimeCheck",
            Self::Chapter { .. } => "Chapter",
            Self::SaveEnable { .. } => "SaveEnable",
            Self::Finished => "Finished",
            Self::Other { .. } => "Other",
            Self::Unknown { .. } => "Unknown",
        }
    }

    /// 这条动作是不是**阻塞**的（原版会让 VM 停住本帧直到演出结束）。
    ///
    /// 只有 [`Action::GFade`] 是：它的 handler 返回非 0 状态码，
    /// `sub_421D00` 的 `case '\\'` 因此直接 `return 0`（`docs/48abc` §0.1）。
    /// [`Action::GCut`] 返回 0，同一帧继续往下跑 —— 两者**语义相反**，
    /// 把这个区别做成方法而不是让每个调用方各自凭记忆判断。
    pub const fn is_blocking(&self) -> bool {
        matches!(self, Self::GFade { .. })
    }

    /// 是不是 `\Exit(n)` 指令（**不是**「跑完了」，那是 [`Self::is_finished`]）。
    pub const fn is_exit(&self) -> bool {
        matches!(self, Self::Exit { .. })
    }

    /// 是不是「VM 已经跑完」的哨兵（[`Self::Finished`]）。
    ///
    /// 与 [`Self::is_exit`] 的区别见 [`Self::Finished`] 的文档：
    /// 前者是脚本里的真实指令，后者是执行器状态。
    pub const fn is_finished(&self) -> bool {
        matches!(self, Self::Finished)
    }

    /// `\Exit(n)` 的参数；不是该动作时返回 `None`。
    pub const fn exit_n(&self) -> Option<u8> {
        match self {
            Self::Exit { n } => Some(*n),
            _ => None,
        }
    }

    /// 是不是 `Unknown`（认不出来的东西）。
    pub const fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown { .. })
    }

    /// 对白的正文行数（非对白恒为 0）。
    pub fn dialogue_line_count(&self) -> usize {
        match self {
            Self::Dialogue { lines, .. } => lines.len(),
            _ => 0,
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dialogue {
                speaker,
                lines,
                kind,
            } => {
                write!(
                    f,
                    "Dialogue(@{kind}: speaker={speaker:?}, {} 行)",
                    lines.len()
                )
            }
            Self::ShowFace { id, slots } => {
                // 三槽全空时只报小头像，否则把立绘槽一起打出来 ——
                // 立绘没出现时，一眼能看出是「脚本没给」还是「我们没画」。
                if slots == &[0, 0, 0] {
                    write!(f, "ShowFace({id})")
                } else {
                    write!(f, "ShowFace({id};立绘 {},{},{})", slots[0], slots[1], slots[2])
                }
            }
            Self::PlayBgm {
                enabled,
                id,
                volume,
                fade_in_x10,
                fade_out_x10,
            } => write!(
                f,
                "PlayBgm({} id={id} vol={volume}, fade {fade_in_x10:?}->{fade_out_x10:?} @0.1s)",
                if *enabled { "播" } else { "查询/停" }
            ),
            Self::PlayVoice { name, arg2 } => write!(f, "PlayVoice({name},{arg2:?})"),
            Self::PlaySe {
                slot,
                id,
                gate,
                looping,
            } => write!(f, "PlaySe(槽{slot},{id},vol={gate},looping={looping})"),
            Self::SeStateChg { slot } => write!(f, "SeStateChg(槽{slot})"),
            Self::Wait { ms } => write!(f, "Wait({ms}ms)"),
            Self::Choice { options } => write!(f, "Choice({} 项)", options.len()),
            Self::SceneChange { file, target } => match file {
                Some(name) => write!(f, "SceneChange({name}->{target})"),
                None => write!(f, "SceneChange({target})"),
            },
            Self::SceneChg {
                transition,
                bg,
                x,
                y,
                slots,
            } => {
                write!(f, "SceneChg(过渡{transition},BG {bg}")?;
                if (*x, *y) != (0, 0) {
                    write!(f, ",位置({x},{y})")?;
                }
                if slots != &[0, 0, 0] {
                    write!(f, ",立绘{},{},{}", slots[0], slots[1], slots[2])?;
                }
                f.write_str(")")
            }
            Self::GFade {
                fade_in,
                color,
                ms,
            } => write!(
                f,
                "GFade({},{color},{ms}ms)",
                if *fade_in { "淡入" } else { "淡出" }
            ),
            Self::GCut { mode } => write!(f, "GCut({mode})"),
            Self::GFlash { color, count, .. } => write!(f, "GFlash(颜色{color},{count} 次)"),
            Self::GShakeStart {
                amp_x,
                amp_y,
                period,
                ..
            } => write!(f, "GShakeStart({amp_x},{amp_y},周期{period}×100ms)"),
            Self::GShakeOff => f.write_str("GShakeOff"),
            Self::Exit { n } => write!(f, "Exit({n})"),
            Self::BMove { args } => write!(f, "BMove({},{},{})", args[0], args[1], args[2]),
            Self::FontColor { color } => write!(f, "FontColor({color})"),
            Self::FontSize { size } => write!(f, "FontSize({size})"),
            Self::SaveLabel { label } => write!(f, "SaveLabel({label})"),
            Self::ItemWin { value } => write!(f, "ItemWin({value})"),
            Self::TimeSet { time } => write!(f, "TimeSet({time})"),
            Self::TimeAdd { delta } => write!(f, "TimeAdd({delta})"),
            Self::ParamWin => f.write_str("ParamWin"),
            Self::TimeCheck { time, var } => match var {
                Some(v) => write!(f, "TimeCheck({time},{v})"),
                None => write!(f, "TimeCheck({time})"),
            },
            Self::Chapter { chapter } => write!(f, "Chapter({chapter})"),
            Self::SaveEnable { value } => write!(f, "SaveEnable({value})"),
            Self::Finished => f.write_str("Finished"),
            Self::Other { name, args } => write!(f, "Other({name},{})", args.len()),
            Self::Unknown { name, args } => write!(f, "Unknown({name:?},{})", args.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_covers_every_variant() {
        // 每个变体一个样本，确保 kind() 没漏
        let samples = [
            Action::Dialogue {
                speaker: None,
                lines: vec![],
                kind: "1".to_string(),
            },
            Action::ShowFace {
                id: 1,
                slots: [0, 0, 0],
            },
            Action::PlayBgm {
                enabled: true,
                id: 20,
                volume: 3,
                fade_in_x10: None,
                fade_out_x10: None,
            },
            Action::PlayVoice {
                name: "GAE01002".into(),
                arg2: Some(3),
            },
            Action::PlaySe {
                slot: 1,
                id: 900,
                gate: 1,
                looping: false,
            },
            Action::SeStateChg { slot: 1 },
            Action::Wait { ms: 1000 },
            Action::Choice { options: vec![] },
            Action::SceneChange {
                file: Some("0100".into()),
                target: "IDS1001".into(),
            },
            Action::SceneChg {
                transition: 3,
                bg: 5,
                x: 0,
                y: 0,
                slots: [0, 0, 0],
            },
            Action::GFade {
                fade_in: true,
                color: 0,
                ms: 1000,
            },
            Action::GCut { mode: 1 },
            Action::GFlash {
                color: 1,
                count: 1,
                arg2: Some(1),
            },
            Action::GShakeStart {
                amp_x: 32,
                amp_y: 32,
                period: 0,
                arg3_x10: Some(5),
            },
            Action::GShakeOff,
            Action::Exit { n: 1 },
            Action::BMove { args: [0, 0, 0] },
            Action::FontColor { color: 1 },
            Action::FontSize { size: 16 },
            Action::SaveLabel { label: "L1".into() },
            Action::ItemWin { value: 1 },
            Action::TimeSet { time: "12:00".into() },
            Action::TimeAdd { delta: "00:30".into() },
            Action::ParamWin,
            Action::TimeCheck {
                time: "12:19".into(),
                var: Some("w004".into()),
            },
            Action::Chapter { chapter: 1 },
            Action::SaveEnable { value: 1 },
            Action::Finished,
            Action::Other {
                name: "RATSHOW".into(),
                args: vec!["1".into()],
            },
            Action::Unknown {
                name: "raw".into(),
                args: vec![],
            },
        ];
        let kinds: Vec<&str> = samples.iter().map(Action::kind).collect();
        assert_eq!(
            kinds,
            vec![
                "Dialogue",
                "ShowFace",
                "PlayBgm",
                "PlayVoice",
                "PlaySe",
                // `\SeStateChg` 与 `\Se` 是两个不同指令（`docs/50`）：
                // 前者只清音效槽状态、不出声，所以必须有独立的 kind。
                "SeStateChg",
                "Wait",
                "Choice",
                "SceneChange",
                // `\SceneChg` 与上面的 `SceneChange`（跨文件跳转）**不是一回事**，
                // 两者的 kind 也必须分得开，否则统计会把演出指令混进跳转里。
                "SceneChg",
                "GFade",
                "GCut",
                "GFlash",
                "GShakeStart",
                "GShakeOff",
                "Exit",
                "BMove",
                "FontColor",
                "FontSize",
                "SaveLabel",
                "ItemWin",
                "TimeSet",
                "TimeAdd",
                "ParamWin",
                "TimeCheck",
                "Chapter",
                "SaveEnable",
                "Finished",
                "Other",
                "Unknown"
            ]
        );
        assert!(samples[15].is_exit());
        assert!(!samples[15].is_finished(), "\\Exit 指令不是「跑完了」哨兵");
        assert!(samples[27].is_finished());
        assert!(!samples[27].is_exit(), "Finished 哨兵不是 \\Exit 指令");
        assert_eq!(samples[15].exit_n(), Some(1));
        assert_eq!(samples[27].exit_n(), None);
        assert!(samples[29].is_unknown());
        assert_eq!(samples[0].dialogue_line_count(), 0);

        // 阻塞语义：只有 `\gFade` 是阻塞的（`\gCut` 必须不是）。
        //
        // 这条断言是防回归的关键 —— 把两者合并成一个变体、或者给 `\gCut`
        // 也加上阻塞，画面就会「切一下就停住」，而这种坏味道单看代码看不出来。
        assert!(samples[10].is_blocking(), "\\gFade 必须阻塞");
        assert!(!samples[11].is_blocking(), "\\gCut 不许阻塞");
        assert!(!samples[9].is_blocking(), "\\SceneChg 不许阻塞");
    }
}
