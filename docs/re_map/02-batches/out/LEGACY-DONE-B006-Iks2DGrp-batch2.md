# B006 · Iks2DGrp · render2d (content_key=447ea2e20553)

- 批次 ID: B006
- content_key: 447ea2e20553
- 模块: Iks2DGrp
- 功能域: render2d（队列标签，**本批实测不成立**，见小结）
- 处理函数数: 40
- 已确认: 31 / 存疑: 9
- 完成时间: 2026-12-08T06:39:00+09:00
- 执行者: w3-b006

> **同名提醒**：本目录已存在 `DONE-B006-Iks2DGrp-mesh16_32.md`（另一份 B006，渲染网格 16/32 位索引批次）。
> 两者是**不同 content_key 的不同批次**，内容无重叠（仅 `0x620E4FB0` 在那份文件里被顺带提了一句）。
> 本文件按任务要求使用 `DONE-` + 非纯数字后缀，避免下次重排冲突。

> **取证口径**：全部结论来自仓库内两份静态导出件，**未使用任何 IDA MCP 调用**（0 次）。
> - `reverse/ida_pseudo/Iks2DGrp.c`（135,404 行）+ `Iks2DGrp.index.json` 按 EA→行号定位，40 个函数**全部逐行读过**。
> - `reverse/ida_asm/Iks2DGrp.dll.asm`（250,952 行，2241 个 proc）按 `proc near`/`endp` 切块，对关键判据逐条核对。
> - 未做 Rust 侧对照；本文件不含任何 Rust 结论；所有「命名建议」仅为本文件内文本，未落库到任何索引。

---

## ★ 批次内容类型判定（先说结论，这决定了 40 条的读法）

**这 40 个函数不是 render2d 业务代码，也不是 D3DX 数学层 / STL 容器 / VC6 CRT。
它们是 D3DX8 静态库里内嵌的 IJG libjpeg 解码器（jdmarker.c + jerror.c + jdapimin/jdapistd 上层入口）。**

四条硬证据，全部可在导出件里复核：

1. **`jpeg_CreateDecompress` 的版本元组被完整坐实**（`0x620E5AD1`）：
   - `cmp a2, 3Dh` → `a2 != 61` 时经 `error_exit` 报错 —— `61` 就是 libjpeg 的 `JPEG_LIB_VERSION`；
   - `cmp a3, 1A8h` → `a3 != 424` 同样报错 —— `424` 就是 `sizeof(struct jpeg_decompress_struct)`；
   - 紧随其后 `memset(a1, 0, 0x1A8u)` = 清 424 字节。
   - 在 ASM 里是 `push 3Dh` / `mov eax, 1A8h` 两条立即数，不是伪 C 猜的。
   → 一个接受「版本号 61 + 结构体尺寸 424 + 就地清零」的构造函数，只能是 libjpeg 的 `jpeg_CreateDecompress`。

2. **marker 处理器表（`0x620E794B`）的 23 个槽位语义完全对得上 jdmarker.c**：
   - `push 5Ch`（92 字节分配）；`[0]=0x620E7921`、`[1]=0x620E75C7`、`[2]=0x620E77B4`、`[3]=0x620E73BD`；
   - 循环 `eax=0x10..0x50`（16..80 字节）全填 `0x620E73BD`（= `skip_variable`）；
   - 再覆盖 `[16]=0x620E691C`、`[72]=0x620E6B58` —— 即 `process_APPn[0] = get_app0（JFIF）`、`process_APPn[14] = get_app14（Adobe）`。
   → 只有 `jinit_marker_reader` 会长这个形状。

3. **libjpeg 私有的双表（zigzag 自然序）与 hex 表被直接引用**：
   - `0x620E70BD`（= `get_dqt`）用 `dword_621147A0` 作下标表写 64 个 WORD。该表在 ASM 里是
     `dword_621147A0 dd 0,1,8,10h,9,2,3,0Ah,11h,18h,...`，末尾 `dword_621148A0 dd 10h dup(3Fh)` ——
     **这就是 `jpeg_natural_order[64]` 的 zigzag→行序映射**，全库只有 DQT/DCT 会用。
   - `0x620E7B25` 用 `byte_62113F68`（`db 30h` + `'123456789ABCDEF...'`）= `"0123456789ABCDEF"` 做十六进制转义。

4. **jerror.c 的四件套齐活且互相咬合**：`0x620E79C8`（`error_exit`，末尾 `exit(1)`）、
   `0x620E79E3`（`output_message`，栈上 `_BYTE v2[200]` = `JMSG_LENGTH_MAX`）、
   `0x620E7A00`（`emit_message`，负数走 trace/`num_warnings`）、`0x620E7A31`（`format_message`，含 `%s` 特例）、
   `0x620E7AC8`（`reset_error_mgr`）、`0x620E7AD9`（`jpeg_std_error`，把 6 个函数指针写进结构，
   `msg_table = off_62112BF0`，`last_jpeg_message = 119`）。`off_62112BF0` 在 ASM 里指向
   `aBogusMessageCo db 'Bogus message code %d',0` 起的字符串数组 —— **libjpeg 的标准错误消息表**。

**为什么它落在 `render2d` 域且伪装得像业务代码**：D3DX8 的 `D3DXCreateTextureFromFile*` 系列要读 `.jpg`，
所以 IJG libjpeg 被**整段静态链进 Iks2DGrp.dll 的 `.text`**。它紧邻 D3DX 网格层（`0x620B/0x620D` 段），
调用者 `0x620D880F` 是个「同一对象上先 CreateDecompress、再 read_header、再 read_scanlines、再 finish」的
**图片装载驱动**，肉眼极易误判成「render2d 的纹理流水线业务逻辑」。

另外两条必须写死的排除：

- **不含 STL 哨兵**：对 40 个函数的完整反汇编块 grep `0x6212319C` / `0x62123194`，**0 命中**。
- **不含 D3DX PSGP lazy-dispatch 形态**：`call sub_620E426A` + `jmp off_6211EAxx` 的 8 字节桩，**0 命中**；
  本批也没有任何 `jmp off_`。
- 虽引用 `_sprintf` / `_exit` / `__EH_prolog`，但那是 jerror 与 SEH 的正常依赖，不是 CRT 主体。

---

## 本批共享的结构事实（后面 40 条不再重复）

`jpeg_decompress_struct`（424 B）在本批的字段偏移已被反推得很密，下面直接用名字：

