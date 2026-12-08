# -*- coding: utf-8 -*-
# 可重复运行：headless IDA 反编译 Iks2DGrp.dll 文本对象内部例程（按 EA 列表）
# 用法:
#   D:\idapro91\idat.exe -A -L"D:\ga_remake\target\re\ida_dec2.log" ^
#       -S"D:\ga_remake\tools\ida_iks2dgrp_dec2.py" "D:\ga_remake\target\re\Iks2DGrp.dll"
# 输出: D:\ga_remake\target\re\dec_text2.txt
import ida_auto
import ida_funcs
import ida_hexrays
import ida_lines
import ida_nalt
import idc
import idautils

OUT = r"D:\ga_remake\target\re\dec_text2.txt"

# 待反编译函数起始 EA（来自 dec_text.txt 的调用链）
TARGETS = [
    0x62090940,  # 文本设定（ResetText/CreateTextObj 的唯一内部调用）
    0x62087C80,  # 引用 GetGlyphOutlineA 的绘制例程
    0x6208BD10,  # UpdateObjects 里每个对象的 per-frame 更新（带外部 tick 参数）
    0x6208B660,  # 链表遍历
    0x62085260,  # TextMetrics / SelectObject / glyph 缓存
    0x62084980,  # SetFontTable
    0x62084D40,  # CreateFontIndirectA
    0x62084B00,  # SetFont -> 内部
    0x62084EA0,  # SetFontSmooth -> 内部
    0x62085010,  # SetFontDefaultColor -> 内部
    0x620903B0,  # 文本对象构造
    0x6208D700,  # Render 内部 1
    0x6208DA00,  # Render 内部 2
]

_F = open(OUT, "w", encoding="utf-8", errors="replace")


def w(s=""):
    _F.write(str(s) + "\n")
    _F.flush()


def disasm(ea_start, ea_end, limit=400):
    ea = ea_start
    n = 0
    while ea < ea_end and ea != idc.BADADDR and n < limit:
        w("  %08X  %s" % (ea, ida_lines.generate_disasm_line(ea, 0) or ""))
        nxt = idc.next_head(ea, ea_end)
        if nxt <= ea:
            break
        ea = nxt
        n += 1


def dec(ea, tag=""):
    fn = ida_funcs.get_func(ea)
    if not fn:
        w("// no func at 0x%08X" % ea)
        return
    w("")
    w("=" * 78)
    w("// %s func=0x%08X-%08X %s" % (tag, fn.start_ea, fn.end_ea, idc.get_func_name(fn.start_ea) or "?"))
    try:
        cf = ida_hexrays.decompile(fn.start_ea)
        w("=" * 78)
        w(str(cf) if cf is not None else "// decompile None")
    except Exception as e:
        w("// decompile failed: %s" % e)
    w("")
    w("-- disasm --")
    disasm(fn.start_ea, fn.end_ea)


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
