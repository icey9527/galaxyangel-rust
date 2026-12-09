---
name: iks-re-porting
description: >-
  《银河天使》（Iks 引擎）无头逆向与 1:1 移植工作流规范。涵盖无头静态取证（IDA 9.1 / capstone / probe_rat）、
  渲染树与时间轴对齐铁律（禁止启发式猜帧与手写叠层）、pi(DeepSeek) 切片监管、以及 GA_SHOT_DIR 真机截图对照验收。
  在修改任何渲染、UI 状态机、动画时序、存档恢复或 3D 场景前必须阅读并遵守本 Skill。
---

# 《银河天使》Iks 引擎逆向与 1:1 移植规范

## 1. 无头逆向工具链（全部无需人工点击 GUI）

1. **反汇编与 PE 校验（证据底线 & 查表提效）**：
   - `python tools/disasm.py <VA> -n <count>`（基于 `pefile` + `capstone`，直接反汇编 `D:\ga\{GA_chs.exe, Iks2DGrp.dll, IksApp.dll, IksBase.dll, IksSnd.dll}`）。
   - **禁止整本通读大 `.c` 文件**：全量伪 C 文件（`reverse/ida_pseudo/*.c`）达 3–4MB，必须先查 `reverse/ida_pseudo/*.index.json`、`docs/96-全二进制函数总地图.md` 或 `Select-String` 定位目标函数行号，再 `read_file(StartLine, EndLine)` 仅看 50–150 行；已核实的函数名/结构体偏移建议同步回写符号表，避免重复识别 `sub_xxxx`。
   - 需要批量自动分析结构体/交叉引用时，直接调用无头 IDA 9.1：`D:\idapro91\idat.exe -A -S"<script.py>" <binary>`。
2. **资源与 `.rat` 结构无头探测**：
   - `python tools/probe_rat.py --name <xxx.rat>`：直接打印 `.rat` 头（`fps / frame / fade_in / fade_out / priority`）与全部对象关键帧。
   - `python tools/iidx_dump.py dump <xxx.tbl>`：只读查看 `.tbl` 段与键值。
   - **红线**：绝不解包/回封 `D:\ga\Dat`，所有读取走只读流式 `Assets` / `HubArchive`。

---

## 2. 渲染与状态机三条铁律（禁绝“测试全绿但画面不对”）

1. **图层合成必须严格按 `CGRat` `priority` 排序（Painter's Algorithm）**
   - `Iks2DGrp` 中 **`CGRat` 的 `priority` 数值越小越先画（底层背景），数值越大越后画（顶层 UI / 遮罩）**。
   - 实测：`ALBUM` 的 `pxscr00.rat` (`41473`，含 `pxbase.tbm` 背景+底栏) → `pxscr02.rat` (`41489`，6 角色卡) → `pxscr01.rat` (`41985`，`pxeff00.prm` 全屏淡入淡出遮罩)。
   - **禁止**把背景/叠加 `.rat` 硬追加在主场景之后，必须按 `priority` 升序统一排序输出 `SpriteDraw`（自绘鼠标光标永远最后压顶）。
2. **动画与定格必须遵循 `.rat` 时间轴（`fade_in` / 静止 / `SetEffect` 退场）**
   - **禁止**用拍脑袋的启发式（如随便挑某帧）破坏真实 `fade_in` / `fade_out` 关键帧位置。
   - 当有多个 `.rat` 同屏时，每个 `.rat` 必须使用各自正确的 tick（如各自的 `fade_in` 结束帧或独立的动画播放器）。
3. **禁止用“合成假数据单测通过”代替真实画面验收，且严禁留下“先这样写、以后再对齐”的刻意分歧**
   - 任何涉及界面/绘制/动画的改动，**必须**用 release 二进制设置 `GA_SHOT_DIR` 真开窗输出 GPU 回读 PNG，并用 `read_file` 逐张对照原版截图目视检查以下 4 项（缺一不可）：
     1. **文本与数据完整性**：存档槽章节副标题/`★完成`、相册 BGM 曲号/曲名贴图、页码等是否真实接入（禁止留空或“等之后接线”）；
     2. **全扩展名控件齐全**：含 `.t32`/`.tbm` 与 `.tan`（如播放/暂停键）在内的全部按钮是否可见；
     3. **四态与变色一致性**：`Focus > Locked > Normal`（启用态）与 `Blocked > Locked > Normal`（禁用态）的悬停（`%sf`）、锁定（`%sl`）、禁用（`%sb`）贴图及颜色是否与原版一致；
     4. **叠加层与背景关系**：底部栏、遮罩、确认弹窗等是否正确叠加在父场景或目标层之上，无黑边、无错位、无遮挡。
   - 禁止在基础层留下与逆向证据相反的逻辑并用“以后再改”测试豁免（如曾导致设置界面 `%sl`/`%sf` 冲突的 `Locked > Focus` 历史遗留）；发现与汇编不符必须当场对齐。

