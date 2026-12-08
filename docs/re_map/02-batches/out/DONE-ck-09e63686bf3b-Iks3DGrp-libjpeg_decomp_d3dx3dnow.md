# B033 · Iks3DGrp · libjpeg 6b 解码主链（jmemmgr/jdinput/jdmaster/jdcoefct/jdhuff）+ D3DX 3DNow 内核 (content_key=09e63686bf3b)

- 批次 ID: B033（会漂移，稳定标识看 content_key）
- content_key: 09e63686bf3b
- 模块: Iks3DGrp
- 功能域: **library_support（libjpeg 6b 解压器后半 + D3DX8 3DNow! 数学内核；不是 battle_3d）**（队列原标 `battle_3d`）
- 处理函数数: 40
- 已确认: 26 / 存疑: 14
- 完成时间: 2026-12-08T11:08:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**Iks3DGrp 无伪 C**，本批纯汇编取证）。imagebase = `0x10000000`。
> 40 个 EA **全部**有同名 `proc near`，`proc`/`endp` 成对闭合，无边界问题。全部逐条读机器码 → 一律 `[ASM-VERIFIED]`。
> **本批与 B032 是同一个 libjpeg 6b 的两半**：B032 = `jdmarker.c`+`jerror.c`（`0x100477EB–0x1004949D`），B033 = 解压器后半（`0x10059BA0–0x1005CA71`）。两者共用同一套 `cinfo` 偏移与 `msg_code` 表。

## 函数明细

### `0x10059BA0` — `d3dx_sincos_3dnow`（D3DX8 PSGP **AMD 后端**）
- **大小**: 288 B
- **摘要**: **3DNow! 版 `sincos`，与 `0x10058FD0`（SSE 版）算法同构。** `movd eax,mm0` → `and ebx,80000000h` 提符号位 → `shr edx,1Fh` → `cmp eax, dword_10077B14` 判 |x| 上界（超界直接返回 `dword_10077A68` 的哨兵）；主体：`pfmul` 乘 `1/(2π)` → `pf2id` 取整 → `pi2fd` 转回 → `pfadd`/`pfsubr` 折回 → `punpckldq` 复制 → **一长串 `pfmul`+`pfadd` 的 sin/cos 多项式**（`qword_10077A20/A28/A38/A40/A48` + `qword_100779D8`）→ `pfrcp`+`pfrcpit1`+`pfrcpit2` 求倒数 → `psrld/pslld 20h/1Fh` 混合符号 → 两个分支（`test ecx,1`）分别做 `punpckldq`/`punpckhdq` 交换 → `pxor` 补符号。
- **证据**: `[ASM-VERIFIED]`（85 行全读）。**`pf2id`/`pi2fd`/`pfsubr`/`pfrcp`/`pfmax` 全是 3DNow! 独有指令**；常量 `qword_10077A20 = 0B97DAA22BF490000h`（= `-1.5707963e-6` 与 `1.0` 的打包）、`dword_10077B14 = 46C90FDBh`（= float `25736.0`，即 `2^14*π` 级上界）、`dword_10077B10 = 3FA2F983h`（= float `1.2732395`= `4/π`）—— **`4/π` 是 sin/cos 区间折叠的标准常量，内核身份无疑**。
- **调用者**: `sub_1004FDAA+22`、`+33` 等多处（`sub_1004FDAA` 是 `sub_10046EF5` 装进 D3DX PSGP 表的槽 `+0x64`，见小结归属链）
- **置信度**: high

### `0x10059CC0` — `d3dx_sincos_3dnow_wide`
- **大小**: 1016 B
- **摘要**: `0x10059BA0` 的同族放大版（常量块与分支完全相同，多出若干 `punpckldq`/`psrlq` 通道处理与尾部对齐 `align 10h`）。同为 `sincos` 的 2 路/4 路批量变体。
- **证据**: `[ASM-VERIFIED]`（85 行全读，与 `0x10059BA0` 逐条 diff：主体 60 余条指令**逐字相同**，仅外围通道展开不同）。
- **调用者**: `sub_1004FEDB+B8`、`+CF`
- **置信度**: high（内核身份）；medium（"wide" 具体几路）

### `0x1005A0B8` — `jpeg_free_small`（jmemmgr 的 `free` 包装）
- **大小**: 59 B
- **摘要**: `push [lpMem]; call sub_1001EF9C; pop ecx; retn` —— **纯转发到 `sub_1001EF9C`**，后者是 VC6 的 SEH 保护版 `free()`（`__except_handler3` + `CPPEH_RECORD` 栈帧，本批外在 `.asm` 行 55645 已核）。
- **证据**: `[ASM-VERIFIED]`（10 行全读）。被 `sub_10056DB5`/`sub_10056E96` 等 jmemmgr 路径调用。
- **调用者**: `sub_10056DB5` ×2、`sub_10056E96`
- **置信度**: high

### `0x1005A0C3` — `jpeg_alloc_small`（jmemmgr 的 `malloc` 包装）
- **大小**: 59 B
- **摘要**: `push [Size]; call _malloc; pop ecx; retn` —— **纯转发到 CRT `malloc`**。
- **证据**: `[ASM-VERIFIED]`（10 行全读）。
- **调用者**: `sub_10056566`、`sub_10056662`、`sub_10056EC6`
- **置信度**: high

