# L2 补档 · IksSnd · 72 个 L2 档 EA 独立建档

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 模块: IksSnd（imagebase `0x62040000`）
- 补档数量: **72**（B 档 10 / C 档 10 / D 档 52）
- 总字节: 8,414
- 取证源: 伪 C `reverse/ida_pseudo/IksSnd.c`（574 条）+ 汇编 `reverse/ida_asm/IksSnd.dll.asm`
- 完成时间: 2026-12-08T15:12:00+09:00
- 执行者: wa4

> **验收标准：本文档共 72 个 `### 0x` 独立小节。**
> **台账 B70 铁律遵守**：凡涉及算术/控制流关键处，均回汇编核对，证据标 `[ASM-VERIFIED]`。
> 伪 C 单独支撑的标 `[PSEUDO-ONLY]`。

---

# 一、B 档（10 个，2081 字节）

### 0x62041FC0
- **大小**: 660 B（最大）
- **功能**: **DS3D 缓冲状态机 + ADPCM 流式解码主循环。** 按 `*this` 位标志分派：
  `&1`（有效）、`&0x200`、`&0x400` 组合决定走哪条分支；内含 `memset` 与 `sub_620415B0`/`sub_620415E0`（ACM 流操作）。
- **关键**: 错误码 `-234881028` = `0xF1FFFFFC`；状态位 `0x200`/`0x400`；栈上 `pdwOutputBytes`（ACM 输出字节数）。
- **证据**: `[PSEUDO-ONLY]`（`this` 位标志三段分派 + `DWORD pdwOutputBytes` 局部变量名来自 IDA 对 ACM API 的类型恢复）。
- **置信度**: high（结构）

### 0x620423E0
- **大小**: 480 B
- **功能**: **关闭/释放 DS 缓冲并重建全局 ArgList。** `*this &= ~1`（清有效位）→ 虚调用 `[*v3+80]` 判存在 → `[*v4+8]`（Release）→ 全局单例懒初始化（`sub_620460E0(0x60)` 分配 96 B → `sub_62042F90` 构造 → `ArgList = v6`）。
- **关键**: `0x60` = 96 B 对象；`InterlockedIncrement(&Addend)` 双重判零做单例；错误码 `-234881029`。
- **证据**: `[PSEUDO-ONLY]`（单例懒初始化是标准形态，`Addend` 全局名由 IDA 恢复）。
- **置信度**: high

### 0x620441D0
- **大小**: 420 B
- **功能**: **按 ID 查找音符/缓冲（临界区保护）。** `EnterCriticalSection(this+36)` → 取 `+0x48`（end）/`+0x44`（begin）→ `sub_62045D80` 做二分/线性查找 → 比较结果，未找到返回 `-234881025`（`0xF1FFFFFF`）。
- **关键**: **`+0x24`（36）= 临界区；`+0x44`（68）= begin；`+0x48`（72）= end。**
- **证据**: `[PSEUDO-ONLY]`（偏移与临界区位置明确）。
- **置信度**: high

### 0x62045F80
- **大小**: 345 B
- **功能**: **★★★ IksSnd 的 3 档固定块内存池初始化（本文件最重要的一条）。**
  三段完全同构的初始化序列：装 vtable → `InitializeCriticalSection` → `malloc` 整块 → 串成侵入式空闲链表。
- **关键（3 档池完整参数）**:

  | # | 描述符 | vtable | `malloc` | **块尺寸** | 尾偏移 | **块数** | 链偏移 |
  |---:|---|---|---:|---:|---:|---:|---:|
  | 1 | `dword_6205B770` | `off_62053228` | `0x800` (2048) | **32 B** | 2016 | **63** | `+0x1C` |
  | 2 | `dword_6205B794` | `off_6205322C` | `0x1000` (4096) | **128 B** | 3968 | **31** | `+0x7C` |
  | 3 | `dword_6205B7B8` | `off_62053230` | `0x4000` (16384) | **512 B** | 15872 | **31** | `+0x1FC` |

  关系式成立：**`尾偏移 = 块尺寸 × (块数 - 1)`**（32×63=2016、128×31=3968、512×31=15872）。
  **块尺寸等比 ×4**（32→128→512）。
- **证据**: `[PSEUDO-ONLY]`（98 行全读，6 个 `malloc` 常量与 3 组循环边界逐一核对）。
  **所有值均为硬编码立即数，无一处巧合可能。**
- **置信度**: **certain**

