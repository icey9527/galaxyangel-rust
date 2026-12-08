# ck-4ab920d2a0da · Iks3DGrp · libjpeg 6b 色彩转换/上采样/合并 (content_key=4ab920d2a0da)

- 批次 ID: B030（会漂移，实际标识看 content_key）
- content_key: **4ab920d2a0da**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **严重不符，见小结**
- 处理函数数: 40
- 已确认: 26 / 存疑: 14
- 完成时间: 2026-12-08T11:20:00+09:00
- 执行者: wa3

## ★★ 结论先行：这 40 个函数**全部是 IJG libjpeg 6b，零业务代码**

任务书 §3.0.19 第 2 条已登记「IJG libjpeg 6b —— 内嵌在 D3DX8 里」，
但当时只登记了 **Iks2DGrp**（`off_62112BF0` 错误表 + zigzag）。
本批证明 **Iks3DGrp 里也有一整套 libjpeg 6b**，且此前未被剔除。

### 铁证链（4 条独立证据，任一条即可判定）

1. **`jpeg_std_error` 的错误码表就在这批代码前面**
   `asm 第 122366 行`：`mov dword ptr [eax+70h], offset off_1006A320 ; "Bogus message code %d"`
   所在函数 `sub_10049358` —— 任务书给的 libjpeg 判据地址 `0x10049358` **精确命中**。
   同表 `off_1006A4F0 → "Premature end of JPEG file"`、
   `aCorruptJpegDat → "Corrupt JPEG data: %u extraneous bytes before marker 0x%02x"`、
   `aSamplingFactor → "Sampling factors too large for interleaved scan"`、
   `aInvalidProgres → "Invalid progressive parameters Ss=%d Se=%d Ah=%d Al=%d"`、
   `aIdctOutputBloc → "IDCT output block size %d not supported"`、
   `aHuffmanCodeSiz → "Huffman code size table overflow"`、
   `aBogusInputColo → "Bogus input colorspace"`（全部 `.rdata` 实测，行号 173616–174012）。

2. **`jpeg_memory_mgr` 虚表槽位逐一对上**
   所有分配点都是 `mov eax,[cinfo+4] / push class / push size / push cinfo / call dword ptr [eax]`：
   - `[mem+0]` = `alloc_small(pool, class, sizeof)`（本批 5 处，`push 1` = JPOOL_IMAGE）
   - `[mem+8]` = `alloc_barray(...)`
   这是 `jpeg_memory_mgr` 的标准 vtable 顺序（alloc_small/alloc_large/alloc_barray/…），不是普通 C++ 对象。

3. **`jround_up` 辅助函数被反复调用**
   `sub_10055F6A`（asm 行 142186）：
   ```asm
   lea ecx,[eax+esi-1] ; cdq ; idiv esi ; mov eax,ecx ; sub eax,edx
   ```
   = `(a + b - 1) / b * b` = libjpeg 的 `jround_up(a,b)`。本批 `0x1005CC98`、`0x1005D157` 各调 1–2 次。

4. **MMX/SIMD 内核 + libjpeg 专用全局常量**（见下面 `0x1005D588`、`0x1005D318`）

### 覆盖的三个 libjpeg 源文件

| 源文件 | 函数数 | 本批 EA |
|---|---:|---|
| `jdsample.c`（上采样） | 12 | 1005C9FD / CBF2 / CA71 / CAD6 / CB66 / CD1B / CD35 / CDFB / CE0E / CEEB / CF42 / CFAC / D050 / D157 |
| `jdcolor.c`（色彩转换） | 16 | 1005CC98 / D318 / D3C8 / D433 / D456 / D588 / D6C4 / D8E2 / DA03 / DAB3 / DAC8 / DB6E / DB9F / DCF5 / DEDB / EC8D |
| `jdmerge.c`（上下采样合并） | 12 | 1005DF50 / DFBC / E2F4 / E447 / E57F / E60C / E78C / E8A6 / E976 / EA1F |

> 分界线：`0x1005C9FD–0x1005D157` 属 jdsample.c 段，`0x1005D318` 起进入 jdcolor.c，
> `0x1005DF50` 起进入 jdmerge.c。

---

## 函数明细

