"""修正 SKILL.md 的小节顺序：按 3.0.N 数值升序，重复编号保留最后一个。"""
import re
from pathlib import Path

p = Path(r"D:\ga_remake\.agents\skills\re-cataloging\SKILL.md")
t = p.read_text(encoding="utf-8")

lines = t.splitlines(keepends=True)

# 找出所有 "### 3.0.N" 的起始行
starts = []
for i, ln in enumerate(lines):
    m = re.match(r"^### (3\.0\.\d+)\b", ln)
    if m:
        starts.append((i, int(m.group(1).split(".")[-1])))

if not starts:
    raise SystemExit("没找到小节")

# 头部 = 第一个小节之前的所有内容
head_end = starts[0][0]
prefix = "".join(lines[:head_end])

# 切出每一节（到下一个 ### 3.0.N 或文末）
sections = []
for idx, (ln_no, num) in enumerate(starts):
    end = starts[idx + 1][0] if idx + 1 < len(starts) else len(lines)
    body = "".join(lines[ln_no:end])
    sections.append((num, body))

# 去重：同编号保留最后一个（内容最新）
by_num = {}
for num, body in sections:
    by_num[num] = body   # 后出现的覆盖前面的

ordered = [by_num[n] for n in sorted(by_num)]
out = prefix + "".join(ordered)
p.write_text(out, encoding="utf-8")

heads = re.findall(r"^### (3\.0\.\d+)", out, re.M)
print("小节数:", len(heads))
print("顺序:", heads)
nums = [int(h.split(".")[-1]) for h in heads]
print("严格升序:", nums == sorted(nums))
print("无重复:", len(nums) == len(set(nums)))
