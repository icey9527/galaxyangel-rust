# 269 — Round112：code 4「到达点取胜」落地（独立开关默认关；纯函数 + 单测）

> 2026-12-25（Round 112，子代理 `impl-code4-landing`）。**未 commit / 未 push**；未做任何真实鼠标/键盘自动化。
> 起点：`HEAD=85bc231`，工作树干净；release baseline `target\release\desktop.exe` 2026-12-25 20:12:45 / 10,904,576 B / `394F9F32CCBD3261…`（重编前）。
> 依据：`docs/268`（Round111 原版取证与落地清单 §6）、`docs/250`（#221 的 `sub_431D30` 口径；dot 方向以 docs/268 为准）。
> 真数据：`D:\ga\Dat\gadat002.pak` 里的 5 个 `#82` 网格（与 `_tmp/code4/*.x` 同字节；单测直接经 `fmt-hub` 只读容器，不依赖 `_tmp`）。

## 0. TL;DR

| 项 | 结果 |
|---|---|
| 实现 | `StageRules.arrival_mus`（`#212..#219`，8 槽）+ `fmt_x::{ArrivalMesh, parse_arrival_mesh}` + `SlgScene::check_arrival()` + `load_arrival_mesh` + 独立开关 `M1_ENABLE_ARRIVAL_CODE4 = false` |
| 默认行为 | **未变**：开关关 → `judge()` 不调用 `check_arrival`、`start_with` 不读 `#82`；0111/0121 载入日志逐字不变（`describe()` 仅在到达名单非空时追加 ` arrival=[…]`，两图名单为空）；`M1_ENABLE_EXTRA_CODES` 仍 `false`；`M1_SUPPORTED_PAYLOADS` 仍 `[0x0111,0x0121]` |
| 单测 | `cargo test -p desktop --bin desktop --offline`：**1850 passed / 0 failed / 10 ignored**（基线 1846/10 → **+4**）；`cargo test -p fmt-x --test arrival --offline`：**4 passed**（合计新增 8 个 `#[test]`） |
| 真机 code=4 | **未做**（做不到：见 §5 —— 白名单钉死、默认开关必须关、5 图出生点全在区域外且 M1 不移动）。改用「真 0111 场景 + 真 `hg05_2_1.x` + 单测夹具改 `pos`」直接调 `check_arrival()` 验到 `Some(4)` |
| 回归 | 三形态 `cargo check` 全绿；`check_slg_m2_beam.py` **97/0**、`check_slg_hud.py` **102/0**、`check_slg_gate.py` **8/8**（exit 0） |
| 默认局 | 脚本内 0111 `PASS outcome=Some(Advance) frames=1806 shots=5`、0121 `PASS outcome=Some(Result) frames=2983 shots=7` —— 与旧钉一致（截图哈希由脚本钉住且全过） |
| 新 release | **2026-12-25 21:53:58 / 10,906,112 B / `E2AA8207DEE6175C5A662E127AF45090852E924B7550E46FC16EA700A8AB584C`**（`cargo build --release -p desktop --offline`） |

## 1. 改了哪些文件

| 文件 | 类型 | 内容 |
|---|---|---|
| `crates/fmt-x/src/arrival.rs` | **新** | `ArrivalMesh { points, quads, normals }`、`parse_arrival_mesh(&[u8]) -> Result<ArrivalMesh, XError>`、`ArrivalMesh::edge_dots / contains`、`normalize3`（零向量 → NaN） |
| `crates/fmt-x/src/lib.rs` | 改 | `pub mod arrival;` + `pub use arrival::{parse_arrival_mesh, ArrivalMesh};`（+2 行） |
| `crates/fmt-x/tests/arrival.rs` | **新** | 4 个 `#[test]`：自造正方形内外/边界、退化/空四边形、解析拒绝非四边形/越界、5 张真数据 golden |
| `apps/desktop/src/modes/slg/scene.rs` | 改 | `StageRules.arrival_mus` / `arrival_list()` / `#211` 原版口径；`SlgScene.arrival_mesh`；`start_with` 挂载；`judge()` 里 code 4 位置；`check_arrival()`；`load_arrival_mesh()`；`M1_ENABLE_ARRIVAL_CODE4=false`；`#[cfg(test)]` 夹具 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | 改 | 4 个 `#[test]`（名单解析 / 真网格几何 / `check_arrival` 门+名单+活着+几何 / 整条放弃+空几何） |
| `docs/269-…md` | **新** | 本文件 |

