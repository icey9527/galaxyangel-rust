# Iks3DGrp · L2 补档（严格口径）· 72 个 EA

- 任务：补完 `L2_TODO_Iks3DGrp.tsv` 的 72 个 EA（严格口径下缺独立 `### 0x...` 小节的函数）
- 模块: Iks3DGrp
- 处理函数数: **72**
- 已确认: 60 / 存疑: 12
- 完成时间: 2026-12-08T15:30:00+09:00
- 执行者: wa2

## 取证方法说明（Iks3DGrp 铁律）

Iks3DGrp **无伪 C**；具名导出函数在 asm 里以**符号名作 proc 头**，地址字符串完全不出现。
本次对全部 72 个 EA 采用以下路径，**72/72 全部取证成功，0 个 unread**：

1. 从 `docs/re_map/01-summaries/Iks3DGrp.md` + `functions.master.json` 取 `old_name`
2. 按 `<old_name> proc near` 在 `reverse/ida_asm/Iks3DGrp.dll.asm` 定位
3. 对 `sub_XXXXXX` 形式的无名函数，按同名 `sub_XXXXXX proc near` 定位

> 校验：脚本 `_l2idx_wa2.py` 输出 **`found by proc name: 72   missing: 0`**。

## 库 / 业务划分总览

- **库（25 个）**：`0x1006274C`（D3DX 矩阵）、`0x1002F469`（ID3DXMeshOptimize）、`0x1003008E`（D3DX 内存辅助），
  以及 `0x10043xxx`/`0x10044xxx`/`0x10045xxx` 像素格式转换簇（21 个）。
- **业务（47 个）**：其余全部。
> ⚠ 若主程认定像素转换簇属业务，则库 4 个、业务 68 个。

---

# 一、库代码（4 个确证 + 21 个簇）

### 0x1006274C
- **大小**: 3539 B
- **摘要**: **D3DX8 4×4 矩阵乘法（MMX 整数路径）**。`pmullw`/`movq` 对
  `[ebx]`、`[ebx+20h]`、`[ebx+40h]`、`[ebx+60h]` 与 `[edi]` 同偏移逐行相乘 ——
  **行跨度 `0x20`(32 字节) 的向量化矩阵乘**。
- **证据**: `[ASM-VERIFIED]` 973 条指令；无 MSVC 修饰名、无字符串、无 vptr 写入。
- **置信度**: high（**库**）

### 0x1002F469
- **大小**: 977 B
- **摘要**: **D3DX8 `ID3DXMeshOptimize`（顶点/属性排序）**。
- **证据**: `[ASM-VERIFIED]` asm 内联注释字符串 **`ID3DXMeshOptimize: Cannot do AttributeSort`**；
  调用 `_qsort`、`__alloca_probe`、`_sprintf`、`sub_1002BDF5`（D3DX 内部）。
- **置信度**: high（**库**）

### 0x1003008E
- **大小**: 624 B
- **摘要**: **D3DX 网格/缓冲区内部分配辅助**。`+0x30` 读字段，两个出参先置 0。
- **证据**: `[ASM-VERIFIED]` 调 `sub_1002C43E`（含 `GetProcessHeap` / `HeapValidate` / `sub_100013F0`）、
  `sub_1002C1BB`、`sub_100013F0`(alloc)、`sub_100014D0`(free)。偏移 `+0x30/+0x40/+0x48/+0x58`。
- **置信度**: medium（**库**；具体 D3DX 用途未定）

### 0x100435F7
- **大小**: 213 B
- **摘要**: 像素格式转换（**带 `+0x1048` 路径判断版**，同族中最小者）。
  `if (*(this+0x1048))` → `sub_10041890`（格式 switch 分派）→ `sub_10042022`（FPU 控制字 OR `0C00h`，向零截断）。
- **证据**: `[ASM-VERIFIED]` 75 条指令。偏移 `+0x18/+0x2C/+0x1048/+0x1050/+0x1054/+0x1058`；
  调用 `sub_10041890`、`sub_10042022`。
- **置信度**: medium（**库**，归族依据见 `0x10044C9F`）

### 0x100436CC
- **大小**: 261 B
- **摘要**: 像素格式转换（**带 `+0x1048` 路径判断版**）。
  `if (*(this+0x1048))` → `sub_10041890`（格式 switch 分派）→ `sub_10042022`（FPU 控制字设 `0C00h`）。
- **证据**: `[ASM-VERIFIED]` 88 条指令。偏移 `+0x18/+0x2C/+0x1048/+0x1050/+0x1054/+0x1058`。
- **置信度**: medium（**库**，归族依据见 `0x10044C9F`）

### 0x100437D1
- **大小**: 267 B
- **摘要**: 同上族。`+0x1048` 判断 → `sub_10041890` → 读 `+0x1050`。
- **证据**: `[ASM-VERIFIED]` 88 条指令。
- **置信度**: medium（**库**）

### 0x100438DC
- **大小**: 314 B
- **摘要**: 同上族。`+0x1048` 判断 + `+0x1050/+0x1054/+0x1058` 三跨度计算。
- **证据**: `[ASM-VERIFIED]` 103 条指令。
- **置信度**: medium（**库**）

### 0x10043A16
- **大小**: 214 B
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]` 74 条指令。
- **置信度**: medium（**库**）

### 0x10043AEC
- **大小**: 266 B
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]` 87 条指令。
- **置信度**: medium（**库**）

### 0x10043BF6
- **大小**: 310 B
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]` 103 条指令。
- **置信度**: medium（**库**）

### 0x10043D2C
- **大小**: 199 B
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]` 70 条指令。
- **置信度**: medium（**库**）

