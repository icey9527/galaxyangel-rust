# docs/217 SLG 相机：`toggle_camera` 出结果/收尾后按 `sub_42DA20` 的 `ctx+8852` 锁拒绝切换

> 2026-12-20（Round 43，用户指示恢复后）。docs/185 §148 已记 `sub_42DA20(0)` 开头在 `ctx+8852`（结果/收尾锁；docs/174 §7.4：`sub_45F5A0` 置 `ctx+8852=1`、`8856=1`）非 0 时直接返回。此前 `SlgScene::toggle_camera`（C 键与 HUD `pgcbt02` 共用）无此锁，出结果后仍可切 cam1↔cam2。本轮补上锁并加单测。

## 1. 改动

- `apps/desktop/src/modes/slg/scene.rs::toggle_camera`（改 `pub(super)` 供 `slg::tests` 访问）：
  ```rust
  if self.last_code.is_some() || self.finished {
      let line = format!("[SLG-CAM] {via} → 已出结果/收尾（ctx+8852 锁）忽略切换（sub_42DA20 提前返回）");
      self.push_log(line.clone());
      println!("[SLG] {line}");
      return;
  }
  ```
  等待态/战斗中照旧（有 real3d → `r3d.toggle_camera()`；无 real3d → no-op 日志）。C 键与 `pgcbt02` 点击都走此函数，故结果后两者均被拒。
- 新单测 `modes::slg::tests::camera_toggle_is_locked_after_result_like_sub_42da20`：`start_real(0x0111)` 等待态调用 → 日志无 “ctx+8852 锁”；`issue_all_attack()` 跑到 `last_code` 出现后调用 → 日志末尾出现 `测试结果后 → 已出结果/收尾（ctx+8852 锁）忽略切换`，且无实际切换日志（`当前相机`/`无真实 3D`）。（`scene.log` 为固定容量环形队列，断言取末尾 3 条。）

## 2. 验证

- `camera_toggle_is_locked_after_result...`：**1 passed / 0 failed**（1630 filtered）。
- 代码 `d24606a` → 台账（基线 `24606a` 对应 commit，`behavior_evidence` **21 passed**，remap 13 条 0 漂移）。
- 最终 release exe：**2026-12-20 23:37:42，9,723,392 B，SHA256 `1B78D6F0C86C2EBEB834B9BE5337FBF6720E156ADE8F872F89D71A0ED793115D`**（build_release 确认新于 `d24606a`）。
- 该 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**：真机 beam 39/39、HUD 10 路线 102 断言、behavior_evidence 21、input_audit、hud_fade_unit 1、hud_unit 8、rat_clock_unit 1、third_direction；既有全部截图哈希不变（各真机路线均在出结果前切换相机，未触及新锁）。
- 本轮未新增“出结果后按 C/点 pgcbt02”的真机路线：锁行为由单测覆盖；真机回归只证明既有路径零回归。

## 3. 诚实限制与剩余

- `ctx+8852` 在本实现映射为 `last_code.is_some() || finished`（出结果即锁；`last_code` 由判定写入，`finished` 为收尾后），未逐一对照 `sub_45F5A0` 的写入时刻做真机日志取证；若原版锁定时刻略早/略晚于此，需后续真机对照。
- 仍未接/未证同 docs/214：3D 行星/CFlare/ob41/ob01/hk/星空与完整相机语义（Space 对焦、0..5 选 AW、H/M/A/F/G 指令、选中对象计时重置、ring 边界）；M2 SP 回充/再开火/三标志/最后攻击者/槽1目标细节/射界/提前量/朝向/真实光束特效/其它武器类/AI/移动/任务；`CGRat::Show/Update` 引擎语义与 SP 回充运行期常量未证实（不臆造）。Goal 保持 active。提交链：`d24606a` → 台账 → docs/217 → 推送 `origin/main`。
