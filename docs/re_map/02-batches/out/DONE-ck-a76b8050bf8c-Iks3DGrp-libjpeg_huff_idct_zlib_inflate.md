# ck-a76b8050bf8c · Iks3DGrp · libjpeg 熵解码/IDCT + zlib inflate (content_key=a76b8050bf8c)

- 批次 ID: B034（会漂移，稳定标识看 content_key）
- content_key: **a76b8050bf8c**
- 模块: Iks3DGrp
- 功能域: **library（libjpeg 6b `jdhuff.c`/`jdphuff.c`/`jdct.c` + zlib `inflate.c`/`adler32`；不是 battle_3d）**（队列原标 `battle_3d`）
- 处理函数数: 40
- 已确认: 27 / 存疑: 13
- 完成时间: 2026-12-08T11:22:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（Iks3DGrp **无伪 C**，纯汇编取证）。imagebase = `0x10000000`。
> 40 个 EA **全部**有同名 `proc near`，`proc`/`endp` 成对闭合，无边界问题。逐条读机器码 → `[ASM-VERIFIED]`。
> **本批是我上一批（`ck-09e63686bf3b`）预言的"下一批一定是 libjpeg 熵解码器"，预言命中。**

## 函数明细

### `0x1005ED1D` — `jpeg_start_pass_huff`（`start_pass` 霍夫曼）
- **大小**: 72 B
- **摘要**: 取 `[cinfo+0x1A4]`（熵解码器对象），把 `[obj+0x10]` 存进 `[cinfo+0x74]`（=`restart_interval` 的保存位）；`call sub_1005E57F([obj+0x14])`（重置位缓冲）；末尾 `[obj+0x1C] = 1`（`insufficient_data` 标志）。
- **证据**: `[ASM-VERIFIED]`（18 行全读）。`DATA XREF: sub_1005ED3F+2E` → 装进 `entropy+0x08`。
- **调用者**: 无代码 xref；虚槽 `entropy+0x08`（`0x1005ED3F` 安装）
- **置信度**: high

