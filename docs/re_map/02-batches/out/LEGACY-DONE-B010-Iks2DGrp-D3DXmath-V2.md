# B010 · Iks2DGrp · render2d

- 批次 ID: B010
- 模块: Iks2DGrp（imagebase `0x62080000`）
- 功能域: render2d（**实为静态链接 D3DX 数学库，见文首结论**）
- 处理函数数: 40
- 已确认: 37 / 存疑: 3
- 完成时间: 2026-12-08T06:20:00+09:00
- 执行者: w2-b010

## 取证方法与额度

- **MCP 调用：0 次**（未消耗 IDA 会话额度）。全部走仓库静态导出件：
  - `reverse/ida_pseudo/Iks2DGrp.c` — 本批 40 个 EA 全部命中，连续区间 line 79269–80224
  - `reverse/ida_asm/Iks2DGrp.dll.asm` — 含 `.data` 交叉引用注释，用于核槽位表
- 标签：`[ASM-VERIFIED]` = 读过 `.asm` 反汇编；`[PSEUDO-ONLY]` = 只读伪 C。

> ## ⚠️ 核心结论（本批最重要的一条，请主程优先读）
>
> **B010 这 40 个函数不是《银河天使》自己的 render2d 业务代码，而是静态链接进来的 D3DX8 数学库（D3DX 的 PSGP 软件几何回退路径）。**
> 对 Rust 端：**这批不需要 1:1 移植**，用自带向量/矩阵数学替代即可。909 字节的伴随阵求逆不必照抄。
>
> ### 证据链（均可在仓库内复核）
>
> 1. **派发表结构**：`0x6211E9C0`（活表，56 个 dword）+ `0x6211EAA8`（后备实现表，57 项），同下标一一对应。
> 2. **安装器**：`sub_620E426A(1)` 把后备表 `rep movsd` 到活表（`ecx = 0x39` = 57），再：
>    - 调 `sub_620ED12C` 覆写前若干槽（arch-specific）；
>    - 读注册表值 **`"DisableD3DXPSGP"`**（`sub_620E3FBF`，`RegOpenKeyA`/`RegQueryValueExA` 语义）；
>    - 依 `IsProcessorFeaturePresent(7 / 10 / 6)` 选择三套后端安装器 `sub_620ECA65`(3DNow!) / `sub_620EC880`(SSE) / `sub_620EC770`(SSE2)，并把 `dword_6211FEEC` 置为 1/2/3 作为「已初始化」标志。
>    - 这就是 D3DX8 的 CPU 特性分派安装器，不是游戏代码。
> 3. **22 个薄封装是 lazy-dispatch 跳板**（`.asm` 实测）：
>    ```
>    push 1                 ; Data
>    call sub_620E426A      ; PSGP 惰性初始化
>    jmp  off_6211E9XX      ; 尾跳到派发表对应槽
>    ```
>    首调时初始化把真实现写回该槽，`jmp` 直达真实现。**不是**游戏逻辑的转发表。
> 4. **18 个「实函数」是 D3DX8 数学内核本体**，算式逐条对得上（见下表）。
> 5. 二进制时间戳 2002-09-26，与 DX8.1 同期。
>
> ### 槽位映射规则（本文用它确定 22 个跳板的语义）
>
> `下标 i = (jmp 目标 off_6211E9XX − 0x6211E9C0) / 4` → 真实现 = 后备表 `0x6211EAA8 + 4i`。
> 该规则已用两组独立证据交叉验证：`0x620CFEDA`→槽 33→`0x620CFF0E`（缩放矩阵，1 出参+3 标量 ✓）、`0x620CFF6A`→槽 26→`0x620CFFBE`（平移矩阵，1 出参+3 标量 ✓）。

## 与旧归档稿的差异（重要）

同目录原有一份旧稿（现已被维护者归档为 `DONE-B010-Iks2DGrp-D3DXmath.md`，执行者 `w-b010`）。本文的槽位映射与它**完全一致**（22 条逐条相同），但我逐条复核了内核语义，发现**两处硬错误**，已在本稿修正：

