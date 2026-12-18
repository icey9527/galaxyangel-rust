//! 舰内游走（`map`，director type 5）的数据层：`map.tbl` + `tbi_%02d.tbl`。
//!
//! 全部是**纯只读数据**（不碰 GPU、不碰游戏进程），可以被状态机/测试直接驱动。
//!
//! 原版依据（docs/136 §B；`reverse/ida_pseudo/GA_chs_window.c`）：
//!
//! | 数据 | 原版读取点 | 这里 |
//! |---|---|---|
//! | `map.tbl` 的 `MAP/ADV/CHARA/BLOCK1..4` | `sub_40ED80`（伪 C 11886-12327）、`sub_401440`（179-380） | [`MapTable::parse`] |
//! | `tbi_%02d.tbl`（文件名 = `state[0]`） | `sub_410660`（12849-12950） | [`TbiTable::parse`] |
//! | 过滤 `TIME` / `ON_xx` / `OFF_xx` / `P_xx` / 行数 | `sub_40FF90`（12621-12847） | [`filter_rows`]、[`EventRow::passes`] |
//! | 时钟数字图元 `ADV:0..9=PatN.t32` | `sub_411AC0`/`sub_411BB0`（13739-13883） | [`clock_glyphs`] |
//!
//! # M2 追加
//! * `BlockDef::face` / `BlockDef::speaker`（`BLOCKn: FACE/SPEAKER`，实测 4 块都没有这两个键 → 0）；
//! * [`FaceTable`]（`Face.tbl [MINIFACE]`，0x411480 的脸）与 [`PlaceTable`]（`Bg.tbl [PLACE]`，
//!   0x411970 的「艾尔西…A区」标题图）；
//! * `P_xx`：`sub_40FE80` 已读清格式（见 [`predicate_holds`]）——**实测 10 张 tbi 表的全部
//!   键只有 17 种，没有任何 `P_xx`**，所以正式数据里这条路径永远不触发；
//! * `CHARxx` 的 `Wxx` 值（原版回落到 0x1CC 快照的 dword）仍未接（M3）：只保留原始串，
//!   小人数只解析**纯数字** CHAR（tbi_01 的那两张表）；

use std::collections::BTreeMap;

use fmt_font::gbk;

use crate::speakers::SpeakerNames;

/// 每块的行数（原版 `sub_410660` 的 4 次 `sub_40FF90` 实参 `a6`：3/4/6/8，
/// 伪 C 12927-12930；docs/136 §2.3）。
pub const ROWS_PER_BLOCK: [usize; 4] = [3, 4, 6, 8];

/// 引擎时钟 `{day, hour, minute}`（原版 `[game+776]+632` 3 字节；docs/51 §三）。
///
/// 我方驱动层只有 `time_minutes`（`\TimeAdd` 累加的总分钟，见 `adv_driver.rs`），
/// 这里由它导出 day/hour/min 三个字节：`day = total.div_euclid(1440)`。
/// `day` 按原版是 u8（`day > 99` 时 [`clock_glyphs`] 钳成 99，见 `sub_411AC0`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GameClock {
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl GameClock {
    /// 由总分钟导出 `{day, hour, minute}`。`None`（还没 `\TimeSet`）按 0 → 00:00。
    pub fn from_total_minutes(total: Option<i32>) -> Self {
        let total = i64::from(total.unwrap_or(0));
        let day = (total.div_euclid(1440).rem_euclid(256)) as u8;
        let rem = total.rem_euclid(1440);
        Self {
            day,
            hour: (rem / 60) as u8,
            minute: (rem % 60) as u8,
        }
    }

    /// 一天内的分钟（`HH*60+MM`）——`sub_40FF90` 的 `a7` 与 `\TimeCheck` 同一把尺。
    pub const fn minute_of_day(&self) -> u32 {
        self.hour as u32 * 60 + self.minute as u32
    }
}

/// `TIME=HH:MM,HH:MM` 的窗口。原版 `sub_40FF90`：`start <= now < end`；
/// `end < start` 时**跨零点回绕**：`now >= start || now < end`。
/// （`end == start` → 空集，照原版 `v26 >= v25` 的比较不会命中。）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeWindow {
    pub start: u32,
    pub end: u32,
}

impl TimeWindow {
    pub fn parse(s: &str) -> Option<Self> {
        let (a, b) = s.split_once(',')?;
        Some(Self {
            start: parse_hhmm(a)?,
            end: parse_hhmm(b)?,
        })
    }

    pub fn contains(&self, minute_of_day: u32) -> bool {
        let now = minute_of_day % 1440;
        if self.end >= self.start {
            now >= self.start && now < self.end
        } else {
            // 跨零点（回绕）：23:65→… 原版：`if (v25 <= a7 || a7 < v26) 命中`
            now >= self.start || now < self.end
        }
    }
}

fn parse_hhmm(s: &str) -> Option<u32> {
    let s = s.trim();
    let (h, m) = s.split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    Some(h * 60 + m)
}

/// 数字串：`0x00010920` 十六进制或十进制（`map.tbl` 的 flags 是 `0x...`）。
pub fn parse_i64(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<i64>().ok()
    }
}

fn text(raw: &[u8]) -> String {
    gbk::decode(raw)
}

fn entry_text(tbl: &fmt_tbl::Iidx<'_>, section: &str, key: &str) -> Option<String> {
    tbl.get(section, key).map(text)
}

fn entry_int(tbl: &fmt_tbl::Iidx<'_>, section: &str, key: &str) -> Option<i64> {
    let raw = tbl.get(section, key)?;
    parse_i64(&text(raw))
}

/// `map.tbl [ADV]`：窗口名 + 时钟数字图元 + 前缀。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapWindows {
    pub path: String,
    pub talk_win: String,
    pub face_win: String,
    pub place_win: String,
    pub time_win: String,
    pub semicolon: String,
    pub digits: [String; 10],
}

