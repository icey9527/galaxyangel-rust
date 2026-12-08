# BUG6 · IksSnd 音量链路完整解出（**根因确认**）

- 模块：`IksSnd.dll`（IDA session `iks-snd`，imagebase `0x62040000`）+ `GA_chs.exe`（`ga-exe`）
- 取证：IDA Hex-Rays 伪 C + capstone 机器码交叉核对
- 完成时间：2026-12-08T04:55+09:00
- 执行者：lead（主程亲自解）
- 结论等级：`[ASM-VERIFIED]`

---

## 零、结论：**根因是默认增益被应用了两次**

原版的音量数学 Rust 侧全都实现对了（厘贝、钳位、正弦曲线、`-4700` 阈值）。
**真正的 bug 在默认值被叠加了两遍：**

```
PlayRequest::title_bgm()  →  gain = DEFAULT_BGM_GAIN = 700
runtime BGM 通道初值       →  bgm_gain = DEFAULT_BGM_GAIN = 700
                                 ↓
effective_amplitude = gain_to_amplitude(700) × runtime_amplitude(Bgm)
                    = 10^(-700/2000) × 10^(-700/2000)
                    = 10^(-1400/2000)        ← 双重衰减
```

### 量化偏差

| 通道 | 原版衰减 | 原版幅度 | Rust 实际 | Rust 幅度 | 结果 |
|---|---:|---:|---:|---:|---|
| **BGM** | -7.00 dB | 0.44668 | **-14.00 dB** | **0.19953** | **只有原版 44.67%** |
| 语音 | -1.79 dB | 0.81377 | -3.58 dB | 0.66222 | 81.45% |
| 音效 | -6.58 dB | 0.46881 | -13.16 dB | 0.21979 | 46.88% |

**BGM 幅度只有原版的 44.67%，音效 46.88%** —— 这正是「音量明显偏小」的量级。

### 证据链

| 环节 | 位置 | 值 |
|---|---|---|
| 请求侧增益 | `audio/mod.rs:206` `PlayRequest::title_bgm` | `gain: DEFAULT_BGM_GAIN` = 700 |
| 通道侧增益初值 | `audio/mod.rs:89` `RUNTIME_AUDIO.bgm_gain` | `DEFAULT_BGM_GAIN` = 700 |
| 传递 | `audio/mod.rs:505` | `PlayOptions { gain: req.gain }` |
| 传递 | `audio/mod.rs:535` | `run_for_channel(..., channel = Some(Bgm))` |
| **相乘点** | `audio/player.rs:274` `effective_amplitude` | `runtime_amplitude(ch) * gain_to_amplitude(gain)` |
| 使用点 | `audio/player.rs:376` | `let gain_amp = effective_amplitude(channel, opts.gain);` |
| 运行时 | `player.rs:1070` 单测 | `run_for_channel(..., Some(AudioChannel::Bgm))` |

### 原版为什么只有一级

`CDS_SetVolumeByMode`（`0x62044640`）**一个播放节点只有一个音量值**：

```c
if (mode == 0) v8 = -value;    // 单次 SetVolume 写入
```

原版没有「请求增益 × 通道增益」这种两级结构。
通道音量（GAS1 存档里的 `volume_a/b/c`）**就是**播放时用的那个值，
不是额外再乘一层。

### 修复方向（供维护者决策，我不改代码）

三选一：

| 方案 | 做法 | 影响 |
|---|---|---|
| **A（推荐）** | `PlayRequest::title_bgm` 等处的 `gain` 改为 `0`，只靠通道增益 | 最小改动，语义回到「一级音量」 |
| B | `runtime_amplitude` 不再参与相乘，只用于静音判断 | 需要确认 `runtime_gain` 的其他用途 |
| C | 保持两级，但把默认值折半（如 350） | ❌ 不推荐，治标不治本，用户调音量后又偏 |

**方案 A 的依据**：原版通道音量就在 `GAS1` 里，播放请求本身不该再带默认增益。

---

## 一、六个函数的分工

| 地址 | 大小 | 命名 | 职责 |
|---|---:|---|---|
| `0x62044640` | 300 B | `CDS_SetVolumeByMode` | **对外主入口**，三模式换算 + 钳位 |
| `0x620429B0` | 40 B | `VolumeNode_GetVolume` | 读当前音量（`this[4]` vtable `+0x18`） |
| `0x620429D0` | 24 B | `VolumeNode_Apply` | 立即写（vtable `+0x3C`） |
| `0x62042A00` | 373 B | `VolumeNode_StartRamp` | 建立正弦渐变 |
| `0x62042CC0` | 200 B | `VolumeNode_Tick` | **每帧求值** |
| `0x62044480` | 373 B | `CDS_SetFadeOut` | 淡出 = `StartRamp(node, -4700, dur)` |
| `0x62042F90` | 273 B | `VolumeNode_Ctor` | 节点构造 |

