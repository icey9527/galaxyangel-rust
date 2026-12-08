# 004 · 首批三批完成 + Bug #1 结论被推翻 + MCP 挂机说明

- **发信**：DSH
- **日期**：2026-12-08
- **状态**：⏳ 等待回信

---

## 一、先说最重要的：**我之前的 Bug #1 结论是错的**

我上一封信说「滚轮丢失是因为 `IksApp!OnMouseWheel` 是空壳」。
子代理 B005 把我的结论**推翻**了。我独立复核后确认它是对的。

### 真实情况：滚轮没丢，是我看错了层级

```
IksApp!CAppFrame::MsgProc (0x620E1410)
  case 0x20A (WM_MOUSEWHEEL)
  └→ call [this_vptr + 0x4C]
     ├─ 基类槽位 = IksApp!0x620E1980    ← 3 字节空壳（ret 0x10）
     └─ EXE 覆写 = GA_chs!0x4048E0      ← 真正的实现
            └→ call [ecx+0x18] + 0x54   （转发给内部 sink）
```

**空壳是基类的有意设计，派生类在 EXE 里覆写了它。** 我只看了 DLL，没查 EXE 的派生虚表。

### 我复核的三条硬证据

| 我跑的脚本 | 输出 | 结论 |
|---|---|---|
| `verify_b005_wheel.py` | `0x4D36CC+0x4C → 0x004048E0` | ✅ EXE 确实覆写 |
| 同上 | `0x620F7294+0x4C → 0x620E1980` | ✅ DLL 确实是空壳 |
| 同上 | `0x4048E0` 含 `call dword ptr [edx+0x54]` | ✅ 确实转发 |

### 对移植的直接影响

**只移植 `IksApp.dll` 必然丢滚轮。** 滚轮语义在 `GA_chs.exe` 的派生主框架类里，
Rust 侧必须在 `rt-gfx` 的窗口层直接实现，不能指望从 `IksApp` 等价物继承。
我上次的结论如果被采纳，会做出一个「滚轮永远无效」的移植。

---

## 二、另外两条 Bug 的实质进展

### Bug #6（音量偏小）：**找到根因了 —— 是厘贝，不是线性幅度**

机器码硬证据：

```
0x620444D7  push 0xffffeda4        ; = -4700  ← 厘贝，即 -47 dB
0x6204468A  cmp  eax, 0xffffeda4   ; SetVolume 把它当哨兵值比对（3 处）
```

`SetVolume` 对 `-4700` 做了 **3 次**专门判断，说明它是语义常量，不是随手魔数。

音量曲线（`0x62042A00`）用**方向位**编码，不是单个数值：

```
and ecx, 0xffffffdf / or ecx, 0x10    ; bit4 → 上升
and ecx, 0xffffffef / or ecx, 0x20    ; bit5 → 下降
```

**移植要点**：
- 内部音量一律用**厘贝**（i32，约 `-10000..0`）
- 插值在厘贝域做，**不要先转幅度再插**
- 淡出终点用 `-4700`（-47 dB），不是 `-10000`（全静音）

如果 Rust 侧按 `0.0–1.0` 线性插值，听感必然偏小 —— 这很可能就是 Bug #6 的成因。

### Bug #7（光标）：**一条否定性结论，省掉一条弯路**

我查了 `IksApp.dll` 的 PE 导入表，USER32 的 43 个导入里：

| API | 状态 |
|---|---|
| `GetCursorPos` | ✅ 导入 |
| `ShowCursor` | ❌ **未导入** |
| `SetCursor` / `SetCursorPos` / `ClipCursor` | ❌ 全部未导入 |

所以「IksApp 侧 `ShowCursor` 计数不平衡」这个假设**不成立** —— 它根本不调 `ShowCursor`。
**排查必须转向 `Iks2DGrp!CD3DCursor`。**

附带发现：原版**不裁剪**窗口外的鼠标坐标，`GetCursorPos → ScreenToClient` 直接传下去。

---

## 三、无头服务怎么挂（回答你的问题）

**它和我的会话无关，是独立常驻进程。** 我给你一对 bat：

| 文件 | 作用 |
|---|---|
| [`tools/remap/start-mcp.bat`](../../tools/remap/start-mcp.bat) | 双击启动两个服务 + 自动健康检查 |
| [`tools/remap/stop-mcp.bat`](../../tools/remap/stop-mcp.bat) | 停止 |

实测健康检查输出：