| 偏移 | 语义 | 出处 |
|---|---|---|
| `+0` | `err` 指针（`->msg_code` 在 `+0x14`、`->msg_parm` 在 `+0x18`） | 全批的 `*(*a1+20)`/`(*a1+24)` 报错对 |
| `+4` | `mem`（`alloc_small` = `[+4]` 首槽，`+0`/`+4`/`+8` 三个分配器） | `0x620E794B`、`0x620E59E9` |
| `+8` | `progress`（`(*progress->progress_monitor)()`、`+8` = 进度上限） | `0x620E5F7F`、`0x620E6028`、`0x620E6220` |
| `+0x10` | `global_state`（200/201/202/203/204/205/206/207/210） | `0x620E5AD1`/`5D6B`/`5E75`/`5F1C`/`5F7F`/`6028`/`6220` |
| `+0x14` | `src`（`fill_input_buffer`=`+12`，`skip_input_data`=`+16`，`resync_to_restart`=`+20`） | `0x620E636F` 等读字节处 |
| `+0x18` | `image_width` | `0x620E636F` |
| `+0x1C` | `image_height` | `0x620E636F` |
| `+0x20` | `num_components` | `0x620E636F`；`0x620E70BD` 用它判是否打 trace |
| `+0x64`(100) | `comp_info`（84 B/项 = 21 dword） | `0x620E636F` |
| `+0x60`(96) | `output_width` | `0x620E5F7F`/`0x620E6028` |
| `+0x78`(120) | `output_scanline` | `0x620E5F7F`/`0x620E6028`/`0x620E5E75` |
| `+0xC4`(196) | `marker`（`saw_SOI`=`+80`、`saw_SOF`=`+81`、`next_restart_num`=`+84`、`discarded_bytes`=`+88`） | `0x620E636F`/`666A`/`7459`/`77B4`/`7921` |
| `+0x188`(392) | `dc_huff_tbl_ptrs` / `+0x1A0`(416) = `ac_huff_tbl_ptrs` | `0x620E6E29`（`&a1[idx+28]` / `&a1[idx+40]`） |
| `+0x190`(400) | `marker` 指针（本批即 0x620E794B 分配的 92 B 块） | `0x620E794B`/`62E1`/`7AD9` |
| `+0x17C`(380) | `main`（`prepare_for_output_pass`=`+0`，`finish_output_pass`=`+4`，`+8` 表示还有 pass） | `0x620E5E75`/`0x620E5F7F` |
| `+0x180`(384) | `coef`（`decompress_data` = `+4`） | `0x620E5F7F` |
| `+0x18C`(396) | `inputctl`（`consume_markers`=`+0`，`+16`=`has_multiple_scans`，`+17`=`eoi_reached`） | `0x620E5E75`/`0x620E6220` |
| `+0x190`(400) | `marker`（同上） | — |
| `+0x18C`→`+0x190` 之间的 `+31`(124)/`+33`(132) | `input_scan_number` / `input_iMCU_row` 一类计数器 | `0x620E6220` |

`global_state` 取值速查（本批反复出现）：`200=DSTATE_START`、`201=PRELOAD`、`202=READY`、
`203=READING`、`204=PRESCAN`、`205=SCAN`、`206=SCAN`(多 scan 收尾)、`207=RAW`、`208..215=RAW`、
`210=BUFFER/FINISH`、`216..224=MARKER_PROCESS`。

HRESULT/常量：`0x8007000E` = `-2147024882` = **E_OUTOFMEMORY**；
`0x88760B5A` = `-2005529766` = **D3DX/图形侧自定义失败码**（`0x620E4FB0` 的 `v125==0 || a4==0` 分支）。

---

## 函数明细

### `0x620E4D87` — `D3DX_WeldVertex`
- **大小**: 353 B
- **摘要**: `__cdecl f(顶点索引表 a1, 槽位 a2, WORD 属性 a3, float* 法线 a4, void** 顶点池 a5, uint* 计数 a6, int* out a7)`。以 68 B/项（17 dword）的顶点记录为单位做**焊接（weld）**：取 `a1[a2]` 作为链头，沿 `+52`（`v9[17*i+13]`）遍历同链记录；首记录未初始化（`+60==0`）则直接填 `+58`=属性、`+36..44`=法线；否则按「属性不同、或属性+法线三分量都不等」继续找，找到则 `++count(+60)`、把法线**累加**进 `+36..44`；找不到则 `qmemcpy` 复制一份 68 B 模板、`HIWORD(+58)=a3`、`LOWORD(+60)=1`，经 `sub_620E49C8` 追加到池，并把旧链尾的 `+52` 指向新项。失败返回 `0x8007000E`。
- **证据**: `[PSEUDO-ONLY]`（逐行读；68 B 步长、`17*i+13` 链指针、`+36..44` 累加三处自洽）
- **调用者**: `0x620E4FB0`
- **调用**: `0x620E49C8`
- **置信度**: low —— 「焊接/去重 + 法线累加平均」的方向可信（链式重复项 + 计数 + 法线累加是三角独占解），但 `+48`/`+56`/`+64` 三个字段语义未钉死，故不给最终命名。

### `0x620E4EE8` — `D3DX_AllocWeldTable`
- **大小**: 200 B
- **摘要**: `__cdecl int f(int* out, int n)`。`sub_6209E7B0(32*n)` 分配后用 `sub_620AC430(ptr, 32, n, sub_620E48C3)` 批量构造 n 个 32 B 元素；随后逐项置 `[0]=-1`、`[1]=-1`、`+20/+24/+28=0.0`、`+12/+16=0.0`、`+8` 的 bit0/bit1 清零（ASM 侧确认是 `shl eax,5` = ×32，且带 `__EH_prolog` SEH 帧）。失败返回 `0x8007000E`，并写 `*out=0`。
- **证据**: `[ASM-VERIFIED]`（`shl eax,5`、`push eax` 尺寸）+ `[PSEUDO-ONLY]`（初始化循环）
- **调用者**: `0x620D486D`
- **调用**: `0x6209E7B0`、`0x620AC430`、`0x620E48C3`
- **置信度**: low —— 「32 B 元素数组的批量构造 + 全 -1 哨兵初始化」确定；元素语义（像是一个 `{prev,next,...}` 的并查集/邻接槽）未确认，命名保留占位。

### `0x620E4FB0` — `D3DX_BuildMeshFromArrays`
- **大小**: 2110 B
- **摘要**: 本批最大函数。输入为「顶点属性表 `a1`（44 B/项）+ 顶点缓冲 `*a3`（68 B/项）+ 三角面表 `a5`（16 WORD/项）+ 权重表 `a7`」，输出为 `*a13`（网格对象）与可选 `*a14`（邻接缓冲）。流程：① `sub_620AB7C0`×2 + `sub_620AB986` 建「顶点元素描述」表；② 扫描 `a1` 的 `+12` bit3，若有任意顶点置位则逐三角用 `sub_620E4D87` **焊接 3 个角**（法线由 `(v20-v21)×(v20-v22)` 归一化算出）；③ 对 `+12` bit0 的顶点用 `sub_620E4AEC` 处理；④ 清所有顶点 `+56`；⑤ 遍历面表，用 `sub_620E4372`（取属性）/`sub_620E4C18`（写回）合并；⑥ `a2>=0xFFFF || a4>=0xFFFF` 时 `a10 |= 1`（**切 32 位索引**，与 B006-mesh 批的 `sub_620BD117` options bit0 约定一致）；⑦ 剔除退化三角（三索引有任意相等 → 全置 -1）并计数 `v125`；⑧ `sub_620BD117(v125, a4, options, fvf, ..., &v127)` 建网格对象，`vtbl+56` 取顶点缓冲、`vtbl+64` 取索引缓冲、`vtbl+88` 取属性缓冲、`vtbl+92/+68/+60` 依次 Release，`vtbl+76`（带权重）或 `vtbl+84`（不带）算邻接，最后 `vtbl+8` 销毁。
- **证据**: `[PSEUDO-ONLY]`（主干逐段读；`0x620BD117` 的 options bit0 语义引 B006-mesh 批已坐实的结论）
- **调用者**: `0x620D486D`
- **调用**: `0x6209E7B0`、`0x6209E820`、`0x620AB37A`、`0x620AB7C0`、`0x620AB8A9`、`0x620AB962`、`0x620AB986`、`0x620BD117`、`0x620E4372`、`0x620E439C`、`0x620E4760`、`0x620E4AEC`、`0x620E4C18`、`0x620E4D87`
- **置信度**: low —— 「由顶点/面/权重数组构建带索引缓冲与邻接的网格」是硬结论（`0x620BD117` 返回的 vtbl 槽位与 B006-mesh 批一致）；但**具体是 D3DX8 的哪一个导出**（`D3DXCreateMesh` / `D3DXLoadSkinMeshFromXof` / 内部 `ConvertToBlendedMesh`）**未确认，不臆断**。2110 B 只核了主干，未逐指令核对。

