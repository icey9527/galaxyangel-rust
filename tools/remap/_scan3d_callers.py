#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 用「外部调用者」判定候选块的归属（被业务侧调用的才可能是业务入口）。"""
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
funcs = sorted(ops["funcs"], key=lambda f: f["ea"])
by_ea = {f["ea"]: f for f in funcs}


def a_of(s):
    m = re.search(r"_([0-9A-Fa-f]{8})$", s)
    return int(m.group(1), 16) if m else None


callers = collections.defaultdict(set)
for f in funcs:
    for c in f["callees"]:
        t = a_of(c)
        if t is not None:
            callers[t].add(f["ea"])

LO, HI = 0x10038E63, 0x1003BB5B
print(f"候选块尾段 {LO:#x}..{HI:#x}")
for f in funcs:
    if not (LO <= f["ea"] < HI):
        continue
    e = f["ea"]
    cs = callers.get(e, set())
    out = [c for c in cs if not (LO <= c < HI)]
    inc = [c for c in cs if LO <= c < HI]
    biz = [hex(c) for c in out if by_ea.get(c) and (by_ea[c]["old_name"].startswith("?") or by_ea[c]["vtable"])]
    print(f"  {f['ea_hex']} sz={f['size']:5d} vt={len(f['vtable'])} inRange={len(inc):2d} outRange={len(out):2d} "
          f"bizCallers={biz[:2]} {f['old_name'][:40]}")
