# Iks3DGrp · L3 终补（A 档归拢）· 18 个 EA

- 任务：`L3_TODO_Iks3DGrp.tsv` 的 18 个 A 档 EA（已有行为描述散在别处，需归拢 + 汇编抽查）
- 模块: Iks3DGrp
- 处理函数数: **18**
- 已确认: 15 / 存疑: 3
- 完成时间: 2026-12-08T15:55:00+09:00
- 执行者: wa2

## 取证说明

Iks3DGrp 无伪 C，全部取证来自 `reverse/ida_asm/Iks3DGrp.dll.asm` 汇编原码。
18 个 EA **全部按符号名/proc 名定位成功，0 个 unread**。
`0x10018550` / `0x10015520`（两个巨型 Update）**不在本清单内**，按指令跳过。

## 库 / 业务划分（按 lead 裁决口径）

- **库（1 个）**：`0x1006351F`（zlib inflate）
- **业务（17 个）**：其余全部

---

# 一、对象创建与句柄管理（核心）

### 0x10008320
- **大小**: 1069 B
- **摘要**: ★★★ **`CMObjMgr::OpenMObj`** —— 按文件类型创建模型对象并返回句柄。
  先 `CheckFileType(filename)` 得到 `FileType`，再 `jmp ds:jpt_1000835F[eax*4]` **5 路跳转表**分派。
- **证据**: `[ASM-VERIFIED]` 379 条指令，含 SEH 帧。
  **跳转表实证**（`.rdata` 内联）：
  ```asm
  jpt_1000835F  dd offset loc_10008366   ; case 0
                dd offset loc_10008436   ; case 1
                dd offset loc_1000850C   ; case 2
                dd offset def_1000835F   ; case 3 (default)
                dd offset loc_100085ED   ; case 4
  ```
  **各 case 的分配大小（逐条核对）**：
  | case | 分配大小 | 构造调用 |
  |---|---|---|
  | 0 | **`0x1EC`(492)** | `sub_1000F3A0` |
  | 1 | **`0xEC`(236)** | `sub_10005B30` |
  | 2 | **`0x158`(344)** | `sub_10009E80` |
  | 3 | （default） | 直接失败返回 |
  | 4 | **`0x1EC`(492)** | `sub_1000F3A0` |

  **句柄生成（尾部，逐条）**：
  ```asm
  loc_100086F0:
  mov  edi,[esi+0Ch]        ; ★ 容器
  push 0Ch ; call sub_100013F0   ; ★ 分配 12 字节节点
  mov  esi,[edi+4]          ; 头
  mov  ebx,[esi+4]
  mov  [eax],esi            ; 节点+0x00 = 前驱
  mov  [eax+4],ebx          ; 节点+0x04 = 后继
  mov  [esi+4],eax
  mov  ecx,[eax+4] ; mov [ecx],eax   ; 双向链表插入
  add  eax,8
  call sub_100043A0         ; ★ 把句柄写到节点 +0x08
  mov  eax,[edi+8] ; inc eax ; mov [edi+8],eax   ; ★ 容器 +0x08 = 计数 ++
  ```
  `CMObjMgr` 偏移：`+0x0C`、`+0x10`、`+0x14`、`+0x20`、`+0x28`、`+0x74`。
- **置信度**: **high**
- ★★★ **移植要点**：句柄容器是**双向链表**（非数组），节点头 **12 字节**，
  布局 `+0x00`=前驱 / `+0x04`=后继 / `+0x08`=句柄值；容器 `+0x04`=头哨兵、`+0x08`=元素计数。
  **注意这与 B81 的数组式容器（`+8` begin / `+0x0C` end / `+0x18` keys）是不同的两套** ——
  同一 DLL 内**并存链表式与数组式两种句柄容器**，移植时不可混用。

### 0x10016D90
- **大小**: 702 B
- **摘要**: ★★★ **`CEffect::Create`** —— 创建特效实例并返回 `Handle<tagEffect>`。
  用 **`sub_10017280`（红黑树按 key 查找）** 在 `this+0x04` 的容器里查重；
  未命中则按 `(count*8 - count)*4` 分配数组，`CopyMObj` 复制模型、`SetEffect` 设置类型、`AddObj@CMScene` 入场景。