---

## 3. 1 主控 + 并行协作与防偷懒审查纪律

1. **按需分工（DSH 建档 vs 实现代理修复）**：
   - **全盘汇编建档/盲审**：交由 DSH/DeepSeek 团队按 `re-cataloging` 技能执行（只写 `docs/re_map/`、`reverse/symbols.toml`，不改 `.rs` 源码）。
   - **代码实现与跨模块重构**：由主控确认架构与接口后分派子代理完成；跨模块胶水与 `behavior_evidence.rs` 账本同步由主控/专用子代理收口。
2. **防偷懒审查**：
   - 每个分支合并前，必须核对 `git diff`（严查 `todo!()`、空实现、错误调用顺序、多余 `#[allow]`、修改范围越界）。
   - 每次改动后必须重跑离线测试（`cargo test --offline`）+ `behavior_evidence` 21/21 + `GA_SHOT_DIR` 实机截图检查。

## 4. `LockRatButton` / `EnableRatButton` 与多帧 `.tan` 审计铁律（经验教训）
- **禁止只移植 `LockRatButton` 而忽略同函数的 `EnableRatButton`**：
  - `CONFIG` 静音分支（`GA_chs_window.c` `sub_40D820` @ `0x0040D820`）在锁定静音按钮的同时，对同组 5 档音量按钮调用 `EnableRatButton(id, *a4)` 使其切到 `%sb` 变暗态（如 `pobtn16b.t32`），并在解除静音时恢复。
  - `ALBUM_BGM` 播放/暂停/停止（`sub_409F30` / `sub_40A0A0` / `sub_40A6C0`）不仅调用 `LockRatButton(196, ...)`，还调用 `EnableRatButton(196, 0)`（暂停态 `%sb`）与 `EnableRatButton(197, 0/1)`（停止态禁用 197）。
- **`%sb` 禁用态的点击穿透判据（`Iks2DGrp.c` `sub_62093050`）**：
  - 若 `%sb` 资源（如 `pxbtn01b.tan`）带有可点击标志（`flags & 0x100`）且业务层存在禁用态点击分支（如 `sub_40A0A0` 的 `v3 & 4` 恢复播放），按钮管理器必须允许该按钮在 `Blocked`（`%sb`）态继续响应点击，不能一刀切封死输入。
- **`.tan` 多帧动画（`CGTanObj` `sub_62099DE0` + `sub_6209A290`）**：
  - 不可把 `.tan` 硬编码为只解第 0 帧；必须解析 `+0x28` 时间轴表与 `+0x28 + 4*n_tl` 帧偏移表（注意末项运行时强制覆盖为文件总长），按 `dt_ms` 推进并在 `steps` 间循环切换帧（如 `pxbtn01b.tan` 的 7 帧呼吸模糊动画）。
- **`.prm` 与 `.rat` 切场边界**：
  - `.prm` 是场景内纯色矩形图元，并非全局切屏特效；切场动画由 `.rat` 的 `SetEffect(1)`（`0..fade_in`）与 `SetEffect(2)`（`fade_in..fade_out`）驱动，多图层界面（如鉴赏主场景 + 底部栏 `pxscr00.rat`）退出时必须同步触发各层退场。

## 6. 渲染混合、叠加层生命周期与退场对称性铁律（防漏机制）
1. **渲染管线必须逐位核对 `CGObj::Render`（`Iks2DGrp.c:11826-11829`）**：
   - 严禁只实现单一 `ALPHA_BLENDING`。原版按资源头 `+0x04` 的 `flags & 0x02` 切换 `D3DRS_DESTBLEND`（`0` → `INVSRCALPHA`，`1` → `ONE` 加法混合）；漏掉该位会把所有黑底光效图（如 `pfeff01..06.tbm`、`pteff01.prm`）画成黑块。
