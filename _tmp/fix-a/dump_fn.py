# -*- coding: utf-8 -*-
"""Extract asm range by function header comment, CRLF-safe."""
import re, sys, io

ASM = r'D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm'

def load():
    with io.open(ASM, 'r', encoding='utf-8', errors='replace') as f:
        return f.read().replace('\r\n', '\n').split('\n')

def dump(addr, maxlines=90):
    lines = load()
    key = '; === '
    pat = '0x%08X:' % addr
    start = None
    for i, ln in enumerate(lines):
        if ln.startswith(pat):
            # walk back to the nearest '; ===' header
            for j in range(i, max(0, i - 400), -1):
                if lines[j].startswith(key):
                    start = j
                    break
            break
    if start is None:
        print('NOT FOUND 0x%08X' % addr)
        return
    print(lines[start])
    for ln in lines[start + 1: start + 1 + maxlines]:
        print(ln)
        if ln.startswith('; ===') and not ln.startswith(lines[start]):
            break

for a in sys.argv[1:]:
    print('\n' + '=' * 78)
    dump(int(a, 16))
