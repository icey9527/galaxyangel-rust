#!/usr/bin/env python3
"""Stage 1-B 批次规划器：按「类/虚表 + 功能域」切批，生成可领取的任务队列。

约束（R001 + R002）：
  · 单批 ≤40 个核心函数
  · 按类/虚表/功能域成组，便于共享 this 语义
  · 优先 Iks2DGrp 等大模块（Bug 线已移交实现侧，见 R002）

R002 修正：同域小批次必须合并，否则产生大量「1-2 个函数」的碎批
（实测 365 批里 192 批 <10 个函数、67 批只有 1 个 —— 严重浪费子代理调度开销）。

产出：
  docs/re_map/02-batches/queue.json    批次队列（机器）
  docs/re_map/02-batches/BATCHES.md    批次总表（人读）
"""
from __future__ import annotations

import json
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SUM = ROOT / "docs" / "re_map" / "01-summaries" / "functions.summary.json"
OUT_DIR = ROOT / "docs" / "re_map" / "02-batches"

MAX_PER_BATCH = 40
# 小于这个值的批次会被合并进同域邻批（R002：避免碎批）
MIN_PER_BATCH = 25

# 推进顺序（R002：回归主线，Iks2DGrp 优先）
MODULE_ORDER = ["Iks2DGrp", "Iks3DGrp", "GA_chs_window",
                "IksBase", "IksApp", "IksSnd"]

# 功能域优先级（数字越小越先做）
DOMAIN_PRIORITY = {
    "scene": 1, "input": 1, "ui_window": 2, "audio": 2,
    "script_vm": 3, "save_load": 3, "anim": 3, "text": 4,
    "render2d": 5, "battle_3d": 6, "memory": 7, "timer": 7,
    "archive": 8, "config": 8, "unknown": 9, "crt": 99,
}


def pack_groups(groups, max_n=MAX_PER_BATCH, min_n=MIN_PER_BATCH):
    """把按 subsystem 分好的组，装箱成尽量接近 max_n 的批次。

    策略：先保大组（≥min_n 的单独成批或按 max_n 切块），
    再把碎组（<min_n）按顺序贪心塞进当前批，塞不下就开新批。
    """
    big, small = [], []
    for group in groups:
        if len(group) >= min_n:
            for i in range(0, len(group), max_n):
                big.append(group[i:i + max_n])
        else:
            small.append(group)

    # 大组已成型；碎组贪心装箱
    batches = [big[i:i + 1][0] for i in range(len(big))]
    cur: list = []
    for group in small:
        if len(cur) + len(group) > max_n:
            if cur:
                batches.append(cur)
            cur = list(group)
        else:
            cur.extend(group)
    if cur:
        batches.append(cur)

    # 若尾批太小，尝试并入前一批（只有在不超 max_n 时）
    if len(batches) >= 2 and len(batches[-1]) < min_n:
        tail = batches[-1]
        for i in range(len(batches) - 2, -1, -1):
            if len(batches[i]) + len(tail) <= max_n:
                batches[i] = batches[i] + tail
                batches.pop()
                break

    return batches


def main():
    d = json.loads(SUM.read_text(encoding="utf-8"))

    batches = []
    for mod in MODULE_ORDER:
        if mod not in d["modules"]:
            continue
        funcs = [f for f in d["modules"][mod]["functions"]
                 if f["kind"] == "business"]
        g = defaultdict(lambda: defaultdict(list))
        for f in funcs:
            g[f["func_domain"]][f.get("subsystem") or "-"].append(f)

        for dom in sorted(g, key=lambda x: DOMAIN_PRIORITY.get(x, 50)):
            groups = [sorted(g[dom][sub], key=lambda x: x["ea_int"])
                      for sub in sorted(g[dom], key=lambda x: -len(g[dom][x]))]
            for chunk in pack_groups(groups):
                subs = {f.get("subsystem") or "-" for f in chunk}
                sub_label = sorted(subs)[0] if len(subs) == 1 else f"{len(subs)}个类合并"
                opaque = sum(1 for f in chunk if f["confidence"] == "opaque")
                batches.append({
                    "id": None,
                    "module": mod,
                    "domain": dom,
                    "subsystem": sub_label,
                    "size": len(chunk),
                    "opaque": opaque,
                    "priority": DOMAIN_PRIORITY.get(dom, 50),
                    "eas": [f["ea"] for f in chunk],
                    "status": "pending",
                    "assigned_to": None,
                })

    batches.sort(key=lambda b: (MODULE_ORDER.index(b["module"]),
                                b["priority"], -b["opaque"]))
    for i, b in enumerate(batches, 1):
        b["id"] = f"B{i:03d}"
        # ★ 稳定标识（SKILL §3.0.15）：批次 ID 会随重排漂移，
        # 内容哈希才是跨轮次可比的。合并与校验都以它为准。
        import hashlib
        key = ",".join(sorted(b["eas"]))
        b["content_key"] = hashlib.sha1(key.encode()).hexdigest()[:12]

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    (OUT_DIR / "queue.json").write_text(
        json.dumps({"schema": 1, "max_per_batch": MAX_PER_BATCH,
                    "total_batches": len(batches), "batches": batches},
                   ensure_ascii=False, indent=1), encoding="utf-8")

    # Markdown
    L = ["# Stage 1-B 批次队列\n",
         f"> 共 **{len(batches)}** 批，单批上限 {MAX_PER_BATCH} 个函数。",
         "> 由 `tools/remap/plan_batches.py` 生成。状态需手工回填。\n",
         "## 按模块汇总\n",
         "| 模块 | 批次 | 函数数 |", "|---|---:|---:|"]
    per = defaultdict(lambda: [0, 0])
    for b in batches:
        per[b["module"]][0] += 1
        per[b["module"]][1] += b["size"]
    for m in MODULE_ORDER:
        if m in per:
            L.append(f"| `{m}` | {per[m][0]} | {per[m][1]} |")
    L += [f"| **合计** | **{len(batches)}** | **{sum(b['size'] for b in batches)}** |", ""]

    L += ["## 完整队列\n",
          "| 批次 | 模块 | 功能域 | 类/虚表 | 函数数 | 黑盒 | 状态 |",
          "|---|---|---|---|---:|---:|---|"]
    for b in batches:
        L.append(f"| `{b['id']}` | `{b['module']}` | {b['domain']} | `{b['subsystem']}` "
                 f"| {b['size']} | {b['opaque']} | {b['status']} |")
    (OUT_DIR / "BATCHES.md").write_text("\n".join(L), encoding="utf-8")

    print(f"共 {len(batches)} 批 → {OUT_DIR.relative_to(ROOT)}")
    for m in MODULE_ORDER:
        if m in per:
            print(f"  {m:15s} {per[m][0]:3d} 批 / {per[m][1]:5d} 函数")


if __name__ == "__main__":
    main()
