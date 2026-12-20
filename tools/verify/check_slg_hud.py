#!/usr/bin/env python3
"""SLG 真实 HUD 交互自测（docs/197/198/202/203）：pguem1/2 低燃料警告 + pgusel 占用槽悬停光标
+ HP 三态探针 hpstates/hpstateshover（_1 中血 / _2 低血 / _2B 失效 / _1f 悬停）。

用 release exe 真窗跑两条 debug cam-script 路线，解析日志并比对像素哈希：
  1) lowfuel：MU102 燃料 20%（→pguem1 黄 E）、MU103 燃料 0（→pguem2 红 E）；
  2) hoverslot：鼠标悬停槽 0（MU100）→ pgubt1_0f 焦点态 + pgusel@(42,295)；冻结后 pgusel 消失。
  3) hpstates（docs/203）：MU100 80% 受击后 _1 黄、MU101 10% _2 红、MU102 maxHP=0 _2B 深蓝、其余 _0；
  4) hpstateshover：同上三态 + 悬停槽0 → _1f（黄/白）+ pgusel；冻结后仅 _1f。
四条都跑默认 0111 `--auto confirm --expect advance`：前两条应 PASS Advance frames=857 shots=5，
后两条（HP 调试改字段）应 PASS Advance frames=407 shots=5，exit 0。
用法：`F:\\python311\\python.exe tools\\verify\\check_slg_hud.py`（先构建 release）。
输出：`_tmp/slg_hud_selftest/{lowfuel,hoverslot}/`（png）与 `*.log`；退出码 0=全过。
"""
from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXE = ROOT / "target" / "release" / "desktop.exe"
OUT = ROOT / "_tmp" / "slg_hud_selftest"
SAVE_DIR = os.environ.get("GA_SAVE_DIR", r"D:\ga")

FAILS: list[str] = []
PASSES: list[str] = []


def must(cond: bool, msg: str) -> None:
    if cond:
        PASSES.append(msg)
    else:
        FAILS.append(msg)
        print(f"  [FAIL] {msg}")


def run_case(name: str, script: str) -> tuple[int, str, dict[str, str]]:
    shots = OUT / name
    if shots.exists():
        shutil.rmtree(shots)
    shots.mkdir(parents=True)
    env = os.environ.copy()
    env["GA_SAVE_DIR"] = SAVE_DIR
    env["GA_SHOT_DIR"] = str(shots)
    env["PYTHONIOENCODING"] = "utf-8"
    args = [
        "--debug", "slg", "--payload", "0x0111", "--auto", "confirm",
        "--expect", "advance", "--cam-script", script,
    ]
    p = subprocess.run(
        [str(EXE), *args], cwd=str(ROOT), env=env, capture_output=True, text=True,
        encoding="utf-8", errors="replace", timeout=300,
    )
    log = p.stdout + "\n" + p.stderr
    (OUT / f"{name}.log").write_text(log, encoding="utf-8")
    digests: dict[str, str] = {}
    for f in sorted(shots.glob("*.png")):
        digests[f.name] = hashlib.sha256(f.read_bytes()).hexdigest()[:16].upper()
    return p.returncode, log, digests


def expect_hash(digests: dict[str, str], name: str, want: str) -> None:
    got = digests.get(name)
    must(got == want, f"{name} 哈希={got}（期望 {want}）")


