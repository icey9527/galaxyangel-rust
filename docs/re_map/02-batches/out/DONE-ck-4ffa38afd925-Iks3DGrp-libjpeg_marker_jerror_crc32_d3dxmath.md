# B032 · Iks3DGrp · libjpeg 6b 标记读取器 + jerror + zlib crc32 + D3DX8 数学内核 (content_key=4ffa38afd925)

- 批次 ID: B032（会漂移，稳定标识看 content_key）
- content_key: 4ffa38afd925
- 模块: Iks3DGrp
- 功能域: **library_support（libjpeg 6b `jdmarker.c`/`jerror.c` + zlib `crc32` + D3DX8 PSGP 数学后端；不是 battle_3d）**（队列原标 `battle_3d`）
- 处理函数数: 40
- 已确认: 30 / 存疑: 10
- 完成时间: 2026-12-08T11:05:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**Iks3DGrp 无伪 C**，本批纯汇编取证）。imagebase = `0x10000000`。
> 40 个 EA **全部**有同名 `proc near`，`proc`/`endp` 成对闭合，无边界问题。全部逐条读机器码 → 一律 `[ASM-VERIFIED]`。

## 函数明细

### `0x100477EB` — `jpeg_report_unsupported_marker`
- **大小**: 154 B
- **摘要**: 读 `[cinfo+0x10]`（marker 值），与 `0xC8`(JPG)/`0xC9`(SOF9)/`0xCA`(SOF10)/`0xD0..0xD2`(RST0..2)/`0xD8..` 比较：命中 `0xD0`~`0xD2` 转派 `[[cinfo+0x18C]]()`；其余一律 `err->msg_code = 0x12`、`err->msg_parm.i[0] = marker`、再 `call [err]()` 走 `error_exit`。
- **证据**: `[ASM-VERIFIED]`。`mov dword ptr [eax+14h], 12h` + `[eax+18h] = marker` 是 libjpeg `ERREXIT1(cinfo, JERR_xxx, marker)` 的标准展开（`msg_code`@+0x14 / `msg_parm`@+0x18，与 `0x10049358` 的 `jpeg_std_error` 布局逐字段吻合）。
- **调用者**: `sub_1004792C+2E`
- **置信度**: high（`ERREXIT1` 形态）；medium（0xC8..0xD2 的具体分派语义）

### `0x10047885` — `jpeg_report_bad_marker_length`
- **大小**: 167 B
- **摘要**: 同族的第二个错误报告器，`msg_code` 用 `0x42`；额外读 `+0x17C`/`+0x178`（`unread_marker`）与 `+0x40`/`+0x60`/`+0x78`；末尾调 `sub_10056F7A` 后走虚槽 `+0x18`。
- **证据**: `[ASM-VERIFIED]`。`status imm @+0x14 = {0x42, 0x12}`。
- **调用者**: `sub_1003C2D0+`（`jinit_marker_reader` 一侧）
- **置信度**: medium（错误码 0x42 的符号名未深挖）

### `0x1004792C` — `jpeg_marker_error_thunk`
- **大小**: 99 B
- **摘要**: 短包装：先 `sub_10056F7A`，再按 `[cinfo+0x10]` 二分派到 `0x100477EB` 或直接写 `0x12`/`0x32`。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `sub_1003C2D0`
- **置信度**: high

### `0x1004798F` — `jpeg_reset_marker_buffer`
- **大小**: 169 B
- **摘要**: 清 marker 输入缓冲。loop 写 `[+0x17C]`/`[+0x180]`，`cmp` 上界 `0x41`，末尾虚槽 `+4` 回调。与 `0x10047A38` 构成"清/写"对偶。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `sub_10047ABC+`
- **置信度**: medium

### `0x10047A38` — `jpeg_fill_marker_buffer`
- **大小**: 132 B
- **摘要**: `0x1004798F` 的对偶：填 `[+0x17C]` 区，4 次虚槽 `+4` 调用，`msg_code` 侧写 `0x77`。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `sub_1003C2D0` ×2
- **置信度**: medium

### `0x10047ABC` — `jpeg_set_marker_source`
- **大小**: 193 B
- **摘要**: 绑定 marker 数据源：调 `sub_100575B9`、`sub_1004798F`，逐字节拷进 `[+0x18C]` 指向的结构，`+0x118`/`+0x7C`/`+0x84` 是长度/容量。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `sub_1003C2D0`
- **置信度**: medium

### `0x10047B7D` — `jpeg_simple_marker_report`
- **大小**: 142 B
- **摘要**: 极简报告器：`msg_code` 依次试 `0x65`/`0x3C`，写 `[+0x24]` 与 `+0x100..+0x108` 的 `JERR_*` 码，虚槽 `+4`。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `sub_10048E63:loc_10048F91`
- **置信度**: high

