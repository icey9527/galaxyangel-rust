# 155 — fmt-image TBM16 布局全局修正：默认改为原版 `D3DFMT_R5G6B5`（无 alpha）

> 基线 **HEAD = `569ed4a`**（工作区未提交；多个并行代理同时在改 `rt-rat-scene`、`tex_cache`/`rt-gfx`/`rat_layer`、`modes/map/*`、`modes/adv/*` 等；他们的改动不在本文范围内）。
> 本代理写作用域：`crates/fmt-image/**`、`crates/fmt-image/Cargo.toml`、`docs/155-*.md`、`_tmp/fix-fmt-image-tbm16-global/`。
> **未启动任何游戏进程**、未 commit/push/checkout/stash/add；`.rs` 保持 LF。
> 临时文件/日志/脚本：`_tmp/fix-fmt-image-tbm16-global/`（`scan_tbm16.py/.log/.json`、`compare_layouts.py/.log`、`test_*.log`、`mutationA_*.log`、`mutationB_fullscan.log`、`*.bak`）。

## 0. 一句话结论

1. **原版 TBM16 的像素格式是 `D3DFMT_R5G6B5`（`D3DFORMAT` = 23），不是 `X1R5G5B5`(24)、也不是 `A1R5G5B5`(25)**：DLL 加载器对 `colorBits == 16` 直接选 23、以它 `CreateTexture`、再把 16 位像素字**原样 memcpy** 进纹理。因此 **TBM16 没有 alpha**；bit15 是 R 的最高位，不是 alpha。硬件语义：`R = bit15..11`、`G = bit10..5`（6 位）、`B = bit4..0`，输出 RGBA8 时 alpha 恒 255。
2. **全量数据也证明没有任何 TBM16 使用 alpha**：5 个纹理 pak 共 421 个 `TBM ` + `colorBits=16` 资源、71,587,836 个像素字，**bit5 = 1 的有 0 个**（逐文件 0）；bit15=1 占 46.07%（各图 0.000–1.000 不等，是 R 最高位）。所以不存在「需要 A1R5G5B5 语义」的 TBM16，也无需按 header 自动判定；421/421 全走同一路径。
3. **修默认**：`crates/fmt-image` 新增 `Tbm16Layout::Rgb565` + feature `tbm16-rgb565`，`default = ["tbm16-rgb565"]`；`Surface::decode`/`DecodeOptions::default()` 现在就是 R5G6B5（全不透明）。旧的 `tbm16-a1r5g5b5`、`tbm16-x1r5g5b5` 与 `tbm16-rgb555` 保留为互斥的显式对照 feature。
4. `Rgb555` 是按位统计拟合出来的 5-5-5 布局（R=15..11、G=10..6、B=4..0、bit5 忽略），**不是原版请求的 D3D 格式**。因真实数据 bit5 恒 0，它与原版 R5G6B5 只差 G 的位扩展：`G565 ∈ {G555-4,…,G555}`（≤4/255 = 1.57%，均值约 1）；R/B/A 逐字节相同。两者对 `PMBASE.TBM` 都是全不透明、红像素 11466。
5. 默认一改，**所有用 `fmt_image::Surface::decode` / `DecodeOptions::default()` 的 TBM16 解码都从旧 A1 的「~46% 像素透明、B 右移一位」变为原版 R5G6B5**；旧默认可用 `decode_with(DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5))` 显式复现。

---

## 1. 原版加载器取证（唯一源头：DLL 机器码/伪 C）

二进制：`reverse/ida_asm/Iks2DGrp.dll.asm` 与 `reverse/ida_pseudo/Iks2DGrp.c`（本机 `D:\ga\Iks2DGrp.dll`）。地址为 DLL 内 VA。

### 1.1 调用链