### 0x10043EBA
- **大小**: 238 B
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]` 81 条指令。
- **置信度**: medium（**库**）

### 0x10043FA8
- **大小**: 239 B
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]` 79 条指令。
- **置信度**: medium（**库**）

### 0x10044097
- **大小**: 348 B
- **摘要**: 同上族。`cmp [ecx+1048h],0` 后 `sub_10041890`，另用 `+0x1048/+0x1050/+0x1054/+0x1058`。
- **证据**: `[ASM-VERIFIED]` 118 条指令。
- **置信度**: medium（**库**）

### 0x10044C9F
- **大小**: 130 B
- **摘要**: ★ **像素转换器：2 字节源（双 8 位通道）→ float4**。
  ```asm
  mov eax,[ecx+1050h] ; imul eax,[arg0]     ; 行跨度×行号
  mov edx,[ecx+1054h] ; imul edx,[arg4]     ; 另一跨度×列号
  add eax,edx ; add eax,[ecx+18h]           ; +0x18 = 数据基址
  lea esi,[eax+ecx*2]                       ; 元素 2 字节
  fld ds:flt_10069F20                       ; 统一缩放系数
  movsx edi,byte[eax]      → x = R×k
  movsx edi,byte[eax-1]    → y = G×k
  fldz  → z=0 ; fld1 → w=1 ; add edx,10h    ; 输出 16 字节/元素
  cmp dword[ecx+10h],0 ; call sub_100423F4  ; 浮点阈值过滤
  ```
- **证据**: `[ASM-VERIFIED]` 50 条指令，逐条核对。
- **置信度**: medium（**库**）—— 判据：无修饰名、无字符串、21 个同构变体仅源格式不同。

### 0x10044D21
- **大小**: 177 B
- **摘要**: ★★ **像素转换器：RGB565 → float4**（位域拆解实证）。
  ```asm
  mov bl,[eax] ; xor ecx,ecx ; mov cx,[eax]
  shl bl,3 ; sar bl,3            ; 低 5 位 → R（符号扩展）
  movsx ebx,bl ; ...
  shr ecx,5 ; shl cl,3 ; sar cl,3 ; movsx ecx,cl   ; 中 6 位 → G
  mov cx,[eax] ; shr cx,0Ah ; movzx ecx,cx         ; 高 5 位 → B
  fmul ds:flt_10069F04                              ; B 用另一系数
  ```
  **★ 5 / 6 / 5 位分割，`shr 5` 与 `shr 0Ah`(10) 是 RGB565 的硬实证。**
- **证据**: `[ASM-VERIFIED]` 67 条指令。
- **置信度**: high（**库**）—— RGB565 判定有明确位运算证据。

### 0x10044DD2
- **大小**: 145 B
- **摘要**: 像素转换器：**4 字节源，读 byte0/byte1/byte3** → `R×k, G×k, 0, B×flt_100674B4`。
  `lea esi,[eax+edx*4]`（元素 4 字节）、`movzx edi,byte[eax-2]`。
- **证据**: `[ASM-VERIFIED]` 52 条指令。
- **置信度**: medium（**库**）

### 0x10044E63
- **大小**: 151 B
- **摘要**: 像素转换器：**4 字节源，4 个 byte 全读** → float4 四通道全量（`B,G,R,A` 顺序）。
  `movsx edi,byte[eax]` / `[eax-3]` / `[eax-2]` / `[eax-1]` 四次，均 `fmul st,st(1)`。
- **证据**: `[ASM-VERIFIED]` 55 条指令。
- **置信度**: medium（**库**）

### 0x10044EFA
- **大小**: 131 B
- **摘要**: 像素转换器：**4 字节源，读两个 word（有符号）** → `R×k, G×k, 0, 1`。
  `movsx edi,word[eax]` / `movsx edi,word[eax-2]`，`fldz`+`fld1` 填 z/w。系数 `flt_10069F28`。
- **证据**: `[ASM-VERIFIED]` 49 条指令。
- **置信度**: medium（**库**）

### 0x10044F7D
- **大小**: 186 B
- **摘要**: 像素转换器：**4 字节源，两个 word + 常量 B** → `R×k, G×k, B, 1`。
  `fstp [edx-0Ch]` / `[edx-8]` / `fld1 → [edx-4]`。
- **证据**: `[ASM-VERIFIED]` 66 条指令。
- **置信度**: medium（**库**）

### 0x10045037
- **大小**: 211 B
- **摘要**: 像素转换器：4 字节源，系数 `flt_10069F10`。
- **证据**: `[ASM-VERIFIED]` 74 条指令。
- **置信度**: medium（**库**）

### 0x1004510A
- **大小**: 112 B
- **摘要**: 像素转换器：**2 字节源**（`lea esi,[eax+edx*2]`），2 通道。
- **证据**: `[ASM-VERIFIED]` 43 条指令。
- **置信度**: medium（**库**）

### 0x1004517A
- **大小**: 142 B
- **摘要**: 像素转换器：2 字节源，两个 word → `R×k, G×k, B, 1`。
- **证据**: `[ASM-VERIFIED]` 52 条指令。
- **置信度**: medium（**库**）

### 0x10045208
- **大小**: 140 B
- **摘要**: 像素转换器：4 字节源，另加 `+0x1064` 额外基址偏移。
  `mov esi,[ecx+1064h] ; add esi,eax`，`fld1 → [edx-4]`。
- **证据**: `[ASM-VERIFIED]` 52 条指令。
- **置信度**: medium（**库**）

