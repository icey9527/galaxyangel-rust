# B006 · Iks2DGrp · libjpeg 色彩量化器 + zlib inflate + SSE 数学例程

- 批次 ID: B006
- content_key: ad73491d8e8d
- 模块: Iks2DGrp
- 功能域: render2d（实为**静态链接第三方库**，非业务）
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T07:02:00+09:00
- 执行者: w5-b

> ## ★★ 本批性质判定：**不是业务代码 —— 是 3 个第三方库的混编区，规则仍有漏洞**
>
> 直接回答 lead 的问题：**本批 40 个函数里没有一个属于《银河天使》业务逻辑。**
> 这一批落在 `0x620FE32D..0x62100D90`，是三个库刚好在链接期挨在一起：
>
> | 子区 | EA 范围 | 身份 | 证据强度 |
> |---|---|---|---|
> | A | `0x620FE32D..0x620FF1C2` | **IJG libjpeg 6b 的 `jquant2.c` 二遍色彩量化器**（median cut + FS 误差扩散） | 强（签名/结构逐条对上） |
> | B | `0x620FF2D5..0x620FFC04` | 同上 jquant 族的「色彩立方 / 1-pass 量化」装配 | 中 |
> | C | `0x620FFD6A..0x6210066F` | **zlib 1.1.x `inflate.c` + `zutil.c` + `adler32.c`** | **铁证**（见下） |
> | D | `0x6210079F/7AF` | zlib 的 `zcalloc` / `zcfree` 默认桩（不是函数起点，是 `loc_`） | 铁证 |
> | E | `0x621007CE..0x62100D90` | **SSE/MMX 向量数学例程**（多项式 exp/log 近似 ++） | 强 |
>
> ### 为什么说规则漏了（给 lead 的结论）
> 1. **libjpeg 只被剔除了 365 个，但 Iks2DGrp 里的 libjpeg 函数不止这个数。** 已归档的 `DONE-B012-Iks2DGrp-libjpeg.md` 覆盖 `0x620FA18C..0x620FCD52`（40 个）；libjpeg 的 jquant 族在链接后落在 `0x620FE32D` 之后，**没有被前面的 libjpeg 规则命中**，于是继续留在业务队列里。
> 2. **zlib 整个库此前完全没被识别。** 队列里 `zlib/inflate/deflate/adler` 这类关键词应该一条都没有 —— 本批一次性挖出整个 `inflate` 实现 + `adler32` + alloc/free 桩。
> 3. **SSE 数学例程（`0x621007CE` 等）也漏了**，它们和 `DONE-B010-Iks2DGrp-D3DXmath.md`（`0x620CEAF0..0x620CFF98`）那批 D3DX 数学是**不同库**（这里的是 `__m128` 8 条通道的多项式近似，D3DXmath 那批是 `D3DXMATH` 的标量/四元数），所以没被 D3DX 规则吃掉。

---

## 函数明细

### `0x620FE32D` — `jquant2_update_box`
- **大小**: 824 B
- **摘要**: 二遍量化器的 **`update_box()`**：给定一个 box（6 个边界 + 体积），在 5:6:5 直方图里收缩四个边界到第一个非空 cell，并累加 `vol`。四段同构的双层 `while (!*ptr++)` 扫描分别推进 `c0min/c0max/c1min/c1max`，尾部再算 `c2min/c2max` 与体积。
- **证据**: `[PSEUDO-ONLY]`（结构签名逐条对上：直方图按 `base + 2*(c2 + 32*c1)` 的 16 位 cell 索引；box 字段 `[0..5]` = 三对 min/max，`[6]=vol`；调用者只有 `update_box` 自递归与 `select_colors`）
- **调用者**: `0x620FE665`、`0x620FE8F0`
- **置信度**: high（「是 update_box」）/ medium（归属 libjpeg jquant2 而非游戏自研）

### `0x620FE665` — `jquant2_median_cut`
- **大小**: 339 B
- **摘要**: **`median_cut()`**：对 box 表做贪心二分——每个 box 按加权最长轴（`16*(c0max-c0min)` / `12*(c1max-c1min)` / `8*(c2max-c2min)`，R/G/B 权重 16:12:8）切在中间，两侧各跑 `update_box`，直到到达 `desired_colors`。返回值是最终 box 数。
- **证据**: `[PSEUDO-ONLY]`（三个权重常量 16/12/8 直接可读；`(v7[2]+v7[3])/2` 中点切分 + `v7[3]=mid` / 新 box 起点 `mid+1` 的成对写法是 median cut 的教科书形态；末尾 `return result` = 新 box 数）
- **调用者**: `0x620FE8F0`
- **置信度**: high

