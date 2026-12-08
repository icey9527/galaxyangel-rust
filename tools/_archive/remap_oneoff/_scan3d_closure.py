#!/usr/bin/env python3
"""Iks3DGrp 普查 —— D3DX 闭包求解 + 业务污染检查。

种子（机器码级实锤）：
  1. 57 槽主表 off_10075978 的全部槽目标（软件光栅化器实现）
  2. 55 槽工作表 off_10075890 的全部槽目标（硬件/软件工作函数）
  3. 分派器 sub_1003B9F0 及其 10 个辅助（注册表/CPUID/槽拷贝）
  4. 全部带 D3DX 错误码 0x8876xxxx 的函数

闭包：在模块内沿 callee 传递展开；遇到「引用游戏字符串」或「调用 IksBase/业务 API」即停（污染点）。
"""
from __future__ import annotations
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_ea = {f["ea"]: f for f in funcs}


def a_of(s: str) -> int | None:
    m = re.search(r"_([0-9A-Fa-f]{8})$", s)
    return int(m.group(1), 16) if m else None


master_ea = [a_of(s) for s in sig["master_table_raw"]]
work_ea = [a_of(s) for s in sig["work_table_raw"]]
work_ea = [a for a in work_ea if a]

DISPATCHER = 0x1003B9F0
HELPERS = [0x1003B745, 0x1003B85F, 0x1003B897, 0x1003B93C,
           0x10046C00, 0x10046D10, 0x10046E20, 0x10046EF5, 0x10047577]

# 业务污染判定
BUSINESS_APIS = ("IksBase!", "Iks2DGrp!", "IksApp!", "IksSnd!", "USER32!", "GDI32!",
                 "DSOUND", "WINMM", "DDRAW")

def is_business(f) -> bool:
    if f["string_refs"]:
        return True
    for api in f["apis"]:
        if api.startswith(BUSINESS_APIS):
            return True
    return False

# 种子
seeds = set()
for a in master_ea + work_ea:
    if a is not None and a in by_ea:
        seeds.add(a)
seeds.add(DISPATCHER)
seeds.update(h for h in HELPERS if h in by_ea)
for f in funcs:
    s = set(sig["signals"].get(f["ea_hex"], []))
    if "E_d3derr" in s:
        seeds.add(f["ea"])

# 闭包
lib = set()
stack = list(seeds)
polluted = []
while stack:
    e = stack.pop()
    f = by_ea.get(e)
    if f is None or e in lib:
        continue
    if is_business(f):
        polluted.append((e, f["old_name"], f["string_refs"][:2], f["apis"][:2]))
        continue
    lib.add(e)
    for c in f["callees"]:
        t = a_of(c)
        if t is not None and t in by_ea and t not in lib:
            stack.append(t)

lib_sorted = sorted(lib)
print(f"seeds={len(seeds)}  closure(lib)={len(lib_sorted)}  polluted-stops={len(polluted)}")
print(f"range: {lib_sorted[0]:#x} .. {max(by_ea[e]['ea']+by_ea[e]['size'] for e in lib_sorted):#x}")

# 按区间压缩
ranges = []
start = prev = lib_sorted[0]
for e in lib_sorted[1:]:
    f = by_ea[e]
    end = f["ea"] + f["size"]
    if e - (by_ea[prev]["ea"] + by_ea[prev]["size"]) <= 0x100:
        prev = e
    else:
        ranges.append((start, by_ea[prev]["ea"] + by_ea[prev]["size"]))
        start = prev = e
ranges.append((start, by_ea[prev]["ea"] + by_ea[prev]["size"]))
print(f"\n连续区间 ({len(ranges)}):")
for a, b in ranges:
    n = sum(1 for e in lib_sorted if a <= e < b)
    print(f"  {a:#010x} .. {b:#010x}   {n} 个")

print("\n污染点（闭包在此停止，说明是业务代码）：")
for p in polluted:
    print("  ", hex(p[0]), p[1], p[2], p[3])

json.dump({"lib_ea": [hex(e) for e in lib_sorted],
           "ranges": [[hex(a), hex(b)] for a, b in ranges],
           "polluted": [[hex(p[0]), p[1]] for p in polluted]},
          open(R / "_scan3d_libset.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print("\n-> _scan3d_libset.json")
