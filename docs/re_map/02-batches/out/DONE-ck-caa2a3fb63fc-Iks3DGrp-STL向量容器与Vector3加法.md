# ck-caa2a3fb63fc · Iks3DGrp · `std::vector<pair>` 容器操作 + XMath Vector3 加法 (content_key=caa2a3fb63fc)

- content_key: **caa2a3fb63fc**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **不符，见小结**
- 处理函数数: 5
- 已确认: 5 / 存疑: 0
- 完成时间: 2026-12-08T13:47:00+09:00
- 执行者: wa3

## ★ 本轮只抽到 1 批（不是我的问题，也不是脚本 bug）

`pick_batch --module Iks3DGrp --n 2` 第一次返回 **1 批 5 个函数**，
紧接着再跑一次直接报 **「该模块已无剩余可做的批次」**。

原因：`Iks3DGrp` 只剩 7 批，其中大部分已被**别的 worker 用 `.claims/` 认领锁**占住
（`is_claimed()` 跳过了它们）。认领锁是 wa1 报告撞车后加的，行为正确。
**所以本轮实际可做存量 = 1 批。** 我按「一个不多一个不少」只做了这 1 批。

---

## 本批身份：**VC6 `std::vector<std::pair<...>>` 的实现**

5 个函数**没有 vtable**（`vt=[]`），全是 `sub_` 未命名，
但它们**逐字节符合 VC6 STL 的 `vector` 实现**，元素 **8 字节**
（`sar 3` 求个数、`lea [eax*8]`/`lea [edx+eax*8]` 求字节偏移）。

### ★ 铁证：`_Myfirst`/`_Mylast`/`_Myend` 三指针布局

每一个函数都在做**完全相同**的「三指针 → 元素个数」换算：

```asm
mov eax, [edi+4]        ; _Myfirst（起始）
test eax, eax
jz  → 0                 ; ★ 空指针时个数为 0（VC6 STL 的特判）
mov esi, [edi+8]        ; _Mylast（末尾）
sub esi, eax
sar esi, 3              ; ★ 除以 8 = 元素个数
```

| 偏移 | 字段 | 证据 |
|---|---|---|
| `+0x00` | **标志/对齐字节**（本批 3 个函数各拷 1 字节，1 个完全不碰） | `mov al,[esi]` / `mov [edi],al` |
| `+0x04` | **`_Myfirst`** | 全部 |
| `+0x08` | **`_Mylast`** | 全部 |
| `+0x0C` | **`_Myend`**（容量末尾） | `0x10012150` `0x10012670` |

★ **`sar 3` = 除以 `sizeof(element)` = 8** → 元素是 `std::pair<u32, u32>`
或 `std::pair<f32, f32>`（两个 dword）。

---

## 函数明细

### `0x10012150` — `vector::insert(pos, count, val)`（575 B）★
- **大小**: 575 B（本批最大）
- **摘要**: ★ **`vector::insert` 的完整实现**：算原大小、判断是否需要扩容、
  `malloc(count*8)`、三段拷贝（前缀 / 新插入 / 后缀）、`free` 旧缓冲、重设三指针。