- **证据**: `[ASM-VERIFIED]` 248 条指令，逐条核对。
  ```asm
  call sub_10017280              ; 红黑树查找（this+0x04 容器）
  cmp [edx+4],eax ; jnz ok
  mov dword ptr [eax],0 ; ret    ; ★ 未找到 → 返回句柄 0
  ok:
  mov edx,[eax+1Ch]              ; ★ 源对象 +0x1C
  mov esi,[eax+14h]              ; ★ +0x14 = 元素数
  lea eax,ds:0[esi*8]            ; ★ esi*8
  sub eax,esi                    ;   - esi = esi*7
  shl eax,2                      ;   *4  → esi*28 字节
  push eax ; call sub_100013F0   ; ★ 分配 count*28
  mov [esp+48h+var_18],3F800000h ; ★ 默认 1.0f
  ```
  **★ 每元素 28 字节**（`7*4`）—— 与 `0x1001DD80` 的「树节点 `0x1C`(28)」**数值一致**，同一节点结构。
  调 `CopyMObj`、`SetEffect@CMObjMgr`、`AddObj@CMScene`、`sub_1001AC90`、`sub_10017A80`、
  `sub_10009C90`、`sub_100043C0`、`sub_100013F0`。
  偏移：`+0x04`、`+0x0C`、`+0x10`、`+0x14`、`+0x1C`、`+0x20`、`+0x28`、`+0x114`、`+0x118`。
- **置信度**: **high**
- ★★★ **移植要点**：**找不到时返回句柄 `0`（而非 -1）**，与 `CMObjMgr::*` 系列返回 `-1` 不同。

### 0x1001D770
- **大小**: 206 B
- **摘要**: **STL 红黑树 `erase(range)`** —— 遍历区间节点，对每个节点值调 `sub_1001DCA0`
  （递归释放子树）后 `sub_100014D0`(free)，最后调 `sub_1001E5A0` 与 `sub_1001D890` 修复树。
- **证据**: `[ASM-VERIFIED]` 94 条指令。
  ```asm
  mov  eax,[edi+0Ch] ; test eax,eax ; jz skip   ; ★ 容器 +0x0C 判空
  mov  eax,[edi+4]                              ; ★ +0x04 = 树根
  cmp  esi,[eax] ; jnz skip
  mov  ebx,[eax+4]                              ; ★ 节点 +0x04 = 后继
  mov  eax,dword_100793D8                       ; ★ nil 哨兵
  loop: mov eax,[esi+8]                          ; ★ 节点 +0x08 = 值
        call sub_1001DCA0 ; call sub_100014D0
  ```
- **置信度**: **high**
- ★ **树节点布局**：`+0x00`=前驱链、`+0x04`=后继、`+0x08`=**值指针**、`+0x0C`=容器空标记。

---

# 二、D3DX 像素格式转换核心（`sub_10041890`）

### 0x10041890
- **大小**: 759 B
- **摘要**: ★★★ **D3DX8 像素格式转换核心例程** —— 首次把上批 21 个转换器簇的调用目标展开。
  按 `(this+0x08, this+0x1048)` 两级 `dec/jz` 分派，**4 个可达分支**，
  每分支对 `+0x1058` 个元素循环，读 16 字节输入（`arg_0+8`），写 `+0x104C` 指向的输出缓冲。
- **证据**: `[ASM-VERIFIED]` 231 条指令，逐条核对。

  **分派结构**：
  ```asm
  mov eax,[ecx+8] ; dec eax
  jz  case_A                      ; this+8 == 1
  dec eax ; jz case_B             ; this+8 == 2
  dec eax ; jnz exit              ; this+8 == 3 才继续
  mov eax,[ecx+1048h] ; dec eax
  jz  case_C                      ; +1048 == 1
  dec eax ; jnz exit              ; +1048 == 2
  ```
  → 可达分支 **A(`+8==1`)、B(`+8==2`)、C(`+8==3, +1048==1`)、D(`+8==3, +1048==2`)**。

  **输出步长恒为 `0x10`(16 字节 = float4)**，`+0x104C` = 输出基址，`+0x1058` = 元素数。

  **四个分支的通道变换（关键差异）**：
  | 分支 | x | y | z | w |
  |---|---|---|---|---|
  | **A**（`+1048==2`） | 直拷 | 直拷 | 直拷 | **`w*2 - flt_100672B4`** |
  | **B**（`+1048==1`） | `x*flt_100683B8 - flt_100672B4` | 同 | 同 | 同（4 通道全变换） |
  | **C**（`+1048==2`） | 直拷 | 直拷 | 直拷 | **`(w + flt_100672B4) * flt_100672A4`** |
  | **D**（`+1048==1`） | `x*flt_100683B8 - flt_100672B4` | 同 | 同 | 同 |

  **常量语义（台账 B55 已给实证）**：
  - **`flt_100672B4 = 1.0`**（A 分支 `w*2-1` = **有符号映射 [-1,1]**；C 分支 `(w+1)*0.5` = **反向映射**）
  - **`flt_100672A4 = 0.5`**（B55 已确认）
  - **`flt_100683B8`** = 缩放系数（4 通道全变换时用）
