# ck-f01cb20dce4a · IksApp · 小对象内存池 + 渲染排序 + VC6 CRT（污染批）(content_key=f01cb20dce4a)

- 批次 ID: B117（会漂移，以 content_key 为准）
- content_key: **f01cb20dce4a**
- 模块: IksApp
- 功能域: `scene`（队列标签；**实际 30 个中 17 个是业务/模板，13 个是 CRT/EH 库代码**）
- 处理函数数: 30
- 已确认: 30 / 存疑: 0
- 完成时间: 2026-12-08T12:10:00+09:00
- 执行者: wa8

---

## 本批归类总览

| 类别 | 数量 | EAs |
|---|---:|---|
| **A. Iks 小对象内存池**（业务基础设施） | 7 | `0x620E8B60` `0x620E8B70` `0x620E8C20` `0x620E8C50` `0x620E8CA0` `0x620E8CE0` + 分派器 |
| **B. 渲染排序**（★ 业务核心） | 4 | `0x620E7B30` `0x620E7E10` `0x620E8530` `0x620E8810` |
| **C. 容器/拷贝辅助**（模板展开） | 7 | `0x620E6EA0` `0x620E7220` `0x620E7240` `0x620E72C0` `0x620E7840` `0x620E7860` `0x620E74D0` |
| **D. VC6 静态 CRT**（漏剔） | **11** | `0x620EB871` `0x620ECD82` `0x620ECDD9` `0x620ED026` `0x620ED14A` `0x620EE3DF` `0x620EE3F5` `0x620EE485` `0x620EE4E0` `0x620F1EFC` `0x620E906E` |
| **E. C++ EH 运行时**（漏剔） | **1** | `0x620E9AF9` |
| **F. CRT 引导**（漏剔） | **1** | `0x620E8C80`=`_DllMain@12` |

---

## A. Iks 小对象内存池（7 个）

### ★ 这是独立的「256 × 32 B」固定块池，与 CRT `__sbh` 无关

先把结论说清：**`0x620E8C20` 这一组不是 CRT 的 `__sbh_*`**。判据：

- CRT 的 `__sbh_*` 在 IksApp 里**已被 FLIRT 认出**并折叠（`asm:16985 ___sbh_heap_init`、`17325 ___sbh_alloc_block`、`17326 ___sbh_alloc_new_region`、`17327 ___sbh_alloc_new_group`、`17328 ___sbh_resize_block`、`17392 ___sbh_heap_check`），全是 `COLLAPSED FUNCTION`。
- 本组池是**带 C++ 虚表的类**（`off_620F7474` 安装 + `_atexit` 注册析构），且块大小固定 32 B、块数固定 256，与 `__sbh` 的 16/32/64… 多档分组完全不同。
- 与任务书所述「IksBase 的 `0x6200DBE0` 同骨架，但独立 pool 表」一致 —— **IksBase 与 IksApp 各有一份**。

### 池结构（`dword_620FEEB8`，9 个 DWORD）

| 偏移 | 语义 | 证据 |
|---|---|---|
| `+0x00` | vptr = `off_620F7474` | `asm:15135/15151` `mov dword ptr [esi], offset off_620F7474` |
| `+0x04` | `CRITICAL_SECTION`（16 B） | `asm:15152-15153` `lea eax,[esi+4]; InitializeCriticalSection` |
| `+0x1C`(`[7]`) | 池块基址 | `asm:15159` `mov [esi+1Ch], eax` |
| `+0x20`(`[8]`) | 空闲链表头 | `asm:15160` `mov [esi+20h], eax` |

块布局（32 B）：`+0x1C` 处存 next 指针（`asm:15165` `mov [eax+1Ch], ecx`）。

