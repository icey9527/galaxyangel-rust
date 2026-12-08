# B009 · Iks2DGrp · CGMan 图形对象管理器 + CGTexObj 资源类 (content_key=464e3b1b677f)

- 批次 ID: B009
- content_key: 464e3b1b677f
- 模块: Iks2DGrp
- 功能域: render2d / 2D 图形对象管理（CGMan = 全局 sprite/纹理对象池 + 渲染调度），导出 71 个符号的主体
- 处理函数数: 40
- 已确认: 33 / 存疑: 7
- 完成时间: 2026-12-08T11:05:00+09:00
- 执行者: wa2

## 0. 批次构成速览

| 段 | EA | 归属 | 数量 |
|---|---|---|---|
| A | `0x62086940`–`0x62086CC0` | **MSVC `std::_Tree` 红黑树机器码（库残留，规则漏掉）** | 7 |
| B | `0x62086D20` `0x62087B30` | CRT 静态初始化 thunk 目标（`_initterm` 表成员） | 2 |
| C | `0x62086D40`–`0x62087280` | **CGTexObj 类**（vtable `off_6210C3C0`）：ctor / copy-ctor / operator= / dtor / Load / Assign | 6 |
| D | `0x62087330`–`0x62087970` | CGTexObj 的**字形点阵生成**与**纹理格式转换/上传** | 5 |
| E | `0x62088310`–`0x62089610` | **CGMan 导出 API**（Init/Release/Render/OpenGObj/Show/Move/SetPriority/SetScale/…） | 20 |

CGMan 对象布局（由本批 20 个导出方法 + `ms_cs` 全局交叉重建）：

```
+0x00 vtable                     +0x04 flags (bit31 = 已 Init；|4 = 设备丢失)
+0x0C IDirect3DDevice8*          +0x10 IDirect3DVertexBuffer8*(Init 里 a4*621230E0 个 452B 槽)
+0x18 HWND                       +0x1C 对象树 (std::_Tree 指针, 由 +7*4 访问)
```
全局：`?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A`（`0x621230DC`，**所有 API 都先进这把锁**）、`dword_621230E0`（Init 用的 452B 单元计数）。

## 函数明细

### `0x62086940` — `std::_Tree_InsertAndRebalance`
- **大小**: 613 B
- **摘要**: `std::_Tree::insert` 的完整实现：分配 0x24 字节节点、挂左/右/父指针、插入后按红黑树规则旋转+重着色（两处镜像分支 + 祖父节点提升）。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]` 节点头 0x24 = 3×DWORD 指针 + 20B 值 + 1 DWORD 颜色，`v6[8]=0` 置红色；哨兵全局 `dword_621230A4`；旋转代码与 MSVC7 `_Tree::_Insert` 逐指令同构。
- **调用者**: `sub_62086530`
- **置信度**: high
- **⚠ 库残留**：本批 7 个 `_Tree` 函数属于 STL，按题面规则应已剔除但**没有**。见 §批次小结。

### `0x62086BB0` — `std::_Tree_AllocNode`
- **大小**: 27 B
- **摘要**: `node = alloc(0x24); node->parent=a1; node->color=a2;`（节点分配器）。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]`（`push 24h` + 两处 `mov [eax+4]/[eax+20h]`）
- **置信度**: high

### `0x62086BD0` — `std::_Tree_IteratorNext`
- **大小**: 67 B
- **摘要**: 中序后继：右子树非空则取最左，否则向上找"当前是父的左孩子"的祖先。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]` 与 `_Tree::iterator::operator++` 同构（`[eax+8]` 右、`[eax+4]` 父、哨兵 `621230AC`）。
- **置信度**: high

### `0x62086C20` — `std::_Tree_IteratorPrev`
- **大小**: 81 B
- **摘要**: 中序前驱：左子树非空则取最右，否则向上找"当前是父的右孩子"的祖先；`_Isnil` 时按 `_Myhead` 特判。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]`
- **置信度**: high