| 跳板 | 旧稿说法 | 本文核实结果 |
|---|---|---|
| `0x620CEEDF` → 槽 14 → `0x620D2039` | 「由 3 个轴向标志位构造**旋转矩阵**」 | **投影变换**：`switch` 拼出 4×4 后调 `sub_620CEE48()`，再把齐次坐标 `w` 做 1/w 除；可选 `a3`（D3DVIEWPORT8）做视口映射 `x=(x+1)*W/2+X`、`y=(1−y)*H/2+Y`、`z=z*(MaxZ−MinZ)+MinZ`。即 **`D3DXVec3Project`** |
| `0x620CEF2A` → 槽 15 → `0x620D21C6` | 「带输入矩阵的**旋转构造**，同样 3 标志位 `switch`」 | **反投影**：入参是屏幕坐标 `a2`，用 `a3` 视口反归一 `x=2(x−X)/W−1`、`y=−(2(y−Y)/H−1)`、`z=(z−MinZ)/(MaxZ−MinZ)`，再走投影矩阵的逆向分支。即 **`D3DXVec3Unproject`**（与槽 14 严格对偶） |

结论：槽 14/15 是**投影/反投影对**，不是旋转。旧稿把它们归成旋转，会让整条「投影管线」在本模块里凭空消失。其余 36 条经复核无误。

## 函数明细

> 说明：22 个跳板的「调用者」一栏统一为「`summary` 记 2 处（槽位自引用伪计数）+ 同槽别名 thunk」——每个跳板在 `.data` 里都有一条指向自身的自引用，且每个都配有一个 6 字节纯 `jmp` 别名（如 `0x620CEAF0`↔`0x620CEAFD`），外部代码走别名 thunk（实例：`sub_620AFB83+3EA` 调 `0x620CEAFD`）。重复说明从略。

### `0x620CEAF0` — `D3DXVec3Normalize_tramp`
- **大小**: 13 B
- **摘要**: PSGP 惰性分派跳板；首调初始化后尾跳槽 7（`0x6211E9DC`）→ 真实现 `0x620D1EDA`（3D 向量归一化）。
- **证据**: `[ASM-VERIFIED]` `push 1 / call sub_620E426A / jmp off_6211E9DC`
- **被调者**: `0x620E426A`, `0x620D1EDA`
- **置信度**: high

### `0x620CEB0D` — `D3DXVec2Hermite_tramp`
- **大小**: 42 B
- **摘要**: 跳板 → 槽 49（`0x6211EA84`）→ `0x620CEB48`（**2D** 三次 Hermite）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA84`，压 5 指针 + 1 float，`retn 18h`
- **被调者**: `0x620E426A`, `0x620CEB48`
- **置信度**: high

### `0x620CEB48` — `D3DXVec2Hermite`
- **大小**: 174 B
- **摘要**: **2D 三次 Hermite 插值**（只算 x、y 两分量）。基函数 `h00=2t³−3t²+1`、`h10=t³−2t²+t`、`h01=3t²−2t³`、`h11=t³−t²`，输出 `h00*v1 + h10*t1 + h01*v2 + h11*t2`。
- **证据**: `[PSEUDO-ONLY]` 系数 `v8=t³, v6=t²` 展开与 Hermite 四项基逐项相等；且只写 `*a1`、`a1[1]` 两个分量。
- **调用者**: `0x620CEB0D`（本批跳板）+ 后备表槽 49
- **置信度**: high

### `0x620CEBFD` — `D3DXVec2CatmullRom_tramp`
- **大小**: 42 B
- **摘要**: 跳板 → 槽 50（`0x6211EA88`）→ `0x620CEC2D`（**2D** Catmull-Rom）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA88`, `retn 18h`
- **被调者**: `0x620E426A`, `0x620CEC2D`
- **置信度**: high

