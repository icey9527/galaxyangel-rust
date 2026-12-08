# ck-3df3066e1971 · Iks3DGrp · VC6 locale facet + CMObjMgr 场景句柄表 (content_key=3df3066e1971)

- 批次 ID: B032（会漂移，实际标识看 content_key）
- content_key: **3df3066e1971**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— 不符，见小结
- 处理函数数: 40
- 已确认: 33 / 存疑: 7
- 完成时间: 2026-12-08T11:24:00+09:00
- 执行者: wa3

## 本批组分（**两个完全不同的东西被切成了一批**）

| 组 | EA 区间 | 数量 | 真实身份 |
|---|---|---:|---|
| A. **VC6 `<locale>` facet 体系（纯 STL/CRT）** | `0x10001E90`–`0x10002740` | 22 | `std::locale::facet` 虚表族 + `_atexit` 桩 |
| B. **`CMObjMgr` 场景对象容器（业务）** | `0x10002760`–`0x10003390` | 18 | 句柄表 / 模型 map / 设备失效恢复 |

> **A 组是本批真正的分类漏洞**，B 组是正常业务。

---

# A 组 · VC6 `<locale>` facet 体系（22 个，**应剔除为 library**）

## 铁证链

1. **虚表里直接躺着 CRT 的 locale 析构器**
   `off_100671FC dd offset ??_Gfacet@locale@std@@UAEPAXI@Z`（asm 实测）。
   这是 VC6 `std::locale::facet` 的**删除析构器**（scalar deleting destructor），
   符号名 `_Gfacet` 就写在 `.rdata` 里。
2. **基类虚表是 `__purecall`**
   `off_100671D4 dd offset __purecall` —— 抽象 facet 基类的纯虚函数槽。
   全文件共 **16 处 `__purecall` 引用**，这一组虚表占了主要部分。
3. **`id` 参数是 facet 的运行时类型编号**
   每个派生 facet 构造函数的第一实参是**小整数 id**：
   `sub_10001E90`→`1`、`sub_10001EF0`→`3`、`sub_10001FB0`→`?`、`sub_10002010`→`?`、
   `sub_100024B0`→`4`、`sub_10002570`→`5`。
   全部存进 `[this+4]`，且 `[this+8]` 存特征值 —— 与 VC6
   `locale::facet::facet(size_t refs, size_t id)` 的 `_Id`/`_Refs` 两字段布局一致。
4. **`0x10002070` 一次性构造所有 facet** —— 这是 `std::locale::_Init()` 的标准形态：
   ```asm
  call sub_100013F0  ; operator new(...)
  call sub_100024B0  ; new facet #id
  call sub_10001E90  ; new facet #id
  call sub_10001FB0
  call sub_10001EF0
  call sub_10002010
  ...
  mov [esi+14h], eax ; 存进 locale 对象
   ```
5. **12 个 `_atexit` 桩**（本组几乎每 2 个函数配 1 个）：
   `0x10001ED0` `0x10001F70` `0x10001FF0` `0x10002050` `0x10002490` `0x100025D0` `0x10002740`
   都是同一模板（读 `byte_100797EC` bit0 一次性标志 → `_atexit(nullsub_5)`）。
   全文件 `byte_100797EC` 共 **43 处引用**，说明整个 DLL 有大量静态对象需要注册析构。
6. **`0x100025F0` 的 vtable 是 `off_100671FC`（含 `_Gfacet`）、对象体 0x5C**
   `mov dword ptr [edx], offset off_100671FC` + `rep stosd`（`ecx=10h` → 64 B）+ `[+0x1C]`
   起点 = 0x5C 字节对象。这是 `std::locale::facet` 的派生类（`num_get`/`num_put` 一族）。

**结论：这 22 个函数一行业务逻辑都没有，全部是 VC6 静态 STL 的 locale 子系统。**

## A 组函数明细

### `0x10001E90` — `locale::facet 派生类 ctor (id=1)`
- **大小**: 29 B ｜ **证据**: `[ASM-VERIFIED]` `push 1 / call sub_10001F90 / mov dword ptr [esi],offset off_100671C4 / mov [esi+8],eax`
- **摘要**: 调基类 ctor 传入 id=1，装 `off_100671C4` 虚表，存特征值。｜**置信度**: high