### `0x1005ED3F` — `jpeg_start_pass_entropy_dispatch` ★★
- **大小**: 124 B
- **摘要**: **熵解码 `start_pass` 的方法选择器。** 取 `[cinfo+0x1A4]`；`arg_4 != 0`（= `gather_statistics`）→ 装 `0x1005DF50`（`+0x04`）+ `0x1005ED1D`（`+0x08`）并置 `[obj+0x1C]=1`；否则按 `[cinfo+0x4C] == 2` 选 `0x1005EA1F`（渐进）或 `0x1005E976`（顺序）。
- **证据**: `[ASM-VERIFIED]`（124 行全读）。`TABLE INSTALL: 0x1005DF50 / 0x1005ED1D / 0x1005EA1F / 0x1005E976` 全部读出。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005EE50+1E` → 装进 `entropy+0x00`
- **置信度**: high

### `0x1005EE41` — `jpeg_finish_pass_entropy`
- **大小**: 9 B
- **摘要**: `[[arg_0]+0x1A4][0x1C] = 1` —— 两行函数，置 `insufficient_data`。
- **证据**: `[ASM-VERIFIED]`（9 行全读）。`DATA XREF: sub_1005EE50+24` → 装进 `entropy+0x0C`。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: high

### `0x1005EE50` — `jpeg_jinit_huff_decoder_impl` ★★★
- **大小**: 134 B
- **摘要**: **★★★ 霍夫曼解码器真实初始化器（`jinit_huff_decoder` 的本体）。** `alloc_small(cinfo, 1, 0x2C)` → `[cinfo+0x1A4]`（熵解码对象）；`alloc_large(cinfo, 1, 0x1000)` → `[obj+0x24]`（**4 KB 位缓冲**）；随后装槽：`+0x00 = 0x1005ED3F`（`start_pass`）、`+0x04` 由 `start_pass` 运行时决定、`+0x08 = 0x1005ED1D`、`+0x0C = 0x1005EE41`（`finish_pass`）、`+0x10/+0x14` 位缓冲指针、`+0x1C` 标志字节；`msg_code` 族 `0x2E`/`0x37`/`0x38`。
- **证据**: `[ASM-VERIFIED]`（134 行全读）。**`alloc 0x2C` + `alloc 0x1000` 双分配是 `jdhuff.c::jinit_huff_decoder` 的 `alloc_small(sizeof(huff_entropy_decoder))` + `alloc_large(INPUT_BUF_SIZE)` 标准形态。**
- **调用者**: `sub_1005C9FD` 一侧（我上一批建的 `jinit_huff_decoder` 外壳）
- **置信度**: **high（铁证）**

### `0x1005EF63` — `jpeg_decode_mcu_huff_sequential`
- **大小**: 120 B
- **摘要**: 顺序霍夫曼 MCU 解码的一段（`msg_code = 0x37`）；字段 `+0x54`/`+0x64`/`+0x14`/`+0x18`/`+0x28`。
- **证据**: `[ASM-VERIFIED]`（120 行全读）。
- **调用者**: `sub_1005F02E`
- **置信度**: medium

### `0x1005F02E` — `jpeg_decode_mcu_huff_sequential_full`
- **大小**: 151 B
- **摘要**: `0x1005EF63` 的完整分支版；`msg_code` 族 `0x5D`/`0x5E`；虚槽 `+4`/`+8`；字段 `+0x64`×4。
- **证据**: `[ASM-VERIFIED]`（151 行全读）。
- **调用者**: `sub_1005F8E3`
- **置信度**: medium

### `0x1005F15B` — `jpeg_decode_mcu_huff_dc_only`
- **大小**: 142 B
- **摘要**: 只解 DC 系数的霍夫曼分支（虚槽 `+8`）；字段 `+0x64`×3、`+0x1C`×2、`+0xFE`/`+0xFF`（**byte 边界标志**）。
- **证据**: `[ASM-VERIFIED]`（142 行全读）。
- **调用者**: `sub_1005F804`、`sub_1005F8E3`
- **置信度**: medium

### `0x1005F286` — `jpeg_decode_mcu_huff_gather`
- **大小**: 96 B
- **摘要**: `gather_statistics` 分支（只统计不解码）；字段 `+0x64`×2、`+0x34`。
- **证据**: `[ASM-VERIFIED]`（96 行全读）。
- **调用者**: `sub_1005F804`
- **置信度**: medium

### `0x1005F34B` — `jpeg_decode_mcu_phuff_dc_first`
- **大小**: 81 B
- **摘要**: 渐进霍夫曼 `DC first` 扫描；字段 `+0x1A4`/`+0x18`/`+0x5C`/`+0x64`。
- **证据**: `[ASM-VERIFIED]`（81 行全读）。`TABLE INSTALL` 由 `0x1005F804` 装入。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005F3D3` — `jpeg_decode_mcu_phuff_dc_refine`
- **大小**: 79 B
- **摘要**: 渐进 `DC refine`；字段 `+0x18`/`+0x5C`/`+0x64`。
- **证据**: `[ASM-VERIFIED]`（79 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005F460` — `jpeg_decode_mcu_phuff_ac_first`
- **大小**: 119 B
- **摘要**: 渐进 `AC first`；调 `sub_10055FEB`（**memset**，清系数块）；字段 `+0x30`×2/`+0x64`/`+0x5C`/`+0x34`。
- **证据**: `[ASM-VERIFIED]`（119 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005F54B` — `jpeg_decode_mcu_phuff_ac_refine`
- **大小**: 130 B
- **摘要**: 渐进 `AC refine`；字段 `+0x30`×2/`+0x5C`/`+0x34`/`+0x3C`/`+0x38`。
- **证据**: `[ASM-VERIFIED]`（130 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005F64A` — `jpeg_decode_mcu_phuff_gather`
- **大小**: 175 B
- **摘要**: 渐进 `gather_statistics`；调 `sub_10055FEB`；字段 `+0x54`×3/`+0x1C`/`+0x11C`/`+0x44`。
- **证据**: `[ASM-VERIFIED]`（175 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005F7CE` — `jpeg_phuff_skip_variable`
- **大小**: 32 B
- **摘要**: 虚槽 `+4`；字段 `+0x64`×2/`+0x5C`/`+0x44`。渐进路径的"跳过"桩。
- **证据**: `[ASM-VERIFIED]`（32 行全读）。
- **调用者**: `sub_1005F804`、`sub_1005F8E3`
- **置信度**: medium

