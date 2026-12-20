# docs/195 SLG 真实 HUD 第二版：控制台开场淡入（`pgcbase`+`pgcbt01`，`SetEffect(1,200ms)`）

> 后续：docs/197 已新增左列快捷槽低燃料警告 `pguem1`/`pguem2`（满燃料画面不变；正常路线哈希仍与本篇一致）。

> 2026-12-20。在第一版真实 HUD（docs/187 静息贴图）与焦点/按下态（docs/190）之上，接入原版构造 HUD 时的**开场淡入**。这是纯视觉动画，不改 M1 占位战斗规则，也不改 M2 UN1002 切片。仍不是完整 HUD：B 禁用态、按钮点击动作、pgusel/pguem、pgured/pgumax、pgcbt00、雷达/消息窗/UnitStatus/BossMarker/Cursor 未接。

## 1. 取证依据（docs/185 §2.1；已读回原文档）

- `sub_459480` 构造 HUD（伪 C 62476-62633）：加载 `Console` 全部 26 张，初始 `a4=1` 可见的包括 `pgcbase`、`pgcbt02..07`、`pgcpad0/1`、`pgcbt01`；**对 `pgcbase` 与 `pgcbt01` 额外调用 `SetEffect(1, 200ms)`**（docs/185 §2.1 行 47、51-52、74、178）。
- 位置/尺寸/priority（T32 头真值）：`pgcbase.t32` 206×47 @(217,433) prio32768（控制台底图）；`pgcbt01.t32` 204×7 @(218,473) prio33024（底部细条），两者当前均已在 `hud.console` 加载并参与 `build_real_hud` 排序 blit。
- `CGMan::SetEffect` / `CGTexObj::SetEffect`（docs/147 §1.5，0x62089C20/0x6208E2C0）：`elapsed=0`、`duration=max(1,ms)`、α 从 0 到基 α（`HIBYTE(obj+0x78)`）；每 tick 推进 `elapsed += min(dt_ms,17)`，`α = from + elapsed*(to-from)/duration`。
- **未确证项**：基 α 的具体数值、构造后首 tick 与渲染的精确先后。本轮不写死基 α：淡入系数乘在**当前解码贴图的源 alpha** 上（0→1），满 200ms 后与原第一版 HUD 输出逐字节一致；因此只影响开场 ~12 帧的透明度，不改变静态外观。

## 2. Rust 实现

- `scene.rs`：
  - 新增 `pub(crate) const HUD_FADE_DURATION_MS: f32 = 200.0`；`SlgScene` 新增 `hud_fade_elapsed_ms: f32`（初始 0）。
  - `SlgScene::tick(dt)` 入口、`awaiting_order` 冻结 return **之前**：若未满 200ms，`elapsed += min(dt*1000, 17ms)`（原始 dt，不乘 speed_multiplier；所以 M1 等待指令冻结期间淡入照常推进，与原版渲染时钟一致），封顶 200。
  - 新增 `pub(crate) fn hud_fade_alpha(&self) -> f32`（`elapsed/200`，钳 0..=1）。
- `render.rs`：
  - `blit_hud_tex(..., alpha_num: u32)`：`alpha_num>=255` 时 `sa = px[3]`（与旧实现完全相同）；否则 `sa = (px[3]*alpha_num + 127)/255` 再按原预乘 alpha 合成。
  - `build_real_hud` 层循环：仅当 `t.name` 以 `pgcbase` 或 `pgcbt01` 开头时 `alpha_num = round(hud_fade_alpha*255)`；其它 HUD 贴图恒 255；排序/坐标/T32 解码不变。
- 临界：淡入只依赖 tick 时钟，不依赖 hud 懒加载是否已发生（hud 加载后读取当前 alpha）；`03_mid` 等 frame≥12 的截图在满 α 后与旧基线逐字节相同。

## 3. 测试

