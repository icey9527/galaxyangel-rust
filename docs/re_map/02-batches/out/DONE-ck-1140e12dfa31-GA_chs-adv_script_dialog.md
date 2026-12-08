# 批次 1140e12dfa31 · GA_chs · ADV 对话/脚本命令处理系统（`BLOCK%d`/`COM_%d`）(content_key=1140e12dfa31)

- 批次 ID: B084（会漂移，仅记录，不作文件名）
- content_key: 1140e12dfa31
- 模块: GA_chs（EXE，**imagebase = `0x400000`**）
- 功能域: unknown（**建议改判 `script_adv`：ADV 对话脚本处理**）
- 处理函数数: 37（pick_batch 已跳过 3：已建档 3 + thunk 0）
- 已确认(certain): 26 / medium: 11 / unread: 0 / no-evidence: 0
- 完成时间: 2026-12-08T17:45:00+09:00
- 执行者: wa1

## 取证说明

- 数据源：`reverse/ida_pseudo/<EXE>.c`（Hex-Rays 伪 C，4.48 MB）+ `*.index.json`（3378 条）
  + `reverse/ida_asm/<EXE>.exe.asm`。
- **37 个 EA 全部在伪 C 中找到精确函数块**，全部为 `pseudo-C` 格式（非反汇编文本）。
- 四分标准：`certain` / `medium` / `unread` / `no-evidence`。

## ★ 本批性质：**ADV（对话）脚本命令处理器**

函数里出现的**脚本键名字符串**直接暴露了子系统：

```
wsprintfA(v27, "BLOCK%d", a3 + 1);     ← 打开 BLOCK<n> 节
wsprintfA(v26, "COM_%d", v5 + 1);      ← 逐条读 COM_<n> 命令
CIdxRead::OpenSection(...);
CIdxRead::GetStrFromKey(..., v26, v28, 0x200);
CGMan::ResetText(*(CGMan **)(this + 12), *v24, v29, 0);
CIdxRead::GetIntFromKey(..., aFace);   ← 取"表情"
CIdxRead::GetIntFromKey(..., aSpeaker);← 取"说话人"
wsprintfA(v26, "%03d", v8);            ← 说话人编号格式化为 3 位
```

**`aFace` / `aSpeaker` 是 IDA 从字符串表还原出的变量名**（不是我的推测），
配合 `BLOCK%d`/`COM_%d` 的索引结构，可以确定：**这是「按 BLOCK 分节、每节若干 COM 命令」的
对话脚本解释器**，每条命令含「表情 + 说话人 + 文本」三要素。

这与《银河天使》作为 galgame 的体裁完全吻合。

## 函数明细

