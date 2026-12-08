#!/usr/bin/env python3
"""PE 只读映射层：段、字符串表、IAT、导出表、虚表候选。

设计约束（见 tools/remap/README.md）：
- 绝不写入二进制；
- 所有地址均为**绝对虚拟地址**（VA），与 index.json / 伪 C 一致；
- 字符串按 GBK 解码（原版是中文汉化版，文本为 GBK）。

被 scan.py 使用。
"""
from __future__ import annotations

import bisect
import struct
from dataclasses import dataclass, field

import pefile

# ---------------------------------------------------------------------------
# 二进制路径。只使用 R001 §三.2 指定的原件，绝不碰 -n / _fix 变体。
# ---------------------------------------------------------------------------
BINARIES: dict[str, dict] = {
    "IksBase": {
        "path": r"D:\ga\IksBase.dll",
        "text_sha16": None,          # DLL 不校验（原版就一份）
        "order": 1,
    },
    "IksApp": {
        "path": r"D:\ga\IksApp.dll",
        "order": 2,
    },
    "IksSnd": {
        "path": r"D:\ga\IksSnd.dll",
        "order": 3,
    },
    "Iks2DGrp": {
        "path": r"D:\ga\Iks2DGrp.dll",
        "order": 4,
    },
    "Iks3DGrp": {
        "path": r"D:\ga\Iks3DGrp.dll",
        "order": 5,
    },
    "GA_chs_window": {
        "path": r"D:\ga\GA_chs_window.exe",
        # R001 §三.2：必须是这个哈希，否则说明拿错变体
        "text_sha16": "18592abee59d5260",
        "order": 6,
    },
}

# 游戏资源/日志字符串特征 —— Q4 安全兜底用
RESOURCE_SUFFIXES = (
    ".rat", ".tbl", ".t32", ".t16", ".wav", ".scn", ".pak", ".tan", ".tbm",
    ".iidx", ".dll", ".exe", ".ini", ".log", ".pcm", ".gdt", ".dat",
)


@dataclass
class Section:
    name: str
    va: int
    data: bytes

    @property
    def end(self) -> int:
        return self.va + len(self.data)

    def contains(self, va: int) -> bool:
        return self.va <= va < self.end

    def read(self, va: int, n: int) -> bytes | None:
        if not self.contains(va):
            return None
        off = va - self.va
        return self.data[off:off + n]


def _gbk_ok(b: bytes) -> str | None:
    """尝试按 GBK 解码；失败或有控制字符则返回 None。"""
    try:
        s = b.decode("gbk")
    except UnicodeDecodeError:
        return None
    if not s:
        return None
    for ch in s:
        o = ord(ch)
        if o < 0x20 or o == 0x7F:
            return None
    return s


def _is_gbk_lead(b: int) -> bool:
    return 0x81 <= b <= 0xFE


def _is_gbk_trail(b: int) -> bool:
    return (0x40 <= b <= 0x7E) or (0x80 <= b <= 0xFE)


def extract_strings(data: bytes, base_va: int, min_len: int = 4) -> dict[int, str]:
    """从一段字节里抽出所有以 NUL 结尾的可打印 GBK 字符串。

    返回 {绝对VA: 字符串}，键是字符串**起始地址**。

    两个关键约束（否则会抓到大量噪声子串）：
      1. **只认真正的串首**：前一个字节必须是 NUL/不可打印/段边界，不能是
         另一个串的中间，否则 "DATA" 会从 "METADATA" 的中间被抓出来；
      2. **至少含 2 个连续 ASCII 可打印字符或 1 个汉字**，过滤纯符号噪声。
    """
    out: dict[int, str] = {}
    n = len(data)
    i = 0
    while i < n:
        b = data[i]

        # 约束 1：前一个字节必须是「非串字符」，确保我们落在串首
        if i > 0:
            prev = data[i - 1]
            if 0x20 <= prev <= 0x7E:
                i += 1
                continue
            if _is_gbk_lead(prev) and i >= 2 and _is_gbk_trail(data[i - 1]) is False:
                pass
            if _is_gbk_lead(prev) and i >= 2 and (0x40 <= data[i] <= 0xFE):
                # 前一个字节可能是 GBK 首字节，说明我们在双字节中间
                i += 1
                continue

        ascii_printable = 0x20 <= b <= 0x7E
        is_lead = _is_gbk_lead(b)
        if not (ascii_printable or is_lead):
            i += 1
            continue

        start = i
        j = i
        ok = True
        while j < n:
            c = data[j]
            if c == 0:
                break
            if 0x20 <= c <= 0x7E:
                j += 1
            elif _is_gbk_lead(c) and j + 1 < n and _is_gbk_trail(data[j + 1]):
                j += 2
            else:
                ok = False
                break
        if not ok or j >= n:
            i = start + 1
            continue
        raw = data[start:j]
        if len(raw) >= min_len:
            s = _gbk_ok(raw)
            if s is not None and _plausible(s):
                out[base_va + start] = s
        i = j + 1
    return out