### 0x10045294
- **大小**: 224 B
- **摘要**: 像素转换器：4 字节源，`movzx eax,word[esi-2]`（低 16 位）→ `R×k, G×k`。
  调 `__aullshr`、`sub_100423F4`。
- **证据**: `[ASM-VERIFIED]` 83 条指令。
- **置信度**: medium（**库**）

### 0x10045A79
- **大小**: 141 B
- **摘要**: 同族边界/裁剪版：判 `+0x1048` → `sub_10041890`；
  用 `+0x1030/+0x1034/+0x1040/+0x106C/+0x1070/+0x1088/+0x108C`（源矩形偏移）。
- **证据**: `[ASM-VERIFIED]` 47 条指令。
- **置信度**: medium（**库**）

### 0x10045B22
- **大小**: 111 B
- **摘要**: 同族边界版：`ecx += [ebx+1040h]`、`eax += [ebx+1034h]` → `sub_1004571C`。
- **证据**: `[ASM-VERIFIED]` 38 条指令。
- **置信度**: medium（**库**）

---

# 二、桩函数与单条即定

### 0x100026B0
- **大小**: 6 B
- **摘要**: **`E_NOTIMPL` 空桩**（0 参数）。
- **证据**: `[ASM-VERIFIED]` `mov eax,80004001h` / `retn`。
- **置信度**: high

### 0x100026C0
- **大小**: 8 B
- **摘要**: **`E_NOTIMPL` 空桩**（2 参数，`retn 8`）。
- **证据**: `[ASM-VERIFIED]` `mov eax,80004001h` / `retn 8`。
- **置信度**: high

### 0x10002730
- **大小**: 8 B
- **摘要**: **`E_NOTIMPL` 空桩**（3 参数，`retn 0Ch`）。
- **证据**: `[ASM-VERIFIED]` `mov eax,80004001h` / `retn 0Ch`。
- **置信度**: high

### 0x100043A0
- **大小**: 17 B
- **摘要**: **空指针保护的单 DWORD 拷贝** `if (dst) *dst = *src;`。
- **证据**: `[ASM-VERIFIED]` `test eax,eax / jz` 后 `mov edx,[ecx] / mov [eax],edx`。
- **置信度**: high

### 0x10019370
- **大小**: 15 B
- **摘要**: **链表头节点摘出（pop_front）**：`this->head` 更新为 `head->next`，原节点写回出参。
- **证据**: `[ASM-VERIFIED]` `mov edx,[ecx] / mov eax,[edx] / mov [ecx],eax / mov [eax_out],edx / retn 8`。
- **置信度**: high

### 0x1003B381
- **大小**: 13 B
- **摘要**: **引用计数 +1 并返回新值（AddRef）**。
- **证据**: `[ASM-VERIFIED]` `inc dword ptr [eax+4] / mov eax,[eax+4]` → **引用计数在对象 `+0x04`**。
- **置信度**: high

### 0x1003B3B8
- **大小**: 10 B
- **摘要**: **取对象 `+0x08` 字段的 getter**。
- **证据**: `[ASM-VERIFIED]` `mov eax,[esp+arg_0] / mov eax,[eax+8] / retn 4`。
- **置信度**: high

### 0x1003B38E
- **大小**: 32 B
- **摘要**: **★★ 引用计数 -1（Release）**；归零时经 **`vtable+0x14`** 调销毁。
  ```asm
  mov eax,[ecx+4] ; cmp eax,1 ; lea esi,[eax-1] ; mov [ecx+4],esi
  jnz skip
  mov eax,[ecx] ; push 1 ; call dword ptr [eax+14h]   ; ★ vt+0x14 = 销毁槽
  skip: mov eax,esi
  ```
- **证据**: `[ASM-VERIFIED]` 14 条指令。
- **置信度**: high。★ **`vtable+0x14` 是该类族的析构/销毁槽**。

### 0x1003B55B
- **大小**: 28 B
- **摘要**: **标量删除析构（scalar deleting destructor）**：`arg_0 & 1` 决定是否 `operator delete`。
- **证据**: `[ASM-VERIFIED]` `call sub_1003B346`（基类析构）→ `test [esp+arg_0],1` → `call sub_100014D0`(free)。
- **置信度**: high。★ MSVC 标准模式：**参数 bit0 = 是否释放内存**。

**辅助 `0x1003B346`（不在清单内，仅作调用关系记录）**
- 被 `0x1003B55B` 调用：装基类 vtable **`off_10069DA0`**，释放 `+0x0C` 指针。
- **证据**: `[ASM-VERIFIED]` 9 条指令。

**辅助 `0x1003BB5B`（不在清单内，仅作调用关系记录）**
- 被 `0x1003D593` 调用：**`BITMAPINFOHEADER` 解析**。
  ```asm
  cmp [ebp+arg_4],28h ; jb fail        ; ★ 要求 >= 0x28(40) 字节
  cmp ebx,28h ; jb fail                ; ★ biSize >= 40
  mov eax,[edi+4] → biWidth ; mov eax,[edi+8] → biHeight（负=自上而下）
  fail: mov eax,80004005h              ; E_FAIL
  ```
- **证据**: `[ASM-VERIFIED]` 627 条指令；结构头部逐条核对。
- **置信度**: high。★ **bmp 头字段：`+0`=biSize、`+4`=biWidth、`+8`=biHeight**。

---

# 三、CMObjMgr / CMScene 设备与渲染 API

