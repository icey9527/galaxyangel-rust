"""独立核实 worker-b005 的关键断言。

断言清单：
 A) GA_chs.exe 里 0x4048E0 存在，且是滚轮处理实现
 B) 虚表 0x4D36CC 的 [0x4C] 槽 = 0x4048E0
 C) IksApp 虚表 0x620F7294 的 [0x4C] 槽 = 0x620E1980（3字节空壳）
 D) 0x4D36CC = 0x4D36C0 + 0x0C，即 CAppFrame 下标 k <-> EXE 表 k+3
 E) 0x4048E0 里确实有 call [reg+0x54] 之类的转发
"""
import struct
import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_32
from capstone.x86 import X86_OP_MEM

BINS = {
    "exe": r"D:\ga\GA_chs.exe",
    "app": r"D:\ga\IksApp.dll",
}


def load(path):
    pe = pefile.PE(path, fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    secs = []
    for s in pe.sections:
        secs.append((s.Name.rstrip(b"\x00").decode("ascii", "replace"),
                     base + s.VirtualAddress, s.get_data()))
    return base, secs


def u32(secs, va):
    for nm, sva, data in secs:
        if sva <= va < sva + len(data):
            return struct.unpack_from("<I", data, va - sva)[0]
    return None


base_e, secs_e = load(BINS["exe"])
base_a, secs_a = load(BINS["app"])
print("EXE imagebase = 0x%08X" % base_e)
print("APP imagebase = 0x%08X" % base_a)

# B) EXE vtable 0x4D36CC 的 [0x4C]
print("\n[B] EXE 0x4D36CC + 0x4C = 0x%08X" % (0x4D36CC + 0x4C))
print("    value = 0x%08X" % u32(secs_e, 0x4D36CC + 0x4C))

# C) IksApp vtable 0x620F7294 的 [0x4C]
print("\n[C] IksApp 0x620F7294 + 0x4C")
print("    value = 0x%08X" % u32(secs_a, 0x620F7294 + 0x4C))

# A/D) 0x4048E0 反汇编
print("\n[A/D] 0x4048E0 反汇编（前 60 条）:")
for nm, sva, data in secs_e:
    if sva <= 0x4048E0 < sva + len(data):
        off = 0x4048E0 - sva
        md = Cs(CS_ARCH_X86, CS_MODE_32)
        md.detail = True
        n = 0
        for ins in md.disasm(data[off:off + 400], 0x4048E0):
            print("  0x%08X  %-24s %s" % (ins.address, ins.bytes.hex(), ins.op_str))
            n += 1
            if n >= 60:
                break
        break

# E) 检查是否有 +0x54 的间接调用
print("\n[E] 0x4048E0 里的间接调用目标:")
for nm, sva, data in secs_e:
    if sva <= 0x4048E0 < sva + len(data):
        off = 0x4048E0 - sva
        md = Cs(CS_ARCH_X86, CS_MODE_32)
        md.detail = True
        for ins in md.disasm(data[off:off + 400], 0x4048E0):
            if ins.mnemonic == "call":
                for op in ins.operands:
                    if op.type == X86_OP_MEM:
                        print("   0x%08X  call %s" % (ins.address, ins.op_str))
        break
