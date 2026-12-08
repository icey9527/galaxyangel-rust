"""分级：603 个「只在交叉引用里出现」的函数，按证据强度分类。

★ 背景（用户追问「完美了？还是没检查？」引出的真实缺口）：

  `documented_ea()` 判 3,732/3,732 = 100%，但那个口径把
  「在别人的调用者列表里被列一次」也算已建档。

  严格口径（有独立 `### 0x...` 小节）：3,128 / 3,731 = 83.8%
  中间口径（有表格行/符号名记录）：603 个 = 16.2%
  完全没出现：0

  → 「100%」是「提到过」的 100%，不是「分析过」的 100%。

★ 本脚本把 603 个按「能被移植工作直接利用的程度」分四档：

  A 档：文档里有该函数的**行为描述**（不只是地址列表）
        —— 例如「转发到 X」「栈帧 0x38」「返回 [eax+0x10]」
        → 可直接用于移植
  B 档：只出现在**调用者/被调用者列表**里
        → 知道存在与调用关系，但不知道它做什么
  C 档：只出现在**虚表槽位表**里
        → 知道它是一个虚函数槽，但不知道实现
  D 档：只出现在**批次统计表/待办/大小列表**里
        → 几乎没有信息

★ 判断方法：取该 EA 在文档中的所有出现位置，看紧邻上下文
  是否含有描述性关键词（转发/返回/栈/循环/调用/写入/读取/设置）
  而不是单纯的地址罗列（`、`/`/` 分隔的地址串）。
"""
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, r"D:\ga_remake\tools\remap")
import pick_batch as P

R = Path(r"D:\ga_remake")
OUT = P.OUT
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

HEAD = re.compile(r"(?m)^#{2,5}\s+[^\n]*?(?<![0-9A-Za-z])(?:0[xX])?"
                  r"([0-9A-Fa-f]{6,8})(?![0-9A-Za-z])")

# 描述性关键词（出现即认为该处有实质内容）
DESC = re.compile(
    r"转发|返回|栈帧|循环|写|读|设置|创建|销毁|分配|释放|初始化|"
    r"`(?:mov|push|pop|call|jmp|test|cmp|and|or|xor|lea|fld|fst|movzx|"
    r"shr|shl|add|sub|inc|dec|imul|div|neg|not|sbb|adc|setz|setnz|jz|jnz|"
    r"ja|jb|jae|jbe|jg|jl|jge|jle|je|jne|ret|retn|nop|fadd|fsub|fmul|fdiv)`",
    re.I)

# 纯地址罗列特征
PURE_LIST = re.compile(r"^[\s`、/|,，\-0-9A-Fa-fx]+$")


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    biz = {}
    for mod, mm in m["modules"].items():
        for f in mm["functions"]:
            if f["kind"] == "business":
                biz[int(f["ea"], 16)] = (mod, f)

    # 收集每个 EA 的所有出现（文件 + 上下文）
    occ = defaultdict(list)
    heads = set()
    files = sorted(OUT.glob("*.md"))
    for f in files:
        txt = f.read_text(encoding="utf-8", errors="replace")
        for mo in HEAD.finditer(txt):
            v = int(mo.group(1), 16)
            if v >= 0x100000:
                heads.add(v)
        lines = txt.splitlines()
        for i, line in enumerate(lines):
            if len(line) > 400:
                continue
            found = {int(x, 16) for x in
                     re.findall(r"(?<![0-9A-Za-z])(?:0[xX])?([0-9A-Fa-f]{6,8})"
                                r"(?![0-9A-Za-z])", line)}
            for v in found:
                if v >= 0x100000 and v in biz:
                    occ[v].append((f.name, i + 1, line))

    L2 = [ea for ea in biz if ea not in heads]
    print("L2（无独立小节）: %d 个，按证据强度分级\n" % len(L2))

    tiers = {"A-有行为描述": [], "B-仅调用关系": [], "C-仅虚表槽": [],
             "D-仅统计/列表": []}
    for ea in L2:
        entries = occ.get(ea, [])
        if not entries:
            tiers["D-仅统计/列表"].append(ea)
            continue
        has_desc = False
        has_caller = False
        has_vt = False
        for fname, ln, line in entries:
            s = line.strip()
            # 去掉所有地址后，还剩多少实义字符？
            stripped = re.sub(r"`?(?:0[xX])?[0-9A-Fa-f]{6,8}`?", "", s)
            if DESC.search(line) and len(stripped) > 30:
                has_desc = True
            if re.search(r"调用者|被调用|caller|callee|called by", line, re.I):
                has_caller = True
            if re.search(r"vtable|虚表|虚函数|slot|槽", line, re.I):
                has_vt = True
        if has_desc:
            tiers["A-有行为描述"].append(ea)
        elif has_caller:
            tiers["B-仅调用关系"].append(ea)
        elif has_vt:
            tiers["C-仅虚表槽"].append(ea)
        else:
            tiers["D-仅统计/列表"].append(ea)

    for k in ["A-有行为描述", "B-仅调用关系", "C-仅虚表槽", "D-仅统计/列表"]:
        v = tiers[k]
        sz = sum(biz[ea][1]["size"] for ea in v)
        print("  %-14s %4d 个   %8d 字节" % (k, len(v), sz))

    print()
    print("=== 按模块 × 档位 ===")
    print("%-12s %8s %6s %6s %6s %6s" % ("模块", "L2", "A", "B", "C", "D"))
    for mod in sorted(m["modules"]):
        row = [ea for ea in L2 if biz[ea][0] == mod]
        cnt = [sum(1 for ea in row if ea in tiers[k]) for k in
               ["A-有行为描述", "B-仅调用关系", "C-仅虚表槽", "D-仅统计/列表"]]
        print("%-12s %8d %6d %6d %6d %6d" % (mod, len(row), *cnt))

    # 导出 B/C/D 档清单（这些才是真正需要补的）
    need = tiers["B-仅调用关系"] + tiers["C-仅虚表槽"] + tiers["D-仅统计/列表"]
    need.sort(key=lambda ea: -biz[ea][1]["size"])
    dump = R / "docs" / "re_map" / "02-batches" / "L2_needs_analysis.txt"
    lines = []
    for ea in need:
        mod, f = biz[ea]
        tier = ("B" if ea in tiers["B-仅调用关系"]
                else "C" if ea in tiers["C-仅虚表槽"] else "D")
        lines.append("%s\t%s\t0x%08X\t%d\t%s" % (
            tier, mod, ea, f["size"], f.get("old_name") or ""))
    dump.write_text("\n".join(lines), encoding="utf-8")
    print()
    print("需要补分析的（B+C+D）: %d 个 / %d 字节" % (
        len(need), sum(biz[ea][1]["size"] for ea in need)))
    print("清单: %s" % dump)

    print()
    print("=== D 档抽样（前 15，信息最少）===")
    for ea in sorted(tiers["D-仅统计/列表"],
                     key=lambda e: -biz[e][1]["size"])[:15]:
        mod, f = biz[ea]
        e0 = occ.get(ea, [])
        ctx = e0[0][2].strip()[:80] if e0 else "(无行级定位)"
        print("  0x%08X %6dB %-9s %s" % (ea, f["size"], mod, ctx))


if __name__ == "__main__":
    main()
