# 110 — `\Movie(n)` 影片播放：MOVIE 表 → MPEG-1 PS → RGBA → ADV 全屏接管

> 范围：A 数据摸底 / B 新 crate `fmt-movie`（纯 Rust 解码） / C 接进 ADV `\Movie(n)`。
> 本轮**没有**启动任何游戏进程、没有 commit / push。
> 临时文件：`_tmp/impl-movie-playback/`。

## 0. 一句话结论

* `\Movie(n)` 的 `n` 是 `movie.tbl` `MOVIE` 段的**序号（id）**：`PATH="dat\"` + `id n → gadat1NN.pak`
  （缺口 12/13/25）。`ga_base.tbl [BASE] MOVIE` 指向 `dat\gadat000.pak+movie.tbl`。
* 文件是 **MPEG-1 Program Stream**（2048 扇区网格；首扇区 A 明文 / B 取反 / C 特殊头三种），
  视频 **MPEG-1 640×480**（gadat102/110 为 24 fps，gadat100 为 29.97 fps），音频 **MP2 44.1 kHz 立体声**。
* 解码：**`oxideav-mpeg12video 0.0.15`（MIT，纯 Rust）编译进二进制**；MPEG-1 PS 解复用是本仓
  `crates/fmt-movie/src/ps.rs`（约 250 行）。**不调 ffmpeg.exe、不链接系统 ffmpeg、不 spawn 子进程**。
  `ffmpeg.exe` 只用于离线核对（`ffprobe -count_frames` / 首帧 RGB 均值）。
* C 已接通：`modes/adv/mod.rs` 的 `Advance::Movie { n }` → `start_movie(n)` → `MovieScene`
  （全屏替换、ADV 冻结、按帧率推进、Esc 跳过、播完 `advance()` 回 ADV）；打开失败回退旧的
  「打印跳过 + `resume_after_skip`」。音频**未做**（缺口，见 §7）。

---

## 1. A-1：文件名 / 编号规则

| 项 | 结论 | 证据 |
|---|---|---|
| 入口表 | `ga_base.tbl` 的 `BASE/MOVIE` = `dat\gadat000.pak+movie.tbl` | `docs/11`、`docs/83`；`apps/desktop/src/resource_index.rs:366` `movie_table()` 已能解析该值 |
| 表本体 | `gadat000.pak` 的 **entry #19**，hash `0x901C4B93`，`Z0` 解压后 **1174 字节** | `_tmp/impl-movie-playback/probe_movie.py` 只读实测；解出副本 `movie_entry19.tbl` |
| 段结构 | 一个 `IIDX`，段名 `MOVIE`；named 记录 `PATH` = `dat\`；ordinal 记录 `id 0..32`，值是文件名 | `strings`/hex：`IIDX`、`MOVIE`、`PATH`、`dat\`、`gadat100.pak` … `gadat132.pak` |
| 映射 | `id n → gadat1NN.pak`（**直接是 id n**，不是第 n 条，也不是 n-1）；30 条：0..11, 14..24, 26..32 | 表值实测；`fmt-tbl` 的 `get_by_id_str("MOVIE", n)`（ordinal，按记录自带 id） |
| 缺口 | 12、13、25 无记录；磁盘恰缺 `gadat112/113/125.pak`；脚本用值 1..11,14..24,26..32 避开 | `docs/48d` §4.3、`docs/81` §5.30.1；本仓 `movie_scene` 测试断言 `resolve_movie_file(12/13/25/33)` 为 `Err` |
| `n` 的来源 | `\Movie(n)` / `\movie(n)` 读 1 个整数，脚本里就是表 id | `docs/48d` §4.1：`sub_41FFC0` 读参 → action code 13 → `sub_429E90` 发 cmd 9/12，载荷 `n|0x10000`。**`n → MOVIE 表` 的那条查表语句本身仍未在伪 C 中定位**（沿用 `docs/48d` §4.3 的表/脚本/磁盘三方吻合证据） |
| 播放路径 | `\Movie(5)` → `gadat105.pak` → `PATH "dat\"` + 文件名 = `dat\gadat105.pak`（= `D:\ga\Dat\gadat105.pak`） | 同上；本仓 `resolve_movie_file` 用 `assets.dir().join(file)`（`GA_DAT_DIR` 可覆盖） |

**实读样本**：按 `nametable::filehash("0110.scn") = 0x34671A01` 在 `gadat001.pak` 找到
（`Z0`，解压 21929 字节）：

