#!/usr/bin/env python3
"""更精确的业务锚点（排除 D3DX 接口虚表）+ 页面密度重算。"""
import json, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
d = json.loads((R / "_scan3d_d3dx_set.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_ea = {f["ea"]: f for f in funcs}
reasons = {int(k, 16): v for k, v in d["reasons"].items()}

# N 型（D3DX 内部串）与业务串的区分已在前面完成；这里用「游戏类字符串」判定
GAME_STR = ("SCENE_ROOT", "NullFrame", "IksBase.dll", "Iks3DGrp.dll")

def biz_anchor(f) -> bool:
    if f["old_name"].startswith("?") or f["old_name"].startswith("??"):
        return True
    for s in f["string_refs"]:
        if s in GAME_STR:
            return True
    return False

tot = collections.Counter(); ev = collections.Counter(); ba = collections.Counter()
ba_ea = collections.defaultdict(list)
for f in funcs:
    pg = f["ea"] >> 12
    tot[pg] += 1
    if f["ea"] in reasons: ev[pg] += 1
    if biz_anchor(f):
        ba[pg] += 1
        ba_ea[pg].append(f["ea"])

print("page        tot  d3dx  bizanchor")
segs = []
cur = None
for pg in sorted(tot):
    if ev[pg] == 0 and ba[pg] == 0:
        continue
    pure = ev[pg] > 0 and ba[pg] == 0
    print(f"{pg<<12:#010x}  {tot[pg]:4d}  {ev[pg]:4d}  {ba[pg]:4d} {'PURE' if pure else ''}")
    if pure:
        if cur and pg == cur[1] + 1:
            cur = (cur[0], pg)
        else:
            if cur: segs.append(cur)
            cur = (pg, pg)
    else:
        if cur: segs.append(cur); cur = None
if cur: segs.append(cur)

print("\n纯 D3DX 页段：")
for a, b in segs:
    lo = a << 12; hi = (b << 12) + 0xFFF
    n = sum(1 for f in funcs if lo <= f["ea"] <= hi)
    n_ev = sum(1 for f in funcs if lo <= f["ea"] <= hi and f["ea"] in reasons)
    print(f"  {lo:#010x} .. {hi:#010x}  funcs={n}  with_evidence={n_ev}")