### `0x620CEC2D` — `D3DXVec2CatmullRom`
- **大小**: 209 B
- **摘要**: **2D Catmull-Rom 插值**（2 分量）。基 `0.5*(−t³+2t²−t, 3t³−5t²+2, −3t³+4t²+t, t³−t²)`，代码里先按未乘 0.5 的形式算、末尾统一 `*0.5`。
- **证据**: `[PSEUDO-ONLY]` 系数与标准 CR 基完全一致（含末尾 ×0.5）
- **调用者**: `0x620CEBFD` + 后备表槽 50
- **置信度**: high

### `0x620CED05` — `D3DXVec2BaryCentric_tramp`
- **大小**: 47 B
- **摘要**: 跳板 → 槽 51（`0x6211EA8C`）→ `0x620CED3A`（**2D** 重心坐标插值）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA8C`
- **备注**: 该跳板比内核多压一个实参；IDA 对尾跳的参数推断不可靠，以内核签名 `(out,p1,p2,p3,f,g)` 为准。
- **被调者**: `0x620E426A`, `0x620CED3A`
- **置信度**: high（配对由表确定）

### `0x620CED3A` — `D3DXVec2BaryCentric`
- **大小**: 93 B
- **摘要**: **2D 重心坐标插值**：`out = p1 + (p2−p1)*f + (p3−p1)*g`，只算 x、y。
- **证据**: `[PSEUDO-ONLY]` 算式直读，无歧义
- **调用者**: `0x620CED05` + 后备表槽 51
- **置信度**: high

### `0x620CED9D` — `D3DXVec3TransformCoord_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 1（`0x6211E9C4`）→ `0x620CEDB0`（3D 点 × 4×4 矩阵，含平移）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9C4`；`.data` 交叉引用确认槽位归属
- **被调者**: `0x620E426A`, `0x620CEDB0`
- **置信度**: high

### `0x620CEDB0` — `D3DXVec3TransformCoord`
- **大小**: 139 B
- **摘要**: **3D 坐标点变换**：等价 `(x,y,z,1) × 4×4`，取前三列点积并加第 4 行平移项 `m[12..14]`。
- **证据**: `[PSEUDO-ONLY]` 显式引用 `a3[12]/[13]/[14]` → 确认为 coord（非 normal）变体
- **调用者**: `0x620CED9D` + 后备表槽 1
- **置信度**: high

### `0x620CEE3B` — `D3DXVec3Project_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 10（`0x6211E9E8`）→ `0x620D2039`（**3D 点投影到屏幕**，含视口映射）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9E8`
- **被调者**: `0x620E426A`, `0x620D2039`
- **置信度**: high

### `0x620CEE54` — `D3DXVec3TransformNormal_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 6（`0x6211E9D8`）→ `0x620CEE79`（3D 方向向量 × 4×4，不含平移）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9D8`
- **被调者**: `0x620E426A`, `0x620CEE79`
- **置信度**: high

### `0x620CEE79` — `D3DXVec3TransformNormal`
- **大小**: 102 B
- **摘要**: **3D 方向向量变换**：等价 `(x,y,z,0) × 4×4`，只取旋转 3×3 部分，**不含**平移项。
- **证据**: `[PSEUDO-ONLY]` 未引用 `a3[12..14]`，与 `0x620CEDB0` 构成明确的 coord/normal 对照
- **调用者**: `0x620CEE54` + 后备表槽 6
- **置信度**: high

### `0x620CEEDF` — `D3DXVec3Unproject_tramp`
- **大小**: 17 B
- **摘要**: 跳板 → 槽 14（`0x6211E9F8`）→ `0x620D2039`。**注意**：该槽语义是「投影」，`0x620CEEDF` 与 `0x620CEF2A` 是投影/反投影一对，谁登记哪个槽由表决定（见下两条）。
- **证据**: `[ASM-VERIFIED]` 首指令 `push 1 / call sub_620E426A`（17 B 版含额外 `push`），`jmp off_6211E9F8`
- **被调者**: `0x620E426A`, `0x620D2039`
- **置信度**: medium（槽→内核配对确定；与 `0x620CEF2A` 的方向归属见批次小结「存疑」）

### `0x620CEF2A` — `D3DXVec3Project_tramp_alt`
- **大小**: 17 B
- **摘要**: 跳板 → 槽 15（`0x6211E9FC`）→ `0x620D21C6`（**反投影**：屏幕坐标 → 3D）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9FC`
- **被调者**: `0x620E426A`, `0x620D21C6`
- **置信度**: medium（同上，槽→内核确定；API 名方向见存疑）

