# -*- coding: utf-8 -*-
"""Definitive: 17 valid values -> how many DISTINCT ctor functions / sizes?"""
import io, re, pefile, struct

PE = r'D:\ga\GA_chs.exe'
ASM = r'D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(v):
    return struct.unpack('<I', pe.get_data(v - IB, 4))[0]

def s_at(v):
    d = pe.get_data(v - IB, 64)
    e = d.find(b'\0')
    try:
        return d[:e].decode('gbk')
    except Exception:
        return d[:e].decode('latin1', 'replace')

JT = [u32(0x4061BC + i * 4) for i in range(19)]

with io.open(ASM, 'r', encoding='utf-8', errors='replace') as f:
    lines = f.read().replace('\r\n', '\n').split('\n')
addr2i = {}
for i, ln in enumerate(lines):
    m = re.match(r'^0x([0-9A-Fa-f]{8}):', ln)
    if m:
        addr2i[int(m.group(1), 16)] = i

def case_alloc_ctor(tgt, n=26):
    """walk from jt target, find push <size> then the FIRST call to a ctor (>=0x400000, not CRlf/alloc)"""
    i = addr2i.get(tgt)
    if i is None:
        return None, None
    sz = ct = None
    for ln in lines[i:i + n]:
        m = re.search(r'push\s+(0x[0-9a-f]+)\s*$', ln)
        if m and sz is None:
            v = int(m.group(1), 16)
            if v > 0x100:
                sz = v
        m = re.search(r'call\s+0x([0-9a-f]{6,8})\s*$', ln)
        if m:
            a = int(m.group(1), 16)
            if a in (0x403140,):          # operator new
                continue
            if ct is None:
                ct = a
    return sz, ct

names = [s_at(u32(0x4D43D8 + i * 8)) for i in range(19)]
vals = [u32(0x4D43D8 + i * 8 + 4) for i in range(19)]

print("%-3s %-14s %-6s %-6s %-10s %-8s %s" % ('idx', 'name', 'value', 'case', 'jt', 'size', 'ctor'))
rows = []
for i, (nm, v) in enumerate(zip(names, vals)):
    if v == 0:
        print("    %-14s %-6d  SENTINEL" % (repr(nm), v))
        continue
    c = v - 1
    if c < 0 or c > 0x11:
        print("%-3d %-14s %-6d %-6d 0x406192  %-8s %s" % (i, nm, v, c, '-', 'ERROR 0xF11F0002 (default)'))
        continue
    t = JT[c]
    if t == 0x40617D:
        print("%-3d %-14s %-6d %-6d 0x%08X %-8s %s" % (i, nm, v, c, t, '-', 'ERROR 0xF11F0001'))
        rows.append((nm, v, c, t, None, None))
        continue
    sz, ct = case_alloc_ctor(t)
    print("%-3d %-14s %-6d %-6d 0x%08X %-8s %s" % (i, nm, v, c, t,
          (str(sz) if sz else '-'), ('0x%08X' % ct if ct else '-')))
    rows.append((nm, v, c, t, sz, ct))

real = [r for r in rows if r[4] is not None]
print()
print("valid values entering a REAL ctor :", len(real))
bysize = {}
byctor = {}
for nm, v, c, t, sz, ct in real:
    bysize.setdefault(sz, []).append((nm, v))
    if ct:
        byctor.setdefault(ct, []).append((nm, v))
print()
print("=== grouped by alloc size ===")
for sz, ns in sorted(bysize.items()):
    print("  %6d B : %s" % (sz, ns))
print()
print("=== grouped by ctor function ===")
for ct, ns in sorted(byctor.items()):
    print("  0x%08X : %s" % (ct, ns))
print()
print("DISTINCT ctor functions =", len(byctor))
print("DISTINCT alloc sizes    =", len(bysize))
print()
print("=> 17 valid values 减 重复 ctor：")
dup = sum(len(ns) - 1 for ns in byctor.values())
print("   17 - %d duplicates = %d distinct mode classes" % (dup, 17 - dup))