| 步骤 | 地址 / 位置 | 做了什么 | 证据 |
|---|---|---|---|
| 1. 按 magic 分派 | `CGMan::OpenGObjFromCMem` @ `0x62088C50`；asm 14840/14858-14870 | `magic == 0x204D4254`（`TBM `）→ 分配 `0xA4` 字节 → `sub_6209AD70`（TBM 贴图对象 ctor，转 `sub_6208C770`） | asm 14858-14870；伪 C 14806 起 |
| 2. 读 TBM 头 | `sub_6209AE10(this, CMem*, name)`；伪 C 25584-25673 | 校验 `*(CMem+12)` 载荷 `*v6 == 0x204D4254`；`v6[7]`=头 +0x1C `parts/num_textures`，`v6[8]`=头 +0x20 `colorBits`，`v6[10..]`=+0x28 起的块偏移表 | 伪 C 25616-25625；asm 50210-50242（`mov edx,[ebx+20h]`） |
| 3. **选纹理格式** | `sub_6209B010(device, colorBits)`；伪 C 25675-25740；asm 50476-50492 | **`colorBits == 16` → 格式 23**（写入 `dword_621231B8`，`sub_620CB61A(...,&fmt,1)` 查设备支持；不是 23 就置 0 → 加载报错）。`24` → 先试 20(R8G8B8)，不支持则 21(A8R8G8B8)→22(X8R8G8B8)→23(R5G6B5)；都不是则 0。其它 → 21 | 伪 C 25681-25694（16 分支）；25696-25739（24 分支） |
| 4. 建纹理 | `sub_6208D360` → `sub_6209CD10` → `sub_6209BED0`；伪 C 26543-26623、27401-27538 | 每块按 `(w,h)` **`CreateTexture(w,h,1,0, format=23, D3DPOOL_MANAGED=1, &tex)`**（device vtable +80，伪 C 26599-26607）；纹理包装的 `[1]=format`（伪 C 26567）；`sub_6209CD10` 末 `*a5 = v14[1]`（伪 C 27536）写回贴图对象 `this[28]`（调用点 asm 50281 `lea ecx,[ebp+70h]`，即 `&this[28]`；push 参数 23294-23300） | asm 23294-23300、50281-50291 |
| 5. **上传像素** | `sub_6209B240(this, tile, header, block, pitch)`；伪 C 25802-25973 | 先 `v7 = sub_6209BD20(this[28])`（格式 23 → 2 字节/像素，伪 C 26422-26449），再按 `colorBits` 与 `this[28]` 双分支转换 | 伪 C 25830-25836、25892-25968 |

> `sub_6208C770`（伪 C 10667 起）在 10695 先把 `this[7].left = 21`（= `this[28]` 初值 21）只是 ctor 的初值；真正的格式在步骤 4 被纹理包装的 `[1]`（= 23）覆盖。

### 1.2 `sub_6209B240` 的两级分支（决定像素怎么读）

- `colorBits == 24`（伪 C 25836-25891）：`this[28] == 0x14`(20, R8G8B8) → `sub_6209B8C0` 原样 3 字节；`0x15/0x16`(21/22) → `sub_6209B850` 3 字节 → BGRA + `0xFF000000`；**`0x17`(23) → `sub_6209B940`：把 BGR888 打包成 R5G6B5**（`(B>>3) | ((G&0xFC)<<3) | ((R&0xF8)<<11)`，伪 C 26184-26213）。这段反向证明 **23 = 5-6-5**。
- `colorBits == 16`（伪 C 25892-25968）：`this[28] == 0x17`(23) → **`sub_6209BA10`：逐字原样拷贝 16 位**（`v18=*v16++; *v17++=v18`，伪 C 26215-26238）；没有做 555→565 或 alpha 重排。`0x15/0x16`(21/22) → `sub_6209BA80`；`0x14` → `sub_6209BB40`。
- **旁证 `sub_6209BA80`（16bpp → A8R8G8B8，伪 C 26240-26280）**：`*v9++ = 8 * (v & 0x1F | 4 * (v & 0x7C0 | 8 * (v & 0xF800 | 0xFFFF0000)))`。即 `B = v & 0x1F`（bits4..0）、`G = v & 0x7C0`（**bits10..6**，bit5 不取）、`R = v & 0xF800`（bits15..11）、alpha 置 `0xFF`（常量 `0xFFFF0000` 左移后填满高 8 位）。同一族的 `sub_6209BB40`（→R8G8B8，伪 C 26282-26333）取位相同。原版**任何**对 TBM16 的处理都不把 bit15 当 alpha、也不把 bit5 当 G 低位以外的用途。
- `this[28]` 在 16bpp 路径上实际只可能是 23（步骤 3 对 16 只回 23 或失败 0），所以 `sub_6209BA80` 只是旁证；真正执行的是原样 memcpy 到 R5G6B5 纹理，由 D3D 硬件按 R5G6B5 采样。

