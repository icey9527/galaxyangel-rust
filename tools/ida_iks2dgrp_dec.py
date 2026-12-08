# -*- coding: utf-8 -*-
# 可重复运行：headless IDA 反编译 Iks2DGrp.dll 里文字渲染相关函数
# 用法:
#   D:\idapro91\idat.exe -A -L"...\ida_dec.log" -S"D:\ga_remake\tools\ida_iks2dgrp_dec.py" ^
#       "D:\ga_remake\target\re\Iks2DGrp.dll"
# 输出: D:\ga_remake\target\re\dec_text.txt
import ida_auto
import ida_bytes
import ida_funcs
import ida_hexrays
import ida_nalt
import idautils
import idc

OUT = r"D:\ga_remake\target\re\dec_text.txt"

# 关心的导出（名字子串）
NAME_SUBSTR = [
    "ResetText", "CreateTextObj", "SetFont", "IsFontSmooth", "GetTextMetricsA",
    "Render@CGMan", "UpdateObjects", "Init@CGMan", "SetFontTable",
    "SetFontDefaultColor", "SetFontSmooth", "GetRect", "Move@CGMan", "SetState",
]
# 关心的导入（名字）
IMP_NAMES = [
    "GetTickCount", "GetGlyphOutlineA", "CreateFontIndirectA", "GetTextMetricsA",
    "timeGetTime", "QueryPerformanceCounter", "Sleep", "SelectObject",
]

f = open(OUT, "w", encoding="utf-8", errors="replace")

def w(s=""):
    f.write(s + "\n")
    f.flush()

def dec(ea, tag=""):
    try:
        cf = ida_hexrays.decompile(ea)
    except Exception as e:
        w("// decompile failed 0x%08X: %s" % (ea, e))
        return
    if cf is None:
        w("// decompile returned None 0x%08X" % ea)
        return
    w("\n" + "=" * 78)
    fn = ida_funcs.get_func(ea)
    nm = idc.get_func_name(ea) or "?"
    w("// %s  func=0x%08X-%08X  %s" % (tag, fn.start_ea, fn.end_ea, nm))
    callers = [idc.get_func_name(x.frm) or hex(x.frm) for x in idautils.XrefsTo(fn.start_ea, 0)]
    w("// xrefs_to: %s" % ", ".join(callers))
    w("=" * 78)
    for line in str(cf).splitlines():
        w(line)

def main():
    ida_auto.auto_wait()
    if not ida_hexrays.init_hexrays_plugin():
        w("!! hexrays init failed")
        return
    w("== imagebase=0x%X" % ida_nalt.get_imagebase())

    # 导入名 -> ea 集合
    imp_ea = {}
    for i in range(ida_nalt.get_import_module_qty()):
        def cb(ea, name, ordinal, _i=i):
            if name:
                imp_ea.setdefault(name, []).append(ea)
            return True
        ida_nalt.enum_import_names(i, cb)

    for nm in IMP_NAMES:
        eas = imp_ea.get(nm, [])
        w("\n## IMPORT %s -> %s" % (nm, ", ".join("0x%08X" % e for e in eas)))
        for ea in eas:
            for x in idautils.XrefsTo(ea, 0):
                fn = ida_funcs.get_func(x.frm)
                if fn:
                    w("   called from %s (0x%08X) at 0x%08X" % (
                        idc.get_func_name(fn.start_ea) or "?", fn.start_ea, x.frm))

    done = set()
    # 1) 按导出名
    for idx, ordn, ea, name in idautils.Entries():
        if not name:
            continue
        if any(sub.lower() in name.lower() for sub in NAME_SUBSTR):
            fn = ida_funcs.get_func(ea)
            if fn and fn.start_ea not in done:
                done.add(fn.start_ea)
                dec(fn.start_ea, "EXPORT " + name)
    # 2) 所有引用关键导入的函数
    for nm in IMP_NAMES:
        for ea in imp_ea.get(nm, []):
            for x in idautils.XrefsTo(ea, 0):
                fn = ida_funcs.get_func(x.frm)
                if fn and fn.start_ea not in done:
                    done.add(fn.start_ea)
                    dec(fn.start_ea, "REFERENCES " + nm)
    w("\n// total decompiled: %d" % len(done))
    f.close()

try:
    main()
finally:
    try:
        f.flush()
        f.close()
    except Exception:
        pass
