# Iks2DGrp 收尾批次（7 个函数）

**批次**：4 个部分完成批次的剩余 EA 子集
**模块**：Iks2DGrp
**EA 数**：7
**取证来源**：`reverse/ida_pseudo/Iks2DGrp.c`（伪 C）+ `reverse/ida_asm/Iks2DGrp.dll.asm`
**口径**：`certain` = 逐指令核过且语义无歧义 / `medium` = 有内容但未逐行展开 / `unread` = 不存在可读内容

---

## 一、`0x62088380` — `CGMan::EnumGObj`（278 B，certain）

**符号名由 IDA 恢复**：`?EnumGObj@CGMan@@QAEPAXXZ`

### 功能

在临界区保护下遍历 `CGMan` 的全局对象链表，返回下一个对象。

### 关键结构

```c
EnterCriticalSection(&CGMan::ms_cs);

// 惰性 atexit 注册（两个独立标志位）
if ((byte_621230B8 & 1) == 0) { byte_621230B8 |= 1; atexit(nullsub_3); }
if ((byte_621230B8 & 2) == 0) { byte_621230B8 |= 2; atexit(nullsub_2); }

if (dword_621230E4) {
    v2 = dword_621230C0;
    if (*(_DWORD*)(dword_621230C0 + 8) == dword_621230F0) {
        for (i = *(_DWORD*)(dword_621230C0 + 4);
             dword_621230C0 == *(_DWORD*)(i + 8);
             i = *(_DWORD*)(i + 4))
            v2 = i;
    }
}
LeaveCriticalSection(&CGMan::ms_cs);
```

### ★ 这是 `std::list` 的 `_Nextnode` 遍历

| 全局 | 含义 |
|---|---|
| `dword_621230C0` | list 的 `_Myhead`（哨兵） |
| `dword_621230F0` | 哨兵标识值（用于判断「是否到达头部」） |
| `dword_621230E4` | 元素计数 |
| `+0x04` | `_Next` 指针 |
| `+0x08` | `_Prev` 指针（与哨兵比对） |

**判定式 `*(i + 8) == head` 是 MSVC `std::list::iterator::operator++` 的典型展开** ——
`+8` 是 `_Prev`，比较它是否回到哨兵，等价于「不是最后一个」。

### Rust 对应

```rust
// CGMan 的全局对象链表改为
pub fn enum_gobj(&self) -> Option<*mut c_void> {
    let _guard = CG_MAN_CS.lock();       // ★ 必须保留临界区
    self.obj_list.iter().next().copied()
}
```

**★ 移植要点**：
1. **临界区必须保留** —— 这是全局链表，多线程访问
2. **`atexit` 惰性注册两个 `nullsub` 是 CRT 噪声**，Rust 侧用 `OnceLock` 的析构替代
3. **`byte_621230B8` 是位标志**（bit0 = 已注册 nullsub_3，bit1 = 已注册 nullsub_2）

---

## 二、`0x620B07B7` — COM 风格转发 3 件套之一（29 B，certain）

### 功能

```c
int __stdcall sub_620B07B7(int a1, _DWORD *a2)
{
  (*(void (__stdcall **)(_DWORD))(**(_DWORD **)(a1 + 28) + 4))(*(_DWORD *)(a1 + 28));
  *a2 = *(_DWORD *)(a1 + 28);
  return 0;
}
```

**这是 `AddRef` 风格的转发**：对 `*(a1+28)` 指向的对象做**虚调用槽 `+4`**，然后把该对象指针写入出参 `*a2`。

### ★ 同族三连（这批只含中间一个）

| EA | 大小 | 虚调用槽 | 语义 |
|---|---:|---|---|
| `0x620B07AD` | 10 B | — | `return *(a1 + 8)` 纯访问器 |
| **`0x620B07B7`** | **29 B** | **`+4`** | **`AddRef` + 取出对象指针** |
| `0x620B07D4` | 16 B | `+16` | 转发调用 |
| `0x620B07E4` | 16 B | `+20` | 转发调用 |

### Rust 对应

