"""加入第 8 类静态库：VC6 C++ iostream（FLIRT 无法识别）。

★ 子代理 wa5 发现（我核实成立）：

  VC6 的 FLIRT 签名库**只覆盖 C 运行时，不包含 C++ 标准库模板实例**。
  所以 iostream 一族大量漏判。

  我实测确认：
    off_4D387C 有 9 个成员 → 其中 2 个已判 library
                               （?underflow@?$basic_streambuf@... / ??_Gfacet@locale@std@@）
                              但其余仍是 business/thunk
    off_4D391C 有 16 个成员 → 同样混杂
    off_4D3AF0 有 13 个成员 → 同样混杂

  → 虚表里已经有确凿的 std 符号，说明这是 **C++ 标准库的虚表**，
    其成员应整体判库。

★ 但要注意（wa6/w a5 都警告过）：
  **「vtable 指向 std 符号不代表 vtable 属于 std 类」**（ICF 合并）。
  所以不能只看「槽 0 是 std 符号」。

  → 用更强的判据：**虚表里出现 >=2 个不同的 std:: 装饰名**，
    且其中包含 `?underflow@?$basic_streambuf` 或 `??_G<...>@std@@` 这类
    **独有的 C++ 标准库符号**。

★ 另外 wa5 报的 ios_base::Init 计数表（`0x4D3A64`/`0x4D3A94`/`0x4D3AC4` = 0x125C）
  在 asm 里找不到 —— 因为 **EXE 的 asm 只含代码段，不含 .rdata**。
  所以这条判据要基于 master.json 的 vtable 字段，不是 asm 文本。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\build.py")
t = p.read_text(encoding="utf-8")

# 找到 classify 函数里的规则 -3（C++ 运行库符号）附近，加一条 iostream 虚表规则
OLD = '''    # ★★★★ 规则 -6：**callee 全是库函数** → library（传递闭包）'''

NEW = '''    # ★★★★ 规则 -3.5：**C++ 标准库（iostream/STL）虚表成员** → library
    #
    #   背景（子代理 wa5 发现，我核实确认）：
    #   **VC6 的 FLIRT 签名库只覆盖 C 运行时，不包含 C++ 标准库模板实例。**
    #   所以 iostream 一族大量漏判。
    #
    #   实测（master.json 的 vtable 字段）：
    #     off_4D387C 有 9 个成员 → 其中 2 个已正确判库
    #       （?underflow@?$basic_streambuf@DU?... / ??_Gfacet@locale@std@@）
    #       其余仍是 business/thunk
    #     off_4D391C 有 16 个成员、off_4D3AF0 有 13 个成员 → 同样混杂
    #
    #   ★ 判据选择（避免 ICF 误伤，见 B28）：
    #     不看「槽 0 是 std 符号」（ICF 会把删除析构器合并到任意类），
    #     而看 **该虚表里出现 >=2 个不同的 C++ 标准库独有符号**。
    #
    #     「独有」= 只可能由 C++ 标准库产生，业务代码不会手写：
    #       ?underflow@?$basic_streambuf     basic_streambuf 纯虚
    #       ??_Gfacet@locale@std@@           locale facet 删除析构
    #       ??_Gios_base@std@@               ios_base 删除析构
    #       basic_string / basic_ostream / basic_istream
    #       @locale@std@@ / _Locimp / _Locinfo
    if f.get("_stdlib_vt"):
        return "library"

    # ★★★★ 规则 -6：**callee 全是库函数** → library（传递闭包）'''

assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已加规则 -3.5（需要配套在 rec 构建前打 _stdlib_vt 标记）")