- **证据**: `[ASM-VERIFIED]` **逐段可读**
  ```asm
  mov eax,[edi+8] / mov ecx,[edi+0Ch] / sub ecx,eax / sar ecx,3
  cmp ecx, ebp              ; ★ 剩余容量 vs 需求
  jnb loc_10012288          ; 够 → 走无扩容分支
  ; ── 扩容路径 ──
  mov edx,[edi+4] / test / jz skip
  mov ecx,eax / sub ecx,edx / sar ecx,3      ; 当前元素数
  cmp ebp,ecx / jb skip / mov ecx,ebp
  lea edx, ds:0[eax*8] / push edx / call sub_100013F0   ; ★ malloc(新容量*8)
  ; 三段拷贝
  loc_100121C2: mov edx,[eax] / mov [ecx],edx
                mov edx,[eax+4] / mov [ecx+4],edx    ; ★ 每次拷 8 字节
                add eax,8 / add ecx,8 / cmp eax,ebx / jnz
  loc_100121E6: (插入 count 个) mov edi,[esi] / mov [eax],edi
                              mov edi,[esi+4] / mov [eax+4],edi   ; ★ 8 字节
  loc_10012217: (后缀搬移) 同上
  ; ── 收尾 ──
  push edx / call sub_100014D0                ; ★ free 旧缓冲
  lea ecx,[edx+eax*8] / mov [esi+0Ch],ecx     ; _Myend
  lea eax,[edx+eax*8]                          ; _Mylast
  ```
  ★ `arg_0` = 插入位置指针、`arg_4` = 插入个数、`arg_8` = 待插入值指针。
  ★ **`mov [ecx],edx / mov [ecx+4],edx` 成对拷贝 = 元素 8 字节**，与 `sar 3` 闭环。
- **置信度**: high

### `0x10012670` — `vector::operator=(vector const&)`（412 B）★
- **大小**: 412 B
- **摘要**: ★ **`vector` 的拷贝赋值运算符**，含**自赋值检查**、
  **容量够/不够两条路径**、以及 memmove 式的重叠安全拷贝。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov edi,[esp+0Ch+arg_0] / mov ebx,ecx
  cmp ebx, edi / jz loc_10012804        ; ★ 自赋值检查（this == &other → 直接返回）
  ; 算 other 的元素数
  mov eax,[edi+4] / test / jz → esi=0
  mov esi,[edi+8] / sub esi,eax / sar esi,3
  ; 算 this 的元素数
  mov edx,[ebx+4] / test / jz → ecx=0
  mov ecx,[ebx+8] / sub ecx,edx / sar ecx,3
  cmp esi, ecx / ja loc_100126FB        ; ★ other 更大 → 走扩容路径
  ; ── 容量够：memmove 式拷贝 ──
  loc_100126B4: mov edx,[eax] / add eax,8 / mov [ecx],edx
                mov edx,[eax-4] / mov [ecx+4],edx
                add ecx,8 / cmp eax,esi / jnz
  ; ── 容量不足：free 旧的 + malloc 新的 + 全量拷 ──
  loc_100127A5: push edx / call sub_100014D0      ; free
                lea ecx, ds:0[eax*8] / push ecx / call sub_100013F0   ; malloc
                ...
                mov [ebx+0Ch],ecx / mov [ebx+8],ecx     ; 重设 _Myend/_Mylast
  ```
  ★ **`cmp ebx,edi / jz` 自赋值检查** —— VC6 STL 的标准做法。
  ★ **大小比较用 `ja`（无符号）** —— 元素个数不可能是负数。
  ★ 返回 `mov eax,ebx`（`this`），符合 `operator=` 约定。
- **置信度**: high

### `0x100125D0` — `vector::vector(vector const&)`（155 B）★
- **大小**: 155 B
- **摘要**: ★ **拷贝构造函数**，带 **SEH 帧**（`__unwind` / `SEH_100125D0`）。
  `arg_0` 空则整块跳过；否则拷 1 字节标志 + `malloc(n*8)` + 逐元素拷 8 字节，
  最后 `_Mylast = _Myend = 拷贝末尾`。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  ; SEH 帧建立
  push 0FFFFFFFFh / push offset SEH_100125D0
  mov eax, large fs:0 / push eax / mov large fs:0, esp
  ; ──
  mov edi,[esp+14h+arg_0] / mov [esp+14h+var_10],edi
  test edi,edi / mov [esp+14h+var_4],0 / jz loc_1001265B   ; ★ 空指针直接跳过
  mov esi,[esp+18h+arg_4]
  mov al,[esi] / mov [edi],al                              ; ★ 拷 1 字节标志
  mov ecx,[esi+4] / test / jz → eax=0
  mov eax,[esi+8] / sub eax,ecx / sar eax,3                ; 元素数
  lea ecx, ds:0[eax*8] / push ecx / call sub_100013F0      ; malloc
  mov [edi+4],eax                                          ; _Myfirst
  loc_1001263C: mov esi,[eax] / mov [ecx],esi
                mov esi,[eax+4] / mov [ecx+4],esi          ; ★ 8 字节
  mov [edi+8],ecx / mov [edi+0Ch],ecx                      ; _Mylast = _Myend
  ```
  ★ **`arg_0` 是「目标地址」不是 `this`**（`__thiscall` 但 `ecx` 没用），
  这是 **placement-new 风格**——通常由 `vector` 的 `_Copy` 辅助调用。
  ★ **SEH 帧的存在**说明编译器认为这里有需要保护的资源（malloc 后可能抛异常）。
