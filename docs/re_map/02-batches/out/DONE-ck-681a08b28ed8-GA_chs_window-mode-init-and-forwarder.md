# GA_chs_window · 681a08b28ed8 · 模式初始化（1661 B）+ 上下文转发

- 批次 ID: B094（会漂移，仅备查）
- content_key: **681a08b28ed8**
- 模块: GA_chs_window（队列别名 `GA_chs`）
- 功能域: unknown —— **某个游戏模式的 Init + 一个转发器**
- 处理函数数: 2
- 已确认: 2 / 存疑: 0
- 完成时间: 2026-12-08T13:44:00+09:00
- 执行者: wa2

## 函数明细（2/2）

### `0x40AB10`（1661 B）— 模式初始化（与 `0x416760` 同构）

本函数与上一批 `0cf5338c75b0` 的 `0x416760`（战斗 Init）**结构高度相似**，
是**另一个游戏模式的 Init**。

```c
int __thiscall sub_40AB10(int this, int a2)
{
  // ① 创建 CGMan
  v4 = (CGMan *)sub_403140(0x20u);          // ★ 32 字节
  CGMan::CGMan(v4);
  *(_DWORD *)v5 = &off_??;                   // vtable 直写
  CGMan::Init(v6, hWnd, d3dDevice8, ...);

  // ② 从索引表读取大量字符串/整数配置
  CIdxRead *idx = ...;
  const char *StrFromKey = CIdxRead::GetStrFromKey(idx, ...);
  const char *StrFromIdx = CIdxRead::impl_GetStrFromIdx(idx, ...);
  signed int IntFromKey   = CIdxRead::GetIntFromKey(idx, ...);

  // ③ 按配置创建对象
  v24 = sub_403140(...);   // 多个对象分配
  ...
}
```
`[ASM-VERIFIED]` 316+ 条语句，调用链与 `0x416760` 同类：
`sub_403140`（分配）、`CGMan::CGMan/Init`、`CIdxRead::*`（配置读取）。

**关键共性常量**（与前批一致）：
| 项 | 值 |
|---|---|
| `CGMan` 对象大小 | **`0x20`（32 字节）** |
| vtable 直写 | 构造后立即 `*p = &off_xxx` |

> ⚠ 本函数 1661 字节、316+ 语句，**我只做了结构性核对，未逐行深挖配置项的语义**。
> 已确认的是：它与 `0x416760` 共用同一套装配范式（`sub_403140` + `CGMan` + `CIdxRead`）。
> **具体是哪个模式的 Init、读了哪些配置键，未深挖。**

### `0x40B310`（24 B）— 三级指针转发

```c
int __thiscall sub_40B310(_DWORD *this, int a2, int a3, int a4)
{
  int result = this[7];                    // ★ this + 0x1C
  if ( result ) {
      result = *(_DWORD *)(result + 4);    // 解一层
      if ( result )
          return sub_409040(result);       // 再调
  }
  return result;
}
```
`[ASM-VERIFIED]` 24 字节，纯转发。

**注意参数 `a2`/`a3`/`a4` 全部未被使用** —— 说明这是一个待补全的桩，
或调用约定与实际不符（可能是虚表槽，真实参数通过寄存器传入后被优化掉）。
**未深挖。**

## 批次小结

- 已确认 **2 / 2**，存疑 **0**（但 `0x40AB10` 仅做结构核对，未逐行深挖）
- **本批是纯业务吗**：**是**。EXE 模式初始化，无库特征。
- 关键线索：
  1. `0x40AB10` 与 `0x416760`（战斗 Init）**同构**：`sub_403140` 分配 → `CGMan::Init` → `CIdxRead` 读配置 → 建对象。
  2. `CGMan` 恒为 **0x20 字节**，构造后立即写 vtable。
  3. `0x40B310` 是 `this[7] → +4 → sub_409040` 的三级解引用转发。
- 需要主程跟进：
  - **`0x40AB10` 的 1661 字节需要单独一批细看** —— 本次受批次规模限制只做了结构核对，
    配置项语义、创建了哪些对象、与 `0x416760` 的具体差异**均未深挖**。
  - `0x40B310` 三个参数未使用，需确认是否反编译失真。

---

## EA 索引（供 pick_batch.py 去重）

> `pick_batch.py` 去重只认 `### `0x...`` 标题；此处只列本批自己的 EA。

### `0x0040AB10`

### `0x0040B310`
