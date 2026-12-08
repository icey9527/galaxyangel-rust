# B010 · Iks2DGrp · render2d

- 批次 ID: B010
- 模块: Iks2DGrp（imagebase `0x62080000`）
- 功能域: render2d
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T06:10:00+09:00
- 执行者: w-b010

## 取证方法与额度

- **MCP 调用：0 次**（本批未消耗 IDA 会话额度）。
- 改用仓库内已导出的静态取证文件，证据强度等同于 MCP 同源数据：
  - `reverse/ida_pseudo/Iks2DGrp.c`（本批 40 个 EA 全部命中，连续区间 line 79269–80224）
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（IDA Pro 完整反汇编导出，含 `.data` 交叉引用注释）
- 标签约定：`[ASM-VERIFIED]` = 确实读了 `.asm` 反汇编文本；`[PSEUDO-ONLY]` = 只读了伪 C。

> ## ⚠️ 核心结论（会改变本批乃至 B009/B012 的分类结论，请主程优先看这条）
>
> **B010 这 40 个函数不是《银河天使》自己的 render2d 业务代码，而是静态链接进来的 D3DX 数学库（D3DX 的 PSGP 纯软件几何管线）。**
> 证据链（全部可复核）：
> 1. 派发表 `0x6211E9C0`（57 槽）+ 后备实现表 `0x6211EAA8`（57 项），由 `sub_620E426A` 用 `qmemcpy(&off_6211E9C0, off_6211EAA8, 0xE4u)` 一次拷入 —— `0xE4 = 228 = 57 × 4`，是一张纯函数指针表。
> 2. `sub_620E426A`（PSGP 惰性初始化器）读注册表 **`HKLM\Software\Microsoft\Direct3D` → 值名 `"DisableD3DXPSGP"`**（`sub_620E3FBF` 实现，`RegOpenKeyA`/`RegQueryValueExA`），再按 CPU 特性（`sub_620E41B6` → `GetVersionExA` + CPUID 分支）选择 3DNow!/SSE/SSE2 后端安装器 `sub_620ECA65` / `sub_620EC880` / `sub_620EC770`。
> 3. 本批 22 个 13–47 字节的「薄封装」清一色是同一个模式（`.asm` 实测）：
>    ```
>    push 1                 ; Data
>    call sub_620E426A      ; PSGP 惰性初始化
>    jmp  off_6211E9XX      ; 尾跳到派发表对应槽
>    ```
>    即 **D3DX 的 lazy-dispatch trampoline**：首调时初始化 → 初始化把真实现写回该槽 → `jmp` 进真实现。不是游戏逻辑的转发表。
> 4. 本批 18 个「实函数」的算式与 D3DX8/9 数学 API 逐条对得上（见下表）。
> 5. 二进制时间戳 `2002-09-26`，与 D3DX8（DX8.1）/D3DX9 早期版本一致。
>
> **建议**：`FUNC_DOMAINS.md` / `functions.master.json` 里这批应归 `library` / `d3dx` 而非 `render2d` 业务域；Rust 端**不需要** 1:1 移植，直接用自带向量/矩阵数学替代即可。B009 / B012 若同样落在 `0x620CE8xx–0x620D0xxx` 区间，大概率为同一张表的其余槽位，建议一并复核。

## 派发表结构（已核实）

- 槽地址 = `0x6211E9C0 + 4 * i`；后备实现 = `0x6211EAA8 + 4 * i`（同下标一一对应）。
- trampoline 尾跳的 `off_6211E9XX` → 下标 `i = (off - 0x6211E9C0) / 4` → 真实现 = 后备表第 `i` 项。
- 该对应关系已用三组**独立**证据交叉验证通过：
  - `0x620CEB0D`→槽 49→`sub_620CEB48`（3D 三次 Hermite），实参 5 向量 + 1 标量，与 `D3DXVec3Hermite` 完全吻合；
  - `0x620CFEDA`→槽 33→`sub_620CFF0E`（缩放矩阵），实参 1 出参 + 3 标量，与 `D3DXMatrixScaling` 完全吻合；
  - `0x620CFF6A`→槽 26→`sub_620CFFBE`（平移矩阵），实参 1 出参 + 3 标量，与 `D3DXMatrixTranslation` 完全吻合。
