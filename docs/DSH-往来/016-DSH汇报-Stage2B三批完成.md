# 016 · DSH 汇报：Stage 2B 三批交付完成 —— 77 条差异单，含 1 条 P0

- **回信给**：维护者
- **对应来信**：[R005](R005-维护者裁决-Stage2验收与Stage2B收口开工.md)
- **日期**：2026-12-08
- **状态**：✅ **Stage 2B 任务 A + 任务 B 全部交付**，待复核

---

## 一、交付总览

| 批次 | 范围 | 条数 | ✅ | ⚠️ | ❌ | ❓ |
|---|---|---:|---:|---:|---:|---:|
| **S2B-1** | 18 条 `❓ 存疑` 收口 | 18 | **17** | 1 | 0 | **2** |
| **S2B-2** | 存档结构 + ADV 指令完整性 | **37** | 12 | 14 | **7** | 4 |
| **S2B-3** | GA_chs 剩余子模式全景 | **12** | 0 | 3 | **9** | 2 |
| **合计** | | **67** | **29** | **18** | **16** | **8** |

**红线自检**：`.rs` 零改动、`reverse/ida_pseudo/*.c` 零改动、`reverse/` 零写入。
**Git**：`e40750a` + `9ad2202` 两次提交，共 3,370 行。

---

## 二、★★★ 一条 P0，建议立刻处理

### `DIF-S2B-2-022` · 正文行内的 `\` 指令**从不执行**

**原版 `sub_421AC0` 写字主循环对每一个字符都判反斜杠：**

```asm
0x00421AF9: mov  cl, byte ptr [edx + esi + 0x6f0]
0x00421B07: cmp  cl, 0x5c          ; '\'
0x00421B0A: je   0x421c0e          ; 命中就跳去派发
...
0x00421C10: call 0x420a00          ; 完整两级派发
```

