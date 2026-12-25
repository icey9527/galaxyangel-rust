# 270 — Round113：SLG judge 的 D1 / D3 / D5 原版口径修正与回归

> 2026-12-25（Round113，子代理 `impl-judge-d1d3d5`）。**未 commit / 未 push**；未做任何真实鼠标/键盘自动化。
> 起点：`HEAD=e89f95b`，工作树干净；release baseline `target\release\desktop.exe` **2026-12-25 21:53:58 / 10,906,112 B / `E2AA8207DEE6175C5A662E127AF45090852E924B7550E46FC16EA700A8AB584C`**（重编前实测）。
> 依据：`docs/250` §2 / §3.1 / §3.4（D1/D3/D5）；原版 `GA_chs_window.exe` 的 `sub_447710` case 7、`sub_431D30`、`sub_42E920` 的 code 1/code 2 段（`reverse/ida_pseudo/GA_chs_window.c`、`reverse/ida_asm/GA_chs_window.exe.asm`）。

## 0. TL;DR

| 项 | 结果 |
|---|---|
| D1 | `protected_any` 改为原版 `sub_431D30` 口径：只有**精确**（区分大小写、不 trim）`YES`/`ON`/`AND` 才算“非 ANY”；其它文本（含 `yes`/`on`/`and`/带空白）都是 ANY |
| D3 | `#221` 缺失或空 → `protected` 八槽整块不读、恒空；缺失时 0x40 不置（AND）；存在空串时 `protected_any=true`（见 §2.4 的边界说明） |
| D5 | code 1 增加链头 `byte[u+12] > 0x7F` 直接胜；code 2 增加空链直接胜（在 `check_extra_codes()` 去掉总闸后的分支体里；`M1_ENABLE_EXTRA_CODES=false` 仍不动） |
| 默认行为 | **0111 / 0121 行为与哈希未变**：0111 `Advance/code=1 frames=1806 shots=5`、0121 `Result/code=1 frames=2983 shots=7`；载入日志仍 `#221=AND protected=[...]`；截图哈希断言全过（§4.3） |
| 单测 | `cargo test -p desktop --bin desktop --offline`：**1854 passed / 0 failed / 10 ignored**（基线 1850/10 → **+4**） |
| 三形态 check | `default` / `--no-default-features` / `--no-default-features --features slg-real` 全 exit 0（§4.1） |
| 脚本回归 | `check_slg_m2_beam.py` **97/0**、`check_slg_hud.py` **102/0**、`check_slg_gate.py` **8/8**，全部 exit 0 |
| 新 release | **2026-12-25 22:36:38 / 10,906,112 B / `A694924A3BA3621B229091239413D66D8368241EF6FA00698A201466F26D675B`** |

## 1. 原版依据（先核对原文，再改）

### 1.1 D1 — `#221` 的 ANY 位由 `sub_431D30` 决定

`docs/250` §3.1 的 `sub_447710` case 7（伪 C `50499-50530`）：

```c
*(mask) |= 0x20;                         // code 7 恒在判
for slots 222..229: 清零 8×8B（ctx+7640）
if (GetStrFromIdx(221, buf)) {           // #221 缺失 → 整块不读
    if (!sub_431D30(buf)) *mask |= 0x40; // 非 YES/ON/AND → ANY
    ... 读 222..229 ...
}
```

`sub_431D30`（`0x431D30..0x431D7A`，伪 C `37718-37727`，asm 行 `61350-61381`）依次用 `lstrcmpA` 比较：

- `0x431D3C` push `0x4E3290` = `"YES"`；相等 → 返回 1；
- `0x431D52` push `0x4E328C` = `"ON"`；相等 → 返回 1；
- `0x431D68` push `0x4E3288` = `"AND"`；`neg eax; sbb eax,eax; inc eax` → `strcmp==0 → 1`，否则 0。

⇒ `sub_431D30(s)==1 ⇔ s∈{"YES","ON","AND"}`；`#221="AND"` → 不置 0x40 → **AND**（全部消失才负）。`docs/250` §3.4 D1 已指出旧实现只把 `"AND"` 当非 ANY，会把 `YES`/`ON` 误当 ANY。

**大小写/空白口径**：`docs/250` §3.1 与 `docs/re_map/.../DONE-ck-f1b8a0d2fb4d...md` 明确是 `lstrcmpA`（区分大小写），只认全大写；`docs/250` D1 表里的 `to_ascii_uppercase()` 只是建议写法、比 asm 更宽。本轮以原版 asm 为准：**精确匹配、不 trim**；小写/带空白均不命中 → ANY。

### 1.2 D3 — `#221` 缺失/空时整块不读

