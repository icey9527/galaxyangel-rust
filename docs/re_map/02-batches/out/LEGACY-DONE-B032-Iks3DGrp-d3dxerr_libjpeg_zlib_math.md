# B032 · Iks3DGrp · D3DX/JPEG/PNG 支撑层与 URL 解析、sqlite3 风格 printf (content_key=4ffa38afd925)

- 批次 ID: B032（会漂移，稳定标识看 content_key）
- content_key: 4ffa38afd925
- 模块: Iks3DGrp
- 功能域: **library_support（判定为 D3DX8 状态机 + libjpeg 错误处理 + libpng/sqlite 支撑 + 数学内核，不是 battle_3d）**（队列原标 `battle_3d`）
- 处理函数数: 40
- 已确认: 22 / 存疑: 18
- 完成时间: 2026-12-08T10:52:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**Iks3DGrp 无伪 C**，本批纯汇编取证）。imagebase = `0x10000000`，`.text` VA 从 `0x10001000` 起。
> 40 个 EA **全部**在 `.asm` 中有同名 `proc near`，`proc`/`endp` 成对闭合，无边界问题。
> 全部逐条读机器码 → 一律 `[ASM-VERIFIED]`。

## 函数明细

### `0x100477EB` — `CD3DXErr_SetError_ByHResult`
- **大小**: 154 B
- **摘要**: D3DX 错误对象的状态码归一化。`arg_0` 即 `this`。取 `[esi+0x10]`（错误码）后与 `0xC8/0xC9/0xCA/0xD0..0xD2` 一串立即数比较：命中 `0xD0`~`0xD2` 走 `[[esi+0x18C]]` 虚调用（把原码交给内层 `_com_error` 风格对象）；其余一律把 `[esi]` 指向的对外结构的状态字 `+0x14` 写成 `0x12`（`E_FAIL` 族）并把原始码存 `+0x18`。
- **证据**: `[ASM-VERIFIED]`（80 行全读）。`jz`/`jle` 树 + `mov dword ptr [eax+14h], 12h` 是唯一硬编码。
- **调用者**: `sub_1004792C+2E`
- **置信度**: high（结构布局与分支）；medium（`0xC8..0xD2` 对应哪个 HRESULT 未深挖）

### `0x10047885` — `CD3DXErr_SetError_ByFormat`
- **大小**: 167 B
- **摘要**: `0x100477EB` 的"带格式串"兄弟。同样比对 `[esi+0x10]` 的状态码，但额外引用 `+0x17C`/`+0x178` 与 `+0x40`/`+0x60`/`+0x78`，并把状态字写 `0x42`（另一族）；末尾调 `sub_10056F7A`（字符串/缓冲区处理，见下条注释）后走虚槽 `+0x18`。
- **证据**: `[ASM-VERIFIED]`（88 行全读）。`status imm @+0x14 = {0x42, 0x12}`。
- **调用者**: `sub_1003C2D0+`（D3DX 初始化分支）
- **置信度**: medium（状态码 0x42 的业务语义未深挖）

### `0x1004792C` — `CD3DXErr_SetError_Thunk`
- **大小**: 99 B
- **摘要**: 短转派：先调 `sub_10056F7A`，再按 `[esi+0x10]` 二分支决定调 `sub_100477EB` 还是只写 `0x12`/`0x32` 状态字。是 `0x100477EB` 的前置包装。
- **证据**: `[ASM-VERIFIED]`（59 行全读）。
- **调用者**: `sub_1003C2D0`
- **置信度**: high

### `0x1004798F` — `CD3DXErr_ClearFormattedString`
- **大小**: 169 B
- **摘要**: 清空格式化错误串。反复读写 `+0x17C`/`+0x180`/`+0x60`/`+0x78`/`+0x41`，循环里 `cmp` 到 `0x41` 后落 `[+0x180]`；末尾虚槽 `+4` 触发回调。与 `0x10047A38` 是同一族的"清/写"两半。
- **证据**: `[ASM-VERIFIED]`（88 行全读）。
- **调用者**: `sub_10047ABC+`
- **置信度**: medium

### `0x10047A38` — `CD3DXErr_FormatMessage`
- **大小**: 132 B
- **摘要**: 把错误串格式化进 `+0x17C` 区。4 次虚调用（槽 `+4`），状态字写 `0x77`（另一族）。与 `0x1004798F` 共享 `+0x78`/`+0x60`/`+0x180` 三字段，是"取/置"对偶。
- **证据**: `[ASM-VERIFIED]`（70 行全读）。
- **调用者**: `sub_1003C2D0` ×2
- **置信度**: medium

### `0x10047ABC` — `CD3DXErr_AssignFromString`
- **大小**: 193 B
- **摘要**: 从外部字符串赋值错误描述。先调 `sub_100575B9`（缓冲区/字符串辅助）与 `sub_1004798F`，再逐字节拷贝进 `+0x18C` 指向的结构，`+0x118`/`+0x7C`/`+0x84` 是长度/容量字段。
- **证据**: `[ASM-VERIFIED]`（100 行全读）。
- **调用者**: `sub_1003C2D0`
- **置信度**: medium