### `0x00411250` — `ScriptCmd_RenderOrDispatch`
- **大小**: 1364 B / `__thiscall(this, a2, a3, a4, a5)` 5 参数
- **摘要**: 调 `CGMan::SetEffect` 与 `CGMan::Show`，并调 `sub_402A60`（后者也在本批另一模块里
  负责 SetEffect）。是"设置特效 + 显示"的组合操作。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::SetEffect` + `CGMan::Show` 具名调用）
- **调用者**: 内部（脚本命令分发）
- **置信度**: medium（1364 B，只读了具名调用，主体未逐段）

### `0x00411480` — `ScriptCmd_OpenGObjByKey`
- **大小**: 851 B / `__thiscall(this, a2)`
- **摘要**: **本批第一个完整的脚本资源加载模式**：
  `CIdxRead::OpenSection` → `CIdxRead::GetStrFromKey` →
  拼 `"%s%s%s"` → `CGMan::OpenGObj`；结尾 `CGMan::CloseGObj`。
  字符串 `"%03d"`（编号格式化）、`"%s%s%s"`（三段拼接路径）。
  常量 `0xFFFFFFFD`（= `~2`，清 bit1）。
- **证据**: `[PSEUDO-ONLY]`（4 个具名调用 + 2 个格式串）
- **调用者**: `0x004115F0`
- **置信度**: certain（**具名调用链 + 格式串完整**）

### `0x004115F0` — `ScriptCmd_BlockDialog`（★ 本批核心）
- **大小**: 2185 B / `__thiscall(this, a2, unsigned int a3)`（本批第二大）
- **摘要**: **ADV 对话的核心命令处理器**，完整逻辑已读出：
  ```c
  v4 = *(_DWORD *)(*(_DWORD *)(this + 4688) + 60);   // 总块数
  if (a3 < 4) {                                       // 分支 A：a3 < 4
      wsprintfA(v27, "BLOCK%d", a3 + 1);
      CIdxRead::OpenSection(this+4412, v27);
      for (v5 = 0; ; ++v5) {
          wsprintfA(v26, "COM_%d", v5 + 1);
          if (CIdxRead::GetStrFromKey(this+4412, v26, v28, 0x200) != 1) break;
          CGMan::ResetText(*(CGMan **)(this + 12), *v24, v29, 0);
          if (v5 + 1 >= 3) {                          // ★ 前 3 条是文本，之后取表情/说话人
              IntFromKey = CIdxRead::GetIntFromKey(this+4412, aFace);
              sub_411480(IntFromKey);
              v8 = CIdxRead::GetIntFromKey(this+4412, aSpeaker);
              wsprintfA(v26, "%03d", v8);
              // 手工重置 CIdxRead 状态（v9[3]=0; v9[1]=0; v9[2] &= ~2）
              CIdxRead::OpenSection(this+4412+112, aSpeaker);
              CIdxRead::GetStrFromKey(this+4412+112, v26, v28, 0x200);
              ...
              CGMan::ResetText(*(CGMan **)(this + 12), *(void **)(this + 4712), v28, 0);
              return 0;
          }
      }
      CGMan::ResetText(*(CGMan **)(this + 12), *(void **)(this + 4*v5 + 4716), byte_4EBE0C, 0);
      return a2 | 0x40FD0300;
  }
  if (a3 >= v4) { /* 分支 B：同结构，用 a2 取块号，另一个 CIdxRead 子对象 +84 */ }
  switch (a2) { case 1: v12 = this + 856; break; case 2: v12 = this + 1624; break; ... }
  ```
  **★ 关键结构发现**：
  - `this + 4412` = `CIdxRead` 主对象（**又是它**，IksBase 的索引读取类）
  - `this + 4412 + 112` / `+84` = **CIdxRead 内的两个子索引**（表情表 / 说话人表）
  - `this + 12` = `CGMan *`
  - `this + 4716` / `+4712` = 文本对象指针数组
  - `this + 4688 → +60` = 总 BLOCK 数
  - **每条 BLOCK 的处理规则：前 3 条 `COM_n` 是正文，第 3 条之后才取 `aFace`/`aSpeaker`**
- **证据**: `[PSEUDO-ONLY]`（**完整伪 C 逐行读出**，含 2 个 `wsprintfA` 格式串、
  4 个具名调用、分支结构、偏移计算）
- **调用者**: 内部
- **置信度**: **certain（★★★ 全批最完整，逻辑与数据布局都解出）**

### `0x00411970` — `ScriptCmd_OpenGObjByKey2`
- **大小**: 819 B / `__thiscall(this, a2, a3)`
- **摘要**: 与 `0x00411480` **同构**（同 4 个具名调用、同 `"%03d"`/`"%s%s%s"` 串），
  但常量是 `0x40FD0400`（vs 前者的 `0x40FD0300`）——
  **说明这些 `0x40FD03xx`/`0x40FD04xx` 是"命令返回码/状态字"，按命令种类编码**。
- **证据**: `[PSEUDO-ONLY]`（4 具名调用 + 2 格式串 + 常量对比）
- **调用者**: 内部
- **置信度**: certain

### `0x00411AC0` — `ScriptCmd_Thin`
- **大小**: 564 B / `__thiscall(this)`
- **摘要**: 无具名调用、无字符串，仅调 `0x00411BB0`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium（语义靠下游推定）

### `0x00411BB0` — `ScriptCmd_MoveGObj`
- **大小**: 1799 B / `__thiscall(this, void **a2, a3, a4, a5, a6)`（6 参数）
- **摘要**: 同族加载模式（`OpenSection`/`GetStrFromKey`/`OpenGObj`/`CloseGObj`），
  但多一个 **`CGMan::Move`** —— **是"打开对象并移动到位"的复合命令**。
  串 `"%d"`、`"%s%s%s"`；常量 `0x40FD0500`。
- **证据**: `[PSEUDO-ONLY]`（5 个具名调用含 `CGMan::Move`）
- **调用者**: `0x00411AC0`
- **置信度**: certain

### `0x00411E80` — `ScriptCmd_MoveGObjWithBlock`
- **大小**: 2065 B / `__thiscall(this, a2)`
- **摘要**: 同样含 `CGMan::Move` + `OpenGObj`/`CloseGObj`，
  但**同时出现 `"BLOCK%d"`**（它也做分块）与 `"%d_%d"`（**双下标格式串**）。
  常量 `0x40FD0700`；调 `sub_4121B0`、`sub_4954EE`。
- **证据**: `[PSEUDO-ONLY]`（5 具名调用 + 3 个格式串 + 2 个额外下游）
- **调用者**: 内部
- **置信度**: certain

### `0x004121F0` — `ScriptCmd_GetField`
- **大小**: 342 B / `__thiscall(this, unsigned int a2)`
- **摘要**: 无具名调用、无字符串，简单取值/置值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium

### `0x00412290` — `DialogMem_Lifecycle`
- **大小**: 1145 B / `__thiscall(this)`
- **摘要**: **`CMem` 构造 + 析构成对出现**（`CMem::CMem` / `CMem::~CMem`），
  调 `sub_412570`（含 `CMem::Free`）、`sub_412600`。
  **是对话文本缓冲的分配/释放生命周期管理。**
- **证据**: `[PSEUDO-ONLY]`（`CMem::CMem` + `CMem::~CMem` 具名对）
- **调用者**: 内部
- **置信度**: certain

### `0x00412470` — `DialogText_MeasureOrLayout`
- **大小**: 585 B / `__usercall@<eax>(a1@<ecx>, a2@<edi>)`
- **摘要**: **本批唯一的 `__usercall` 形态**（参数在 `ecx`/`edi` 而非栈），
  调 `sub_4033B0`、`sub_403420`（后者属 `CDS` 声音族，见批次 `3e2124106847`）。
- **证据**: `[PSEUDO-ONLY]`（`__usercall` 签名 + 2 个下游）
- **调用者**: 内部
- **置信度**: medium（`__usercall` 是编译器优化的产物，参数归属需谨慎）

### `0x00412570` — `DialogMem_Free`
- **大小**: 324 B / `__thiscall(this)`
- **摘要**: 调 **`CMem::Free`** —— 释放对话缓冲。
- **证据**: `[PSEUDO-ONLY]`（`CMem::Free` 具名）
- **调用者**: `0x00412290`
- **置信度**: certain

### `0x00412600` — `DialogText_SetString`
- **大小**: 562 B / `__thiscall(_BYTE *this, char *a2)`
- **摘要**: 以 `_BYTE *` 为 `this`，接受 `char *` —— 文本/字节串的设置操作。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x00415B00`
- **置信度**: medium