未改：`weapon*.rs`、`move.rs`、`real3d.rs`、`rules.rs`、`hud.rs`、任何 `.tbl`/数值/阈值/初值、`tools/verify/*.py`、`M1_SUPPORTED_PAYLOADS`、`M1_ENABLE_EXTRA_CODES`。

## 2. `StageRules`：名单 + `#211` 口径（`apps/desktop/src/modes/slg/scene.rs`）

- **`arrival_mus: [String; 8]`**（scene.rs:1573）：`from_table` 里 `text(t, 212 + i)` → `mu_slot`（空/`NULL`/`0` → 空串），与 `target_mus`（`#202..#209`）同一写法（scene.rs:1618-1623）。真数据 5 图实测见 §4。
- **`arrival_list()`**（scene.rs:1648）：非空槽、按槽序 —— 与 `target_list()` 同型。
- **`describe()`**（scene.rs:1656）：名单非空才追加 ` arrival=[…]`；0111/0121 的 `#212..#219` 全空 ⇒ 载入日志与旧版逐字一致（默认局 `载入 … 规则 #200=ON … #26=OFF` 实测无 `arrival=`）。
- **`#211` 口径**（docs/268 §6.1「顺手」）：`arrival_win` 由 `parse_on_off` 改为 `on_yes_on_and`（scene.rs:1592，`text().trim()` ∈ `{"YES","ON","AND"}`，原版 `sub_431D30` / `lstrcmpA` 大写常量）。真数据 22 图 `#211` 只有 `ON`/`OFF`（0111/0121 为 `OFF`）⇒ 无行为差；`YES`/`AND` 的潜伏分歧已正名。其它条件位（`#200/#201/#210/#220`）未动。
- `from_table` 由私有改 `pub(super)`（scene.rs:1582）**仅为单测**从真 STAGE 表复核名单；行为不变。

## 3. 网格解析（`crates/fmt-x/src/arrival.rs`）

### 3.1 API

```rust
pub struct ArrivalMesh {
    pub points: Vec<[f32; 3]>,   // 顶点表（= 原版 ctx+748）
    pub quads:  Vec<[u16; 4]>,   // 四边形 [a,b,c,d]（= ctx+756，文件顺序）
    pub normals: Vec<[f32; 3]>,  // 面法线（= ctx+768，**自算**）
}
pub fn parse_arrival_mesh(bytes: &[u8]) -> Result<ArrivalMesh, XError>;
impl ArrivalMesh {
    pub fn edge_dots(&self, pos: [f32; 3]) -> Vec<f32>; // 每个四边形 dot(normalize(mid−pos), N[k])
    pub fn contains(&self, pos: [f32; 3]) -> bool;      // 全部 dot > 0
}
```

### 3.2 解析（`parse_arrival_mesh`，arrival.rs:110）

- 走 `fmt_x::parse_xof(bytes)` → `XNode` 树（**不是** `extract_static_mesh`：它扇形三角化 + 逐角展开，拿不到四边形索引表）。
- 深度优先找**第一个 `kind=="Mesh"` 节点**（5 张真数据各只有一个 Mesh；原版按 `Mesh_<name>` 比较的疑点见 §8）。
- `Mesh.values` 的忠实结构（`xof_text.rs::mesh_values` 产出，二进制同形）：
  `[IntList([n]), FloatList(3n), IntList([nFaces, c0, i…, c1, i…])]`。
