# -*- coding: utf-8 -*-
"""Read GA_chs.exe data: jump table 0x4061BC, name table 0x4D43D8, vtables."""
import pefile, struct, sys

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

def s_at(va):
    d = pe.get_data(va - IB, 256)
    e = d.find(b'\0')
    raw = d[:e] if e >= 0 else d
    for enc in ('gbk', 'shift_jis', 'latin1'):
        try:
            return raw.decode(enc)
        except Exception:
            pass
    return raw.decode('latin1', 'replace')

code_lo, code_hi = 0x401000, 0x4D0000
rdata_lo, rdata_hi = 0x4D0000, 0x4E2000

print("=== jump table @ 0x4061BC (jmp [eax*4+0x4061bc]) ===")
for i in range(19):
    va = 0x4061BC + i * 4
    t = u32(va)
    kind = 'CODE' if code_lo <= t < code_hi else ('??%s' % hex(t))
    print("  [%2d] %s -> 0x%08X  %s" % (i, hex(va), t, kind))

print()
print("=== name table @ 0x4D43D8 (step 8, sentinel empty string) ===")
for i in range(22):
    va = 0x4D43D8 + i * 8
    sptr = u32(va)
    val = u32(va + 4)
    if not (0x00401000 <= sptr < 0x00500000):
        print("  [%2d] %s  sptr=0x%08X  (not a string ptr) val=%d" % (i, hex(va), sptr, val))
        continue
    s = s_at(sptr)
    print("  [%2d] %s  sptr=0x%08X  %-14r val=%d (case=%d)  jt->0x%08X" % (
        i, hex(va), sptr, s, val, val - 1, u32(0x4061BC + (val - 1) * 4) if 0 <= val - 1 < 19 else 0))

print()
print("=== vtables: map 0x4D3DD8 / slg 0x4D415C / slg2 0x4D387C ===")
for vt in (0x4D3DD8, 0x4D415C, 0x4D387C):
    print("  vtable 0x%08X:" % vt)
    for k in range(12):
        p = u32(vt + k * 4)
        print("    +0x%02X  %s -> 0x%08X %s" % (k * 4, hex(vt + k * 4), p,
              'CODE' if code_lo <= p < code_hi else 'NOT-CODE'))