### `0x10047B7D` — `CD3DXErr_RaiseSimple`
- **大小**: 142 B
- **摘要**: 极简错误抛出：把对外状态字 `+0x14` 依次试 `0x65`/`0x3C`，写 `[+0x24]` 与一串 `+0x100..+0x108` 的 HRESULT 常量后虚调槽 `+4`。
- **证据**: `[ASM-VERIFIED]`（48 行全读）。
- **调用者**: `sub_10048E63:loc_10048F91`
- **置信度**: high

### `0x10047C0B` — `CD3DXErr_ReadErrorRecord_54B`
- **大小**: 763 B（本批最大之一）
- **摘要**: **逐字节流式解析一条 0x54 字节的错误记录**。核心循环：每次取 `[ebx+4]`（剩余字节）减 1，取 `[edi]` 里一个字节，剩余为 0 时调 `[ebx+0Ch]`（重填回调）并 `test al,al`，失败跳 `0x10047EFF` 返回 0（即"取字节"内联展开 11 次）。读出的字段写进 `+0x0C0`/`+0x18`/`+0x1C`/`+0x20`，随后把 `+0x178`+4 字节写进 `[esi]+0x18` 的 16 字节槽，状态字 `0x63`；再按 `[0x190]+0x51` 是否置位补一条 `0x39`，校验 `+0x18/+0x1C/+0x20` 全 `>0` 否则写 `0x1F`；`len*3 == 剩余` 校验失败写 `0x9`；最后按 `+0x20`（计数）分配 `count*0x54` 大块（`[esi+4]` 是分配器虚表，槽 0 = alloc），逐条填 4 个字节（其中一字节拆高/低 nibble 存两个字段），状态字 `0x64`，循环 `+0x54` 步进。
- **证据**: `[ASM-VERIFIED]`（337 行全读）。`retn` 无立即数；`mov al,1` 成功返回。
- **调用者**: `sub_10048E63:loc_10048F2C`
- **置信度**: high（**注意：`0x54` = 84 与已知 `CEffect` 步长无关**，这是错误记录数组而不是场景对象表，勿与 `CMObjMgr`/`CEffect` 混用）

### `0x10047F06` — `CD3DXErr_ReadErrorRecord_VarLen`
- **大小**: 690 B
- **摘要**: `0x10047C0B` 的变长版本：状态字族换成 `0x3D/0x66/0x67/0x68/0x5`，字段换成 `+0x168..+0x174`（4 个 dword 连续）与 `+0x120`/`+0x124`，同样有"取字节失败即返回 0"的展开模式。尾部返回 `mov al,1`。
- **证据**: `[ASM-VERIFIED]`（305 行全读）。
- **调用者**: `sub_10048E63:loc_1004901E`
- **置信度**: high

### `0x100481B8` — `CD3DXErr_ParseNoticeBlock`
- **大小**: 572 B
- **摘要**: 解析另一类错误/通知块。状态字族 `0x56/0x57/0x58/0x59/0x73/0x4C`，用到虚槽 `+4`/`+0x0C`/`+0x10` 三层，字段 `+0x100..+0x107`（8 字节串）+ `+0x1C`。`+0x10` 槽是"取下一段"回调，模式与上两条同构。
- **证据**: `[ASM-VERIFIED]`（257 行全读）。
- **调用者**: **无代码 xref**；但被 `0x100491E7` 写进 `[+0x190]+0x10` 的虚表槽 → 属于**表驱动的间接入口**
- **置信度**: high（属于 D3DX 错误机；具体是哪种 notice 未深挖）

### `0x100483F4` — `CD3DXErr_ParseNoticeBlock_B`
- **大小**: 378 B
- **摘要**: `0x100481B8` 的短兄弟（虚槽同 `+4`/`+0x0C`/`+0x10`）。状态字 `0x4B/0x4D`。被 `0x100491E7` 装到 `[+0x190]+0x48`。
- **证据**: `[ASM-VERIFIED]`（185 行全读）。
- **调用者**: 无代码 xref（虚表槽 `[0x190]+0x48`）
- **置信度**: high

### `0x1004856E` — `CD3DXErr_ParseInfoBlock`
- **大小**: 343 B
- **摘要**: 状态字 `0x4E/0x1A/0x1B`，虚槽 `+4`/`+0x0C`。被 `0x10048E63` 在 `[+0x178]==0xC8` 附近调用。
- **证据**: `[ASM-VERIFIED]`（165 行全读）。
- **调用者**: `sub_10048E63+B5`
- **置信度**: medium

### `0x100486C5` — `CD3DXErr_ParseDataBlock`
- **大小**: 660 B
- **摘要**: 状态字 `0x4F/0x1C/0x1D`，虚槽 `+4`/`+0x0C`，调 `sub_10056FD3`（字符串辅助）。`0x10048E63` 在 `[+0x178]==0xC4` 时调它。
- **证据**: `[ASM-VERIFIED]`（312 行全读）。
- **调用者**: `sub_10048E63+95`
- **置信度**: medium

