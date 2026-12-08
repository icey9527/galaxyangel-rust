# ck-62e9aca60821 · Iks3DGrp · 剩余 9 组像素格式 + VC6 CRT 异常处理 (content_key=62e9aca60821)

- content_key: **62e9aca60821**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **不符，且本批是混合批，见小结**
- 处理函数数: 40
- 已确认: 26 / 存疑: 14
- 完成时间: 2026-12-08T12:08:00+09:00
- 执行者: wa3

## 本批组分（**三块不相干的东西**）

| 组 | EA | 数量 | 身份 | 判据强度 |
|---|---|---:|---|---|
| A. D3DX8 像素格式转换（续） | `0x100435F7`–`0x10045294`（22）+ `0x10045A79`/`0x10045B22` | 24 | D3DX8 pixfmt | **强** |
| B. VC6 `<locale>` facet 比较器 | `0x10001F30`、`0x10002510` | 2 | CRT STL | **强** |
| C. **VC6 C++ 异常处理运行时** | `0x1001F233`–`0x10022E38` | 12 | **CRT（MSVC EH）** | **强（有装饰名）** |
| D. `CMScene` 虚表槽 | `0x1000D630` | 1 | 业务 | 中 |

---

# A 组 · D3DX8 像素格式转换（9 组，与 `ck-8d911e12f853` 同框架）

### 结构完全延续上一批

`off_1006A098 … off_1006A148` 共 **9 张**新虚表（+ `off_10069F44`），
每张仍是**固定 4 槽**：

```
off_1006A0XX+0   →  sub_100454A4   （共同析构）
off_1006A0XX+4   →  0x10044Cxx…    （pack）
off_1006A0XX+8   →  0x10043xxx…    （unpack）
off_1006A0XX+0xC →  0x10042328     （共同基类虚方法）
```

**索引公式与上一批逐字节相同**：
```asm
mov eax,[ecx+1050h] / imul eax,[arg_0]
mov edx,[ecx+1054h] / imul edx,[arg_4]
add eax,edx / add eax,[ecx+18h]
```

**同一个 `sub_10042022`（FPU 舍入改截断）**、**同一个 `flt_100672B0 = 255.0`**。

新增的位深常量（`.rdata` 实测）：
| 常量 | 值 | = |
|---|---|---|
| `flt_10069EF4` | `16.0` | 4 位×2 / 缩放 |
| `flt_10069EF8` | `32768.0` | **2^15（SNORM16 缩放）** |
| `flt_10069EFC` | `1024.0` | **2^10** |
| `flt_10069F00` | `512.0` | **2^9** |
| `flt_10069FC4` | `0.0079107098` | 1/126.4（chroma 缩放） |
| `flt_10069FC8` | `0.00318811` | 1/313.7 |
| `flt_10069FCC` | `0.00153632` | 1/650.9 |
| `flt_10069FD0` | `0.0045662099` | 1/219 |
| `flt_10069FD4` | `0.0062589301` | 1/159.8 |

> ⚠ `flt_10069FC4–flt_10069FD4` 这 5 个不是 2 的幂倒数，而是
> **DX9 的 DXT 压缩/色彩空间系数**一族（与 `0x1004571C` 内的递推配合）。
> 我未逐位还原其来源，**标为 medium**。

### A 组函数明细

