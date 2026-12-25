#!/usr/bin/env python3
"""SLG M2 第三轮光束切片真机自测/回归（docs/193、docs/194、docs/260）。

用 release exe 真窗 + 真 3D/HUD 跑四条路线，解析日志并比对截图哈希：
  1) beamtest（--expect any，max-frames 320）：UN1002 槽0发射→1.0s 第二笔燃料→3.0s 飞行命中→
     debug 压 MU103 到 1 HP 让占位战局自然收尾 code=7（GameOver）。
  2) 默认 0111（--expect advance）：MU101 走真实接近 + 真实 0x1002（槽0/槽1）+ 槽0 WE200 机关炮 +
     槽3 WE202 中型导弹（docs/265），MU201 槽0 WE670 还击；MU201 仍被 0x1002 槽1 击毁 →
     Advance / frames=1806。WE200 21 发 13 中（315/发）把 MU201 的 HP 账改成
     30000→(4×315)28740→(槽0 13999)14741→(9×315)11906→(槽1 11906)0；WE202 发射 1 枚 0 命中。
  3) 0121（--expect result）：结算路线 PASS。
  4) adv-slg --no-m（docs/260 + docs/261）：真实 AdvScene 读档（ga01.sav）→ 默认可玩 SLG（不按 M、无 preview）
     → 存档 trailer records[1].dword3=0xFFFFFFFE 按 i32 符号扩展成 w041=-2 → IDS3001 四档全假
     → w013=0 → w045=0 → records[1].dword7=0（a5=0）→ MU101 攻 0.35 / 防 0.10（与 fresh 同）：
     0x1002 槽0 13999（HP 28740→14741）→ 槽1 12221 击毁（t≈29.27s）→ WE670 还击 3 轮 × 3 管 = 9 发、
     命中 2 发（drain 行 We670Hit 求和 = 2；两发命中间隔随 dt 可能同帧×2 或分两帧×1+×1，各 345，
     MU101 HP 5000→4655→4310）；docs/265 起 MU101 的 WE200 还真实实发 21 发 12 中（315/发，全 hpApplied），
     槽3 WE202 发射 1 枚 0 命中。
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
    print("\n[1/5] beamtest（UN1002 槽0 飞行门控延迟命中 + debug 收尾）")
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
    print("\n[2/5] 默认 0111（--expect advance；docs/254 起 MU101 走真实 0x1002）")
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
    # docs/265：MU201 的 HP 账现在有 0x1002 + WE200 两个真实来源（不再只有两次掉血）：
    #   30000 →(WE200 4 中×315)→ 28740 →(槽0 13999)→ 14741 →(WE200 9 中×315)→ 11906
    #   →(槽1 raw 16001，剩余 11906 → 实际伤害 11906)→ 0（槽1 击毁）。
    must(
        "MU101 光束槽0命中 MU201" in log and "HP 28740→14741，伤害 13999" in log,
        "槽0 命中：MU201 28740→14741，真实伤害 13999（此前 WE200 已真扣 4×315）",
    )
    must(
        "MU101 光束槽1命中 MU201" in log and "HP 11906→0，伤害 11906" in log,
        "槽1 命中：MU201 11906→0，伤害 11906（击毁；此前 WE200 又真扣 9×315）",
    )
    must("MU101 光束槽1击毁 MU201" in log, "MU201 仍由真实 0x1002 槽1 击毁（结局不变）")
    # docs/265：MU101 槽0 WE200 机关炮（真实骨架/真实火控/4751E0 真值 315/发）。
    must(
        "[SLG-WE200] setup（默认可玩流程真实对）：MU101 槽0 真实 WE200" in log,
        "默认局 WE200 槽0 机关炮已建态（真实骨架 ou03A_frame.x / 真实包围球 / 同一套系数）",
    )
    must(
        "[SLG-WE200 t=26.19s f=1579 state=1 TRANSITION] FIRE shot=0 " in log,
        "WE200 首发 @t=26.19s f=1579（进真实射程 [300,3500] 后 state1 首轮；两管错峰 0.1s）",
    )
    we200_fire = len(re.findall(r"^\[SLG-WE200 t=.*?\] FIRE shot=", log, re.M))
    we200_hit_lines = re.findall(r"^\[SLG-WE200 t=.*? HIT\] shot=.*$", log, re.M)
    must(we200_fire == 21, f"WE200 实发 21 发（26.19–29.19s；口径=真实 FIRE 行），实际 {we200_fire}")
    must(len(we200_hit_lines) == 13, f"WE200 命中 13 发（线段-球，口径=真实 HIT 行），实际 {len(we200_hit_lines)}")
    must(
        all("hpApplied=true" in l and "dmg=315（trunc/max10）" in l for l in we200_hit_lines),
        "WE200 13 发 HIT 全部 hpApplied=true、dmg=315（4751E0 f32 真值；无调数值）",
    )
    must(
        30000 - 13 * 315 - 13999 - 11906 == 0,
        "MU201 HP 账平：30000 − WE200 13×315(=4095) − 槽0 13999 − 槽1 11906 == 0",
    )
    must(
        "HP 28740→14741" in log and "HP 14741→14426" in log and "HP 12221→11906" in log,
        "WE200 命中在槽0 前（…→28740）与槽0 后（14741→…→11906）都真实写回 M1Unit.hp（同一份 HP）",
    )
    # docs/265：MU101 槽3 WE202 中型导弹（独立火控；真实 muzzle04_1 出生；与 WE200 各自计时/冷却/燃料）。
    must(
        "[SLG-WE202] setup（默认可玩流程真实对）：MU101 槽3 真实 WE202" in log,
        "默认局 WE202 槽3 中型导弹已建态（真实骨架 ou03_Turret_04/muzzle04_1 / 独立火控）",
    )
    must(
        "[SLG-WE202 t=25.41s f=1532 state=1 TRANSITION] LAUNCH shot=0 slot=3 barrel=0" in log,
        "WE202 真实发射 @t=25.41s f=1532 shot=0（槽3 单管 muzzle04_1 出生）",
    )
    we202_launch = len(re.findall(r"^\[SLG-WE202 t=.*?\] LAUNCH shot=", log, re.M))
    we202_hit = len(re.findall(r"^\[SLG-WE202 t=.*? HIT\] shot=", log, re.M))
    must(we202_launch == 1, f"WE202 实发 1 枚（20s 冷却内只发 1 枚），实际 {we202_launch}")
    must(we202_hit == 0, f"WE202 0 命中（在飞时 MU201 已被 0x1002 击毁；不伪造命中），实际 {we202_hit}")
    # docs/265：SFX 事件入队（独立 WE200/WE202 voice 池；不影响 beam 队列）。
    must(
        sum(int(n) for n in re.findall(r"We200Fire×(\d+)", log)) == 21,
        "WE200 FIRE 音效事件 21 条（drain 行求和）",
    )
    must(
        sum(int(n) for n in re.findall(r"We200Hit×(\d+)", log)) == 13,
        "WE200 HIT 音效事件 13 条（drain 行求和）",
    )
    must(
        sum(int(n) for n in re.findall(r"We202Fire×(\d+)", log)) == 1
        and sum(int(n) for n in re.findall(r"We202Fly×(\d+)", log)) == 1
        and sum(int(n) for n in re.findall(r"We202Hit×(\d+)", log)) == 0,
        "WE202 音效事件：Fire×1 / Fly×1 / Hit×0",
    )
    # docs/258/265：MU201 槽0 WE670 还击未受新武器影响（MU201 活到 29.32s）：9 发 2 中 × 345。
    we670_fire = len(re.findall(r"^\[SLG-WE670 t=.* FIRE\]", log, re.M))
    we670_hit = len(re.findall(r"^\[SLG-WE670 t=.* HIT\]", log, re.M))
    must(we670_fire == 9, f"WE670 实发 9 发（3 轮 × 3 管），实际 {we670_fire}")
    must(we670_hit == 2, f"WE670 命中 2 发，实际 {we670_hit}")
    must(
        "MU101 HP 5000→4655" in log and "MU101 HP 4655→4310" in log,
        "MU101 HP 5000→4655→4310（WE670 2 发 × 345；新武器不打 MU101）",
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
    # docs/265：WE200/WE202 真实开火改变 HUD 的武器/燃料读数 → verdict/finished 两图按新真值重钉
    # （01/02/03 不变；两次实测逐字节一致）。
    expect_hash(h, "slg_0111_04_verdict.png", "54D93D195E9C9AAD")
    expect_hash(h, "slg_0111_05_finished.png", "2241F28C4B424F14")

    # ---------- 3) 0121 result ----------
    print("\n[3/5] 0121 result 回归")
    rc, log, h = run_case(
        "result0121",
        ["--debug", "slg", "--payload", "0x0121", "--auto", "confirm", "--expect", "result"],
    )
    must(rc == 0, f"0121 退出码={rc}（期望 0）")
    must("PASS outcome=Some(Result)" in log, "0121 PASS outcome=Result")
    expect_hash(h, "slg_0121_result_01_resting.png", "378EA9AF25553C8D")

    # ---------- 4) adv-slg --no-m（真实 ADV→默认 SLG 可玩流程，docs/260） ----------
    print("\n[4/5] adv-slg --no-m（真实 AdvScene→默认 SLG；成长存档；不按 M）")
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
    # docs/261：原版 VM 变量是 32 位有符号 int（sub_41DEF0 读 w041 → 0x41E344 mov eax,[esp+0x24]；
    # sub_41EB20 → 0x41EBF7 setge al / 0x41EBC2 setle al）。records[1].dword3=0xFFFFFFFE 读成 -2；
    # IDS3001（w005=3,w006=0,w007=-3,w008=-4）四档全假 → w013=0 → w045=0 → records[1].dword7=0
    # → a5=0 → 攻 0.5*(0.70+0)=0.35、防 0.5*(0.20+0)=0.10。这是修正后的真值，不许为好看改数值。
    must(
        "[SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.350 防 0.20→0.100"
        in log,
        "成长合并：存档 trailer records[1] → MU101 攻 0.70→0.350 / 防 0.20→0.100（a5=0）",
    )
    # docs/265：MU101 的 WE200（槽0）/WE202（槽3）在 adv→默认 SLG 路线同样建态并真开火：
    #   WE200 21 发 12/13 中 × 315 → 槽0 前 HP 28740 → 槽0 14741 → 槽1 前 12221/11906 → 槽1 击毁；
    #   WE202 发射 1 枚 0 命中（在飞时 MU201 已被 0x1002 击毁）。
    # 该路线实时 dt 有抖动（docs/260 起帧数就不钉）：同一份 release 上实测 WE200 命中 12 或 13 发
    # （槽1 前 HP 12221 / 11906）。所以槽1 不钉某个常数，而是**逐算式钉死**：
    # 槽1 实际伤害 == 槽1 前 HP（raw 16001 被剩余 HP 截断）且
    # 30000 − 槽0 13999 − WE200命中数×315 − 槽1前HP == 0。命中数本身仍要求 ≥12。
    must(
        "MU101 光束槽0命中 MU201" in log
        and "HP 28740→14741，伤害 13999" in log
        and "攻击0.35" in log,
        "0x1002 槽0：攻击 0.35 → 伤害 13999（MU201 28740→14741；此前 WE200 4 中真扣 4×315）",
    )
    adv_slot1 = re.search(
        r"光束槽1命中 MU201「巴莫尔级巡洋舰」：HP (\d+)→0，伤害 (\d+)", log
    )
    must(
        "MU101 光束槽1命中 MU201" in log
        and adv_slot1 is not None
        and int(adv_slot1.group(1)) == int(adv_slot1.group(2))
        and "攻击0.35" in log
        and "MU101 光束槽1击毁 MU201" in log,
        "0x1002 槽1：攻击 0.35 → 击毁 MU201（HP 槽1前HP→0，实际伤害 == 槽1前HP）",
    )
    must(
        "[SLG-WE200] setup（默认可玩流程真实对）" in log
        and "[SLG-WE202] setup（默认可玩流程真实对）" in log,
        "adv→默认 SLG 路线：WE200/WE202 均按同一套真实资产/火控建态",
    )
    adv_we200_fire = len(re.findall(r"^\[SLG-WE200 t=.*?\] FIRE shot=", log, re.M))
    adv_we200_hit = re.findall(r"^\[SLG-WE200 t=.*? HIT\] shot=.*$", log, re.M)
    must(adv_we200_fire == 21, f"adv→默认 SLG：WE200 实发 21 发，实际 {adv_we200_fire}")
    must(
        adv_we200_hit and len(adv_we200_hit) >= 12,
        f"adv→默认 SLG：WE200 命中 ≥12 发（实时 dt 抖动实测 12/13），实际 {len(adv_we200_hit)}",
    )
    must(
        all("hpApplied=true" in l and "dmg=315（trunc/max10）" in l for l in adv_we200_hit),
        f"adv→默认 SLG：WE200 {len(adv_we200_hit)} 发 HIT 全部 hpApplied=true、dmg=315",
    )
    if adv_slot1 is not None:
        adv_slot1_hp = int(adv_slot1.group(1))
        must(
            adv_slot1_hp > 0
            and 30000 - 13999 - len(adv_we200_hit) * 315 - adv_slot1_hp == 0
            and "raw=34999.99940" in log,
            f"adv→默认 SLG：MU201 HP 账平 30000 − 13999 − {len(adv_we200_hit)}×315 − {adv_slot1_hp} == 0（槽1 raw 16001 被剩余 HP 截断）",
        )
    else:
        must(False, "adv→默认 SLG：缺槽1 命中行（HP x→0，伤害 x）")
    must(
        len(re.findall(r"^\[SLG-WE202 t=.*?\] LAUNCH shot=", log, re.M)) == 1
        and len(re.findall(r"^\[SLG-WE202 t=.*? HIT\] shot=", log, re.M)) == 0,
        "adv→默认 SLG：WE202 实发 1 枚 0 命中",
    )
    must(
        "跳转台账含 IDS0104=true" in log and "0140.scn" in log,
        "Advance 后按 Exit(2) 快照跳 0140.scn（IDS0104）",
    )
    # 还击（docs/261 新真值）：a5=0 → MU101 防御 0.10 → WE670 raw=345（与 fresh 同）。
    # MU201 活到 ~29.28s（槽1 才击毁）→ WE670 开火 3 轮 × 3 管 = 9 发，shot 3 / shot 5 命中 2 发
    # （各 345，MU101 HP 5000→4655→4310）。
    must("[SLG-WE670] setup（默认可玩流程真实对）" in log, "默认局 WE670 还击已建态（setup）")
    must(
        re.search(r"We670Hit×[1-9]\d*", log) is not None,
        "WE670 还击命中：drain 行含非零 We670Hit×N",
    )
    we670_fire = sum(int(n) for n in re.findall(r"We670Fire×(\d+)", log))
    we670_hit = sum(int(n) for n in re.findall(r"We670Hit×(\d+)", log))
    must(we670_fire == 9, f"WE670 实发 9 发（3 轮 × 3 管），实际 {we670_fire}")
    must(we670_hit == 2, f"WE670 命中 2 发，实际 {we670_hit}")
    must(
        len(re.findall(r"^\[SLG-WE670 t=.* HIT\]", log, re.M)) == 2,
        "日志恰 2 条 WE670 HIT 行",
    )
    must(
        "MU101 HP 5000→4655" in log and "MU101 HP 4655→4310" in log,
        "MU101 HP 5000→4655→4310（WE670 2 发 × 345）",
    )
    # 截图：只断 2 张 + 文件名（01 稳定；07 随实时 dt 抖动，哈希两次实测不同，不断哈希）。
    must(
        set(h) == {"advslg_slot0_01_slg_waiting.png", "advslg_slot0_07_back_to_adv.png"},
        f"adv-slg --no-m 截图 2 张（实际 {sorted(h)}）",
    )


    # ---------- 5) adv-slg --realjudge（真实 ADV→SLG，m2realjudge：真实战斗+真实判定+真回写+跳章；docs/251/261） ----------
    print("\n[5/5] adv-slg --realjudge（真实 AdvScene→m2realjudge 真实战斗+真实判定→真回写→0140.scn）")
    rc, log, h = run_case("advslg_realjudge", ["--debug", "adv-slg", "--realjudge"])
    must(rc == 0, f"adv-slg --realjudge 退出码={rc}（期望 0）")
    must("断言 5/5 通过" in log, "adv-slg --realjudge 内置断言 5/5 通过")
    must("最终阶段 Done" in log, "adv-slg --realjudge 最终阶段 Done")
    must(
        "[adv-slg] PASS：真实 AdvScene→SLG→**m2realjudge 真实战斗+真实判定**" in log,
        "adv-slg --realjudge PASS（真实战斗+真实判定全链路）",
    )
    must(
        "m2realjudge 判定：code=1 win=Some(true)" in log,
        "真实判定 code=1 win=true（在屏观测）",
    )
    # docs/261：原版 VM 变量 32 位有符号 → 0.75 是 bug，修复后成长真值 0.350/0.100。
    must(
        "[SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.350 防 0.20→0.100"
        in log,
        "成长合并：0.350 / 0.100（docs/261 修复后真值）",
    )
    must(
        "[SLG-WE200] setup" in log and "[SLG-WE670] setup" in log,
        "m2realjudge 装载真实 WE200 火控 与 WE670 还击",
    )
    must("胜利回写（M1 最小集合，docs/175 §8）" in log, "胜利回写真集合（M1 最小集合）")
    must(
        "✓ victory_writeback：blob[19] +750" in log and "blob[21] +6" in log,
        "真回写：blob[19] +750、blob[21] +6",
    )
    must(
        "跳转台账含 IDS0104=true" in log and "0140.scn" in log,
        "真判定后按 Exit(2) 快照跳 0140.scn（IDS0104）",
    )
    must(
        set(h)
        == {
            "advslg_slot0_01_slg_waiting.png",
            "advslg_slot0_02_realjudge_loaded.png",
            "advslg_slot0_03_realjudge_combat.png",
            "advslg_slot0_04_realjudge_verdict.png",
            "advslg_slot0_07_back_to_adv.png",
        },
        f"adv-slg --realjudge 截图 5 张（实际 {sorted(h)}）",
    )
    # 不断言 frames / 帧号 / 秒数 / 截图哈希（真实 dt 抖动）。

    print(f"\n通过断言 {len(PASSES)}，失败 {len(FAILS)}")
    if FAILS:
        for f in FAILS:
            print(f"  ✗ {f}")
        return 1
    print("✅ SLG M2 beam 自测/回归全部通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())