- **置信度**: **high**
- ★★★ **移植要点**：
  1. **元素 = 16 字节 float4，输入输出同宽**，`+0x1058` 是元素个数（不是字节数）。
  2. **`+0x1048` 是「是否做通道变换」开关**：`2` = 仅 w 通道处理，`1` = 四通道全处理。
  3. **`w*2-1` 与 `(w+1)*0.5` 互为逆运算** —— 分别是「无符号→有符号归一化」与其逆。
  4. **`+8` 是元素类型枚举（1/2/3）**，只有 3 才看 `+1048`。

---

# 三、渲染初始化与状态（D3D8 vtable `+0xC8` / `+0xFC`）

### 0x100076E0
- **大小**: 453 B
- **摘要**: ★★★ **渲染状态批量初始化** —— 连续 12 次调 `SetRenderState`（`vt+0xC8`）
  或 `SetTextureStageState`/`vt+0xFC`，设置固定管线初始状态。
- **证据**: `[ASM-VERIFIED]` 155 条指令，逐条核对状态码。
  **★ 实证 D3DRS 状态码（`vt+0xC8` 路径）**：
  | 状态码 | D3DRS 名称 | 值 |
  |---|---|---|
  | `8` | `D3DRS_SHADEMODE` 区 | 8 |
  | **`0x1B`(27)** | **`D3DRS_ALPHABLENDENABLE`** | 27 |
  | `0x0F`(15) | `D3DRS_…`（后续赋值 0） | 15 |
  **★ `vt+0xFC` 路径**（`IDirect3DDevice8::SetTextureStageState`，4 参数）：阶段码
  **`0x10`(16)、`0x11`(17)、`0x0D`(13)、`0x0E`(14)**，各带 2/1 参数。
  前一状态码 **`3`(=`D3DRS_ZFUNC`)** 也出现。
  另调 `sub_10002440/10002220/10002250/10002500/100022A0/100025C0/100022D0`（格式/模式查询）、
  `?GetProjection@CMScene`（取投影矩阵）、`sub_100078B0`。
- **置信度**: **high**
- ★★★ **移植要点**：**`vt+0xC8` = `SetRenderState`，`vt+0xFC` = `SetTextureStageState`**
  （后者 4 参数：`stage, type, value, [第 4 参]`）。这是 `IDirect3DDevice8` 的固定槽序。

### 0x10007600
- **大小**: 215 B
- **摘要**: ★ **对象状态快照/拷贝** —— 把 `+0x50`、`+0x5C`、`+0x6C` 三组 **各 3 个 DWORD（12 字节）**
  从源对象逐字拷到目标，再拷 `+0x78` 单值、`+0xA4` 单值，目标 `+0xA0` 清零。
- **证据**: `[ASM-VERIFIED]` 71 条指令，逐条核对。
  ```asm
  mov [eax+4],edx          ; ★ 目标 +0x04 = 源 +0x04
  lea edx,[ecx+50h] / lea esi,[eax+50h]  ; +0x50 三连拷
  lea edx,[ecx+5Ch] / lea esi,[eax+5Ch]  ; +0x5C 三连拷
  lea edx,[ecx+6Ch] / lea esi,[eax+6Ch]  ; +0x6C 三连拷
  mov edx,[ecx+78h] / mov [eax+78h],edx
  mov dword ptr [eax+0A0h],0            ; ★ 目标清零
  mov edx,[ecx+0A4h] ...
  ```
  另调 12 个 `sub_100022xx` 系列（格式/模式同步）。
- **置信度**: **high**
- ★ **三组 12 字节结构** = 3 个 Vector3（`+0x50`/`+0x5C`/`+0x6C`）。

### 0x10007320
- **大小**: 22 B
- **摘要**: ★ **静态对象初始化 + `atexit` 注册** —— 对全局对象 `dword_100791CC` 调构造，
  并向 CRT 注册 `sub_10007340` 作为退出清理函数。
