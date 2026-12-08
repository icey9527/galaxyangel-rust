#!/usr/bin/env python3
"""Iks3DGrp 库代码普查 —— 证据提取脚本（一次性分析工具，不修改任何权威数据）。

输出 `_scan3d_evidence.json`：
  - 57 槽 D3DX8 PSGP 表（master / work 两份）
  - 所有 `dd offset <sub|loc>` 表（用于找 STL 哨兵、虚表）
  - 函数边界（沿用 functions.master.json）
"""
from __future__ import annotations
import json, re
from pathlib import Path

ROOT = Path(r"D:\ga_remake")
ASM = ROOT / "reverse" / "ida_asm" / "Iks3DGrp.dll.asm"
MASTER = ROOT / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
OUT = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_evidence.json"

DD_RE = re.compile(r"^\s*(?:([A-Za-z_?$@][\w?$@]*)\s+)?dd\s+offset\s+([A-Za-z_?$@][\w?$@]*)")
LABEL_DD_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+dd\s+offset\s+([A-Za-z_?$@][\w?$@]*)")
NAME_RE = re.compile(r"^(?:sub|loc|nullsub|off|dword|byte|word|unk)_([0-9A-Fa-f]{8})")


def name_addr(n: str) -> int | None:
    m = re.search(r"_([0-9A-Fa-f]{8})(?:\+(\d+))?$", n)
    if not m:
        return None
    v = int(m.group(1), 16)
    if m.group(2):
        v += int(m.group(2), 16)
    return v


def main() -> None:
    lines = ASM.read_text(encoding="utf-8", errors="replace").splitlines()

    # ---- 1. 收集所有 dd offset <sym> 连续表 ----
    tables: dict[str, list[str]] = {}
    i = 0
    n = len(lines)
    while i < n:
        m = LABEL_DD_RE.match(lines[i])
        if m:
            label, first = m.group(1), m.group(2)
            vals = [first]
            j = i + 1
            while j < n:
                l = lines[j]
                if l.strip().startswith(";"):
                    j += 1
                    continue
                m2 = DD_RE.match(l)
                if m2:
                    vals.append(m2.group(2))
                    j += 1
                    continue
                break
            tables[label] = vals
            i = j
            continue
        i += 1

    # ---- 2. 57 槽 PSGP 表 ----
    def tbl(label: str, cnt: int = 57) -> list[str]:
        return tables.get(label, [])[:cnt]

    master_tbl = tbl("off_10075978")
    work_tbl = tbl("off_10075890")

    # ---- 3. master.json 骨架 ----
    master = json.loads(MASTER.read_text(encoding="utf-8"))
    m3 = master["modules"]["Iks3DGrp"]
    funcs = m3["functions"]

    # ---- 4. 反汇编逐函数抽符号引用 ----
    PROC_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+proc\s+near")
    ENDP_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+endp")
    body: dict[str, dict] = {}
    cur = None
    for ln, line in enumerate(lines):
        m = PROC_RE.match(line)
        if m:
            cur = {"name": m.group(1), "line": ln, "syms": set(), "imm": [], "lines": 0}
            body[cur["name"]] = cur
            continue
        if ENDP_RE.match(line):
            cur = None
            continue
        if cur is None:
            continue
        s = line.strip()
        if not s or s.startswith(";"):
            continue
        if re.match(r"^(loc_|align|db |dw |dd )", s):
            continue
        cur["lines"] += 1
        for sym in re.findall(r"[A-Za-z_?$@][\w?$@]*", s):
            cur["syms"].add(sym)
        # 立即数（mov ..., XXXX h / push XXXXh）
        for im in re.findall(r"\b([0-9A-F]{4,8})h?\b", s):
            try:
                cur["imm"].append(int(im, 16))
            except ValueError:
                pass

    # ---- 5. 函数 EA -> body 映射 ----
    # master 的 old_name 就是 asm 里的 proc 名
    by_name = {}
    for f in funcs:
        by_name[f["old_name"]] = f

    out = {
        "psgp_master_table_label": "off_10075978",
        "psgp_work_table_label": "off_10075890",
        "psgp_master": master_tbl,
        "psgp_work": work_tbl,
        "table_count": len(tables),
        "tables": {k: v for k, v in tables.items() if len(v) >= 2},
        "func_count": len(funcs),
        "body_syms": {k: sorted(v["syms"]) for k, v in body.items()},
        "body_lines": {k: v["lines"] for k, v in body.items()},
        "proc_names": [v["name"] for v in body.values()],
    }
    OUT.write_text(json.dumps(out, ensure_ascii=False), encoding="utf-8")
    print(f"funcs(master)={len(funcs)}  procs(asm)={len(body)}  tables={len(tables)}")
    print(f"psgp master slots={len(master_tbl)}  work slots={len(work_tbl)}")
    print(f"-> {OUT}")


if __name__ == "__main__":
    main()
