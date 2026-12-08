#!/usr/bin/env python3
"""批次进度追踪：扫描 out/*.md，回填 queue.json 状态并重生成 PROGRESS.md。

用法：
  python tools/remap/track.py            # 扫描并更新
  python tools/remap/track.py --status   # 只看不写
"""
from __future__ import annotations

import argparse
import json
import re
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
Q = ROOT / "docs" / "re_map" / "02-batches" / "queue.json"
OUT = ROOT / "docs" / "re_map" / "02-batches" / "out"
PROGRESS = ROOT / "docs" / "re_map" / "PROGRESS.md"
SUMMARY = ROOT / "docs" / "re_map" / "01-summaries" / "functions.summary.json"

ORDER = ["IksApp", "IksSnd", "IksBase", "Iks2DGrp", "Iks3DGrp", "GA_chs_window"]


def parse_batch_md(p: Path) -> dict | None:
    """从批次 md 抽出统计数据。"""
    try:
        t = p.read_text(encoding="utf-8")
    except Exception:
        return None
    m = re.search(r"已确认:\s*(\d+)\s*/\s*存疑:\s*(\d+)", t)
    done = int(m.group(1)) if m else None
    doubt = int(m.group(2)) if m else None
    # 统计函数条目数
    entries = len(re.findall(r"^###\s+`0x[0-9A-Fa-f]+`", t, re.M))
    return {"bid": p.stem, "done": done, "doubt": doubt,
            "entries": entries, "mtime": p.stat().st_mtime}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--status", action="store_true")
    args = ap.parse_args()

    q = json.loads(Q.read_text(encoding="utf-8"))
    summ = json.loads(SUMMARY.read_text(encoding="utf-8"))

    OUT.mkdir(parents=True, exist_ok=True)
    found = {}
    bug_batches = []          # 专项批次（BUG1/BUG6/...），不计入队列进度
    documented_ea: set[int] = set()   # ★ 全库已建档的 EA（跨轮次稳定）
    for p in sorted(OUT.glob("*.md")):
        info = parse_batch_md(p)
        # 不论文件名如何（B0xx / DONE-xxx / OLD-xxx），都收集它覆盖的 EA
        try:
            txt = p.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        for m in re.finditer(r"^#{3,4}\s+(?:\d+(?:\.\d+)*\s+)?`?(0x[0-9A-Fa-f]{6,8})`?",
                             txt, re.M):
            documented_ea.add(int(m.group(1), 16))
        if not info:
            continue
        if p.stem.upper().startswith("BUG"):
            bug_batches.append(info)
        elif not p.stem.startswith(("DONE-", "OLD-")):
            found[info["bid"]] = info

    # ★ 批次完成判定改用「EA 是否全部已建档」，不依赖批次 ID（SKILL §3.0.15）
    for b in q["batches"]:
        want = {int(e, 16) for e in b["eas"]}
        if want and want <= documented_ea:
            b["status"] = "done"
            if b["id"] in found:
                b["entries"] = found[b["id"]]["entries"]
                b["doubt"] = found[b["id"]]["doubt"]

    done = [b for b in q["batches"] if b["status"] == "done"]
    print(f"批次完成：{len(done)} / {q['total_batches']}")
    print(f"全库已建档函数（有批次明细的）：{len(documented_ea)}")
    for m in ORDER:
        tot = [b for b in q["batches"] if b["module"] == m]
        dn = [b for b in tot if b["status"] == "done"]
        if tot:
            print(f"  {m:15s} {len(dn):3d}/{len(tot):3d} 批")
    if bug_batches:
        print(f"专项批次已完成：{len(bug_batches)} 个 —— "
              + ", ".join(b["bid"] for b in bug_batches))

    if args.status:
        return

    Q.write_text(json.dumps(q, ensure_ascii=False, indent=1), encoding="utf-8")

    # ---- PROGRESS.md ----
    tot_conf = Counter()
    for m, mm in summ["modules"].items():
        tot_conf.update(mm["counts"])
    total = sum(tot_conf.values())

    # ---- 真实业务覆盖率（R002 后的诚实口径）----
    # 旧口径「覆盖 100%」是误导：模板摘要只含调用计数，无语义。
    import re as _re
    _STATS = _re.compile(r"调用 \d+ 个内部函数|被 \d+ 处调用|薄封装|无内部调用者")
    biz_total = 0
    biz_real = 0
    for _m, _mm in summ["modules"].items():
        for _f in _mm["functions"]:
            if _f.get("kind") != "business":
                continue
            biz_total += 1
            _txt = (_f.get("summary") or "").strip()
            if _txt and not (_STATS.search(_txt) and len(_txt) < 60):
                biz_real += 1

    L = ["# PROGRESS — 全盘建档总进度\n",
         f"> 更新于 {datetime.now().astimezone().strftime('%Y-%m-%d %H:%M')}",
         "> 唯一真相源：`00-raw_inventory/functions.master.json`（事实） + "
         "`01-summaries/functions.summary.json`（摘要）\n",
         "## 阶段完成度\n",
         "| 阶段 | 内容 | 状态 |",
         "|---|---|---|",
         "| Stage 0 | 全量清点 + 调用图 + 虚表 + FLIRT 过滤 | ✅ 完成 |",
         "| Stage 1-A | 每函数一句话基线摘要（自动） | ✅ 完成 |",
         f"| Stage 1-B | 重点函数深度建档（子代理分批） | ⏳ {len(done)}/{q['total_batches']} 批 |",
         "| Stage 1-C | 功能域索引 | ✅ 完成 |",
         "| Stage 2 | Rust 核销（✅/⚠️/❌） | ⬜ 未开始 |",
         "",
         "## 📊 已建档函数（拒绝用批次 ID 统计）\n",
         "> 批次 ID 会随重排漂移（SKILL §3.0.15），所以这里按 **EA 集合**统计。\n",
         "| 指标 | 数值 |",
         "|---|---:|",
         f"| 有批次明细的函数 | **{len(documented_ea)}** |",
         f"| 出现在产出 MD 里的唯一 EA | {len(documented_ea)} |",
         "",
         "## ⚠️ 真实业务函数覆盖率（R002 后的诚实口径）\n",
         "> **旧的「覆盖 100%」是误导**：Stage 1-A 的模板摘要只含调用计数，"
         "不含函数语义（如「被 2 处调用」）。下表只统计**有实质描述**的业务函数。\n",
         "| 指标 | 数量 | 占比 |",
         "|---|---:|---:|",
         f"| 业务函数总数 | {biz_total} | 100% |",
         f"| **已真正描述** | **{biz_real}** | **{biz_real/biz_total*100:.1f}%** |",
         f"| 仍是统计套话 | {biz_total - biz_real} | {100 - biz_real/biz_total*100:.1f}% |",
         "",
         "## 全函数置信度分布（10,349 个）\n",
         "| 置信度 | 数量 | 占比 | 含义 |",
         "|---|---:|---:|---|",
         f"| certain | {tot_conf['certain']} | {tot_conf['certain']/total*100:.1f}% | 有符号名，语义直接可读 |",
         f"| evidence | {tot_conf['evidence']} | {tot_conf['evidence']/total*100:.1f}% | 有字符串/API/虚表线索 |",
         f"| opaque | {tot_conf['opaque']} | {tot_conf['opaque']/total*100:.1f}% | 业务函数但无线索，待深挖 |",
         f"| library | {tot_conf['library']} | {tot_conf['library']/total*100:.1f}% | FLIRT 库函数，不移植 |",
         f"| thunk | {tot_conf['thunk']} | {tot_conf['thunk']/total*100:.1f}% | 纯跳板 |",
         "",
         "## Stage 1-B 批次进度\n",
         "| 模块 | 已完成 | 总计 | 进度 |",
         "|---|---:|---:|---|"]
    for m in ORDER:
        tot = [b for b in q["batches"] if b["module"] == m]
        dn = [b for b in tot if b["status"] == "done"]
        if tot:
            pct = len(dn) / len(tot) * 100
            bar = "█" * int(pct / 10) + "░" * (10 - int(pct / 10))
            L.append(f"| `{m}` | {len(dn)} | {len(tot)} | {bar} {pct:.0f}% |")
    L.append(f"| **合计** | **{len(done)}** | **{q['total_batches']}** | |")

    if done:
        L += ["", "## 最近完成的批次\n", "| 批次 | 模块 | 函数数 | 存疑 |", "|---|---|---:|---:|"]
        for b in done[-15:]:
            L.append(f"| `{b['id']}` | `{b['module']}` | {b.get('entries','?')} "
                     f"| {b.get('doubt','?')} |")

    if bug_batches:
        L += ["", "## 专项批次（Bug 收口，不计入队列）\n",
              "| 专项 | 函数条目 | 存疑 |", "|---|---:|---:|"]
        for b in bug_batches:
            L.append(f"| [`{b['bid']}`](02-batches/out/{b['bid']}.md) "
                     f"| {b['entries']} | {b['doubt'] if b['doubt'] is not None else '?'} |")

    PROGRESS.write_text("\n".join(L), encoding="utf-8")
    print(f"wrote {PROGRESS.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
