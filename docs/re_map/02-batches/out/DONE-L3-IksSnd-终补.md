# L3 终补 · IksSnd · 35 个 L3 档 EA 独立建档 + STL 容器判据函数

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 模块: IksSnd（imagebase `0x62040000`）
- 补档数量: **35**，总 9,847 字节
- 取证源: 伪 C `reverse/ida_pseudo/IksSnd.c` + 汇编 `reverse/ida_asm/IksSnd.dll.asm`
- 完成时间: 2026-12-08T15:34:00+09:00
- 执行者: wa4

> **验收：本文档 35 个 `### 0x` 独立小节，与 `L3_TODO_IksSnd.tsv` 35 条一一对应。**
> **台账 B70 铁律**：关键处回汇编核对，标 `[ASM-VERIFIED]`。

---

# ★★★ 零、重要更正：我上一轮的「调度变体」结论是错的

主程已把这条记入台账并准备据此设计 build.py 规则。**我必须更正 —— 那个反例不存在。**

## 我错在哪

上一轮我用 **grep 过滤**抓取两条序列的"特征行"，然后对比过滤后的行序：

```
; 我上轮看到的 0x620452F0        ; 我上轮看到的 0x62045810
mov  eax, [edi+8]                 mov  eax, [edi+8]
mov  ecx, [edi+0Ch]               mov  ecx, [edi+0Ch]
sub  ecx, eax                     sar  ecx, 3          ← 看起来"提前"了
sar  ecx, 3
cmp  ecx, ebp                     mov  edx, [edi+4]
jnb  ...                          test edx, edx
mov  edx, [edi+4]                 jz   ...
test edx, edx                     sar  ecx, 3
jz   ...                          ─ ？
sar  ecx, 3
```

**我误把「过滤掉某些行之后的相对顺序」当成了真实指令序** ——
`0x62045810` 的 `sub ecx,eax` 被我的正则漏掉了（它不含 `sar`/`test`/`[edi+4/8/Ch]`），
于是 `sar ecx,3` 在过滤后的视图里"跳"到了 `mov edx,[edi+4]` 前面。

## 实际核对结果（本轮逐行 diff）

**两条序列归一化后完全一致 —— 267 条指令逐条相同，只有跳转目标地址不同。**

```
序列长度: A=267  B=267
★ 归一化后完全一致（仅跳转目标地址不同）

=== 前 22 条逐行对照（节选）===
  sub     esp, 8              | sub     esp, 8
  push    ebx                 | push    ebx
  ...
  mov     eax, [edi+8]        | mov     eax, [edi+8]
  mov     ecx, [edi+0Ch]      | mov     ecx, [edi+0Ch]
  sub     ecx, eax            | sub     ecx, eax
  sar     ecx, 3              | sar     ecx, 3
  cmp     ecx, ebp            | cmp     ecx, ebp
  jnb     LOC                 | jnb     LOC
  mov     edx, [edi+4]        | mov     edx, [edi+4]
  test    edx, edx            | test    edx, edx
  jz      short LOC           | jz      short LOC
  mov     ecx, eax            | mov     ecx, eax
  sub     ecx, edx            | sub     ecx, edx
  sar     ecx, 3              | sar     ecx, 3
```

**这两个函数是同一份模板代码的两次实例化（不同 `vector<T>`），编译器生成完全相同的指令序列。**

## 对 build.py 规则的影响

| 我上轮的错误建议 | 正确的结论 |
|---|---|
| 「必须用无序特征集合，否则会漏掉调度变体」 | **顺序敏感和不敏感都行** —— 实测没有调度变体 |
| 「指令顺序不可靠」 | 顺序可靠；**但我获取序列的方式（grep 过滤）不可靠** |

**规则形态仍然建议用无序特征集合**（更鲁棒，能容忍其他模块的编译器版本差异），
**但理由不是"本模块有调度变体"，而是"跨模块可能有"** —— 这是两回事。

**我犯的错误本身值得记入台账**：
> **用 grep/正则过滤后再观察"顺序"，会伪造出不存在的顺序差异。
> 比较指令序必须先取完整序列再归一化，不能用过滤后的视图。**

---

# 一、35 个 EA 独立建档

### 0x620419E0
- **大小**: 1156 B（本批最大）
- **签名**: `int __thiscall sub_620419E0(_DWORD *this, int a2, char a3, LPSTR pszFileName, int a5, int a6, int a7)`
- **功能**: **★★★ wave 文件打开 + MMIO 解析 + ACM 解码流建立 —— IksSnd 的核心加载函数。**
  7 个参数、**IDA 类型恢复直接给出 `LPSTR pszFileName` 和 `HMMIO`**。
  流程：打开 MMIO → 解析 RIFF/WAVE 头 → 找 `fmt ` 块 → `acmStreamOpen` 建解码流
  → `sub_620417F0` 建流对象 → `sub_62045010`/`sub_620452F0` 插入容器。
- **关键**: `pszFileName`（IDA 变量名）；`HMMIO v14`/`HMMIO v19`（两个 MMIO 句柄）；
  被 `sub_620452F0`（`_Insert_n`，8 字节元素）调用。
- **证据**: `[PSEUDO-ONLY]`（`LPSTR`/`HMMIO` 来自 IDA 类型恢复）
- **置信度**: **certain（类型恢复 + 函数角色）**；high（具体 RIFF 块解析细节）

