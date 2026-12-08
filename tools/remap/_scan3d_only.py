#!/usr/bin/env python3
"""检查闭包只带入（无直接证据）的函数，判断是否业务代码。"""
import json, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
d = json.loads((R / "_scan3d_d3dx_set.json").read_text(encoding="utf-8"))
ops = {f["ea"]: f for f in json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))["funcs"]}
reasons = {int(k, 16): v for k, v in d["reasons"].items()}
lib = [int(x, 16) for x in d["lib_ea"]]

only = [e for e in lib if e not in reasons]
print(f"lib={len(lib)}  直接证据={len(reasons)}  仅闭包={len(only)}")
print("\n=== 仅闭包带入（按地址） ===")
for e in sorted(only):
    f = ops[e]
    tag = "BIZ" if (f["old_name"].startswith("?") or f["vtable"] or f["string_refs"]) else "  "
    print(f"  {tag} {f['ea_hex']} {f['size']:5d} {f['kind']:9s} insn={f['n_insn']:4d} "
          f"str={f['string_refs'][:1]} vt={len(f['vtable'])} apis={f['apis'][:1]} {f['old_name'][:45]}")
