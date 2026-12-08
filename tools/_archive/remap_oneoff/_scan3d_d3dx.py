#!/usr/bin/env python3
"""Iks3DGrp 普查 —— D3DX 块逐函数判定表。"""
import json, re
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
funcs = sorted(ops["funcs"], key=lambda f: f["ea"])
S = {int(k, 16): set(v) for k, v in sig["signals"].items()}

master_ea = set()
work_ea = set()
for s in sig["master_table_raw"]:
    m = re.search(r"_([0-9A-Fa-f]{8})$", s)
    if m:
        master_ea.add(int(m.group(1), 16))
for s in sig["work_table_raw"]:
    m = re.search(r"_([0-9A-Fa-f]{8})$", s)
    if m:
        work_ea.add(int(m.group(1), 16))

lo, hi = 0x10035766, 0x1003BB5C
seg = [f for f in funcs if lo <= f["ea"] < hi]
print(f"{lo:#x}..{hi:#x}  n={len(seg)}")
n_master = n_work = n_disp = 0
for f in seg:
    e = f["ea"]
    tags = []
    if e in master_ea: tags.append("M"); n_master += 1
    if e in work_ea: tags.append("W"); n_work += 1
    if "sub_1003B9F0" in f["callees"]: tags.append("D"); n_disp += 1
    s = S.get(e, set())
    if "E_d3derr" in s: tags.append("E")
    if "F_ctrl24" in s: tags.append("F")
    dec = f["old_name"].startswith("?") or f["old_name"].startswith("??")
    if dec: tags.append("BIZ-NAME")
    if f["vtable"]: tags.append(f"VT{len(f['vtable'])}")
    print(f"  {f['ea_hex']} {f['size']:5d} {f['kind']:9s} {'/'.join(tags) or '-':16s} "
          f"insn={f['n_insn']:4d} c={len(f['callees'])} s={len(f['string_refs'])} a={len(f['apis'])} {f['old_name'][:60]}")
print(f"\nM={n_master} W={n_work} D={n_disp}")