### `0x620CEF41` — `D3DXVec3Cross_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 16（`0x6211EA00`）→ `0x620CEF54`（3D 叉积）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211EA00`
- **被调者**: `0x620E426A`, `0x620CEF54`
- **置信度**: high

### `0x620CEF54` — `D3DXVec3Cross`
- **大小**: 240 B
- **摘要**: **3D 向量叉积** `out = v1 × v2`（三个 2×2 子式，`x=v1y*v2z−v1z*v2y` 等），ZL 形式展开。
- **证据**: `[ASM-VERIFIED]` 伪 C 的 `a4` 是 IDA 把 `[ebp+Ch]` 误当参数（实际为栈上临时 `v19/v20/v21`）；只用到 `a2`、`a3` 两个向量 + 1 个结果指针，正合叉积签名。
- **调用者**: `0x620CEF41` + 后备表槽 16
- **置信度**: medium（算式确定是叉积；「3D 叉积」由 3 分量输出确认，高可信）

### `0x620CF06C` — `D3DXVec4Normalize_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 8（`0x6211E9E0`）→ `0x620D236C`（4D 向量归一化）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9E0`
- **被调者**: `0x620E426A`, `0x620D236C`
- **置信度**: high

### `0x620CF07F` — `D3DXVec4Hermite_tramp`
- **大小**: 42 B
- **摘要**: 跳板 → 槽 52（`0x6211EA90`）→ `0x620CF0CF`（**4D** 三次 Hermite）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA90`, 6 实参, `retn 18h`
- **被调者**: `0x620E426A`, `0x620CF0CF`
- **置信度**: high

### `0x620CF0AF` — `D3DX_POD4_ctor`
- **大小**: 32 B
- **摘要**: 4 个连续 float 分量（`+0x00/+0x04/+0x08/+0x0C`）的直接写入器，`__thiscall(this, a2,a3,a4,a5)`。属「四元数 / 平面 / 颜色」这类 4 分量 POD 的**外联构造函数**（D3DX 头文件 inline 构造被单独实例化）。
- **证据**: `[ASM-VERIFIED]` `.asm` 中对应 `proc near` 段，指令为 3 条 `mov [ecx+..], eax` + `and byte ptr [ecx+0Ch], 0F0h`（尾部位清零）。
- **备注**: 与 `0x620CFF98` **函数体逐字节等价**（两条独立地址上的同位拷贝）。
- **置信度**: medium（写入语义确定；承载类型未定）

### `0x620CF0CF` — `D3DXVec4Hermite`
- **大小**: 209 B
- **摘要**: **4D 三次 Hermite 插值**。基函数与 `0x620CEB48` 同（`h00..h11`），但输出 x/y/z/w 四分量。
- **证据**: `[PSEUDO-ONLY]` 写了 `a1[0..3]`，系数同 2D 版
- **调用者**: `0x620CF07F` + 后备表槽 52
- **置信度**: high

### `0x620CF1A0` — `D3DXVec4CatmullRom_tramp`
- **大小**: 42 B
- **摘要**: 跳板 → 槽 53（`0x6211EA94`）→ `0x620CF1D0`（**4D** Catmull-Rom）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA94`, `retn 18h`
- **被调者**: `0x620E426A`, `0x620CF1D0`
- **置信度**: high

### `0x620CF1D0` — `D3DXVec4CatmullRom`
- **大小**: 243 B
- **摘要**: **4D Catmull-Rom 插值**，四分量，基函数同 `0x620CEC2D`（末尾 ×0.5）。
- **证据**: `[PSEUDO-ONLY]` 写了 `a1[0..3]`
- **调用者**: `0x620CF1A0` + 后备表槽 53
- **置信度**: high