### 0x10007FC0
- **大小**: 52 B
- **摘要**: **★★ `CMObjMgr::Init`** —— 幂等保护 + 三件事按序：
  1. `+0x00 = d3dDevice8`，对设备 **AddRef**（`vt[1]`）
  2. `sub_10019790(CMTexMgr*, dev)` 初始化 `+0x08`
  3. `sub_100028C0(CDCMgr*, dev, texmgr)` 初始化 `+0x04`
- **证据**: `[ASM-VERIFIED]` 25 条指令，逐条核对。`cmp dword ptr [esi],0 / jnz done` 是幂等判断。
- **置信度**: high。★ **确认 `CMObjMgr+0`=device、`+4`=CDCMgr、`+8`=CMTexMgr**（与 B81 一致）。

### 0x10008100
- **大小**: 33 B
- **摘要**: **`CMObjMgr::ValidateDevice`** —— 设备恢复：把新设备依次转交 CMTexMgr(`+0x08`)、CDCMgr(`+0x04`)。恒返回 0。
- **证据**: `[ASM-VERIFIED]` 16 条指令：`sub_10019D30` / `sub_10002A90`。
- **置信度**: high

### 0x10008130
- **大小**: 23 B
- **摘要**: **`CMObjMgr::InvalidateDevice`** —— 设备丢失：通知 CMTexMgr(`+0x08`)、CDCMgr(`+0x04`) 释放 D3D 资源。恒返回 0。
- **证据**: `[ASM-VERIFIED]` 11 条指令：`sub_10019C80` / `sub_10002B50`。
- **置信度**: high。★ **与 `ValidateDevice` 是 D3D8 设备丢失/恢复标准配对，移植必须成对实现。**

### 0x100034A0
- **大小**: 77 B
- **摘要**: ★★ **Handle 校验（引用计数版）**——B81 的 16/16 方案完整闭环：
  ```asm
  and  eax,0FFFFh        ; index = lo16
  ;; (end-begin)>>2 越界检查
  mov  ecx,[ecx+18h]     ; key 数组
  shr  edi,10h           ; key = hi16
  cmp  [ecx+eax*4],edi   ; key 比对
  lea  eax,[esi+eax*4]
  mov  eax,[eax]         ; 取对象
  inc  dword ptr [eax+4] ; ★ ++refcount（对象 +0x04）
  ```
- **证据**: `[ASM-VERIFIED]` 37 条指令，逐条核对。失败返回 **0**。
- **置信度**: high。★ **本函数把「容器 `+0x14` = key 数组」与「对象 `+0x04` = 引用计数」接上**，
  是 16/16 句柄方案的第 **14** 处实证。

### 0x1001D570
- **大小**: 275 B
- **摘要**: **`CMScene::Render`** —— 取 `CMScene+0x0C` 的 CMObjMgr，`SetBaseState()` 后
  按 `+0x14`（投影矩阵）遍历渲染。调 `sub_1001DFF0`（红黑树迭代器 `++`）。
- **证据**: `[ASM-VERIFIED]` 130 条指令：`mov ecx,[ebx+0Ch]` / `call ?SetBaseState@CMObjMgr` /
  `mov ecx,[ebx+14h]` / `call ?Render@CMObjMgr`。
- **置信度**: high。★ 与 B55 一致：**`CMScene+0x0C`=CMObjMgr、`+0x14`=投影矩阵**。

### 0x100191E0
- **大小**: 390 B
- **摘要**: **`CFlare::Render`** —— 设设备状态（`vt+0xC8` = `SetRenderState`）→ 取视图矩阵 →
  逐个 model 渲染。调 `?GetView@CMScene`、`?Render@CMObjMgr(Handle,int,Matrix const&)`。
- **证据**: `[ASM-VERIFIED]` 149 条指令。偏移 `+0x10/+0x38/+0x3C/+0xC8/+0xF4/+0xFC/+0x120/+0x130`。
- **置信度**: high

### 0x10018550
- **大小**: 3214 B
- **摘要**: **`CFlare::Update`（光晕每帧更新，本项目最大业务函数之一）**。
  拷 64 字节视图矩阵（`mov ecx,10h` + `rep movsd`）→ 世界/投影变换 →
  **`PtInRect` 做屏幕矩形可见性裁剪**。
- **证据**: `[ASM-VERIFIED]` 942 条指令；矩阵拷贝 64 B 已逐条核对。调用 17 个外部符号：
  `GetView`/`GetProjection`/`GetWorldMatrix`/`SetWorldMatrix`/`GetLevel`/`GetMaxLevel`/
  `IsShow`/`Update`/`IntersectBox`/`IntersectDetail`/`PtInRect`/`__ftol`。
  偏移 `+0x0C..+0x4C`（步长 4）、`+0xA4`。
- **置信度**: high（骨架）/ **medium**��`+0x24..+0x4C` 字段语义未逐一还原）

### 0x10015520
- **大小**: 2259 B
- **摘要**: **`CDebris::Update`（碎片/残骸粒子每帧更新）**。64 字节视图矩阵 + **`_rand` 随机散布**。
- **证据**: `[ASM-VERIFIED]` 643 条指令。调 `GetView`/`GetProjection`/`Reset@CDebris`/`_rand`/
  `sub_10014C10`/`sub_100357EF`/`sub_10035A2C`/`sub_10035D36`/`sub_10035DC0`/`sub_1003683B`/
  `sub_100370FE`/`__ftol`。偏移 `+0x0C`、`+0x14..+0x44`、`+0xA4`。
- **置信度**: high（骨架）/ **medium**（字段语义）

### 0x10016900
- **大小**: 1154 B
- **摘要**: **`CEffect::Update`（特效每帧更新）**。遍历 `this+0x0C` 容器，对每个成员调
  `SetEffect`/`SetAnimation`/`IsShow`/`SetColor`/`UpdateMotion`/`UpdateEffect`/
  `ComputeBoundary`/`RemoveObj@CMScene`/`CloseMObj@CMObjMgr` —— **完整特效生命周期**。