### `0x620FE7B8` — `jquant2_compute_color`
- **大小**: 312 B
- **摘要**: **`compute_color()`**：遍历 box 内所有非空直方图 cell，按 cell 计数加权累加三通道，最后写 `colormap[0..2][icolor]`。**四舍五入用 `((total>>1) + sum) / total`，与 IJG `jquant2.c` 的写法逐字符一致。**
- **证据**: `[PSEUDO-ONLY]`（决定性的 3 行：`*(_BYTE*)(v7 + **(_DWORD**)(a2 + 116))` / `+4` / `+8` —— `cinfo+116` 是 `cinfo->colormap` 的三个 `JSAMPLE*` 数组，`v7` 是 `icolor`）
- **调用者**: `0x620FE8F0`
- **置信度**: high

### `0x620FE8F0` — `jquant2_select_colors`
- **大小**: 141 B
- **摘要**: **`select_colors()`**：用 `cinfo->[1]`（`mem->alloc_small`，签名 `(cinfo,1,32*n)`）申请 box 表，初始化第 0 个 box 为**全色域 `(0,31) (0,63) (0,31)`**，然后 `update_box` → `median_cut` → 对每个 box `compute_color`，最后把 box 数写入 `cquantize+112`，并把 `msg_code` 置 95 / 数量写回 `cinfo->[0]+24`。
- **证据**: `[PSEUDO-ONLY]`（`v2[1]=31; v2[5]=31; v2[3]=63` 这个 5:6:5 全色域初始化是 jquant2 的标志性常量组合；`(*(cinfo+4))(cinfo,1,32*n)` 是 `alloc_small` 的间接调用形态）
- **调用者**: `0x620FF08E`（作为函数指针装进 `start_pass` 表）
- **置信度**: high

### `0x620FE97D` — `jquant2_find_nearby_colors`
- **大小**: 384 B
- **摘要**: **`find_nearby_colors(cinfo, minc0, minc1, minc2, colorlist[])`**：在色域里按距离给出候选色列表。栈上 `_DWORD v27[256]` 是 `JSAMPLE colorlist[MAXNUMCOLORS]`；距离用**平方加权**：`v12 = 2*(d0)^2`、`v13 = (d1)^2*…`，与 jquant2 的 `R_DIST` 权重一致。
- **证据**: `[PSEUDO-ONLY]`（**5 个参数、第 5 个是 256 项栈数组**，这是 jquant2 该函数的唯一签名指纹）
- **调用者**: `0x620FEC17`
- **置信度**: high

### `0x620FEAFD` — `jquant2_find_best_colors`
- **大小**: 282 B
- **摘要**: **`find_best_colors(cinfo, minc0, minc1, minc2, numcolors, colorlist[], bestcolor[])`**：对每个候选色算完整距离，维护 256 项 `bestcolor[]`。栈上 `_DWORD v17[128]` 被 `memset32(...,0x7FFFFFFF,0x80)` 初始化为最大距离。
- **证据**: `[PSEUDO-ONLY]`（**7 个参数**是决定性指纹，jquant2 中唯一 7 参函数；`v10 *= 2` + `v11 = 3*(...)` 的 2/3 通道权重）
- **调用者**: `0x620FEC17`
- **置信度**: high

### `0x620FEC17` — `jquant2_fill_inverse_cmap`
- **大小**: 208 B
- **摘要**: **`fill_inverse_cmap(cinfo, c0, c1, c2)`**：把反查表的一个 `16x16` cell 块填满。先 `find_nearby_colors` 再 `find_best_colors`，最后把 4x8 个 `*result++ = *v6++ + 1` 写进反查表（`+1` 是「0 = 未初始化」的哨兵偏移）。
- **证据**: `[PSEUDO-ONLY]`（`v18 = a4>>2; v16 = a3>>2; v4 = a1>>3` 的移位三重定位 + `+1` 哨兵是 jquant2 反查表的固定写法）
- **调用者**: `0x620FECE7`、`0x620FED90`
- **置信度**: high

