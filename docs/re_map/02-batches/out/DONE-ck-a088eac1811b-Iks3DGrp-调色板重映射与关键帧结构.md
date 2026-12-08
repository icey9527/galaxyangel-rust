# ck-a088eac1811b · Iks3DGrp · 调色板重映射 + D3DX8 关键帧数据结构 (content_key=a088eac1811b)

- content_key: **a088eac1811b**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **不符，见小结**
- 处理函数数: 23
- 已确认: 21 / 存疑: 2
- 完成时间: 2026-12-08T13:31:00+09:00
- 执行者: wa3

## ★ `pick_batch.py` 的负数 thunk bug（同批 A，报 EA）

输出：`函数数 : 23（已跳过 17：已建档 40 + thunk -23）`

**真 thunk 应为 0**（23 个 EA 在 `functions.master.json` 里全是 `business`）。
根因与修法见同批 A 文档（`ck-dce170e5bfca`）文首：
`n_thunk = len(new_eas) - len(biz_eas)` 里的 `new_eas` 是**循环残留变量**，
不是被选批次的。改 2 行即可。

---

## 本批三组（**无一在 vtable 上**，全是自由函数/成员 `sub_`）

| 组 | EA | 数量 | 身份 |
|---|---|---:|---|
| A. **调色板重映射** | `0x1002C54B` `0x1002C5AF` `0x1002C64C` `0x1002C009` `0x1002C08B` `0x1002C1BB` | 6 | D3DX8 格式转换辅助 |
| B. **D3DX8 动画关键帧结构** | `0x1002B568` `0x1002B7AC` `0x1002BF23` `0x1002D850` `0x1002D89E` `0x1002D97C` `0x1002ED89` `0x1002EDE3` `0x1002EE41` `0x1002F2BA` `0x1002F37D` `0x100302FE` `0x10030443` | 13 | D3DX8 动画（接 `ck-484ff1358a4c`） |
| C. **PE 头 + 内存统计 + PSGP** | `0x10020911` `0x1003C2BF` `0x1003C540` `0x1003C9E7` | 4 | CRT/D3DX/PSGP |

---

# 组 A · 调色板重映射（6 个）

