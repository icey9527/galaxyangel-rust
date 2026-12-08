"""为模块标记「函数体是 CRT EH 骨架」的函数（收窄版）。

★ 第一版判据过宽，实测误伤严重：
  · Iks2DGrp 标记 131 个，其中 67 个是 business
  · IksSnd 标记 43 个，其中 41 个是 business
  · 典型误伤：0x62082020（3926 B）、0x620E7B30（渲染排序 introsort 733 B）
  这些都是**业务函数用了 try/catch**，`call __EH_prolog` 在 VC6 业务代码里极常见。

★ 收窄原则：只认 **CRT 独有**、业务代码几乎不可能自己写的特征：
  A. `push offset __except_handler3`  —— 只有 CRT 的 EXCEPTION_REGISTRATION 才这么装
  B. `push offset __except_handler4`
  C. `CDX` 类 stdio/堆内部符号（`___sbh_`、`_lock_file`、`_fwrite` 直接实现）
  D. 体内同时出现 `CPPEH_RECORD` **且** 函数极短（< 64 B，纯 EH 包装）

排除：
  · 有非 CRT 类装饰名 → 业务
  · 引用游戏资源串 → 业务
  · 函数体 > 300 B 且无 A/B → 很可能是业务带 try/catch
"""
import json
import re
from pathlib import Path

R = Path(r"D:\ga_remake")
ASM_DIR = R / "reverse" / "ida_asm"
OUT = R / "docs" / "re_map" / "00-raw_inventory" / "_eh_skeleton.json"

# A/B：CRT 独有的 SEH 安装方式
HARD = [
    "push    offset __except_handler3",
    "push    offset __except_handler4",
]
# C：CRT 内部符号
CRT_INNER = re.compile(
    r"___sbh_|_lock_file|_unlock_file|__CRT_INIT|_DllMain@12"
    r"|__get_imagebase|_ld12tod|_ld12tof|_atoldbl|_atoflt|flsall"
    r"|__setmbcp|_setlocale|_cfltcvt_init|__strgtold12|_setdefaultprecision"
)

CRT_CLASS = re.compile(
    r"exception|logic_error|length_error|out_of_range|runtime_error"
    r"|type_info|bad_alloc|bad_cast|locale|_Lockit|_Locinfo|_Tree"
    r"|basic_string|CatchGuardHandler|TranslatorGuardHandler"
)
RES = re.compile(
    r"a[A-Z]\w*(Bmp|Png|Wav|Ogg|Pak|Rat|Scn|Tbl|Dat|T32|Tbm|Prm|Mem|Idx|Ipf)\b")


def split_procs(txt):
    procs, cur = [], None
    for ln in txt.splitlines():
        m = re.match(r"^(sub_[0-9A-Fa-f]{8})\s+proc near", ln)
        if m:
            if cur:
                procs.append(cur)
            cur = [int(m.group(1)[4:], 16), [ln]]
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
    result = {}
    for asm in sorted(ASM_DIR.glob("*.asm")):
        mod = asm.stem.replace(".dll", "")
        if mod.endswith(".exe"):
            mod = mod[:-4]
        txt = asm.read_text(encoding="utf-8", errors="replace")
        procs = split_procs(txt)
        marked = []
        for ea, lines in procs:
            body = "\n".join(lines)
            nm = ""
            h = re.search(r";\s*(\?\S+)", lines[0])
            if h:
                nm = h.group(1)

            hit = False
            # A/B：CRT 独有 SEH
            if any(mk in body for mk in HARD):
                hit = True
            # C：CRT 内部符号
            elif CRT_INNER.search(body):
                hit = True
            # D：CPPEH_RECORD + 极短（纯 EH 包装）
            elif "CPPEH_RECORD ptr" in body and len(lines) < 24:
                hit = True

            if not hit:
                continue
            # 排除业务
            if nm and not CRT_CLASS.search(nm):
                continue
            if RES.search(body):
                continue
            # 排除长函数（业务 try/catch）
            if len(lines) >= 60 and not any(mk in body for mk in HARD):
                continue
            # ★★ 关键：看**调用者是谁**
            #   实测误伤：0x6208F1C0 有 __except_handler3 骨架，
            #   但 CODE XREF 是 `CGMan::CopyGObj(void *,int)` / `CGMan::Show(void *,int)`
            #   → 是**业务函数用了 SEH（__try/__except）**，不是 CRT
            #   对比正例：0x620A150D 的 XREF 是 `_GetRangeOfTrysToCheck(_s_FuncInfo...)`
            #   → 下划线开头的 CRT 内部名
            #
            #   ★ 判据用「IDA 反美化后的名字形态」：
            #     业务函数 → `Class::Method(...)`（含 `::`）
            #     CRT 函数 → `_CrtName(...)`（下划线开头，无 `::`）
            refs = " ".join(lines[1:8])
            # 提取 XREF 里的被调用者名
            xr = re.findall(r";\s*([A-Za-z_?][\w:?@~<>,\s\*&\[\]]*?)\(", refs)
            biz_like = [x for x in xr
                        if "::" in x and not CRT_CLASS.search(x)]
            if biz_like:
                continue
            marked.append(ea)

        result[mod] = marked
        print("%-12s proc=%4d  标记=%d" % (mod, len(procs), len(marked)))

    OUT.write_text(json.dumps(result, indent=1), encoding="utf-8")
    print("\n合计:", sum(len(v) for v in result.values()))


if __name__ == "__main__":
    main()