同上 `sub_447710` case 7：`#222..#229` 的读取在 `if (GetStrFromIdx(221, buf)) { ... }` 之内。`#221` 不存在 → 不进入块 → 8 个 handle 已被清零 → 名单恒空（`docs/250` §3.1 第 80 行、§3.4 D3）。

本轮按任务口径把“空”也纳入：`#221` 缺失或存在但为空串时，`protected` 八槽恒空、不读 `#222..#229`。

### 1.3 D5 — code 1 的头单位退化分支

`sub_42E920` 的 code 1 段（asm `0x42FB54..0x42FC29`；伪 C `36444-36474`）：

```c
if (mask & 0x01 && ctx+8 == -1) {
    head = sub_43B940(ctx, 4);                   // 取链头（handle 解析）
    if (byte[head+12] > 0x7F) goto WIN_CODE1;    // ★ 退化/空链：直接胜
    while (true) {
        if (word[u+434] <= 0x80 && (word&0x10)!=0x10 && float[u+80] >= 0.0) break; // 有活敌
        u = u+40;
        if (byte[u+12] > 0x7F) goto WIN_CODE1;   // 扫到分界：全歼 → 胜
    }
}
```

关键 asm：`0x42FBB4 cmp byte[ecx+0xc],0x7f` / `0x42FBB8 ja 0x42FBE6`（`0x42FBE6` 即写 `12684=1; 8=1; sub_45F5A0(1)`）。`docs/250` §3.4 D5 指出旧实现缺此分支；旧代码只在 `living_counts().1 == 0` 时判胜，因此头单位已 >0x7F、但后面仍有存活 EF 的退化局面会漏胜。

### 1.4 D5 — code 2 的空链直接胜

同函数 code 2 段（asm `0x42FC2E..0x42FD44`；伪 C `36476-36527`）：

```c
if (mask & 0x02 && ctx+8 == -1) {
    head = sub_43B940(ctx, 4);
    if (byte[head+12] > 0x7F) goto WIN_CODE2;    // ★ 链头即分界：空链直接胜
    ... 在活链（kind<=0x7F）里逐个比对 ctx+7512 的 8 个 handle ...
}
```

关键 asm：`0x42FC8E cmp byte[ecx+0xc],0x7f` / `0x42FC92 ja 0x42FCFD`（`0x42FCFD` 即写 `12684=1; 8=2; sub_45F5A0(2)`）。旧实现只有“名单非空且全部找不到”才胜，缺“空链直接胜”。

## 2. 改法（`apps/desktop/src/modes/slg/scene.rs`）

### 2.1 D1/D3：`StageRules::from_table`

- 新增纯函数 `sub_431d30_is_true(text: &str) -> bool`（`scene.rs:1707`）：`matches!(text, "YES" | "ON" | "AND")`。注释写明原版 VA、`lstrcmpA` 常量地址、大小写敏感、不 trim。
- `from_table`（`scene.rs:1608` 起）：
  - `let any_text = text(t, 221);`（不再 `unwrap_or_default()`，保留“缺失 vs 存在空串”的区分）。
  - `protected_any = any_text.as_deref().is_some_and(|s| !sub_431d30_is_true(s))`。
  - `protected`：仅当 `any_text` 存在且**非空串**时，才 `std::array::from_fn` 读 `text(t, 222+i)` → `mu_slot`；否则八槽全空。
- `StageRules` 字段注释、`judge()`/`check_protected()` 里的 `#221 != AND` 旧注释同步改为 `sub_431D30` 口径。

### 2.2 D5：链头字段与 code 1

- `M1Unit` 新增 `pub chain_kind: u8`（`scene.rs:1509`），模拟原版 `byte[unit+12]`：`<=0x7F` 在活链内，`>0x7F` 为分界。M1 不解析运行时对象，`start_with` 给真表装载的全部单位写 `chain_kind: 0`（`scene.rs:2141`），即默认全在链内；只有单测夹具会改头单位。
- 新增 `SlgScene::head_ends_active_chain()`（`scene.rs:4534`）：`self.units.first().map_or(true, |u| u.chain_kind > 0x7F)`。`Vec` 为空也按空链（原版取到分界哨兵）处理。
- `judge()` 的 code 1（`scene.rs:4554-4558`）：
  ```rust
  if self.rules.all_enemy_dead_win
      && (self.head_ends_active_chain() || self.living_counts().1 == 0)
  {
      return Some(1);
  }
  ```
  链头 >0x7F 时在 `living_counts` 之前直接胜；否则保持原“存活 EF 数为 0”路径。

### 2.3 D5：code 2 与可测性

- `check_extra_codes()`（`scene.rs:4618`）保留原总闸：
  ```rust
  if !M1_ENABLE_EXTRA_CODES { return None; }
  self.check_extra_codes_enabled()
  ```
