"""给子代理用的批次挑选工具：按模块列出未完成批次，输出可直接粘贴的任务信息。

用法：
    python tools/remap/pick_batch.py --module Iks2DGrp --n 2
    python tools/remap/pick_batch.py --module GA_chs --n 2 --skip 2
    python tools/remap/pick_batch.py --status          # 全部模块概况

设计目的：批次 ID 会随重排漂移（SKILL §3.0.15），所以挑选**以 EA 集合为准**：
  1. 扫 out/*.md 收集所有已建档 EA
  2. 队列里某批次的 eas 若与已建档 EA 有交集 → 视为已做（或部分做了）
  3. 只输出完全未动的批次，并给出 content_key（不随重排漂移）
"""
import argparse
import json
import re
import sys as _sys
_sys.path.insert(0, str(__import__("pathlib").Path(__file__).parent))
from claim import claim as claim, is_claimed
from pathlib import Path

R = Path(__file__).resolve().parents[2]
QUEUE = R / "docs" / "re_map" / "02-batches" / "queue.json"
OUT = R / "docs" / "re_map" / "02-batches" / "out"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

HEAD = re.compile(
    r"^#{2,4}\s+(?:\d+(?:\.\d+)*\s+)?`?(0x[0-9A-Fa-f]{6,8})`?", re.M)

# queue 里的模块名可能是 GA_chs，而 asm/伪C 里是 GA_chs
ALIAS = {
    "GA_chs": ["GA_chs", "GA_chs_window"],
    "GA_chs_window": ["GA_chs_window", "GA_chs"],
}


def documented_ea_by_module() -> tuple:
    """返回 (全局已建档 EA 集合, {(module, ea)} 精确集合)。

    ★ 跨模块地址碰撞（wa7 发现，我核实）：

      IksApp   EA 范围 0x620E1000..0x620F606E
      Iks2DGrp EA 范围 0x62081000..0x6210A1C6
      **IksApp 完全落在 Iks2DGrp 区间内**

      实测 2 个 EA 碰撞（同地址是两个不同函数）：
        0x620E1F00  IksApp 51 B / Iks2DGrp 224 B
        0x620E2110  IksApp 284 B / Iks2DGrp 5 B

      原来 `documented_ea()` 不分模块 → 建档一边就让另一边永不派发。

    ★ 保守策略：无法解析模块标签的老文档，其 EA 仍进全局集合。
    """
    ANY_EA = re.compile(r"\b0x([0-9A-Fa-f]{8})\b")
    global_ea = set()
    by_mod = set()
    # 模块别名：文件名里可能用 GA_chs，queue 里是 GA_chs 实际 key
    for p in OUT.glob("*.md"):
        try:
            txt = p.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        eas = set()
        for x in ANY_EA.findall(txt):
            try:
                eas.add(int(x, 16))
            except ValueError:
                pass
        global_ea |= eas
        m2 = re.match(r"DONE-ck-[0-9a-fA-F]+-([A-Za-z0-9_]+)-", p.name)
        if m2:
            modtag = m2.group(1)
            for e in eas:
                by_mod.add((modtag, e))
    return global_ea, by_mod


def documented_ea() -> set:
    """从已建档文件里提取所有 EA。

    ★★★ 修 bug（子代理 wa2 发现，我复核确认）：
      原来只认 `### \\`0x...\\`` 这种**标题**形式。
      但很多 worker 把 EA 写在**表格**里（`| 0x6209F4BA | ... |`），
      `documented_ea()` 收集不到 → 队列以为那批完全没动 → **重复派发**。

      wa2 实测后果：
        · 它上轮的 5 个批次（`12f8276bd730` 等）从未被登记
        · 这轮派给它的 `a5bc5776f46c` 是上轮 `12f8276bd730` 的**真子集**
        · 更早的 `76a75fa10b36` 导致 B021 被派了第二次

      → 现在用**两套模式**：标题 + 任意位置的 `0x________` 全地址。
        后者会多收一些「正文里顺带提到的地址」，但那个方向的误判是安全的
        （宁可多认为已做，也不要重复劳动）。
    """
    done = set()
    # 只认 8 位十六进制的完整地址，避免把 `0x20` 这种数值当成 EA
    ANY_EA = re.compile(r"\b0x([0-9A-Fa-f]{8})\b")
    for p in OUT.glob("*.md"):
        try:
            t = p.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        # 标题形式（原有逻辑）
        for m in HEAD.finditer(t):
            done.add(int(m.group(1), 16))
        # ★ 表格/正文形式（新增）
        for m in ANY_EA.finditer(t):
            done.add(int(m.group(1), 16))
    return done