```text
IDS0101:{
\gfade(0,0,0.5)
\movie(2)            → MOVIE[2] = gadat102.pak
\movie(1)            → MOVIE[1] = gadat101.pak
\gCut(2)
\SceneChg(3,062,...)
\gfade(1,0,5.0)
...
L576: \movie(3)      → MOVIE[3] = gadat103.pak
```

所以 `docs/104` 里「0110.scn 开头两条 `\movie`」指的是 **`\movie(2)`（gadat102）和 `\movie(1)`（gadat101）**，
二者首扇区都是 **C 类（特殊头）**，第 1 扇区（0x800）起才是明文 MPEG-PS。

---

## 2. A-2：封装与参数（实测）

### 2.1 首扇区三种形态（30 个文件全扫）

`docs/02` / `docs/25` 的分类本轮复核（`probe_movie.py` 读首 8 字节 + 0x800 头 8 字节）：

| 类 | 判据（文件偏移 0） | 文件数 | 处理 |
|---|---|---:|---|
| A 明文 | `00 00 01 BA 21 00 01 00` (pack header) | 13 | 原样从 0 读 |
| B 首扇区取反 | 原始 `FF FF FE 45 DE FF FE FF`；`^0xFF` 后 `00 00 01 BA 21 00 01 00` | 6（100,103,105,111,120,122） | 前 2048 字节逐字节 `^0xFF`，从 0 读 |
| C 特殊头 | 头 4 字节高熵（如 `52 94 89 03`）；偏移 **0x800** 起是 `00 00 01 C0` / `00 00 01 E0` 等PES | 11（101,102,104,107,114,115,116,118,127,131,132） | 丢弃首扇区，从 2048 读 |

C 类首扇区到底是什么（加密/元数据）**仍未确认**（`docs/02` U2 遗留）；本轮的做法是跳过它，
用 ffmpeg 对照验证：原始 `gadat102.pak`（不去首扇区）与去掉首扇区后的流，`ffprobe -count_frames`
都是 1954，视频参数相同 —— 跳过它不影响可解码范围。

### 2.2 PS → 视频 ES 的解析要点（`crates/fmt-movie/src/ps.rs`）

* pack header `00 00 01 BA`：MPEG-1 固定 12 字节（第 5 字节高四位 `0010`）；MPEG-2 为 `01xx`，14 字节
  + 末尾 3 bit stuffing length。实测这些文件第一个 pack 是 `21 00 01 00…`（MPEG-1）。
* system header `BB` / PSM `BC` / padding `BE` / private2 `BF` / PES `BD`,`C0..EF`：`00 00 01 xx` + 2 字节
  大端长度 + 载荷；视频是 `E0..EF`，音频是 `C0..DF`（本 crate 计数后丢弃）。
* MPEG-1 PES 视频头（实测三种，都有真实数据佐证）：
  1. 6 字节 + 可选 `FF` stuffing + 2 字节 STD buffer info（首字节高两位 `01`）+ PTS/DTS
     （高半字节 `0010` → 5 字节 PTS；`0011` → 10 字节 PTS+DTS）→ 载荷。例：gadat100 偏移 2060：
     `… 07 ee 60 81 31 00 03 09 59 11 00 01 f1 e3 00 00 01 b3 …`（跳过 2+10 后正好是 sequence header）。
  2. 6 字节 + 10 字节 PTS+DTS（首字节 `31`）→ 载荷。例：gadat110 偏移 30，16 字节后是 `00 00 01 b3`。
  3. **无时间戳：6 字节 + 1 个 `0x0F` 头字节 → 载荷**。这是本轮最关键的坑：
     - 不少它：ffmpeg 解我们的 ES 出现 **2600+** 条 `skipped MB in I-frame / ac-tex damaged`（仍能凑出 492 帧，但画面坏）；
     - 跳过它：ffmpeg 解 ES **0 条视频告警**；`gadat100/110/102` 三类首扇区全验证；gadat100 的 ES 长度
       474007 字节与 ffmpeg `-c:v copy -f mpeg1video` 抽出的 ES **完全相同**。
     - 头字节之后紧跟真实 slice 数据（如 `0f 00 cf 80 85 24 d0 0b …`），而且 6100 个包 100% 以 `0x0F` 开头。
* `PES_packet_length == 0`（无界包）按下一个 PS 层起始码定界（`find_program_start_code`；视频 ES 内部的
  `00 00 01 B3/B8/00` 不误判）。实测这些文件长度都是 `0x7EE/0x7FA`（2042/2048 对齐），是兜底路径。

### 2.3 ffprobe / ffmpeg 离线核对（仅核对用，不是运行时依赖）