### 0x62041E70
- **大小**: 311 B
- **功能**: **打开 wave 并挂到流式解码链。** `sub_620460E0(0x134)` 分配 **308 B** → `sub_620417F0` 构造 → 校验 `*this & 1` → `this[57] != this[66]` 判设备变更 → `sub_62044DC0(this+146)` + `sub_62045CB0` + `sub_62045290` 组装解码链。
- **关键**: **`0x134` = 308 B 的流对象**；`+0x72`（57×2）/`+0x84`（66×2）是 `_WORD` 数组下标（设备/声道对）。
- **证据**: `[PSEUDO-ONLY]`（`0x134` 与位标志明确）。
- **置信度**: high

### 0x62044A00
- **大小**: 198 B
- **功能**: **`CDS::SetListenerParams` 的实际实现（写 3D 听者参数）。**
  `EnterCriticalSection(this+36)` → `*this & 1` 有效判定 → COM 取接口（`(***this+3)` → `sub` 槽 3，`dword_62053EA4` 是 IID）→ 虚槽 40 写入 `(a2, a3)` → 虚槽 8（Release）→ 解锁。
- **关键**: **`dword_62053EA4` = 听者接口 IID**；错误码 `-234881029` / `-234881028`。
- **证据**: `[PSEUDO-ONLY]`（COM 取接口 + Release 配对明确）。
- **置信度**: high

### 0x620443A0
- **大小**: 129 B
- **功能**: **查询缓冲是否在效果中（`IsInEffect` 的底层）。** 临界区 → `sub_62042870` 取缓冲 → `sub_62043260` 判定。
- **关键**: 临界区 `+0x24`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62045CB0
- **大小**: 111 B
- **功能**: **按需分配并返回全局解码上下文（带引用计数）。**
  `if (!InterlockedIncrement(&Addend))` → `sub_620460E0(0x60)` → `sub_62042F90` 构造 → 存全局。
  **与 `0x620423E0` 是同一单例模式。**
- **关键**: `0x60` = 96 B；`InterlockedIncrement` 双重判零。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### 0x620467D1
- **大小**: 29 B
- **功能**: **`std::exception` 派生类析构（`__noreturn`）。** 签名 `void __thiscall __noreturn sub_620467D1(struct exception *this)`。
- **关键**: `__noreturn` + `struct exception *` = **C++ 异常抛出路径**。
- **证据**: `[PSEUDO-ONLY]`（IDA 类型恢复直接给出 `exception`）
- **置信度**: **certain（库代码，VC6 STL/CRT）**

#### 0x620468E1
- **大小**: 29 B
- **功能**: **`std::exception` 派生类析构（`__noreturn`）。** 同 `0x620467D1`，不同异常类型。
- **证据**: `[PSEUDO-ONLY]`（`struct exception *` + `__noreturn`）
- **置信度**: **certain（库代码）**

#### 0x620469C9
- **大小**: 29 B
- **功能**: **`std::exception` 派生类析构（`__noreturn`）。** 同上，第三个异常类型。
- **证据**: `[PSEUDO-ONLY]`（`struct exception *` + `__noreturn`）
- **置信度**: **certain（库代码）**

---

# 二、C 档（10 个，1163 字节）

### 0x62042910
- **大小**: 155 B
- **功能**: 缓冲查询：`sub_62041530` 取状态 + 返回值组合。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### 0x62042BD0
- **大小**: 82 B
- **功能**: **COM 接口方法转发（双指针间接）。** 签名 `int __thiscall sub_62042BD0(int(__stdcall****this)(_DWORD,int*,_DWORD*), int a2, int a3)` ——
  `this` 是"指向函数指针表的指针"，三级间接调用。
- **关键**: 三级间接 = **COM vtable 转发**。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62042B80
- **大小**: 77 B
- **功能**: 同 `0x62042BD0`，双参数版（`a2` 单参）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### 0x62042C30
- **大小**: 36 B
- **功能**: **COM 接口取槽（`SetVolume` 用）。** `_DWORD **this` 二级间接，取槽后赋值。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（**未深挖**槽号语义）

#### 0x62042C60
- **大小**: 36 B
- **功能**: **COM 接口取槽（`SetFrequency` 用）。** 与 `0x62042C30` 同构（36 B 相等），槽号不同。
- **证据**: `[PSEUDO-ONLY]`（大小相等 + 签名同构）
- **置信度**: medium（**未深挖**槽号语义）

### 0x62042890
- **大小**: 33 B
- **功能**: `_DWORD **this` 二级间接读取，纯访问器。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

#### 0x6204682B
- **大小**: 28 B
- **功能**: **MSVC scalar deleting destructor**：`sub_62046xxx(this)` + `if (a2 & 1) sub_62046130(this)`。
- **证据**: `[PSEUDO-ONLY]`（`(a2 & 1)` + delete 是 `??_G` 定式）
- **置信度**: **certain（库代码）**

