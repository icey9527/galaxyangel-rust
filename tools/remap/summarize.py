#!/usr/bin/env python3
"""Stage 1-A 基线摘要：给**每一个**函数自动生成一句话摘要。

设计原则（不靠模型，纯证据驱动）：
  1. 每个函数都要有 summary —— 先消灭「黑盒」，保证重构时没有未知函数；
  2. 摘要只写**能从证据推出来的**，绝不编造语义；
  3. 置信度分级：`certain`（有符号名/导出名）/ `evidence`（有字符串或调用线索）/ `opaque`。
  4. Stage 1-B 会由模型对重点函数做深度命名，覆盖这里的 `opaque`/`evidence`。

产出：
  docs/re_map/01-summaries/functions.summary.json   （ea -> summary/confidence/evidence）
  docs/re_map/01-summaries/<模块>.md                （人读）
  docs/re_map/PROGRESS.md                          （总进度）

用法：
  python tools/remap/summarize.py --stats
  python tools/remap/summarize.py --all
"""
from __future__ import annotations

import argparse
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INV = ROOT / "docs" / "re_map" / "00-raw_inventory"
OUT = ROOT / "docs" / "re_map" / "01-summaries"
MASTER = INV / "functions.master.json"

ORDER = ["IksBase", "IksApp", "IksSnd", "Iks2DGrp", "Iks3DGrp", "GA_chs_window"]

# ---------------------------------------------------------------------------
# 功能域分类（供移植时按「游戏功能」而非「二进制」检索）
# 判定顺序：先虚表/类名，再字符串，再调用邻居，最后地址区间
# ---------------------------------------------------------------------------
FUNC_DOMAINS = {
    "audio":      ("音频", "BGM/SE/音量/淡入淡出/DirectSound/ADPCM"),
    "render2d":   ("2D渲染", "GObj/CMem图像/混合模式/裁剪/绘制队列"),
    "anim":       ("序列帧动画", ".rat/.tan 帧序列/SetEffect/闪烁倒三角"),
    "text":       ("文字渲染", "字库/排版/禁则/ResetText/打字机"),
    "ui_window":  ("UI窗口", "窗口创建/显示隐藏/布局/按钮/控件"),
    "input":      ("输入", "键鼠消息/滚轮/光标/焦点/快捷键"),
    "script_vm":  ("脚本VM", "scn解析/指令分派/跳转/条件/变量"),
    "save_load":  ("存档", "GAP0/GAS1/GameData/快照/恢复"),
    "scene":      ("场景管理", "场景工厂/场景栈/模式切换/虚表回调"),
    "battle_3d":  ("战斗3D", "3D渲染/矩阵/SLG/Cutscene/摄像机"),
    "archive":    ("资源容器", "pak/iidx/Z0压缩/索引表"),
    "memory":     ("内存管理", "CMem池/分配释放/缓冲区"),
    "timer":      ("计时器", "CMMTimer/时钟/帧计时"),
    "config":     ("配置", "tbl配置表/ini/分辨率/音量设置"),
    "crt":        ("运行库", "CRT/STL/编译器生成代码"),
    "unknown":    ("未分类", "暂无足够线索"),
}

# 类名 → 功能域
CLASS_DOMAIN = {
    "CDS": "audio", "CMusic": "audio", "CMMTimer": "timer", "CTimeCounter": "timer",
    "CMem": "memory", "CIdxRead": "archive", "CDShow": "render2d",
    "CGMan": "render2d", "CD3DCursor": "battle_3d",
    "CAppFrame": "scene", "CD3DFrame": "scene",
}

# 字符串特征 → 功能域（按优先级）
STR_DOMAIN_RULES = [
    (r"\.tan\b", "anim"),
    (r"\.rat\b|\.t32\b|\.t16\b|\.tbm\b", "render2d"),
    (r"\.wav\b|\.pcm\b|DirectSound|DSOUND|SetVolume|Fade", "audio"),
    (r"\.scn\b|Scenario|\\\\Exit|\\\\Jump", "script_vm"),
    (r"\.pak\b|\.iidx\b|\.p00\b", "archive"),
    (r"\.tbl\b|\.ini\b", "config"),
    (r"GAP0|GAS1|SAVEDATA|SaveData", "save_load"),
    (r"WM_|MOUSEWHEEL|MOUSEMOVE|KEYDOWN|CURSOR", "input"),
]