- 新增 `pub(super) fn check_extra_codes_enabled()`（`scene.rs:4629`，去掉总闸后的分支体）：在 `specified_mu_dead_win` 内先判 `if self.head_ends_active_chain() { return Some(2); }`，然后才是旧的目标名单逻辑。`pub(super)` 仅为单测直接覆盖；**没有改 `M1_ENABLE_EXTRA_CODES`，也没有改 `M1_ENABLE_ARRIVAL_CODE4`**。
- 新增 `#[cfg(test)]` 的 `SlgScene::judge_for_test()`（`scene.rs:11315`）直接调用私有 `judge()`，用于不经过 tick/开火/计时地验 code 1 头单位分支。

### 2.4 边界说明（诚实标注）

- **`#221` 缺失**：`protected_any=false`（0x40 未置 → AND）且 `protected` 全空。按原版公式，8 个空槽在 AND 下 `v[i]=1`，AND 分支全 1 → `check_protected()` 为真 → **会判 code 7**。这是原版 `0x42FAF6..0x42FB0A` 的直接结果，不是本轮另加的特例；0111/0121 的 `#221` 真实值都是 `"AND"`，不触发。
- **`#221` 存在但为空串**：任务 D3 要求名单整块不读；空串不命中 `sub_431D30`，所以 `protected_any=true`（ANY），名单全空 → ANY 分支全 0 → 不判 code 7。`GetStrFromIdx(221)` 对“存在空值”的原版真值未单独取证；这里采用 D1 字面（空串 ∉ 集合 → ANY）+ D3 字面（空 → 不读名单）。若后续证明空值等价缺失，只需把 `protected_any` 也置 false；不影响默认两图。
- **D5 的建模边界**：只补了 docs/250 D5 指定的“链头 >0x7F”与“空链”分支。原版 code 1 的循环在链**中途**遇到 `byte[u+12]>0x7F` 也会停；本轮未把 `chain_kind` 用于中途截断（M1 真表单位全是 0，只有夹具改头单位），留待后续如要做完整活链模型时再收。
- 未动 D2（用 `u.alive` 而非活链成员）、D4（`mu_id` 文本而非 handle）、D6、D7；未改任何数值/阈值/初值/断言。

## 3. 单测（4 个新 `#[test]`，均计入 desktop）

夹具：`stage_rules_fixture(entries)`（`tests/mod.rs:6921`）直接构造最小 `fmt_slg::StageTable`/`StageDef`/`RawEntry`，不读真资产；`#221` 不传即缺失。真场景测试用既有 `start_real`/`debug_units_mut`。

| 测试 | 位置 | 覆盖 |
|---|---|---|
| `d1_protected_any_matches_sub_431d30_yes_on_and` | `tests/mod.rs:6983` | 自造 STAGE：`YES`/`ON`/`AND` → `protected_any=false`（且 `#222=MU103` 仍被读）；`ANY`/`OFF`/`1`/`yes`/`on`/`and`/`Yes`/` AND`/`AND ` → `protected_any=true`（非空 #221 仍读名单） |
| `d3_missing_or_empty_221_skips_protected_block` | `tests/mod.rs:7015` | 自造 STAGE：缺 `#221` 但 `#222..#224=MU103/MU100/MU201` → `protected` 八槽全空、`protected_any=false`；`#221=""` + `#222..#223` → 全空、`protected_any=true`；对照 `#221=AND` → 读到 `[MU103, MU100]` |
| `d5_code1_head_kind_above_7f_wins_even_with_living_enemies` | `tests/mod.rs:7045` | 真 0111 场景：开局 `living().1=13`、`judge=None`；头 `chain_kind=0x7F` 仍 `None`；改 `0x80` → `judge_for_test()==Some(1)`，且仍 13 个存活 EF（证明走退化分支，不是全歼） |
| `d5_code2_empty_chain_wins_but_extra_codes_gate_stays_closed` | `tests/mod.rs:7067` | 真 0121 场景（`#201=ON`、目标 `[MU201]`）：非空链 → `check_extra_codes_enabled()==None`；头 `chain_kind=0x80` → `Some(2)`；`units.clear()` → `Some(2)`；同时 `check_extra_codes()` 全程 `None`（生产总闸仍关） |

## 4. 回归

### 4.1 单测与三形态 check

| 项 | 结果 | 日志 |
|---|---|---|
| 改前基线 `cargo test -p desktop --bin desktop --offline` | **1850 passed / 0 failed / 10 ignored**（128.27s） | `_tmp/round113_baseline_test.log` |
| 改后 `cargo test -p desktop --bin desktop --offline` | **1854 passed / 0 failed / 10 ignored**（124.10s；+4） | `_tmp/round113_full_test.log` |
| `cargo check -p desktop --offline` | exit 0（55 warnings，既有） | `_tmp/r113_final_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0 | `_tmp/r113_final_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0 | `_tmp/r113_final_check_slgreal.log` |

