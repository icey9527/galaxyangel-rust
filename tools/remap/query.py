#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""在 enriched.json 上做查询 —— 这就是用户要的「方便索引的存储」的查询层。

不需要 SQLite：4000+ 条记录全量载入内存约 0.1 秒，任何过滤都是毫秒级。

用法：
    # 关键词搜摘要
    python tools/remap/query.py --summary 池
    python tools/remap/query.py --summary BT.709 --limit 5

    # 按属性过滤
    python tools/remap/query.py --confidence high --evidence asm_verified
    python tools/remap/query.py --density asm_quote
    python tools/remap/query.py --rust-status analyzed
    python tools/remap/query.py --shared          # 只看多EA共享的摘要

    # 看某条详情
    python tools/remap/query.py --ea 0x620461A0

    # 填充率报告
    python tools/remap/query.py --stats

    # 组合
    python tools/remap/query.py --confidence high --density asm_quote --limit 10
    python tools/remap/query.py --summary 虚表 --format json
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

R = Path(__file__).resolve().parents[2]
ENRICHED = R / "docs" / "re_map" / "01-summaries" / "enriched.json"


def load() -> dict:
    if not ENRICHED.exists():
        print("找不到 %s\n请先运行: python tools/remap/extract_summary.py" % ENRICHED,
              file=sys.stderr)
        raise SystemExit(1)
    return json.loads(ENRICHED.read_text(encoding="utf-8"))


def match(rec: dict, args) -> bool:
    if args.ea:
        if rec["ea"].lower() != args.ea.lower() and \
           int(rec["ea"], 16) != int(args.ea, 16):
            return False

    if args.summary:
        hay = " ".join(filter(None, [
            rec.get("summary") or "", rec.get("func_name") or "",
            rec.get("title") or "",
        ])).lower()
        if args.summary.lower() not in hay:
            return False

    if args.confidence and (rec.get("confidence") or "").lower() != args.confidence.lower():
        return False

    if args.evidence:
        ev = [e.lower() for e in rec.get("evidence") or []]
        if args.evidence.lower() not in ev:
            return False

    if args.density and (rec.get("density") or "") != args.density:
        return False

    if args.rust_status and (rec.get("rust_status") or "") != args.rust_status:
        return False

    if args.shared and (rec.get("shared_with") or 1) <= 1:
        return False

    if args.constant:
        cs = " ".join(rec.get("constants") or []).lower()
        if args.constant.lower() not in cs:
            return False

    if args.offset:
        os_ = " ".join(rec.get("key_offsets") or []).lower()
        if args.offset.lower() not in os_:
            return False

    if args.min_docs and (rec.get("doc_count") or 1) < args.min_docs:
        return False

    return True


def show(rec: dict, verbose: bool) -> None:
    name = rec.get("func_name") or "(未命名)"
    print("%s  %s" % (rec["ea"], name))
    s = rec.get("summary") or ""
    print("    %s" % (s[:220] + ("…" if len(s) > 220 else "")))
    meta = []
    if rec.get("confidence"):
        meta.append("conf=%s" % rec["confidence"])
    if rec.get("density"):
        meta.append("density=%s" % rec["density"])
    if rec.get("evidence"):
        meta.append("ev=%s" % ",".join(rec["evidence"]))
    if rec.get("rust_status") and rec["rust_status"] != "unknown":
        meta.append("rust=%s" % rec["rust_status"])
    if (rec.get("doc_count") or 1) > 1:
        meta.append("docs=%d" % rec["doc_count"])
    if (rec.get("shared_with") or 1) > 1:
        meta.append("shared_with=%d" % rec["shared_with"])
    if meta:
        print("    [" + " ".join(meta) + "]")
    if verbose:
        if rec.get("key_offsets"):
            print("    offsets: %s" % " ".join(rec["key_offsets"][:12]))
        if rec.get("constants"):
            print("    consts : %s" % " ".join(rec["constants"][:12]))
        if rec.get("mentions"):
            print("    mentions: %s%s" % (
                " ".join(rec["mentions"][:8]),
                " …" if len(rec["mentions"]) > 8 else ""))
        if rec.get("sources"):
            print("    sources: %s" % ", ".join(rec["sources"]))
    print()