# 虚表 → 功能域（实测过的）
VT_DOMAIN = {
    "off_620F7294": "scene",   # IksApp CAppFrame 消息分发
    "off_620F7398": "scene",   # IksApp CD3DFrame 派生
}

# ---------------------------------------------------------------------------
# MSVC 装饰名解析 —— 有符号名的函数直接能读出语义，这是最可靠的一层
# ---------------------------------------------------------------------------
CLS_RE = re.compile(r"^\?\??[0-9]?([A-Za-z_]\w*)@")   # ?Foo@Class@@...
FUNC_RE = re.compile(r"^\?([A-Za-z_]\w*)@([A-Za-z_]\w*)@")  # ?SetVolume@CDS@@
DTOR_RE = re.compile(r"^\?\?1([A-Za-z_]\w*)@")
CTOR_RE = re.compile(r"^\?\?0([A-Za-z_]\w*)@")
ASSIGN_RE = re.compile(r"^\?\?4([A-Za-z_]\w*)@")

# Win32 API 常见前缀 → 中文语义
API_HINTS = [
    (r"^DirectSound", "DirectSound 设备操作"),
    (r"^CloseHandle$|^CreateEvent|^SetEvent|^WaitFor", "事件/同步对象操作"),
    (r"^mmio", "RIFF/WAV 文件 IO（WINMM 多媒体 IO）"),
    (r"^acm", "ACM 音频流编解码"),
    (r"^GetAsyncKeyState|^GetKeyState", "键盘/鼠标按键状态查询"),
    (r"^SetCursor|^ShowCursor|^LoadCursor", "鼠标光标操作"),
    (r"^CreateWindow|^RegisterClass|^ShowWindow|^DestroyWindow", "窗口创建/显示"),
    (r"^GetClientRect|^GetWindowRect|^ScreenToClient|^ClientToScreen", "窗口坐标换算"),
    (r"^EnterCriticalSection|^LeaveCriticalSection|^InitializeCritical", "临界区同步"),
    (r"^Interlocked", "原子计数操作"),
    (r"^HeapAlloc|^HeapFree|^VirtualAlloc|^VirtualFree", "内存分配/释放"),
]

# 字符串线索 → 领域
DOMAIN_HINTS = [
    (r"\.(rat|t32|t16|tbm)$", "2D 图像资源"),
    (r"\.(tan)$", "序列帧动画资源"),
    (r"\.(tbl)$", "配置表"),
    (r"\.(pak|p00|iidx)$", "资源容器"),
    (r"\.(wav|pcm)$", "音频资源"),
    (r"\.(scn)$", "剧情脚本"),
    (r"DirectSound|DSOUND|SetVolume|Fade", "DirectSound 音频"),
    (r"\.scn|Scenario", "脚本解析"),
    (r"%s%s|%s%d|%03d", "字符串格式化/资源名拼接"),
    (r"\.dat|\.ini", "配置文件读写"),
]


def parse_msvc_name(name: str) -> dict | None:
    """从 MSVC 装饰名里读出 类名/方法名。做不出来返回 None。"""
    m = CTOR_RE.match(name)
    if m:
        return {"cls": m.group(1), "method": f"~{m.group(1)}构造".replace("~", ""), "kind": "ctor"}
    m = DTOR_RE.match(name)
    if m:
        return {"cls": m.group(1), "method": f"{m.group(1)} 析构", "kind": "dtor"}
    m = ASSIGN_RE.match(name)
    if m:
        return {"cls": m.group(1), "method": f"{m.group(1)} operator=", "kind": "assign"}
    m = FUNC_RE.match(name)
    if m:
        return {"cls": m.group(2), "method": m.group(1), "kind": "method"}
    # 全局函数 ?Name@@YA...
    m = re.match(r"^\?([A-Za-z_]\w*)@@YA", name)
    if m:
        return {"cls": "", "method": m.group(1), "kind": "global"}
    # 纯 thiscall 名 Class::Method
    m = re.match(r"^([A-Za-z_]\w*)::([A-Za-z_]\w*)", name)
    if m:
        return {"cls": m.group(1), "method": m.group(2), "kind": "method"}
    return None