### 1.3 D3DFORMAT 编号核对（为何不是 X1/A1）

DX8 `D3DFORMAT`：`20 = R8G8B8`、`21 = A8R8G8B8`、`22 = X8R8G8B8`、**`23 = R5G6B5`**、`24 = X1R5G5B5`、`25 = A1R5G5B5`、`26 = A4R4G4B4`。本仓库既有建档（`docs/re_map/01-summaries/Iks2DGrp.md` 等）已由各个 ctor/解码槽逐位核实：23 的 `sub_620E218F` 解码槽按 R=bits15..11、G=bits10..5(6 位)、B=bits4..0、alpha 1.0；24 `sub_620E23B8` 才按 R=14..10/G=9..5；25 `sub_620E23F5` 才 alpha=bit15。`sub_6209B010` 的 16 分支常量是 **23**，所以既不是 24(X1) 也不是 25(A1)；「23?」在任务里的猜测需更正为 `D3DFMT_R5G6B5`。

> 注：`fmt-image` 现有枚举名 `A1R5G5B5` 是 `docs/03` 当年的假设（A=bit15 同时 R=15..11、G=10..6、B=5..1），**不是**标准 `D3DFMT_A1R5G5B5`；`X1R5G5B5` 则是标准 X1 位段。命名保留只为兼容旧代码/测试，不表示原版用过它们。

### 1.4 原版语义 = R5G6B5；数据 bit5 恒 0 ⇒ 与 Rgb555 的差异只在 G 的舍入

原版硬件按 `R5G6B5` 采样原样上传的字：

```
R8 = expand5((v >> 11) & 0x1F)      // v & 0xF800
G8 = expand6((v >> 5)  & 0x3F)      // v & 0x07E0（含 bit5）
B8 = expand5( v        & 0x1F)      // v & 0x001F
A8 = 255
```

真实数据 bit5=0 ⇒ `G6 = G5 << 1`（只取偶数 0..62）⇒ `G8 = expand6(2*g5) = (g5<<3)|(g5>>3)`，而 `Rgb555` 给 `(g5<<3)|(g5>>2)`。差值分布（对 32 个 g5 值解析统计，`_tmp/.../compare_layouts.py`）：`{0:4, 1:8, 2:8, 3:8, 4:4}`，最大 4/255（1.57%），`Rgb565` 的 G 略暗；R、B、A 完全相同。也就是说 `Rgb565` 才是 1:1，`Rgb555` 是当年的位统计近似。

---

## 2. 真数据分布（只读流式扫描）

脚本 `_tmp/fix-fmt-image-tbm16-global/scan_tbm16.py`（`tools/iidx_dump.py` 的 `load_index`/`read_payload`，只读 `D:\ga\Dat\gadat*.pak` + 分卷；不写盘、不启动游戏），完整 JSON `tbm16_scan.json`、日志 `scan_tbm16.log`。

- 贴图总盘（gadat 30/31/32/41/42）：`T32 ` 1987、`4444` 1064、`1555` 898、`TBM ` cb=24 331、**`TBM ` cb=16 421**（与旧全扫 4701 一致）。
- TBM16 合计 **71,587,836 个像素字**（= 421 张画布面积之和）：

