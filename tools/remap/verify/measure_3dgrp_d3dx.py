"""测算 Iks3DGrp 的 D3DX8 覆盖规模。

方法：D3DX 的包装函数都是 lazy-dispatch 跳板：
    / push 1 / call <分派器> / jmp off_<实现表>  /
以及直接引用实现表槽 off_10075890.. / off_10075978..

从分派器地址和表地址出发，反查所有引用它们的函数。
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "Iks3DGrp.dll.asm"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

PROC = re.compile(r"^([\w?$@.]+)\s+proc near", re.M)
DISPATCHER = "sub_1003B9F0"
TABLES = ("off_10075890", "off_10075978")


def main():
    text = ASM.read_text(encoding="utf-8", errors="replace")
    procs = [(m.group(1), m.start()) for m in PROC.finditer(text)]
    print("proc 数:", len(procs))

    # 收集引用分派器或两张表的 proc
    hits = {}
    for i, (name, pos) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(text)
        body = text[pos:end]
        why = []
        if f"call    {DISPATCHER}" in body or DISPATCHER in body:
            why.append("dispatcher")
        for t in TABLES:
            if t in body:
                why.append(t)
        if why:
            hits[name] = why

    print("引用 D3DX 分派器/表的 proc:", len(hits))
    print("   其中引用分派器的:", sum(1 for v in hits.values() if "dispatcher" in v))

    # 与 master.json 对照
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    by_name = {}
    for f in m["modules"]["Iks3DGrp"]["functions"]:
        for k in ("old_name", "new_name"):
            if f.get(k):
                by_name[f[k]] = f

    eas, kinds, doms = [], Counter(), Counter()
    missing = []
    for n in hits:
        f = by_name.get(n)
        if not f:
            missing.append(n)
            continue
        eas.append(int(f["ea"], 16))
        kinds[f["kind"]] += 1
        doms[f.get("func_domain")] += 1

    print("\n能对上 master.json 的:", len(eas), " 对不上:", len(missing))
    if missing:
        print("  对不上样本:", missing[:6])
    print("  kind:", dict(kinds))
    print("  domain:", dict(doms))
    if eas:
        eas.sort()
        print("  地址范围: 0x%08X .. 0x%08X" % (eas[0], eas[-1]))
        bk = Counter(a >> 12 for a in eas)
        print("  4KB 桶分布（>=3 的）:")
        for b, n in sorted(bk.items()):
            if n >= 3:
                print("     0x%08X  %3d" % (b * 0x1000, n))

    # 关键：这些「包装」函数的大小分布 —— D3DX 跳板通常很小
    sizes = []
    for n in hits:
        f = by_name.get(n)
        if f:
            sizes.append(f["size"])
    if sizes:
        sizes.sort()
        print("\n  大小: 最小 %d, 中位 %d, 最大 %d" %
              (sizes[0], sizes[len(sizes) // 2], sizes[-1]))
        print("  <50B 的:", sum(1 for s in sizes if s < 50))

    out = R / "docs" / "re_map" / "00-raw_inventory" / "_d3dx_3dgrp.json"
    out.write_text(json.dumps(
        {"dispatcher": DISPATCHER, "tables": list(TABLES),
         "count": len(eas), "eas": [hex(x) for x in sorted(eas)]},
        ensure_ascii=False, indent=1), encoding="utf-8")
    print("\nwrote", out.name)


if __name__ == "__main__":
    main()
