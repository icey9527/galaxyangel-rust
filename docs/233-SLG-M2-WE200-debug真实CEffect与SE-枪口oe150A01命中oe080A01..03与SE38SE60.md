# docs/233 SLG M2 WE200 debug 实弹子集：真实枪口/命中 CEffect + 开火/命中 SE

> 2026-12-21（Round 61，子代理 `impl-we200fx`；未 commit/push，HEAD 仍 `a2bea4b`）。
> 本文接 docs/232（WE200 debug 实弹子集：发弹→结构体弹体→包围球近似命中→4751E0 扣血 315）。docs/232 的
> 结尾写着“无 CEffect/音效/回 SP”。本轮**只补 WE200 真实枪口 CEffect、命中 CEffect、开火 SE、命中 SE**
> （仅 `--debug slg --cam-script m2approach` 的 WE200 FIRE/HIT 触发；**不动** 0x1002 的 oe130/oe521/oe050/SE20/SE21，
> **不动**规则/伤害/燃料/时序）。仍然**不是 1:1**：弹体碰撞仍是包围球近似、命中粒子段是单 billboard 展示近似、
> SE 只按符号表→`SLG_SE.tbl`→wav 做真实文件播放（不做原版时序），未做受击表现/回 SP。
> 默认局（0111，无 cam-script）5 张截图哈希与旧基线**逐字节一致**。

## 1. 结论（最终 exe 真机）

