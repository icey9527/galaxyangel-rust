## 补充记录 B155：`CFlare`/`CDebris` 字段语义关闭 + S2B-1 §21 的 8 条更正回填上游

**日期**：2026-12-09
**代理**：fix-c（task-3）
**性质**：只读 `reverse/`，只改文档，未改任何 `.rs`。

---

### B155-1 · 8 条更正全部回填（8/8，0 遗留）

`S2B-1-存疑收口.md` §21 列出的 8 条对上游 `S2-*` 差异单的更正，**之前 8 条都没回填**，
本次逐条核对后全部补入上游文件，并在每条被更正的原句附近加
`> ⚠️ 2026-12-09 更正（出处：S2B-1-存疑收口.md §N）` 块，同时把判定状态从 `❓` 改为 `✅`。

| # | 更正内容 | 上游文件 | 回填位置 |
|---:|---|---|---|
| 1 | `0x8000`→减`0x10000` 机制不存在，实为 `movsx`（7 处） | `S2-1a-Title与Config.md` | `DIF-S2-1a-020` |
| 2 | 「BT.709」标签错，三常量非 BT.601；通道语义 RGB vs 地址序 GBR | `S2-1a-Title与Config.md` | `DIF-S2-1a-022` |
| 3 | 格式串 5→6 条（另有第 7 条 `0x4E3570`）；`+0x2C4` 是 `sscanf` 目标非 `CMem`；补 `+0x2CC`；返回 0/1 | `S2-1a-Title与Config.md` | `DIF-S2-1a-015` |
| 4 | `0x14`(EXE `CScene` 内嵌 `CMem`) vs `0x04`(Iks2DGrp `CGMan` 指针) 不同类；主语该改 | `S2-3a-Iks2DGrp渲染.md` | `DIF-S2-3a-015` |
| 5 | `WM_PAINT` 走 `vtable[21]`(+0x54)；`vtable[29]`(+0x74)=`OnUser` | `S2-3b-IksApp窗口与字体.md` | `DIF-S2-3b-011` |
| 6 | EXE 世代 `0x00431CA0` 纯 `inc`，**不跳过 0**；两模块规则不同 | `S2-1b-ADV驱动与Backlog与输入分发.md` | `DIF-S2-1b-008` + 「Rust 侧待办」表 P3 行 |
| 7 | EXE 不调用 `lstrcpyA`；用三参数有界拷贝 `0x4D33A8`；`+0xD0` 是 `nSize` | `S2-1b-ADV驱动与Backlog与输入分发.md` | `DIF-S2-1b-014` |
| 8 | `CreateTimer` 不建线程；线程在 `sub_6200BAF0` 且 `StartAddress` 有 `retn 4` | `S2-1b-ADV驱动与Backlog与输入分发.md` | `DIF-S2-1b-016` |

**附带修正（§21 未列出的第 9、10 处）**：
- `S2-1b` 的「Rust 侧待办」表 P3 行原写「12 位索引 + 20 位世代 + **回绕跳过 0**」，
  「跳过 0」对 EXE 无依据 ⇒ 已加删除线并注明「只有 Iks3DGrp 跳过」。
- `S2-1b-008` 的「行为差异摘要」原写「EXE 侧 20 位**未取到证据**，不能断言」⇒ 已改为已证实。

**§21 原表行号问题（重要）**：§21 记的是**改前**行号（`S2-1a L1075/L1119-1125/L836` 等），
回填后每处插入更正块，**行号已全部漂移**。后续定位请用**条目 ID**（`DIF-S2-xx-xxx`），不要用行号。

---

### B155-2 · `CFlare::Update` / `CDebris::Update` 字段语义 → **由 `❓` 关闭为 `✅`**

原卡点：「需要 `CEffect::Create`(`0x10016D90`) + `CFlare`/`CDebris` 构造函数体」。
**四个函数全部取到，且两个构造函数有 Ghidra 独立复核。**

