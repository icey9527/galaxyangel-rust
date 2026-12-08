"""反向审计：找出被判为 library 但可能是业务函数的条目。

动机（结论 B12）：误判为 library 比漏剔更危险 —— 函数会从队列里彻底消失，
永远不会被建档，而统计上看起来「业务量下降了」像是好事。

已发现的实例：
  CDS_SetVolumeByMode (0x62044640) 只调临界区+Interlocked → 被判 CRT
  → Bug #6 的核心函数从未进入队列

检测信号（任一命中就报）：
  1. MSVC 装饰名（?Method@Class@@）—— 铁定是业务代码
  2. 引用游戏资源字符串（.pct/.bmp/.wav/ADV_ 等）
  3. 被多个 business 函数调用
  4. 有虚表槽位但被判 library
  5. 带业务语义的导出名
"""
import json
import re
from collections import Counter
from pathlib import Path

R = Path(r"D:\ga_remake")
MASTER = R / "docs" / "re_map" / "00-raw_inventory" / "functions.master.json"

# 游戏资源字符串特征
RES_RE = re.compile(
    r"\.(pct|bmp|dds|wav|pcm|ogg|tga|png|jpg|x|pak|ipf|dat|scr|gan|tsk)\b"
    r"|ADV_|SENCE|GAP0|GAS0|GAS1|TAN |T32 |TBM |PRM |RAT ",
    re.I)

DECO_RE = re.compile(r"^\?(?!\?|_|_imp_)([A-Za-z_]\w*)@([A-Za-z_]\w*)@")
CTOR_RE = re.compile(r"^\?\?[0-9]([A-Za-z_]\w*)@")


def main():
    m = json.loads(MASTER.read_text(encoding="utf-8"))

    for mod, mm in m["modules"].items():
        funcs = mm["functions"]
        by_ea = {}
        for f in funcs:
            try:
                by_ea[int(str(f["ea"]), 16)] = f
            except (ValueError, TypeError):
                pass

        libs = [f for f in funcs if f["kind"] == "library"]
        biz_eas = {int(str(f["ea"]), 16) for f in funcs if f["kind"] == "business"}

        suspects = {}
        for f in libs:
            ea = int(str(f["ea"]), 16)
            nm = f.get("name") or f.get("old_name") or ""
            reasons = []

            # 1) MSVC 装饰名
            if DECO_RE.match(nm) or CTOR_RE.match(nm):
                reasons.append("MSVC装饰名")

            # 2) 引用资源字符串
            for s in (f.get("string_refs") or []):
                if RES_RE.search(s):
                    reasons.append("资源串:" + s[:24])
                    break

            # 3) 被 business 调用
            n_biz_callers = sum(1 for c in (f.get("callers") or [])
                                if int(str(c), 16) in biz_eas)
            if n_biz_callers >= 2:
                reasons.append("被%d个业务函数调用" % n_biz_callers)

            # 4) 有虚表槽位
            vt = f.get("vtable") or []
            if vt:
                reasons.append("虚表槽:" + str(vt[0]))

            # 5) 导出名
            if f.get("export_name"):
                reasons.append("导出")

            if reasons:
                suspects[ea] = (f, reasons)

        print("\n" + "=" * 70)
        print("### %s  library=%d  可疑=%d" %
              (mod, len(libs), len(suspects)))

        if not suspects:
            print("  （无）")
            continue

        # 按信号分类统计
        cnt = Counter()
        for ea, (f, rs) in suspects.items():
            for r in rs:
                cnt[r.split(":")[0].split("个")[0]] += 1
        print("  按信号:", dict(cnt.most_common(6)))

        # 列出最可疑的（信号多的排前）
        ranked = sorted(suspects.items(), key=lambda kv: -len(kv[1][1]))
        print("  最可疑的 12 个:")
        for ea, (f, rs) in ranked[:12]:
            nm = (f.get("name") or f.get("old_name") or "")[:34]
            print("    0x%08X %5dB  %-34s  %s" %
                  (ea, f.get("size") or 0, nm, "; ".join(rs)[:56]))


if __name__ == "__main__":
    main()
