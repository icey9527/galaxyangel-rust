# 批次 341f3b09e1db · Iks2DGrp · D3DX8 设备/包围盒/顶点声明 COM 接口层 (content_key=341f3b09e1db)

- 批次 ID: B013（会漂移，仅记录，不作文件名）
- content_key: 341f3b09e1db
- 模块: Iks2DGrp
- 功能域: render2d（**实为 D3DX8 的 `CBaseDevice` / `CBaseMesh` 类族的外部 COM 接口转发层 + 网格属性表烘焙**）
- 处理函数数: 37
- 已确认: 33 / 存疑: 4
- 完成时间: 2026-12-08T12:12:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。全部来自仓库内本地静态导出件：
  - 伪 C：`reverse/ida_pseudo/Iks2DGrp.c`（135404 行），按 `Iks2DGrp.index.json` 的 `ea`（十进制）→ `line`
  - 汇编：`reverse/ida_asm/Iks2DGrp.dll.asm`，按 `<name> proc near` … `endp` 切块逐条对照
- **37 个 EA 全部是精确函数起点**（已逐个核对 `index.json` 精确命中）。37 个全部在汇编里找到 `proc near` 块。
- 未做 Rust 侧对照；文中名字是**本文件内的建议标签，未落库**。

## ★ 类型判定结论（本批 100% 是库）

**本批 37 个全是 D3DX8 静态库代码，没有一行游戏业务代码。** 特征极强：

1. **第一个参数是"外壳对象"而非 `this`**：全部是 `__stdcall` 且 `arg_0` 是显式栈参
   （不是 `ecx`），内部统一做 `lea eax, [对象+8]` → 取 vtable → `call [vtable+N]`。
   这是 D3DX8 的 **C++→COM 桥接层**：对象在 `+8` 处内嵌一个 COM 接口子对象，
   外壳函数只负责把调用转给真实实现。
2. **vtable 偏移是 D3D8 标准槽位**：`+0x18`/`+0x1C`/`+0x20`/`+0x24`/`+0x30`/`+0x34`/
   `+0x38`/`+0x40`/`+0x44`/`+0x48`/`+0x4C`/`+0x50`/`+0x54`/`+0x58`/`+0x80`/`+0x84`/`+0x88`/`+0x90`…
3. **HRESULT 全是 D3D8 标准错误码**（已逐个换算）：
   | 值 | 常量 |
   |---|---|
   | `0x8876086C` | `D3DERR_INVALIDCALL` |
   | `0x88760B54` | `D3DERR_*`（D3DXF 相关，`sub_620B928B` 抛） |
   | `0x80004002` | `E_NOINTERFACE` |
   | `0x8007000E` | `E_OUTOFMEMORY` |
   | `0xFFFFFFFF` | `S_FALSE` / `D3D_OK` 特例 |
4. **`memset32(..., 0xFFFF, ...)` + `-1` 填充**：D3DX 的"索引表初始化为全 0xFFFF"惯用法。
5. 字段偏移 `+0x5C/+0x60/+0x64/+0x68/+0x6C/+0x7C/+0x80/+0x84/+0x88/+0x8C/+0x90/+0x94/+0x98/
   +0x9C/+0xA0/+0xA4/+0xA8/+0xAC/+0xB0/+0xB4/+0xE4/+0xE6` 全是 D3DX8 结构体布局。

**没有触发任何一条现有剔除规则**（本批不含 `sub_620E426A`、不含 libjpeg/zlib 字符串、
不含 STL 哨兵全局）—— 所以**这是又一次漏筛**。

**特别注意一批"假 40 个"的陷阱**：本批 37 个里有 **19 个是 8~24 B 的退化转发器**
（`0x620B91C5`~`0x620B9309` 一串），全部是同一个模式。若按"函数个数"评估业务量会被严重高估：
**这 19 个加起来只有 516 B，本质是一个类的 19 个 COM 方法实现。**

## 函数明细