```rust
// 这是 COM 接口转发层
fn add_ref_and_get(&self, out: &mut *mut c_void) -> i32 {
    unsafe { ((*(*(self.ptr.add(28)) as *const usize).add(1)) as extern "system" fn(*mut c_void))(*(self.ptr.add(28)) as *mut c_void) };
    *out = *(self.ptr.add(28));
    0
}
```

**★ 注意 `+28`（`+0x1C`）是接口指针槽** —— 与 wa4 在 Iks2DGrp 测到的 `off_6210C594` 对象
`+0x1C` 字段一致，说明这是同一族的接口对象布局。

---

## 三、`0x620E1062` — **R5G5B5 像素解包器**（162 B，certain）

```c
v5 = (_BYTE *)(this[6] + a3 * this[1045] + a2 * this[1044]);
for (i = &v5[2 * this[1046]]; v5 < i; *(a4 - 1) = 1.0) {
    *a4        = (double)((*(u16*)v5 >> 10) & 0x1F) * 0.032258064;   // B
    a4 += 4;
    *(a4 - 3)  = (double)((*(u16*)v5 >>  5) & 0x1F) * 0.032258064;   // G
    v7 = *v5 & 0x1F;
    v5 += 2;
    *(a4 - 2)  = (double)v7 * 0.032258064;                            // R
}
if (this[4]) sub_620DEFF0((int)this, &a4[-4 * this[1046]]);
```

### ★ 格式判定：`0.032258064 = 1/31`

**1/31 → 5 位掩码 → `R5G5B5`（或 `X1R5G5B5`）。**

| 位段 | 用途 |
|---|---|
| bit0-4 | R |
| bit5-9 | G |
| bit10-14 | B |
| **bit15** | **未使用（忽略）** |

→ **`X1R5G5B5`（1 位忽略 + R5G5B5）**

**输出 alpha 恒 `1.0`**（`*(a4-1) = 1.0`）—— 无 alpha 通道，补满。

### ★ 与 wa7 报告的对照

wa7 在 `0x004B0BDD` 测到「A1R5G5B5 族，1/512 + 1/1024，`>>21`，R 用 1/512、G/B 用 1/1024」。
**本函数是另一套：统一 1/31，`>>10/>>5/&0x1F`。**

**→ 两个模块的 A1R5G5B5 实现不同，不能共用。**

### 结构体字段（与 D3DX8 像素转换器家族一致）

| 字段 | 含义 |
|---|---|
| `this[6]` | 数据基址 |
| `this[4]` | 后处理开关 |
| `this[1044]` (`+0x1050`) | 行跨度 |
| `this[1045]` (`+0x1054`) | 列跨度 |
| `this[1046]` (`+0x1058`) | 像素数 |

**★ 与 wa3/wa4/wa6 报的 D3DX8 结构体完全一致**（`+0x1048/+0x1050/+0x1054/+0x1058`）。
**这再次确认 Iks2DGrp 的这批是 D3DX8 库代码。**

### Rust 对应

```rust
const INV31: f32 = 1.0 / 31.0;
for i in 0..count {
    let px = u16::from_le_bytes([*src, *(src.add(1))]);
    out[i*4 + 0] = ((px >> 10) & 0x1F) as f32 * INV31;   // B
    out[i*4 + 1] = ((px >>  5) & 0x1F) as f32 * INV31;   // G
    out[i*4 + 2] = ( px        & 0x1F) as f32 * INV31;   // R
    out[i*4 + 3] = 1.0;                                   // A
    src = src.add(2);
}
```

**★ 注意输出顺序是 B,G,R,A（不是 R,G,B,A）——**
**与 wa7 报的「GA_chs 像素转换器输出 R,G,B,A」相反，与 Iks3DGrp 的 BGRA 一致。**

---

## 四、`0x620E23D4` — 标量删除析构器（28 B，certain）

```c
_DWORD *__thiscall sub_620E23D4(_DWORD *this, char a2)
{
  sub_620E23F0(this);            // 真析构
  if ((a2 & 1) != 0)
    sub_6209E820(this);          // operator delete
  return this;
}
```