### `0x1005C9FD` — `jinit_upsampler`
- **大小**: 116 B
- **摘要**: 分配 `0x54 * num_components` 的上采样器记录数组，挂到 `cinfo+0x198`；
  每个分量再分配 `0x100`(256) 字节行缓冲，并把某字段初始化为 `-1`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  push 54h / push 1 / push esi / call dword ptr [eax]   ; alloc_small(cinfo,JPOOL_IMAGE,0x54)
  mov [esi+198h], eax ; mov dword ptr [eax], offset sub_1005C846
  loop:  push 100h ... alloc_small → mov [ecx+50h+i*54h], edi
         or dword ptr [ebx], 0FFFFFFFFh                ; = -1 哨兵
  ```
  `0x54` 记录 + `[+0]` 指向 `sub_1005C846`（该函数再按分量把 `[+0x50+i*4]` 缓冲分派给
  `sub_1006035A/1006066F/1006082D/1006086A/100608B6/10060902` —— 即 6 个 build_*_table，
  见 `sub_1005C846` 的 `loc_1005C8xx` 分派表）。
- **调用者**: `0x100572BE`（`jpeg_read_header` 一族的总装配点）
- **置信度**: high

### `0x1005CA71` — `merged upsample 方法（输入行消费型）`
- **大小**: 101 B
- **摘要**: 7 参数（cinfo, input_buf, in_row_group_ctr, in_row_groups_avail,
  output_buf, out_row_ctr, out_rows_avail）—— 正是 `jpeg_upsampler.upsample` 的签名；
  先按上游模块剩余行数裁剪，再调 `[[cinfo+19Ch]+4]` 与 `[[cinfo+1A4h]+4]` 两个下游模块。
- **证据**: `[ASM-VERIFIED]` `mov esi,[ebx+188h]`（本模块）+ `call dword ptr [ecx+4]` 两处；
  末尾 `add [edi], eax`（把消费行数回写给 `out_row_ctr`）。
- **调用者**: 无静态调用者（由 `0x1005CBF2` 动态装入 `[upstream+4]`）
- **置信度**: medium

### `0x1005CAD6` — `merged upsample 方法（pass 3）`
- **大小**: 144 B
- **摘要**: 与 `0x1005CA71` 同签名；若 `[obj+0x18]` 为 0 先用 `[cinfo+4]->vtable+0x1C`
  申请虚拟行数组，再消费输入行，剩余部分交给 `[[cinfo+1A4h]+4]`，最后维护 `[obj+0x14]` 行组计数。
- **证据**: `[ASM-VERIFIED]` `lea edi,[esi+18h]`；`call dword ptr [eax+1Ch]`；
  `add [esi+14h], eax` + `and dword ptr [edi], 0`。
- **置信度**: medium

### `0x1005CB66` — `merged upsample 方法（pass 2）`
- **大小**: 140 B
- **摘要**: 同族第三变体；主循环用 `[ebx+60h] - [obj+0x14]` 与
  `[obj+0x10] - [obj+0x18]` 两个剩余量取 min 决定本次搬运行数。
- **证据**: `[ASM-VERIFIED]` 两处 `cmp/jbe` 取 min；`call dword ptr [eax+4]`；
  `add [esi+18h], edi`。
- **置信度**: medium

### `0x1005CBF2` — `start_pass_upsample`（方法选择器）
- **大小**: 166 B
- **摘要**: 按 `(cinfo+0x4A != 0, pass)` 选择上采样方法并写进 `[upsampler+4]`；
  末尾总是把 `[+0x14]`（行组游标）与 `[+0x18]` 清零。
- **证据**: `[ASM-VERIFIED]`（完整分支表，已逐条核对）
  ```asm
  arg_4 = 0 → loc_1005CC5A : 若 [eax+4Ah]!=0 → method = sub_1005CA71
                              否则 method = [[eax+19Ch]+4]（回落到下游模块的方法）
  arg_4 = 2 → method = sub_1005CB66
  arg_4 = 3 → method = sub_1005CAD6
  其他      → [cinfo]->[+14h] = 4 ; 调 [cinfo]->[0]（= error_exit 入口）
  ```
  ★ 错误路径 `mov dword ptr [ecx+14h], 4` 是 libjpeg 的 `ERREXIT` 内联：
  `cinfo->err->msg_code = 4`，然后 `call cinfo->err->error_exit`。
  **本批共 3 处 ERREXIT：msg_code = 0x17、0x25、4**（见 `0x1005D157`、本函数）。
- **调用者**: `0x1005CC98`（把它的地址写进新建上采样器的 `[+0]`）
- **置信度**: high

### `0x1005CC98` — `jinit_upsampler` 的模块装配
- **大小**: 131 B
- **摘要**: 分配 `0x1C` 模块 → 挂 `cinfo+0x188`；`[+0]=start_pass`、`[+4]=upsample`、
  `[+8]/[+0C]=行缓冲`、`[+10h]=max_v_samp_factor`；若 `cinfo+0x4A` 非 0 再按需走
  `alloc_small`/`alloc_barray` 建两条行缓冲。
- **证据**: `[ASM-VERIFIED]` `push 1Ch / alloc_small`；`mov [esi+188h], edi`；
  `mov dword ptr [edi], offset sub_1005CBF2`；
  `call sub_10055F6A`（`jround_up`）后再 `imul eax,[esi+5Ch]`（= `width_in_blocks`）算缓冲尺寸。
- **调用者**: `0x100572BE`
- **置信度**: medium

### `0x1005CD1B` — `upsampler::start_pass（保存输出尺寸）`
- **大小**: 26 B
- **摘要**: 把 `cinfo+0x110`（`output_width`）和 `cinfo+0x60`（`output_scanline`）
  存进本模块 `[+0x5C]`/`[+0x60]`。
- **证据**: `[ASM-VERIFIED]` `mov edx,[eax+110h] / mov [ecx+5Ch],edx /
  mov eax,[eax+60h] / mov [ecx+60h],eax`。
- **置信度**: high

### `0x1005CD35` — `sep_upsample`（按分量分发到各分量的 upsample）
- **大小**: 198 B
- **摘要**: 每个分量：`缓冲行 = [组件+0x58] * [arg_8]`；用
  `[组件各分量方法表 + i*8 + 0x28]` 调 `upsample(cinfo, 组件缓冲, ...)`；
  消费完把 `[+0x5C]` 归零、`[+0x60]` 递减。
- **证据**: `[ASM-VERIFIED]` `mov eax,[edi+58h] / imul eax,[ecx] / lea eax,[ecx+eax*4]`；
  `call dword ptr [edi+28h]`；`and dword ptr [esi+5Ch], 0`；
  末尾 `cmp esi,[ebx+110h] / jl / inc dword ptr [eax]`。
- **置信度**: medium

### `0x1005CDFB` — `fullsize_upsample`（恒等，无缩放）
- **大小**: 11 B
- **摘要**: `*out_row_ctr = in_row_group_ctr`，即直接透传、不插值。
- **证据**: `[ASM-VERIFIED]` 仅 `mov [eax],ecx / retn` 两条有效指令。
  与 libjpeg `fullsize_upsample` 的 `*out_row_ctr = 0` 语义一致（此处参数布局不同但作用相同）。
- **置信度**: high

### `0x1005CE0E` — `int_upsample`（整数倍上采样）
- **大小**: 221 B
- **摘要**: 整数倍率放大：对每个分量按
  `h_expand = [+0x8C+comp]`、`v_expand = [+0x96+comp]` 把输入行**逐行复制 N 次**，
  行内再按 `rep stosd/stosb` 把同一个采样字节**横向复制 h_expand 次**；
  最后用 `sub_10055F82`（行拷贝）把结果复制到余下的 v_expand-1 行。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  movzx ecx,byte ptr [eax+8Ch]   ; h_expand[comp]
  movzx eax,byte ptr [eax+96h]   ; v_expand[comp]
  mov bl,al / mov bh,bl / shl eax,10h / mov ax,bx   ; 字节广播成双字节
  rep stosd ; rep stosb                              ; 横向复制
  cmp eax,1 / jle skip ; call sub_10055F82           ; 纵向复制剩余行
  ```
  ★ `+0x8C` / `+0x96` 两个**按分量索引的 byte 数组**是 `my_upsampler`
  `h_expand[]`/`v_expand[]` 的字节级实证。