- 校验（严格、不静默丢面）：`FloatList.len() == 3n`；**每面 `c == 4`**（`4;a,b,c,d`，否则 `Err`）；索引 `< n` 且放得进 `u16`；面表末尾不得多整数。
- 面法线**自算**（不读文件 `MeshNormals` 的面法线）：`e1 = P[d]−P[a]`，`e2 = P[b]−P[a]`，
  `N = normalize(e2 × e1)`（`N.x = e2.y*e1.z − e2.z*e1.y`，…，与 docs/268 §2.3 同序）。
  `normalize3` 零长度 → 各分量 NaN（`0.0/0.0`），不 panic。

### 3.3 几何谓词（`contains`，arrival.rs:81）

```
for (k, q) in quads: mid = (P[q[0]] + P[q[2]]) * 0.5; d = normalize(mid − pos);
                     if !(dot(d, N[k]) > 0.0) -> false
quads 为空 -> true（原版 ctx+760 == 0 不做几何检查）
```

- `!(dot > 0.0)`：NaN / 零向量 / 越界索引 → false（原版 `fcomp` + `test ah,0x41` 把无序当「≤0 → 放弃」）。
- `mid.y` 与 `pos.y` 照减（5 图法线 y=0，`pos.y` 不影响结果，但公式照抄）。

## 4. 单测（8 个新 `#[test]`）

### 4.1 `crates/fmt-x/tests/arrival.rs`（4 passed，`cargo test -p fmt-x --test arrival --offline`）

| 测试 | 验什么 |
|---|---|
| `synthetic_square_inside_outside_boundary` | 自造 x–z 正方形「四面墙」（4 四边形、法线朝内 `(-1,0,0)/(0,0,1)/(1,0,0)/(0,0,-1)`）：内点（含 y=123）4 条 dot 全 >0 → `contains=true`；外点至少一条 ≤0 → false；**边界**（落在边 mid：`normalize(0)` → NaN）false；角点有 `==0` → false |
| `degenerate_normals_and_empty_quads_do_not_panic` | 四角同点的退化面 → 法线全 NaN、`contains=false`、不崩；越界索引 / 缺法线 → false 不崩；空 `quads` → `contains=true`（原版 ctx+760==0） |
| `parse_rejects_non_quad_and_out_of_range_index` | 三角面 `3;…` → `Err`（含「四边形」）；索引 9 越界 → `Err`（含「越界」）；无 Mesh → `Err` |
| `real_five_arrival_meshes_center_inside_and_spawn_outside` | 真数据 5 个 `.x`（`hg04_1_1/hg05_2_1/hg07_1_1/hg09_2_1/hg11_1_1`，经 `fmt-hub` 只读 IPF）：`xof 0303txt`；顶点/四边形数 **10/5、10/5、10/5、8/4、10/5**；法线 y=0 且单位；**区域中心** `(19500,19500)/(27250,27250)/(27000,−27000)/(0,29500)/(27250,27250)` → 全部 dot>0、`contains=true`；**MU100 出生点** `(-25100,0,-26300)` → 有负 dot、`contains=false` |

（真数据测试在 `D:\ga\Dat` 不可用时 `eprintln!("跳过…")` 并 return，与 `tests/real_data.rs` 同一约定；本机实测**未跳过**：`--nocapture` 无「跳过」输出。）

### 4.2 `apps/desktop/src/modes/slg/tests/mod.rs`（4 passed，计入 desktop 1850）

