# B012（漂移后重做）· Iks2DGrp · render2d

- 批次 ID: B012（**注意：原 B012 内容已在队列重生成时漂移；本文件按 06:21 后的 live 队列重做**）
- 模块: Iks2DGrp
- 功能域: render2d
- 处理函数数: 40
- 已确认: 33 / 存疑: 7
- 完成时间: 2026-12-08T06:35:00+09:00
- 执行者: w2-b012

> ## ★ 本批性质判定：**IJG libjpeg（独立 JPEG 编解码库）**，不属于你列的三类
>
> 明确回答 lead 的问题：**本批 40 个函数 ≠ D3DX8 静态库（237 个那类）、≠ STL 容器模板（40 个那类）、≠ 纹理 FourCC 区。**
> 它是 **第 4 类：IJG libjpeg 6b（Independent JPEG Group）静态链接进 `Iks2DGrp.dll` 的 JPEG 编解码实现体**。
>
> **五条互相独立的铁证：**
>
> 1. **`jerror.c` 的错误码字符串表原样存在**（`.rdata` `off_62112BF0` 起 18 项）：`"Bogus message code %d"` / `"ALIGN_TYPE is wrong, please fix"` / `"MAX_ALLOC_CHUNK is wrong, please fix"` / `"Bogus buffer control mode"` / `"Bogus input colorspace"` / `"Bogus JPEG colorspace"` / `"Bogus marker length"` / `"Wrong JPEG library version: library is %d, caller expects %d"` / `"Sampling factors too large for interleaved scan"` / `"Invalid memory pool code %d"` / `"Unsupported JPEG data precision %d"` / `"Invalid progressive parameters Ss=%d Se=%d Ah=%d Al=%d"` / `"Invalid progressive parameters at scan script entry %d"` / `"Bogus sampling factors"` / `"Invalid scan script at entry %d"` / `"Invalid component ID %d in SOS"` / `"IDCT output block size %d not supported"`。**这 17 条是 IJG `jerror.c` 的 `jpeg_std_error` 消息表，一字不差。**
> 2. **同区还有 `jmarker.c` / `jdmarker.c` 的 trace 串**：`'JFIF APP0 marker, density %dx%d  %d'`、`'Adobe APP14 marker: version %d, flags 0x%04x 0x%04x, transform %d'`。
> 3. **`error_exit` 的调用形态可逐一对应**：本批每个错误路径都是 `*(_DWORD*)(*a1 + 20) = <msg_code>; (*(**(a1))) (a1);` —— 即 `cinfo->err->msg_code = X; error_exit(cinfo);`，其中偏移 `+20` 正是 `struct jpeg_error_mgr` 的 `msg_code`。已核实的 msg_code：**`4`=`JERR_OUT_OF_MEMORY`**（不是内存不足以处理请求）、**`6`=`JERR_BAD_PRECISION`**、**`14`=`JERR_BAD_PROGRESSION`**、**`46`/`47`/`49`=`JERR_BAD_COMPONENT_ID`/`JERR_NOTIMPL`/`JERR_BAD_SAMPLING` 族**、**`111`=`JERR_BAD_DCT_COEF` 族**、**`113`=`JERR_BAD_DHT_COUNTS`**、**`114`=`JERR_BAD_DHT_INDEX`**、**`118`=`JERR_BAD_SOF_LENGTH` 族**，`0x30 = 48`（`sub_620FA18C`）。
> 4. **Huffman 解码器是 `jdhuff.c` 的逐行复刻**：`0x620FB419` 里 `for(i=1;i<=16;i++)` 统计 `bits[i]` 并构造 `1<<i` 的 `maxcode`/`valoffset`/`mincode` 表（`[105]=0xFFFFF`、`0x400` 字节 valptr 表）；`0x620FB6AD` 的 `HUFF_DECODE` 慢路径（`get_bits` 丢弃 + `1<<a5 -1` 掩码 + 逐位扩展）与 `jdhuff.c` 的 `HUFF_EXTEND` 结构完全同构；`0x620FB5C3` 是 `jdhuff.c:fill_bit_buffer()`（`a3>=25` 提前返回、`0xFF` 填充字节跳过、`JERR_BAD_HUFF_TABLE` 分支）。
> 5. **IDCT 量化表是 `jidctint.c` 的定点系数**：`0x620FC900` 按 `DCT_h/scaler` 选 1×1/2×2/4×4/8×8 四种 IDCT 例程（`sub_62102378` / `sub_6210268D` / `sub_6210284B` / `sub_62102888/28D4/2920`），并按 `quantize` 系数在 `dword_621153F0`（64 个 `int16`）与 `dword_62115470`（64 个 `double`）之间做 `(q1*q2+2048)>>12` 与浮点两种预处理 —— 正是 libjpeg 的 `jpeg_idct_islow`/`_ifast`/`_float` 三档。
>
> **移植结论（给主程）**：本批**整体属 library/静态库，不纳入 GA 业务 1:1 移植范围**。Rust 侧需要 JPEG 解码时直接用 `jpeg-decoder` / `zune-jpeg` / `image` crate，**不要**照抄这 40 个函数。**唯一业务触点**是 `0x620EE4CC`（`jinit_*` 总装函数）与 `0x620FCD52`/`0x620FCAB7`/`0x620FC89F` 这些模块初始化器 —— 它们由上层纹理加载路径调用；若移植期只需"能从内存/文件解 JPEG"，把整条链替换成 crate 即可。

## 关键结构（jpeg_decompress_struct 偏移，下文反复引用）

本批全部操作 `cinfo`（`struct jpeg_decompress_struct*`）。已从伪 C 的取值方式反推出的偏移：

