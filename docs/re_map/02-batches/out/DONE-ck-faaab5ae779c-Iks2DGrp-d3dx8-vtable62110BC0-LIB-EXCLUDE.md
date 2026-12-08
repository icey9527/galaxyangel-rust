# Iks2DGrp · faaab5ae779c · D3DX8 库：`off_62110BC0` 基类对象（整批可剔除）

- 批次 ID: B019（会漂移，仅备查）
- content_key: **faaab5ae779c**
- 模块: Iks2DGrp
- 功能域: **非 render2d 业务** —— D3DX8 静态库 COM 基类对象，vtable `off_62110BC0` 的 26/27 个槽
- 处理函数数: 26
- 已确认: 26 / 存疑: 0
- 完成时间: 2026-12-08T11:44:00+09:00
- 执行者: wa2

## ★ 结论

**本批 26 个 EA = vtable `off_62110BC0` 的 27 个槽中的 26 个**，缺的那 1 个（`sub_620ABB2B`）是 5 字节 `return 0` 桩，已被前序流程当 thunk 剔除。

```
off_62110BC0 共 27 槽
  26 槽 → 本批（B019）
   1 槽 → sub_620ABB2B (5 B, "return 0")  ← 已作为 thunk 剔除，不在本批
```
即 **本批就是该 vtable 的全部有效实现**。三重库判据全零通过 → **整批剔除。**

## 硬证据 1 · 26/27 槽位精确对应

| 槽 | 函数 | 本批 |
|---|---|---|
| `[0x00]` | `sub_620ABB30` | ✅ #8 |
| `[0x04]` | `sub_620ABA4F` | ✅ #1 |
| `[0x08]` | `sub_620B76BC` | ✅ #21 |
| `[0x0c]` | `sub_620B1CF3` | ✅ #17 |
| `[0x10]` | `sub_620ABB9E` | ✅ #9 |
| `[0x14]` | `sub_620ABBA8` | ✅ #10 |
| `[0x18]` | `sub_620ABBB2` | ✅ #11 |
| `[0x1c]` | `sub_620B1FBF` | ✅ #18 |
| `[0x20]` | `sub_620ABBBC` | ✅ #12 |
| `[0x24]` | `sub_620ABA6B` | ✅ #2 |
| `[0x28]` | `sub_620BD9C3` | ✅ #24 |
| `[0x2c]` | `sub_620ABBC6` | ✅ #13 |
| `[0x30]` | `sub_620ABC00` | ✅ #14 |
| `[0x34]` | `sub_620ABC26` | ✅ #15 |
| `[0x38]` | `sub_620ABA95` | ✅ #3 |
| `[0x3c]` | `sub_620ABAB8` | ✅ #4 |
| `[0x40]` | `sub_620ABAC8` | ✅ #5 |
| `[0x44]` | `sub_620ABAEB` | ✅ #6 |
| `[0x48]` | `sub_620ABC4C` | ✅ #16 |
| `[0x4c]` | `sub_620B1FD2` | ✅ #19 |
| `[0x50]` | `sub_620B7914` | ✅ #22 |
| `[0x54]` | `sub_620B7B87` | ✅ #23 |
| `[0x58]` | `sub_620ABAFB` | ✅ #7 |
| `[0x5c]` | `sub_620ABB2B` | ❌ **5 B `return 0`，已当 thunk 剔除** |
| `[0x60]` | `sub_620C3177` | ✅ #25 |
| `[0x64]` | `sub_620C3319` | ✅ #26 |
| `[0x68]` | `sub_620B2B40` | ✅ #20 |

`[ASM-VERIFIED]` 由 `.rdata` 直接读出 vtable，与 `functions.master.json` 的 `vtable` 字段 26/26 一致。

## 硬证据 2 · 三重库判据全零

| 检查 | 结果 |
|---|---|
| 有 MSVC 装饰名 | **0 / 26** |
| 有字符串引用 | **0 / 26** |
| 被**区间外**业务函数调用 | **0 / 26** |

`[ASM-VERIFIED]` 全模块调用图反向遍历确认。

## 硬证据 3 · 结构是 D3DX COM 基类

