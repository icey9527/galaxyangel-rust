"""检测 Iks2DGrp 里的 D3DX8 静态库区（防止把库代码当业务函数建档）。

依据 B009 批次的铁证：
  1. `DisableD3DXPSGP` 字符串（asm 行 177050，被 sub_620E426A 引用）
  2. `sub_620E426A` = D3DX8 的 CPU 特性分派安装器（伪 C 行 79101）
  3. `off_6211EAA8` 57 槽实现表（asm 行 248007）

判别策略：
  · 调用 sub_620E426A 的函数 → D3DX 区
  · 引用 DisableD3DXPSGP 字符串的函数 → D3DX 区
  · 与上述两者有调用链可达关系的 → D3DX 区（传递闭包）
"""
import json
import re
from collections import defaultdict
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

DISPATCHER = 0x620E426A          # D3DX8 CPU 特性分派安装器
MARKER_STR = "DisableD3DXPSGP"


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    ik = m["modules"]["Iks2DGrp"]
    fs = ik["functions"]

    by_ea = {int(f["ea"], 16): f for f in fs}

    # 种子：直接引用分派器或标记字符串
    seeds = set()
    for ea, f in by_ea.items():
        refs = f.get("callees") or []
        strs = f.get("string_refs") or []
        if any(str(int(DISPATCHER)) in str(x) or f"{DISPATCHER:x}" in str(x).lower()
               for x in refs):
            seeds.add(ea)
        if any(MARKER_STR in str(s) for s in strs):
            seeds.add(ea)

    print("直接种子（引用 D3DX 分派器/字符串）:", len(seeds))
    for s in sorted(seeds)[:10]:
        print("   0x%08X  %s" % (s, by_ea[s].get("new_name") or by_ea[s].get("old_name")))

    # 反向闭包：种子被谁调用（向上），就是 D3DX 的公开 API 包装层
    callers_of = defaultdict(set)
    for ea, f in by_ea.items():
        for c in (f.get("callers") or []):
            try:
                callers_of[int(str(c), 16) if not str(c).isdigit() else int(c)].add(ea)
            except (ValueError, TypeError):
                pass

    d3dx = set(seeds)
    frontier = set(seeds)
    # 向上 4 层（D3DX API 包装层通常不深）
    for _ in range(4):
        nxt = set()
        for x in frontier:
            nxt |= callers_of.get(x, set())
        nxt -= d3dx
        if not nxt:
            break
        d3dx |= nxt
        frontier = nxt

    print("含向上闭包后的 D3DX 区大小:", len(d3dx))

    # 统计
    from collections import Counter
    kinds = Counter(by_ea[e]["kind"] for e in d3dx if e in by_ea)
    print("这些函数的 kind 分布:", dict(kinds))

    rng = sorted(d3dx)
    if rng:
        print("地址范围: 0x%08X .. 0x%08X" % (rng[0], rng[-1]))

    # 按 4KB 桶看集中度
    buckets = Counter(e >> 12 for e in d3dx)
    print("\n按 4KB 桶分布（只显示 >=5 个的桶）:")
    for b, n in sorted(buckets.items()):
        if n >= 5:
            print("   0x%08X  %3d 个" % (b * 0x1000, n))

    out = R / "docs" / "re_map" / "00-raw_inventory" / "_d3dx_region.json"
    out.write_text(json.dumps(
        {"dispatcher": hex(DISPATCHER), "marker": MARKER_STR,
         "count": len(d3dx), "eas": [hex(x) for x in sorted(d3dx)]},
        ensure_ascii=False, indent=1), encoding="utf-8")
    print("\nwrote", out.name)


if __name__ == "__main__":
    main()