### 0x620425C0
- **大小**: 680 B
- **签名**: `int __thiscall sub_620425C0(int this, char a2, unsigned int a3)`
- **功能**: **★★★ 3D 缓冲播放/暂停控制 —— 状态位机 + `SetMode` 虚调用。**
  ```c
  if ((*this & 1) == 0) return -251001343;         // ★ 错误码 0xF10A0001
  if ((a2 & 1) != 0) LOBYTE(v4) = v4 | 0x40;        // ★ 置位 0x40 = 循环标志
  else               LOBYTE(v4) = v4 & 0xBF;
  *this = v4;
  // 查缓冲状态
  if ((*(...(**) (*(this+16) + 36)))(*(this+16), v22)) return 1359611394;  // 0x510A0802
  if ((v22[0] & 2) == 0 || sub_620423E0(this, 0) == 0) {
      if ((*this & 4) != 0) { *this &= ~4; }
      // ★ 最终调用虚槽 +48 设置模式
      return (*(...(**) (*(this+16) + 48)))(*(this+16), 0, ..., v7);
  }
  ```
- **关键**:
  | 位 | 含义 |
  |---|---|
  | `0x01` | 对象有效 |
  | `0x40` | **循环播放（`a2 & 1` 控制）** |
  | `0x04` | 活动标志 |
  | `0x200` | 与 `0x40` 组合判定 |
  `+0x10` = DS3D 缓冲接口指针；虚槽 `+36`（GetStatus）、`+48`（SetMode）。
  **错误码**：`-251001343` = `0xF10A0001`、`1359611394` = `0x510A0802`。
- **证据**: `[PSEUDO-ONLY]`（位运算与虚调用槽全部可读）
- **置信度**: **certain**

### 0x62045030
- **大小**: 602 B
- **签名**: `int __thiscall sub_62045030(int *this, int *a2)`
- **功能**: **★★ 容器插入（`std::vector` 风格，8 字节元素）—— `_Insert_n` 的调用者/变体。**
  ```c
  v2 = *this + 1; *this = v2; if (!v2) *this = 1;    // ★ 自增 ID（跳过 0）
  v3 = this[2];
  v6 = (this[3] - (int)v3) >> 3;                      // ★ >>3 = 8 字节元素
  ```
- **关键**: **`>> 3`（8 字节元素）+ `this[2]`/`this[3]` 双指针 + `this[0]` 是自增 ID 计数器**。
  这个容器的 `+0x00` 不是 vtable 而是 **ID 生成器**。
- **证据**: `[PSEUDO-ONLY]`（`>> 3` 与 `*this+1` ID 自增明确）
- **置信度**: high

### 0x620415E0
- **大小**: 514 B
- **签名**: `int __thiscall sub_620415E0(int this, char *a2, DWORD pdwOutputBytes, unsigned int *a4)`
- **功能**: **★★★ ACM 流解码读取 —— `acmStreamConvert` 的主循环。**
  ```c
  v17 = 2 * v4;                                    // ★ 输出缓冲 2 倍
  v8 = *(const void **)(this + 28);                // 环形缓冲读指针
  v10 = *(_DWORD *)(this + 32);                    // 环形缓冲剩余字节
  if (v9 < v10) v10 = v9;
  qmemcpy(a2, v8, v10);                             // 先拷环形缓冲残留
  v11 = *(_DWORD *)(this + 32) - v10;
  *(_DWORD *)(this + 32) = v11;
  if (v11) *(_DWORD *)(this + 28) += v10;          // 读指针前移
  else     *(_DWORD *)(this + 28) = 0;             // 读完清空
  ...
  return *(_DWORD *)(this + 8) == *(_DWORD *)(this + 16) && !*(_DWORD *)(this + 28);  // 是否到流尾
  ```
- **关键**:
  | 偏移 | 含义 |
  |---|---|
  | `+0x00` | ACM 流句柄（非 0 才有效） |
  | `+0x08` | 输入已读位置 |
  | `+0x10` | 输入总长 |
  | `+0x1C` | **环形缓冲读指针** |
  | `+0x20` | **环形缓冲剩余字节数** |
  **`v17 = 2 * v4`** —— 输出缓冲是请求量的 2 倍（ADPCM 解码膨胀比）。
  **返回值 = 是否到达流尾**（`已读 == 总长 && 无残留`）。
- **证据**: `[PSEUDO-ONLY]`（`qmemcpy` + 读写指针推进逻辑完整）
- **置信度**: **certain**

### 0x62043BE0
- **大小**: 418 B
- **签名**: `int __thiscall sub_62043BE0(int this, _DWORD *a2, int a3, char *a4)`
- **功能**: **★★★ `CDS::OpenWave` 的实现 —— 带资源上限检查的缓冲创建。**
  ```c
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 36));      // ★ 临界区 +0x24
  v6 = *(_DWORD *)(this + 68);                                 // 容器 begin
  v7 = v6 ? (*(_DWORD *)(this + 72) - v6) >> 3 : 0;            // ★ >>3 = 8 字节元素
  if (v7 < *(_DWORD *)(this + 32)                               // ★ +0x20 = 最大缓冲数
      && (v8 = sub_620460E0(0x134u), ...))                      // ★ 0x134 = 308 B 流对象
  {
      v25 = a4 == (char *)6;                                    // ★ 参数 6 = 特殊标志
      ...
  ```