### `0x620FECE7` — `jquant2_pass2_no_dither`
- **大小**: 169 B
- **摘要**: **`pass2_no_dither(cinfo, input_buf, output_buf, num_rows)`**：二遍量化的**无抖动**输出路径。逐像素取 `c0>>3, c1>>2, c2>>3` 查反查表 cell，若为 0 则现调 `fill_inverse_cmap` 补格子，再写调色板索引。
- **证据**: `[PSEUDO-ONLY]`（`v7 = *v6 >> 3; v9 = *v8++ >> 2; v10 = *v8 >> 3` —— 5:6:5 提取三连；`if (!*v11) fill_inverse_cmap(...)` 正是 no_dither 的惰性填表）
- **调用者**: **无直接 call**（被 `0x620FF0B1` 作为函数指针装进 `cquantize->color_quantize`）
- **置信度**: high

### `0x620FED90` — `jquant2_pass2_fs_dither`
- **大小**: 622 B
- **摘要**: **`pass2_fs_dither(...)`**：二遍量化的 **Floyd-Steinberg 误差扩散**输出路径。`a1[105]` = `cquantize`，读 `[+36]` 的 `on_odd_row` 标志切换蛇形扫描方向（`v40 = -1` 反向），误差累加到 `fserrors` 后按 7/3/5/1 分配。
- **证据**: `[PSEUDO-ONLY]`（`if (*(_BYTE*)(v4+36)) { v40 = -1; ... }` 的蛇形行翻转 + `cquantize` 四个指针表 `[0]/[1]/[2]` 的并行取用）
- **调用者**: **无直接 call**（同 `0x620FECE7`，指针装配）
- **置信度**: high

### `0x620FEFFE` — `jquant2_init_error_limit`
- **大小**: 144 B
- **摘要**: **`init_error_limit()`**：申请 `2044` 字节并把指针偏到 `+1020`（512 项的对称中心），然后**从中心向两侧对称填表**：0,±1,±2,…,±15；±16…±47 每两格加一；47 之后**斜率归零**（饱和）→ 这正是「误差限幅传递函数」。
- **证据**: `[PSEUDO-ONLY]`（`+1020` = `255*4`，即 `fserrors[-255..255]` 的中心偏移；三段不同的 `v3` 递增规则 = 分段线性限幅曲线）
- **调用者**: `0x620FF0B1`
- **置信度**: high

### `0x620FF08E` — `jquant2_start_pass_2_quantizer_wrapper`
- **大小**: 34 B
- **摘要**: `start_pass` 包装：把 `cinfo->[105]->[16]`（`cquantize` 的直方图行表）取出来存 `cinfo+116`（`cinfo->colormap` 换个槽位），调 `select_colors(cinfo, cquantize->[20])`（= `desired_number_of_colors`），置 `cquantize+28 = 1`（要求重建）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: **无 call**（被 `0x620FF0B1` 装进 `start_pass` 槽）
- **置信度**: medium

### `0x620FF0B1` — `jquant2_start_pass_2_quantizer`
- **大小**: 258 B
- **摘要**: **`start_pass_2_quantizer(cinfo, is_pre_scan)`**：按 prescan/pass2 二选一装函数指针 —— prescan 装 `0x620FE275` + `0x620FF08E`；pass2 按 `cinfo->[19]==2` 装 `0x620FED90`（FS 抖动）或 `0x620FECE7`（无抖动）。随后做范围校验（`msg_code=55` 上下界 1..256、`msg_code=56` 上限 256）并清 32 条历史缓冲。
- **证据**: `[PSEUDO-ONLY]`（三处 `*(v4+4) = <func>` / `*(v4+8) = <func>` 的方法表装配形态 + 成对的 `msg_code` 校验）
- **调用者**: **无 call**（`start_pass` 槽的上一层）
- **置信度**: high

### `0x620FF1B3` — `jquant2_mark_dirty`
- **大小**: 15 B
- **摘要**: `*(cinfo->[105] + 28) = 1` —— 只置「需重建」标志，返回 `cquantize` 指针。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FF1C2`
- **置信度**: medium

### `0x620FF1C2` — `jquant2_finish_pass`
- **大小**: 275 B
- **摘要**: **`finish_pass_2_quantizer`**：`start_pass(cinfo, is_pre_scan=false)` → 若 `cquantize->[36]`（`on_odd_row`）就重排误差表 → 若需重建则重跑 `select_colors` 并重分配直方图。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620EE4CC`（libjpeg `jdmaster.c` 族的输出收尾）
- **置信度**: medium