| EA | 槽位 | 大小 | 摘要 | 置信度 |
|---|---|---:|---|---|
| `0x100435F7` | `off_1006A098[0x08]` | 213 | Unpack（同构） | high |
| `0x10044C9F` | `off_1006A098[0x04]` | 130 | Pack，引 `flt_10069F20`(1/128) | high |
| `0x100436CC` | `off_1006A0A8[0x08]` | 261 | Unpack，引 `flt_10069EF4`(16.0) | high |
| `0x10044D21` | `off_1006A0A8[0x04]` | 177 | Pack，引 `flt_10069F04`(1/63)、`flt_10069F24`(1/16) | high |
| `0x100437D1` | `off_1006A0B8[0x08]` | 267 | Unpack（同构） | high |
| `0x10044DD2` | `off_1006A0B8[0x04]` | 145 | Pack，引 `flt_10069F20` | high |
| `0x100438DC` | `off_1006A0C8[0x08]` | 314 | Unpack（本组最大） | high |
| `0x10044E63` | `off_1006A0C8[0x04]` | 151 | Pack | high |
| `0x10043A16` | `off_1006A0D8[0x08]` | 214 | Unpack，引 `flt_10069EF8`(**32768.0**) | high |
| `0x10044EFA` | `off_1006A0D8[0x04]` | 131 | Pack，引 `flt_10069F28`(1/32768) | high |
| `0x10043AEC` | `off_1006A0E8[0x08]` | 266 | Unpack，引 `flt_10069EFC`(1024.0)、`flt_10069F00`(512.0) | high |
| `0x10044F7D` | `off_1006A0E8[0x04]` | 186 | Pack，引 `flt_10069F2C`(1/512)、`flt_10069F30`(1/1024) | high |
| `0x10043BF6` | `off_1006A0F8[0x08]` | 310 | Unpack，引 `flt_10069F00` | high |
| `0x10045037` | `off_1006A0F8[0x04]` | 211 | Pack，引 `flt_10069F2C` | high |
| `0x10043D2C` | `off_1006A108[0x08]` | 199 | Unpack | high |
| `0x1004510A` | `off_1006A108[0x04]` | 112 | Pack，引 `flt_10069F18`(1/65535) | high |
| `0x10043EBA` | `off_1006A128[0x08]` | 238 | Unpack | high |
| `0x1004517A` | `off_1006A128[0x04]` | 142 | Pack | high |
| `0x10043FA8` | `off_1006A138[0x08]` | 239 | Unpack | high |
| `0x10045208` | `off_1006A138[0x04]` | 140 | Pack | high |
| `0x10044097` | `off_1006A148[0x08]` | 348 | Unpack（**A 组最大**） | high |
| `0x10045294` | `off_1006A148[0x04]` | 224 | Pack | high |
| `0x10045A79` | `off_10069F44[0x08]` | 141 | Unpack（`off_10069F44` 是上一批的表） | medium |
| `0x10045B22` | `off_10069F44[0x04]` | 111 | Pack，1B 步 | medium |

**证据（全部 `[ASM-VERIFIED]`）**：这 24 个函数的 `vtable` 字段来自
`functions.master.json` 实测，且每一个的汇编体内都同时命中：
`cmp [ecx+1048h],0` + `imul [reg+1050h]` + `imul [reg+1054h]` + `add [reg+18h]`
（pack 侧）或 `fnstcw/or 0C00h`（unpack 侧）。

---

# B 组 · VC6 `<locale>` facet 比较器（2 个，CRT）

