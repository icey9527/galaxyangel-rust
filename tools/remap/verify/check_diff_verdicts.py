#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""差异单格式门禁：`判定状态` 必须与 `行为差异摘要` 自洽。

# 为什么需要这个

`DIF-S2B-2-005` 曾经：判定写 `✅一致`，摘要却写「`var1/var2` 会错位，
这是唯一一条会造成真实读档数据错误的存档项」。

**两个字段互相矛盾，没人发现，错误一路传播到汇报和任务派发，
让维护者下发了一个不存在的修复任务（P1-2），白跑一轮。**

详见台账 **B151**。

# 规则

| 判定 | 摘要必须 |
|---|---|
| `✅一致` | 以「无差异」开头（或整条确实没写差异） |
| `⚠️差异` / `❌缺失` | 写出具体差异 |
| `❓存疑` | 说明卡点 |

本脚本只自动查**第一条**（`✅一致` 却写了差异），因为后两条难以机械化。

# 用法

```bash
python tools/remap/verify/check_diff_verdicts.py
python tools/remap/verify/check_diff_verdicts.py --verbose
```

退出码 0 = 通过，1 = 有矛盾。
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DIFF_DIR = ROOT / "docs" / "re_map" / "03-stage2_diffs"

# 判定行的几种写法（历史上格式不统一）
VERDICT_RE = re.compile(r"\*\*判定状态\*\*\s*[：:]\s*(.+)")
SUMMARY_RE = re.compile(r"\*\*行为差异摘要\*\*\s*[：:]\s*(.+)")

# 摘要里出现这些词 → 说明作者认为有差异
DIFF_WORDS = (
    "错位",
    "缺失",
    "不一致",
    "不等价",
    "偏差",
    "错误",
    "未实现",
    "漏",
    "少",
    "多出",
    "膨胀",
)

# 摘要里出现这些词 → 明确表示无差异
#
# ⚠ 这里必须覆盖差异单里实际在用的说法。第一版只有
# ("无差异","一致","完全符合","无需修改","没有问题")，结果把 3 条
# **本来就判对**的条目误报成矛盾 —— 因为它们写的是「✅ 语义等价」
# 「✅ 行为等价」「判定为合理简化」，而摘要里同时出现了「不等价」这类
# 子串（「语义等价」包含「等价」但不含「不等价」；「缺 1」包含「少」……）。
# 误报比漏报更糟：会让人不再信任这个门禁。
NO_DIFF_WORDS = (
    "无差异",
    "一致",
    "完全符合",
    "无需修改",
    "没有问题",
    "语义等价",
    "行为等价",
    "等价",
    "合理简化",
    "不可观测",
    "玩家不可观测",
    "已补齐",
    "已更正",
    "不影响",
)


def verdict_kind(s: str) -> str:
    """把判定字符串归一成 ok / diff / missing / unknown。

    ⚠️ 必须先处理「删除线 + 箭头」这种「旧的划掉、新的跟在后面」的写法：

        ~~❓ 存疑~~ → **✅ 一致（...）**

    这种写法表示**已关闭**，真正的判定是箭头**之后**那个。
    若直接看第一个 ✅/❓ 会把它误判成仍存疑（本工具和统计脚本都犯过）。
    """
    s = s.strip()
    # 去掉整段 ~~...~~ 删除线，只看剩下的（即新判定）
    import re as _re
    s = _re.sub(r"~~.*?~~", "", s).strip()
    if not s:
        # 整行都是删除线 = 该条已被完全撤销
        return "unknown"
    if "✅" in s or "一致" in s:
        return "ok"
    if "❌" in s or "缺失" in s:
        return "missing"
    if "⚠" in s or "差异" in s:
        return "diff"
    if "❓" in s or "存疑" in s:
        return "unknown"
    return "other"


def scan_file(path: Path, verbose: bool):
    """逐条目检查，返回 (条目数, 矛盾列表)。"""
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.split("\n")

    # 按 "### DIF-" 或 "## N. `DIF-" 切条目
    starts = []
    for i, ln in enumerate(lines):
        if re.match(r"^###\s+DIF-", ln) or re.match(r"^##\s+\d+\.\s+`?DIF-", ln):
            starts.append(i)
    if not starts:
        return 0, []

    starts.append(len(lines))
    total = 0
    bad = []

    for k in range(len(starts) - 1):
        a, b = starts[k], starts[k + 1]
        block = lines[a:b]
        title = block[0].strip()

        verdict = summary = None
        for ln in block:
            if verdict is None:
                m = VERDICT_RE.search(ln)
                if m:
                    verdict = m.group(1).strip()
                    continue
            if summary is None:
                m = SUMMARY_RE.search(ln)
                if m:
                    summary = m.group(1).strip()

        if verdict is None:
            continue
        total += 1

        kind = verdict_kind(verdict)
        if kind != "ok":
            continue
        if summary is None:
            continue

        # ✅一致 但摘要写了差异词
        #
        # 摘要以 "✅" 开头 = 作者已明确表态等价，直接放过
        # （差异单的惯例是「先说判定，再给理由」，`✅ 语义等价` 就是判定复述）
        if summary.lstrip().startswith("✅"):
            continue
        has_diff = any(w in summary for w in DIFF_WORDS)
        has_nodiff = any(w in summary for w in NO_DIFF_WORDS)
        if has_diff and not has_nodiff:
            bad.append((title, verdict, summary))

    if verbose:
        print(f"  {path.name}: {total} 条")
    return total, bad


def main() -> int:
    ap = argparse.ArgumentParser(description="差异单判定/摘要自洽性检查")
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()

    if not DIFF_DIR.is_dir():
        print(f"目录不存在: {DIFF_DIR}")
        return 1

    files = sorted(DIFF_DIR.glob("*.md"))
    grand_total = 0
    all_bad = []

    print("=== 差异单 判定/摘要 自洽性 ===")
    for f in files:
        n, bad = scan_file(f, args.verbose)
        grand_total += n
        for item in bad:
            all_bad.append((f.name, *item))

    print(f"\n扫描 {len(files)} 个文件，{grand_total} 条差异单")

    if all_bad:
        print(f"\n[错误] {len(all_bad)} 条 `✅一致` 但摘要写了差异：\n")
        for fname, title, verdict, summary in all_bad:
            print(f"  {fname}")
            print(f"    标题: {title[:70]}")
            print(f"    判定: {verdict}")
            print(f"    摘要: {summary[:110]}")
            print()
        print("处理方式：要么把判定改成 ⚠️/❌，要么把摘要改成「无差异」。")
        print("参考台账 B151。")
        return 1

    print("\n=== 全部自洽 ===")
    return 0


if __name__ == "__main__":
    sys.exit(main())
