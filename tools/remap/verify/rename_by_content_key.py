"""把所有 DONE-B<数字>-*.md 重命名为 DONE-ck-<content_key>-*.md。

理由（SKILL §3.0.15）：批次 ID 会随重排漂移，多轮重排后多个文件会撞同一个 B 号
（实测 B004 撞 5 个、B005 撞 4 个、B006/B007 各 3 个）。
content_key 是 EA 集合的 SHA1 前 12 位，**不随重排漂移**，是唯一稳定标识。

做法：
  1. 扫 queue.json，建 {content_key: [ea...]} 索引
  2. 对每个 DONE-B*.md，从文件内提取 EA（`### `0x...`` 形式）
  3. 用 EA 集合去匹配 content_key（要求交集 >= 80%）
  4. 重命名为 DONE-ck-<content_key>-<模块>-<原主题>.md
  5. 匹配不上的保留原名并报告
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
OUT = R / "docs" / "re_map" / "02-batches" / "out"
QUEUE = R / "docs" / "re_map" / "02-batches" / "queue.json"

EA_PAT = re.compile(r"^#{2,4}\s+(?:\d+(?:\.\d+)*\s+)?`?(0x[0-9A-Fa-f]{6,8})`?", re.M)
NAME_PAT = re.compile(r"^DONE-(B\d+)-(.+)\.md$", re.I)


def main():
    q = json.loads(QUEUE.read_text(encoding="utf-8"))
    key2eas = {}
    for b in q["batches"]:
        key2eas[b["content_key"]] = {int(e, 16) for e in b["eas"]}

    plans = []
    unmatched = []
    for p in sorted(OUT.glob("DONE-B*.md")):
        m = NAME_PAT.match(p.name)
        if not m:
            continue
        txt = p.read_text(encoding="utf-8", errors="replace")
        eas = {int(x.group(1), 16) for x in EA_PAT.finditer(txt)}
        if not eas:
            unmatched.append((p.name, "无 EA"))
            continue
        best_key, best_score = None, 0.0
        for key, qeas in key2eas.items():
            if not qeas:
                continue
            inter = len(eas & qeas)
            score = inter / len(eas)
            if score > best_score:
                best_key, best_score = key, score
        if best_key and best_score >= 0.80:
            rest = m.group(2)
            plans.append((p, OUT / f"DONE-ck-{best_key}-{rest}.md", best_score))
        else:
            unmatched.append((p.name, f"最佳匹配 {best_score:.0%}"))

    print("=== 计划重命名 %d 个 ===" % len(plans))
    for src, dst, sc in plans:
        print("  %.0f%%  %s\n         -> %s" % (sc * 100, src.name, dst.name))

    if unmatched:
        print("\n=== 无法匹配（保留原名）%d 个 ===" % len(unmatched))
        for n, why in unmatched:
            print("  %s  (%s)" % (n, why))

    # 执行
    done = 0
    for src, dst, _ in plans:
        if dst.exists():
            print("  ★ 目标已存在，跳过: %s" % dst.name)
            continue
        src.rename(dst)
        done += 1
    print("\n实际重命名 %d 个" % done)


if __name__ == "__main__":
    main()
