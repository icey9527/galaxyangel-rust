//! 执行器本体。
//!
//! # 为什么 VM 里可以同时装**多个** `.scn`
//!
//! 真实引擎的 `>` / `<`（`sub_41F0A0` @ `0x41F0A0`）是这样做的：
//!
//! ```c
//! if (contains(line, "->")) {
//!     strncpy(dest, line + 1, 4);  strcat(dest, ".scn");
//!     load_that_file();            // ← 换 buffer（LOADER，不是 VM 状态）
//!     key_offset = 7;              // 键从 "XXXX->" 之后开始
//! } else key_offset = 1;           // 键 = ">" 之后
//! OpenSection(当前文件号);
//! pos = GetIntFromKey(键);         // ★ 文件级 IIDX 查询，直接得字节偏移
//! ```
//!
//! 关键点：**换文件只是换 buffer，VM 的变量、调用栈、场景表都不动**；
//! `pos` 被直接赋成新文件里的字节偏移。也就是说在引擎眼里「跨文件」和
//! 「同文件」的区别仅仅是「buffer 换不换」，控制流是一张**全局图**。
//!
//! 实测也支持这个模型（`examples/args_recon6.rs`，318 个真实脚本）：
//!
//! | 观测 | 数量 |
//! |---|---:|
//! | 场景 ID 全局唯一 | 787 / 787（**0 重名**） |
//! | 标签全局唯一 | 726 个名字，**0 个跨文件重名**（`L0690001` 里的 `069` 就是文件号） |
//! | `XXXX->KEY` 跳转 | 1238 次，**全部**能解析（1212 指场景、26 指标签） |
//! | 无 `->` 跳转 | 985 次，**全部**能解析（958 本文件标签、27 场景 ID） |
//!
//! ⇒ **本 VM 用「场景 ID」作主键，天然支持多文件**：
//! [`Vm::new`] 装一份，[`Vm::add_script`] 再装更多份，跳转直接穿过去。
//! 只装一份时，跨文件跳转会以 [`Action::SceneChange`] 交出控制权（见下表）。
//!
//! # 跳转目标解析顺序
//!
//! | 顺序 | 命中条件 | 结果 |
//! |---:|---|---|
//! | 1 | 目标本身是某个**已装载场景**里的标签 | 换到那个场景的对应 `pc` |
//! | 2 | 目标本身是某个已装载的**场景 ID** | 该场景第 0 条指令 |
//! | 3 | `->` 的后半段是已装载的**场景 ID** | 同上 |
//! | 4 | `->` 的后半段是已装载的**标签** | 那个标签的位置 |
//! | 5 | 有 `->`，但上述都找不到 | [`Action::SceneChange`]：请上层装载 `XXXX.scn` |
//! | 6 | 都没有 | [`VmError::TargetNotFound`]（真实数据 0 例） |
//!
//! 顺序 1 优先于 2：实测标签名（`L0690001`）与场景 ID（`IDS0627`）形状不重叠，
//! 一例两栖的情况不存在，但按「先查标签」排列与引擎「先查 IIDX 键」一致。
//!
//! 顺序 4 不能省：`>1152->L1152001` 的目标是**文件 1152 里的标签**而不是场景 ID，
//! 真实数据里有 26 个这种跳转（开发期漏掉这一步时，装了全部脚本后仍有
//! 20 次误报 `SceneChange`）。

use std::collections::{HashMap, VecDeque};

use scn_parser::ast::{Arg, CmpOp, Expr, Scene, Script};

use crate::action::Action;
use crate::error::{Result, VmError};
use crate::instr::{Instr, Program};

/// 场景主键：`(脚本 ID, 场景 ID)`。
///
/// 实测场景 ID 全局唯一（787/787），这里仍带脚本 ID，是为了
/// 1. 同一份脚本被装两次时能区分；
/// 2. 报错信息能说清「哪个文件里的哪个场景」。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SceneKey {
    /// 脚本 ID（[`Vm::new`] 用 `"main"`，[`Vm::add_script`] 用调用方给的名字）。
    pub script: String,
    /// 场景 ID（`IDS0627` 等）。
    pub scene: String,
}

impl SceneKey {
    /// 拼成人读形式：`脚本#场景`。
    pub fn qualified(&self) -> String {
        format!("{}#{}", self.script, self.scene)
    }
}

impl std::fmt::Display for SceneKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{}", self.script, self.scene)
    }
}

/// 一个调用帧（`<` 压栈，裸 `/` 弹栈）。
///
/// 引擎的帧是 540 字节，语义字段只有 4 个（`docs/08` §8）：文件名、返回偏移、
/// buffer 基址、buffer 末尾。本 VM 里 buffer 由 [`Vm`] 自己统一持有，
/// 所以只需要「回到哪个场景的哪条指令」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// 返回后所在的场景。
    pub scene: SceneKey,
    /// 返回后要执行的 `pc`（= call 指令的**下一条**）。
    pub pc: usize,
}

/// 防御性上限。
///
/// 真实数据里**不存在**死循环（318 个脚本全部能在配额内跑完），
/// 这些上限只为「坏数据不许 panic / 不许卡死」这条硬要求存在。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// 单次 [`Vm::step`] 最多执行多少条指令。
    ///
    /// 为什么需要：`step` 要「一直跑到产生 Action 为止」，而纯赋值/标签段
    /// 理论上可以无限长（甚至有 `:L1 >L1` 这种空转）。默认 1_000_000，
    /// 远大于真实单场景指令数的最大值。
    pub max_instr_per_step: u32,
    /// 调用栈最大深度。引擎的栈按 `540 * depth` 动态扩容、没有硬上限；
    /// 这里的上限只为拦截 `<L` 递归失控。
    pub max_call_depth: usize,
    /// 一次 [`Vm::run`] 最多产生多少个动作。
    pub max_actions: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_instr_per_step: 1_000_000,
            max_call_depth: 256,
            max_actions: 500_000,
        }
    }
}

/// 执行器状态。
///
/// 单独建模而不是一个 `bool`，因为「走完了」和「交出控制权等上层装载」是
/// 两件不同的事，而两者都要求**后续 `step` 不得再执行任何指令**
/// （否则会卡在同一个跳转上无限返回同一个 `SceneChange`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunState {
    /// 正在执行。
    Running,
    /// 本场景已走完（程序末尾 / 栈空 `/`）。
    ///
    /// ⚠ **`\Exit` 不会进这个状态** —— 它不终止脚本（`docs/78` §4）。
    Finished,
    /// 已交出控制权，等上层装载别的 `.scn` 后 `start()`。
    AwaitingLoad,
}

/// 一个已装载的场景。
#[derive(Debug, Clone)]
struct SceneEntry {
    program: Program,
}

/// 脚本执行器。
///
/// # 用法
///
/// ```
/// # use rt_vm::{Action, Vm};
/// # let script = scn_parser::parse("IDS1:{\r\nw1 = 2\r\n@1(\r\n嗨\r\n@@)\r\n\\Exit(0)\r\n}/\r\n").unwrap();
/// let mut vm = Vm::new(script);
/// vm.start("IDS1").unwrap();
/// let mut ops = 0;
/// loop {
///     match vm.step().unwrap() {
///         // `\Exit(n)` 不终止脚本，只是普通指令；`Finished` 才是跑完了。
///         Action::Finished => break,
///         _ => ops += 1,
///     }
///     assert!(ops < 100);
/// }
/// assert_eq!(vm.var("w1"), 2);
/// ```
#[derive(Debug, Clone)]
pub struct Vm {
    /// 场景 → 摊平后的程序。
    scenes: HashMap<SceneKey, SceneEntry>,
    /// 场景顺序（按装载顺序），用于「第一个场景」与稳定遍历。
    order: Vec<SceneKey>,
    /// 标签 → (场景, pc)。实测全局唯一，见模块文档。
    labels: HashMap<String, (SceneKey, usize)>,
    /// 当前场景。
    current: Option<SceneKey>,
    /// 当前程序计数器。
    pc: usize,
    /// 变量表。`w027` / `flg1300` 等，初值 0。
    vars: HashMap<String, i64>,
    /// 调用栈。
    call_stack: Vec<Frame>,
    /// 最近一次 `\Speaker(n)` —— 对白动作要带上它。
    speaker: Option<u32>,
    /// 执行器状态。
    state: RunState,
    /// 上限。
    limits: Limits,
    /// 执行统计。
    stats: crate::VmStats,
    /// 伪随机数状态（供 `\GetRand` / `\RandJump` 使用，xorshift64）。
    rng_state: u64,
    /// `\Exit(4)` 累积的结局旗标（原版 `game[776] + 0x3C`，位 1..=5 对应 `w004 = 1..=5`）。
    ending_flags_3c: u32,
    /// `\Exit(4)` 累积的附加结局旗标（原版 `game[776] + 0x38`，位 1 对应 `w005 != 0`）。
    ending_flags_38: u32,
    /// `\Exit` 闩锁（原版 `this + 946`）。
    ///
    /// 原版 `sub_420460` 无条件置 1，且 `sub_421FE0` 见此闩锁后会抑制后续常规对白推进；
    /// 本移植在记录该闩锁的同时仍允许 `step()` 继续执行后续指令以待仲裁。
    exit_latched: bool,
    /// 对白行内 `\` 指令展开后的待执行队列（优先于 `pc` 取指）。
    pending_inline: VecDeque<Instr>,
    /// `\CalcForm(n)` 置的全角数字开关（原版 `adv+0x0B08`，`sub_420280` 写、
    /// `sub_421240` 读）。
    ///
    /// 机器码：一级 `sub_420280` @ `0x420280` 做 `this[706] = this[2959]`，
    /// 即 `[+0x0B08] = [+0x214]`（参数值走 `sub_41F410(1)` ⇒ 认变量名）；
    /// 读点 `sub_421240` @ `0x42129B` 的 `mov eax,[esi+0B08h]`
    /// （`2824/4 = 706`）决定对白里的 `%d` 展开成半角还是全角数字。
    ///
    /// ⚠ **别和 `[+0x25CE]` 混为一谈**：那个是全角**字形选择**标志，
    /// 由 `\FontSize`（status 10 → slot 9 `sub_427B50` @ `0x427B50`：
    /// `[+0x25CE] = ([+0x214] != 0)`）写，供 `sub_425370` / `sub_424F40`
    /// 选字体。`\CalcForm` 返回 status 0（一级末尾 `xor eax,eax`），
    /// 二级对 status 0 走 `lea eax,[esi-1]; cmp eax,0x62; ja default`
    /// （`0 - 1 = 0xFFFF_FFFF`，无符号远大于 `0x62`）⇒ 默认槽 24 = 空操作。
    /// 所以 `\CalcForm` 的**唯一**效果就是 `[+0x0B08]` 这一次写。
    calc_form: bool,
    /// 脚本赋值日志（按执行顺序）。
    ///
    /// `sub_41E490` 在脚本给 `wNNN` 赋值时会同步回写 `SaveData`
    ///（`w098/w102/w101` → 存档头、`w100`/`w099` → 带历史移位的头字段、
    /// `w024..026`/`w103..118` → 92B blob、`w027..095` → 6×48B 记录）。
    /// 这个副作用**依赖赋值顺序**（例如同一步里 `w100` 后再 `w099`，
    /// `head[6]` 最终是 `w099` 的值；反过来会被 `w100` 的移位覆盖）。
    /// `Vm::step()` 会把纯赋值连续消化到下一个 `Action`，调用方只能看到最终
    /// 变量表、看不到顺序，所以这里按发生顺序留一份日志，由上层 drain 后
    /// 逐条重放原版副作用。默认不影响任何执行语义。
    assign_log: Vec<(String, i64)>,
    /// 全局时钟读钩子：原版 `[game+776]+632` 的三字节 `{day, hour, minute}`。
    ///
    /// 原版 `sub_41DEF0`（`0x41E0E3..0x41E173`）在变量分派里把 `w096` 读成
    /// `minute + 60*hour`、把 `w097` 读成 `day`；它们不在普通变量区里。
    /// 上层在每次 `step()` 前用 [`Vm::set_read_clock`] 把 `AdvState::time_minutes`
    /// 折算成三字节写进来；`Instr::Assign` 写 `w097` 时同步改 `day`。
    read_clock: [u8; 3],
}

impl Vm {
    /// 用一份解析好的脚本建 VM，脚本 ID 记为 `"main"`。
    ///
    /// 建 VM 时会把**所有场景摊平成线性指令流并建标签表**
    /// （[`Program::compile`]）。这一步是 O(脚本大小)，每份脚本只做一次。
    pub fn new(script: Script) -> Self {
        let mut vm = Self::empty();
        vm.add_script("main", script);
        vm
    }

    /// 建一个空 VM（一个场景都没有）。
    pub fn empty() -> Self {
        Self {
            scenes: HashMap::new(),
            order: Vec::new(),
            labels: HashMap::new(),
            current: None,
            pc: 0,
            vars: HashMap::new(),
            call_stack: Vec::new(),
            speaker: None,
            state: RunState::Finished,
            limits: Limits::default(),
            stats: crate::VmStats::default(),
            rng_state: default_rng_seed(),
            ending_flags_3c: 0,
            ending_flags_38: 0,
            exit_latched: false,
            pending_inline: VecDeque::new(),
            calc_form: false,
            assign_log: Vec::new(),
            read_clock: [0; 3],
        }
    }

    /// 追加一份脚本，返回本次新增的场景主键。
    ///
    /// **变量、调用栈、当前位置全部保留** —— 这就是引擎「换 buffer」的等价物
    /// （见模块文档）。同一 `script_id` 装两次时：场景已存在的跳过，
    /// 并计入 [`crate::VmStats::duplicate_scenes`]。
    pub fn add_script(&mut self, script_id: &str, script: Script) -> Vec<SceneKey> {
        let mut added = Vec::new();
        for scene in &script.scenes {
            let key = SceneKey {
                script: script_id.to_string(),
                scene: scene.id.clone(),
            };
            if self.scenes.contains_key(&key) {
                self.stats.duplicate_scenes += 1;
                continue;
            }
            self.register_scene(&key, scene);
            added.push(key);
        }
        added
    }

    fn register_scene(&mut self, key: &SceneKey, scene: &Scene) {
        let program = Program::compile(scene);
        for (name, pc) in &program.labels {
            match self.labels.get(name) {
                // 实测 0 例跨文件重名；同文件内重名 1 例（取第一个定义）。
                Some((_, _)) => self.stats.duplicate_labels += 1,
                None => {
                    self.labels.insert(name.clone(), (key.clone(), *pc));
                }
            }
        }
        self.scenes.insert(key.clone(), SceneEntry { program });
        self.order.push(key.clone());
    }

