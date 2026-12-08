# tools/_archive —— 一次性/过时脚本归档

> **不要在这里新写脚本。** 这里只存**已被取代但需要保留审计链**的历史脚本。

---

## 为什么归档而不是删除

这些脚本被 `docs/` 里的逆向报告当作「可复现命令」引用。
删掉文件会让那些报告的复现步骤失效，**破坏审计链**。

归档保留文件，同时把它们从 `tools/` 主目录移开，避免误用。

---

## 清单

| 文件 | 曾用于 | 取代者 | 归档日期 |
|---|---|---|---|
| `ida_iks2dgrp_dump.py` | 导出表/导入表/字符串转储 | `tools/ida_query.py` 的 `exports` / `imports` / `strings` | 2026-12-08 |
| `ida_iks2dgrp_dec.py` | 反编译文字渲染第一批 | `tools/ida_query.py decompile` | 2026-12-08 |
| `ida_iks2dgrp_dec2.py` | 反编译文本对象内部例程 | 同上 | 2026-12-08 |
| `ida_iks2dgrp_dec3.py` | 反编译转义解析/字形缓存 | 同上 | 2026-12-08 |
| `ida_iks2dgrp_rdata.py` | 转储 .rdata 字符串 | `tools/ida_query.py eval` | 2026-12-08 |

**引用它们的历史报告**：`docs/12-Iks2DGrp-文字渲染.md`、`docs/38-IksSnd音频引擎.md`。

---

## 替代写法

**任何一次性取证需求，都不要新建脚本，用 `eval` 逃生舱：**

```bash
export IDADIR='D:\idapro91'
export PYTHONPATH='D:\idapro91\idalib\python'

python tools/ida_query.py Iks2DGrp eval "
import idc
base = 0x6211_0000
for i in range(20):
    print(hex(base + i*4), idc.get_wide_dword(base + i*4))
"
```

`eval` 里可以直接用 `idc / idautils / ida_funcs / ida_bytes / ida_name / ida_hexrays`。

---

## 判据：什么时候该归档

- **被现有工具完全覆盖** → 归档
- **一次性、参数写死、只服务一个报告** → 归档
- **有独立价值、仍在被调用** → 留在 `tools/`