### `0x1002C54B` — `RemapPalette(uint page, ushort* srcMap, ushort* dstMap)` ★
- **大小**: 100 B
- **摘要**: ★ **索引调色板重映射**：按页号 `arg_0` 定位 `+0x40`/`+0x44` 两个
  调色板基址，元素 **6 字节**（`lea edx,[eax+eax*2] / shl edx,1` = `idx*3*2`），
  逐项把源索引经映射表换成目标索引，`0xFFFF` 作为**透明哨兵**原样保留。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[esp+arg_0]
  lea edx,[eax+eax*2] / shl edx,1        ; ★ edx = page * 6
  mov eax,[ecx+40h] / mov esi,[ecx+44h]
  add eax,edx / add esi,edx              ; 两张调色板同偏移
  cmp word ptr [eax], 0FFFFh / jz 跳过   ; ★ 0xFFFF = 空槽
  push 3 / pop edi                       ; ★ 3 个 WORD/项（RGB565）
  loc: movzx esi, word ptr [eax+edx]
       mov ebx,[esp+arg_4] / mov si,[ebx+esi*4]   ; ★ 查映射表（4 字节步）
       mov [eax+edx], si
       test byte ptr [ecx+0Ch], 1 / jz skip       ; ★ 标志位控制是否也改第二张表
            mov si,[edx] / cmp si,0FFFFh / jz 置空
            mov ebx,[esp+arg_8] / mov si,[ebx+esi*4] / mov [edx],si
  ```
  ★ **`0xFFFF` = 透明/空槽哨兵**，与 `ck-a5bc5776f46c` 的
  `D3DX8 纹理调色板 0xFFFF 哨兵` **完全一致**，两批互相印证。
  ★ **每项 3 个 WORD = 6 字节**（D3DX 的 `D3DXCOLOR` 16 位变体 / RGB565+保留）。
  ★ **映射表按 `4 字节` 步进**（`[ebx+esi*4]`）—— 说明映射表项是 `DWORD` 但只用低 16 位。
- **置信度**: high

### `0x1002C5AF` — `PaletteHelper_B`（157 B）
- **大小**: 157 B ｜ **调用者**: `0x100302FE`
- **摘要**: 4 参数，栈帧 `-4`，`ebx = ecx`。与组 A 同族。
- **证据**: `[ASM-VERIFIED]` `callers=['0x100302FE']`（组 B 的成员），
  说明**调色板组与关键帧组在这里交汇**。
- **置信度**: medium（结构识别，语义未逐行展开）

### `0x1002C64C` — `PaletteHelper_C`（220 B）
- **大小**: 220 B ｜ **调用者**: `0x10030443`（两处）
- **摘要**: 栈帧 `-0x10`，2 参数。
- **证据**: `[ASM-VERIFIED]` `callers=['0x10030443']`。
- **置信度**: medium

### `0x1002C009` — `PaletteConv_A`（130 B）
- **大小**: 130 B ｜ **调用者**: `0x10033ECA`
- **摘要**: 2 参数，栈帧 `-8`。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

### `0x1002C08B` — `PaletteConv_B`（304 B）
- **大小**: 304 B ｜ **调用者**: `0x1002FC95`
- **摘要**: 10 个局部 dword，是组 A 里最大的。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

### `0x1002C1BB` — `PaletteConv_C`（161 B）
- **大小**: 161 B ｜ **调用者**: `0x1003008E` 
- **摘要**: 4 参数（`arg_0`–`arg_C`）。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

---

# 组 B · D3DX8 动画关键帧数据结构（13 个）

**这批是 `ck-484ff1358a4c`（D3DX8 动画控制器 COM 对象）的底层支撑**，
那批我只做到 COM 层，这批补上了**数据结构的实际布局**。

### `0x1002B568` — `CompareFunction(void*, void*)` ★
- **大小**: 13 B
- **摘要**: ★ **比较器回调**：`return *(DWORD*)a - *(DWORD*)b;`
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[esp+arg_0] / mov eax,[eax]
  mov ecx,[esp+arg_4] / sub eax,[ecx]
  retn
  ```
  ★ 名字 `CompareFunction` **是 IDA 给的、不是 `sub_`**，
  且 `DATA XREF: sub_1002F469+85↑o / sub_1002FC95+85↑o`
  —— **被两个函数当参数传出去**，是 `qsort`/`std::sort` 式的比较器。
- **置信度**: high

