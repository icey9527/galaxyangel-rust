#!/usr/bin/env python3
"""Iks3DGrp 普查 —— D3DX8 / STL / 数学库 信号计算。

对每个函数计算以下信号：
  A: 调用 PSGP 分派器 sub_1003B9F0
  B: 引用工作实现表 off_10075890
  C: 是 off_10075978(57槽主表) 的槽目标
  D: 是 off_10075890(工作表) 的槽目标
  E: 引用 D3DX 错误码 0x8876xxxx
  F: 引用 24 位精度控制 0x10000/0x30000
  G: 只调 librarized 函数（传递闭包）
"""
from __future__ import annotations
import json, re, collections
from pathlib import Path

ROOT = Path(r"D:\ga_remake")
OUT = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_signal.json"
OPS = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_ops.json"
EV = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_evidence.json"


def main() -> None:
    ops = json.loads(OPS.read_text(encoding="utf-8"))
    ev = json.loads(EV.read_text(encoding="utf-8"))
    funcs = ops["funcs"]
    by_name = {f["old_name"]: f for f in funcs}
    by_ea = {f["ea"]: f for f in funcs}

    def addr_of(sym: str) -> int | None:
        m = re.search(r"_([0-9A-F]{8})$", sym)
        return int(m.group(1), 16) if m else None

    master_tbl = ev["psgp_master"]     # off_10075978, 57 slots
    work_tbl = ev["psgp_work"]         # off_10075890, 55 slots

    master_ea = {addr_of(s) for s in master_tbl} - {None}
    work_ea = set()
    for s in work_tbl:
        a = addr_of(s)
        if a is not None:
            work_ea.add(a)

    sig = {}
    for f in funcs:
        s = set()
        if "sub_1003B9F0" in f["callees"]:
            s.add("A_dispatch")
        if "off_10075890" in f["globals"]:
            s.add("B_worktable")
        if f["ea"] in master_ea:
            s.add("C_master_slot")
        if f["ea"] in work_ea:
            s.add("D_work_slot")
        imms = f["imms"] or []
        if any((i >> 16) == 0x8876 for i in imms):
            s.add("E_d3derr")
        if 0x10000 in imms or 0x30000 in imms:
            s.add("F_ctrl24")
        sig[f["ea"]] = sorted(s)

    # 传递闭包：调用了 D3DX 区域的函数也算（只统计，用于可疑列表）
    d3dx_seed = {ea for ea, s in sig.items() if s}
    out = {
        "signals": {hex(k): v for k, v in sig.items()},
        "counts": collections.Counter(x for s in sig.values() for x in s),
        "master_table_ea": sorted(hex(x) for x in master_ea),
        "work_table_ea": sorted(hex(x) for x in work_ea),
        "work_table_raw": work_tbl,
        "master_table_raw": master_tbl,
    }
    OUT.write_text(json.dumps(out, ensure_ascii=False, indent=1), encoding="utf-8")
    print("signal counts:", dict(out["counts"]))
    print("master slots:", len(master_ea), " work slots:", len(work_ea))
    print("->", OUT)


if __name__ == "__main__":
    main()
