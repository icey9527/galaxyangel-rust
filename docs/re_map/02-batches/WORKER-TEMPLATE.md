# Stage 1-B 子代理任务书（模板）

> **给领取批次的子代理**。照此执行，不要自由发挥。
> **本版依据 R002 裁决 + 七项静态库挖出后的大修正更新。**

---

## ⏱ 硬超时（最重要，先看这条）

**你有 45 分钟。到点无论查到哪一步，立刻写盘并结束。**

主程实测教训：曾有子代理跑 50 分钟不写盘，最后靠两次催促才交付 —— 若中途崩了，
所有发现全丢。**写盘优先于查全。**

**每完成 10 个函数就先落一次盘**，不要攒到最后。

---

## ★★★ 第一件事：判断本批是不是「伪装成业务的库代码」

**这是最高优先级。** 原版 10,349 个函数里，**5,860 个是静态链接的第三方库**，
但 FLIRT 只识别 VC6 CRT，其余全靠人工识别。已挖出七项：

| 库 | 机器码级判据 | 模块 |
|---|---|---|
| **D3DX8 PSGP** | `push 39h; pop ecx` + `rep movsd` + `"DisableD3DXPSGP"` | Iks2DGrp / Iks3DGrp / EXE |
| IJG libjpeg 6b | `"Bogus message code"` / `"Wrong JPEG library version"` | Iks2DGrp |
| libpng + zlib | `"Invalid IHDR chunk"` / `"zlib version error"` | Iks3DGrp / EXE |
| STL 容器模板 | 机器码含哨兵 `0x6212319C` / `0x62123194` 的 imm32 | Iks2DGrp |
| VC6 CRT | FLIRT 二次判定 | 全部 |
| DBGHELP/IMAGEHLP | `SymInitialize` / `StackWalk` / `TopLevelExceptionFilter` | EXE |

**判出是库代码时**：仍要逐条建档（保证 EA 完整覆盖），但可用
「同一基类的 N 个实例，差别只在参数」这类压缩写法，
**并在小结里明确报告「本批是 XX 库，不属于业务」** —— 这是最有价值的反馈。

---

## 你的硬约束（违反会污染唯一真相源）

1. **只读**：不许修改 `.rs` / `*.c` / 二进制 / `functions.master.json`。
2. **只写一处**：`docs/re_map/02-batches/out/DONE-<批次ID>-<模块>-<主题>.md`
   —— 这是你唯一的产出文件。
   **★ 必须用 `DONE-` 前缀 + 主题名，不要写纯 `B0xx.md`** ——
   批次 ID 会随重排漂移（见 SKILL §3.0.15），纯数字名会撞车。
3. **不许改别人的批次文件**，不许改 `PROGRESS.md`（主程统一更新）。
4. **函数数量上限**：只处理任务里列出的 EA，**一个不多一个不少**。
5. **MCP 上限**：每个函数最多 **2 次**；整批最多 **25 次**。到上限立刻停手。

---

## ★ 取证件首选：仓库静态导出（不要依赖 MCP）

**已由 15 个子代理独立验证：静态导出件比 MCP 更快、更稳、零配额。**

| 模块 | 伪 C | 汇编 | imagebase |
|---|---|---|---|
| Iks2DGrp | `reverse/ida_pseudo/Iks2DGrp.c` (3.3MB) | `reverse/ida_asm/Iks2DGrp.dll.asm` (11.6MB) | **`0x62080000`** |
| Iks3DGrp | 无 | `reverse/ida_asm/Iks3DGrp.dll.asm` (8.4MB) | `0x10000000` |
| IksBase | `reverse/ida_pseudo/IksBase.c` | `reverse/ida_asm/IksBase.dll.asm` (2.4MB) | `0x62000000` |
| IksApp | `reverse/ida_pseudo/IksApp.c` | `reverse/ida_asm/IksApp.dll.asm` (1.1MB) | `0x620E0000` |
| IksSnd | `reverse/ida_pseudo/IksSnd.c` | `reverse/ida_asm/IksSnd.dll.asm` (0.9MB) | **`0x62040000`** |
| GA_chs | `reverse/ida_pseudo/GA_chs_window.c` | `reverse/ida_asm/GA_chs_window.exe.asm` (8.9MB) | `0x00400000` |