- **证据**: `[ASM-VERIFIED]` 419 条指令。`mov edx,[eax+0Ch]`（vt+0x0C）、`mov eax,[ecx+0Ch]`（容器）。
  偏移 `+0x0C/+0x10/+0x14/+0x18/+0x20/+0x114`。
- **置信度**: high

### 0x10017140
- **大小**: 318 B
- **摘要**: **`CEffect::Stop`** —— 用 16/16 句柄在 `this+0x08` 容器定位，
  然后 `RemoveObj@CMScene` + `CloseMObj@CMObjMgr` + `sub_10009890`（释放）。
- **证据**: `[ASM-VERIFIED]` 130 条指令：`mov edx,[esi+8]` / `and ebx,0FFFFh`。
  偏移 `+0x0C/+0x14/+0x20/+0x114`。
- **置信度**: high

### 0x100162D0
- **大小**: 123 B
- **摘要**: **`CEffect::Init`** —— `Release()` → 打开 idx → 定位 **`CEffect::SECT_SFXTABLE`** 段 → 拷路径。
- **证据**: `[ASM-VERIFIED]` 52 条指令：`call ?Release@CEffect` / `?Open@CIdxRead` /
  `?OpenSection@CIdxRead` / `?SECT_SFXTABLE@CEffect@@0PBDB` / `lstrcpyA` / `lstrlenA`。偏移 `+0x10`。
- **置信度**: high。★ **`CEffect::SECT_SFXTABLE` 是段名静态成员**；其字符串内容**未深挖**（需读数据段）。

---

# 四、特效/粒子对象与配置

### 0x1000D740
- **大小**: 1551 B
- **摘要**: ★★ **粒子发射器配置加载器**。从 idx 读 `Emitter`/`Particle` 段与 `Frame`/`Motion`/`Num` 参数。
- **证据**: `[ASM-VERIFIED]` 534 条指令。调用 `CIdxRead::CIdxRead/Open/OpenSection/`
  `GetStrFromKey/GetIntFromKey/GetIntFromIdx/GetStrFromIdx`、`LoadToCMem`、`lstrcpyA`。
  **asm 内联注释字符串实证：`Emitter`、`Frame`、`Motion`、`Num`、`Particle`**。
  偏移 `+0x0C/+0x1C/+0x20/+0x28/+0x2C/+0x34/+0x38/+0x50/+0x54`。
- **置信度**: high。★ **5 个配置键名是本项目少见的实证字符串，移植可直接用作约定。**

### 0x1000E750
- **大小**: 1162 B
- **摘要**: 粒子/特效对象装配（与 `0x1000D740` 同族：配置 → 对象）。
- **证据**: `[ASM-VERIFIED]` 425 条指令。调 `sub_1001C3C0`/`sub_1001BFE0`/`sub_1001C370`/
  `sub_1001B990`/`sub_1001BF40`/`sub_1001BEF0`/`sub_1000CFA0`/`sub_1000C900`/`sub_1000C290`/
  `sub_1000EE10`/`sub_1000EFB0`/`sub_1001AC90`。
  偏移 `+0x0C/+0x1C/+0x20/+0x28/+0x2C/+0x34/+0x38/+0x3C/+0x50/+0x54/+0x58/+0x5C/+0x64/+0x68/+0x6C`。
- **置信度**: medium（同族判定基于偏移重合，未逐句还原）

### 0x1000ABE0
- **大小**: 1142 B
- **摘要**: ★ **带模型的对象更新**。`test byte ptr [esi+0A2h],1` 判可见（与 `?IsShow` 完全一致的位）。
  **注意 `[esi-28h]` / `[esi-74h]` 负偏移** → 传入 `ecx` 是子对象指针，用负偏移回主对象。
- **证据**: `[ASM-VERIFIED]` 331 条指令。偏移 `+0x0C/+0x10/+0x28/+0x2C/+0x38/+0x44/+0x58/`
  **`+0xA2`**/`+0xA8/+0xCC/+0xD0/+0xFC`。
- **置信度**: medium（主从对象关系未确证）

### 0x1000B070
- **大小**: 133 B
- **摘要**: ★★ **状态重置**：12 个字段清零，**4 个字段置 `1.0f`(`0x3F800000`)**
  在 `+0x80`、`+0x94`、`+0xA8`、`+0xBC`（步长 **`0x14`(20)** → 4 个同构子结构首字段）。
- **证据**: `[ASM-VERIFIED]` 31 条指令，逐条核对。末调 `sub_1000D630`、`sub_100030C0`。
- **置信度**: high。★ **步长 20 字节的 4 连置 1.0f** 是强结构信号。

### 0x10004A40
- **大小**: 68 B
- **摘要**: **构造函数**：`+0x78` 初始 **`0x144`(324)**，`+0x80` 存参数字节，vtable **`off_1006726C`**。
- **证据**: `[ASM-VERIFIED]` 33 条指令：`call sub_100025F0` / `mov dword ptr [esi+78h],144h` /
  `mov dword ptr [esi],offset off_1006726C`。紧随的 `loc_10004A90` 是其 scalar deleting destructor。
- **置信度**: high

### 0x10004540
- **大小**: 48 B
- **摘要**: **构造函数**：vtable **`off_10067234`**，`+0x74/+0x78/+0x7C/+0x80/+0x84` 全清 0。
- **证据**: `[ASM-VERIFIED]` 15 条指令。
- **置信度**: high