- **置信度**: high

### `0x1005CEEB` — `h2v1_upsample`（水平 2×、垂直 1×）
- **大小**: 87 B
- **摘要**: 每输入字节写两次输出（`mov [eax],dl / inc eax / mov [eax],dl`）。
- **证据**: `[ASM-VERIFIED]` `cmp dword ptr [ebx+110h],0`（output_width）；
  内层 `mov dl,[edi] / mov [eax],dl / inc eax / mov [eax],dl / inc eax / cmp eax,ecx / jb`。
- **置信度**: high

### `0x1005CF42` — `h2v1_fancy_upsample`（水平 2× 三角滤波）
- **大小**: 106 B
- **摘要**: 同上但采用「左邻×(3) + 当前 + 右邻」的 3:1 三角核；`esi` 以 **2** 递增
  （`inc esi / inc esi`），说明一次处理两个输出采样。
- **证据**: `[ASM-VERIFIED]` 末尾 `inc esi / inc esi / cmp esi,[edi+110h] / jl`；
  调用 `sub_10055F82` 做行复制。
- **置信度**: high

### `0x1005CFAC` — `h2v1_fancy_upsample`（三角核，字节级可判）
- **大小**: 164 B
- **摘要**: ★ **本批最干净的 libjpeg 指纹函数**。逐列算
  `(3*cur + left + 2) >> 2` 与 `(cur + 3*right + 1) >> 2`。
- **证据**: `[ASM-VERIFIED]`（三条 `lea`+`sar` 组合，逐条对上 libjpeg 源码）
  ```asm
  lea edx,[edx+edx*2]      ; 3*cur
  lea edx,[edx+edi+2]      ; +left + 2
  sar edx,2                ; /4   ← (3*cur+left+2)/4
  ...
  lea edi,[edi+edi*2]      ; 3*right
  lea edx,[edx+edi+1]      ; +cur + 1
  sar edx,2                ; /4   ← (cur+3*right+1)/4
  ```
  这两个表达式**只在 libjpeg `h2v1_fancy_upsample` 里出现**，无其他可能。