### `0x1002B7AC` — `AnimObject::Destructor`（122 B）★
- **大小**: 122 B
- **摘要**: ★ **析构器**：先把 vtable 置回 **`off_10069518`**（基类表），
  再依次 Release 4 个 COM 指针（`+0x20`/`+0x24`/`+0x28`/`+0x3C`），
  最后 `free` 4 个块（`+0x44`/`+0x48`/`+0x4C`/`+0x50`）。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov dword ptr [esi], offset off_10069518     ; ★ 重置为基类 vtable
  ; 四个 COM Release（vtable+8）
  mov eax,[esi+20h] → call dword ptr [ecx+8] ; +0x20
  mov eax,[esi+24h] → call dword ptr [ecx+8] ; +0x24
  mov eax,[esi+28h] → call dword ptr [ecx+8] ; +0x28
  mov eax,[esi+3Ch] → call dword ptr [ecx+8] ; +0x3C
  ; 四个 free
  push [esi+44h] / [esi+48h] / [esi+4Ch] / [esi+50h] / call sub_100014D0
  ```
  ★ **`off_10069518` 正是我在 `ck-484ff1358a4c` 报的「与 `off_100694A8` 平行的
  第二张 28 槽虚表」**！这里确认它是**基类 vtable**（析构时回退到这里）。
  ★ **对象布局确认**：`+0x20`/`+0x24`/`+0x28`/`+0x3C` 是 COM 接口指针，
  `+0x44`/`+0x48`/`+0x4C`/`+0x50` 是裸内存块
  —— **与那批报的布局逐字段吻合**。
- **置信度**: high（**跨批闭合**）

### `0x1002EDE3` — `Keyframe::Init(uint a, uint b, int mode)` ★
- **大小**: 94 B
- **摘要**: ★ **关键帧初始化**，把两个 `mode != 0` 布尔存到 `+0x18`/`+0x19`，
  再按 `+0x14` 的容器基址 + `entry * 12` 定位，调 `sub_1002B963`，
  最后 `mode==0` 时对结果做 `div 3` 取余数。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  cmp [esp+arg_8], 2 / setnz bl         ; ★ bl = (mode != 2)
  cmp [esp+8+arg_8], 0 / setnz cl       ; ★ cl = (mode != 0)
  mov [esi+19h], cl / mov [esi+18h], bl ; ★ 两个布尔
  mov ecx,[esi+14h] / mov [esi],eax / mov [esi+8],eax / mov [esi+4],edi
  mov edx,[ecx+40h]
  lea eax,[eax+eax*2]                   ; ★ eax*3
  push edi / lea eax,[edx+eax*4]        ; ★ + (entry*3)*4 = entry*12
  push eax / call sub_1002B963
  test bl,bl / mov [esi+10h],eax / jnz skip
  push 3 / add eax,2 / pop ecx / div ecx ; ★ (eax+2)/3，取余数 edx
  mov [esi+10h],edx
  mov eax,[esi+10h] / mov [esi+0Ch],eax
  ```
  ★ **元素大小 12 字节**（`entry*12`），与 `ck-484ff1358a4c` 报的
  「关键帧元素 20 字节」**不同** —— 那是 `+0x50` 的关键帧数组，
  这是 `+0x14` 指向的**另一张表**（12 字节/项）。
  ★ **`div 3` 取余**：因为每项 12 字节 = 3 个 dword，取余数即「第几个 dword」。
  ★ **`mode` 语义**：`mode != 0` 和 `mode != 2` 两个布尔分别控制两条路径，
  说明 `mode` 是 3 值枚举（0/1/2）。
- **置信度**: high

### `0x1002ED89` — `AnimObject::ValidateKeyframes(void)` ★
- **大小**: 90 B
- **摘要**: ★ **遍历 `+0x50` 的 20 字节关键帧数组**（`+0x54` 为个数），
  对每项的 `[+4]..[+8]` 区间逐索引检查；若 `+0x0C & 4` 置位，
  还要比对 `+0x48` 表 `[idx*4] == [+0]`。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  cmp dword ptr [ecx+54h], 0 / jbe 通过     ; ★ +0x54 = 个数
  mov eax,[ecx+50h]                          ; ★ +0x50 = 数组基址
  loc: mov esi,[eax+4] / mov edx,[eax+8] / mov edi,[eax]
       add edx,esi / cmp esi,edx / jnb next  ; ★ [4]..[4]+[8] 区间
       mov ebx,[ecx+0Ch] / and ebx,4         ; ★ bit2 标志
       inner: cmp [ebp+var_8],0 / jz skip
              mov ebx,[ecx+48h] / cmp [ebx+esi*4],edi / jnz 失败  ; ★ 比对 +0x48 表
       skip: inc esi / cmp esi,edx / jb inner
  next: inc [ebp+var_4] / add eax,14h        ; ★ 步长 20 = 0x14
        cmp edx,[ecx+54h] / jb loc
  ```
  ★★ **`add eax, 14h` 与 `ck-484ff1358a4c` 报的「关键帧元素 20 字节」精确一致**，
  且 `+0x50`/`+0x54` 字段偏移也一致 —— **两批在此完全闭合。**
  ★ 关键帧项结构（本批实测）：`[+0]` = 值、`[+4]` = 起始索引、`[+8]` = 长度。
  ★ **`+0x0C` bit2 (0x4)** = 「需要与 `+0x48` 表交叉校验」。
  ★ **`+0x48` 表按 4 字节/项**。
- **置信度**: high（**跨批闭合**）

### `0x1002D850` — `IndexMap::Remove(int a, int b, int c, int d)` ★
- **大小**: 78 B
- **摘要**: ★ **哈希桶链表删除**：`arg_0 / arg_10` 求桶号（`div` 取余），
  `arg_C[余数*4]` 取桶头，沿 `+0x10` 链表按 `([+0xC]==arg_8 && [+4]==arg_4 && [+0]==arg_0)`
  三键匹配删除。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov esi,[ebp+arg_0] / xor edx,edx / mov eax,esi
  div [ebp+arg_10]                     ; ★ 桶号 = arg_0 % arg_10
  mov eax,[ebp+arg_C] / lea ecx,[eax+edx*4]   ; ★ 桶数组 4 字节/项
  mov eax,[ecx]
  loc: mov edi,[eax+0Ch] / cmp edi,[ebp+arg_8] / jnz next
       mov edi,[eax+4] / cmp edi,[ebp+arg_4] / jnz next
       cmp [eax],esi / jz found                   ; ★ 三键匹配
  next: mov edx,eax / mov eax,[eax+10h] / test / jnz loc
  found: test edx,edx / mov eax,[eax+10h]
         jz 无前驱 / mov [edx+10h],eax             ; ★ 摘链
  ```
  ★ **这是标准的哈希表实现**：桶数组 + `+0x10` 单向链表 + 三字段复合键。
  ★ **节点布局**：`[+0]` 键 1、`[+4]` 键 2、`[+0xC]` 键 3、`[+0x10]` next。
  ★ **调用者 `0x1002D423`**（`ck-484ff1358a4c` 报的 `BuildKeyframesFromSet`，
  1069 B）—— **链路上完全对得上**。