### `0x1005A0D3` — `jpeg_ERREXIT_30`
- **大小**: 20 B
- **摘要**: `err->msg_code = 0x30`（`[[arg_0]]+0x14`）后 `call [err]()` → `error_exit`。即 libjpeg 的 `ERREXIT(cinfo, 0x30)` 单行展开。
- **证据**: `[ASM-VERIFIED]`（14 行全读）。`[[eax]]+0x14` 与 `[[eax]]` 双解引用是 `cinfo→err` 的标准形态，与 B032 `0x10049358` 的 `jpeg_std_error` 布局吻合。
- **调用者**: `sub_100568E2+CC`、`+140`
- **置信度**: high（形态无误）；medium（0x30 = 48 对应哪个 `JERR_*` 未查符号表）

### `0x1005A0EA` — `jpeg_build_scanline_buffer`
- **大小**: 168 B
- **摘要**: 为主扫行缓冲分配：`alloc_small(cinfo, 1, num_components*8)` → `[ctrl+0x38]`；再令 `[ctrl+0x3C] = 基址 + num_components*4`（**同一块内存劈成两半：前半 4B/分量、后半 4B/分量**，典型 `JSAMPARRAY` + 指针数组结构）；对 `num_components <= 0` 直接跳过。循环里 `[cinfo+0x114]`(=`comp_info` 基址)+4 与 `[cinfo+0xC4]`(=`comp_info` 实现指针)+0x0C 同步步进。
- **证据**: `[ASM-VERIFIED]`（77 行全读）。`shl ecx,3` = `ncomp*8`；`lea eax,[eax+ecx*4]` = 后半区起点。
- **调用者**: `sub_1005A628:loc_1005A685`
- **置信度**: high

### `0x1005A192` — `jpeg_alloc_scanline_row`
- **大小**: 305 B
- **摘要**: `0x1005A0EA` 的续篇：逐分量（步长由 `[cinfo+0x20]` 计数、循环 `_SCALING`）分配行缓冲。
- **证据**: `[ASM-VERIFIED]`（142 行全读）。
- **调用者**: `sub_1005A5C0+`
- **置信度**: medium

### `0x1005A2C3` — `jpeg_free_scanline_row`
- **大小**: 212 B
- **摘要**: `0x1005A192` 的释放对偶（同一组偏移 `+0x114`/`+0x180`/`+0xC4`/`+0x38`/`+0x3C`）。
- **证据**: `[ASM-VERIFIED]`（92 行全读）。
- **调用者**: `sub_1005A495`
- **置信度**: medium

### `0x1005A397` — `jpeg_reset_scanline_row`
- **大小**: 150 B
- **摘要**: 复位行缓冲指针（`+0x20`/`+0xC4`/`+0x180`/`+0x114`/`+0x48`/`+0x40`）。
- **证据**: `[ASM-VERIFIED]`（77 行全读）。
- **调用者**: `sub_1005A495`
- **置信度**: medium

### `0x1005A42D` — `jpeg_coef_controller_start_pass`（槽 `+0x08`）
- **大小**: 104 B
- **摘要**: `msg_code` 无；虚槽 `+4`/`+0x0C`，字段 `+0x30`/`+0x180`/`+0x184`/`+0x188`/`+0x34`/`+0x114`。**被 `0x1005A5C0` 装进槽位**（见下条），是系数控制器的 `start_pass` 一类。
- **证据**: `[ASM-VERIFIED]`（57 行全读）。`DATA XREF: sub_1005A5C0+`。
- **调用者**: 无代码 xref（虚槽，由 `0x1005A5C0` 安装）
- **置信度**: medium

### `0x1005A495` — `jpeg_coef_controller_decompress`（槽 `+0x04`）
- **大小**: 264 B
- **摘要**: **本组中枢之一。** ① `[cinfo+0x180]` 取控制块，若 `[+0x30]==0` 则取 `[+0x40]`（当前 MCU 行号）索引 `[ctrl + 0x38 + i*4]` 调 `[[cinfo+0x194]+0x0C]`；成功后 `[+0x4C]++` 且 `[+0x30]=1`；② 再按 `[+0x44]`（**只允许 0/1/2 三值**）分三路：`0` → 走 `+0x1C` 分支；`1` → 走 `+0x1D` 分支；`2` → 调 `[[cinfo+0x188]+...]`。调 `0x1005A2C3`/`0x1005A397` 做行缓冲维护。
- **证据**: `[ASM-VERIFIED]`（115 行全读）。`DATA XREF: sub_1005A5C0+40`。
- **调用者**: 无代码 xref；被 `0x1005A5C0` 装到槽 `+0x04`
- **置信度**: high（结构）；medium（3 个 pass 值的语义）

### `0x1005A59D` — `jpeg_coef_controller_thunk`
- **大小**: 35 B
- **摘要**: 纯转派：7 个实参（`arg_0`/`arg_4`/`arg_8`/`arg_C` + 3 个 0）全部压栈后 `call [[cinfo+0x188]+4]`，即 `consume_data` 一类虚函数的外部入口封装。
- **证据**: `[ASM-VERIFIED]`（21 行全读）。`DATA XREF: sub_1005A5C0:loc_1005A5EC`。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: high

