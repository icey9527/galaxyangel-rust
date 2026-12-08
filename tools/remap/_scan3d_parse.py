#!/usr/bin/env python3
"""Iks3DGrp 库代码普查 - 解析 .asm 为可查询结构（普查专用，一次性的分析脚本）。

产出：
  D:/ga_remake/docs/re_map/00-raw_inventory/_scan3d_cache.json
"""
from __future__ import annotations
import json, re
from pathlib import Path

ROOT = Path(r"D:\ga_remake")
ASM = ROOT / "reverse" / "ida_asm" / "Iks3DGrp.dll.asm"
OUT = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_cache.json"

PROC_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+proc\s+near")
ENDP_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+endp")
# IDA 指令行：  10001000  mov  ecx, ...
INSN_RE = re.compile(r"^\s+([0-9A-Fa-f]{8})\s+(\S+)\s*(.*)$")
# 数据定义行： off_10075890 dd offset sub_100...
DATA_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+(dd|db|dw|align|public|assume|;|segment|ends|ends)\b(.*)$")


def main() -> None:
    text = ASM.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()

    funcs = []          # 按出现顺序
    cur = None
    for i, line in enumerate(lines):
        m = PROC_RE.match(line)
        if m:
            cur = {"name": m.group(1), "decl_line": i, "insns": [], "targets": [], "imm32": []}
            funcs.append(cur)
            continue
        if ENDP_RE.match(line):
            cur = None
            continue
        if cur is None:
            continue
        m = INSN_RE.match(line)
        if m:
            cur["insns"].append((int(m.group(1), 16), m.group(2), m.group(3)))
            continue
        # 非指令但属于函数体的注释行（DATA XREF 之类）忽略

    # ea / end
    prev_ea = None
    for f in funcs:
        if f["insns"]:
            f["ea"] = f["insns"][0][0]
        else:
            f["ea"] = None
    funcs = [f for f in funcs if f["ea"] is not None]
    funcs.sort(key=lambda f: f["ea"])
    for k, f in enumerate(funcs):
        # end = 本函数最后一条指令地址 + 它的长度（用下一条指令地址推）
        last = f["insns"][-1][0]
        if k + 1 < len(funcs):
            f["end"] = funcs[k + 1]["ea"]
        else:
            f["end"] = last + 16
        f["lines"] = len(f["insns"])
        # 汇总该函数所有操作数里出现的符号（call/jmp 目标 + 全局引用）
        syms = set()
        for (a, mn, ops) in f["insns"]:
            for s in re.findall(r"[A-Za-z_?$@][\w?$@]*", ops):
                syms.add(s)
        f["syms"] = sorted(syms)
        f["mnems"] = None

    # 建立 name -> ea
    by_name = {}
    for f in funcs:
        by_name.setdefault(f["name"], f["ea"])

    # 解析 .rdata/.data 的 dd 表
    tables = {}
    curtab = None
    for i, line in enumerate(lines):
        m = re.match(r"^([A-Za-z_?$@][\w?$@]*)\s+dd\s+(.+)$", line)
        if m:
            name = m.group(1)
            tabs = tables.setdefault(name, [])
            # 可能是 "offset sub_1000xxxx" 或 "57 dup(?)" 或多值
            rest = m.group(2)
            for part in rest.split(","):
                part = part.strip()
                mm = re.match(r"offset\s+([A-Za-z_?$@][\w?$@]*)", part)
                if mm:
                    tabs.append(mm.group(1))
                else:
                    mm2 = re.match(r"([0-9A-Fa-f]+)h", part)
                    if mm2:
                        tabs.append(int(mm2.group(1), 16))
                    else:
                        tabs.append(part)
        continue
    # 去掉空表
    tables = {k: v for k, v in tables.items() if v}

    out = {
        "funcs": [{k: f[k] for k in ("name", "ea", "end", "lines", "syms")} for f in funcs],
        "by_name": by_name,
        "tables": tables,
        "func_count": len(funcs),
    }
    OUT.write_text(json.dumps(out, ensure_ascii=False), encoding="utf-8")
    print(f"funcs={len(funcs)}  tables={len(tables)}  -> {OUT}")


if __name__ == "__main__":
    main()
