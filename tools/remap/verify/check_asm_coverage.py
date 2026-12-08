"""核实 asm 覆盖率（修正版）。

★ 我第一次的检测有 bug：用 `\\b([0-9A-Fa-f]{8})\\b` 匹配，
  但 asm 里的地址写成 `sub_100013F0` 这种**标签形式**，
  下划线是 word character，`\\b` 在 `sub_` 后面不成立 → 大部分漏检。

  这正是 wa1 说的「我修了自己正则的 \\b 错误」同一个坑。

正确做法：同时匹配三种形式
  · `sub_XXXXXXXX`（无名函数）
  · `loc_XXXXXXXX`
  · `off_XXXXXXXX` / `dword_XXXXXXXX` / `byte_XXXXXXXX` / `flt_XXXXXXXX`
  · `?Name@@... `（具名函数，需从符号表推地址）
  · `0xXXXXXXXX:`（某些导出格式）
  · `XXXXXXXX ` 行首裸地址
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
ASM_DIR = R / "reverse" / "ida_asm"

FILES = {
    "Iks3DGrp": "Iks3DGrp.dll.asm",
    "Iks2DGrp": "Iks2DGrp.dll.asm",
    "IksBase": "IksBase.dll.asm",
    "IksApp": "IksApp.dll.asm",
    "IksSnd": "IksSnd.dll.asm",
    "GA_chs_window": "GA_chs_window.exe.asm",
}

# 覆盖所有 IDA 标签前缀
LABEL_RE = re.compile(
    r"(?:sub|loc|off|dword|word|byte|flt|dbl|unk|asc|stru|qword)_([0-9A-F]{8})")
PROC_RE = re.compile(r"(?m)^([0-9A-F]{8})\s")


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    for mod, fname in FILES.items():
        path = ASM_DIR / fname
        if not path.exists():
            print("%-10s ★ 文件不存在: %s" % (mod, fname))
            continue
        txt = path.read_text(encoding="utf-8", errors="replace")

        present = {int(x, 16) for x in LABEL_RE.findall(txt)}
        present |= {int(x, 16) for x in PROC_RE.findall(txt)}
        # 具名 proc：`?Name@@... proc near`，其地址需从 `; ... at XXXXXXXX` 或
        # 前一行 `; ---- ... ` 推。这里退一步：把 asm 里所有 8 位 hex 也算上，
        # 但用 label 边界避免误吞长串。
        present |= {int(x, 16) for x in
                    re.findall(r"(?<![0-9A-Fa-f])([0-9A-F]{8})(?![0-9A-Fa-f])", txt)}

        funcs = m["modules"][mod]["functions"]
        eas = [int(f["ea"], 16) for f in funcs]
        missing = [e for e in eas if e not in present]

        biz = [f for f in funcs if f["kind"] == "business"]
        biz_missing = [f for f in biz if int(f["ea"], 16) not in present]

        print("=" * 64)
        print("%-10s 函数 %5d   asm 缺失 %5d (%.1f%%)" % (
            mod, len(eas), len(missing), 100 * len(missing) / max(1, len(eas))))
        print("           业务 %5d   其中缺失 %5d (%.1f%%)" % (
            len(biz), len(biz_missing),
            100 * len(biz_missing) / max(1, len(biz))))

        if biz_missing:
            # 看缺失的是不是"无名函数"
            named = [f for f in biz_missing if (f.get("old_name") or "").startswith("?")]
            print("            缺失里具名函数: %d / %d" % (len(named), len(biz_missing)))
            for f in biz_missing[:3]:
                print("              0x%s %4dB %s" % (
                    f["ea"], f.get("size") or 0,
                    (f.get("old_name") or "")[:40]))


if __name__ == "__main__":
    main()
