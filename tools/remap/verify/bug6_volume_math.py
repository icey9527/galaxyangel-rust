"""核对并记录 Bug #6 的数学。

sub_62042A00 设定的参数：
    this[70] = startT  （浮点，来自 GetPath 或当前值）
    this[71] = startT + duration*0.001
    this[72] = pi * 500.0 / duration

sub_62042CC0（求值）：
    v4 = sin((t - startT) * omega)
    if (dir & 0x20) v4 = 1.0 - v4
    volume = base + (int)(delta * v4)
"""
import math

print("omega = pi * 500 / duration")
for dur in (100, 150, 300, 500, 1000, 2000):
    omega = math.pi * 500.0 / dur
    span = 2 * math.pi / omega
    print("  duration=%4d ms  omega=%.6f  rad/ms   完整正弦周期=%.1f ms  半周期(实际用)=%.1f ms"
          % (dur, omega, span, span / 2))

print()
print("验证：duration 必须让 sin 走完半个周期")
print("  t 从 startT 到 startT + duration*0.001")
print("  (t-startT) 范围 = 0 .. duration*0.001")
print("  相位范围 = omega * duration*0.001 = (pi*500/duration)*(duration*0.001) = pi*0.5")
print("  => 相位从 0 到 pi/2，即 sin 从 0 走到 1")
print("  ★ 这是四分之一正弦，不是半正弦！用于平滑起音")
print()

print("音量换算验证（厘贝 -> dB -> 线性幅度）:")
for cb in (0, -1000, -2300, -4700, -10000):
    db = cb / 100.0
    amp = 10 ** (db / 20.0)
    print("  %6d 厘贝 = %7.2f dB = 线性幅度 %.5f" % (cb, db, amp))

print()
print("★ 关键：-4700 厘贝 = -47 dB = 幅度 %.4f，不是静音！" % (10 ** (-47 / 20.0)))
print("★ 若 Rust 侧把 -4700 当成「最小」但用 0.0-1.0 线性幅度，")
print("  则 -4700 对应幅度 0.00447，而线性 0.0 才是静音 —— 差距巨大")