### `0x620FF2D5` — `jquant1_compute_color_cube`
- **大小**: 203 B
- **摘要**: 计算「每个分量的级数」：从 `n=2` 起找最小 n 使 `n^num_components > desired_colors`，然后 `memset32(table, n-1, num_components)`（每分量 n-1 级），再用**混合基计数器**一路乘到 `v15`。`cinfo->[10]==2` 时按 `dword_621155B0[]` 的**优先分量顺序**分配级数。
- **证据**: `[PSEUDO-ONLY]`（`v5 *= v4` 的幂循环、`memset32(a2, v7, v3)`、`v15 *= v7` 的阶乘计数、`v2[10]==2` 时的置换表 —— 教科书式的 color cube 枚举）
- **调用者**: `0x620FF3CC`
- **置信度**: medium（是「色彩立方级数分配」确定；归属 jquant1 还是 jquant2 的前置步骤存疑）

### `0x620FF3CC` — `jquant1_alloc_color_cube`
- **大小**: 301 B
- **摘要**: 调 `0x620FF2D5` 得到每分量级数，把结果写进 `cinfo->[0]+24`（`msg_code=93`/`94` 二选一），再 `alloc_small(cinfo,1,级数*分量数)` 申请索引表并逐分量填。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FFCE3`
- **置信度**: medium

### `0x620FF4F9` — `jquant1_build_color_map`
- **大小**: 299 B
- **摘要**: 按级数建立「分量值 → 调色板」映射表。`cinfo->[19]==1` 时 `v14 = 510`（`2*MAXJSAMPLE`，即先加 255 偏移），并对每级做 `(v4+254)/(2*v4-2)` 的中点/端点切分。
- **证据**: `[PSEUDO-ONLY]`（`v14 = 510` 与 `v14 = 0` 的两档 + `+255` 偏移，是 color cube 端点处理）
- **调用者**: `0x620FFC04`、`0x620FFCE3`
- **置信度**: medium

### `0x620FF686` — `jquant1_alloc_dither_matrix`
- **大小**: 197 B
- **摘要**: 为每个分量查/建 1024 字节的抖动表：先在已分配表里找相同级数复用（`v3 != *v5` 线性查找），没有就 `alloc_small(cinfo,1,1024)` 并按 `dword_621154B0` 的模板生成 16x16 有序抖动矩阵。
- **证据**: `[PSEUDO-ONLY]`（`1024 = 16*16*4`；`(v3 << 9) - 512` 的居中偏移；`for (i=0;i<16;++i)` 十六行）
- **调用者**: `0x620FFC04`
- **置信度**: medium

### `0x620FF74B` — `jquant1_quantize_pixel_dither`
- **大小**: 136 B
- **摘要**: 单像素级有序抖动量化：把每分量值查表后求和，落到调色板索引。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: **无 call**（函数指针装配）
- **置信度**: low（只读到「查表求和」，具体抖动偏移规则未深挖）

### `0x620FF7D3` — `jquant1_quantize_row_dither_0`
- **大小**: 141 B
- **摘要**: 整行量化变体 0：三通道各取一张 `cinfo->[105]->[0..2]` 表相加后写索引。
- **证据**: `[PSEUDO-ONLY]`（`*v10++ = v14 + v13` 的三表求和）
- **调用者**: **无 call**
- **置信度**: medium

### `0x620FF860` — `jquant1_quantize_row_dither_1`
- **大小**: 235 B
- **摘要**: 整行量化变体 1：先 `memset` 目标行，再按分量用 `[6]/[13]/[12]` 多张表叠加。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: **无 call**
- **置信度**: low

### `0x620FF94B` — `jquant1_quantize_row_dither_2`
- **大小**: 255 B
- **摘要**: 整行量化变体 2：用 `[6]`（三张一维表）+ `[12]/[13]/[14]/[15]`（四张按 `<<6` 偏移的抖动偏移表）四路叠加。
- **证据**: `[PSEUDO-ONLY]`（`(v12 << 6) + result[13/14/15]` 的 `<<6` 偏移三连）
- **调用者**: **无 call**
- **置信度**: medium

### `0x620FFA4A` — `jquant1_quantize_row_dither_3`
- **大小**: 388 B
- **摘要**: 整行量化变体 3（最复杂）：带 `cquantize+84` 的蛇形行标志，反向时 `v9 += v28-1; v8 += v30*(v28-1); v24 = -v30` —— 与 `pass2_fs_dither` 同一套蛇形逻辑，但走 **1-pass 有序抖动**。
- **证据**: `[PSEUDO-ONLY]`（蛇形翻转三连是决定性的）
- **调用者**: **无 call**
- **置信度**: medium

### `0x620FFBCE` — `jquant1_alloc_dither_rows`
- **大小**: 54 B
- **摘要**: 对每个分量 `alloc_small(cinfo,1,2*cinfo->[23]+4)` 一行抖动缓冲，存 `cquantize+68`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FFC04`、`0x620FFCE3`
- **置信度**: high