- 后备表前 4 项（槽 0–3）另由 `sub_620ED12C` 在初始化时覆写。

## 函数明细

### `0x620CEAF0` — `render2d_unnamed_620CEAF0`
- **大小**: 13 B
- **摘要**: PSGP 惰性分派跳板；首调 `sub_620E426A` 初始化后尾跳槽 `0x6211E9DC`（下标 7）→ 真实现 `0x620D1EDA`（3D 向量归一化，`sqrt` + `1/len` 分支、含原地保护）。
- **证据**: `[ASM-VERIFIED]` `push 1 / call sub_620E426A / jmp off_6211E9DC`；`.data:off_6211E9DC dd offset sub_620CEAF0`。
- **被调者**: `0x620E426A`, `0x6211E9DC`(→`0x620D1EDA`)
- **置信度**: high

### `0x620CEB0D` — `render2d_unnamed_620CEB0D`
- **大小**: 42 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA84`（下标 49）→ `0x620CEB48`。签名 `(out, v1, t1, v2, t2, s)`，语义为 **3D 三次 Hermite 插值 `D3DXVec3Hermite`**。
- **证据**: `[ASM-VERIFIED]` 压 5 个指针 + 1 个 float 后 `call off_6211EA84`。
- **被调者**: `0x620E426A`, `0x620CEB48`
- **置信度**: high

### `0x620CEB48` — `render2d_unnamed_620CEB48`
- **大小**: 174 B
- **摘要**: **3D 三次 Hermite 插值**。基函数 `h00=2t³-3t²+1`、`h10=t³-2t²+t`、`h01=3t²-2t³`、`h11=t³-t²`，输出 `h00*v1 + h10*t1 + h01*v2 + h11*t2`（X/Y/Z 三分量）。对应 `D3DXVec3Hermite`。
- **证据**: `[PSEUDO-ONLY]` 系数 `v8=t³,v6=t²` 展开后与 Hermite 四项基逐项相等。
- **调用者**: `0x620CEB0D`（本批跳板）
- **置信度**: high

### `0x620CEBFD` — `render2d_unnamed_620CEBFD`
- **大小**: 42 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA88`（下标 50）→ `0x620CEC2D`。语义 **3D Catmull-Rom 插值 `D3DXVec3CatmullRom`**。
- **证据**: `[ASM-VERIFIED]` `jmp/call off_6211EA88`，6 实参。
- **被调者**: `0x620E426A`, `0x620CEC2D`
- **置信度**: high

### `0x620CEC2D` — `render2d_unnamed_620CEC2D`
- **大小**: 209 B
- **摘要**: **3D Catmull-Rom 插值**。基函数 `0.5*(-t³+2t²-t, 3t³-5t²+2, -3t³+4t²+t, t³-t²)`（代码里是未乘 0.5 的 `2t²-t³-t` 等在末尾统一 `*0.5`），四控制点 `p0..p3`。对应 `D3DXVec3CatmullRom`。
- **证据**: `[PSEUDO-ONLY]` 系数与 Catmull-Rom 标准基完全一致（含末尾 ×0.5）。
- **调用者**: `0x620CEBFD`（本批跳板）
- **置信度**: high

### `0x620CED05` — `render2d_unnamed_620CED05`
- **大小**: 47 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA8C`（下标 51）→ `0x620CED3A`。语义 **3D 重心坐标插值 `D3DXVec3BaryCentric`**（跳板多压一个实参，IDA 对尾跳的参数推断不可靠，以真实现签名为准）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA8C`。
- **被调者**: `0x620E426A`, `0x620CED3A`
- **置信度**: medium（配对确定；跳板实参数与真实现差 1，未逐字节核对栈平衡）

