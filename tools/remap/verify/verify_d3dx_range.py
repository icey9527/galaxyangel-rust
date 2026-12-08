"""核实 wa2 的重大声明：D3DX8 PSGP 区间判据是否过宽。

声明：
  1. 只有 17 个 proc 同时有 `call sub_620E426A` 和 `jmp off_6211EAxx`
  2. 区间内 1143 个 EA，339 business；748 library 里只有 60 个真调分派器
  3. 反证：我标为「真业务」的 0x620B7FFE（heapsort）和
     off_62110F68/off_62110FB8 的槽位实现都在区间内

判断逻辑：
  D3DX8 PSGP 是一个**完整的静态链接库**（1143 个函数量级合理），
  分派器只是它的 CPU 特性选择入口 —— **绝大多数 D3DX 函数不直接调它**。
  所以「只有 60 个调分派器」不能证伪区间。

  但 wa2 的反证 #2 才是关键：如果区间内真有游戏业务代码，
  说明区间跨越了库边界。需要看具体函数。
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "Iks2DGrp.dll.asm"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"


def main():
    txt = ASM.read_text(encoding="utf-8", errors="replace")

    # 按 proc 切分
    procs = []
    cur = None
    for ln in txt.splitlines():
        m = re.match(r"^(sub_[0-9A-Fa-f]{8})\s+proc near", ln)
        if m:
            if cur:
                procs.append(cur)
            cur = [int(m.group(1)[4:], 16), []]
            continue
        if cur is not None:
            if re.match(r"^sub_[0-9A-Fa-f]{8}\s+endp", ln):
                procs.append(cur)
                cur = None
                continue
            cur[1].append(ln)
    if cur:
        procs.append(cur)

    print("asm 里 proc near 总数:", len(procs))

    LO, HI = 0x620AA29D, 0x620E6E29
    in_range = [(a, ls) for a, ls in procs if LO <= a <= HI]
    print("区间内 proc:", len(in_range))

    # 三种特征
    n_dispatch = 0
    n_jmptbl = 0
    n_both = 0
    for a, ls in in_range:
        body = "\n".join(ls)
        has_d = ("sub_620E426A" in body)
        has_j = re.search(r"jmp\s+off_6211EA[0-9A-Fa-f]{2}", body) is not None
        if has_d:
            n_dispatch += 1
        if has_j:
            n_jmptbl += 1
        if has_d and has_j:
            n_both += 1

    print("\n=== 特征统计（区间内）===")
    print("  call sub_620E426A      :", n_dispatch)
    print("  jmp off_6211EAxx       :", n_jmptbl)
    print("  两者都有               :", n_both)
    print("  无任何 D3DX 特征       :", len(in_range) - n_dispatch - n_jmptbl + n_both)

    # 关键：检查 wa2 举的反证
    print("\n=== wa2 的反证函数 ===")
    for tgt in (0x620B7FFE, 0x620BB238, 0x620C031C, 0x620C2127):
        hit = [x for x in in_range if x[0] == tgt]
        if not hit:
            print("  0x%08X 不在 asm proc 里（可能是 loc_ 或 chunk）" % tgt)
            continue
        a, ls = hit[0]
        body = "\n".join(ls)
        has_d = "sub_620E426A" in body
        has_j = re.search(r"jmp\s+off_6211EA", body) is not None
        # 看它是否引用 D3DX 表以外的业务资源串
        biz = re.findall(r"a[A-Z][A-Za-z]*", body)[:5]
        print("  0x%08X len=%d 调分派器=%s 跳表=%s" % (a, len(ls), has_d, has_j))


if __name__ == "__main__":
    main()