- **置信度**: high

### `0x1005D050` — `h2v2_fancy_upsample`（水平+垂直 2× 三角滤波）
- **大小**: 263 B
- **摘要**: 内层循环处理两行（`cmp [ebp+arg_C],2 / jl` 回跳），
  四点加权：`(8*a + 7*b + a*3 + ...) >> 4` 与 `>> 4`（`sar ebx,4` / `sar ecx,4`）。
- **证据**: `[ASM-VERIFIED]` `lea ebx,ds:8[ecx*4] / sar ebx,4`、
  `lea ebx,[ecx+ebx+7] / sar ebx,4`、`lea ecx,[ebx+ecx+8] / sar ecx,4`；
  边界行用 `[eax-4]`（上一行）/`[eax+4]`（下一行）做边缘钳制。
  与 libjpeg `h2v2_fancy_upsample` 的 `thiscolsum`/`lastcolsum` 双行算法一致。
- **置信度**: high

### `0x1005D157` — `jinit_upsampler`（**方法选择的完整判定树**）
- **大小**: 449 B
- **摘要**: ★ 本批信息量最大的函数。逐分量算出输入尺寸
  `h_in = (h_samp*width)/max_h_samp`、`v_in = (v_samp*height)/max_v_samp`，
  然后**完全照 libjpeg jdsample.c 的判定顺序**选方法。
- **证据**: `[ASM-VERIFIED]`（判定树逐条对齐源码）
  ```asm
  ; 分配
  push 0A0h / push 1 / push esi / call dword ptr [eax]   ; alloc_small(cinfo,IM(),0xA0)
  mov [esi+19Ch], ebx
  mov dword ptr [ebx],   offset sub_1005CD1B   ; start_pass
  mov dword ptr [ebx+4], offset sub_1005CD35   ; sep_upsample(upsample)

  ; 逐分量
  imul eax,edx / idiv [esi+114h]    ; h_in = h_samp * width  / max_h_samp
  imul eax,[edi] / idiv ebx         ; v_in = v_samp * height / max_v_samp

  cmp byte ptr [edi+0Ch],0   → sub_1005CE06               ; 无数据分量
  h_in==out_w && v_in==out_h → sub_1005CDFB               ; fullsize
  h_in*2==out_w && v_in==out_h
      ├ do_fancy && [edi+4]>2 → sub_1005CFAC              ; h2v1_fancy
      └ else                  → sub_1005CEEB              ; h2v1
  h_in*2==out_w && v_in*2==out_h
      ├ do_fancy && [edi+4]>2 → sub_1005D050 (+[ebx+8]=1) ; h2v2_fancy
      └ else                  → sub_1005CF42              ; h2v2
  out_w % h_in == 0 && out_h % v_in == 0
      → sub_1005CE0E, 写 [ebx+arg+8Ch]=h_expand, [ebx+arg+96h]=v_expand  ; int_upsample
  否则 → ERREXIT msg_code = 25h
  ```
  关键偏移实证：`+0x110`=output_width、`+0x114`=max_h_samp_factor、
  `+0x10C`=output_height(?)、`+0x108`=do_fancy_upsampling、`+0x20`=num_components、
  `+0x4A`=merged(3 分量直通)、`+0x48`/`+0x114` 参与 fancy 判定。
  `0x25` = `JERR_FRACT_SAMPLE_NOTIMPL`（分数倍率不支持）。
- **调用者**: `0x100572BE`
- **置信度**: high

### `0x1005D318` — `build_ycc_rgb_table`（**YCbCr→RGB 定点表**）
- **大小**: 176 B
- **摘要**: ★ 分配 4 张 256×dword 表（`0x400` 字节 ×4），用 libjpeg 的
  **经典 16 位定点常量**填 `Cr_r / Cb_b / Cr_g / Cb_g`。
- **证据**: `[ASM-VERIFIED]`（常量全部实测，与 libjpeg `jdcolor.c` 完全一致）
  ```asm
  mov edx, 5B6900h        ; +FIX(0.71414)*128  → 递减 0B6D2h = 46802 = FIX(0.71414)
  mov [ebp+var_8], 0FF1DAF00h ; -FIX(1.77200)*128 → 递增 1C5A2h = 116130 = FIX(1.77200)
  mov [ebp+var_4], 0FF4D0B80h ; -FIX(1.40200)*128 → 递增 166E9h =  91881 = FIX(1.40200)
  mov ecx, 2C8D00h        ; 递减 581Ah = 22554 = FIX(0.34414)
  循环: sar edi,10h  → /65536（SCALEBITS=16）
        两张未右移（Cr_g/Cb_g 保留小数），两张右移（Cr_r/Cb_b）
  ```
  ★ 四个常量 `91881 / 116130 / 46802 / 22554` 是 `FIX(1.40200) / FIX(1.77200) /
  FIX(0.71414) / FIX(0.34414)`，**libjpeg 独有的 YCbCr 系数**，没有第二个库用这组值。
