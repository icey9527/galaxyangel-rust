#!/usr/bin/env python3
"""按 4KB 页统计 D3DX 直接证据密度与业务锚点，划出 D3DX 连续块。"""
import json, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
d = json.loads((R / "_scan3d_d3dx_set.json").read_text(encoding="utf-8"))
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_ea = {f["ea"]: f for f in funcs}
reasons = {int(k, 16): v for k, v in d["reasons"].items()}

Biz = 0
tot = collections.Counter()
ev = collections.Counter()
biz = collections.Counter()
for f in funcs:
    pg = f["ea"] >> 12
    tot[pg] += 1
    if f["ea"] in reasons:
        ev[pg] += 1
    if f["old_name"].startswith("?") or f["vtable"] or f["string_refs"]:
        biz[pg] += 1

print("page        tot  d3dx_ev  biz_anchor")
for pg in sorted(tot):
    if ev[pg] or biz[pg]:
        mark = ""
        if ev[pg] and not biz[pg]:
            mark = " <<< PURE-D3DX"
        print(f"{pg<<12:#010x}  {tot[pg]:4d}  {ev[pg]:5d}   {biz[pg]:5d}{mark}")