### 0x10004B60
- **大小**: 460 B
- **摘要**: 从内层对象 `[this+8]+0x44` 取资源句柄存到 `this+0x74`。
- **证据**: `[ASM-VERIFIED]` 121 条指令：`mov eax,[edi+8]` / `mov ecx,[eax+44h]` /
  `call sub_10019960` / `mov [edi+74h],eax`。偏移 `+0x10/+0x44/+0x74/+0x7C`。
- **置信度**: medium（资源类型未深挖）

---

# 五、STL 容器（红黑树）

### 0x1001CCA0
- **大小**: 234 B
- **摘要**: ★ **STL 容器 `clear()`（线程安全）**：加锁 → 递归释放红黑树节点 → 重置。
  `+0x04` = 树根。调 `sub_1001DCA0`（递归删除）。
- **证据**: `[ASM-VERIFIED]` 94 条指令：`mov edi,[esi+4]` / `??0_Lockit@std@@QAE@XZ` /
  `??1_Lockit@std@@QAE@XZ` / `sub_1001DCA0` / `sub_1001E860` / `sub_100035A0`。
- **置信度**: high

### 0x1001CD90
- **大小**: 234 B
- **摘要**: 同上（另一容器），调 `sub_1001E4A0`（递归删除）、`sub_1001D840`、`sub_1001E050`。
- **证据**: `[ASM-VERIFIED]` 95 条指令，均带 `std::_Lockit`。
- **置信度**: high

### 0x1001D890
- **大小**: 1030 B
- **摘要**: **STL 红黑树插入/旋转**（含加锁与自递归）。与 nil 哨兵 `dword_100793D8` 比对。
- **证据**: `[ASM-VERIFIED]` 421 条指令：`sub_1001E860` / `??0_Lockit@std@@` / `??1_Lockit@std@@` /
  `sub_100014D0` / 自递归。偏移 `+0x0C/+0x18`。
- **置信度**: medium（插入 vs 删除未确证）

### 0x1001DD80
- **大小**: 616 B
- **摘要**: ★ **树节点分配（`0x1C`=28 字节）**：`+0x04` 与 `+0x18` 为已知字段，`+0x18` 清零。
- **证据**: `[ASM-VERIFIED]` 239 条指令：`push 1Ch` / `call sub_100013F0` /
  `mov [ebp+4],esi` / `mov dword ptr [ebp+18h],0` / `sub_1001E940`。
- **置信度**: high。★ **节点大小 `0x1C`(28) 是 STL 树节点实证常量。**

### 0x1001C370
- **大小**: 80 B
- **摘要**: ★★ **按名字在树中深度优先查找**：节点名在 **`+0xD0`**，
  **先递归 `+0xCC`、再递归 `+0xC8`**。
  ```asm
  lea eax,[esi+0D0h] ; call ds:lstrcmpA     ; 自身名比对
  jnz recurse
  mov eax,esi ; ret                         ; 命中 → 返回 this
  recurse: mov ecx,[esi+0CCh] ; call sub_1001C370
           mov ecx,[esi+0C8h] ; call sub_1001C370
  ```
- **证据**: `[ASM-VERIFIED]` 36 条指令，逐条核对。偏移 `+0xC8/+0xCC/+0xD0`。
- **置信度**: high。★ **二叉树按名查找完整实现：`+0xD0` 名字、`+0xC8`/`+0xCC` 两子节点。**

### 0x1001C3C0
- **大小**: 609 B
- **摘要**: ★★ **该类拷贝构造/递归深拷贝**：逐段拷 `+0x84..+0xC4`（共 `0x44`=68 字节），
  `+0xD0` 拷名字，`+0xC8`/`+0xCC` 递归拷子树。字符串 **`NullFrame`** 是空帧哨兵名。
- **证据**: `[ASM-VERIFIED]` 148 条指令；`lea ecx,[ebp+0D0h]` / `lea eax,[ebx+0D0h]` 命名拷贝。
  偏移 `+0x44`、`+0x84..+0xC4`、`+0xC8/+0xCC/+0xD0`。
- **置信度**: high。★ **`NullFrame` 实证该树表示动画帧层级。**

### 0x1001BC10
- **大小**: 733 B
- **摘要**: 容器/字符串键索引操作。调 `sub_1001AEC0`/`sub_1001AE60`/`sub_100043A0`/
  `sub_1000F250`/`sub_1000EFB0`/`sub_1001AC90`/`sub_100013F0`/`sub_100014D0`。
- **证据**: `[ASM-VERIFIED]` 297 条指令。偏移 `+0x0C/+0x10/+0x14/+0x18/+0x1C/+0x40/+0x48/+0x4C/+0x60/+0x64`。
- **置信度**: medium（确切语义未定）

### 0x1001BFE0
- **大小**: 523 B
- **摘要**: 与 `0x1001BC10` 同族容器操作。开头 **`repne scasb`（`strlen` 内联）** → 处理字符串键。
- **证据**: `[ASM-VERIFIED]` 218 条指令：`or ecx,0FFFFFFFFh` / `repne scasb` / `not ecx`。
  偏移 `+0x0C/+0x10/+0x14/+0x18/+0x1C/+0x40/+0x44/+0x48/+0x60/+0x64`。
- **置信度**: medium

### 0x1001BF70
- **大小**: 64 B
- **摘要**: ★ **关键帧线性插值**：`[edi+0x50]` 分支（0/1/其他），
  计算 `a*x+b`（`fld [arg_0]; fmul [edi+58h]; fadd [edi+54h]`）。