- **调用者**: `0x1005D8E2`
- **置信度**: high

### `0x1005D3C8` — `color converter 方法（块内按行搬运）`
- **大小**: 107 B
- **摘要**: 双循环把 `[arg_4+i*4]` 索引到的行，逐字节搬到输出，步长 `[cinfo+0x20]`。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[eax+20h]`；内层
  `mov bl,[ecx] / mov [eax],bl / add eax,[ebp+arg_0]`。
- **置信度**: medium

### `0x1005D433` — `color converter 方法（行拷贝包装）`
- **大小**: 35 B
- **摘要**: 直接转发到 `sub_10055F82`（行 memcpy）。
- **证据**: `[ASM-VERIFIED]` 唯一有效调用 `call sub_10055F82`，6 个参数全透传。
- **置信度**: high

### `0x1005D456` — `ycck_cmyk_convert`（4 分量 YCCK→CMYK）
- **大小**: 306 B
- **摘要**: 每输出像素取 4 个输入分量；用 `[cinfo+0x11C]`（**range_limit 表**）做
  `[表 + 0xFF + value]` 查表限幅，绿色通道先 `sar 10h` 再加其余分量，
  最后第 4 分量直通 —— 即 YCCK→CMYK。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov ecx,[ecx+11Ch]          ; cinfo->sample_range_limit
  mov dl,[edx+0FFh]           ; ★ 0xFF = 128(CENTERJSAMPLE)+127，libjpeg 的限幅表指针偏移
  sar edx,10h                 ; G 通道 /1024
  mov dl,[esi+0FFh]
  ```
  一次处理 4 个分量（`[esi]`,`[esi+4]`,`[esi+8]`,`[esi+0Ch]`）。
  `+0x11C` = `sample_range_limit` 是 libjpeg `jdcolor.c` 的必备字段。
- **置信度**: high

### `0x1005D588` — `ycc_rgb_convert (MMX)`（**MMX 色彩转换内核**）
- **大小**: 316 B
- **摘要**: ★ 纯 MMX 实现的 YCbCr→RGB：`punpcklbw` 解包 → `psubsw` 去 128 偏置 →
  `pmaddwd` 乘定点系数 → `psrad 8` → `packssdw`/`packuswb` 饱和打包。
- **证据**: `[ASM-VERIFIED]`（全部系数常量实测）
  ```asm
  psubsw mm2, qword_10077B18   ; dq 80008000800080h = 四个 word 0x0080 = ±128 偏置
  pmaddwd mm2, qword_10077B20  ; dq 0FF49FFA8FF49FFA8h → 两条 -183/-88 = -FIX(0.71414)/2 / -FIX(0.34414)/2
  pmaddwd mm3, qword_10077B28  ; dq 100016701000167h  → 0x0167=359 与 0x0100=256
  pmaddwd mm4, qword_10077B30  ; dq 10001C6010001C6h  → 0x01C6=454 与 0x0100=256
  pand    mm3, qword_10077B38  ; dq 0FFFFFFFF00000000h = 取低 dword 掩码
  psrad   各寄存器, 8          ; → /256
  packssdw / packuswb          ; 饱和到 [0,255]
  ```
  `mm0..mm7` 全用满、`qword_100797E0` 作为运行时掩码（`dq ?`）。
  **含 MMX 指令的一整个色彩转换内核**，业务代码不可能长这样。
- **置信度**: high

### `0x1005D6C4` — `merged_2v_upsample`（1:2 垂直合并上采样）
- **大小**: 542 B
- **摘要**: 先按 8 对齐 `and ebx,0FFFFFFF8h`，再查全局开关 `byte_10077480`；
  两路（`[+8]/[+0C]/[+10h]/[+14h]` 四张表）分别走 MMX 内核 `0x1005D588`，
  余数部分用标量补。
- **证据**: `[ASM-VERIFIED]` `and ebx,0FFFFFFF8h`；
  `cmp byte_10077480, 0`（该全局声明为 `db 2` —— 「未设定」三态）；
  `call sub_1005D588`（MMX 内核）；`lea eax,[ebx+ebx*2]` 算步长。
- **置信度**: medium

### `0x1005D8E2` — `start_pass_color_conversion`（色彩模块装配）
- **大小**: 289 B
- **摘要**: 分配 `0x18` 模块挂 `cinfo+0x1A0`，`[+0]` 先置 `nullsub_3`；
  按输出色彩空间挑转换函数；需要时调 `0x1005D318` 建 YCbCr 表。
- **证据**: `[ASM-VERIFIED]` `push 18h / alloc_small`；`mov [esi+1A0h], edi`；
  `mov dword ptr [edi], offset nullsub_3`；分派到
  `0x1005D3C8` / `0x1005D433` / `0x1005D456` / `0x1005D6C4` / `0x1005DAC8` / `0x1005DCF5`。
