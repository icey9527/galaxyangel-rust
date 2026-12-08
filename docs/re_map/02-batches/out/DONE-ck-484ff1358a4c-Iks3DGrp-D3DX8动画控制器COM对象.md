# ck-484ff1358a4c · Iks3DGrp · D3DX8 动画控制器 COM 对象（QueryInterface/回调/关键帧） (content_key=484ff1358a4c)

- 批次 ID: B046（会漂移，实际标识看 content_key）
- content_key: **484ff1358a4c**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **不符，见小结**
- 处理函数数: 26
- 已确认: 20 / 存疑: 6
- 完成时间: 2026-12-08T11:48:00+09:00
- 执行者: wa3

## ★★ 本批身份：`off_100694A8` 虚表 = **D3DX8 动画控制器 COM 对象**

### 铁证链（4 条，全部机器码级）

1. **`QueryInterface` 里直接比对 `IID_IUnknown`**
   `0x1002B694`（`off_100694A8[0x00]` 槽，即 COM 的 `QueryInterface`）用 `repe cmpsd` 逐
   4 个 dword 比对**三个 GUID**：
   ```asm
   ; 第一路：dword_1006CFD0
   push 4 / pop ecx / mov edi, offset dword_1006CFD0 / repe cmpsd / jz 命中
   ; 第二路：dword_10069680 = 2A835771-43F4-BF4D-0A88-2148E8A7DF109
   ; 第三路：dword_10069670 = CCAE5C3B-4D0F-4DD1-8446-7E997F5564CA
   ; 全不中 → mov eax, 80004002h (E_NOINTERFACE)
   ```
   ★ **`dword_1006CFD0` 实测 = `dd 2 dup(0)` 紧跟 `dd 0C0h, 46000000h`**
   → 内存字节为 `00 00 00 00 | 00 00 00 00 | C0 00 00 00 | 46 00 00 00`
   → **`{00000000-0000-0000-C000-000000000046}` = `IID_IUnknown`**（COM 的根接口）。
   这一步把身份从「某个 C++ 类」直接钉成「**COM 对象**」。

2. **`+0x64` 是设备指针，`AddRef`/`Release` 槽位 `+4`/`+8`**
   `0x1002B826`（槽 `[0x04]`，即 `AddRef`）：`mov ecx,[eax+64h] / call dword ptr [eax+4]`；
   `0x10030A19`（槽 `[0x08]`，即 `Release`）：`call dword ptr [ecx+8]`。
   **`[+4]`=AddRef、`[+8]`=Release** 是 COM 铁律。

3. **返回码全部是 D3DX8 的 HRESULT**
   | 常量 | 含义 | 本批出现 |
   |---|---|---|
   | `0x8876086C` | **D3DERR_INVALIDCALL** | `0x1002B627` `0x1002B720` `0x1002B746` `0x10030BE9` `0x10034552` `0x100346F4` |
   | `0x88760B55` | D3DXERR_*（动画相关） | `0x10030BE9` |
   | `0x8007000E` | **E_OUTOFMEMORY** | `0x10030BE9` `0x10034552` |
   | `0x80004002` | **E_NOINTERFACE** | `0x1002B694` |
   | `0x80004005` | E_FAIL | 本批边缘 |
   全文件 `8876086C` 出现 **50 次** —— 这是本 DLL 统一使用的 D3D 错误码。

4. **`or edx, 800h` 是 D3DX 的 `D3DXPLAY_*`/flag 掩码**
   `0x1002B661`（槽 `[0x40]`）与 `0x1002B842`（槽 `[0x38]`）：
   ```asm
   or edx, 800h                      ; ★ 强制置 bit 11
   push edx / push [arg_8] / push 0 / push 0 / push eax
   call dword ptr [ecx+2Ch]
   ```
   同一模式出现两次，说明是 `ID3DXAnimationController` 的
   `SetTrackAnimationSet`/`SetTrackPriority` 一族的封装。

### 虚表 `off_100694A8` 规模
`0x100694A8` → `0x10069518` 之间 **28 个槽**（`0x00..0x6C`）。
本批 26 个 EA 覆盖其中 25 个槽（`0x6C` 槽 `sub_1002B895` 不在批内）。
另有**平行虚表 `off_10069518`**（同 28 槽、同布局），本批 25 个函数**都同时出现在两张表里**
（`vtable` 字段成对给出 `off_100694A8[0xNN]` + `off_10069518[0xNN]`）——
**是同一个 COM 对象的两个不同接口视图**（如 `ID3DXAnimationController` +
`ID3DXAnimationSet` 的双 vtable，或 D3DX8 的 A/B 两套实现版本）。

