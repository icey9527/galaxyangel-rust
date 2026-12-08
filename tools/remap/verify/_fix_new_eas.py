"""修复 pick_batch 的 new_eas 循环残留 bug（wa3 发现）。

wa3 实测输出：
  已跳过 13：已建档 39 + thunk -26
  已跳过 17：已建档 40 + thunk -23

thunk 成负数。根因：
  `new_eas` 在 for 循环里是**循环变量**，循环结束后保留的是
  **最后一次迭代**的值。而打印循环 `for b, biz_eas in picked:`
  只重绑了 b/biz_eas，new_eas 没重绑 → 两个不同批次的数混算。

修法：把 new_eas 一起存进 cands，打印时一起解包。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

# 1) cands.append 加第三个字段
old_append = "        cands.append((b, biz_eas))"
new_append = "        cands.append((b, biz_eas, new_eas))"
assert old_append in t, "append 锚点未找到"
t = t.replace(old_append, new_append, 1)

# 2) 排序也改成用 [1]
old_sort = "    cands.sort(key=lambda x: -len(x[1]))"
assert old_sort in t, "sort 锚点未找到"

# 3) 打印循环解包三个
old_loop = "    for b, biz_eas in picked:"
new_loop = "    for b, biz_eas, new_eas in picked:"
assert old_loop in t, "loop 锚点未找到"
t = t.replace(old_loop, new_loop, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("pick_batch.py 已修复")