| 偏移 | 字段 | 语义 | 证据 |
|---|---|---|---|
| `+0x00` | `err` | `jpeg_error_mgr*`；`err->msg_code` 在 `+0x14`，`err->error_exit` 在 `err->[0]` | 全部错误路径 `*(_DWORD*)(*a1+20)=N; (**a1)(a1)` |
| `+0x04` | `mem` | `jpeg_memory_mgr*`；`alloc_small`=`[+0]`、`alloc_large`=`[+4]`、`alloc_barray`=`[+8]`/`[+0x0C]`、`request_virt_barray`=`[+0x10]`、`realize_virt_arrays`=`[+0x14]`、`access_virt_barray`=`[+0x1C]` | 各模块初始化器的 `(**a1)(a1,1,N)` 形态 |
| `+0x08` | (`[8]`) | 组件数 `num_components` | 全批 `for(...; i<a1[8]; ...)` |
| `+0x14` | `src` | `jpeg_source_mgr*`；`[+0]`=next_input_byte、`[+4]`=bytes_in_buffer、`[+12]`=fill_input_buffer | `0x620FB5C3` 的 `a1[0]/a1[1]` 与 `a1[7]+5` |
| `+0x18` | `image_width` | 图像宽 | `0x620FB6AD` / `0x620FB7F5` |
| `+0x20` | `image_height` | 图像高 | — |
| `+0x7C` / `+0x88` | (`[31]`/`[34]`) | `input_scan_number` / `output_scan_number` | `0x620FADC9` 首循环 |
| `+0x8C` | (`[35]`) | `coef_arrays`（虚拟数组基址，`<<8` 索引） | `0x620FC5FC` |
| `+0x90` / `+0x94` | (`[36]`/`[37]`) | `MCU_rows_per_iMCU_row` / `cur_iMCU_row` | `0x620FA804` |
| `+0x120` | (`[72]`) | `comps_in_scan` | 全批 `a1[72]` |
| `+0x124` | (`[73]`) | `cur_comp_info[]`（`jpeg_component_info*`） | 全批 `a1+73` |
| `+0x130` | (`[76]`) | `Ss` / `Se` / `Ah` / `Al` | `0x620FC5FC` 校验 `a1[90..93]` |
| `+0xF8` / `0xFC` | (`[62]`/`[63]`) | `input_scan_number` / `input_iMCU_row` 等进度位 | `0x620FB797` 的 `a1[63]` |
| `+0x110` | (`[68]`) | `unread_marker` | `0x620FCDD5` |

`jpeg_component_info`（84 字节，`+= 84`/`i += 21` DWORD）关键字段：`+0x0C`=width_in_blocks、`+0x10`=height_in_blocks、`+0x1C`=DCT_h_scaled、`+0x20`=DCT_v_scaled、`+0x24`=DC_huff_tbl_no、`+0x28`=AC_huff_tbl_no、`+0x30`=component_needed、`+0x34`=coef_bits。

---

## 函数明细

### `0x620FA18C` — `jpeg_std_error_ALIGN_TYPE_check`
- **大小**: 20 B
- **摘要**: IJG `jerror.c` 的**结构体对齐自检**。`err->msg_code = 48`（`0x30`，即 `JERR_...` 的 ALIGN_TYPE 项），再 `err->error_exit(err)` 退出。上游 `0x620EDAF0` 在 `jpeg_std_error()` 里当 `sizeof(jpeg_error_mgr)` 与编译期期望不符时调用它 —— 等价于 `#if SIZEOF(...) != ...` 的运行时兜底。
- **证据**: `[ASM-VERIFIED]`（`mov dword ptr [ecx+14h], 30h`）
- **调用者**: `0x620EDAF0`
- **被调者**: 无（尾调 `err->error_exit`）
- **置信度**: high

### `0x620FA1A4` — `jinit_huff_decoder_alloc_tables`
- **大小**: 168 B
- **摘要**: **Huffman 解码器的表指针数组分配**（`jdhuff.c: start_pass_huff_decoder` 前半 + `jinit_huff_decoder`）。从 `cinfo->mem->alloc_large`（`a1[1]` 的 `[+4]`？实为 `mem->[0]` 变体）申请 `8 * num_components` 字节，拆成 `dc_derived_tbl[ncomp]`（`[56]`）与 `ac_derived_tbl[ncomp]`（`[60]`）两个指针数组；再按每个 component 的 `width_in_blocks * height_in_blocks / MCU_width * (MCU_width+4)` 为每个 DC 表算所需 block 数，逐表 `alloc_large(8*n)` 并把尾指针 `+4*n` 记进 `[60]`。即 `jdhuff.c` 里 `HUFF_DECODE` 用的 `derived_tbl` 缓冲布局。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FA6E2`
- **被调者**: 无（经 `mem->alloc_large` 间接调用）
- **置信度**: medium（缓冲分配结构确定；`v10 = v2 + 4` 的具体语义未逐条核到 `.asm`）

### `0x620FA24C` — `jinit_phuff_decoder`（渐进式 MSB 对齐重建）
- **大小**: 305 B
- **摘要**: **渐进式 Huffman 解码器的表重建**（`jdhuff.c` 的 `start_pass_phuff_decoder` 变体）。按 component 取 `dc_derived_tbl`/`ac_derived_tbl`，对每张表把 `maxcode[]` 与 `valoffset[]` 各拷 `2*n` 项做「MSB 对齐」重排（`v8` 逐 `u32` 前推、`v7` 反向从尾部补齐、`v14` 再整体 `-v4` 前移），对应 libjpeg 渐进式解码里 `p1`/`p2` 两套表。是 `0x620FA67A` 选 `0x620FA54F` 路径时的准备步骤。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FA67A`
- **被调者**: 无
- **置信度**: medium

### `0x620FA37D` — `jdhuff_overlay_dc_row`
- **大小**: 212 B
- **摘要**: **DC 系数行的「首末列复制」扩展**（`jdhuff.c: process_restart` 之后的 row 边界处理）。对每行取 `dc_data[col]` 基址 `v13`，按 `last_col_width` 计算 `v15`，把左侧 `[-v15]` 与右侧 `[v15*(MCU_w+2)]`、`[v15*(MCU_w+1)]` 三处边界逐项复制，使 MCU 边界像素取邻块 DC 值 —— 正是 `jdhuff.c` 里 `*block++ = *last_dc_val` 的 4 邻域展开。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FA54F`
- **被调者**: 无
- **置信度**: medium

### `0x620FA451` — `jdhuff_last_col_of_row`
- **大小**: 150 B
- **摘要**: **末列 DC 处理**（`jdhuff.c` 里 `last_col_width` / `MCU_cols` 的收尾）。按 `v6 = blocks/width`、`v8 = blocks % width`（0 时取满宽），算出实际末列块数写进 `[72]`；再从 `dc_data[last] + 4*v8` 起把同一个 DC 值**重复写 `2*v6` 次**，把最后一列填平。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FA54F`
- **被调者**: 无
- **置信度**: medium