def domain_from_strings(strs: list[str]) -> str | None:
    for s in strs:
        for pat, dom in DOMAIN_HINTS:
            if re.search(pat, s, re.I):
                return dom
    return None


def domain_of(rec: dict, mod: str) -> str:
    """判定功能域。顺序：kind → 虚表 → 类名 → 字符串 → API → 模块兜底。"""
    kind = rec.get("kind", "business")
    if kind == "library":
        return "crt"

    name = rec.get("export_name") or rec["old_name"]
    strs = rec.get("string_refs") or []
    apis = rec.get("apis") or []
    vts = rec.get("vtable") or []

    # 1. 虚表
    for v in vts:
        base = v.split("[")[0]
        if base in VT_DOMAIN:
            return VT_DOMAIN[base]

    # 2. 类名
    p = parse_msvc_name(name)
    if p and p["cls"] in CLASS_DOMAIN:
        return CLASS_DOMAIN[p["cls"]]
    # 2.1 方法名关键词（类名没命中时）
    if p and p["method"]:
        m = p["method"].lower()
        if any(k in m for k in ("volume", "wave", "music", "fade", "sound", "bgm", "se")):
            return "audio"
        if any(k in m for k in ("mouse", "key", "cursor", "wheel", "input")):
            return "input"
        if any(k in m for k in ("window", "wnd", "paint", "draw", "rect", "button")):
            return "ui_window"
        if any(k in m for k in ("script", "scenario", "command", "jump", "exit", "flag")):
            return "script_vm"
        if any(k in m for k in ("save", "load", "gamedata", "snapshot")):
            return "save_load"
        if any(k in m for k in ("rat", "tan", "anim", "frame", "effect")):
            return "anim"
        if any(k in m for k in ("text", "font", "string", "char", "glyph")):
            return "text"
        if any(k in m for k in ("timer", "clock", "tick", "time")):
            return "timer"

    # 3. 字符串特征
    for s in strs:
        for pat, dom in STR_DOMAIN_RULES:
            if re.search(pat, s, re.I):
                return dom

    # 4. API 特征（信息量很大）
    if apis:
        joined = " ".join(a.split("!")[-1] for a in apis)
        API_DOMAIN_RULES = [
            (r"DirectSound|GetVolume|SetVolume", "audio"),
            (r"mmio|acmStream|waveOut|waveIn", "audio"),
            (r"GetAsyncKeyState|GetKeyState|SetCursor|ShowCursor|GetCursorPos"
             r"|WM_|PostMessage|SendMessage", "input"),
            (r"CreateWindow|RegisterClass|ShowWindow|DestroyWindow|SetWindowPos"
             r"|InvalidateRect|BeginPaint|EndPaint|GetDC", "ui_window"),
            (r"EnterCriticalSection|LeaveCriticalSection|InitializeCritical"
             r"|Interlocked", "scene"),
            (r"HeapAlloc|HeapFree|VirtualAlloc|VirtualFree|GlobalAlloc", "memory"),
            (r"CreateFile|ReadFile|WriteFile|SetFilePointer|mmioOpen", "archive"),
            (r"CreateThread|WaitForSingleObject|SetEvent", "timer"),
            (r"GetModuleFileName|GetCommandLine|GetEnvironment", "config"),
        ]
        for pat, dom in API_DOMAIN_RULES:
            if re.search(pat, joined):
                return dom

    # 5. 模块兜底
    fallback = {
        "IksSnd": "audio",
        "Iks3DGrp": "battle_3d",
        "Iks2DGrp": "render2d",
        "IksBase": "memory",
        "IksApp": "scene",
        "GA_chs_window": "unknown",
    }
    # 6. GA_chs_window 太大，按地址区间细分
    if mod == "GA_chs_window":
        ea = rec["ea_int"]
        if 0x401000 <= ea < 0x402000:
            return "ui_window"
        if 0x41A000 <= ea < 0x422000:
            return "script_vm"
        if 0x422000 <= ea < 0x42C000:
            return "ui_window"
        if 0x470000 <= ea < 0x4A0000:
            return "battle_3d"

    return fallback.get(mod, "unknown")


