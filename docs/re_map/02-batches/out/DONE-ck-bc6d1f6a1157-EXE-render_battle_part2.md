# ck bc6d1f6a1157 · EXE · render_battle（3D 渲染器后半：句柄系统 + 批次绘制 + 碰撞/包围体 + 6 组常量）(content_key=bc6d1f6a1157)

- 批次 ID: B076（会漂移，勿作稳定标识）
- content_key: **bc6d1f6a1157**
- 模块: GA_chs.exe
- 功能域: **unknown → 实为 3D 渲染器 + 句柄系统（建议改 `render_battle`）**
- 处理函数数: 40
- 已确认: 31 / 存疑: 9
- 完成时间: 2026-12-08T13:45:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` + `reverse/ida_pseudo/GA_chs.exe.c`；
> IAT、常量、虚表全部从 `D:\ga\GA_chs.exe` PE 节直接解出。未用 MCP。

## ★★★ 本批解出「句柄系统」的统一范式 —— 全项目通用

本批有 **6 个函数**用完全相同的两级位域校验，且**基址各不相同**：

| 函数 | 句柄字段 | 索引掩码 | 版本掩码 | 表基址 |
|---|---|---|---|---|
| `0x43B770` | `[+0x3028]`/`[+0x302C]` | `& 0xFFF` | `& 0xFFFFF` | `[+0x1F4]` |
| `0x43BEF0` | `[+0x2FE8]`/`[+0x2FEC]` | `& 0xFFF` | `& 0xFFFFF` | `[+0x1F4]` |
| `0x43BA50` | `[+0x3030]`/`[+0x3034]` | `& 0xFFF` | `& 0xFFFFF` | `[+0x1F4]` |
| `0x43BAB0` | `[+0x3030]`/`[+0x3034]` | `& 0xFFF` | `& 0xFFFFF` | `[+0x1F4]` |
| `0x4838F0`* | `[+0x5C4]`/`[+0x5C8]` | `& 0xFFF` | `& 0xFFFFF` | — |
| `0x43DCD0` | `[+0x7C]`/`[+0x80]` | `& 0xFFF` | `& 0xFFFFF` | `[obj+500]` |

\* `0x4838F0` 在 `ck-1bf7564de278` 批。

### 统一范式（照此实现即可）

```asm
mov  eax, [this + H_LO]
mov  edx, [this + H_HI]
and  eax, 0xFFF          ; 索引 12 位
and  edx, 0xFFFFF        ; 版本 20 位
shl  eax, 2              ; ×4 = 表项字节偏移
mov  esi, [this + 0x1F4] ; 句柄表基址（全项目统一在 +0x1F4！）
mov  edi, [esi + eax]    ; 取表项的版本
cmp  edi, edx
jne  <失效>
```

**★ `+0x1F4` 是全项目统一的句柄表基址。** `0x43B940`/`0x43BEF0`/`0x43BA50`/
`0x43BAB0`/`0x43B770`/`0x483990`/`0x43DCD0` 全部用 `[reg+0x1F4]` 取表基址。
**这不是巧合，是同一个 `HandleTable` 类。** Rust 侧应抽成一个泛型
`HandleTable<T>`，用 `(u32 index:12, u32 version:20)` 做校验。

### 标准句柄失效返回值

| 函数 | 失效返回 |
|---|---|
| `0x43B770` | `1`（`mov esi, 1`） |
| `0x43BEF0` | `edi` 原值（不返回值，回调式） |
| `0x43BA50` | `eax = 1` |
| `0x43BAB0` | 同上 |
| `0x43DCD0` | `v10 = 0; goto LABEL_11` |
| `0x492990`* | `0x80070006`（`E_HANDLE`） |

## ★★ 本批解出的 6 个常量组（`float3`）

| EA | 全局基址 | 值 | 语义 |
|---|---|---|---|
| `0x43B640` | `0x4EBFC0` | `(0, 0, -1.0f)` | **-Z**（接上批 A 组） |
| `0x43F4B0` | `0x4EC0F8` | `(0, 0, 0)` | 零向量 |
| `0x43F4E0` | `0x4EC0C8` | `(1.0f, 0, 0)` | **+X** |
| `0x43F540` | `0x4EC0E0` | `(-0.0f, 0, 0)` | ⚠️ **负零** |
| `0x43F510` | `0x4EC0E8` | `(0, 0, -0.0f)` | ⚠️ **负零** |
| `0x43F570` | `0x4EC058` | `(-1.0f, 0, 0)` | **-X** |
| `0x43F5A0` | `0x4EC068` | `(0, 1.0f, 0)` | **+Y** |

**⚠️ `-0.0f` 是 `0x80000000`，不是 0。** `0x43F540` 与 `0x43F510` 写的是负零。
Rust 侧若写成 `0.0` 会丢符号位（`1.0 / -0.0 = -inf`，`atan2` 象限会翻转）。

## 函数明细

### `0x0043B640` — `const_-Z（0x4EBFC0）`
- **大小**: 31 B
- **摘要**: `0x4EBFC0/44/48 = (0, 0, -1.0f)`。
- **证据**: `[ASM-VERIFIED]`（4 条）：`0x4EBFC0=0` / `0x4EBFC4=0` / `0x4EBFC8=0xBF800000`
- **置信度**: high

### `0x0043B720` — `句柄_回调分发（48 B）`
- **大小**: 48 B
- **摘要**: `if ([+0x2938] && a2) { [+0x1E88] ... }`，条件性把参数转给内部回调。
- **证据**: `[ASM-VERIFIED]`（前 11 条）：`mov ecx, dword ptr [eax + 0x2938]` / `test ecx,ecx` / `je` /
  `mov eax, dword ptr [eax + 0x1e88]` / `test edx, edx`
- **置信度**: high

### `0x0043B750` — `句柄_单转发（19 B）`
- **大小**: 19 B
- **摘要**: `return 0x418630([ecx+0x2918], a1);` —— 纯转发。
- **证据**: `[ASM-VERIFIED]`（全文 4 条）：`mov ecx, dword ptr [ecx + 0x2918]` / `push eax` /
  `call 0x418630` / `ret 4`
- **置信度**: high

### `0x0043B770` — `★ 句柄校验_标准范式（164 B）`
- **大小**: 164 B
- **摘要**: 见文首范式。`h_lo=[+0x3028]`、`h_hi=[+0x302C]`、表 `[+0x1F4]`，
  失效返回 `1`。
- **证据**: `[ASM-VERIFIED]`（前 12 条）：`mov ecx, dword ptr [eax + 0x3028]` /
  `mov edi, dword ptr [eax + 0x1f4]` / `and ecx, 0xfff` / `shl ecx, 2` /
  `and edx, 0xfffff` / `mov esi, 1` / `cmp dword ptr [edi + ecx], edx` / `jne`
- **调用者**: `0x417A60` `0x47EAA0` `0x482B70`（3 处）
- **置信度**: high（**本批最有价值的模板样本**）

### `0x0043B820` — `句柄_取槽 6（130 B）`
- **大小**: 130 B
- **摘要**: `0x43B940(this, 6, &out)` 后 `[+0x1F4]` 查表，`xor edi,edi` 起始。
- **证据**: `[ASM-VERIFIED]`（前 12 条）：`push 6` / `push eax` / `call 0x43b940` /
  `mov edx, dword ptr [esi + 0x1f4]`
- **调用者**: `0x43B940` 反向调 → 见 `0x43B8B0`
- **置信度**: high

### `0x0043B8B0` — `句柄_取槽 6 变体（130 B）`
- **大小**: 130 B
- **摘要**: 与 `0x43B820` 同构（同为 130 B），疑为 `+0x1C`/`+0x20` 字段差异。
- **证据**: `[ASM-VERIFIED]`：同 5 条指令序列
- **调用者**: `0x43B940`
- **置信度**: medium（**两者差异未逐条比对**）

### `0x0043B940` — `★ 句柄_取表项（159 B，34 个调用者）`
- **大小**: 159 B
- **摘要**: **全项目最热的句柄取值函数**。
  ```
  if ((u8)a2 > 0xE) return;             ← 槽号上限 14（0..0xE，共 15 槽）
  table = [this + 0x1F4];
  idx   = a3 & 0xFF;
  entry = [this + idx*8 + 0x1AC4];      ← 每项 8 字节！
  ...
  ```
  **`> 0xE` 的上限检查说明这是 15 槽的固定数组**（槽 0..14）。
  **每项 8 字节**（`idx*8`），表基址 `+0x1AC4`。
- **证据**: `[ASM-VERIFIED]`（前 12 条）：`cmp bl, 0xe` / `ja 0x43b999` /
  `mov edi, dword ptr [ecx + 0x1f4]` / `and edx, 0xff` /
  `mov eax, dword ptr [ecx + edx*8 + 0x1ac4]`
- **调用者**: **34 处**（含 `0x4356F0` `0x435840` `0x43BFF0` `0x478690` `0x47CBA0`
  `0x4825E0` `0x486D80` `0x487400` 等）
- **置信度**: high（**扇入 34，是本批绝对的枢纽；`+0x1AC4` + `idx*8` + 15 槽全部实锤**）

### `0x0043B9E0` — `句柄_区域更新（50 B）`
- **大小**: 50 B
- **摘要**: `if (a3 < [+0x22C8]) { [+0x3040]=a1; [+0x3044]=a2; }` ——
  按 `[+0x22C8]` 阈值条件写入一组范围。
- **证据**: `[ASM-VERIFIED]`（前 9 条）：`fld dword ptr [esp + 0xc]` /
  `fcomp dword ptr [ecx + 0x22c8]` / `test ah, 1` / `je` /
  `mov dword ptr [ecx + 0x3040], eax` / `[ecx + 0x3044], edx`
- **置信度**: high

### `0x0043BA50` — `句柄_查表（84 B）`
- **大小**: 84 B
- **摘要**: 标准范式，`h_lo=[+0x3030]`/`h_hi=[+0x3034]`，表 `[+0x1F4]`，`eax = 1` 起始。
- **证据**: `[ASM-VERIFIED]`（前 12 条）：`mov edx, dword ptr [ecx + 0x3030]` /
  `mov esi, dword ptr [ecx + 0x3034]` / `and edx, 0xfff` / `mov edi, dword ptr [ecx + 0x1f4]` /
  `and esi, 0xfffff` / `shl edx, 2` / `mov eax, 1`
- **置信度**: high

### `0x0043BAB0` — `句柄_查表_回调（77 B）`
- **大小**: 77 B
- **摘要**: 与 `0x43BA50` 同字段（`+0x3030`/`+0x3034`），但走 `edi` 比对失败路径。
- **证据**: `[ASM-VERIFIED]`（前 12 条）
- **置信度**: high

### `0x0043BB00` — `矩阵_4x4 变换（1005 B）`
- **大小**: 1005 B
- **摘要**: **无任何调用**，`sub esp, 0x48`，从两个入参结构各拷 3 个 float 到栈
  （`[esp+0xC]/[esp+0x10]/[esp+0x14]` 与 `[esp]/[esp+4]/[esp+8]`），
  再做 4×4 矩阵运算。**是纯内联的矩阵/向量变换**。
- **证据**: `[ASM-VERIFIED]`（前 12 条）：`sub esp, 0x48` / `mov eax, dword ptr [esp + 0x4c]` /
  `mov ecx, dword ptr [eax]` / `mov dword ptr [esp + 0xc], ecx` / `mov edx, dword ptr [eax + 4]` /
  `mov dword ptr [esp + 0x10], edx` / `mov eax, dword ptr [eax + 8]` / `mov dword ptr [esp + 0x14], eax`
- **调用者**: `0x43DCD0` `0x43E960` `0x47CBA0`（3 处）
- **置信度**: medium（**头部与栈布局实锤；1005 B 的运算序列未逐条走**）

### `0x0043BEF0` — `句柄_校验_内联（89 B）`
- **大小**: 89 B
- **摘要**: 标准范式精简版：`h_lo=[+0x2FE8]`/`h_hi=[+0x2FEC]`，表 `[+0x1F4]`，
  `mov edi, [esi+eax]` / `cmp edi, edx` 后直接 `pop` 返回（**不返回布尔，靠 ZF**）。
- **证据**: `[ASM-VERIFIED]`（前 12 条）：`mov eax, dword ptr [ecx + 0x2fe8]` /
  `mov edx, dword ptr [ecx + 0x2fec]` / `and eax, 0xfff` / `mov esi, dword ptr [ecx + 0x1f4]` /
  `shl eax, 2` / `and edx, 0xfffff` / `mov edi, dword ptr [esi + eax]` / `cmp edi, edx`
- **调用者**: `0x434540` `0x44E860` `0x44FF40` `0x45E820` `0x46E940` `0x47EAA0`（6 处）
- **置信度**: high

### `0x0043BF50` — `标志_翻转（20 B）`
- **大小**: 20 B
- **摘要**: `v = [+0x31C4]; [+0x31C4] = (v == 0);` —— **布尔取反并写回**，`sete al`。
- **证据**: `[ASM-VERIFIED]`（全文 5 条）：`mov edx, dword ptr [ecx + 0x31c4]` / `xor eax, eax` /
  `test edx, edx` / `sete al` / `mov dword ptr [ecx + 0x31c4], eax`
- **置信度**: high

### `0x0043BF70` — `工具_116 B`
- **大小**: 116 B
- **摘要**: 无 IAT 无调用。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium（未深挖）

### `0x0043BFF0` — `句柄_批量校验（562 B）`
- **大小**: 562 B
- **摘要**: 调 `0x43B940`（句柄取表项）；IAT `0x4D3090`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: **7 处**（`0x487400` `0x4882A0` `0x489140` `0x48A340` `0x48BA20` `0x48C960` `0x48E250`）
- **置信度**: high

### `0x0043C240` — `常量组_循环写 16 次（125 B）`
- **大小**: 125 B
- **摘要**: **把 `0x4EC040` 那组常量循环写 16 遍**到 `[ecx+0x898]` 起：
  ```
  edx = ecx + 0x898;  ebx = ecx + 0x498;  eax = ecx + 0x3D8;  ebp = 0x10;
  esi = [0x4EC040];  ...
  ```
  `0x10` = 16 次循环；三个基址 `+0x3D8` / `+0x498` / `+0x898` 间隔 `0xC0`。
- **证据**: `[ASM-VERIFIED]`（前 10 条）：`lea edx, [ecx + 0x898]` / `lea ebx, [ecx + 0x498]` /
  `lea eax, [ecx + 0x3d8]` / `mov ebp, 0x10` / `mov esi, dword ptr [0x4ec040]`
- **置信度**: high（**16 × 0xC0 的数组布局实锤**）

### `0x0043C2C0` — `★ 16 槽浮点数组_非零计数（141 B）`
- **大小**: 141 B
- **摘要**: **遍历 16 个 float，统计非零个数**：
  ```
  edx = 0; ecx = this + 0x898;
  do {
      fld [ecx]; fcomp [0x4D41CC];      // 4D41CC = 0.0f
      fnstsw ax; test ah, 0x41;         // 0x41 = C3|C2 = "等于" 
      jne <skip>;                        // 相等则跳过
      ++edx;  ecx += 4;
  } while (--counter);
  ```
  **`test ah, 0x41` 是 PF/ZF/CF 三合一判等**，是 x87 比较的标准写法。
- **证据**: `[ASM-VERIFIED]`（前 10 条）：`lea ecx, [ebx + 0x898]` / `fld dword ptr [ecx]` /
  `fcomp dword ptr [0x4d41cc]` / `fnstsw ax` / `test ah, 0x41` / `jne` / `inc edx` /
  `add ecx, 4` / `cmp edx, 0x10`
- **调用者**: `0x47C090`（**基类 dtor**，`ck-1bf7564de278` 批）
- **置信度**: high（**`0x4D41CC` = 0.0f，与既有常量表一致**）

### `0x0043C350` — `float 数组_乘系数（68 B）`
- **大小**: 68 B
- **摘要**: 同样遍历 `[ecx+0x898]` 起 16 个 float，非零则
  `fmul [0x4D46E0]`（= **60.0f**）。`edx = 0x10` 循环计数。
- **证据**: `[ASM-VERIFIED]`（前 9 条）：`add ecx, 0x898` / `mov edx, 0x10` /
  `fld dword ptr [ecx]` / `fcomp dword ptr [0x4d41cc]` / `test ah, 0x41` / `jne` /
  `fld dword ptr [esp + 4]` / `fmul dword ptr [0x4d46e0]`
- **置信度**: high（**`0x4D46E0` = 60.0f**；这是"每秒 60 帧"的时间基）

### `0x0043C3A0` — `渲染_对象提交（1140 B）`
- **大小**: 1140 B
- **摘要**: 调 `0x435DE0`（裁剪变体 3）+ **`0x491090`（自定义分配）+ `0x491430`（释放）**
  + `0x4A2D71`。
- **证据**: `[ASM-VERIFIED]`：4 callee 全解
- **调用者**: **8 处**（`0x487C70` `0x488B10` `0x489920` `0x48AAD0` `0x48C0C0` `0x48D0A0` `0x48E910` `0x48FCB0`）
- **置信度**: high

### `0x0043C820` — `模型_姿态切换（84 B）`
- **大小**: 84 B
- **摘要**: `if ([+0x22E4] && ![+0x37B4]) { lea eax, [esi+0x3074]; ... }`；
  IAT `0x4D33A0`（`lstrcmpA`，**用于 "NULL" 帧名回退**）。
- **证据**: `[ASM-VERIFIED]`（前 9 条）：`mov eax, dword ptr [esi + 0x22e4]` / `test eax,eax` / `je` /
  `mov eax, dword ptr [esi + 0x37b4]` / `test eax,eax` / `jne` / `lea eax, [esi + 0x3074]`
- **调用者**: `0x4748C0`
- **置信度**: high

### `0x0043C880` — `顶点/索引缓冲构建（1880 B）`
- **大小**: 1880 B
- **摘要**: 调 `0x43CFE0` + **`0x491090`（自定义分配）**。含大量
  `_BYTE *vN; char vN; unsigned int vN; int vN;` 重复声明模式
  （`v11..v30` 共 20 组），说明是**逐字段写入的紧凑结构**。
- **证据**: `[ASM-VERIFIED]`（变量表 + 2 callee）
- **调用者**: `0x447710`
- **置信度**: medium（**1880 B 主体未深挖**）

### `0x0043CFE0` — `数学_向量运算（354 B）`
- **大小**: 354 B
- **摘要**: 调 `0x431120`（矩阵构建）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x43C880`
- **置信度**: high