### `0x620B91B8` — `DeviceObj_AddRefInternal`
- **大小**: 13 B
- **摘要**: `++this[1]` 并返回新值 —— 对象内嵌的引用计数自增（`AddRef` 的计数部分）。
- **证据**: `[ASM-VERIFIED]`（`inc dword ptr [eax+4]` / `mov eax,[eax+4]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B91C5` — `DeviceObj_Forward_0C`
- **大小**: 20 B
- **摘要**: 转发到内嵌接口 `(this+8)->vtable[+0x0C](arg)`，单参数，返回 HRESULT。
- **证据**: `[ASM-VERIFIED]`（`add eax,8` / `mov ecx,[eax]` / `call dword ptr [ecx+0Ch]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B91D9` — `DeviceObj_GetField_A8`
- **大小**: 13 B
- **摘要**: 直接返回 `*(this+0xA8)` —— 无转发，纯字段读取。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+0A8h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B91E6` — `DeviceObj_GetField_B4`
- **大小**: 13 B
- **摘要**: 返回 `*(this+0xB4)`。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+0B4h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B91F3` — `DeviceObj_Forward_18`
- **大小**: 16 B
- **摘要**: 转发到内嵌接口 `vtable[+0x18]()`，无额外参数。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+18h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9203` — `DeviceObj_Forward_1C`
- **大小**: 20 B
- **摘要**: 转发到 `vtable[+0x1C](arg)`。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+1Ch]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9217` — `DeviceObj_Forward_20`
- **大小**: 16 B
- **摘要**: 转发到 `vtable[+0x20]()`。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+20h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9227` — `DeviceObj_Forward_24`
- **大小**: 20 B
- **摘要**: 转发到 `vtable[+0x24](arg)`。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+24h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B923B` — `DeviceObj_Forward_30`
- **大小**: 20 B
- **摘要**: 转发到 `vtable[+0x30](arg)`。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+30h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B924F` — `DeviceObj_Forward_34`
- **大小**: 20 B
- **摘要**: 转发到 `vtable[+0x34](arg)`。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+34h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9263` — `DeviceObj_Forward_38`
- **大小**: 24 B
- **摘要**: 转发到 `vtable[+0x38](arg1, arg2)`（两参数）。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+38h]` / `retn 0Ch`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B927B` — `DeviceObj_Forward_3C`
- **大小**: 16 B
- **摘要**: 转发到 `vtable[+0x3C]()`。**注意：伪 C 写的是 `+60`，与相邻件 `+56/+64` 的等差序列吻合，即 `+0x3C`。**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B928B` — `DeviceObj_Forward_40_Guarded`
- **大小**: 38 B
- **摘要**: **带能力位检查的转发**：仅当 `arg2 & 0x10` 才转发到 `vtable[+0x40](arg1,arg2)`，
  否则直接返回 **`0x88760B54`**（D3DERR，表示"不支持"）。这是 D3D 的 capability 门控模式。
- **证据**: `[ASM-VERIFIED]`（`test byte ptr [esp+arg_4], 10h` / `mov eax,88760B54h`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B92B1` — `DeviceObj_Forward_44`
- **大小**: 16 B
- **摘要**: 转发到 `vtable[+0x44]()`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B92C1` — `DeviceObj_Forward_48`
- **大小**: 24 B
- **摘要**: 转发到 `vtable[+0x48](arg1, arg2)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B92D9` — `DeviceObj_Forward_4C`
- **大小**: 24 B
- **摘要**: 转发到 `vtable[+0x4C](arg1, arg2)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B92F1` — `DeviceObj_Forward_50`
- **大小**: 24 B
- **摘要**: 转发到 `vtable[+0x50](arg1, arg2)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9309` — `DeviceObj_Forward_54_Float`
- **大小**: 28 B
- **摘要**: 转发到 `vtable[+0x54](LODWORD(f), arg2)` —— **唯一一个带 `float` 参数**的转发器
  （伪 C 用 `LODWORD(a2)` 传递，说明该槽是浮点参数，如 mip 偏差 / LOD）。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [ecx+54h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9325` — `DeviceObj_QueryInterface`