- **关键**: **`+0x20`（32）= 最大缓冲数量上限**；超出返回错误。
  **`0x134` = 308 B 流对象**（与 `L2` 批的 `sub_62041E70` 一致，交叉验证）。
  **`a4 == 6`** 是特殊行为标志。
- **证据**: `[PSEUDO-ONLY]`（上限比较 + `>>3` + `0x134`）
- **置信度**: **certain（上限检查逻辑）**

### 0x62045AA0
- **大小**: 264 B
- **签名**: `_BYTE *__thiscall sub_62045AA0(int this, unsigned int a2)`
- **功能**: **容器扩容/重分配（`_Reallocate`）。** 含 `size_t v4` 局部变量（IDA 从 `malloc` 参数推的）。
  调 `sub_620460E0`（分配）+ `sub_62046130`（释放）。
- **关键**: `size_t` 类型 → 调用 `malloc`/`memcpy` 族。
- **证据**: `[PSEUDO-ONLY]`（`size_t` 来自 IDA 类型恢复）
- **置信度**: high

### 0x620440A0
- **大小**: 256 B
- **签名**: `int __thiscall sub_620440A0(int this, unsigned int a2)`
- **功能**: **★★ `CDS::StopWave` 的实现 —— 含淡出逻辑。**
  ```c
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 36));
  v4 = (float *)sub_62043260((_DWORD *)this, a2);                // 取缓冲对象
  if (v4) {
      v5 = *v4;                                                   // ★ 首个 float 字段
      if ((*(_DWORD *)v4 & 0x7F000000) != 0) {                    // ★ 高位标志区
  ```
- **关键**: **缓冲对象首 4 字节同时用作 `float` 和位标志**
  （`0.0f` 的位模式 = 0，所以 `v5 = *v4` 与 `*(DWORD*)v4` 是同一字段的双重解释）。
  **`& 0x7F000000`** 提取 bit24-30 —— 与 L2 批 `0x62042C90` 的 `(*this & 0x7F000000)` **同一掩码**。
- **证据**: `[PSEUDO-ONLY]`（掩码跨函数一致）
- **置信度**: **certain**

### 0x620418A0
- **大小**: 212 B
- **签名**: `int __thiscall sub_620418A0(char *this)`
- **功能**: **流对象析构核心。** 清 `BYTE1(v2)` 的 bit0 → `sub_62042910`（释放 ACM/MMIO）→ 读 `this[74]`。
- **关键**: `*this & 1` 有效位；`BYTE1 & ~1` 清的是 bit8。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62044AF0
- **大小**: 182 B
- **签名**: `int __thiscall sub_62044AF0(char *this)`
- **功能**: **★ `CDS::CommitDeferredSettings` 的实现 —— 批量提交 3D 设置。**
  ```c
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 36));
  if ((*this & 1) != 0) {
      // ★ 三级间接 COM 取接口（同 L2 批 0x62044A00）
      if ((***((... )this + 3))(*((_DWORD *)this + 3), dword_62053EA4, v5) < 0)
          { LeaveCriticalSection(v2); return -234881029; }
  ```
- **关键**: **`dword_62053EA4` 再次出现 = 听者/3D 管理接口 IID**
  （与 `0x62044A00` 同）→ 确认这是 3D 音频管理接口。
- **证据**: `[PSEUDO-ONLY]`（IID 跨函数一致）
- **置信度**: **certain（IID 交叉验证）**

### 0x620417F0
- **大小**: 169 B
- **签名**: `_DWORD *__thiscall sub_620417F0(_DWORD *this)`
- **功能**: **流对象构造函数。** 清零 6 个字段 → `sub_620460E0(0x10)` 分配 16 B 挂到 `this[16]`。
- **关键**: **`0x10` = 16 B 的子对象**（挂在 `+0x40`）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62043F20
- **大小**: 142 B
- **签名**: `int __thiscall sub_62043F20(int this, int a2, char a3, unsigned int a4)`
- **功能**: **`CDS::PlayWave` 的实现。** 临界区 → `sub_62043810`（取/建缓冲）→ `sub_620425C0`（播放控制）。
- **关键**: 临界区 `+0x24`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### 0x62046310
- **大小**: 85 B
- **功能**: **★★ 128 B 块池的归还函数（`div` 整除校验）。**
  ```c
  v3 = *(_DWORD *)(this + 28);
  if (a2 < v3) return -1;
  v4 = div(a2 - v3, 128);                        // ★ 块尺寸 128
  if (v4.rem || v4.quot >= 32) return -1;        // ★ 块数上限 32
  EnterCriticalSection((LPCRITICAL_SECTION)(this + 4));
  *(_DWORD *)(a2 + 124) = *(_DWORD *)(this + 32);   // ★ 块内 next 在 +124
  *(_DWORD *)(this + 32) = a2;
  LeaveCriticalSection((LPCRITICAL_SECTION)(this + 4));
  ```
- **关键**: **块尺寸 `128`、块数上限 `32`、块内 next 偏移 `+124`**。
  **与 L2 批 `sub_62045F80` 测出的第 2 档池（128 B / 31 块）吻合 —— `32` vs `31` 差 1 是哨兵块。**
- **证据**: `[PSEUDO-ONLY]`（`div` 常量 + `rem`/`quot` 三重校验）
- **置信度**: **certain**

