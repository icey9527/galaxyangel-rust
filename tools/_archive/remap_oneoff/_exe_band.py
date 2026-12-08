"""按「引用了哪个库的数据/字符串带」给 GA_chs.exe 的 3378 个函数分带，输出连续区段表。"""
import json
import re
import struct
import sys
from collections import Counter, defaultdict

EXE = r"D:\ga\GA_chs_window.exe"
STRDUMP = r"C:\Users\Administrator\AppData\Local\Temp\strs.txt"

data = open(EXE, "rb").read()


def rd(va, n=4):
    if 0x401000 <= va < 0x4D3000 - 0x271:  # .text
        o = 0x1000 + (va - 0x401000)
    elif 0x4D3000 <= va < 0x4D3000 + 0xD94E:
        o = 0xE000 + (va - 0x4D3000)
    elif 0x4E1000 <= va < 0x4E1000 + 0xF314:
        o = 0xE1000 + (va - 0x4E1000)
    elif 0x4F1000 <= va < 0x4F1000 + 0x8E0:
        o = 0xEC000 + (va - 0x4F1000)
    else:
        return None
    return data[o:o + n]


strs = []
for line in open(STRDUMP, encoding="latin1"):
    m = re.match(r"^(0x[0-9a-f]+) (.*)$", line.rstrip("\n"))
    if m:
        strs.append((int(m.group(1), 16), m.group(2)))
strs.sort()
str_va = [s[0] for s in strs]
import bisect


def nearest_string(va, window=0x300):
    i = bisect.bisect_right(str_va, va) - 1
    if i >= 0 and va - str_va[i] <= window:
        return strs[i][0], strs[i][1]
    return None, None


# ---- data bands (float/vector constant pools) ----
BANDS = [
    ("d3dx.float", 0x4D7100, 0x4D7400),
    ("d3dx.sse", 0x4D76D0, 0x4D77F0),
    ("d3dx.ssecode", 0x4D9000, 0x4D9130),
    ("d3dx.imgcode", 0x4D9F00, 0x4DA600),  # idct/dequant tables etc (jpeg)
]
# ---- string keyword rules ----
RULES = [
    ("libjpeg", ["jpeg", "jfif", "huffman", "quantiz", "soi", "sos", "sof", "dct",
                 "idct", "app14", "app0", "adobe", "xms", "ems handle", "thomas g. lane",
                 "dnl", "ccir601", "dac ", "dqt", "dht", "bogus"]),
    ("libpng", ["png", "ihdr", "idat", "plte", "trns", "gama", "srgb", "idat chunk",
                "chunk", "rowbytes", "read_data_fn", "write_data_fn", "interlace"]),
    ("zlib", ["zlib", "inflate", "deflate", "need dictionary", "compression method",
              "window size", "data check", "header check", "block type", "distance tree",
              "length code", "adler", "deflate", "version error"]),
    ("d3dx", ["d3dxpsgp", "disablemmx", "authenticamd", "genuineintel", "direct3d",
              "d3d8.dll", "d3d8d.dll", "debugsetmute", "unknownvendr"]),
]


def classify_text(t):
    tl = t.lower()
    for lib, kws in RULES:
        for k in kws:
            if k in tl:
                return lib
    return None


funcs = json.load(open(r"D:\ga_remake\tools\remap\verify\_exe_funcs.json"))
funcs.sort(key=lambda f: f["ea"])

rows = []
for f in funcs:
    votes = Counter()
    for ea, mn, v in f["refs"]:
        hit = None
        for name, lo, hi in BANDS:
            if lo <= v < hi:
                hit = name.split(".")[0]
                break
        if hit is None and (0x4D3000 <= v < 0x4F2000):
            _, txt = nearest_string(v)
            if txt:
                hit = classify_text(txt)
        if hit:
            votes[hit] += 1
    lib = votes.most_common(1)[0][0] if votes else None
    rows.append((f["ea"], f["size"], f["name"], lib, dict(votes)))

# contiguous runs of same label
segs = []
for ea, size, name, lib, votes in rows:
    end = ea + size
    if segs and segs[-1]["lib"] == lib and ea - segs[-1]["end"] <= 0x400:
        segs[-1]["end"] = end
        segs[-1]["n"] += 1
        segs[-1]["names"].append(name)
    else:
        segs.append(dict(lib=lib, start=ea, end=end, n=1, names=[name], votes=votes))

print(f'{"lib":10s} {"start":10s} {"end":10s}   n  names-samples')
for s in segs:
    print(f'{str(s["lib"]):10s} {s["start"]:#010x} {s["end"]:#010x} {s["n"]:4d}  '
          f'{",".join(s["names"][:3])}{"..." if s["n"]>3 else ""}')
json.dump(dict(segs=segs, rows=[[a, s, n, l] for a, s, n, l, v in rows]),
          open(r"D:\ga_remake\tools\remap\verify\_exe_bands.json", "w"), indent=1)