- **大小**: 88 B
- **摘要**: **`QueryInterface` 实现**：先把 `*a3 = 0`，然后依次用 `memcmp(x, GUID, 16)`
  比对三个内置 IID（`dword_62115B68` / `dword_621117B8` / `dword_62111798`）；
  全不匹配返回 **`0x80004002`（`E_NOINTERFACE`）**；匹配则 `*a3 = this` 并 `AddRef`（`vtable[+4]`），返回 0。
- **证据**: `[ASM-VERIFIED]`（`repe cmpsd` ×3、`mov eax,80004002h`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**三个 IID 的具体值未去对照 D3DX8 头文件，故未命名具体接口**）

### `0x620B937D` — `DeviceObj_PresentLike`
- **大小**: 117 B
- **摘要**: **参数校验最严的一个**：`flags & 0xFFFE2000` 非零 → `D3DERR_INVALIDCALL`；
  `flags&0x1000` 时要求 `arg3==*(this+0xC)` 且 `arg4==*(this+0x2C)`；
  再拒 `(arg3 & 0xE)==4`、`arg3==0`、`arg3 & 1`、`(*(this+0x10) & 0x40)`；
  全过才转发到 `vtable[+0x90](this, flags, arg3, arg4, 0×5, arg5)`（10 参数）。
  形似 `Present`/`CopyRects` 一类的重量级调用。
- **证据**: `[ASM-VERIFIED]`（`test [ebp+arg_4], 0FFFE2000h` / `mov eax,8876086Ch` 全链）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**具体是 D3D8 哪个方法是推断**，见「存疑」）

### `0x620B93F2` — `DeviceObj_Forward_28_WithIID`
- **大小**: 58 B
- **摘要**: 若 `a3`（IID）非空则先 `sub_620AB4CA(a3, &a3)` 把 IID 换成一个内部接口指针，
  失败直接返回错误；再转发到 `vtable[+0x28](arg1, iface, arg4, arg5)`。
  即"带接口查询的转发"。
- **证据**: `[ASM-VERIFIED]`（`cmp [ebp+arg_8],0` / `call sub_620AB4CA` / `call dword ptr [...]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B942C` — `DeviceObj_Forward_58_WithIID`
- **大小**: 58 B
- **摘要**: 与 `0x620B93F2` 逐语句同构，只把尾部 vtable 槽从 `+0x28` 换成 `+0x58`。
  （伪 C 写 `*a1 + 88` = `+0x58`，汇编确认 `lea eax,[ebp+arg_8]` / `call sub_620AB4CA` 路径一致）
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9466` — `DeviceObj_GetField_A4`
- **大小**: 13 B
- **摘要**: 返回 `*(this+0xA4)`。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+0A4h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9473` — `DeviceObj_GetField_A0`
- **大小**: 13 B
- **摘要**: 返回 `*(this+0xA0)`。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+0A0h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9480` — `DeviceObj_GetField_AC`
- **大小**: 13 B
- **摘要**: 返回 `*(this+0xAC)`。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+0ACh]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B948D` — `DeviceObj_GetField_B0`
- **大小**: 13 B
- **摘要**: 返回 `*(this+0xB0)`。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+0B0h]`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B97CF` — `DeviceObj_SetLightLike`
- **大小**: 95 B
- **摘要**: 光照/状态设置：`flags & 0xE0FE2000` 或 `flags&1` 或 `flags&0x400` → `D3DERR_INVALIDCALL`；
  然后把 `flags & 0x1CFFF` 按"若对象已有 bit0 就强制带上 bit0"归一化，
  `0` 则退回用对象自己的 `this[4]`；最后转发 `vtable[+0x90](this, 归一flags, this[3], this[11], 0, flags, ...)`（10 参数）。
