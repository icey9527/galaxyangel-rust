from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 结论 B81：★★★ 句柄位宽的最终裁定 —— 两个模块确实是不同格式，**15 处实证**

### 争议过程（三次反复，值得完整记录）

| 阶段 | 主张 | 依据 |
|---|---|---|
| B32（wa5） | EXE 是 `& 0xFFF` + `& 0xFFFFF` | `0x43B770` 等 9 处 |
| B57（wa3 指出我写错） | 改正为「索引 12 位 + 世代 20 位」，**但我在别处引成 `<<16`** | `0x42D990`/`0x43B770` |
| B71（wa2） | 第 3 次确认 12/20 | `e61a96c9929f` 鼠标处理 |
| **B81（wa6，本结论）** | **Iks3DGrp 是 16/16，与 EXE 不同** | `?CopyMObj@CMObjMgr` 等 13 处 |

### 我逐条读汇编裁定：**两边都对，是两个模块的不同格式**

**Iks3DGrp（wa6）—— 我实测确认**
```asm
and     eax, 0FFFFh        ; ★ 索引 = 低 16 位
shr     edx, 10h           ; ★ key  = 高 16 位
mov     edi, [edi+14h]     ; key 数组（CSparseArray +0x14）
cmp     [edi+eax*4], edx   ; key 逐项比对
```
**13 个函数逐字相同，`16/16` 无疑。**

**EXE（wa3/wa5/wa2 三方）—— 已多次确认**
```asm
and      eax, 0xfff        ; ★ 索引 = 低 12 位
shl      eax, 2
and      edx, 0xfffff      ; ★ 世代 = 20 位
```
**总计 15 处独立实证（EXE 5 处 + Iks3DGrp 13 个函数共用同一序言）。**

### 最终结论

| 模块 | 索引位宽 | 世代位宽 | 编码 | 实证数 |
|---|---:|---:|---|---:|
| **GA_chs.exe** | **12** | **20** | `(gen & 0xFFFFF) << 12 \\| (idx & 0xFFF)` | 5+ |
| **Iks3DGrp.dll** | **16** | **16** | `(key << 16) \\| index` | 13 |

**→ Rust 侧必须定义两个独立类型，不能共用 `Handle<T>`。**

### ★ wa6 提的一个可能性我否定了

> 建议以本批为准修订 `Handle<T>` 通用描述，并把 EXE 侧 `0x48B280` 的
> `0xFFF`/`0xFFFFF` 标为待复核 —— **那两个掩码可能根本不是在拆同一个句柄**。

**否定了。理由：EXE 的 `0xfff`/`0xfffff` 组合在 5 处独立出现
（`0x42D990`、`0x43B770`、`0x48B280`、`e61a96c9929f` 等），
且都伴随 `shl eax,2` + 表基址 `[+0x1F4]`/`[+0x1F0]` —— 模式完全一致，不可能是巧合。**

**正确结论是「两个模块格式不同」，不是「EXE 那两个掩码有问题」。**

### ★★★ 这是第几次「同一概念不同实现」？

| 概念 | 有几种实现 |
|---|---|
| **内存池** | **6 套**（1/3/4/6/10/11+1 档） |
| **句柄编码** | **2 套**（EXE 12/20、Iks3DGrp 16/16） |
| **容器布局** | **3+ 种**（`+0x04/08/0C`、`+0x44/48/4C`、`+0x08/0C/10`） |
| **树结构** | **2 种**（`std::_Tree` 三指针、侵入式 `+0xC8/0xCC`） |
| **像素字节序** | **2 种**（GA_chs 输出 RGBA、Iks3DGrp 输出 BGRA） |
| **所有格栅** | **2 种**（`SetCapture` 返回值语义、`ReleaseCapture`） |

**→ 这是本项目的核心特征：同一个引擎，六个二进制，每个都有独立演化。
任何「通用抽象」都必须先经过逐模块验证。**

---

## 结论 B82：★★ `CSparseArray` —— 双平行数组 + 代际 key

### wa6 解出的完整布局

```
+0x04  ptrs begin
+0x08  ptrs end
+0x14  keys 基址
```

**`ptrs[i]` 存对象指针，`keys[i]` 存代际 key。**

**删除时：`ptrs[i]` 置空、`keys[i]` 递增 → 旧句柄自动失效。**

> **双平行数组 + 代际 key，是经典的防止悬垂句柄的稀疏数组。**

### ★ 第二份实例证实 16/16 是全模块约定

wa6 在 `0x100033F0`/`0x10003450` 找到同一模式的另一份实现，
**区别只在基址偏移**：