### `0x10001ED0` — `静态 facet 的 _atexit 桩 #1`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]` `.data:10071008↓o` + `byte_100797EC` + `call _atexit`
- **摘要**: 一次性注册 `nullsub_5`。｜**置信度**: high（CRT 桩）

### `0x10001EF0` — `locale::facet 派生类 ctor (id=3)`
- **大小**: 29 B ｜ **证据**: `[ASM-VERIFIED]` `push 3 / off_100671CC / mov [esi+8],al`（**值是字节**不是 dword）
- **摘要**: id=3 的 facet，特征值是 1 字节。｜**置信度**: high

### `0x10001F70` — `静态 facet 的 _atexit 桩 #2`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]` `.data:1007100C↓o`
- **摘要**: 同上。｜**置信度**: high（CRT 桩）

### `0x10001F90` — `locale::facet::facet(size_t id)`（**基类构造函数**）
- **大小**: 18 B ｜ **证据**: `[ASM-VERIFIED]` `mov [eax+4],ecx / mov dword ptr [eax],offset off_100671D4`
- **摘要**: ★ 抽象基类 ctor：`[+0]` = `off_100671D4`（**只有 `__purecall` 的纯虚表**），`[+4]` = id。
  被本组 6 个派生 ctor 调用。｜**调用者**: 6 处 ｜**置信度**: high

### `0x10001FB0` — `locale::facet 派生类 ctor`
- **大小**: 29 B ｜ **证据**: `[ASM-VERIFIED]` `call sub_10001F90 / off_100671DC`
- **摘要**: 派生 facet，vtable `off_100671DC` → `loc_10001FD0`（转发到 `0x10007B80`）。｜**置信度**: high

### `0x10001FF0` — `_atexit 桩 #3`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]` `.data:10071010↓o`｜**置信度**: high（CRT 桩）

### `0x10002010` — `locale::facet 派生类 ctor`
- **大小**: 29 B ｜ **证据**: `[ASM-VERIFIED]` `off_100671E4` → `loc_10002030`
- **摘要**: 派生 facet。｜**置信度**: high

### `0x10002050` — `_atexit 桩 #4`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]` `.data:10071014↓o`｜**置信度**: high（CRT 桩）

### `0x10002070` — `std::locale::_Init()`（**locale 总装**）
- **大小**: 322 B（SEH）
- **摘要**: ★ VC6 `locale::_Init` 的完整形态：6 次 `operator new` + 6 个 facet 构造 +
  按 `[esi+14h]` 汇总。**locale 单例的构造入口**。
- **证据**: `[ASM-VERIFIED]`（调用序列逐条核对）
  ```asm
  call sub_100013F0 ; new
  call sub_100024B0 ; facet(id=4)
  call sub_100013F0 ; new
  call sub_10001E90 ; facet(id=1)
  call sub_100013F0 ; new
  call sub_10001FB0
  call sub_100013F0 ; new
  call sub_10001EF0 ; facet(id=3)
  call sub_100013F0 ; new
  call sub_10002010
  call sub_100013F0 ; new
  call sub_10002570 ; facet(id=5)
  mov [esi+14h], eax
  ```
- **调用者**: `0x10007320`、`0x10007360`（`locale` 单例初始化序列）｜**置信度**: high

### `0x100021C0` — `locale facet 容器析构（6 指针 free）`
- **大小**: 61 B ｜ **证据**: `[ASM-VERIFIED]` 连续 6 次 `mov e/N/D/A/C/edx,[esi+X] / push / call sub_100014D0`
- **摘要**: 释放 `+0..+0x14` 6 个指针字段。｜**调用者**: 5 处 ｜**置信度**: high

### `0x10002200` / `0x10002230` / `0x10002260` — `facet 设置器（long/short 族）`
- **大小**: 24 / 25 / 25 B
- **证据**: `[ASM-VERIFIED]` 三者同构：`call sub_10002500`（取 id）→ `mov ecx,[esi+0 / +4 / +8]` → `call sub_100024F0`（写入）
- **摘要**: 把三个不同的 facet 指针分别写进 `+0`/`+4`/`+8`。｜**调用者**: 均为 `0x10007600`｜**置信度**: high

