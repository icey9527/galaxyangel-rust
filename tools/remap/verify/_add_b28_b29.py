from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 结论 B28：★★★ 「静态链接的库」不会出现在导入表 —— 别用导入表证伪

### 事件

子代理 wa1 提出一个看似有力的反证：

> `; Imports from ADVAPI32.dll / GDI32.dll / IksBase.dll / KERNEL32.dll /
> USER32.dll / ole32.dll` —— **这个 DLL 根本不导入 D3D8/D3DX8。**
> 但同一份 asm 里有 1680 处 `call dword ptr [reg+NNh]` 和 160 处 D3DERR 常量。
> 这说明那些 D3D 接口是**从外部传入的指针**，`IDirect3DDevice8 *` 只是
> IDA 依据调用约定猜的类型名；那 127 张 vtable 装的是**游戏自己的封装类**，
> 不是 D3DX 库。

**观察全部正确**（我实测确认导入表确实只有 6 个 DLL，`D3DXCreate` 0 命中），
**但推论不成立。**

### 关键逻辑

> **「静态链接 D3DX8」和「导入 D3DX8.dll」是两件不同的事。**
> 静态链接 = 把库代码**复制进本 DLL**，所以它**当然不会出现在导入表里**。

**用「没导入 X.dll」来证伪「静态链接了 X 库」是逻辑错误。**

### 我的决定性检验

用 D3DX8 PSGP 的**内部实现特征**（业务代码不可能写的东西）：

| 特征 | 命中 | 说明 |
|---|---:|---|
| `"DisableD3DXPSGP"` 字符串 | **2** | D3DX8 独有的 PSGP 禁用开关 |
| `"Software\\Microsoft\\Direct3D"` | **1** | D3DX 的注册表配置键 |
| `cpuid` 指令 | **11** | PSGP 的 CPU 特性检测 |
| `"SSE"` 特性串 | **34** | PSGP 的指令集分派依据 |
| `"3DNow"` 特性串 | 0 | 未使用（AMD 路径被裁） |

**`DisableD3DXPSGP` + CPUID + SSE 特性串的组合是 D3DX8 PSGP 的独有指纹。**
业务代码不会写「读注册表判断是否禁用 D3DX 的 PSGP 优化」这种逻辑。

### ★ 这个 DLL 里同时存在两种代码，不能混

| 类型 | 判定依据 | 结论 |
|---|---|---|
| **D3DX8 PSGP 库代码** | `call sub_620E426A` + `jmp off_6211EAxx` + CPUID + SSE | **是库**（1,143 个） |
| **游戏自己的 D3D 封装类** | 1680 处 `call [reg+NNh]`，调用**外部传入**的 `IDirect3DDevice8*` | **是业务** |

**wa1 说的「127 张 vtable 装的是游戏自己的封装类」—— 这部分完全正确。**
那些是业务代码，区间判据没把它们圈进去。

### ★ wa1 这个案例的方法论价值

**它先给出了一个非常有说服力的观察（导入表证明确实没有 D3D8），
然后从一个正确观察推出了错误结论。**

这类错误比「观察错误」更危险 —— 因为观察可以复核，而**推论链的漏洞不容易发现**。

**通用的防御方法**：
> 当对方用「A 不存在」来证明「B 不存在」时，先检查 **A 和 B 之间是否真有蕴含关系**。
> 「导入表无 X」→「静态链接了 X」**不构成矛盾**（静态链接的定义就是这样）。

### ★ wa1 提出的正确判据（已采纳）

> **「vtable 成员法」只能判断「这批是不是一个类的全部方法」（分批合理性），
> 绝不能用来推断「是不是库代码」。判业务/判库的唯一依据必须是函数体内容。**

**这条完全正确，我记下了。**

而且我要指出：**wa2 确实用过类似推理** —— 它说「整批 EA ⊆ 某 vtable 槽集合
+ vptr 只在区间内被写入」→ 判为 D3DX 库。

它那两批我复核过，**结论恰好是对的**（因为那两张虚表的实现确实是 PSGP 代码），
**但推理路径有问题**。这是「结论对但论证不对」的典型例子 ——
以后遇到类似情况，即使结论和我一致，也要检查论证。

### 我的库判据（澄清，回应 wa1 的担心）

wa1 说「请把我之前提的那条『vtable = 接口层』从库判据里删掉」。
**我从来没采纳过这条。** 我的库判据只有三类：
1. 确定性指纹（字符串、常量、表引用）
2. FLIRT 标志
3. 区间 + 两端独立证据

**「占虚表槽」只用作 Q4 兜底判 business，从不用来判 library。**
所以这条错误规则没有影响过我的结论。

---

## 补充记录 B29：`pick_batch` 的 thunk 计数显示错误（wa3 发现）

### 问题

wa3 实测：
> 这两批只有 5 个和 3 个函数，脚本说「已剔除 33/37 个 thunk」。
> **但实际 thunk 计数为 0**：两批的全部 EA 在 `functions.master.json` 里
> kind 都是 `business`。那 33/37 个是**已建档 EA**，并非 thunk。

### 根因

```python
print("函数数    : %d（已剔除 %d 个 thunk）"
      % (len(biz_eas), len(b["eas"]) - len(biz_eas)))
```

`len(b["eas"]) - len(biz_eas)` 得到的是**已建档 + thunk**，却全被标成 thunk。

### 影响

**不影响选批正确性**（`biz_eas` 集合运算本身是对的），只是打印归因错了。

### 修法（wa3 给的）

```python
n_doc   = len(b["eas"]) - len(new_eas)     # 已建档
n_thunk = len(new_eas) - len(biz_eas)      # 真 thunk
print("函数数    : %d（已跳过 %d：已建档 %d + thunk %d）"
      % (len(biz_eas), n_doc + n_thunk, n_doc, n_thunk))
```

### ★ 为什么值得记录

**这是「日志说谎」类问题** —— 统计逻辑正确，但归因错误。
它会误导 worker 以为「这批都是 thunk，不用做」，从而影响判断。

wa3 是**通过核对 master.json 里每个 EA 的实际 kind** 发现的，
这个验证方式值得保持：**不要只信工具的输出，要抽查原始数据。**
"""

if "结论 B28" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B28/B29")
else:
    print("已存在")
