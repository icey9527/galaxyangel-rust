#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
gen_cp932_table.py -- 生成 crates/codepage/src/cp932.bin（CP932 / Shift-JIS → Unicode 映射表）。

用法：
    python tools/gen_cp932_table.py

表结构（与 crates/codepage/src/lib.rs 的 decode_pair_cp932 严格对应）：
    60 前导字节 (0x81..=0x9F, 0xE0..=0xFC) × 188 尾字节 (0x40..=0x7E, 0x80..=0xFC)
    每槽 2 字节，小端 u16 码位；0 表示该槽无对应字符。
    总长 = 60 * 188 * 2 = 22560 字节。
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
OUT = REPO / "crates" / "codepage" / "src" / "cp932.bin"

LEADS = list(range(0x81, 0xA0)) + list(range(0xE0, 0xFD))
TRAILS = list(range(0x40, 0x7F)) + list(range(0x80, 0xFD))


def lead_index(lead: int) -> int:
    if 0x81 <= lead <= 0x9F:
        return lead - 0x81
    if 0xE0 <= lead <= 0xFC:
        return (0x9F - 0x81 + 1) + (lead - 0xE0)
    raise ValueError(f"invalid cp932 lead: {lead:#x}")


def trail_index(trail: int) -> int:
    if 0x40 <= trail <= 0x7E:
        return trail - 0x40
    if 0x80 <= trail <= 0xFC:
        return (0x7E - 0x40 + 1) + (trail - 0x80)
    raise ValueError(f"invalid cp932 trail: {trail:#x}")


def main() -> int:
    assert len(LEADS) == 60, len(LEADS)
    assert len(TRAILS) == 188, len(TRAILS)

    table = bytearray()
    mapped = 0
    for lead in LEADS:
        for trail in TRAILS:
            cp = 0
            try:
                s = bytes((lead, trail)).decode("cp932")
                if len(s) == 1 and ord(s) <= 0xFFFF:
                    cp = ord(s)
                    mapped += 1
            except UnicodeDecodeError:
                pass
            table += struct.pack("<H", cp)

    expected = 60 * 188 * 2
    if len(table) != expected:
        print(f"表长 {len(table)} != {expected}", file=sys.stderr)
        return 1

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(table)
    print(f"写出 {OUT.relative_to(REPO)}：{len(table)} 字节，有效码位 {mapped} 个")

    checks = {
        b"\x93\xfa": "日",
        b"\x96\x7b": "本",
        b"\x82\xa0": "あ",
        b"\x83\x41": "ア",
        b"\x81\x78": "』",
        b"\x81\x49": "！",
    }
    bad = 0
    for raw, want in checks.items():
        li = lead_index(raw[0])
        ti = trail_index(raw[1])
        at = (li * len(TRAILS) + ti) * 2
        cp = struct.unpack_from("<H", table, at)[0]
        ch = chr(cp) if cp else "<none>"
        if ch != want:
            print(f"自检失败 {raw.hex()} -> {ch}（期望 {want}）", file=sys.stderr)
            bad += 1
    if bad:
        return 1
    print(f"自检全部通过（{len(checks)} 项）")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