/// 一个按钮（`BLOCKn` 的 `%03d` 组；`i` 是 0..BTNMAX-1）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MapButton {
    /// `000+i`：整型标志。M5 按原版机器码核清（都被 `0x401F00/0x402130/0x4023F0/
    /// 0x4024B0/0x4029F0/0x402750/0x410CA0` 使用）：
    ///
    /// | 位 | 语义 | 机器码证据 |
    /// |---|---|---|
    /// | `0x1` | 命中走 `0x402070` 的 `200+i` 矩形（否则 `CGMan::PtCanClick` + `100/200/400` 反查） | `0x401E9D`/`0x401FE1` |
    /// | `0x2` | 悬停时也画 `400+i` | `0x402277`（`sub_402130`） |
    /// | `0x4` | 禁用：只画 `300+i`（`b`），不可悬停/点击/键盘跳过 | `0x40216B` 等 |
    /// | `0x8` | 非悬停 / 禁用时也画 `400+i` | `0x402341` |
    /// | `0x10` | 禁用时仍保留 `100+i` 常态图（`ShowSlot` 非悬停分支的 `flags & 0x10`） | `0x4021CE` |
    /// | `0x20` | **本 EXE 无消费者**（真实 block 按钮置位；`0x402130`/`0x401CD0`/`0x402750` 都不读） | 全函数枚举见 docs/153 |
    /// | `0x40` | 点击音在**按下**时播（`0x4023F0`）；Map 类 `0x410CA0` 仍只在状态 6 进淡出 → 不是 mouse-down 立即确认 | `0x402441`/`0x410D42` |
    /// | `0x80` | 静音：抑制 `sub_402DB0` 悬停/点击音 | `0x401D39`/`0x402484`/`0x402539`/`0x4027CF` |
    /// | `0x100..0x800` | `sub_402750` 鼠标吸附目标象限（左/右半、上/下半、四分之一） | `0x40275xx` 伪 C 1232-1274 |
    /// | `0x8000_0000` | 隐藏：四层全 `Show(0)`；键盘导航跳过（`flags & 0x80000004`） | `0x402183`/`0x402291`/`0x4026B7` |
    /// | 高 16 位 | 真实数据里换块按钮 0..3 = 目标块号（与按钮下标相同）；**原版代码未读**（`0x410CA0` 用返回下标直接当块号） | 见 docs/153 §flags |
    ///
    /// 旧的「`300+i` = 按下态图」说法是误读：`300+i` 是禁用 `b` 层，pressed 4/5/6 不切图。
    pub flags: u32,
    /// `100+i`/`200+i`/`300+i`/`400+i`。
    /// M1 实证：`1xx`=常态、`2xx`=悬停（`f`），缺 `1xx` 的静态按钮用 `3xx`；
    /// `4xx`（`op`）只解析不画（M2）。
    pub sprites: [Option<String>; 4],
    /// `500+i`（事件按钮的连续编号；docs/136 §2.3）。
    pub extra: Option<u32>,
}

impl MapButton {
    /// `flags & 1`：命中先走 `sub_402070` 的 `200+i` 矩形（`sub_401F00` 循环只处理开头连续的
    /// `&1` 按钮；遇到第一个 `&1==0` 的按钮即改为 `PtCanClick` 对象命中）。
    pub const fn rect_hit_by_flag(&self) -> bool {
        self.flags & 1 != 0
    }
    /// `flags & 4`：禁用（`b` 层 `300+i`）。
    pub const fn is_disabled_by_flag(&self) -> bool {
        self.flags & 4 != 0
    }
    /// `flags & 0x80000000`：隐藏（四层全 `Show(0)`，键盘导航跳过）。
    pub const fn is_hidden_by_flag(&self) -> bool {
        self.flags & 0x8000_0000 != 0
    }
    /// `flags & 0x80`：静音（`sub_402DB0` 的悬停/点击系统音被抑制）。
    pub const fn is_sfx_muted_by_flag(&self) -> bool {
        self.flags & 0x80 != 0
    }
    /// `flags & 0x40`：点击音改在鼠标按下时播（`0x4023F0`），松开时不再播（`0x4024B0`）。
    /// 注意：Map 类 `0x410CA0` 进入 phase 3 的条件是 `this[13]==6`（`0x410D42`），
    /// 而 `0x40` 只在状态 4 让 `sub_401DF0` 有返回；所以它在 map 里**不等于** mouse-down 确认。
    pub const fn plays_click_on_mouse_down(&self) -> bool {
        self.flags & 0x40 != 0
    }
    /// `flags & 0x10`：即使 `&4` 禁用，`sub_402130` 仍把 `100+i` 常态图 `Show(1)`。
    pub const fn keeps_normal_when_disabled(&self) -> bool {
        self.flags & 0x10 != 0
    }
    /// `flags >> 16`：真实数据里换块按钮的目标块号。**原版不读它**（`0x410CA0` 直接把
    /// `sub_401CD0` 返回的按钮下标 0..3 当块号）；保留只作数据核对诊断。
    pub const fn target_block_hi16(&self) -> u32 {
        self.flags >> 16
    }
    /// 静止态要画的图：优先 `1xx`；没有则退到 `3xx`（静态/禁用按钮带这个）。
    pub fn idle_sprite(&self) -> Option<&str> {
        self.sprites[0].as_deref().or(self.sprites[2].as_deref())
    }
    /// 悬停态：`2xx`；没有就用静止态。
    pub fn hover_sprite(&self) -> Option<&str> {
        self.sprites[1].as_deref().or_else(|| self.idle_sprite())
    }
    /// `&1` 矩形判据使用的 `200+i`（`sub_401DB0` 读 `this[18]` = focus 图）；没有则 None
    /// （原版 `GetRect` 失败 → 该按钮不进矩形命中）。
    pub fn rect_hit_sprite(&self) -> Option<&str> {
        self.sprites[1].as_deref()
    }
    /// 原版 `0x402130`（`sub_402130`，伪 C 797-907）：**一个按钮同一帧可以画多张图**。
    ///
    /// `focused` = `this[14]`（按钮管理器当前索引，`sub_401CD0` 维护；**永远不会指向 `&4`**）。
    /// 原版四个数组的显示规则（`0x402130` / `0x402AE0`，逐分支对照）：
    ///
    /// | 状态 | `100+i` | `200+i` | `300+i` | `400+i` |
    /// |---|---|---|---|---|
    /// | focused、可用（`this[14]==i`） | 总是画 | 画 | 不画 | `flags & 2` 时画 |
    /// | 非 focused、可用 | 画 | 不画 | 不画 | `flags & 8` 时画 |
    /// | `&4` 禁用 | 不画 | 不画 | 画 | `flags & 8` 时画 |
    ///
    /// M5 更正（按 `sub_402130` 机器码 `0x4021A3..0x4021E6` / `0x40227F..`）：
    /// * `&0x10` 在**非悬停分支**确实被读：`&4` 禁用时若 `&0x10` 置位，`100+i` 仍 `Show(1)`
    ///   （不是 docs/93 说的死代码/悬停分支）；
    /// * 禁用时显隐为 `100+i`(仅 `&0x10`)、`300+i`、`400+i`(仅 `&8`)；focus `200+i` 始终隐藏；
    /// * `&0x80000000` 隐藏优先于一切（四层全 Show(0)）；
    /// * 若 `disabled` 仅在空槽强制置位（`0x410CA0` 把 flags 整个改写成 4）→ 无 `&0x10`。
    ///
    /// pressed 状态 4/5/6 **没有专属图层**：`sub_402130` 只看 `flags` 和 `this[14]`（焦点），
    /// 不看 `this[13]`（状态）；所以按住期间仍是 focused 的 `100+i`+`200+i`(+`400+i` if `&2`)。
    pub fn visible_sprites(&self, focused: bool, disabled: bool, empty_row: bool) -> Vec<&str> {
        let mut out = Vec::new();
        // 空槽：`0x410CA0` 13226-13231 把 `flags[4+row]` **整个改写成 4**（清掉 0x10/0x8/高位），
        // 所以这里用覆盖后的有效标志，而不是只把 disabled 置 true。
        let flags = if empty_row { 4 } else { self.flags };
        if flags & 0x8000_0000 != 0 {
            return out;
        }
        let mut push = |slot: usize| {
            if let Some(n) = self.sprites[slot].as_deref() {
                out.push(n);
            }
        };
        if disabled {
            if flags & 0x10 != 0 {
                push(0); // 100+i：禁用但保留常态图（&0x10）
            }
            push(2); // 300+i
            if flags & 8 != 0 {
                push(3); // 400+i
            }
        } else if focused {
            push(0); // 100+i（底图）
            push(1); // 200+i（悬停图叠在 100+i 上，图头 priority 大 1）
            if flags & 2 != 0 {
                push(3);
            }
        } else {
            push(0);
            if flags & 8 != 0 {
                push(3);
            }
        }
        out
    }
}

