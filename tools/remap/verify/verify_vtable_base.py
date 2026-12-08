"""核实 w5-exe 的重大声明：虚表基址是否全体偏 4 字节。

声明：off_004D3FDC 实际应为 0x4D3FD8，因为抽取时把第 0 槽当表头丢了。
若成立，所有槽号整体错 1 格。

验证方法：
  1. 读 .rdata 在 0x4D3FD8 和 0x4D3FDC 处的内容
  2. 看哪一个是「函数指针数组」的起点
  3. 核对构造函数安装点 0x40A8ED 等处写入的 imm32 到底是多少
"""
import struct
from pathlib import Path

import pefile

EXE = Path(r"D:\ga\GA_chs.exe")


def main():
    pe = pefile.PE(str(EXE), fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    text_lo = text_hi = rdata_lo = rdata_hi = 0
    text_data = rdata_data = b""
    for s in pe.sections:
        nm = s.Name.rstrip(b"\x00").decode()
        va = base + s.VirtualAddress
        if nm == ".text":
            text_lo, text_hi, text_data = va, va + s.Misc_VirtualSize, s.get_data()
        elif nm == ".rdata":
            rdata_lo, rdata_hi, rdata_data = va, va + s.Misc_VirtualSize, s.get_data()

    print("text  : 0x%08X..0x%08X" % (text_lo, text_hi))
    print("rdata : 0x%08X..0x%08X" % (rdata_lo, rdata_hi))

    def rd(va, n=8):
        off = va - rdata_lo
        return rdata_data[off:off + n]

    print("\n=== A. 争议地址的前后 8 个 dword ===")
    for target in (0x4D3FD8, 0x4D3FDC, 0x4D3810, 0x4D3814):
        off = target - rdata_lo
        vals = struct.unpack_from("<4I", rdata_data, off - 8 if off >= 8 else 0)
        print("  0x%08X 附近: %s" % (target, [hex(v) for v in vals]))
        v = struct.unpack_from("<I", rdata_data, off)[0]
        ok = text_lo <= v < text_hi
        print("      该处值 = 0x%08X  %s" % (v, "✓ 是 .text 函数指针" if ok else "✗ 不是函数指针"))

    print("\n=== B. 从每个候选点往后数，看能连续多少个函数指针 ===")
    for start in (0x4D3FD8, 0x4D3FDC, 0x4D3810, 0x4D3814):
        n = 0
        off = start - rdata_lo
        while off + 4 <= len(rdata_data) and n < 64:
            v = struct.unpack_from("<I", rdata_data, off)[0]
            if text_lo <= v < text_hi:
                n += 1
                off += 4
            else:
                break
        print("  0x%08X 起连续 %2d 个函数指针" % (start, n))

    print("\n=== C. 构造函数安装点写入的 imm32（决定性证据）===")
    sites = [0x40A8ED, 0x40C1EB, 0x413524, 0x4596B8, 0x464662, 0x467728, 0x48C758]
    for va in sites:
        off = va - text_lo
        code = text_data[off:off + 12]
        # C7 xx imm32 = mov dword ptr [reg+disp], imm32
        idx = code.find(b"\xc7")
        if idx >= 0 and idx + 6 <= len(code):
            imm = struct.unpack_from("<I", code, idx + 2)[0]
            print("  0x%08X: %s  -> 写入 0x%08X  %s" %
                  (va, code[:8].hex(), imm,
                   "（.rdata）" if rdata_lo <= imm < rdata_hi else ""))
        else:
            print("  0x%08X: %s  未找到 C7 mov" % (va, code[:8].hex()))

    print("\n=== D. 所有 C7 写入 .rdata 的 imm32（全 .text 扫描）===")
    hits = {}
    for i in range(len(text_data) - 6):
        if text_data[i] == 0xC7:
            modrm = text_data[i + 1]
            if (modrm & 0xC7) == 0x05:      # mod=00, reg=000, rm=101 → [disp32]
                imm = struct.unpack_from("<I", text_data, i + 2)[0]
                if rdata_lo <= imm < rdata_hi:
                    hits.setdefault(imm, 0)
                    hits[imm] += 1
    print("  共 %d 个不同的安装目标" % len(hits))
    for imm in sorted(hits)[:20]:
        print("    0x%08X  x%d" % (imm, hits[imm]))


if __name__ == "__main__":
    main()