| 测试 | 验什么 |
|---|---|
| `arrival_mus_212_to_219_parse_from_real_stage_tables`（:6696） | 真 STAGE 表：`0x0411→[MU301..MU305]`、`0x0521→[MU100]`、`0x0711→[MU301..MU305]`、`0x0912→[MU100]`、`0x1111→[MU100]`，`#211=ON`、余槽空串、`#82` 名正确；0111/0121 `#211=OFF` 且名单空；0111 载入日志无 `arrival=`、`files_read` 无 `.x` |
| `arrival_mesh_real_five_meshes_center_inside_spawn_outside`（:6744） | 经 `Assets::read_path` 读 5 个 `#82` 真文件 → 顶点/四边形数、中心全 dot>0、出生点有负 dot（在 desktop 计数套件里再跑一遍几何） |
| `check_arrival_gates_list_alive_and_geometry`（:6789） | 真 0111 场景 + 真 `hg05_2_1.x`：`#211 OFF` → None；mesh None → None；名单不含 → None；名单空 → None；MU100 内点+名单匹配 → **Some(4)**；外点 → None；边界（边 mid）→ None；`alive=false`（内点）→ None |
| `check_arrival_whole_block_abandon_and_empty_geometry`（:6847） | 名单 `[MU100, MU101]`：MU100 内、MU101 外 → **None**（整条放弃，不是先到先胜）；只留 MU100 → Some(4)；两个都进区域 → Some(4)；名单里 MU101 已死（外点）→ Some(4)；空四边形表 + 匹配 + 活着 → Some(4) |

夹具（`#[cfg(test)]`，scene.rs:11246）：`debug_install_arrival(mesh, arrival_win, mus)` 直接改 `rules.arrival_win/arrival_mus/arrival_mesh`；`debug_units_mut()` 改 `M1Unit.pos/alive`。**只改测试夹具的 pos，不改任何真值/数值。**

## 5. 判定实现（`check_arrival`，scene.rs:4631）与真机验证

### 5.1 实现

- `judge()`（scene.rs:4508）：`6 → 7 → 1 → check_extra_codes()（2/3 骨架；M1_ENABLE_EXTRA_CODES=false → None）→ if M1_ENABLE_ARRIVAL_CODE4 { check_arrival() } → 5`。**位置：code 3 之后、code 5 之前**；`check_extra_codes()` 保持不动。
- `check_arrival()`：
  - 门：`rules.arrival_win`（`#211`）且 `arrival_mesh.is_some()`（= `ctx+744`）；否则 None。
  - 按原版循环：外层 `self.units`（AW 后 EF 的固定顺序）→ 跳过 `!alive` → 内层 8 槽按槽序 → 空槽/名字不等跳过 → `matched = true`（= v172）→ `quads.is_empty()` 则 continue → `!mesh.contains(u.pos)` → **`return None`（整条放弃）**。
  - 全部扫完：`matched` → `Some(4)`，否则 None。
  - **不**在第一个通过几何的匹配单位处提前返回（原版 `0x430016 jne 0x4300B0` 的整条放弃怪癖）。
- M1 近似：原版句柄 `(id&0xFFF, gen&0xFFFFF)` + 活链 → M1 用 `mu_id`（`eq_ignore_ascii_case`，同 `check_protected`）+ `u.alive`（hp>0）近似 `float[u+1192] <= 0`（docs/268 §2.5/§8 C4-6）。
- **独立开关** `const M1_ENABLE_ARRIVAL_CODE4: bool = false;`（scene.rs:11200）。关：`judge()` 不进该分支、`start_with` 不调用 `load_arrival_mesh`（不读 `#82`、不记 `files_read`/notes）。`M1_ENABLE_EXTRA_CODES` 仍 `false`（scene.rs:11190）。
- 挂载：`start_with` 在 `StageRules::from_table` 之后（scene.rs:2139）`if M1_ENABLE_ARRIVAL_CODE4 && rules.arrival_win { load_arrival_mesh(...) } else { None }`。`load_arrival_mesh`（scene.rs:11207）：`#82` 空/`NULL` → None + note；读失败/解析失败 → None + note（**不致命**）；成功 → `files_read.push(#82 名)` + `Some(mesh)`。

### 5.2 真机（`--debug slg --payload 0x0912 …`）**未做**，原因