命令（`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=D:\ga_remake\_tmp\slg_shots_we200fx\m2approach`）：

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2approach --max-frames 3500
```

日志：`_tmp/_slg_we200fx_m2approach.log`；截图目录：`_tmp\slg_shots_we200fx\m2approach\`。

| 项 | 实测 |
|---|---|
| 结局 | `PASS outcome=Some(GameOver) phase=Done frames=2479 shots=15`（code=7；`frame=2478 SlgScene outcome=GameOver`） |
| 规则记账（与 docs/232 一致，未变） | 候选 167 / would_fire **51** → `shots_spawned=51`、`hits=51`（hpApplied=51）、总伤害 **16065**（315/发）；击杀仍 `0x1002` f=2343；燃料账本未变 |
| 枪口 CEffect spawn | **51**（每次 FIRE 成功 1 个 `oe150A01` 实例）；日志 `[SLG-WE200-FX] ... FIRE shot=` 51 条 |
| 命中 CEffect spawn | **51**（每次 HIT 1 个 `oe080A01..03` 实例）；日志 `[SLG-WE200-FX] ... HIT shot=` 51 条 |
| CEffect 实际 mesh 提交 | `[SLG-WE200-FX] draw N → M` 变化日志 251 条；峰值同帧 2 个枪口/命中层部分，过期后归 0；收局时 `muzzle_active=0 hit_active=0` |
| 开火 SE（`SLGSE_fire04_`→SE38→`seb_0504.wav`） | 事件 51 次 → 实例池：started **13** / dedupe(45ms) **12** / busy(#1=2) **26**（13+12+26=51）；13 次 `waveOut` 全部 ok（7840 frames / 0.356s / 22050Hz） |
| 命中 SE（`SLGSE_hit05_`→SE60→`seb_0605.wav`） | 事件 51 次 → started **5** / dedupe **3** / busy **43**（5+3+43=51）；5 次 `waveOut` 全部 ok（20575 frames / 0.933s / 22050Hz） |
| 新增截图 09 | `09_we200_fire`：首次 FIRE f=1579 → 截于 **f=1583**（+4 tick≈0.0667s；真实 motion scale≈0.3 峰值、表 alpha≈1.0 的 0.100s 寿命内最亮帧）；图：红白舰体右侧、炮口黄色爆闪 + 长条火焰尾（真实 `oe150A01.mox` + `oe150U00.bmp`）|
| 新增截图 10 | `10_we200_hit`：首次 HIT f=1678 → 截于 **f=1680**（+2 tick≈0.033s）；图：目标处黄白/橙大火球（真实 `oe080A01.mox` + `oe070U00.bmp` 为主，A02 刚 fade_in）|
| 截图总数 | **15**（5 默认 + 10 m2approach）；旧 8 张的时点/文件名/内容逻辑未动（见 §6 差异说明）|

`[slg-sandbox] m2approach 时点 09_we200_fire：ticks=1583 ... we200_fx(muzzle_spawns=1,hit_spawns=0,muzzle_active=1,hit_active=0,first_fire=Some(1579),first_hit=None)`；
`10_we200_hit：ticks=1680 ... we200_fx(muzzle_spawns=11,hit_spawns=1,muzzle_active=0,hit_active=1,first_fire=Some(1579),first_hit=Some(1678))`。

近景机位（**只在 09/10 的 `DELAY..=DELAY+2` 三个 tick 生效**，仅 debug；标准过肩/追尾取景在 tick 前段已设好，下一 tick 自动恢复）：
- 09：`eye=(-8663.53,581.77,3682.85) look=muzzlePos=(-8763.233,593.550,3611.557) dist=123.14`（`back=25, side=120, lift=-12`，从侧下方对暗空；贴舰 47/68 时火焰被舰体挡住，已实测调参）；
- 10：`eye=(-11109.62,604.95,5869.34) look=hitPos=(-11186.470,564.603,5844.975) dist=90.16`（`back=40, side=70, lift=40`）。

**为什么 09/10 需要近景机位**：WE200 用**真实资产尺度**（不做展示归一）：枪口局部几何 ±19.445 / z −9.5..45，motion scale 峰值 0.3 → 世界尺度峰值 ±13.5；命中 A01/A02 局部 ±8，motion scale 峰值 1.0 / 2.0 → 世界 8 / 16。m2approach 过肩机位（距 MU101 约 240、距命中点约 3000+）下只有几个像素：旧 8 图里只有 `05_mid_spare` / `06_state2`（WE200 开火窗口内）能多画到极小的真实尺度 FX，其它旧图语义不变。**不放大资产冒充**，而是只给新图用近景机位；默认局/旧路线相机完全不变。

## 2. 真实资产映射（只读 `D:\ga\Dat` 解码副本；不 unpack/repack）

### 2.1 CEffect（EFSm2Nm → EffectsA → oe 表 → mox）

| 事件 | 符号 | EFSm2Nm `[EFFECT_Symbol2Number]` | EffectsA.tbl `[Effects]` | 表 / 段 |
|---|---|---|---|---|
| 枪口（WE #50） | `SLG_EFFECT_MUZZLE_SmallShell000` | **150** | `#150` → `oe150A.tbl` | Effect0 `oe150A01.mox` |
| 命中（WE #52） | `SLG_EFFECT_HIT_SmallShell000` | **80** | `#80` → `oe080A.tbl` | Effect0 `oe080A01.mox`、Effect1 `oe080A02.mox`、Effect2 `oe080A03.mox`（粒子） |

`EFSm2Nm.tbl` = gadat020 #318（18720 B）；`EffectsA.tbl` 由 `fmt_tbl::Iidx::get_by_id_str("Effects", id)` 按 ordinal 取表名；`oe150A.tbl` = gadat020 #544、`oe080A.tbl` = #614。

**枪口 `oe150A.tbl`**（1 段）：`#0=oe150A01.mox`、start 0 / fade_in 0.066 / hold 0.001 / fade_out 0.033 → **total 0.100s**。
- `oe150A01.mox`（gadat020 #2290）：Mesh `oe150A01_0.x`（**42 顶点 / 14 三角 / 1 part**，局部 min [−19.445,−19.445,−9.5] max [19.445,19.445,45]），Tex `oe150U00.bmp`（256×256），Frame `oe150U`；Motion `oe150A01_motion_0.x` **0.100s**，scale 0→0.1625@.032→**0.3**@.065→0.3@.1（rotation/translation 恒等），target frame `oe150U`。
- 实现：`base_scale = 1.0`（真实尺度），世界矩阵 = 定向矩阵（局部 +Z → `E+120 fireDir`，局部 +Y → `E+124 muzzle_up` 正交化，+X = Y×Z）平移 `E+116 muzzlePos`；`motion_t = Some(max(0, age − start))` 秒采样真实 motion；alpha = 表 `alpha_at(age)`；tint = 1.0 × alpha；加法混合、无光照。

