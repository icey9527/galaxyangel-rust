# docs/224 SLG M2 真实 `oe050` 击毁二次大爆炸层（A01/A02 真实网格+motion，A03 粒子图集近似）

> **后续（Round 56，docs/226）**：A03 的“单 quad 播 16 帧、展示 ×4.0”近似（含帧 15 纯黑导致 ≈0.96s 后变黑的隐藏缺陷）已被真实 `[Emitter]/[Particle]` type0 字段驱动的固定种子静止多粒子发射器近似取代（0.125s/个、每击毁 19 个、稳态 8 并发、帧 15 纯黑跳过、quad×2.0/偏移≤150 保持 2:1、04 截图门槛 5.03s）。本文 §2/§4 中 A03 单 billboard/×4.0 的数值为历史记录，以 docs/226 为准；A01/A02、规则、音效、默认路线未变。
>
> 2026-12-21（Round 54，子代理 `impl-killfx` 实现 + 主代理复核）。目标：命中爆炸之外，在**击毁**瞬间叠加真实 `SLG_EFFECT_HIT_MiddleExplosion000`（Effects 表 id 50 → `oe050A.tbl`）的大火球，强化“击毁”的视觉冲击。仅真实 0x1002 击毁触发；默认 M1 局零变化。**真实资产，但仍非原版 CEffect 1:1**（A03 粒子发射器为近似，见 §4）。

## 1. 真实资产与表（只读 `gadat020.pak`，未解包）

- `EffectsA.tbl` row 50 = `oe050A.tbl`；`EFSm2Nm` 的 `SLG_EFFECT_HIT_MiddleExplosion000 = 50`。原版 `sub_4576A0` 在攻击/目标句柄失效（中止/击毁）分支用 `Q+356=#255` 创建该 CEffect（动机/资源链依据，不声称逐像素 1:1）。
- `oe050A.tbl` 实测三段（#1 start / #2 fade_in / #3 hold / #4 fade_out，秒）：

| 段 | mox | start | fade_in | hold | fade_out | 段总长 |
|---|---|---:|---:|---:|---:|---:|
| Effect0 | `oe050A01.mox` | 0.033 | 0.034 | 0.033 | 0.033 | 0.133s |
| Effect1 | `oe050A02.mox` | 0 | 0 | 0.167 | 0.233 | 0.400s |
| Effect2 | `oe050A03.mox` | 0.00 | 0.01 | 1.4 | 1 | 2.410s |

全表寿命 **2.41s**。A01/A02 网格层实际到 0.133/0.400s；A03 图集强可见期约首 1.0s，随后按表 alpha 淡出至 2.41s。
- **A01**：`oe050A01_0.x`（3 张交叉 quad、6 三角、半边 35、`oe051U00.bmp` 128×128）+ 真实 `oe050A01_motion_0.x`（1 AnimSet/1 Animation/Frame `oe051U`，4 keys，scale `0 → 2@32ms → 4@65ms → 4@100ms`，duration 0.100s，峰值 4，rotation 单位、translation 零，非循环）。
- **A02**：`oe050A02_0.x`（3 交叉 quad、半边 70、`oe052U00.bmp` 128×128）+ 真实 `oe050A02_motion_0.x`（13 keys，scale `0 → 2` 线性至 400ms，duration 0.400s，峰值 2）。
- **A03**：`oe050A03_0.x` / `_motion_0.x` 不存在；真实 mox 是**粒子图集**：`[Particle] Num=1`、`[Emitter] Num=1`、`[Anim_0] Num=16 Loop=0`、`[Mesh] Num=16`、`Tex=oe050U00.bmp`（256×256）。`fmt-x::mox` 新增 `MoxParticleAtlas`/`MoxParticleAtlasFrame` 严格解析实测 A03 布局（每帧 stride10 的 UV 矩形 4×4 行优先、名义 150×150、`[Anim_0]` 每帧 0.064s 共 16 帧=1.024s）。不符布局返回 None、不影响既有 mox/公告板解析。

## 2. 实现（代码 `459ba89`）