### `0x10002280` / `0x100022B0` / `0x100022E0` — `facet 设置器（byte 族）`
- **大小**: 25 / 25 / 25 B
- **证据**: `[ASM-VERIFIED]` 同构，但用 `sub_100025C0`/`sub_100025B0`（字节版）
- **摘要**: 同上三个槽位的字节版。｜**置信度**: high

### `0x10002310` — `locale::_Getfacet 分派（6 路）`
- **大小**: 290 B
- **摘要**: ★ 对 6 个 facet 槽分别调 `sub_10002500`(取) + `sub_100024F0`(设) + 外部处理函数，
  6 路分别去 `0x100078B0` / `0x10007B80` / `0x10007BB0` / `0x10007BE0` / `0x10007C10` / `0x10007C40`。
- **证据**: `[ASM-VERIFIED]` 6 组 `call sub_10002500 / call sub_100024F0 / call sub_1000xxxx` 严格交替；
  每路前置 `call dword ptr [...]`（虚调用 facet 接口）。
- **调用者**: `0x10006760`、`0x1000ABE0`、`0x10010B50`｜**置信度**: high

### `0x10002440` — `facet 释放（6 次）`
- **大小**: 67 B ｜ **证据**: `[ASM-VERIFIED]` 3×`sub_100024F0` + 3×`sub_100025B0`
- **摘要**: 对 6 个槽写 0（长/字节各 3 个）。｜**调用者**: `0x100076E0`｜**置信度**: high

### `0x10002490` — `_atexit 桩 #5`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]`｜**置信度**: high（CRT 桩）

### `0x100024B0` — `locale::facet 派生类 ctor (id=4)`
- **大小**: 29 B ｜ **证据**: `[ASM-VERIFIED]` `push 4 / off_100671EC`
- **摘要**: id=4 的 facet。｜**置信度**: high

### `0x100024F0` — `facet 槽写入（dword）`
- **大小**: 10 B ｜ **证据**: `[ASM-VERIFIED]` 极短，仅 `mov [ecx],eax / retn 4` 一类
- **摘要**: dword 槽赋值。｜**调用者**: 7 处｜**置信度**: high

### `0x100025B0` — `facet 槽写入（byte）`
- **大小**: 10 B ｜ **证据**: `[ASM-VERIFIED]` `mov al,[esp+arg_0] / mov [ecx+8],al / retn 4`
- **摘要**: **字节**槽赋值（注意是 `[ecx+8]` 而非 `[ecx]`）。｜**调用者**: 8 处｜**置信度**: high

### `0x100025D0` — `_atexit 桩 #6`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]` `.data:10071020↓o`｜**置信度**: high（CRT 桩）

### `0x100025F0` — `locale facet 基类 ctor（0x5C 对象）`
- **大小**: 41 B
- **摘要**: ★ `[+8]=特征值`、`[+4]=0`、`[+0]=off_100671FC`（**含 `??_Gfacet@locale@std` 的 vtable**），
  `[+0x1C..+0x5C)` 共 64 B 清零。
- **证据**: `[ASM-VERIFIED]` `mov ecx,10h / lea edi,[edx+1Ch] / rep stosd`（16×4=64 B）
  → 对象大小 = `0x1C + 0x40 = 0x5C`。
- **调用者**: `0x10004540`、`0x10004A40`｜**置信度**: high

---

# B 组 · `CMObjMgr` 场景对象容器（18 个，业务）

### `0x10002650` — `CMObjMgr::SetName(char const*)`
- **大小**: 56 B
- **摘要**: `repne scasb` 求字符串长度（上限 `0x3F`），再把最多 63 字节 + 结尾复制到 `this+0x1C`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  or ecx,-1 ; xor eax,eax ; repne scasb ; not ecx ; dec ecx   ; strlen
  cmp ecx,3Fh ; jb ok ; mov ecx,3Fh                            ; 钳到 63
  lea edi,[edx+1Ch] ; rep movsd / rep movsb                    ; 拷到 +0x1C
  ```
  ★ **`CMObjMgr+0x1C` 是 64 字节名字缓冲（63 + NUL）**，这是新发现的字段。
- **调用者**: `0x10002BF0`｜**置信度**: high

### `0x10002690` — `CMObjMgr::SetMatrix(XMath::Matrix const&)`
- **大小**: 32 B
- **摘要**: 把 4×4 矩阵的前 16 字节（4 个 dword）复制到 `this+0x0C`。
- **证据**: `[ASM-VERIFIED]` `add ecx,0Ch` 后连搬 `[eax]`/`[eax+4]`/`[eax+8]`/`[eax+0Ch]` 到 `[ecx+0..0Ch]`。
- **调用者**: `0x10002BF0`、`0x10002E90`｜**置信度**: high

### `0x10002740` — `_atexit 桩 #7`
- **大小**: 32 B ｜ **证据**: `[ASM-VERIFIED]` `.data:10071024↓o`｜**置信度**: high（CRT 桩）

