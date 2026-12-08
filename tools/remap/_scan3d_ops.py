#!/usr/bin/env python3
"""Iks3DGrp 库代码普查 —— 逐函数操作数抽取（只要操作数，不要注释）。

IDA .asm 行格式：
   `                call    sub_10001150    ; Call Procedure`
即 `<tab/空格><mnemonic><操作数>  ; 注释`，**没有地址列**。
所以这里的函数 EA 来自 functions.master.json 的 old_name/ea 映射，
函数体按 `proc near` / `endp` 切分。
"""
from __future__ import annotations
import json, re, collections
from pathlib import Path

ROOT = Path(r"D:\ga_remake")
ASM = ROOT / "reverse" / "ida_asm" / "Iks3DGrp.dll.asm"
MASTER = ROOT / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
OUT = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_ops.json"

PROC_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+proc\s+near")
ENDP_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+endp")
# 指令行：行首必须是空白 + (可选地址列) + 助记符
INSN_RE = re.compile(r"^\s+(?:([0-9A-F]{8})\s+)?([a-z][a-z0-9]{1,7})\b\s*(.*)$")
SYM_RE = re.compile(r"[A-Za-z_?$@][\w?$@]*")
IMM_RE = re.compile(r"\b([0-9A-Fa-f]{5,8})h\b")


def main() -> None:
    lines = ASM.read_text(encoding="utf-8", errors="replace").splitlines()

    body: dict[str, dict] = {}
    cur = None
    for ln, raw in enumerate(lines):
        line = raw.rstrip()
        m = PROC_RE.match(line)
        if m:
            cur = {"name": m.group(1), "line": ln, "code": [], "callees": set(), "globals": set(), "imms": []}
            body[cur["name"]] = cur
            continue
        if ENDP_RE.match(line):
            cur = None
            continue
        if cur is None:
            continue
        # 去掉注释（IDA 用 ; 起始）
        code = line.split(";", 1)[0].rstrip()
        if not code.strip():
            continue
        if re.match(r"^\s*(loc_|align|db |dw |dd |public |extrn |assume |endp)", code):
            continue
        m = INSN_RE.match(code)
        if not m:
            continue
        mnem = m.group(2)
        ops = m.group(3)
        cur["code"].append((mnem, ops))
        if mnem in ("call", "jmp"):
            for s in SYM_RE.findall(ops):
                if s.startswith(("sub_", "loc_", "nullsub_", "?", "_")):
                    cur["callees"].add(s)
            else:
                pass
        for s in SYM_RE.findall(ops):
            if re.match(r"^(dword|off|byte|word|unk|stru|flt|dbl|a[A-Z])_?[0-9A-Fa-f]{8}$", s) or \
               re.match(r"^(dword|off|byte|word|unk|stru)_[0-9A-F]{8}$", s):
                cur["globals"].add(s)
        for im in IMM_RE.findall(ops):
            try:
                cur["imms"].append(int(im, 16))
            except ValueError:
                pass

    # 与 master.json 对齐（old_name 即 proc 名）
    master = json.loads(MASTER.read_text(encoding="utf-8"))
    funcs = master["modules"]["Iks3DGrp"]["functions"]

    out_funcs = []
    for f in funcs:
        nm = f["old_name"]
        b = body.get(nm)
        out_funcs.append({
            "ea": f["ea_int"], "ea_hex": f["ea"], "end": f["end"], "size": f["size"],
            "old_name": nm, "kind": f["kind"], "is_lib_ida": f["is_lib_ida"],
            "vtable": f["vtable"], "apis": f["apis"], "string_refs": f["string_refs"],
            "in_asm": b is not None,
            "n_insn": len(b["code"]) if b else 0,
            "callees": sorted(b["callees"]) if b else [],
            "globals": sorted(b["globals"]) if b else [],
            "imms": b["imms"][:40] if b else [],
        })

    # 全局引用计数
    gcnt = collections.Counter()
    for b in body.values():
        for g in b["globals"]:
            gcnt[g] += 1

    out = {
        "funcs": out_funcs,
        "global_refcount": dict(gcnt.most_common()),
        "asm_proc_count": len(body),
    }
    OUT.write_text(json.dumps(out, ensure_ascii=False), encoding="utf-8")
    print(f"master funcs={len(funcs)}  asm-matched={sum(1 for x in out_funcs if x['in_asm'])}")
    print(f"-> {OUT}")
    print("\ntop globals:")
    for g, c in gcnt.most_common(40):
        print(f"  {c:4d}  {g}")


if __name__ == "__main__":
    main()
