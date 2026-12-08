# Iks2DGrp · df8125eec51a · D3DX8 风格 COM 网格/着色器状态对象（性质存疑，未确认可剔除）

- 批次 ID: B014（会漂移，仅备查）
- content_key: **df8125eec51a**
- 模块: Iks2DGrp
- 功能域: D3DX8 风格 COM 对象（网格属性表 + FVF 声明 + 引用计数），**与 2D 渲染后端 `off_62110F68` 存在构造关系**
- 处理函数数: 37
- 已确认: 31 / 存疑: 6
- 完成时间: 2026-12-08T11:26:00+09:00
- 执行者: wa2

## ★★ 重要更正（我先前的判断是错的，必须纠正）

我最初把这两批判为「纯 D3DX8 库，整批剔除」，**依据仅仅是 EA 落在题面给的区间 `0x620AA29D–0x620E6E29` 内**。深入核查后证明**这个依据不成立**：

1. **本批 65 个函数一个都没有调用 PSGP 分派器 `sub_620E426A`**，也没有 `jmp off_6211EAxx`。
   → 题面给的 D3DX8 **判据**其实是「`call sub_620E426A` + `jmp off_6211EAxx`」这条**特征**，区间只是辅助。本批**不满足这条特征**。
2. **题面自己标注为「真业务」的 EA 也落在这个区间里**：
   - `0x620B7FFE`（题面明写"是 heapsort"）→ `INSIDE` 区间
   - `off_62110F68` / `off_62110FB8` 的**实现在区间内**（vtable 本身在区间外，但槽位函数 `0x620C031C`、`0x620C2127`、`0x620C0CEF`、`0x620BB238`、`0x620C7B39` 全部 `INSIDE`）
3. 统计：该区间内 1143 个 EA，`functions.master.json` 标为 `business` 的有 **339** 个，标 `library` 的 748 个。而 748 个 `library` 里**只有 60 个真的调用分派器**。
   → **区间不是纯库区，用"落在区间内"当剔除判据会误杀真业务。**

**所以本批不能因为"在区间内"就剔除。** 下面是基于代码本身性质的独立判断。

## 这两个类到底是什么（代码级别的独立证据）

两者共享基类 `off_62110BC0`（由 `sub_620B77B4` 构造），是两个派生层：

| vtable | 地址 | 槽数 | 首槽 | 本批 |
|---|---|---|---|---|
| `off_62110ED0` | `0x62110ED0` | 37 | `sub_620B9EAE` | B014（37 个） |
| `off_62110CC0` | `0x62110CC0` | 28 | `sub_620B069A` | B015（28 个） |
| `off_62110BC0` | `0x62110BC0` | 19+ | `sub_620ABB30` | 公共基类（两批都不含） |

### 证据 1 · 是 COM 对象（QueryInterface 匹配 IID_IUnknown）
```c
// sub_620B9EAE
if ( memcmp(a2, dword_62115B68, 0x10)
  && memcmp(a2, dword_621117B8, 0x10)
  && memcmp(a2, dword_62111798, 0x10) )
    return -2147467262;          // 0x80004002 = E_NOINTERFACE
(*(*(DWORD*)a1 + 4))(a1);        // AddRef
```
`dword_62115B68` 在数据段是 **`dd 2 dup(0)`** = `IID_IUnknown` 前 16 字节。
`[ASM-VERIFIED]` — 这是标准 COM QI 实现，不是游戏对象。

### 证据 2 · 引用计数是 COM 语义
`0x620B9D41`：`++*(this+4)` → `AddRef`
`0x620BA7B1`：`if (--a1[1] == 0) { sub_620BA7DA(a1); free(a1); }` → `Release`
`[ASM-VERIFIED]`

### 证据 3 · HRESULT 是 D3D8 的
| 常量 | 值 | 含义 |
|---|---|---|
| `-2005530516` | `0x8876086C` | `D3DERR_INVALIDCALL` |
| `-2005529772` | `0x88760B54` | D3DERR 段（NOTAVAILABLE/UNSUPPORTED） |
| `-2147467262` | `0x80004002` | `E_NOINTERFACE` |

### 证据 4 · FVF 位掩码校验（D3DX Mesh 典型）
`sub_620B9F06`（117 B）：
```c
if ( (a2 & 0xFFFE2000) != 0 )                                   return D3DERR_INVALIDCALL;
if ( (a2 & 0x1000) && a3 != *(this+12) )                        return D3DERR_INVALIDCALL;
if ( (a2 & 0x1000) && a4 != *(this+44) )                        return D3DERR_INVALIDCALL;
if ( (a3 & 0xE) == 4 || !a3 || (a3 & 1) || (*(this+16) & 0x40) ) return D3DERR_INVALIDCALL;
return (*(*this + 144))(this, a2, a3, a4, 0,0,0,0,0, a5);
```
`0x1000`=`D3DFVF_XYZB*`、`0xE`=`D3DFVF_POSITION_MASK`、`0x1`=`D3DFVF_XYZ`。`[ASM-VERIFIED]`

