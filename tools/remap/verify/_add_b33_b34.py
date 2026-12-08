from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B33：thunk 判定的两个盲区（wa8、wa3 发现）

### 盲区 1：纯 `jmp` 转发壳没被判成 thunk

wa8 实测：
> `0x62046440`、`0x62046450` 伪 C 明确标 `// attributes: thunk`、
> 机器码只有 **5 字节纯 `jmp`**，但**没被剔除**。

我查询确认：两个都是 `size=5`、`kind=business`。

**为什么漏了**：`detect_import_thunks` 只认两种形态：
- 6 字节 `FF 25 <imm32>`（`jmp ds:[imm32]`）
- `E9` 且目标**在 `.text` 外**

而 `E9` 跳到 `.text` **内部**的转发壳没被覆盖。

**判据补充**：`size <= 6` 且首字节是 `E9`（rel32）或 `EB`（rel8），
且目标**不在本函数体内**（否则是自循环，不是转发）。

### 盲区 2：`pick_batch` 的 thunk 计数归因错误

wa3 实测：
> 这两批只有 5 个和 3 个函数，脚本说「已剔除 33/37 个 thunk」。
> **但实际 thunk 计数为 0**：那 33/37 个是**已建档 EA**。

```python
# 错：得到的是「已建档 + thunk」，却全标成 thunk
len(b["eas"]) - len(biz_eas)
```

**影响**：不影响选批正确性（`biz_eas` 集合运算是对的），
但**会误导 worker 以为「这批都是 thunk，不用做」**。

**修法**：分开统计
```python
n_doc   = len(b["eas"]) - len(new_eas)     # 已建档
n_thunk = len(new_eas) - len(biz_eas)      # 真 thunk
```

现在输出形如：`函数数: 1（已跳过 39：已建档 38 + thunk 1）`

### ★ 两个盲区的共同教训

**都是「统计口径」问题，不是「逻辑」问题。**
- 盲区 1：判定覆盖不全 → 少数函数混在业务里
- 盲区 2：显示归因错误 → 误导人的判断

**这类问题的发现方式都是「抽查原始数据」**：
wa8 去翻了机器码，wa3 去翻了 `master.json` 里每个 EA 的实际 kind。
**只信工具输出发现不了这类 bug。**

---

## 补充记录 B34：★★ 深度/模板格式优先级表（wa8，IksApp）

### 表结构

`dword_620F7340`，`{format, minW, minH}` × 6 项，末尾全 0 哨兵：

| 序 | format | minW | minH | D3D 名 |
|---:|---|---:|---:|---|
| 1 | `0x50` | 16 | 0 | D32 |
| 2 | `0x49` | 15 | 1 | D24S8 |
| 3 | `0x4D` | 24 | 0 | D24X8 |
| 4 | `0x4B` | 24 | 8 | D24X4S4 |
| 5 | `0x4F` | 24 | 4 | — |
| 6 | `0x47` | 32 | 4 | — |

### ★ 关键：按数组顺序判优先级，不按质量评分

**Rust / wgpu 侧必须照这个顺序选择深度格式，否则深度精度会与原版不同。**

查找流程：先检查尺寸门槛（纯算术判断，**不消耗 D3D 调用**），
再依次调 `CheckDeviceFormat`（槽 `+0x28`）和 `CheckDepthStencilMatch`（槽 `+0x30`）。

### 顺带解出的 Shift-JIS 字面量

`Format` 在 IDA 里只显示为 `db 83h` + 一串 `dd`。按小端还原 `db`、`dd` 后
用 `cp932` 解码：

```
"フルスクリーン用リフレッシュレート:%d\\r\\n"   （全屏模式刷新率:%d）
```

**→ IksApp.dll 内确实有 Shift-JIS 字面量，不只 `GA_chs` 有。**

也证实 `ResetPresentParam` 有**全屏 / 窗口两条路径**（以 `flags & 8` 区分）：
全屏才设置刷新率并调用 `Logging`，窗口模式把刷新率强制设为 0。

### ★ 修正一个表述（wa8 自我纠正）

> 上批我说 `this[98]` 是「后台缓冲数」。本批 `ResetPresentParam` 硬编码
> `this[98] = 1`，结合 `GetCurrentSurfaceNo() = this[86] % (this[98]+1)`，说明：
>
> **`this[98]` 是「最后一个后台缓冲的索引」（0-based，取值 1 即索引 0 到 1），
> 不是数量 —— 所以 `+1` 才是总数。**

**这个修正有实证（硬编码赋值 + 取模公式交叉验证），已同步给实现侧。**

### 尺寸澄清

| 项 | 尺寸 |
|---|---|
| 模式表项 | **1328 B**（`0x530`） |
| 刷新率子表项 | **36 B** |
| 子表元素析构起点 | **`+0x14`** |

1328 与之前记录的 `qmemcpy(..., 0x42C)`（=1068）**并存不矛盾**
—— 1068 是项内被 memcpy 的前段。

### ★ `Listner` 是原版拼写错误

```
CDS::GetListenerParams      ← 正确
CMusic::GetListnerParams    ← 漏了 e
```

导出表里两种拼写都在（`asm:18483`）。
**Rust 侧用正确拼写，但桥接层要加 `Listner` 别名**，以防 EXE 按错误拼写找导出。

### `CMusic::GetLastError` 不是 Win32 `GetLastError()`

它**不转发，直接读 `this[1]`** —— 与 `CDS` 同义，是**自有字段**。
"""

if "补充记录 B33" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B33/B34")
else:
    print("已存在")
