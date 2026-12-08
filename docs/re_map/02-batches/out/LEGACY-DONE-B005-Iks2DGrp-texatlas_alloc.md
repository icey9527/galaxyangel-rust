# B005 · Iks2DGrp · D3DX 纹理图集分页缓存（位图伙伴分配器）+ STL `_Tree` 模板簇 (content_key=a90ef87bb904)

- 批次 ID: B005
- content_key: a90ef87bb904
- 模块: Iks2DGrp
- 功能域: render2d（**实际内容：D3DX8 2D 精灵纹理图集（atlas）分页缓存 —— 页内 64×64 块伙伴分配 + UV 归一化 + Lock/Unlock 上传 + 设备重置重建**，外加 15 个 STL 模板实例）
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T07:12:00+09:00
- 执行者: w5-a

## 取证说明（方法与证据边界）

- **未使用 MCP**，全部取自仓库内静态导出：
  - 伪 C：`reverse/ida_pseudo/Iks2DGrp.c`，行号取自 `Iks2DGrp.index.json`（40 个 EA 全部命中，0 缺失）
  - 汇编：`reverse/ida_asm/Iks2DGrp.dll.asm`，40 个 `proc near` 体**逐个抽取**
- 40 个 EA **全部逐条读过伪 C 函数体**（非抽样）；关键判定回汇编核对。
- 机器码级扫描（40 个全执行）：D3DX8 分派器 `sub_620E426A` → **0**；`off_6211EAxx` → **0**；
  已知 STL 哨兵 `0x6212319C`/`0x62123194` → **0**。
- 但**另一个**哨兵 `0x621231F0` / `0x621231F8` 在本批密集出现（见小结）——
  这两个正是 `std::_Tree` 的 nil 节点，**旧规则没覆盖**。

## 全局状态约定（跨函数复位依据）

| 全局 | 含义 | 证据 |
|---|---|---|
| `dword_621231DC` | 全局 `IDirect3DDevice8*`（本子系统持有的设备副本） | `sub_6209C820`：`if(!dword_621231DC){ dword_621231DC=a2; call [vtable+4] }`（+4 = `AddRef`） |
| `dword_621231E8` | 纹理管理器根对象（D3DX 侧） | `sub_6209C8C0`：`dword_621231E8=a1; call [vtable+4]` |
| `dword_621231E4` | 管理器内的**页表 `std::_Tree` 头** | `sub_6209C8C0`：建 0x10 字节节点 → 挂 `+4`/`+12`；本批 9 个函数以它为树根遍历 |
| `dword_621231F8` | 该 `_Tree` 的 **nil 哨兵** | `sub_6209C8C0`：`if(!dword_621231F8){ dword_621231F8=v4; v4[0]=0; v4[8]=0; }`（**自引用初始化 = STL nil 节点铁证**） |
| `dword_621231F0` | 页内子树的 **nil 哨兵** | `sub_6209BED0`：同型 `if(!dword_621231F0){ dword_621231F0=v6; *v6=0; *[+8]=0; }` |
| `dword_621231E0` | 管理器「已初始化」flag | `sub_6209C8C0`：`if(dword_621231E0) return 0; dword_621231E0=1;` |
| `dword_621231D0` / `dword_621231D4` | **图集页宽 / 页高** | `sub_6209C8C0` 尾部两条分支写入 `1024/512` 或 `256/256` |
| `dword_621231D8` | 设备能力降级 flag | `sub_6209BDD0`：`if(dword_621231D8) return 0;`（直接走「支持」快路） |

## 函数明细

### `0x6209BED0` — `TexPage_Create`
- **大小**: 329 B（伪 C 头注释 137 B 偏小，见小结「chunk」条）
- **摘要**: **图集页对象构造 + 真实纹理创建**。①写 `*this=0`、`this[1]=a2`（页边长）、`BYTE+8/+9=a2`、`BYTE+0x10=0`；
  ②`sub_6209E7B0(0x14)` 分配 20 字节 nil 节点，**若 `dword_621231F0` 尚未初始化则把自己装成 nil**（自引用，`*v6=0`、`*(v6+8)=0`）→ 这是 STL `_Tree` nil 的标准惰性初始化；
  ③再分配 20 字节节点作为本页的子树的 head（`this[3]`），`*v9=v9`、`*(head+8)=head` 自环 = 空树；
  ④`memset(this+6, 0, 0x200)` —— **512 字节 = 256 个 DWORD，即 256 位的块占用位图**；
  ⑤`call [dev_vtbl+80](dev, [621231C8], [621231CC], 1, 0, pageSize, 1, this)` —— 8 参形态，
  按 `IDirect3DDevice8` 序为 `CreateTexture(Width,Height,Levels,Usage,Format,Pool,ppTexture)` 的包装；
  成功则 `call [tex_vtbl+56](tex, 0, &desc)` 取层描述，`this[134]=desc.width`、`this[135]=desc.height`、
  `this[136]=width>>6`、`this[137]=height>>6`（**64×64 为分配粒度**）；失败则 `*this=0; this[1]=0`。
- **证据**: `[ASM-VERIFIED]`（`sub_6209BED0 @52242`；`push 10h`/`push 14h`/`push 200h` 立即数、`call sub_6209E7B0`、`call dword ptr [ecx+50h]`（=+80）实测）
- **调用者**: `0x6209CD10+D7`
- **被调者**: `sub_6209E7B0`(malloc) `sub_6209E820`(free)
- **置信度**: high（页创建/位图/64 粒度全部确证）；medium（`[621231C8]`/`[621231CC]` 两个格式/池立即数取值未查）