2. **动态叠加层必须绑定 `18501`（`RAT_EFFECT_FINISHED`）与退场 `SetEffect(2)`**：
   - 凡是原版在 `OnMsg(18501)` + `CGMan::IsShow` 里才创建/显示的文字或缩略图（如 `ALBUM_BGM` `sub_409A50`、`ALBUM` `sub_407D10`、`SAVELOAD` `sub_416030`），在 Rust 侧一律禁止在 `tick = 0`（`prepare_gpu`）直接无条件绘制！必须等主 `.rat` 到达 `rest_tick` 后再按原版 `SetEffect(1, ms)` 淡入，并在 `fading_out` 时按原版 `SetEffect(2, ms)` 淡出（如 `sub_415EC0` 100ms）。
3. **所有退出/返回路径必须对称走 `SetEffect(2)` 退场**：
   - 无论 `PendingJump`、模态弹窗 `DIALOG`、还是标题退出 `DialogAction::ExitGame` / 根层 `Esc`（`sub_41ACE0`），都必须先播完 `.rat` 的 `SetEffect(2)` 与 BGM 淡出，再置 `exit_requested` 关窗，禁止直接跳过退场动画。
4. **每次新增/修改 UI 子系统时的前置核查清单**：
   - 先在 `GA_chs_window.c` 搜索该界面的 `18501` 分支、`SetEffect` 调用点、以及 `OnClose`/退出函数；
   - 再用 `probe_rat.py` 检查 `.rat` 内所有对象的 `flags`（`+0x04` 是否有 `0x02` 加法混合）、`center_xy`（缩放锚点）和 `fade_in`/`fade_out`；
   - 确认「入场前不可见 → `rest_tick` 后淡入 → 操作中反馈 → 退场同步淡出」四段闭环全覆盖后再提交。
- **提交与维护规范**：提交代码、同步 `behavior_evidence.rs` 台账与署名 `Co-Authored-By` 时，必须遵守仓库根目录的 `CONTRIBUTING.md`（按本次实际使用的模型署名，禁用 `impl-m2@local` 等临时作者名）。

## 7. 宿主音频生命周期与 `pi` 探路防坑铁律
- **全局音频（BGM/预览音）必须审计宿主事件循环**：
  - 原版 `TITLE`（`sub_41B060`）跳转任意子界面前必调 `sub_41AB70(0)` 停掉标题 BGM，返回时再重播。
  - 审计子界面时，**禁止只看 `state.rs` 内部**，必须同时核对宿主 `mod.rs`（`GamePhase::Title { bgm }` / `Adv`）的起停接管，否则切入 `CONFIG` / `ALBUM` 后新旧两路 BGM 会叠加播放。
- **`pi`（DeepSeek）探路协作铁律**：
  - 每次派 `pi` 探路，**必须**给它指定一份独立的 `memory_<task>.md` 记忆文件（随时增量写入，防上下文压缩丢失）与**硬性工具调用上限**（如最多 15–20 轮必须写盘），禁止无上限单人全包，复杂重构与实现交由 `4h` / 子代理完成。

## 8. 自主盲审与排障方法论（锻炼 DS 主动发现问题，禁止喂答案）
- **给 `pi`（DeepSeek）派审计/排障任务时，禁止剧透现象或直接给出对照结论**：
  1. **只给职责边界与原版参考范围**：只指定要审查的 Rust 模块与对应的 IDA 伪码函数/区段，要求 DS 自己扮演“挑刺测试员 + 逆向审计员”，从玩家可感知的画面、交互、音频、存档与状态流转出发，**独立找出所有隐蔽 Bug、渲染断层、状态不同步与边界漏网之鱼**。
  2. **按小模块拆分成多步盲审（每次 ≤20 步 + `memory_*.md`）**：ADV 等复杂子系统必须拆成 4–5 个互不重叠的小步骤分批深挖，避免单次上下文过载或流于表面。
  3. **强制输出可复现判据**：每条找出的问题必须附带「玩家可观察症状、精确文件:行号、原版 IDA 地址/伪码依据、以及回归测试方案」。

## 9. 正反向逆向铁律（以原版全函数清单与汇编为唯一源头）
- **禁止“拿自己写的 Rust 去汇编/伪 C 里找补丁”**：
  - 所有模块级核对与重构，必须**以原版 5 个二进制文件（`GA_chs_window.exe` 3,378 函数、`Iks2DGrp.dll` 2,887、`IksApp.dll` 660、`IksBase.dll` 923、`IksSnd.dll` 574，合计 8,422 函数）为唯一源头**，先对函数按子系统命名分类、梳理调用链与实参传递，再逐个检查 Rust 是否 1:1 实现。
