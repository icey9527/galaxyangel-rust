"""给虚表抽取加「伪第 4 类」拦截：字符串指针表。

★ 子代理 wa6 发现（B079/B081 两批实测 3 张表）：
  0x4D47E8  [0]=0x43FE40  [1..9] = 9 个字符串指针
  0x4D4814  [0]=0x440F80  [1..9] = 同 9 个（逐槽相同）
  0x4D4858  [0]=0x442DA0  [1]=0        [2..9] = 前 8 个

  三张表真实虚表都只有槽 0 一个有效槽。

★ 为什么 looks_like_float_const 挡不住：
  0x4E19AC 解成 float 是 6.6e-39，是**次正规数**，
  落在 1e-4 ~ 1e7 窗口之外，所以不会被判成 float 常量。

★ 我实测确认这些地址确实是 Shift-JIS 字符串：
  0x4E19AC: b'\\x83A\\x83v\\x83\\x8a\\x83P\\x81[\\x83V\\x83\\x87\\x83\\x93...'
           = "アプリケーションステータス"
  0x4E1928: b'\\x82\\xc9\\x82\\xa8\\x82\\xaf\\x82\\xe9...' = 日文句子

  → 结论成立，这是全 EXE 共用的一张固定字符串表，
    被多个类当作「紧邻虚表的数据区」。

判据（三条同时满足，误报率极低）：
  1. 值落在 .rdata 段内
  2. 该地址处是「可打印 / 合法双字节串」且以 \\0 结尾
  3. 连续 >=3 个槽都满足（字符串数组必然连续）
"""
from pathlib import Path

p = Path(r"D:\ga_remake\tools\remap\build.py")
t = p.read_text(encoding="utf-8")

OLD = '''def looks_like_float_const(u32: int) -> bool:'''

NEW = '''def is_printable_cstr(raw: bytes, maxlen: int = 96) -> bool:
    """判断一段字节是否像「可打印的 C 字符串」（含 Shift-JIS 双字节）。

    ★ 用于识别「字符串指针表伪装成虚表」（子代理 wa6 发现，我实测确认）。

    接受范围：
      · ASCII 0x20..0x7E
      · Shift-JIS 双字节：首字节 0x81..0x9F / 0xE0..0xEF，次字节 0x40..0xFC
      · 结尾必须是 \\0
      · 长度 >= 2（避免空串/单字符噪声）
      · 非打印字节占比必须为 0（严格，误报率低）
    """
    if not raw:
        return False
    end = raw.find(b"\\x00", 1)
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


def looks_like_float_const(u32: int) -> bool:'''

assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")

import ast
ast.parse(t)
print("已加 is_printable_cstr + looks_like_string_ptr")
