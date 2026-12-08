# S2B-3 · GA_chs 游戏子模式全景（**17 个有效模式，Rust 实现 2 个**）

- **审计范围**：`GA_chs.exe` 的全部游戏模式（场景状态机），逐一取证并与 Rust 对比
- **审计性质**：**只读**。本文件是唯一写盘产物，未修改任何 `.rs` 或 `reverse/ida_pseudo/*.c`
- **证据分级**：
  - `[ASM-VERIFIED]` = 逐条核对 `GA_chs.exe.asm` 的真实指令
  - `[PEFILE]` = `pefile` 直读 `.rdata`/`.data` 原始字节
  - `❓ 存疑` = 证据不足，写明缺什么
- **模块基线**：`GA_chs.exe`，imagebase `0x00400000`
- **日期**：2026-12-08 · Stage 2B 任务 B2

---

## 零、★★★ 逆向对象边界（本轮新增，见台账 B145）

**`D:\ga\` 下有 10 个 DLL，只有 5 个是原版。**

| 类别 | 文件 | 编译 | Linker |
|---|---|---|---|
| 🟢 原版 | `GA_chs.exe` + `IksBase/Snd/2DGrp/App/3DGrp.dll` | **2002** | **6.0 (VS6)** |
| 🔴 第三方 | `GA.dll` / `gatool.dll` / `menu.dll` / `skip.dll` | **2025** | **18.4 (VS2017+)** |

**R005 提到的 `IksUtl.dll` 在本机不存在**（`fd -H IksUtl` 全盘 0 命中；`GA_chs.exe` 导入表 0 命中）。
本批审计对象因此收敛为 **`GA_chs.exe` 自身**。

---

## 一、模式枚举方法与结果

### 1.1 方法：从构造函数写 vtable 的指令取证

**每个模式类都是 `CScene` 派生类，构造函数末尾会把自己的 vtable 写进对象首字段。**
搜 `mov dword ptr [reg], 0x4Dxxxx` 即得全部模式类，该地址就是 vtable。

```bash
rg -o 'mov +dword ptr \[[a-z]+\], 0x4d[0-9a-f]{4}' reverse/ida_asm/*.asm | sort -u
```

### 1.2 结果：确认存在 **17 个有效模式**（+1 个错误出口）

> **★★★ 本节已由台账 B148 用**确凿证据**替代：模式工厂 `sub_405C70`（1,354 B）
> 是 `cmp eax, 0x11` + `jmp [eax*4 + 0x4061bc]` 的 18 分支 switch。
> **模式号 1-based**（`dec eax` 后查表），case `0..16` 是 17 个有效模式，
> **case 17 是越界错误出口**（`mov eax, 0xF11F0001`）。
> 下表来自 vtable 写入枚举，**结论与 B148 一致但证据表述不准确**
> （详见 B148 §五「为什么 s2b-c 的启发式枚举碰巧对了」）。**

| # | 模式 | 构造函数 | vtable | 资源类型字符串 | 说明 |
|---|---|---|---:|---|---|
| 1 | `adv` | `0x0042B620` | `0x4D45EC` | — | **ADV 正文**（S2-1b 已审） |
| 2 | `slg` | `0x004164D0` | `0x4D415C` | — | **战棋**（对应 `SKIP_BATTLE=1`） |
| 3 | `slg_result` | `0x00418E40` | `0x4D424C` | `PATH`,`RESULT`,`TEX16`,`TEX32` | 战斗结算 |
| 4 | `dialog` | `0x0040D970` | `0x4D3B94` | `DIALOG`,`FN_BASE`,`TEX16`,`TEX32` | 对话框 |
| 5 | `map` | `0x0040E9C0` | `0x4D3DD8` | — | 地图 |
| 6 | `eyecatch` | `0x0040DF40` | `0x4D3C34` | `EYECATCH`,`TEX16`,`TEX32` | 过场插画 |
| 7 | `chaptertitle` | `0x0040C1D0` | `0x4D391C` | `CHAPTER`,`TEX16`,`TEX32` | 章节标题 |
| 8 | `title` | `0x0041A2D0` | `0x4D431C` | `BGM`,`LOGO_MOVIE`,`OP_MOVIE`,`TEX16`,`TEX32`,`TINY`,`TITLE` | 标题（S2-1a 已审） |
| 9 | `movie` | `0x00412E30` | `0x4D3F24` | `BASE`,`MOVIE`,`PATH` | 影片播放 |
| 10 | `param` | `0x00413510` | `0x4D3FD8` | `BAR`,`BASE`,`BASE2`,`FACE`,`PARAM`,`PATH`,`TEX16`,`TEX32` | 参数/状态画面 |
| 11 | `new` | `0x0042B620` | `0x4D45EC` | — | **与 adv 同函数**（新游戏入口转 ADV） |
| 12 | `load` | `0x00414930` | `0x4D40C8` | `BASE`,`LOAD`,`SAVE`,`SAVEDATA`,`SAVELOAD`,`TEX16`,`TEX32` | 读档 |
| 13 | `save` | `0x00414930` | `0x4D40C8` | 同上 | 存档（**与 load 同函数**） |
| 14 | `config` | `0x0040C680` | `0x4D3AF0` | `BASE`,`BGM`,`CONFIG`,`DISABLE_A`,`DISABLE_AV`,`DISABLE_V`,`SOUND`,`TEX16`,`TEX32`,`VOICE` | 配置 |
| 15 | `appendix` | `0x0040A8C0` | `0x4D3810` | `ALBUM`,`BASE`,`BGM`,`ENTRY`,`PATH`,`TEX16`,`TEX32` | **鉴赏/图鉴**（ALBUM=`相册`） |
| 16 | `menu` | `0x00412740` | `0x4D3E84` | `MENU`,`TEX16`,`TEX32` | 菜单 |
| 17 | `gameover` | `0x0040E550` | `0x4D3CD4` | `GAMEOVER`,`TEX16`,`TEX32` | 游戏结束 |
| ~~18~~ | ~~`ending`~~ | ~~`0x0040617D`~~ | — | — | **❌ 已证伪：`0x40617D` 是 case 17 的越界错误出口（`mov eax,0xF11F0001`），`ending` 不在这个 switch 里** |

**说明：**
- **#11 `new` 与 #1 `adv` 共用 `0x0042B620`**，是同一构造函数（新游戏直接进 ADV）
- **#12 `load` 与 #13 `save` 共用 `0x00414930`**，是同一个存档管理类
- **#18 `ending` 的构造函数 `0x0040617D` 与其他不同**（不是 `sub_XXXXXX` 风格，可能是尾调用或 thunk），vtable 未取到 → `❓`

**→ 去重后是 16 个独立模式类（B148 修正为 **17 个有效 case**，
因为 `slg` 在 switch 里占 case 0 + case 1 两个，对象大小分别是 75,696 B / 15,052 B）。**

### 1.3 交叉验证：`TEX16` / `TEX32` 的普遍性

**16 个模式里有 13 个同时引用 `TEX16` 和 `TEX32`。**
这说明**原版每个场景都准备了两套纹理格式**（16 位 / 32 位），
与 S2-3a 已确证的「像素格式转换器族」吻合。

---

## 二、与 Rust 对比：**12 个模式整层缺失**（B148 口径：17 个有效模式中缺 12 个）

### 2.1 Rust 已实现的模式

```
apps/desktop/src/modes/adv/      ← 对应原版 #1  adv
apps/desktop/src/modes/title/    ← 对应原版 #8  title
apps/desktop/src/modes/router/   ← 路由层（对应原版模式切换器）
apps/desktop/src/modes/debug/    ← 调试（原版无对应）
```

### 2.2 覆盖率

| 项 | 数 |
|---|---:|
| 原版模式类（去重） | **16** |
| Rust 已实现 | **2**（adv / title） |
| **Rust 缺失** | **14** |

```
覆盖率 = 2 / 17 = 11.8%（B148 修正口径）
```

---

## 三、差异单

### DIF-S2B-3-001 · `slg` 战棋模式整层缺失

- **判定状态**：❌ **缺失**
- **原版实证**：
  - 模块：`GA_chs`
  - 函数 EA：`0x004164D0`（`slg` 构造函数）
  - 关键汇编 `[ASM-VERIFIED]`：
    ```asm
    0x004164F5: mov dword ptr [esi], 0x4d387c
    0x004165DB: mov dword ptr [esi], 0x4d415c
    ```
  - vtable：`0x4D415C`
  - 佐证：`GA_config.ini` 有 `SKIP_BATTLE=1`（跳过战斗开关），
    说明原版战斗是可选跳过而非不存在
- **Rust 现状**：`apps/desktop/src/modes/` 下无 `slg` / `battle` / `tactics` 目录
  ```bash
  rg -il 'slg|battle|tactics' apps/desktop/src/modes/   → 0 命中
  ```
- **行为差异摘要**：原版有完整战棋战斗子系统（构造函数 407 字节 + vtable）；Rust 完全没有。

---

### DIF-S2B-3-002 · `param` 参数/状态画面整层缺失

- **判定状态**：❌ **缺失**
- **原版实证**：
  - 函数 EA：`0x00413510`（`param` 构造函数）
  - vtable：`0x4D3FD8`
  - 资源类型 `[PEFILE]`：`BAR`, `BASE`, `BASE2`, `FACE`, `PARAM`, `PATH`, `TEX16`, `TEX32`
  - **`FACE` 说明这是角色立绘/表情参数画面**
- **Rust 现状**：`apps/desktop/src/modes/` 无 param 目录；`rg -il 'param.*screen|status.*screen' apps/desktop/src` → 0
- **行为差异摘要**：原版有角色参数画面（8 种资源）；Rust 没有。

---

### DIF-S2B-3-003 · `appendix` 鉴赏/图鉴模式整层缺失

- **判定状态**：❌ **缺失**
- **原版实证**：
  - 函数 EA：`0x0040A8C0`
  - vtable：`0x4D3810`
  - 资源类型 `[PEFILE]`：`ALBUM`, `BASE`, `BGM`, `ENTRY`, `PATH`, `TEX16`, `TEX32`
  - **`ALBUM`（相册）+ `BGM` + `ENTRY` 三者同时出现 → CG 鉴赏 + 音乐鉴赏**
- **Rust 现状**：无 appendix/gallery/album 相关实现
- **行为差异摘要**：原版有 CG/音乐鉴赏模式；Rust 没有。

---

### DIF-S2B-3-004 · `movie` 影片播放模式整层缺失

- **判定状态**：❌ **缺失**
- **原版实证**：
  - 函数 EA：`0x00412E30`
  - vtable：`0x4D3F24`
  - 资源类型 `[PEFILE]`：`BASE`, `MOVIE`, `PATH`
- **Rust 现状**：无 movie/video 播放模式
  （`title` 的 `LOGO_MOVIE` / `OP_MOVIE` 只是标题画面内的影片，不是独立模式）
- **行为差异摘要**：原版有独立影片播放模式；Rust 只能播标题内嵌影片。

---

### DIF-S2B-3-005 · `dialog` / `map` / `eyecatch` / `chaptertitle` 四个过场模式缺失

- **判定状态**：❌ **缺失**
- **原版实证**：

| 模式 | 构造函数 | vtable | 资源类型 |
|---|---|---|---|
| `dialog` | `0x0040D970` | `0x4D3B94` | `DIALOG`,`FN_BASE`,`TEX16`,`TEX32` |
| `map` | `0x0040E9C0` | `0x4D3DD8` | — |
| `eyecatch` | `0x0040DF40` | `0x4D3C34` | `EYECATCH`,`TEX16`,`TEX32` |
| `chaptertitle` | `0x0040C1D0` | `0x4D391C` | `CHAPTER`,`TEX16`,`TEX32` |

- **Rust 现状**：`apps/desktop/src/modes/` 无对应实现
- **行为差异摘要**：原版有 4 个独立过场模式（对话框/地图/过场插画/章节标题）；Rust 把章节标题当作 `title` 的一部分处理。

---

### DIF-S2B-3-006 · `load` / `save` 存档画面缺失（但存档格式已实现）

- **判定状态**：⚠️ **部分缺失**
- **原版实证**：
  - 函数 EA：`0x00414930`（load 与 save **共用同一个构造函数**）
  - vtable：`0x4D40C8`
  - 资源类型 `[PEFILE]`：`BASE`, `LOAD`, `SAVE`, `SAVEDATA`, `SAVELOAD`, `TEX16`, `TEX32`
- **Rust 现状**：
  - **格式层完整**：`crates/fmt-save/`（`gas1.rs` / `gap0.rs` / `z0.rs`）+ `apps/desktop/src/modes/title/saveload/`（`io.rs` / `slots.rs` / `text_format.rs`）
  - **S2-1a 已验**：Rust 写出的 `ga00.sav` 原版能读 ✅
  - **但 `SAVELOAD` 这个资源类型**说明原版存档画面有自己的贴图资源；Rust 用的是 `title/saveload/` 子模块
- **行为差异摘要**：存档**格式**一致且互通；存档**画面**归属不同（原版独立模式 vs Rust 的 title 子模块）→ 视觉可能不同但功能等价。

---

### DIF-S2B-3-007 · `config` 配置画面

- **判定状态**：⚠️ **差异**
- **原版实证**：
  - 函数 EA：`0x0040C680`
  - vtable：`0x4D3AF0`
  - 资源类型 `[PEFILE]`：
    `BASE`, `BGM`, `CONFIG`, `DISABLE_A`, `DISABLE_AV`, `DISABLE_V`, `SOUND`, `TEX16`, `TEX32`, `VOICE`
  - **`DISABLE_A` / `DISABLE_AV` / `DISABLE_V` 三个开关** =
    `DISABLE_A`udio / `DISABLE_A`+`V` / `DISABLE_V`oice
    → **原版配置画面有三个独立的音频禁用开关（BGM / BGM+SE / 声音）**
- **Rust 现状**：S2-1a 已核对配置**数据映射**（`mapping.rs:52-56/342-613` 与 `.data 0x4D39E0` 逐对一致 ✅），
  但配置**画面** UI 的这三个禁用开关是否实现，需下轮核对
- **行为差异摘要**：配置数据层一致；UI 层的三开关语义待核。

---

### DIF-S2B-3-008 · `menu` / `gameover` / `ending` 三个模式

- **判定状态**：❌ **缺失**（ending 的 vtable 待补）
- **原版实证**：

| 模式 | 构造函数 | vtable | 资源类型 |
|---|---|---|---|
| `menu` | `0x00412740` | `0x4D3E84` | `MENU`,`TEX16`,`TEX32` |
| `gameover` | `0x0040E550` | `0x4D3CD4` | `GAMEOVER`,`TEX16`,`TEX32` |
| `ending` | `0x0040617D` | ❓ | — |

- **Rust 现状**：无对应实现
- **行为差异摘要**：原版有菜单/游戏结束/结局三个模式；Rust 缺失。

---

### DIF-S2B-3-009 · `slg_result` 战斗结算缺失

- **判定状态**：❌ **缺失**
- **原版实证**：
  - 函数 EA：`0x00418E40`
  - vtable：`0x4D424C`
  - 资源类型 `[PEFILE]`：`PATH`, `RESULT`, `TEX16`, `TEX32`
- **Rust 现状**：无
- **行为差异摘要**：原版有战斗结算画面；Rust 缺失（依赖 DIF-S2B-3-001 的 slg）。

---

## 四、★ Rust 有但原版没有：`debug` 模式

### DIF-S2B-3-010 · Rust 的 `modes/debug/` 在原版无对应

- **判定状态**：⚠️ **过度实现**（非缺陷，但需说明）
- **原版实证**：17 个有效模式（ 的 switch case 0..16）里**没有调试模式**。
  原版的调试能力应该是编译期 `#ifdef` 或独立工具（`gatool.dll`，2025 年第三方）。
- **Rust 现状**：`apps/desktop/src/modes/debug/`
- **行为差异摘要**：Rust 自建了调试模式，原版没有。**这是合理增强，不是缺陷**，但**不应作为「与原版一致」的证据引用**。

---

## 五、总结

### 5.1 覆盖矩阵

| 原版模式 | constructor | Rust | 状态 |
|---|---|---|---|
| `adv` | `0x0042B620` | `modes/adv/` | ✅ 已审（S2-1b） |
| `title` | `0x0041A2D0` | `modes/title/` | ✅ 已审（S2-1a） |
| `config` | `0x0040C680` | 数据层有，UI 待核 | ⚠️ |
| `load`/`save` | `0x00414930` | `fmt-save` + `title/saveload` | ⚠️ |
| `slg` | `0x004164D0` | — | ❌ |
| `slg_result` | `0x00418E40` | — | ❌ |
| `dialog` | `0x0040D970` | — | ❌ |
| `map` | `0x0040E9C0` | — | ❌ |
| `eyecatch` | `0x0040DF40` | — | ❌ |
| `chaptertitle` | `0x0040C1D0` | — | ❌ |
| `movie` | `0x00412E30` | — | ❌ |
| `param` | `0x00413510` | — | ❌ |
| `appendix` | `0x0040A8C0` | — | ❌ |
| `menu` | `0x00412740` | — | ❌ |
| `gameover` | `0x0040E550` | — | ❌ |
| `ending` | `0x0040617D` | — | ❌ |

**2 ✅ / 2 ⚠️ / 12 ❌**

### 5.2 这条结论的分量

**Stage 1 建立了 10,349 个函数的分类索引，Stage 2 审计了 120 条行为差异，
但直到现在才第一次回答「这个游戏一共有几个模式、Rust 覆盖了几个」。**

**答案（B148 确证）：模式工厂 `sub_405C70` 的 switch 有 **18 个 case**，
其中 **17 个是有效模式**（`case 0..16`），**Rust 覆盖 2 个 = 11.8%**。
**`case 17` 是越界错误出口**（返回 `0xF11F0001`），不是模式。**

**这不是「某个函数实现有偏差」，是「整个游戏只有 1/8 的模式跑得起来」。**

### 5.3 建议的优先级

| 优先级 | 模式 | 理由 |
|---|---|---|
| **P0** | `slg` + `slg_result` | **这是「银河天使」的核心玩法**，没有战棋就只是电子小说 |
| **P1** | `dialog` / `chaptertitle` / `eyecatch` | 剧情推进的必经过场 |
| **P1** | `load` / `save` 画面 | 格式已通，只需补 UI |
| **P2** | `config` UI / `menu` / `param` | 系统功能 |
| **P2** | `appendix` / `movie` / `gameover` / `ending` | 附加内容 |
| **P3** | `map` | 待确认是否独立于 slg |

---

## 六、★★ 核心发现：模式命令表 `0x4D4450`

### 6.1 这是一张 `{名称, 命令ID}` 配对表

**`pefile` 直读 `.data` `0x4D4450..0x4D44AC`，步长 8：**

| 表项地址 | 名称指针 | 字符串 | **命令ID** |
|---|---|---|---|
| `0x4D4450` | `0x4E2668` | `"menu"` | **`0x10`** |
| `0x4D4458` | `0x4E265C` | `"gameover"` | **`0x11`** |
| `0x4D4460` | `0x4E2654` | `"ending"` | **`0x12`** |
| `0x4D4468` | `0x4E264C` | `"test"` | **`0x13`** |
| `0x4D4470` | `0x4EBE0C` | `""`（空） | **`0x00`** |
| `0x4D4478` | `0x4E2644` | `"exit"` | **`0x01`** |
| `0x4D4480` | `0x4E268C` | `"load"` | **`0x02`** |
| `0x4D4488` | `0x4E2638` | `"overwrite"` | **`0x03`** |
| `0x4D4490` | `0x4E262C` | `"go_title"` | **`0x04`** |
| `0x4D4498` | `0x4E2624` | `"go_next"` | **`0x05`** |
| `0x4D44A0` | `0x4E2684` | `"save"` | **`0x06`** |
| `0x4D44A8` | `0x4EBE0C` | `""`（空） | **`0x00`** |

### 6.2 这张表说明什么

**① 命令 ID 分两段：**

- **`0x00..0x06`**（7 条）：**游戏流程控制**
  `exit` / `load` / `overwrite` / `go_title` / `go_next` / `save` / 空哨兵
- **`0x10..0x13`**（4 条）：**模式直接跳转**
  `menu` / `gameover` / `ending` / `test`

**② `0x00` 出现两次（首尾各一条空串）→ 这是「表起止哨兵」，说明遍历用 `while (name && *name)` 而非固定计数。**

### DIF-S2B-3-011 · 模式命令表 `0x4D4450` 在 Rust 无对应

- **判定状态**：❌ **缺失**
- **原版实证**：
  - 模块：`GA_chs`
  - 数据位置：`.data` `0x4D4450..0x4D44AC`（48 B，12 项 × 8 B）
  - 结构：`struct { const char* name; u32 cmd_id; }`
  - `[PEFILE]` 逐项直读，见上表
- **Rust 现状**：
  ```bash
  rg -n 'go_title|go_next|overwrite' apps/desktop/src crates/   → 0 命中
  ```
  `modes/router/` 有自己的切换逻辑，但**没有这张字符串命令表**
- **行为差异摘要**：原版通过**字符串命令名**（`"go_next"` / `"go_title"` / `"overwrite"` 等）驱动模式切换，
  命令来自脚本或 UI；Rust 用 Rust 侧的枚举直接切模式，**没有字符串命令层**。
  → 这意味着：**如果 ADV 脚本里写了 `\go_next` 之类的命令，Rust 现在无法识别。**

### 6.3 命令表与 17 个模式的关系

**表里只有 4 个模式能被直接命令跳转（`menu`/`gameover`/`ending`/`test`），
其余模式（`slg`/`param`/`appendix`/`movie` 等）必然有别的入口。**

**→ 原版的模式切换至少有两条路：**
1. **命令表**（`0x4D4450`）：字符串命令 → 命令 ID
2. **别处**：推测是脚本 `@` 指令或场景链驱动

**这是下一轮要查的：谁消费这些命令 ID？**

```bash
# 找 0x4D4450 的引用点
rg -n '4d4450' reverse/ida_asm/*.asm
```

---

## 七、附带发现：`0x4E2200` 是完整的资源键名表

**在验证模式资源串时，发现 `0x4E2200..0x4E26A0` 集中存放了 122 个游戏资源键名。**

### 7.1 按功能分组（`[PEFILE]` 直读）

**① 音频**

```
BGM1, BGM2, BGM          ← BGM 双轨（BGM1/BGM2 同时存在，说明有交叉淡入）
SE, SOUND, VOICE
ADV_BGM, ADV_SND         ← ADV 专用音轨
```

**② 图像 / 美术**

```
CG1, CG2                 ← CG 双份
BG, PARTS, THUMB
TEX16, TEX32             ← 16 位 / 32 位纹理双份
CHAR%02d, ID, P_%02d     ← 角色立绘
ON_%02d, OFF_%02d        ← 开关状态图
FACE, FACE_WIN, MINIFACE ← 表情/立绘窗口
```

**③ ADV 窗口**

```
TALK_WIN, PLACE_WIN, TIME_WIN, FACE_WIN   ← ADV 四个窗口
SPEAKER, ADV_SYS, PLACE, CHARA, BLOCKNO
```

**④ 存档**

```
SAVELOAD, SAVE, LOAD, SAVEDATA
```

**⑤ 鉴赏**

```
ALBUM, ENTRY, NUM_CGL, NUM_CGS, CG1, CG2, PAGE1, PAGE2, TOTAL1, TOTAL2
NUM_BGM, BGM1, BGM2, MOVIE
→ ALBUM 有 CG 和 BGM 两套，各有两页（PAGE1/PAGE2），各有总数
```

**⑥ 战棋（★ 关键）**

```
SLG, PATH16, PATH32, FILES_16, FILES_32
NUM_R, NUM_Y, NUM_S      ← 红/黄/蓝三色计数？（或 R/Y/S = 三种单位）
TOTAL, RESULT
BIGBOSS                  ← BOSS
SPAPARAM                 ← SLG 参数
ENDCHKIV                 ← 结束检查？
EF_COTBL, SE_TBL, SE_COTBL  ← 三条表
```

**⑦ 配置**

```
CONFIG, DISABLE_A, DISABLE_AV, DISABLE_V
SOUND, BGM, VOICE, SE
```

**⑧ 格式串（`[PEFILE]`，GBK 解码）**

```
第 章 %1.24s                          ← 章节标题（24 = 字节上限）
%4d/%02.2d/%02.2d %2.2d:%2.2d 第 章    ← 存档时间戳
{%03d,%03d}                           ← 坐标
%s%stbi_%02d.tbl                      ← 表文件名
{...}                                 ← 参数块
７ ６ ５ ４ ３ ２ １                     ← 全角数字（栈深/等级指示）
```

### 7.2 ★★ `黑体` 与 `１..９` 的十年连续指针块 —— 与字体问题直接相关

**`pefile` 直读 `.data` `0x4D40A0..0x4D40C8`，发现连续 10 个字符串指针：**

| 地址 | 指向 | 内容（GBK 解码） |
|---|---|---|
| `0x4D40A0` | `0x4E2480` | **`１`** |
| `0x4D40A4` | `0x4E247C` | **`２`** |
| `0x4D40A8` | `0x4E2478` | **`３`** |
| `0x4D40AC` | `0x4E2474` | **`４`** |
| `0x4D40B0` | `0x4E2470` | **`５`** |
| `0x4D40B4` | `0x4E246C` | **`６`** |
| `0x4D40B8` | `0x4E2468` | **`７`** |
| `0x4D40BC` | `0x4E2464` | **`８`** |
| `0x4D40C0` | `0x4E2460` | **`９`** |
| `0x4D40C4` | `0x4E23A8` | **`黑体`** |
| **`0x4D40C8`** | — | **← 紧接着就是 `load`/`save` 的 vtable** |

**这组数据的解释：**

1. **`１..９`（全角数字）是**章节号**显示字**（**倒序存放**：`１` 在最低地址但对应 `0x4E2480` 最高地址）
2. **`黑体` 紧跟其后 → 这些全角数字用「黑体」渲染**
3. **紧邻 `load`/`save` 的 vtable（`0x4D40C8`）**

**→ 原版章节标题画面：章节号用「黑体」渲染成全角数字。**

> **⚠️ 本条已在 B147 修正。**
> **真实表的起点是 `0x4D409C`（前一项是空串），共 10 项，下标是章节号 `[esi+0x20]`，
> `cmp eax, 0xa / jge` 限制 0..9。这是**章节号显示表**，不是存档槽位表。**
> **存档槽位上限是 **11**（`0x41500E: mov [esp+0x18], 0xb`，`0x1B28/0x278 = 11`），
> 实测 `D:\ga\save\ga01..ga11` 共 11 个。详见 `S2B-2-存档与指令完整性.md` 与台账 B147。**

**⚠️ 但注意：`黑体` 是**比例字体**，而 S2-3b 已实证原版 `LOGFONT` 是：**

```
lfCharSet        = 0x80  (SHIFTJIS_CHARSET)
lfPitchAndFamily = 1     (FIXED_PITCH)      ← 请求等宽
lfOutPrecision   = 2     (OUT_CHARACTER_PRECIS)
```

**`FIXED_PITCH` + `黑体` 是矛盾的** —— 黑体不是等宽字体。

**三种可能：**

| # | 可能 | 如何验证 |
|---|---|---|
| 1 | `黑体` 不用于 `LOGFONT` 的 `lfFaceName`，而是别处（字体选择对话框初值 / 资源键） | 看 `0x4D40A0` 块被谁引用 |
| 2 | `OUT_CHARACTER_PRECIS`（=2）允许 GDI 替换字体，名字只是建议 | GDI 文档：`OUT_CHARACTER_PRECIS` 确实允许替换 |
| 3 | 原版想让数字等宽，靠 `OUT_CHARACTER_PRECIS` + 实际渲染时手动对齐 | 需真机截图验证数字是否对齐 |

**→ 这解释了另一个 Stage 1 遗留问题：为什么原版从不量文字像素宽度（`GetTextExtentPoint32A` 6 模块 0 命中）。**

**因为存档画面的全角数字宽度是**固定的**（全角字符 = 2 倍半角，无需测量），
而正文的长行用 `KINSOKU` 禁则表按**字节数**换行。**

### 7.3 ★★★ 决定性发现：原版有**两套完全不同的字体创建路径**

**S2-3b 只查了 `CreateFontIndirectA`（`Iks2DGrp` 内 8 处），漏掉了 `GA_chs.exe` 的 `CreateFontA`。**

#### 证据 A：IAT 槽位确认

`GA_chs.exe` 导入表 `[PEFILE]`：

```
0x4D3010 -> GDI32.dll!CreateFontIndirectA
0x4D3014 -> GDI32.dll!CreateFontA          ← ★ EXE 用的是这个
0x4D3018 -> GDI32.dll!DeleteObject
0x4D301C -> GDI32.dll!GetStockObject
0x4D3020 -> GDI32.dll!SetMapMode
```

#### 证据 B：`0x0044861F` 的 14 个参数（`[ASM-VERIFIED]` 完整序列）

```asm
0x0044861F: push  0x4e23a8      ; pszFaceName    = "黑体"
0x00448624: push  1             ; iPitchAndFamily = 1  (FIXED_PITCH)
0x00448626: push  2             ; iQuality        = 2  (PROOF_QUALITY)
0x00448628: push  1             ; iClipPrecision  = 1  (CLIP_CHARACTER_PRECIS)
0x0044862A: push  2             ; iOutPrecision   = 2  (OUT_CHARACTER_PRECIS)
0x0044862C: push  0x86          ; iCharSet        = 0x86  (GB2312_CHARSET)  ★
0x00448631: mov   esi, [0x4d3014]   ; = GDI32!CreateFontA
0x00448637: push  0             ; bStrikeOut      = 0
0x00448639: push  0             ; bUnderline      = 0
0x0044863B: push  0             ; bItalic         = 0
0x0044863D: push  0x3e8         ; cWeight         = 1000  ★
0x00448642: push  0             ; cOrientation    = 0
0x00448644: push  0             ; cEscapement     = 0
0x00448646: push  0             ; cWidth          = 0
0x00448648: push  0x14          ; cHeight         = 20
0x0044864A: call  esi           ; CreateFontA
```

#### 证据 C：两套字体对比

| 参数 | `GA_chs.exe` (`CreateFontA`) | `Iks2DGrp.dll` (`CreateFontIndirectA`) |
|---|---|---|
| **字体名** | **`黑体`** | 从 `lstrcpyA(lpString2)` 取（未解出） |
| **字符集** | **`0x86` = `GB2312_CHARSET`** | **`0x80` = `SHIFTJIS_CHARSET`** |
| 高度 | `20`（正数 = 字符高度） | `-20`（负数 = 字符高度） |
| 宽度 | `0` | `0` |
| 字重 | **`1000`**（超出 `FW_BLACK=900`，GDI clamp 到 900） | `0`（`FW_DONTCRE`） |
| Pitch | `1` = `FIXED_PITCH` | `1` = `FIXED_PITCH` |
| Quality | `2` = `PROOF_QUALITY` | `2` = `PROOF_QUALITY` |
| OutPrecision | `2` = `OUT_CHARACTER_PRECIS` | `2` = `OUT_CHARACTER_PRECIS` |
| ClipPrecision | `1` = `CLIP_CHARACTER_PRECIS` | `1` = `CLIP_CHARACTER_PRECIS` |
| Italic/Underline/StrikeOut | 全 `0` | 全 `0` |

#### 证据 D：`0x00422833` 也是同一字体（第二处）

```asm
0x00422815: push  0x86          ; iCharSet = GB2312_CHARSET
0x0042281A: mov   esi, [0x4d3014]   ; CreateFontA
0x00422820: push  0             ; bStrikeOut
0x00422822: push  0             ; bUnderline
0x00422824: push  0             ; bItalic
0x00422826: push  0             ; cWeight = 0  ★ 这次是 0
0x00422828: push  0             ; cOrientation
0x0042282A: push  0             ; cEscapement
0x0042282C: neg   edx           ; cWidth = -edx
0x0042282E: push  0             ; cHeight = 0 (用 cWidth 定尺寸)
0x00422830: push  edx
0x00422831: call  esi
0x00422833: push  0x4e23a8      ; 第二处 push "黑体"
```

**→ 同一个「黑体」被创建了至少 2 次，参数不同（字重 1000 vs 0，高度 20 vs 由宽度推导）。**

### DIF-S2B-3-012 · S2-3b 遗漏了 `GA_chs.exe` 的 `CreateFontA` 字体路径（**3 个变体**）

- **判定状态**：❌ **S2-3b 结论不完整**
- **原版实证**：`GA_chs.exe` 用 `CreateFontA`（`IAT 0x4D3014`）创建了 **3 个不同的「黑体」变体**：

| # | 创建点 | iCharSet | cHeight | cWidth | cWeight | 用途推测 |
|---|---|---|---:|---:|---:|---|
| **A** | `0x0044861F` | **`0x86` GB2312** | `20` | `0` | **`1000`**（clamp 900） | 正文/对话（粗黑体 20px） |
| **B** | `0x00422833` | **`0x86` GB2312** | `0` | `-edx`（动态） | **`0`**（DONTCARE） | 动态尺寸（宽度驱动） |
| **C** | `0x00448678` | **`0` ANSI** | `12` | `0` | `0` | 小字（12px） |

**三处完整 14 参数序列（`[ASM-VERIFIED]`）：**

**变体 A —— `0x0044861F`：**
```asm
push  0x4e23a8   ; pszFaceName    = "黑体"
push  1          ; iPitchAndFamily = FIXED_PITCH
push  2          ; iQuality        = PROOF_QUALITY
push  1          ; iClipPrecision  = CLIP_CHARACTER_PRECIS
push  2          ; iOutPrecision   = OUT_CHARACTER_PRECIS
push  0x86       ; iCharSet        = GB2312_CHARSET     ★
push  0          ; bStrikeOut
push  0          ; bUnderline
push  0          ; bItalic
push  0x3e8      ; cWeight         = 1000 → clamp 900 (FW_BLACK)  ★
push  0          ; cOrientation
push  0          ; cEscapement
push  0          ; cWidth
push  0x14       ; cHeight         = 20
call  [0x4d3014] ; GDI32!CreateFontA
```

**变体 B —— `0x00422833`：**
```asm
push  0x86       ; iCharSet = GB2312_CHARSET
push  0          ; bStrikeOut
push  0          ; bUnderline
push  0          ; bItalic
push  0          ; cWeight = 0
push  0          ; cOrientation
push  0          ; cEscapement
neg   edx        ; cWidth = -edx（动态宽度）
push  edx
push  0          ; cHeight = 0
call  [0x4d3014]
push  0x4e23a8   ; 第二处 "黑体"
```

**变体 C —— `0x00448678`：**
```asm
push  0x4e23a8   ; "黑体"
push  1          ; iPitchAndFamily = FIXED_PITCH
push  2          ; iQuality = PROOF_QUALITY
push  1          ; iClipPrecision = CLIP_CHARACTER_PRECIS
push  2          ; iOutPrecision = OUT_CHARACTER_PRECIS
push  0          ; iCharSet = ANSI_CHARSET            ★ 与前两个不同
push  0 x 5      ; bStrikeOut/Underline/Italic/Weight/Orientation
push  0          ; cEscapement
push  0          ; cWidth
push  0xc        ; cHeight = 12                       ★ 小字
call  [0x4d3014]
```

#### 与 `Iks2DGrp` 的对比

| 参数 | `GA_chs.exe` (`CreateFontA`) | `Iks2DGrp.dll` (`CreateFontIndirectA`) |
|---|---|---|
| **API** | **`CreateFontA`**（14 参数） | **`CreateFontIndirectA`**（1 个 `LOGFONT*`） |
| 字体名 | **`黑体`**（显式） | 从 `lstrcpyA(lpString2)` 取（未解出） |
| **字符集** | **`0x86` GB2312** / `0` ANSI | **`0x80` SHIFTJIS** |
| 高度 | `20` / 动态 / `12` | `-20` |
| 字重 | `1000` / `0` / `0` | `0` |
| Pitch | `1` FIXED_PITCH | `1` FIXED_PITCH |

- **Rust 现状**：`crates/fmt-font/src/font.rs`（587 行）**只有一套**字体加载逻辑
- **行为差异摘要**：
  **原版有 2 个 API、4 个字体变体（EXE 3 个黑体变体 + 2D 层 1 个 SHIFTJIS 字体）。**
  **Rust 只有 1 套。**
  → 这**解释了 §7.2 的「FIXED_PITCH + 黑体」矛盾**：黑体那句只属于 EXE 层，
  2D 层的 `lfCharSet=0x80` 是另一套字体，两者本来就不是同一个 `LOGFONT`。

#### ★ 对 Rust 的实际影响

| 层 | 原版 | Rust 应有 |
|---|---|---|
| ADV 正文 / 对话（`cHeight=20`, `cWeight=900`） | 黑体 20px 特粗 GB2312 | 中文黑体 20px 粗体 |
| 动态尺寸文本（变体 B） | 黑体，宽度驱动 | 宽度自适应 |
| 小字（`cHeight=12`, `ANSI`） | 黑体 12px | 小号正文 |
| 2D 渲染层（Iks2DGrp） | 未解出的日文字体 SHIFTJIS | ❓ 待解出 |

**⚠️ 但 `FIXED_PITCH` 仍然与「黑体」（比例字体）矛盾**，
除非 `OUT_CHARACTER_PRECIS`（=2）允许 GDI 替换。**仍需真机截图验证数字/字符是否等宽对齐。**

---

## 八、遗留 ❓

| # | 项 | 缺什么 |
|---|---|---|
| 1 | `ending` 的 vtable（构造函数 `0x0040617D`） | 该地址不是标准 `sub_` 风格，可能是 thunk 或尾调用，需跟 `jmp` 到真函数 |
| 2 | `config` 的 `DISABLE_A`/`DISABLE_AV`/`DISABLE_V` 三开关 | Rust 侧 UI 是否实现，需读 `apps/desktop/src/modes/title/` 的配置界面代码 |
| 3 | `map` 是否独立于 `slg` | 需看 `0x0040E9C0` 与 `0x004164D0` 是否互相调用 |
| 4 | 模式切换器 | `modes/router/` 对应原版哪个函数？需定位消费 `0x4D4450` 命令表的代码 |
| 5 | `Iks2DGrp` 的字体名 | `lstrcpyA(lpString2)` 未解出，需 `pefile` 直读 `Iks2DGrp` `.data` 找该函数返回的字符串 |
| 6 | 三层字体变体的**实际用途** | 已知 A/B/C 三个变体，但哪个用于 ADV 正文、哪个用于存档、哪个用于菜单，需看调用者的对象类型 |
| 7 | `黑体` 与 `FIXED_PITCH` 的矛盾 | 需真机截图对比：数字与汉字是否等宽对齐 |

---

## 九、方法学留存

### 9.1 枚举全部模式类：靠「构造函数写 vtable」

```bash
# 一条命令枚举所有模式类
rg -o 'mov +dword ptr \[[a-z]+\], 0x4d[0-9a-f]{4}' reverse/ida_asm/*.asm | sort -u
```

**构造函数必写 vtable 是 MSVC C++ 的语言层面保证**，这个套路适用于任何 MSVC 编译的引擎。

### 9.2 确认 vtable 真实性：读出它的前 8 槽看是否指向代码

```python
import pefile, struct
pe = pefile.PE(r'D:\ga\GA_chs.exe', fast_load=True)
IB, vt = 0x400000, 0x4D415C
for i in range(8):
    p = struct.unpack('<I', pe.get_data(vt - IB + i*4, 4))[0]
    print(i//4, hex(p), '代码' if IB <= p < IB + 0x600000 else '??')
```

**若槽位指向 `0x4xxxxx` 区间的代码，且前 4 槽指向本模式构造函数附近 → vtable 为真。**

### 9.3 找字符串的引用点：搜索 4 字节指针而非字符串本身

**asm 里字符串常以 `push 0x4E23A8` 的**地址**形式出现，不是内容。**

```python
import struct
pat = struct.pack('<I', 0x4E23A8)      # 目标字符串的 VA
img = pe.get_memory_mapped_image()
j = img.find(pat)                       # 找代码/data 里指向它的指针
```

**这一步让我找到了 `黑体` 的 3 个 `push` 点，进而发现 EXE 的 `CreateFontA` 路径。**

### 9.4 解析 `CreateFontA` 参数：从 push 序列逆序读

**`CreateFontA` 有 14 个参数，`__stdcall` 从右到左压栈。
所以**第一条 `push` 是 `pszFaceName`，最后一条是 `cHeight`**：

```
push 0x4e23a8   → pszFaceName      (第 14 个参数，最先 push)
push 1          → iPitchAndFamily  (第 13)
push 2          → iQuality         (第 12)
push 1          → iClipPrecision   (第 11)
push 2          → iOutPrecision    (第 10)
push 0x86       → iCharSet         (第 9)
push 0          → bStrikeOut       (第 8)
push 0          → bUnderline       (第 7)
push 0          → bItalic          (第 6)
push 0x3e8      → cWeight          (第 5)
push 0          → cOrientation     (第 4)
push 0          → cEscapement      (第 3)
push 0          → cWidth           (第 2)
push 0x14       → cHeight          (第 1，最后 push)
```

**★ 关键教训：只看 `LOGFONT` 会漏掉 `CreateFontA`。
`CreateFontA` 有 14 个散装参数，完全没有 `LOGFONT` 结构体可读，
所以「搜 `LOGFONT`」这个思路天生会漏掉所有 `CreateFontA` 调用点。**

### 9.5 教训：`CreateFontIndirectA` 和 `CreateFontA` 是两条独立路径

**S2-3b 只搜了 `CreateFontIndirectA`，因此漏掉了 `GA_chs.exe` 的全部 3 个字体创建点。**

**正确做法：搜 `CreateFont` 前缀，然后区分：**

```bash
rg -c 'CreateFontIndirectA' reverse/ida_asm/*.asm   # 8 处，全在 Iks2DGrp
rg -c 'CreateFontA'         reverse/ida_asm/*.asm   # 符号名搜不到，走 IAT
```

**`CreateFontA` 通过 IAT 间接调用，asm 里没有符号名。必须从导入表反查：**

```python
for e in pe.DIRECTORY_ENTRY_IMPORT:
    for imp in e.imports:
        if imp.name and b'CreateFont' in imp.name:
            print(hex(imp.address), imp.name)   # 0x4d3010 IndirectA / 0x4d3014 A
```

**然后搜 `[0x4d3014]` 的调用点。**

### 9.6 第三条教训：这个项目里「一个功能只有一套实现」的假设经常不成立

**今晚两次踩到同类问题：**

| 场景 | 「只有一套」的假设 | 实际 |
|---|---|---|
| 字体 | 只有 `CreateFontIndirectA` 一套 | **EXE 用 `CreateFontA`（3 变体）+ Iks2DGrp 用 `IndirectA`** |
| 内存池 | 只有 IksApp 有第三套堆管理器 | **是 CRT `__sbh` 副本，且 5 个模块各有一份** |
| 编码 | `GA_config.ini` 单编码 | **注释 SJIS + 值 GBK，且 `adv_font` 是汉化组加的** |

**→ 审计任何「创建/初始化」类功能时，第一件事应该是**枚举全部创建点**，而不是找到一处就下结论。**