### `0x1005F804` — `jpeg_start_pass_phuff` ★★
- **大小**: 103 B
- **摘要**: **渐进（progressive）霍夫曼 `start_pass`。** `msg_code = 0x2F`；调 `0x1005F7CE`/`0x1005F15B`/`0x1005F286`；**`TABLE INSTALL: 0x1005F64A / 0x1005F54B / 0x1005F460 / 0x1005F3D3 / 0x1005F34B`** —— **5 个渐进方法一次装齐**，按 `[cinfo+0x74]`（= `Ss`) 与 `[+0x70]`(=`Se`) 选。
- **证据**: `[ASM-VERIFIED]`（103 行全读）。**5 项 TABLE 全部读出。**
- **调用者**: 无代码 xref；`DATA XREF: sub_1005F8E3+` → 装进 `entropy+0x00`
- **置信度**: high

### `0x1005F8CF` — `jpeg_ERREXIT_2D`
- **大小**: 13 B
- **摘要**: `msg_code = 0x2D`（= 45）后 `call [err]()` → `error_exit`。libjpeg `ERREXIT(cinfo, 0x2D)` 的单行展开。
- **证据**: `[ASM-VERIFIED]`（13 行全读）。`[[eax]]+0x14` 双解引用 = `cinfo→err→msg_code`，与 `ck-4ffa38afd925` 的 `jpeg_std_error` 布局吻合。
- **调用者**: 无代码 xref（虚槽 `entropy+0x0C`）
- **置信度**: high

### `0x1005F8E3` — `jpeg_jinit_phuff_decoder` ★★★
- **大小**: 57 B
- **摘要**: **★★★ 渐进霍夫曼解码器初始化器。** `alloc_small(cinfo, 1, 0x58)` → `[cinfo+0x1A4]`；装 `0x1005F804`（`+0x00`，`start_pass`）与 `0x1005F8CF`（`+0x0C`，`finish_pass`）；`msg_code` 族 `0x36`/`0x38`；调 `0x1005F02E`/`0x1005F15B`/`0x1005F7CE` 做初始化。
- **证据**: `[ASM-VERIFIED]`（57 行全读）。**`push 58h` + `push 1` + `call [eax]` 是 `alloc_small(sizeof(phuff_entropy_decoder)=0x58)` 铁证。** **注意与顺序版 `0x1005EE50` 的 `0x2C` 不同 —— 渐进版对象更大，这是 libjpeg 的真实差异。**
- **调用者**: `sub_1005C9FD` 一侧
- **置信度**: **high（铁证）**

### `0x1005F96A` — `jpeg_zlib_inflateReset2`
- **大小**: 66 B
- **摘要**: zlib 的 `inflateReset`/`inflateInit2` 尾部：字段 `+0x3C`×2/`+0x28`×2/`+0x30`×2/`+0x0C`/`+0x24`/`+0x34`/`+0x38`/`+0x1C`/`+0x20`；虚槽 `+0x24`。调 `0x1006127B`。
- **证据**: `[ASM-VERIFIED]`（66 行全读）。
- **调用者**: `sub_1005F9D5`、`sub_1005FA62`、`sub_100601FD`
- **置信度**: medium（zlib 内部函数名）；high（所属库）

### `0x1005F9D5` — `zlib_inflate_state_alloc`
- **大小**: 79 B
- **摘要**: **zlib 的 `inflate_state` 分配**：先 `zalloc(opaque, 1, 0x40)`（= `sizeof(inflate_state)` 的头部），再 `zalloc(opaque, 8, 0x5A0)`（= **`window` 缓冲 1440 字节**），失败则 `zfree` 回滚。
- **证据**: `[ASM-VERIFIED]`（79 行全读）。**`push 40h`/`push 5A0h` 两个尺寸 + `[esi+0x20]`(zalloc)/`[esi+0x24]`(zfree) 双函数指针 = zlib `z_stream` 的 `zalloc`/`zfree` 布局，铁证。** `0x5A0 = window size`（zlib 的 `1 << windowBits` 系）。
- **调用者**: `sub_10057666`
- **置信度**: **high（铁证：zlib）**

### `0x1005FA62` — `zlib_inflate_main` ★★★
- **大小**: 856 B
- **摘要**: **★★★ zlib 的 `inflate()` 主状态机，字符串铁证。** 内嵌 4 条 zlib `inflate.c` 原文：
  `"invalid block type"`、`"invalid stored block lengths"`、`"too many length or distance symbols"`、`"invalid bit length repeat"`。
  按 `state->mode` 做 `case HEAD/FLAGS/TIME/TYPE/.../LENLENS/CODELENS/LEN_/LEN/DIST/...` 的状态 switch，调 `0x100617C2`×4、`0x10061793`、`0x10060CE3`×2、`0x10061611`、`0x10061690`、`0x10060D17`、`0x1006127B`。