1. `M1_SUPPORTED_PAYLOADS = [0x0111, 0x0121]`（scene.rs:152）**且单测 `tests/mod.rs:1288` 钉死** `assert_eq!(M1_SUPPORTED_PAYLOADS, [0x0111, 0x0121])`；任务铁律「不许放宽断言」⇒ 不能把 `0x0912` 留在白名单里。临时改再回滚只能得到一次性证据，无法成为可复现回归。
2. 独立开关**必须默认关** ⇒ 即便临时放开白名单，`judge()` 也不会调用 `check_arrival`。
3. 5 张图**出生点全在到达区域外**（本轮 `real_*` 单测复验：5 个 `.x` 对 MU100 出生点 `(-25100,0,-26300)` 都有负 dot），M1 单位不移动 ⇒ 即便白名单 + 开关都开，code 4 也不会触发；要真机看到 `code=4` 还得新增一个「把单位 `pos` 挪进区域」的 debug 夹具（属新的调试入口，超出本轮落地清单）。
4. `--expect` 只接受 `advance|result|gameover|any`，code=4 只能看日志。

**替代验证（已做，函数级，不是真机窗口）**：`check_arrival_*` 两个单测在**真 0111 场景**（真 `mp01_1_1.tbl`/单位）+ **真 `hg05_2_1.x`** 网格上，用测试夹具把 MU100 的 `pos` 设到区域中心 `(27250,0,27250)` → `check_arrival() == Some(4)`；原出生点 → None；整条放弃/空几何见 §4.2。

**未直接单测的一小块**：`load_arrival_mesh` 胶水本身（只在 `M1_ENABLE_ARRIVAL_CODE4=false` 分支里被引用，单测无法翻 const）。它的两步子过程都已被覆盖：`#82` 名字取自真 STAGE 表（§4.2 第 1 个测试断言 `stage.stage.x_82 == "hg09_2_1.x"` 等），`fmt_x::parse_arrival_mesh(assets.read_path("hg09_2_1.x"))` 成功（第 2 个测试）。若下一轮打开开关，应先补一条直接调 `load_arrival_mesh` 的单测。

## 6. 回归

### 6.1 单测

- `cargo test -p desktop --bin desktop --offline`：**1850 passed / 0 failed / 10 ignored**（141.66s；`_tmp\r112_cargo_test.log`）。基线 1846/10 → **+4 passed，ignored 不变**。
- `cargo test -p fmt-x --test arrival --offline`：**4 passed / 0 failed**。

### 6.2 三形态 `cargo check`（均 exit 0）

```
cargo check -p desktop --offline
cargo check -p desktop --offline --no-default-features
cargo check -p desktop --offline --no-default-features --features slg-real
```

### 6.3 脚本回归（新 release）

| 脚本 | 结果 | 备注 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 97，失败 0**，exit 0（140s；`_tmp\r112\check_slg_m2_beam.log`） | 首跑 exit 1 仅因控制台 GBK 编码打 `✅` 抛 `UnicodeEncodeError`；`PYTHONIOENCODING=utf-8` 重跑 exit 0，断言 97/0 |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0（170s；`_tmp\r112\check_slg_hud.log`） | 10 路线全过 |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（392s；`_tmp\r112\check_slg_gate.log`） | m2_beam / hud / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction |

### 6.4 默认局（脚本内、带截图）

| 路线 | 结果（`_tmp/m2_selftest/*.log`） | 与旧钉 |
|---|---|---|
| `--payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) frames=1806 shots=5`（`default.log`） | 同 docs/265；截图哈希由 `check_slg_m2_beam.py` / `check_slg_hud.py` 钉住 → 全过 |
| `--payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) frames=2983 shots=7`（`result0121.log`） | 同 docs/265/266；哈希钉住 → 全过 |

（我另跑了一次不带 `GA_SHOT_DIR` 的裸默认局：0111 `PASS Advance frames=1805 shots=0`、0121 `PASS Result frames=2982 shots=0` —— 无截图等待时帧号有 ±1 的实时抖动，属既有现象；脚本口径的 1806/2983 与哈希才是回归基准，已全过。`_tmp\r112\default0111.log` / `default0121.log`。）

