# docs/216 Round 32–33 最终 exe 门禁复核记录与状态快照（2026-12-20）

- 当前 HEAD：`d3c4154`（docs/215）；代码 `dce8661`（仅测试）；最终 release exe 2026-12-20 22:34:55，9,722,880 B，SHA256 `E63E333941D7409A4A33464615E58E95351B8AC8E01140FAF324CA3119D73974`；`origin/main` 已同步、工作树干净。
- Round 32 在最终 exe 上重跑 `tools/verify/check_slg_gate.py` → **exit 0，8/8 PASS**：`slg_m2_beam_selftest`（真机 39 断言，含 0121 结算回归）、`slg_hud_selftest`（真机 10 路线 102 断言，既有截图哈希全部命中）、`behavior_evidence`（21）、`input_audit`、`hud_fade_unit`（1）、`hud_unit`（8）、`rat_clock_unit`（1）、`third_direction`；日志 `_tmp/slg_gate/`。
- Round 33 无代码/文档功能变更，仅记录本次复核并再次确认状态：Goal 保持 **active**，未达 complete。
- 既有结论不变（docs/214）：① 命令自测工具可用并可回归；② M1 2D 文本只作护栏、未再扩写；③ 真实 HUD 已大量接入真 `SLGF_32` T32/条件/关键帧 `.rat` 动画（`pgured` 红闪、`pgumax` 绿闪、图标 HP 三态、底条折叠、PrimeObj 三色条、pgcbt02 相机点击等）；但 3D 全场景（行星 ob20A/frea CFlare/ob41/ob01/hk/星空、LOD/公转等）、完整相机语义（Space 对焦、0..5 选 AW、H/M/A/F/G 指令、ring 边界等）与 M2 完整规则（SP 回充/再开火/三标志/最后攻击者/槽1细节/射界/提前量/朝向/真实光束特效/其它武器类/AI/移动/任务）仍未 1:1。
- 未证实项：`CGRat::Show/Update` 循环/重置语义未反汇编证实（现为全局 raw-dt 时钟、`tick%50` 循环、Show 仅可见性）；SP 回充运行期常量 `B[13276..13288]`/`unit+972` 不可静态确证、态 3 写入者未证，未实现（不臆造）。
