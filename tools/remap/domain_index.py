#!/usr/bin/env python3
"""Stage 1-A 功能域索引：按「游戏功能」而非「二进制」重组全部函数。

移植时最常问的是「音量曲线在哪」「滚轮处理在哪」，
而不是「IksSnd.dll 里第 300 个函数是什么」。
所以需要一份按功能域切的索引。

产出：
  docs/re_map/FUNC_DOMAINS.md      总览 + 每个功能域的函数清单
  docs/re_map/01-summaries/domains.json  机器可读
"""
from __future__ import annotations

import json
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SUM = ROOT / "docs" / "re_map" / "01-summaries" / "functions.summary.json"
OUT_MD = ROOT / "docs" / "re_map" / "FUNC_DOMAINS.md"
OUT_JSON = ROOT / "docs" / "re_map" / "01-summaries" / "domains.json"

DOMAINS = {
    "audio":     ("音频", "BGM / SE / 音量 / 淡入淡出 / DirectSound / ADPCM 解码"),
    "render2d":  ("2D 渲染", "GObj 对象 / 图像解码 / 混合模式 / 裁剪 / 绘制队列"),
    "anim":      ("序列帧动画", ".rat / .tan 帧序列 / SetEffect / 闪烁与倒三角"),
    "text":      ("文字渲染", "字库 / 排版 / 禁则 / ResetText / 打字机"),
    "ui_window": ("UI 窗口", "窗口创建 / 显示隐藏 / 布局 / 按钮 / 控件命中"),
    "input":     ("输入", "键鼠消息 / 滚轮 / 光标 / 焦点 / 快捷键"),
    "script_vm": ("脚本 VM", "scn 解析 / 指令分派 / 跳转 / 条件 / 变量"),
    "save_load": ("存档", "GAP0 / GAS1 / GameData / 快照 / 精确恢复"),
    "scene":     ("场景管理", "场景工厂 / 场景栈 / 模式切换 / 虚表回调"),
    "battle_3d": ("战斗 3D", "3D 渲染 / 矩阵 / SLG / Cutscene / 摄像机"),
    "archive":   ("资源容器", "pak / iidx / Z0 压缩 / 索引表"),
    "memory":    ("内存管理", "CMem 池 / 分配释放 / 缓冲区"),
    "timer":     ("计时器", "CMMTimer / 时钟 / 帧计时"),
    "config":    ("配置", "tbl 配置表 / ini / 分辨率 / 音量设置"),
    "crt":       ("运行库", "CRT / STL / 编译器生成（不移植）"),
    "unknown":   ("未分类", "暂无足够线索，待深挖"),
}


def main():
    d = json.loads(SUM.read_text(encoding="utf-8"))
    by_dom = defaultdict(list)
    for mod, mm in d["modules"].items():
        for f in mm["functions"]:
            by_dom[f["func_domain"]].append({**f, "module": mod})

    # 统计
    stat = []
    for dom, funcs in by_dom.items():
        biz = [f for f in funcs if f["kind"] == "business"]
        unnamed = [f for f in biz if f["old_name"].startswith("sub_")]
        stat.append({
            "domain": dom,
            "name": DOMAINS.get(dom, (dom, ""))[0],
            "desc": DOMAINS.get(dom, (dom, ""))[1],
            "total": len(funcs),
            "business": len(biz),
            "unnamed": len(unnamed),
            "opaque": sum(1 for f in funcs if f["confidence"] == "opaque"),
        })
    stat.sort(key=lambda x: -x["business"])

    # ---- 写 JSON ----
    js = {"schema": 1, "domains": {}}
    for s in stat:
        js["domains"][s["domain"]] = {
            **s,
            "functions": [
                {"module": f["module"], "ea": f["ea"], "size": f["size"],
                 "old_name": f["old_name"], "kind": f["kind"],
                 "summary": f["summary"], "confidence": f["confidence"],
                 "subsystem": f.get("subsystem", "")}
                for f in sorted(by_dom[s["domain"]], key=lambda x: (x["module"], x["ea_int"]))
            ],
        }
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.write_text(json.dumps(js, ensure_ascii=False, indent=1), encoding="utf-8")

    # ---- 写 Markdown ----
    L = ["# 功能域索引（按游戏功能检索）\n",
         "> 由 `tools/remap/domain_index.py` 从 `functions.summary.json` 生成。",
         "> **用途**：移植时按功能找函数，而不是按 DLL 翻地址。\n",
         "## 总览\n",
         "| 功能域 | 说明 | 总数 | business | 待命名 | 仍黑盒 |",
         "|---|---|---:|---:|---:|---:|"]
    for s in stat:
        L.append(f"| [`{s['name']}`](#{s['domain']}) | {s['desc']} | {s['total']} "
                 f"| {s['business']} | {s['unnamed']} | {s['opaque']} |")
    total_biz = sum(s["business"] for s in stat)
    L.append(f"| **合计** | | **{sum(s['total'] for s in stat)}** "
             f"| **{total_biz}** | **{sum(s['unnamed'] for s in stat)}** "
             f"| **{sum(s['opaque'] for s in stat)}** |")

    # 每个域详列
    for s in stat:
        dom = s["domain"]
        L += ["", f"## {dom}", "",
              f"**{s['name']}** — {s['desc']}", "",
              f"总 {s['total']} 个函数（business {s['business']}，"
              f"待命名 {s['unnamed']}，仍黑盒 {s['opaque']}）", ""]
        funcs = sorted(by_dom[dom], key=lambda x: (x["module"], x["ea_int"]))
        # 只列 business，库函数汇总
        biz = [f for f in funcs if f["kind"] == "business"]
        lib = len(funcs) - len(biz)
        if lib:
            L.append(f"> 另有 {lib} 个库/跳板函数已跳过。\n")
        L += ["| 模块 | VA | 大小 | 现名 | 摘要 |", "|---|---|---:|---|---|"]
        for f in biz[:200]:
            L.append(f"| `{f['module']}` | `{f['ea']}` | {f['size']} "
                     f"| `{f['old_name']}` | {f['summary']} |")
        if len(biz) > 200:
            L.append(f"\n> 其余 {len(biz)-200} 个见 `01-summaries/domains.json`。")
        L.append("")

    OUT_MD.write_text("\n".join(L), encoding="utf-8")
    print(f"wrote {OUT_MD.relative_to(ROOT)}")
    print(f"wrote {OUT_JSON.relative_to(ROOT)}")
    print()
    for s in stat:
        print(f"  {s['domain']:12s} {s['name']:8s} total={s['total']:5d} "
              f"biz={s['business']:5d} unnamed={s['unnamed']:5d} opaque={s['opaque']:5d}")


if __name__ == "__main__":
    main()
