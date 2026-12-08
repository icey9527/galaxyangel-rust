"""修复三重认领冲突的**真正根因**：claim clean 过早释放。

★ 实际证据（wa5/wa1/wa6 三方独立报告）：

  `f9a173350074` 被 **3 个 worker** 同时做了，28 个 EA 完全重合：
    DONE-ck-f9a173350074-EXE-advscene_renderpipeline.md      (wa6)
    DONE-ck-f9a173350074-EXE-vtable_4D415C_timer_family.md   (wa5)
    DONE-ck-f9a173350074-GA_chs-show_layer_device_recovery.md (wa1)

  `b6be7107877f` 被 2 个 worker 做了。

★ 根因（我之前两次都没找到真正的）：

  `claim.py clean()` 的逻辑是：
      if any(OUT.glob(f"*ck-{ck}*")):  p.unlink()     # 释放认领

  **「该 content_key 有任一产出文件 → 立刻释放认领」。**

  但降级模式下，一个 content_key 的**剩余 EA 子集**是一个独立工作单元。
  第一个 worker 交了子集 A → clean() 释放锁 → 第二个 worker 认领 → 做子集 B
  （或因为 seen 到的 eas.txt 还是旧的，又做了一遍 A）。

  **→ 这就是「认领失效」的真相：不是锁没加，是锁被过早释放。**

★ 修法：只有当该 content_key **确实没有剩余未建档业务 EA** 时才释放。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\claim.py")
t = p.read_text(encoding="utf-8")

OLD = '''def clean() -> int:
    """清理：已有产出文件的认领可以删掉。"""
    n = 0
    if not CLAIM_DIR.exists():
        return 0
    for p in CLAIM_DIR.glob("*.json"):
        ck = p.stem
        # 该 content_key 已有任何产出文件 → 认领可以释放
        if any(OUT.glob(f"*ck-{ck}*")):
            try:
                p.unlink()
                n += 1
            except OSError:
                pass
    return n'''

NEW = '''def _has_remaining(ck: str) -> bool:
    """该 content_key 是否还有「未建档的业务 EA」。

    ★ 这是 clean() 的正确判据（wa5/wa1/wa6 三方撞车后修正）：

      原来是「有任一产出就释放」，导致部分完成批次的子集被反复认领：
        f9a173350074 被 3 个 worker 各做一遍（28 EA 完全重合）
        b6be7107877f 被 2 个 worker 各做一遍

      正确判据：只有当这个 content_key 的 EA **全部已建档**，才能释放锁。
    """
    import json as _json
    q = R / "docs" / "re_map" / "02-batches" / "queue.json"
    if not q.exists():
        return False
    try:
        qq = _json.loads(q.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return False
    target = None
    for b in qq.get("batches", []):
        if b.get("content_key") == ck:
            target = b
            break
    if target is None:
        return False

    # 复用 pick_batch 的已建档集合
    try:
        import pickle  # noqa: F401
    except ImportError:
        pass
    doc = _documented_ea()
    eas = set()
    for e in target.get("eas", []):
        try:
            eas.add(int(e, 16))
        except (ValueError, TypeError):
            pass
    return bool(eas - doc)


_DOC_CACHE = {}


def _documented_ea() -> set:
    """扫 docs/re_map/02-batches/out/*.md 收集已建档 EA（带缓存）。"""
    if "v" in _DOC_CACHE:
        return _DOC_CACHE["v"]
    import re as _re
    out = set()
    if OUT.exists():
        rx = _re.compile(r"\\b0x([0-9A-Fa-f]{8})\\b")
        for f in OUT.glob("*.md"):
            try:
                txt = f.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            for m in rx.findall(txt):
                try:
                    out.add(int(m, 16))
                except ValueError:
                    pass
    _DOC_CACHE["v"] = out
    return out


def clean() -> int:
    """清理认领：**只有当该 content_key 的 EA 全部已建档**才释放。"""
    n = 0
    if not CLAIM_DIR.exists():
        return 0
    for p in CLAIM_DIR.glob("*.json"):
        ck = p.stem
        if _has_remaining(ck):
            continue          # ★ 还有活 → 保留锁
        try:
            p.unlink()
            n += 1
        except OSError:
            pass
    return n'''

assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)

# R 常量必须存在
if "R = " not in t.split("def ")[0]:
    t = t.replace("CLAIM_DIR =", 'R = Path(r"D:\\ga_remake")\nCLAIM_DIR =', 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已修复 clean() 过早释放")
