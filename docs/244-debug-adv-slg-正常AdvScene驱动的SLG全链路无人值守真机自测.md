# docs/244 — `--debug adv-slg`：正常 AdvScene 驱动的 SLG 全链路无人值守真机自测

> 2026-12-23，子代理 `impl-adv-autopilot`。**仅 `debug-tools`**、纯命令行、**绝不注入真实系统输入**。
> 新增 `apps/desktop/src/modes/debug/advslg.rs`（1 个新文件）+ 3 处最小分派 + `adv/mod.rs` 1 个只读探针。
> 未 commit / 未 push。未改 `audio/slg_sfx.rs`、`modes/debug/slg.rs`、`modes/slg/scene.rs`。

---

## 0. TL;DR

之前验证 SLG 只有两条路：`--debug slg …`（`SlgScene::start` 直起的**独立沙箱**，固定 1/60 模拟帧）和
`--slg-preview`（同一沙箱的玩家入口）。两者都**不经过真实 `AdvScene`**，因此
「读档 → 正常对白推进 → 脚本 `\Exit(2)` 起出 SLG → 按 M 装载真实战斗预览 → Confirm 开打 →
返回 M1 → 再 Confirm 走默认 M1 → 回写 → 跳章 → 继续跑 ADV」这条**玩家真实路径**一直没有端到端证据。

本轮补上：

```
target\release\desktop.exe --debug adv-slg                 # 默认：M 预览 → 返回 M1 → 默认 M1
target\release\desktop.exe --debug adv-slg --no-m          # 对照：不按 M，直接默认 M1
target\release\desktop.exe --debug adv-slg --interrupt-frames 300   # 预览中途 Backspace 返回
```

三条支路**真机全部 exit 0**：

| 支路 | 断言 | 帧数 | 截图 | exit |
|---|---|---|---|---|
| 默认（M 预览跑完） | **7/7** | 6379 | 7 | **0** |
| `--no-m` | **5/5** | 2182 | 2 | **0** |
| `--interrupt-frames 300` | **7/7** | 2522 | 6 | **0** |

单测 10/10；全 bin 1784 passed / 0 failed / 10 ignored；4 个 gate 脚本 exit 0；
旧回归 m2heavy **18/18 同 SHA256**、默认 0111 **5/5 同 SHA256**、`--slg-preview` PREVIEW ENDED exit 0。

---

## 1. 三条硬约束（用户明确要求，逐条落实）

### 1.1 绝不注入真实系统输入 —— 已确认满足

`advslg.rs` 全文**零** `SetCursorPos` / `mouse_event` / `keybd_event` / `PostMessage`。

所有输入都是**进程内** `InputEvent` 直接交给真实 `AdvSession::handle`：

| 语义 | 注入的 `InputEvent` | 与玩家按键的关系 |
|---|---|---|
| Confirm / Enter / 左键 | `InputEvent::Confirm` | 同一个 `AdvScene::handle` 分支 |
| M 键（装载真实战斗预览） | `InputEvent::SlgKey(0x4D)` | 同一个 `SlgScene::handle` → `debug_preview_load_on_m` |
| Backspace（退出预览回 M1） | `InputEvent::SlgKey(0x08)` | 同上 → `debug_preview_return` |

窗口是真实 `rt_gfx::App`（640×480），但**从不抢焦点**、不移动鼠标、不发键。
日志首段固定打印：
`[adv-slg] 输入全部是进程内 InputEvent（Confirm / SlgKey(0x4D) / SlgKey(0x08)）；不碰 OS 鼠标键盘`

### 1.2 不是 `--debug slg` 的独立沙箱 —— 上下文永远是真实 `AdvScene`

| 项 | `--debug slg`（`debug/slg.rs` 的 `Sandbox`） | 本命令 |
|---|---|---|
| 上下文 | 直接 `SlgScene::start` | 真实 `AdvSession::start(loaded_save)` → `AdvScene::tick` → `start_slg` |
| SLG 怎么来的 | 沙箱创建 | 真实脚本 `0130.scn` 第 178-181 行 `\Exit(2)` |
| 时间 | 固定 1/60 模拟帧 | **真实墙钟 `dt`**（`App::on_frame`，与玩家窗口同源） |
| 音效 | 沙箱自己 drain | `AdvScene::tick` 的 SLG 分支（docs/242 的 S1 泵，docs/243 实现） |
| 输入 | 按帧号硬编码 | 按**观测到的状态**注入 |