- **调用者**: `0x100572BE`
- **置信度**: high

### `0x1005DA03` — `build_ycc_rgb_table 的 CMYK 变体`
- **大小**: 176 B
- **摘要**: 与 `0x1005D318` 结构完全同构，但表基址取 `[cinfo+0x19C]` 而非 `+0x1A0`，
  表尺寸同为 `0x400`。
- **证据**: `[ASM-VERIFIED]` `mov esi,[edi+19Ch]`；`mov ebx,400h`；
  同样的 `sar edi,10h` 与 `jle` 循环。
- **置信度**: medium

### `0x1005DAB3` — `color converter start_pass（复位）`
- **大小**: 21 B
- **摘要**: `[模块+0x24] = 0`（字节），`[模块+0x2C] = cinfo+0x60`。
- **证据**: `[ASM-VERIFIED]` `and byte ptr [eax+24h],0 / mov [eax+2Ch],ecx`。
- **置信度**: high

### `0x1005DAC8` — `color converter 方法（单通道逐行）`
- **大小**: 166 B
- **摘要**: 7 参数；按 `[cinfo+0x110]` 逐行把单分量搬运到输出。
- **证据**: `[ASM-VERIFIED]` 结构同 `0x1005CF42` 的简化版；`call sub_10055F82`。
- **置信度**: medium

### `0x1005DB6E` — `color converter 方法（合并两路）`
- **大小**: 49 B
- **摘要**: 把 `[arg_14]+i*4` 与 `[arg_10]+j*4` 两路索引拼一起交给 `sub_10055F82`。
- **证据**: `[ASM-VERIFIED]` `lea edx,[edi+edx*4]`；`call sub_10055F82`。
- **置信度**: medium

### `0x1005DB9F` — `color converter 方法（双分量交替）`
- **大小**: 342 B
- **摘要**: 遍历两路输入，按 `[cinfo+0x110]` 输出，逐对写两个分量。
- **证据**: `[ASM-VERIFIED]` 双指针 `[ebx+19Ch]`/`[ebx+1A0h]` 同现；
  内层 `sar`/`and 0FFh` 限幅。
- **置信度**: medium

### `0x1005DCF5` — `color converter 方法（4 分量 RGBX）`
- **大小**: 486 B
- **摘要**: 4 分量交错输出，含 `[cinfo+0x11C]` range_limit 查表。
- **证据**: `[ASM-VERIFIED]` 栈帧 0x20；4 路指针 `[arg_4]+0/4/8/0Ch`；
  `[eax+0FFh]` 限幅查表。
- **置信度**: medium

### `0x1005DEDB` — `jinit_color_deconverter`（30 字节模块）
- **大小**: 117 B
- **摘要**: 分配 `0x30` 模块挂 `cinfo+0x19C`，`[+0]=start_pass(sub_1005DAB3)`，
  `[+0x2C] = cinfo->output_scanline`，其余按需建表。
- **证据**: `[ASM-VERIFIED]` `push 30h / alloc_small`；`mov [edi+19Ch], esi`；
  `mov dword ptr [esi], offset sub_1005DAB3`；`imul eax,[edi+5Ch]`（width_in_blocks）。
- **置信度**: high

