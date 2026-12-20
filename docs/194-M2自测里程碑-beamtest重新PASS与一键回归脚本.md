# docs/194 M2 自测里程碑：`check_slg_m2_beam.py` 一键真机回归 + beamtest 重新 PASS（2026-12-20）

> **开场帧基线已由 docs/195 更新**：真实 HUD 加入控制台 `pgcbase`/`pgcbt01` 的 200ms 淡入后，`01_waiting` 与 `02_after_command` 变为半透明（默认 0111：`01=69DA8DD12A3CBE30`、`02=C9DBC1530CF58074`；beam：`01=69DA8DD12A3CBE30`、`02=218EB98CA01D6EFB`）；`03_mid` 及之后的哈希不变。自测脚本已更新期望值并 31/31 通过（docs/195 §4）；本文其它结论（beamtest 重新 PASS GameOver frames=227、延迟命中数值）仍有效。

> 取代 docs/193 §4 的「beamtest 沙箱 max-frames FAIL 属预期」：本轮补上 debug 命中后收尾与自测脚本，**beamtest 在 release 真窗上重新 PASS GameOver**，默认 0111/0121 继续 PASS 且哈希零回归。核心战斗规则本身未变（仍是 UN1002 槽 0 + docs/192/193 的成长合并/两笔燃料/3.0s 飞行门控）；其它单位仍是 M1 占位。

## 1. 问题与修复（仅 debug-tools）

docs/193 用 debug 给 MU101 HP +200000、受保护 MU103 HP +61000 让真机战局活过 3.0s 飞行门控，但加成后 EF 占位一直打 MU101（205000 HP 的坦克），MU103 不会被击毁 → 沙箱在 `--max-frames 230/340` 都没有 outcome，报 max-frames FAIL。

本轮在 `step_beam_unit` 的真实命中结算**之后**（`#[cfg(feature="debug-tools")] if self.debug_beam_only`）：

- 把 MU101 与受保护 MU103 的当前 HP 都压到 1（日志：`[M2-0x1002 调试] 真实命中已取证；MU101 HP 184161→1、受保护 MU103 HP 91000→1（仅促使 M1 占位战局自然收尾进入 code=7；不改命中伤害/MU201）`）。
- 同一 tick EF 占位击毁 MU101（`[M1占位 t=3.01s] MU201(WE670) 击毁 MU101「功夫战机」 伤害 1667（ceil(5000/3)）`）与 MU103（`MU206(WE670) 击毁 MU103「巴莫尔级巡洋舰」 伤害 10000`）→ `判定 code=7 负 @t=3.01s frame=188 → 0.6s 收尾`。
- **不改**光束伤害、MU201 HP、MU101 SP、燃料两笔或 3.0s 飞行门控；`--cam-script beamtest` 之外（默认局/正常游戏）不触发；所有改动只影响 debug 验证场景的收尾方式。
- 命中日志本身已证明命中在 t=3.01s（flight=3.007s）、HP 30000→16001、伤害 13999、燃料 8400；随后 code7 只是让 M1 占位战局有结局供沙箱 `--expect any` 验收。

## 2. 一键自测/回归脚本 `tools/verify/check_slg_m2_beam.py`

- 用法：先 `powershell -ExecutionPolicy Bypass -File tools/build_release.ps1` 构建 release，再 `F:\python311\python.exe tools\verify\check_slg_m2_beam.py`（依赖 stdlib；自动读 `target/release/desktop.exe`，`GA_SAVE_DIR` 默认 `D:\ga`）。
- 脚本创建 `_tmp/m2_selftest/{beam,default,result0121}/` 截图目录，日志 `_tmp/m2_selftest/{beam,default,result0121}.log`，逐条断言（共 31 条，任一失败退出码 1）：
  1. **beamtest**：`--debug slg --payload 0x0111 --auto confirm --expect any --cam-script beamtest --max-frames 320`；断言 exit 0、`PASS outcome=Some(GameOver)`、`判定 code=7`、debug 放置/Hp 加成/仅 MU101 下令、发射日志 `光束槽0发射（sub_451E30）`、`预计命中伤害 raw=13999.99976→13999`、`飞行满 Q+760×0.001=3.000s 才结算`、`开火持续 1.007s > Q+764 1.000s 结束（sub_4520C0）：再扣燃料 9200 → 8400（本发两笔共 1600）`、`光束槽0命中 MU201「巴莫尔级巡洋舰」：HP 30000→16001，伤害 13999`、`飞行3.007s≥Q+760×0.001 3.000s`、仅一次 `光束槽0命中 MU201`、命中后 debug 收尾行 `真实命中已取证；MU101 HP 184161→1、受保护 MU103 HP 91000→1`、首笔燃料 `燃料→9200`；截图哈希 `01=2855866790A157BE / 02=F0C52D41506E7B03 / 04=05=B2B8FA179F1BE70B`（命中当 tick 即收尾，code7 在 frame188 < MID 200，因此本轮无 03_mid）。
  2. **默认 0111**：`--debug slg --payload 0x0111 --auto confirm --expect advance`；断言 exit 0、`PASS outcome=Some(Advance)`、`判定 code=1`、日志无任何 `[M2-0x1002`（MU101 出生距离 >10000 零输出）、截图 `01=2855866790A157BE / 02=A1875598C21520CE / 03=F23BD67F4A371EFD / 04=5A464C40677A9D19` 与基线一致。
  3. **0121 result**：`--debug slg --payload 0x0121 --auto confirm --expect result`；断言 exit 0、`PASS outcome=Some(Result)`、`result_01_resting=378EA9AF25553C8D`。