### `0x10002760` — `CMObjMgr::DestroyMap(void)`（**SEH，345 B**）
- **大小**: 345 B
- **摘要**: ★ `CMObjMgr` 的 map 清理核心：先 `0x100028F0`，再遍历 `+0x34` 的 map
  （`_Myhead` 在 `+0x38`），逐节点调 `sub_10004220`+`sub_100038C0` 删除；
  然后释放 `+0x28`、`+0x18`、`+8` 三块三指针数组，
  并对全局 map 单例做引用计数递减（`dword_10079124`，归零时释放 `dword_10079128`）。
- **证据**: `[ASM-VERIFIED]`（被 `CMObjMgr::~CMObjMgr(void)+16↑p` 直接调用）
  ```asm
  call sub_100028F0
  mov eax,[edi+38h]          ; _Myhead 哨兵
  mov ecx,[edi+40h]          ; map size
  lea esi,[edi+34h]          ; map 本体
  ... 遍历: call sub_10004220 / call sub_100038C0
  push [esi+4] / call sub_100014D0    ; 释放哨兵
  ??0_Lockit / dec dword_10079124 / jz → 释放 dword_10079128 / ??1_Lockit
  push [edi+28h] / free ; 清 [+28h][+2Ch][+30h]   ; 数组1
  push [edi+18h] / free ; 清 [+18h][+1Ch][+20h]   ; 数组2
  push [edi+8]   / free ; 清 [+8h][+0Ch][+10h]    ; 数组3
  ```
  ★ **三个三指针数组（base/end/cap）的字段偏移实测：
  `+0x08..0x10`、`+0x18..0x20`、`+0x28..0x30`。**
  ★ **`+0x34` = map 对象，`+0x38` = `_Myhead`，`+0x40` = size。**
- **调用者**: `CMObjMgr::~CMObjMgr(void)` @ `0x10007F10`｜**置信度**: high

### `0x100028C0` — `CMObjMgr::AttachDevice(IDirect3DDevice8*, void*)`
- **大小**: 40 B
- **摘要**: `[+0]` 为空时装设备指针并 `vtable+4`（AddRef）；`[+0x44]` 为空时装第二参数。
- **证据**: `[ASM-VERIFIED]` `cmp dword ptr [esi],0 / mov [esi],eax / mov ecx,[eax] / call dword ptr [ecx+4]`；
  `mov eax,[esi+44h] / test / mov [esi+44h],edx`。
- **调用者**: `CMObjMgr::Init(IDirect3DDevice8*)` @ `0x10007FC0`｜**置信度**: high