### `0x620E580C` — `DiagVec_PushDword`
- **大小**: 110 B
- **摘要**: `__thiscall`。`{ptr(+0), count(+4), cap(+8), err(+12), total(+16)}` 结构上的**动态数组 push**：`count == cap` 时 `sub_6209E7B0(4*cap+64)` 重分配（**增长 16 个元素**）、`qmemcpy` 搬旧数据、`sub_620E820` 释放旧块、`cap += 16`；然后 `ptr[count++] = a2`。分配失败写 `err = 0x8007000E` 并返回该码。
- **证据**: `[PSEUDO-ONLY]`（`4*v3+64` 与 `+=16` 两处使「每次涨 16 槽」自洽）
- **调用者**: `0x620D6FF6`、`0x620D75D8`、`0x620D78FD`
- **调用**: `0x6209E7B0`、`0x6209E820`
- **置信度**: medium —— 语义（4 B 元素变长数组）硬；但它同时被 `0x620E58FA` 的字符串分支共用同一套扩容代码，说明这个「数组」既能装 dword 也能装 char*（`0x620E58FA` 存的是 `char*`）。

### `0x620E58B6` — `DiagVec_Ctor`
- **大小**: 19 B
- **摘要**: `__thiscall`，把 `this[0..4]`（5 个 dword = 20 B）全清 0，返回 `this`。即上述诊断数组结构体的**默认构造/清零**。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620D6FF6`、`0x620D75D8`、`0x620D78FD`
- **置信度**: medium —— 由 `0x620E58C9` 的析构对偶 + `0x620E580C`/`0x620E58FA` 的扩容代码共同反证出这是同一结构体的 ctor；单条看只是「清 5 个 dword」。

### `0x620E58C9` — `DiagVec_Dtor`
- **大小**: 49 B
- **摘要**: `__thiscall`。若 `ptr` 非空，对 `count` 个元素逐个 `if (elem) sub_6209E820(elem)`（**逐个释放元素**），最后释放 `ptr` 自身。即上面结构体的析构 —— 由此可确认元素确实是**各自独立分配的指针**。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620D6FF6`、`0x620D75D8`、`0x620D78FD`、`0x62109EFD`（后者落在 CRT 区，应是尾部跳转/误挂，未深挖）
- **调用**: `0x6209E820`
- **置信度**: medium

### `0x620E58FA` — `DiagVec_PushString`
- **大小**: 179 B
- **摘要**: `__thiscall int f(this, const char* s)`。与 `0x620E580C` 共用同一段扩容逻辑，然后把 `s` **strdup**（`strlen`+`malloc(len+1)`+`qmemcpy`+补 `\0`）后压入数组，并把 `strlen` 累加到 `this+16`（`total_chars`）。`s == NULL` 时压入 0 且不加长度。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620D6C51`
- **调用**: `0x6209E7B0`、`0x6209E820`
- **置信度**: medium —— 语义清晰；`+16` 这个「字符总数」累加器与 `0x620E59E9` 用 `count+total+1` 预分配缓冲区**完全对上**，两者互为佐证。

### `0x620E59E9` — `DiagVec_JoinWithNewline`
- **大小**: 232 B
- **摘要**: `f(this@ecx, x@edi, _DWORD* out)`。若 `count == 0` 直接返回 0 并把 `*out=0`；否则 `sub_6209E7B0(0x10)` 分配 16 B 写入器、`sub_620D2FAA` 构造（vtbl = `off_62111710`），调 `vtbl+24(size = count + total_chars + 1)` 预留、`vtbl+12()` 取写入指针，然后**逐字符串拷贝并在每个后面补 `'\n'(10)`**，末尾补 `\0`，把对象经 `*out` 交出。预留失败或 `vtbl+24` 失败则 `vtbl+20(obj,1)` 销毁并返回失败码。
- **证据**: `[PSEUDO-ONLY]`（`*v12 = 10` 是硬证据：这是换行拼接）
- **调用者**: `0x620D6FF6`、`0x620D75D8`、`0x620D78FD`
- **调用**: `0x6209E7B0`、`0x620D2FAA`（`off_62111710` 写入器类）
- **置信度**: medium —— 机制确定（换行拼接 + 精确预分配），但**为什么用 hashed/dedup 的写入器而不是直接 malloc**（`sub_620D2FAA` 的类）未深挖。

> **上面 5 条（`0x620E580C/58B6/58C9/58FA/59E9`）的宿主**：调用者 `0x620D6FF6` / `0x620D75D8` / `0x620D78FD` / `0x620D6C51`
> 全部是 D3DX 的 **`D3DXValidMesh` 诊断输出**函数（ASM 里这 4 个 proc 内含
> `"D3DXValidMesh: A bowtie was found..."`、`"The fix is to duplicate..."`、`"Bowtie found around vertex..."`）。
> 所以这一组的真实用途是**「把多条 bowtie/网格合法性诊断文本收集起来、按行拼接成一条消息」**。

### `0x620E5AD1` — `jpeg_CreateDecompress`
- **大小**: 192 B
- **摘要**: `jpeg_CreateDecompress(cinfo, version, structsize)`。`a2 != 61` → `err->msg_code=10`(BAD_LIB_VERSION) 经 `(*err->error_exit)` 报；`a3 != 424` → `msg_code=19`(BAD_STRUCT_SIZE) 报。然后 `memset(cinfo, 0, 0x1A8)` 后回填 `err`，置 `+12 = 1`（`is_decompressor`），调 `sub_620EE0D4`（初始化内存池）、清 `+8/+20/+144/+148/+152/+156` 与 `+176..191` 的 4 组字段、`sub_620E794B`（`jinit_marker_reader`）、`sub_620ED71E`（`jinit_...`），若 `byte_62120F48 == 2` 则 `sub_620ED214()` 填它（**一次性 CPU/能力探测**），最后 `+16 = 200`（`DSTATE_START`）。
- **证据**: `[ASM-VERIFIED]`（`push 3Dh`、`mov eax,1A8h`、`push 5Ch` 均在反汇编里）+ `[PSEUDO-ONLY]`（字段回填顺序）
- **调用者**: `0x620D880F`
- **调用**: `0x620EE0D4`、`0x620E794B`、`0x620EE1AA`(间接)、`0x620ED71E`、`0x620ED214`
- **置信度**: high

### `0x620E5BF8` — `jpeg_reset_decompressor`
- **大小**: 371 B
- **摘要**: `reset_decompressor(cinfo)`。按 `+32`（`jpeg_color_space`）分派：`case 1`（GRAYSCALE）→ `+36=+40=1`；`case 3`（YCbCr）→ 若 `saw_JFIF_marker(+256)` 则 `out_color_space=3`；否则若 `saw_Adobe_marker(+262)`，`Adobe_transform(+263)==0` → `out=2`(RGB)、`==1` → `out=3`、其它 → `msg 110` 报错；无 JFIF 无 Adobe 时**嗅探 `+196`(comp_info) 的三个 component_id**：`(1,2,3)` 或 `(82,71,66)`=`'RGB'` 判 YCbCr/RGB，否则 `msg 107` 报「无法推断颜色空间」。`case 4`(CMYK) 同理按 Adobe marker 定 `Adobe_transform==2`。最后统一重置一串默认参数：`+64/+65=0`、`+56 = 1.0`（double，`output_gamma` 一类）、`+68=0`、`+74=0`、`+116=0`、`+88/89/90=0`、`+44=+48=1`、`+72=+73=1`、`+76=2`、`+80=1`、`+84=256`。
- **证据**: `[PSEUDO-ONLY]`（`82/71/66` 的 `'R''G''B'` 常量是硬证据；`+56` 处是 `*(double*)`）
- **调用者**: `0x620E5D6B`
- **置信度**: high —— 颜色空间推断 + Adobe/JFIF 版本分支是 libjpeg 独有的形态，无处可替代。

### `0x620E5D6B` — `jpeg_start_decompress_driver`
- **大小**: 154 B
- **摘要**: `jpeg_start_decompress` 的状态机主干。`+16` 为 `200` → 调 `marker->[1]`（`read_markers`，`a1[99]+4`）与 `inputctl`/`+8` 的 `(+5)[2]`（进度回调），置 `201`；为 `201` → 无事；为 `202` → 直接返回 1；其它 → 若在 `203..208` 或 `210` 则把工作交给 `marker->[0]`（`a1[99]`），否则 `msg 18`(BAD_STATE) 报错。之后调用 `a1[99]` 一遍，返回 1 时调 `0x620E5BF8` 并置 `+16=202`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620E5F1C`
- **调用**: `0x620E5BF8`
- **置信度**: high

