"""核实 wa4 的严重指控：Iks3DGrp 的 libjpeg 第一段不是 libjpeg。

指控要点：
  1. 0x1003B7A1..0x1004A0BA（205 个函数）里 JPEG 信号 **0 个**
  2. zlib 信号 0 个
  3. 业务函数 99 个
  4. 铁证：0x1003B7C6 读注册表 "Software\\Microsoft\\Direct3D"
     0x1003B9F0 引 "DisableD3DXPSGP"（这正是我自己记录的 3D PSGP 分派器）
  5. 真 libjpeg 在 0x100477EB 之前一个都没有

这如果成立，说明我把 D3DX 分派器和纹理管理业务误当成了 libjpeg。
"""
import re
from pathlib import Path

ASM = Path(r"D:\ga_remake\reverse\ida_asm\Iks3DGrp.dll.asm")

SEGS = [
    (0x1003B7A1, 0x1004A0BA, "段1（被指控：不是 jpeg）"),
    (0x100477EB, 0x1004949D, "真 jdmarker+jerror"),
    (0x1004A0BB, 0x1005A0B7, "段1与段2之间"),
    (0x1005A0B8, 0x1005CA71, "段2 jmemmgr..jdhuff"),
    (0x1005ED1D, 0x100623F1, "段3 熵解码+IDCT"),
]

# libjpeg 决定性指纹：jidctint.c 的 FIX 常量地址
JPEG_CONSTS = ["1006CB68", "1006CB6C", "1006CB70", "1006CB74"]
JPEG_MARKERS = ["off_1006A320", "jpeg_std_error", "jdiv_round_up"]
ZLIB_MARKERS = ["Invalid IHDR chunk", "invalid block type", "inflate_fast",
                "deflate ", "incorrect header check"]
D3DX_MARKERS = ["DisableD3DXPSGP", "off_100758", "sub_1003B9F0"]
BIZ_MARKERS = ["Software\\\\Microsoft", "Direct3D", "Registry"]


def split_procs(txt):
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
    return procs


def main():
    txt = ASM.read_text(encoding="utf-8", errors="replace")
    procs = split_procs(txt)
    print("asm proc 总数:", len(procs))

    # 先核实那两个"铁证"函数
    print("\n=== 核实 wa4 的铁证函数 ===")
    for tgt in (0x1003B7C6, 0x1003B9F0):
        hit = [p for p in procs if p[0] == tgt]
        if not hit:
            print("  0x%08X 不是独立 proc" % tgt)
            continue
        body = "\n".join(hit[0][1])
        print("  0x%08X  len=%d" % (tgt, len(hit[0][1])))
        for mk in ("DisableD3DXPSGP", "Software", "off_100758", "sub_1003B9F0"):
            if mk in body:
                print("       含 %s  ★" % mk)

    # 各段的指纹统计
    print("\n=== 各段指纹 ===")
    print("%-24s %5s %6s %6s %6s %6s" %
          ("段", "proc", "jpeg", "zlib", "d3dx", "biz"))
    for lo, hi, label in SEGS:
        seg = [p for p in procs if lo <= p[0] <= hi]
        if not seg:
            print("%-24s 空" % label)
            continue
        n_jpeg = n_zlib = n_d3dx = n_biz = 0
        for a, ls in seg:
            body = "\n".join(ls)
            hasj = any(c in body for c in JPEG_CONSTS) or \
                any(m in body for m in JPEG_MARKERS)
            hasz = any(m in body for m in ZLIB_MARKERS)
            hasd = any(m in body for m in D3DX_MARKERS)
            hasb = any(m in body for m in BIZ_MARKERS)
            n_jpeg += hasj
            n_zlib += hasz
            n_d3dx += hasd
            n_biz += hasb
        print("%-24s %5d %6d %6d %6d %6d" %
              (label, len(seg), n_jpeg, n_zlib, n_d3dx, n_biz))

    # 关键：真 libjpeg 到底从哪开始？
    print("\n=== 真 libjpeg 起点探测（含 IDCT 常量或 jpeg 错误表）===")
    jpeg_procs = []
    for a, ls in procs:
        body = "\n".join(ls)
        if any(c in body for c in JPEG_CONSTS) or "off_1006A320" in body:
            jpeg_procs.append(a)
    jpeg_procs.sort()
    print("  命中 proc 数:", len(jpeg_procs))
    if jpeg_procs:
        print("  最小地址: 0x%08X" % jpeg_procs[0])
        print("  最大地址: 0x%08X" % jpeg_procs[-1])
        # 按 64KB 分桶
        from collections import Counter
        c = Counter(a >> 16 for a in jpeg_procs)
        for k in sorted(c):
            print("    0x%05X000: %d" % (k, c[k]))


if __name__ == "__main__":
    main()
