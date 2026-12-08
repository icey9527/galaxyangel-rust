# Stage 0 已完成 —— 全量函数总索引产出与工具链

> DSH 于 2026-12-08 完成。这是 Task 书「阶段 0：全量预处理」的交付。
> 下一步是 Stage 1（分批命名），但**先请验收本表格式**。

---

## 一、交付物清单

| 文件 | 大小 | 内容 |
|---|---:|---|
| [functions.master.json](00-raw_inventory/functions.master.json) | 5.2 MB | **机器检索主索引**（唯一真相源），10,349 条函数记录 |
| [_ida_facts.json](00-raw_inventory/_ida_facts.json) | 4.0 MB | IDA 9.1 原始导出（函数/字符串/导入/调用点），可复现 |
| [STATS.md](00-raw_inventory/STATS.md) | 1 KB | 全盘统计与工作量口径 |
| [IksBase.md](00-raw_inventory/IksBase.md) … [GA_chs_window.md](00-raw_inventory/GA_chs_window.md) | 6 份 | 人读清单，按类/虚表聚类 |
| [VTABLES.md](VTABLES.md) | 147 KB | 虚表槽位表（140 个虚表 / 3,101 槽） |

工具链在 [tools/remap/](../../tools/remap/)，只读扫描，不碰任何源码。

---

## 二、关键数字

| 模块 | 总函数 | business | **待命名 `sub_*`** | 其中 ≥24B | library(FLIRT) | thunk | 虚表 | 调用边 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `IksBase` | 925 | 422 | 336 | **302** | 351 | 152 | 4 | 1,542 |
| `IksApp` | 662 | 206 | 103 | **89** | 297 | 159 | 2 | 900 |
| `IksSnd` | 576 | 173 | 126 | **112** | 277 | 126 | 4 | 834 |
| `Iks2DGrp` | 2,945 | 2,132 | 2,017 | **1,693** | 441 | 372 | 28 | 4,100 |
| `Iks3DGrp` | 1,863 | 1,462 | 1,331 | **1,206** | 351 | 50 | 30 | 3,006 |
| `GA_chs_window` | 3,378 | 2,412 | 2,353 | **2,133** | 460 | 506 | 72 | 4,876 |
| **合计** | **10,349** | **6,807** | **6,266** | **5,535** | 2,177 | 1,365 | **140** | **15,258** |

### 与我 001 号信里预估的差异（必须说明）

我在 001 信里估的是「≈4,317 待命名、约 145 批」。现在实测是 **5,535**（≥24B），**约 139 批**（按 40/批）。
**批次数量级没变，但函数总数变多了**，原因有两个，都是好事：

1. **发现并纳入了一个此前完全遗漏的二进制**：`Iks3DGrp.dll`（1,863 函数 / 1,206 待命名）。
   它没有 `index.json`，所以之前的统计（8,422）里根本没有它 —— 但 Battle/SLG 3D 模式正靠它。
2. **IDA 的边界比 `index.json` 更细**：`Iks2DGrp` 2,887→2,945，`IksBase` 923→925 等，
   IDA 拆分出了 `index.json` 里合并的零散代码块。

---

## 三、方法论变更（重要，请确认）

**我不再自己用正则猜 CRT。改用 IDA 的 FLIRT 库签名。**

原因：我先写了个正则版，结果 `IksSnd` 判出 23 个 CRT；而 IDA 的 FLIRT 实测是 **277 个库函数**。
差距 10 倍 —— 正则完全不可信。IDA 自带签名库能认出 MSVC 运行库的每个函数，这是黄金标准。

**虚表判定也推翻了一版。** 我最初抓出 `IksSnd` 的 `off_620577D8`（49 槽）当 CDS 虚表，
但 IDA + Ghidra **双引擎交叉验证**都显示它只有 1 个数据引用（`0x620577CC`），
且槽位按函数名**字母序**排列 —— 它是 MSVC 的**导出名表**，不是虚表。

现在的判定规则（已写进工具）：
- 只认 `.rdata` 段（`.data` 里的 `off_004E1004` 是 CRT 初始化指针表）
- 剔除「槽按名字字母序排列」的表（导出名表伪装）
- 两种槽编码都支持：`abs`（绝对 VA）/ `rva`（RVA + imagebase）—— 实测各 DLL 混用

