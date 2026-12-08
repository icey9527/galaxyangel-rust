#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""从 re_map 的 Markdown 建档文档里抽取结构化摘要，回填到 enriched.json。

背景（用户提问）：
    「我们为啥用文档存储啊，为啥不用那种更方便索引的存储？比如 db/csv/json？」

    —— 其实结构化存储早就有了（functions.master.json 10,349 条 / 17 字段），
       但 `summary` / `rust_status` 两个字段一直是空壳（0/3732 填充）。
       所有人工结论只躺在 194 份 Markdown 里。
       本脚本就是那条 MD → JSON 的回填管道。

设计要点（对应 lead 提出的 7 个难点）：
    1. 同一 EA 出现在多份文档   → merge_records()，按信息密度择优，证据集合并集
    2. 6 位 vs 8 位 EA 写法      → 统一 int 归一化，前缀 0 无关
    3. sub_XXXXXXXX 符号名       → 所有 EA 正则都用 (?<![0-9A-Za-z]) 做前后界
    4. LEGACY / OLD 文档         → 照抽，但记 source_kind，合并时优先级降低
    5. 一个标题含多个 EA         → 标题内 findall 全部 EA，每个都继承正文，标 shared_with
    6. 小节信息密度差异极大     → density 字段：asm_quote / pseudo_ref / metadata_only
    7. 纠错/澄清类小节           → 只有标题里的 EA 继承摘要；正文里的 EA 只进 mentions

★ 核心原则：EA 的可信集合只有一个 —— functions.master.json。
  不要自造 `>= 0x100000` 之类的启发式（会把数据地址/虚表地址/全局变量地址
  当成函数）。实测标题里 >=0x100000 但不是函数的数字有 481 个。

用法：
    python tools/remap/extract_summary.py                 # 抽取并写 enriched.json
    python tools/remap/extract_summary.py --dry-run       # 只统计，不写文件
    python tools/remap/extract_summary.py --stats         # 只打印填充率报告
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

R = Path(__file__).resolve().parents[2]
OUT_DIR = R / "docs" / "re_map" / "02-batches" / "out"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
ENRICHED = R / "docs" / "re_map" / "01-summaries" / "enriched.json"

# ---------------------------------------------------------------- EA 解析

# ★ 难点 3：`sub_XXXXXXXX` 这类符号名里 EA 前后是下划线，
#   `\b` 对下划线无效（下划线属于 \w），所以必须用显式字符类做前后界。
EA_RE = re.compile(r"(?<![0-9A-Za-z])(?:0[xX])?([0-9A-Fa-f]{6,8})(?![0-9A-Za-z])")
HEAD_RE = re.compile(r"(?m)^(#{2,5})\s+([^\n]*)$")
FENCE = "`" * 3


def parse_eas(text: str) -> list[int]:
    """从任意文本里抽出候选 EA（已归一化为 int，未做白名单过滤）。"""
    out = []
    for hexs in EA_RE.findall(text):
        try:
            out.append(int(hexs, 16))
        except ValueError:
            continue
    return out


def keep_valid(eas, valid_ea: set[int]) -> list[int]:
    """★ 唯一可信的过滤方式：白名单。保持顺序并去重。"""
    seen, out = set(), []
    for e in eas:
        if e in valid_ea and e not in seen:
            seen.add(e)
            out.append(e)
    return out


# ---------------------------------------------------------------- 字段抽取

CONF_RE = re.compile(r"置信度[^\n]{0,200}")
CONF_WORDS = (
    ("certain", ("certain", "确凿")),
    ("high", ("high", "高")),
    ("medium", ("medium", "中")),
    ("low", ("low", "低")),
    ("library", ("library", "库代码")),
    ("unread", ("unread", "未读")),
)

EVIDENCE_WORDS = (
    ("asm_verified", "ASM-VERIFIED"),
    ("pseudo_verified", "PSEUDO-VERIFIED"),
    ("pseudo_only", "PSEUDO-ONLY"),
    ("vtable_verified", "VTABLE-VERIFIED"),
)