默认局载入日志实测仍为 `规则 #200=ON #201=OFF #210=OFF #211=OFF #220=ON #221=AND protected=["MU103"] #230=0 #26=OFF`（无 `arrival=`）。

### 6.5 release

| | mtime | size | SHA-256 |
|---|---|---:|---|
| 基线（重编前） | 2026-12-25 20:12:45 | 10,904,576 B | `394F9F32CCBD3261…` |
| **本轮**（`cargo build --release -p desktop --offline`） | **2026-12-25 21:53:58** | **10,906,112 B** | **`E2AA8207DEE6175C5A662E127AF45090852E924B7550E46FC16EA700A8AB584C`** |

release 构建日志 `_tmp\r112_build_release.log`（55 warnings，均为既有；无新增 arrival 相关 warning）。release 是从当前工作树（未 commit）构建的；之后未再改源码。

## 7. 限制 / 未证

| # | 项 | 状态 |
|---:|---|---|
| 1 | docs/268 §4 的 `lstrcmpA` 网格名失配（`Mesh_hg05_2_1.x` vs 文件 `Mesh_hg05_2_1`）→ 原版 `ctx+744` 是否恒 0 / code 4 是否死代码 | **仍未证**。本轮按「运行时能匹配」的一支落地：`parse_arrival_mesh` 取树里第一个 `Mesh` 节点、不比较名字；`M1_ENABLE_ARRIVAL_CODE4=false` 默认关，所以即使原版是死代码，我们的默认局也不受影响 |
| 2 | 原版句柄 `(id, gen)` 匹配 vs M1 的 `mu_id` 名匹配 | 近似（同 check_protected 口径）；docs/268 §8 C4-4（活链是否含 MF）未证，M1 用 `units` 全体 |
| 3 | `u+1192 <= 0` vs `u.alive`（hp>0）的时序差 | 已知近似（C4-6）；M1 无死亡演出计时 |
| 4 | `sub_4A2A61` 归一化零向量的具体实现 | 未解析；按 docs/268 §1.3「无序 → 放弃」实现为 `0.0/0.0=NaN → !(dot>0)` → 判外并整条放弃；单测覆盖不崩 |
| 5 | 真机 code=4 取胜 | **未做**（§5.2 三条约束）；仅函数级验证（真场景 + 真网格 + 夹具改 pos） |
| 6 | `load_arrival_mesh` 胶水函数本身 | 未直接单测（const=false 分支，无法翻开关）；其子步骤已被单测覆盖 |
| 7 | `#211` 的 `YES`/`AND` 口径 | 已按原版 `sub_431D30` 改为大小写敏感 `YES/ON/AND`；真数据只有 ON/OFF，无实测样例 |
| 8 | 0x0521 / 0x0912 / 0x1111 等 5 图默认流程 | **仍未开放**：`M1_SUPPORTED_PAYLOADS` 未动；这些 payload 在默认流程仍 `Err` 留在 ADV；code 4 只在开关打开 + `#211` ON 时生效 |

## 8. 台账漂移

- 无新增漂移。docs/268 对 docs/250 L46 / docs/174 L638 的 dot 方向更正仍成立（本实现按 docs/268：全部 dot>0 才胜、任一 ≤0 整条放弃）。
- docs/250 D1（`#221` 的 `sub_431D30` 口径）本轮**未动**（只把 `#211` 正名）；如后续要统一，另开。

## 9. 一句话

**code 4 的「名单 + 四边形网格（自算法线）+ 全 dot>0 且整条放弃」已经按 docs/268 §1.3/§2.3 落地为 `fmt_x::ArrivalMesh` + `SlgScene::check_arrival`，由独立常量 `M1_ENABLE_ARRIVAL_CODE4=false` 门控，默认局（0111/0121）逐字不变；新增 8 个单测（desktop 1850/10、fmt-x 4/4）与全套回归 97/102/8-8 全绿；真机 code=4 因白名单/默认关/出生点在区域外而未做，`lstrcmpA` 死代码疑点仍待原版断点定案。**
