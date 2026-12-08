from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\verify\gen_doc_index.py")
t = p.read_text(encoding="utf-8")

# 把 standalone/dup_ck_real 的定义移到统计块之前
t = t.replace(
    '''    standalone = {k: v for k, v in docs.items() if k.startswith("__standalone__:")}
    dup_ck_real = {k: v for k, v in dup_ck.items() if not k.startswith("__standalone__:")}

    if bad_docs:''',
    '''    if bad_docs:''', 1)

t = t.replace(
    '''    lines += [
        "| 项 | 值 |",''',
    '''    standalone = {k: v for k, v in docs.items() if k.startswith("__standalone__:")}
    dup_ck_real = {k: v for k, v in dup_ck.items() if not k.startswith("__standalone__:")}

    lines += [
        "| 项 | 值 |",''', 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已修正变量顺序")