# `摘要` 行：- **摘要**: xxx  /  **摘要**: xxx  /  **摘要**：xxx
SUMMARY_RE = re.compile(
    r"\*\*摘要\*\*\s*[:：]\s*(?:\n\s*)?(.+)", re.S)
# 兜底：第一个非空的加粗断言句
BOLD_RE = re.compile(r"^\s*\*\*(★[^*\n]{6,200})\*\*", re.M)

# 结构偏移 +0x1C / -0x04
OFFSET_RE = re.compile(r"(?<![0-9A-Za-z_])[+-]0[xX][0-9A-Fa-f]{1,4}(?![0-9A-Za-z_])")
# 常量：0xNNNN / 123.456 / 1/255 这类
CONST_HEX_RE = re.compile(r"(?<![0-9A-Za-z_])0[xX][0-9A-Fa-f]{2,8}(?![0-9A-Za-z_])")
CONST_FLOAT_RE = re.compile(
    r"(?<![0-9A-Za-z_.])(\d+\.\d{3,}|\d+\s*/\s*\d+)(?![0-9A-Za-z_])")


def extract_confidence(body: str) -> str | None:
    """从正文里取置信度，归一化到固定枚举。"""
    for m in CONF_RE.finditer(body):
        seg = m.group(0).lower()
        for norm, words in CONF_WORDS:
            for w in words:
                if w in seg:
                    return norm
    return None


def extract_evidence(body: str) -> list[str]:
    """正文里出现过的证据等级标记（可能多个）。"""
    found = []
    for norm, tag in EVIDENCE_WORDS:
        if tag in body and norm not in found:
            found.append(norm)
    return found


def extract_summary(body: str, title: str = "", limit: int = 400) -> str | None:
    """优先取 `**摘要**` 行；否则取首个非空段落；再否则退回标题。

    ★ 常见形态是「摘要」后面直接跟代码块：
        - **摘要**:
        ```c
        int sub_620461A0(int this, unsigned int a2)   // this = 池对象（36 B）
        ```
      这种情况要把代码块里的首行（通常是带注释的函数签名）当摘要，
      否则会抽出空值 —— 实测这条能救回约 300 条。
    """
    m = SUMMARY_RE.search(body)
    if m:
        raw = m.group(1)
        lines = [x.strip() for x in raw.split("\n")]
        # 跳过开头的代码围栏 / 空行
        for ln in lines:
            if not ln or ln.startswith(FENCE):
                continue
            return ln[:limit]

    # 兜底 1：第一个有实质内容的段落（跳过元数据行、表格、代码块）
    in_fence = False
    buf = []
    for raw in body.splitlines():
        line = raw.rstrip()
        if line.lstrip().startswith(FENCE):
            in_fence = not in_fence
            if buf:
                break
            continue
        if in_fence:
            continue
        t = line.strip()
        if not t or t.startswith("|") or t.startswith("---"):
            if buf:
                break
            continue
        if re.match(r"-?\s*\*\*(大小|证据|置信度|调用者|导出|符号名)\*\*", t):
            continue
        buf.append(t.lstrip("- ").lstrip("> ").strip())
        if sum(len(x) for x in buf) > 240:
            break
    s = " ".join(buf).strip()
    if len(s) >= 8:
        return s[:limit]

    # 兜底 2：标题本身就是一句描述（如「档 1 池分配（≤ 32 B，61 B）」）
    t2 = title.strip().strip("★").strip()
    if len(t2) >= 6:
        return t2[:limit]
    return None


def extract_offsets(body: str) -> list[str]:
    seen, out = set(), []
    for off in OFFSET_RE.findall(body):
        k = off.lower().lstrip("+")
        if k not in seen:
            seen.add(k)
            out.append(off)
    return out[:24]


def extract_constants(body: str) -> list[str]:
    """魔数/常量。去重并限制数量，太长的表不要。"""
    seen, out = set(), []
    for c in CONST_HEX_RE.findall(body) + CONST_FLOAT_RE.findall(body):
        c = c.replace(" ", "")
        if c.lower() in seen:
            continue
        seen.add(c.lower())
        out.append(c)
    return out[:24]


