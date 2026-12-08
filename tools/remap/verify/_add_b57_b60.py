from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B57：★★★ 句柄编码修正 —— EXE 是 `(世代<<12)|索引`，Iks3DGrp 是 `<<16`

### 事件

子代理 wa3 报告：
> **★ 句柄编码是 `(世代 << 12) | 索引`，不是 `<<16`**（`0x0042D990`/`0x0042DF50`）。
> 你早期记账的 Iks3DGrp 是 `<<16` —— **同一引擎两套位宽，Rust 侧不能共用 `Handle` 类型**

### 我实测核实（读汇编，不采信报告）

**`0x42D990`（wa3 指出的位置）：**
```asm
0x0042D9A6: and      eax, 0xfff      ; ← 索引 12 位
0x0042D9B3: shl      eax, 2
0x0042D9B6: and      edx, 0xfffff    ; ← 世代/版本 20 位
```

**`0x43B770`（wa5 实证过的位置）：**
```asm
0x0043B786: and      ecx, 0xfff
0x0043B78C: shl      ecx, 2
0x0043B78F: and      edx, 0xfffff
```

**两处完全一致：索引 12 位 + 版本 20 位。**

### 结论

| 描述者 | 表述 | 是否正确 |
|---|---|---|
| wa3 本轮 | `(世代 << 12) \\| 索引` | ✅ 正确 |
| wa5（B32） | `& 0xFFF` + `& 0xFFFFF` | ✅ 正确（同一件事） |
| **台账 B32 我引用时写的 `<<16`** | — | ❌ **我写错了** |

**B32 记录的「索引 12 位 / 版本 20 位」本身是对的，
但我在别处引用时把它简写成 `(版本 << 16) \\| 索引`，那与 12 位索引矛盾。**

### ★ 真正存在两套位宽（这个结论是对的）

| 模块 | 编码 | 证据 |
|---|---|---|
| **EXE** | `(世代/版本 << 12) \\| 索引`，索引 12 位、版本 20 位，表在 `[+0x1F4]` | `0x42D990` / `0x43B770` / `0x43BEF0` / `0x43DCD0` 等 9 处 |
| **Iks3DGrp** | `index:u16 \\| generation:u16`（即 `<<16`） | `0x100097B0` `CMObjMgr::GetMObjPtr` |

**→ Rust 侧不能共用 `Handle` 类型。这条结论成立，只是 EXE 的位宽不是我之前写的 16。**

### ★ 教训

**「同一个概念在不同模块有不同实现」是这项目的常态**（内存池 5 套、
句柄 2 套、容器 3 种、树 2 种）。**任何跨模块复用都必须是逐项验证过的，不能假设。**

---

## 补充记录 B58：★★★ 「半建档批次」死锁 —— 80 个函数永远不会被派发

### 症状（wa2 实测）

```
python pick_batch.py --module Iks2DGrp --n 2
  ★ 该模块已无剩余可做的批次
但 status 仍显示：Iks2DGrp 剩 45、IksBase 剩 35
```

### 两个根因

**根因 1：`if eas & done: continue`**

批次里只要有 1 个 EA 已建档，**整批 40 个就跳过**。

| 批次 | key | 总数 | 已覆盖 | 未建档业务 EA |
|---|---|---:|---:|---:|
| B014 | `df8125eec51a` | 37 | **0** | **37** |
| B025 | `3c4f5adba57f` | 40 | 3 | 37 |
| B001 | `46afe9cf1930` | 20 | 1 | 19 |
| B005 | `c1553b9e61c4` | 40 | 32 | 8 |

**根因 2：`if b["content_key"] in done_keys: continue`**

**content_key 有任何产出文件就跳整批**，哪怕这批判 24 个 EA 还没建档。

wa2 特别指出：
> `df8125eec51a`（37 个）**covered=0** —— 它一份文件都没有，却被判定「已动过」。
> 它内容与 `eecc78c955b6` 有 EA 交集，被连带跳过。**这一批是真漏掉的。**

### 修复

1. `if eas & done: continue` → `new_eas = eas - done`（第一轮已修）
2. **删除 `content_key in done_keys` 整批跳过**（本轮修复，这个才是真死锁）

**正确的跳过条件只有一个：这批已经没有未建档业务 EA 了。**

### ★ 遗留：`documented_ea()` 扫全文的副作用

`df8125eec51a` 的 37 个 EA「covered=0 但被判定已建档」，原因是
`documented_ea()` 现在会扫**全文任意位置的 8 位十六进制地址**
（为修「表格写 EA 收不到」的 bug，见 B24）。

**那个改动解决了「漏收」，但引入了「多收」**：
文档正文里顺带提到的地址（比如「本函数调用 `0x620912A0`」）也会被算作已建档。

**这个方向的误判是安全的**（宁可多认为已做，也不要重复劳动），
但会造成少量 EA 永远不被单独建档。