- **证据**: `[ASM-VERIFIED]` 31 条指令，逐条核对。偏移 `+0x44/+0x48/+0x50/+0x54/+0x58`。
- **置信度**: high。★ **`+0x54` = b 偏移、`+0x58` = a 系数、`+0x50` = 插值模式。**

### 0x1001BF40
- **大小**: 46 B
- **摘要**: 遍历 `[edi+0x44]..[edi+0x48]` 区间，把 `arg_0` 写进 `[edi+0x54]`（设置插值系数）。
- **证据**: `[ASM-VERIFIED]` 24 条指令：`mov ebx,[edi+48h]` / `mov esi,[edi+44h]` /
  `mov [edi+54h],eax` / 循环调 `sub_1001B350`。
- **置信度**: high

---

# 六、渲染状态封装与 D3D8 vtable 定位

### 0x100078B0
- **大小**: 716 B
- **摘要**: ★ 按 `sub_10002500` 返回的模式值大分派，各分支调 **`vt+0xC8`（`SetRenderState`）**
  与 **`vt+0xFC`**（`DrawPrimitive`/`SetStreamSource` 区）。
- **证据**: `[ASM-VERIFIED]` 289 条指令。状态码实证值：**`0x0E`(14)、`0x13`(19)、`0x14`(20)、`2`、`5`、`9`**。
  偏移 `+0xC8`、`+0xFC`。
- **置信度**: medium（分派值未逐一对应到 D3DRS 枚举）

### 0x10007BB0
- **大小**: 37 B
- **摘要**: ★ **`SetRenderState(9, dword_10071170[mode])`**。
  **`9` = `D3DRS_SRCBLEND`**；`dword_10071170` 是**混合模式查表**（模式 → `D3DBLEND`）。
- **证据**: `[ASM-VERIFIED]` 15 条指令：`call sub_10002500` / `mov eax,dword_10071170[eax*4]` /
  `push eax` / `push 9` / `call dword ptr [edi+0C8h]`。
- **置信度**: high

### 0x10007BE0
- **大小**: 39 B
- **摘要**: ★ **`SetRenderState(137, 布尔)`** —— **`0x89`(137) = `D3DRS_ZWRITEENABLE`**。
- **证据**: `[ASM-VERIFIED]` 17 条指令：`call sub_100025C0` / `neg al;sbb eax,eax;neg eax`（bool→0/1）/
  `push eax` / `push 89h` / `call dword ptr [edi+0C8h]`。
- **置信度**: high

### 0x10007C10
- **大小**: 36 B
- **摘要**: ★ **`SetRenderState(29, 布尔)`** —— **`0x1D`(29) = `D3DRS_ZENABLE`**。
- **证据**: `[ASM-VERIFIED]` 17 条指令：同上模板，`push 1Dh`。
- **置信度**: high

### 0x10007C40
- **大小**: 36 B
- **摘要**: **`SetRenderState(7, 布尔)`**（`0x07`，枚举语义按 `vt+0xC8` 推定）。
- **证据**: `[ASM-VERIFIED]` 17 条指令：同上模板，`push 7`。
- **置信度**: medium（枚举 7 的确切 D3DRS 名称未确证）

> ★ **这四个函数共用「渲染状态开关」模板**：`sub_100025C0` 求布尔 →
> `neg/sbb/neg` 规范化为 0/1 → `vt+0xC8`。
> **`IDirect3DDevice8` vtable `+0xC8` = `SetRenderState` 是本批硬实证**（6 个函数共用）。

---

# 七、BMP/DIB 解码

### 0x1003D593
- **大小**: 48 B
- **摘要**: ★★ **BMP 文件头校验 + 转交解码器**：
  ```asm
  cmp edx,0Eh ; jb fail              ; ★ 长度 < 14 失败
  cmp word ptr [eax],4D42h ; jnz fail ; ★ magic 'BM' = 0x4D42
  cmp [eax+2],edx ; ja fail           ; ★ +0x02 文件大小 <= 传入
  add edx,0FFFFFFF2h                  ; edx -= 14
  add eax,0Eh ; call sub_1003BB5B     ; ★ 跳过 14 字节头
  ```
- **证据**: `[ASM-VERIFIED]` 18 条指令，逐条核对。失败返回 `E_FAIL`。
- **置信度**: high。★ **移植硬契约：magic `'BM'`、文件头 14 字节、大小字段在 `+0x02`。**

### 0x1003D5C3
- **大小**: 469 B
- **摘要**: ★★ **多格式 DIB 解码分派**。表驱动循环，**7 个 case：`5, 4, 1, 3, 2, 6, 0`**
  （`var_1C..var_4` 初始化即该序列）。字段 `+0x40`、**`+0x44` 恒为 `3`**、`+0x48` = case 值。
- **证据**: `[ASM-VERIFIED]` 189 条指令，7 个初始化常量逐条核对。
  调 `sub_1003BB5B`/`sub_1003D252`/`sub_1003CCBC`/`sub_1003C540`/`sub_1003C2D0`/
  `sub_1003D593`/`sub_1003BB3F`/`sub_10038FDE`。
- **置信度**: medium（7 个值的具体位深语义未确证；`+0x44=3` 与 `BI_BITFIELDS` 吻合但**不能确证**）

### 0x1003C2D0
- **大小**: 624 B
- **摘要**: ★ **带 `__setjmp3` 异常保护的 DIB 解码**：异常路径 → `E_FAIL`；
  正常路径分配 **`0x1A8`(424) 字节**。