| 统计 | 值 |
|---|---|
| bit5 = 1 的像素字 | **0 / 71,587,836**（每个文件都 0；没有任何 6 位 G 或 alpha 资源） |
| bit15 = 1 | 32,982,551 / 71,587,836 = **46.07%**（是 R 最高位） |
| 各 bit 为 1 的比例 bit0..bit15 | 0.5350 / 0.5340 / 0.5513 / 0.5574 / 0.4987 / **0.0000** / 0.5096 / 0.4983 / 0.5065 / 0.5015 / 0.4837 / 0.5049 / 0.4844 / 0.4976 / 0.4685 / 0.4607 |
| `status` 取值 | 23 种；最常见 `0x00203001`(105)、`0x00203401`(81)、`0x00204001`(29)、`0x03000400`(20)、`0x01000000`(19)、`0x00001802`(19)…（与 alpha/布局无关：原版格式选择只看 colorBits） |
| `priority` | 33 种；0(195)、41504(122)、28928(37)、6160(7)、1040(7)、256(2)… |
| 尺寸 | 640×480 ×219、144×108 ×122、512×110 ×15、310×233 ×14、180×64 ×11、126×17 ×6、67×67 ×4、158×51 ×3、41×41 ×2、123×51 ×2、59×11/96×36/32×32/96×170/32×96 各 1 |
| `parts` | 6 ×218、1 ×168、2 ×33、3 ×2 |
| `reserved`(+0x24) | 421 张恒 0 |
| 有 bit5=1 的文件 | **无** |

结论：**没有第二种布局**（无 X1、无 A1、无真 G6 数据），无需 header 自动判定；`status`/`priority` 不参与像素布局选择。`TBM16` 也不存在 `colorBits` 之外的 alpha 字段。

### 2.1 样例 `PMBASE.TBM`（`docs/147 §1` 的主角）

`gadat032.pak` idx 1837，hash `E91F4B7C`，off 28024100，size 174878；头：`TBM `、status `0x01000000`、prio 256、pos (0,0)、640×480、parts 1；`colorBits=16`、reserved 0；单块 `(0,0,640,480)`、pitch 1280。像素统计（`compare_layouts.py`，基于只读探测出的 `_tmp/impl-map-m4-fade-tab/PMBASE.TBM.bin`）：

| 布局 | 透明像素 (A=0) | 不透明 | 红像素（R>G+30 且 R>B+30 且 R>60，无论 alpha） |
|---|---|---|---|
| `A1R5G5B5`（旧默认） | **305,303 / 307,200** | 1,897 | 13,061（但 99.4% 被透明掉） |
| `X1R5G5B5` | 0 | 307,200 | 42,478（跨通道色错） |
| `Rgb555`（显式对照） | 0 | 307,200 | **11,466** |
| **`Rgb565`（新默认）** | **0** | **307,200** | **11,466** |

样本像素（RGBA8）：`(0,0)=(57,0,16,255)`、`(10,10)=(8,8,8,255)`、`(320,240)=(8,8,8,255)`；`(600,460)`：Rgb565 `(74,97,140,255)`、Rgb555 `(74,99,140,255)`（仅 G 差 2）。`Rgb565` 下 `PMBASE.TBM` 全不透明、红网格/星云可见 —— 与 `docs/147` 的实机截图结论一致，并进一步钉到原版真实格式。

---

## 3. 改动清单（仅 `crates/fmt-image/**`）