### `0x62086C80` — `std::_Tree_ValueCopy84`
- **大小**: 24 B
- **摘要**: `if (dst) memcpy(dst, src, 0x54);`（84 字节值类型拷贝蹦床）。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]`（`push 54h` memcpy）
- **置信度**: high

### `0x62086CA0` — `std::_Tree_ValueCopy20`
- **大小**: 24 B
- **摘要**: `if (dst) memcpy(dst, src, 0x14);`（20 字节值类型拷贝蹦床，正是 `_Tree` 节点里的值段宽度）。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]`
- **置信度**: high

### `0x62086CC0` — `std::_Tree_FreeNode`
- **大小**: 30 B
- **摘要**: 先调值析构 `sub_62085970`，再按 `a2&1` 决定是否 `free`。
- **证据**: `[ASM-VERIFIED]` `[LIB-LEAK]`
- **置信度**: high

### `0x62086D20` — `Iks2DGrp_StaticInit_AllocBlockA`
- **大小**: 16 B
- **摘要**: `dword_62123098 = sub_620AB422(452);` —— CRT `_initterm` 静态初始化项（经 `sub_62086D10` thunk），预分配 452 字节全局块。
- **证据**: `[ASM-VERIFIED]` `sub_62086D10` 是 `jmp sub_62086D20` 的 thunk，且 `sub_62086D10` 自身在 `.data` 初始化表里；`push 1C4h`。
- **置信度**: high（是静态初始化）；medium（62123098 的用途——全工程无读取点，疑为预留/对齐占位）
- **备注**: 452(0x1C4) 与 CD3DCursor/CDShow 的分配尺寸**完全相同**，是引擎统一的"全局单例块"尺寸常量。

### `0x62086D40` — `CGTexObj_Ctor`
- **大小**: 177 B
- **摘要**: CGTexObj 构造：调基类 ctor `sub_6208C770`，初始化采样参数 `+0x98/+0x9C = 0x10001`（U/V 方向均为 WRAP+POINT）、`+0x108=1`、`+0xA8=CMem`、`+0x78/-1`、`+0x0C=-1`（D3D 纹理无效值），最后挂 vtable `&off_6210C3C0`。
- **证据**: `[ASM-VERIFIED]` `mov dword ptr [esi], offset off_6210C3C0`；`0x10001` 立即数两处（D3DTADDRESS_WRAP=1 | D3DTEXF_POINT=1 打包）。
- **置信度**: high

### `0x62086E20` — `CGTexObj_CopyCtor`
- **大小**: 230 B
- **摘要**: CGTexObj 拷贝构造：拷 `+0x7C` 类型字、`+0x84` 起 0x26 字节（D3DX 采样状态结构）、`+0xAC` 透亮度、`+0xB0` CMem、`+0xC4`；`+0x80` 走虚函数 `vt+48` 做 AddRef 克隆。
- **证据**: `[ASM-VERIFIED]` `qmemcpy(this+66, a2+132, 0x26)`；两处 `call [vtbl+30h]`。
- **置信度**: high

### `0x62086F10` — `CGTexObj_operator=`
- **大小**: 260 B
- **摘要**: CGTexObj 赋值：逐字段拷 + `CMem::operator=` + `+0x80` 上的 `vt+4`(Release)/`vt+48`(Clone) 引用计数转移；自赋值提前返回。
- **证据**: `[ASM-VERIFIED]`（`cmp this,a2; jz` 早退；`CMem::operator=` 与 `vt+4/vt+48` 两个分支）
- **置信度**: high

### `0x62087020` — `CGTexObj_Dtor`
- **大小**: 132 B
- **摘要**: CGTexObj 析构：挂回 vtable、按需调 `sub_6208D2C0` 释放 D3D 纹理、清 `+0x08` 的 bit12(0x1000)、`vt+4` 释放 `+0x80`、`CMem::~CMem`(+0xB0)、最后基类 dtor `sub_6208CEC0`。
- **证据**: `[ASM-VERIFIED]` `and BYTE1([this+8]), ~10h`（清 0x1000）。
- **置信度**: high

