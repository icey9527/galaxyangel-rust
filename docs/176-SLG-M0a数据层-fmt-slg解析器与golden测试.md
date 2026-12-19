# 176 · SLG M0a 数据层：`fmt-slg` 解析器与 golden 测试

> 阶段：**M0a（纯数据层）**。只读解析库 + 真数据 golden 测试。
> **不含**任何战斗规则 / 状态机 / 渲染 / 音频 / 对局逻辑（M1/M2/M3 另做）；
> **未改** `apps/desktop/src/modes/adv/**`、`adv_driver.rs`、`title/**`、`map/**` 或任何运行路径。
> 基线：`HEAD = 7bf38df`（代码 `50b0da8`）。任务期间**未启动任何游戏进程**、未 commit/push/checkout/stash/add。

## 0. 结论

- 新增独立 crate **`crates/fmt-slg`**（只读、无 GPU、无 I/O、无全局状态，`#![forbid(unsafe_code)]`）。
  运行期只依赖 `fmt-tbl`（IIDX 解析）与 `codepage`（CP936/CP932 解码）；`fmt-hub` 只是
  dev-dependency，测试直接从真实 `D:\ga\Dat` 的 IPF 容器读字节（**不读 `_tmp` dump 作为输入**）。
- 覆盖：**22 张 `mpXX_Y_Z.tbl`**、**6 张 `Unit_*.idx`**、**`Wepon1.idx`**、
  **45 张被关卡引用的 `PA/PE/PN/PO_*.tbl`**、`SPAPARAM.tbl`、`Result.tbl`、
  `SLG_SE.tbl`、`SESm2Nm.tbl`、`EFSm2Nm.tbl`、`SLGF_32.tbl`、`SLGF_16.tbl`、`RMenu32.tbl`。
- 真数据 golden（无 GPU）：`cargo test -p fmt-slg` → **20 unit + 13 real_data + 1 doctest = 34 passed / 0 failed**。
  集合入口一次装入 **82 张表 / 80,843 条原始记录** 全部解析成功。
- `cargo test -p fmt-tbl --offline` 不破（19 unit + 5 real_data + 1 doctest passed，1 ignored 为原有慢测）。
  `cargo check -p desktop --bin desktop --tests` 通过；`cargo test -p desktop --bin desktop` 的
  1541 passed 复核见 §5.3。
- 发现并纠正了 `docs/171` 的 3 处数字/形态偏差（见 §4）：`SPAPARAM` 是 **189+9** 而非各 99；
  `STAGE #100..#110` 是 **11 个独立标量键**而非逗号列表；22 关引用的机师表去重后是 **45 张**
  （PA 19 / PE 21 / PN 2 / PO 3）。
- 字段语义仍有很多只能标 **B/C** 的项（数值含义、条件块 `#200..#230`、`#110..#116` 单位字段等）：
  这些全部保留原始记录，并给出按原键取值的有类型 helper；**没有编造规则含义**（见 §2、§6）。

## 1. 交付物

### 1.1 crate 结构

```text
crates/fmt-slg/
  Cargo.toml
  src/
    lib.rs          crate 文档、SlgError、re-export
    raw.rs          RawEntry（拥有所有权）、CP936 解码、标量/列表助手、RawSection（带定位的内部取值器）
    map.rs          StageTable / StageDef / UnitSpawn / SceneEntry / Faction / UnitCounts
    unit.rs         UnitIndex / UnitDef
    weapon.rs       WeaponTable / WeaponDef（14 个数值字段）
    pilot.rs        PilotTable / PilotDef
    spaparam.rs     SpaParamTable
    result.rs       ResultTable（7×6 坐标 + TOTAL + 数字贴图模板）
    se.rs           SlgSeTable / SeDef、SymbolTable（SESm2Nm/EFSm2Nm 共用）
    ui.rs           UiTable / UiSection（SLGF_32/16、RMenu32 通用多段名表）
    collection.rs   SlgTable（按文件名分派）、SlgTables（集合）、parse_table、normalize_name
  tests/
    real_data.rs    13 个真实容器 golden / 健壮性测试（无数据机器自动跳过）
```

新增文件行数（rustfmt 后）：`lib.rs` 140、`raw.rs` 374、`map.rs` 570、`unit.rs` 200、
`weapon.rs` 192、`pilot.rs` 133、`spaparam.rs` 133、`result.rs` 227、`se.rs` 244、`ui.rs` 130、
`collection.rs` 471、`tests/real_data.rs` 1807。

### 1.2 依赖与数据读取

| 项 | 说明 |
|---|---|
| `[dependencies] fmt-tbl.workspace = true` | 底层 `Iidx::parse`、`Iidx::get/get_by_index/entries_in` 等；**未改** `fmt-tbl` 任何代码 |
| `[dependencies] codepage.workspace = true` | 只用 `CodePage::Cp936.decode` / `Cp932.decode`；解析不读全局代码页状态 |
| `[dev-dependencies] fmt-hub.workspace = true` | 仅在 `tests/real_data.rs` 里用 `data_dir()` + `HubArchive::open_lazy/read_all` 读真实容器（只读、不解包到磁盘） |
| 根 `Cargo.toml` | **未改**：`members = ["crates/*", "apps/*"]` 通配已自动包含新 crate；也未加 `[workspace.dependencies]` 条目（不需要） |
| `Cargo.lock` | 自动 +9 行：新增 `[[package]] name = "fmt-slg"` 的依赖表（`codepage`、`fmt-hub`、`fmt-tbl`），无新的外部 crate 版本 |

真实文件定位（测试内用 `fmt_tbl::iidx_hash(&name.to_ascii_lowercase())` 在 `gadat000..042` 的
12 个真 IPF 容器里按 hash 查找，不写死单个容器号；实测所在容器见 §3）：

| 表 | 容器 |
|---|---|
| 22 张 `mp*.tbl`、6 张 `Unit_*.idx`、`Wepon1.idx`、45 张机师表、`SPAPARAM.tbl`、`SESm2Nm.tbl`、`SLG_SE.tbl`、`SLGF_32/16.tbl`、`RMenu32.tbl` | `gadat002.pak` |
| `Result.tbl` | `gadat000.pak` #0 |
| `EFSm2Nm.tbl` | `gadat020.pak` #318 |

### 1.3 公共 API 一览

```rust
// 按文件名分派 + 解析（名字可为裸文件名或 "dat\\gadatNNN.pak+xxx" 路径形式）
pub fn fmt_slg::parse_table(name: &str, bytes: &[u8]) -> Result<SlgTable, SlgError>;
pub fn SlgTable::parse(name: &str, bytes: &[u8]) -> Result<SlgTable, SlgError>;
pub enum SlgTable { Map(StageTable), Unit(UnitIndex), Weapon(WeaponTable), Pilot(PilotTable),
                    SpaParam(SpaParamTable), Result(ResultTable), SlgSe(SlgSeTable),
                    Symbols(SymbolTable), Ui(UiTable) }
impl SlgTable { pub fn kind(&self) -> &'static str; pub fn record_count(&self) -> usize;
                pub fn dump_summary(&self) -> String; pub fn summary_line(&self) -> String; }

// 多表集合：无 I/O、无游戏状态；键是规范化文件名（小写，去路径/pak+ 前缀）
pub struct SlgTables { /* BTreeMap<String, SlgTable> */ }
impl SlgTables {
    pub fn new() -> Self;
    pub fn insert(&mut self, name: &str, bytes: &[u8]) -> Result<&SlgTable, SlgError>;
    pub fn insert_table(&mut self, name: &str, table: SlgTable) -> Option<SlgTable>;
    pub fn get(&self, name: &str) -> Option<&SlgTable>;
    pub fn map / unit_index / weapon_table / pilot_table / spaparam / result_table /
           slg_se / symbols / ui (&self, name: &str) -> Option<&对应类型>;
    pub fn len / is_empty / names / iter / record_count / dump_summary;
}

// 各表的直接入口（只有字节、没有文件名时用）
StageTable::parse(&[u8]) -> Result<StageTable, SlgError>;
UnitIndex::parse(&[u8]) -> Result<Vec<UnitDef>, SlgError>;   // 题目约定的「段名 → UnitDef」形态
UnitIndex::from_bytes(&[u8]) -> Result<UnitIndex, SlgError>; // 包成集合条目（.units: Vec<UnitDef>）
WeaponTable::parse(&[u8]) -> Result<WeaponTable, SlgError>;
PilotTable::parse(&[u8]) -> Result<PilotTable, SlgError>;
SpaParamTable::parse(&[u8]) -> Result<SpaParamTable, SlgError>;
ResultTable::parse(&[u8]) -> Result<ResultTable, SlgError>;
SlgSeTable::parse(&[u8]) -> Result<SlgSeTable, SlgError>;
SymbolTable::parse(&[u8]) -> Result<SymbolTable, SlgError>;  // SESm2Nm / EFSm2Nm
UiTable::parse(&[u8]) -> Result<UiTable, SlgError>;           // SLGF_32/16、RMenu32
```