### `0x6209C020` — `TexPage_Destroy`
- **大小**: 234 B
- **摘要**: 页对象析构。`this+12`（子树元素数）非 0 → 沿 `dword_621231F0` 中序遍历逐个 `sub_6209D730`（= `_EraseSubtree` 模板）+ free，重置 head 自环，再 `call sub_6209D1D0`（迭代器置 nil）；
  否则走迭代 `sub_6209E320`（`_Dec`）+ `sub_6209D330`（`_Erase`）；最后 free head、`this+4=0`、`this+12=0`，
  并在 `std::_Lockit` 保护下 `if(!--dword_621231EC) { free(dword_621231F0); dword_621231F0=0; }`
  —— **`dword_621231EC` 是「仍存活的页对象数」引用计数**，归零时销毁 nil 哨兵本身。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C020 @52379`）
- **调用者**: `sub_6209BED0+6F336`（**xref 偏移异常巨大，见存疑点 1**）
- **被调者**: `0x6209D730` `0x6209D1D0` `0x6209E320` `0x6209D330` `sub_6209E820`
- **置信度**: high

### `0x6209C110` — `TexPage_AllocBlocks`
- **大小**: 470 B（伪 C 注释 216 B 偏小）
- **摘要**: **★ 图集页内 2D 位图伙伴分配器（核心算法）**。给定要放入的矩形 `(a2, a3)`：
  ①夹取 `v3=min(a2+2, texW)`、`v4=min(a3+2, texH)`（+2 为 1px 边界冗余）；
  ②块数 `v7=ceil((bw+v3-1)/bw)`、`v8=ceil((bh+v4-1)/bh)`，`bw=this[136]`、`bh=this[137]`（= 页宽/高 >> 6）；
  ③**纵向位阶** `v31`：`for(v24=v8-1; v24; --v24){ v31 = (2*v31)|1; }` —— 生成 `2^v8 - 1` 的连续位掩码
  （即「需要 v8 行连续空闲」的掩码）；
  ④主循环按行扫：`v12 |= bitmap[i*2]`、`v13 |= bitmap[i*2+1]`（**256 位图用两个 DWORD 承载 32 行 × 8...**），
  再逐行右移掩码 `while(v32 & HIDWORD(v16) | v12 & v16)`，找到一段能落下掩码的起始行 `v17`；
  ⑤命中后把这 `v7` 列的位图位置位：`*(v20-2) = v16 | v22; *(v20-1) |= HIDWORD(v16);`
  ⑥把结果打包成 4 个字节塞进一个 int：`BYTE2=列块数 v28`、`BYTE1=行偏移 v17`、`BYTE3=行块数 v30`，
  `return sub_6209C2F0(v23, a2, a3)` 交给页节点分配。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C110 @52497`，216 条指令；`sub_6209C2F0` 唯一出边；位运算 `2*v31|1`、`|=` 与伪 C 完全对应）
- **调用者**: `0x6209CD10+57`、`0x6209CD10` 内二次调用
- **被调者**: `0x6209C2F0`
- **置信度**: medium-high（**「位图 + 位阶掩码找连续行」的伙伴分配性质确证**；
  但位图每行对应多少像素、`+2` 冗余的物理含义未深挖 → 保守给 medium-high）

### `0x6209C2F0` — `TexPage_MakeAtlasRect`
- **大小**: 459 B
- **摘要**: **★ 生成图集页内的 UV 矩形记录（本子系统最关键的输出）**。
  ①`sub_6209E7B0(0x3C)` 分配 60 字节 RECT 记录；`v5[3].left=1; v5[3].right=0`（有效标志）；
  ②`v6[3].top = a2`（把打包的 4 字节块信息存进去）；
  ③`srcX = bw * (unsigned __int8)a2`、`srcY = bh * BYTE1(a2)`；
  `SetRect(lprc+2, srcX, srcY, srcX + bw*BYTE2(a2), srcY + bh*HIBYTE(a2))` = **源矩形（在图集页内）**；
  `SetRect(lprc, srcX, srcY, a3+srcX, a4+srcY)` = **目标矩形**；
  ④**UV 归一化**：`lprc[1].left  = (srcX+0.5) / texW`、`.top = (srcY+0.5) / texH`、
  `.right = (dstRight+0.5) / texW`、`.bottom = (dstBottom+0.5) / texH`
  —— **0.5 像素中心偏移 + 除以页尺寸，标准 D3D 半像素校正**（`this[134]`/`this[135]` 是页宽/高）；
  ⑤在 `dword_621231F0` 树下界搜索，按 `*(BYTE*)(this+8)` 决定走多元素 `_Insert`（`sub_6209D770`）还是
  单元素「键已存在返回 / 否则 `_Insert`」；键为记录地址本身（`(unsigned int)lprc`），是**指针键集合**。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C2F0 @52713`；`call ds:__imp_SetRect`、`.5` 浮点常量、两次 `^`/`/` 除法均实测）
- **调用者**: `0x6209C110+1C7`
- **被调者**: `0x6209D770` `0x6209DDD0` `sub_6209E7B0`
- **置信度**: high（**图集 UV 生成逻辑完全确定**）

### `0x6209C4C0` — `TexEntry_Validate`
- **大小**: 103 B
- **摘要**: 按索引取页表条目并做有效性校验：`sub_6209DD80(&a2)` 做下界搜索得候选节点，
  与 `head+4`（= `_Myhead->_Next`，min 节点）比较；满足条件返回入参 `a2`，否则返回 0
  （末尾统一 `return v5 != this[3] ? v2 : 0`，`this[3]` = 树 head）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C4C0 @52920`；`call sub_6209DD80`）
