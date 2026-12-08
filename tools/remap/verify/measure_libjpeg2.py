"""用 libjpeg 的 jpeg_decompress_struct 结构偏移特征定位其函数。

为什么不用字符串引用：libjpeg 通过 cinfo->err->error_exit / 
cinfo->dct->... 等**函数指针**调用，静态字符串引用只有 2 处。
但结构体字段偏移是硬编码的，非常稳定。

libjpeg 6b / Jpeg-6b 的 jpeg_decompress_struct 关键偏移：
  0x04 image_width      0x08 image_height
  0x14 num_components   0x18 jpeg_color_space
  0x1C out_color_space  0x20 scale_num/scale_denom
  0x28 output_width     0x2C output_height
  0x30 out_color_components  0x34 output_components
  0x40 output_scanline
  jpeg_error_mgr: msg_code @ +0x14, num_warnings @ +0x10

以及 ZigZag 表（经典 libjpeg 常量）、位缓冲常数。
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
PSEUDO = R / "reverse" / "ida_pseudo" / "Iks2DGrp.c"
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

MARK = re.compile(r"/\*\s*([0-9A-Fa-f]{8})\.\.([0-9A-Fa-f]{8})\s+(\d+)\s*B\s*\*/")

# libjpeg 独有的宏展开特征（伪 C 里可辨）
# jpeg_idct_islow / HUFF_DECODE / fill_bit_buffer 等
SIGS = [
    (r"msg_code", 2),               # jerror.c: err->msg_code = N
    (r"error_exit", 1),             # cinfo->err->error_exit
    (r"\bget_bits\b|\bGET_BITS\b", 1),
    (r"HUFF_EXTEND|HUFF_DECODE", 1),
    (r"jpeg_natural_order|zigzag|ZigZag", 1),
    (r"\bDCTSIZE\b|DCT_scaled_size|dctsize", 1),
    (r"coef_bits|coef->", 1),
    (r"HUFF_DC|HUFF_AC|dc_L|ac_L", 1),
    (r"0xFFFFF", 1),                # jpeg_make_d_derived_tbl 的 maxcode 哨兵
    (r"input_buf|next_input_byte|bytes_in_buffer", 1),
]


def main():
    text = PSEUDO.read_text(encoding="utf-8", errors="replace")
    marks = [(int(m.group(1), 16), int(m.group(3)), m.start())
             for m in MARK.finditer(text)]
    print("伪 C 函数数:", len(marks))

    hits = {}
    for i, (ea, size, pos) in enumerate(marks):
        end = marks[i + 1][2] if i + 1 < len(marks) else len(text)
        body = text[pos:end]
        score = 0
        why = []
        for pat, w in SIGS:
            if re.search(pat, body):
                score += w
                why.append(pat.split("|")[0].replace("\\b", ""))
        if score >= 2:
            hits[ea] = (score, size, why)

    print("libjpeg 特征命中:", len(hits))
    if not hits:
        return

    m = json.loads(MASTER.read_text(encoding="utf-8"))
    by_ea = {int(f["ea"], 16): f for f in m["modules"]["Iks2DGrp"]["functions"]}
    kinds, doms = Counter(), Counter()
    for ea in hits:
        f = by_ea.get(ea)
        if f:
            kinds[f["kind"]] += 1
            doms[f.get("func_domain")] += 1
    print("  kind:", dict(kinds))
    print("  domain:", dict(doms))

    rng = sorted(hits)
    print("\n地址范围: 0x%08X .. 0x%08X" % (rng[0], rng[-1]))
    bk = Counter(a >> 12 for a in rng)
    print("4KB 桶（>=3）:")
    for b, n in sorted(bk.items()):
        if n >= 3:
            print("   0x%08X  %3d" % (b * 0x1000, n))

    print("\n=== 高分样本 ===")
    for ea in sorted(hits, key=lambda x: -hits[x][0])[:8]:
        print("  0x%08X  分=%d  大小=%dB  依据=%s" %
              (ea, hits[ea][0], hits[ea][1], ",".join(hits[ea][2][:4])))

    out = R / "docs" / "re_map" / "00-raw_inventory" / "_libjpeg_struct.json"
    out.write_text(json.dumps({"count": len(hits),
                               "eas": [hex(x) for x in sorted(hits)]},
                              ensure_ascii=False, indent=1), encoding="utf-8")
    print("\nwrote", out.name)


if __name__ == "__main__":
    main()