所有类型 `Debug + Clone + PartialEq`；集合与各表有 `dump_summary() -> String`（`SlgTables` 还实现了
`Display`，输出即 `dump_summary()`）。`SlgError` 是 `Debug + Clone + PartialEq + Eq + Display + Error`，
变体：`Iidx`、`MissingSection`、`MissingKey`、`MissingNamedKey`、`BadValue`、`BadFormat`、
`UnknownTable`、`NotFound`。解析路径**没有 `unwrap`/`expect`/索引 panic**（越界/缺键/坏数字都变
`Err`）；库内只有测试代码使用 `unwrap`。

`normalize_name(name)`：取最后一段路径（`/` 或 `\` 分隔）→ 取 `+` 之后 → `trim` → ASCII 小写。
例如 `dat\gadat002.pak+mp01_1_1.tbl` → `mp01_1_1.tbl`。

文件名分派规则（均大小写不敏感）：

| 文件名 | 分派 |
|---|---|
| `mp\d\d_\d+_\d+.tbl`（如 `mp01_1_1.tbl`） | `Map` |
| `Unit_*.idx` | `Unit` |
| `Wepon1.idx` | `Weapon` |
| `PA_/PE_/PN_/PO_*.tbl` | `Pilot` |
| `SPAPARAM.tbl` | `SpaParam` |
| `Result.tbl` | `Result` |
| `SLG_SE.tbl` | `SlgSe` |
| `SESm2Nm.tbl`、`EFSm2Nm.tbl` | `Symbols` |
| `SLGF_32.tbl`、`SLGF_16.tbl`、`RMenu32.tbl` | `Ui` |
| 其它 | `Err(SlgError::UnknownTable)` |

## 2. 类型语义与可信度

### 2.1 通用约定

- **来源**：字段语义来自 `docs/171-战斗模式SLG调研与准备报告.md` §2 与 `_tmp/survey-battle-mode/`
  的真数据 dump，并逐项用本轮直接读 `D:\ga\Dat` 的 golden 测试核实；未读消费方汇编的语义不装懂。
- **可信度等级**（与 crate 文档一致）：
  - **A**：真数据直接可见 / 同型表 100% 一致（如 `#1` 关标题、`#2` 机师名、`#10..#23` 14 字段文本）；
  - **B**：按真数据分布或报告推断，未逐条核原版消费代码（如 `#5/#6/#7/#9` 与各阵营槽数 22/22 相等）；
  - **C**：只按存储位置/形态解析，语义未证；只保证原始字节/文本可取回。
- **编码**：真实表的非 ASCII 文本是 **GBK（CP936）**。所有 `String` 字段用 `codepage::CodePage::Cp936`
  解码（ASCII 值不变），例如 `mp01_1_1 #30 = ·全歼敌军舰队`、`PA_0111 PI1000 = 塔克特·麦雅兹`。
  原始字节仍在 `RawEntry.value`；日文版（CP932）可对 `RawEntry` 用 `text_with(CodePage::Cp932)` 重新解码。
  没有用「先试 UTF-8」的启发式，避免个别 GBK 字节对碰巧是合法 UTF-8 时结果漂移。
- **原始记录**：`RawEntry { section: String, key: u32, id: u32, name: Option<String>, value: Vec<u8> }`
  = 一条 IIDX 记录的拥有所有权副本（`name.is_some()` 为 named，`None` 为 ordinal；`value` 已去结尾 NUL、
  未转码）。`RawEntry::{text,text_with,as_utf8,parse_i32,parse_u32,parse_i64,parse_f32,parse_on_off}`。
- 数值解析助手（`raw.rs`，可单测）：`parse_i64/parse_i32/parse_u32` 支持首尾空白、正负号、`0x`/`0X`
  十六进制（如 `#104 = 0x104` → 260）；`parse_f32` 拒绝 NaN/无穷/空串；`parse_i32_list::<N>` /
  `parse_f32_list::<N>` 要求**恰好 N 项**、逗号分隔；`ON`/`OFF` 只认大写原样。
- **严格性选择**：已命名的必需键缺失或类型不符 → `Err`（不会静默填默认值）；空串是合法文本值；
  未命名的键一律留在 `raw` 里，可用各类型的 `raw_entry(key)` / `text(key)` / `i32(key)` / `f32(key)`
  / `u32(key)` / `on_off(key)` 按**原 ordinal 键**取。表内所有段、所有键都在 `raw` 中——
  即使未来出现这里没列出的键也不会丢。

### 2.2 `StageTable`（`mpXX_Y_Z.tbl`）

`StageTable { stage: StageDef, scenes: Vec<SceneEntry>, aw_units, ef_units, mf_units, mo_units,
lf_units: Vec<UnitSpawn>, raw: Vec<RawEntry> }`。

- `raw`：7 段的全部记录，按「段表顺序 → 段内键升序」（`collect_raw` 遍历 `iidx.sections()` 与
  `entries_in(section)`）。含 `#200..#230` 条件块与任何未识别键。
- `get_raw(section, key) -> Option<&RawEntry>` / `value(section, key) -> Option<String>`：
  按 `(段名, ordinal 键)` 取原始记录/CP936 文本（同名键在不同段互不串味，例如 `STAGE #1=ST0111`
  与 `SCENE #1=aa01_1_1.x`）。
- `units(Faction) -> &[UnitSpawn]`、`counts() -> UnitCounts { aw, ef, mf, mo, lf }`、
  `UnitCounts::{total, combat_total}`（`combat_total = total - lf`）。
- `scenes: Vec<SceneEntry { key: u32, value: String }>`（按 key 升序，键稀疏）。`#1` = 场景 `.x`
  名（A）；其余键语义未细读（C），都保留。

`StageDef`（键 → 字段）：

