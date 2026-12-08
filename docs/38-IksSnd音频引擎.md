# 38 `IksSnd` 音频引擎剖析

> 任务：`task-27`「剖析 IksSnd 音频引擎」。
> **结论先说**：
>
> 1. **`docs/35` 的「数值越小 = 声音越大」方向是对的，但它给出的机制解释是错的。**
>    正确机制不是「DirectSound 原生单位（dB×100）」，而是
>    `CDS::SetVolume` 内部**主动取负**（`pos 模式` 下 `v = -input`），再 clamp 到 `[-4700, 0]`。
>    所以表里的 `3050` 传到 DS 时是 **`-3050`**，即 **-30.5 dB**；
>    `700` → **-7.0 dB**。**没有第二个系数**。
>    但真正咬人的一点是：**表里的 5 个值是"相对档位语义"，不是绝对值**——
>    引擎在启动时把表**最大值**写进了配置块，见 §4.3。
> 2. **原版是硬件混音（DirectSound8）+ 每通道独立 secondary buffer**。
>    混音格式是 **单声道 16-bit PCM @ 44100Hz**（不是 wav 原始的立体声），
>    由 MSACM32 把 IMA ADPCM 立体声解码下来后交给 DS。
> 3. **BGM 循环 = 简单从头重播**。wav 里**没有** `smpl` 循环块，
>    `IksSnd` 也不解析任何 loop 点。循环点在**调用方**（exe）用 `PlayWave` 的 flag 位 `1` 表达。
> 4. **淡入淡出有，而且不止一种**：`SetFadeOut` 和 `PlayWave` 的 flag `4` 都走**同一条
>    `sub_62042A00` → `sub_62042CC0` 正弦包络路径** —— 不是线性斜坡。
>    （本文件早期版本把 `SetFadeOut` 记为「线性」，`docs/re_map/02-batches/out/BUG6.md`
>    用机器码纠正：`sub_62042CC0` 内是 `sin((t-startT)*omega)`，`omega = π*500/duration`，
>    相位终值恒为 `π/2`，即**四分之一正弦 ease-in**。）
> 5. **`CMusic` 是纯 `CDS` 转发壳，exe 完全不用它**（17 个导入里只有 1 个 `CMusic` 符号，
>    是析构函数；`CMusic::PlayWave` 调用者为 0）。

---

## 0 证据基础与分析方法

| 项 | 值 |
|---|---|
| 目标文件 | `D:\ga\IksSnd.dll`（127,037 B） |
| IDA 库 | `D:\ga\IksSnd.dll.i64`（2,310,449 B） |
| `.text` | `0x62041000 - 0x62053000` = **73,728 B**（73 KB，与任务书一致） |
| 其余段 | `.idata` 444 B / `.rdata` 20,036 B / `.data` 16,384 B |
| 函数数 | 574（其中 444 是 CRT/STL 样板） |
| 导出 | 50（49 个 C++ 修饰名 + `DllEntryPoint`） |
| 导入 | 105，分属 6 个模块 |
| 基址 | `0x62040000` |

**方法（可复现）**

1. headless IDA 导表：`tools/ida_iks2dgrp_dump.py` 的同构版本 → `target/snd/dump_basic.txt`
2. 反编译 `0x62041000..0x62046680`（`CDS`/`CMusic`/loader 全部实现在这个区间）
   → `target/snd/dec_snd.txt`（5,468 行）
3. exe 侧 `IksSnd` 的 17 个导入逐个列 `XrefsTo`，拿到全部调用点
   → 用 `tools/asm_query.py` 与 IDA MCP 交叉验证

> **IDA MCP 状态说明**：任务书说「5 个实例在跑」，实际只有一个实例在跑，
> 加载的是 `GA_chs_window.exe.i64`（不是 `IksSnd.dll`）。
> `IksSnd.dll` 用 headless `idat.exe -A -S` 分析，结论不受影响，
> 但 **`IksSnd` 侧的本节地址全部来自 headless 库**（基址 `0x62040000`），
> exe 侧地址来自运行中的实例（基址 `0x400000`）。

---

## 1 导出表全清单（50 个）

全部导出都是 **C++ 修饰名**，`extern "C"` 一个都没有。基类 `CDS` 26 个方法，
派生/包装类 `CMusic` 23 个方法，剩下 1 个 `DllEntryPoint`。

### 1.1 `CDS`（26 个，真正干活的那个）

按功能分组：

| 组 | 方法 | 地址 | 说明 |
|---|---|---|---|
| **设备** | `CDS::CDS()` | `0x62043980` | 默认构造 |
| | `CDS::CDS(const CDS&)` | `0x62043A50` | 拷贝构造（**只拷错误码，然后重新挂到全局单例上**） |
| | `CDS::~CDS()` | `0x62043B20` | 析构（引用计数归零才释放全局单例） |
| | `CDS::Init(HWND,uint,uint)` | `0x62043B70` | 初始化 DirectSound8 |
| | `CDS::GetLastError()` | `0x62041020` | 读 `this+4` |
| | `CDS::SetLastError(int)` | `0x62041000` | 写 `this+4` |
| | `CDS::operator=` | `0x62041010` | 只拷错误码 |
| **播放** | `CDS::PlayWave(void*,uint,uint)` | `0x62043EF0` | **(句柄, flags, 淡入ms)** |
| | `CDS::PauseWave(void*)` | `0x62043FB0` | |
| | `CDS::StopWave(void*)` | `0x62044070` | 停止（若在播则 100ms 淡出） |
| | `CDS::IsPlaying(void*)` | `0x62044380` | |
| | `CDS::IsInEffect(void*)` | `0x62044430` | 同上，另走一条路 |
| **加载** | `CDS::OpenWave(const char*,uint)` | `0x62043BA0` | **(路径, flags)** → 句柄 |
| | `CDS::CloseWave(void*)` | `0x620441A0` | 释放句柄 |
| | `CDS::CopyWave(void*)` | `0x62043D90` | 复制一个句柄（共享源 buffer） |
| **音量** | `CDS::SetVolume(void*,int,int,uint)` | `0x62044600` | **(句柄, 值, 模式, 淡变ms)** ← **核心** |
| | `CDS::GetVolume(void*,int*)` | `0x62044540` | |
| | `CDS::SetFadeOut(void*,uint)` | `0x62044450` | 淡出到 -47dB |
| **频率** | `CDS::SetFrequency(void*,uint)` | `0x62044D00` | |
| | `CDS::GetFrequency(void*,uint*)` | `0x62044C40` | |
| | `CDS::GetDefaultFrequency()` | `0x62044BB0` | |
| **3D 音效** | `CDS::SetListenerParams` / `GetListenerParams` | `0x620449D0` / `0x620448D0` | `_DS3DLISTENER` |
| | `CDS::SetBufferParams` / `GetBufferParams` | `0x62044810` / `0x62044750` | `_DS3DBUFFER` |
| | `CDS::CommitDeferredSettings()` | `0x62044AD0` | DS3D 提交 |

### 1.2 `CMusic`（23 个，纯转发）

见 §7。**23 个方法全部 4~28 字节，全部是 `jmp`/`call CDS::同名方法`。**

### 1.3 结论：可用的公开 API 只有 `CDS` 那一组

`IksSnd` 没有导出任何「PlayBgm / PlaySe / PlayVoice」这类语义化接口。
**声道语义完全在 exe 侧用约定实现**（见 §5），DLL 只提供「按句柄播放」的通用层。

---

## 2 `CDS` 类是什么

### 2.1 不是 vtable 类，是「句柄 + 全局单例」

`CDS` 名字像 COM 包装，但它**没有虚函数表**。它的对象只有 8 字节：

```c
// ??0CDS@@QAE@XZ  @ 0x62043980
CDS *__thiscall CDS::CDS(CDS *this)
{
  *((_DWORD *)this + 1) = 0;          // this+4 = 错误码
  v2 = sub_620460E0(1u);              // 分配 1 字节的"哨兵"
  if ( v2 )
  {
    if ( !InterlockedIncrement(&Addend) )   // 全局引用计数
    {
      InterlockedIncrement(&Addend);
      v3 = (char *)sub_620460E0(0x60u);     // 分配 0x60 字节 = 全局单例
      if ( v3 )
      {
        ArgList = sub_62042F90(v3);         // 构造全局单例
        *(_DWORD *)this = v2;               // this+0 = 哨兵指针
        return this;
      }
      ArgList = 0;
    }
    *(_DWORD *)this = v2;
    return this;
  }
  else
  {
    *(_DWORD *)this = 0;
    return this;
  }
}
```

**所有真正的状态都在模块级全局变量 `ArgList`（`0x6205A???` 附近，`0x60` 字节）里**。
`CDS` 实例只是 `{void* 哨兵; u32 错误码}`，8 字节，可以随便复制（这就是为什么拷贝构造只拷错误码）。

> **这一条对移植很重要**：原版游戏里 `CDS` 是**全局单例**，
> 无论 exe 创建多少个 `CDS` 对象，**底层只有一个 DirectSound8 设备、一套 buffer 池**。
> 所以「同时能播几路」的上限是**全局**的，不是每实例的。

### 2.2 全局单例 `ArgList` 的布局（`sub_62042F90`，`0x60` = 96 字节）

```c
char *__thiscall sub_62042F90(char *this)   // this = ArgList
{
  *(_DWORD *)this = 0;              // +0   标志位（bit0 = 已 Init）
  *((_DWORD *)this + 1) = 0;        // +4   HWND
  *((_DWORD *)this + 2) = 0;        // +8   IDirectSound8*
  *((_DWORD *)this + 3) = 0;        // +12  IDirectSoundBuffer*（primary）
  *((_DWORD *)this + 4) = 0;        // +16  IDirectSoundBuffer*（secondary，混音目标）
  *((_DWORD *)this + 5) = 0;        // +20  混音线程句柄
  *((_DWORD *)this + 6) = 0;        // +24  CreateEventA（主线程唤醒）
  *((_DWORD *)this + 7) = 0;        // +28  CMMTimer 定时器 event
  *((_DWORD *)this + 8) = 16;       // +32  ★ 混音 buffer 池**容量**（Init 后被改成 2*MAX_SOUNDS）
  // +36 = CRITICAL_SECTION（InitializeCriticalSection(this+36)）
  this[64] = v12;                   // +64  单字节
  *((_DWORD *)this + 17) = 0;       // +68  ★ 句柄表 begin（{u32 handle,u32 ptr} 数组）
  *((_DWORD *)this + 18) = 0;       // +72  ★ 句柄表 end
  *((_DWORD *)this + 19) = 0;       // +76  ★ 句柄表 capacity
  CTimeCounter::CTimeCounter(this + 80, 0x7FFFFFFF);   // +80  当前时间（毫秒）
  CMMTimer::CMMTimer((CMMTimer *)(this + 88));         // +88  定时器
  InitializeCriticalSection((LPCRITICAL_SECTION)(this + 36));
  InstallIPFProc();
  // ... 预分配 0x20 个句柄槽（0x100 字节）
}
```

`+68/+72/+76` 是一个**有序数组**（`{u32 句柄, u32 对象指针}`，8 字节一条），
用二分查找（`sub_62043810` / `sub_62043260`）按句柄取对象。
`+32` 是它的容量上限。

### 2.3 句柄不是指针，是**单调递增的 u32 序号**

```c
// sub_62043BE0（OpenWave 实现），0x62043C9E 附近
v11 = (_DWORD *)(this + 60);
v12 = *(_DWORD *)(this + 60) + 1;   // 全局序号 ++
*(_DWORD *)(this + 60) = v12;
if ( !v12 ) *v11 = 1;               // 0 是非法句柄，跳过
v28[0] = *v11;
```

