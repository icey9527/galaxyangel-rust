"""用 index.json 精确定位伪 C 行号，抽样验证 D3DX8 区间。

伪 C 的函数分隔注释实际格式（从文件实读）：
    /* 620C2127..620C2148  33 B */
注意：不带 0x 前缀，用 /* */ 包裹。
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
IDX = R / "reverse" / "ida_pseudo" / "Iks2DGrp.index.json"
C = R / "reverse" / "ida_pseudo" / "Iks2DGrp.c"

# 真实格式：/* 620C2127..620C2148  33 B */
MARK = re.compile(r"/\*\s*([0-9A-Fa-f]{8})\.\.([0-9A-Fa-f]{8})\s+(\d+)\s*B\s*\*/")


def main():
    idx = json.loads(IDX.read_text(encoding="utf-8"))
    text = C.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()
    print("C 文件行数:", len(lines), " 索引条目:", len(idx))

    marks = [(int(m.group(1), 16), m.start()) for m in MARK.finditer(text)]
    print("函数标记数:", len(marks))

    # ---- 抽样 0x620CB000..0x620D3000 ----
    rng = [x for x in marks if 0x620CB000 <= x[0] < 0x620D3000]
    print("区间 0x620CB000..0x620D3000 内函数数:", len(rng))

    print("\n=== 抽样 5 个 ===")
    step = max(1, len(rng) // 5)
    for i in range(0, len(rng), step):
        lo, pos = rng[i]
        body = text[pos:pos + 800]
        print("\n--- 0x%08X ---" % lo)
        for line in body.splitlines()[:12]:
            print("   ", line.rstrip())
        if i // step >= 4:
            break

    # ---- 特征统计 ----
    print("\n=== 两个区间的特征对比 ===")
    def feats(lo_a, hi_a, label):
        sel = [p for e, p in marks if lo_a <= e < hi_a]
        if not sel:
            print("  %s: 无函数" % label)
            return
        seg = text[sel[0]:sel[-1] + 100000]
        d = {
            "D3DX 错误码 0x8876": len(re.findall(r"0x8876[0-9A-Fa-f]{4}", seg)),
            "_controlfp": len(re.findall(r"_controlfp", seg)),
            "sqrt/sin/cos": len(re.findall(r"\b(sqrt|sin|cos|atan2?|pow)\b", seg)),
            "浮点立即数": len(re.findall(r"\d+\.\d+[fF]?\b", seg)),
            "GBK 中文": len(re.findall(r"[\u4e00-\u9fff]", seg)),
            "D3DX/dispatch": len(re.findall(r"D3DX|E426A", seg)),
        }
        print("  %s (%d 个函数):" % (label, len(sel)))
        for k, v in d.items():
            print("     %-22s %d" % (k, v))

    feats(0x620CB000, 0x620D3000, "疑似 D3DX 区")
    feats(0x6208F000, 0x62092000, "已知业务区(对照)")


if __name__ == "__main__":
    main()
