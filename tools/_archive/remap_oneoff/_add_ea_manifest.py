"""让 pick_batch 落盘一份显式 EA 清单，worker 照单作业，杜绝「整批 vs 子集」混淆。

★ 子代理 wa3 报告（我确认是系统性缺陷，不是个例）：

  它按 `content_key` 反查 queue.json 的整批 `eas`，但 pick_batch 给的是
  **筛选后的子集**（`eas - 已建档 - thunks - 不可取证`）。

  后果：
    cd2ca2c25399：多写 2 个不属于本批的函数，**漏写 23 个**
    e7ffbc1b30bb：多写 1 个，漏写 1 个

  它自己的诊断：
  > 根因：`queue.json` 的 `eas` 是整批，`pick_batch` 给的是
  > `eas - 已建档 - thunks`。我的脚本用前者，两者不一致时没对账。
  > 这个错误与你指出的「预先填估算数、事后没对账」是同一类问题：
  > **我信任了一个未经验证的中间变量。**

★ 修法：pick_batch 每次派发时，把**确切的 EA 清单**写进
  `.claims/<content_key>.eas.txt`（一行一个 EA），
  并在输出里明确提示「照本文件作业，不要自己按 content_key 反查 queue.json」。

  这样 worker 只有一个权威来源，没有第二种解释。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

OLD = """    picked = cands[args.skip: args.skip + args.n]
"""
NEW = """    picked = cands[args.skip: args.skip + args.n]

    # ★ 把确切 EA 清单落盘（防止 worker 按 content_key 反查 queue.json 的整批）
    def _dump_manifest(key: str, eas: set) -> Path:
        d = R / ".claims"
        d.mkdir(exist_ok=True)
        mp = d / (key + ".eas.txt")
        mp.write_text(
            "\\n".join("0x%08X" % e for e in sorted(eas)) + "\\n",
            encoding="utf-8")
        return mp
"""
assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)

# 在常规派发输出里加清单提示 + 落盘
OLD2 = '''        print("-" * 66)
        print("合计 %d 批 / %d 个业务函数" % (len(picked), total))'''
NEW2 = '''        print("-" * 66)
        print("合计 %d 批 / %d 个业务函数" % (len(picked), total))
        print()
        print("★★ EA 清单已落盘，请照单作业，不要自己按 content_key 反查 queue.json：")
        for b, biz_eas, _ne in picked:
            mp = _dump_manifest(b["content_key"], biz_eas)
            print("   %s  →  %s" % (b["content_key"], mp.name))'''
if OLD2 in t:
    t = t.replace(OLD2, NEW2, 1)

# partial 模式也落盘
OLD3 = """            print()
            print("★ 请按上述 EA 子集建档，文件名用原 content_key。")
            return"""
NEW3 = """            print()
            print("★★ EA 清单已落盘，请照单作业：")
            for b, biz_eas, _ne in picked:
                mp = _dump_manifest(b["content_key"], biz_eas)
                print("   %s  →  %s" % (b["content_key"], mp.name))
            print()
            print("★ 请按上述 EA 子集建档，文件名用原 content_key。")
            return"""
if OLD3 in t:
    t = t.replace(OLD3, NEW3, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已加 EA 清单落盘")