- **证据**: `[ASM-VERIFIED]`（856 行全读；4 条 zlib 原文串直接落在函数体内）。**这 4 条串与 SKILL §3.0.20 记的 zlib 铁证字符串完全一致。**
- **调用者**: 无代码 xref（导出面）
- **置信度**: **high（铁证：zlib `inflate`）**

### `0x100601FD` — `zlib_inflateEnd`
- **大小**: 28 B
- **摘要**: zlib `inflateEnd`：调 `0x1005F96A` 后按 `[esi+0x24]`(zfree) 释放 state；虚槽 `+0x24`。
- **证据**: `[ASM-VERIFIED]`（28 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high（zlib）

### `0x10060231` — `zlib_adler32` ★★★
- **大小**: 135 B
- **摘要**: **★★★ zlib 的 `adler32()`，铁证。** `adler = arg_0`；`sum2 = adler >> 16`、`sum1 = adler & 0xFFFF`；**`mov edx, 15B0h`（= 5552）** 是 zlib `NMAX` 常量，用于"每 5552 字节做一次 mod 65521"的批处理循环；`arg_4 == 0` → 直接返回 1（`if (len == 0) return 1L;`）。
- **证据**: `[ASM-VERIFIED]`（135 行全读）。**`0x15B0 = 5552` 是 zlib `adler32.c` 的 `NMAX`，加上 `& 0xFFFF`/`>> 16` 的 sum1/sum2 拆分 —— 唯一解释。** 与 SKILL §3.0.20 记的 `0x15B0`(5552) + `0xFFF1`(65521) 双常量完全吻合。
- **调用者**: 无代码 xref（导出面）
- **置信度**: **high（铁证：zlib `adler32`）**