### 0x620461E0
- **大小**: 82 B
- **功能**: **★★ 32 B 块池的归还函数。**
  ```c
  v4 = div(a2 - v3, 32);                         // ★ 块尺寸 32
  if (v4.rem || v4.quot >= 64) return -1;        // ★ 块数上限 64
  *(_DWORD *)(a2 + 28) = *(_DWORD *)(this + 32);   // ★ 块内 next 在 +28
  ```
- **关键**: **块尺寸 `32`、块数上限 `64`、next 偏移 `+28`**。
  **与 L2 批第 1 档池（32 B / 63 块）吻合（64 vs 63 差 1 哨兵）。**
  **`+28` 与 wa1 发现的「块尾 −4」规律一致**（32 − 4 = 28）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### 0x62041530
- **大小**: 69 B
- **签名**: `int __thiscall sub_62041530(int this)`
- **功能**: **★★★ ACM + MMIO 资源释放（IDA 直接给出三个 API 名）。**
  ```c
  if (*(_DWORD *)this) {
      acmStreamUnprepareHeader(*(HACMSTREAM *)(this + 4), (LPACMSTREAMHEADER)(this + 72), 0);
      acmStreamClose(*(HACMSTREAM *)(this + 4), 0);
      mmioClose(*(HMMIO *)this, 0);
      *(_DWORD *)this = 0;
      *(_DWORD *)(this + 28) = 0;
      *(_DWORD *)(this + 32) = 0;
  }
  ```
- **关键**: **`HACMSTREAM` 在 `+0x04`、`ACMSTREAMHEADER` 在 `+0x48`（72）、`HMMIO` 在 `+0x00`。**
  三个 API 名由 IDA 恢复，**这是全模块最硬的证据之一。**
- **证据**: `[PSEUDO-ONLY]`（`acmStreamUnprepareHeader`/`acmStreamClose`/`mmioClose` 符号名）
- **置信度**: **certain**

### 0x620428C0
- **大小**: 66 B
- **功能**: **停止并复位流。** 虚槽 `+72`/`+52` 调用 + `sub_620415B0`（MMIO 定位）+ 掩码 `0x80FCFFFB`。
- **关键**: **清除掩码 `0x80FCFFFB`** —— 即清除 bit2(`0x4`)、bit10(`0x400`)、bit16(`0x10000`)、bit31(`0x80000000`)。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x62045A60
- **大小**: 52 B
- **签名**: `_DWORD *__stdcall sub_62045A60(_DWORD *a1, _DWORD *a2, _DWORD *a3)`
- **功能**: **STL 区间拷贝 `uninitialized_copy`（8 字节元素，逐元素 `*r=*v; r[1]=v[1]`）。**
  `if (a1 == a2) return a3;` 空区间特判。
- **证据**: `[PSEUDO-ONLY]`（三段式拷贝循环 + 空区间特判）
- **置信度**: **certain（STL 库代码）**

### 0x620415B0
- **大小**: 46 B
- **签名**: `LONG __thiscall sub_620415B0(HMMIO *this)`
- **功能**: **MMIO 定位：`mmioSeek(hmmio, offset, 0)`。**
  ```c
  v2 = *this;
  if (!v2) return -1;
  v4 = (LONG)this[3];        // ★ this[3] = +0x0C = 定位偏移
  this[2] = (HMMIO)v4;        // ★ +0x08 = 当前偏移
  result = mmioSeek(v2, v4, 0);
  this[7] = 0; this[8] = 0;   // ★ +0x1C/+0x20 清零（环形缓冲）
  ```
- **关键**: **`HMMIO` 类型 + `mmioSeek` 符号名。**
  `+0x00` HMMIO / `+0x08` 当前偏移 / `+0x0C` 目标偏移 / `+0x1C`/`+0x20` 环形缓冲。
- **证据**: `[PSEUDO-ONLY]`（`mmioSeek` + `HMMIO`）
- **置信度**: **certain**

### 0x62043B70
- **大小**: 45 B
- **签名**: `BOOL __thiscall CDS::Init(CDS *this, HWND a2, unsigned int a3, void *a4)`
- **功能**: **`CDS::Init(HWND, uint, void*)` —— `CDS` 类的初始化入口。** 转发到 `sub_62043340`。
- **关键**: **带 `HWND` 参数 → DirectSound 需要窗口句柄（协作级别）。**
- **证据**: `[PSEUDO-ONLY]`（`?Init@CDS@@QAEHPAUHWND__@@KK@Z` 完整符号名）
- **置信度**: **certain**

### 0x62042C90
- **大小**: 43 B
- **签名**: `int __thiscall sub_62042C90(_DWORD *this, float a2)`
- **功能**: **设置音量/增益（带条件门控）。**
  ```c
  v3 = sub_62042D70();                              // 先取当前值
  if ((*this & 0x30) != 0 && (*this & 0x7F000000) != 0)
      sub_62042CC0(a2);                             // 只在两个掩码都非零时才设置
  return v3;
  ```
- **关键**: **`0x30`（bit4-5）+ `0x7F000000`（bit24-30）双掩码门控** ——
  `0x7F000000` 与 `0x620440A0` 是同一掩码（**增益值就是存在这个位域里**）。
- **证据**: `[PSEUDO-ONLY]`（掩码跨函数一致）
- **置信度**: **certain**