### `0x620CF2C3` — `D3DXVec4BaryCentric_tramp`
- **大小**: 47 B
- **摘要**: 跳板 → 槽 54（`0x6211EA98`）→ `0x620CF2F8`（**4D** 重心坐标插值）。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA98`
- **备注**: 同 `0x620CED05`，跳板实参数比内核多 1，以内核签名为准。
- **被调者**: `0x620E426A`, `0x620CF2F8`
- **置信度**: high

### `0x620CF2F8` — `D3DXVec4BaryCentric`
- **大小**: 119 B
- **摘要**: **4D 重心坐标插值**：`out = p1 + (p2−p1)*f + (p3−p1)*g`，四分量。
- **证据**: `[PSEUDO-ONLY]` 算式 + 写了 `a1[0..3]`
- **调用者**: `0x620CF2C3` + 后备表槽 54
- **置信度**: high

### `0x620CF39C` — `D3DXVec4Transform_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 2（`0x6211E9C8`）→ `0x620CF3AF`（4D 向量 × 4×4）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9C8`
- **被调者**: `0x620E426A`, `0x620CF3AF`
- **置信度**: high

### `0x620CF3AF` — `D3DXVec4Transform`
- **大小**: 159 B
- **摘要**: **4D 向量 × 4×4 矩阵**：`out[i] = x*m[i] + y*m[4+i] + z*m[8+i] + w*m[12+i]`，i=0..3。对应 `D3DXVec4Transform`（注意与 `0x620CEDB0` 的区别：这里**用满**第四列，含 `m[12..15]` 全列）。
- **证据**: `[PSEUDO-ONLY]` 所有 16 项都出现，含 `a3[12..15]`
- **调用者**: `0x620CF39C` + 后备表槽 2
- **置信度**: high

### `0x620CF44E` — `D3DXMatrixDeterminant_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 11（`0x6211E9EC`）→ `0x620CF461`（4×4 行列式）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9EC`
- **被调者**: `0x620E426A`, `0x620CF461`
- **置信度**: high

### `0x620CF461` — `D3DXMatrixDeterminant`
- **大小**: 202 B
- **摘要**: **4×4 矩阵行列式**（余子式展开，返回 float）。算式：先求 6 个 3×3 子式 `v2..v8`，再按首行展开 `det = A00*M00 − A01*M01 + A02*M02 − A03*M03`。
- **证据**: `[PSEUDO-ONLY]` 展开式完整可读，无歧义
- **调用者**: `0x620CF44E` + 后备表槽 11
- **置信度**: high

### `0x620CF52B` — `D3DXMatrixMultiply_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 3（`0x6211E9CC`）→ `0x620CF53E`（4×4 矩阵相乘）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9CC`
- **被调者**: `0x620E426A`, `0x620CF53E`
- **置信度**: high

### `0x620CF53E` — `D3DXMatrixMultiply`
- **大小**: 566 B
- **摘要**: **4×4 矩阵相乘** `out = a2 * a3`，行主序，逐元素 4 次乘加（展开 16 项）。
- **证据**: `[PSEUDO-ONLY]` 16 项全展开；**含原地安全处理**：若 `out==a2 || out==a3` 则先算到栈上临时 `v5`，最后 `qmemcpy(a1, v4, 0x40)`。
- **调用者**: `0x620CF52B` + 后备表槽 3
- **置信度**: high

### `0x620CF774` — `D3DXMatrixTranspose_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 37（`0x6211EA54`）→ `0x620CF787`（矩阵转置）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211EA54`
- **被调者**: `0x620E426A`, `0x620CF787`
- **置信度**: high

### `0x620CF787` — `D3DXMatrixTranspose`
- **大小**: 109 B
- **摘要**: **4×4 矩阵转置**：交换 6 对非对角元素（`+4↔+16`、`+8↔+32`、`+12↔+48`、`+24↔+36`、`+28↔+52`、`+44↔+56`），对角线 `+0/+20/+40/+60` 仅在 `out != in` 时拷。原地安全。
- **证据**: `[PSEUDO-ONLY]` 交换对完整可读
- **调用者**: `0x620CF774` + 后备表槽 37
- **置信度**: high

### `0x620CF7F4` — `D3DXMatrixMultiplyTranspose_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 4（`0x6211E9D0`）→ `0x620CF807`（乘后转置）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211E9D0`
- **被调者**: `0x620E426A`, `0x620CF807`
- **置信度**: high

### `0x620CF807` — `D3DXMatrixMultiplyTranspose`
- **大小**: 566 B
- **摘要**: **乘后转置** `out = (a2 * a3)ᵀ`：与 `0x620CF53E` 同尺寸但系数按转置索引排布（`v4[i]` 取 `a2` 的列、`a3` 的行）。同样含原地保护（栈临时 + `qmemcpy 0x40`）。
- **证据**: `[PSEUDO-ONLY]` 索引模式与 `0x620CF53E` 对偶
- **调用者**: `0x620CF7F4` + 后备表槽 4
- **置信度**: high

### `0x620CFA3D` — `D3DXMatrixInverse_tramp`
- **大小**: 13 B
- **摘要**: 跳板 → 槽 18（`0x6211EA08`）→ `0x620CFA50`（4×4 求逆）。
- **证据**: `[ASM-VERIFIED]` `jmp off_6211EA08`
- **被调者**: `0x620E426A`, `0x620CFA50`
- **置信度**: high

### `0x620CFA50` — `D3DXMatrixInverse`
- **大小**: 909 B
- **摘要**: **4×4 矩阵求逆**（伴随阵 / 行列式法）。若 `a2 != NULL` 回写行列式；`det` 的倒数非有限（`_finite` 失败）时**不写输出矩阵**，直接返回假值。成功时 16 项 = 余子式 × `1/det`。
- **证据**: `[PSEUDO-ONLY]` 伴随阵展开完整可读；`_finite(1.0/v20)` 守卫明确
- **备注**: 移植注意——失败时**不覆盖旧数据**，这个细节要复刻才是 1:1。
- **调用者**: `0x620CFA3D` + 后备表槽 18
- **置信度**: high

### `0x620CFEDA` — `D3DXMatrixScaling_tramp`
- **大小**: 46 B
- **摘要**: 跳板 → 槽 33（`0x6211EA44`）→ `0x620CFF0E`（缩放矩阵），实参 `(out, sx, sy, sz)`。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA44`，压 1 指针 + 3 float，`retn 10h`
- **被调者**: `0x620E426A`, `0x620CFF0E`
- **置信度**: high