_ASCII_RUN = 3


def _plausible(s: str) -> bool:
    """判断是否像真实字符串，过滤解码噪声。

    GBK 误解码经常产出「一串罕见汉字」，特征是：
      · 全是高区汉字且几乎不含 ASCII/常见标点
      · 或含大量同一字符重复
    """
    if not s:
        return False
    # 含至少 2 个 ASCII 可打印字符，或有明确的扩展名/路径特征
    ascii_cnt = sum(1 for ch in s if 0x20 <= ord(ch) <= 0x7E)
    if ascii_cnt >= 2:
        return True
    # 纯中文串：要求长度够且不算太离谱
    if len(s) >= 4 and all(ord(ch) >= 0x4E00 for ch in s):
        # 罕见字比例过高则丢弃
        common = sum(1 for ch in s if ord(ch) < 0x9FA5)
        return common >= len(s) * 0.9
    return False


@dataclass
class Vtable:
    va: int                     # 第一个槽的地址
    section: str
    slots: list[int]            # 每个槽的目标 VA（0 表示空）
    suspect_crt: bool = False   # 疑似 CRT 初始化表而非对象虚表
    # 槽值编码：不同 DLL 的编译器设置不同，实测两种并存
    #   "abs" — 槽里直接存绝对 VA（Iks2DGrp / GA_chs_window / IksApp 大部分）
    #   "rva" — 槽里存 RVA，需 +image_base（IksSnd / IksBase 的 CDS、CMem 等）
    encoding: str = "abs"

    @property
    def size(self) -> int:
        return len(self.slots)