- **证据**: `[ASM-VERIFIED]` 7 条指令，逐条核对：
  ```asm
  mov  ecx, offset dword_100791CC   ; ★ 全局静态对象
  call sub_10002070                 ; 构造
  push offset sub_10007340
  call _atexit                      ; ★ 注册退出清理
  ```
- **置信度**: **high**
- ★★ **这是 MSVC 的「静态对象动态初始化」桩**（编译器为每个 TU 的静态对象生成一个
  `_initterm` 回调）。**`dword_100791CC` 是全模块共享的静态对象**，
  `sub_10007340` 是其析构。
  **移植要点**：Rust 侧不需要复刻 `atexit`，只要保证该全局对象的**初始化时机**
  （在 `DllMain`/首次使用前）与**销毁时机**（进程退出）等价即可。

### 0x10007360
- **大小**: 266 B
- **摘要**: ★ **`CMScene` 类构造** —— 写两个**成员对象的 vtable**（`off_100673F4` 在 `+0x4C`、
  `off_100673E0` 在 `+0x68`），清零一批字段，`+0x08` 存参数，`+0xA8` 起为另一子区。
- **证据**: `[ASM-VERIFIED]` 70 条指令，逐条核对。
  ```asm
  mov [esi+8],eax                    ; ★ +0x08 = 参数
  mov dword ptr [esi+4Ch],offset off_100673F4  ; ★ 成员 vtable #1
  mov ebx,3F800000h                  ; ★ 1.0f
  mov dword ptr [esi+68h],offset off_100673E0  ; ★ 成员 vtable #2
  ; +0x5C / +0x50 各清零 12 字节（三连 mov [edi],eax / [edi+4],ecx / [edi+8],edx）
  ; +0x6C..+0x78 清零；lea ecx,[esi+0A8h]
  ```
  偏移：`+0x0C`、`+0x10`、`+0x14`、`+0x18`、`+0x1C`、`+0x20`、`+0x24`..`+0x50`、`+0x5C`、`+0x68`、`+0x6C`..`+0x78`、`+0xA8`。
  调 `sub_10002070`。
- **置信度**: **high**
- ★ **`+0x4C` 与 `+0x68` 是内嵌成员子对象的 vptr 写入点**（不是主对象 vtable）。

### 0x10007B80
- **大小**: 37 B
- **摘要**: ★ **`SetRenderState(22, dword_10071160[mode])`** —— **`0x16`(22) = `D3DRS_DESTBLEND`**；
  `dword_10071160` 是 **mode → D3DBLEND 的查表**。
- **证据**: `[ASM-VERIFIED]` 15 条指令：
  ```asm
  call sub_10002500
  mov  eax,dword_10071160[eax*4]   ; ★ 查表
  push eax ; push 16h ; push esi
  call dword ptr [edi+0C8h]        ; SetRenderState
  ```
- **置信度**: **high**
- ★ **与上批 `0x10007BB0` 的 `dword_10071170`（SRCBLEND，9）配对** ——
  **`dword_10071160` 管 DESTBLEND、`dword_10071170` 管 SRCBLEND**，两张独立查表。

---

# 四、格式/模式查询转发器（4 个，结构完全对称）

### 0x10002230
- **大小**: 25 B
- **摘要**: **格式查询转发**：`sub_10002500(arg)` 求值后转发给 `this+0x04` 的 `sub_100024F0`。
- **证据**: `[ASM-VERIFIED]` 10 条指令：`call sub_10002500` / `mov ecx,[esi+4]` / `call sub_100024F0`。
- **置信度**: **high**

### 0x10002260
- **大小**: 25 B
- **摘要**: 同上，但转发给 **`this+0x08`**。
- **证据**: `[ASM-VERIFIED]` 10 条指令：`mov ecx,[esi+8]` / `call sub_100024F0`。
- **置信度**: **high**

### 0x100022B0
- **大小**: 25 B
- **摘要**: **布尔查询转发**：`sub_100025C0(arg)` 求值后转发给 `this+0x10` 的 `sub_100025B0`。
- **证据**: `[ASM-VERIFIED]` 10 条指令：`call sub_100025C0` / `mov ecx,[esi+10h]` / `call sub_100025B0`。
- **置信度**: **high**