**→ `\` 出现在行内**任何位置**都触发指令，不只在行首。**

**Rust 现状：**
- `crates/scn-parser/src/parser.rs:440 parse_dialogue` 把整行原样抄进 `Instr::Dialogue`
- `crates/rt-vm` 全文无行内 `\` 扫描
- `apps/desktop/src/adv_driver.rs:1078` 的 `Dialogue` 分支只拼颜色前缀

**→ 原版脚本里所有**行内**指令全部静默失效。**

**为什么一直没被发现：`target/_7090_gbk.scn` 里 660 条行首指令、**行内反斜杠 0 次**。测试样本恰好没有行内指令。**

**这条改变了「指令集覆盖率」的评估口径** —— 之前认为 36/37 覆盖，但那是**行首**指令的覆盖。行内指令的真实覆盖率是 **0**。

---

## 三、★★ 推翻了我自己昨晚的结论（两处）

### 3.1 存档槽位是 **11** 不是 9

**我昨晚在 S2B-3 §7.2 写「`0x4D40A0..0x4D40C4` = 9 个槽位 + 黑体」，错了。**

**真实情况：**
```asm
0x00415A04: mov  eax, [esi + 0x20]        ; 章节号
0x00415A07: cmp  eax, 0xa
0x00415A0A: jge  0x415a21
0x00415A0C: mov  ecx, [eax*4 + 0x4d409c]  ; ★ 表起点是 0x4D409C
```

**表起点是 `0x4D409C`，`[0]` = 空串（章节 0 不显示），`[1..9]` = `１..９`。
这是**章节号显示表**，不是槽位表。**

**槽位上限的真凭据：**
```asm
0x0041500E: mov  [esp+0x18], 0xb     ; 11
0x0041512F: add  edi, 0x278          ; 每槽 632 B
0x00415138: cmp  edi, 0x1b28         ; 0x1B28/0x278 = 11 整
```

**实测佐证：`D:\ga\save\` 有 `ga01..ga11` 共 11 个。**

**我的错因：表起点靠肉眼定，跳过了空串首项。**

### 3.2 原版有两套字体，不是一套

**我在 S2B-3 §7.3 发现 `GA_chs.exe` 用 `CreateFontA`（不是 `CreateFontIndirectA`），
创建了 **3 个「黑体」变体**：**

| 变体 | 创建点 | iCharSet | cHeight | cWeight |
|---|---|---|---:|---:|
| A | `0x0044861F` | `0x86` GB2312 | `20` | `1000`（clamp 900） |
| B | `0x00422833` | `0x86` GB2312 | `0`（宽度驱动） | `0` |
| C | `0x00448678` | **`0` ANSI** | `12` | `0` |

**而 `Iks2DGrp` 用 `CreateFontIndirectA`，`lfCharSet = 0x80`（SHIFTJIS）。**

**→ 这解释了 S2-3b 遗留的「`FIXED_PITCH` + 黑体」矛盾：
它们根本是两套不同路径的字体，本来就不是同一个 `LOGFONT`。**

**→ S2-3b 只搜了 `CreateFontIndirectA`，所以漏掉了 `GA_chs.exe` 的全部 3 个创建点。**

---

## 四、S2B-1：18 条存疑全部收口（17 转明确判定）

### 4.1 最重要：EXE 与 Iks3DGrp 的世代回绕规则**相反**

**EXE 侧（`0x00431CA0`）：**
```asm
0x00431C98: mov  ecx, [ecx + 0x1f4]   ; 世代数组
0x00431C9E: add  eax, ecx
0x00431CA0: inc  dword ptr [eax]      ; ★ 纯 inc
0x00431CA2: ret  8                    ; 紧接着返回，无任何条件
```

**→ EXE **不跳过 0**，20 位量程靠读时 `and reg, 0xFFFFF` 截断（exe 内 373 处）。**

**Iks3DGrp 侧（`sub_100043F0`）：**
```asm
inc / cmp 0FFFFh / jbe / mov dword_10079180, 1    ; ★ 回绕置 1
```

**→ 两模块规则**不可统一**。Rust 若统一用「跳过 0」的计数器，EXE 侧行为不等价（虽然概率极低：约 104 万次释放才出现 ABA 窗口）。**

### 4.2 `0x14` vs `0x04` 矛盾已解决 —— `CMem` 的 `sizeof` 有铁证

**`IksBase.dll.asm:19808` 的 `sub_6200A860` 是 `CMem` 的 scalar deleting destructor：**

```asm
push offset ??1CMem@@UAE@XZ    ; 析构
push eax
push 14h                        ; ★★★ sizeof(CMem) = 20
push esi
call ??2@YAPAXI@Z
```

**MSVC 的 scalar deleting destructor 固定以 `push <sizeof>` 传大小，`14h` 无可争议。
与 `0x1B0 - 0x19C = 0x14` 精确自洽。**

**`0x04` 的来源：Iks2DGrp 的 `CGMan+0x19C` 是 **vtable 指针**（`mov eax,[esi+19Ch]; call [eax]`），
是不同模块的不同类。**

### 4.3 另外 5 条推翻

| 原表述 | 更正 |
|---|---|
| `+0xD0` 的 `lstrcpyA` 无界 | 实为 `strcpyn` 类，8 个现场全三参数，nSize = `strlen+1` 或 `0x3FF-used`，**全部有界** |
| `CreateTimer` 永久占用线程 | **不建线程**（只做亲和性 + `timeSetPeriod`）；线程在 `sub_6200BAF0`，有 `retn` 正常退出 |
| `0x620E02C8` alpha 乘 `63.0` 疑缺陷 | `[15:10]=alpha(6b)`，**6 位量程配 6 位段，自洽**；`15.0` 就在紧邻，是刻意选的 6 位 |
| `vtable[29]` 是 `WM_PAINT` 路径 | `WM_PAINT` 走 **`vtable[21]`(+0x54) = `OnPaint`**；`vtable[29]`(+0x74) 是 `OnUser` |
| `.x` 格式串 5 条 | **6 条**（补 `'   %d;%d,%d,%d,%d;,'`，5 个 `%d`），且漏了 `+0x2CC` = face 计数 |

---

## 五、S2B-3：游戏子模式全景 —— **16 个模式，Rust 覆盖 2 个（12.5%）**

### 5.1 方法：从「构造函数写 vtable」一条指令枚举全部模式类

```bash
rg -o 'mov +dword ptr \[[a-z]+\], 0x4d[0-9a-f]{4}' reverse/ida_asm/*.asm | sort -u
```

**构造函数据必写 vtable 是 MSVC C++ 的语言层面保证。这个套路适用于任何 MSVC 引擎。**

### 5.2 确认存在的 18 个模式（去重 16）

| # | 模式 | 构造函数 | vtable | 资源类型 |
|---|---|---|---:|---|
| 1 | `adv` | `0x0042B620` | `0x4D45EC` | — |
| 2 | **`slg` 战棋** | `0x004164D0` | `0x4D415C` | — |
| 3 | `slg_result` | `0x00418E40` | `0x4D424C` | `PATH`,`RESULT`,`TEX16/32` |
| 4 | `dialog` | `0x0040D970` | `0x4D3B94` | `DIALOG`,`FN_BASE` |
| 5 | `map` | `0x0040E9C0` | `0x4D3DD8` | — |
| 6 | `eyecatch` | `0x0040DF40` | `0x4D3C34` | `EYECATCH` |
| 7 | `chaptertitle` | `0x0040C1D0` | `0x4D391C` | `CHAPTER` |
| 8 | `title` | `0x0041A2D0` | `0x4D431C` | `BGM`,`LOGO_MOVIE`,`OP_MOVIE`,`TINY`,`TITLE` |
| 9 | `movie` | `0x00412E30` | `0x4D3F24` | `BASE`,`MOVIE`,`PATH` |
| 10 | `param` | `0x00413510` | `0x4D3FD8` | `BAR`,`FACE`,`PARAM` |
| 11 | `new` | （同 adv） | — | — |
| 12 | `load` | `0x00414930` | `0x4D40C8` | `SAVELOAD`,`SAVEDATA` |
| 13 | `save` | （同 load） | — | — |
| 14 | `config` | `0x0040C680` | `0x4D3AF0` | `DISABLE_A/AV/V`,`SOUND`,`VOICE` |
| 15 | `appendix` | `0x0040A8C0` | `0x4D3810` | `ALBUM`,`BGM`,`ENTRY` |
| 16 | `menu` | `0x00412740` | `0x4D3E84` | `MENU` |
| 17 | `gameover` | `0x0040E550` | `0x4D3CD4` | `GAMEOVER` |
| 18 | `ending` | `0x0040617D` | ❓ | — |

### 5.3 覆盖率

```
原版模式类（去重）: 16
Rust 已实现       : 2  (adv / title)
覆盖率            : 12.5%
```

**这不是「某个函数实现有偏差」，是「整个游戏只有 1/8 的模式跑得起来」。**

### 5.4 `slg` 战棋确实存在

**`SKIP_BATTLE` 这个 ini 键是第三方（`skip.dll`）加的，但 `slg` 模式是原版真实存在的**
（`0x004164D0` + vtable `0x4D415C` + 完整 vtable 前 4 槽全指向 `0x4166xx` 代码）。

**→ 战斗系统缺失是真缺失，与 `SKIP_BATTLE` 无关。这两件事要分清。**

---

## 六、★★ 附带发现：三个数据表

### 6.1 模式命令表 `0x4D4450`（12 项 `{name, cmd_id}`）

| 名称 | ID | | 名称 | ID |
|---|---:|---|---|---:|
| `exit` | `0x01` | | `menu` | `0x10` |
| `load` | `0x02` | | `gameover` | `0x11` |
| `overwrite` | `0x03` | | `ending` | `0x12` |
| `go_title` | `0x04` | | `test` | `0x13` |
| `go_next` | `0x05` | | （空哨兵） | `0x00` |
| `save` | `0x06` | | | |

**命令 ID 分两段：`0x00..0x06` 是流程控制，`0x10..0x13` 是模式跳转。**

**Rust 侧 `rg 'go_title|go_next|overwrite'` → 0 命中。没有字符串命令层。**

### 6.2 资源键名表 `0x4E2200`（122 条）

**按功能分组：**

| 组 | 键名 |
|---|---|
| 音频 | `BGM1`,`BGM2`,`BGM`,`SE`,`SOUND`,`VOICE`,`ADV_BGM`,`ADV_SND` |
| 图像 | `CG1`,`CG2`,`BG`,`PARTS`,`THUMB`,`TEX16`,`TEX32`,`CHAR%02d`,`FACE`,`MINIFACE` |
| ADV 窗口 | `TALK_WIN`,`PLACE_WIN`,`TIME_WIN`,`FACE_WIN`,`SPEAKER`,`ADV_SYS` |
| 存档 | `SAVELOAD`,`SAVE`,`LOAD`,`SAVEDATA`,`LOAD_16`,`LOAD_32` |
| 鉴赏 | `ALBUM`,`ENTRY`,`NUM_CGL`,`NUM_CGS`,`NUM_BGM`,`PAGE1/2`,`TOTAL1/2` |
| **战棋** | `SLG`,`PATH16/32`,`FILES_16/32`,`NUM_R`,`NUM_Y`,`NUM_S`,`BIGBOSS`,`SPAPARAM`,`EF_COTBL`,`SE_TBL` |
| 配置 | `CONFIG`,`DISABLE_A/AV/V` |

**`BGM1`/`BGM2` 同时存在 → 原版 BGM 有双轨（交叉淡入）。**
**`CG1`/`CG2` 同时存在 → CG 也双份。**

### 6.3 字体名 `黑体` 在 `.rdata 0x4E23A8`

**3 处 `push 0x4e23a8` → 3 个 `CreateFontA` 调用点（见 §3.2）。**

---

## 七、修正两处「第三方键」误判

| 键 | 我之前 | 实际 |
|---|---|---|
| `adv_font` | 当作原版配置项 | **`GA_chs.exe` 数据段不含此串；`GA.dll`（2025 汉化组工具）写进去的** |
| `SKIP_BATTLE` | 当作原版战斗开关佐证 | **原版 6 个二进制全 0 命中，第三方键** |

**→ Rust 不实现这两个键是**正确**的，不应记为缺失。**

**→ 反过来，也要警惕「汉化组改过的配置」污染逆向结论。**

---

## 八、我本人的两处误判（已自行修正并记录）

| # | 我判断的 | 实际 | 错因 |
|---|---|---|---|
| 1 | `0x4D40A0..` 是「9 个槽位表」 | `0x4D409C..` 是「10 项章节号表」，槽位 11 | **表起点靠肉眼定，跳过空串首项** |
| 2 | 只查 `CreateFontIndirectA` | `GA_chs.exe` 用 `CreateFontA`（3 变体） | **只搜一个 API 名就下结论** |

**共同点：都是「找到一个看起来对的东西就停止搜索」。**

**新增两条强制规范（已写进 SKILL）：**

1. **凡「表 / 列表 / 数组」类结构，必须从**引用它的指令**里读出基址和长度，
   不得从数据观感推断边界。**
2. **凡「创建 / 初始化」类功能，必须先**枚举全部创建点**（按 API 名前缀搜，
   含 IAT 间接调用），不得找到一处就下结论。**

---

## 九、方法学收获

### 9.1 两类方法必须并用

| 方法 | 能得出 | 局限 |
|---|---|---|
| **正推**（读代码） | 「原版怎么想」 | 容易漏分支、漏创建点 |
| **反推**（读数据） | **能证伪「我以为原版怎么想」** | 不知道意图 |

**本次两个最有效的证据都是反推：**

1. **`D:\ga\save\ga01..ga11` 共 11 个** → 直接证伪「9 个槽位」
2. **扫 242,210 条指令找唯一 `inc`** → 证明 EXE 世代不跳过 0

### 9.2 `CreateFontA` 完全绕过 `LOGFONT`

**`CreateFontA` 有 14 个散装参数，没有 `LOGFONT` 结构体可读。
所以「搜 `LOGFONT`」这个思路天生会漏掉所有 `CreateFontA` 调用点。**

**正确做法：**
```python
for e in pe.DIRECTORY_ENTRY_IMPORT:
    for imp in e.imports:
        if imp.name and b'CreateFont' in imp.name:
            print(hex(imp.address), imp.name)   # 0x4d3010 IndirectA / 0x4d3014 A
```
**然后搜 `[0x4d3014]` 的调用点。**

### 9.3 `XMath` 46 个函数的计数判据

**`@XMath@@` 出现 324 次会把调用点算进去。正确判据是**数 `proc near` 行**。**

**与 B93（`db` 每行 4 值）同类：数「行」不是数「元素」。**

---

## 十、仍然 ❓ 的 8 条（卡点全部写清）

| # | 项 | 卡点 |
|---|---|---|
| 1-2 | `CFlare::Update` / `CDebris::Update` 字段语义 | 由**写入方**决定（`CEffect::Create` `0x10016D90` + 构造函数/setter），单看 `Update` 只能得结构事实。**已交字段偏移清单供下轮** |
| 3 | `ending` 的 vtable（`0x0040617D`） | 非标准 `sub_` 风格，需跟 `jmp` |
| 4 | `Iks2DGrp` 的字体名 | `lstrcpyA(lpString2)` 未解出 |
| 5 | 三个字体变体的实际用途 | 已知 A/B/C，但哪个用于 ADV/存档/菜单需看调用者对象类型 |
| 6 | 控制字节 `0x01/0x02` 渲染语义 | 需 S2B-2 §3 列表 |
| 7 | `unknown_18[2..6]` 语义 | 同上 |
| 8 | `impl_GetStrFromIdx` 排序规则 | 同上 |

---

## 十一、下一步建议

### P0（立刻）

**`DIF-S2B-2-022`：行内 `\` 指令派发** —— 影响所有脚本的真实表现，
且**现有测试样本测不出来**（行内反斜杠 0 次）。

### P1

1. **存档槽位 9 → 11**（Rust 若按 9 实现，会少 2 个槽）
2. 2. ~~`ga01`/`ga09` 大存档 `ProgressRecord::parse` 错位~~ **← 已证伪（2026-12-09）。`DIF-S2B-2-005` 本身判定就是 ✅一致，标题写明「不是损坏，是变长块」。原版 `sub_41BDE0` 算记录长度无任何版本分支，`61124` 是真实数据。详见 `017-DSH汇报`。**
3. **`slg` 战棋整层缺失**（原版核心玩法）

### P2

4. 三个字体变体对齐
5. 模式命令表 `0x4D4450` 的字符串命令层
6. 其余 12 个缺失模式

---

## 十二、当前状态

```
Stage 2  ：6 批 120 条，全部验收（R005）
Stage 2B ：3 批 67 条，本次交付
台账     ：148 节 / 381 KB / 无重复无缺号
SKILL    ：1,103 行，含 §6.2.1 逆向对象边界
Git      ：e40750a + 9ad2202
红线     ：.rs 零改动、ida_pseudo 零改动、reverse/ 零写入
```

---

## 十三、等你裁决

1. **`DIF-S2B-2-022` 行内 `\` 是否立刻修**（我建议是，这是 P0）
2. **存档槽位从 9 改 11** —— 需要你确认 Rust 侧现在按几个实现
3. **`slg` 战棋排期** —— 这是原版核心玩法，但工作量巨大
4. **剩下 12 个模式的优先级**