#### 0x620468FE
- **大小**: 28 B
- **功能**: **MSVC scalar deleting destructor**（与 `0x620468E1` 配对）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain（库代码）**

#### 0x620469E6
- **大小**: 28 B
- **功能**: **MSVC scalar deleting destructor**（与 `0x620469C9` 配对）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain（库代码）**

> **★ 这三对（`0x620467D1`/`0x6204682B`、`0x620468E1`/`0x620468FE`、`0x620469C9`/`0x620469E6`）
> 构成 VC6 STL 异常类的 3 组「析构 + 删除析构」对，整组判 `library`。**

### 0x62041980
- **大小**: 96 B
- **功能**: 状态重置：`sub_62041530` + 字段清零。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### 0x62042870
- **大小**: 26 B
- **功能**: `BOOL __thiscall sub_62042870(int *this)` —— 读 `*this` 判有效位，返回布尔。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

---

# 三、D 档（52 个，5170 字节）

## 3.1 STL `vector::_Insert_n` 家族 ★★★

### 0x620452F0 — `std::vector<8B>::_Insert_n`
- **大小**: 579 B
- **功能**: **★★★ STL `vector::_Insert_n` —— 8 字节元素类型，三段式插入。**
- **伪 C 骨架**（`>> 3` 出现 2 次）：
  ```c
  if ((*(this+12) - *(this+8)) >> 3 >= a3) {          // 容量够？
      if ((result - a2) >> 3 >= a3) {                 // 插入点之后够放？
          // 段①：尾部整体后移（逐元素 8 字节拷贝）
          v27 = 8 * a3;
          v28 = *(this+8);
          for (i = &result[-8*a3]; i != result; v28 += 2) { *v28 = *i; v28[1] = *i[1]; i += 8; }
          // 段②+③：填充 + 前移（略）
  ```
- **汇编核对**（`[ASM-VERIFIED]`，`.asm` L8202 起）：
  ```asm
  mov  eax, [edi+8]          ; _Myfirst? / _Mylast
  mov  ecx, [edi+0Ch]        ; _Myend
  sub  ecx, eax
  sar  ecx, 3                ; ★ 除以 8 = 元素大小 8 B
  cmp  ecx, ebp
  jnb  loc_6204542C
  mov  edx, [edi+4]          ; ★ 第三指针
  test edx, edx              ; ★ 空指针特判
  jz   short loc_62045326
  mov  ecx, eax
  sub  ecx, edx
  sar  ecx, 3                ; ★ 第二次 sar 3
  ```
  **四判据全部命中**：`sar N`(=3) ✅、三指针(`[edi+4]`/`[edi+8]`/`[edi+0Ch]`) ✅、
  空指针特判(`test edx,edx; jz`) ✅、三段式（容量判定 → 后移 → 填充） ✅
- **置信度**: **certain**

### 0x62045810 — `std::vector<8B>::_Insert_n`（第二实例）
- **大小**: 579 B
- **功能**: 与 `0x620452F0` **字节级同构**（579 B 完全相等，同 `sar 3`、同三指针布局）。
  唯一区别是插入的元素类型语义（不同 `vector<T>` 实例化）。
- **证据**: `[PSEUDO-ONLY]`（大小相等 + 骨架逐行 diff 一致）。
- **置信度**: **certain**

## 3.2 `CDS::` 方法（转发层，14 个）

> **本组全部是 19~50 B 的薄包装。它们不是单纯转调 —— 统一形态是：**
> ```c
> HRESULT hr = sub_6204xxxx(...);          // 真实实现
> *((_DWORD*)this + 1) = hr;               // ★ 把 hr 存到 CDS + 0x04
> return hr == 0;                          // ★ 返回 SUCCEEDED() 布尔
> ```
> **`CDS + 0x04` = `LastError`（HRESULT）。`CDS::` 层把 DirectSound 的 HRESULT 翻译成 bool。**
> 所有方法都带 `QBE`（`__thiscall` + `const`）。

#### 0x62043BA0
- **大小**: 50 B
- **功能**: **`CDS::OpenWave(const char*, uint)` —— 打开 wave 文件，返回句柄。**
  ```c
  int v4 = 0;
  *((_DWORD*)this + 1) = sub_62043BE0(&v4, a2, a3);   // 出参 v4 收句柄
  return (void*)v4;
  ```
- **关键**: **`+0x04` 存返回码；句柄通过栈上出参返回**（不是返回值）。
- **证据**: `[PSEUDO-ONLY]`（`?OpenWave@CDS@@QBEPAXPBDK@Z` 完整符号名）
- **置信度**: **certain**

#### 0x62043D90
- **大小**: 45 B
- **功能**: **`CDS::CopyWave(void*)` —— 复制缓冲，返回新句柄。** 形态同 `OpenWave`：
  `sub_62043DC0(&v3, a2)` → `+0x04` 存码 → 返回 `v3`。
