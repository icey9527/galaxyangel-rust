# -*- coding: utf-8 -*-
"""Do map's distinctive methods appear in other mode vtables? Is map a shared base?"""
import pefile, struct

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

TEXT_LO, TEXT_HI = 0x401000, 0x4CF9AF

def ext(vt, cap=200):
    n = 0
    while TEXT_LO <= u32(vt + n * 4) <= TEXT_HI:
        n += 1
    return n

MODES = {
    'adv(0x4D45EC)': 0x4D45EC, 'slg(0x4D415C)': 0x4D415C, 'slg_result(0x4D424C)': 0x4D424C,
    'dialog(0x4D3B94)': 0x4D3B94, 'map(0x4D3DD8)': 0x4D3DD8, 'eyecatch(0x4D3C34)': 0x4D3C34,
    'chaptertitle(0x4D391C)': 0x4D391C, 'title(0x4D431C)': 0x4D431C, 'movie(0x4D3F24)': 0x4D3F24,
    'param(0x4D3FD8)': 0x4D3FD8, 'load/save(0x4D40C8)': 0x4D40C8, 'config(0x4D3AF0)': 0x4D3AF0,
    'appendix(0x4D3810)': 0x4D3810, 'menu(0x4D3E84)': 0x4D3E84, 'gameover(0x4D3CD4)': 0x4D3CD4,
    'base(0x4D387C)': 0x4D387C,
}

vtmap = {}
for nm, vt in MODES.items():
    n = ext(vt)
    vtmap[nm] = [u32(vt + k * 4) for k in range(n)]

MAP_OWN = [0x40EB70, 0x410A30, 0x41AB60, 0x413610, 0x410A90, 0x410AF0,
           0x410BA0, 0x410BC0, 0x40C280]

print("=== which mode vtables contain map's distinctive methods? ===")
for m in MAP_OWN:
    owners = [nm for nm, sig in vtmap.items() if m in sig]
    print("  0x%08X -> %s" % (m, owners))

print()
print("=== slg's distinctive methods (non-base) ===")
SLG_OWN = [0x416600, 0x416760, 0x4170F0, 0x417170, 0x417970, 0x417130, 0x477B70,
           0x416620, 0x417A30, 0x4179D0, 0x418430, 0x417FE0, 0x418090, 0x418570,
           0x4184E0, 0x418140, 0x4181E0, 0x4182D0, 0x418380, 0x4185E0]
for m in SLG_OWN:
    owners = [nm for nm, sig in vtmap.items() if m in sig]
    print("  0x%08X -> %s" % (m, owners))

print()
print("=== slot-by-slot diff map vs slg ===")
mm, ss = vtmap['map(0x4D3DD8)'], vtmap['slg(0x4D415C)']
for k in range(max(len(mm), len(ss))):
    a = mm[k] if k < len(mm) else None
    b = ss[k] if k < len(ss) else None
    mark = 'SAME' if a == b else ('BOTH-BASE' if a in vtmap['base(0x4D387C)'] and b in vtmap['base(0x4D387C)'] else 'DIFF')
    print("  +0x%02X map=%-10s slg=%-10s %s" % (k * 4,
          (hex(a) if a else '-'), (hex(b) if b else '-'), mark))
print()
print("=== vtable slot counts ===")
for nm, sig in vtmap.items():
    print("  %-22s %d slots" % (nm, len(sig)))
