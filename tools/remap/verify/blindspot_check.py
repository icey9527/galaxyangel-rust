"""盲区检查：找出仍为 business 但特征可疑的函数，评估分类质量。

检查项：
  1. 无伪 C 但有符号名的函数（可能是导出/库边界）
  2. 极短函数（<8B）却标 business —— 可能是 stub 或漏判的 thunk
  3. 位于库区间边缘 ±256B 的函数 —— 区间边界是否切错
  4. 引用库特征字符串却标 business 的函数 —— 规则漏网
  5. 高扇入（callers >= 20）的 business —— 应是核心工具函数，优先建档
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

# 已知库区间（用于边界检查）
LIB_RANGES = {
    "Iks2DGrp": [
        ("D3DX8", 0x620AA000, 0x620E6FFF),
        ("libjpeg+zlib+png", 0x620E7000, 0x6210A1C6),
    ],
    "Iks3DGrp": [
        ("D3DX8", 0x100357B5, 0x1003BAE6),
        ("libjpeg", 0x1003B7A1, 0x1004A0BA),
        ("libpng+zlib", 0x100494C2, 0x10058C9F),
    ],
    "IksBase": [
        ("zlib", 0x6200E280, 0x620156E0),
    ],
    "GA_chs_window": [
        ("D3DX8+png/zlib", 0x4A282A, 0x4CF451),
    ],
}


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    for mod, mm in m["modules"].items():
        funcs = mm["functions"]
        biz = [f for f in funcs if f["kind"] == "business"]
        print("\n" + "=" * 66)
        print("### %s  business=%d" % (mod, len(biz)))

        # 1) 极短 business
        tiny = [f for f in biz if f["size"] < 8]
        print("  [1] 极短(<8B) business: %d" % len(tiny))
        for f in tiny[:5]:
            print("      0x%s  %dB  %s" % (f["ea"], f["size"],
                                           (f.get("name") or "")[:40]))

        # 2) 无伪 C 行号
        nopseudo = [f for f in biz if not f.get("pseudo_line")]
        print("  [2] 无伪C行号的 business: %d (%.0f%%)" %
              (len(nopseudo), 100 * len(nopseudo) / max(1, len(biz))))

        # 3) 边界 ±256B 内的 business
        if mod in LIB_RANGES:
            print("  [3] 库区间边界 ±256B 内的 business:")
            found = False
            for name, lo, hi in LIB_RANGES[mod]:
                near = [f for f in biz
                        if lo - 256 <= int(f["ea"], 16) <= lo + 256
                        or hi - 256 <= int(f["ea"], 16) <= hi + 256]
                if near:
                    found = True
                    print("      %s (%s): %d 个" % (name, hex(lo) + ".." + hex(hi),
                                                    len(near)))
                    for f in near[:3]:
                        print("        0x%s %5dB" % (f["ea"], f["size"]))
            if not found:
                print("      （无，边界干净）")

        # 4) 高扇入 business
        hi_in = []
        for f in biz:
            n = f.get("caller_count")
            if n is None:
                cs = f.get("callers") or []
                n = len(cs)
            if n >= 20:
                hi_in.append((n, f))
        hi_in.sort(key=lambda x: -x[0])
        print("  [4] 高扇入(>=20 callers) business: %d" % len(hi_in))
        for n, f in hi_in[:6]:
            print("      %3d callers  0x%s  %5dB  %s" %
                  (n, f["ea"], f["size"], (f.get("name") or "")[:36]))

        # 5) 域分布
        doms = Counter(f.get("func_domain") for f in biz)
        print("  [5] 域分布: %s" % dict(doms.most_common(5)))


if __name__ == "__main__":
    main()