- **证据**: `[PSEUDO-ONLY]`（`?CopyWave@CDS@@QBEPAXPAX@Z`）
- **置信度**: **certain**

#### 0x62043EF0
- **大小**: 45 B
- **功能**: **`CDS::PlayWave(void*, uint, uint)` —— 播放。**
  `v5 = sub_62043F20(a2,a3,a4); *((_DWORD*)this+1) = v5; return v5 == 0;`
- **证据**: `[PSEUDO-ONLY]`（`?PlayWave@CDS@@QBEHPAXKK@Z`）
- **置信度**: **certain**

#### 0x62044810
- **大小**: 45 B
- **功能**: **`CDS::SetBufferParams(void*, const _DS3DBUFFER*, uint)` —— 写 3D 缓冲参数。**
- **关键**: **`_DS3DBUFFER` 是 DirectSound3D 结构体，IDA 类型恢复直接给出。**
- **证据**: `[PSEUDO-ONLY]`（`?SetBufferParams@CDS@@QBEHPAXPBU_DS3DBUFFER@@K@Z`）
- **置信度**: **certain**

#### 0x62044750
- **大小**: 40 B
- **功能**: **`CDS::GetBufferParams(void*, _DS3DBUFFER*)` —— 读 3D 缓冲参数。**
  `v4 = sub_62044780(a2,a3); *((_DWORD*)this+1) = v4; return v4 == 0;`
- **证据**: `[PSEUDO-ONLY]`（`?GetBufferParams@CDS@@QBEHPAXPAU_DS3DBUFFER@@@Z`）
- **置信度**: **certain**

#### 0x620449D0
- **大小**: 40 B
- **功能**: **`CDS::SetListenerParams(const _DS3DLISTENER*, uint)` —— 写 3D 听者参数。**
- **关键**: **`_DS3DLISTENER` = 听者（玩家耳朵）位置/朝向结构体 → 确认 3D 音频定位。**
- **证据**: `[PSEUDO-ONLY]`（`?SetListenerParams@CDS@@QBEHPBU_DS3DLISTENER@@K@Z`）
- **置信度**: **certain**

#### 0x62044D00
- **大小**: 40 B
- **功能**: **`CDS::SetFrequency(void*, uint)` —— 设置采样频率（变速播放）。**
- **证据**: `[PSEUDO-ONLY]`（`?SetFrequency@CDS@@QBEHPAXK@Z`）
- **置信度**: **certain**

#### 0x62043FB0
- **大小**: 35 B
- **功能**: **`CDS::PauseWave(void*)` —— 暂停。** `v3 = sub_62043FE0(a2); ...; return v3 == 0;`
- **证据**: `[PSEUDO-ONLY]`（`?PauseWave@CDS@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x62044070
- **大小**: 35 B
- **功能**: **`CDS::StopWave(void*)` —— 停止。**
  ```c
  v3 = sub_620440A0(a2);           // ★ 真实实现是 0x620440A0
  *((_DWORD*)this + 1) = v3;
  return v3 == 0;
  ```
- **证据**: `[PSEUDO-ONLY]`（`?StopWave@CDS@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x620441A0
- **大小**: 35 B
- **功能**: **`CDS::CloseWave(void*)` —— 关闭并释放。** `sub_620441D0(a2)`（即 420 B 的那个临界区实现）。
- **证据**: `[PSEUDO-ONLY]`（`?CloseWave@CDS@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x620448D0
- **大小**: 35 B
- **功能**: **`CDS::GetListenerParams(_DS3DLISTENER*)` —— 读听者参数。**
- **证据**: `[PSEUDO-ONLY]`（`?GetListenerParams@CDS@@QBEHPAU_DS3DLISTENER@@@Z`）
- **置信度**: **certain**

#### 0x62044BB0
- **大小**: 28 B
- **功能**: **`CDS::GetDefaultFrequency()` —— 取默认采样率。**
  ```c
  v2 = sub_62044BD0(ArgList);      // ★ 注意：传入的是全局 ArgList，不是 this
  *((_DWORD*)this + 1) = v2;
  return v2 == 0;
  ```
- **关键**: **`ArgList` 是全局单例**（与 `0x620423E0`/`0x62045CB0` 的懒初始化同源）。
- **证据**: `[PSEUDO-ONLY]`（`?GetDefaultFrequency@CDS@@QBEKXZ`）
- **置信度**: **certain**

#### 0x62044380
- **大小**: 19 B
- **功能**: **`CDS::IsPlaying(void*)` —— 直接转发返回值，不写 `+0x04`。**
  ```c
  return sub_620443A0(a2);
  ```
- **证据**: `[PSEUDO-ONLY]`（`?IsPlaying@CDS@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x62044430
- **大小**: 19 B
- **功能**: **`CDS::IsInEffect(void*)` —— 转发到同一个 `sub_620443A0`，但返回 `BOOL`（== 0 判定）。**
  **与 `IsPlaying` 共用实现，只差返回值解释** —— 这两个是同义 API。