def classify_density(body: str) -> str:
    """★ 难点 6：小节信息密度分级。"""
    if FENCE + "asm" in body or FENCE + "nasm" in body or FENCE + "x86asm" in body:
        return "asm_quote"
    if FENCE + "c" in body or "伪 C" in body or "pseudo_line" in body:
        return "pseudo_ref"
    if re.search(r"调用者|置信度|大小|证据", body):
        return "metadata_only"
    return "other"


def extract_func_name(title: str, body: str, ea: int | None = None) -> str | None:
    """从标题里取符号名：优先反引号包裹且不像 EA 的那段。

    ★ 只从标题取。绝不要从正文里抓 —— 正文经常提到「别的函数」，
      抓正文会把 A 函数的名字安到 B 函数头上。
      实测反例：`### 0x620B07B7` 的正文里出现 `sub_620B7744`（相邻的另一个函数），
      早先版本就把 0x620B07B7 的名字错记成了 sub_620B7744。

    唯一允许的正文兜底：正文里出现 `sub_<本EA>` 形式的自指（这是安全的，
    因为它显式绑定了当前 EA）。
    ★ 也不要在标题里见到反引号符号名就无条件采用 —— 标题可能在讲「由 A 反推 B」，
      此时反引号里的是**另一个函数**。
      实测反例：`### \`0x620B07B7\` 补 2：类布局（由构造函数 \`sub_620B7744\` 反推）`
      —— `sub_620B7744` 是构造函数，不是 0x620B07B7 自己。

    判定：反引号里的 `sub_<hex>` 只有在 hex == 当前 EA 时才算本函数的名字。
    """
    for cand in re.findall(r"`([^`]{2,80})`", title):
        c = cand.strip()
        if re.fullmatch(r"0[xX][0-9A-Fa-f]{6,8}", c):
            continue
        # ★ `sub_XXXXXXXX` 必须与当前 EA 一致，否则是标题里提到的别的函数
        ms = re.fullmatch(r"sub_0*([0-9A-Fa-f]{6,8})", c, re.IGNORECASE)
        if ms:
            if ea is not None and int(ms.group(1), 16) == ea:
                return c
            continue
        if re.search(r"[A-Za-z_]{2,}::", c) or re.fullmatch(r"[A-Za-z_]\w{3,}(\(.*\))?", c):
            return c
    # 标题里 ` — ` 之后的名字
    m = re.search(r"[—\-]\s*`?([A-Za-z_][\w:]{2,})`?", title)
    if m:
        return m.group(1)
    # 安全兜底：正文里的自指符号 sub_<本EA>（零填充可有可无）
    if ea is not None:
        pat = r"sub_0*%X\b" % ea
        m = re.search(pat, body, re.IGNORECASE)
        if m:
            return m.group(0)
    return None


def extract_rust_status(body: str) -> str:
    """★ rust_status 三态：ported / analyzed / unknown。

    信号来源不止字面 "Rust" —— 建档文档里「移植要点」「移植结论」同样是在
    讨论 Rust 侧怎么实现（实测：提 Rust 的小节 223 个，提「移植」的 287 个，
    只认 "Rust" 会漏掉约四分之一）。
    """
    if not re.search(r"Rust|移植", body):
        return "unknown"
    if re.search(r"已移植|已实现|ported|Rust \S*已|移植完成", body):
        return "ported"
    return "analyzed"


# ---------------------------------------------------------------- 文档扫描

def source_kind(fname: str) -> str:
    """文档来源分级，决定合并优先级。"""
    if fname.startswith("LEGACY-"):
        return "legacy"
    if fname.startswith("OLD"):
        return "old"
    if fname.startswith("DONE-ck-"):
        return "canonical"
    if fname.startswith("DONE-"):
        return "batch"
    return "misc"


KIND_RANK = {"canonical": 4, "batch": 3, "misc": 2, "legacy": 1, "old": 0}
DENSITY_RANK = {"asm_quote": 3, "pseudo_ref": 2, "metadata_only": 1, "other": 0}