| | `CMObjMgr` 版 | 另一版 |
|---|---|---|
| 容器基址 | `this + 0x10` | **`this` 本身** |
| `ptrs begin` | `+0x04` | **`+0x08`** |
| `ptrs end` | `+0x08` | **`+0x0C`** |
| **索引掩码** | **`0xFFFF`** | **`0xFFFF`（完全相同）** |

> **同一个 `CSparseArray` 模板被内嵌在两个不同偏移，句柄 ABI 完全一致
> —— 16/16 是全模块通用约定。**

### 它推广了台账 B54 的结论

**B54 记的是「世代回绕必须跳过 0」（`0x10009E20` 的 `cmp 0FFFFh / 否则置 1`）。**

**现在完整机制清楚了：**
```
CSparseArray {
    ptrs: Vec<*mut T>,        // +0x04 begin, +0x08 end
    keys: Vec<u16>,           // +0x14
}
// 查找：if keys[idx] == handle.hi { Some(ptrs[idx]) } else { None }
// 删除：ptrs[idx] = null; keys[idx] = keys[idx].wrapping_add(1).max(1);  // ★ 跳过 0
```

**`key` 递增跳过 0 是因为 0 是「空槽」哨兵 —— 与 B54 完全一致。**

### 5 个内联访问器确定的类布局

**`CMObjMgr`：**
| 偏移 | 类型 | 函数 |
|---|---|---|
| `+0x00` | `IDirect3DDevice8*` | `GetDevice`（**3 B**，纯 `mov eax,[ecx]; retn`） |
| `+0x04` | `CDCMgr*` | `GetDCMgr` |
| `+0x08` | `CMTexMgr*` | `GetTexMgr` |
| `+0x10` | `CSparseArray` 内嵌 | 13 处 `mov esi,[ecx+10h]` |

**`CMScene`：**
| 偏移 | 类型 | 函数 |
|---|---|---|
| `+0x0C` | `CMObjMgr`（内嵌，返回**引用** `AAV`） | `GetObjMgr` |
| `+0x14` | `XMath::Matrix*`（投影） | `GetProjection`（**8 个调用者**） |
| `+0x20` / `+0x24` | `float` 近/远裁剪 | `GetNearClip`/`GetFarClip`（`QBE` = public 虚） |

**★ `GetDevice` 只有 3 字节（`mov eax,[ecx]; retn`）——**
**这类「纯访问器」是最可靠的布局证据，因为函数体就是字段偏移本身。**

### `tagModel` 的确定字段

```asm
mov     al, [edx+0A2h]        ; ★ tagModel+0xA2
not     al
and     eax, 1
```

> **`IsShow(handle) = !(*(BYTE*)(model + 0xA2)) & 1`**
> —— `+0xA2` 是「已隐藏」字节标志。**这是 `tagModel` 的确定字段（不是猜测）。**

### ★ 三条跨模块链路闭合（wa6）

| EXE 侧调用点 | Iks3DGrp 侧函数 |
|---|---|
| `0x453A40` 变身参数备份取半径 | `GetBoundarySphere` = `0x10008D70` |
| `0x4D5858` `CEffect::Create` | `CopyMObj` = `0x10008770` |
| `0x454F50` 特效取世界矩阵 | `GetWorldMatrix` = `0x10008F00` |

**`CopyMObj` 的唯一调用者是 `0x10016D90`，asm 注释直接写着
`; CODE XREF: CEffect::Create(ulong)+F8` —— EXE 侧特效创建会跨模块调用它。**

**→ 这是 `CROSS_DLL_BRIDGE` 的又一条实证：EXE 与 Iks3DGrp 在特效系统上是连通的。**

### ★ Iks3DGrp 取证方法的一个重要发现

**wa6 解决了「Iks3DGrp 没有伪 C 怎么取证」这个问题：**

> `proc near` 行**不带地址**，无法按 EA 定位。我改用了 `master.json` 的 `old_name`
> 与 asm 末尾的 `proc near` 符号名对接。
> **这里有个巨大优势：`old_name` 是完整 C++ 修饰名**
> （`?CopyMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@V2@@Z`），**不需要猜测语义**。
> 25/25 全部命中，0 不可见。

**→ 这印证并细化了台账 B52 的结论：Iks3DGrp 的具名函数必须按符号名匹配，
而且具名函数比匿名函数更好取证（名字里就有类型信息）。**
"""

if "结论 B81" not in t:
    p.write_text(t.rstrip() + ADD, encoding="utf-8")
    print("已追加 B81/B82")
else:
    print("已存在")