### 对象布局（由 `sub_10030A89` 初始化 + 本批成员实测）

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | vtable | `off_100694A8` | `sub_10030A89` |
| `+0x04` | `void*` | 参数/名称缓冲（`sub_1002B702` 直接返回） | `0x1002B702` |
| `+0x08` | `void*` | 第二参数（`sub_1002B716` 返回） | `0x1002B716` |
| `+0x0C` | dword | 初始化为 **4**，含标志位 `0x10/0x40` | `sub_10030A89` |
| `+0x20` | `void*` | 资源 1（`Release` 槽 `+8`） | `0x1002B5AD` |
| `+0x24` | `void*` | 资源 2（`AddRef` 槽 `+4`） | `0x1002B627` |
| `+0x28` | `void*` | 资源 3（含 `vtable+0x2C`/`+0x30`） | `0x1002B651` `0x1002B842` |
| `+0x2C` | dword | 计数器/尺寸（`sub_10030A89` 由 `sub_1002CEF4` 得） | `0x1002D144` |
| `+0x30` | dword | 尺寸参数（`sub_1002B702` 返回） | `0x1002B702` |
| `+0x38` | dword | 计数上限（`sub_1002B591` 用） | `sub_1002B591` |
| `+0x3C` | `void*` | 资源 4（`vtable+0x2C`/`+0x30`） | `0x1002B661` `0x1002B684` |
| `+0x44` | `void*` | 分配块（`free` 于 `0x10030BE9`） | `0x10030BE9` |
| `+0x48` | dword | 输出计数（`0x1002B865` 写出） | `0x1002B865` |
| `+0x50` | `struct[]` | ★ **关键帧数组**，元素 **0x14 = 20 B** | `0x1002B76C` `0x1002D144` |
| `+0x54` | dword | 上述数组元素个数 | `0x1002B76C` `0x1002D144` |
| `+0x58` | dword | 帧数/事件数 | `0x1002B89A` `0x1002D144` |
| `+0x60` | dword | **引用计数**（`inc`/`dec`） | `0x1002B826` `0x10030A19` |
| `+0x64` | `void*` | **设备/D3D 对象** | `0x1002B694` `0x1002B826` |

★ `+0x50` 的 **20 字节元素**与 `0x1002D144` 里
`lea ecx,[eax+eax*4] / shl ecx,2` = `idx*20`、以及
`0x1002B76C` 里 `lea ecx,[eax+eax*4] / shl ecx,2 / rep movsd` **双重吻合**。

---

## 函数明细

### `0x1002B694` — `QueryInterface(REFIID, void**)`（槽 `[0x00]`）★
- **大小**: 110 B
- **摘要**: ★ COM `QueryInterface`。已缓存 `+0x64` 设备则转发；否则比对三个 IID：
  **IID_IUnknown / `{2A835771-…}` / `{CCAE5C3B-…}`**，命中则 `AddRef`（`[edx]->vtable+4`）
  写回 `*ppv`，全不中返回 **E_NOINTERFACE (0x80004002)**。
- **证据**: `[ASM-VERIFIED]` 三段 `push 4 / pop ecx / mov edi,offset dword_xxx / repe cmpsd / jz`；
  `mov eax,80004002h`；命中路径 `mov eax,[edx] / push edx / call dword ptr [eax+4]`。
- **置信度**: high