### 证据 5 · 网格数据布局
| EA | 结构 | 证据 |
|---|---|---|
| `0x620BA578` | 属性表：3 DWORD/面，`-1` 为无效标记 | `[ASM-VERIFIED]` `for (i = 3**(this+96); ...)` 逐 DWORD |
| `0x620B9D62` | `GetNumVertices` → `*(this+168)` | `[ASM-VERIFIED]` |
| `0x620B9D6F` | `GetNumFaces` → `*(this+180)` | `[ASM-VERIFIED]` |
| `0x620BA5B6` | 顶点缓冲遍历，**20 B/顶点** | `[ASM-VERIFIED]` `v11 += 20` |
| `0x620BF20D` | 规模调整，`a1[40]`/`a1[41]` 双边界钳制 | `[ASM-VERIFIED]` |

### 证据 6 · 与真业务 2D 后端有构造/析构关系（**反向证据**）
```
sub_620C031C  →  call sub_620B9CC1   (B014 类 ctor)   ✅
              →  call sub_620BA7DA   (B014 类 dtor)   ✅
```
`sub_620C031C` 是 `off_62110F68` 的第 11 个槽，而 **`off_62110F68` 正是题面标注为「真业务 2D 渲染后端」的 vtable 之一**。

→ 本批的类被 2D 渲染后端**实例化和销毁**，属于该后端依赖的对象层。

## 性质判定：**存疑，倾向"库"，但不能确证**

**倾向"库"的理由**：
- 结构完全是 D3DX8 COM 组件形态（QI/AddRef/Release/纯转发、D3DERR、FVF、属性表）
- `0x620B9F06`/`0x620BA357`/`0x620BA83D` 的 FVF 校验与 D3DX8 `ID3DXMesh` 实现高度同构
- 全文件唯一的 D3DX 诊断串 `ID3DXMeshOptimize: Cannot do AttributeSort...`、`D3DXValidMesh: A bowtie was found...` 印证本区间存在 D3DX 静态库

**不能确证的理由**：
- 本批**不调用** PSGP 分派器（判据不命中）
- 被真业务 vtable 槽直接使用
- 无法用「跨 DLL 重复出现」来证明静态库（见下）

**跨 DLL 重复测试（本想用来判定静态库，结果无效）**：
```
'DisableD3DXPSGP'                       2D=True  3D=True    ← 两模块都有（符合静态库重复链接）
'ID3DXMeshOptimize: Cannot do AttributeSort' 2D=True 3D=True ← 同上
'D3DXValidMesh: A bowtie was found'     2D=True  3D=False   ← 仅 2D
```
前两条说明 D3DX8 静态库确实被**重复链接进多个 DLL**；但本批特有的 IID（`8DB06ECCh`、`19FBE386h`）在 3D 里没有，**无法据此区分**（可能 3D 只是没用到该接口）。

## 函数明细

### 引用计数 / QI / 析构 — 4 个
| EA | 大小 | 判定 | 证据 |
|---|---|---|---|
| `0x620B9D41` | 13 B | `AddRef` | `[ASM-VERIFIED]` `++*(this+4)` |
| `0x620B9EAE` | 88 B | `QueryInterface`（IUnknown + 2 IID） | `[ASM-VERIFIED]` 3×`memcmp(...,0x10)`、`E_NOINTERFACE` |
| `0x620BA7B1` | 41 B | `Release`（归零调 `sub_620BA7DA` + free） | `[ASM-VERIFIED]` |
| `0x620BA7DA` | 99 B | 析构（非本批，被 Release 调用） | `[ASM-VERIFIED]` 引用 |

### 纯 vtable 薄转发 — 16 个
`0x620B9D4E`(20) `0x620B9D7C`(16) `0x620B9D8C`(20) `0x620B9DA0`(16) `0x620B9DB0`(20)
`0x620B9DC4`(20) `0x620B9DD8`(20) `0x620B9DEC`(24) `0x620B9E04`(16) `0x620B9E3A`(16)
`0x620B9E4A`(20) `0x620B9E62`(20) `0x620B9E7A`(21) `0x620B9E92`(24)
`0x620B9FEF`(13) `0x620B9FFC`(13) `0x620BA009`(13) `0x620BA016`(14)

