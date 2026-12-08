#!/usr/bin/env python3
"""列出 Iks3DGrp 某地址区间的函数。用法: python _scan3d_list.py 10035000 1003C000"""
import json, sys
from pathlib import Path

D = json.loads(Path(r"D:\ga_remake\docs\re_map\00-raw_inventory\_scan3d_ops.json").read_text(encoding="utf-8"))
fs = sorted(D["funcs"], key=lambda f: f["ea"])

lo = int(sys.argv[1], 16) if len(sys.argv) > 1 else 0x10000000
hi = int(sys.argv[2], 16) if len(sys.argv) > 2 else 0x10070000
seg = [f for f in fs if lo <= f["ea"] < hi]
print(f"region {lo:#x}..{hi:#x}  funcs={len(seg)}")
for f in seg:
    print(f"{f['ea_hex']}  {f['size']:6d}  {f['kind']:9s} lib={int(f['is_lib_ida'])} "
          f"vt={len(f['vtable'])} insn={f['n_insn']:4d}  {f['old_name']}")