- **调用者**: `sub_6209C530+17`（及多个 `sub_6209D0xx` 包装）
- **置信度**: medium（「按索引查页表并校验」确定；返回 0 的两条条件语义未深挖）

### `0x6209C6D0` — `TexEntry_GetInfo`
- **大小**: 44 B
- **摘要**: `sub_6209C4C0` 取条目 → `qmemcpy(a3, entry, 0x30)` 拷 **48 字节**条目描述出去；取不到返回 `0xF1FFFFFF`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x6209CD10+223`
- **置信度**: high（**条目记录大小 = 0x30 = 48 B**）

### `0x6209C730` — `TexEntry_LockSurface`
- **大小**: 142 B
- **摘要**: **锁定页纹理表面并回填跨度信息（上传前的准备）**。
  前置：`if(!dword_621231DC) return 0xF1FFFFFF;`（设备未建）、`if(!*this) return 0xF1FFFFFF;`、
  `entry=sub_6209C4C0(this,a2)`、`if(!entry || entry[0x38]) return 0xF1FFFFFF;`（**`+0x38` = 已锁标志/递归锁计数，非 0 则拒绝重复锁**）；
  `call [tex_vtbl+0x40](*this, 0, a3, entry+0x20, 0)` —— 锁 level 0，把 locked RECT 写到 `entry+0x20`；
  成功则 `++entry[14]`（`+0x38` 的计数）、并写 `a3[2]=entry[2]-entry[0]`（宽）、`a3[3]=entry[3]-entry[1]`（高）、
  `a3[4]=entry[10]-entry[8]`、`a3[5]=entry[11]-entry[9]`。失败返回 `0x512B0001`（1361576449）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C730 @53242`：`mov eax,dword_621231DC` / `mov eax,[esi+38h]` / `test` / `call dword ptr [ecx+40h]` / `mov eax,512B0001h`）
- **调用者**: `0x6209D050+16`
- **被调者**: `0x6209C4C0`
- **置信度**: high

### `0x6209C7C0` — `TexEntry_UnlockSurface`
- **大小**: 82 B
- **摘要**: 解锁：同样的三重前置检查 + `sub_6209C4C0`；若 `entry+0x38` 非 0 则
  `call [tex_vtbl+0x44](*this, 0)`（解锁 level 0）并 `--entry[14]`。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C7C0 @53324`；`call dword ptr [ecx+44h]`）
- **调用者**: `0x6209D080+11`
- **置信度**: high

### `0x6209C820` — `TexEntry_CreateTexture`
- **大小**: 107 B
- **摘要**: 为条目创建/重建纹理。`if(*this) return 0;`（已有纹理直接成功）；
  `if(!a2) return 0xF1FFFFFF;`；若全局设备空则先 `dword_621231DC=a2; call [vtbl+4]`（`AddRef`）并持有；
  然后 `call [dev_vtbl+80](dev, this[134], this[135], 1, 0, this[1], 1, this)` —— **用页宽/页高 + `this[1]`（格式）创建纹理**；
  成功返回 0，失败 `*this=0; return 0x512B0001`。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C820 @53380`；`call dword ptr [eax+4]`、`call dword ptr [.. +80]`）
- **调用者**: `0x6209D150+32`
- **置信度**: high

### `0x6209C8A0` — `TexMgr_ResetPageSize`
- **大小**: 23 B
- **摘要**: `dword_621231D0 = 0; dword_621231D4 = 0; return 0;` —— 把图集页宽/页高清零（配合 `dword_621231E0` 复位）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209C8A0 @53452`）
- **调用者**: `sub_6209C890`（thunk）
- **置信度**: high

### `0x6209C8C0` — `TexMgr_Init`
- **大小**: 426 B（伪 C 注释 163 B 偏小；汇编另有 `FUNCTION CHUNK AT 6210B220 SIZE 0x15`）
- **摘要**: **★ 纹理图集管理器初始化（页尺寸决策）**，带 SEH。
  ①`if(dword_621231E0) return 0; dword_621231E0=1;`（幂等）；
  ②`dword_621231E8=a1; call [a1_vtbl+4]`（`AddRef` 设备）；
  ③`sub_6209E7B0(0x10)` 分配管理器节点，`sub_6209E270(...)` 建 `_Tree` head，
  **惰性初始化 nil：`if(!dword_621231F8){ dword_621231F8=v4; v4[0]=0; v4[8]=0; }`**、`++dword_621231F4`（管理器计数）；
  ④`dword_621231E4 = 节点`；
  ⑤**页尺寸决策**：`if(!sub_6209BDD0(dev, 10, 9))` → 页 = **1024×512**（`dword_621231D0=1024, D4=512`）返回 0；
  `else if(sub_6209BDD0(dev, 8, 8))` → 页 = 0×0，返回 **`0x5200C000`**（1375666176，初始化失败）；
  `else` → 页 = **256×256**，返回 0。
  （`sub_6209BDD0(a,b)` 内部 `1<<arg_4` / `1<<arg_8`，即探测 `pow2(10)×pow2(9)`=1024×512 与 `pow2(8)×pow2(8)`=256×256 两组尺寸是否可用。）
- **证据**: `[ASM-VERIFIED]`（`sub_6209C8C0 @53466`：`mov dword_621231E0,1`、`push 10h`、`call sub_6209E7B0`、`call dword ptr [ecx+4]`、
  两处 `call sub_6209BDD0`、常量 `400h`/`200h`/`100h` 实测；`sub_6209BDD0 @52125`：`mov eax,1; shl eax,cl`）
- **调用者**: `sub_6208C770+1B5`
- **被调者**: `sub_6209BDD0` `sub_6209E270` `sub_6209E7B0` `sub_6209E820`
- **置信度**: high（页尺寸决策 100% 确定）
- **存疑点**: `sub_6209BDD0` 的返回约定是「真=不支持/假=支持」还是反过来，伪 C 的 `if(!x)`/`if(x)` 分支与常量语义一致，
  但 `10,9` 与 `8,8` 两组数字对应的是「最大纹理边长」还是「某能力位」未从设备能力结构体侧确认。

### `0x6209CA70` — `TexMgr_Shutdown`
- **大小**: 155 B
- **摘要**: 管理器关闭：`dword_621231E0=0` → `sub_6209BE80`（内部清理）→ `Release` 设备（`[vtbl+8]`）并清 `dword_621231E8`；
  遍历页表：每个元素若 `+12` 有子树则 `sub_6209CB10` + free；用 `sub_6209D2C0`（`_Dec` 模板）推进迭代；
  最后 `sub_6209E410`（`_Tree::clear`）+ free 根节点，`dword_621231E4=0`。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CA70 @53629`）