### `0x620870B0` — `CGTexObj_Load`
- **大小**: 461 B
- **摘要**: 从文件载入纹理对象：`LoadToCMem` 读入内存 → **嗅探首 4 字节魔数**决定实例化哪个子类 → 调其 `vt+12` 的 Load(CMem, path) → 成功则清 flag 0x1000。
- **证据**: `[ASM-VERIFIED]` 立即数全部解码为 ASCII：
  | 魔数 | ASCII | 分配尺寸 | 构造器 |
  |---|---|---|---|
  | `0x204E4154` | `'TAN '` | 0xDC | `sub_620999E0` |
  | `0x20323354` | `'T32 '` | 0xC4 | `sub_62097FD0` |
  | `0x204D4254` | `'TBM '` | 0xA4 | `sub_6209AD70` |
  | `0x204D5250` | `'PRM '` | 0x90 | `sub_62091640` |
  | `0x20544152` | `'RAT '` | 0xB0 | (见伪 C 后续行) |
  | `0x34343434` / `0x35353531` | `'4444'` / `'1555'` | 0xC4 | `sub_62097FD0` |
  不支持时 `CMem::Free` 并返回 `0x410D0201`(1091305729)。
- **调用者**: `sub_62085260`
- **置信度**: high
- **移植要点**: **纹理文件头 4 字节是 ASCII 魔数**，`'T32 '`/`'TAN '`/`'TBM '`/`'PRM '`/`'RAT '` + 两种纯十六进制标签 `'4444'`/`'1555'`。这是资源格式的第一手证据。

### `0x62087280` — `CGTexObj_AssignIfSameType`
- **大小**: 167 B
- **摘要**: 仅当 `+0x7C` 的 16 位类型字相同时，才把 `+0x84` 起 0x14 字节、CMem、`+0x20..+0x2C`、`+0xA8`、`+0xAC` 拷过去，并把 `+0x80` 的旧对象 Release 后 Clone；类型不同则**什么都不做**直接返回旧值。
- **证据**: `[ASM-VERIFIED]`（`cmp [this+7Ch], [a2+7Ch]` 守卫全函数体）
- **置信度**: high

### `0x62087330` — `CGTexObj_BuildGlyphBitmap`
- **大小**: 922 B
- **摘要**: **动态字形点阵生成**：`GetGlyphOutlineA` 取字形轮廓黑盒 → `CMem::Alloc` 缓冲 → 在内存 DC 上用 `SelectObject`+`SetRect` 把字形画进 8bpp 位图 → 回填 `+0x84` 的度量（黑盒矩形/ABC 宽度）→ 调 `sub_620876D0` 选目标格式。
- **证据**: `[ASM-VERIFIED]`（`__imp_GetGlyphOutlineA`、`__imp_SelectObject`、`__imp_SetRect`、`__imp_SetRectEmpty`、`CMem::Alloc` 全部列出）
- **调用者**: `sub_62085260`
- **置信度**: high
- **移植要点**: 文字渲染**不走 ID3DXFont**，而是自己 `GetGlyphOutline` + GDI 画位图再上传成纹理。与题面「CDShow 文字排版 `\c(N)` 颜色转义 + `IsDBCSLeadByteEx`」属同一子系统。

### `0x620876D0` — `CGTexObj_ChooseTextureFormat`
- **大小**: 136 B
- **摘要**: 探测渲染目标格式决定上传用哪种 16 位格式：当前 backbuffer 是 `21`(D3DFMT_A8R8G8B8) 或 `22`(X8R8G8B8) 时不换；否则 `CheckDeviceFormat(26 = D3DFMT_A4R4G4B4)`，再不行 `29`(?)，都不支持返回 0。结果缓存进 `dword_621230B4`。
- **证据**: `[ASM-VERIFIED]` 立即数 `15h(21)` `16h(22)` `1Ah(26)` `1Dh(29)`；`call [vtbl+20h]` = GetDisplayMode/GetRenderState；`sub_620CB61A` = CheckDeviceFormat 薄封装。
- **置信度**: medium-high（格式枚举值按 D3DFORMAT 手册对齐，21/22 已确证，26/29 为推断）

