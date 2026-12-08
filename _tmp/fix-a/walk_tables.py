# -*- coding: utf-8 -*-
"""Dump raw dwords 0x4D43D8..0x4D44F0 and identify table boundaries."""
import pefile, struct

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

def s_at(va):
    d = pe.get_data(va - IB, 128)
    e = d.find(b'\0')
    raw = d[:e] if e >= 0 else d
    try:
        return raw.decode('gbk')
    except Exception:
        return raw.decode('latin1', 'replace')

def is_str_ptr(v):
    return 0x00401000 <= v < 0x00500000

print("=== raw walk 0x4D43D8 .. 0x4D44F0 (step 8) ===")
va = 0x4D43D8
i = 0
while va < 0x4D44F0:
    a, b = u32(va), u32(va + 4)
    if a == 0 or not is_str_ptr(a):
        print("  %s [%2d] name=0x%08X <NOT-STR>  val=0x%08X (%d)" % (hex(va), i, a, b, b))
        if a == 0:
            print("       ^^^ NULL terminator -> real table end")
    else:
        print("  %s [%2d] name=0x%08X %-14r val=0x%08X (%d)" % (hex(va), i, a, s_at(a), b, b))
    va += 8
    i += 1

print()
print("=== does the 0x4D4488 string point back into the mode table region? ===")
for va in (0x4D4450, 0x4D4470, 0x4D4478, 0x4D44A8, 0x4D44B0):
    a, b = u32(va), u32(va + 4)
    print("  %s: 0x%08X 0x%08X" % (hex(va), a, b))
