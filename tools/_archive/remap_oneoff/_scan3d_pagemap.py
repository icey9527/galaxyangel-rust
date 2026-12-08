#!/usr/bin/env python3
"""完整页映射：0x10020000..0x10050000，标注证据/业务锚点/无信息。"""
import json, collections
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ops = json.loads((R / "_scan3d_ops.json").read_text(encoding="utf-8"))
d = json.loads((R / "_scan3d_d3dx_set.json").read_text(encoding="utf-8"))
funcs = ops["funcs"]
reasons = {int(k, 16) for k in d["reasons"]}
GAME_STR = ("SCENE_ROOT", "NullFrame", "IksBase.dll", "Iks3DGrp.dll")

tot = collections.Counter(); ev = collections.Counter(); ba = collections.Counter()
for f in funcs:
    pg = f["ea"] >> 12
    tot[pg] += 1
    if f["ea"] in reasons: ev[pg] += 1
    if f["old_name"].startswith("?") or f["old_name"].startswith("??") \
       or any(s in GAME_STR for s in f["string_refs"]):
        ba[pg] += 1

for pg in range(0x10020000 >> 12, 0x10050000 >> 12):
    if tot[pg] == 0:
        print(f"{pg<<12:#010x}    -    -    -   (空页/无函数)")
        continue
    state = "PURE-D3DX" if (ev[pg] and not ba[pg]) else ("BIZ" if ba[pg] else "UNKNOWN")
    print(f"{pg<<12:#010x} {tot[pg]:4d} {ev[pg]:4d} {ba[pg]:4d}   {state}")