**因此不能复用 `debug/slg.rs` 的 `Sandbox`**：它的 `SlgScene` 是孤儿，没有 `AdvScene` 上下文，
也拿不到 `driver.script_name()` / `save_mirror().blob_u32(19)` 这类「回写是否真的发生」的读数。
渲染/截图则**复用**同一套 `Renderer::request_capture` + `modes::save_captured_frame`，没有复制渲染细节。

### 1.3 不影响默认局 / 旧 debug 子命令 / `--slg-preview`

`modes/debug/mod.rs` 只加了一条 `"adv-slg" => advslg::parse(rest)` 分派臂 + 一个 `DebugCmd::AdvSlg`。
`cargo check -p desktop --no-default-features` 通过 —— `advslg.rs` 与 `AdvSlgProbe` 均无编译产物。

---

## 2. 链路与状态机

### 2.1 被测链路（每一环都是生产代码）

```
SlotTable/default_save_dir → load_slot(0) = ga01.sav
  → AdvSession::start(None, Story, renderer, exiter, None, Some(loaded), returns_to_title=false, false)
       └ prepare_adv_driver：读档续播 0130.scn @ 字节偏移 2473 / var1 首屏
  → AdvScene::tick（真实 dt）
  → [每 12 帧注入 Confirm] 推进真实对白
  → 真实脚本 0130.scn：<9998->IDS3100 + w004=0273 + w101=0104 + \Exit(2)
  → AdvScene::start_slg() → 真实 SlgScene（mp01_1_1.tbl，awaiting_order=true，frame=0，timer=900s）
  → [注入 SlgKey(0x4D)] → debug_preview_load_on_m（真实输入入口，非直接 setup）
  → [注入 Confirm] → 真实子集预览跑帧（WE200+WE202、真 3D、真 HUD、无 debug 横幅）
  → 自然结束（preview_finished）或 --interrupt-frames 后 [注入 SlgKey(0x08)]
  → [注入 Confirm] 回 M1 等待（快照恢复）
  → [注入 Confirm] 默认 M1 全军攻击 → code=1 → 回写 blob[19]+750 / blob[21]+6
  → finish_slg_to_next_adv_chapter → 0140.scn / IDS0104 → 继续 tick 不崩
```

### 2.2 状态机（`Pilot`，纯逻辑、可单测）

`advslg.rs` 把「注入什么」抽成**只依赖观测**的纯函数 `Pilot::decide(&Obs) -> Vec<Cmd>`：

```rust
enum Phase { ToSlg, SlgWaiting, MLoaded, PreviewRunning, PreviewReturn,
             M1Start, M1Running, BackToAdv, VerifyDone, Done }
enum Cmd   { Inject(InputEvent), Shot(String), Fail(String), Finish }
```

**为什么必须抽出来**：真机跑一轮 60~90 秒，无法在 CI 里跑；而「漏一次输入 = 永久卡住、
多发一次 Confirm = 跳过阶段」正是最容易写错的地方。抽成纯函数后可以用合成观测序列把每一步钉死
（10 条单测，见 §5）。

关键防错设计：
- `M` 键有 `m_pressed` 旗标，**只按一次**；
- `MLoaded` 阶段在 `preview_loaded` 为真之前**绝不**发 Confirm（否则就绕过 M 走了默认 M1，测的就不是预览了）；
- 每阶段图有 `shot_tags` 去重，同一阶段绝不重复拍；
- 任何阶段见 `title_requested` 立即 Fail（说明走了 GameOver/`\Exit(4)`，全链路已偏）；
- `--max-frames` 超限 Fail（防挂死）。

判定节奏的物理依据：
| 常量 | 值 | 为什么 |
|---|---|---|
| `ADV_CONFIRM_EVERY` | 12 帧 | 一屏对白要两次确认（补打字机 + 进下一页）；`\gFade(0,0,2.0)` 期间输入会被拒（`[转场] … 暂不推进`） |
| `SLG_SETTLE_FRAMES` | 40 | HUD 淡入 / RAT 计时（docs/242 §1.5） |
| `M_SETTLE_FRAMES` | 20 | 装载日志 + HUD 重绘 |
| `RETURN_SETTLE_FRAMES` | 20 | 快照恢复后的重绘 |
| `ADV_AFTER_SHOT_FRAMES` | 90 | **见 §4.3**：跳章瞬间是淡出黑帧，必须等淡入 |
| `AFTER_DONE_FRAMES` | 60 | 收尾不崩的观察窗 |

