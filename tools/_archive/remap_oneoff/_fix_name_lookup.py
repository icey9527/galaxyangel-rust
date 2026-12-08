"""修正规则 -6 的具名保护：recs 里没有 name 字段，需从原始 funcs 关联。

★ 问题：
  IksBase 的 6 个 CMMTimer 方法被误判成 library：
    ?SetTimerEvent@CMMTimer@@QAEPAXPAUHWND__@@IIJKH@Z  (59 B)
    ?SetTimerEvent@CMMTimer@@QAEPAXKH@Z               (39 B)
    ?ResetEventTime@CMMTimer@@QAEHPAXK@Z              (51 B)
    ?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z             (46 B)
    ?ForceSignalEvent@CMMTimer@@QAEXPAX@Z             (25 B)
    ?GetEventHandle@CMMTimer@@QAEPAXPAX@Z             (34 B)

  原因：它们都很短（25–59 B）、无字符串，且 callee 只有 `0x6200BE50`
  （那个被判成 library）→ 规则 -6「callee 全是库」误伤。

★ 修法：把 `ea -> old_name` 的映射传进第二遍闭包，
  有 MSVC 业务装饰名（`?Method@Class@@`）且不是 std 类 → 不参与闭包。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\build.py")
t = p.read_text(encoding="utf-8")

# 1) 在闭包前建 ea -> name 映射
OLD1 = """        # ★★★ 第二遍：传递闭包「callee 全是库 → 自身是库」"""
NEW1 = """        # ★ EA → 旧符号名映射（供闭包规则判断是否具名业务函数）
        _name_by_ea = {}
        for _f in funcs:
            _nm = _f.get("name") or _f.get("old_name") or ""
            if _nm:
                _name_by_ea[_f["ea"]] = _nm

        # ★★★ 第二遍：传递闭包「callee 全是库 → 自身是库」"""
assert OLD1 in t, "锚点1未找到"
t = t.replace(OLD1, NEW1, 1)

# 2) 修正闭包内的名字查找
OLD2 = '''                _nm = r.get("name") or r.get("old_name") or ""
                if _nm.startswith("?") and not _STDLIB_NAME.search(_nm):
                    continue'''
NEW2 = '''                _nm = _name_by_ea.get(int(str(r["ea"]), 16), "")
                if _nm.startswith("?") and not _STDLIB_NAME.search(_nm):
                    continue'''
assert OLD2 in t, "锚点2未找到"
t = t.replace(OLD2, NEW2, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已修正具名保护的名字查找")
