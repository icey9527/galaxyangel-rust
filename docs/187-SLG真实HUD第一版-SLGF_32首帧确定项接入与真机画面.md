# 187 · SLG 真实 HUD 第一版：`SLGF_32` 首帧确定项（控制台/时间/快捷槽）接入真机画面 + 左上 M1 占位规则护栏标签（2026-12-20）

> 依据 docs/185（HUD 布局/输入只读取证）、docs/184/186（真实 3D 单位/小行星背景已接 `SlgScene`）。本批把 **原版 `SLGF_32.tbl` 的真实 T32 贴图**按 T32 头坐标/priority 合成进 `SlgScene` 的 2D 叠层，替换旧「顶部/底部紧凑 M1 占位条」为主画面；左上角**只保留一小块明确标注 M1 占位规则的护栏标签**（非原版 HUD 元素，M2 规则接管后删）。
> **仍不是完整原版 HUD**：只做 docs/185 §2.7 的 1–5 确定项；f/B/L 态、按钮点击、雷达、消息窗、动态 UnitStatus/HP 条、`pgured/pgumax`(.rat)、源切换 `pgsrc30.rat`、BossMarker、整屏 pubase/pibase、鼠标指针等未接（§4）。

## 0. TL;DR

- 新增 `apps/desktop/src/modes/slg/hud.rs`（`SlgHud`/`HudTex`）：
  - 只读 `Assets::open_default()` → `SLGF_32.tbl` → `fmt_slg::ui::UiTable::parse`；按 `(段,key)` 取资源名 → `assets.read_path(name)` → `fmt_image::Header::parse` + `fmt_image::Surface::decode`（RGBA8 直通）→ 保留头里的首帧 `pos_x/pos_y/width/height/priority/additive`。
  - 已加载（真实 T32，全部来自资产）：`Console` `#2 pgcbase`、`#5 pgcbt01`、`#7 pgcbt02`、`#9 pgcbt03`、`#11 pgcbt04`、`#13 pgcbt05`、`#15 pgcbt06`、`#17 pgcbt07`、`#19 pgcpad0`、`#22 pgcpad1`（10 张）；`TimeFont` `#5 pgtbase` + `#10..#19 pgtime0..9`（10 张数字）；`ShortCut` `#109/#119/#129/#139/#149/#159 pgubar0..5`（6 条）+ `#100/#110/#120/#130/#140/#150 pgubt1..6_0`（6 图标）。**不加载 `pubase.tbm`/`pibase.t32`**（docs/185：整屏机体情报/作战情报页，不是 HUD 背景）。
  - `time_digits_for(seconds)`：docs/185 §2.2 的 7 槽公式（`000:00.00`，以厘秒整数避免浮点误差）；M1 当前用 `SlgScene::timer_remaining()`（M1 占位计时）驱动。
  - `info` 一行摘要 + `warnings`；`load_default` 失败→`SlgScene` 回退紧凑 M1 占位护栏条（旧 `build_overlay` 无 hud 分支）。
- `apps/desktop/src/modes/slg/render.rs`：
  - `build_overlay(scene, hud: Option<&SlgHud>, font_body, font_title)`：hud=Some → `build_real_hud`；None → 旧紧凑 M1 占位条（回退）。
  - `build_real_hud`：透明 Canvas，按 T32 `priority` 升序（32768 底：`pgcbase`/`pgtbase`/`pgubar`；32784 时间数字；33024 控制台按钮/手柄/快捷图标）CPU blit 全部贴图；`blit_hud_tex` 直通 RGBA→预乘 alpha Canvas（`out=src*sa + dst*(1-sa)`），沿用既有 `unpremultiply → 单张 640×480 叠层贴图 → GPU 直通混合` 路径，真实 3D 自然透出。
  - 时间数字槽位：`TIME_X=[529,541,553,574,586,606,618]`、`y=13`（docs/185 §2.2 静态表）；数字组 `pgtime{digit}` 只画当前值。
  - 快捷槽：`aw_slot_count=min(6, AW 单位数)`；只画有 AW 槽的 `pgubar{i}`+`pgubt{i+1}_0`（`pgubt1..6_0` 每槽基础图标）。⚠ 未按存活/状态切换 f/B 图（全 6 槽静态显示到战斗结束）。
  - 左上角 M1 占位规则护栏标签（`x2,y2,w410,h54`，预乘深色 alpha185；用 `font_body` 系统字）：第 1 行 `M1 占位规则 · 真实 HUD 首帧部分 · 非 1:1`；第 2 行 `AW alive/total  EF alive/total  <等待指令|进行中 f=N|code=N（胜/负）>`；第 3 行 `Enter/左键 全军攻击开打 · Esc 不下令（M1 占位）`（开打后 `Enter/左键 全军攻击（M1 占位规则）`）。**这不是原版 HUD 元素**，只是诚实护栏；主画面顶/底旧紧凑条已不再画。