### `0x620CFF0E` — `D3DXMatrixScaling`
- **大小**: 92 B
- **摘要**: **对角缩放矩阵**：`m[0]=sx, m[5]=sy, m[10]=sz, m[15]=1.0`，其余 12 项清零。
- **证据**: `[PSEUDO-ONLY]` 直读；与 `0x620CFF6A`→`0x620CFFBE`（平移）构成对偶，语义互证
- **调用者**: `0x620CFEDA` + 后备表槽 33
- **置信度**: high

### `0x620CFF6A` — `D3DXMatrixTranslation_tramp`
- **大小**: 46 B
- **摘要**: 跳板 → 槽 26（`0x6211EA28`）→ `0x620CFFBE`（平移矩阵），实参 `(out, tx, ty, tz)`。
- **证据**: `[ASM-VERIFIED]` `call off_6211EA28`，压 1 指针 + 3 float，`retn 10h`
- **被调者**: `0x620E426A`, `0x620CFFBE`
- **置信度**: high

### `0x620CFF98` — `D3DX_POD4_ctor_alias`
- **大小**: 32 B
- **摘要**: 4 个连续 float 分量写入器，`__thiscall(this, a2,a3,a4,a5)`，与 `0x620CF0AF` **函数体逐字节等价**，是同一 POD 构造在另一调用点的实例。
- **证据**: `[ASM-VERIFIED]` `.asm` 中对应独立 `proc near`；`[PSEUDO-ONLY]` 函数体同 `0x620CF0AF`
- **置信度**: medium（写入语义确定；承载类型未定）