/// `map.tbl [BLOCKn]` 一块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDef {
    /// 段名序号 1..4（`BLOCK1` → 1）。
    pub section_no: u32,
    /// `BLOCKNO`（0..3；= state[3]）。
    pub block_no: u32,
    pub base_max: u32,
    /// `BASE0..BASE{BASEMAX-1}`：底图（M1 用 `BASE0`；`BASE1` 留给 M2）。
    pub bases: Vec<String>,
    pub btn_max: u32,
    pub path: String,
    pub buttons: Vec<MapButton>,
    /// 块级三行说明（`[BLOCKn] COM_1..3`）。
    pub com: [String; 3],
    /// 块级 `FACE`（`0x4115F0` a3<4 或 a3>=BTNMAX 分支的 `GetIntFromKey(..., aFace)`）。
    /// 实测 4 个 BLOCK 都没有这个键 → 0（原版 `0x411480(0)` = 关掉 MINIFACE）。
    pub face: u32,
    /// 块级 `SPEAKER`（同上；实测 4 个 BLOCK 都没有 → 0）。
    pub speaker: u32,
    /// `11xx..16xx` 坐标表（key = 4 位数字后缀，value = 逗号分隔的整数）。
    /// M1 只解析；小人绘制是 M2。
    pub chara_coords: BTreeMap<u32, Vec<i32>>,
}

impl BlockDef {
    /// `BASE0`（`docs/136`：`pmflr00.t32`）。
    pub fn base0(&self) -> Option<&str> {
        self.bases.first().map(String::as_str)
    }
    /// `BASE1`（`PMPBASE0..3.T32`）。
    pub fn base1(&self) -> Option<&str> {
        self.bases.get(1).map(String::as_str)
    }
}

/// 解析后的 `map.tbl`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapTable {
    /// `[MAP] PATH`（例 `dat\gadat032.pak+`）。
    pub map_path: String,
    /// `[MAP] BASE`（例 `PMBASE.TBM`）。
    pub map_base: String,
    pub windows: MapWindows,
    /// `[CHARA]`：`{槽}_{表情}` → 文件（19 条）。
    pub chara: BTreeMap<String, String>,
    /// `BLOCK1..4` 按段名序。
    pub blocks: Vec<BlockDef>,
}

impl MapTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let tbl = fmt_tbl::Iidx::parse(bytes).map_err(|e| format!("map.tbl 解析失败：{e}"))?;
        let map_path = entry_text(&tbl, "MAP", "PATH").unwrap_or_default();
        let map_base = entry_text(&tbl, "MAP", "BASE").unwrap_or_default();

        let mut digits: [String; 10] = Default::default();
        for (d, slot) in digits.iter_mut().enumerate() {
            *slot = entry_text(&tbl, "ADV", &d.to_string()).unwrap_or_default();
        }
        let windows = MapWindows {
            path: entry_text(&tbl, "ADV", "PATH").unwrap_or_default(),
            talk_win: entry_text(&tbl, "ADV", "TALK_WIN").unwrap_or_default(),
            face_win: entry_text(&tbl, "ADV", "FACE_WIN").unwrap_or_default(),
            place_win: entry_text(&tbl, "ADV", "PLACE_WIN").unwrap_or_default(),
            time_win: entry_text(&tbl, "ADV", "TIME_WIN").unwrap_or_default(),
            semicolon: entry_text(&tbl, "ADV", "SEMICOLON").unwrap_or_default(),
            digits,
        };

        let mut chara = BTreeMap::new();
        for e in tbl.entries_in("CHARA") {
            if let Some(name) = e.name {
                chara.insert(name.to_string(), text(e.value));
            }
        }

        let mut blocks = Vec::with_capacity(4);
        for n in 1..=4u32 {
            let section = format!("BLOCK{n}");
            // 段不存在：保留一个空块（`open` 会报错），不在这里 panic。
            let base_max = entry_int(&tbl, &section, "BASEMAX").unwrap_or(0).max(0) as u32;
            let mut bases = Vec::new();
            for i in 0..base_max {
                bases.push(entry_text(&tbl, &section, &format!("BASE{i}")).unwrap_or_default());
            }
            let btn_max = entry_int(&tbl, &section, "BTNMAX").unwrap_or(0).max(0) as u32;
            let mut buttons = Vec::with_capacity(btn_max as usize);
            for i in 0..btn_max {
                let flags = entry_int(&tbl, &section, &format!("{i:03}"))
                    .unwrap_or(0)
                    .max(0) as u32;
                let mut sprites: [Option<String>; 4] = Default::default();
                for (k, slot) in sprites.iter_mut().enumerate() {
                    let key = format!("{}", (k + 1) * 100 + i as usize);
                    *slot = entry_text(&tbl, &section, &key).filter(|s| !s.is_empty());
                }
                let extra = entry_int(&tbl, &section, &format!("{}", 500 + i as usize))
                    .and_then(|v| u32::try_from(v).ok());
                buttons.push(MapButton { flags, sprites, extra });
            }
            let mut com: [String; 3] = Default::default();
            for (k, slot) in com.iter_mut().enumerate() {
                *slot = entry_text(&tbl, &section, &format!("COM_{}", k + 1)).unwrap_or_default();
            }
            let face = entry_int(&tbl, &section, "FACE").unwrap_or(0).max(0) as u32;
            let speaker = entry_int(&tbl, &section, "SPEAKER").unwrap_or(0).max(0) as u32;
            let mut chara_coords = BTreeMap::new();
            for e in tbl.entries_in(&section) {
                let Some(num) = e.name.and_then(parse_coord_key) else {
                    continue;
                };
                let vals: Vec<i32> = text(e.value)
                    .split(',')
                    .filter(|p| !p.trim().is_empty())
                    .filter_map(|p| p.trim().parse::<i32>().ok())
                    .collect();
                chara_coords.insert(num, vals);
            }
            blocks.push(BlockDef {
                section_no: n,
                block_no: entry_int(&tbl, &section, "BLOCKNO").unwrap_or(i64::from(n - 1)) as u32,
                base_max,
                bases,
                btn_max,
                path: entry_text(&tbl, &section, "PATH").unwrap_or_else(|| map_path.clone()),
                buttons,
                com,
                face,
                speaker,
                chara_coords,
            });
        }
        Ok(Self {
            map_path,
            map_base,
            windows,
            chara,
            blocks,
        })
    }

    /// 按 `BLOCKNO`（= state[3]）取块。
    pub fn block(&self, block_no: u32) -> Option<&BlockDef> {
        self.blocks.iter().find(|b| b.block_no == block_no)
    }
}

