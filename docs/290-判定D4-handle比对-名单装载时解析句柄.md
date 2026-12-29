# 290 — 判定 D4：名单按 handle 比对（不再按 mu_id 文本）

> 路线 B（战斗逻辑）· 基线 main `99f5dcb`（Round146）· 独立分支，未合 main。
> 审计出处：`ga-rust-3d-audit-20261229.md` P1-2（D2/D4/D6）；原版证据 docs/250 §3.4 D4、docs/270 未动项。

## 选块理由

- D2（活链成员资格 vs alive）需死亡演出/出链计时建模，原版 `unit+80` 负值初值未证，
  硬造时长 = 造假，且触及全部单位生命周期，回归面大。
- D6（code3 公式 `Σu+1096 + ΣarrC`）疑似重复计数未证（docs/250 §7-U6），
  且本工程未跟踪 per-unit 击坠 `u+1096`，硬套会改阈值语义。
- D4 证据实、切口小、默认局（1 图 1 实例）行为逐字不变：本轮做 D4。

## 改动（`apps/desktop/src/modes/slg/scene.rs`，默认关）

- 总开关 `M1_ENABLE_D4_HANDLE_JUDGE=false`（仓内默认关切片惯例）：关时三张名单
  仍按旧口径扫 `mu_id` 文本、默认局逐字不变；仅测试夹具
  `force_d4_handle_judge_for_test(true)` 打开句柄口径。放开进默认局需另行批准。

- 新增 `UnitHandle { slot, generation }`：`slot` = 装载顺序下标（先 AW 后 EF），
  `generation` 本场恒 1（M1 无增援/复活、对象不回收；保留字段对齐原版
  `unit+20/+24` id+gen 形状）。`M1Unit.handle` 装载时赋值。
- `resolve_mu_handles(names, units)`：三张判定名单（保护 `#222..#229`、
  指定 `#202..#209`、到达 `#212..#219`）在场景装载后按首次匹配
  （ASCII 不区分大小写，同旧文本口径）解析为句柄数组，存
  `SlgScene::{protected,target,arrival}_handles`，与名单同槽序。
- `check_protected` / `check_extra_codes_enabled`（code 2）/ `check_arrival`
  （code 4）按开关分派（protected/code2 经 `listed_alive`，code4 内联同口径）：开时比句柄 + `alive`，关时旧文本口径：
  - 同 MU id 多实例时，只有被解析的那一实例计入（原版 handle 语义）；
  - 名单装载时找不到（handle=None）→ 同旧口径算「已消失」；
  - 空槽语义（AND/ANY 的 `v[i]` 初值）不变。
- GPT 审查（gpt-6.3-astra，TUI 只读）P1 已修：`debug_install_arrival` 换名单同步重解析 `arrival_handles`；账本行号重钉。P2（code2/4 判定级 D4 测试缺）留待放开实验补。
- 未动：`alive = hp > 0` 近似（D2）、code 3 公式（D6）、
  `M1_ENABLE_EXTRA_CODES=false` / `M1_ENABLE_ARRIVAL_CODE4` 默认关、
  结算计分占位公式、目标选择柄、武器槽。

## 单测

`d4_protected_list_matches_handle_not_mu_id_text`（tests/mod.rs）：
0111 保护名单 [MU103]，装载后塞同名克隆（新句柄）——只杀克隆不判负；
只杀被解析的原实例时默认关不判负（旧文本口径被克隆挡住）、夹具打开 D4 后判 code 7。
另有纯核心单测 `d4_resolve_mu_handles_takes_first_matching_instance`（无真资产）。真资产打不开时按仓内
惯例跳过。

## 诚实边界

- generation 恒 1 是形状对齐，不是原版代次回收语义的复刻；真增援/复活
  接入时需在对象重用处递增。
- 名单解析取「首次匹配」：原版名单存的是建表时查到的句柄，查表顺序
  未逐行取证；现表 1 图 1 实例，无差。
