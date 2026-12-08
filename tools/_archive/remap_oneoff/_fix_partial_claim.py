"""修复：降级模式（部分完成批次的剩余 EA 子集）没有加认领锁。

★ 子代理 wa4 发现：
> 认领锁在 `--n 2` 常规批次模式生效，**降级到「剩余 EA 子集」模式时似乎没有锁**，
> 这可能是 `wa3` 和我同时拿到同一 content_key 的原因。

★ 核实：确实如此。
  常规模式在 `pick_batch` 的候选构造阶段就 `biz_eas` 已经过 `is_claimed` 过滤，
  而降级分支是我后加的，**没有经过 `is_claimed`**。

★ 后果：多个 worker 拿到同一 content_key 的同一子集 → 重复劳动
  （wa3 和 wa4 各写了一份 `cd2ca2c25399` / `e7ffbc1b30bb`）。

★ 修法：降级分支里也调 `claim()`。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

OLD = """            partial.append((b, biz, new_eas))

        if partial:"""
NEW = """            # ★ 降级模式也必须过认领（wa4 发现这里漏了）
            if is_claimed(b["content_key"]):
                continue
            partial.append((b, biz, new_eas))

        if partial:"""
assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)

# 降级分支里实际 claim
OLD2 = """            partial.sort(key=lambda x: -len(x[1]))
            picked = partial[args.skip: args.skip + args.n]"""
NEW2 = """            partial.sort(key=lambda x: -len(x[1]))
            picked = partial[args.skip: args.skip + args.n]
            # ★ 真正占锁
            for _b, _biz, _ne in picked:
                claim(_b["content_key"], len(_biz))"""
assert OLD2 in t, "锚点2未找到"
t = t.replace(OLD2, NEW2, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("降级模式已加认领锁")