**命中 `oe080A.tbl`**（3 段）：

| 段 | mox | 表时序 (start/fade_in/hold/fade_out) | total | 模型 |
|---|---|---|---|---|
| Effect0 | `oe080A01.mox` | 0 / 0 / 0.1 / 0.1 | 0.200s | 网格 `oe080A01_0.x`（18 顶点/6 三角/3 交叉 quad，局部 ±8），Tex `oe070U00.bmp`（128²），Frame `oe080U`，Motion `oe080A01_motion_0.x` 0.200s，scale 0→**1.0**（0.333 steps） |
| Effect1 | `oe080A02.mox` | 0.1 / 0.1 / 0.01 / 0.1 | 0.310s | 网格 `oe080A02_0.x`（18 顶点/6 三角，局部 ±8），Tex `oe071U00.bmp`（128²），Frame `oe081U`，Motion `oe080A02_motion_0.x` 0.333s，scale 0.5→**2.0** 线性 |
| Effect2 | `oe080A03.mox` | 0 / 0.01 / 0.1 / 1.0 | **1.110s** | **粒子 mox**（无 `.x` 网格）：`[Mesh] Tex=oe900U00.bmp`（64² 图集）、`[Mesh] #0..#5 = 0,0,0.25,0.25,2,2`；`[Particle] Num=1 type0`：fade_in 0 / hold 0.9 / fade_out 0.1 / hold_jitter 0…、speed_base 100、spin_base −9；`[Emitter] Num=1 type0`：interval 0.001、radius_base 1、translation_jitter (0,0,−100)、secondary_length_random 200、euler 360/360、local_space 0；`[Anim_0] Num=1 duration 0`

命中表总寿命 = max(0.200, 0.310, 1.110) = **1.110s**。命中锚点 = 弹体线段-球真实命中点 `We200Hit.hit_pos`，方向 = 弹体方向 `We200Hit.dir`，up = 与 dir 不平行时取世界 Y（否则 Z）。tint = 0.95 × 表 alpha；`motion_t = Some(max(0, age − start))`；A01/A02 物理尺度 `base_scale = 1.0`（真实尺度）。

**A03 粒子段 = 单 billboard 展示近似（非原版发射器，明确标注）**
- 为什么：`oe080A03.mox` 是粒子 mox（`Anim_0` duration=0 → 现有 fmt-x 严格解析 `particle_atlas` 为 None）；本轮**不修改** fmt-x 严格解析器，而在 real3d 里用 `fmt_tbl::Iidx` 直接读真实字段构建近似。
- 做了什么：真实 `[Mesh] Tex` → 解码 `oe900U00.bmp`（64²，top row 4 彩色 blob、第二行第一格蓝 blob）；真实唯一帧 UV **[0,0,0.25,0.25]**（左上 1/4 格）、名义 quad 尺寸 **[2,2]**（局部 ±1）→ 建 1 个 4 顶点/2 三角 quad（`fx_models[29]`），加法混合、无光照；按相机 forward（`kill_billboard_world`）画 1 个相机朝向 billboard，锚点 = 命中点。
- 外层 alpha = 真实 `oe080A.tbl` Effect2 `alpha_at(age)`；内层 alpha = 真实 `[Particle]` 时序（fade_in 0 / hold 0.9 / fade_out 0.1 → 1.0s）；tint = 1.0 × outer × inner；**半尺寸从 6 线性长到 22 世界单位（展示放大，非原版世界尺度）**，按 age/1.110 比例。
- **没做**：原版 `[Emitter]` 每 0.001s 发射、二次向量/速度（speed_base 100、spin −9）、球半径/随机欧拉角/随机长度、逐粒子独立年龄与自旋、`Anim` 播放。因此内层寿命 1.0s < 外层表寿命 1.110s：单 billboard 近似在 age≥1.0s 已不可见（原版靠后续发射的新粒子撑到外层寿命）。**层 2 是近似，命中主体可见层是真实网格+motion 的 A01/A02**。