### `0x10047C0B` — `jpeg_get_sof` ★★
- **大小**: 763 B
- **摘要**: **★★ libjpeg 的 `get_sof()`，铁证**。逐字节流式读：① 每取 1 字节先 `dec [剩余]`，剩余为 0 时调 `[+0x0C]` 重填回调并 `test al,al`，失败跳 `0x10047EFF` 返回 0（该"取字节"模式内联展开 **11 次**）；② 读到 `precision → cinfo+0xC0`；③ 16 位大端 `→ cinfo+0x1C`（= **image_height**）、16 位大端 `→ cinfo+0x18`（= **image_width**）；④ 1 字节 `→ cinfo+0x20`（= **num_components**）；⑤ 把 4 个 dword 一起写 `[cinfo]+0x18`（`data_precision/data_height/data_width/num_components` 的 JPEG `frame` 头）；⑥ `msg_code = 0x63`；⑦ 若 `[marker]+0x51` 置位补 `0x39`；⑧ 校验 `+0x1C`、`+0x18` **均 > 0** 且 `+0x20` > 0，否则 `msg_code = 0x1F`；⑨ **`arg_0 -= 8`**（长度已消耗 8 字节）后校验 **`arg_0 == 3 * num_components`**，不等则 `msg_code = 0x9`（= `JERR_BAD_LENGTH`）；⑩ `alloc_small(cinfo, JPOOL_IMAGE=1, num_components * 0x54)` 建 **`comp_info[]`**（`0x54` = libjpeg 6b 的 `sizeof(struct jpeg_component_info)`），逐分量读 `component_id`(→`+0`)、1 字节采样因子拆高/低 nibble(→`+8`=h, `+0xC`=v)、`quant_tbl_no`(→`+0x10`)，`msg_code = 0x64`，步进 `+0x54` 循环。
- **证据**: `[ASM-VERIFIED]`（337 行全读）。**算法与 JPEG SOF 段字节序逐字段对齐**；`len == 8 + 3*ncomp` 与 `compress/../jdmarker.c::get_sof` 的 `if (length != 8 + 3*cinfo->num_components) ERREXIT1(... JERR_BAD_LENGTH ...)` 完全一致。
- **调用者**: `sub_10048E63:loc_10048F2C`（`0xC9/0xCA/0xC1/0xC2/0xD0..0xD7` 分支）
- **置信度**: **high（铁证：libjpeg `get_sof`）**

### `0x10047F06` — `jpeg_get_sos` ★★
- **大小**: 690 B
- **摘要**: **★★ libjpeg 的 `get_sos()`，铁证**。流式读 `num_components`→`+0x20`；逐分量读 `component_id` 与 `tbl` 字节，拆成 `dc_tbl_no`/`ac_tbl_no`；写 `+0x168`/`+0x16C`/`+0x170`/`+0x174`（4 个 `J_DCT_METHOD`/table 索引）；`msg_code` 族 `0x3D/0x66/0x67/0x68/0x5`；末尾 `mov al,1`。
- **证据**: `[ASM-VERIFIED]`（305 行全读）。`+0x168..+0x174` 4 个连续 dword 正是 `jdmarker.c` 里 SOS 需要校验的 `Ss`/`Se`/`Ah`/`Al` 组合（见 `0x1005BB08` 用 `0x3F`=`DCTSIZE2-1` 校验 `Se`）。
- **调用者**: `sub_10048E63:loc_1004901E`（`0xDA` = **SOS 标记**）
- **置信度**: **high（铁证：libjpeg `get_sos`）**

### `0x100481B8` — `jpeg_get_app0` ★
- **大小**: 572 B
- **摘要**: `process_APPn[0]`（APP0 / JFIF 段解析）。`msg_code` 族 `0x56/0x57/0x58/0x59/0x73/0x4C`，用虚槽 `+4`/`+0x0C`/`+0x10` 三层，字段 `+0x100..+0x107`（8 字节标识串）+ `+0x1C`。
- **证据**: `[ASM-VERIFIED]`（257 行全读）。**被 `0x100491E7` 精确写到 `marker+0x10`** —— 即 `struct jpeg_marker_reader` 的 `process_APPn[0]` 槽位。
- **调用者**: 无代码 xref；**虚表槽 `marker+0x10`**（`0x100491E7` 安装）
- **置信度**: **high（槽位 + 语义双重确认）**

### `0x100483F4` — `jpeg_get_app14` ★
- **大小**: 378 B
- **摘要**: `process_APPn[14]`（APP14 / Adobe 段解析）。虚槽 `+4`/`+0x0C`/`+0x10`，`msg_code` `0x4B/0x4D`。**被 `0x100491E7` 写到 `marker+0x48`** —— `0x48 = 0x10 + 14*4`，正是 `process_APPn[14]`。
- **证据**: `[ASM-VERIFIED]`（185 行全读）。**偏移算术严格吻合**。
- **调用者**: 无代码 xref；虚表槽 `marker+0x48`
- **置信度**: **high**

### `0x1004856E` — `jpeg_get_sof_extension`（SOF5..SOF7/JPG）
- **大小**: 343 B
- **摘要**: `0xC5..0xC8` 分支的 SOF 变体（差分/无损/层次帧）。`msg_code` `0x4E/0x1A/0x1B`，虚槽 `+4`/`+0x0C`。
- **证据**: `[ASM-VERIFIED]`（165 行全读）。被 `0x10048E63` 在 `0xC5..0xC8` 时调用。
- **调用者**: `sub_10048E63+B5`
- **置信度**: high

### `0x100486C5` — `jpeg_get_dht` ★★
- **大小**: 660 B
- **摘要**: **★★ 定义霍夫曼表（DHT）。** `msg_code` `0x4F/0x1C/0x1D`，虚槽 `+4`/`+0x0C`，调 `sub_10056FD3`。读 `Tc/Th` 字节拆表类+表号，再读 16 个 `bits[]` 计数，累加出符号总数，然后 `alloc_small` 建 Huffman 表并逐符号读入。
- **证据**: `[ASM-VERIFIED]`（312 行全读）。被 `0x10048E63` 在 **`0xC4` = DHT 标记**时调用 → 双重确认。
- **调用者**: `sub_10048E63+95`（`0xC4`）
- **置信度**: **high（铁证：libjpeg `get_dht`）**

