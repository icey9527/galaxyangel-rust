#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 用「有 MSVC 装饰名」的业务类定位业务代码跨度。"""
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
funcs = sorted(ops["funcs"], key=lambda f: f["ea"])

dec = [f for f in funcs if f["old_name"].startswith("?") or f["old_name"].startswith("??")]
print(f"decorated={len(dec)}")
# 每 0x1000 页的装饰名数量（业务锚点）
buck = collections.Counter(f["ea"] >> 12 for f in dec)
print("\n装饰名（业务函数）按 4KB 页分布：")
for k in sorted(buck):
    print(f"  {k<<12:#010x}  {buck[k]:3d}")

# 类名 -> EA 范围
cls = collections.defaultdict(list)
for f in dec:
    m = re.search(r"@([A-Za-z0-9_]+)@@", f["old_name"])
    if m:
        cls[m.group(1)].append(f["ea"])
print("\n业务类 EA 范围：")
for k, v in sorted(cls.items(), key=lambda kv: min(kv[1])):
    if len(v) >= 2:
        print(f"  {k:12s} n={len(v):3d}  {min(v):#010x} .. {max(v):#010x}")