- `rules.rs`：`CombatStats` 仅可视字段 `kill_fx_at: Option<f32>`、`kill_fx_target_mu: Option<String>`；`mark_kill_fx()` 只写一次（保留首杀）。
- `scene.rs`：`step_beam_unit` 的**槽0与槽1** `killed` 分支各调用 `mark_kill_fx(&target_mu, battle_elapsed)`；新开火清空；新增 `kill_fx_states()`（要求 `beam_shots>0` 且存在真实 kill 记录；`last_code.is_some()` 后停发避免结算画面僵住火球）；`sprites()` 调 `draw_effects_with_kills`。仅测试用 `set_unit_hp_for_test`。
- `real3d.rs`：泛化 `parse_fx_stages(tbl,name)`；加载 `oe050A.tbl` 三段；A01/A02 真实网格 + 真实 motion；A03 用真实图集元数据建 **16 帧单 quad 模型 + 单相机向 billboard 近似**；新增 `KillFxState`/`FxKillFireball`/`kill_billboard_world`/`kill_plan_with_fireball`/`plan_effect_draws_with_kills`/`draw_effects_with_kills`。既有 `fx_models[0..7]` 下标不变，新增 8=`oe050A01`、9=`oe050A02`、10..25=`A03` 16 帧，共 **26** 个；`hit_plan`/beam 旧路径不变。
- 展示归一化（明确视觉近似，非原版世界尺度）：A01/A02 峰值半尺寸 200/230 世界单位（真实 motion 驱动缩放）；A03 单 quad 150×4.0=600 全宽（半尺寸 300，约命中 burst 峰值 154 的 1.95×）；宽景 `fx_view_zoom=1.70` 下绕各自锚点统一放大，不移动锚点。

## 3. 真机验收与测试

- **最终 release exe（主代理用提交后代码重建）：2026-12-21 16:44:53，9,974,272 B，SHA256 `3A9DAE3C8BF593D52893E407C7A41DD7605184421D218F2AE79E6825E7ADE514`**（代码 `459ba89`；build_release 判定新于代码 commit）。
- `m2watch`（`_tmp/slg_shots_killfx_final/m2watch`，日志 `_tmp/killfx_final_m2watch.log`）：**exit 0，PASS outcome=Some(GameOver) frames=317 shots=9**；`04_slot1_kill` 新哈希（SHA256 前16位）**`C6C97A400F8D434D`**（旧 `A77DB1E811A819D1`）；其余 01_launch `1AE919895D7B31E7`、02_slot1_request `B61802D0A32D477C`、03_slot0_hit `5484C42DEB696F10` 与 docs/223 一致。
- `m2battle`（`_tmp/slg_shots_killfx_final/m2battle`，日志 `_tmp/killfx_final_m2battle.log`）：**exit 0，PASS outcome=Some(GameOver) frames=357 shots=10**；`04_slot1_kill` 新哈希 **`F8BB1FD37F421219`**（旧 `80039AEB7A35EA30`）；01_launch `C5E6DDEA4354326F`、02_beams `C7E54872F7EC989B`、03_slot0_hit `EC09A8B9FB96C7AF`、05_aftermath `DD033A9815076432`。
- 主代理目视：m2watch 04 图右上目标原位出现**大型橙黄/白热火球**（有明显方形火球贴图块感，来自真实 `oe050U00.bmp` 图集近似），覆盖且远大于旧 `oe521A` 尖刺命中；MU201 已消失、MU101 在左；m2battle 04 图六处目标原位各一个大火球、互不粘连，HUD `AW 6/6 EF 7/13` 与顶栏/左列/底栏全部清晰压顶无遮挡。
- 测试：`fmt-x` **35 passed**（旧 33 + 新 2：真实 oe050 A01/A02 motion 曲线精确断言、A01/A02 网格 + A03 粒子图集解析）；`slg` **103 passed**（旧 100 + 新 3：槽0真实击毁记 kill_fx 一次、M1 默认零触发等）；全 bin **1649 passed / 0 failed / 10 ignored**。
- 门禁：最终 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**：beam 39/0、HUD 102/0、behavior_evidence 21、input_audit 11、hud_fade_unit 1、hud_unit 8、rat_clock_unit 1、third_direction --strict PASS；默认 0111/0121、HUD 十场景、beamtest 旧哈希全部不变。

## 4. 诚实限制