- **伪 C 存疑必核对反汇编**：
  - IDA 伪 C 可能丢失隐藏传参（如 `ecx`/`this`、栈上临时变量、宏展开）或误判条件；凡涉及**输入映射（含鼠标滚轮/右键/光标）、坐标与裁剪（如 Backlog `BS_WIN`）、`.tan` 动画闪烁（Auto 按钮/倒三角）、DirectSound 音量衰减曲线、存档精确 PC 恢复**，必须核对原始反汇编或实机行为，严禁靠伪 C 猜测或自造规则。
- **进度与完成度诚实建档**：
  - 未完整逆向或仅做骨架的模块（如 `Battle`、`Cutscene`、`.tan` 帧动画、精确存档指针恢复、Backlog 精准布局与滚轮），必须在文档中如实标注当前边界，绝不标为「已 1:1 完成」。
- **结构性防坑结论（`DIALOG` vs 整屏子界面）**：
  - `LOAD` / `SAVE` / `CONFIG` / `ALBUM` 属于**整屏子模式**，替换父场景渲染列表是正确的；
  - `DIALOG`（及暂停菜单等模态层）在原版是**父窗口内新建的子 `CGMan`（`sub_40DA30`）**，打开/关闭均不得清空父场景渲染列表，必须将冻结的父场景 `sprites` 垫在底层（且不得推进父场景 `tick`/`handle`）。
- **多落盘防丢失 + 清理过时信息铁律**：
  - 长任务必须分批增量落盘（总账表 / `memory_*.md` / `docs/re_map/`），避免上下文压缩丢进度；
  - 一旦新汇编或实测推翻旧结论、或代码迁移导致旧行号/旧路径失效，**必须同步清理或覆写权威文档与 `behavior_evidence.rs` 中的过期记录**，用完的临时笔记及时清理，严禁让过时信息留存误导后续代理。

## 10. 审计维度铁律：**四个方向都必须查，只查一个方向必然漏**（2026-12-09 血的教训）

### 事故复盘：`list.txt` / `nametable` 事件

负责人问「这俩文件存在吗？原版不依赖它吧，人家是名字→`MakeFileID`→哈希匹配」。
一查：**原版确实不依赖**，游戏本体一次都不加载清单（`NameTable::load` 全仓只有 `sweep.rs:90/92` 一处）。
**但这件事故意不在 169 条差异单里 —— 零命中。**

根因不是「漏修了一条」，而是**审计维度本身缺了一个方向**。

### 四个必须独立走一遍的方向

| # | 方向 | 问题句式 | 谁抓得住 |
|---|---|---|---|
| ① | **原版有，Rust 缺** | 「原版这个行为 Rust 实现了吗？」 | 差异单（**现有审计只走了这一条**） |
| ② | **原版有，Rust 实现错了** | 「实现了，但行为一样吗？」 | 差异单 + 真机截图 |
| ③ | **原版没有，Rust 多了** | 「这个依赖/开关/缓存/兜底，原版有吗？」 | ❌ **没人查 —— 就是这次漏的** |
| ④ | **原版和 Rust 都没有，但用户能感知** | 「玩家会觉得哪里怪？」 | 只靠人肉试玩 |

**方向 ③ 最容易漏，因为它的产物「看起来是功能」。**

### 方向 ③ 的机械检查清单（每轮收尾必跑）

```bash
# ★ 一条命令覆盖下面全部，并带白名单与失败判定
python tools/verify/check_third_direction.py --strict
```

它输出三块：
1. **部署路径**（`GA_DAT_DIR`/`GA_SAVE_DIR`）—— 正式版必需，**不许当调试开关删**
2. **调试开关**（`GA_SHOT_*`/`GA_DUMP_*`/`GA_BTN_DEBUG`/`GA_GFX_TRACE`/`GA_LIST`）—— 必须隔离
3. **未登记项** —— 逐条判定：部署路径？调试？还是不该有？

手工排查（工具覆盖不到的部分）：

```bash
# ③-1 外部依赖：Rust 读了原版不读的文件？
rg --no-ignore -n 'fs::read|File::open|read_to_string' --glob '!**/tests/**' --glob '!target/**' apps/ crates/

# ③-3 原版没有的兜底/容错：超时、重试、默认值、越界钳制
rg --no-ignore -n 'unwrap_or|clamp|saturating|retry|timeout|fallback' --glob '!**/tests/**' apps/ crates/

# ③-4 原版没有的「增强」：原子写、缓存、预加载、并发
rg --no-ignore -n 'rename|atomic|preload|cache|rayon|spawn' --glob '!**/tests/**' apps/ crates/
```

