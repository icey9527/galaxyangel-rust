"""给「不合规但内容有价值」的文件加角色标注，避免被误当主档。

★ 现状：
  `DONE-ck-eecc78c955b6-Iks2DGrp-com-getter-addref-forwarder.md`（5225 B）
  缺逐 EA `###` 小节，但 wa7 说它是「补遗」且有 4 项主档没有的证据：
    1. `+0x30` 是子对象引用计数（靠 `sub_620B06E1`/`sub_620B772C` 的 inc/dec 定死）
    2. 类布局反推（`+0x00/+0x08/+0x10~18/+0x1C/+0x40~0x50`）
    3. `__stdcall` 而非 `__thiscall`（`retn 8`）
    4. 同族转发器对照表

  该批次 28 个 EA 已 100% 覆盖（3 份文件互补），所以这份不需要补小节，
  只需要在文件头明确「这是补遗，主档是 d3dx8_forwarder_final.md」。
"""
from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\02-batches\out\DONE-ck-eecc78c955b6-Iks2DGrp-com-getter-addref-forwarder.md")
t = p.read_text(encoding="utf-8")

HEADER = """# ⚠️ 这是**补遗**，不是主档

> **主档请看**：`DONE-ck-eecc78c955b6-Iks2DGrp-d3dx8_forwarder_final.md`（28 个 EA 全覆盖）
>
> **本文件定位**：只保留主档没有的 4 项独立证据。
> 因是补遗性质，**不含逐 EA `###` 小节** —— 这是有意的，不是遗漏。
>
> **批次状态**：`eecc78c955b6` 的 28 个 EA 已 100% 覆盖（主档 + 本补遗 + 另 1 份）。

---

"""

if "这是**补遗**，不是主档" not in t:
    p.write_text(HEADER + t, encoding="utf-8")
    print("已加补遗标注")
else:
    print("已存在")
