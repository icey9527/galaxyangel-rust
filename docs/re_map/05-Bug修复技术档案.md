# 05 · Bug 修复技术档案（决策版）

> **本文档用途**：供维护者与决策者评估修复方案。**不含任何代码改动**。
> 每条结论标注证据等级与可复现命令，任何人可独立推翻。
>
> **编制**：DSH（DeepSeek Harness 主程）
> **日期**：2026-12-08
> **底层证据**：`02-batches/out/BUG1.md`(411行) / `BUG6.md`(295行) /
> `B004.md`(569行) / `B005.md`(498行) / `B011.md`(347行) / `04-核心结论台账.md`(360行)

---

## 目录

- [0. 阅读指南：证据等级定义](#0-阅读指南证据等级定义)
- [1. 结论速览与影响排序](#1-结论速览与影响排序)
- [2. Bug #1 鼠标滚轮](#2-bug-1-鼠标滚轮)
- [3. Bug #6 音量偏小](#3-bug-6-音量偏小)
- [4. Bug #7 光标](#4-bug-7-光标)
- [5. 顺带发现的原版常量与语义（可直接用于核销）](#5-顺带发现的原版常量与语义可直接用于核销)
- [6. 全部存疑项（诚实清单）](#6-全部存疑项诚实清单)
- [7. 我犯的全部错误（含纠错过程）](#7-我犯的全部错误含纠错过程)
- [8. 工具链踩坑全记录](#8-工具链踩坑全记录)
- [9. 方法论教训](#9-方法论教训)
- [10. 复现与验证](#10-复现与验证)

---

## 0. 阅读指南：证据等级定义

| 标记 | 含义 | 可否据此决策 |
|---|---|---|
| `[ASM-VERIFIED]` | 直接读反汇编机器码确认，**并经主程独立脚本复核** | ✅ 可以 |
| `[PSEUDO-ONLY]` | 只读了 Hex-Rays 伪 C，未核对机器码 | ⚠️ 谨慎，伪 C 有 OCR 式错误 |
| `[INFERRED]` | 由上下文/相邻行为推断，无直接证据 | ❌ 仅作线索 |
| `[NAME-INFERRED]` | 地址/结构确认，但**命名**是推断的 | ✅ 结构可用，名字要存疑 |
| `未查清` | 明确没搞清，**不猜** | ❌ |

**本项目已三次被机器码推翻伪 C 结论**，所以等级区分很重要。

---

## 1. 结论速览与影响排序

### 1.1 三个 Bug 的根因分布

| Bug | 根因所在层 | 一句话根因 | 修复复杂度 |
|---|---|---|---|
| **#1 滚轮** | **Rust 侧** | 没有任何 `InputEvent::Wheel` 消费者 | 低（补一个 match 分支） |
| **#6 音量** | **Rust 侧** | 默认增益 700 被应用两次 | 低（改一处默认值） |
| **#7 光标** | 原版机制特殊 | 原版用 ShowCursor **计数收敛循环** | 中（要改状态模型） |

### 1.2 影响排序（按用户可感知程度）

| 排名 | Bug | 用户感知 | 量化 |
|---|---|---|---|
| 1 | #6 音量 | **非常明显** | BGM 幅度只有 **44.67%**，音效 46.88% |
| 2 | #1 滚轮 | 功能完全缺失 | 滚轮无任何反应 |
| 3 | #7 光标 | 偶发 | 取决于是否有漏配对的隐藏调用 |

### 1.3 一个重要的元结论

**三个 Bug 里两个的根因在 Rust 侧，不是「原版没摸清」。**

这意味着：**继续深挖原版二进制不会解决这两个 Bug**。原版行为已经清楚，
是我们侧实现有偏差。请把修复资源投向 Rust 代码，而不是继续逆向。

---

## 2. Bug #1 鼠标滚轮

### 2.1 原版完整链路（逐环 `[ASM-VERIFIED]`）

```
① IksApp!CAppFrame::MsgProc  @ 0x620E1410  (797 B)
   3 张 switch 跳转表：A:0x1730 / B:0x1760 / C:0x1804
   索引字节表：      0x174C /      0x177C /      0x1838
   共 25 个 case，每个都与 WM_* 语义精确吻合
   │
   └─ case 0x20A (WM_MOUSEWHEEL)
      │   参数在 0x620E1663 处 4 次 push：
      │   nFlags / zDelta=HIWORD(wParam) / pt.x / pt.y
      │   与 ret 0x10 及符号 MAEXIFUtagPOINT@@ 完全一致
      │
      └→ call [this_vptr + 0x4C]
         │
         ├─ 基类槽 IksApp!0x620E1980   3 字节壳：ret 0x10
         │  ★ 这是有意设计，不是 bug
         │
         └─ EXE 覆写 GA_chs!0x4048E0
            │
            └→ test byte [this+0x344], 1      ← 门控（bit0 = 有输入目标）
               mov eax, [this+0x314]          ← 判空
               mov eax, [this+0x310]          ← 0x2C 字节节点链表哨兵
               mov ecx, [eax]                 ← 第一个节点
               mov ecx, [ecx+0x18]            ← 节点里的对象
               mov edx, [ecx]                 ← 对象 vptr
               call [edx+0x54]                ← = 0x418140
```

### 2.2 下游（sink 侧）

| 环节 | 地址 | 作用 |
|---|---|---|
| 滚轮入队 | `0x418140` | 写 `+0x3A58` pending、`+0x3A60` zDelta(word) |
| 帧内消费 A | `0x418180` | 消费滚轮 → `0x44DFA0` |
| 帧内消费 B | `0x418210` | 消费按键滚动 → `0x44E4C0`/`0x44E1E0`/`0x44E120` |
| **滚动数学** | **`0x44DFA0`** | **`pos += zDelta * 0.001f`**，夹在 `[obj+0x94, obj+0x98]` |
| 系数常量 | `0x4D41C8` | `float 0.001f`（原始位 `0x3A83126F`） |

### 2.3 关键结构定名

| 项 | 值 | 证据 |
|---|---|---|
| 场景对象虚表 | `0x4D415C` | ctor `0x4164D0` 的 `0x4165DB: c7065c414d00` = `mov [esi],0x4D415C` |
| 场景对象 size | `0x3ACC` 字节 | `0x405C70` 里的 `new(0x3ACC)` |
| 创建者 | 场景工厂 `0x405C70`，**scene id == 2** 分支 | — |
| 滚动子对象 | `scene + 0x50` | — |
| 滚动范围 | `+0x90`(当前) / `+0x94`(下界) / `+0x98`(上界)，三个 float | — |
| 原版类名 | **未知** | EXE 无 RTTI（仅 5 个 std 异常串）、无导出、2DGrp 类名表无此类 |

**建议命名**：`CAdvScene`，但必须标 `[NAME-INFERRED]`。

### 2.4 ★ Rust 侧真根因

**`apps/desktop/src/**` 全文搜索：没有任何 `InputEvent::Wheel` 的消费者。**

滚轮事件从窗口层发出来了，但没有任何代码接住它。

#### 修复方向（三个方案，供决策）

| 方案 | 做法 | 优点 | 缺点 |
|---|---|---|---|
| **A** | 在输入层补 `InputEvent::Wheel` → 转成内部 `ScrollDelta` 事件，由场景消费 | 与现有 `InputEvent` 体系一致 | 需要确定「谁来消费」 |
| B | 直接在窗口层把滚轮转成对应的场景 action | 改动最小 | 破坏分层，场景无法自定义响应 |
| C | 先补消费者框架，但暂时绑定到一个 no-op，只保证事件不丢 | 最保守，可后续填 | 用户仍看不到效果 |

**共同前提**：必须有人实现 `pos += zDelta * 0.001`，且夹在 `[下界, 上界]`。

#### 需要决策者确认的问题

1. **`zDelta` 的符号约定**：原版直接用 `zDelta * 0.001f` 加到 `pos`，
   即**向前滚（zDelta>0）pos 增大**。Rust 侧要确认这个方向是否符合直觉
   （有些框架相反）。
2. **滚动对象的作用域**：原版把滚动量加在 `scene+0x50` 的子对象上，
   **不是**加在 backlog 的全局滚动条上。Rust 侧如果加在别处，行为会不同。
3. **`[obj+0x94, obj+0x98]` 的单位**：未查清（见存疑 Q3）。若它是「行号」，
   一格滚轮 = 0.001 行显然过小 —— 说明这个对象**不是**按行滚动的。
   **这条直接影响「一格滚轮滚多少」的正确性判断。**

### 2.5 一个连带的文档错误

`behavior_evidence.rs:443` 引用的地址是 `0x004048A0`，
**实际应为 `0x004048E0`**（差一个虚表槽）。这是我早期虚表基址错误导致的连锁错误。

---

## 3. Bug #6 音量偏小

### 3.1 原版音量模型（`[ASM-VERIFIED]`）

#### 对外主入口 `CDS_SetVolumeByMode` @ `0x62044640`

```c
int __thiscall sub_62044640(int this, int a2 /*id*/, int a3 /*value*/,
                            int a4 /*mode*/, unsigned int a5 /*duration*/)
{
  EnterCriticalSection(this + 36);
  v7 = sub_62043810(this, a2);              // 按 id 找音量节点
  if (!v7) goto fail;

  if (a4 == -4700)       v8 = a3 - 4700;    // 模式 A：绝对（0=最大, 4700=最小）
  else if (!a4)          v8 = -a3;          // 模式 B：直接给厘贝（取负）
  else if (a4 == 1)      v8 = GetVolume(v7) + a3;   // 模式 C：相对增减
  else goto fail;

  // 统一钳位到 [-4700, 0]
  if (v8 >= -4700) { if (v8 > 0) v8 = 0; }
  else v8 = -4700;

  if (a5) v9 = sub_62042A00(v7, v8, a5);    // 有时长 → 渐变
  else    v9 = sub_620429D0(v7, v8);        // 无时长 → 立即
  LeaveCriticalSection(this + 36);
  return v9;
}
```

**关键**：`-4700` 既是**模式常量**又是**最低音量值**，是原版的设计巧合，极易误读。

#### 渐变建立 `0x62042A00`

```c
if (cur >= target) {                          // 下降
    flags = (flags & ~0x30) | 0x20;           // bit5 = 下降
    base  = target;  delta = cur - target;
} else {                                      // 上升
    flags = (flags & ~0x30) | 0x10;           // bit4 = 上升
    base  = cur;     delta = target - cur;
}
startT = GetPath();                           // [70]
endT   = duration_ms * 0.001 + startT;        // [71]
target = target_cb;                           // [1]
omega  = 3.1415926535 * 500.0 / duration_ms;  // [72]
```

#### 每帧求值 `0x62042CC0`（曲线核心）

```c
if (endT > t)  k = sin((t - startT) * omega);
else         { k = 1.0; done = 1; }

if (flags & 0x20)  k = 1.0 - k;               // 下降方向反转

cb = base + (int)((double)delta * k);

if (cb > -4700) {
    SetVolumeRaw(cb);
    if (done) flags &= 0xCF;                  // 清方向位
} else {
    flags &= ~0x20;
    SetVolumeRaw(-10000);                     // ★ 只有这里才真静音
}
```

#### 曲线的精确数学

```
k(t) = sin(omega × (t - startT))            上升
k(t) = 1 - sin(omega × (t - startT))        下降

omega = π × 500 / duration_ms
```

**相位终值恒为 π/2**（与时长无关）：

```
相位max = omega × duration × 0.001
        = (π × 500 / duration) × duration × 0.001
        = π/2
```

即**四分之一正弦 ease-in**，**不是**「半周期」（`docs/38` 早期措辞有误，已修正）。

各时长验证：

| duration | omega (rad/ms) | 相位终值 |
|---:|---:|---:|
| 100 ms | 15.7080 | π/2 |
| 300 ms | 5.2360 | π/2 |
| 500 ms | 3.1416 | π/2 |
| 1000 ms | 1.5708 | π/2 |
| 2000 ms | 0.7854 | π/2 |

验证脚本：`tools/remap/verify/bug6_volume_math.py`

### 3.2 Rust 侧现状核对

| 原版行为 | Rust 实现位置 | 是否一致 |
|---|---|---|
| 音量单位 = 厘贝 | `audio/gain.rs` `i32` | ✅ |
| 钳位 `[-4700, 0]` | `MIN_ATTENUATION_CB = -4700` | ✅ |
| `cb → 幅度` = `10^(cb/2000)` | `centibels_to_amplitude` | ✅ |
| `omega = π×500/duration` | `PI * 500.0 / duration_ms` | ✅ |
| 曲线 `sin(elapsed×omega)` | `(elapsed * omega).sin()` | ✅ |
| 淡出 `1 - sin(...)` | `1.0 - curve` | ✅ |

**结论：音量数学完全正确。Bug 不在数学。**

### 3.3 ★ 真根因：默认增益被应用两次

```
audio/mod.rs:206   PlayRequest::title_bgm()  →  gain = DEFAULT_BGM_GAIN = 700
audio/mod.rs:89    RUNTIME_AUDIO.bgm_gain    →  初值 = DEFAULT_BGM_GAIN = 700
                                        ↓
audio/mod.rs:505   PlayOptions { gain: req.gain }         ← 带 700
audio/mod.rs:535   run_for_channel(..., Some(Bgm))        ← 通道也是 700
                                        ↓
audio/player.rs:274  effective_amplitude =
                       runtime_amplitude(ch) × gain_to_amplitude(gain)
                     = 10^(-700/2000) × 10^(-700/2000)
                     = 10^(-1400/2000)                    ← 双重衰减
                                        ↓
audio/player.rs:376  let gain_amp = effective_amplitude(channel, opts.gain);
```

### 3.4 量化影响

| 通道 | 原版衰减 | 原版幅度 | Rust 实际 | Rust 幅度 | 幅度比 |
|---|---:|---:|---:|---:|---:|
| **BGM** | -7.00 dB | 0.44668 | **-14.00 dB** | **0.19953** | **44.67%** |
| 语音 | -1.79 dB | 0.81377 | -3.58 dB | 0.66222 | 81.45% |
| 音效 | -6.58 dB | 0.46881 | -13.16 dB | 0.21979 | 46.88% |

**BGM 和音效都只剩不到一半的幅度。**

验证脚本：`tools/remap/verify/bug6_double_gain.py`

### 3.5 为什么原版只有一级

`CDS_SetVolumeByMode` 的模型是：**一个播放节点 = 一个音量值（厘贝）**。

```c
if (mode == 0) v8 = -value;    // 单次 SetVolume 写入节点
```

GAS1 存档里的 `volume_a/b/c` **就是**播放时用的那个值，
不存在「请求增益 × 通道增益」这种两级结构。

Rust 侧拆成两级后，默认值又在两级各设一次，就翻倍了。

#### 修复方向（四个方案，供决策）

| 方案 | 做法 | 优点 | 缺点 / 风险 |
|---|---|---|---|
| **A** | `PlayRequest` 的默认 `gain` 改 `0`（`title_bgm` / `adv_audio` 等处） | 最小改动；语义回到单级 | 需确认所有 `PlayRequest` 构造点的预期 |
| B | `runtime_amplitude` 不再参与相乘，只用于静音判断 | 保留两级结构 | `runtime_gain` 若还有其他用途需一并审查 |
| C | 保留两级，但把通道初值设为 `0`（只留请求侧） | 改动小 | 用户调通道音量后又变两级 |
| D | 默认值折半（350） | 表面修好 | ❌ **不推荐**，用户一调音量又偏 |

**我推荐 A**，但最终由你们定。

#### 需要决策者确认的问题

1. **两级结构的初衷是什么？** 如果本来就想表达「请求增益 + 通道增益」，
   那么应当保留结构、只把默认值改对（方案 A 或 B）；
   如果本意就是单级，那结构本身也该简化。
2. **`runtime_gain` 除了相乘还有别的用途吗？** 这决定方案 B 是否安全。
3. **`--audio-gain` 命令行参数**（`modes/debug/mod.rs:212`）走的是哪一级？
   若与通道增益叠加，同样会双倍。

### 3.6 顺带确认：任务书的音量默认值写反了

实测 `GA_chs.exe!sub_4039C0`（`CAppFrame` 派生类构造）：

```c
*(_DWORD *)(*(_DWORD *)(this + 776) + 20) = sub_40C650();   // +0x14 → 700
*(_DWORD *)(*(_DWORD *)(this + 776) + 28) = sub_40C660();   // +0x1C → 179
*(_DWORD *)(*(_DWORD *)(this + 776) + 36) = sub_40C670();   // +0x24 → 658
```

| 函数 | 返回值 | 写入偏移 | 通道 | Gas1 字段 |
|---|---:|---|---|---|
| `sub_40C650` | **700** | `+0x14` | BGM | `volume_a` |
| `sub_40C660` | **179** | `+0x1C` | **语音** | `volume_b` |
| `sub_40C670` | **658** | `+0x24` | **音效** | `volume_c` |

**语音 = 179，音效 = 658。**

- `docs/38` §3.1 **是对的**
- 任务书「阶段 3 语音 658 / 阶段 2 音效 179」**把两者对调了**
- Rust 代码 `DEFAULT_VOICE_GAIN = 179` / `DEFAULT_SE_GAIN = 658` **是对的**，
  且代码注释已经标注了这个矛盾

**建议：修正任务书，`docs/38` 和代码都不用改。**

### 3.7 一个可能存在的第二 Bug（未验证）

Rust 侧 `centibels_to_amplitude` 把 `cb` 钳到 `[-4700, 0]`，
**意味着 `-10000` 会被钳回 `-4700`**。

原版 `Tick` 里 `cb <= -4700` 时才写 `-10000`（真静音），
但 `StartRamp` 的 `delta` 恰好把值送到 `-4700`，所以**正常路径永远走不到静音分支**。

**推论**：Rust 里没有「真静音」路径，`-4700` 幅度是 `0.00447` 而非 0。
这可能是「该静音时不静音」的另一个 bug，**与音量偏小是不同的症状**。

**未验证**：需要确认 Rust 静音是怎么实现的（`is_channel_muted` → `0.0` 直接返回，
看起来静音走的是另一条路径，可能没问题）。**列入存疑 Q8。**

---

## 4. Bug #7 光标

### 4.1 三二进制光标 API 对比（PE 导入表，`[ASM-VERIFIED]`）

| API | IksApp | Iks2DGrp | GA_chs.exe |
|---|---|---|---|
| `GetCursorPos` | ✅ 导入 | ✅ 导�� | ✅ 导入 |
| `ShowCursor` | ❌ **未导入** | ✅ 导入但**调用者为 0** | ✅ **有真实调用** |
| `SetCursorPos` | ❌ 未导入 | ✅ 导入但**调用者为 0** | ✅ 1 处调用 |
| `SetCursor` | ❌ | ❌ | ❌ |
| `ClipCursor` | ❌ | ❌ | ❌ |
| `GetCursorInfo` | ❌ | ❌ | ❌ |

**注**：`Iks2DGrp` 的 `ShowCursor`(`0x6209ed74`) 和 `SetCursorPos`(`0x6209edda`)
都是 6 字节 thunk，**xrefs_to 返回 0** —— 是死导入。

`IksApp` 另外导入了 `CD3DCursor` 的 9 个方法符号
（`Render` / `SetCursor` / `SetCursorPos` / `Update` / `Show` 等），
但 `Show` 只出现在 **EXE**。

### 4.2 ★ 原版机制：ShowCursor 计数收敛循环

`GA_chs.exe` 的 `0x403103` 段 `[ASM-VERIFIED]`：

```asm
0x00403103  mov  esi, dword ptr [0x4d3520]   ; esi = ShowCursor（函数指针）
0x00403109  push 1
0x0040310B  call esi                          ; ShowCursor(1)
0x0040310D  test eax, eax
0x0040310F  jge  0x403119                     ; 返回 >= 0 → 完成
0x00403111  push 1                            ; ★ 否则继续
0x00403113  call esi                          ; ShowCursor(1) 再来
0x00403115  test eax, eax
0x00403117  jl   0x403111                     ; 循环直到 >= 0
0x00403119  push 0x42010
0x0040311E  push 0x4e19e8
0x00403123  push 0x4eb444
0x00403128  push 0
0x0040312A  call dword ptr [0x4d3524]         ; 后续（另一 API）
```

**Win32 的 `ShowCursor` 维护一个内部显示计数器**：
- 返回值 `>=0` = 光标应当可见
- 返回值 `<0` = 光标应当隐藏

原版这段代码 = **反复 `ShowCursor(1)` 直到内部计数器归零或转正**。

### 4.3 这意味着什么

| 原版做法 | 常见 Rust 做法 | 差异后果 |
|---|---|---|
| 收敛循环：反复 +1 直到 `>=0` | 配对调用：`false` / `true` 各一次 | **一次漏配对 → 光标永久消失** |
| 内部计数器是 Win32 维护的 | `bool visible` 字段 | 状态与实际不符 |
| 进入场景时强制执行一次 | 依赖调用方记得恢复 | 切场遗留状态 |

**原版不信任调用方的配对，它主动把状态拉回已知值。** 这是防御式设计。

### 4.4 修复方向（三个方案，供决策）

| 方案 | 做法 | 优点 | 缺点 |
|---|---|---|---|
| **A** | 用 `i32 counter` 替代 `bool`，进入每个模式/场景时执行收敛循环 | 与原版语义一致 | 需要引入平台层 API |
| B | 保留 `bool`，但在模式切换时强制调用一次「确保可见」 | 改动小 | 仍不处理计数器 < -1 的情况 |
| C | 只排查并补齐现有配对的 `ShowCursor` 调用 | 零架构改动 | 治标，未来仍会漏 |

**我推荐 A**，但需要确认 Rust 侧当前是否有对应的 Win32 绑定。

### 4.5 附带发现：原版不裁剪鼠标坐标

`CD3DFrame::Run` 的 `0x620E4700` 段：
`GetCursorPos → ScreenToClient（无边界检查）→ CD3DCursor::SetCursorPos`

**原版把窗口外坐标也直接传下去**，不做边界裁剪。
对照点：`crates/rt-gfx/src/input.rs:153` 的 `CursorLeft` 分支。

如果 Rust 侧做了裁剪，行为会与原版不同（但对光标消失问题可能是缓解）。

---

## 5. 顺带发现的原版常量与语义（可直接用于核销）

这些不是 Bug，但填了原版档案的空缺，可直接用于 Rust 核销。

### 5.1 音量相关

| 项 | 值 | 地址 |
|---|---:|---|
| BGM 默认 | 700 | `sub_40C650` |
| 语音默认 | 179 | `sub_40C660` |
| 音效默认 | 658 | `sub_40C670` |
| 最低可听（厘贝） | -4700 | `MIN_ATTENUATION_CB` 语义 |
| 真静音（厘贝） | -10000 | `CDS::Tick` 内 |
| 淡出终点 | -4700 | `SetFadeOut` |
| 渐变角速度 | π×500/duration | `0x62042A00` |
| 停止淡出时长 | 100 ms | `StopWave` |
| 标题 BGM 停止 | 200 ms (`0xC8`) | `sub_41AB70` |
| CONFIG 试听停止 | 500 ms (`0x1F4`) | — |
| 默认淡入 | 3000 ms (`0xBB8`) | 原版全局默认 |

### 5.2 滚轮相关

| 项 | 值 | 地址 |
|---|---:|---|
| 滚动系数 | **0.001f** | `0x4D41C8` |
| 场景对象 size | `0x3ACC` | `0x405C70` |
| 场景对象 vtable | `0x4D415C` | ctor `0x4164D0` |
| 滚轮入队槽 | `vtable[+0x54]` = `0x418140` | `0x4D415C+0x54` |
| 多数场景的空桩 | `ret 0x10` | `0x412710` |

### 5.3 结构偏移（`CAppFrame` 派生主框架类）

| 偏移 | 类型 | 语义 | 证据 |
|---|---|---|---|
| `+0x2A8` | 0x54 字节 | `tagD3DAppCreateState` 副本 **同时被当作 `WNDCLASSEXA*`**（一址两用！） | `rep movsd ecx=15h` + `lea edx,[ebx+2A8h]` |
| `+0x310` | ptr | 0x2C 字节节点链表**哨兵**（自指） | `0x4039FF`/`0x403A01` |
| `+0x314` | ptr | 当前输入目标（引用计数） | `0x403C50` 析构时 `+0x314--` |
| `+0x344` | byte | 输入状态位：`bit0`=有输入目标 | `0x4048E0` 门控 |
| `+0x354` | — | — | — |
| `+0x134` | dword | 调度标志：`bit1`=传鼠标坐标 / `bit4\|bit8`=抑制 / `bit3`=全屏 | B004 |
| `+0x2A8` | — | 见上，一址两用 | B004 |

### 5.4 节点链表结构（解释 `[+0x310]` 的三层间接）

| 层 | 内容 | 写入点 |
|---|---|---|
| `[frame+0x310]` | 链表哨兵（0x2C 字节/节点，循环） | `0x4039FF`/`0x403A01` 自指 |
| `[node+0x00]` | 下一个节点 | — |
| `[node+0x08]` | 条目类型判别（`9` = 跳过 OnMouseMove） | `0x40494D` |
| `[node+0x18]` | **实际对象** | `0x4060C7` 头插时写入 |

### 5.5 CRT 判定修正（方法论产出）

FLIRT 对 VC6 静态 CRT **覆盖不全**，实测 `IksSnd` 一批 37 个里 34 个是 CRT 却未被识别。

修正后：

| | 修正前 | 修正后 |
|---|---:|---:|
| business | 6,807 | **6,548** |
| library | 2,177 | **2,436** |

净纠正 **348** 个。

**免排查结论**：`__sbh_*` 小堆在 XP+ 是**死代码**
（`_heap_select` @ `0x62049826` 在 NT5+ 直接返回 1，`dword_6205BEC8` 运行时恒为 1）。
可据此排除大量 CRT 分支对业务行为的影响。

---

## 6. 全部存疑项（诚实清单）

**共 27 条。每一条都明确标注「没查清」，不含猜测。**

### 6.1 Bug #1 相关（6 条，来自 BUG1.md §六）

| # | 存疑内容 | 影响 |
|---|---|---|
| Q1 | **sink 类的原版 C++ 类名未知**。EXE 无 RTTI（仅 5 个 std 异常串）、无导出、2DGrp 类名表无此类。只能按功能称「ADV 场景类（scene id 2, vtable `0x4D415C`, ctor `0x4164D0`, size `0x3ACC`）」 | 不影响修复，只影响命名 |
| Q2 | **`0x4D36C4/0x4D36C8` 这张 2 槽 `CGMan` 表为什么贴在主 vftable 前**。两个可能：(a) 本类多重继承 `CGMan`；(b) `CGMan` 子对象的次级 vftable 被链接器紧邻排放。**没找到「本类对象在哪个偏移上放 CGMan 子对象」的证据** | 不影响修复 |
| Q3 | **`scene+0x50` 的滚动子对象是什么类、`+0x90` 的物理单位是什么**。已知 `+0x90..+0x98` 是「当前/下界/上界」三连 float，系数 0.001。若 `+0x90` 是归一化 `[0,1]`，一格滚轮 = 0.001 显然过小（需 1000 格走满），所以更可能是「行号/瓦片坐标」量纲。**据此无法判定「一格滚轮 = backlog 翻一行」是否成立** | ⚠️ **直接影响修复正确性** |
| Q4 | **`+0x3A70` 的 type 值域（1/2/其它）分别代表什么按键语义**。只知道三条分派到 `0x44E4C0`/`0x44E1E0`/`0x44E120` | 影响键盘滚动 |
| Q5 | **`node+0x08` 类型判别中除 `9` 以外的取值**（尤其滚轮条目本身的类型值）未逐一定名。已确认 `type==9` 时跳过 `CGMan::OnMouseMove` | 影响多对象场景 |
| Q6 | **`0x4D45EC`（3D/地图场景类，ctor `0x42B620`，size `0x127B0`）为什么不直接把滚轮送到 `0x418140`，而是转 `0x423970(this+0x3538)`**。`0x423970` 内部未读，只确认它是 4 参数入口 | 影响 3D 场景滚动 |

### 6.2 Bug #6 相关（8 条）

| # | 存疑内容 | 影响 |
|---|---|---|
| Q7 | **`GetPath()` 的时间基准**。`this[70] = (*(*[ArgList+20] + 12))(*[ArgList+20])` 是跨 DLL 调用，判定为「取当前时间（秒）」但**未验证 ArgList 指向哪个对象** | ⚠️ 若时钟不同源，淡变速率会错 |
| Q8 | **Rust 侧是否真的没有「真静音」路径**。`centibels_to_amplitude` 钳到 `[-4700,0]`，`-10000` 会被钳回 `-4700`。但 `is_channel_muted` 走 `0.0` 直接返回，可能没问题。**未验证** | 可能是另一个 bug |
| Q9 | **`[68]/[69]`（整数厘贝）与 `[70]/[71]/[72]`（浮点时间）如何配合**。`Tick` 里用整数路径，但 `startT/endT/omega` 是时间路径。**我确认了公式但没确认谁在驱动 `t`**（应为 `CMMTimer`，未反编译验证） | 影响长淡变的精度 |
| Q10 | **`0x620426D7` / `0x620426E1` 处的另一条初始化路径**。`mov dword [esi+0x110], 0xffffeda4` 直接把 base 设为 -4700，说明有「一开始就静音」的路径，未深挖 | 影响初始化 |
| Q11 | **`flags` 位定义的完整表**。已确认：`bit0`=有效、`bit4`=上升、`bit5`=下降、`0x10000`=淡出中、`0x20000`=已淡出。其余位（`0x4000000`、`0x80FCFFFF` 掩码涉及的高位）未解 | 影响边界情况 |
| Q12 | **两级增益结构的设计初衷**。`PlayRequest.gain` × `runtime_gain(channel)` 是刻意设计还是历史遗留？**这决定修复方案 A/B 哪个对** | ⚠️ **直接影响方案选择** |
| Q13 | **`runtime_gain` 除相乘外是否还有其他用途** | ⚠️ 决定方案 B 是否安全 |
| Q14 | **`--audio-gain` 命令行参数走哪一级**，是否与通道增益叠加 | 影响调试路径 |

### 6.3 Bug #7 相关（2 条）

| # | 存疑内容 | 影响 |
|---|---|---|
| Q15 | **`0x403103` 这段循环所在函数是什么**（函数名/职责未定）。只知道它在 `CD3DCursor` ctor `0x403000` 之后、`0x402FF6` 的 `ret 4` 之后 | 影响修复位置 |
| Q16 | **Rust 侧现有 `ShowCursor` 调用是否有不配对的**。**未排查** | ⚠️ 直接影响是否有 Bug |

### 6.4 方法论/数据（5 条）

| # | 存疑内容 | 影响 |
|---|---|---|
| Q17 | **`save_load` 功能域只识别出 1 个函数**，明显偏少。`GAP0`/`GAS1` 魔数不在 IDA 字符串表里 | 存档相关批次会漏 |
| Q18 | **IDA 导出的函数列表有重复项**（`IksApp` 的 `0x620E1F00`、`0x620E2110` 各出现 2 次）。已去重，但**根源未查**（IDA 导出 bug？） | 已缓解 |
| Q19 | **`Iks3DGrp` 无 `index.json`**，函数边界靠 `.asm` 的 `proc near` 解析（1,372 个）。合并后 IDA 报 1,863，**差异 491 个未解释** | ⚠️ Iks3DGrp 数据可能不准 |
| Q20 | **IDA/`index.json`/Ghidra 三者的函数数不一致**（`IksSnd`: index.json 574 / IDA 576 / Ghidra 618）。IDA 的 `unnamed=138` 恰好等于 index.json 的 `sub_*`=138，但**总差 2 个未解释** | 低影响 |
| Q21 | **`0x62049826` 的 API 特征**：它有 `GetEnvironmentVariableA`/`GetModuleFileNameA`/`GetVersionExA` 三个 API，我的 CRT 判定第一版因「不全是 CRT API」漏掉了它。**现在靠字符串规则抓到，但这类混合特征函数可能还有漏网** | 可能还有少量 CRT 未识别 |

### 6.5 其他（6 条，来自 B004/B005/B011）

| # | 存疑内容 | 来源 |
|---|---|---|
| Q22 | `0x620E2580` `EnumDevice`（3099 B，只做高层流程，未细看） | B004 |
| Q23 | `0x620E1EA0`（设备虚表 `+0x90` 槽方法名未确认，参数个数与 DX8 槽序矛盾） | B004 |
| Q24 | `0x620E31A0`（容器类型未确认） | B004 |
| Q25 | `0x620E3290` 的 `+0xD8` 字节来源**看不懂**，疑似 IDA 解码瑕疵，需直接看原始机器码 | B004 |
| Q26 | `0x62046510` 系列的 `&&` 语义陷阱：「命中返回 0、不命中返回 -1」，所以 `0x62046130` 的 `if (A && B && C)` 实际是「三者都不命中才普通 free」 | B011 |
| Q27 | B011 里 `__sbh_*` 各块的精确符号名（`.asm` 里 `___sbh_*` 是折叠独立条目，未逐字落到函数地址） | B011 |

---

## 7. 我犯的全部错误（含纠错过程）

**这一节保留全部错误，不删改。理由是：错误本身也是证据，未来可能证明其中某个判断是对的。**

### 7.1 错误清单

| # | 错误 | 谁发现的 | 性质 | 后果 |
|---|---|---|---|---|
| E1 | **CRT 判定用正则而非 FLIRT** | 我自己 | 方法论 | `IksSnd` 判出 23 个 CRT，实际 277 个，**差 10 倍** |
| E2 | **虚表误判**：把 `off_620577D8` 当 CDS 虚表 | 我自己（双引擎交叉验证） | 事实 | 那是 MSVC 导出名表（槽位按函数名字母序） |
| E3 | **调用边只取函数入口 xref** | 我自己 | 方法论 | 调用边 693 → 修正后 15,258，**漏 95%** |
| E4 | **字符串用自写 GBK 扫描** | 我自己 | 方法论 | 产生 `;羥蹼<PP兝鼖蜳鑌` 这类机器码误判噪声 |
| E5 | **字符串噪声过滤器第一版失效** | 我自己 | 实现 | 只看「有没有 ASCII」会放过噪声（该串含 4 个 ASCII） |
| E6 | **CRT 二次判定第一版误伤业务函数** | 我自己 | 实现 | `CAppFrame::InitModulePath` 只调 `GetModuleFileNameA`+`CharPrevExA`，被判成 CRT。修正：**有 MSVC 装饰名的一律不判 CRT** |
| E7 | **CRT 纠正数算错：说 548，实际 348** | 我自己 | 算术 | 三处文档已改 |
| E8 | **两层数据打架**：改完 `build.py` 只重跑 build，摘要层还是旧的 | 我自己 | 流程 | 事实层 library=2,436 vs 摘要层 2,177 |
| E9 | **重跑 `summarize.py` 冲掉 89 条 `verified`** | 我自己 | 流程 | 加幂等保护修复 |
| E10 | **校验脚本自己有 bug**：用 `dict[ea]` 存记录，遇重复 EA 静默去重，报「10347≠10349」假错误 | 我自己 | 实现 | 改用 `Counter` |
| E11 | **Bug #1 结论 v1 错**：「滚轮丢失是因为 OnMouseWheel 是空壳」 | 子代理 B005 | 判断 | 漏查 EXE 派生覆写 |
| E12 | **虚表基址用 `0x4D36C0`，实际应为 `0x4D36CC`** | 子代理 bug1-exe | 事实 | `+0x4C` 落到 `0x4048A0` 而非 `0x4048E0` |
| E13 | **虚表槽映射说「k ↔ k+3」，实际 1:1** | 子代理 bug1-exe | 事实 | 同一根源（E12） |
| E14 | **Bug #6 初判**：「把厘贝当线性幅度」 | 我自己（核实 Rust 代码后） | 判断 | Rust 音量数学全对，真根因是双重增益 |
| E15 | **Bug #7 初判**：「排查转向 Iks2DGrp」 | 我自己（查 PE 后） | 判断 | Iks2DGrp 那两个是死导入，真入口在 EXE |
| E16 | **`behavior_evidence.rs:443` 引用错槽**（`0x4048A0` 应为 `0x4048E0`） | 子代理 bug1-exe | 事实 | E12 的连锁错误 |
| E17 | **派子代理没设硬超时** | 我自己 | 流程 | `bug1-exe` 跑 50 分钟不写盘，两次催促才交付 |
| E18 | **`docs/38` 说 `SetFadeOut` 是「线性」** | 我自己（读机器码） | 文档错误 | 实为正弦包络，已修正 4 处 |
| E19 | **`docs/38` 说曲线是「半周期」** | 我自己 | 文档错误 | 实际四分之一正弦（相位终值 π/2） |
| E20 | **任务书音量默认值对调**（语音/音效） | 我自己（实测） | 上游文档错误 | 语音 179 / 音效 658，不是 658/179 |

### 7.2 错误的分类统计

| 类别 | 数量 | 说明 |
|---|---:|---|
| 方法论错误（工具/流程选错） | 8 | E1/E3/E4/E8/E9/E10/E17 + E2 |
| 事实判断错误（地址/结构搞错） | 5 | E5/E6/E12/E13/E16 |
| 判断错误（结论方向错） | 3 | E11/E14/E15 |
| 算术/文档错误 | 4 | E7/E18/E19/E20 |

### 7.3 最重要的三条教训

**教训 1：虚表基址必须从构造函数里的 `mov [reg], imm` 反查，不能猜。**

`0x4D36C0` → deleting dtor，`0x4D36CC` → 真正 vtable 第 0 槽。
差 12 字节，导致 `+0x4C` 落到相邻兄弟槽（`0x4048A0` vs `0x4048E0`），
两个函数开头几乎相同，肉眼无法区分。

**教训 2：伪 C 会被机器码推翻，必须交叉验证。**

本项目已三次发生（E2/E12/E18）。**判定虚表、跳转表、常量这三类信息时，
必须看机器码，不能只信 Hex-Rays。**

**教训 3：子代理要设硬超时���并且允许它「写半页」。**

`bug1-exe` 质量很高（E12/E13/E16 都是它挖的），但跑 50 分钟不写盘。
如果它中途崩溃，这些发现全丢。**「先写盘再继续」应该写进任务书。**

### 7.4 关于「万一以后证明是对的」

保留错误记录的理由：

1. **有些「错误」可能是信息不全导致的暂定判断**。
   例如 E11（滚轮在 EXE）在只看 IksApp 时是对的，看到 EXE 才错。
   如果未来发现某个 EXE 版本没有覆写，E11 又会成立。
2. **错误的推理路径本身有价值**。E12 的推理过程（从 ctor 找 vtable）
   是正确方法，只是我执行时看错了地址。
3. **避免重复踩坑**。E8/E9/E10 这类流程错误，下次改代码时一定会再遇到。

---

## 8. 工具链踩坑全记录

### 8.1 IDA Pro 9.1 idalib

| # | 坑 | 现象 | 解法 |
|---|---|---|---|
| T1 | **Python 版本** | `import idapro` 在 3.14 下崩溃 `0xC0000005`（访问冲突） | **必须用 Python 3.11**（`F:\python311`） |
| T2 | `IDADIR` 未设 | `Cannot load IDA library file idalib.dll` | 显式 `$env:IDADIR='D:\idapro91'` |
| T3 | **MCP 端口** | 换端口后 `ida-pro-mcp` 客户端连不上 | **必须 13337**（客户端代理默认值） |
| T4 | `.i64` 文件锁 | `open_database rc=4` | 同一 `.i64` 只能一个进程；先 `idb_close` |
| T5 | `mode` 参数 | `Unknown mode: 'worker'` | 只接受 `force_gui`/`force_headless`/`prefer_gui`/`prefer_headless` |
| T6 | 工具参数 | `database is required` | **每次调用都要带 `database=<session_id>`** |
| T7 | `get_int` 参数 | `unexpected parameters: ['addr']` | 只接受 `queries` 数组 |
| T8 | `idautils.Strings()` | unpack 错误 | StringItem 不是 tuple，用 `.ea`/`.strtype`/`str(item)` |
| T9 | 进程退出码 | 正常结束时 `exit code: 1` | IDA kernel 析构问题，**无害**，不要当失败 |
| T10 | MCP 会话随服务重启丢失 | `Session not found` | 重新 `idb_open` |

### 8.2 Ghidra 12.2 headless

| # | 坑 | 现象 | 解法 |
|---|---|---|---|
| T11 | 扩展版本必须精确匹配 | 装不到 12.1 | `GhidraMCP-7.1.0` 的 `extension.properties` 写 `version=12.2` |
| T12 | 端点名不是想当然 | `/get_xrefs` 404 | 实际是 `/get_xrefs_to` |
| T13 | classpath 要现算 | 启动失败 | 解 jar 提取全部端点 |

### 8.3 环境/构建

| # | 坑 | 现象 | 解法 |
|---|---|---|---|
| T14 | `uv run` 缓存目录 | `Failed to initialize cache ... os error 5` | 绕过 uv，直接 `F:\python311\python.exe` |
| T15 | **PowerShell 读 `.ps1` 中文乱码** | `Unexpected token '鏈氨缁'` | `.ps1` 必须加 **UTF-8 BOM**，或写成纯 ASCII |
| T16 | **占位符替换规则** | `GA_chs_window` 会被当成模板变量 | 用字符串拼接构造，或确认是显示层遮蔽 |

### 8.4 本项目特有

| # | 坑 | 现象 | 解法 |
|---|---|---|---|
| T17 | 字符串表不可全信 | 机器码被误解成罕见汉字 | 只用 IDA 串表精确串首 + ASCII/CJK 占比过滤 |
| T18 | 函数列表有重复 | 2 个 EA 各出现 2 次 | `seen_ea` 去重；校验用 `Counter` |
| T19 | 批次划分不能只看功能域 | `IksSnd` 一批 90% 是 CRT | 切批前先跑 CRT 二次判定 |
| T20 | MCP 额度 | 万级函数逐调用太慢 | 普查走脚本，MCP 留给单点深挖 |

---

## 9. 方法论教训

### 9.1 静态文件取证 ≥ 盲目调 MCP

三个子代理跑批时 IDA 会话恰好为空，全部改用 `reverse/ida_asm/*.asm` +
`reverse/ida_pseudo/*.c`，**结果质量反而更高**：

- 反汇编文本可逐条核对，不受 MCP 额度限制
- `[ASM-VERIFIED]` 仍然成立（真读到了机器码）
- 逼出了「手工解码 3 张 switch 跳转表」这种比伪 C 更硬的证据

**分工**：MCP 用于单点深挖；批量建档优先用仓库内静态导出文件。

### 9.2 子代理会推翻主程结论 —— 必须保留独立判断权

实测：子代理 B005 推翻了我「滚轮丢失」的判断；
子代理 bug1-exe 推翻了我「虚表基址 + k↔k+3 映射」。

**因此**：
- 任务书必须写「看不懂就写看不懂，绝不编造」
- 主程必须**独立复核**子代理的每条关键断言（我写了 7 个 verify 脚本）
- 复核脚本要落盘（可复现证明）

### 9.3 流水线必须幂等

改了分类逻辑必须全链路重跑，且重跑不能冲掉已有成果。

**标准顺序**：

```powershell
python tools/remap/build.py           # 事实层
python tools/remap/summarize.py --all # 摘要层（保留 verified）
python tools/remap/merge_batches.py   # 回填子代理结论
python tools/remap/domain_index.py    # 功能域
python tools/remap/plan_batches.py    # 重新切批
python tools/remap/track.py           # 进度
python tools/remap/verify/check_consistency.py   # 必须 exit=0
```

### 9.4 报告要区分「原版有什么」和「我们接没接」

Bug #1 的真根因是后者。只查前者会得出「原版有、我们也该有」的错觉。

---

## 10. 复现与验证

### 10.1 全部验证脚本（均 `exit=0`）

| 脚本 | 验证什么 | 关键输出 |
|---|---|---|
| `verify/verify_b005_wheel.py` | 滚轮链路 | `0x4D36CC+0x4C → 0x4048E0`、`call [edx+0x54]` |
| `verify/verify_bug1_exe.py` | EXE 侧断言 | `0x4D415C`、`0x418140`、`0x3A83126F=0.001f` |
| `verify/verify_b011_volume.py` | 音量常量 | `push 0xffffeda4` = -4700 |
| `verify/bug6_volume_math.py` | 曲线数学 | 相位终值恒为 π/2 |
| `verify/bug6_double_gain.py` | 双重增益量化 | BGM 44.67% |
| `verify/verify_b004_cursor.py` | 光标 API | `ShowCursor` 等全部「未导入」 |
| `verify/check_consistency.py` | 两层数据一致 | `=== 全部通过 ===` |

```powershell
# 一次跑全部
Get-ChildItem tools/remap/verify -Filter "*.py" | ForEach-Object {
    python $_.FullName; "exit=$LASTEXITCODE  $($_.Name)"
}
```

### 10.2 重跑索引（如需）

```powershell
# 1) IDA 全量导出（约 8 分钟，需先关掉占用 .i64 的 MCP 会话）
$env:IDADIR='D:\idapro91'
F:\python311\python.exe tools/remap/dump_ida.py

# 2) 生成全部索引（约 2 分钟）
python tools/remap/build.py
python tools/remap/summarize.py --all
python tools/remap/domain_index.py
python tools/remap/plan_batches.py
python tools/remap/track.py
python tools/remap/verify/check_consistency.py
```

### 10.3 MCP 服务

```powershell
# 启动（独立常驻进程，与会话无关）
tools\remap\start-mcp.bat
# 停止
tools\remap\stop-mcp.bat
# 健康检查
powershell -File tools\remap\check-mcp.ps1
```

预期输出：

```
IDA (13337):  OK  - 66 tools
Ghidra (8089): OK  - headless v7.1.0  program: IksSnd.dll
```

---

## 附录 A：本档案引用的底层文档

| 文档 | 内容 | 规模 |
|---|---|---|
| `02-batches/out/BUG1.md` | 滚轮完整链路 + sink 定名 + 存疑 | 411 行 |
| `02-batches/out/BUG6.md` | 音量链路 7 个函数伪 C + 数学 | 295 行 |
| `02-batches/out/B004.md` | IksApp 40 个窗口函数 | 569 行 |
| `02-batches/out/B005.md` | CAppFrame 虚表 33 槽 | 498 行 |
| `02-batches/out/B011.md` | IksSnd 37 个（34 CRT） | 347 行 |
| `04-核心结论台账.md` | 5 条结论 + 纠错记录 | 360 行 |

## 附录 B：数据规模

| 指标 | 数值 |
|---|---|
| 总函数（6 二进制） | **10,349** |
| business | 6,548 |
| library（含 CRT 修正） | 2,436 |
| thunk | 1,365 |
| 已完成深度建档 | 100 个（`verified`） |
| 已完成批次 | 3 / 365 |
| 专项收口 | 2（BUG1 / BUG6） |
| 调用边 | 15,258 |
| 虚表 | 140 个 / 3,101 槽 |