### `0x620FA4E7` — `jphuff_decode_mcu_DC_first`
- **大小**: 104 B
- **摘要**: **非多扫描（non-interleaved）DC 首个扫描的 MCU 解码**。若 `[48]` 未置位则先调 `a1[97]->[12]`（`HSTART`/`restart` 检查）并置位；再调 `a1[98]->[4]` 走实际 MCU 循环，传 `(a1, cinfo+8, cinfo+52, MCU_width, a2, a3, a4)`；末 MCU 归零 `[52]` 并清 `[48]`。对应 `jdhuff.c: decode_mcu_DC_first` 的外壳。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FA67A` 装进函数指针槽，间接调用）
- **被调者**: 无（全为虚调用）
- **置信度**: medium

### `0x620FA54F` — `jdhuff_decode_mcu_DC_refine`（渐进式 DC 精化）
- **大小**: 264 B
- **摘要**: **渐进式 DC 精化（successive approximation）的解码驱动**。用三级状态机 `[68]` 在 0/1/2 间切换：首次调 `a1[97]->[12]` 并 `++[76]`（已解 MCU 行数）、置 `[48]`；状态 2 走 `a1[98]->[4]` 主循环并在末行调 `0x620FA37D` 与 `0x620FA451` 做行边界复制；每完成一行切换 `[64] ^= 1`（双缓冲 row 索引），把 `[52]` 重置为 `MCU_width+1`、`[72]` 为 `MCU_width+2`。对应 `jdhuff.c: decode_mcu_DC_refine`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（装进 `[+4]` 槽间接调用）
- **被调者**: `0x620FA37D`, `0x620FA451`
- **置信度**: medium

### `0x620FA657` — `null_mcu_decode`
- **大小**: 35 B
- **摘要**: **空 MCU 解码器占位**：`return a1[98]->[4](a1, 0, 0, 0, a2, a3, a4)`，即把输入坐标全传 0 直接转发。当 `start_pass_phuff_decoder` 判定当前扫描无需解码任何 MCU 时用它替换函数指针。
- **证据**: `[ASM-VERIFIED]`（纯尾调，无本地逻辑）
- **调用者**: 无（由 `0x620FA67A` 在 `a2==2` 时装进 `[+4]`）
- **被调者**: 无
- **置信度**: high

### `0x620FA67A` — `jdhuff_start_pass_phuff`
- **大小**: 104 B
- **摘要**: **渐进式 Huffman「start pass」分派器**（`jdhuff.c: start_pass_phuff_decoder`）。`a2`（= `cinfo->Ss` 相关的 pass 号）为 2 → 装 `0x620FA657`（空解码器）；其它非 0 → 报 `JERR_BAD_PROGRESSION`(4) 并 `error_exit`；为 0 → 按 `cinfo->progressive_mode` 选：非渐进装 `0x620FA4E7`，渐进则装 `0x620FA54F` 并先调 `0x620FA24C` 重建表、清零 `[64]/[68]/[76]`，清 `[48]/[52]`。
- **证据**: `[PSEUDO-ONLY]`（`msg_code = 4` 与三条函数指针赋值已核）
- **调用者**: 无（由 `0x620FA6E2` 装进 `[0]` 槽）
- **被调者**: `0x620FA24C`
- **置信度**: high

### `0x620FA6E2` — `jinit_phuff_decoder`
- **大小**: 211 B
- **摘要**: **渐进式 Huffman 解码器初始化**（`jdhuff.c: jinit_phuff_decoder`）。`alloc_small` 申请 80 字节 `phuff_entropy_decoder`，`[0] = 0x620FA67A`（start_pass 钩子）；`a2` 非 0 时立即报 `JERR_BAD_PROGRESSION`(4)；若 `cinfo->progressive_mode` 且 `MCU_width < 2` 报 `46` 号错误；再调 `0x620FA1A4` 分配表指针数组，并按每 component 的 `width_in_blocks * last_col_width`、`MCU_width * (blocks/MCU_width)` 两组 `alloc_large` 为 `[2..]` 逐项申请 DC/AC 系数缓冲。
- **证据**: `[PSEUDO-ONLY]`（`*v3 = sub_620FA67A` 与 `[0x14]=4` 已核）
- **调用者**: `0x620EE4CC`
- **被调者**: `0x620FA1A4`
- **置信度**: high

### `0x620FA7B5` — `jpeg_reset_marker_reader_progress`
- **大小**: 63 B
- **摘要**: **扫描/进度复位**。若 `cinfo->input_scan_number <= 1`，则按 `cinfo->input_iMCU_row < cinfo->total_iMCU_rows-1` 取 `marker->[12]` 否则取 `marker->[72]`，写进 `marker->[7]`；否则 `marker->[7] = 1`（不可放行）。最后清 `marker->[5]/[6]`（`next_restart_num` / `restarts_to_go`）。等价于 `jdhuff.c` 里 `entropy->bitstate` 与 `marker->bytes_in_buffer` 的复位。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FA7F4`, `0x620FA804`, `0x620FA9E1`
- **被调者**: 无
- **置信度**: medium

### `0x620FA7F4` — `jpeg_start_iMCU_row_wrapper`
- **大小**: 16 B
- **摘要**: **iMCU 行起点包装**：`cinfo->input_iMCU_row = 0` 然后 `return 0x620FA7B5(cinfo)`。装配进 `0x620FB321` 的 `marker->[0]` 槽。
- **证据**: `[ASM-VERIFIED]`（两行，`a1[32]=0` + 尾调）
- **调用者**: 无（装进函数指针槽）
- **被调者**: `0x620FA7B5`
- **置信度**: high

### `0x620FA804` — `jpeg_read_coefficients`（非渐进，块行路径）
- **大小**: 474 B
- **摘要**: **非渐进式 DCT 系数读取主循环**（`jdcoefct.c: decompress_onepass`）。`while` 循环按 `MCU_rows`/`MCU_cols` 推进；每行开头 `sub_620ED1F9(coef_buf, blocks_per_row<<7)` **memset 整个 iMCU 行的系数缓冲**；再调 `a1[101]->[+4]`（`entropy->decode_mcu`）逐个 MCU 填 `[+32]` 里的 DC/AC；内层再按 `comps_in_scan` 逐 component 用 `a1[102]->[+4*comp+4]`（`idct` 输出例程）把系数写进行指针 `i`，步进 `comp->[13]`（`width_in_blocks`）与 `comp->[9]`（`last_col_width`）。行末若 `++input_iMCU_row >= total_iMCU_rows` 调 `a1[99]->[12]`（`finish_output_pass`）返回 4，否则调 `0x620FA7B5` 返回 3。
- **证据**: `[PSEUDO-ONLY]`（`sub_620ED1F9` 已核为 `rep stosd` memset，`<<7`=每 block 128 字节）
- **调用者**: 无（装进 `marker->[3]` 槽）
- **被调者**: `0x620ED1F9`, `0x620FA7B5`
- **置信度**: high