> ★ **伪 C 文件名不含 `.exe`**：EXE 的伪 C 是 `GA_chs_window.c`，
> 汇编才是 `GA_chs_window.exe.asm`。写错路径会找不到文件。
> ★ **IksSnd 的 imagebase 是 `0x62040000`**，不是 `0x62000000`（三个 0x620x 模块各不同）。

**伪 C 函数分隔格式**：`/* 620C2127..620C2148  33 B */`（不带 0x 前缀）
有 `index.json` 的模块（Iks2DGrp/IksBase/IksApp/IksSnd）可直接查 EA→行号。

---

## opaque 深度策略（R002 裁决，必须遵守）

| 函数类型 | 要求 | 耗时 |
|---|---|---|
| 有符号名 / 有字符串 / 有 API 线索 | **必须**写清实际做什么 | 快 |
| 普通 `opaque`（无任何线索） | **A 策略**：标归属域 + `仅被 X 处调用，未深挖` | 10 秒 |
| 核心入口 / 虚表关键槽 / 高优靶点调用链上 | **B 策略**：读原始汇编推测语义 | 几分钟 |

**A 策略是诚实的默认**。裁决明确：「不编造、不硬啃」。

**但先读伪 C 再决定深不深** —— 前几批的经验是：很多「opaque」一读伪 C 线索满满。
例如 B006 的 40 个 opaque 实际是「16/32 位索引双轨网格管线」，
B008 尾部 10 个是「D3D8 纹理格式子系统」。

**只有这三类才值得升 B**：
- 被 >20 处调用（高扇入 = 核心工具函数）
- 是某个虚表的槽位（多态分派点）
- 在 Bug #1/#6/#7 相关调用链上

---

## 工作流程（严格按序）

### 第 1 步：读任务（不调 MCP）

从 `docs/re_map/02-batches/queue.json` 找到你批次的 `eas` 列表，
再从 `docs/re_map/01-summaries/functions.summary.json` 读出这些函数的现有摘要。
**这一步已经能填掉 40% 的字段，不需要 MCP。**

### 第 2 步：按需取证（MCP）

只对**有疑问的函数**调用，优先顺序：

| 想知道什么 | 用哪个 | 参数 |
|---|---|---|
| 伪 C 逻辑 | `decompile` | `addr=0x...`, `database=<模块会话>` |
| 汇编细节 | `disasm` | `addr=0x...`, `database=...` |
| 谁调它 | `xrefs_to` | `addrs=["0x..."]`, `database=...` |
| 一次性全拿 | `analyze_function` | `addr=0x...`, `database=...`（**费额度，慎用**） |

**数据库会话 ID**：

| 模块 | session_id |
|---|---|
| `IksApp` | `iks-app` |
| `IksSnd` | `iks-snd` |
| `IksBase` | `iks-base` |
| `Iks2DGrp` | `iks-2dgrp` |
| `GA_chs_window` | `ga-exe` |
| `Iks3DGrp` | `iks-3dgrp` |

### 第 3 步：写盘（立刻，不要攒）

写 `docs/re_map/02-batches/out/<批次ID>.md`，格式见下。

---

## 产出格式（严格遵守）

```markdown
# <批次ID> · <模块> · <功能域> · <类/虚表>

- 批次 ID: B001
- 模块: IksApp
- 功能域: scene
- 类/虚表: vt_620F7294
- 处理函数数: 40
- 已确认: 32 / 存疑: 8
- 完成时间: 2026-12-08T03:30:00+09:00
- 执行者: <你的名字>

## 函数明细

### `0x620E1410` — `CAppFrame_MsgProc`
- **大小**: 797 B
- **签名**: `__thiscall CAppFrame::MsgProc(HWND, UINT, WPARAM, LPARAM)`
- **摘要**: 主窗口消息分派器。switch(msg) 把 WM_* 转给 CAppFrame 虚表对应槽；case 0x20A 调 [this+0x4C] = OnMouseWheel。
- **证据**: `[ASM-VERIFIED]` 反汇编确认 case 0x20A → call [eax+0x4C]
- **调用者**: `0x620E13E0` (WndProc)
- **被调者**: `0x620E1980` (OnMouseWheel) 等 12 个虚表槽
- **跨DLL**: 无
- **Rust 对照**: ⚠️ 有偏差 — `rt-gfx/src/window.rs` 的 wndproc 未分发 0x20A
- **置信度**: high

### `0x620E1980` — `CAppFrame_OnMouseWheel_Stub`
- **大小**: 3 B
- **摘要**: 空壳。基类默认实现，派生类覆写。
- **证据**: `[ASM-VERIFIED]` 仅 `xor eax,eax; ret`
- **置信度**: high

...

## 批次小结

- 本批发现的关键线索：...
- 需要主程跟进的事项：...
- 建议下一批：...
```

