# tools/ 清理与收敛方案

> **状态**：✅ **已执行**（2026-12-08）
> **日期**：2026-12-08
> **背景**：用户指出 `tools/` 堆了 43 个脚本，其中大量临时/重复工具

---

## 一、★ 现状：远不止 43 个，子目录才是大头

**我第一次只看了 `tools/*.py` 这一层（32 个），漏掉了子目录。**

**完整的 `tools/` 树：**

| 位置 | 文件数 | 性质 |
|---|---:|---|
| `tools/*.py` | 32 | 混合 |
| `tools/remap/*.py` | 41 | **23 个 `_scan3d_*` 一次性族** |
| `tools/remap/verify/*.py` | 138 | **90 个下划线一次性脚本** |
| `tools/ghidra_scripts/` | 1 | 新，保留 |
| `tools/_archive/` | 5 | 本次归档 |
| **合计** | **~217** | |

**`_scan3d_*.py` 与 `_add_b*.py` 各成一族，都是完成使命的一次性脚本。**

---

## 二、★ 核心问题：取证类工具严重重复

### 2.1 我本轮犯的错

**用户问「能不能用 Ghidra」，我直接写了两个新工具：**
- `tools/ghidra_query.py` + `tools/ghidra_scripts/ghidra_query.java`（新，有价值）
- `tools/idalib_query.py`（**新，但完全重复**）

**而 `tools/ida_query.py` 早就存在，且比我的更强：**

| 能力 | `ida_query.py`（已存在） | `idalib_query.py`（我新写的） |
|---|---|---|
| 函数列表 | ✅ `funcs` | ❌ |
| 导出表 | ✅ `exports` | ❌ |
| 导入表 | ✅ `imports` | ❌ |
| 字符串 | ✅ `strings --min 4` | ❌ |
| 反编译 | ✅ `decompile` | ✅ `dec` |
| 反汇编 | ✅ `disasm --count` | ✅ `dis` |
| 读数据 | ✅ **`eval` 逃生舱可做任何事** | ✅ `data` |
| 交叉引用 | ✅ `xrefs` | ✅ `xrefs` |
| 调用图 | ✅ `callgraph --depth` | ❌ |
| 逃生舱 | ✅ **`eval "任意 Python"`** | ❌ |

**→ 我的 `idalib_query.py` 是纯粹的重复劳动，应当删除。**

**根因**：**没有先 `ls tools/` 就动手。** 与「表边界靠肉眼定」是同一类错误——
**没有先确认现有资产边界。**

### 2.2 早期一次性脚本（5 个，可删）

| 文件 | 用途 | 为何可删 |
|---|---|---|
| `ida_iks2dgrp_dec.py` | 反编译 Iks2DGrp 文字渲染 | `ida_query.py decompile` 覆盖 |
| `ida_iks2dgrp_dec2.py` | 同上，第二批 | 同上 |
| `ida_iks2dgrp_dec3.py` | 同上，第三批 | 同上 |
| `ida_iks2dgrp_dump.py` | 导出表/导入表/字符串 | `ida_query.py exports/imports/strings` 覆盖 |
| `ida_iks2dgrp_rdata.py` | 转储 .rdata 字符串 | `ida_query.py eval` 覆盖 |

**共同特征**：都写死了 `Iks2DGrp.dll` 路径、输出到 `target/re/`、是**早期摸底阶段的一次性脚本**。
**注意**：`ida_iks2dgrp_dec.py` 和 `_dump.py` 各被引用 1-2 处（文档里提过），删前要改文档。

### 2.3 仍在用的老工具（保留）

| 文件 | 引用数 | 判断 |
|---|---:|---|
| `ida_decompile.py` | 2 | **保留** —— 批量全量导出 `ida_pseudo/*.c`，`ida_query.py` 不做批量 |
| `ida_dump.py` | 3 | **保留** —— 批量导出 `functions.master.json`（唯一事实源） |
| `ida_query.py` | 1 | **保留** —— 单点查询主力，**应收敛所有查询需求** |

---

## 三、★ 死代码（0 引用，3 个）

| 文件 | 判断 |
|---|---|
| `ida_iks2dgrp_rdata.py` | **删** —— 被 §2.2 覆盖 |
| `rev_cleanup.py` | **先查** —— `rev_*` 系列是逆向数据库维护，可能是备用 |
| `stat_rat_priority.py` | **先查** —— 统计脚本，可能是一次性 |

