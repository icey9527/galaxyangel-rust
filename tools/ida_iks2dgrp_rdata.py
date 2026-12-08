# -*- coding: utf-8 -*-
# 可重复运行：headless IDA 转储 Iks2DGrp.dll 的 .rdata 常量字符串（不受 IDA 字符串类型启发影响）
# 用法:
#   D:\idapro91\idat.exe -A -L"D:\ga_remake\target\re\ida_rdata.log" ^
#       -S"D:\ga_remake\tools\ida_iks2dgrp_rdata.py" "D:\ga_remake\target\re\Iks2DGrp.dll"
# 输出: D:\ga_remake\target\re\rdata_strings.txt
#
# 目的：dump_basic.txt 用的是 idautils.Strings()（依赖 IDA 已标记的字符串类型），
#       会漏掉未被识别的小串（如被当作字节数组的初始化器）。
#       这里直接扫段落字节，按 >=3 个可打印字符切分，definite 值以 "?" 显示。
import re

import ida_auto
import ida_bytes
import ida_nalt
import ida_segment
import idautils

OUT = r"D:\ga_remake\target\re\rdata_strings.txt"
MINLEN = 3

_F = open(OUT, "w", encoding="utf-8", errors="replace")


def w(s=""):
    _F.write(str(s) + "\n")


def main():
    ida_auto.auto_wait()
    for seg in idautils.Segments():
        s = ida_segment.getseg(seg)
        name = ida_segment.get_segm_name(s) or "?"
        if name not in (".rdata", ".data", ".text"):
            continue
        size = s.end_ea - s.start_ea
        if size <= 0 or size > 0x200000:
            continue
        data = ida_bytes.get_bytes(s.start_ea, size)
        if not data:
            continue
        w("")
        w("=" * 70)
        w("== SECTION %s  0x%08X-0x%08X  (%d bytes)" % (name, s.start_ea, s.end_ea, size))
        w("=" * 70)
        # 可打印 ASCII 块
        for m in re.finditer(rb"[\x20-\x7e]{%d,}" % MINLEN, data):
            off = m.start()
            w("0x%08X  %s" % (s.start_ea + off, m.group().decode("ascii", "replace")))
    _F.close()


try:
    main()
finally:
    try:
        _F.flush()
        _F.close()
    except Exception:
        pass