| 文件 | 行（改后） | 改动 |
|---|---|---|
| `crates/fmt-image/Cargo.toml` | 15-30 | `default = ["tbm16-rgb565"]`；新增 `tbm16-rgb565 = []`；注释写明原版证据、四种互斥、`rgb555` 仅对照、无 feature 也回落 Rgb565；原有 `a1r5g5b5`/`x1r5g5b5`/`rgb555` 保留 |
| `crates/fmt-image/src/pixels.rs` | 11, 21-40 | 模块文档：TBM16 默认表改为 R5G6B5；枚举说明改为四种、写明原版 D3DFMT_R5G6B5 与数据 bit5=0 的关系 |
| 同上 | 40-82 | `Tbm16Layout` 新增变体 **`Rgb565`**（R=15..11, G=10..5 六位, B=4..0, 无 alpha；附原版 `sub_6209B010`/`sub_6209B240`/`sub_6209BA80` 证据与数据） |
| 同上 | 63-68 | `Rgb555` 文档补注：按位统计拟合、非原版实际 D3D 格式，仅对照/显式覆盖 |
| 同上 | 94-104 | `DEFAULT`：`x1 → Rgb555 → A1 → 否则 Rgb565` 的 cfg 链；`tbm16-rgb565`（默认）与「一个 feature 都不开」都回落到 `Rgb565`（安全默认），只有显式开 `tbm16-a1r5g5b5` 才回 A1 |
| 同上 | 183-188 | 新增 `expand6(c) = (c<<2)|(c>>4)`（6→8 位复制高位） |
| 同上 | 259-270 | `convert_row` 新增 `PixelFormat::Tbm16Rgb555(Tbm16Layout::Rgb565)` 分支：`R=expand5(v>>11 & 0x1F)`、`G=expand6(v>>5 & 0x3F)`、`B=expand5(v & 0x1F)`、`A=0xFF` |
| `crates/fmt-image/src/lib.rs` | 21-32 | crate 文档表与 TBM16 说明改为原版 R5G6B5、bit5=0、默认 `tbm16-rgb565`；保留 Rgb555 对照说明 |
| 同上 | 90-102 | `compile_error!` 互斥条件补齐 `rgb565` 与另外三个的 3 对组合（共 6 对）与文案 |
| 同上 | 131, 210-211 | `Surface::decode` 与 `is_opaque` 文档更新 |
| `crates/fmt-image/src/header.rs` | 51 | `ImageKind::Tbm` 文档：16bpp R5G6B5（原版 D3DFMT_R5G6B5） |
| `crates/fmt-image/src/tests.rs` | 253-280 | 新增 `tbm16_header_color_bits_16_is_parsed_and_selects_tbm16`：`+0x20` = 16 → `color_bits=Some(16)`、2 B/px、表偏移 0x28、选 Tbm16 格式；24 仍 BGR888 |
| 同上 | 327-364 | 新增 `tbm16_rgb565_bit_layout_matches_original_d3dfmt_r5g6b5`：R21/G6=42/B7 → `[173,170,57,255]`；`v|=0x20` → G 170→174（Rgb555 丢 bit5 仍 173）；`0xFFFF → 白 255`；`0x2A8E → [41,81,115,255]`（bit15=0 仍不透明） |
| 同上 | 366-380, 388-399 | `default_tbm16_layout_follows_feature` 补 `a1` 分支（其余含 `rgb565` 与无 feature 都期望 `Rgb565`）；新增 `#[cfg(feature="tbm16-rgb565")] default_tbm16_layout_is_rgb565_not_a1`（默认 decode 的 bit15=0 像素 A=255，显式 A1 为 0） |
| 同上 | 401-430 | `three_tbm16_layouts_disagree_on_purpose` → `four_tbm16_layouts_disagree_on_purpose`（四布局两两不同；Rgb565 vs Rgb555：R/B/A 相同、G 235 vs 239） |
| `crates/fmt-image/tests/real_data.rs` | 865-912 | 新增 `#[cfg(feature="tbm16-rgb565")] tbm16_default_rgb565_is_opaque_and_matches_original_r5g6b5`：60 张真 TBM16 取样默认全不透明；与显式 A1 有差异；与 Rgb555 逐像素 R/B/A 相同、`G555-G565 ∈ [0,4]` 且真实样本里确实出现过非 0 |
| 同上 | 914-957 | 新增 `#[cfg(feature="tbm16-rgb565")] pmbase_tbm_default_decode_is_opaque_with_red_grid`：真 `PMBASE.TBM`（gadat032 / `E91F4B7C`）默认 decode → 307200 全不透明、`transparent==0`、红像素 >5000（11466）、样本像素 `(0,0)=(57,0,16,255)`、`(600,460)=(74,97,140,255)`；`== decode_with(Rgb565)`；显式 A1 仍复现 305303 透明 |
| 同上 | 1068-1125 | `full_scan_all_textures_decode`（#[ignore]）新增 `tbm16_nonopaque` 统计并 `assert_eq!(tbm16_nonopaque, 0)`；打印「全量 4701、TBM16 71587836 字 bit5=1 计 0」 |