### 字段说明

| 字段 | 必填 | 说明 |
|---|---|---|
| 新名 | 是 | 语义化名，`类名_方法名` 风格；实在看不懂写 `sub_XXXXXX_unnamed` |
| 摘要 | **是** | 一句话说清干什么。**不许写「处理逻辑」「相关功能」这类空话** |
| 证据 | **是** | `[ASM-VERIFIED]` 或 `[PSEUDO-ONLY]` |
| 置信度 | 是 | high / medium / low |
| 其余 | 否 | 没查就不写，**不要编** |

---

## 铁律：不许编

- 看不懂就写 `看不懂，需要更多上下文`，**不要猜一个听起来合理的解释**。
- 没查汇编就不能标 `[ASM-VERIFIED]`。
- Rust 对照没核实就留空，不要写「应该对应 xxx」。

**编造的结论比空白更有害** —— 它会被后续代理当真，一路传下去。

---

## 完成后的动作

1. 写盘（必须）。
2. 给主程回一条简短消息：批次 ID + 已确认/存疑数 + 一句话亮点。
3. **立刻停手**，不要主动领下一批。

## 交接纪律（2026-12-08 新增，来自台账 B20）

### 1. 你的「证据」和「范围」是两件事

- **证据**（如「`0x1006CB68` = 1.0823922，是 jidctint.c 的 FIX 常量」）→ 我会逐条验证
- **范围**（如「所以 `0x1003B7A1..0x1004A0BA` 都是 libjpeg」）→ **我会单独验证**

我犯过一次错：wa4 说「漏了段 2/段 3」，我验证了它给的常量是真的（4/4 命中），
就**直接扩了三段**，但没验证那两段里到底有没有 jpeg 代码。结果错了 ——
那两段是 malloc 包装器和普通 C 代码。

### 2. 诚实边界标注（wa1 的做法，请照做）

> 「`0x620C7B39` / `0x620C91ED` 我一个字没读，只确认了它们在槽 13/14。
> 请不要把我的 `medium` 当成『已分析』。」

**把没读的写成确定，比留空危害大得多。** 请用三级标注：

| 标注 | 含义 |
|---|---|
| `certain` | 逐指令核过 |
| `medium` | 凭签名/下游调用定名，本体未展开 |
| `unread` | 完全没读，只确认了地址/槽位 |

### 3. 主动纠错优先（wa4 的做法，最有价值）

wa4 发现自己把 D3DX 像素格式框架误判成 `CMTexMgr` 业务，
**主动删除了自己写的两个错误文件**，并说明错误模式：

> 我看到 `this` 有 `+0x1000` 级偏移就假定是引擎的 `CMTexMgr`，
> 而没有去查**谁分配了这个对象**。

**这种情况请务必报告。** 删掉错误文件比留着污染索引好。

### 4. 遇到「整批都是库」请照实说

多个代理报告过「本批 40 个里 0 个业务」。**这不是失败**，
是在帮我修正分类规则。请写清楚：

- 哪些是库（给出特征）
- 建议怎么判（区间？符号？指纹？）

### 5. 不要为凑数而放宽判据

宁可报「本批 12 个业务 + 28 个库」，也不要硬凑成 40 个业务。

### 6. 按「一个 vtable = 一批」分组更高效（wa2 建议）

实测：把整张虚表的全部槽位放进一批，判定成本明显更低，
而且能一次性发现「这批是不是把某个类切碎了」（缺了哪几个槽）。

如果你发现手上的批次跨了两个 vtable、或者只覆盖某个虚表的一部分，
请在文档里说明，我会调整后续分组。