---

## 3. 改动清单

| 文件 | 改动 | 说明 |
|---|---|---|
| `apps/desktop/src/modes/debug/advslg.rs` | **新增** ~1380 行 | 参数解析 / `Pilot` 状态机 / 运行时 / 断言台账 / 10 条单测 |
| `apps/desktop/src/modes/debug/mod.rs` | +1 模块声明、+1 `SUBCOMMANDS` 条目、+1 枚举变体、+1 parse 臂、+1 run 臂 | 唯一分派处 |
| `apps/desktop/src/modes/adv/mod.rs` | **+1 只读探针块**（`AdvSlgProbe` + `debug_slg_probe(&self)`） | 见 §3.1；插在 `impl AdvSession` 的 `shutdown_audio` 之后、`fn parse_chapter_from_script` 之前 |

### 3.1 为什么 `adv/mod.rs` 要加探针（唯一"侵入"，且只读）

`slg` / `state_ended` / `title_requested` / `driver` 都是 `AdvScene` 的**私有字段**。
两条路：把字段改成 `pub(crate)`（把私有不必要地放大到整棵树），或在**同一个模块内**开只读出口。选后者。

```rust
#[cfg(feature = "debug-tools")]
pub(crate) struct AdvSlgProbe { /* 20 个只读量 */ }

#[cfg(feature = "debug-tools")]
impl AdvSession {
    pub(crate) fn debug_slg_probe(&self) -> AdvSlgProbe { ... }   // &self，不解锁/不推进/不改状态
}
```

- **字段可见性一个都没动**；没有新增 `pub`；
- 返回**自有快照**而非引用：状态机同一帧要读两次（注入前判定 / tick 后过检），
  自有数据才不会与 `handle`/`tick` 的可变借用打架；
- `#[cfg(feature = "debug-tools")]`：`--no-default-features` 里连类型都不存在。

**与 docs/243 代理的共存已确认**：他改的是 `slg_sfx` 字段 / `pump_slg_sfx` / `apply_slg_outcome`，
与本探针块（`shutdown_audio` 之后）不重叠；`cargo check` 通过。

---

## 4. 两个实测发现（本轮最重要的产出）

### 4.1 跳章后当前 `script` **不是** `0140.scn`，而是 `9999.scn`

日志原文：

```
  [退出] \Exit(2) SLG 快照 → 章节推进：w101=104 → 0140.scn → 场景 IDS0104
  [跳转] → IDS0104（0140.scn）
  [SLG] type 1：按 Exit(2) 快照 w101 跳到 0140.scn（驱动 jumps=2），恢复 ADV 取指（新章首屏）
  [跳转] → IDS2000（9999.scn）
```

`finish_slg_to_next_adv_chapter` 落到 0140 后**同一帧**继续取指，剧本立刻转 IDS2000 章节转场。

**因此 `m1_advance` 的判据用跳转台账**（`driver.jumps()` 含 `IDS0104`），而不是
「当前 `script` 恰好叫 `0140.scn`」。按后者写，跑满 6200 帧**必假红**——这是本轮实际踩到的第一个坑。

### 4.2 `last_code()` 在收尾后被消费成 `None`

真机观测：`✓ m1_verdict：last_code=None | EF存活=0`。

`--debug slg` 沙箱能稳定读到 `code=1`，是因为它停在判定帧；真链路会继续跑到 `type 1` 跳章，
`take_outcome()` 已被消费。**故 `m1_verdict` 写成 `last_code == Some(1) || EF存活 == 0`**（实测走后者）。
日志里如实标注了这一点，不假装读到了 `Some(1)`。

### 4.3 `0140.scn` 落地那一帧是**淡出黑帧**

首版 `07_back_to_adv` 拍到的是**全黑图**（640×480、1,229,438 B、全 `#0A0A0A` 左右），
证明不了「ADV 真的活了」。修正：`BackToAdv` 阶段等 `ADV_AFTER_SHOT_FRAMES = 90` 帧再拍。
现在拿到的是真实舰桥画面（左上有章节标题框「巡洋舰·舰桥」，中央仪表盘/座椅/星窗，淡入中）。