- `apps/desktop/src/modes/slg/scene.rs`：字段 `hud: Option<SlgHud>`、`hud_tried`；`ensure_real3d` 成功加载 3D 后调用 `ensure_hud()`（懒加载一次；成功 `[SLG-HUD] <info>` 写 stdout+scene.log，失败 `[SLG-HUD] 真实 HUD 未启用（回退紧凑占位）…`）；`sprites_with_sink_mode` 的 overlay 分支把 `self.hud.as_ref()` 传给 `build_overlay`。`sprites_with_sink`（无 GPU 测试路径）与回退 `build` 完全不变；`release_gpu` 不涉及 HUD（纯 CPU 资源）。
- `render.rs`/`mod.rs` 顶部注释更新；新增 `hud::tests::time_digits_formula_matches_docs_185`、`hud::tests::real_slgf32_first_frame_textures_load`（真实资产：console 10、pgtbase 1、digits 10、bars 6、icons 6、`pgcbase` (217,433,206,47,prio32768)、`pgtbase`(486,13)、`pgubt1_0`(16,291 26×26)、`pgubar0`(1,291)、`pgtime0` 13×20、无 warnings）。

## 1. 真机验收（release 手建版 `cargo build --release -p desktop`，2026-12-20 03:3x；最终脚本版见 §5）

命令（`GA_SAVE_DIR=D:\ga`；`GA_SHOT_DIR` 各目录）：

```powershell
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto esc     --expect gameover
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --camera cam2
.\target\release\desktop.exe --debug slg --payload 0x0121 --auto confirm --expect result
```

- 四路全 **PASS**（0111 confirm/cam2：Advance 617 帧/5 图；0111 esc：GameOver 197 帧/4 图；0121 confirm：Result 361 帧/6 图）；日志均出现 `[SLG-HUD] 真实 HUD（SLGF_32 首帧确定项，docs/185 §2.7 的 1–5）已载入：控制台 10 张…+ pgtbase 1 + pgtime 10 张 + 快捷槽条 6 + 图标 6；未接 f/B/L 态…`，无 `[SLG-HUD] 警告`。
- 截图目录 `_tmp/slg_shots_realhud_3_{0111_confirm,0111_esc,0111_cam2,0121_confirm}/`；日志 `_tmp/slg_sandbox_realhud_3_*.log`。等待帧 sha256（全 64 位见日志/文件）：

| 路径 | 等待帧 `slg_*_01_waiting.png` sha256 | 其他 |
|---|---|---|
| 0111 confirm（cam1） | `2855866790a157be0cfa9c82bae975a69ba4ac4f15384accc010d6210e3d629b` | 02 `a1875598…`；03_mid `f23bd67f…`；04/05 `51323e53…`（收尾帧相同，既有行为） |
| 0111 esc（cam1） | 同上 `28558667…` | 02 `f0c52d41…`；04/05 `33088062…` |
| 0111 cam2（调试） | `a4b52bf888dae3961a7f2f4a37c85881497c1b0181cb5a10d756e78d7b0ddf9e` | 02 `85860550…`；03 `ec9c65e5…`；04/05 `3e1b1cbb…` |
| 0121 confirm（cam1） | `aa2ad1bc76487839fbce38ec8b18a5e325e3e2aabfeda8a264312114ddd9eae0` | 02 `1b483192…`；04 `dd2c0746…`；result_01/02/03 = `378ea9af…`/`875d67d6…`/`dc95508a…`（与 docs/186 完全一致 → 结算 2D 画面未受影响） |

### 1.1 目视（代理本人看真机 PNG）

- **`slg_0111_01_waiting.png`（0111 confirm）**：右上原版 `pgtbase`「时间 : . 」纹底 + 7 槽白色数字 **`015:00.00`**（M1 初始 900s = 15 分钟）；底部中央原版蓝色控制台 `pgcbase`（206×47）+ 7 个按钮图标 + 左旋转/右平移两只手柄（`pgcbt01..07/pgcpad0/1` 真实贴图，位置 217..423,433..480）；左侧 6 个蓝底快捷槽图标（`pgubt1..6_0`，每槽 26×26 @16,291+30i）与槽底条；中间真实 MU103 3D 舰体清晰；左上角半透明护栏小标签完整显示 3 行（`M1 占位规则 · 真实 HUD 首帧部分 · 非 1:1` / `AW 6/6  EF 13/13  等待指令` / `Enter/左键 全军攻击开打 · Esc 不下令（M1 占位）`）。屏幕**不再有** docs/184/186 的顶部标题条+底部提示条。
  - 与 `_tmp/hud-rev/mock_hud.png`（docs/185 资源头合成参考，非原版截图）对照：控制台/时间底/快捷槽位置一致；参考图里的消息窗 `pgwin/pgfwin`、雷达 `pgrbase` 本批**未画**（有条件显示，docs/185 标 C），故画面上没有它们是正确的第一版范围。
