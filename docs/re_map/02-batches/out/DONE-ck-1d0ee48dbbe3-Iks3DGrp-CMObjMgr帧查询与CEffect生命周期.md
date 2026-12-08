# B030 · Iks3DGrp · 帧/动画查询与 CEffect 生命周期 (content_key=1d0ee48dbbe3)

- 批次 ID: B030
- content_key: 1d0ee48dbbe3
- 模块: Iks3DGrp
- 功能域: anim（队列标注），实际更接近「场景对象句柄查询 + 特效对象生命周期」
- 处理函数数: 10
- 已确认: 10 / 存疑: 0
- 完成时间: 2026-12-08T10:52:00+09:00
- 执行者: wa3

## 取证方式

- 证据源：`reverse/ida_asm/Iks3DGrp.dll.asm`（imagebase `0x10000000`），函数边界按 `proc near`/`endp` 解析。
- 本模块**无伪 C**，全部结论逐条读机器码得出，故每条都是 `[ASM-VERIFIED]`。
- 本批 10 个函数**全部带 MSVC 装饰名**，无一匿名 `sub_*`，是质量最高的一批。

### 本批统一模式：`CMObjMgr` 句柄解引用头部

除 CEffect 的两个构造/析构与两个 `operator=` 外，8 个 `CMObjMgr` 成员函数共用同一段
**逐字节相同**的句柄校验头部（含 `sar 2` 表步长）：

```asm
mov  esi, [ecx+10h]      ; this->m_pTable（表描述块）
mov  edi, [esp+8+arg_0]  ; Handle = (世代<<16)|索引
test edi, edi ; jz fail
mov  edx, [esi+4]        ; 表基址
mov  eax, edi
and  eax, 0FFFFh         ; 取索引
test edx, edx ; jz fail
mov  ecx, [esi+8]
sub  ecx, edx
sar  ecx, 2              ; ★ 步长 4B（指针表）——与 CEffect 的 sar 4 不同
cmp  eax, ecx ; jnb fail ; 越界检查
mov  ecx, [esi+14h]      ; 世代数组
shr  edi, 10h            ; 取世代
cmp  [ecx+eax*4], edi    ; 世代比对（防 ABA）
jnz  fail
lea  eax, [edx+eax*4]    ; 槽地址
test eax, eax ; jz fail
mov  eax, [eax]          ; ★ 再解一层：槽里是指针
```

**结论**：`CMObjMgr` 的模型表是 **`void* 指针数组`（4B 步长）+ 世代数组**，
`(世代<<16)|索引` 的句柄语义与任务书一致；但**表里存的是指针，需要二次解引用**
（`mov eax,[eax]` 之后才拿到 CModel 对象，再走 `mov edx,[eax]` 取 vtable）。

## 函数明细

### `0x10008F60` — `CMObjMgr::GetFrameIndex(Handle<tagModel>, char const*)`
- **大小**: 86 B
- **摘要**: 按**帧名**查模型内帧索引；句柄无效/无此帧统一返回 `dword_10071108`（初值 `0xFFFFFFFF` = -1）。
- **证据**: `[ASM-VERIFIED]` 校验头后 `mov ecx,eax / mov edx,[eax] / call dword ptr [edx+1Ch]`，
  只传 1 个参数（`push arg_4`）→ `CModel::GetFrameIndex(char const*)` 走 **模型虚表 +0x1C**。
  失败分支 `mov eax, dword_10071108`（数据段 `dd 0FFFFFFFFh`）。
- **调用者**: 无静态直接调用者（仅 `.rdata:off_1006EDB8` 导出表引用）
- **置信度**: high

### `0x10008FC0` — `CMObjMgr::GetParentFrameIndex(Handle<tagModel>, ulong)`
- **大小**: 86 B
- **摘要**: 取某帧的父帧索引，失败返回 -1。
- **证据**: `[ASM-VERIFIED]` 与上条同构，虚表槽 **+0x20**，参数 1 个（ulong）。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x10009020` — `CMObjMgr::GetFrameWorldMatrix(Handle<tagModel>, ulong, XMath::Matrix&)`
- **大小**: 91 B
- **摘要**: 取帧的世界矩阵写入调用者的 `XMath::Matrix&`。
- **证据**: `[ASM-VERIFIED]` 虚表槽 **+0x24**，两个参数 `push arg_8(矩阵) / push arg_4(帧索引)`，
  `retn 0Ch`（3 个参数）与签名一致。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x10009080` — `CMObjMgr::GetFrameLocalMatrix(Handle<tagModel>, ulong, XMath::Matrix&)`