| 键 | 字段 | 类型 | 真数据样例 / 说明 | 等级 |
|---|---|---|---|---|
| `#1` | `title` | `String` | `ST0111`（关标题） | A |
| `#2`, `#3` | `num_2`, `num_3` | `i32` | `32,32` / `48,48` / `64,64`；语义未证 | C |
| `#5` | `aw_count` | `i32` | 22/22 张 = `AW_UNIT` 槽数（`#5` 即我方初始数） | B |
| `#6` | `ef_count` | `i32` | 22/22 张 = `EF_UNIT` 槽数 | B |
| `#7` | `mf_count` | `i32` | 4 张有 MF 的表（mp04_1_1/04_1_2/07_1_1）= 5 = MF 槽数 | B |
| `#8` | `num_8` | `i32` | 22 张全 0；语义未证 | C |
| `#9` | `mo_count` | `i32` | 3 张有 MO 的表（mp03_1_1=1、mp05_1_1=15、mp07_1_1=1）= MO 槽数 | B |
| `#10` | `boss_model` | `String` | `MU103`（旗舰/模型 id） | B |
| `#11` | `boss_pos` | `[f32;3]` | `125,-16,523`（3D 坐标） | B |
| `#20`, `#21` | `param_20`, `param_21` | `i32` | 真数据全 `15` / `50`；语义未证 | C |
| `#25..#29` | `switches_25_29` | `[Option<bool>;5]` | 下标 `key-25`；真数据 **缺 `#28`**（恒 `None`）。`#25` 仅 mp07_1_1=ON，`#29` 仅 mp11_1_1=ON，`#26/#27` 多数 ON | C |
| `#30..#35` | `win_texts` | `[String;6]` | 胜利/目标条件**显示文本**；空串=未用。如 `·全歼敌军舰队` | A（文本）/ B（归类） |
| `#36..#38` | `lose_texts` | `[String;3]` | 失败条件文本。`#36=·艾尔西欧鲁被破坏`（多数）、`#37=·时间耗尽`（**mp06_1_2 为空**）、`#38` 全空 | A（文本）/ B（归类） |
| `#50..#54` | `pilot_tables` | `[String;5]` | 依次 PA / PE / PN / 空 / PO；空串=该关不用 | A |
| `#60..#64` | `unit_indices` | `[String;5]` | 如 `Unit_AW1.idx`、`Unit_EF1.idx`、`Unit_MF1.idx`、空、`Unit_MO1.idx` | A |
| `#70` | `weapon_table` | `String` | 真数据恒 `Wepon1.idx` | A |
| `#77`, `#78` | `mox_77`, `mox_78` | `String` | `ob41.mox`, `ob01.mox` | A（值）/ C（用途） |
| `#80`, `#81`, `#82` | `x_80`, `x_81`, `x_82` | `String` | `hk01_1_1.x` / `NULL` / `NULL`；`#81` 有的表是 `hy*.x`，`#82` 有的表是 `hg*.x` | A（值）/ C（用途） |
| `#84` | `dm_table` | `String` | `dm01_1_1.tbl` | A（值）/ C（用途） |
| `#85`, `#86` | `dm_face_32`, `dm_face_16` | `String` | `dmface32.tbl`, `dmface16.tbl` | A（值）/ C（用途） |
| `#87` | `au_x` | `String` | `au01_1_1.x` | A（值）/ C（用途） |
| `#92` | `num_92` | `i32` | 22 张全 `64`；语义未证 | C |
| `#93` | `bgm` | `String` | `BGM_S02.wav` … `BGM_S07.wav` | A（值） |
| `#94`, `#95` | `se_94`, `se_95` | `String` | `SLGSE_riper_`, `SLGSE_supply_` | A（值） |
| `#100..#110` | `float_params_100_110` | `[f32;11]` | **11 个独立键**（每键一个标量），下标 `key-100`；如 `0.4,0.5,0.005,0.015,0.1,0.5,10,0.5,0.3,0.5,0.5`；语义未证 | C |
| `#120..#122` | `effects_120_122` | `[String;3]` | `EffectsA/B/C.tbl` | A（值）/ C（用途） |
| `#123..#125` | `db_123_125` | `[String;3]` | `dbA/B/C0111.tbl` | A（值）/ C（用途） |
| `#4`, `#28` | — | — | **22 张真表都没有这两个键**；`get_raw` 返回 `None`，不伪造 | 实测 |
| `#200..#230` | — | — | 22 张表 31 个键全部存在（值随关变化，如 mp01_1_1 `#200=ON #220=ON #221=AND #222=MU103 #230=0`）；语义/触发器未读 → **仅 raw + `get_raw/value` 访问**（C） | C |

`StageDef` 辅助：`switch(key)`（只对 `25..=29` 返回 `Option<bool>`）、`condition_texts()`（把
`win_texts`+`lose_texts` 里的非空文本收集成 `Vec<&str>`）。

### 2.3 `UnitSpawn`（`AW_UNIT/EF_UNIT/MF_UNIT/MO_UNIT/LF_UNIT` 段）

`base_key = 100 + 20*n`，`slot = n`；一组取 `+0..+16` 共 17 个 ordinal 键；`raw` = 本组 17 条记录
（键 `base+0..base+16` 升序；本组若出现更多键也一并放入）。`entry(offset)` / `text(绝对键)`。

| 偏移 | 字段 | 类型 | 真数据样例（mp01_1_1 AW[0] / EF[0]） | 等级 |
|---|---|---|---|---|
| `+0` | `unit_id` | `String` | `MU100` / `MU201`；我方 `MU1xx`、敌方 `MU2xx`、物件 `MU8xx` | A |
| `+1` | `unit_type` | `String` | `UN1001` / `UN2107`（→ `Unit_*.idx` 段名） | A |
| `+2` | `pilot_id` | `String` | `PI1001` / `PI2001`（→ 机师表段名） | A |
| `+3` | `status` | `String` | 真数据全 `NULL`；语义未证 | C |
| `+4` | `display_name` | `String` | `GA001` / `ENEMY01`；mp03_1_1 AW[0]=`Elsior` | A |
| `+5` | `matrix` | `[f32;16]` | 16 个逗号分隔浮点，4×4 世界矩阵，按存储顺序；如 AW[0] 第 0 项 `0.618409`、第 12..15 项 `-21800,-500,-26000,1` | A（形态）/ B（行列约定未用汇编核） |
| `+6` | `vec2` | `[f32;2]` | 多 `0.0,-1.0`，EF[8..12] 有 `-90.0,-1.0` / `-140.0,-1.0`；语义未证 | C |
| `+7..#9` | `ints_7_9` | `[i32;3]` | 真数据全 0；语义未证 | C |
| `+10` | `on_off_110` | `bool` | AW 真数据 ON；EF/MO 真数据 OFF | B |
| `+11` | `action` | `String` | 初始指令文本：`攻击` / `移动` / `待机`（GBK 解码） | A（文本）/ B（规则语义） |
| `+12` | `target_id` | `String` | 攻击时是 `MU###` 目标 id；移动时是第 1 个坐标分量（`9000`）；待机 `0` | A（文本）/ B（按指令解释） |
| `+13` | `int_113` | `i32` | 移动时第 2 个坐标分量（如 mp03_1_1 `3000`）；否则多为 0 | B |
| `+14` | `flags_114` | `[i32;8]` | 8 项整数标志串，如 `1,1,0,0,0,0,0,0`；语义未证 | C |
| `+15` | `value_115` | `i32` | 真数据 0/300/500/1000/3500…；疑似速度/高度等，未证 | C |
| `+16` | `on_off_116` | `bool` | 我方真数据 OFF；敌方/物件部分 ON | B |

`UnitSpawn` 的 17 个键全部必需；缺任意一个 → `Err(MissingKey { section, key })`。
单位段里若混入 named 记录不会进组（仍留在表级 `raw`）。

真数据中 `LF_UNIT` 在 22 张表全是空段（0 条记录）→ `lf_units = []`，但段本身存在、parser 仍要求它存在。

### 2.4 `UnitIndex` / `UnitDef`（`Unit_*.idx`）

`UnitIndex { units: Vec<UnitDef> }`；`UnitIndex::parse(bytes) -> Result<Vec<UnitDef>, SlgError>`
（段表顺序，每个 `UNxxxx` 段一个 `UnitDef`）；`UnitIndex::from_bytes(bytes) -> Result<UnitIndex>`
给集合用；`get(code)`、`len/is_empty/iter/record_count/dump_summary`。
注意段名 `UN1f00` 的 `f` 是小写（原样保留）。

`UnitDef`（每段一个单位）：