### 2.2 SE（`...` → SLG_SE.tbl → wav）

| 事件 | 符号 | 编码表 `SE_Symbol2Number` | SLG_SE.tbl `#id` | 文件 | `SLG_SE.tbl` `#1`（最大实例数） | 解码 |
|---|---|---|---|---|---|---|
| 开火 | `SLGSE_fire04_` | **38** | `#380 = 'seb_0504.wav'` | gadat012.pak #90，4186 B RIFF | **2** | MS ADPCM(tag 2) / 1ch / 22050 Hz / **7840 samples = 0.356s**；hash `0xDE64CF6B` |
| 命中 | `SLGSE_hit05_` | **60** | `#600 = 'seb_0605.wav'` | gadat012.pak #119，10842 B | **2** | MS ADPCM / 1ch / 22050 Hz / **20575 samples = 0.933s**；hash `0xE090EAFC` |

- 真实表路径：`SESm2Nm.tbl`（gadat002 #33）`[SE_Symbol2Number]` 符号→编号；`SLG_SE.tbl`（gadat002 #370，`SoundElements` 518 条，64 组 × 10 stride）→ 组名/字段（fire `2,90,180,-600,1200,1700,0.116`；hit `2,360,360,0,1000,1500,0.3`）；`#1` 两音都=2 → 实例池容量 2。
- 播放：每次 SE 事件单独调 `play_we200_fire()/play_we200_hit()`；独立 `We200Voice` 池（fire/hit 各一个），每槽一个 `waveOut` 线程（命名 `slg-we200-fire` / `slg-we200-hit`）；**45ms 短去重 + 活跃槽满 busy**（`#1=2` 语义近似，非原版完整发声调度）；音量为既有 `AudioChannel::Se` 静音检查；资源缺失/解码失败/后端失败只 warning 一次、计数、绝不 panic/不阻塞游戏。
- 与既有 SE21（`seb_0711.wav`）代码共用 `HitSink/WaveOutSink/HitSound/decode_hit_wav`，但**状态完全独立**（不同 instance、不同池/计数/日志前缀 `[SLG-WE200-SFX]`）；SE20/SE21 行为不变。