### `0x100028F0` — `CMObjMgr::ReleaseModelsInMap(void)`（405 B）
- **大小**: 405 B
- **摘要**: 遍历 `+0x34` map 的每个节点，取 `[node+0x1C]` 句柄，若有效则调该模型的
  Release；同时释放 `+0x20`、`+0x10`、`+0` 三处资源（含 `vtable+8` 的 Release）。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[ebp+8] / ... / call sub_10004370` ×2、
  `call nullsub_1` ×2、`call sub_10003560`、
  `mov eax,[ebp+0] / test / mov ecx,[eax] / push eax / call dword ptr [ecx+8]`（Release）。
- **调用者**: `0x10002760`｜**置信度**: high

### `0x10002A90` — `CMObjMgr::ValidateDevice(IDirect3DDevice8*)`（**真名在注释里**）
- **大小**: 177 B
- **摘要**: 设备恢复：若 `[+0]` 空则装设备 + AddRef；然后遍历 `+0x34` map 的每个节点，
  对 `[node+0x1C]` 的句柄解析后调 `vtable+8`（SetDevice）。
- **证据**: `[ASM-VERIFIED]` 注释直接给出 `; CODE XREF: CMObjMgr::ValidateDevice(IDirect3DDevice8 *)+15↓p`；
  句柄解析头部与 `0x10019960` 完全一致（`sar 2` + 世代数组 `+0x18`）；
  末尾 `call dword ptr [edx+8]`。
- **调用者**: `CMObjMgr::ValidateDevice` @ `0x10008100`｜**置信度**: high

### `0x10002B50` — `CMObjMgr::InvalidateDevice(void)`（160 B）
- **大小**: 160 B
- **摘要**: `0x10002A90` 的**镜像**：设备失效时遍历 map，对每个模型的句柄调 `vtable+0x0C`（Release）。
- **证据**: `[ASM-VERIFIED]` 注释 `; CODE XREF: CMObjMgr::InvalidateDevice(void)+E↓p`；
  循环结构与 `0x10002A90` **逐句同构**，唯一差别是 `call dword ptr [edx+0Ch]` 而非 `[edx+8]`。
  ★ **由此确认模型虚表 `+8 = SetDevice/AddRef` 侧、`+0x0C = Release/Invalidate` 侧。**
- **调用者**: `CMObjMgr::InvalidateDevice` @ `0x10008130`｜**置信度**: high

### `0x10002BF0` — `CMObjMgr::LoadSceneFile(char const*)`（**本批最大业务函数，659 B**）
- **大小**: 659 B
- **摘要**: ★ 场景加载主入口：建 `CMScene` 壳 → 用 D3DX 动画集
  （`call dword ptr [eax+10h]` / `[eax+2Ch]`）绑定 → 造 Uuid 键 → 插入 map →
  对每个模型递增引用计数。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  call ds:UuidCreate                       ; ★ 为场景对象生成 GUID 键
  mov ecx,[esi+14h] / mov dword ptr [ecx+eax*4],0
  call dword ptr [eax+10h]                 ; 虚调用（D3DX 接口）
  call dword ptr [eax+2Ch]
  mov ecx,[esp+5Ch+arg_8] / ...            ; 模型句柄（低 16 位索引，sar 2 表）
  mov ecx,[eax+4] / inc ecx / mov [eax+4],ecx   ; 引用计数 ++
  ```
  句柄解析头部与 A 组 0x10002A90 完全一致；`dword_10079128` = map 单例 `_Nil` 哨兵。
- **调用者**: 无静态调用者（导出/虚表入口）｜**置信度**: high

### `0x10002E90` — `CMObjMgr::RebuildScene(...)`（552 B）
- **大小**: 552 B
- **摘要**: `0x10002BF0` 的姊妹函数：同样 Uuid 建键 + map 插入 + 句柄解析，
  但走「重建」路径（先查旧节点再替换）。
- **证据**: `[ASM-VERIFIED]` 与 `0x10002BF0` 高度同构；
  调用 `sub_10002690`（SetMatrix）；`dword_10079128` 哨兵比较循环。
- **置信度**: high

### `0x100030C0` — `CMObjMgr::CreateModelEntry(Handle, ...)`（619 B）
- **大小**: 619 B
- **摘要**: ★ 本批业务核心：先用 `UuidCompare` 把**两个 Uuid 按序比较**后选较小的那个作为 map 键
  （保证 map 有序），然���为模型分配指针数组（`sub_100013F0`）+ 构造 + 扩容 + 追加句柄。
- **证据**: `[ASM-VERIFIED]`（UuidCompare 用法逐条核对）
  ```asm
  call ds:UuidCompare        ; (Uuid1, Uuid2, &Status)
  test eax,eax
  jl   → 用 var_30（Uuid1 方向）
  否则 → 用 arg_0（Uuid2 方向）
  ; 然后：
  mov edi,[esi+8] / mov ecx,[esi+0Ch] / sub ecx,edi / sar ecx,2 / cmp ecx,1
  call sub_1001AC90          ; ★ vector::size()（上一批已确认的 STL 函数）
  lea edx,ds:0[eax*4] / push edx / call sub_100013F0   ; 分配新数组
  call sub_1000EFB0 / call sub_1000F250                 ; vector 赋值/插入
  ```
  ★ **`CMObjMgr` 的模型容器在这里被证实是 `vector<void*>`**：
  `[+8]`=基址、`[+0C]`=end、`sar 2`=4B 步长，与上一批 `0x1001AC90`（`vector::size`）自洽。