`_tmp/impl-movie-playback/norm_gadat1NN.mpg` = 首扇区归一化后的副本；`es_gadat1NN.m2v` 是
`ffmpeg -i norm.mpg -an -c:v copy -f mpeg1video` 的结果。三次抽样：

| 文件 | 首扇区 | 视频 | 分辨率 | 帧率 (avg) | ffprobe 帧数 | 时长 | 音频 |
|---|---|---|---|---:|---:|---:|---|
| gadat100.pak | B | mpeg1video | 640×480 | 30000/1001 (≈29.97) | **146** | 4.8548 s | mp2 44100 Hz stereo 4.8326 s |
| gadat102.pak | C | mpeg1video | 640×480 | 24/1 | **1954** | 81.854 s | mp2 44100 Hz stereo 82.181 s |
| gadat110.pak | A | mpeg1video | 640×480 | 24/1 | **493** | 20.479 s | mp2 44100 Hz stereo 20.584 s |

> ffprobe 的 `r_frame_rate` 是场率（60000/1001 或 48/1），`avg_frame_rate` 才是帧率（30000/1001 或 24/1）；
> oxideav 的 `frame_rate()` 返回的是帧率 `(30000,1001)` / `(24,1)`，与 avg 一致。
> ffprobe 的 110 = 493 比 ES 里实际 picture start code 数 **492** 多 1（见 §5 说明）；以 ES 计数为准。

实时性（release，`cargo run --release -p fmt-movie --example decode_probe -- <file>`）：

```text
gadat100: frames=146  fps=30000/1001  first_frame=13.6 ms  total=0.85 s   stats: video_pkts=235 audio_pkts=58 skipped=0
gadat110: frames=492  fps=24/1        first_frame=28.4 ms  total=5.34 s   stats: video_pkts=6100 audio_pkts=488 skipped=0
gadat102: frames=1954 fps=24/1        first_frame=63.2 ms  total=23.08 s  stats: video_pkts=29560 audio_pkts=1948 skipped=11
```

⇒ release 平均 5.8 ~ 11.8 ms/帧，远小于 24 fps 的 41.7 ms/帧预算 → **在线逐帧流式解码即可，不需要整部预解**。
（整部预解也不现实：gadat102 的 1954 帧 × 640×480×4 B RGBA ≈ **2.4 GB**；145 MB 的 gadat132 更大。）

---

## 3. A-3：原版播放时序（`docs/81` §5.30 / `docs/48d` §4 已有，本轮引用 + 标注差异）

* **director 13 是谁**：`\Movie` 的 action code = 13（`sub_429E90` @ `0x429E90`），三态状态机：
  - state 0：发引擎命令 `{type=9, 2, 1, n|0x10000}`，`adv[+0x134]=1`，返回 0；
  - state 1：`adv[+0x134]=2`（无条件），返回 0；
  - state 2：`call 0x423FD0` 解除挂起，返回 0；
  - **所有状态都返回 0** → 帧分发器 `0x42357A` 的 B 路只在非 0 时走，`CGMan::UpdateObjects` 每帧照常执行
    ⇒ **原版 ADV 时间轴不被 `\Movie` 阻塞/冻结**；真正的播放发生在另一个模块 `CDShow`（`Iks2DGrp`：
    DirectShow MPEG-I Splitter → MPEG Video Decoder / MPEG Audio Decoder → Video Renderer / DirectSound，
    `sub_62082020` 手工搭滤镜图）。
* **播完怎么回 ADV**：`CDShow` 播放器状态置 5（结束）后 `\Movie` 状态机的 state 2 走 `sub_423FD0` 解除挂起，
  ADV 的 deferred 继续取指（脚本里紧跟的下一条指令 / 下一条 `\movie`）。我方 `MovieScene` 播完同样消费
  deferred（`tick` 里 `retire_movie()` 后直接 `advance()`）。
* **能不能跳过**：`sub_413400` @ `0x413400`：`if (a2 == 27) { CDShow::Abort(...); CD3DFrame::Pause(...,0); 状态=5; }`
  ⇒ **只认 ESC（VK_ESCAPE=27）**；另一个跳过入口 `sub_413490` 走引擎事件 18502。**没有 Ctrl 加速**
  （对比 `\Chapter` `sub_40C550` 才认 13/27/32）。本移植：`InputEvent::Cancel`（Esc 短按）→ `request_skip()`；
  Ctrl 只记账不影响时间轴；Confirm / Click / 方向 / ToggleUi 全部吞掉。