所以 exe 里 `this+144 / this+148 / this+152` 存的 `void*` 其实是 u32 序号（放进 `void*`）。
**判断「句柄有效」不能用 `!= NULL` 以外的方式**，而 `0` 恰好永不分配，所以 `if (h)` 是对的。

### 2.4 完整方法表（反编译确认，非推测）

| 方法 | 真实实现 | 说明 |
|---|---|---|
| `Init(hwnd,rate,max)` | `sub_62043340` | `DirectSoundCreate8` + primary + secondary + 混音线程 |
| `OpenWave(path,flag)` | `sub_62043BE0` → `sub_620419E0` | 开文件、解析 RIFF、acm 解码器就绪、建 buffer |
| `PlayWave(h,flags,ms)` | `sub_62043F20` → `sub_620425C0` | 见 §5.3 |
| `PauseWave(h)` | `sub_62043FE0` → `sub_62042890` | |
| `StopWave(h)` | `sub_620440A0` | 若在播 → `sub_62042A00(h, -4700, 100)` **正弦包络**淡出 100ms |
| `CloseWave(h)` | `sub_620441D0` | 停止 + 从句柄表摘除 + 释放 buffer |
| `IsPlaying(h)` | `sub_620443A0` → `sub_62042870` | 读 `IDirectSoundBuffer::GetStatus` |
| `IsInEffect(h)` | 同 `IsPlaying` | **两个导出同一个实现** |
| `SetVolume(h,v,mode,ms)` | `sub_62044640` | 见 §3 |
| `GetVolume(h,&out)` | `sub_62044570` → `sub_620429B0` | 读 `IDirectSoundBuffer::GetVolume` |
| `SetFadeOut(h,ms)` | `sub_62044480` | `|= 0x10000`，然后 `SetVolume(h,-4700,ms)` |
| `CopyWave(h)` | `sub_62043DC0` | 再 `OpenWave` 同一路径，共享源 |
| `SetFrequency/GetFrequency` | `sub_62044D30` / `sub_62044C70` | `IDirectSoundBuffer::SetFrequency` |
| **`SetVolume` 的 `mode` 参数** | 见 §3.2 | **`0` 是 absolute，非 0 是 relative** |

> **`CloseWave` 是唯一会真正释放 DirectSound buffer 的方法**，
> `StopWave` 只是停止。这就是 `docs/36` 里标题场景 15 秒超时后调 `CloseWave` 的原因
> —— **一次性资源播完就释放，避免句柄表被撑满**。

---

## 3 音量模型（本文件最核心的一节）

### 3.1 三路音量存在哪

**存在 exe 的「配置块」里，不在 `IksSnd` 内部。** `IksSnd` 完全无状态地吃「值」。

这个配置块叫**场景模式四元组**，地址 `GameData+776` 指向的 **144 字节（0x90）结构体**：

```c
// sub_4039C0（CGameData 构造），0x403B00 附近
*(_DWORD *)(this + 776) = v5;                    // v5 = 144 字节结构
*(_DWORD *)(*(_DWORD *)(this + 776) + 20) = sub_40C650();   // → 700
*(_DWORD *)(*(_DWORD *)(this + 776) + 28) = sub_40C660();   // → 179
*(_DWORD *)(*(_DWORD *)(this + 776) + 36) = sub_40C670();   // → 658
```

```c
// 0x40C650 / 0x40C660 / 0x40C670 —— 三个直接返回常量的函数
int sub_40C650() { return 700; }     // BGM 初始音量
int sub_40C660() { return 179; }     // 语音初始音量
int sub_40C670() { return 658; }     // 音效初始音量
```

**这三个常量正是 `docs/35` §3.6 三张音量表的「第 5 格（最大档）」值**：

| 声道 | 配置块偏移 | 初始值 | `docs/35` 表中第 5 格 |
|---|---|---:|---:|
| **BGM** | `+20` | **700** | 700 ✅ |
| **语音（VOICE）** | `+28` | **179** | 179 ✅ |
| **音效（SE）** | `+36` | **658** | 658 ✅ |

> 🔴 **这是本次分析对 `docs/35` 最重要的一条补充**：
> 默认配置 = **所有声道都是最大音量**（表的最后一格），不是第一格。
> 这符合「玩家没动过设置就该听到最大声」的直觉，也反证了「数值小 = 声音大」。

### 3.2 `SetVolume` 的 4 个参数和「取负」

```c
// ??0SetVolume@CDS@@QBEHPAXJHK@Z  @ 0x62044600
BOOL __thiscall CDS::SetVolume(CDS *this, void *a2, int a3, int a4, unsigned int a5)
{
  int v6;
  v6 = sub_62044640(a2, a3, a4, a5);
  *((_DWORD *)this + 1) = v6;      // 保存错误码
  return v6 == 0;
}
```

真正的实现在 `0x62044640`：

```c
int __thiscall sub_62044640(int this, int a2, int a3, int a4, unsigned int a5)
{
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 36));
  v7 = sub_62043810((int *)this, a2);            // 句柄 → 对象
  if ( !v7 ) goto LABEL_16;                      // 无效句柄 → 返回 0xF2000007
  if ( a4 == -4700 )                             // ── 模式 -4700
  {
    v8 = a3 - 4700;
    goto LABEL_8;
  }
  if ( !a4 )                                     // ── 模式 0 = ABSOLUTE
  {
    v8 = -a3;                                    // ★★★ 取负
    goto LABEL_8;
  }
  if ( a4 != 1 )
    goto LABEL_16;
  v8 = (int)sub_620429B0(v7) + a3;               // ── 模式 1 = RELATIVE（加在现值上）
LABEL_8:
  if ( v8 >= -4700 )                             // ── 统一 clamp 到 [-4700, 0]
  {
    if ( v8 > 0 )
      v8 = 0;
  }
  else
  {
    v8 = -4700;
  }
  if ( a5 )
    v9 = sub_62042A00((float *)v7, v8, a5);      // 有淡变时长 → 走斜坡
  else
    v9 = sub_620429D0(v7, v8);                   // 无 → 直接 SetVolume
  LeaveCriticalSection(v6);
  return v9;
}
```

对应汇编（`0x620446A8`）：

```asm
62044686  mov     eax, [esp+18h+arg_8]      ; a4 = mode
6204468A  cmp     eax, 0FFFFEDA4h           ; -4700
6204468F  jz      short loc_620446B3
62044691  test    eax, eax
62044693  jz      short loc_620446AB        ; mode == 0
62044695  cmp     eax, 1
62044698  jnz     loc_62044726
6204469E  mov     ecx, esi
620446A0  call    sub_620429B0              ; GetVolume
620446A5  add     eax, [esp+18h+arg_4]      ; + a3
620446A9  jmp     short loc_620446BD
620446AB  mov     eax, [esp+18h+arg_4]
620446AF  neg     eax                       ; ★ NEG —— 就是这里
620446B1  jmp     short loc_620446BD
620446B3  mov     ecx, [esp+18h+arg_4]
620446B7  lea     eax, [ecx-125Ch]          ; a3 - 4700
620446BD  cmp     eax, 0FFFFEDA4h           ; clamp 下界 -4700
620446C2  jge     short loc_620446CB
620446C4  mov     eax, 0FFFFEDA4h
620446C9  jmp     short loc_620446D1
620446CB  test    eax, eax
620446CD  jle     short loc_620446D1
620446CF  xor     eax, eax                  ; clamp 上界 0
```

### 3.3 ✅ 核实：`docs/35` 的「数值越小 = 声音越大」**结论对，机制描述需要修正**

`docs/35` §3.6 原文：

> **屏幕上越往右越大，而表里的数值越往右越小** —— 所以这套 value 是
> **衰减量 / 距离量，不是增益量**：数值越小 = 声音越大。
> `SetVolume` 直接吃这个原值，说明引擎的 `SetVolume` 语义就是「衰减」。

**分两半评：**

| 断言 | 判定 | 证据 |
|---|---|---|
| 「屏幕越大 ↔ 表里值越小」 | ✅ **完全正确** | 出图滑块写「小→大」，值 3050→700 |
| 「数值越小 = 声音越大」 | ✅ **正确** | `neg eax` → `-3050` vs `-700`，DS 里 -30.5dB < -7.0dB |
| 「`SetVolume` 直接吃原值」 | ✅ **正确** | exe 全部调用点都是 `(410D) SetVolume(cds, h, <原值>, 0, 0)`，**没有**乘系数 |
| 「引擎的 `SetVolume` 语义就是**衰减**」 | ⚠️ **表述不准确** | DS 的 `SetVolume` 语义确实是衰减；但 **`CDS::SetVolume` 的模式 0 是「增益」语义**（内部取负）。`docs/35` 把两层混成一层了 |

**关键更正**：`CDS::SetVolume(h, 3050, 0, 0)` 里 `3050` 是**增益量（正的衰减前值）**，
不是「衰减量」。引擎在内部做 `DS_SetVolume(-3050)`。所以：

```text
表里的值       CDS 参数含义            DS 实际值        物理音量
3050      →   增益 3050（最轻档）  →   -3050         →  -30.5 dB  ← 屏幕"小"
700       →   增益 700（最响档）   →   -700          →  -7.0 dB   ← 屏幕"大"
```

### 3.4 量级合理性核查（回答 lead 的问题）

> 「3050 = -30.5 dB，700 = -7.0 dB。这个量级合理吗？还是有换算？」

**没有换算，量级也合理，但「-7.0 dB 当最大音量」在听感上偏小——这一点有解释：**

1. **clamp 区间是 `[-4700, 0]`**，不是 `[-10000, 0]`。
   `4700` = **-47.0 dB**，被当作「静音」。
   而 `docs/35` 的静音占位值**正好也是 4700** —— 两者吻合，这不是巧合：

   ```c
   // sub_62044480（SetFadeOut 实现）—— 淡出目标写死 -4700
   *(v5) |= 0x10000u;
   v6 = sub_62042A00(v5, -4700, a3);      // 淡到 -47dB
   ```

   ```c
   // sub_620440A0（StopWave）—— 停止前 100ms 淡到 -4700
   v9 = sub_62042A00(v4, -4700, 0x64u);
   ```

   ```c
   // sub_62042CC0（淡变阶梯）—— 到达下界时直接推到 -10000
   v6 = *((_DWORD *)this + 4);
   *(_DWORD *)this &= ~0x20u;
   (*(...)(*(_DWORD *)v6 + 60))(v6, -10000);   // ★ 这里才是真 -100 dB
   ```

2. **所以有两个"静音"档**：`-4700`（引擎自己定义的"无声"阈值）和
   `-10000`（DS 的硬件静音，淡变走到底时才用）。

3. **-7.0 dB 是「出厂默认最大」，偏保守但不奇怪**：2002 年的游戏普遍把
   「满档」留在 -6 ~ -10 dB 区间，避免削波和与系统音量叠加后爆音。
   真正决定听感的是**操作系统音量**，游戏内只做相对调节。

4. **另一个佐证**：`dword_4D44D8 = {4699, 1880, 940, 0, ...}` 是
   **另一个**音量曲线（`sub_41FB00` 用，BGM/语音/音效的"场景内二次衰减"），
   它的满档是 **`0`**（真的 -0 dB），而不是 700。
   说明**引擎作者知道 `0` 是满音量**，只是配置表选择了保守值：

   ```c
   // sub_41FB00（0x41FB00）—— 场景内音量 = 配置值 + 场景偏移，clamp [0, 4700]
   int sub_41FB00(int *this, unsigned int a2, char a3)
   {
     ...
     if ( a2 > 5 ) v4 = 5;
     if ( a3 == 1 )      v5 = dword_4D44D8[v4];        // BGM
     else if ( a3 == 2 ) { v5 = dword_4D44D8[v4]; v6 = v8[7]; }   // 语音
     else if ( a3 == 3 ) { v5 = dword_4D44D8[v4]; v6 = v8[5]; }   // 音效
     else                v6 = v8[9];                   // 默认
     result = v6 + v5;
     if ( result > 4700 ) return 4700;
     if ( result < 0 )    return 0;
     return result;
   }
   ```

   `dword_4D44D8 = {4699, 1880, 940, 0}`，索引 0..3 = 场景内 5 档衰减，
   `4699` 作废档（≈-47dB），**`0` 是满档**。
   `v8[5]=1000 / v8[7]=300 / v8[9]=300` 是配置块里的场景偏移量（默认值）。

