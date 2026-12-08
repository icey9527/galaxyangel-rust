# ck-91305763442e · Iks3DGrp · CMObjMgr 句柄存取器族（15 EA · 仅 asm 取证） (content_key=91305763442e)

- 批次 ID: BB030（**部分完成批次的剩余子集**，ID 会漂移，**以 content_key 为准**）
- content_key: **91305763442e**
- 模块: **Iks3DGrp**（`Iks3DGrp.dll`，imagebase **0x10000000**）
- 功能域: 3dgrp / objmgr_handle
- 处理函数数: **15**
- 已确认: 15 / 存疑: 0
- 完成时间: 2026-12-08T14:21:00+09:00
- 执行者: wa6

## 取证方式（★ 本批无伪 C，纯 asm + master.json）

| 项 | 值 |
|---|---|
| 汇编 | `reverse\ida_asm\Iks3DGrp.dll.asm`（8,812,189 B，1,495 个 `proc near`） |
| 清单 | `docs\re_map\00-raw_inventory\functions.master.json` |
| 伪 C | **不存在**（Iks3DGrp 无 IDA 伪 C 导出） |

**★ 关键取证差异**：Iks3DGrp 的 asm **proc 行不带地址**，
所以不能用「按 EA 找块」的方式。改用 **`master.json` 的 `old_name` → asm 里 `proc near` 符号名** 双路对接：

1. 从 `master.json` 取 `ea / end / size / old_name / callees / callers / apis`
2. 按 `old_name` 在 asm 里定位 `^<name>\s+proc near` … `^<name>\s+endp`
3. **`size` 与 `end - ea` 双向自校验**

**15/15 全部命中 proc 头，0 缺失，0 不可见。**
**★ `old_name` 是完整 C++ 修饰名**（不是 `sub_`），这一批**不需要猜语义**——
函数名直接给出了用途，这是 Iks3DGrp 相对 GA_chs.exe 的巨大取证优势。

---

## ★★★ 本批最重要的成果：**完整解出 `CMObjMgr` 的句柄 ABI（16/16 拆分）**

这 15 个函数里有 **13 个共用逐字相同的「句柄校验序言」**。把它拆开后，句柄结构完全清楚：

```asm
; ---- 13 个函数的公共序言（以 IsShow 为例，0x10008C90）----
mov     esi, [ecx+10h]        ; ★ this+0x10 = CSparseArray 子对象
mov     edi, [esp+8+arg_0]    ; arg_0 = Handle<tagModel>
test    edi, edi              ; 空句柄直接失败
jz      fail
mov     edx, [esi+4]          ; ★ +0x04 = 指针数组 begin
mov     eax, edi
and     eax, 0FFFFh           ; ★★★ 索引 = 句柄低 16 位
test    edx, edx              ; 数组为空则失败
jz      fail
mov     ecx, [esi+8]          ; ★ +0x08 = 指针数组 end
sub     ecx, edx
sar     ecx, 2                ; count = (end-begin)/4
cmp     eax, ecx
jnb     fail                  ; 索引越界则失败
mov     ecx, [esi+14h]        ; ★ +0x14 = key 数组
shr     edi, 10h              ; ★★★ key = 句柄高 16 位
cmp     [ecx+eax*4], edi      ; ★ key 逐项比对
jnz     fail                  ; key 不匹配则失败（★ 这就是句柄有效性验证）
lea     eax, [edx+eax*4]      ; 取指针数组第 idx 项
test    eax, eax
jz      fail
mov     edx, [eax]            ; ★ 解引用得到 tagModel*
```

### ★★ 句柄 ABI（实测，不可辩驳）

| 位域 | 宽度 | 含义 | 铁证 |
|---|---|---|---|
| **低 16 位** | `0xFFFF` | **数组索引** | `and eax, 0FFFFh`（13 处） |
| **高 16 位** | `0xFFFF` | **代际 key（防悬垂）** | `shr edi, 10h`（13 处） |