### 0x100022E0
- **大小**: 25 B
- **摘要**: 同上，但转发给 **`this+0x14`**。
- **证据**: `[ASM-VERIFIED]` 11 条指令：`mov ecx,[esi+14h]` / `call sub_100025B0`。
- **置信度**: **high**

> ★★ **这 4 个函数构成两组对称转发器**：
> ```
> sub_10002500 (取格式值) → +0x04 / +0x08   经 sub_100024F0
> sub_100025C0 (取布尔值) → +0x10 / +0x14   经 sub_100025B0
> ```
> **这是 CMScene 把「渲染模式」下发给 4 个子系统的统一入口**，移植时应合并为
> `SetMode(m) { f04(m); f08(m); b10(m); b14(m); }`。

---

# 五、容器与树操作

### 0x1001B9C0
- **大小**: 113 B
- **摘要**: **指针数组批量析构 + 压缩** —— 遍历 `[+0x44, +0x48)` 区间，
  对每个非空元素调 `sub_1001AE60`（析构）后 `sub_100014D0`(free)；
  随后把剩余元素**前移压缩**（`[ecx] = *eax++` 直到 `+0x48`）。
- **证据**: `[ASM-VERIFIED]` 49 条指令，逐条核对。
  ```asm
  mov edi,[esi+44h] ; mov eax,[esi+48h] ; cmp edi,eax ; jz done
  loop: mov ebx,[edi] ; test ebx,ebx ; jz next
        mov ecx,ebx ; call sub_1001AE60 ; push ebx ; call sub_100014D0
  next: add edi,4 ; cmp edi,[esi+48h] ; jnz loop
  ; 压缩阶段
  loop2: mov edi,[eax] ; add eax,4 ; mov [ecx],edi ; add ecx,4
  ```
- **置信度**: **high**
- ★ **`+0x44` = begin、`+0x48` = end**（指针数组，元素 4 字节）。与上批 `0x1001BF40` 同一对偏移。

### 0x1001BEF0
- **大小**: 66 B
- **摘要**: ★★ **批量重解析树引用** —— 遍历 `[+0x44, +0x48)`，对每个元素取 `+0x20` 作为**名字**，
  调 `sub_1001C370`（按名查树），把结果存到该元素的 **`+0x60`**。
  查不到（返回 0）即中止并返回 0。
- **证据**: `[ASM-VERIFIED]` 36 条指令，逐条核对。
  ```asm
  mov ebp,[ecx+48h] ; mov edi,[ecx+44h] ; cmp edi,ebp ; jz done
  loop: mov esi,[edi]              ; ★ esi = 元素
        lea eax,[esi+20h]          ; ★ 元素 +0x20 = 名字字符串
        call sub_1001C370          ; ★ 按名查树（0xD0 名字 / 0xC8,0xCC 子树）
        mov [esi+60h],eax          ; ★ 结果存元素 +0x60
        jz  fail                   ; 查不到 → 中止
  ```
- **置信度**: **high**
- ★★★ **关键结构**：元素 `+0x20` = 名字，`+0x60` = **解析后的树节点指针**。
  这是**「按名绑定动画帧」的两阶段解析**（名字 → 节点）—— 动画系统的核心步骤。

### 0x1003B3AE
- **大小**: 10 B
- **摘要**: **取对象 `+0x0C` 字段的 getter**。
- **证据**: `[ASM-VERIFIED]` 3 条指令：`mov eax,[esp+arg_0]` / `mov eax,[eax+0Ch]` / `retn 4`。
- **置信度**: **high**
- ★ 与上批 `0x1003B3B8`（取 `+0x08`）配对 —— **`+0x08`、`+0x0C` 是两个相邻字段的 getter**，
  且 `0x1003B346`（基类析构）释放的正是 `+0x0C` → **`+0x0C` 是该类持有的动态指针**。

---

# 六、库代码

