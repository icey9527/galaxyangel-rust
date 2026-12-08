"""把 BUG1 的关键函数结论回填进 functions.summary.json。

BUG1.md 是长文而非标准 `### 0x...` 格式，通用解析器抓不到，单独处理。
回填的是「滚轮链路」上的核心函数，让后续代理能按地址搜到结论。
"""
import json
from collections import Counter
from pathlib import Path

ROOT = Path(r"D:\ga_remake")
SUM = ROOT / "docs" / "re_map" / "01-summaries" / "functions.summary.json"

FINDINGS = [
    ("0x4048E0", "CAdvScene_OnMouseWheel",
     "★ Bug #1 的真正滚轮实现。基类 IksApp!0x620E1980 是 3 字节空壳，本函数是 EXE 覆写。"
     "流程：test [this+0x344]&1 → 取 [this+0x314] 判空 → 取 [this+0x310]（0x2C 字节节点"
     "循环链表哨兵）→ [node+0x18] 得场景对象 → call 该对象 vtable[+0x54]（=0x418140 滚轮入队）。"
     "参数 4 个（nFlags/zDelta/pt.x/pt.y），ret 0x10。",
     "int __thiscall CAdvScene::OnMouseWheel(UINT nFlags, short zDelta, POINT pt)"),
    ("0x418140", "CAdvScene_WheelEnqueue",
     "滚轮事件入队（ret 0x10）。是 0x4048E0 转发到的 vtable[+0x54] 槽。"
     "入队后由帧内 0x418180 / 0x418210 消费。",
     "int __thiscall (UINT nFlags, short zDelta, POINT pt)"),
    ("0x44DFA0", "CAdvScene_ScrollConsume",
     "★ 真正改变滚动量的地方：pos += zDelta * 0.001f。"
     "系数常量在 0x4D41C8 = 0x3A83126F = 0.0010000000474974513 (f32)。"
     "作用的滚动子对象在 scene+0x50。",
     "void __thiscall (short zDelta)"),
    ("0x4164D0", "CAdvScene_Ctor",
     "场景对象构造函数。★ 关键：0x4165DB 处 `mov dword ptr [esi], 0x4D415C` 安装虚表，"
     "这是确定虚表基址的黄金证据。由场景工厂 0x405C70 的 scene id==2 分支调用"
     "（new(0x3ACC) + 本 ctor）。",
     "CAdvScene *__thiscall CAdvScene::CAdvScene()"),
    ("0x620E1980", "CAppFrame_OnMouseWheel_Stub",
     "★ 空壳 IMPORTANT：仅 3 字节 `ret 0x10`，位于 IksApp 虚表 0x620F7294[+0x4C]。"
     "基类有意留空，由 GA_chs.exe 的 0x4048E0 覆写。"
     "★ 不要把它当 bug —— 滚轮并不在这里丢失。",
     "int __thiscall CAppFrame::OnMouseWheel(UINT, short, POINT)"),
    ("0x620E1410", "CAppFrame_MsgProc",
     "主窗口消息分派器。3 张 switch 跳转表（A:0x1730/B:0x1760/C:0x1804，"
     "索引字节表在 0x174C/0x177C/0x1838），共 25 个 case。"
     "case 0x20A (WM_MOUSEWHEEL) → call [vptr+0x4C]。",
     "LRESULT __thiscall CAppFrame::MsgProc(HWND, UINT, WPARAM, LPARAM)"),
]

s = json.loads(SUM.read_text(encoding="utf-8"))


def norm(ea: str) -> str:
    """地址归一化：'0x4048E0' / '0x4048e0' / '0X4048E0' 统一成 int 再比。"""
    return str(int(ea, 16))


idx = {}
for mod, mm in s["modules"].items():
    for f in mm["functions"]:
        idx[norm(f["ea"])] = (mod, f)

updated = 0
for ea, name, summary, sig in FINDINGS:
    key = norm(ea)
    if key not in idx:
        print("  [未找到]", ea)
        continue
    mod, f = idx[key]
    f["new_name"] = name
    f["summary"] = summary
    f["signature"] = sig
    f["confidence"] = "verified"
    f["evidence_kind"] = "ASM-VERIFIED"
    f["batch"] = "BUG1"
    updated += 1
    print("  [OK] %s %-30s (%s)" % (ea, name, mod))

for mod, mm in s["modules"].items():
    mm["counts"] = dict(Counter(f["confidence"] for f in mm["functions"]))
tot = Counter()
for mm in s["modules"].values():
    tot.update(mm["counts"])
print("\n全盘置信度:", dict(tot))
SUM.write_text(json.dumps(s, ensure_ascii=False, indent=1), encoding="utf-8")
print("回填 %d 个" % updated)
