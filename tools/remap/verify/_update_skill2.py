from pathlib import Path

p = Path(r"D:\ga_remake\.agents\skills\re-cataloging\SKILL.md")
t = p.read_text(encoding="utf-8")

ADD = """
---

## 5. 最终验收结果与五层口径（2026-12-08 收尾）

### 5.1 达成状态

```
业务函数总数              3,731
L1 有独立 ### 小节        3,731  (100.0%)   ← 严格口径
L2 仅结构级记录               0  (0.0%)
L0 完全没出现                 0  (0.0%)

事实层：10,349 函数（去重 10,347）
  library   5,430  (52.5%)
  business  3,732  (36.1%)
  thunk     1,187  (11.5%)

流水线六个脚本全部 exit=0
```

### 5.2 ★★★ 五层口径（比单一「有没有 ###」完整）

| 层 | 标准 | 当前 | 完美必需 |
|---|---|---:|---|
| L0 | `master.json` 有记录 | 10,349 | ✅ 已达 |
| L1 | 有独立 `###` 小节 | **3,731 (100%)** | ✅ 已达 |
| L2 | 有实质摘要（非套话） | ~3,400 (91%) | ✅ 必要 |
| L3 | 有证据级别标注 | **93.8%** | ✅ 必要 |
| L4 | 结构信息回填 `enriched.json` | **100% 记录 / 22% 有 key_offsets** | ✅ 已达（记录层面） |
| L5 | Rust 核销 | 151 (4.0%) | ❌ Stage 2 |

**「完美」= L0~L4 全达成。L5 属于移植阶段，不在建档范围。**

### 5.3 ★★★ 九类统计错误（本轮全部踩过，逐条记住）

| # | 类型 | 具体错误 | 解法 |
|---|---|---|---|
| 1 | 匹配 | 8 位补零搜 6 位标题，误报 29 个 | **复用主流程判据** |
| 2 | 匹配 | `\\b` 对 `sub_XXXXXXXX` 失效，误报 228 个 | 用 `(?<![0-9A-Za-z])` |
| 3 | 范围 | 只扫 `DONE-*.md`，漏 24 份 LEGACY/OLD | 与主流程同 glob |
| 4 | 匹配 | 用 8 位搜 6 位 | 归一化为 int 比较 |
| 5 | 定义 | 接受宽口径没追问「已建档」测的是什么 | **追问定义** |
| 6 | 视图 | grep 过滤视图当完整指令序列 | 取完整序列再归一化 |
| 7 | 归纳 | 「差 6」三方都错，正解 `N×4` | 大样本验证 |
| 8 | 正则 | wa7 三次正则错误，每次产出假结论 | **报出「N 个」前必须手 grep 样本验证** |
| 9 | **口径** | **把「全量统计」当「缺口统计」（376 个不可取证）** | **报数字必须同时报分子/分母/关系** |

### 5.4 强制规范（必须遵守）

**1. 任何「是否完成」的判断，必须使用产生该状态的那个工具**
```python
import sys; sys.path.insert(0, "tools/remap")
import pick_batch as P
done = P.documented_ea()      # ← 唯一可信口径
```

**2. 任何「N 个缺失/不一致」在报出前，必须先手 grep 一个样本验证正则**
（wa7 自己 3 次、我 4 次都是靠这个发现的）

**3. 任何「N 个 X」的陈述，必须有一个可重跑的脚本产出这个 N**
（wa6 靠记忆数「5 库 6 业务」错了两次）

**4. 任何数字在写进报告前，必须问：分子是什么？分母是什么？它和关心的指标什么关系？**
（376 个「不可取证」实际只有 1 个是业务函数）

**5. 改完文档必须重跑回填管道**
否则 `enriched.json` 落后，结构化存储里是隐形的。
```bash
python tools/remap/extract_summary.py
```

**6. 补档必须同时做事实核验**
```bash
python tools/remap/verify/check_size_claims.py      # 尺寸与 master.json 比对
python tools/remap/verify/check_strict_coverage.py  # 覆盖率
```

### 5.5 收尾工具清单

| 工具 | 用途 |
|---|---|
| `verify/check_true_coverage.py` | 用 `documented_ea()` 口径算覆盖率 |
| `verify/check_strict_coverage2.py` | **L1/L2/L0 三档严格口径** |
| `verify/classify_l2_gap.py` | L2 按 A/B/C/D 证据强度分级 |
| `verify/check_collision.py` | 跨模块 EA 碰撞 |
| `verify/check_size_claims.py` | **文档声称尺寸 vs master.json 真值** |
| `verify/normalize_tags.py` | 证据标签归一化 |
| `verify/gen_doc_index.py` | 建档文档总索引 |
| `extract_summary.py` | MD → `enriched.json` 抽取 |
| `query.py` | 富集数据查询 |

### 5.6 已知偏差（全部是精度问题，无覆盖问题）

| 项 | 数量 | 性质 |
|---|---:|---|
| `check_rule_consistency` 待人工复核 | 25 | 分类精度 |
| D3DX8 库函数漏判为 business | 7 | 分类精度 |
| 像素格式转换器漏判 | 10 | 分类精度（已裁定为库） |
| 跨模块碰撞 EA | 2 | 归属歧义 |
| 无证据标签的建档 | 278 (6.2%) | 文档质量 |
| `key_offsets` 仅 22% | — | 结构化字段稀疏 |

**★ 特别注意：「Iks3DGrp 376 个不可取证」不是偏差也不是缺口 ——
其中只有 1 个是业务函数且已建档，其余 367 个是库代码（不需要建档）。**

### 5.7 Iks3DGrp 取证铁律（第四次强调，最终版）

**Iks3DGrp 没有伪 C，具名导出函数在 asm 里以符号名作 proc 头，地址字符串完全不出现。**

```python
# 正确
i = asm.find('?OpenMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@PBD@Z proc near')

# 错误（0 命中）
i = asm.find('sub_10008320')      # 具名函数没有这个标签
i = asm.find('10008320')          # 地址串也不出现
```

**顺序**：
1. 查 `docs/re_map/01-summaries/Iks3DGrp.md` 拿 `old_name`
2. 按 `old_name` 搜 `<name> proc near`
3. **只有①②都失败才判 `unread`，并声明已尝试哪几种路径**

**实例**：`0x10013B40` 按地址搜 0 命中，按符号名
`?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z` 搜到 6 次。

### 5.8 伪 C 的 `this[N]` 规律（定案）

**`字节偏移 = N × 4`**（Hex-Rays 把 `this` 声明为 `_DWORD*` 的指针算术）

**前提**：只有 `this` 被声明为 `_DWORD*` / `int*` 时成立。
`CGMan *this` 这类有类型指针不适用（直接写字段名，不走 `this[N]`）。

**曾经的三方错误**：
- 我说「差 6」—— 错（不是常数）
- wa6 说「只有第一个成立」—— 配对错了
- wa1 说「差 6，3 个函数验证」—— 样本巧合

**正解**：`N × 4`，6/6 全中，跨函数验证 9 个字段也全中。
"""

if "## 5. 最终验收结果与五层口径" not in t:
    p.write_text(t.rstrip() + ADD, encoding="utf-8")
    print("SKILL 已更新")
else:
    print("已存在")
