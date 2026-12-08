"""用调用图扩散定位 libjpeg 的完整范围。

种子（已验证的真实引用点）：
  · sub_620E7AD9 @ asm 行 184525 → 安装 off_62112BF0 = jpeg_std_error
  · 0x620EEDFE @ asm 行 199373 → 引用 byte_62114960 = jpeg_natural_order (zigzag)

libjpeg 编译进 DLL 后是一个**自成一体的调用簇**：内部函数互相调用密集，
但很少调用外部。用「双向调用图闭包」能圈出它。
"""
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
ASM = R / "reverse" / "ida_asm" / "Iks2DGrp.dll.asm"

SEEDS = [0x620E7AD9, 0x620EEDFE]
# libjpeg 独有的数据表/字符串地址
JPEG_DATA = [0x62114960, 0x62112BF0]


def parse_addr(x):
    if isinstance(x, int):
        return x
    s = str(x).strip()
    m = re.search(r"0x([0-9A-Fa-f]+)", s)
    if m:
        return int(m.group(1), 16)
    if s.isdigit():
        return int(s)
    try:
        return int(s, 16)
    except ValueError:
        return None


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    fs = m["modules"]["Iks2DGrp"]["functions"]
    by_ea = {int(f["ea"], 16): f for f in fs}
    callees = defaultdict(set)
    callers = defaultdict(set)
    for ea, f in by_ea.items():
        for c in (f.get("callees") or []):
            t = parse_addr(c)
            if t and t in by_ea:
                callees[ea].add(t)
                callers[t].add(ea)

    # 种子
    cur = set(SEEDS)
    print("种子:", [hex(x) for x in SEEDS])

    # 向下扩散（libjpeg 内部互相调用）
    for _ in range(3):
        nxt = set()
        for x in cur:
            nxt |= callees.get(x, set())
        nxt -= cur
        if not nxt:
            break
        cur |= nxt
        print("  向下第 %d 层: +%d" % (_, len(nxt)))

    lib = set(cur)

    # 向上扩散 1 层（libjpeg 的对外 API，如 jpeg_read_header）
    up = set()
    for x in lib:
        up |= callers.get(x, set())
    up -= lib
    print("  向上 1 层: +%d" % len(up))
    lib |= up

    # 过滤：真实业务函数通常引用游戏字符串或 API
    kinds = Counter()
    for x in lib:
        f = by_ea.get(x)
        if f:
            kinds[f["kind"]] += 1
    print("\nlibjpeg 候选:", len(lib))
    print("  kind:", dict(kinds))

    rng = sorted(lib)
    print("  地址范围: 0x%08X .. 0x%08X" % (rng[0], rng[-1]))
    bk = Counter(x >> 12 for x in rng)
    print("  4KB 桶（>=3）:")
    for b, n in sorted(bk.items()):
        if n >= 3:
            print("    0x%08X  %3d" % (b * 0x1000, n))

    out = R / "docs" / "re_map" / "00-raw_inventory" / "_libjpeg_closure.json"
    out.write_text(json.dumps({"count": len(lib),
                               "eas": [hex(x) for x in sorted(lib)]},
                              ensure_ascii=False, indent=1), encoding="utf-8")
    print("\nwrote", out.name)

    # 与 B012 批次对照
    q = json.loads((R / "docs/re_map/02-batches/queue.json").read_text(encoding="utf-8"))
    for b in q["batches"]:
        if b.get("content_key") == "{{SECRET_2eblgo9n}}" or b["id"] == "B012":
            want = {int(e, 16) for e in b["eas"]}
            print("\n队列 %s: %d 个" % (b["id"], len(want)))
            print("  与闭包交集:", len(want & lib))
            break


if __name__ == "__main__":
    main()
