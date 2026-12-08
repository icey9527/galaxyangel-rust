# -*- coding: utf-8 -*-
"""Verify vtable extents/boundaries and read nearby constants."""
import pefile, struct

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

TEXT_LO, TEXT_HI = 0x401000, 0x4CF9AF

def ext(vt):
    n = 0
    while TEXT_LO <= u32(vt + n * 4) <= TEXT_HI:
        n += 1
    return n

for nm, vt in (('base 0x4D387C', 0x4D387C), ('map 0x4D3DD8', 0x4D3DD8),
               ('slg 0x4D415C', 0x4D415C)):
    n = ext(vt)
    nxt = u32(vt + n * 4)
    prev = u32(vt - 4)
    print("%-14s slots=%2d  [%s..%s]  prev dword(0x%08X)=0x%08X  next dword(0x%08X)=0x%08X %s"
          % (nm, n, hex(vt), hex(vt + n * 4 - 4), vt - 4, prev, vt + n * 4, nxt,
             'CODE' if TEXT_LO <= nxt <= TEXT_HI else 'not-code -> real boundary'))

print()
print("float @0x4D3778 :", struct.unpack('<f', pe.get_data(0x4D3778 - IB, 4))[0])
print("u32   @0x4D3778 : 0x%08X" % u32(0x4D3778))
print()
# jump table extent
print("jump table 0x4061BC..:")
for i in range(22):
    v = u32(0x4061BC + i * 4)
    print("   idx %2d @0x%08X -> 0x%08X %s" % (i, 0x4061BC + i * 4, v,
          'CODE' if TEXT_LO <= v <= TEXT_HI else 'NOT-CODE'))
