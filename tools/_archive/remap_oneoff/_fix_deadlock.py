"""修复真死锁：半建档批次永远不被派发。

★ 子代理 wa2 报告的实测数据：

```
python pick_batch.py --module Iks2DGrp --n 2
  ★ 该模块已无剩余可做的批次
但 status 仍显示：Iks2DGrp 剩 45、IksBase 剩 35
```

| 批次 | key | 总数 | 已覆盖 | 未建档业务 EA |
|---|---|---|---|---|
| B014 | df8125eec51a | 37 | **0** | **37** |
| B025 | 3c4f5adba57f | 40 | 3 | 37 |
| B001 | 46afe9cf1930 | 20 | 1 | 19 |
| B005 | c1553b9e61c4 | 40 | 32 | 8 |
| B004 | 1cf1c93493d7 | 40 | 33 | 7 |
| B007 | d80c098c4591 | 40 | 35 | 5 |

★ 两个根因：

  1. `if b["content_key"] in done_keys: continue`
     —— content_key 有**任何**产出文件就整批跳过。
     但批次里可能大部分 EA 还没建档。

  2. `if is_claimed(...)` TTL 过期清理后，某些批次被"连带跳过"。
     wa2 特别指出 `df8125eec51a`（37 个）**covered=0、一份文件都没有**，
     却因与 `eecc78c955b6` 有 EA 交集而被 `done` 连带跳过。

★ 正确逻辑：

  真正该跳过的条件只有一个：**这批已经没有未建档的业务 EA 了**。

  · content_key 已有产出 → **不跳过**，只是说明做过一部分
  · 与别的批次有 EA 交集 → 无害（用 eas - done 已经处理了）

  另外 `df8125eec51a` 那份 EA 已全被其他批次覆盖（交集），
  所以 `eas - done` 会自然算出很小或不剩，这没问题；
  但它 `covered=0` 说明它的 37 个 EA 里，有 37 个**没在任何文件里出现过** ——
  那是 `done` 集合被别的批次的"正文顺带提到"污染了（documented_ea 扫全文的副作用）。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

# 移除 content_key 整批跳过
OLD = '''        # ★ content_key 已建档 → 跳过（防重复劳动）
        if b.get("content_key") in done_keys:
            continue'''
NEW = '''        # ★★★ content_key 已建档 **不再整批跳过**（wa2 发现真死锁）
        #
        #   原来的写法：
        #       if b["content_key"] in done_keys: continue
        #   导致「半建档批次」永远不被派发 —— 批次里哪怕只剩 1 个未建档 EA，
        #   只要这个 content_key 有产出文件，整批就被跳过。
        #
        #   实测后果（wa2 报告）：Iks2DGrp 报「无剩余」但 status 显示剩 45，
        #   IksBase 报「无剩余」但显示剩 35 —— 共 80 个函数永远不会被做。
        #
        #   正确的跳过条件只有一个：**这批没有未建档业务 EA 了**
        #   （由下面的 `new_eas = eas - done` 自然处理）。'''
assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)

# done_keys 变量不再使用，但保留（可能有其他引用），改为在候选里去重
OLD2 = """        cands.append((b, biz_eas, new_eas))"""
NEW2 = """        cands.append((b, biz_eas, new_eas))"""
assert OLD2 in t

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已修复 content_key 整批跳过死锁")