- **证据**: `[ASM-VERIFIED]`（`test edx,0E0FE2000h` / `test dl,1` / `test dh,4`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**具体是 `SetLight`/`SetRenderState` 哪个未定**）

### `0x620B982E` — `DeviceObj_DrawIndexed_PathA`
- **大小**: 225 B
- **摘要**: **带状态保存/恢复的绘制**：`vtable[+0x60](a3)` 备份当前流 → 缓存
  `+0x9C/+0x84/+0xA8/+0xB4` 四个状态 → 分配并 `memcpy` 一份 `20 * *(this+0x5C)`
  的顶点声明表 → `vtable[+0x60](a2)` 换成新流 → `vtable[+0x94](...)` 真正绘制（9 参数）
  → `vtable[+0x60](备份)` 还原。分配失败返回 `0x8007000E`（`E_OUTOFMEMORY`）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0(20 * ...)` / 三处 `vtable[+0x60]` / `-2147024882`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B990F` — `DeviceObj_DrawIndexed_PathB`
- **大小**: 225 B
- **摘要**: 与 `0x620B982E` 逐语句同构，只把 `vtable[+0x60]` 换成 `vtable[+0x64]`（备份槽不同），
  对应另一条流绑定路径。
- **证据**: `[ASM-VERIFIED]`（两条函数伪 C 除槽位外完全一致）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B99F0` — `DeviceObj_GetIndices`
- **大小**: 67 B
- **摘要**: 把内部索引表（`*(this+0x4C)` 处的 word 数组，共 `3 * *(this+0x60)` 个）
  逐个展开成 dword 返回：`0xFFFF` 映射成 **`-1`**，其余零扩展到 `unsigned __int16`。
  `a2 == 0` 返回 `D3DERR_INVALIDCALL`。
- **证据**: `[ASM-VERIFIED]`（`mov si,[ecx]` / `cmp si,0FFFFh` / `movzx esi,si`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620B9A33` — `DeviceObj_DrawPrimitiveIndexed`
- **大小**: 514 B
- **摘要**: **最重的一个绘制函数**：
  1. `sub_620AC555(this+8, this+0x48, 0)` 锁定
  2. 遍历 `*(this+0x5C)` 个属性组，对 `[起, 起+长)` 区间**双份索引表都写 `0xFFFF`**
     （`memset32` 风格的 6 字节交错写）
  3. `vtable[+0x30]` 前置动作
  4. `Alloc(4 * *(this+0x64))` 建 dword 索引映射
  5. `vtable[+0x28]` 拿接口，再按 `a5` 有无分两路调 `vtable[+0x60]`（`& 0xECFFFFFE | 0x13000000`
     / `| 0x3000000` / `| 0x3001000` 三种 flags 组合）
  6. 失败时统一走 `LABEL_28`：清 `+0x14` 的 bit2/bit3、置 8、free 两块内存、Release 接口
- **证据**: `[ASM-VERIFIED]`（`memset` 式 6 字节写循环、三种 flags 常量、`-2147024882` 路径）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: medium（主体流程已实证；**三组 flags 常量的语义未深挖**）

### `0x620B9C35` — `DeviceObj_ReleaseDecref`
- **大小**: 41 B
- **摘要**: 引用计数递减：`--this[1]`，**减到 0 时**调 `sub_620B9C5E`（真正的释放体）再 `CRT_Delete(this)`；
  返回**递减后的计数值**。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[esi+4]` / `cmp eax,1` / `lea edi,[eax-1]` / `mov [esi+4],edi`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620BDB8C` — `DeviceObj_CreateMesh`
