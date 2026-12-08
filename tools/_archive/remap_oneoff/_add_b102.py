from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B102：★★★ 存储层的真实状况 —— 不是「用文档」，是「结构化那一半是空的」

### 用户的质疑

> 「话说我们为啥用文档存储啊，为啥不用那种更方便索引的存储？
> 比如说 db 文件，或者说 csv、json toml 之类的」

**这个质疑指向了一个真实问题，但问题的定位和我原先以为的不同。**

### 实测：我们早就有结构化存储，而且很厚

| 文件 | 大小 | 内容 |
|---|---:|---|
| `00-raw_inventory/functions.master.json` | **5.52 MB** | 10,349 条 × 17 字段 |
| `01-summaries/functions.summary.json` | **6.41 MB** | 按模块聚合 |
| `00-raw_inventory/_ida_facts.json` | 4.31 MB | IDA 原始事实 |
| `01-summaries/domains.json` | 2.94 MB | 功能域索引 |
| `02-batches/queue.json` | 0.10 MB | 118 批次分派表 |
| 其余（index/facts/scan） | 4.66 MB | — |
| **结构化合计** | **23.94 MB** | |

**建档文档：194 份 / 3.47 MB。**
**docs/ 全部 md：339 份 / 8.91 MB。**

**→ 结构化数据量是文档的 7 倍。不存在「只用了文档」这回事。**

### ★★★ 真正的问题：两个关键字段填充率 0%

```
summary       填充    0/3732  (0.0%)   ← 空
rust_status   填充    0/3732  (0.0%)   ← 空

对照（机器可提取的字段都满）:
asm_verified  填充 3732/3732 (100.0%)
callers       填充 2186/3732  (58.6%)
callees       填充 2030/3732  (54.4%)
subsystem     填充 1129/3732  (30.3%)
apis           填充  903/3732  (24.2%)
vtable        填充 1066/3732  (28.6%)
string_refs    填充   83/3732   (2.2%)
```

**结论：机器能自动提取的字段都填满了；只有「人写的分析结论」没进 JSON。**

**→ 不是我们选择了文档存储，而是结论只写进了文档，
结构化存储里对应字段一直是空的。**

### ★ 性能实测：JSON 完全够，不需要 SQLite

```
读全库 master.json (10,349 函数)   : 0.11 秒
跨模块查 callers 含某地址           : 0.01 秒
遍历全部 callees × 20 次           : 0.10 秒
```

**1 万条记录、5.5 MB 的规模，JSON 全量载入内存是最优解。
SQLite 在这个量级不会更快，反而引入：**
- 二进制格式无法 code review（我们的 JSON 是 git 可 diff 的）
- 需要迁移脚本同步（改 schema 要写 ALTER TABLE）
- 无法用现成的 jq / grep / Python 一行命令查

### ★ 为什么 CSV / TOML 更不合适

| 格式 | 问题 |
|---|---|
| **CSV** | 分析结论是非结构化的长文本（"栈帧 0x38，注意 free 必须在搬移之后"），带逗号/换行/引号，塞进 CSV 会变成一列需要转义的字符串，**反而更难查** |
| **TOML** | 面向配置而非数据集，**不支持 1 万条同构记录**，嵌套也只能勉强表达 |
| **YAML** | 同上，且缩进敏感，十人并行写必然冲突 |
| **JSON** ✅ | 天然数组 + 嵌套，Python/Rust 双向原生支持，git 可 diff，**当前正确选择** |
| **SQLite** | 只有在「要做全文检索」或「记录数过 10 万」或「需要并发写」时才值得换 |

### ★ 正确的修法：MD 是权威源，但必须能抽回 JSON

**方向不是「放弃文档改用 DB」，而是「文档写完后回填结构化字段」。**

```
Markdown（人写，权威源，含证据链）
    ↓ extract_summary.py 抽取
enriched.json（机器可查，含 summary/confidence/evidence/key_offsets/rust_status）
    ↓ query.py 查询
Rust 侧接口清单 / 覆盖率报告 / 待办清单
```

**这样做的好处：**
- 保留 Markdown 的**证据链**（伪 C 行号、asm 地址、上下文），这是移植时真正要看的
- 补上结构化查询能力（按关键词/置信度/证据强度筛）
- **单一权威源**，不会出现「文档和 DB 不一致」

**工具（wa8 正在做）：**
- `tools/remap/extract_summary.py` —— MD → JSON 抽取器
- `tools/remap/query.py` —— 薄查询层
- `docs/re_map/01-summaries/enriched.json` —— 富集数据
- `docs/re_map/08-存储层说明.md` —— 「为什么不用 SQLite」的完整论证

### ★ 抽取器的四个技术难点（已识别）

| 难点 | 说明 | 解法 |
|---|---|---|
| **同一 EA 出现在多份文档** | 13 个 content_key 有多份文件，`8ae29b113685` 达 4 份 | 合并策略：按证据强度取最详细者，其余作为补充证据 |
| **6 位 vs 8 位写法** | `### 0x40DA30` 与 `### 0x0040DA30` 都有 | 归一化为 int 比较 |
| **`sub_XXXXXXXX` 符号名** | 台账 B87：`\\b` 对下划线失效 | 用 `(?<![0-9A-Za-z])` 负向后顾 |
| **LEGACY/OLD 文档** | `out/` 下 20 份 LEGACY + 4 份 OLD，内容可能过时但仍有独有证据 | 全部纳入，但标注来源等级 |

### ★ 这个质疑的真正价值

> **用户问的是「为什么用文档」，实际暴露的是「结论没有进入可查询层」。**

**这和我这一轮连踩的四个匹配错误是同一个根因：
我把 Markdown 当成了「唯一真相」，而工具链的其他部分（`documented_ea`、
覆盖统计、验收判断）只能靠正则去猜 Markdown 里写了什么。**

**→ 正确的架构是「Markdown 是权威源 + 结构化字段是查询接口」，
两者由抽取器保持同步，而不是让人和工具都去正则解析 Markdown。**
"""

if "补充记录 B102" not in t:
    p.write_text(t.rstrip() + ADD, encoding="utf-8")
    print("已追加 B102")
else:
    print("已存在")