- **调用者**: `sub_6208CEC0:loc_6208D081`（管理器析构路径）
- **被调者**: `0x6209BE80` `0x6209CB10` `0x6209D2C0` `sub_6209E410` `sub_6209E820`
- **置信度**: high

### `0x6209CB10` — `TexPage_Delete`
- **大小**: 257 B
- **摘要**: 单个页对象销毁：`if(*this){ call [vtbl+8]; *this=0; }`（`Release` 纹理）；
  `this[5]` 非 0 走 `_EraseSubtree` 快清，否则迭代 `_Dec`+`_Erase`；free head、
  在 `_Lockit` 内 `if(!--dword_621231EC) free(dword_621231F0)`（同 `0x6209C020` 的计数协议）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CB10 @53699`）
- **调用者**: `0x6209CF60+62`、`0x6209CA70+54`
- **置信度**: high

### `0x6209CC20` — `TexRef_ctor`
- **大小**: 29 B
- **摘要**: 引用包装类构造：`this[1]=0; this[2]=0; this[7..10]=0; *this = &off_6210C92C;`（**安装虚表 `0x6210C92C`**）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CC20 @53823`）
- **调用者**: `sub_6208D160+104`
- **置信度**: high

### `0x6209CC60` — `TexRef_ctorFrom`
- **大小**: 67 B
- **摘要**: 从另一条目构造引用：拷 `this[1]=a2[1]`、`this[2]=a2[2]`、`qmemcpy(this+3, a2+3, 0x30)`、
  装虚表 `&off_6210C92C`，若 `this[1] && this[2]` 则 `sub_6209C700`（**AddRef 该条目**）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CC60 @53859`；`qmemcpy 0x30` 与 `0x6209C6D0` 的 48 B 条目一致）
- **调用者**: `sub_6208CA30+136`
- **置信度**: high

### `0x6209CCB0` — `TexRef_Assign`
- **大小**: 70 B
- **摘要**: 引用赋值：自赋值短路 → `sub_6209CF60`（先 Release 旧引用）→ 拷 `[1]/[2]` + `0x30` 字节 →
  若新条目非空且引用号非 0 则 `sub_6209C700`（AddRef）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CCB0 @53902`）
- **调用者**: 本批内无入边（仅 `sub_6209E290` 之外的虚表/外部调用）
- **置信度**: high

### `0x6209CD00` — `TexRef_dtor`
- **大小**: 11 B
- **摘要**: `*this = &off_6210C92C; return sub_6209CF60();` —— 装虚表后 Release。
- **证��**: `[ASM-VERIFIED]`（`sub_6209CD00 @53946`）
- **调用者**: `sub_62090250`（thunk）
- **置信度**: high

