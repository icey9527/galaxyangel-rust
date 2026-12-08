# tools/_archive —— 一次性脚本归档

> **不要在这里新写脚本。** 这里只存**已完成使命但需要保留审计链**的历史脚本。
> **不要把这里的脚本当作可用工具。**

---

## 为什么归档而不是删除

这些脚本被历史报告当作「可复现命令」引用，删掉会让那些报告的复现步骤失效。
归档保留文件，同时从 `tools/` 主目录移开，避免误用。

---

## 目录结构

```
_archive/
├── README.md              ← 本文件
├── *.py                   ← 早期 Iks2DGrp 一次性取证脚本（5 个）
├── remap_oneoff/          ← remap 阶段的一次性脚本（90 个）
└── remap_iters/           ← 被新版本取代的迭代版本（4 个）
```

---

## 一、Iks2DGrp 早期脚本（5 个）

| 文件 | 曾用于 | 取代者 |
|---|---|---|
| `ida_iks2dgrp_dump.py` | 导出表/导入表/字符串转储 | `tools/ida_query.py` 的 `exports`/`imports`/`strings` |
| `ida_iks2dgrp_dec.py` | 反编译文字渲染第一批 | `tools/ida_query.py decompile` |
| `ida_iks2dgrp_dec2.py` | 反编译文本对象内部例程 | 同上 |
| `ida_iks2dgrp_dec3.py` | 反编译转义解析/字形缓存 | 同上 |
| `ida_iks2dgrp_rdata.py` | 转储 .rdata 字符串 | `tools/ida_query.py eval` |

**引用它们的历史报告**：`docs/12-Iks2DGrp-文字渲染.md`、`docs/38-IksSnd音频引擎.md`。

---

## 二、remap 一次性脚本（90 个，`remap_oneoff/`）

### 2.1 `_add_b*.py`（41 个）

**作用**：每个脚本把一段 Markdown 追加到 `04-核心结论台账.md` 的指定位置。

```python
# _add_b100.py 的典型结构
p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
ADD = """
## 结论 B100：...
"""
p.write_text(t + ADD, encoding="utf-8")
```

**全部已执行完毕** —— 台账 B18–B123 各节都在。
**保留原因**：审计链（哪个脚本生成了哪一节）。

**⚠️ 不要重跑** —— 会重复追加。

### 2.2 `_fix_*.py` / `_update_*.py`（14 个）

一次性修复脚本，如：
- `_fix_deadlock.py` —— 修批次派发死锁
- `_fix_doc_index.py` —— 修文档索引生成
- `_update_skill.py` —— 注入 SKILL 章节

**均已执行完毕，问题已修。保留作审计链。**

### 2.3 `_scan3d_*.py`（23 个）

**Iks3DGrp 的 D3DX/libpng/zlib 静态库边界认定**的一次性扫描族。

依赖 `docs/re_map/00-raw_inventory/_scan3d_*.json`（9 个中间产物，**仍在使用**）。

**注意**：`tools/remap/build.py` 的 `detect_3dgrp_scan_libset()` **仍读取
`_scan3d_libset.json`** —— 那是数据文件，不是脚本。**归档脚本不影响它。**

---

## 三、被取代的迭代版本（4 个，`remap_iters/`）

| 文件 | 保留的最终版 |
|---|---|
| `measure_libjpeg.py` | `verify/measure_libjpeg4.py` |
| `measure_libjpeg2.py` | 同上 |
| `measure_libjpeg3.py` | 同上 |
| `check_strict_coverage.py` | `verify/check_strict_coverage2.py` |

---

## 四、替代写法：用 `ida_query.py eval`，不要新建文件

**任何一次性取证需求，都用逃生舱，不要落盘成新脚本：**

```bash
export IDADIR='D:\idapro91'
export PYTHONPATH='D:\idapro91\idalib\python'

python tools/ida_query.py Iks2DGrp eval "
import idc
base = 0x62110000
for i in range(20):
    print(hex(base + i*4), idc.get_wide_dword(base + i*4))
"
```

`eval` 里可直接用 `idc / idautils / ida_funcs / ida_bytes / ida_name / ida_hexrays`。

**临时产物写 `_tmp/<你的名字>/`，只删自己的子目录。**

---

## 五、判据

| 情况 | 处理 |
|---|---|
| 被现有工具完全覆盖 | **归档** |
| 一次性、参数写死、只服务一个报告 | **归档** |
| 已完成使命（如 `_add_b*.py` 已写完台账） | **归档** |
| 被新版本取代的迭代版 | **归档** |
| 有独立价值、仍被调用 | 留 `tools/` |
