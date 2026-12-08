"""核实 wa5 报告的「VC6 C++ iostream」第 8 类库。

它给的四条证据：
  1. 0x4D387C 槽0 = ??_Gfacet@locale@std@@ ; 0x4D391C 槽0 = ??_Gios_base@std@@
  2. 7 个虚表的 +0x24 槽全是 ?underflow@?$basic_streambuf@...
  3. 0x4D3A64/0x4D3A94/0x4D3AC4 三处都是 0x125C（ios_base::Init 计数表）
  4. 0x88888889 魔数 = 除以 60

我要验证的是：
  A. 这些符号在虚表槽里真的存在
  B. 0x4D3A64 等三处真的是 0x125C
  C. 这些函数在 master.json 里的当前 kind
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "GA_chs_window.exe.asm"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

IOS_VT = [0x4D387C, 0x4D391C, 0x4D3AF0, 0x4D3B94,
          0x4D3C34, 0x4D3CD4, 0x4D3DD8]
INIT_TABLE = [0x4D3A64, 0x4D3A94, 0x4D3AC4]


def main():
    txt = ASM.read_text(encoding="utf-8", errors="replace")

    print("=== A. 虚表符号验证 ===")
    for vt in IOS_VT:
        # 找 `off_4D387C` 之类定义为 `dd offset ...` 的地方，或直接搜地址上下文
        pat = re.compile(
            r"(?m)^([^\s;]*%08X[^\s;]*)\s+dd\s+(?:offset\s+)?(\S+)" % vt,
            re.IGNORECASE)
        hits = pat.findall(txt)
        if hits:
            name, target = hits[0]
            print("  0x%08X [0] = %s" % (vt, target[:56]))
        else:
            print("  0x%08X 未找到 dd 定义" % vt)

    print("\n=== B. ios_base::Init 计数表 ===")
    for a in INIT_TABLE:
        pat = re.compile(
            r"(?m)^([^\s;]*%08X[^\s;]*)\s+dd\s+(\S+)" % a, re.IGNORECASE)
        hits = pat.findall(txt)
        if hits:
            print("  0x%08X -> %s" % (a, hits[0][1]))
        else:
            # 试 db / dword
            pat2 = re.compile(
                r"(?m)^[^\s;]*%08X[^\s;]*\s+(d[bwdq])\s+(\S+)" % a,
                re.IGNORECASE)
            h2 = pat2.findall(txt)
            print("  0x%08X -> %s" % (a, h2[:1] if h2 else "未找到"))

    print("\n=== C. underflow 符号出现次数 ===")
    n = len(re.findall(r"\?underflow@", txt))
    print("  ?underflow@... :", n, "次")

    print("\n=== D. 这些函数的当前分类 ===")
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    fs = {int(f["ea"], 16): f for f in m["modules"]["GA_chs_window"]["functions"]}
    targets = [0x4AD888, 0x4AE0C4, 0x4AFE53, 0x4B1A58,
               0x4B1A90, 0x4B1C55, 0x4B1CA9,
               0x40BE10, 0x40B6F0, 0x40FAE0, 0x40FB40]
    for t in targets:
        f = fs.get(t)
        if f:
            print("  0x%08X %4dB kind=%-9s %s" % (
                t, f["size"], f["kind"], (f.get("old_name") or "")[:34]))
        else:
            print("  0x%08X 不在函数表" % t)


if __name__ == "__main__":
    main()
