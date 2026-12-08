# ⚠️ 这是**补遗**，不是主档

> **主档请看**：`DONE-ck-eecc78c955b6-Iks2DGrp-d3dx8_forwarder_final.md`（28 个 EA 全覆盖）
>
> **本文件定位**：只保留主档没有的 4 项独立证据。
> 因是补遗性质，**不含逐 EA `###` 小节** —— 这是有意的，不是遗漏。
>
> **批次状态**：`eecc78c955b6` 的 28 个 EA 已 100% 覆盖（主档 + 本补遗 + 另 1 份）。

---

# Iks2DGrp · eecc78c955b6 · 补遗：`0x620B07B7` 的引用计数契约与类布局

- content_key: eecc78c955b6
- 模块: Iks2DGrp（imagebase `0x62000000`）
- 性质: **补遗文件**（非独立建档）
- 执行者: wa7

> ## ⚠️ 本文件是补遗，不是主档
>
> 本 content_key 已有**两份完整主档**：
> - `DONE-ck-eecc78c955b6-Iks2DGrp-d3dx8_forwarder_final.md`（28 EA 全覆盖，含 `### 0x620B07B7` 小节）
> - `DONE-ck-eecc78c955b6-Iks2DGrp-d3dx8-com-shaderstate-UNRESOLVED.md`（wa2，性质判定）
>
> **`0x620B07B7` 的摘要与伪 C 请看 `forwarder_final` 第 152 行。**
> 本文件**只补 4 项主档未覆盖的证据**，避免重复建档。

## `0x620B07B7` 补 1：`+0x30` 是引用计数（主档未记）

`0x620B07B7` 调的是 `m_pSub->vftable[1]`（`call dword ptr [ecx+4]`）。
**`vftable[1]` 到底是什么**，由同族两个函数决定：

```asm
sub_620B06E1    proc near    ; .rdata:62110CC4 ← 槽 +0x04（第 1 槽）
                mov     eax, [esp+arg_0]
                inc     dword ptr [eax+30h]     ; ★ ++refcount
                mov     eax, [eax+30h]
                retn    4
```
```asm
sub_620B772C    proc near    ; .rdata:62110CC8 ← 槽 +0x08（第 2 槽）
                mov     ecx, [esp+arg_0]
                dec     dword ptr [ecx+30h]     ; ★ --refcount
                mov     eax, [ecx+30h]
                jnz     short locret_620B7741
                push    1
                call    sub_620B7684            ; 归零 → 自毁（1 = 标量删除）
                xor     eax, eax
locret_620B7741: retn    4
```

**结论**：`inc/dec [obj+0x30]` + 归零自毁 = **教科书级 COM 引用计数**。
`vftable[0]` = QueryInterface（`sub_620B069A`）、`vftable[1]` = **AddRef**、`vftable[2]` = Release。
**所以 `0x620B07B7` = 对子对象 AddRef。** `[ASM-VERIFIED]`

## `0x620B07B7` 补 2：类布局（由构造函数 `sub_620B7744` 反推，主档未记）

```asm
sub_620B7744    proc near    ; CODE XREF: sub_620BD001, sub_620BD079+20 ...
                mov     eax, ecx
                xor     ecx, ecx
                mov     dword ptr [eax], offset off_62110CC0   ; +0x00 vftable
                mov     [eax+4], ecx        ; +0x04
                mov     [eax+1Ch], ecx      ; ★ +0x1C  m_pSub —— 本函数读的就是它
                mov     [eax+40h], ecx
                mov     [eax+10h], ecx
                mov     [eax+14h], ecx
                mov     [eax+18h], ecx
                mov     [eax+2Ch], ecx
                mov     [eax+48h], ecx
                mov     [eax+4Ch], ecx
                mov     [eax+44h], ecx
                mov     [eax+50h], ecx
                retn
```

| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x00` | vftable = `off_62110CC0` | `mov [eax], offset off_62110CC0` |
| `+0x08` | 被槽 `+0x44` 的 `sub_620B07AD` 直接返回 | `mov eax,[eax+8]; retn 4` |
| `+0x10`/`+0x14`/`+0x18` | 三指针，析构经 `sub_6209E820` 释放 | `sub_620B0627`：`push [esi+10h]/[14h]/[18h]; call sub_6209E820` |
| **`+0x1C`** | **`m_pSub` — 内层 COM 子对象** | 本函数 `mov eax,[esi+1Ch]` |
| `+0x30` | **子对象的引用计数（不在本对象上）** | 补 1 的 `inc/dec [x+30h]` |
| `+0x60` | **本对象自己的引用计数** | `sub_620B76F4`：`cmp [esi+60h],1; lea edi,[eax-1]; mov [esi+60h],edi` |

> **★ 极易混淆**：`+0x30` 是**子对象**的计数，`+0x60` 是**本对象**的计数。
> 两个计数属不同对象，改错会导致提前析构或泄漏。

## `0x620B07B7` 补 3：`__stdcall` 而非 `__thiscall`

```asm
retn    8          ; ★ 2 个参数出栈
```
`this` 走**栈**（`arg_0 = [esp+4]`），`ecx` 未被用作 this。
**整个 `off_62110CC0` 族都是 `__stdcall`** —— 这是 COM 接口的标志（COM 方法一律 `__stdcall`）。

## `0x620B07B7` 补 4：同族转发器对照（说明本槽为何特殊）

| 函数 | 虚表槽 | 转发到子对象虚槽 | 形态 |
|---|---|---|---|
| `sub_620B079D` | `+0x40` | `[ecx+0x5C]` | 纯转发，无出参 |
| `sub_620B07D4` | `+0x4C` | `[ecx+0x10]` | 纯转发，无出参 |
| `sub_620B07E4` | `+0x50` | `[ecx+0x14]` | 纯转发，无出参 |
| **`sub_620B07B7`** | **`+0x48`** | **`[ecx+4]`（AddRef）** | **AddRef + 出参写出** |

**本槽是族里唯一「AddRef 并把子对象地址写出参」的**（COM getter 标准形态）。
主档把它归入「纯转发器」不够准确 —— 它**有引用计数副作用**。

## ★ 移植要点

```rust
// ❌ 错：只返回引用，不增计数 → 调用方持有裸引用可能悬垂
fn get_inner(&self) -> &dyn Inner { &*self.sub }

// ✅ 对：clone 即 AddRef
fn get_inner(&self) -> Arc<dyn Inner> { Arc::clone(&self.sub) }
```
**COM getter 返回接口指针时必须 AddRef**，否则调用方拿到裸指针后本对象销毁即悬垂。

## 需要主程跟进

1. **`off_62110CC0` 是 29 槽虚表**（`+0x00`~`+0x70`）；`off_62110D38` 是**结构同构的相邻 29 槽虚表**，
   疑似同一 COM 接口的第二个实现，建议合并建档。
2. **`+0x30`（子对象计数）vs `+0x60`（本对象计数）** 的区分建议入台账 —— 这是 COM 聚合的常见混淆点。