    /// 替换上限。
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// 改上限（原地）。
    pub fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }

    /// 当前上限。
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// 全部场景主键（按装载顺序）。
    pub fn scene_keys(&self) -> &[SceneKey] {
        &self.order
    }

    /// 全部场景 ID（按装载顺序，已去掉脚本 ID）。
    pub fn scene_ids(&self) -> Vec<&str> {
        self.order.iter().map(|k| k.scene.as_str()).collect()
    }

    /// 第一个场景的主键。
    pub fn first_scene_key(&self) -> Option<&SceneKey> {
        self.order.first()
    }

    /// 第一个场景的 ID。
    pub fn first_scene(&self) -> Option<&str> {
        self.order.first().map(|k| k.scene.as_str())
    }

    /// 从某个场景开始执行。
    ///
    /// `scene_id` 可以是裸场景 ID（`IDS0627`）或带脚本 ID 的 `脚本#场景`。
    ///
    /// 会**清空调用栈与说话人**（`\Speaker` 是场景内状态），但**保留变量**
    /// —— 变量是跨场景的存档状态（`docs/08` §7 的 `flg` 位图与 `w` 数组都在
    /// 引擎对象上，不随换文件重置）。
    pub fn start(&mut self, scene_id: &str) -> Result<()> {
        let key = self
            .resolve_scene(scene_id)
            .ok_or_else(|| VmError::SceneNotFound {
                id: scene_id.to_string(),
                available: self.nearby_scene_ids(scene_id),
            })?;
        self.current = Some(key);
        self.pc = 0;
        self.call_stack.clear();
        self.pending_inline.clear();
        self.speaker = None;
        self.exit_latched = false;
        self.state = RunState::Running;
        Ok(())
    }

    /// 启动到**第一个场景**（`start(first_scene)` 的便捷写法）。
    pub fn start_first(&mut self) -> Result<()> {
        let first = self
            .first_scene_key()
            .cloned()
            .ok_or_else(|| VmError::SceneNotFound {
                id: String::new(),
                available: Vec::new(),
            })?;
        self.start(&first.qualified())
    }

    /// 从某个场景的**某一行**开始执行（读档恢复，见 `docs/114`）。
    ///
    /// `line` 是源码行号（1 起，来自 `scn_parser::Script::line_at_byte` 或
    /// `SCE_OFFSET` 指向的场景头）。`pc` 取该场景摊平指令中起始行号
    /// `<= line` 的**最后一条**；没有这样的指令（`line` 落在第一条语句之前，
    /// 例如场景头 `IDSxxxx:{` 那一行）时 `pc = 0`，等价于 [`Vm::start`]。
    ///
    /// 其余状态处理与 [`Vm::start`] 完全相同（清调用栈 / 清说话人 / 保留变量）。
    /// 依赖 `scn_parser` 放进 `Addr.line` 的真实行号；手工构造、没有行号的
    /// 程序只会匹配到 `line != 0` 的指令，调用方应保证脚本来自解析器。
    pub fn start_at_line(&mut self, scene_id: &str, line: usize) -> Result<()> {
        let key = self
            .resolve_scene(scene_id)
            .ok_or_else(|| VmError::SceneNotFound {
                id: scene_id.to_string(),
                available: self.nearby_scene_ids(scene_id),
            })?;
        let pc = self
            .scenes
            .get(&key)
            .map(|e| {
                e.program
                    .code
                    .iter()
                    .rposition(|a| a.line != 0 && a.line <= line)
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        self.start(&key.qualified())?;
        self.pc = pc;
        Ok(())
    }

    /// 用 call 下一行的源码行号构造返回帧。空行向后找，场景末尾交给 `leave_program`。
    pub fn frame_at_line(&self, scene_id: &str, line: usize) -> Option<Frame> {
        let scene = self.resolve_scene(scene_id)?;
        let code = &self.scenes.get(&scene)?.program.code;
        let pc = code.iter().position(|addr| addr.line >= line).unwrap_or(code.len());
        Some(Frame { scene, pc })
    }

    /// 按栈底到栈顶替换调用栈，不改变当前执行点。超限时保留最近的返回点，返回丢弃数。
    pub fn restore_call_stack(&mut self, mut frames: Vec<Frame>) -> usize {
        let dropped = frames.len().saturating_sub(self.limits.max_call_depth);
        frames.drain(..dropped);
        self.call_stack = frames;
        dropped
    }

    /// 当前 `pc` 指向的指令的源码行号（1 起；未知/未启动时为 `None`）。
    pub fn current_line(&self) -> Option<usize> {
        let key = self.current.as_ref()?;
        let entry = self.scenes.get(key)?;
        let addr = entry.program.code.get(self.pc)?;
        (addr.line != 0).then_some(addr.line)
    }

    /// 装载完**另一份脚本**之后接着跑：同 [`Vm::start`]，但**不清调用栈**。
    ///
    /// # 为什么需要单开一个方法（而不是直接改 `start`）
    ///
    /// 原版换 buffer 的两条路都**不碰**调用深度 `this+0xB00`：
    ///
    /// | 路径 | 函数 | 是否改深度 |
    /// |---|---|---|
    /// | `>XXXX->IDSyyyy`（goto） | `sub_41F0A0` `0x41F0A0` | **不改**（该函数体内没有 `+0xB00` 访问） |
    /// | `<XXXX->IDSyyyy`（call） | `sub_41F1D0` `0x41F1D0` → 尾调 `sub_41F0A0` | 先 `++[+0xB00]` 再换 buffer |
    /// | 换 buffer 本体 | `sub_42B3A0` `0x42B3A0` | **不改**（只按名字查缓存 / `LoadToCMem` 追加一条 276 字节记录） |
    ///
    /// 帧里存的就是「返回文件名（+0）+ 返回偏移（+264）+ 旧 buffer 基址（+268）
    /// + 旧 buffer 末尾（+536）」—— 正因为装载器**不释放旧 buffer**，
    /// 返回时才能把三者一起还原。所以跨文件调用返回是**引擎支持的正常路径**。
    ///
    /// 而 [`Vm::start`] 的「清空调用栈」对应的是**新建上下文**：
    /// 构造器 `0x41BF8E`（`mov [esi+0xB00], edx`，edx=0）与
    /// `\exit` 的 `0x4204BD`。**换 buffer 不属于这一类**。
    ///
    /// # 与 [`Vm::start`] 的唯一差别
    ///
    /// 保留 `call_stack`（其余 `current`/`pc`/`pending_inline`/`speaker`/
    /// `exit_latched`/`state` 的处理完全相同）。`speaker` 也不该被清：
    /// 原版 `\Speaker` 存在 ADV 对象上，换 buffer 不重置它。
    pub fn start_continuing(&mut self, scene_id: &str) -> Result<()> {
        let key = self
            .resolve_scene(scene_id)
            .ok_or_else(|| VmError::SceneNotFound {
                id: scene_id.to_string(),
                available: self.nearby_scene_ids(scene_id),
            })?;
        self.current = Some(key);
        self.pc = 0;
        // ★ 这里**不** `call_stack.clear()`：跨文件 call 压的帧必须活着，
        // 被调场景的 `}/` 才能弹回原文件的「call 的下一条」。
        self.pending_inline.clear();
        self.state = RunState::Running;
        Ok(())
    }

    /// 当前场景主键。
    pub fn current_scene_key(&self) -> Option<&SceneKey> {
        self.current.as_ref()
    }

    /// 当前场景 ID（未启动时为 `None`）。
    pub fn current_scene(&self) -> Option<&str> {
        self.current.as_ref().map(|k| k.scene.as_str())
    }

    /// 当前脚本 ID。
    pub fn current_script(&self) -> Option<&str> {
        self.current.as_ref().map(|k| k.script.as_str())
    }

    /// 当前 `pc`。
    pub const fn pc(&self) -> usize {
        self.pc
    }

    /// 调用栈深度。
    pub fn call_depth(&self) -> usize {
        self.call_stack.len()
    }

    /// 调用栈快照（调试用）。
    pub fn call_stack(&self) -> &[Frame] {
        &self.call_stack
    }

    /// 累计统计。
    pub const fn stats(&self) -> &crate::VmStats {
        &self.stats
    }

    /// 取可变统计（上层可以清零）。
    pub const fn stats_mut(&mut self) -> &mut crate::VmStats {
        &mut self.stats
    }

    /// 设置随机数种子（用于 `\GetRand` / `\RandJump` 的确定性复现测试）。
    pub fn set_rng_seed(&mut self, seed: u64) {
        self.rng_state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
    }

    /// 当前随机数状态（`\GetRand` / `\RandJump` 的 xorshift 种子）。
    ///
    /// # 为什么需要读它（enhancement，非对齐原版）
    ///
    /// 维护者要求的 Backlog「回跳」要在**重放**时得到与当时相同的随机序列，
    /// 否则跳回去之后 `\RandJump` 会走到另一条分支 —— 那不是时间倒流，
    /// 是「换了一条世界线」。所以 [`Vm::set_rng_seed`] 的逆操作必须存在。
    ///
    /// 这是**新增功能**的接口，不属于原版行为：原版根本没有回跳。
    pub const fn rng_seed(&self) -> u64 {
        self.rng_state
    }

    /// `\Exit(4)` 累积的结局旗标（原版 `game[776] + 0x3C`，位 1..=5 对应 `w004 = 1..=5`）。
    pub const fn ending_flags_3c(&self) -> u32 {
        self.ending_flags_3c
    }

    /// `\Exit(4)` 累积的附加结局旗标（原版 `game[776] + 0x38`，位 1 对应 `w005 != 0`）。
    pub const fn ending_flags_38(&self) -> u32 {
        self.ending_flags_38
    }

    /// 本场景是否已执行过 `\Exit`（原版 `this + 946` 闩锁）。
    pub const fn is_exit_latched(&self) -> bool {
        self.exit_latched
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    /// 读变量；未赋过值的返回 0（任务书：初值 0）。
    pub fn var(&self, name: &str) -> i64 {
        self.vars.get(name).copied().unwrap_or(0)
    }

    /// 写变量。
    pub fn set_var(&mut self, name: &str, v: i64) {
        self.vars.insert(name.to_string(), v);
    }

    /// 设置 `w096`/`w097` 读钩子用的全局时钟三字节（原版 `[game+776]+632`）。
    pub fn set_read_clock(&mut self, day: u8, hour: u8, minute: u8) {
        self.read_clock = [day, hour, minute];
    }

    /// 当前读钩子时钟 `[day, hour, minute]`。
    pub const fn read_clock(&self) -> [u8; 3] {
        self.read_clock
    }

    /// **脚本读变量**（原版 `sub_41DEF0` 的值返回路径）。
    ///
    /// 与 [`Vm::var`] 的差别只有原版的两个特判（机器码 `0x41E0E3..0x41E173`）：
    /// * `w096` → `minute + 60 * hour`（日内分钟，0..1439）；
    /// * `w097` → `day` 字节（u8，0..255）。
    ///
    /// 其余名字（`wNNN`、`flgNNNN`…）仍走变量表。注意：`w096` 的脚本赋值在原版
    /// `sub_41E490` 只走报错分支（`0x41E678 push 0x4e2fa8`，不写任何状态）；
    /// `w097 = N` 只改时钟 `day` 字节（见 [`Instr::Assign`] 与 `adv_driver`）。
    pub fn read_script_var(&self, name: &str) -> i64 {
        match name.trim().to_ascii_lowercase().as_str() {
            "w096" => i64::from(self.read_clock[2]) + 60 * i64::from(self.read_clock[1]),
            "w097" => i64::from(self.read_clock[0]),
            _ => self.var(name),
        }
    }

    /// 按**变量名**写值 —— 原版 `sub_41E490` @ `0x0041E490` 的写入侧。
    ///
    /// # 机器码
    /// ```asm
    /// 0041E49B  push 3 / push 0x4E2F48("flg") / push 变量名 / call 0x4A0960  ; _strnicmp
    /// 0041E4CE  push 2 / push 0x4E2F44("b4")  / ...
    /// 0041E4FD  push 2 / push 0x4E2F40("b2")  / ...
    /// 0041E52C  push 2 / push 0x4E2F3C("b8")  / ...
    /// ```
    /// 四个前缀（`0x4E2F3C..0x4E2F48` 四条相邻 C 串：`b8` `b4` `b2` `flg`）逐个试，
    /// 命中后 `atoi(名+前缀长)` 取下标再写存储；四条都不中就退到 `w###` 直接写，
    /// 再不然**什么都不写**。
    ///
    /// 所以写侧认得的前缀集合与读侧 [`Vm::resolve_var_word`] **一一对应** ——
    /// 这正是 `\TimeCheck` 能把结果码写进 `w004` / `flg0011` 的依据。
    pub fn set_var_named(&mut self, name: &str, v: i64) {
        let trimmed = name.trim();
        let lower = trimmed.to_ascii_lowercase();
        // `w096`/`w097` 不是普通变量：原版 `sub_41E490` 在同一写分派里对它们特判
        // （机器码 `0x41E673 cmp ebp,0x60` → 报错不写；`0x41E683 cmp ebp,0x61` →
        // 只改 `[game+776]+632` 的 day 字节）。`\TimeCheck` 的结果码也经这条写分派
        // （`0x420984/0x420996/0x4209A8 call 0x41E490`），所以引擎侧写口同样适用
        // （docs/158）。语义与 `Instr::Assign` 的 w096/w097 分支一致：
        // * `w096`：只走原版报错分支，不写任何状态（不进变量表）；
        // * `w097`：不写变量表，只把 `read_clock[0]`（day 字节）改成 `v & 0xFF`；
        //   `AdvDriver` 的 `\TimeCheck` 分支会在调用后把值提交到 `time_minutes`。
        if lower == "w096" {
            return;
        }
        if lower == "w097" {
            self.read_clock[0] = (v as i32 as u32 & 0xFF) as u8;
            return;
        }
        // flgNNNN：位图，只写最低位，**保留同字节其它位**。
        if let Some(rest) = lower.strip_prefix("flg") {
            if let Ok(idx) = rest.parse::<usize>() {
                let key = format!("flg{idx:04}");
                let cur = self.var_canonical(&key, trimmed);
                self.set_var(&key, (cur & !1) | (v & 1));
                return;
            }
        }
        // b8 / b4 / b2：位域，写 N 位、保留高位。
        for (prefix, bits) in [("b8", 8u32), ("b4", 4), ("b2", 2)] {
            if let Some(rest) = lower.strip_prefix(prefix) {
                if let Ok(idx) = rest.parse::<usize>() {
                    let key = format!("{prefix}{idx:03}");
                    let cur = self.var_canonical(&key, trimmed);
                    let mask = (1i64 << bits) - 1;
                    self.set_var(&key, (cur & !mask) | (v & mask));
                    return;
                }
            }
        }
        // wNNN：3 位数字，整值写（原版要求**恰好** 3 位，同读侧）。
        if lower.starts_with('w')
            && lower.len() == 4
            && lower[1..].bytes().all(|b| b.is_ascii_digit())
        {
            self.set_var(&lower, v);
        }
    }

    /// 全部变量（存档 / 调试用）。
    pub fn vars(&self) -> &HashMap<String, i64> {
        &self.vars
    }

    /// 取走自上次调用以来的脚本赋值 `(变量名, 值)`，**按执行顺序**。
    ///
    /// 只有 `Instr::Assign`（脚本里的 `wNNN = …` / `wNNN += …`）会记录；
    /// 引擎侧 [`Vm::set_var`] / [`Vm::set_var_named`] / [`Vm::choose`] 不记录
    ///（那些不经过原版 `sub_41E490`）。调用方每次 `step()` 后 drain 即可，
    /// 日志不会无限增长。
    pub fn take_assign_log(&mut self) -> Vec<(String, i64)> {
        std::mem::take(&mut self.assign_log)
    }

    /// 变量表的可变引用（**enhancement，非对齐原版**）。
    ///
    /// Backlog「回跳」要把变量表整体覆盖成快照（`\Flag` 置位、`wNNNN` 计数、
    /// 选项回填的 `flgNNNN` 全部还原）。逐条 `set_var` 做不到「删掉快照里
    /// 没有的键」，所以需要整表替换的入口。
    ///
    /// ⚠ 只在**重放定位完成之后**用：覆盖后再 `start()` 会让脚本从
    /// 一张与快照不一致的变量表起跑。
    pub fn vars_mut(&mut self) -> &mut HashMap<String, i64> {
        &mut self.vars
    }

    /// 当前是否处于「全角数字」模式（原版 `adv+0x0B08`，由 `\CalcForm(n)` 置）。
    ///
    /// 原版 `sub_421240` @ `0x42129B` 在对白里遇到 `%d` 时读它来决定
    /// 用半角还是全角数字表（`0x4E30D0` 起）。本 crate 只负责**状态**，
    /// 排版由上层决定 —— 与 `\FontColor` 只交 `color` 不决定渲染同一条边界。
    pub const fn calc_form(&self) -> bool {
        self.calc_form
    }

    /// 当前场景是否已执行完（走到末尾 / 跨文件交出控制权）。
    ///
    /// ⚠ **`\Exit` 不会让它为真** —— `\Exit` 不终止脚本（`docs/78` §4）。
    pub const fn is_finished(&self) -> bool {
        !matches!(self.state, RunState::Running)
    }

    /// 是否已交出控制权、正在等上层装载别的脚本（见 `Action::SceneChange`）。
    pub const fn is_awaiting_load(&self) -> bool {
        matches!(self.state, RunState::AwaitingLoad)
    }

    /// 回填选项结果：选择第 `index` 项（0 起），共 `count` 项。
    ///
    /// `docs/08` §6.4：引擎读完选项后把 `flg0000+k` 写成 1/0，脚本随后用
    /// `[ flg0000 == 1 ]{ <Lxxxx }` 链分派。实测 257 个选项块里 236 个后面紧跟
    /// `[ flg0000 == 1 ]`，1 个跟 `flg0001 == 1`。
    ///
    /// 这里只写标志位，**不自动跳转** —— 分派本来就在脚本里。
    pub fn choose(&mut self, index: usize, count: usize) {
        for k in 0..count.max(1) {
            let v = i64::from(k == index);
            self.set_var(&format!("flg{k:04}"), v);
        }
    }

    /// 执行到下一条能产生 [`Action`] 的语句。
    ///
    /// 赋值、标签、条件求值、`\Speaker` 这类**纯状态更新**会被连续消化掉，
    /// 直到遇到对白 / 命令 / 选项 / 结束。
    ///
    /// # 错误
    ///
    /// - [`VmError::SceneNotFound`]：还没 `start`。
    /// - [`VmError::TargetNotFound`]：跳转目标解析不到（真实数据 0 例）。
    /// - [`VmError::StepLimitExceeded`]：单步指令配额用尽（防「坏数据卡死」）。
    /// - [`VmError::CallDepthExceeded`]：`<L` 递归过深。
    ///
    /// # 幂等性
    ///
    /// 已经结束（[`Vm::is_finished`]）之后再调用，**一律返回
    /// [`Action::Finished`]** 且不执行任何指令。这条很重要：跨文件交出控制权
    /// 之后不该重跑同一个跳转（否则会无限返回同一个 `SceneChange`）。
    ///
    /// # ⚠ `\Exit` 与「跑完了」是两件事（`docs/78` §4）
    ///
    /// 旧文档在这里写的是「`\Exit` 之后不该再跑」—— **那个说法是错的**，
    /// 已随实现一起改正：
    ///
    /// | | [`Action::Exit`] `{ n }` | [`Action::Finished`] |
    /// |---|---|---|
    /// | 来源 | 脚本里的 `\Exit(n)` 指令 | 执行器状态（程序末尾 / 无下一场景） |
    /// | 有无 `n` | 有，真实参数 | 无 |
    /// | 之后还能跑吗 | **能**，继续执行同块后续指令 | 不能，是幂等哨兵 |
    ///
    /// 原版 case 15 的出口 `0x4235D5` 是普通每帧收尾（`ret 4`），没有 halt；
    /// 全库 107 处 `\exit(` 有 21 处后面还有指令。
    ///
    /// # 为什么**没有**「原地打转」检测（历史说明）
    ///
    /// 本 VM 曾经有一个 `StalledLoop` 判定：把「回到同一个 `(场景, pc)` 且期间
    /// 没写过变量」当成**可证明的死循环**并 `return Err`。**该机制已删除**，
    /// 原因是它属于 A 级违规：
    ///
    /// 1. **原版没有任何死循环检测**。引擎就是个 `while` 取指循环（`docs/42` §4），
    ///    我们凭空加了一个会打断推进的机制 —— 这正是章程第二条之三禁止的
    ///    「没逆向出来的东西自己发明」，对应「D 级是停下，不是自己实现」。
    /// 2. **它的判据本身不成立**。执行状态远不止「变量」：跨场景的门控标志、
    ///    「玩家还没按键」这件事都是状态。`ADS 0740`（hash `4232B2E3`）的
    ///    宿舍闲聊中枢 `:L7090001` 就是这样被误判的 —— 它靠 `flg0791..flg0795`
    ///    门控 5 个话题，那些标志由**别的场景/存档**写入，单独从本场景启动时
    ///    全为 0，于是被当成「数据死点」报错，玩家看不到后面的剧情。
    /// 3. **它改变了可感知结果** —— 它把「这个场景还能不能继续跑」从一个普通的
    ///    控制流事实变成了致命错误 ⇒ A 级行为被改坏。
    ///
    /// 删除后的实测变化（`--sweep`，317 个真脚本）：**卡住的错误文案变了，但
    /// 「跑完 316 / 卡住 1」这个结果没变** —— `7090.scn` 依然跑不完，因为它在
    /// 变量全 0 的冷启动前提下**确实**没有出口（`flg0791..0795` 由别的脚本
    /// `IDS0700`/`IDS0725`/`IDS0733`/`IDS0741` 等写入）。原版在这个前提下同样
    /// 会一直转。所以这个删除**不是**为了让数字变好看，而是为了让机制与原版一致：
    /// 我们不替原版发明「什么时候算卡死」。
    ///
    /// 现在的行为与原版一致：**一直转到脚本自己给出出口**。防「坏数据卡死」的
    /// 保护仍然存在，但都留在**开发期/工具侧**，不改变游戏运行语义：
    /// [`Limits::max_instr_per_step`]（单步配额）、[`Limits::max_call_depth`]、
    /// [`Limits::max_actions`]，以及 `--sweep` 自己的推进次数上限。
    pub fn step(&mut self) -> Result<Action> {
        if self.state != RunState::Running {
            return Ok(Action::Finished);
        }
        let Some(start_key) = self.current.clone() else {
            return Err(VmError::SceneNotFound {
                id: String::new(),
                available: Vec::new(),
            });
        };
        let mut executed: u32 = 0;

        loop {
            if executed >= self.limits.max_instr_per_step {
                return Err(VmError::StepLimitExceeded {
                    executed,
                    scene: self
                        .current
                        .as_ref()
                        .map_or_else(String::new, |k| k.qualified()),
                    pc: self.pc,
                });
            }
            executed += 1;
            self.stats.instr += 1;

            let (from_inline, instr) = if let Some(inline) = self.pending_inline.pop_front() {
                (true, inline)
            } else {
                let Some(instr) = self.peek_instr().cloned() else {
                    // 走到程序末尾，等价于引擎在最后一条之后把行指针推过 `}/`，
                    // 然后执行 `sub_41EF20`（seek_to_next_line_starting_with("ID")）。
                    self.stats.program_end += 1;
                    if let Some(action) = self.leave_program() {
                        return Ok(action);
                    }
                    continue;
                };
                (false, instr)
            };

            match instr {
                // 执行期空操作（docs/08 §2.1：`:Lxxxx` 在字符分派表里是 no-op）
                Instr::Label(_) => self.pc += 1,

                Instr::JumpIfFalse { expr, target } => {
                    self.stats.conds += 1;
                    // 先求值再动 pc：eval 可能读变量，且要计入 raw_exprs
                    let truth = self.eval_bool(&expr);
                    if truth {
                        self.pc += 1;
                    } else {
                        self.stats.conds_false += 1;
                        self.pc = target;
                    }
                }

                Instr::Assign { var, value } => {
                    // 复合赋值（`w033 += w012`）是「读-改-写」目标变量，
                    // 不能当成普通右值求值 —— 见 `Vm::eval` 里 Compound 的说明。
                    let v = match &value {
                        Expr::Compound { op, rhs } => {
                            self.stats.compound_assigns += 1;
                            // 目标变量也走 `sub_41DEF0` 的读路径（`w097 += 1` 应先读 day）。
                            let cur = self.read_script_var(&var);
                            let delta = self.eval(rhs);
                            apply_binop(*op, cur, delta)
                        }
                        other => self.eval(other),
                    };
                    // 原版 `sub_41E490` 的写入分派（伪 C 23860-23900，机器码
                    // `0x41E673..0x41E6F7`）：`w096` 只报格式错、不写；`w097` 只写
                    // `[game+776]+632` 的 day 字节（低 8 位），不是 VM 变量；
                    // 其余 `w###` 照旧进变量表。`assign_log` 仍按序记录（`adv_driver`
                    // 的 `drain_assign_log` 用 `write_clock_day` 把 `w097` 提交到真源
                    // `AdvState::time_minutes`）。
                    let is_w096_or_w097 = matches!(
                        var.trim().to_ascii_lowercase().as_str(),
                        "w096" | "w097"
                    );
                    if is_w096_or_w097 {
                        if var.trim().to_ascii_lowercase() == "w097" {
                            self.read_clock[0] = (v as i32 as u32 & 0xFF) as u8;
                        }
                        // w096：忽略（原版只写错误信息缓冲 this+12577）。
                    } else {
                        self.vars.insert(var.clone(), v);
                    }
                    self.assign_log.push((var, v));
                    self.stats.assigns += 1;
                    self.pc += 1;
                }

                Instr::Goto { target, section } => {
                    self.stats.gotos += 1;
                    match self.resolve(&target, section.as_deref()) {
                        Resolution::Local { scene, pc } => {
                            self.current = Some(scene);
                            self.pc = pc;
                        }
                        Resolution::OtherFile { file, scene } => {
                            self.state = RunState::AwaitingLoad;
                            self.stats.scene_changes += 1;
                            return Ok(Action::SceneChange {
                                file: Some(file),
                                target: scene,
                            });
                        }
                        Resolution::Missing => {
                            self.stats.unresolved_targets += 1;
                            return Err(VmError::TargetNotFound {
                                target: target.clone(),
                                scene: self
                                    .current
                                    .as_ref()
                                    .map_or_else(String::new, SceneKey::qualified),
                            });
                        }
                    }
                }

                Instr::Call { target, section } => {
                    self.stats.calls += 1;
                    match self.resolve(&target, section.as_deref()) {
                        Resolution::Local { scene, pc } => {
                            if self.call_stack.len() >= self.limits.max_call_depth {
                                return Err(VmError::CallDepthExceeded {
                                    limit: self.limits.max_call_depth,
                                    scene: self
                                        .current
                                        .as_ref()
                                        .map_or_else(String::new, SceneKey::qualified),
                                });
                            }
                            // 压帧：返回点是 call 的**下一条**（引擎帧 +264 存的是
                            // 已推进过的偏移，等价于「下一条」）
                            self.call_stack.push(Frame {
                                scene: self.current.clone().unwrap_or(start_key.clone()),
                                pc: self.pc + 1,
                            });
                            self.current = Some(scene);
                            self.pc = pc;
                        }
                        Resolution::OtherFile { file, scene } => {
                            // 跨文件 call：引擎**先压帧、再换 buffer**。
                            //
                            // `sub_41F1D0`（`0x41F1D0`，`<` 的 handler）整条函数
                            // 就在干这件事，末尾 `call 0x41F0A0` 尾调 `>` 的装载：
                            //
                            // ```asm
                            // 0041F268  lea  edi, [ebx+0x5DC]        ; 当前文件名（this+1500）
                            // 0041F280  rep movsd / 0041F287 rep movsb
                            //                                  ; → 拷进帧 +0（53 dword + tail）
                            // 0041F289  mov  ecx, [ebx+0x6E8]
                            // 0041F28F  mov  [edx+0x108], ecx        ; 帧 +264 = 返回偏移
                            // 0041F295  mov  eax, [ebx+0x6E4]
                            // 0041F29B  mov  [edx+0x10C], eax        ; 帧 +268 = buffer 基址
                            // 0041F2A1  mov  ecx, [ebx+0x6EC]
                            // 0041F2A7  mov  [edx+0x218], ecx        ; 帧 +536 = buffer 末尾
                            // 0041F2AD  mov  eax, [ebx+0xB00]        ; 旧深度
                            // 0041F2B3  inc  eax
                            // 0041F2B6  mov  [ebx+0xB00], eax        ; ★ 深度 +1
                            // 0041F2BC  call 0x41F0A0                ; ★ 再走 `>` 的装载
                            // ```
                            //
                            // 而装载器 `sub_42B3A0`（`0x42B3A0`）**完全不碰调用栈**
                            // —— 它只按名字找已缓存的 buffer，找不到就 `LoadToCMem`
                            // 追加一条 276 字节记录。所以换 buffer 之后，
                            // 帧里的「返回文件 + 返回偏移」仍然有效，`}/` 一弹就回去。
                            //
                            // ⚠ **旧实现这里没压帧**（只在注释里写了「保留调用栈」），
                            // 于是 `<9999->IDS2100` 之后 9999 的 `}/` 弹空栈 →
                            // 掉进「同文件下一个场景」→ 一路落穿到别人的 `\exit`
                            // → 把陈旧状态带回来。实测 `0110.scn` 的
                            // `L1030: <9999->IDS2100` 就是这么丢掉返回点的。
                            //
                            // 只装了一份脚本时当然没法真跳过去 ⇒ 交出控制权；
                            // 帧已经压好，上层装载后用 [`Vm::start_continuing`]
                            // 接着跑即可。
                            if self.call_stack.len() >= self.limits.max_call_depth {
                                return Err(VmError::CallDepthExceeded {
                                    limit: self.limits.max_call_depth,
                                    scene: self
                                        .current
                                        .as_ref()
                                        .map_or_else(String::new, SceneKey::qualified),
                                });
                            }
                            self.call_stack.push(Frame {
                                scene: self.current.clone().unwrap_or(start_key.clone()),
                                pc: self.pc + 1,
                            });
                            self.state = RunState::AwaitingLoad;
                            self.stats.scene_changes += 1;
                            return Ok(Action::SceneChange {
                                file: Some(file),
                                target: scene,
                            });
                        }
                        Resolution::Missing => {
                            self.stats.unresolved_targets += 1;
                            return Err(VmError::TargetNotFound {
                                target: target.clone(),
                                scene: self
                                    .current
                                    .as_ref()
                                    .map_or_else(String::new, SceneKey::qualified),
                            });
                        }
                    }
                }

                Instr::Return => {
                    // 裸 `/`：弹帧还原；栈空 ⇒ 场景结束（docs/08 §3.3）
                    self.stats.returns += 1;
                    match self.call_stack.pop() {
                        Some(frame) => {
                            self.current = Some(frame.scene);
                            self.pc = frame.pc;
                        }
                        None => {
                            self.stats.returns_empty_stack += 1;
                            if let Some(action) = self.leave_program() {
                                return Ok(action);
                            }
                        }
                    }
                }

                Instr::Cmd(cmd) => {
                    if !from_inline {
                        self.pc += 1;
                    }
                    if let Some(action) = self.exec_command(&cmd)? {
                        return Ok(action);
                    }
                }

                Instr::Dialogue(block) => {
                    if !from_inline {
                        self.pc += 1;
                        if let Some(expanded) = expand_dialogue_inline(&block) {
                            self.pending_inline.extend(expanded);
                            continue;
                        }
                    }
                    self.stats.dialogues += 1;
                    self.stats.dialogue_lines += block.lines.len();
                    // `block.id` 是 `@` 与 `(` 之间的原文（`"0"` / `"1"` / …）。
                    // 全库只有三种形态（`docs/73`）：
                    //   `@1(` ×17717 / `@(ss` ×253（走 Choice，不经这里）/ `@0(` ×29。
                    // 按块类型分别计数，便于验证「29 次 `@0` 确实被我们看到了」
                    // —— 见 `stats` 的 `dialogue_by_kind`。
                    *self
                        .stats
                        .dialogue_by_kind
                        .entry(block.id.clone())
                        .or_default() += 1;
                    return Ok(Action::Dialogue {
                        speaker: self.speaker,
                        lines: block.lines,
                        kind: block.id,
                    });
                }

                Instr::Choice(block) => {
                    self.pc += 1;
                    self.stats.choices += 1;
                    let options = choice_options(&block);
                    self.stats.choice_options += options.len();
                    return Ok(Action::Choice { options });
                }

                Instr::Raw(text) => {
                    self.pc += 1;
                    self.stats.unknowns += 1;
                    return Ok(Action::Unknown {
                        name: text,
                        args: Vec::new(),
                    });
                }
            }
        }
    }

    /// 一直跑到 [`Action::Finished`] / 跨文件 / 场景末尾，返回**所有**动作。
    ///
    /// ⚠ **`\Exit(n)` 不会中断本循环** —— 它不终止脚本（`docs/78` §4）。
    ///
    /// 仅供测试与工具使用；游戏主循环应当自己驱动 [`Vm::step`]，
    /// 因为真实播放需要在每条动作上等用户输入。
    pub fn run(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        while out.len() < self.limits.max_actions {
            match self.step() {
                Ok(a) => {
                    // `\Exit(n)` **不**中断循环 —— 它只是脚本里的一条普通指令，
                    // 原版会继续执行同块的后续指令（`docs/78` §4）。
                    // 只有 `Finished`（真的没东西可跑了）和跨文件跳转才停。
                    let stop = a.is_finished() || matches!(a, Action::SceneChange { .. });
                    out.push(a);
                    if stop {
                        break;
                    }
                }
                Err(e) => {
                    // 出错了也要把现场记下来，不让调用方静默拿到半截结果
                    self.stats.errors += 1;
                    self.stats.last_error = Some(e.to_string());
                    break;
                }
            }
        }
        out
    }

    // ------------------------------------------------------------------
    // 内部：取指令 / 解析目标
    // ------------------------------------------------------------------

    fn peek_instr(&self) -> Option<&Instr> {
        let key = self.current.as_ref()?;
        self.scenes
            .get(key)?
            .program
            .code
            .get(self.pc)
            .map(|a| &a.instr)
    }

    /// 离开当前程序块（`}/` 执行期 / 裸 `/` 且栈空 / 掉出程序末尾）。
    ///
    /// 复刻 `sub_41EF20`（@ `0x41EF20`）：**读到下一行以 `ID` 开头为止**
    /// （常量 `aId` @ `0x4E23DC`），即「跳过当前场景，落到下一个场景」。
    /// `docs/08` §3.3 与 §8 都记了这一条。
    ///
    /// 返回 `Some(action)` 表示应当中断本次 [`Vm::step`]：
    ///
    /// - 调用栈**非空** ⇒ `}/` 在调用块里 = **返回**（`docs/08` §3.3 的
    ///   `case '/'` / `case '}'` 两支都在弹帧），不产生动作，继续执行；
    /// - 栈空且在**同一份脚本**里还有下一个场景 ⇒ 移到那个场景的起点，
    ///   不产生动作（引擎只是把行指针推到了下一个 `ID` 行）；
    /// - 栈空且本文件**没有**下一个场景 ⇒ [`Action::Finished`]（整份脚本结束）。
    fn leave_program(&mut self) -> Option<Action> {
        self.pending_inline.clear();
        // ① 调用块边界 = 返回
        if let Some(frame) = self.call_stack.pop() {
            self.stats.returns += 1;
            self.current = Some(frame.scene);
            self.pc = frame.pc;
            return None;
        }

        // ② 同一脚本里的下一个场景
        let Some(cur) = self.current.clone() else {
            self.state = RunState::Finished;
            return Some(Action::Finished);
        };
        let next = self
            .order
            .iter()
            .skip_while(|k| **k != cur)
            .nth(1)
            .filter(|k| k.script == cur.script)
            .cloned();
        match next {
            Some(key) => {
                self.stats.scene_advances += 1;
                self.current = Some(key);
                self.pc = 0;
                // ⚠ 新场景不等于「说话人重置」—— `\Speaker` 是引擎对象上的状态
                // （`docs/10` §4.3 的页记录里才带 SPEAKER），这里保持原样。
                None
            }
            None => {
                self.stats.program_end += 1;
                self.state = RunState::Finished;
                Some(Action::Finished)
            }
        }
    }

    /// 载入场景失败时给的可选项（尽量贴近请求，方便定位）。
    fn nearby_scene_ids(&self, requested: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        // `SMELL`: 先给前缀相近的，再给前几个兜底
        let stem: String = requested
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() && !c.is_ascii_digit())
            .collect();
        for k in &self.order {
            if !stem.is_empty() && k.scene.starts_with(&stem) && out.len() < 8 {
                out.push(k.qualified());
            }
        }
        for k in &self.order {
            if out.len() >= 8 {
                break;
            }
            let q = k.qualified();
            if !out.contains(&q) {
                out.push(q);
            }
        }
        out
    }

    /// 把「裸场景 ID」或「`脚本#场景`」解析成场景主键。
    fn resolve_scene(&self, id: &str) -> Option<SceneKey> {
        let id = id.trim();
        if id.is_empty() {
            return None;
        }
        // ① 带脚本 ID 的完整形式
        if let Some((script, scene)) = id.split_once('#') {
            let key = SceneKey {
                script: script.to_string(),
                scene: scene.to_string(),
            };
            if self.scenes.contains_key(&key) {
                return Some(key);
            }
            return None;
        }
        // ② 裸场景 ID：优先当前脚本，其次全局搜索（实测 ID 全局唯一）
        if let Some(cur) = &self.current {
            let key = SceneKey {
                script: cur.script.clone(),
                scene: id.to_string(),
            };
            if self.scenes.contains_key(&key) {
                return Some(key);
            }
        }
        for k in &self.order {
            if k.scene == id {
                return Some(k.clone());
            }
        }
        None
    }

    /// 解析一个跳转目标。
    fn resolve(&self, target: &str, section: Option<&str>) -> Resolution {
        let target = target.trim();

        // ① 标签（全局唯一，见模块文档）
        if let Some((key, pc)) = self.labels.get(target) {
            return Resolution::Local {
                scene: key.clone(),
                pc: *pc,
            };
        }
        // ② 目标就是场景 ID
        if let Some(key) = self.resolve_scene(target) {
            return Resolution::Local { scene: key, pc: 0 };
        }
        // ③ `XXXX->SEC`：先看 SEC 是不是场景 ID，**再**看它是不是标签
        if let Some(sec) = section {
            let sec = sec.trim();
            if let Some(key) = self.resolve_scene(sec) {
                return Resolution::Local { scene: key, pc: 0 };
            }
            // ⚠ 这里必须查标签，否则会漏掉 26 个真实跳转。
            // 例：`>1152->L1152001` 的目标是**文件 1152 里的标签**，
            // 不是场景 ID。漏了这一步会让 `Vm::add_script` 装了全部脚本
            // 之后仍然返回 `SceneChange`（开发期实测 20 次误报）。
            if let Some((key, pc)) = self.labels.get(sec) {
                return Resolution::Local {
                    scene: key.clone(),
                    pc: *pc,
                };
            }
            // ④ 前后都不是已装载的 ⇒ 需要装载 `XXXX.scn`（引擎的 strncpy(4)+".scn"）
            let file = target
                .chars()
                .take(4)
                .collect::<String>()
                .trim()
                .to_string();
            return Resolution::OtherFile {
                file,
                scene: sec.to_string(),
            };
        }
        // ⑤ 都没有（真实数据 0 例）
        Resolution::Missing
    }

    // ------------------------------------------------------------------
    // 内部：执行 `\` 指令
    // ------------------------------------------------------------------

    /// 执行一条 `\` 指令；返回 `Ok(Some(action))` 表示要中断本次 step。
    fn exec_command(&mut self, cmd: &scn_parser::ast::Command) -> Result<Option<Action>> {
        self.stats.commands += 1;
        *self
            .stats
            .command_names
            .entry(cmd.name.to_ascii_uppercase())
            .or_default() += 1;

        // 指令名大小写不敏感（引擎 `_strnicmp`，docs/07 §2）
        let name = cmd.name.to_ascii_uppercase();
        let args = &cmd.args;

        let action = match name.as_str() {
            // ---- 纯状态更新（不产生动作）----
            // handler `sub_4203F0` @ `0x4203F0` 走 `sub_41F410(1)` = `sub_41F370`
            // ⇒ `sub_41DEF0`，**认变量名**（`\Speaker(w001)` 原版有效）。
            "SPEAKER" => {
                self.speaker = self.resolve_arg(args, 0).map(|v| v as u32);
                return Ok(None);
            }
            // `\SelStart` 单看只是状态指令（置状态码 14，docs/08 §1.3），
            // 选项文本在紧随其后的 `@(ss` 块里，由 `Instr::Choice` 统一交出。
            "SELSTART" => return Ok(None),

            // `\GetRand(var, a, b)`（`sub_420060` @ `0x420060`）：
            // 读取目标变量名 + 两个整数 `a`, `b`，生成 `v = rand() % b`；
            // 若 `v < a` 则 `v += a`（保留原版怪癖），写入目标变量。
            "GETRAND" => {
                let var_name = arg_text(args, 0);
                let var_name = var_name.trim();
                // `sub_420060`: 第 2/3 参走 `sub_41F370` ⇒ 认变量名。
                if let (false, Some(a), Some(b)) = (
                    var_name.is_empty(),
                    self.resolve_arg(args, 1),
                    self.resolve_arg(args, 2),
                ) {
                    if b > 0 {
                        let mut v = (self.next_rand() % (b as u64)) as i64;
                        if v < a {
                            v += a;
                        }
                        self.set_var(var_name, v);
                    }
                }
                return Ok(None);
            }

            // `\RandJump(base, flg_base, count)`（`sub_4200F0` @ `0x4200F0`）：
            // 去掉 `base` 末尾 2 个字符作为前缀，从 `flg[flg_base .. flg_base + count]`
            // 中随机挑一个未置位的分支并置位，跳到 `:<prefix><pick+1:02>`；
            // 若全部已置位，则从 `1..=count` 中随机选一个跳转。
            "RANDJUMP" => {
                let base = arg_text(args, 0);
                let base = base.trim();
                let prefix = if base.len() >= 2 {
                    &base[..base.len() - 2]
                } else {
                    base
                };
                let flg_arg = arg_text(args, 1);
                let flg_arg = flg_arg.trim();
                let flag_base: usize = flg_arg
                    .strip_prefix("flg")
                    .or_else(|| flg_arg.strip_prefix("FLG"))
                    .or_else(|| flg_arg.get(3..))
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0);
                // `sub_4200F0`: 第 3 参走 `sub_41F370` ⇒ 认变量名。
                let count = self.resolve_arg(args, 2).unwrap_or(0);
                if count <= 0 {
                    return Ok(None);
                }
                let count = count as usize;
                let unvisited: Vec<usize> = (0..count)
                    .filter(|&i| self.var(&format!("flg{:04}", flag_base + i)) == 0)
                    .collect();
                let num = if !unvisited.is_empty() {
                    let pick = unvisited[(self.next_rand() as usize) % unvisited.len()];
                    self.set_var(&format!("flg{:04}", flag_base + pick), 1);
                    pick + 1
                } else {
                    ((self.next_rand() as usize) % count) + 1
                };
                let target_label = format!("{prefix}{num:02}");
                match self.resolve(&target_label, None) {
                    Resolution::Local { scene, pc } => {
                        self.pending_inline.clear();
                        self.current = Some(scene);
                        self.pc = pc;
                        return Ok(None);
                    }
                    Resolution::OtherFile { file, scene } => {
                        self.pending_inline.clear();
                        self.state = RunState::AwaitingLoad;
                        self.stats.scene_changes += 1;
                        return Ok(Some(Action::SceneChange {
                            file: Some(file),
                            target: scene,
                        }));
                    }
                    Resolution::Missing => {
                        self.stats.unresolved_targets += 1;
                        return Err(VmError::TargetNotFound {
                            target: target_label,
                            scene: self
                                .current
                                .as_ref()
                                .map_or_else(String::new, SceneKey::qualified),
                        });
                    }
                }
            }

            // ---- 有专用动作 ----
            // `\Face(a,b,c,d)`：只有 a 是 MINIFACE 编号（docs/10 §6.1）
            // handler `sub_4206F0` @ `0x4206F0` 走 `sub_41F410(4)` ⇒ 认变量名。
            "FACE" => Action::ShowFace {
                // arg1 → MINIFACE（小头像）；arg2/3/4 → FACE 三槽（大立绘）。
                // 两个段不能混查，实测跨段错配 0 个（`docs/33` §3.3）。
                id: self.resolve_arg(args, 0).unwrap_or(0) as u32,
                slots: [
                    self.resolve_arg(args, 1).unwrap_or(0) as u32,
                    self.resolve_arg(args, 2).unwrap_or(0) as u32,
                    self.resolve_arg(args, 3).unwrap_or(0) as u32,
                ],
            },
            // `\Bgm(a,b,c,d,e)`：第 2 个实参是 `BGM_Axx.wav` 的编号（docs/04 §7.3）
            // `\Bgm(a,b,c,d,e)` = 3 int + 2 float（`docs/64` §2.14，机器码逐项证实）。
            //
            // 参数编号 0-based：
            //   arg0 = 开关（0 → 查询/停播分支，非 0 → 正常播）
            //   arg1 = BGM 编号
            //   arg2 = 音量系数（传给 sub_41FB00 的通道 3）
            //   arg3 = 淡入秒数（float）
            //   arg4 = 淡出秒数（float）
            "BGM" => Action::PlayBgm {
                // arg0：`0041F8BD cmp [ebx+0x2E3C], ebp` —— 等于 0 走 sub_403520
                // （内部 CDS::IsPlaying），即查询/停播。非 0 才继续播。
                // `sub_41F740` 的前 3 个参数走 `sub_41F370` ⇒ 认变量名。
                enabled: self.resolve_arg(args, 0).unwrap_or(0) != 0,
                id: self.resolve_arg(args, 1).unwrap_or(0) as u32,
                // arg2：音量系数。实测全是 3，引擎传给 sub_41FB00(this, arg2, 3)。
                volume: self.resolve_arg(args, 2).unwrap_or(0) as i32,
                // 第 4/5 参是**浮点秒**的淡入/淡出时长。
                // 依据：`0x41F350` 内部调 `0x495948`（atof），
                // 且 `0x41F7F9` / `0x41F84C` 两次调它 —— 见 `docs/60` §三 H5。
                // ⚠ 这两参**不认变量名**（`atof("w001") == 0.0`），故仍用字面量版。
                fade_in_x10: arg_float_x10(args, 3),
                fade_out_x10: arg_float_x10(args, 4),
            },
            // `\Voice(name,n)`：第 1 个实参是文件名基名（docs/04 §7.3）
            // `sub_41FBE0`：先 `sub_41F2D0` 取 TOKEN（文件名），
            // 再 `sub_41F410(1)` 取第 2 参 ⇒ 第 2 参认变量名。
            "VOICE" => Action::PlayVoice {
                name: arg_text(args, 0),
                arg2: self.resolve_arg(args, 1),
            },
            // `\Se(slot, a, b, id)`：4 个参数。
            //
            // 实测伪 C（`sub_41FD10` @ `0x41FD10`，见 `docs/50`、`docs/122`）：
            //   - arg1 = **槽号 1..7**，越界整体跳过（`if (v3 && v3 <= 7)`），
            //     不是钳位 —— 所以不能想当然夹到边界
            //   - arg2 = 音量档位 / 闸门：`if (*(DWORD*)(this + 11840))` 非 0 才播，
            //     否则只清槽；音量 = `sub_41FB00(level, 1)`（档位表 `dword_4D44D8`）
            //   - arg3 = looping：`*(DWORD*)(this + 11844) == 1` 才 `PlayWave(..., 1, 0)`
            //   - arg4 = 音效号，类型是 **16 位 WORD**（`*(WORD*)(this+4*(3n+201))`）
            //
            // 这里**不再**回退到 arg1：arg1 是槽号，把它当音效号会放错声音，
            // 而且会掩盖「参数不足」这个真实错误。
            // `sub_41FD10` 的 4 个参数全走 `sub_41F370` ⇒ 认变量名。
            "SE" => Action::PlaySe {
                slot: self.resolve_arg(args, 0).unwrap_or(0) as u8,
                id: self.resolve_arg(args, 3).unwrap_or(0) as u32,
                gate: self.resolve_arg(args, 1).unwrap_or(1) as i32,
                looping: self.resolve_arg(args, 2).unwrap_or(0) != 0,
            },
            // `\SeStateChg(slot)`：1 个参数，**只清「正在播」标志，不停止声波**。
            //
            // 伪 C（`sub_4209D0` @ `0x4209D0`）：
            //   if (n && n <= 7) this[3*n + 203] = 0;
            //
            // 那个标志正是 `\Se` 播放成功后写的 `1`（`this+4*(3n-3)+824`，
            // 与 `this[3n+203]` 同址）。原版**不调用** `CDS::StopWave`，
            // 所以这里也不能停 —— 真去停会比原版激进，见 `docs/50` §二末尾。
            // `sub_4209D0` 走 `sub_41F370` ⇒ 认变量名。
            "SESTATECHG" => Action::SeStateChg {
                slot: self.resolve_arg(args, 0).unwrap_or(0) as u8,
            },
            // `\Wait(t)`：秒 → 毫秒（docs/08 §1.3 / docs/10 §3.6）
            //
            // ⚠ 这里**故意**用字面量版 [`wait_ms`]：原版 `sub_41F5E0` 走的是
            // `sub_41F350`（`atof` @ `0x41F353`），**不查变量区**。
            // 机器码证据：`0x41F35E push esi / 0x41F35F call sub_495948`，
            // 而 `sub_495948` 就是 CRT `atof`（内部 `sub_496050` = strlen、
            // `sub_49AAE3` = 解析），`atof("w001") == 0.0`。
            // 所以 `\Wait(w001)` 在原版是**等 0 秒**，不是等 `w001` 毫秒。
            // 照实复刻，不「顺手修正」成变量解析。
            "WAIT" => Action::Wait { ms: wait_ms(args) },

            // ---- 画面变换指令（`docs/48abc` §1）----
            //
            // 这一组**全部**是「演出」指令，参数一律按脚本原值转写，
            // 钳制/颜色表/坐标换算都留给表现层 —— 与 `\Face` 不做渲染决定
            // 是同一条边界。
            //
            // `\SceneChg(过渡种类, BG号, BG X, BG Y, 立绘槽0..2)`，7 个 int。
            //
            // 实测 1306 次：arg0 只有 1(415)/3(891)；arg2/arg3 恒 0；
            // arg4..arg6 只有 23 次带非零值。**全 0 的立绘槽是「清空」**
            // （机器码证据见 `Action::SceneChg::slots` 的注释），照原样交出去。
            "SCENECHG" => Action::SceneChg {
                transition: self.resolve_arg(args, 0).unwrap_or(0) as i32,
                bg: self.resolve_arg(args, 1).unwrap_or(0) as i32,
                x: self.resolve_arg(args, 2).unwrap_or(0) as i32,
                y: self.resolve_arg(args, 3).unwrap_or(0) as i32,
                slots: [
                    self.resolve_arg(args, 4).unwrap_or(0) as i32,
                    self.resolve_arg(args, 5).unwrap_or(0) as i32,
                    self.resolve_arg(args, 6).unwrap_or(0) as i32,
                ],
            },
            // `\gFade(方向, 颜色, atof秒)`，3 个参数。
            //
            // 时长换算：`秒 × 1000`（推导见 `Action::GFade::ms` 的注释：
            // handler ×10 → 引擎 ×100/×20×5，串起来正好 1000）。
            //
            // ⚠ **`fade_in` 的判据：机器码只认 0 与 1**。反汇编
            // `0x420B05 cmp eax, 0` / `0x420B15 cmp eax, 1` / `jne 0x420E0E`
            // ⇒ 第 1 参**只允许 0 或 1**；其它值是**解析失败**，不是「淡入」。
            // （旧注释写成「任何非 0 值都走淡入分支」，与机器码不符。）
            // 这里仍按 `!= 0` 取值，是为了不在没有任何语料样本的情况下改行为：
            // 全库实测只出现 0 与 1，所以两种写法在现有数据上等价；
            // 真出现 `\gFade(2,…)` 时按原版应当是失败而非淡入，届时按上面
            // 的地址补一条解析失败分支。
            // `sub_41F520` 前 2 参走 `sub_41F370`（认变量名），第 3 参走
            // `sub_41F350`（`atof`，**不认**变量名）。
            "GFADE" => Action::GFade {
                fade_in: self.resolve_arg(args, 0).unwrap_or(0) != 0,
                color: self.resolve_arg(args, 1).unwrap_or(0) as i32,
                ms: arg_secs_ms(args, 2),
            },
            // `\gCut(档位)`，**只有 1 个参数**（handler `sub_41F5A0` → `sub_41F410(this, 1)`）。
            //
            // 原值照留：`1` = 显示名条，`0`/`2` 在全部已知读取点上等价，
            // 但没有任何 `== 2` 分支这件事是「没找到」而不是「不存在」。
            "GCUT" => Action::GCut {
                mode: self.resolve_arg(args, 0).unwrap_or(0) as i32,
            },
            // `\gFlash(颜色, 次数, arg2)`，3 个 int。
            //
            // `arg2` 原版**无消费点**（`docs/48abc` §1.4），但仍交出去：
            // 丢掉它会让「脚本写了什么」永久丢失，而这个 crate 的契约是
            // 「不丢信息」。
            // `sub_41F4C0` 走 `sub_41F410(3)` ⇒ 3 个参数都认变量名。
            "GFLASH" => Action::GFlash {
                color: self.resolve_arg(args, 0).unwrap_or(0) as i32,
                count: self.resolve_arg(args, 1).unwrap_or(0) as i32,
                arg2: self.resolve_arg(args, 2),
            },
            // `\gShakeStart(振幅X, 振幅Y, 周期, atof秒)`：前 3 个 int + 第 4 个 double。
            //
            // 第 4 参是**唯一**用 `sub_41F350`（`atof`）的参数，handler 存
            // `int(atof × 10)`；原版没有消费点（`docs/48abc` §1.5），
            // 这里按同一个整数交出去。
            // `sub_41F4D0`：前 3 参 `sub_41F370`（认变量名），第 4 参 `sub_41F350`。
            "GSHAKESTART" => Action::GShakeStart {
                amp_x: self.resolve_arg(args, 0).unwrap_or(0) as i32,
                amp_y: self.resolve_arg(args, 1).unwrap_or(0) as i32,
                period: self.resolve_arg(args, 2).unwrap_or(0) as i32,
                arg3_x10: arg_float_x10(args, 3),
            },
            // `\gShakeOff()`：**0 个参数，连 handler 都没有**
            // （`sub_420A00` 的 `case 3: return 4;` 不解析任何东西）。
            // 所以这里也不读 args —— 脚本万一写了参数，原版同样无视。
            "GSHAKEOFF" => Action::GShakeOff,
            // `\Exit(n)`：**不终止脚本**，`n` 原样交出。
            //
            // # 为什么不再置 `RunState::Finished`
            //
            // 旧实现写的是 `docs/08` §1.3 的「脚本结束（状态码 15）」，
            // 把动作类型码 15 当成了「脚本到此为止」。`docs/78` 用机器码证明
            // 那是误读：
            //
            // - 一级 handler `sub_420460` 跑完就正常返回，没有 halt；
            // - 二级 `0x4278CF` 只是停 BGM/Se 并把 `[adv+0x130]` 置 15；
            // - `AdvScene::Update` 的 case 15（`0x42363F`）读完 `n` 选一个
            //   director 类型写进 `[save+0x31C]`，然后 `inc [adv+0x134]`；
            // - case 的出口 `0x4235D5` 是普通每帧收尾：
            //   `CGMan::UpdateObjects` + `ret 4`，**没有任何 halt**。
            //
            // 数据侧：全库 107 处 `\exit(`，**21 处**在同块内后面还有指令。
            // `gadat001.pak#150` 是最典型的 —— `\exit(5)` 之后还有整段片尾
            // （`\SceneChg(3,5,...)` + `@1(... 3周目 ...)`）。置 `Finished`
            // 会把那一段**整块吞掉**，这是可感知的行为错误。
            //
            // 所以这里只产出动作，让脚本继续跑到 `}` 再走正常流程。
            "EXIT" => {
                let n = exit_arg_u8(self, args);
                // 原版 `sub_420460` 无条件置本场景已 Exit 闩锁 `this+946 = 1`。
                self.exit_latched = true;
                // ★ 原版 `sub_420460` 同时**释放整个调用帧栈**并把深度清零：
                //
                // ```asm
                // 0042049F  mov  eax, [ebp+0xAFC]      ; 帧数组基址
                // 004204AA  cmp  eax, edi / je 0x4204C3 ; edi == 0
                // 004204AF  push eax / call 0x403300   ; ← free(帧数组)
                // 004204B7  mov  [ebp+0xAFC], edi      ; 帧数组指针 = NULL
                // 004204BD  mov  [ebp+0xB00], edi      ; ★ 深度 = 0
                // ```
                //
                // 也就是说 `\exit` 之后**不再有调用者**：脚本后续就算再写一个
                // `}/`，原版也只会走 `sub_41EF20`（落到下一个 `ID` 行），
                // 而**不会**弹回外层调用点。
                //
                // ⚠ 不在这里清栈的后果：`<9999->IDS2100` 之类的跨文件调用
                // 一旦落到 `\exit`，那个「陈旧帧」会被后续 `}/` 弹出来，
                // 把控制流带回**已经离开的**脚本 —— 正是任务书里说的
                // 「把陈旧 frame 弹回 0110」。
                self.call_stack.clear();
                // `docs/30` §2.4 / §7：仅 `n == 4` 时读取 `w004` / `w005` 写结局旗标。
                if n == 4 {
                    match self.var("w004") {
                        1 => self.ending_flags_3c |= 0x02,
                        2 => self.ending_flags_3c |= 0x04,
                        3 => self.ending_flags_3c |= 0x08,
                        4 => self.ending_flags_3c |= 0x10,
                        5 => self.ending_flags_3c |= 0x20,
                        _ => {}
                    }
                    if self.var("w005") != 0 {
                        self.ending_flags_38 |= 0x02;
                    }
                }
                Action::Exit { n }
            }

            // ---- 其余有专用动作的真实指令 ----
            // `\bMove(a,b,c)` = `sub_41F4C0` ⇒ `sub_41F410(3)`，3 参全认变量名。
            "BMOVE" => Action::BMove {
                args: [
                    self.resolve_arg(args, 0).unwrap_or(0) as i32,
                    self.resolve_arg(args, 1).unwrap_or(0) as i32,
                    self.resolve_arg(args, 2).unwrap_or(0) as i32,
                ],
            },
            // `sub_41F650` 走 `sub_41F370` ⇒ 认变量名。
            "FONTCOLOR" => Action::FontColor {
                color: self.resolve_arg(args, 0).unwrap_or(0) as i32,
            },
            // `sub_41F710` 走 `sub_41F410(1)` ⇒ 认变量名。
            "FONTSIZE" => Action::FontSize {
                size: self.resolve_arg(args, 0).unwrap_or(0) as i32,
            },
            "SAVELABEL" => Action::SaveLabel {
                label: arg_text(args, 0),
            },
            // `sub_41F5A0` 走 `sub_41F410(1)` ⇒ 认变量名。
            "ITEMWIN" => Action::ItemWin {
                value: self.resolve_arg(args, 0).unwrap_or(0) as i32,
            },
            "TIMESET" => Action::TimeSet {
                time: arg_text(args, 0),
            },
            "TIMEADD" => Action::TimeAdd {
                delta: arg_text(args, 0),
            },
            "PARAMWIN" => Action::ParamWin,
            // `\CalcForm(n)`：**有副作用**，不是空转。
            //
            // # 原版证据
            //
            // 一级 `sub_420280` @ `0x420280`（`case 9` @ `0x420B99`，
            // 调用点 `0x420B9B call sub_420280`）：
            // ```asm
            // 0041F410  push 1 / call sub_41F370     ; 取 1 个整数参数（认变量名）
            // 00420296  mov  [esi+0B08h], eax        ; ← 写全角数字开关
            // ```
            // 一级结尾 `xor eax,eax` ⇒ 返回 **status 0**；二级 `sub_427660`
            // 对 0 走 `lea eax,[esi-1]; cmp eax,0x62; ja default`
            // （`0-1 = 0xFFFF_FFFF` 无符号远大于 `0x62`）⇒ 默认槽 24 = 空操作。
            // 所以 `\CalcForm` 的**唯一**效果就是 `[+0x0B08]` 这一次写。
            //
            // 读者：`sub_421240` @ `0x42129B` 的 `mov eax,[esi+0B08h]` ——
            // 它负责把对白里的 `%d` 展开成数字，`[+0x0B08] != 0` 时改用
            // 全角数字表（`0x4E30D0`），否则用半角。所以玩家**看得见**差别。
            //
            // Rust 侧只记录状态（[`Vm::calc_form`]），不替上层决定排版。
            "CALCFORM" => {
                self.calc_form = self.resolve_arg(args, 0).unwrap_or(0) != 0;
                return Ok(None);
            }
            // `\FontClear`：一级 `case 34` @ `0x420DB3` 不是**纯**空转，
            // 但它的二级效果在本移植里**观测不到**，理由如下（逐条机器码）。
            //
            // 一级确实直接 `mov eax,0x1A; retn`（不解析参数）。
            // 二级 status 26 → slot 22 @ `0x4276DD`：
            // ```asm
            // 004276DD  mov  dl, [ebp+25CDh]     ; ← 参数取自该标志**自身**
            // 004276E5  push edx / call sub_425370
            // ```
            // `sub_425370` @ `0x425370` 第一句就是 `[+0x25CD] = arg`，
            // 于是 `\FontClear` 把标志**写回它自己**（值不变），
            // 再按该标志 `CGMan::SetFont` + `ResetText`（×4 或 ×17）。
            //
            // 所以它的净效果是「用**当前**字体状态重刷文字层」，**幂等**。
            // `+0x25CD` 唯一的外部写者是二级 slot 5 @ `0x427719`
            // （`\gFade` 淡入分支置 0），本移植由 `Action::GFade` 交给表现层。
            //
            // 本 crate 不缓存字体对象、也不持有文字层（契约同 `\FontColor`
            // 只交 `color` 不决定渲染），因此「重刷」没有可观测对应物：
            // 重刷前后字体与文本完全相同。**不新增变体**，如实记进 `Other`，
            // 并在 `docs` 侧留下这条判定（新增 `Action` 变体需要
            // `apps/desktop/src/adv_driver.rs:1088` 的穷尽 `match` 补一支，
            // 那不在本次改动范围内 —— 已在交付说明里报给 lead）。

            // `\SelNum`：一级 `sub_4202B0` @ `0x4202B0` 全文就是
            // `mov eax,1; retn`（6 字节，**不解析参数、不写任何状态**），
            // 二级 status 12 直接 `mov eax,1; ret`（槽位 24 = 默认空转）。
            // 所以它**真的**是空转 —— Rust 不实现是正确的，不需要改动。
            // 不写专用分支：它落到下面的 `_ if is_known_command` 兜底，
            // 结果同样是 `Action::Other`，加分支只是重复。
            "TIMECHECK" => Action::TimeCheck {
                time: arg_text(args, 0),
                var: args.get(1).map(arg_raw),
            },
            // `sub_41F5A0` 走 `sub_41F410(1)` ⇒ 认变量名。
            "CHAPTER" => Action::Chapter {
                chapter: self.resolve_arg(args, 0).unwrap_or(0) as i32,
            },
            // `sub_41F5A0` 走 `sub_41F410(1)` ⇒ 认变量名。
            "SAVEENABLE" => Action::SaveEnable {
                value: self.resolve_arg(args, 0).unwrap_or(0) as i32,
            },

            // ---- 已知但无专用动作：记进 Other，信息一点不丢 ----
            _ if is_known_command(&name) => {
                self.stats.others += 1;
                Action::Other {
                    name,
                    args: args.iter().map(arg_raw).collect(),
                }
            }

            // ---- 完全不在 37 条指令表里：Unknown（记录，不 panic）----
            _ => {
                self.stats.unknowns += 1;
                Action::Unknown {
                    name: cmd.name.clone(),
                    args: args.iter().map(arg_raw).collect(),
                }
            }
        };
        Ok(Some(action))
    }
}