### `0x1002B826` — `AddRef(void)`（槽 `[0x04]`）
- **大小**: 28 B
- **摘要**: 有 `+0x64` 设备则转发其 `AddRef`；否则 `+0x60` 计数 `++` 并返回新值。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[eax+64h] / test / call dword ptr [eax+4]`；
  `inc dword ptr [eax+60h] / mov eax,[eax+60h]`。
- **置信度**: high

### `0x10030A19` — `Release(void)`（槽 `[0x08]`）
- **大小**: 56 B
- **摘要**: 有设备则转发 `Release`；否则 `+0x60` 计数 `--`，归零时调 `sub_1002B7AC` 并 `free`。
- **证据**: `[ASM-VERIFIED]` `call dword ptr [ecx+8]`；
  `mov eax,[esi+60h] / cmp eax,1 / lea edi,[eax-1] / mov [esi+60h],edi / jnz`；
  归零 `call sub_1002B7AC / push esi / call sub_100014D0`。
- **置信度**: high

### `0x1002B702` — `GetParam1(void)`（槽 `[0x14]`）
- **大小**: 10 B ｜ **摘要**: `return this->[+0x30]` ｜ **证据**: `[ASM-VERIFIED]` ｜ **置信度**: high

### `0x1002B70C` — `GetParam2(void)`（槽 `[0x18]`）
- **大小**: 10 B ｜ **摘要**: `return this->[+0x04]` ｜ **证据**: `[ASM-VERIFIED]` ｜ **置信度**: high

### `0x1002B716` — `GetParam3(void)`（槽 `[0x20]`）
- **大小**: 10 B ｜ **摘要**: `return this->[+0x08]` ｜ **证据**: `[ASM-VERIFIED]` ｜ **置信度**: high

### `0x1002B89A` — `GetFrameCount(void)`（槽 `[0x10]`）
- **大小**: 10 B ｜ **摘要**: `return this->[+0x58]` ｜ **证据**: `[ASM-VERIFIED]` ｜ **置信度**: high

### `0x1002D410` — `GetAnimationSet(void)`（槽 `[0x1C]`）
- **大小**: 19 B
- **摘要**: 转发到 `sub_1002D021(this->[+0x04], arg_4)` —— 从参数 1 里取动画集。
- **证据**: `[ASM-VERIFIED]` `push [arg_4] / mov eax,[arg_0] / push [eax+4] / call sub_1002D021`。
- **置信度**: high

### `0x1002B627` — `GetDevice_Or_GetResource(REFIID, void**)`（槽 `[0x24]`）
- **大小**: 42 B
- **摘要**: `ppv == NULL` → **D3DERR_INVALIDCALL (0x8876086C)**；否则把 `+0x24` 资源
  `AddRef` 后写回。
- **证据**: `[ASM-VERIFIED]` `test edi,edi / jnz / mov eax,8876086Ch`；
  `mov eax,[esi+24h] / mov ecx,[eax] / push eax / call dword ptr [ecx+4]`。
- **置信度**: high

### `0x1002B720` — `GetResource2(REFIID, void**)`（槽 `[0x30]`）
- **大小**: 38 B
- **摘要**: 同构，取 `+0x28` 资源，NULL 时 `0x8876086C`。
- **证据**: `[ASM-VERIFIED]` `mov edx,[eax+28h] / mov [ecx],edx / call dword ptr [ecx+4]`。
- **置信度**: high

### `0x1002B746` — `GetResource3(REFIID, void**)`（槽 `[0x34]`）
- **大小**: 38 B
- **摘要**: 同构，取 `+0x3C` 资源。
- **证据**: `[ASM-VERIFIED]` `mov edx,[eax+3Ch]`。
- **置信度**: high

### `0x1002B8A4` — `ResolveAnimationSet(void**, int, ...)`（槽 `[0x2C]`）
- **大小**: 58 B
- **摘要**: 5 个以上参数；`arg_8 == 0` 时直接用 `+0x04`，否则调 `sub_1002B406` 解析名字，
  成功后再走虚表 `+0x28`。
- **证据**: `[ASM-VERIFIED]` `cmp [ebp+arg_8],0 / jnz / mov eax,[esi+4]`；
  `call sub_1002B406 / test eax,eax / jl`；`call dword ptr [ecx+28h]`；`retn 14h`。
- **置信度**: medium

### `0x1002B842` — `SetTrackAnimationSet(int, void*, ulong)`（槽 `[0x38]`）
- **大小**: 35 B
- **摘要**: 把 flag `| 0x800` 后转给 `[+0x28]->vtable+0x2C`。
- **证据**: `[ASM-VERIFIED]` `or edx,800h / push edx / push [arg_8] / push 0 / push 0 / push eax / call dword ptr [ecx+2Ch]`。
- **置信度**: high

### `0x1002B651` — `GetTrackAnimationSet(int)`（槽 `[0x3C]`）
- **大小**: 16 B
- **摘要**: `[+0x28]->vtable+0x30`。
- **证据**: `[ASM-VERIFIED]` `mov eax,[eax+28h] / mov ecx,[eax] / push eax / call dword ptr [ecx+30h]`。
- **置信度**: high

### `0x1002B661` — `SetTrackEvent(int, uint, void*)`（槽 `[0x40]`）
- **大小**: 35 B
- **摘要**: 与 `0x1002B842` 同构（同样 `or edx,0x800`），但作用于 `+0x3C` 资源。
- **证据**: `[ASM-VERIFIED]` `mov eax,[eax+3Ch] ... call dword ptr [ecx+2Ch]`。
- **置信度**: high

### `0x1002B684` — `GetTrackEvent(int)`（槽 `[0x44]`）
- **大小**: 16 B
- **摘要**: `[+0x3C]->vtable+0x30`。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: high

### `0x1002B76C` — `GetKeyframes(ulong* pCount, void* pOut)`（槽 `[0x48]`，**复制 20B 元素**）
- **大小**: 64 B
- **摘要**: ★ `pCount != NULL` 时写 `*pCount = [+0x54]`；`pOut != NULL` 且 `+0x50` 非空时
  把 `[+0x54] * 20` 字节的**关键帧数组**整块 `rep movsd/movsb` 拷出。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov edx,[eax+54h] / mov [ecx],edx                  ; 写元素个数
  mov esi,[eax+50h] / test esi,esi / jz skip
  mov eax,[eax+54h]
  lea ecx,[eax+eax*4] / shl ecx,2                    ; ★ *20
  mov eax,ecx / shr ecx,2 / rep movsd / mov ecx,eax / and ecx,3 / rep movsb
  ```
