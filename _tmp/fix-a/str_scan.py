# -*- coding: utf-8 -*-
"""Collect string refs of map-class methods (vtable 0x4D3DD8) vs slg-class (0x4D415C)."""
import pefile, struct, io, re

PE = r'D:\ga\GA_chs.exe'
ASM = r'D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm'
IB = 0x00400000
pe = pefile.PE(PE, fast_load=True)

def u32(va):
    return struct.unpack('<I', pe.get_data(va - IB, 4))[0]

def s_at(va):
    d = pe.get_data(va - IB, 96)
    e = d.find(b'\0')
    raw = d[:e] if e >= 0 else d
    for enc in ('gbk', 'shift_jis'):
        try:
            t = raw.decode(enc)
            if t and all(31 < ord(c) < 0xFFFD for c in t):
                return t
        except Exception:
            pass
    return raw.decode('latin1', 'replace')

TEXT_LO, TEXT_HI = 0x401000, 0x4CF9AF
R_LO, R_HI = 0x4D0000, 0x4F0000

def vt(v):
    out = []
    for k in range(200):
        t = u32(v + k * 4)
        if not (TEXT_LO <= t <= TEXT_HI):
            break
        out.append(t)
    return out

with io.open(ASM, 'r', encoding='utf-8', errors='replace') as f:
    lines = f.read().replace('\r\n', '\n').split('\n')

addr2i = {}
for i, ln in enumerate(lines):
    m = re.match(r'^0x([0-9A-Fa-f]{8}):', ln)
    if m:
        addr2i[int(m.group(1), 16)] = i

def fn_head(addr):
    """nearest preceding '; ===' header for addr"""
    i = addr2i.get(addr)
    if i is None:
        return None, None
    for j in range(i, max(0, i - 3000), -1):
        if lines[j].startswith('; === '):
            return j, lines[j]
    return None, None

def fn_body(headline_i):
    out = []
    for ln in lines[headline_i + 1:]:
        if ln.startswith('; === '):
            break
        out.append(ln)
    return out

for label, v in (('map 0x4D3DD8', 0x4D3DD8), ('slg 0x4D415C', 0x4D415C)):
    print("=" * 70)
    print("### %s" % label)
    seen = set()
    for m in vt(v):
        hi, hdr = fn_head(m)
        if hi is None:
            print("  0x%08X  <no asm body in export>" % m)
            continue
        keys = set()
        for ln in fn_body(hi):
            mm = re.search(r'push\s+0x(4[de][0-9a-f]{4})\b', ln)
            if mm:
                p = int(mm.group(1), 16)
                if R_LO <= p < R_HI:
                    keys.add(s_at(p))
        if keys:
            print("  0x%08X -> %s" % (m, sorted(k for k in keys if k.strip())))
