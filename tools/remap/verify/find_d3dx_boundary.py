"""用「函数边界 + 调用图连通分量」判定 Iks2DGrp 的 D3DX8 静态库区。

不靠脆弱的分派器引用，改用两个稳健信号：
  1. `sub_620E426A` 是 D3DX 分派安装器（已核实，伪 C 79101 行）
  2. D3DX 区自成一个强连通的大调用簇，且**几乎不引用业务字符串**

判定：从 0x620CB7C5（B009 下限）开始，按地址连续段找「不含任何业务字符串引用、
且调用图内部闭环」的最大区间。
"""
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
ASM = R / "reverse" / "ida_asm" / "Iks2DGrp.dll.asm"


def parse_addr(x):
    """把各种形式的地址字段统一成 int。"""
    if isinstance(x, int):
        return x
    s = str(x).strip()
    m = re.search(r"0x([0-9A-Fa-f]+)", s)
    if m:
        return int(m.group(1), 16)
    if s.isdigit():
        return int(s)
    return None


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    fs = m["modules"]["Iks2DGrp"]["functions"]
    by_ea = {int(f["ea"], 16): f for f in fs}

    # ---- 信号 1：调用 sub_620E426A ----
    disp = 0x620E426A
    calls_disp = set()
    for ea, f in by_ea.items():
        for c in (f.get("callees") or []):
            if parse_addr(c) == disp:
                calls_disp.add(ea)
    print("直接调用分派器 sub_620E426A 的:", len(calls_disp))

    # ---- 信号 2：不含字符串引用的连续大段 ----
    # 先看 0x620CB000 之后每 4KB 桶的「有字符串引用」比例
    print("\n=== 0x620CB000 之后 4KB 桶：函数数 / 有字符串 / 有 API ===")
    b_tot, b_str, b_api = Counter(), Counter(), Counter()
    for ea, f in by_ea.items():
        b = ea >> 12
        b_tot[b] += 1
        if f.get("string_refs"):
            b_str[b] += 1
        if f.get("apis"):
            b_api[b] += 1

    for b in sorted(b_tot):
        va = b * 0x1000
        if va < 0x620CB000:
            continue
        if b_tot[b] < 3:
            continue
        print("  0x%08X  函数 %3d  字符串 %2d  API %2d" %
              (va, b_tot[b], b_str[b], b_api[b]))

    # ---- 信号 3：D3DX 区的上界，用「最后一个引用 D3DX 标志的函数」定 ----
    # D3DX 特征串
    D3DX_MARKS = ["D3DX", "d3dx", "DisableD3DXPSGP", "AttributeSort",
                  "VertexCache", "D3DXMesh"]
    d3dx_str = set()
    for ea, f in by_ea.items():
        for s in (f.get("string_refs") or []):
            if any(k in str(s) for k in D3DX_MARKS):
                d3dx_str.add(ea)
    print("\n引用 D3DX 特征字符串的函数:", len(d3dx_str))
    if d3dx_str:
        lo, hi = min(d3dx_str), max(d3dx_str)
        print("  地址范围: 0x%08X .. 0x%08X" % (lo, hi))
        for e in sorted(d3dx_str)[:12]:
            f = by_ea[e]
            print("    0x%08X  %s" % (e, (f.get("string_refs") or [""])[0][:60]))

    # ---- 综合：候选 D3DX 区 = 从 0x620CB7C5 到第一个「有业务字符串」桶 ----
    print("\n=== 候选边界分析（从 0x620CB7C5 往后找第一个有字符串的桶）===")
    start = 0x620CB7C5
    for b in sorted(b_tot):
        va = b * 0x1000
        if va < start:
            continue
        if b_str[b] > 0:
            print("  第一个有字符串的桶: 0x%08X（%d 个）→ D3DX 区上界约 0x%08X"
                  % (va, b_str[b], va))
            break


if __name__ == "__main__":
    main()