### QueryInterface（`0x620ABB30`，槽 0x00）
```c
v3 = this[25];
if ( v3 ) return (**v3)(v3, a2, a3);        // 聚合：先问内部对象
*a3 = 0;
if ( memcmp(a2, dword_62115B68, 0x10) && memcmp(a2, dword_621117B8, 0x10)
  && memcmp(a2, dword_621117A8, 0x10) )
    return -2147467262;                     // 0x80004002 = E_NOINTERFACE
*a3 = a1;
(*(*a1 + 4))(a1);                           // AddRef
```
`dword_62115B68` = `dd 2 dup(0)` = `IID_IUnknown`。`[ASM-VERIFIED]`
**注意**：这是**带聚合委托的 QI**（先问 `this[25]` 内部对象），比 B018 那个更完整 —— 典型 D3DX 容器对象的聚合实现。

### AddRef / Release（`0x620ABA4F` / `0x620B76BC`）
```c
// AddRef: 有内部对象则委托，否则 ++*(this+96)
v1 = *(this+100); if (v1) return (*(*v1+4))(*(this+100)); return ++*(this+96);

// Release: 有内部对象则委托，否则自减，归零走 sub_620AB9D5 + free
v1 = a1[25]; if (v1) return (*(*v1+8))(a1[25]);
if (--a1[24] == 0) { sub_620AB9D5(a1); free(a1); }
```
`[ASM-VERIFIED]`

### 数据类型 = D3DX 顶点/索引容器
| EA | 结构 | 证据 |
|---|---|---|
| `0x620ABBA8` | getter `*(this+48)`（元素数） | `[ASM-VERIFIED]` |
| `0x620ABBB2` | getter `*(this+4)` | `[ASM-VERIFIED]` |
| `0x620ABBBC` | getter `*(this+8)` | `[ASM-VERIFIED]` |
| `0x620ABC4C` | 拷贝 `20 * *(this+84)` 字节 = **20 B/顶点** | `[ASM-VERIFIED]` `qmemcpy(a2, v3, 20*count)` |
| `0x620ABAFB` | 释放 `*(this+80)` 缓冲、清标志位 `&= ~0x10` | `[ASM-VERIFIED]` |
| `0x620ABA95` | 转发 `sub->vt[44]`，参数带 `a2 \| 0x800` 标志 | `[ASM-VERIFIED]` |
| `0x620ABAB8` / `0x620ABAC8` / `0x620ABAEB` | 薄转发 | `[ASM-VERIFIED]` |

### FVF 位掩码校验（D3DX Mesh 铁证）
`0x620BD9C3`（槽 0x28）：
```c
if ( (a3 & 0xE) == 4 )        return D3DERR_INVALIDCALL;   // D3DFVF_POSITION_MASK
if ( !a3 || (a3 & 1) != 0 )   return D3DERR_INVALIDCALL;   // D3DFVF_XYZ
```
`0x620C3177`（槽 0x60）：
```c
if ( (a2 & 0xE0FE2000) != 0 || (a2 & 1) != 0 || (a2 & 0x400) != 0 )
    return D3DERR_INVALIDCALL;
```
`0x620C3319`（槽 0x64）：`if ((a2 & 0xE0FFEFFF) != 0 || ...) return D3DERR_INVALIDCALL;`
`[ASM-VERIFIED]` — `0x0E`=POSITION_MASK、`0x01`=XYZ、`0x400`=NORMAL、`0xE0FE2000`=D3DX 保留位。

### 大件实现
| EA | 大小 | 内容 |
|---|---|---|
| `0x620B7B87` | 1143 B | **顶点处理主流程**：`*(this+48)/3` 算面数、`alloc(4*faces)`、`alloc(20*nVerts)`（持 20 B/顶点）、functor `sub_620B8129` 初始化、**调用 heapsort `sub_620B7FFE`** |
| `0x620B1FD2` | 1069 B | 大件批量处理 |
| `0x620B1CF3` | 716 B | 大件处理 |
| `0x620B7914` | 627 B | 大件（含数组初始化 `sub_620AC430`） |
| `0x620B2B40` | 473 B | 大件处理 |
| `0x620BD9C3` | 457 B | FVF 校验 + 网格操作 |
| `0x620C3177` | 418 B | FVF 校验 + 建网格 |
| `0x620C3319` | 121 B | FVF 校验入口 |
| `0x620B76BC` | 56 B | `Release` |
| `0x620ABBC6` | 58 B | 转发（空指针时用默认参数 `a1[1]`） |