**未改调用方**：workspace 根 `Cargo.toml:24`、`apps/desktop/Cargo.toml:57`、`fmt-movie`、`fmt-rat`、`rt-gfx`、`rt-rat-scene` 全部用默认 feature（`fmt-image.workspace = true` / path，无 `default-features=false`、无 `tbm16-*` 显式启用），feature 统一自动生效，无 Cargo 需要调整。所有默认 `Surface::decode`/`DecodeOptions::default()` 的 TBM16 调用方（title/eyecatch/ParamWin/adv 立绘等）自动由错误 A1 变为原版 R5G6B5；T32/TBM24/4444/1555 不受影响。

调用方显式选项现状（写文档时）：

- `apps/desktop/src/modes/map/mod.rs:1664-1674` `decode_map_surface`：并行 map 代理已改为显式 `Tbm16Layout::Rgb565`（与默认一致；其旧测试 `mod.rs:2541-2550` 已改成显式 A1 复现 305303，不再依赖默认）。
- `apps/desktop/src/modes/adv/bg.rs:349-350`、`apps/desktop/src/modes/adv/place.rs:459-460` 仍显式 `DecodeOptions::with_tbm16(Tbm16Layout::Rgb555)`：**仍正确**（全不透明；仅 G 比原版 Rgb565 高 0..4/255），不想碰并行代理的文件故未动；tex_cache 的 `#tbm16=Rgb555` 显式键仍独立于默认键。

> **后续更正（2026-12-18，docs/165 §3 / docs/172）**：上面两条是 docs/155 写作时的快照。docs/165 §3 起 `adv/bg.rs`、`adv/place.rs` 已改为 `DecodeOptions::default()`（= `Rgb565`，与原版 R5G6B5 一致），**不再显式 `Rgb555`**；`map/mod.rs` 的 `decode_map_surface` 仍是显式 `Rgb565`（与默认一致）。生产路径的缓存键不再带 `#tbm16=Rgb555` 后缀，默认调用方与 bg/place 共享缓存项；显式 `Rgb555` 选项只保留作对照/研究（缓存隔离机制仍在，`tex_cache` 的显式选项测试照旧）。`Rgb555` 与 `Rgb565` 仅在 G 的位扩展上差 ≤4/255。

---

## 4. 测试与变异

### 4.1 通过的测试（最终树、恢复后重跑）

- `cargo test --offline -p fmt-image`（debug；在最后一次 `DEFAULT` 安全回落调整之后重跑）：
  - `lib` 单测 **36 passed / 0 failed**
  - `tests/real_data.rs` **17 passed / 0 failed / 1 ignored**（ignored = full_scan）
  - doctest **1 passed**
  - （日志 `test_fmt_image_final2.log`）
- `cargo test --offline --release -p fmt-image -- --ignored full_scan --nocapture`：
  - `全量解码 4701 条贴图，共 229453115 像素：{(T32,0):1987,(T32_4444,0):1064,(T32_1555,0):898,(Tbm,16):421,(Tbm,24):331}`
  - `TBM 16bpp 全量复核：71587836 个像素字，bit5=1 的有 0 个`
  - `TBM 16bpp 默认布局下不全不透明的张数：0`
  - `test result: ok. 1 passed; 0 failed`（`_tmp/.../test_fullscan_rgb565.log`）
- `fmt-image` 自身 33→36 个单测；旧的 A1/X1/Rgb555 显式布局测试全部保留且通过（证明三种显式选项仍可用）。
- 其它 crate：见 §4.3。

### 4.2 变异（改回 A1 → 红 → 还原）

**变异 A（代码级：默认 feature 仍为 `tbm16-rgb565`，把 `Tbm16Layout::DEFAULT` 的 `rgb565` 臂改回 `Self::A1R5G5B5`）**