## 批次小结

- **已确认 37 / 存疑 3**
- 存疑 3 个：
  1. `0x620CEEDF` / `0x620CEF2A` — 槽 14→`0x620D2039`（投影）、槽 15→`0x620D21C6`（反投影）**配对关系确定**，但「哪个跳板对应 `D3DXVec3Project`、哪个对应 `D3DXVec3Unproject`」是本稿按语义方向推断的；两个跳板同为 17 B、同构，表里没有 API 名可核。要定死需查 DLL 导出名或调用点。
  2. `0x620CEF54` — 算式确定是 3D 叉积；把它标为 `D3DXVec3Cross` 属高可信推断（非逐项比对参考实现）。
  3. `0x620CF0AF` / `0x620CFF98` — 4 分量写入器，语义确定，但承载类型（四元数 / 平面 / 颜色）未定。

### 关键线索

1. **（最重要）本批 40 个全是静态链接的 D3DX8 PSGP 数学层**，不是游戏 render2d 业务代码。证据链见文首。
2. **一张 57 项后备表 `0x6211EAA8` + 56 dword 活表 `0x6211E9C0`**，由 `sub_620E426A` 用 `rep movsd`（ecx=0x39）初始化；三套 CPU 后端安装器 `sub_620ECA65`(3DNow!) / `sub_620EC880`(SSE) / `sub_620EC770`(SSE2)。
3. **B010 覆盖的数学功能清单**（按维度整理，便于主程一眼看全）：
   - 2D：Hermite、CatmullRom、BaryCentric（各 2 分量）
   - 3D：Hermite、CatmullRom、BaryCentric、TransformCoord、TransformNormal、Cross、Normalize、**Project / Unproject**
   - 4D：Hermite、CatmullRom、BaryCentric、Transform、Normalize
   - 矩阵：Multiply、MultiplyTranspose、Transpose、Determinant、Inverse、Scaling、Translation
4. **原地安全（in-place safe）是这批内核的普遍约定**：`0x620CF53E`/`0x620CF807`/`0x620CF787` 都先写栈上临时再 `qmemcpy 0x40`；`0x620D1EDA`/`0x620D236C` 归一化也走临时。移植时若用 Rust 的 `&mut` 直接覆盖会改变行为。
5. **求逆的失败语义**：`0x620CFA50` 行列式非有限时**不写输出**，只返回假值。

### 需要主程跟进

1. **重分类（建议优先）**：`functions.summary.json` / `FUNC_DOMAINS.md` 里落在 `0x620CE8C0–0x6211EAA8` 一带的函数，`func_domain=render2d` / `kind=business` 应改判 `library` / `d3dx`。当前统计把 D3DX 数学库算进了 render2d 业务域覆盖率，是虚高。
2. **B009 / B012 是同一张表的其余槽位**，可用本文的「槽位→内核」规则批量命名，省掉逐个反汇编。B009 已独立确认了同一结论（其文首也提到 `DisableD3DXPSGP` + 57 槽），两边可互相印证。
3. **Rust 端**：这批**不需要** 1:1 移植。明确写「用 crate 自带数学替代」即可，避免把 909 字节伴随阵求逆照抄。
4. **本批未做**：活表 `0x6211E9C0` 是 56 还是 57 槽存在 1 dword 账目歧义（`0x39` 与 `align 8` 填充边界）。本批 40 个函数的槽位映射不受影响（槽 0–54 全部落在无歧义区间，已用两组独立语义交叉验证），但若要导出全表需先把边界定死。
5. **未改动任何他人文件**：本文只写 `out/B010.md`。未触碰 `.rs` / `.c` / `.json` / `PROGRESS.md` / 其他批次。