/// 目标解析结果。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Resolution {
    /// 已装载的场景内可达。
    Local {
        /// 目标场景。
        scene: SceneKey,
        /// 目标 `pc`。
        pc: usize,
    },
    /// 需要装载另一份 `.scn`。
    OtherFile {
        /// `XXXX->` 的前缀（引擎拼 `XXXX.scn`）；无前缀时为空串。
        file: String,
        /// `->` 之后��键。
        scene: String,
    },
    /// 解析不到。
    Missing,
}

// ----------------------------------------------------------------------
// 指令名表
// ----------------------------------------------------------------------

/// `docs/08` §1.3 的 **37 项**指令表（规范化成大写、去掉反斜杠与 `(`）。
///
/// 索引 7 是裸 `\` —— 它在本 crate 里永远不会从 `Stmt::Command` 来
/// （解析器把 `\` + 非 ASCII 的行落进 `Stmt::Raw`），所以表里不需要它。
pub const KNOWN_COMMANDS: &[&str] = &[
    "SCENECHG",
    "GFLASH",
    "GSHAKESTART",
    "GSHAKEOFF",
    "GFADE",
    "BMOVE",
    "GCUT",
    "WAIT",
    "CALCFORM",
    "SELNUM",
    "SELSTART",
    "FONTCOLOR",
    "FONTSIZE",
    "BGM",
    "VOICE",
    "SE",
    "MOVIE",
    "SAVELABEL",
    "GETRAND",
    "RANDJUMP",
    "SPEAKER",
    "EXIT",
    "ITEMWIN",
    "FACE",
    "TIMESET",
    "TIMEADD",
    "ICATCH",
    "PARAMWIN",
    "TIMECHECK",
    "RATSHOW",
    "RATWAIT",
    "RATCLEAR",
    "CHAPTER",
    "FONTCLEAR",
    "SAVEENABLE",
    "SESTATECHG",
];