### 3.5 静音怎么实现

**不是单独标志位，是「不调用任何 SetVolume/PlayWave」。**

```c
// sub_40D600（BGM 行滑块更新），0x40D600
int __thiscall sub_40D600(int this, int a2)
{
  v3 = (_DWORD *)(this + 52);        // BGM 音量值槽
  v4 = (_DWORD *)(this + 56);        // BGM 静音标志槽
  sub_40D820(this, &dword_4D3A60, a2, (int *)(this + 56), (_DWORD *)(this + 52));
  sub_4055D0(*(_DWORD *)(this + 4), (_DWORD *)(this + 32));   // 播 UI 点击音
  if ( *v4 )                                        // ★ 静音标志非 0
    return CDS::StopWave((CDS *)(this + 16), *(void **)(this + 152));   // 直接停
  CDS::SetVolume((CDS *)(this + 16), *(void **)(this + 152), *v3, 0, 0);
  result = CDS::IsPlaying((CDS *)(this + 16), *(void **)(this + 152));
  if ( !result )
    return CDS::PlayWave((CDS *)(this + 16), *(void **)(this + 152), 1u, 0xBB8u);
  return result;
}
```

**三行（BGM/语音/音效）结构完全同构**，只是槽位不同：

| 行 | 更新函数 | 音量值槽 | 静音标志槽 | 试听 wave 槽 |
|---|---|---|---|---|
| BGM | `sub_40D600` | `this+52` | `this+56` | `this+152` |
| 语音 | `sub_40D690` | `this+60` | `this+64` | `this+148` |
| 音效 | `sub_40D710` | `this+68` | `this+72` | `this+144` |

> **静音是「停止播放 / 不再设音量」，不是「设成 -10000 dB」。**
> 副作用：BGM 静音后 `IsPlaying` 为假，取消静音会**从头重播**（`PlayWave`）。
> 移植时若想保留"静音期间进度继续走"的行为，这是**有意的偏差**。

### 3.6 配置块完整字段表（`GameData+776`，144 字节）

由 `sub_403E10` 的 `qmemcpy(*(void**)(this+776), v53, 0x90u)`（0x404355，从 `GAS0` 文件加载）
和 `sub_403000(v53)` 的默认值共同确定：

| 偏移 | 类型 | 默认 | 含义 | 证据 |
|---:|---|---:|---|---|
| `+0` | u32 | 1 | 未知 | `v53[0]=1` |
| `+4` | u32 | 1 | 未知 | `v53[1]=1` |
| `+8` | u32 | 1 | 未知 | `v53[2]=1` |
| `+12` | u32 | 32 | 纹理位深（`==32` 用 `TEX32`，否则 `TEX16`） | `sub_422700` |
| `+16` | u32 | 0 | 未知 | |
| `+20` | i32 | **700** | ★ **BGM 音量** | `sub_40C650` |
| `+24` | u32 | 1000 | 场景音量偏移 A | `sub_41FB00` `v8[5]` |
| `+28` | i32 | **179** | ★ **语音音量** | `sub_40C660` |
| `+32` | u32 | 1 | 未知 | `sub_403E10` `mov [edx+20h],1` |
| `+36` | i32 | **658** | ★ **音效音量** | `sub_40C670` |
| `+40` | u32 | 300 | 场景音量偏移 B | `sub_41FB00` `v8[9]` |
| `+44` | u32 | 0 | 纹理位深设置（16/32） | `docs/35` §3.6 |
| `+48` | u32 | 0 | 3D 精细度 | `docs/35` §3.6 |
| `+52` | u32 | 0 | 未知 | |
| `+56` | u32 | 0 | 未知 | |
| `+60` | u32 | 0 | 未知 | |
| `+64` | u32 | — | 由 `sub_403E10` 写 | `*(a2+64)=v53[3]` |
| `+68..+143` | — | 0 | 未使用 / 保留 | `memset(&v53[14], 0, 88)` |

**两个 `qmemcpy` 混淆点澄清**：

- `docs/35` 提到的 `qmemcpy(..., 0x38u)`（56 字节，`sub_41C920` / `sub_41FB00` / `sub_429200`）
  是**只拷贝前 56 字节**（`+0..+55`），那是「显示相关」子集，
  用于比较配置有没有变、以及算场景音量。
  **它不覆盖音量字段以外的东西**，也不会破坏 `+20/+28/+36`。
- 真正的**全量 144 字节**拷贝只有一处：`0x404355`，从 `GAS0` 存档文件加载。

### 3.7 持久化：`GAS0` 存档格式（新发现）

三个音量值**落盘在 `GAS0` 文件里**（不是 `config.tbl`，`docs/35` §9 说「落盘位置归 D11」）：

```c
// sub_41B2D0（0x41B2D0）—— 通用 save-data 加载器
int __cdecl sub_41B2D0(LPCSTR lpString, void *a2)
{
  ... LoadToCMem(lpString, v11) ...
  if ( lpStringa ) { ... CreateDirectoryA(...); return lpStringa; }   // 文件不存在 → 建目录后走默认
  else if ( *v12 == 810762567 )        // ★ "GAS0" (0x30534147)
  {
    v9 = sub_41B400(v11, a2);
    ...
    return v9;
  }
  else if ( v12[1] == 144 )            // ★ 长度 = 144 = 0x90
  {
    qmemcpy(a2, v12 + 2, 0x90u);
    return 0;
  }
  ...
}
```

```c
// sub_41B400（0x41B400）—— GAS0 头校验 + 解包到 144 字节结构
int __cdecl sub_41B400(int a1, _DWORD *a2)
{
  v2 = *(_DWORD **)(a1 + 12);
  if ( *v2 != 810762567 )  return -234946560;   // "GAS0"
  if ( v2[1] != 132 )      return -234946560;   // 载荷 132 字节
  a2[0]=v2[2]; a2[1]=v2[3]; ...                 // 逐字段搬，共 144 字节
  a2[11]=0; a2[12]=0; a2[13]=0;                 // ★ 三个保留位清零
  qmemcpy(a2 + 20, v2 + 19, 0x40u);
  return 0;
}
```

```text
GAS0 文件布局（小端）
  0x00  char magic[4]   = "GAS0" (0x30534147)
  0x04  u32  payload_len = 132
  0x08  ...               132 字节载荷，映射到配置块 +0 .. +135
```

> **注意两条路径的长度不一致**：`sub_41B400` 校验载荷 132 字节并写满 144 字节结构；
> 而 `sub_41B2D0` 的兜底分支接受「`v12[1] == 144`」的裸结构直接 memcpy。
> **可能是两代存档格式并存**。移植时只认 `GAS0` 就够，兜底分支可以不实现（写空即「无存档」）。

**写入方向**：`sub_41B2D0` 在文件**存在**时返回非 0 并 `CreateDirectoryA`，
说明它同时是「保存」入口（`LoadToCMem` 的命名有误导）。**写回格式未逐字节确认**（见 §9）。

### 3.8 配置从哪读进来：`GA_config.ini`

```c
// sub_403E10（0x403E10），0x403E10 起
v50 = 44100;                       // 默认采样率
v51 = 8;                           // 默认 MAX_SOUNDS
...
v15 = CIdxRead::GetIntFromKey(v52, aSoundRate);
if ( v15 ) v50 = v15;
v16 = CIdxRead::GetIntFromKey(v52, aMaxSounds);
if ( v16 ) v51 = v16;
...
else if ( CDS::Init(*(CDS **)(this + 816), *(HWND *)(this + 272), v50, v51) )
```

字符串字面量已核实：

| 名称 | 地址 | 内容 |
|---|---|---|
| `aSoundRate` | `0x4E1B48` | `SOUND_RATE` |
| `aMaxSounds` | `0x4E1B3C` | `MAX_SOUNDS` |

`D:\ga\GA_config.ini` 实际内容：

```ini
[CONFIG]
CX=640
CY=480
...
SOUND_RATE=44100
MAX_SOUNDS=16
```

> ⚠️ **`MAX_SOUNDS=16` 而代码默认是 `8`**，见 §4.4 对实际并发槽数的推算。

---

## 4 播放机制

### 4.1 用什么 API

```c
// sub_62043340（CDS::Init 实现）
if ( DirectSoundCreate8(0, (LPDIRECTSOUND8 *)ArgList + 2, 0) < 0 )
  return 1359613953;                                     // 0x510A0A01
if ( (*(int (__stdcall **)(_DWORD, int, int))(*(_DWORD *)*v7 + 24))(*v7, a2, 2) >= 0 )   // SetCooperativeLevel(hwnd, DSSCL_PRIORITY)
```

**导入表（6 个模块，105 项）：**

| 模块 | 项数 | 关键项 |
|---|---:|---|
| `KERNEL32` | 79 | CRT 样板为主 |
| `IksBase` | 12 | `CMMTimer` ×5, `CMem` ×3, `CTimeCounter` ×2, `InstallIPFProc`/`UnInstallIPFProc` |
| **`DSOUND`** | **1** | **`DirectSoundCreate8`** ← 全部 DS 调用走 COM vtable，所以只有 1 个导入 |
| **`MSACM32`** | **6** | `acmStreamOpen/PrepareHeader/Convert/Size/Close/UnprepareHeader` |
| **`WINMM`** | **6** | `mmioOpenA/Descend/Read/Seek/Ascend/Close` |
| `USER32` | 1 | `PostMessageA` |

> **没有 `waveOut*`，一个都没有。** 确认是 **DirectSound8 + 硬件混音**模型。
> 同时用 **MSACM32** 做 IMA ADPCM 解码，用 **mmio** 读 RIFF。

### 4.2 混音格式：单声道 16-bit（★ 重要）

```c
// sub_62043340
v32[0] = 65537;          // 0x00010001 = WAVEFORMATEX{wFormatTag=1(PCM), nChannels=1}
v32[1] = a3;             // nSamplesPerSec = SOUND_RATE (44100)
v33 = 0;                 // nAvgBytesPerSec = 0
v33 = 2 * a3;            //              = 2*44100 = 88200
v35 = 0;                 // cbSize
v34 = 1048578;           // 0x00100002 = {nBlockAlign=2, wBitsPerSample=16}
```

按 x86 小端把两个 dword 摊开成 `WAVEFORMATEX`：

```text
wFormatTag      = 0x0001  → WAVE_FORMAT_PCM
nChannels       = 0x0001  → ★ 单声道
nSamplesPerSec  = 44100
nAvgBytesPerSec = 88200
nBlockAlign     = 0x0002  → 2 字节/采样
wBitsPerSample  = 0x0010  → ★ 16 bit
```

**结论：DirectSound 主/次 buffer 全部是「单声道 16-bit 44100Hz」。**

而游戏资源里的 wav 是 **IMA ADPCM tag=17、立体声、44100Hz、4 bit**
（`docs/04` §7.1 实测）。