## 3. 改动（仅 7 个既有文件 + 本 doc；未 commit/push）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/real3d.rs` | WE200 CEffect 资产链解析/加载（`fx_effect_id_from_symbol`、`fx_effect_table_from_effects_a`、`load_we200_hit_atlas_approx`、`load_we200_fx`）；`fx_models` 追加 4 个（26=`oe150A01`、27=`oe080A01`、28=`oe080A02`、29=`oe080A03` 单 quad 近似；既有 0..25 下标不变、旧 info “其中 10 个绑定真实 *_motion_0.x” 仍准确）；字段 `fx_we200_muzzle/fx_we200_hits/fx_we200_hit_atlas/fx_we200_draws_last`；纯函数 `fx_model_oriented_at`、`we200_muzzle_plan`、`we200_hit_plan`；`plan_effect_draws_full` + `plan_we200_draws`（旧 `plan_effect_draws[_with_kills]` 保留并传空 WE200 输入）；`draw_effects_with_we200`（`draw_effects[_with_kills]` 保留为空输入委托）；`debug_frame_m2approach_fx_closeup`（仅 debug）。 |
| `apps/desktop/src/modes/slg/scene.rs` | `SlgSfxEvent::{We200Fire,We200Hit}`；`M2ApproachWeapon.fx: We200FxRuntime`（记录实例/首事件/计数/按实时寿命 prune；仅 debug）；FIRE 成功块 → `record_muzzle` + `push_sfx_event(We200Fire)` + `[SLG-WE200-FX] ... FIRE` 日志；HIT 循环 → `record_hit` + `push_sfx_event(We200Hit)` + `[SLG-WE200-FX] ... HIT` 日志；`we200_fx_states()`（仅 debug 取运行态、按真实表寿命过滤、已判定后不画；release 恒空）；`sprites` 调 `draw_effects_with_we200`，`fx_we200_draws_seen` 日志 `[SLG-WE200-FX] draw a → b`；首次 FIRE/HIT 后短窗口调用近景机位（常量 `M2APPROACH_WE200_FIRE_SHOT_DELAY=4`、`M2APPROACH_WE200_HIT_SHOT_DELAY=2`、`WE200_MUZZLE_CLOSEUP=(25,120,-12)`、`WE200_HIT_CLOSEUP=(40,70,40)`）；`M2ApproachSnapshot` 增 6 字段（muzzle/hit spawns、active、first_fire/hit_frame）；banner/setup/FIRE/HIT/summary 文案更正（不再说“无 CEffect/SE”）。 |
| `apps/desktop/src/modes/slg/mod.rs` | re-export 两个 `M2APPROACH_WE200_*_SHOT_DELAY`（`pub(crate)`，cfg debug-tools）。 |
| `apps/desktop/src/modes/debug/slg.rs` | `M2ApproachShot::{We200Fire,We200Hit}`（index 8/9、`09_we200_fire`/`10_we200_hit`、`COUNT=10`、`ALL` 末尾）；`m2approach_due` 用真实 `first_fire_frame/first_hit_frame` + debug delay；时点日志增 `we200_fx(...)`；`SfxTickPlan.{we200_fire,we200_hit}`；`plan_sfx_tick` 计数；`drain_sfx_events` 日志+调用 `play_we200_fire()/play_we200_hit()`。 |
| `apps/desktop/src/audio/slg_sfx.rs` | SE 符号表解析：`SlgSeMapping` + `resolve_se_by_symbol`；`We200SeKind`/`We200Voice`（独立实例池 #1=2、45ms dedupe、计数 requested/started/deduped/skipped_busy/skipped_unavailable/skipped_muted、日志 `[SLG-WE200-SFX]`）；`SlgSfx.load()` 载入 SE38/SE60 真 wav 并解码；`play_we200_fire/hit()`、计数/文件名/音id 查询 API；`stop()` 一并回收；6 个新单测。 |
| `apps/desktop/src/modes/slg/render.rs` | m2approach 调试 HUD 两行文案：去掉“无CEffect/非CShot”旧说法 → “CEffect+SE真实（docs/233）”“CEffect：oe150A01/oe080A01..03（A03单billboard近似）；SE=SE38/SE60；光束=0x1002”（两行实测像素宽 596/624 ≤ 632 不截断）。仅 debug overlay。 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | `m2approach_we200_real_ballistics_...` 增断言：FX spawn 计数 == FIRE/HIT 数、first_hit>first_fire、收局 active=0；summary 关键字由旧“未做开火/命中CEffect/SE、回SP”改为新诚实文案；旧断言保留。 |

**不变**：`mix`/默认局/0x1002 bridge/SE20/SE21/伤害/燃料/冷却/弹道/`CShot` 相关逻辑零改动；fmt-x / fmt-slg 源码零改动（不改严格粒子解析器）。release（`--no-default-features`）编译通过，非 debug 构建 `we200_fx_states()` 恒空 → 零额外绘制。

## 4. 真机日志摘要（`_tmp/_slg_we200fx_m2approach.log`，1092 行）

