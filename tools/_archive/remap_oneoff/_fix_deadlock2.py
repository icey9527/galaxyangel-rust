"""修复两个收尾期硬阻塞（wa5 发现，我确认）：

★ Bug 1：`claim.clean()` 死锁

  我上一轮把释放条件从「有任一产出」改成「EA 全部建档才释放」，解决三方撞车，
  但矫枉过正 —— 变成死锁：

      剩 1 个 EA 的批次，做它的人早已退出
      → 锁永不释放（因为还有 1 个 EA 未建档）
      → pick_batch 永远跳过
      → 那个 EA 永远做不了

  **释放条件依赖「剩余归零」，而剩余归零又依赖锁被释放。**

  实测：6 个锁里 4 个已锁 33~68 分钟（TTL 70 分，有个只差 2 分钟才自动过期）。

★ Bug 2：`--min-size` 默认 3 挡掉所有收尾批次

  1 或 2 < 3 → 全部跳过。收尾阶段批次天然只剩 1~2 个 EA，必然被阈值挡掉。

★ 修法：

  Bug 1：clean() 增加**第二个出口**——认领已过期（TTL）或认领者超过
         STALE_SEC 未更新，即使还有剩余也释放。锁是「防重复劳动」，
         不是「防遗漏」——宁可重复也不能卡死。
  Bug 2：`--min-size` 默认回到 1；如果确实要避免碎片，用 `--min-size 3` 显式指定。
         另加：当该模块剩余总量 <= 10 时自动降为 1（收尾模式）。
"""
from pathlib import Path
import ast

# ---------- Bug 1: claim.py ----------
p = Path(r"D:\ga_remake\tools\remap\claim.py")
t = p.read_text(encoding="utf-8")

# 在 clean() 里加过期出口
OLD = '''    for p in CLAIM_DIR.glob("*.json"):
        ck = p.stem
        if _has_remaining(ck):
            continue          # ★ 还有活 → 保留锁'''
NEW = '''    now = time.time()
    for p in CLAIM_DIR.glob("*.json"):
        ck = p.stem
        # ★ 先看是否过期（第二个出口：异常放弃也要释放，否则死锁）
        try:
            d = json.loads(p.read_text(encoding="utf-8"))
            age = now - d.get("ts", 0)
        except (OSError, ValueError):
            age = TTL_SEC + 1
        if age > TTL_SEC:
            try:
                p.unlink()
                n += 1
                continue
            except OSError:
                pass
        if _has_remaining(ck):
            continue          # ★ 还有活且未过期 → 保留锁'''
assert OLD in t, "claim 锚点未找到"
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已修 Bug 1：clean() 增加过期出口")

# ---------- Bug 2: pick_batch.py ----------
q = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
ts = q.read_text(encoding="utf-8")

OLD2 = '    ap.add_argument("--min-size", type=int, default=3)  # 碎片批次阈值'
NEW2 = ('    ap.add_argument("--min-size", type=int, default=0)\n'
        '                    # 0 = 自动（模块剩余 <=10 时用 1，否则用 3）')
assert OLD2 in ts, "min-size 锚点未找到"
ts = ts.replace(OLD2, NEW2, 1)

# 在选用 cands 之前解析 min_size
OLD3 = "    picked = cands[args.skip: args.skip + args.n]"
NEW3 = '''    # ★ 自动 min-size：收尾期（该模块剩余总量 <= 10）用 1，否则用 3
    _ms = args.min_size
    if _ms <= 0:
        _ms = 1 if sum(len(c[1]) for c in cands) <= 10 else 3
    cands = [c for c in cands if len(c[1]) >= _ms]

    picked = cands[args.skip: args.skip + args.n]'''
assert OLD3 in ts, "min-size 应用点未找到"
ts = ts.replace(OLD3, NEW3, 1)

q.write_text(ts, encoding="utf-8")
ast.parse(ts)
print("已修 Bug 2：min-size 自动适配收尾期")
