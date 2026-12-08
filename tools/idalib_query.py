#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""用 idalib 现场反编译 / 反汇编单个函数（不依赖 IDA GUI、不改 IDB）。

# 为什么要这个工具

项目里已有的 `reverse/ida_asm/*.asm` 是 **capstone 导出，不含数据段**，
`reverse/ida_pseudo/*.c` 是 **一次性批量导出，可能过期**。

本工具走 idalib，**直接打开 .i64**，取的是 IDA 自己的：
- Hex-Rays 伪 C（`decompile`）
- IDA 原生反汇编（`disasm`，含符号名、交叉引用注释）
- 数据段原始字节（`data`）

**这是「活体查验」**：结论与 asm/pseudo 文件不一致时，以本工具为准。

# 用法

```bash
# 伪 C（默认）
python tools/idalib_query.py dec --db D:/ga/GA_chs.exe.i64 --addr 0x405C70

# 原生反汇编（带 IDA 符号注释）
python tools/idalib_query.py dis --db D:/ga/GA_chs.exe.i64 --addr 0x405C70

# 读数据（vtable / 表 / 常量）
python tools/idalib_query.py data --db D:/ga/GA_chs.exe.i64 --addr 0x4D43D8 --size 160 --kind dword

# 读浮点常量
python tools/idalib_query.py data --db D:/ga/GA_chs.exe.i64 --addr 0x4D6A34 --size 16 --kind float

# 看某个地址被谁引用
python tools/idalib_query.py xrefs --db D:/ga/GA_chs.exe.i64 --addr 0x4D43D8
```

# 注意