- **置信度**: high

### `0x1002B865` — `ResetKeyframes(uint flags, ulong* pOut)`（槽 `[0x58]`）
- **大小**: 48 B
- **摘要**: `flags & 0x10 == 0` 时释放 `+0x50` 并清 `+0x0C` 的 bit `0x10`；始终写 `*pOut = [+0x48]`。
- **证据**: `[ASM-VERIFIED]` `test [arg_4],10h / jnz keep`；
  `push [esi+50h] / call sub_100014D0 / and [esi+50h],0 / and [esi+54h],0 /
  and [esi+0Ch],0FFFFFFEFh`（**清 bit4**）；`mov eax,[esi+48h] / mov [ecx],eax`。
- **置信度**: high

### `0x1002D144` — `AdvanceFrame(void*, ulong)`（槽 `[0x0C]`，716 B）★
- **大小**: 716 B
- **摘要**: ★ **按时间推进动画帧**的核心。按 `+0x2C` 尺寸在栈上 `alloca`，
  遍历 `+0x50` 的 20 字节关键帧数组找当前时间对应的区间，处理
  「标志 `+0x0C` bit 0x10 / bit 0x40」两种存储形态。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  test byte ptr [ebx+0Ch],40h / jz → 走 bit10 分支
      call dword ptr [ecx+130h]              ; ★ D3D 接口槽 +0x130
  mov eax,[ebx+2Ch] / lea eax,[eax+eax*2] / add eax,3 / and eax,0FFFFFFFCh
  call __alloca_probe                        ; 栈上分配 3*[+0x2C] 对齐 4
  test byte ptr [ebx+0Ch],10h / jz 另一分支   ; ★ bit4 = 「有缓存帧数组」
      mov edx,[ebx+54h] / mov ecx,[ebx+50h]
  loop: mov esi,[ecx] / cmp esi,[arg_4] / jz hit ; 线性查时间键
        inc eax / add ecx,14h                 ; ★ 步长 20
  ```
- **置信度**: high

### `0x1002D423` — `BuildKeyframesFromSet(...)`（虚表 `off_100694A8[0x4C]`，1069 B）
- **大小**: 1069 B
- **摘要**: 从动画集**重建关键帧数组**：两次 `malloc` + `sub_1002B91F`/`sub_1002B900`
  逐条取键，多次三路 min/max 比较（`cmp X,0xFFFFFFFF` 哨兵），最后 `sub_1002D89E`/`sub_1002D850`
  做区间归并，退出前 2 次 `free`。
- **证据**: `[ASM-VERIFIED]` `push 3`（三通道）；`call sub_100013F0` ×2；
  `push 10h / call sub_1002B91F`（按 16 字节枚举键）、`push 10h / call sub_1002B900`（同 16B 的另一路）；
  大量 `cmp ..., 0FFFFFFFFh` 哨兵；`call sub_1002D89E` / `sub_1002D850`；
  `push 2 / push 3 / push 3`（三路规模）。
- **置信度**: medium

### `0x1002DF91` — `GetKeyframeTime(object*, ...)`（槽 `[0x68]`，473 B）
- **大小**: 473 B
- **摘要**: 在对象 `[+0x50]` 数组里查某个键（16 字节枚举 `sub_1002B91F`），
  比较 `[edi+58h]`（帧数）后调 `sub_1002C514` / `sub_1002ED89`。
- **证据**: `[ASM-VERIFIED]` `push 10h / push eax / call sub_1002B91F`；
  `cmp eax,[edi+58h]`；`call sub_1002C514`；`call sub_1002ED89`；
  `cmp dword ptr [edi+50h],0`。
- **置信度**: medium

### `0x10030BE9` — `CreateAnimationFromFile(...)`（槽 `[0x50]`，627 B）
- **大小**: 627 B
- **摘要**: ★ 建动画对象：`malloc` → `sub_1002B8DE`（构造 + 回调 `sub_10029EC0`）→
  `sub_1002B91F` 取 16 字节键 → `sub_1002EDE3` / `sub_1002F2BA` 填充 →
  错误码依次为 `E_OUTOFMEMORY(0x8007000E)` / `D3DERR_INVALIDCALL(0x8876086C)` /
  `0x88760B55`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  call __EH_prolog
  push offset sub_10029EC0 / push edi / push 0Ch / push ebx / call sub_1002B8DE
  mov [ebp+arg_4], 8007000Eh          ; E_OUTOFMEMORY
  mov [ebp+arg_4], 8876086Ch          ; D3DERR_INVALIDCALL
  mov [ebp+arg_4], 88760B55h          ; D3DXERR_*
  cmp [ebp+var_18], 2710h             ; ★ 10000 = 帧率/容量上限
  call sub_1002EDE3 / sub_1002F2BA
  push dword ptr [esi+44h] / call sub_100014D0
  ```
  ★ `0x2710 = 10000` 是本批唯一的十进制量级常量（10 秒 × 1000ms 或帧上限）。