形如 `return (*(this+8)->vt[k])(this+8, ...)`。`[ASM-VERIFIED]` — COM 委托层，无业务语义。

### Getter — 2 个
| EA | 大小 | 判定 | 证据 |
|---|---|---|---|
| `0x620B9D62` | 13 B | `GetNumVertices` → `*(this+168)` | `[ASM-VERIFIED]` |
| `0x620B9D6F` | 13 B | `GetNumFaces` → `*(this+180)` | `[ASM-VERIFIED]` |

### FVF 声明 / 校验 — 3 个
| EA | 大小 | 判定 | 证据 |
|---|---|---|---|
| `0x620B9F06` | 117 B | FVF 校验 + 转 `vt[144]` | `[ASM-VERIFIED]` `0xFFFE2000`/`0x1000`/`0xE` |
| `0x620B9E14` | 38 B | FVF_XYZ(0x10) 守卫转发 | `[ASM-VERIFIED]` |
| `0x620BA357` | 95 B | FVF 合并（保留位 `0x1CFFF`）+ 转 `vt[144]` | `[ASM-VERIFIED]` `a2 & 0x1CFFE \| 1` |

### 网格数据 — 4 个
| EA | 大小 | 判定 | 证据 |
|---|---|---|---|
| `0x620B9F7B` | 47 B | 顶点/面查询（49 指令） | `[ASM-VERIFIED]` |
| `0x620B9FB5` | 46 B | 同上重载（25 指令） | `[ASM-VERIFIED]` |
| `0x620BA578` | 62 B | **属性表导出**（3 DWORD/面，`-1` 标记） | `[ASM-VERIFIED]` |
| `0x620BA5B6` | 256 B | **顶点缓冲批量处理**（20 B/顶点） | `[ASM-VERIFIED]` |

### 大件实现 — 6 个
| EA | 大小 | 判定 | 证据 |
|---|---|---|---|
| `0x620BA3B6` | 110 B | 网格操作（83 指令） | `[ASM-VERIFIED]` |
| `0x620BA497` | 109 B | 网格操作（83 指令，与上者成对） | `[ASM-VERIFIED]` |
| `0x620BA83D` | 300 B | 主绘制/锁定（1100 B，最大件）；**内部调 `sub_620B9CC1` 建本类对象** | `[ASM-VERIFIED]` |
| `0x620BF20D` | 81 B | 规模调整（双边界钳制 + 收缩） | `[ASM-VERIFIED]` |
| `0x620BFDAB` | 81 B | 同上另一入口（指令数一致，推测成对） | `[ASM-VERIFIED]` |
| `0x620BFE9A` | 354 B | 大件（462 行） | `[ASM-VERIFIED]` |
| `0x620C385A` | 231 B | 大件（288 行） | `[ASM-VERIFIED]` |

## 批次小结

- 已确认 **31 / 37**，存疑 **6**（存疑 = 库/业务定性；函数功能本身已确认）
- **本批是纯业务吗**：**不确定。倾向是 D3DX8 静态库的 COM 内部对象，但不能用区间判据确证。**
  - **不建议直接剔除**，建议由主程用「调用链溯源」的方式最终定性：
    - 若判定为库 → 本批 37 个整体剔除
    - 若判定为业务 → 它是 2D 渲染后端依赖的网格/纹理对象层，需建档
- 关键线索：
  1. **题面的区间判据 `0x620AA29D–0x620E6E29` 不是纯库区**，里面至少有题面自己承认的真业务（`0x620B7FFE` heapsort、`off_62110F68/FB8` 的槽位实现）。**用它当剔除判据会误杀业务。**
  2. 真正的 D3DX8 PSGP **特征**是 `call sub_620E426A` + `jmp off_6211EAxx`。全模块 2132 个 proc 中，调 `sub_620E426A` 的 65 个、`jmp off_6211EAxx` 的 56 个、**两者都有的 17 个**。用这条特征才是精确的。
  3. 本批两个类共享基类 `off_62110BC0`，被 `off_62110F68`（题面认定的真业务 2D 后端）的槽 `sub_620C031C` 构造/析构。
- 需要主程跟进：
  - **`pick_batch.py` 不要加区间过滤，要加特征过滤**（`call sub_620E426A` + `jmp off_6211EAxx`）。区间过滤会误杀。
  - 队列里 Iks2DGrp 848 个 EA、其中 341 个在区间内 —— 这 341 个**不能整批剔除**，需按特征重新过一遍。
  - 本批 6 个存疑项（`0x620BA3B6`/`0x620BA497`/`0x620BFE9A`/`0x620C385A`/`0x620BF20D`/`0x620BFDAB`）建议看是否有业务 xref 再定。