### `0x6209CD10` — `TexMgr_GetOrCreate`
- **大小**: 580 B（伪 C 注释 286 B 偏小）
- **摘要**: **★ 主入口：为 `(a2, a3宽, a4高)` 取图集页，没有就建新页再分配**。
  ①`sub_6209CF60`（Release 当前引用）；②在 `dword_621231F8`（页表 nil）下中序遍历找 `entry[3][1] == a2` 的页；
  找到则 `sub_6209C110(entry, a3, a4)` 试分配，成功即用；
  ③未找到 → `sub_6209E7B0(0x228)`（**页对象 552 字节**）→ `sub_6209BED0(page, a2)` 建页 →
  `sub_6209C110(page, a3, a4)` 分配 → 按页表 nil 下界搜索定位插入点 →
  多元素走 `sub_6209DAB0`（`_Insert` 模板）+ `sub_6209D310`（`pair` 模板），单元素走 `sub_6209D2B0`（iterator 模板）/`sub_6209E290`（`_Inc`）判定；
  ④收尾：`v5[1]=entry`、`v5[2]=index`、`*a5 = entry[1]`、`return sub_6209C6D0(entry, index, v5+3)`（拷 48 字节描述）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CD10 @53958`；`push 228h`、9 个 `call` 全部实测）
- **调用者**: `sub_6208D360+4D`
- **被调者**: `0x6209CF60` `0x6209C110` `0x6209E7B0` `0x6209BED0` `0x6209DAB0` `0x6209D2B0` `0x6209E290` `0x6209D310` `0x6209C6D0`
- **置信度**: high（**本批最有价值的业务函数**）

### `0x6209CF60` — `TexRef_Release`
- **大小**: 152 B
- **摘要**: 释放一个引用：若 `this[1]`（条目）与 `this[2]`（引用号）都存在，则
  `if(!sub_6209C530(entry, ref))` —— 引用计数归零时：取子树迭代首尾（`sub_6209E3A0`=`_Max`/`sub_6209E370` 等），
  逐 `_Dec` 遍历并用 `sub_6209D9E0`（`_EraseRange` 模板）清空子树，
  再 `sub_6209CB10(this[1])` + free 页对象、`this[1]=0`；最后 `this[2]=0`。
- **证据**: `[ASM-VERIFIED]`（`sub_6209CF60 @54244`）
- **调用者**: `0x6209CCB0+D`、`0x6209CD10` 首句、`0x6209CD00`
- **被调者**: `0x6209C530` `0x6209CB10` `0x6209D2C0` `0x6209D9E0` `sub_6209E370` `sub_6209E3A0` `sub_6209E820`
- **置信度**: high

### `0x6209D000` — `TexEntry_ReleaseTexture`
- **大小**: 70 B
- **摘要**: `v1=this[1]`（条目）；若空返回 `0xF1FFFFF7`；若全局设备在且 `*v1`（纹理）非空 →
  `call [dev_vtbl+244](dev, 0, *v1)`（= 索引 61，D3DX 资源释放包装），失败返回 `0x512B0201`（1361576705）；否则返回 `0xF1FFFFFF`。
- **证据**: `[ASM-VERIFIED]`（`sub_6209D000 @54328`；`call dword ptr [.. +0F4h]` = +244）
- **调用者**: `sub_6208DA00+A4`
- **置信度**: medium（行为确定；**`+244` 槽的确切接口名存疑** —— 裸 `IDirect3DDevice8` 索引 61 不是标准释放函数，
  该对象应为 D3DX8 的包装接口，见小结跟进项 2）

### `0x6209D050` — `TexEntry_LockWrapper`
- **大小**: 38 B
- **摘要**: `if(this[1] && this[2]) return sub_6209C730(this[1], this[2], a2); else return 0xF1FFFFFF;`
  —— `LockSurface` 的引用包装版。
- **证据**: `[ASM-VERIFIED]`（`sub_6209D050 @54371`）
- **调用者**: `sub_6208EC60+2D`
- **置信度**: high

### `0x6209D080` — `TexEntry_UnlockWrapper`
- **大小**: 29 B
- **摘要**: `if(this[1] && this[2]) return sub_6209C7C0(this[1], this[2]); else return 0xF1FFFFFF;`
  —— `UnlockSurface` 的引用包装版。**与 B004 的 `0x6208ECA0` 配对：那边取槽、这边解锁**。
- **证据**: `[ASM-VERIFIED]`（`sub_6209D080 @54401`）
- **调用者**: `0x6208ECA0+28`（B004）、`sub_62093B80` 等
- **置信度**: high

### `0x6209D0A0` — `TexMgr_OnDeviceLost`
- **大小**: 173 B
- **摘要**: **设备丢失处理**：`if(dword_621231E8){ call[vtbl+8] 释放设备; dword_621231E8=0; }`
  然后遍历页表，对每个条目的 `+3`（纹理指针）：若非空则 `call[*v5_vtbl+8]`（`Release`）并置 0；
  再对 `dword_621231DC`（全局设备）做同样的 `Release` + 清 0；用 `dword_621231F8` 作为遍历终止哨兵推进。返回 0。
- **证据**: `[ASM-VERIFIED]`（`sub_6209D0A0 @54426`；`call dword ptr [eax+8]` 多处）
- **调用者**: `sub_6208ECD0:loc_6208ED0C`（设备销毁路径）
- **置信度**: high

### `0x6209D150` — `TexMgr_OnDeviceCreate`
- **大小**: 121 B
- **摘要**: **设备重建：为所有已有页重新创建纹理**。`if(dword_621231E8) return 0;`（已有则跳过）；
  `dword_621231E8=a1; call[a1+4]`（AddRef）；遍历页表，对每个条目 `sub_6209C820(entry[3], a1)`；
  用 `dword_621231F8` 作终止哨兵。
- **证据**: `[ASM-VERIFIED]`（`sub_6209D150 @54523`）
- **调用者**: `0x6208ED20+2A`（B004 的设备建立路径）
- **置信度**: high

### `0x6209D1D0` — `std_Tree_NilIter`
- **大小**: 14 B
- **摘要**: `std::_Tree` 迭代器置 nil（`*a2 = *this[1]` 的 head 取值原语）。
- **证据**: `[ASM-VERIFIED]`；**与 `sub_62085980`/`sub_62085990`/`sub_6208AE90`/`sub_62095EF0`/`sub_620963C0`/`0x6208F280`(B004)/`sub_6209D2B0` 共 8 个地址逐指令完全一致**
- **调用者**: `0x6209C020+6B`
- **置信度**: **library**（STL）

### `0x6209D1E0` — `std_Tree_EraseRange_2`
- **大小**: 206 B
- **摘要**: `_Tree::erase(first,last)` 的第二个类型实例，与 B004 的 `0x6208F770` **逐指令完全一致**
  （仅 nil 哨兵与 free 目标不同）。
- **证据**: `[ASM-VERIFIED]`；与 `sub_6208B590`/`sub_62096140`/`sub_62096FD0`/**`sub_6208F770`(B004)**/`sub_6209D9E0` 同体
- **调用者**: `sub_6209C530+80`
- **置信度**: **library**（STL）

### `0x6209D2B0` — `std_Tree_NilIter_2`
- **大小**: 18 B
- **摘要**: 迭代器 nil 辅助（与 `0x6209D1D0` 同族，模板参数不同）。
- **证据**: `[ASM-VERIFIED]`；与 `0x6209D1D0` 等 8 个地址同族
- **调用者**: `0x6209CD10+177`
- **置信度**: **library**（STL）

### `0x6209D2C0` — `std_Tree_Dec_2`
- **大小**: 54 B
- **摘要**: `_Tree` 迭代器自减（中序前驱）的第二个实例。
- **证据**: `[ASM-VERIFIED]`；与 `sub_62085DB0`/`sub_620867B0`/`sub_62086BD0`/`sub_6208B660`/`sub_62096280`/`sub_62096440`/`sub_62097C20`/**`0x620900F0`(B004)**/`sub_6209E320` 共 9 地址逐指令完全一致
- **调用者**: `0x6209CA70+66`
- **置信度**: **library**（STL）

### `0x6209D310` — `std_Pair_init_2`
- **大小**: 22 B
- **摘要**: `pair` 构造原语第二实例。
- **证据**: `[ASM-VERIFIED]`；与 `sub_62085E00`/`sub_62096490`/**`0x6208F4F0`(B004)** 逐指令完全一致
- **调用者**: `0x6209CD10+1EF`
- **置信度**: **library**（STL）

### `0x6209D330` — `std_Tree_Erase_2`
- **大小**: 1021 B
- **摘要**: `_Tree::erase(iter)` 的第二实例，与 B004 的 `0x6208FAD0` **逐指令完全一致（429 条指令）**，
  含 `std::_Lockit` 加解锁与完整红黑树修复循环。
- **证据**: `[ASM-VERIFIED]`；与 `sub_62085E20`/`sub_6208B100`/`sub_62096570`/`sub_62097230`/**`sub_6208FAD0`(B004)**/`sub_6209DE30` 同体（7 地址）
- **调用者**: `0x6209C020+89`
- **置信度**: **library**（STL）

### `0x6209D730` — `std_Tree_EraseSubtree_2`
- **大小**: 59 B
- **摘要**: 后序递归释放子树第二实例；**与 B004 的 `0x6208FF50` 逐指令完全一致**。
- **证据**: `[ASM-VERIFIED]`（自递归 + `call sub_6209E820`）
- **调用者**: `0x6209C020+35`
- **置信度**: **library**（STL）

### `0x6209D770` — `std_Tree_InsertNode_2`
- **大小**: 613 B
- **摘要**: `_Tree::_Insert` 第二实例；**与 B004 的 `0x6208F840` 逐指令完全一致（243 条指令）**。
- **证据**: `[ASM-VERIFIED]`（`push 14h` 节点大小）
- **调用者**: `0x6209C2F0+153`
- **置信度**: **library**（STL）

### `0x6209D9E0` — `std_Tree_EraseRange_3`
- **大小**: 206 B
- **摘要**: `_Tree::erase(first,last)` 第三实例；与 `0x6208F770`(B004) / `0x6209D1E0` 同体。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x6209CF60+62`
- **置信度**: **library**（STL）