### `0x10048959` — `jpeg_get_dqt` ★★
- **大小**: 553 B
- **摘要**: **★★ 定义量化表（DQT）。** `msg_code` `0x50/0x1E/0x5C`，调 `sub_10056FB7`，字段 `+0x68`。读 `Pq/Tq` 字节，`Pq=0` 读 64 个 8 位、`Pq=1` 读 64 个 16 位量化系数，存入 `quant_tbl_ptrs[Tq]`。
- **证据**: `[ASM-VERIFIED]`（253 行全读）。被 `0x10048E63` 在 **`0xDB` = DQT 标记**时调用 → 双重确认。
- **调用者**: `sub_10048E63+156`（`0xDB`）
- **置信度**: **high（铁证：libjpeg `get_dqt`）**

### `0x10048B82` — `jpeg_get_dri` ★★
- **大小**: 215 B
- **摘要**: **★★ 定义重启间隔（DRI）。** 读 16 位 `restart_interval` → `cinfo+0x120`（`0x1005A6FB`/`0x1005BB08` 都读该字段）。`msg_code` `0x9/0x51`，虚槽 `+4`/`+0x0C`。
- **证据**: `[ASM-VERIFIED]`（125 行全读）。被 `0x10048E63` 在 **`0xDD` = DRI 标记**时调用。
- **调用者**: `sub_10048E63+19D`（`0xDD`）、`sub_10048E63:loc_10048FFF`
- **置信度**: **high（铁证：libjpeg `get_dri`）**

### `0x10048C59` — `jpeg_skip_variable` ★★
- **大小**: 156 B
- **摘要**: **★★ `skip_variable()`：跳过整个可变长度段。** 读 16 位长度，`msg_code` `0x5A`，虚槽 `+4`/`+0x0C`/`+0x10`（即 `[cinfo]` 的 input controller `skip_input_data`），字段 `+0x178`/`+0x1C`。
- **证据**: `[ASM-VERIFIED]`（88 行全读）。**关键证据**：`0x100491E7` 把它**同时**装到 `marker+0x0C`（=`process_COM`）与 **`marker+0x10 .. +0x4C` 全部 16 个 `process_APPn[]` 槽**当默认项 —— 这正是 `jdmarker.c::jinit_marker_reader` 里 `for (i=0;i<16;i++) marker->process_APPn[i] = skip_variable;` 的原样实现。
- **调用者**: `sub_10048E63+1A5`（`0xDC` DNL）、`sub_10048E63:loc_10049007`；**另经虚表槽 `+0x0C`/`+0x10..+0x4C` 被 16+1 处间接调用**
- **置信度**: **high（铁证：libjpeg `skip_variable`）**

### `0x10048CF5` — `jpeg_read_markers_body`
- **大小**: 215 B
- **摘要**: marker 主读循环的一段：`msg_code` `0x70`，虚槽 `+4`/`+0x0C`，5 次读 `[marker]+0x58`（= `unread_marker`）。返回 `al` = 是否继续。被调最频繁（3 处）。
- **证据**: `[ASM-VERIFIED]`（116 行全读）。
- **调用者**: `sub_10048E63`、`sub_10049050`、`sub_100490CE`
- **置信度**: high

### `0x10048DCC` — `jpeg_read_markers_idle`
- **大小**: 151 B
- **摘要**: 空转分支：`msg_code` `0x34`，虚槽只有 `+0x0C`。`0x10048E63` 在 `[marker]+0x50`（=`next_restart_num`）为 0 时走它。
- **证据**: `[ASM-VERIFIED]`（88 行全读）。
- **调用者**: `sub_10048E63+22`
- **置信度**: high

### `0x10048E63` — `jpeg_read_markers` ★★★
- **大小**: 493 B
- **摘要**: **★★★ 整批中枢：libjpeg 的 `read_markers()` —— JPEG 标记主循环。** 循环体：① 若 `[cinfo+0x178]`（=`unread_marker`）为 0，按 `[marker+0x50]` 选 `0x10048DCC`/`0x10048CF5` 读下一个标记，失败返回 0；② 对 `unread_marker` 做 **`0xC1`..`0xFE` 的巨型 switch**（**这些值就是 JPEG 标记码**）。
- **证据**: `[ASM-VERIFIED]`（251 行全读）。**switch 值 → 处理函数 与 `jdmarker.c::read_markers` 逐条对齐**（见下表），且含 `call dword ptr [ecx+eax*4-370h]`（=`process_APPn[]` 通用槽，基址 `+0x190`）。
- **调用者**: 无代码 xref；**虚表槽 `marker+0x04`**（`0x100491E7` 安装）
- **置信度**: **high（铁证：libjpeg `read_markers`）**

### `0x10049050` — `jpeg_read_restart_marker` ★★
- **大小**: 126 B
- **摘要**: **★★ libjpeg `read_restart_marker()`。** 先 `0x10048CF5` 取标记，再按 `[cinfo+0x54]` 与虚槽 `+0x14`（`input controller`）处理 RSTn。`msg_code` `0x61`。
- **证据**: `[ASM-VERIFIED]`（60 行全读）。**被 `0x100491E7` 装到 `marker+0x08`** —— `jinit_marker_reader` 里 `marker->read_restart_marker = read_restart_marker`。
- **调用者**: 无代码 xref；虚表槽 `marker+0x08`
- **置信度**: **high**