### `0x620E5E75` — `jpeg_finish_decompress`
- **大小**: 167 B
- **摘要**: 状态必须为 `205/206`（若 `+64==0`）或 `207`，否则 `msg 18`。当 `output_scanline(+120) < output_width(+96)` 时先 `msg 66` 报「未读完」；随后 `main->finish_output_pass`（`(*((int*)+380)+4)`），置 `+16=210`。然后循环：若 `inputctl->eoi_reached(+17)` 则 `coef->decompress_data`（`(*(+20)+24)`）→ `0x620EE188` 收尾并返回 1；否则 `(*inputctl)()`（`consume_markers`）继续。返回 0 表示还需更多数据。
- **证据**: `[ASM-VERIFIED]`（`cmp eax,0CDh`/`0CEh`、`cmp byte ptr [esi+40h],0`、`[esi+78h]` vs `[esi+60h]` 三处立即数/偏移逐条对上）+ `[PSEUDO-ONLY]`（尾部循环）
- **调用者**: `0x620D880F`
- **调用**: `0x620EE188`（间接 `+20`、`+380`、`+396`）
- **置信度**: high

### `0x620E5F1C` — `jpeg_start_decompress_wrapper`
- **大小**: 99 B
- **摘要**: `f(cinfo, char require_image)`。状态不在 `200/201` 就 `msg 18`；调 `0x620E5D6B`，返回 1 直接往上抛，返回 2 时（`require_image` 为真先 `msg 50` 报「输入为空」）调 `0x620EE188` 收尾并返回 2。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620D880F`
- **调用**: `0x620E5D6B`、`0x620EE188`
- **置信度**: high

### `0x620E5F7F` — `jpeg_consume_input`
- **大小**: 169 B
- **摘要**: 状态置 `204`(PRESCAN) 时先 `(*main_prepare)()` 并把 `output_scanline` 清 0。主循环：`main->(+8)` 为真（还有 pass）时，先用 `finish_output_pass` + 再次 `prepare_for_output_pass`，`+120` 清 0；然后 `if (progress(+8)) { progress->(+4)=cur; progress->(+8)=output_width; (*progress)(); }`，再 `coef->decompress_data(this, 0, &+120, 0)`；若 `+120` 没变则返回 0（**需要更多输入**）；否则若 `output_scanline >= output_width` 则再做一轮 pass 收尾。无 pass 时置 `+16 = 205 + (BYTE(+65) != 0)`（即 `205` 或 `206`），返回 1。
- **证据**: `[ASM-VERIFIED]`（`mov edi,0CCh` = 204、`cmp [esi+10h],edi`、`[esi+78h]` vs `[esi+60h]`、`[esi+17Ch]`） + `[PSEUDO-ONLY]`（循环体）
- **调用者**: `0x620E6028`、`0x620E6220`
- **调用**: 间接（`+380`/`+384`/`+8`）
- **置信度**: high

### `0x620E6028` — `jpeg_read_scanlines`
- **大小**: 132 B
- **摘要**: `f(cinfo, buf, max_lines)`。状态必须 `205`，否则 `msg 18`。若 `output_scanline >= output_width` 则 `msg 119`(TOO_MUCH_DATA 一类) 报错返回 0。否则若 `progress` 存在则刷新进度；调 `coef->decompress_data(this, buf, &lines, max_lines)`（`v3[96]` = `+384` 槽 = coef 控制器），`output_scanline += lines`，返回实际行数。
- **证据**: `[ASM-VERIFIED]`（`cmp dword ptr [esi+10h],0CDh` = 205、`cmp ecx,[esi+60h]`、`msg 0x77`=119） + `[PSEUDO-ONLY]`
- **调用者**: `0x620D880F`（两处）
- **调用**: 间接
- **置信度**: high

### `0x620E6220` — `jpeg_read_header`
- **大小**: 193 B
- **摘要**: 状态 `202`(READY) 时：先 `0x620EE82A`（把该 init 的模块都 init 掉），若 `+64`（`need_...`）置 `+16=207` 返回 1；否则置 `203`(READING)。然后 `203` → 若 `inputctl->has_multiple_scans(+16)` 为假则 `+132 = +124` 后转 `0x620E5F7F`；为真则循环：`progress->()`、`(*inputctl)()`（`consume_markers`）返回 0 就返回 0，返回 2 就 `+132=+124` 转 `0x620E5F7F`，返回 `1/3` 则推进 `progress->+4` 并按 `+280` 扩容。`204` 直接转 `0x620E5F7F`；其它状态 `msg 18`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620D880F`
- **调用**: `0x620EE82A`、`0x620E5F7F`
- **置信度**: high

### `0x620E62E1` — `reset_marker_reader`
- **大小**: 142 B
- **摘要**: `msg 101` 打点后，若 `marker->+80`（`saw_SOI`）为真再 `msg 60`。然后 16 次的循环把 `(BYTE*)(a1+218)` 三列（`-16`、`0`、`+16`）分别置 `0`、`1`、`5`（**这是 16 张量化表的 `sent_table`/`quantval` 一类的三列**）。随后清 `+252`、`+36`、`+264`、`+256`、`+257`、`+262`、`+263`，`+258`/`+260` 两个 WORD 置 1，最后 `marker->+80 = 1`（`saw_SOI`）。返回 1。
- **证据**: `[PSEUDO-ONLY]`（16 次循环 + 三列等距 16 字节是硬证据）
- **调用者**: `0x620E75C7`
- **置信度**: high —— 名字沿用 libjpeg 的 `reset_marker_reader`，但注意它**同时重置了 16 张表的状态列**，比教科书版本做了更多事（本批如实记录，不强行对齐版本号）。

### `0x620E636F` — `get_sof`
- **大小**: 763 B
- **摘要**: `get_sof(is_prog@cl, cinfo@esi, is_arith)`。开头把 `is_prog` 存 `+200`、`is_arith` 存 `+201`；用 `src->fill_input_buffer`（`v3[3]`）逐字节读：长度 hi/lo（`v40`/`v41`）、`data_precision`（`+192`）、`image_height`（`+28`，两字节累加）、`image_width`（`+24`）、`num_components`（`+32`）。校验 `v41-8 == 3*num_components`（否则 `msg 9`）、三者非零（`msg 31`）、precision 等（`msg 57`）。`comp_info(+196)` 未分配则按 `84 * num_components` 分配。然后对每个 component 读 3 字节：`component_id`、`(byte>>4)&0xF`=h 采样、`byte&0xF`=v 采样，写入 84 B 记录（`+4`=index，`+0`=id，`+8`=h，`+12`=v，`+16`=quant_tbl_no），并用 `msg 99`/`msg 100` 逐项打点。收尾 `marker->saw_SOF(+81) = 1`。
- **证据**: `[PSEUDO-ONLY]`（`v42 = v41 - 8`、`3 * num_components`、`84 * num_components`、`(v24>>4)&0xF`/`v24&0xF` 四处都硬）
- **调用者**: `0x620E75C7`（4 处，对应 SOF0/SOF1/SOF2/SOF9/SOF10 五种 marker 的两个标志组合）
- **调用**: 间接（`src->fill_input_buffer`）
- **置信度**: high