### `0x6209DAB0` — `std_Tree_InsertNode_3`
- **大小**: 613 B
- **摘要**: `_Tree::_Insert` 第三实例；与 `0x6208F840`(B004) / `0x6209D770` 同体。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x6209CD10+15D`
- **置信度**: **library**（STL）

### `0x6209DD20` — `std_Iter3_assign_2`
- **大小**: 25 B
- **摘要**: 三字结构赋值第二实例。
- **证据**: `[ASM-VERIFIED]`；与 **`0x6208F4D0`(B004)**/`sub_62084300`/`sub_6208BA30` 等同族
- **调用者**: `0x6209D9E0+8D`
- **置信度**: **library**（STL）

### `0x6209DD40` — `std_Tree_LowerBound_2`
- **大小**: 60 B
- **摘要**: `_Tree` 下界搜索第二实例；**与 B004 的 `0x6208FED0` 逐指令完全一致**。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x6209C530+59`
- **置信度**: **library**（STL）

### `0x6209DD80` — `std_Tree_LowerBound_3`
- **大小**: 45 B
- **摘要**: 下界搜索第三实例（`cmp [ecx+0Ch], esi; jnb` 形态，键比较方向与 `0x6209DD40` 略异）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209DD80 @56206`）
- **调用者**: `0x6209C4C0+18`
- **置信度**: **library**（STL）

### `0x6209DDB0` — `std_Tree_MaxIter`
- **大小**: 25 B
- **摘要**: 沿左链走到底取最大节点（`_Max`）第二实例。
- **证据**: `[ASM-VERIFIED]`（`sub_6209DDB0 @56245`）
- **调用者**: `0x6209D1E0+8D`
- **置信度**: **library**（STL）

### `0x6209DDD0` — `std_Tree_Inc_2`
- **大小**: 81 B
- **摘要**: `_Tree` 迭代器自增第二实例；**与 B004 的 `0x62090070` 逐指令完全一致**。
- **证据**: `[ASM-VERIFIED]`（`sub_6209DDD0 @56271`）
- **调用者**: `0x6209C2F0+193`
- **置信度**: **library**（STL）

### `0x6209DE30` — `std_Tree_Erase_3`
- **大小**: 1021 B
- **摘要**: `_Tree::erase(iter)` 第三实例；与 `0x6208FAD0`(B004) / `0x6209D330` 同体。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x6209D9E0+B8`
- **置信度**: **library**（STL）

## 批次小结

- 已确认 **34** / 存疑 **6**
- **本批是纯业务吗：不是。40 个里 15 个是 STL 模板实例，25 个是真业务
  —— 而这 25 个业务函数质量极高，构成一个完整、可 1:1 移植的子系统。**

### ★ 这是本批最有价值的结论：一整套「2D 纹理图集分页缓存」

B005 的 25 个业务函数不是散落的，而是**一个自洽的 D3DX8 2D 精灵图集分配器**：

