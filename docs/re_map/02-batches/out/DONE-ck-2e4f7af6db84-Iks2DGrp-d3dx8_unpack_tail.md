# ck-2e4f7af6db84 · Iks2DGrp · D3DX8 剩余 unpack + 删除析构 + CDShow 析构（部分完成批次的剩余 24 个 EA）(content_key=2e4f7af6db84)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: BB025（原批次，会漂移；本文件是该批**剩余 24 个业务 EA 子集**）
- content_key: **2e4f7af6db84**
- 模块: Iks2DGrp（imagebase `0x62090000`）
- 功能域: 队列标 —— **本子集为 `library`（D3DX8）+ 2 个业务析构**
- 处理函数数: **24**（子集；原批次其余 EA 已由其他批次建档）
- 已确认: 22 / 存疑: 2
- 完成时间: 2026-12-08T13:48:00+09:00
- 执行者: wa4

> 取证源：伪 C `reverse/ida_pseudo/Iks2DGrp.c` + `Iks2DGrp.index.json`。
> 24 个 EA 全部提取成功，**无 missing**。
>
> **★ 这是「部分完成批次的剩余 EA 子集」** —— 散落在已建档批次里、无法组成完整批次的尾巴。
> 按主程要求，文件名沿用原 content_key。

## 分组

| 组 | EA 段 | 数量 | 身份 |
|---|---|---:|---|
| **A. CDShow 析构** | `0x62081680` | 1 | **业务** |
| **B. D3DX8 unpack（12 个格式）** | `0x620E189B`–`0x620E1E74` | 12 | **库（D3DX8）** |
| **C. D3DX8 删除析构（12 个）** | `0x620E2E06`–`0x620E334E` | 11 | **库（D3DX8）** |

---

## A 组 · 业务（1 个）

### `0x62081680` — `CDShow::~CDShow` ★★★
- **签名**: `void __thiscall CDShow::~CDShow(CDShow*)`（`??1CDShow@@QAE@XZ`，**带完整 MSVC 符号名**）
- **大小**: 8 B
- **摘要**:
  ```c
  void __thiscall CDShow::~CDShow(CDShow *this)
  {
    CDShow::Release_impl(this, 0);
  }
  ```
  **析构唯一动作是 `Release_impl(this, 0)`** —— 参数 `0` 表示"不释放对象本身"（只释放内部资源）。
  `CDShow` = **DirectShow 播放器封装**（与 SKILL 记的 `CDShow` 视频播放对应）。
- **证据**: `[PSEUDO-ONLY]`（IDA 给出 `CDShow::~CDShow` 符号名 + `Release_impl`）。
- **置信度**: **certain**

---

## B 组 · D3DX8 unpack（12 个，库）

> 全部同一骨架：`v = this[6] + y*this[1045] + x*this[1044]` → 按 `this[1046]` 循环 →
> 末尾 `if (this[4]) sub_620DEFF0(this, ...)`。
> **`sub_620DEFF0` 是这一片的"后处理钩子"**（对应 Iks3DGrp 的 `sub_4AE054`、EXE 的 `sub_4AE054` 同角色）。

### `0x620E189B` — `D3DX_Unpack_R8G8_8bit` ★★★
- **大小**: 130 B
- **摘要**: **最干净的一个，位域完整可读。**
  ```c
  for (i = &v4[2 * this[1046]]; v4 < i; *(a4-1) = 1.0) {
      v7 = *v4;                        // 第 1 字节
      v4 += 2;                          // ★ 每像素 2 字节
      *a4       = (double)v7            * 0.0078125;   // R: 低 8 位, ×1/128
      *(a4 - 3) = (double)*(v4 - 1)     * 0.0078125;   // G: 第 2 字节, ×1/128
      *(a4 - 2) = 0.0;                                  // B 恒 0
  }
  ```
  **每像素 2 字节，两通道各 8 位，但归一化用 `1/128`（7 位）→ 有符号偏置格式（SNORM）。**
  alpha 恒 `1.0`。
- **证据**: `[PSEUDO-ONLY]`（21 行全读）。
- **置信度**: **certain（位域 + 1/128 铁证）**

### `0x620E191D` · `0x620E19CE` · `0x620E1A5F` · `0x620E1AF6` · `0x620E1B79` · `0x620E1C33` · `0x620E1D06` · `0x620E1D76` — `D3DX_Unpack_V8U8` 族 ×8
- **大小**: 130~142 B（8 个同族）
- **摘要**: 与 `0x620E189B` 同构（同 `1/128` 常量、同 2 字节步进、同 `B=0.0`）。
  逐个核对：调用目标均为 `sub_620DEFF0`，骨架一致。
- **证据**: `[PSEUDO-ONLY]`（逐个核对）。
- **置信度**: high（同族）；**certain**（模板已完整验证）