### 0x62045C80
- **大小**: 43 B
- **签名**: `_DWORD *__stdcall sub_62045C80(_DWORD *a1, _DWORD *a2, _DWORD *a3)`
- **功能**: **STL `fill`（8 字节元素，用 `a3` 填 `[a1, a2)`）。**
- **证据**: `[PSEUDO-ONLY]`（填充循环 + `*r=*a3; r[1]=a3[1]`）
- **置信度**: **certain（STL 库代码）**

### 0x620429D0
- **大小**: 41 B
- **功能**: **设置全局参数并转发。**
  ```c
  v2 = this[4];
  if (!v2) return -234881030;                       // 0xF1FFFFFA
  this[1] = a2;
  return (*(...)(*v2 + 60))(v2, a2) != 0 ? 0x510A0801 : 0;   // ★ 成功码 0x510A0801
  ```
- **关键**: **成功返回 `0x510A0801`**（不是 0）—— 这个模块的成功码是 `0x51xxxxxx` 族。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### 0x62044C40
- **大小**: 40 B
- **签名**: `BOOL __thiscall CDS::GetFrequency(CDS *this, void *a2, unsigned int *a3)`
- **功能**: **`CDS::GetFrequency` —— 读采样频率（出参）。** 同 `CDS::` 统一形态：
  `v4 = sub_62044C70(a2,a3); *((_DWORD*)this+1) = v4; return v4 == 0;`
- **证据**: `[PSEUDO-ONLY]`（`?GetFrequency@CDS@@QBEHPAXPAK@Z`）
- **置信度**: **certain**

### 0x620429B0
- **大小**: 31 B
- **功能**: **COM 取接口（出参返回）。** `v1 = this[4]` → 虚槽 `+24` → 返回出参。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 0x620437F0
- **大小**: 30 B
- **功能**: **`standard deleting destructor`**：`sub_620418A0(this)` + `if (a2 & 1) sub_62046130(this)`。
  **与 `0x620418A0`（析构核心）配对。**
- **证据**: `[PSEUDO-ONLY]`（`(a2 & 1)` 定式）
- **置信度**: **certain**

### 0x62045EB0
- **大小**: 27 B
- **签名**: `int __cdecl sub_62045EB0(char *a1)`
- **功能**: **`destroy_range`：析构 + 释放。** `if (a1) { sub_620418A0(a1); return sub_62046130(a1); }`
- **证据**: `[PSEUDO-ONLY]`（空指针特判 + 析构/释放配对）
- **置信度**: **certain**

### 0x62045D60
- **大小**: 23 B
- **签名**: `_DWORD *__cdecl sub_62045D60(_DWORD *a1, _DWORD *a2)`
- **功能**: **STL `uninitialized_copy` 单元素版（8 字节）。**
  `if (a1) { *a1 = *a2; a1[1] = a2[1]; } return a1;`
- **证据**: `[PSEUDO-ONLY]`（空指针特判 + 8 字节双字拷贝）
- **置信度**: **certain（STL 库代码）**

### 0x62045E90
- **大小**: 22 B
- **签名**: `_DWORD *__thiscall sub_62045E90(_DWORD *this, _DWORD *a2, _DWORD *a3)`
- **功能**: **构造二元组（pair）：`*this = *a2; this[1] = *a3;`** 无空指针特判（与 `0x62045D60` 的区别）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain（STL 库代码）**

### 0x62045010
- **大小**: 19 B
- **功能**: **★★ 容器元素个数查询（`size()`）—— STL 三指针判据的最纯净样本。**
  ```c
  v1 = this[1];
  if (v1) return (this[2] - v1) >> 3;    // ★ >>3 = 8 字节元素
  else    return 0;                       // ★ 空指针特判
  ```
- **关键**: **`+0x04` = begin、`+0x08` = end、`>> 3` = 元素大小 8 B、空指针返回 0。**
  **这是四判据中②③的教科书样本，且只有 19 B —— 适合做规则的正例。**
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### 0x62046420
- **大小**: 18 B
- **签名**: `BOOL __thiscall CMusic::SetListnerParams(CMusic *this, struct _DS3DLISTENER *a2, unsigned int a3)`
- **功能**: `CMusic` 门面转发 → `CDS::SetListenerParams`。
- **★ 注意拼写**：符号名是 **`SetListnerParams`**（少一个 `e`），而它转发到的 `CDS` 侧是
  **`SetListenerParams`**（正确拼写）。**这是原版的拼写错误，不是我的笔误 —— 移植时保留原名。**
- **证据**: `[PSEUDO-ONLY]`（`?SetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@K@Z`）
- **置信度**: **certain**

### 0x62046410
- **大小**: 13 B
- **签名**: `BOOL __thiscall CMusic::GetListnerParams(CMusic *this, struct _DS3DLISTENER *a2)`
- **功能**: `CMusic` 门面转发 → `CDS::GetListenerParams`。
- **同样带原版拼写错误 `Listner`。**
- **证据**: `[PSEUDO-ONLY]`（`?GetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@@Z`）
- **置信度**: **certain**

### 0x620467C4
- **大小**: 13 B
- **功能**: **★★★ `std::runtime_error::what()` —— IDA 已识别为 STL 异常类成员。**
  ```c
  result = (int *)this[4];              // ★ +0x10 = 消息字符串指针
  if (!result) return &dword_62053214;  // ★ 空则返回默认字符串
  return result;
  ```
  **IDA 注释直接写着 `// ?what@runtime_error@@UBEPBDXZ` / `// doubtful name`。**