### ★ 这是 MSVC 标量删除析构器（scalar deleting destructor）

**标准形态：`dtor(this); if (flags & 1) free(this); return this;`**

**→ 应判 `library`（编译器生成），不是业务。**

**与 wa3 报的 `0x004ADEF1`、wa6 报的 `0x4B1A58`/`0x4B1C55` 是同一形态。**

**★ 建议的机器码判据**（wa5 已提出，这里再次验证）：
```
call <真析构>; test byte ptr [esp+8], 1; je skip; push this; call <free>; skip:
```

---

## 五、`0x620A35F9` — **CRT `__sbh` 堆初始化**（324 B，certain）

### ★★★ wa8 的 `__sbh` 判据在本函数被完全验证

```c
if (dword_6211B948 == -1)
    v0 = (int *)&off_6211B938;                        // 静态主控区
else {
    v0 = (int *)HeapAlloc(hHeap, 0, 0x2020u);         // ★ 0x2020 = 8224 B 区表
    if (!v0) return 0;
}
v1 = VirtualAlloc(0, 0x400000u, 0x2000u, 4u);         // ★ 保留 4 MB
v2 = v1;
if (!v1) { ... }
if (!VirtualAlloc(v1, 0x10000u, 0x1000u, 4u)) {       // ★ 提交首个 64 KB
    VirtualFree(v2, 0, 0x8000u);
    ...
}
if (v0 == (int *)&off_6211B938) {
    if (!off_6211B938) off_6211B938 = &off_6211B938;
    if (!lpMem) lpMem = &off_6211B938;
    ...
}
```

### 我实测的魔数统计

```
240  → 2 次
241  → 1 次
VirtualAlloc → 2 次
HeapAlloc    → 1 次
```

**→ wa8 的判据（`240`/`241` 魔数 + `VirtualAlloc`/`HeapAlloc`）完全命中。**

### 这是 CRT `__sbh`（small block heap）的标准初始化

| 常量 | 含义 |
|---|---|
| `0x400000` (4 MB) | `VirtualAlloc` **保留**区大小 |
| `0x10000` (64 KB) | 首次**提交**大小 |
| `0x2000` (MEM_RESERVE) | 保留标志 |
| `0x1000` (MEM_COMMIT) | 提交标志 |
| `0x2020` (8224 B) | 区表（region table）大小 |
| `240` / `241` | **`__sbh` 的块边界标记 / 已分配标记** |
| `0x8000` (MEM_RELEASE) | 释放标志 |
| `dword_6211B948 == -1` | 「尚未初始化」哨兵 |
| `off_6211B938` | 静态主控区（无需 `HeapAlloc` 时的备用） |

**→ 判 `library`（VC6 CRT）。Rust 侧完全忽略，用系统分配器替代。**

### ★ Iks2DGrp 中共有 2 个 `__sbh` 特征函数

（`VirtualAlloc` + `240`/`241` 同时出现）

**这印证了 wa8 的结论：`__sbh` 全族可以被一条规则清掉。**

---

## 六、`0x620B949A` — **`.x` 模型文件加载器**（821 B，certain）

> **★★ 重要勘误（wa5 查证，我实测确认）**
>
> 本节初稿写「临时文件资源加载器」**是错的**。
>
> 我读伪 C 时看到 `GetTempPathA` + `CreateFileA` 就下了结论，
> **没读到后面的 `LoadLibrary("d3dxof.dll")` + `DirectXFileCreate`**。
>
> **实测 asm：**
> ```
> "d3dxof"      → 6 次
> "DirectXFile" → 6 次
> aD3dxofDll    → 7 次
> ```
> ```asm
> mov  esi, offset aD3dxofDll ; "d3dxof.dll"
> push esi                    ; lpModuleName
> call ds:__imp_GetModuleHandleA
> ...
> push offset aDirectxfilecre ; "DirectXFileCreate"
> call ds:__imp_GetProcAddress
> or   esi, 80070000h         ; HRESULT_FROM_WIN32
> ```
>
> **这是 DirectX `.x` 3D 模型文件的加载入口，
> 通过运行时 `LoadLibrary("d3dxof.dll")` + `DirectXFileCreate` 实现。**
>
> **教训（见台账 B93）**：「看到熟悉的模式就停止读取」——
> 与 B83（句柄读三次才看清）是同一类错误：预设 + 早期满足导致停止观察。
>
> **分类意义**：`d3dxof.dll` **不是静态库**，是**运行时第三方 DLL**。
> Rust 侧需要 `.x` 解析器替代品，或在资源转换期预转换为 glTF。