- **调用者**: `0x100068F0`、`0x1000B070`、`0x10010DE0`｜**置信度**: high

### `0x10003330` — `CMObjMgr::GetModelFromHandle(Handle, ...)`
- **大小**: 88 B
- **摘要**: 标准句柄解析（`sar 2` + 世代数组），有效则调 `vtable+0x34` 带 2 参数；
  无效返回 `0x80004005`（E_FAIL）。
- **证据**: `[ASM-VERIFIED]` `mov eax,80004005h` 失败路径；`call dword ptr [edx+34h]` 成功路径；
  `retn 0Ch`（3 参数）。句柄头与 `0x10003390` 逐字节相同。
- **调用者**: `0x10010B50`｜**置信度**: high

### `0x10003390` — `CMObjMgr::SetModelParam(Handle, ...)`
- **大小**: 93 B
- **摘要**: 同 `0x10003330` 但调 `vtable+0x30`；无效返回 E_FAIL。
- **证据**: `[ASM-VERIFIED]` 句柄头完全相同；`call dword ptr [edx+30h]`；
  `mov eax,80004005h`。
- **调用者**: `0x10006760`、`0x1000ABE0`｜**置信度**: high

---

## 批次小结

- 已确认 **33 / 存疑 7**。
  存疑的 7 个：`0x100024F0`、`0x100025B0`、`0x10002500`(不在本批)、
  `0x10002200/2230/2260/2280/22B0/22E0` 这几个 10–25 字节的 setter ——
  它们**肯定是 locale facet 的存取器**，存疑的是「具体对应 `_Getfacet` 还是 `_Addfac`」这种归名。
  另有 `0x10003390` 的 `vtable+0x30` 语义未定。
- **本批是纯业务吗**：**不是**。40 个里 **22 个是 VC6 `<locale>` STL/CRT**
  （含 7 个 `_atexit` 桩，可视为 CRT），**18 个是 `CMObjMgr` 业务**。
  业务占比 45%。
- **域标签是否正确**：**部分正确**。队列给 `battle_3d`，
  B 组（`CMObjMgr` 场景句柄表、LoadScene/RebuildScene）确实是 3D 场景容器层，
  但**不含任何战斗逻辑**；A 组是纯 STL，与域无关。
  建议：B 组标 `scene_obj`，A 组剔除。

### ★ 需要主程跟进的规则漏洞（报 EA）

**新增的 STL/CRT 剔除依据（Iks3DGrp 专用）**

```python
# 判据 1：locale facet 基类虚表里含 VC6 的 facet 析构器
LOCALE_FACET_VTABLES = [0x100671C4, 0x100671CC, 0x100671D4,
                        0x100671DC, 0x100671E4, 0x100671EC,
                        0x100671F4, 0x100671FC]
# off_100671FC 的槽值 = ??_Gfacet@locale@std@@UAEPAXI@Z  ← 决定性证据
# off_100671D4 的槽值 = __purecall                        ← 抽象 facet 基类

# 判据 2：构造函数首个 push 立即数 = facet 运行时 id（1..5），且紧跟 call sub_10001F90
# 判据 3：_atexit 桩模板（byte_100797EC bit0 + push offset nullsub_5 + call _atexit）
#          全 DLL 共 43 处，建议统一识别为 kind='crt_stub'
```

**建议改判 `library` / `crt_stub` 的 EA（22 个）**
```
0x10001E90 0x10001ED0 0x10001EF0 0x10001F70 0x10001F90 0x10001FB0 0x10001FF0
0x10002010 0x10002050 0x10002070 0x100021C0 0x10002200 0x10002230 0x10002260
0x10002280 0x100022B0 0x100022E0 0x10002310 0x10002440 0x10002490 0x100024B0
0x100024F0 0x100025B0 0x100025D0 0x100025F0
```
（共 25 个，其中 `0x10002200/2230/2260/2280/22B0/22E0` 6 个是 facet setter；
若按「业务/库」二分，这 25 个全部非业务。）

