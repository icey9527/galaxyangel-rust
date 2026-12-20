# docs/198 SLG 真实 HUD 第四版：占用槽悬停光标 `pgusel`（ShortCut #7）+ `--cam-script hoverslot`

> 2026-12-20。在真实 HUD 静息/焦点 f/按下 L（docs/187/190）、控制台 200ms 淡入（docs/195）、低燃料警告 pguem1/2（docs/197）之后，新增占用槽悬停时的真实 `pgusel` 光标。纯真实 T32 贴图，不改战斗规则。

## 1. 取证依据（子代理 hud-pgusel 核对伪 C）

- `pgusel.t32`：ShortCut `#7`，真实 T32，**10×18 @(42,295)，prio 33024**（`_tmp/hud-rev/slgf32_assets.tsv`；SLGF_32 实装）。
- 占位：`sub_46E2C0`（L75930-49）置 `this[1496+4*i]` 占用；`sub_46E940`（L76239）→ **`sub_46FBC0`**（L76837-90）：命中 ID 扫 `ctx+12184+8*i` 得槽下标 i；**仅占用槽（state!=6）且 `!ctx[8856]`** 时 `Show` 并把 `pgusel` **绝对 Move 到 (42, 295+30*i)**（L76866-76），否则隐藏。
- 无独立淡入（整组切换用 `SetEffect(2,200)` / 恢复 `SetEffect(1,200)`，非单张光标动画）；prio 33024；`f` 态 33026 压上；紧邻图标右侧不遮图标。
- `ctx+8856` 在 docs/174 是冻结标志（`sub_45F5A0` 置 `ctx+8852=1, ctx+8856=1`，计时/死亡计时 `!ctx+8856` 才推进）。本实现映射为 `hud_slots_frozen()`：`last_code.is_some() || finished`（已判定 code 收尾中或已 finished）；M1「等待指令冻结」不算 `ctx+8856`，所以等待态悬停仍显示。
- 原版用悬停对象指针判断；Rust 用 `hit(icon_i)` 的矩形命中近似（与 docs/190 既有 f 态判定同一口径），并只对占用槽 `i < aw_slots` 显示。

## 2. Rust 实现

- `hud.rs`：`SlgHud` 新增 `pub pgusel: Option<HudTex>`；`load()` 从 `ShortCut #7` 读真实 `pgusel.t32`（缺失仅 warning）；`real_slgf32_first_frame_textures_load` 扩展校验 `(x,y,w,h,priority)=(42,295,10,18,33024)`、名称、无 warning。
- `scene.rs`：新增 `pub(super) fn hud_slots_frozen(&self) -> bool { self.last_code.is_some() || self.finished }`。
- `render.rs::build_real_hud`：当 `!scene.hud_slots_frozen()` 且存在 `hud.pgusel` 时，遍历占用槽 `i < min(icons.len(), aw_slots)`，若 `hit(&hud.icons[i])` 则把 `pgusel` 加入 layers，坐标 `(42, 295+30*i)`，用真实贴图 priority 33024；只画命中的第一个槽。未悬停/未占用/冻结不加入。
- 仅 debug-tools：debug/slg.rs 新增 `--cam-script hoverslot` → frame3 注入 `InputEvent::PointerMove { x: 25.0, y: 305.0 }`（落在槽 0 图标矩形 16..42,291..317 内，对应 MU100）；debug/mod.rs 用法补 `hoverslot`。正式窗口鼠标仍经 rt-gfx PointerMove 同一路径，未做 OS 级鼠标自动化。
- 台账 `behavior_evidence.rs`：新增该 PointerMove 的 `Behavior` 条目（Unverified，说明 docs/198 真机截图/像素 diff）；其余既有条目由 `tools/remap_ledger.py` 重钉到新行号。

## 3. 测试

