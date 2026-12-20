# docs/206 SLG 真实 HUD 第八轮：控制台相机按钮 `pgcbt02/02f` 点击 → `sub_42DA20(ctx,0)` cam1↔cam2（复用 C 键 `toggle_camera`）

> 2026-12-20（Round 22）。按 `sub_45B290` L64306-64350 接入第一个“有实际动作”的控制台按钮：`pgcbt02`（20×20@(222,450) prio33024，Console #7）与悬停态 `pgcbt02f`（22×22@(221,449) prio33026，#8），点击调用原版 `sub_42DA20(ctx,0)` 的相机翻转（`ctx+7816` cam2 标志）→ 复用 docs/189 已接入的 `SlgReal3d::toggle_camera`（与 `C` 键同路径）。点击被 HUD 消费，不触发 M1 开打、不改等待冻结；折叠淡出中该按钮点击被吞。

## 1. 伪 C 取证（回读 `sub_45B290`）

- 对象对：`this+960`=`pgcbt02`、`this+964`=`pgcbt02f`（L64306-64308）；`v47 = (v146==960 || v146==964) && v146`，`v146` = 当前 `PtCanClick` 命中的 HUD 对象；`this+1288 |= v47` 记录悬停命中；未命中时 Show 常态/隐藏 f，命中时相反（L64310-64325）。
- 点击条件：`v47 && this+1180 && !this+1192`（L64330）——`+1180` 是本帧按下（docs/204 已见其置 1/清 0），`+1192` 是按住重复屏蔽（float/时间戳累加，L88696/88772；本轮未建模按住重复，单次 Click 合成）。命中后 L64345-64349：
  - `ctx+2352=0`、`ctx+2356=0`、`this+1180=0`；
  - `sub_42DA20(ctx, 0)`。
- `sub_42DA20(ctx,0)`（L34995-35045+）：`v4 = (ctx[1954]==0); ctx[1954]=v4;`（`ctx+7816` = cam2 标志 toggle）；当切到 cam2（v4 真）还会重置当前选中对象 `v6[108]=1.0, v6[109]=0, v6[110]=1059481190, v6[111]=1, v6[112]=0`、`sub_43D630(...)`、`ctx[2638]=ctx[2640]`，并对相机对象列表做 `SetEffect(3, 1050253722)` 等。docs/189 的 `C` 键接入时已确认 `SlgReal3d::toggle_camera` 只做 cam1↔cam2 渲染机位翻转，不含上述选中对象/相机对象特效（留作已知简化）。
- 相邻按钮调研（子代理 docs/205 轮）：`pgcbt03` → `ctx+6848=(ctx+6848+1)%3`，唯一读点 L88277 未读出可验动作 → **不做**；`pgcbt04/04f` L64423 `sub_43B720(ctx,0,0)`、`pgcbt05/05f` L64493 `sub_43B720(ctx,1,0)`，被 L64387 `sub_43D840` 的 `v134`/`Point.x` 门控且依赖目标/句柄 → **不做**；`pgcbt06` L64520 `sub_44F1A0(ctx)`、`pgcbt07` L64541 `sub_44E9E0(ctx)` 是约 1.9KB 的兄弟状态机 → **不做**（不硬造）。`pgcpad0/1` 按下/松开只维护拖动状态（`+1240/+1244/+1248/+1220/+1224`、`sub_43B750`、拖动平移/旋转），纯点击无动作；现有拖动实现已覆盖，见 docs/186/188/189 与 docs/205 调研。

## 2. Rust 实现

