"""快速定位 Iks3DGrp 的 libjpeg 区间（不扫全 rdata，只按字符串聚簇）。"""
import struct
from pathlib import Path

import pefile

R = Path(r"D:\ga_remake")
DLL = Path(r"D:\ga\Iks3DGrp.dll")

MARKS = [b"Bogus message code", b"Wrong JPEG library version",
         b"JFIF APP0 marker", b"Adobe APP14 marker",
         b"ALIGN_TYPE is wrong", b"MAX_ALLOC_CHUNK is wrong",
         b"JDIMENSION", b"jpeg_", b"JPEG"]

pe = pefile.PE(str(DLL), fast_load=True)
base = pe.OPTIONAL_HEADER.ImageBase
print("imagebase: 0x%08X" % base)

# 1) 字符串位置
locs = {}
for s in pe.sections:
    d = s.get_data()
    va = base + s.VirtualAddress
    for m in MARKS:
        i = d.find(m)
        while i >= 0:
            locs.setdefault(m, []).append(va + i)
            i = d.find(m, i + 1)

print("\n=== libjpeg 字符串 ===")
allv = []
for m in MARKS:
    vs = locs.get(m, [])
    if vs:
        print("  %-28s %s" % (m.decode(errors="replace")[:28],
                              [hex(x) for x in vs[:4]]))
        allv += vs
if not allv:
    print("  无")
    raise SystemExit

allv.sort()
print("\n字符串跨度 0x%08X .. 0x%08X" % (allv[0], allv[-1]))

# 2) 找 jerror 消息表：连续 dword 都落在字符串区
lo_s, hi_s = allv[0], allv[-1]
for s in pe.sections:
    if s.Name.rstrip(b"\x00").decode() != ".rdata":
        continue
    d = s.get_data()
    rva = base + s.VirtualAddress
    n = len(d) // 4
    vals = struct.unpack_from("<%dI" % n, d, 0)
    best = None
    i = 0
    while i < n:
        if lo_s - 0x400 <= vals[i] <= hi_s + 0x400:
            j = i
            while j < n and lo_s - 0x400 <= vals[j] <= hi_s + 0x400:
                j += 1
            if j - i >= 8:
                print("  疑似消息表 0x%08X  %d 槽" % (rva + i * 4, j - i))
                best = (rva + i * 4, j - i)
            i = j
        else:
            i += 1

# 3) 引用这些字符串的代码位置（.text 里 imm32 = 字符串 VA）
text = None
for s in pe.sections:
    if s.Name.rstrip(b"\x00").decode() == ".text":
        text = s
        break
td = text.get_data()
tva = base + text.VirtualAddress
refs = []
for v in allv[:40]:
    pat = struct.pack("<I", v)
    i = td.find(pat)
    while i >= 0:
        refs.append(tva + i)
        i = td.find(pat, i + 1)
refs = sorted(set(refs))
print("\n引用 libjpeg 字符串的代码: %d 处" % len(refs))
if refs:
    print("  范围 0x%08X .. 0x%08X" % (refs[0], refs[-1]))
    for r in refs[:15]:
        print("    0x%08X" % r)