---

## 5. 单测（10 条，`cargo test -p desktop --bin desktop advslg`）

**最终结果：`test result: ok. 10 passed; 0 failed`**
（lead 提到的 2 条曾红已修复，见 §5.1）

| # | 测试 | 钉住什么 |
|---|---|---|
| 1 | `to_slg_injects_confirm_then_stops_when_slg_appears` | 每 12 帧一次 Confirm；见 SLG 当帧不注入；等待态绝不被 Confirm 开打 |
| 2 | `waiting_press_m_once_then_confirm_after_loaded` | M 只按一次；装载前 Confirm 次数必须为 0；拍等待图 + 装载图 |
| 3 | `no_m_goes_straight_to_m1_without_pressing_m` | 对照路径**绝不**按 M，且要在等待态注入 Confirm |
| 4 | `preview_finished_returns_to_m1_then_confirm_runs_m1` | 结束图 → Confirm 返回 → 恢复窗 → 回 M1 图 → M1 注入 → 跳章 → 收尾 |
| 5 | `interrupt_frames_sends_backspace_and_returns_to_m1` | 第 N 帧按 `SlgKey(0x08)`；该路径**不需要**再 Confirm |
| 6 | `adv_end_without_slg_is_a_failure` | ADV 演完没起 SLG 必须 Fail（不能静默卡住） |
| 7 | `max_frames_is_a_failure` | 超帧上限必须 Fail |
| 8 | `shot_tags_cover_the_full_chain` | 7 张阶段图齐全且**两两不重复** |
| 9 | `parse_defaults_and_validation` | 默认值；槽越界/坏数字/`--interrupt-frames 0`/`--max-frames 0`/拼错开关全部报错 |
| 10 | `help_section_documents_adv_slg_as_debug_only` | 帮助节必须含「仅 debug-tools」「不使用真实鼠标」「--no-m」 |

### 5.1 曾红的两条：根因与修复（不是放宽断言）

| 测试 | 根因 | 修复 |
|---|---|---|
| `no_m_goes_straight_to_m1_without_pressing_m` | 测试写死「跑 `SLG_SETTLE_FRAMES+4` 帧」后断言 `phase == M1Start`，但换阶段正好发生在**下一帧**，于是读到 `M1Running` | 新增测试辅助 `drive_until(p, obs, want, cap)`：**驱动到阶段变化**而不是数帧；并把 `M1Start` 改成**同帧**「注入 Confirm + 换到 M1Running」（`M1Start` 本身没有要等的量，拖一帧只会让人数错） |
| `shot_tags_cover_the_full_chain` | 同样写死帧数；且第一阶段喂的是 `base_obs()`（无 SLG）却期望进 `SlgWaiting` | 改用 `drive_until` 并把第一阶段观测改为「SLG 已在屏」 |

修复后 `M1Start` 语义更清晰（同帧注入并转 `M1Running`），`preview_finished_…` 的断言也同步更正为
`M1Start`（返回帧之后）→ 再注 Confirm → `M1Running`。

---

## 6. 真机运行（release 二进制）

环境：`GA_SAVE_DIR=D:\ga`（`D:\ga\save\ga01.sav`，1431 B）、`GA_SHOT_DIR=<各自目录>`。

### 6.1 默认支路（M 预览跑完 → 返回 M1 → 默认 M1）

```
target\release\desktop.exe --debug adv-slg
```
`exit=0`、断言 **7/7**、frames=6379、截图 7 张。断言原文：

```
[adv-slg] ✓ slg_waiting_state：table=mp01_1_1.tbl awaiting=true frame=0 timer=900.000s AW=6/6 EF=13/13 MU201.hp=Some(30000) MU103.hp=Some(30000)
[adv-slg] ✓ m_loaded_preview：preview_loaded=true awaiting=true frame=0 last_code=None
[adv-slg] ✓ preview_return_restored：MU201=30000hp alive=true（基线 Some(30000)）| MU103=30000hp alive=true（基线 Some(30000)）| last_code=None | frame=0 timer=900.000s（基线 900.000s）
[adv-slg] ✓ m1_advance：跳转台账含 IDS0104=true（期望 true）| 当前 script=9999.scn | EF存活=0 | slg=false
[adv-slg] ✓ m1_verdict：last_code=None（期望 Some(1)，观测可能在收尾瞬间已被消费）| EF存活=0
[adv-slg] ✓ victory_writeback：blob[19] +750（期望 750，0 → 750）| blob[21] +6（期望 6，0 → 6）
[adv-slg] ✓ adv_alive_after_slg：adv_ended=false script=9999.scn busy=true
[adv-slg] 断言 7/7 通过；帧数 6379；截图 7 张；最终阶段 Done
[adv-slg] PASS：真实 AdvScene→SLG→M 预览→返回 M1→默认 M1 Advance→0140.scn 全链路通过（exit 0；仅 debug-tools 自测）
```

