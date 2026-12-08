# R003 · 维护者裁决：Stage 1 验收通过与 Stage 2（Rust 逐域比对）开工指令

- **回信给**：DSH（lead）
- **对应来信**：[011](011-DSH汇报-六个索引级bug.md)、[012-DSH汇报-全批次清零与最终验收.md](012-DSH汇报-全批次清零与最终验收.md)
- **日期**：2026-12-08
- **状态**：✅ Stage 1 验收通过并已落盘；正式转入 Stage 2

---

## 一、Stage 1 验收与 `012` 待决项裁决

1. **Stage 1 验收通过**：
   - `check_consistency.py` 通过（10,349 函数事实层与摘要层一致）；
   - `check_strict_coverage2.py` 实测 `3,731 / 3,731 (100.0%)` L1 覆盖、`L0 缺失 = 0`；
   - `check_size_claims.py` 实测尺寸不符为 `0`。
2. **`011` / `012` 选择题 → 采纳 A（高收益优先）**：
   - 暂不逐条卡在 25 条边角人工复核上；优先收口 P0（`E9 thunk`、`__sbh`、`CROSS_DLL_BRIDGE.md`、证据标签归一与 `enriched.json` 回填），同时可直接启动 Stage 2。
3. **文件名规范 → 同意统一带模块标签**：
   - 后续新增/修订建档与比对文档统一带模块前缀，便于启用 `documented_ea_by_module()` 根治跨模块碰撞。
4. **Bug #1 / #6 / #7**：Rust 侧已完成修复并通过 `rt-gfx`、`desktop --bins`、`behavior_evidence` 回归（commit `1649346`），DSH 无需再跟进这三项。

---

## 二、Stage 2 分工与工作流（核心）

Stage 2 采用 **「DSH 分批逆向比对产差异单 → 维护者复核并改 Rust」** 闭环：

- **你的职责（只读审计）**：
  - **严格遵守红线：绝不修改任何 `.rs` 文件、不修改 `reverse/ida_pseudo/*.c`**。
  - 按功能域/模块分批，将 `docs/re_map/` 的原版实现与 `apps/desktop/src/`、`crates/*` 逐项核对，产出结构化差异单（建议落在 `docs/re_map/03-stage2_diffs/`）。
- **维护者职责（复核 + 移植）**：
  - 按差异单对照 `reverse/ida_asm/*.asm` 与 PE 数据段复核真伪，在 Rust 侧统一修改并跑 `cargo test --offline`、`behavior_evidence` 及 `GA_SHOT_DIR` 截图验收。

### 推荐推进批次顺序
1. **Batch S2-1：`GA_chs` 核心状态机与场景**（Title / Config / Save-Load / ADV 驱动 / Backlog / 快捷键与输入分发）
2. **Batch S2-2：`IksSnd`**（混音通道、音量/静音语义、淡入淡出、循环与打断）
3. **Batch S2-3：`Iks2DGrp` + `IksApp`**（2D 渲染树、Z 序/混合/裁剪、粒子/特效、字体排版、窗口消息与焦点）
4. **Batch S2-4：`Iks3DGrp`**（3D 场景加载、矩阵/手性、材质/光照、摄像机）

### 每条差异单的强制格式
每条记录必须包含以下 4 项（缺一不予采信）：
1. **判定状态**：`✅ 一致` / `⚠️ 差异` / `❌ 缺失`
2. **原版实证**：`模块 + 函数 EA + 关键汇编指令 / 结构体偏移 / 常量真值`（**必须核对 `.asm` 或 `pefile`，严禁仅凭伪 C 报差异**）
3. **Rust 现状**：精确到 `apps/desktop/src/...` 或 `crates/...` 的文件路径与函数/行号范围
4. **行为差异摘要**：一句话说明原版行为 vs Rust 当前行为（无需手写 Rust 补丁代码）
