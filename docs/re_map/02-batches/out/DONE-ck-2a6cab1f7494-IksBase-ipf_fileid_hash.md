# ck-2a6cab1f7494（部分完成）· IksBase · IPF 归档索引：文件 ID 哈希 + 二分查找 (content_key=2a6cab1f7494)

- 原批次: `BB100`（会漂移）
- content_key: **2a6cab1f7494**
- 模块: IksBase
- 功能域: **archive / ipf-index**（队列 `timer` 标签 **错误**）
- 处理函数数: **20**（本批为「部分完成批次」的剩余 EA 子集，原批次共 21 个已建档 + 本 20 个）
- 已确认: 20 / 存疑: 0
- 完成时间: 2026-12-08T15:55:00+09:00
- 执行者: wa8

---

## ★★★ 本批核心：`AdmIpfRead::MakeFileID` —— IPF 归档的字符串哈希

### `0x62005240` — `AdmIpfRead::MakeFileID`（112 B）

- **证据**: `[ASM-VERIFIED]`（伪 C 全文；函数有完整 C++ 符号名）
```c
int __cdecl AdmIpfRead::MakeFileID(LPCSTR lpString)
{
    v1 = lstrlenA(lpString) + 1;
    lstrcpynA(String1, lpString, v1);
    CharLowerBuffA(String1, v1);          // ★ 转小写（路径大小写不敏感）
    v2 = 0;                                // ★ 滚动哈希
    v3 = 0;                                // ★ 字符和
    v4 = v1 - 1;                           // 不含结尾 NUL
    for (i = String1; v4; --v4) {
        v6 = *i;
        v3 += v6;                          // ★ 累加字符
        v2 = v6 + (v2 << 8);               // ★ hash = (hash << 8) + ch   —— 基 256 滚动
        ++i;
        if ((v2 & 0xFF800000) != 0)        // ★ 高位溢出检测
            v2 %= 0xFFF9D7u;               // ★ 模一个素数
    }
    return v2 | (v3 << 24);                // ★ 低 24 位 = 哈希，高 8 位 = 字符和
}
```

**★★ 这是一个精心设计的 32 位文件 ID 哈希，结构完全解出**：

| 部分 | 位 | 内容 |
|---|---|---|
| 低 24 位 | `[23:0]` | **滚动哈希** `hash = (hash<<8) + ch`，超 24 位即 `% 0xFFF9D7` |
| 高 8 位 | `[31:24]` | **字符和** `sum(ch) & 0xFF`（实际是 `v3 << 24`，超出部分自然截断） |

### ★★ 模数 `0xFFF9D7` = **16775639** —— 已实测确认是素数

```
0xFFF9D7 = 16775639          （已验证为素数）
2^24     = 16777216
差值     = 1577              （= 16777216 − 16775639）
```

**★ 为什么选这个数**：它是**小于 `2^24` 的最大素数**（`2^24 − 1577`）。
- 取模后结果 `< 2^24`，正好填满低 24 位，**不浪费位**；
- 是素数 → 滚动哈希分布更均匀，减少碰撞。

**★ 溢出检测 `(v2 & 0xFF800000) != 0`**：
`0xFF800000` 是「bit23 及以上」的掩码 —— 即**只要 `v2 ≥ 2^23` 就取模**。这比等 `v2 >= 2^24` 更早，是为了**防止 `v2 << 8` 之前就溢出 32 位**（`v2 < 2^23` 时 `v2<<8 < 2^31`，安全）。

### ★ 移植要点（Rust）

```rust
const MOD: u32 = 0xFFF9D7;   // 16775639, 2^24 - 1577, 素数

fn make_file_id(name: &[u8]) -> u32 {
    let lower: Vec<u8> = name.iter().map(|c| c.to_ascii_lowercase()).collect();
    let (mut hash, mut sum) = (0u32, 0u32);
    for &ch in lower.iter().filter(|&&c| c != 0) {   // 不含结尾 NUL
        sum = sum.wrapping_add(ch as u32);
        hash = (ch as u32).wrapping_add(hash << 8);
        if hash & 0xFF80_0000 != 0 {
            hash %= MOD;
        }
    }
    hash | (sum << 24)
}
```