* **⚠ 与任务书的已知差异（诚实记录）**：任务书要求「期间 ADV 整帧冻结（照 `eyecatch_scene.rs` 的形状）」。
  机器码证明原版 ADV **不冻结**（上面第一条）。本轮按任务书实现了「影片在屏时 `tick` 只推进影片、
  `advance()` 闸门挡住驱动、`sprites` 只画影片」，即**有意的保守简化**：保证影片期间脚本不会跑到前面去
  （在真实数据里 `\movie` 前后都是 `\gfade`/`\SceneChg` 这类阻塞效果，冻结窗口内没有需要与影片并行的
  ADV 动画）。若将来要 1:1 复刻「ADV 在影片背后继续跑」，需要把 `MovieScene` 从 `tick` 顶部的整段接管
  改回「并行推进」，并处理背景/对白被影片遮住期间的状态。**这条差异不是沉默的取舍，记在这里。**

---

## 4. B-1/B-2：库与 `fmt-movie` crate

### 4.1 选库

| crate | 版本 | license | 结论 |
|---|---|---|---|
| **`oxideav-mpeg12video`** | **0.0.15** | **MIT** | ✅ 选用。纯 Rust MPEG-1 (ISO/IEC 11172-2) / MPEG-2 视频解码器；README 声称完整解码流水线 + `SequenceDecoder` 流式按显示顺序吐帧（`push(&[u8])` / `next_frame()` / `finish()`，带 `with_concealment()` 容错）；只有一个依赖 `oxideav-core 0.1.44` |
| `oxideav-mp2` | 0.0.12 | （查过，未引入） | 音频 MP2 —— **本轮没做**（预算） |
| `mpeg-ps` | 0.12.0 | MIT OR Apache-2.0 | ❌ 不能用于这些文件：源码 `error.rs` 明确 `Mpeg1NotSupported`（"MPEG-1 pack header is not supported (only MPEG-2 packs are)"）；而 gadat1xx 首个 pack 是 MPEG-1（`21 00 01 00`）⇒ 自己写了 `ps.rs`（只读解复用，无外部依赖） |

`Cargo.lock` 新增 5 包：`oxideav-mpeg12video 0.0.15`、`oxideav-core 0.1.44`、`serde_json 1.0.157`、
`itoa 1.0.19`、`zmij 1.0.23`（+ 既有 `memchr`/`serde_core`/`bytemuck` 不新增）。`oxideav-mpeg12video`
要求 `rust-version = 1.95`（workspace 其它 crate 是 1.75；本机 `rustc 1.100.1`）。`fmt-movie` 因此单列
`rust-version = "1.95"`（没有改根 `Cargo.toml` 的 `rust-version`，也没动 `members`——workspace 是
`members = ["crates/*", "apps/*"]`，新 crate 自动纳入）。

### 4.2 接口（`crates/fmt-movie/src/lib.rs`）

```rust
pub struct MovieDecoder<R: std::io::Read> { … }
impl<R: Read> MovieDecoder<R> {
    /// 读前 2048 字节做 A/B/C 首扇区归一化；之后流式读 32 KiB 块。
    pub fn new(reader: R) -> Result<Self, MovieError>;
    /// 按显示顺序取下一帧（RGBA8，行优先）；Ok(None) = 影片结束。
    pub fn next_frame(&mut self) -> Result<Option<MovieFrame>, MovieError>;
    pub fn info(&self) -> Option<MovieInfo>;      // width, height, fps_num, fps_den
    pub fn stats(&self) -> MovieStats;            // video/audio packets, discarded, concealed, skipped
    pub fn frames_decoded(&self) -> u64;
}
pub struct MovieFrame { pub width: u32, pub height: u32, pub rgba: Vec<u8>, pub index: u64, pub temporal_reference: u16 }
pub struct MovieInfo { pub width: u32, pub height: u32, pub fps_num: u32, pub fps_den: u32 }
pub fn mean_luma_rgba(rgba: &[u8]) -> f64;        // 测试/诊断
```

* **RGB**：解码器只吐 Y/Cb/Cr 平面，`fmt-movie` 自己做 **BT.601 limited-range YUV→RGBA8**（298/409/100/208/516
  定点，四舍五入），支持 4:2:0/4:2:2/4:4:4。
* **流式**：`next_frame()` 只在需要时 `read` 32 KiB；PS 窗口缓冲很小；`SequenceDecoder` 自身按「一帧 + 两个
  参考锚点」有界。**不整部解到内存**。
* **音频**：**未实现**。`C0..DF` 的 PES 只计数（`stats.audio_packets`）后丢弃；**没有 PCM 输出**。
  原版影片音轨（MP2）在这一版是静音的；`oxideav-mp2` 也没加依赖。