- `[SLG-WE200-SFX] SLGSE_fire04_ → SE#38 → SLG_SE.tbl #38 → seb_0504.wav（#1=2，字段=[2, 90, 180, -600]）`；`... SLGSE_hit05_ → SE#60 → SLG_SE.tbl #60 → seb_0605.wav（#1=2，字段=[2, 360, 360, 0]）`
- 解码：`se38 fire04 decoded → hash=0xDE64CF6B, 4186 B RIFF, MS ADPCM (tag=2), 1 ch, 22050 Hz, 7840 samples, 0.356 s`；`se60 hit05 decoded → hash=0xE090EAFC, 10842 B RIFF, MS ADPCM (tag=2), 1 ch, 22050 Hz, 20575 samples, 0.933 s`
- 播放：`fire04 play → seb_0504.wav ok: waveOut open=0 prepare_ok=4 write_ok=4 write_fail=0 buffers=4 frames=7840 bytes=15680 unprepare_ok=4 reset=0 close=0（0.356s @ 22050 Hz）`（13 次全部同型）；`hit05 play → seb_0605.wav ok: ... write_ok=11 ... frames=20575 bytes=41150 ...（0.933s @ 22050 Hz）`（5 次）
- 实例池：`fire04 attempt #1 → started slot=0/2`、`#2 → started slot=1/2`、`#3 → skip=dedupe(45ms, active=2)`、`#4 → skip=busy(active=2/2；SE#38 #1=2 活跃实例上限)`…；合计 started 13 / dedupe 12 / busy 26；hit05 started 5 / dedupe 3 / busy 43
- `[SLG-WE200-FX] t=26.19s f=1579 FIRE shot=0 barrel=1｜枪口 CEffect=SLG_EFFECT_MUZZLE_SmallShell000（EFSm2Nm #150 → EffectsA #150=oe150A.tbl → Effect0 oe150A01.mox ...）｜锚点 muzzlePos=(-8763.233,593.550,3611.557) ... dir=(-0.735,-0.009,0.678) / up=(0.000,1.000,0.000)`
- `[SLG-WE200-FX] ... HIT shot=...｜命中 CEffect=SLG_EFFECT_HIT_SmallShell000（EFSm2Nm #80 → EffectsA #80=oe080A.tbl → Effect0 oe080A01.mox ... / Effect1 oe080A02.mox ... / Effect2 oe080A03.mox 粒子→真实图集单 billboard 展示近似，表总寿命 1.110s）｜锚点 hitPos=(...) dir=(...)`
- `[SLG-WE200-FX] draw 0 → 1（battle_elapsed=26.208s；... 各部分计 1 draw）` … `draw 1 → 2`（枪口+命中同帧）… `draw 1 → 0`（0.100s/1.110s 过期）；共 251 条变化
- `[SLG-WE200-FX] t=26.26s f=1583 debug 新图 09_we200_fire 特效近景机位 ... dist=123.14`；`t=27.87s f=1680 debug 新图 10_we200_hit ... dist=90.16`
- `真实 3D 已接 …` info 追加 `docs/233 WE200 普通机关炮 CEffect（仅 WE200 FIRE/HIT 触发，与 0x1002 的 oe130/oe521 完全独立；非 1:1：命中弹体碰撞为包围球近似、粒子段为单 billboard 展示近似）：枪口 SLG_EFFECT_MUZZLE_SmallShell000→EFSm2Nm #150→EffectsA.tbl #150=oe150A.tbl→1 段[oe150A01.mox（fx_models[26]：局部 ext=45.00、motion peak=Some(0.3)、真实尺度 base_scale=1.0、42 顶点/14 三角）；… total=0.100s]…；命中 SLG_EFFECT_HIT_SmallShell000→EFSm2Nm #80→EffectsA.tbl #80=oe080A.tbl→3 段[oe080A01.mox（fx_models[27]：ext=8.00、motion peak=Some(1.0)、18 顶点/6 三角）…`
- 无 WE200 相关 warning；`write_fail=0`；`[SLG-WE200-SUMMARY]` 尾部：`muzzle=真实 oe150A01（0.100s）spawns=51 当前在寿命内=0，hit=真实 oe080A01/02+A03近似（1.110s）spawns=51 当前在寿命内=0，首次 FIRE f=Some(1579) / HIT f=Some(1678)；未做回SP、受击表现`

## 5. 单测

