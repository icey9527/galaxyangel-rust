#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 打印指定连通分量明细。"""
import json, sys
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = {f["ea"]: f for f in json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))["funcs"]}
comps = json.loads((R / "_scan3d_comps.json").read_text(encoding="utf-8"))["components"]

idx = int(sys.argv[1]) if len(sys.argv) > 1 else 1
c = [int(x, 16) for x in comps[idx]]
c.sort()
print(f"C{idx:02d} n={len(c)}")
for e in c:
    f = ops[e]
    print(f"  {f['ea_hex']} {f['size']:5d} {f['kind']:9s} insn={f['n_insn']:4d} "
          f"callees={len(f['callees']):2d} strs={len(f['string_refs'])} apis={len(f['apis'])}  {f['old_name']}")