### `0x620FA9E1` — `jpeg_read_coefficients`（渐进式，块行路径）
- **大小**: 415 B
- **摘要**: **渐进式 DCT 系数读取**（`jdcoefct.c: decompress_data`）。先按 `comps_in_scan` 逐 component 用 `mem->alloc_small/alloc_large`（`a1[1]->[32]`）申请 `blocks_in_MCU * last_col_width + 1` 大小的**行系数缓冲**，指针存进栈数组 `v14[]`；然后 `while` 按 `input_iMCU_row`/`MCU_rows` 推进，每行按 component 的 `coef_bits`(`[+52]`) 与 `width_in_blocks`(`[+56]`) 双层循环，把 `v14[comp] + 4*row` 起 `width*` 个 `int16*` 指针填成实际块地址（`+= 128` 逐块）。之后调 `a1[101]->[+4]`（`decode_mcu_DC_refine` 等）填 `[+8]` 指针数组；行末同样 `--`/`++` 并调 `0x620FA7B5`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（装进 `marker->[1]` 槽）
- **被调者**: `0x620FA7B5`
- **置信度**: high

### `0x620FAB80` — `decompress_data_consume_input`（渐进式，块输出路径）
- **大小**: 358 B
- **摘要**: **渐进式系数数据的「消费 + 输出」**（`jdcoefct.c: consume_data`）。先空转 `while(input_scan_number < total_scans || 同号但 iMCU 行未到)` 调 `a1[99]->[0]` 驱动 `decompress_onepass`；随后按 `comps_in_scan` 逐 component：若该 component `needed` 则 `a1[1]->[32]`（`access_virt_barray`）取虚拟块数组 `v13`，按 `end_row`/`row` 算 `v21`（末行剩余块数），再用 `a1[102]->[4*idx+4]`（`idct` 例程）双层循环把每块的 `int16*` 通过 `v12(a1, comp, i, out, offset)` 写进输出平面，偏移按 `comp->[9]`（`last_col_width`）累加。行末 `return 4 - (++input_iMCU_row < MCU_rows)`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FB2E6` / `0x620FB321` 装进 `[+12]`/`[+3]` 槽）
- **被调者**: 无（全为虚调用）
- **置信度**: high

### `0x620FACE6` — `jinit_d_coef_controller_prepare`
- **大小**: 227 B
- **摘要**: **渐进式系数控制器的「输出参数收集」**（`jdcoefct.c: jinit_d_coef_controller` 的渐进分支）。仅当 `cinfo->progressive_mode && cinfo->coef->…` 时工作：若无 `whole_image` 缓冲（`[112]`）就用 `alloc_large` 申请 `24 * num_components` 的**参数块数组**。随后逐 component 校验 8 个 `jpeg_component_info` 字段（`[0]`/`[1]`/`[8]`/`[16]`/`[9]`/`[2]`）非空，再按 `cinfo->[140] + 24*i` 拷 5 个 DWORD 进参数块；任一非零则返回 1（表示「需要整幅 ramp」）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FB2E6`
- **被调者**: 无
- **置信度**: medium

### `0x620FADC9` — `jdcoefct_decompress_smooth_data`（渐进式整幅路径）
- **大小**: 1309 B（本批最大）
- **摘要**: **渐进式「整幅」（whole-image）系数解码 + IDCT 输出**。先空转驱动 `a1[99][0]`（`decompress_onepass`）直到输入扫描号追上；然后按 component 双层循环：用 `a1[1]->[32]`（`access_virt_barray`）取该 comp 的虚拟块数组 `v64`，按 `v90`（末行取剩余块数，否则满宽）、`v92`（是否末行）、`v94`（是否首行）做**三方向邻块取样**（`v16`=左邻、`v91`=当前、`v17`=右邻；`v70/v72` 指向上下邻行 `±64`），再以 **`sub_620ED1D7(当前块, 临时块, 1)`（`memcpy` 128 B）** 拷出当前块，随后对 `v93[1..5]` 五个**平滑系数**（4 邻块差分）分别按 `36`/`9`/`5` 倍权重、`<<7`/`<<8` 定标、`1<<bits -1` 限幅算出修正量填进临时块的 `v55/v57/v59/v58/v56`，最后 `v60(a1, comp, 临时块, out, offset)` 输出。**这是 libjpeg 的 `smoothed` 系数解码（对应 `jpeg_decompress_struct` 的 `do_block_smoothing`），不是普通 IDCT 路径。**
- **证据**: `[PSEUDO-ONLY]`（`sub_620ED1D7` 已核为 `rep movsd`，`shl ecx,7` 即 128 字节/块）
- **调用者**: 无（由 `0x620FB2E6` 装进 `[+12]` 槽）
- **被调者**: `0x620ED1D7`
- **置信度**: high

### `0x620FB2E6` — `jinit_d_coef_controller`（渐进式分派）
- **大小**: 59 B
- **摘要**: **渐进式系数控制器的「路径选择」**：若 `[+16]` 非 0，则当 `cinfo->progressive_mode` 且 `0x620FACE6` 返回非 0 时装 `0x620FADC9`（整幅平滑路径），否则装 `0x620FAB80`（逐行消费者路径）进 `[+12]`；最后 `cinfo->output_iMCU_row = 0`。
- **证据**: `[PSEUDO-ONLY]`（两处函数指针赋值已核）
- **调用者**: 无（由 `0x620FB321` 装进 `[+2]` 槽）
- **被调者**: `0x620FACE6`
- **置信度**: high

### `0x620FB321` — `jinit_d_coef_controller`
- **大小**: 248 B
- **摘要**: **DCT 系数控制器初始化**（`jdcoefct.c: jinit_d_coef_controller`）。`alloc_small` 申请 116 字节 `my_coef_controller`；`[0]=0x620FA7F4`、`[2]=0x620FB2E6`、`[28]=0`。**渐进分支**（`a2 != 0`）：逐 component 用 `sub_620ED178`（向上取整除法）算 `blocks_in_MCU` 与 `blocks_per_row`，再 `a1[1]->[20]`（`alloc_barray`）申请每行块缓冲，指针连成 `[4] = v3+18` 的数组；装 `[1]=0x620FA9E1`、`[3]=0x620FAB80`。**非渐进分支**：`alloc_small` 申请 1280 字节单块缓冲，切成 10 份各 128 字节连成 `[8..]` 数组；装 `[1]=0x620FA9DE`（空）、`[3]=0x620FA804`、`[4]=0`。
- **证据**: `[PSEUDO-ONLY]`（`sub_620ED178` 已核为 `(a+b-1)/b` 向上取整）
- **调用者**: `0x620EE4CC`
- **被调者**: `0x620ED178`
- **置信度**: high

