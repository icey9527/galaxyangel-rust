"""核实并量化「跨模块地址碰撞」（wa7 发现）。

★ 问题：
  IksApp    imagebase 0x620E0000
  Iks2DGrp  imagebase 0x62080000

  IksApp 完全落在 Iks2DGrp 的地址区间内！

  实测同地址不同函数：
    IksApp   0x620E1F00  size=51   ?GetDeviceClearParam@CD3DFrame@@QBEXPAK0
    Iks2DGrp 0x620E1F00  size=224  sub_620E1F00
    IksApp   0x620E2110  size=284  ??1CD3DFrame@@UAE@XZ
    Iks2DGrp 0x620E2110  size=5    sub_620E2110

★ 后果：
  `documented_ea()` 用无模块限定的 `0x[0-9A-F]{8}` 正则扫全部文档，
  建档了 Iks2DGrp 的 0x620E1F00 就会让 IksApp 的 0x620E1F00 被判"已做"
  → 永不派发。

★ 本脚本：
  1. 算出所有模块两两之间的 EA 碰撞集
  2. 报告哪些碰撞 EA 目前只在一边有文档
"""
import json
import re
from pathlib import Path
from collections import Counter

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
OUT = R / "docs" / "re_map" / "02-batches" / "out"


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    # 每个模块的 EA 集合
    by_mod = {}
    for mod, mm in m["modules"].items():
        s = set()
        for f in mm["functions"]:
            try:
                s.add(int(f["ea"], 16))
            except (ValueError, TypeError):
                pass
        by_mod[mod] = s

    mods = sorted(by_mod)
    print("=== 各模块 EA 范围 ===")
    for mod in mods:
        e = by_mod[mod]
        print("  %-10s %5d EA   0x%08X .. 0x%08X" % (
            mod, len(e), min(e), max(e)))

    print("\n=== 两两碰撞 ===")
    collisions = {}
    for i in range(len(mods)):
        for j in range(i + 1, len(mods)):
            a, b = mods[i], mods[j]
            inter = by_mod[a] & by_mod[b]
            if inter:
                collisions[(a, b)] = inter
                print("  %-10s ∩ %-10s = %4d 个 EA 重叠" % (a, b, len(inter)))
                print("     范围 0x%08X..0x%08X" % (min(inter), max(inter)))

    if not collisions:
        print("  无碰撞")

    # 检查这些碰撞 EA 目前被算作谁已建档
    print("\n=== 碰撞 EA 的文档覆盖情况 ===")
    # 按文件名解析模块
    doc_by_mod = {}
    for f in OUT.glob("DONE-*.md"):
        mm2 = re.match(r"DONE-ck-[0-9a-f]+-([A-Za-z0-9_]+)-", f.name)
        modtag = mm2.group(1) if mm2 else ""
        txt = f.read_text(encoding="utf-8", errors="replace")
        eas = {int(x, 16) for x in re.findall(r"\b0x([0-9A-Fa-f]{8})\b", txt)}
        doc_by_mod.setdefault(modtag, set()).update(eas)

    print("  文档里出现的模块标签:", sorted(k for k in doc_by_mod if k)[:12])

    for (a, b), inter in collisions.items():
        # 用标签近似：IksApp / Iks2DGrp
        cov_a = doc_by_mod.get(a, set())
        cov_b = doc_by_mod.get(b, set())
        # 全局覆盖（不分模块）
        all_cov = set().union(*doc_by_mod.values()) if doc_by_mod else set()
        only_global = inter - all_cov
        print("\n  %s / %s:" % (a, b))
        print("    碰撞 %d 个；全局已有文档 %d 个；全局无文档 %d 个"
              % (len(inter), len(inter & all_cov), len(only_global)))
        # 分模块覆盖
        both = (inter & cov_a) & (inter & cov_b)
        print("    两个模块都有专属文档: %d" % len(both))
        print("    只有 %s 有文档: %d" % (a, len((inter & cov_a) - cov_b)))
        print("    只有 %s 有文档: %d" % (b, len((inter & cov_b) - cov_a)))
        amb = inter - cov_a - cov_b
        if amb:
            print("    ★ 归属不明（只在别处提过）: %d" % len(amb))
            for e in sorted(amb)[:8]:
                print("        0x%08X" % e)


if __name__ == "__main__":
    main()