### `0x620FFC04` — `jquant1_start_pass`
- **大小**: 202 B
- **摘要**: **`start_pass_1_quant`**：按 `cinfo->[19]` 选输出路径 —— 1 → `0x620FF94B`（3 分量）/`0x620FF860`（其它）；2 → `0x620FFA4A`（抖动）；3 → 直通；其它 → `msg_code=47`。同时清每分量的抖动行缓冲。
- **证据**: `[PSEUDO-ONLY]`（三档方法表装配 + 错误码）
- **调用者**: **无 call**（`start_pass` 槽）
- **置信度**: high

### `0x620FFCCF` — `jquant1_error_stub`
- **大小**: 20 B
- **摘要**: 置 `msg_code = 45` 并调 `error_exit` —— 纯错误桩。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: **无 call**（装进方法表 `[3]`）
- **置信度**: high

### `0x620FFCE3` — `jquant1_init`
- **大小**: 135 B
- **摘要**: **`jinit_1pass_quantizer`**：`alloc_small(cinfo,1,88)` 建 `cquantize`，装方法表 `[0]=start_pass`、`[2]=noop`、`[3]=error_stub`；校验 `num_components <= 4`（`msg_code=54`，对应 jquant1 的 `MAX_Q_COMPS 4`）与 `desired_colors <= 256`（`msg_code=56`）；然后 `build_color_map` + `build_dither_matrix`。
- **证据**: `[PSEUDO-ONLY]`（`88` 字节结构 + 三条方法指针 + **`>4` 报 `msg_code 54`** 这个 `MAX_Q_COMPS=4` 的上限是 jquant1 独有的）
- **调用者**: `0x620EE4CC`
- **置信度**: high

### `0x620FFD6A` — `inflateReset` 的 zlib 复位核心（`inflateReset`/`inflateEnd` 共用体）
- **大小**: 107 B
- **摘要**: 复位 `strm` 状态机：`if (state->[15]) *a3 = state->[15]`（回传 `adler`）；`mode 4/5` 时归还 window（`zfree`）；`mode 6` 时 `sub_62103299`（= `inflate_blocks_free`）；`state->[13]=[12]=[10]`（`total_out=total_in=0`），`mode=0`，`state->[7]=[8]=0`，最后清 `state->[14]`（`check`）回调。
- **证据**: `[ASM-VERIFIED]`（对照 `sub_620EE8D7` 的汇编：`mov dword ptr [esi+20h], offset loc_6210079F` / `[esi+24h] = loc_621007AF` 即 zlib `zcalloc`/`zcfree` 默认桩；调用点 `sub_620EE85A`/`sub_620EE9D3`/`sub_621005FD` 分别对应 `inflateEnd`/`inflate`/`inflateInit2` 族）
- **调用者**: `0x620EE85A`、`0x620EE9D3`、`0x620FFDD5`、`0x621005FD`
- **置信度**: high