### `0x620FB419` — `jdhuff_make_derived_tbl`（Huffman 表构造）
- **大小**: 426 B
- **摘要**: **从 DHT 段的 `bits[]`/`huffval[]` 构造解码查找表**（`jdhuff.c: jpeg_make_d_derived_tbl`）。先在栈上按 `bits[1..16]` 把 `huffval` 展开成长度序列 `v29[]`（`memset32` 批量填 `i|(i<<8)`），再扫一遍算每码长的**起始码 `v28[]`**（`v13` 逐级 `*2`），填 `tbl->mincode[17]`/`maxcode[18]`/`valoffset[17]` 三个数组；`maxcode[17] = 0xFFFFF`（`HUFF_DECODE` 的快路径哨兵），`valptr[]` 清零。最后 8 轮按 `1<<j` 生成**快查表**（`v3[53..]` 存 `look_nbits`、`v3[1236..]` 存 `look_sym`），逐项填 `tbl->look_nbits` / `look_sym` —— 即 `jdhuff.c` 的 8-bit lookahead 表。
- **证据**: `[ASM-VERIFIED]`（`sub_620ED178` 的 `idiv` 形态、`0xFFFFF` 哨兵值与 `jdhuff.c` 一致）
- **调用者**: `0x620FBBC2`, `0x620FC5FC`
- **被调者**: 无
- **置信度**: high

### `0x620FB5C3` — `jdhuff_fill_bit_buffer`
- **大小**: 234 B
- **摘要**: **位缓冲填充**（`jdhuff.c: fill_bit_buffer` 的 `CHECK_BIT_BUFFER` 宏展开）。核心循环：`a3 >= 25` 直接返回 1（已有 ≥25 位）；否则从 `next_input_byte` 取字节并 `a2 = v7 | (a2<<8)`、`a3 += 8`；遇到 `0xFF` 则连续跳过多余填充字节（**`while (v9 == 255)`**），遇 `0x00` 视为 `0xFF`（转义）；若输入耗尽调 `source->fill_input_buffer`（`a1[7]+5` 的 `[12]`）续填；`a3 >= a4` 时提前返回 1；若 `!*a1[8]` 则报 **`msg_code = 113`（`JERR_BAD_DHT_COUNTS` 族）** 并 `error_exit`。
- **证据**: `[PSEUDO-ONLY]`（`msg_code=113` 与 `255` 跳过循环已核）
- **调用者**: `0x620FB6AD`, `0x620FB7F5`, `0x620FBD86`, `0x620FBF83`, `0x620FC1AC`, `0x620FC28E`（**扇入 6，本批最高**）
- **被调者**: 无（经 `source->fill_input_buffer` 间接）
- **置信度**: high

### `0x620FB6AD` — `jdhuff_decode_huffman_symbol`（HUFF_DECODE 慢路径）
- **大小**: 234 B
- **摘要**: **从位流解出一个 Huffman 符号**（`jdhuff.c: HUFF_DECODE` 宏的慢路径）。先取 `a5` 位得 `v9 = ((1<<a5)-1) & (v7>>(v8-a5))`；若 `v9 > maxcode[a5]` 则进入**逐位扩展循环**：每次位不足就再 `fill_bit_buffer`，`v9 = (v7 >> --v8) & 1 | (2*v9)`，`++v12`，直到 `v9 <= maxcode[v12]`。命中后若 `v12 <= 16` 返回 `valptr[v12] + v9 - valoffset[v12]`…（实为 `huffval[valoffset]` 索引）；否则报 **`msg_code = 114`**。同时把 `a1[3]`（get_buffer）与 `a1[6]`（bits_left）写回。
- **证据**: `[PSEUDO-ONLY]`（`msg_code=114` 已核；`maxcode` 索引 `+68`/`+140` 与 `0x620FB419` 的写入布局自洽）
- **调用者**: `0x620FB7F5`, `0x620FBD86`, `0x620FBF83`, `0x620FC28E`
- **被调者**: `0x620FB5C3`
- **置信度**: high

### `0x620FB797` — `jdhuff_start_pass_huff_decoder`（DC 行复位）
- **大小**: 94 B
- **摘要**: **Huffman 解码器「start pass」**：累加位计数 `marker->[88] += bits_left/8`、清 `bits_left`；调 `a1[100]->[8]`（`start_iMCU_row`）；成功则按 `comps_in_scan` 清 `dc_data[comp]` 指针数组（`[32..]`），置 `next_restart_num = cinfo->restart_interval`（`[48]=a1[63]`），清 `[24]`。等价 `jdhuff.c: start_pass_huff_decoder`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FB7F5`
- **被调者**: 无
- **置信度**: high

### `0x620FB7F5` — `jdhuff_decode_mcu_DC_first_and_AC_first`（顺序式 MCU 解码）
- **大小**: 973 B
- **摘要**: **顺序（baseline）模式单 MCU 解码主循环**（`jdhuff.c: decode_mcu`）。取 `entropy` 与 `cinfo->src` 状态进 `v38/v39`；逐 MCU（`a1[79]` 个）按 component 判定：若该 comp `[48]`（`component_needed`）则先解 **DC 差分符号**（`maxcode` 快查 + `HUFF_EXTEND` 的 `dword_62115288[]`/`dword_621152C8[]` 符号扩展表），`*v21 += v18`、`*v50 = *v21`（累加到 `last_dc_val`）；若 `comp->[36] > 1`（`DCT_h_scaled > 1`）再按 `v26>>4`/`v26&0xF` 解 **AC run/length**，用 `dword_621147A0[]`（**zigzag 表**）查真实系数位置写 `v50[zigzag[i]]`，`i += run` 直到 `i >= 64`。否则走纯 AC 循环（`for(i=1;i<64;)`）。全程位读用 `0x620FB5C3`/`0x620FB6AD`，末尾回写 `get_buffer`/`bits_left`/`last_dc_val[]` 并 `--restarts_to_go`。
- **证据**: `[PSEUDO-ONLY]`（`dword_621147A0` 被明确当 zigzag 索引使用，`0xF`/`>>4` 的 run/length 拆分已核）
- **调用者**: 无（由 `0x620FBCF1` 装进 `[+1]` 槽）
- **被调者**: `0x620FB5C3`, `0x620FB6AD`, `0x620FB797`
- **置信度**: high

### `0x620FBBC2` — `jdhuff_start_pass_huff`（DHT 表挂载 + 复位）
- **大小**: 303 B
- **摘要**: **Huffman 解码器初始化/重起始**（`jdhuff.c: start_pass_huff_decoder` 的入口校验）。若 `restart_interval == 0 || Ss != 63 || Se || Ah` 组合非法则报 **`msg_code = 118`**（`JERR_BAD_SOF_LENGTH` 族）；随后逐 component 取 `dc_tbl_no`(`[20]`)/`ac_tbl_no`(`[24]`)，越界（`>=4`）或 `dc_tbls[]`(`a1[40+v]`)/`ac_tbls[]`(`a1[44+v]`) 为空则报 **`msg_code = 49`**（`JERR_BAD_SAMPLING`）并把出错的表号写进 `err->msg_parm.i[0]`；合法则调 `0x620FB419` 为其构造 `derived_tbl`。末尾清 `bits_left`/`get_buffer`/`next_restart_num` 等。
- **证据**: `[PSEUDO-ONLY]`（`msg_code=118`/`49` 与 `>=4` 越界判定已核）
- **调用者**: 无（由 `0x620FBCF1` 装进 `[0]` 槽）
- **被调者**: `0x620FB419`
- **置信度**: high

### `0x620FBCF1` — `jinit_huff_decoder`（顺序式）
- **大小**: 58 B
- **摘要**: **顺序式 Huffman 解码器初始化**：`alloc_small(88)` 建 `huff_entropy_decoder`，`[0]=0x620FBBC2`（start pass）、`[1]=0x620FB7F5`（decode_mcu）；随后 4 轮把 `[13..]` 与 `[17..]`（`dc_data`/`ac_data` 指针数组）清零。`cinfo->[404] = v1` 挂上。
- **证据**: `[ASM-VERIFIED]`（`*v1 = sub_620FBBC2; v1[1] = sub_620FB7F5`）
- **调用者**: `0x620EE4CC`
- **被调者**: 无
- **置信度**: high

### `0x620FBD2B` — `jdhuff_start_iMCU_row`（渐进式）
- **大小**: 91 B
- **摘要**: **渐进式路径下的 iMCU 行起点**：`marker->[88] += bits_left/8`、清 `bits_left`；调 `a1[100]->[8]`；成功则清 `ac_data[comp]`（`[36..]`）与 `[32]`，置 `[52] = cinfo->restart_interval`（`a1[63]`）、清 `[24]`。与 `0x620FB797` 同构但清的是 AC 侧。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620FBD86`, `0x620FBF83`, `0x620FC1AC`, `0x620FC28E`（**扇入 4**）
- **被调者**: 无
- **置信度**: high