| 键 | 字段 | 类型 | 真数据样例（UN1000） | 等级 |
|---|---|---|---|---|
| 段名 | `code` | `String` | `UN1000`（= 单位代码） | A |
| `#1` | `id` | `String` | `UN1000`（与段名一致） | A |
| `#2` | `name` | `String` | `艾尔西欧鲁` | A |
| `#3` | `series` | `String` | `SI11`（敌 `SI20`、物件 `SI80`、商船 `SI30`） | A（值）/ C（含义） |
| `#4` | `class_code` | `String` | `CL01`（纹章机 `CL02`、巡洋舰 `CL11`、战斗机 `CL13` …） | A（值）/ C（含义） |
| `#5` | `role` | `String` | `挖掘用航母` | A |
| `#10` | `field_10` | `i32` | `780`（UN1001=`50`、UN1500=`300`…）；语义未证（疑似耐久） | B/C |
| `#11` | `field_11` | `i32` | `240`（UN1000）、`50`、`28`…；语义未证 | B/C |
| `#15` | `color_15` | `[i32;3]` | `255,255,64`（RGB） | A（值） |
| `#20/#21/#22` | `mox` | `[String;3]` | `ou01A.mox`, `ou01B.mox`, `ou01C.mox`；**6 张表 57 个单位全部 3 个非 NULL `.mox`** | A |
| 键 `308+20k` 的值 | `weapons` | `Vec<String>` | 武器槽 `WE###`（按槽号升序）；UN1000 9 个：`WE001,WE002,WE003,WE004×6`；MO/MF 单位没有武器槽 | A |
| 其余 | `raw` | `Vec<RawEntry>` | 每段全部记录（UN1000 236 条）：`#30..#33` 贴图、`#40..#56` 特效符号、`#70..#76` SE 符号、`#100/#102/#104/#110..#120/#130..#134` 数值、`#150..#190` 字符串、`#300+20k..` 炮塔/武器槽、`#799..#932` 推进器等全部保留 | A（原样） |

按原键访问：`raw_entry(key)` / `text(key)` / `i32(key)` / `u32(key)` / `f32(key)` / `on_off(key)`。
样例：`UN1000.i32(100)=80000`、`i32(102)=80000`、`i32(104)=1500`、`u32(120)=0x397`、
`f32(132)=0.10`、`text(150)="pgmuinf0.t32"`、`text(300)="ou01_Turret_01"`、`text(308)="WE001"`、
`on_off(305)=false`、`on_off(345)=true`、`raw.len()=236`。

### 2.5 `WeaponTable` / `WeaponDef`（`Wepon1.idx`）

`WeaponTable { weapons: Vec<WeaponDef> }`；`parse(bytes)`、`get(code)`、`len/is_empty/iter/record_count/dump_summary`。

`WeaponDef`（一个 `WE###` 段）：

| 键 | 字段 | 类型 | 真数据样例（WE001 / WE104 / WE002） | 等级 |
|---|---|---|---|---|
| 段名 | `section` | `String` | `WE001` | A |
| `#1` | `code` | `String` | `WE001`（与段名一致） | A |
| `#2` | `type_code` | `String` | `BS1F` / `SA1F` / `MS1F` | A（值）/ C（含义） |
| `#3` | `name` | `String` | `光束炮` / `必杀技` / `反舰导弹` | A |
| `#4/#5/#6` | `mox` | `[String;3]` | WE001 全 `NULL`；WE002 `oe402A/B/C.mox` | A（值） |
| `#7` | `category` | `String` | `WC04` / `WC02` | A（值）/ C（含义） |
| `#8` | `se_fire` | `String` | `SLGSE_fire20_` / `SLGSE_sparts011_` / `SLGSE_fire13_` | A（值） |
| `#9` | `se_hit` | `String` | `SLGSE_hit01_` / `SLGSE_hit03_` | A（值） |
| `#10..#23` | `fields` | `[String;14]` | **14 个数值字段的原始文本**。WE001=`5,4000,1000,4.00,400,0.75,5,1000,0,8,0,0,0,1`；WE104=`85,64000,1500,999999,30000,1.00,1000,0,0,5,64000,800,0,0`；WE002=`35,6000,3000,30,2500,0.75,1,300,20,30,1,1,1,1` | A（原样）/ **C（逐字段战斗语义未取证，不命名）** |
| `#24` | `rgb_24` | `[i32;3]` | WE001 `136,255,240`；WE104 `128,16,255`；WE002 `189,231,251` | A（值） |
| 其余 | `raw` | `Vec<RawEntry>` | `#30/#31`、`#35..#39`、`#50..#52`、`#60..#68`（仅 40 段有）、`#100..#103`（部分段）、`#199..#213` 等 | A（原样） |

`WeaponDef` 辅助：`field(i) -> Option<&str>`、`field_i32(i)`（只认整数语法，`"4.00"` → `None`）、
`field_f32(i)`（整数/小数都可）、`raw_entry(key)`、`text(key)`、`i32(key)`、`f32(key)`。
`WEAPON_FIELD_KEYS = [10..=23]`、`WEAPON_FIELDS = 14` 为公开常量。
**没有**为 14 个字段编造名字（docs/171 只按顺序列出，未核消费方）。

### 2.6 `PilotTable` / `PilotDef`（`PA/PE/PN/PO_XXXX.tbl`）

`PilotTable { pilots: Vec<PilotDef> }`；`parse/get(code)/find_by_name/len/is_empty/iter/record_count/dump_summary`。
`PilotDef { code, id, name, raw }`：

| 键 | 字段 | 类型 | 样例（PA_0111 PI1000 / PI1001） | 等级 |
|---|---|---|---|---|
| 段名 | `code` | `String` | `PI1000`（机师代码；`PA→PI1xxx`、`PE→PI2xxx`、`PN→PI3xxx`、`PO→PI8xxx`） | A |
| `#1` | `id` | `String` | `PI1000`（与段名一致） | A |
| `#2` | `name` | `String` | `塔克特·麦雅兹` / `梅尔优·樱叶` | A |
| 其余 | `raw` | `Vec<RawEntry>` | `#3=0.00`、`#4=0`、`#5=0.20`…（PA 表每段数百条；只保留 raw + 按原键 helper） | A（原样）/ C（语义未证） |

`PilotDef` 辅助：`raw_entry(key)`、`text(key)`、`i32(key)`、`f32(key)`。

### 2.7 `SpaParamTable`（`SPAPARAM.tbl`）

`SpaParamTable { params: BTreeMap<u32,String>, xbox: BTreeMap<u32,String>, raw: Vec<RawEntry> }`。
**用 `BTreeMap` 而不是题目建议的 `HashMap`**：查询语义相同，但 dump/测试顺序确定（键升序）。

| 段 | 键数（真数据） | 键范围/样例 |
|---|---:|---|
| `PARAMS`（PC） | **189** | `#100="4000"`、`#101="1000"`、`#102="1"`、`#103="5"`、`#104="0x104"`、`#105="SLG_EFFECT_SPATTACK_GA001_000"`、`#110="1200"`、`#111="SLG_EFFECT_HIT_LargeBeam000"`、`#200="ou07A.mox"`、`#201="ou07B.mox"`、`#202="ou07C.mox"`、`#210="4000"`、`#216="SLGSE_sparts021_"`、`#230="SLGSE_sparts022_"`、`#240="oe522A01.mox"`、`#250="20000"` … 最末 `#980` |
| `SLGParamsForXBox` | **9** | 仅 `#100="10000"`、`#101="100"`、`#102="100"`、`#103="200"`、`#110="100"`、`#111="100"`、`#112="100"`、`#120="500"`、`#121="250"` |

合计 198 条（= 189 + 9，与 `raw.len()` 一致）。辅助：`get(key) -> Option<&str>`（PC）、
`get_xbox(key)`、`get_i32/get_u32/get_f32`（PC）、`get_xbox_i32`、`raw_entry(section,key)`、
`record_count()`、`dump_summary()`。值统一为 CP936 文本（`get_i32(104)=260`）。