| 目标 | 符号 | 地址 | asm 位置 | Ghidra 复核 |
|---|---|---|---|---|
| `CFlare` ctor | `??0CFlare@@QAE@PAVCMObjMgr@@PAVCMScene@@@Z` | **`0x10017D20`** | `:42249..42386` | `ghidra_query.py dec --prog Iks3DGrp.dll --addr 0x10017d20` **逐字段一致** |
| `CDebris` ctor | `??0CDebris@@QAE@AAVCMScene@@@Z` | **`0x10014DE0`** | `:36916..36964` | `... --addr 0x10014de0` **逐字段一致** |
| `CFlare::Open`（键名锚点） | `?Open@CFlare@@QAEJPBD@Z` | `0x10017FC0` | `:42562..42941` | — |
| `CDebris::Init`（索引锚点） | `?Init@CDebris@@QAEJPBD@Z` | **`0x10014F00`** | `:37038..37296` | — |
| `CDebris::Reset` | `?Reset@CDebris@@QAEJXZ` | **`0x100152D0`** | `:37460..37530` | — |
| `CEffect::Create` | `?Create@CEffect@@QAE?AV?$Handle@UtagEffect@@@@K@Z` | **`0x10016D90`** | `:40204..40490` | `... --addr 0x10016d90` 显示 `FUN_100013f0(iVar1 * 0x1c)` 一致 |

#### ★ 方法论修正：这两个类**没有 vtable**，「构造函数必写 vtable」套路不适用

```
grep -c '??_7CFlare@@6B@|??_7CDebris@@6B@|??_7CEffect@@6B@'  Iks3DGrp.dll.asm
→ 0
```

`CFlare`/`CDebris`/`CEffect` 都是**纯数据类**（无虚函数），构造函数里**没有 vtable 安装点**。
任务书建议的「`mov dword ptr [reg], 0x1001xxxx` 找 vptr」在这三个类上会 **0 命中**。

**正确的高效定位法**：`off_1006EDB8` 是 `Iks3DGrp` 的 **PE `AddressOfFunctions`（rva 编码）**，
不是虚表（见 skill §3.0.24）。按它里面的导出名找 `??0` 前缀即可：
```
off_1006EDB8  dd rva ??0CDebris@@QAE@AAVCMScene@@@Z, rva ??0CEffect@@QAE@AAVCMScene@@@Z
              dd rva ??0CFlare@@QAE@PAVCMObjMgr@@PAVCMScene@@@Z, rva ??0CMObjMgr@@QAE@XZ
```

#### 语义锚定方式（不是推断，是直接映射）

- **`CFlare` → `.mox` 配置键名直接写字段**（`?Open@CFlare` 里）：
  | 键（`.data` 串） | 字段 | 换算 |
  |---|---|---|
  | `ShinyRadius` | `+0x20` | `atof` 后**平方** |
  | `ShinyLv` | `+0x24` | `atof` |
  | `ShinyDec` | `+0x28` | `atof` |
  | `ShinyColor` | `+0x34`（`new(0x10)` 数组） | `atoi` 三数 ×`1/255` → `[0][4][8]`，`[0Ch]` 由 Update 写 alpha |
  | `FlareInc` | `+0x2C` | `atof` |
  | `FlareDec` | `+0x30` | `atof` |
  | `Number` | `+0x18` | 元素总数（累加后 `fild`→`fstp`） |

- **`CDebris` → `Init` 的数字索引 → 字段写入对**（`GetStrFromIdx(1..10)`）：
  1→`+0x14`（并自乘写 `+0x18`）、2→`+0x1C`、3→`+0x20`、4→`+0x24`、5→`+0x28`、
  6→`+0x2C`、7→`+0x30`、8→`+0x34`（索引 2..8 全部是**平方值**：`fst`+`fmul st,st(1)`）、
  9→`+0x38` 颜色数组（`strtok`,`atoi`×`1/255`）、10→`+0x3C`（**不平方**）。

#### 关键常量真值（`pefile` 直读，imagebase `0x10000000`）

| VA | float | 含义 |
|---|---:|---|
| `0x100672B4` | `1.0` | 归一化基准 |
| `0x100672B8` | `0.0` | 零判定 |
| `0x100672A4` | `0.5` | 量化四舍五入 |
| `0x100672B0` | `255.0` | `0..1`→`0..255` |
| `0x100674B4` | `0.003921568859`（`1/255`） | `0..255`→`0..1` |
| `0x100683B8` | `2.0` | — |
| `0x100683BC` | `0.8` | — |
| `0x100683C0` | `0.2` | — |
| `0x100683C4` | `0.125` | `_rand` 散布 |
| `0x100683C8` | `0.25` | `_rand` 散布 |
| `0x100683CC` | `0.01` | `CFlare+0x1C` 下限阈值 |
| `0x100674D0` | `3.14159274`（π） | `_rand`→角度 |
| `0x100674D4` | `3.0518509e-05`（`1/32768`） | `_rand()`→`[0,1)` |