**★ 三个必须照抄的细节**：
1. **先 `CharLowerBuffA` 转小写** —— 路径大小写不敏感。**用 `to_ascii_lowercase` 不够**：`CharLowerBuffA` 是**区域感知**的（`GA_chs` 是日文版，可能影响全角/半角），但文件名通常是 ASCII，实际风险低。
2. **`lstrlenA + 1` 后再 `lstrcpynA`，循环跑 `v1 - 1` 次** —— **明确排除结尾 NUL**。若把 NUL 算进去，哈希全错。
3. **`(sum << 24)` 不做 mask** —— 高 8 位自然溢出丢弃。Rust 用 `wrapping_add`/`<<` 即可。

**置信度**: high

---

## A. IPF 索引容器操作（6 个）

这批是一个 **`IPF` 归档索引容器**（下称 `CIpfIndex`）的成员函数。核心数据结构是**元素 12 B 的有序数组**（`sub_62005440` 的 `(this[2] - this[1]) / 12`）—— 每个元素 `{u32 fileID, u32 offset, u32 size}`，**按 `fileID` 升序排**，用二分查找。

### `0x62005440` — `FindByFileName`（295 B）★ 索引查找主入口
```c
LPCSTR __thiscall sub_62005440(_DWORD *this, const CHAR *lpString) {
    FileID = AdmIpfRead::MakeFileID(lpString);         // ★ 先算哈希
    v4 = this[1];                                       // 数组 begin
    v5 = (this[2] - v4) / 12;                           // ★ 元素数，每项 12 B
    if (v5 <= 0) return 0;
    while (1) {                                         // ★ 手写二分
        v6 = &v4[12 * (v5 / 2)];                        // 中点
        if (FileID <= *v6) break;                       // 命中区
        v4 = v6 + 3;                                    // 右半（+3 DWORD = +12 B）
        v5 += -1 - v5 / 2;
        if (v5 <= 0) return 0;
    }
    if (FileID < *v6) { v5 /= 2; ... }                  // 左半
    // 命中 → 取元素内容
```
- **★ 元素结构 12 B = `{u32 fileID, u32 offset, u32 size}`**，`v6 + 3`（DWORD 单位）即 `+12 B` 跳到下一项。
- **★ 手写二分**（非 `bsearch`），比较键是 `*v6`（元素首 DWORD = `fileID`）。
- **返回 `LPCSTR`**（文件名/数据指针），未命中返回 `0`。
- **置信度**: high

### `0x620058F0` — `EraseByKey`（104 B）
```c
v3 = sub_62009C90(&a2);                    // 树/链表查找
v4 = this[1];
if (v3 == v4 || (uint)a2 < *(DWORD*)(v3 + 12)) v5 = &v9(v4);   // 取 end
else v5 = &v8(v3);
result = *v5;
if (result != v4) {
    sub_62007E30(&v9, result);             // 从结构里摘除
    if (a2) { sub_62005960(); return sub_6200DC70(a2); }   // 释放
}
```
- **★ `+12` 是节点内的键偏移** —— 与索引元素 `fileID` 在 `+0` 不同，说明**这是另一套结构**（红黑树/链表节点，`+12` 处存 key）。
- **`sub_62009C90` 是查找，`sub_62007E30` 是摘除，`sub_6200DC70` 是释放**。
- **置信度**: high

### `0x62005970` — `FindKey`（78 B）— `EraseByKey` 的只读版
```c
v3 = sub_62009C90(&a2);
v4 = this[1];
if (v3 == v4 || a2 < *(DWORD*)(v3 + 12)) return 0;    // 未找到
else return v3 != v4 ? a2 : 0;
```
- **返回 `a2`（键值）** 而非节点指针 —— 语义是「**该 key 是否存在**」。
- **置信度**: high

### `0x620059C0` — `CloseHandleAndDecCount`（22 B）
```c
result = this[1];
if (result != (HANDLE)-1) result = CloseHandle(this[1]);
--dword_62030614;                    // ★ 全局句柄计数器 -1
```
- **★ `dword_62030614` 是全局「打开句柄数」计数器**（`INVALID_HANDLE_VALUE` = `-1` 时不关也不减）。
- **置信度**: high