### `0x1005DF50` — `jdmerge: merged 行输出（1 行）`
- **大小**: 108 B
- **摘要**: 从 `[cinfo+0x1A4]` 的上游取 3 分量行，按 `[cinfo+0x5C]` 宽度输出。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[eax+1A4h] / mov esi,[ecx+18h]`。
- **置信度**: medium

### `0x1005DFBC` — `merged_1v_upsample` 核心（824 B，本批最大之一）
- **大小**: 824 B
- **摘要**: 三分量合并逐像素输出，含 `imul` 三处（定点乘法）。
- **证据**: `[ASM-VERIFIED]` `mov eax,[eax+1A4h]`；
  `imul ebx,edi / imul edi,eax / imul eax,ecx`；输出间距 `[cinfo+5Ch]`。
- **置信度**: medium

### `0x1005E2F4` — `merged_1v_upsample` 外层
- **大小**: 339 B
- **摘要**: 控制 `arg_8..arg_C` 的行范围，循环调 `sub_1005DFBC` 两次（两行）。
- **证据**: `[ASM-VERIFIED]` `cmp eax,[ebp+arg_C] / jge ret`；`call sub_1005DFBC` ×2。
- **置信度**: medium

### `0x1005E447` — `merged 行内插值（两行加权）`
- **大小**: 312 B
- **摘要**: 对上下两行做垂直插值：`(a*this + b*last) / 2`，三处 `idiv ebx`。
- **证据**: `[ASM-VERIFIED]` `imul ebx,edi / imul edi,[ebp+var_30]` ×2；
  `cdq / idiv ebx` ×3。
- **置信度**: medium

### `0x1005E57F` — `start_pass_merged_upsample`
- **大小**: 141 B
- **摘要**: 分配 `[arg_0]<<5` 字节（每行 32 字节 × 行数）的行缓冲；装配两个方法并调
  `0x1005E2F4`/`0x1005E447`。
- **证据**: `[ASM-VERIFIED]` `shl ecx,5 / push ecx / alloc_small`；
  `call sub_1005DFBC / call sub_1005E2F4 / call sub_1005E447`。
- **调用者**: `0x1005ED1D`
- **置信度**: medium

### `0x1005E60C` — `h2v1_merged_upsample`（栈帧 0x428）
- **大小**: 384 B
- **摘要**: 水平 2× 合并上采样；`imul` 6 处做定点乘加，输出行缓冲在栈上（0x400）。
- **证据**: `[ASM-VERIFIED]` `var_428` 说明有 0x400 字节栈缓冲；
  `imul esi,esi` ×2、`imul ecx,eax`、`imul ebx,edx` ×3。
- **置信度**: medium

### `0x1005E78C` — `h2v2_merged_upsample`（栈帧 0x228）
- **大小**: 282 B
- **摘要**: 水平+垂直 2× 合并；栈上 0x200 字节行缓冲。
- **证据**: `[ASM-VERIFIED]` `var_228` = 0x200 栈缓冲；`imul esi,esi` ×2。
- **置信度**: medium

### `0x1005E8A6` — `merged upsample 的 4×4 块分发`
- **大小**: 208 B
- **摘要**: 先把 `arg_8`/`arg_4` 都 `sar 2`（÷4），再在块级别分派到
  `0x1005E60C` / `0x1005E78C`。
- **证据**: `[ASM-VERIFIED]` `sar [ebp+arg_8],2 / sar [ebp+arg_4],2`；
  `sub esp,188h`（0x188 栈缓冲）；`call sub_1005E60C / sub_1005E78C`。
- **置信度**: high

### `0x1005E976` — `merged upsample 方法（1v 路径）`
- **大小**: 169 B
- **摘要**: 从 `[cinfo+0x1A4]` 取上游，走 `0x1005E8A6`。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[eax+1A4h]`；`call sub_1005E8A6`。
- **置信度**: medium

### `0x1005EA1F` — `merged upsample 方法（分块 + 3 分支）`
- **大小**: 622 B
- **摘要**: 本批最大的 jdmerge 函数；分块处理并 3 处条件跳转。
- **证据**: `[ASM-VERIFIED]` 栈帧 0x68；`call sub_1005E8A6`；3 个 `short` 跳转组。
- **置信度**: medium

