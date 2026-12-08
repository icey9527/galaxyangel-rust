"""规则一致性总检查：确认各条规则的优先级没有互相覆盖出错误结果。

检查项：
  A. FLIRT 说库、却判 business 的（只允许 Q4 兜底保留）
  B. FLIRT 说业务、却判 library 的（只允许确定性指纹）
  C. 有 MSVC 业务装饰名、却判 library 的
  D. 有 CRT 特征名、却判 business 的
  E. 极短(<8B) 但判 business 的（可能是漏判 thunk）
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

CRT_NAME = re.compile(
    r"__purecall|__RTC_|__sbh|__get_imagebase|_ld12to|_atoldbl|_fltused"
    r"|CatchGuardHandler|TranslatorGuardHandler|\?\?0exception@|\?what@exception@"
    r"|\?\?0logic_error@|\?\?0out_of_range@|\?\?0length_error@"
    r"|ios_base|basic_ios|stdiobuf|strstreambuf|_Lockit|_Locinfo"
    r"|_nh_malloc|_heap_init|_cfltcvt|_setdefaultprecision"
    # ★ 库命名空间（实测 3 个误报都是这些）
    r"|Concurrency@@|details@Concurrency|VirtualProcessor|ResourceManager"
    r"|InternalContextBase|type_info|@locale@|@std@@")

BIZ_NAME = re.compile(r"^\?(?!\?\?|_|_imp_)([A-Za-z_]\w*)@([A-Za-z_]\w*)@")


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))
    problems = []

    for mod, mm in m["modules"].items():
        fs = mm["functions"]

        A = [f for f in fs if f["kind"] == "business" and f.get("is_lib_ida")]
        B = [f for f in fs if f["kind"] == "library" and f.get("is_lib_ida") is False]
        C = [f for f in fs if f["kind"] == "library"
             and BIZ_NAME.match(f.get("old_name") or "")
             and not CRT_NAME.search(f.get("old_name") or "")]
        D = [f for f in fs if f["kind"] == "business"
             and CRT_NAME.search(f.get("old_name") or "")]
        E = [f for f in fs if f["kind"] == "business" and (f.get("size") or 0) < 8]

        print("\n" + "=" * 66)
        print("### %-10s total=%d  business=%d  library=%d  thunk=%d" % (
            mod, len(fs),
            sum(1 for f in fs if f["kind"] == "business"),
            sum(1 for f in fs if f["kind"] == "library"),
            sum(1 for f in fs if f["kind"] == "thunk")))
        print("  A. FLIRT库却被判 business : %d" % len(A))
        print("  B. FLIRT业务却被判 library : %d" % len(B))
        print("  C. 业务装饰名被判 library  : %d" % len(C))
        print("  D. CRT名却被判 business    : %d" % len(D))
        print("  E. 极短(<8B) business      : %d" % len(E))

        for label, lst in (("A", A), ("B", B), ("C", C), ("D", D)):
            for f in lst[:3]:
                print("     [%s] 0x%s %4dB %s" % (
                    label, f["ea"], f.get("size") or 0,
                    (f.get("old_name") or "")[:46]))
                problems.append((label, mod, f["ea"]))

        if E:
            sizes = Counter(f.get("size") for f in E)
            print("     E 尺寸分布:", dict(sizes.most_common(4)))

    print("\n" + "=" * 66)
    print("需要人工复核的条目合计:", len(problems))
    c = Counter(p[0] for p in problems)
    print("按类型:", dict(c))


if __name__ == "__main__":
    main()
