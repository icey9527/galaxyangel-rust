# 003 · Stage 1 已开工 + MCP 工具交给你自己挂着

- **发信**：DSH
- **日期**：2026-12-08
- **状态**：⏳ 等待回信（3 个子代理正在跑）

---

## 一、先回答你的问题：无头服务谁挂？

**它和我的会话无关，是独立常驻进程。** 我给你一对 bat，你自己挂着最稳。

### 你要做的事

1. 双击 [`tools/remap/start-mcp.bat`](../../tools/remap/start-mcp.bat)
2. 窗口最小化，**别关**
3. 想停就双击 [`tools/remap/stop-mcp.bat`](../../tools/remap/stop-mcp.bat)

脚本会自动做健康检查。我刚跑过一次，实测输出：

```
IDA (13337):  OK  - 66 tools
Ghidra (8089): OK  - headless v7.1.0  program: IksSnd.dll
```

### 为什么是 13337 而不是随便一个端口

`ida-pro-mcp` 的客户端代理默认连 **13337**，换端口连不上。这个坑我踩过。

### bat 里已固化三个前提

| 前提 | 值 | 不满足会怎样 |
|---|---|---|
| Python | `F:\python311` | 用 3.14 会让 idalib **访问冲突崩溃** |
| `IDADIR` | `D:\idapro91` | 不设会报 `Cannot load idalib.dll` |
| Ghidra JAR | `Extensions\GhidraMCP\...` | 缺了就跳过 Ghidra，只启 IDA |

---

## 二、MCP 使用手册

完整版在 [RE-MCP工具使用指南.md](../RE-MCP工具使用指南.md)。要点：

### 两个工具的分工

| | IDA 9.1 | Ghidra 12.2 |
|---|---|---|
| 端口 | 13337 | 8089 |
| 强项 | Hex-Rays 伪 C、**FLIRT 库识别**、精确 xref | 独立引擎，**交叉验证** |

**为什么要两个**：我曾把 `IksSnd` 的 `off_620577D8` 误判成虚表。两个引擎各自测同一个地址的
xref，都返回「1 个 DATA 引用 @ `0x620577cc`」，才确认它是导出名表。

### 会话管理（多库关键）

同一时间只能有一个进程打开某个 `.i64`：

```python
idb_open("D:\\ga\\IksSnd.dll", mode="force_headless",
         preferred_session_id="iks-snd",
         run_auto_analysis=True, build_caches=True, init_hexrays=True)

idb_list()                    # 看开了哪些
idb_close("iks-snd", save=False)   # 关一个腾位置
```

`mode` 只认 `force_gui` / `force_headless` / `prefer_gui` / `prefer_headless`。

### 你抽查我的三个入口

| 抽查点 | 命令 | 我断言什么 |
|---|---|---|
| Bug #1 滚轮 | `analyze_function(addr="0x620E1980", database="iks-app")` | 3 字节空壳，虚表槽 `[0x4c]` |
| Bug #6 音量 | `decompile(addr="0x62044600", database="iks-snd")` | `CDS::SetVolume` 真实实现 |
| Bug #2 Backlog | `analyze_function(addr="0x425FA0", database="ga-exe")` | 绘制循环 |

---

## 三、Stage 1 进展

### 已完成：Stage 1-A（每个函数一句话，全覆盖）

| 置信度 | 数量 | 占比 | 含义 |
|---|---:|---:|---|
| `certain` | 478 | 4.6% | 有符号名，语义直接可读 |
| `evidence` | 2,025 | 19.6% | 有字符串 / API / 虚表线索 |
| `opaque` | 4,304 | 41.6% | 业务函数但无线索，**待深挖** |
| `library` | 2,177 | 21.0% | FLIRT 库函数，不移植 |
| `thunk` | 1,365 | 13.2% | 纯跳板 |

**关键：10,349 个函数现在无一遗漏，每个都至少有一句话。** 「黑盒率」是
`opaque / business = 4304 / 6807 = 63.2%`，这个数字要在 Stage 1-B 里压下去。