- 新增 `modes::slg::tests::hud_console_fade_in_200ms_tracks_render_clock_even_while_waiting`（真资产 0111）：初始 `awaiting_order=true`、`hud_fade_alpha()==0.0`；2 tick(1/60) 后仍 waiting 且 α≈33.33/200=0.16667；随后用大 dt(0.5s) 走 10 次验证按原版 `min(dt_ms,17)` 截断、累计≥200ms 后 α==1.0，且仍处于等待态（淡入不解除冻结）。
- `cargo test -p desktop --bin desktop` → **1608 passed / 0 failed / 10 ignored**（44.77s）；`behavior_evidence` → 21 passed（基线 `3c7cd8b`）；`input_audit` → 11 passed；`rt-gfx` → 176+4 passed（本轮未改 rt-gfx）；方向③ exit 0。
- 自测脚本 `tools/verify/check_slg_m2_beam.py` 更新开场帧哈希后：**通过断言 31，失败 0，exit 0**。

## 4. 真机复验（最终 release exe）

- 最终 exe：**2026-12-20 18:42:09，9,666,048 B，SHA256 `5D3CD51628E508CA681E490742164BFFF651B9D1215B153B3591C37CA78A3BBF`**；`tools/build_release.ps1` 构建并确认比代码 commit `3c7cd8b` 新。
- 自测脚本三路线全部 PASS，日志/截图在 `_tmp/m2_selftest/`：
  - **beamtest**（`--max-frames 320 --expect any --cam-script beamtest`）：`PASS outcome=Some(GameOver) frames=227 shots=4`；M2 延迟命中/燃料/收尾日志不变（t=3.01s、flight=3.007s、HP 30000→16001、伤害 13999、燃料 8400）。截图：`01_waiting=69DA8DD12A3CBE30`（新，淡入初帧）、`02_after_command=218EB98CA01D6EFB`（新，α≈0.83）、`04_verdict=05_finished=B2B8FA179F1BE70B`（未变）。
  - **默认 0111**：`PASS outcome=Some(Advance) frames=857 shots=5`，无 `[M2-0x1002]` 行。截图：`01_waiting=69DA8DD12A3CBE30`（新）、`02_after_command=C9DBC1530CF58074`（新）、`03_mid=F23BD67F4A371EFD`（与旧基线一致）、`04_verdict=05_finished=5A464C40677A9D19`（未变）。
  - **0121**：`PASS outcome=Some(Result) frames=421 shots=7`；`01_waiting=77512D166699E4D8`（新）、`02_after_command=79A7A32085DDB5E2`（新）、`03_mid=7C3A0B9C97860046`、`04_verdict=0A3F0E26AA6044C4`、`result_01_resting=378EA9AF25553C8D` 均与旧基线一致。
- 目视（`read_image` 默认 0111）：
  - `01_waiting`（frame2）：底部控制台底图 `pgcbase` 几乎透明（淡入刚开始），底部细条 `pgcbt01` 亦未显；图标/手柄/时间/左上护栏/真实 3D 正常，无错位。
  - `02_after_command`（frame10，f=7）：控制台底图已接近全不透明（α≈0.83，比旧基线略暗），其余不变。
  - `03_mid` 及之后与旧基线逐字节相同（满 α）。
- 旧基线（docs/190/194 的 `01=2855866790A157BE`、`02 default=A1875598C21520CE`、`02 beam=F0C52D41506E7B03`）是**没有开场淡入**时的历史值，已被本版取代；结论：淡入只在开场帧生效，之后画面零回归。

## 5. 收口与剩余

- 提交：代码 `3c7cd8b`；台账 `36de723`（基线 `3c7cd8b`，21 passed）；docs/195 + 脚本期望值更新为后续 docs commit。
- 未接（p3f 仍 pending）：按钮点击动作、B 禁用态、pgusel/pguem、pgured/pgumax（.rat）、pgcbt00 动态显隐、雷达滑入、消息窗/文本、动态 UnitStatus/HP 条、BossMarker、整屏页、鼠标指针；3D 背景（p3d）行星/CFlare/ob41/ob01/hk/星空也仍缺（子代理 bg-research 结论：暂无可安全落地的下一项）。
