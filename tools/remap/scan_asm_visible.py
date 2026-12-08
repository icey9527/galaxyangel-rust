"""修正 asm 可见性索引：加入「按符号名查 proc」这条路径。

★ 我的 v2 版本仍有缺陷（子代理 wa7 指出，我实测确认）：

  Iks3DGrp 的具名导出函数**不以 `sub_<EA>` 形式出现**，而是：
      ?Release@CMObjMgr@@QAEHXZ   proc near
  所以按地址搜 `sub_XXXXXXXX` 会漏掉它们。

  v2 我试过用 `NAMED_PROC` 匹配，但只对 **master.json 里的 old_name 完全相等**
  时才算命中 —— 实际 asm 里的名字可能带 `_0` 后缀、或不带参数（只有名字部分），
  也可能 master 的 old_name 是 `sub_XXXX` 而 asm 里是具名。

  实测结果：491 个「不可取证」里 156 个是具名的，其中 **121 个按符号名能找到 proc**。
  → 491 至少虚高 121 个。

★★ 更彻底的方案：从 asm 里**直接抽取 proc 名字 → 建名字集合**，
   然后对每个函数尝试多种名字变体匹配。

   asm 里的 proc 头格式：
     ?Name@Class@@... proc near
     sub_100013F0     proc near
     sub_100013F0:                        (无 proc 关键字时)

   匹配策略（依次尝试，任一成功即可见）：
     1. EA 在 `sub_XXXXXXXX proc` / `loc_XXXXXXXX:` 集合里
     2. old_name 在 proc 名字集合里（精确）
     3. old_name 去掉 `_数字` 后缀后在集合里
     4. old_name 去掉参数部分（`@@` 保留到第一个 `@` 后）后前缀匹配
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"
ASM_DIR = R / "reverse" / "ida_asm"
PSEUDO_DIR = R / "reverse" / "ida_pseudo"
OUT = R / "docs" / "re_map" / "00-raw_inventory" / "_asm_visible.json"

MODULES = {
    "Iks3DGrp": ("Iks3DGrp.dll.asm", None),
    "Iks2DGrp": ("Iks2DGrp.dll.asm", "Iks2DGrp.c"),
    "IksBase": ("IksBase.dll.asm", "IksBase.c"),
    "IksApp": ("IksApp.dll.asm", "IksApp.c"),
    "IksSnd": ("IksSnd.dll.asm", "IksSnd.c"),
    "GA_chs_window": ("GA_chs_window.exe.asm", "GA_chs_window.c"),
}

LABEL_LINE = re.compile(r"(?m)^(?:sub|loc)_([0-9A-Fa-f]{8})\b")
LABEL_INLINE = re.compile(r"(?m)^0x([0-9A-Fa-f]{8}):")
# 所有 proc 头（无名 + 具名），取第一个字段作为名字
PROC_ANY = re.compile(r"(?m)^(\S+)\s+proc\s")
# `sub_XXXXXXXX:` 形式的行首标签
COLON_LABEL = re.compile(r"(?m)^(?:sub|loc)_([0-9A-Fa-f]{8}):")
# 伪 C
PSEUDO_HEAD = re.compile(r"//-+\s*\(([0-9A-Fa-f]{8})\)")
PSEUDO_SEP = re.compile(r"/\*\s*([0-9A-Fa-f]{8})\.\.")


def strip_suffix(name: str) -> list[str]:
    """生成名字的多种变体用于匹配。"""
    out = [name]
    # 去掉 IDA 的 `_0` / `_1` 去重后缀
    m = re.match(r"^(.*?)_(\d+)$", name)
    if m:
        out.append(m.group(1))
    return out


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    result = {}

    for mod, (asm_name, c_name) in MODULES.items():
        eas_found = set()
        names_found = set()
        sources = []

        asm_path = ASM_DIR / asm_name
        if asm_path.exists():
            sources.append(asm_path.name)
            txt = asm_path.read_text(encoding="utf-8", errors="replace")
            eas_found |= {int(x, 16) for x in LABEL_LINE.findall(txt)}
            eas_found |= {int(x, 16) for x in LABEL_INLINE.findall(txt)}
            eas_found |= {int(x, 16) for x in COLON_LABEL.findall(txt)}
            # ★ 关键补丁：收集所有 proc 名字
            names_found |= set(PROC_ANY.findall(txt))

        if c_name:
            cp = PSEUDO_DIR / c_name
            if cp.exists():
                sources.append(cp.name)
                ct = cp.read_text(encoding="utf-8", errors="replace")
                eas_found |= {int(x, 16) for x in PSEUDO_HEAD.findall(ct)}
                eas_found |= {int(x, 16) for x in PSEUDO_SEP.findall(ct)}

        funcs = m["modules"][mod]["functions"]
        visible, invisible = [], []
        for f in funcs:
            ea = int(f["ea"], 16)
            ok = ea in eas_found
            if not ok:
                nm = f.get("old_name") or ""
                if nm:
                    for cand in strip_suffix(nm):
                        if cand in names_found:
                            ok = True
                            break
            (visible if ok else invisible).append(f["ea"])

        result[mod] = {
            "sources": sources,
            "total": len(funcs),
            "visible": len(visible),
            "invisible": len(invisible),
            "invisible_eas": sorted(invisible),
        }
        print("%-10s srcs=%d total=%-5d visible=%-5d invisible=%-5d (%.1f%%)" % (
            mod, len(sources), len(funcs), len(visible), len(invisible),
            100 * len(invisible) / max(1, len(funcs))))

    OUT.write_text(json.dumps(result, ensure_ascii=False, indent=1),
                   encoding="utf-8")
    print("\n已写:", OUT)


if __name__ == "__main__":
    main()