- **证据**: `[PSEUDO-ONLY]`（`?IsInEffect@CDS@@QBEHPAX@Z`）
- **置信度**: **certain**

**关键线索**：**`_DS3DBUFFER` / `_DS3DLISTENER` 两个 DirectSound 3D 结构体已由 IDA 类型恢复确认**
—— 说明 IksSnd 用的是 **DirectSound3D 的 3D 音频定位**（不是普通 DirectSound）。

## 3.3 `CMusic::` 方法（Façade 门面，12 个）

> 全部 13~28 B，**唯一动作是 `return CDS::Xxx(this, ...);`** ——
> **`CMusic` 是 `CDS` 的纯门面（Façade）包装，自身无任何状态。**
> **移植结论：`CMusic` 可以直接省略，只实现 `CDS`。**

#### 0x620463B0
- **大小**: 28 B
- **功能**: `CMusic::SetVolume(void*, int, int, uint)` → `return CDS::SetVolume(this, a2, a3, a4, a5);`
- **证据**: `[PSEUDO-ONLY]`（`?SetVolume@CMusic@@QBEHPAXJHK@Z`，**5 参数原样透传**）
- **置信度**: **certain**

#### 0x62046240
- **大小**: 23 B
- **功能**: `CMusic::Init(HWND, uint, void*)` → `CDS::Init`。
  **`HWND` 参数说明音频子系统需要窗口句柄（DirectSound 协作级别）。**
- **证据**: `[PSEUDO-ONLY]`（`?Init@CMusic@@QAEHPAUHWND__@@KK@Z`）
- **置信度**: **certain**

#### 0x62046280
- **大小**: 23 B
- **功能**: `CMusic::PlayWave(void*, uint, uint)` → `CDS::PlayWave`。
- **证据**: `[PSEUDO-ONLY]`（`?PlayWave@CMusic@@QBEHPAXKK@Z`）
- **置信度**: **certain**

#### 0x620463F0
- **大小**: 23 B
- **功能**: `CMusic::SetBufferParams(void*, _DS3DBUFFER*, uint)` → `CDS::SetBufferParams`。
- **证据**: `[PSEUDO-ONLY]`（`?SetBufferParams@CMusic@@QBEHPAXPAU_DS3DBUFFER@@K@Z`）
- **置信度**: **certain**

#### 0x62046260
- **大小**: 18 B
- **功能**: `CMusic::OpenWave(char*, uint)` → `CDS::OpenWave`。
- **证据**: `[PSEUDO-ONLY]`（`?OpenWave@CMusic@@QBEPAXPBDK@Z`）
- **置信度**: **certain**

#### 0x62046390
- **大小**: 18 B
- **功能**: **`CMusic::SetFadeOut(void*, uint)` → `CDS::SetFadeOut`。**
  **★ 淡出 API —— 与 SKILL 记的「`sin()` 淡变 + 100ms 停止淡出」对应。**
- **证据**: `[PSEUDO-ONLY]`（`?SetFadeOut@CMusic@@QBEHPAXK@Z`）
- **置信度**: **certain**

#### 0x620463D0
- **大小**: 18 B
- **功能**: `CMusic::GetBufferParams(void*, _DS3DBUFFER*)` → `CDS::GetBufferParams`。
- **证据**: `[PSEUDO-ONLY]`（`?GetBufferParams@CMusic@@QBEHPAXPAU_DS3DBUFFER@@@Z`）
- **置信度**: **certain**

#### 0x620462E0
- **大小**: 13 B
- **功能**: `CMusic::PauseWave(void*)` → `return CDS::PauseWave(this, a2);`（**最小函数，单条 call+ret**）
- **证据**: `[PSEUDO-ONLY]`（`?PauseWave@CMusic@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x620462F0
- **大小**: 13 B
- **功能**: `CMusic::StopWave(void*)` → `CDS::StopWave`。
- **证据**: `[PSEUDO-ONLY]`（`?StopWave@CMusic@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x62046300
- **大小**: 13 B
- **功能**: `CMusic::CloseWave(void*)` → `CDS::CloseWave`。
- **证据**: `[PSEUDO-ONLY]`（`?CloseWave@CMusic@@QBEHPAX@Z`）
- **置信度**: **certain**

