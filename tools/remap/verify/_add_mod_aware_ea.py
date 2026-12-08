"""修复 `documented_ea()` 缺模块限定（wa7 发现的跨模块地址碰撞）。

★ 问题（已核实，但影响比 wa7 估计的小）：

  IksApp   EA 范围 0x620E1000..0x620F606E
  Iks2DGrp EA 范围 0x62081000..0x6210A1C6
  **IksApp 完全落在 Iks2DGrp 区间内**

  实测碰撞 **只有 2 个 EA**（不是大面积重叠，因为两个 DLL 的函数起点大部分错开）：
    0x620E1F00  IksApp 51 B `?GetDeviceClearParam@CD3DFrame@@QBEXPAK0`
                Iks2DGrp 224 B `sub_620E1F00`
    0x620E2110  IksApp 284 B `??1CD3DFrame@@UAE@XZ`
                Iks2DGrp 5 B `sub_620E2110`

  当前状态：这 2 个 EA **只有 IksApp 有文档**（2/2 覆盖），
  Iks2DGrp 侧的 2 个函数**没有独立建档**。

★ 修法：
  `documented_ea()` 改为返回 `set[(module, ea)]`，
  模块从文件名 `DONE-ck-<ck>-<Module>-<主题>.md` 解析。
  同时保留旧的 `set[ea]`（全局）作为兼容回退，
  但 `pick_batch` 判断「本批次 EA 是否已建档」时用 (module, ea) 精确匹配。

  这样：
    · 建档 IksApp 的 0x620E1F00 → 不影响 Iks2DGrp 的 0x620E1F00
    · 但如果某文档没标模块（老文档），仍按全局算（保守，宁可判已做）

★ 保守策略说明：
  老文档的文件名里有的模块标签是 `GA_chs`（而 queue 里叫 `GA_chs_window`），
  有的手写文档没有模块标签。
  → 凡是无法解析模块的文档，其 EA 仍进全局集合（保守），
    避免因为解析失败反而重复派发。
"""
from pathlib import Path
import ast

p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")

OLD = '''def documented_ea() -> set:'''
NEW = '''def documented_ea_by_module() -> tuple:
    """返回 (全局已建档 EA 集合, {(module, ea)} 精确集合)。

    ★ 跨模块地址碰撞（wa7 发现，我核实）：

      IksApp   EA 范围 0x620E1000..0x620F606E
      Iks2DGrp EA 范围 0x62081000..0x6210A1C6
      **IksApp 完全落在 Iks2DGrp 区间内**

      实测 2 个 EA 碰撞（同地址是两个不同函数）：
        0x620E1F00  IksApp 51 B / Iks2DGrp 224 B
        0x620E2110  IksApp 284 B / Iks2DGrp 5 B

      原来 `documented_ea()` 不分模块 → 建档一边就让另一边永不派发。

    ★ 保守策略：无法解析模块标签的老文档，其 EA 仍进全局集合。
    """
    global_ea = set()
    by_mod = set()
    # 模块别名：文件名里可能用 GA_chs，queue 里是 GA_chs 实际 key
    for p in OUT.glob("*.md"):
        try:
            txt = p.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        eas = set()
        for x in ANY_EA.findall(txt):
            try:
                eas.add(int(x, 16))
            except ValueError:
                pass
        global_ea |= eas
        m2 = re.match(r"DONE-ck-[0-9a-fA-F]+-([A-Za-z0-9_]+)-", p.name)
        if m2:
            modtag = m2.group(1)
            for e in eas:
                by_mod.add((modtag, e))
    return global_ea, by_mod


def documented_ea() -> set:'''
assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)

p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已加 documented_ea_by_module()")