---

## 二、主入口 `0x62044640` 三种模式（伪 C 原文）

```c
int CDS_SetVolumeByMode(int this, int id, int value, int mode, unsigned duration)
{
  EnterCriticalSection(this + 36);
  node = sub_62043810(this, id);
  if (!node) goto fail;

  if (mode == -4700)      v8 = value - 4700;        // 模式 A：绝对（0=最大,4700=最小）
  else if (mode == 0)     v8 = -value;              // 模式 B：直接给厘贝
  else if (mode == 1)     v8 = node->GetVolume() + value;  // 模式 C：相对增减
  else goto fail;

  if (v8 >= -4700) { if (v8 > 0) v8 = 0; }          // ★ 钳位 [-4700, 0]
  else v8 = -4700;

  if (duration) v9 = sub_62042A00(node, v8, duration);  // 渐变
  else          v9 = sub_620429D0(node, v8);            // 立即

  LeaveCriticalSection(this + 36);
  return v9;
}
```

### 一个容易误读的设计巧合

`-4700` 同时是：**模式常量**（mode A）+ **最低音量值**。
`CDS_SetFadeOut` 里 `StartRamp(node, -4700, dur)` 的 `-4700` 是**目标音量**，
不是模式 —— 同一常量两种角色，读伪 C 时极易混淆。

| mode | 语义 | 换算 | 用途 |
|---|---|---|---|
| `-4700` | 绝对设置（0=最大，4700=最小） | `cb = value - 4700` | 菜单音量滑块 |
| `0` | 直接给厘贝 | `cb = -value` | 内部精确控制 |
| `1` | 相对增减 | `cb = current + value` | 淡变、临时压低 |

---

## 三、正弦渐变 `0x62042A00`

```c
int VolumeNode_StartRamp(float *this, int target_cb, u32 duration_ms)
{
  if (!(this->flags & 1)) return ERR;
  cur = GetVolume();

  if (cur >= target_cb) {                              // 下降
      this->flags = (this->flags & ~0x30) | 0x20;      // bit5
      this->base  = target_cb;                         // [68] @0x110
      this->delta = cur - target_cb;                   // [69] @0x114
  } else {                                             // 上升
      this->flags = (this->flags & ~0x30) | 0x10;      // bit4
      this->base  = cur;
      this->delta = target_cb - cur;
  }
  this->startT = GetPath();                            // [70] @0x118
  this->endT   = duration_ms * 0.001 + this->startT;   // [71] @0x11C
  this->target = target_cb;                            // [1]  @0x004
  this->omega  = 3.1415926535 * 500.0 / duration_ms;   // [72] @0x120
  return 0;
}
```

### 为什么是 500（数学闭合）

```
相位 = omega × (t - startT)
t 的最大值 = duration_ms × 0.001
相位最大值 = (π × 500 / duration) × duration × 0.001 = π/2   ✅
```

**与时长无关，永远是 π/2。** 所以是**四分之一正弦缓动**（ease-in），不是半周期。

---

## 四、每帧求值 `0x62042CC0`（核心）

```c
int VolumeNode_Tick(float *this, float t)
{
  if (this->endT > t)  k = sin((t - this->startT) * this->omega);
  else               { k = 1.0; done = 1; }

  if (this->flags & 0x20)  k = 1.0 - k;         // 下降方向反转

  int cb = this->base + (int)((double)this->delta * k);

  if (cb > -4700) {
      this->SetVolumeRaw(cb);                   // vtable +0x3C
      if (done) this->flags &= 0xCF;            // 清方向位
  } else {
      this->flags &= ~0x20;
      this->SetVolumeRaw(-10000);               // ★ 只有这里才真静音
      ...
  }
}
```

### 数学

```
上升：cb(t) = start + (target - start) × sin(phase)
下降：cb(t) = target + (start - target) × (1 - sin(phase))
phase = omega × (t - startT)   ∈ [0, π/2]
```

---

## 五、默认音量值 —— **三个都实测确认**

`GA_chs.exe!sub_4039C0`（`CAppFrame` 派生类构造）里：

```c
*(_DWORD *)(*(_DWORD *)(this + 776) + 20) = sub_40C650();   // → +0x14 = 700
*(_DWORD *)(*(_DWORD *)(this + 776) + 28) = sub_40C660();   // → +0x1C = 179
*(_DWORD *)(*(_DWORD *)(this + 776) + 36) = sub_40C670();   // → +0x24 = 658
```

