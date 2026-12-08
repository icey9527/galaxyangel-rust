#!/usr/bin/env python3
"""定位 zlib / libpng 的静态库代码范围。"""
import json, re
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ASM = Path(r"D:\ga_remake\reverse\ida_asm\Iks3DGrp.dll.asm")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
by_name = {f["old_name"]: f for f in funcs}
lines = ASM.read_text(encoding="utf-8", errors="replace").splitlines()

PROC = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+proc\s+near")
ENDP = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+endp")

# 找引用 zlib/png 字符串的函数（通过 aXxx 符号），再回溯 proc
MARK = ("aZlibVersionErr", "aZlibMemoryErro", "aUnknownZlibErr",
        "aIncompatibleLi", "aWidthTooLargeF", "aPngDoDitherRet")

cur = None
owner = {}
for i, l in enumerate(lines):
    m = PROC.match(l)
    if m:
        cur = m.group(1)
        continue
    if ENDP.match(l):
        cur = None
        continue
    if cur is None:
        continue
    for mk in MARK:
        if mk in l:
            owner.setdefault(mk, set()).add(cur)

print("=== zlib/png 错误串的宿主函数 ===")
for k, v in owner.items():
    for nm in v:
        f = by_name.get(nm)
        print(f"  {k:20s} <- {nm}  ea={f['ea']:#x} size={f['size']}" if f else f"  {k} <- {nm}")

# 找更多 png_/inflate_ 内部符号：在 asm 里 proc 名含这些
print("\n=== proc 名含 png/zlib/inflate/deflate 的 ===")
for l in lines:
    m = PROC.match(l)
    if m and re.search(r"png|zlib|inflate|deflate|adler|crc32", m.group(1), re.I):
        print("  ", m.group(1))