#### 构造函数常量（直接反解，全部精确）

`CDebris` ctor（`0x10014DE0`）：
```
+0x10 = 0x12C      = 300
+0x14 = 0x43FA0000 = 500.0
+0x18 = 0x48742400 = 250000.0   (= 500²)
+0x1C = 0x41C80000 = 25.0
+0x20 = 0x42800000 = 64.0
+0x24 = 0x48610000 = 230400.0   (= 480²)
+0x28 = 0x486A7900 = 240100.0   (= 490²)
+0x2C = 0x4A095440 = 2250000.0  (= 1500²)
+0x30 = 0x3D23D70A = 0.04
+0x34 = 0x41C00000 = 24.0
+0x3C = 0x3E4CCCCD = 0.2
+0x40 = 1（「需重置」标志）
+0x38 = new(0x10)，4 × 1.0（颜色 RGBA）
+0x44 = new(0x0C)（相机/参考位置 xyz）
```
`CFlare` ctor（`0x10017D20`）：
```
+0x1C = 1.0    +0x20 = 1.0    +0x24 = 0.0    +0x3C = 0.0
+0x08/+0x0C = new(0x0C) 自环链表头
+0x10 = new(4) 存 0（模型句柄）
+0x14 = new(0x0C)（位置 xyz 指针）
+0x34 = new(0x10)（ShinyColor 4×float）
+0x38 = new(0x50)（量化颜色块：4 × 0x14 stride，每第 5 个 dword = 0x00FFFFFF）
```
`CEffect::Create`（`0x10016D90`）：`count*28` 分配（`lea eax,[esi*8]; sub eax,esi; shl eax,2`），
`add ecx,1Ch` 步长清零 → **元素 28 B 再次独立确认**。

---

### B155-3 · 仍需下一轮的（诚实边界，**不阻塞判定**）

1. **`CFlare::+0x38`（`new(0x50)`）块内布局 ↔ Update 写入偏移的对应关系**未定案。
   Update 写该块的 `+0x38`/`+0x3C`/`+0x40`/`+0x4C`（4 个偏移已实证），
   但 ctor 用的是 `4 × 0x14 stride`（80 B），两者如何对应需逐偏移读 `0x10018F00..0x100191A0`。
   → **需另立批次**；不影响「Rust 无对应实现」判定。
2. **`CDebris` 的 `+0x1C/+0x20` 与 `+0x24/+0x28` 哪段淡入哪段淡出**未定案。
   两段线性插值的结构（`fsub`/`fdivp`/`fsubr 1.0`）可确证，比较取小可确证，
   但两个区间的语义标签需走完 `0x100159E0..0x10015D00` 浮点栈，或运行期对照已知 `Debris` 配置。
   → 不影响判定。

---

### B155-4 · 撤回/修正的旧结论

| 出处 | 旧表述 | 更正 |
|---|---|---|
| `S2B-1` §15.3 | `CFlare+0x19C` = 每帧写入的角度/朝向累加量 | **撤回**。`CFlare::Update` 内 `19Ch` 出现 **0 次**（`sed -n '43168,44313p' \| grep -c '19Ch'` → `0`）。等价物是 **`+0x3C`** |
| 台账 `01-summaries/Iks3DGrp.md:424` | 「64 字节视图矩阵」（暗示为成员） | **修正**。64 B 视图矩阵是 `rep movsd ecx=10h` 的**栈上局部拷贝**，不是 `CDebris` 成员 |
| `S2-4` `DIF-S2-4-009` | 「`_rand` 随机散布」未复核 | **已复核**：`_rand()` × `1/32768` × `0.25` `-` `0.125` × `π`，常量真值见 B155-2 |

---

### B155-5 · 红线遵守

- `reverse/` **零写入**（只读 `Iks3DGrp.dll.asm`）。
- **未改任何 `.rs`**。
- 临时脚本：本次全部用 `ops_bash` 内联 `python - <<'EOF'`，**未落盘任何临时脚本**；
  `_tmp/fix-c/` 只含本文件。
- 未触碰 `S2B-2-*.md`、`S2B-3-*.md`（由 fix-a/fix-b 负责）。
- 未直接改主台账 `04-核心结论台账.md`。
