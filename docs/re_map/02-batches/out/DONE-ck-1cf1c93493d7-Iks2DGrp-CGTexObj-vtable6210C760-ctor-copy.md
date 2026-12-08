# Iks2DGrp · 1cf1c93493d7 · CGTexObj 派生类 `off_6210C760`：构造/拷贝/析构

- 批次 ID: B006（会漂移，仅备查）
- content_key: **1cf1c93493d7**
- 模块: Iks2DGrp
- 功能域: render2d —— 纹理对象（T32 纹理）的构造/拷贝/析构 + 一个有序容器
- 处理函数数: 8（另剔除 32 个 thunk）
- 已确认: 8 / 存疑: 0
- 完成时间: 2026-12-08T12:52:00+09:00
- 执行者: wa2

## ★ 交叉引用验证：`0x62097FD0` 就是我在 B009 记的 `'T32 '` 纹理构造器

B009（`464e3b1b677f`）我记过：`sub_62097FD0` 是 `'T32 '`(0x20323354) 魔数对应的构造器，`alloc(0xC4)`。
本批 `0x62097FD0` **正是它**，并且现在能看到它的完整内容 —— 它写入 **vtable `off_6210C760`**。

```c
struct tagRECT *__thiscall sub_62097FD0(struct tagRECT *this, IDirect3DDevice8 *a2)
{
  sub_6208C770(this, a2);              // 基类构造（纹理基类）
  CMem::CMem(&this[9].bottom);         // +0x9C  第二个 CMem
  CMem::CMem(&this[11]);               // +0xB0  第三个 CMem
  BYTE1(this->right) |= 5;             // flags(偏移+4) |= 0x0500
  this->left = (LONG)&off_6210C760;    // ★ 写入 vptr
  return this;
}
```
`[ASM-VERIFIED]`

> ⚠ `functions.master.json` 把 `0x62097FD0` 的 `vtable` 字段标成**空**，这是**错的**。
> 本函数确实写了 vptr。建议修正 —— 这个漏标会让后续批次误判该 vtable 的覆盖面。

### vtable `off_6210C760`（25 槽）
```
[0x00] sub_6208E910   ← 共同基类槽 0（与 B021/B022 的 vtable 同）
[0x04] sub_62098040
[0x08] sub_6208D0B0   ← ★ 主程提到「出现在 8 张 vtable 同一槽 [2]」的那个
[0x0c] sub_620981B0
[0x10] sub_6208E1E0
[0x14] sub_6208E2C0
[0x18] sub_6208EC10
[0x1c] sub_62098C70
[0x20] sub_62090270
[0x24] sub_62099750
[0x28] sub_6208D580
[0x2c] sub_62098EE0
[0x30] sub_620996F0
[0x34] sub_62098E10
[0x38] sub_62099760
[0x3c] __RTC_NumErrors_3
[0x40] sub_62099780
[0x44] sub_62099790
[0x48] sub_6208D7D0
[0x4c] sub_6208ECD0
[0x50] sub_6208ED20
[0x54] sub_62090290
[0x58] sub_6208EF80
[0x5c] sub_6208F0B0
[0x60] sub_62087B60
```
**这印证了主程的观察**：`sub_6208D0B0` 确实在槽 [0x08]（= 第 3 槽 / `[2]`），
与 B021 的 `off_6210C594`、B022 的 `off_6210C7F0` 完全同位。**这是整个纹理/图层对象家族的共同祖先接口。**

## 对象布局（由本批 4 个函数交叉确定）

| 偏移 | 内容 | 证据 |
|---|---|---|
| `+0x00` | vptr = `off_6210C760` | `0x62097FD0` / `0x620980D0` |
| `+0x04` | flags（bit8/bit10 等） | `BYTE1(right) \|= 5`、`qmemcpy 0x20` |
| `+0x7C` (124) | **32 字节子块**（`qmemcpy(*, 0x20)`） | `0x620980D0` / `0x62098160` |
| `+0x9C` (156) | `CMem` 成员 #1 | `CMem::CMem(+0x9C)` |
| `+0xB0` (176) | `CMem` 成员 #2 | `CMem::CMem(+0xB0)` |

**拷贝语义**（`0x62098160`）严格按上述三块：32 字节原样 `memcpy`，两个 `CMem` 用 `operator=`（深拷贝）。
**总大小 ≥ 0xC4**，与 B009 记录的 `alloc(0xC4)` 一致。`[ASM-VERIFIED]`

## 函数明细（8/8）

### `0x62097B30`（179 B）— 链表深拷贝
```c
if ( a1 ) {
  *a1 = *a2;                                  // 头标记
  v2 = alloc(0x0C);                           // ★ 12 字节 = 哨兵节点 {next,prev,data}
  *v2 = v2; v2[1] = v2;                       // 自环 = 空链表哨兵
  a1[4] = v2;  a1[8] = 0;                     // 头指针 + 计数
  for ( i = **(a2+4); i != *(a2+4); i = *i )  // 遍历源链表
      insert_copy(...)                        // 每节点 alloc(0x0C)
}
```
`[ASM-VERIFIED]` — **12 字节节点、自环哨兵、头节点在 `+0x04`**。这是手写侵入式双向链表，
**不是 STL**（`std::list` 节点是 8 字节 + 无自环哨兵）—— 与我在 B019 判定的 Iks 私有容器一致。

### `0x62097C00`（24 B）— 定长拷贝
```c
void __cdecl sub_62097C00(void *a1, const void *a2) { if (a1) qmemcpy(a1, a2, 0x28u); }
```
`[ASM-VERIFIED]` — **0x28 = 40 字节定长结构**。配合 `0x62097E80` 的 `/40`，确认存在一个
**40 字节/元素**的结构体。

