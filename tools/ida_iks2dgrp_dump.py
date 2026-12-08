# -*- coding: utf-8 -*-
# 可重复运行：用 headless IDA(idat -A -S) 导出 Iks2DGrp.dll 的
#   导出表 / 导入表 / 字符串表 / 函数清单
# 用法:
#   D:\idapro91\idat.exe -A -S"D:\ga_remake\tools\ida_iks2dgrp_dump.py" ^
#       "D:\ga_remake\target\re\Iks2DGrp.dll"
# 输出: D:\ga_remake\target\re\dump_basic.txt
import ida_auto
import ida_entry
import ida_funcs
import ida_bytes
import idautils
import idc
import ida_nalt
import ida_ida

OUT = r"D:\ga_remake\target\re\dump_basic.txt"


def w(f, s=""):
    f.write(s + "\n")
    f.flush()


def main():
    ida_auto.auto_wait()
    with open(OUT, "w", encoding="utf-8", errors="replace") as f:
        w(f, "== imagebase=0x%X  min_ea=0x%X max_ea=0x%X" % (
            ida_nalt.get_imagebase(), ida_ida.inf_get_min_ea(), ida_ida.inf_get_max_ea()))
        w(f, "== file: %s" % ida_nalt.get_input_file_path())

        w(f, "\n== EXPORTS (%d) ==" % len(list(idautils.Entries())))
        for idx, ordn, ea, name in idautils.Entries():
            w(f, "ord=%4d ea=0x%08X %s" % (ordn, ea, name))

        w(f, "\n== IMPORTS ==")
        nimps = ida_nalt.get_import_module_qty()
        for i in range(nimps):
            modname = ida_nalt.get_import_module_name(i) or "?"
            w(f, "-- module: {modname}".format(modname=modname))
            names = []

            def cb(ea, name, ordinal):
                names.append((ea, name, ordinal))
                return True

            ida_nalt.enum_import_names(i, cb)
            for ea, name, ordinal in names:
                w(f, "   ea=0x%08X %s" % (ea, name if name else ("#%d" % ordinal)))

        fns = list(idautils.Functions())
        w(f, "\n== FUNCTIONS: {n}".format(n=len(fns)))

        w(f, "\n== STRINGS ==")
        for s in idautils.Strings():
            try:
                txt = str(s)
            except Exception:
                txt = "<decode-error>"
            w(f, f"0x{s.ea:08X} len={s.length:4d} {txt}")
    print("dump_basic done ->", OUT)
    idc.qexit(0)


main()
