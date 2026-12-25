#!/usr/bin/env python3
"""SLG M2 第三轮光束切片真机自测/回归（docs/193、docs/194、docs/260）。

用 release exe 真窗 + 真 3D/HUD 跑四条路线，解析日志并比对截图哈希：
  1) beamtest（--expect any，max-frames 320）：UN1002 槽0发射→1.0s 第二笔燃料→3.0s 飞行命中→
     debug 压 MU103 到 1 HP 让占位战局自然收尾 code=7（GameOver）。
  2) 默认 0111（--expect advance）：MU101 出生距离 >10000 零输出，M1 占位全歼 EF → Advance；
     截图应与 docs/190/191/192 基线逐字节一致（零回归）。
  3) 0121（--expect result）：结算路线 PASS。
  4) adv-slg --no-m（docs/260）：真实 AdvScene 读档（ga01.sav）→ 默认可玩 SLG（不按 M、无 preview）
     → 成长存档（trailer records[1]）下 MU101 攻 0.75：0x1002 槽0 一发 30000 秒杀 MU201 →
     WE670 还击 2 轮 × 3 管 = 6 发、0 命中（We670Hit×0，如实钉住；不许为好看调数值）。
     不断言 frames 具体数字（真实 dt 抖动）；截图只断 2 张 + 文件名（07 随 dt 抖动）。

运行：`F:\python311\python.exe tools\verify\check_slg_m2_beam.py`（先构建 release）。
日志与截图写到 `_tmp/m2_selftest/`；退出码 0=全部通过。
"""
from __future__ import annotations

import hashlib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXE = ROOT / "target" / "release" / "desktop.exe"
OUT = ROOT / "_tmp" / "m2_selftest"
SAVE_DIR = os.environ.get("GA_SAVE_DIR", r"D:\ga")

FAILS: list[str] = []
PASSES: list[str] = []


def must(cond: bool, msg: str) -> None:
    if cond:
        PASSES.append(msg)
    else:
        FAILS.append(msg)
        print(f"  [FAIL] {msg}")


