"""给 pick_batch 加「取证可行性」过滤。

★ 背景（子代理 wa1 发现，我核实确认）：
  Iks3DGrp 有 **491 个 EA（26.4%）在 asm 里读不到函数体** ——
  它们在 asm 里只以「被调用的符号名」出现，没有独立 proc 头。

  其他 5 个模块因为有伪 C（`reverse/ida_pseudo/*.c`），覆盖率 99.7%+。

  → 落在缺口里的批次，worker 只能标 `unread`，白费算力。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

# 1) 加加载函数
OLD = "def main():"
NEW = '''def load_invisible() -> set:
    """不可取证的 EA（asm 与伪 C 都读不到函数体）。

    ★ 子代理 wa1 实测：Iks3DGrp 有 491 个（26.4%）EA 在 asm 里只有
      「被调用的符号名」，没有独立 proc 头，函数体完全读不到。
      派给 worker 只能标 unread，纯浪费。
    """
    p = R / "docs" / "re_map" / "00-raw_inventory" / "_asm_visible.json"
    if not p.exists():
        return set()
    try:
        d = json.loads(p.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return set()
    out = set()
    for mod, info in d.items():
        for e in info.get("invisible_eas", []):
            try:
                out.add(int(e, 16))
            except (ValueError, TypeError):
                pass
    return out


def main():'''

assert OLD in t
t = t.replace(OLD, NEW, 1)

# 2) main 里加载
OLD2 = "    thunks = thunk_ea()"
NEW2 = "    thunks = thunk_ea()\n    invisible = load_invisible()"
assert OLD2 in t
t = t.replace(OLD2, NEW2, 1)

# 3) 过滤：biz_eas 再扣掉 invisible
OLD3 = """        # ★ 过滤 thunk：剩下来的里剔掉 thunk
        biz_eas = new_eas - thunks"""
NEW3 = """        # ★ 过滤 thunk 和不可取证 EA
        biz_eas = new_eas - thunks - invisible"""
assert OLD3 in t
t = t.replace(OLD3, NEW3, 1)

# 4) status 也扣掉
OLD4 = "                rem += len((eas - done) - thunks)"
NEW4 = "                rem += len((eas - done) - thunks - invisible)"
assert OLD4 in t
t = t.replace(OLD4, NEW4, 1)

# 5) 打印说明
OLD5 = '        print("    「剩余业务函数」= 扣掉已建档EA与thunk后的真实剩余量")'
NEW5 = ('        print("    「剩余业务函数」= 扣掉已建档EA、thunk 与不可取证EA后的真实剩余量")\n'
        '        print("    「不可取证」= asm/伪C 里读不到函数体（Iks3DGrp 有 491 个）")')
if OLD5 in t:
    t = t.replace(OLD5, NEW5, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("pick_batch 已加取证可行性过滤")