/// 是不是 `docs/08` 里的已知指令（大小写不敏感）。
pub fn is_known_command(name: &str) -> bool {
    KNOWN_COMMANDS.iter().any(|k| k.eq_ignore_ascii_case(name))
}

// ----------------------------------------------------------------------
// 实参取值
// ----------------------------------------------------------------------

/// `\Exit(n)` 的 `n`（**字面量**版，见 [`Vm::resolve_arg`]）。
///
/// `sub_420460` 走 `sub_41F370` ⇒ 原版**认变量名**，所以调用点用的是
/// [`Vm::resolve_arg`] 而不是这个函数；这里保留字面量版供
/// [`Vm::resolve_arg`] 内部与测试使用。
/// # 为什么是 `u8` 而不是 `i64`
///
/// `docs/78` §3 实测全库 107 处 `\exit(`，参数只有 `1/2/4/5` 四个值
/// （`1`×26、`2`×25、`4`×2、`5`×54），全部落在 `0..=255`。
/// `docs/78` §1.2 的跳转表 `0x4237A0` 只覆盖 `n ∈ 1..=5`，更大的值走默认分支。
///
/// # 为什么**不做归一化**
///
/// 原版把 `n` 直接当跳转表下标用（`0x42364C` 读 `[adv+0x214]`，
/// `dec` 后 `cmp eax,4`，`ja` 走默认）。`n==0` 和 `n>5` 都落到同一个
/// 默认分支（director type 1），但**它们是不同的输入**。
/// 我们如实保留原值，让上层能区分「脚本写了 3」和「脚本写了 99」，
/// 不替原版把两者抹平成同一个数。
///
/// # 兜底值 0
///
/// [`Vm::resolve_arg`] 对既不是字面量、也不是 `w###`/`flg`/`b2`/`b4`/`b8`
/// 的实参返回 `None`，此时取 `0`。
/// 这与原版「`[adv+0x214]` 未赋值 ⇒ 初值 0 ⇒ 走默认分支」一致，
/// 所以这个兜底不是发明，是复刻。
fn exit_arg_u8(vm: &Vm, args: &[Arg]) -> u8 {
    vm.resolve_arg(args, 0)
        .map_or(0, |v| v.clamp(0, u8::MAX as i64) as u8)
}

