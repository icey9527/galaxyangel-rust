"""归一化证据标签（wa7 发现的 P1 问题）。

★ 问题：8 种写法并存，导致自动审计无法可靠统计。

  [ASM-VERIFIED]        3748   ← 标准
  [PSEUDO-ONLY]          672   ← 标准
  [PSEUDO-VERIFIED]      430   ← ★ 语义含混（伪C"验证"过？）
  [PSEUDO]               209   ← 短名
  [ASM]                   40   ← 短名
  [ASM-INSIGHT]            1   ← 独创
  [ASM-ONLY]               1   ← 独创
  [ASM-PSEUDO-VERIFIED]    1   ← 独创

★ 归一化规则（只做无损映射，不改变语义强度）：

  [ASM]                   → [ASM-VERIFIED]
  [ASM-ONLY]              → [ASM-VERIFIED]
  [ASM-INSIGHT]           → [ASM-VERIFIED]
  [ASM-PSEUDO-VERIFIED]   → [ASM-VERIFIED]      （有 asm 就按 asm 算）
  [PSEUDO]                → [PSEUDO-ONLY]
  [PSEUDO-VERIFIED]       → [PSEUDO-ONLY]       ★ 这是降级：见下

★ 关于 [PSEUDO-VERIFIED] 的说明：

  这个标签本身就是有问题的 —— 台账 B70 铁律：**伪 C 有算术失真和控制流遗漏，
  不可能"验证"任何东西**。

  所以 [PSEUDO-VERIFIED] 要么是
    (a) 「用伪C看过了」（= [PSEUDO-ONLY]，没有额外保证）
    (b) 「伪C + asm 都核过」（= [ASM-VERIFIED]）

  无法从文本判断是哪一种，**保守降级为 [PSEUDO-ONLY]**，
  并在文件里加一行说明，避免高估证据等级。

★ 同时统计：哪些文件需要人工复核（[PSEUDO-VERIFIED] 集中的文件）
"""
import re
from collections import Counter
from pathlib import Path

OUT = Path(r"D:\ga_remake\docs\re_map\02-batches\out")

MAP = {
    "ASM": "ASM-VERIFIED",
    "ASM-ONLY": "ASM-VERIFIED",
    "ASM-INSIGHT": "ASM-VERIFIED",
    "ASM-PSEUDO-VERIFIED": "ASM-VERIFIED",
    "PSEUDO": "PSEUDO-ONLY",
    "PSEUDO-VERIFIED": "PSEUDO-ONLY",
}

TAG = re.compile(r"\[([A-Z0-9_\- ]{3,40})\]")

NOTE = (
    "\n> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` "
    "已统一为 `[PSEUDO-ONLY]`。\n"
    "> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，"
    "**不可能「验证」任何结论**。\n"
    "> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，"
    "保守降级以免高估证据等级。\n"
)


def main():
    before = Counter()
    after = Counter()
    changed_files = []

    for f in sorted(OUT.glob("*.md")):
        txt = f.read_text(encoding="utf-8", errors="replace")
        n_change = 0

        def repl(m):
            nonlocal n_change
            tag = m.group(1)
            if "ASM" not in tag and "PSEUDO" not in tag:
                return m.group(0)
            before[tag] += 1
            new = MAP.get(tag)
            if new:
                if new != tag:
                    n_change += 1
                after[new] += 1
                return "[%s]" % new
            after[tag] += 1
            return m.group(0)

        new_txt = TAG.sub(repl, txt)

        if n_change:
            # 在文件头（第一个 # 标题之后）插入说明
            if "标签归一化说明" not in new_txt:
                lines = new_txt.split("\n")
                ins = 1
                for i, ln in enumerate(lines):
                    if ln.startswith("#"):
                        ins = i + 1
                        break
                lines.insert(ins, NOTE)
                new_txt = "\n".join(lines)
            f.write_text(new_txt, encoding="utf-8")
            changed_files.append((f.name, n_change))

    print("=== 归一化前 ===")
    for k, v in before.most_common():
        print("  [%s] %d" % (k, v))
    print()
    print("=== 归一化后 ===")
    for k, v in after.most_common():
        print("  [%s] %d" % (k, v))
    print()
    print("修改的文件: %d 份" % len(changed_files))
    tot = 0
    for name, n in changed_files:
        print("  %-52s %d 处" % (name, n))
        tot += n
    print("合计替换: %d 处" % tot)

    # 最终证据分布
    asm = sum(v for k, v in after.items() if "ASM" in k)
    ps = sum(v for k, v in after.items() if "PSEUDO" in k)
    print()
    print("=== 最终证据等级分布 ===")
    print("  有 asm 依据: %d (%.1f%%)" % (asm, 100 * asm / (asm + ps)))
    print("  仅伪 C     : %d (%.1f%%)" % (ps, 100 * ps / (asm + ps)))


if __name__ == "__main__":
    main()