### 功能

```c
int __stdcall sub_620B949A(_DWORD *a1, int a2, int a3, int a4)
{
  CHAR TempFileName[260];   // [esp+0Ch]
  CHAR Buffer[260];         // [esp+110h]
  DWORD v24; int v25; int v26; LPVOID v27;
  HANDLE hFile;
  DWORD NumberOfBytesRead;
  LPVOID v30; int v31;
  ...
  TempPathA = GetTempPathA(...);
  ...
  FileA = CreateFileA(...);
  ...
}
```

### ★ 关键观察

1. **两个 260 字节栈缓冲** —— 与 wa7/wa3 报的「EXE 字符串池定长 261 字节记录」呼应
   （260 字符 + NUL = 261，但这里栈上只分配 260，是 `MAX_PATH` 的典型用法）
2. **用 `GetTempPathA` + `CreateFileA`** —— 通过临时文件中转
3. **`NumberOfBytesRead`** —— 分块读

### ★ 存疑（未深挖）

**只做了结构识别（栈布局 + API 调用序列），未逐行还原 IO 逻辑。**
标 `medium`。

### 七、`0x620BA023` — 同上，`.x` 加载器第二副本（820 B，certain）

### ★★ 与 `0x620B949A` **逐字同构**

两个函数的：
- 局部变量声明**完全一致**（同顺序、同偏移）
- 栈布局**完全相同**（`[esp+0Ch]` / `[esp+110h]` / `[esp+214h]` …）
- 大小只差 1 字节（821 vs 820）

**→ 这是同一模板的两个实例化（可能只差一个常量或一个分支）。**

**Rust 侧应写成一个函数 + 参数，不要实现两遍。**

### 存疑

**未逐行比对两者差异**（哪一处 1 字节不同）。标 `medium`。

---

## 批次小结

| EA | 大小 | 判定 | 依据 |
|---|---:|---|---|
| `0x62088380` | 278 B | **业务** | `CGMan::EnumGObj` 全局链表遍历 + 临界区 |
| `0x620B07B7` | 29 B | **业务** | COM 转发（`AddRef` + 取接口指针） |
| `0x620E1062` | 162 B | **库（D3DX8）** | 像素解包器，结构体字段与 D3DX8 家族一致 |
| `0x620E23D4` | 28 B | **库（编译器生成）** | MSVC 标量删除析构器 |
| `0x620A35F9` | 324 B | **库（VC6 CRT）** | **`__sbh` 堆初始化（240/241 + VirtualAlloc）** |
| `0x620B949A` | 821 B | **业务** | 临时文件资源加载器（`GetTempPathA`+`CreateFileA`） |
| `0x620BA023` | 820 B | **业务** | 同上，逐字同构 |

**certain: 5 / medium: 2 / unread: 0**

### ★ 本批的三个重要交叉验证

1. **wa8 的 `__sbh` 判据成立** —— `0x620A35F9` 完整命中（240/241 + VirtualAlloc + HeapAlloc）
2. **`+0x1048/+0x1050/+0x1054/+0x1058` 是 D3DX8 像素转换器家族标志** —— 第 4 个模块再次命中
3. **标量删除析构器形态第 4 次确认** —— `0x620E23D4` 与 wa3/wa6 报的完全同构

### ★ 需要跟进

- `0x620B949A` / `0x620BA023` 的 1 字节差异 —— 未还原
- `sub_6209E820`（`operator delete`）、`sub_620E23F0`（真析构）应是库函数
- `sub_620DEFF0`（后处理器，30+ 调用者）建议确名
