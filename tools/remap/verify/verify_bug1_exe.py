"""独立复核 bug1-exe 的三条关键断言：

A) k <-> k 是 1:1，不是我说的 k <-> k+3
   验证：0x4D36CC + 4k 与 0x620F7294 + 4k 是否成对指向同名函数
B) 0x4D36C0 = 0x40FAE0（deleting dtor），不是 vptr
C) EXE vtable[0x54] = 0x418140，且 0x44DFA0 有 zDelta*0.001f
D) 0x4D415C 是场景对象虚表，ctor 0x4164D0 里 mov [esi], 0x4d415c
"""
import struct
import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_32
from capstone.x86 import X86_OP_IMM, X86_OP_MEM


def load(path):
    pe = pefile.PE(path, fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    secs = {}
    for s in pe.sections:
        secs[s.Name.rstrip(b"\x00").decode("ascii", "replace")] = (
            base + s.VirtualAddress, s.get_data())
    return base, secs


def u32(secs, va):
    for nm, (sva, data) in secs.items():
        if sva <= va < sva + len(data):
            return struct.unpack_from("<I", data, va - sva)[0]
    return None


be, se = load(r"D:\ga\GA_chs.exe")
ba, sa = load(r"D:\ga\IksApp.dll")
print("EXE base=0x%08X  APP base=0x%08X" % (be, ba))

print("\n===== A) 虚表逐槽对比：EXE 0x4D36CC vs IksApp 0x620F7294 =====")
print("槽   EXE        IksApp      备注")
for k in range(0, 48, 4):
    e = u32(se, 0x4D36CC + k)
    a = u32(sa, 0x620F7294 + k)
    mark = ""
    if k == 0x4C:
        mark = "  <<< OnMouseWheel 槽"
    if e and a:
        print("+%02X  0x%08X 0x%08X%s" % (k, e, a, mark))
    else:
        print("+%02X  0x%08X 0x%08X%s" % (k, e or 0, a or 0, mark))

print("\n===== B) 0x4D36C0 / C4 / C8 的值 =====")
for off in (0x4D36C0, 0x4D36C4, 0x4D36C8, 0x4D36CC):
    print("  0x%08X -> 0x%08X" % (off, u32(se, off) or 0))

print("\n===== C) 0x4048E0 里的 [+0x344] 判断 与 0x4048A0 =====")
va0, data = se[".text"]
md = Cs(CS_ARCH_X86, CS_MODE_32)
md.detail = True
for ea, label in [(0x4048A0, "slot16 候选"), (0x4048E0, "我认定的滚轮槽")]:
    off = ea - va0
    print("  --- 0x%08X (%s) 前 6 条 ---" % (ea, label))
    n = 0
    for ins in md.disasm(data[off:off + 60], ea):
        print("     0x%08X  %-20s %s %s" % (ins.address, ins.bytes.hex(),
                                            ins.mnemonic, ins.op_str))
        n += 1
        if n >= 6:
            break

print("\n===== D) 0x4164D0 里是否 mov [esi], 0x4d415c =====")
off = 0x4164D0 - va0
found = False
n = 0
for ins in md.disasm(data[off:off + 400], 0x4164D0):
    hit = ""
    for op in ins.operands:
        if op.type == X86_OP_IMM and op.imm == 0x4D415C:
            hit = "   <<< 找到 0x4D415C"
            found = True
    if hit or n < 5:
        print("     0x%08X  %-20s %s %s%s" % (ins.address, ins.bytes.hex(),
                                              ins.mnemonic, ins.op_str, hit))
    n += 1
    if n > 60 or found:
        break
print("  结果:", "找到 0x4D415C" if found else "未找到！")

print("\n===== E) 0x4D415C + 0x54 指向哪 =====")
print("  0x4D415C + 0x54 = 0x%08X -> 0x%08X" % (0x4D415C + 0x54, u32(se, 0x4D415C + 0x54) or 0))

print("\n===== F) 0x44DFA0 是否有 0.001f 常量 =====")
off = 0x44DFA0 - va0
n = 0
consts = []
for ins in md.disasm(data[off:off + 400], 0x44DFA0):
    for op in ins.operands:
        if op.type == X86_OP_MEM and op.mem.disp:
            consts.append((ins.address, hex(op.mem.disp), ins.mnemonic, ins.op_str))
    if n < 18:
        print("     0x%08X  %-20s %s %s" % (ins.address, ins.bytes.hex(),
                                            ins.mnemonic, ins.op_str))
    n += 1
    if n > 40:
        break
if consts:
    print("  引用到的常量地址:", [c[1] for c in consts[:8]])
print("  0x4D41C8 处的值 = 0x%08X" % (u32(se, 0x4D41C8) or 0))
val = u32(se, 0x4D41C8)
if val:
    print("  作为 f32 = %r" % struct.unpack("<f", struct.pack("<I", val))[0])