- **置信度**: high

### `0x10012570` — `uninitialized_fill_n(dst, n, val)`（43 B）★
- **大小**: 43 B
- **摘要**: ★ **`std::uninitialized_fill_n`**：把 `arg_8` 指向的值
  重复写 `arg_4` 次到 `arg_0`，每次 **8 字节**；`n == 0` 直接返回。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[esp+arg_4] / test eax,eax / jbe locret     ; ★ n <= 0 直接返回
  mov ecx,[esp+arg_8] / mov edx,eax
  mov eax,[esp+arg_0]
  loc: test eax,eax / jz skip                          ; ★ 目标为空则跳过写
       mov esi,[ecx] / mov [eax],esi
       mov esi,[ecx+4] / mov [eax+4],esi               ; ★ 8 字节
  skip: add eax,8 / dec edx / jnz loc
  retn 0Ch
  ```
  ★ **`test eax,eax / jz skip`** 判目标指针为空是 VC6 STL 的**防御性写法**
  （标准库不该有空指针，但 VC6 的实现确实这么写）。
- **置信度**: high

### `0x10014B60` — `XMath::Vector3::Add(Vector3& out, Vector3 const& rhs)`（35 B）★
- **大小**: 35 B
- **摘要**: ★ **`Vector3` 逐分量加法**：`out = this + rhs`。
  **本批唯一的业务函数**，也是 XMath 最基础的原语。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[esp+arg_4]
  fld  dword ptr [eax+8] / fadd dword ptr [ecx+8]   ; z
  fld  dword ptr [eax+4] / fadd dword ptr [ecx+4]   ; y
  fld  dword ptr [eax]   / fadd dword ptr [ecx]     ; x
  mov  eax,[esp+arg_0]
  fstp dword ptr [eax]     ; out.x
  fstp dword ptr [eax+4]   ; out.y
  fstp dword ptr [eax+8]   ; out.z
  retn 8
  ```
  ★ **`callers` 6 个，全部是 XMath 相交/命中函数**（装饰名直接给出）：
  ```
  XMath::RangedSegment::GetIntersect(Vector3 &, Vector3 const &)+C4
  XMath::Line::GetIntersect(Vector3 &, Sphere const &)+A0
  XMath::Line::GetIntersect(Vector3 &, PlaneNormal const &)   (0x100131D0 侧)
  XMath::Line::TestHit(Sphere/Wide...)                        (0x100134D0, 0x100147F0)
  ```
  ★ **`fstp` 的存储顺序是 x→y→z，但计算顺序是 z→y→x**（x87 栈后进先出），
  所以写出顺序与 `[eax]/[eax+4]/[eax+8]` 一一对应，**没有错位**。
  ★ `arg_0` = 输出指针、`arg_4` = 右操作数；`ecx` = `this`。
- **置信度**: high（**业务**）

---

## 批次小结

- 已确认 **5 / 存疑 0**。5 个函数全部完整可读，无歧义。
- **本批是纯业务吗**：**不是**。
  - **4 个是 VC6 STL `std::vector<pair<u32,u32>>` 的实现**（库/CRT）
  - **1 个是 `XMath::Vector3::Add`**（业务）
  → **业务数 = 1，库 = 4。**
