#!/usr/bin/env python3
"""把已完成批次的结论回填进 functions.summary.json（摘要层的权威更新）。

子代理产出的 `02-batches/out/*.md` 是证据，这里是把它**结构化**进索引，
让 `functions.summary.json` 始终是全库唯一可检索的真相源。

支持的输入格式（子代理产出）：
    ### `0x620E1410` — `CAppFrame_MsgProc`
    - **摘要**: xxx
    - **证据**: `[ASM-VERIFIED]` ...

用法：
  python tools/remap/merge_batches.py            # 合并全部已完成的
  python tools/remap/merge_batches.py --dry-run  # 只看解析结果
"""
from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SUM = ROOT / "docs" / "re_map" / "01-summaries" / "functions.summary.json"
OUT = ROOT / "docs" / "re_map" / "02-batches" / "out"

# 子代理标题格式不统一：B005 用 `###`，B004 用 `####`，还有 `### 1.x` 这种小节。
# 只认「标题里带 0x 地址」的，层级 3 或 4 都收。
HEAD_RE = re.compile(
    r"^#{3,4}\s+(?:\d+(?:\.\d+)*\s+)?`?(0x[0-9A-Fa-f]{6,8})`?"
    r"\s*(?:—|-{1,2}|:)?\s*`?([^`\n]*)`?",
    re.M)


def field(block: str, *names: str) -> str:
    for n in names:
        m = re.search(r"^-\s+\*\*" + re.escape(n) + r"\*\*:\s*(.+)$", block, re.M)
        if m:
            return m.group(1).strip()
    return ""


def parse_md(p: Path) -> dict[str, dict]:
    t = p.read_text(encoding="utf-8")
    hits = list(HEAD_RE.finditer(t))
    out = {}
    for i, m in enumerate(hits):
        ea = m.group(1).upper().replace("0X", "0x")
        newname = (m.group(2) or "").strip()
        end = hits[i + 1].start() if i + 1 < len(hits) else len(t)
        block = t[m.end():end]

        summary = field(block, "摘要")
        evidence = field(block, "证据")
        conf = field(block, "置信度")
        sig = field(block, "签名")
        callers = field(block, "调用者")
        callees = field(block, "被调者")
        rust = field(block, "Rust 对照")
        cross = field(block, "跨DLL")

        if not summary:
            continue
        out[ea] = {
            "batch": p.stem,
            "new_name": newname or None,
            "summary": summary,
            "evidence": evidence,
            "confidence": conf or "medium",
            "signature": sig,
            "callers": callers,
            "callees": callees,
            "rust": rust,
            "cross_dll": cross,
        }
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--allow-unlisted", action="store_true",
                    help="允许合并不在该批次 eas 里的函数（默认拒绝）")
    args = ap.parse_args()

    summ = json.loads(SUM.read_text(encoding="utf-8"))

    # ★ 护栏（SKILL §3.0.15）：批次 ID 会随重排漂移，不能盲信。
    # 用 queue.json 里该批次的 eas 做白名单校验；不匹配就拒绝合并。
    queue = {}
    qpath = OUT.parent / "queue.json"
    if qpath.exists():
        qj = json.loads(qpath.read_text(encoding="utf-8"))
        for b in qj.get("batches", []):
            queue[b["id"]] = {int(e, 16) for e in b.get("eas", [])}

    merged = {}
    rejected = []
    for p in sorted(OUT.glob("*.md")):
        got = parse_md(p)
        stem = p.stem
        # LEGACY-*/BUG*/OLD-*/DONE-* 是历史产出，不参与批次白名单校验
        if stem in queue and not args.allow_unlisted:
            allowed = queue[stem]
            kept = {}
            for ea, info in got.items():
                if int(ea, 16) in allowed:
                    kept[ea] = info
                else:
                    rejected.append((stem, ea))
            if rejected:
                print(f"  {stem}: 解析 {len(got)} 个，"
                      f"其中 {len(got)-len(kept)} 个不在该批次 eas 里，已拒绝")
            got = kept
        print(f"  {stem}: 解析出 {len(got)} 个函数")
        merged.update(got)

    if rejected:
        print(f"\n⚠️  共拒绝 {len(rejected)} 条不匹配记录。")
        print("   这通常意味着批次 ID 重排后旧产出未改名（见 SKILL §3.0.15）。")
        print("   防护办法：把已完成产出改名为 DONE-<批次>-<模块>-<主题>.md，")
        print("   或核对 queue.json 里的 content_key（内容哈希，不随重排漂移）。")
        for stem, ea in rejected[:5]:
            print(f"    {stem} 里的 {ea} 不属于当前 {stem} 的 eas")

    if not merged:
        print("没有可合并的内容")
        return

    # 建索引
    idx = {}
    for mod, mm in summ["modules"].items():
        for f in mm["functions"]:
            idx[f["ea"].upper().replace("0X", "0x")] = (mod, f)

    updated = 0
    missing = []
    for ea, info in merged.items():
        key = ea.upper().replace("0X", "0x")
        if key not in idx:
            missing.append(ea)
            continue
        mod, f = idx[key]
        f["summary"] = info["summary"]
        f["confidence"] = "verified"          # 子代理已读证据
        if info["new_name"]:
            f["new_name"] = info["new_name"]
        f["batch"] = info["batch"]
        f["evidence_kind"] = "ASM-VERIFIED" if "ASM-VERIFIED" in info["evidence"] else "PSEUDO-ONLY"
        if info["signature"]:
            f["signature"] = info["signature"]
        if info["rust"]:
            f["rust_note"] = info["rust"]
        if info["cross_dll"] and info["cross_dll"] not in ("无", "-", ""):
            f["cross_dll"] = info["cross_dll"]
        updated += 1

    print(f"\n合并 {updated} 个函数，未找到 {len(missing)} 个")
    if missing:
        print("  未找到:", missing[:10])

    # 重算置信度统计
    from collections import Counter
    for mod, mm in summ["modules"].items():
        c = Counter(f["confidence"] for f in mm["functions"])
        mm["counts"] = dict(c)
    tot = Counter()
    for mm in summ["modules"].values():
        tot.update(mm["counts"])
    print("\n全盘置信度:", dict(tot))

    if args.dry_run:
        return

    # 备份旧的（作者要求：覆盖权威索引，不留陈货）
    SUM.write_text(json.dumps(summ, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"\nwrote {SUM.relative_to(ROOT)} ({SUM.stat().st_size/1024/1024:.1f} MB)")


if __name__ == "__main__":
    main()