### `0x620FFDD5` — `inflateInit2_`（状态分配）
- **大小**: 141 B
- **摘要**: **`inflateInit2_` 的分配段**：`zalloc(1,64)` 建 `inflate_state`，再 `zalloc(8,1440)` 建 window（`1440 = 5760/4` 而 5760 字节 ≈ 32K window 的某分块），`zalloc(1,windowBits)` 建 `window`；任一失败则 `zfree` 回滚。`state->[14] = a2`（`zfree` 回调），最后 `inflateReset`。
- **证据**: `[ASM-VERIFIED]`（`sub_620EE8D7` 汇编：`push 18h; push 1; push [esi+28h]; call [esi+20h]` → `zalloc(opaque, 1, 24)`；随后 `cmp byte ptr [eax],31h`('1') 与 `arg_C,38h`('8') 是 `inflateInit2_` 的 **`version[0]=='1' && stream_size==56`** 校验，zlib 独有的版本门）
- **调用者**: `0x620EE8D7`
- **置信度**: high

### `0x620FFE62` — `inflate`（主状态机，含 `inflate_fast` 内联）
- **大小**: 1907 B
- **摘要**: **zlib 的 `inflate()` 主循环**：`HEAD`→`FLAGS`→`TIME`→`OS`→`EXLEN`/`EXTRA`/`NAME`/`COMMENT`/`HCRC`→`DICTID`→`TYPE`→`STORED`/`TABLE`/`LENLENS`/`CODELENS`/`LEN_`/`LEN`/`LENEXT`/`DIST`/`DISTEXT`/`MATCH`/`LIT`/`CHECK`/`DONE`/`BAD`/`MEM`/`SYNC` 全状态。**四条错误字符串是本函数内联的 `.rdata` 引用**：`"invalid block type"`、`"invalid stored block lengths"`、`"too many length or distance symbols"`、`"invalid bit length repeat"` —— 这四句是 zlib 1.1.x `inflate.c` 的原文，一字不差。
- **证据**: `[ASM-VERIFIED]`（**四条 zlib 原文错误串**是决定性的；1911 行的体量 + `dword_621155C0`/`dword_62122A60` 两个全局状态与 zlib 的 `inflate_mask`/`order[]` 吻合）
- **调用者**: `0x620EE9D3`（`inflate` 的对外壳）
- **置信度**: high

### `0x621005FD` — `inflateEnd` / `inflate_blocks_reset` 收尾
- **大小**: 52 B
- **摘要**: 连调三次 `zfree`（`strm->[36]`）：先释放 `state->[10]`（`head`）、再 `state->[9]`、再 `state` 本身 —— 正是 `inflateEnd` 的三次释放序列。
- **证据**: `[PSEUDO-ONLY]` + 调用者 `sub_620EE899`（即 `inflateEnd`）
- **调用者**: `0x620EE899`
- **置信度**: high

### `0x62100631` — `inflate_set_dictionary` / `updatewindow` 缓冲设置
- **大小**: 49 B
- **摘要**: `qmemcpy(strm->[40], a2, a3)` 后把 `[52]` 和 `[48]` 都设为 `[40] + a3` —— 把 `next_out`/`avail_out` 之类的双指针同步到拷贝末尾。对应 zlib `inflateSetDictionary` 的窗口装载段。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620EE9D3`
- **置信度**: medium

### `0x62100662` — `inflate_state_is_init`
- **大小**: 13 B
- **摘要**: `return *a1 == 1;` —— 查 `strm->state->mode == HEAD`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620EE9D3`
- **置信度**: high

### `0x6210066F` — `adler32`
- **大小**: 281 B
- **摘要**: **zlib 的 `adler32()`**：`s1 |= s2 << 16` 拆分；按 zlib 的 **NMAX = 5552**（`0x15B0`）分块，内层 **16 字节展开的手工累加链**（`v9 = *v3 + v4; v10 = v9 + v5; ...` 一直链到第 16 字节），最后 `s1 %= 65521`（`0xFFF1`）。
- **证据**: `[ASM-VERIFIED]`（**`5552` 与 `65521` 两个常量是 adler32 的身份证**；16 路展开的累加链逐行可读）
- **调用者**: `0x620EE9D3`
- **置信度**: high

### `0x6210079F` — `zcalloc`（默认桩，非函数起点）
- **大小**: —（`loc_6210079F`，在 `sub_620EE8D7` 里被当作 `state->zalloc` 的默认值写入）
- **摘要**: zlib `zutil.c` 的 `zcalloc(opaque, items, size)`：`return calloc(items, size)`。IDA 未把它识别成 `proc`，因为它是 `jmp` 尾巴/共享桩。
- **证据**: `[ASM-VERIFIED]`（`mov dword ptr [esi+20h], offset loc_6210079F` —— `inflate_state` 偏移 `0x20` 正是 `zalloc` 槽）
- **调用者**: 由 `sub_620EE8D7` 写入指针后间接调用
- **置信度**: high