def print_stats(data: dict) -> None:
    recs = data["records"]
    n = len(recs) or 1
    print("=" * 58)
    print("enriched.json 状态")
    print("=" * 58)
    print("记录数:", len(recs), " 生成于:", data.get("generated_by"))
    st = data.get("stats", {})
    if st:
        print("扫描文档:", st.get("docs_scanned"), " 标题:", st.get("headings_total"))
    print()
    fields = ["summary", "func_name", "confidence", "evidence", "density",
              "key_offsets", "constants", "rust_status", "mentions"]
    print("%-14s %8s %9s" % ("字段", "非空", "填充率"))
    print("-" * 35)
    for f in fields:
        c = sum(1 for r in recs.values()
                if r.get(f) not in (None, "", [], "unknown"))
        print("%-14s %8d %8.1f%%" % (f, c, 100.0 * c / n))
    print()
    for label, key in (("confidence", "confidence"), ("density", "density"),
                       ("rust_status", "rust_status")):
        print("%s:" % label)
        for k, v in Counter(r.get(key) for r in recs.values()).most_common(8):
            print("   %-14s %d" % (k, v))
        print()


def main() -> int:
    ap = argparse.ArgumentParser(
        description="查询 enriched.json（MD→JSON 回填后的结构化摘要）",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__)
    ap.add_argument("--summary", help="关键词（搜 summary/func_name/title）")
    ap.add_argument("--ea", help="按 EA 精确查，如 0x620461A0")
    ap.add_argument("--confidence", help="certain/high/medium/low/library/unread")
    ap.add_argument("--evidence", help="asm_verified/pseudo_verified/pseudo_only/vtable_verified")
    ap.add_argument("--density", help="asm_quote/pseudo_ref/metadata_only/other")
    ap.add_argument("--rust-status", dest="rust_status",
                    help="ported/analyzed/unknown")
    ap.add_argument("--constant", help="按常量搜，如 0xFFF9D7")
    ap.add_argument("--offset", help="按结构偏移搜，如 +0x1C")
    ap.add_argument("--shared", action="store_true", help="只看多 EA 共享的摘要")
    ap.add_argument("--min-docs", type=int, default=0, help="至少被 N 份文档记录")
    ap.add_argument("--limit", type=int, default=30, help="最多显示多少条（默认 30）")
    ap.add_argument("--format", choices=("text", "json"), default="text")
    ap.add_argument("--verbose", "-v", action="store_true")
    ap.add_argument("--stats", action="store_true", help="打印填充率报告")
    args = ap.parse_args()

    data = load()

    if args.stats:
        print_stats(data)
        return 0

    no_filter = not any([args.summary, args.ea, args.confidence, args.evidence,
                         args.density, args.rust_status, args.constant,
                         args.offset, args.shared, args.min_docs])
    if no_filter:
        print_stats(data)
        print("（未指定过滤条件，以上为状态报告。加 --summary/--confidence/... 查询）")
        return 0

    recs = data["records"]
    hits = [r for r in recs.values() if match(r, args)]
    # 排序：证据密度高的优先，其次有摘要的、文档数多的
    rank = {"asm_quote": 3, "pseudo_ref": 2, "metadata_only": 1, "other": 0}
    hits.sort(key=lambda r: (rank.get(r.get("density"), 0),
                             r.get("doc_count") or 1,
                             len(r.get("summary") or "")), reverse=True)

    print("命中 %d 条（共 %d 条记录）\n" % (len(hits), len(recs)))
    if not hits:
        return 0

    shown = hits[:args.limit]
    if args.format == "json":
        print(json.dumps(shown, ensure_ascii=False, indent=2))
    else:
        for r in shown:
            show(r, args.verbose)
        if len(hits) > len(shown):
            print("…还有 %d 条，用 --limit 调整" % (len(hits) - len(shown)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
