"""核实 wa3 报告的句柄编码矛盾：EXE 是 <<12 还是 <<16？

台账 B32 记录（wa5 实证）：
  EXE: `and eax,0xFFF`(索引12位) + `and edx,0xFFFFF`(版本20位) → 合计 32 位
       表基址 [this+0x1F4]

wa7 报告（Iks3DGrp）：
  句柄 = index:u16 | generation:u16  （即 <<16）

wa3 现在报告（EXE）：
  句柄 = (世代 << 12) | 索引   ← 与 wa5 的 12/20 分割一致！

所以：
  · wa5 的 `&0xFFF` + `&0xFFFFF` = 索引 12 位 + 版本 20 位
  · wa3 的 `(世代 << 12) | 索引` = 索引 12 位 + 世代在 bit12 起
  → **这两个描述是一致的！** 索引都是 12 位，只是世代字段宽度不同表述。

  而 Iks3DGrp 的 `<<16` 才是**另一套**。

我要验证的是：EXE 里到底是 12 位索引还是 16 位索引。
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "GA_chs_window.exe.asm"


def main():
    txt = ASM.read_text(encoding="utf-8", errors="replace")

    print("=== A. 扫描 `and reg, 0FFFh` 与 `shr reg, 0Ch` 的分布 ===")
    for pat, desc in [
        (r"and\s+\w+,\s*0FFFh", "and 0FFFh（12 位掩码）"),
        (r"and\s+\w+,\s*0FFFFh", "and 0FFFFh（16 位掩码）"),
        (r"shr\s+\w+,\s*0Ch", "shr 0Ch（右移 12）"),
        (r"shr\s+\w+,\s*10h", "shr 10h（右移 16）"),
        (r"and\s+\w+,\s*0FFFFFh", "and 0FFFFFh（20 位掩码）"),
    ]:
        n = len(re.findall(pat, txt, re.I))
        print("  %-30s %d 次" % (desc, n))

    print("\n=== B. 0x42D990 / 0x42DF50 附近的句柄运算 ===")
    for target in ("0x0042D990", "0x0042DF50"):
        i = txt.find(target + ":")
        if i < 0:
            print("  %s 未找到" % target)
            continue
        seg = txt[i:i + 1400]
        lines = seg.splitlines()[:26]
        print("  --- %s ---" % target)
        for ln in lines:
            if re.search(r"(shr|shl|and|or)\s", ln, re.I):
                print("     " + ln.strip()[:76])

    print("\n=== C. 0x43B770 的句柄校验（wa5 实证过 12/20）===")
    i = txt.find("0x0043B770:")
    if i > 0:
        seg = txt[i:i + 900]
        for ln in seg.splitlines()[:20]:
            if re.search(r"(shr|shl|and|or|mov\s+e\w+,\s*\[)", ln, re.I):
                print("     " + ln.strip()[:76])


if __name__ == "__main__":
    main()
