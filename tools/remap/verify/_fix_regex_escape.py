from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

BAD = 'ANY_EA = re.compile(r"\\\\b0x([0-9A-Fa-f]{8})\\\\b")'
GOOD = 'ANY_EA = re.compile(r"\\b0x([0-9A-Fa-f]{8})\\b")'

assert BAD in t, "没找到被破坏的正则"
t = t.replace(BAD, GOOD, 1)
p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已修复正则转义")