- `scene.rs`：
  - `pub(super) const HUD_CAM_BUTTON_RECT: (f32,f32,f32,f32) = (222.0,450.0,20.0,20.0)`；`hud_cam_button_at(x,y)` 用 `>= x && < x+w && >= y && < y+h`。
  - `hud_console_click` 的 `Open | Expanding` 分支：先判底条 `pgcbt01` 折叠（不变）；再判 `hud_cam_button_at(x,y)` → `push_log`+stdout 打 `[HUD-按钮] 点击 pgcbt02（x,y）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）`，调 `self.toggle_camera("HUD pgcbt02 点击")`，返回 true（消费 Click，`awaiting_order` 不变、不调用 `issue_all_attack`）。
  - `Collapsing` 分支：原版 `+1228>0` 直接早退、不处理任何按钮；现除底条矩形外，控制台矩形 `217..423 × 433..480`（`pgcbase` 206×47@(217,433)）内的点击也一并吞掉，不再落入 M1 开打。`Collapsed` 分支仍只认折叠底条（其余 console 对象已隐藏）。
  - 重构 `fn toggle_camera(&mut self, via:&str)`：有 `real3d` → `r3d.toggle_camera()` 并打印 `[SLG-CAM] {via} → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）/cam1`；无 `real3d`（headless 单测）→ 打印 `[SLG-CAM] {via} → 无真实 3D（toggle_camera no-op）`。`handle_slg_key` 的 `0x43 => self.toggle_camera("C")` 与按钮共用；真机日志为 `[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam2…`。
- `render.rs`：无需改——现有 console 循环对 `pgcbt02` 用 `hit(t)`（常态 20×20）选 `pgcbt02f`（经既有 `hud.hover`），`state_tex` 已能找到；点击后鼠标仍停在 (232,460) → 继续显示 f，与原版悬停一致。
- `debug/slg.rs`：新增 `--cam-script cambutton`：frame3 `PointerMove(232,460)` + `Click(232,460)`（悬停+点击 `pgcbt02/02f`）；`debug/mod.rs` usage 更新；`behavior_evidence` 登记 2 个新 debug 输入站点并重钉行号（21 passed）。
- 单测 `hud_console_pgcbt02_click_toggles_camera_path_and_is_consumed_including_during_fade`（真资产 0111）：点击 (232,460) → awaiting 保持、Open 模式、`[HUD-按钮]` 日志 1 条；随后点底条折叠 → Collapsing 中再点 pgcbt02 → 被吞、`[HUD-按钮]` 仍 1 条、awaiting 保持；15 tick → Collapsed；点底条重开 → 12 tick → Open；再点 pgcbt02 → 第 2 条日志、awaiting 保持；矩形外 (242,460)（开区间上界）→ 仍 M1 开打；新场景点左上角 (222,450) → 命中并被消费。

## 3. 真机验收（最终 release exe 2026-12-20 21:16:20，9,695,232 B，SHA256 `797A93B47638C6236BB93A6DF390BFEA009085F3DD9B15BFCE2A7BAE467C962C`）

- 提交：代码 `186e499`（构建者）→ 台账 `27e463f`（基线 `186e499`，21 passed）；build_release 确认 exe 新于代码提交。
- 全量 `cargo test -p desktop --bin desktop`：**1616 passed / 0 failed / 10 ignored**（103.88s）；rt-gfx 176+4；`check_slg_gate.py` **6/6 PASS**（exit 0）；`check_slg_m2_beam.py` **39/39**；`check_slg_hud.py` **79 断言 / 8 路线全部通过**（既有路线哈希全不变——本轮默认/天气/探针画面均不涉及按钮点击或悬停）。

### 3.1 `cambutton`（HUD 按钮 → cam2）

命令：`desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script cambutton` → **exit 0，PASS Advance frames=857 shots=5**；日志 `_tmp/slg_sandbox_cambutton.log` 关键行：
```
[slg-sandbox] frame=3 相机输入脚本 cambutton（2 个事件）
[SLG] [HUD-按钮] 点击 pgcbt02（232.0,460.0）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）
[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）
[slg-sandbox] PASS outcome=Some(Advance) phase=Done frames=857 shots=5
```
并且 `判定 code=1 @t=13.51s frame=818 → 0.6s 收尾`（与默认局相同 → frame3 的 HUD 点击没有提前开打，战斗仍由 frame4 auto confirm 开始）。

