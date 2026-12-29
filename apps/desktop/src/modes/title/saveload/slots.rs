//! 11 个存档槽的扫描与元信息（`SAVELOAD::Init` `0x00414AF0`）。
//!
//! ```text
//! Init: for i = 0..10
//!         path = wsprintf("save\\ga%02d.sav", i + 1)
//!         ReadSaveSlotMeta(path, &slot[i].time, &slot[i].core)   ← 0x0041B6C0
//!         FillSlotText(this, &slot[i], y)                        ← 0x00415940
//! ```
//!
//! # 什么算「空槽」
//!
//! 原版 `ReadSaveSlotMeta` 返回非 0 时置 `[slot+0xC] = 1`（`0x00415117`），
//! 而 `FillSlotText` 就是靠 `[esi+0xC]` 分支走「全破折号」还是「真时间戳」。
//! 所以「空槽」在引擎里是**一个标志位**，本模块把它落成 `Option<SlotMeta>`：
//! `None` = 该槽为空 / 读不出来。
//!
//! 关键点：**读不出来不等于程序错误**。原版对打不开的文件只是静默跳过
//! （`ReadSaveSlotMeta` 第一个分支就 `je 0x41b72e` 之后各种 `jne 0x41b8e1`
//! 走到返回错误码），空槽照样能被存档界面正常显示。所以这里也绝不 panic，
//! 只把原因记进 [`SlotTable::warnings`] 供诊断用。
//!
//! # 章节号在哪
//!
//! `FillSlotText` 的 `cmp eax, 0xA` / `jge 0x415a21` 比的是 `[esi+0x20]`，
//! 而 `ReadSaveSlotMeta` 把 `GAP0+0x18..0x34` 的 7 个 `u32` 原样拷到 `slot+0x20`
//! （`0x0041B769` 起 `rep movsd` + `add eax, 0x14`）。也就是说
//!
//! ```text
//! slot+0x20 = GAP0+0x18 = ProgressSave::unknown_18[0]   ← 章节号
//! slot+0x24 = GAP0+0x1C = ProgressSave::unknown_18[1]   ← 章节标题串下标
//! ```
//!
//! 11 个真实存档的 `unknown_18[0]` 取值是 `1..=10`（`docs/52` §七 U7 的观察一致），
//! 且随存档时间单调增长 —— 与「章节号」完全吻合。本章节号即 [`SlotMeta::chapter`]。
//! `0` 在 `FillSlotText` 里会命中全角数字表的 0 号项（一个空串），所以 `0` 记为「无章节号」；
//! `>= 10` 走 `%2d` 十进制分支（见 [`super::format_chapter`]），原样保留。
//!
//! # 章节标题文本不在存档里
//!
//! `FillSlotText` 的 `'章 %1.24s'` 里那个 `%1.24s` 来自
//! `CIdxRead::GetStrFromIdx([edi+0x10], [esi+0x24], &n)` —— 是
//! `dat\gadat000.pak+SaveLoad.tbl` 的 `SAVELOAD` 段第 `unknown_18[1]` 号字符串。
//! [`SlotTable::scan_dir`] 本身不碰资源容器（只吃一个目录，测试要能在没有
//! `D:\ga` 的机器上跑），[`SlotMeta::summary`] 先留空、下标放在
//! [`SlotMeta::summary_index`]；生产路径走
//! [`SlotTable::scan_dir_with_summaries`] 查 `SaveLoad.tbl` 填上。

use std::fmt;
use std::path::{Path, PathBuf};

use fmt_save::{ProgressSave, Save, SaveTime};

use super::SaveLoadMode;