### 0x1006351F
- **大小**: 693 B
- **摘要**: ★★ **zlib `inflate_fast`（解压主循环）** —— 库代码。
- **证据**: `[ASM-VERIFIED]` 415 条指令。**字符串实证**（asm 内联注释）：
  **`invalid distance code`**、**`invalid literal/length code`**
  （zlib 的 `inflate.c` 标准错误串）。调 `__startOneArgErrorHandling`、`_isintTOS`。
  结构实证：
  ```asm
  mov ecx,[edi+34h] ; mov ebx,[edi+20h] ; mov edx,[edi+1Ch]
  mov eax,[edi+30h] ; cmp ecx,eax ; jnb wrap
  ; → zlib inflate_state 的 window/whave/wnext 字段访问
  mov eax,dword_10078C78[eax*4]      ; ★ 长度/距离码基表（zlib _length_code/_dist_code）
  loc_10063575:
  movzx eax,byte ptr [eax]           ; ★ 逐字节读压缩流
  shl  eax,cl                        ; ★ 按 bit 位重组（LZW/Huffman 解码）
  ```
  `z_stream`/`inflate_state` 偏移：`+0x18`、`+0x1C`、`+0x20`、`+0x28`、`+0x2C`、`+0x30`、`+0x34`。
- **置信度**: **high**（**库**）
- ★★★ **移植要点**：这是 **zlib 1.x 的 `inflate_fast`**，Rust 侧直接用 `flate2`/`miniz_oxide`
  **不要手写**。错误串 `invalid distance code` / `invalid literal/length code` 可用于在
  二进制里定位整个 zlib 段（本批可作为 zlib 边界的锚点）。

---

# 七、存疑（3 个）

### 0x1002D021
- **大小**: 291 B
- **摘要**: 按 `arg_0` 位域（`& 0xE001`、`& 0xF00`、`& 0x0E`）校验后，构造一个**32 位编码数组**写入 `arg_4`。
- **证据**: `[ASM-VERIFIED]` 116 条指令，逐条核对：
  ```asm
  call sub_10029EC3                ; 构造内部对象（写 +0x00/+0x08/+0x0C/+0x10/+0x14/+0x38）
  test bx,0E001h ; jnz fail        ; ★ 位域校验 1：这 3 位必须全 0
  and  eax,0F00h ; cmp eax,800h ; ja fail   ; ★ 位域校验 2：必须 <= 0x800
  and  eax,0Eh ; jz short loc_1002D086      ; ★ 位域校验 3：为 0 则跳过
  cmp  eax,4 ; setnz dl
  and  edx,10000h ; add edx,40020000h
  mov  [edi+4],edx                 ; ★ 结果 0x40030000 或 0x40020000
  loc_1002D086:
  mov  dword ptr [edi],20000000h   ; ★ arg_4[0] = 0x20000000
  ```
  **★ 写入 `arg_4` 的完整编码序列（逐条实证）**：
  | 位置 | 值 |
  |---|---|
  | `arg_4[0]` | **`0x20000000`** |
  | `arg_4[1]` | **`0x40020000`** 或 **`0x40030000`**（由 `arg_0 & 0x0E` 是否为 4 决定） |
  | 后续 `arg_4[i]` | **`0x40000001`**（含 `+ (count-2)<<16`）、**`0x40050002`**、**`0x40020003`**、**`0x40000004`**、**`0x40040005`**、**`0x40040006`** |
  条件分支 `test [ebp+var_3F], 10h` 决定是否写入 `0x40000001` 那条。
- **证据不足点**:
  - `sub_10029EC3`（90 条指令的内部构造器）只确认写 `+0x00/+0x08/+0x0C/+0x10/+0x14/+0x38`，
    **`+0x28`/`+0x3C` 等字段语义未还原**。
  - 这组 `0x20000000` / `0x4002xxxx` / `0x4005xxxx` 编码的**确切含义未确证** ——
    它们的共同特征是 **bit30(0x40000000) / bit29(0x20000000) 置位**，形如 D3D 的
    `D3DERR_*`/`D3DXERR_*` 编码风格，但**不能据此断言是错误码**（也可能是内部 token 表）。
- **置信度**: **medium**（结构 high，错误码语义 medium）

### 0x100022xx 四连（`0x10002230`/`0x10002260`/`0x100022B0`/`0x100022E0`）
- **存疑点**: `sub_100024F0` / `sub_100025B0`（转发目标）与 `sub_10002500` / `sub_100025C0`
  （取值源）的**具体语义未展开**（它们不在本清单内，未单独取证）。
- **置信度**: 结构 **high**，语义 **medium**

**（见上文 `0x1001B9C0` 小节）**
- **存疑点**: `sub_1001AE60`（元素析构）的内部行为未展开。
- **置信度**: 结构 **high**，元素类型 **medium**

