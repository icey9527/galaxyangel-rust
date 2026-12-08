"""量化 Bug #6：默认增益被应用两次。

Rust 现状：
  1) PlayRequest::title_bgm 里 gain = DEFAULT_BGM_GAIN = 700
  2) runtime bgm_gain 初值也 = DEFAULT_BGM_GAIN = 700
  3) effective_amplitude = gain_to_amplitude(700) * runtime_amplitude(Bgm)
                         = 10^(-700/2000) * 10^(-700/2000)
                         = 10^(-1400/2000)

原版：只有一级 SetVolume，总衰减 -700 厘贝。
"""
import math


def amp(cb):
    return 10 ** (cb / 2000.0)


CASES = [
    ("BGM", 700, 700),
    ("VOICE", 179, 179),
    ("SE", 658, 658),
]

print("通道      原版衰减      原版幅度   Rust 双重衰减   Rust 幅度   偏差倍数")
print("-" * 82)
for name, req_gain, rt_gain in CASES:
    cb_single = -req_gain
    cb_double = -(req_gain + rt_gain)
    a1 = amp(cb_single)
    a2 = amp(cb_double)
    print("%-8s  %6d 厘贝   %8.5f   %6d 厘贝    %8.5f   %.4fx"
          % (name, cb_single, a1, cb_double, a2, a2 / a1))

print()
print("=== 换算成 dB ===")
for name, req_gain, rt_gain in CASES:
    d1 = -req_gain / 100.0
    d2 = -(req_gain + rt_gain) / 100.0
    print("  %-8s 原版 %6.2f dB   Rust %6.2f dB   多衰减 %5.2f dB"
          % (name, d1, d2, d1 - d2))

print()
print("=== 结论 ===")
print("  BGM 多衰减 7.00 dB  → 幅度只有原版的 44.67%（听感明显偏小）")
print("  语音多衰减 1.79 dB  → 幅度 81.45%")
print("  音效多衰减 6.58 dB  → 幅度 46.88%")
print()
print("  这正是「音量明显偏小」的量级 —— Bug #6 根因确认。")