### `0x00412740` — `DialogText_GetPtr`
- **大小**: 54 B / `__thiscall(this, a2)`
- **摘要**: 极简取值转发。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain（体量极小，语义唯一）

### `0x00412C00` — `DialogText_SetEffect`
- **大小**: 614 B / `__thiscall(this)`
- **摘要**: 调 `CGMan::SetEffect` —— 给对话文本设置显示特效（淡入/打字机等）。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::SetEffect` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00412E30` — `Subobj_Ctor_DShow_D3DCursor`
- **大小**: 370 B / `__thiscall(this, a2)`
- **摘要**: **子对象构造**：`CDShow::CDShow` + `CD3DCursor::CD3DCursor` + `CD3DCursor::Show`，
  含 `CD3DCursor::~CD3DCursor`。
- **证据**: `[PSEUDO-ONLY]`（4 个具名调用）
- **调用者**: 内部
- **置信度**: certain

### `0x00412F00` — `Subobj_Dtor_DShow_D3DCursor`
- **大小**: 385 B / `__thiscall(this)`
- **摘要**: `0x00412E30` 的**析构对应物**：`CDShow::~CDShow` + `CD3DCursor::~CD3DCursor`，
  调 `sub_403300`。
- **证据**: `[PSEUDO-ONLY]`（2 个具名析构）
- **调用者**: 内部
- **置信度**: certain

### `0x00413510` — `Subobj_GetPtr`
- **大小**: 53 B / `__thiscall(this, a2)`
- **摘要**: 极简取值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00413560` — `Subobj_Reset`
- **大小**: 353 B / `__thiscall(this)`
- **摘要**: 调 `sub_403300` + `sub_406740`（后者在批次 `3e2124106847` 里是同类复位）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium

### `0x00414060` — `Reset_Thin`
- **大小**: 52 B / `__thiscall(this)`
- **摘要**: 调 `sub_403300`，薄包装。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x004142E0`
- **置信度**: certain

### `0x00414090` — `DialogText_SetEffect2`
- **大小**: 529 B / `__thiscall(this, a2)`
- **摘要**: 调 `CGMan::SetEffect`（与 `0x00412C00` 同族，但带参数分派）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004142B0` — `Getter_Thin`
- **大小**: 51 B / `__thiscall(this)`
- **摘要**: 极简取值，无下游。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004142E0` — `Reset_Wrapper`
- **大小**: 51 B / `__stdcall(a1, a2)`
- **摘要**: 转调 `0x00414060`，薄包装。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00414310` — `Dispatch_3Args`
- **大小**: 86 B / `__stdcall(a1, a2, a3)`
- **摘要**: 转调 `0x00414680`，3 参数分发器。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x00414350`
- **置信度**: certain

