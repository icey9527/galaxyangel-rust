# ck-8ec0181c140f · IksApp · CRT `__sbh` 堆区新建 + 块分配 (content_key=8ec0181c140f)

- 批次 ID: B113（会漂移，以 content_key 为准）
- content_key: **8ec0181c140f**
- 模块: IksApp
- 功能域: 队列标签 `memory`（**标签正确，但这批是纯库代码**）
- 处理函数数: **2**
- 已确认: 2 / 存疑: 0
- 完成时间: 2026-12-08T14:12:00+09:00
- 执行者: wa8

---

## ★★ 结论先说：这两个**都是 VC6 静态 CRT 的 `__sbh_*`，应剔除**

| EA | 大小 | 身份 |
|---|---:|---|
| `0x620ECB26` | 324 B | **`__sbh_alloc_new_region`** |
| `0x620ECE1E` | 520 B | **`__sbh_alloc_block`** |

**铁证链（三重）**：

1. **FLIRT 已认出同一家族的其余成员**（`asm:16985-17392`），全部 `COLLAPSED FUNCTION`：
   ```
   16985  ___sbh_heap_init
   16986  ___sbh_find_block
   17325  ___sbh_alloc_block        ← ★ 与本批 0x620ECE1E 同名同功能！
   17326  ___sbh_alloc_new_region   ← ★ 与本批 0x620ECB26 同名同功能！
   17327  ___sbh_alloc_new_group
   17328  ___sbh_resize_block
   17392  ___sbh_heap_check
   ```
   → **`__sbh_alloc_block` 与 `__sbh_alloc_new_region` 已经在 FLIRT 里被命名过**。本批这两个是**同一份 CRT 源码的另外两个编译实例**（或 IDA 因边界切分未合并）。**这是最强证据：同模块内同名函数已存在。**

2. **机器码级常量全部是 `__sbh` 专有魔数**（见下逐条）。

3. **调用者全是 CRT 内部**：`0x620ECE1E` 的 `CODE XREF` 是 `sub_620E96D5+A7↑p`，而 `sub_620E96D5` 紧邻 `__nh_malloc`（`asm:15644` `COLLAPSED FUNCTION __nh_malloc`，`asm:15650` `sub_620E96D5 proc near ; CODE XREF: __nh_malloc+B↑p`）→ **`__nh_malloc` → `sub_620E96D5` → `sub_620ECE1E` 是 CRT 的 malloc 内部分支**。

---

## 函数明细

### `0x620ECB26` — `__sbh_alloc_new_region`（324 B）

- **大小**: 324 B（`620ECB26..620ECC6A`）｜ **证据**: `[ASM-VERIFIED]`（伪 C 全文 + `asm:17421-17530`）
- **摘要**:
```c
int *sub_620ECB26()
{
    if (dword_620FB7A0 == -1)  v0 = &off_620FB790;         // ★ 静态小堆（无自定义 hHeap）
    else { v0 = HeapAlloc(hHeap, 0, 0x2020); if (!v0) return 0; }  // ★ 0x2020 = 8224 B

    v1 = VirtualAlloc(0, 0x400000, MEM_RESERVE(0x2000), PAGE_READWRITE(4));   // ★ 4 MB 保留
    if (!v1) { ...HeapFree...; return 0; }
    if (!VirtualAlloc(v1, 0x10000, MEM_COMMIT(0x1000), PAGE_READWRITE(4)) )   // ★ 64 KB 提交
        { VirtualFree(v2, 0, MEM_RELEASE(0x8000)); ...; return 0; }

    // ★ 把新区挂进 off_620FB790 双向循环链表
    if (v0 == &off_620FB790) { if (!off_620FB790) off_620FB790 = &off_620FB790;
                               if (!lpMem) lpMem = &off_620FB790; }
    else { *v0 = &off_620FB790; v0[1] = lpMem; lpMem = v0; *(DWORD*)v0[1] = v0; }

    v0[5]  = v2 + 0x100000;      // ★ region 末端 = 基址 + 1 MB
    v0[3]  = v0 + 38;            // ★ 组表指针 (v0+0x98)
    v0[4]  = v2;                 // ★ region 基址
    v0[2]  = v0 + 6;             // ★

    v4 = 0;                       // ★ 初始化 1024 个 8 B 描述子
    do { v5 = (v4++ >= 16) ? -1 : 240;  *v3 = v5;  v3[1] = 241;  v3 += 2; } while (v4 < 1024);

    memset(v2, 0, 0x10000);       // ★ 清 64 KB
    while ((uint)v2 < v0[4] + 0x10000) {     // ★ 遍历已提交的 16 个页
        *((BYTE*)v2 + 248) = -1;             // ★ +0xF8 = 255
        *v2 = v2 + 2;                        // ★ 每页首个描述子指向自己
        v2[1] = 240;
        v2 += 1024;                          // ★ 页步长 1024 DWORD = 4 KB
    }
    return v0;
}
```