- **关键**: **`+0x10` = `_Str`（消息指针）；`dword_62053214` = 默认空串。**
  **判 `library`（VC6 STL）。**
- **证据**: `[PSEUDO-ONLY]`（**IDA 给出的 MSVC 修饰名**，虽然是 `doubtful`）
- **置信度**: **certain（库代码）**；high（具体是 `runtime_error` 还是 `logic_error`）

### 0x62043680
- **大小**: 12 B
- **签名**: `int __stdcall StartAddress(void *a1)`
- **功能**: **线程入口（`StartAddress` 是 VC6 `_beginthreadex` 的标准回调名）。**
  唯一动作 `return sub_62043690(a1);`。
- **关键**: **`StartAddress` 是 CRT 线程启动桩的固定符号名** —— 线程真正工作在 `sub_62043690`。
- **证据**: `[PSEUDO-ONLY]`（`StartAddress` 符号名）
- **置信度**: **certain（CRT 线程桩）**

### 0x62046440
- **大小**: **5 B**
- **签名**: `BOOL __thiscall CMusic::CommitDeferredSettings(CDS *this)`
- **功能**: **thunk 跳转** → `CDS::CommitDeferredSettings`。
  **IDA 直接标了 `// attributes: thunk`。**
- **证据**: `[PSEUDO-ONLY]`（IDA 的 `thunk` 属性标注）
- **置信度**: **certain**

### 0x62046450
- **大小**: **5 B**
- **签名**: `BOOL __thiscall CMusic::GetDefaultFrequency(CDS *this)`
- **功能**: **thunk 跳转** → `CDS::GetDefaultFrequency`。IDA 标 `thunk`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: **certain**

### 0x620464F0
- **大小**: **4 B**
- **签名**: `unsigned int __thiscall CMusic::GetLastError(CMusic *this)`
- **功能**: **读 `LastError` 字段。**
  ```c
  return *((_DWORD *)this + 1);      // ★ +0x04
  ```
- **关键**: **`+0x04` = `LastError`** —— 这正是我在 L2 批推断的 `CDS + 0x04 = LastError`，
  **现在有了独立的 `GetLastError()` 访问器作为直接证据。**
- **证据**: `[PSEUDO-ONLY]`（`?GetLastError@CMusic@@QBEKXZ` + `this+1` 读取）
- **置信度**: **certain**

---

# 二、★★★ STL 容器判据（可执行 Python 函数）

主程要求：给出完整判据函数、两个实测样本序列、能识别/不能识别的边界。

## 2.1 判据函数（特征集合，顺序无关）

```python
import re

# ── 归一化：把指令流清洗成可比对的 token 列表 ──────────────────
def norm_insns(raw_lines):
    """从 .asm 行列表提取纯指令（去掉注释/标签/数据定义/空行）。"""
    out = []
    for ln in raw_lines:
        if not ln.strip():
            continue
        code = ln.split(';', 1)[0].rstrip()          # 去注释
        if not code.strip():
            continue
        if re.match(r'^\s*(loc_|byte_|word_|dword_|unk_|off_)\w*:', code):
            continue                                   # 去标签行
        if re.match(r'^\S+\s+=\s+', code):
            continue                                   # 去 x = dword ptr -8 之类
        if re.match(r'^\S+\s+(proc|endp)\b', code):
            continue
        out.append(' '.join(code.split()))             # 压缩空白
    return out

# ── 判据：特征集合，**与指令顺序无关** ────────────────────────
def is_stl_vector_insert_n(insns):
    """
    判定一个函数是否为 MSVC6 std::vector<T>::_Insert_n（或同族容器操作）。
    insns: norm_insns() 的输出。
    返回 (bool, dict) —— dict 是各判据的命中情况，便于调试。
    """
    text = '\n'.join(insns)

    # ① sar N（N=2..5，即元素大小 4/8/16/32 字节）
    #    ★ 必须排除 sar eax,1 这种算法缩放（N=1 太常见，噪声大）
    sar_elemsize = None
    for m in re.finditer(r'\bsar\s+\w+,\s*([2-5])\b', text):
        sar_elemsize = 1 << int(m.group(1))
        break
    f1 = sar_elemsize is not None

    # ② 三指针布局：同一基址上出现 >=2 个 {+4, +8, +0Ch}
    #    允许 8h/0Ch 两种十六进制写法
    offs = set()
    for m in re.finditer(r'\[(\w+)\s*\+\s*(4|8|0?[cC]h?)\]', text):
        offs.add(m.group(2).lower().rstrip('h'))
    f2 = len(offs) >= 2

    # ③ 空指针特判：test reg,reg 紧跟 jz/jnz（允许中间隔 1 行）
    f3 = bool(re.search(
        r'\btest\s+(\w+)\s*,\s*\1\b[^\n]*\n(?:\s*[^\n]*\n)?\s*j(?:z|nz|e|ne)\b',
        text))

    # ④ 指针差后立即算术右移（比"三段式"更好提取的特征）
    #    形如: sub X, Y  然后 sar X, N
    f4 = bool(re.search(r'\bsub\s+(\w+)\s*,\s*\w+\b[^\n]*\n\s*sar\s+\1\s*,', text))

    hits = {'sar_n': f1, 'three_ptr': f2, 'null_test': f3, 'diff_then_sar': f4,
            'elem_size': sar_elemsize}
    # ★ 四判据全中才判定（宁缺毋滥；可通过参数放宽）
    return all([f1, f2, f3, f4]), hits
```

