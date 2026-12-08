"""核实 wa4 的声明：Iks3DGrp 的 libjpeg 闭包区间漏了 0x1005ED1D-0x100623F1。

声明：
  1. 那 26 个 libjpeg 函数（熵解码+IDCT）在 0x1005ED1D–0x100623F1
  2. 硬指纹：0x1006CB68=1.0823922 / CB6C=2.613126 /
             CB70=1.847759 / CB74=1.4142135  （jidctint.c 的 FIX_*）
"""
import struct
from pathlib import Path

import pefile

DLL = Path(r"D:\ga\Iks3DGrp.dll")


def main():
    pe = pefile.PE(str(DLL), fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase

    def read_va(va, n):
        for s in pe.sections:
            lo = base + s.VirtualAddress
            hi = lo + s.Misc_VirtualSize
            if lo <= va < hi:
                return s.get_data()[va - lo: va - lo + n]
        return b""

    print("=== 1. 核实 4 个 float 常量（jidctint.c 的 FIX_*）===")
    consts = [
        (0x1006CB68, 1.0823922, "FIX_1_082392200"),
        (0x1006CB6C, 2.613126, "FIX_2_613125930"),
        (0x1006CB70, 1.847759, "FIX_1_847759065"),
        (0x1006CB74, 1.4142135, "FIX_1_414213562"),
    ]
    ok = 0
    for va, expect, name in consts:
        raw = read_va(va, 4)
        if len(raw) < 4:
            print("  0x%08X  读取失败" % va)
            continue
        val = struct.unpack("<f", raw)[0]
        good = abs(val - expect) < 1e-4
        ok += good
        print("  0x%08X  %.7f  (期望 %.7f %-18s) %s" %
              (va, val, expect, name, "✓" if good else "✗"))

    print("\n→ 命中 %d/4 个 FIX 常量 %s" % (ok, "★ 铁证 libjpeg" if ok >= 2 else ""))

    print("\n=== 2. 核实 0x10060902 是否引用这些常量 ===")
    raw = read_va(0x10060902, 400)
    hits = []
    for va, expect, name in consts:
        pat = struct.pack("<I", va)
        i = raw.find(pat)
        if i >= 0:
            hits.append((name, i))
    print("  0x10060902 体内引用: %s" % (hits if hits else "无"))

    print("\n=== 3. 核实那三段 libjpeg 区间的函数分布 ===")
    segs = [
        (0x100477EB, 0x1004949D, "jdmarker+jerror"),
        (0x1005A0B8, 0x1005CA71, "jmemmgr..jdhuff"),
        (0x1005ED1D, 0x100623F1, "熵解码+IDCT"),
    ]
    # 统计 .text 里落在各段的函数数（用 proc near 近似）
    asm = Path(r"D:\ga_remake\reverse\ida_asm\Iks3DGrp.dll.asm")
    txt = asm.read_text(encoding="utf-8", errors="replace")
    import re
    procs = re.findall(r"^(sub_[0-9A-F]{8})\s+proc near", txt, re.M)
    addrs = sorted(int(p[4:], 16) for p in procs)
    print("  asm 里 proc near 总数: %d" % len(addrs))
    for lo, hi, name in segs:
        n = sum(1 for a in addrs if lo <= a <= hi)
        print("  %-22s 0x%08X..0x%08X  %3d 个 proc" % (name, lo, hi, n))

    print("\n=== 4. 检查闭包上界 0x1004A0BA 与 0x1005ED1D 之间是什么 ===")
    mid = [a for a in addrs if 0x1004A0BA < a < 0x1005ED1D]
    print("  中间区域函数数: %d" % len(mid))
    if mid:
        print("  范围 0x%08X..0x%08X" % (mid[0], mid[-1]))
        # 每 64KB 统计
        from collections import Counter
        c = Counter(a >> 16 for a in mid)
        for k in sorted(c):
            print("    0x%05X000: %d" % (k, c[k]))


if __name__ == "__main__":
    main()