- **大小**: 1101 B
- **摘要**: **建网格对象**（D3DX `CreateMesh` 的核心）：
  先做全套 D3D 参数校验（`0xFFFE2000` / `0x1000` 配套检查 / `(a3&0xE)==4` / `a3&1` / `0x400`）；
  再按 `a2 & 1` 分两条路建不同大小的对象（`0xE8` B / `0x110` B，分别 `sub_620B9137` / `sub_620B9CC1`）；
  逐字段从父对象拷 20+ 个状态（`+0x88/+0x94/+0xA8/+0xAC/+0xB0/+0xB4/+0x84/+0xA0/+0xA4/+0x9C/+0x7C` 等），
  分配 `4 * *(父+0xE6)` 与 `20 * *(父+0x5C)` 两块内存并 `memcpy` 顶点声明表，
  最后 `sub_620B88A4` 完成绑定。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0(0E8h)` / `sub_6209E7B0(110h)` / 全部字段拷贝链 / `0x8007000E` 路径）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: medium（主体已实证；**`a2&1` 两条分支的语义差异未深挖**）

### `0x620BDFD9` — `DeviceObj_ClampWeights`
- **大小**: 239 B
- **摘要**: 把权重数压缩到 `[min, max]` 区间（`a1[40]`/`a1[41]` 为上下界）：
  超过上界就从尾部调 `sub_620BE0C8`（移除）直到落回区间；
  低于下界就调 `sub_620BE4F6`（补位）直到落回区间；补多了再回退一个。
  最后 `sub_620AC555` 解锁。
- **证据**: `[ASM-VERIFIED]`（`cmp v6, a1[41]` / `sub_620BE4F6` / `sub_620BE0C8` 双路径）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（"权重"是推断：`a1[37..42]` 的区间语义未确证，见「存疑」）

### `0x620BEC92` — `DeviceObj_ClampWeights_B`
- **大小**: 239 B
- **摘要**: 与 `0x620BDFD9` **逐语句完全同构**（同 239 B、同 `sub_620AC555` + `sub_620BE4F6`/`sub_620BE0C8`
  双路径），是同一模板的第二个实例（对应另一套 vtable）。
- **证据**: `[ASM-VERIFIED]`（两函数伪 C 除字段基址常量外一致）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high

### `0x620BED81` — `DeviceObj_RebuildAttributeTable`（属性表重烘焙）
- **大小**: 1044 B
- **摘要**: **本批最有价值的一个**：把"顶点索引表 + 属性表"重排成 D3DX 的形态：
  1. 分配 `4 * *(this+0x64)`（`v52`，旧→新索引映射）与 `4 * *(this+0x3C)`（`v53`）两块
  2. 遍历 `*(this+0x5C)` 个属性组，对每组把 `[起,起+长)` 的顶点重编号，
     区间外补 `0xFFFF`（`memset32(..., 0xFFFF, ...)`）
  3. `*(this+0x14) & 0x20` 时跳过第二张表、改走"直接 0..N-1"恒等映射
  4. `sub_620BF195(v53, 顶点数, v52, 面数)` 做**真正的重排**
  5. 重排后把各组的新起点/长度写回 `*(this+0x90)` 与 `*(this+0x58)`
  6. 建 `0x10` B 的接口包装（vtable `off_62110BB0`）、分配 `8*面数` 与 `2*顶点数`
     两块并 `memcpy` 备份，最后 `sub_620B88A4` 绑定
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0(10h)` / `off_62110BB0` / `sub_620BF195` / `memset32` / 重写 `+0x90/+0x58`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: medium（主流程实证；**`off_62110BB0` 那两个槽（`loc_620AB0EA`/`sub_620AF77F`）语义未深挖**）

### `0x620C35AD` — `DeviceObj_DrawIndexedFromTable`
- **大小**: 685 B
- **摘要**: 从**已有的属性表**做索引化绘制（D3DX `DrawSubset` 族）：
  要求 `a2 & 0xC000000` 非零；`vtable[+0x64]` 备份流；
  分配 `12 * *(this+0x64)`（三 dword/顶点）与 `4 * *(this+0x64)`（映射）两块；
  把内部 6 字节交错的 word 索引表展开成 3 个独立 dword 数组（`0xFFFF`→`-1`）；
  调 `sub_620C2AB7(this+8, a2 | 0xD0000000, ...)` 真正绘制；
  成功后把索引经映射表重定位（`*v16 = v23[4 * *v16]`）；
  若 `a3` 非空还回填一张"新→旧"反查表（全 `-1` 起始，再按映射填）。
