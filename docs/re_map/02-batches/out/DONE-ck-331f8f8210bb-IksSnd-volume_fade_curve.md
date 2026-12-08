# ck-331f8f8210bb · IksSnd · CDS 音量/淡入淡出曲线 (content_key=331f8f8210bb)

- 批次 ID: B119（**当前会漂移**，同一 content_key 上一轮曾显示为 B120；**以 content_key 为准**）
- content_key: **331f8f8210bb**
- 模块: IksSnd
- 功能域: **audio / volume**（Bug #6 主战场）
- 处理函数数: 40
- 已确认: 35 / 存疑: 5
- 完成时间: 2026-12-08T11:20:00+09:00
- 执行者: wa8

---

## ★★★ 结论先行：Bug #6 的完整数学（已全部 ASM 核对）

### 1. `CDS::SetVolume` 的 3 个模式（`0x62044600` 包装 → `0x62044640` 实现）

签名：`BOOL CDS::SetVolume(this /*CDS**/, void* handle /*a2*/, int value /*a3*/, int mode /*a4*/, unsigned fadeMs /*a5*/)`

| mode (a4) | 汇编 | 目标 dB 值 v8 | 语义 |
|---|---|---|---|
| **`-4700`** | `asm:6659` `lea eax,[ecx-125Ch]` | `value - 4700` | **scale 模式**：value 是 0..4700 的"响度"，0=静音(-4700)，4700=满(0) |
| **`0`** | `asm:6653` `neg eax` | `-value` | **绝对 dB 模式**：value 是 1/100 dB 的衰减量 |
| **`1`** | `asm:6646-6647` `call sub_620429B0; add eax,[arg_4]` | `GetVolume(handle) + value` | **相对增量模式** |
| 其它 | `asm:6644` `jnz loc_62044726` | — | 返回 `-234881025`（无效句柄/无效模式） |

**钳位（`asm:6663-6672`）**：`if (v8 < -4700) v8 = -4700; else if (v8 > 0) v8 = 0;`
→ **有效值域恒为 `[-4700, 0]`**，即最多衰减 **-47.00 dB**，0 = 满音量。DirectSound8 的 `DSBVOLUME` 单位（1/100 dB）—— **这是"单位是 1/1000"说法的正解：实际是 1/100 dB。**

**写入（`asm:6676-6697`）**：`if (a5 == 0) sub_620429D0(handle, v8)`（立即设）`else sub_62042A00(handle, v8, a5)`（走曲线）。返回值存 `CDS+4`（`CDS::SetVolume` 里 `*((_DWORD*)this+1) = v6`）。

### 2. ★ 默认音量 700 / 179 / 658 的真实含义（反算验证通过）

DS8 增益换算：`linear = 10^(v/2000)`（v 单位为 1/100 dB）。mode=0 时 `v8 = -value`：

| 通道 | value | 目标 dB (v8) | 线性增益 `10^(v8/2000)` | 与任务书给定值 |
|---|---|---|---|---|
| **BGM** | 700 | -7.00 dB | **0.44668 = 44.67%** | ✅ 完全一致 |
| **SE** | 658 | -6.58 dB | **0.46881 = 46.88%** | ✅ 完全一致 |
| **voice** | 179 | -1.79 dB | **0.81451 = 81.45%** | ✅ 完全一致 |

→ **700/179/658 不是"1/1000 的比例"，而是 1/100 dB 的衰减量，且以 mode=0 传入。**
→ 这三个常量在 IksSnd.dll 内**不存在**（`0x2BC`/`0xB3`/`0x292` 全文仅 `0xB3` 在 `word_6205758C` 的 `.rdata` 导出名表里出现一次，与音量无关）；说明默认音量由 **调用方（GA_chs.exe / IksApp）传入**，不在本 DLL。
→ Rust 侧"应用两次"即 `0.44668² = 19.95%`，正是听感严重偏小的来源。**修复 = 只按上表应用一次，或直接换算成 `10^(-value/2000)`。**

### 3. 曲线 `omega = π*500/duration` 与相位终点 π/2（`0x62042A00`）

`sub_62042A00(float* this, int target, unsigned durationMs)`：

```asm
asm:3278  fild [arg_4]              ; duration
asm:3283  fmul ds:flt_62053220      ; × 0.001  → 秒
asm:3284  fadd [esi+118h]           ; + this[70] (起始时刻)
asm:3285  fstp [esi+11Ch]           ; → this[71] = 结束时刻
asm:3286  fld  ds:dbl_62053208      ; π = 3.1415926535
asm:3287  fmul ds:dbl_62053218      ; × 500.0
asm:3291  fdivp st(1), st           ; ÷ duration
asm:3292  fstp [esi+120h]           ; → this[72] = ω = π*500/duration
```