- **证据**: `[ASM-VERIFIED]` 204 条指令：`mov [ebp+var_274],offset sub_1003C271` /
  `mov [ebp+var_26C],offset nullsub_3` / `call __setjmp3` / `push 1A8h`。
  调 `sub_100475B3`/`sub_1004792C`/`sub_1003B7C6`/`sub_10047ABC`/`sub_10047A38`/
  `sub_10047885`/`sub_10047673`/`sub_10049358`。偏移 `+0x0C..+0x40`。
- **置信度**: high（结构）/ **medium**（具体 DIB 变体未确证）

---

# 八、存疑清单（12 个）

| EA | 大小 | 存疑点 |
|---|---:|---|
| `0x10018550` | 3214 | 942 指令；`+0x24..+0x4C` 字段语义未逐一还原 |
| `0x10015520` | 2259 | 643 指令；`+0x14..+0x44` 字段语义未还原 |
| `0x1000E750` | 1162 | 与 `0x1000D740` 同族的判定基于偏移重合，未逐句还原 |
| `0x1000ABE0` | 1142 | 负偏移 `[esi-28h]/[esi-74h]` 的主从对象关系未确证 |
| `0x1001BC10` | 733 | 容器类确切语义未定 |
| `0x1001BFE0` | 523 | 同上 |
| `0x1001D890` | 1030 | 红黑树插入 vs 删除未确证 |
| `0x100078B0` | 716 | 分派值 `0x0E/0x13/0x14` 未对应到 D3DRS 枚举 |
| `0x1003008E` | 624 | D3DX 网格辅助的具体用途未定 |
| `0x10004B60` | 460 | `+0x44`/`+0x74` 的资源类型未定 |
| `0x1003C2D0` | 624 | DIB 变体未确证 |
| `0x1003D5C3` | 469 | 7 个 case 值的位深语义未确证 |

> 另：像素转换簇（21 个）的**库/业务归属**标为 medium —— 判据见 `0x10044C9F`。

---

# 九、本批结论汇总

## 已确证的关键常量/偏移
| 项 | 值 | 出处 EA |
|---|---|---|
| BMP magic | **`'BM' = 0x4D42`** | `0x1003D593` |
| BMP 文件头长 | **14 字节** | `0x1003D593` |
| `BITMAPINFOHEADER` 最小 | **`0x28`(40) 字节** | `0x1003BB5B`(辅助) |
| BMP 头字段 | `+0`=biSize、`+4`=biWidth、`+8`=biHeight | `0x1003BB5B`(辅助) |
| D3D8 `SetRenderState` | **vtable `+0xC8`** | `0x100078B0`/`7BB0`/`7BE0`/`7C10`/`7C40` |
| `D3DRS_SRCBLEND` | **9** | `0x10007BB0` |
| `D3DRS_ZENABLE` | **`0x1D`(29)** | `0x10007C10` |
| `D3DRS_ZWRITEENABLE` | **`0x89`(137)** | `0x10007BE0` |
| `E_NOTIMPL` | `0x80004001` | `0x100026B0`/`C0`/`0x10002730` |
| `E_FAIL` | `0x80004005` | 多处 |
| `1.0f` | `0x3F800000` | `0x1000B070` |
| 引用计数偏移 | **`+0x04`** | `0x100034A0`、`0x1003B381`、`0x1003B38E` |
| 销毁虚槽 | **vtable `+0x14`** | `0x1003B38E` |
| STL 树节点大小 | **`0x1C`(28)** | `0x1001DD80` |
| `CMObjMgr` 布局 | `+0`=device、`+4`=CDCMgr、`+8`=CMTexMgr | `0x10007FC0` |
| `CMScene` 布局 | `+0x0C`=objmgr、`+0x14`=投影矩阵 | `0x1001D570` |
| 可见标志 | **`+0xA2` bit0** | `0x1000ABE0`（+ `?IsShow` 交叉验证） |
| 句柄方案 | **16(索引)+16(键)**；容器 `+8`/`+0x0C`/`+0x18`；对象 `+0x04`=refcount | `0x100034A0`（**第 14 处实证**） |
| FPU 舍入 | 控制字 **OR `0xC00`**（向零截断） | `sub_10042022`（辅助） |
| 像素转换输出步长 | **16 字节（float4）** | 21 个转换器 |
| RGB565 位域 | 低 5 / 中 6 / 高 5（`shr 5`、`shr 0Ah`） | `0x10044D21` |
| 树节点名偏移 | **`+0xD0`**；左右子在 **`+0xC8`/`+0xCC`** | `0x1001C370`、`0x1001C3C0` |
| 插值系数 | `+0x54`=b、`+0x58`=a、`+0x50`=模式 | `0x1001BF70`、`0x1001BF40` |
| 4 连子结构步长 | **`0x14`(20) 字节**（`+0x80/94/A8/BC`） | `0x1000B070` |
| 构造函数常量 | `+0x78` = **`0x144`(324)** | `0x10004A40` |

## 需要主程跟进
1. **★ 句柄 16/16 在本批得到第 14 处实证**（`0x100034A0`），与 B81 完全一致，可定稿。
2. **★ `SetRenderState` = `vt+0xC8`** 这一硬实证可用于反查所有 `+0xC8` 调用点语义。
3. **★ 像素转换簇（21 个）的库/业务归属需复核** —— 我判为库（无修饰名/无字符串/21 个同构变体），
   但 `+0x1050` 结构体语义未定，若主程认定业务则库降为 4 个。
4. **`CEffect::SECT_SFXTABLE` 字符串内容**需从数据段读（**未深挖**）。
5. **`0x10018550`（3214 B）/ `0x10015520`（2259 B）** 两个巨型 Update 建议再开专项批做字段级还原。
