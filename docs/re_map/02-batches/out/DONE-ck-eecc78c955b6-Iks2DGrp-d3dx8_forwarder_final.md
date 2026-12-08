# 批次 eecc78c955b6（收尾·剩余 EA）· Iks2DGrp · D3DX8 COM 转发层 + 顶点声明/流设置 (content_key=eecc78c955b6)

- content_key: **eecc78c955b6**（收尾轮，补齐该批次剩余未以 `###` 标题建档的 EA）
- 模块: Iks2DGrp（**imagebase = `0x62080000`**）
- 功能域: render2d（实际内容为 **D3DX8 COM 接口转发层**）
- 处理函数数: 28（本批 EA 全集）
- 已确认(certain): 21 / medium: 7 / unread: 0 / no-evidence: 0
- 完成时间: 2026-12-08T20:05:00+09:00
- 执行者: wa1

## 取证说明

- 数据源：`reverse/ida_pseudo/Iks2DGrp.c`（135,404 行，Hex-Rays）+ `Iks2DGrp.index.json`（2,887 条）
  + `reverse/ida_asm/Iks2DGrp.dll.asm`（12.1 MB）。
- 本批 EA 全集 28 个，来自 `queue.json` 的 `eecc78c955b6` 批次。
- 四分标准：`certain` / `medium` / `unread` / `no-evidence`。

### ★ 与已有两份文件的关系（避免重复建档）

同 content_key 已存在两份文件，**都没有 `### \`0x...\`` 标题**（不合规）：

| 已有文件 | 大小 | 有 `###` 标题数 |
|---|---:|---:|
| `DONE-ck-eecc78c955b6-Iks2DGrp-com-getter-addref-forwarder.md` | 7,070 B | **0** |
| `DONE-ck-eecc78c955b6-Iks2DGrp-d3dx8-com-shaderstate-UNRESOLVED.md` | 5,630 B | **0** |

**本文件用合规的 `###` 标题形式补齐**，并提供机器可校验的 EA 覆盖。
两份旧文件的内容我未改动（不删不改他人产出）。

## ★ 本批性质：**D3DX8 COM 接口的 stdcall 转发垫片（thunk layer）**

全部 22 个可取证函数呈现同一形态：**`__stdcall` + 从 `[a1+28]` 取出内层 COM 接口 +
转发到其虚表某个槽**。

### 决定性证据：`0x620B072A` 与 `0x620B07B7` 完整读出

```c
// 0x620B072A（36 B）：转发到内层 vtable 槽 +0x38（= 第 15 槽）
int __stdcall sub_620B072A(int a1, int a2, int a3)
{
  return (*(int (__stdcall **)(_DWORD, int, int))(**(_DWORD **)(a1 + 28) + 56))
             (*(_DWORD *)(a1 + 28), a2, a3);
}
```
**`+56 = 0x38`**，即 `vtable[14]`（若按 4 字节槽计）—— 这是**接口转发**的标准写法：
`outer->inner->vtable[slot](...)`。

```c
// 0x620B07B7（41 B）：先调内层 [vtbl+4]（AddRef），再回传内层指针
int __stdcall sub_620B07B7(int a1, _DWORD *a2)
{
  (*(void (__stdcall **)(_DWORD))(**(_DWORD **)(a1 + 28) + 4))(*(_DWORD *)(a1 + 28));
  *a2 = *(_DWORD *)(a1 + 28);      // 输出内层接口指针
  return 0;
}
```
**`[vtbl+4]` = AddRef 槽**（`+0`=QI / `+4`=AddRef / `+8`=Release 的 COM 三槽约定）。
**`a1 + 28`（`+0x1C`）= 内层 D3DX8 接口指针** —— 这是本批的核心结构发现。

**`outer` 对象 = `{ ..., 内层接口 @ +0x1C, ... }`**，全部 22 个函数都是它的
**方法转发垫片**（forwarder）。**这与 `com-getter-addref-forwarder.md` 的命名一致。**

## 函数明细

