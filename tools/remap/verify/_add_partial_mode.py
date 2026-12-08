"""给 pick_batch 加 --partial：输出部分完成批次里的剩余 EA 子集。

★ 子代理 wa7 发现的问题（我核实确认）：

  `pick_batch` 报「该模块已无剩余可做的批次」，
  但 `--status` 显示 GA_chs 还有 65 个未建档。

  根因：pick_batch 的设计是「按队列批次派发」，
  而**部分完成的批次**（批次里有些 EA 已建档、有些没有）
  从来不会被派发 —— 因为剩余的 EA 不构成一个完整批次。

  实测（wa7）：
    队列 GA_chs 共 46 批 / 1,586 EA
    已完全完成 38 批
    **未建档 94 个 EA，散落在 8 个「部分完成」批次里**
    扣掉不可取证后 = 65 个真实剩余

  → 这是收尾阶段的**结构性障碍**：剩余数永远不会下降。

★ 修法：新增 `--partial` 模式。
  当常规候选为空时，改为输出「部分完成批次里的剩余 EA 子集」，
  并标注这些 EA 原本属于哪个 content_key。

  用法：
    python pick_batch.py --module GA_chs --n 2 --partial
  或者不传 --partial 但常规候选为空时自动降级（更好）。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

# 1) 加参数
OLD = '    ap.add_argument("--min-size", type=int, default=3)  # 碎片批次阈值'
NEW = ('    ap.add_argument("--min-size", type=int, default=3)  # 碎片批次阈值\n'
       '    ap.add_argument("--partial", action="store_true",\n'
       '                    help="输出部分完成批次里的剩余 EA 子集（收尾阶段用）")')
assert OLD in t, "参数锚点未找到"
t = t.replace(OLD, NEW, 1)

# 2) 在 picked 为空时降级到 partial 模式
OLD2 = """    picked = cands[args.skip: args.skip + args.n]
    if not picked:
        print("★ 该模块已无剩余可做的批次（已扣除已建档 EA 与 thunk）")
        return"""
NEW2 = '''    picked = cands[args.skip: args.skip + args.n]

    # ★ 常规候选为空 → 降级到「部分完成批次」模式（wa7 发现的收尾障碍）
    if not picked:
        partial = []
        for b in q["batches"]:
            if b["module"] not in mods:
                continue
            eas = {int(e, 16) for e in b["eas"]}
            if not eas:
                continue
            # 只取「部分完成」的：有已建档、也有剩余
            new_eas = eas - done
            if not new_eas:
                continue          # 全做完了，跳过
            if len(new_eas) == len(eas):
                continue          # 完全没动过 —— 常规模式会处理，不该走到这里
            biz = new_eas - thunks - invisible
            if len(biz) < 1:
                continue
            partial.append((b, biz, new_eas))

        if partial:
            partial.sort(key=lambda x: -len(x[1]))
            picked = partial[args.skip: args.skip + args.n]
            print("=" * 66)
            print("★ 常规批次已全部完成，以下是「部分完成批次」的剩余 EA 子集")
            print("  （这些 EA 散落在已部分建档的批次里，无法组成完整批次）")
            for b, biz_eas, _ne in picked:
                print()
                print("原批次     : %s (B%s)" % (
                    b["content_key"], b.get("id", "?")))
                print("模块       : %s" % b["module"])
                print("剩余业务EA : %d" % len(biz_eas))
                print("EA 列表    :")
                for e in sorted(biz_eas):
                    print("   0x%08X" % e)
            print()
            print("★ 请按上述 EA 子集建档，文件名用原 content_key。")
            return
        print("★ 该模块已无剩余可做的批次（已扣除已建档 EA 与 thunk）")
        return'''
assert OLD2 in t, "降级逻辑锚点未找到"
t = t.replace(OLD2, NEW2, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已加 --partial 降级模式")
