"""核实 wa7 报告的 P0 问题 2：Iks2DGrp 81 个尺寸声称与 master.json 不符。

★ wa7 的发现（我抽样确认）：
  DONE-L2-Iks2DGrp-补档.md 里每节的 `- **大小**: 599 B（伪 C 块 257 B）`
  —— 括号里的 257 是对的（= master.json），外面那个 599 是错的。

  我实测无法从任何可度量值复现 599：
    伪 C 块字符数 1069、非空白 734、行数 47、去注释 1008 —— 都不是。

  → 这是该 worker 的估算错误，不是某个可复现度量的结果。

★ 本脚本：
  1. 抽出每节声称的「大小」数字（取括号外的那个）
  2. 与 master.json 对比
  3. 报告全部不符项
  4. 提供 `--fix` 选项把错误数字改写成 master.json 真值
"""
import argparse
import json
import re
import sys
from pathlib import Path

R = Path(r"D:\ga_remake")
OUT = R / "docs" / "re_map" / "02-batches" / "out"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

HEAD = re.compile(r"(?m)^#{3,4}\s+.*?(?<![0-9A-Za-z])(?:0[xX])?"
                  r"([0-9A-Fa-f]{6,8})(?![0-9A-Za-z])")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--fix", action="store_true", help="把错误的大小改写为 master.json 真值")
    args = ap.parse_args()

    m = json.loads(MASTER.read_text(encoding="utf-8"))
    real = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            real[int(f["ea"], 16)] = (f["size"], f.get("end"), mod)

    total_bad = 0
    for name in ["Iks2DGrp", "Iks3DGrp", "EXE", "IksApp", "IksBase", "IksSnd"]:
        for f in sorted(OUT.glob(f"DONE-L[23]-{name}*.md")):
            txt = f.read_text(encoding="utf-8")
            secs = re.split(r"(?m)(?=^#{3,4}\s+.*?(?<![0-9A-Za-z])"
                            r"(?:0[xX])?[0-9A-Fa-f]{6,8}(?![0-9A-Za-z]))", txt)
            bad = []
            for s in secs[1:]:
                mo = HEAD.search(s[:120])
                if not mo:
                    continue
                ea = int(mo.group(1), 16)
                if ea not in real:
                    continue
                truth = real[ea][0]
                # 只找 `- **大小**: NNN B` 形式（取括号前的那个）
                sz = re.search(r"\*\*大小\*\*\s*[:：]\s*\**\s*(\d+)\s*B", s)
                if not sz:
                    continue
                claim = int(sz.group(1))
                if claim != truth:
                    bad.append((ea, claim, truth, s[:sz.end()]))
            if bad:
                print("%-38s 不符 %d 个" % (f.name, len(bad)))
                for ea, cl, tr, _ in bad[:6]:
                    print("    0x%08X  声称 %5d B  真实 %5d B  (x%.2f)" % (
                        ea, cl, tr, cl / tr if tr else 0))
                if len(bad) > 6:
                    print("    ... 其余 %d 个" % (len(bad) - 6))
                total_bad += len(bad)

                if args.fix:
                    new = txt
                    for ea, cl, tr, snippet in bad:
                        # 精确替换 `**大小**: {cl} B` → `**大小**: {tr} B`
                        pat = re.compile(
                            r"(\*\*大小\*\*\s*[:：]\s*\**\s*)" + str(cl) + r"(\s*B)")
                        # 只替换该 EA 所在节内的第一次
                        secs2 = re.split(
                            r"(?m)(?=^#{3,4}\s+.*?(?<![0-9A-Za-z])"
                            r"(?:0[xX])?[0-9A-Fa-f]{6,8}(?![0-9A-Za-z]))", new)
                        for i, s2 in enumerate(secs2[1:], 1):
                            m2 = HEAD.search(s2[:120])
                            if m2 and int(m2.group(1), 16) == ea:
                                fixed = pat.sub(r"\g<1>%d\g<2>" % tr, s2, count=1)
                                secs2[i] = fixed
                                break
                        new = "".join(secs2)
                    f.write_text(new, encoding="utf-8")
                    print("    ★ 已修正")

    print()
    print("合计不符: %d" % total_bad)
    if not args.fix:
        print("（加 --fix 可批量修正为 master.json 真值）")


if __name__ == "__main__":
    main()
