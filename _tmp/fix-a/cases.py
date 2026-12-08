# -*- coding: utf-8 -*-
"""Extract sub_405C70 switch: case -> {size, ctor} from asm text."""
import io, re

ASM = r'D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm'
V = r'D:\ga_remake\_tmp\fix-a\read_tables_dump.txt'

with io.open(ASM, 'r', encoding='utf-8', errors='replace') as f:
    raw = f.read().replace('\r\n', '\n')
lines = raw.split('\n')

# collect jt targets from read_tables output is not available here; hardcode from pefile read
JT = [0x405D12, 0x405D2D, 0x405D58, 0x405D80, 0x405DAB, 0x405DD6, 0x405DFE,
      0x405E51, 0x405E79, 0x405EA4, 0x405E26, 0x405EF4, 0x405F09, 0x405F2A,
      0x405ECC, 0x405F4E, 0x405F6F, 0x40617D]

NAMES = ['adv', 'slg', 'slg_result', 'dialog', 'map', 'eyecatch', 'chaptertitle',
         'title', 'movie', 'param', 'new', 'load', 'save', 'config', 'appendix',
         'menu', 'gameover', 'ending']

# index line -> text
addr2i = {}
for i, ln in enumerate(lines):
    m = re.match(r'^0x([0-9A-Fa-f]{8}):', ln)
    if m:
        addr2i[int(m.group(1), 16)] = i

def window(start, n=14):
    i = addr2i.get(start)
    if i is None:
        return ['<missing 0x%08X>' % start]
    return lines[i:i + n]

print("%-3s %-14s %-10s %-12s %-14s %s" % ('case', 'name', 'jt target', 'alloc size', 'ctor call', 'note'))
for c, tgt in enumerate(JT):
    w = window(tgt)
    sz = ct = note = ''
    for ln in w:
        m = re.search(r'push\s+(0x[0-9a-f]+)', ln)
        if m and not sz:
            sz = int(m.group(1), 16)
        m = re.search(r'call\s+0x([0-9a-f]{6,8})', ln)
        if m:
            a = int(m.group(1), 16)
            if a == 0x403140:
                continue
            if ct == '':
                ct = '0x%08X' % a
    if tgt == 0x40617D:
        note = 'ERROR EXIT (0xF11F0001)'
    print("%-4d %-14s 0x%08X   %-12s %-14s %s" % (c, NAMES[c], tgt,
          (str(sz) if sz else '-'), (ct or '-'), note))

print()
print("=== raw window of case 17 target 0x0040617D (interior of sub_405C70) ===")
for ln in window(0x40617D, 10):
    print(ln)
print()
print("=== raw window of case 16 target 0x00405F6F (gameover) ===")
for ln in window(0x405F6F, 12):
    print(ln)
