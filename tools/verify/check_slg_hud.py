#!/usr/bin/env python3
"""SLG 真实 HUD 交互自测（docs/197/198/202/203/204）：pguem1/2 低燃料警告 + pgusel 占用槽悬停光标
+ HP 三态探针 hpstates/hpstateshover（_1 中血 / _2 低血 / _2B 失效 / _1f 悬停）
+ Console 底条折叠 collapse / 折叠再展开 collapseexpand（pgcbt00/00f、pgcbt01f、200ms 淡出淡入）
+ collapseaway（折叠后鼠标移开 → 普通 pgcbt00 蓝色条）+ cambutton（悬停/点击 pgcbt02 → cam2，不开打）
+ cambuttontwice（同一按钮再点 → cam1；mid 恢复默认 cam1 仅按钮 f 差异）+ ratgreen（AW SP=100 探针 → 槽1..5 满 SP 绿闪 pgumax1..5.rat）。

用 release exe 真窗跑两条 debug cam-script 路线，解析日志并比对像素哈希：
  1) lowfuel：MU102 燃料 20%（→pguem1 黄 E）、MU103 燃料 0（→pguem2 红 E）；
  2) hoverslot：鼠标悬停槽 0（MU100）→ pgubt1_0f 焦点态 + pgusel@(42,295)；冻结后 pgusel 消失。
  3) hpstates（docs/203）：MU100 80% 受击后 _1 黄、MU101 10% _2 红、MU102 maxHP=0 _2B 深蓝、其余 _0；
  4) hpstateshover：同上三态 + 悬停槽0 → _1f（黄/白）+ pgusel；冻结后仅 _1f。
  5) collapse（docs/204）：悬停/点击展开底条 pgcbt01 → after_command 半透明淡出（仅控制台区）、
     mid/verdict 折叠只剩 pgcbt00f（206×8@(217,472)），战斗仍由随后 auto confirm 开打；
  6) collapseexpand：frame3 折叠、frame24 点击折叠底条 pgcbt00 → 重新展开；mid 恢复控制台（底条 pgcbt01f）。
  7) collapseaway（docs/205）：frame3 折叠、frame22 鼠标移开 → mid/verdict 只剩普通蓝色 pgcbt00（非 00f）。
  8) cambutton（docs/206）：frame3 悬停/点击 pgcbt02 → cam2（日志 [HUD-按钮]+[SLG-CAM]），鼠标停留 → pgcbt02f 22×22 高亮；
     C 键 toggle 对照：cam2 与默认 cam1 画面差异 bbox (0,0,537,362)，cambutton 与 toggle 仅按钮区 (221,449,243,471) 不同。
  9) cambuttontwice（docs/207）：frame3 点击 → cam2（02 与 cambutton 同哈希）；frame24 再点同一按钮 → cam1（03/04/05 与默认仅差按钮悬停区）。
 10) ratgreen（docs/208）：只读 debug 把 AW SP/haloSP 置 100 → verdict 左列槽1..5 真 .rat 绿闪（槽1/2 与低血红闪叠加为棕黄）。
十条都跑默认 0111 `--auto confirm --expect advance`：前两条、5/6/7/8/9/10 应 PASS Advance frames=1806 shots=5，
后两条（HP 调试改字段）应 PASS Advance frames=1806 shots=5，exit 0。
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
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "lowfuel PASS Advance frames=1806 shots=5")
    must("判定 code=1" in log, "lowfuel 判定 code=1")
    must("[HUD-调试] MU102 燃料 20000→4000（20% → pguem1" in log, "lowfuel 日志：MU102 20000→4000（20% → pguem1）")
    must("[HUD-调试] MU103 燃料 30000→0（0% → pguem2" in log, "lowfuel 日志：MU103 30000→0（0% → pguem2）")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "C8EA59067C4CD539")
    # docs/202：HP 三态图标生效后，槽0..2（低血/阵亡 → _2）在 mid/verdict 变红；02 仍同旧基线。
    expect_hash(h, "slg_0111_03_mid.png", "7ADC66C721F42972")
    expect_hash(h, "slg_0111_04_verdict.png", "32D04A2B0CFE966B")
    expect_hash(h, "slg_0111_05_finished.png", "16C30B7025D3E1AD")

    # ---------- 2) hoverslot：pgusel + f ----------
    print("\n[2/2] hoverslot（槽0 焦点 f + pgusel；冻结后 pgusel 消失）")
    rc, log, h = run_case("hoverslot", "hoverslot")
    must(rc == 0, f"hoverslot 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "hoverslot PASS Advance frames=1806 shots=5")
    must("相机输入脚本 hoverslot（1 个事件）" in log, "hoverslot 注入 1 个 PointerMove 事件")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "12C11983C33DD4E5")
    # docs/202：悬停槽0（低血 _2 → 悬停 _2f）叠在 HP 三态图标之上；02 仍同旧基线。
    expect_hash(h, "slg_0111_03_mid.png", "BA1DEEF904F3864B")
    expect_hash(h, "slg_0111_04_verdict.png", "85EEC36A3AD61B20")
    expect_hash(h, "slg_0111_05_finished.png", "6D7EE04CA58E583E")

    # ---------- 3) hpstates：_1/_2/_2B 基础三态 ----------
    print("\n[3/4] hpstates（_1 黄 / _2 红 / _2B 深蓝 / _0 青）")
    rc, log, h = run_case("hpstates", "hpstates")
    must(rc == 0, f"hpstates 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "hpstates PASS Advance frames=1806 shots=5")
    must("相机输入脚本 hpstates（0 个事件）" in log, "hpstates 注入 0 个 Pointer 事件")
    must("[HUD-调试] MU100 HP 7000→5600/7000（80% → 受击后落入 _1 中血区间（悬停 _1f）" in log, "hpstates 日志：MU100 80%→受击后 _1")
    must("[HUD-调试] MU101 HP 5000→500/5000（10% → _2 低血" in log, "hpstates 日志：MU101 10% → _2")
    must("[HUD-调试] MU102 当前HP 12000、最大HP 12000→0（最大HP=0 → _2B 失效" in log, "hpstates 日志：MU102 maxHP=0 → _2B")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "E42D7CA8A513C91B")
    expect_hash(h, "slg_0111_03_mid.png", "19564872634AD6D8")
    expect_hash(h, "slg_0111_04_verdict.png", "F77B491A6073C5C7")
    expect_hash(h, "slg_0111_05_finished.png", "A3862041919D3C83")

    # ---------- 4) hpstateshover：_1f + pgusel ----------
    print("\n[4/4] hpstateshover（槽0 中血 _1f 黄白 + pgusel；冻结后仅 _1f）")
    rc, log, h = run_case("hpstateshover", "hpstateshover")
    must(rc == 0, f"hpstateshover 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "hpstateshover PASS Advance frames=1806 shots=5")
    must("相机输入脚本 hpstateshover（1 个事件）" in log, "hpstateshover 注入 1 个 PointerMove 事件")
    must("[HUD-调试] MU102 当前HP 12000、最大HP 12000→0（最大HP=0 → _2B 失效" in log, "hpstateshover 日志：MU102 → _2B")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "79B2F9E49AA1CA23")
    expect_hash(h, "slg_0111_03_mid.png", "E165E52B84756819")
    expect_hash(h, "slg_0111_04_verdict.png", "6CEB4A8D7EDB0252")
    expect_hash(h, "slg_0111_05_finished.png", "5AE6019CA567FBDA")

    # ---------- 5) collapse：展开底条点击折叠 ----------
    print("\n[5/9] collapse（pgcbt01f → 200ms 淡出 → 0.25s 换 pgcbt00f；战斗仍正常）")
    rc, log, h = run_case("collapse", "collapse")
    must(rc == 0, f"collapse 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "collapse PASS Advance frames=1806 shots=5")
    must("相机输入脚本 collapse（2 个事件）" in log, "collapse 注入 PointerMove+Click 两个事件")
    must("[HUD-折叠] 点击展开底条 pgcbt01（320.0,476.0）→ 控制台淡出 200ms" in log, "collapse 日志：点击 pgcbt01 → 淡出 200ms")
    must("判定 code=1" in log and "@t=29.32s frame=1767 → 0.6s 收尾" in log, "collapse 未在 frame3 提前开打（仍由 auto confirm 后 818 帧判胜）")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "798E57A42D9B117F")
    expect_hash(h, "slg_0111_03_mid.png", "3E5375078E7DA574")
    expect_hash(h, "slg_0111_04_verdict.png", "778D49E0B12F2436")
    expect_hash(h, "slg_0111_05_finished.png", "E266CBC0657F386B")

    # ---------- 6) collapseexpand：折叠后点击 pgcbt00 重新展开 ----------
    print("\n[6/9] collapseexpand（frame3 折叠 → frame24 点击 pgcbt00 → 重开 pgcbt01f；mid 恢复控制台）")
    rc, log, h = run_case("collapseexpand", "collapseexpand")
    must(rc == 0, f"collapseexpand 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "collapseexpand PASS Advance frames=1806 shots=5")
    must("相机输入脚本 collapseexpand（2 个事件）" in log, "collapseexpand 注入初始 2 个事件")
    must("[HUD-折叠] 点击折叠底条 pgcbt00（320.0,476.0）→ 重开 pgcbase 等并淡入 200ms" in log, "collapseexpand 日志：点击 pgcbt00 → 重开淡入 200ms")
    must("frame=24 点击折叠底条 pgcbt00 重新展开控制台（collapseexpand）" in log, "collapseexpand 在 frame24 重新展开")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "798E57A42D9B117F")
    expect_hash(h, "slg_0111_03_mid.png", "5AE20A0C5595EC21")
    expect_hash(h, "slg_0111_04_verdict.png", "9BDA554D21AC458B")
    expect_hash(h, "slg_0111_05_finished.png", "6CDC8A08380C60A1")

    # ---------- 7) collapseaway：折叠后鼠标移开 → 普通 pgcbt00 ----------
    print("\n[7/9] collapseaway（frame3 折叠 → frame22 PointerMove(100,100) → mid/verdict 只剩普通蓝色 pgcbt00）")
    rc, log, h = run_case("collapseaway", "collapseaway")
    must(rc == 0, f"collapseaway 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "collapseaway PASS Advance frames=1806 shots=5")
    must("相机输入脚本 collapseaway（2 个事件）" in log, "collapseaway 注入初始 2 个事件")
    must("[HUD-折叠] 点击展开底条 pgcbt01（320.0,476.0）→ 控制台淡出 200ms" in log, "collapseaway 日志：点击 pgcbt01 → 淡出")
    must("frame=22 鼠标移开底条（collapseaway：悬停 f → 普通 pgcbt00）" in log, "collapseaway 在 frame22 移开鼠标")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "798E57A42D9B117F")
    expect_hash(h, "slg_0111_03_mid.png", "5E9127A0429B5CEB")
    expect_hash(h, "slg_0111_04_verdict.png", "FAA32E3DF4947AC9")
    expect_hash(h, "slg_0111_05_finished.png", "B4A20DF40773CA76")

    # ---------- 8) cambutton：pgcbt02 相机按钮点击 → cam2（不开打） ----------
    print("\n[8/9] cambutton（frame3 PointerMove(232,460)+Click → pgcbt02f 高亮 + cam1→cam2；PASS frames=1806）")
    rc, log, h = run_case("cambutton", "cambutton")
    must(rc == 0, f"cambutton 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "cambutton PASS Advance frames=1806 shots=5")
    must("相机输入脚本 cambutton（2 个事件）" in log, "cambutton 注入 PointerMove+Click 两个事件")
    must("[HUD-按钮] 点击 pgcbt02（232.0,460.0）→ sub_42DA20(ctx,0)：cam1↔cam2" in log, "cambutton 日志：HUD 消费点击并调 sub_42DA20")
    must("[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）" in log, "cambutton 日志：与 C 键同路径切到 cam2")
    must("判定 code=1" in log and "@t=29.32s frame=1767 → 0.6s 收尾" in log, "cambutton 未在 frame3 提前开打（仍由 auto confirm 后 818 帧判胜）")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "0EFEB6EC21939B99")
    expect_hash(h, "slg_0111_03_mid.png", "6707729CFBBF1040")
    expect_hash(h, "slg_0111_04_verdict.png", "0440AB87A97E0CCD")
    expect_hash(h, "slg_0111_05_finished.png", "9848FF6E8308F817")

    # ---------- 9) cambuttontwice：同一 pgcbt02 连点两次 cam1→cam2→cam1 ----------
    print("\n[9/9] cambuttontwice（frame3 点 → cam2；frame24 再点 → cam1；mid/verdict 与默认仅按钮 f 区差异）")
    rc, log, h = run_case("cambuttontwice", "cambuttontwice")
    must(rc == 0, f"cambuttontwice 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "cambuttontwice PASS Advance frames=1806 shots=5")
    must("相机输入脚本 cambuttontwice（2 个事件）" in log, "cambuttontwice 注入初始 2 个事件")
    must(log.count("[HUD-按钮] 点击 pgcbt02（232.0,460.0）→ sub_42DA20(ctx,0)：cam1↔cam2") == 2, "cambuttontwice HUD 按钮被点击并消费两次")
    must("[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）" in log, "第1次点击 → cam2")
    must("frame=24 第二次点击 pgcbt02（cambuttontwice：cam2 → cam1）" in log, "frame24 第二次点击")
    must("[SLG-CAM] HUD pgcbt02 点击 → 当前相机 cam1" in log, "第2次点击 → cam1（切回）")
    must("判定 code=1" in log and "@t=29.32s frame=1767 → 0.6s 收尾" in log, "cambuttontwice 两次点击均未提前开打")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "0EFEB6EC21939B99")
    expect_hash(h, "slg_0111_03_mid.png", "6DDE41F80C418655")
    expect_hash(h, "slg_0111_04_verdict.png", "45D4897E304BE1ED")
    expect_hash(h, "slg_0111_05_finished.png", "5505F98799230C9F")

    # ---------- 10) ratgreen：AW SP=100 探针 → pgumax1..5 满 SP 绿闪 ----------
    print("\n[10/10] ratgreen（frame3 debug SP=100 → 槽1..5 满 SP 绿闪真 .rat；verdict 目视绿/棕黄覆盖）")
    rc, log, h = run_case("ratgreen", "ratgreen")
    must(rc == 0, f"ratgreen 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance) phase=Done frames=1806 shots=5" in log, "ratgreen PASS Advance frames=1806 shots=5")
    must("[HUD-调试] AW 6 槽 SP（+556）与光环SP（+852）置 100 → 槽1..5 应显示 pgumax1..5 真 .rat 绿闪" in log, "ratgreen 日志：AW SP 置 100 探针")
    must("相机输入脚本 ratgreen（0 个事件）" in log, "ratgreen frame3 执行（无输入事件）")
    must("判定 code=1" in log and "@t=29.32s frame=1767 → 0.6s 收尾" in log, "ratgreen 不改战斗结果/timing")
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "20B8E55DDA75902F")
    expect_hash(h, "slg_0111_03_mid.png", "0BF0F640F8F4A30D")
    expect_hash(h, "slg_0111_04_verdict.png", "BC4AD58385782F0B")
    expect_hash(h, "slg_0111_05_finished.png", "091C92023AE38AF0")

    print(f"\n通过断言 {len(PASSES)}，失败 {len(FAILS)}")
    if FAILS:
        for f in FAILS:
            print(f"  ✗ {f}")
        return 1
    print("✅ SLG HUD 交互自测全部通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