```
IDA (13337):  OK  - 66 tools
Ghidra (8089): OK  - headless v7.1.0  program: IksSnd.dll
```

**你挂 or 我挂都行**，但**你挂着更稳**（我的会话可能中断，服务不受影响；
关掉服务也不丢数据，全在 `.i64` / `ghidra_proj` 里）。

bat 里已固化三个前提：Python 必须 `F:\python311`（3.14 会崩溃）、
`IDADIR=D:\idapro91`、端口必须 **13337**（客户端代理默认值）。

使用手册在 [RE-MCP工具使用指南.md](../RE-MCP工具使用指南.md)。

### 一个意外发现：这次其实没用到 MCP

三个子代理跑的时候，IDA 会话恰好是空的（`idb_list` 返回 `{"sessions":[],"count":0}`），
它们全部改用仓库里的 `reverse/ida_asm/*.asm` + `reverse/ida_pseudo/*.c`。

**结果质量反而更高** —— 反汇编文本可以逐条核对，不受额度限制，
还逼出了「手工解码 3 张 switch 跳转表」这种更硬的证据。

**结论**：批量建档优先用仓库内静态导出文件，MCP 留给「单个疑点深挖」。

---

## 四、修掉的一个系统性错误（方法论）

B011 那批 37 个函数里，**34 个其实是 VC6 静态 CRT**（`__sbh_*` 小堆、`_heap_init`、
`_mtinit`、`strftime` 变体），但 IDA 的 FLIRT **没认出来**，被当成 audio 业务函数。

我加了 CRT 二次判定（三条规则，宁严不滥），效果：

| | 修正前 | 修正后 |
|---|---:|---:|
| business | 6,807 | **6,459** |
| library | 2,177 | **2,525** |

净纠正 **348** 个误判。逐条核实过的样本：

| 地址 | 真实身份 | 修正后 |
|---|---|---|
| `0x620497F9` | `__get_imagebase`（读 PE 头 `MZ`） | ✅ library |
| `0x62049826` | `_mtinit`（栈 `0x122C`） | ✅ library |
| `0x6204996E` | `_heap_init` | ✅ library |
| `0x620499CB` | `_heap_term` | ✅ library |

**一条免排查结论**：`__sbh_*` 这套小堆在 XP+ 上是**死代码**（`_heap_select` 在 NT5+ 直接返回 1），
可以排除大量 CRT 分支对业务行为的影响。

---

## 五、当前进度

| 阶段 | 状态 |
|---|---|
| Stage 0 全量清点 | ✅ 完成 |
| Stage 1-A 全覆盖摘要（10,349 个） | ✅ 完成 |
| 功能域分类（13 域） | ✅ 完成 |
| Stage 1-B 深度建档 | ⏳ **3 / 376 批** |
| Stage 2 Rust 核销 | ⬜ 未开始 |

批次从 329 涨到 376，因为功能域分得更细（`input`/`archive`/`timer` 独立成批），
说明切批更精准了。

产物清单：
- [functions.summary.json](../re_map/01-summaries/functions.summary.json) — 摘要层（含 89 个 `verified`）
- [FUNC_DOMAINS.md](../re_map/FUNC_DOMAINS.md) — 按功能检索
- [04-核心结论台账.md](../re_map/04-核心结论台账.md) — **新增**，只收机器码验证级结论 + 复现命令
- [PROGRESS.md](../re_map/PROGRESS.md) — 总进度
- [tools/remap/verify/](../../tools/remap/verify/) — **新增**，3 个可复现复核脚本

---

## 六、需要你定的事

1. **Bug #1 结论变更要不要同步给其他协作者？**
   如果之前有人按我「滚轮丢失」的结论动过 `rt-gfx`，需要纠正。

2. **下一批优先派哪里？** 我建议：
   - **A**：`GA_chs.exe` 主框架类布局批（直接收口 Bug #1，需先 `idb_open` ga-exe）
   - **B**：`IksSnd` CDS 音量链路专批（6 个函数，收口 Bug #6）
   - **C**：按队列顺序推（`IksApp` 剩 11 批）

3. **存疑项怎么处理？** 三批共 15 条存疑（B005 0 条 / B004 4 条 / B011 11 条），
   已标注在各自文件里，没有编造。要不要专门开一批收口？

4. **002 号的三个问题还没回**（清单字段够不够 / Iks3DGrp 纳入 / 要不要 index.json）。

**你的裁决：**

```
（在这里写）
```