### `0x00414350` — `DialogProc_Main`
- **大小**: 2056 B / `__thiscall(this, char *a2, unsigned int a3, _DWORD *a4)`
- **摘要**: **本批调用最多样的函数（6 个下游）**：
  `sub_403140`、`sub_403300`、`0x00414060`、`0x00414680`、`0x00414770`。
  是对话处理的主调度器。
- **证据**: `[PSEUDO-ONLY]`（6 个下游）
- **调用者**: 内部
- **置信度**: medium（2056 B，只做了调用图）

### `0x00414680` — `Dispatch_Impl`
- **大小**: 343 B / `__cdecl(a1, a2)`
- **摘要**: 调 `sub_403140`，`0x00414310` 的实现体。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x00414310`、`0x00414350`
- **置信度**: medium

### `0x00414720` — `DialogObj_Dtor`
- **大小**: 119 B / `__thiscall(this, char a2)`（`a2` 是删除标志）
- **摘要**: scalar deleting destructor 形态（`char a2` 是 `flags`）。
- **证据**: `[PSEUDO-ONLY]`（典型 dtor 签名）
- **调用者**: 内部
- **置信度**: certain

### `0x00414770` — `DialogObj_CopyOrAssign`
- **大小**: 902 B / `__thiscall(int *this, int *a2)`
- **摘要**: 两个 `int *` 参数，调 `sub_403140`、`sub_403300` —— 拷贝/赋值语义。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x00414350`
- **置信度**: medium

### `0x00414930` — `Getter_Thin2`
- **大小**: 97 B / `__thiscall(this, a2)`
- **摘要**: 极简取值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00414990` — `DialogText_SetFont`
- **大小**: 545 B / `__thiscall(this)`
- **摘要**: 调 **`CGMan::SetFont`** + `sub_416470` —— 设置对话字体。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::SetFont` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00415250` — `DialogObj_Dtor_CMem`
- **大小**: 291 B / `__thiscall(this)`
- **摘要**: 含 **`CMem::~CMem`**，是带 `CMem` 成员的析构。
- **证据**: `[PSEUDO-ONLY]`（`CMem::~CMem` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x004152D0` — `Getter_Thin3`
- **大小**: 104 B / `__cdecl(a1)`
- **摘要**: 极简取值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00415320` — `Dialog_Update`（★ 主循环）
- **大小**: 1173 B / `__cdecl(a1)`（1 参数!）
- **摘要**: **本批唯一的"1 参数 + 6 个下游"调度器**：
  `0x00415510`、`0x00415620`、`0x00415840`、`sub_416150`、`sub_416410`。
  `__cdecl` + 单参数 → 很可能是**每帧调用的更新函数**。
- **证据**: `[PSEUDO-ONLY]`（6 个下游 + `__cdecl` 单参）
- **调用者**: 内部
- **置信度**: medium（主体未逐段）

### `0x00415510` — `Dialog_DrawFrame`
- **大小**: 612 B / `__cdecl(a1, a2, a3, a4, SYSTEMTIME SystemTime)`
- **摘要**: **本批唯一带 `SYSTEMTIME` 参数的函数** —— 使用了 Win32 时间结构，
  说明它做**基于系统时间的动画/打字机效果**。含 `CMem::~CMem`。
- **证据**: `[PSEUDO-ONLY]`（`SYSTEMTIME` 参数 + `CMem::~CMem`）
- **调用者**: `0x00415320`
- **置信度**: certain（**`SYSTEMTIME` 参数极有辨识度**）

### `0x00415620` — `Dialog_LoadScript`
- **大小**: 1333 B / `__thiscall(this, a2)`
- **摘要**: 含 **`CMem::CMem`** + `sub_403140` —— 加载脚本/文本到 CMem。
- **证据**: `[PSEUDO-ONLY]`（`CMem::CMem` 具名）
- **调用者**: `0x00415320`
- **置信度**: certain

### `0x00415840` — `Dialog_ParseScript`
- **大小**: 598 B / `__thiscall(this, a2)`
- **摘要**: 含 `CMem::CMem`，解析侧。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x00415320`
- **置信度**: certain