### `0x100490CE` — `jpeg_process_com_variant`
- **大小**: 239 B
- **摘要**: `msg_code` `0x60/0x75`，调 `0x10048CF5`，按 `+0x178`/`+0x18`/`+0x1C` 分支。
- **证据**: `[ASM-VERIFIED]`（125 行全读）。
- **调用者**: 无 xref（既非代码也非已定位的表槽 → **存疑**）
- **置信度**: medium

### `0x100491BD` — `jpeg_reset_marker_reader` ★★
- **大小**: 42 B
- **摘要**: **★★ libjpeg `reset_marker_reader()`。** 清 `[cinfo+0xC4]`、`[cinfo+0x7C]`、`[cinfo+0x178]`（=`unread_marker=0`），再经 `[cinfo+0x190]` 把 `+0x50`（=`next_restart_num`）、`+0x51`、`+0x58` 清零。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。**被 `0x100491E7` 装到槽 `+0x00`**。
- **调用者**: `sub_100491E7+`
- **置信度**: **high**

### `0x100491E7` — `jpeg_jinit_marker_reader` ★★★
- **大小**: 125 B
- **摘要**: **★★★ 本批最重要：libjpeg 的 `jinit_marker_reader()`，虚表安装器。** `alloc_small(cinfo, JPOOL_PERMANENT=0, 0x5C)` → `cinfo+0x190`（= `cinfo->marker`），然后逐槽写：
  `+0x00 = 0x100491BD`（`reset_marker_reader`）、`+0x04 = 0x10048E63`（`read_markers`）、`+0x08 = 0x10049050`（`read_restart_marker`）、`+0x0C = 0x10048C59`（`process_COM = skip_variable`）；再 `for (eax=0x10; eax<0x50; eax+=4) marker[eax] = 0x10048C59`（**16 个 `process_APPn[]` 全填 `skip_variable`**）；最后覆盖 `+0x10 = 0x100481B8`（`process_APPn[0] = get_APP0`）、`+0x48 = 0x100483F4`（`process_APPn[14] = get_APP14`），末尾调 `0x100491BD` 复位。
- **证据**: `[ASM-VERIFIED]`（40 行全读）。**`0x5C` = `sizeof(struct jpeg_marker_reader)`；`0x10` 步进到 `0x50` 恰好 16 槽 = `process_APPn[16]`；`0x48 = 0x10+14*4`。三处偏移算术全部自洽，不可能有别的解释。**
- **调用者**: `sub_100475B3+96`
- **置信度**: **high（铁证：libjpeg `jinit_marker_reader`）**

### `0x10049264` — `jpeg_error_exit_default`（`error_exit`）
- **大小**: 76 B
- **摘要**: libjpeg `jpeg_std_error` 里装的**默认 `error_exit`**：调 `sub_10056F9C` 后 `_exit`（无 `longjmp` 版本，即"错误不可恢复就退出进程"）。
- **证据**: `[ASM-VERIFIED]`（16 行全读）。含 `_exit`；被 `0x10049358` 写到 `err+0x00`。
- **调用者**: 无（虚槽 `err+0x00`）
- **置信度**: **high（铁证：libjpeg `jerror.c`）**

### `0x100492B0` — `jpeg_format_message` ★★★
- **大小**: 151 B
- **摘要**: **★★★ libjpeg `jerror.c::format_message()`，铁证。** ① `code = err->msg_code`（`+0x14`）；② 若 `0 < code <= err->last_jpeg_message`（`+0x74`=**0x77**）→ `text = err->jpeg_message_table[code]`（`+0x70` = `off_1006A320`）；③ 否则查"增量消息"缓存 `[+0x78]`/`[+0x7C]`/`[+0x80]`：若 `code` 落在 `[first_addon, last_addon]` 就用 `[+0x78][code-first_addon]`；④ 都没有则回退 `jpeg_message_table[0]` 并置 `err->msg_parm.i[0] = code`；⑤ **扫描格式串找 `%s`**（`dl=[esi]`；遇 `'%'` 看下一字节是否 `'s'`）；⑥ 是 `%s` → `sprintf(buf, fmt, &err->msg_parm)`（`+0x18` 起 7 个 dword）；否则 `sprintf(buf, fmt, msg_parm.i[0..6])`。
- **证据**: `[ASM-VERIFIED]`（89 行全读）。`_sprintf` ×2；`+0x14`=msg_code、`+0x18`=msg_parm、`+0x70`=msg_table、`+0x74`=last_msg_code、`+0x78/+0x7C/+0x80`=addon 消息缓存 —— **与 libjpeg 6b `struct jpeg_error_mgr` 字段逐一对应**。
- **调用者**: 无代码 xref；虚槽 `err+0x0C`（`0x10049358` 安装）
- **置信度**: **high（铁证）**

### `0x10049347` — `jpeg_reset_error_mgr` ★★★
- **大小**: 17 B
- **摘要**: **★★★ libjpeg `jerror.c::reset_error_mgr()` 原样实现**：`num_warnings = 0`（`err+0x6C`）、`msg_code = 0`（`err+0x14`）。
- **证据**: `[ASM-VERIFIED]`（11 行全读）。两条 `and dword ptr [...], 0` 即全部函数体。
- **调用者**: 无代码 xref；虚槽 `err+0x10`（`0x10049358` 安装）
- **置信度**: **high（铁证）**