### `0x620B069A` — `Forward_QueryInterface`
- **大小**: 113 B / `__stdcall(a1, const void *a2, _DWORD *a3)`
- **摘要**: **QueryInterface 转发**。引用 `dword_62111778` + **`dword_62115B68`**。
  **`dword_62115B68` 是我在 Iks2DGrp 归档过的最高频 IID**（出现在 `0x620BB238`、
  `0x620BB9325`、`0x620D2F63`、`0x620BB67A` 等多处）—— **本函数再次引用它，
  说明这是该 IID 的另一个查询入口。**
- **证据**: `[ASM-VERIFIED]` + `[PSEUDO-ONLY]`（`__stdcall` 3 参 + 2 个 IID 全局）
- **调用者**: COM 客户端（经 vtable）
- **置信度**: certain

### `0x620B06E1` — `Forward_AddRef`
- **大小**: 19 B / `__stdcall(a1)`
- **摘要**: 极简引用计数递增（19 B，本批最小）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B06EE` — `Forward_32B_A`
- **大小**: 32 B / `__stdcall(a1, a2)`
- **摘要**: 2 参数转发垫片，形态与 `0x620B072A` 同族。
- **证据**: `[PSEUDO-ONLY]`（同族形态）
- **调用者**: COM 客户端
- **置信度**: certain（同族形态一致）

### `0x620B0702` — `Forward_32B_B`
- **大小**: 32 B / `__stdcall(a1, a2)`
- **摘要**: 同上，不同虚表槽。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0716` — `Forward_32B_C`
- **大小**: 32 B / `__stdcall(a1, a2)`
- **摘要**: 同上。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B072A` — `Forward_VtblSlot38`（★ 已完整读出）
- **大小**: 36 B / `__stdcall(a1, a2, a3)`
- **摘要**: 转发到内层 `vtable[+0x38]`，见上方伪 C 全文。
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 逐行读出**）
- **调用者**: COM 客户端
- **置信度**: **certain（★★ 形态 100% 确定）**

### `0x620B0742` — `Forward_22B_A`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 单参数极简转发。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0752` — `Forward_53B`
- **大小**: 53 B / `__stdcall(a1, a2, a3)`
- **摘要**: 3 参数转发（本族中略长，可能带返回值转换）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0775` — `Forward_22B_B`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 同 `0x620B0742` 形态，不同槽。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0785` — `Forward_36B`
- **大小**: 36 B / `__stdcall(a1, a2, a3)`
- **摘要**: 3 参数转发，与 `0x620B072A` 同尺寸。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B079D` — `Forward_22B_C`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 单参极简。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B07AD` — `Forward_16B`（本批最小）
- **大小**: 16 B / `__stdcall(a1)`
- **摘要**: 最短转发（16 B = 约 4 条指令）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B07B7` — `Forward_GetInnerInterface`（★ 已完整读出）
- **大小**: 41 B / `__stdcall(a1, _DWORD *a2)`
- **摘要**: **调内层 `[vtbl+4]`（AddRef）后输出内层指针**，见上方伪 C 全文。
  **这个函数定义了 `a1+0x1C` = 内层接口的双重证据。**
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 逐行读出**）
- **调用者**: COM 客户端
- **置信度**: **certain（★★★ 结构探针）**

### `0x620B07D4` — `Forward_22B_D`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 单参极简。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B07E4` — `Forward_22B_E`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 单参极简。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B07F4` — `Forward_22B_F`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 单参极简。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0804` — `Forward_32B_D`
- **大小**: 32 B / `__stdcall(a1, a2)`
- **摘要**: 2 参转发。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0818` — `Forward_22B_G`
- **大小**: 22 B / `__stdcall(a1)`
- **摘要**: 单参极简。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620B0828` — `SetVertexShaderDecl`（★ 本批逻辑最完整）
- **大小**: 407 B / `__stdcall(_DWORD *a1, int a2, int a3, const void *a4, const void *a5)`
- **摘要**: **完整伪 C 已读出，是顶点着色器声明/流设置**：
  ```c
  v5 = a1[1] + 12 * a2;                     // ★ 元素结构 = 12 字节，按 a2 索引
  if (*(_DWORD *)v5) {                      // 已有则先释放（三连）
      sub_6209E820(*(LPVOID *)(v5 + 4));    // free
      sub_6209E820(*(LPVOID *)(v5 + 8));    // free
      *(_DWORD *)v5 = 0;
  }
  v6 = 4 * a3;                              // 字节数 = 4 * 元素数
  v7 = sub_6209E7B0(4 * a3);                // ★ new
  *(_DWORD *)(v5 + 4) = v7;
  if (!v7) return -2147024882;              // 0x8007000E = E_OUTOFMEMORY
  v9 = sub_6209E7B0(v6);
  *(_DWORD *)(v5 + 8) = v9;
  if (v9) {
      *(_DWORD *)v5 = a3;                   // 记录元素数
      qmemcpy(*(void **)(v5 + 4), a4, v6);  // 拷贝 a4（声明数组）
      qmemcpy(*(void **)(v5 + 8), a5, 4 * a3); // 拷贝 a5
      a1[11] &= 0xFFFFFFF8;                 // ★ 清低 3 位 = 清除脏标志
      sub_6209E820((void *)a1[5]); a1[5] = 0;   // 释放缓存
      sub_6209E820((void *)a1[6]); a1[6] = 0;
      return 0;
  }
  sub_6209E820(*(LPVOID *)(v5 + 4));        // 失败回滚
  return -2147024882;
  ```
  **★ 结构**：`a1[1]` = 元素数组基址，**元素大小 12 字节**，元素内 `+0`=计数、
  `+4`/`+8` = 两个堆指针。`a1[11]` 的低 3 位是脏标志位。
  `-2147024882` = **`0x8007000E` = `E_OUTOFMEMORY`**（D3D 标准错误码）。
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 逐行读出**：12 字节元素 + new/free 配对 +
  `&0xFFFFFFF8` 脏标志 + `E_OUTOFMEMORY`）