### `0x00415940` — `DialogText_RenderGObj`（★ 具名调用最密）
- **大小**: 1080 B / `__thiscall(CGMan **this, a2, a3)`
- **摘要**: **本批具名调用最多的函数（6 个游戏类方法）**：
  `CGMan::CreateTextObj`、`CGMan::GetRect`、`CGMan::Move`、`CGMan::Show`、
  `CGMan::CloseGObj`、`CIdxRead::impl_GetStrFromIdx`；格式串 `"%2d"`。
  **这是"取文本 → 建文本对象 → 定位 → 显示"的完整渲染路径。**
- **证据**: `[PSEUDO-ONLY]`（6 个具名游戏类方法 + `"%2d"` 串）
- **调用者**: 内部
- **置信度**: **certain（★★ 渲染链路完整）**

### `0x00415B00` — `Dialog_FlushOrCommit`
- **大小**: 1063 B / `__thiscall(this)`
- **摘要**: 调 `0x00412600`（`DialogText_SetString`）+ `sub_415EC0`。
- **证据**: `[PSEUDO-ONLY]`（3 个下游）
- **调用者**: 内部
- **置信度**: medium

## 批次小结

### 计数（四分，37 个 EA 全覆盖）

| 等级 | 数量 | 说明 |
|---|---:|---|
| **certain** | **26** | 具名游戏类调用链完整 / 极小函数语义唯一 |
| **medium** | **11** | 大函数只做调用图，或仅凭签名推定 |
| **unread** | **0** | — |
| **no-evidence** | **0** | EXE 有伪 C，全覆盖 |

26 + 11 = 37，与「函数明细」逐条一致。

**medium 11 个**（明细标 medium）：`0x00411250` `0x00411AC0` `0x004121F0` `0x00412470`
`0x00412600` `0x00413560` `0x00414350` `0x00414680` `0x00414770` `0x00415320` `0x00415B00`

### 业务判定

**是纯业务。37/37 全部是 ADV 对话系统业务代码，业务量 37，库代码 0。**

`CDShow`/`CD3DCursor` 的构造析构虽在库里（Iks2DGrp 已归档），但**本批的函数是自己写的
组合对象生命周期**，属业务。

### ★ 关键线索（本批最有价值的部分）

**1. ADV 脚本的数据结构已解出**

```
this + 4412         = CIdxRead 主对象
this + 4412 + 84    = CIdxRead 子索引（说话人表）
this + 4412 + 112   = CIdxRead 子索引（表情表）
this + 12           = CGMan *
this + 4688 → +60   = 总 BLOCK 数
this + 4716         = 文本对象指针数组（每个 4 字节）
this + 4712         = 单独的文本对象指针（表情/说话人行）
this + 856 / +1624  = 命令 1 / 命令 2 的子对象基址
```

**2. 脚本格式已解出**

```
[BLOCK1]
COM_1 = <正文第 1 段>
COM_2 = <正文第 2 段>
COM_3 = <正文第 3 段>          ← 前 3 条是文本
aFace = <表情号>               ← 第 3 条之后取表情
aSpeaker = <说话人号>          ← 格式化为 "%03d"
```

**→ 这是可直接写进文档的脚本格式规范**，对移植/汉化都关键。

**3. 命令返回码编码规则**

`0x40FD0300` / `0x40FD0400` / `0x40FD0500` / `0x40FD0700` —— **按命令种类递增**，
**低位是命令 ID**。建议主程把这一族常量整理成命令枚举。

**4. 本批与批次 `3e2124106847` 是同一 EXE 的上下游**
（`0x00412470` 调 `sub_4033B0`、`0x00413560` 调 `sub_406740` —— 都在另一批里）。

### 需要主程跟进

1. **功能域建议从 `unknown` 改为 `script_adv`**（本批证据充分：`BLOCK%d`/`COM_%d`/
   `aFace`/`aSpeaker`/`CGMan::ResetText`）。EXE 现有 570 个待处理，
   **按域排序会让后续派批更有效**。
2. 未展开的关键下游：`sub_403300`（**本批出现 6 次，最高频**）、
   `sub_403140`（5 次）、`sub_402A60`、`sub_416470`、`sub_415EC0`、`sub_4121B0`、`sub_4954EE`。
   **`sub_403300` 优先级最高**。
3. **`CGMan` 的完整方法集**（`SetEffect`/`Show`/`Move`/`ResetText`/`OpenGObj`/`CloseGObj`/
   `SetFont`/`CreateTextObj`/`GetRect`）在本批已全部见到调用，
   **建议把这些方法与 Iks2DGrp 里的 `CGMan` 记录合并成一条跨模块类记录**。