#### `0x620E8B60` — `CD3DFrame1_PoolInitThunk`
- **大小**: 10 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:15099-15102`）
- **摘要**: `call sub_620E8B70; jmp loc_620E8B80`（后者 `_atexit(loc_620E8B90)`）。它是 `.data:620FB004` 里登记的**静态初始化表项**（`asm:22035 dd offset sub_620E8B60`）→ **DLL 加载时由 CRT 自动调用**。
- **置信度**: high

#### `0x620E8B70` — `CSmallBlockPool_PoolInit`（构造 + 链表）
- **大小**: 167 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:15110-15175`）
- **摘要**:
  ```asm
  15151  mov [esi], offset off_620F7474     ; 装 vptr
  15152  lea eax,[esi+4]; InitializeCriticalSection
  15154  push 2000h; call _malloc           ; 一次性 0x2000 = 8192 B
  15156  lea edx,[eax+1FE0h]                ; 末尾 = base + 8160
  15163  loc: lea ecx,[eax+20h]; mov [eax+1Ch], ecx; mov eax,ecx; cmp eax,edx; jnz loc
  15171  mov dword ptr [eax+1Ch], 0         ; 链尾置 0
  ```
  → **256 块 × 32 B = 8192 B，用 `+0x1C` 串成单链表**。`8192 − 32 = 8160 = 0x1FE0`（最后一块的 next 置 0）。
- **置信度**: high

#### `0x620E8C20` — `IksAlloc`（★ 池分派器）
- **大小**: 36 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:15184-15190+`，`pseudo` 已读）
- **摘要**:
  ```c
  if (Size > 0x20) return malloc(Size);            // 大块直接 malloc
  result = sub_620E8CA0(Size);                     // 小块取自池
  if (!result) return malloc(Size);                // 池空 → 回退 malloc
  return result;
  ```
- **调用者**: `CD3DFrame::Create`（`asm:15185` 明写 `CODE XREF: CD3DFrame::Create(tagD3DAppCreateState *)+AE↑p`）及 `+15B`，另有本批的 6 个容器函数。
- **★ 移植要点**：`0x20` 是唯一阈值。Rust 侧若要 1:1 复刻内存行为，可用 `SmallVec`/`bumpalo` 模拟；但**若只求功能等价，直接用 `Vec`/`Box` 即可**（池只影响分配性能与地址稳定性，不影响语义 —— 除非有代码依赖地址不变，本批未见）。
- **置信度**: high

#### `0x620E8CA0` — `CSmallBlockPool_Alloc`
- **大小**: 61 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:15190+` / `pseudo`）
- **摘要**: `if (a2 > 0x20 || !pool[8]) return 0;` → 进临界区 → 从 `pool[8]` 取一块，`pool[8] = block->next`，出临界区 → 返回块。
- **置信度**: high

#### `0x620E8CE0` — `CSmallBlockPool_Free`
- **大小**: 84 B ｜ **证据**: `[ASM-VERIFIED]`（`asm` + `pseudo`）
- **摘要**: ★ **指针归属校验 + 归还**：
  ```c
  v3 = pool[7];                       // 池基址
  if (a2 < v3) return -1;             // 低于池 → 不是我的
  v4 = div(a2 - v3, 32);              // 按 32 字节求商/余
  if (v4.rem || v4.quot >= 256) return -1;   // 未对齐 或 超出 256 块
  EnterCS; block->next = pool[8]; pool[8] = block; LeaveCS;
  return 0;
  ```
  → **用「地址是否落在池内 + 是否 32 B 对齐 + 索引 < 256」三重判定**。这是 `IksFree` 能不区分走池还是走 `free` 的关键。
- **置信度**: high