- `cargo test -p desktop --bin desktop` → **1609 passed / 0 failed / 10 ignored**（44.80s）；HUD 真资产单测通过。
- `behavior_evidence` → **21 passed**（基线 `29589c7`，新增 1 条 + remap 35 条检查/22 条漂移；`scan_is_not_blind` 通过）。
- `input_audit` 11 passed；`rt-gfx` 176+4 passed（本轮未改 rt-gfx）；方向③ exit 0；`check_slg_m2_beam.py` → 31 通过/0 失败；`check_slg_gate.py` → 5/5 PASS（见收口）。
- 正常三路线无回归：默认 0111 截图仍 `01=69DA8DD12A3CBE30 / 02=C9DBC1530CF58074 / 03=F23BD67F4A371EFD / 04=05=5A464C40677A9D19`；beamtest PASS GameOver frames=227；0121 PASS Result frames=421。

## 4. 真机复验（最终 release exe）

- 最终 exe：**2026-12-20 19:22:05，9,675,264 B，SHA256 `781E7930E2A08EC5DB46896877D41121D94900ED3D9184BB35ADFD102DF8F92A`**；`build_release.ps1` 确认比代码 commit `29589c7` 新。
- 自测脚本 `_tmp/m2_selftest/` 三路线 31/31 PASS（正常画面不受影响）。
- **hoverslot 真机运行**：`--debug slg --payload 0x0111 --auto confirm --expect advance --cam-script hoverslot`；日志 `_tmp/slg_sandbox_hud_hoverslot.log`；截图 `_tmp/slg_shots_hud_hoverslot/`。
  - 结果 `PASS outcome=Some(Advance) phase=Done frames=857 shots=5`，exit 0。
  - 截图哈希：`01_waiting=69DA8DD12A3CBE30`（与正常相同：首张 waiting 截取时悬停脚本尚未生效）；`02_after_command=9E094A3F26C048CB`；`03_mid=BF6BB7C1F9A63F60`；`04_verdict=05_finished=AC17EEF6F6CD0FF4`。
  - **PIL 逐像素 diff（正常路线 `_tmp/m2_selftest/default/` vs hoverslot）**：
    - `01_waiting`：`None`（无差异）
    - `02_after_command`：**`(16,291,52,317)`** = 槽0 图标 26×26 (16..42,291..317) 的 f 态 + `pgusel` 10×18 (42..52,295..313) 的并集
    - `03_mid`：**`(16,291,52,317)`**（同上）
    - `04_verdict`：**`(16,291,42,317)`** = 只有 f 态图标区域，**x 最大到 42，不再含 pgusel 的 42..52** → 已判定 code 冻结后 `pgusel` 隐藏，但悬停图标 f 态仍在。
  - **目视**：`_tmp/hud_pgusel_zoom.png`（左=正常，右=hoverslot；上=03_mid，下=04_verdict；槽0区域 4× 放大）已 `read_image`：上排右侧显示真实白蓝色放大/高亮 f 态图标 + 右侧真实 `pgusel`（向左的三角/箭头光标）；下排右侧仅剩 f 态图标，光标已消失；位置紧邻槽 0 图标，不遮图标，无自绘/缩放。

## 5. 收口与剩余

- 提交：代码 `29589c7`；台账/文档提交见 `git log`（docs/198 + behavior_evidence）。本轮新增 `docs/199` 记录子代理 slot1-deep 的 0x1002 槽 1 完整链取证（本轮未实现）。
- HUD 已接：静息 10 张控制台/时间/图标、焦点 f/按下 L、控制台淡入、pguem1/2、pgusel。未接：`pgured/pgumax`（50 帧 .rat）、`pgcbt00` 点击折叠态、B 禁用态（相机/任务条件）、按钮点击动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor。
- 其它：M2（p3g active）槽1 取证见 docs/199（下一步可实现）、SP 回充/0x1001 等卡点见 docs/196；3D 背景（p3d）见 docs/186 与 Round 13 结论。