### `0x62087760` — `CGTexObj_UploadTexture`
- **大小**: 217 B
- **摘要**: 创建并填充 D3D 纹理：已在 `+0x80` 有对象则退出；调 `sub_6208D160` 探测、`sub_6208D360` 建纹理（传 `+0x70` 处的尺寸/格式），然后按 `+0xAC` 是否有值分派到 `sub_62087840`（纯拷贝）或 `sub_62087970`（带 alpha 测试），失败返回 `0x510F0202`。
- **证据**: `[ASM-VERIFIED]`（`+0xBC`/`+0x80` 判空、`dword_621230B4` 复用、两个分支调用）
- **置信度**: high

### `0x62087840` — `CGTexObj_Convert32to16_Opaque`
- **大小**: 303 B
- **摘要**: 32bpp→目标格式的行拷贝：源行距 `(srcPitch+3)&~3`，逐字节搬并**把 alpha 固定为 0xFF**（`HIBYTE(v17)=0xFF` 起步），每写一行走一次 `sub_6208EC60` 锁行/解锁。
- **证据**: `[ASM-VERIFIED]`（`lea v4,[eax+3] / and v4,~3` 行对齐；`v17=-1` 初始即 alpha=0xFF）
- **置信度**: high

### `0x62087970` — `CGTexObj_Convert32to16_AlphaTest`
- **大小**: 376 B
- **摘要**: 同上但**保留 alpha 并按 `0x80` 阈值二值化**（`test v11(80h), *v12` 决定是否透明），另按 `+0xC0/+0x88` 计算源行数 `srcLen/width`。
- **证据**: `[ASM-VERIFIED]`（`mov v11, 80h` 阈值；`this[48]/this[34]` 除法）
- **置信度**: high

### `0x62087B30` — `Iks2DGrp_StaticInit_AllocBlockB`
- **大小**: 16 B
- **摘要**: `dword_621230B0 = sub_620AB422(452);` —— 另一个 CRT 静态初始化项（经 `sub_62087B20` thunk 跳入）。
- **证据**: `[ASM-VERIFIED]`（`push 1C4h`；`sub_62087B20` 是 `jmp` thunk）
- **置信度**: high（静态初始化）；medium（用途未定，全工程仅写无读）

### `0x62088310` — `CGMan::SetGObjToList`
- **大小**: 110 B
- **摘要**: 持 `ms_cs` 锁，把 `CGTexObj*` 插入 CGMan 的对象树（`sub_6208AEA0` 走 `_Tree::insert`），返回对象句柄 `obj+4`。
- **证据**: `[ASM-VERIFIED]`（`EnterCriticalSection(&ms_cs)` / `LeaveCriticalSection` 成对；返回 `*(a2+4)`）
- **置信度**: high

### `0x620884C0` — `CGMan::Init`
- **大小**: 341 B
- **摘要**: 初始化：校验 `+0x04` 状态、`IsWindow(hWnd)`、设备非空 → 存 HWND/设备并 AddRef → 查设备能力（`vt+28` 写 212 字节结构，`v8[28]>=0` 判可用）→ 按 `a4` 计算顶点缓冲尺寸 `a4 * dword_621230E0`、FVF=8、stride=452，`CreateVertexBuffer`(`vt+92`) → 置标志 `|=0x80000000`。
- **证据**: `[ASM-VERIFIED]`（错误码 `0x510F0103`(1359806467) / `-250806270..272`；`push 8`、`push 1C4h`）
- **置信度**: high
- **移植要点**: `stride=452`、`FVF=8`（= D3DFVF_XYZ? 需要核对，8 通常是 D3DFVF_DIFFUSE）；顶点缓冲一次按 `a4` 个块预分配。

