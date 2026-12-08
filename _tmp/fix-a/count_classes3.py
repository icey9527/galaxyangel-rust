# -*- coding: utf-8 -*-
"""Case extraction v3: alloc signature = `push <imm>` IMMEDIATELY followed by `call 0x403140`."""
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

addr_of = []
addr2i = {}
for i, ln in enumerate(lines):
    m = re.match(r'^0x([0-9A-Fa-f]{8}):', ln)
    if m:
        a = int(m.group(1), 16)
        addr_of.append(a)
        addr2i[a] = i
    else:
        addr_of.append(None)

CASE_STARTS = set(JT)

def case_body(start, maxn=60):
    """from jt target, stop when the NEXT instruction address is another case start"""
    i = addr2i[start]
    out = []
    for j in range(i, min(i + maxn, len(lines))):
        out.append(lines[j])
        jn = j + 1
        if jn < len(addr_of) and addr_of[jn] in CASE_STARTS:
            break
        if re.search(r'jmp\s+0x405f92\s*$', lines[j]):   # converged tail
            break
    return out

names = [s_at(u32(0x4D43D8 + i * 8)) for i in range(19)]
vals = [u32(0x4D43D8 + i * 8 + 4) for i in range(19)]

rows = []
for i, (nm, v) in enumerate(zip(names, vals)):
    if v == 0:
        continue
    c = v - 1
    if c < 0 or c > 0x11:
        rows.append((nm, v, c, 0x406192, None, None, 'DEFAULT -> 0xF11F0002'))
        continue
    t = JT[c]
    if t == 0x40617D:
        rows.append((nm, v, c, t, None, None, 'case17 -> 0xF11F0001'))
        continue
    b = case_body(t)
    sz = ct = shared = None
    for k, ln in enumerate(b):
        if sz is None:
            m = re.match(r'^0x[0-9A-Fa-f]+: push\s+(0x[0-9a-fA-F]+)\s*$', ln)
            if m:
                nxt = b[k + 1] if k + 1 < len(b) else ''
                if re.search(r'call\s+0x403140\s*$', nxt):
                    sz = int(m.group(1), 16)
        if ct is None:
            m = re.search(r'call\s+0x([0-9a-f]{6,8})\s*$', ln)
            if m and int(m.group(1), 16) != 0x403140:
                ct = int(m.group(1), 16)
        if shared is None:
            m = re.search(r'jmp\s+0x(405e3c|405f1c)\s*$', ln)
            if m:
                shared = '0x' + m.group(1).upper()
        if sz and ct:
            break
    rows.append((nm, v, c, t, sz, ct, ('shared ' + shared) if shared else ''))

print("%-3s %-14s %-5s %-5s %-11s %-8s %-11s %s" % ('#', 'name', 'value', 'case', 'jt', 'size', 'ctor', 'note'))
for nm, v, c, t, sz, ct, note in rows:
    print("%-3s %-14s %-5d %-5d 0x%08X %-8s %-11s %s"
          % ([x[0] for x in rows].index(nm), nm, v, c, t,
             (str(sz) if sz else '-'), ('0x%08X' % ct if ct else '-'), note))

print()
real = [r for r in rows if r[4] is not None]
print("=== 分配了对象且调用构造器的模式项：%d 个 ===" % len(real))
for nm, v, c, t, sz, ct, note in real:
    print("  %-14s value=%-3d case=%-3d size=%-7d (%6d B) ctor=%s"
          % (nm, v, c, sz, sz, ('0x%08X' % ct if ct else '见 shared 尾部')))

print()
bysize = {}
byctor = {}
for nm, v, c, t, sz, ct, note in real:
    bysize.setdefault(sz, []).append(nm)
    if ct:
        byctor.setdefault(ct, []).append(nm)
print("=== 按对象大小分组 ===")
for sz, ns in sorted(bysize.items()):
    print("  %6d B (0x%X) : %s" % (sz, sz, ns))
print()
print("=== 按构造器函数分组 ===")
for ct, ns in sorted(byctor.items()):
    print("  0x%08X : %s" % (ct, ns))
print()
print("DISTINCT 构造器函数数 =", len(byctor), "(adv/new 与 load/save 的尾部共享需另算)")