### 2.8 `ResultTable`（`Result.tbl`）

1 段 `RESULT`，14 条记录 = 7 条 ordinal `#0..#6` + 7 条 named。

`ResultTable { cells: [[(i32,i32);6];7], total: [(i32,i32);6], num_r, num_s, num_y, hyphen, path,
result_rat: String, raw: Vec<RawEntry> }`；`cell(row,col)`、`raw_named(name)`、`dump_summary()`。
`RESULT_ROWS=7`、`RESULT_COLS=6` 为公开常量。

| 键 | 字段 | 真值 |
|---|---|---|
| ordinal `#0` | `cells[0]` | `{207,125}{260,125}{330,125}{400,125}{489,125}{542,125}` |
| ordinal `#1` | `cells[1]` | 同上 y=157 |
| ordinal `#2` | `cells[2]` | y=189 |
| ordinal `#3` | `cells[3]` | y=221 |
| ordinal `#4` | `cells[4]` | y=253 |
| ordinal `#5` | `cells[5]` | y=285 |
| ordinal `#6` | `cells[6]` | `{207,317}…{542,317}`（第 6 行 y=317） |
| named `TOTAL` | `total` | `{207,368}{260,368}{330,368}{400,368}{489,368}{542,368}` |
| named `NUM_R` | `num_r` | `ppnumr%1d.t32` |
| named `NUM_S` | `num_s` | `ppnums%1d.t32` |
| named `NUM_Y` | `num_y` | `ppnumy%1d.t32` |
| named `HYPHEN` | `hyphen` | `pphyp.t32` |
| named `PATH` | `path` | `dat\gadat032.pak+` |
| named `RESULT`（与段同名） | `result_rat` | `ppscr00.rat` |

坐标解析 `parse_coord_list::<N>` 要求恰好 N 组 `{int,int}`、整串消费完（容忍空白/负数；多组、少组、
缺括号、非数字→`None`→`BadValue`）。

### 2.9 `SlgSeTable` / `SeDef`、`SymbolTable`（`SLG_SE.tbl`、`SESm2Nm.tbl`、`EFSm2Nm.tbl`）

- `SlgSeTable { groups: Vec<SeDef>, settings: BTreeMap<String,String>, raw: Vec<RawEntry> }`
  1 段 `SoundElements`，**518 条 = 512 ordinal（64 组 × 8 键）+ 6 named**。
  - `SeDef { index, base_key, file: String, fields: [String;7], raw: Vec<RawEntry> }`：
    `base_key = 0,10,…,630`；`index = base_key/10`（0..=63）；`#0` = 波形名（`ses_0201.wav` /
    `seb_0101.wav`，均 `.wav`）；`#1..#7` = 7 个参数原始文本（如组 0：`3,0,0,0,0,0,0`；组 62/63：
    `1,360,360,0,800,1200,0.1`）。`field(i)` / `field_i32(i)` / `field_f32(i)` / `entry(offset)`。
  - `settings`：`Path="Dat\gadat012.pak+"`、`Distance="1.0"`、`Num="64"`、`Rolloff="4.0"`、
    `Doppler="2.5"`、`VOICE="65"`；`setting(key)`、`setting_i32`、`setting_f32`。
  - 组键偏移必须 0..=7 齐全（真数据全有）；每组 `raw.len()==8`。
- `SymbolTable { section: String, map: BTreeMap<String,u32>, raw: Vec<RawEntry> }`（`SESm2Nm` 与
  `EFSm2Nm` 共用）：`parse` 要求恰好 1 段、全部 named、值可解析 `u32`；`get(symbol)`、
  `symbols_for(number)`、`len/is_empty/dump_summary`。

| 表 | 段名 | 记录数 | 样例映射 |
|---|---|---:|---|
| `SESm2Nm.tbl` | `SE_Symbol2Number` | 64 | `SLGSE_focus_=0`、`SLGSE_cancel_=1`、`SLGSE_riper_=17`、`SLGSE_supply_=18`、`SLGSE_sparts011_=19`、`SLGSE_flying01_=27`、`SLGSE_fire20_=54`、`SLGSE_turret02_=63`（编号 0..63 一一对应） |
| `EFSm2Nm.tbl` | `EFFECT_Symbol2Number` | 320 | `SLG_EFFECT_DESTROY_MiddleExplosion006=316`、`SLG_EFFECT_THRUSTER_LargeMissile000=240`、`SLG_EFFECT_THRUSTER_LargeObject000=200`、`SLG_EFFECT_Barriar_000=820`、`SLG_EFFECT_HIT_LargeBeam000=0`、`SLG_EFFECT_MUZZLE_LargeBeam000=101`、`SLG_EFFECT_SPATTACK_Ready000=500`、`SLG_EFFECT_DESTROY_MinimumExplosion000=330`、`SLG_EFFECT_Recovery_000=650`（编号不连续，最大 ≥820） |

### 2.10 `UiTable` / `UiSection`（`SLGF_32.tbl`、`SLGF_16.tbl`、`RMenu32.tbl`）

`UiTable { sections: Vec<UiSection> }`（IIDX 段表顺序 = 段哈希升序，**不是** docs 的列举顺序）；
`UiSection { name, entries: BTreeMap<u32,String>, raw: Vec<RawEntry> }`。
`section(name)`、`get(section,key)`、`count(section)`、`record_count()`、`section_names()`、
`UiSection::get/len/is_empty/raw_entry`、`dump_summary()`（段名按字典序输出，方便 32/16 对比）。
**只做通用「段 → 键 → 文本」解析**，不给具体键编 UI 语义；全部值/键/空槽都保留。

### 2.11 集合入口 `SlgTables`

- `insert(name, bytes) -> Result<&SlgTable, SlgError>`：解析并插入（失败不留下空条目；同名覆盖）。
- `insert_table(name, table)`：插入已解析表（同名覆盖返回旧值）。
- `get(name)` 与类型化访问器都按 `normalize_name` 查（大小写/路径前缀无关）。
- `dump_summary()`：头部 `SlgTables { tables=N, records=M }` + 每张表一行 `name: [Kind] records=…`
  + 每张表的明细 `===== name =====` + 该类型的 `dump_summary()`。
- `SlgTable::parse` 在未知名字时返回 `UnknownTable`；名字已知但字节不是合法 IIDX/缺键/坏值 → 对应错误。

## 3. 真数据统计（本轮从 `D:\ga\Dat` 实测）

### 3.1 22 张 `mpXX_Y_Z.tbl`（均在 `gadat002.pak`）

每张 7 段 `STAGE(97 条) / SCENE / AW_UNIT / EF_UNIT / MF_UNIT / MO_UNIT / LF_UNIT`；
记录数 = 97 + SCENE + 17 × 出生槽数。`mp06_1_11.tbl` 不存在（未当必选）。