### `0x620E666A` — `get_sos`
- **大小**: 690 B
- **摘要**: `get_sos(cinfo@esi)`。若 `marker->saw_SOF(+81)` 为假先 `msg 61` 报错。读 `Ns`（`v6`），校验 `2*Ns+6 == 长度`、`1 <= Ns <= 4`（否则 `msg 9`），`msg 102` 打点并把 `Ns` 存 `+288`(a1[72])。对每个 scan component 读 `component_id` + `table_selectors`（DC 表号/AC 表号），在 `comp_info` 的 `num_components` 项里线性查到 `component_id` 匹配项，把指针存 `a1[73+i]`，并把两个 4 bit 表号写进该 comp 的 `+20`/`+24`（`msg 103`）。最后读 `Ss`、`Se`、`Ah/Al` 三分量进 `+360/+364/+368/+372`，`msg 104`。置 `marker->+84 = 0`（**`next_restart_num` 归零**），`++a1[31]`（`input_scan_number`）。
- **证据**: `[PSEUDO-ONLY]`（`v27 != 2*v6+6`、`v6<1 || v6>4`、`+84=0`、`+31++` 四处硬）
- **调用者**: `0x620E75C7`
- **置信度**: high

### `0x620E691C` — `get_app0`（JFIF）
- **大小**: 572 B
- **摘要**: 读长度后若 `< 14` 报 `msg 76`(BAD_LENGTH)；否则读 14 字节到栈数组 `v19[5]`+相邻标量，先校验前 5 字节 `== 'J','F','I','F',0`（`74/70/73/70/0`）。命中后：`v20`(version major) 必须 `== 1`，`v21`(minor) `> 2` 报 `msg 88`；否则报 `msg 115`。然后 `saw_JFIF_marker(+256)=1`、`+257 = v22`（density_unit），`+258 = v23<<8 | v24`（Xdensity，**大端**）、`+260 = v25<<8 | v26`（Ydensity），`msg 86` 回显，`v27` 为 thumbnail 尺寸时再 `msg 89`；若 `剩余长度 != 3*thumb_w*thumb_h` 则 `msg 87`。不匹配则 `msg 76` 并把 14 字节塞回输入（`src->skip_input_data` 的负数用法）。
- **证据**: `[PSEUDO-ONLY]`（`v19[0]==74 && ... && !v19[4]` 是硬证据；`(v13<<8)+v11` 是 JFIF 的大端约定）
- **调用者**: `0x620E75C7`（经 `0x620E794B` 的 `process_APPn[0]` 槽）
- **置信度**: high

### `0x620E6B58` — `get_app14`（Adobe）
- **大小**: 378 B
- **摘要**: 长度 `< 12` → `msg 77`(BAD_LENGTH)。读 12 字节，校验前 5 字节 `== 'A','d','o','b','e'`（`65/100/111/98/101`）。命中后把 `v17[5..6]` 解释为 `version + (v17[5]<<8)`、`v17[7..8]`、`v17[9..10]` 三个大端 WORD 写入 `err->msg_parm` 并 `msg 75` 回显，然后 `+262 = 1`（`saw_Adobe_marker`）、`+263 = v18`（`Adobe_transform`）。不匹配则 `msg 77` 并把 12 字节退回。
- **证据**: `[PSEUDO-ONLY]`（`v17[0]!=65||...[4]!=101` 是硬证据）
- **调用者**: `0x620E75C7`（经 `process_APPn[14]` 槽）
- **置信度**: high

### `0x620E6CD2` — `get_dac`
- **大小**: 343 B
- **摘要**: 读长度，`len-2` 为剩余字节；循环每次读 2 字节：`index`（`v12`，`>=32` 报 `msg 26`）与 `value`（`v11`，高低 4 bit 各一）。`index < 16` 时同时写 DC 表 `a1[index+202] = value&0xF` 与 AC 表 `a1[index+218] = value>>4`，且 `(value&0xF) > (value>>4)` 报 `msg 27`（**DC 上限不得小于 AC 上限**）；`index >= 16` 时只写 `a1[index+218] = value`。每次 `msg 78` 打点。
- **证据**: `[PSEUDO-ONLY]`（`+202` / `+218` 两组 16 项表 + `>>4`&`&0xF` 是算术编码 conditioning 的固有形态）
- **调用者**: `0x620E75C7`（marker `0xCC` 分支）
- **置信度**: high

### `0x620E6E29` — `get_dht`
- **大小**: 660 B
- **摘要**: 读长度后循环：读 `TcTh`（高 4 bit = 表类 DC/AC，低 4 bit = 表号，`v23`），`msg 79` 打点；再读 **16 个 code-length 计数**（`while (v31 <= 16)`，同时 `v30 += count` 求符号总数）；`msg 85` 把 16 个计数分两批（各 8 个 dword）回显；校验 `v30 > 256 || v30 > v32`（剩余字节不足）报 `msg 28`；再读 `v30` 个符号字节进栈上 `v22[256]`。表指针选 `(v23 & 0x10) ? &a1[v23+28] : &a1[v23+40]`（**DC 表数组 / AC 表数组**），为空则 `sub_620EE1E1` 分配，把 4 个 dword（两个计数包）+ 256 字节符号表写入，`v17 -= 16` 后 `>= 4` 报 `msg 29`。
- **证据**: `[PSEUDO-ONLY]`（16 次计数循环、`v30>256`、`&a1[+28]`/`&a1[+40]` 数组选择、`qmemcpy(..., 0x100)` 均硬）
- **调用者**: `0x620E75C7`（marker `0xC4` 分支）
- **调用**: `0x620EE1E1`
- **置信度**: high

### `0x620E70BD` — `get_dqt`
- **大小**: 553 B
- **摘要**: 读长度后循环读 `PqTq`（`v6`）：表号 `= v6 & 0xF`（`>= 4` 报 `msg 30`），精度高位 `v17 = v6 >> 4`（`msg 80` 打点）。表指针 `&a1[v9+36]`（4 张量化表），空则 `sub_620EE1C5` 分配。**关键**：用 `dword_621147A0` 起、到 `dword_621148A0` 止的 64 项下标表，把读入的值写进 `*(WORD*)(tbl + 2*natural_order[i]) = value` —— 即**按 zigzag 顺序读、按自然行序存**；`v17 != 0` 时每项读 2 字节（16 位精度），否则 1 字节。随后若 `num_components(+32) >= 2` 用 `msg 92` 把 64 个值分 8 批 × 8 个 dword 全部回显（8×8=64）。每张表消耗 `65` 字节（`v27 -= 65`），16 位时再减 `64`。
- **证据**: `[ASM-VERIFIED]`（`mov [ebp+var_10], offset dword_621147A0` / `cmp [ebp+var_10], offset dword_621148A0`） + `[ASM-VERIFIED]`（`dword_621147A0 dd 0,1,8,10h,9,2,3,0Ah,...` = `jpeg_natural_order`）
- **调用者**: `0x620E75C7`（marker `0xDB` 分支）
- **调用**: `0x620EE1C5`
- **置信度**: high —— 这条是全批最硬的锚点：自然序表 + 64 项 + PqTq 半字节，全库唯一。

