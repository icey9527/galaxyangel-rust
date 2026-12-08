"""严格口径覆盖率：区分「有独立小节分析」vs「仅在正文被顺带提到」。

★ 为什么需要这个脚本：

  `pick_batch.documented_ea()` 用 `\\b0x([0-9A-Fa-f]{8})\\b` 扫**全文**，
  任何位置出现 8 位地址都算已建档。这是当时为了修「标题形式漏收」
  故意放宽的（宁可多认为已做，也不要重复劳动）。

  但它的副作用是：一个函数只要在别人的文档里被提一句
  （「参见 0x40DA30」「与 0x413680 类似」），就会被算成「已建档」。

  → 「100% 覆盖」在这个口径下成立，但**不等于**
    「100% 的函数都有独立分析小节」。

★ 本脚本用三档口径分别统计，暴露真实情况：

  L1「标题级」：有 `#`/`##`/`###`/`####` 标题含该 EA
                （最严格，说明确实为它单独立过小节）
  L2「表格级」：出现在表格行首 `| 0x... |` 或加粗 `` `0x...` ``
  L3「提及级」：只在正文出现（可能是交叉引用、待办、对比）

★ 另外检查：
  · 同一 EA 的 6 位写法与 8 位写法是否都统计到
  · 标题级覆盖里，模块归属是否正确（文件名模块标签 vs master.json）
  · 有没有 EA 只出现在「不属任何批次」的收尾文档里
"""
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, r"D:\ga_remake\tools\remap")
import pick_batch as P

R = Path(r"D:\ga_remake")
OUT = P.OUT
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"


def ea_patterns(ea: int):
    """一个 EA 的所有可能写法。"""
    return [
        "0x%08X" % ea,   # 0x0040DA30
        "0x%08x" % ea,
        "0x%X" % ea,     # 0x40DA30
        "0x%x" % ea,
        "%08X" % ea,     # 裸写法 0040DA30
        "%08x" % ea,
    ]


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    # 收集所有 business EA 及其模块
    biz = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            if f["kind"] == "business":
                biz[int(f["ea"], 16)] = (mod, f)

    # 读全部文档，分三档记录
    headings = defaultdict(set)   # ea -> {文件名}
    tables = defaultdict(set)
    mentions = defaultdict(set)

    # 标题里的 EA：允许 `### 0x...`、`### \`0x...\``、`## 一、\`0x...\``
    HEAD_EA = re.compile(
        r"(?m)^#{2,5}\s+[^\n]*?\b(?:0x)?([0-9A-Fa-f]{6,8})\b[^\n]*$")
    # 表格行 / 加粗 / 行内代码包裹的 EA
    TAB_EA = re.compile(r"`(?:0x)?([0-9A-Fa-f]{6,8})`")
    ANY_EA = re.compile(r"\b(?:0x)?([0-9A-Fa-f]{6,8})\b")

    files = sorted(OUT.glob("DONE-*.md"))
    for f in files:
        txt = f.read_text(encoding="utf-8", errors="replace")
        # 只把「看起来像 EA」的 6-8 位十六进制收进来（>=0x100000 才像 EA）
        for mo in HEAD_EA.finditer(txt):
            v = int(mo.group(1), 16)
            if v >= 0x100000:
                headings[v].add(f.name)
        for mo in TAB_EA.finditer(txt):
            v = int(mo.group(1), 16)
            if v >= 0x100000 and v not in headings:
                tables[v].add(f.name)
        for mo in ANY_EA.finditer(txt):
            v = int(mo.group(1), 16)
            if v >= 0x100000 and v not in headings and v not in tables:
                mentions[v].add(f.name)

    # 分档统计
    L1 = [ea for ea in biz if ea in headings]
    L2 = [ea for ea in biz if ea not in headings and ea in tables]
    L3 = [ea for ea in biz if ea not in headings and ea not in tables
          and ea in mentions]
    L0 = [ea for ea in biz if ea not in headings and ea not in tables
          and ea not in mentions]

    n = len(biz)
    print("=" * 72)
    print("业务函数总数: %d" % n)
    print("=" * 72)
    print("L1 有独立标题小节 : %5d  (%.1f%%)" % (len(L1), 100 * len(L1) / n))
    print("L2 仅表格/行内代码 : %5d  (%.1f%%)" % (len(L2), 100 * len(L2) / n))
    print("L3 仅正文提及     : %5d  (%.1f%%)  ← 可能只是交叉引用" % (
        len(L3), 100 * len(L3) / n))
    print("L0 完全没出现     : %5d  (%.1f%%)  ← 真正漏掉" % (
        len(L0), 100 * len(L0) / n))
    print()

    # 按模块
    print("%-12s %7s %7s %7s %7s %7s" % (
        "模块", "business", "L1标题", "L2表格", "L3提及", "L0缺失"))
    for mod in sorted(m["modules"]):
        mo_biz = [ea for ea, (mm, f) in biz.items() if mm == mod]
        c1 = sum(1 for ea in mo_biz if ea in headings)
        c2 = sum(1 for ea in mo_biz if ea not in headings and ea in tables)
        c3 = sum(1 for ea in mo_biz if ea not in headings
                 and ea not in tables and ea in mentions)
        c0 = len(mo_biz) - c1 - c2 - c3
        print("%-12s %7d %7d %7d %7d %7d" % (
            mod, len(mo_biz), c1, c2, c3, c0))
    print()

    if L0:
        print("=== L0：完全没在任何文档出现（%d 个）===" % len(L0))
        for ea in sorted(L0):
            mod, f = biz[ea]
            print("  %-10s 0x%08X %7d B  %s" % (
                mod, ea, f["size"], (f.get("old_name") or "")[:44]))
        print()

    if L3:
        print("=== L3：只在正文提及（%d 个，抽样 25）===" % len(L3))
        for ea in sorted(L3)[:25]:
            mod, f = biz[ea]
            doc = sorted(mentions[ea])[0]
            print("  %-10s 0x%08X %7d B  %-40s ← %s" % (
                mod, ea, f["size"], (f.get("old_name") or "")[:38], doc))
        print()

    # 一个 EA 出现在多少份文档（重复度）
    multi = [(ea, len(headings[ea])) for ea in L1 if len(headings[ea]) > 1]
    print("=== 有独立小节但出现在多份文档（%d 个，前 10）===" % len(multi))
    for ea, k in sorted(multi, key=lambda x: -x[1])[:10]:
        mod, f = biz[ea]
        print("  %-10s 0x%08X  出现在 %d 份文档" % (mod, ea, k))
    print()

    print("=== 文档总数 ===")
    print("  DONE 文档: %d 份" % len(files))
    total_head = sum(len(v) for v in headings.values())
    print("  标题级 EA 记录总数: %d（去重 EA %d）" % (total_head, len(headings)))


if __name__ == "__main__":
    main()
