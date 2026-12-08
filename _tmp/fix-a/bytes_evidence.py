# -*- coding: utf-8 -*-
"""Extract exact machine-code bytes at key evidence addresses."""
import pefile

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def b(va, n):
    return pe.get_data(va - IB, n)

POINTS = [
    (0x405D01, 13, 'dec eax / cmp eax,0x11 / ja / jmp [eax*4+0x4061BC]  <- switch dispatch'),
    (0x40617D, 21, 'case 17 (value 18) body = ERROR EXIT 0xF11F0001 (also jt target)'),
    (0x406192, 21, 'default (value>=19) = ERROR EXIT 0xF11F0002'),
    (0x40E9C0, 12, 'map ctor prologue'),
    (0x40E9CB, 10, 'map ctor: mov [edx],0x4D387C  (base vptr)'),
    (0x40E9E9, 10, 'map ctor: mov [edx],0x4D3DD8  (MAP vptr)  <- real map vtable'),
    (0x4164F5, 10, 'slg ctor: mov [esi],0x4D387C  (base vptr)'),
    (0x4165DB, 10, 'slg ctor: mov [esi],0x4D415C  (SLG vptr)'),
    (0x405DAB, 8, 'factory case 4 (value 5 = map): push 0x1370 = 4976 B'),
    (0x405DCC, 5, 'factory case 4: call 0x40E9C0'),
    (0x405D2D, 8, 'factory case 1 (value 2 = slg): push 0x3ACC = 15052 B'),
    (0x405D4E, 5, 'factory case 1: call 0x4164D0'),
    (0x4054FE, 5, 'call 0x41B240 = mode-name -> mode-value lookup'),
    (0x40550E, 8, 'default mode value = 8 (title) when name unknown'),
]

print("%-12s %-46s %s" % ('ADDR', 'BYTES', 'MEANING'))
for va, n, meaning in POINTS:
    raw = b(va, n)
    print("0x%08X %-46s %s" % (va, ' '.join('%02X' % x for x in raw), meaning))

print()
print("=== mode name table entries 16..19 (0x4D4458..0x4D4470), step 8 ===")
import struct
def u32(v):
    return struct.unpack('<I', pe.get_data(v - IB, 4))[0]
for va in range(0x4D4458, 0x4D4478, 8):
    print("  0x%08X  raw=%s  name_ptr=0x%08X value=%d"
          % (va, ' '.join('%02X' % x for x in b(va, 8)), u32(va), u32(va + 4)))