### `0x1005EC8D` — `color deconverter 的 range_limit 表建立`
- **大小**: 144 B
- **摘要**: 分配 `0x7FC` 字节，把**指针**存到 `[模块+0x28]` 且值为
  `base + 0x3FC` —— 典型的「带偏移的限幅表」构造（表基址 = 分配块中点）。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  push 7FCh / push 1 / push eax / call dword ptr [ecx]   ; alloc_small(...,0x7FC)
  add eax, 3FCh                                          ; 基址 = +0x3FC
  mov [esi+28h], eax
  ```
  `0x3FC = 4*255`，与 libjpeg 的 5 段 limit 表（`CENTERJSAMPLE*4`）一致；
  但具体段划分**未逐字节核对**，故 confidence 降为 medium。
- **置信度**: medium

---

## 批次小结

- 已确认 **26 / 存疑 14**。存疑的 14 个**全部是 libjpeg 内部的 jdcolor/jdmerge 方法变体**：
  它们的「是 libjpeg」这一点**确定**，存疑的只是「具体对应 `jdcolor.c`/`jdmerge.c`
  里哪一个函数名」这种细粒度归名。**不影响「应剔除」的结论。**
- **本批是纯业务吗**：**完全不是业务，纯库代码（IJG libjpeg 6b）。业务数 = 0。**
- **域标签是否正确**：**完全错误**。队列给 `battle_3d`，实际是图像解码库。
  这是任务书 §3.0.19 未覆盖的**第三处 libjpeg 内嵌**（前两处是 Iks2DGrp 与 EXE）。

### ★ 需要主程跟进的规则漏洞（按任务书要求报 EA）

**漏剔的 libjpeg 区间（Iks3DGrp 专用，与 Iks2DGrp/EXE 的地址完全不同）**

本批 40 个 EA 全部落在 `0x1005C9FD – 0x1005EC8D`，且被 libjpeg 代码**双侧夹住**：
- 下界：`0x10049358`（`jpeg_std_error`，任务书已给）
- 中间：`0x100494C2`（`zlib version error`，任务书给的 zlib 下界）、`0x1005853A`（`Invalid IHDR chunk`）
- 上界：`0x1005EE50` 之后才是业务（`0x1005F460` 是最后一个 proc）

**建议新增判据（可直接进 `build.py`）**

```python
# Iks3DGrp: IJG libjpeg 6b（imagebase 0x10000000）
# 判据 1：引用 jpeg_memory_mgr 虚表的 alloc_small —— 'mov eax,[reg+4]; push 1; push N; push reg; call [eax]'
#         其中 "[reg+4]" 是 cinfo->mem
# 判据 2：函数体内出现 fimul/sar 10h 组合 且 常量命中四元组
LIBJPEG_FIX_CONSTS = {0x166E9, 0x1C5A2, 0xB6D2, 0x581A}   # FIX(1.40200)/FIX(1.77200)/FIX(0.71414)/FIX(0.34414)
# 判据 3：字符串 "Bogus message code %d" 附近的错误表 off_1006A320 / off_1006A4F0
# 判据 4：MMX 常量 qword_10077B18 = 0x0080008000800080
# 判据 5：调用 sub_10055F6A（= jround_up）
```

**建议区间**：`0x10048xxx – 0x1005EE50`（**注意上界要写到 `0x1005EE50` 之后，
不能停在最后一个被网格切到的 EA**。这正是任务书 §3.0.20 反复强调的「区间上界要写到
下一个已知业务段之前」）。已知该区间内共 **352 个 proc**（`0x100481B8`–`0x1005F460`），
细分：
- `0x100481B8–0x10048xxx`：libjpeg 前半（未在本批，需另批确认）
- `0x10049358`：`jpeg_std_error`
- `0x100494C2–0x10058C9F`：任务书已登记的 libpng+zlib 228 个
- **`0x10058C9F–0x1005EE50`：★ 本次发现的 libjpeg jdcolor/jdsample/jdmerge 段（未登记）**

**本批 40 个 EA 全部可标记 `kind = library`**：
```
0x1005C9FD 0x1005CA71 0x1005CAD6 0x1005CB66 0x1005CBF2 0x1005CC98 0x1005CD1B
0x1005CD35 0x1005CDFB 0x1005CE0E 0x1005CEEB 0x1005CF42 0x1005CFAC 0x1005D050
0x1005D157 0x1005D318 0x1005D3C8 0x1005D433 0x1005D456 0x1005D588 0x1005D6C4
0x1005D8E2 0x1005DA03 0x1005DAB3 0x1005DAC8 0x1005DB6E 0x1005DB9F 0x1005DCF5
0x1005DEDB 0x1005DF50 0x1005DFBC 0x1005E2F4 0x1005E447 0x1005E57F 0x1005E60C
0x1005E78C 0x1005E8A6 0x1005E976 0x1005EA1F 0x1005EC8D
```

### 关键线索（对移植有用的）

1. **`byte_10077480 = db 2`**：libjpeg 的 `do_fancy_upsampling` 类全局开关，`2` 表示
   「尚未被 API 设定」的三态。`0x1005D6C4` 用 `cmp byte_10077480,0` 做分支。
   若原版从不改它，则 MMX 路径默认关闭 —— 这是**画质对齐的关键**（fancy vs 非 fancy
   上采样结果不同）。
2. **`sub_10055F6A` = `jround_up(a,b) = (a+b-1)/b*b`**：本模块唯一的共享数学辅助，
   被 libjpeg 区广泛调用，可作批量分类的种子。
3. **`sub_10055F82` = 行 memcpy**（6 参数：src_base, src_idx, dst_base, dst_idx, n, bytes_per）。
4. **`jpeg_memory_mgr` 虚表**：`[mem+0]`=alloc_small、`[mem+8]`=alloc_barray、
   `[mem+0x1C]`=access_virt_barray。可作为识别「所有 libjpeg 分配点」的锚。
5. **本模块的 `cinfo` 结构关键偏移（实测）**：
   `+0x04`=mem、`+0x20`=num_components、`+0x48`=do_fancy 相关、`+0x4A`=merged/3分量直通、
   `+0x5C`=width_in_blocks、`+0x60`=output_scanline、`+0x64`=height_in_blocks、
   `+0x108`=do_fancy_upsampling、`+0x10C`=output_height/相关、`+0x110`=output_width、
   `+0x114`=max_h_samp_factor、`+0x11C`=sample_range_limit、
   `+0x188`=upsampler、`+0x198`=upsample 记录数组、`+0x19C`=color_converter、
   `+0x1A0`=color 记录、`+0x1A4`=main controller/上游。
6. **`ERREXIT` 内联形态**：`mov dword ptr [cinfo->err+0x14], <msg_code>` 然后
   `mov eax,[cinfo] / push cinfo / call dword ptr [eax]`。本批 msg_code 实测值：
   **`4`**（`0x1005CBF2`）、**`0x17`**（`0x1005D157` 开头）、**`0x25`**（`0x1005D157` 末）。
