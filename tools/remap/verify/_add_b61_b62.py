from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 结论 B61：★★ 第 8 类静态库：VC6 C++ iostream（FLIRT 完全无法识别）

### 原因

**VC6 的 FLIRT 签名库只覆盖 C 运行时，不包含 C++ 标准库模板实例。**

所以 iostream / STL 一族大量漏判。

### wa5 给的四条机器码级铁证（我核实前两条）

**1. 虚表槽 0 是 `std::` 修饰名**
```
0x4D387C 槽0 = ??_Gfacet@locale@std@@UAEPAXI@Z      ← std::locale::facet
0x4D391C 槽0 = ??_Gios_base@std@@UAEPAXI@Z          ← std::ios_base
```

**2. 7 个虚表的 `+0x24` 槽全是同一个符号**
```
?underflow@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MAEHXZ
```
—— `basic_streambuf<char>` 的纯虚 `underflow()`，7 个表全是它的派生类。

**3. `0x4D3A64` 是 `ios_base::Init` 计数表，不是虚表**
```
0x4D3A64 = 0x125C
0x4D3A94 = 0x125C
0x4D3AC4 = 0x125C
```
三个 `ios_base::Init` 静态实例（`0x30` 间隔）。`0x40C610` 遍历它做按需初始化。

> **这是结论 B0（导出地址表被误当虚表）的第三种变体 ——
> 静态初始化表也会被误当虚表。**

**4. ★ `0x88888889` 魔数 = 除数 60**

wa5 写了模拟器验证：

| x | 结果 |
|---|---|
| 60 | **1** ✓ |
| 120 | **2** ✓ |
| 600 | **10** ✓ |
| 660 | **11** ✓ |

正好对应 `0x40B6F0` 里 `add esi, 0x3C` 的步长。

> **「这个方法比看图猜可靠，建议推广。」—— 我采纳。**
> 判定魔数除法时，**写出模拟器跑几个边界值**是最可靠的验证方式。

### 我实现的规则 -3.5

**不能只看「槽 0 是 std 符号」** —— ICF 会把删除析构器合并到任意类（B28/B41）。

**判据：该虚表含 ≥2 个不同的 C++ 标准库独有符号。**

```python
_STDLIB_MARK = re.compile(
    r"\\?underflow@\\?\\$basic_streambuf"
    r"|\\?uflow@\\?\\$basic_streambuf"
    r"|\\?overflow@\\?\\$basic_streambuf"
    r"|\\?pbackfail@\\?\\$basic_streambuf"
    r"|\\?\\?_Gfacet@locale@std@@|\\?\\?_Gios_base@std@@"
    r"|\\?\\?_Gstdiobuf@|\\?\\?_Gstrstreambuf@"
    r"|basic_string@|basic_ostream@|basic_istream@"
    r"|@locale@std@@|_Locimp|_Locinfo")
# 虚表里 >= 2 个不同 std 符号 → 整表成员判 library
```

**效果：EXE business 1586 → 1581。**

---

## 补充记录 B62：★★★ 我自己犯的误伤 —— 规则 -6 吃掉 6 个 CMMTimer 方法

### 症状

规则 -3.5 上线后跑一致性检查，**C 类从 0 变成 6**：
「有业务装饰名却被判 library」。

```
0x6200C600  ?SetTimerEvent@CMMTimer@@QAEPAXPAUHWND__@@IIJKH@Z   (59 B)
0x6200C640  ?SetTimerEvent@CMMTimer@@QAEPAXKH@Z                 (39 B)
0x6200C670  ?ResetEventTime@CMMTimer@@QAEHPAXK@Z                (51 B)
0x6200C6B0  ?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z               (46 B)
0x6200C6E0  ?ForceSignalEvent@CMMTimer@@QAEXPAX@Z               (25 B)
0x6200C700  ?GetEventHandle@CMMTimer@@QAEPAXPAX@Z               (34 B)
```

### 根因不是 -3.5，是规则 -6

这 6 个函数都很短（25–59 B）、无字符串、无虚表，
且 **callee 只有 `0x6200BE50`**（那个被判成 library）
→ 撞上「规则 -6：callee 全是库 → 自身是库」的传递闭包。

**它们其实是 `CMMTimer` 的转发壳** —— 短、无字符串、只调内部实现，
形态上和 CRT 桩一模一样。**区别只在于：它们有业务类装饰名。**

### 修法：具名保护

```python
_nm = _name_by_ea.get(int(str(r["ea"]), 16), "")
if _nm.startswith("?") and not _STDLIB_NAME.search(_nm):
    continue        # 有业务装饰名 → 不参与闭包
```

**效果：IksBase 215 → 221，6 个全部恢复，C 类回到 0。**

### ★★★ 这是我的第 6 次规则互相打架

台账 B25 记录了前 5 次：

| # | 规则冲突 | 症状 |
|---|---|---|
| 1 | 纯 ret 规则被虚表兜底抢先 | 规则零效果 |
| 2 | 装饰名规则只在局部函数里生效 | 63 个函数未救回 |
| 3 | 规则 9 造成反向误伤 | 放过 37 个 EH |
| 4 | EH 判据第一版过宽 | 误伤 100+ |
| 5 | 传递闭包第一版因遍历顺序失效 | 8 个 CRT 一个没清 |
| **6** | **规则 -6 吃掉 CMMTimer 6 个方法** | **C 类从 0 变 6** |

### ★ 这次为什么能立刻发现

**因为我建了 `check_rule_consistency.py`，每次改规则后都跑。**

C 类（「有业务装饰名却被判 library」）在上一轮被我清零过，
这轮一变 6 就立刻暴露。

> **教训：规则越多，越需要「不变量检查」而不是「结果检查」。**
> 「business 数量是 1581」这个数字对不对无法判断，
> 但「有业务装饰名的函数不该被判库」是**永远成立的不变量**。

**这比对着数字猜靠谱得多。**

### ★ 为什么这次没扩大成灾难

因为它只影响 6 个函数，且立刻被不变量检查抓到。

**如果我没建那个检查脚本，这 6 个函数会静默消失** ——
而「business 从 1581 变成 1575」看起来完全像正常波动。

**这正是台账 B17 说的「over-judging 让真实业务消失，而『business 数量下降』
看起来像进步，反而掩盖错误」。**
"""

if "结论 B61" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B61/B62")
else:
    print("已存在")
