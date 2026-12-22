#!/usr/bin/env python3
"""审计方向 ③ 的机械门禁：Rust 是否引入了**原版没有**的东西。

# 为什么有这个工具

2026-12-09 的 `list.txt` 事故：169 条差异单全部只问了一个方向 ——
「原版有，Rust 缺/错吗？」。没有人问「原版没有，Rust 多了吗？」
于是 `--sweep` 硬依赖 Xbox 版清单这件事**零命中**地活了很久。

技能 `iks-re-porting` 第 10 节写的是**方法论**；本脚本把它变成**可执行门禁**，
这样下次不是「记得查」，而是「不查就红」。

# 用法

    python tools/verify/check_third_direction.py            # 报告
    python tools/verify/check_third_direction.py --strict   # 有未登记项就退出 1

# 判定逻辑

扫描出的每一项，要么：
  * 在 `THIRD_DIRECTION_ALLOWLIST` 里（合法的工程差异，须写明理由），
  * 要么就是**未登记项**，`--strict` 下失败。

新增合法项时必须同时写理由 —— 这就是本次事故的教训：
「能用」不等于「对」，但**「知道为什么不同」才是对**。
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCAN_DIRS = ["apps", "crates"]
SKIP_PARTS = ("target", "tests", "examples", "benches")

# ---------------------------------------------------------------------------
# 合法差异白名单：每条都必须有「为什么这是允许的」
# ---------------------------------------------------------------------------
THIRD_DIRECTION_ALLOWLIST: dict[str, str] = {
    # --- 部署路径：原版等价物是注册表 / 安装目录，不是调试开关 ---
    "GA_DAT_DIR": "部署路径。原版等价物是安装目录；正式版必需，不可删。",
    "GA_SAVE_DIR": "存档目录覆盖。原版等价物是安装目录下 save\\；正式版必需。",
    # --- 良性工程增强 ---
    "fs::rename": (
        "存档原子写。原版是 .tmp + DeleteFileA（无原子性），Rust 用 rename 更强。"
        "见 S2B-2-018：这是**有意**的良性增强，不是偏差。"
    ),
    # --- 容器/排序实现在 Rust 侧必须不同 ---
    "BTreeMap": "为了输出可复现（原版用红黑树，语义等价）。",
}

# 调试开关：它们不属「原版没有」，属「必须隔离」——
# 一旦出现在非 debug_hooks 的文件里就该报。
DEBUG_ENV_PREFIX = "GA_"
DEBUG_ENV_NAMES = {
    "GA_SHOT_DIR",
    "GA_SHOT_EVERY",
    "GA_DUMP_WAV",
    "GA_DUMP_OUT",
    "GA_BTN_DEBUG",
    "GA_GFX_TRACE",
    "GA_LIST",
    # docs/239：仅自动化 smoke，让 `--slg-preview` 复用既有 auto=confirm 跑到 GameOver；
    # 只在 debug-tools 的 debug/slg.rs run_preview 读取，默认 auto=none 等待真实玩家输入；
    # 不写进用户帮助，不是玩法开关。
    "GA_PREVIEW_AUTO_CONFIRM",
}

# 不是环境变量的 GA_*：`GA_` 只是巧合前缀。
# `GA_SYSSOUND` 是 `gadat000.pak+ga_syssnd.idx` 里的 **tbl 段名**，
# 出现在字符串常量里，不是 `env::var` 的参数。
# 不排除它，方向 ③ 会永远报一条假阳性 —— 假阳性会把真问题淹掉。
NOT_ENV_NAMES = {
    "GA_SYSSOUND",  # ga_syssnd.idx 的段名
}

PATTERNS = {
    "外部文件读取": re.compile(r"\b(fs::read|File::open|read_to_string|read_dir)\b"),
    "环境变量": re.compile(r"\benv::var(?:_os)?\b"),
    "兜底/容错": re.compile(r"\b(unwrap_or|clamp|saturating_|retry|timeout|fallback)\b"),
    "增强/并发": re.compile(r"\b(rename|atomic|preload|rayon::|thread::spawn)\b"),
}

GA_RE = re.compile(r"\bGA_[A-Z0-9_]+\b")


def iter_rs_files():
    for d in SCAN_DIRS:
        base = ROOT / d
        if not base.is_dir():
            continue
        for p in base.rglob("*.rs"):
            if any(part in SKIP_PARTS for part in p.parts):
                continue
            yield p


def rel(p: Path) -> str:
    try:
        return str(p.relative_to(ROOT)).replace("\\", "/")
    except ValueError:
        return str(p)


def collect() -> tuple[dict[str, list[tuple[str, int, str]]], set[str]]:
    """返回 ({类别: [(文件, 行号, 行文本)]}, 出现过的 GA_* 名字集合)。"""
    hits: dict[str, list[tuple[str, int, str]]] = {k: [] for k in PATTERNS}
    env_names: set[str] = set()
    for p in iter_rs_files():
        try:
            text = p.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        for i, line in enumerate(text.splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith("//"):
                continue
            for name, pat in PATTERNS.items():
                if pat.search(stripped):
                    hits[name].append((rel(p), i, stripped[:120]))
            for m in GA_RE.finditer(line):
                nm = m.group(0)
                if nm not in NOT_ENV_NAMES:
                    env_names.add(nm)
    return hits, env_names


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--strict", action="store_true", help="有未登记项就失败")
    ap.add_argument("--verbose", action="store_true", help="打印全部命中行")
    args = ap.parse_args()

    hits, env_names = collect()

    # ---- ① 环境变量：区分「部署路径」「调试开关」「未登记」 ----
    deploy = sorted(n for n in env_names if n in THIRD_DIRECTION_ALLOWLIST)
    debug = sorted(n for n in env_names if n in DEBUG_ENV_NAMES)
    unknown_env = sorted(
        n
        for n in env_names
        if n not in THIRD_DIRECTION_ALLOWLIST and n not in DEBUG_ENV_NAMES
    )

    print("=" * 72)
    print("审计方向 ③：原版没有，Rust 多了什么？")
    print("=" * 72)
    print()
    print(f"[部署路径 · 正式版必需] {len(deploy)}")
    for n in deploy:
        print(f"  {n:16} {THIRD_DIRECTION_ALLOWLIST[n]}")
    print()
    print(f"[调试开关 · 必须隔离在单一文件里] {len(debug)}")
    for n in debug:
        print(f"  {n}")
    if unknown_env:
        print()
        print(f"[★ 未登记的环境变量] {len(unknown_env)}")
        for n in unknown_env:
            print(f"  {n:16} ← 必须判定：部署路径？调试？还是不该有？")

    # ---- ② 调试开关是否越界（不在 debug 模块里出现） ----
    print()
    print("-" * 72)
    print("[调试开关越界检查]")
    offenders: list[tuple[str, int, str]] = []
    comments_only: list[tuple[str, int, str]] = []
    if debug:
        for p in iter_rs_files():
            s = rel(p)
            if "debug" in s.lower():
                continue
            try:
                text = p.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            for i, line in enumerate(text.splitlines(), 1):
                stripped = line.strip()
                # 注释里提到不算越界（文档/说明是好事），只在报告里计数
                is_comment = stripped.startswith("//") or stripped.startswith("///")
                for n in debug:
                    if n not in line:
                        continue
                    if is_comment:
                        comments_only.append((s, i, stripped[:110]))
                    elif not any(o[0] == s and o[1] == i for o in offenders):
                        offenders.append((s, i, stripped[:110]))
    if offenders:
        print(f"  ★ {len(offenders)} 处在非 debug 文件里**实际读取**调试开关：")
        for f, i, t in offenders[:30]:
            print(f"    {f}:{i}  {t}")
        if len(offenders) > 30:
            print(f"    … 还有 {len(offenders) - 30} 处")
    else:
        print("  ✅ 未发现调试开关在业务文件里被实际读取")
    if comments_only:
        print(f"  （另有 {len(comments_only)} 处仅在注释中提到，不算越界）")

    # ---- ③ 其余三类（信息性，不判失败） ----
    for name, rows in hits.items():
        if name == "环境变量":
            continue
        print()
        print("-" * 72)
        print(f"[{name}] {len(rows)} 处" + ("（仅供参考，需人工判是否原版也有）" if rows else " ✅ 无"))
        show = rows if args.verbose else rows[:12]
        for f, i, t in show:
            print(f"  {f}:{i}  {t}")
        if not args.verbose and len(rows) > 12:
            print(f"  … 还有 {len(rows) - 12} 处（--verbose 看全部）")

    # ---- 结论 ----
    print()
    print("=" * 72)
    failed = bool(unknown_env) or bool(offenders)
    if failed:
        print("❌ 有未登记项。逐条判定后：")
        print("   · 合法工程差异 → 加进 THIRD_DIRECTION_ALLOWLIST 并**写明理由**")
        print("   · 调试开关 → 收拢到单一 debug 文件并加 feature 门控")
        print("   · 不该有的 → 删掉")
    else:
        print("✅ 方向 ③ 全部已登记")
    print("=" * 72)
    return 1 if (args.strict and failed) else 0


if __name__ == "__main__":
    sys.exit(main())