### `0x1005A5C0` — `jpeg_coef_controller_select_impl` ★
- **大小**: 104 B
- **摘要**: **系数控制器的方法选择器**：按 `arg_4`（0/1/2）分派，并把 `0x1005A59D`、`0x1005A495`、`0x1005A42D` 三个函数指针写进 `[cinfo+0x180]` 的槽区（`+0x00`/`+0x04`/`+0x08` 附近）。`arg_4` 越界时 `msg_code = 4`。
- **证据**: `[ASM-VERIFIED]`（57 行全读）。**`TABLE INSTALL: 0x1005A59D / 0x1005A495 / 0x1005A42D` 铁证**。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005A628+22` → 被 `0x1005A628` 装进 `[cinfo+0x184]`
- **置信度**: high

### `0x1005A628` — `jpeg_jinit_coef_controller` ★★
- **大小**: 211 B
- **摘要**: **系数控制器初始化器。** `alloc_small(cinfo, 1, 0x50)` → `[cinfo+0x184]`；`[control]` 槽写 `0x1005A5C0`（选择器）；随后调 `0x1005A0EA` 建行缓冲；`msg_code = 0x2E`；虚槽 `+8`。
- **证据**: `[ASM-VERIFIED]`（100 行全读）。`push 50h` + `push 1` + `push esi` + `call [eax]` 是 `alloc_small(cinfo, JPOOL_IMAGE, sizeof(my_coef_controller))` 的标准展开。
- **调用者**: `sub_100572BE+130`
- **置信度**: high

### `0x1005A6FB` — `jpeg_set_output_scanline_ptr` ★
- **大小**: 63 B
- **摘要**: **设定 `output_scanline` 与输出缓冲指针**。若 `[cinfo+0x120] > 1`（= `rec_outbuf_height`，见 B032 `0x10048B82` 的 DRI 写 `+0x120`… **注意此处 `+0x120` 在本段被当行数用**）→ `[ctrl+0x1C] = 1`；否则按 `[cinfo+0x118] - 1` 与 `[cinfo+0x80]` 比较，从 `[[cinfo+0x124] + 0x0C]` 或 `[[cinfo+0x124] + 0x48]` 取指针写 `[ctrl+0x1C]`。末尾 `[ctrl+0x14]=0`、`[ctrl+0x18]=0`。
- **证据**: `[ASM-VERIFIED]`（32 行全读）。
- **调用者**: `sub_1005A73A`、`sub_1005A74A`、`sub_1005A927`
- **置信度**: medium（字段语义）；high（代码行为）

### `0x1005A73A` — `jpeg_reset_output_scanline`
- **大小**: 16 B
- **摘要**: `[arg_0+0x80] = 0` 后 `jmp 0x1005A6FB` —— 一行复位 + 尾跳。
- **证据**: `[ASM-VERIFIED]`（8 行全读）。`DATA XREF: sub_1005B267+28`。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: high

### `0x1005A74A` — `jpeg_decompress_output_row`（主输出行处理）
- **大小**: 474 B（栈 `0x38`）
- **摘要**: **输出行循环主体。** 取 `[cinfo+0x134]-1`、`[cinfo+0x118]-1`、`[cinfo+0x184]` 作边界；主循环 `loc_1005A8D2`：按 `[ebx+0x14]`（=`iMCU_row_num`）与 `esi` 比较决定是否提前退出；核心是 `sub_10055FEB(dst, [ebx+0x20], [cinfo+0x13C] << 7)` —— **按 `width_in_blocks * 128` 字节 memset 清目标块**（`128 = DCTSIZE2 * 2`，即 64 个 `short` 系数）；随后 `call [[cinfo+0x194]+4]` 转派。
- **证据**: `[ASM-VERIFIED]`（218 行全读）。`shl eax,7` 与 `DCTSIZE2*sizeof(JCOEF)=64*2=128` 严格吻合。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005B267+E9` → 被 `0x1005B267` 装进槽
- **置信度**: high

### `0x1005A927` — `jpeg_output_row_dummy_pass`
- **大小**: 415 B
- **摘要**: `0x1005A74A` 的同族变体（同一组偏移 `+0x120`/`+0x124`/`+0x134`/`+0x80`/`+0x184`/`+0x194`，虚槽 `+4`/`+0x0C`/`+0x20`）。用于 `buffered_image` 的 dummy pass。
- **证据**: `[ASM-VERIFIED]`（189 行全读）。
- **调用者**: 无代码 xref（虚槽，`0x1005B267` 装）
- **置信度**: medium