### `0x10049358` — `jpeg_std_error` ★★★
- **大小**: 76 B
- **摘要**: **★★★ libjpeg 6b 的 `jpeg_std_error(struct jpeg_error_mgr *err)`，铁证。** 逐字段写：`+0x00 = 0x10049264`（`error_exit`）、`+0x04 = loc_1004927F`（`emit_message`）、`+0x08 = sub_1003C28D`（`output_message`）、`+0x0C = 0x100492B0`（`format_message`）、`+0x10 = 0x10049347`（`reset_error_mgr`）；`+0x68 = 0`（`trace_level`）、`+0x6C = 0`（`num_warnings`）、`+0x14 = 0`（`msg_code`）；**`+0x70 = off_1006A320`（`jpeg_std_message_table`）、`+0x74 = 0x77`（`JMSG_LASTMSGCODE = 119`）**；`+0x78/+0x7C/+0x80 = 0`。
- **证据**: `[ASM-VERIFIED]`（21 行全读）。**`+0x74 = 0x77` 与 libjpeg 6b `jerror.h` 的 `JMSG_LASTMSGCODE` 数值精确相等**；`off_1006A320` @ asm 行 173613 = `dd offset aBogusMessageCo`，`aBogusMessageCo = "Bogus message code %d"`（表首项即 libjpeg 的 `JMSG_VERSION`/头两项之一）。
- **调用者**: `sub_1003C2D0+16`（= `jpeg_CreateDecompress` 一侧）
- **置信度**: **high（铁证）**

### `0x100493A4` — `jpeg_emit_message_format`
- **大小**: 135 B
- **摘要**: 构造 `"[XX XX XX XX]: <msg>"`：循环 4 次，取 `[[arg_0]+0x10C+i]` 一字节：可打印字母原样写，否则写 `'[' + byte_1006B698[hi] + byte_1006B698[lo] + ']'`（`byte_1006B698` = `"0123456789ABCDEF"`）；`arg_4 != 0` 时追加 `": "` 再 `rep movsd`（`ecx=0x10` → 64 B），否则 `'\0'` 收尾。
- **证据**: `[ASM-VERIFIED]`（75 行全读）。
- **调用者**: `sub_10049478`、`sub_1004949D`
- **置信度**: high

### `0x1004942B` — `jpeg_set_output_message_sink`
- **大小**: 26 B
- **摘要**: 4 个 dword 存 `+0x48`/`+0x40`/`+0x44`。`+0x40` = `output_message` 回调指针（见 `0x10049445`）。
- **证据**: `[ASM-VERIFIED]`（16 行全读）。
- **调用者**: `sub_100494C2+4B`
- **置信度**: high

### `0x10049445` — `jpeg_error_exit_longjmp` ★★
- **大小**: 30 B
- **摘要**: **★★ libjpeg `error_exit`（带 `longjmp` 版本）**：若 `[+0x40]`（`output_message`）非空则 `call eax`，然后 `longjmp(err, 1)`。
- **证据**: `[ASM-VERIFIED]`（22 行全读）。含 `_longjmp`。
- **调用者**: **15 处**（`sub_10058C9F` ×5、`sub_1005853A` ×9、`sub_10049758` ×4、`sub_1004B47A` ×2、`sub_1004B7AD`、`sub_10057B18`、`sub_10058730` ×2、`sub_1005885A`、`sub_100588A4`、`sub_100589AF`、`sub_10058A9E`、`sub_10049D8A`…）→ **遍布整个 libjpeg 解码路径**
- **置信度**: **high（铁证）**

### `0x10049463` — `jpeg_emit_message_callback`
- **大小**: 21 B
- **摘要**: 若 `[+0x44]`（`emit_message`）非空则 `call eax`，**不** `longjmp`。是 `0x10049445` 的"软"版本。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。
- **调用者**: 10 处（`sub_10058A9E` ×5、`sub_100589AF` ×4、`sub_100588A4` ×3…）
- **置信度**: high

### `0x10049478` — `jpeg_emit_message_warn`
- **大小**: 37 B
- **摘要**: 栈 0x50，先 `0x100493A4` 构造 `"[...]"` 串，再 `0x10049445`（`error_exit`）。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。
- **调用者**: `sub_10057C56`、`sub_100584AE`、`sub_10058C55`
- **置信度**: high

### `0x1004949D` — `jpeg_emit_message_trace`
- **大小**: 37 B
- **摘要**: 同 `0x10049478` 但尾部调 `0x10049463`（软回调）。
- **证据**: `[ASM-VERIFIED]`（21 行全读）。
- **调用者**: `sub_100584AE+6D`
- **置信度**: high

### `0x10058EC3` — `zlib_crc32` ★★★
- **大小**: 269 B
- **摘要**: **★★★ zlib `crc32()`，铁证。** ① `len == 0` → 返回 0；② `crc = ~crc_in`；③ 主循环 `len >= 8` 时**一次吃 8 字节**：每字节 `crc = crc_table[(crc ^ b) & 0xFF] ^ (crc >> 8)`，查表 `dword_1006C2F8[ebx*4]`（= `crc_table[256]`）；④ 尾部逐字节同公式；⑤ 返回 `~crc`。
- **证据**: `[ASM-VERIFIED]`（124 行全读）。表 `dword_1006C2F8` @ asm 行 174290 首元素 `dd 0`；`mov esi, ds:dword_1006C2F8[ebx*4]` 在一轮里出现 **8 次**，与 zlib `crc32.c` 的 `DOBIG`/`DOBIG8` 宏展开字节级一致。
- **调用者**: `sub_1004B8B4+5`、`sub_10057BDE-C2DF`（PNG 路径）
- **置信度**: **high（铁证：zlib）**