/// 槽位数：`0..SLOT_COUNT` 对应 `ga01.sav..ga11.sav`（**11 个进度档**）。
///
/// 证据（`[ASM-VERIFIED]`，2026-12-08 复核）：
/// ```text
/// 0x00414FEE: push  0x1b28                ; 一次分配 6952 B
/// 0x0041500E: mov   [esp+0x18], 0xb       ; 计数器 = 11
/// 0x00415016: <循环体>
/// 0x00415039: add   edi, 0x278            ; 步进 632 B
/// 0x0041503F: dec   eax
/// 0x00415048: jne   0x415016              ; 循环 11 次
/// 0x00415138: cmp   edi, 0x1b28           ; 上界钉死 6952
/// ```
/// `11 × 0x278 = 0x1B28 = 6952` 精确整除 —— 循环次数**唯一自洽解是 11**。
///
/// ⚠ 旧注释写「`v56 = 11` 循环 12 次」，是把**计数器初值**当成了**循环次数**。
/// 初值 11 + `dec`/`jne` = 执行 11 次；若真跑 12 次，`12 × 632 = 7584 > 6952` 会越界。
///
/// ⚠ `ga00.sav` 是**设置档**（`GAS1`），不在槽位内；磁盘 `ga00..ga11` 共 12 个文件
/// = 1 设置档 + 11 进度档。
pub(crate) const SLOT_COUNT: usize = 11;

/// 存档目录名（`ga_base.tbl:BASE:SAVEDATA = 'save\ga%02d.sav'`）。
pub(crate) const SAVE_DIR_NAME: &str = "save";

/// 覆盖存档目录的环境变量（与 `crates/fmt-save/tests/real_saves.rs` 同一个名字）。
pub(crate) const SAVE_DIR_ENV: &str = "GA_SAVE_DIR";

/// 开发机上的存档目录（`docs/52` §六 6.1）。
///
/// 只作为**最后**的兜底候选，且必须真实存在才会被选中 —— 不写死就用它。
pub(crate) const DEV_SAVE_DIR: &str = r"D:\ga\save";

/// 槽位存档文件名（`slot 0..=10` → `ga01.sav..ga11.sav`）。
///
/// 与 `router::request::SaveLoadAction::save_filename` 同一个拼法：`%02d` 吃的是
/// **1-based** 槽号（`wsprintfA(String, v15, *(this+36) + 1)` 的 `+1`）。
/// 两处各自实现是有意的：本模块要能在没有 `router` 的情况下单独编译测试
/// （并行分支约束），一致性由本文件的单元测试钉住。
pub(crate) fn slot_file_name(slot: usize) -> String {
    format!("ga{:02}.sav", slot + 1)
}

/// 一个槽为什么被判成空槽。
///
/// 分这么细是因为三种原因的处置完全不同：
/// 文件不存在是**正常**（新玩家 11 个槽全空），解不开是**文件坏了**，
/// 解出来不是 `GAP0` 是**放错文件**（例如把设置档 `ga00.sav` 拷成 `ga05.sav`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SlotWarning {
    /// 文件不存在（新档的正常状态）。
    Missing {
        /// 槽索引（`0..11`）。
        slot: usize,
    },
    /// 文件存在但读不出来（权限 / 被占用 / IO 错误）。
    ReadError {
        /// 槽索引。
        slot: usize,
        /// IO 层的错误文本。
        message: String,
    },
    /// 文件读到了，但 `Z0` / `GAP0` 解析失败（损坏或版本不认识）。
    DecodeError {
        /// 槽索引。
        slot: usize,
        /// 解析层的错误文本。
        message: String,
    },
    /// 解析成功但不是进度档（`GAS1` 设置档，或将来别的魔数）。
    NotProgress {
        /// 槽索引。
        slot: usize,
        /// 实际是什么（诊断用）。
        actual: String,
    },
}

impl SlotWarning {
    /// 涉及的槽索引。
    #[cfg(test)]
    pub(crate) const fn slot(&self) -> usize {
        match self {
            Self::Missing { slot }
            | Self::ReadError { slot, .. }
            | Self::DecodeError { slot, .. }
            | Self::NotProgress { slot, .. } => *slot,
        }
    }

    /// 是不是「文件不存在」这一种（其余都算需要人看一眼的异常）。
    pub(crate) const fn is_missing(&self) -> bool {
        matches!(self, Self::Missing { .. })
    }
}