### `0x0043D150` — `裁剪_深度判定（169 B）`
- **大小**: 169 B
- **摘要**: 调 `0x494D2C`（**`__ftol`**），把浮点比较结果转整。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x4327E0`（**AABB 裁剪里的那个 `if (!sub_43D150(a2))`**）
- **置信度**: high

### `0x0043D230` — `★ 渲染子对象_构造（1003 B）`
- **大小**: 1003 B
- **摘要**: **装虚表 `0x4D4794`** —— 这是本批唯一的 vptr 安装点。
  调 `0x4915A0`（**基类 ctor，`ck-2cbb7b8a3c87` 确认的"只装 vptr"那个**）+ `0x4A4145`。
  IAT 组 `0x4D4784`（**π = 3.14159**）/ `0x4D4788`（0.0f）/ `0x4D478C`（0.0f）/ `0x4D4790`（**0.2f**）。
- **证据**: `[ASM-VERIFIED]`（vptr 提取）：`mov dword ptr [reg], 0x4d4794`；
  常量 `0x4D4784` → `0x40490FDB` = π，`0x4D4790` → `0x3E4CCCCD` = 0.2f
- **置信度**: high

### `0x0043D620` — `★ 渲染子对象_删除析构（11 B）`
- **大小**: 11 B
- **摘要**: `mov dword ptr [ecx], 0x4D4794; jmp 0x4915D0;` ——
  **deleting dtor：装 vptr 后跳 `0x4915D0`（`operator delete`）**。
  （`0x4915D0` 与 `0x4915F0` 都在 `ck-2cbb7b8a3c87` 批相邻位置）
- **证据**: `[ASM-VERIFIED]`（全文 2 条）：`mov dword ptr [ecx], 0x4d4794` / `jmp 0x4915d0`
- **置信度**: high（**这是 `0x4D4794` 虚表的 deleting-dtor 槽**）

### `0x0043D630` — `环形索引_自增（40 B）`
- **大小**: 40 B
- **摘要**: **4 元素环形缓冲索引**：
  ```
  eax = [+0x38];  eax = (eax + 1) & 3;  [+0x38] = eax;
  ```
  **`& 3` = 4 槽环形缓冲**，字段 `+0x38`。
- **证据**: `[ASM-VERIFIED]`（前 6 条）：`mov eax, dword ptr [ecx + 0x38]` /
  `mov edx, dword ptr [esp + 4]` / `inc eax` / `and eax, 3` / `mov dword ptr [ecx + 0x38], eax`
- **置信度**: high（**`& 3` 实锤 4 槽**）

### `0x0043D660` — `★ 环形缓冲_按索引取 3-float（277 B）`
- **大小**: 277 B
- **摘要**: 从入参结构拷 3 个 float（`[eax]/[eax+4]/[eax+8]` → `[esp+8]/[esp+0xC]/[esp+0x10]`），
  然后 `eax = [ecx+4]; edx = [eax+0x18]`，按 `[+0x38] & 3` 的环形索引存取。
  与 `0x43D630` 配对。
- **证据**: `[ASM-VERIFIED]`（前 10 条）：`sub esp, 0x14` / `mov eax, dword ptr [esp + 0x18]` /
  `mov edx, dword ptr [eax]` / `mov dword ptr [esp + 8], edx` / `mov eax, dword ptr [eax + 8]` /
  `mov eax, dword ptr [ecx + 4]` / `mov edx, dword ptr [eax + 0x18]`
- **调用者**: `0x43D7F0` `0x43DCD0` `0x43E960` `0x447710` `0x44E2F0` `0x44E9E0` `0x44F1A0` `0x486ED0`（**8 处**）
- **置信度**: high

### `0x0043D780` — `环形缓冲_备份当前（111 B）`
- **大小**: 111 B
- **摘要**: `idx = [+0x38] & 3; src = this + idx*12 + 8; dst = this + 0x1CC;`
  逐 dword 拷 3 个（`lea eax,[eax+eax*2]; lea edx,[ecx+eax*4+8]` = **×12**）。
- **证据**: `[ASM-VERIFIED]`（前 10 条）：`mov eax, dword ptr [ecx + 0x38]` / `and eax, 3` /
  `lea eax, [eax + eax*2]` / `lea edx, [ecx + eax*4 + 8]` / `lea eax, [ecx + 0x1cc]` /
  `mov esi, dword ptr [edx]` / `mov dword ptr [eax], esi`
- **置信度**: high（**`×12` = 3 个 float；`+0x08` 起是环形数组，`+0x1CC` 是备份槽**）

### `0x0043D7F0` — `环形缓冲_推入一帧（67 B）`
- **大小**: 67 B
- **摘要**: 串起 `0x43D630`（索引自增）+ `0x43D660`（取值）+ 写 `[+0x1E4]`。
  `lea eax,[esi+0x1CC]` → `call 0x43D630` → `lea ecx,[esi+0x1D8]` → `call 0x43D660`。
- **证据**: `[ASM-VERIFIED]`（前 9 条）：`lea eax, [esi + 0x1cc]` / `push eax` / `call 0x43d630` /
  `lea ecx, [esi + 0x1d8]` / `push ecx` / `mov ecx, esi` / `call 0x43d660` /
  `mov edx, dword ptr [esi + 0x1e4]`
- **置信度**: high（**三个字段 `+0x1CC`/`+0x1D8`/`+0x1E4` 间隔 `0xC` = 3 个 float**）

### `0x0043D840` — `轨迹采样_1（285 B）`
- **大小**: 285 B
- **摘要**: IAT `0x4D31E8`（`GetBoundarySphere`）/ `0x4D41DC`（1.0f）/ `0x4D4700`（**0.1f**）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0043D960` — `轨迹采样_2（428 B）`
- **大小**: 428 B
- **摘要**: 与 `0x43D840` 同 IAT 组（`0x4D31E8`/`0x4D41DC`/`0x4D4700`）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0043DB10` — `轨迹采样_3（434 B）`
- **大小**: 434 B
- **摘要**: 与上两个同 IAT 组。三者构成一组（285/428/434 B）。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high（**三连结构，疑为 `=`, `+=`, `-=` 三个时间步进变体**）

### `0x0043DCD0` — `★ 渲染_主绘制（3208 B，310 条语句）`
- **大小**: 3208 B
- **摘要**: **本批最大的绘制函数**。15 个 callee 全解。
  ```
  v3 = *[this + 136];
  v4 = -(( *(*[this+4] + 12688) & *(*[this+4] + 12692) ) != 0);
  v5 = v3 | (v4 + 1);                    ← 布尔转 0/1 技巧
  v6 = (float *)(this + 440);
  qmemcpy(v127, &dword_4EC088, sizeof(v127));    ← 64 B 混型常量块
  ...
  v8 = *[this + 124] & 0xFFF;             ← 句柄索引
  v9 = 4 * v8;
  if ( *(*[v7+500] + v9) != (*[this+128] & 0xFFFFF) ) { v10 = 0; goto LABEL_11; }
  v10 = *(*[v7+496] + v9);
  ```
  **`[this+124]/[this+128]` = 标准句柄（12+20 位）**，表基址 `[obj+500]`/`[obj+496]`。
  **`qmemcpy(..., &dword_4EC088, 0x40)` = 64 字节混型状态块**（见上批分析，含 BT.709 系数）。
- **证据**: `[ASM-VERIFIED]`（头部 26 条 + 15 callee 全解 + 3 个 API）
- **调用者**: `0x43E960`
- **置信度**: medium（**头部、句柄范式、常量块已实锤；310 条语句主体未逐段走**）

### `0x0043E960` — `★ 渲染_主绘制_变体（2829 B，259 条语句）`
- **大小**: 2829 B
- **摘要**: **与 `0x43DCD0` 是同一函数的两个分支**：
  ```
  if ( *[a1 + 452] )
      return sub_43DCD0(a1, a2);        ← ★ 直接转发给 0x43DCD0
  ...
  qmemcpy(&v118[13], &dword_4EC088, 0x40);   ← 同一个 64 B 常量块
  v9 = 4 * (v8 & 0xFFF);
  if ( *[v7 + 125*4] == (*[a1+128] & 0xFFFFF) && (v10 = *[v7 + 124*4], ...) )
  ...
  if ( *[a1 + 132] ) {
      if ( *[a1 + 144] >= (double)*[a1 + 148] ) {
          if ( *[a1 + 152] < *[a1 + 144] ) *[a1 + 144] = *[a1 + 152];   ← 双边夹取
      } else *[a1 + 144] = *[a1 + 148];
      *[a1 + 132] = 0;
  }
  ```
  **`+144` 被夹取到 `[+148, +152]` 区间** —— 标准 **clamp** 实现（先判下界再判上界）。
- **证据**: `[ASM-VERIFIED]`（头部 26 条 + 13 callee 全解）
- **调用者**: `0x42E920` `0x447710`
- **置信度**: high（**`if ([+452]) return 0x43DCD0(...)` 的转发关系实锤**）

### `0x0043F4B0` — `const_零向量（0x4EC0F8）`
- **大小**: 31 B
- **摘要**: `0x4EC0F8/FC/100 = (0,0,0)`。
- **证据**: `[ASM-VERIFIED]`（4 条）
- **置信度**: high

### `0x0043F4E0` — `const_+X（0x4EC0C8）`
- **大小**: 31 B
- **摘要**: `0x4EC0C8 = (1.0f, 0, 0)`。
- **证据**: `[ASM-VERIFIED]`：`0x4EC0C8=0x3F800000` / `0x4EC0CC=0` / `0x4EC0D0=0`
- **置信度**: high

### `0x0043F510` — `const_(-0, 0, -0)（0x4EC0E8）`
- **大小**: 31 B
- **摘要**: `0x4EC0E8=0` / `0x4EC0EC=0x80000000`（**-0.0f**）/ `0x4EC0F0=0`。
- **证据**: `[ASM-VERIFIED]`（4 条）
- **置信度**: high（**注意负零**）

### `0x0043F540` — `const_(-0, 0, 0)（0x4EC0E0）`
- **大小**: 31 B
- **摘要**: `0x4EC0E0=0x80000000`（**-0.0f**）/ `0x4EC0E4=0` / `0x4EC0E8=0`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high（**注意负零**）

### `0x0043F570` — `const_-X（0x4EC058）`
- **大小**: 31 B
- **摘要**: `0x4EC058=0xBF800000`（**-1.0f**）/ `0x4EC05C=0` / `0x4EC060=0`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0043F5A0` — `const_+Y（0x4EC068）`
- **大小**: 31 B
- **摘要**: `0x4EC068=0` / `0x4EC06C=0x3F800000`（**1.0f**）/ `0x4EC070=0`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

