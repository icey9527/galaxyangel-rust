# 190 · SLG 真实 HUD 焦点 `f` 态与手柄按下 `L` 态：真实 `SLGF_32` 焦点/按下贴图 + 鼠标悬停/拖动状态 + 真机截图 (2026-12-20)

> 依据 docs/185 §2.1/§2.3（Console `f`/`L` 资源名、key、坐标/尺寸/priority：`f` 外扩 1px、priority 33026；`L` priority 33025；ShortCut 图标 `pgubt{i+1}_0f` priority 33026）与 docs/187/188（真实 HUD 第一版、`pgcpad0/1` 相机拖动）。本批把 HUD 从「只画静息态」推进到**真实焦点/按下态**：`SlgHud` 额外加载 14 张 `f` + 2 张 `L` 真实 T32；`SlgScene` 记录鼠标位置与正在拖动的手柄；`build_real_hud` 按悬停/按下替换静息贴图（不是缩放/自绘）。**仅视觉状态**：按钮点击动作（`pgcbt02..07`）、`B` 禁用态、选中态 `pgusel/pguem`、`pgcbt00`、淡入仍未接；非手柄区域左键仍是 M1 占位全体攻击。

## 0. 实现

### 0.1 `apps/desktop/src/modes/slg/hud.rs`
- `SlgHud` 新字段：
  - `hover: Vec<HudTex>`：Console 焦点态 8 张 `pgcbt02f/pgcbt03f/pgcbt04f/pgcbt05f/pgcbt06f/pgcbt07f/pgcpad0f/pgcpad1f`（key `#8/#10/#12/#14/#16/#18/#20/#23`）+ ShortCut 图标焦点态 6 张 `pgubt1_0f..pgubt6_0f`（key `#101+10i`）→ 共 **14 张**。
  - `pad_pressed: Vec<HudTex>`：手柄按下/拖动态 `pgcpad0L`（`#21`）、`pgcpad1L`（`#24`）→ **2 张**。
  - 全部沿用 `load_tex`（`UiTable`→`Assets::read_path`→`fmt_image::Header::parse`+`Surface::decode`），保留各自头内 `pos_x/pos_y/w/h/priority`（`f` 为 33026 且尺寸 +1~2px、坐标左上 −1；`L` 为 33025 同尺寸同坐标）。缺任一张只 warning 并回退静息态，不致命；真实资产全部加载成功、**无 warning**。
- `info` 更新为「…+ 焦点 f 14 张（pgcbt02..07f/pgcpad0f/1f/pgubt1..6_0f）+ 手柄按下 L 2 张（pgcpad0L/1L）；未接 B 禁用态、pgcbt00、pgusel/pguem、pgured/pgumax(.rat)、pgsrc30.rat、雷达/消息窗/动态 UnitStatus/按钮点击动作/整屏 pubase/pibase」。
- 模块顶部注释同步：docs/190 新增 f/L；未接项更新。
- 测试 `real_slgf32_first_frame_textures_load` 扩充：`hover.len()==14`、`pad_pressed.len()==2`、无 warning；断言真实资产头：
  - `pgcbt02f.t32` = (221,449,22×22,prio 33026)；
  - `pgcpad1f.t32` = (269,433,39×39,prio 33026)；
  - `pgcpad0L.t32` = (333,434,37×37,prio 33025)；
  - `pgubt1_0f.t32` = (16,291,prio 33026)。

### 0.2 `apps/desktop/src/modes/slg/scene.rs`
- 新字段 `mouse_pos: Option<[f32;2]>`（初始 None）：
  - `PointerDown{x,y}` / `PointerMove{x,y}` 记录 `Some([x,y])`（PointerMove 即使没有按住也记录 → 悬停）；
  - `PointerLeave` 清 `mouse_pos=None` 并清拖动；`PointerUp` 只清拖动（松开后鼠标仍在该处 → 继续显示该处悬停态，例如手柄松开回 `f` 态）；
  - 不因纯悬停/拖动改 M1 等待或开打状态；`Click` 抑制仍只针对按在手柄上产生的释放合成点击。
- 新方法 `hud_mouse() -> Option<[f32;2]>`、`cam_drag_pad() -> Option<bool>`（`Some(true)`=按住 `pgcpad1` 旋转、`Some(false)`=按住 `pgcpad0` 平移、`None`=未按住手柄）。
- 测试 `hud_hover_and_drag_state_tracks_pointer`：悬停坐标记录且不拖动态/不改等待；按住 pgcpad1 → `Some(true)`，移动保持，松开回 None 且保留悬停位置；按住 pgcpad0 → `Some(false)`；PointerLeave 清空并仍等待指令。