### `0x62088620` — `CGMan::Release`
- **大小**: 201 B
- **摘要**: 持锁遍历对象树逐个 `vt+4` 释放对象，再清空树，然后 Release 顶点缓冲(`+0x10`)与设备(`+0x0C`)、清 bit31。
- **证据**: `[ASM-VERIFIED]`（树遍历 `*(*(this+7)+4)` 为 `_Myhead`，`sub_6208B660` 迭代器++，`sub_6208B590` erase）
- **置信度**: high

### `0x620886F0` — `CGMan::UpdateObjects`
- **大小**: 152 B
- **摘要**: 持锁，仅当已 Init（`+0x04 < 0` 即 bit31 置位）且树非空时，对每个对象调 `sub_6208BD10(obj, tick)` 推进动画/状态。
- **证据**: `[ASM-VERIFIED]`（`cmp [ecx+4],0; jge skip` 即判 bit31）
- **置信度**: high

### `0x62088790` — `CGMan::Render`
- **大小**: 131 B
- **摘要**: 持锁，已 Init 且有顶点缓冲时，先 `sub_6208D700`（准备/设渲染状态）再 `sub_6208DA00`（实际提交绘制）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x62088A00` — `CGMan::PtCanClick`
- **大小**: 269 B
- **摘要**: 命中测试：持锁遍历对象树，跳过 `+0x08 & 1`（隐藏）的对象，调其 `vt+28` 的 HitTest(PT)，返回 `0`=未命中/`1`=落在空隙/`3`=命中，命中时返回对象的 `+0x04` 句柄。
- **证据**: `[ASM-VERIFIED]`（`and al,1` 过滤、`vt+28` 调用、`v6-1` / `==2` 的三态判断）
- **置信度**: high

### `0x62088B30` — `CGMan::OpenGObj`
- **大小**: 275 B
- **摘要**: 按路径打开图形对象：`LoadToCMem(path)` 读文件 → `OpenGObjFromCMem` 实例化。失败时经 vtable[0] 记错误码（`0x410D0201|0x1000000`、`0x410D0201`、`0x7200...`）。
- **证据**: `[ASM-VERIFIED]`（`LoadToCMem` import、`vtbl[0]` 错误回调 `call [eax]`）
- **置信度**: high

### `0x62088C50` — `CGMan::OpenGObjFromCMem`
- **大小**: 561 B
- **摘要**: 从内存块实例化：按首 4 字节魔数分派（`'TAN '`/`'T32 '`/`'TBM '`/`'PRM '`/`'RAT '`/`'4444'`/`'1555'`），各 new 对应尺寸的对象并调其 Load；魔数不认识则报 `0x410D0202` 返回 0。
- **证据**: `[ASM-VERIFIED]`（与 `0x620870B0` 同一套魔数表，但**多一个 `'RAT '` 分支的独立尺寸 0xB0**）
- **置信度**: high

### `0x62088E90` — `CGMan::CopyGObj`
- **大小**: 177 B
- **摘要**: 复制对象：`sub_6208F1C0(句柄)` 解出对象 → `vt+48` 克隆 → `SetGObjToList` 入树 → `vt+24` 应用显示参数 → 返回新句柄。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x62088F50` — `CGMan::CloseGObj`
- **大小**: 193 B
- **摘要**: 关闭对象：`sub_6208BB80` 定位树节点 → `sub_6208BC20` 判可用 → `sub_6208B100` 从树中 erase → `vt+4` 释放对象（引用计数 -1）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x62089020` — `CGMan::Show`
- **大小**: 141 B
- **摘要**: `obj = sub_6208F1C0(句柄)`；非空则 `vt+24(obj, a3)` 设可见性，返回 1。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x620890B0` — `CGMan::IsShow`
- **大小**: 136 B
- **摘要**: `return (obj->flags & 1) == 0;` —— 位 0 是**隐藏**位（与 `PtCanClick` 的过滤一致，交叉验证成立）。
- **证据**: `[ASM-VERIFIED]`（`and eax,1` / `setz`）
- **置信度**: high