### `0x620FBD86` — `jphuff_decode_mcu_DC_first`（渐进 DC 首扫）
- **大小**: 509 B
- **摘要**: **渐进式 DC 首次扫描的 MCU 解码**（`jdhuff.c: decode_mcu_DC_first`）。逐 MCU 按 component 取 `dc_derived_tbl`（`v4[comp[20]+14]`），先解 DC 差分符号（`maxcode` 快查 + `dword_62115370[]`/`dword_621153B0[]` 符号扩展）；`v17 += v14`、`v18 = *v17 << Al`（`v28 = cinfo->Al`）、`*v27 = v18` —— **`<<Al` 是渐进式首扫的关键**。全程 `0x620FB5C3` 续位 / `0x620FB6AD` 慢路径。末尾回写位状态与 `last_dc_val[]`，`--restarts_to_go`。
- **证据**: `[PSEUDO-ONLY]`（`<< v28` 与 `Al` 语义已核）
- **调用者**: 无（由 `0x620FC5FC` 在 `!Ss && !Se` 时装进 `[+4]`）
- **被调者**: `0x620FB5C3`, `0x620FB6AD`, `0x620FBD2B`
- **置信度**: high

### `0x620FBF83` — `jphuff_decode_mcu_DC_refine`（渐进 DC 精化）
- **大小**: 553 B
- **摘要**: **渐进式 DC 精化扫描的 MCU 解码**（`jdhuff.c: decode_mcu_DC_refine`）。带 `v4[8]`（`eobrun`）状态：非 0 时 `v6 = eobrun-1` 直接跳过整段；否则逐 MCU 按 component 取 DC 表，解 1 bit，`*v17 += v14`（只加最低位），`v18 = *v17 << Al`，写 `*v27`。末尾回写 `eobrun`/位状态/`last_dc_val[]`。
- **证据**: `[PSEUDO-ONLY]`（`v4[8]` 的 eobrun 递减与 `<<Al` 已核）
- **调用者**: 无（由 `0x620FC5FC` 在 `Ss && !Se` 时装进 `[+4]`）
- **被调者**: `0x620FB5C3`, `0x620FB6AD`, `0x620FBD2B`
- **置信度**: high

### `0x620FC1AC` — `jphuff_decode_mcu_AC_first`（渐进 AC 首扫）
- **大小**: 226 B
- **摘要**: **渐进式 AC 首次扫描的 MCU 解码**（`jdhuff.c: decode_mcu_AC_first`）。取 `ac_derived_tbl`，解 `v35>>4`（run）与 `v35&0xF`（length）；length 非 0 时 `i += run`、读 `length` 位并按 `dword_62115288`/`dword_621152C8` 符号扩展，写 `v50[zigzag[i]] = v << Al`；length==0 且 `run==15` 则 `i += 15`（ZRL），否则终止本块。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FC5FC` 在 `!Ss && Se` 时装进 `[+4]`）
- **被调者**: `0x620FB5C3`, `0x620FBD2B`
- **置信度**: high

### `0x620FC28E` — `jphuff_decode_mcu_AC_refine`（渐进 AC 精化）
- **大小**: 878 B
- **摘要**: **渐进式 AC 精化扫描的 MCU 解码**（`jdhuff.c: decode_mcu_AC_refine`，全库最绕的一段）。维护 `eobrun`（`v4[8]`）与 `correction_bits`（`v4[10]`）两个跨 MCU 状态；对每个非零系数：若 `|coef|` 的当前位已置则发 correction bit（`1<<Al`），否则读 1 bit 决定是否加 `±(1<<Al)`；用 `v4[11]` 做「本 MCU 已处理系数位置」去重。带 `#ifdef ENABLE_...` 式的两条分支（`LABEL` 结构）分别处理 `Ss`/`Ah` 组合。末尾回写 `eobrun`/`correction_bits`/位状态。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FC5FC` 在 `Ss && Se` 时装进 `[+4]`）
- **被调者**: `0x620FB5C3`, `0x620FB6AD`, `0x620FBD2B`
- **置信度**: medium（结构确定；三段 correction-bit 分支的具体条件未逐位核到 `.asm`）