**★ 全部是 `__sbh` 专有结构常量**：
| 常量 | 含义 | 依据 |
|---|---|---|
| `0x2020` = **8224** | region 头大小（`0x20` 头 + `1024×8` 描述子 = `32+8192`） | `1024×8 = 8192 = 0x2000`，`+0x20` 头 |
| `0x400000` = **4 MB** | 一次 `VirtualAlloc` 保留量 | `__sbh` 标准 region 大小 |
| `0x10000` = **64 KB** | 首次 `MEM_COMMIT` 量（16 页 × 4 KB） | 十进制 16 对应 `v4 >= 16` |
| **`240` / `-1`** | `__sbh` 的**块边界魔数**（`0xF0` = 空块标记 / `0xFF` = 已用） | `v5 = v4>=16 ? -1 : 240` |
| **`241`** | `__sbh` 的**已分配标记**（`0xF1`） | `v3[1] = 241` 全篇固定 |
| **`1024`** | 每页描述子数（4 KB / 4 B 粒度） | 循环上限 |
| **`1024` DWORD 步长** | = 4096 B = 1 页 | `v2 += 1024` |

→ **`240`/`241` 这对魔数在上几批反复出现**（`ck-f01cb20dce4a` 批的 `0x620ECDD9`：`*v3 += byte; v3[1] = 241`；`0x620ED14A`：`*a3 = a4; *v5 += 差值; v5[1] = 241`）。**`240`(0xF0) 与 `241`(0xF1) 是 `__sbh` 判定"块边界/已分配"的核心标记。**

- **置信度**: high

### `0x620ECE1E` — `__sbh_alloc_block`（520 B）

- **大小**: 520 B（`620ECE1E..620ED026`）｜ **证据**: `[ASM-VERIFIED]`（伪 C 全文 520 B 已读）
- **摘要**（三段式，标准 `__sbh_alloc_block`）：

**第一段：遍历所有 region，找满足尺寸的页**
```c
v1 = off_620FD7B0;                          // ★ region 链表游标
do {
    v2 = v1[4];                             // region 基址
    if (v2 != -1) {
        v3 = v1[2];                         // ★ 当前组描述子游标
        v4 = v2 + 4096 * ((v3 - v1 - 24) >> 3);   // ★ 页地址 = 基址 + 页号*4096
        if (v3 < v1 + 8216) {                // ★ 8216 = 0x2018 = 32 + 255*8 + ... 组表末端
            while (1) {
                if (*v3 >= a1 && v3[1] > a1) {        // ★ 首个描述子空余 >= 尺寸
                    result = sub_620ED026(v4, *v3, a1);   // ★ 实际切块
                    if (result) { off_620FD7B0 = v1; *v3 -= v5; v1[2] = v3; return result; }
                    v1[2][1] = a1;
                }
                v3 += 8; v4 += 4096;
                if (v3 >= v1 + 8216) goto LABEL_11;
            }
        }
    LABEL_11:
        // ★ 反向再扫一遍 [v1+24, v1[2]) 区间（双向扫描，提高命中）
        ...
    }
    v1 = *v1;
} while (v1 != off_620FD7B0);
```

**第二段：没有合适 region → 找有空闲组的 region**
```c
v7 = &off_620FB790;
while (v7[4] == -1 || !v7[3]) {             // ★ 无 region 数据 或 无空闲组
    v7 = *v7;
    if (v7 == &off_620FB790) {
        v15 = sub_620ECB26();                // ★ 调本批另一个函数新建 region
        if (v15) {
            v16 = v15[4];
            *(BYTE*)(v16 + 8) = v5;
            off_620FD7B0 = v15;
            *v16 = v16 + v5 + 8;  v16[1] = 240 - v5;
            v15[6] -= v5;
            return (v16 + 256);              // ★ 返回 基址 + 0x100（跳过 header）
        }
        return 0;
    }
}
```