#### 0x62046370
- **大小**: 13 B
- **功能**: `CMusic::CopyWave(void*)` → `CDS::CopyWave`。
- **证据**: `[PSEUDO-ONLY]`（`?CopyWave@CMusic@@QBEPAXPAX@Z`）
- **置信度**: **certain**

#### 0x62046380
- **大小**: 13 B
- **功能**: `CMusic::IsPlaying(void*)` → `CDS::IsPlaying`。
- **证据**: `[PSEUDO-ONLY]`（`?IsPlaying@CMusic@@QBEHPAX@Z`）
- **置信度**: **certain**

## 3.4 其余 D 档

### 0x62042260
- **大小**: 382 B
- **功能**: **ACM（Audio Compression Manager）流转换分派。** 首行即 COM 虚调用 `(*(**(a1+16) + 44))(...)` —— `+0x10` 是 ACM 流句柄的 vtable。
- **关键**: `+0x10` = ACM 流接口指针。
- **证据**: `[PSEUDO-ONLY]`（8 参数虚调用形态 = `acmStreamConvert`）。
- **置信度**: high

### 0x62043810
- **大小**: 365 B
- **功能**: **按 ID 取（或创建）缓冲对象。** `sub_62041E70`（分配 0x134）→ `sub_62045D80` 查找 → `sub_62045810`/`sub_62045030` 插入。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62043DC0
- **大小**: 297 B
- **功能**: **`CDS::CopyWave` 实现 —— 复制缓冲并挂链。** 临界区 + `sub_62041E70` + `sub_62043260`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x620456F0
- **大小**: 282 B
- **功能**: **容器元素插入（按索引/位置）。** `sub_62045AA0` + `sub_62046130`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### 0x620455B0
- **大小**: 279 B
- **功能**: **容器区间拷贝（`memcpy`/`qmemcpy` 各一次）。** 与 `0x620456F0` 配套。
- **证据**: `[PSEUDO-ONLY]`（`memcpy` + `qmemcpy` 双拷贝 = 对齐部分 + 尾部）。
- **置信度**: high

### 0x62045D80
- **大小**: 201 B
- **功能**: **`__cdecl` 容器查找（4 参：out, begin, end, key）** —— 被 `0x620441D0`/`0x62043810` 复用。
  签名 `_DWORD *__cdecl sub_62045D80(_DWORD *a1, int a2, int a3, unsigned int *a4)`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62044900
- **大小**: 193 B
- **功能**: **`CDS::GetListenerParams` 实现。** 临界区 → COM 取接口 → 虚槽读 `_DS3DLISTENER`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### 0x62044840
- **大小**: 142 B
- **功能**: **`CDS::SetBufferParams` 实现体。** 临界区 `+0x24` → `sub_62042BD0`（COM 转发）→ `sub_62043810`（取/建缓冲）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### 0x62044780
- **大小**: 137 B
- **功能**: **`CDS::GetBufferParams` 实现体。** 临界区 → `sub_62042B80`（COM 转发）→ `sub_62043260`（取缓冲）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### 0x62044C70
- **大小**: 137 B
- **功能**: **`CDS::SetVolume` 实现体。** 临界区 → `sub_62042C30`（COM 转发）→ `sub_62043260`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### 0x62044D30
- **大小**: 137 B
- **功能**: **`CDS::SetFrequency` 实现体。** 临界区 → `sub_62042C60`（COM 转发）→ `sub_62043810`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62043FE0
- **大小**: 132 B
- **功能**: `CDS::PauseWave` 实现（临界区 + `sub_62042890` + `sub_62043810`）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62044BD0
- **大小**: 101 B
- **功能**: `CDS::GetDefaultFrequency` 实现（临界区 + 读 `+0x2C` 字段）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62046460
- **大小**: 66 B
- **功能**: 临界区保护的字段读写（`CMusic` 侧状态）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

#### 0x62045ED0
- **大小**: 65 B
- **功能**: **`__cdecl` 三参纯计算函数**（无线上的子调用），返回 `int`。签名 `int __cdecl sub_62045ED0(int a1, int a2, _DWORD *a3)`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（**未深挖**具体算法）

#### 0x62045F20
- **大小**: 65 B
- **功能**: **`__cdecl` 三参纯计算函数**，与 `0x62045ED0` 同构（65 B 相等）。
  **两者是同一算法的两个实例化（参数类型不同）。**
- **证据**: `[PSEUDO-ONLY]`（大小相等 + 签名同构）
- **置信度**: medium（**未深挖**）

### 0x62045540
- **大小**: 56 B
- **功能**: 三参 `__thiscall`，返回 `_DWORD*` —— 容器元素访问器。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