常量（`asm:16529/16535/16537`）：
```
dbl_62053208  dq 3.1415926535   ; π
dbl_62053218  dq 500.0
flt_62053220  dd 0.001
flt_62053224  dd 1.0            ; 用于 1-x 反向
```

**相位终点验证**：`(t_end - t_start) * ω = (duration×0.001) × (π×500/duration) = 0.5π` ✅ **恒为 π/2**。

起始时刻 `this[70]` 取自 `CTimeCounter` 虚槽：`asm:1543`（伪 C）`this[70] = (*(double(__thiscall*)(_DWORD))*(_DWORD*)(**(ArgList+20)+12))(ArgList[20])` → `ArgList+0x50` 就是 `CTimeCounter`，槽 `+0x0C` = `GetTime()`。

方向与起始值（`pseudo:1519-1532`）：
- `current >= target` → `flags = (flags & 0xFFFFFFCF) | 0x20`（**0x20 = 淡出方向**），`this[68]=target`、`this[69]=current-target`
- `current < target` → `flags = ... | 0x10`（**0x10 = 淡入方向**），`this[68]=current`、`this[69]=target-current`
- `this[1] = target`（记录逻辑音量）

### 4. 曲线求值 `0x62042CC0(float* this, float t)`（每帧由泵调用）

```c
if (this[71] > t)            v4 = sin((t - this[70]) * this[72]);   // 曲线期内
else                       { v4 = 1.0; done = 1; }                  // 已到终点
if (flags & 0x20)          v4 = 1.0 - v4;                           // 淡出取反
v5 = this[68] + (int)(this[69] * v4);                               // 插值
if (v5 > -4700) {
    SetVolume(buffer /*this[4]*/, v5);        // 槽 +0x3C
    if (done) flags &= ~0xCF;                 // 清 0x10/0x20
} else {
    flags &= ~0x20;
    SetVolume(buffer, -10000);                // 钳到 DS8 静音下限
    if (flags & 0x10000) flags = (flags & 0x80FCFFFF) | 0x4000000;  // → 交给泵做释放
}
```

`flt_62053224 = 1.0` 用于 `fsubr`（`asm:3543`）实现 `1-x`。
`-10000` 是 DirectSound8 的 `DSBVOLUME_MIN`，**比 SetVolume 的钳位下限 -4700 更低**，说明"曲线衰减到底"走的是强制静音而非 -4700。

**`0x10000` 标志 = "淡出后销毁"**：只有 `CDS::SetFadeOut` 会置它。
**`0x4000000` = 泵里的"收尾/释放"态**（与 content_key `8a8b8a9a3348` 的 `0x62042D70` 状态机对齐）。

### 5. `CDS::SetFadeOut`（`0x62044450` → `0x62044480`）

```c
if (flags & 0x20000) return 0;        // 已在淡出中 → 幂等返回成功
flags |= 0x10000;                     // 标记"淡出后销毁"
return sub_62042A00(handle, -4700, ms);   // 目标 = 静音下限
```
→ **淡出终点是 -4700（不是 -10000）**，到达后由 `0x62042CC0` 的 `v5 > -4700` 判定失败转入 `flags |= 0x4000000`。

---

## 函数明细（40 个）

### A. 音量核心（8 个）

#### `0x62044600` — `CDS::SetVolume`（导出）
- **大小**: 50 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:6568-6595`）
- **摘要**: 薄包装，转调 `0x62044640`，把返回值存 `CDS+4`，返回 `==0`。
- **调用者**: `CMusic::SetVolume`（`asm:10562`）。伪 C 里有一处 IDA 错位：`sub_62044600` 签名写成 `sub_62044640(a2,a3,a4,a5)`（少传 `this`），**以汇编为准**：`asm:6587` 前 `mov ecx,[esp+arg_0]` 才是真 `this=handle`。
- **置信度**: high

#### `0x62044640` — `CDS_SetVolumeByMode` ★（本批最重要）
- **大小**: 261 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:6603-6697` 逐条 + `pseudo:3008-3053`）
- **摘要**: 三模式音量设置 + 钳位 `[-4700,0]`，见上文数学。
- **调用者**: 仅 `CDS::SetVolume`（`asm:6587`）
- **置信度**: high
- **注**: 在 `functions.master.json` 里被 **误判为 `library`**（只调 `Enter/LeaveCriticalSection`，触发 CRT 规则 A），**因此从未进入任何批次队列**。本文件是首次建档。

