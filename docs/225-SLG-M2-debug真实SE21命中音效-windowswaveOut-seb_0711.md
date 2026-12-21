# docs/225 SLG M2 debug 真实命中音效 SE21（Windows waveOut，`seb_0711.wav`）

> 2026-12-21（Round 55，子代理 `impl-slg-sfx` 实现 + 主代理复核；只读调研 recon-sfx 见 docs/224 附录）。目标：为仅 debug-tools 的真实 0x1002 `m2watch`/`m2battle` 切片接入**真实命中音 SE21**；真实发射音 SE20 的文件在当前所有原始资源中缺失，保持静默不伪造。**未做人耳听音验证**：日志证明音频设备打开成功、真实数据写入成功，不能声称“我听到了”。

## 1. 真实资源与语义

- `SPAPARAM #217=SLGSE_sparts022_` → SE 符号编号 **21** → `SLG_SE.tbl` 组 21 → `seb_0711.wav`（`#1=1`，同编号活跃实例上限 1）；`nametable::filehash = 0xDEC75E83`。文件在 `D:\ga\Dat\gadat012.pak` 条目 #98，10,842 B 原始 RIFF，MS ADPCM (tag=2) 单声道 22050 Hz，20940 samples = 0.950s，样本非全零。现有 `fmt-audio` 解码 + `apps/desktop/src/audio/waveout.rs` waveOut 后端可用，无需新依赖。
- `SPAPARAM #216=SLGSE_sparts021_`（原始 dump 里 #216 对应 `SLGSE_sparts021_`？按 recon-sfx 实测表为编号 **20** → `seb_0712.wav`，hash `0xDFCD8783`），在 `D:\ga\Dat` 的 12 个 IPF 容器以及原始 zip 的 `gadat012.pak` 中均无此条目；原版 `CDS::OpenWave` 同样会失败静默丢音，**不能归咎于 Rust 漏接，也不能伪造发射音**。`#230/#231` 跨表解析为 -1 不产生音效；`oe050A.tbl`/mox/x 无任何 WAV 引用。
- 原版调用点：`sub_457890` 发射播 `Q+340`（SE20，门控 `ctx+14276==0 && Q+0x154!=-1`）；`sub_457CA0` 命中播 `Q+344`（SE21，含击毁同一分支）；`#1=1` 语义近似限制同编号一个活跃实例；`sub_491FD0` 入队、`sub_492EB0` 混音时才 OpenWave/PlayWave。

## 2. 实现（代码 `c8b5808`）

- `scene.rs`：新增纯数据 `SlgSfxEvent { BeamStart, BeamHit }`，`SlgScene.sfx_events: VecDeque`（仅 debug-tools，上限 64），`drain_sfx_events()` 一次取空；非 debug-tools 构建编译为空操作。仅在 `step_beam_unit` 的真实 0x1002 四处入队：槽0开火→`BeamStart`；槽1请求/启动（`elapsed > fire_window` 且写 `beam_slot1_requested` 后）→`BeamStart`；槽0命中（`if killed` 前）→`BeamHit`；槽1命中（`if killed` 前）→`BeamHit`。M1 占位路径不入队。
- 新增 `apps/desktop/src/audio/slg_sfx.rs`（`audio/mod.rs` 加 `#[cfg(feature="debug-tools")] pub mod slg_sfx;`）：
  - `SlgSfx::open()` 只读 `Library::open_default()`，先读 `SLG_SE.tbl` 组 21 → `seb_0711.wav`（并核对组 20 名为 `seb_0712.wav`；表失败才回退常量名），`read_small` 取 10,842 B 原始 RIFF 字节，用 `fmt_audio::riff::parse` + `BlockReader::next_chunk` 解码缓存 mono i16（约 42 KiB）。不解包/不回封/不落盘。
  - `play_hit()`：后台线程（不阻塞主线程）用缓存样本经 `waveout::WaveOut::open(22050)`、`meter::MeteredSink`、`player::run_for_channel(..., Some(AudioChannel::Se))` 播放，不循环、无淡入、100ms 淡出，关闭时打印 `waveOut open/prepare_ok/write_ok/write_fail/buffers/frames/bytes/unprepare_ok/reset/close`。**单槽 #1=1**：上一实例未结束先置停，新线程先 `join` 旧线程再开设备（严格同时至多 1 活跃）；**60ms 去重**：同帧多舰命中合并一次（m2battle 六舰同帧 6 个 BeamHit 只响一次）。
  - `play_start()`：SE20 缺失 → 整局只打印一次 `[SLG-SFX] se20 missing seb_0712.wav → silent`，不调用播放。
  - 资源/解码/后端失败只警告一次并降级，不 panic、不影响渲染；`stop()`/`Drop` 置停止标志并 `join`。
- `debug/slg.rs`：`Sandbox.sfx: Option<SlgSfx>`，**仅首次 drain 到真实事件才 open**（默认 M1 零事件 → 不开容器/不解码/不碰音频）；`plan_sfx_tick` 按帧归并：任意多个 BeamHit→一次 `play_hit`，任意多个 BeamStart→一次 `play_start`；`Phase::Done`、`Stop`、`Drop` 时 `stop_sfx()`。未新增 InputEvent 站点（台账重钉 `c8b5808`，remap 52 条 52 漂移，behavior_evidence 21 passed）。

## 3. 测试与真机验收