def summarize(rec: dict, mod: str) -> tuple[str, str, list[str]]:
    """返回 (summary, confidence, evidence_list)。

    置信度口径：
      certain  — 有 MSVC 符号名或导出名，语义可直接读出
      evidence — 有字符串引用 / 虚表槽位 / 调用线索，可推断领域
      opaque   — business 函数但无任何线索，需要 Stage 1-B 深挖
      library  — IDA FLIRT 识别的库函数，**不需要命名**
      thunk    — 纯跳板，**不需要命名**
    """
    kind = rec.get("kind", "business")
    name = rec.get("export_name") or rec["old_name"]
    size = rec["size"]
    vt = rec.get("vtable") or []
    strs = rec.get("string_refs") or []
    callers = rec.get("callers") or []
    callees = rec.get("callees") or []
    ev: list[str] = []

    # ---- 0. 库函数 / 跳板：直接归类，不参与命名统计 ----
    if kind == "library":
        # 若能读出 MSVC 名字，仍给个可读摘要
        p = parse_msvc_name(name)
        if p and p["method"]:
            return f"[库] {p['cls']+'::' if p['cls'] else ''}{p['method']}", "library", [
                f"FLIRT 库函数，符号名 {name}"]
        return f"[库] CRT/STL 运行库代码（{size}B）", "library", ["IDA FLIRT 识别为库函数"]
    if kind == "thunk":
        return f"[跳板] 转发到目标函数（{size}B）", "thunk", ["纯跳转桩"]

    # ---- 1. 有符号名：最可靠 ----
    p = parse_msvc_name(name)
    if p and p["kind"] in ("method", "ctor", "dtor", "assign", "global"):
        cls = p["cls"]
        meth = p["method"]
        if p["kind"] == "ctor":
            s = f"{cls} 构造函数"
        elif p["kind"] == "dtor":
            s = f"{cls} 析构函数"
        elif p["kind"] == "assign":
            s = f"{cls} 赋值运算符"
        elif cls:
            s = f"{cls}::{meth}"
        else:
            s = f"{meth}()"
        ev.append(f"符号名 {name}")
        if vt:
            ev.append(f"虚表槽 {vt[0]}")
            s += f"（虚表槽 {vt[0]}）"
        if strs:
            dom = domain_from_strings(strs)
            if dom:
                s += f" — 涉及{dom}"
                ev.append(f"字符串 {strs[0][:30]}")
        return s, "certain", ev

    # ---- 2. sub_* ：靠证据推 ----
    clues = []
    apis = rec.get("apis") or []
    if apis:
        # API 名本身信息量很大：DirectSound/ShowCursor/mmio 等
        shown = ", ".join(a.split("!")[-1] for a in apis[:4])
        hint = _api_domain_hint(apis)
        clues.append(f"调用 {shown}" + (f"（{hint}）" if hint else ""))
    if vt:
        clues.append(f"虚表槽 {vt[0]}")
    if strs:
        dom = domain_from_strings(strs)
        if dom:
            clues.append(f"涉及{dom}（`{strs[0][:28]}`）")
        else:
            clues.append(f"引用字符串 `{strs[0][:28]}`")
    if callees:
        clues.append(f"调用 {len(callees)} 个内部函数")
    if callers:
        clues.append(f"被 {len(callers)} 处调用")
    else:
        clues.append("无内部调用者（入口/回调/导出）")

    # 纯尺寸+结构的粗判
    if size <= 8:
        shape = "极小桩函数"
    elif size <= 24:
        shape = "薄封装"
    elif size >= 800:
        shape = "大型函数"
    else:
        shape = ""

    parts = [x for x in [shape] + clues if x]
    s = "；".join(parts) if parts else "未分析"
    conf = "evidence" if (vt or strs or apis) else "opaque"
    if not ev:
        ev.append(f"地址 0x{rec['ea_int']:08X}，{size} 字节")
    return s, conf, ev