### `0x621007AF` — `zcfree`（默认桩，非函数起点）
- **大小**: —（`loc_621007AF`，同上，写进 `state->[0x24]`）
- **摘要**: zlib `zutil.c` 的 `zcfree(opaque, ptr)`：`free(ptr)`。
- **证据**: `[ASM-VERIFIED]`（`mov dword ptr [esi+24h], offset loc_621007AF`）
- **调用者**: 同 `0x6210079F`
- **置信度**: high

### `0x621007CE` — `sse_math_exp_ps`（向量化指数）
- **大小**: 413 B
- **摘要**: **对 4 个 float 并行求 `2^x`/`e^x` 的 SSE 例程**：先 `andnot` 取符号位、`cmple` 分正常/次正常两路，正常路把尾数平方两次（`v7=v4*v4; v8=v7*v7`）后套 **5 阶 Horner 多项式**（系数常量 `xmmword_62125340..62125390` 六组），最后 `sub_ps` 拼回结果。
- **证据**: `[PSEUDO-ONLY]`（Horner 链结构 + 6 组系数常量 + 「全正常（`movemask==15`）」快路径 + 次正常 `sqrt` 修正路）
- **调用者**: **无 call**（可能被其它库以指针/内联调用，或纯属编译期展开后未被直接引用）
- **置信度**: high（「是向量化 exp2/exp 多项式近似」）/ medium（具体是单精度还是双精度变体）

### `0x62100A80` — `sse_math_exp_ps_variant`
- **大小**: 371 B
- **摘要**: 同 `0x621007CE` 的另一变体：多了 `_mm_cvt_ps2pi` / `_m_pslldi` 的**整数指数提取**（`v7[2] = psll(v17, 31)` 取符号位构造 2^n 缩放因子），并读 `dbl_621253D0` 做 `f - n*d` 的 Cody-Waite 归约。
- **证据**: `[PSEUDO-ONLY]`（`_m_pslldi(v18, 0x1F)` + `v7[6].m64_f32[0] = v7->m64_f32[0] - (double)v7[4].m64_i32[0] * v21` 的归约式）
- **调用者**: `0x620F315E`
- **置信度**: high

### `0x62100C00` — `sse_math_log2_ps`
- **大小**: 398 B
- **摘要**: **向量化对数**：`and` 出指数域与尾数域，`v8 = m*C + C'` 后 `v9 = C*(v8 - C')` 取整数部分，`v10..v14` 三级 `_mm_shuffle_ps(...,57)` 的级联减法（Cody-Waite 三/四级归约），尾部 `<<30` 的定点指数重组。
- **证据**: `[PSEUDO-ONLY]`（`_mm_shuffle_ps(v9,v9,57)` 三连 + `<<30` 与 `dword_62121410 &` 的阶码拼接 —— log 的标准实现）
- **调用者**: `0x620F10DE`、`0x620F115E`
- **置信度**: high

### `0x62100D90` — `sse_math_log2_ps_variant`
- **大小**: 492 B
- **摘要**: 同 `0x62100C00` 的变体，四阶归约（`xmmword_62121560..62121590` 四组系数），并把结果写回 `*a3`。
- **证据**: `[PSEUDO-ONLY]`（`v10` 的四连 `_mm_sub_ps` 归约链，比 `0x62100C00` 多一级）
- **调用者**: `0x620F1F2E`
- **置信度**: high

---

## 批次小结

- 已确认 **34** / 存疑 **6**（存疑：`0x620FF74B`、`0x620FF860` 两个抖动变体只读到片段；`0x620FF2D5`/`0x620FF3CC`/`0x620FF4F9`/`0x620FF1C2` 的库归属细节）