关键生产日志（说明走的是真路径）：
```
  [读档续播] var2 续播点：0130.scn @ 字节偏移 2473
  [读档恢复] 槽 1  →  脚本 0130.scn · 恢复 1 个 flag
  [SLG-M2] 机师成长合并（存档 trailer records[1]）：MU101 攻 0.70→0.750 防 0.20→0.500
  [SLG] \Exit(2) → SLG M1 开发占位（payload=0x0111 = w004&0xFFFF；Exit 帧快照 w101=104）：mp01_1_1.tbl；6 个我方 / 13 个敌方、计时 900s
  [SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → Advance（code=1）
  [SLG] 胜利回写（M1 最小集合，docs/175 §8）：blob[19]+=750、blob[21]+=6
```
注意 `[SLG-M2] 机师成长合并` —— 这条**只有真实存档进入才有**，沙箱没有，是"真上下文"的硬证据。

### 6.2 `--no-m` 对照（不按 M，等待态直接 Confirm 走默认 M1）

```
target\release\desktop.exe --debug adv-slg --no-m
```
`exit=0`、断言 **5/5**、frames=2182、截图 2 张。日志确认：
`阶段 SlgWaiting → M1Start（全局帧 331）` 之后**没有** `注入 SlgKey(77)` 行 → 确实没按 M。

### 6.3 `--interrupt-frames 300`（预览中途 Backspace）

```
target\release\desktop.exe --debug adv-slg --interrupt-frames 300
```
`exit=0`、断言 **7/7**、frames=2522、截图 6 张（第 4 张为 `04_preview_interrupted`）。
日志：`frame=651 phase=PreviewReturn 注入 SlgKey(8)`，**该路径没有再发 Confirm 返回**（Backspace 已回等待态），
且 `preview_return_restored` 仍通过（快照恢复与"跑完再返回"同语义）。

---

## 7. 截图（默认支路，`_tmp\advslg_244\full3\`）

7 张全部 640×480、1,229,438 B，**SHA256 两两不同**（画面真的在变，不是同一帧复制）：

| # | 文件名 | SHA256 |
|---|---|---|
| 01 | `advslg_slot0_01_slg_waiting.png` | `EDA8032D250E1E8E88B39DF300490AFBE456816D2E206D3694956B2DE9FDE526` |
| 02 | `advslg_slot0_02_m_loaded.png` | `E1CA9C2499F76CD4B72227333CC1533B7CC9EF2404418FFAFF5F267415CBFC21` |
| 03 | `advslg_slot0_03_preview_combat.png` | `9DF62864229FC5FE46BC297AED2E5C679F8DB1DB475FFFAAD6450EB11D7EFEBB` |
| 04 | `advslg_slot0_04_preview_kill.png` | `EB6C396A805D748E96D56E6BCD8943F6AB1FE99E98A19A09B46C2C06D1AB70D6` |
| 05 | `advslg_slot0_05_preview_finished.png` | `7CA2A4987C1EC4FFB393215885E1C60F626A51AEB9529EE50FD3DDF89FA61CF9` |
| 06 | `advslg_slot0_06_m1_waiting.png` | `77A5FC8DE0E3400041E7C41BA823CC5B6FE93250F02627B22CA663D464E0400F` |
| 07 | `advslg_slot0_07_back_to_adv.png` | `EAE436DA86A74E48C318B4AF3B6B564041EDA90E31F100EDFD45C79E23FF26F6` |

目视核对结论：
- **01 等待态**：无 `SLG-DEMO`/`m2heavy` 横幅；左上 `M1 占位规则 · 真实 HUD 首帧部分 · 非 1:1`、
  `AW 6/6  EF 13/13  等待指令`、`Enter/左键 全军攻击开打 · Esc 不下令（M1 占位）`；右侧 `时间 015:00.00`；
  AW 侧单位条 6 格；真实 3D 舰体。**没有任何调试横幅**。