/// 取第 `idx` 个实参的整数。非数值实参返回 `None`（**不猜**）。
///
/// ⚠ 这是**字面量**版本：不查变量。只有原版走 `sub_41F350`（`atof`）的
/// 那几个参数位才该用它 —— `atof("w001")` 返回 `0.0`，原版那里**确实**
/// 不认变量名（见 [`Vm::resolve_arg`] 的对照表）。
fn arg_int(args: &[Arg], idx: usize) -> Option<i64> {
    match args.get(idx)? {
        Arg::Int { value, .. } => Some(*value),
        Arg::Float { value, .. } => Some(*value as i64),
        _ => None,
    }
}

/// 取第 `idx` 个实参**按秒解析后再 ×10**（`int(atof(x) * 10)`）。
///
/// 这是原版 handler `sub_41F350` 的等价物：它做 `atof(this+2296)`，
/// 调用方再 `(__int64)(v3 * 10.0)` —— 也就是 0.1 秒为单位的整数。
///
/// # 为什么原版要用 ×10 的整数
///
/// 引擎的参数槽是 `int`，而脚本写的是浮点秒。×10 之后 `0.1` → `1`、
/// `0.5` → `5`、`3.0` → `30`，0.1 秒的粒度足够这些演出用，又不用改槽类型。
///
/// # 非数字实参 ⇒ `Some(0)`，不是 `None`
///
/// 原版这里就是 `atof`：`atof("w001") == 0.0`、`atof("乱写") == 0.0`，
/// 存进槽里是**实打实的 0**。所以「实参存在但不是数字」如实算 0。
/// 只有**参数位本身就缺失**（`args.get(idx)` 是 `None`）才返回 `None`
/// —— 那是 Rust 侧能表达、原版表达不了的信息（原版会读到一个空缓冲区、
/// 同样得到 `atof("") == 0.0`，但「脚本没写这一位」与「写了个非数字」
/// 对排查数据问题有区别，保住它不损失保真度）。
fn arg_float_x10(args: &[Arg], idx: usize) -> Option<i64> {
    let secs = match args.get(idx)? {
        Arg::Float { value, .. } => *value,
        Arg::Int { value, .. } => *value as f64,
        // 非数字 ⇒ `atof` 语义的 0.0
        _ => 0.0,
    };
    if !secs.is_finite() {
        return Some(0);
    }
    Some((secs * 10.0) as i64)
}