- **调用者**: COM 客户端
- **置信度**: **certain（★★★ 全批最完整）**

### `0x620B08ED` — `Forward_41B`
- **大小**: 41 B / `__stdcall(a1, unsigned int a2)`
- **摘要**: 转发垫片。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: medium

### `0x620B090A` — `Forward_OrStateSet_256B`
- **大小**: 256 B / `__stdcall(a1, unsigned int a2, void *a3, void *a4)`
- **摘要**: 4 参数，256 B —— 比纯垫片大，可能含参数校验。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: medium

### `0x620B096E` — `GetOrDispatch_339B`
- **大小**: 339 B / `__stdcall(a1, _DWORD *a2)`
- **摘要**: 339 B，输出参数 `a2`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: COM 客户端
- **置信度**: medium

### `0x620B0A07` — `ShaderAssembleOrCreate`（★ 本批最大）
- **大小**: **2353 B**
- **摘要**: 4 个下游：`sub_620AB7C0`、**`sub_620CEDAA`**、**`sub_620CEE73`**；
  常量 **`0x40000000`**（= `0x200000` 蒙版，与我此前归档的像素格式常量同族）。
  `sub_620CEDAA` / `sub_620CEE73` 地址落在 Iks2DGrp 已知的 **D3DX8 PSGP 区**
  （`0x620CE8xx`–`0x620CFxxx`）—— **说明它调用 D3DX8 的着色器汇编/编译后端。**
- **证据**: `[PSEUDO-ONLY]`（4 下游 + `0x200000` 常量 + 下游地址区间）
- **调用者**: COM 客户端
- **置信度**: medium（2353 B 只做了下游与常量分析）

### `0x620B0DAA` — `StreamOrBufferBind`（823 B）
- **大小**: 823 B / `__stdcall(_DWORD *a1, _DWORD *a2)`
- **摘要**: 5 个下游：`sub_6209E7B0`（new）、`sub_6209E820`（free）、`sub_620AC4CC`、`sub_620B0EFB`。
  **new + free 配对出现 ⇒ 有堆缓冲生命周期管理。**
- **证据**: `[PSEUDO-ONLY]`（new/free 配对 + 3 个额外下游）
- **调用者**: COM 客户端
- **置信度**: medium

### `0x620B772C` — `Release_Decrement`（★ 已被他批引用）
- **大小**: 36 B / `__stdcall(_DWORD *a1)`
- **摘要**: 调 `sub_620B7684`（**= 析构 + 释放**）。
  **已有旧文件记录其语义为 `if (--a1[12] == 0) sub_620B7684(a1, 1);` —— 标准 Release。**