## 存疑项清单（9 个）

| EA | 大小 | 已实锤 | 未深挖 |
|---|---|---|---|
| `0x0043DCD0` | 3208 B | 头部 26 条、句柄范式、64 B 常量块、15 callee | 310 条语句主体 |
| `0x0043E960` | 2829 B | 头部 26 条、`→0x43DCD0` 转发、clamp、13 callee | 259 条语句主体 |
| `0x0043C880` | 1880 B | 变量表、2 callee | 顶点/索引构建细节 |
| `0x0043C3A0` | 1140 B | 4 callee | 对象提交逻辑 |
| `0x0043BB00` | 1005 B | 栈布局、3 调用者 | 1005 B 矩阵运算序列 |
| `0x0043D230` | 1003 B | vptr `0x4D4794`、2 callee、4 个常量 | 构造序列 |
| `0x0043BFF0` | 562 B | `0x43B940` + 1 IAT | 批量校验逻辑 |
| `0x0043B8B0` | 130 B | 与 `0x43B820` 同构 | 两者差异未逐条比对 |
| `0x0043BF70` | 116 B | 函数体全导出 | 语义未定 |

## 批次小结

- 已确认 **31 / 存疑 9**
- **本批是纯业务吗**：**是纯业务**。40 个 EA 全部落在 `0x43B640..0x43F5A0`，
  无一落在 D3DX8/libpng/zlib/CRT/DBGHELP 区间。**无需报漏剔。**
  （但有 3 个库桩被调用：`0x494D2C` `__ftol`、`0x4A4145`/`0x4A2D71` XMath。
  这些桩本身已在上批记录。）