class BinaryMap:
    """一个 PE 文件的只读视图。"""

    def __init__(self, module: str):
        if module not in BINARIES:
            raise KeyError(f"未知模块 {module}；可选：{', '.join(BINARIES)}")
        self.module = module
        cfg = BINARIES[module]
        self.path = cfg["path"]
        self.pe = pefile.PE(self.path, fast_load=True)
        self.image_base = self.pe.OPTIONAL_HEADER.ImageBase

        self.sections: list[Section] = []
        for sec in self.pe.sections:
            name = sec.Name.rstrip(b"\x00").decode("ascii", "replace")
            self.sections.append(
                Section(name=name, va=self.image_base + sec.VirtualAddress,
                        data=sec.get_data())
            )

        self._by_name = {s.name: s for s in self.sections}

        # IAT: 绝对VA -> (模块, 导入名)
        self.iat: dict[int, tuple[str, str]] = {}
        self._load_imports()

        # 导出：绝对VA -> 导出名
        self.exports: dict[int, str] = {}
        self._load_exports()

        # 字符串表（.rdata / .data / .text 全扫，键为起始 VA）
        self.strings: dict[int, str] = {}
        self._sorted_str_addrs: list[int] = []
        self._load_strings()

        # 虚表候选
        self.vtables: list[Vtable] = []

    # -- 载入 ---------------------------------------------------------------

    def _load_imports(self):
        try:
            self.pe.parse_data_directories(
                directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]]
            )
        except Exception:
            pass
        for entry in getattr(self.pe, "DIRECTORY_ENTRY_IMPORT", []) or []:
            dll = (entry.dll or b"").decode("ascii", "replace")
            stem = dll.replace(".dll", "").replace(".DLL", "")
            for imp in entry.imports:
                if imp.address:
                    name = imp.name.decode("ascii", "replace") if imp.name else f"ord{imp.ordinal}"
                    self.iat[imp.address] = (stem, name)

    def _load_exports(self):
        try:
            self.pe.parse_data_directories(
                directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_EXPORT"]]
            )
        except Exception:
            pass
        exp = getattr(self.pe, "DIRECTORY_ENTRY_EXPORT", None)
        if not exp:
            return
        for sym in getattr(exp, "symbols", []) or []:
            if sym.address:
                name = sym.name.decode("ascii", "replace") if sym.name else f"ord{sym.ordinal}"
                self.exports[self.image_base + sym.address] = name

    def _load_strings(self):
        for sec in self.sections:
            if sec.name in (".rsrc", ".reloc"):
                continue
            found = extract_strings(sec.data, sec.va)
            self.strings.update(found)
        self._sorted_str_addrs = sorted(self.strings)

    # -- 查询 ---------------------------------------------------------------

    @property
    def text(self) -> Section | None:
        return self._by_name.get(".text")

    def section_of(self, va: int) -> Section | None:
        for s in self.sections:
            if s.contains(va):
                return s
        return None

    def read(self, va: int, n: int) -> bytes | None:
        s = self.section_of(va)
        return s.read(va, n) if s else None

    def string_at(self, va: int) -> str | None:
        """若 va 正好是某个字符串的起始地址，返回它。"""
        return self.strings.get(va)

    def string_containing(self, va: int) -> tuple[int, str] | None:
        """若 va 落在某个字符串内部，返回 (起始VA, 字符串)。"""
        if not self._sorted_str_addrs:
            return None
        i = bisect.bisect_right(self._sorted_str_addrs, va) - 1
        if i < 0:
            return None
        start = self._sorted_str_addrs[i]
        s = self.strings[start]
        # GBK 字节长度
        try:
            blen = len(s.encode("gbk"))
        except UnicodeEncodeError:
            blen = len(s)
        if start <= va < start + blen:
            return start, s
        return None

    def is_resource_string(self, s: str) -> bool:
        low = s.lower()
        return any(suf in low for suf in RESOURCE_SUFFIXES)

    # -- 虚表 ---------------------------------------------------------------

    def find_vtables(self, func_starts: set[int]) -> list[Vtable]:
        """扫描数据段，找出「连续指针且都指向函数起点」的槽位串。

        **槽值编码两种并存**（实测）：
          - `abs`：槽里直接是绝对 VA  → Iks2DGrp / GA_chs_window / IksApp 多数
          - `rva`：槽里是 RVA，需 +image_base → IksSnd 的 CDS 表、IksBase 的 CMem 表

        两种都抽，同一段内取更长的解释（避免 RVA 表被误读成零星短串）。
        只认 .rdata 为主；.data 也扫但标记 suspect_crt（R001 要求剔除
        off_004E1004 这类 CRT 初始化指针表）。
        """
        base = self.image_base
        found: list[Vtable] = []
        for sec in self.sections:
            if not (sec.name.startswith(".rdata") or sec.name.startswith(".data")):
                continue
            n = len(sec.data) // 4
            if n == 0:
                continue
            vals = struct.unpack_from("<%dI" % n, sec.data, 0)

            def is_abs(v: int) -> bool:
                return v in func_starts

            def is_rva(v: int) -> bool:
                # RVA 必然小于镜像大小，且加基址后命中函数起点
                return v < 0x01000000 and (v + base) in func_starts

            for pred, enc in ((is_abs, "abs"), (is_rva, "rva")):
                i = 0
                while i < n:
                    if pred(vals[i]):
                        j = i
                        while j < n and pred(vals[j]):
                            j += 1
                        if j - i >= 2:
                            raw = list(vals[i:j])
                            slots = raw if enc == "abs" else [v + base for v in raw]
                            vt = Vtable(
                                va=sec.va + i * 4, section=sec.name,
                                slots=slots, encoding=enc,
                            )
                            vt.suspect_crt = sec.name.startswith(".data")
                            found.append(vt)
                        i = j
                    else:
                        i += 1

        # 同一地址若被两种解释同时命中，保留槽数多的那个
        best: dict[int, Vtable] = {}
        for vt in found:
            cur = best.get(vt.va)
            if cur is None or vt.size > cur.size:
                best[vt.va] = vt
        found = sorted(best.values(), key=lambda v: v.va)
        self.vtables = found
        return found

    def verify_text_hash(self) -> str:
        import hashlib
        t = self.text
        if not t:
            return ""
        return hashlib.sha256(t.data).hexdigest()[:16]