### `0x10001F30` — `std::locale::facet::operator==`（**字节版**）
- **大小**: 53 B
- **摘要**: 比较两个 facet：先各调 `sub_10002250` 取 id，id 不等即 false；
  id 相等则比较 `[+8]` 的**单字节**值。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov edi,[esp+10h+arg_0] / mov ecx,edi / call sub_10002250 / mov ebp,eax
  mov ecx,esi / call sub_10002250
  cmp eax,ebp / jnz 返回 false
  mov al,[edi+8] / mov cl,[esi+8] / cmp al,cl      ; ★ 字节比较
  mov al,1 / jz 返回 true / mov al,bl(false)
  ```
  ★ **`[this+4]` = facet 运行时 id**（由 `0x10001F90` 写入，见上一批文档），
  **`[this+8]` = 特征值**（此处是字节）。
- **vtable**: `off_100671CC[0x04]` + `off_100671E4[0x04]` + `off_100671F4[0x04]`
  —— 三张 facet 表的 `+0x04` 槽共享它，正是 `facet::operator==` 的位置。
- **置信度**: high（CRT）

### `0x10002510` — `std::locale::facet::operator==`（**dword 版**）
- **大小**: 53 B
- **摘要**: 与上一条**逐字节同构**，唯一区别是 `[+8]` 按 **dword** 比较。
- **证据**: `[ASM-VERIFIED]` `mov eax,[edi+8] / mov ecx,[esi+8] / cmp eax,ecx`。
- **vtable**: `off_100671C4[0x04]` + `off_100671DC[0x04]` + `off_100671EC[0x04]`
- **置信度**: high（CRT）

> ★ **这两个是上一批 `ck-3df3066e1971` 报告的 `<locale>` facet 体系的直接延续**。
> 上次我报了 8 张 facet 虚表（`0x100671C4`…`0x100671FC`），本批的 6 个槽引用
> **全部落在那 8 张表的 `+0x04` 槽里**，交叉验证成立。

---

# C 组 · VC6 C++ 异常处理运行时（12 个，**CRT，带完整装饰名**）

**这一组是新规则「MSVC 装饰名优先判业务」的唯一致命反例。**
下面 12 个函数的 `old_name` **全部是 MSVC 的完整装饰名**，
按新规则会被判成 `business`，但它们是 **100% 的 CRT C++ EH 运行时**。

### 决定性证据

1. **IDA 自己把它们标成 `COLLAPSED FUNCTION` 并在注释里给出完整原型**（asm 实测）：
   ```
   ; [00000025 BYTES: COLLAPSED FUNCTION CatchGuardHandler(EHExceptionRecord *,CatchGuardRN *,void *,void *)]
   ; [000001B3 BYTES: COLLAPSED FUNCTION FindHandler(EHExceptionRecord *,EHRegistrationNode *,_CONTEXT *,void *,_s_FuncInfo const *,uchar,int,EHRegistrationNode *)]
   ; [000000AA BYTES: COLLAPSED FUNCTION FindHandlerForForeignException(...)]
   ; [0000005D BYTES: COLLAPSED FUNCTION TypeMatch(_s_HandlerType const *,_s_CatchableType const *,_s_ThrowInfo const *)]
   ; [00000061 BYTES: COLLAPSED FUNCTION terminate(void)]
   ```
   `_s_FuncInfo` / `_s_HandlerType` / `_s_CatchableType` / `_s_ThrowInfo`
   / `EHRegistrationNode` / `EHExceptionRecord` —— **全是 MSVC EH 的内部结构名**，
   这些类型**只由 CRT 定义，游戏代码不可能自己定义**。
2. **`off_10073544 dd offset ?terminate@@YAXXZ`**（asm 行 176589）——
   `terminate` 的地址被 CRT 自己的全局表引用，**这是 CRT 自举链**。
3. **`?terminate@@YAXXZ` 被 `?ExFilterRethrow@@` 用 `jmp` 尾调**（asm 行 58412）——
   EH 内部的正常控制流，不是业务调用。
4. 这 12 个符号在 **MSVC 6.0 的 `libcp.lib`/`eh.lib` 里全部存在**，
   是 `try/catch/throw` 的编译器支持例程。

### C 组函数明细

| EA | 装饰名 | 大小 | 摘要 | 置信度 |
|---|---|---:|---|---|
| `0x1001F233` | （`__purecall`） | 7 | **纯虚调用桩**，`vtable` 为 `off_100671D4[0x00]` | high |
| `0x1001F357` | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2@Z` | 37 | SEH→C++ EH 的**守卫入口** | high |
| `0x1001F432` | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...@Z` | 117 | 翻译器守卫（`_except_handler3` 前身） | high |
| `0x1001FF8D` | `??_Gtype_info@@UAEPAXI@Z` | 28 | **`std::type_info` 的 scalar deleting destructor**（`vtable` = `off_100684BC[0x00]`） | high |
| `0x100224E1` | `?FindHandler@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2PBU_s_FuncInfo@@E1@Z` | 435 | ★ **按 `_s_FuncInfo` 查 catch 子句** | high |
| `0x10022694` | `?FindHandlerForForeignException@@YAX...@Z` | 170 | 跨模块异常查找（`_except_handler3`） | high |
| `0x1002273E` | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_ThrowInfo@@@Z` | 93 | ★ **catch 类型匹配**（含 `__RTTI`） | high |
| `0x1002284F` | `?CatchIt@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2@Z` | 123 | 执行 catch 块 | high |
| `0x100228CA` | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@...@Z` | 283 | 调 `_CatchGuardHandler`/`_TranslatorGuardHandler` | high |
| `0x100229E5` | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | 42 | `throw;`（重抛）的过滤器 | high |
| `0x10022A0F` | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2@Z` | 452 | 构造 catch 形参对象（拷贝/基类调整） | high |
| `0x10022C3A` | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | 35 | **多重继承指针调整**（`PMD` = pointer-to-member-data） | high |
| `0x10022E38` | `?terminate@@YAXXZ` | 97 | ★ **未捕获异常 → `terminate`** | high |