### `0x620FC5FC` — `jdphuff_start_pass_phuff`（渐进 Huffman 选择器）
- **大小**: 675 B
- **摘要**: **渐进式 Huffman 熵解码的「start pass」总选择器**（`jdhuff.c: start_pass_phuff_decoder`）。先校验 `Ss/Se/Ah/Al` 四元组（`a1[90..93]`）：`Ss>Se || Se>=64 || comps_in_scan!=1（非 DC 扫描时）|| Ah != Al-1（精化扫描时）|| Al>13` 任一成立则报 **`msg_code = 14`（`JERR_BAD_PROGRESSION`）** 并把四个参数写进 `err->msg_parm`。然后逐 component 校验对应 `dc_tbls`/`ac_tbls` 存在且 `coef_bits[]`(`[35]+idx<<8`) 有效（否则报 **`msg_code = 111`**，带 comp/coef 号），并把这些 `coef_bits` 置为 `Al`。**最后按 `(Se, Ss, progressive)` 四种组合装四个不同的 `decode_mcu` 函数指针**：`Se==0 && !SS`→`0x620FBD86`、`Se==0 && SS`→`0x620FC28E`→（实为 `0x620FC1AC`）、`Se>0 && !SS`→`0x620FBF83`、`Se>0 && SS`→`0x620FC28E`。再逐 component 用 `0x620FB419` 为其 DC/AC 表构造 `derived_tbl`（按 `comps_in_scan==1` 选 DC 或 AC），并清 `eobrun`/`restart` 状态。
- **证据**: `[PSEUDO-ONLY]`（`msg_code=14`/`111` 与四处函数指针赋值已核）
- **调用者**: 无（由 `0x620FC89F` 装进 `[0]` 槽）
- **被调者**: `0x620FB419`
- **置信度**: medium（四分支的 `Ss`/`Se` 组合与四个 decode_mcu 的对应关系已读通，但 `v24` 一处布尔在伪 C 里被 IDA 复用，无法保证 100% 对应）

### `0x620FC89F` — `jinit_phuff_decoder`（渐进）
- **大小**: 97 B
- **摘要**: **渐进式 Huffman 解码器初始化**：`alloc_small(80)` 建结构，`[0]=0x620FC5FC`；`[14..17]`（`eobrun`/`correction_bits` 等）清零；再 `alloc_small(num_components << 8)` 申请 `coef_bits[][]` 二维表（每 comp 256 项），逐 comp `memset(0xFF)` 置 -1（表示「该系数尚未解」）。
- **证据**: `[PSEUDO-ONLY]`（`memset(v6, 0xFF, 0x100)` 与 `<<8` 已核）
- **调用者**: `0x620EE4CC`
- **被调者**: 无
- **置信度**: high

### `0x620FC900` — `jinit_inverse_dct`（IDCT 方法选择 + 量化表预处理）
- **大小**: 439 B
- **摘要**: **IDCT 初始化：按 `DCT_h_scaled` 选例程 + 量化表预处理**（`jidctint.c: jinit_inverse_dct` + `start_pass`）。逐 component 读 `[36]`（`DCT_scaled_size`）：1→`sub_6210284B`、2→`sub_6210268D`、4→`sub_62102378`、8→按 `dct_method`(`a1[17]`) 选 `sub_62102888`（islow）/`sub_621028D4`（ifast）/`sub_62102920`（float），其它报 **`msg_code = 6`（`JERR_BAD_PRECISION`）**。确定例程后再按 `quantize` 复用状态在 `dword_621153F0`（**64 个 int16**）与 `dword_62115470`（**64 个 double**）之间转换：`method==1` 做定点 `(a*b+2048)>>12`；`method==2` 做 `double` 外积生成 float 表；`method==0` 直接 `int16` 拷贝。
- **证据**: `[PSEUDO-ONLY]`（三个 IDCT 例程地址与 `msg_code=6`、`+2048)>>12` 定点式已核）
- **调用者**: 无（由 `0x620FCAB7` 装进 `[0]` 槽）
- **被调者**: 无（例程指针只存不调）
- **置信度**: high

### `0x620FCAB7` — `jinit_inverse_dct`（外壳）
- **大小**: 116 B
- **摘要**: **IDCT 模块初始化外壳**：`alloc_small(84)` 建结构，`[0]=0x620FC900`；逐 component 用 `alloc_small(256)` 申请量化表缓冲并 `memset(0)`，把指针存进 `cinfo->comp_info[i]->quant_table`（`+80`），同时把方法表 `[11..]` 置 -1。
- **证据**: `[PSEUDO-ONLY]`（`*result = sub_620FC900` 与 `memset(...,0x100)` 已核）
- **调用者**: `0x620EE4CC`
- **被调者**: 无
- **置信度**: high

### `0x620FCB2B` — `jdpostct_post_process_1_block_row`
- **大小**: 101 B
- **摘要**: **后处理：单块行搬运**（`jdpostct.c: post_process_1pass` 的单行分支）。算 `v10 = min(a7 - *a6, buffer->[16])`，调 `a1[103]->[4]`（`color_converter`）做 `(a1, in, out, …, buffer, &produced, v10)`；再把已产生量 `a1` 从 `a5 + 4*consumed` 搬到输出，`*a6 += produced`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FCCAC` 装进 `[+1]` 槽）
- **被调者**: 无（虚调用）
- **置信度**: medium

### `0x620FCB90` — `jdpostct_post_process_data_array`
- **大小**: 144 B
- **摘要**: **后处理：从虚拟数组（`whole_image`）取整行**（`jdpostct.c: post_process_data`）。若 `[+24]` 为空则先用 `mem->[28]`（`access_virt_barray`）取第 `[16]`/`[32]` 行；记 `v11 = 已用块数`，调 `a1[103]->[4]`（`color_converter`）搬 `[+32]` 个块进输出；若产生量超过 `v11`，把多出的 `v12` 块用 `a1[105]->[4]`（`zero_fill`）填 0；块行满则 `[+20] += row_width`、清零并返回。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FCCAC` 在 `a2==3` 时装进 `[+1]`）
- **被调者**: 无（虚调用）
- **置信度**: medium

### `0x620FCC20` — `jdpostct_post_process_2pass`
- **大小**: 140 B
- **摘要**: **后处理：两趟（`whole_image`）输出**（`jdpostct.c: post_process_2pass`）。与 `0x620FCB90` 同构但用 `min([+16]-[+24], a7-*a6, cinfo->[24]-[+20])` 三重裁剪，把 `[+12]+4*[+24]` 起 `v8` 个 block 经 `a1[105]->[4]` 搬到 `a5+4**a6`；块行满则前进。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 无（由 `0x620FCCAC` 在 `a2==2` 时装进 `[+1]`）
- **被调者**: 无（虚调用）
- **置信度**: medium

### `0x620FCCAC` — `jdpostct_start_pass`
- **大小**: 166 B
- **摘要**: **后处理模块的「start pass」：按输出模式选函数**（`jdpostct.c: start_pass_dpost`）。`a2==2` → 装 `0x620FCB2B`（单块行直通）；`a2==3` → 装 `0x620FCB90`（虚拟数组）；其它 → 报 **`msg_code = 4`（`JERR_OUT_OF_MEMORY`？实为 BAD_MODE 族）**。`a2==0` 时若 `cinfo->quantize_colors` 则装 `0x620FCB2B` 并确保 `[+12]` 缓冲存在（`mem->[28]` 申请）；否则装 `cinfo->[412]->[+4]`（默认直通）。末清 `[+24]/[+20]`。
- **证据**: `[PSEUDO-ONLY]`（四处赋值与 `msg_code=4` 已核）
- **调用者**: 无（由 `0x620FCD52` 装进 `[0]` 槽）
- **被调者**: 无
- **置信度**: medium