**权衡后保留现状**：重复劳动的代价（浪费算力、多份冲突文档）大于
少量漏建档的代价（那些 EA 至少在被引用它的文档里出现过）。

### ★ 三个工具 bug 的累计影响

| # | bug | 发现者 | 影响 |
|---|---|---|---|
| 1 | `documented_ea` 只认标题 | wa2/wa1 | 重复派发，已建档 EA 从 2568 → 4155 |
| 2 | `eas & done` 整批跳过 | wa8 | IksSnd/IksApp 永远显示无批次 |
| 3 | **`content_key in done_keys` 整批跳过** | **wa2** | **80 个函数永远不会被派发** |

**这三个 bug 都是「过滤条件太粗」。教训：过滤条件的粒度必须与工作单元粒度一致。**
批次是 40 个 EA 的工作单元，但过滤按「任意 1 个」或「任意产出」判断 —— 粒度错了。

---

## 补充记录 B59：★ 从 PE 头直接读数据段（绕过 asm 无数据的限制）

### 问题

**EXE 的 asm 只含代码段，不含 `.rdata`/`.data`。**

我实测确认：EXE asm 里 `.rdata` 出现 **0 次**、`dd offset` 出现 **0 次**、`vftable` 出现 **0 次**。

**所以「`dword_4D44D8[0..5]` 的 6 个增量值是多少」这类问题，从 asm 里读不到。**

### 解法（wa3 提出，已验证）

直接用 `pefile` 解析 PE 头读 `.rdata`/`.data`：

```python
import pefile
pe = pefile.PE(r"D:\ga\GA_chs.exe")
def read(va, n=48):
    rva = va - pe.OPTIONAL_HEADER.ImageBase
    for s in pe.sections:
        if s.VirtualAddress <= rva < s.VirtualAddress + s.Misc_VirtualSize:
            off = rva - s.VirtualAddress
            return s.get_data()[off:off+n]
```

**wa3 用它解出了：**
- `dword_4EC040/44/48` = 全 `0.0`（零向量）
- `"YES"` / `"ON"` / `"AND"` 是**大写**常量（用 `lstrcmpA` 区分大小写比对）

**★ 这个技巧对所有模块都适用**，不只是 EXE。

### `"AND"` 的语义

> `"AND"` 也返回 `true`，说明这是「**关键字存在即为真**」语义，不是严格布尔。

**伪 C 里的 `aYes`/`aOn` 符号名有误导性** —— 它们是 IDA 根据字符串内容自动命名的，
实际比较是**区分大小写**的（`lstrcmpA`），**小写 `"yes"` 不会被识别**。

---

## 补充记录 B60：★★ `std::string` 的 VC6 实现（wa3）

### 布局与机制

```
布局     : +0x04 = _Ptr, +0x08 = _Len, +0x0C = _Res
引用计数 : [_Ptr - 1]，1 字节，0xFF = 不可共享标记
分配公式 : malloc((reserve | 0x1F) + 2)     ← 0x1F = 31 = SSO 阈值
内容偏移 : 从 [_Ptr + 1] 开始（前 1 字节给引用计数）
异常     : std::_Xlen()，上界 0xFFFFFFFD
```

### ★★★ 关键陷阱：`std::string` 与 `std::vector` 偏移相同但语义完全不同

| 类型 | `+0x04` | `+0x08` | `+0x0C` |
|---|---|---|---|
| `std::vector` | `_Myfirst`（指针） | `_Mylast`（指针） | `_Myend`（指针） |
| **`std::string`** | **`_Ptr`（指针）** | **`_Len`（长度）** | **`_Res`（容量）** |

**「移植时绝不能共用结构体。」**

### 三种容器实例（累计确认）

| 容器 | 元素大小 | 判据 | 出处 |
|---|---:|---|---|
| `vector<pair>` | **8 字节** | `sar 3` | wa3 `ck-caa2a3fb63fc` |
| `vector<void*>` | **4 字节** | `sar 2` | wa1 `ck-484ff1358a4c` + wa3 `0x0040B1C0` |
| 裸数组池 | **60 字节** | `i += 60` | wa3 `0x0040B640` |

**`0x0040B680` 的 `>> 3` + 空指针特判是「STL 判据」的第三次独立命中。**

### ★ 容器判据的最终形态（wa3 提出）

```python
'three_ptr':    r'sar\\s+[a-z]+,?\\s*3' + r'\\[[a-z]+\\+0Ch\\]'
'null_check':   r'mov [a-z]+,\\[[a-z]+\\+4\\]' / 'test' / 'jz' 三连
'malloc_elems': r'lea\\s+[a-z]+,\\s*ds:0\\[[a-z]+\\*8\\]'
```
**命中 ≥2 → `crt_stl_vector`**
"""

if "补充记录 B57" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B57-B60")
else:
    print("已存在")