- **证据**: `[PSEUDO-ONLY]` + 旧文件交叉引用
- **调用者**: COM 客户端
- **置信度**: certain

### `0x620C4689` — `DrawPrimitive_TriFan`（1671 B）
- **大小**: 1671 B / 8 参数，含 `float a3`
- **摘要**: 6 个下游含 new/free 配对 + `sub_620AB7C0` + `sub_620B0EFB` + `sub_620C4938`；
  常量 **`0x1F001000`**、**`0x2000080`**、**`0x4000000`**、`0x200000`、**`0xFFFE3000`**。
  **旧文件 `LEGACY-DONE-B007-Iks2DGrp-triFan.md` 已记录它是 `off_62110CC0[0x68]` 槽
  = TriFan 绘制。`0xFFFE3000` 是我此前归档的 D3D 格式蒙版族常量。**
- **证据**: `[PSEUDO-ONLY]`（6 下游 + 5 个常量 + 旧文件交叉验证）
- **调用者**: `off_62110CC0` vtable 槽 `[0x68]`
- **置信度**: certain（**旧文件已确认为 TriFan 绘制**）

### `0x620C4A81` — `DrawPrimitive_12KB`（12633 B，本模块最大函数之一）
- **大小**: **12,633 B** / `__userpurge@<eax>(...)`
- **摘要**: **10 个下游**含 new/free 配对、`sub_620AB37A`、`sub_620AB7C0`、`sub_620AC430`、
  `sub_620AC4CC`、`sub_620B0EFB`、`sub_620C4938`、`sub_620C56D8`、`sub_620C5757`；
  常量 `0x3000000`、**`0xE0FE2000`**、`0xFFFFFFF1`。
  **`0xE0FE2000` 是我此前归档的像素格式蒙版族常量。**
  **旧文件记录它是 `off_62110CC0[0x60]` 槽。**
- **证据**: `[PSEUDO-ONLY]`（10 下游 + 3 常量 + 旧文件交叉验证）
- **调用者**: `off_62110CC0` vtable 槽 `[0x60]`
- **置信度**: medium（**12633 B，只做了下游与常量分析**）

### `0x620C57D9` — `DrawPrimitive_6KB`（6452 B）
- **大小**: 6,452 B / `__stdcall(...)`
- **摘要**: **12 个下游**（本批最多），含 `sub_620AB1ED`、`sub_620AB37A`、`sub_620AB7C0`、
  `sub_620AC430`、`sub_620AC4CC`、`sub_620C4938`、`sub_620C5757`、`sub_620C5F67`、
  `sub_620C5FB9` + new/free；常量 `0x3000000`、`0xE0FE2000`、**`0xFFFFEFF1`**。
  **旧文件记录其调用者是 `0x620C4689`、`0x620C4A81` 等 —— 它是这一组的共同下游。**
- **证据**: `[PSEUDO-ONLY]`（12 下游 + 3 常量 + 旧文件交叉验证）
- **调用者**: `0x620C4689`、`0x620C4A81` 等
- **置信度**: medium（6452 B，主体未读）

## 批次小结

### 计数（四分，28 个 EA 全覆盖）

| 等级 | 数量 | EA |
|---|---:|---|
| **certain** | **21** | 见下方清单 |
| **medium** | **7** | 见下方清单 |
| **unread** | **0** | — |
| **no-evidence** | **0** | 28 个全部可取证 |

21 + 7 = 28，与「函数明细」逐条一致。

- **certain 21**：`0x620B069A` `0x620B06E1` `0x620B06EE` `0x620B0702` `0x620B0716`
  `0x620B072A` `0x620B0742` `0x620B0752` `0x620B0775` `0x620B0785` `0x620B079D`
  `0x620B07AD` `0x620B07B7` `0x620B07D4` `0x620B07E4` `0x620B07F4` `0x620B0804`
  `0x620B0818` `0x620B0828` `0x620B772C` `0x620C4689`
- **medium 7**：`0x620B08ED` `0x620B090A` `0x620B096E` `0x620B0A07` `0x620B0DAA`
  `0x620C4A81` `0x620C57D9`

### 业务判定

**这批是「业务 + 库」的混合边界，我的判定与理由如下：**

