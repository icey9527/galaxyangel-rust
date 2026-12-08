# -*- coding: utf-8 -*-
# 可重复运行：headless IDA 反编译 Iks2DGrp.dll 文字渲染内部例程（第二批）
# 用法:
#   D:\idapro91\idat.exe -A -L"D:\ga_remake\target\re\ida_dec3.log" ^
#       -S"D:\ga_remake\tools\ida_iks2dgrp_dec3.py" "D:\ga_remake\target\re\Iks2DGrp.dll"
# 输出: D:\ga_remake\target\re\dec_text3.txt
import ida_auto
import ida_bytes
import ida_funcs
import ida_hexrays
import ida_nalt
import idc
import idautils

OUT = r"D:\ga_remake\target\re\dec_text3.txt"

TARGETS = [
    0x62090BD0,  # 首字符探测
    0x62090C20,  # 文本对象重置
    0x62090C80,  # 刷新
    0x62090D80,  # 转义解析（核心）
    0x62085050,  # 字形缓冲分配
    0x62087330,  # GetGlyphOutline 缓存（内含字符计数器）
    0x62085520,  # 字形释放
    0x62091540,  # 逐字提交
    0x620870B0,  # 子字体加载
    0x62087760,  # 光栅化后处理
    0x62087840,  # 绘制路径 A
    0x62087970,  # 绘制路径 B
    0x62090420,  # 文本对象 per-frame tick（虚表 slot 40）
    0x620903B0,  # 文本对象构造
]

_F = open(OUT, "w", encoding="utf-8", errors="replace")


def w(s=""):
    _F.write(str(s) + "\n")
    _F.flush()


def dec(ea, tag=""):
    fn = ida_funcs.get_func(ea)
    if not fn:
        w("// no func at 0x%08X" % ea)
        return
    w("")
    w("=" * 78)
    w("// %s func=0x%08X-%08X %s" % (tag, fn.start_ea, fn.end_ea, idc.get_func_name(fn.start_ea) or "?"))
    xr = [idc.get_func_name(x.frm) or ("0x%08X" % x.frm) for x in idautils.XrefsTo(fn.start_ea, 0)]
    w("// xrefs_to: %s" % ", ".join(xr[:20]))
    w("=" * 78)
    try:
        cf = ida_hexrays.decompile(fn.start_ea)
        w(str(cf) if cf is not None else "// decompile None")
    except Exception as e:
        w("// decompile failed: %s" % e)


def main():
    ida_auto.auto_wait()
    if not ida_hexrays.init_hexrays_plugin():
        w("!! hexrays init failed")
        return
    w("== imagebase=0x%X" % ida_nalt.get_imagebase())
    for ea in TARGETS:
        dec(ea)
    _F.close()


try:
    main()
finally:
    try:
        _F.flush()
        _F.close()
    except Exception:
        pass