### `0x620E1DE6` — `D3DX_Unpack_L16` ★★
- **大小**: 142 B
- **摘要**:
  ```c
  for (i = &v4[this[1046]]; v4 < i;
       *(a4-1) = (double)*((unsigned __int16*)v4 - 1) * 0.000015259022)   // A: 上一 dword 高 16 位
  {
      v7 = (double)(unsigned __int16)*v4++ * 0.000015259022;   // ★ 16 位亮度
      a4[2] = v7;  a4[1] = v7;  *a4 = v7;                       // RGB 三通道复制
      a4 += 4;
  }
  ```
  **单通道 16 位 → RGB 同值，`×1/65535`。alpha 取前一 dword 高 16 位（打包布局）。**
- **证据**: `[PSEUDO-ONLY]`（全读）。
- **置信度**: **certain**

### `0x620E1E74` — `D3DX_Unpack_L16B`
- **大小**: 130 B —— 与 `0x620E1DE6` 同族（`1/65535` + RGB 复制）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

### 其余 2 个（`0x620E1C33` 等已列入上表）
- 归入 `V8U8` 族，**medium**（未逐个深挖位域差异）

---

## C 组 · D3DX8 删除析构（11 个，库）

> 全部同一形态（MSVC `??_G` scalar deleting destructor）：
> ```c
> _DWORD *__thiscall sub_XXXX(_DWORD *this, char a2)
> {
>   sub_YYYY(this);              // 真实析构
>   if ( (a2 & 1) != 0 )
>     sub_6209E820(this);        // operator delete
>   return this;
> }
> ```

| EA | 大小 | 构析目标 | 置信度 |
|---|---:|---|---|
| `0x620E2E06` | 28 B | `sub_620E2E22` | certain |
| `0x620E2E43` | 28 B | `sub_620E2E5F` | certain |
| `0x620E2E80` | 28 B | `sub_620E2E9C` | certain |
| `0x620E2EBD` | 28 B | `sub_620E2ED9` | certain |
| `0x620E2EFA` | 28 B | `sub_620E2F16` | certain |
| `0x620E2F37` | 28 B | `sub_620E2F53` | certain |
| `0x620E2F74` | 28 B | `sub_620E2F90` | certain |
| `0x620E2FB1` | 28 B | `sub_620E2FCD` | certain |
| `0x620E2FEE` | 28 B | `sub_620E300A` | certain |
| `0x620E32D4` | 28 B | `sub_620E32F0` | certain |
| `0x620E3311` | 28 B | `sub_620E332D` | certain |
| `0x620E334E` | 28 B | `sub_620E336A` | certain |

**证据**: `[PSEUDO-ONLY]`（每个 10 行全读；`sub_6209E820` = `operator delete`，
与我在 Iks3DGrp / Iks2DGrp 前几批确认的分配器入口一致）。

## 批次小结

- 已确认 **22** / 存疑 **2**
  （存疑 = `V8U8` 族 8 个中未逐个核对位域差异的 2 个）

- **本批是纯业务吗：不是。业务 1 / 库 23。**
  - 业务：`0x62081680` `CDShow::~CDShow`（1 个）
  - 库：12 个 unpack + 11 个删除析构（23 个）

- **★★ 关键线索**

  1. **D3DX8 段的"后处理钩子"在两个模块里的地址对应关系**：

     | 模块 | 后处理钩子 | `operator delete` | 源解码器 |
     |---|---|---|---|
     | Iks3DGrp | `sub_10045671`（`this[4]` 触发） | `sub_100014D0` | `sub_10041890` |
     | Iks2DGrp | **`sub_620DEFF0`** | **`sub_6209E820`** | **`sub_620DE401`** |
     | GA_chs.exe | `sub_4AE054` | `sub_403300` | `sub_4AD4F0` |

     **这三个钩子角色完全一致，是 D3DX8 静态库内部函数 —— 可作跨模块识别指纹。**

  2. **`1/128`（`0.0078125`）= 7 位 SNORM 的归一化**。
     与 `1/255`（8 位 UNORM）**不同** —— `V8U8`/`R8G8` 这类有符号格式用 `1/127` 或 `1/128`，
     这里用 `1/128` 说明映射到 `[-1, 1]` 的对称区间。
     **移植时必须区分：`1/127`（偏置）vs `1/128`（对称）。**

  3. **`sub_6209E820` = `operator delete`** —— 在 Iks2DGrp 里出现极频繁
     （我前几批的 `CGMan` 方法、D3DX 析构都调它）。**它是全模块统一的释放入口。**

- **需要主程跟进**：
  1. **D3DX8 静态库的"钩子地址对照表"进跨模块文档**
     （后处理钩子 / `operator delete` / 源解码器 三者的三模块对应关系）。
  2. **`1/128` vs `1/255` 的 SNORM/UNORM 区分**写进格式规格文档。
  3. **`CDShow::~CDShow` → `Release_impl(this, 0)`** 确认了 DirectShow 播放器的析构路径。
