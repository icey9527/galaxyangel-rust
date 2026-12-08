"""核实 scan-exe 对 GA_chs.exe 的重大发现。

待验证的声明：
  1. "DisableD3DXPSGP" 字符串在 0x4D71D8（此前 Select-String 搜不到）
  2. D3DX 分派器在 0x4A75DD：push 0x39 + rep movsd + 读注册表
  3. libjpeg 只有数据没有代码（表 0x4D7820 无引用）
  4. libpng/zlib 有代码约 407 个，区间 0x4B513F..0x4CF19C
"""
import struct
from pathlib import Path

import pefile

R = Path(r"D:\ga_remake")
EXE = Path(r"D:\ga\GA_chs.exe")


def read_at(pe, va, n):
    base = pe.OPTIONAL_HEADER.ImageBase
    for s in pe.sections:
        lo = base + s.VirtualAddress
        hi = lo + s.Misc_VirtualSize
        if lo <= va < hi:
            off = va - lo
            return s.get_data()[off:off + n]
    return b""


def main():
    pe = pefile.PE(str(EXE), fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    print("imagebase: 0x%08X" % base)
    print("节:", [(s.Name.rstrip(b'\x00').decode(), hex(base + s.VirtualAddress),
                 s.Misc_VirtualSize) for s in pe.sections])

    print("\n=== 1. 找 DisableD3DXPSGP 字符串 ===")
    pat = b"DisableD3DXPSGP\x00"
    found = []
    for s in pe.sections:
        d = s.get_data()
        i = d.find(pat)
        while i >= 0:
            found.append(base + s.VirtualAddress + i)
            i = d.find(pat, i + 1)
    print("  找到 %d 处: %s" % (len(found), [hex(x) for x in found]))

    print("\n=== 2. 核实 0x4A75DD 处的 D3DX 分派器 ===")
    code = read_at(pe, 0x4A75DD, 96)
    print("  字节:", code.hex())
    # push 0x39 = 6A 39 ; pop ecx = 59
    if code[:2] == b"\x6a\x39":
        print("  ✓ push 0x39 (57 槽)")
    else:
        print("  ✗ 不是 push 0x39，实际 %s" % code[:2].hex())
    if b"\xf3\xa5" in code:
        print("  ✓ rep movsd (F3 A5)")
    # mov esi, imm32 = BE xx xx xx xx
    i = code.find(b"\xbe")
    if i >= 0:
        print("  mov esi, 0x%08X" % struct.unpack_from("<I", code, i + 1)[0])
    i = code.find(b"\xbf")
    if i >= 0:
        print("  mov edi, 0x%08X" % struct.unpack_from("<I", code, i + 1)[0])

    print("\n=== 3. libjpeg 表 0x4D7820 的引用数 ===")
    tbl = struct.pack("<I", 0x4D7820)
    refs = 0
    for s in pe.sections:
        if s.Name.rstrip(b'\x00').decode() != ".text":
            continue
        d = s.get_data()
        i = d.find(tbl)
        while i >= 0:
            refs += 1
            print("    引用点 0x%08X" % (base + s.VirtualAddress + i))
            i = d.find(tbl, i + 1)
    print("  合计 %d 处引用" % refs)

    print("\n=== 4. zlib/png 关键字符串 ===")
    for k in (b"zlib version error", b"Invalid IHDR chunk",
              b"incorrect data check", b"Copyright (C) 1996, Thomas G. Lane"):
        hits = []
        for s in pe.sections:
            d = s.get_data()
            i = d.find(k)
            while i >= 0 and len(hits) < 3:
                hits.append(base + s.VirtualAddress + i)
                i = d.find(k, i + 1)
        print("  %-46s %d 处 %s" % (k.decode(errors="replace")[:46], len(hits),
                                    [hex(x) for x in hits]))


if __name__ == "__main__":
    main()