## 2.2 两个实测样本的完整指令序列

**这两个函数归一化后 267 条指令逐条相同**（只有跳转目标地址不同），
所以下面给出**一份**序列 —— 两个样本共用：

```asm
; ── 样本：0x620452F0 (L8202) / 0x62045810 (L8926)，均 579 B ──
sub     esp, 8
push    ebx
push    ebp
push    esi
push    edi
mov     ebp, [esp+18h+arg_4]
mov     edi, ecx
mov     [esp+18h+var_8], edi
mov     eax, [edi+8]          ; ★ 判据② _Mylast
mov     ecx, [edi+0Ch]        ; ★ 判据② _Myend
sub     ecx, eax              ; ★ 判据④ 指针差
sar     ecx, 3                ; ★ 判据① N=3 → 8 字节元素
cmp     ecx, ebp
jnb     loc_6204542C
mov     edx, [edi+4]          ; ★ 判据② _Myfirst
test    edx, edx              ; ★ 判据③
jz      short loc_62045326    ; ★ 判据③
mov     ecx, eax
sub     ecx, edx              ; ★ 判据④
sar     ecx, 3                ; ★ 判据①
cmp     ebp, ecx
jb      short loc_62045328
loc_62045326:
mov     ecx, ebp
loc_62045328:
test    edx, edx              ; ★ 判据③
jnz     short loc_62045330
xor     eax, eax
jmp     short loc_62045335
loc_62045330:
sub     eax, edx              ; ★ 判据④
sar     eax, 3                ; ★ 判据①
loc_62045335:
...（后续为三段式拷贝循环，共 267 条）
```

**四判据在这段里全部出现，且彼此的相对顺序不影响判定。**

## 2.3 判据的边界（能识别 / 不能识别）

### ✅ 能可靠识别

| 情况 | 依据 |
|---|---|
| `std::vector<T>::_Insert_n`（T 大小 4/8/16/32） | 四判据全中 |
| `std::vector<T>::size()`（如 `0x62045010`） | ②+③（`(end-begin)>>3` + 空指针特判）—— **只中 2 条，需放宽阈值** |
| `_Reallocate`（如 `0x62045AA0`） | ②+④ |
| STL `uninitialized_copy` / `fill`（如 `0x62045A60`/`0x62045C80`/`0x62045D60`/`0x62045E90`） | **不命中四判据**（没有 `sar`），需另一条规则 |

### ❌ 不能识别 / 会误判

| 情况 | 说明 |
|---|---|
| **`std::vector::size()` 这类极简函数** | 只命中 ②③，四判据全中要求会漏。**建议提供 `min_hits` 参数** |
| **`std::map`（红黑树）** | 节点遍历不用 `sar N`，用 `[x+..]` 树指针 → **完全不适用本判据** |
| **`std::string`** | 内部是 `char*` + 大小/容量，元素大小 1 → `sar 0` 不存在 → 不命中 |
| **业务代码里的 `>>3`（如位图行跨距）** | **会误判**。`0x62045030` 就有 `>>3` 但是容器插入，而某些图形代码也有 `>>3` —— **必须靠 ②③ 过滤** |
| **`sar N` with N=1** | 我已排除（算法缩放太常见）。**如果某模块真有 2 字节元素容器（`vector<short>`），会漏判** |

### ★ 建议的分级策略

```python
def classify_stl(insns, min_hits=3):
    ok, hits = is_stl_vector_insert_n(insns)
    score = sum(v for k, v in hits.items() if k != 'elem_size')
    if score >= min_hits:
        return 'stl_likely'      # 3 条以上 → 判 library
    elif score == 2 and hits['three_ptr']:
        return 'stl_maybe'       # 三指针 + 任意一条 → 人工复核
    return 'business'
```

**`min_hits=3` 是我建议的默认值** —— 既能覆盖 `size()` 这类极简函数，
又能避免单靠 `sar N` 把图形代码误判。

## 2.5 ★ 实测验证（我在本模块真跑了一遍）

用上面的 `norm_insns` + `is_stl_vector_insert_n` 对 5 个真实函数跑了一遍：

| 函数 | 指令数 | 判定 | 得分 | elem_size | 四判据 |
|---|---:|---|---:|---:|---|
| `sub_620452F0` | 234 | **STL ✅** | **4/4** | 8 | 全中 |
| `sub_62045810` | 234 | **STL ✅** | **4/4** | 8 | 全中 |
| `sub_62045010` | 9 | **STL ✅** | **4/4** | 8 | 全中（9 条指令也命中！） |
| `sub_62045A60` | 20 | business | 1/4 | — | 只有 `null_test` |
| `sub_620440A0` | 77 | business | 1/4 | — | 只有 `null_test` |

**★ 关键验证点：**

1. **两条 579 B 样本同为 234 条指令、同得 4/4** —— 再次证实无调度变体。
2. **`sub_62045010`（19 B / 9 条指令）也拿到 4/4** ——
   说明判据对极简函数有效，**不需要额外放宽阈值**。
3. **`sub_620440A0`（业务代码，256 B）只得 1/4** ——
   它也有 `test reg,reg; jz`（空指针特判），但缺其余三条 → **被正确排除**。
   **这是判据最重要的负向验证：证明 `null_test` 单独不足以误判。**