impl fmt::Display for SlotWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { slot } => {
                write!(
                    f,
                    "槽 {}（{}）：文件不存在",
                    slot + 1,
                    slot_file_name(*slot)
                )
            }
            Self::ReadError { slot, message } => write!(
                f,
                "槽 {}（{}）：读文件失败 —— {message}",
                slot + 1,
                slot_file_name(*slot)
            ),
            Self::DecodeError { slot, message } => write!(
                f,
                "槽 {}（{}）：解析失败 —— {message}",
                slot + 1,
                slot_file_name(*slot)
            ),
            Self::NotProgress { slot, actual } => write!(
                f,
                "槽 {}（{}）：不是进度档（{actual}）",
                slot + 1,
                slot_file_name(*slot)
            ),
        }
    }
}

/// 一个**非空**槽的元信息。空槽在 [`SlotTable`] 里是 `None`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SlotMeta {
    /// 槽索引（`0..11`，与 `210 + slot` / `230 + slot` 同一套编号）。
    pub(crate) slot: usize,
    /// 该槽对应的 `.sav` 绝对/相对路径（= 扫描时拼出来的那条）。
    pub(crate) path: PathBuf,
    /// `GAP0+0x04` 的 `SYSTEMTIME`。
    pub(crate) time: SaveTime,
    /// 章节号（`GAP0+0x18`，`unknown_18[0]`）。见模块文档。
    pub(crate) chapter: Option<u32>,
    /// 章节标题文本（`SaveLoad.tbl:[SAVELOAD]:<summary_index>`）。
    ///
    /// [`SlotTable::scan_dir`] 不查资源容器，所以这里先是空串；
    /// 集成时用 [`Self::summary_index`] 查表填上，[`super::format_slot_line`] 会自动带上。
    pub(crate) summary: String,
    /// 章节标题在 `SaveLoad.tbl:[SAVELOAD]` 里的字符串下标（`unknown_18[1]`）。
    pub(crate) summary_index: Option<u32>,
    /// 整份进度档（`flg` 位图、`var1` / `var2`、399 字节尾都在里面）。
    pub(crate) progress: Box<ProgressSave>,
}

impl SlotMeta {
    /// 从一份解析好的进度档造元信息。
    pub(crate) fn from_progress(slot: usize, path: PathBuf, progress: Box<ProgressSave>) -> Self {
        // 章节号 `0` 在 `FillSlotText` 里会命中全角数字表的 0 号项（一个**空串**），
        // 所以 0 视为「没有章节号」；其余原样透传（`>= 10` 走 `%2d` 十进制分支）。
        let chapter = match progress.unknown_18[0] {
            0 => None,
            n => Some(n),
        };
        // `unknown_18[1]` 是标题串下标。0 在 `GetStrFromIdx` 里没有意义，
        // 真实数据里也没出现过（最小 10），所以 0 视为「没有标题」。
        let summary_index = match progress.unknown_18[1] {
            0 => None,
            n => Some(n),
        };
        Self {
            slot,
            path,
            time: progress.time,
            chapter,
            summary: String::new(),
            summary_index,
            progress,
        }
    }

    /// 置位的 flag 个数（`docs/52` §五 的「周目推进」指标）。
    #[cfg(test)]
    pub(crate) fn flg_popcount(&self) -> u32 {
        self.progress.record.flg_popcount()
    }

    /// 这张存档文件在磁盘上的字节数（读不到时为 `None`）。
    #[cfg(test)]
    pub(crate) fn file_len(&self) -> Option<u64> {
        std::fs::metadata(&self.path).ok().map(|m| m.len())
    }
}

/// 11 个槽的扫描结果。
///
/// 顺序固定（`0..11`）：原版是按下标画 11 行，任何「按文件时间排序」的写法都会
/// 让槽位号与画面对不上。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SlotTable {
    slots: [Option<SlotMeta>; SLOT_COUNT],
    warnings: Vec<SlotWarning>,
    dir: PathBuf,
}