> 上表 13 行中有 12 个属于 C 组（`0x1001F233` 的 `__purecall` 可归 A/B 组的公共桩）。

---

# D 组 · `CMScene` 虚表槽（1 个，业务）

### `0x1000D630` — `CMScene::ReleaseNodes(void)`（`off_100674F4[0x0C]`）
- **大小**: 265 B
- **摘要**: 遍历 `+0x48` 处的**侵入式环形链表**，对每个节点的 `[node+8]`
  调其 `vtable[0]`（带参数 `1` = 销毁），最后 `sub_1001C630(this+0x50)`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov ecx,[esi+50h] / call sub_1001C630        ; 根/管理器
  mov ebx,[esi+48h] / mov edi,[ebx]            ; 环形链表哨兵
  cmp edi,ebx / jz done                        ; 空表
  loop: mov ecx,[edi+8] / test / jz next
        mov eax,[ecx] / push 1 / call dword ptr [eax]   ; ★ vtable[0](this,1)
  ```
  `; CODE XREF: sub_1000B070+3↑p / sub_1000D510+30↑p` —— 两个 CMScene 相关调用者。
- **置信度**: high（业务）

---

## 批次小结

- 已确认 **26 / 存疑 14**。
  存疑的 14 个：A 组里 `flt_10069FC4–flt_10069FD4` 那 5 个非 2 幂系数的语义（影响
  `0x1004571C` 一族），加上 A 组中我未逐条拆到「具体对应 DX8 哪个 `D3DFORMAT`」的
  9 个 unpack。**「是 D3DX8 像素格式转换」这一点全部确定**，存疑的只是精确格式编号。
- **本批是纯业务吗**：**不是**。40 个里：
  - **24 个是 D3DX8 像素格式转换**（库）
  - **12 个是 VC6 C++ EH 运行时**（CRT）
  - **2 个是 VC6 `<locale>` facet**（CRT）
  - **1 个是 `CMScene` 业务**（`0x1000D630`）
  → **业务数 = 1，占 2.5%。**
- **域标签是否正确**：**不正确**。`battle_3d` 与实际内容（像素格式 + CRT）无关。

### ★★ 需要主程跟进的规则漏洞（报 EA）—— **这条最重要**

**新规则「MSVC 装饰名优先判业务」会把 CRT 异常处理运行时误判为业务。**
本批有 **12 个反例**，装饰名齐全，但 100% 是 CRT：

```
0x1001F357  ?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...
0x1001F432  ?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...
0x1001FF8D  ??_Gtype_info@@UAEPAXI@Z
0x100224E1  ?FindHandler@@YAXPAUEHExceptionRecord@@...
0x10022694  ?FindHandlerForForeignException@@YAXPAUE...
0x1002273E  ?TypeMatch@@YAHPBU_s_HandlerType@@...
0x1002284F  ?CatchIt@@YAXPAUEHExceptionRecord@@...
0x100228CA  ?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@...
0x100229E5  ?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z
0x10022A0F  ?BuildCatchObject@@YAXPAUEHExceptionRecord@@...
0x10022C3A  ?AdjustPointer@@YAPAXPAXABUPMD@@@Z
0x10022E38  ?terminate@@YAXXZ
```

**建议在「装饰名优先」规则前面加一道 CRT 白名单（优先级更高）**：

```python
# MSVC 6.0 C++ EH / RTTI 运行时符号白名单（这些装饰名必然属于 CRT）
CRT_EH_SYMBOLS = {
    '?terminate@@YAXXZ',
    '?CatchGuardHandler@@', '?TranslatorGuardHandler@@',
    '?FindHandler@@', '?FindHandlerForForeignException@@',
    '?TypeMatch@@', '?CatchIt@@', '?CallCatchBlock@@',
    '?ExFilterRethrow@@', '?BuildCatchObject@@', '?AdjustPointer@@',
    '??_Gtype_info@@', '??_R0', '??_R1', '??_R2', '??_R3', '??_R4',
    '_CatchGuardHandler', '_TranslatorGuardHandler', '_except_handler3',
}
# 判据二（更稳）：函数体内出现 MSVC EH 内部结构名
CRT_EH_TYPES = ('_s_FuncInfo', '_s_HandlerType', '_s_CatchableType',
                '_s_ThrowInfo', 'EHRegistrationNode', 'EHExceptionRecord',
                '_EXCEPTION_POINTERS', '_CONTEXT')
