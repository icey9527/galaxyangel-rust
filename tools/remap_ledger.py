"""台账行号重映射（`behavior_evidence.rs`）。

用法::

    python tools/remap_ledger.py <旧基线提交> [新提交，默认 HEAD]

## 为什么入库

之前这脚本写在 `_tmp/`，隔天被清掉，只能重写；重写时踩了三个坑
（漏补结尾引号、BASE 写死导致重复重映射、元组不认）。入库后不再重犯。

## 它做什么

用 `difflib.SequenceMatcher` 对两个提交里**每个文件**逐行比对，
只搬 `equal` 块里的行号；落在插入/删除区间的条目报 `LOST`，
**不静默错配**（早期版本按内容相似度猜，把 968 猜成 1011）。

## 它**不**做什么

`NON_BEHAVIOR_SITES` 是 `(&str, &str)` 元组，早期版本只认 `location:` 字段，
导致元组里的行号每次都要手工改（踩了五次）。现在统一按 `"路径:行号"`
这个形状匹配，两种写法一起搬。
"""

import difflib
import io
import re
import subprocess
import sys



def lines_at(rev, path):
    out = subprocess.run(['git','show', f'{rev}:{path}'], capture_output=True)
    return out.stdout.decode('utf-8', 'replace').splitlines()

BASE = sys.argv[1] if len(sys.argv) > 1 else None
TARGET = sys.argv[2] if len(sys.argv) > 2 else 'HEAD'
if not BASE:
    sys.exit('用法: remap_ledger.py <旧基线提交> [新提交]')
ps = 'apps/desktop/tests/behavior_evidence.rs'
s = io.open(ps, encoding='utf-8').read()

files = sorted(set(re.findall(r'location: "([^"]+):\d+"', s)))
total = changed = 0
for f in files:
    old = lines_at(BASE, f)
    new = lines_at(TARGET, f)
    if old == new: continue
    sm = difflib.SequenceMatcher(None, old, new, autojunk=False)
    m = {}
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag == 'equal':
            for k in range(i2 - i1): m[i1 + k + 1] = j1 + k + 1
    def repl(mo):
        global total, changed
        total += 1
        ln = int(mo.group(2))
        nl = m.get(ln)
        if nl is None:
            print("LOST", f, ln); return mo.group(0)
        if nl != ln: changed += 1
        return mo.group(1) + str(nl) + chr(34)
    # 同时处理两种写法：
    #   1. `location: "path:123"`          —— BEHAVIORS 里的字段
    #   2. `        "path:123", "理由"`    —— NON_BEHAVIOR_SITES 里的元组
    # 早期只认第 1 种，元组那行每次都要手工改（踩了五次）。
    s = re.sub(r'("' + re.escape(f) + r':)(\d+)"', repl, s)
print("条目", total, "漂移", changed)
io.open(ps,'w',encoding='utf-8',newline='\n').write(s)