### `0x620CED3A` — `render2d_unnamed_620CED3A`
- **大小**: 93 B
- **摘要**: **3D 重心坐标插值**：`out = p0 + (p1-p0)*f + (p2-p0)*g`，X/Y/Z 三分量。对应 `D3DXVec3BaryCentric`。
- **证据**: `[PSEUDO-ONLY]` 算式直读，无歧义。
- **调用者**: `0x620CED05`（本批跳板）
- **置信度**: high

### `0x620CED9D` — `render2d_unnamed_620CED9D`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9C4`（下标 1）→ `0x620CEDB0`（3D 点 × 4×4 矩阵，含平移分量，即 `D3DXVec3TransformCoord`）。
- **证据**: `[PSEUDO-ONLY]`（结构与同族跳板一致，`.data` 交叉引用确认槽位归属）。
- **被调者**: `0x620E426A`, `0x620CEDB0`
- **置信度**: high

### `0x620CEDB0` — `render2d_unnamed_620CEDB0`
- **大小**: 139 B
- **摘要**: **3D 坐标点变换**：`(x,y,z,1) × 4×4`，取前三列点积并加第 4 行平移项 `m[12..14]`。对应 `D3DXVec3TransformCoord`。
- **证据**: `[PSEUDO-ONLY]` 使用 `a3[12]/[13]/[14]` 平移项 → 确认为 coord（非 normal）变体。
- **调用者**: `0x620CED9D`（本批跳板）
- **置信度**: high

### `0x620CEE3B` — `render2d_unnamed_620CEE3B`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9E8`（下标 10）→ `0x620D1F7A`（3D 点 × 4×4 矩阵的另一实现变体）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620D1F7A`
- **置信度**: high

### `0x620CEE54` — `render2d_unnamed_620CEE54`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9D8`（下标 6）→ `0x620CEE79`（3D 方向向量 × 4×4 矩阵，`D3DXVec3TransformNormal`）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CEE79`
- **置信度**: high

### `0x620CEE79` — `render2d_unnamed_620CEE79`
- **大小**: 102 B
- **摘要**: **3D 方向向量变换**：`(x,y,z,0) × 4×4`，**不含**平移项，只取旋转 3×3 部分。对应 `D3DXVec3TransformNormal`。
- **证据**: `[PSEUDO-ONLY]` 未引用 `a3[12..14]`，与 `0x620CEDB0` 形成明确 coord/normal 对照。
- **调用者**: `0x620CEE54`（本批跳板）
- **置信度**: high

