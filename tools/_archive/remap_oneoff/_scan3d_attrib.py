#!/usr/bin/env python3
"""页归属判定：用与已知 D3DX 集的调用边比例，判定无直接证据的页是否属于同一库。"""
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
d = json.loads((R / "_scan3d_d3dx_set.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_ea = {f["ea"]: f for f in funcs}
core = {int(k, 16) for k in d["reasons"]}          # 直接证据集


def a_of(s):
    m = re.search(r"_([0-9A-F]{8})$", s)
    return int(m.group(1), 16) if m else None


callers = collections.defaultdict(set)
callees = collections.defaultdict(set)
for f in funcs:
    for c in f["callees"]:
        t = a_of(c)
        if t is not None and t in by_ea:
            callers[t].add(f["ea"])
            callees[f["ea"]].add(t)

pages = collections.defaultdict(lambda: {"n": 0, "in": 0, "out": 0})
for f in funcs:
    e = f["ea"]
    if e in core:
        continue
    pg = e >> 12
    pages[pg]["n"] += 1
    for c in callers.get(e, ()):
        if c in core:
            pages[pg]["in"] += 1
            break
    for t in callees.get(e, ()):
        if t in core:
            pages[pg]["out"] += 1
            break

print("page        n   link_to_core   verdict")
for pg in sorted(pages):
    if pg < (0x1002B000 >> 12) or pg > (0x10048000 >> 12):
        continue
    v = pages[pg]
    linked = v["in"] + v["out"]
    frac = linked / v["n"] if v["n"] else 0
    verdict = "D3DX-LIKELY" if frac >= 0.5 else ("MIXED" if frac > 0.15 else "NOT-D3DX")
    print(f"{pg<<12:#010x} {v['n']:3d}   {linked:3d}/{v['n']:<3d} ({frac:.2f})  {verdict}")