1. **A03 非 1:1**：真实 A03 是粒子系统，无静态 `.x`/motion；实现只用了真实图集 UV/尺寸/贴图/0.064s 帧序的**单相机向 billboard 近似**，未实现原版 `Emitter`/`Particle` 的粒子数量、随机旋转/速度/位移、逐粒子混合等动力学；且图集只有 4×4 粗块，放大后火球显得像素块状。
2. 展示尺度/采样为峰值归一视觉放大（A01/A02/A03 半尺寸 200/230/300 世界单位），非原版世界尺度；motion 沿用既有 nlerp（非逐位 D3DX slerp）；A01/A02 只播 A 套，B/C 未接。
3. **每舰只记首杀**：`kill_fx_at` 是单个 Option，只在首个真实 0x1002 击毁写入；极端“同一舰两槽各杀一个目标”时第二个击毁火球不会出现（正常 m2watch/m2battle 都是槽1击毁同一目标，无影响）。
4. **判定后停发**：`last_code.is_some()` 后 `kill_fx_states()` 返回空，故 `04_verdict/05_finished/m2battle 05_aftermath` 保持旧哈希。
5. 未实现爆炸音效、原版粒子发射器、A/B/C 变体选择、逐帧顶点色/混合权重。全部仍只在 debug `m2watch/m2battle` 的真实 0x1002 切片中出现；默认正式 M1 局零变化。

## 附录：同一轮只读调研——真实战斗音效（SE20/SE21）可行性结论（未实现，仅建档）

- **真实命中音 SE21 可行**：`SPAPARAM #217=SLGSE_sparts022_` → SE 符号表编号 **21** → `SLG_SE.tbl` 组 21 → `seb_0711.wav`（注意编号反直觉）；真实文件在 `D:\ga\Dat\gadat012.pak` 条目 #98（`nametable::filehash("seb_0711.wav")=0xDEC75E83`，10,842 字节未压缩 RIFF），MS ADPCM 单声道 22050 Hz、约 0.95s。现有 `fmt-audio`（MS ADPCM 解码）+ `apps/desktop/src/audio/waveout.rs`/`audio/mod.rs::play_with_stop_channel` 可直接解码播放，无需新依赖；`fmt-slg::SlgSeTable` 已能解析 `SLG_SE.tbl`，但 desktop 目前尚未接 SLG SE。
- **真实发射音 SE20 当前资源不可行**：`SPAPARAM #216=SLGSE_sparts021_` → 编号 **20** → `seb_0712.wav`（哈希 `0xDFCD8783`），在 `D:\ga\Dat` 12 个 IPF 容器及 `ga初代.zip` 原始 `gadat012.pak` 中均无此条目；原版 `CDS::OpenWave` 同样会失败静默丢音，不能称“漏接 Rust 音效”。`#230/#231` 跨表解析成 -1，不产生音效；`oe050A.tbl` 及其 mox/x 只有视觉字段无 WAV/Sound。
- 原版发声语义：`sub_457890` 发射播 `Q+340`（SE20，门控 `ctx+14276==0 && Q+0x154!=-1`）；`sub_457CA0` 命中播 `Q+344`（SE21，含击毁同一分支）；`SE` 描述 `#1=1` 近似限制同编号最多 1 活跃实例；`sub_491FD0` 入队，`sub_492EB0` 混音更新时才 `OpenWave/PlayWave`。
- 建议（后续可选）：仅为 debug `m2watch/m2battle` 接真实 SE21 命中音（新 `apps/desktop/src/audio/slg_sfx.rs` + scene 事件队列 `BeamStart/BeamHit` + debug 沙箱 drain；同 id 单实例/短去重，避免六舰齐射同时开六个 waveOut）；发射 SE20 如实静默并记 `[SLG-SFX] se20 missing seb_0712.wav → silent`。未能真机听音验证（只读调研），实现后需 `--debug play-audio seb_0711.wav --audio-secs 1` 与 m2watch/m2battle `[SLG-SFX]` 日志验证。若要求双音齐全则为**资源缺失阻塞**，不可用假音顶替。

提交链：`459ba89`（真实 oe050 击毁层）→ 台账 `…`（重钉 `459ba89`，remap 13 条 13 漂移，behavior_evidence 21 passed）→ docs/224（随后提交）；已推送 `origin/main`（以 push 结果为准）。前序：docs/223 `2daf624`（真实 motion 关键帧）。