### `0x620E72E6` — `get_dri`
- **大小**: 215 B
- **摘要**: 读长度，**必须等于 4**（否则 `msg 9`）；再读 2 字节拼成 `restart_interval`（`v17 = hi<<8 | lo`），`msg 81` 打点回显，写 `+252 = restart_interval`。
- **证据**: `[PSEUDO-ONLY]`（`if (v15 != 4)` 硬）
- **调用者**: `0x620E75C7`（marker `0xDD` 分支）
- **置信度**: high

### `0x620E73BD` — `skip_variable`
- **大小**: 156 B
- **摘要**: 读 2 字节长度（`v8`），`msg 90` 回显「当前 marker（`a1[94]`）+ 长度」，然后调 `src->skip_input_data(this, v8 - 2)` 跳过剩余数据。**这是 marker 处理器表中 16 个 APPn 槽位 + COM 槽位的默认实现**。
- **证据**: `[PSEUDO-ONLY]`（`(*(void(**)(int,int))(a1[5]+16))(a1, v8-2)` 对应 `src->skip_input_data`）
- **调用者**: `0x620E794B`（填表）、`0x620E75C7`（marker `0xDC`=DNL 与 0xE0..0xEF 的默认槽）
- **置信度**: high

### `0x620E7459` — `next_marker`
- **大小**: 215 B
- **摘要**: 逐字节扫描直到非 `0xFF`：跳过 `0xFF` 填充字节（每个 `0xFF` 之后若仍是 `0xFF` 就继续）；遇到 `0x00`（字节填充 / stuffed zero）时把 `marker->discarded_bytes(+88) += 2` 并续扫；拿到真 marker 后若 `discarded_bytes` 非零则 `msg 112` 报「数据丢失」并把计数清 0。结果写 `a1[94]`（`unread_marker`）。取字节失败返回 0。
- **证据**: `[PSEUDO-ONLY]`（`v5 != 255` / `v6 == 255` 继续 / `v6 == 0` → `+= 2` 三点是 `next_marker` 的固有形态）
- **调用者**: `0x620E75C7`、`0x620E77B4`、`0x620E7832`
- **置信度**: high

### `0x620E7530` — `first_marker`
- **大小**: 151 B
- **摘要**: 读头两个字节，若 `!= (0xFF, 0xD8)`（SOI）则 `msg 52`(NOT_JPEG_FILE) 报错；把第二个字节存 `a1[94]`。**只用于流最开始那一次**。
- **证据**: `[PSEUDO-ONLY]`（`v5 != 255 || v9 != 216` 硬）
- **调用者**: `0x620E75C7`
- **置信度**: high

### `0x620E75C7` — `read_markers`
- **大小**: 493 B
- **摘要**: **marker 分派主循环**：`unread_marker(a1[94])` 为 0 时先按 `marker->saw_SOI(+80)` 选 `0x620E7459`（next_marker）或 `0x620E7530`（first_marker）。然后按 marker 码分派：
  `0xD8`(SOI)→`0x620E62E1`；`0xD9`(EOI)→`msg 84` 返回 2（结束）；`0xDA`(SOS)→`0x620E666A` 返回 1；
  `0xDB`(DQT)→`0x620E70BD`；`0xDC`(DNL)→`0x620E73BD`；`0xDD`(DRI)→`0x620E72E6`；
  `0xE0..0xEF`(APPn)→`marker->process_APPn[n]`（`a1[100] + 4*code - 880`）；`0xFE`(COM)→`marker->process_COM`；
  `0xC0/0xC1`(SOF0/1)→`0x620E636F(0,..,0)`；`0xC2`(SOF2 渐进)→`0x620E636F(1,..,0)`；`0xC4`(DHT)→`0x620E6E29`；
  `0xC9`→`0x620E636F(1,..,1)`；`0xCA`→`0x620E636F(0,..,1)`；`0xCC`(DAC)→`0x620E6CD2`；
  `0xC3/0xC5..0xC8/0xCB/0xCD..0xCF`→`msg 59`(UNSUPPORTED)；其它→`msg 67`(BOGUS_MARKER)，都在 `msg 18` 风格下报错。
  每次处理成功都 `a1[94] = 0`，失败返回 0，遇 EOI 返回 2。
- **证据**: `[PSEUDO-ONLY]`（整条 dispatch 树逐分支读；`a1[100] + 4*v2 - 880` 正好落在 `process_APPn[0]`）
- **调用者**: `0x620E794B`（填 `marker->[+4]`）
- **调用**: `0x620E62E1`、`0x620E636F`、`0x620E666A`、`0x620E6CD2`、`0x620E6E29`、`0x620E70BD`、`0x620E72E6`、`0x620E73BD`、`0x620E7459`、`0x620E7530`
- **置信度**: high

### `0x620E77B4` — `read_restart_marker`
- **大小**: 126 B
- **摘要**: `unread_marker` 为 0 则 `0x620E7459`。若 `unread_marker == marker->next_restart_num(+84) + 208`（即 `0xD0+n` 命中预期序号）则 `msg 97` 打点、`next_restart_num = (n+1) & 7`、清 `unread_marker`，返回 1；否则把决定权交给 `src->resync_to_restart`（`(*(a1[5]+20))(a1, next_restart_num)`），成功则同样 `next_restart_num = (n+1) & 7`，返回 1。
- **证据**: `[ASM-VERIFIED]`（`+84` 与 `+208` 的组合、`& 7` 回绕在 `0x620E7832` 里同样出现） + `[PSEUDO-ONLY]`
- **调用者**: `0x620E794B`（填 `marker->[+8]`）
- **置信度**: high

### `0x620E7832` — `jpeg_resync_to_restart`
- **大小**: 239 B
- **摘要**: `jpeg_resync_to_restart(cinfo, desired_marker)`。`marker = a1[94]`，先 `msg 117` 报「RST 不匹配」。动作码判定：`marker < 192` → 2；`192..207` 或 `>215` → 3；`208..215` 且 `marker == ((desired+1)&7)+208` 或 `((desired+2)&7)+208` → 3；`== ((desired-1)&7)+208` 或 `((desired-2)&7)+208` → 2；其余 → 1（**正好是下一个 RSTn，可以恢复**）。`msg 96` 回显 `(marker, action)`。`action==1` 时清 `a1[94]` 返回 1；`action==2` 时 `next_marker` 继续；`action==3` 直接返回 1（由上层当致命错误处理）。
- **证据**: `[PSEUDO-ONLY]`（`(a2±1)&7 + 208` 四组比较是 `jpeg_resync_to_restart` 的招牌）
- **调用者**: 被 `0x620D880F` 写进 `marker+0x14` 槽（`mov dword ptr [eax+14h], offset sub_620E7832`）；批内无直接 call
- **调用**: `0x620E7459`
- **置信度**: high