```c
// sub_62041090（RIFF 解析），0x620411xx
v14 = 1;
if ( a3 ) v14 = 1;
else      v14 = *((_WORD *)this + 19);      // 原文件声道数
*((_WORD *)this + 28) = v14;                // 目标声道数
v16 = 2 * v14;                              // block align
*((_WORD *)this + 33) = v16;
*((_WORD *)this + 34) = 16;                 // 目标位深 = 16
*(HMMIO *)((char *)this + 62) = v15 * v16;
acmStreamOpen((LPHACMSTREAM)this + 1, 0, (LPWAVEFORMATEX)v9, (LPWAVEFORMATEX)this + 3, 0, 0, 0, 4u);
//                                                                   ↑ 目标 = this+3（PCM 单声道16bit）
```

**MSACM32 负责把「ADPCM 立体声」→「PCM 单声道 16bit」一次性转好再喂给 DS。**
这意味着**立体声信息被丢弃**了（`acmStreamOpen` 的目标格式 fmt 是单声道）。

> **移植影响**：主变成单声道对今天不是问题（我们直接用 PCM 输出），
> 但如果要「还原听感」，注意原版**没有声像/立体声**。

### 4.3 混音线程与更新频率

```c
// sub_62043340 尾部
*((_DWORD *)ArgList + 6) = CreateEventA(0, 0, 0, 0);                       // 主线程唤醒 event
*((_DWORD *)ArgList + 7) = CMMTimer::SetTimerEvent((CMMTimer *)(ArgList + 88), 8u, 0);
v16 = _beginthreadex(0, 0, StartAddress, ArgList, 0, &ThrdAddr);           // ★ 混音线程
*((_DWORD *)ArgList + 5) = v16;
```

```c
// sub_62043690（StartAddress）—— 混音线程主循环
while ( 1 )
{
  v4 = WaitForMultipleObjects(2u, Handles, 0, 0xBB8u);   // 两个 event，3000ms 超时
  if ( !v4 ) goto LABEL_5;
  v5 = v4 - 1;
  if ( !v5 ) return 0;                                    // index 1 → 退出
  if ( v5 == 257 )                                        // WAIT_TIMEOUT
  {
LABEL_5:
    EnterCriticalSection((LPCRITICAL_SECTION)(this + 36));
    v7 = *(_DWORD *)(this + 80);                          // CTimeCounter
    v8 = ((double (__thiscall *)(int))*(_DWORD *)(*(_DWORD *)v7 + 12))(v7);   // 当前毫秒数
    for ( i = *(_DWORD *)(this + 68); i != *(_DWORD *)(this + 72); i += 8 )
    {
      v19 = v8;
      sub_62042C90(*(_DWORD **)(i + 4), v19);             // 逐 voice 更新
    }
    // 然后回收「已完成」的 voice（flag & 0x100000）
    ...
  }
}
```

**关键数字：`SetTimerEvent(..., 8u, 0)` = 8 毫秒 = 125 Hz 更新率。**

每个 voice 的更新（`sub_62042C90`）做两件事：
1. `sub_62042D70`：检查 buffer 状态，需要时**补充下一块 PCM**
2. `sub_62042CC0`：若有淡变在进行（`flag & 0x30`），**重算音量并 `SetVolume`**

### 4.4 同时能播几路

**结论：受两层约束，实际上限 = 8（默认）或 16（当前 ini）。**

**第一层：句柄表容量（`ArgList+32`）**

```c
// sub_62042F90 初始化
*((_DWORD *)this + 8) = 16;               // 初始容量 16
```

```c
// sub_62043340（Init）尾部，0x6204345F
v17 = a4;                                 // a4 = MAX_SOUNDS
v18 = 2 * (_DWORD)v17;                    // ★ 容量 = 2 * MAX_SOUNDS
*((_DWORD *)ArgList + 8) = 2 * (_DWORD)v17;
...
if ( v20 < v18 )                          // 不足则扩容
  ...
  v21 = sub_620460E0(8 * v18);            // 每条 8 字节
```

汇编确认（`0x6204345F`）：

```asm
6204345F  lea     edx, [eax+eax]          ; edx = 2 * MAX_SOUNDS
...
620435BE  mov     [esi+20h], eax          ; ArgList+32 = 新容量
```

> **容量 = `2 × MAX_SOUNDS`，不是 `MAX_SOUNDS`。**
> 因为有 `CopyWave`（复制句柄共享源），一个逻辑声音可能占 2 个句柄槽。

**第二层：DS secondary buffer 只有 1 个（软件混音！）**

```c
// sub_62043340 —— 只创建了 1 个 secondary buffer
v36[0] = 36; v36[1] = 8; v36[2] = 4; v36[4] = v32;   // DSBUFFERDESC{ dwSize=36, dwFlags=8(DSBCAPS_CTRLVOLUME), dwBufferBytes=4 }
(*(...)(*(_DWORD *)v11 + 12))(v11, v36, ArgList + 16, 0);   // CreateSoundBuffer → ArgList+16
```

`ArgList+16` 是**唯一**的 `IDirectSoundBuffer`（除了 `ArgList+12` 的 primary）。
所有 voice 的数据被 `Lock`/`Unlock` 到**这一个 buffer** 里：

```c
// sub_620425C0（PlayWave 核心），0x62042xxx
(*(void (__stdcall **)(_DWORD, void *, unsigned int, int, unsigned int))(*(_DWORD *)this[4] + 76))(
    this[4], v26, v18, v28, 0);        // vtable+76 = IDirectSoundBuffer::Unlock
```

> 🔴 **重要更正，也是对 lead 推论的一处修正**：
> **原版不是「每通道一个独立 DS buffer」，而是「每通道一个数据槽 + 共用 1 个输出 buffer」。**
> 每个 voice 有自己的 `IDirectSoundBuffer`（`this+16` 处的对象里藏着的），
> 但它们都是**同一个 primary 的软件混合源**，或者干脆是「手工往共享 buffer 里写」。
> 无论如何，**「能同时播几路」= 句柄表容量上限 = `2×MAX_SOUNDS`**。

**实际调用侧的上限**（这才是用户能感知的）：

| 层 | 上限 | 证据 |
|---|---:|---|
| 句柄表 | `2 × MAX_SOUNDS` = **32**（当前 ini）/ **16**（代码默认） | `sub_62043340` |
| **ADV 音效** | **7** | `sub_41D960` 的 `v10 = 7; do {...} while (v10)` |
| **ADV 语音** | **1** | `sub_41FBE0` 单槽 `this+234` |
| **ADV BGM** | **1** | `sub_41D860` → `sub_4033B0` 单槽 |
| **系统音效** | **30** | `ga_syssnd.idx` 的 section 条数（`docs/04` §5.2） |

```c
// sub_41D960（ADV_SE 段，0x41D960）—— 7 路音效
CIdxRead::OpenSection(*(CIdxRead **)(this + 28), aAdvSe);
v2 = (void **)(this + 908);
v3 = (unsigned __int16 *)(this + 816);
v10 = 7;                                       // ★ 固定 7 轮
do
{
  v4 = *v3;
  if ( *v3 && *((_DWORD *)v3 + 2) )
  {
    ...
    *v2 = CDS::OpenWave(*(CDS **)(this + 8), v11, 8u);
    v5 = sub_41FB00((int *)this, *((unsigned __int8 *)v3 + 2), 1);
    CDS::SetVolume(*(CDS **)(this + 8), *v2, v5, 0, 0);
    if ( *((_DWORD *)v3 + 1) == 1 )
      CDS::PlayWave(*(CDS **)(this + 8), *v2, 1u, 0);    // flags=1 → 循环
    else
      CDS::PlayWave(*(CDS **)(this + 8), *v2, 0, 0);
  }
  ++v2;
  v3 += 6;                                     // 每条 12 字节 = 3 个 u32
  --v10;
}
while ( v10 );
```

> **「同时 7 路音效 + 1 路语音 + 1 路 BGM = 9 路」是 ADV 场景的实际上限**，
> 远小于句柄表容量。句柄表留的余量是给 `CopyWave` 和系统音效用的。

### 4.5 `PlayWave` 的 `flags` 参数完整语义（★ 循环与淡入都在这）

```c
// sub_620425C0（0x620425C0）—— PlayWave 核心
int __thiscall sub_620425C0(int this, char a2, unsigned int a3)   // a2=flags, a3=淡入ms
{
  v4 = *(_DWORD *)this;
  if ( (*(_DWORD *)this & 1) == 0 )
    return -251001343;                         // 未打开
  if ( (a2 & 1) != 0 )
    LOBYTE(v4) = v4 | 0x40;                    // ★ bit0 → 置 0x40（循环）
  else
    LOBYTE(v4) = v4 & 0xBF;
  *(_DWORD *)this = v4;
  ...
  // ── bit4（0x10）：标记「等下要 fade-in」
  if ( (a2 & 0x10) != 0 )
  {
    v11 = *(_DWORD *)this;
    BYTE1(v11) = BYTE1(*(_DWORD *)this) | 1;   // 置 0x100
    *(_DWORD *)this = v11;
  }
  // ── bit2（0x4）：正弦淡入包络
  if ( (a2 & 4) != 0 )
  {
    LOBYTE(v12) = *(_DWORD *)this & 0xCF | 0x10;    // 置 0x10（淡变阶梯）
    v13 = *(_DWORD *)(this + 4) + 4700;
    *(_DWORD *)this = v12;
    *(_DWORD *)(this + 272) = -4700;                 // 起点：-47dB
    *(_DWORD *)(this + 276) = v13;                   // 终点
    ...
    *(float *)(this + 280) = ((double (__thiscall *)(_DWORD))...)(...);   // 起算时间 = now
    *(float *)(this + 284) = (double)a3 * 0.001 + *(float *)(this + 280); // 结束时间 = now + ms/1000
    *(float *)(this + 288) = 3.1415926535 * 500.0 / (double)v23;          // π*500/ms
    (*(void (__stdcall **)(int, int))(*(_DWORD *)v21 + 60))(v21, -4700);  // DS_SetVolume(-4700)
  }
  if ( (v10 & 2) != 0 )
    return 0;                                  // ★ bit1 = 不自动开始播放
  ...
}
```

| bit | 值 | 含义 | 证据 |
|---|---:|---|---|
| **0** | `1` | **循环**（置对象 flag `0x40`） | `LOBYTE(v4) = v4 \| 0x40` |
| **1** | `2` | 不自动 `Play`（只准备） | `if ((v10 & 2) != 0) return 0;` |
| **2** | `4` | **正弦淡入**，时长 = 参数 3（ms） | `3.1415926535 * 500.0 / ms` |
| **4** | `0x10` | 标记「待 fade-in」 | `BYTE1(v11) \|= 1` |
| 3,5.. | | 未使用 | |

> **`flags` 里没有「从头重播」的位——因为播完就是 `Stop`，再 `PlayWave` 自然从头。**

### 4.6 BGM 循环怎么做（★ 回答"wav 的 loop 点在哪"）

**结论：没有 loop 点。原版是「读到 data 末尾就 mmioSeek 回 data 开头」，纯简单循环。**

证据链：

1. **RIFF 解析器只认 4 个 chunk**：`WAVE` / `fmt ` / `fact` / `data`。
   常量已核实：

   ```c
   pmmcki.fccType = 1163280727;   // 0x45564157 = "WAVE"
   v30.ckid       = 544501094;    // 0x20746D66 = "fmt "
   v31.ckid       = 1952670054;   // 0x74636166 = "fact"
   v28.ckid       = 1635017060;   // 0x61746164 = "data"
   ```

   **`smpl` / `cue ` / `inst` 一个都没有**。这是**在 DLL 原始字节流里搜**的结果，比搜字符串更强：

   ```text
   b'smpl' count=0    b'cue ' count=0    b'inst' count=0
   b'fmt ' count=1    b'fact' count=1    b'data' count=4    b'WAVE' count=1
   ```

   RIFF 规范里循环点是 `smpl` chunk 的 `dwStart/dwEnd`，**原版完全不读**。
   （`LIST` 有 4 处命中，但都在 CRT/STL 数据区，与 RIFF 无关。）