### 4.3 测试（`crates/fmt-movie/tests/real_movie.rs` + 单元测试）

数据目录 `GA_DAT_DIR` / 默认 `D:\ga\Dat`；没有数据时 `return` 跳过（与仓里其它 `real_*` 一致）。

| 测试 | 断言 / 钉住的决策 |
|---|---|
| `real_gadat110_first_frame_geometry_fps_and_luma` | A 类明文：首帧 640×480、RGBA 长度、alpha=255、RGB 均值 >20（实测 180.65；ffmpeg 第 1 帧 179.77）、`info.fps=(24,1)`、video_pkts=6100/audio_pkts=488 |
| `real_gadat102_class_c_first_frame_geometry_fps_and_luma` | C 类（0110.scn 的 `\movie(2)`）：丢弃特殊首扇区后首帧 640×480、均值 >10（实测 34.58；ffmpeg 34.13）、fps (24,1)、`discarded_bytes==0` |
| `real_gadat100_full_decode_is_146_frames_and_pixels_are_not_black` | B 类取反：**整片解完 146 帧 == ffprobe 146**；每帧 RGBA 长度/alpha 正确；首帧白场均值 ≈255、末帧 >100（非黑）；fps=(30000,1001)；video 235 / audio 58 包；concealed=0/skipped=0 |
| `measure_full_decode_speed_of_gadat102` (`#[ignore]`) | release 下全片 1954 帧耗时测量（实测 23.08 s，11.8 ms/帧，首帧 63 ms） |
| 单元：`ps::tests::*`（8 条） | MPEG-1 PES 三种头（buffer+PTS/DTS、PTS/DTS only、**0x0F 头**）、MPEG-2 PES、pack 长度、起始码扫描 |
| 单元：`tests::*`（4 条） | 取反首扇区判据、README 均值、BT.601 黑/白/红/蓝、4:2:0 / 4:2:2 色度下采样 |

命令 / 输出（debug，本机带真实数据）：

```text
$ cargo test -p fmt-movie
unittests src\lib.rs: 12 passed; 0 failed
tests\real_movie.rs:  3 passed; 0 failed; 1 ignored  (14.37s)
doc-tests fmt_movie:  1 passed
```

**真实差异**：`gadat110` 的 ES 里实测 **492 个 picture start code（41 I + 451 P）**，oxideav 全部解出 492；
`ffprobe -count_frames` 报 493（同一条 ES 多 1，疑 ffmpeg 自身对首/尾帧的计数处理）。`gadat102` 的 ES 有
1965 个 picture start code，其中 **11 个在第一个 sequence header 之前**（C 类首扇区被丢弃造成的开头残片），
oxideav `skipped=11` 后给出 **1954 = ffprobe 1954**。`gadat100` 完全一致 146 = 146。
⇒ 对「解出的帧数与 ffmpeg 接近/一致」的验收：100 精确、102 精确、110 差 1 帧（492 vs 493，且以 ES 内
picture 计数为准是 492）。**没有任何测试删断言或 assert!(true)。**

---

## 5. C：接到 ADV 的 `\Movie(n)`

### 5.1 新模块 `apps/desktop/src/modes/adv/movie_scene.rs`

* `resolve_movie_file(assets, n)`：`Assets::resource_index()`（`ga_base.tbl`）→ `movie_table()` →
  `assets.read_path(entry)` → `fmt_tbl::Iidx::parse` → `MOVIE` 段 `PATH` 前缀 + `get_by_id_str("MOVIE", n)`
  → `assets.dir().join(file)`。**代码里没有 `movie.tbl` / `gadat1NN.pak` 资源字面量**（均有表驱动；
  测试在 `#[cfg(test)]` 里）。
* `MovieScene::open(n, assets)`：打不开表 / 序号不存在 / 文件打不开 / 首扇区无法识别 → `Err(String)`。
* `MovieScene::tick(dt_ms)`：累加 `elapsed_ms`，`target = floor(elapsed × fps_num / (1000×fps_den))`，
  只在 `target > current_index` 时向 `MovieDecoder` 拉帧（**不是每渲染帧一帧**）；解码慢时跳显示帧但
  时间轴不漂。`dt=0` 不会多解帧。到 EOF 后记住总帧数，继续显示最后一帧直到 `elapsed ≥ total/fps` 才
  `finished`（保证最后一帧的展示时长）。畸形帧率（0/0）→ 直接结束，绝不冻住 ADV。