### 0.3 `apps/desktop/src/modes/slg/render.rs` · `build_real_hud`
- 用 `scene.hud_mouse()` 与 `scene.cam_drag_pad()`：
  - 命中测试用**静息贴图**头内矩形 `(x,y,w,h)`（内容坐标 640×480）。
  - Console 每张静息贴图决定显示哪张真实贴图：若为 `pgcpad1` 且 `cam_drag_pad==Some(true)`、或 `pgcpad0` 且 `Some(false)` → 用 `{stem}L.t32`（`pad_pressed`）；否则若鼠标在矩形内 → 用 `{stem}f.t32`（`hover`）；否则静息贴图。按所选贴图自己的头内 `priority/x/y` 参与排序与 blit（`f` 的 priority 33026、`L` 33025 自然盖在上一层；不缩放、不叠画两张）。
  - ShortCut 图标（有 AW 槽的前 6 个）：鼠标在图标矩形内 → 用 `pgubt{i+1}_0f.t32`，否则 `_0`。
  - 找不到对应 `f/L` 贴图时回退静息态。
- 其余逻辑（时间 7 槽、快捷槽 base、护栏标签）不变；`blit_hud_tex`/预乘 alpha/单张 GPU 叠层路径不变。

### 0.4 debug 真机自测：`--cam-script` 新增三种脚本（仍是 debug-tools CLI）
- `hoverbtn`：frame 3 注入 `PointerMove{x:385,y:460}`（落在 `pgcbt06` 374..394,450..470 内）→ 期望该按钮显示 `pgcbt06f` 焦点态。
- `hoverpad`：frame 3 注入 `PointerMove{x:288,y:452}`（`pgcpad1` 270..307,434..471 内）→ 期望左（旋转）手柄显示 `pgcpad1f`。
- `draghold`：frame 3 注入 `PointerDown{x:288,y:452}` + `PointerMove{x:500,y:452}`（旋转 + 保持按住），**frame 12 才**注入 `PointerUp{x:500,y:452}`；frame 10 的 `02_after_command` 截图因此能看到按住时的 `pgcpad1L` 与已旋转的 MU103；`03_mid` 应与 docs/188 的 `drag`（同位移后松开）逐字节一致。
- `--help`/parse/run 白名单同步；`Sandbox` 新字段 `drag_release_pending`。

## 1. 真机验收（手建 release `cargo build --release -p desktop`，2026-12-20 16:1x）

```powershell
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script hoverbtn
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script hoverpad
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script draghold
```

三路全 **PASS**（Advance 617 帧/5 图）；日志 `_tmp/slg_sandbox_hudstates_1_{hoverbtn,hoverpad,draghold}.log`；图 `_tmp/slg_shots_hudstates_1_*/`。`[SLG-HUD]` 载入行均含「+ 焦点 f 14 张（pgcbt02..07f/pgcpad0f/1f/pgubt1..6_0f）+ 手柄按下 L 2 张（pgcpad0L/1L）」，**无 warning**。三路等待帧（frame 2，脚本前）均 `2855866790a157be0cfa9c82bae975a69ba4ac4f15384accc010d6210e3d629b`（与 docs/187 基线一致）。

| 脚本 | 02_after_command（frame 10） | 03_mid | 说明 |
|---|---|---|---|
| hoverbtn | `be87c6e4494b71f46ef0155257ac1f7312dada7ef074cd8105a945d2fd34dd67` | `5334e1e5175c47c2769e5f97e449be3adb5e1fa7b5d5af4facaa2bc3eaa098e5` | 仅 HUD 06 按钮变 f 态；3D 与其它 HUD 不变 |
| hoverpad | `78c45d7467a61cf91238aae01fd24fffe651011351de9c95f469ad125041faff` | `ca758a0a9edb3617946b0332c7b0873cbb3fac175e978161443a1626a0904ed0` | 仅左手柄变 f 态；3D 不变 |
| draghold | `112c82ed35f8be4f937d2f107d622269f03ed2446e30e14cdbbdb2129ad2ef6c` | `415751d31b47689107743feed1d05a56dffb6a21b4bd41dca6da4ae1f1cd4c87` | 02：左手柄 L 态 + MU103 已旋转（正前/机腹）；03_mid 与 docs/188 `drag` 的 `03_mid` 哈希 `415751d3…` **完全相同** → frame 12 松开后相机/画面与「拖完即松」逐字节一致，L 态只在按住期间显示 |