### `0x10048959` — `CD3DXErr_ParseDataBlock_Mgr`
- **大小**: 553 B
- **摘要**: 状态字 `0x50/0x1E/0x5C`，调 `sub_10056FB7`。`0x10048E63` 在 `[+0x178]==0xDB` 时调它。字段 `+0x68`。
- **证据**: `[ASM-VERIFIED]`（253 行全读）。
- **调用者**: `sub_10048E63+156`
- **置信度**: medium

### `0x10048B82` — `CD3DXErr_ParseShort`
- **大小**: 215 B
- **摘要**: 状态字 `0x9/0x51`，虚槽 `+4`/`+0x0C`。`0x10048E63` 在 `[+0x178]==0xDD` 时调它。
- **证据**: `[ASM-VERIFIED]`（125 行全读）。
- **调用者**: `sub_10048E63+19D`
- **置信度**: medium

### `0x10048C59` — `CD3DXErr_ParseTiny`
- **大小**: 156 B
- **摘要**: 状态字 `0x5A`，虚槽 `+4`/`+0x0C`/`+0x10`，字段 `+0x178`/`+0x1C`。被 `0x100491E7` 同时装到 `[+0x190]+0x0C` 与 `+0x10..+0x4C` 全部槽位（**默认填充项**）。
- **证据**: `[ASM-VERIFIED]`（88 行全读）。
- **调用者**: `sub_10048E63+1A5`、`sub_10048E63:loc_10049007`
- **置信度**: high

### `0x10048CF5` — `CD3DXErr_ParseState_Check`
- **大小**: 215 B
- **摘要**: 状态字 `0x70`，虚槽 `+4`/`+0x0C`，5 次读 `[+0x190]+0x58`。是被调用**最频繁**的一个（`0x10048E63`/`0x10049050`/`0x100490CE` 三处）。返回 `al` 表示成功与否。
- **证据**: `[ASM-VERIFIED]`（116 行全读）。
- **调用者**: `sub_10048E63`、`sub_10049050`、`sub_100490CE`
- **置信度**: high

### `0x10048DCC` — `CD3DXErr_ParseState_Idle`
- **大小**: 151 B
- **摘要**: 状态字 `0x34`，虚槽只有 `+0x0C`。`0x10048E63` 在 `[+0x190]+0x50 == 0` 时走它（另一支走 `0x10048CF5`）。
- **证据**: `[ASM-VERIFIED]`（88 行全读）。
- **调用者**: `sub_10048E63+22`
- **置信度**: high

### `0x10048E63` — `CD3DXErr_DispatchStateMachine`
- **大小**: 493 B
- **摘要**: **整批的中枢：D3DX 错误状态机总派发**。`arg_0` = 对象。主循环从 `loc_10048E6F` 开始：`[+0x178]` 为 0 时先按 `[[+0x190]+0x50]` 选 `0x10048DCC`/`0x10048CF5` 拉一条记录（失败返回 0）；然后对 `[+0x178]` 做 **`0xC5`..`0xFE` 的巨型 switch**：`0xC5..0xC8`→`0x1004856E`；`0xC4`→`0x100486C5`；`0xC9`/`0xCA`/`0xC2`/`0xC1`→`0x10047C0B`（带不同 `arg`）；`0xDB`→`0x10048959`；`0xDA`→`0x10047F06`；`0xDD`→`0x10048B82`；`0xDC`→`0x10048C59`；`0xFE`→`[[+0x190]+0x0C]()`；**`0xD0..0xD7` 区间走 `call dword ptr [ecx+eax*4-370h]`（即 `[+0x190]` 表内 `index*4 - 0x370` 的通用槽）**；其余落默认分支写状态 `0x43`。
- **证据**: `[ASM-VERIFIED]`（251 行全读）。**关键证据**：`call dword ptr [ecx+eax*4-370h]` 是**表基址 + 索引**的通用虚派发，`0x100491E7` 正是该表的安装者。
- **调用者**: 无代码 xref；`DATA XREF: sub_100491E7+21` → 被装进 `[+0x190]+4`
- **置信度**: high

### `0x10049050` — `CD3DXErr_DispatchState_A`
- **大小**: 126 B
- **摘要**: 状态字 `0x61`，调 `sub_10048CF5` 后按 `[+0x54]` 与虚槽 `+0x14` 走一支。
- **证据**: `[ASM-VERIFIED]`（60 行全读）。
- **调用者**: 无代码 xref；被装到 `[+0x190]+8`
- **置信度**: medium

### `0x100490CE` — `CD3DXErr_DispatchState_B`
- **大小**: 239 B
- **摘要**: 状态字 `0x60/0x75`，调 `sub_10048CF5`，按 `+0x178`/`+0x18`/`+0x1C` 分支。
- **证据**: `[ASM-VERIFIED]`（125 行全读）。
- **置信度**: medium