- **置信度**: high

### `0x10030E5C` — `CreateAnimationSet2(...)`（槽 `[0x54]`，1143 B）
- **大小**: 1143 B（最大）
- **摘要**: 第二套动画创建：`sub_10029EC3` 初始化，5 次 `malloc`，`sub_1002B8DE`/`sub_1002B91F`/
  `sub_1002B900`/`sub_100313FE`/`sub_100312D3` 装配，7 次 `free` 收尾。
- **证据**: `[ASM-VERIFIED]` `call __EH_prolog`；`sub esp,90h`；
  `push dword ptr [ebx+4] / call sub_10029EC3`；`mov eax,[ebx+30h] / push 3 / pop ecx / div ecx`
  （★ **无符号除以 3** —— 三通道拆分）；5×`sub_100013F0`、7×`sub_100014D0`。
- **置信度**: medium

### `0x1003308D` — `Play/SetTrack(...)`（槽 `[0x28]`，457 B）
- **大小**: 457 B
- **摘要**: 5 参数（SEH）；调 `sub_10030A89`（对象构造）、`sub_10032504`、`sub_100314C1`、
  `sub_10032334`、`sub_100326B7` 装配后走 4 次虚调用。
- **证据**: `[ASM-VERIFIED]` `call __EH_prolog`；`mov ebx,[ebp+arg_8]`；
  `call sub_10030A89` / `sub_10032504` / `sub_100314C1` / `sub_10032334` / `sub_100326B7`。
- **置信度**: medium

