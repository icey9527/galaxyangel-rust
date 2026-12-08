"""独立核实 B011 关于 Bug #6 的关键断言：
 A) 0x62044480 (SetFadeOut 实现体) 里 push 了 -4700 这个立即数
 B) -4700 的十六进制形态
 C) 0x62042A00 是音量曲线插值
 D) 厘贝语义：DirectSound 用 1/100 dB，-4700 = -47 dB
"""
from capstone import Cs, CS_ARCH_X86, CS_MODE_32
from capstone.x86 import X86_OP_IMM
import pefile

pe = pefile.PE(r"D:\ga\IksSnd.dll", fast_load=True)
base = pe.OPTIONAL_HEADER.ImageBase
text = None
for s in pe.sections:
    if s.Name.rstrip(b"\x00") == b".text":
        text = (base + s.VirtualAddress, s.get_data())
va0, data = text

print("-4700 的 32 位补码 = 0x%08X" % (0xFFFFFFFF - 4700 + 1))
print("预期 push 指令字节片段: 68 %s" % (0xFFFFFFFF - 4700 + 1).to_bytes(4, "little").hex())

md = Cs(CS_ARCH_X86, CS_MODE_32)
md.detail = True

for ea, size, label in [(0x62044480, 373, "SetFadeOut 实现体"),
                        (0x62042A00, 373, "音量曲线插值"),
                        (0x62044640, 300, "SetVolume 实现体")]:
    off = ea - va0
    print("\n===== 0x%08X  %s (%dB) =====" % (ea, label, size))
    n = 0
    found_imm = []
    for ins in md.disasm(data[off:off + size], ea):
        # 找可疑的负数立即数
        for op in ins.operands:
            if op.type == X86_OP_IMM:
                v = op.imm
                sv = v - (1 << 32) if v & 0x80000000 else v
                if -10000 <= sv <= -1000:
                    found_imm.append((ins.address, sv, ins.mnemonic, ins.op_str))
        if n < 30:
            print("  0x%08X  %-20s %s %s" % (ins.address, ins.bytes.hex(), ins.mnemonic, ins.op_str))
        n += 1
    print("  ... 共 %d 条指令" % n)
    if found_imm:
        print("  *** 命中 -1000..-10000 区间的立即数: ***")
        for a, sv, mn, ops in found_imm:
            print("      0x%08X  %s %s   (= %d)" % (a, mn, ops, sv))