### `0x100491BD` — `CD3DXErr_Reset`
- **大小**: 42 B
- **摘要**: **状态清零**：`[+0xC4]`/`[+0x7C]`/`[+0x178]` 置 0，再经 `[+0x190]` 把 `+0x50`/`+0x51`（两字节 flag）与 `+0x58` 清零。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。
- **调用者**: `sub_100491E7+`
- **置信度**: high

### `0x100491E7` — `CD3DXErr_InstallVTable`
- **大小**: 125 B
- **摘要**: **★★ 本批最重要：D3DX 错误对象的虚表安装器**。`alloc(0x5C, 0)` 建对象存 `[+0x190]`，然后逐槽写函数指针：
  `+0x00 = sub_100491BD`（Reset）、`+0x04 = sub_10048E63`（总派发）、`+0x08 = sub_10049050`、`+0x0C = sub_10048C59`，再把 `0x10..0x4C`（`eax=0x10` 起、`cmp eax,0x50` 止、步长 4）**全部填 `sub_10048C59`**（默认项），最后覆盖 `+0x10 = sub_100481B8`、`+0x48 = sub_100483F4`，末尾调 `sub_100491BD` 复位。
- **证据**: `[ASM-VERIFIED]`（40 行全读）。**这张表就是 `0x10048E63` 里 `[ecx+eax*4-370h]` 的运行期基础**（`-0x370` 对应 `0x190` 处的负偏移换算）。
- **调用者**: `sub_100475B3+96`
- **置信度**: high

### `0x10049264` — `__cdecl_atexit_variant`
- **大小**: 76 B
- **摘要**: 调 `sub_10056F9C` 后 `_exit`。**这是 CRT 退出路径，不是业务**。
- **证据**: `[ASM-VERIFIED]`（16 行全读）。含 `_exit`。
- **调用者**: 无（被 `0x10049358` 写入表 `+0x00`）
- **置信度**: high（CRT）

### `0x100492B0` — `jpeg_format_message`（IJG libjpeg 6b `jerror.c`）
- **大小**: 151 B
- **摘要**: **★★ libjpeg 6b 的 `format_message`**。① `msg_code = [[arg_0]]->[+0x14]`；② 若 `0 < code <= [+0x74]`（=0x77）→ `msgtext = [+0x70][code]`（`off_1006A320` 的 `jpeg_std_message_table`）；③ 否则走 `[+0x78]`/`[+0x7C]`/`[+0x80]` 的**"最后一条消息"缓存**（`msg_code` 落在 `[last_code_lo, last_code_hi]` 区间就复用 `[+0x78][code-last_lo]`）；④ 都没有则回退 `[+0x70][0]` 并写 `[+0x18] = msg_code`；⑤ **扫描格式串找 `%s`**：循环 `dl=[esi]`、遇 `'%'` 看下一字节是否为 `'s'`；⑥ 若是 `%s` → `sprintf(buf, fmt, &eax+0x18)`（即把参数数组指针传进去，`+0x18..+0x34` 共 7 个 dword 实参）；否则 `sprintf(buf, fmt, [+0x1C..+0x34] 七个数)`。
- **证据**: `[ASM-VERIFIED]`（89 行全读）。表 `off_1006A320` @ asm 行 173613 内容 = `dd offset aBogusMessageCo`，串 `aBogusMessageCo = "Bogus message code %d"`，**与 SKILL §3.0.19 的 IJG libjpeg 6b 指纹完全一致**。
- **调用者**: 无代码 xref；`DATA XREF: sub_10049358+1A` → 装进 `err_mgr+0x0C`
- **置信度**: **high（铁证：libjpeg 6b）**

### `0x10049347` — `jpeg_reset_error_mgr`（`jerror.c`: `reset_error_mgr`）
- **大小**: 17 B
- **摘要**: `num_warnings=0`（`[+0x6C]=0`）+ `msg_code=0`（`[+0x14]=0`）。**IJG `reset_error_mgr` 的原样实现**。
- **证据**: `[ASM-VERIFIED]`（11 行全读）。
- **调用者**: 无代码 xref；`DATA XREF: sub_10049358+21` → 装进 `err_mgr+0x10`
- **置信度**: **high（铁证：libjpeg 6b）**

### `0x10049358` — `jpeg_std_error`（`jerror.c`）
- **大小**: 76 B
- **摘要**: **★★ libjpeg 6b 的 `jpeg_std_error(struct jpeg_error_mgr *err)`**。逐字段写：
  `+0x00 = sub_10049264`（`error_exit`，含 `_exit`）、`+0x04 = loc_1004927F`（`emit_message`）、`+0x08 = sub_1003C28D`（`output_message`）、`+0x0C = sub_100492B0`（`format_message`）、`+0x10 = sub_10049347`（`reset_error_mgr`）、`+0x14 = 0`（`msg_code`）、`+0x68/+0x6C = 0`（`trace_level`/`num_warnings`）、**`+0x70 = off_1006A320`（`jpeg_std_message_table`）、`+0x74 = 0x77`（`JMSG_LASTMSGCODE` = 119）**、`+0x78/+0x7C/+0x80 = 0`（`last_jpeg_message` 缓存）。
