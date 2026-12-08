"""精确定位 IJG libjpeg 函数：用 libjpeg 独有的数据表引用。

已验证的 libjpeg 数据表（在 .rdata，供 HUFF_DECODE / IDCT 使用）：
  · dword_621147A0  = jpeg_natural_order（zigzag，64×4 字节 int 表）
  · byte_62114960   = 变体 zigzag（byte 版）
  · off_62112BF0    = jpeg_std_error 的消息表（jerror.c，17 条）

分析方法：
  1. 在汇编里找所有引用上述表的指令
  2. 回溯到所在 proc
  3. 从这些 proc 出发，用「同 .text 区段 + 调用图邻接」扩散

libjpeg 编译进 DLL 后是连续的一大块代码，所以「地址簇」也是强信号。
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "Iks2DGrp.dll.asm"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

PROC = re.compile(r"^([\w?$@.]+)\s+proc near", re.M)
# 已验证的 libjpeg 数据表
JPEG_TABLES = ["dword_621147A0", "byte_62114960", "off_62112BF0"]
# libjpeg 的错误/追踪字符串
JPEG_STRS = [
    "Bogus message code", "ALIGN_TYPE is wrong", "MAX_ALLOC_CHUNK is wrong",
    "Wrong JPEG library version", "JFIF APP0 marker", "Adobe APP14 marker",
    "Invalid progressive parameters", "Corrupt JPEG data",
    "Premature end of JPEG file", "Unsupported color conversion",
    "Bogus DQT index", "Bogus DHT index", "Huffman table 0x%02x",
    "Not a JPEG file", "Bogus marker length", "Bogus input colorspace",
    "Sampling factors too large", "Invalid Ss parameter",
    "Invalid Se parameter", "Invalid Ah/Al parameter",
    "Bogus JPEG colorspace", "Unknown Adobe color transform code",
]


def main():
    text = ASM.read_text(encoding="utf-8", errors="replace")
    procs = [(m.group(1), m.start()) for m in PROC.finditer(text)]
    print("proc 数:", len(procs))

    # 找 libjpeg 字符串的数据标签
    jpeg_labels = set()
    for m in re.finditer(r"^(a\w+)\s+db\s+'([^']*)'", text, re.M):
        if any(k in m.group(2) for k in JPEG_STRS):
            jpeg_labels.add(m.group(1))
    print("libjpeg 字符串标签:", len(jpeg_labels))

    targets = set(JPEG_TABLES) | jpeg_labels
    hits = {}
    for i, (name, pos) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(text)
        body = text[pos:end]
        found = [t for t in targets if t in body]
        if found:
            hits[name] = found

    print("引用 libjpeg 表/字符串的 proc:", len(hits))

    # 转成 EA
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    by_name, by_ea = {}, {}
    for f in m["modules"]["Iks2DGrp"]["functions"]:
        by_ea[int(f["ea"], 16)] = f
        for k in ("old_name", "new_name"):
            if f.get(k):
                by_name[f[k]] = f

    seed_ea = set()
    for n in hits:
        f = by_name.get(n)
        if f:
            seed_ea.add(int(f["ea"], 16))
    print("种子 EA:", len(seed_ea))
    if seed_ea:
        print("  范围: 0x%08X .. 0x%08X" % (min(seed_ea), max(seed_ea)))

    # 调用图双向扩散
    from collections import defaultdict
    callees, callers = defaultdict(set), defaultdict(set)
    for ea, f in by_ea.items():
        for c in (f.get("callees") or []):
            try:
                t = int(str(c), 16) if not str(c).isdigit() else int(c)
            except (ValueError, TypeError):
                continue
            if t in by_ea:
                callees[ea].add(t)
                callers[t].add(ea)

    lib = set(seed_ea)
    for depth in range(4):
        nxt = set()
        for x in lib:
            nxt |= callees.get(x, set())
            nxt |= callers.get(x, set())
        nxt -= lib
        if not nxt:
            break
        # 只接受「地址相邻近」或「本身引用 libjpeg 表」的，防止扩散到业务
        nxt = {y for y in nxt
               if min(seed_ea, key=lambda s: abs(s - y)) and abs(y - min(seed_ea, key=lambda s: abs(s - y))) < 0x20000}
        if not nxt:
            break
        lib |= nxt
        print("  第 %d 层扩散: +%d (累计 %d)" % (depth + 1, len(nxt), len(lib)))

    kinds = Counter(by_ea[x]["kind"] for x in lib if x in by_ea)
    print("\nlibjpeg 候选:", len(lib), " kind:", dict(kinds))
    rng = sorted(lib)
    print("  范围: 0x%08X .. 0x%08X" % (rng[0], rng[-1]))
    bk = Counter(x >> 12 for x in rng)
    print("  4KB 桶（>=3）:")
    for b, n in sorted(bk.items()):
        if n >= 3:
            print("    0x%08X  %3d" % (b * 0x1000, n))

    out = R / "docs" / "re_map" / "00-raw_inventory" / "_libjpeg_final.json"
    out.write_text(json.dumps(
        {"count": len(lib), "seed_count": len(seed_ea),
         "eas": [hex(x) for x in sorted(lib)]},
        ensure_ascii=False, indent=1), encoding="utf-8")
    print("\nwrote", out.name)


if __name__ == "__main__":
    main()