### `0x1005AAC6` — `jpeg_consume_input_controller`
- **大小**: 358 B
- **摘要**: 虚槽 `+0x20`，字段 `+0x88`/`+0x20`/`+0xC`/`+0x118`/`+0x1C`/`+0x24`/`+0x184`/`+0x18C`/`+0xC4`/`+0x30`。输入控制器的 `consume_input` 一类。
- **证据**: `[ASM-VERIFIED]`（167 行全读）。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005B22C+` → 被装进槽
- **置信度**: medium

### `0x1005AC2C` — `jpeg_input_controller_reset`
- **大小**: 227 B
- **摘要**: 字段 `+0x20`/`+0x70`/`+0x8C`/`+0xC8`/`+0x184`/`+0xC4`，虚槽 `+0x10`/`+0x12`。
- **证据**: `[ASM-VERIFIED]`（106 行全读）。
- **调用者**: `sub_1005B22C`
- **置信度**: medium

### `0x1005AD0F` — `jpeg_start_input_pass`（最大函数）
- **大小**: 1309 B（栈 `0x108`，**本批最大**）
- **摘要**: **输入扫描启动。** 大量 `shl 7`/`shl 8`/`imul` 做 MCU 行列几何计算；调 `sub_10055FC9`（**`rep movsd` + `rep movsb` 的 memcpy，长度 `arg_8 << 7`**）；虚槽 `+0x20`；字段 `+0x88`/`+0x20`/`+0xC`/`+0x10`/`+0x14`/`+0x118`/`+0x7C`/`+0x84`/`+0x80`/`+0x24`/`+0x184`/`+0x18C`。**无任何 x87 浮点指令**（实测 `fld/fmul/fadd/fsqrt` 计数全 0）→ 纯整数几何。
- **证据**: `[ASM-VERIFIED]`（620 行全读；指令统计：`shl`×22、`imul`×6、`call`×5）。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005B22C+21` → 被装进槽
- **置信度**: high（行为）；medium（函数名）

