#!/usr/bin/env python3
"""函数边界来源。

优先级：
  1. `reverse/ida_pseudo/<模块>.index.json`（IDA 导出，最权威）—— 5 个主模块都有
  2. 从 `reverse/ida_asm/<模块>.asm` 解析 `xxx proc near` 行 —— Iks3DGrp 用这个
     （该 DLL 没有 IDA 伪 C 导出，但汇编归档里有 1,495 个 proc 边界）

产出统一格式：{name: {"ea": int, "end": int, "line": int|None}}
"""
from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
IDX_DIR = ROOT / "reverse" / "ida_pseudo"
ASM_DIR = ROOT / "reverse" / "ida_asm"

PROC_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+proc\s+near", re.M)
ENDP_RE = re.compile(r"^([A-Za-z_?$@][\w?$@]*)\s+endp", re.M)


def load_index(module: str) -> tuple[dict, str]:
    """返回 (index_dict, source_desc)。"""
    p = IDX_DIR / f"{module}.index.json"
    if p.exists():
        return json.loads(p.read_text(encoding="utf-8")), f"index.json ({p.name})"

    # 汇编归档命名有两种：<模块>.dll.asm（DLL）与 <模块>.exe.asm（EXE），也容忍裸 <模块>.asm
    candidates = [
        ASM_DIR / f"{module}.dll.asm",
        ASM_DIR / f"{module}.exe.asm",
        ASM_DIR / f"{module}.asm",
    ]
    for asm in candidates:
        if asm.exists():
            idx = _index_from_asm(asm)
            return idx, f".asm proc/endp ({asm.name}, {len(idx)} funcs)"

    raise SystemExit(
        f"{module}: 既无 index.json 也无 .asm，无法确定函数边界。\n"
        f"  找过：{p}\n         " + "\n         ".join(str(c) for c in candidates)
    )


def _index_from_asm(path: Path) -> dict:
    """从 IDA 风格 .asm 解析函数边界。

    IDA 的 .asm 里函数名形如 `sub_10001150 proc near`，地址编码在名字里；
    也有 `?Foo@CBar@@... proc near` 这种名字不含地址的，靠 `;org`/前置地址行定位。

    这里用「proc 名 -> 下一条 proc 的起始」来定 end，末条用文件里最后一个
    `endp` 前的地址，兜底用 .text 末尾。
    """
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()

    # 1. 收集所有 proc 起始（行号 + 名字）
    procs: list[tuple[int, str]] = []
    for i, line in enumerate(lines):
        m = re.match(r"^([A-Za-z_?$@][\w?$@]*)\s+proc\s+near", line)
        if m:
            procs.append((i, m.group(1)))
    if not procs:
        raise SystemExit(f"{path}: 没找到 proc 定义")

    # 2. 名字里的地址（sub_XXXX / off_XXXX 等）
    def addr_from_name(nm: str) -> int | None:
        m = re.search(r"_([0-9A-Fa-f]{8})$", nm)
        if m:
            return int(m.group(1), 16)
        return None

    # 3. 对每个 proc，找它块内第一条带地址的指令行来决定真实 ea
    addr_line_re = re.compile(r"^\s+([0-9A-Fa-f]{8})\s")
    built: dict[str, dict] = {}
    for k, (ln, name) in enumerate(procs):
        ea = addr_from_name(name)
        if ea is None:
            # 往后找首个 "XXXXXXXX  " 指令行
            for j in range(ln, min(ln + 12, len(lines))):
                m = addr_line_re.match(lines[j])
                if m:
                    ea = int(m.group(1), 16)
                    break
        if ea is None:
            continue
        built[name] = {"ea": ea, "end": 0, "line": None}

    # 4. end = 下一个 proc 的 ea（按地址排序），末条给个保守长度
    items = sorted(built.items(), key=lambda kv: kv[1]["ea"])
    for k, (name, meta) in enumerate(items):
        if k + 1 < len(items):
            meta["end"] = items[k + 1][1]["ea"]
        else:
            meta["end"] = meta["ea"] + 16   # 兜底，几乎用不到
    # 去掉重叠/异常
    out = {}
    for name, meta in items:
        if meta["end"] > meta["ea"]:
            out[name] = meta
    return out