| 范围 | 结果 |
|---|---|
| `cargo test --offline -p desktop --bin desktop audio::slg_sfx` | 12 passed（含 6 个新 WE200 测试：符号→id 38/60+真 wav 名；真 wav 用 fmt audio block reader 解码 7840/20575 samples；池 `#1=2` 上限+45ms dedupe+线程回收+无真实声卡 FakeSink；缺音静默降级；SE21 不受影响） |
| `cargo test --offline -p desktop --bin desktop we200_` | 10 passed（real3d 新增 5 个：符号→id→表→模型链；真实表时序/模型/motion/贴图/atlas 近似字段；枪口 plan 的 fade/朝向/motion 时钟/过期；命中 plan 3 段时序/定向/atlas 半尺寸/内层寿命/过期；空输入不改旧 plan + 只追加 WE200 层） |
| `cargo test --offline -p desktop --bin desktop`（全量） | **1725 passed; 0 failed; 10 ignored**（52.5s）— 含既有 0x1002/oe050/SE21/m2approach/m2battle 全部回归 |
| `cargo test --offline -p desktop --bin desktop m2approach` | 6 passed（含 `..._we200_real_ballistics_...`：51 FIRE→51 muzzle spawn、51 HIT→51 hit spawn、first_hit>first_fire、收局 active=0、summary 新文案） |
| `cargo check -p desktop --offline --no-default-features` | 通过（无 error） |

## 6. 截图哈希（最终 exe，640×480，均 1,229,438 B；`_tmp\slg_shots_we200fx\m2approach\`）

