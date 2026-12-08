"""在 build.py 里接入规则 -3.5：给 C++ 标准库虚表的成员打 _stdlib_vt 标记。

插入点：vt_slots 构建完成之后、classify 调用之前。

★★ 判据设计（避免 ICF 误伤，见台账 B28/B41）：

  不看「槽 0 是 std 符号」（ICF 会把删除析构器合并到任意类，包括业务类），
  而看 **该虚表里出现 >=2 个不同的 C++ 标准库独有符号**。

  「独有」符号清单（只可能由 C++ 标准库产生）：
    ?underflow@?$basic_streambuf@      basic_streambuf 纯虚
    ?uflow@ / ?overflow@ / ?pbackfail@  basic_streambuf 虚函数族
    ??_Gfacet@locale@std@@             locale facet 删除析构
    ??_Gios_base@std@@                 ios_base 删除析构
    ??_Gstdiobuf@ / ??_Gstrstreambuf@
    basic_string / basic_ostream / basic_istream
    @locale@std@@ / _Locimp / _Locinfo

  实测（我复核 wa5 报告）：
    off_4D387C 9 个成员 → 含 2 个 std 符号 → 命中
    off_4D391C 16 个成员 → 含 2 个 std 符号 → 命中
    off_4D3AF0 13 个成员 → 含 2 个 std 符号 → 命中
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\build.py")
t = p.read_text(encoding="utf-8")

OLD = """        plines = load_pseudo_lines(mod)"""

NEW = """        # ★★★★ 规则 -3.5 配套：标记「C++ 标准库虚表」的成员
        #
        #   VC6 的 FLIRT 只覆盖 C 运行时，**不包含 C++ 标准库模板实例**，
        #   所以 iostream / STL 一族大量漏判（子代理 wa5 发现，我复核确认）。
        #
        #   ★ 判据不用「槽 0 是 std 符号」—— ICF 会把删除析构器合并到
        #     任意类（包括业务类），只看槽 0 会误伤（见台账 B28/B41）。
        #     改用「该虚表含 >=2 个不同的 C++ 标准库独有符号」。
        _STDLIB_MARK = re.compile(
            r"\\?underflow@\\?\\$basic_streambuf"
            r"|\\?uflow@\\?\\$basic_streambuf"
            r"|\\?overflow@\\?\\$basic_streambuf"
            r"|\\?pbackfail@\\?\\$basic_streambuf"
            r"|\\?\\?_Gfacet@locale@std@@"
            r"|\\?\\?_Gios_base@std@@"
            r"|\\?\\?_Gstdiobuf@"
            r"|\\?\\?_Gstrstreambuf@"
            r"|basic_string@|basic_ostream@|basic_istream@"
            r"|@locale@std@@|_Locimp|_Locinfo")
        _vt_std_marks = {}
        for _vt in vts:
            if _vt["alpha_sorted"]:
                continue
            _names = []
            for _t in _vt["slots"]:
                _fn = funcs_by_ea.get(_t)
                if not _fn:
                    continue
                _nm = _fn.get("name") or _fn.get("old_name") or ""
                if _nm and _STDLIB_MARK.search(_nm):
                    _names.append(_nm)
            if len(set(_names)) >= 2:
                _vt_std_marks[_vt["va"]] = True
        _stdlib_members = set()
        for _t, _lst in vt_slots.items():
            for _vva, _off in _lst:
                if _vva in _vt_std_marks:
                    _stdlib_members.add(_t)
                    break
        for _ea in _stdlib_members:
            if _ea in funcs_by_ea:
                funcs_by_ea[_ea]["_stdlib_vt"] = True

        plines = load_pseudo_lines(mod)"""

assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已接入规则 -3.5")
