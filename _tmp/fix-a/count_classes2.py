# -*- coding: utf-8 -*-
"""Correct extraction: bound each case body by the NEXT jt target / fallthrough label.

Handles:
  - case 0 (adv)  & case 10 (new)  share body via jmp -> LABEL at 0x405E3C
  - case 11 (load) & case 12 (save) share body via jmp -> LABEL at 0x405F1C
"""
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
JT_ADDR = [0x4061BC + i * 4 for i in range(19)]

with io.open(ASM, 'r', encoding='utf-8', errors='replace') as f:
    lines = f.read().replace('\r\n', '\n').split('\n')

addr_of = []          # index -> addr
addr2i = {}
for i, ln in enumerate(lines):
    m = re.match(r'^0x([0-9A-Fa-f]{8}):', ln)
    if m:
        a = int(m.group(1), 16)
        addr_of.append(a)
        addr2i[a] = i
    else:
        addr_of.append(None)

def body(start, stop_set, maxn=80):
    """instructions from start until an address in stop_set or the jmp-to-shared-label"""
    i = addr2i[start]
    out = []
    for j in range(i, i + maxn):
        out.append(lines[j])
        nx = addr_of[j + 1] if j + 1 < len(addr_of) else None
        if nx in stop_set:
            break
    return out

# Every jt target and the shared-label targets used by `jmp 0x405e3c` / `jmp 0x405f1c`
STOPS = set(JT) | set(JT_ADDR) | {0x405E3C, 0x405F1C, 0x405F90, 0x405F92}

names = [s_at(u32(0x4D43D8 + i * 8)) for i in range(19)]
vals = [u32(0x4D43D8 + i * 8 + 4) for i in range(19)]

print("%-3s %-14s %-5s %-5s %-11s %-7s %-11s %s" % ('i', 'name', 'value', 'case', 'jt', 'size', 'ctor', 'note'))
res = []
for i, (nm, v) in enumerate(zip(names, vals)):
    if v == 0:
        print("%-3d %-14r %-5d  -- sentinel" % (i, nm, v))
        continue
    c = v - 1
    if c < 0 or c > 0x11:
        print("%-3d %-14s %-5d %-5d 0x406192  %-7s %-11s %s" % (i, nm, v, c, '-', '-', 'DEFAULT -> 0xF11F0002'))
        res.append((nm, v, c, 0x406192, None, None))
        continue
    t = JT[c]
    b = body(t, STOPS)
    sz = None
    ct = None
    jmp_shared = None
    for ln in b:
        if sz is None:
            m = re.search(r'push\s+(0x[0-9a-f]+)\s*$', ln)
            if m:
                x = int(m.group(1), 16)
                if x > 0x100:
                    sz = x
        if ct is None:
            m = re.search(r'call\s+0x([0-9a-f]{6,8})\s*$', ln)
            if m and int(m.group(1), 16) != 0x403140:
                ct = int(m.group(1), 16)
        if jmp_shared is None:
            m = re.search(r'jmp\s+0x(405e3c|405f1c)\s*$', ln)
            if m:
                jmp_shared = '->0x' + m.group(1).upper()
        if sz and ct:
            break
    note = ''
    if t == 0x40617D:
        note = 'ERROR 0xF11F0001'
    elif jmp_shared:
        note = 'shared body ' + jmp_shared
    print("%-3d %-14s %-5d %-5d 0x%08X %-7s %-11s %s" % (i, nm, v, c, t,
          (str(sz) if sz else '-'), ('0x%08X' % ct if ct else '-'), note))
    res.append((nm, v, c, t, sz, ct))

print()
real = [r for r in res if r[4] is not None and r[3] != 0x40617D]
print("=== valid mode entries that allocate + construct ===")
for nm, v, c, t, sz, ct in real:
    print("  %-14s value=%-3d case=%-3d size=%-7d ctor=0x%08X" % (nm, v, c, sz, ct))
print("count =", len(real))
print()
print("=== does 'slg' occupy case 0 AND case 1? ===")
for nm, v, c, t, sz, ct in res:
    if nm in ('adv', 'slg', 'new'):
        print("  %-6s value=%-3d case=%-3d jt=0x%08X size=%-7s ctor=%s"
              % (nm, v, c, t, sz, ('0x%08X' % ct if ct else '-')))