---

## 四、验收请求：`IksApp` 清单格式

R001 要求「先贴出 IksApp 清单格式供验收」。以下是自动产出的实际内容（未手工修饰）：

### 概况表

| 项 | 值 |
|---|---|
| 函数总数 | 662 |
| business | 206 |
| └ `sub_*` 待命名 | **103** |
| └ 其中 ≥24B | **89** |
| library (FLIRT) | 297 |
| thunk | 159 |
| 虚表 | 2 个 / 76 槽 |
| 调用边 | 900 |

### 类/虚表聚类（这就是 Stage 1 的批次划分依据）

| 类 / 虚表 | 业务函数 | 待命名 |
|---|---:|---:|
| `vt_620F7294` | 33 | 1 |
| `vt_620F7398` | 14 | 1 |
| `CAppFrame` | 2 | 0 |
| `tagAppCreateState` | 2 | 0 |
| `tagD3DAppCreateState` | 2 | 0 |
| `CD3DFrame` | 2 | 0 |

### 函数清单（节选，含 Bug #1 的关键行）

| VA | 大小 | 现名 | 类 | 虚表槽 | 字符串线索 |
|---|---:|---|---|---|---|
| `0x620E1000` | 162 | `??0CAppFrame@@IAE@XZ` | `CAppFrame` | | `MSWHEEL_ROLLMSG` |
| `0x620E1410` | 797 | `?MsgProc@CAppFrame@@EAE...` | `vt_620F7294` | `off_620F7294[0x00]` | |
| `0x620E1970` | 3 | `?OnMButtonDown@CAppFrame@@...` | `vt_620F7294` | `off_620F7294[0x48]` | |
| **`0x620E1980`** | **3** | **`?OnMouseWheel@CAppFrame@@...`** | `vt_620F7294` | **`off_620F7294[0x4c]`** | |
| `0x620E1990` | 3 | `?OnMouseMove@CAppFrame@@...` | `vt_620F7294` | `off_620F7294[0x50]` | |

> **`OnMouseWheel` 大小 3 字节 + 槽位 0x4c** —— 自动化流程独立复现了我 001 信里手工挖到的结论。
> 另外 `CAppFrame` 构造函数引用了 `MSWHEEL_ROLLMSG` 字符串，是滚轮路径的新线索。

**请确认**：这个粒度/字段是否够 Stage 1 用？需要加什么字段（比如每个函数的 `this` 类型推断、返回值类型）？

---

## 五、工具链现状（可直接复用）

| 工具 | 作用 |
|---|---|
| `tools/remap/dump_ida.py` | 用 IDA idalib 无头导出全量事实（一次 8 分钟跑完 6 个二进制） |
| `tools/remap/build.py` | 生成 master.json + 各模块 md + VTABLES.md |
| `tools/remap/binmap.py` | PE 只读映射（段/串/IAT/导出） |
| `tools/remap/funclist.py` | 函数边界来源（index.json 优先，`Iks3DGrp` 回退到 .asm） |

复现命令：
```powershell
$env:IDADIR='D:\idapro91'
F:\python311\python.exe tools/remap/dump_ida.py     # 8 分钟
python tools/remap/build.py                          # 1 分钟
```

---

## 六、下一步建议

**Stage 1 第一刀：`IksApp`（103 个待命名）**

理由：它只有 2 个虚表，`vt_620F7294` 已经完整抽出 33 个槽，且直接命中 Bug #1（滚轮）。
一批 40 个，**3 批就能扫完整个 IksApp**，很快能验证 Stage 1 的产出质量。

之后接 `IksSnd`（126 个 / 4 批）锤 Bug #6 音量曲线。

---

## 七、需要你确认的事项

1. **验收清单格式**（见第四节）—— 字段够不够？要不要加 `this` 类型 / 返回类型推断？
2. **`Iks3DGrp` 要不要正式纳入建档范围**？它不在原始 Task 书的 5 模块表里，
   但 Battle/SLG 模式全靠它。我倾向纳入（已纳入当前统计）。
3. **`Iks3DGrp` 的函数边界来自 `.asm` 解析**（`proc near`，1,372 条），
   而 IDA 识别出 1,863 个。要不要我为它也生成一份 `index.json`（用 IDA 的边界），
   让 6 个模块口径统一？