2. **循环是把文件指针绕回 data 起点**：

   ```c
   // sub_62041FC0（填充下一块 PCM），0x62041FC0
   v6 = (*(int (__stdcall **)(unsigned int, unsigned int, unsigned int, int *, DWORD *, int *, _BYTE *, _DWORD))(
            this[4], this[2] % v5, v5 / v4, &v26, &pdwOutputBytes, &v28, v30, 0))( ... );
   ```

   `this[2] % v5` —— `this[2]` 是已播字节数，`v5` 是 buffer 大小。
   **取模 = 绕回**。这就是循环机制。

   ```c
   // 同一函数里，读到 EOF 时：
   if ( v8 > 0 )
   {
     sub_620415B0((HMMIO *)this + 19);      // ★ 重新 mmioSeek 到 data 起点
     if ( (*(_BYTE *)this & 0x40) != 0 )    // 若循环位已置
     {
       sub_620415E0(...);                   //   接着读，形成无缝循环
     }
     else
     {
       // 非循环 → 用静音填满剩余（0x80 是 8-bit 静音，0 是 16-bit 静音）
       LOBYTE(v5) = *((_WORD *)this + 72) != 8 ? 0 : 0x80;
       memset32(...);
       *this = *this & 0xFCFFFFFF | 0x2000000;   // 标记"播完"
     }
   }
   ```

   ```c
   // sub_620415B0 —— 归位
   LONG __thiscall sub_620415B0(HMMIO *this)
   {
     v2 = *this;
     if ( !v2 ) return -1;
     v4 = (LONG)this[3];           // this[3] = data chunk 的 dwDataOffset
     this[2] = (HMMIO)v4;
     result = mmioSeek(v2, v4, 0);  // ★ seek 回 data 起点
     ...
   }
   ```

3. **调用侧怎么表达「要循环」**：`PlayWave(h, 1, 0)`。真实调用点：

   ```c
   // sub_40D600（BGM 试听）—— flags = 1
   return CDS::PlayWave((CDS *)(this + 16), *(void **)(this + 152), 1u, 0xBB8u);

   // sub_41D860（ADV BGM 场景音）—— 走 sub_403420
   sub_403420(*((_DWORD *)this + 1), 1u, 0, v4);      // 第 2 参数 1 = 循环

   // sub_41D960（ADV 7 路音效）—— 逐条看配置位
   if ( *((_DWORD *)v3 + 1) == 1 )
     CDS::PlayWave(*(CDS **)(this + 8), *v2, 1u, 0);   // 循环
   else
     CDS::PlayWave(*(CDS **)(this + 8), *v2, 0, 0);    // 单次
   ```

   ```c
   // sub_403420（BGM 播放包装）—— 把"是否循环"透传
   int __userpurge sub_403420@<eax>(int a1@<ecx>, unsigned int a2, int a3, unsigned int a4)
   {
     v5 = *(_DWORD *)(a1 + 4);
     if ( *(_DWORD *)(v5 + 24) || !*(_DWORD *)(a1 + 8) ) return 0;
     v6 = a2;
     *(_DWORD *)(a1 + 12) = a2 & 0xFFFFFFEF;       // 清 bit4
     CDS::SetVolume(*(CDS **)a1, *(void **)(a1 + 8), *(_DWORD *)(v5 + 20), 0, 0);
     if ( a4 )
       v6 = a2 | 4;                                // 有淡入时长 → 加 bit2
     return CDS::PlayWave(*(CDS **)a1, *(void **)(a1 + 8), v6, a4);
   }
   ```

> **移植结论**：BGM 循环 = **`loop { 从头播 }`**，可以 1:1 用 `rodio::source::repeat_infinite()` 或
> 自己 seek 到 0 实现，**不需要解析任何 loop 元数据**。
> 唯一要注意的是**循环接缝**：原版因为 `this[2] % v5` 取模 + 缓冲预读，
> 是无缝的（同一 buffer 内连续）。Rust 侧要避免每次 `play()` 重建 decoder。

### 4.7 淡入淡出的完整机制

**两套独立机制：**

#### (A) `SetFadeOut()` / `StopWave()` —— **正弦包络**斜坡（早期误记为「线性」）

```c
// sub_62042A00（0x62042A00）—— 正弦包络斜坡设置
int __thiscall sub_62042A00(float *this, int a2, unsigned int a3)
{
  if ( (*(_BYTE *)this & 1) == 0 ) return -234881030;
  v4 = sub_620429B0(this);                 // 当前 DS 音量
  v5 = *(_DWORD *)this;
  if ( (int)v4 >= a2 )                     // 目标比现在小 → 淡出
  {
    *((_DWORD *)this + 68) = a2;           // +272 = 终点
    *(_DWORD *)this = v5 & 0xFFFFFFCF | 0x20;    // ★ 置 0x20 = 淡出方向
    *((_DWORD *)this + 69) = (char *)v4 - a2;    // +276 = 距离
  }
  else                                     // 目标比现在大 → 淡入
  {
    *(_DWORD *)this = v5 & 0xFFFFFFCF | 0x10;    // 置 0x10 = 淡入方向
    *((_DWORD *)this + 68) = v4;           // 起点 = 当前
    *((_DWORD *)this + 69) = a2 - (_DWORD)v4;    // 距离
  }
  ...
  this[70] = now_ms;                                    // +280 = 起算时间
  this[71] = (double)a3 * 0.001 + this[70];             // +284 = 结束时间
  this[72] = 3.1415926535 * 500.0 / (double)a3;         // +288 = π*500/ms
  *((_DWORD *)this + 1) = a2;
  return 0;
}
```

```c
// sub_62042CC0（0x62042CC0）—— 每 tick 重算音量（sin 包络）
int __thiscall sub_62042CC0(float *this, float a2)      // a2 = 当前毫秒
{
  v3 = 0;
  if ( this[71] > (double)a2 )                 // 还没到结束时间
    v4 = sin((a2 - this[70]) * this[72]);      // ★ sin(t * π*500/duration_ms)
  else
  {
    v4 = 1.0;
    v3 = 1;                                    // 标记"完成了"
  }
  if ( (*(_DWORD *)this & 0x20) != 0 )         // 淡出方向
    v4 = 1.0 - v4;
  v5 = *((_DWORD *)this + 68) + (__int64)((double)*((int *)this + 69) * v4);
  if ( v5 > -4700 )
  {
    (*(void (__stdcall **)(_DWORD, int))(**((_DWORD **)this + 4) + 60))(*((_DWORD *)this + 4), v5);
    if ( v3 ) { /* 清 0x30 标志 */ }
  }
  else
  {
    v6 = *((_DWORD *)this + 4);
    *(_DWORD *)this &= ~0x20u;
    (*(void (__stdcall **)(int, int))(*(_DWORD *)v6 + 60))(v6, -10000);   // ★ 到底 → 真静音
    if ( (*(_DWORD *)this & 0x10000) != 0 )     // 若来自 SetFadeOut
      *(_DWORD *)this = *(_DWORD *)this & 0x80FCFFFF | 0x4000000;         // 标记"播完"
  }
  return 0;
}
```

> **注意：注释写"线性"是不准确的，实际是 `sin()` 包络。**
>
> 精确形式：`k(t) = sin(omega · (t - startT))`，其中 `omega = π · 500 / duration_ms`，
> `t` 的单位是**秒**。因为 `(t - startT)` 的最大值 = `duration_ms · 0.001`，所以
> 相位最大值 = `(π·500/duration) · duration · 0.001 = π/2`。
>
> **即相位从 0 走到 π/2，是四分之一正弦（ease-in），不是半周期。**
> 这个 `π/2` 终值与时长**无关**，是原版曲线设计的数学不变量。
>
> 证明脚本：`tools/remap/verify/_volume_math.py`

**调用点**：

| 调用者 | 用途 | 时长 |
|---|---|---:|
| `sub_402DB0` → `sub_4034B0` | 场景切换停 BGM | — |
| `sub_41AB70`（标题 BGM） | `SetFadeOut(h, 0xC8)` = **200ms** | 200 |
| `sub_492370` / `sub_4928D0` / `sub_492990` | ADV 语音切换 | 变长 |
| `sub_40D310` case 42/43 | 点「返回」时 BGM 淡出 | **0x1F4 = 500ms** |

```c
// sub_40D310（设置界面按钮分派），case 42/43
case 42:
  v4 = *(_DWORD *)(this + 24);
  LOBYTE(v4) = v4 | 1;
  *(_DWORD *)(this + 24) = v4;
  goto LABEL_11;
case 43:
LABEL_11:
  if ( CDS::IsPlaying((CDS *)(this + 16), *(void **)(this + 152)) )
    CDS::SetFadeOut((CDS *)(this + 16), *(void **)(this + 152), 0x1F4u);   // ★ 500ms
  else
    CDS::StopWave((CDS *)(this + 16), *(void **)(this + 152));
```

```c
// sub_41AB70（0x41AB70）—— 标题 BGM
if ( !a2 )
  return (void *)CDS::SetFadeOut(*(CDS **)(this + 20), *(void **)(this + 24), 0xC8u);   // ★ 200ms
...
CDS::SetVolume(*(CDS **)(this + 20), v10, *(_DWORD *)(v3 + 20), 0, 0);    // 用配置块 +20 = BGM 音量
return (void *)CDS::PlayWave(*(CDS **)(this + 20), *(void **)(this + 24), 0, 0xBB8u);   // ★ 3000ms 淡入!
```

> `0xBB8 = 3000`。**标题 BGM 是 3 秒淡入**，停止是 200ms 淡出。
> `0xBB8` 在 exe 里出现 **23 次**（其中 18 次是 `PlayWave` 的淡入参数，
> 其余是 `SetFadeOut`/定时器），说明 **3 秒淡入是全局默认**。

#### (B) `StopWave()` 内置的 100ms 淡出

```c
// sub_620440A0
if ( (*(_DWORD *)v4 & 0x7F000000) != 0 )        // 正在播
{
  ...
  if ( (v8 & 0x7F000000) != 0x1000000 )
    return 0;
  v9 = sub_62042A00(v4, -4700, 0x64u);          // ★ 100ms 淡到 -47dB
  return v9;
}
else
  v6 = sub_620428C0(v4);                        // 没在播 → 立即停
```

### 4.8 完成通知：`WM_USER+...` → `0x4853` → `0x4741`

```c
// sub_62042D70（voice 状态机），case 0x4000000（播完）
PostMessageA(*((HWND *)ArgList + 1), 0x4853u, *(_DWORD *)(a1 + 12), 0);
return sub_620428C0((void *)a1);
```

exe 侧接收：

```c
// sub_492D60（0x492D60）—— 处理 0x4853
int __thiscall sub_492D60(int this, int a2, int a3, int a4)
{
  result = a2;
  if ( a2 == 18515 )                       // ★ 0x4853
  {
    v6 = *(_DWORD *)(this + 12);
    v7 = v6 ? (*(_DWORD *)(this + 16) - v6) / 292 : 0;
    v8 = 0;
    result = v7 + *(_DWORD *)(this + 164);
    if ( result > 0 )
    {
      // 遍历语音链表，找到 handle == a3 的那条
      ...
      CDS::CloseWave(*(CDS **)this, *((void **)*v13 + 3));   // 释放
      *((_DWORD *)*v13 + 3) = 0;
      ...
    }
  }
  return result;
}
```

