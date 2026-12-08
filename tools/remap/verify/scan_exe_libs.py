"""GA_chs.exe 静态库代码类型普查取证脚本（只读，不写仓库产物）。

输出各类型的机器码级证据，供 SCAN-GA_chs-libs.md 引用。
用法: python tools/remap/verify/scan_exe_libs.py
"""
import json
import re
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

EXE = Path(r"D:\ga\GA_chs_window.exe")
ASM = Path(r"D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm")
MASTER = Path(r"D:\ga_remake\docs\re_map\00-raw_inventory\functions.master.json")
BASEFLAG = 0x400000


def parse_pe(path):
    d = path.read_bytes()
    e = struct.unpack_from("<I", d, 0x3C)[0]
    nsec = struct.unpack_from("<H", d, e + 6)[0]
    optsz = struct.unpack_from("<H", d, e + 20)[0]
    base = struct.unpack_from("<I", d, e + 24 + 28)[0]
    secs = []
    off = e + 24 + optsz
    for _ in range(nsec):
        name = d[off:off + 8].rstrip(b"\0").decode("latin1")
        vsize, vaddr, rsize, raddr = struct.unpack_from("<IIII", d, off + 8)
        secs.append(dict(name=name, va=base + vaddr, vsize=vsize,
                         raddr=raddr, rsize=rsize))
        off += 40
    return d, base, secs


def read_va(data, secs, va, n):
    for s in secs:
        if s["va"] <= va < s["va"] + max(s["vsize"], s["rsize"]):
            o = s["raddr"] + (va - s["va"])
            return data[o:o + n]
    return b""


def parse_funcs():
    """(name, ea, end, pseudo_line) from asm banner lines."""
    out = []
    pat = re.compile(r"^; === (\S+) \(0x(004[0-9A-Fa-f]{5})\.\.0x(004[0-9A-Fa-f]{5}),")
    for line in ASM.open(encoding="utf-8", errors="replace"):
        m = pat.match(line)
        if m:
            out.append((m.group(1), int(m.group(2), 16), int(m.group(3), 16), line))
    return out


def body_lines(ea, end):
    """Return asm text lines inside function body range (approximate via scan)."""
    return None
