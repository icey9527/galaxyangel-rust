#!/usr/bin/env python3
"""SLG 一键验收门禁（docs/196/201/211）：M2 真机自测 + HUD 交互自测 + 台账 + 输入审计 + HUD 淡入单测 + HUD 单元测试 + 方向③。

用法（先构建 release）：`F:\\python311\\python.exe tools\\verify\\check_slg_gate.py`
  - 依赖 `target/release/desktop.exe`、`GA_SAVE_DIR`（默认 `D:\\ga`）。
  - 各阶段完整输出写到 `_tmp/slg_gate/<stage>.log`；控制台只打印阶段结果与失败尾部。
  - 退出码 0 = 全部门禁通过；1 = 任一失败；2 = 缺 exe。
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXE = ROOT / "target" / "release" / "desktop.exe"
OUT = ROOT / "_tmp" / "slg_gate"
SAVE_DIR = os.environ.get("GA_SAVE_DIR", r"D:\ga")
PY = sys.executable


def run_stage(name: str, argv: list[str], timeout: int = 600) -> tuple[bool, str]:
    env = os.environ.copy()
    env["GA_SAVE_DIR"] = SAVE_DIR
    env["PYTHONIOENCODING"] = "utf-8"
    print(f"\n=== [{name}] {' '.join(argv[:4])} ...")
    try:
        p = subprocess.run(
            argv, cwd=str(ROOT), env=env, capture_output=True, text=True,
            encoding="utf-8", errors="replace", timeout=timeout,
        )
        log = p.stdout + "\n" + p.stderr
        ok = p.returncode == 0
    except subprocess.TimeoutExpired as e:
        log = f"TIMEOUT after {timeout}s\n{e.stdout or ''}\n{e.stderr or ''}"
        ok = False
    (OUT / f"{name}.log").write_text(log, encoding="utf-8")
    print(f"    -> {'PASS' if ok else 'FAIL'}")
    if not ok:
        tail = [ln for ln in log.splitlines() if ln.strip()][-8:]
        for ln in tail:
            print(f"    | {ln[:220]}")
    return ok, log


def main() -> int:
    if not EXE.is_file():
        print(f"缺少 release exe：{EXE}（先运行 tools/build_release.ps1）")
        return 2
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    results: list[tuple[str, bool]] = []

    results.append(("slg_m2_beam_selftest", run_stage(
        "slg_m2_beam_selftest", [PY, "tools/verify/check_slg_m2_beam.py"])[0]))
    results.append(("slg_hud_selftest", run_stage(
        "slg_hud_selftest", [PY, "tools/verify/check_slg_hud.py"])[0]))
    results.append(("behavior_evidence", run_stage(
        "behavior_evidence",
        ["cargo", "test", "-p", "desktop", "--test", "behavior_evidence"])[0]))
    results.append(("input_audit", run_stage(
        "input_audit",
        ["cargo", "test", "-p", "desktop", "--test", "input_audit"])[0]))
    results.append(("hud_fade_unit", run_stage(
        "hud_fade_unit",
        ["cargo", "test", "-p", "desktop", "--bin", "desktop",
         "hud_console_fade_in_200ms_tracks_render_clock_even_while_waiting"])[0]))
    # docs/211：HUD 模块全部单测（图标 HP 三态、PrimeObj 几何、rat_visibility 条件、
    # 真 .rat 载入/关键帧相位/50tick 回绕等）；避免只跑淡入单测漏掉 HUD 回归。
    results.append(("hud_unit", run_stage(
        "hud_unit",
        ["cargo", "test", "-p", "desktop", "--bin", "desktop",
         "slg::hud::tests::"])[0]))
    # docs/212：HUD `.rat` raw-dt 时钟单测在 modes::slg::tests 模块（非 slg::hud::tests），单列阶段纳入门禁。
    results.append(("rat_clock_unit", run_stage(
        "rat_clock_unit",
        ["cargo", "test", "-p", "desktop", "--bin", "desktop",
         "hud_rat_clock_advances_by_raw_dt_while_waiting_and_during_battle"])[0]))
    results.append(("third_direction", run_stage(
        "third_direction", [PY, "tools/verify/check_third_direction.py", "--strict"])[0]))

    print("\n=== SLG gate summary ===")
    for name, ok in results:
        print(f"  {'PASS' if ok else 'FAIL'}  {name}")
    bad = [n for n, ok in results if not ok]
    print(f"  logs: {OUT}")
    if bad:
        print(f"  ❌ FAIL: {', '.join(bad)}")
        return 1
    print("  ✅ SLG gate 全部通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