**逐条自问**：「这东西原版有吗？没有的话，是**必要的工程差异**（要写进文档说明），还是**不该有的**（要删/隔离）？」

**已知合法的方向 ③ 差异（不是 bug，别乱删）**：
- 存档 `.tmp` + `fs::rename` —— 原版是 `.tmp` + `DeleteFileA` 无原子性；Rust 更强，**良性**
- `GA_DAT_DIR` / `GA_SAVE_DIR` —— 部署路径，原版等价物是注册表/安装目录
- `Vec`/`HashMap` 替代 `std::vector`/红黑树 —— 容器实现差异
- `BTreeMap` 排序 —— 为了输出可复现

### 反模式：**「能用就说明对」**

本次事故的思维过程：
> `--sweep` 跑出 317 个脚本 → 功能正常 → 没问题

**错在**：317 这个数字是**用 `list.txt` 数出来的**，而 `list.txt` 来自 Xbox 版参考项目。
「工具能跑」和「移植正确」是两件事。

**判据**：任何结论若依赖了非原版资产，必须显式标注「此结论依赖 X，X 非游戏资源」。

### 每轮交付前必答的三句话

1. 这轮改的东西，**原版有吗**？（没有 → 说明为什么要有）
2. 这轮依赖的东西，**是从游戏里读的，还是从别处拿的**？
3. 差异单里**有没有这一项**？（没有 → 说明为什么该进却没进，并补进去）

> **补（2026-12-09）**：`--sweep` 的 `list.txt` 依赖已确认为**工具层便利**，不是移植错误；
> 但「无清单时直接 `FAILURE` 而不是降级」是缺陷，已单列跟进。

---

## 11. 提交署名与推送铁律（2026-12-10 维护者直发，替代 R007 的署名部分）

### 11.1 署名格式（**唯一有效格式，停用 `DSH` 与任何长名字**）

Author 名字统一**只写 `DeepSeek`**；模型精确信息放 commit 正文末尾的 `Co-Authored-By`：

```bash
git commit --author="DeepSeek <noreply@deepseek.com>" \
  -m "<简短标题>" \
  -m "Co-Authored-By: DeepSeek v4.1flash 1017 <noreply@deepseek.com>"
```

要点：
- `--author` 里**不要**写 `(v4.1flash 1017)` 这类版本串，只写 `DeepSeek`
- 版本串只出现在 `Co-Authored-By` 行
- 已推送的历史提交保持不动，**不重写历史**

### 11.2 ✋ 推送前必做检查，**顺序不能跳**

```bash
git status -s                              # ① 有没有 _tmp/ target/ 混入暂存区
git reset HEAD -- _tmp                     #    有就移出（保留磁盘文件）
cargo test -p desktop --test behavior_evidence --quiet   # ② 证据门禁
cargo test                                 #    改动涉及 crate 时全跑
```

**全绿后才推。**

### 11.3 ★ 非交互推送（本机走 `http://127.0.0.1:7890` + Credential Manager）

**禁止弹窗阻塞**，先做 5 秒连通性探测：

```bash
export GIT_TERMINAL_PROMPT=0
git -c credential.interactive=never ls-remote origin HEAD     # 5 秒内要有返回
```

探测通过后再推：

```bash
git -c credential.interactive=never push origin main
```

### 11.4 探测失败 → 立刻停，不要死等

| 探测结果 | 该做什么 |
|---|---|
| 5 秒内返回 hash | 正常，继续推 |
| `Connection refused (127.0.0.1:7890)` | **沙盒无代理权限** → 停止，汇报本地 commit hash，请维护者代推 |
| `could not read Username` / `unable to get password from user` | **沙盒无凭证权限** → 停止，汇报本地 commit hash，请维护者代推 |

**严禁**：反复重试、无限等待、`--force` 强推 `main`。

> **血泪教训（2026-12-09）**：`git push` 卡 20+ 分钟，我先怀疑代理端口，逐项排查才知真因是
> **HTTP 401 无凭证**。仓库是 public，所以 `fetch` / `ls-remote` 走匿名只读都很快能过，
> 但 `push` 要写权限就 401 卡在等输入。
> **判据：`fetch` 能跑 ≠ `push` 能跑；判「网络慢」之前先看是不是 401。**

### 11.4 推送

```bash
git -c credential.interactive=never push origin main
```

若是 non-fast-forward：`git pull --rebase origin main` → **重跑 `behavior_evidence`** → 再推。
**严禁 `--force` 推 `main`。**