| 截图 `_tmp/slg_shots_cambutton/` | 新哈希（前16） | cambutton vs C键 `toggle` 差异 bbox | toggle vs 默认 cam1 差异 bbox |
|---|---|---|---|
| 01_waiting | `3FCE77E7C8B49479` | None | None |
| 02_after_command | `58A73F0FE6BC39F4` | **(221,449,243,471)** = `pgcbt02f` 22×22 | (0,0,537,362) 3D 场景区 |
| 03_mid | `6A8FA50EF7F50D33` | **(221,449,243,471)** | (0,0,537,362) |
| 04_verdict | `A5A119EB24CA5DE1` | **(221,449,243,471)** | (0,0,537,362) |
| 05_finished | `A5A119EB24CA5DE1` | **(221,449,243,471)** | (0,0,537,362) |

- 对照运行 `--cam-script toggle`（frame3 `SlgKey(0x43)`，C 键路径）：exit 0，PASS Advance frames=857 shots=5；日志 `[SLG-CAM] C → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）`；哈希 `01=3FCE77E7C8B49479 / 02=9FF6AA581031EACB / 03=F51870D166A1CB8C / 04=05=052E1602A6BD8B6C`，截图 `_tmp/slg_shots_toggle/`。
- 目视：`_tmp/hud_cambutton_cambutton_mid.png`（放大 (210,438)-(270,475)）：相机按钮 **`pgcbt02f` 22×22 粉红/洋红高亮**（悬停态），右边相邻按钮仍蓝色常态；`_tmp/hud_cambutton_toggle_mid.png`：C 键路径下按钮为普通蓝色 `pgcbt02` 20×20。全图 `_tmp/slg_shots_cambutton/slg_0111_03_mid.png`：机位已变 cam2 全景（小行星散布于更大视野；与默认 cam1 的 (0,0,537,362) 场景差异对应），HUD 控制台完整、按钮粉色悬停，时间/左列 PrimeObj 条/图标正常。
- → HUD 点击 `pgcbt02` 后的相机画面与 `C` 键完全同路径：除按钮 hover 贴图 22×22 外，其余像素（含整个 3D 场景）与 `toggle` 逐像素相同；且未提前开打。

## 4. 简化与剩余

- 本轮简化（诚实记录）：
  - 原版点击还会清 `ctx+2352/2356`（当前选中/AW 指令环占位，本实现 M1 未建模）；`sub_42DA20` 切 cam2 时对当前选中对象的计时字段和相机对象 `SetEffect(3,...)` 的重置未并入 `toggle_camera`（docs/189 起 `C` 键即只做 cam1/2 渲染机位翻转）；本轮按钮与 `C` 键保持一致，不额外造选中状态。
  - 原版按住重复屏蔽 `+1192`、单帧按下 `+1180` 由合成 `Click` 代替；按钮只有 f 悬停态、没有独立 L 按下贴图（原版 assets 也只有 `pgcbt02/02f`）；悬停命中用常态 20×20 矩形（`hit(t)`），f 贴图 22×22 超出部分不单独扩命中区（与既有按钮一致）；折叠 `Collapsing` 淡出中控制台矩形内的点击现被吞（docs/204 只吞底条，本轮收紧到整个 console，与 `+1228>0` 早退一致）；`Collapsed` 时控制台其它按钮已隐藏，仅底条可点。
- 未做：`pgcbt03..07` 的其余动作（见 §1 调研结论：03 无读者、04/05 依赖目标/句柄、06/07 大状态机）、`pgured/pgumax` `.rat` 50 帧动画、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、底条/按钮音效。
- 仍未接（p3f）：上述 HUD 余项与 B 禁用态；M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束对象/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。
- 提交链：`186e499`（代码）→ `27e463f`（台账）→ docs/206 + `tools/verify/check_slg_hud.py` 第 8 路线（后续 commit）；已推送 `origin/main`。最终 exe 为 21:16:20 版本（`186e499`）。