- **大小**: 91 B
- **摘要**: 取帧的局部矩阵。
- **证据**: `[ASM-VERIFIED]` 与上条同构，虚表槽 **+0x28**；`retn 0Ch`。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x10009430` — `CMObjMgr::GetAnimationIndex(Handle<tagModel>, char const*)`
- **大小**: 84 B
- **摘要**: 按**动画名**查动画索引，失败返回 -1。
- **证据**: `[ASM-VERIFIED]` 虚表槽 **+0x6Ch**；失败分支 `or eax, 0FFFFFFFFh`。
  与 `GetFrameIndex` 同构但槽位差别大（0x1C vs 0x6C），说明「帧」与「动画」是两个独立子表。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x100095A0` — `CMObjMgr::UpdateEffect(Handle<tagModel>, float)`
- **大小**: 86 B
- **摘要**: 把 `dt` 推进给特效/模型对象；**成功返回 0，失败返回 -1**（与上面几个取索引的函数返回值语义相反）。
- **证据**: `[ASM-VERIFIED]` 虚表槽 **+0x44**，传 float；两条返回路径分别是 `or eax,-1` 与 `xor eax,eax`。
  `; CODE XREF: CEffect::Update(float)+225↓p` —— 唯一直接调用者在 `CEffect::Update` 里。
- **调用者**: `CEffect::Update(float)` @ `0x10016900`
- **置信度**: high

### `0x10015F40` — `CEffect::CEffect(CMScene&)`
- **大小**: 407 B（SEH 函数，无 `sub_` 名）
- **摘要**: `CEffect` 构造函数。把场景指针存 `+0`；`[+0x10, +0x114)` 共 `0x41` 个 dword 清零；
  在**静态共享 map**（`dword_100793C8` = `_Nil` 指针、`dword_100793C4` = 引用计数，
  全程 `_Lockit` 加锁）里挂一个 0x24 字节节点头填 `[+4]`；
  再分配 0x30 字节结构填 `[+8]`（12 个 dword 置 0，逐 dword 写说明是按字段初始化而非 memset）；
  最后分配 0x0C 字节自环链表头（`mov [eax],eax / mov [eax+4],eax`）填 `[+0Ch]`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov  [ebp+0], eax            ; +0 = CMScene*
  mov  ecx, 41h ; lea edi,[ebp+10h] ; rep stosd   ; +0x10..+0x114 清零（0x104 B）
  mov  [ebp+114h], ebx ; mov [ebp+118h], ebx      ; +0x114/+0x118 清零 → 对象尾在 0x11C
  push 24h ; call sub_1001A9B0 ; mov [esi+4], eax ; 态 map 节点
  push 30h ; call sub_100013F0 ; ... 12 个 dword 清零 ; mov [ebp+8], eax
  push 0Ch ; call sub_100013F0 ; mov [eax],eax / mov [eax+4],eax ; mov [ebp+0Ch], esi
  ```
  **对象布局（实测）**：`+0`=CMScene*、`+4`=节点、`+8`=0x30 子结构、`+0xC`=0x0C 自环链表，
  大小 ≥ `0x11C`。与任务书「CEffect 表步长 sar 4（16B 内联）」不冲突——这里说的是
  `CEffect` **对象自身**布局，不是句柄表。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x100160E0` — `CEffect::~CEffect(void)`
- **大小**: 156 B
- **摘要**: 先 `CEffect::Release()`，再依次释放 `+4`（map 节点，先 `sub_10016180` 清内容再 `free`）、
  `+8`（0x30 结构，`sub_10009840` 清内容）、`+0xC`（遍历自环链表逐节点 `free` 并维护 `[edi+8]` 计数，
  最后释放链表头本身）。每条路径都把字段写回 0。
