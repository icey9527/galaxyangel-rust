"""核对 EXE 的 110 个虚表基址 vs 实测构造函数安装点。"""
import json
import struct
from pathlib import Path

import pefile

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
EXE = Path(r"D:\ga\GA_chs.exe")

# verify_vtable_base.py 实测的构造函数安装点写入值
INSTALLED = [0x004D3810, 0x004D391C, 0x004D3FD8, 0x004D4E20,
             0x004D5150, 0x004D51F0, 0x004D5E20]


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    V = R / "docs" / "re_map" / "00-raw_inventory" / "_vtables_exe.json"
    # 看看虚表数据存在哪
    exe = m["modules"]["GA_chs_window"]
    print("EXE vtable_count =", exe.get("vtable_count"))

    # 从 VTABLES.md 里读 EXE 段的基址
    md = (R / "docs" / "re_map" / "VTABLES.md").read_text(encoding="utf-8")
    seg = md.split("## GA_chs_window")[1] if "## GA_chs_window" in md else ""
    import re
    vas = re.findall(r"### `off_([0-9A-Fa-f]{8})`", seg)
    print("VTABLES.md 里 EXE 虚表数:", len(vas))
    va_set = {int(v, 16) for v in vas}

    print("\n=== 实测安装点 vs 记录基址 ===")
    for inst in INSTALLED:
        print("  安装点 0x%08X : 记录中=%s  记录中有+4=%s  记录中有-4=%s"
              % (inst, inst in va_set, (inst + 4) in va_set, (inst - 4) in va_set))

    # 用 PE 验证：这些基址处开始有多少连续函数指针
    pe = pefile.PE(str(EXE), fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    tl = th = rl = rh = 0
    td = rd = b""
    for s in pe.sections:
        nm = s.Name.rstrip(b"\x00").decode()
        va = base + s.VirtualAddress
        if nm == ".text":
            tl, th, td = va, va + s.Misc_VirtualSize, s.get_data()
        elif nm == ".rdata":
            rl, rh, rd = va, va + s.Misc_VirtualSize, s.get_data()

    def run_of(addr):
        """从 addr 起连续多少个 .text 函数指针"""
        off = addr - rl
        n = 0
        while 0 <= off < len(rd) - 4 and n < 128:
            v = struct.unpack_from("<I", rd, off)[0]
            if tl <= v < th:
                n += 1
                off += 4
            else:
                break
        return n

    print("\n=== 连续函数指针长度对比（真基址应该更长且首槽也是函数）===")
    for inst in INSTALLED:
        a, b = run_of(inst), run_of(inst + 4)
        print("  0x%08X: %2d 个   0x%08X(记录): %2d 个   %s"
              % (inst, a, inst + 4, b,
                 "★ 真基址更长" if a > b else ("一致" if a == b else "记录更长")))


if __name__ == "__main__":
    main()