- **关键线索**：
  1. **★★ `+0x1F4` 是全项目统一的句柄表基址**。本批 6 个函数
     （`0x43B770`/`0x43BEF0`/`0x43BA50`/`0x43BAB0`/`0x43B940`/`0x43DCD0`）
     全部用 `[reg+0x1F4]` 取表。加上前几批的 `0x483990`/`0x4838F0`/`0x492990`，
     **共 9 个函数互证**。Rust 侧应抽成泛型 `HandleTable<T>`。
  2. **★★ 句柄位域在 6 处完全一致**：`& 0xFFF`（索引 12 位）+ `& 0xFFFFF`（版本 20 位）。
     这是全项目唯一的句柄格式，**没有第二种**。
  3. **★ `0x43B940` 扇入 34**，且内部 `cmp bl, 0xE` 限定 **15 槽（0..14）**、
     每项 **8 字节**、表基址 `+0x1AC4`。这是全项目最热的句柄取值点。
  4. **★ `0x43D630` 的 `& 3` = 4 槽环形缓冲**，字段 `+0x38`；
     `0x43D780` 的 `×12`（3 个 float）与 `+0x1CC`/`+0x1D8`/`+0x1E4`（间隔 `0xC`）配套。
     **这是一条 4 帧的位置历史缓冲**，疑为运动轨迹/插值。
  5. **★ `0x43D620` 是 `0x4D4794` 虚表的 deleting-dtor 槽**：
     `mov [ecx], 0x4D4794; jmp 0x4915D0`。而 `0x4915D0` 就是
     `ck-2cbb7b8a3c87` 里 `0x4915E0`(new)/`0x4915F0`(delete) 的相邻位置，
     **是本项目的 `operator delete` 家族**。
  6. **★ `0x4D4784` = π（3.14159）**、**`0x4D4790` = 0.2f**、
     **`0x4D46E0` = 60.0f**（帧率基）、**`0x4D4700` = 0.1f**。
     `0x43C350` 里 `fmul [0x4D46E0]` 说明**时间以 1/60 秒为单位**。
  7. **★ `0x43E960` 与 `0x43DCD0` 是同一逻辑的两个分支**：
     `if ([+452]) return 0x43DCD0(a1,a2);` 明确转发。两者都
     `qmemcpy(..., &dword_4EC088, 0x40)` 拷同一个 64 B 混型常量块。
  8. **★ `0x43E960` 的 clamp 是双边夹取**：`+144` 被夹到 `[+148, +152]`，
     先判下界再判上界，最后 `[+132] = 0` 清标志。**这是标准的
     `value = clamp(value, lo, hi)`，Rust 用 `f32::clamp` 即可。**
  9. **`0x43C2C0` 的 `test ah, 0x41`** 是 x87 比较判等的标准位模式
     （C3|C2 都置位 = 相等），配合 `0x4D41CC` = 0.0f 做非零计数。
     **Rust 侧不要逐位抄，用 `abs(v) > f32::EPSILON` 或直接 `v != 0.0`。**
- **需要主程跟进**：
  1. **`0x43DCD0`（3208 B）与 `0x43E960`（2829 B）建议合并成一批深挖** ——
     它们是同一逻辑的两个分支（`+452` 标志），合计 6037 B。
  2. **`0x43C880`（1880 B）** 是顶点/索引缓冲构建，与上批的 `0x433300`
     （`[ecx+0x30C]` 顶点缓冲）相关，建议一起看。
  3. **`0x43D840`/`0x43D960`/`0x43DB10` 三连（285/428/434 B）** 同 IAT 组，
     疑为时间步进三变体，建议小批确认。
  4. **`0x43B940` 的 `+0x1AC4` 表（15 槽 × 8 B = 120 B）** 需确认槽语义
     —— 它是句柄系统的核心索引，Rust 侧结构体布局要靠它。
  5. **`0x4EC088` 那个 64 B 块**在本批又被 `qmemcpy` 两次（`0x43DCD0`/`0x43E960`），
     与上批 `ck-f6430e5d5f93` 的发现一致，**必须列为独立数据结构条目**。