/// `Face.tbl [MINIFACE]`（`0x411480`，伪 C 13521-13561）：
/// `PATH` = `dat\gadat031.pak+`；键是 `"%03d"` 格式的 FACE 号（tbi 的 `FACE=22` → `"022"`），
/// 值是脸图名（`paf02_02.t32`，102×120）。`FACE=0` → 不画（`0x411480` 开头 `if (!a2) return`）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FaceTable {
    pub path: String,
    /// 键 = 原始 3 位字符串（`"001"`, `"022"` …），值 = 图名。
    pub miniface: BTreeMap<String, String>,
}

impl FaceTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let tbl = fmt_tbl::Iidx::parse(bytes).map_err(|e| format!("Face.tbl 解析失败：{e}"))?;
        let mut miniface = BTreeMap::new();
        for e in tbl.entries_in("MINIFACE") {
            let Some(name) = e.name else { continue };
            if name.eq_ignore_ascii_case("PATH") {
                continue;
            }
            let v = text(e.value);
            if !v.is_empty() {
                miniface.insert(name.to_string(), v);
            }
        }
        Ok(Self {
            path: entry_text(&tbl, "MINIFACE", "PATH").unwrap_or_default(),
            miniface,
        })
    }

    /// `0x411480`：`wsprintf("%03d", face)` → `GetStrFromKey(MINIFACE, key)`。
    /// `face == 0` → `None`（原版 `if (!a2) return 0` 关掉脸）。
    pub fn resolve(&self, face: u32) -> Option<&str> {
        if face == 0 {
            return None;
        }
        self.miniface.get(&format!("{face:03}")).map(String::as_str)
    }
}

/// `Bg.tbl [PLACE]`（`0x411970`，伪 C 13702-13737）：
/// `PATH` = `dat\gadat032.pak+`；键是 `"%03d"` 的 **BLOCKNO**（`0..3`）→ 地名标题图
/// （`Pap000i.t32` … `Pap003i.t32`，177×15 @(39,20)，内容是「艾尔西欧鲁 A区」…）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaceTable {
    pub path: String,
    /// 原始 3 位键 → 图名。
    pub place: BTreeMap<String, String>,
}

impl PlaceTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let tbl = fmt_tbl::Iidx::parse(bytes).map_err(|e| format!("Bg.tbl 解析失败：{e}"))?;
        let mut place = BTreeMap::new();
        for e in tbl.entries_in("PLACE") {
            let Some(name) = e.name else { continue };
            if name.eq_ignore_ascii_case("PATH") {
                continue;
            }
            let v = text(e.value);
            if !v.is_empty() {
                place.insert(name.to_string(), v);
            }
        }
        Ok(Self {
            path: entry_text(&tbl, "PLACE", "PATH").unwrap_or_default(),
            place,
        })
    }

    /// `0x411970`：`wsprintf("%03d", blockno)` → `GetStrFromKey(PLACE, key)`。
    pub fn resolve(&self, block_no: u32) -> Option<&str> {
        self.place.get(&format!("{block_no:03}")).map(String::as_str)
    }
}

/// `sub_40FE80`（伪 C 12556-12619）：`P_xx` 谓词串 = `"<LHS>,<op><sep><RHS>"`。
///
/// * LHS：`sub_40FC60(this, 串)` 求值——串首字符忽略，`atoi(串+1)` 为选择子：
///   `1..3` → `*(game+776)+636` 的 3 个 dword；否则按 48 字节记录表
///   `*(game+776)+732..736` 取 `record[(n-4)/9]` 的字段（n=4..12/13..21/…/56+）；
/// * `v3[1]` = 比较符数字 `'0'..'5'` → `==, !=, <=, >=, <, >`（其他按 `>`）；
/// * `v3[2]` 是分隔符（被跳过，原版不校验）；`v3+3` 起是 RHS——首字符是数字或 `-` →
///   直接 `atoi`，否则同样交给 `sub_40FC60`。
///
/// **本移植不接 `P_xx`**：实测 `tbi_01..tbi_10` 的所有键只有 17 种
/// （`CHAR01..06, COM_1..3, FACE, ID, OFF_01..02, ON_01..02, SPEAKER, TIME`），
/// **没有任何 `P_xx`**；且 `sub_40FC60` 的取值源（`game+776+636` 与 `+732` 的 48B 记录表）
/// 属于 0x1CC 快照域，我方尚未接（M3）。`EventRow::passes` 保持失败关闭。
pub const PREDICATE_FORMAT_EVIDENCE: &str =
    "sub_40FE80: \"<LHS>,<op><sep><RHS>\"; op 0..5 = ==,!=,<=,>=,<,>; LHS/RHS 经 sub_40FC60 取值; 实测 tbi_01..10 无 P_xx 键";

/// `11xx..16xx` 坐标表键：4 位数字、首位 `1`、第二位 `1..=6`、末位 0..=9。
fn parse_coord_key(key: &str) -> Option<u32> {
    if key.len() != 4 || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let b = key.as_bytes();
    if b[0] != b'1' || !(b'1'..=b'6').contains(&b[1]) {
        return None;
    }
    key.parse().ok()
}

/// `tbi_%02d.tbl` 里的一条事件段（`{块}_{行}_{尝试}`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRow {
    pub section: String,
    /// 段名第一段 1..4。
    pub block: u32,
    /// 段名第二段 0..N-1。
    pub row: u32,
    /// 段名第三段（尝试序号，1 起；同一行按升序取第一条通过的）。
    pub attempt: u32,
    /// `TIME=HH:MM,HH:MM`。缺省 → 不命中（原版 `GetStrFromKey` 失败时缓冲清零→ 00:00,00:00 空集）。
    pub time: Option<TimeWindow>,
    /// `ON_01..` 要求的 flag 下标（值为十进制串，原版 `atoi`；范围 0..2047）。
    pub on: Vec<u32>,
    /// `OFF_01..` 要求为 0 的 flag 下标。
    pub off: Vec<u32>,
    /// `P_xx` 原始值（M1 未实现谓词 → 有任意一条就失败关闭）。
    pub predicates: Vec<String>,
    /// `ID` → SCE_ID（`id.tbl` 的 `ID_%04d`）。
    pub id: u32,
    /// `CHAR01..06` 原始值（`"0"` = 空；数字串或 `Wxx`；缺失 = None）。
    pub chars: [Option<String>; 6],
    /// `FACE`（`MINIFACE` 用的表情号；地图里暂不画）。
    pub face: u32,
    /// `COM_1..3`（GBK 已解码）。
    pub com: [String; 3],
    /// `SPEAKER` 编号。
    pub speaker: u32,
    /// `SPEAKER` 查 `adv_sys.tbl:SPEAKER` 得到的人名（缺失 = 占位）。
    pub speaker_name: String,
}

impl EventRow {
    /// 过滤规则（`sub_40FF90` 的 `LABEL_24` 一段）：
    /// `TIME` 命中 → 依次 `ON_xx` 必须为 1、`OFF_xx` 必须为 0 → `P_xx`（M1 失败关闭）。
    pub fn passes(&self, minute_of_day: u32, flags: &[u8; 256]) -> bool {
        let Some(tw) = self.time else { return false };
        if !tw.contains(minute_of_day) {
            return false;
        }
        let bit = |idx: u32| -> bool {
            let byte = idx as usize / 8;
            let shift = idx % 8;
            flags.get(byte).is_some_and(|b| (b >> shift) & 1 != 0)
        };
        if !self.on.iter().all(|&i| bit(i)) {
            return false;
        }
        // `OFF_xx`：每一条都必须为 0；任何一条为 1 → 不命中。
        if self.off.iter().any(|&i| bit(i)) {
            return false;
        }
        if !self.predicates.is_empty() {
            // M1：谓词语义未知（sub_40FE80 未读）→ 一律不生效（失败关闭）。
            return false;
        }
        true
    }
}

