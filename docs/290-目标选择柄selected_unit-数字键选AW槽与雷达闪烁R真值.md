# docs/290 目标选择柄 `selected_unit`（P0-2）

> 2026-12-29。基线 main `99f5dcb`，分支 `feat/target-handle`。审计 P0-2 一根线：
> `selected:false` 硬编码 / `ctx+8872` / `+1408` / 缩放 R 回退 / UnitStatus。

## 取证（既有 docs，未新逆向）
- 选槽：docs/185 §4，数字键 `0..5`(VK 48..53) → `sub_44E860(0..5)` 选中
  `ctx+12184+8*n` 槽单位（A 级），随后 `sub_43BEF0`/`sub_434540` 对焦。
  键码通道已存在（`slg_key_vk` Digit0..5→0x30..0x35），此前 `handle_slg_key` 静默忽略。
- `pgcpad0B`：docs/203 §3，`S && !ctx[8872]`，`S`=选柄有效且
  `∀(+80>0 目标: +1408==0)`（L63766）。`ctx+8872`/`+1408` 语义未取证。
- 缩放 R：docs/203/288，cam1 阈值 `3.1*R`，R 无效回退 40.0。

## 落地（真状态，默认无选择）
- `SlgScene.selected_unit: Option<usize>`（默认 `None`）；数字键选 AW 槽写入
  （槽序同 `aw_slot_*`）。保守口径：空槽/阵亡槽/判定冻结（`ctx+8856` 对应门控）
  不改选择；只选不下令、不开打、**不对焦**（`sub_434540` 未接，不造假）。
- 雷达：`RadarUnitMarker.selected` 由真柄派生（选中阵亡自动失效），
  `radar_blink_alpha` 闪烁随之解锁；默认 `None` 与旧硬编码逐字一致。
- 缩放 R：有选中时取真实模型包围球半径（`debug_unit_bounding_sphere`，
  真实顶点×世界矩阵近似，非原版边界球字段逐值）；无选中仍回退 40.0。
- UnitStatus：`selected_unit_status()` 真字段数据源就绪；`pguawin/pguaset/pguact`
  渲染未接，不画假画面。
- `pgcpad0B`：纯谓词 `hud::pad0_disabled` 落地并单测；8872/+1408 未证恒关，
  贴图不加载不显示。两项取证后传 `Some` 即解锁。
- `display_signature` 纳入 `selected`，选择变化必重绘。

## 未做/待取证
对焦 `sub_434540`、Space 对焦/清焦、ShortCut 点击选槽（仅悬停 `pgusel` 有证据）、
`ctx+8872`/`+1408` 语义、UnitStatus 渲染、真机截图基线。
