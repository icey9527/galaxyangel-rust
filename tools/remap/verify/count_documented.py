"""统计已建档函数的真实构成：多少是业务、多少是库。

这直接决定「还要做多少批」的估算是否准确。
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
OUT = R / "docs" / "re_map" / "02-batches" / "out"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

HEAD = re.compile(
    r"^#{3,4}\s+(?:\d+(?:\.\d+)*\s+)?`?(0x[0-9A-Fa-f]{6,8})`?", re.M)


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    info = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            info[int(f["ea"], 16)] = (mod, f["kind"], f.get("func_domain"))

    documented = set()
    per_file = {}
    for p in OUT.glob("*.md"):
        txt = p.read_text(encoding="utf-8", errors="replace")
        eas = {int(x, 16) for x in HEAD.findall(txt)}
        if eas:
            per_file[p.stem] = len(eas)
            documented |= eas

    print("产出文件数:", len(per_file), " 唯一 EA:", len(documented))
    print()

    kinds = Counter()
    doms = Counter()
    for ea in documented:
        mod, kind, dom = info.get(ea, ("?", "?", None))
        kinds[kind] += 1
        if kind == "business":
            doms[dom] += 1

    print("已建档函数的 kind 构成:")
    for k, v in kinds.most_common():
        print("   %-10s %4d  (%.1f%%)" % (k, v, 100 * v / len(documented)))
    print()
    print("其中真业务的域分布:")
    for k, v in doms.most_common():
        print("   %-14s %4d" % (k, v))
    print()

    # 剩余工作量
    biz_total = sum(1 for _, (mod, kind, dom) in info.items() if kind == "business")
    biz_done = kinds.get("business", 0)
    print("业务函数: 总 %d, 已建档 %d, 剩余 %d (%.1f%%)"
          % (biz_total, biz_done, biz_total - biz_done,
             100 * biz_done / biz_total))
    print()
    print("按文件:")
    for k, v in sorted(per_file.items(), key=lambda x: -x[1])[:20]:
        print("   %-36s %3d" % (k, v))


if __name__ == "__main__":
    main()