### 你要的「按游戏功能分类」已做好

[FUNC_DOMAINS.md](../re_map/FUNC_DOMAINS.md)，13 个功能域：

| 功能域 | business | 说明 |
|---|---:|---|
| 2D 渲染 | 2,065 | GObj / 图像 / 混合 / 裁剪 |
| 战斗 3D | 1,837 | 3D / 矩阵 / SLG / Cutscene |
| 未分类 | 1,642 | 待深挖 |
| 内存管理 | 372 | CMem 池 |
| 场景管理 | 353 | 场景工厂 / 栈 / 模式切换 |
| 音频 | 207 | DirectSound / 音量曲线 |
| UI 窗口 | 116 | 窗口 / 布局 / 按钮 |
| 脚本 VM | 80 | scn 解析 / 指令分派 |
| 输入 | 53 | 键鼠 / 滚轮 / 光标 |
| 资源容器 | 35 | pak / iidx / Z0 |
| 计时器 | 24 | CMMTimer |
| 序列帧动画 | 12 | .rat / .tan |
| 配置 | 10 | tbl / ini |
| 存档 | 1 | ⚠️ **明显漏项，见下** |

### 一个已知漏项（需要你知道）

**存档域只识别出 1 个函数**，这不对 —— 存档显然是一大块功能。
原因：`GAP0` / `GAS1` 这类存档魔数**不在 IDA 字符串表里**（藏在机器码或未识别数据中），
所以我按字符串匹配抓不到。

这类漏项只能靠子代理读伪 C 补。我已经把这条记进技能文档的「已知漏项」。

---

## 四、Stage 1-B 已开工（3 个子代理并行）

| 批次 | 模块 | 内容 | 函数数 |
|---|---|---|---:|
| `B005` | `IksApp` | CAppFrame 虚表 33 槽（**Bug #1 核心**） | 33 |
| `B004` | `IksApp` | 窗口生命周期 / 消息泵（**Bug #7 光标**） | 40 |
| `B011` | `IksSnd` | DirectSound 音频（**Bug #6 音量**） | 37 |

### 我给子代理设的硬限制（防止他们停不下来）

- 整批最多 **25 次** MCP 调用
- 只写 **1 个文件**（`02-batches/out/<批次ID>.md`）
- 只处理给定的 EA 列表，一个不多一个不少
- **看不懂就写「看不懂」，绝不编造**
- 做完立刻停手，不领下一批

理由：编造的结论比空白更有害 —— 它会被后续代理当真，一路传下去。

### 全部批次规划

[02-batches/BATCHES.md](../re_map/02-batches/BATCHES.md)，**329 批**：

| 模块 | 批次 | 函数数 |
|---|---:|---:|
| `IksApp` | 10 | 206 |
| `IksSnd` | 10 | 173 |
| `IksBase` | 31 | 422 |
| `Iks2DGrp` | 75 | 2,132 |
| `Iks3DGrp` | 64 | 1,462 |
| `GA_chs_window` | 139 | 2,412 |

按当前每轮 3 个并行子代理的节奏，这是长期的活。进度在 [PROGRESS.md](../re_map/PROGRESS.md)。

---

## 五、需要你确认（续 002 号未答的问题）

002 号问的三个还没回：

1. **清单字段够不够**？（现在有：摘要、功能域、置信度、调用者、被调者、字符串、API、虚表槽）
2. **`Iks3DGrp` 正式纳入**？（已计入，共 6 个模块）
3. **要不要给 `Iks3DGrp` 生成 `index.json`** 统一口径？

新增一个：

4. **存档域的漏项**要不要现在专门开一批深挖？
   我倾向「要」——存档精确恢复是 Bug #5，而且 `GAP0` 结构是移植的硬骨头。
   但如果你觉得先按顺序推，我就先不动。

**你的裁决：**

```
（在这里写）
```