新增 4 个测试均先单独 `cargo test ... <name>` 通过，再跑全套。`git diff --check` 通过；未做全仓 `cargo fmt`（仓内既有大量与本次无关的格式漂移，`cargo fmt --all -- --check` 会报旧文件；本轮只按现有风格改两处）。

### 4.2 脚本回归（新 release 上）

| 脚本 | 结果 | 日志 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 97，失败 0**，exit 0 | `_tmp/r113_check_slg_m2_beam.log` |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0 | `_tmp/r113_check_slg_hud.log` |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（m2_beam / hud / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/r113_check_slg_gate.log` |

### 4.3 0111 / 0121 默认局（实测）

| 路线 | 实测 | 与旧基线 |
|---|---|---|
| `--debug slg --payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5`；`frame=1805 outcome=Advance code=Some(1)` | 与 docs/265/269 的 `Advance frames=1806 shots=5` 一致 |
| `--debug slg --payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) phase=Done frames=2983 shots=7`；`frame=2848 outcome=Result code=Some(1)` | 与 docs/265/269 的 `Result frames=2983 shots=7` 一致 |

载入日志实测仍为：

- 0111：`规则 #200=ON #201=OFF #210=OFF #211=OFF #220=ON #221=AND protected=["MU103"] #230=0 #26=OFF`
- 0121：`规则 #200=ON #201=ON #210=OFF #211=OFF #220=ON #221=AND protected=["MU100"] #230=0 #26=ON`

截图哈希（新 release 实跑，SHA-256 前 16 位；`check_slg_m2_beam.py` 的 `expect_hash` 全部 PASS）：

- 0111：`01=E66A19EBB786A1DA` / `02=62D46DAD91007D16` / `03=C195789FE8361E55` / `04=54D93D195E9C9AAD` / `05=2241F28C4B424F14` —— 与 docs/265 的 0111 基线逐一相同。
- 0121：`01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` / `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5`；`result_01` 由脚本 `expect_hash` 钉住且 PASS —— 与 docs/265 的 0121 基线一致。

日志：`_tmp/m2_selftest/default.log`、`_tmp/m2_selftest/result0121.log`；截图目录 `_tmp/m2_selftest/default/`、`_tmp/m2_selftest/result0121/`。

**行为变化评估**：0111/0121 真数据 `#221="AND"`（精确命中 `sub_431D30`，旧新都为非 ANY）、保护名单非空（旧新都读）、全部真表单位 `chain_kind=0`（头不在 >0x7F）、code 2 总闸仍 false → **默认两图判定路径无变化**，实测结果/帧数/截图哈希与旧钉一致。只有自造边界夹具的潜伏分歧被修正：`#221=YES/ON` 由误 ANY 改回 AND；`#221` 缺失由“仍读名单”改回“名单空且 AND”；头 `chain_kind>0x7F` 由漏胜改为 code 1 直接胜；code 2 空链在总闸开启时直接胜（当前生产仍关）。

## 5. release

| | mtime | size | SHA-256 |
|---|---|---:|---|
| 基线（重编前实测） | 2026-12-25 21:53:58 | 10,906,112 B | `E2AA8207DEE6175C5A662E127AF45090852E924B7550E46FC16EA700A8AB584C` |
| **本轮**（`cargo build --release -p desktop --offline`） | **2026-12-25 22:36:38** | **10,906,112 B** | **`A694924A3BA3621B229091239413D66D8368241EF6FA00698A201466F26D675B`** |

构建日志 `_tmp/round113_build_release.log`（`Finished release ... in 47.56s`；55 warnings，数量与 docs/269 相同，无编译错误）。release 由当前未提交工作树构建；构建后只跑了回归与文档，**未再改源码**。脚本输出里的 exe sha256 前缀 `a694924a3ba3621b…` 与上表一致。

## 6. 限制 / 未做

- 未 commit / 未 push；未动其它文件/数值/断言/验证脚本。
- D2/D4/D6/D7 仍为 docs/250 §3.4 已登记差异，本轮不在范围。
- D5 只补链头/空链分支；链中途 `byte[u+12]>0x7F` 截断未建模（见 §2.4）。
- code 2 仍在 `M1_ENABLE_EXTRA_CODES=false` 之后；本轮只通过 `check_extra_codes_enabled()` 单测覆盖其分支体，未在默认真机路线启用它。
- 真实鼠标/键盘自动化：**未使用**。`check_slg_*` 是 release exe 自带的 debug 沙箱/自动脚本路线。
