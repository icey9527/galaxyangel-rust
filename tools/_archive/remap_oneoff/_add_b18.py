from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

NEW = """## 结论 B18：★ 规则链已经过长 —— 停止打补丁，改为统一精修

### 现状：已经加了 13 条分类规则

| # | 规则 | 引入原因 |
|---|---|---|
| -2 | IAT 导入桩（`FF 25`） | 导入符号也是装饰名，会被规则 -1 误判成业务 |
| -1 | MSVC 装饰名 → 业务 | `CGMan` 构造函数被判成库 |
| 0 | 纯 `ret` 空桩 → thunk | 虚表里的空实现 |
| 1 | D3DX8 区间 | 1,143 个静态库函数 |
| 2 | libjpeg 区间（2D） | 712 个 |
| 3 | libpng/zlib 区间（3D） | 228 个 |
| 4 | STL 哨兵（每模块 2–10 个） | 133/42/33/16 |
| 5 | zlib（IksBase） | 86 个 |
| 6 | EXE 的 D3DX+CRT 区间 | 781 个 |
| 7 | scan-3d 闭包集 | 371 个 |
| 8 | FLIRT 二次判定（CRT） | 348+ 个 |
| 9 | **「被业务调用 → 不是 CRT」否决** | `CDS_SetVolumeByMode` 被判库 |
| 10 | 全局导出 `?Func@@YA` → 业务 | `?UnInstallIPFProc` 被判库 |

### 问题：规则之间开始互相打架

本轮踩了**三次**顺序 bug：

1. **纯 `ret` 规则被虚表兜底抢先** → 规则写了但 business 数量一个没变
2. **装饰名规则只写在 `_crt_second_pass` 里** → D3DX 区间 / STL 哨兵等分支绕过它
3. **规则 9（被业务调用 → 不是 CRT）造成反向误伤** → VC6 EH 运行时链
   （`CatchGuardHandler`→`FindHandler`→`terminate`）天然「被业务调用」，
   全部逃过判定，子代理 wa8 实测放过 **37 个**库函数

**规则 9 是我上一轮为救 39 个函数加的，这一轮它放过了 37 个。净收益接近零。**

### 决定：停止打补丁，改为统一精修

**理由**：
- 剩余漏判（37 个 EH/CRT）相对于 4,103 个业务函数是 **0.9%**
- 再加一条规则，可能又造成新的反向误伤
- **规则链越长，相互覆盖的顺序越难推理**，而每次改动的验证成本都在上升

**计划**：
1. 先推进批次建档（当前 1,995 / 4,103，约 49%）
2. 覆盖率到 70% 以上后，**统一做一次「库代码精修」**：
   - 用 `audit_library_false_positives.py` 反向找误判
   - 用子代理累积的「待剔除清单」正向修漏判
   - **一次性重排规则顺序**，而不是继续追加
3. 精修时**必须做回归测试**：改完要能复现修正前后的差异清单

### ★ 一条通用的工程教训

> **分类规则应该「少而正交」，不该「多而互补」。**
> 当开始用「规则 N+1」去修「规则 N」的误伤时，说明规则 N 的判据设计有问题，
> 应该重写它，而不是在上面打补丁。

我这轮的做法是典型的**打补丁螺旋**：
`救回音量函数` → `放过 EH 链` → `想加 EH 表` → `又会漏别的` → …

**正确的做法应该是在第一次发现「只调 CRT API ≠ 是 CRT」时，
就重写这条规则本身**（比如改成「必须有 CRT 特征字符串或 vftable」），
而不是加一个否决条件。

---

## 结论 B17：★★★ Iks3DGrp 根本没有成规模的 libjpeg 代码 —— 我连错两版"""

OLD = "## 结论 B17：★★★ Iks3DGrp 根本没有成规模的 libjpeg 代码 —— 我连错两版"
assert OLD in t
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")
print("台账已加 B18")

import re
parts = re.split(r"(?m)^(?=## 结论 B\d)", t)
head, secs = parts[0], parts[1:]
def key(s):
    m = re.match(r"## 结论 B(\d+)", s)
    return int(m.group(1)) if m else 999
p.write_text(head + "".join(sorted(secs, key=key)), encoding="utf-8")
print("已重排，共 %d 节" % len(secs))