### `0x62089140` — `CGMan::SetClickMode`
- **大小**: 142 B
- **摘要**: 按 `a3` 设/清 `+0x08` 的 bit8(0x100)，按 `a4` 设/清 bit11(0x800)；即"是否可点/是否穿透"两个开关。
- **证据**: `[ASM-VERIFIED]`（`or/and BYTE1([v4+8]), 1 then 8`）
- **置信度**: high

### `0x620891D0` — `CGMan::Move`
- **大小**: 277 B
- **摘要**: 移动对象：先在树中 erase 节点（按旧坐标排序）→ `vt+16(obj, x, y, a5)` 改坐标 → 再重新 insert（**因为树是按坐标/优先级排序的，改坐标必须重排**）。
- **证据**: `[ASM-VERIFIED]`（`sub_6208BC80`/`sub_6208B590` erase → `vt+16` → `sub_6208AEA0` insert）
- **置信度**: high
- **移植要点**: CGMan 的对象树是**按 (优先级/坐标) 排序的红黑树**，任何影响排序的字段修改都必须 erase+insert 成对操作，否则迭代顺序会错。

### `0x620892F0` — `CGMan::SetPriority`
- **大小**: 264 B
- **摘要**: 改绘制优先级：同样 erase → 写 `obj[3]`(=+0x0C) = a3 → insert。证明排序键就是 `+0x0C` 的优先级。
- **证据**: `[ASM-VERIFIED]`（`a2[3] = a3` 后重新 insert）
- **置信度**: high
- **移植要点**: **`+0x0C` 是绘制优先级/排序键**，与 `GetPriority` 读同一字段，自洽。