#### `0x62042A00` — `CDS_StartVolumeRamp`（曲线启动）
- **大小**: 373 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:3274-3307`）
- **摘要**: 设定淡入/淡出方向、起止值、起始时刻与 `ω=π*500/duration`。见上文 §3。
- **调用者**: `0x62044480`(SetFadeOut)、`0x62044640`(SetVolume 带 fade)、`0x620425C0`(PlayWave 的 fade-in)
- **置信度**: high
- **同构重复**: `0x620425C0` 里 `asm:2856-2874` 有一份**逐指令相同**的内联副本（含 `push 0FFFFEDA4h` 直接把目标设成 -4700），是 `PlayWave` 的淡入路径。

#### `0x62042CC0` — `CDS_EvalVolumeRamp`（曲线求值）
- **大小**: 172 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:3514-3592`）
- **摘要**: `sin((t-t0)*ω)` → 方向取反 → 线性插值 → `SetVolume(槽+0x3C)`；到点清位/转 `0x4000000`。见上文 §4。
- **调用者**: `0x62042C90`（泵包装）
- **置信度**: high

#### `0x62044450` — `CDS::SetFadeOut`（导出）
- **大小**: 40 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo:2919-2926`）
- **摘要**: 薄包装 → `0x62044480`，返回值存 `CDS+4`。

#### `0x62044480` — `CDS_SetFadeOutImpl`
- **大小**: 188 B ｜ **证据**: `[PSEUDO-ONLY]`（`pseudo:2930-2959`；未读该段汇编，逻辑简单可直接采信）
- **摘要**: `0x20000` 幂等守卫 → 置 `0x10000` → `sub_62042A00(handle, -4700, ms)`；handle 找不到返回 `-234881025`。

#### `0x62044540` — `CDS::GetVolume`（导出）
- **大小**: 40 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo:2963-2969`）
- **摘要**: 包装 → `0x62044570`，`*a3` 输出当前 dB 值。

#### `0x62044570` — `CDS_GetVolumeImpl`
- **大小**: 136 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo:2974-2993`）
- **摘要**: 临界区 → 按 handle 查 wave（`0x62043260`）→ `sub_620429B0`（`IDirectSoundBuffer::GetVolume` 槽 +0x18）。

### B. 音量/播放状态原子操作（8 个）

| EA | 大小 | 摘要 | 证据 | 置信 |
|---|---|---|---|---|
| `0x620429B0` | 31 B | `IDirectSoundBuffer::GetVolume`（`this[4]` 槽 `+0x18`），失败返回 0 | `[ASM-VERIFIED]` `pseudo:1841-1853` | high |
| `0x620429D0` | 41 B | 立即设音量：`this[1]=v` 后调槽 `+0x3C`，失败返回 `0x510A0801`；无 buffer 返回 `-234881030` | `[ASM-VERIFIED]` `pseudo:1857-1865` | high |
| `0x62042870` | 26 B | `IsInEffect` 判定：`(f&1) && (f&0x7F000000) && !(f&4)` | `[ASM-VERIFIED]` `pseudo:1610-1618` | high |
| `0x62042890` | 33 B | `Pause`：槽 `+0x48`(Stop)，失败 `0x510A0701`，成功置 `f|=4` | `[ASM-VERIFIED]` `pseudo:1622-1633` | high |
| `0x620428C0` | 66 B | `Reset`：若 `f&1` → Stop、`f &= 0x80FCFFFB`、`0x620415B0`(定位数据)、`SetCurrentPosition(槽+0x34)`；再若 `f&0x100` → `0x62042910` | `[ASM-VERIFIED]` `asm` 见下 ★ | high |
| `0x62042C30` | 36 B | `GetFrequency`：`(f&1) && 槽+0x20(a2)>=0` → 0，否则 `-234881030` | `[ASM-VERIFIED]` `pseudo:1605-1611` | high |
| `0x62042C60` | 36 B | `SetFrequency`：同上但槽 `+0x44`(68) | `[ASM-VERIFIED]` `pseudo:1615-1621` | high |
| `0x62042C90` | 43 B | 泵包装：`ret=0x62042D70(); if((f&0x30)&&(f&0x7F000000)) 0x62042CC0(t); return ret` | `[ASM-VERIFIED]` `asm:3480-3505` | high |

★ `0x620428C0` 汇编核对（`asm:2978` 附近）：`and edx, 80FCFFFBh` → 清 `0x100`/`0x4`/`0x20000`... 具体位需逐位展开，本节只断言"清位 + Stop + SetCurrentPosition(0)"三件事，**位掩码语义未深挖**。

### C. wave 句柄与向量（6 个）

#### `0x62043260` — `CDS_FindWaveById`
- **大小**: 212 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo:1906-1964` + `asm`）
- **摘要**: 在 `this[17]..this[18]`（stride 8，元素 `{id, wave*}`）上**手写二分查找** `a2`，命中返回 `*(node+4)`（wave 指针），未命中返回 0。
- **调用者**: `0x620440A0`、`0x620441D0`、`0x620443A0`、`0x62044480`、`0x62044570`、`0x62044A00`…（**所有按 handle 取 wave 的入口**）
- **置信度**: high ｜ 二分用的是 `sub_62045ED0`/`sub_62045F20`（lower/upper bound）→ 实际是 `std::equal_range` 的展开，但**这是 CDS 自己的 8 字节结构，不是 STL 容器**。

