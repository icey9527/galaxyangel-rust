"""核实：EXE 里是否真有两套内存池（11 档 vs 4 档）？

★ 背景：
  wa5 报告 `0x491090`（915 B，34 调用者）是 **11 档 + 1 溢出档**，`0x491430` 是释放侧。
  wa7 报告 `sub_403140` 系列是 **4 档**（32/128/1024/8192）。

  如果两者都存在且不同，EXE 内部就有两条并存的分配路径。

  验证点：
    A. `0x491090` 附近是否真有 11 档的 size 比较（0x20/0x80/0x100/.../0x10000）
    B. `0x403140` 附近是否真有 4 档（0x20/0x80/0x400/0x2000）
    C. 两者的调用者是否有交集（同一个对象会不会用两套）
"""
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "GA_chs_window.exe.asm"


def read_func(txt: str, ea: int, maxlines: int = 90) -> list[str]:
    """读一个函数的汇编（按 `0x00XXXXXX:` 行内地址格式）。"""
    tag = "0x%08X:" % ea
    i = txt.find(tag)
    if i < 0:
        return []
    lines = txt[i:].splitlines()
    out = []
    for ln in lines[:maxlines]:
        out.append(ln)
        # 遇到下一个函数头（`; === sub_` 或空两行后新地址）就停
        if len(out) > 4 and ln.strip() == "" and out[-2].strip() == "":
            break
    return out


def main():
    txt = ASM.read_text(encoding="utf-8", errors="replace")

    print("=== A. 0x491090（wa5 说的 11 档 alloc）===")
    body = read_func(txt, 0x491090, 120)
    if body:
        print("  行数:", len(body))
        # 抓所有 cmp/and 里的 size 常量
        sizes = re.findall(r"(?:cmp|sub|and)\s+\w+,\s*(0x[0-9A-Fa-f]+|\d+)", "\n".join(body))
        print("  出现的常量:", sizes[:24])
        # 抓 0x20/0x80/0x100 等特征
        for s in ["0x20", "0x80", "0x100", "0x200", "0x400", "0x800",
                  "0x1000", "0x2000", "0x4000", "0x8000", "0x10000"]:
            n = len(re.findall(re.escape(s) + r"\b", "\n".join(body), re.I))
            if n:
                print("    %-8s %d 次" % (s, n))
    else:
        print("  未找到")

    print("\n=== B. 0x403140（wa7 说的 4 档相关）===")
    body = read_func(txt, 0x403140, 80)
    if body:
        print("  行数:", len(body))
        for s in ["0x20", "0x80", "0x400", "0x2000"]:
            n = len(re.findall(re.escape(s) + r"\b", "\n".join(body), re.I))
            print("    %-8s %d 次" % (s, n))
        print("  前 12 行:")
        for ln in body[:12]:
            print("    " + ln.strip()[:76])
    else:
        print("  未找到")

    print("\n=== C. 两者是否互相调用 ===")
    for a, b, desc in [(0x491090, 0x403140, "11档alloc 是否调 4档"),
                       (0x403140, 0x491090, "4档 是否调 11档alloc")]:
        body = read_func(txt, a, 200)
        hit = any(("%08X" % b) in ln.upper() or ("%x" % b) in ln.lower()
                  for ln in body)
        print("  %s : %s" % (desc, "是" if hit else "否"))


if __name__ == "__main__":
    main()