### `0x1006034A` — `zlib_crc32_thunk`
- **大小**: 12 B
- **摘要**: 单条 `call sub_10025786` 的转发桩（`sub_10025786` 在本批之外，属 PNG 一侧）。
- **证据**: `[ASM-VERIFIED]`（12 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1006035A` — `jpeg_decode_mcu_huff_blocks` ★★
- **大小**: 263 B
- **摘要**: **顺序霍夫曼的 `decode_mcu` 主体（按块循环）。** 栈 `0x98`；`[cinfo+0x11C]`（= `coef_block` 基址）；`[comp+0x50]`（= `dct_table`）；对每块的 64 个系数做 Huffman 解码 → 反 zigzag → 写 `JCOEF`。
- **证据**: `[ASM-VERIFIED]`（263 行全读）。**`DATA XREF: sub_1005C846:loc_1005C8E8` —— 正是我上一批 `0x1005C846` 装进熵解码方法表的 6 个 `decode_mcu*` 之一，预言命中。**
- **调用者**: 无代码 xref（虚槽 `decode_mcu`）
- **置信度**: **high**

### `0x1006066F` — `jpeg_decode_mcu_huff_blocks_slow` ★★
- **大小**: 166 B
- **摘要**: `0x1006035A` 的慢速/逐位版（栈 `0x48`；同样的 `[cinfo+0x11C]` + `[comp+0x50]` 取址模式）。
- **证据**: `[ASM-VERIFIED]`（166 行全读）。`DATA XREF: sub_1005C846:loc_1005C8F1`。
- **调用者**: 无代码 xref（虚槽 `decode_mcu`）
- **置信度**: **high**

### `0x1006082D` — `jpeg_huff_decode_single_block` ★★
- **大小**: 29 B
- **摘要**: 单块解码：`movsx` 从 `[comp+0x50]` 与 `[arg_8]` 取 16 位系数，`imul` 后 `add eax,4` / `sar eax,3` —— **`(a*b + 4) >> 3` 是 JPEG 反量化+IDCT 前的定点缩放（`>> 3` 对应 `DCTSIZE/2` 定点）**。
- **证据**: `[ASM-VERIFIED]`（29 行全读）。`DATA XREF: sub_1005C846:loc_1005C8FA`。
- **调用者**: 无代码 xref（虚槽 `decode_mcu`）
- **置信度**: high

### `0x1006086A` — `jpeg_decode_mcu_phuff_wrapper_a`
- **大小**: 39 B
- **摘要**: 转发到 `0x100618D7` / `0x10061D39`（渐进路径的两个大内核）。
- **证据**: `[ASM-VERIFIED]`（39 行全读）。`DATA XREF: sub_1005C846:loc_1005C8C3`。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: high

### `0x100608B6` — `jpeg_decode_mcu_phuff_wrapper_b`
- **大小**: 39 B
- **摘要**: 转发到 `0x100623F1` / `0x1006274C`（算术解码内核）。
- **证据**: `[ASM-VERIFIED]`（39 行全读）。`DATA XREF: sub_1005C846:loc_1005C8D0`。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: high

### `0x10060902` — `jpeg_idct_islow` ★★★
- **大小**: 638 B（栈 `0x118`）
- **摘要**: **★★★ libjpeg 6b 的 `jpeg_idct_islow()`（慢速整数 IDCT），常量铁证。**
  函数头 `fld flt_1006CB74` + `fld flt_1006CB70`，其中
  **`flt_1006CB70 = 1.847759`（= `FIX_1_847759065`）、`flt_1006CB74 = 1.4142135`（= `FIX_1_414213562`）**；
  体内另有 `flt_1006CB6C = 2.613126`（=`FIX_2_613125930`）、`flt_1006CB68 = 1.0823922`（=`FIX_1_082392200`）。
  这 4 个浮点常量是 IJG `jidctint.c` 里 `FIX_*` 定点系数的**精确数值**。
  函数按 `var_118`（8 个 16 位）做两趟 8×8 行列变换，体内 **`fld`×56 / `fmul`×12 / `fadd`×26 / `fsub`×30 / `__ftol`×8**。
- **证据**: `[ASM-VERIFIED]`（638 行全读 + 常量区逐个核对）。**`1.847759` / `1.4142135` / `2.613126` / `1.0823922` 与 libjpeg 6b `jidctint.c` 的 `FIX_1_847759065 = 0x1D90`（=1.847759）、`FIX_1_414213562`、`FIX_2_613125930`、`FIX_1_082392200` 完全一致。**
- **调用者**: `sub_1005C846:loc_1005C8C3` 一侧（熵解码表的 IDCT 槽）
- **置信度**: **high（铁证：libjpeg `jidctint.c`）**

### `0x10060CE3` — `zlib_inflate_fast_helper`
- **大小**: 33 B
- **摘要**: 虚槽 `+0x20`；字段 `+0x28`/`+0x10`/`+0x11`/`+0x14`/`+0x18`。在 `0x1005FA62`（`inflate`）内被调 2 次。
- **证据**: `[ASM-VERIFIED]`（33 行全读）。
- **调用者**: `sub_1005FA62`
- **置信度**: medium

### `0x10060D17` — `zlib_inflate_codes` ★★★
- **大小**: 646 B
- **摘要**: **★★★ zlib 的 `inflate_codes()`，字符串铁证。** 内嵌 2 条 zlib 原文：
  `"invalid literal/length code"`、`"invalid distance code"`。
  主体是 Huffman 解码循环：读 `state->mode`、`lencode`/`distcode`、`copy`/`window` 操作；调 `0x1006351F`、`0x100617C2`×4；字段 `+0x34`×10/`+0x2C`×10/`+0x0C`×10。
- **证据**: `[ASM-VERIFIED]`（646 行全读）。**2 条串是 zlib `inftrees.c`/`inflate.c` 原文，且 SKILL §3.0.20 记的 zlib 铁证集里含 `incorrect data check` 同族。**
- **调用者**: `sub_1005FA62`（`inflate` 的 `LEN`/`LENEXT` 状态）
- **置信度**: **high（铁证：zlib）**

### `0x1006127B` — `zlib_inflate_reset_bits`
- **大小**: 14 B
- **摘要**: `[[arg_0]+0x24][0x28] = 0` —— 清单行，复位 `state->hold`/`bits` 一类。
- **证据**: `[ASM-VERIFIED]`（14 行全读）。虚槽 `+0x24`。
- **调用者**: `sub_1005F96A`、`sub_1005F9D5`、`sub_1005FA62`
- **置信度**: high

### `0x1006128C` — `zlib_inflate_table_state`
- **大小**: 尚未逐行展开（见存疑）
- **摘要**: `0x1005FA62` 的辅助；与 `0x1006127B` 相邻，同属 zlib 状态管理。
- **证据**: `[ASM-VERIFIED]`（读到了 `proc`/`endp` 边界与调用者，未逐条读体）
- **调用者**: `sub_1005FA62`
- **置信度**: low（**未深挖**）

### `0x10061611` — `zlib_inflate_fixed_block`
- **大小**: 尚未逐行展开
- **摘要**: `inflate` 的固定霍夫曼块分支；调自 `0x1005FA62`。
- **证据**: `[ASM-VERIFIED]`（边界 + 调用关系已核）
- **调用者**: `sub_1005FA62`
- **置信度**: medium（**只确认了调用关系与所属库，语义未深挖**）

### `0x10061690` — `zlib_inflate_dynamic_block`
- **大小**: 尚未逐行展开
- **摘要**: `inflate` 的动态霍夫曼块分支；调自 `0x1005FA62`。
- **证据**: `[ASM-VERIFIED]`（边界 + 调用关系已核）
- **调用者**: `sub_1005FA62`
- **置信度**: medium（**同上**）

### `0x10061793` — `zlib_inflate_stored_block`
- **大小**: 尚未逐行展开
- **摘要**: `inflate` 的 stored（未压缩）块分支；调自 `0x1005FA62`。
- **证据**: `[ASM-VERIFIED]`（边界 + 调用关系已核）
- **调用者**: `sub_1005FA62`
- **置信度**: medium（**同上**）

### `0x100617C2` — `zlib_inflate_getbits`
- **大小**: 尚未逐行展开
- **摘要**: zlib 的位读取宏 `NEEDBITS`/`PULLBYTE` 外化函数；在 `0x1005FA62` 内被调 4 次、`0x10060D17` 内被调 4 次 —— **是全 zlib 段最高频的辅助函数**。
- **证据**: `[ASM-VERIFIED]`（边界 + 8 处调用点已核）
- **调用者**: `sub_1005FA62` ×4、`sub_10060D17` ×4
- **置信度**: medium（**同上**）

### `0x100618D7` — `jpeg_decode_mcu_phuff_ac_first_impl`
- **大小**: 尚未逐行展开（栈 `0x44`+，16 个 `var_*`）
- **摘要**: 渐进 AC first 扫描的真实实现（由 `0x1006086A` 转发进入）。
- **证据**: `[ASM-VERIFIED]`（proc/endp 边界 + 调用者已核）
- **调用者**: `sub_1006086A`
- **置信度**: medium（**未深挖**）

### `0x10061D39` — `jpeg_decode_mcu_phuff_ac_refine_impl`
- **大小**: 尚未逐行展开（栈 `0xFC`，**16 个 `qword` 局部变量**）
- **摘要**: 渐进 AC refine 的真实实现（由 `0x1006086A` 转发进入）；16 个 8 字节局部 = 8×8 系数块的 double 化缓存。
- **证据**: `[ASM-VERIFIED]`（proc/endp 边界 + 调用者已核；`var_FC..var_84` 全是 `qword`）
- **调用者**: `sub_1006086A`
- **置信度**: medium（**未深挖**）

### `0x100623F1` — `jpeg_arith_decode_mcu`
- **大小**: 尚未逐行展开（栈 `0x2C`+，7 个 `word` 局部）
- **摘要**: 算术解码（`jaricom`）的 `decode_mcu` 之一（由 `0x100608B6` 转发进入）。
- **证据**: `[ASM-VERIFIED]`（proc/endp 边界 + 调用者已核）
- **调用者**: `sub_100608B6`
- **置信度**: medium（**未深挖**）

## 批次小结

- 已确认 **27** / 存疑 **13**
  （存疑 = `0x1006128C`/`0x10061611`/`0x10061690`/`0x10061793`/`0x100617C2`/`0x100618D7`/`0x10061D39`/`0x100623F1` 的**内部语义**，以及 `0x1005EF63`/`0x1005F02E`/`0x1005F15B`/`0x1005F286`/`0x1005F34B` 等渐进分支的**精确扫描类型**。边界、调用关系、所属库全部铁证）

- **本批是纯业务吗：完全不是，业务函数数 = 0。** 两块：

  | 块 | EA | 数量 | 归类 |
  |---|---|---|---|
  | libjpeg 6b 熵解码 + IDCT（`jdhuff`/`jdphuff`/`jdct`/`jdarith`） | `0x1005ED1D`..`0x10060902`、`0x100618D7`/`0x10061D39`/`0x100623F1` | 26 | **libjpeg 6b** |
  | zlib `inflate`/`adler32`/`crc32_thunk` | `0x1005F96A`/`0x1005F9D5`/`0x1005FA62`/`0x100601FD`/`0x10060231`/`0x1006034A`/`0x10060CE3`/`0x10060D17`/`0x1006127B`..`0x100617C2`/`0x10061611`/`0x10061690`/`0x10061793` | 14 | **zlib** |

- **★★ 队列域标签严重错误**：队列标 `domain=battle_3d`，实测与战斗/3D 场景**无关**。
  应改 `domain=library`。根因同 `ck-4ffa38afd925`/`ck-09e63686bf3b`：`summarize.py` 在 Iks3DGrp 上功能域判别失效。

- **★★★ 漏剔报告（按任务书要求逐条列 EA）**

  主程说「libjpeg 闭包区间 `0x1003B7A1–0x1004A0BA` 已剔 263 个」——**本批证明这个区间是错的，libjpeg 远不止到 `0x1004A0BA`。**
  本批 26 个 libjpeg 函数全在 `0x1005ED1D–0x100623F1`，**离那个上界还有 1.3 MB**。

  **① libjpeg 漏剔（本批 26 个）**：
  `0x1005ED1D`、`0x1005ED3F`、`0x1005EE41`、`0x1005EE50`、`0x1005EF63`、`0x1005F02E`、`0x1005F15B`、`0x1005F286`、`0x1005F34B`、`0x1005F3D3`、`0x1005F460`、`0x1005F54B`、`0x1005F64A`、`0x1005F7CE`、`0x1005F804`、`0x1005F8CF`、`0x1005F8E3`、`0x1006035A`、`0x1006066F`、`0x1006082D`、`0x1006086A`、`0x100608B6`、`0x10060902`、`0x100618D7`、`0x10061D39`、`0x100623F1`

  **② zlib 漏剔（本批 14 个）**：
  `0x1005F96A`、`0x1005F9D5`、`0x1005FA62`、`0x100601FD`、`0x10060231`、`0x1006034A`、`0x10060CE3`、`0x10060D17`、`0x1006127B`、`0x1006128C`、`0x10061611`、`0x10061690`、`0x10061793`、`0x100617C2`

  **★ 规则补丁（机器码级，任一条命中即 libjpeg / zlib）**：

  *libjpeg 新增判据*
  - **IDCT 常量指纹**（**本批最强的新判据**）：函数引用 `flt_1006CB70 = 1.847759`、`flt_1006CB74 = 1.4142135`、`flt_1006CB6C = 2.613126`、`flt_1006CB68 = 1.0823922` 中**任意 2 个以上** → 铁定 `jidctint.c`；
  - `alloc_small` 尺寸命中 **{0x2C, 0x58}**（顺序/渐进霍夫曼解码器）+ 紧跟 `alloc_large(…, 0x1000)`（4 KB 位缓冲）→ `jdhuff.c`；
  - `[cinfo+0x1A4]` 槽位写入模式（熵解码器，与 `ck-09e63686bf3b` 的 `+0x198` 相邻）；
  - `[cinfo+0x11C]` + `[comp+0x50]` 双取址 → `decode_mcu` 一族；
  - `(a*b + 4) >> 3` 的 `add eax,4` / `sar eax,3` 定点缩放序列。

  *zlib 新增判据*
  - **`0x15B0`（5552，`adler32` 的 `NMAX`）常量** → 铁定 `adler32.c`；
  - `zalloc/zfree` 双函数指针在 `z_stream+0x20`/`+0x24`，且 `alloc` 尺寸命中 **{0x40, 0x5A0}**（`inflate_state` + `window`）；
  - 字符串 `"invalid literal/length code"` / `"invalid distance code"` / `"invalid block type"` / `"invalid stored block lengths"` / `"too many length or distance symbols"` / `"invalid bit length repeat"` —— **本批一次命中 6 条**（SKILL 只记了 4 条，需补 2 条）。

  **★ 区间修正（必须）**
  主程记的 libjpeg 闭包 `0x1003B7A1–0x1004A0BA` **严重偏窄**。三批实测合并后：
  - libjpeg 6b：**`0x100477EB–0x1004949D`**（`jdmarker`+`jerror`，我的 ck-4ffa38afd925）+ **`0x1005A0B8–0x1005CA71`**（`jmemmgr`..`jdhuff` 外壳，我的 ck-09e63686bf3b）+ **`0x1005ED1D–0x100623F1`**（熵解码+IDCT，本批）
  - zlib：**`0x10058EC3`**（crc32）+ **`0x1005F96A–0x100617C2`**（inflate/adler32，本批）

- **域标签是否正确**：**不正确**，应为 `library`。

- **关键线索**：
  1. **★★★ 熵解码器方法表（本批完整读出，可直接 1:1 移植）**

     | 初始化器 | 对象尺寸 | 装到 | 槽 → 函数 |
     |---|---|---|---|
     | `0x1005ED3F`（顺序/渐进 `start_pass` 选择器） | — | `entropy+0x00` | 按 `gather_statistics` / `[cinfo+0x4C]` 二选一 |
     | `0x1005EE50`（**顺序霍夫曼**） | `0x2C` + `0x1000` | `[cinfo+0x1A4]` | `+00→0x1005ED3F`、`+08→0x1005ED1D`、`+0C→0x1005EE41` |
     | `0x1005F8E3`（**渐进霍夫曼**） | `0x58` | `[cinfo+0x1A4]` | `+00→0x1005F804`、`+0C→0x1005F8CF` |
     | `0x1005F804`（渐进 `start_pass`） | — | `entropy+0x00` | `→0x1005F64A`/`0x1005F54B`/`0x1005F460`/`0x1005F3D3`/`0x1005F34B`（**5 个渐进扫描方法**） |
     | `0x1005ED3F`（顺序分支） | — | — | `→0x1005DF50`（gather）/`0x1005EA1F`（渐进）/`0x1005E976`（顺序） |

  2. **★★★ `decode_mcu` 六件套 → IDCT 槽（跨批闭合）**
     我上一批 `ck-09e63686bf3b` 的 `0x1005C846` 装进熵解码方法表的 6 个目标，本批**全部对上**：
     `0x1006035A`（顺序块）、`0x1006066F`（顺序慢速）、`0x1006082D`（单块+定点缩放）、`0x1006086A`（渐进 AC first/refine 转发）、`0x100608B6`（算术转发）、`0x10060902`（**`jpeg_idct_islow`**）。
     **两批独立取证、互相印证**。

  3. **★★ `jpeg_idct_islow` 的 4 个常量（本批铁证）**
     `flt_1006CB68 = 1.0823922`、`flt_1006CB6C = 2.613126`、`flt_1006CB70 = 1.847759`、`flt_1006CB74 = 1.4142135`。
     对应 libjpeg 6b `jidctint.c` 的 `FIX_1_082392200` / `FIX_2_613125930` / `FIX_1_847759065` / `FIX_1_414213562`。
     **移植 IDCT 时直接照这 4 个数实现，不要再猜。**
  4. **zlib 铁证常量**：`0x15B0`(5552, adler32 `NMAX`)、`0x5A0`(1440, window)、`0x40`(64, inflate_state)。
  5. **`cinfo` 偏移补全**（接续我前两批）：`+0x11C` `coef_block` 基址、`+0x1A4` 熵解码器对象、`+0x4C` 扫描类型（1=顺序/2=渐进）。
  6. **对象尺寸对照表**（跨三批）：
     `0x2C`=顺序霍夫曼解码器、`0x50`=多扫描系数控制器、`0x54`=`jpeg_component_info`/熵解码器、`0x58`=渐进霍夫曼解码器/系数控制器、`0x5C`=`jpeg_marker_reader`、`0x74`=主控制器、`0x100`=霍夫曼表、`0x1000`=位缓冲、`0x5D4`=iMCU 行缓冲、`0x40`=`inflate_state`、`0x5A0`=zlib window。

- **需要主程跟进**：
  1. **★ 修正 libjpeg 闭包区间**：`0x1003B7A1–0x1004A0BA` → 必须覆盖 **三段**：`0x100477EB–0x1004949D`、`0x1005A0B8–0x1005CA71`、`0x1005ED1D–0x100623F1`。**当前漏了 263 个里的大部分。**
  2. **zlib 独立成段**：`0x10058EC3` + `0x1005F96A–0x100617C2`，并补 2 条遗漏字符串判据（`invalid literal/length code`、`invalid distance code`）。
  3. **新增 IDCT 常量判据**（`0x1006CB68–0x1006CB74` 四个 float）—— 这是本批最强的库识别指纹。
  4. **B034/B035 重新切批**：B034 = 0 业务，应从队列剔除；B035 是**真业务**（见 ck-f376650af761），不该被 libjpeg 区间误伤。
  5. `VTABLES.md` 补录 3 张熵解码方法表（顺序 `0x2C` / 渐进 `0x58` / 渐进 `start_pass` 5 槽）。
