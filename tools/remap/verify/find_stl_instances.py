"""检测 Iks2DGrp 里的 STL 容器模板实例（改用调用图 + 结构特征）。

Hex-Rays 输出的是恢复后的 C，不含 `_Tree`/`_Rb_tree` 等模板符号，
所以文本特征无效（实测 0 命中）。

改用 B004 给出的**结构特征**：
  1. 红黑树哨兵全局：0x6212319C / 0x62123194（两棵树的头节点）
  2. 节点尺寸两类：0x30 / 0x18（即 `add reg,48h` vs 更小）
  3. 标志位偏移：+44 / +20
  4. 函数体小(通常 <500B) 且**高频互调**成簇（容器方法之间互相调用）

最稳的信号是 1 和 2：直接读反汇编里对哨兵全局的引用。
"""
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "Iks2DGrp.dll.asm"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

SENTINELS = ["6212319C", "62123194"]
# 反汇编里 proc 分隔
PROC = re.compile(r"^([\w?$@.]+)\s+proc near", re.M)


def main():
    asm = ASM.read_text(encoding="utf-8", errors="replace")
    procs = [(m.group(1), m.start()) for m in PROC.finditer(asm)]
    print("反汇编 proc 数:", len(procs))

    # 每个 proc 体里是否引用哨兵
    hits = {}
    for i, (name, pos) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(asm)
        body = asm[pos:end]
        found = [s for s in SENTINELS if s in body]
        if found:
            hits[name] = found

    print("引用 STL 哨兵的 proc:", len(hits))
    for n, s in list(hits.items())[:12]:
        print("   %-22s -> %s" % (n, s))

    # 与 master.json 对照
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    fs = m["modules"]["Iks2DGrp"]["functions"]
    by_name = {}
    for f in fs:
        by_name[f.get("old_name") or ""] = f
        by_name[f.get("new_name") or ""] = f

    kinds = Counter()
    doms = Counter()
    addrs = []
    for n in hits:
        f = by_name.get(n)
        if f:
            kinds[f["kind"]] += 1
            doms[f.get("func_domain")] += 1
            addrs.append(int(f["ea"], 16))
    print("\n能对上 master.json 的:", len(addrs))
    print("  kind:", dict(kinds))
    print("  domain:", dict(doms))
    if addrs:
        addrs.sort()
        print("  地址范围: 0x%08X .. 0x%08X" % (addrs[0], addrs[-1]))
        bk = Counter(a >> 12 for a in addrs)
        print("  4KB 桶分布:")
        for b, n in sorted(bk.items()):
            if n >= 2:
                print("     0x%08X  %d" % (b * 0x1000, n))

    # 另一条线索：B004 说元素宽度 72B/40B/12B
    # 找 `add reg, 48h`（72B）密集的 proc
    print("\n=== 找 `add reg,48h`（72B 元素步进）===")
    step72 = []
    for i, (name, pos) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(asm)
        body = asm[pos:end]
        if re.search(r"add\s+e\w+, 48h", body) and len(body) < 20000:
            step72.append(name)
    print("含 72B 步进的 proc:", len(step72))
    print("  样本:", step72[:8])


if __name__ == "__main__":
    main()