| 文件 | pak # | 标题 `#1` | 记录 | SCENE | AW | EF | MF | MO | LF |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| mp01_1_1.tbl | 329 | ST0111 | 502 | 82 | 6 | 13 | 0 | 0 | 0 |
| mp01_2_1.tbl | 331 | ST0121 | 531 | 77 | 9 | 12 | 0 | 0 | 0 |
| mp02_1_1.tbl | 333 | ST0211 | 378 | 77 | 5 | 7 | 0 | 0 | 0 |
| mp02_2_1.tbl | 335 | ST0221 | 429 | 77 | 6 | 9 | 0 | 0 | 0 |
| mp03_1_1.tbl | 336 | ST0311 | 276 | 77 | 3 | 2 | 0 | 1 | 0 |
| mp03_2_1.tbl | 337 | ST0321 | 485 | 82 | 6 | 12 | 0 | 0 | 0 |
| mp04_1_1.tbl | 339 | ST0411 | 529 | 92 | 6 | 9 | 5 | 0 | 0 |
| mp04_1_2.tbl | 341 | ST0412 | 529 | 92 | 6 | 9 | 5 | 0 | 0 |
| mp04_2_1.tbl | 342 | ST0421 | 463 | 77 | 6 | 11 | 0 | 0 | 0 |
| mp05_1_1.tbl | 343 | ST0511 | 694 | 87 | 6 | 9 | 0 | 15 | 0 |
| mp05_2_1.tbl | 344 | ST0521 | 621 | 82 | 6 | 20 | 0 | 0 | 0 |
| mp06_1_1.tbl | 345 | ST0611 | 633 | 77 | 9 | 18 | 0 | 0 | 0 |
| mp06_1_2.tbl | 346 | ST0612 | 786 | 77 | 12 | 24 | 0 | 0 | 0 |
| mp07_1_1.tbl | 347 | ST0711 | 762 | 87 | 10 | 18 | 5 | 1 | 0 |
| mp08_1_1.tbl | 348 | ST0811 | 619 | 97 | 8 | 17 | 0 | 0 | 0 |
| mp08_2_1.tbl | 349 | ST0821 | 551 | 97 | 6 | 15 | 0 | 0 | 0 |
| mp09_1_1.tbl | 350 | ST0911 | 536 | 82 | 6 | 15 | 0 | 0 | 0 |
| mp09_1_2.tbl | 353 | ST0912 | 480 | 77 | 6 | 12 | 0 | 0 | 0 |
| mp09_2_2.tbl | 354 | ST0922 | 463 | 77 | 6 | 11 | 0 | 0 | 0 |
| mp10_1_1.tbl | 330 | ST1011 | 602 | 97 | 6 | 18 | 0 | 0 | 0 |
| mp10_2_1.tbl | 332 | ST1021 | 381 | 97 | 6 | 5 | 0 | 0 | 0 |
| mp11_1_1.tbl | 334 | ST1111 | 811 | 102 | 10 | 26 | 0 | 0 | 0 |
| **合计** | — | — | **12,061** | **1,869** | **150** | **292** | **15** | **17** | **0** |

**474 个非 LF 出生槽**（AW150 / EF292 / MF15 / MO17）= 8,058 条单位记录；加上 STAGE 2,134 条、
SCENE 1,869 条 = 12,061 条。

每关引用 #50..#54 的非空机师表去重后共 **45 张**：PA 19 / PE 21 / PN 2 / PO 3（全部在 `gadat002.pak`，
全部解析成功）。`mp01_1_1`：`PA_0111.tbl`、`PE_0111.tbl`；`mp03_1_1`：`PA_0311.tbl`、`PE_0311.tbl`、
`PO_0311.tbl`；`mp07_1_1`：`PA_0711.tbl`、`PE_0711.tbl`、`PN_0711.tbl`、`PO_0711.tbl`。

### 3.2 其它表的规模与位置

| 表 | 容器 / 索引 | 解压字节 | 段 | 记录 | 结构 |
|---|---|---:|---:|---:|---|
| `Unit_AW1.idx` | gadat002 #252 | 82,709 | 12 | 2,616 | 12 个 `UNxxxx` 段 |
| `Unit_AW2.idx` | gadat002 #262 | 82,704 | 12 | 2,616 | 同上 |
| `Unit_AW3.idx` | gadat002 #271 | 82,704 | 12 | 2,616 | 同上（UN1000 模型为 `ou11A/B/C.mox`） |
| `Unit_EF1.idx` | gadat002 #141 | 94,021 | 13 | 3,006 | `UN2101,2110,2102,2111,2112,2104,2113,2105,2114,2115,2107,2108,2109` |
| `Unit_MO1.idx` | gadat002 #282 | 15,172 | 5 | 490 | `UN8000..UN8004` |
| `Unit_MF1.idx` | gadat002 #195 | 12,215 | 3 | 381 | `UN3000,UN3001,UN3003` |
| **Unit 合计** | — | — | **57 个单位** | **11,725** | 57×3=171 个 `.mox`；364 个武器槽 → 92 个不同 `WE###` |
| `Wepon1.idx` | gadat002 #328 | 137,834 | 92 | 4,524 | 92 个 `WE###` 段；每段 14 字段 |
| `PA_0111.tbl` | gadat002 #90 | — | 5 | 1,618 | PI1000/1001/1002/1004/1500 |
| `PE_0111.tbl` | gadat002 #109 | — | 2 | 161 | PI2001/2003 |
| `PN_0411.tbl` | gadat002 #137 | — | 2 | 193 | PI3002/3003 |
| `PO_0311.tbl` | gadat002 #136 | — | 1 | 78 | PI8000 |
| 45 张机师表合计 | gadat002 | — | **191 个 PI####** | **50,641** | 每张 1–8 段 |
| `SPAPARAM.tbl` | gadat002 #311 | 6,874 | 2 | 198 | `PARAMS` 189 + `SLGParamsForXBox` 9 |
| `Result.tbl` | gadat000 #0 | 932 | 1 | 14 | 7 ordinal + 7 named |
| `SLG_SE.tbl` | gadat002 #370 | 15,037 | 1 | 518 | 64 组 × 8 键 = 512 + 6 named |
| `SESm2Nm.tbl` | gadat002 #33 | 2,754 | 1 | 64 | 全部 named |
| `EFSm2Nm.tbl` | gadat020 #318 | 18,720 | 1 | 320 | 全部 named |
| `SLGF_32.tbl` | gadat002 #357 | 10,593 | 14 | 282 | 见下 |
| `SLGF_16.tbl` | gadat002 #358 | 10,593 | 14 | 282 | 段/键结构与 32 位版一致 |
| `RMenu32.tbl` | gadat002 #398 | 6,298 | 4 | 214 | Info26 / AutoAct26 / RMenu106 / CommandForAll56 |

`SLGF_32/16` 各段记录数：`Paths 12, UnitStatus 14, TimeFont 13, ShortCut 64, MachineInfo 46, Cursor 11,
Font 11, MapInfo 9, Message 5, Console 27, SLGTexture 3, RMenu 53, Radar 8, BossMarker 6`（合计 282）。
注意 `Paths` 的键是 `10..13, 20..27`（不是从 1 起）；`BossMarker` 键 `2,3,10..13`；其余段键也不一定连续，
全部按原键保留。

集合 `SlgTables` 装入上述全部（22+6+1+45+8 = **82 张表**）实测 `record_count() = 80,843`
（12,061 + 11,725 + 4,524 + 50,641 + 1,892）。

### 3.3 引用完整性（测试内验证）

- 22 关每个单位的 `unit_type` 都在对应阵营的 `Unit_*.idx` 表里（AW→`#60`、EF→`#61`、MF→`#62`、MO→`#64`）。
- 22 关每个单位的 `pilot_id` 都在 `STAGE #50..#54` 指向的机师表里（AW→#50 PA、EF→#51 PE、MF→#52 PN、MO→#54 PO）。
- 6 张单位表的 364 个武器槽（92 个不同 `WE###`）全部能在 `Wepon1.idx` 找到。
- 22 关 `STAGE #50..#54` 引用的 45 张机师表全部能在容器里找到并解析。
- 引用到的单位类型：AW 11 种（`UN1000..1005,1500,1510,1520,1530,1540`）、EF 13 种、MF 3 种（`UN3000,3001,3003`）、MO 5 种（`UN8000..8004`）。

## 4. 与 `docs/171` 的差异 / 本轮新确认（以真数据为准）

1. **`SPAPARAM.tbl` 不是「两段各 99 条」**：真数据 `PARAMS` = **189 条**（键 `#100..#980` 稀疏）、
   `SLGParamsForXBox` = **9 条**（仅 `#100,101,102,103,110,111,112,120,121`），合计 198 条。
   `docs/171 §2.2` 与任务描述中的「各 99 条」应改为 189 + 9。