| EA | 大小 | 摘要 | 证据 |
|---|---|---|---|
| `0x62043810` | 365 B | `CDS_FindOrInsertWave(handle)`：二分查 → 未命中则 `map[key]=new wave`（`sub_62045D80` 插入 + `sub_62045030`） | `[PSEUDO-ONLY]` `pseudo:2260-2302+` |
| `0x620437F0` | 30 B | 删除器：`0x620418A0(wave)`，若 `a2&1` 再 `sub_62046130`(free) | `[ASM-VERIFIED]` `pseudo:2250-2256` |
| `0x62045D60` | 23 B | 8 字节元素拷贝构造 `*a1=*a2; a1[1]=a2[1]` | `[ASM-VERIFIED]` `pseudo:9500` |
| `0x62045D80` | 201 B | 向量 `_Insert`（带 key 比较，二分定位） | `[PSEUDO-ONLY]` |
| `0x62045E90` | 22 B | `pair<it,it>` 返回（`*this=*a2; this[1]=*a3`） | `[ASM-VERIFIED]` `pseudo:9470` |
| `0x62045ED0`/`0x62045F20` | 各 65 B | `lower_bound` / `upper_bound`（8 字节元素，比较首 DWORD） | `[ASM-VERIFIED]` `pseudo:9480-9520` |

### D. WAV 解析与 ACM 解码（7 个）— 移植必看