impl Vm {
    /// 取第 `idx` 个**数值**实参，复刻原版 `sub_41DEF0` 的取值优先级。
    ///
    /// # 原版证据（`sub_41DEF0` @ `0x41DEF0`）
    ///
    /// 所有「一级参数」的整数都从这一支读（`sub_41F370` = `sub_41F2D0`
    /// 切词 + `sub_41DEF0` 求值）。判定顺序是**严格自上而下**的：
    ///
    /// ```text
    /// 0x41DEF5  v4 = *a2
    /// 0x41DEF7  if ('0' <= v4 && v4 <= '9') || v4 == '-'
    /// 0x41DEFD      return atoi(a2)            ; ① 字面量优先
    /// 0x41DF02  if (!_strnicmp(a2, "flg", 3))  ; 0x4E2F48 = "flg"
    /// 0x41DF17      return sub_41DBD0(atoi(a2+3))      ; 位图取 1 位
    /// 0x41DF21  if (!_strnicmp(a2, "b2", 2))   ; 0x4E2F44 = "b2"
    /// 0x41DF36      return sub_41DCD0(2, atoi(a2+2))   ; 2 位字段
    /// 0x41DF40  if (!_strnicmp(a2, "b4", 2))   ; 0x4E2F40 = "b4"
    /// 0x41DF55      return sub_41DCD0(4, atoi(a2+2))   ; 4 位字段
    /// 0x41DF5F  if (!_strnicmp(a2, "b8", 2))   ; 0x4E2F3C = "b8"
    /// 0x41DF74      return sub_41DCD0(8, atoi(a2+2))   ; 8 位字段
    /// 0x41DF7E  if (*a2 == 'w' && 其后恰好 3 位数字)
    /// 0x41DF9F      return 变量区[atoi(a2+1)]       ; ② 变量名
    /// 0x41E0xx  return -4096                        ; ③ 其它 → 错误
    /// ```
    ///
    /// `flg` / `b2` / `b4` / `b8` 走 `sub_41DBD0` / `sub_41DCD0`（位域读），
    /// `w` 走 `sub_41E490`/`sub_41DEF0` 共用的大 switch（`w004`..`w118`）。
    ///
    /// # 字符串比较是大小写不敏感
    ///
    /// `sub_4A0960` @ `0x4A0960` 就是 CRT 的 `_strnicmp`
    /// （`0x4A0983 mov bh,'A' / 0x4A0985 mov bl,'Z' / 0x4A0987 mov dh,' '`，
    /// 典型的大小写折叠循环），所以 `FLG`/`Flg` 原版也认。
    ///
    /// # 返回值语义
    ///
    /// 原版区分三档：正常值 / `-4096`（`0xFFFFF000`，参数格式错）/
    /// 写错误提示后的 `0`。**本移植只保留「成功」与 `None` 两档** ——
    /// 原版的 `-4096` 是让上层中止本次指令，而 `0` 是静默当 0，
    /// 两者对「脚本还能不能往下跑」的影响不同，但我们这一层已经把
    /// 指令解析完、且 Rust 侧的调用点全都按 `unwrap_or(0)` 处理，
    /// 所以这里如实返回 `None` 表达「原版此处会报错」，由调用点决定
    /// 兜底值。**不猜**：不认识的词不当 0。
    ///
    /// # 与 [`arg_int`] 的分工
    ///
    /// [`arg_int`] 是**字面量**版，只该用于原版走 `atof` 的参数位
    /// （`\Wait`、`\gFade` 的秒、`\gShakeStart` 的第 4 参、`\Bgm` 的
    /// 后两个浮点）；那里 `atof("w001") == 0.0`，原版**不认**变量名。
    fn resolve_arg(&self, args: &[Arg], idx: usize) -> Option<i64> {
        // ① 字面量优先（原版第一条分支就是它，先于所有变量名判定）
        if let Some(v) = arg_int(args, idx) {
            return Some(v);
        }
        let raw = arg_text(args, idx);
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        self.resolve_var_word(s)
    }