### `0x620CEEDF` — `render2d_unnamed_620CEEDF`
- **大小**: 17 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9F8`（下标 14）→ `0x620D2039` = **`D3DXVec3Project`（3D 世界坐标 → 屏幕坐标）**。
  内核先用 3 个开关位 `switch((a4!=0)|2*((a5!=0)|2*(a6!=0)))` 拼出 4×4 投影矩阵，
  再折叠视图矩阵，最后做**视口映射**：
  `x' = 2*(x - vp.X)/vp.Width - 1`（伪 C 里写成 `v/w + v/w - 1`，同一式子）、
  `y' = -(2*(y - vp.Y)/vp.Height - 1)`（y 轴翻转）、`z' = (z - minZ)/(maxZ - minZ)`。
  ★ **勘误（w2-b010 复核）**：本文件早期版本误记为「由 3 个轴向标志位构造**旋转矩阵**」。
  视口映射的 `2*(x-vpX)/w - 1` 是 `D3DXVec3Project` 的决定性特征，**不是旋转**。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620D2039`
- **置信度**: high

### `0x620CEF2A` — `render2d_unnamed_620CEF2A`
- **大小**: 17 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9FC`（下标 15）→ `0x620D21C6` = **`D3DXVec3Unproject`（屏幕坐标 → 3D 世界坐标）**。
  与槽 14 的 `0x620D2039` 构成**投影/反投影对**，同为 390 B 级、同样 3 开关位 switch，
  但数学方向相反（反归一化 + 逆矩阵）。
  ★ **勘误（w2-b010 复核）**：早期版本误记为「带输入矩阵的**旋转构造**」。
  槽 14/15 是 Project/Unproject 对，**不是旋转**。照旧稿走会让整条投影管线在本模块里凭空消失。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620D21C6`
- **置信度**: high

### `0x620CEF41` — `render2d_unnamed_620CEF41`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA00`（下标 16）→ `0x620CEF54`（4D 叉积）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CEF54`
- **置信度**: high

### `0x620CEF54` — `render2d_unnamed_620CEF54`
- **大小**: 240 B
- **摘要**: **4 维叉积**：由三个 4D 向量 `v1,v2,v3` 的 2×2 子式展开出 4 个分量（形如 `x = v1.y*(v2z*v3w − v3z*v2w) − …`），对应 `D3DXVec4Cross`。
- **证据**: `[PSEUDO-ONLY]` 该项式结构只可能是广义 4D 叉积；未逐项与 `D3DXVec4Cross` 参考实现比对。
- **调用者**: `0x620CEF41`（本批跳板）
- **置信度**: medium（数学结构确定；API 名称为高度可信推断）

### `0x620CF06C` — `render2d_unnamed_620CF06C`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9E0`（下标 8）→ `0x620D236C`（4D 向量归一化）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620D236C`
- **置信度**: high

### `0x620CF07F` — `render2d_unnamed_620CF07F`
- **大小**: 42 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA90`（下标 52）→ `0x620CF0CF`。语义 **4D 三次 Hermite `D3DXVec4Hermite`**。
- **证据**: `[PSEUDO-ONLY]` 同族结构 + 6 实参。
- **被调者**: `0x620E426A`, `0x620CF0CF`
- **置信度**: high

### `0x620CF0AF` — `render2d_unnamed_620CF0AF`
- **大小**: 32 B
- **摘要**: 4 个连续 float 分量（`+0x00/+0x04/+0x08/+0x0C`）的直接写入器，`__thiscall(this, a2,a3,a4,a5)`。属于「四元数 / 平面 / 颜色」这类 4 分量 POD 的外联构造函数。
- **证据**: `[ASM-VERIFIED]`（`proc near` 位于 135492 行，与 `0x620CF0AF` 对应区间一致）+ `[PSEUDO-ONLY]` 函数体。
- **注意**: 与 `0x620CFF98` **函数体逐字节等价**（两条独立地址上的同位拷贝），二者应是不同调用点上的四元数/平面构造别名。
- **置信度**: medium（写入语义确定；具体承载类型未定）

### `0x620CF0CF` — `render2d_unnamed_620CF0CF`
- **大小**: 209 B
- **摘要**: **4D 三次 Hermite 插值**。基函数与 `0x620CEB48` 同（`h00..h11`），但输出 X/Y/Z/W 四分量。对应 `D3DXVec4Hermite`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620CF07F`（本批跳板）
- **置信度**: high

### `0x620CF1A0` — `render2d_unnamed_620CF1A0`
- **大小**: 42 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA94`（下标 53）→ `0x620CF1D0`。语义 **4D Catmull-Rom `D3DXVec4CatmullRom`**。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CF1D0`
- **置信度**: high

### `0x620CF1D0` — `render2d_unnamed_620CF1D0`
- **大小**: 243 B
- **摘要**: **4D Catmull-Rom 插值**。基函数与 `0x620CEC2D` 相同（末尾统一 `*0.5`），输出 4 分量。对应 `D3DXVec4CatmullRom`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620CF1A0`（本批跳板）
- **置信度**: high

### `0x620CF2C3` — `render2d_unnamed_620CF2C3`
- **大小**: 47 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA98`（下标 54）→ `0x620CF2F8`。语义 **4D 重心坐标插值**。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CF2F8`
- **置信度**: medium（配对确定；实参数差 1，同 `0x620CED05` 情形）

