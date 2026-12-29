# 交接总账：当前真实进度、实测遗留 Bug 与全汇编驱动路线图

> 生成时间：2026-12-08 · 适用：下周接续开发 / 切换 DSH 批量全盘梳理

---

## 一、项目当前真实进度（诚实口径）

1. **已打通的骨架与能力**
   - **2D UI 界面骨架**：Title（`ptscr00.rat`）、Config（`poscr01..04.rat`，含 `DISABLE_V`/`DISABLE_A`）、Album（`pascr00.rat` + `ALBUM_BGM` 暂停/进度）、SaveLoad（`pfscr00/10.rat`）、Dialog（`pdscr00..05.rat`，含 `ADV -> GoTitle` 叠在冻结 ADV 画面之上）。
   - **ADV 主循环与脚本 VM**：`scn-parser` + `rt-vm` + `adv_driver`（`--debug sweep` 317 个脚本可跑通 310 个，无未实现指令噪声；已接 `\RandJump`、`\GetRand`、`\FontColor`、`\Exit(4)` 旗标、`\Bgm(0)` 停播、`SkipHeld`、Backlog 环形缓冲基础结构）。
   - **本次收尾前顺手修回的回归**：[adv/mod.rs](file:///d:/ga_remake/apps/desktop/src/modes/adv/mod.rs) 已移除 `emit_background_sprite` / `emit_portrait_sprites` 上的错误 `!self.ui_visible` 门控，保证右键 / `✕` 只隐藏 UI 框而不黑屏。
2. **尚未完成 / 仅做半成品的部分（严禁标为“已完成”）**
   - `Battle` 模式（3D/战斗）与 `Cutscene` 模式窗口/脚本未逆向实现；
   - `.tan` 序列帧动画（Auto 开启闪烁、对话框右下角闪烁倒三角）尚未加载播放；
   - 存档恢复（2026-12-29）：大档按 `var2` 文件名和字节 PC 定位场景与行，小档按 `w101 → CODE`；已接 `var1` 首屏、独立音频和回跳栈。行内 PC 差异及非空栈真档验证仍待跟进（docs/114、116、122、290）；
   - Backlog 排版坐标、滚轮触发/翻页、到顶/到底按钮隐藏尚未按原版汇编对齐；
   - 音频音量衰减曲线（相比原版整体偏轻）、`Ctrl` 快进性能/手感、鼠标拖出窗口恢复系统光标尚未完全对齐原版。

---

## 二、真机实测发现的明确 Bug 与差异清单（下周优先逐条核汇编修复）

| # | 现象（玩家实测） | 已知线索与根因方向 | 必须核对的汇编目标 |
|---|---|---|---|
| **1** | **鼠标滚轮无法调出/翻页历史文本（Backlog）** | 之前误信“原版无 `WM_MOUSEWHEEL`”未接入滚轮 | 在 `GA_chs_window.exe` / `IksApp.dll` 反汇编搜索 `WM_MOUSEWHEEL` (`0x020A`) 及所有消息分发虚表 |
| **2** | **历史文本（Backlog）排版严重错位、溢出底框，且到顶按钮未隐藏** | 直接复用了 `@0(` 旁白布局（`y=100` 起头导致溢出 `BS_WIN`），且 `prev/next` 到边时未隐藏/禁用 C 组对应按钮 | 定位原版 Backlog 绘制循环（`sub_425FA0` / `sub_425BA0` 周边汇编）及 `BS_WIN` 内真实坐标、行距与按钮隐藏逻辑 |
| **3** | **Auto 开启不是变红而是闪烁；右下角缺少闪烁倒三角** | `.tan` 动画（`patbtn02.tan` 等）装载时被 `is_t32_name` 跳过，`Auto` 被塞进静态 `Focus`，`PageCursor` 缺 `.tan` 帧播放 | 逆向 `Iks2DGrp.dll` / `GA_chs_window` 中 `.tan` 解析与 `Adv.tbl` `0/4/8/10/14/18` 动画驱动 |
| **4** | **剧情按 Esc 进存档点返回，未回到 Esc 暂停菜单** | 宿主 `Overlay` 栈未记录「ADV 暂停菜单」这一层作为父级（或退出 `SaveLoad` 直接回 ADV） | 核对 `sub_412C00` / `sub_415EC0` 返回时的父场景栈 `[+784]` 与 `sub_4290F0` |
| **5** | **读第 1 个存档从头加载：续播路径已修（2026-12-29）** | `ga01` 按 `0130.scn@2473` 续播，先显示 `var1` 保存页；无页仍恢复 `var2` BGM/SE、说话人和对话类型，首次推进前重建回跳栈 | 见 docs/114、116、122、290。6 份大档均无回跳帧或过门 SE；待补有帧、有活动槽的真档验证，行内 PC 仍按所在行处理 |
| **6** | **音量明显偏小（尤其 BGM）；Ctrl 快进与原版手感/性能不一致** | DirectSound 厘贝衰减曲线 (`SetVolume`) 与 rodio 线性振幅映射存在系数差异；Ctrl 快进逐帧同步或卡顿可能拖慢了推进 | 核对 `IksSnd.dll` `CDS::SetVolume` 实现与 `GA_chs_window` `sub_41FB00` (`dword_4D44D8`)；profiling `adv` 每帧纹理上传与快进路径 |
| **7** | **鼠标拖出窗口外时自绘箭头卡在边缘，未恢复成系统指针** | `PointerLeave` 只清了 `mouse_pos = None`，未在 `rt-gfx` `CursorLeft` 时同步调 `window.set_cursor_visible(true)`（并在 `CursorEntered` 时重新隐藏） | 核对 `rt-gfx/src/window.rs` 的 `CursorEntered`/`CursorLeft` 与原版 `ShowCursor` 逻辑 |

---

## 三、下周方法论升级：从「原版汇编全函数清单」正向驱动移植

当前工作方式一直是从「我们已写的 Rust 代码」出发去 IDA 里查补丁，极易漏掉外围逻辑或被伪 C 误导。下周改为 **RE-First 正向驱动流程**（适合配合 DSH 可视化/可控批处理执行）：

### 原版 5 个二进制函数总规模（实测 `reverse/ida_pseudo/*.index.json`）
- `GA_chs_window.index.json`：**3,378** 个函数
- `Iks2DGrp.index.json`：**2,887** 个函数
- `IksApp.index.json`：**660** 个函数
- `IksBase.index.json`：**923** 个函数
- `IksSnd.index.json`：**574** 个函数
- **合计：8,422 个函数**（含大量 CRT/STL 包装，核心业务函数约 1,000+）

### 建议执行步骤（第 1 步先建“全函数地图”，再逐模块核对）
1. **自动清洗与聚类建档**：写脚本过滤 CRT/编译器桩函数，提取剩余所有核心函数的「地址、大小、调用者/被调用者、引用的字符串/表名/常量、所属虚表 (`vtable`)」，生成分模块函数总表（`docs/re_map/`）。
2. **人工/DSH 分批命名与画调用图**：按子系统依次给函数命名并标清参数与返回值（**伪 C 存疑必看原始汇编**）：
   - 模块 1：引擎主循环、窗口消息（鼠标滚轮/光标）、场景栈与 `GameData` 全局结构（`IksApp` + `GA_chs_window` 入口）
   - 模块 2：2D 图形引擎与 `.rat` / `.tan` / `.tbm` / `SetEffect` 渲染树（`Iks2DGrp`）
   - 模块 3：音频引擎与 DirectSound 音量曲线 / 淡入淡出 / 完成回调（`IksSnd`）
   - 模块 4：ADV 脚本 VM、对白/Backlog/选择支/快捷按钮与存档精确恢复
   - 模块 5：`Battle` / `Cutscene` / `SLG` 模式
3. **逆向清单 ↔ Rust 代码逐项核销**：以「原版调用图里的每一个函数」为 checklist 核对 Rust 是否有 1:1 等价实现，每核销一个模块再配合真机双开对比截图验收。