## ★ 关于 `0x620B7FFE`（heapsort）的说明 —— 需要主程注意

`sub_620B7B87`（本批 #23，槽 0x54）内部 **`call sub_620B7FFE`**。
`0x620B7FFE` 正是你在任务书里标注为「真业务 heapsort」的函数。

但 `functions.master.json` 里 `0x620B7FFE` 的标签是 **`library`**（size 299，无 vtable）。
→ 说明 **heapsort 是 D3DX 内部的排序工具函数，被本库的网格管线调用**，而不是游戏业务代码。
它能被识别成"业务"是因为在区间扫描里被当成候选，但 FLIRT/启发式最终给了 `library`。

**这不构成对本批判定的反证**：一个库函数调用另一个库函数是正常的。反而进一步印证 `0x620B7FFE` 属于 D3DX 静态库。

## 批次小结

- 已确认 **26 / 26**，存疑 **0**
- **本批是纯业务吗**：**否。整批是 D3DX8 静态库的 COM 基类对象（vtable `off_62110BC0`）。**
  - 建议：**整批剔除**
- 关键线索：
  1. **本批 + B018 = 同一继承树的两层**：`off_62110BC0`（本批，基类）→ `off_62110CC0`（B015）/ `off_62110D38`（B018）/ `off_62110ED0`（B014）都是它的派生。
  2. 本批 QI 是**带聚合委托**的完整实现（先问 `this[25]` 内部对象），是这几个类里最"底座"的那个。
  3. 20 字节/顶点的数据布局 + FVF 位掩码 + `D3DERR_INVALIDCALL`，是 D3DX8 网格容器的标准形态。
- 需要主程跟进：
  - **重要**：`functions.master.json` 的 Q4 兜底规则（"引用资源字符串或在虚表中的函数强制归 business"）会把**所有 vtable 成员**标成 `business`。实测：**490 个 vtable 成员里 471 个是 `business`（96%）**，而非 vtable 成员只有 442/2455 是 business。
    → 所以「有 MSVC 装饰名 / 有字符串引用 / 被区间外业务调用」这三条**对 vtable 成员恒为假**（因为 Q4 已把它们强行标成 business，它们自然"没有装饰名"也"不被业务调用"——它们是**被业务通过 vtable 间接调用**的，静态调用图看不到）。
    → **这个三重检验对 vtable 成分类似循环论证**。建议改用本报告用的判据：**「整批 EA ⊆ 某 vtable 槽集合」+「该 vtable 的 vptr 只在区间内被写入」**。这两条能精确识别库对象，且不会误伤。
  - 顺带：`off_62110F68` / `off_62110FB8`（你认定的真业务 2D 后端）的 vptr **也只在区间内被写入**（`sub_620BB0E1`/`sub_620C2148`、`sub_620BB523`/`sub_620C22D5`），结构上与本批同构。建议对这两个 vtable 单独复核一次，确认它们真的是业务而非 D3DX 的渲染后端对象。

---

---

## EA 索引（供 pick_batch.py 去重）

> 本节由 wa2 追加：`pick_batch.py` 去重只认 `### `0x...`` 形式的标题，
> 正文里的表格不算。此处**只列本批自己的 EA**（来自 picker 输出），
> 不列常量、也不列仅被引用的他批 EA。

### `0x620ABA4F`

### `0x620ABA6B`

### `0x620ABA95`

### `0x620ABAB8`

### `0x620ABAC8`

### `0x620ABAEB`

### `0x620ABAFB`

### `0x620ABB30`

### `0x620ABB9E`

### `0x620ABBA8`

### `0x620ABBB2`

### `0x620ABBBC`

### `0x620ABBC6`

### `0x620ABC00`

### `0x620ABC26`

### `0x620ABC4C`

### `0x620B1CF3`

### `0x620B1FBF`

### `0x620B1FD2`

### `0x620B2B40`

### `0x620B76BC`

### `0x620B7914`

### `0x620B7B87`

### `0x620BD9C3`

### `0x620C3177`

### `0x620C3319`