- **证据**: `[ASM-VERIFIED]` `call ?Release@CEffect@@QAEJXZ` 在最前；
  链表遍历用 `mov eax,esi / mov esi,[esi]` 直到回到表头，节点按 `[eax]`/`[eax+4]` 双指针摘链
  （`mov [ecx],edx / mov [ecx+4],edx`）——标准侵入式双向链表 unlink。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x10001E20` — `CMObjMgr::operator=(CMObjMgr const&)`
- **大小**: 22 B
- **摘要**: 编译器生成的成员级拷贝：`rep movsd` 复制 **5 个 dword（20 B）**。
- **证据**: `[ASM-VERIFIED]` `mov ecx,5 / rep movsd`。**20 B 就是 `CMObjMgr` 的「可拷贝前缀」大小**，
  结合前面 `[ecx+0x10]`=表描述块、`[ecx+0x18]`/`[ecx+0x1C]`/`[ecx+0x20]`… 等字段，
  说明 `CMObjMgr` 真正可拷贝的核心状态很小，其余是大块成员（不在拷贝范围）。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

### `0x10001E70` — `CFlare::operator=(CFlare const&)`
- **大小**: 22 B
- **摘要**: 同上，`rep movsd` 复制 **0x10 个 dword（64 B）**。
- **证据**: `[ASM-VERIFIED]` `mov ecx,10h / rep movsd`。
  由此 `CFlare` 的可拷贝前缀 = **64 B**，是 `CMObjMgr` 的 3.2 倍。
- **调用者**: 无静态调用者（导出表引用）
- **置信度**: high

## 批次小结

- 已确认 **10 / 存疑 0**。10 个函数全带 MSVC 装饰名，语义无歧义。
- **本批是纯业务吗**：**是**。无 D3DX8 PSGP（`sub_1003B9F0`）、无 libpng/zlib 判据串、
  无 libjpeg 错误表引用、无 STL 哨兵（`dword_100791F0` 在本批 10 个函数里**一次都没出现**）。
  CEffect 构造/析构里出现的 `??0_Lockit` / `??1_Lockit` 是 VC6 CRT 的锁对象，
  但**调用方是业务函数**，`_Lockit` 本身不在本批 EA 列表里，不算漏剔。
- **域标签是否正确**：**基本正确但偏窄**。队列给 `anim`，实际这批是
  「`CMObjMgr` 的帧/动画**查询**接口（6 个）+ `CEffect` 构造/析构（2 个）+ 两个 `operator=`（2 个）」。
  查询接口确实是 anim 域的入口层，但没有一个函数真正**跑**动画（推进时间的 `CEffect::Update`
  在 `0x10016900`，不在本批）。若要更准，建议标 `scene_obj_api`。
- **关键线索**：
  1. `CMObjMgr` 模型表步长 **`sar 2`**，且表项**再解一层指针**才到 CModel；
     世代数组在表描述块 `+0x14`，用于 `(世代<<16)|索引` 的 ABA 防护。8 个函数共用同一头部，
     **Rust 侧应抽成一个 `resolve_handle(mgr, h) -> Option<&mut Model>`**，不要逐个重写。
  2. 模型虚表槽位实测映射：`+0x1C` GetFrameIndex、`+0x20` GetParentFrameIndex、
     `+0x24` GetFrameWorldMatrix、`+0x28` GetFrameLocalMatrix、`+0x44` UpdateEffect(float)、
     `+0x6C` GetAnimationIndex。这是 `CModel`/`CEffect` 共用接口的一部分，**6 个槽位可直接命名**。
  3. **失败返回值不统一**：取索引类返回 `dword_10071108`（-1，也是个可写全局），
     但 `UpdateEffect` 返回 0/-1。移植时不要一律 `Option` 化，否则调用方语义会变。
  4. `CEffect` 对象大小 ≥ `0x11C`，内部有 `0x30` 子结构 + `0x0C` 自环侵入式链表 +
     `0x24` 静态 map 节点。**Rust 侧不要照抄这套手工链表**，用 `Vec`/`BTreeMap` 等价表达即可，
     但要注意 `[+8]` 那个 0x30 结构的 12 个字段顺序。
- **需要主程跟进**：
  1. **`off_1006EDB8` 不是虚表，是 DLL 的 Export Address Table**。
     `.asm` 第 175694 行原文带注释 `; Export Address Table for Iks3DGrp.dll`，
     且整块是 `dd rva <装饰名>` 形式、带逐条注释的导出名。
     `functions.master.json` 里把这批函数标成 `vtable: ["off_1006EDB8[0x84]"]` 等，
     **这个 `vtable` 字段对本模块是误标**，会污染 `VTABLES.md`（虚表总数/槽数虚高）。
     建议：Iks3DGrp 的 `vtable_count=122 / vtable_slots=623` 需要把导出表条目剔掉重算。
  2. `dword_10071108`（初值 -1）、`dword_100793C4`/`dword_100793C8`（CEffect 静态 map 的
     引用计数与 `_Nil`）需要进全局符号表并命名。
  3. `CMObjMgr`、`CFlare` 的**可拷贝前缀大小**已知（20 B / 64 B），可据此反推完整布局。
