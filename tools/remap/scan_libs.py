"""跨模块检测「伪装成业务的静态库代码」。

从 10 个批次的实证中总结出可机器判定的信号。
不依赖文本关键词（Hex-Rays 不含模板符号），只依赖机器码/数据段特征。

已确证的库：
  · D3DX8 PSGP 分派器：push 39h(57槽) + rep movsd + "DisableD3DXPSGP" + CPUID 特征
  · STL 容器模板：红黑树哨兵全局（.data 里自指结构，被大量小函数引用）

用法：
    python tools/remap/scan_libs.py            # 全部模块
    python tools/remap/scan_libs.py --module Iks3DGrp
"""
import argparse
import json
import re
import struct
from collections import Counter
from pathlib import Path

import pefile

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm"
PSEUDO = R / "reverse" / "ida_pseudo"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
OUTDIR = R / "docs" / "re_map" / "00-raw_inventory"

D3DX_MARKER = "DisableD3DXPSGP"
PROC = re.compile(r"^([\w?$@.]+)\s+proc near", re.M)


def find_d3dx(asm_text: str, procs: list) -> dict:
    """定位 D3DX8 PSGP 分派器与它的表。

    特征串 "DisableD3DXPSGP" 的 xref 所在 proc = 分派器。
    它附近必然有 `push 39h` (57 槽) + `off_XXXX` 两个表地址。
    """
    res = {"found": False}
    pos = asm_text.find(D3DX_MARKER)
    if pos < 0:
        return res

    # 找包含该串引用的 proc
    owner = None
    for i, (name, p) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(asm_text)
        if p <= pos < end:
            owner = (name, p, end)
            break
    if not owner:
        return res

    name, lo, hi = owner
    body = asm_text[lo:hi]
    # 57 槽 = 0x39
    slots57 = bool(re.search(r"push\s+39h", body, re.I))
    has_movsd = "rep movsd" in body.lower() or "rep movsd" in body
    # 提取两张表
    tables = re.findall(r"offset\s+(off_[0-9A-Fa-f]+)", body)

    res.update({
        "found": True,
        "dispatcher": name,
        "slots57": slots57,
        "rep_movsd": has_movsd,
        "tables": sorted(set(tables)),
    })
    return res


def find_stl_sentinels(pe_path: Path, asm_text: str, procs: list) -> list:
    """找 STL 红黑树哨兵：.data 里自指的结构（[x] == x）。

    返回候选哨兵 VA 列表（用于后续按「函数体是否引用该 VA」归类）。
    """
    try:
        pe = pefile.PE(str(pe_path), fast_load=True)
    except Exception:
        return []
    base = pe.OPTIONAL_HEADER.ImageBase
    out = []
    for sec in pe.sections:
        nm = sec.Name.rstrip(b"\x00").decode(errors="replace")
        if nm not in (".data", ".rdata"):
            continue
        d = sec.get_data()
        va = base + sec.VirtualAddress
        for off in range(0, len(d) - 8, 4):
            v = struct.unpack_from("<I", d, off)[0]
            if v == va + off and v >= base:
                out.append(v)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--module")
    args = ap.parse_args()

    master = json.loads(MASTER.read_text(encoding="utf-8"))
    report = {}

    for mod, mm in master["modules"].items():
        if args.module and mod != args.module:
            continue
        asm_p = ASM / f"{mod}.asm"
        if not asm_p.exists():
            # EXE 的 asm 命名带 .exe（如 GA_chs_window.exe.asm）
            cand = list(ASM.glob(f"{mod}*.asm"))
            asm_p = cand[0] if cand else asm_p
        # 二进制原件在 D:\ga\ 下
        pe_p = R / "reverse" / "bin" / f"{mod}.dll"
        for p in (R / "reverse" / "bin" / f"{mod}.dll",
                  R / "reverse" / "bin" / f"{mod}.exe",
                  Path(r"D:\ga") / f"{mod}.dll",
                  Path(r"D:\ga") / f"{mod}.exe"):
            if p.exists():
                pe_p = p
                break
        if not asm_p.exists():
            print(f"[{mod}] 无汇编文件，跳过")
            continue

        text = asm_p.read_text(encoding="utf-8", errors="replace")
        procs = [(m.group(1), m.start()) for m in PROC.finditer(text)]

        d3 = find_d3dx(text, procs)
        sinfo = {"module": mod, "procs": len(procs), "d3dx": d3}

        print(f"\n[{mod}]  proc={len(procs)}")
        if d3.get("found"):
            print(f"  D3DX8 分派器: {d3['dispatcher']}  "
                  f"57槽={d3['slots57']}  rep_movsd={d3['rep_movsd']}")
            print(f"  表: {', '.join(d3['tables'][:6])}")
        else:
            print("  无 D3DX8 特征")

        if pe_p.exists():
            sents = find_stl_sentinels(pe_p, text, procs)
            sinfo["stl_candidates"] = [f"0x{s:08X}" for s in sents[:10]]
            print(f"  STL 哨兵候选: {len(sents)} 个 {sinfo['stl_candidates'][:4]}")
        report[mod] = sinfo

    out = OUTDIR / "_lib_scan.json"
    out.write_text(json.dumps(report, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"\nwrote {out.name}")


if __name__ == "__main__":
    main()
