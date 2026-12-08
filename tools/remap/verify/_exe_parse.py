"""GA_chs.exe 静态库普查：把 .asm 解析成 函数 -> 引用 VA 集合，用于按「引用哪个库的字符串/全局」聚类。"""
import re
import json
import sys
from collections import defaultdict

ASM = r"D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm"

FUNC_RE = re.compile(r"^; === (\S+) \(0x([0-9A-Fa-f]+)\.\.0x([0-9A-Fa-f]+), (\d+) B, pseudo_line=(\d+)\)")
INS_RE = re.compile(r"^0x([0-9A-Fa-f]+):\s+(\S+)\s*(.*)$")
IMM_RE = re.compile(r"0x([0-9A-Fa-f]{5,8})")


def parse():
    funcs = []
    cur = None
    for line in open(ASM, encoding="utf-8", errors="replace"):
        m = FUNC_RE.match(line)
        if m:
            if cur:
                funcs.append(cur)
            cur = dict(name=m.group(1), ea=int(m.group(2), 16), end=int(m.group(3), 16),
                       size=int(m.group(4)), pseudo_line=int(m.group(5)), ins=[], refs=[])
            continue
        m = INS_RE.match(line)
        if m and cur is not None:
            ea = int(m.group(1), 16)
            mn = m.group(2)
            ops = m.group(3)
            cur["ins"].append((ea, mn, ops))
            for im in IMM_RE.finditer(ops):
                v = int(im.group(1), 16)
                if 0x401000 <= v < 0x4F8000:
                    cur["refs"].append((ea, mn, v))
    if cur:
        funcs.append(cur)
    return funcs


if __name__ == "__main__":
    fs = parse()
    print("funcs:", len(fs), file=sys.stderr)
    out = [dict(name=f["name"], ea=f["ea"], end=f["end"], size=f["size"],
                pseudo_line=f["pseudo_line"], refs=f["refs"]) for f in fs]
    json.dump(out, open(r"D:\ga_remake\tools\remap\verify\_exe_funcs.json", "w"), indent=0)