- **`slg_0111_03_mid.png`**：右上时间变为 **`014:56.84`**（M1 剩余约 896.84s），证明 `pgtime` 7 槽由状态实时驱动、逐帧重建；护栏标签 `AW 4/6  EF 8/13  进行中 f=197`、第 3 行切到 `Enter/左键 全军攻击（M1 占位规则）`；控制台/快捷槽静态不变；3D MU103 仍在。
- **`slg_0111_01_waiting.png`（0121 confirm）**：mp01_2_1 深色战舰 + 同一套真实 HUD：时间 `015:00.00`、控制台/快捷槽（只显示前 6 个 AW 槽，AW 总 9 个）；护栏 `AW 9/9  EF 12/12  等待指令`。胜利后 result_01/02/03 仍为既有 `SlgResultScene` 2D 画面（哈希与之前相同）。
- **cam2 调试**：小行星全场景上叠加同一套真实 HUD（控制台/时间/快捷槽/护栏标签），用于确认 HUD 与背景不互相遮挡关键区域（时间右上、控制台底部中央、快捷槽左列）。
- esc 路径 `04_verdict.png`：AW 0/6、M1 负；护栏标签显示 `code=7（负）`（或对应帧），3D MU103 已按 alive 过滤消失；真实 HUD 仍绘制（静态）。

## 2. 数据/换算依据（A 级清单见 docs/185）

- `SLGF_32.tbl`（gadat002 #357；282 记录/14 段）；本批读取的段/键与 T32 头坐标/尺寸/priority 用真实资产测试固定：`Console` #2 `pgcbase.t32` 206×47 @217,433 prio32768；`#5 pgcbt01` 204×7 @218,473；`#7 pgcbt02` 20×20 @222,450；`#9 pgcbt03` 20×20 @246,450；`#11 pgcbt04` 20×15 @310,434；`#13 pgcbt05` 20×15 @310,456；`#15 pgcbt06` 20×20 @374,450；`#17 pgcbt07` 20×21 @398,450；`#19 pgcpad0` 37×37 @333,434；`#22 pgcpad1` 37×37 @270,434；`TimeFont #5 pgtbase` 118×18 @486,13 prio32768；`pgtime0..9` 13×20（头内 0,0，实际槽位 x=529/541/553/574/586/606/618、y=13、prio32784）；`ShortCut #109+10i pgubar{i}`（i=0..5：10×28@1,291 / 15×28@1,321…）；`#100+10i pgubt{i+1}_0` 26×26 @16,291+30i。
- 时间数字（docs/185 §2.2）：`ctx+352..376` 七位对应 `⌊t/6000⌋、⌊t/600⌋、⌊(t%600)/60⌋、⌊(t%60)/10⌋、t%10、⌊frac*10⌋、⌊(frac-v372*0.1)*100⌋`；本实现用厘秒整数 `cs=floor(t*100)`：分钟=cs/6000 → 百/十/个位、秒=(cs/100)%60 → 十/个位、厘秒=cs%100 → 十/个位。M1 `timer_remaining()` = `ctx+64` 等价（900s → `015:00.00`，与 docs/185 的 `000:00.00` 格式一致）。
- 合成：T32 解码 RGBA 直通 → CPU 预乘 alpha 叠到透明 Canvas（遇 `sa==0` 跳过；alpha 直通混合）→ `unpremultiply` → `Surface` → 既有 `SlgTextureSink::slg_upload/update` → `SpriteDraw::new(tex,0,0)`；与 docs/184 同一 GPU 叠层机制。

## 3. 与旧路径的关系

- `SlgScene::sprites_with_sink`（FakeSink 测试）：仍走旧 `build` 实色占位画布 + solid 底 + 贴图，行为/断言完全不变。
- 真实 GPU 路径 `sprites(Renderer)`：3D 加载成功且 HUD 加载成功 → 真实 HUD 首帧确定项 + 左上 M1 护栏标签；HUD 加载失败 → 旧紧凑 M1 占位护栏条（`build_overlay(hud=None)`）；3D 失败 → 旧实色占位（`build`）。
- `--debug slg --camera cam2` 仍只切调试相机（调试选项不变）；真实 HUD 同样显示。
- 日志：真实 3D 路径现在多一条 `[SLG-HUD] …`（stdout + `scene.log` 的最近事件）；无 GPU 测试不触发，不影响既有日志断言。

## 4. 当前边界（HUD 仍非完整原版）