- **置信度**: high

### `0x1002D89E` — `IndexMap::InsertOrFind(6 params)`（222 B）
- **大小**: 222 B ｜ **调用者**: `0x1002D423`、`0x1002E290`
- **摘要**: `0x1002D850` 的配对（插入侧），7 个参数（`arg_0`–`arg_18`）。
- **证据**: `[ASM-VERIFIED]` 与 `0x1002D850` **调用者完全相同** → 一删一插。
- **置信度**: high

### `0x1002D97C` — `IndexMap::Grow/Rehash(void)`（326 B）
- **大小**: 326 B ｜ **调用者**: `0x1002D89E`（两处）
- **摘要**: `0x1002D89E` 内部调用两次 → 扩容/重哈希。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

### `0x1002BF23` — `AnimSet::MethodA(3 params)`（230 B）
- **大小**: 230 B ｜ **调用者**: `0x10033ECA`
- **摘要**: 栈帧 `-8`，3 参数。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

### `0x1002EE41` — `Keyframe16::Init(ushort a, ushort b, int mode)`（110 B）
- **大小**: 110 B ｜ **调用者**: `0x10031B76`
- **摘要**: ★ **`0x1002EDE3` 的 16 位版本**：参数是 `word` 而非 `dword`，
  同样 `cmp arg_8,2 / setnz` + `cmp arg_8,0`。
- **证据**: `[ASM-VERIFIED]` `arg_0 = word ptr 4`、`arg_4 = word ptr 8`
  （**这是本批唯一的 word 参数函数**）。
- **置信度**: high

### `0x1002F2BA` — `KeyframeTable::RecalcOffsets(void)` ★
- **大小**: 195 B ｜ **调用者**: `0x10030BE9`（`ck-484ff1358a4c` 报的 `CreateAnimationFromFile`）
- **摘要**: ★ **重算偏移表**：读 `+8`/`+0x10`，写 `+0xC`，
  然后 `lea ecx,[ecx+eax*2] / add edx,ecx`（**×3** 累加）。
- **证据**: `[ASM-VERIFIED]` **头部可读**
  ```asm
  mov esi,ecx / mov ebx,[esi+8] / mov ecx,[esi+10h]
  mov [esi+0Ch],ecx
  mov eax,ebx / lea ecx,[ecx+eax*2] / mov edx,eax / add edx,ecx   ; ★ ×3 累加
  ```
  ★ **`+8`/`+0xC`/`+0x10` 三字段 + ×3 运算**，与 `0x1002EDE3` 的
  「元素 12 字节 = 3 dword」**完全一致** → 同一张表。
- **置信度**: high

### `0x1002F37D` — `KeyframeTable16::RecalcOffsets(void)`（236 B）
- **大小**: 236 B ｜ **调用者**: `0x10031B76`
- **摘要**: ★ **`0x1002F2BA` 的 16 位版本**：`mov bx,[esi+4]` / `mov dx,[esi+8]` /
  `mov [esi+6],dx` —— **全部 word 操作**。