def main() -> int:
    if not EXE.is_file():
        print(f"缺少 release exe：{EXE}（先运行 tools/build_release.ps1）")
        return 2
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    print(f"exe={EXE}\nsha256={hashlib.sha256(EXE.read_bytes()).hexdigest()}\nlogs={OUT}")

    # ---------- 1) lowfuel：pguem1/2 ----------
    print("\n[1/2] lowfuel（pguem1 黄 E / pguem2 红 E）")
    rc, log, h = run_case("lowfuel", "lowfuel")
    must(rc == 0, f"lowfuel 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=857 shots=5" in log, "lowfuel PASS Advance frames=857 shots=5")
    must("判定 code=1" in log, "lowfuel 判定 code=1")
    must("[HUD-调试] MU102 燃料 20000→4000（20% → pguem1" in log, "lowfuel 日志：MU102 20000→4000（20% → pguem1）")
    must("[HUD-调试] MU103 燃料 30000→0（0% → pguem2" in log, "lowfuel 日志：MU103 30000→0（0% → pguem2）")
    expect_hash(h, "slg_0111_01_waiting.png", "69DA8DD12A3CBE30")
    expect_hash(h, "slg_0111_02_after_command.png", "5DF7866F53C97EDE")
    # docs/202：HP 三态图标生效后，槽0..2（低血/阵亡 → _2）在 mid/verdict 变红；02 仍同旧基线。
    expect_hash(h, "slg_0111_03_mid.png", "D184444E6F81AFE4")
    expect_hash(h, "slg_0111_04_verdict.png", "77A0ED2E162D148E")
    expect_hash(h, "slg_0111_05_finished.png", "77A0ED2E162D148E")

    # ---------- 2) hoverslot：pgusel + f ----------
    print("\n[2/2] hoverslot（槽0 焦点 f + pgusel；冻结后 pgusel 消失）")
    rc, log, h = run_case("hoverslot", "hoverslot")
    must(rc == 0, f"hoverslot 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=857 shots=5" in log, "hoverslot PASS Advance frames=857 shots=5")
    must("相机输入脚本 hoverslot（1 个事件）" in log, "hoverslot 注入 1 个 PointerMove 事件")
    expect_hash(h, "slg_0111_01_waiting.png", "69DA8DD12A3CBE30")
    expect_hash(h, "slg_0111_02_after_command.png", "9E094A3F26C048CB")
    # docs/202：悬停槽0（低血 _2 → 悬停 _2f）叠在 HP 三态图标之上；02 仍同旧基线。
    expect_hash(h, "slg_0111_03_mid.png", "487FFB964F89E421")
    expect_hash(h, "slg_0111_04_verdict.png", "7374C49B868B7350")
    expect_hash(h, "slg_0111_05_finished.png", "7374C49B868B7350")

    # ---------- 3) hpstates：_1/_2/_2B 基础三态 ----------
    print("\n[3/4] hpstates（_1 黄 / _2 红 / _2B 深蓝 / _0 青）")
    rc, log, h = run_case("hpstates", "hpstates")
    must(rc == 0, f"hpstates 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=407 shots=5" in log, "hpstates PASS Advance frames=407 shots=5")
    must("相机输入脚本 hpstates（0 个事件）" in log, "hpstates 注入 0 个 Pointer 事件")
    must("[HUD-调试] MU100 HP 7000→5600/7000（80% → 受击后落入 _1 中血区间（悬停 _1f）" in log, "hpstates 日志：MU100 80%→受击后 _1")
    must("[HUD-调试] MU101 HP 5000→500/5000（10% → _2 低血" in log, "hpstates 日志：MU101 10% → _2")
    must("[HUD-调试] MU102 当前HP 12000、最大HP 12000→0（最大HP=0 → _2B 失效" in log, "hpstates 日志：MU102 maxHP=0 → _2B")
    expect_hash(h, "slg_0111_01_waiting.png", "69DA8DD12A3CBE30")
    expect_hash(h, "slg_0111_02_after_command.png", "9175C4213DF3AECF")
    expect_hash(h, "slg_0111_03_mid.png", "80E0ED99FE1B423E")
    expect_hash(h, "slg_0111_04_verdict.png", "199306AC82C29E73")
    expect_hash(h, "slg_0111_05_finished.png", "199306AC82C29E73")

    # ---------- 4) hpstateshover：_1f + pgusel ----------
    print("\n[4/4] hpstateshover（槽0 中血 _1f 黄白 + pgusel；冻结后仅 _1f）")
    rc, log, h = run_case("hpstateshover", "hpstateshover")
    must(rc == 0, f"hpstateshover 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=407 shots=5" in log, "hpstateshover PASS Advance frames=407 shots=5")
    must("相机输入脚本 hpstateshover（1 个事件）" in log, "hpstateshover 注入 1 个 PointerMove 事件")
    must("[HUD-调试] MU102 当前HP 12000、最大HP 12000→0（最大HP=0 → _2B 失效" in log, "hpstateshover 日志：MU102 → _2B")
    expect_hash(h, "slg_0111_01_waiting.png", "69DA8DD12A3CBE30")
    expect_hash(h, "slg_0111_02_after_command.png", "156123C13759B10E")
    expect_hash(h, "slg_0111_03_mid.png", "4E2A431CA764B00E")
    expect_hash(h, "slg_0111_04_verdict.png", "AAFC3F7A2A0ABC23")
    expect_hash(h, "slg_0111_05_finished.png", "AAFC3F7A2A0ABC23")

    print(f"\n通过断言 {len(PASSES)}，失败 {len(FAILS)}")
    if FAILS:
        for f in FAILS:
            print(f"  ✗ {f}")
        return 1
    print("✅ SLG HUD 交互自测全部通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