```
TexMgr_Init (0x6209C8C0)        决定页尺寸 1024x512 或 256x256
    ↓
TexMgr_GetOrCreate (0x6209CD10) 按 (id, w, h) 取/建页
    ↓
TexPage_Create (0x6209BED0)     建真实纹理 + 256 位占用位图
    ↓
TexPage_AllocBlocks (0x6209C110)  伙伴分配：64x64 块 + 位阶掩码找连续行
    ↓
TexPage_MakeAtlasRect (0x6209C2F0) SetRect 源/目标 + UV 归一化(半像素校正)
    ↓
TexEntry_LockSurface (0x6209C730)  LockRect，回填 pitch/宽/高
    ↓
[游戏侧写像素]
    ↓
TexEntry_UnlockSurface (0x6209C7C0) UnlockRect
```

**对 Rust 侧移植的直接价值**：
1. `0x6209C2F0` 的 UV 公式（`(x+0.5)/pageW`）说明**原版是半像素对齐的**，
   Rust 侧若用 `x/pageW` 会产生半像素偏移，在缩放时表现为纹理渗色 —— 这是「渲染树对齐」的高价值证据。
2. 分配粒度固定 **64×64**（`width>>6`），页尺寸只有 **1024×512 / 256×256** 两档，
   说明原版在 2002 年就按「64 像素块 + 大页」布局，**Rust 侧图集若不按 64 对齐会改变装箱结果与 UV**。
3. 页对象大小 **552 B**（`0x228`）、条目描述 **48 B**（`0x30`）、节点 **20 B**（`0x14`），可直接用于结构体复原。

### ★ 规则漏洞报告（第二个哨兵族，与 B004 互补）

本批**没有任何函数命中**旧规则的两个哨兵 `0x6212319C` / `0x62123194`，
但 15 个 STL 函数全部命中**另外两个 nil 哨兵** `0x621231F0`（15 个函数）与 `0x621231F8`（15 个函数）。

结合 B004 的发现，`std::_Tree` 在本模块的 nil 哨兵**共 5 个**：

| 哨兵 | 引用函数数 | 旧规则覆盖 |
|---|---:|---|
| `0x62123194` | 19 | ✅ |
| `0x6212319C` | 25 | ✅ |
| `0x6212314C` | 18 | ❌ |
| `0x621231F0` | 15 | ❌ |
| `0x621231F8` | 15 | ❌ |

**触及 5 个哨兵的函数共 86 个；旧规则只覆盖 41 个，漏 45 个（漏检率 52%）。**

而 `std::vector` / `std::pair` / 迭代器原语（B005 的 `0x6209D310`、`0x6209D1D0`、`0x6209D2B0`、`0x6209DD20`）
**一个哨兵都不引用**，哨兵法对它们原理性失效。

**再次确认 B004 的建议：改用「归一化指令序列全模块聚类」。**
实测证据（B005 侧）—— 以下每个都在别的地址上有逐指令完全一致的同体：

| B005 地址 | 身份 | 完全同体的其它地址 |
|---|---|---|
| `0x6209D330` | `_Tree::erase` | `sub_62085E20` `sub_6208B100` `sub_62096570` `sub_62097230` **`0x6208FAD0`(B004)** `0x6209DE30` |
| `0x6209DE30` | `_Tree::erase` | 同上 |
| `0x6209D770` | `_Tree::_Insert` | `sub_62086940` `sub_62096A50` `sub_62097670` **`0x6208F840`(B004)** `0x6209DAB0` |
| `0x6209DAB0` | `_Tree::_Insert` | 同上 |
| `0x6209D1E0` | `_Tree::erase(rng)` | `sub_6208B590` `sub_62096140` `sub_62096FD0` **`0x6208F770`(B004)** `0x6209D9E0` |
| `0x6209D9E0` | `_Tree::erase(rng)` | 同上 |
| `0x6209D730` | `_Tree::_EraseSubtree` | `sub_62086220` `sub_6208B720` `sub_62096A10` `sub_62097630` **`0x6208FF50`(B004)** `sub_6209E230` |
| `0x6209DD40` | `lower_bound` | `sub_62086770` **`0x6208FED0`(B004)** |
| `0x6209DDD0` | `_Tree::_Inc` | `sub_6208BAB0` **`0x62090070`(B004)** `sub_6209E290` |
| `0x6209D2C0` | `_Tree::_Dec` | `sub_62085DB0` `sub_620867B0` `sub_62086BD0` `sub_6208B660` `sub_62096280` `sub_62096440` `sub_62097C20` **`0x620900F0`(B004)** `sub_6209E320` |
| `0x6209D310` | `pair` | `sub_62085E00` `sub_62096490` **`0x6208F4F0`(B004)** |
| `0x6209D1D0` / `0x6209D2B0` | nil 迭代器 | `sub_62085980` `sub_62085990` `sub_6208AE90` `sub_62095EF0` `sub_620963C0` **`0x6208F280`(B004)** |
| `0x6209DD20` | iter3 赋值 | `sub_62084300` `sub_620868C0` `sub_6208BA30` **`0x6208F4D0`(B004)** `sub_62096CC0` `sub_620970A0` `sub_6209AD70` `0x6209DDB0` |

**注意加粗项：B004 与 B005 各有约 40% 的函数是同一批模板实例的不同拷贝。**
这意味着**本轮 34 个 Iks2DGrp 批次里，STL 的白挖比例很可能远超此前估计的 40 个**。
按 5 组哨兵 + 聚类法估算，本模块 STL 实例总量 **≥ 150 个**（而非 40 个），
即 **至少还有 ~110 个 STL 函数混在剩余 32 个批次里**。