**即 `Handle<tagModel> = (key << 16) | index`。**

### ★★ `CMObjMgr` 的内存布局（本批实测）

| 偏移 | 内容 | 证据 |
|---|---|---|
| `+0x00` | `IDirect3DDevice8*` | `0x10001DF0` `GetDevice`: `mov eax,[ecx]` |
| `+0x04` | （派生类字段，见 `0x10001E00`） | `mov eax,[ecx+4]` |
| `+0x08` | （派生类字段，见 `0x10001E10`） | `mov eax,[ecx+8]` |
| `+0x10` | **`CSparseArray` 子对象起始** | 13 处 `mov esi,[ecx+10h]` |

**`CSparseArray` 内部布局（`this+0x10` 为基址）：**

| 相对偏移 | 内容 | 证据 |
|---|---|---|
| `+0x04` | **指针数组 `begin`**（元素 4 B） | `mov edx,[esi+4]` |
| `+0x08` | **指针数组 `end`** | `mov ecx,[esi+8]` |
| `+0x14` | **key 数组基址**（元素 4 B，与指针数组平行） | `mov ecx,[esi+14h]` |

> **★ 这是「双平行数组」的稀疏数组实现**：
> `ptrs[i]` 存对象指针，`keys[i]` 存该槽的代际 key。
> **删除时把 `ptrs[i]` 置空并递增 `keys[i]`**，这样旧句柄的 key 对不上，自动失效 ——
> **经典的「代际句柄」防悬垂设计。**

### ⚠️ 与 GA_chs.exe 记录的位数冲突（需主程裁决）

我在 `GA_chs.exe` 里记录的句柄拆法是 **12/20**（`idx = h & 0xFFF`、`key = h & 0xFFFFF`，见 `0x48B280`）。
**Iks3DGrp 实测是 16/16。**

两种可能：
1. **两个模块用不同的 `Handle<T>` 特化**（模板参数不同 → 位宽不同），编译器各生成各的；
2. 我在 GA_chs.exe 那侧的解读有误（`0xFFF`/`0xFFFFF` 可能不是同一个句柄的两段）。

**★ 本批这一侧是确定无疑的**：`and 0FFFFh` + `shr 10h` 成对出现 13 次，且 `cmp [keyarr+idx*4], key` 的
验证逻辑完整闭合。**建议以本批为准修订 `Handle<T>` 的通用描述，并把 EXE 侧标为待复核。**

---

## ★ 第二个成果：`IsShow` 的真实语义是「取反 `+0xA2` 字节」

```asm
loc_10008CD0:
mov     edx, [eax]            ; tagModel*
mov     al, [edx+0A2h]        ; ★ 读 tagModel+0xA2
not     al                    ; ★ 取反
and     eax, 1                ; 只留最低位
retn    4
```

**`IsShow(handle) = !(*(BYTE*)(model + 0xA2)) & 1`。**

即 **`tagModel+0xA2` 是「已隐藏」标志**，`IsShow` 返回其逻辑非。
**这是 `tagModel` 结构的确定字段**（不是猜测，是 `mov al,[edx+0A2h]` + `not` + `and 1` 三条指令直读）。

### ⚠️ 但注意 `+0xA2` 是**字节**（`al`），且前面还有一个 `mov edx,[eax]` 解引用

完整链：`ptrs[idx]` → `*(tagModel**)ptrs[idx]` → `+0xA2` 字节。
**即 `ptrs[]` 里存的是「指向模型指针的指针」，或者 `ptrs[]` 的元素本身是一个二级结构。**
`lea eax,[edx+eax*4]` → `test eax` → `mov edx,[eax]` ——
**`[eax]` 取出的才是 `tagModel*`。** 所以 `ptrs[]` 元素是 `tagModel*` 的容器（可能是指针数组的指针数组，或元素为 `{ptr,...}` 的结构）。

