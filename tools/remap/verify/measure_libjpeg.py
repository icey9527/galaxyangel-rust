"""定位 IJG libjpeg 在 Iks2DGrp 中的覆盖范围。

铁证（已在汇编中核实，行号见下）：
  · jerror.c 消息表 off_62112BF0（asm 行 243534+），含
    "Bogus message code %d" / "ALIGN_TYPE is wrong, please fix" /
    "MAX_ALLOC_CHUNK is wrong, please fix" / "Wrong JPEG library version: ..."
  · jmarker.c trace 串 "JFIF APP0 marker..." / "Adobe APP14 marker..."

方法：
  1. 找所有引用 off_62112BF0（错误消息表）的函数
  2. 找所有引用 libjpeg trace 字符串的函数
  3. 用调用图扩散：libjpeg 是编译成独立 .obj 链进来的，函数间互相调用密集
"""
import json
import re
import struct
from collections import Counter
from pathlib import Path

import pefile

R = Path(r"D:\ga_remake")
ASM = R / "reverse" / "ida_asm" / "Iks2DGrp.dll.asm"
PE = Path(r"D:\ga\Iks2DGrp.dll")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

PROC = re.compile(r"^([\w?$@.]+)\s+proc near", re.M)

# libjpeg 的特征字符串（jerror.c / jmarker.c / jdmarker.c 独有）
JPEG_STRS = [
    "Bogus message code",
    "ALIGN_TYPE is wrong",
    "MAX_ALLOC_CHUNK is wrong",
    "Wrong JPEG library version",
    "JFIF APP0 marker",
    "Adobe APP14 marker",
    "Invalid progressive parameters",
    "Corrupt JPEG data",
    "Premature end of JPEG file",
    "Unsupported color conversion",
    "Bogus DQT index",
    "Bogus DHT index",
    "Huffman table 0x%02x was not defined",
    "Not a JPEG file: starts with 0x%02x 0x%02x",
]


def main():
    text = ASM.read_text(encoding="utf-8", errors="replace")
    procs = [(m.group(1), m.start()) for m in PROC.finditer(text)]
    print("proc 数:", len(procs))

    # 找 libjpeg 字符串所在的数据标签名
    labels = set(re.findall(r"^(a\w+)\s+db\s+'", text, re.M))
    jpeg_labels = set()
    for m in re.finditer(r"^(a\w+)\s+db\s+'([^']*)'", text, re.M):
        lab, s = m.group(1), m.group(2)
        if any(k in s for k in JPEG_STRS):
            jpeg_labels.add(lab)
    print("libjpeg 字符串标签:", len(jpeg_labels))

    # 直接引用这些标签的 proc
    seed_procs = set()
    for i, (name, pos) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(text)
        body = text[pos:end]
        if any(lab in body for lab in jpeg_labels):
            seed_procs.add(name)
    print("直接引用 libjpeg 字符串的 proc:", len(seed_procs))

    # 错误消息表 off_62112BF0 的引用者
    msg_tbl_procs = set()
    for i, (name, pos) in enumerate(procs):
        end = procs[i + 1][1] if i + 1 < len(procs) else len(text)
        if "off_62112BF0" in text[pos:end]:
            msg_tbl_procs.add(name)
    print("引用 jpeg_std_error 消息表的 proc:", len(msg_tbl_procs))

    all_seed = seed_procs | msg_tbl_procs
    print("合计种子:", len(all_seed))

    # 与 master.json 对照
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    by_name = {}
    for f in m["modules"]["Iks2DGrp"]["functions"]:
        for k in ("old_name", "new_name"):
            if f.get(k):
                by_name[f[k]] = f

    eas, kinds = [], Counter()
    for n in all_seed:
        f = by_name.get(n)
        if f:
            eas.append(int(f["ea"], 16))
            kinds[f["kind"]] += 1

    print("\n对上 master.json:", len(eas), " kind:", dict(kinds))
    if eas:
        eas.sort()
        print("地址范围: 0x%08X .. 0x%08X" % (eas[0], eas[-1]))
        bk = Counter(a >> 12 for a in eas)
        print("4KB 桶（>=3）:")
        for b, n in sorted(bk.items()):
            if n >= 3:
                print("   0x%08X  %3d" % (b * 0x1000, n))

    out = R / "docs" / "re_map" / "00-raw_inventory" / "_libjpeg.json"
    out.write_text(json.dumps({"count": len(eas), "strings": len(jpeg_labels),
                               "eas": [hex(x) for x in sorted(eas)]},
                              ensure_ascii=False, indent=1), encoding="utf-8")
    print("\nwrote", out.name)


if __name__ == "__main__":
    main()
