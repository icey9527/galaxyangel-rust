#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 最终判定：D3DX8 静态库函数全集。

判定规则（每条都是机器码级）：
  R1  是 57 槽主表 off_10075978 的槽目标        → PSGP 软件光栅器实现
  R2  是 55 槽工作表 off_10075890 的槽目标       → PSGP 工作/加速实现
  R3  调用 PSGP 分派器 sub_1003B9F0              → 分派 trampoline
  R4  含 D3DX 错误码 0x8876xxxx                  → D3DX API 返回码
  R5  是 .rdata 里 D3DX 接口虚表(off_10069xxx)的槽目标 → ID3DX* COM 实现
  R6  分派器辅助（注册表 DisableD3DXPSGP / CPUID 厂商 / d3d8.dll DebugSetMute）
  R7  R1-R6 的模块内 callee 闭包（传递展开，仅限无业务符号者）
"""
from __future__ import annotations
import json, re, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
sig = json.loads((R / "_scan3d_signal.json").read_text(encoding="utf-8"))
tab = json.loads((R / "_scan3d_tables.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_ea = {f["ea"]: f for f in funcs}


def a_of(s):
    m = re.search(r"_([0-9A-F]{8})$", s)
    return int(m.group(1), 16) if m else None


reason = collections.defaultdict(set)

# R1 / R2
for s in sig["master_table_raw"]:
    e = a_of(s)
    if e in by_ea:
        reason[e].add("R1_psgp_master")
for s in sig["work_table_raw"]:
    e = a_of(s)
    if e in by_ea:
        reason[e].add("R2_psgp_work")

# R3
DISPATCHER = 0x1003B9F0
for f in funcs:
    if "sub_1003B9F0" in f["callees"]:
        reason[f["ea"]].add("R3_dispatch_trampoline")

# R4
for f in funcs:
    if "E_d3derr" in sig["signals"].get(f["ea_hex"], []):
        reason[f["ea"]].add("R4_d3derr")

# R5
for t in tab["tables"]:
    if not t["label"].startswith("off_10069"):
        continue
    for e in t["eas"]:
        if e:
            ee = int(e, 16)
            if ee in by_ea:
                reason[ee].add(f"R5_iface_vtable:{t['label']}")

# R6 分派器辅助
for e in (0x1003B745, 0x1003B85F, 0x1003B897, 0x1003B93C, 0x1003B7C6, 0x1003B6B5,
          0x10046C00, 0x10046D10, 0x10046E20, 0x10046EF5, 0x10047577, DISPATCHER):
    if e in by_ea:
        reason[e].add("R6_dispatcher_support")

# 这是 D3DX 自身的字符串（不算业务污染）
D3DX_STR = {"DisableD3DXPSGP", "Software\\Microsoft\\Direct3D", "GenuineIntel",
            "AuthenticAMD", "UnknownVendr", "d3d8.dll", "d3d8d.dll", "DebugSetMute",
            "ID3DXMeshOptimize: Cannot do AttributeSort because %d vertex needs to be moved and either IgnoreVerts or ShareVB is set\n"}
CLSID_STR = re.compile(r"^\{[0-9A-Fa-f\-]+\}$")

def is_polluted(f) -> bool:
    """业务污染：引用非 D3DX 字符串，或调用非 D3DX 模块 API。"""
    for s in f["string_refs"]:
        if s in D3DX_STR:
            continue
        return True
    for api in f["apis"]:
        if api.startswith(("IksBase!", "Iks2DGrp!", "IksApp!", "IksSnd!",
                           "USER32!", "GDI32!", "DSOUND", "WINMM", "DDRAW")):
            return True
    return False

# R7 闭包
lib = set()
stack = [e for e in reason if e in by_ea]
stops = []
while stack:
    e = stack.pop()
    if e in lib:
        continue
    f = by_ea.get(e)
    if f is None:
        continue
    if is_polluted(f):
        stops.append(e)
        continue
    lib.add(e)
    for c in f["callees"]:
        t = a_of(c)
        if t is not None and t in by_ea and t not in lib:
            stack.append(t)

lib_sorted = sorted(lib)
print(f"种子={len(reason)}  闭包(lib)={len(lib_sorted)}  污染停止点={len(stops)}")
lo, hi = lib_sorted[0], max(by_ea[e]["ea"] + by_ea[e]["size"] for e in lib_sorted)
print(f"范围: {lo:#010x} .. {hi:#010x}")

# 连续区间
ranges = []
s0 = p0 = lib_sorted[0]
for e in lib_sorted[1:]:
    prev_end = by_ea[p0]["ea"] + by_ea[p0]["size"]
    if e - prev_end <= 0x200:
        p0 = e
    else:
        ranges.append((s0, prev_end))
        s0 = p0 = e
ranges.append((s0, by_ea[p0]["ea"] + by_ea[p0]["size"]))
print(f"\n连续区间 {len(ranges)} 段：")
for a, b in ranges:
    n = sum(1 for e in lib_sorted if a <= e < b)
    print(f"  {a:#010x} .. {b:#010x}  {n:4d} 个函数")

# 规则命中统计
print("\n规则命中：")
c = collections.Counter(r for rs in reason.values() for r in rs)
for k, v in c.most_common():
    print(f"  {v:4d}  {k}")

json.dump({"lib_ea": [hex(e) for e in lib_sorted],
           "ranges": [[hex(a), hex(b)] for a, b in ranges],
           "reasons": {hex(k): sorted(v) for k, v in reason.items()},
           "stops": sorted(hex(e) for e in stops),
           "lo": hex(lo), "hi": hex(hi), "n": len(lib_sorted)},
          open(R / "_scan3d_d3dx_set.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print("\n-> _scan3d_d3dx_set.json")
