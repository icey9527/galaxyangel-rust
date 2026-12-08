"""用调用图闭包界定 Iks3DGrp 的 libjpeg 范围。

已知锚点：
  · 消息表 0x1006A320（120 槽），仅被 0x1004938C 引用
  · 0x10049358 是该表的使用者（libjpeg output_message 回调）
  · 0x1003C28D 被 0x10049358+13 引用（另一处锚点）

做法：从锚点出发沿 callers/callees 双向扩散，再用「区间连续性」收敛。
"""
import json
import struct
from pathlib import Path

import pefile

R = Path(r"D:\ga_remake")
DLL = Path(r"D:\ga\Iks3DGrp.dll")
FACTS = R / "docs" / "re_map" / "00-raw_inventory" / "_ida_facts.json"


def to_int(v):
    if isinstance(v, int):
        return v
    try:
        return int(str(v), 16)
    except (ValueError, TypeError):
        return None


def main():
    facts = json.loads(FACTS.read_text(encoding="utf-8"))
    d = facts["Iks3DGrp"]
    funcs = d["funcs"]

    # 建 callers/callees 双向图
    callers = {}
    callees = {}
    for f in funcs:
        ea = to_int(f.get("ea"))
        if ea is None:
            continue
        cs = {to_int(c) for c in (f.get("callees") or [])}
        cs.discard(None)
        callees[ea] = cs
        for c in cs:
            callers.setdefault(c, set()).add(ea)

    anchors = [0x10049358, 0x1003C28D, 0x1003C2D0, 0x1004938C]
    anchors = [a for a in anchors if any(to_int(f.get("ea")) == a for f in funcs)]
    print("有效锚点:", [hex(a) for a in anchors])

    # 双向 BFS，但限制在 libjpeg 合理的地址密度区（0x1003C000..0x1004A000）
    LO, HI = 0x1003B000, 0x1004A500
    seen = set(anchors)
    frontier = set(anchors)
    for _ in range(12):
        nxt = set()
        for a in frontier:
            for c in callees.get(a, ()):
                if LO <= c <= HI and c not in seen:
                    nxt.add(c)
            for c in callers.get(a, ()):
                if LO <= c <= HI and c not in seen:
                    nxt.add(c)
        if not nxt:
            break
        seen |= nxt
        frontier = nxt

    print("闭包命中 %d 个函数" % len(seen))
    if seen:
        s = sorted(seen)
        print("范围 0x%08X .. 0x%08X" % (s[0], s[-1]))

    # 按 4KB 页统计密度，看连续区
    from collections import Counter
    pages = Counter(x >> 12 for x in seen)
    print("\n按页分布（%d 页命中）:" % len(pages))
    lo_p, hi_p = min(pages), max(pages)
    for p in range(lo_p, hi_p + 1):
        c = pages.get(p, 0)
        bar = "#" * min(c, 40)
        print("  0x%05X000 %3d %s" % (p, c, bar))

    # 用密度定界：连续有命中的页段
    solid = [p for p in range(lo_p, hi_p + 1) if pages.get(p, 0) >= 1]
    print("\n有命中的页: %d / %d" % (len(solid), hi_p - lo_p + 1))


if __name__ == "__main__":
    main()