```c
// sub_403560（0x403560）—— 另一个 0x4853 处理，转发成 0x4741
int __thiscall sub_403560(_DWORD *this, HWND hWnd, int a3, int a4)
{
  if ( a3 != 18515 || a4 != this[2] ) return 0;    // 18515 = 0x4853
  this[3] = -1;
  SendMessageA(hWnd, 0x4741u, 0, 0);               // ★ 0x4741
  return 1;
}
```

> **`0x4853` 是 `WM_USER + 0x853`（DS 完成回调转发给自己的自定义消息），
> `0x4741` 是再往上一层应用的消息。**
> 移植不需要照抄消息循环，但**「播放完成要有回调」这个语义必须保留**
> —— 语音播完要推进 ADV 脚本，BGM 播完（非循环）要切下一首。

---

## 5 与 exe 的接口

### 5.1 exe 只导入 17 个符号，全在 `CDS`

```
??0CDS@@QAE@XZ                         CDS::CDS()
??1CDS@@QAE@XZ                         CDS::~CDS()
??1CMusic@@QAE@XZ                      CMusic::~CMusic()      ← 唯一的 CMusic 符号
?CloseWave@CDS@@QBEHPAX@Z              CDS::CloseWave
?CommitDeferredSettings@CDS@@QBEHXZ    CDS::CommitDeferredSettings
?GetFrequency@CDS@@QBEHPAXPAK@Z        CDS::GetFrequency
?Init@CDS@@QAEHPAUHWND__@@KK@Z         CDS::Init
?IsPlaying@CDS@@QBEHPAX@Z              CDS::IsPlaying
?OpenWave@CDS@@QBEPAXPBDK@Z            CDS::OpenWave
?PauseWave@CDS@@QBEHPAX@Z              CDS::PauseWave
?PlayWave@CDS@@QBEHPAXKK@Z             CDS::PlayWave
?SetBufferParams@CDS@@QBEHPAXPBU_DS3DBUFFER@@K@Z   CDS::SetBufferParams
?SetFadeOut@CDS@@QBEHPAXK@Z            CDS::SetFadeOut
?SetFrequency@CDS@@QBEHPAXK@Z          CDS::SetFrequency
?SetListenerParams@CDS@@QBEHPBU_DS3DLISTENER@@K@Z  CDS::SetListenerParams
?SetVolume@CDS@@QBEHPAXJHK@Z           CDS::SetVolume
?StopWave@CDS@@QBEHPAX@Z               CDS::StopWave
```

> **`CMusic::~CMusic` 被导入，但 `CMusic` 的其他 22 个方法全部没导入。**
> 而 `CMusic::~CMusic` 调用者为 0（见 §7）。

### 5.2 exe 侧的封装层级

```text
exe 场景对象
  ├─ GameData+776 ──► 144B 配置块（音量在 +20/+28/+36）
  ├─ GameData+816 ──► CDS 实例（8 字节）
  └─ 各场景对象自己的 wave 句柄槽

设置界面（sub_40CB40 系列）
  ├─ this+52/+56    BGM  音量值 / 静音标志
  ├─ this+60/+64    语音 音量值 / 静音标志
  ├─ this+68/+72    音效 音量值 / 静音标志
  └─ this+144/+148/+152  三个试听 wave 句柄（SE / VOICE / BGM）

ADV 场景
  ├─ this+234       语音句柄（1 路，sub_41FBE0）
  ├─ this+908..    7 路音效句柄（sub_41D960，步长 4 字节）
  └─ BGM 经 sub_403420/sub_4033B0 包装（1 路）
```

### 5.3 两层包装函数（exe 自己的，不是 DLL 的）

```c
// sub_4034E0 —— SetVolume 的安全包装（检查静音 + 句柄有效）
int __thiscall sub_4034E0(int this, int a2, int a3, unsigned int a4)
{
  if ( *(_DWORD *)(*(_DWORD *)(this + 4) + 24) || !*(_DWORD *)(this + 8) )
    return 0;                                    // ★ 配置块 +24 非 0 = 全局静音
  else
    return CDS::SetVolume(*(CDS **)this, *(void **)(this + 8), a2, a3, a4);
}
```

> **`配置块+24` 是"全局音频禁用"标志**（不是三路之一的静音）。
> 三个 `sub_4034E0` 风格的包装都检查它。写它的是 `sub_403E10` 的 `mov [edx+20h],1`（0x40439F）
> —— 即 **`sub_40C880`（加载 SOUND 段失败）时置 1**。

```c
// sub_403420 —— BGM 播放包装（见 §4.6）
// sub_4035A0 —— 静音切换
int __thiscall sub_4035A0(int this)
{
  v2 = *(_DWORD *)(this + 4);
  if ( !*(_DWORD *)(v2 + 24) )
    return CDS::SetVolume(*(CDS **)this, *(void **)(this + 8), *(_DWORD *)(v2 + 20), 0, 0);
  result = *(_DWORD *)(this + 8);
  if ( result )
  {
    result = CDS::CloseWave(*(CDS **)this, *(void **)(this + 8));
    *(_DWORD *)(this + 8) = 0;
  }
  return result;
}
```

### 5.4 场景音量的二次衰减（`sub_41FB00`）

```c
// 0x41FB00 —— 配置音量 + 场景偏移，clamp [0, 4700]
result = v6 + v5;
if ( result > 4700 ) return 4700;
if ( result < 0 )    return 0;
return result;
```

`dword_4D44D8 = {4699, 1880, 940, 0}` 是**场景内 5 档衰减曲线**，
`v8[5]=1000`（`+24`）/ `v8[7]=300`（`+32`）/ `v8[9]=300`（`+40`）是**场景偏移**。

> **这是完整链路的最后一环**，移植时容易漏：
> **最终传给 `SetVolume` 的值 = 配置块里的音量 + 场景偏移，再 clamp。**

---

## 6 格式支持

### 6.1 资源侧：只有 `.wav`，且固定 IMA ADPCM

`docs/04` §7 已实测（本次复核）：

| 项 | 值 |
|---|---|
| 容器 | `gadat010.pak` / `gadat011.pak` / `gadat012.pak` |
| 编码 | **IMA ADPCM，`wFormatTag = 17`** |
| 采样率 | **44100 Hz** |
| 声道 | **2（立体声）** |
| bits per sample（fmt 字段） | **4**（ADPCM 的 nibble 位深） |
| chunk 布局 | `fmt `(20) → `fact`(4) → `data` |
| 压缩 | **无 Z0 包裹**，明文 RIFF |

### 6.2 引擎侧接受的格式：任意 ACM 可解码格式

`CDS::OpenWave` **不硬编码 ADPCM**。它把 `fmt ` chunk 原样读进 `WAVEFORMATEX`，
然后交给 `acmStreamOpen` 协商 --- **凡是系统 ACM 有解码器的格式都能播**
（PCM / ADPCM / MP3 若装了 codec 等）。

```c
// sub_62041090 —— 读 fmt 的 18 字节（WAVEFORMATEX + cbSize）
if ( mmioRead(v5, (HPSTR)this + 36, 18) == 18 )
{
  CMem::CMem((CMem *)v32);
  v8 = *((_WORD *)this + 26);              // cbSize 字段
  v9 = (unsigned __int16 *)CMem::Alloc((CMem *)v32, v8 + 18);
  *(_DWORD *)v9 = *v7;                     // wFormatTag + nChannels
  *((_DWORD *)v9 + 1) = this[10];          // nSamplesPerSec
  *((_DWORD *)v9 + 2) = this[11];          // nAvgBytesPerSec
  *((_DWORD *)v9 + 3) = this[12];          // nBlockAlign + wBitsPerSample
  v9[8] = *((_WORD *)this + 26);
  mmioRead(v5, (HPSTR *)v9 + 18, v8);      // 额外的 cbSize 字节
  ...
  acmStreamOpen((LPHACMSTREAM)this + 1, 0, (LPWAVEFORMATEX)v9, (LPWAVEFORMATEX)this + 3, 0, 0, 0, 4u);
}
```

```c
// 特判 wFormatTag == 17（IMA ADPCM）—— 用 fact chunk 算长度
if ( v24 )                                  // 存在 fact chunk
{
  if ( *(_WORD *)v7 == 17 )                 // ★ IMA ADPCM
  {
    dwDataOffset = v28.dwDataOffset;
    cksize = *((unsigned __int16 *)this + 24) * (((unsigned int)v9[9] + *(_DWORD *)pch - 1) / v9[9]);
    //       nBlockAlign                            samplesPerBlock           dwSampleLength
  }
  else
  {
    cksize = (*(_DWORD *)pch * *((unsigned __int16 *)this + 19) * (unsigned int)*((unsigned __int16 *)this + 25) + 7) >> 3;
    //        dwSampleLength     nChannels                          wBitsPerSample
  }
}
else
  cksize = v28.cksize;                      // 没有 fact → 用 data chunk 大小
```

> **`OpenWave` 的第二个参数（`flags`）在解析期只有一个作用：**
> 非 0 时**强制目标为单声道**（`v14 = 1`），否则保留原声道数。
> 但 exe **所有调用点都传 `8`**（`OpenWave(cds, path, 8u)`，18 处全部一致），
> 而 `8 & 1 = 0`... 实际 `v25 = a4 == (char *)6` 才是真正的分支条件。
> **`flags` 的精确语义未完全确定**（见 §9）。

### 6.3 音频文件统计（`docs/04` §7.3）

| 模式 | 数量 | 例子 | 用途 |
|---|---:|---|---|
| `GAE######.wav` | **1415** | `GAE01001.wav` | **角色语音**（`\Voice(GAE01001,3)` 直接是文件名） |
| `sea_####.wav` | **169** | `sea_0108.wav` | 音效（`\Se`） |
| `bgm_#.wav` | **92** | `BGM_A01.wav` | BGM（`\BGM`），**大小写两种都存在** |
| `ses_####.wav` | **30** | `ses_0001.wav` | 系统音效（`ga_syssnd.idx` 索引） |
| 合计 | **23906 个 `.wav` 条目**（`list.txt` 全表） | | |

`.msh` / `.vac` / `.bnk`：**不存在**（`docs/04` §7.4 实测）。

---

## 7 `CMusic` 类是什么（★ lead 特别问的）

### 7.1 结论：**纯转发壳，且原版游戏完全不用它**

`CMusic` 的 23 个方法，**22 个是 4~28 字节的转发**：

```c
BOOL __thiscall CMusic::Init(CMusic *this, HWND a2, unsigned int a3, void *a4)
{ return CDS::Init(this, a2, a3, a4); }

void *__thiscall CMusic::OpenWave(CMusic *this, char *a2, unsigned int a3)
{ return CDS::OpenWave(this, a2, a3); }

BOOL __thiscall CMusic::PlayWave(CMusic *this, void *a2, unsigned int a3, unsigned int a4)
{ return CDS::PlayWave(this, a2, a3, a4); }

BOOL __thiscall CMusic::PauseWave(CMusic *this, void *a2)
{ return CDS::PauseWave(this, a2); }

BOOL __thiscall CMusic::StopWave(CMusic *this, void *a2)
{ return CDS::StopWave(this, a2); }

BOOL __thiscall CMusic::CloseWave(CMusic *this, void *a2)
{ return CDS::CloseWave(this, a2); }

void *__thiscall CMusic::CopyWave(CMusic *this, void *a2)
{ return CDS::CopyWave(this, a2); }

int __thiscall CMusic::IsPlaying(CMusic *this, void *a2)
{ return CDS::IsPlaying(this, a2); }

BOOL __thiscall CMusic::SetFadeOut(CMusic *this, void *a2, unsigned int a3)
{ return CDS::SetFadeOut(this, a2, a3); }

BOOL __thiscall CMusic::SetVolume(CMusic *this, void *a2, int a3, int a4, unsigned int a5)
{ return CDS::SetVolume(this, a2, a3, a4, a5); }
// ... 其余同构，共 22 个
```

