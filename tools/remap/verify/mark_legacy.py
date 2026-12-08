"""把 EA 已全部/大部分移出业务队列的旧文件标记为 LEGACY-。

背景：经过七项静态库的大修正，business 从 6,548 降到 3,909。
很多早期建档的文件所记录的 EA 现在已被判定为库代码（D3DX8/libjpeg/zlib/STL），
**它们的结论依然有价值**（证明了「这里没有业务逻辑」），但不属于业务覆盖率。

规则：
  在队列中占比 >= 90%  → 保留（仍是有业务价值的记录）
  在队列中占比 <  90%  → 重命名为 LEGACY-，注明「大部分 EA 已改判库代码」
  占比 == 0%           → 重命名为 LEGACY-，注明「全部 EA 已改判库代码」
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
OUT = R / "docs" / "re_map" / "02-batches" / "out"
QUEUE = R / "docs" / "re_map" / "02-batches" / "queue.json"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

EA_PAT = re.compile(r"^#{2,4}\s+(?:[\d.]+\s+)?`?(0x[0-9A-Fa-f]{6,8})`?", re.M)


def main():
    q = json.loads(QUEUE.read_text(encoding="utf-8"))
    queued = {int(e, 16) for b in q["batches"] for e in b["eas"]}

    m = json.loads(MASTER.read_text(encoding="utf-8"))
    kind = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            kind[int(f["ea"], 16)] = f["kind"]

    plans = []
    for p in sorted(OUT.glob("*.md")):
        if p.name.startswith(("LEGACY-", "OLD-")):
            continue
        txt = p.read_text(encoding="utf-8", errors="replace")
        eas = {int(x.group(1), 16) for x in EA_PAT.finditer(txt)}
        if not eas:
            continue
        ratio = len(eas & queued) / len(eas)
        if ratio >= 0.90:
            continue
        # 统计这些 EA 现在被判成什么
        ks = {}
        for e in eas:
            k = kind.get(e, "?")
            ks[k] = ks.get(k, 0) + 1
        plans.append((p, ratio, ks))

    print("=== 需标记为 LEGACY 的文件 %d 个 ===" % len(plans))
    for p, ratio, ks in plans:
        top = sorted(ks.items(), key=lambda x: -x[1])[:2]
        print("  %-46s 队列占比 %3.0f%%  现判 %s" %
              (p.name[:46], ratio * 100,
               ", ".join("%s=%d" % kv for kv in top)))

    print("\n=== 执行改名 ===")
    n = 0
    for p, ratio, ks in plans:
        if ratio <= 0.0:
            note = "全部EA已改判库代码"
        else:
            note = "大部分EA已改判库代码"
        new = OUT / ("LEGACY-" + p.name)
        if new.exists():
            print("  跳过（已存在）: %s" % new.name)
            continue
        p.rename(new)
        n += 1
    print("改名 %d 个为 LEGACY-" % n)


if __name__ == "__main__":
    main()