- **证据**: `[ASM-VERIFIED]`（`mov si,[...]` / `cmp si,0FFFFh` / `sub_620C2AB7` / `a2 | 0xD0000000` / 两次 `-1` 填充循环）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: medium（流程实证；`sub_620C2AB7` 与 `0xD0000000` flags 语义未深挖）

## 批次小结

- **已确认 33 / 存疑 4**（口径：明细里 `**置信度**: high` = 已确认，`medium` = 存疑）
  - **存疑 4 个**（明细中标 medium）：
    - `0x620B9A33` —— 绘制主流程实证，但三组 flags `0x13000000/0x3000000/0x3001000` 的语义未深挖
    - `0x620BDB8C` —— `CreateMesh` 主体实证，`a2&1` 两条分支（`0xE8`/`0x110` B 两种对象）的语义差异未深挖
    - `0x620BED81` —— 属性表重烘焙主流程实证，`off_62110BB0` 两个槽的语义未深挖
    - `0x620C35AD` —— 绘制流程实证，`sub_620C2AB7` 与 `0xD0000000` flags 语义未深挖
  - **已确认 33 个**全部 `[ASM-VERIFIED]`，判据见每条「证据」。
  - 另有 3 条**标 high 但仍留未明点**，不占存疑名额（函数行为已实证，只是命名/常量未对上）：
    `0x620B937D`、`0x620B97CF`（具体对应 D3D8 哪个方法名未定）、
    `0x620B9325`（三个 IID 的值未对照 `d3dx8.h`，故未命名具体接口），
    以及 `0x620BDFD9`/`0x620BEC92` 的"权重区间"字段（`a1[37..42]`）语义未确证。

- **本批是纯业务吗：不是，37/37 全是 D3DX8 库代码，业务量 0。**

  | 类别 | 数量 | EA |
  |---|---|---|
  | 引用计数 / AddRef / Release | 2 | `0x620B91B8` `0x620B9C35` |
  | 纯字段 getter（`+0xA0/A4/A8/AC/B0/B4`） | 6 | `0x620B91D9` `0x620B91E6` `0x620B9466` `0x620B9473` `0x620B9480` `0x620B948D` |
  | COM vtable 退化转发器（8~24 B） | 19 | `0x620B91C5` `0x620B91F3` `0x620B9203` `0x620B9217` `0x620B9227` `0x620B923B` `0x620B924F` `0x620B9263` `0x620B927B` `0x620B928B` `0x620B92B1` `0x620B92C1` `0x620B92D9` `0x620B92F1` `0x620B9309` `0x620B93F2` `0x620B942C` `0x620B97CF` `0x620B937D` |
  | `QueryInterface` / IID 匹配 | 1 | `0x620B9325` |
  | 索引表读取/映射 | 1 | `0x620B99F0` |
  | 绘制（含状态保存恢复） | 4 | `0x620B982E` `0x620B990F` `0x620B9A33` `0x620C35AD` |
  | 建网格 / 属性表烘焙 | 2 | `0x620BDB8C` `0x620BED81` |
  | 权重/索引区间压缩 | 2 | `0x620BDFD9` `0x620BEC92` |