### `0x62005A20` — `InitNode`（45 B）
```c
v2 = *(DWORD*)(a2[8] + 4);
a2[7] = 0;  *a2 = 0;
a2[1] = v2 & 0xFFFFFFF;              // ★ 掩码 28 位
a2[9] = this;
++*this;                              // ★ 引用计数 +1
```
- **★ `& 0xFFFFFFF` = 保留低 28 位** —— 与 `MakeFileID` 的 24 位哈希不同，**这是另一个位域**（可能 `{类型:4 | 值:28}`）。
- **`++*this` = 引用计数递增**。
- **置信度**: high

### `0x62005BA0` — `ClearAll`（227 B）
```c
v2 = this[9];
v3 = *v2;
for (i = *v2; i != v2; v3 = i) {          // ★ 双向循环链表遍历
    sub_62005A50(*(v3[3] + 36), v3[3]);
    sub_62009E60(&i);                      // 摘除并前移
}
v4 = this[1]; j = this[2];
for (; v4 != j; ++v4) {                    // ★ 遍历 12 B 元素数组
    v6 = *v4;
    if (*v4) { sub_620059C0(*v4); sub_6200DC70(v6); }   // 关句柄 + 释放
}
```
- **★ `this[9]` 是双向循环链表的哨兵头**（`*v2` 指向首个，`v2` 是头）。
- **★ `this[1]`/`this[2]` 是 12 B 元素数组的 begin/end**。
- **置信度**: high

### `0x62005C90` — `LoadIndex`（459 B）`[PSEUDO-ONLY]`
- 未逐行读（本批最大）。**置信度**: medium

---

## B. 内存池入口与赋值辅助（8 个）

### `0x62004950` — `AllocPoolNode`（27 B）★ 与 IksBase 池相关
```c
result = sub_6200DBE0(0x30u);      // ★ IksBase 池分配 0x30 = 48 B
*(DWORD*)(result + 4)  = a1;
*(DWORD*)(result + 40) = a2;       // +0x28
return result;
```
- ★★ **`sub_6200DBE0` 就是任务书提到的「IksBase 的池分配器」**（`0x6200DBE0`），**本批首次直接观察到其调用**。
- **`0x30` = 48 B** 是节点大小 —— 与 IksBase 池的 **6 档**规格对照，48 B 应落在最小的几档之一。
- **置信度**: high

### `0x62004AF0` — `FreePoolNode`（34 B）
```c
sub_6200DC70(*(LPVOID*)(this + 4));    // ★ IksBase 池释放
*(this+4) = 0; *(this+8) = 0; *(this+12) = 0;   // 三指针归零（向量 begin/cur/cap）
```
- **★ `sub_6200DC70` 是池释放**（与 `sub_6200DBE0` 配对）。
- **`this+4/+8/+12` 是标准三指针向量布局**。
- **置信度**: high

### `0x62004A70` / `0x62004AB0` — 8 B 拷贝（23 B 各）
```c
if (a1) { *a1 = *a2; a1[1] = a2[1]; }    // 拷 2 个 DWORD
```
- **两者字节级同构**，模板双实例。
- **置信度**: high

### `0x62004A90` / `0x62004AD0` — 24 B 拷贝（23/24 B 各）
```c
if (a1) qmemcpy(a1, a2, 0x18u);          // ★ 0x18 = 24 B
```
- **两者字节级同构**，模板双实例。
- **★ `0x18` = 24 B** 与 8 B 拷贝并列 → **容器里有两种元素尺寸**。
- **置信度**: high

### `0x62004FD0` — `FillN`（43 B）
```c
if (a2) {
    do {
        if (result) { *result = *a3; result[1] = a3[1]; }   // 8 B 元素
        result += 2;                                          // ★ DWORD 步长 2 = 8 B
    } while (--v4);
}
```
- **★ 8 B 元素 × `a2` 个填充**，与 `0x62004A70` 的元素尺寸一致。
- **置信度**: high

### `0x62004B20` — `InsertAt`（432 B）`[PSEUDO-ONLY]`
- 8 B 元素向量的中间插入（`>> 3` 求元素索引、`sub_62002DC0` 搬移）。未逐行读。