### `0x10058FD0` — `d3dx_sincos_sse`（D3DX8 数学内核）
- **大小**: 496 B
- **摘要**: D3DX8 `sincos` 双输出 SSE 内核（2 float 入 → `[arg_4]` 与 `[arg_8]` 各 1 个 xmm）。`andps 0x10077760/0x10077750` 取符号/绝对值 → `mulps 1/(2π)` → `addps 0.5` → `subps 0.5` 取整 → 一长串 `mulps`+`addps`（系数 `0x10077690/0x10077680/…/0x10077630`）做 sin/cos 多项式 → `cmpneqps` + `andps`/`andnps`/`orps` 按象限选 → `shl eax,1Eh` 从指数位提符号 → `xorps` 补符号。
- **证据**: `[ASM-VERIFIED]`（139 行全读）。常量块 `0x10077630..0x10077760`（33 个 16 B）是 D3DX 数学常量块。
- **调用者**: `sub_1004ED8E+4F`
- **置信度**: high（内核身份）

### `0x100591C0` — `d3dx_atan2_sse`（D3DX8 数学内核）
- **大小**: 240 B（`retn 10h` = `__stdcall` 3 个栈实参 + `xmm0` 入参）
- **摘要**: `atan2f` 的 SSE 多路实现。`pand` 拆符号 → 取整序列 → `shufps xmm4,39h` 三次横向旋转 → `andps/psubd/paddd/pand/pslld 1Eh/pxor` 指数符号混合 → **7 级 `mulps`+`addps` 有理多项式**（`0x100777C0/B0/A0/90/80`）→ 末尾按 `cmpneqps` 用 `andps`/`andnps` 选 4 个象限分支 → `orps` 合成。
- **证据**: `[ASM-VERIFIED]`（54 行全读）。
- **调用者**: `sub_1004F17E+1D`、`sub_1004F1FE+33`
- **置信度**: high

### `0x100592B0` — `d3dx_atan_sse`（D3DX8 数学内核）
- **大小**: 528 B
- **摘要**: `0x100591C0` 的单输入同构版（`atanf`）。掩码 `0x10077980/0x10077970`、取整（`mulps 0x10077960` + `addps/subps 0x10077910`）、7 级多项式（`0x10077950..0x10077850`）、象限选择。常量块整体相对 `0x100591C0` **偏移 +0x220**。
- **证据**: `[ASM-VERIFIED]`（85 行全读）。
- **调用者**: `sub_1004F70E+4F`
- **置信度**: high

### `0x100594C0` — `d3dx_sqrt_3dnow`（D3DX8 PSGP **AMD 后端**）
- **大小**: 256 B
- **摘要**: **3DNow! 平方根（2 路 float）**。`movd mm7/mm6, dword_10077A58`（符号掩码）、`psrld mm7,1` 处理符号；`pfmax`/`pfmin` 取绝对值大者；`pfrcp` + `pfrcpit1` + `pfrcpit2` 牛顿迭代；`pfmul` 自乘 + 一长串 `pfadd` 系数（`0x10077A90/8C/88/94/98/9C`）做多项式修正；`pfsub` 处理负号；`por` 合符号位。
- **证据**: `[ASM-VERIFIED]`（60 行全读）。**`pfrcp`/`pfmax`/`pfmin`/`pfrcpit1/2` 是 3DNow! 独有指令 → 只可能是 D3DX8 PSGP 的 AMD 后端**。
- **调用者**: `sub_1004FEDB+A5`
- **置信度**: high

### `0x100595C0` — `d3dx_rsqrt_3dnow`（D3DX8 PSGP **AMD 后端**）
- **大小**: 512 B
- **摘要**: `1/sqrt(x)` 的 3DNow! 实现：`pfrsqrt mm7,mm0` → `pfmul mm7,mm7` → `pfrsqit1 mm7,mm0`（牛顿第一步）→ `pfrcpit2 mm7,mm1`（第二步）→ `pfmul mm7,mm0`；其后是同族多项式修正与符号处理。
- **证据**: `[ASM-VERIFIED]`（62 行全读）。
- **调用者**: `sub_1004F8C6+72`、`sub_10050195+2C`、`sub_100502E1+`
- **置信度**: high

### `0x100597C0` — `d3dx_exp_3dnow`（D3DX8 PSGP **AMD 后端**）
- **大小**: 992 B（本批最大）
- **摘要**: `exp`/`exp2` 的 3DNow! 内核。`dword_10077A60/A64/A68` 掩码取指数/尾数，`psrld mm4,17h` 拆指数位；`pcmpgtd`/`pcmpeqd` 判边界与 inf/nan；`pi2fd` 整数指数转 float；`pfrcp`+`pfrcpit1/2` 求倒数；主体是 **`mm2` 的完整 Horner 展开**（`0x10077AC8/ACC/AD0/AD4/AD8/ADC/AE0/AE4/AEC` 共 9 个系数），末尾 `pfadd mm2,mm7`（指数补偿）+ `pfadd mm2,mm3`（边界补偿），按 `pandn`/`por` 选 inf/0 分支。
- **证据**: `[ASM-VERIFIED]`（56 行全读）。
- **调用者**: `.text:100598C0`（同组 dispatch 包装的尾跳）
- **置信度**: high

## 批次小结

- 已确认 **30** / 存疑 **10**
  （存疑 = `0x10047885`、`0x1004798F`、`0x10047A38`、`0x10047ABC`、`0x100490CE` 这 5 个的**精确 libjpeg 函数名**，外加 `0x100477EB`/`0x10047B7D`/`0x1004856E`/`0x10058FD0`/`0x100591C0` 的**错误码/内核符号名**；边界、调用关系、结构布局均已铁证）