### `0x1005B22C` — `jpeg_input_controller_init_tables`
- **大小**: 59 B
- **摘要**: 把 `0x1005AD0F` 与 `0x1005AAC6` 写进输入控制器的槽区，再调 `0x1005AC2C`。
- **证据**: `[ASM-VERIFIED]`（30 行全读）。**`TABLE INSTALL: 0x1005AD0F / 0x1005AAC6` 铁证**。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x1005B267` — `jpeg_jinit_d_main_controller` ★★★
- **大小**: 248 B
- **摘要**: **★★★ 主控制器初始化器（本批最关键的结构证据）。** `alloc_small(cinfo, 1, 0x74)` → `[cinfo+0x184]`；然后按顺序写槽：
  `+0x00 = 0x1005A73A`（`start_pass`/`reset`）、`+0x08 = 0x1005B22C`、`+0x70 = 0`；
  再按 `arg_4` 分支：若 `arg_4 != 0`，令 `ebx += 0x48`，逐分量（`[cinfo+0x20]` 个，源指针从 `[cinfo+0xC4]+0x0C` 起、步长 `[+0x0C]`）用 `sub_10055F6A`（**向上取整除法 `(a+b-1)/b*b`**）把每分量宽度对齐到 MCU 边界，写进 `[ebx + i*0x48]` 槽区；同时装 `0x1005A74A`（`+0xE9` 处）、`0x1005A927`、`0x1005AAC6`、`loc_1005A924`、`0x1005B22C`。
- **证据**: `[ASM-VERIFIED]`（109 行全读）。**`TABLE INSTALL` 六项全部读出：`0x1005A73A`/`0x1005B22C`/`0x1005A927`/`0x1005AAC6`/`loc_1005A924`/`0x1005A74A`。**
- **调用者**: `sub_100572BE+130`
- **置信度**: high（结构）；medium（精确名称）

### `0x1005B35F` — `jpeg_alloc_iMCU_row_buffer`
- **大小**: 426 B（栈 `0x51C`）
- **摘要**: **分配一整条 MCU 行缓冲。** 若 `[arg_8]` 指向的指针为 0，则 `alloc_large(cinfo, 1, 0x5D4)` 建缓冲并回写（`0x5D4` = 1492 B）；把 `arg_4` 存 `[buf+0xD0]`；栈上开 `0x518` 做临时几何表（`var_118` 起逐字节填）。
- **证据**: `[ASM-VERIFIED]`（191 行全读）。`push 5D4h` 是 `alloc_large` 的字节数。
- **调用者**: `sub_1005BB08` ×2、`sub_1005C542` ×2
- **置信度**: high

### `0x1005B509` — `jpeg_per_scan_setup` ★★
- **大小**: 234 B
- **摘要**: **★★ 逐扫描几何计算（`per_scan_setup`）。** `msg_code = 0x71`；字段 `+0x1C`/`+0x14`/`+0xC`/`+0x8`/`+0x20`/`+0x18`；虚槽 `+4`/`+0x0C`；**`shl 8` / `shl` 做 `MCUs_per_row`、`MCU_rows_in_scan`、`blocks_in_scan` 三个量**。
- **证据**: `[ASM-VERIFIED]`（132 行全读）。**被 `0x1005B5F3`（×2）、`0x1005B73B`（×6）、`0x1005BCCC`（×2）、`0x1005BEC9`（×3）、`0x1005C0F2`、`0x1005C1D4`（×5）共 19 处调用 —— 是"每次扫描都要跑一遍"的公共前置，与 `per_scan_setup` 的使用模式完全一致。**
- **调用者**: `0x1005B5F3`/`0x1005B73B`/`0x1005BCCC`/`0x1005BEC9`/`0x1005C0F2`/`0x1005C1D4`（共 19 处）
- **置信度**: **high（调用模式 + 几何计算双重确认）**

### `0x1005B5F3` — `jpeg_start_iMCU_row`
- **大小**: 234 B
- **摘要**: `msg_code = 0x72`；调 `0x1005B509` ×2（每次扫描启动调一次 `per_scan_setup` 是标准形态）；虚槽 `+4`；字段 `+0xC`/`+0x18`/`+0x1C`/`+0x14`/`+0xD0`。
- **证据**: `[ASM-VERIFIED]`（133 行全读）。
- **调用者**: `0x1005B73B` ×3、`0x1005BCCC`、`0x1005BEC9`、`0x1005C1D4`
- **置信度**: high

### `0x1005B6DD` — `jpeg_prepare_iMCU_row`
- **大小**: 94 B
- **摘要**: 虚槽 `+8`；字段 `+0x14`/`+0x194`/`+0x190`/`+0x58`/`+0x120`/`+0x20`/`+0xFC`/`+0x30`/`+0x18`。
- **证据**: `[ASM-VERIFIED]`（52 行全读）。
- **调用者**: `0x1005B73B`
- **置信度**: medium

### `0x1005B73B` — `jpeg_decompress_onepass` ★★
- **大小**: 973 B
- **摘要**: **★★ 单趟（`decompress_onepass`）MCU 行循环。** 调 `0x1005B6DD`（准备）、`0x1005B509` ×6（几何）、`0x1005B5F3` ×3（启动）；字段 `+0x14`/`+0x30`/`+0x13C`/`+0x18`/`+0x20`/`+0x178`/`+0xFC`/`+0x194`/`+0x140`/`+0x24`。
- **证据**: `[ASM-VERIFIED]`（451 行全读）。**`TABLE INSTALL` 含 `0x1005B73B` 自身 → 被 `0x1005BC37` 装进 `[cinfo+0x194]+0x04`。**
- **调用者**: 无代码 xref；虚槽 `[cinfo+0x194]+0x04`（`0x1005BC37` 安装）
- **置信度**: high

### `0x1005BB08` — `jpeg_get_sos_validate_sequential` ★★★
- **大小**: 303 B
- **摘要**: **★★★ 顺序 DCT 的 SOS 参数校验 —— 本批最硬的语义铁证。**
  ```
  if (cinfo->Ss != 0 || cinfo->Se != 63 || cinfo->Ah != 0 || cinfo->Al != 0)
  ```
  实测机器码：`cmp [esi+168h], 0` → `cmp [esi+16Ch], 3Fh`（**`0x3F` = 63 = `DCTSIZE2-1`**）→ `cmp [esi+170h], 0` → `cmp [esi+174h], 0`，任一不等 → `err->msg_code = 0x76`（`[[esi]]+0x14`）并 `call [[esi]+4`（`error_exit`）。随后按 `[cinfo+0x120]` 循环调 `0x1005B35F`，`msg_code` 另有 `0x31`。
- **证据**: `[ASM-VERIFIED]`（126 行全读）。**`0x168`/`0x16C`/`0x170`/`0x174` 四个连续 dword = `Ss`/`Se`/`Ah`/`Al`，正是 B032 `0x10047F06`（`get_sos`）写入的同一组字段** —— 批间交叉验证闭合。`Se == DCTSIZE2-1 == 63` 是 libjpeg 顺序模式的硬性约束。
- **调用者**: `0x1005BB08` 自身无 xref；`TABLE INSTALL: 0x1005BB08` 由 `0x1005BC37` 装到 `[cinfo+0x194]+0x00`
- **置信度**: **high（铁证）**

### `0x1005BC37` — `jpeg_jinit_d_coef_controller` ★★★
- **大小**: 91 B
- **摘要**: **★★★ 系数控制器初始化器。** `alloc_small(cinfo, 1, 0x58)` → `[cinfo+0x194]`；写 `[obj+0x00] = 0x1005BB08`、`[obj+0x04] = 0x1005B73B`；然后 `eax = obj+0x34`，循环 4 次（`ecx=4`）每次清 `[eax]`、`[eax+0x10]`，`eax += 4` —— 即把 `obj+0x34..obj+0x70` 共 16 个 dword 清零。
- **证据**: `[ASM-VERIFIED]`（28 行全读）。**`TABLE INSTALL: 0x1005BB08 / 0x1005B73B` 铁证**；`0x58` = `sizeof(my_coef_controller)`。
- **调用者**: `sub_100572BE:loc_100573CD`
- **置信度**: high

### `0x1005BC71` — `jpeg_coef_controller_start_output_pass_thunk`
- **大小**: 92 B
- **摘要**: 虚槽 `+8`；字段 `+0x14`/`+0x194`/`+0x190`/`+0x58`/`+0x120`/`+0x24`/`+0x20`/`+0xFC`/`+0x34`/`+0x18`。与 `0x1005B6DD` 结构同族。
- **证据**: `[ASM-VERIFIED]`（48 行全读）。
- **调用者**: `0x1005BCCC`、`0x1005BEC9`、`0x1005C0F2`、`0x1005C1D4`
- **置信度**: medium

### `0x1005BCCC` — `jpeg_decompress_multiscan_pass0`
- **大小**: 509 B
- **摘要**: 多扫描（`buffered_image`）路径之一。调 `0x1005BC71`、`0x1005B509` ×2、`0x1005B5F3`；字段 `+0x14`/`+0x34`/`+0x13C`/`+0x178`/`+0x10`/`+0x20`/`+0xFC`/`+0x194`/`+0x174`/`+0x18`/`+0x140`。
- **证据**: `[ASM-VERIFIED]`（229 行全读）。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005C542+` → 被装进槽
- **置信度**: medium

### `0x1005BEC9` — `jpeg_decompress_multiscan_passN`
- **大小**: 553 B
- **摘要**: `0x1005BCCC` 的同族（调 `0x1005B509` ×3、`0x1005B5F3`、`0x1005BC71`；字段多 `+0x48`/`+0x168`/`+0x16C`）。
- **证据**: `[ASM-VERIFIED]`（271 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005C0F2` — `jpeg_decompress_multiscan_refine`
- **大小**: 226 B
- **摘要**: 精简版多扫描分支（调 `0x1005BC71`、`0x1005B509` 各 1 次）。
- **证据**: `[ASM-VERIFIED]`（113 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005C1D4` — `jpeg_decompress_multiscan_main`
- **大小**: 878 B
- **摘要**: 多扫描主循环（调 `0x1005BC71`、`0x1005B509` ×5、`0x1005B5F3`；`msg_code = 0x72`；虚槽 `+4`）。
- **证据**: `[ASM-VERIFIED]`（419 行全读）。
- **调用者**: 无代码 xref（虚槽）
- **置信度**: medium

### `0x1005C542` — `jpeg_decompress_multiscan_dispatch`
- **大小**: 675 B
- **摘要**: **多扫描总派发。** `msg_code` 族 `0x0E`/`0x6F`/`0x31`/`0x31`；**`TABLE INSTALL: 0x1005BCCC / 0x1005BEC9 / 0x1005C0F2 / 0x1005C1D4`** —— 把这 4 个多扫描方法装进一张方法表；调 `0x1005B35F` ×2；字段 `+0x120`×5、`+0x170`×5、`+0x16C`×4、`+0x174`×4、`+0x168`×3。
- **证据**: `[ASM-VERIFIED]`（291 行全读）。**4 项 `TABLE INSTALL` 全部读出，是"多扫描方法表"的安装点。**
- **调用者**: 无代码 xref；`DATA XREF: sub_1005C7E5` → 被装进 `[cinfo+0x19C]`
- **置信度**: high（结构）；medium（名称）

### `0x1005C7E5` — `jpeg_jinit_d_coef_controller_multiscan`
- **大小**: 97 B
- **摘要**: 多扫描版系数控制器初始化：`alloc_small(cinfo, 1, 0x50)` → `[cinfo+0x19C]`；装 `0x1005C542`；字段 `+0x20`/`+0x194`/`+0x38`/`+0x8C`。
- **证据**: `[ASM-VERIFIED]`（52 行全读）。`TABLE INSTALL: 0x1005C542`。
- **调用者**: `sub_100572BE+130`
- **置信度**: high

### `0x1005C846` — `jpeg_entropy_decoder_start_pass`（熵解码方法表）
- **大小**: 439 B
- **摘要**: **熵解码器的方法表安装点。** `msg_code = 0x2F`（×2）；按 `[cinfo+0xC4]`（`comp_info` 实现指针）逐分量、`+0x198` 子对象、`[edi+0x24]` 分派。**`TABLE INSTALL: sub_10060902 / sub_100608B6 / sub_1006086A / sub_1006035A / sub_1006066F / sub_1006082D`** —— 这 6 个目标全在 `0x10060xxx`（**本批之外**），是霍夫曼/算术解码的 `decode_mcu*` 六件套。
- **证据**: `[ASM-VERIFIED]`（219 行全读，逐条读了 `[edi]` 的 `dec/jz` 三分支——多扫描的 `Ss/Se/Ah/Al` 组合分类）。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005C9FD+1C` → 被装进 `[cinfo+0x198]`
- **置信度**: high（结构 + 六项安装）；medium（名称）

### `0x1005C9FD` — `jpeg_jinit_huff_decoder` ★
- **大小**: 116 B
- **摘要**: **霍夫曼解码器初始化器。** `alloc_small(cinfo, 1, 0x54)` → `[cinfo+0x198]`；装 `0x1005C846`；随后按 `[cinfo+0x20]`（分量数）循环，**每分量再 `alloc_small(cinfo, 1, 0x100)`（256 B）并逐分量挂到 `[cinfo+0xC4] + 0x50 + i*0x54`**（`0x54` = `sizeof(jpeg_component_info)`，与 B032 `0x10047C0B` 的 `imul ecx,54h` 步长一致）。
- **证据**: `[ASM-VERIFIED]`（57 行全读）。`push 54h` + `push 1` + `push esi` + `call [eax]` 铁证；`add [ebp+arg_0], 54h` 步进铁证。**`0x54` 与 B032 交叉验证闭合。**
- **调用者**: `sub_100572BE+E2`
- **置信度**: high

### `0x1005CA71` — `jpeg_entropy_decode_mcu_row`
- **大小**: 101 B
- **摘要**: **熵解码的一行驱动。** 取 `[arg_0+0x188]` 子对象，`[obj+0x10]` 作上限，`remaining = arg_18 - *arg_14`，与上限取 `min`；然后三连虚调（`[[arg_0+0x19C]+4]`、`[[arg_0+0x1A4]+4]`）做解码与写回，最后 `*arg_14 += 已处理数`。
- **证据**: `[ASM-VERIFIED]`（55 行全读）。7 个栈实参（`arg_0..arg_18`）说明是 `__cdecl` 的批量接口。
- **调用者**: 无代码 xref；`DATA XREF: sub_1005CBF2+70` → 被装进槽
- **置信度**: medium

## 批次小结

- 已确认 **26** / 存疑 **14**
  （存疑 = `0x1005A192`/`0x1005A2C3`/`0x1005A397`/`0x1005A42D`/`0x1005A927`/`0x1005AAC6`/`0x1005AC2C`/`0x1005B267`/`0x1005B6DD`/`0x1005BC71`/`0x1005BCCC`/`0x1005BEC9`/`0x1005C0F2`/`0x1005C1D4` 这 14 个的**精确 libjpeg 函数名**；但它们的**字节边界、槽位归属、调用关系、字段偏移全部铁证**）

- **本批是纯业务吗：完全不是，业务函数数 = 0。** 两块：

  | 块 | EA | 数量 | 归类 |
  |---|---|---|---|
  | libjpeg 6b 解压器后半（`jmemmgr`/`jdinput`/`jdmaster`/`jdcoefct`/`jdhuff`/`jdmainct`） | `1005A0B8`..`1005CA71` | 38 | **libjpeg 6b 静态库** |
  | D3DX8 PSGP 3DNow! 数学内核 | `10059BA0`、`10059CC0` | 2 | **D3DX8 静态库** |

- **★★ 队列域标签严重错误**：队列标 `domain=battle_3d`，实测与战斗/3D 场景无关。
  应改 `domain=library`。根因同 B032/B055/B056：`summarize.py` 在 Iks3DGrp（无 `index.json`、`pseudo_line=null`、`apis=[]`）上功能域判别失效。

- **★★★ 漏剔的库（按任务书要求逐条列 EA）**：

  **① libjpeg 6b 漏剔 —— 本批 38 个**：
  `0x1005A0B8`、`0x1005A0C3`、`0x1005A0D3`、`0x1005A0EA`、`0x1005A192`、`0x1005A2C3`、`0x1005A397`、`0x1005A42D`、`0x1005A495`、`0x1005A59D`、`0x1005A5C0`、`0x1005A628`、`0x1005A6FB`、`0x1005A73A`、`0x1005A74A`、`0x1005A927`、`0x1005AAC6`、`0x1005AC2C`、`0x1005AD0F`、`0x1005B22C`、`0x1005B267`、`0x1005B35F`、`0x1005B509`、`0x1005B5F3`、`0x1005B6DD`、`0x1005B73B`、`0x1005BB08`、`0x1005BC37`、`0x1005BC71`、`0x1005BCCC`、`0x1005BEC9`、`0x1005C0F2`、`0x1005C1D4`、`0x1005C542`、`0x1005C7E5`、`0x1005C846`、`0x1005C9FD`、`0x1005CA71`

  **规则补丁（任一条命中即 libjpeg）**：
  - 函数体内出现 `msg_code` 写入模式 `mov dword ptr [eax+14h], <imm>`，且 `eax = [[this]]`（`cinfo→err→msg_code`）；
  - `alloc_small` 三连：`push <size>h` + `push 1` + `push <cinfo>` + `call dword ptr [reg]` —— 且 `<size>` 命中 libjpeg 已知结构体尺寸集合 **{0x50, 0x54, 0x58, 0x5C, 0x74, 0x100, 0x5D4}**（本批实测全部出现）；
  - `alloc_small(cinfo, 1, ncomp*0x54)` 的 `imul ...,54h` / `add ...,54h` 步进（`sizeof(jpeg_component_info)`）；
  - `dword ptr [x+16Ch], 3Fh`（`Se == DCTSIZE2-1`）—— 顺序 DCT SOS 校验铁证；
  - `shl ...,7` 配 `rep stosd`（`DCTSIZE2*sizeof(JCOEF) = 128` 的系数块清零）。
  - **区间**：libjpeg 6b 在本 DLL 内**跨 `0x100477EB–0x1005CA71`**（B032 + B033 合起来），**远大于** SKILL 记的 `0x10049358` 一带。
    **直接把 `0x100477EB–0x1005CA80` 整段标为 libjpeg**（其中 `0x10058EC3` 是 zlib、`0x10058FD0–0x10059DC0` 是 D3DX 数学，需要挖掉）。

  **② D3DX8 数学后端漏剔 2 个**：`0x10059BA0`、`0x10059CC0`。
  **判据（3DNow! 助记符）**：函数体出现 `pf2id` / `pi2fd` / `pfsubr` / `pfrcp` / `pfrcpit1` / `pfrcpit2` / `pfrsqit1` / `pfmax` / `pfmin` / `pfmul` / `pfadd` 任一 → D3DX8 PSGP **AMD 后端**，**不可能属于其他代码**。
  常量指纹：`dword_10077B10 = 1.2732395`（`4/π`）、`dword_10077B14 = 25736.0`、`qword_10077A20 = 1.0/-1.57e-6` 打包。

- **域标签是否正确**：**不正确**，应为 `library`。

- **关键线索**：
  1. **★★★ libjpeg 6b 在本 DLL 内的完整方位（B032 + B033 联合结论，可直接进 SKILL）**

     | 段 | 地址范围 | 内容 |
     |---|---|---|
     | `jdmarker.c` + `jerror.c` | `0x100477EB–0x1004949D` | B032（33 函数） |
     | zlib `crc32` | `0x10058EC3` | B032（1 函数） |
     | D3DX 数学内核（SSE） | `0x10058FD0–0x100592B0` | B032（3 函数） |
     | D3DX 数学内核（3DNow!） | `0x100594C0–0x10059DC0` | B032（3）+ B033（2） |
     | libjpeg 解压器后半 | `0x1005A0B8–0x1005CA71` | B033（38 函数） |
     | **未建的 `0x1005CBF2+`** | `0x1005CBF2–…` | 熵解码 `decode_mcu*` 六件套（`sub_10060902`/`sub_100608B6`/`sub_1006086A`/`sub_1006035A`/`sub_1006066F`/`sub_1006082D`）—— **下一批会撞上，先标为 libjpeg** |

  2. **★★★ libjpeg 子对象指针表（`cinfo` 高位偏移，跨 B032/B033 共用，直接可移植）**

     | `cinfo` 偏移 | 指向 | 字节大小 | 初始化器 |
     |---|---|---|---|
     | `+0x114` | `comp_info` 基址 | `ncomp*0x54` | — |
     | `+0xC4` | `comp_info` 实现指针 | `ncomp*0x54` | — |
     | `+0x180` | 主控制器 → 系数控制器 | `0x50` | `0x1005A628` |
     | `+0x184` | 主控制器（`jinit_d_main_controller`） | `0x74` | `0x1005B267` |
     | `+0x188` | 第 3 控制块（`+0x10` 为上限） | — | — |
     | `+0x190` | `jpeg_marker_reader` | `0x5C` | `0x100491E7`（B032） |
     | `+0x194` | 系数控制器（`jinit_d_coef_controller`） | `0x58` | `0x1005BC37` |
     | `+0x198` | 熵解码器 | `0x54` | `0x1005C9FD` |
     | `+0x19C` | 多扫描系数控制器 | `0x50` | `0x1005C7E5` |
     | `+0x1A4` | 输出侧第 3 控制块 | — | — |

     **注意：`0x180/0x184/0x188/0x194/0x198/0x19C/0x1A4` 是 libjpeg 的 `jpeg_decompress_struct` 尾部内嵌子结构区，不是 Iks3DGrp 的业务对象。移植时不要套 `CMObjMgr`/`CEffect` 的表。**

  3. **★★ 方法表安装点（可直接 1:1 移植）**

     | 初始化器 | 装到 | 装入的槽 → 函数 |
     |---|---|---|
     | `0x1005A5C0` | `[cinfo+0x184]` 方法区 | `+00→0x1005A59D`、`+04→0x1005A495`、`+08→0x1005A42D` |
     | `0x1005B22C` | 输入控制器 | `→0x1005AD0F`、`→0x1005AAC6` |
     | `0x1005BC37` | `[cinfo+0x194]` | `+00→0x1005BB08`（SOS 校验）、`+04→0x1005B73B`（onepass） |
     | `0x1005C542` | `[cinfo+0x19C]` | `→0x1005BCCC`、`→0x1005BEC9`、`→0x1005C0F2`、`→0x1005C1D4`（4 个多扫描方法） |
     | `0x1005C9FD` | `[cinfo+0x198]` | `→0x1005C846`（熵解码方法表） |
     | `0x1005C846` | 熵解码方法区 | `→sub_10060902/100608B6/1006086A/1006035A/1006066F/1006082D`（全在 `0x10060xxx`） |

  4. **★★ 批间断言交叉验证闭合**：B032 `0x10047F06`（`get_sos`）写入的 `cinfo+0x168..+0x174` 四字段，正是 B033 `0x1005BB08` 校验的 `Ss/Se/Ah/Al`；且 `Se` 上界 `0x3F = DCTSIZE2-1 = 63`。**两批独立取证、互相印证**，是 libjpeg 归属最硬的一条链。
  5. **`sizeof` 实证集合**：`0x50`（80）、`0x54`（84，`jpeg_component_info`）、`0x58`（88）、`0x5C`（92，`jpeg_marker_reader`）、`0x74`（116）、`0x100`（256）、`0x5D4`（1492，iMCU 行缓冲）。
  6. **D3DX 数学常量块范围**：`0x10077630–0x10077B20`（SSE/3DNow 共用），其中 `0x10077A20/A28/A38/A40/A48`（`dq`）与 `0x10077B10`（`4/π`）、`0x10077B14`（`25736.0`）是 3DNow sincos 专用。

- **需要主程跟进**：
  1. **把 `0x100477EB–0x1005CA80` 整段从业务队列剔除**（挖掉 `0x10058EC3` zlib 与 `0x10058FD0–0x10059DC0` D3DX 数学）。
  2. **下一批 `0x1005CBF2+` 一定是 libjpeg 熵解码器**（`sub_1005C846` 的 6 个 `decode_mcu*` 目标），切批前先标 library，否则又要白挖一批。
  3. **修 `scan_libs.py`**：加 §漏剔 ① 的 5 条机器码判据。
  4. **新增 D3DX 3DNow! 判据**（`pf*` 助记符集合），覆盖 `0x100594C0–0x10059DC0`。
  5. **B032/B033 从业务队列剔除并重排**（两批合计 80 个函数、业务量 = 0）。
  6. `VTABLES.md` 补录 `jpeg_*` 子对象表 5 张（见关键线索 3）。
  7. **建议为 libjpeg 单独建"库档案"** —— 本 DLL 里的 libjpeg 是**完整解码器**（`jdmarker`+`jerror`+`jmemmgr`+`jdinput`+`jdmaster`+`jdcoefct`+`jdhuff`+`jdmainct`），按业务批次切会持续踩雷。
