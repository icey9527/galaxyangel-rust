#!/usr/bin/env python3
"""Stage 0 主索引生成器（IDA 权威版）。

数据源优先级（R001 裁决后确立）：
  1. `_ida_facts.json` —— IDA 9.1 idalib 导出，**权威**
     · 函数边界（含 IDA 自动识别的 thunk / 库函数）
     · FLIRT 库函数标志 is_lib（CRT 判定的黄金标准）
     · 调用者/被调者（含间接调用，IDA 已解析）
     · 字符串表、导入表
  2. `reverse/ida_pseudo/*.index.json` —— 伪 C 行号（IDA 导出，行号实测 0 错）
  3. `reverse/ida_asm/*.asm` —— 归档证据
  4. capstone —— 仅用于补充 IDA 未覆盖的细节（Iks3DGrp 的 asm 边界）

产出：
  docs/re_map/00-raw_inventory/functions.master.json
  docs/re_map/00-raw_inventory/<模块>.md
  docs/re_map/00-raw_inventory/STATS.md
  docs/re_map/VTABLES.md          （虚表槽位表，Stage 0 初版）
"""
from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "re_map" / "00-raw_inventory"
EH_SKEL = OUT / "_eh_skeleton.json"
FACTS = OUT / "_ida_facts.json"
IDX_DIR = ROOT / "reverse" / "ida_pseudo"

sys.path.insert(0, str(Path(__file__).resolve().parent))
from binmap import BinaryMap, BINARIES  # noqa: E402

ORDER = ["IksBase", "IksApp", "IksSnd", "Iks2DGrp", "Iks3DGrp", "GA_chs_window"]

# 游戏资源字符串特征 —— Q4 安全兜底
RES_RE = re.compile(
    r"\.(rat|tbl|t32|t16|wav|scn|pak|tan|tbm|iidx|pcm|gdt|dat|ini|log)\b", re.I
)
# 命名空间前缀：判断是否业务类
GAME_CLASS = re.compile(
    r"^(CGMan|CDS|CMusic|CIdxRead|CMem|CDShow|CD3DCursor|CAppFrame|CD3DFrame|"
    r"CMMTimer|CTimeCounter|CRez|CMObjMgr|CAppFrame)"
)
MSVC_CLASS = re.compile(r"^\?\?[0-9]([A-Za-z_]\w*)@@|^\?([A-Za-z_]\w*)@@|^([A-Za-z_]\w*)::")


def load_facts() -> dict:
    if not FACTS.exists():
        raise SystemExit(
            f"缺 {FACTS}\n先跑：\n"
            f'  $env:IDADIR=\'D:\\idapro91\'\n'
            f"  F:\\python311\\python.exe tools/remap/dump_ida.py"
        )
    return json.loads(FACTS.read_text(encoding="utf-8"))


def load_pseudo_lines(module: str) -> dict[int, int]:
    """ea -> 伪 C 行号。"""
    p = IDX_DIR / f"{module}.index.json"
    if not p.exists():
        return {}
    idx = json.loads(p.read_text(encoding="utf-8"))
    return {m["ea"]: m.get("line") for m in idx.values()}


def detect_libjpeg(bm: BinaryMap, funcs: list[dict],
                   imagebase: int = 0) -> set[int]:
    """识别 IJG libjpeg 6b 静态库区（SKILL §3.0.19）。

    libjpeg 通过 `cinfo->err->error_exit` / `cinfo->dct->...` 等**函数指针**调用，
    静态字符串引用极少，调用图也抓不全。所以用**模块 + 地址簇**判定。

    铁证（已在 Iks2DGrp 的汇编里核实）：
      · jerror.c 消息表 off_62112BF0（asm 行 243533）含
        "Bogus message code %d" / "ALIGN_TYPE is wrong, please fix" /
        "MAX_ALLOC_CHUNK is wrong, please fix" / "Wrong JPEG library version: ..."
      · jmarker.c trace 串 "JFIF APP0 marker" / "Adobe APP14 marker"
      · dword_621147A0 = jpeg_natural_order（zigzag 表），5 处引用

    ★ 致命陷阱：IksApp.dll 的地址空间也是 0x620E7xxx–0x620Fxxxx，
      与 Iks2DGrp 的 libjpeg 区**数值重叠**。早期版本只按地址区间判，
      把 IksApp 的 364 个业务函数误判成 libjpeg（business 186→145）。
      必须用 **imagebase 区分模块**。

    实测 Iks2DGrp 核心区 0x620E7000–0x620FACE0 集中约 370 个函数。
    """
    # ★ 直接从二进制里找 libjpeg 的 jerror.c 消息表指针
    #   （IDA 的 string_refs 只覆盖 63/2945 个函数，不够用）
    JPEG_STRINGS = (b"Bogus message code",
                    b"Wrong JPEG library version",
                    b"JFIF APP0 marker",
                    b"Adobe APP14 marker")

    found_jpeg = False
    for sec in bm.sections:
        d = sec.data
        if any(s in d for s in JPEG_STRINGS):
            found_jpeg = True
            break
    if not found_jpeg:
        return set()

    # ★ 用 imagebase 判模块（Iks2DGrp = 0x62080000）。
    #   早期用地址区间判，导致 IksApp(0x620E0000) 的 364 个业务函数
    #   被误判成 libjpeg（business 186→145、thunk 159→8）。
    if imagebase != 0x62080000:
        return set()

    # ★ 区间必须覆盖 libjpeg 全家 + 内嵌 zlib（子代理 w5-b 实测纠正）：
    #   · 0x620E7000 起 = jerror/jdmarker/jdinput（365 个，已在用）
    #   · 0x620FCD52 之后还有 jquant1/jquant2 族（26 个）
    #   · 0x620FFE62 onwards 是 zlib 1.1.x 的 inflate（4 条 inflate.c 错误串）
    #     与 SSE 向量数学（__m128 Horner exp/log + Cody-Waite 归约）
    #   早期只写到 0x620FACE0，漏了 0x620FCD52..0x6210A1C6 的 92 个 business。
    lo, hi = 0x620E7000, 0x6210A1C6
    return {f["ea"] for f in funcs if lo <= f["ea"] <= hi}