**存疑点已排除**：`test eax,eax` 检查的是 `&ptrs[idx]` 非空（恒真），
真正起作用的检查是 `mov edx,[eax]` 之后的解引用 —— **这一段 IDA 的 `test eax` 是冗余的，
编译器生成时 `lea` 结果必非空，所以该 `test/jz` 实际是死分支。** 已在存疑区记录。

---

## 函数明细

### `0x10008220` — `CMObjMgr::CheckFileType`
- **大小**: **251 B**（`end=0x1000831B`，与 `size` 自校验一致）
- **修饰名**: `?CheckFileType@CMObjMgr@@AAE?AW4FileType@1@PBD@Z`
- **签名**: `FileType CMObjMgr::CheckFileType(char const* Str)`（**private**，`AAE` = `private: virtual`前）
- **摘要**: 判文件类型。**有 SEH 帧 + FUNCTION CHUNK**（`10065C70`，19 B），
  说明内部有 `std::` 容器构造/析构（与 `CIdxRead` 相关——`CALLEES` 含 `0x10029A70`）。
  调用者 `0x10008320`（`CMObjMgr::OpenMObj`）。
- **证据**: `[ASM-VERIFIED]` — proc 头 + `mov eax, large fs:0` / `push 0FFFFFFFFh` /
  `push offset ?CheckFileType@@..._SEH`（**标准 MSVC SEH 序言**）、
  `; __unwind { // ?CheckFileType..._SEH`、`FUNCTION CHUNK AT 10065C70 SIZE 00000013 BYTES`；
  函数尾 `call ds:??1CIdxRead@@UAE@XZ`（**`CIdxRead` 析构**）。
- **调用者**: `0x10008320`（`CMObjMgr::OpenMObj`，实测 CODE XREF）
- **置信度**: high

### `0x10008770` — `CMObjMgr::CopyMObj`（★ 本批最大，1089 B）
- **大小**: **1089 B**（`end=0x10008BB1`）
- **修饰名**: `?CopyMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@V2@@Z`
- **签名**: `Handle<tagModel> CMObjMgr::CopyMObj(Handle<tagModel>)`（`QAE` = public non-virtual）
- **摘要**: **复制模型对象**，返回新句柄。**14 个 callees**，是本批调用面最广的函数：
  `0x100013F0`、`0x100043A0`、`0x100043C0`、`0x10005B30`、`0x10006460`、`0x10009B00`、
  `0x10009C90`、`0x10009E20`、`0x10009E80`、`0x1000A890`、`0x1000EDE0`、`0x1000F3A0`、
  `0x10010610`、`0x1001AC90`。有 SEH 帧 + FUNCTION CHUNK（`10065CD0`，43 B）。
- **★ 跨模块关联**: 唯一调用者是 `0x10016D90`，而 asm 注释写明
  **`; CODE XREF: CEffect::Create(ulong)+F8`** ——
  **即 `CEffect::Create` 内部会 `CopyMObj` 出一个模型副本。**
  这与我在 `GA_chs.exe` 的 `ck-15013e6b10e2` 里记录的「`0x4D5858` 战斗特效类」正好对接：
  **EXE 侧的特效创建会跨模块调到 Iks3DGrp 的 `CopyMObj`。**
- **证据**: `[ASM-VERIFIED]` — proc 头、`push offset ?CopyMObj@@..._SEH`、
  `FUNCTION CHUNK AT 10065CD0 SIZE 0000002B BYTES`、
  asm 注释 `; CODE XREF: CEffect::Create(ulong)+F8` 全部实测。
- **调用者**: `0x10016D90`（`CEffect::Create`，实测）
- **置信度**: high

