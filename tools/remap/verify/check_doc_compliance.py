from pathlib import Path
import re, json

OUT = Path(r"D:\ga_remake\docs\re_map\02-batches\out")
QUEUE = Path(r"D:\ga_remake\docs\re_map\02-batches\queue.json")

q = json.loads(QUEUE.read_text(encoding="utf-8"))

# --- 1. 找不合规文件（缺 ### 逐 EA 小节）---
print("=== 不合规文档（缺逐 EA `###` 小节）===")
bad = []
for f in sorted(OUT.glob("DONE-*.md")):
    t = f.read_text(encoding="utf-8", errors="replace")
    n = len(re.findall(r"(?m)^### ", t))
    m = re.match(r"DONE-ck-([0-9a-f]+)-", f.name)
    if not m:
        continue
    ck = m.group(1)
    # 该批次的 EA 数
    tot = 0
    for b in q["batches"]:
        if b.get("content_key") == ck:
            tot = len(b["eas"])
            break
    if n == 0 and tot > 0:
        bad.append((f.name, ck, tot, n, f.stat().st_size))

for name, ck, tot, n, sz in bad:
    print("  %-72s 批次 %d EA / ### %d 个 / %d B" % (name, tot, n, sz))

# --- 2. 同一 content_key 多份文件 ---
print("\n=== 同一 content_key 有多份文件 ===")
by_ck = {}
for f in OUT.glob("DONE-*.md"):
    m = re.match(r"DONE-ck-([0-9a-f]+)-", f.name)
    if m:
        by_ck.setdefault(m.group(1), []).append(f.name)
for ck, names in sorted(by_ck.items()):
    if len(names) > 1:
        print("  %s (%d 份):" % (ck, len(names)))
        for n in names:
            print("     ", n)

# --- 3. EA 全覆盖检查（每个批次的 EA 是否都在某份文档里有 ### 小节）---
print("\n=== EA 覆盖抽查（前 5 个缺失）===")
covered = set()
for f in OUT.glob("DONE-*.md"):
    t = f.read_text(encoding="utf-8", errors="replace")
    for m in re.finditer(r"(?m)^#{2,3}.*?(0x[0-9A-Fa-f]{8}|\b([0-9A-Fa-f]{8})\b)", t):
        covered.add(m.group(1).lower().replace("0x", ""))

missing = 0
for b in q["batches"]:
    for e in b["eas"]:
        k = e.lower().replace("0x", "").lstrip("0")
        if k not in covered and e.lower().replace("0x", "") not in covered:
            if missing < 5:
                print("  缺: 批次 %s / EA 0x%s" % (b["content_key"], e))
            missing += 1
print("  合计缺失（文档标题级）:", missing)