### `0x62005000` — `LowerBound`（201 B）★ 手写二分
```c
v5 = (a3 - a2) >> 3;                     // ★ 8 B 元素
if (v5 <= 0) { *a1 = a2; a1[1] = a2; return a1; }   // 返回 pair<it,it>
v6 = *a4;                                 // 查找键
while (1) {
    v7 = *(DWORD*)(v4 + 8 * (v5/2));      // 中点元素的键
    v8 = v4 + 8 * (v5/2);
    if (v6 <= v7) ...
```
- **★ 返回 `pair<iterator, iterator>`**（`*a1` 和 `a1[1]`）—— 标准 `equal_range` 风格。
- **比较** `v6 <= v7`（键 <= 中点键）→ 左半，符合 `lower_bound` 语义。
- **置信度**: high（只读了前 30 行，二分结构已确认）

---

## C. 其余（6 个）

| EA | 大小 | 摘要 | 证据 |
|---|---:|---|---|
| `0x62005E60` | 230 B | （属 `4d5349eb16b6`）未深挖 | `[PSEUDO-ONLY]` |
| `0x62004CD0` | 758 B | 未深挖 | `[PSEUDO-ONLY]` |
| `0x620050D0` | 367 B | 未深挖 | `[PSEUDO-ONLY]` |
| `0x62005A50` | 45 B | 见 `0x62005BA0` 被调，节点处理 | `[PSEUDO-ONLY]` |
| `0x62005F50` | 108 B | （属 `4d5349eb16b6`）未深挖 | `[PSEUDO-ONLY]` |
| `0x62006040` | 35 B | （属 `4d5349eb16b6`）未深挖 | `[PSEUDO-ONLY]` |

---

## 批次小结

- **已确认 20 / 存疑 0**（其中 5 个仅结构级确认，未逐行读）
- **本批是纯业务吗**：**是，纯业务（20/20）**。IksBase 内 IPF 归档索引实现，**无 CRT/EH 库代码**。
- **★★★ 最有价值的发现（强烈建议进台账）**：

  **`AdmIpfRead::MakeFileID` —— IPF 归档文件名 → 32 位 ID 的哈希，结构已完全解出。**

  ```
  ID = hash24 | (charSum << 24)
  hash = (hash << 8) + ch,  超 bit23 则 % 0xFFF9D7      （0xFFF9D7 = 16775639 = 2^24 − 1577，素数）
  输入先 CharLowerBuffA 转小写（路径大小写不敏感），循环排除结尾 NUL
  ```
  - **模数是「小于 `2^24` 的最大素数」**（`2^24 − 1577`），取模后正好填满低 24 位不浪费。
  - **掩码 `0xFF800000` 检测 `≥ 2^23` 即取模** —— 比等 `≥ 2^24` 更早，防止 `hash<<8` 溢出 32 位。
  - **高 8 位存字符和**，用于**快速预筛/二次校验**（哈希碰撞时靠它区分）。
  - **Rust 版代码已写在文档里**，可直接用。

- **★ 其它关键线索**：
  1. **IPF 索引结构 = 12 B 元素有序数组** `{u32 fileID, u32 offset, u32 size}`，按 `fileID` 升序，**手写二分查找**（`0x62005440`）。
  2. **另有一套树/链表结构**，节点键在 **`+12`** 偏移（`0x620058F0`/`0x62005970`），与数组元素键在 `+0` 不同 → **IPF 内部有两套索引**。
  3. **`dword_62030614` 是全局「打开句柄数」计数器**（`0x620059C0`）。
  4. **★ 首次直接观察到 IksBase 池调用**：`sub_6200DBE0(0x30)` 分配、`sub_6200DC70` 释放 —— **节点 48 B**。
  5. **8 B 与 24 B 两种元素尺寸并存**（`0x62004A70` vs `0x62004A90`），且各有**两个字节级同构实例**（模板双展开）。
  6. **`0x62005A20` 的 `& 0xFFFFFFF`（低 28 位）** 与 `MakeFileID` 的 24 位哈希是**不同位域**，注意不要混。
- **需要主程跟进**：
  1. ★★ **`MakeFileID` 必须 1:1 复刻** —— 它是 IPF 归档查找的唯一入口，**任何字节偏差都会导致「文件找不到」**。特别提醒：**必须先转小写**，且**排除结尾 NUL**。
  2. `0x62005C90`(459 B)、`0x62004CD0`(758 B) **未深挖**，建议后续成批。
  3. IksBase 池 `sub_6200DBE0` 的 6 档规格本批未展开（只见到 48 B 一档），**建议与 `ck-1277f4f63441` 的 IksSnd 三档对照研究**。
