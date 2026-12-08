#!/usr/bin/env python3
"""Iks3DGrp 普查 —— 全模块字符串归属分类（区分 D3DX 内部串 vs 业务串）。"""
from __future__ import annotations
import json, re
from pathlib import Path

R = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory")
ASM = Path(r"D:\ga_remake\reverse\ida_asm\Iks3DGrp.dll.asm")

# 名字 xxx db 'literal',0  /  aXxx db 'literal',0
STR_RE = re.compile(r"^(a[A-Za-z0-9_]*)\s+db\s+'([^']*)'")
STR2_RE = re.compile(r"^(a[A-Za-z0-9_]*)\s+db\s+(\"[^\"]*\")")

lines = ASM.read_text(encoding="utf-8", errors="replace").splitlines()
strings = {}
for ln, l in enumerate(lines):
    m = STR_RE.match(l.strip())
    if m:
        strings[m.group(1)] = m.group(2)
        continue
    m = STR2_RE.match(l.strip())
    if m:
        strings[m.group(1)] = m.group(2)

# D3DX / 图形库内部串特征
D3DX_MARK = ("D3DX", "Direct3D", "GenuineIntel", "AuthenticAMD", "UnknownVendr",
             "d3d8", "d3d9", "DebugSetMute", "PSGP", "PixelShader", "VertexShader",
             "Microsoft", "MMX", "SSE", "3DNow", "Katmai", "ProcessorFeature")
# 游戏资源串特征
GAME_MARK = (".rat", ".tbl", ".t32", ".wav", ".scn", ".pak", ".tan", ".tbm",
             ".idx", ".bmp", ".txb", ".ogg", ".ani", "SCENE_ROOT", "NullFrame",
             "Iks", "GA_", ".dat", ".bin")

def classify(s: str) -> str:
    for m in D3DX_MARK:
        if m in s:
            return "d3dx"
    for m in GAME_MARK:
        if m in s:
            return "game"
    return "other"

cls = {k: classify(v) for k, v in strings.items()}
import collections
print("strings:", len(strings), collections.Counter(cls.values()))
print("\n=== d3dx 归属 ===")
for k, v in strings.items():
    if cls[k] == "d3dx":
        print(f"  {k}: {v[:90]}")
print("\n=== game 归属（前 40）===")
n = 0
for k, v in strings.items():
    if cls[k] == "game":
        print(f"  {k}: {v[:90]}")
        n += 1
        if n > 40:
            break

json.dump({"strings": strings, "class": cls},
          open(R / "_scan3d_strings.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print("\n-> _scan3d_strings.json")