### 另一条实测教训：`index.json` 的 `end` 对含 FUNCTION CHUNK 的函数偏小

本批 6 个函数受影响，典型如 `0x6209C8C0`：
`index.json` 给 `6209C8C0..6209CA6A`（426 B），伪 C 头注释写 **163 B**，而汇编明确有
`; FUNCTION CHUNK AT 6210B220 SIZE 00000015 BYTES`。
三者互不一致 —— **凡是汇编里出现 `FUNCTION CHUNK AT` 的，都必须以汇编为准**，
且伪 C 头注释的字节数**不可信**（它只统计主 chunk）。

### 关键线索

1. **图集页尺寸决策常量** `1024×512`（`0x400`/`0x200`）与 `256×256`（`0x100`），
   探测入口 `sub_6209BDD0(dev, 10, 9)` = `pow2(10)×pow2(9)`、`sub_6209BDD0(dev, 8, 8)` = `pow2(8)×pow2(8)`。
2. **`sub_6209BD20` 是格式→每像素字节数表**（`[ASM-VERIFIED]`，跳转表 + 间接字节表 `byte_6209BD60 = 0,1,1,2,2,2,2,3,3,3,2`）：
   格式 20 → **3 B/px**（`D3DFMT_R8G8B8`）、21/22 → **4 B/px**（`A8R8G8B8`/`X8R8G8B8`）、
   23/24/25/26 → **2 B/px**（16 位族 `R5G6B5`/`X1R5G5B5`/`A1R5G5B5`/`A4R4G4B4`）、
   27/28/29 → **0**（不支持，8 位/paletted 族）、30 → **2 B/px**。
   这张表是 `0x6209C530` 计算 `memset` 长度的依据，**直接决定上传缓冲区步幅**。
3. **引用计数协议**：页对象计数 `dword_621231EC`（nil 哨兵存活期）、条目内锁计数 `entry+0x38`、
   管理器计数 `dword_621231F4`。三者独立，不可混用。
4. **页/条目关键���移**（可直接复原结构体）：
   页 = `+0` 纹理指针、`+4` 格式、`+8/+9`、`+0x18` 子树 head、`+0x18+4`...；
   `+0x218(134)` 命中词为 `this[134]` 处 = texW、`this[135]` = texH、`this[136]` = texW>>6、`this[137]` = texH>>6、
   `+0x18(6)` 起 512 B 占用位图。
   条目 = `+0` `+4` 源矩形、`+8` `+0xC`、`+0x20` locked RECT、`+0x38` 锁计数、共 48 B。

### 需要主程跟进

1. **★ `0x6209C020` 的 xref 偏移异常**：汇编写 `CODE XREF: sub_6209BED0+6F336↓j`。
   偏移 `+0x6F336` 远超 `0x6209BED0` 的 329 B 函数体，说明 IDA 把跨 chunk 的跳转算进了错误的基址，
   **或者 `sub_6209BED0` 真的有一个巨型 chunk**。这条会影响「谁析构页对象」的调用链判断，请回 IDA 复核。
2. **★ 虚表槽号与 `IDirect3DDevice8` / `IDirect3DTexture8` 标准布局对不上，必须定性。**
   本批用到：`+4`(AddRef)、`+8`(Release)、`+0x40`、`+0x44`、`+0x50`、`+0x54`、`+0xF4`(244)；
   B004 用到 `+0xE0`(224)、`+0xFC`(252)。
   按裸 `d3d8.h` 顺序：`+0x40` = 索引 16 = `GetBackBuffer`、`+0xF4` = 索引 61（非标准）、
   `+0xFC` = 索引 63（非标准），而 `LockRect` 本应是 `IDirect3DTexture8` 的索引 9（`+0x24`）。
   **结论：`dword_621231DC` / `this[0]` 指向的极可能是 D3DX8 的包装接口，不是裸 D3D 接口。**
   若如此，**整个模块所有 `[vtbl+0xNN]` 调用的语义都要重新映射**，这对移植是阻塞级问题。
   建议单开一批，把 `off_6210C92C` / `off_6210C624` / `off_6210C594` 三张虚表逐槽打出来对照。
3. **`[0x621231C8]` / `[0x621231CC]`**（`0x6209BED0` 里传给 `CreateTexture` 的两个立即数）取值未查，
   疑为 D3DFMT 与 D3DPOOL。查清后才能确认图集纹理的像素格式（决定上传时要不要做 16→32 位转换）。
4. **`0x6209C110` 位图每行语义未深挖**：`v12 |= bitmap[i*2]`、`v13 |= bitmap[i*2+1]`
   说明一个「行」用 2 个 DWORD（64 位）描述，但页宽 1024 / 64 = 16 块，1024 位才够。
   **位图究竟按 16 块/行还是 32 块/行组织，直接决定分配器能否 1:1 复刻，请务必在移植前钉死。**
5. **`0x6209BDD0` 的返回约定**（真=支持 or 真=不支持）只从 `0x6209C8C0` 的两个分支反推，
   建议直接看它的设备能力探测实现确认。
6. **`0x6209C820` 与 `0x6209D150` 的重建路径存在潜在双 AddRef**：
   `D150` 先 `dword_621231E8=a1; AddRef`，再对每条目 `C820(entry, a1)`，而 `C820` 里
   `if(!dword_621231DC){ dword_621231DC=a2; AddRef }` ——
   若 `dword_621231DC` 在设备丢失时被置 0（`0x6209D0A0` 确实置 0），则重建时会再 `AddRef` 一次。
   **设备重建 ≥2 次时是否有引用泄漏，需要在真机上用 `AddRef/Release` 计数验证。**