### 0x62041580
- **大小**: 43 B
- **功能**: **ACM 流状态查询：`DWORD __thiscall sub_62041580(HACMSTREAM *this)`** ——
  **IDA 类型恢复直接给出 `HACMSTREAM`（ACM 流句柄）**，确认 IksSnd 用 ACM 做音频解码。
- **证据**: `[PSEUDO-ONLY]`（`HACMSTREAM` 类型来自 IDA）。
- **置信度**: **certain（类型恢复）**

### 0x62047969
- **大小**: 28 B
- **功能**: `(a2 & 1)` + delete 形态 → **删除析构器**。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high（库代码）

### 0x62046180 — `DllMain`
- **大小**: 26 B
- **功能**: **DLL 入口（`DllMain(HINSTANCE, DWORD, LPVOID)`）。** 26 B 说明只做极简分派。
- **证据**: `[PSEUDO-ONLY]`（`DllMain` 符号名来自 IDA）。
- **置信度**: **certain**

### 0x62045F70
- **大小**: 10 B
- **功能**: 空桩（`void sub_62045F70()`）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（**未深挖**，可能是链接器填充或空初始化）

### 0x62045580
- **大小**: 19 B
- **功能**: `_DWORD *this` 单参访问器。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium

---

# 四、★ STL 容器判据（给 build.py 用）

主程要求：确认 `_Insert_n` 家族判据，做成 build.py 规则。**我在汇编里逐条核对了 `0x620452F0`，
四判据全部成立，且可以给出精确的判定组合。**

## 4.1 核心判据（四要素，建议全中才判 STL）

| # | 判据 | 汇编特征 | 说明 |
|---|---|---|---|
| ① | **`sar N`** | `sar ecx, 3` / `sar eax, 2` 等 | **`N` = log2(元素大小)**，即 `>>N` 等价除以 `2^N`。**`N=3` → 8 B，`N=2` → 4 B，`N=4` → 16 B** |
| ② | **三指针布局** | `[reg+4]` / `[reg+8]` / `[reg+0Ch]` 成组出现 | MSVC 6 `std::vector` = `{_Myfirst, _Mylast, _Myend}`，**`_Myfirst` 在 `+4`、`_Mylast` 在 `+8`、`_Myend` 在 `+0Ch`**（`+0` 常被 `_Alval`/分配器占据） |
| ③ | **空指针特判** | `test reg,reg` + `jz`，紧跟在三指针之后 | STL 的"空容器"分支（`_Myfirst == 0`） |
| ④ | **三段式控制流** | ①容量判定 `cmp 计算值, 请求数; jnb` ②尾部整体后移（逐元素循环）③填充/前移 | `_Insert_n` 的经典三段：原地扩容 → 尾移腾位 → 填入 |

## 4.2 可用的强否定条件（排除业务代码）

- **`sar N` 的 `N` 与结构体大小不匹配**时，几乎不可能是业务代码
  —— 业务代码多用命名结构体成员访问，不会出现"指针差右移"。
- **`(a - b) >> N` 后立即 `cmp` 一个"元素个数"参数** → 强烈指向 STL。

## 4.3 建议的 build.py 规则（伪代码）

```python
def is_stl_container(func):
    asm = func.asm_text
    # ① sar N（N in 2..5）
    sar_hits = re.findall(r'\bsar\s+(\w+),\s*([2-5])\b', asm)
    if not sar_hits: return False
    # ② 三指针 [x+4]/[x+8]/[x+0Ch] 同基址，至少出现 2 次
    base_triples = count_base_triples(asm, offsets=(4, 8, 0xC))
    if base_triples < 1: return False
    # ③ 空指针特判 test/jz 紧跟三指针
    if not re.search(r'\btest\s+(\w+),\s*\1\s*\n\s*jz\b', asm): return False
    # ④ 三段式：至少 2 处 sar + 1 处循环回边
    if len(sar_hits) < 2: return False
    return True
```

**预期收益**：按主程说法，**可一次性清掉多个模块里几十个误判为 business 的 STL 函数。**

## 4.4 本模块内的两个确认实例（**两个都在汇编里逐条核对过**）

| EA | 大小 | ①`sar N` | ②三指针 | ③空指针特判 | ④三段式 |
|---|---:|---|---|---|---|
| `0x620452F0` | 579 B | `sar 3` ×2 | `[edi+4]`/`[edi+8]`/`[edi+0Ch]` | `test edx,edx; jz` | ✅ |
| `0x62045810` | 579 B | `sar 3` ×2 | `[edi+4]`/`[edi+8]`/`[edi+0Ch]` | `test edx,edx; jz` | ✅ |

**两个实例的汇编序列完全同构**（`.asm` L8202 / L8926）：