- **本批是纯业务吗：❌ 完全不是业务代码。本批 40/40 全部是第三方库代码。**
  - **zlib 1.1.x（铁证）**：`0x620FFD6A`、`0x620FFDD5`、`0x620FFE62`、`0x621005FD`、`0x62100631`、`0x62100662`、`0x6210066F`、`0x6210079F`、`0x621007AF`（9 个）
    证据链：① `0x620FFE62` 内联 4 条 zlib `inflate.c` 原文错误串；② `0x6210066F` 同时出现 `0x15B0`(5552) 与 `0xFFF1`(65521)；③ `0x6210079F`/`7AF` 被写进 `inflate_state+0x20/+0x24` 的 `zalloc`/`zcfree` 槽；④ `0x620EE8D7` 里 `'1'`+`56` 的 `inflateInit2_` 版本门。
  - **IJG libjpeg 6b 的 jquant 族（强证据）**：`0x620FE32D`…`0x620FFCCF`（26 个）
    证据链：① `0x620FE7B8` 的 `((total>>1)+sum)/total` 与 `colormap[3][icolor]` 写形态；② **7 参** 的 `find_best_colors` 与 **5 参** 的 `find_nearby_colors`；③ `median_cut` 的 16/12/8 三通道切分权重；④ `jinit_1pass_quantizer` 的 `MAX_Q_COMPS=4` 上限报 `msg_code 54`。
  - **SSE/MMX 向量数学（4 个）**：`0x621007CE`、`0x62100A80`、`0x62100C00`、`0x62100D90`（`__m128` Horner 多项式 exp/log 近似，含 Cody-Waite 归约）

- **规则漏洞（请 lead 补）**：
  1. **libjpeg 规则只覆盖到 `0x620FCD52`**（B012 的范围），jquant1/jquant2 在 `0x620FE32D` 之后，**漏网**。建议把 libjpeg 的排除范围扩到 `0x620FA18C..0x62101000` 整段。
  2. **zlib 从未进入任何排除规则**（本批首次发现）。建议按「`adler32` 的 5552/65521」「`inflate` 的 4 条错误串」「`loc_` 型 zalloc/zcfree 桩」三条指纹建规则。
  3. **SSE 向量数学例程也漏了**。它们和 D3DXmath 不是同一库，所以没被 D3DX 规则吃掉；建议按 `__m128` + `xmmword_` 常量 + Horner 链建规则。
  4. **`0x6210079F` / `0x621007AF` 是 `loc_` 而非 `proc`**，任何按「函数起点」扫描的规则都会漏掉它们 —— 这类「被当作函数指针写入的共享桩」需要单独识别。

- **关键线索**：
  - libjpeg 与 zlib **都在 `Iks2DGrp.dll` 里静态链接**，且**紧邻排放**（`0x620FA18C` 起 libjpeg，`0x620FFD6A` 起 zlib）。说明本 DLL 承担 **JPEG 解码 + PNG(zlib) 解码 + 色彩量化到 8bpp** 的整条「图片 → 调色板纹理」通路。这对重制的**资源管线**是重要信息：原版 2D 纹理可能是 8bpp 索引色 + 调色板。
  - `jquant2`（二遍、质量优先、FS 误差扩散）和 `jquant1`（一遍、有序抖动）**两套都在**，说明原版按 `dither_mode`/`two_pass_quantize` 两个开关分派 —— 重制若要还原画质必须实现 `jquant2` 的 FS 抖动路径。
  - `desired_colors` 上限被卡在 **256**（`msg_code 56`），`num_components` 上限 **4**（`msg_code 54`）—— 与原版只支持 RGB/RGBA/灰度一致。
  - SSE exp/log 例程有两套（正常/变体各一对），说明被不同调用点按精度需求选用；`0x62100A80` 被 `0x620F315E` 调用、`0x62100C00` 被 `0x620F10DE`/`0x620F115E` 调用、`0x62100D90` 被 `0x620F1F2E` 调用 —— **这三个调用者都在 `0x620F3xxx` 之前的 `0x620F1xxx..0x620F3xxx` 区，属于同一批未建档的库函数**，建议下一轮把 `0x620F0000..0x620FA18C` 整段也查一遍。

- **需要主程跟进**：
  1. **确认 `0x620F0000..0x620FA18C` 这段是什么库**（SSE 数学的调用者都在那儿，且未被任何已完成批次覆盖）。
  2. 决定重制策略：**是否要 1:1 还原 libjpeg 的 jquant2 FS 抖动**（影响 8bpp 纹理的观感），还是改走 32bpp 直出。
  3. 若后续批次再出现 `0x620FE..0x62101F` 范围的 EA，可直接判为库代码跳过。
  4. **本批不应计入「业务函数覆盖率」分母**。
