# docs/207 SLG 真实 HUD 第九轮：`pgcbt02` 连点往返（cam1→cam2→cam1）真机取证 + `pgured/pgumax` `.rat` 预研

> 2026-12-20（Round 23）。新增 `--cam-script cambuttontwice`：同一 HUD 相机按钮 `pgcbt02` 在 frame3 点击 → cam2，frame24 再点同一按钮 → cam1；验证 docs/206 的点击路径可反复切换、第二次仍被 HUD 消费不开打，且切回 cam1 后画面与默认局仅差按钮悬停态。另对剩余 `.rat`（`pgured/pgumax`）做只读探测，记录下一步可行方案（本轮**未**接 `.rat` 渲染）。

## 1. 实现（仅 debug 工具）

- `debug/slg.rs`：
  - `Sandbox` 新增 `cambutton_twice_pending: bool`（两个构造器初值 false）。
  - `--cam-script cambuttontwice`：frame3 注入 `PointerMove(232,460)` + `Click(232,460)`（与 docs/206 cambutton 相同）并置 pending；frame24 定时注入 `Click(232,460)`，打印 `[slg-sandbox] frame=24 第二次点击 pgcbt02（cambuttontwice：cam2 → cam1）`。
  - usage/错误提示/`debug/mod.rs` usage 加入 `cambuttontwice`；`behavior_evidence` 登记 3 个新 debug 输入站点（PointerMove 609 / Click 610 / 定时 Click 652），重钉基线 `3f90bbe`。
- 产品代码未改：`hud_console_click` 的 `pgcbt02` 判定与 `toggle_camera` 沿用 docs/206（点击 → `sub_42DA20(ctx,0)` 同路径；消费 Click；`Open/Expanding` 才接受；折叠淡出中吞掉）。因此本轮是对既有交互的可重复性/往返状态验证 + 自测工具扩充。

## 2. 真机验收（最终 release exe 2026-12-20 21:26:16，9,704,448 B，SHA256 `C5F1A0357F942C3A57688DF0E3F7CE8B2B8D8D264DC0BDD7A9BBFF7D1340FBB5`）

- 提交：代码 `3f90bbe`（debug 脚本）→ 台账 `e810431`（基线 `3f90bbe`，21 passed）；build_release 确认 exe 新于 `3f90bbe`。全量 desktop 已在 docs/206 的 `186e499` 上 1616 passed（本轮唯一产品代码 diff 是 debug 脚本，未改场景逻辑；`check_slg_gate.py` 6/6 PASS 含 behavior_evidence/input_audit/hud_fade_unit 等）。
- `check_slg_hud.py` 现 **9 条路线 / 92 断言全过**；`check_slg_m2_beam.py` **39/39**；rt-gfx 176+4；`check_slg_gate.py` **6/6**。

命令：`desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script cambuttontwice` → **exit 0，PASS Advance frames=857 shots=5**；日志 `_tmp/slg_sandbox_cambuttontwice.log`：
```
[slg-sandbox] frame=3 相机输入脚本 cambuttontwice（2 个事件）
[SLG] [HUD-按钮] 点击 pgcbt02（232.0,460.0）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）
[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）
[slg-sandbox] frame=24 第二次点击 pgcbt02（cambuttontwice：cam2 → cam1）
[SLG] [HUD-按钮] 点击 pgcbt02（232.0,460.0）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）
[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam1
[slg-sandbox] PASS outcome=Some(Advance) phase=Done frames=857 shots=5
```
`code=1 @t=13.51s frame=818 → 0.6s 收尾` 与默认局一致（两次按钮点击都未提前开打，战斗仍由 frame4 auto confirm 开始）。

| 截图 `_tmp/slg_shots_cambuttontwice/` | 新哈希（前16） | 对照 default cam1 | 对照 `cambutton`（全程 cam2） | 对照 C 键 `toggle`（cam2, 无悬停） |
|---|---|---|---|---|
| 01_waiting | `3FCE77E7C8B49479` | None | None | None |
| 02_after_command（frame10，第二次点击前= cam2） | `58A73F0FE6BC39F4` | (0,0,537,471) 场景+按钮 | **None（与 cambutton 同哈希）** | (221,449,243,471) 仅按钮 f |
| 03_mid（第二次点击后= cam1） | `E2121DAE52109AF1` | **(221,449,243,471) 仅按钮悬停 f 区** | (0,0,537,362) 3D 场景区 | (0,0,537,471) 场景+按钮 |
| 04_verdict | `78F227FC3BA11B09` | **(221,449,243,471)** | (0,0,537,362) | (0,0,537,471) |
| 05_finished | `78F227FC3BA11B09` | **(221,449,243,471)** | (0,0,537,362) | (0,0,537,471) |