| 项 | 状态 |
|---|---|
| 已接真实 HUD | ✅ 控制台静息态 10 张（pgcbase/pgcbt01..07/pgcpad0/1）+ pgtbase + 7 槽实时 pgtime + 左列 6 槽 pgubar/pgubt_0（真实 T32、真实坐标/尺寸/priority，CPU blit 到透明 Canvas）。|
| 未接/仍占位 | ❌ 所有 f/B/L 焦点/禁用变体与悬停/按下态；`pgcbt00` 动态条；`pgusel/pguem`；`pgured0/pgumax1..5`（50 帧 .rat 红条/爆发条）；`pgcbt01`/`pgcbase` 的 200ms 淡入；`pgsrc30.rat` 源模式（ctx+452≠0 隐藏时间显示 rat）；❌ 雷达 `pgrbase`（x=640→517 滑入/竖条按钮/线环）、消息窗 `pgwin/pgfwin`+4 行文本、动态 UnitStatus（`pguawin/pguaset0..5/pguact*` 按单位投影坐标 Move、PrimeObj HP/EN/SP 条、pguem/pgusel）、BossMarker `pgmbos/pgmpnt`、整屏 `pubase.tbm`（MachineInfo）/`pibase.t32`（MapInfo）页与按钮、鼠标指针 `Cursor`、RMenu 53 条。|
| 状态语义 | ⚠ 时间数字由 **M1 占位计时** `timer_remaining()` 驱动（不是原版规则引擎时钟）；快捷槽图标只按「存在 AW 槽」显示 6 个（未按单位存活/选中/焦点/禁用切换贴图；阵亡后仍显示）；所有按钮/手柄**不可点击**（输入仍是 M1 Confirm/Esc），无相机控制；`pgcbt01` 不淡入直接全显。|
| 显示显隐（C） | ⚠ 雷达/消息窗首帧显隐在 docs/185 标 C（条件显示），本批不画；待原版运行截图核对后再决定是否常显/滑入。|
| 护栏标签 | ✅ 左上角小块 M1 占位规则护栏（非原版 HUD）；真实 HUD 齐备且 M2 规则接管后删除。它占 x2..412,y2..56，不挡右上时间（486,13）/底部控制台/左列快捷槽。|
| 基准 | ❌ 仍无原版运行截图；`mock_hud.png` 是资源头合成参考，不是原版真机图；本批不能宣称 HUD 画面已 1:1。|

## 5. 收口/证据

- 代码：新增 `apps/desktop/src/modes/slg/hud.rs`；改 `slg/render.rs`（build_real_hud/blit_hud_tex/护栏标签/签名）、`slg/scene.rs`（hud/hud_tried/ensure_hud/aw_slot_count/overlay 传 hud）、`slg/mod.rs`（mod hud + 注释）；`docs/187` 本文。
- 测试：`_tmp/realhud_full_tests.log`（desktop --bin desktop：**1593 passed / 0 failed / 10 ignored**，50.28s；+2 hud 测试）；真实资产加载测试确认 10+1+10+6+6 张 T32 全部解码、无 warning。
- 真机日志（手建 release 03:3x）：`_tmp/slg_sandbox_realhud_3_{0111_confirm,0111_esc,0111_cam2,0121_confirm}.log`；图 `_tmp/slg_shots_realhud_3_*/`（等待帧哈希见 §1）。
- 最终 release：`tools/build_release.ps1` 重建 exe（2026-12-20 **03:44:03**，9,612,288 B，脚本确认「比最后一次改动新」；`_tmp/realhud_build_release_script.log`）；最终 exe 复跑四路全 PASS 且等待帧哈希与手建版一致：`0111 confirm` 28558667… / `0111 esc` 28558667… / `0111 cam2` a4b52bf8… / `0121 confirm` aa2ad1bc…（617/617/617/361 帧；日志 `_tmp/slg_sandbox_final_hud_*.log`、图 `_tmp/slg_shots_final_hud_*/`）。代码提交 `99cf0c8`，台账重钉提交见 git log（`remap_ledger.py f6b98da` → 3 漂移；21 passed）。
- 下一步：① HUD 动态项（按存活/选中/焦点切 f/B 图、UnitStatus/HP 条、pgured/pgumax、雷达滑入、消息窗、`pgcbt01` 淡入）与 `pgcbt02..07/pgcpad` 鼠标交互；② 相机真实输入（`p3h-camera-input`：C 切 cam1/2、方向键旋转、小键盘平移/缩放、鼠标拖动 pgcpad0/1）；③ 继续 p3d 剩余（行星公告板 DDS/billboard、frea、ob41/ob01、hk、小行星随机量/公转/LOD）；④ M2 真实战斗规则替换 M1 占位，随后移除左上 M1 护栏标签。