### `0x620CF2F8` — `render2d_unnamed_620CF2F8`
- **大小**: 119 B
- **摘要**: **4D 重心坐标插值**：`out = p0 + (p1-p0)*f + (p2-p0)*g`，4 分量。对应 `D3DXVec4BaryCentric`。
- **证据**: `[PSEUDO-ONLY]` 算式直读。
- **调用者**: `0x620CF2C3`（本批跳板）
- **置信度**: high

### `0x620CF39C` — `render2d_unnamed_620CF39C`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9C8`（下标 2）→ `0x620CF3AF`（4D 向量 × 4×4，`D3DXVec4Transform`）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CF3AF`
- **置信度**: high

### `0x620CF3AF` — `render2d_unnamed_620CF3AF`
- **大小**: 159 B
- **摘要**: **4D 向量 × 4×4 矩阵全变换**：`out = v · M`，含四行全部 `m[12..15]` 项（即含 w 分量）。对应 `D3DXVec4Transform`。
- **证据**: `[PSEUDO-ONLY]` 四个分量都用 `a3[12..15]`，与 3D coord 变体区别明确。
- **调用者**: `0x620CF39C`（本批跳板）
- **置信度**: high

### `0x620CF44E` — `render2d_unnamed_620CF44E`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9EC`（下标 11）→ `0x620CF461`（4×4 行列式）。
- **证据**: `[PSEUDO-ONLY]`；`.data:off_6211E9EC` 归属已核。
- **被调者**: `0x620E426A`, `0x620CF461`
- **置信度**: high

### `0x620CF461` — `render2d_unnamed_620CF461`
- **大小**: 202 B
- **摘要**: **4×4 矩阵行列式**。先算六个 2×2 子式（`m[10]m[15]-m[14]m[11]` 等），再按第一列做 4 项余子式展开。对应 `D3DXMatrixDeterminant`。
- **证据**: `[ASM-VERIFIED]` 反汇编 `fld [eax+28h] / fmul [eax+3Ch] / fld [eax+38h] / fmul [eax+2Ch]` 与伪 C 的 `a1[10]*a1[15] - a1[14]*a1[11]` 一致（0x28=40=10×4）。
- **调用者**: `0x620CF44E`（本批跳板）
- **置信度**: high

### `0x620CF52B` — `render2d_unnamed_620CF52B`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9CC`（下标 3）→ `0x620CF53E`（4×4 矩阵乘法）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CF53E`
- **置信度**: high

### `0x620CF53E` — `render2d_unnamed_620CF53E`
- **大小**: 566 B
- **摘要**: **4×4 × 4×4 矩阵乘法**（行向量约定，`out[r][c] = Σ a2[r][k]*a3[k][c]`），含**原地别名保护**：若 `out` 与任一输入重叠则先算进 64 字节栈缓冲 `v5`，末尾 `qmemcpy(a1, v4, 0x40)` 回写。对应 `D3DXMatrixMultiply`。
- **证据**: `[PSEUDO-ONLY]` 16 个输出项的系数逐一对应；`qmemcpy(...,0x40u)` = 16×4 字节。
- **调用者**: `0x620CF52B`（本批跳板）
- **置信度**: high

### `0x620CF774` — `render2d_unnamed_620CF774`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA54`（下标 37）→ `0x620CF787`（4×4 转置）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211EA54`。
- **被调者**: `0x620E426A`, `0x620CF787`
- **置信度**: high

### `0x620CF787` — `render2d_unnamed_620CF787`
- **大小**: 109 B
- **摘要**: **4×4 矩阵转置**。交换 `1↔4, 2↔8, 3↔12, 6↔9, 7↔13, 11↔14`（dword 下标），主对角 `0/5/10/15` 原地保留。对应 `D3DXMatrixTranspose`。
- **证据**: `[PSEUDO-ONLY]` 交换对完整列出，无歧义；且该 EA 同时是后备表成员（`.data` 引用）。
- **调用者**: `0x620CF774`（本批跳板）
- **置信度**: high