- **只读**：`idapro.open_database(..., run_auto_analysis=False)`，不写盘
- 同一个 .i64 不能被两个进程同时打开（idalib 会独占）
- 必须用 `F:\\python311`（3.11），3.14 加载不了 idalib
"""

import argparse
import os
import struct
import sys

# ---- 必须先设 IDADIR 再 import idapro ----
IDADIR = os.environ.setdefault("IDADIR", r"D:\idapro91")
sys.path.insert(0, os.path.join(IDADIR, "idalib", "python"))

import idapro  # noqa: E402


def open_db(path):
    """打开 IDB，返回 idapro 句柄。不跑自动分析（快）。"""
    if not os.path.exists(path):
        sys.exit(f"IDB 不存在: {path}")
    idapro.open_database(path, run_auto_analysis=False)
    return True


def close_db():
    try:
        idapro.close_database()
    except Exception:
        pass


def cmd_dec(args):
    import ida_hexrays
    import ida_funcs
    import idaapi

    ea = resolve_ea(args.addr)
    if ea is None:
        sys.exit(f"解析不到地址/名字: {args.addr}")

    if not ida_hexrays.init_hexrays_plugin():
        sys.exit("Hex-Rays 不可用")

    cfunc = ida_hexrays.decompile(ea)
    if cfunc is None:
        sys.exit(f"反编译失败: 0x{ea:08X}")

    text = str(cfunc)
    lines = text.split("\n")
    if args.max_lines and len(lines) > args.max_lines:
        print("\n".join(lines[: args.max_lines]))
        print(f"\n... (共 {len(lines)} 行，已截断到 {args.max_lines})")
    else:
        print(text)


def cmd_dis(args):
    import ida_funcs
    import idautils
    import idc

    ea = resolve_ea(args.addr)
    if ea is None:
        sys.exit(f"解析不到地址/名字: {args.addr}")

    func = ida_funcs.get_func(ea)
    if func is None:
        # 非函数：从 ea 开始限制条数
        start, end = ea, ea + args.max_insn * 8
    else:
        start, end = func.start_ea, func.end_ea

    n = 0
    for ins_ea in idautils.Heads(start, end):
        if not idc.is_code(idc.get_full_flags(ins_ea)):
            continue
        line = idc.generate_disasm_line(ins_ea, idc.GENDSM_FORCE_CODE)
        cmt = idc.get_cmt(ins_ea, 0)
        extra = f"   ; {cmt}" if cmt else ""
        print(f"0x{ins_ea:08X}: {line}{extra}")
        n += 1
        if args.max_insn and n >= args.max_insn:
            print(f"... (截断到 {args.max_insn} 条)")
            break


def cmd_data(args):
    import ida_bytes
    import ida_nalt

    ea = resolve_ea(args.addr)
    if ea is None:
        sys.exit(f"解析不到地址/名字: {args.addr}")

    raw = ida_bytes.get_bytes(ea, args.size)
    if raw is None:
        sys.exit(f"读不到数据: 0x{ea:08X}")

    print(f"=== 0x{ea:08X} 起 {args.size} 字节 ===")
    print("原始:", " ".join(f"{b:02X}" for b in raw))
    print()

    if args.kind == "dword":
        for i in range(0, len(raw) - 3, 4):
            v = struct.unpack("<I", raw[i : i + 4])[0]
            print(f"  +0x{i:03X}  0x{ea + i:08X}  = 0x{v:08X} ({v})")
    elif args.kind == "float":
        for i in range(0, len(raw) - 3, 4):
            f = struct.unpack("<f", raw[i : i + 4])[0]
            print(f"  +0x{i:03X}  0x{ea + i:08X}  = {f:.9g}")
    elif args.kind == "pair":
        # {u32 name_ptr, u32 value} 结构
        for i in range(0, len(raw) - 7, 8):
            p = struct.unpack("<I", raw[i : i + 4])[0]
            v = struct.unpack("<I", raw[i + 4 : i + 8])[0]
            s = ""
            if 0x400000 <= p < 0x700000:
                sb = ida_bytes.get_strlit_contents(p, -1, 0)
                if sb:
                    try:
                        s = sb.decode("gbk")
                    except Exception:
                        s = sb.decode("latin-1")
            print(f"  +0x{i:03X}  0x{ea + i:08X}  name=0x{p:08X} {s!r:20s} value={v} (0x{v:X})")
    elif args.kind == "str":
        try:
            print("  ", raw.decode("gbk"))
        except Exception:
            print("  ", raw.decode("latin-1"))


def cmd_xrefs(args):
    import idautils
    import idc

    ea = resolve_ea(args.addr)
    if ea is None:
        sys.exit(f"解析不到地址/名字: {args.addr}")

    print(f"=== 指向 0x{ea:08X} 的引用 ===")
    n = 0
    for x in idautils.XrefsTo(ea):
        fn = idc.get_func_name(x.frm)
        line = idc.generate_disasm_line(x.frm, 0)
        print(f"  from 0x{x.frm:08X}  [{fn or '?'}]  {line}")
        n += 1
        if n > 100:
            print("  ...(>100)")
            break
    if n == 0:
        print("  （无）")


def resolve_ea(s):
    """支持 '0x405C70' / 'sub_405C70' / 十进制。"""
    import idaapi
    import idc

    s = s.strip()
    if s.lower().startswith("0x"):
        return int(s, 16)
    # 尝试当名字
    ea = idc.get_name_ea_simple(s)
    if ea != idaapi.BADADDR:
        return ea
    # 尝试纯数字
    try:
        return int(s, 0)
    except ValueError:
        pass
    # 尝试当作十六进制
    try:
        return int(s, 16)
    except ValueError:
        return None


def main():
    ap = argparse.ArgumentParser(description="idalib 现场查询（只读）")
    sub = ap.add_subparsers(dest="cmd", required=True)

    for name, fn in (("dec", cmd_dec), ("dis", cmd_dis), ("data", cmd_data), ("xrefs", cmd_xrefs)):
        p = sub.add_parser(name)
        p.add_argument("--db", required=True, help=".i64 路径")
        p.add_argument("--addr", required=True, help="地址 / 符号名")
        if name in ("dec",):
            p.add_argument("--max-lines", type=int, default=0)
            p.add_argument("--offset", type=int, default=0)
        if name in ("dis",):
            p.add_argument("--max-insn", type=int, default=0)
        if name == "data":
            p.add_argument("--size", type=int, default=64)
            p.add_argument("--kind", default="dword",
                           choices=["dword", "float", "pair", "str"])
        p.set_defaults(func=fn)

    args = ap.parse_args()
    open_db(args.db)
    try:
        args.func(args)
    finally:
        close_db()


if __name__ == "__main__":
    main()