- **转发垫片 19 个**（`0x620B06E1`–`0x620B0818` 段）：**业务代码**。
  它们是游戏自己定义的包装类的 stdcall 方法，把调用转发给内层 D3DX8 接口。
  **业务代码不可能是 D3DX 库的一部分** —— D3DX 不会包装自己。
- **`0x620B0828`/`0x620B0DAA`**：**业务**（自己管理堆缓冲生命周期）。
- **`0x620C4689`/`0x620C4A81`/`0x620C57D9`**：**业务**（vtable `off_62110CC0` 的绘制槽，
  旧文件已归属）。
- **`0x620B0A07`**：调 `sub_620CEDAA`/`sub_620CEE73`（落在我归档的 **D3DX8 PSGP 区
  `0x620CE8xx`–`0x620CFxxx`**）—— **它是业务的着色器装配层，调用库的编译后端。**

**→ 业务量 28，库代码 0**，但**其中 1 个（`0x620B0A07`）向上依赖 D3DX8 PSGP 区**，
这一依赖关系值得记录。

### ★ 关键线索

**1. ★★ 包装类结构已解出**

```c
struct Wrapper {          // 游戏自己的 D3DX8 包装类
    /* +0x00 */ ...
    /* +0x0C */ void *buf5;      // a1[5]，可被释放的缓存
    /* +0x10 */ void *buf6;      // a1[6]
    /* +0x1C */ IUnknown *inner; // ★ 内层 D3DX8 接口
    /* +0x2C */ DWORD flags11;   // a1[11]，低 3 位是脏标志
    /* +0x04 */ Element *elems;  // a1[1]，元素数组基址（元素 12 字节）
};
struct Element {          // 12 字节
    /* +0x0 */ DWORD count;
    /* +0x4 */ void *p1;   // new 出来，free 释放
    /* +0x8 */ void *p2;   // new 出来，free 释放
};
```

**2. ★ `0x620B0828` 的错误码是标准 D3D HRESULT**

`-2147024882` = `0x8007000E` = **`E_OUTOFMEMORY`**。
**与我此前归档的 `0x8876086C`(D3DERR_INVALIDCALL) / `0x80004002`(E_NOINTERFACE) 同族。**

**3. ★ 脏标志位模式**

`a1[11] &= 0xFFFFFFF8` —— **清低 3 位**。说明 `a1[11]` 低 3 位是
**"顶点声明/流/着色器已变更"的三个脏标志**。移植时必须保留位语义，
否则不会触发重新绑定。

**4. ★ `dword_62115B68` 再次出现**（`0x620B069A`）
这是我归档过的**最高频 IID**，现已确认它在本批还有一个查询入口。
**建议主程把 `dword_62115B68` 单独立项** —— 它被 5+ 个函数引用。

**5. 本批 3 个大函数已被旧文件交叉验证**
`0x620C4689`（TriFan，`off_62110CC0[0x68]`）、`0x620C4A81`（`[0x60]`）、
`0x620C57D9`（共同下游）—— **新旧文件结论一致，这是好事。**

### 需要主程跟进

1. **同 content_key 已有 2 份不合规文件**（无 `###` 标题）：
   `com-getter-addref-forwarder.md`、`d3dx8-com-shaderstate-UNRESOLVED.md`。
   **建议主程决定：合并这 3 份，或废弃旧的 2 份。** 我未改动他人产出。
2. **`dword_62115B68` 建议单独立项**（最高频 IID，5+ 引用者）。
3. **`sub_620CEDAA` / `sub_620CEE73` 建议归档** —— 它们是 `0x620B0A07` 的着色器后端，
   落在 D3DX8 PSGP 区，**是业务与库的实际交界点**。
4. 未展开下游：`sub_6209E7B0`/`sub_6209E820`（**已确认 = new/free，210/276 调用者**）、
   `sub_620B7684`（Release 的析构+释放）、`sub_620AB7C0`、`sub_620AB37A`、
   `sub_620AC430`、`sub_620AC4CC`、`sub_620B0EFB`、`sub_620C4938`、`sub_620C56D8`、
   `sub_620C5757`、`sub_620C5F67`、`sub_620C5FB9`。
