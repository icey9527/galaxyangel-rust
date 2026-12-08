# -*- coding: utf-8 -*-
"""Fast scan of GA Dat containers for mode-name tokens (FINDEX/pak)."""
import os, sys

DIRS = [r'D:\ga\Dat', r'D:\ga']
TOKENS = [b'ending', b'gameover', b'chaptertitle', b'go_next', b'go_title']
MAX = 40 * 1024 * 1024

def scan(path):
    try:
        sz = os.path.getsize(path)
        if sz > MAX:
            return {}
        with open(path, 'rb') as f:
            d = f.read()
    except Exception:
        return {}
    hits = {}
    for t in TOKENS:
        if t in d:
            hits[t] = d.count(t)
    return hits

found = {}
for base in DIRS:
    if not os.path.isdir(base):
        continue
    for root, _, files in os.walk(base):
        for fn in files:
            p = os.path.join(root, fn)
            h = scan(p)
            if h:
                found[p] = h

for p, h in sorted(found.items()):
    print(p, {k.decode(): v for k, v in h.items()})
print("files with hits:", len(found))