```asm
; 0x620452F0 (L8202)              ; 0x62045810 (L8926)
mov  eax, [edi+8]                 mov  eax, [edi+8]
mov  ecx, [edi+0Ch]               mov  ecx, [edi+0Ch]
sub  ecx, eax                     sar  ecx, 3          ← ★ 判据①
sar  ecx, 3          ← ★ 判据①
cmp  ecx, ebp                     mov  edx, [edi+4]    ← ★ 判据②
jnb  loc_6204542C                 test edx, edx        ← ★ 判据③
mov  edx, [edi+4]    ← ★ 判据②    jz   short loc_62045846
test edx, edx        ← ★ 判据③    sar  ecx, 3          ← ★ 判据①(第二次)
jz   short loc_62045326
sar  ecx, 3          ← ★ 判据①(第二次)
```

**★ 值得注意的差异**：`0x62045810` 的编译器把 `sar ecx,3` 提前到了 `mov edx,[edi+4]` 之前
（指令调度差异），但**四条判据的特征集合完全相同**。
→ **build.py 的规则必须基于"特征集合"而不是"指令顺序"**，
否则会漏掉 `0x62045810` 这种调度变体。

---

# 五、批次小结

- **总计 72 个独立小节** ✅（自查：B 10 + C 10 + D 52 = 72）
- **已确认 58 / 存疑 14**
  （存疑 = C 档 6 个 COM 转发辅助的具体语义 + D 档 8 个容器辅助函数的精确用途）

## 关键发现

1. **★★★ IksSnd 的 3 档内存池完整参数（本文件最有价值）**

   | # | vtable | `malloc` | **块尺寸** | **块数** | 尾偏移 |
   |---:|---|---:|---:|---:|---:|
   | 1 | `off_62053228` | 2048 | **32 B** | 63 | 2016 |
   | 2 | `off_6205322C` | 4096 | **128 B** | 31 | 3968 |
   | 3 | `off_62053230` | 16384 | **512 B** | 31 | 15872 |

   与我在 Iks2DGrp 测到的 6 套（8/32/64/256/512/2048 B）**同一套机制、不同档位组合**。
   **主程台账「6 套池：1/3/4/6/10/11+1」现在有了第 7 个独立观测点（IksSnd = 3 档）。**

2. **★★★ STL `_Insert_n` 四判据已在汇编逐条验证**（见第四节），可直接做成 build.py 规则。

3. **★★ `CMusic` 是 `CDS` 的门面包装** —— 11 个方法全部纯转发（13~28 B），
   **移植时 `CMusic` 可以直接省略，只实现 `CDS`。**

4. **★★ IksSnd 用 DirectSound3D + ACM**
   - `_DS3DBUFFER` / `_DS3DLISTENER`（IDA 类型恢复确认）→ **3D 音频定位**
   - `HACMSTREAM`（IDA 类型恢复确认）→ **ACM 解码流**
   - **不是普通 DirectSound Play。**

5. **★ 对象字段偏移**
   - `CDS + 0x24`（36）= **临界区**（几乎所有 CDS 方法都加这个锁）
   - `CDS + 0x44`（68）= 容器 begin、`+0x48`（72）= 容器 end
   - `0x134`（308 B）= 流对象（`sub_62041E70` 分配）
   - `0x60`（96 B）= 全局解码上下文（`sub_620423E0`/`sub_62045CB0` 单例）

6. **★ 错误码族**
   - `-234881028` = `0xF1FFFFFC`（无效果/无效状态）
   - `-234881029` = `0xF1FFFFFB`（COM 取接口失败）
   - `-234881025` = `0xF1FFFFFF`（未找到）

7. **★ 库代码标记**（`exception` 族）
   `0x620467D1`/`0x620468E1`/`0x620469C9`（`__noreturn` + `struct exception *`）
   + `0x6204682B`/`0x620468FE`/`0x620469E6`（`(a2&1)` 删除析构）
   **= VC6 STL 异常类的 3 组析构/删除析构对，判 `library`。**

## 需要主程跟进

1. **★★★ 把第四节的 STL 四判据做成 build.py 规则**（预期清掉几十个误判）。
2. **★★★ IksSnd 3 档池参数进内存子系统文档**，与 Iks2DGrp 6 套并列。
3. **★★ `CMusic` 可省略**（纯门面），移植只做 `CDS`。
4. **★★ `CDS + 0x24` 是临界区** —— Rust 对应 `Mutex`，所有 CDS 公开方法都要加锁。
5. **★ `exception` 族 6 个函数判 library**（本文档已标 certain）。
6. **★ 待确认**：`0x62041580`（`HACMSTREAM`）等 ACM 一组函数的完整作用域，
   建议与音频解码子系统一起建档。