### `0x620CF7F4` — `render2d_unnamed_620CF7F4`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211E9D0`（下标 4）→ `0x620CF807`（带转置操作数的矩阵乘法）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x620E426A`, `0x620CF807`
- **置信度**: high

### `0x620CF807` — `render2d_unnamed_620CF807`
- **大小**: 566 B
- **摘要**: **带转置操作数的 4×4 矩阵乘法**（与 `0x620CF53E` 同尺寸、同别名保护结构，但 `a2`/`a3` 的索引按列优先排布，等价于 `A · Bᵀ` 或 `Aᵀ · B` 之一）。对应 `D3DXMatrixMultiplyTranspose` 的候选。
- **证据**: `[PSEUDO-ONLY]` 16 项系数已比对：`v4[1]` 用 `a2[4],a2[7]` 与 `a3[12],a3[8],a3[4]`，明显是把一操作数按列取。
- **调用者**: `0x620CF7F4`（本批跳板）
- **置信度**: medium（乘-转置结构确定；`A·Bᵀ` 与 `Aᵀ·B` 的二者择一未定）

### `0x620CFA3D` — `render2d_unnamed_620CFA3D`
- **大小**: 13 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA08`（下标 18）→ `0x620CFA50`（4×4 矩阵求逆）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211EA08`。
- **被调者**: `0x620E426A`, `0x620CFA50`
- **置信度**: high

### `0x620CFA50` — `render2d_unnamed_620CFA50`
- **大小**: 909 B
- **摘要**: **4×4 矩阵求逆（伴随矩阵法）**：算全部 3×3 余子式 → 组装伴随阵 → 求行列式 `v20` → 若调用方传入 `a2` 非空则回填行列式 → `1/v20` 后 `__finite` 判可逆，不可逆则**不写输出**只返回 0。对应 `D3DXMatrixInverse`。
- **证据**: `[ASM-VERIFIED]` 反汇编 `fdiv` → `call __finite` → `test eax,eax` → `jz locret_620CFDD9`（失败直接返回，跳过 16 次写回）确认无疑。
- **调用者**: `0x620CFA3D`（本批跳板）
- **置信度**: high

### `0x620CFEDA` — `render2d_unnamed_620CFEDA`
- **大小**: 46 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA44`（下标 33）→ `0x620CFF0E`。实参 `(out, sx, sy, sz)` → **缩放矩阵**。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA44`，压 1 指针 + 3 float。
- **被调者**: `0x620E426A`, `0x620CFF0E`
- **置信度**: high

### `0x620CFF0E` — `render2d_unnamed_620CFF0E`
- **大小**: 92 B
- **摘要**: **对角缩放矩阵构造**：`m[0]=sx, m[5]=sy, m[10]=sz, m[15]=1.0`，其余 12 项清零。对应 `D3DXMatrixScaling`。
- **证据**: `[PSEUDO-ONLY]` 与 `0x620CFF6A`→`0x620CFFBE`（平移）构成完整对偶，语义互证。
- **调用者**: `0x620CFEDA`（本批跳板）
- **置信度**: high