def detect_3dgrp_scan_libset(bm: BinaryMap, funcs: list[dict],
                             imagebase: int = 0) -> set[int]:
    """用子代理 scan-3d 的逐 proc 普查结果 `_scan3d_libset.json` 剔除库代码。

    ★ 为什么需要这个：Iks3DGrp 的 D3DX/libpng 是**按调用图闭包**得出的，
      地址**不连续**。只按「0x100357B5–0x1003BB00 连续区间」剔，会漏掉
      散落在业务区里的 166 条（子代理 w5-3d 实测：B036 批 40 个里 0 个业务、
      B037 批 40 个里只有 2 个业务）。

    该 JSON 由 scan-3d 生成，含 `lib_ea`（308 条）、`ranges`（连续段）、
    `polluted`（分派器自身的误报）。
    """
    if imagebase != 0x10000000:
        return set()

    import json as _json
    p = ROOT / "docs" / "re_map" / "00-raw_inventory" / "_scan3d_libset.json"
    if not p.exists():
        return set()
    try:
        d = _json.loads(p.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return set()

    eas: set[int] = set()
    for x in (d.get("lib_ea") or []):
        try:
            eas.add(int(str(x), 16))
        except (ValueError, TypeError):
            pass
    # 连续段也收（覆盖中间未被逐个列出的）
    for pair in (d.get("ranges") or []):
        try:
            lo, hi = int(str(pair[0]), 16), int(str(pair[1]), 16)
        except (ValueError, TypeError, IndexError):
            continue
        eas |= {f["ea"] for f in funcs if lo <= f["ea"] <= hi}

    # 去掉 polluted（那是分派器本身，可能确实是业务或需单独处理）
    for item in (d.get("polluted") or []):
        try:
            eas.discard(int(str(item[0]), 16))
        except (ValueError, TypeError, IndexError):
            pass

    return eas


def detect_3dgrp_libjpeg(bm: BinaryMap, funcs: list[dict],
                         imagebase: int = 0) -> set[int]:
    """识别 Iks3DGrp 里静态链接的 IJG libjpeg 6b（子代理 w5-3d 发现）。

    ★ 此前只把 libjpeg 记在 Iks2DGrp，**Iks3DGrp 也有一份**。
      子代理 w5-3d 的批 B 里 38/40 是 libjpeg 尾部，全部被误判为 business。

    机器码级判据（已实测）：
      · 消息表 `0x1006A320`（120 槽），**仅被 `0x1004938C` 引用 1 次**
      · `0x10049358` 是该表的使用者（libjpeg 的 `output_message` 回调）
      · 字符串 `"Bogus message code"` @ `0x1006B680`
      · 字符串 `"Wrong JPEG library version"` @ `0x1006B514`
      · 字符串 `"JFIF APP0 marker"` @ `0x1006AA08`
      · 字符串 `"Adobe APP14 marker"` @ `0x1006AB78`

    区间靠**调用图闭包**确定（closure_3dgrp_libjpeg.py）：
      锚点 0x10049358 / 0x1003C28D / 0x1003C2D0
      → 双向 BFS 12 轮 → 0x1003B7A1..0x1004A0BA，命中 127 个

    ★★★ 闭包**漏得很严重**（子代理 wa4 实测纠正，我复核确认）：
      真实 libjpeg 是**三段不连续的区**，闭包只覆盖了第一段的一部分：

      | 段 | 区间 | proc 数 | 内容 |
      |---|---:|---:|---|
      | 1 | 0x100477EB–0x1004949D | 33 | jdmarker + jerror（已覆盖） |
      | 2 | 0x1005A0B8–0x1005CA71 | 41 | jmemmgr..jdhuff 外壳（**漏**） |
      | 3 | 0x1005ED1D–0x100623F1 | 41 | 熵解码 + IDCT（**漏**） |

      wa4 那批 26 个 libjpeg 函数全在段 3，**离闭包上界还有 1.3 MB**。
      实测段 2/3 当时有 78 个被判成 business。

      **决定性指纹（我复核 4/4 命中）**：`jidctint.c` 的 4 个 FIX 常量
        · 0x1006CB68 = 1.0823922  (FIX_1_082392200)
        · 0x1006CB6C = 2.6131260  (FIX_2_613125930)
        · 0x1006CB70 = 1.8477590  (FIX_1_847759065)
        · 0x1006CB74 = 1.4142135  (FIX_1_414213562)
      `0x10060902`（jpeg_idct_islow）体内引用后两个。
      **引用这几个常量中任意 2 个以上 = 铁定 libjpeg。**
    """
    JPEG_MARKS = (b"Bogus message code", b"Wrong JPEG library version",
                  b"JFIF APP0 marker", b"Adobe APP14 marker")

    found = False
    for sec in bm.sections:
        if any(m in sec.data for m in JPEG_MARKS):
            found = True
            break
    if not found:
        return set()

    if imagebase != 0x10000000:
        return set()

    # ★★★★ 重大修正（子代理 wa4 实测，我复核确认）：**Iks3DGrp 没有成规模的 libjpeg 代码**。
    #
    #  我前两版都错了：
    #    第一版：闭包区间 0x1003B7A1..0x1004A0BA（263 个）
    #    第二版：扩成三段 +0x1005A0B8..0x1005CA71、0x1005ED1D..0x100623F1（345 个）
    #  **两版都错。** wa4 对该区间做了全量审计，结果：
    #    · 段 2（0x1005A0B8..）抽样的函数是 `malloc` 包装器 + `sub_1001EF9C` 调用
    #    · 段 3（0x1005ED1D..）抽样的函数访问 `[edi+1A4h]`，是普通过 C 代码
    #    · 真正的 JPEG 数据引用**只有 2 个 proc**：
    #        0x10049358  → 引用错误消息表 off_1006A320
    #        0x10060902  → 引用 IDCT 的 4 个 FIX 常量 0x1006CB68/6C/70/74
    #
    #  ★ 关键观察：libjpeg 的 120 条错误字符串**全部只在 .rdata 里成表**
    #    （`off_1006A320` 起的 dd offset 序列），**没有任何业务代码引用它们**。
    #    这和 EXE 的情况一模一样：**数据表在，代码被链接器丢掉了**。
    #
    #  → 结论：Iks3DGrp 的 libjpeg 不构成可判定的"代码区间"。
    #    只能用**确定性指纹**判个别函数，不能用区间。
    #
    #  判据（只认指纹，不再用区间）：
    #    a) 引用 `off_1006A320`（jpeg_std_error 错误表）
    #    b) 引用 IDCT 的任一 FIX 常量地址（0x1006CB68/6C/70/74）
    # 只认两个有铁证的函数（见上方说明）。
    # ★ 试过但不可用的判据（记录下来避免重复踩）：
    #   · MMX 常量 0x0080008000800080 —— 全 DLL 只出现 1 次，无法界定范围
    #   · lea reg,[reg+reg*2]（3a 特征）—— 全 DLL 280 处，太常见
    #   · 调用图闭包 —— 从 0x10049358/0x10060902 出发会扩散到 888 个 proc
    #     （覆盖 0x100013F0..0x1006351F 整个 DLL），因为库会回调业务代码
    #   · jpeg 错误字符串 —— **全部只在 .rdata 成表，无任何代码引用**
    #     （off_1006A320 起的 120 条 dd offset 序列，DATA XREF 只有 sub_10049358+31）
    return {0x10049358, 0x10060902}


# ★★★ 规则 -3 用的 C++ 运行库符号表（子代理 wa8 + wa3 独立报告同一问题，我实测 71 个）
#
#   wa3 提供的决定性证据：IDA 的 COLLAPSED FUNCTION 注释里印出的原型参数类型
#   全是 `_s_FuncInfo` / `_s_HandlerType` / `_s_CatchableType` / `_s_ThrowInfo` /
#   `EHRegistrationNode` / `EHExceptionRecord` —— **这些类型只由 MSVC CRT 定义**。
#   且 `off_10073544 dd offset ?terminate@@YAXXZ` 是 CRT 自己的全局表引用。
#   这些符号在 MSVC 6.0 的 `eh.lib` 里全部存在。
#
# ★ 规则必须按「符号名」判，不能按「调用链」判：
#   EH 链天然被业务 try/catch 调用，所以「被业务调用 → 不是 CRT」对它永远失效。
RUNTIME_LIB_RE = re.compile(
    # ---- VC6 C++ 异常处理运行时（eh.lib）----
    r"\?CatchGuardHandler@|\?TranslatorGuardHandler@"
    r"|\?FindHandlerForForeignException@|\?FindHandler@"
    r"|\?TypeMatch@|\?CatchIt@|\?CallCatchBlock@|\?ExFilterRethrow@"
    r"|\?BuildCatchObject@|\?AdjustPointer@|\?AdjustThunk@"
    r"|\?terminate@|\?unexpected@|\?_Throw@|\?__CxxThrowException"
    # ---- std / 全局异常类 ----
    r"|\?\?0exception@|\?\?1exception@|\?\?4exception@|\?what@exception@"
    r"|\?\?_7exception@|\?exception@@"
    r"|\?\?0logic_error@|\?\?0length_error@|\?\?0out_of_range@"
    r"|\?\?0runtime_error@|\?\?0domain_error@|\?\?0invalid_argument@"
    r"|\?\?0overflow_error@|\?\?0underflow_error@|\?\?0range_error@"
    r"|\?\?_Gtype_info@|\?\?0type_info@|\?name@type_info@"
    r"|_CxxThrowException|_CxxFrameHandler|_except_handler"
    # ---- VC6 locale facet ----
    r"|@locale@std@@|_Locinfo|_Lockit@std@"
    # ---- ★ wa6 于 B072 补充（8 个漏判，全部命中这三类）----
    #   1) ?what@runtime_error@@ / ?what@logic_error@@ 等派生类的 what()
    r"|\?what@(runtime_error|logic_error|length_error|out_of_range"
    r"|domain_error|invalid_argument|overflow_error|underflow_error|range_error|bad_)"
    #   2) 标量删除析构器 ??_G / ??_E（(this, a2){ dtor; if(a2&1) free; }）
    r"|\?\?_[GE][A-Za-z_]"
    #   3) RTTI 类型描述符
    r"|_TI\d*_AV|_R0?AV|__CT\?\?_R0"
    # ---- ★ wa3 补充（B29）：MSVC RTTI / 异常类型描述符前缀 ----
    #   实测 0x6209F01C：`push offset __TI2?AVlogic_error@std@@`
    #                   + `call __CxxThrowException@8`
    #   这些前缀**只由 CRT 生成**，业务代码不会手写：
    #     __TI  = Type Information（异常类型描述符）
    #     __CTA = Catch Table（catch 匹配表）
    #     __CT  = Constructor for throw info
    r"|__TI\d*\?A|__CTA|__CT\?\?"
)


def is_printable_cstr(raw: bytes, maxlen: int = 96) -> bool:
    """判断一段字节是否像「可打印的 C 字符串」（含 Shift-JIS 双字节）。

    ★ 用于识别「字符串指针表伪装成虚表」（子代理 wa6 发现，我实测确认）。

    接受范围：
      · ASCII 0x20..0x7E
      · Shift-JIS 双字节：首字节 0x81..0x9F / 0xE0..0xEF，次字节 0x40..0xFC
      · 结尾必须是 \0
      · 长度 >= 2（避免空串/单字符噪声）
      · 非打印字节占比必须为 0（严格，误报率低）
    """
    if not raw:
        return False
    end = raw.find(b"\x00", 1)
    if end < 2:
        return False
    if end > maxlen:
        return False
    s = raw[:end]
    i = 0
    n = len(s)
    while i < n:
        b = s[i]
        if 0x20 <= b <= 0x7E:
            i += 1
            continue
        # Shift-JIS 双字节
        if (0x81 <= b <= 0x9F) or (0xE0 <= b <= 0xEF):
            if i + 1 < n and 0x40 <= s[i + 1] <= 0xFC:
                i += 2
                continue
            return False
        return False
    return True


def looks_like_string_ptr(u32: int, rdata_lo: int, rdata_hi: int,
                          reader) -> bool:
    """判断一个 dword 是不是指向 .rdata 里某个可打印 C 字符串的指针。

    reader(va, n) -> bytes | None  读取虚拟地址内容。
    """
    if not (rdata_lo <= u32 < rdata_hi):
        return False
    raw = reader(u32, 100)
    if raw is None:
        return False
    return is_printable_cstr(raw)


def looks_like_float_const(u32: int) -> bool:
    """判断一个 dword 是不是「合理的 float 常量」。

    ★ 用于修虚表抽取的第三类误判（子代理 wa6 发现）：
      虚表末尾经常紧邻**常量池**，而常量池里的 float 位模式
      （如 `0xBEE4F92E` = -0.44721359f）也可能落在某个函数地址范围内，
      于是被当成「槽里的函数指针」吞进虚表。

      实证：EXE 的 `0x4D5B88` 真实虚表只有 8 槽，
      槽 8/9 实际是 `0x4D5BA8`/`0x4D5BAC` 两个 float 常量
      （`-0.44721359` / `1.78885436`），被 `0x486ED0` 用 fmul 引用。

    判据（保守，只排除「明显是合法 float」的）：
      · 值在 ±1e-6 或 ±1e6 之外（避免把 0/1 这类也当常量）
      · 是有限数（非 NaN/Inf）
      · 绝对值在 1e-4 到 1e7 之间 —— 覆盖游戏用的所有常量
    """
    import math
    import struct as _st
    try:
        f = _st.unpack("<f", _st.pack("<I", u32 & 0xFFFFFFFF))[0]
    except (_st.error, OverflowError):
        return False
    if math.isnan(f) or math.isinf(f):
        return False
    a = abs(f)
    # 太小或太大都不像游戏常量（0.0 和 1.0 太常见，不判）
    if a == 0.0 or a == 1.0:
        return False
    return 1e-4 <= a <= 1e7


def collect_import_names(asm_text: str) -> set[str]:
    """从 asm 的 `extrn __imp_<name>` 行收集外部导入符号。

    ★ 子代理 wa1 发现的漏洞（我实测确认）：
      Iks2DGrp 的 asm 里有 **165 个 `extrn __imp_*`**，
      这些是 IAT 导入桩引用的外部 DLL 符号。
      IksBase.dll 的 asm 里同样有 262 个 6 字节导入跳转桩。

    ★★ 关键陷阱：**导入符号也是 MSVC 装饰名**。
      例如 `?LoadToCMem@@YAKPBDPAVCMem@@@Z` 是 IksBase.dll 的导出，
      Iks2DGrp 只是导入它。如果「装饰名 → 业务」规则先命中，
      就会把**根本没有实现**的导入桩误判成业务函数。

      → 所以导入检查必须**排在装饰名检查之前**。
    """
    import re as _re
    out = set()
    for m in _re.finditer(r"^[\s]*extrn\s+__imp_([^:\s]+)", asm_text, _re.M):
        out.add(m.group(1))
    return out


def collect_collapsed(asm_text: str) -> dict[int, str]:
    """收集 `; [NN BYTES: COLLAPSED FUNCTION <name>]` 形式的未展开函数。

    ★ wa1 发现（我实测 Iks2DGrp 有 **646 处**）：
      IDA 对一部分函数整块未展开，asm 里只有一行 COLLAPSED 注释，
      **没有 `proc near`**。任何依赖 `proc near` 的存在性判据都会误报「函数不存在」。

      这些函数的字节数 `NN` 与 index.json 的 `(end - ea)` 一致，可用于对账。
    """
    import re as _re
    out = {}
    # 形如: ; [0000001F BYTES: COLLAPSED FUNCTION exception::operator=(...)]
    # 前面通常有地址标注，逐个按出现顺序无法直接定位 EA，
    # 所以这里只返回 {名字: 字节数}，由调用方按名字匹配。
    for m in _re.finditer(
            r";\s*\[([0-9A-Fa-f]{8})\s+BYTES:\s+COLLAPSED FUNCTION\s+([^\]]+)\]",
            asm_text):
        out[m.group(2).strip()] = int(m.group(1), 16)
    return out


def detect_import_thunks(bm: BinaryMap, funcs: list[dict],
                         imagebase: int = 0) -> set[int]:
    """识别 IAT 导入桩（本模块没有实现，只是转发到外部 DLL）。

    判据（wa1 提出，我实测三条都成立）：
      1. 函数体极小（6 字节典型：`ff 25 <imm32>` = `jmp ds:__imp_xxx`）
      2. 符号名出现在 asm 的 `extrn __imp_*` 集合里
      3. 或函数体是 `jmp ds:[imm32]` 形态且 imm32 落在 IAT 区

    实测规模：Iks2DGrp 有 165 个 extrn，
    IksBase/Iks2DGrp 里成片出现（`0x6209ECC0–0x6209EEA0` 80 个、
    `0x621057F2–0x621059EA` 84 个）。
    """
    text = None
    for sec in bm.sections:
        if sec.name == ".text":
            text = sec
            break
    if text is None:
        return set()

    d = text.data
    tlo = text.va
    out = set()
    for f in funcs:
        size = f.get("size") or 0
        if size > 8:
            continue
        off = f["ea"] - tlo
        if off < 0 or off + size > len(d):
            continue
        body = d[off:off + size]
        # jmp ds:[imm32]  =  FF 25 <imm32>
        if len(body) >= 6 and body[0] == 0xFF and body[1] == 0x25:
            out.add(f["ea"])
            continue
        # jmp rel32 (E9) 到很小的距离且目标不在 .text（跳到别处）
        if len(body) == 5 and body[0] == 0xE9:
            import struct as _st
            rel = _st.unpack_from("<i", body, 1)[0]
            tgt = f["ea"] + 5 + rel
            if not (tlo <= tgt < tlo + len(d)):
                out.add(f["ea"])
    return out


def detect_pure_ret_stubs(bm: BinaryMap, funcs: list[dict],
                          imagebase: int = 0) -> set[int]:
    """识别纯 `ret N` / `ret` 空桩（往往隔 0x10 对齐、成批出现）。

    ★ 盲区检查（blindspot_check.py）发现：各模块都有一批 1–7 字节的
      「business」函数，实际是**虚表里的空实现桩**，机器码只有：
        c3           ret
        c2 0c 00     ret 0Ch
        c2 08 00     ret 8
        83 c8 ff c3  or eax,-1 ; ret
      后面全是 90(nop) 对齐填充。

      实测：IksApp 37 个、Iks2DGrp 50 个、Iks3DGrp 16 个、EXE 59 个。
      它们无 callers、无 callees、无字符串，1:1 移植时对应 Rust 的
      `unimplemented!()` 或空 impl，**记入 business 会虚增业务量**。

    判据（严格，避免误伤短小的真业务函数）：
      · 函数体 <= 8 字节
      · 机器码（去掉尾部 nop）匹配上述四种形态之一
      · 无 callers 且无 callees

    ★ 补充（子代理 wa8 于 B117 发现）：**纯 jmp rel32(E9) / jmp rel8(EB) 转发壳**
      也算 thunk。实测 0x62046440 / 0x62046450 是 5 字节纯 jmp，
      伪 C 明确标 // attributes: thunk，但 kind 仍是 business。
      条件：size <= 6 且首字节是 E9（后 4 字节为 rel32）或 EB（后 1 字节为 rel8），
            并且目标**不在**本函数体内（否则是循环，不是转发）。

    ★ 第二轮精化（blindspot_check 复跑发现还有 100 多个漏网）：
      实测剩余形态里**必须区分两类**：

      (A) 真空桩 —— 归 thunk：
          c3                ret
          c2 xx xx          ret N
          83 c8 ff c3       or eax,-1 ; ret
          83 c8 ff c2 xx xx or eax,-1 ; ret N
          33 c0 c3          xor eax,eax ; ret
          33 c0 c2 xx xx    xor eax,eax ; ret N
          eb  xx            jmp short（尾调用桩）

      (B) **真业务 getter —— 必须保留 business**：
          b8 xx xx xx xx c3       mov eax, IMM ; ret   ← 返回常量（如 0x10/4/6/2）
          8b 41 xx c3             mov eax,[ecx+off]; ret ← 返回字段
          d9 05 xx.. c3           fld [const]; ret
      这类虽短（5–7 字节），但**有实际返回值语义**，是虚表 getter，
      移植时必须实现。把它们当桩会丢失信息。

      所以判据是「**只有 ret / 返回固定 0 或 -1 / 纯跳转**」才算桩，
      「返回常量或有意义的字段读取」保留 business。
    """
    text = None
    for sec in bm.sections:
        if sec.name == ".text":
            text = sec
            break
    if text is None:
        return set()

    out: set[int] = set()
    d = text.data
    tlo = text.va

    def is_stub(body: bytes) -> bool:
        b = body.rstrip(b"\x90")
        if not b:
            return False
        # 1) 纯 ret
        if b == b"\xc3":
            return True
        # 2) ret N
        if len(b) == 3 and b[0] == 0xC2:
            return True
        # 3) or eax,-1 ; (ret | ret N)
        if b.startswith(b"\x83\xc8\xff"):
            rest = b[3:]
            if rest == b"\xc3":
                return True
            if len(rest) == 3 and rest[0] == 0xC2:
                return True
        # 4) xor eax,eax ; (ret | ret N)
        if b.startswith(b"\x33\xc0"):
            rest = b[2:]
            if rest == b"\xc3":
                return True
            if len(rest) == 3 and rest[0] == 0xC2:
                return True
        # 5) jmp short / jmp rel32（尾调用桩）
        if b[0] == 0xEB and len(b) == 2:
            return True
        if b[0] == 0xE9 and len(b) == 5:
            return True
        return False

    for f in funcs:
        size = f.get("size") or 0
        if size < 1 or size > 8:
            continue
        off = f["ea"] - tlo
        if off < 0 or off + size > len(d):
            continue
        # ★ 不再要求 callers/callees 为空 —— 实测 0x00482460 是 c3 但有 10 个 caller，
        #   仍是空桩。空桩被调用是正常的（虚表槽被反复调用）。
        if is_stub(d[off:off + size]):
            out.add(f["ea"])
    return out


def detect_zlib_ikbase(bm: BinaryMap, funcs: list[dict],
                       imagebase: int = 0) -> set[int]:
    """识别 IksBase 里静态链接的 zlib 1.1.3（子代理 scan-base 发现）。

    铁证（已在 IksBase 汇编核实行号）：
      · 行 48731 `" deflate 1.1.3 Copyright 1995-1998 Jean-loup Gailly"`
      · 行 48769 `" inflate 1.1.3 Copyright 1995-1998 Mark Adler"`

    区间 0x6200E280–0x620156E0，实测 85 个函数 / 28,375 字节。
    出口是 Ikusabu 自己的 wrapper（`?ZCompFn2Fn` / `?ZUncompFn2Fn` /
    `?ZUncompressFn2Mem` / `?ZUncompressMem2CMem`），那 4 个可算业务边界。

    这些函数当前**全部被误判为 business**。
    """
    ZLIB_MARKS = (b"deflate 1.1.3", b"inflate 1.1.3",
                  b"Jean-loup Gailly", b"Mark Adler")

    found = False
    for sec in bm.sections:
        if any(m in sec.data for m in ZLIB_MARKS):
            found = True
            break
    if not found:
        return set()

    # 只对 IksBase 应用（实测 imagebase 0x62000000）
    if imagebase != 0x62000000:
        return set()

    lo, hi = 0x6200E280, 0x620156E0
    return {f["ea"] for f in funcs if lo <= f["ea"] <= hi}


def detect_exe_libs(bm: BinaryMap, funcs: list[dict],
                    imagebase: int = 0) -> set[int]:
    """识别 GA_chs.exe 里的静态库（scan-exe 发现，SKILL §3.0.21）。

    ★ EXE 是**第三个**带 D3DX8 的模块，且还带 libpng/zlib。
      实测 imagebase 0x00400000，.text 0x401000..0x4D3000。

    三处 D3DX8 分派器（全项目实测，结构完全同构）：
      Iks2DGrp sub_620E426A：表 off_6211E9C0 ← off_6211EAA8
      Iks3DGrp sub_1003B9F0：表 off_10075890 ← off_10075978
      GA_chs   sub_4A75DD  ：表 0x004E72E8 ← 0x004E73D0
    共同字节序列：`6a 39 59`(push 39h;pop ecx) + `f3 a5`(rep movsd) + 读注册表

    实测 EXE 的非业务区块（scan-exe 逐段核对 + 我复核字符串）：
      · D3DX8 分派器+包装  ：0x4A282A..0x4A4D9A（64 个）
      · D3DX 数学库        ：0x4AE0C4..0x4B1B4C（约 120 个）
      · D3DX SSE/MMX 内核  ：0x4BB440..0x4CF19C
      · libpng/zlib         ：0x4B513F..0x4CF19C（407 个，含共用图像变换层）
      · 全段 0x4A282A..0x4CF451 共 780 个函数里**只有 4 个调 Win32 API**
        （注册表/CPUID/LoadLibrary）—— 这排除了业务代码的可能

    注意：libjpeg 在 EXE 里**只有数据段没有代码**
      （消息表 0x4D7820 全文件仅 1 处引用，且是 libpng 的 error_ptr 装配）。
    """
    # 只对 EXE（imagebase 0x400000）应用
    if imagebase != 0x400000:
        return set()

    D3DX_MARKS = (b"DisableD3DXPSGP",)
    PNG_MARKS = (b"zlib version error", b"Invalid IHDR chunk",
                 b"incorrect data check")

    has_d3dx = any(m in s.data for s in bm.sections for m in D3DX_MARKS)
    has_png = any(m in s.data for s in bm.sections for m in PNG_MARKS)

    out: set[int] = set()
    if has_d3dx or has_png:
        # ★ 上界必须是 0x4CF98D，不是 0x4CF451（子代理 wa5 实测纠正）。
        #   0x4CF451 只是 `SymGetModuleBase_thunk` 的起点，后面还有一整套
        #   IMAGEHPL 延迟加载 + VC6 CRT 尾部：
        #     0x4CF520 _strrchr      0x4CF548 _longjmp    0x4CF5C4 __setjmp3
        #     0x4CF63F _floor        0x4CF710 __aullshr   0x4CF72F __rt_probe_read4@4
        #     0x4CF794 __delayLoadHelper2 (505 B)
        #   实测 0x4CF451..0x4CF98D 之间有 11 个函数被误判成 business。
        # ★ 下界从 0x4A282A 下调到 0x493C00（wa6 实测）：
        #   0x493CF0–0x4942A0 这 13 个是完整闭环的 STL 模板
        #   （0x494180 生成句柄 → 0x493CF0 解析句柄 → 0x493F30 vector::erase
        #    → 0x494240/0x494220 list 遍历 → 0x4942A0 std::sort 双键比较器），
        #   与主 CRT 段连续，中间没有业务代码插入。
        out |= {f["ea"] for f in funcs if 0x493C00 <= f["ea"] <= 0x4CF98D}
    return out


def detect_libpng_zlib(bm: BinaryMap, funcs: list[dict],
                       imagebase: int = 0) -> set[int]:
    """识别 libpng + zlib 静态库（SKILL §3.0.20）。

    子代理 scan-3d 发现：Iks3DGrp 静态链接了 libpng+zlib，约 228 个函数，
    **比 D3DX 的 172 个还多**。铁证（已在汇编核实行号）：
      · 行 147549 "Invalid IHDR chunk"
      · 行 122892 "Missing PLTE before IDAT"
      · 行 126974 "png_do_dither"
      · 行 122686 "zlib version error"

    区间 0x100494C2–0x10058C9F（实测）。
    imagebase 0x10000000（Iks3DGrp）。
    """
    PNG_ZLIB_MARKS = (b"Invalid IHDR chunk",
                      b"Missing PLTE before IDAT",
                      b"png_do_dither",
                      b"zlib version error")

    found = False
    for sec in bm.sections:
        if any(m in sec.data for m in PNG_ZLIB_MARKS):
            found = True
            break
    if not found:
        return set()

    # 只对 Iks3DGrp（imagebase 0x10000000）应用
    if imagebase != 0x10000000:
        return set()

    lo, hi = 0x100494C2, 0x10058C9F
    return {f["ea"] for f in funcs if lo <= f["ea"] <= hi}


def detect_d3dx_region(funcs: list[dict]) -> set[int]:
    """识别 D3DX8 静态库区（SKILL §3.0.17）。

    判据（来自伪 C/汇编实证，多个子代理独立复核）：
      · 函数体引用 57 槽实现表 `off_XXXX`
      · 或直接调用 D3DX 的 PSGP 分派器

    ★ 分派器与表地址按模块不同（实测）：
      · Iks2DGrp: sub_620E426A，活表 off_6211E9C0 ← 备份 off_6211EAA8
      · Iks3DGrp: sub_1003B9F0，活表 off_10075890 ← 备份 off_10075978
      两者结构完全一致：push 39h(57槽) + rep movsd + "DisableD3DXPSGP" + CPUID 分支。

    实测只有渲染模块有 D3DX；IksBase/IksApp/IksSnd/EXE 均无该字符串。

    ★ 用**分派器自己的 callers 列表**取种子（比扫每个函数的 callees 可靠：
      `funcs` 是原始记录，callees 字段可能为空）。

    返回：属于 D3DX 区的函数 EA 集合。
    """
    DISPATCHERS = {0x620E426A, 0x1003B9F0}
    seeds: set[int] = set()

    for f in funcs:
        ea = f["ea"]
        if ea not in DISPATCHERS:
            continue
        # 分派器的 callers 就是所有 D3DX 包装函数
        # ★ 注意 _ida_facts.json 里 callers 是 **int**（十进制），
        #   而 master.json 里是 "0x..." 字符串。两种都要兼容，
        #   否则 int(str(c), 16) 会把十进制数当十六进制解析 → 全错。
        for c in (f.get("callers") or []):
            try:
                seeds.add(int(c) if isinstance(c, int) else int(str(c), 16))
            except (ValueError, TypeError):
                pass

    if not seeds:
        return set()

    # ★ 用实测的 D3DX 面边界（子代理逐 proc 核对）：
    #   Iks3DGrp: 0x100357B5–0x1003BB00，共 172 个 proc near
    #   Iks2DGrp: D3DX 数学层横跨 0x620AA000–0x620E6FFF
    #             （w3-b004 实证：0x620AEA05..0x620B1A61 也是 D3DX8，
    #              含 D3DVSD 令牌生成器 sub_620AFF88）
    is_2d = min(seeds) > 0x60000000
    if is_2d:
        lo, hi = 0x620AA000, 0x620E6FFF
    else:
        lo, hi = 0x100357B5, 0x1003BB00

    # 只收该模块地址空间内的真实函数（seeds 可能含解析噪声）
    region = {f["ea"] for f in funcs if lo <= f["ea"] <= hi}
    region |= {s for s in seeds if lo <= s <= hi}
    return region


def detect_stl_instances(bm: BinaryMap, funcs: list[dict],
                        imagebase: int = 0) -> set[int]:
    """识别 STL 容器模板实例（B004 发现，SKILL §3.0.18）。

    Hex-Rays 输出恢复后的 C，**不含** `_Tree`/`_Rb_tree` 等模板符号，
    所以文本特征无效（实测 0 命中）。改用**红黑树哨兵全局**：
      · 0x6212319C / 0x62123194 是两棵 _Rb_tree 的头节点（sentinel）
      · 容器方法必然引用它（判断 end() 用 `node == sentinel`）

    实测命中 41 个，其中 39 个当前被误判为 business。

    ★★ 严厉教训（子代理 scan-3d 纠正）：
      Iks3DGrp 的 `0x10071438` 看着像自指结构，实际是 CRT 的
      `_pthreadlocinfo` / `_ptiddata` per-thread 数据（`off_1007143C` 指向自身、
      `dword_10071448 = -1`、`dword_1007345C = 0x1E0`，由 HeapAlloc 初始化），
      **不是红黑树哨兵**。Iks3DGrp 全模块 `_Tree`/`_Rb_tree` 符号 0 命中，
      只静态链了 `std::string` + `std::_Lockit`（7 个，FLIRT 已认）。

      → 所以哨兵必须是**模块实测确认过的具体地址**，不能用「自指结构」这种
        启发式泛化。

    ★ 子代理 w5-b 补充实测：Iks2DGrp 里不止一套 rbtree，实测三套：
      · 0x6212319C / 0x62123194（B004 发现的那套）
      · 0x6208AEA0..0x6208BC80 的 _Tree，节点 20 字节，_Nil = dword_621230F0
      · 0x6208BF30..0x6208C3E0 的一整套 std::string

    ★★ 子代理 w5-a 进一步实测：Iks2DGrp 的 `std::_Tree` 至少有 **5 个 nil 哨兵**：
      0x62123194(19 引用) / 0x6212319C(25) / 0x6212314C(18) /
      0x621231F0(15) / 0x621231F8(15)
      只覆盖前两个会漏 45 个（**漏检率 52%**）。

    ★★★ 子代理 scan-base 纠正：**每个模块的哨兵地址都不同**，且
      「自指结构」启发式会把 CRT 的 `__sbh` 小区块堆当成无 STL 哨兵：
      · IksBase 的 0x6202D678 是 CRT `__sbh` region 链表头（**不是 STL**）
      · IksApp  的 0x620FB790 同样是 `__sbh`（**不是 STL**）
      · IksBase 真正的 STL 哨兵是 **0x62030660**（std::map 的 _Nil，9 个函数）
      · IksApp  真正的是 **0x620FEEB0**（33 个函数）
    """
    # 按模块给哨兵表（实测确认过的具体地址，不用启发式）
    SENTINELS_BY_BASE = {
        # Iks2DGrp：5 个 nil 哨兵（w5-a 实测）
        # ★ wa2 又发现**第三套** STL 全局（由 sub_620843C0 里的 _Lockit 初始化）：
        #   0x621230A0 = _Tree 实例计数
        #   0x621230A4 = _Nil 节点指针（引用 47 次，核心）
        #   0x621230A8 = _Lockit 计数
        #   0x621230AC = _Tree 共享 _Myhead（引用 36 次）
        0x62080000: (0x62123194, 0x6212319C, 0x6212314C,
                     0x621231F0, 0x621231F8, 0x621230F0,
                     0x621230A0, 0x621230A4, 0x621230A8, 0x621230AC),
        # IksBase：std::map 的 _Nil（scan-base 实测）
        # ★ wa7 补充：IksBase 有**六个不同全局哨兵**，不能混：
        #   0x62030660 = STL map 区那批函数用的 _Nil
        #   0x62030668 = CMMTimer 用的自环化 20 字节堆结点
        #   0x62030620 = IPF 全局缓存表的 _Tree 空结点（引用 58 次）
        #   0x62030624 = 上者的引用计数（引用 17 次）
        #   0x62030628 = 全局 CIpfRead* 缓存表（map 壳，元素偏移 +0x10，引用 30 次）
        #   0x6203061C = 第 6 套 _Tree 哨兵（引用 34 次，wa7 于 B108 发现）
        #   0x62030630 = 第 7 套 _Tree 哨兵（引用 36 次，wa7 于 B108 发现）
        #   ★ 0x6203061C 族与 0x62030630 族**功能镜像但不共享哨兵** ——
        #     是两套不同的 std::map/_Tree 实例化，各自生成了完整模板代码。
        #     移植时别以为是重复代码去合并。
        # ★ wa7 于 B110 又发现第 8-11 个（两对，两套不同 std::map 实例化）：
        #   0x620305E0/E4 一对（引用 9/42 次）、0x620305E8/EC 一对（引用 9/44 次）
        #   ★ IksBase 实际有 **6 套独立 STL 容器实例化**，key/value 各不同，移植别合并。
        0x62000000: (0x62030660, 0x62030668,
                     0x62030620, 0x62030624, 0x62030628,
                     0x6203061C, 0x62030630,
                     0x620305E0, 0x620305E4, 0x620305E8, 0x620305EC),
        # IksApp：std::map 的 _Nil（scan-base 实测）
        0x620E0000: (0x620FEEB0,),
        # ★ Iks3DGrp：std::map 的 _Nil（子代理 wa3 实测）
        #   判据：节点固定 0x24 B、颜色 @+0x20、键 @+0x0C，
        #   配合 __strcmpi / ?_Xlen@std / ?_Xran@std 调用
        0x10000000: (0x100791F0,),
        # IksSnd / EXE：实测无大规模 STL 容器
    }
    SENTINELS = SENTINELS_BY_BASE.get(imagebase, ())
    out: set[int] = set()
    if not SENTINELS:
        return out

    text = None
    for sec in bm.sections:
        if sec.name == ".text":
            text = sec
            break
    if text is None:
        return out

    d = text.data
    # 直接在机器码里找 imm32 形式的哨兵地址（mov/cmp/add 等都会带）
    import struct as _s
    for ea in (f["ea"] for f in funcs):
        pass  # 留给下面的按函数区间扫描

    for f in funcs:
        lo = f["ea"] - text.va
        hi = f.get("end", f["ea"] + 8) - text.va
        if lo < 0 or hi > len(d) or hi <= lo:
            continue
        seg = d[lo:hi]
        for sent in SENTINELS:
            pat = _s.pack("<I", sent)
            if pat in seg:
                out.add(f["ea"])
                break
    return out


_STDLIB_NAME = re.compile(
    r"\\?\\?_G|exception|type_info|ios_base|locale|__TI|__CTA"
    r"|basic_streambuf|basic_ios|basic_string|basic_ostream|basic_istream"
    r"|_Locimp|_Locinfo|underflow")


def classify(f: dict, strings_by_ea: dict[int, str], vt_slots: dict[int, list],
             d3dx_region: set[int] | None = None,
             stl_region: set[int] | None = None,
             libjpeg_region: set[int] | None = None,
             png_zlib_region: set[int] | None = None,
             exe_lib_region: set[int] | None = None,
             zlib_base_region: set[int] | None = None,
             scan3d_region: set[int] | None = None,
             jpeg3d_region: set[int] | None = None,
             stub_region: set[int] | None = None,
             import_thunk_region: set[int] | None = None,
             kind_by_ea: dict[int, str] | None = None) -> str:
    """返回 kind: business / library / thunk / unknown-lib

    优先信 IDA 的 FLIRT 标志；但对「引用游戏资源字符串」或「处于虚表槽位」的
    函数强制降级为 business（R001 Q4 安全兜底）。

    ★ D3DX8 静态库区（SKILL §3.0.17）：
      Iks2DGrp 的 0x620CE000–0x620D2FFF 是静态链接的 D3DX8 PSGP 数学/加载库，
      FLIRT 不认识（它是 D3DX 不是 CRT），必须按「引用 off_6211EAxx 实现表
      或调用 sub_620E426A 分派器」判定为 library。
      两个独立子代理（B009/B010）各自用伪 C 独立得出同一结论，已交叉验证。
    """
    ea = f["ea"]
    refs_res = any(RES_RE.search(s) for s in strings_by_ea.get(ea, []))
    in_vt = ea in vt_slots

    # ★★★★ 规则 -3.5：**C++ 标准库（iostream/STL）虚表成员** → library
    #
    #   背景（子代理 wa5 发现，我核实确认）：
    #   **VC6 的 FLIRT 签名库只覆盖 C 运行时，不包含 C++ 标准库模板实例。**
    #   所以 iostream 一族大量漏判。
    #
    #   实测（master.json 的 vtable 字段）：
    #     off_4D387C 有 9 个成员 → 其中 2 个已正确判库
    #       （?underflow@?$basic_streambuf@DU?... / ??_Gfacet@locale@std@@）
    #       其余仍是 business/thunk
    #     off_4D391C 有 16 个成员、off_4D3AF0 有 13 个成员 → 同样混杂
    #
    #   ★ 判据选择（避免 ICF 误伤，见 B28）：
    #     不看「槽 0 是 std 符号」（ICF 会把删除析构器合并到任意类），
    #     而看 **该虚表里出现 >=2 个不同的 C++ 标准库独有符号**。
    #
    #     「独有」= 只可能由 C++ 标准库产生，业务代码不会手写：
    #       ?underflow@?$basic_streambuf     basic_streambuf 纯虚
    #       ??_Gfacet@locale@std@@           locale facet 删除析构
    #       ??_Gios_base@std@@               ios_base 删除析构
    #       basic_string / basic_ostream / basic_istream
    #       @locale@std@@ / _Locimp / _Locinfo
    if f.get("_stdlib_vt"):
        return "library"

    # ★★★★ 规则 -6：**callee 全是库函数** → library（传递闭包）
    #
    #   背景（子代理 wa6 于 B072 实测，我复核补充）：EXE 的 0x49444A–0x495F43
    #   有 8 个无名函数被判成 business，它们其实是 VC6 的：
    #     · 4 个 throw 桩：`call sub_4944CD; push _TI*; call __CxxThrowException@8`
    #       （0x494457 / 0x494567 / 0x49464F / 0x495F43 同族）
    #     · 4 个标量删除析构器：`call sub_494474(析构); if(a2&1) call 0x403300(free)`
    #   它们的共同点：**所有 callee 都是已知库函数**。
    #
    #   ★ 这是「传递闭包」判据：一个函数如果只调用库函数、自己不引用任何
    #     资源串、不在虚表槽位，那它本身也是库代码。
    #     CRT 内部函数普遍如此（throw 桩、删除析构器、转发壳）。
    #
    #   安全条件（宁可漏判）：
    #     · 至少 1 个 callee
    #     · callee 数量 ≤ 3（大函数只调 2-3 个库函数也可能是业务组合逻辑）
    #     · 无资源串、无虚表槽
    #     · 函数体 < 64 字节（只有极小的转发壳/桩才满足）
    _cals = f.get("callees") or []
    if (1 <= len(_cals) <= 3
            and (f.get("size") or 0) < 64
            and not refs_res and not in_vt):
        kinds = [kind_by_ea.get(c) for c in _cals]
        if kinds and all(k == "library" for k in kinds):
            return "library"

    # ★★★★ 规则 -5（最高权威）：IDA FLIRT 已识别为库 → library
    #
    #   背景（子代理 wa4 指出，我实测确认 **31 个**违反）：
    #   SKILL §0 明确规定可信度排序：IDA FLIRT (1 级) > 符号名启发式 (2 级)。
    #   但我新加的「装饰名 → business」等规则会**覆盖 1 级权威源**，产生：
    #     0x1001F233  __purecall              is_lib_ida=True → business ✗
    #     0x62087BF0  __RTC_NumErrors         is_lib_ida=True → business ✗
    #     0x0040C200  ??_Gios_base@std@@...   is_lib_ida=True → business ✗
    #     0x620467C4  （IksSnd，64 B）         is_lib_ida=True → business ✗
    #
    #   ★ 但**不能无条件信任 FLIRT**：R001 Q4 的安全兜底要求
    #     「引用游戏资源字符串 或 处于虚表槽位」的函数必须保留 business，
    #     因为 FLIRT 会误判少量业务函数（实测 L 型 thunk 被认成库）。
    #
    #   → 折中：FLIRT 命中 **且不是资源引用/虚表槽** → library。
    #     这一个条件就能清掉 __purecall / __RTC_NumErrors / ios_base 全族。
    #
    #   ★ 第二层（wa4 补充，我实测确认剩余 20 个）：
    #     有些库函数**同时在虚表里**（`ios_base` 系列 vftable 成员、
    #     `__purecall` 作为纯虚占位、`__RTC_NumErrors` 作为 RTC 空桩槽）。
    #     它们的符号名本身就是**不可辩驳的库证据**，即使占虚表槽也是库。
    #     判据：符号名匹配 CRT/purecall/RTC/iostream 特征 → FLIRT 优先。
    if f.get("is_lib"):
        _lib_nm = f.get("name") or f.get("old_name") or ""
        HARD_LIB_NAME = re.compile(
            r"__purecall|__RTC_|__sbh|__get_imagebase|_ld12to|_atoldbl"
            r"|_fltused|_cfltcvt|_setdefaultprecision|__strgtold12"
            r"|\?\?_Gios_base@|\?\?1ios_base@|\?\?_Gstdiobuf@"
            r"|\?\?_Gstrstreambuf@|\?\?1stdiobuf@|basic_ios|basic_streambuf"
            r"|GetExecutionResourceId|VirtualProcessor"
            r"|_FreeCrtHeap|_HeapInit|_heap_init|_nh_malloc")
        if HARD_LIB_NAME.search(_lib_nm):
            return "library"
    if f.get("is_lib") and not refs_res and not in_vt:
        return "library"

    # ★★★★ 规则 -4：**无装饰名但体内是 CRT EH 骨架** → library
    #
    #   背景（子代理 wa7 实测，我复核）：IksBase 的 0x620163E0–0x62020000
    #   是约 37 KB 连续的 VC6 CRT 主体（EH/RTTI/stdio/SBH 堆/进程启动）。
    #   里面 **262 个已判 library，但还漏了 36 个 business**。
    #
    #   漏掉的原因：这些函数**没有符号名**（IDA 只给了 sub_xxxx），
    #   所以规则 -3 的「按符号名判」抓不到。它们的特征是**函数体骨架**：
    #     · `call __EH_prolog`         —— C++ 异常帧建立
    #     · `push offset __except_handler3` —— SEH 处理器
    #     · `CPPEH_RECORD` / `EHRegistrationNode` 局部变量
    #     · `__unwind {` 注释块
    #
    #   ★ 为什么不能整段按区间剔除：实测该段内 business 与 library **交错分布**
    #     （每 4KB 页都有 business），整段剔除会误伤。
    #     所以必须按**函数体骨架**判，不能按地址。
    if f.get("_eh_skeleton"):
        return "library"

    # ★★★★ 规则 -3：C++ 运行库（EH / 异常类 / type_info）→ library
    #
    #   背景（子代理 wa8 三次独立报告，我实测确认共 **71 个**）：
    #   这些是 VC6 的 C++ 异常运行时和 std 异常类，**每个模块都有一整族**：
    #
    #   IksBase 13 / IksApp 8 / IksSnd 13 / Iks2DGrp 13 / Iks3DGrp 12 / EXE 12
    #
    #   固定出现的名字：
    #     ?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...   (每模块都有)
    #     ?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@
    #     ?FindHandler@@ / ?FindHandlerForForeignException@@
    #     ?CatchIt@@ / ?CallCatchBlock@@ / ?BuildCatchObject@@
    #     ??0exception@@QAE@ABQBD@Z / ??0exception@@QAE@ABV0@@Z
    #     ??4exception@@QAEAAV0@ABV0@@Z / ?what@exception@@UBEPBDXZ
    #     ?_Gtype_info@@UAEPAXI@Z
    #     ??0logic_error@ / ??0length_error@ / ??0out_of_range@ / ??0runtime_error@
    #     ?terminate@@YAXXZ / ?unexpected@@YAXXZ
    #
    #   ★ 为什么之前漏了（wa8 的关键洞察）：
    #     规则 0「有 MSVC 装饰名 → 不判 CRT」**没有区分「业务类的装饰名」
    #     和「C++ 运行库类的装饰名」**。`??4exception@@...` 也是规范装饰名，
    #     于是被规则 0 直接放行。
    #
    #   ★ 为什么这条规则比「EH 调用链分析」好：
    #     EH 链天然「被业务调用」（业务 try/catch → CatchGuardHandler → ...），
    #     所以「被业务调用 → 不是 CRT」的否决条件对它永远失效。
    #     而按**符号名**判定是正交的，一条规则清掉全部 6 个模块的同类。
    _rtnm = f.get("name") or f.get("old_name") or ""
    if _rtnm:
        if RUNTIME_LIB_RE.search(_rtnm):
            return "library"

    # ★★★★ 规则 -2（比装饰名规则还优先）：IAT 导入桩 → thunk
    #
    #   背景（子代理 wa1 发现，我实测确认）：
    #   **导入符号也是 MSVC 装饰名**。例如 `?LoadToCMem@@YAKPBDPAVCMem@@@Z`
    #   是 IksBase.dll 的导出，Iks2DGrp 只导入它，**本模块根本没有实现**。
    #
    #   如果「装饰名 → 业务」先命中，就会把导入桩误判成业务函数。
    #   实测 Iks2DGrp 有 165 个 `extrn __imp_*`，
    #   成片分布：0x6209ECC0–0x6209EEA0（80 个）、0x621057F2–0x621059EA（84 个）。
    #
    #   → 所以导入检查必须排在装饰名检查**之前**。
    if import_thunk_region and ea in import_thunk_region:
        return "thunk"

    # ★★★ 规则 -1（比一切库规则都优先）：MSVC 装饰名 → 业务类方法
    #
    #   背景（audit_library_false_positives.py 发现，结论 B12 的延伸）：
    #   「装饰名即业务」这条规则**原本只在 _crt_second_pass 里**，
    #   但 library 判定还发生在 D3DX 区间 / STL 哨兵 / 库区间等分支，
    #   那些分支完全不看名字。结果这些**显然是 CGMan 类方法**的
    #   函数被判成了 library，从队列里消失：
    #     ?EnumGObj@CGMan@@QAEPAXXZ                          278 B 0x62088380
    #     ??0CGMan@@QAE@XZ                                   453 B 0x62087F30
    #     ?InvalidateDevice@CGMan@@QAEJXZ                    227 B 0x62088820
    #     ?ValidateDevice@CGMan@@QAEJPAUIDirect3DDevice8@@@Z 236 B 0x62088910
    #
    #   必须排除 STL/CRT 模板（`?$basic_string@`、`_Lockit` 等）。
    _nm = f.get("name") or f.get("old_name") or ""
    if _nm.startswith("?"):
        _stl_crt = re.search(
            r"\?\$(basic_string|allocator|vector|list|map|set|deque"
            r"|char_traits|pair|iterator)"
            r"|_Lockit|_Xlen|_Xran|_Eos\b|_Tidy|_Split|_CxxThrowException"
            r"|type_info|\?exception@|_Locinfo|_Tree|_Rb_tree", _nm)
        if not _stl_crt:
            # (a) 类方法：?Method@Class@@  /  ??0Class@@ / ??1Class@@
            if (re.match(r"^\?(?!\?\?|_|_imp_)([A-Za-z_]\w*)@([A-Za-z_]\w*)@", _nm)
                    or re.match(r"^\?\?[0-9]([A-Za-z_]\w*)@", _nm)):
                return "business"
            # (b) ★ 全局函数：?Func@@YA...（YA = 全局 C++ 函数调用约定）
            #   实测泄漏：?UnInstallIPFProc@@YAXXZ  (IksBase)
            #             ?ZCompFn2Fn@@YAHPBD0H@Z (IksBase)
            #             ?ZUncompFn2Fn / ?ZUncompressFn2Mem / ?ZUncompressMem2CMem
            #   这些是 Ikusabu 自己的导出 API，不是库函数。
            if re.match(r"^\?(?!\?|_)[A-Za-z_]\w*@@YA", _nm):
                return "business"

    # ★★ 纯 ret 空桩必须在安全兜底**之前**判定。
    #   原因：这些桩全都**在虚表里**（它们是虚表的空实现），
    #   如果放到兜底后面，`in_vt` 会先把它们强制归 business，
    #   规则等于失效。实测就是这个顺序问题导致第一版规则没生效。
    if stub_region and ea in stub_region:
        return "thunk"

    if refs_res or in_vt:
        # 兜底：即使 IDA 认为是库函数，只要引用游戏资源或在虚表里，就当业务函数
        return "business"

    # D3DX 区优先于 FLIRT（FLIRT 对 D3DX 无效）
    if d3dx_region and ea in d3dx_region:
        return "library"

    # STL 容器模板实例（编译器产物，1:1 移植无价值）
    if stl_region and ea in stl_region:
        return "library"

    # IJG libjpeg 6b 静态库（SKILL §3.0.19）
    if libjpeg_region and ea in libjpeg_region:
        return "library"

    # libpng + zlib 静态库（SKILL §3.0.20）
    if png_zlib_region and ea in png_zlib_region:
        return "library"

    # EXE 的 D3DX8 + libpng/zlib 整段（SKILL §3.0.21）
    if exe_lib_region and ea in exe_lib_region:
        return "library"

    # IksBase 的 zlib 1.1.3（scan-base 发现）
    if zlib_base_region and ea in zlib_base_region:
        return "library"

    # Iks3DGrp 普查集合（scan-3d 的 308 条 lib_ea，地址不连续）
    if scan3d_region and ea in scan3d_region:
        return "library"

    # Iks3DGrp 的 libjpeg 6b（w5-3d 发现）
    if jpeg3d_region and ea in jpeg3d_region:
        return "library"


    if f["is_lib"]:
        return "library"
    if f["is_thunk"] or f["size"] <= 8:
        return "thunk"
    return "business"


def subsystem_of(f: dict, vt_slots: dict[int, list]) -> str:
    """类名 / 虚表归属。"""
    name = f.get("export") or f["name"]
    m = MSVC_CLASS.match(name)
    if m:
        cls = next(g for g in m.groups() if g)
        if cls not in ("std", "type_info", "exception", "_Lockit", "_Locimp",
                       "basic_string", "locale", "facet", "ios_base",
                       "basic_streambuf", "_Facet", "_Ptr"):
            return cls
    slots = vt_slots.get(f["ea"])
    if slots:
        return f"vt_{slots[0][0]:08X}"
    return ""


def installed_vptrs(bm: BinaryMap, starts: set[int]) -> set[int]:
    """扫 .text 找 `mov dword ptr [reg(±disp)], imm32` 且 imm 落在 .rdata 的地址。

    这些 imm 是构造函数里安装的 vptr —— 它们是**确定的虚表起点**。
    用于切分「一大块连续函数指针里藏了多个类虚表」的情况（SKILL §3.0.16）。

    编码（objdump 级）：
      C7 04 xx <disp32>        mov dword [reg+disp], imm32   → imm 在 +4
      C7 44 24 xx <disp32>     mov dword [esp+disp], imm32
      C7 40 xx <disp32>        mov dword [reg+disp], imm32
      C7 00/01/02/03/06/07 <disp32>  mov dword [reg], imm32 → imm 在 +2
    """
    out: set[int] = set()
    text = None
    for sec in bm.sections:
        if sec.name == ".text":
            text = sec
            break
    if text is None:
        return out

    d = text.data
    rdata_lo, rdata_hi = 0, 0
    for sec in bm.sections:
        if sec.name.startswith(".rdata"):
            rdata_lo = sec.va
            rdata_hi = sec.va + len(sec.data)
            break
    if not rdata_lo:
        return out

    n = len(d)
    for i in range(n - 10):
        if d[i] != 0xC7:
            continue
        modrm = d[i + 1]
        # 只关心「写入 [reg] / [reg+disp8] / [reg+disp32]」这几种
        if (modrm & 0xC0) == 0xC0:
            continue                      # 写寄存器，不是内存
        rm = modrm & 0x07
        if rm == 4:
            continue                      # SIB，跳过（罕见且易误判）
        mod = (modrm >> 6) & 0x03
        if mod == 0:
            imm_off = i + 2
        elif mod == 1:
            imm_off = i + 3
        else:
            imm_off = i + 6
        if imm_off + 4 > n:
            continue
        imm = struct.unpack_from("<I", d, imm_off)[0]
        # 注意：imm 是 .rdata 里的**虚表地址**，不是函数起点。
        # 早期版本误加了 `and imm in starts`（starts 是 .text 函数起点集），
        # 导致恒为假、一个安装点都抓不到。见 SKILL §3.0.16 的踩坑记录。
        if rdata_lo <= imm < rdata_hi:
            out.add(imm)
    return out


def build_vtables(bm: BinaryMap, funcs_by_ea: dict) -> list[dict]:
    """抽虚表：连续槽都指向函数起点。

    两种槽编码都支持（实测并存）：
      abs — 槽值即 VA（Iks2DGrp / GA_chs_window / IksApp 多数）
      rva — 槽值是 RVA，需 +image_base（IksSnd / IksBase 的 CDS/CMem 表）

    伪虚表剔除：
      · .data 段（CRT 初始化指针表，如 off_004E1004）
      · 槽按函数名字母序排列（MSVC 导出名表，如 IksSnd off_620577D8）

    ★ 边界切分（SKILL §3.0.16）：
      `.rdata` 里常有一大块连续函数指针，实际由**多个相邻类的虚表**拼成。
      整体当成一个表会把后续类的 vptr 吞掉（实测 0x62110ED0 起 57 槽里
      藏了 0x62110F68 这个真起点）。
      用**构造函数安装点**（`mov [reg], imm` 且 imm 落在该块内）切分边界。
    """
    starts = set(funcs_by_ea)
    base = bm.image_base
    by_ea_name = {ea: (f.get("export") or f["name"]) for ea, f in funcs_by_ea.items()}

    # 收集「被当作 vptr 安装过」的地址 —— 这些是确定的虚表起点
    installed = installed_vptrs(bm, starts)

    out = []
    for sec in bm.sections:
        if not sec.name.startswith(".rdata"):
            continue
        n = len(sec.data) // 4
        if n == 0:
            continue
        vals = struct.unpack_from("<%dI" % n, sec.data, 0)

        def is_abs(v):
            return v in starts

        def is_rva(v):
            return v < 0x01000000 and (v + base) in starts

        # ★★ 关键修正（子代理 w5-exe 发现，我复核确认）：
        #   `starts` 是 IDA 认的函数起点集，但虚表的第 0 槽**不一定**是
        #   一个被 IDA 认作 proc 起点的地址（可能是 thunk 中部、或 IDA 未建函数的
        #   裸代码）。这样整块起点会后移 4 字节，**所有槽号整体错 1 格**。
        #
        #   实测（EXE，verify_vtable_base.py + diag_vtable_offset.py 双重证据）：
        #     · 构造函数 0x413524 写入的 imm32 = 0x4D3FD8
        #     · 但记录基址是 0x4D3FDC（= +4）
        #     · 0x4D3FD8 起连续 27 个函数指针，0x4D3FDC 起只有 26 个
        #     · 7 个安装点**全部**如此
        #
        #   修法：把安装点当作权威起点。先找所有安装点位置，再以它们为界切块。
        installed_idx = {}          # 槽索引 -> True
        for k in range(n):
            if (sec.va + k * 4) in installed:
                installed_idx[k] = True

        def pred_abs(v):
            """abs 编码：函数指针 OR 是已安装的虚表起点。"""
            return v in starts

        def pred_rva(v):
            return v < 0x01000000 and (v + base) in starts

        for pred, enc in ((pred_abs, "abs"), (pred_rva, "rva")):
            i = 0
            while i < n:
                # ★ 从安装点开始（它一定是一张表的起点），否则按普通谓词
                at_install = (sec.va + i * 4) in installed
                if pred(vals[i]) or at_install:
                    j = i
                    while j < n:
                        nxt_is_install = (sec.va + j * 4) in installed
                        if j > i and nxt_is_install:
                            break            # 遇到下一个安装点就断开
                        if j > i and not pred(vals[j]):
                            break
                        j += 1
                    # 单槽虚表也是真虚表（纯虚接口/单方法类）。
                    # 早期用 >=2 会漏掉 off_62110F68 这类 —— 见 SKILL §3.0.16。
                    if j - i >= 1:
                        raw = list(vals[i:j])
                        slots = raw if enc == "abs" else [v + base for v in raw]
                        names = [by_ea_name.get(t, "") for t in slots]

                        blk_va = sec.va + i * 4
                        cuts = sorted(k for k in range(len(slots))
                                      if (blk_va + k * 4) in installed and k > 0)
                        bounds = [0] + cuts + [len(slots)]
                        for a, b in zip(bounds, bounds[1:]):
                            if b <= a:
                                continue
                            sub_slots = slots[a:b]
                            sub_names = names[a:b]
                            # 伪虚表：按名字字母序排列 = MSVC 导出名表
                            # ★ 必须按**切分后的子块**判定，不能用整块的判断，
                            #   否则切出来的每个小块都会继承整块的 alpha=True。
                            sub_alpha = (len(sub_names) > 4
                                         and sub_names == sorted(sub_names)
                                         and all(sub_names))
                            # ★★ 补充判据（wa3 发现）：**导出地址表**
                            #   Iks3DGrp 的 off_1006EDB8 被当成虚表，实际是
                            #   PE 的 AddressOfFunctions（NumberOfFunctions=0x8A=138，
                            #   因 IDA 只导出 77 个具名槽而截短）。
                            #   特征：**整块都是 rva 编码** + 名字全是 `?装饰名@@`。
                            #   ★ 注意：enc=="rva" 时 slots 已加过 base，所以
                            #     不能再拿值去比 tlo，必须用 enc 标记本身。
                            if not sub_alpha and sub_slots:
                                n_deco = sum(1 for nm in sub_names
                                             if nm.startswith("?") and "@@" in nm)
                                if enc == "rva" and n_deco >= max(4, len(sub_slots) * 9 // 10):
                                    sub_alpha = True   # 导出地址表，不是虚表
                            out.append({
                                "va": blk_va + a * 4,
                                "section": sec.name,
                                "encoding": enc,
                                "slots": sub_slots,
                                "alpha_sorted": sub_alpha,
                                "single_slot": len(sub_slots) == 1,
                                "split_from": blk_va if a > 0 else None,
                                "installed": (blk_va + a * 4) in installed,
                            })
                    i = j
                else:
                    i += 1

    # 同地址保留槽数多的
    best = {}
    for v in out:
        cur = best.get(v["va"])
        if cur is None or len(v["slots"]) > len(cur["slots"]):
            best[v["va"]] = v

    # ★ 单槽表可信度门槛（SKILL §3.0.16 补充）：
    #   `.rdata` 里指向函数指针的孤立 dword 极多（各种跳表、回调数组），
    #   单槽「虚表」如果没有被构造函数安装过，八成是误判。
    #   只保留「单槽 且 是安装点」的；多槽表不受此限。
    kept = []
    dropped_single = 0
    for v in best.values():
        if len(v["slots"]) == 1 and v["va"] not in installed:
            dropped_single += 1
            continue
        kept.append(v)
    if dropped_single:
        print(f"  [虚表] 丢弃 {dropped_single} 个未安装的单槽伪虚表")
    return sorted(kept, key=lambda v: v["va"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--module", help="只处理一个模块")
    ap.add_argument("--no-write", action="store_true")
    ap.add_argument("--print", type=int, metavar="N", dest="nprint")
    args = ap.parse_args()

    facts = load_facts()
    mods = [args.module] if args.module else [m for m in ORDER if m in facts]

    master = {
        "schema": 1,
        "generated_by": "tools/remap/build.py",
        "authority": "IDA 9.1 idalib (FLIRT library detection) + capstone cross-check",
        "note": (
            "kind: business=待 Stage1 命名; library=FLIRT 识别的库/CRT 代码(跳过); "
            "thunk=纯跳板。Q4 兜底：引用资源字符串或在虚表中的函数强制归 business。"
        ),
        "modules": {},
    }
    vt_all = {}

    eh_marks = {}
    if EH_SKEL.exists():
        eh_marks = json.loads(EH_SKEL.read_text(encoding="utf-8"))

    for mod in mods:
        print(f"[{mod}]")
        d = facts[mod]
        _eh_set = set((eh_marks.get(mod) or []))
        # 直接注入函数字典，classify() 的 f.get("_eh_skeleton") 才读得到
        for _f in d["funcs"]:
            if _f["ea"] in _eh_set:
                _f["_eh_skeleton"] = True
        # 建全局函数索引（供 biz_caller_hits 用）
        _FUNC_INDEX.clear()
        for _f in d["funcs"]:
            _FUNC_INDEX[_f["ea"]] = _f
        kind_by_ea: dict[int, str] = {}
        meta = d["meta"]
        funcs = d["funcs"]

        # 字符串 -> 函数归属（用 IDA 的 xref 无法直接拿，简化：按函数地址范围匹配）
        # IDA facts 里没存每个函数的字符串引用，这里用 capstone 补
        bm = BinaryMap(mod)
        funcs_by_ea = {f["ea"]: f for f in funcs}

        vts = build_vtables(bm, funcs_by_ea)
        # 伪虚表（MSVC 导出名表）不参与槽位归属，否则会把整个导出名表当成类
        vt_slots = defaultdict(list)
        for v in vts:
            if v["alpha_sorted"]:
                continue
            for k, t in enumerate(v["slots"]):
                if t in funcs_by_ea:
                    vt_slots[t].append((v["va"], k * 4))

        # ★★★★ 规则 -3.5 配套：标记「C++ 标准库虚表」的成员
        #
        #   VC6 的 FLIRT 只覆盖 C 运行时，**不包含 C++ 标准库模板实例**，
        #   所以 iostream / STL 一族大量漏判（子代理 wa5 发现，我复核确认）。
        #
        #   ★ 判据不用「槽 0 是 std 符号」—— ICF 会把删除析构器合并到
        #     任意类（包括业务类），只看槽 0 会误伤（见台账 B28/B41）。
        #     改用「该虚表含 >=2 个不同的 C++ 标准库独有符号」。
        _STDLIB_MARK = re.compile(
            r"\?underflow@\?\$basic_streambuf"
            r"|\?uflow@\?\$basic_streambuf"
            r"|\?overflow@\?\$basic_streambuf"
            r"|\?pbackfail@\?\$basic_streambuf"
            r"|\?\?_Gfacet@locale@std@@"
            r"|\?\?_Gios_base@std@@"
            r"|\?\?_Gstdiobuf@"
            r"|\?\?_Gstrstreambuf@"
            r"|basic_string@|basic_ostream@|basic_istream@"
            r"|@locale@std@@|_Locimp|_Locinfo")
        _vt_std_marks = {}
        for _vt in vts:
            if _vt["alpha_sorted"]:
                continue
            _names = []
            for _t in _vt["slots"]:
                _fn = funcs_by_ea.get(_t)
                if not _fn:
                    continue
                _nm = _fn.get("name") or _fn.get("old_name") or ""
                if _nm and _STDLIB_MARK.search(_nm):
                    _names.append(_nm)
            if len(set(_names)) >= 2:
                _vt_std_marks[_vt["va"]] = True
        _stdlib_members = set()
        for _t, _lst in vt_slots.items():
            for _vva, _off in _lst:
                if _vva in _vt_std_marks:
                    _stdlib_members.add(_t)
                    break
        for _ea in _stdlib_members:
            if _ea in funcs_by_ea:
                funcs_by_ea[_ea]["_stdlib_vt"] = True

        plines = load_pseudo_lines(mod)

        # 用 capstone 抽每个函数的字符串引用（解码查 IDA 权威串表）
        str_refs = capstone_string_refs(bm, funcs_by_ea, d.get("strings", []))

        # ★ D3DX8 静态库区检测（SKILL §3.0.17）
        imgbase = int(str(d.get("meta", {}).get("imagebase", "0")), 16)
        d3dx_region = detect_d3dx_region(funcs)
        if d3dx_region:
            print(f"  D3DX8 静态库区: {len(d3dx_region)} 个函数 "
                  f"(0x{min(d3dx_region):08X}..0x{max(d3dx_region):08X})")

        # ★ STL 容器模板实例检测（SKILL §3.0.18）
        libjpeg_region = detect_libjpeg(bm, funcs, imgbase)
        if libjpeg_region:
            print(f"  IJG libjpeg: {len(libjpeg_region)} 个函数 "
                  f"(0x{min(libjpeg_region):08X}..0x{max(libjpeg_region):08X})")

        exe_lib_region = detect_exe_libs(bm, funcs, imgbase)
        if exe_lib_region:
            print(f"  EXE 静态库段: {len(exe_lib_region)} 个函数 "
                  f"(0x{min(exe_lib_region):08X}..0x{max(exe_lib_region):08X})")

        png_zlib_region = detect_libpng_zlib(bm, funcs, imgbase)
        if png_zlib_region:
            print(f"  libpng+zlib: {len(png_zlib_region)} 个函数 "
                  f"(0x{min(png_zlib_region):08X}..0x{max(png_zlib_region):08X})")

        # ★ IAT 导入桩（wa1 发现，6 字节 jmp ds:[imm32]）
        import_thunk_region = detect_import_thunks(bm, funcs, imgbase)
        if import_thunk_region:
            print(f"  IAT 导入桩: {len(import_thunk_region)} 个函数")

        # ★ 纯 ret 空桩（盲区检查发现，各模块 16~59 个）
        stub_region = detect_pure_ret_stubs(bm, funcs, imgbase)
        if stub_region:
            print(f"  纯 ret 空桩: {len(stub_region)} 个函数")

        # ★ Iks3DGrp 的 libjpeg 6b（w5-3d 发现，闭包定界）
        jpeg3d_region = detect_3dgrp_libjpeg(bm, funcs, imgbase)
        if jpeg3d_region:
            print(f"  libjpeg 6b (Iks3DGrp): {len(jpeg3d_region)} 个函数 "
                  f"(0x{min(jpeg3d_region):08X}..0x{max(jpeg3d_region):08X})")

        # ★ Iks3DGrp 的逐 proc 普查结果（scan-3d 的 308 条 lib_ea）
        scan3d_region = detect_3dgrp_scan_libset(bm, funcs, imgbase)
        if scan3d_region:
            print(f"  Iks3DGrp 普查库集合: {len(scan3d_region)} 个函数")

        # ★ IksBase 里的 zlib 1.1.3（scan-base 发现，85 个函数）
        zlib_base_region = detect_zlib_ikbase(bm, funcs, imgbase)
        if zlib_base_region:
            print(f"  zlib 1.1.3 (IksBase): {len(zlib_base_region)} 个函数 "
                  f"(0x{min(zlib_base_region):08X}..0x{max(zlib_base_region):08X})")

        stl_region = detect_stl_instances(bm, funcs, imgbase)
        if stl_region:
            print(f"  STL 模板实例: {len(stl_region)} 个函数 "
                  f"(0x{min(stl_region):08X}..0x{max(stl_region):08X})")

        recs = []
        crt2 = 0
        seen_ea = set()
        for f in sorted(funcs, key=lambda x: x["ea"]):
            # IDA 导出的函数列表可能有重复项（实测 IksApp 有 2 个 EA 各出现 2 次）
            if f["ea"] in seen_ea:
                continue
            seen_ea.add(f["ea"])
            kind = classify(f, str_refs, vt_slots, d3dx_region, stl_region,
                            libjpeg_region, png_zlib_region, exe_lib_region,
                            zlib_base_region, scan3d_region, jpeg3d_region,
                            stub_region, import_thunk_region, kind_by_ea)
            kind_by_ea[f["ea"]] = kind
            # FLIRT 二次判定：补回 VC6 静态 CRT（见 worker-b011 实测教训）
            if kind == "business":
                probe = {"kind": kind, "vtable": vt_slots.get(f["ea"]),
                         "_eh_skeleton": (f["ea"] in _eh_set),
                         "string_refs": str_refs.get(f["ea"]),
                         "apis": f.get("apis", []),
                         "name": f.get("name", ""),
                         "old_name": f.get("name", "")}
                # ★ 注入「调用者里有多少非 CRT 业务函数」——
                #   用于修规则 A 的误伤（wa8 发现 CDS_SetVolumeByMode 被误判）。
                #   注意：此时 recs 还没建完，所以用「已知非 library 的 callers」近似：
                #   凡是 callee 集合里的 callers 已经判成 business 的，就算业务调用者。
                probe["_caller_business"] = len(biz_caller_hits(f, kind_by_ea))
                if _crt_second_pass(probe, mod):
                    kind = "library"
                    crt2 += 1
            rec = {
                "ea": f"0x{f['ea']:08X}",
                "ea_int": f["ea"],
                "end": f"0x{f['end']:08X}",
                "size": f["size"],
                "old_name": f["name"],
                "new_name": None,
                "kind": kind,
                "is_lib_ida": f["is_lib"],
                "subsystem": subsystem_of(f, vt_slots),
                "pseudo_line": plines.get(f["ea"]),
                "vtable": [f"off_{v:08X}[{o:#04x}]" for v, o in vt_slots.get(f["ea"], [])],
                "asm_verified": False,
                "callers": [f"0x{c:08X}" for c in f["callers"]],
                "callees": [f"0x{c:08X}" for c in f["callees"]],
                "string_refs": str_refs.get(f["ea"], []),
                "apis": f.get("apis", []),
                "rust_status": None,
                "summary": "",
            }
            if f.get("export") and f["export"] != f["name"]:
                rec["export_name"] = f["export"]
            recs.append(rec)

        # ★ EA → 旧符号名映射（供闭包规则判断是否具名业务函数）
        _name_by_ea = {}
        for _f in funcs:
            _nm = _f.get("name") or _f.get("old_name") or ""
            if _nm:
                _name_by_ea[_f["ea"]] = _nm

        # ★★★ 第二遍：传递闭包「callee 全是库 → 自身是库」
        #
        #  为什么需要第二遍：流式分类时，callee 可能还没被遍历到，
        #  kind_by_ea 里没有它的记录。实测第一遍 8 个 CRT 函数一个都没清掉。
        #
        #  迭代到不动点（最多 5 轮，防止病态循环）：
        #    若某函数 business、无资源串、不在虚表、体 < 64 B、
        #      且 callee 数量 1–3 且**全部**已判 library → 改为 library
        for _round in range(5):
            changed = 0
            known = {}
            for r in recs:
                known[int(str(r["ea"]), 16)] = r["kind"]
            # ★ 库类的虚表集合：若某虚表的所有**能判定的**成员都已是 library，
            #   则该虚表属于库类。
            #
            #   ★ 为什么需要这个：Q4 兜底「在虚表里 → 必是 business」会让
            #     CRT 异常类的成员集体逃逸。
            #     实测 off_004D6104 只有 3 个成员（0x49444A/0x494457/0x4944B1），
            #     全是 business → 虚表无法自证是库类（鸡生蛋问题）。
            #
            #   → 补充判据：**虚表的所有成员若都满足「短小 + 无资源串」，
            #     且至少一个成员已判 library**，则整张表按库类处理。
            vt_all_lib = {}
            vt_stats = {}
            for r in recs:
                for vs in (r["vtable"] or []):
                    vname = vs.split("[")[0]
                    vt_all_lib.setdefault(vname, []).append(r["kind"])
                    st = vt_stats.setdefault(vname, {"short": 0, "total": 0,
                                                     "res": 0, "lib": 0})
                    st["total"] += 1
                    if (r["size"] or 0) < 64:
                        st["short"] += 1
                    if r["string_refs"]:
                        st["res"] += 1
                    if r["kind"] == "library":
                        st["lib"] += 1
            vt_is_lib = set()
            for v, ks in vt_all_lib.items():
                if ks and all(k == "library" for k in ks):
                    vt_is_lib.add(v)
                    continue
                st = vt_stats[v]
                # 特征：全部短小、无资源串、且已有 library 成员
                if (st["total"] >= 2 and st["short"] == st["total"]
                        and st["res"] == 0 and st["lib"] >= 1):
                    vt_is_lib.add(v)

            # ★★★ 打破鸡生蛋：如果某虚表的**全部成员**都满足
            #   「短小(<64B) + 无资源串 + callee 全是 library」，
            #   那这张表本身就是库类的 vftable（CRT 异常类的典型形态：
            #   off_004D6104 只有 3 个成员，全是 throw 桩和删除析构器）。
            #
            #   实测卡点正是这里：3 个成员互相依赖，谁都不能先证明自己是库。
            vt_members = {}
            for r in recs:
                for vs in (r["vtable"] or []):
                    vname = vs.split("[")[0]
                    vt_members.setdefault(vname, []).append(r)
            for v, rs in vt_members.items():
                if v in vt_is_lib:
                    continue
                if len(rs) < 2:
                    continue
                ok = True
                for r in rs:
                    if r["string_refs"] or (r["size"] or 0) >= 64:
                        ok = False
                        break
                    cs = [int(str(c), 16) for c in (r["callees"] or [])]
                    # ★ 允许 0 个 callee 的叶子函数：
                    #   实测 0x49444A 是 13 B 的 getter
                    #   （`mov eax,[ecx+0x10]; test eax,eax; jne;
                    #     mov eax,0x4D36BC; ret` —— 返回错误串指针）
                    #   它没有任何 callee，但显然是 CRT 异常类的 what()。
                    if len(cs) > 3:
                        ok = False
                        break
                    if cs:
                        ck = [known.get(c) for c in cs]
                        if not (ck and all(k == "library" for k in ck)):
                            ok = False
                            break
                if ok:
                    vt_is_lib.add(v)
                    # 直接把这些成员判为 library（它们已在循环内被检查过）
                    for r in rs:
                        if r["kind"] == "business":
                            r["kind"] = "library"
                            changed += 1
            for r in recs:
                if r["kind"] != "business":
                    continue
                if r["string_refs"]:
                    continue
                # ★ 具名业务函数保护（CMMTimer 6 个方法被误伤过）：
                #   有 MSVC 业务类装饰名（?Method@Class@@）→ 不是库，
                #   即使 callee 全是库（转发壳）也不能连带判库。
                _nm = _name_by_ea.get(int(str(r["ea"]), 16), "")
                if _nm.startswith("?") and not _STDLIB_NAME.search(_nm):
                    continue
                if (r["size"] or 0) >= 64:
                    continue
                # 虚表槽位：只有当虚表本身是库类的才放行
                if r["vtable"]:
                    vs = [x.split("[")[0] for x in r["vtable"]]
                    if not all(v in vt_is_lib for v in vs):
                        continue
                cs = [int(str(c), 16) for c in (r["callees"] or [])]
                if not (1 <= len(cs) <= 3):
                    continue
                ks = [known.get(c) for c in cs]
                if ks and all(k == "library" for k in ks):
                    r["kind"] = "library"
                    changed += 1
            if not changed:
                break


        kc = Counter(r["kind"] for r in recs)
        biz = [r for r in recs if r["kind"] == "business"]
        s = {
            "module": mod,
            "path": meta["path"],
            "imagebase": meta["imagebase"],
            "md5": meta["md5"],
            "total": len(recs),
            "kind_counts": dict(kc),
            "business_total": len(biz),
            "business_unnamed": sum(1 for r in biz if r["old_name"].startswith("sub_")),
            "business_ge24": sum(1 for r in biz
                                 if r["size"] >= 24 and r["old_name"].startswith("sub_")),
            "vtable_count": len([v for v in vts if not v["alpha_sorted"]]),
            "vtable_slots": sum(len(v["slots"]) for v in vts if not v["alpha_sorted"]),
            "pseudo_alpha_tables": len([v for v in vts if v["alpha_sorted"]]),
            "call_edges": sum(len(r["callees"]) for r in recs),
            "roots_no_caller": sum(1 for r in recs if not r["callers"]),
        }
        master["modules"][mod] = {**s, "functions": recs}
        vt_all[mod] = vts

        print(f"  total={s['total']} business={s['business_total']} "
              f"(unnamed {s['business_unnamed']}, ≥24B {s['business_ge24']}) "
              f"library={kc.get('library',0)} thunk={kc.get('thunk',0)}")
        print(f"  vtables={s['vtable_count']} ({s['vtable_slots']} slots), "
              f"伪虚表(字母序名表)={s['pseudo_alpha_tables']}")

        if args.nprint:
            print(f"  --- 前 {args.nprint} 条 business ---")
            for r in biz[:args.nprint]:
                vt = (" vt=" + r["vtable"][0]) if r["vtable"] else ""
                st = ("  s=" + r["string_refs"][0][:26]) if r["string_refs"] else ""
                print(f"    0x{r['ea_int']:08X} {r['size']:5d}B {r['old_name']:42s}"
                      f"{r['subsystem']:14s}{vt}{st}")

    if args.no_write:
        return

    OUT.mkdir(parents=True, exist_ok=True)
    p = OUT / "functions.master.json"
    p.write_text(json.dumps(master, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"\nwrote {p.relative_to(ROOT)}  ({p.stat().st_size/1024/1024:.1f} MB)")

    write_module_mds(master)
    write_stats(master)
    write_vtables(master, vt_all)


def capstone_string_refs(bm: BinaryMap, funcs_by_ea: dict, ida_strings: list) -> dict[int, list[str]]:
    """用 capstone 找每个函数引用了哪些字符串地址，再用 **IDA 权威字符串表**解码。

    为什么信 IDA 的字符串表：IDA 的字符串列表是它解析过的真实串首，
    而我用 GBK 启发式扫描从任意偏移切，会把机器码误解成罕见汉字（噪声）。
    这里只借用 capstone 找「引用了哪个地址」，解码一律查 IDA 表。

    **噪声过滤**：即使来自 IDA 表，也要挡掉「机器码被误当字符串」的条目：
      · 含 C0 控制字符
      · 罕见汉字占比过高（正常中文用字集中，误解码会散落到窄区）
      · 无任何 ASCII 且长度短于 4
    """
    from capstone import Cs, CS_ARCH_X86, CS_MODE_32
    from capstone.x86 import X86_OP_IMM, X86_OP_MEM

    # IDA 字符串表：起始 EA -> 值
    smap = {}
    for s in ida_strings:
        if _plausible_string(s["value"]):
            smap[s["ea"]] = s["value"]

    def resolve(v: int) -> str | None:
        # **只认 IDA 串表里的精确串首**
        # 不用 bm.string_containing() —— 那是我自己用 GBK 启发式扫出来的，
        # 会把机器码误解成罕见汉字（实测产生 `;羥蹼<PP兝鼖蜳鑌` 这类噪声）。
        return smap.get(v)

    md = Cs(CS_ARCH_X86, CS_MODE_32)
    md.detail = True
    t = bm.text
    if t is None:
        return {}
    out = {}
    for ea, f in funcs_by_ea.items():
        off = ea - t.va
        if off < 0 or off >= len(t.data):
            continue
        code = t.data[off:off + f["size"]]
        got = []
        for ins in md.disasm(code, ea):
            for op in ins.operands:
                if op.type == X86_OP_IMM:
                    v = op.imm & 0xFFFFFFFF
                elif op.type == X86_OP_MEM and op.mem.base == 0 and op.mem.index == 0:
                    v = op.mem.disp & 0xFFFFFFFF
                else:
                    continue
                s = resolve(v)
                if s and len(s) >= 3 and s not in got:
                    got.append(s)
        if got:
            out[ea] = got[:8]
    return out


# 常用汉字（GB2312 一级字库范围 0xB0A1-0xD7F9）占比基线
_CJK_COMMON_LO = 0x4E00
_CJK_COMMON_HI = 0x9FA5


_FUNC_INDEX: dict[int, dict] = {}


def biz_caller_hits(f: dict, kind_by_ea: dict[int, str]) -> list[int]:
    """返回该函数的**业务**调用者列表。

    用于 `_crt_second_pass` 规则 A 的修正（wa8 发现 CDS_SetVolumeByMode 被误判）。

    ★ 难点：这里在**流式遍历**，kind_by_ea 只含「已处理过」的函数。
      对尚未处理的 caller，用一个轻量启发式判断它「像不像业务」：
      · 有字符串引用 → 业务
      · 有虚表槽位 → 业务
      · 调用了这个函数之外还有别的 callee → 可能业务
      这样已经足够把「被游戏逻辑直接调用的封装层」救回来。
    """
    out = []
    for c in (f.get("callers") or []):
        k = kind_by_ea.get(c)
        if k == "business":
            out.append(c)
        elif k is None:
            # 还没判到：看它有没有业务特征
            cf = _FUNC_INDEX.get(c)
            if cf is None:
                continue
            if (cf.get("string_refs") or cf.get("apis") is None
                    or len(cf.get("callees") or []) > 1):
                out.append(c)
    return out


def _crt_second_pass(f: dict, mod: str) -> str | None:
    """FLIRT 之后的人工二次判定：找出 FLIRT 漏掉的 VC6 静态 CRT。

    背景（实测教训）：worker-b011 发现 IksSnd 一批 37 个"audio 业务函数"里
    有 34 个其实是 VC6 静态链接的 CRT。IDA 的 FLIRT 签名库对 VC6 CRT 覆盖不全，
    尤其 `sub_*` 形态的堆管理/启动代码全部漏掉。

    判定依据（宁严不滥）：
      A. 只调用 CRT/堆/同步类 API，且 **没有任何** 业务 API
      B. 函数名/大小符合 CRT 特征（极小桩、纯跳转）
      C. 被大量函数调用且自身不引用任何游戏字符串

    注意 R001 Q4 的安全兜底优先：**引用资源字符串或处于虚表槽的函数永不判为 CRT**。
    """
    if f["kind"] != "business":
        return None
    if f.get("vtable"):
        return None                      # 虚表槽 → 一定是业务对象方法

    # 规则 0（最高优先）：有 MSVC 装饰名 → 一定是业务代码，绝不判 CRT
    #   实测教训：CAppFrame::InitModulePath 只调 GetModuleFileNameA + CharPrevExA，
    #   被规则「只调 CRT API」误判成 CRT。但它是 CAppFrame 的成员函数，
    #   名字里有 @Class@@ 就是铁证，必须优先排除。
    nm = f.get("name") or f.get("old_name") or ""
    if re.match(r"^\?(?!\?\?|_|_imp_|_)([A-Za-z_]\w*)@([A-Za-z_]\w*)@", nm):
        return None                      # ?Method@Class@@...
    if re.match(r"^\?\?[01]([A-Za-z_]\w*)@", nm):
        return None                      # ??0Class@@ ctor / ??1Class@@ dtor
    if re.search(r"@([A-Za-z_]\w*)@@", nm):
        return None                      # 任何带 Class@@ 修饰的名字

    # 规则 D（最高可信）：引用 CRT 专属字符串/环境变量名 → 铁定是 CRT
    #   实测：_mtinit 引用 `__MSVCRT_HEAP_SELECT` / `__GLOBAL_HEAP_SELECTED`
    #   worker-b011 正是在这里被绊到的（它有字符串引用，被旧规则一律排除）
    CRT_STR = re.compile(
        r"__MSVCRT_|__GLOBAL_HEAP|_CRT_|MSVCRT\.DLL|__argv|__argc"
        r"|runtime error|Microsoft Visual C\+\+|_HEAP_|R600[0-9]"
        r"|\.pdb$|\.c$|\.cpp$|\.asm$")
    for s in (f.get("string_refs") or []):
        if CRT_STR.search(s):
            return "crt-string"

    if f.get("string_refs"):
        # 引用游戏资源串 → 业务（Q4 兜底）
        return None

    apis = [a.split("!")[-1] for a in f.get("apis", [])]
    if not apis:
        return None                      # 无 API 证据，不敢判

    CRT_API = re.compile(
        r"^(Heap|Virtual|Interlocked|EnterCriticalSection|LeaveCriticalSection"
        r"|InitializeCriticalSection|DeleteCriticalSection|GetModuleHandle"
        r"|GetEnvironmentVariable|GetEnvironmentStrings|FreeEnvironmentStrings"
        r"|SetEnvironmentVariable|GetModuleFileName|GetVersionEx?|GetVersion"
        r"|SetUnhandledExceptionFilter|UnhandledExceptionFilter"
        r"|QueryPerformanceCounter|GetSystemTimeAsFileTime|GetTickCount"
        r"|IsBadReadPtr|IsBadWritePtr|IsBadCodePtr|GetLastError|SetLastError"
        r"|MultiByteToWideChar|WideCharToMultiByte|CharNext|CharPrev"
        r"|RtlUnwind|RaiseException|SetStdHandle|GetStdHandle|WriteFile|ReadFile"
        r"|CreateFileA?|CloseHandle|GetFileSize|SetFilePointer|GetFileType"
        r"|GetACP|GetOEMCP|GetCPInfo|IsValidCodePage|GetStringType|LCMapString"
        r"|CompareString|EnumSystemLocales|GetLocaleInfo|IsValidLocale"
        r"|GetUserDefaultLCID|GetTimeZoneInformation|GetCommandLine|GetStartupInfo"
        r"|GetCurrentProcess|GetCurrentThread|TlsAlloc|TlsFree|TlsGetValue|TlsSetValue"
        r"|SetHandleCount|ExitProcess|ExitThread|TerminateProcess|FatalAppExit"
        r"|Sleep|FatalExit|SetConsoleCtrlHandler|OutputDebugString"
        r"|CreateThread|SetEvent|CreateEventA?|WaitForSingleObject|WaitForMultipleObjects"
        r"|LoadLibraryA?|GetProcAddress|FreeLibrary)")
    if all(CRT_API.search(a) for a in apis):
        # ★★★ 规则 A 的致命漏洞（子代理 wa8 发现，我复核确认）：
        #   「只调 CRT/堆/同步类 API」会误伤**自研业务封装层**。
        #
        #   实例：IksSnd 的 `CDS_SetVolumeByMode` @ 0x62044640（261 B）
        #     只调 Enter/LeaveCriticalSection + InterlockedIncrement，
        #     → 被规则 A 判成 library → **从未进入任何批次队列**
        #     → Bug #6 的核心函数永远不会被建档。
        #   同类误判：0x62042A00（音量曲线）、0x62044480、0x62044570。
        #
        #   修法：如果这个函数**被业务函数调用**（调用者里有非 library 的），
        #        那它本身就是业务代码 —— CRT 内部函数不会被游戏逻辑直接调用。
        callers = f.get("callers") or []
        caller_biz = f.get("_caller_business")   # 由上层预计算注入
        if caller_biz is None:
            caller_biz = 0
        if caller_biz > 0:
            return None                  # 被业务函数调用 → 不是 CRT
        return "crt-api"
    return None


def _plausible_string(s: str) -> bool:
    """挡掉机器码误判。
    关键：不能只看「有没有 ASCII」，要看 **ASCII 与 CJK 的比例**。
    机器码误解码的典型形态是「零星 ASCII 标点 + 大段生僻汉字」，
    例如 `;羥蹼<PP兝鼖蜳鑌` —— 有 4 个 ASCII 但不是真字符串。
    """
    if not s:
        return False
    if any(ord(ch) < 0x20 and ch not in "\t\n\r" for ch in s):
        return False

    n = len(s)
    ascii_cnt = sum(1 for ch in s if 0x20 <= ord(ch) <= 0x7E)
    cjk_cnt = sum(1 for ch in s if ord(ch) > 0x7F)

    # 含 CJK 扩展/兼容区字符 → 几乎必然是误解码
    weird = sum(1 for ch in s
                if ord(ch) > 0x7F and not (_CJK_COMMON_LO <= ord(ch) <= _CJK_COMMON_HI))
    if weird:
        return False

    # 全 ASCII：只要够长就是真串（路径/格式串/API 名）
    if cjk_cnt == 0:
        return ascii_cnt >= 3

    # 混合串：两边占比都要够，否则是噪声
    a_ratio = ascii_cnt / n
    c_ratio = cjk_cnt / n
    if a_ratio >= 0.6 or c_ratio >= 0.6:
        return True
    return False


def write_module_mds(master: dict):
    for mod, m in master["modules"].items():
        p = OUT / f"{mod}.md"
        L = [f"# {mod} — Stage 0 清单（IDA 权威）\n",
             "> 由 `tools/remap/build.py` 生成。数据源：IDA 9.1 idalib + capstone。",
             "> `kind=business` 为待命名目标；`library` 为 FLIRT 识别的库/CRT（跳过）。\n",
             "## 概况\n",
             "| 项 | 值 |", "|---|---|",
             f"| 二进制 | `{m['path']}` |",
             f"| ImageBase | `{m['imagebase']}` |",
             f"| MD5 | `{m['md5']}` |",
             f"| 函数总数 | **{m['total']}** |",
             f"| business | **{m['business_total']}** |",
             f"| └ `sub_*` 待命名 | **{m['business_unnamed']}** |",
             f"| └ 其中 ≥24B | **{m['business_ge24']}** |",
             f"| library (FLIRT) | {m['kind_counts'].get('library',0)} |",
             f"| thunk | {m['kind_counts'].get('thunk',0)} |",
             f"| 虚表 | {m['vtable_count']} 个 / {m['vtable_slots']} 槽 |",
             f"| 伪虚表(导出名表) | {m['pseudo_alpha_tables']} |",
             f"| 调用边 | {m['call_edges']} |",
             f"| 无调用者(根) | {m['roots_no_caller']} |",
             ""]

        biz = [r for r in m["functions"] if r["kind"] == "business"]
        subs = Counter(r["subsystem"] for r in biz if r["subsystem"])
        if subs:
            L += ["## 类/子系统聚类（Stage 1 批次依据）\n",
                  "| 类 / 虚表 | 业务函数 | 待命名 |", "|---|---:|---:|"]
            for k, _ in subs.most_common(50):
                tot = sum(1 for r in biz if r["subsystem"] == k)
                unn = sum(1 for r in biz if r["subsystem"] == k
                          and r["old_name"].startswith("sub_"))
                L.append(f"| `{k}` | {tot} | {unn} |")
            L.append("")

        L += ["## 业务函数清单\n",
              "| VA | 大小 | 现名 | 类 | 虚表槽 | 字符串线索 |",
              "|---|---:|---|---|---|---|"]
        for r in biz:
            vt = f"`{r['vtable'][0]}`" if r["vtable"] else ""
            st = " · ".join(f"`{x[:26]}`" for x in r["string_refs"][:2])
            L.append(f"| `{r['ea']}` | {r['size']} | `{r['old_name']}` | "
                     f"`{r['subsystem']}` | {vt} | {st} |")
        p.write_text("\n".join(L), encoding="utf-8")
        print(f"  wrote {p.relative_to(ROOT)}")


def write_stats(master: dict):
    p = OUT / "STATS.md"
    L = ["# Stage 0 全盘统计（IDA 权威）\n",
         "> 由 `tools/remap/build.py` 生成。",
         "> CRT 判定依据 IDA FLIRT 库签名（`is_lib`），非正则启发式。\n",
         "## 逐模块\n",
         "| 模块 | 总函数 | business | 待命名 | ≥24B | library | thunk | 虚表 | 调用边 |",
         "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    tot = defaultdict(int)
    for mod in ORDER:
        if mod not in master["modules"]:
            continue
        m = master["modules"][mod]
        L.append(f"| `{mod}` | {m['total']} | {m['business_total']} "
                 f"| {m['business_unnamed']} | **{m['business_ge24']}** "
                 f"| {m['kind_counts'].get('library',0)} "
                 f"| {m['kind_counts'].get('thunk',0)} "
                 f"| {m['vtable_count']} | {m['call_edges']} |")
        for k in ("total", "business_total", "business_unnamed", "business_ge24",
                  "vtable_count", "vtable_slots", "call_edges"):
            tot[k] += m[k]
        tot["library"] += m["kind_counts"].get("library", 0)
        tot["thunk"] += m["kind_counts"].get("thunk", 0)
    L.append(f"| **合计** | **{tot['total']}** | **{tot['business_total']}** "
             f"| **{tot['business_unnamed']}** | **{tot['business_ge24']}** "
             f"| {tot['library']} | {tot['thunk']} | {tot['vtable_count']} "
             f"| {tot['call_edges']} |")
    L += ["", "## Stage 1 工作量\n",
          f"- 待命名 `sub_*` 业务函数：**{tot['business_unnamed']}**",
          f"- 其中 ≥24B（主要目标）：**{tot['business_ge24']}**",
          f"- 按每批 30 个：**约 {tot['business_ge24']//30 + 1} 批**",
          f"- 按每批 40 个（R001 上限）：**约 {tot['business_ge24']//40 + 1} 批**"]
    p.write_text("\n".join(L), encoding="utf-8")
    print(f"  wrote {p.relative_to(ROOT)}")


def write_vtables(master: dict, vt_all: dict):
    p = ROOT / "docs" / "re_map" / "VTABLES.md"
    p.parent.mkdir(parents=True, exist_ok=True)
    L = ["# VTABLES — 虚表槽位表（Stage 0 自动抽取）\n",
         "> 由 `tools/remap/build.py` 自动生成，**未经人工命名**。",
         "> Stage 1 会为每个虚表补上类名、触发时机与跨模块桥接。\n",
         "## 抽取口径\n",
         "- 连续 ≥2 个槽都指向真实函数起点",
         "- 两种槽编码并存：`abs`（绝对 VA）/ `rva`（RVA + imagebase）",
         "- 剔除 `.data` 段（CRT 初始化指针表）",
         "- 剔除「槽按函数名字母序排列」的表（MSVC 导出名表，伪虚表）\n"]
    for mod in ORDER:
        if mod not in vt_all:
            continue
        vts = [v for v in vt_all[mod] if not v["alpha_sorted"]]
        fmap = {r["ea_int"]: r for r in master["modules"][mod]["functions"]}
        L.append(f"## {mod}（{len(vts)} 个虚表）\n")
        for v in vts:
            L.append(f"### `off_{v['va']:08X}` — {len(v['slots'])} 槽 "
                     f"({v['section']}, {v['encoding']})\n")
            L += ["| 槽 | 目标 | 现名 | 大小 |", "|---|---|---|---:|"]
            for k, t in enumerate(v["slots"]):
                r = fmap.get(t)
                nm = r["old_name"] if r else "?"
                sz = r["size"] if r else 0
                L.append(f"| `[0x{k*4:02x}]` | `0x{t:08X}` | `{nm}` | {sz} |")
            L.append("")
    p.write_text("\n".join(L), encoding="utf-8")
    print(f"  wrote {p.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