* `MovieScene::sprites(renderer)`：首帧 `renderer.upload(&fmt_image::Surface)` → `TextureId`；后续帧
  `renderer.update_texture(id, &surface)`（复用 `rt_gfx` 的 RGBA8 上传入口，与 `portrait.rs` /
  `chapter_card.rs` 同一形态）。等比缩放到 640×480 居中；非 4:3 时先垫一个全屏黑色 `solid` 四边形
  （实际影片是 640×480 ⇒ 正好铺满，不产生信箱）。**只返回影片自己的四边形**；返回的列表由
  `AdvScene::sprites` 末尾统一 `push_cursor` 压指针。
* `request_skip()`（Esc）→ `finished=true`；`drain_textures()` 交还 GPU 句柄。

### 5.2 `modes/adv/mod.rs` 接线（全部与 `eyecatch` 同形）

| 位置 | 改动 |
|---|---|
| 模块声明 | `mod movie_scene;`（紧跟 `mod eyecatch_scene;`） |
| `AdvScene` 字段 | `movie: Option<MovieScene>` + `movie_gc: Vec<MovieScene>` |
| `apply_advance` 的 `if let adv_driver::Advance::Movie { n } = adv` | `if self.start_movie(n) { return; }` 否则 `self.resume_after_skip = true; return;`（**旧行为逐字保留在失败路径**） |
| `start_movie(n)` | `MovieScene::open` 成功 → 置 `self.movie = Some(..)` 并打印；失败 → 打印「跳过（原因）；保持原行为：直接续跑」返回 false |
| `tick()` **最前面**（在 `state_ended`/`title_requested` 之后、`eyecatch` 之前） | `if self.movie.is_some()`：`movie.tick(ms)`；未完成 → `return`（ADV 整帧冻结：不取指、不推打字机/立绘/`\gFade`/`\Wait`/自动播页）；完成/出错 → 记日志 → `retire_movie()` → `advance()` 消费 deferred → `return` |
| `advance()` 开头闸门 | `if self.movie.is_some() \|\| self.eyecatch.is_some() \|\| …` 直接 return（影片在屏时驱动不会再取指） |
| `busy()` | `if self.movie.is_some() { return true; }`（保活帧循环） |
| `handle()` | 在 `PointerMove` 更新之后、`eyecatch` 之前：`if self.movie.is_some()` → 只处理 `Cancel`（→ `request_skip()`，打印）与 `SkipHeld`（记账，`set_ctrl_held`）；其余全部吞掉并 `return`（不穿透到 ADV/菜单/Backlog） |
| `sprites()` | 顶部 `movie_gc` drain 释放贴图；`let mut sprites = if self.movie.is_some() { movie.sprites(renderer) } else if self.eyecatch.is_some() { … } else { build_sprites + chapter_card + param_win }`；**之后**统一 `self.push_cursor(&mut sprites, renderer)`（指针仍最后） |
| `release_gpu()` | 释放 `movie` + `movie_gc` 的 `drain_textures()`（关窗/释放时） |

### 5.3 失败回退（不卡死）

* **打开失败**（表读不到 / `n` 不存在含缺口 / 文件打不开 / 首扇区无法识别）→ `start_movie` 返回 false →
  `resume_after_skip = true` → 下一拍 `tick` 消费它并 `advance()` → 与旧「跳过 + 续跑」**逐字一致**。
* **播放中解码错误** → `MovieScene` 记 `decode_error`、`finished=true` → `tick` 的 movie 分支走「播完」
  路径 → `retire_movie()` + `advance()`；日志 `[影片] 播放中止（原因），回 ADV（不卡住脚本）`。
* **一帧都解不出**（空流/无 sequence header）→ 同上。
* **畸形 fps**（0/0）→ 直接结束（与 `eyecatch_scene` 的 fps==0 处理同一理由：缺动画比冻住 ADV 好）。

### 5.4 C 的测试（`apps/desktop/src/modes/adv/mod.rs`）

`mod movie_scene_tests`（在 `mod.rs` 文件尾）与 `movie_scene::tests`：

