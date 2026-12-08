"""用与 pick_batch 完全一致的口径统计真实建档覆盖率。

★ 教训（本轮我自己犯的错）：
  我用 `0x%08X`（8 位补零）去搜文档，而 worker 写的标题多是
  `### 0x40DA30`（6 位，不补零）。结果误报"29 个未建档"，
  实际它们全部已建档（在 DONE-ck-e7ffbc1b30bb-EXE-ui_event_ceffect_d3dx8.md
  的 L84/L163/L323 等位置）。

  → 任何「是否已建档」的判断都必须复用 pick_batch.documented_ea()，
    不要自己写正则。这是第三次因自造匹配逻辑误判（B87/B93 之后）。

★ 本脚本给出：
  1. 每个模块的 business 总数 / 已建档数 / 未建档数
  2. 未建档 EA 的完整清单（含大小、符号名、所在批次、是否 thunk/invisible）
  3. 结论：队列口径 vs 全库口径是否一致
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, r"D:\ga_remake\tools\remap")
import pick_batch as P

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    done = P.documented_ea()
    thunks = P.thunk_ea()
    try:
        invisible = P.load_invisible()
    except Exception:
        invisible = set()
    q = json.loads(P.QUEUE.read_text(encoding="utf-8"))

    # EA -> 所在批次
    ea2batch = {}
    for b in q["batches"]:
        for e in b["eas"]:
            ea2batch[int(e, 16)] = (b["content_key"], b["module"])

    print("已建档 EA 总数 (pick_batch.documented_ea): %d" % len(done))
    print("thunk: %d    invisible: %d" % (len(thunks), len(invisible)))
    print()

    print("%-12s %9s %9s %9s %9s" % ("模块", "business", "已建档", "thunk/inv", "真未建档"))
    tot = [0, 0, 0, 0]
    missing_all = []
    for mod in sorted(m["modules"]):
        fs = m["modules"][mod]["functions"]
        biz = [f for f in fs if f["kind"] == "business"]
        d = t = mi = 0
        for f in biz:
            ea = int(f["ea"], 16)
            if ea in done:
                d += 1
            elif ea in thunks or ea in invisible:
                t += 1
            else:
                mi += 1
                missing_all.append((mod, f, ea2batch.get(ea)))
        print("%-12s %9d %9d %9d %9d" % (mod, len(biz), d, t, mi))
        tot[0] += len(biz); tot[1] += d; tot[2] += t; tot[3] += mi
    print("%-12s %9d %9d %9d %9d" % ("合计", *tot))
    print()

    if missing_all:
        print("=== 真未建档（%d 个）===" % len(missing_all))
        for mod, f, bt in sorted(missing_all, key=lambda x: -x[1]["size"]):
            ea = int(f["ea"], 16)
            print("  %-10s 0x%08X %6d B %-9s %-34s 批次=%s" % (
                mod, ea, f["size"], f["kind"],
                (f.get("old_name") or "")[:32],
                bt[0] if bt else "不在队列"))
    else:
        print("★ 全库 3,732 个业务函数 100% 已建档 —— 队列口径与全库口径一致。")

    # 队列覆盖检查：队列总数 vs business 总数
    qea = set()
    for b in q["batches"]:
        for e in b["eas"]:
            qea.add(int(e, 16))
    all_ea = set()
    for mod in m["modules"]:
        for f in m["modules"][mod]["functions"]:
            all_ea.add(int(f["ea"], 16))
    print()
    print("=== 队列覆盖 ===")
    print("  队列 EA 数: %d" % len(qea))
    print("  全库 EA 数: %d" % len(all_ea))
    print("  全库有而队列无: %d" % len(all_ea - qea))
    biz_all = {int(f["ea"], 16) for mod in m["modules"]
               for f in m["modules"][mod]["functions"] if f["kind"] == "business"}
    print("  业务函数不在队列: %d" % len(biz_all - qea))
    if biz_all - qea:
        for ea in sorted(biz_all - qea)[:10]:
            print("     0x%08X" % ea)


if __name__ == "__main__":
    main()