**★ 另一个哨兵：`dword_10079128`（与上一批的 `dword_100791F0` 不同）**

| 哨兵 | 位置 | 用途 |
|---|---|---|
| `dword_100791F0` | STL 哨兵（`std::map` 的 `_Nil`） | 已加入 `build.py` |
| **`dword_10079128`** | **另一个 STL 容器的 `_Nil`** | **本批新发现** |
| `dword_10079124` | 该容器的**引用计数**（`dec` 归零后释放 `10079128`） | 本批新发现 |

`0x10002760` 里：`??0_Lockit → dec dword_10079124 → jz 释放 dword_10079128 → ??1_Lockit`
—— 这是 VC6 `std::_Lockit` + 引用计数单例的标准析构模式。
**`0x10002A90`、`0x10002B50`、`0x10002BF0`、`0x10002E90` 的 map 遍历都用
`dword_10079128` 而非 `100791F0`**，说明本模块里有**两套不同的 STL map 实例**。

### 关键线索

1. **★ `CMObjMgr` 完整字段布局（本批实测汇总）**
   | 偏移 | 类型 | 含义 |
   |---|---|---|
   | `+0x00` | `IDirect3DDevice8*` | 设备（`vtable+4`=AddRef、`+8`=Release） |
   | `+0x08/+0x0C/+0x10` | 三指针 | 数组 1（`vector<void*>`，`sar 2`） |
   | `+0x18/+0x1C/+0x20` | 三指针 | 数组 2 |
   | `+0x1C` | `char[64]` | **← 与数组 2 重叠？需复核**（见下） |
   | `+0x28/+0x2C/+0x30` | 三指针 | 数组 3 |
   | `+0x34` | `std::map` 对象 | `_Myhead` 在 `+0x38`，size 在 `+0x40` |
   | `+0x44` | `void*` | 第二设备/上下文（`0x100028C0` 写入） |

   **⚠ 冲突未解决**：`0x10002650` 把名字写到 `+0x1C`，而 `0x10002760` 把
   `+0x18/+0x1C/+0x20` 当三指针数组释放。二者若同指一处会冲突。
   **保守结论：`+0x1C` 既可能是名字缓冲起点、也可能是数组 2 的 end 指针，
   需主程开 IDA 看 `CMObjMgr` 的实例化点确认。** 这一条我标为存疑，不敢下断言。
2. **模型容器是 `std::vector<void*>`**（4B 步长），不是固定表；
   `0x100030C0` 里用 `sub_1001AC90`（`vector::size`）+ `sub_100013F0`（alloc）+
   `sub_1000EFB0`/`sub_1000F250`（vector 赋值/插入）实现扩容。
3. **模型虚表槽位（本批新增，与上批互补）**：
   | 槽 | 含义 | 证据 |
   |---|---|---|
   | `+0x08` | SetDevice / Init | `0x10002A90` |
   | `+0x0C` | Release / Invalidate | `0x10002B50` |
   | `+0x10` | D3DX 接口（LoadScene 用） | `0x10002BF0` |
   | `+0x2C` | 动画集相关 | `0x10002BF0` |
   | `+0x30` | SetParam | `0x10003390` |
   | `+0x34` | GetParam/Query | `0x10003330` |
4. **`UuidCreate` / `UuidCompare` 是本模块的 map 键生成器**：场景对象用 GUID 作键，
   插入前用 `UuidCompare` 排好序。`UuidCompare` 全文件 7 处调用，
   `UuidCreate` 2 处（`0x10002BF0`、另一处）。
5. **`std::locale` 在本 DLL 里被实际使用**（`0x10002070` 构造、`0x10002310` 分派），
   说明游戏侧有本地化的**数值格式化**需求 —— 移植到 Rust 时对应
   `format!`/`parse` 的本地化行为需对齐。

### 需要主程跟进

1. **`+0x1C` 字段冲突**（名字缓冲 vs 数组 end）必须开 IDA 定夺，这是本批唯一
   无法从汇编单独判定的事项。
2. **`dword_10079128` / `dword_10079124` 应加入 STL 哨兵规则**，
   与 `dword_100791F0` 并列。这三个全局是本模块 STL 判定的完整集合。
3. `_atexit` 桩全 DLL 43 处，建议统一给一个 `kind='crt_stub'`，不要继续算 business。