- **证据**: `[ASM-VERIFIED]`（21 行全读）。**`+0x74 = 0x77` 与 libjpeg 6b 的 `JMSG_LASTMSGCODE` 数值一致**。
- **调用者**: `sub_1003C2D0+16`
- **置信度**: **high（铁证：libjpeg 6b）**

### `0x100493A4` — `jpeg_emit_message_body`（`emit_message` 的打印部分）
- **大小**: 135 B
- **摘要**: 构造 `"[XX XX XX XX]: <msg>"` 形式串。循环 4 次（`esi<4`），每次取 `[[arg_0]+0x10C+esi]` 一字节：若在 `'a'..'z'` 或 `'Z'` 段内直接原样写，否则写 `'['` + `byte_1006B698[hi_nibble]` + `byte_1006B698[lo_nibble]` + `']'`（**十六进制转义**，表 `byte_1006B698` 即 `"0123456789ABCDEF"`）；随后若 `arg_4 != 0` 追加 `": "` 再 `rep movsd`（`ecx=0x10` → 64 B），否则直接 `'\0'` 收尾。
- **证据**: `[ASM-VERIFIED]`（75 行全读）。
- **调用者**: `sub_10049478`、`sub_1004949D`
- **置信度**: high

### `0x1004942B` — `jpeg_set_output_message_sink`
- **大小**: 26 B
- **摘要**: 4 个 dword 存进 `+0x48`/`+0x40`/`+0x44`。`+0x40` 就是 `output_message` 回调指针（见 `0x10049445`）。
- **证据**: `[ASM-VERIFIED]`（16 行全读）。
- **调用者**: `sub_100494C2+4B`
- **置信度**: high

### `0x10049445` — `jpeg_error_exit`（`error_exit`，带 `longjmp`）
- **大小**: 30 B
- **摘要**: **IJG `error_exit`**：若 `[+0x40]`（`output_message` 回调）非空则 `call eax`，然后 `longjmp(buf, 1)`。
- **证据**: `[ASM-VERIFIED]`（22 行全读）。含 `_longjmp`。
- **调用者**: **15 处**（`sub_10058C9F` ×5、`sub_1005853A` ×9、`sub_1004B47A` ×2、`sub_10049758` ×4 …）—— 遍布整个 libjpeg 解码路径
- **置信度**: **high（铁证：libjpeg 6b）**

### `0x10049463` — `jpeg_emit_message`（仅回调，不 longjmp）
- **大小**: 21 B
- **摘要**: 若 `[+0x44]`（`emit_message` 回调）非空则 `call eax`，**不** `longjmp`。是 `0x10049445` 的"软"版本。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。
- **调用者**: 10 处（`sub_10058A9E` ×5、`sub_100589AF` ×4、`sub_100588A4` ×3 …）
- **置信度**: high

### `0x10049478` — `jpeg_emit_message_warn_entry`
- **大小**: 37 B
- **摘要**: 栈开 0x50，先 `sub_100493A4`（构造 `"[...]"` 串），再 `sub_10049445`（`error_exit`）。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。
- **调用者**: `sub_10057C56`、`sub_100584AE`、`sub_10058C55`
- **置信度**: high

### `0x1004949D` — `jpeg_emit_message_entry`
- **大小**: 37 B
- **摘要**: 同 `0x10049478` 但尾部调 `sub_10049463`（软回调，不 longjmp）。
- **证据**: `[ASM-VERIFIED]`（21 行全读）。
- **调用者**: `sub_100584AE+6D`
- **置信度**: high

### `0x10058EC3` — `zlib_crc32`（**zlib，非业务**）
- **大小**: 269 B
- **摘要**: **★★ zlib `crc32()` 的标准 8 路展开实现，铁证**。① `arg_4 == 0`（长度 0）→ 返回 0；② `crc = ~arg_0`；③ 主循环 `arg_8 >= 8` 时**一次吃 8 字节**：每字节 `crc = crc_table[(crc ^ b) & 0xFF] ^ (crc >> 8)`，查表 `dword_1006C2F8[ebx*4]`（**即 zlib 的 `crc_table[256]`**）；④ 尾部按 `arg_8` 剩余逐字节同公式；⑤ 返回 `~crc`。
- **证据**: `[ASM-VERIFIED]`（124 行全读）。表 `dword_1006C2F8` @ asm 行 174290 首元素 `dd 0`；`mov esi, ds:dword_1006C2F8[ebx*4]` 出现 8 次/轮 —— **zlib `crc32.c` 的 `DOBIG`/`DOBIG8` 宏形态，字节级一致**。
- **调用者**: `sub_1004B8B4+5`、`sub_10057BDE-C2DF`（PNG 路径）
- **置信度**: **high（铁证：zlib）**