### `0x620E7921` — `reset_marker_reader_fast`
- **大小**: 42 B
- **摘要**: `__cdecl int f(cinfo)`。清 `a1[49]`、`a1[31]`、`a1[94]`，把 `marker->+80=0`、`marker->+81=0`、`marker->discarded_bytes(+88)=0`，返回 `marker` 指针。**是 `0x620E794B` 与 `0x620E5AD1` 链上的收尾重置**。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620E794B`
- **置信度**: high —— 与 `0x620E62E1` 是「粗/细」两个层次的重置，前者只清 marker 状态、后者额外重置 16 张表状态列。二者不冲突，本批如实并列。

### `0x620E794B` — `jinit_marker_reader`
- **大小**: 125 B
- **摘要**: `a1[100] = (*mem->alloc_small)(this, 0, 92)`（`push 5Ch`），然后安装：`[0]=0x620E7921`、`[+4]=0x620E75C7`、`[+8]=0x620E77B4`、`[+12]=0x620E73BD`；循环 `eax=0x10..0x50`（**16 个 APPn 槽 + COM 槽全部先填 `0x620E73BD`=skip_variable**）；随后覆盖 `[16]=0x620E691C`（`process_APPn[0]`=JFIF）、`[72]=0x620E6B58`（`process_APPn[14]`=Adobe）。最后调 `0x620E7921` 初始化。
- **证据**: `[ASM-VERIFIED]`（`push 5Ch`、`mov ecx, offset sub_620E73BD`、`add eax,4 / cmp eax,50h`、`[eax+10h]`/`[eax+48h]` 覆写，逐条对上）
- **调用者**: `0x620E5AD1`
- **调用**: `0x620E7921`
- **置信度**: high

### `0x620E79C8` — `error_exit`
- **大小**: 26 B
- **摘要**: `__noreturn`。调 `(*err->output_message)(cinfo)`（`(*(*a1+8))(a1)`）→ `sub_620EE1AA(a1)`（内存池/内部状态释放）→ `exit(1)`。**这是 libjpeg 的致命错误出口**。
- **证据**: `[PSEUDO-ONLY]`（`exit(1)` + `__noreturn` 属性是硬证据）
- **调用者**: 被 `0x620E7AD9` 写进 `err->error_exit` 槽
- **调用**: `0x620EE1AA`、`exit`
- **置信度**: high

### `0x620E79E3` — `output_message`
- **大小**: 29 B
- **摘要**: 栈上开 `_BYTE v2[200]`（= `JMSG_LENGTH_MAX`），调 `(*err->format_message)(cinfo, v2)`（`(*(*a1+12))(a1, v2)`）把格式化结果吐到缓冲区。**只格式化、不输出** —— 真正的落盘/打印由外层 `format_message` 之后的调用方决定；这里正是 libjpeg 里 `jpeg_std_error` 默认 `output_message` 的形态（本文件不假设 fprintf 目标）。
- **证据**: `[PSEUDO-ONLY]`（缓冲区 200 字节 + `+12` 槽 = `format_message`）
- **调用者**: 被 `0x620E7AD9` 写进 `err->output_message` 槽
- **置信度**: high

### `0x620E7A00` — `emit_message`
- **大小**: 49 B
- **摘要**: `emit_message(cinfo, msg_level)`。`msg_level >= 0` 时若 `err->num_msgs(+104) >= msg_level` 则转 `output_message`（`(*(*a1+8))`）；`msg_level < 0` 时（trace 消息）仅当 `err->trace_level(+108) != 0` 且 `num_msgs(+104) < 3` 才输出，并且**总是** `++err->trace_level(+108)`。
- **证据**: `[PSEUDO-ONLY]`（`+104` 与 `+108` 两字段的读改对是 `emit_message` 的固有形态）
- **调用者**: 被 `0x620E7AD9` 写进 `err->emit_message` 槽
- **置信度**: high

### `0x620E7A31` — `format_message`
- **大小**: 151 B
- **摘要**: `format_message(cinfo, char* buf)`。取 `msg_code = err->+20`：在 `1..num_msgs(+116)` 区间内则从 `err->msg_table[msg_code]` 取文本；在 `first_addon..last_addon` 区间（`err->+120/+124/+128`）内则从 addon 表取；越界则退化到 `msg_table[0]`（`= "Bogus message code %d"`）并把 `msg_code` 存 `err->+24`。然后扫描文本判断是否含 `%s`：有则 `sprintf(buf, text, &err->+24)`（把参数区当字符串传），无则 `sprintf(buf, text, err->+24..+52 共 10 个 dword)`。
- **证据**: `[PSEUDO-ONLY]`（`sprintf` 两个变体 + 逐字符扫 `%s` 是硬证据） + `[ASM-VERIFIED]`（`off_62112BF0` → `'Bogus message code %d'`）
- **调用者**: 被 `0x620E7AD9` 写进 `err->format_message` 槽
- **置信度**: high

### `0x620E7AC8` — `reset_error_mgr`
- **大小**: 17 B
- **摘要**: `err->trace_level(+108) = 0`、`err->msg_code(+20) = 0`，返回 `err`。**所有字段复位到「干净」状态**。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 被 `0x620E7AD9` 写进 `err->reset_error_mgr` 槽
- **置信度**: high

### `0x620E7AD9` — `jpeg_std_error`
- **大小**: 76 B
- **摘要**: 往传入的 `jpeg_error_mgr` 里写 5 个函数指针：`[0]=error_exit(0x620E79C8)`、`[1]=emit_message(0x620E7A00)`、`[2]=output_message(0x620E79E3)`、`[3]=format_message(0x620E7A31)`、`[4]=reset_error_mgr(0x620E7AC8)`；清 `+104/+108/+20`；`msg_table(+112) = off_62112BF0`、`num_msgs(+116) = 119`、`first_addon(+120)/last_addon(+124)/addon_table(+128) = 0`。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`mov [eax+70h], offset off_62112BF0` / `mov [eax+74h], 77h` 即 119） + `[ASM-VERIFIED]`（`off_62112BF0 dd offset aBogusMessageCo ; "Bogus message code %d"`）
- **调用者**: `0x620D880F`
- **置信度**: high —— `119 = JMSG_LASTMSGCODE-1` 这个常量是 libjpeg 版本级的指纹。

### `0x620E7B25` — `build_coded_prefix`（占位名，见备注）
- **大小**: 135 B
- **摘要**: `f(cinfo, const void* msg)`。对 `+268..+271` 的 4 个字节逐个处理：若字节不在 `'A'..'z'`（且不在 `'a'..'z'`/`'A'..'Z'` 的可打印区间）则输出 `'['` + `hex[(b>>4)&0xF]` + `hex[b&0xF]` + `']'`（4 字符转义），否则原样输出；4 字节走完后若 `msg` 非空则追加 `": "` 再把 `msg` 的 **64 字节**（`qmemcpy(..., 0x40)`）拷进去并以 `result[63]=0` **硬截断**。十六进制字符表取自 `byte_62113F68`（`"0123456789ABCDEF"`）。
- **证据**: `[ASM-VERIFIED]`（`byte_62113F68 db 30h` 后跟 `'123456789ABCDEF'`）+ `[PSEUDO-ONLY]`（区间判断与转义写回）
- **调用者**: `0x620E7E1B`…（**批外**，本批无内部调用者）
- **置信度**: medium —— 机制（4 字节前缀的可打印化 + `": "` + 64 字节截断）确定；**这 4 个字节的语义（像是一段 4 字符的 marker/模块标识，或 `JPEG` 扩展消息的 tag）未确认，不臆断**。另外伪 C 里 `result`/`v2` 存在**未初始化偏移**（IDA 未识别出 `v2` 恒为 0），所以生成的字符串地址运算需要在 Rust 侧按「顺序写 buf」重新实现，不要照抄。

---

## 批次小结

- **已确认 31 / 存疑 9**。存疑 9 个：`0x620E4D87`、`0x620E4EE8`、`0x620E4FB0`（low，D3DX 网格侧，字段语义未钉死）、`0x620E580C`、`0x620E58B6`、`0x620E58C9`、`0x620E58FA`、`0x620E59E9`、`0x620E7B25`（medium，机制确定但宿主用途/字段语义未定）。合计 40，与队列 `content_key=447ea2e20553` 的 `eas` **严格一一对应，无多无少**。
- **MCP 配额 0 / 0**：全部来自 `reverse/ida_pseudo/Iks2DGrp.c` + `reverse/ida_asm/Iks2DGrp.dll.asm` 两份静态导出件。

- **本批内容类型判定：不是 render2d 业务，而是「D3DX8 静态库内嵌的 IJG libjpeg 解码器」+ 少量 D3DX 网格/诊断工具。**
  不是 D3DX PSGP（0 个 `call sub_620E426A` + `jmp off_6211EAxx`）；
  不是 STL（0 个 `0x6212319C`/`0x62123194` 哨兵）；
  不是 CRT 主体（只引用 `_sprintf`/`_exit`）。
  **依据链**（全部可复核，见上文「批次内容类型判定」四条）：`3Dh`/`1A8h` 版本-尺寸元组、92 B 的 23 槽 marker 表、`dword_621147A0` 的 `jpeg_natural_order`、`off_62112BF0` 加 `119` 的消息表、`"JFIF\0"`/`"Adobe"` 签名。
  → **建议把 `0x620E5AD1`–`0x620E7B25` 这 33 个函数在 `functions.master.json` 里从 `kind=business` / `func_domain=render2d` 改判为 `kind=library` / `func_domain=libjpeg`**（或至少在 note 里标注），否则 render2d 域覆盖率会被 libjpeg 严重污染 —— 与 B009/B010 对 D3DX 数学层的同一诉求。

  **★ 独立交叉验证**：同目录的 `DONE-B012-Iks2DGrp-libjpeg.md`（另一执行者 `w2-b012`，同时段独立作业）
  也从完全不同的另一批 EA 出发，**得出了同一个「IJG libjpeg 6b」判定**，并额外列出了
  `"Wrong JPEG library version: library is %d, caller expects %d"`、`"Invalid progressive parameters Ss=%d Se=%d Ah=%d Al=%d"`、
  `"Sampling factors too large for interleaved scan"` 等 17 条 `jerror.c` 消息串。
  两批的 EA 集合**交集为 0 / 40**（本批 `0x620E4D87–0x620E7B25`，B012 在别处），
  即**两条互不重叠的取证路径指向同一结论** —— 这是本判定最强的一条旁证。
  另注：B012 记录的「`+20` = `err->msg_code`、`error_exit` 形如 `*(_DWORD*)(*a1+20)=X; (**(a1))(a1);`」
  与本文件本批 40 条的报错对**逐字一致**，可视为同一结构布局的第三次确认。

### 关键线索（给后续批次省时间）

1. **`0x620E580C`–`0x620E59E9` 这一组是「诊断消息向量」，不是渲染代码**。它们唯一的宿主是
   `0x620D6FF6` / `0x620D75D8` / `0x620D78FD` / `0x620D6C51`，而 ASM 里这 4 个 proc 内含
   `"D3DXValidMesh: A bowtie was found..."` / `"The fix is to duplicate..."` / `"Bowtie found around vertex..."`。
   **后续批次遇到这批字符串，可直接判定为 `D3DXValidMesh` 的诊断输出，不要再一个个反推。**

2. **`0x620D2xxx–0x620D8xxx` 是 D3DX 网格 + libjpeg 混居区**，里面有
   `"ID3DXMeshOptimize: Cannot do AttributeSort..."`（`0x620B4FE8`/`0x620B5993`）、
   `"D3DXValidMesh..."`（`0x620D75D8` 等）、`"D3DXValidIndices: ..."`（`0x620D6D03`）。
   **按字符串定位比按域定位可靠得多**，建议后续把这一段的字符串→EA 全表导出成索引。

3. **`jpeg_natural_order` 与 `jpeg_std_message_table` 是跨批共享符号**：
   `dword_621147A0`（64 项 zigzag）在本批之外还被 `0x620FB7F5+28A` 读（见 ASM `DATA XREF`）；
   `byte_62113F68`（hex 表）也与 `0x620E7B25` 之外的使用者共享。**这两个应提升为全局符号**，
   后续凡引用它们的函数一律归入 libjpeg 族。

4. **`0x620E4FB0` 与 B006-mesh 批的 `0x620BD117` 是同一套网格工厂的上/下层**：
   后者按 `options & 1` 选 16/32 位索引类（`off_62110C30` / `off_62110BC0`），前者在
   `a2 >= 0xFFFF || a4 >= 0xFFFF` 时**主动把 `options |= 1`** —— 这与 B006-mesh 批从另一侧得出的
   「bit0 = 32 位索引开关」结论**完全互证**。这条链现在是双向确认的。

5. **`0x620E636F` 的 dispatch 归属**（易错点）：`0xC0/0xC1`→`(0,0)`、`0xC2`→`(1,0)`、
   `0xC9`→`(1,1)`、`0xCA`→`(0,1)`、`0xC3`/`0xC5..0xC8`/`0xCB`/`0xCD..0xCF` 一律 `msg 59` 不支持、
   `0xC4`→DHT、`0xCC`→DAC。**注意本 DLL 里 `0xC9` 对应 (progressive=1, arith=1)**，
   与标准 libjpeg 6b 的 SOF9 映射不完全一致（本 DLL 时间戳 2002-09-26，疑似 D3DX 自带的定制分支）。
   **移植时不要按教科书 SOFn 表硬套，按本函数的分派表实现。**

### 需要主程跟进

1. **重分类（最高优先）**：`0x620E5AD1`–`0x620E7B25` 的 33 个函数应改判 `library/libjpeg`。
   当前 `functions.summary.json` 里这 40 条全是 `kind=business` / `confidence=opaque` /
   `summary="调用 N 个内部函数；被 1 处调用"` —— **这个基线摘要是纯拓扑产物，零语义，应整批覆盖**。
2. **Rust 侧不需要 1:1 移植**。Iks2DGrp 里这段 jpeg 只服务于「从文件加载 .jpg 纹理」；
   Rust 侧用 `image`/`jpeg-decoder` crate 提供等价能力即可。**唯一需要对齐的行为**是
   `jpeg_resync_to_restart`（`0x620E7832`）的 action 1/2/3 判定与 `next_marker`（`0x620E7459`）
   对 `0xFF` 填充 / `0x00` 字节填充的处理 —— 若原版 `.jpg` 资源里有偏规范编码，宽松解码器会给出不同像素。
   建议在 Rust 侧保留「按本函数分派表实现」的开关，而不是直接换库。
3. **`0x620E4FB0`（2110 B）需要第二轮**：只核了主干，`+48/+52/+56/+64` 四个顶点记录字段、
   权重表 `a7` 的布局（`a7[1]>>2` 步长、`a7[3]` 的 16 张表计数）、以及 `a9`（外部 face-remap 数组）
   的精确语义都未钉死。**若 Rust 侧已实现「网格顶点焊接/重建 + 邻接生成」，必须与这条对照**。
4. **`0x620E7B25` 的 4 字节前缀语义待定**：调用者 `0x620E7E1B` 在批外，需要顺带读一次才能定性。
   另外它有一个 IDA 未识别的未初始化偏移（伪 C 的 `v2`），**不要照抄伪 C 的地址算术**。
5. **本次未改动任何其它文件**：只新增本文件（外加同目录中间产物 `_b006_map.json`、`_b006_asm.txt`）。
   未触碰 `.rs` / `.c` / `functions.master.json` / `functions.summary.json` / `PROGRESS.md` / 他人批次。
