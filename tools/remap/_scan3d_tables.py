#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 枚举 .rdata 全部函数指针表（D3DX 接口虚表）。"""
from __future__ import annotations
import json, re
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ASM = Path(r"D:\ga_remake\reverse\ida_asm\Iks3DGrp.dll.asm")
OPS = R / "_scan3d_ops.json"

ops = json.loads(OPS.read_text(encoding="utf-8"))
func_ea = {f["ea"] for f in ops["funcs"]}

lines = ASM.read_text(encoding="utf-8", errors="replace").splitlines()

LABEL_RE = re.compile(r"^(?:([A-Za-z_?$@][\w?$@]*)\s+)?dd\s+offset\s+([A-Za-z_?$@][\w?$@]*)")
ADDR_RE = re.compile(r"_([0-9A-F]{8})$")


def a_of(s):
    m = ADDR_RE.search(s)
    return int(m.group(1), 16) if m else None


# 收集连续 dd offset <code> 块，允许中间夹注释行
tables = []
i = 0
n = len(lines)
while i < n:
    s = lines[i].strip()
    m = LABEL_RE.match(s)
    if m:
        vals = []
        label = m.group(1)
        j = i
        while j < n:
            t = lines[j].strip()
            if t.startswith(";"):
                j += 1
                continue
            m2 = LABEL_RE.match(t)
            if m2:
                if label is None and vals:
                    # 无名续行：仍归属同一块
                    pass
                vals.append(m2.group(2))
                if m2.group(1) and vals and len(vals) > 1:
                    label = label or m2.group(1)
                j += 1
                continue
            break
        if len(vals) >= 2:
            eas = [a_of(v) for v in vals]
            code_hits = sum(1 for e in eas if e in func_ea)
            if code_hits >= max(2, len(vals) // 2):
                tables.append({"label": label or f"tbl_{i}", "line": i, "vals": vals,
                               "eas": eas, "n": len(vals), "code_frac": code_hits / len(vals)})
            i = j
            continue
    i += 1

print(f"函数指针表 {len(tables)} 个（code_frac>=0.5）")
targets = set()
for t in tables:
    targets.update(e for e in t["eas"] if e in func_ea)
print(f"涉及函数 {len(targets)} 个")

print("\n=== 表清单（按地址/大小） ===")
for t in sorted(tables, key=lambda t: -(t["n"])):
    lo = min([e for e in t["eas"] if e], default=0)
    print(f"  {t['label']:22s} n={t['n']:3d} frac={t['code_frac']:.2f} lo={lo:#010x} line={t['line']}")

json.dump({"tables": [{k: t[k] for k in ("label", "line", "n", "code_frac")} |
                      {"eas": [hex(e) if e else None for e in t["eas"]]} for t in tables],
           "targets": sorted(hex(e) for e in targets)},
          open(R / "_scan3d_tables.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print("\n-> _scan3d_tables.json")
