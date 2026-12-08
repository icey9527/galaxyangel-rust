#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 检查 57 槽表各目标所在连通分量及性质。"""
import json, re
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = {f["ea"]: f for f in json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))["funcs"]}
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
comps = json.loads((R / "_scan3d_comps.json").read_text(encoding="utf-8"))["components"]

comp_of = {}
for i, c in enumerate(comps):
    for x in c:
        comp_of[int(x, 16)] = i


def a_of(s):
    m = re.search(r"_([0-9A-Fa-f]{8})$", s)
    return int(m.group(1), 16) if m else None


for lbl, key in (("MASTER off_10075978", "master_table_raw"), ("WORK off_10075890", "work_table_raw")):
    print(f"\n=== {lbl} ({len(sig[key])} slots) ===")
    for k, s in enumerate(sig[key]):
        e = a_of(s)
        f = ops.get(e)
        if not f:
            print(f"  [{k:2d}] {s}  <not a known function>")
            continue
        ci = comp_of.get(e, -1)
        print(f"  [{k:2d}] {f['ea_hex']} {f['size']:5d} {f['kind']:9s} C{ci:03d} insn={f['n_insn']:4d} "
              f"callees={len(f['callees']):2d} strs={len(f['string_refs'])} apis={len(f['apis'])} {f['old_name']}")
