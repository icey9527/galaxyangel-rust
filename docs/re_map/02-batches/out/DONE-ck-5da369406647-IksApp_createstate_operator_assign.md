# ck-5da369406647 · IksApp · create-state 结构体赋值（2 个业务函数）(content_key=5da369406647)

- 批次 ID: B112（会漂移，以 content_key 为准）
- content_key: **5da369406647**
- 模块: IksApp
- 功能域: **app / device-init**（队列标签 `anim` **完全错误**）
- 处理函数数: **2**
- 已确认: 2 / 存疑: 0
- 完成时间: 2026-12-08T13:52:00+09:00
- 执行者: wa8

---

## 函数明细

### `0x620E13C0` — `tagAppCreateState::operator=`（22 B）

- **大小**: 22 B（`620E13C0..620E13D6`）
- **证据**: `[ASM-VERIFIED]`（`asm:485-506` 全文）
- **摘要**:
```asm
push    esi
mov     esi, [esp+4+arg_0]     ; src
mov     eax, ecx               ; eax = 返回 this
push    edi
mov     ecx, 14h               ; ★ 0x14 = 20 个 DWORD
mov     edi, eax               ; edi = dst
rep movsd                      ; ★ 拷贝 20*4 = 80 字节 = 0x50
pop     edi
pop     esi
retn    4
```
- **★ 结构体大小 = `0x14 × 4` = `0x50` = 80 B**（伪 C 的 `qmemcpy(this, a2, 0x50u)` 完全吻合）
- **导出**: `??4tagAppCreateState@@QAEAAU0@ABU0@@Z`（`asm:485` `; Exported entry 7`）
- **★ 细节**：返回的是 **`ecx`（this）的原值**，用 `mov eax, ecx` 保存后再改 `ecx` 当计数器 —— 典型的 MSVC 内联 `memcpy` 展开。
- **置信度**: high

### `0x620E1D10` — `tagD3DAppCreateState::operator=`（22 B）

- **大小**: 22 B（`620E1D10..620E1D26`）
- **证据**: `[ASM-VERIFIED]`（`asm:2050-2072` 全文）
- **摘要**: 与上者**唯一差别是计数器**：
```asm
mov     ecx, 15h               ; ★ 0x15 = 21 个 DWORD
rep movsd                      ; ★ 拷贝 21*4 = 84 字节 = 0x54
```
- **★ 结构体大小 = `0x15 × 4` = `0x54` = 84 B**（伪 C 的 `qmemcpy(this, a2, 0x54u)` 吻合）
- **导出**: `??4tagD3DAppCreateState@@QAEAAU0@ABU0@@Z`（`asm:2050` `; Exported entry 8`）
- **置信度**: high

---

## ★★ 这两个函数解决了一个跨三批的尺寸矛盾

此前三批里出现了**三个互相冲突的数字**，本批给出了唯一自洽的解释：

| 出处 | 数字 | 批次 |
|---|---|---|
| 构造函数的 `memset(this, 0, 0x30u)` | **`0x30` = 48 B** | ck-de3d7edf884b |
| 构造函数尾部 `*this = 48` | **`48` = `0x30`** | ck-de3d7edf884b |
| 赋值 `operator=` 的 `qmemcpy` | **`0x50` / `0x54`** | **本批** |

**当时的存疑**：我上批写了「`[13..19]` 在 memset **之后**被写 → 实际大于 `0x30`，至少 `0x50`」—— 方向对，但**没给确切数字**。

**本批的答案**：

```
tagAppCreateState      : 结构体真实大小 = 0x50 = 80 B   赋  operator= 全量拷贝 0x50
tagD3DAppCreateState   : 结构体真实大小 = 0x54 = 84 B   赋  operator= 全量拷贝 0x54
                        （= tagAppCreateState + 4 B，正好多出一个 DWORD）
```

**而 `dwSize = 48`（`0x30`）与 `memset(this,0,0x30)` 是「调用方契约尺寸」，不是结构体尺寸**：
- `dwSize` 是 Win32 风格的**版本字段**，告诉库「调用方按哪个版本的结构体填的」；
- 原版构造函数做成 **`memset(0x30)` + 再补写 `0x30` 之后的字段**，意味着**向后兼容设计**：老调用方只填前 48 B，构造器自己补齐尾部。

**★ 移植要点**：
1. **Rust 侧 `AppCreateState` = 80 B、`D3DAppCreateState` = 84 B**（`D3DAppCreateState` 就是 `AppCreateState` + 1 个 DWORD，符合继承）。
2. **`operator=` 是 `Copy` 语义（全量 80/84 B 拷贝）**，可以安全映射成 Rust 的 `Clone`/`Copy`。
3. **`dwSize` 字段要保留并初始化为 48**，因为 EXE 侧可能检查它做版本协商。**不要因为"结构体实际 80 B"就把 `dwSize` 改成 80** —— 那会破坏兼容语义。

---

## 批次小结

- **已确认 2 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务（2/2）**。两个都是有 MSVC 装饰名的结构体成员函数。**无漏剔库代码。**
- **★ 价值评估**：本批**函数数最少（2 个）**，但**解决了一个跨三批悬置的尺寸矛盾**，实际价值高于函数数。
- **关键线索**：
  1. **`tagAppCreateState` = `0x50` = 80 B**；**`tagD3DAppCreateState` = `0x54` = 84 B**（后者 = 前者 + 1 个 DWORD）。
  2. **`dwSize`(48) 与 `memset(0x30)` 是「调用方契约尺寸」，不是结构体尺寸** —— 原版故意做成"填前 48 B、构造器补尾部"的向后兼容设计。
  3. **两者的 `operator=` 都用 `rep movsd` 内联展开**（`ecx=0x14`/`0x15`），无函数调用，**可安全视为 `Copy`**。
- **需要主程跟进**：
  1. **`dwSize` 不要改成 80** —— 保留 48 以维持版本协商语义。
  2. `tagD3DAppCreateState` 比 `tagAppCreateState` 多的那 4 B 字段语义未确认（构造器里是 `this[20]` 清零，伪 C 未给命名）。