- `cargo test --offline -p fmt-image --lib` → **FAILED 2 / 34 passed**：
  - `default_tbm16_layout_follows_feature` panic：`left: A1R5G5B5, right: Rgb565`
  - `default_tbm16_layout_is_rgb565_not_a1` panic：`left: A1R5G5B5, right: Rgb565`
- `cargo test --offline -p fmt-image --test real_data` → **FAILED 2 / 15 passed / 1 ignored**：
  - `pmbase_tbm_default_decode_is_opaque_with_red_grid` panic：`默认布局下 PMBASE.TBM 不允许再有 alpha=0 的像素  left: 305303  right: 0`
  - `tbm16_default_rgb565_is_opaque_and_matches_original_r5g6b5` panic：`left: A1R5G5B5, right: Rgb565`
- 还原：`pixels.rs` SHA256 与变异前一致（`78CA4E4C…`）；日志 `mutationA_lib.log`、`mutationA_realdata.log`。

**变异 B（直接照任务字面：`Cargo.toml` `default = ["tbm16-rgb565"]` → `["tbm16-a1r5g5b5"]`）**

- 此时 `#[cfg(feature="tbm16-rgb565")]` 的默认语义测试被 cfg 掉，但 **`full_scan_all_textures_decode`（不 gate）仍红**：
  - `cargo test --offline --release -p fmt-image -- --ignored full_scan --nocapture` → **FAILED**：
    `TBM 16bpp 默认布局下不全不透明的张数：420`；`assertion left == right failed: 默认布局下 421 张 TBM16 必须全都完全不透明  left: 420  right: 0`
  - （421 张里有 1 张 bit15 全 1，旧 A1 下也「不透明」；其余 420 张出现 alpha=0。）
- 还原 `Cargo.toml` SHA 校验一致；日志 `mutationB_fullscan.log`。**注意**：还原后因文件 mtime 早于变异期间的产物，cargo 曾复用旧构建（复跑出现 2 failed 假象）；touch 源文件后重跑恢复 36/17/1 全绿（`test_fmt_image_final.log`）。源码始终正确。

### 4.3 全量 desktop / 其它 crate / behavior_evidence

- `cargo test --offline -p desktop --bin desktop`（**第 6 次尝试 = 最终结果**，79s）：**1461 passed / 0 failed / 8 ignored**（基线 1438 passed / 8 ignored；通过数增加来自并行代理新增测试）。日志 `test_desktop_6.log`。**全绿。**
  - 过程记录（说明并行噪声，不是本改动的问题）：第 4 次得到 1455 passed / 3 failed / 8 ignored，3 条失败均为并行代理在改文件的瞬时 WIP，第 6 次前已被各自修复：`menu_enter_exit_animation_and_pqeff00_mask_alpha`（menu.rs:1852 `plan0.quads[0].alpha` 255 vs 0，rt-rat-scene 按 priority 重排四边形 docs/152；该路径只读 `Header::priority`）；`map_button_m5_visible_sprites_and_flag_predicates_match_show_slot`（`visible_sprites` 谓词 WIP）；`real_map_m4_fade_phase_timeline_alpha_and_input_gate`（Ready vs Armed，map 相位 WIP）。第 1-3 次分别被并行代理的瞬时编译错误挡住（map `visible_sprites` 参数数、adv `RatScene::sprites_for_eyecatch`、adv param_win `base_layer_order`）；第 5 次链接时 `LNK1104`（另一代理正运行同一 desktop 测试 exe，未杀任何进程）。第 6 次重跑通过。
  - map 的旧测试 `mod.rs:2541-2550`（旧 2206-2210）已由 map 代理改成显式 A1 复现 305303（注释「M5 更正：fmt-image 默认已改为原版 Rgb565」），不再拿默认当旧布局；map `decode_map_surface` 也改为显式 `Rgb565`。
