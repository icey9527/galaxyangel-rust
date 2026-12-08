from pathlib import Path
import re

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

NEW = """## 结论 B24：★★★ 三个让「进度统计完全失真」的工具 bug

### 这三个 bug 叠加，把剩余量虚高了约 600 个函数

| bug | 后果 | 发现者 |
|---|---|---|
| EA 提取只认标题 | 用表格写的 EA 收不到 → 队列以为没动 → **重复派发** | wa2、wa1 独立 |
| 「整批跳过」 | 批里 1 个 EA 已建档就跳过整批 40 个 → **IksSnd/IksApp 永远显示无批次** | wa8 |
| `--status` 与选批口径相反 | 一个用 `eas <= done`（全包含），一个用 `eas & done`（有交集） | wa8 |

### bug 1：`documented_ea()` 只扫标题

```python
for m in HEAD.finditer(t):      # HEAD 只匹配 "### `0x........`"
    done.add(...)
```

**很多 worker 把 EA 写在表格里**（`| 0x6209F4BA | ... |`），收集不到。

wa2 实测后果：
- 它上轮的 5 个批次（`12f8276bd730` / `0e518cd11e2e` / `faaab5ae779c` /
  `df8125eec51a` / `eecc78c955b6`）**从未被登记**
- 这轮派给它的 `a5bc5776f46c` 是上轮 `12f8276bd730` 的**真子集**（36 vs 37）
- 更早的 `76a75fa10b36` 导致 B021 被派了第二次

**修法**：两套模式——标题 + 任意位置的 `0x[0-9A-Fa-f]{8}`。
后者会多收「正文里顺带提到的地址」，但**那个方向的误判是安全的**
（宁可多认为已做，也不要重复劳动）。

**效果：已建档 EA 从 2,568 → 4,155。**

### bug 2：`if eas & done: continue`

```python
if eas & done:          # ← 只要批里有 1 个 EA 已建档，整批 40 个就跳过
    continue
```

**队列重切分后几乎每批都混入几个做过的函数**，于是所有批次都被判「已动过」。

wa8 复现的数据：

| 批次 | size | 已做过 | 实际剩余 |
|---|---:|---:|---:|
| IksSnd B117 | 34 | 9 | 25 |
| IksSnd B119 | 40 | **2** | **38** |
| IksSnd B121 | 27 | 17 | 10 |
| IksApp B110 | 40 | 19 | 21 |

**修法**：`new_eas = eas - done`，按剩余量降序排。

### bug 3：并发重复 —— 同一批被 4 个代理做了

wa1 实测：
> `8ae29b113685` 被 **4 个 worker** 同时做了（wa1/wa2/wa3/wa4），浪费约 75% 算力。
> `a5bc5776f46c` 被 2 个 worker 做了。

**根因**：EA 只有在 worker **写完文件之后**才会出现在 `out/*.md` 里。
两个 worker 在同一时间窗口内选批时，看到的都是「未做」。

**修法**：新增 `tools/remap/claim.py` 认领锁
- `.claims/<content_key>.json`，带时间戳
- `O_CREAT|O_EXCL` 原子创建（避免两个进程同时写）
- TTL 70 分钟（worker 超时 50 分钟 + 余量）
- `pick_batch` 选批时跳过已认领的

### ★ 核心教训

> **「批次」是容易漂移的临时分组，不能拿它当完成度单位。
> 必须始终回到 EA 集合这个稳定标识上做差集。**

这是结论 B7（批次 ID 会漂移）的延伸：
- 批次 **ID** 漂移 → 用 `content_key` 锚定
- 批次**内 EA** 漂移 → 用 `eas - done` 算剩余，**不能整批判断**
- 并发**认领**冲突 → 用 `.claims/` 互斥

**三个层面都需要独立机制，只做其中一个都会出错。**

---

## 结论 B25：★★ 又加了两条规则（-3 的补充 + 传递闭包），以及我为什么停手

### 规则 -6：callee 全是库 → library（传递闭包）

子代理 wa6 报 EXE 的 `0x49444A–0x495F43` 有 8 个 CRT 函数被判 business：

| 形态 | 例子 |
|---|---|
| throw 桩 | `call sub_4944CD; push _TI*; call __CxxThrowException@8` |
| 标量删除析构器 | `call 析构; if(a2&1) call 0x403300(free)` |

**判据**：函数体 < 64B、无资源串、callee 数量 0–3 且**全部**已是 library。

**为什么需要「第二遍」**：流式分类时 callee 可能还没被遍历到，
`kind_by_ea` 里没有它的记录。第一遍一个都没清掉，必须等全部判完再迭代到不动点。

### ★ 鸡生蛋问题（我花了很多时间才想通）

`off_004D6104` 只有 **3 个成员**（`0x49444A` / `0x494457` / `0x4944B1`），
**全是 business** → 虚表无法自证是库类。

尝试过的解法：
1. 「虚表全成员都是 library」→ 循环依赖，永不成立
2. 「虚表有 ≥1 个 library 成员」→ 3 个都是 business，不成立
3. 「虚表全成员短小+无资源串+callee 全库」→ **成功打破循环**

**但最后只清掉了 4/8 个**。剩下的卡在：callee 里含 `0x403300`，
而那是个 **83 字节、5 个 callee 的 `operator delete` 包装层**，不是纯 CRT free，
所以没被判成库。

### ★ 我决定停手（这是本结论的重点）

**按 B18 的决定，我不再继续打补丁。** 当前已有 **17 条规则**：

```
-6  callee 全库 → library           （本轮新增）
-5  FLIRT 权威性                     （上轮新增）
-4  CRT EH 骨架                      （上轮新增）
-3  C++ 运行库符号                   （上轮新增）
-2  IAT 导入桩 → thunk
-1  MSVC 装饰名 → business
 0  纯 ret 空桩 → thunk
 1  D3DX8 区间
 2  libjpeg 区间（2D）
 3  libpng/zlib 区间（3D）
 4  STL 哨兵（每模块 2–11 个）
 5  zlib（IksBase）
 6  EXE 的 D3DX+CRT 区间
 7  scan-3d 闭包集
 8  FLIRT 二次判定（CRT）
 9  「被业务调用 → 不是 CRT」否决
10  全局导出 ?Func@@YA → 业务
```

**这轮我已经在「规则互相打架」上踩了 5 次坑：**
1. 纯 ret 规则被虚表兜底抢先
2. 装饰名规则只在局部函数里生效
3. 规则 9 造成反向误伤（放过 37 个 EH）
4. EH 判据第一版过宽（误伤 100+）
5. 传递闭包第一版因遍历顺序失效

**剩余 4 个未清的 CRT 函数，相对于 3,731 个业务函数是 0.1%。**
继续追这 0.1% 的代价，大于规则链混乱的风险。

**决定：等覆盖率到 70% 以上，一次性重排规则顺序，而不是继续叠加。**

---

## 结论 B23：★★ `pick_batch` 的「整批跳过」bug —— 让 IksSnd/IksApp 永远显示无批次"""

OLD = "## 结论 B23：★★ `pick_batch` 的「整批跳过」bug —— 让 IksSnd/IksApp 永远显示无批次"
assert OLD in t
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")

parts = re.split(r"(?m)^(?=## 结论 B\d)", t)
head, secs = parts[0], parts[1:]
def key(s):
    mm = re.match(r"## 结论 B(\d+)", s)
    return int(mm.group(1)) if mm else 999
p.write_text(head + "".join(sorted(secs, key=key)), encoding="utf-8")
print("已加 B24/B25，共 %d 节" % len(secs))