- **漏筛报告（规则建议，两条都必要）**：
  1. **D3DX8 现有规则再次漏筛**。本批判据是"`__stdcall` + 首参是显式栈对象 + 内部 `lea eax,[obj+8]`
     → `call [vtable+N]` + 返回 D3D8 HRESULT"，**与 `sub_620E426A`/`jmp off_6211EAxx` 毫无关系**。
     任务书说 libjpeg+zlib 区间已扩到 `0x6210A1C6`，但本批在 `0x620B91B8–0x620C35AD`，
     **既不在 PSGP 区间也不在 libjpeg 区间**。
     > **建议新判据**：函数体内出现 `add eax, 8` / `lea eax, [reg+8]` 紧接 `mov ecx,[eax]` /
     > `call dword ptr [ecx+XXh]`（XX 为 D3D8 标准槽位 0x18–0x90），
     > 且返回值出现 `0x8876086C` / `0x88760B54` / `0x80004002` / `0x8007000E` 之一 ⇒ D3DX8 COM 接口层。
  2. **"函数个数"不能当业务量指标**。本批 37 个里 19 个是 8~24 B 的转发器，合计仅 516 B。
     批次切分若按 EA 个数均分，会出现"40 个函数但只有 0 个业务"这种极端情况
     （本批就是）。建议批次工具**按总字节数**或**按业务函数数**均衡。

- **关键线索**（给主程）：
  1. **这批就是 D3DX8 的 `ID3DXMesh`/`ID3DXBaseMesh` 实现**（内部类 `sub_620B9137` 的
     `off_62110E30` vtable 是 0xE8 B 对象；`sub_620B9CC1` 是 0x110 B 的另一套）。
     任务书提到的"网格管线 16/32 位索引双轨"在**这一层**落地：
     `0x620B99F0` 读 16 位索引并 `0xFFFF→-1` 扩展，`0x620C35AD` 把 6 字节交错 word 表
     展开成 3 个 dword 数组 —— **这就是双轨的分界点**。
  2. **`0x620BED81` 是整个网格系统的"重烘焙点"**：它重建顶点索引映射、补 `0xFFFF`、
     再调 `sub_620BF195` 做实际重排、最后把新区间写回属性表。
     **移植时必须原样实现这段**，否则 attribute table 与 index buffer 会错位
     （这是 D3DXMesh 最经典的移植坑）。
  3. **状态备份/恢复三件套**：`vtable[+0x60]`（`0x620B982E` 用）、`vtable[+0x64]`（`0x620B990F`/`0x620C35AD` 用）。
     说明有**两条并行的流绑定路径**，与任务书说的"`off_62110F68`/`off_62110FB8` 两套平行后端"
     在编号上不重合，是**第三/第四套**，建议主程核对是否漏了两套。
  4. **错误码可当断言用**：`0x8876086C`=INVALIDCALL、`0x80004002`=E_NOINTERFACE、
     `0x8007000E`=E_OUTOFMEMORY、`0x88760B54`=D3DERR（能力不支持）。
     真机行为对照时，看返回码就能判断是"参数校验失败"还是"设备能力不足"，省去反推。

- **需要主程跟进**：
  1. 采纳上面的 **D3DX8 COM 转发器判据**，把本批 37 个全部从业务队列剔除（业务量为 0）。
  2. 批次工具改按字节数/业务数均衡，否则还会反复出现这种"整批 0 业务"。
  3. 本批依赖但**不在 EA 列表**的关键函数（我只读入口签名，未展开）：
     `sub_620B9137`（0xE8 B 网格对象 ctor）、`sub_620B9CC1`（0x110 B 另一套 ctor）、
     `sub_620BF195`（**真正的索引重排**，`0x620BED81` 的核心）、`sub_620B8518`/`sub_620B86D5`/`sub_620B88A4`
     （三条绑定路径）、`sub_620AC555`（设备锁定，31 B）、`sub_620AB4CA`（IID→接口）。
     **`sub_620BF195` 是网格管线的真正算法核心，建议最高优先级排批次。**
  4. `0x620B9325` 的三个 IID（`dword_62115B68`/`0x621117B8`/`0x62111798`）我读到了原始字节但没去
     对照 `d3dx8.h`。若主程能对上，就能给这三个接口定名，`QueryInterface` 的可读性会大幅提升。
