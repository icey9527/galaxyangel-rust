from pathlib import Path

p = Path(r"D:\ga_remake\.agents\skills\re-cataloging\SKILL.md")
t = p.read_text(encoding="utf-8")

ADD = """
---

## 4. 终局状态与验收口径（2026-12-08，全部批次清零）

### 4.1 事实层最终分布

```
逐模块求和 10,349 函数（去重 10,347，差值 2 = 跨模块地址碰撞）

kind 分布:
  library   5,430  (52.5%)  不需要移植
  business  3,732  (36.1%)  重写目标
  thunk     1,187  (11.5%)  自动消解
```

运输口径 3,732 个业务函数 **100% 建档**（每模块逐条核对，见
`tools/remap/verify/check_true_coverage.py`）。

### 4.2 ★★★ 验收必须用哪一套口径（血泪教训）

**绝对不要自己写 EA 匹配正则。** 必须复用 `pick_batch.documented_ea()`。

原因（2026-12-08 我亲自踩的坑）：

> 我用 `0x%08X`（8 位补零）去搜文档，worker 写的标题却是
> `#### \\`0x40DA30\\``（6 位，不补零）。结果误报「29 个业务函数未建档」，
> 实际全部已建档（在 `DONE-ck-e7ffbc1b30bb-EXE-ui_event_ceffect_d3dx8.md`
> 的 L84/L163/L323）。

**这是同类误判的第三次**（前两次见台账 B87 `0x10013B40`、B93 `.x` 加载器）。
共同特征：**自己造了一套匹配/判定逻辑，与主流程的判据不一致。**

正确做法：
```python
import sys; sys.path.insert(0, "tools/remap")
import pick_batch as P
done = P.documented_ea()      # ← 唯一可信口径
```

### 4.3 三个数字必须分清

| 数字 | 含义 | 怎么算 |
|---:|---|---|
| **10,349** | 函数总数 | 六模块 `master.json` **逐模块求和** |
| **10,347** | 去重 EA 数 | 同上但按 EA 去重（差 2 = 碰撞） |
| **3,732** | 业务函数 | `kind == "business"` |
| **3,731** | 队列 EA 数 | `queue.json` 所有批次 eas 并集 |
| **5,794** | 已建档 EA | `documented_ea()`（含正文顺带提及，会多收） |

**「队列 EA 3,731」< 「业务函数 3,732」是因为碰撞的 2 个 EA 只算一次，
不影响覆盖率结论（业务函数 0 个不在队列）。**

### 4.4 跨模块地址碰撞（必须知道）

```
IksBase   0x62001000 .. 0x62024F5C    (925)
IksSnd    0x62041000 .. 0x6205280C    (576)
Iks2DGrp  0x62081000 .. 0x6210A1C6   (2945)
IksApp    0x620E1000 .. 0x620F606E    (662)  ← 完全落在 Iks2DGrp 区间内
Iks3DGrp  0x10001150 .. 0x10065AAD   (1863)
GA_chs    0x00401000 .. 0x004CF98D   (3378)
```

**实际碰撞只有 2 个 EA**（函数起点大部分错开）：

| EA | IksApp | Iks2DGrp |
|---|---|---|
| `0x620E1F00` | 51 B `?GetDeviceClearParam@CD3DFrame@@QBEXPAK0` | 224 B `sub_620E1F00` |
| `0x620E2110` | 284 B `??1CD3DFrame@@UAE@XZ` | 5 B `sub_620E2110` |

**检查工具**：`tools/remap/verify/check_collision.py`（新增模块时必须重跑）。

`documented_ea_by_module()` 已实现模块感知版本，但**未接入主流程** ——
因为只有 77% 的文档能解析出模块标签，接入会大面积误判。

### 4.5 六个模块的剩余量（最终）

```
Iks2DGrp   28/28   剩 0
Iks3DGrp   23/23   剩 0
GA_chs     45/45   剩 0
IksBase    10/10   剩 0
IksApp      6/6    剩 0
IksSnd      6/6    剩 0
```

### 4.6 已知偏差（不影响验收，但要记住）

| 项 | 数量 | 说明 |
|---|---:|---|
| `check_rule_consistency` 待人工复核 | 25 | A 类 6 / B 类 18 / D 类 1 |
| D3DX8 库函数漏判为 business | 7 | 台账 B18 已记录 |
| 像素格式转换器漏判 | 10 | 台账 B78 已记录 |
| Iks3DGrp 不可取证 | 376 | 无伪 C + asm 缺 proc 头；需按符号名重试 |

### 4.7 Iks3DGrp 取证铁律（第三次强调）

**Iks3DGrp 没有伪 C，且具名导出函数在 asm 里以符号名作 proc 头，
地址字符串完全不出现。**

必须按以下顺序：
1. 查 `docs/re_map/01-summaries/Iks3DGrp.md` 拿 `old_name`
2. 按 `old_name` 搜 `<name> proc near`
3. 只有①②都失败才判 `unread`

**实例**：`0x10013B40` 按地址搜 0 命中，按符号名
`?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z` 搜到 6 次。

**worker 报 `unread` 前必须声明「已尝试哪几种取证路径」。**

### 4.8 工具链的收尾期死锁（已修，但要记得为什么）

| bug | 原因 | 修法 |
|---|---|---|
| `claim.clean()` 死锁 | 释放条件是「EA 全部建档」，剩 1 个 EA 的批次永不释放 | 加过期出口 |
| `--min-size=3` 挡批 | 收尾批次天然只剩 1~2 个 EA | 自动适配（剩余 ≤10 用 1） |

**共同模式：为解决主力期问题加的效率约束，在收尾期变成硬阻塞。
任何效率约束都必须有「收尾模式」的解除机制。**
"""

if "## 4. 终局状态与验收口径" not in t:
    p.write_text(t.rstrip() + ADD, encoding="utf-8")
    print("SKILL 已更新")
else:
    print("已存在")
