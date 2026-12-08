"""核查「库类虚表传播」规则是否因 ICF 合并而误伤。

背景：
  wa6 指出「vtable 指向 std 符号不代表 vtable 属于 std 类，ICF 把删除析构器
  合并到了同一地址」。我为破解鸡生蛋问题加的规则是：
  「若某虚表全部成员都满足 短小+无资源串+callee全库，则整表判库」。

  但 ICF 合并会让**一张业务虚表**也可能含库函数（或反之）。

检查方向：
  A. 被该规则判为 library 的函数里，有没有「有 MSVC 业务装饰名」的（强反证）
  B. 那些函数的虚表里，是否有其他大函数（>200B，说明是业务类）
  C. ICF 共享函数（被 >=3 表引用）的分类分布
"""
import json
import re
from collections import defaultdict, Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

BIZ = re.compile(r"^\?(?!\?\?|_|_imp_)([A-Za-z_]\w*)@([A-Za-z_]\w*)@")
CRTISH = re.compile(
    r"\?\?_[GE]|exception|type_info|ios_base|locale|__TI|__CTA|__purecall")


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    total_flag = 0
    for mod, mm in m["modules"].items():
        fs = mm["functions"]
        by_ea = {int(f["ea"], 16): f for f in fs}

        # 虚表成员分组
        vt = defaultdict(list)
        for f in fs:
            for v in (f.get("vtable") or []):
                vt[v.split("[")[0]].append(f)

        # 找出「全部成员短小+无资源串」且含 library 的虚表
        suspicious = []
        for vname, members in vt.items():
            if len(members) < 2:
                continue
            all_short = all((x.get("size") or 0) < 64 for x in members)
            no_res = all(not (x.get("string_refs") or []) for x in members)
            has_lib = any(x["kind"] == "library" for x in members)
            if all_short and no_res and has_lib:
                for x in members:
                    if x["kind"] == "library":
                        suspicious.append((vname, x, members))

        # A. 这些 library 里有没有业务装饰名
        bad_a = [(v, x) for v, x, _ in suspicious
                 if BIZ.match(x.get("old_name") or "")
                 and not CRTISH.search(x.get("old_name") or "")]

        # B. 这些虚表里有没有大函数（业务类的强信号）
        bad_b = []
        for v, x, members in suspicious:
            big = [y for y in members if (y.get("size") or 0) >= 200]
            if big:
                bad_b.append((v, x, big[0]))

        print("=" * 70)
        print("### %-10s 可疑虚表 %d 张，涉及 library 成员 %d 个"
              % (mod, len({v for v, _, _ in suspicious}), len(suspicious)))
        print("  A. 有业务装饰名却判库 : %d" % len(bad_a))
        for v, x in bad_a[:4]:
            print("     %-16s 0x%s %4dB %s" % (
                v, x["ea"], x["size"], (x.get("old_name") or "")[:40]))
        print("  B. 同表含 >200B 大函数 : %d" % len(bad_b))
        for v, x, big in bad_b[:4]:
            print("     %-16s 该库函数 0x%s，同表大函数 0x%s %dB" % (
                v, x["ea"], big["ea"], big["size"]))
        total_flag += len(bad_a) + len(bad_b)

    # C. ICF 共享函数分类
    print("\n" + "=" * 70)
    print("### ICF 共享函数（被 >=3 张虚表引用）分类分布")
    for mod, mm in m["modules"].items():
        fs = mm["modules"] if False else mm["functions"]
        vtref = defaultdict(set)
        for f in fs:
            for v in (f.get("vtable") or []):
                vtref[int(f["ea"], 16)].add(v.split("[")[0])
        multi = {ea: v for ea, v in vtref.items() if len(v) >= 3}
        if not multi:
            continue
        c = Counter()
        for f in fs:
            ea = int(f["ea"], 16)
            if ea in multi:
                c[f["kind"]] += 1
        print("  %-10s %d 个 → %s" % (mod, len(multi), dict(c)))

    print("\n" + "=" * 70)
    print("合计需要人工复核:", total_flag)


if __name__ == "__main__":
    main()