### `0x62089400` — `CGMan::GetPriority`
- **大小**: 131 B
- **摘要**: `return obj->[+0x0C];`（与 SetPriority 的写点一致）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x62089490` — `CGMan::EnableTransform`
- **大小**: 123 B
- **摘要**: 按 `a3` 清/置 `+0x08` 的 bit2(0x4)，再 `sub_6208EEE0(obj)` 重算变换矩阵缓存。
- **证据**: `[ASM-VERIFIED]`（`and ~4` / `or 4`）
- **置信度**: high

### `0x62089510` — `CGMan::SetScale`
- **大小**: 126 B
- **摘要**: 转调 `obj->vt+88(sx, sy, a5, pivot*, quat*)`。
- **证据**: `[ASM-VERIFIED]`（`call [eax+58h]`）
- **置信度**: high

### `0x62089590` — `CGMan::SetRotate`
- **大小**: 116 B
- **摘要**: 转调 `obj->vt+92(quat*, a4, pivot*)`。
- **证据**: `[ASM-VERIFIED]`（`call [eax+5Ch]`）
- **置信度**: high

### `0x62089610` — `CGMan::SetTransform`
- **大小**: 88 B
- **摘要**: **静态方法**：持 `ms_cs` 锁后调 `sub_6208ED60(matrix)` 设置全局世界矩阵（供随后所有对象复用）。
- **证据**: `[ASM-VERIFIED]`（`__cdecl` 无 this；`EnterCriticalSection(&ms_cs)` 是全局符号 `?ms_cs@CGMan@@1U...`）
- **置信度**: high

## 批次小结

- 已确认 33 / 存疑 7（存疑：`0x620876D0` 的 26/29 格式枚举、`0x62086D20`/`0x62087B30` 两个 452B 全局块的用途、`0x62088310` 与 3 个 CRITICAL_SECTION 之外的细节）
- **本批是纯业务吗**：**不是，有 7 个 STL 库残留（规则有漏，必须上报）**

  ### ⚠ 漏网的库代码：`std::_Tree`（红黑树）共 7 个 EA
  | EA | 函数 | 判据 |
  |---|---|---|
  | `0x62086940` | `_Tree::insert` + 红黑重平衡 | `dword_621230A4` / `621230AC` 哨兵 |
  | `0x62086BB0` | `_Tree` 节点分配 (0x24B) | 同上 |
  | `0x62086BD0` | 迭代器 ++ | `621230AC` |
  | `0x62086C20` | 迭代器 -- | `621230A4` / `621230AC` |
  | `0x62086C80` | 值拷贝蹦床 0x54 | 模板实例 |
  | `0x62086CA0` | 值拷贝蹦床 0x14 | 模板实例 |
  | `0x62086CC0` | 节点释放 | 模板实例 |

  **规则漏在哪**：题面给的是哨兵 `0x62123194/9C/4C/F0/F8` + `0x621230F0`。但本 DLL 里还有**第二套 STL 全局**：
  - `dword_621230A0`（`std::_Tree` 实例计数）
  - `dword_621230A4`（`_Nil` 节点指针）
  - `dword_621230A8`（`_Lockit` 计数）
  - `dword_621230AC`（`_Tree` 共享 `_Myhead`）
  全部在 `sub_620843C0`（`CGMan::CGMan` 调用的那个）里用 `std::_Lockit` 保护着初始化。
  **建议**：把 `0x621230A0/A4/A8/AC` 补进 STL 哨兵表，并额外用「`call ??0_Lockit@std@@QAE@XZ` + `call sub_6209E7B0(0x64)`」这条特征再扫一遍，可再剔掉一批。
  除这 7 个之外，B009 其余 33 个是**真业务**（CGMan 导出 API + CGTexObj 资源类）。也已逐条排除题面另两条库判据：无 `call sub_620E426A`/`jmp off_6211EAxx`（D3DX8 PSGP），无 `"Bogus message code"`/`"invalid block type"`（libjpeg/zlib）。

- 关键线索：
  1. **CGMan 只有一个全局锁 `?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A`**，所有 20 个导出 API 全部 `Enter/Leave` 成对包裹，无一例外 → 移植时用一把 `std::mutex` 即可，**不要**改成 per-object 锁。
  2. **对象池是 `std::_Tree`（按 `+0x0C` 优先级排序的红黑树）**，`Move`/`SetPriority` 都必须 erase→改→insert。这是移植时最容易漏的语义。
  3. **纹理资源文件头是 4 字节 ASCII 魔数**：`'TAN '`(DCh) `'T32 '`(C4h) `'TBM '`(A4h) `'PRM '`(90h) `'RAT '`(B0h) `'4444'` `'1555'`(C4h)。`0x620870B0` 与 `0x62088C50` 两处各有一份分派表，**后者多 `'RAT '`**，可实现为同一张表。
  4. **文字渲染是 GDI 字形点阵路线**（`GetGlyphOutlineA` + 内存 DC + `SetRect` → 上传纹理），不是 ID3DXFont。对应题面「CDShow 文字排版」的另一半。
  5. **16 位纹理格式回退链**：backbuffer 是 D3DFMT_A8R8G8B8(21)/X8R8G8B8(22) → 直通；否则试 D3DFMT_A4R4G4B4(26) → 再试 29。结果缓存 `dword_621230B4`。
  6. `Init` 顶点缓冲参数：`FVF=8`、`stride=452`、容量 `a4 * dword_621230E0`；对象池每批 452 字节。

- 需要主程跟进：
  - **上一批任务说明里没提到 `0x621230A0/A4/A8/AC` 这组 STL 全局** —— 建议补进剔除规则并重跑 Iks2DGrp，预计还能再剔几十个 `_Tree` 实例。
  - `0x620876D0` 里的 `29` 到底对应哪个 D3DFORMAT 未坐实（21/22 已证），需查 D3D8 头文件确认。
  - `dword_62123098`、`dword_621230B0` 各被一次 452B 静态初始化写入，但全文件无读取点 —— 疑为静态初始化表遗留或由其他 DLL 读取（跨 DLL 全局），需在 `Iks2DGrp` 之外确认。
  - `CGMan::Init` 的 `FVF=8` 与 `stride=452` 组合可疑（452 字节的顶点过大），需结合 `sub_6208DA00` 的绘制路径确认到底是顶点缓冲还是索引/实例数据。