### `0x10058FD0` — `d3dx_sincos_2f_sse`（D3DX8 SSE 内核）
- **大小**: 496 B
- **摘要**: **D3DX8 的 `sincos` 双输出 SSE 内核**（2 个 float 输入 → 2 个 float 输出）。① 取 `[arg_0]` 的 xmm（4 float）；② 掩码 + 多项式：`andps 0x10077760/0x10077750`（符号/绝对值掩码）→ `mulps 1/(2π)` → `addps 0.5` → `subps 0.5` 取整（`cvttps2dq` 的经典 float 取整序列）；③ 再 `mulps` 一长串系数（`0x10077690/0x10077680/.../0x10077630`）做 **sin/cos 的 Taylor/Cephes 多项式**；④ 通过 `cmpneqps` + `andps`/`andnps`/`orps` 按象限在 sin/cos 两套结果间选；⑤ 用 `shl eax,1Eh` 从浮点指数位提取符号，最后 `xorps xmm0/xmm1` 附加符号；⑥ 结果分别写 `[arg_4]`（cos）与 `[arg_8]`（sin），各一个 xmm。
- **证据**: `[ASM-VERIFIED]`（139 行全读）。常量区 `0x10077630..0x10077760` 共 33 个 16 B 常量，是**典型的 D3DX 数学常量块**（与本批 `0x100591C0`/`0x100592B0` 的常量块 `0x10077780..0x10077A00` 相邻）。
- **调用者**: `sub_1004ED8E+4F`（被业务/库混编路径调用）
- **置信度**: high（**内核身份确认；但"这是 D3DX 静态库函数"→ 见小结的漏剔报告**）

### `0x100591C0` — `d3dx_atan2_f_sse`（D3DX8 SSE 内核）
- **大小**: 240 B（`retn 10h` → 3 个栈实参 + `xmm0` 传入）
- **摘要**: **`atan2f` 的 SSE 多路实现**。`xmm0` 入参，`pand`/`movaps xmm1` 拆符号；`mulps`+`addps`+`subps` 取整；`shufps xmm4,39h` 三次做横向旋转；`andps/psubd/paddd/pand/pslld 1Eh/pxor` 混合指数符号；主体是 `xmm5` 的 **7 次 `mulps`+`addps` 有理多项式**（系数 `0x100777C0/0x100777B0/0x100777A0/0x10077790/0x10077780`）；末尾按 `cmpneqps` 结果 `andps`/`andnps` 选出 atan 的 4 个象限分支，`orps` 合成。
- **证据**: `[ASM-VERIFIED]`（54 行全读）。`retn 10h` 是 `__stdcall` 传 3 个栈参数。
- **调用者**: `sub_1004F17E+1D`、`sub_1004F1FE+33`
- **置信度**: high（内核身份）

### `0x100592B0` — `d3dx_atan_f_sse`（D3DX8 SSE 内核）
- **大小**: 528 B
- **摘要**: `0x100591C0` 的**单输入版本**（`atanf`）：结构完全同构 —— 掩码 `0x10077980/0x10077970`、取整序列（`mulps 0x10077960` + `addps/subps 0x10077910`）、7 次多项式（`0x10077950..0x10077850`）、象限选择。差别只在常量块（**整套偏移 +0x220**）与没有 `unpcklps xmm7,xmm3` 的尾巴。
- **证据**: `[ASM-VERIFIED]`（85 行全读）。
- **调用者**: `sub_1004F70E+4F`
- **置信度**: high

### `0x100594C0` — `d3dx_sqrt_2f_3dnow`（D3DX8 **3DNow!** 内核）
- **大小**: 256 B
- **摘要**: **3DNow! `pfrsqrt`/`pfrcpit1`/`pfrcpit2` 牛顿迭代求平方根（2 路 float）**。`movd mm7/mm6, dword_10077A58`（符号掩码）、`psrld mm7,1` 处理符号；`pfmax`/`pfmin` 取绝对值大者；`pfrcp` 求倒数近似 → `pfrcpit1`/`pfrcpit2` 两次迭代；再 `pfmul` 自乘、`pfadd` 一长串系数（`0x10077A90/0x10077A8C/0x10077A88/0x10077A94/0x10077A98/0x10077A9C`）做 **sqrt 的多项式修正**；`pfsub` 处理负号；末尾 `por` 合符号位。
- **证据**: `[ASM-VERIFIED]`（60 行全读）。**3DNow! 指令 `pfrcp`/`pfrsqit1`/`pfrcpit2`/`pfmax`/`pfmin` 是铁证** —— 只有 D3DX8 PSGP 的 AMD 后端才用这套。
- **调用者**: `sub_1004FEDB+A5`
- **置信度**: high（内核身份，**D3DX8 PSGP 3DNow 后端**）

### `0x100595C0` — `d3dx_rsqrt_f_3dnow`（D3DX8 **3DNow!** 内核）
- **大小**: 512 B
- **摘要**: `1/sqrt(x)` 的 3DNow! 实现。核心序列：`pfrsqrt mm7, mm0` → `movq mm1,mm7` → `pfmul mm7,mm7`（x0*x0）→ `pfrsqit1 mm7, mm0`（牛顿第一步）→ `pfrcpit2 mm7, mm1`（第二步）→ `pfmul mm7, mm0`。之后是与 `0x100594C0` 同族的多项式修正与符号处理。
- **证据**: `[ASM-VERIFIED]`（62 行全读）。
- **调用者**: `sub_1004F8C6+72`、`sub_10050195+2C`、`sub_100502E1+`（多处）
- **置信度**: high

