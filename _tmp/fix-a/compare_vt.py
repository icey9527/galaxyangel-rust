# -*- coding: utf-8 -*-
"""Compare map (0x4D3DD8) vs slg (0x4D415C) vtables; find their extent."""
import pefile, struct

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

TEXT_LO, TEXT_HI = 0x401000, 0x4CF9AF

def vt_len(vt, maxslots=200):
    n = 0
    for k in range(maxslots):
        v = u32(vt + k * 4)
        if not (TEXT_LO <= v <= TEXT_HI):
            break
        n += 1
    return n

for name, vt in (('base/CScene 0x4D387C', 0x4D387C),
                 ('map       0x4D3DD8', 0x4D3DD8),
                 ('slg       0x4D415C', 0x4D415C)):
    n = vt_len(vt)
    print("=== %s : %d slots (0x%X bytes) ===" % (name, n, n * 4))
    for k in range(n):
        v = u32(vt + k * 4)
        print("   +0x%02X  0x%08X" % (k * 4, v))
    print()

# overlap: do map and slg share any method addresses?
mapm = [u32(0x4D3DD8 + k * 4) for k in range(vt_len(0x4D3DD8))]
slgm = [u32(0x4D415C + k * 4) for k in range(vt_len(0x4D415C))]
base = [u32(0x4D387C + k * 4) for k in range(vt_len(0x4D387C))]
print("map slots     :", len(mapm))
print("slg slots     :", len(slgm))
print("base slots    :", len(base))
print("map ∩ slg shared method addrs :", [hex(v) for v in sorted(set(mapm) & set(slgm))])
print("map ∩ base                    :", [hex(v) for v in sorted(set(mapm) & set(base))])
print("slg ∩ base                    :", [hex(v) for v in sorted(set(slgm) & set(base))])
print("identical vtable? ", mapm == slgm)