- 测试：`cargo test -p desktop --bin desktop slg --offline` **116 passed / 0 failed**（原 103 + 新 13）；`audio::` 过滤集 **98 passed, 4 ignored**；`cargo check --no-default-features` 通过、无新 warning（正式 release 不含 `slg_sfx`/事件队列）。新增测试覆盖：真实表 SE21/SE20 映射、SE20 缺失、真实 `seb_0711.wav` 解码 20,940 samples≈0.95s、坏字节 Err、容器缺失降级、单实例+60ms 去重、后端失败静默计数、默认 0111 全程零事件、槽0+槽1 恰 2×BeamStart+2×BeamHit、槽0击毁仍 push、m2battle 6×4 tick=12 Start+12 Hit 归并成 2 次 play_start/2 次 play_hit 等。
- **最终 release exe（主代理用提交后代码重建）：2026-12-21 17:10:01，10,045,952 B，SHA256 `DE57876B65C12C8CE8AE3CFC18240FB3ACEF81719FCD3FF459A7AF8ACFC925D4`**。
- 真机 `play-audio seb_0711.wav --audio-secs 1`（子代理验证）：exit 0，`waveOutOpen=0, Prepare=4, Write成功=11/失败=0, Unprepare=4, Reset=0, Close=0`，帧数与 fact 一致 20940 vs 20940。
- 真机 m2watch（`GA_SAVE_DIR=D:\ga`，最终 exe，`_tmp/slg_shots_sfx_verify/m2watch`，日志 `_tmp/sfx_verify_m2watch.log`）：exit 0，**PASS GameOver frames=317 shots=9**；日志 `se20 missing` 一次；两次 SE21 播放分别 `waveOut open=0 prepare_ok=4 write_ok=11 write_fail=0 buffers=11 frames=20637`（0.936s）和收尾时被 `stop_sfx` 正常淡出截尾 `frames=2205`（0.100s）。截图哈希与 docs/224 完全一致（04_slot1_kill `C6C97A400F8D434D` 等）。
- 真机 m2battle（`_tmp/slg_shots_sfx_verify/m2battle`，日志 `_tmp/sfx_verify_m2battle.log`）：exit 0，**PASS GameOver frames=357 shots=10**；12 次真实命中归并为 2 次播放：`frames=20637` 与 `frames=18589`（0.843s），均 open=0/write_fail=0/close=0；截图哈希与 docs/224 一致（04 `F8BB1FD37F421219` 等）。
- 默认 0111（子代理验证 `_tmp/sfx_final_default0111.log`）：exit 0，PASS Advance frames=856 shots=0，`[SLG-SFX]` 行数 **0**（未打开音频、零事件）。
- 最终 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**（默认/HUD/beam 旧哈希全不变）。

## 4. 诚实限制

- 未做人耳听音：只能证明 `waveOutOpen=0`、真实 PCM 写入设备成功、帧数接近/等于 fact；不能证明扬声器听感。若环境无音频设备，子代理实现会只警告一次并静默降级。
- SE20 发射音在当前原始资源中缺失，整段 0x1002 发射保持静默；没有用假音。若要双音俱全需补回原始 `seb_0712.wav`（资源阻塞，不是代码问题）。
- 六舰同帧命中按原版 `#1=1` 近似合并为一次命中音；不是六声道齐鸣。
- m2watch/m2battle 第二次命中音会在 `Phase::Done` 时被主动淡出截尾（0.100s），属退出停止逻辑预期；完整 `play-audio` 可播满 0.95s。
- 仅 debug-tools 的 m2watch/m2battle 真实 0x1002 切片接入；默认正式局仍无 SLG 音效、仍是 M1 占位。

## 附录：下一轮候选——A03 击毁火球真实粒子发射器（只读调研 recon-particle 结论，未实现）

- `oe050A03.mox` 是真实粒子模型（`[Particle] Num=1` 类型0、`[Emitter] Num=1` 类型0、`[Anim_0] Num=16 Loop=0`、每帧 0.064s、图集 4×4 UV/150×150）。当前 Rust 的“单 quad 播 16 帧”是展示近似，且**图集第16格(cell 3,3)全黑**，所以当前实现在 t≈0.96–1.024s 后实际已黑掉（之后只是对黑图淡出）——这是一个应修的隐藏缺陷（Round 56 已按 docs/226 修复：帧 15 由真实贴图 RGB 判定为整格纯黑并跳过不画；A03 改为真实 `[Emitter]/[Particle]` type0 字段 + 固定种子静止多粒子发射器近似）。
- 实测发射器参数（`Iks3DGrp.dll.asm` 20379..21528 等）：**发射间隔 0.125s**（8/s）、出生位置 `半径 rand01*75`、随机欧拉角 360°/360°；**速度/角速度/缩放速度/初缩放抖动全 0** → 粒子停在随机位置、不旋转不漂移不缩放。粒子模板：淡入 0.0、满亮保持 0.45s、淡出 0.55s（总寿命 1.0s）；每粒子独立按年龄播 `0.064s/帧` 的 15 个有效帧（图集无 alpha，24bpp 256×256，Mode=2 加法混合，黑色贡献0）。稳态同时约 **8 个**，2.41s 表寿命累计发射约 **19 个**（首个约 0.125s，60fps 首帧约 0.133s）。真实粒子全宽高 150×150（不是当前放大的 600×600）。
- 推荐最小近似：按真实发射时钟维护约 19 个带出生时间的静态粒子，每帧对存活粒子各自用当前真实 UV 帧/真实 150×150/出生点局部年龄（内层 alpha：0.45s 前满亮、之后 0.45→1.0s 线性淡出）×外层表 alpha（0.01s 淡入、1.4s hold、1.0s fade_out，总 2.41s）提交加法 billboard；随机偏移用**每次击毁固定种子**（同一次击毁各帧稳定，不逐帧重抽），偏移半径≤75 并随展示倍率同比缩放（保持 quad:半径 = 150:75 的原生比例）；帧15纯黑可跳过；`oe521A04..06` ring 已是真实 motion 单 mesh，不需粒子化。
