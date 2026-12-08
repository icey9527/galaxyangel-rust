"""校验已完成批次的产出是否与队列要求完全一致（无多、无漏）。"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
Q = R / "docs" / "re_map" / "02-batches" / "queue.json"
OUT = R / "docs" / "re_map" / "02-batches" / "out"

HEAD = re.compile(
    r"^#{3,4}\s+(?:\d+(?:\.\d+)*\s+)?`?(0x[0-9A-Fa-f]{6,8})`?", re.M)


def main():
    q = json.loads(Q.read_text(encoding="utf-8"))
    qmap = {b["id"]: b for b in q["batches"]}

    ok_all = True
    for p in sorted(OUT.glob("B0*.md")):
        bid = p.stem
        if bid not in qmap:
            print("%-6s 不在队列里（可能旧编号）" % bid)
            continue
        t = p.read_text(encoding="utf-8")
        got = {int(m.group(1), 16) for m in HEAD.finditer(t)}
        want = {int(e, 16) for e in qmap[bid]["eas"]}
        same = got == want
        ok_all &= same
        print("%-6s 队列 %2d  产出 %2d  一致=%s" %
              (bid, len(want), len(got), "是" if same else "★否"))
        if not same:
            extra = got - want
            miss = want - got
            print("        多出 %d 个: %s" % (len(extra), [hex(x) for x in sorted(extra)[:4]]))
            print("        遗漏 %d 个: %s" % (len(miss), [hex(x) for x in sorted(miss)[:4]]))
    print("\n结论:", "全部一致" if ok_all else "★有不一致，需返工")


if __name__ == "__main__":
    main()