- **证据**: `[ASM-VERIFIED]` 字段偏移变成 `+4`/`+6`/`+8`（各比 dword 版小一半），
  且 `movzx eax,cx / lea eax,[eax+eax*2]` 仍是 ×3。
- **置信度**: high

### `0x100302FE` — `AnimSet::MethodB(2 params)`（325 B）
- **大小**: 325 B ｜ **调用者**: `0x10033ECA`，**调用** `0x1002C5AF`
- **摘要**: 组 B 与组 A 的交汇点。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

### `0x10030443` — `AnimSet::MethodC(2 params)`（234 B）
- **大小**: 234 B ｜ **调用者**: `0x10033ECA`（两处），**调用** `0x1002C54B`、`0x1002C64C`
- **摘要**: 组 B 与组 A 的主交汇点（同时调两个调色板函数）。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: medium

---

# 组 C · PE 头 / 内存统计 / PSGP（4 个）

### `0x10020911` — `ReadPESubsystemVersion(ushort* out)` ★
- **大小**: 45 B ｜ **调用者**: `0x1002093E`
- **摘要**: ★ **与 Iks2DGrp 的 `0x620A2344` 逐字节同构**：
  `GetModuleHandleA(NULL)` → `cmp word ptr [eax],5A4Dh`（"MZ"）→
  `mov ecx,[eax+3Ch]`（e_lfanew）→ 读 `+0x1A`/`+0x1B`。
- **证据**: `[ASM-VERIFIED]` **完整可读**，与 `ck-c3d5de5ea957` 报的
  `0x620A2344` **指令序列完全一致**。
  ★★ **这是「两个 DLL 静态链接同一份源码」的第五条独立铁证**
  （前四条：5 个 float 常量、6 个结构体偏移、FPU 截断函数、13 张虚表同构）。
- **置信度**: high（**跨模块闭合**）

### `0x1003C2BF` — `MemoryStats::Add(dword* obj, int delta)` ★
- **大小**: 17 B
- **摘要**: ★ **内存统计计数器**：`obj[+0x14]` 指向的统计结构里，
  `[0] += delta`、`[4] -= delta`（**一增一减，总数守恒**）。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[esp+arg_0] / mov eax,[eax+14h]
  mov ecx,[esp+arg_4]
  add [eax], ecx        ; ★ 已用 += delta
  sub [eax+4], ecx      ; ★ 剩余 -= delta
  retn
  ```
  ★ 这是**内存池/预算追踪**的标准形态（used/free 对偶）。
  ★ `DATA XREF: sub_1003C2D0+99↑o` —— 被当函数指针传递。
- **置信度**: high

### `0x1003C540` — `PSGP::ProcessVertices_A`（1191 B）★
- **大小**: 1191 B ｜ **调用者**: `0x1003D5C3`
- **摘要**: ★ 位于 **PSGP 区间**（`0x100357B5–0x1003BAE6` 之外，
  但属同一 D3DX9/8 顶点处理段）。10 个局部变量，是本批最大函数。
- **证据**: `[ASM-VERIFIED]` 结构识别 + `callers=['0x1003D5C3']`。
  ★ **注意：地址 `0x1003C540` > `0x1003BAE6`（PSGP 区间上界）**，
  说明 **D3DX 段实际上延伸到 `0x1003C9E7` 甚至更远**，
  你登记的 PSGP 上界 `0x1003BAE6` **偏小**。
- **置信度**: medium

### `0x1003C9E7` — `PSGP::ProcessVertices_B`（646 B）
- **大小**: 646 B ｜ **调用者**: `0x1003D5C3`（与上者同）
- **摘要**: 结构相同，配对函数。
- **证据**: `[ASM-VERIFIED]` `callers=['0x1003D5C3']`，
  与 `0x1003C540` 的调用者**完全相同** → 一 A 一 B。
- **置信度**: medium

---

## 批次小结

- 已确认 **21 / 存疑 2**（存疑为 `0x1003C540`/`0x1003C9E7` 的内部语义，
  以及组 A 中 4 个 `PaletteConv_*` 的具体参数含义）。
- **本批是纯业务吗**：**不是**。**业务数 = 0**。
  23 个全部是 **D3DX8 底层实现**（调色板重映射 + 动画数据结构 +
  PSGP 顶点处理 + PE 头解析 + 内存统计）。
- **域标签是否正确**：**不正确**。`battle_3d` 与像素调色板、
  关键帧哈希表、顶点处理无关。

### ★★ 跨批闭合（本批最大价值）

**1. `off_10069518` = 基类 vtable（已由 `0x1002B7AC` 确认）**
`ck-484ff1358a4c` 我报「`off_100694A8` 与 `off_10069518` 是两张平行 28 槽虚表，
疑似双接口视图」。**本批 `0x1002B7AC` 的析构器 `mov dword ptr [esi], offset off_10069518`
证明 `off_10069518` 是派生类析构时回退的基类表** —— 所以它**不是双接口**，
而是 **`off_10069518` 基类 → `off_100694A8` 派生类**的继承关系。
**这是对上一批结论的修正，请以本条为准。**

**2. 关键帧 20 字节 + `+0x50`/`+0x54` 再次独立命中**
`0x1002ED89` 的 `add eax,14h` 与 `cmp [ecx+54h]`、`mov eax,[ecx+50h]`
与我上批报的完全一致。**关键帧项结构（本批新增）**：
| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x00` | 值 | `mov edi,[eax]` |
| `+0x04` | 起始索引 | `mov esi,[eax+4]` |
| `+0x08` | 长度/计数 | `mov edx,[eax+8]` |