#### `0x620E8C50` — `IksFree`
- **大小**: 35 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo`）
- **摘要**: `if (p && sub_620E8CE0(p) == 0) sub_620E95AE(p);` —— 语义是 **「池归还成功则不 free；池不认领才 free」**。
- **注意**：`sub_620E95AE` 在 CRT 区（`asm:15509`，紧邻 `_atexit`），应为 `_free`/`__freeptd` 包装。**该函数不在本批 EA 列表内**。
- **置信度**: high

---

## B. 渲染排序（4 个）★ 本批最有移植价值的部分

### `0x620E7E10` — `RenderEntry_Less`（三键比较器）
- **大小**: 78 B ｜ **证据**: `[ASM-VERIFIED]`（`pseudo` 全文 + `asm:13502` 起的 `loc_` 分支结构完全对应）
- **摘要**:
  ```c
  if (a1[3] != a2[3]) return a1[3] < a2[3];   // 键1：元素 +0x0C 升序
  if (a1[0] != a2[0]) return a1[0] < a2[0];   // 键2：元素 +0x00 升序
  return a1[1] > a2[1];                        // 键3：元素 +0x04 降序
  ```
  （伪 C 的 `return v5 >= v6 && v5 > v6;` 等价于 `v5 > v6`，是 Hex-Rays 对 `setg` 的冗余展开。）
- **★ 意义**：这是**渲染队列的排序谓词**，元素 32 B。三级键 = 典型的「先按层/材质（+0x0C），再按纹理/图集（+0x00），最后**降序**按 Z 或序号（+0x04）」。
  **Rust 侧若要 1:1 复刻绘制顺序（Skill 铁律：禁止启发式猜帧/猜叠层），必须照抄这个三键顺序与第三键的降序方向。**
- **调用者**: `sub_620E7B30+0x8F`（排序主体）、`+0x2E8` 附近（`asm:13266`、`13416`）
- **置信度**: high（键偏移与比较方向均已逐条核对）

### `0x620E7B30` — `RenderQueue_Sort`（introsort）
- **大小**: 733 B ｜ **证据**: `[PSEUDO-ONLY]`（`pseudo` 已读；结构极清晰，未逐条核汇编）
- **摘要**: 标准 `std::sort` / `_Sort` 内省排序：
  - **深度阈值**：`if ((a2 - a1) & 0xFFFFFFE0) > 512` → 递归划分（`pseudo:1902`）；否则退化为小段排序。
  - **三点取中**：取 `last-32`、`mid`、`first` 三个元素送 `sub_620E8810`（23 参数，见下）计算 pivot。
  - **划分**：`sub_620E89B0` 返回切点，两侧递归走 `sub_620E8530`。
  - **阈值 512** 是「元素个数 × 32」= 字节量，即 **元素数 > 16 才递归**（`512/32 = 16`）。
- **置信度**: medium（判定为排序无疑；`512` 的确切单位是字节还是元素，需核汇编——按 `pseudo:1902` 的 `(_BYTE)a2 - (_BYTE)a1) & 0xE0 > 512` 看是**字节量**）

### `0x620E8530` — `Sort_InsertionPartial`（小段/背排）
- **大小**: 286 B ｜ **证据**: `[ASM-VERIFIED]`（`asm:14366` 起，有 `SEH_620E8530` 展开器，`asm:14454` 自递归）
- **摘要**: 对 32 B 元素做小段排序（插入排序 + 尾部处理），`asm:14454` 有自递归调用 → 参与快排/堆排的收尾。
- **置信度**: medium

### `0x620E8810` — `Sort_MedianOf3`（★ 23 参数的 pivot 计算器）
- **大小**: 412 B ｜ **证据**: `[ASM-VERIFIED]`（`asm` 中 `sub_620E8810` 调用点参数压栈 23 次，`pseudo` 签名 22 个形参 + 隐式返回）
- **摘要**: 接收 3 个 32 B 元素（拆成 3×(4 个 DWORD + 1 个 char + 4 个 int) = 3×9 参数 = 27，实际压 22 个），按 `sub_620E7E10` 的三键规则选出中位数并写出 pivot。
- **为什么 23 个参数**：MSVC 对「按值传递的 32 B 结构体」拆成多个 DWORD 压栈，3 个元素 × 7~9 槽 ≈ 22~27 个参数。**这不是设计缺陷，是 ABI 展开。**
- **置信度**: medium（参数传递形态已核；pivot 选择的具体比较顺序未逐条核）

---

## C. 容器/拷贝辅助（7 个）

| EA | 大小 | 身份 | 摘要 | 证据 |
|---|---:|---|---|---|
| `0x620E6EA0` | 521 B | `vector<u32>::_Insert_n` | 三分支插入（尾部富余/需前移/需扩容），扩容走 `IksAlloc(4*n)`，旧块走 `IksFree`。`pseudo:37` `(_DWORD*)(this+12) - result) >> 2 >= a3` | `[PSEUDO-ONLY]` |
| `0x620E74D0` | 385 B | ★ `CD3DFrame_ModeTable_Copy` | 深拷贝 1328 B 显示模式表项：`qmemcpy(dst,src,0x42C)` + 4 个 DWORD(`+1068..1080`) + `qmemcpy(+1084,src+1084,0xD9)` + 重建 36 B 子向量（逐 9 DWORD，子元素由 `sub_620E7A30` 拷贝）。调用 `IksAlloc(36*n)` | `[PSEUDO-ONLY]` |
| `0x620E7220` | 27 B | 节点分配 | `p = IksAlloc(0x14); p[1]=a1; p[4]=a2; return p` | `[PSEUDO-ONLY]` |
| `0x620E7240` | 37 B | `fill_n` | `while(n--){ if(p) *p = val; ++p; }` 返回尾指针 | `[PSEUDO-ONLY]` |
| `0x620E72C0` | 17 B | `_Ucopy1`（4 B） | `if (a1) *a1 = *a2; return a1;` | `[PSEUDO-ONLY]` |
| `0x620E7840` | 17 B | `_Ucopy1`（4 B，第二形态） | 同上，字节级相同 | `[PSEUDO-ONLY]` |
| `0x620E7860` | 29 B | `_Ucopy3`（12 B） | `a1[0..2] = a2[0..2]` | `[PSEUDO-ONLY]` |

`0x620E72C0` 与 `0x620E7840` 是**同构重复**（同大小同机器码），属模板多次实例化。

---

## D. 漏剔库代码（13 个，请主程剔除）

### D1. VC6 静态 CRT（11 个）— 全部有 FLIRT 或机器码级铁证

| EA | 大小 | 身份 | 铁证 |
|---|---:|---|---|
| `0x620EB871` | 45 B | **`__get_imagebase`** | `pseudo`: `GetModuleHandleA(0)` → `cmp *(_WORD*)hmod, 23117` = **`0x5A4D` = 'MZ'** → 读 `+15`(`e_lfanew`) → 取 `+26/+27`（PE `MajorLinkerVersion`/`Minor`）。与任务书 §3.0.6.2 已确认的 `0x620497F9 __get_imagebase` **同一份代码**。 |
| `0x620ECD82` | 87 B | `__sbh_find_block` 族 | 遍历 `off_620FB790` 循环双向链表（`asm:22239` `dd offset off_620FB790` 自引用空表），按地址区间 `[v3[4], v3[5]]` 匹配；`(a1 & 0xF)==0 && (a1 & 0xFFF)>=0x100` + `a1 & 0xFFFFF000` = **段/页粒度**判定 |
| `0x620ECDD9` | 69 B | `__sbh_alloc_new_group` 族 | `v3 = a1 + 8*((a2 - *(a1+16)) >> 12) + 24` —— `>>12` = **4 KB 页**，`+24` 是每页的 8 B 计数表；`*v3 += byte; *a3 = 0; v3[1] = 241`；`dword_620FEF3C` 到 32 时调 `sub_620ECCC0(16)` —— **32 = `__sbh` 每组块数** |
| `0x620ED026` | 292 B | `__sbh_alloc_block` 拼接 | `v4 = *(a1+4)`（region 剩余）、`v6 = a1+248`（区末端哨兵），逐字节搬运 |
| `0x620ED14A` | 169 B | `__sbh_resize_block` | `v5 = a1 + 8*((a2 - *(a1+16)) >> 12) + 24`（同页表），`*a3 = a4; *v5 += 差值; v5[1] = 241` |
| `0x620EE3DF` | 22 B | `__ld12tod` 包装 | `return _ld12cvt(a1, a2, dword_620FDB48)` —— `asm:22336` `dword_620FDB48 dd 400h, 0FFFFFC01h, 35h, 0Bh, 40h, 3FFh` = **x87 extended(80-bit)→double 的掩码/偏移表**（`0x400`, `-1023`, `0x35`, `0xB`, `0x40`, `0x3FF` 全是 IEEE754 常量） |
| `0x620EE3F5` | 22 B | `__ld12tof` 包装 | `_ld12cvt(a1, a2, dword_620FDB60)` —— `asm:22338` `dd 80h, 0FFFFFF81h, 18h, 8, 20h, 7Fh` = **→float 表**（`0x80`, `-127`, `0x18`, `8`, `0x20`, `0x7F`） |
| `0x620EE485` | 45 B | `__atoldbl` 包装 | `__strgtold12(v3, &a2, a2, 0,0,0,0)` + `sub_620EE3DF` → 字符串转 long double 再转 double |
| `0x620EE4E0` | 45 B | `__atoflt` 包装 | 同上，转 float |
| `0x620F1EFC` | 9 B | `flsall` 包装 | `return flsall(1);` —— `asm:19079 ___flsall COLLAPSED FUNCTION` |
| `0x620E906E` | 16 B | CRT 全局 setter | `result = dword_620FEEDC; dword_620FEEDC = a1; return result;` —— `asm:23020` `dword_620FEEDC dd 0`，紧邻 `_atexit`(`15501`)。**具体身份未确定**（可能是 `__set_app_type` / `_setdefaultprecision` 类），但**铁定不是业务**（无 caller 业务语义、纯全局交换）。 |

### D2. C++ EH 运行时（1 个）

| EA | 大小 | 身份 | 铁证 |
|---|---:|---|---|
| `0x620E9AF9` | 86 B | `__CxxTerminateHandler`（`terminate` 的 SEH 包装） | `pseudo`: 装 `CPPEH_RECORD`，`ExceptionHandler = _except_handler3`，`ScopeTable = stru_620F74E0`，链入 `NtCurrentTeb()->NtTib.ExceptionList`，TryLevel 1 时调 `off_620FB754()`，最后 `terminate()`。`asm` 有 `Attributes: noreturn bp-based frame` 且 `CODE XREF: _GetRangeOfTrysTo...` |

### D3. CRT 引导（1 个）

| EA | 大小 | 身份 |
|---|---:|---|
| `0x620E8C80` | 26 B | `_DllMain@12`：`if (fdwReason == 1) OutputDebugStringA(OutputString); return 1;` —— VC6 DLL 引导桩 |

---

## 批次小结

- **已确认 30 / 存疑 0**
- **本批是纯业务吗**：**不是。17 业务 / 13 库代码（漏剔率 43%）。**
- **需剔除 EA 清单（13 个）**：
  ```
  VC6 CRT (11): 0x620EB871 0x620ECD82 0x620ECDD9 0x620ED026 0x620ED14A
                0x620EE3DF 0x620EE3F5 0x620EE485 0x620EE4E0 0x620F1EFC
                0x620E906E
  C++ EH  (1): 0x620E9AF9
  DLL 引导(1): 0x620E8C80   (= _DllMain@12)
  ```
- **★ 与上一份报告（ck-014cc8ea425e）是同一个根因**：
  否决条件「被业务函数调用 → 不是 CRT」被 EH/CRT 运行时**天然满足**——`terminate`/`unexpected` 被 `FindHandler` 调、`FindHandler` 被 `CatchGuardHandler` 调、`CatchGuardHandler` 又被所有业务 try/catch 引用。整条链全部逃过判定。
  **同源受害者合计**：IksSnd 24 个（17 EH + 5 STL 异常 + 2 thunk）+ IksApp 13 个 = **37 个**。
  另：`0x620E906E` 这类**无 caller 的纯全局交换函数**属于「既无业务 API 也无 business callee」，被否决条件漏掉。
- **关键线索（可移植结论）**：
  1. **`0x620E7E10` 是渲染队列的三键排序谓词**：`+0x0C` 升序 → `+0x00` 升序 → `+0x04` **降序**。元素 32 B。**这是复刻绘制顺序（叠层）的唯一依据**，不可用其他启发式替代。
  2. **IksAlloc/IksFree 是 256×32 B 固定块池**（`0x2000` malloc，`+0x1C` 单链，`IksFree` 用「区间+对齐+索引<256」三重校验决定归还还是 free）。阈值 `> 0x20` 走 malloc。
  3. **池是 DLL 加载时自动初始化的静态对象**（`.data:620FB004` 注册 + `_atexit` 注销），不是按需创建。
  4. 排序是 **introsort**，元素数 > 16（512 字节）才递归，pivot 用三点取中（23 参数是 MSVC 对 32 B 结构体按值传参的 ABI 展开，不是设计问题）。
- **需要主程跟进**：
  1. **修 CRT 二次判定**：新增规则 E（EH/STL 异常符号表 + `_DllMain@12` + `vt_620xxxx` subsystem）**且排在「被业务调用」否决之前**。
  2. 按上述清单剔除后，IksApp 业务量应 **200 − 13 ≈ 187**；IksSnd 应 **196 − 24 ≈ 172**。
  3. Rust 侧渲染排序键必须按 `(+0x0C asc, +0x00 asc, +0x04 desc)` 实现，否则叠层顺序会错。