- 输出示例（本轮最终 exe）：`通过断言 31，失败 0` / `✅ SLG M2 beam 自测/回归全部通过`，exit 0。

## 3. 真机结果（最终 release exe）

- 最终 exe：**2026-12-20 18:26:21，9,657,344 B，SHA256 `2CE3087BB65640ED43E8B1FDD264FCBE943BBFBCD160451362400BBCFC137D15`**；由 `tools/build_release.ps1` 构建并确认比代码 commit `329aa6d` 新。
- 自测脚本：`F:\python311\python.exe tools\verify\check_slg_m2_beam.py` → **31 通过 / 0 失败，exit 0**；日志与截图在 `_tmp/m2_selftest/`。
- **beamtest**（`_tmp/m2_selftest/beam.log`）：关键行
  - `t=0.00s 光束槽0发射（sub_451E30）→ MU201…：距离1500.0∈(1000,4000)，基数20000，SP 100→0，倍率1.00，燃料→9200；预计命中伤害 raw=13999.99976→13999（飞行满 Q+760×0.001=3.000s 才结算，sub_457CA0）`
  - `t=1.01s 开火持续 1.007s > Q+764 1.000s 结束（sub_4520C0）：再扣燃料 9200 → 8400（本发两笔共 1600）`
  - `t=3.01s 光束槽0命中 MU201「巴莫尔级巡洋舰」：HP 30000→16001，伤害 13999（raw=13999.99976 … 飞行3.007s≥Q+760×0.001 3.000s；当前燃料8400；SP 0，倍率1.00）`
  - `[M2-0x1002 调试] 真实命中已取证；MU101 HP 184161→1、受保护 MU103 HP 91000→1…`
  - `[M1 开发占位] mp01_1_1.tbl 判定 code=7（保护单位全灭…）@t=3.01s frame=188 → 0.6s 收尾`
  - `PASS outcome=Some(GameOver) phase=Done frames=227 shots=4（payload=0x0111 auto=confirm expect=any）`
  - 截图：`01=2855866790A157BE / 02=F0C52D41506E7B03 / 04_verdict=05_finished=B2B8FA179F1BE70B`。已 `read_image` 目视 `04_verdict`：真实 640×480 窗口 + 真实 HUD、`AW 2/6 EF 13/13 code=7（負）`、时间 `014:56.99`，是既有 M1 结算/收尾黑场+HUD 表现（无错位/黑屏回归）；画面层仍无光束/HP 显示。
- **默认 0111**（`_tmp/m2_selftest/default.log`）：`PASS outcome=Some(Advance) frames=857 shots=5`，无 M2 行；截图哈希与 docs/190/191/192/193 基线全一致（脚本已核）。
- **0121**（`_tmp/m2_selftest/result0121.log`）：`PASS outcome=Some(Result) frames=421 shots=7`；`result_01_resting=378EA9AF25553C8D` 一致。

## 4. 测试与收口

- 测试：`cargo test -p desktop --bin desktop` → **1607 passed / 0 failed / 10 ignored**（44.41s，caa3fca 前跑；其后仅 debug 收尾/断言位置/脚本变化，`m2_beam_slice` 单测单独通过）；`modes::slg::rules` → 7 passed；`behavior_evidence` → **21 passed**（基线 `329aa6d`）；`input_audit` → 11 passed；`rt-gfx` → 176+4 passed；方向③ → exit 0。
- 提交：自测/收尾初版 `caa3fca`（台账 `d72c686`）→ 坦克收尾修正 `18c02e9` → 断言位置修正 `329aa6d`（台账 `7dcb9c6`，基线 `329aa6d`，21 passed）→ docs/194 脚本期望值更新与真机记录 `docs commit`（后于代码；最终 HEAD 见 `git log`）。脚本本身为 Python，不在 cargo 代码哈希内，committed 后不影响台账。
- 仍缺（M2 继续）：槽 1 完整链（生成/索敌/飞行/命中）、SP 回充与再次开火、射界角 `Q+320`/提前量/朝向、三标志门控/最后攻击者句柄、真实光束对象/轨迹/特效、其它武器类（0x1001/0x1003-1005）、AI/移动/任务。p3g 保持 active。