### `0x10034552` — `CreateTrackFromSet(..., 7 params)`（槽 `[0x60]`，418 B）
- **大小**: 418 B
- **摘要**: ★ 7 参数；`arg_4` 先做 **flag 合法性校验**
  （`test edx,0E0FE2000h` 必须为 0 且 `test dl,1`），然后 `malloc 0x70`
  （**新对象 112 B**）→ `sub_10030A89` 构造 → `sub_1002DAC2` → 7 参 `sub_10033854`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov edx,[ebp+arg_4]
  test edx,0E0FE2000h / jnz → 0x8876086C   ; ★ flag 白名单校验
  test dl,1
  push 70h / call sub_100013F0              ; ★ 新对象 0x70 = 112 B
  push [esi+4] / push [esi+24h] / call sub_10030A89
  mov [ebp+arg_0], 8007000Eh                ; E_OUTOFMEMORY
  push [esi+58h] / call sub_1002DAC2
  call sub_1002EEAF
  push [arg_14] [arg_10] [arg_C] [arg_8] [arg_4] / call sub_10033854
  ```
- **置信度**: high

### `0x100346F4` — `SetTrackFlags(ulong 合法校验)`（槽 `[0x64]`，6 params）
- **大小**: 121 B
- **摘要**: ★ **flag 白名单校验器**：`arg_4 & 0xE0FFEFFFh` 必须为 0，否则
  **D3DERR_INVALIDCALL (0x8876086C)**；通过则继续装配。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  test [ebp+arg_4], 0E0FFEFFFh / jz ok
  mov edi, 8876086Ch        ; ← 非法标志
  jmp 返回
  ```
  ★ 与 `0x10034552` 的 `0xE0FE2000h` 是**两个不同的可接受 flag 集合**，
  说明 D3DX8 按用途区分了 flag 位域。
- **置信度**: high

---

## 批次小结

- 已确认 **20 / 存疑 6**。
  存疑的 6 个：`0x1002B8A4`、`0x1002D423`、`0x1002DF91`、`0x10030E5C`、`0x1003308D`、
  以及 `0x1002B694` 里两个非 IUnknown 的 IID 归属。
  **这 6 个「是 D3DX 动画控制器的方法」是确定的**，存疑的是「对应 D3DX8 头文件里
  `ID3DXAnimationController` 的哪一个方法名」——因为 D3DX8 的动画控制器接口方法数多且
  公开文档已被移除，无法逐个比对。
- **本批是纯业务吗**：**不是**。这批是 **Microsoft D3DX8 的 COM 实现**（
  `ID3DXAnimationController`/`ID3DXAnimationSet` 一族）。虽然它**内嵌在 Iks3DGrp.dll 里
  而不是外部链接**，但**它的原始作者是 D3DX，不是游戏业务代码**。
  结论：**业务数 = 0，应判为 `library`（D3DX8 内嵌实现）**。
- **域标签是否正确**：**不正确**。队列给 `battle_3d`，实际是 D3DX 动画接口的 COM 实现层，
  与战斗无关，也与本作自己的 `CMScene`/`CMObjMgr` 场景体系**无关**
  （后者用的是自己的 `CMAnimData`，见 `ck-9a44e82af254` 批次）。

### ★ 需要主程跟进的规则漏洞（报 EA）

**这是一处此前完全未登记的 D3DX8 内嵌实现区**

任务书 §3.0.19 登记的 D3DX8 PSGP 是 `0x100357B5–0x1003BAE6`（判据
`call sub_1003B9F0` + `jmp off_100758xx`）。
**本批在 `0x1002B627–0x100346F4`，完全在 PSGP 区间之外**，
但它同样是 D3DX8 的代码（COM 动画控制器）。

**建议新增判据（可直接进 `build.py`）**

```python
# Iks3DGrp: D3DX8 动画 COM 对象（imagebase 0x10000000）
D3DERR_INVALIDCALL = 0x8876086C     # 全文件 50 次
D3DXERR_ANIM       = 0x88760B55
E_NOINTERFACE      = 0x80004002
# 判据 1：函数体内 mov eax,8876086Ch 且函数在 off_100694A8 / off_10069518 虚表槽上
D3DX_ANIM_VTABLES  = [0x100694A8, 0x10069518]   # 两张平行 28 槽虚表
# 判据 2：QueryInterface 特征 —— 连续 3 段
#         'push 4 / pop ecx / mov edi,offset dword_XXXX / repe cmpsd / jz'
# 判据 3：'or edx, 800h' 后紧跟 'call dword ptr [ecx+2Ch]'（D3DX track flag）
```

**建议区间**：`0x1002B406 – 0x100346F4` 一带（以 `off_100694A8`/`off_10069518`
两张虚表为锚，其所有槽函数 + 其调用的 `sub_1002Bxxx`/`sub_1002Cxxx`/`sub_1002Dxxx`/
`sub_1002Exxx`/`sub_10030Axx`/`sub_10031xxx`/`sub_10032xxx`/`sub_10033xxx`/`sub_10034xxx` 闭包）。

