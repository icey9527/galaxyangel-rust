#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 分类核查（XMath / D3DX 区段 / STL / CRT）。"""
from __future__ import annotations
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
funcs = sorted(ops["funcs"], key=lambda f: f["ea"])
S = {int(k, 16): set(v) for k, v in sig["signals"].items()}


def show(title, sel):
    print(f"\n===== {title}  (n={len(sel)}) =====")
    for f in sel:
        print(f"  {f['ea_hex']} {f['size']:5d} {f['kind']:9s} insn={f['n_insn']:4d} "
              f"{','.join(sorted(S.get(f['ea'], []))) or '-':24s} {f['old_name']}")


show("XMath", [f for f in funcs if "XMath" in f["old_name"]])
show("std::", [f for f in funcs if "@std@@" in f["old_name"]])

print("\n===== kind=business 但有 D3DX 信号 =====")
n = 0
for f in funcs:
    if f["kind"] == "business" and S.get(f["ea"]):
        n += 1
print("count:", n)

print("\n===== is_lib_ida=True 的名字分布 =====")
lib = [f for f in funcs if f["is_lib_ida"]]
print("count:", len(lib))
print("前 30:", [f["old_name"] for f in lib[:30]])

print("\n===== 有 API 调用的函数所用 API 频次 =====")
ac = collections.Counter()
for f in funcs:
    for a in f["apis"]:
        ac[a] += 1
for a, c in ac.most_common(40):
    print(f"  {c:4d}  {a}")

print("\n===== 有 string_refs 的函数 =====")
sr = [f for f in funcs if f["string_refs"]]
print("count:", len(sr))
for f in sr[:60]:
    print(f"  {f['ea_hex']} {f['old_name']} -> {f['string_refs'][:3]}")