/// 一张 `tbi_NN.tbl`（每张 10 来段到 35 段）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TbiTable {
    pub tbi_no: u32,
    pub rows: BTreeMap<(u32, u32, u32), EventRow>,
}

impl TbiTable {
    /// `file_name(state[0])`：原版 `wsprintf("%stbi_%02d.tbl", …, state[0])`（伪 C 12916）。
    pub fn file_name(tbi_no: u32) -> String {
        format!("tbi_{tbi_no:02}.tbl")
    }

    pub fn parse(tbi_no: u32, bytes: &[u8], speakers: Option<&SpeakerNames>) -> Result<Self, String> {
        let tbl = fmt_tbl::Iidx::parse(bytes)
            .map_err(|e| format!("{} 解析失败：{e}", Self::file_name(tbi_no)))?;
        let mut rows = BTreeMap::new();
        for section in tbl.sections() {
            let Some((block, row, attempt)) = parse_section_name(section) else {
                continue;
            };
            let get = |key: &str| tbl.get(section, key);
            let time = get("TIME").and_then(|v| TimeWindow::parse(&text(v)));
            let mut on = Vec::new();
            let mut k = 1;
            while let Some(v) = get(&format!("ON_{k:02}")) {
                if let Some(n) = parse_i64(&text(v)) {
                    on.push(n.max(0) as u32);
                }
                k += 1;
            }
            let mut off = Vec::new();
            let mut k = 1;
            while let Some(v) = get(&format!("OFF_{k:02}")) {
                if let Some(n) = parse_i64(&text(v)) {
                    off.push(n.max(0) as u32);
                }
                k += 1;
            }
            let mut predicates = Vec::new();
            let mut k = 1;
            while let Some(v) = get(&format!("P_{k:02}")) {
                predicates.push(text(v));
                k += 1;
            }
            let id = get("ID").and_then(|v| parse_i64(&text(v))).unwrap_or(0).max(0) as u32;
            let mut chars: [Option<String>; 6] = Default::default();
            for (i, slot) in chars.iter_mut().enumerate() {
                *slot = get(&format!("CHAR{:02}", i + 1)).map(|v| text(v).trim().to_string());
            }
            let face = get("FACE").and_then(|v| parse_i64(&text(v))).unwrap_or(0).max(0) as u32;
            let mut com: [String; 3] = Default::default();
            for (i, slot) in com.iter_mut().enumerate() {
                *slot = get(&format!("COM_{}", i + 1)).map(text).unwrap_or_default();
            }
            let speaker = get("SPEAKER").and_then(|v| parse_i64(&text(v))).unwrap_or(0).max(0) as u32;
            let speaker_name = speakers
                .and_then(|s| s.get(speaker))
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{speaker:03}"));
            rows.insert(
                (block, row, attempt),
                EventRow {
                    section: section.to_string(),
                    block,
                    row,
                    attempt,
                    time,
                    on,
                    off,
                    predicates,
                    id,
                    chars,
                    face,
                    com,
                    speaker,
                    speaker_name,
                },
            );
        }
        Ok(Self { tbi_no, rows })
    }

    /// 某块、某行：按尝试序号升序的全部候选段（`0001`, `0002`, …）。
    pub fn candidates(&self, block: u32, row: u32) -> Vec<&EventRow> {
        self.rows
            .range((block, row, 0)..=(block, row, u32::MAX))
            .map(|(_, v)| v)
            .collect()
    }

    /// 选出某块的有效行：行数 = [`ROWS_PER_BLOCK`]，每行取**第一条**通过的候选段；
    /// 没有通过的 → `None`（该行按钮禁用/空槽）。
    ///
    /// 原版 `sub_40FF90` 外层 `v40 = 0..a6-1`、内层 `v37 = 1,2,…`（伪 C 12744-12841）。
    pub fn active_rows(
        &self,
        block_no_zero_based: u32,
        minute_of_day: u32,
        flags: &[u8; 256],
    ) -> Vec<Option<EventRow>> {
        let n = ROWS_PER_BLOCK
            .get(block_no_zero_based as usize)
            .copied()
            .unwrap_or(0);
        let block = block_no_zero_based + 1;
        (0..n as u32)
            .map(|row| {
                self.candidates(block, row)
                    .into_iter()
                    .find(|r| r.passes(minute_of_day, flags))
                    .cloned()
            })
            .collect()
    }
}

/// `{块1..4}_{行0..N-1}_{尝试1..}` → `(块, 行, 尝试)`。
fn parse_section_name(s: &str) -> Option<(u32, u32, u32)> {
    let mut parts = s.split('_');
    let block: u32 = parts.next()?.parse().ok()?;
    let row: u32 = parts.next()?.parse().ok()?;
    let attempt: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=4).contains(&block) || attempt == 0 {
        return None;
    }
    Some((block, row, attempt))
}

/// 时钟数字图元的一个字（`sub_411BB0`：`OpenGObj(ADV:数字)` → `Move(x, y)`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockGlyph {
    /// 0..9 → `ADV:0..9` 的 `PatN.t32`。
    pub digit: u8,
    /// 图元资源名（来自 `map.tbl [ADV] 0..9`）。
    pub resource: String,
    /// 左上角（640×480 游戏坐标）。
    pub x: i32,
    pub y: i32,
    /// 所属字段：0 = day，1 = hour，2 = minute（`a6` 实参）。
    pub field: u8,
}