- **本批是纯业务吗：完全不是，业务函数数 = 0。** 四块：

  | 块 | EA | 数量 | 归类 |
  |---|---|---|---|
  | libjpeg 6b `jdmarker.c`（标记读取器） | `100477EB`..`100491E7` | 23 | **libjpeg 6b 静态库** |
  | libjpeg 6b `jerror.c`（错误管理） | `10049264`..`1004949D` | 10 | **libjpeg 6b 静态库** |
  | zlib `crc32` | `10058EC3` | 1 | **zlib 静态库** |
  | D3DX8 PSGP 数学后端（SSE + 3DNow!） | `10058FD0`..`100597C0` | 6 | **D3DX8 静态库** |

- **★★ 队列域标签严重错误**：队列标 `domain=battle_3d`，实测与战斗/3D 场景**毫无关系**。
  应改 `domain=library`（直接从业务批次剔除）。根因同 B055/B056：`summarize.py` 在 Iks3DGrp（无 `index.json`、`pseudo_line=null`、`apis=[]`）上功能域判别失效，只能按地址区间兜底。

- **★★★ 漏剔的库（必须先修 `scan_libs.py`，按任务书要求逐条列 EA）**：

  **① libjpeg 6b 漏剔 —— 本批 33 个**（SKILL §3.0.19 已警告"`0x10049358` 一带可能漏剔"，**本批坐实**）：
  `0x100477EB`、`0x10047885`、`0x1004792C`、`0x1004798F`、`0x10047A38`、`0x10047ABC`、`0x10047B7D`、`0x10047C0B`、`0x10047F06`、`0x100481B8`、`0x100483F4`、`0x1004856E`、`0x100486C5`、`0x10048959`、`0x10048B82`、`0x10048C59`、`0x10048CF5`、`0x10048DCC`、`0x10048E63`、`0x10049050`、`0x100490CE`、`0x100491BD`、`0x100491E7`、`0x10049264`、`0x100492B0`、`0x10049347`、`0x10049358`、`0x100493A4`、`0x1004942B`、`0x10049445`、`0x10049463`、`0x10049478`、`0x1004949D`

  **规则补丁（机器码级判据，任一条命中即 libjpeg）**：
  - 引用 `off_1006A320`（= `jpeg_std_message_table`，首项指向 `"Bogus message code %d"`）
  - 函数体内出现 `mov dword ptr [...+74h], 77h`（= `JMSG_LASTMSGCODE`）
  - 引用 `byte_1006B698`（= `"0123456789ABCDEF"`，`emit_message` 的十六进制转义表）
  - 参数含 `_longjmp` + `_exit` 双出口（`jerror.c` 的 `error_exit` 两版）
  - **区间**：本批证明 libjpeg 的 `jdmarker.c`/`jerror.c` 在 **`0x100477EB–0x1004949D`**，**远早于** SKILL 记的 `0x10049358` 一带 → 区间下界要前移到 `0x100477EB`。

  **② zlib 漏剔 1 个**：`0x10058EC3`（`crc32`）。
  判据：`dword_1006C2F8[256]` 查表 + 一轮 8 次查表展开 + `not`/`not` 包裹。
  **规则补丁**：`dword_1006C2F8` = zlib `crc_table`，**落在 SKILL 记的 zlib 区间 `0x100494C2–0x10058C9F` 之外**（`0x10058EC3` 已越界约 `0x220`）。**区间上界必须从 `0x10058C9F` 扩到 `0x10058EC3+269 = 0x10058FD0`**。这是 SKILL §3.0.20"区间写到哪会反复出错"的又一次复发。

  **③ D3DX8 数学后端漏剔 6 个（新类型，SKILL 现有判据只覆盖 `call sub_1003B9F0` + `jmp off_100758xx`）**：
  `0x10058FD0`、`0x100591C0`、`0x100592B0`、`0x100594C0`、`0x100595C0`、`0x100597C0`
  **新判据（机器码级，任一条命中）**：
  - **3DNow! 助记符**：`pfrcp` / `pfrsqit1` / `pfrcpit1` / `pfrcpit2` / `pfmax` / `pfmin` / `pf2id` / `pi2fd` / `pfsubr` 任一出现 → D3DX8 PSGP **AMD 后端**；
  - **常量块指纹**：引用 `0x10077630–0x10077B20` 之间的 `xmmword_`/`qword_`/`dword_` 常量 → D3DX8 数学常量块；
  - **SSE 多项式指纹**：≥6 级 `mulps`+`addps` 链 + `cmpneqps` + `andps`/`andnps`/`orps` 三角 → D3DX8 SSE 内核。

- **域标签是否正确**：**不正确**，应为 `library`。

