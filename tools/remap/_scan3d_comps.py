#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 调用图连通分量分析，用于界定库代码块边界。

思路：库代码的特征是「内部互相调用、不外延」。把调用图按弱连通分量切开，
看哪些分量完全不接触游戏字符串 / 业务 API / 文件 I/O。
"""
from __future__ import annotations
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_name = {f["old_name"]: f for f in funcs}

def a_of(sym):
    m = re.search(r"_([0-9A-Fa-f]{8})$", sym)
    return int(m.group(1), 16) if m else None

# 图：ea -> 邻接
ea_set = {f["ea"] for f in funcs}
adj = collections.defaultdict(set)
for f in funcs:
    for c in f["callees"]:
        t = a_of(c)
        if t is not None and t in ea_set:
            adj[f["ea"]].add(t)
            adj[t].add(f["ea"])

# 弱连通分量
seen = set()
comps = []
for f in funcs:
    e = f["ea"]
    if e in seen:
        continue
    stack = [e]; comp = []
    seen.add(e)
    while stack:
        x = stack.pop(); comp.append(x)
        for y in adj[x]:
            if y not in seen:
                seen.add(y); stack.append(y)
    comps.append(sorted(comp))

comps.sort(key=len, reverse=True)
print(f"components: {len(comps)}")
by_ea = {f["ea"]: f for f in funcs}
for i, c in enumerate(comps[:12]):
    lo, hi = c[0], c[-1]
    strs = sum(len(by_ea[e]["string_refs"]) for e in c)
    apis = sum(len(by_ea[e]["apis"]) for e in c)
    lib = sum(1 for e in c if by_ea[e]["is_lib_ida"])
    print(f"  C{i:02d} n={len(c):5d} {lo:#010x}..{hi:#010x}  strings={strs:4d} apis={apis:4d} fltrlib={lib:4d}")

json.dump({"components": [[hex(e) for e in c] for c in comps]},
          open(R / "_scan3d_comps.json", "w", encoding="utf-8"), ensure_ascii=False)
print("-> _scan3d_comps.json")