/// `sub_411AC0` + `sub_411BB0`：把 `{day,hour,min}` 展开成数字图元（**4..6 个**，不是恒 6 个）。
///
/// 逐行照伪 C `sub_411BB0`（`reverse/ida_pseudo/GA_chs_window.c:13777-13885`）：
///
/// * `a3 = 2`（`\wsprintf("%d", …)` 取 `a5 / 10^k`）；`v10 = floor(log10(a5)) + 1`（位数）；
/// * `a6 == 2`（**minute**）→ `v11 = 0`、`v12 = 0` ⇒ **恒从 95 起画两位，十位可以是 0**
///   （`07` → `Pat0`@95 + `Pat7`@106）；
/// * 否则 `v11 = a3 - 位数`（不足位留空）：
///   * `a6 == 0`（**day**）→ `v12 = (11 * v11) >> 1` ⇒ 一位数从 `10 + 5 = 15` 起、**只画 1 个图元**
///     （day=2 → `Pat2`@15；day=12 → `Pat1`@10 + `Pat2`@21）；
///   * `a6 == 1`（**hour**）→ `v12 = 11 * v11` ⇒ 一位数从 `55 + 11 = 66` 起、只画 1 个图元
///     （hour=7 → `Pat7`@66；hour=13 → `Pat1`@55 + `Pat3`@66）；
/// * 每画一个字 `v21 += 11`（步进 11px）；digit 为 `v22 / 10^k % 10`。
///
/// `day > 99` 时钳成 99（`0x411AC0` 的 `if day <= 0x63`）。
///
/// **0 值（day/hour == 0）：一位 `'0'`，不是 `"00"`** —— 按机器码 `0x411C35..0x411C5A`
/// 复核（docs/143）：`fldlg2; fild qword a5; fyl2x` 对 `a5 == 0` 得 `log10(0) = -∞`；
/// `call 0x494D2C` 是 `fistp qword`，`-∞` 的整数不定值 = `0x80000000_00000000`；
/// 调用方只取 `EAX`（低 32 位 = 0）再 `inc ebp` ⇒ `v10 = 1` ⇒ `a3 - v10 = 1 > 0`
/// ⇒ mask `-1` ⇒ `v11 = 1` ⇒ 只画一位（day 在 `(11*1)>>1 = 5` → x=15；hour 在 `11*1` → x=66）。
/// minute（`a6==2`）恒两位。所以 00:00 是 4 个图元：`'0'@15`、`'0'@66`、`'0'@95`、`'0'@106`。
///
/// ⚠ docs/136 的 `clock_digits(2,13,7) → day「02」@(10,40)` 是示意：按伪 C，day/hour
/// **不补前导零**，day=2 是单个 `Pat2`@(15,40)。以本节为准（docs/137 §1）。
pub fn clock_glyphs(clock: GameClock, windows: &MapWindows) -> Vec<ClockGlyph> {
    let day = clock.day.min(99);
    let mut out = Vec::with_capacity(6);
    let fields = [
        (day, 10, 40, 0u8, 0u32),
        (clock.hour, 55, 58, 1u8, 1u32),
        (clock.minute, 95, 58, 2u8, 2u32),
    ];
    for (value, base_x, base_y, field, mode) in fields {
        let digits = if value >= 10 { 2 } else { 1 };
        // 原版：a6==2（minute）→ v11=0（恒两位）；其余 v11 = a3 - 位数（不足位留空）。
        let pad = if mode == 2 { 0 } else { (2 - digits) as i32 };
        let count = 2 - pad; // 实际 OpenGObj 的个数 = a3 - v11
        let start_x = match mode {
            0 => base_x + (11 * pad) / 2,
            1 => base_x + 11 * pad,
            _ => base_x,
        };
        for k in 0..count {
            let exp = (count - 1 - k) as u32; // = a3 - v11 - 1 - k
            let digit = ((value as u32) / 10u32.pow(exp)) % 10;
            out.push(ClockGlyph {
                digit: digit as u8,
                resource: windows
                    .digits
                    .get(digit as usize)
                    .cloned()
                    .unwrap_or_default(),
                x: start_x + 11 * k as i32,
                y: base_y,
                field,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_assets() -> Option<crate::assets_source::Assets> {
        match crate::assets_source::Assets::open_default() {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("跳过真资产测试：{e}");
                None
            }
        }
    }

    fn real_map() -> Option<MapTable> {
        let assets = open_assets()?;
        let Ok(bytes) = assets.read_path("map.tbl") else {
            eprintln!("跳过真资产测试：读不到 map.tbl");
            return None;
        };
        Some(MapTable::parse(&bytes).expect("map.tbl 必须能解析"))
    }

    #[test]
    fn real_map_tbl_has_four_blocks_with_expected_shape() {
        let Some(table) = real_map() else { return };
        assert_eq!(table.map_base, "PMBASE.TBM");
        assert_eq!(table.map_path, r"dat\gadat032.pak+");
        assert_eq!(table.blocks.len(), 4);
        let btn_max: Vec<u32> = table.blocks.iter().map(|b| b.btn_max).collect();
        assert_eq!(btn_max, vec![8, 8, 13, 17], "BTNMAX 实测 8/8/13/17");
        let block_no: Vec<u32> = table.blocks.iter().map(|b| b.block_no).collect();
        assert_eq!(block_no, vec![0, 1, 2, 3]);
        for b in &table.blocks {
            assert_eq!(b.base_max, 2);
            assert_eq!(b.bases.len(), 2);
            assert_eq!(b.buttons.len(), b.btn_max as usize);
            assert_eq!(b.base0(), Some("pmflr00.t32"));
            assert!(b.base1().is_some());
        }
        assert_eq!(table.blocks[0].base1(), Some("PMPBASE0.T32"));
        assert_eq!(table.blocks[1].base1(), Some("PMPBASE1.T32"));
        assert_eq!(table.blocks[2].base1(), Some("PMPBASE2.T32"));
        assert_eq!(table.blocks[3].base1(), Some("PMPBASE3.T32"));
        // 按钮图名（BLOCK1 i=0 / i=4 的实测值）
        let b = table.block(0).unwrap();
        assert_eq!(b.buttons[0].idle_sprite(), Some("pmfbt00.t32"));
        assert_eq!(b.buttons[0].hover_sprite(), Some("pmfbt00f.t32"));
        assert_eq!(b.buttons[0].sprites[2].as_deref(), Some("pmfbt00l.t32"));
        assert_eq!(b.buttons[4].sprites[0].as_deref(), Some("PMPB0_04L.t32"));
        assert_eq!(b.buttons[4].sprites[1].as_deref(), Some("PMPB0_04f.t32"));
        assert_eq!(b.buttons[4].sprites[2].as_deref(), Some("PMPB0_04.T32"));
        assert_eq!(b.buttons[4].sprites[3].as_deref(), Some("PMPOP04.t32"));
        assert!(b.buttons[4].extra.is_some());
        assert_eq!(b.buttons[0].flags, 0x4);
        assert_eq!(b.buttons[1].flags, 0x00010920);
        // 块级说明
        assert!(b.com[0].contains("A区"), "COM_1 应已按 GBK 解码：{:?}", b.com[0]);
        // 坐标表：1104=265,137
        assert_eq!(b.chara_coords.get(&1104), Some(&vec![265, 137]));
        // 共 19 条 CHARA 映射
        assert_eq!(table.chara.len(), 19);
        assert_eq!(table.chara.get("0_0").map(String::as_str), Some("pmchr0_0.t32"));
        assert_eq!(table.chara.get("1_3").map(String::as_str), Some("pmchr1_2.t32"));
        // 窗口段
        assert_eq!(table.windows.talk_win, "Pawwin.t32");
        assert_eq!(table.windows.face_win, "Pafwin.t32");
        assert_eq!(table.windows.place_win, "Papwin.t32");
        assert_eq!(table.windows.time_win, "Patwin.t32");
        assert_eq!(table.windows.semicolon, "Patsc.t32");
        assert_eq!(table.windows.digits[0], "Pat0.t32");
        assert_eq!(table.windows.digits[9], "Pat9.t32");
        assert_eq!(table.windows.path, r"dat\gadat032.pak+");
    }

    fn real_tbi(n: u32) -> Option<(TbiTable, Option<SpeakerNames>)> {
        let assets = open_assets()?;
        let name = TbiTable::file_name(n);
        let Ok(bytes) = assets.read_path(&name) else {
            eprintln!("跳过真资产测试：读不到 {name}");
            return None;
        };
        let speakers = assets
            .read_path("adv_sys.tbl")
            .ok()
            .and_then(|b| SpeakerNames::parse(&b).ok());
        Some((TbiTable::parse(n, &bytes, speakers.as_ref()).expect("tbi 必须能解析"), speakers))
    }

    #[test]
    fn real_tbi_01_fields_and_row_count() {
        let Some((tbi, speakers)) = real_tbi(1) else { return };
        assert_eq!(tbi.rows.len(), 21, "tbi_01 实测 21 段");
        let r = &tbi.rows[&(1, 0, 1)];
        assert_eq!(r.section, "1_0_0001");
        assert_eq!(r.id, 1);
        assert_eq!(r.time, Some(TimeWindow { start: 0, end: 23 * 60 + 59 }));
        assert_eq!(r.chars[0].as_deref(), Some("0"), "CHAR01=0");
        assert_eq!(r.chars[4].as_deref(), Some("1"), "CHAR05=1");
        assert_eq!(r.chars[5].as_deref(), Some("1"), "CHAR06=1");
        assert_eq!(r.face, 22);
        assert_eq!(r.com[0], "佛特：心情很好！");
        assert_eq!(r.com[1], "香草：心情很好！");
        assert_eq!(r.com[2], "");
        if let Some(sp) = speakers.as_ref() {
            assert_eq!(r.speaker_name, sp.get(r.speaker).unwrap_or(&r.speaker_name));
        }
        // 角色数：1_0 有 2 个非空 CHAR；1_1 有 3 个；1_2 有 5 个
        let nonempty = |r: &EventRow| r.chars.iter().filter(|c| matches!(c.as_deref(), Some(v) if v != "0")).count();
        assert_eq!(nonempty(&tbi.rows[&(1, 0, 1)]), 2);
        assert_eq!(nonempty(&tbi.rows[&(1, 1, 1)]), 3);
        assert_eq!(nonempty(&tbi.rows[&(1, 2, 1)]), 5);
        // 每块行数 = 3/4/6/8
        let all_min0 = [1u8; 256];
        let rows = tbi.active_rows(0, 0, &all_min0);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.is_some()), "00:00 时 tbi_01 块 0 的 3 行全部生效");
    }

    #[test]
    fn real_tbi_02_time_and_flags_and_fallbacks() {
        let Some((tbi, _)) = real_tbi(2) else { return };
        assert_eq!(tbi.rows.len(), 29, "tbi_02 实测 29 段（含回退尝试）");
        let r = &tbi.rows[&(1, 0, 1)];
        assert_eq!(r.id, 203, "ID 字段（十进制串 0203 → 203）");
        assert_eq!(r.off, vec![204]);
        assert_eq!(r.on, Vec::<u32>::new());
        assert_eq!(r.time, Some(TimeWindow { start: 12 * 60, end: 13 * 60 + 20 }));
        assert_eq!(r.com[0], "这是司令室。");
        assert_eq!(r.face, 22);
        assert!(tbi.candidates(1, 1).len() >= 2, "1_1 行有回退尝试段(0002)");
        assert_eq!(tbi.candidates(1, 1)[0].attempt, 1);
        assert!(tbi.candidates(1, 1).windows(2).all(|w| w[0].attempt < w[1].attempt));

        // 00:00 不在 12:00..13:20 → 块 0(1-based 1) 行 0 不生效
        let no_flags = [0u8; 256];
        assert!(!r.passes(0, &no_flags));
        // 12:00 且 OFF_01(=204) 为 0 → 命中
        assert!(r.passes(12 * 60, &no_flags));
        // 13:20 是右开端点 → 不命中
        assert!(!r.passes(13 * 60 + 20, &no_flags));
        assert!(r.passes(13 * 60 + 19, &no_flags));
        // 置 flag 204 → OFF 条件不满足
        let mut flags = [0u8; 256];
        flags[204 / 8] |= 1 << (204 % 8);
        assert!(!r.passes(12 * 60, &flags));

        // ON_01 行：12:00 时某行要求 flag 207=1（见 dump 1_1_0001/ON_01=…）
        let on_row = tbi
            .rows
            .values()
            .find(|r| !r.on.is_empty())
            .expect("tbi_02 至少有 ON_xx 行");
        let idx = on_row.on[0];
        let mut f2 = [0u8; 256];
        assert!(!on_row.passes(on_row.time.unwrap().start, &f2));
        f2[idx as usize / 8] |= 1 << (idx % 8);
        assert!(on_row.passes(on_row.time.unwrap().start, &f2), "ON_{idx} 必须为 1");

        // active_rows 在 12:00、无 flag：块1 只有 OFF 条件不满足的行落空
        let rows = tbi.active_rows(0, 12 * 60, &no_flags);
        assert_eq!(rows.len(), 3);
        assert!(rows[0].is_some(), "行 0 在 12:00 且 204=0 → 命中 1_0_0001");
        assert_eq!(rows[0].as_ref().unwrap().id, 203);
    }

    #[test]
    fn event_filter_time_window_edges_and_wrap() {
        let mk = |start, end| TimeWindow { start, end };
        let t = mk(12 * 60, 13 * 60 + 20);
        assert!(!t.contains(12 * 60 - 1));
        assert!(t.contains(12 * 60));
        assert!(t.contains(13 * 60 + 19));
        assert!(!t.contains(13 * 60 + 20));
        // 跨零点：23:30..02:15
        let w = mk(23 * 60 + 30, 2 * 60 + 15);
        assert!(w.contains(23 * 60 + 30));
        assert!(w.contains(23 * 60 + 59));
        assert!(w.contains(0));
        assert!(w.contains(2 * 60 + 14));
        assert!(!w.contains(2 * 60 + 15));
        assert!(!w.contains(12 * 60));
        // 相等 → 空集
        assert!(!mk(600, 600).contains(600));
        // 解析
        assert_eq!(TimeWindow::parse("23:30,02:15"), Some(mk(23 * 60 + 30, 2 * 60 + 15)));
        assert_eq!(TimeWindow::parse("bogus"), None);
    }

    #[test]
    fn event_filter_on_off_and_predicate_fail_closed() {
        let mut row = EventRow {
            section: "1_0_0001".into(),
            block: 1,
            row: 0,
            attempt: 1,
            time: TimeWindow::parse("00:00,23:59"),
            on: vec![204, 1024],
            off: vec![205],
            predicates: vec![],
            id: 203,
            chars: Default::default(),
            face: 0,
            com: Default::default(),
            speaker: 0,
            speaker_name: String::new(),
        };
        let mut f = [0u8; 256];
        assert!(!row.passes(0, &f), "ON 都未置位 → 不命中");
        f[204 / 8] |= 1 << (204 % 8);
        assert!(!row.passes(0, &f), "ON 只置了一个 → 不命中");
        f[1024 / 8] |= 1 << (1024 % 8);
        assert!(row.passes(0, &f), "ON 全为 1 且 OFF 为 0 → 命中");
        f[205 / 8] |= 1 << (205 % 8);
        assert!(!row.passes(0, &f), "OFF 为 1 → 不命中");
        f[205 / 8] &= !(1 << (205 % 8));
        row.predicates.push("xyz".into());
        assert!(!row.passes(0, &f), "P_xx（M1 未实现）必须失败关闭");
    }

    #[test]
    fn real_tbi_10_has_wrap_window() {
        let Some((tbi, _)) = real_tbi(10) else { return };
        // 1_0_0001: TIME=23:30,23:00（cross midnight）
        let r = &tbi.rows[&(1, 0, 1)];
        assert_eq!(r.time, Some(TimeWindow { start: 23 * 60 + 30, end: 23 * 60 }));
        assert!(r.time.unwrap().contains(23 * 60 + 45), "23:45 命中");
        assert!(r.time.unwrap().contains(0), "00:00 命中");
        assert!(r.time.unwrap().contains(22 * 60 + 59), "22:59 命中");
        assert!(!r.time.unwrap().contains(23 * 60 + 15), "23:15 不命中");
    }

    #[test]
    fn active_rows_uses_first_matching_attempt() {
        // 手写两条同 (block,row) 的候选：第一条不命中，第二条命中
        let mk = |attempt: u32, start: u32, end: u32, id: u32| EventRow {
            section: format!("1_0_{attempt:04}"),
            block: 1,
            row: 0,
            attempt,
            time: Some(TimeWindow { start, end }),
            on: vec![],
            off: vec![],
            predicates: vec![],
            id,
            chars: Default::default(),
            face: 0,
            com: Default::default(),
            speaker: 0,
            speaker_name: String::new(),
        };
        let mut t = TbiTable { tbi_no: 2, rows: BTreeMap::new() };
        t.rows.insert((1, 0, 1), mk(1, 12 * 60, 13 * 60, 10));
        t.rows.insert((1, 0, 2), mk(2, 0, 24 * 60 - 1, 20));
        // 24:00 之外… 用 13:30：第一条不命中（13:30 越界），第二条 [00:00,23:59) 命中
        let rows = t.active_rows(0, 13 * 60 + 30, &[0u8; 256]);
        assert_eq!(rows.len(), 3, "块 0 固定 3 行");
        assert_eq!(rows[0].as_ref().unwrap().id, 20, "回退到 attempt 2");
        assert!(rows[1].is_none() && rows[2].is_none(), "没有候选段的行 → None（禁用）");
        // 12:30：两条都命中，取第一条（attempt 1）
        let rows = t.active_rows(0, 12 * 60 + 30, &[0u8; 256]);
        assert_eq!(rows[0].as_ref().unwrap().id, 10, "多条命中取最小 attempt");
    }

    #[test]
    fn clock_glyphs_positions_and_padding_follow_411ac0() {
        let mut windows = MapWindows {
            path: String::new(),
            talk_win: String::new(),
            face_win: String::new(),
            place_win: String::new(),
            time_win: String::new(),
            semicolon: String::new(),
            digits: Default::default(),
        };
        for d in 0..10 {
            windows.digits[d] = format!("Pat{d}.t32");
        }
        // 逐行照 sub_411BB0：day/hour 不足两位留空（不补零），minute 恒两位（补零）。
        // day=2（1 位）→ 单个 Pat2@(15,40)；hour=13 → Pat1@55 + Pat3@66；minute=07 → Pat0@95 + Pat7@106。
        // 合计 5 个图元（不是恒 6 个）。docs/136 的「day「02」@(10,40)」示意已按伪 C 修正。
        let clock = GameClock { day: 2, hour: 13, minute: 7 };
        let g = clock_glyphs(clock, &windows);
        assert_eq!(g.len(), 5, "day 一位 → 少画一个图元：{g:?}");
        assert_eq!((g[0].digit, g[0].x, g[0].y, g[0].field), (2, 15, 40, 0));
        assert_eq!(g[0].resource, "Pat2.t32");
        assert_eq!((g[1].digit, g[1].x, g[1].y, g[1].field), (1, 55, 58, 1));
        assert_eq!((g[2].digit, g[2].x, g[2].y, g[2].field), (3, 66, 58, 1));
        assert_eq!((g[3].digit, g[3].x, g[3].y, g[3].field), (0, 95, 58, 2));
        assert_eq!((g[4].digit, g[4].x, g[4].y, g[4].field), (7, 106, 58, 2));
        assert_eq!(g[4].resource, "Pat7.t32");
        // 两位 day：从 10 起两位（10,21）
        let g = clock_glyphs(GameClock { day: 12, hour: 0, minute: 59 }, &windows);
        assert_eq!(g.len(), 5, "hour=0 一位 → 只画一个 0：{g:?}");
        assert_eq!((g[0].digit, g[0].x), (1, 10));
        assert_eq!((g[1].digit, g[1].x), (2, 21));
        assert_eq!((g[2].digit, g[2].x), (0, 66), "hour=0 单字 '0' 右对齐到 66");
        assert_eq!((g[3].digit, g[3].x), (5, 95));
        assert_eq!((g[4].digit, g[4].x), (9, 106));
        // day=5,hour=7,minute=0：day 单字@15、hour 单字@66、minute 两位 0@95,0@106 → 4 个图元
        let g = clock_glyphs(GameClock { day: 5, hour: 7, minute: 0 }, &windows);
        assert_eq!(g.len(), 4);
        assert_eq!((g[0].digit, g[0].x, g[0].field), (5, 15, 0));
        assert_eq!((g[1].digit, g[1].x, g[1].field), (7, 66, 1));
        assert_eq!((g[2].digit, g[2].x, g[2].field), (0, 95, 2));
        assert_eq!((g[3].digit, g[3].x, g[3].field), (0, 106, 2));
        // day=0（未 \TimeSet 的默认）：一位数 → 单个 '0'@15。按机器码 0x494D2C (`fistp qword`
        // 对 -∞ 写 0x80000000_00000000，调用方只取 EAX=0 → v10=1 → v11=1) 已钉死（docs/143）。
        let g = clock_glyphs(GameClock::from_total_minutes(None), &windows);
        assert_eq!(g.len(), 4, "00:00 → day 单 '0'、hour 单 '0'、minute 两位 '00'");
        assert_eq!((g[0].digit, g[0].x, g[0].field), (0, 15, 0));
        assert_eq!((g[1].digit, g[1].x, g[1].field), (0, 66, 1));
        assert_eq!((g[2].digit, g[2].x, g[2].field), (0, 95, 2));
        assert_eq!((g[3].digit, g[3].x, g[3].field), (0, 106, 2));
        // day>99 clamp 99 → 两位；hour=23、minute=59 → 6 个图元
        let g = clock_glyphs(GameClock { day: 200, hour: 23, minute: 59 }, &windows);
        assert_eq!(g.len(), 6);
        assert_eq!((g[0].digit, g[0].x, g[1].digit, g[1].x), (9, 10, 9, 21));
        assert_eq!((g[2].digit, g[2].x, g[3].digit, g[3].x), (2, 55, 3, 66));
        assert_eq!((g[4].digit, g[4].x, g[5].digit, g[5].x), (5, 95, 9, 106));
        // GameClock from minutes
        assert_eq!(GameClock::from_total_minutes(Some(1440 + 13 * 60 + 7)), GameClock { day: 1, hour: 13, minute: 7 });
        assert_eq!(GameClock::from_total_minutes(None), GameClock { day: 0, hour: 0, minute: 0 });
        assert_eq!(GameClock::from_total_minutes(Some(2 * 1440 + 23 * 60 + 59)).day, 2);
    }
}