    /// `sub_41DEF0` 的「② 变量名」一支：只认 `flg` / `b2` / `b4` / `b8` / `w###`。
    ///
    /// 大小写不敏感（原版用 `_strnicmp`）。除此之外一律 `None`。
    ///
    /// # 关于大小写
    ///
    /// 原版的变量区是**按下标**存的（`w004` ⇒ `this[12448 + 16]`，
    /// `flg0007` ⇒ 第 0 字节的第 7 位），所以 `W004` / `FLG0007` 与
    /// 小写写法指向**同一个存储位**，天然大小写不敏感。
    ///
    /// 本移植的变量表是 `HashMap<String, i64>`、以**名字**为键，
    /// 所以大小写会分裂成两个键。这里先查规范名（全小写），
    /// 查不到再退回**脚本原样的写法** —— 这样
    /// 「`FLG0007 = 1` 之后读 `FLG0007`」这种自洽写法能拿到 1，
    /// 与原版一致。真实数据里 7893 个变量 token **全是小写**
    /// （实测 `distinct uppercase: 0`），所以这条回退只是防御。
    ///
    /// ⚠ 残留差异：`FLG0007 = 1` 之后读 `flg0007`（跨大小写）只有 Rust 会读到 0。
    /// 原版两者同址。真实数据不存在这种写法，故不为此改变量表键策略。
    fn resolve_var_word(&self, s: &str) -> Option<i64> {
        let lower = s.to_ascii_lowercase();
        // flgNNNN：位图取 1 位（`sub_41DBD0` @ `0x41DBD0`）
        if let Some(rest) = lower.strip_prefix("flg") {
            // 原版 `atoi(a2 + 3)` 不做严格校验，但这里要求是纯数字才认，
            // 免得把 `flgXXX` 这类非变量词当 0 号 flag。
            let idx: usize = rest.parse().ok()?;
            return Some(self.var_canonical(&format!("flg{idx:04}"), s) & 1);
        }
        // b2/b4/b8：位域取 N 位（`sub_41DCD0` @ `0x41DCD0`）
        for (prefix, bits) in [("b2", 2u32), ("b4", 4), ("b8", 8)] {
            if let Some(rest) = lower.strip_prefix(prefix) {
                let idx: usize = rest.parse().ok()?;
                let mask = (1i64 << bits) - 1;
                return Some(self.var_canonical(&format!("{prefix}{idx:03}"), s) & mask);
            }
        }
        // wNNN：3 位数字（原版要求**恰好** 3 位，`0x41DF9F` 的 `cmp v11,3`）
        if lower.starts_with('w') && lower.len() == 4 {
            let digits = &lower[1..];
            if digits.bytes().all(|b| b.is_ascii_digit()) {
                // 原版 `sub_41DEF0` 在变量区之前特判 96/97（`0x41E0E3..0x41E173`）。
                if lower == "w096" {
                    return Some(i64::from(self.read_clock[2]) + 60 * i64::from(self.read_clock[1]));
                }
                if lower == "w097" {
                    return Some(i64::from(self.read_clock[0]));
                }
                return Some(self.var_canonical(&format!("w{digits}"), s));
            }
        }
        None
    }

    /// 按规范名取值；规范名没被赋过值时退回脚本原样写法。
    ///
    /// 见 [`Vm::resolve_var_word`] 的「关于大小写」。
    fn var_canonical(&self, canonical: &str, as_written: &str) -> i64 {
        self.vars
            .get(canonical)
            .or_else(|| self.vars.get(as_written))
            .copied()
            .unwrap_or(0)
    }
}

/// 取第 `idx` 个实参的**原文**（保留前导零，如 `020`）。
fn arg_text(args: &[Arg], idx: usize) -> String {
    args.get(idx).map(arg_raw).unwrap_or_default()
}

/// 实参原文。
fn arg_raw(a: &Arg) -> String {
    match a {
        Arg::Int { text, .. } | Arg::Float { text, .. } | Arg::Time(text) => text.clone(),
        Arg::Word(w) => w.clone(),
        Arg::Raw(s) => s.clone(),
    }
}

/// `\Wait(t)` 的毫秒数。
///
/// `docs/08` §1.3 记参数按 `atof` 当**秒**解析；`docs/10` §3.6 确认用
/// `GetTickCount` 记账、Ctrl 可跳过。实测 784 次里 783 次是 float
/// （`1.0` / `0.3` / `0.6`…），1 次是 int。
fn wait_ms(args: &[Arg]) -> u32 {
    let secs = match args.first() {
        Some(Arg::Float { value, .. }) => *value,
        Some(Arg::Int { value, .. }) => *value as f64,
        _ => return 0,
    };
    if !secs.is_finite() || secs <= 0.0 {
        return 0;
    }
    // 上限 1 小时：防止坏数据把上层卡死
    ((secs * 1000.0).round() as u64).min(3_600_000) as u32
}

/// 取第 `idx` 个实参按**秒**解析并换成毫秒（`round(秒 × 1000)`）。
///
/// 与 [`wait_ms`] 的区别只是「参数位置由调用方指定」；换算规则一模一样，
/// 因为原版 `\Wait` 与 `\gFade` 的秒 → 毫秒都是脚本秒 × 1000
/// （后者绕了一圈 `×10` 再 `×100`，结果相同，见 [`Action::GFade::ms`]）。
///
/// 非数值实参返回 0 —— 与 [`wait_ms`] 一致：宁可「不过渡」也不要凭空
/// 编一个时长出来。
fn arg_secs_ms(args: &[Arg], idx: usize) -> u32 {
    let secs = match args.get(idx) {
        Some(Arg::Float { value, .. }) => *value,
        Some(Arg::Int { value, .. }) => *value as f64,
        _ => return 0,
    };
    if !secs.is_finite() || secs <= 0.0 {
        return 0;
    }
    // 上限 1 小时：防止坏数据把上层卡死
    ((secs * 1000.0).round() as u64).min(3_600_000) as u32
}

/// 从选项块里取选项文本。
///
/// 实测块内结构恒为 `\SelStart(n)` + N 行纯文本（N = 1..=5）。
/// 原文普遍带引号（`"对天使队伸出援手！"`），**引号保留** —— 引擎的选项收集
/// `sub_4202C0` 是整行 `strcpy`，没有去引号的证据。
fn choice_options(block: &scn_parser::ast::ChoiceBlock) -> Vec<String> {
    block
        .items
        .iter()
        .filter_map(|it| match it {
            scn_parser::ast::ChoiceItem::Text(t) => Some(t.trim().to_string()),
            _ => None,
        })
        .collect()
}

// ----------------------------------------------------------------------
// 表达式求值
// ----------------------------------------------------------------------

impl Vm {
    /// 求表达式的整数值。
    ///
    /// | 变体 | 求值 |
    /// |---|---|
    /// | `Int(i)` | `i` |
    /// | `Float(f)` | `f as i64`（截断） |
    /// | `Var(name)` | 变量表，未赋值 = 0 |
    /// | `Binary` | 四则运算，**除以 0 得 0**（不 panic） |
    /// | `Compound { op, rhs }` | **恒为 0** —— 见下 |
    /// | `Compare` | 真 1 / 假 0 |
    /// | `And` | 全部为真 1，否则 0 |
    /// | `Raw` | 0，并计入 [`crate::VmStats::raw_exprs`] |
    ///
    /// # 复合赋值为什么返回 0
    ///
    /// `Expr::Compound` 只是**右值**，真正的语义是「读-改-写目标变量」，
    /// 由 [`Vm::step`] 在 `Instr::Assign` 分支里完成。它作为裸表达式参与
    /// 下文求值时没有意义，返回 0 并计入统计，**不猜**
    /// （`docs/04` §12.2 也把复合赋值含义列为未验证）。
    pub fn eval(&self, e: &Expr) -> i64 {
        match e {
            Expr::Int(i) => *i,
            Expr::Float(f) => *f as i64,
            // 脚本表达式里的变量读 = 原版 `sub_41DEF0`（含 `w096`/`w097` 特判）。
            Expr::Var(name) => self.read_script_var(name),
            Expr::Binary { op, lhs, rhs } => {
                let a = self.eval(lhs);
                let b = self.eval(rhs);
                apply_binop(*op, a, b)
            }
            Expr::Compound { .. } => 0,
            Expr::Compare { op, lhs, rhs } => {
                let a = self.eval(lhs);
                let b = self.eval(rhs);
                i64::from(compare(*op, a, b))
            }
            Expr::And(items) => i64::from(items.iter().all(|x| self.eval_bool(x))),
            Expr::Raw(_) => 0,
        }
    }

    /// 求布尔值（条件的「真 / 假」）。
    ///
    /// 与 [`Vm::eval`] 的区别：这里 `And` **短路**，与 `sub_41ED80`
    /// （`docs/08` §5.2）的「任一行假立即跳去跳过整块」一致。
    pub fn eval_bool(&self, e: &Expr) -> bool {
        match e {
            Expr::Compare { op, lhs, rhs } => compare(*op, self.eval(lhs), self.eval(rhs)),
            Expr::And(items) => items.iter().all(|x| self.eval_bool(x)),
            // 非比较表达式当条件：真实数据 1628 个条件块全是 Compare 或
            // And(Compare)，这里按「非 0 即真」兜底。
            other => self.eval(other) != 0,
        }
    }
}

/// 比较运算（`sub_41EB20` @ `0x41EB20`，docs/08 §5.1）。
fn compare(op: CmpOp, a: i64, b: i64) -> bool {
    match op {
        CmpOp::Eq => a == b,
        CmpOp::Ne => a != b,
        CmpOp::Ge => a >= b,
        CmpOp::Le => a <= b,
        CmpOp::Gt => a > b,
        CmpOp::Lt => a < b,
    }
}

fn default_rng_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    if nanos == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        nanos ^ 0x9E37_79B9_7F4A_7C15
    }
}

/// 四则运算，**除以 0 得 0**（坏数据不许 panic）。
fn apply_binop(op: scn_parser::ast::BinOp, a: i64, b: i64) -> i64 {
    use scn_parser::ast::BinOp;
    match op {
        BinOp::Add => a.saturating_add(b),
        BinOp::Sub => a.saturating_sub(b),
        BinOp::Mul => a.saturating_mul(b),
        BinOp::Div => {
            if b == 0 {
                0
            } else {
                a / b
            }
        }
    }
}