**本批 26 个 EA 建议全部改判 `library`**
```
0x1002B627 0x1002B651 0x1002B661 0x1002B684 0x1002B694 0x1002B702 0x1002B70C
0x1002B716 0x1002B720 0x1002B746 0x1002B76C 0x1002B826 0x1002B842 0x1002B865
0x1002B89A 0x1002B8A4 0x1002D144 0x1002D410 0x1002D423 0x1002DF91 0x10030A19
0x10030BE9 0x10030E5C 0x1003308D 0x10034552 0x100346F4
```

**本批 EA 地址是奇数的原因（重要）**
这 26 个 EA 里有 20 个是**奇数地址**（如 `0x1002B627`、`0x1002D423`）。
这是正常的：Iks3DGrp 里 D3DX 的代码**大量使用 `/O2` 的 `jmp` 尾合并与
`align` 优化**，proc 起点不必 4 对齐（IDA 的 `proc near` 就落在任意字节）。
**不要因为地址非 4 对齐就误判为「解析错误」或「thunk」**；
`functions.master.json` 里这些条目的 `size` 与 `end` 都是正常的。

### 关键线索

1. **★ `0x100694A8` 与 `0x10069518` 是两张平行虚表（各 28 槽）**，
   本批 25 个函数**同时挂在这两张表的同一槽位**。
   这是 D3DX8 的**双接口视图**（一个 COM 对象的两个 vtable 指针），
   移植时如果只实现一套，`QueryInterface` 返回的另一套会失效。
2. **★ 关键帧元素 = 20 字节（`0x14`）**，在 `+0x50`；个数在 `+0x54`。
   由 `0x1002B76C`（`*20` 拷贝）与 `0x1002D144`（`add ecx,14h` 步进）**双向证实**。
3. **★ flag 白名单有两套**：
   - `0x10034552`：`test edx, 0xE0FE2000h` 必须为 0
   - `0x100346F4`：`test [arg_4], 0xE0FFEFFFh` 必须为 0
   **后者比前者多允许 `0x0001C000h` 这些位**，说明是不同方法接受不同的 flag 集。
   这是 Rust 侧 `bitflags` 定义的直接依据。
4. **★ `0x2710 = 10000`** 出现在 `0x10030BE9`，是动画时长/帧数上限。
5. **`+0x0C` 的 bit 语义**：`0x10` = 「已有缓存关键帧数组」、
   `0x40` = 「走 D3D 接口 `+0x130` 槽的另一路径」（由 `0x1002D144` 的
   `test byte ptr [ebx+0Ch],40h` / `,10h` 分支给出）。
6. **本批与 `ck-9a44e82af254` 批次的关系**：那批的 `CMAnimData`
  （`0x1001AEC0` 从 `ID3DXAnimationSet` 读关键帧）**消费的正是这里的 COM 对象**。
   `CMAnimData+0x64` 的循环标志、四通道布局，都是从这个 `ID3DXAnimationSet`
   （本批 `0x1002B8A4`/`0x1002DF91` 解析的对象）里读出来的。
   **两批合起来才是完整的「D3DX 动画 → 内部 SOA 关键帧」链路。**

### 需要主程跟进

1. **把 `off_100694A8` / `off_10069518` 两张 28 槽虚表登记进 `VTABLES.md`**，
   并注明它们是 D3DX8 的双接口视图（不是两个类）。
2. **确认这 26 个 EA 的归属**：我判「D3DX8 内嵌库代码，非业务」。
   若主程认为「内嵌即业务」（因为要移植），那它们必须归到
   `Iks3DGrp · d3dx_anim` 子域，**不能留在 `battle_3d`**。
3. **`0x2B694` 里两个非 IUnknown 的 IID**
   `{2A835771-43F4-BF4D-0A88-2148E8A7DF109}` 与
   `{CCAE5C3B-4D0F-4DD1-8446-7E997F5564CA}`
   我无法在离线环境确认为 `IID_ID3DXAnimationController` /
   `IID_ID3DXAnimationSet`。**建议主程查 D3DX8 SDK 头文件确认**
   （`d3dx8anim.h`）。这两个 GUID 是判断「游戏侧到底用了 D3DX 动画还是自己的
   `CMAnimData`」的关键 —— 如果游戏侧从不 `QueryInterface` 这两个 IID，
   那整条 D3DX 动画链就只是**未使用的死代码**，可优先跳过。