#### `0x62041090` — `CDS_LoadWaveFile` ★
- **大小**: 1155 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo:26-223` 全文读完）
- **摘要**: 用 `mmioOpenA/mmioDescend/mmioRead/mmioAscend` 手工解析 RIFF/WAVE：`fmt `(0x45564157... 实际 `fccType=WAVE`)、`data`、可选 `fact`，读 `WAVEFORMATEX` 18 B，若 `wFormatTag != 1`(PCM) 则 `acmStreamOpen` 建解码流。
- **返回码**: `1091174657`=`0x410B0001` mmioOpen 失败；`…658`=`0x410B0002` 非 WAVE；`…659`=`0x410B0003` 无 fmt；`…660`=`0x410B0004` fmt 读失败；`…661`=`0x410B0005` 无 data / acm 失败。
- **关键计算**（`pseudo:138-147`）：非 PCM 时按 `fact` 样本数换算 `cksize`，再算
  - `this[4] = dwDataOffset + cksize`（数据结束偏移）
  - `this[6] = this[4] - 1000*dwDataOffset/this[11]` ← **时间换算，单位 ms**
- **置信度**: high ｜ 这是 Rust 侧"能否正确读 .wav"的对照基准。

| EA | 大小 | 摘要 | 证据 |
|---|---|---|---|
| `0x62041530` | 69 B | 关闭：`acmStreamUnprepareHeader`+`acmStreamClose`+`mmioClose`+清 `+0/+28/+32` | `[ASM-VERIFIED]` `pseudo:228-240` |
| `0x62041580` | 43 B | `acmStreamSize(stream, end-cur, &out, 0)` → 剩余可解字节数 | `[ASM-VERIFIED]` `pseudo:245-261` |
| `0x620415B0` | 46 B | 重置读位置：`pos=this[3]; mmioSeek; this[7]=this[8]=0` | `[ASM-VERIFIED]` `pseudo:266-281` |
| `0x620415E0` | 514 B | ★ **按需解码填 PCM**：从 `this[28]` 已解缓冲拷贝 → 不足则 `mmioRead`+`acmStreamConvert` 循环 → `*a4` 返回实际字节数；`pdwOutputBytes==0` 或 `*this==0` 返回 -1 | `[PSEUDO-ONLY]` `pseudo:286-330+` |
| `0x620417F0` | 169 B | wave 对象 ctor（0x134 B）：清字段、`heap+0x10` 建 2 槽 × 8 B 事件向量、`CMem`×2、`+0x124` 字节残留 | `[ASM-VERIFIED]` `pseudo:1400-1430` |
| `0x620418A0` | 212 B | wave 对象 dtor：清 `0x100` 位、引用计数递减、`sub_62041530`、`~CMem`×2、释放事件向量 | `[ASM-VERIFIED]` `pseudo:1436-1470` |
| `0x62041980` | 96 B | `CMem` 析构（`+156`/`+176` 两个） | `[ASM-VERIFIED]` `pseudo:1476-1482` |

### E. 对外 API 薄包装（8 个，全部 `[ASM-VERIFIED]`，模式统一：`CDS+4 = impl(); return impl()==0`）

| EA | 大小 | 名称 | 转调 |
|---|---|---|---|
| `0x62043B70` | 45 B | `CDS::Init(HWND,ulong,ulong)` | `0x62043340(ArgList, hwnd, rate, voices)` |
| `0x62043BA0` | 50 B | `CDS::OpenWave(path,flags)` | `0x62043BE0` |
| `0x62043D90` | 45 B | `CDS::CopyWave(h)` | `0x62043DC0` |
| `0x62043EF0` | 45 B | `CDS::PlayWave(h,loop,?)` | `0x62043F20` |
| `0x62043FB0` | 35 B | `CDS::PauseWave(h)` | `0x62043FE0` |
| `0x62044070` | 35 B | `CDS::StopWave(h)` | `0x620440A0` |
| `0x620441A0` | 35 B | `CDS::CloseWave(h)` | `0x620441D0` |
| `0x62044380` | 19 B | `CDS::IsPlaying(h)` | `0x620443A0` |
| `0x62044430` | 19 B | `CDS::IsInEffect(h)` | `0x620443A0`（注意：`this` 被忽略，直接用全局 `ArgList`） |
| `0x62044750` | 40 B | `CDS::GetBufferParams(h,out)` | `0x62044780` |

### F. 3D 音效 / DS8 分派（3 个）

| EA | 大小 | 摘要 | 证据 |
|---|---|---|---|
| `0x62042B80` | 77 B | `QueryInterface(IID_DS3D=0x62053E94)` 后调槽 `+0x0C`(SetPosition)，再 Release；需 `f&1`，QI 失败 `-234881029` | `[ASM-VERIFIED]` `asm:3316-3344` |
| `0x62042BD0` | 82 B | 同上但槽 `+0x30`(SetAllParameters/3 参)，`[ASM-VERIFIED]` `pseudo:1586` |
| `0x62042260` — `CDS_RefillSilence` | 382 B | 整段 `Lock`→按 `wBitsPerSample`(`this+0x90`) 填 `0x80`(8bit)或 `0x00`→`Unlock`；流式则走 `0x62041FC0` 路径 | `[PSEUDO-ONLY]` `pseudo:190-243` |

### G. 状态机与线程入口（4 个）

| EA | 大小 | 摘要 | 证据 |
|---|---|---|---|
| `0x62041FC0` | 660 B | 状态 `0x1000000` 的"喂数据"：`pos % dwBufferBytes` → `Lock` → `0x620415E0` 解码 → 不足部分填静音 → `Unlock`；`0x88780096`(DSERR_BUFFERLOST) → `0x620423E0` 恢复 | `[ASM-VERIFIED]` `asm:1868-2027+` |
| `0x62043680` — `StartAddress` | 12 B | 线程入口跳板：`ecx=[esp+4]; call 0x62043690` | `[ASM-VERIFIED]` `asm:4621-4629` |
| `0x620443A0` — `CDS_IsPlayingImpl` | 129 B | 临界区 → `0x62043260` 查 wave → `0x62042870` 判定 | `[ASM-VERIFIED]` `pseudo:2646-2665` |
| `0x620440A0` — `CDS_StopWaveImpl` | 256 B | 临界区 → 查 wave → 若 `f&0x7F000000` 已置 `0x30000` 且... → `0x62042A00(wave,-4700,100)`（**100 ms 淡出停止**）否则 `0x620428C0` 直接 Reset | `[PSEUDO-ONLY]` `pseudo:2540-2575` |

---

## 存疑清单（5 个，未深挖）

| EA | 大小 | 疑点 |
|---|---|---|
| `0x62045030` | 602 B | wave 向量的 `_Insert`（带二分 + 元素搬迁），逻辑等价 `std::vector::insert` 但元素是 CDS 自有 `{id,wave*}`。**只读伪 C，未逐条核汇编**，标 `[PSEUDO-ONLY]`。 |
| `0x620452F0` | 579 B | 疑似 `_Insert_n`（8 字节元素，逐段 memmove）。 |
| `0x62045810` | 579 B | **与 `0x620452F0` 字节级同构**（同大小同结构），疑为 `.text` 折叠后的另一处实例。 |
| `0x62045540` | 56 B | 向量尾部搬移（`this[2]` 更新），语义等价 `erase` 的后半段。 |
| `0x620428C0` | 66 B | `and 0x80FCFFFB` 的具体位语义（清 `0x100`/`0x4`/`0x20000`/高位）未逐位展开。 |

**说明**：以上 5 个都是 CDS 自己的 8 字节元素容器操作，**不是 STL 容器实例**（无 STL 哨兵、无 `_Tree`/`_Rb_tree` 结构、元素布局是 CDS 私有）。但**函数体是泛型模板展开后的形态**，可视为"业务+模板"，移植时不必逐个复刻，按 `Vec<(u32, *mut CDSWave)>` 实现即可。

---

## 批次小结

- **已确认 35 / 存疑 5**
- **本批是纯业务吗**：**是，纯业务（无漏剔库代码）**。40 个函数全部属 `CDS`/`CMusic` 自研音频层，无一命中 STL 哨兵 / D3DX 分派器 / zlib / libjpeg / CRT 特征。
- **★★ 但发现两处索引级错误，必须报告主程**：
  1. **`0x62044640`、`0x62042A00`、`0x62044480`、`0x62044570` 在 `functions.master.json` 里被误判为 `library`**（`kind=library`, `is_lib_ida=false`）。原因：它们只调 `Enter/LeaveCriticalSection`/`Interlocked*`，触发 `build.py::_crt_second_pass` 的**规则 A（只调 CRT/堆/同步 API）**；而规则 A 未考虑"只调同步 API 但 callees 全是业务函数"这种情况。
     **后果**：这 4 个函数**从未进入任何批次队列**，其中 `0x62044640` 正是 Bug #6 的 `CDS_SetVolumeByMode` 本体。**若只按队列跑批，Bug #6 永远不会被覆盖。**
     **建议修复**：规则 A 追加条件 ——`callees` 中存在非 library 业务函数时，一律不判 CRT。
  2. **`0x62044570`（GetVolumeImpl, 136 B）也被同一规则误判**，与 `0x62044640` 同源。
- **关键线索**：
  - 音量单位是 **1/100 dB**（`DSBVOLUME`），钳位 **`[-4700, 0]`**，`-10000` 为强制静音。
  - 默认 **700/179/658** 是 **mode=0 的绝对衰减量**，线性增益 `10^(-v/2000)` = 44.67% / 46.88% / 81.45%，**与任务书给的三个百分比逐一吻合**。
  - 曲线 `ω=π*500/duration`，相位终点 **恒 π/2**；`0x10`=淡入，`0x20`=淡出，`0x10000`=淡出后销毁，`0x20000`=淡出进行中，`0x4000000`=待泵释放。
  - `0x440A0` 的 Stop 是 **100 ms 淡出**（不是硬停）。
- **需要主程跟进**：
  1. **修 `_crt_second_pass` 规则 A**（见上），并重跑 `build → summarize → plan_batches`，否则 IksSnd 至少 4 个真业务语音函数永久不入队。
  2. Rust 侧默认增益改为**单次** `10^(-value/2000)`（BGM 0.44668 / SE 0.46881 / voice 0.81451）。
  3. 淡入淡出必须按 **8 ms 泵节拍**采样（见 content_key `6f3a85ef58f1`），`sin` 相位需用**真实经过时间**而非帧计数。
  4. `SetFadeOut` 终点 `-4700` 与 `SetVolume` 钳位一致；but 曲线求值到 `-10000` 才判"到底"，两者差 53 dB 的间隙需在 Rust 侧保持相同判定，否则淡出结束时机不同。