### `0x62097E80`（274 B）— 40 字节元素有序数组的二分查找
```c
v5 = (a3 - (int)a2) / 40;        // ★ 元素大小 40 字节
while ( 1 ) {
  v7 = v4[10 * (v5 / 2)];        // ★ 10 个 DWORD = 40 字节，取首字段作键
  v8 = &v4[10 * (v5 / 2)];
  if ( v6 <= v7 ) break;         // 二分：键比较
  v4 = v8 + 10;  v5 += -1 - v5 / 2;
  ...
}
*a1 = v4; a1[1] = v4;            // 返回 {insert_pos, insert_pos}
```
`[ASM-VERIFIED]` — 标准 `std::lower_bound` 骨架，**但手写、操作 40 字节 POD 数组**。
返回双指针（迭代器对）。第 0 个 DWORD 是排序键。

### `0x62097FD0`（111 B）— **`'T32 '` 纹理对象构造器**（vptr 写入）
见上。

### `0x62098060`（97 B）— 析构
```c
char __thiscall sub_62098060(int this) {
  CMem::~CMem(this + 176);      // 先析构 +0xB0
  CMem::~CMem(this + 156);      // 再析构 +0x9C
  return sub_6208CEC0(this);    // 最后调基类析构
}
```
`[ASM-VERIFIED]` — **析构顺序与构造相反**（构造 +0x9C 先于 +0xB0，析构 +0xB0 先于 +0x9C）。正确配对。

### `0x620980D0`（133 B）— **拷贝构造**（`__fastcall`，第二 vptr 写入点）
```c
_DWORD *__fastcall sub_620980D0(_DWORD *a1, int a2, int a3) {
  sub_6208CA30(a1, a2, a3);                            // 基类拷贝构造
  qmemcpy(a1 + 31, (const void *)(a3 + 124), 0x20u);   // +0x7C: 32 字节
  CMem::CMem(a1 + 39, (const CMem *)(a3 + 156));       // +0x9C: CMem 拷贝构造
  CMem::CMem(a1 + 44, (const CMem *)(a3 + 176));       // +0xB0: CMem 拷贝构造
  *a1 = &off_6210C760;                                 // vptr
  return a1;
}
```
`[ASM-VERIFIED]` — 注意 `a1+31` = `+0x7C`、`a1+39` = `+0x9C`、`a1+44` = `+0xB0`，与布局表完全吻合。

### `0x62098160`（79 B）— **赋值运算符 `operator=`**
```c
if ( this == a2 ) return this;                    // ★ 自赋值检查
qmemcpy(this + 124, a2 + 124, 0x20u);
CMem::operator=(this + 156, a2 + 156);
CMem::operator=(this + 176, a2 + 176);
```
`[ASM-VERIFIED]` — 有自赋值检查，是**正确的 C++ 赋值实现**。

### `0x62098C20`（34 B）— 格式 ID → 字节数
```c
switch (a1) {
  case 21: case 22:            return 4;   // 32bpp
  case 24: case 25: case 26:
  case 30:                     return 2;   // 16bpp
  default:                     return 0;
}
```
`[ASM-VERIFIED]` — **与 B007 的 `0x6209BD20` 是姊妹函数**（见下）。

## 批次小结

- 已确认 **8 / 8**，存疑 **0**
- **本批是纯业务吗**：**是**。
  - `in PSGP interval` = 0/8
  - 调用本工程 CRT 包装 `sub_6209E7B0`、本工程 `CMem` 类、本工程 vtable
  - 无 PSGP 分派器、无 libjpeg/zlib 字符串、无 STL 哨兵
  - ⚠ 注意：**本批不应因「有 CMem / 调用 alloc」就判库** —— `CMem` 是本引擎的类（IksBase 导出），
    不是 CRT/STL。B024 的错误正是把 CRT `malloc` 包装误当成"本工程私有分配器"从而**反向**判错；
    这里方向相反，要小心不要矫枉过正。
- 关键线索：
  1. **vtable `off_6210C760`（25 槽）是 T32 纹理对象的接口**。`sub_6208D0B0` 在槽 [0x08]，
     与 B021/B022 同位置 —— 证实主程「8 张 vtable 同一槽」的观察。
  2. **对象布局已完全确定**：`+0x00` vptr、`+0x04` flags、`+0x7C` 32B 子块、`+0x9C` CMem、`+0xB0` CMem，总 ≥ `0xC4`。
  3. **存在两个 40 字节/元素的有序 POD 数组**（`/40`、`10*DWORD`），首 DWORD 为排序键，手写 `lower_bound`。
  4. **侵入式双向链表**（12 B 节点、自环哨兵）—— 再次确认 Iks 私有容器，非 STL。
- 需要主程跟进：
  - **`functions.master.json` 里 `0x62097FD0` 的 `vtable` 字段是空的，应补为 `off_6210C760[?]`**（构造函数不占槽，但它写 vptr，是 vtable 的归属证据）。
  - `off_6210C760` 的 25 个槽里本批只覆盖 1 个（构造器写 vptr），**其余 25 个槽位仍未建档**，且它和 B021/B022 的容器类共享大量槽实现 → **建议把 `off_6210C760` 整表作为一批**，能一次解释 3 个 vtable 的共同部分。
  - `+0x04` 的 flags 位含义未深挖（只知道 `BYTE1 |= 5` 即置 `0x0500`）。

---

## EA 索引（供 pick_batch.py 去重）

> `pick_batch.py` 去重只认 `### `0x...`` 标题；此处只列本批自己的 EA。

### `0x62097B30`

### `0x62097C00`

### `0x62097E80`

### `0x62097FD0`

### `0x62098060`

### `0x620980D0`

### `0x62098160`

### `0x62098C20`
