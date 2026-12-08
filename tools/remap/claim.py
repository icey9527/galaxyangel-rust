"""批次认领锁：防止多个 worker 同时做同一批。

★ 问题（wa1 实测发现）：
  `8ae29b113685` 这一批被 **4 个 worker** 同时做了（wa1/wa2/wa3/wa4），
  浪费约 75% 算力。`a5bc5776f46c` 被 2 个 worker 做了。

  根因：`pick_batch.py` 只按「EA 是否已建档」过滤，而 EA 只有在
  worker **写完文件之后**才会出现在 `out/*.md` 里。
  两个 worker 在同一时间窗口内选批时，看到的都是"未做"。

★ 解法：认领文件 `.claims/<content_key>.json`，带时间戳。
  · pick_batch 选批时先查 claim，存在且未过期 → 跳过
  · 选中后立即写 claim（原子创建）
  · worker 完成后由 merge/clean 步骤删除

用法：
  python tools/remap/claim.py list          # 看当前所有认领
  python tools/remap/claim.py release <ck>  # 手动释放
  python tools/remap/claim.py clean         # 清理已完成的认领
"""
import json
import os
import sys
import time
from pathlib import Path

R = Path(r"D:\ga_remake")
CLAIM_DIR = R / "docs" / "re_map" / "02-batches" / ".claims"
OUT = R / "docs" / "re_map" / "02-batches" / "out"

# 认领有效期。worker 的超时是 50 分钟，留 70 分钟余量
TTL_SEC = 70 * 60


def claim_path(ck: str) -> Path:
    return CLAIM_DIR / f"{ck}.json"


def is_claimed(ck: str) -> bool:
    """该 content_key 是否正被别的 worker 认领（且未过期）。"""
    p = claim_path(ck)
    if not p.exists():
        return False
    try:
        d = json.loads(p.read_text(encoding="utf-8"))
        ts = d.get("ts", 0)
    except (OSError, ValueError):
        return False
    if time.time() - ts > TTL_SEC:
        # 过期认领（worker 可能崩了），自动释放
        try:
            p.unlink()
        except OSError:
            pass
        return False
    return True


def claim(ck: str, module: str = "", note: str = "") -> bool:
    """认领一批。返回 True 表示认领成功，False 表示已被别人占用。

    用 O_CREAT|O_EXCL 做原子创建，避免两个进程同时写。
    """
    CLAIM_DIR.mkdir(parents=True, exist_ok=True)
    p = claim_path(ck)

    # 先检查过期
    if is_claimed(ck):
        return False

    # 过期或不存在 → 尝试原子创建
    try:
        fd = os.open(str(p), os.O_CREAT | os.O_EXCL | os.O_WRONLY)
    except FileExistsError:
        # 存在但已过期的情况：先删再建
        try:
            p.unlink()
            fd = os.open(str(p), os.O_CREAT | os.O_EXCL | os.O_WRONLY)
        except (OSError, FileExistsError):
            return False
    except OSError:
        return False

    payload = json.dumps({
        "content_key": ck,
        "module": module,
        "note": note,
        "ts": time.time(),
        "when": time.strftime("%Y-%m-%d %H:%M:%S"),
        "pid": os.getpid(),
    }, ensure_ascii=False, indent=1)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(payload)
    return True


def release(ck: str) -> bool:
    p = claim_path(ck)
    if p.exists():
        try:
            p.unlink()
            return True
        except OSError:
            return False
    return False


def _has_remaining(ck: str) -> bool:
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
        rx = _re.compile(r"\b0x([0-9A-Fa-f]{8})\b")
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
    now = time.time()
    for p in CLAIM_DIR.glob("*.json"):
        ck = p.stem
        # ★ 先看是否过期（第二个出口：异常放弃也要释放，否则死锁）
        try:
            d = json.loads(p.read_text(encoding="utf-8"))
            age = now - d.get("ts", 0)
        except (OSError, ValueError):
            age = TTL_SEC + 1
        if age > TTL_SEC:
            try:
                p.unlink()
                n += 1
                continue
            except OSError:
                pass
        if _has_remaining(ck):
            continue          # ★ 还有活且未过期 → 保留锁
        try:
            p.unlink()
            n += 1
        except OSError:
            pass
    return n


def list_claims():
    if not CLAIM_DIR.exists():
        print("（无认领）")
        return
    now = time.time()
    rows = []
    for p in sorted(CLAIM_DIR.glob("*.json")):
        try:
            d = json.loads(p.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        age = now - d.get("ts", 0)
        rows.append((d.get("content_key", p.stem), d.get("module", ""),
                     d.get("when", ""), age, age > TTL_SEC,
                     d.get("note", "")))
    if not rows:
        print("（无认领）")
        return
    print("%-14s %-10s %-20s %8s %s" % ("content_key", "模块", "认领时间", "已过", "状态"))
    for ck, mod, when, age, expired, note in rows:
        print("%-14s %-10s %-20s %5.0f 分 %s %s" % (
            ck, mod, when, age / 60,
            "★已过期" if expired else "进行中", note))


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "list"
    if cmd == "list":
        list_claims()
    elif cmd == "release":
        if len(sys.argv) < 3:
            print("用法: claim.py release <content_key>")
            sys.exit(1)
        print("已释放" if release(sys.argv[2]) else "该 key 无认领")
    elif cmd == "clean":
        n = clean()
        print(f"清理了 {n} 个已完成的认领")
    else:
        print(__doc__)
