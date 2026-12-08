from pathlib import Path
import re

p = Path(r"D:\ga_remake\tools\remap\verify\gen_doc_index.py")
t = p.read_text(encoding="utf-8")

OLD = '''        mm2 = re.match(r"DONE-ck-([0-9a-f]+)-", f.name)
        ck = mm2.group(1) if mm2 else "(无ck)"'''
NEW = '''        mm2 = re.match(r"DONE-ck-([0-9a-f]+)-", f.name)
        if mm2:
            ck = mm2.group(1)
        else:
            # ★ 手写名的文档（DONE-B007-... / DONE-ck-tail-... / DONE-ck-FINAL-...）
            #   不属于任何 content_key，用文件名本身作为独立 key，不参与「重复」统计
            ck = "__standalone__:" + f.name'''
assert OLD in t
t = t.replace(OLD, NEW, 1)

# standalone 不列入重复统计，单列一节
OLD2 = '''    if bad_docs:
        lines += ["### ⚠️ 不合规文档（缺逐 EA `###` 小节）", ""]'''
NEW2 = '''    standalone = {k: v for k, v in docs.items() if k.startswith("__standalone__:")}
    dup_ck_real = {k: v for k, v in dup_ck.items() if not k.startswith("__standalone__:")}

    if bad_docs:
        lines += ["### ⚠️ 不合规文档（缺逐 EA `###` 小节）", ""]'''
assert OLD2 in t
t = t.replace(OLD2, NEW2, 1)

t = t.replace('"| 有多份文件的 content_key | **%d** |" % len(dup_ck),',
              '"| 有多份文件的 content_key | **%d** |" % len(dup_ck_real),', 1)
t = t.replace('"| 覆盖 content_key 数 | **%d** |" % total_ck,',
              '"| 覆盖 content_key 数 | **%d** |" % (total_ck - len(standalone)),', 1)

t = t.replace("    for ck in sorted(dup_ck, key=lambda k: -len(dup_ck[k])):\n        lst = dup_ck[ck]",
              "    for ck in sorted(dup_ck_real, key=lambda k: -len(dup_ck_real[k])):\n        lst = dup_ck_real[ck]", 1)
t = t.replace("        if ck in dup_ck:\n            continue",
              "        if ck in dup_ck or ck.startswith('__standalone__:'):\n            continue", 1)

# 追加手写名文档清单
OLD3 = '''    DEST.write_text("\\n".join(lines), encoding="utf-8")'''
NEW3 = '''    lines += ["---", "", "## 三、手写命名的收尾文档（不属任何 content_key）", "",
              "| 文件 | ### 小节 | 大小 |", "|---|---:|---:|"]
    for k in sorted(standalone):
        d = standalone[k][0]
        lines.append("| `%s` | %d | %.1f KB |" % (
            d["name"], d["heads"], d["size"] / 1024))
    lines.append("")

    DEST.write_text("\\n".join(lines), encoding="utf-8")'''
assert OLD3 in t
t = t.replace(OLD3, NEW3, 1)

p.write_text(t, encoding="utf-8")
import ast; ast.parse(t)
print("已修正命名解析")