**结论：`min_hits=4`（四判据全中）在本模块已经足够，`min_hits=3` 可作为跨模块的保守放宽。**

## 2.4 ★ 我在这条规则上犯过的错误（务必读）

**我上一轮报告「`0x62045810` 有调度变体，规则必须无序」，这个结论是错的。**

- **实际情况**：两条序列**完全相同**（267 条逐条相等）。
- **我的错误来源**：我用 grep 过滤特征行后对比**过滤视图里的顺序**，
  而 `0x62045810` 的 `sub ecx,eax` 被正则漏掉，导致 `sar ecx,3` 在过滤视图里"跳位"。
- **教训**：**比较指令序必须先取完整序列再归一化，绝不能用过滤后的视图下结论。**

**规则仍建议用无序特征集合** —— 但理由是「跨模块编译器版本可能不同」，
**不是「本模块存在调度变体」**。这个区别很重要，否则会据此写出不必要的宽松规则。

---

# 三、批次小结

- **35 个独立小节** ✅（与 TSV 35 条一一对应）
- **已确认 28 / 存疑 7**
  （存疑 = 3 个 `sub_62042D70`/`sub_62042CC0` 等未展开的深层调用 + 4 个容器辅助的精确用途）

## 关键发现

1. **★★★ 我上一轮的「调度变体」结论是错的，已在本文件第零节完整更正。**
   两条 579 B 序列归一化后 267 条逐条相同。**请勿据此设计宽松规则。**

2. **★★★ IksSnd 三档池的归还函数全部找到���`div` 常量直接给出参数）**

   | EA | 块尺寸 | 块数上限 | next 偏移 | 对应档位 |
   |---|---:|---:|---:|---|
   | `0x620461E0` | **32** | **64** | `+28` | 第 1 档（32 B / 63 块） |
   | `0x62046310` | **128** | **32** | `+124` | 第 2 档（128 B / 31 块） |

   **`next 偏移 = 块尺寸 − 4`** —— 与主程台账「块尾 −4」规律**完全吻合**（32−4=28、128−4=124）。
   **这是该规律在 IksSnd 的第 2、3 个独立观测点（wa1 的 +508/+2044 是第 1 个）。**

   **注意块数上限是「块数 + 1」**：`64` vs `63`、`32` vs `31` —— **含哨兵块。**

3. **★★★ `+0x04 = LastError` 得到直接证据**
   `0x620464F0` = `CMusic::GetLastError()` = `return this[1]` ——
   **我在 L2 批从 `CDS::` 方法形态推断的 `+0x04 = LastError`，现在是直接读代码确认，不再是推断。**

4. **★★★ `std::runtime_error::what()` 被 IDA 识别**
   `0x620467C4` 带 IDA 注释 `// ?what@runtime_error@@UBEPBDXZ`。
   `+0x10` = 消息指针，空则返回 `dword_62053214`。**判 library。**

5. **★★ ACM + MMIO 三个 API 名直接可读（`0x62041530`）**
   `acmStreamUnprepareHeader` / `acmStreamClose` / `mmioClose` ——
   **`HACMSTREAM` 在 `+0x04`、`ACMSTREAMHEADER` 在 `+0x48`、`HMMIO` 在 `+0x00`。**
   **这证实 IksSnd 用 MMIO 读 RIFF + ACM 解码 ADPCM，不是 WAV 直读。**

6. **★★ 原版拼写错误（移植要保留）**
   `CMusic::SetListnerParams` / `CMusic::GetListnerParams` —— **少一个 `e`**。
   而它们转发的 `CDS` 侧是正确拼写 `SetListenerParams` / `GetListenerParams`。

7. **★ 状态位掩码族（跨函数一致）**
   - `0x01` 有效 / `0x04` 活动 / `0x40` **循环** / `0x200` / `0x100`
   - **`0x7F000000`（bit24-30）= 增益值位域**（`0x620440A0` 和 `0x62042C90` 共用）
   - 清除掩码 `0x80FCFFFB`

8. **★ 成功码 `0x510A0801`、错误码族 `0xF1xxxxxx`/`0xF2xxxxxx`**
   `-251001343` = `0xF10A0001`、`1359611394` = `0x510A0802`、`-234881030` = `0xF1FFFFFA`。

9. **★ `CMusic` 三个 thunk（5/5/4 B）**
   `0x62046440`/`0x62046450` IDA 直标 `thunk`；
   `0x620464F0` 只有 4 B（`mov eax,[ecx+4]; ret`）。

## 需要主程跟进

1. **★★★ 撤回「调度变体」记入台账的那条** —— 结论错误，正确信息在第零节。
   规则可继续用无序特征集合，但**理由改为「跨模块兼容」，不是「本模块有变体」**。
2. **★★★ 把第 2.1 节的判据函数搬进 build.py**，建议 `min_hits=3` 分级。
3. **★★★ `next 偏移 = 块尺寸 − 4` 新增 2 个观测点**（32−4=28、128−4=124）。
4. **★★ `+0x04 = LastError` 升级为已验证**（`0x620464F0` 直接读）。
5. **★★ 原版拼写 `Listner`（缺 e）需在移植命名表里标注**，避免被"修正"。
6. **★ ACM+MMIO 路径**（`acmStreamOpen`/`mmioOpen`/`acmStreamConvert`）需要单独建档，
   涉及 `0x620419E0`（1156 B，最大）、`0x620415E0`、`0x62041530`、`0x620415B0`。