impl SlotTable {
    /// 空表（11 个槽全空、无告警）。测试与「存档目录还不存在」时用它。
    pub(crate) fn empty() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
            warnings: Vec::new(),
            dir: PathBuf::new(),
        }
    }

    /// 扫描一个存档目录里的 `ga01.sav..ga11.sav`。
    ///
    /// **绝不 panic**：文件不存在 / 打不开 / 解不开 / 不是 `GAP0`，一律记成空槽
    /// 并在 [`Self::warnings`] 留一条原因（见 [`SlotWarning`]）。
    pub(crate) fn scan_dir(save_dir: &Path) -> Self {
        let mut slots: [Option<SlotMeta>; SLOT_COUNT] = std::array::from_fn(|_| None);
        let mut warnings = Vec::new();
        for (slot, cell) in slots.iter_mut().enumerate() {
            let path = save_dir.join(slot_file_name(slot));
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    warnings.push(SlotWarning::Missing { slot });
                    continue;
                }
                Err(e) => {
                    warnings.push(SlotWarning::ReadError {
                        slot,
                        message: e.to_string(),
                    });
                    continue;
                }
            };
            match Save::decode(&bytes) {
                Ok(Save::Progress(p)) => {
                    *cell = Some(SlotMeta::from_progress(slot, path, p));
                }
                Ok(Save::Settings(_)) => warnings.push(SlotWarning::NotProgress {
                    slot,
                    actual: "GAS1 设置档".to_owned(),
                }),
                Err(e) => warnings.push(SlotWarning::DecodeError {
                    slot,
                    message: e.to_string(),
                }),
            }
        }
        Self {
            slots,
            warnings,
            dir: save_dir.to_path_buf(),
        }
    }

    /// 用 `SaveLoad.tbl` 的 `[SAVELOAD]` 段把非空槽的章节副标题（含 `★完成`）填上。
    ///
    /// 对应 `docs/52` §五：`summary_index = progress.unknown_18[1]` 作为整数键查
    /// `SaveLoad.tbl:[SAVELOAD]:<id>`，原字节为 GBK，经 [`fmt_font::gbk::decode_script_text`]
    /// 转成 UTF-8 写入 [`SlotMeta::summary`]。
    pub(crate) fn fill_summaries_from_tbl(&mut self, tbl: &fmt_tbl::Iidx<'_>) {
        for slot in self.slots.iter_mut().flatten() {
            let Some(idx) = slot.summary_index else {
                continue;
            };
            if let Some(raw) = tbl.get_by_id("SAVELOAD", idx) {
                let (text, _) = fmt_font::gbk::decode_script_text(raw);
                slot.summary = text;
            }
        }
    }

    /// 扫描目录并尝试从默认 `Assets` 中的 `SaveLoad.tbl` 补全章节副标题。
    pub(crate) fn scan_dir_with_summaries(save_dir: &Path) -> Self {
        let mut table = Self::scan_dir(save_dir);
        // 副标题查表失败不挡存读档，但不能静默留空——打一行诊断，
        // 否则「章节副标题没了」无从区分资源缺失/表损坏/下标未命中。
        match crate::assets_source::Assets::open_default()
            .and_then(|assets| assets.read_path("SaveLoad.tbl"))
        {
            Ok(bytes) => match fmt_tbl::Iidx::parse(&bytes) {
                Ok(tbl) => table.fill_summaries_from_tbl(&tbl),
                Err(e) => eprintln!("  [存档] SaveLoad.tbl 解析失败，章节副标题留空：{e}"),
            },
            Err(e) => eprintln!("  [存档] SaveLoad.tbl 读取失败，章节副标题留空：{e}"),
        }
        table
    }

    /// 扫描时用的目录。
    ///
    /// 生产路径的日志用的是 `self.save_directory()`（扫描之前就知道那条路径），
    /// 这个访问器留给测试与将来的诊断。
    #[cfg(test)]
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// 全部告警（含 11 条 `Missing`，新档时是正常的）。
    ///
    /// 生产路径只打 [`Self::problems`]（去掉 `Missing`）—— 新玩家的 11 个空槽
    /// 不该刷 11 行错。这个给需要全量的测试用。
    #[cfg(test)]
    pub(crate) fn warnings(&self) -> &[SlotWarning] {
        &self.warnings
    }

    /// 只留下「需要人看一眼」的告警（去掉 [`SlotWarning::Missing`]）。
    pub(crate) fn problems(&self) -> Vec<&SlotWarning> {
        self.warnings.iter().filter(|w| !w.is_missing()).collect()
    }

    /// 取某槽的元信息（空槽 / 越界都是 `None`）。
    pub(crate) fn slot(&self, slot: usize) -> Option<&SlotMeta> {
        self.slots.get(slot)?.as_ref()
    }

    /// 某槽是否为空（越界也算空）。
    pub(crate) fn is_empty(&self, slot: usize) -> bool {
        self.slot(slot).is_none()
    }

    /// 非空槽个数。
    pub(crate) fn occupied_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// 按槽序迭代（空槽是 `None`），供渲染与测试用。
    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, Option<&SlotMeta>)> {
        self.slots.iter().enumerate().map(|(i, s)| (i, s.as_ref()))
    }

    /// 时间戳最新的槽索引（`FindNewestSlot` `0x00415320`）。
    ///
    /// # 比较的是什么
    ///
    /// 原版 `0x00415510` 把两个槽的 `SYSTEMTIME` 各做一次 `SystemTimeToFileTime`
    /// 再 `CompareFileTime`。`FileTime` 是 100ns 精度、按「年 月 日 时 分 秒 毫秒」
    /// 字典序单调，所以这里直接比 [`SaveTime`] 的那 8 个字段的**前 7 个**
    /// （`day_of_week` 是冗余字段，不参与比较 —— `FileTime` 里根本没有它）。
    ///
    /// 全部为空（或目录不存在）时返回 `None`。
    ///
    /// # 并列时取谁
    ///
    /// 取**槽号更小**的那个（`max_by_key` 在相等时保留先遇到的；这里显式用
    /// `>` 比较以保证「相等不替换」，与原版从槽 1 开始线性扫描时
    /// 严格 `CompareFileTime(a, b) > 0` 才替换的行为一致）。
    pub(crate) fn newest_slot_index(&self) -> Option<usize> {
        let mut best: Option<(usize, (u16, u16, u16, u16, u16, u16, u16))> = None;
        for (idx, meta) in self.iter() {
            let Some(meta) = meta else { continue };
            let key = time_key(&meta.time);
            // 严格大于才替换：并列时保留**先遇到**（槽号更小）的那个。
            let better = match best {
                None => true,
                Some((_, b)) => key > b,
            };
            if better {
                best = Some((idx, key));
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// 读档模式下需要禁用的按钮（空槽 `210 + i`）。
    ///
    /// 对应 `0x004151C7..0x004151F4`：只有 `[this+0x1C] & 1 == 0`（读档模式）才走
    /// 这段，对每个空槽 `EnableRatButton(210 + i, 0)`（切 `%sb`）。
    ///
    /// 存档模式返回**空列表**：原版 `0x00415193: test byte [ebp+0x1C], 1 / jne 0x4151f6`
    /// 直接跳过，11 个槽全部可写。
    pub(crate) fn disabled_button_ids(&self, mode: SaveLoadMode) -> Vec<i32> {
        match mode {
            SaveLoadMode::Save => Vec::new(),
            SaveLoadMode::Load => (0..SLOT_COUNT)
                .filter(|i| self.is_empty(*i))
                .filter_map(|i| mode.slot_button_id(i))
                .collect(),
        }
    }

    /// 需要 `%sl` 锁定高亮的按钮（`sub_414AF0` `16621..16631`）：
    /// - 读档模式（`Load`）：锁定最新非空槽（`sub_415320`）；
    /// - 存档模式（`Save`）：优先锁定第一个空槽（`sub_4152D0`），全满时才回退最新槽（`sub_415320`）。
    ///
    /// ⚠ 发行数据 `pffbtNN` **没有 `%sl` 变体**，`mgr.lock_button` 会像原版
    /// `LockRatButton`（`0x620930C4..C9`：`%sl == NULL → ret 0`）一样拒绝锁定。
    /// 这里的返回值仍然是原版 `[this+9]`「当前槽」的 buttonID：`enter_submode` 用它
    /// 设键盘游标（`selected`），绘制层用 `%sf` 给当前槽常驻高亮（docs/132）。
    pub(crate) fn locked_button_id(&self, mode: SaveLoadMode) -> Option<i32> {
        let idx = match mode {
            SaveLoadMode::Load => self.newest_slot_index()?,
            SaveLoadMode::Save => self.first_free().or_else(|| self.newest_slot_index())?,
        };
        mode.slot_button_id(idx)
    }

    /// 把「空槽禁用 + 当前槽锁定」一次性同步到按钮管理器（LOAD 当前槽=最新槽，SAVE 当前槽=首空槽、全满回退最新槽）。
    ///
    /// 返回 `(被禁用的按钮, 被锁定的按钮)`，供调用方打印诊断 / 断言。
    ///
    /// # 为什么要清一次 `enable(true)` / `lock(false)`
    ///
    /// `RatButtonManager` 是**有状态**的：写盘让一个空槽变成非空之后，它在
    /// 读档模式下必须重新可用，否则玩家会看到「刚存进去的槽还是灰的」。
    /// 所以这里对 11 个槽都做一次**双向**设置，而不是只对「需要改的那些」设。
    pub(crate) fn sync_button_states(
        &self,
        mode: SaveLoadMode,
        mgr: &mut rt_rat_scene::RatButtonManager,
    ) -> (Vec<i32>, Option<i32>) {
        let disabled = self.disabled_button_ids(mode);
        let locked = self.locked_button_id(mode);
        for slot in 0..SLOT_COUNT {
            let Some(id) = mode.slot_button_id(slot) else {
                continue;
            };
            let enabled = !disabled.contains(&id);
            mgr.enable_button(id, enabled);
            mgr.lock_button(id, locked == Some(id));
        }
        (disabled, locked)
    }
}

/// 时间戳的比较键：`(年, 月, 日, 时, 分, 秒, 毫秒)`。
///
/// 特意**不含** `day_of_week`：它是 `GetLocalTime` 填的冗余字段，
/// `SystemTimeToFileTime` 会由年月日重算，原版 `CompareFileTime` 比的也不是它。
pub(crate) const fn time_key(t: &SaveTime) -> (u16, u16, u16, u16, u16, u16, u16) {
    (
        t.year,
        t.month,
        t.day,
        t.hour,
        t.minute,
        t.second,
        t.millisecond,
    )
}

/// 默认存档目录。
///
/// 顺序（第一个命中的胜出）：
///
/// 1. 环境变量 `GA_SAVE_DIR` —— 若它本身像存档目录就用它，否则当作游戏根目录补 `save`；
/// 2. 可执行文件同级的 `save\`（原版就是「相对工作目录」的 `save\ga%02d.sav`）；
/// 3. 开发机的 `D:\ga\save`（**只在这台机器上存在时才用**）；
/// 4. 兜底的相对路径 `save`（目录可能不存在，由 [`super::write_slot`] 负责创建）。
pub(crate) fn default_save_dir() -> PathBuf {
    if let Some(raw) = std::env::var_os(SAVE_DIR_ENV) {
        let p = PathBuf::from(raw);
        return if looks_like_save_dir(&p) {
            p
        } else {
            p.join(SAVE_DIR_NAME)
        };
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join(SAVE_DIR_NAME);
            if cand.is_dir() {
                return cand;
            }
        }
    }
    let dev = PathBuf::from(DEV_SAVE_DIR);
    if dev.is_dir() {
        return dev;
    }
    PathBuf::from(SAVE_DIR_NAME)
}

/// 这个路径看起来是「存档目录」而不是「游戏根目录」吗。
pub(crate) fn looks_like_save_dir(p: &Path) -> bool {
    p.join(slot_file_name(0)).is_file()
        || p.file_name()
            .map(|n| n.eq_ignore_ascii_case(SAVE_DIR_NAME))
            .unwrap_or(false)
}