def scan_doc(path: Path, valid_ea: set[int]) -> tuple[list[dict], int]:
    """扫描一份文档，产出「EA 记录」列表（可能同一 EA 多条）+ 标题计数。

    只读一次文件（原先 build() 里为了数标题又读了一遍，浪费一倍 IO）。
    """
    txt = path.read_text(encoding="utf-8", errors="replace")
    heads = list(HEAD_RE.finditer(txt))
    recs: list[dict] = []
    kind = source_kind(path.name)

    for i, m in enumerate(heads):
        body_start = m.end()
        body_end = heads[i + 1].start() if i + 1 < len(heads) else len(txt)
        body = txt[body_start:body_end]

        title = m.group(2)
        title_eas = keep_valid(parse_eas(title), valid_ea)
        if not title_eas:
            continue

        # ★ 难点 7：正文里出现的其他 EA 只做「提及」，不继承摘要
        body_eas = set(keep_valid(parse_eas(body), valid_ea)) - set(title_eas)

        summary = extract_summary(body, title)
        rec = {
            "func_name": extract_func_name(title, body, title_eas[0] if len(title_eas) == 1 else None),
            "summary": summary,
            "confidence": extract_confidence(body),
            "evidence": extract_evidence(body),
            "key_offsets": extract_offsets(body),
            "constants": extract_constants(body),
            "density": classify_density(body),
            "rust_status": extract_rust_status(body),
            "mentions": [f"0x{e:08X}" for e in sorted(body_eas)][:32],
            "source": path.name,
            "source_kind": kind,
            "shared_with": len(title_eas) if len(title_eas) > 1 else 1,
            "title": title.strip()[:200],
            "body_len": len(body),
        }
        for ea in title_eas:
            r = dict(rec)
            r["ea"] = f"0x{ea:08X}"
            recs.append(r)
    return recs, len(heads)


# ---------------------------------------------------------------- 合并

def _better(a: dict, b: dict) -> bool:
    """a 是否优于 b（用信息密度/来源可信度/正文长度综合排序）。"""
    ka = (DENSITY_RANK.get(a["density"], 0), KIND_RANK.get(a["source_kind"], 0),
          bool(a["summary"]), a["body_len"])
    kb = (DENSITY_RANK.get(b["density"], 0), KIND_RANK.get(b["source_kind"], 0),
          bool(b["summary"]), b["body_len"])
    return ka > kb


def merge_records(recs: list[dict]) -> dict:
    """★ 难点 1：同一 EA 多份文档 → 择优 + 证据并集。"""
    # 择优用于 summary / func_name / confidence
    best = recs[0]
    for r in recs[1:]:
        if _better(r, best):
            best = r

    evidence, offsets, consts, mentions = [], [], [], []
    for r in recs:
        for key, acc in (("evidence", evidence), ("key_offsets", offsets),
                         ("constants", consts), ("mentions", mentions)):
            for v in r[key]:
                if v not in acc:
                    acc.append(v)

    # rust_status 取最强的
    rank = {"ported": 2, "analyzed": 1, "unknown": 0}
    rust = max((r["rust_status"] for r in recs), key=lambda s: rank.get(s, 0))

    # confidence 取最强的
    cr = {"certain": 5, "high": 4, "medium": 3, "low": 2, "library": 1, "unread": 0}
    conf = max((r["confidence"] for r in recs if r["confidence"]),
               key=lambda s: cr.get(s, 0), default=None)

    # 自己的 EA 不应该出现在 mentions 里
    own = best["ea"]
    mentions = [m for m in mentions if m != own]

    return {
        "ea": own,
        "func_name": best["func_name"],
        "summary": best["summary"],
        "confidence": conf,
        "evidence": evidence,
        "density": best["density"],
        "key_offsets": offsets[:24],
        "constants": consts[:24],
        "rust_status": rust,
        "mentions": mentions[:32],
        # ★ 统计用：取「最优来源」的类型，不要留空，
        #   否则 print_stats 的来源分布一栏会 KeyError。
        "source_kind": best["source_kind"],
        "doc_count": len(recs),
        "sources": sorted({r["source"] for r in recs}),
        "shared_with": max(r["shared_with"] for r in recs),
        "title": best["title"],
    }


