#!/usr/bin/env python3
"""Stage 0 权威导出器：用 IDA idalib(9.1) 直接 dump 全量函数事实。

为什么不用 MCP：6 个二进制 × 数千函数，逐个 MCP 调用太慢。
idalib 是同一套 IDA 引擎，脚本内直接跑，一次拿全。

产出 `docs/re_map/00-raw_inventory/_ida_facts.json`：
    { module: { meta:{...}, funcs:[ {...} ], strings:[...], imports:[...] } }

关键：IDA 自带 FLIRT 签名库，能标出 library_functions，
这是 CRT 判定最权威的依据（远胜正则启发式）。

用法：
    $env:IDADIR='D:\idapro91'
    F:\python311\python.exe tools/remap/dump_ida.py            # 全部
    F:\python311\python.exe tools/remap/dump_ida.py IksSnd     # 单个
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "re_map" / "00-raw_inventory"
FACTS = OUT / "_ida_facts.json"

BINS = {
    "IksBase": r"D:\ga\IksBase.dll",
    "IksApp": r"D:\ga\IksApp.dll",
    "IksSnd": r"D:\ga\IksSnd.dll",
    "Iks2DGrp": r"D:\ga\Iks2DGrp.dll",
    "Iks3DGrp": r"D:\ga\Iks3DGrp.dll",
    "GA_chs_window": r"D:\ga\GA_chs_window.exe",
}


def dump_one(path: str) -> dict:
    import idapro

    rc = idapro.open_database(path, True)
    if rc != 0:
        raise SystemExit(f"open_database({path}) failed rc={rc}")

    import ida_funcs
    import ida_bytes
    import ida_name
    import idaapi
    import idautils
    import idc
    import ida_nalt
    import ida_entry
    import ida_loader
    import ida_segment

    meta = {
        "path": path,
        "imagebase": hex(ida_nalt.get_imagebase()),
        "md5": ida_nalt.retrieve_input_file_md5().hex(),
        "filesize": ida_nalt.retrieve_input_file_size(),
        "procname": idaapi.get_inf_structure().procname if hasattr(idaapi, "get_inf_structure") else "",
    }

    # 段
    segs = []
    for s in idautils.Segments():
        sg = idaapi.getseg(s)
        if sg:
            segs.append({"name": ida_segment.get_segm_name(sg),
                         "start": hex(sg.start_ea), "end": hex(sg.end_ea)})
    meta["segments"] = segs

    # 导出表：ea -> 名字
    exports = {}
    for i in range(ida_entry.get_entry_qty()):
        ordn = ida_entry.get_entry_ordinal(i)
        ea = ida_entry.get_entry(ordn)
        nm = ida_entry.get_entry_name(ordn)
        if ea:
            exports[ea] = nm

    funcs = []
    for ea in idautils.Functions():
        f = ida_funcs.get_func(ea)
        if not f:
            continue
        flags = f.flags
        name = ida_funcs.get_func_name(ea) or f"sub_{ea:X}"
        size = f.end_ea - f.start_ea
        # IDA 的库函数标志（FLIRT 识别为 CRT/库代码）
        is_lib = bool(flags & ida_funcs.FUNC_LIB)
        is_thunk = bool(flags & ida_funcs.FUNC_THUNK)
        is_noret = bool(flags & ida_funcs.FUNC_NORET)

        # 被调者：遍历**函数体内每一条指令**的 xref（只取跳转/调用类）
        # 只在函数入口取 xref 会漏掉 99% 的调用，必须全函数扫描
        callees = []
        call_sites = []
        for ins_ea in idautils.Heads(f.start_ea, f.end_ea):
            for xr in idautils.XrefsFrom(ins_ea, idaapi.XREF_FAR | idaapi.XREF_ALL):
                if not xr.to:
                    continue
                if xr.type in (idaapi.fl_CN, idaapi.fl_CF, idaapi.fl_JN, idaapi.fl_JF):
                    tf = ida_funcs.get_func(xr.to)
                    if tf and tf.start_ea != f.start_ea:
                        callees.append(tf.start_ea)
                        call_sites.append(xr.frm if hasattr(xr, "frm") else ins_ea)
        # 调用者：所有指向本函数的代码引用
        callers = []
        for xr in idautils.XrefsTo(ea, idaapi.XREF_FAR | idaapi.XREF_ALL):
            if xr.iscode:
                cf = ida_funcs.get_func(xr.frm)
                if cf:
                    callers.append(cf.start_ea)
        funcs.append({
            "ea": ea,
            "end": f.end_ea,
            "size": size,
            "name": name,
            "export": exports.get(ea),
            "is_lib": is_lib,
            "is_thunk": is_thunk,
            "is_noret": is_noret,
            "callers": sorted(set(callers)),
            "callees": sorted(set(callees)),
            "call_sites": sorted(set(call_sites)),
        })

    # 字符串（IDA 的字符串表）
    strings = []
    for item in idautils.Strings():
        try:
            strings.append({"ea": item.ea, "type": str(item.strtype),
                            "value": str(item)})
        except Exception:
            continue

    # 导入
    imports = []
    try:
        for i in range(ida_nalt.get_import_module_qty()):
            modname = ida_nalt.get_import_module_name(i)

            def cb(ea, name, ordn):
                if name:
                    imports.append({"module": modname, "ea": ea, "name": name})
                return True

            ida_nalt.enum_import_names(i, cb)
    except Exception:
        pass

    # IAT 地址 -> 导入名，用于给函数标注它调了哪些 API
    iat = {i["ea"]: f"{i['module']}!{i['name']}" for i in imports}
    funcs_by_ea2 = {f["ea"]: f for f in funcs}
    for f in funcs:
        apis = set()
        for ins_ea in idautils.Heads(f["ea"], f["end"]):
            if not ida_bytes.is_code(ida_bytes.get_flags(ins_ea)):
                continue
            for xr in idautils.XrefsFrom(ins_ea, idaapi.XREF_FAR | idaapi.XREF_ALL):
                if xr.to in iat:
                    apis.add(iat[xr.to])
        f["apis"] = sorted(apis)

    idapro.close_database(False)
    return {"meta": meta, "funcs": funcs, "strings": strings, "imports": imports}


def ida_imports_count():
    return 0


def main():
    targets = sys.argv[1:] or list(BINS)
    OUT.mkdir(parents=True, exist_ok=True)

    allf = {}
    if FACTS.exists():
        allf = json.loads(FACTS.read_text(encoding="utf-8"))

    for mod in targets:
        if mod not in BINS:
            raise SystemExit(f"未知模块 {mod}")
        print(f"[{mod}] dumping …", flush=True)
        d = dump_one(BINS[mod])
        n = len(d["funcs"])
        lib = sum(1 for f in d["funcs"] if f["is_lib"])
        unk = sum(1 for f in d["funcs"] if f["name"].startswith("sub_"))
        print(f"  funcs={n} lib={lib} unnamed={unk} strings={len(d['strings'])} imports={len(d['imports'])}")
        allf[mod] = d

    FACTS.write_text(json.dumps(allf, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"\nwrote {FACTS}  ({FACTS.stat().st_size/1024/1024:.1f} MB)")


if __name__ == "__main__":
    main()
