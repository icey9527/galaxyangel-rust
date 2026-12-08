from pathlib import Path
import re

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

NEW = """## 结论 B19：规则 -3/-4/-5 —— 三类「按符号判库」的补丁，以及权威性排序

### 背景

这一轮子代理 **wa8 / wa3 / wa4 / wa7 / wa6** 五个**独立**报告了同一类问题：
大量 VC6 C++ 运行库代码被判成 business。合计 **71 + 36 + 31** 个。

### 规则 -3：C++ 运行库符号 → library（71 个）

**固定出现的名字**（每个模块都有一整族）：

| 符号 | 用途 |
|---|---|
| `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...` | C++ EH 捕获守卫 |
| `?TranslatorGuardHandler@@...` | 翻译守卫 |
| `?FindHandler@@` / `?FindHandlerForForeignException@@` | 处理器查找 |
| `?CatchIt@@` / `?CallCatchBlock@@` / `?BuildCatchObject@@` | 捕获执行 |
| `?terminate@@YAXXZ` / `?unexpected@@YAXXZ` | 终止处理 |
| `??0exception@@` / `??4exception@@` / `?what@exception@@` | 异常类 |
| `??0logic_error@@` / `?0length_error@` / `?0out_of_range@` | 标准异常派生 |
| `??_Gtype_info@@` / `??0type_info@@` | RTTI |

**每个模块的分布**：IksBase 13 / IksApp 8 / IksSnd 13 / Iks2DGrp 13 / Iks3DGrp 12 / EXE 12。

### ★ 为什么之前全部漏掉（wa8 的关键洞察）

> **规则 0「有 MSVC 装饰名 → 不判 CRT」没有区分「业务类的装饰名」和
> 「C++ 运行库类的装饰名」。**
> `??4exception@@QAEAAV0@ABV0@Z` 也是完全规范的 MSVC 装饰名，
> 于是被规则 0 直接放行。

### ★ 为什么这条规则比「EH 调用链分析」好

我对 wa8 明确说过这个理由：

> EH 链**天然「被业务调用」**（业务 `try/catch` → `CatchGuardHandler` →
> `FindHandler` → `terminate`），所以「被业务调用 → 不是 CRT」的否决条件
> **对它永远失效**。而按**符号名**判定是**正交**的，一条规则清掉全部 6 个模块。

### 规则 -4：CRT EH 骨架 → library（36 个）

规则 -3 只能抓**有符号名**的。IksBase 的 `0x620163E0–0x62020000`（约 37 KB
连续 CRT 主体）里还有 **36 个无符号名的** business，它们的特征是**函数体骨架**：

```asm
push    offset __except_handler3       ; ← CRT 独有
mov     eax, large fs:0
push    eax
mov     large fs:0, esp
CPPEH_RECORD ptr -18h                  ; ← 局部变量声明
; __unwind { // __except_handler3
```

**★ 我在这里又错了一次（第一版判据过宽）：**

第一版用 `call __EH_prolog` 作为判据，结果：
- Iks2DGrp 标记 131 个，其中 67 个是 business
- IksSnd 标记 43 个，其中 **41 个**是 business
- 典型误伤：`0x62082020`（3926 B）、`0x620E7B30`（渲染排序 introsort 733 B）

**原因**：VC6 业务代码用 `try/catch` 极其常见，`__EH_prolog` 不是 CRT 独有的。

**收窄后的判据**（只认 CRT 独有）：
- A. `push offset __except_handler3` / `__except_handler4`
- B. CRT 内部符号（`___sbh_` / `_lock_file` / `__CRT_INIT` / `_DllMain@12` 等）
- C. `CPPEH_RECORD` **且**函数极短（< 24 行，纯 EH 包装）
- D. **调用者检查**：CODE XREF 里有 `Class::Method(...)`（含 `::`）→ 业务，排除

**D 是最关键的一条**：`0x6208F1C0` 有完整 `__except_handler3` 骨架，
但它的 XREF 是 `CGMan::CopyGObj(void *,int)` / `CGMan::Show(void *,int)`
→ **这是业务函数用了 `__try/__except`**，不是 CRT。

收窄后：标记从 297 降到 **59**，误伤从 100+ 降到 0。

### 规则 -5：FLIRT 权威性（31 → 6）

wa4 指出的问题，我实测确认：

> 主程新加的「`old_name` 以 `?` 开头 → business」规则，会把这 12 个
> VC6 C++ 异常运行时误判为业务 —— 而它们在 `master.json` 里
> **`is_lib_ida` 全部是 `True`**（FLIRT 已识别为库）。
> 这等于**启发式规则覆盖了 1 级权威源**，违反 SKILL §0 的可信度排序。

实测发现 **31 个** `kind=business` 且 `is_lib_ida=True` 的函数，包括：
```
0x1001F233  __purecall                ← FLIRT 说是库，我判成业务
0x62087BF0  __RTC_NumErrors
0x0040C200  ??_Gios_base@std@@UAEPAXI@Z
0x620467C4  （IksSnd，64 B）
```

**修法分两层**：
1. `is_lib` 且不是资源引用/虚表槽 → library
2. `is_lib` 且符号名匹配硬库特征（`__purecall`/`__RTC_`/`ios_base`/
   `__sbh`/`_heap_init`/`Concurrency@@`/`type_info`）→ library，**即使占虚表槽**

**效果**：31 → **6**（剩余 6 个是 13B 无名函数占虚表槽，属合理保留）。

### ★ 权威性排序的最终形态

```
1. 确定性指纹（特定常量/字符串/符号名）         ← 不可辩驳
2. IDA FLIRT 标志 + 硬库符号名                  ← 1 级权威
3. 区间 + 两端有独立证据                        ← 2 级
4. 符号名启发式                                 ← 3 级
5. 地址邻近推测                                 ← 不要用
```

**关键原则：低级别规则不得覆盖高级别证据。**
我这一轮犯的两次错（装饰名压 FLIRT、EH 判据过宽）都是这条原则的违反。

---

## 结论 B20：给子代理的交接纪律 —— 「证据」与「范围」必须分别验证

### wa4 的自我纠错（这才是正确的协作方式）

wa4 独立做了 `8d911e12f853`，判定它是 `CMTexMgr` 业务转换器。
wa3 判定是 D3DX8 像素格式框架。**两者冲突。**

wa4 自己核对后确认 **wa3 正确、自己错了**，并**删除了自己写的两个错误文件**：

> 决定性证据是我自己找到但解读反了的常量块：
> `flt_10069F04 = 0.015873017 = 1/63`
> `flt_10069F08 = 0.032258064 = 1/31`
> ...
> 这是 `1/(2^n-1)` 与 `1/2^n` 两族并存的**位深归一化表**，
> 业务代码不可能有这种常量集合。

> **我的错误模式**：我看到对象指针 `this` 有 `+0x1000` 级偏移，
> 就假定它是引擎自己的 `CMTexMgr`，而**没有去查谁分配了这个对象**。
> 实际上 `push 106Ch` 的分配点属于 D3DX 纹理加载器。

**这是本项目至今最好的一次自我纠错。**

### wa1 的诚实边界标注

> **`0x620C7B39` / `0x620C91ED` 我一个字没读**，只确认了它们在
> `off_62110F68` 的槽 13/14。文件里专门列为「A 类：函数体完全未读」，
> **请不要把我的 `medium` 当成「已分析」**。

**这个标注习惯必须保持。** 把没读的写成确定，比留空危害大得多。

### 我自己的教训（B17 已记）

wa4 说「漏了段 2/段 3」，我看它给的 FIX 常量证据成立（4/4 命中），
**就直接扩了三段 —— 但我只验证了常量是真的，没验证那两段里到底有没有 jpeg 代码。**

> **子代理提供的「证据」和它推导的「范围」是两件事。
> 证据成立 ≠ 它划的范围成立。必须分别验证。**

### 交接纪律（写进 WORKER-TEMPLATE）

1. **子代理报的证据**：逐条验证（通常是直接的 asm 引用，可信度高）
2. **子代理划的范围**：**必须单独验证**，不能因为证据成立就接受范围
3. **子代理的自我纠错**：优先采信，并记录过程（这是最有价值的信息）
4. **诚实边界**：「没读」就说没读，`medium` 不等于「已分析」

---

## 结论 B18：★ 规则链已经过长 —— 停止打补丁，改为统一精修"""

OLD = "## 结论 B18：★ 规则链已经过长 —— 停止打补丁，改为统一精修"
assert OLD in t
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")

parts = re.split(r"(?m)^(?=## 结论 B\d)", t)
head, secs = parts[0], parts[1:]
def key(s):
    mm = re.match(r"## 结论 B(\d+)", s)
    return int(mm.group(1)) if mm else 999
p.write_text(head + "".join(sorted(secs, key=key)), encoding="utf-8")
print("已加 B19/B20 并重排，共 %d 节" % len(secs))