| 测试 | 钉住的决策 |
|---|---|
| `movie_scene::tests::real_movie_table_maps_ids_and_reports_gaps` | 真表：id 0→`dat\gadat100.pak`、1→101、2→102、11→111、14→114、32→132；缺口 12/13/25/33/-1 返回 Err；无 assets 返回 Err（表驱动、不错位） |
| `movie_scene::tests::real_gadat100_plays_by_frame_rate_and_finishes_at_duration` | 真片按 dt 推进：`tick(1)×10` 仍在第 0 帧（不是每帧一帧）；累计 1010 ms → 第 30 帧；Ctrl 不影响（2010 ms → 第 60 帧）；一把 10 s → 146 帧全解、`total_frames=146`、停在最后一帧并 finished；结束后再 tick 不动 |
| `movie_scene::tests::real_gadat100_not_finished_before_the_last_frame_duration_and_esc_skips` | 4.8 s 时 `current_index=143`、`total_frames=None`、**未 finished**（最后一帧展示时长没走完不能提前回 ADV）；4.9 s 自然结束；Esc `request_skip()` 立即 finished |
| `movie_scene::tests::missing_or_gap_movie_falls_back_with_error` | 12/13/25/33/99/-5 或 `assets=None` → `open` 返回 Err（调用方走跳过回退） |
| `movie_scene_tests::movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame` | 真脚本 `\movie(0)` + 真数据：起影片（entry=`dat\gadat100.pak`）；deferred 的 L2 在驱动层但还没开页；`advance()` 被闸门挡住；Confirm/Click 不穿透；30×16 ms 后影片仍在；Esc → skip 标记 → 下一拍影片退场并开出 L2（`pages_shown` 增加）；重新构造后 `tick(10.0)` 自动播完回 ADV 并开 L2 |
| `movie_scene_tests::missing_movie_falls_back_to_skip_and_keeps_advancing` | 真脚本 `\movie(12)`（缺口）：不起影片、`resume_after_skip=true`、下一拍 `tick` 后开出 L2（旧行为不卡死） |
| `movie_scene_tests::movie_wiring_layer_order_and_gates_are_pinned` | 源码结构护栏：`sprites()` 的 movie 分支在 `build_sprites` 之前、分支内不调 `build_sprites`、`push_cursor` 最后；`tick()` movie 分支在 `eyecatch` 之前且包含 `movie.tick(ms)` + `retire_movie()` + `advance()`；`handle()` movie 分支在 eyecatch 之前、Esc→`request_skip()`、Confirm/Click 不触发跳过；`busy()` 保活；`advance()` 闸门在 `driver.advance()` 之前 |

---

## 6. 验收 / 门禁（本轮实际输出）

* `cargo test -p fmt-movie`：**12 unit passed + 3 integration passed + 1 ignored（release 性能测量）+ 1 doc-test passed**。
  debug 下 3 条真影片测试 14.37 s；release 全片测量见 §2.3。
* `cargo test -p desktop --bin desktop`：
  - **21:07**（其它代理的 progress / save-mirror 新测试还没落盘时）：**1225 passed; 0 failed; 7 ignored**（41.11 s）
    = 基线 1218 + 本轮新增 7（`_tmp/impl-movie-playback/gate_desktop_final.txt`）。
  - **21:19**（当前工作树，含别的代理并发新增的 progress / save-mirror 等测试）：**1228 passed; 7 failed; 7 ignored**。
    7 个失败**全部是别的代理的 progress / save-mirror / rewind 相关测试**
    （`adv_driver::playability_e2e_tests::restore_save_mirror_rebinds_vm_vars_from_gap0`、
    `save_mirror_tracks_w_vars_after_advance`、`rewind_tests::page_snapshot_has_no_gpu_handle`、
    `progress::tests::*` 4 条）；本任务的 7 条 `movie_scene*` 测试**全部 ok**
    （`_tmp/impl-movie-playback/gate_desktop_final2.txt`）。
  - **21:28**（最新工作树）：**1229 passed; 6 failed; 7 ignored**（47.06 s）。6 个失败仍是别的代理的
    `progress` / `save-mirror` / `rewind` / `backlog` 测试；**7 条 `movie_scene*` 测试全部 ok**
    （`_tmp/impl-movie-playback/gate_desktop_final3.txt`）。
* `cargo test -p desktop --test behavior_evidence`：21:09 与 21:21 两次都 **21 passed; 0 failed**。
* `cargo check --workspace --exclude desktop`、`cargo check -p desktop`、`cargo check -p fmt-movie --all-targets`、
  `cargo check --workspace`、`cargo check --workspace --all-targets`：**21:22 当前工作树上全部通过**
  （`--all-targets` 15.76 s；新 crate `fmt-movie` 被 workspace 自动纳入）。
* 已知豁免红灯：`no_unapproved_resource_literals`（基线已红；本轮生产代码无新增资源字面量）。
* **并发说明**：工作树同时被别的代理修改了 `adv_driver.rs`、`modes/adv/backlog.rs`、`modes/adv/progress.rs`
  以及 `modes/adv/mod.rs` 的其它区域（`backlog_hit` 之后等我未触碰的行）。21:14 左右曾出现它们未收口的
  编译错误（`adv_driver.rs:1248 ProgressSave`、`adv/mod.rs:12764/12775 float 减法`），21:18 后被对方修好。
  本任务的文件（`movie_scene.rs`、`crates/fmt-movie/*`、`mod.rs` 的 movie 相关行、`docs/110`、Cargo 依赖）
  未受影响。合并/提交前请主控在对方收口后**重跑两道门**。