第 23 个是 `CMusic::GetLastError`：

```c
unsigned int __thiscall CMusic::GetLastError(CMusic *this)
{ return *((_DWORD *)this + 1); }     // 直接读 this+4
```

**没有自己独有的状态、没有独有的逻辑、没有 vtable。**

### 7.2 `CMusic` 和 `CDS` 的分工：**没有分工**

lead 的假设「BGM 走 `CMusic`，音效走 `CDS`」—— **不成立**。三条独立证据：

1. **`CMusic::PlayWave` 的调用者 = 0**（`asm_query callers` 证实）
2. **`CMusic::CMusic` 的调用者 = 0**
3. **exe 的 17 个 `IksSnd` 导入里，`CMusic` 只出现 1 次，是 `??1CMusic@@QAE@XZ`（析构）**

`CMusic` 是**导出但从未被使用的遗留类**——很可能是开发者早期想做「音乐专用通道」
后来放弃，只保留了转发层（这样万一要用，行为自动跟 `CDS` 一致）。

> **移植启示**：**完全不需要实现 `CMusic`。** 只做 `CDS` 那一组 API 就够。

### 7.3 但 `CMusic` 揭示了一件有用的事

类名 `CMusic` 的**存在本身**说明作者**曾经打算把 BGM 和其他音频分开**。
而实际代码里 BGM/语音/音效的分流**全在 exe 侧靠「不同句柄槽 + 不同配置值」实现**，
`IksSnd` 层完全不知道有三路。

> 这是移植时最容易踩的坑：**别指望 DLL 层有 `Channel` 概念，要自己建。**

---

## 8 Rust 侧 API 建议

### 8.1 原版行为对选型的硬约束

| 原版行为 | 对选型的约束 |
|---|---|
| DirectSound8 硬件混音，**单声道 16-bit 44100** | 现代方案必须自己做混音 → **`rodio` / `kira` 这类自带 mixer 的**；`cpal` 要自己写 mixer |
| **每个声音独立 buffer + 独立音量 + 独立淡变** | 需要**每 source 可独立调音量**且**支持运行时改音量** |
| **循环 = 从头重播**，无 loop 点 | 只需 `repeat_infinite`，**不需要 loop-point 解码器** |
| **淡入 3 秒（默认）/ 淡出 200~500ms**，`sin` 包络 | 需要**带时长的平滑音量过渡** |
| **播放完成回调**（`0x4853`） | 需要 **`Source::on_finish` / 事件**，否则脚本推不动 |
| **`SetVolume` 有 absolute/relative 两种模式** | 音量 API 最好同时提供 set/add 两种 |
| **7 路音效 + 1 语音 + 1 BGM 并发** | mixer 至少要撑 16 路 |
| **音效槽复用**（`CloseWave` 后重开） | 需要**按槽位管理**的能力，不是"发射后不管" |

### 8.2 推荐：`rodio` + 自建槽位管理层

**理由（按权重）：**

1. **`rodio` 自带 mixer + 每 sink 独立音量 + `try_seek`**，最贴近原版模型。
   `Sink::set_volume(f32)` 一一对应 `CDS::SetVolume`。
2. **`rodio::source::Repeat` / `amplify` / `fade_in`** 覆盖循环和淡变。
   注意 `rodio::source::fade_in` 是**线性**的，原版是 `sin` 包络 —— 需要自己包一层。
3. **`rodio` 的 decoder 支持 `wav`（含 ADPCM 若开 `symphonia` 后端）**，
   但原版是 IMA ADPCM → 我们的 Rust 实现**应该先把 ADPCM 解成 PCM 缓存**（见 8.4）。
4. **`cpal` 更低层**：只给 callback + `&mut [f32]`，**混音、音量、淡变全要自己写**。
   除非要做精确到采样的原版复刻，否则不值得。
5. **`kira` 功能更强但更重**：有 track/channel/effect 概念，
   适合做现代游戏音频系统，但**对「还原 2002 年简单行为」是过度设计**，
   而且它的 channel 语义（`Channel` 带 effect chain）和原版的「平坦槽位」不匹配。

**结论：`rodio`。** 若将来要做 3D 音效（原版有 `SetListenerParams`/`SetBufferParams`，
但 exe 只在 `sub_4919A0` / `sub_492CE0` / `sub_492EB0` 里用了，**ADV 场景完全不用**），
可以再叠加 `kira` 或自己做 panning。

### 8.3 API 建议（区别标注：原版行为 / 我的设计选择）

```rust
// ============================================================
// 【原版行为】—— 这些是 IksSnd 真的有 / 真的这么做的
// ============================================================

/// 音量单位。原版是 i32，范围 [-4700, 0]（DirectSound 百分之一分贝）。
/// CDS::SetVolume 的模式 0 会把输入取负，所以喂进来的正数是"增益"。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Volume(pub i32);          // [-4700, 0]

impl Volume {
    /// 【原版】静音阈值：引擎自己用 4700 当"无声"，见 SetFadeOut / StopWave
    pub const SILENT: Volume = Volume(-4700);
    /// 【原版】DS 硬件静音，淡变走到底时才用
    pub const HARD_MUTE: Volume = Volume(-10000);
    /// 【原版】满音量
    pub const MAX: Volume = Volume(0);

    /// 【原版行为】CDS::SetVolume(mode=0) 语义：输入是"增益"，内部取负
    pub fn from_gain(value: u32) -> Self {
        Volume(-(value.min(4700) as i32))
    }
    /// 【我的设计选择】直接吃 [-4700,0] 的 DS 值，给需要精确控制的场合
    pub fn from_db100(v: i32) -> Self { Volume(v.clamp(-4700, 0)) }
}

/// 【原版】CDS::SetVolume 的第三个参数
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VolumeMode {
    /// mode = 0：绝对（内部取负 → 增益语义）
    Absolute,
    /// mode = 1：相对当前值加减
    Relative,
    /// mode = -4700：a3 - 4700（用于淡变终点）
    OffsetFromSilent,
}

/// 【原版】PlayWave 的 flags
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayFlags(pub u32);
impl PlayFlags {
    pub const LOOP: u32          = 1;      // bit0
    pub const NO_AUTO_START: u32 = 2;      // bit1
    pub const FADE_IN_SIN: u32   = 4;      // bit2
    pub const PENDING_FADE: u32  = 0x10;   // bit4
    /// 【原版】exe 里 18 处 PlayWave 全部用 3000ms
    pub const DEFAULT_FADE_IN_MS: u32 = 0xBB8;
}

// ============================================================
// 【我的设计选择】—— 原版没有这些概念，是移植时加的分层
// ============================================================

/// 【我的设计选择】原版 IksSnd 层**完全没有通道概念**，
/// 分流在 exe 侧靠"不同句柄槽"实现。Rust 侧显式建模更好维护。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Channel { Bgm, Voice, Se(u8) }   // Se 最多 7 路（原版 ADV 的 7 轮循环）

pub trait AudioBackend {
    // ---------- 生命周期（原版 CDS::Init）----------
    /// 【原版行为】DirectSound8 初始化。原版参数固定 (44100, MAX_SOUNDS)。
    /// 换成现代后端时这两个参数只是 mixer 的期望值。
    fn init(&mut self, sample_rate: u32, max_sounds: u32) -> Result<()>;

    // ---------- 打开（原版 CDS::OpenWave）----------
    /// 【原版行为】按路径打开，返回句柄。原版句柄是单调 u32（0 = 无效）。
    /// 【我的设计选择】这里返回 `Clip` 而不是裸句柄，因为 Rust 侧要管生命周期。
    fn open(&mut self, path: &Path, flags: u32) -> Result<Clip>;

    // ---------- 播放（原版 CDS::PlayWave(h, flags, fade_ms)）----------
    /// 【原版行为】第三个参数是淡入毫秒数，0 = 无淡入。
    /// 循环由 flags 的 bit0 表达，**不是**一个独立的 `looped: bool`。
    fn play(&mut self, clip: &Clip, flags: PlayFlags, fade_in_ms: u32) -> Result<()>;

    fn pause(&mut self, clip: &Clip) -> Result<()>;
    /// 【原版行为】若正在播，内部自动做 100ms 淡出（不是立即停）
    fn stop(&mut self, clip: &Clip) -> Result<()>;
    /// 【原版行为】真正释放 buffer。原版标题场景 15s 超时后调它。
    fn close(&mut self, clip: Clip) -> Result<()>;
    fn is_playing(&self, clip: &Clip) -> bool;

    // ---------- 音量（原版 CDS::SetVolume(h, v, mode, fade_ms)）----------
    /// 【原版行为】fade_ms 非 0 时走 sin 包络斜坡，0 时立即生效。
    /// 【我的设计选择】拆成 set_volume / fade_to 两个方法，调用更容易读；
    /// 若要 1:1 复刻，保留一个即可。
    fn set_volume(&mut self, clip: &Clip, v: Volume, mode: VolumeMode) -> Result<()>;
    fn fade_to(&mut self, clip: &Clip, v: Volume, ms: u32) -> Result<()>;
    /// 【原版行为】SetFadeOut 等价于 fade_to(Volume::SILENT, ms) + 标记
    fn set_fade_out(&mut self, clip: &Clip, ms: u32) -> Result<()>;
    fn get_volume(&self, clip: &Clip) -> Option<Volume>;

    // ---------- 通道级（【我的设计选择】，原版在 exe 侧）----------
    /// 对应 exe 的 this+52/+60/+68
    fn set_channel_volume(&mut self, ch: Channel, v: Volume);
    /// 对应 exe 的 this+56/+64/+72（静音 = 不播，不是设 -10000）
    fn set_channel_mute(&mut self, ch: Channel, muted: bool);
    fn channel_volume(&self, ch: Channel) -> Volume;

    // ---------- 完成通知（【原版行为】：0x4853 PostMessage）----------
    /// 【原版行为】播完会发消息，exe 靠它释放句柄、推进脚本。
    /// 【我的设计选择】Rust 用事件队列而不是窗口消息。
    fn poll_finished(&mut self) -> Option<ClipId>;
}
```

### 8.4 解码策略建议

**原版**：每次 `OpenWave` 都现开文件 + ACM 解码，**不缓存 PCM**。
这在 2002 年硬盘机上没问题，但**语音 1415 个 + 音效 169 个**，
现代实现应该：

1. **IMA ADPCM → PCM 一次性解码 + 内存/磁盘缓存**（`hound` 不支持 ADPCM，
   用 `symphonia` 或自己写 IMA 解码器，每块 4 bit → 16 bit）。
2. **语音/音效全量预解码很占内存**（44100 单声道 16bit ≈ 86 KB/s）。
   建议 **LRU 缓存 + 按需解码**，槽位释放时保留解码结果（对应原版「`CloseWave` 后仍能立刻重开」）。
3. **BGM 极长**（`bgm_#.wav` 92 个），必须**流式**（`rodio::Decoder` 直接读 wav）。
4. **不要用 `hound` 解 ADPCM** —— `docs/04` §11.2 的建议
   "直接透传字节流给 hound，IMA ADPCM 由 hound 处理" **是错的**：
   `hound` 只支持 PCM / IEEE float / 少数格式，**不支持 IMA ADPCM**。

---

## 9 未确定（明确承认的空白）