### `0x100597C0` — `d3dx_exp_f_3dnow`（D3DX8 **3DNow!** 内核）
- **大小**: 992 B（本批最大）
- **摘要**: **`exp`/`exp2` 的 3DNow! 多项式内核**。用 `dword_10077A60/10077A64/10077A68` 掩码取指数/尾数，`psrld mm4,17h` 拆指数位；`pcmpgtd`/`pcmpeqd` 判边界与 inf/nan；`pi2fd` 把整数指数转 float；`pfrcp`+`pfrcpit1`+`pfrcpit2` 求倒数；主体是 **`mm2` 的完整 Horner 展开**（`0x10077AC8/ACC/AD0/AD4/AD8/ADC/AE0/AE4/AEC` 共 9 个系数），最后 `pfadd mm2, mm7`（指数补偿）+ `pfadd mm2, mm3`（边界补偿）后按 `pandn`/`por` 选 inf/0 分支。
- **证据**: `[ASM-VERIFIED]`（56 行全读）。
- **调用者**: `.text:100598C0`（同段内尾部，`0x100598C0` 处有一段 `jmp` 尾巴，属同一 D3DX 数学组的 dispatch 包装）
- **置信度**: high（内核身份）

## 批次小结

- 已确认 **22** / 存疑 **18**（存疑集中在 `0x1004798F`~`0x100490CE` 这 14 个"状态字 0x4B..0x77"的 D3DX 错误机子分支：**函数边界、虚表槽位、调用关系全部铁证，但每个分支对应哪个 HRESULT/notice 类型未深挖**，还有 `0x100477EB`/`0x10047885`/`0x10048B82`/`0x10049050` 的语义）

- **本批是纯业务吗：不是。** 40 个 EA 里业务数 **0**。分四大块：

  | 块 | EA | 数量 | 归类 |
  |---|---|---|---|
  | D3DX8 错误对象（`CD3DXErr_*`） | `100477EB`..`100490CE` | 20 | **D3DX8 静态库** |
  | IJG libjpeg 6b `jerror.c` | `10049264`..`1004949D` | 10 | **libjpeg 6b 静态库** |
  | zlib `crc32` | `10058EC3` | 1 | **zlib 静态库** |
  | D3DX8 数学内核（SSE + 3DNow!） | `10058FD0`..`100597C0` | 7 | **D3DX8 PSGP 静态库** |

  **只有 `0x100491E7`（虚表安装器）勉强算"业务 glue"** —— 它是 D3DX 错误机在 Iks3DGrp 里的安装点，但仍然是 D3DX 的一部分。

- **★★ 队列域标签严重错误（需主程修数据）**：队列给 B032 标 `domain=battle_3d`，实测与战斗/场景**毫无关系**。
  建议改 `domain=library_support`（或直接归 `library` 剔出业务批次）。
  根因同 B055/B056：`summarize.py` 在 Iks3DGrp（无 `index.json`、`pseudo_line=null`、`apis=[]`）上功能域判别失效，只能按地址区间兜底。

- **★★★ 漏剔的库（必须先修 `scan_libs.py` 再继续切批）**：本批暴露出 **3 处**规则漏洞。
  按任务书要求逐条列出 EA：

  1. **libjpeg 6b 漏剔 10 个**（SKILL §3.0.19 已警告"可能漏剔"，**本批坐实**）：
     `0x10049264`、`0x1004927F`(loc)、`0x100492B0`、`0x10049347`、`0x10049358`、`0x100493A4`、`0x1004942B`、`0x10049445`、`0x10049463`、`0x10049478`、`0x1004949D`
     **判据**：`sub_10049358 = jpeg_std_error`，`[+0x70] = off_1006A320 = "Bogus message code %d"`、`[+0x74] = 0x77`(JMSG_LASTMSGCODE)、`[+0x00] = _exit`、`[+0x0C] = format_message`、`[+0x10] = reset_error_mgr`；`sub_10049445` 含 `_longjmp`。
     **规则补丁**：`off_1006A320` 本身就是 `jpeg_std_message_table`，**把"引用 `off_1006A320`"加为 libjpeg 判据**（比字符串匹配可靠）。

  2. **zlib 漏剔 1 个**：`0x10058EC3`（`crc32`）。
     **判据**：`dword_1006C2F8[256]` 查表 + 8 次/轮展开 + `not`/`not` 包裹。
     **规则补丁**：`dword_1006C2F8` 是 zlib `crc_table`，**落在已知 zlib 区间 `0x100494C2–0x10058C9F` 之外**（`0x10058EC3` 已越界 ~0x1C0）。**区间上界必须从 `0x10058C9F` 扩到 `0x10058EC3+269 = 0x10058FD0`**。
     这正是 SKILL §3.0.20 "区间写到哪会反复出错"的第 4 次复发。

  3. **D3DX8 数学内核漏剔 7 个**（**新类型，SKILL 目前只覆盖 `call sub_1003B9F0` + `jmp off_100758xx` 两种判据**）：
     `0x10058FD0`、`0x100591C0`、`0x100592B0`、`0x100594C0`、`0x100595C0`、`0x100597C0` —— 全部命中 D3DX 常量块 `0x10077630..0x10077B14`；
     `0x100597C0` 由 `.text:100598C0` 的尾巴包装，也属同组。
     **判据（新，机器码级）**：
     - **3DNow! 指纹**：函数体内出现 `pfrcp`/`pfrsqit1`/`pfrcpit1`/`pfrcpit2`/`pfmax`/`pfmin`/`pf2id`/`pi2fd`/`pfsubr` 任一 → 铁定 D3DX8 PSGP 的 AMD 后端；
     - **常量块指纹**：引用 `0x10077630..0x10077B20` 之间的 `xmmword_`/`qword_`/`dword_` 常量 → D3DX8 数学常量块；
     - **SSE 多项式指纹**：`mulps`+`addps` 链 ≥6 级 + `cmpneqps` + `andps`/`andnps`/`orps` 三角 → D3DX8 SSE 内核。
     **建议把区间 `0x10058FD0–0x10059800` 整段划为 D3DX math**（本批只取到 `0x100597C0`，`0x100598C0` 尚有余量）。

  4. **另注意**：`0x10059BA0`（B033）也是同族 3DNow! 内核，**区间必须连续覆盖 `0x10058FD0–0x1005A0B8`**。