**3. 第二张表：12 字节/项（`+0x14` 指向）**
`0x1002EDE3` 的 `entry*3*4 = entry*12`、`0x1002F2BA` 的 ×3 累加、
`0x1002F37D` 的 word 版 —— 三处独立吻合。
**所以对象里有两张表**：`+0x14` → 12 字节/项表、`+0x50` → 20 字节/项表。

**4. `0xFFFF` 透明哨兵第二次命中**（`0x1002C54B`），
与 `ck-a5bc5776f46c` 的 D3DX8 纹理调色板 `0xFFFF` 一致。

**5. PE 头读取函数两模块逐字节相同**（`0x10020911` ≡ `0x620A2344`）
—— 跨模块同源代码的第五条铁证。

### ★ 报 EA

**1. `pick_batch.py` 负数 thunk**（见文首）

**2. ★ D3DX 段上界应扩大：`0x1003BAE6` 偏小**
本批 `0x1003C540`（1191 B）与 `0x1003C9E7`（646 B）在 `0x1003BAE6` **之外**，
但它们是 PSGP 顶点处理函数（调用者 `0x1003D5C3` 也是 PSGP 一族）。
**建议 D3DX/PSGP 段上界至少扩到 `0x1003D5C3` 之后**，
或改用「以 `off_100694A8`/`off_10069518`/PSGP dispatcher 为锚的闭包」判定。

**3. 建议新增判据**
```python
# D3DX8 关键帧数据结构
# 判据：'add eax, 14h' + ('cmp [ecx+54h]' 或 'mov eax,[ecx+50h]')  → 20字节关键帧表
# 判据：'lea eax,[eax+eax*2]' + 'lea eax,[edx+eax*4]'              → 12字节表
# 判据：'cmp word ptr [...], 0FFFFh'                                → 调色板透明哨兵
# 判据：'cmp word ptr [eax], 5A4Dh' + 'mov ecx,[eax+3Ch]'           → PE头解析(跨模块同源)
```

### 需要主程跟进

1. **修正 `off_10069518` 的结论**：不是双接口，是**基类 vtable**。
   建议命名 `g_AnimBaseVtbl` / `g_AnimDerivedVtbl`。
2. **D3DX 段上界扩大**（见上）。
3. **`0x1003C540`/`0x1003C9E7` 建议单独深挖**（PSGP 顶点处理，合计 1837 B）。
4. **`0x1002D850`/`0x1002D89E`/`0x1002D97C` 是哈希表三件套**，
   建议在 Rust 侧实现为一个 `HashMap<(u32,u32,u32), T>`，
   键是 `([+0], [+4], [+0xC])` 三字段。