| # | 项 | 现状 | 需要什么 |
|---|---|---|---|
| U1 | `PlayWave` 的 `flags` 精确语义 | bit0/1/2/4 已确认（§4.5），**bit3/5..31 未用**；`OpenWave` 的 flags (恒为 8) 语义**未确认** | 需要动态调试或找 exe 里传其他值的路径（目前没有） |
| U2 | `OpenWave` 里 `v25 = (a4 == 6)` 分支的作用 | 只在 `sub_620419E0` 里出现，决定 `v25` 传给 `sub_62041090` 的第 7 参，**该参数后续用途未追完** | 追 `sub_62041090` 的 `a3` 参数全链路 |
| U3 | 句柄表 `+32` 容量与 voice 对象 `this+32` 的关系 | `Init` 里 `ArgList+32 = 2*MAX_SOUNDS`；但 `OpenWave` 检查 `v7 < *(this+32)` 用的是**同一个字段**，而 `sub_62041030` 里 voice 对象也有 `this[8]=0`（另一处） | 需要动态确认「32 个句柄 = 16 个 voice × 2」还是「32 个 voice」 |
| U4 | `dword_4D44D8` 的完整语义 | `{4699, 1880, 940, 0, fffffc54, fffff8a8, ...}` —— 前 4 个是 5 档衰减的 2..5 位，后面 `0xfffffc54 = -940` 等**像是负值**，但 `sub_41FB00` 只读 0..5 | 索引 4/5 的负值是否被用到（`a2 > 5` 时 clamp 到 5，所以可能永远不读） |
| U5 | `GAS0` 存档的**写入**格式 | 读取格式已确认（§3.7）；写入代码在 `sub_41B2D0` 的存在分支，`CreateDirectoryA` 之后的**实际写文件逻辑未逐字节确认** | 需要追 `LoadToCMem`（实际是 save 入口）的实现 |
| U6 | 三路音量的**默认值从哪来** | `sub_40C650/660/670` 返回 700/179/658 是硬编码；但 `GAS0` 加载后会覆盖 | 已确认优先级：GAS0 > 硬编码。**但 `GAS0` 文件的位置/名字未查** |
| U7 | `CMusic` 为何存在 | 导出但零调用（§7）。**作者意图不可知** | 无法从二进制推断 |
| U8 | `acmStreamOpen` 的 `4u` 最后参数 | 第 8 参 = 4 = `ACM_STREAMOPENF_NONREALTIME`，**语义确认但为何用 non-realtime 未追** | 可能只是简化实现 |
| U9 | `.text` 里的 444 个 CRT/STL 函数 | 全部是 MSVC 6.0 静态链接样板，**与音频无关**，未逐一分析 | 不需要 |

---

## 10 知识库候选条目

建议加入 `tools/rev_add.py`（模块 `IksSnd.dll`）：

```text
0x62044640  CDS_SetVolume_impl        function  confirmed
  音量核心：mode 0 → neg eax（取负），统一 clamp [-4700, 0]。
  exe 全部用 mode 0，所以表里的正数是"增益"，DS 收到的是负值。
  mode 1 = 相对现值加减；mode -4700 = a3-4700。
  证据：target/snd/disasm.txt 0x620446AB `neg eax`

0x620425C0  CDS_PlayWave_impl        function  confirmed
  PlayWave flags：bit0=循环(置0x40) bit1=不自动播 bit2=sin淡入(3.14*500/ms)
  bit4=待fade-in。参数3=淡入毫秒。
  证据：disasm 0x620446xx / dec_snd.txt

0x62042CC0  CDS_fade_tick            function  confirmed
  sin 包络音量斜坡：v = start + delta*sin((now-t0)*pi*500/ms)。
  淡出方向 (flag&0x20) 时取 1-v。到底 (-4700) 时推 -10000 并置 0x4000000。
  注意：不是线性！注释里写"线性"是误读。

0x62043340  CDS_Init_impl            function  confirmed
  DirectSoundCreate8 + SetCooperativeLevel(DSSCL_PRIORITY=2)。
  混音格式 = 单声道 16bit：v32[0]=0x10001 (tag=1,ch=1), v34=0x100002 (align=2,bits=16)。
  句柄表容量 = 2*MAX_SOUNDS。8ms 定时器 + _beginthreadex 混音线程。

0x620415B0  wave_rewind              function  confirmed
  循环机制：mmioSeek 回 data chunk 起点。无 smpl/cue 解析。
  调用者 sub_62041FC0 里用 `this[2] % v5` 做绕回。

0x62044480  CDS_SetFadeOut_impl      function  confirmed
  置 flag 0x10000 后 sub_62042A00(h, -4700, ms)。
  即淡到引擎自定义的"无声"阈值 -47dB，不是 DS 的 -10000。

0x40C650    default_volume_bgm       function  confirmed  (GA_chs_window.exe)
  return 700;  ← 与 docs/35 dword_4D3A60 表第 5 格(最大档)一致
0x40C660    default_volume_voice     function  confirmed  (GA_chs_window.exe)
  return 179;  ← 与语音表第 5 格一致
0x40C670    default_volume_se        function  confirmed  (GA_chs_window.exe)
  return 658;  ← 与音效表第 5 格一致

0x41B400    GAS0_parse               function  confirmed  (GA_chs_window.exe)
  存档格式：magic "GAS0"(0x30534147) + u32(132) + 132B 载荷 → 144B 配置块。
  三路音量在 +20/+28/+36。a2[11..13] 被清零。

0x41FB00    scene_volume_mix         function  confirmed  (GA_chs_window.exe)
  result = dword_4D44D8[档位] + 配置块偏移, clamp [0,4700]。
  dword_4D44D8 = {4699,1880,940,0}  ← 注意满档是 0，不是 700。

0x41D960    adv_se_play_7            function  confirmed  (GA_chs_window.exe)
  ADV 音效固定 7 路（v10=7 循环，步长 12 字节）。逐条读"是否循环"位。

0x4853      WM_SOUND_FINISHED       const     confirmed
  PostMessage 自定义消息，由 sub_492D60 / sub_403560 处理。
  sub_403560 再转成 0x4741 SendMessage。
```

---

## 11 对 `docs/35` 与 `docs/36` 的勘误 / 补强

### 11.1 `docs/35` §3.6「音量方向」—— 结论对，机制需修正

| 原文表述 | 判定 | 更正 |
|---|---|---|
| 「屏幕越大 ↔ 表里值越小」 | ✅ 对 | 无需改 |
| 「数值越小 = 声音越大」 | ✅ 对 | 无需改 |
| 「`SetVolume` 直接吃这个原值」 | ✅ 对 | 无需改 |
| 「说明引擎的 `SetVolume` 语义就是**衰减**」 | ⚠️ 半对 | **`CDS::SetVolume` 的模式 0 是「增益」语义**（内部 `neg`）。DS 那一层才是衰减。**两层不能混说** |
| 「移植时不要按 value 越大音量越大写，需要把上表反转」 | ✅ 对，但**漏了一步** | 还要注意 **`clamp [-4700,0]`** 和 **「默认值是表的第 5 格」** |

### 11.2 `docs/35` §9「落盘位置归 D11」—— 已有答案

`docs/35` 说「`config.tbl` 无速度/音量键，值存在 `FRAME+52..68`，落盘位置归 **D11**」。

**答：落盘在 `GAS0` 存档文件（`magic = "GAS0"`, `0x30534147`, 132 字节载荷 → 144 字节配置块）。**
见本文 §3.7。

### 11.3 `docs/35` §3.6「`sub_40C610` 的返回值为何被丢弃」

`docs/35` 说「`sub_40C610` 已确认是档位→音量二次映射（`dword_4D3A48`），但 `sub_4132C0` 不接返回值。是否为残留调用未查」。

**答：看调用上下文，`sub_4132C0` 是「播放片头视频」的函数**（`CDShow::Load` / `CDShow::Play`）。
它在播视频前调用 `sub_40C610(配置块+20)` —— 那是 **BGM 音量**，
返回 `dword_4D3A48[档位]`。

```c
// sub_4132C0（0x4132C0）—— 播片头视频
if ( !CDShow::Load((CDShow *)(this + 16), v7) ) { ... }
sub_40C610(*(_DWORD *)(*(_DWORD *)(*(_DWORD *)(this + 4) + 776) + 20));   // ★ 返回值丢弃
IsFullScreen = CD3DFrame::IsFullScreen(*(CD3DFrame **)(this + 4));
if ( !CDShow::Play((CDShow *)(this + 16), IsFullScreen) ) { ... }
```

**所以它确实是残留调用**（视频音频走 MPEG 自己的音轨，不用 `CDS`）。
但 `docs/35` 的提醒仍然正确：**`dword_4D3A48` 是真正的音量映射曲线，移植时应保留**。

### 11.4 `docs/04` §11.2 的一条错误建议

> 「**`wav.rs`**：直接透传字节流给 `hound`。IMA ADPCM 由 `hound` 处理。」

**错。`hound` 不支持 IMA ADPCM**（只支持 PCM int/float、部分 A-law/µ-law）。
需要 `symphonia`（有 `adpcm` feature）或自己实现 IMA 解码。

### 11.5 `docs/36` 的 `CloseWave` 结论 —— 完全正确，补一个原因

`docs/36` 说标题场景 15 秒定时器超时后调 `CloseWave`。**核实无误**，
在 `sub_41B060` 的 `0x41B1BF`。

**补充原因**：`CloseWave` 是**唯一**会释放 DirectSound buffer 并从句柄表摘除的逻辑。
标题场景循环切歌如果只 `StopWave` 不 `CloseWave`，**句柄表（容量 2×MAX_SOUNDS）会逐渐耗尽**，
然后 `OpenWave` 会返回 `0x3200001E`（`sub_62043BE0` 的 `return 838860798`）。

---

## 12 给 Rust 实现的最小正确路径（按依赖排序）

1. **先做 `Volume` 类型和取负语义**（§8.3）——
   这是设置界面能正确工作的前提，也是 `docs/35` 三张表能直接用的前提。
2. **再做 `Channel` 枚举 + 三路独立音量**（原版在 exe 侧，Rust 侧要自己建）。
3. **解码**：IMA ADPCM → PCM（`symphonia` 或自写），**不要用 `hound`**。
4. **BGM**：流式 + `loop`（简单从头重播）+ 3000ms 淡入 / 200~500ms 淡出。
5. **语音 1 路 + 音效 7 路**：预解码 + LRU 缓存 + 槽位管理。
6. **完成回调**：`poll_finished()`，驱动 ADV 脚本推进。
7. **不要实现 `CMusic`**，不要实现 3D 音效（ADV 场景完全不用），
   不要解析 wav 的 loop 点（不存在）。

---

## 13 附：证据文件与复现命令

| 文件 | 内容 |
|---|---|
| `target/snd/dump_basic.txt` | 段表、50 导出、105 导入、574 函数、全部字符串 |
| `target/snd/dec_snd.txt` | `0x62041000..0x62046680` 全部函数伪代码（5,468 行） |
| `target/snd/disasm.txt` | `SetVolume` impl / `fade_tick` / `Init` impl 汇编 |

**复现：**

```powershell
# 1) headless 导表（Python 脚本见 target/snd/dump_basic.py）
D:\idapro91\idat.exe -A -S"target\snd\dump_basic.py" "target\snd\IksSnd.dll"

# 2) 伪代码
D:\idapro91\idat.exe -A -S"target\snd\dec_snd.py" "target\snd\IksSnd.dll"

# 3) 汇编
D:\idapro91\idat.exe -A -S"target\snd\disasm.py" "target\snd\IksSnd.dll"

# 4) lead 的工具（不需要 IDA 实例）
python tools\asm_query.py snd overview
python tools\asm_query.py snd class CDS
python tools\asm_query.py snd fn "CDS::PlayWave"
python tools\asm_query.py snd callers "CDS::OpenWave"
```

> `idat.exe` 在 `qexit(0)` 后偶发挂起（本次 2/3 次），
> 需要 `Get-Process idat | % { $_.Kill() }`。输出文件在 kill 前已 `flush()`，不受影响。