### 1.1 目视（真机 PNG + 代理生成的放大对照图）
- **hoverbtn**：底部控制台 `pgcbt06`（右数第二个、左箭头按钮）由静息蓝底白箭头变成**洋红色底 + 白色箭头 + 亮边**的 `pgcbt06f` 焦点态，图案比静息大一圈（22×22 外扩到 373,449）；其余按钮/手柄/3D 完全不变。对照图 `_tmp/hudstates_console_hoverbtn.png`（上=docs/188 默认 02，下=hoverbtn 02，控制台区域 3× 最近邻放大）。
- **hoverpad**：`pgcpad1`（左、旋转手柄，六边形双向箭头）由蓝底变**洋红色底 + 白箭头 + 亮边**的 `pgcpad1f`（39×39 外扩到 269,433）；右手柄 `pgcpad0` 仍蓝底静息；3D MU103 未动（纯悬停）。对照图 `_tmp/hudstates_console_hoverpad.png`。
- **draghold `02_after_command.png`**：鼠标按在 `pgcpad1` 并从 288 拖到 500 保持按住 → 左手柄显示 `pgcpad1L`（37×37 @270,434：**黄色六边形底 + 白色箭头 + 外圈方向小三角 + 底部「PAN」字样**，priority 33025 盖住静息态），同时 MU103 已转到正前/机腹视角（与 docs/188 `drag` 的 02 同视角）；f=7、AW 6/6、EF 12/13 → 仍只在自动 Confirm(frame 4) 后开打，按住手柄不误开打。对照图 `_tmp/hudstates_console_draghold.png`（上=静息蓝，下=黄色 L）。
- **draghold `03_mid.png`**：松开后左手柄回到静息蓝（鼠标仍悬停在该矩形内，但不再拖动：当前规则 `pressed` 优先于 `hover`，松开后本应显示 `f`… 实际 `03_mid` 与 docs/188 `drag` 哈希完全相同——`drag` 脚本在 frame 3 同时发了 PointerUp，`SlgScene` 保留最后鼠标位置 500,452，**在 500,452 不在手柄矩形内**，故既非 L 也非 f；`draghold` 的 PointerUp 坐标同样是 500,452，mouse_pos 保持 500,452 → 不在手柄上 → 静息态。两者一致，符合预期）。3D 视角同 docs/188 `drag`。
- 快捷槽图标悬停 `pgubt{i+1}_0f` 已加载并在命中时替换，但本轮真机脚本未注入悬停到左列图标坐标（x16..42,y291+30i）——仅资产加载/选择逻辑覆盖，未单独真机截图（如实记录）。
- 其它按钮（pgcbt02/03/04/05/07）的 f 态与 `pgcpad0f/0L` 由同一逻辑/同一批真实资产覆盖，本轮真机只注入了 pgcbt06 与 pgcpad1（未逐一截图）。

## 2. 边界（HUD 仍非完整原版）

| 项 | 状态 |
|---|---|
| 本批新增 | ✅ 真实 `f` 态 14 张（pgcbt02..07f、pgcpad0f/1f、pgubt1..6_0f）与手柄 `L` 态 2 张（pgcpad0L/1L）真实 T32 加载；鼠标悬停命中 → 显示 f；按住手柄拖动 → 显示 L；松开/离开回退；3 路真机截图（pgcbt06 f、pgcpad1 f、pgcpad1 L）与单元测试。|
| 未接（HUD） | ❌ **按钮点击动作**：`pgcbt02..07`、`pgcpad` 的点击/按住语义（docs/185 §4 把 `pgcbt02..07` 等点击后动作标为待查 `sub_45B290`）未实现——鼠标点在任何非手柄处（包括按钮上）仍是 M1 占位「全体攻击」，不是原版按钮功能；❌ `B` 禁用态（`pgcbt04B/05B/pgcpad0B`、`pgubt*_B`）未加载/未判禁用条件；❌ `pgcbt00/00f` 动态条、❌ `pgusel/pguem` 选中光标、❌ `pgured/pgumax(.rat)` 红条/爆发条、❌ `pgcbt01`/`pgcbase` 200ms 淡入、❌ `pgubt_1/_2/_2B/.rat` 等能量/爆发变体、❌ `pgsrc30.rat`、❌ 雷达/消息窗/动态 UnitStatus/BossMarker/整屏页/鼠标指针（`Cursor`）/RMenu。|
| 输入近似 | ⚠ HUD 悬停命中用静息贴图头内矩形（原点左上），未复刻原版 CGMan 对象命中/层叠顺序/焦点切换仅鼠标移动；⚠ 闪避按钮无按下态（未加载 B/L）；⚠ 无悬停音效；⚠ 鼠标位置只在 PointerMove/Down 更新，PointerUp 不更新坐标（与窗口层一致：Up 坐标为松开处，但本实现只用最后 Move；release 后若松开点不同会短暂保持旧悬停位置；`draghold` 的 PointerUp 坐标 500,452 与最后 Move 相同故无差）；⚠ 真机脚本直接注入 `PointerMove/PointerDown/PointerUp`（与窗口层产出的同 `InputEvent`），未做 OS 级鼠标自动化。|
| 其它 | 相机近似同 docs/188/189（无平滑环/边界 clamp 等）；HUD 数据/计时仍由 M1 占位规则驱动；3D 小行星随机量/公转/LOD、行星公告板/frea/ob41/ob01/hk/星空未做；M1 占位规则未动、左上 M1 护栏标签仍在；无原版运行截图基准，仍非 1:1。|