- `cargo test --offline -p fmt-rat -p fmt-movie`：全绿（fmt-rat 20/5/3/3，fmt-movie 35/11/1/1）。
- `cargo test --offline -p rt-gfx`：143 + 4 passed。
- `cargo test --offline -p rt-rat-scene`：79 + 14 + 3 passed（当时快照）。
- `cargo test --offline -p desktop --test behavior_evidence --quiet`：**21 passed / 0 failed**（106s；只跑未改；无 missing）。
- `cargo test --offline -p fmt-image --no-default-features --features tbm16-rgb555`：lib 35 passed、real_data 15 passed/1 ignored、doctest 1（`#[cfg(feature="tbm16-rgb565")]` 的 2+2 个默认专属测试跳过；证明互斥 feature 切换仍可用）。
- `cargo test --offline -p fmt-image --no-default-features`（一个 feature 都不开）：lib 35 passed、real_data 15 passed/1 ignored、doctest 1 —— `DEFAULT` 安全回落到 `Rgb565`，不会悄悄变回 A1。
- 第 4 次之后只在 `DEFAULT` 加了「一个 feature 都不开时回落 Rgb565，只有显式 `tbm16-a1r5g5b5` 才回 A1」（默认构建语义不变）；fmt-image 的 36/17/1 与 desktop 的 1461/0/8 均为最终源码重跑结果。
- 日志：`_tmp/fix-fmt-image-tbm16-global/test_desktop_4.log`、`test_desktop_5.log`、`test_desktop_6.log`、`test_behavior_evidence.log`、`test_fmt_rat_movie.log`、`test_rt_gfx.log`、`test_rt_rat_scene.log`、`test_fmt_image_rgb555_feature.log`、`test_fmt_image_nofeatures.log`、`test_fmt_image_final2.log`。

---

## 5. 未做 / 边界 / 交接

1. **未启动任何游戏进程、未出 GPU 截图**：本任务只做纯内存解码，红线是禁止启动游戏；`GA_SHOT_DIR` 真机验收由主程/其它轮次负责。`docs/147` 已有 PMBASE 的 Rgb555 截图，与 Rgb565 只差 G≤4，画面一致。
2. **调用方注释过时**：`adv/bg.rs`、`adv/place.rs`、`map/mod.rs` 的文档注释里仍多处写「默认 A1R5G5B5 / 默认仍是 tbm16-a1r5g5b5」（map 代理已更新一部分）。行为不受影响；因跨代理写域未动。`map` 的 `decode_map_surface` 现已显式 Rgb565；`adv` bg/place 仍显式 Rgb555（正确但非最忠；可选后续改为默认/Rgb565）。
3. **docs/03 §10#1、docs/06 §4.1 旧结论**：仍写「真实布局 R5G5B5、下一步把 rgb555 改默认」。本文档是最终版：原版实际是 **D3DFMT_R5G6B5**，默认已改 `tbm16-rgb565`；`Rgb555` 仅保留作近似/对照。docs/03、docs/06 不在本代理写域，未改，请主程归档时加指针（或授权我改）。
4. **未做 header 自动判定**：数据证明全部 421 张 TBM16 同一格式（bit5 全 0，无 A1 资源），原版也只按 `colorBits` 选格式、不读 `status` 判定 alpha，因此不做自动检测。若将来发现 bit5=1 的数据，新默认 `Rgb565` 已会按真 6 位 G 正确解出；若真有带 alpha 的 TBM16，则只能用显式 `A1R5G5B5`（现有枚举是 docs/03 假设的位段，并非标准 D3DFMT_A1R5G5B5 的 14..10 位段；需要时另开）。
5. **原版 `status`/flags 的语义**（叠加模式 `&2` 已在 `Header::is_additive`，其它位）未在本文展开；与 TBM16 像素布局无关。D3D 运行时位深切换（`sub_620876D0` 探测 backbuffer / `CheckDeviceFormat` 路径）未接，纯解码层不模拟设备能力回退；若某设备不支持 R5G6B5，原版会加载失败（不是换成 A1）。
6. `fmt-image` 没有编码器，未新增；`.rs` 全部 LF（已用二进制检查 6 个改动文件）。