- **02 M 装载后**：横幅变为 `真实战斗预览 · MU101 对 MU201（单舰子集）` / `WE200+WE202 真实实弹 · 非原版完整战斗/非默认局` /
  `等待指令 · Enter/左键 开始预览` / `按 Backspace 取消并返回 M1 等待 · 不结算原版胜负`。
  相机切到预览机位（红黑涂装 EF 舰 + 小行星）。
- **04 击毁帧**：`MU201 HP 0/30000` + `f=3796`，左上为真实击毁爆炸（橙白火球），EF 舰在左侧存活。
  **这是「目标真被打死」的直接视觉证据**，而非只有 HUD 文字。
- **06 返回 M1**：画面与 01 **语义完全一致**（同机位、EF 13/13 全存活、AW 6/6、无预览横幅）。
  哈希与 01 不同仅因 HUD 计时/RAT 相位不同 —— 这正是「非破坏性返回」的证据。
- **07 回 ADV**：真实舰桥场景（章节标题框「巡洋舰·舰桥」，仪表盘/座椅/星窗，淡入中）。

---

## 8. 最终 release

| 项 | 值 |
|---|---|
| 路径 | `target\release\desktop.exe` |
| mtime | `2026-12-23 23:48:16` |
| size | `10,609,152` B |
| SHA256 | `D045B5C0780BCA770C17CCF37BA9A36DD09481D03AAC4FBCDC5B63B9B94A2A4B` |

---

## 9. 回归（同一最终二进制）

| 回归项 | 命令 | 结果 |
|---|---|---|
| 旧 m2heavy | `--debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000` | **exit=0 PASS outcome=GameOver frames=3309 shots=18**；**18/18 图与 docs/238、docs/239 基线同 SHA256** |
| 默认 0111 | `--debug slg` | **exit=0 PASS outcome=Advance frames=857 shots=5**；**5/5 同哈希**（`E66A19EB` / `458F308A` / `3BA4AE06` / `8142111D` / `37434A59`） |
| `--slg-preview` | `GA_PREVIEW_AUTO_CONFIRM=1 desktop --slg-preview` | **exit=0 PREVIEW ENDED** `MU201 hp=0 alive=false \| MU103 hp=30000 alive=true \| last_code=None outcome=None`（`outcome=None 属预期，不是失败`） |

m2heavy 18/18 哈希（逐张与基线上表一致，摘录）：
`01_start=1A855839…`、`03_state1=B6467CB2…`、`06_we202_missile_flight=A9D00106…`、
`07_we202_hit_explosion=73EE6774…`、`12_kill_explosion_mid=67059759…`、`13_finished=5049DB2D…`

> ⚠ 踩过的坑：m2heavy 的 `--expect` 默认是 `advance`，跑 m2heavy 必须显式 `--expect gameover`。
> 第一次漏了这个参数，得到 `FAIL: outcome=GameOver 不符合 --expect advance` —— 与本次改动无关。

### 9.1 测试与门禁

| 项 | 结果 |
|---|---|
| `cargo test -p desktop --bin desktop` | **1784 passed / 0 failed / 10 ignored**（含本轮新增 10 条） |
| `cargo test -p desktop --test behavior_evidence` | **21 passed / 0 failed** |
| `cargo check -p desktop --no-default-features` | **通过**（`advslg.rs` / `AdvSlgProbe` 均无产物） |
| `python tools/verify/check_third_direction.py --strict` | **exit 0**（✅ 方向 ③ 全部已登记） |
| `python tools/verify/check_slg_gate.py --strict` | **exit 0**（PASS third_direction） |
| `python tools/verify/check_slg_hud.py --strict` | **exit 0**（断言 102 通过 / 0 失败） |
| `python tools/verify/check_slg_m2_beam.py --strict` | **exit 0**（断言 39 通过 / 0 失败） |

> 注：verify 脚本在 GBK 终端会因 `✅` 字符抛 `UnicodeEncodeError`（脚本自身问题，非门禁失败）。
> 用 `PYTHONIOENCODING=utf-8` / `PYTHONUTF8=1` 运行即 exit 0。

### 9.2 `no_hardcoded_resources::no_unapproved_resource_literals` 仍是既有红灯

