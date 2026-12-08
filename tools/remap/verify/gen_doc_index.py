"""生成建档文档总索引：content_key → 各份文件 → 覆盖与角色。

★ 背景：认领锁修复前（台账 B76/B95）造成大量重复劳动，
  14 个 content_key 有多份文件，其中 8ae29b113685 达 4 份。

  这些文件「内容互补」而非「纯重复」（wa4/wa7 都逐项核对过），
  所以不能简单删除 —— 需要一份索引说明：
    · 哪个是主档
    · 每个文件有什么独有内容
    · 是否有不合规（缺逐 EA `###` 小节）

产出 docs/re_map/06-建档总索引.md
"""
import json
import re
from pathlib import Path
from collections import defaultdict

R = Path(r"D:\ga_remake")
OUT = R / "docs" / "re_map" / "02-batches" / "out"
QUEUE = R / "docs" / "re_map" / "02-batches" / "queue.json"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
DEST = R / "docs" / "re_map" / "06-建档总索引.md"


def main():
    q = json.loads(QUEUE.read_text(encoding="utf-8"))
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    # 批次表
    batch_by_ck = {}
    for b in q["batches"]:
        batch_by_ck[b["content_key"]] = b

    # 函数表：ea -> (module, size, kind, old_name)
    fn_by_ea = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            try:
                fn_by_ea[int(f["ea"], 16)] = (mod, f["size"], f["kind"],
                                              f.get("old_name") or "")
            except (ValueError, TypeError):
                pass

    # 收集文档
    docs = defaultdict(list)
    for f in sorted(OUT.glob("DONE-*.md")):
        mm2 = re.match(r"DONE-ck-([0-9a-f]+)-", f.name)
        if mm2:
            ck = mm2.group(1)
        else:
            # ★ 手写名的文档（DONE-B007-... / DONE-ck-tail-... / DONE-ck-FINAL-...）
            #   不属于任何 content_key，用文件名本身作为独立 key，不参与「重复」统计
            ck = "__standalone__:" + f.name
        txt = f.read_text(encoding="utf-8", errors="replace")
        heads = re.findall(r"(?m)^### (.+)$", txt)
        docs[ck].append({
            "name": f.name,
            "size": f.stat().st_size,
            "heads": len(heads),
            "txt": txt,
        })

    lines = ["# 建档文档总索引", "",
             "> **自动生成，请勿手改。** 由 `tools/remap/verify/gen_doc_index.py` 产出。",
             "",
             "## 统计",
             ""]

    total_docs = sum(len(v) for v in docs.values())
    total_ck = len(docs)
    dup_ck = {k: v for k, v in docs.items() if len(v) > 1}
    bad_docs = []
    for ck, lst in docs.items():
        for d in lst:
            if d["heads"] == 0 and ck in batch_by_ck:
                # ★ 显式标注为「补遗」的文件不算不合规（有意不含逐 EA 小节）
                if "这是**补遗**" not in d["txt"]:
                    bad_docs.append(d["name"])

    standalone = {k: v for k, v in docs.items() if k.startswith("__standalone__:")}
    dup_ck_real = {k: v for k, v in dup_ck.items() if not k.startswith("__standalone__:")}

    lines += [
        "| 项 | 值 |",
        "|---|---:|",
        "| 建档文档数 | **%d** |" % total_docs,
        "| 覆盖 content_key 数 | **%d** |" % (total_ck - len(standalone)),
        "| 有多份文件的 content_key | **%d** |" % len(dup_ck_real),
        "| 不合规文档（缺 `###` 小节） | **%d** |" % len(bad_docs),
        "| DONE 文档总大小 | **%.0f KB** |" % (
            sum(d["size"] for v in docs.values() for d in v) / 1024),
        "",
    ]

    if bad_docs:
        lines += ["### ⚠️ 不合规文档（缺逐 EA `###` 小节）", ""]
        for n in bad_docs:
            lines.append("- `%s`" % n)
        lines.append("")

    # 冲突索引
    lines += ["---", "", "## 一、同一 content_key 有多份文件", "",
              "> **不要简单删除。** 这些文件经 wa4 / wa7 逐项核对为**内容互补**，",
              "> 每份可能有其他份没有的独立证据。下表列出各份的规模与定位。", ""]

    for ck in sorted(dup_ck_real, key=lambda k: -len(dup_ck_real[k])):
        lst = dup_ck_real[ck]
        b = batch_by_ck.get(ck, {})
        eas = b.get("eas", [])
        mod = b.get("module", "?")
        # 主档 = ### 最多 + 字节最大
        main = max(lst, key=lambda d: (d["heads"], d["size"]))
        lines += ["### `%s` — %s，%d 个 EA，%d 份文件" % (
            ck, mod, len(eas), len(lst)), ""]
        lines += ["| 角色 | 文件 | ### 小节 | 大小 |",
                  "|---|---|---:|---:|"]
        for d in sorted(lst, key=lambda d: (-d["heads"], -d["size"])):
            role = "**主档**" if d is main else "补充"
            lines.append("| %s | `%s` | %d | %.1f KB |" % (
                role, d["name"], d["heads"], d["size"] / 1024))
        lines.append("")
        # EA 列表
        lines += ["<details><summary>EA 清单（%d 个）</summary>" % len(eas), ""]
        for e in eas:
            try:
                ea = int(e, 16)
                info = fn_by_ea.get(ea)
                if info:
                    lines.append("- `0x%08X` %4d B %-9s `%s`" % (
                        ea, info[1], info[2], info[3][:56]))
                else:
                    lines.append("- `0x%08X`" % ea)
            except (ValueError, TypeError):
                lines.append("- `%s`" % e)
        lines += ["", "</details>", ""]

    # 单份文件的 content_key 简表
    lines += ["---", "", "## 二、其余 content_key（单份文件）", "",
              "| content_key | 模块 | EA 数 | 文档 | ### 小节 |",
              "|---|---|---:|---|---:|"]
    for ck in sorted(docs):
        if ck in dup_ck or ck.startswith('__standalone__:'):
            continue
        b = batch_by_ck.get(ck, {})
        d = docs[ck][0]
        lines.append("| `%s` | %s | %d | `%s` | %d |" % (
            ck, b.get("module", "?"), len(b.get("eas", [])),
            d["name"], d["heads"]))
    lines.append("")

    lines += ["---", "", "## 三、手写命名的收尾文档（不属任何 content_key）", "",
              "| 文件 | ### 小节 | 大小 |", "|---|---:|---:|"]
    for k in sorted(standalone):
        d = standalone[k][0]
        lines.append("| `%s` | %d | %.1f KB |" % (
            d["name"], d["heads"], d["size"] / 1024))
    lines.append("")

    DEST.write_text("\n".join(lines), encoding="utf-8")
    print("已写:", DEST)
    print("文档 %d 份 / content_key %d 个 / 重复 %d 个 / 不合规 %d 份" % (
        total_docs, total_ck, len(dup_ck), len(bad_docs)))


if __name__ == "__main__":
    main()