- **关键线索**：
  1. **★★★ `struct jpeg_marker_reader` 的完整虚表布局（本批铁证，可直接进 `VTABLES.md`）**
     对象 `alloc_small(cinfo, JPOOL_PERMANENT=0, 0x5C)`，指针存 `cinfo+0x190`。

     | 槽 | 偏移 | 函数 | libjpeg 6b 字段 |
     |---|---|---|---|
     | `+0x00` | 0 | `0x100491BD` | `reset_marker_reader` |
     | `+0x04` | 4 | `0x10048E63` | `read_markers` |
     | `+0x08` | 8 | `0x10049050` | `read_restart_marker` |
     | `+0x0C` | 12 | `0x10048C59` | `process_COM`（= `skip_variable`） |
     | `+0x10..+0x4C` | 16..76 | `0x10048C59` | `process_APPn[0..15]` 默认全 `skip_variable` |
     | `+0x10` | 16 | `0x100481B8` | **覆盖** = `process_APPn[0]`（APP0/JFIF） |
     | `+0x48` | 72 | `0x100483F4` | **覆盖** = `process_APPn[14]`（APP14/Adobe） |
     | `+0x50` | 80 | — | `next_restart_num`（byte） |
     | `+0x51` | 81 | — | `saw_*` 标志（byte） |
     | `+0x58` | 88 | — | `unread_marker` |

     **偏移算术三重自洽**：`0x5C` = `sizeof`；`0x10→0x50` 步长 4 = 16 槽 = `process_APPn[16]`；`0x48 = 0x10+14*4`。**不可能有别的解释。**

  2. **★★★ `0x10048E63`（`read_markers`）的 JPEG 标记分派表**（可直接 1:1 移植）：

     | 标记码 | 名称 | 处理函数 | 语义 |
     |---|---|---|---|
     | `0xC1`,`0xC2`,`0xC9`,`0xCA` | SOF1/SOF2/SOF9/SOF10 | `0x10047C0B` | `get_sof` |
     | `0xC5..0xC8` | SOF5..SOF7/JPG | `0x1004856E` | SOF 扩展变体 |
     | `0xC4` | **DHT** | `0x100486C5` | `get_dht` |
     | `0xDB` | **DQT** | `0x10048959` | `get_dqt` |
     | `0xDA` | **SOS** | `0x10047F06` | `get_sos` |
     | `0xDD` | **DRI** | `0x10048B82` | `get_dri` |
     | `0xDC` | DNL | `0x10048C59` | `skip_variable` |
     | `0xFE` | COM | `[[cinfo+0x190]+0x0C]` | `process_COM` |
     | `0xD0..0xD7` | **RST0..RST7** | `[[cinfo+0x190] + code*4 - 0x370]` | 通用 `process_APPn` 槽算法 |
     | 其它 | — | — | `msg_code = 0x43`（未知标记） |

  3. **`jpeg_component_info` 步长 = `0x54`（84 B）** —— 由 `0x10047C0B` 的 `imul ecx,54h` + `add [arg_0],54h` 铁证。
     **与 `CEffect` 的 `sar 4`、`CMObjMgr` 的 `sar 2` 无关**，移植时不要复用任何现有对象表。
  4. **`struct jpeg_error_mgr` 布局（本批铁证）**：
     `+0x00` `error_exit`、`+0x04` `emit_message`、`+0x08` `output_message`、`+0x0C` `format_message`、`+0x10` `reset_error_mgr`、`+0x14` `msg_code`、`+0x18..+0x34` `msg_parm.i[0..7]`、`+0x40` `output_message` 回调、`+0x44` `emit_message` 回调、`+0x48` 第 3 回调、`+0x68` `trace_level`、`+0x6C` `num_warnings`、**`+0x70` `jpeg_message_table`（`off_1006A320`）、`+0x74` `last_jpeg_message`（**0x77**）**、`+0x78/+0x7C/+0x80` `addon` 消息表与前缀。
  5. **`cinfo` 关键字段偏移**（跨 B032/B033 共用）：`+0x04` `mem`（`jpeg_memory_mgr`）、`+0x18` `image_width`、`+0x1C` `image_height`、`+0x20` `num_components`、`+0xC0` `data_precision`、`+0xC4`、`+0x7C`、`+0x120` `restart_interval`、`+0x168..+0x174` `Ss/Se/Ah/Al`、`+0x178` `unread_marker`、`+0x190` `marker`。
  6. **两处常量表位置**：`off_1006A320` = `jpeg_std_message_table`（`.rdata` 行 173613）；`dword_1006C2F8` = zlib `crc_table`（`.rdata` 行 174290）；`byte_1006B698` = `"0123456789ABCDEF"`。
  7. **D3DX8 PSGP 数学后端确认**：`0x10058FD0+` 这批内核的调用者（`sub_1004ED8E`/`sub_1004F17E`/`sub_1004F70E`/`sub_1004F8C6`/`sub_1004FEDB`/`sub_10050195`/`sub_100502E1`）**正是 `sub_10046EF5` 装进 D3DX PSGP 表的槽位**，而 `sub_10046EF5` 只由 **`sub_1003B9F0`（D3DX 分派器）** 调用 —— 归属链闭合。

- **需要主程跟进**：
  1. **修 `scan_libs.py` 的 libjpeg 判据**（`off_1006A320` / `74h←0x77` / `byte_1006B698`），区间下界前移到 `0x100477EB`。
  2. **扩 zlib 区间上界** `0x10058C9F → 0x10058FD0`。
  3. **新增"D3DX8 数学后端"判据**（3DNow! 助记符 / 常量块 `0x10077630–0x10077B20`）。
  4. **B032/B033 应从业务队列整体剔除并重排**（本批业务量 = 0，已白耗一轮子代理额度）。
  5. `VTABLES.md` 补录 `jpeg_marker_reader`（`0x5C`，见关键线索 1）与 `jpeg_error_mgr`。
  6. **本轮已确认：Iks3DGrp 里的 libjpeg 是完整解码器**（B032 = `jdmarker`+`jerror`，B033 = `jmemmgr`+`jdinput`+`jdmaster`+`jdcoefct`+`jdhuff`+`jdmainct`），建议为 libjpeg 单独开一个"库档案"而不是继续按业务批次切。
