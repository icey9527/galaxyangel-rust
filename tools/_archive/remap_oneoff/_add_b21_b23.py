from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

NEW = """## 结论 B21：★★★ 自研压缩容器 `"Z0"` 格式破解 —— 悬了三批的 `'Z'` 疑点

### 疑点的来历

子代理 wa7 在 B104 报告：

> `LoadToCMem` 判压缩用的是首字节 `'Z'`(0x5A)，**不是** zlib 标准头 `0x78`。
> 指令级事实已确认（`cmp byte ptr [ebp+0], 5Ah`），但「为何是 'Z'」
> 需要结合打包工具才能定论。

**这个疑点悬了三批。** 本轮 wa7 从 `.data` 段取到真值，完整破解：

```asm
dword_6202CD0C  dd 305Ah     → 小端字节 5A 30 00  = "Z0"
dword_6202CD18  dd 366277h   → 小端字节 77 62 36  = "wb6"
```

### 完整格式（10 字节头）

| 偏移 | 长度 | 内容 |
|---|---|---|
| 0x00 | 2 | **`"Z0"`** 魔数 |
| 0x02 | 4 | 未压缩大小（**大端**）← `sub_620139D0` 做字节序反转 |
| 0x06 | 4 | CRC32（**大端**） |
| 0x0A | .. | **zlib 压缩流** |

**`'Z'` 不是 zlib 流头，是自研容器魔数的首字符。** 这解释了
`LoadToCMem` 的 `cmp byte ptr [ebp+0], 5Ah`。

### ★ `"wb6"` 的 `6` = 默认压缩级别，且是「字符串协议」

`ZCompFn2Fn` 的第 3 参（级别 1–9）是通过 **`a3+48` 替换该字符串的字符**
来设级别的 —— **这是字符串协议不是数值协议**，移植极易写错。

**Rust 侧必须注意**：不能写成 `format!("wb{}", level)` 的等价逻辑，
原版是**改写固定字符串的某一个字节**。

### 给 Rust 侧的 zlib 层硬约束

1. **`ZUncompressMem2CMem` 返回 0 = 成功**（负数各类失败、1 = inflate 失败）。
   **与 Win32 习惯相反，极易写反。**
2. **两套分配策略必须配对**：
   - `ZUncompressFn2Mem` / `ZUncompressMem2Mem` → 用 **`malloc`**
   - `ZUncompressMem2CMem` → 用 **`CMem::Alloc`（自研池）**
   **配错释放函数必崩。**

---

## 结论 B22：★★ 自研池分配器是 6 级不是 5 级（任务书错了）

### 实测 `sub_6200DBE0`

| 尺寸 | 分派 |
|---|---|
| ≤ 0x20 / 0x40 / 0x200 / 0x800 / 0x1000 | 5 个池 |
| **≤ 0x4000（16 KB）** | **`sub_6200E050` ← 任务书遗漏** |
| 超限 / 池满 | **回退 `malloc`** |

**两个错误纠正**：
1. **池最大尺寸是 16 KB 不是 4 KB**
2. **池满时静默回退 CRT 堆**（双层分配，移植必须保留）

### ★ 每级池各自一把临界区

池对象 `+4` 是各自的 `CRITICAL_SECTION`，**不是全局锁**。
多线程移植时锁粒度必须照搬。

### 三个模块的池是不同实现（不要合并）

| 模块 | 档位 |
|---|---|
| EXE | **11 档**（`0x20`…`0x10000`），`0x491090` 915 B，34 个调用者 |
| IksBase | **6 档**（≤`0x4000`），`0x6200DBE0` |
| IksApp | **1 档**（`0x20`），`0x620E8C20` |
| IksSnd | **3 档**（`0x20/0x80/0x200`） |

**档位数都不同，绝对不是「同骨架不同表」。**

### wa7 自查纠正（值得记录）

wa7 初稿写「`CTimeCounter` 与 B107 冲突」，随后**自查发现是它自己算错**
（误把 vtable 索引从 `+0x08` 起算），已撤回并写明：

> 实测逐项印证：`Start→[eax]`、`Stop→[eax+8]`、`GetTime→[eax+0Ch]`、
> `GetElapsedTime→[eax+10h]`、`GetAbsoluteTime→[eax+14h]`
> **B107 结论全部正确，`CMMTimer` 时间基准链无需修正。**

**这是第二次优秀自查**（第一次是 wa4 的 D3DX 误判）。

### `CMem` 的两个 `+0x10` 别混淆

| 位置 | 含义 |
|---|---|
| `CMem` 对象 `+0x10` | **大小** |
| `ms_pMan` 结点 value 槽 | **引用计数**（那个 `long`） |

`ms_pMan` 是 `std::map<void*, long>`，**那个 `long` 就是引用计数**，
不是另开的字段。拷贝构造/赋值 `++`、析构经 `Free` 递减。
→ **`CMem` 是可安全浅拷贝的引用计数对象。**

---

## 结论 B23：★★ `pick_batch` 的「整批跳过」bug —— 让 IksSnd/IksApp 永远显示无批次

### 症状

子代理 wa8 报告：`pick_batch --module IksSnd --n 1` 说「已无完全未动的批次」，
但 `--status` 显示还有 157 个函数、5 个 pending 批次。

### 根因

```python
if eas & done:      # ← 只要批次里有 1 个 EA 已建档，整批 40 个就跳过
    continue
```

**队列重切分后，几乎每批都混入了几个之前做过的函数**，
于是所有批次都被判「已动过」。

wa8 复现的实测数据：

| 批次 | size | 已做过 | 实际剩余 |
|---|---:|---:|---:|
| IksSnd B117 | 34 | 9 | 25 |
| IksSnd B119 | 40 | 2 | **38** |
| IksSnd B121 | 27 | 17 | 10 |
| IksApp B110 | 40 | 19 | 21 |

### 另一个口径不一致

- `--status` 用 `eas <= done`（**全包含**才算完成）
- 选批用 `eas & done`（**有交集**就跳过）

两个口径完全相反，所以 `--status` 说有剩余，选批说没有。

### 修法

```python
new_eas = eas - done           # 取剩余量
if not new_eas: continue       # 真的全做完才跳
biz_eas = new_eas - thunks     # 再扣 thunk
cands.append((b, biz_eas))
cands.sort(key=lambda x: -len(x[1]))   # 按剩余量降序，优先收益大的
```

`--status` 也改成同一口径：`rem += len((eas - done) - thunks)`。

### 修复后的真实剩余

| 模块 | 剩余业务函数 |
|---|---:|
| EXE | 1,003 |
| Iks3DGrp | 312 |
| Iks2DGrp | 276 |
| IksBase | 165 |
| IksSnd | 113 |
| IksApp | 80 |
| **合计** | **1,949** |

**这个 bug 如果不修，IksSnd 和 IksApp 会被永久卡住。**

### ★ 教训

**「批次」是容易漂移的临时分组，不能拿它当完成度单位。**
必须始终回到 **EA 集合**这个稳定标识上做差集。

这与结论 B7（批次 ID 会漂移）是同一条原则的延伸：
> 批次 ID 漂移 → 用 content_key 锚定
> 批次内 EA 漂移 → 用 `eas - done` 算剩余，不能整批判断

---

## 结论 B20：给子代理的交接纪律 —— 「证据」与「范围」必须分别验证"""

OLD = "## 结论 B20：给子代理的交接纪律 —— 「证据」与「范围」必须分别验证"
assert OLD in t
t = t.replace(OLD, NEW, 1)
p.write_text(t, encoding="utf-8")

import re
parts = re.split(r"(?m)^(?=## 结论 B\d)", t)
head, secs = parts[0], parts[1:]
def key(s):
    mm = re.match(r"## 结论 B(\d+)", s)
    return int(mm.group(1)) if mm else 999
p.write_text(head + "".join(sorted(secs, key=key)), encoding="utf-8")
print("已加 B21/B22/B23，共 %d 节" % len(secs))