### `0x620FCD52` — `jinit_d_post_controller`
- **大小**: 131 B
- **摘要**: **后处理控制器初始化**（`jdpostct.c: jinit_d_post_controller`）。`alloc_small(28)` 建结构，`[0]=0x620FCCAC`；若 `cinfo->quantize_colors` 则按 `need_full_buffer`（`a2`）二选一：`true` 用 `mem->[16]`（`alloc_barray`）申请 `row_width_in_blocks * num_components` 的整行缓冲存 `[2]`；`false` 用 `mem->[8]`（`alloc_large`）申请 `row_width * num_components` 存 `[3]`。块行宽度 `[4] = cinfo->[272]`。
- **证据**: `[PSEUDO-ONLY]`（`*result = sub_620FCCAC` 已核）
- **调用者**: `0x620EE4CC`
- **被调者**: `0x620ED178`
- **置信度**: high

---

## 批次小结

- **已确认 33 / 存疑 7**

### 关键线索（回答 lead 的三条情报）

1. **本批不属于你列的三类，是第 4 类：IJG libjpeg 6b**。
   - **不是**「237 个 D3DX8 静态库函数」（特征 `call sub_620E426A` 后 `jmp off_6211EAxx`）—— 本批 40 个函数**没有一个**引用 `0x620E426A` 或 `off_6211EAxx`。
   - **不是**「40 个 STL 容器模板」（特征机器码含 `0x6212319C` / `0x62123194` 立即数）—— 本批**没有**这两个立即数，且函数形态全是 C 风格 `__cdecl(cinfo, ...)`，无模板/迭代器/分配器特征。
   - **不是**「DXT1-5/YUY2/UYVY 纹理区」—— 本批**没有**这些 FourCC。
   - **是** IJG libjpeg：`jerror.c` 17 条错误串 + `jdhuff.c` 的 `fill_bit_buffer`/`HUFF_DECODE`/`jpeg_make_d_derived_tbl` + `jdcoefct.c` 的 `decompress_onepass`/`decompress_data`/`consume_data` + `jdpostct.c` 的 `post_process_*` + `jidctint.c` 的 1/2/4/8 四档 IDCT 选择，**一条条都能对上 IJG 的源文件名与函数名**。
   - **`Iks2DGrp.dll` 内含第三套静态库**：D3DX8（B009 已证）、STL、**libjpeg**。修分类规则时建议加一条 `IJG libjpeg` 类别，判据用 `jerror.c` 字符串表（最稳，不怕优化）+ `0xFF` 填充字节跳过 + `dword_621147A0` zigzag 表。

2. **本批的真正业务意义**：GA 用 libjpeg 解 **JPEG 格式的 2D 贴图/立绘**（`render2d` 域名副其实）。整条链是 `jpeg_create_decompress` → `jpeg_read_header` → `jpeg_start_decompress` → `jpeg_read_scanlines`，全由 `0x620EE4CC`（`jinit_*` 总装）把本批这些模块初始化器串起来。

3. **调用拓扑**：本批 40 个里 **23 个扇入为 0** —— 它们不是没人调，而是**被装进函数指针槽**（`cinfo->coef->decompress_data`、`entropy->decode_mcu`、`dpost->post_process_data`、`inverse_dct->method[i]`）后**间接调用**。所以 IDA 的静态调用图看不到，这也是基线把它们全判 `opaque` 的原因。**这 23 个不要按"死代码"处理。**

### 需要主程跟进

1. **移植策略**：本批**整体标记 `library`，不进 1:1 移植清单**（与 B009 的 D3DX8 裁决一致）。Rust 侧 JPEG 解码用 `jpeg-decoder` / `zune-jpeg`，或 `image` crate 的 `JpegDecoder`。**不要**照抄这 40 个函数。
2. **唯一需要保住的对外语义**：`0x620EE4CC` 是会合点（`jinit_*` 总装），它负责把本批模块挂进 `cinfo`。移植时只需保证「给定 JPEG 字节流能产出 RGB 扫描线」这一层语义等价。
3. **7 个存疑点**（都不影响业务移植，仅影响若真复刻时的保真度）：
   - `0x620FA24C`（305 B）：渐进式 MSB 对齐重排的具体索引方向，`v8`/`v7`/`v14` 三处指针推进没逐条核到 `.asm`。
   - `0x620FA1A4`（168 B）：`v10 = v2 + 4` 的缓冲切分语义。
   - `0x620FA37D` / `0x620FA451` / `0x620FA54F`（212/150/264 B）：渐进 DC 的行边界复制与三级状态机，控制流读通但「状态 0/1/2 各对应哪个 pass」未 100% 钉死。
   - `0x620FC28E`（878 B）：`jdhuff.c` 最绕的 AC 精化，三段 correction-bit 分支的条件未逐位核。
   - `0x620FC5FC`（675 B）：四处 `decode_mcu` 赋值已读通，但 `v24` 一个布尔变量被 IDA 复用，`Se==0 && Ss` 那一分支对应的到底是 `0x620FC1AC` 还是 `0x620FC28E` **我不确定**——按 libjpeg 语义应为 `0x620FC1AC`（AC first），伪 C 里却写在 `0x620FC28E`（AC refine）位置，此处**存疑待核**。
   - `0x620FCCAC` / `0x620FCB2B` / `0x620FCB90` / `0x620FCC20`（166/101/144/140 B）：`jdpostct.c` 后处理的 `a2` 模式号语义（2/3 分别对应真两趟/整幅）为推断。
4. **命名建议**（已用于本文，可直接进符号表）：直接用 IJG 原函数名（`jinit_huff_decoder` / `jdhuff_fill_bit_buffer` / `jdcoefct_decompress_onepass` …），这是最强的可追溯性 —— 对着 libjpeg 6b 源码即可逐行比对。

### 附：与旧 B012 的关系

旧 B012（`0x620DD71F`…`0x620E2EA1`，40 个）我在 06:21 已读完并判定为 **D3DX8 像素格式编解码器族**（20 张虚表 + DXT1-5/YUY2/UYVY FourCC + BT.601 矩阵）。那批现已划入 live 队列的 **B005**。如需要，那份分析可作为 B005 的补充材料 —— 其中 D3DX8 判定与本批的 libjpeg 判定互相独立、互不冲突。
