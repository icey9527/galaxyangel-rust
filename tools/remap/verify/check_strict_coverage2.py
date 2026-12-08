"""严格口径覆盖率 v2 —— 修正 `\b` 与下划线的问题。

★★★ v1 的致命 bug（我自己踩的，第 4 次同类错误）：

  我用了 `\\b(?:0x)?([0-9A-Fa-f]{6,8})\\b` 来匹配 EA。
  但 worker 大量使用 `sub_10004B60` 这种**符号名**写法！

  在正则里 `_` 是 word 字符，所以 `sub_10004B60` 中
  `_` 和 `1` 之间**不存在词边界** → `\b` 不成立 → **匹配失败**。

  这导致 v1 误报 228 个「完全没出现」的业务函数，
  实际它们可能以 `sub_XXXXXXXX` 形式被大量分析过。

  这是台账 B87 里已经记录过的同一个坑：
    「`\\b([0-9A-Fa-f]{8})\\b` 正则对 `sub_XXXXXXXX` 失效
      （下划线是 word 字符）—— wa1 和主程各自独立踩过，
      报出 95.2% 的假『缺失』」

  → **我又踩了一遍。** 这次记牢：匹配 EA 必须用 `(?<![0-9A-Za-z])` 而不是 `\\b`。

★ v2 口径：
  L1 标题级  ：`^#{2,5} ... EA`  —— 为该函数单独立小节
  L2 结构级  ：出现在表格行、行内代码、或 `sub_XXXXXXXX` 符号名
  L3 提及级  ：只在纯正文出现
  L0 缺失    ：一次都没出现
"""
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, r"D:\ga_remake\tools\remap")
import pick_batch as P

R = Path(r"D:\ga_remake")
OUT = P.OUT
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

# ★ 关键修正：用负向后顾代替 \b，这样 sub_XXXXXXXX 也能匹配
#   允许前面是除 [0-9A-Za-z] 外的任意字符（含 `_`、`x`、`0`）
EA_LOOSE = re.compile(r"(?<![0-9A-Za-z])(?:0[xX])?([0-9A-Fa-f]{6,8})(?![0-9A-Za-z])")
# 符号名形式：sub_10004B60 / loc_10004B60 / unknown_libname_1 等
SYM_EA = re.compile(r"(?:sub|loc|nullsub|unknown|j_sub|off|dword|byte|word|unk)"
                    r"[_A-Za-z]*?_([0-9A-Fa-f]{6,8})(?![0-9A-Za-z])")
HEAD_EA = re.compile(r"(?m)^#{2,5}\s+[^\n]*?(?<![0-9A-Za-z])(?:0[xX])?"
                     r"([0-9A-Fa-f]{6,8})(?![0-9A-Za-z])")


def collect(v):
    return int(v, 16)


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    biz = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            if f["kind"] == "business":
                biz[int(f["ea"], 16)] = (mod, f)

    headings = defaultdict(set)
    structured = defaultdict(set)
    mentions = defaultdict(set)

    files = sorted(OUT.glob("*.md"))  # ★ 必须与 documented_ea() 一致：全部 md
    for f in files:
        txt = f.read_text(encoding="utf-8", errors="replace")
        hn, st, mn = set(), set(), set()

        for mo in HEAD_EA.finditer(txt):
            v = collect(mo.group(1))
            if v >= 0x100000:
                hn.add(v)
        for mo in SYM_EA.finditer(txt):        # ★ 符号名形式
            v = collect(mo.group(1))
            if v >= 0x100000:
                st.add(v)
        for mo in EA_LOOSE.finditer(txt):      # ★ 修正后的宽松匹配
            v = collect(mo.group(1))
            if v >= 0x100000:
                st.add(v)

        for v in hn:
            headings[v].add(f.name)
        for v in st - hn:
            structured[v].add(f.name)
        for v in (st | hn):
            mentions[v].add(f.name)

    n = len(biz)
    L1 = [ea for ea in biz if ea in headings]
    L2 = [ea for ea in biz if ea not in headings and ea in structured]
    L0 = [ea for ea in biz if ea not in headings and ea not in structured]

    print("=" * 74)
    print("业务函数总数: %d   （匹配口径：负向后顾，含 sub_XXXXXXXX 符号名）" % n)
    print("=" * 74)
    print("L1 有独立标题小节 : %5d  (%.1f%%)" % (len(L1), 100 * len(L1) / n))
    print("L2 有结构级记录   : %5d  (%.1f%%)  （表格/行内代码/符号名/正文地址）" % (
        len(L2), 100 * len(L2) / n))
    print("L0 完全没出现     : %5d  (%.1f%%)" % (len(L0), 100 * len(L0) / n))
    print()

    print("%-12s %8s %8s %8s %8s" % ("模块", "business", "L1标题", "L2记录", "L0缺失"))
    for mod in sorted(m["modules"]):
        mo_biz = [ea for ea, (mm, f) in biz.items() if mm == mod]
        c1 = sum(1 for ea in mo_biz if ea in headings)
        c2 = sum(1 for ea in mo_biz if ea not in headings and ea in structured)
        c0 = len(mo_biz) - c1 - c2
        print("%-12s %8d %8d %8d %8d" % (mod, len(mo_biz), c1, c2, c0))
    print()

    if L0:
        print("=== L0：完全没在任何文档出现（%d 个）===" % len(L0))
        bysize = sorted(L0, key=lambda ea: -biz[ea][1]["size"])
        for ea in bysize[:40]:
            mod, f = biz[ea]
            print("  %-10s 0x%08X %7d B  %s" % (
                mod, ea, f["size"], (f.get("old_name") or "")[:44]))
        if len(bysize) > 40:
            print("  ... 其余 %d 个" % (len(bysize) - 40))
        # 保存完整清单
        dump = R / "docs" / "re_map" / "02-batches" / "L0_missing.txt"
        dump.write_text("\n".join(
            "%s 0x%08X %d %s" % (biz[ea][0], ea, biz[ea][1]["size"],
                                 biz[ea][1].get("old_name") or "")
            for ea in bysize), encoding="utf-8")
        print("\n  完整清单已写: %s" % dump)
    else:
        print("★ L0 = 0：所有业务函数都在文档里出现过。")


if __name__ == "__main__":
    main()
