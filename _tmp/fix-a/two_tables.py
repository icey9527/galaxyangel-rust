# -*- coding: utf-8 -*-
"""Prove: table A @0x4D43D8 (mode name->value) vs table B @0x4D4478 (cmd name->cmd id).
The doc's '0x4D4450 command table' is a WINDOW spanning both."""
import pefile, struct

PE = r'D:\ga\GA_chs.exe'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

def s_at(va):
    d = pe.get_data(va - IB, 96)
    e = d.find(b'\0')
    raw = d[:e] if e >= 0 else d
    try:
        return raw.decode('gbk')
    except Exception:
        return raw.decode('latin1', 'replace')

def is_ptr(v):
    return 0x00401000 <= v < 0x00500000

def table(start, maxn=40):
    """walk {char* name; u32 val} step 8 until name ptr invalid (NULL)"""
    rows = []
    for i in range(maxn):
        va = start + i * 8
        nptr, val = u32(va), u32(va + 4)
        rows.append((va, nptr, val))
        if nptr == 0:
            break
        if not is_ptr(nptr):
            break
    return rows

print("### TABLE A @ 0x4D43D8 —— sub_41B240 遍历的就是它（strcmp 名 -> 返回值）")
A = table(0x4D43D8)
for i, (va, nptr, val) in enumerate(A):
    print("  [%2d] 0x%08X  name=0x%08X %-14r value=%d (0x%02X)" % (i, va, nptr, s_at(nptr), val, val))
print("  entries(before terminator) = %d" % (len(A) - 1))

print()
print("### TABLE B @ 0x4D4478 —— sub_41B290 遍历的是它（按 value 反查名）")
B = table(0x4D4478)
for i, (va, nptr, val) in enumerate(B):
    print("  [%2d] 0x%08X  name=0x%08X %-14r value=%d (0x%02X)" % (i, va, nptr, s_at(nptr), val, val))
print("  entries(before terminator) = %d" % (len(B) - 1))

print()
print("### 文档 §6 的『0x4D4450 起始』其实是跨越 A/B 两张表的窗口")
print("  0x4D4450 = TABLE A 的第 [15] 项（menu），不是任何表的起点")
row = [r for r in A if r[0] == 0x4D4450]
print("  实测 0x4D4450 ->", row)
print("  A 的最后一项（哨兵）在 0x%08X" % A[-1][0])
print("  B 的起点           在 0x%08X" % B[0][0])