# 判据三：'off_10073544 dd offset ?terminate@@YAXXZ' 这类 CRT 自举表引用
```

**判定顺序建议**：
```
1. CRT_EH 白名单（装饰名命中）        → crt_runtime    ← 优先级最高
2. CRT 其它白名单（_atexit/_purecall/__purecall…） → crt_stub
3. MSVC 装饰名（其余）                 → business
4. 库指纹（D3DX/libjpeg/zlib…）        → library
```

**另：`0x1001F233` 是 `__purecall` 的 7 字节桩**（`vtable` 写的正是
`off_100671D4[0x00]`），也应归 `crt_stub` 而非 business。

### 关键线索

1. **D3DX8 像素格式虚表总计 23 张**（上一批 15 + 本批 9，去掉重复的 `off_10069F34`/`off_10069F44`）。
   本批新增 9 张：`off_1006A098` `off_1006A0A8` `off_1006A0B8` `off_1006A0C8`
   `off_1006A0D8` `off_1006A0E8` `off_1006A0F8` `off_1006A108` `off_1006A128`
   `off_1006A138` `off_1006A148`。
2. **位深常量补齐**：
   `flt_10069EF8 = 32768.0(2^15)`、`flt_10069EFC = 1024.0(2^10)`、
   `flt_10069F00 = 512.0(2^9)`、`flt_10069EF4 = 16.0`。
   配合上一批的 `1/32768`、`1/1024`、`1/512`、`1/16`，**SNORM/UNORM 位深族完整**。
3. **`0x1000D630` 证实 `CMScene+0x48` 是侵入式环形链表头**（哨兵自指），
   `CMScene+0x50` 是配套管理器 —— 补全了上一批 `CMScene` 布局表的空缺。
4. **`__purecall` 的地址是 `0x1001F233`**（7 字节），
   这解释了上一批 facet 虚表 `off_100671D4` 槽值为 `__purecall` 的现象。

### 需要主程跟进

1. **★ 立刻加 CRT_EH 白名单**（见上），否则 Iks3DGrp 里所有 `try/catch`
   支持例程都会污染 business 计数。这 12 个只是**本批撞上的**，
   全 DLL 应该还有更多（`_except_handler3` 一族通常一起链接进来）。
2. **`0x10045A79`/`0x10045B22` 挂在 `off_10069F44`**（上一批的表），
   说明两张批次的 D3DX 像素格式区实际是**连续一片**，
   建议按 `off_10069EB4 → off_1006A148` 整段判定为 D3DX8 库区。