def _api_domain_hint(apis: list[str]) -> str:
    """把 API 组合翻译成一句人话。"""
    names = [a.split("!")[-1] for a in apis]
    joined = " ".join(names)
    for pat, desc in API_HINTS:
        if re.search(pat, joined):
            return desc
    return ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stats", action="store_true", help="只统计不写盘")
    ap.add_argument("--all", action="store_true", help="全量生成")
    ap.add_argument("--module")
    args = ap.parse_args()

    master = json.loads(MASTER.read_text(encoding="utf-8"))

    # ---- 幂等：先读回已有的 verified 结论，重算时不能把它们冲掉 ----
    # （踩过：build.py 修完 CRT 后重跑本脚本，把 merge_batches.py 的成果全清了）
    prev_verified = {}
    if OUT.exists():
        old_p = OUT / "functions.summary.json"
        if old_p.exists():
            try:
                old = json.loads(old_p.read_text(encoding="utf-8"))
                for mod, mm in old.get("modules", {}).items():
                    for f in mm.get("functions", []):
                        if f.get("confidence") == "verified":
                            prev_verified[f["ea"]] = f
                if prev_verified:
                    print(f"[幂等] 读回 {len(prev_verified)} 条 verified 结论，将予保留")
            except Exception as e:
                print(f"[警告] 旧摘要读取失败：{e}")

    mods = [args.module] if args.module else [m for m in ORDER if m in master["modules"]]

    result = {"schema": 1, "stage": "1-A baseline",
              "generated_by": "tools/remap/summarize.py",
              "note": "基线摘要：每个函数都有一句话说明。confidence: certain/evidence/opaque。",
              "modules": {}}

    tot = Counter()
    for mod in mods:
        m = master["modules"][mod]
        recs = m["functions"]
        out = []
        conf_cnt = Counter()
        dom_cnt = Counter()
        for r in recs:
            s, conf, ev = summarize(r, mod)
            dom = domain_of(r, mod)
            # ★ 模块级 domain 压制（子代理 w3-3d 报告的问题）
            #   Iks3DGrp 是纯 3D 模块，实测 46 个 business 被误标成 audio
            #   （根因：domain_of 的字符串/API 规则在「无伪C、无串、无API」
            #     的 Iks3DGrp 函数上误命中）。
            #   IksSnd 是纯音频模块，反之亦然。这里做最后一道纠正。
            _FORBID = {
                "Iks3DGrp": {"audio", "archive", "save_load", "config"},
                "Iks2DGrp": {"audio"},
                "IksSnd": {"battle_3d", "render2d", "ui_window"},
            }
            if dom in _FORBID.get(mod, ()):
                dom = {"Iks3DGrp": "battle_3d", "Iks2DGrp": "render2d",
                       "IksSnd": "audio"}[mod]
            rec_out = {
                "ea": r["ea"], "ea_int": r["ea_int"], "size": r["size"],
                "old_name": r["old_name"], "kind": r["kind"],
                "subsystem": r.get("subsystem", ""),
                "func_domain": dom,
                "summary": s, "confidence": conf, "evidence": ev,
                "vtable": r.get("vtable", []),
                "apis": r.get("apis", []),
                "string_refs": r.get("string_refs", []),
                "callers": r.get("callers", []),
                "callees": r.get("callees", []),
            }
            # 已有 verified 结论 → 覆盖回基线结果
            pv = prev_verified.get(r["ea"])
            if pv:
                for k in ("summary", "confidence", "evidence", "new_name",
                          "batch", "evidence_kind", "signature", "rust_note",
                          "cross_dll"):
                    if k in pv and pv[k] is not None:
                        rec_out[k] = pv[k]
            conf_cnt[rec_out["confidence"]] += 1
            dom_cnt[dom] += 1
            out.append(rec_out)
        result["modules"][mod] = {"counts": dict(conf_cnt),
                                  "domains": dict(dom_cnt),
                                  "functions": out}
        tot.update(conf_cnt)
        named = conf_cnt["certain"] + conf_cnt["evidence"]
        print(f"[{mod}] {len(out)} → certain={conf_cnt['certain']} "
              f"evidence={conf_cnt['evidence']} opaque={conf_cnt['opaque']} "
              f"lib={conf_cnt['library']} thunk={conf_cnt['thunk']}")

    print(f"\n合计：certain={tot['certain']} evidence={tot['evidence']} opaque={tot['opaque']}"
          f"  总计={sum(tot.values())}")

    if args.stats or not args.all:
        return

    OUT.mkdir(parents=True, exist_ok=True)
    p = OUT / "functions.summary.json"
    p.write_text(json.dumps(result, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"wrote {p.relative_to(ROOT)} ({p.stat().st_size/1024/1024:.1f} MB)")

    write_mds(result, master)
    write_progress(result, master)


def write_mds(result: dict, master: dict):
    for mod, mm in result["modules"].items():
        p = OUT / f"{mod}.md"
        L = [f"# {mod} — 函数摘要（Stage 1-A 基线）\n",
             "> 自动生成：每个函数一句话。`certain`=有符号名可直接读，"
             "`evidence`=有字符串/虚表线索，`opaque`=待 Stage 1-B 深挖。\n",
             "## 置信度分布\n",
             "| 置信度 | 数量 |", "|---|---:|"]
        for k, v in mm["counts"].items():
            L.append(f"| `{k}` | {v} |")
        L += ["", "## 函数摘要\n", "| VA | 大小 | 现名 | 摘要 | 置信 |",
              "|---|---:|---|---|---|"]
        for f in mm["functions"]:
            L.append(f"| `{f['ea']}` | {f['size']} | `{f['old_name']}` | "
                     f"{f['summary']} | {f['confidence']} |")
        p.write_text("\n".join(L), encoding="utf-8")
        print(f"  wrote {p.relative_to(ROOT)}")


def write_progress(result: dict, master: dict):
    p = ROOT / "docs" / "re_map" / "PROGRESS.md"
    rows = []
    tot = Counter()
    biz_tot = named_tot = 0
    for mod in ORDER:
        if mod not in master["modules"]:
            continue
        m = master["modules"][mod]
        r = result["modules"][mod]
        c = r["counts"]
        tot.update(c)
        biz_tot += m["business_total"]
        named_tot += 0
        rows.append((mod, m["total"], m["business_total"], m["business_unnamed"],
                     c.get("certain", 0), c.get("evidence", 0), c.get("opaque", 0)))

    L = ["# PROGRESS — 全盘建档总进度\n",
         "> 更新于 2026-12-08。唯一真相源：`00-raw_inventory/functions.master.json`。\n",
         "## 阶段\n",
         "| 阶段 | 内容 | 状态 |",
         "|---|---|---|",
         "| Stage 0 | 全量函数清点 + 调用图 + 虚表 + CRT 过滤 | ✅ 完成 |",
         "| Stage 1-A | 每个函数一句话基线摘要（自动） | ✅ 完成 |",
         "| Stage 1-B | 重点函数深度命名（模型分批） | ⏳ 进行中 |",
         "| Stage 2 | Rust 核销（✅/⚠️/❌） | ⬜ 未开始 |",
         "",
         "## Stage 1-A 覆盖率\n",
         "| 模块 | 总函数 | business | 待命名 | certain | evidence | opaque |",
         "|---|---:|---:|---:|---:|---:|---:|"]
    for r in rows:
        L.append(f"| `{r[0]}` | {r[1]} | {r[2]} | {r[3]} | {r[4]} | {r[5]} | {r[6]} |")
    L.append(f"| **合计** | **{sum(r[1] for r in rows)}** | **{sum(r[2] for r in rows)}** "
             f"| **{sum(r[3] for r in rows)}** | {tot.get('certain',0)} "
             f"| {tot.get('evidence',0)} | {tot.get('opaque',0)} |")
    L += ["",
          "**黑盒率**：`opaque` / 总数 = "
          f"{tot.get('opaque',0) / max(1, sum(tot.values())) * 100:.1f}%",
          "",
          "## Stage 1-B 批次规划（按类/虚表成组，每批 ≤40）",
          "",
          "| 批 | 模块 | 范围 | 函数数 | 状态 |",
          "|---|---|---|---:|---|",
          "| B01 | `IksApp` | `CAppFrame` 虚表 + 消息分发 | ~40 | ⬜ 待做 |",
          "| B02 | `IksApp` | 窗口/输入/光标 | ~40 | ⬜ 待做 |",
          "| B03 | `IksApp` | 剩余 + 场景宿主 | ~23 | ⬜ 待做 |",
          ]
    p.write_text("\n".join(L), encoding="utf-8")
    print(f"  wrote {p.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
