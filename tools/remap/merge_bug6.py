"""把 BUG6 的 6 个函数结论手工回填进 functions.summary.json。

BUG6.md 用的是表格而非 `### 0x...` 标题，通用解析器抓不到，所以单独处理。
回填后这些函数在索引里可检索，新人不会重复挖。
"""
import json
from pathlib import Path

ROOT = Path(r"D:\ga_remake")
SUM = ROOT / "docs" / "re_map" / "01-summaries" / "functions.summary.json"

# (ea, 新名, 摘要, 签名)
FINDINGS = [
    ("0x62044640", "CDS_SetVolumeByMode",
     "音量对外主入口。三模式换算（mode=-4700 绝对 / 0 直接厘贝 / 1 相对增减）"
     "后 clamp 到 [-4700,0]，再按有无时长走正弦渐变或立即写。"
     "★ 原版是单级音量：一个节点一个值，没有「请求增益×通道增益」两级结构。",
     "int __thiscall CDS::SetVolume(void *h, int value, int mode, unsigned duration)"),
    ("0x620429B0", "VolumeNode_GetVolume",
     "读音量节点当前音量（厘贝）：经 this[4] 的 vtable+0x18 取，节点无后端时返回 0。",
     "int __thiscall VolumeNode::GetVolume()"),
    ("0x620429D0", "VolumeNode_ApplyVolume",
     "立即写音量（厘贝）到 DS 后端：this[1]=值，再调 this[4] 的 vtable+0x3C。"
     "失败返回 0x510A0801。",
     "int __thiscall VolumeNode::ApplyVolume(int cb)"),
    ("0x62042A00", "VolumeNode_StartRamp",
     "建立**正弦包络**渐变：按方向置 flag bit4(上升)/bit5(下降)，"
     "存 base[68]/delta[69]，算 startT[70]/endT[71]，omega[72]=π*500/duration。"
     "★ omega 使相位终值恒为 π/2（四分之一正弦 ease-in），与时长无关。",
     "int __thiscall VolumeNode::StartRamp(int target_cb, unsigned duration_ms)"),
    ("0x62042CC0", "VolumeNode_Tick",
     "**每帧求值**：k=sin((t-startT)*omega)，下降方向取 1-k，"
     "cb = base + delta*k；cb>-4700 才写，否则写 -10000（真静音）。"
     "曲线结束清方向位回稳态。",
     "int __thiscall VolumeNode::Tick(float t_seconds)"),
    ("0x62044480", "CDS_SetFadeOut",
     "淡出封装：已在淡出(flag&0x20000)则幂等返回；否则置 0x10000 并 "
     "StartRamp(node, -4700, duration)。★ 终点 -4700（-47dB），不是 -10000。",
     "int __thiscall CDS::SetFadeOut(void *h, unsigned duration_ms)"),
]

s = json.loads(SUM.read_text(encoding="utf-8"))

idx = {}
for mod, mm in s["modules"].items():
    for f in mm["functions"]:
        idx[f["ea"].upper()] = (mod, f)

updated = 0
for ea, name, summary, sig in FINDINGS:
    key = ea.upper().replace("0X", "0X")
    if key not in idx:
        print("  [未找到]", ea)
        continue
    mod, f = idx[key]
    f["new_name"] = name
    f["summary"] = summary
    f["signature"] = sig
    f["confidence"] = "verified"
    f["evidence_kind"] = "ASM-VERIFIED"
    f["batch"] = "BUG6"
    updated += 1
    print("  [OK] %s %s (%s)" % (ea, name, mod))

# 重算统计
from collections import Counter
for mod, mm in s["modules"].items():
    mm["counts"] = dict(Counter(f["confidence"] for f in mm["functions"]))
tot = Counter()
for mm in s["modules"].values():
    tot.update(mm["counts"])
print("\n全盘置信度:", dict(tot))

SUM.write_text(json.dumps(s, ensure_ascii=False, indent=1), encoding="utf-8")
print("回填 %d 个，wrote %s" % (updated, SUM.name))