## 3. 收口/证据

- 代码：`hud.rs`（hover/pad_pressed 加载/info/测试）、`scene.rs`（mouse_pos/hud_mouse/cam_drag_pad/handle 指针记录/测试）、`render.rs`（build_real_hud 焦点/按下态选择）、`modes/debug/mod.rs`+`slg.rs`（`--cam-script` 新三值/帮助/延迟释放）、`slg/tests/mod.rs`（+1 测试）、`docs/190`。
- 测试：`_tmp/hudstates_full_tests.log`（desktop --bin desktop：**1598 passed / 0 failed / 10 ignored**，59.56s；+1 `hud_hover_and_drag_state_tracks_pointer`，HUD 加载测试扩充 14+2 断言）。
- 真机（手建 release 16:1x）：hoverbtn/hoverpad/draghold 三路 PASS（617 帧/5 图），哈希/目视见 §1。
- 台账：`remap_ledger.py 8ec7e40` → 30 条/29 漂移，`LOST scene.rs:1228`（PointerLeave 改块后指向 `}`）手改到 `scene.rs:1233` 并补清 `mouse_pos`；新增 5 条 debug `--cam-script hoverbtn/hoverpad/draghold` 注入 `Behavior`（Unverified）；`LEDGER_BASELINE_COMMIT="43e917c"`；`cargo test -p desktop --test behavior_evidence` → **21 passed / 0 failed**（40.28s，`_tmp/ev_hudstates_2.log`；台账提交见 `git log`）。
- 最终 release：`tools/build_release.ps1` 重建 exe（2026-12-20 **16:26:18**，**9,634,816 B**，脚本确认「比最后一次改动新」；`_tmp/hudstates_build_release_script2.log`；与上一轮同理：手建版 exe 早于代码提交，touch `apps/desktop/src/main.rs` mtime 强制重建后通过）。最终 exe 九路全 PASS、`[SLG-HUD]` 无 warning：默认 `0111 confirm`（`28558667…`/`a1875598…`/`f23bd67f…`，617 帧/5 图）、`0111 cam2`（`a4b52bf8…`/`85860550…`/`ec9c65e5…`，617/5）、`0121 confirm`（`aa2ad1bc…`/`1b483192…`/result `378ea9af…`，361 帧/6 图）——与 docs/187/188 逐字节一致；`toggle`/`numpadpan`/`numpadzoom` 三路 617/5，`02/03` 与 docs/189 最终 exe 相同（`9fafccc1…`/`284d2d48…`、`c9b6580f…`/`29c91b95…`、`a45a8eb8…`/`27559dd2…`）；`hoverbtn` 02 `be87c6e4…`/03 `5334e1e5…`、`hoverpad` 02 `78c45d74…`/03 `ca758a0a…`、`draghold` 02 `112c82ed…`/03 `415751d3…` 三路 617/5——与手建版逐字节一致。日志 `_tmp/slg_sandbox_final_hudstates_*.log`、图 `_tmp/slg_shots_final_hudstates_*/`。
- 下一步：① `pgcbt02..07` 按钮点击动作（读 `sub_45B290` 分支）+ 鼠标指针 `Cursor`（复用 adv/cursor.rs）；② `B` 禁用态/`pgcbt00`/淡入/`pgusel`；③ `Space` 对焦 + `0..5` 选 AW（选中态 + 焦点/`pgusel`）；④ 指令键 H/M/A/F/G/S/R/I/O 与 M2 真实战斗规则；⑤ 3D 剩余（行星公告板/frea/ob41/ob01/hk/小行星随机量/公转/LOD）；⑥ 相机平滑环/边界（可选后置）。