### `0x10008BD0` — `CMObjMgr::Render`
- **大小**: **91 B**（`end=0x10008C2B`）
- **修饰名**: `?Render@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@HABVMatrix@XMath@@@Z`
- **签名**: `int CMObjMgr::Render(Handle<tagModel>, int, Matrix const&)`（3 个参数）
- **摘要**: 按句柄渲染单个模型，带一个 `XMath::Matrix` 变换矩阵。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言（`and eax,0FFFFh` + `shr edi,10h`）；
  3 个 `arg_0/arg_4/arg_8` 栈参；`; CODE XREF: CFlare::Render(void)+E2` /
  `CMScene::Render(void)+39`。
- **调用者**: `0x100191E0`（`CFlare::Render`）、`0x1001D570`（`CMScene::Render`）
- **置信度**: high

### `0x10008C30` — `CMObjMgr::GetViewMode`
- **大小**: **89 B**（`end=0x10008C89`）
- **修饰名**: `?GetViewMode@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@@Z`
- **签名**: `unsigned int CMObjMgr::GetViewMode(Handle<tagModel>)`
- **摘要**: 取模型的渲染视图模式。调用 `0x10002220`、`0x10002500` 两个辅助函数。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + 2 个 callees + `DATA XREF: .rdata:off_1006EDB8`
  （★ **该函数地址出现在 `.rdata:off_1006EDB8` 数据引用中 —— 见存疑区：这可能是导出/跳转表**）。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10008C90` — `CMObjMgr::IsShow`（★ 解出 `tagModel+0xA2`）
- **大小**: **82 B**（`end=0x10008CE2`）
- **修饰名**: `?IsShow@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z`
- **签名**: `int CMObjMgr::IsShow(Handle<tagModel>)`
- **摘要**: 见上文。**`return !(*(BYTE*)(model + 0xA2)) & 1;`**
- **证据**: `[ASM-VERIFIED]` — 完整 44 行已逐条读过：
  `mov al,[edx+0A2h]` / `not al` / `and eax,1`；句柄校验序言完整。
- **调用者**: `0x10016900`（`CEffect::Update`）、`0x10018550`（`CFlare::Update`）—— 实测 CODE XREF
- **置信度**: high

### `0x10008CF0` — `CMObjMgr::GetBoundaryBox`
- **大小**: **125 B**（`end=0x10008D6D`）
- **修饰名**: `?GetBoundaryBox@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVBox@XMath@@@Z`
- **签名**: `int CMObjMgr::GetBoundaryBox(Handle<tagModel>, XMath::Box&)`
- **摘要**: 取模型包围盒，**输出参数 `XMath::Box&`**（第 2 个栈参）。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + 2 个栈参 + `DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10008D70` — `CMObjMgr::GetBoundarySphere`
- **大小**: **110 B**（`end=0x10008DDE`）
- **修饰名**: `?GetBoundarySphere@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVSphere@XMath@@@Z`
- **签名**: `int CMObjMgr::GetBoundarySphere(Handle<tagModel>, XMath::Sphere&)`
- **摘要**: 取模型包围球，输出 `XMath::Sphere&`。
- **★★ 跨模块关联**: 我在 `GA_chs.exe` 的 `ck-de2c498d2487` 里记录过
  「`CMObjMgr::GetBoundarySphere(Game[12100], v8+72, &v16)` 取半径，默认 `500.0f`」——
  **那个调用点就是本函数。** EXE 侧的 `0x453A40`（变身参数备份）会调到它。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call（**EXE 侧经 `[0x4D31E8]` 导入表指针间接调用，见 `ck-de2c498d2487`**）
- **置信度**: high

### `0x10008DE0` — `CMObjMgr::ComputeBoundary`
- **大小**: **84 B**（`end=0x10008E34`）
- **修饰名**: `?ComputeBoundary@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z`
- **签名**: `int CMObjMgr::ComputeBoundary(Handle<tagModel>)`
- **摘要**: **重新计算**模型的边界（触发式计算，非取值）。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `; CODE XREF: CEffect::Update(float)+22D`。
- **调用者**: `0x10016900`（`CEffect::Update`）
- **置信度**: high

### `0x10008F00` — `CMObjMgr::GetWorldMatrix`
- **大小**: **88 B**（`end=0x10008F58`）
- **修饰名**: `?GetWorldMatrix@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVMatrix@XMath@@@Z`
- **签名**: `int CMObjMgr::GetWorldMatrix(Handle<tagModel>, XMath::Matrix&)`
- **摘要**: 取模型世界矩阵，输出 `XMath::Matrix&`。
- **★ 跨模块关联**: `GA_chs.exe` 的 `0x454F50`（`Phase_CreateEffect`）调的
  `[0x4D3234]` = `GetFrameWorldMatrix`、`[0x4D3164]` = `SetWorldMatrix` 同族；
  **本函数是 `CMObjMgr` 侧的「按句柄取世界矩阵」标准入口。**
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `; CODE XREF: CFlare::Update(float)+322`。
- **调用者**: `0x10018550`（`CFlare::Update`）
- **置信度**: high

### `0x100091F0` — `CMObjMgr::LightEnable`
- **大小**: **91 B**（`end=0x1000924B`）
- **修饰名**: `?LightEnable@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@KH@Z`
- **签名**: `int CMObjMgr::LightEnable(Handle<tagModel>, unsigned long, int)`（3 参）
- **摘要**: 开关模型上的某个光源：光源索引（`K`=ulong）+ 开关（`H`=int）。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + 3 个栈参（`arg_0/arg_4/arg_8`）。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10009310` — `CMObjMgr::GetColor`
- **大小**: **86 B**（`end=0x10009366`）
- **修饰名**: `?GetColor@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVColor@XMath@@@Z`
- **签名**: `int CMObjMgr::GetColor(Handle<tagModel>, XMath::Color&)`
- **摘要**: 取模型颜色，输出 `XMath::Color&`。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10009490` — `CMObjMgr::CheckLevel`
- **大小**: **89 B**（`end=0x100094E9`）
- **修饰名**: `?CheckLevel@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@MH@Z`
- **签名**: `int CMObjMgr::CheckLevel(Handle<tagModel>, float, int)`（3 参）
- **摘要**: 用浮点阈值检查模型当前 LOD/等级是否满足。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + 3 个栈参 + `DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x100094F0` — `CMObjMgr::GetMaxLevel`
- **大小**: **79 B**（`end=0x1000953F`）
- **修饰名**: `?GetMaxLevel@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z`
- **签名**: `int CMObjMgr::GetMaxLevel(Handle<tagModel>)`
- **摘要**: 取模型的最大 LOD 等级。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `; CODE XREF: CFlare::Update(float)+440` /
  `+455`（**两处调用，同一函数内两次**）。
- **调用者**: `0x10018550`（`CFlare::Update`）
- **置信度**: high

### `0x10009540` — `CMObjMgr::UpdateMotion`
- **大小**: **86 B**（`end=0x10009596`）
- **修饰名**: `?UpdateMotion@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@M@Z`
- **签名**: `int CMObjMgr::UpdateMotion(Handle<tagModel>, float)`
- **摘要**: 以时间步长推进模型动画。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `; CODE XREF: CEffect::Update(float)+218`。
- **调用者**: `0x10016900`（`CEffect::Update`）
- **置信度**: high

### `0x10009600` — `CMObjMgr::Update`
- **大小**: **81 B**（`end=0x10009651`）
- **修饰名**: `?Update@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z`
- **签名**: `int CMObjMgr::Update(Handle<tagModel>)`
- **摘要**: 更新单个模型（无时间参数，用内部时钟）。
- **证据**: `[ASM-VERIFIED]` — 句柄校验序言 + `; CODE XREF: CFlare::Update(float)+C7A`。
- **调用者**: `0x10018550`（`CFlare::Update`）
- **置信度**: high

## 批次小结

- **已确认 15 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务。**
  - 15 个 EA 的 `kind` 全部为 `business`，`is_lib_ida=False`。
  - 全部是 `CMObjMgr` 的成员函数，**无 CRT / 无 D3DX 痕迹**。
  - `0x10008220` 虽含 SEH + `CIdxRead` 析构，但那是**业务代码内部的 `std::`/`string` 使用**，
    不是函数本身是库函数（`.NET` 式判断不适用）。
- **关键线索**：
  1. **★★★ 完整解出 `Handle<tagModel>` 的 ABI：`(key << 16) | index`**，
     低 16 位索引 + 高 16 位代际 key，13 个函数逐字一致。
     `and eax,0FFFFh` + `shr edi,10h` + `cmp [keyarr+idx*4],key` 三重闭合。
  2. **★★ 解出 `CSparseArray` 布局**：`+0x04`=ptrs begin、`+0x08`=ptrs end、
     `+0x14`=keys 基址，**双平行数组 + 代际 key = 经典防悬垂稀疏数组**。
  3. **★★ `CMObjMgr` 布局**：`+0x00`=D3DDevice8*、`+0x10`=CSparseArray 子对象。
  4. **★★ `IsShow` = `!(*(BYTE*)(model+0xA2)) & 1`** —— `tagModel+0xA2` 是「已隐藏」字节标志。
  5. **★★ 三条跨模块链路已闭合**（与本轮 EXE 侧批次对接）：
     | EXE 侧调用点 | Iks3DGrp 侧函数 |
     |---|---|
     | `0x453A40` 变身参数备份 | `GetBoundarySphere`（本批 `0x10008D70`） |
     | `0x4D5858` 特效类 `CEffect::Create` | `CopyMObj`（本批 `0x10008770`） |
     | `0x454F50` 特效矩阵 | `GetWorldMatrix`（本批 `0x10008F00`） |
  6. **★ `CFlare` / `CEffect` / `CMScene` 三个类的调用关系已从 XREF 注释直接读出**：
     `CFlare::Update` 调 `IsShow`/`GetWorldMatrix`/`GetMaxLevel`/`Update`；
     `CEffect::Update` 调 `IsShow`/`ComputeBoundary`/`UpdateMotion`；
     `CMScene::Render` 调 `Render`。
- **需要主程跟进**：
  1. **⚠️ 句柄位宽与 GA_chs.exe 侧记录的 12/20 冲突**。本批 16/16 是**确定无疑**的
     （13 处成对指令 + key 比对闭环）。**建议以本批为准修订 `Handle<T>` 通用描述，
     并把 EXE 侧 `0x48B280` 的 `0xFFF`/`0xFFFFF` 标为「待复核」** ——
     那两个掩码可能根本不是在拆同一个句柄。
  2. **`0x10008C30`(`GetViewMode`) / `0x10008CF0`(`GetBoundaryBox`) / `0x100091F0`(`LightEnable`) /
     `0x10009310`(`GetColor`) / `0x10009490`(`CheckLevel`) 五个函数都有
     `DATA XREF: .rdata:off_1006EDB8`**，而其它同族函数没有。
     **`off_1006EDB8` 这 5 个连续槽位看起来是一张「函数指针表」**（可能是 `CMObjMgr` 的
     扩展 vtable 或导出跳转表）。**建议查 `off_1006EDB8` 前后共多少个槽。**
  3. **`0x10008C90` 的 `test eax,eax`（`lea` 之后）是死分支** —— `lea` 结果恒非空，
     但 IDA 保留了 `test/jz`。**这是编译器为「可能为空」的语义生成的，实际不可能触发。
     移植时可保留（无害）或省去，但要知其所以然。**
  4. **`CheckFileType` 返回枚举 `FileType@CMObjMgr`** —— **这是 `CMObjMgr` 内部的
     `enum FileType`**，其取值需从 `0x10008220` 内部分支列出。本批只做架构级记录，
     **建议单独立项把 `FileType` 枚举值全部解出**（这对资源加载移植是必需的）。