- **域标签是否正确**：**不正确**。`battle_3d` 描述不了「STL 容器操作」；
  `Vector3::Add` 属 `math`。

### ★ 关键线索

**1. `std::vector` 三指针布局（本批实测）**
```
+0x00  标志/对齐字节（1 字节，仅 3 个函数拷贝，1 个不碰）
+0x04  _Myfirst
+0x08  _Mylast
+0x0C  _Myend
```
元素 **8 字节** = `std::pair<u32,u32>`（或 `pair<f32,f32>`）。
★ 与我此前报的「模型容器是 `std::vector<void*>`」（元素 4 字节）**不同** ——
**这个 DLL 里至少有两种 vector**，移植时注意区分。

**2. 这套 `vector` 操作与 `ck-8d911e12f853` 报的 `0x1001AC90`（`vector::size`）、
`0x10009890`（`vector::push_back`）属同一套 STL 实例**
—— 那批我报 `0x1001AC90` 是 `std::vector<T>::size`，本批的
`0x10012670`/`0x100125D0` 是 `operator=`/拷贝构造，**可合并成一份 vector 实现记录**。

**3. `0x10014B60` 是 XMath 的底座**
6 个调用者全部是 `GetIntersect`/`TestHit` 家族 ——
配合我上一批报的 6 个碰撞函数，**XMath 的调用图已经完整**：
```
Vector3::Add (0x10014B60)
    ↑ 被 ↓ 调用
Line/Sphere/RangedSegment 的 GetIntersect / TestHit
    ↑ 被 ↓ 调用（待查）
战斗系统的射线检测
```

**4. VC6 STL 的两个特征写法（可用作判据）**
```python
# VC6 std::vector 三指针（元素 8 字节）
# 判据：'sar 3' + ('[reg+4]' + '[reg+8]' + '[reg+0Ch]') + ('lea edx, ds:0[eax*8]' 或 'lea ecx,[..+eax*8]')
# 判据：'test eax,eax / jz' 空指针特判（VC6 特有的防御性写法）
```

### ★ 报 EA（1 条）

**建议给 `std::vector` 实例建统一记录**
本批 4 个 + `ck-8d911e12f853` 的 `0x1001AC90`/`0x10009890`
是**同一个 `std::vector<std::pair<u32,u32>>` 实例**的不同成员函数。
建议在 `build.py` 里加一条：命中 VC6 vector 三指针模式的函数
统一打 `crt_stl_vector` 标签（而非 business），并记录**元素大小**
（本批 8 字节 / 模型容器 4 字节）。

```python
VC6_VECTOR_PATTERNS = {
    'three_ptr': (r'sar\s+[a-z]+,?\s*3', r'\[[a-z]+\+0Ch\]'),   # 元素8字节
    'null_check': r'mov\s+[a-z]+,\s*\[[a-z]+\+4\]\s*\n\s*test\s+[a-z]+,\s*[a-z]+\s*\n\s*jz',
    'malloc_elems': r'lea\s+[a-z]+,\s*ds:0\[[a-z]+\*8\]',
}
# 命中 ≥2 条 → crt_stl_vector
```

### 需要主程跟进

1. **`Iks3DGrp` 只剩 6 批可做**（本轮 7 批里 1 个被我做掉、其余被认领锁占住）。
   如果还有其他 worker 在做，建议协调一下让认领锁释放后再分配。
2. **`std::vector<pair>` 8 字节 vs 模型容器 4 字节** —— 请在 Rust 侧
   区分 `Vec<(u32,u32)>` 与 `Vec<u32>`/`Vec<*mut ()>`，**别混用**。
3. **`0x100125D0` 的 `arg_0` 是目标地址而非 `this`**（placement-new 风格），
   移植时注意这不是普通成员函数。