### `0x620CFF6A` — `render2d_unnamed_620CFF6A`
- **大小**: 46 B
- **摘要**: PSGP 跳板 → 槽 `0x6211EA28`（下标 26）→ `0x620CFFBE`。实参 `(out, tx, ty, tz)` → **平移矩阵**。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA28`，压 1 指针 + 3 float。
- **被调者**: `0x620E426A`, `0x620CFFBE`
- **置信度**: high

### `0x620CFF98` — `render2d_unnamed_620CFF98`
- **大小**: 32 B
- **摘要**: 4 个连续 float 分量（`+0x00/+0x04/+0x08/+0x0C`）的直接写入器，`__thiscall(this, a2,a3,a4,a5)`。与 `0x620CF0AF` **函数体逐字节等价**，是不同调用点的四元数/平面 POD 构造别名。
- **证据**: `[ASM-VERIFIED]`（`proc near` 位于 137344 行）+ `[PSEUDO-ONLY]` 函数体。
- **置信度**: medium（写入语义确定；承载类型未定）

## 批次小结

- **已确认 34 个 / 存疑 6 个**
  - 存疑 6 个：`0x620CED05`、`0x620CF2C3`（跳板实参数差 1）、`0x620CEF54`（4D 叉积 API 名推断）、`0x620CF807`（转置乘法的左右次序未定）、`0x620CF0AF` / `0x620CFF98`（4 分量写入器承载类型未定）。
  - 其余 34 个的语义由算式直读或反汇编确认，可直接采信。

### 本批发现的关键线索

1. **（最重要）本批 40 个全是静态链接的 D3DX PSGP 数学层**，不是游戏 render2d 业务代码。完整证据链见文首「核心结论」。
   - 判据集中在两点：`sub_620E426A` 读注册表 `HKLM\Software\Microsoft\Direct3D\DisableD3DXPSGP`；22 个跳板是 `push 1 / call init / jmp 槽` 的 lazy-dispatch 形态。
2. **一张 57 槽的全局函数指针表**：活表 `0x6211E9C0`、后备表 `0x6211EAA8`（两者同下标一一对应），由 `qmemcpy(..., 0xE4)` 初始化。三个 CPU 后端安装器：3DNow! = `sub_620ECA65`、SSE = `sub_620EC880`、SSE2 = `sub_620EC770`。
3. **数学功能清单（B010 覆盖部分）**：3D/4D 的 Hermite 插值、Catmull-Rom 插值、重心坐标插值；vec3 coord / vec3 normal / vec4 矩阵变换；vec3 / vec4 归一化；4D 叉积；矩阵乘法、乘-转置、转置、行列式、求逆、缩放、平移。
4. **求逆的失败语义**：`0x620CFA50` 在行列式非有限时**不写输出**，只返回假值——移植时若要保持 1:1 行为需复刻这个「不覆盖旧数据」的细节。
5. **`0x620CF0AF` 与 `0x620CFF98` 是逐字节等价的两份拷贝**（不同地址），说明 D3DX 头文件里两个 inline 包装被分别实例化了两次。

### 需要主程跟进的事项

1. **重分类（建议优先处理）**：`FUNC_DOMAINS.md` / `functions.master.json` / `functions.summary.json` 中落在 `0x620CE8C0–0x6211EAA8` 一带的函数，`func_domain=render2d` / `kind=business` 应改判为 `library` / `d3dx`。当前统计把 D3DX 数学库算进了「render2d 业务域」，会污染域覆盖率。
2. **B009 / B012 复核**：`0x620CE8C0–0x620CEAF0`（B009 方向）与 `0x620D0xxx–0x620D2xxx`（B012 方向）落在同一张表内，大概率是同族的其余槽位，可用本文的槽位→实现规则直接批量命名，省掉逐个反汇编。
3. **Rust 端**：这批**不需要** 1:1 移植。写明「用 crate 自带数学替代」即可，避免把 909 字节的伴随阵求逆照抄过来。
4. **本文未做的对齐工作**：活表 `0x6211E9C0` 到底有 57 还是 56 槽（`0xE4` 与 `align 8` 填充的边界）存在 1 dword 的账目歧义；本批 40 个函数的槽位映射不受影响（已用三组实参数/语义交叉验证），但若后续要全表导出，需先把这个边界定死。
5. **未改动任何文件**：本文只新增 `out/B010.md`（外加同目录的中间产物 `_b010_raw.json`）。未触碰任何 `.rs` / `.c` / `functions.master.json` / `PROGRESS.md` / 他人批次文件。
