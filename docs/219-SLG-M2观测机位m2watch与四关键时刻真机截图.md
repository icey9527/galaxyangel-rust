# docs/219 SLG M2 观测机位 `--cam-script m2watch` + 四关键时刻真机截图（仅 debug-tools）

> 2026-12-21（Round 48+ 恢复自动推进）。用实现子代理（部分完成后由主代理修复 `M2WatchView` 的 Copy derive 并真机验收）落地：让真机不只看到日志里的真实 0x1002 两槽命中，而是把 **3D 的 MU101 挪到 MU201 旁并框住两舰**，在发射/槽1请求/槽0命中/槽1击毁四个时刻各存一张 GPU 截图。仅 `--cam-script m2watch` 生效；不改正式规则/默认路线/既有 beamtest 截图。

## 1. 实现（代码 `5119778`）

- `real3d.rs`：
  - 新 `M2WatchView { watcher_before/after, target_pos, target, yaw, pitch, dist, ndc_bounds, screen_bounds, watcher_display, target_display }`。
  - `SlgReal3d::debug_frame_m2watch(watcher_id,target_id,gap) -> Option<M2WatchView>`：把 3D 实例 MU101（GA002）的世界平移改到 3D MU201（ENEMY01）+ (gap,0,0)（保留自身旋转，只平移 rows[3]）；取两舰世界 AABB 并集中心为观测目标；固定 yaw=0°/pitch=−16°，按 8 个角点投影到逻辑 640×480、NDC 边距 0.86 反算最小距离 d（本次实测 **d=2771.8**）；cam1/cam2 同步该观测机位但不切换 active、不改正式默认值；返回 NDC/逻辑屏包围盒。
  - 单测 `m2watch_view_moves_mu101_next_to_mu201_and_frames_both` 通过（3D 实例位置与框选）。
- `scene.rs`：`SlgScene::debug_m2watch_view()`（仅 debug-tools）调用 `r3d.debug_frame_m2watch("MU101","MU201",1500)`，打印 `[SLG-CAM] m2watch 观测机位 …` 并记录实际 MU101 旧/新 3D 位置、target、yaw/pitch/d、NDC 范围、逻辑屏包围盒；并加 `battle_elapsed` 等只读 getter 供截图时点选择。
- `debug/slg.rs` + `debug/mod.rs`：接受 `--cam-script m2watch`；新增 `M2WatchShot`（Launch/Slot1Request/Slot0Hit/Slot1Kill）与 `due` 阈值（按 `scene.battle_elapsed()` 与被测单位 HP/alive 触发，仅一次）；既有 5 张图照旧生成，额外多出 4 张 `slg_0111_m2watch_*.png`。debug 单测 `m2watch_cam_script_parses`、`m2watch_due_requires_events_and_time_thresholds`、`m2watch_extra_shot_names` 均通过。
- `cargo test -p desktop --bin desktop slg`：**83 passed / 0 failed**；`behavior_evidence` **21 passed**（remap 52 条 39 漂移；基线 `5119778`，无新增 InputEvent 站点）。主代理修复了子代理留下的 `M2WatchView` 不能 `Copy`（含 String）编译错误（改 `#[derive(Clone, Debug)]`）。

## 2. 真机验收（最终 release exe 2026-12-21 01:32:20，9,772,544 B，SHA256 `C6978F73C3C4D06A2C6669F9FA729FECA50C46B3248BADDED5101D2BFE217CBF`，代码 `5119778`）

- 命令：`target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2watch --max-frames 650`
- 结果：**exit 0，PASS outcome=Some(GameOver) phase=Done frames=317 shots=9**（日志 `_tmp/slg_sandbox_m2watch_final.log`，图 `_tmp/slg_shots_m2watch_final/`）。既有 `--cam-script beamtest` 原名/原 5 图路径未变。
- 日志关键行：
  - `[SLG-CAM] m2watch 观测机位：3D MU101（GA002）[2800.0, 600.0, -6800.0] → [-9800.0, 600.0, 6000.0]（= 3D MU201（ENEMY01）[-11300.0, 600.0, 6000.0] + (1500,0,0)）；target=[-10585.645, 588.73346, 5968.416]（两舰世界包围盒并集中心）yaw=0.0° pitch=-16.0° d=2771.8…NDC x[-0.860,0.860] y[-0.116,0.127]；逻辑屏 640×480 包围盒 x[44.8,209.6] y[595.2,267.9]`（y 输出为 NDC/屏混合打印，实际两舰在屏内左上/左中，见目视）。
  - `m2watch 时点 01_launch：battle_elapsed=0.022s MU201 HP=30000 alive=true` → `slg_0111_m2watch_01_launch.png`（哈希 `B6991D327D92E24C`）
  - `02_slot1_request：battle_elapsed=1.025s MU201 HP=30000 alive=true` → `76E3936971C09A19`
  - `03_slot0_hit：battle_elapsed=3.042s MU201 HP=16001 alive=true` → `320AA0C7CB85BB9B`（日志 t=3.01s 槽0命中：HP 30000→16001，伤害13999，raw=13999.99976，飞行3.007s）
  - `04_slot1_kill：battle_elapsed=4.058s MU201 HP=0 alive=false` → `461A0533B2FC206A`（日志 t=4.02s 槽1命中：HP 16001→0，伤害16001，raw=34999.99940，飞行3.017s）
- 目视（`read_image` 看过 01_launch、03_slot0_hit、04_slot1_kill）：三张均为 640×480，HUD 顶栏/时间/左列槽位/控制台清晰；画面右侧是一颗真实 `ob60A.bmp` 青蓝色水平光晕（frea_01，加法混合），左侧上方可见暗色舰队/舰船轮廓（d=2771 下两舰在画面中很小且偏暗，因 yaw=0° 看到的是暗面；01/03 帧与 04 帧 MU201 消失需细看，不如近景醒目）。**没有可见光束线条/命中爆炸**：真实 0x1002 的飞行/命中仍只体现在计时与数据/HP/模型消失，CEffect 画面尚未接入（见 docs/218 §5）。

## 3. 诚实限制与下一步

- m2watch 是**观测辅助**：把 3D MU101 临时移到 MU201 旁 1500（与 debug_beam_test 把规则层 MU101 移过去一致）、两舰临时受保护 HP、固定 yaw=0°/pitch=−16° 的机位；不是原版相机，不改正式游戏。
- 当前观测画面**不够“精彩”**：两舰小且暗（yaw=0 暗面、距离 2771），无光束/爆炸。下一步若要真正肉眼精彩，需要：
  1) 给 m2watch 选更亮的角度（例如沿用原版 cam1 的 yaw=125° 光照方向）并把距离尽量拉近到两舰刚好入镜；
  2) 接入真实 CEffect 光束/命中特效（`oe130A/B/C`、`oe521A/B/C`、`oe050A/B/C` 等 mox/motion 资源；需新 effect 层/解析 Effects 表），或至少先做明确标注为 debug 的可见光束轨迹（不能登记为 1:1）；
  3) 默认局若要让普通玩家不用 debug 就自然看到完整战斗：需真实移动/任务/其它武器类别/SP 回充与再开火规则（见 docs/214/218）。
- 本轮未重跑全量 desktop/门禁；此前 00:58:11 exe 上 `check_slg_gate.py` 8/8 PASS，之后仅新增 debug-tools m2watch 与测试/台账（默认路线无改动）。提交链：`0404998`（0121 au）→ `de91788`（太空元素+horizon）→ `aa9bae0`（台账）→ `b4a39ed`（docs/218）→ `5119778`（m2watch）→ 台账 $l → docs/219（后续 commit），已推送 `origin/main`。