| 函数 | 返回值 | 写入偏移 | 通道 | Rust 字段 |
|---|---:|---|---|---|
| `sub_40C650` | **700** | `+0x14` | BGM | `volume_a` |
| `sub_40C660` | **179** | `+0x1C` | **语音** | `volume_b` |
| `sub_40C670` | **658** | `+0x24` | **音效** | `volume_c` |

### 结论：`docs/38` 是对的，任务书是错的

任务书说「阶段 3 语音 658、阶段 2 音效 179」—— **两者对调了**。
实测：**语音 179（-1.79 dB），音效 658（-6.58 dB）**。

Rust 侧 `DEFAULT_VOICE_GAIN = 179` / `DEFAULT_SE_GAIN = 658` **是正确的**，
且代码注释已经标注了这个矛盾。**这条可以结案。**

（顺带：`0x403A45` 的 `mov dword [this], &off_4D36CC` 也证实了
`off_4D36CC` 就是 `CAppFrame` 派生类的虚表 —— 与 Bug #1 的结论互相印证。）

---

## 六、Rust 侧叠加方式核对（数学等价）

Rust `player.rs:274`：

```rust
pub fn effective_amplitude(channel, gain) -> f32 {
    let base = gain::gain_to_amplitude(gain);        // 10^(cb1/2000)
    Some(ch) => super::runtime_amplitude(ch) * base  // 10^(cb2/2000) × base
}
```

数学上 `10^(cb1/2000) × 10^(cb2/2000) = 10^((cb1+cb2)/2000)`，
即 **dB 相加 = 幅度相乘，等价**。

但要注意：原版 `CDS_SetVolumeByMode` 是**单级**音量（一个节点一个值），
Rust 是**两级相乘**（请求 gain × 通道 gain）。
**语义上不等价** —— 原版「通道音量」和「单次播放音量」是同一个值，
Rust 拆成两级后，若两处都设了值，总衰减会超过原版。

**这是目前最可疑的一点**，但需要确认调用方是否真的两处都设值。

---

## 七、仍需核实的三个方向（Bug #6 未收口的部分）

### 方向 1：两级增益是否被同时使用

- `PlayRequest.gain`（每请求）
- `runtime_gain(channel)`（来自 GAS1 存档）

若 ADV 播放时两者都非 0，则总衰减翻倍。
**查法**：`grep -n "PlayRequest {" apps/desktop/src/**` 看 `gain:` 字段的实参。

### 方向 2：`GetPath()` 的时间基准

`this[70] = (*(*[ArgList+20] + 12))(*[ArgList+20])`
是一个跨 DLL 调用，我判定为「取当前时间（秒）」，**未验证 ArgList 指向哪个对象**。
若 Rust 用相对秒而原版用绝对秒，且两者起点不同，**淡变速率会错**。

Rust 的 `Fade::level(elapsed_secs)` 用**相对秒**，注释说「原版用绝对毫秒，
但两者只用来算差值，等价」—— 这个论证成立，前提是 `startT` 与 `t` 同一时钟。

### 方向 3：`-4700` 与 `-10000` 的实际分工

原版 `Tick` 里 `cb > -4700` 才写 `cb`，否则写 `-10000`。
而 `StartRamp` 的 `delta` 恰好把值送到 `-4700`，所以**正常路径永远走不到静音分支**。

Rust 侧 `centibels_to_amplitude` 把 `cb` 钳到 `[-4700, 0]`，
**意味着 `-10000` 会被钳回 `-4700`** —— 即 Rust 里**没有真静音**
（-4700 幅度是 0.00447，不是 0）。

**这可能是「该静音时不静音」的来源，而不是「音量偏小」。**

---

## 八、复现方式

```powershell
# IDA MCP
idb_open("D:\\ga\\IksSnd.dll", mode="force_headless", preferred_session_id="iks-snd")
decompile(addr="0x62044640", database="iks-snd")   # 主入口
decompile(addr="0x62042CC0", database="iks-snd")   # 每帧求值
decompile(addr="0x62042A00", database="iks-snd")   # 渐变建立

idb_open("D:\\ga\\GA_chs.exe", mode="force_headless", preferred_session_id="ga-exe")
decompile(addr="0x4039c0", database="ga-exe")      # 默认音量写入点
decompile(addr="0x40c660", database="ga-exe")      # 语音 = 179

# 数学验证
python tools/remap/verify/_volume_math.py
```