* **未做**：没有开窗/实机截图验证（纪律禁止启动游戏进程；本轮只用 headless 解码 + 单测；`GA_SHOT_DIR`
  截图对照留待主控在允许开窗的环境里做）。**没有**对外部 ffmpeg 的运行期依赖。
* **未做（缺口）**：音频（MP2 解码/输出、音画同步）未实现；`CDShow` 的 DirectShow 细节（渲染尺寸/全屏
  切换/Overlay）未复刻；原版「ADV 不冻结」的差异见 §3。


## 7. 缺口清单

1. **音频未做**：`oxideav-mp2 0.0.12` 已查到可作候选（纯 Rust MP2），本轮预算只够视频；`stats.audio_packets`
   可见每个影片有多少音频包被丢弃（100:58 / 110:488 / 102:1948）。播放期音轨静音。
2. **C 类首扇区**（11 个文件的 2048 字节特殊头）内容仍未逆；本实现丢弃它。gadat102 因此 ES 开头有 11 个
   sequence header 之前的 picture 被解码器跳过（解出 1954 = ffprobe）。
3. **原版 ADV 不冻结**（§3）：本实现按任务书冻结，属已知有意差异。
4. **`\Movie(n)` → MOVIE 表 id 的查表机器码**仍未定位（沿用三方吻合证据）。
5. 真机窗口截图验收（`GA_SHOT_DIR`）未做（不能启动游戏进程）。
6. 110 的 ffprobe 计数（493）比 ES 实际 picture 数（492）多 1，未进一步定位 ffmpeg 内部原因；
   本解码器把 ES 中 492 个 picture 全部解出。

---

## 8. 变异验证（本轮实做，均已还原）

* **M1（按 dt 推进）**：在 `MovieScene::tick` 里无条件 `self.pull()`（每 tick 解一帧）→
  `cargo test -p desktop --bin desktop real_gadat100_plays_by_frame_rate_and_finishes_at_duration`：
  **FAILED**（`assertion left == right failed: left: 1, right: 0`，`tick(1)` 后 `current_index` 应为 0）。
  还原后该测试通过。
* **M2（接线）**：把 `apply_advance` 里 `if self.start_movie(n) {` 改成 `if false && self.start_movie(n) {` →
  `cargo test -p desktop --bin desktop movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame`：
  **FAILED**（`\movie(0) 必须起一张全屏影片（表 id 0 存在）`）。还原后该测试通过。
* 两次变异后均已还原；最后又跑了完整门禁（见报告 §6）。

---

## 9. 新逆向符号 / 证据索引

| 符号/地址 | 含义 | 出处 |
|---|---|---|
| `sub_41FFC0` @ `0x41FFC0` | `\Movie(` 读参 + 位图登记（`movie_bits`） | `docs/48d` §4、`adv_driver.rs` 已有 |
| `sub_429E90` @ `0x429E90` | `\Movie` 的 director 13 三态状态机（全返 0、不阻塞 ADV） | `docs/81` §5.30.2 |
| `sub_413400` @ `0x413400` | `CDShow` 输入回调：VK_ESCAPE(27) → Abort + 状态 5 | `docs/48d` §4.4 |
| `sub_413490` @ `0x413490` | 另一跳过入口：引擎事件 18502 | `docs/48d` §4.4 |
| `sub_62082020` | DirectShow 滤镜图（MPEG-I Splitter→Video/Audio Decoder→Renderer→DirectSound） | `docs/re_map/…B007…`；`docs/re_map/01-summaries/Iks2DGrp.md` |
| `gadat000.pak` entry #19 / hash `0x901C4B93` | `movie.tbl`（IIDX：`MOVIE` 段、`PATH="dat\"`、id 0..32） | 本轮实测（§1） |
| `gadat1NN.pak` 首扇区 A/B/C | 明文 / 按字节取反 / 特殊头，2048 网格 | `docs/02` §7.2、`docs/25`；本轮复核 |
| MPEG-1 PES 无时间戳视频包 `0x0F` 头字节 | 6 字节后 1 字节 `0x0F` 才是 ES；跳过前 ffmpeg 2600+ 告警，跳过后 0 告警 | 本轮实测（§2.2、`ps.rs` 测试；`docs/110` 新事实） |