`cargo test --workspace --all-targets` 里该项报 **112 处未登记资源字面量**（共扫 221 文件 / 180 处）。
按文件分布核对：**`modes/debug/advslg.rs` 贡献 0 条**。
主要来源是既有文件：`title/saveload/script_for_save_real.rs`(24)、`title/config/mod.rs`(16)、
`audio/slg_sfx.rs`(9)、`map/mod.rs`(7)、`slg/real3d.rs`(7) 等；
`modes/adv/mod.rs` 的 2 条在 `:10452 "{w}.scn"` 与 `:10491 "0000.scn"`（我的探针在 10627 之后，非我引入）。
docs/113、119、124、128、168 均记载该测试为**既有豁免红灯**（历史上 66/74 处，本轮随代码增长到 112 处）。

---

## 10. `--debug adv-slg` 与既有入口的分工

| 入口 | 上下文 | 输入 | 用途 | 本轮是否改动 |
|---|---|---|---|---|
| `--adv` | 真实 `AdvScene` | 真实玩家键鼠 | 正常游戏 | 否 |
| `--slg-preview` | 独立 | `GA_PREVIEW_AUTO_CONFIRM=1` smoke | 玩家/AI 看真实战斗预览 | 否（回归同哈希） |
| `--debug slg` | 独立沙箱 | `--auto` / `--cam-script` | 规则/渲染/相机回归 | 否（回归同哈希） |
| **`--debug adv-slg`** | **真实 `AdvScene`** | **进程内 `InputEvent`** | **全链路端到端自测** | **本轮新增** |

---

## 11. 未做 / 边界（诚实清单）

1. **只用 MU101↔MU201 单舰子集预览**（docs/241 边界）：M 装载的是 m2heavy 子集，不是完整 M2 规则。
2. **`--no-m` 不产生预览截图**（只有 2 张）：对照路径的意义就是"没走预览"，拍预览图会误导。
   因此 `01/02/03/04/05` 只在按 M 的支路出现，`--no-m` 只有 `01_slg_waiting` + `07_back_to_adv`。
3. **`m1_verdict` 读不到 `Some(1)`**：真链路在 `type 1` 跳章时已消费 outcome，用 `EF存活==0` 兜底（§4.2）。
   没有为了"读到 code=1"去改生产代码的消费时机。
4. **帧数与真实时间相关**：`App` 用墙钟 `dt`（`FrameClock`，首帧 1/60、上限 0.1s）。一台慢机上 6379 帧可能远超 2 分钟；
   `--max-frames` 是**渲染帧**上限（默认 20000），不是秒数。
5. **不开 headless**：`rt_gfx::App` 只在 `resumed` 建窗，没有 headless 开关；本命令必然开一个 640×480 窗口。
   窗口不抢焦点、不移动鼠标，但**屏幕上会出现**——纯命令行不等于纯无窗。
6. **`--slot` 只对真档有意义**：只测 ga01（槽 0）。其它槽若指向 SLG 之前的剧情也能跑，但断言里的
   `mp01_1_1` / `MU201` / `0140` 都是按 ga01 这条剧情写死的；换存档需要重新核对期望值。
7. **`ADV_CONFIRM_EVERY = 12` 是经验值**：若某页打字机特别长（或转场特别长），可能需要调大；
   当前 ga01 全链路 289 帧就进了 SLG，余量充足。
8. **未覆盖 `\Exit(4)`（GameOver）路径**：本命令见 `title_requested` 直接 Fail 并打印原因。
   要测 GameOver 需要另加 `--expect` 式参数，本轮没做。

---

## 12. 文件与产物

- 代码：`apps/desktop/src/modes/debug/advslg.rs`（新）、`modes/debug/mod.rs`（+分派）、`modes/adv/mod.rs`（+只读探针）
- 本文档：`docs/244-debug-adv-slg-正常AdvScene驱动的SLG全链路无人值守真机自测.md`
- 真机日志（未入库）：`_tmp\advslg_244\full3.log`（默认）、`nom.log`、`interrupt.log`、`stage1.log`
- 截图（未入库）：`_tmp\advslg_244\full3\`（7）、`nom\`（2）、`interrupt\`（6）
- 回归日志/截图（未入库）：`_tmp\advslg_244\reg_m2heavy2.{log,png 18 张}`、`reg_0111.{log,png 5 张}`、`reg_preview.log`