def run_case(name: str, args: list[str]) -> tuple[int, str, dict[str, str]]:
    shots = OUT / name
    if shots.exists():
        shutil.rmtree(shots)
    shots.mkdir(parents=True)
    env = os.environ.copy()
    env["GA_SAVE_DIR"] = SAVE_DIR
    env["GA_SHOT_DIR"] = str(shots)
    env["PYTHONIOENCODING"] = "utf-8"
    p = subprocess.run(
        [str(EXE), *args],
        cwd=str(ROOT),
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=300,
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
        print(f"缺少 release exe：{EXE}")
        return 2
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    print(f"exe={EXE}\nsha256={hashlib.sha256(EXE.read_bytes()).hexdigest()}\nlogs={OUT}")

    # ---------- 1) beamtest ----------
    print("\n[1/4] beamtest（UN1002 槽0 飞行门控延迟命中 + debug 收尾）")
    rc, log, h = run_case(
        "beam",
        [
            "--debug", "slg", "--payload", "0x0111", "--auto", "confirm",
            "--expect", "any", "--cam-script", "beamtest", "--max-frames", "320",
        ],
    )
    must(rc == 0, f"beamtest 退出码={rc}（期望 0）")
    must("PASS outcome=Some(GameOver)" in log, "beamtest 沙箱 PASS outcome=GameOver")
    must("判定 code=7" in log, "占位战局自然判负 code=7")
    for needle in [
        "把 MU101 放到 MU201 旁 1500 处",
        "HP 5000→205000",
        "受保护单位 MU103 HP 30000→91000",
        "仅 MU101 下令攻击 MU201",
        "光束槽0发射（sub_451E30）",
        "预计命中伤害 raw=13999.99976→13999",
        "飞行满 Q+760×0.001=3.000s 才结算",
        "开火持续 1.007s > Q+764 1.000s 结束（sub_4520C0）：再扣燃料 9200 → 8400（本发两笔共 1600）",
        "光束槽0命中 MU201「巴莫尔级巡洋舰」：HP 30000→16001，伤害 13999",
        "飞行3.007s≥Q+760×0.001 3.000s",
        # docs/200：槽 1（1856 请求→1888 启动→独立 3.0s 飞行→Q+756 基数 50000 命中击毁）
        "槽1触发（+1856=1，sub_4520C0）",
        "光束槽1命中 MU201「巴莫尔级巡洋舰」：HP 16001→0，伤害 16001",
        "raw=34999.99940",
        "×基数50000×攻击0.35",
        "飞行3.017s≥Q+760×0.001 3.000s",
        "光束槽1击毁 MU201「巴莫尔级巡洋舰」",
        "槽1命中已取证；MU101 HP 168657→1、受保护 MU103 HP 91000→1",
    ]:
        must(needle in log, f"beamtest 日志含：{needle}")
    must(log.count("光束槽0命中 MU201「巴莫尔级巡洋舰」") == 1, "光束槽0 命中只结算一次")
    must(log.count("光束槽1命中 MU201「巴莫尔级巡洋舰」") == 1, "光束槽1 命中只结算一次")
    must("燃料→9200" in log, "开火首笔燃料 10000→9200")
    # docs/195：HUD 控制台开场 200ms 淡入（pgcbase+pgcbt01），frame2/10 为半透明新基线。
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    # docs/202：HP 三态图标生效后，beam 首回合槽0（MU100 中血→_1 黄）及后续低血/阵亡槽变红。
    expect_hash(h, "slg_0111_02_after_command.png", "8044D0D3B213288E")
    # docs/200：槽 1 命中（t≈4.02s）后 code7 在 frame278（晚于 MID 200），所以 03_mid 又出现
    # （此时槽 0 已命中、槽 1 仍在飞行；哈希与 docs/193 的 03_mid 相同）。04/05 为新的收尾画面。
    expect_hash(h, "slg_0111_03_mid.png", "1D23288B3928FC95")
    expect_hash(h, "slg_0111_04_verdict.png", "4EBA656C68A9B343")
    expect_hash(h, "slg_0111_05_finished.png", "D97D923838F6595C")

    # ---------- 2) 默认 0111 ----------
    print("\n[2/4] 默认 0111（--expect advance；docs/254 起 MU101 走真实 0x1002）")
    rc, log, h = run_case(
        "default",
        ["--debug", "slg", "--payload", "0x0111", "--auto", "confirm", "--expect", "advance"],
    )
    must(rc == 0, f"默认 0111 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Advance)" in log, "默认 0111 PASS outcome=Advance")
    must("判定 code=1" in log, "默认 0111 判定 code=1（全歼 EF）")
    # docs/254 路线 A′：默认局 MU101 真的机动到 MU201 射程内并用真实 0x1002 打死它。
    # 旧断言「日志无 [M2-0x1002]（零输出）」记录的是**旧缺陷**（主角舰全程零输出）；
    # 这里按新真值换成**更严格的逐条精确断言**（不是放宽：0 条 → 精确 2 发命中且数值全钉）。
    must("[SLG-REAL] 默认可玩流程真实对已接通" in log, "默认 0111 真实对已接通（MU101→MU201）")
    must("初始距离 19043" in log, "坐标桥：初始距离 19043（au 真值，不是地图 #105 坐标）")
    must(
        "[M2-0x1002 t=25.29s] MU101 光束槽0发射" in log,
        "槽0 发射 @t=25.29s（距离 3993.0 ∈ (1000,4000)）",
    )
    must("停止推进并冻结位姿" in log, "进入真实距离门后停止推进（不撞上去）")
    must(
        "MU101 光束槽0命中 MU201" in log and "HP 30000→16001，伤害 13999" in log,
        "槽0 命中：MU201 30000→16001，真实伤害 13999",
    )
    must(
        "MU101 光束槽1命中 MU201" in log and "HP 16001→0，伤害 16001" in log,
        "槽1 命中：MU201 16001→0，真实伤害 16001（击毁）",
    )
    # 反向：真实对只有 MU101 一条 —— 其余 17 单位不得产生任何光束日志。
    must(
        log.count("[M2-0x1002") == 6,
        f"真实对只有 MU101 一条：光束日志恰 6 行，实际 {log.count('[M2-0x1002')} 行",
    )
    expect_hash(h, "slg_0111_01_waiting.png", "E66A19EBB786A1DA")
    expect_hash(h, "slg_0111_02_after_command.png", "62D46DAD91007D16")
    # docs/202：默认局 mid（AW4/6）槽0..2 低血/阵亡 → _2 红；verdict（AW3/6）槽0..2 红、槽3..5 蓝。
    # docs/254 起：MU101 会机动并开火，战斗 13.51s → 29.32s，故 mid/verdict 必然变（口径变更）。
    expect_hash(h, "slg_0111_03_mid.png", "C195789FE8361E55")
    expect_hash(h, "slg_0111_04_verdict.png", "EDC8BC7EB2E41062")

    # ---------- 3) 0121 result ----------
    print("\n[3/4] 0121 result 回归")
    rc, log, h = run_case(
        "result0121",
        ["--debug", "slg", "--payload", "0x0121", "--auto", "confirm", "--expect", "result"],
    )
    must(rc == 0, f"0121 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Result)" in log, "0121 PASS outcome=Result")
    expect_hash(h, "slg_0121_result_01_resting.png", "378EA9AF25553C8D")

    # ---------- 4) adv-slg --no-m（真实 ADV→默认 SLG 可玩流程，docs/260） ----------
    print("\n[4/4] adv-slg --no-m（真实 AdvScene→默认 SLG；成长存档；不按 M）")
    rc, log, h = run_case(
        "advslg_no_m",
        ["--debug", "adv-slg", "--no-m", "--max-frames", "20000"],
    )
    must(rc == 0, f"adv-slg --no-m 退出码={rc}（期望 0）")
    must("断言 5/5 通过" in log, "adv-slg --no-m 内置断言 5/5 通过")
    must("最终阶段 Done" in log, "adv-slg --no-m 最终阶段 Done")
    must(
        "[adv-slg] PASS：真实 AdvScene→SLG" in log,
        "adv-slg --no-m PASS（真实 AdvScene→SLG 全链路）",
    )
    must(
        "判定 code=1" in log and "收尾完成 → Advance（code=1）" in log,
        "默认 M1 判定 code=1 → Advance",
    )
    # 成长存档（docs/260）：start_slg 用 SaveMirror.trailer_records 覆盖；
    # records[1] 的 dword7=2 → a5=2 → 攻 0.5*(0.70+0+0.8)=0.75、防 0.5*(0.20+0+0.8)=0.50。
    # fresh 沙盒（无存档上下文，a5=a6=0）是 0.35 / 0.10。这是真值，不许为好看改数值。
    must(
        "[SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.750 防 0.20→0.500"
        in log,
        "成长合并：存档 trailer records[1] → MU101 攻 0.70→0.750 / 防 0.20→0.500",
    )
    must(
        "MU101 光束槽0命中 MU201" in log
        and "HP 30000→0，伤害 30000" in log
        and "攻击0.75" in log,
        "成长档 0x1002 槽0：攻击 0.75 → 伤害 30000 一发击毁 MU201（HP 30000→0）",
    )
    must(
        "跳转台账含 IDS0104=true" in log and "0140.scn" in log,
        "Advance 后按 Exit(2) 快照跳 0140.scn（IDS0104）",
    )
    # 还击：成长存档下 MU201 槽0 真实 WE670 仍开火（2 轮 × 3 管 = 6 发），但 0 命中。
    # 如实钉住 We670Hit×0（不是放宽、不是压制火力）：成长后的 MU101 防御 0.50 → WE670 raw=225；
    # 而 0x1002 槽0 在 ~28.27s 就把 MU201 打死了，WE670 没有命中窗口（首轮 3 发 end=range，
    # 第二轮 3 发在 MU201 阵亡时仍在飞）。
    must("[SLG-WE670] setup（默认可玩流程真实对）" in log, "默认局 WE670 还击已建态（setup）")
    must("We670Hit×0" in log, "WE670 还击未命中：drain 行含 We670Hit×0")
    we670_fire = sum(int(n) for n in re.findall(r"We670Fire×(\d+)", log))
    we670_hit = sum(int(n) for n in re.findall(r"We670Hit×(\d+)", log))
    must(we670_fire == 6, f"WE670 实发 6 发（2 轮 × 3 管），实际 {we670_fire}")
    must(we670_hit == 0, f"WE670 命中 0 发，实际 {we670_hit}")
    must(
        len(re.findall(r"^\[SLG-WE670 t=.* HIT\]", log, re.M)) == 0,
        "日志无 WE670 HIT 行",
    )
    # 截图：只断 2 张 + 文件名（01 稳定；07 随实时 dt 抖动，哈希两次实测不同，不断哈希）。
    must(
        set(h) == {"advslg_slot0_01_slg_waiting.png", "advslg_slot0_07_back_to_adv.png"},
        f"adv-slg --no-m 截图 2 张（实际 {sorted(h)}）",
    )

    print(f"\n通过断言 {len(PASSES)}，失败 {len(FAILS)}")
    if FAILS:
        for f in FAILS:
            print(f"  ✗ {f}")
        return 1
    print("✅ SLG M2 beam 自测/回归全部通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
