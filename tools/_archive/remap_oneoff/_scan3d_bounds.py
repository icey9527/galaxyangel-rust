#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 用「D3DX 错误码 0x8876xxxx」+「分派器/实现表」求 D3DX 代码块边界。"""
import json, re
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
funcs = sorted(ops["funcs"], key=lambda f: f["ea"])
S = {int(k, 16): set(v) for k, v in sig["signals"].items()}

print("信号为 D3DX 的函数（按地址）：")
prev = None
for f in funcs:
    s = S.get(f["ea"], set())
    tag = None
    if "C_master_slot" in s:
        tag = "MASTER-SLOT"
    elif "E_d3derr" in s:
        tag = "D3DERR"
    elif "A_dispatch" in s:
        tag = "DISPATCH"
    if tag:
        gap = (f["ea"] - prev) if prev else 0
        print(f"  {f['ea_hex']}  gap={gap:6d}  {f['size']:5d} {f['kind']:9s} {tag:12s} {f['old_name']}")
        prev = f["ea"]