---

## 四、收敛方案

### 方案 A（推荐）：三入口模型

**把所有取证需求收敛到三个入口，删掉其余：**

```
tools/
├── ids_query.py       ← 单点查询（idalib）  【保留现有 ida_query.py，改名可选】
├── ghidra_query.py    ← 第二意见（Ghidra）  【本轮新增，保留】
├── ida_decompile.py   ← 批量导出伪 C        【保留】
├── ida_dump.py        ← 批量导出函数清单    【保留】
└── ...
```

**规则（写进 SKILL）：**
1. **单点查询一律用 `ida_query.py`**，不要新写脚本
2. `ida_query.py eval "任意 Python"` 是逃生舱 —— **任何一次性需求都用它，不落盘成新文件**
3. **只有在需要批量（全库导出）时**才写新的 `ida_*.py`
4. Ghidra 只用于**结论存疑时的第二意见**

### 方案 B：什么都不动

**代价**：继续堆积。下次有人要查一个东西，还是会写第 44 个脚本。

---

## 五、执行结果

### 第一批：✅ 已删（1 个）

```
git rm tools/idalib_query.py          # 我的重复劳动
```

**引用已全部修正**：SKILL.md / 09-交接说明.md / 10-游戏模式总表.md / 04-核心结论台账.md 各 1 处。

### 第二批：✅ 已归档（5 个）

**没有直接删** —— 它们被 `docs/12-Iks2DGrp-文字渲染.md` 当作「可复现命令」引用，
删掉会破坏审计链。移到 `tools/_archive/`，附 README 说明取代者：

```
tools/_archive/ida_iks2dgrp_dec.py
tools/_archive/ida_iks2dgrp_dec2.py
tools/_archive/ida_iks2dgrp_dec3.py
tools/_archive/ida_iks2dgrp_dump.py
tools/_archive/ida_iks2dgrp_rdata.py
tools/_archive/README.md
```

### 第三批：✅ 查证后保留（2 个）

| 文件 | 结论 |
|---|---|
| `rev_cleanup.py` | **保留** —— 逆向数据库维护工具，有实际用途 |
| `stat_rat_priority.py` | **保留** —— 统计 .rat priority 分布，有明确问题背景 |

**之前判断为「死代码」是错的：0 引用不等于没用，可能只是没写进文档。**

### 第四批：✅ 子目录大清理（99 个归档）

**这是真正的大头，我第一次完全漏了。**

| 类别 | 数量 | 去向 |
|---|---:|---|
| `_add_b*.py`（写台账章节） | 41 | `_archive/remap_oneoff/` |
| `_fix_*.py` / `_update_*.py` | 14 | 同上 |
| `_scan3d_*.py`（3D 库边界扫描族） | 23 | 同上 |
| 其余 verify 下划线脚本 | 12 | 同上 |
| 被取代的迭代版本 | 4 | `_archive/remap_iters/` |
| Iks2DGrp 早期脚本 | 5 | `_archive/` |

**验证：**
- `check_consistency.py` / `check_collision.py` / `check_doc_compliance.py` / `gen_doc_index.py` 全部正常
- `build.py` 读取的是 `_scan3d_libset.json`（**数据文件，仍在**），不依赖被归档的脚本
- **零断链**

### 第五批：✅ 文档已更新

- SKILL §7.5 三入口模型 + §7.6 「写新工具前必须先查」
- `09-交接说明.md` 已加引用
- `tools/_archive/README.md` 归档说明（含「不要重跑 `_add_b*.py`」警告）

---

## 七、★ 最终数字

```
清理前  ~217 个脚本
清理后    88 个工具 + 99 个归档
```

| 位置 | 清理前 | 清理后 |
|---|---:|---:|
| `tools/*.py` | 32 | 26 |
| `tools/remap/*.py` | 41 | 18 |
| `tools/remap/verify/*.py` | 138 | 44 |
| `_archive/` | 0 | 99 |

---

## 六、★ 防复发规矩

> **写任何新工具之前，先 `ls tools/` + `rg '<需求关键词>' tools/`。
> 现有工具能做 → 用现有工具；能做一部分 → 扩展现有工具；
> 只有确实做不到才新建。**

**这条与「表边界」是同一类：先确认已有结构边界，再动手。**