2. **`STAGE #100..#110` 是 11 个独立标量键**（每键一个浮点文本，如 `#100="0.4"`、`#101="0.5"`），
   不是逗号分隔列表；其中 `#106` 文本是 `"10"`（按 f32 解析为 10.0）。解析器按 `100+i` 逐个读。
3. **22 关引用的机师表去重为 45 张**（PA 19 / PE 21 / PN 2 / PO 3），不是 46 张。
4. **`#7` = MF 单位数、`#9` = MO 单位数** 本轮对 22/22 张做了等式断言（`#7` 在 4 张有 MF 的表上 = 5，
   `#9` 在 3 张有 MO 的表上 = 1/15/1）。它们与 `#5/#6` 一样是「初始数量」，从 B 升为 **22/22 实测一致**。
5. **`STAGE #4` 与 `#28` 在 22 张表里都不存在**：`#25..#29` 只有 25/26/27/29 四个开关，因此
   `switches_25_29[3]` 恒 `None`；`#200..#230` 31 个键则 22 张全有。
6. **`Result.tbl` 第 6 行 y=317、TOTAL y=368** 已逐格断言（7 行 y=125+32·row；6 列 x 固定）。
7. **`SLG_SE` 的 keys 是按 `#0..#7, #10..#17, …, #630..#637` 分组**（64 组，不是连续的 0..511）；
   组号 = `base/10`，末两组是 `seb_0101.wav` / `seb_0102.wav`。named 全局键 6 个。
8. **`Wepon1.idx` 的 14 个数值是混合写法**（整数与小数，如 `"4.00"`、`"0.75"`、`"1.00"`），
   按 i32 解析会失败；`field_f32(i)` 全部 92×14 可解析，`field_i32(i)` 只对整数写法返回 `Some`。
9. **`Unit_AW1/AW2/AW3` 都是 12 段 / 2616 条**、`UN1000` 名字相同，但模型名不必相同
   （AW3 的 `UN1000` 是 `ou11A/B/C.mox`）；`Unit_AW1` 的 `UN1f00` 段名是小写 `f`。
10. **MO/MF 单位没有武器槽**（Unit_MO1/MF1 的 `weapons` 全空），AW/EF 有；6 张表合计 364 个槽、92 个不同武器号。
11. **`SCENE` 段的键稀疏**（每关 77–102 条，键 1..961）；`#1` 是场景名，其他键（如 `#10=Light1`、
    `#11=255` 等）只保留 raw/`SceneEntry`，没有编含义。
12. **`SLGF_16.tbl` 的解压字节数也是 10,593**，段/键集合与 `SLGF_32.tbl` 一致（值风格不同）。

## 5. 测试与验证

### 5.1 命令与结果（本轮实测）

| 命令 | 结果 |
|---|---|
| `cargo test -p fmt-slg` | **34 passed / 0 failed**：lib unit 20、`tests/real_data.rs` 13、doctest 1 |
| `cargo test -p fmt-tbl --offline` | 19 unit + 5 real_data + 1 doctest passed；1 ignored（原有的全库 180 秒慢测，未改 fmt-tbl） |
| `cargo check -p desktop --bin desktop --tests --offline` | 通过（仅有 desktop 原有 warnings；fmt-slg 0 warning） |
| `cargo test -p desktop --bin desktop --offline` | **1541 passed / 0 failed / 10 ignored**（62.06s，与基线一致；见 §5.3） |

### 5.2 `tests/real_data.rs` 的 13 个测试

1. `all_22_maps_match_golden_counts`：22 张逐关断言段名集合/标题/记录数/SCENE/各阵营槽数、
   `#5/#6/#7/#9` 与槽数一致、17 键/单位、`#30/#36` 非空、`#37` 仅 mp06_1_2 空、记录数分解；
   合计 `(AW,EF,MF,MO,LF)=(150,292,15,17,0)`、非 LF=474。
2. `mp01_1_1_golden_details`：STAGE 全部已读键（标题/计数/`#10`/`#11`/`#20`/`#21`/开关/9 个条件文本/
   `#50..#54`/`#60..#64`/`#70`/`#77/#78`/`#80..#87`/`#92..#95`/11 个浮点/`#120..#125`）、
   `#200..#230` 全保留与取值、`#4/#28` 不伪造、SCENE 同名键不串味、AW 6 / EF 13 的 id 列表、
   AW[0] 全部 17 字段（含 16 浮点矩阵逐项）、AW[3] flags、EF[0] 全字段、EF[12]。
3. `mp03_1_1_movement_orders_and_mo_unit`：`移动 9000 3000`（`action="移动"`, `target_id="9000"`,
   `int_113=3000`）、`攻击 MU201`、`MO_UNIT` 单条（`UN8000/PI8000/OBJECT01/待机/#116=ON`）、
   `#9=1`、`#230=1`、`PO_0311.tbl`/`Unit_MO1.idx`；另含 mp05_1_1 的 15 个 MO 物件（`#9=15`）。
4. `unit_index_tables_golden`：6 张表的段数/记录数（12/2616×3、13/3006、5/490、3/381 → 57 单位 / 11,725 条）、
   每单位 3 个非 NULL `.mox`、#100 为整数、364 个武器槽 → 92 个不同 `WE###` 且全在 `Wepon1.idx`；
   UN1000 全字段与典型 raw 键（`#100=80000`、`#102=80000`、`#104=1500`、`#120=0x397`、`#150`、`#300`、`#308`、
   `#305/#345` ON/OFF、`raw.len()=236`、`#932`）；EF1/MO1/MF1 首单位；AW3 的 UN1000 模型不同。
5. `weapon_table_golden`：92 段 / 4524 条；WE001、WE104、WE002 的 `#1..#24` 与 14 字段逐项；
   `field_i32(3)=None`（`"4.00"`）、`field_f32` 全部可解析；raw 取 `#30/#50/#100/#199/#206/#213` 等；
   WE104 缺 `#199`、WE002 模型名/`se_fire`。
6. `pilot_tables_all_referenced_exist_and_known_names_decode`：45 张引用（PA19/PE21/PN2/PO3）全部
   在容器里、`fmt-tbl` 与 `fmt-slg` 都能解析；PA_0111（5 个，名字全断言）、PE_0111（2 个）、
   PN_0411（2 个）、PO_0311（1 个）的已知中文名；`find_by_name`、`f32(3)`、`i32(4)`、raw 规模。
7. `spaparam_golden`：198 / 189 / 9；Xbox 键集合；PC 与 Xbox 已知键值（含 `#104=0x104→260`、
   `#200..#202`、`#216`、`#240..#242`、`#250`）；`get_i32/get_u32/get_f32/get_xbox_i32`；
   `raw_entry` 的段区分与原始字节 `b"0x104"`。
8. `result_table_golden`：7×6 每格坐标、TOTAL、3 个数字模板、HYPHEN/PATH/RESULT、14 条 raw 的
   7 ordinal + 7 named 与 `raw_named` 取原始文本。
9. `slg_se_golden`：518 = 512 + 6；64 组每组 8 键/键基址；组 0/1/2/60/61/62/63 的文件名与参数；
   named 6 项值与 i32/f32 helper。
10. `symbol_tables_golden`：SESm2Nm 64（编号 0..63 全不同；20+ 个已知映射）、EFSm2Nm 320（9 个已知映射、
    最大编号 ≥820）。
11. `ui_name_tables_golden`：SLGF_32 与 SLGF_16 各 14 段/282 条、逐段计数、段名集合、每个键可回查 raw；
    SLGF_32 样例行（Paths/UnitStatus/Font/Console/SLGTexture/RMenu/BossMarker）；16 与 32 段/键结构一致；
    RMenu32 4 段/214 条、逐段计数与样本值。