- **域标签是否正确**：**不正确**（见上）。应为 `library_support` / `library`。

- **关键线索**：
  1. **D3DX8 错误机的完整虚表布局（本批铁证，可直接写进 VTABLES.md）**：
     对象 `alloc(0x5C)`，`[this+0x190]` 指向它。

     | 槽 | 函数 | 角色 |
     |---|---|---|
     | `+0x00` | `sub_100491BD` | `Reset` |
     | `+0x04` | `sub_10048E63` | **总派发状态机** |
     | `+0x08` | `sub_10049050` | 状态分支 A |
     | `+0x0C` | `sub_10048C59` | 默认填充 |
     | `+0x10` | `sub_100481B8` | notice 解析 |
     | `+0x48` | `sub_100483F4` | notice 解析 B |
     | `+0x10..+0x4C` | `sub_10048C59` | 全默认 |

     通用槽访问式：`call dword ptr [table + code*4 - 0x370]`（`0xD0..0xD7` 区间）。
  2. **`0x48E63` 的 switch 值 → 函数映射表**（可直接做 1:1 移植）：
     `0xC5..0xC8 → 0x1004856E`；`0xC4 → 0x100486C5`；`0xC9/0xCA/0xC1/0xC2 → 0x10047C0B`；
     `0xDB → 0x10048959`；`0xDA → 0x10047F06`；`0xDD → 0x10048B82`；`0xDC → 0x10048C59`；`0xFE → [[0x190]+0x0C]`；`0xD0..0xD7 → [0x190]+code*4-0x370`；其余 → 状态 `0x43`。
  3. **错误记录步长 `0x54`（84 B）** —— 与 `CEffect` 的 `sar 4`、`CMObjMgr` 的 `sar 2` **都不是一回事**，这是 D3DX 错误记录数组，**移植时不要复用任何现有对象表**。
  4. **libjpeg 的 `error_mgr` 结构布局（本批铁证）**：
     `+0x00` error_exit、`+0x04` emit_message、`+0x08` output_message、`+0x0C` format_message、`+0x10` reset_error_mgr、`+0x14` msg_code、`+0x18..+0x34` msg_parm（7 dword）、`+0x40` output_message 回调指针、`+0x44` emit_message 回调指针、`+0x48` 第 3 回调、`+0x68` trace_level、`+0x6C` num_warnings、`+0x70` msg_table、`+0x74` last_msg_code(0x77)、`+0x78/+0x7C/+0x80` 最后消息缓存。
  5. **zlib `crc_table` 位置**：`dword_1006C2F8`（`.rdata` 行 174290 起，256 × dword）。
  6. **libjpeg `jpeg_std_message_table` 位置**：`off_1006A320`（`.rdata` 行 173613 起）。
  7. **D3DX 十六进制转义表**：`byte_1006B698` = `"0123456789ABCDEF"`（libjpeg `emit_message` 用）。

- **需要主程跟进**：
  1. **修 `scan_libs.py` 的 libjpeg 判据**：加 `off_1006A320` 引用检测（见漏剔第 1 条）。
  2. **扩 zlib 区间上界** `0x10058C9F → 0x10058FD0`（见漏剔第 2 条）。
  3. **新增"D3DX8 数学内核"判据**（3DNow! 助记符 + 常量块 `0x10077630..0x10077B20`），区间 `0x10058FD0–0x1005A0B8`（见漏剔第 3/4 条）。
  4. **B032/B033 应从业务队列剔除并重排**（本批业务量 = 0，白耗子代理额度）。
  5. `VTABLES.md` 补录 D3DX 错误机 `0x5C` 字节对象表（槽位见关键线索 1）。