def done_content_keys() -> set:
    """从已建档文件名里提取 content_key。

    ★ 修 bug（wa5 报告）：早期只按 EA 判断「已做」，但同名 content_key
      可能被两个代理同时领到（wa5 与 wa6 都做了 5b63986c7e75）。
      文件名里的 `ck-<key>` 是权威记录，必须一并用来去重。
    """
    keys = set()
    for p in OUT.glob("*.md"):
        m = re.search(r"ck-([0-9a-f]{12})-", p.name)
        if m:
            keys.add(m.group(1))
    return keys


def thunk_ea() -> set:
    """读 master.json，收集 kind=thunk 的 EA。

    ★ 修 bug（wa5 报告）：切批前没去掉 thunk，导致
      `ca3c1fa34734` 里 12/19、`cf035851cf9e` 里 6/25 都是导入跳板，
      有效产出直接打对折。
    """
    try:
        m = json.loads(MASTER.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return set()
    out = set()
    for mm in m.get("modules", {}).values():
        for f in mm.get("functions", []):
            if f.get("kind") == "thunk":
                try:
                    out.add(int(str(f["ea"]), 16))
                except (ValueError, TypeError):
                    pass
    return out


def load_invisible() -> set:
    """不可取证的 EA（asm 与伪 C 都读不到函数体）。

    ★ 子代理 wa1 实测：Iks3DGrp 有 491 个（26.4%）EA 在 asm 里只有
      「被调用的符号名」，没有独立 proc 头，函数体完全读不到。
      派给 worker 只能标 unread，纯浪费。
    """
    p = R / "docs" / "re_map" / "00-raw_inventory" / "_asm_visible.json"
    if not p.exists():
        return set()
    try:
        d = json.loads(p.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return set()
    out = set()
    for mod, info in d.items():
        for e in info.get("invisible_eas", []):
            try:
                out.add(int(e, 16))
            except (ValueError, TypeError):
                pass
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--module")
    ap.add_argument("--n", type=int, default=2)
    ap.add_argument("--skip", type=int, default=0)
    ap.add_argument("--status", action="store_true")
    ap.add_argument("--min-size", type=int, default=0)
                    # 0 = 自动（模块剩余 <=10 时用 1，否则用 3）
    ap.add_argument("--partial", action="store_true",
                    help="输出部分完成批次里的剩余 EA 子集（收尾阶段用）")
    args = ap.parse_args()

    q = json.loads(QUEUE.read_text(encoding="utf-8"))
    done = documented_ea()
    done_keys = done_content_keys()
    thunks = thunk_ea()
    invisible = load_invisible()

    if args.status:
        from collections import Counter
        tot, dn = Counter(), Counter()
        for b in q["batches"]:
            tot[b["module"]] += 1
            eas = {int(e, 16) for e in b["eas"]}
            if eas and eas <= done:
                dn[b["module"]] += 1
        print("已建档 EA 总数:", len(done))
        print("%-14s %8s %8s" % ("模块", "完成/总批", "剩余业务函数"))
        for m in tot:
            # ★ 与选批口径保持一致：剩余 = Σ(批次EA - 已建档 - thunk)
            rem = 0
            for b in q["batches"]:
                if b["module"] != m:
                    continue
                eas = {int(e, 16) for e in b["eas"]}
                rem += len((eas - done) - thunks - invisible)
            print("%-14s %4d/%-4d %8d" % (m, dn[m], tot[m], rem))
        print()
        print("注：「完成/总批」= 整批EA全部已建档的批次数（严格口径）")
        print("    「剩余业务函数」= 扣掉已建档EA、thunk 与不可取证EA后的真实剩余量")
        print("    「不可取证」= asm/伪C 里读不到函数体（Iks3DGrp 有 491 个）")
        return

    mods = ALIAS.get(args.module, [args.module]) if args.module else list(
        {b["module"] for b in q["batches"]})

    cands = []
    for b in q["batches"]:
        if b["module"] not in mods:
            continue
        eas = {int(e, 16) for e in b["eas"]}
        if not eas:
            continue

        # ★★★ 修 bug（子代理 wa8 发现，我复核确认）：原来写的是
        #       `if eas & done: continue`
        #     即「批次里只要有 1 个 EA 已建档，整批 40 个就跳过」。
        #     队列重切分后几乎每批都混入几个做过的函数，结果**所有批次
        #     都被判"已动过"**，IksSnd/IksApp 永远报「无未动批次」。
        #
        #     实测（wa8 复现）：
        #       IksSnd B119 size=40 inter=2  SKIP → 其实还有 38 个没做
        #       IksSnd B121 size=27 inter=17 SKIP → 还有 10 个没做
        #       IksApp B110 size=40 inter=19 SKIP → 还有 21 个没做
        #
        #     正确做法：取 **eas - done** 作为剩余量，再扣掉 thunk。
        new_eas = eas - done
        if not new_eas:
            continue        # 真的全做完了才跳
        # ★★★ content_key 已建档 **不再整批跳过**（wa2 发现真死锁）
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
        #   （由下面的 `new_eas = eas - done` 自然处理）。
        # ★★★ 认领锁（子代理 wa1 实测发现必须要有）：
        #   `8ae29b113685` 曾被 **4 个 worker** 同时做，浪费 75% 算力。
        #   `a5bc5776f46c` 被 2 个 worker 做。
        #   根因：EA 只有在 worker 写完文件后才出现在 out/*.md 里，
        #   同一时间窗口内选批的 worker 看到的都是"未做"。
        #   → 用 .claims/<content_key>.json 做互斥认领。
        if is_claimed(b["content_key"]):
            continue
        # ★ 过滤 thunk 和不可取证 EA
        biz_eas = new_eas - thunks - invisible
        if len(biz_eas) < args.min_size:
            continue
        if len(biz_eas) < len(new_eas) * 0.5:
            # 剩余部分 thunk 过半 → 这批量价值低，跳过
            continue
        cands.append((b, biz_eas, new_eas))

    # ★ 按「剩余未做业务 EA 数」降序排，优先做收益大的批次
    cands.sort(key=lambda x: -len(x[1]))

    # ★ 自动 min-size：收尾期（该模块剩余总量 <= 10）用 1，否则用 3
    _ms = args.min_size
    if _ms <= 0:
        _ms = 1 if sum(len(c[1]) for c in cands) <= 10 else 3
    cands = [c for c in cands if len(c[1]) >= _ms]

    picked = cands[args.skip: args.skip + args.n]

    # ★ 把确切 EA 清单落盘（防止 worker 按 content_key 反查 queue.json 的整批）
    def _dump_manifest(key: str, eas: set) -> Path:
        d = R / ".claims"
        d.mkdir(exist_ok=True)
        mp = d / (key + ".eas.txt")
        mp.write_text(
            "\n".join("0x%08X" % e for e in sorted(eas)) + "\n",
            encoding="utf-8")
        return mp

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
            # ★ 降级模式也必须过认领（wa4 发现这里漏了）
            if is_claimed(b["content_key"]):
                continue
            partial.append((b, biz, new_eas))

        if partial:
            partial.sort(key=lambda x: -len(x[1]))
            picked = partial[args.skip: args.skip + args.n]
            # ★ 真正占锁
            for _b, _biz, _ne in picked:
                claim(_b["content_key"], len(_biz))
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
            print("★★ EA 清单已落盘，请照单作业：")
            for b, biz_eas, _ne in picked:
                mp = _dump_manifest(b["content_key"], biz_eas)
                print("   %s  →  %s" % (b["content_key"], mp))
            print()
            print("★ 请按上述 EA 子集建档，文件名用原 content_key。")
            return
        print("★ 该模块已无剩余可做的批次（已扣除已建档 EA 与 thunk）")
        return

    print("=" * 66)
    for b, biz_eas, new_eas in picked:
        # ★ 立即认领，防止其他 worker 撞车
        got = _claim_ck(b["content_key"], b["module"], f"{len(biz_eas)} EA")
        if not got:
            print("⚠ 认领失败（刚被别人抢走）:", b["content_key"])
        b["_claimed"] = got
        print("批次 ID   :", b["id"], "(会漂移，别写进文件名)")
        print("content_key:", b["content_key"], "  ← 稳定标识")
        print("模块      :", b["module"])
        print("功能域    :", b["domain"])
        # ★ 修显示 bug（wa3 发现）：原式 len(b['eas'])-len(biz_eas)
        #   得到的是「已建档 + thunk」，却全标成 thunk，会误导 worker。
        n_doc = len(b["eas"]) - len(new_eas)      # 已建档
        n_thunk = len(new_eas) - len(biz_eas)      # 真 thunk
        print("函数数    : %d（已跳过 %d：已建档 %d + thunk %d）"
              % (len(biz_eas), n_doc + n_thunk, n_doc, n_thunk))
        print("EA 列表   :")
        for e in sorted(biz_eas):
            print("   0x%08X" % e)
        print("-" * 66)
    print("合计 %d 批 / %d 个业务函数"
          % (len(picked), sum(len(x[1]) for x in picked)))


if __name__ == "__main__":
    main()