**第三段：提交新页（`VirtualAlloc` 增量提交）**
```c
v8 = v7[3];                                  // 空闲组
for (; *v9 == -1; ++v20) { if (v20 >= 16) break; v9 += 2; }   // ★ 最多 16 个连续空描述子
if (VirtualAlloc(i, v20 << 12, MEM_COMMIT(0x1000), PAGE_READWRITE(4)) != i) return 0;
// ★ v20 << 12 = 页数 × 4096
...
*((BYTE*)v12 + 244) = -1;  *(v12-1) = v12+1;  *v12 = 240;  *v11 = 240;  v11[1] = 241;
...
*v8 -= a1;  i[1] -= a1;  *i = (char*)i + a1 + 8;
return i + 64;                                // ★ 返回 基址 + 0x100
```

**★ 关键常量**：
| 常量 | 含义 |
|---|---|
| **`4096` / `<<12` / `<< 12`** | 页大小 4 KB |
| **`8216` = `0x2018`** | 组表末端（`+24` 起 1024 个 8 B 描述子） |
| **`240`/`241`** | 同上，`__sbh` 块标记 |
| **`256` / `+0x100`** | 返回给调用方的用户区起点（跳过 region 头 256 B） |
| **`16`** | 单次最多提交 16 页 = 64 KB |

- **置信度**: high

---

## 批次小结

- **已确认 2 / 存疑 0**
- **本批是纯业务吗**：**完全不是。本批是 100% 纯库代码（0 业务 / 2 库）。**
- **需剔除 EA 清单（2 个）**：
  ```
  VC6 CRT __sbh 堆: 0x620ECB26 (= __sbh_alloc_new_region)
                   0x620ECE1E (= __sbh_alloc_block)
  ```
- **★★ 为什么这两个能通过现有规则**（供你「库代码精修」参考，不必现在改）：
  1. **它们没有 MSVC 装饰名**（IDA 未识别，名字是 `sub_xxx`），所以规则 0（有装饰名 → 不判 CRT）**不适用**，本应被 CRT 规则抓住。
  2. **但它们"被业务函数调用"吗？不是** —— 调用链是 `__nh_malloc` → `sub_620E96D5` → `sub_620ECE1E`，**全是 CRT 内部**。所以你那条「被业务调用 → 不是 CRT」的**否决条件不该放行它们**。
  3. **推测真正的放行原因**：`_crt_second_pass` 规则 A 大概要求「调用了明确的 CRT API 或位于 CRT 区段」。`0x620ECB26`/`0x620ECE1E` **只调 `HeapAlloc`/`VirtualAlloc`/`memset`/`sub_xxx`**，其中 `HeapAlloc`/`VirtualAlloc` 是 `kernel32` **不是 CRT**，`memset` 可能被判为一般函数 → **规则 A 认为"没有 CRT 特征"而放行**。
  4. **★ 建议（精修时用）**：加一条判据 —— **「函数体内出现 `240`/`241` 这对魔数，且伴随 `VirtualAlloc`/`HeapAlloc` → 判 `__sbh` 库」**。这对魔数极其独特（`0xF0`/`0xF1` 作为 DWORD 常量比较），误伤概率几乎为零，且能一次性抓住 `__sbh` 全族（我已在前两批见到至少 4 处：`0x620ECDD9`、`0x620ED14A`、`0x620ECB26`、`0x620ECE1E`）。
- **★ 与 IksApp 自研池的区分（重要，避免混淆）**：
  | | IksApp 自研池 | CRT `__sbh` |
  |---|---|---|
  | 入口 | `0x620E8C20` `IksAlloc` | `_malloc` / `__nh_malloc` |
  | 块大小 | 固定 32 B | 多档分页（16/32/...） |
  | 魔数 | 无（用 `+0x1C` next 串链） | **`240`/`241`** |
  | 区段 | `0x620E8B60-0x620E8D40` | `0x620ECB26-0x620ED026` |
  | 内存来源 | `malloc(0x2000)` 一次 | `VirtualAlloc` 4 MB 保留 + 64 KB 提交 |
  → **两者在同一个 DLL 内共存，本批的 `sub_620ECB26` 是被 `IksAlloc` 落空后的 `malloc` 间接调用到的**（`IksAlloc` → `_malloc` → `__nh_malloc` → `__sbh_alloc_block`）。**移植时只需实现 IksApp 自研池，`__sbh` 完全忽略。**
- **需要主程跟进**：
  1. 按上述清单剔除 2 个。
  2. 采纳「`240`/`241` + `VirtualAlloc`/`HeapAlloc` → `__sbh`」判据，可一次清掉 `__sbh` 全族（**累计待剔除数从 50 增至 52**）。
  3. **IksApp 自研池与 `__sbh` 的共存关系**已澄清，Rust 侧只复刻前者。