| 文件 | SHA256 |
|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA54AD18CF94FED50B453199A23D38CC471277E1E6B38F6CB4` |
| `slg_0111_02_after_command.png` | `F967A7A4D67370728F8BAEC32D07EB65D9134941BA71DEFE47873CA7846AAB15` |
| `slg_0111_03_mid.png` | `38E45F02671A4F7A4E948031762871B85D25CCD5B08FF26238C7089DE415599A` |
| `slg_0111_04_verdict.png` | `79EF1A6F4B0DD03E16CE727A97E3182E15A7898C43FE0322341BB13062C8AB82` |
| `slg_0111_05_finished.png` | `4AF00F60D97E99EF268AA4E56FF95D100A236B978236C6461EC2480AB8C2C018` |
| `slg_0111_m2approach_01_start.png` | `09A2EADC12BF07A4BA07A87E8CEB76806A6881DB396279F94820226C194A3F82` |
| `slg_0111_m2approach_02_approach_mid.png` | `F2117FD855F9FA170ADF0A7EBB3B758306C63422762D95B5F805B48C53F59DBB` |
| `slg_0111_m2approach_03_near_far.png` | `5731E523F8CF92FCFD9EFACDAF20B624E521167A901BB3CC580290FC594B1661` |
| `slg_0111_m2approach_04_state1.png` | `B95BC2974448E85C22BDC1A40A2AAAB24237A76296EB304EDCC12BE387223449` |
| `slg_0111_m2approach_05_mid_spare.png` | `9259248C9A69BBFA7F956CE88D6082ED6D9641F91706FCD6AB03A3834A217A86` |
| `slg_0111_m2approach_06_state2.png` | `B5DAE27A21B3AB71C13CF7EEF0BBD2582DB50865744269A965E848BE303A8906` |
| `slg_0111_m2approach_07_bridge_beam.png` | `40C2FBA1AE65DE151AA03DFF9A77285C709C9EED5EE40FB26614251C9DFD53AD` |
| `slg_0111_m2approach_08_target_killed.png` | `1152A018BB27D0BF475A10B983E710666C5F79E2A7C4B616ABF992980779F72B` |
| `slg_0111_m2approach_09_we200_fire.png` | `32C4D43419F994F4D528F9138391AE6AB44DDFAA81E492C11695444FEF713FBC` |
| `slg_0111_m2approach_10_we200_hit.png` | `91162D8BFB77C137713A41C320145B179835C5318A7751810D5083203D0EEEB3` |

- 09/10 已用图像工具实际目视检查：09 = 暗空 + 红白舰体（右侧）+ 从炮口向左喷出的**黄色爆闪+长条火焰**；10 = 暗空 + 行星边缘 + 目标命中点的**黄白/橙火球**（像素风来自真实低分辨率贴图最近邻采样，非白块/非占位）。
- **旧 8 图差异说明**（对比 docs/232 基线 `_tmp\slg_shots_we200ballistics_final\m2approach\`）：时点/文件名/取景逻辑完全未改；最终构建把 m2approach 调试 HUD 两行过时文案“（非CShot/无CEffect）…”更正为 docs/233 的真实说明，因此含该 overlay 的旧图出现**文字区域像素差**；另 `05_mid_spare`、`06_state2` 处于 WE200 开火窗口内，现多画了过肩机位下真实尺度（很小）的 WE200 CEffect（第一版调参时 01–04/07/08 与旧基线逐字节同，05/06 已 DIFF，可作佐证）。无 FX 时段的场景像素不变。
- **默认 0111 回归（无 cam-script，`_tmp\slg_shots_we200fx\default0111\`）**：`PASS outcome=Some(Advance) phase=Done frames=857 shots=5`；5 张全部与基线 `_tmp\slg_shots_we200ballistics_final_base\` **逐字节 SAME**：`E66A19EB…`（01）、`458F308A…`（02）、`3BA4AE06…`（03）、`8142111D…`（04）、`37434A59…`（05）。日志 `_tmp/_slg_we200fx_default0111.log` 无 `[SLG-WE200-FX]`/`[SLG-WE200-SFX]` 行（默认局不产生 WE200 FX/SE）。

`target/release/desktop.exe`（最终）：mtime **2026-12-21 23:22:16**（本地；UTC+9），size **10,314,240 B**，SHA256 **`2C6A48EFC280B08F801F11DE3DB12330CA5F0E4C3DD1489A90A92978887252CE`**。构建 `cargo build --release -p desktop --offline`（desktop 默认 feature 含 debug-tools）。

## 7. 限制 / 未做 / 失败点

1. **不是 1:1**：① 弹体碰撞仍是 docs/232 的线段-目标真实模型包围球近似（`We200Hit.hit_pos` = 线段-球命中点），非原版 CShot 几何/网格三角形相交；② 命中 A03 粒子段只是真实图集单帧单 billboard 展示近似（无原版发射器/多粒子/随机/自旋/逐粒子寿命；尺寸 6→22 为展示放大）；③ SE 仅真实文件解码+`waveOut` 播放，池/45ms 去重/`#1=2` busy 是近似调度，**非**原版逐 tick 发声状态机（真实原始时序未取证）；④ 未做受击表现/回 SP/奖励结算/debug 以外触发（默认局/M 模式不产生 WE200 FX/SE）。
2. **命中 A02 motion 时长 0.333s > 段寿命 0.310s**：采样器自然夹末帧（与既有 0x1002 oe521 motion 同型）；A02 的 `oe080A02_0.x` 局部 ±8 是 `load_static_x_animated` 忽略占位 Frame 缩放的真实局部几何，真实显示由 motion scale 0.5→2.0 表达。
3. **09/10 的近景机位是 debug 展示手段**：只在首次 FIRE 后 4 tick、首次 HIT 后 2 tick 的 3-tick 窗口覆盖相机；不放大资产。因此这两张图不是原版过肩视角；原版视角下（以及 `05_mid_spare`/`06_state2` 里）WE200 FX 只有几个像素，这是**真实尺度**的结果，不是没画（日志 draw 计数可证）。
4. 旧 8 图因 HUD 文案更正出现文字区域像素差（见 §6）；如必须与旧哈希逐字节一致，则只能保留“无CEffect”这样不真实的话术，本轮选择更正。
5. 首次 FIRE 后 4 tick 截 09（0.0667s）而不是 1–2 tick：实测 2 tick（0.033s，alpha 0.5、motion scale 0.17）时火焰太小且贴舰被挡；4 tick 是 0.100s 寿命内 motion scale 峰值 0.3 + alpha≈1.0 的最亮最大帧（仍严格在寿命内）。10 保持 +2 tick（0.033s）已清晰。
6. 真实机位音效是否被听到无法由程序验证：程序只能验证 `waveOut` open/prepare/write 全 ok（13+5 次）与实例池/日志；未接真实扬声器录音。
7. 资源证据来自只读 `D:\ga\Dat` 解码副本（`_tmp/we200fx_probe/`，probe 脚本仅临时，已清理 fmt-x 临时 examples）；未改资产包。