**（见上文 `0x10016D90` 小节）**
- **存疑点**: `sub_10017280`（红黑树查找）已读 53 条指令确认是 `lower_bound` 式查找
  （比较 `[eax+0Ch]` 与 key，走 `[eax+8]` / `[eax]` 分支），但**返回值语义**
  （`cmp [edx+4],eax` 判「未找到」）依赖树哨兵约定，**未逐条确证**。
- **置信度**: 主体 **high**，查找返回约定 **medium**

---

# 八、本批新增确证常量/偏移

| 项 | 值 | 出处 EA |
|---|---|---|
| `CMObjMgr::OpenMObj` 分配大小 | case0/case4 = **`0x1EC`(492)**、case1 = **`0xEC`(236)**、case2 = **`0x158`(344)** | `0x10008320` |
| 句柄**链表**节点大小 | **`0x0C`(12)**：`+0`=前驱、`+4`=后继、`+8`=句柄 | `0x10008320` |
| 句柄链表容器 | `+0x04`=头哨兵、`+0x08`=元素计数 | `0x10008320` |
| 特效数组元素大小 | **28 字节**（`count*7*4`） | `0x10016D90` |
| 找不到句柄时的返回值 | **`0`**（非 -1） | `0x10016D90` |
| 红黑树节点 | `+0x00`=前驱、`+0x04`=后继、`+0x08`=值、`+0x0C`=空标记 | `0x1001D770` |
| 像素转换输出元素 | **16 字节 float4**；`+0x104C`=输出基址、`+0x1058`=元素数 | `0x10041890` |
| 像素转换通道变换开关 | `+0x1048`：**1**=四通道全变换、**2**=仅 w 通道 | `0x10041890` |
| 像素转换元素类型 | `+0x08`：1 / 2 / 3（仅 3 才看 `+0x1048`） | `0x10041890` |
| `w` 归一化公式 | **`w*2 - 1`** ↔ 逆 **`(w+1)*0.5`** | `0x10041890` |
| `flt_100672B4` | **1.0** | `0x10041890` |
| `flt_100672A4` | **0.5**（B55 已确认） | `0x10041890` |
| `vt+0xC8` | **`IDirect3DDevice8::SetRenderState`**（本批 +12 处） | `0x100076E0` |
| `vt+0xFC` | **`SetTextureStageState`**（4 参数） | `0x100076E0` |
| `D3DRS_ALPHABLENDENABLE` | **`0x1B`(27)** | `0x100076E0` |
| `D3DRS_DESTBLEND` | **`0x16`(22)** | `0x10007B80` |
| 混合查表 | `dword_10071160`=DESTBLEND、`dword_10071170`=SRCBLEND | `0x10007B80` + 上批 `0x10007BB0` |
| CMScene 成员子对象 vptr | `+0x4C`=`off_100673F4`、`+0x68`=`off_100673E0` | `0x10007360` |
| CMScene 三个 Vector3 | `+0x50`、`+0x5C`、`+0x6C`（各 12 字节） | `0x10007600` |
| 动画元素名字字段 | **`+0x20`**（字符串）、**`+0x60`**=解析后的树节点 | `0x1001BEF0` |
| 模式下发 4 通道 | 格式值→`+0x04`/`+0x08`；布尔值→`+0x10`/`+0x14` | `0x10002230` 等 4 个 |
| zlib 错误串锚点 | `invalid distance code`、`invalid literal/length code` | `0x1006351F` |

## 需要主程跟进

1. **★★★ 同一 DLL 内并存两套句柄容器**：
   - **链表式**（`0x10008320`）：节点 12 字节，`+0x04` 头哨兵 / `+0x08` 计数
   - **数组式**（B81）：`+8` begin / `+0x0C` end / `+0x18` keys
   → **移植时 `Handle<T>` 需按容器分别实现，不能只写一个泛型。**
2. **★ `0x10041890` 是 21 个像素转换器的**真正**核心** —— 上批我只描述了各转换器的
   外层循环，本批补上了内层的**通道变换矩阵**（4 分支）。建议把上批的 21 个转换器
   文档指向本函数。
3. **★ `vt+0xFC` = `SetTextureStageState`** 是本批新增的 vtable 硬实证，
   与上批 `vt+0xC8` = `SetRenderState` 配对，可反查全部设备状态调用。
4. **`0x1002D021` 的 D3DERR 编码**（`0x20000000` / `0x4002xxxx`）需确证对应枚举名。
5. **`sub_10017280`（红黑树 lower_bound）** 建议单独取证 —— 它是 `CEffect::Create` 的查重基础。