12. `slg_tables_collection_loads_all_and_dumps_summary`：装入 82 张表（22+6+1+45+8）、
    `record_count()` 等于逐表之和、类型化访问器、大小写/路径前缀查询、缺失的 `mp06_1_11.tbl` 不伪造、
    `dump_summary` 的关键行/明细、`Display` 等价、重复插入不增加表数。
13. `malformed_inputs_and_truncations_never_panic`：空/短/坏魔数/巨大段数必为 `Err`；
    对 12 张真实表的字节做采样截断 + 末尾 64 个逐字节截断 + 反向切片，全部 `let _ = parse(...)` 不 panic；
    尾部追加垃圾字节仍可解析；改坏魔数返回 `SlgError::Iidx`。

无真实数据的机器：`Dat::open()` 在 `data_dir()` 下没有 `gadat000.pak` 时返回 `None`，13 个
real_data 测试直接 `return`（整组跳过）；20 个 unit 测试 + doctest 仍运行，覆盖数字/坐标解析、
文件名分派、空集合、损坏输入等无数据逻辑。

### 5.3 desktop 基线复核

`Cargo.lock` 因新 workspace 成员多了 9 行（仅 `fmt-slg` 包条目），按任务要求跑了一次
`cargo test -p desktop --bin desktop --offline`：

```text
running 1551 tests
test result: ok. 1541 passed; 0 failed; 10 ignored; 0 measured; 0 filtered out; finished in 62.06s
```

与任务给出的基线 **1541 passed / 0 failed / 10 ignored** 完全一致。未修改任何 desktop 源码 /
运行路径 / `adv/**`。

## 6. 未做 / 存疑（诚实边界）

- **无任何战斗规则/模拟**：不判断胜负、不执行移动/攻击、不读 AI/公式；`STAGE #30..#38` 只是文本，
  `#200..#230` 触发器/条件块只保留 raw（C）。
- **未命名的字段语义**：`StageDef` 的 `#2/#3/#8/#20/#21/#92`、`#100..#110` 浮点、`UnitSpawn` 的
  `+3/+6/+7..+9/+13..+15`、`UnitDef` 的 `#10/#11/#100..`、`WeaponDef` 的 14 字段逐项含义、
  `SeDef` 的 7 个参数、`SLG_SE` 设置项等，**只保留原始值/文本**，用 A/B/C 注释标明；没有根据
  猜测命名或写公式。后续 M0b 规则取证后可在此 crate 上增加语义 helper，不需要改原始字节解析。
- **没有解析的表**：`SCENE` 段只做键→文本（`#1` 场景名以外未细读）；`dmXX.tbl`、`dmface32/16.tbl`、
  `EffectsA/B/C.tbl`、`dbA/B/C*.tbl`、`.mox`/`.x` 未解析（不在 M0a 范围；`STAGE` 只把它们作为
  文件名字符串给出）。`SLGF_32/16` 与 `RMenu32` 是通用 `UiTable`，没有逐键 UI 语义。
- **没有 dump 工具/JSON 输出**：本 crate 提供 `dump_summary()` 文本 + `Debug`；未新增 CLI 或 JSON
  dumper（`_tmp/survey-battle-mode/iidx_peek.py` 仍可用于取证对照）。
- **没有为真实表做写入/回封**：只读；不写 `D:\ga\Dat`，不落盘解包文件。
- **CP932 日文版未用真数据验证**：解码 API 支持 `RawEntry::text_with(CodePage::Cp932)`，但 golden
  只覆盖 CP936 中文真实表；`Unit_*` 的 `UN1f00` 这类小写十六进制段名按原样保留，未做大小写归一。
- **严格性边界**：对命名键缺失/坏数字返回 `Err`（不静默 fill）；对空段合法；如果未来版本的表
  出现额外未命名键会保留在 raw 但不进类型化字段。`StageDef` 的 `#28` 若将来出现会解析进
  `switches_25_29[3]`（当前位置真数据恒 `None`）。
- **desktop 全量测试**：按任务只跑 `--bin desktop` 一次；未跑 workspace 全量 `cargo test`（未改其它 crate）。

## 7. 变更文件清单

```text
新增  crates/fmt-slg/Cargo.toml
新增  crates/fmt-slg/src/lib.rs
新增  crates/fmt-slg/src/raw.rs
新增  crates/fmt-slg/src/map.rs
新增  crates/fmt-slg/src/unit.rs
新增  crates/fmt-slg/src/weapon.rs
新增  crates/fmt-slg/src/pilot.rs
新增  crates/fmt-slg/src/spaparam.rs
新增  crates/fmt-slg/src/result.rs
新增  crates/fmt-slg/src/se.rs
新增  crates/fmt-slg/src/ui.rs
新增  crates/fmt-slg/src/collection.rs
新增  crates/fmt-slg/tests/real_data.rs
新增  docs/176-SLG-M0a数据层-fmt-slg解析器与golden测试.md（本文件）
修改  Cargo.lock（+9 行：新增 fmt-slg 包条目；无新外部 crate）
未改  根 Cargo.toml（members 通配 crates/* 已包含）、crates/fmt-tbl/**、apps/desktop/**、reverse/**、D:\ga\Dat
```

`git status -s`（交付时）：

```text
 M Cargo.lock
?? crates/fmt-slg/
?? docs/176-SLG-M0a数据层-fmt-slg解析器与golden测试.md
```

临时文件仅在 `_tmp/impl-slg-m0a-data/`（survey_*.py/txt、test*.log、desktop_test.log），未进版本库。

## 8. 复现命令与证据来源

```powershell
# 新 crate 全部测试（含真数据 golden；无 D:\ga\Dat 时 real_data 组自动跳过）
cargo test -p fmt-slg
# 只跑真数据 golden（13 个）
cargo test -p fmt-slg --test real_data
# 底层 fmt-tbl 不受影响
cargo test -p fmt-tbl --offline
# 全仓编译（含 desktop tests）
cargo check -p desktop --bin desktop --tests --offline
# Cargo.lock 变动后的 desktop 基线
cargo test -p desktop --bin desktop --offline
```

证据来源：

- `docs/171-战斗模式SLG调研与准备报告.md` §2.2/§2.4/§2.5/§5.1/§7；
- `_tmp/survey-battle-mode/`：`mp_files.json`、`maps_summary.txt`、`mp01_1_1.dump.txt`、
  `mp01_1_1.summary.txt`、`mp01_units_full.txt`、`STAGE_four.txt`、`UN1000.txt`、`unit_roster.txt`、
  `weapon_pilot_summary.txt`、`Result_tbl.dump.txt`、`SPAPARAM_tbl.dump.txt`、`SLG_SE_tbl.dump.txt`、
  `SLG_SE.summary.txt`、`SESm2Nm_tbl.dump.txt`、`EFSm2Nm_tbl.dump.txt`、`EFSm2Nm.summary.txt`、
  `SLGF_32.summary.txt`、`RMenu32.summary.txt`（**只作期望值对照，不作为测试输入**）；
- 本轮直接读 `D:\ga\Dat` 的只读 golden：`crates/fmt-slg/tests/real_data.rs`（`fmt-hub` `HubArchive`）；
  取证脚本在 `_tmp/impl-slg-m0a-data/survey_*.py`。

### 测试记录（本轮最终值）

```text
cargo test -p fmt-slg:
  unittests src\lib.rs        20 passed; 0 failed
  tests\real_data.rs          13 passed; 0 failed
  doctests                     1 passed; 0 failed
cargo test -p fmt-tbl --offline:
  unittests src\lib.rs        19 passed; 0 failed
  tests\real_data.rs           5 passed; 0 failed; 1 ignored
  doctests                     1 passed; 0 failed
cargo check -p desktop --bin desktop --tests --offline: Finished (通过)
cargo test -p desktop --bin desktop --offline:
  unittests src\main.rs     1541 passed; 0 failed; 10 ignored (62.06s)
```
