from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B35：★★ `dwSize=48` 是「调用方约定尺寸」，不是结构体实际尺寸

### 三个互相矛盾的数字（悬了三批）

| 出处 | 数字 |
|---|---|
| 构造函数 `memset(this, 0, 0x30u)` | `0x30` = 48 B |
| 构造函数尾部 `*this = 48` | `48` |
| 赋值 `operator=` 的 `qmemcpy` | **`0x50` / `0x54`** |

wa8 从汇编 `rep movsd` 的计数器定量：

```
tagAppCreateState       mov ecx, 14h  → 20×4 = 0x50 = 80 B
tagD3DAppCreateState    mov ecx, 15h  → 21×4 = 0x54 = 84 B   （= 前者 + 1 DWORD）
```

### 结论

> **`dwSize=48` 与 `memset(0x30)` 是「调用方约定尺寸」，不是结构体实际尺寸。**
> 原版故意采用「只填前 48 B、由构造器补齐尾部」的**向后兼容设计**：
> `dwSize` 表示库版本，老调用方只填 48 字节也能正常工作。

### ★ Rust 移植硬约束

**不要把 `dwSize` 改成 80。** 保留 48 才能维持版本协商语义。

`operator=` 因为使用内联 `rep movsd`、**没有函数调用**，
可以安全映射成 Rust 的 `Copy`。

### ★ 这个案例的价值

**「三个数字互相矛盾」不一定是有人记错了，可能是原版设计如此。**
正确的做法不是选一个数字，而是**搞清每个数字各自的语义域**：
- `0x30` = 构造函数初始化范围
- `48` = 结构体 `dwSize` 字段值（版本号）
- `0x50`/`0x54` = 实际结构体尺寸

---

## 补充记录 B36：`CDS+0x04` 语义由读写两侧正面确认

### 之前只有写入侧证据

前几批 wa8 判定「`CDS+4` 存的是 `0x510A10xx` 错误码，不是设备句柄」，
但只有写入侧证据。

本批拿到 `SetLastError`/`GetLastError` 两个函数，**读写两侧正面确认**：

```c
void CDS::SetLastError(CDS *this, int a2) { *((_DWORD*)this + 1) = a2; }
unsigned int CDS::GetLastError(CDS *this) { return *((_DWORD*)this + 1); }
```

**`CDS+0x04` 是纯自有错误码槽位，语义 = 最近一次操作的错误码，
既不是句柄，也不是 Win32 `GetLastError()`。**

并且与 `CMusic::GetLastError`（同样 `return this[1]`）结构相同，
**第三次确认 `CMusic ≡ CDS`**。

### ★ 这是一个「隐式状态」，Rust 侧必须保留

> 这是个「错误码随最后一次调用覆盖」的**隐式状态**，**线程不安全**，
> 也不随对象复制。如果 `GA_chs.exe` 只查 `GetLastError()` 而不看返回值，
> Rust 侧就必须保留这个槽位，并保证每个方法都写它。

**这是反 Rust 惯用法的设计**（Rust 习惯用 `Result<T, E>` 返回错误），
但为了 1:1 行为一致必须保留。

### 顺带确证的结构尺寸

| 项 | 尺寸 | 依据 |
|---|---|---|
| **wave 对象** | **`0x134` = 308 B** | `asm:1751`/`5379` 两处 `push 134h` 交叉确认 |
| 池档位 | 第 3 档 | `0x134 < 0x200`，与 `ck-e42d550ebed6` 的档位结论一致 |
| **`CMem`** | **20 B** | 由 `+0x9C` 与 `+0xB0` 间隔 `0x14` 推出 |

wave 内部：`+0x40/44/48` 是 8 B 元素向量三指针（`+0x44 − +0x48` 差 `0x10` = 2 项），
`+0x4C` 起是含 2×`CMem` 的内嵌子对象。

### ★ wa8 的自我警示（印证结论 B17）

> `0x62041030` **不是**构造/析构对的一半。它旁边的 `0x62041090` 是
> **WAV 文件加载器（RIFF/MMIO 解析）**（`mmioOpenA`/`mmioDescend`/`mmioRead`/
> `mmioAscend`/`mmioSeek`/`mmioClose`），只是地址紧邻。
> **按地址相邻推断「构造/析构对」会判错。**

**这正好印证结论 B17 的教训：「地址邻近推测」是最低级别的判据，不要用。**
这是该判据的一个具体反例，很有价值。
"""

if "补充记录 B35" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B35/B36")
else:
    print("已存在")