# ---------------------------------------------------------------- 主流程

def build(valid_ea: set[int], docs: list[Path]) -> dict:
    per_ea: dict[str, list[dict]] = defaultdict(list)
    n_headings = 0
    n_multi = 0
    for p in docs:
        recs, nhead = scan_doc(p, valid_ea)
        n_headings += nhead
        for r in recs:
            per_ea[r["ea"]].append(r)
            if r["shared_with"] > 1:
                n_multi += 1

    merged = {ea: merge_records(rs) for ea, rs in per_ea.items()}
    return {
        "schema": 1,
        "generated_by": "tools/remap/extract_summary.py",
        "note": "从 out/*.md 回填的结构化摘要。EA 白名单来自 functions.master.json。",
        "stats": {
            "docs_scanned": len(docs),
            "headings_total": n_headings,
            "eas_with_record": len(merged),
            "multi_ea_heading_records": n_multi,
        },
        "records": dict(sorted(merged.items())),
    }


def print_stats(data: dict) -> None:
    recs = data["records"]
    n = len(recs) or 1
    print("=" * 60)
    print("enriched.json 填充率报告")
    print("=" * 60)
    print("文档数        :", data["stats"]["docs_scanned"])
    print("标题总数      :", data["stats"]["headings_total"])
    print("有记录的 EA   :", len(recs))
    print("多EA标题记录  :", data["stats"]["multi_ea_heading_records"])
    print()

    fields = ["summary", "func_name", "confidence", "evidence", "density",
              "key_offsets", "constants", "rust_status", "mentions"]
    print("%-14s %8s %8s" % ("字段", "非空", "填充率"))
    print("-" * 34)
    for f in fields:
        c = sum(1 for r in recs.values()
                if r.get(f) not in (None, "", [], "unknown"))
        print("%-14s %8d %7.1f%%" % (f, c, 100.0 * c / n))
    print()

    print("confidence 分布:")
    for k, v in Counter(r["confidence"] for r in recs.values()).most_common():
        print("   %-10s %d" % (k, v))
    print()
    print("density 分布:")
    for k, v in Counter(r["density"] for r in recs.values()).most_common():
        print("   %-14s %d" % (k, v))
    print()
    print("rust_status 分布:")
    for k, v in Counter(r["rust_status"] for r in recs.values()).most_common():
        print("   %-10s %d" % (k, v))
    print()
    print("来源文档类型分布:")
    for k, v in Counter(r["source_kind"] for r in recs.values()).most_common():
        print("   %-10s %d" % (k, v))


def main() -> int:
    ap = argparse.ArgumentParser(description="MD → JSON 摘要回填")
    ap.add_argument("--dry-run", action="store_true", help="只统计不写文件")
    ap.add_argument("--stats", action="store_true", help="只打印填充率报告")
    args = ap.parse_args()

    if not MASTER.exists():
        print("找不到", MASTER, file=sys.stderr)
        return 1

    master = json.loads(MASTER.read_text(encoding="utf-8"))
    valid_ea = {
        int(f["ea"], 16)
        for mm in master["modules"].values()
        for f in mm["functions"]
        if f.get("ea")
    }

    docs = sorted(OUT_DIR.glob("*.md"))
    if not docs:
        print("没有找到任何 md 文档:", OUT_DIR, file=sys.stderr)
        return 1

    data = build(valid_ea, docs)

    if args.stats:
        if ENRICHED.exists():
            print_stats(json.loads(ENRICHED.read_text(encoding="utf-8")))
        else:
            print_stats(data)
        return 0

    print_stats(data)
    if args.dry_run:
        print("\n(--dry-run，未写文件)")
        return 0

    ENRICHED.parent.mkdir(parents=True, exist_ok=True)
    ENRICHED.write_text(
        json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")
    size = ENRICHED.stat().st_size
    print("\n已写出 %s（%.2f MB）" % (ENRICHED.name, size / 1024 / 1024))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