- 解读：02 与 cambutton（frame3 点一次后一直 cam2）逐像素相同 → 第一次点击确实切到 cam2；03/04/05 与默认 cam1 仅差 `pgcbt02f` 22×22 悬停区（鼠标自 frame3 起停在 232,460，再点后仍悬停）→ 第二次点击把机位切回 cam1，3D 场景与默认逐像素相同；对照 cambutto/toggle 的大场景 bbox 差异（(0,0,537,362)）再次证明画面差异来自 cam1↔cam2 机位本身。两次点击的 `[HUD-按钮]` 日志均为 2 条、`[SLG-CAM]` 依次 cam2→cam1，帧数/timing 与默认相同。

## 3. `pgured/pgumax` `.rat` 预研（下一步，本轮未接）

- `probe_rat.py` 只读探测结果（`target/rat_probe/`、裁切 `_tmp/ratprobe_pgured0_f28.png`、`_tmp/ratprobe_pgumax1_f28.png`）：
  - `pgured0.rat`：288B，fps60，frame50，fade_in0/fade_out50，priority **33121**，state16=0x8EEC；对象 `pgured.t32`（30×30，center=(15,15)）pt=(14,289)，关键帧 t0/7 diffuse 00FFFFFF stretch86；t28 FFFFFFFF stretch97；t42 FFFFFFFF stretch106；t50 00FFFFFF stretch136 → 播放时是**实心红色方块**由小到大且 alpha 0→255→0（t=28 探针图看到纯红 30×30 方块位于槽0图标位置）。`pgured1.rat` pt=(14,319)（每槽 +30），推测 `pgured0..5` 同理。
  - `pgumax1.rat`：248B，fps60，frame50，fade 0/50，priority **33153**，state16=0x0102；对象 `pgumax.t32`（22×22，center=(11,11)）pt=(18,323)，t0/7 alpha00 stretch100，t28/42 FFFFFFFF stretch100 → **实心绿色方块** 22×22 在槽1图标上（探针 t=28 图）；`pgumax5` pt=(18,443)，即槽1..5 各一（槽0 无 pgumax0，只有 pgured0）。
- 伪 C 侧线索（`sub_46E940` L76262-76335）：每槽对象指针块 +64（`v4=this+460` 起 6 槽）；某字段在 `r=HP/maxHP ≤0.25` 时 Show(…,1)，另有字段在燃料/SP 条件（SP≥100 仅槽>0）、某字段在占用槽上始终 Show(…,1)。但这些字段与 `.rat` 资源键（`pgured{i}`/`pgumax{i}`）的精确对应、以及 `CGRat::Show` 是否重置/循环 50 tick 时间轴尚未逐条证实（`.rat` 无 `cgetick/reset` 直接证据）。
- 结论：**不靠猜条件硬接**。下一步先用只读实验/伪 C 确认 ① `pgured{i}` 与 `pgumax{i}` 各自在 `this+428..` 数组中的确切索引与 Show 条件（红=低 HP 闪烁？绿=SP≥100 爆发？），② 原版 rat 播完 50 tick 是停帧、循环还是 Show 重新触发；随后在 Rust 中加载真 `.rat`/`.t32`（fmt-rat + T32 解码），按关键帧 stretch/alpha/center 做缩放 alpha blit，并按 priority 33121/33153 与 pguem/pgusel 统一排序；真机目视验收后再写文档。

## 4. 边界与剩余（同 docs/206）

- 仍未接：`pgured/pgumax` `.rat`（见 §3 预研）、`pgcbt03..07` 其余动作（03 无读者、04/05 依赖目标/句柄、06/07 大状态机，不硬造）、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效；`pgcbt02` 仍为 docs/206 简化（不清 `ctx+2352/2356`、`sub_42DA20` 的选中对象重置/相机 SetEffect 未并入、按住 `+1192` 由合成 Click 代替）。
- M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束对象/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。
- 提交链：`3f90bbe`（debug 脚本）→ `e810431`（台账）→ docs/207 + `tools/verify/check_slg_hud.py` 第 9 路线（后续 commit）；已推送 `origin/main`。最终 exe 为 21:26:16 版本（`3f90bbe`）。