/// 扫描对白块每行内的 `\` 指令并拆分为交替的 `Dialogue` / `Cmd` 序列。
///
/// 对齐原版 `sub_421AC0` 写字主循环：任意位置出现单字节 `0x5c` 且命中
/// [`KNOWN_COMMANDS`] 时立刻触发派发。通过跳过 `0x81..=0xFE` 双字节铅字节，
/// 避免把 GBK/CP932 汉字第二字节中的 `0x5c` 误判为反斜杠；`\c(n)` 等
/// 非指令控制标记（如行内颜色）原样保留给文本排版层。
fn expand_dialogue_inline(block: &scn_parser::DialogueBlock) -> Option<Vec<Instr>> {
    let mut out: Vec<Instr> = Vec::new();
    let mut cur_lines: Vec<String> = Vec::new();
    let mut any_cmd = false;

    for raw_line in &block.lines {
        let mut cur_line = String::new();
        let mut iter = raw_line.char_indices();

        while let Some((byte_idx, ch)) = iter.next() {
            let b = ch as u32;
            // DBCS（CP936/CP932）铅字节 0x81..=0xFE：连同尾字节一并原样消费，
            // 防止尾字节 0x5C 被误判为反斜杠指令。
            if b >= 0x81 {
                cur_line.push(ch);
                if let Some((_, trail)) = iter.next() {
                    cur_line.push(trail);
                }
                continue;
            }

            if ch == '\\' {
                if let Some((cmd, consumed)) =
                    scn_parser::parse_inline_command_prefix(&raw_line[byte_idx..])
                {
                    if is_known_command(&cmd.name) {
                        any_cmd = true;
                        if !cur_line.is_empty() {
                            cur_lines.push(std::mem::take(&mut cur_line));
                        }
                        if !cur_lines.is_empty() {
                            out.push(Instr::Dialogue(scn_parser::DialogueBlock {
                                id: block.id.clone(),
                                lines: std::mem::take(&mut cur_lines),
                                line: block.line,
                            }));
                        }
                        out.push(Instr::Cmd(cmd));
                        let target_end = byte_idx + consumed;
                        while raw_line.len() - iter.as_str().len() < target_end {
                            if iter.next().is_none() {
                                break;
                            }
                        }
                        continue;
                    }
                }
            }

            cur_line.push(ch);
        }

        if !cur_line.is_empty() {
            cur_lines.push(cur_line);
        }
    }

    if !any_cmd {
        return None;
    }

    if !cur_lines.is_empty() {
        out.push(Instr::Dialogue(scn_parser::DialogueBlock {
            id: block.id.clone(),
            lines: cur_lines,
            line: block.line,
        }));
    }
    Some(out)
}

#[cfg(test)]
mod inline_cmd_tests {
    use super::*;
    use scn_parser::parse_bytes;

    /// ★ 赋值日志按**发生顺序**记录：同一次 `step()` 里连续消化掉的纯赋值
    /// 不能被合并成「最终变量表」。钉住 `w100` 后 `w099` 的顺序 —— 原版
    /// `sub_41E490` 里 `w100` 会把 `head[6]←head[5]`，之后再写 `w099` 才
    /// 落到 `head[6]`；反过来顺序结果不同。变异：把 `assign_log.push` 删掉
    /// 或按变量名排序 ⇒ 本条转红。
    #[test]
    fn assign_log_preserves_order_within_one_step() {
        let raw =
            b"ID0001:{\r\nw100 = 11\r\nw099 = 18\r\nw101 = 400\r\n@1(\r\nhi\r\n@)\r\n}/\r\n";
        let script = parse_bytes(raw).expect("parse ok");
        let mut vm = Vm::new(script);
        vm.start_first().unwrap();
        let action = vm.step().unwrap();
        assert!(matches!(action, Action::Dialogue { .. }));
        let log: Vec<(String, i64)> = vm
            .take_assign_log()
            .into_iter()
            .map(|(n, v)| (n.to_ascii_lowercase(), v))
            .collect();
        assert_eq!(
            log,
            vec![
                ("w100".to_string(), 11),
                ("w099".to_string(), 18),
                ("w101".to_string(), 400),
            ]
        );
        assert!(vm.take_assign_log().is_empty(), "drain 后日志必须清空（不无限涨）");
        vm.set_var("w100", 1);
        assert!(
            vm.take_assign_log().is_empty(),
            "引擎侧 set_var 不经过 sub_41E490，不得进日志"
        );
    }

    #[test]
    fn inline_backslash_commands_split_dialogue_in_order() {
        let raw = b"ID0001:{\r\n@1(\r\nhello\\Wait(30)world\r\n\\SE(1,3,1,42)\r\n@)\r\n}/\r\n";
        let script = parse_bytes(raw).expect("parse ok");
        let mut vm = Vm::new(script);
        vm.start_first().unwrap();

        assert_eq!(
            vm.step().unwrap(),
            Action::Dialogue {
                speaker: None,
                lines: vec!["hello".into()],
                kind: "1".into(),
            }
        );
        assert_eq!(vm.step().unwrap(), Action::Wait { ms: 30_000 });
        assert_eq!(
            vm.step().unwrap(),
            Action::Dialogue {
                speaker: None,
                lines: vec!["world".into()],
                kind: "1".into(),
            }
        );
        assert_eq!(
            vm.step().unwrap(),
            Action::PlaySe {
                slot: 1,
                id: 42,
                gate: 3,
                looping: true,
            }
        );
        assert_eq!(vm.step().unwrap(), Action::Finished);
    }

    #[test]
    fn inline_scan_preserves_color_escape_and_dbcs_trail_5c() {
        // 0x95 0x5C 是 DBCS 含 0x5C 尾字节的双字节字符，后接 \c(3) 与 \Wait(10)
        let mut raw = Vec::new();
        raw.extend_from_slice(b"ID0001:{\r\n@1(\r\n");
        raw.extend_from_slice(&[0x95, 0x5C]);
        raw.extend_from_slice(b"\\c(3)red\\c(0)\\Wait(10)tail\r\n@)\r\n}/\r\n");
        let script = parse_bytes(&raw).expect("parse ok");
        let mut vm = Vm::new(script);
        vm.start_first().unwrap();

        let expected_prefix = scn_parser::bytes_to_text(&[0x95, 0x5C, b'\\', b'c', b'(', b'3', b')', b'r', b'e', b'd', b'\\', b'c', b'(', b'0', b')']);
        assert_eq!(
            vm.step().unwrap(),
            Action::Dialogue {
                speaker: None,
                lines: vec![expected_prefix],
                kind: "1".into(),
            }
        );
        assert_eq!(vm.step().unwrap(), Action::Wait { ms: 10_000 });
        assert_eq!(
            vm.step().unwrap(),
            Action::Dialogue {
                speaker: None,
                lines: vec!["tail".into()],
                kind: "1".into(),
            }
        );
        assert_eq!(vm.step().unwrap(), Action::Finished);
    }
}

#[cfg(test)]
mod resume_at_line_tests {
    use super::*;

    fn script() -> scn_parser::Script {
        scn_parser::parse(
            "IDS1:{\r\nw1 = 1\r\n:L1\r\n@1(\r\nfirst\r\n@@)\r\nw2 = 2\r\n@1(\r\nsecond\r\n@@)\r\n}/\r\nIDS2:{\r\n@1(\r\nother\r\n@@)\r\n}/\r\n",
        )
        .expect("parse")
    }

    #[test]
    fn start_at_line_maps_source_line_to_last_flattened_instruction_at_or_before() {
        let s = script();
        // IDS1 的摊平指令：0 w1(2) 1 L1(3) 2 @1(first,4) 3 w2(7) 4 @1(second,8)
        let mut vm = Vm::new(s.clone());
        vm.start_at_line("IDS1", 1).unwrap();
        assert_eq!(vm.pc(), 0, "在首条语句之前的行（场景头）→ pc=0");
        vm.start_at_line("IDS1", 7).unwrap();
        assert_eq!(vm.pc(), 3, "第 7 行 w2 = 2 的指令下标");
        assert_eq!(vm.current_line(), Some(7));
        let a = vm.step().unwrap();
        assert!(matches!(a, Action::Dialogue { .. }), "从第 7 行起播应直接到第二页：{a:?}");
        assert_eq!(vm.var("w2"), 2, "第 7 行的赋值已执行");
        assert_eq!(vm.var("w1"), 0, "第 2 行的赋值被跳过（证明不是从头起播）");
        assert_eq!(vm.current_scene(), Some("IDS1"));
    }

    #[test]
    fn start_at_line_inside_a_dialogue_block_resumes_at_that_page() {
        let s = script();
        let mut vm = Vm::new(s);
        // 第 5 行是正文行 "first"，它没有独立指令；应回到第 4 行的 @1( 指令
        vm.start_at_line("IDS1", 5).unwrap();
        assert_eq!(vm.pc(), 2);
        assert_eq!(vm.current_line(), Some(4));
        match vm.step().unwrap() {
            Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["first".to_string()]),
            a => panic!("expected first dialogue, got {a:?}"),
        }
    }

    #[test]
    fn start_at_line_can_pick_the_second_scene_of_a_multi_scene_file() {
        let mut vm = Vm::new(script());
        vm.start_at_line("IDS2", 13).unwrap();
        assert_eq!(vm.current_scene(), Some("IDS2"));
        assert_eq!(vm.pc(), 0);
        match vm.step().unwrap() {
            Action::Dialogue { lines, .. } => assert_eq!(lines, vec!["other".to_string()]),
            a => panic!("expected IDS2 dialogue, got {a:?}"),
        }
    }

    #[test]
    fn start_at_line_unknown_scene_is_an_error() {
        let mut vm = Vm::new(script());
        assert!(vm.start_at_line("NOPE", 1).is_err());
    }
}

#[cfg(test)]
mod read_clock_hook_tests {
    use super::*;

    fn script() -> scn_parser::Script {
        scn_parser::parse(
            "IDS1:{\n[\nw096 == 750\n]{\nw005 = 1\n}\n[\nw097 == 2\n]{\nw006 = 1\n}\nw097 = 7\n[\nw097 == 7\n]{\nw007 = 1\n}\nw096 = 99\n[\nw096 == 750\n]{\nw008 = 1\n}\n@1(\nend\n@@)\n}/\n",
        )
        .expect("parse")
    }

    /// `sub_41DEF0`（0x41E0E3..0x41E173）：`w096` → `minute + 60*hour`，`w097` → `day`；
    /// `sub_41E490`（0x41E673..0x41E6F7）：`w097 = N` 只写 day 字节、`w096 = …` 只报错不写。
    #[test]
    fn w096_w097_read_the_clock_and_writes_follow_sub_41e490() {
        let mut vm = Vm::new(script());
        vm.set_read_clock(2, 12, 30); // day=2 12:30 → w096 = 30 + 60*12 = 750，w097 = 2
        vm.start("IDS1").unwrap();
        let a = vm.step().unwrap();
        assert!(matches!(a, Action::Dialogue { .. }), "应走到对白：{a:?}");
        assert_eq!(vm.var("w005"), 1, "w096 == 750 条件应成立");
        assert_eq!(vm.var("w006"), 1, "w097 == 2 条件应成立");
        assert_eq!(vm.var("w007"), 1, "w097 = 7 之后立即读 w097 得 7（同一步内）");
        assert_eq!(vm.var("w008"), 1, "w096 = 99 不改 w096（原版只报错、不写）");
        assert_eq!(vm.read_clock(), [7, 12, 30], "w097 = 7 只改 day 字节");
        assert_eq!(vm.read_script_var("w096"), 750);
        assert_eq!(vm.read_script_var("w097"), 7);
        assert_eq!(vm.var("w097"), 0, "w097 不是普通变量（原版写的是全局时钟）");
        // 参数路径也走 `sub_41DEF0`：resolve_var_word 是 resolve_arg 的「变量名」分支。
        assert_eq!(vm.resolve_var_word("w096"), Some(750));
        assert_eq!(vm.resolve_var_word("w097"), Some(7));
        assert_eq!(vm.resolve_var_word("W096"), Some(750));
    }

    #[test]
    fn w096_compound_assign_reads_clock_and_is_ignored() {
        let mut vm = Vm::new(
            scn_parser::parse("IDS1:{\r\nw096 += 5\r\n@1(\r\nx\r\n@@)\r\n}/\r\n").unwrap(),
        );
        vm.set_read_clock(1, 8, 45); // day=1 08:45 → 525
        vm.start("IDS1").unwrap();
        assert!(matches!(vm.step().unwrap(), Action::Dialogue { .. }));
        assert_eq!(vm.read_clock(), [1, 8, 45], "w096 += 5 不得改时钟");
        assert_eq!(vm.read_script_var("w096"), 525);
        assert_eq!(vm.var("w096"), 0, "w096 不存普通变量");
        assert_eq!(vm.resolve_var_word("w096"), Some(525));
    }

    /// docs/158：引擎侧 `set_var_named` 与脚本赋值共用 `sub_41E490` 的 `w096`/`w097` 特判。
    ///
    /// `\TimeCheck(HH:MM, var)` 的结果码走同一写分派：
    /// `0x420984/0x420996/0x4209A8 push 值; push 变量名; call 0x41E490`。
    /// 所以 `\TimeCheck(…, w096)` 原版只报错不写；`\TimeCheck(…, w097)` 改 day 字节。
    #[test]
    fn set_var_named_w096_w097_follow_the_same_special_case_as_instr_assign() {
        let mut vm = Vm::new(
            scn_parser::parse("IDS1:{\r\n@1(\r\nx\r\n@@)\r\n}/\r\n").unwrap(),
        );
        vm.set_read_clock(2, 12, 30); // w096 = 750, w097 = 2
        // w096：只走原版报错分支，不写变量表、不改时钟。
        vm.set_var_named("w096", 2);
        vm.set_var_named("W096", 3);
        assert_eq!(vm.var("w096"), 0, "w096 不是普通变量");
        assert_eq!(vm.read_clock(), [2, 12, 30], "w096 写入不改时钟");
        assert_eq!(vm.read_script_var("w096"), 750);
        // w097：只改 day 字节（写 `v & 0xFF`），不进变量表。
        vm.set_var_named("w097", 0x1234);
        assert_eq!(vm.read_clock(), [0x34, 12, 30], "w097 写 day 低 8 位，hour/minute 不动");
        assert_eq!(vm.read_script_var("w097"), 0x34);
        assert_eq!(vm.var("w097"), 0, "w097 不是普通变量（原版写的是全局时钟）");
        assert_eq!(vm.var("W097"), 0);
        // 回归：普通 wNNN 仍整值写；flgNNNN 位图仍只写最低位。
        vm.set_var_named("w050", 77);
        assert_eq!(vm.var("w050"), 77);
        vm.set_var_named("flg0010", 3);
        assert_eq!(vm.var("flg0010"), 1);
    }
}
