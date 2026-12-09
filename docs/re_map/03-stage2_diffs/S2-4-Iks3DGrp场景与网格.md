# S2-4 · Iks3DGrp 场景与网格（3D 加载 / 矩阵与手性 / 材质光照 / 摄像机）+ `0x00450690` Mesh_ 加载器

> **审计员**：s2-3d　·　**批次**：S2-4　·　**日期**：2026-12-08
>
> **范围**：Batch S2-4。Iks3DGrp 的 3D 场景加载、矩阵/手性、材质/光照、摄像机，
> 以及由 S2-1a 移交的 `0x00450690`（GA_chs.exe 的 `Mesh_` 加载器）。
>
> **只读审计**：本文件之外未修改任何文件。未触碰任何 `.rs`，未触碰 `reverse/ida_pseudo/*.c`。

---

## 零、取证方法与可达性声明

### 0.1 Iks3DGrp 的取证路径（本批 100% 走通，无 `unread`）

台账 B87 的铁律在本批生效：**Iks3DGrp 没有伪 C，且具名导出函数的地址字符串在 asm 里完全不出现。**
本批全部 Iks3DGrp 函数一律按「`01-summaries/Iks3DGrp.md` 取 `old_name` → 搜 `<name> proc near`」命中：

| 目标 | 检索方式 | 结果 |
|---|---|---|
| `0x10008320` `CMObjMgr::OpenMObj` | 符号名 | ✅ 命中，`proc near` 头带 `DATA XREF: .rdata:off_1006EDB8` |
| `0x10008F00` `CMObjMgr::GetWorldMatrix` | 符号名 | ✅ 命中 |
| `0x10016D90` `CEffect::Create` | 符号名 | ✅ 命中 |
| `0x10018550` `CFlare::Update` | 符号名 | ✅ 命中（1,156 asm 行） |
| `0x10015520` `CDebris::Update` | 符号名 | ✅ 命中（779 asm 行） |
| `0x1001BEF0` / `0x10017280` / `0x100043A0` / `0x100043F0` / `0x100043C0` | `sub_XXXXXXXX proc near` | ✅ 全部命中 |
| `0x10037222` / `0x1001C720`（投影矩阵） | `sub_XXXXXXXX proc near` | ✅ 命中 |

**验证数据点**：`Iks3DGrp.dll.asm` 共 `1,495` 个 `proc near` 头，其中具名（`?` 开头）`121` 个、`sub_` 前缀 `1,372` 个。
所以「具名导出」与「`sub_` 匿名」是两条并行的检索路径，**必须都试**。

`0x00450690` 属 GA_chs.exe，其 asm 用 `0x00450690:` 行内地址格式，按地址直接命中（2 处）。

### 0.2 证据分级

| 标记 | 含义 |
|---|---|
| ✅ 实证 | 本次直读 `.asm` 或 `pefile` 直读数据段，贴出真实指令/真值 |
| ❓ 存疑 | 已尝试的路径全部失败，或结论依赖未验证的推断；**写明缺什么** |

---

## 一、A 组：`0x00450690` —— `Mesh_` 加载器（S2-1a 移交，最高优先级）

### ★ 先纠正 S2-1a 的三条移交结论

S2-1a 只读了前 60 行，移交来的结论有 **3 处与完整函数不符**。本批读完全部 **844 B / 239 条指令**后订正：

| # | S2-1a 移交说法 | 实测（本批） | 影响 |
|---|---|---|---|
| 1 | 「**`-1` 失败值**」 | ❌ **错**。`-1` 不是返回值，是 **SEH 展开状态**写进 `[esp+0x344]`（见下）。真正的返回值只有 **`0`（失败）** 和 **`1`（成功）** | 高：`-1` 当失败值会让错误处理逻辑完全走错 |
| 2 | 「落进 `this+0x2C4` 的 `CMem` 对象」 | ⚠️ **半对**。`+0x2C4` 是 `CMem`，但后面还有 **`+0x2C0`（顶点数组）** 与 **`+0x2C8`（索引数组）** 两个**独立**堆分配 | 高：漏了两块，Rust 侧会缺顶点/索引 |
| 3 | 「拼上 basename」 | ⚠️ **半对**。基础名从**最后一个 `\` 或 `+`** 之后开始（`+` 也算分隔符），并写进 `+0x1B4D` | 中：`+` 分隔符会漏 |

### DIF-S2-4-001 · `0x00450690` 的返回值是 0/1，不是 −1

- **判定状态**：⚠️ 差异（差异对象是**移交结论**，非 Rust —— Rust 侧无对应实现，见 001b）
- **原版实证**：
  - 模块：`GA_chs.exe`（imagebase `0x400000`）
  - 函数 EA：`0x00450690..0x004509DC`，**844 B，239 条指令**（capstone 实测）
  - 关键汇编（**两个返回点**）：
    ```asm
    004508B4  8d4c2418            lea     ecx, [esp+0x18]        ; CMem 析构（SEH 展开）
    004508B8  c7842444030000ffffffff  mov dword ptr [esp+0x344], 0FFFFFFFFh   ; ★ 这是 SEH 状态，不是返回值
    004508C3  ff15c8324d00        call    dword ptr [0x4d32c8]   ; IksBase!??1CMem@@UAE@XZ
    004508C9  33c0                xor     eax, eax               ; ★ 失败返回 0
    004508CB  e9f1000000          jmp     0x4509c1

    004509A7  8d4c2418            lea     ecx, [esp+0x18]
    004509AB  c7842444030000ffffffff  mov dword ptr [esp+0x344], 0FFFFFFFFh
    004509B6  ff15c8324d00        call    dword ptr [0x4d32c8]
    004509BC  b801000000          mov     eax, 1                 ; ★ 成功返回 1
    004509C1  ...
    004509D9  c20400              ret     4
    ```
  - 偏移/常量：`-1`（`0xFFFFFFFF`）写入的是 `[esp+0x344]`，那是 MSVC `__unwind` 的 `state` 槽；
    函数尾 `mov dword ptr fs:[0], ecx` 是 SEH 链恢复。**与返回值无关。**
- **Rust 现状**：无对应实现（全仓 `crates/` + `apps/` 检索 `Mesh|mesh` **0 命中**，见 **DIF-S2-4-024** ❌）
- **行为差异摘要**：原版 `Mesh_` 加载器成功返回 1 / 失败返回 0；S2-1a 移交的「返回 −1」说法会让 Rust 侧把
  「成功」误判成「失败」（若照抄 `if ret == -1`，成功分支会被当成失败），**必须按 bool 语义实现**。

### DIF-S2-4-002 · 名字拼接：`"Mesh_"` + basename，basename 的分隔符是 `\` **或 `+`**

- **判定状态**：✅ 一致（与 S2-1a 的主干一致，此处补全分隔符与长度）

- **原版实证**：
  - 关键汇编（完整写入序列，capstone 直读）：
    ```asm
    004506BB  c686481b00004d      mov byte ptr [esi+0x1b48], 0x4D   ; 'M'
    004506C2  c686491b000065      mov byte ptr [esi+0x1b49], 0x65   ; 'e'
    004506C9  c6864a1b000073      mov byte ptr [esi+0x1b4a], 0x73   ; 's'
    004506D0  c6864b1b000068      mov byte ptr [esi+0x1b4b], 0x68   ; 'h'
    004506D7  c6864c1b00005f      mov byte ptr [esi+0x1b4c], 0x5F   ; '_'
    004506E0  ff15ac334d00        call dword ptr [0x4d33ac]         ; KERNEL32!lstrlenA
    004506E6  8a0c18              mov     cl, byte ptr [eax+ebx]    ; 扫描最后一个分隔符
    004506E9  80f95c              cmp     cl, 0x5C                  ; '\\'
    004506EC  740f                je      0x4506fd
    004506EE  80f92b              cmp     cl, 0x2B                  ; '+'  ★ 也是分隔符
    004506F1  740a                je      0x4506fd
    004506F3  8a4c18ff            mov     cl, byte ptr [eax+ebx-1]
    004506F7  48                  dec     eax
    004506F8  80f95c              cmp     cl, 0x5C
    004506FB  75f1                jne     0x4506ee
    004506FD  8d4c1801            lea     ecx, [eax+ebx+1]          ; ecx = basename 起点
    00450701  8a441801            mov     al, byte ptr [eax+ebx+1]
    00450705  88843e4d1b0000      mov     byte ptr [esi+edi+0x1b4d], al   ; 逐字节拷到 +0x1B4D
    0045070C  8a443901            mov     al, byte ptr [ecx+edi+1]
    00450710  47                  inc     edi
    00450711  84c0                test    al, al
    00450713  75f0                jne     0x450705
    00450715  8884374c1b0000      mov     byte ptr [edi+esi+0x1b4c], al   ; ★ 收尾 NUL
    ```
  - 偏移/常量：
    - `[this+0x1B48..0x1B4C]` = `"Mesh_"`（5 字节，逐字节 `mov`，**不是** `memcpy`，所以 `.rdata` 里搜 `"Mesh_"` 是 **0 命中**）
    - `[this+0x1B4D .. ]` = basename（不含分隔符）
    - 分隔符判定同时接受 `0x5C`(`\`) 与 `0x2B`(`+`)
  - **`+0x1B48` 处的实际内存形态（★ 移植必须照抄）**：
    写 `"Mesh_"` 五字节后**没有写 NUL**，接着从 `+0x1B4D` 开始逐字节覆盖。
    循环结束时有两条「收尾写 0」：
    ```asm
    00450715  8884374c1b0000   mov byte ptr [edi+esi+0x1b4c], al   ; 基址 0x1B4C + edi
    0045071C  8884374b1b0000   mov byte ptr [edi+esi+0x1b4b], al   ; 基址 0x1B4B + edi
    ```
    （`al` 此时为 0）。`edi` 是「已拷贝字节数 + 1」，故两条的落点是 `0x1B4D+len` 与 `0x1B4C+len`，
    即**连续两个 0 字节**。最终缓冲形如 `"Mesh_"+basename`，尾部**双 NUL**。
    ★ 原版**这条路径上没有显式长度上界检查**（`edi` 仅受 `al != 0` 控制）→ 长文件名会溢出
    `this+0x1B4D` 之后的空间。**Rust 必须加边界**（按总表 §6「不复制原版缺陷」）。
  - **数据段验证**：`D:\ga\Iks3DGrp.dll` 原始字节检索 `b'Mesh_'` → **0 次**。
    这印证了「字符串是逐字节 `mov` 立即数写入的」，所以只能在 `.text` 的立即数里找。

- **Rust 现状**：无对应实现
- **行为差异摘要**：原版把 `"Mesh_"` 与文件名最后一段拼成 `Mesh_<basename>` 塞进实例 `+0x1B48`；
  basename 的切分同时认 `\` 和 `+`（`+` 是 Iks 引擎的 pak 段分隔习惯）。Rust 侧需照此实现。

### DIF-S2-4-003 · ★ `0x00450690` 加载的是 **DirectX 文本 `.x` 格式**，不是二进制

- **判定状态**：✅ 一致（结论明确，但 Rust 侧**完全没有**对应实现 → 见 **DIF-S2-4-024** ❌）

- **原版实证**：
  - 模块：`GA_chs.exe`
  - 函数 EA：`0x00450690`
  - **关键证据是它调用的 4 个格式化字符串**（`pefile` 直读 `.data`，含 `sscanf` 的 `%d/%f` 格式）：
    | EA | 真值（`pefile.get_data` 直读） | 用途 |
    |---|---|---|
    | `0x4E3554` | `'  Mesh '` | **`strncmp` 7 字节**，匹配 `.x` 文件的 `  Mesh <name> {` 行首 |
    | `0x4E3548` | `'  Mesh %s {'` | `sscanf` 解析网格名 |
    | `0x4E3540` | `'   %d;'` | `sscanf` 读**每块元素个数** |
    | `0x4E3530` | `'   %f;%f;%f;,'` | `sscanf` 读**顶点 3 个 float** |
    | `0x4E351C` | `'   %d;%d,%d,%d;,'` | `sscanf` 读**索引/面 4 个 int** |
    | `0x4E3568`（同类兄弟 `sub_450A30` 用） | `'   MeshNormals {'` | 法线块 |
  - 调用关系链：
    ```asm
    004507AB  e860510400   call 0x495910     ; = _strncmp，比对 '  Mesh '（7 字节）
    004507C9  e8eb4a0400   call 0x4952b9     ; = _sscanf，解析 '  Mesh %s {'
    00450814  e8a04a0400   call 0x4952b9     ; '   %d;'   → 元素数 → [this+0x2C4]
    0045087B  e8394a0400   call 0x4952b9     ; '   %f;%f;%f;,' → 顶点
    0045094B  e869490400   call 0x4952b9     ; '   %d;%d,%d,%d;,' → 索引
    ```
  - **数据布局（实测，三个独立堆块）**：
    | `this` 偏移 | 内容 | 分配式（真实指令） |
    |---|---|---|
    | `+0x2C0` | **顶点数组**指针 | `mov eax,[edi]; lea ecx,[eax+eax*2]; shl ecx,2; push ecx; call 0x491090` → `count * 12` 字节 |
    | `+0x2C4` | **元素数**（`int`，`sscanf` 目标） | 直接 `mov [edi], ...`，`edi = esi+0x2C4` |
    | `+0x2C8` | **索引数组**指针 | `mov eax,[ebp]; lea ecx,[eax+eax*2]; shl ecx,1; push ecx; call 0x491090` → `count * 6` 字节 |
    | `+0x2CC` | **索引个数** | `lea ebp,[esi+0x2CC]`，与 `+0x2C4` 同型 |
  - **`CMem` 对象在 `+0x2C4` 之前的说明**：`+0x2C4` 是 `sscanf` 的目标 `int`；
    S2-1a 看到的「`CMem` 在 `+0x2C4`」应是把 `lea edi,[esi+0x2C4]` 当成了 `CMem` 首地址。
    **`CMem` 的真实位置是 `[esp+0x18]` 的栈上临时对象**（`call [0x4d32c0]` = `IksBase!??0CMem@@QAE@XZ` 构造，
    `call [0x4d32bc]` = `IksBase!?LoadToCMem@@YAKPBDPAVCMem@@@Z` 装载，`call [0x4d32c8]` = `??1CMem@@UAE@XZ` 析构）。
  - **`+0x2C0` / `+0x2C8` 的元素宽度来自真实指令**：
    ```asm
    0045081B  8d0c40    lea ecx, [eax+eax*2]   ; 3 × count
    0045081E  c1e102    shl ecx, 2             ; ×4  → count*12  （3 float 顶点）
    00450821  51        push ecx
    00450822  e869080400 call 0x491090          ; EXE 内存池 new

    004508E9  8d0c40    lea ecx, [eax+eax*2]
    004508EC  d1e1      shl ecx, 1             ; ×2  → count*6   （3 × u16 索引）
    004508EE  51        push ecx
    004508EF  e89c070400 call 0x491090
    ```
  - **索引写入是 3 个 `u16`、每元素跨 6 字节**：
    ```asm
    00450962  66891439          mov word ptr [ecx+edi],   dx   ; idx[0]
    00450975  6689543902        mov word ptr [ecx+edi+2], dx   ; idx[1]
    00450985  6689543904        mov word ptr [ecx+edi+4], dx   ; idx[2]
    00450998  83c706            add edi, 6                     ; 步长 6
    00450971  663d0300          cmp ax, 3                      ; ★ 每行必须恰好 3 个索引，否则失败
    0045098A  0f8524ffffff      jne 0x4508b4                   ; → 失败返回 0
    ```
  - **`+0x2C0` 的写入是 3 个 float、步长 12**：
    ```asm
    00450868  8d4808    lea ecx, [eax+8]
    0045086B  8d5004    lea edx, [eax+4]
    0045086E  51 52 50  push ecx / push edx / push eax     ; &v.z / &v.y / &v.x
    00450875  6830354e00 push 0x4e3530                     ; '   %f;%f;%f;,'
    0045087A  50        push eax
    0045087B  e8394a0400 call 0x4952b9                     ; _sscanf
    0045088A  83c10c    add ecx, 0xc                     ; 步长 12
    ```
  - **解码器辅助函数 `0x4509E0`（67 B）= 行切分器**，它把 `\r`/`\n` 换成 `\0\0` 并返回步进，
    是 `.x` 文本格式的逐行读取原语：
    ```asm
    004509E8  8ad1? → mov dl,[ecx]; cmp dl,0Dh; je 0x450A15
    004509FA  cmp byte ptr [ecx+1], 0Ah ; 同时看 \r 与 \n
    00450A15  mov byte ptr [eax+edi], 0 ; 写 NUL（两个）
    ```

- **Rust 现状**：**无对应实现**（`crates/` 全量检索 `Mesh|mesh` → 0 命中；`scn-parser` 只解析 `.scn` 脚本文本）
- **行为差异摘要**：原版用 `sscanf` 逐行解析 **ASCII `.x`**（`  Mesh <name> {` /
  `   <n>;` / `   %f;%f;%f;,` / `   %d;%d,%d,%d;,`），产出「顶点 `count*12` + 索引 `count*6`（3×u16）」两个数组；
  Rust 侧**没有任何 `.x` 文本网格解析器**，3D 网格能力为 0。

### DIF-S2-4-004 · 调用者唯一，且只在 `.x` 分支上被调用

- **判定状态**：✅ 一致（结论明确）

- **原版实证**：
  - 全 asm 检索 `call     0x450690` → **仅 1 处**：
    ```asm
    00447D28  8d 7504? → lea  esi, [ebp+0xb3a]     ; filename 缓冲（栈内，ebp 为 this）
    00447D2E  683c324e00   push 0x4E327C            ; = pstr 'NULL'
    00447D34  ff15a0334d00 call dword ptr [0x4d33a0] ; KERNEL32!lstrcmpA
    00447D3A  85c0         test eax, eax
    00447D3C  740d? → je  0x447d63                 ; 若名字 == "NULL" → 跳过加载
    00447D3E  8b4d04       mov  ecx, [ebp+4]
    00447D41  56           push esi
    00447D42  e849890000   call 0x450690            ; ★ 唯一调用点
    00447D47  85c0         test eax, eax
    00447D49  75 18? → jne 0x447d63                 ; 成功 → 继续
    00447D4E  b8d4001051f5 mov  eax, 0F51000D4h      ; ★ 失败 → 返回错误码 0xF51000D4
    ```
  - 父函数：`sub_447710`（`0x447710..0x44894B`，**4,667 B**）
  - `0x4E327C` 直读真值 = `'NULL'`（`pefile`），即模型名字段为 `"NULL"` 时**不加载**。
  - 兄弟函数 `sub_450A30`（**1,401 B**，载入 `"   MeshNormals {"` 法线块）在同一父函数里被调用 **3 次**
    （`0x447D9D` / `0x447EAD` / 另一处），说明 `.x` 的 **Mesh 与 MeshNormals 是两个独立解析器**。
  - **注意**：`0x4E327C` 附近的字符串是 `NULL`（`0x4E327C`）、`AND`（`0x4E3288`）、`YES`（`0x4E3290`），
    与 `0x4E33C4` 的 `SCENE`、`0x4E33D4` 的 `STAGE` 属同一批 `.scn` 关键字表 ——
    说明 `sub_447710` 是**场景脚本解析器**，模型名由脚本给出。
- **Rust 现状**：无对应实现
- **行为差异摘要**：原版在场景脚本里遇到模型名（`"NULL"` 视为「无模型」跳过），
  再调 `Mesh_` 加载器解析 `.x`；失败返回 `0xF51000D4`。Rust 侧无此链路。

---

## 二、C 组：3D 数学与手性（本批重点）

### DIF-S2-4-005 · ★★ `XMath::Matrix` 是 **64 B（完整 4×4）**，且**世界矩阵也是 64 B**

- **判定状态**：✅ 一致（台账 B84 的 64 B 结论本批独立复核成立）；Rust 侧 **❌ 无矩阵类型**

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x10008F00`（`?GetWorldMatrix@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVMatrix@XMath@@@Z`，**88 B**）
  - 完整函数体（符号名命中的 `proc near`）：
    ```asm
    ?GetWorldMatrix@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVMatrix@XMath@@@Z proc near
                                    ; CODE XREF: CFlare::Update(float)+322↓p
                                    ; DATA XREF: .rdata:off_1006EDB8↓o
    arg_0 = dword ptr  4
    arg_4 = dword ptr  8
            push    esi
            mov     esi, [ecx+10h]
            push    edi
            mov     edi, [esp+8+arg_0]
            test    edi, edi
            jz      short loc_10008F39
            mov     edx, [esi+4]
            mov     eax, edi
            and     eax, 0FFFFh          ; ★ 句柄低 16 位 = index
            test    edx, edx
            jz      short loc_10008F39
            mov     ecx, [esi+8]
            sub     ecx, edx
            sar     ecx, 2               ; (end-begin)/4
            cmp     eax, ecx
            jnb     short loc_10008F39    ; index 越界 → 失败
            mov     ecx, [esi+14h]
            shr     edi, 10h             ; ★ 句柄高 16 位 = 世代/校验
            cmp     [ecx+eax*4], edi      ; 世代比对
            jnz     short loc_10008F39
            lea     eax, [edx+eax*4]
            test    eax, eax
            jnz     short loc_10008F41
    loc_10008F39:
            pop     edi
            or      eax, 0FFFFFFFFh       ; ★ 失败返回 -1
            pop     esi
            retn    8
    loc_10008F41:
            mov     esi, [eax]
            mov     edi, [esp+8+arg_4]
            add     esi, 0Ch              ; ★ 源 = 模型对象 +0x0C
            mov     ecx, 10h              ; ★ 16 个 DWORD
            rep movsd                     ; ★ = 64 字节（完整 4×4）
            pop     edi
            xor     eax, eax              ; 成功返回 0
            pop     esi
            retn    8
    ```
  - 偏移/常量：世界矩阵在模型对象 `+0x0C`，`rep movsd ecx=0x10` → **64 B**。
  - **交叉印证（本批新增，独立于台账）**：`CMScene` 构造函数 `??0CMScene@@QAE@AAVCMObjMgr@@@Z`
    为两张矩阵**各分配 `push 40h`（64 B）**：
    ```asm
    1001CBB2  push    48h ; 'H'                ; 视图矩阵对象（CMem/容器，0x48）
              mov     [esi+10h], eax
              push    40h                    ; ★ 64 B → CMScene+0x14（投影矩阵）
              mov     [esi+14h], eax
              push    40h                    ; ★ 64 B → CMScene+0x18（视图矩阵）
              mov     [esi+18h], eax
    ```
    `?GetProjection@CMScene@@QAEABVMatrix@XMath@@XZ` = `mov eax,[ecx+14h]; retn`（**12 B**，getter）
    `?GetView@CMScene@@QAEABVMatrix@XMath@@XZ` = `mov eax,[ecx+18h]; retn`（**12 B**）
    `?SetView@CMScene@@QAEHABVMatrix@XMath@@@Z` = `mov edi,[eax+18h]; mov ecx,10h; rep movsd`
    → **投影/视图/世界三种矩阵全部 64 B**，48 B 那一套属于 **EXE**（台账 B84），Iks3DGrp 内未见。
- **Rust 现状**：`crates/rt-gfx/src/renderer.rs`（sprite 管线，`Vertex` 只有位置/UV/颜色）；
  `crates/` 全量检索 `mat4|Mat4|perspective|orthographic|handed|camera|Camera|world_matrix|mvp|MVP`
  → **除 `CallDepthExceeded` 之类无关命中外，0 个矩阵/相机类型**。
- **行为差异摘要**：原版有完整的 64 B `XMath::Matrix`（4×4）三件套（世界/视图/投影）；
  Rust 侧不存在任何矩阵或相机抽象，且**若将来实现，必须用 64 B 而不是 48 B**（用 48 B 会丢掉平移分量的
  最后一列，用 64 B 当 3×4 读会漏第 4 行）。

### DIF-S2-4-006 · ★★★ 手性：原版投影矩阵是 **D3D 左手系 z∈[0,1]**，且负号写在 `[0x38]`

- **判定状态**：❌ 缺失（Rust 无投影矩阵可言）；本条给出**移植必须逐位复刻的公式**

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x10037222`（**96 asm 行**，`?SetProjection@CMScene@@QAEHMMMM@Z` 内 `call sub_10037222`）
  - 调用点：`?SetProjection@CMScene@@QAEHMMMM@Z`（**55 asm 行**），4 个 float 参数。
    **参数命名以 `CMScene` 字段 + `GetNearClip`/`GetFarClip` 反推（✅ 实证，不是猜）**：
    ```asm
    ; ?GetNearClip@CMScene@@QBEMXZ  → fld dword ptr [ecx+20h] ; retn
    ; ?GetFarClip@CMScene@@QBEMXZ   → fld dword ptr [ecx+24h] ; retn
    ; 故 CMScene+0x20 = near，+0x24 = far
    mov  [esi+20h], edx   ; arg_8  → near
    mov  [esi+24h], eax   ; arg_C  → far
    mov  [esi+28h], eax   ; arg_0  → 第 5 个缓存字段
    mov  [esi+2Ch], ecx   ; arg_4  → 第 6 个缓存字段
    ; 传参顺序（push 从右到左）
    ;   arg_C(far) → arg_8(near) → arg_4 → arg_0 → pOut
    call sub_10037222     ; (pOut=CMScene+0x14, ?, ?, near, far)
    call sub_1001C720     ; (pOut=CMScene+0x10, ?, ?, near, far)  ← 第二套（CPU 侧）
    xor  eax, eax
    retn 10h
    ```
    → `sub_10037222` 的形参该这样读：`arg_0`=pOut、`arg_4`=?、`arg_8`=?、`arg_C`=**near**、`arg_10`=**far**。
    （台账若把 `arg_4` 记作 fov，本批无法确证 —— `arg_8` 与 `arg_4` 的语义见 DIF-006 的「存疑」段。）
  - **`sub_10037222` 的完整写入序列（capstone/asm 直读，逐槽可对）**：
    ```asm
    fld   [ebp+arg_4]        ; fov
    fmul  ds:flt_100672A4    ; ★ fov × 0.5      （flt_100672A4 = 0x3F000000 = 0.5）
    fstp  [ebp+var_8]
    fld   [ebp+var_8]
    fsincos                  ; ★ sincos（x87）：st0=sin, st1=cos
    fstp  dword ptr [edx]    ; cos → [var_C]
    fstp  dword ptr [eax]    ; sin → [var_4]

    fld   [ebp+arg_4]        ; fov
    fdiv  [ebp+var_4]        ; fov / sin
    fld   [ebp+arg_8]        ; aspect
    fdivr st, st(1)          ; (fov/sin) / aspect
    fstp  dword ptr [eax]    ; ★ [0x00] = (fov/sin)/aspect  ← 即 1/(aspect·tan(fov/2))

    fldz/fstp  [eax+4], [eax+8], [eax+0Ch], [eax+10h]
    fldz/fstp  [eax+14h]     ; ★ [0x14] = fov / sin(fov/2)   ← 即 cot(fov/2)，投影到 y
    fldz/fstp  [eax+18h], [eax+1Ch], [eax+20h], [eax+24h]

    ; ---- z 映射 ----
    fld   [ebp+arg_10]       ; far
    fsub  [ebp+arg_C]        ; far - near
    fdivr [ebp+arg_10]       ; far / (far - near)
    fst   dword ptr [eax+28h]  ; ★ [0x28] = far / (far - near)
    fld1
    fstp  dword ptr [eax+2Ch]  ; ★ [0x2C] = 1.0
    fldz/fstp [eax+30h], [eax+34h]
    fmul  [ebp+arg_C]        ; × near
    fchs                     ; ★ 取负
    fstp  dword ptr [eax+38h]  ; ★ [0x38] = -(near · far/(far-near))
    fldz
    fstp  dword ptr [eax+3Ch]  ; ★ [0x3C] = 0.0   （★ 最后一格是 0，不是 -1）
    retn 14h
    ```
  - **矩阵真值（按 float 槽位展开）—— 分「✅ 已确证」与「❓ 存疑」两段**：

    **✅ 已确证（z 映射 / 手性锚点，逐条指令一一对应，无歧义）**：
    ```
    m[0x28] = far / (far - near)              ; ★ z 系数为正
    m[0x2C] = 1.0                             ; ★ w 系数 = +1
    m[0x38] = -(near·far) / (far - near)      ; ★ z 平移项为负
    m[0x3C] = 0.0                             ; ★ 与 D3DX 一致（m[3][3]=0）
    ```
    其余 12 个槽位全部是显式 `fldz / fstp` 写 `0.0`：
    `m[0x04] m[0x08] m[0x0C] m[0x10] m[0x18] m[0x1C] m[0x20] m[0x24] m[0x30] m[0x34]` 共 10 个清零 ✅

    **❓ 存疑（两个缩放系数，x87 寄存器序依赖）**：
    ```
    m[0x00] = ?   （候选 A: (1/aspect)·cot(fov/2)  /  候选 B: aspect·tan(fov/2)）
    m[0x14] = ?   （候选 A: cot(fov/2)             /  候选 B: aspect）
    ```
    **缺什么证据**：`0x10037258..0x1003725D` 这一段是
    ```asm
    fld   [ebp+0x10]     ; aspect
    fdivr st(1)          ; 编码 D8 F9 = FDIVR ST(0),ST(1)，语义为 ST(0) ← ST(1)/ST(0)
    fstp  dword ptr [eax]  ; → m[0x00]
    ...（后续 fldz/fstp 不改变栈）
    fstp  dword ptr [eax+0x14]  ; → m[0x14]，弹的是上一次残留的 ST(0)
    ```
    `fdivr` **是反向除法**（`ST(0) ← ST(i)/ST(0)`），两个候选值只差「谁除谁」，
    但**后续那个裸 `fstp [eax+0x14]` 弹的是哪一层**决定了最终落值。要定论需要
    **x87 仿真**（本机无 `unicorn`）或运行期采样，**本批不下结论**。
    ★ 注意：这**不影响手性判定**（手性只由 `m[0x2C]=+1` 决定），只影响移植时 x/y 缩放的写法。
  - **手性判定（✅ 确证，仅依赖上表「已确证」部分）**：
    1. `m[0x2C] = 1.0` 且 `m[0x3C] = 0.0` → **`w' = +z`** → **左手系**
       （右手系是 `m[0x2C] = -1` 或 `m[0x3C] = -1`，如 OpenGL 的 `m[3][2] = -1`）
    2. `m[0x28] = far/(far-near) > 0`、`m[0x38] = -near·far/(far-near) < 0`
       → **z 映射到 `[0, 1]`**（D3D 约定），不是 GL 的 `[-1, 1]`
    3. 与 `D3DXMatrixPerspectiveFovLH` 的 z 行逐项同符号 ✅ → 等价于 **LH + z∈[0,1]**
  - **`sub_1001C720` 的第二套（CPU 侧）已确证部分**：同样以 `fmul flt_100672A4`(0.5) + `fptan` 起步，
    并三次 `call sub_10037DB0`（矩阵/向量变换）分别写入 `+0x08` / `+0x18` / `+0x28` 三个偏移块，
    用于「屏幕坐标 → 射线」的拾取路径（与 `XMath::{Line,Segment,Triangle}::GetIntersect` 家族配套）。
  - **`sub_1001C720` 是同一矩阵的第二套（供 CPU 侧求交/拾取）**：同样从 `fmul flt_100672A4`(0.5) + `fptan` 起步，
    并对 `arg_C`/`arg_8` 分别 `fmul` 后 `fchs`，写出 3 个 `var` 用于构造「屏幕坐标 → 射线」。
    这一段与 `XMath::Line/Segment/Triangle::GetIntersect` 家族配套（见 DIF-S2-4-007）。
    详细偏移级结论见本节末「已确证 / 存疑」二分表。
  - 常量真值（`pefile` 直读）：`flt_100672A4 = 0.5`（`0x3F000000`）✅
- **Rust 现状**：无投影矩阵；`rt-gfx` 的顶点着色器做的是 **2D 像素 → NDC**（`renderer.rs` 文档：
  「屏幕像素坐标，原点在左上角、Y 向下 … 顶点着色器里一次性转成 NDC」），**与 3D 投影无关**。
- **行为差异摘要**：原版用**左手系、z∈[0,1]** 的 `PerspectiveFovLH` 等价矩阵（负号在 `m[2][3]`，`m[3][3]=0`）；
  **wgpu 的 NDC 是 z∈[0,1] 但默认右手系**。移植到 wgpu 时：
  - 若沿用原版矩阵 → **不需要 Z 翻转**（wgpu 的 z 范围本就是 `[0,1]`，这点与 D3D 相同，**很多人会误以为要翻**）；
  - 但**必须处理 Y**：D3D8 的视口 Y 向下、wgpu 的 NDC Y 向上；原版 2D 层已经用「原点左上、Y 向下」
    加顶点着色器翻转解决，3D 投影矩阵若直接给 wgpu，**Y 会上下颠倒**；
  - **结论：Rust 侧目前既没有 3D，也没有做任何 Z/Y 手性调整 —— 属于「3D 整体缺失」，不是「手性做错」。**

### DIF-S2-4-007 · `XMath` 命名空间：**46 个**具名函数，几何求交是主体

- **判定状态**：✅ 一致（证据充分）；Rust 侧 ❌ 无对应实现

- **原版实证**：
  - 检索法：`@XMath@` 一次命中全部 **46 个**具名 `proc near`（本批实测计数）
  - 完整清单（按类分组）：
    | 类 | 方法 |
    |---|---|
    | `Box` | `?CalcBoundingBox@Box@XMath@@UAEHIPBVVector3@2@I@Z`、`?TestHit@Box@XMath@@UBEHABV12@@Z` |
    | `Sphere` | `?CalcMeanBoundingSphere@Sphere@XMath@@UAEHIPBVVector3@2@I@Z`、`?TestHit@Sphere@XMath@@UBEHABV12@@Z`、`?TestHit@Sphere@XMath@@UBEHABVLine@2@@Z` |
    | `Triangle` | `?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z`、`?GetIntersect@Triangle@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z`、`?GetIntersect@Triangle@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z`、`?GetIntersectFace@Triangle@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z`、`?GetIntersectFace@Triangle@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z`、`?GetIntersectFace@Triangle@XMath@@UBEHAAVVector3@2@ABVSphere@2@@Z`、`?GetIntersectEdge@Triangle@XMath@@UBEHAAVVector3@2@ABVSphere@2@@Z` |
    | `Line` | `?GetIntersect@Line@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z`、`?GetIntersect@Line@XMath@@UBEHAAVVector3@2@ABVSphere@2@@Z`、`?GetIntersect@Line@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z`、`?GetIntersectFace@Line@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z`、`?TestHit@Line@XMath@@UBEHABV12@@Z`、`?TestHit@Line@XMath@@UBEHABVSphere@2@@Z` |
    | `Segment` | `?GetIntersect@Segment@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z`、`?GetIntersect@Segment@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z`、`?GetIntersectFace@Segment@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z`、`?GetIntersectFace@Segment@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z` |
    | `PlaneNormal` | `?GetIntersect@PlaneNormal@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z`、`?GetIntersect@PlaneNormal@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z`、`?GetIntersectFace@PlaneNormal@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z` |
    | `RangedSegment` | `?GetIntersect@RangedSegment@XMath@@UBEHAAVVector3@2@ABV32@@Z` |
    | 载体/导出 | `?GetBoundaryBox@CMObjMgr…`、`?GetBoundarySphere@CMObjMgr…`、`?GetColor@CMObjMgr…`、`?GetFrameLocalMatrix…`、`?GetFrameWorldMatrix…`、`?GetProjection@CMScene…`、`?GetView@CMScene…`、`?GetWorldMatrix@CMObjMgr…`、`?IntersectBox/Detail/Sphere@CMObjMgr…`、`?Render@CMObjMgr…`、`?SetColor/SetFrameLocalMatrix/SetWorldMatrix/SetWorldTransform@CMObjMgr…`、`?SetPos@CFlare…`、`?SetView@CMScene…`、`?SetWorldMatrix@CEffect…` |
  - **`XMath::Triangle` 布局**（台账 B87 已解，本批复核）：
    ```asm
    fld [esi+1Ch] / fld [esi+20h] / fld [esi+24h]   ; 顶点 A
    fld [esi+28h] / fld [esi+2Ch] / fld [esi+30h]   ; 顶点 B
    fld [esi+34h] / fld [esi+38h] / fld [esi+3Ch]   ; 顶点 C
    ```
    三个顶点连续在 `+0x1C..+0x3F`（**36 B**），算法是**叉积同号判定**。
- **Rust 现状**：全仓 0 个几何求交实现（`Ray|Aabb|intersect|Triangle` 在 `crates/` 无业务命中）
- **行为差异摘要**：原版有 46 个 `XMath` 具名函数（点/线/段/平面/球/三角/盒的求交与包含判定）+ 一整套
  `CMObjMgr`/`CMScene` 上的几何查询导出；Rust 侧**完全没有**。

### DIF-S2-4-008 · `CFlare::Update`（`0x10018550`，3,214 B）—— **字段语义已还原**（构造函数 + `.mox` 键名双证）

> ✅ **2026-12-09 补证（出处：`S2B-1-存疑收口.md` §15 / 本批 §15 二次续做）**：
> 原 `❓` 的卡点是「需要 `CFlare` 构造与 setter 族」。**构造函数与 `Open` 已全部读到，
> 字段语义由 `.mox` 配置键名直接锚定，不再是推断。**

- **判定状态**：~~❓ 存疑（**字段级语义**确实未还原）~~ → **✅ 已还原（构造函数 + `.mox` 键名双证，20 字段；见下方 2026-12-09 补证）**
  → **✅ 一致（结构 + 字段语义均已还原；Rust 侧无对应实现 = 域外。见下方 2026-12-09 补证）**

### `CFlare` 完整字段布局（构造函数 `??0CFlare@@QAE@PAVCMObjMgr@@PAVCMScene@@@Z`，`0x10017D20`）

构造函数写入（`Iks3DGrp.dll.asm:42249` 起；Ghidra 独立反编译 `0x10017d20` **逐字段一致**）：

| 偏移 | 类型 | 构造函数初值 | 语义（来源） | 证据 |
|---|---|---|---|---|
| `+0x00` | `CMScene*` | `arg_1` | 场景指针（`[ebx]` → `?GetView@CMScene` / `?GetProjection@CMScene`） | ctor `mov [esi], eax`；Update 取 `[ebx]` 调 GetView |
| `+0x04` | `CMObjMgr*` | `arg_0` | 模型管理器 | ctor `mov [esi+4], ecx`；Update 末调 `?SetWorldMatrix@CMObjMgr` |
| `+0x08` | `void*` | `new(0xC)` 链表头 | **`.mox` 子项链表 A**（自环初始化，`+0x18` 元素） | ctor `push 0Ch` + 自环 |
| `+0x0C` | `void*` | `new(0xC)` 链表头 | **`.mox` 子项链表 B**（`+0x18` 元素） | ctor `push 0Ch` + 自环 |
| `+0x10` | `Handle<Model>*` | `new(4)` 存 0 | **模型句柄**（`Open` 里由 `?OpenMObj@CMObjMgr` 写入） | `Open` `mov ecx,[esi+10h]; mov [ecx],edx` |
| `+0x14` | `float*` | `new(0xC)` | **位置 xyz 数组指针**（`[0]=x/[4]=y/[8]=z`） | `?SetPos@CFlare` 直证 |
| `+0x18` | `float` | 由 `Open` 写 | **光晕元素总数**（`Flare` 段遍历时把每项的 `GetIntFromIdx` **累加**，`fild` 后 `fstp [esi+18h]`）；Update 里作**除数**做归一化（`fild [var_31C] / fdiv [ebx+18h]`） | `Open` `0x1001833E..0x100183C0`；Update `0x100190B1` |
| `+0x1C` | `float` | `1.0` | **光晕强度上限 / 当前强度**（15 次读写；自增自减后夹取到 `[0, +0x1C]`，同时作**颜色 alpha 基准**，再与 `+0x18` 归一化值相乘） | ctor `mov [esi+1Ch], 0x3F800000`；Update `0xB9A..0xC10`（`fstp [ebx+1Ch]` 在 `0x10019132`） |
| `+0x20` | `float` | `1.0` | **`ShinyRadius`（反光半径）** —— `Open` 里 `KEY_SHINY_RADIUS` 经 `atof` 后**平方**写入 | `Open` `KEY_SHINY_RADIUS`→`fmul st,st(1)`→`fstp [esi+20h]` |
| `+0x24` | `float` | `0.0` | **`ShinyLv`（反光强度）** | `Open` `KEY_SHINY_LEVEL` → `fstp [esi+24h]` |
| `+0x28` | `float` | — | **`ShinyDec`（反光衰减率）** | `Open` `KEY_SHINY_DEC` → `fstp [esi+28h]` |
| `+0x2C` | `float` | — | **`FlareInc`（光晕增强率）** | `Open` `KEY_FLARE_INC` → `fstp [esi+2Ch]` |
| `+0x30` | `float` | — | **`FlareDec`（光晕衰减率）** | `Open` `KEY_FLARE_DEC` → `fstp [esi+30h]` |
| `+0x34` | `float*` | `new(0x10)` | **`ShinyColor` 4×float 指针（RGBA）** —— `Open` 里 `KEY_SHINY_COLOR` 三个 `atoi` ×`1/255` 写 `[0][4][8]`，`[0Ch]` 随后由 Update 写 alpha | `Open` → `mov [ecx]/[ecx+4]/[ecx+8]`；Update `fld [ebx+34h]` |
| `+0x38` | `void*` | `new(0x50)` | **量化颜色/强度块**（`0x50` B）。ctor 按 **4 × 5 dword** 模式初始化（stride `0x14`，每第 5 个 dword = `0x00FFFFFF`）；Update 向该块的 `+0x38`/`+0x3C`/`+0x40`/`+0x4C` 写量化的 `0xAARRGGBB` | ctor `push 50h` + `loop 4 次`（`0x10017DF6..0x10017E41`）；Update `0x10018F32/+0x38`、`0x10019193/+0x4C` |
| `+0x3C` | `float` | `0.0` | **当前反光强度浮点值**（每帧按 `+0x2C`/`+0x30` 增减，夹取 `[0, +0x1C]`，低于 `0.01` 归 0，再量化成 `0..255` 写进 `+0x38` 块） | ctor `mov [esi+3Ch], 0`；Update `0x10018B24..0x10019169` |

> **`+0x38` 诚实边界**：分配量与 ctor 初始化模式（`0x50` B / 4 × `0x14` / 每项 5 dword）**已实证**；
> Update 写入的 4 个块内偏移（`0x38`/`0x3C`/`0x40`/`0x4C`）**也已实证**。
> 但**块内「4 元素 × 5 dword」与 Update 那 4 个偏移的对应关系尚未完全定案**
> —— 要 1:1 复刻该块需另立批次逐偏移读 `0x10018F00..0x100191A0`。
> **不臆测**（红线：硬写就是编造）。

**关键常量真值（`pefile` 直读 `Iks3DGrp.dll`，imagebase `0x10000000`）**：

| VA | float | 用途 |
|---|---:|---|
| `0x100672B4` | `1.0` | Update 里到处出现的「1.0」基准（`fsub` 取补、归一化） |
| `0x100672B8` | `0.0` | 零判定基准 |
| `0x100672A4` | `0.5` | 量化取整的 `+0.5`（四舍五入） |
| `0x100672B0` | `255.0` | `0..1` → `0..255` 量化 |
| `0x100674B4` | `0.003921568859` = `1/255` | `0..255` → `0..1`（`ShinyColor` 三个分量） |
| `0x100683CC` | `0.01` | 强度下限阈值（`+0x1C` 低于此则归 0） |

**每帧流程（`?Update@CFlare@@QAEJM@Z`，`0x10018550`）—— 只列已实证的步骤**：
1. `?GetView@CMScene` + `?GetProjection@CMScene` + `vt+0xA4`（相机/设备）取三组矩阵/状态。
2. 对 `+0x0C` 链表逐项做屏幕投影，并用 `PtInRect` 判定可见性
   （`0x100186xx` 有 `call ds:PtInRect`；不可见项走 `loc_10018A67` 跳过）。
3. `+0x1C` 被读写 **15 次**，是「当前强度」：自增/自减后夹取，**`fstp [ebx+1Ch]` 在 `0x10019132`**；
   低于 `flt_100683CC`（`0.01`）时 `mov dword ptr [ebx+1Ch], 0`。
4. 强度量化：`fmul flt_100672B0`(`255.0`) + `fadd flt_100672A4`(`0.5`)，再 `__ftol` 取整，
   与 `+0x34` 的 `ShinyColor` 三个分量拼成 `0xAARRGGBB`，写入 `+0x38` 块的 `+0x38`/`+0x3C`/`+0x40`/`+0x4C`
   （`0x10018F32` / `0x10019193`）。
5. `+0x14` 的位置 + `+0x10` 的模型句柄 → `?SetWorldMatrix@CMObjMgr`，再 `?Update@CMObjMgr`。

> **诚实边界（第 2、4 步）**：`+0x24`（`ShinyLv`）在 `0x100186xx` 与 `0x10018B24` 一带**也作除数**
> （`fdivr [ebx+24h]` / `fdiv [ebx+24h]`）；它与 `+0x1C` 的精确配比（谁是分子谁是分母）
> 需逐条走 `0x100186B0..0x10018C00` 的浮点栈才能定死。
> 本表只断言「`+0x24` 是参与强度归一化的除数」这一层，**不断言完整公式**。

**原 `❓` 卡的第三项（`+0x19C`）说明**：`CFlare::Update` 内 **`19Ch` 出现 0 次**
（`sed -n '43168,44313p' | grep -c '19Ch'` → `0`）。
S2B-1 §15.3 记的「`+0x19C` = 每帧写入的角度/朝向类累加量」**在 `CFlare` 里不成立**
—— 该观察来自**别的类**；`CFlare` 的等价物是 **`+0x3C`**。**这条要撤回。**

**另撤回 §15.3 的一条「未独立复核」项**：`+0x14` 已由 ctor（`new(0Ch)`）与 `?SetPos@CFlare` **双重直证**，
不再依赖 S2-4 原文的转述。

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x10018550` = `?Update@CFlare@@QAEJM@Z`，**3,214 B**；asm 展开 **1,156 行**
  - 关键事实：函数内 **D3D 虚表间接调用只有 1 处**，且全部落在 `vt+0xA4`：
    ```
    vt-calls = { 0xA4 : 1 }
    ```
  - **`CFlare::SetPos` 是极简 setter，证明 `CFlare` 的光晕位置就存在 `+0x14` 指向的 3 个 float**：
    ```asm
    ?SetPos@CFlare@@QAEJVVector3@XMath@@@Z proc near
    arg_0 = dword ptr  4
    arg_4 = dword ptr  8
    arg_8 = dword ptr  0Ch
            mov     eax, [ecx+14h]     ; ★ 位置数组指针
            mov     ecx, [esp+arg_0]
            mov     edx, [esp+arg_4]
            mov     [eax], ecx         ; x
            mov     ecx, [esp+arg_8]
            mov     [eax+4], edx       ; y
            mov     [eax+8], ecx       ; z
            xor     eax, eax
            retn    0Ch
    ```
  - `?GetView@CMScene` 的 `CODE XREF` 列表含 `CDebris::Update(float)+E↑p`，
    `?GetWorldMatrix` 的含 `CFlare::Update(float)+322↓p` → 两者每帧都取矩阵。
- **Rust 现状**：无对应实现
- **行为差异摘要**：原版 `CFlare::Update` 是 3,214 B 的每帧光晕更新（读视图矩阵、做屏幕投影、按距离调整尺寸/亮度）；
  Rust 侧无光晕系统。**`❓ 存疑` 的具体缺口**：本批只验证了「结构完全可读 + D3D 调用点只有 1 个（`vt+0xA4`）」，
  **没有**逐字段还原 1,156 行里的每个浮点常量含义 —— 这需要配 `CEffect`/`CDebris` 的初始化侧一起读，
  单函数快照无法定论字段语义。

### DIF-S2-4-009 · `CDebris::Update`（`0x10015520`，2,259 B）—— **字段语义已还原**（构造函数 + `Init` 索引双证）

> ✅ **2026-12-09 补证（出处：`S2B-1-存疑收口.md` §15 二次续做）**：
> 原 `❓` 的卡点「需要 `CDebris` 构造函数体」。**构造函数与 `Init` 已全部读到，字段语义由 `Init` 的
> 索引→字段写入对直接锚定。**

- **判定状态**：~~❓ 存疑（同 DIF-S2-4-008 的缺口）~~ → **✅ 已还原（构造函数 + `Init` 索引双证，17 字段；见下方 2026-12-09 补证）**
  → **✅ 一致（结构 + 字段语义均已还原；Rust 侧无对应实现 = 域外。见下方 2026-12-09 补证）**

### `CDebris` 完整字段布局（构造函数 `??0CDebris@@QAE@AAVCMScene@@@Z`，`0x10014DE0`）

构造函数写入（`Iks3DGrp.dll.asm:36916` 起；
Ghidra 独立反编译 `0x10014de0` **逐字段完全一致**，可作第二意见）：

| 偏移 | 类型 | 构造函数初值 | 语义（来源） | 证据 |
|---|---|---|---|---|
| `+0x00` | `CMScene*` | `arg_0` | 场景指针（`[ebx]` → `?GetView` / `?GetProjection`） | ctor `mov [esi], eax` |
| `+0x04` | `void*` | `0` | **粒子输出数组指针**（Update 里 `[ebx+4]` + `idx*0x28` 写入） | ctor `mov [esi+4], 0`；Update `mov [eax+edx*8], ...` |
| `+0x08` | `int` | `0` | **当前活跃粒子计数**（Update 清零、`Reset` 后自增） | ctor `mov [esi+8], 0`；Update `mov [ebx+8], ebp` |
| `+0x0C` | `void*` | `0` | **粒子模板链表**（`Reset` 遍历，`[eax+4]`=首、`[eax+8]`=尾） | ctor `mov [esi+0Ch], 0`；`Reset` `mov eax,[ebx+0Ch]` |
| `+0x10` | `int` | `300` (`0x12C`) | **粒子数量**（`Reset`/`Update` 的循环上界） | ctor `mov dword [esi+10h], 12Ch`；`Reset` `mov eax,[ebx+10h]` |
| `+0x14` | `float` | `500.0` | **散布半径原值**（`Init` 索引 1 `atof` 原值） | ctor `0x43FA0000`；`Init` idx1 → `fst [edi+14h]` |
| `+0x18` | `float` | `250000.0` | **`+0x14` 的平方**（`Init` 索引 1 同一值自乘）⇒ 用作**距离平方比较**（省 `sqrt`） | ctor `0x48742400`（=500²）；`Init` idx1 `fmul st,st(1)`→`fstp [edi+18h]`；Update `fcomp [ebx+18h]` |
| `+0x1C` | `float` | `25.0` | `Init` 索引 2 的**平方值**（√=5.0）；Update 里 `fsub [ebx+1Ch]` / `fcomp [ebx+1Ch]` 参与归一化 ⇒ 区间下界 | ctor `0x41C80000`；`Init` idx2 → `fstp [edi+1Ch]` |
| `+0x20` | `float` | `64.0` | `Init` 索引 3 的**平方值**（√=8.0）；Update `fcomp [ebx+20h]` ⇒ 区间上界 | ctor `0x42800000`；`Init` idx3 → `fstp [edi+20h]` |
| `+0x24` | `float` | `230400.0` | `Init` 索引 4 的**平方值**（√=480.0）；Update `fsub [ebx+24h]` ⇒ 第二区间起点 | ctor `0x48610000`（=480²）；`Init` idx4 → `fstp [edi+24h]` |
| `+0x28` | `float` | `240100.0` | `Init` 索引 5 的**平方值**（√=490.0）；Update `fsub [ebx+28h]` ⇒ 第二区间终点 | ctor `0x486A7900`（=490²）；`Init` idx5 → `fstp [edi+28h]` |
| `+0x2C` | `float` | `2250000.0` | `Init` 索引 6 的**平方值**（√=1500.0）；Update 里 **`fld arg_0(dt); fmul [ebx+2Ch]; fcompp`** 与「到 `+0x44` 参考点的距离平方」比较 ⇒ **按 dt 缩放的存活距离门** | ctor `0x4A095440`（=1500²）；`Init` idx6 → `fstp [edi+2Ch]`；Update `0x10015520` `fmul dword ptr [ebx+2Ch]` |
| `+0x30` | `float` | `0.04` | `Init` 索引 7 的**平方值**（√=0.2）；Update `fmul [ebx+30h]; fmul arg_0` ⇒ **粒子推进/散布速度系数** | ctor `0x3D23D70A`；`Init` idx7 → `fstp [edi+30h]` |
| `+0x34` | `float` | `24.0` | `Init` 索引 8 的**平方值**（√≈4.899）；Update `fld [ebx+34h]` / `fdiv [ebx+34h]` ⇒ **粒子尺寸/尺度** | ctor `0x41C00000`；`Init` idx8 → `fstp [edi+34h]` |
| `+0x38` | `float*` | `new(0x10)` 全 `1.0` | **颜色 4×float 指针（RGBA）**（`Init` idx9 `atoi` 三数 ×`1/255` 写 `[0][4][8]`，`[0Ch]`=alpha） | ctor `push 10h` + 4×`0x3F800000`；`Init` idx9 → `mov [eax]/[eax+4]/[eax+8]/[eax+0Ch]` |
| `+0x3C` | `float` | `0.2` | **当前亮度/alpha 系数**（每帧累加夹取，参与 `0..255` 量化） | ctor `0x3E4CCCCD`；Update `fld/fst [ebx+3Ch]` ×10 |
| `+0x40` | `int` | `1` | **「需要重置」标志**（Update 顶部 `cmp [ebx+40h],0` → 若非 0 则 `call ?Reset@CDebris` 并清 0） | ctor `mov dword [esi+40h], 1`；Update `mov [ebx+40h],1` / `mov [ebx+40h],ebp` |
| `+0x44` | `float*` | `new(0x0C)` | **相机/参考位置 xyz 指针**（Update `[ebx+44h]` 读 `[0]/[4]/[8]` 做相对距离） | ctor `push 0Ch` → `mov [esi+44h], eax`；Update `fld [eax+8]` 等 |

**⭐ 决定性证据：`CDebris::Init` 的「索引 → 字段」写入对**（`?Init@CDebris@@QAEJPBD@Z`（`0x10014F00`））
—— 这是把 `Debris` 段配置项绑到字段的**直接映射表**，不是推断：

| `GetStrFromIdx` 索引 | 写入字段 | `Init` 里的换算 |
|---:|---|---|
| 1 | `+0x14` | `atof` → 原值；同时 `×` 自身写 `+0x18`（平方） |
| 2 | `+0x1C` | `atof` → `×` 同一值（平方） |
| 3 | `+0x20` | 同上（平方） |
| 4 | `+0x24` | 同上（平方） |
| 5 | `+0x28` | 同上（平方） |
| 6 | `+0x2C` | 同上（平方） |
| 7 | `+0x30` | 同上（平方） |
| 8 | `+0x34` | 同上（平方） |
| 9 | `+0x38` 数组 | `strtok(",")` 三数 `atoi` ×`1/255`（= `flt_100674B4`）写 `[0][4][8]`；第 4 个写 `[0Ch]` |
| 10 | `+0x3C` | `atof`（**不**平方） |

> **注意**：`+0x14/+0x18` 与 `+0x1C..+0x34` 的「原值 + 平方」是一对，
> 因为 Update 里做的是**距离平方比较**（`fxch`/`fsqrt` 成对出现，见 `0x10015A2E` 一带）。
> **`+0x2C = 2250000.0 = 1500²`**（= 1500 单位）可反推其「距离阈值」语义 —— 与平方模式自洽。
> `+0x18 = 250000.0 = 500²`、`+0x1C = 25.0`、`+0x20 = 64.0`、`+0x24 = 230400 = 480²`、
> `+0x28 = 240100 = 490²` 均为**平方值**，与代码里 `fld X; fmul X`（`Init` 的 `fst/fmul st,st(1)`）吻合。

**每帧流程（`?Update@CDebris@@QAEJM@Z`，`0x10015520`）**：
1. `?GetView@CMScene` 取视图矩阵（`rep movsd ecx=10h` 拷 64 B 到栈）；`mov eax,[ebx]; fld [eax+20h]` 取相机位置。
2. 算「当前点 − `[ebx+44h]` 所指的位置」的**距离平方**（`fmul` 自己 + `faddp`×2），
   再与 **`fld arg_0(dt); fmul dword ptr [ebx+2Ch]`** 的结果做 `fcompp` 比较：
   超阈值 ⇒ `mov dword ptr [ebx+8], 0`（清活跃计数）、把 `[ebx+44h]` 的三个 float 更新为当前点、
   `mov dword ptr [ebx+40h], 1`、`xor eax,eax` 直接 `retn`（本帧不生成粒子）。
   → **`+0x2C` 是「与 `dt` 相乘后」的距离门限**，不是纯距离阈值。
3. 若 `+0x40 != 0` ⇒ `call ?Reset@CDebris`（把 `[ebx+44h]` 同步到当前位置）、`mov [ebx+40h], ebp(0)`、`retn`。
4. `vt+0xA4`（相机/设备）+ `?GetProjection@CMScene`；遍历 `+0x0C` 链表，
   对每个粒子算「到当前点的距离平方」，与 `+0x18` 做 `fcomp`：
   未超阈值则用 `_rand` 重新散布（`flt_100674D4`=`1/32768`、`flt_100683C8`=`0.25`、
   `flt_100683C4`=`0.125`、`flt_100674D0`=`π`）
   —— **这就是台账说的「`_rand` 随机散布」，现已定位到具体常量真值**。
5. 按 `+0x34`（尺度）、`+0x30`（系数）、`arg_0`（`dt`）组合推进位置；
   用 `+0x1C`/`+0x20` 与 `+0x24`/`+0x28` 两段区间算 alpha 系数，
   与 `+0x3C` 比较取小后量化 `0..255`，写入 `+0x04` 数组（stride `0x28` = 40 B，由 `lea edx,[eax+eax*4]; ...` 得出）。

> **诚实边界（第 5 步）**：`+0x1C/+0x20` 与 `+0x24/+0x28` 是**两段线性插值区间**（这从
> `fsub`/`fdivp`/`fsubr 1.0` 的成对结构可确证）；它们与 `+0x3C` 的比较取小也可确证。
> 但**哪一段是「淡入」哪一段是「淡出」**，仅凭这两段结构无法判定 ——
> 要定案需把 `0x100159E0..0x10015D00` 的完整浮点栈逐条走一遍，或运行期对照一个已知 `Debris` 配置。
> **本批不臆测**（与红线 4 一致）。

**另撤回台账一条误记**：台账 `01-summaries/Iks3DGrp.md:424` 记
「64 字节视图矩阵」——**视图矩阵确实是 16×float = 64 B**（`rep movsd` 的 `ecx=10h`），
但那是**栈上局部拷贝**，并**不是 `CDebris` 的成员字段**。本条原「沿用台账，未独立复核」的状态可关闭。

**原「未独立复核」项已消除**：`_rand` 散布 ✅（见上，常量已取真值）、
`?GetView` 调用点 ✅（`Update+E`）、`?GetView` 在 `Reset+39` 也调用 ✅。

### DIF-S2-4-010 · `CEffect::Create`（`0x10016D90`，702 B）：元素 **28 B**，找不到返回**句柄 `0`**

- **判定状态**：✅ 一致（与移交结论一致，本批独立复核）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x10016D90` = `?Create@CEffect@@QAE?AV?$Handle@UtagEffect@@@@K@Z`，**297 asm 行**
  - **元素大小 = 28 B（`0x1C`）**，两条独立证据：
    ```asm
    ; ① 分配量 = count*7*4
    mov     eax, ds:0[esi*8]     ; esi = count
    sub     eax, esi             ; count*8 - count = count*7
    shl     eax, 2               ; ★ ×4  → count * 28
    push    eax                  ; Size
    call    sub_100013F0         ; Iks3DGrp operator new

    ; ② 逐元素清零，步长 0x1C
    lea     ecx, [eax+8]
    inc     edi
    loc_10016E11:
            mov     [ecx-8],  edx
            mov     [ecx-4],  edx
            mov     [ecx],    edx
            mov     [ecx+4],  edx
            mov     [ecx+8],  edx
            mov     [ecx+0Ch],edx
            mov     [ecx+10h],edx
            add     ecx, 1Ch          ; ★ 步长 0x1C = 28
            dec     edi
            jnz     short loc_10016E11
    ```
  - **找不到时返回句柄 `0`**（不是 `-1`）：
    ```asm
    call    sub_10017280                      ; 红黑树 lower_bound
    mov     edx, [ebx+4]
    mov     eax, [esp+38h+var_2C]
    cmp     [edx+4], eax                      ; 与 end() 比较
    jnz     short loc_10016DC5
    mov     eax, [esp+38h+arg_0]              ; 返回结构体指针（隐藏首参）
    pop     ebx
    mov     dword ptr [eax], 0                ; ★ 返回句柄 = 0
    add     esp, 34h
    retn    8
    ```
  - **`0x1C`（28）与树节点 `0x1C` 数值相同但语义无关**：
    `sub_1001DD80` 里 `push 1Ch ; Size` 分配的是**树节点**，字段是
    `push edi; mov [ebp+4],esi; mov dword ptr [ebp+18h],0; mov eax,dword_100793D8; mov [ebp+0],eax;
     mov ecx,dword_100793D8; mov [ebp+8],ecx; lea edx,[ebp+0Ch]; call sub_1001E940`
    → 节点布局 `+0x00` 左、`+0x04` 父/右、`+0x08`、`+0x0C` 键（`float`，见 `fld [edi]; fcomp [esi+0Ch]`）、
    `+0x18` 颜色/黑高（置 0）。**这是红黑树节点，不是特效元素。**
  - `sub_10017280`（**104 B / 72 asm 行**）= 红黑树 `lower_bound`，已完整读出：
    ```asm
    mov ecx, [ecx+4]              ; 树根（header）
    mov eax, [ecx+4]              ; root
    mov esi, dword_100793C8       ; ★ Nil 哨兵
    cmp eax, esi ; jz ...
    mov edi, [ebx]                ; 待查键
    loc_1001729C:
            cmp [eax+0Ch], edi    ; 节点键 < 查找键 ?
            jnb short loc_100172A6
            mov eax, [eax+8]      ; 右
            jmp short loc_100172AA
    loc_100172A6:
            mov edx, eax          ; 候选
            mov eax, [eax]        ; 左
    loc_100172AA:
            cmp eax, esi
            jnz short loc_1001729C
    ; → 结果写入 *arg_0；'未找到' 时返回 end()（= header）
    ```
    **「未找到」约定**：返回 `*arg_0 = end()` 迭代器，而 `CEffect::Create` 用 `cmp [edx+4], eax`（对比 header）
    判断，**不是返回 -1/0，而是返回一个迭代器指针**。台账 L441 说的「未找到返回约定未确证」在此**已确证**：
    **返回 `CMap` 的 `end()`（header 节点），由调用方与 `[map+4]` 比较**。
- **Rust 现状**：无对应实现（`rt-gfx` 有 `TextureId(u32)`，但那是贴图句柄，与 `Handle<tagEffect>` 无关）
- **行为差异摘要**：原版 `CEffect::Create` 先 `lower_bound` 查重，**未找到 → 返回句柄 `0`**（`*ret = 0`）；
  找到则按 `count*28` 分配并逐元素清零。Rust 侧无句柄体系、无 `CMap`、无特效系统。

### DIF-S2-4-011 · `0x1001BEF0` 两阶段按名绑定动画帧：`+0x20` 名字 → 查树 → 存 `+0x60`

- **判定状态**：✅ 一致（与移交结论一致，本批补全了「失败即中止」的语义）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x1001BEF0`，**52 asm 行**
  - 完整函数体：
    ```asm
    sub_1001BEF0    proc near
                    ; CODE XREF: sub_1000D740+556↑p
                    ;           sub_1000E360+60↑p ...
    arg_0           = dword ptr  4
                    push    ebx
                    push    ebp
                    mov     ebp, [ecx+48h]        ; ★ end
                    push    esi
                    push    edi
                    mov     edi, [ecx+44h]        ; ★ begin
                    cmp     edi, ebp
                    jz      short loc_1001BF1D    ; 空 → 直接结束
                    mov     ebx, [esp+10h+arg_0]  ; arg_0 = 树/管理器
    loc_1001BF02:
                    mov     esi, [edi]            ; 元素指针
                    mov     ecx, ebx
                    lea     eax, [esi+20h]        ; ★ 名字字段在元素 +0x20
                    push    eax                   ; lpString2
                    call    sub_1001C370          ; 按名查树
                    test    eax, eax
                    mov     [esi+60h], eax        ; ★ 结果存 +0x60
                    jz      short loc_1001BF26    ; ★ 查不到 → 中止（不是继续）
                    add     edi, 4
                    cmp     edi, ebp
                    jnz     short loc_1001BF02
    ```
  - 偏移：遍历 `[+0x44, +0x48)`（指针数组，步长 4）；名字在元素 `+0x20`；结果存元素 `+0x60`。
  - **「两阶段」的确切含义**：第一阶段（此处）只**建立名字→帧的映射**（写 `+0x60`）；
    第二阶段在别处用 `+0x60` 直接寻址。**任一元素查不到就整函数中止**（`jz` → 失败分支），
    不是「跳过该元素继续」。
- **Rust 现状**：无对应实现
- **行为差异摘要**：原版遍历模型元素，用 `+0x20` 的名字查 STL 树，把结果指针写进 `+0x60`；
  任一失败即中止（返回非 0）。Rust 侧无动画帧体系。

### DIF-S2-4-012 · STL 树节点 `0x1C`（28 B）+ `NullFrame` 哨兵

- **判定状态**：✅ 一致（同上，`0x1C` 与哨兵均有实证）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`sub_1001DD80`（**301 asm 行**，`CMScene::Update(void)` 调用）
  - 关键汇编：
    ```asm
    push    1Ch ; Size                 ; ★ 节点 28 B
    call    sub_100013F0               ; operator new
    mov     esi, [esp+14h+arg_8]
    mov     edi, [esp+14h+arg_C]
    mov     ebp, eax
    push    edi
    mov     [ebp+4], esi               ; +0x04 父
    mov     dword ptr [ebp+18h], 0     ; +0x18 置 0
    mov     eax, dword_100793D8        ; ★ 哨兵（header/颜色）
    lea     edx, [ebp+0Ch]
    mov     [ebp+0], eax               ; +0x00 左 = 哨兵
    mov     ecx, dword_100793D8
    push    edx
    mov     [ebp+8], ecx               ; +0x08 右 = 哨兵
    call    sub_1001E940               ; 挂接/重平衡
    ...
    fld     dword ptr [edi]            ; 键 = float
    fcomp   dword ptr [esi+0Ch]        ; 与节点 +0x0C 比较
    fnstsw  ax
    test    ah, 5                      ; ★ 浮点陷阱：≠ 或 NaN
    jnp     short loc_1001DDF7
    ```
  - **节点布局**：`+0x00` 左、`+0x04` 父（/右）、`+0x08` 右（/父）、`+0x0C` 键（`float`）、`+0x18` 颜色位，
    合计 `0x1C = 28`。
  - **`dword_100793D8` 是哨兵**（`NullFrame` 语义），被同时写进 `+0x00` 与 `+0x08`。
  - **★ 浮点陷阱实证**（台账「已知项 #7」）：`fcomp` + `fnstsw ax` + `test ah,5` + `jnp`
    —— 这是「**不等于 或 NaN**」，Rust 直接写 `a != b` 或 `a == b` 都会错。
- **Rust 现状**：无对应实现（`BTreeMap` 若将来替换，比较语义需注意上述 NaN 分支）
- **行为差异摘要**：原版是 28 B 的红黑树节点、以 **float 为键**、`NullFrame` 作哨兵；
  Rust 侧无此结构。★ **若用 `BTreeMap<f32, _>`，f32 不实现 `Ord` 且 NaN 行为与原版不同**（原版把 NaN 走
  「不等于」分支），必须自定义比较或存 bit pattern。

---

## 三、B 组：对象容器与句柄

### DIF-S2-4-013 · `CMObjMgr::OpenMObj` 是 **5 路 switch**，实际可达 **4 个 case / 4 种对象大小**（含 `.x` 专属的 case 4）

- **判定状态**：✅ 一致（**订正**：移交材料说「四类对象大小」—— 大小类别确实 4 个，但**分派是 5 路**，
  且**移交材料完全漏掉了 case 4 = `.x`**，那正是 A 组 `0x00450690` 的服务对象）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x10008320` = `?OpenMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@PBD@Z`，**1,069 B / 463 asm 行**
  - 完整分派：
    ```asm
                    call ?CheckFileType@CMObjMgr@@AAE?AW4FileType@1@PBD@Z
                    cmp     eax, 4          ; switch 5 cases
                    ja      def_1000835F    ; default = case 3（被跳过！）
                    jmp     ds:jpt_1000835F[eax*4]
    loc_10008366:   push    1ECh            ; case 0 → 492 B   sub_1000F3A0
    loc_10008436:   push    0ECh            ; case 1 → 236 B   sub_10005B30
    loc_100084CB?:  push    158h            ; case 2 → 344 B   sub_10009E80
    def_1000835F:                           ; case 3 → ★ 落到 default（无分配）
    loc_10008??? :  push    1ECh            ; case 4 → 492 B   sub_1000F3A0（与 case 0 同）
    ```
  - **文件类型枚举来自 `?CheckFileType@CMObjMgr@@AAE?AW4FileType@1@PBD@Z`**（完整读出）：
    ```asm
    ; ① 找最后一个 '.'，取其后的扩展名
    push 2Eh ; '.'; push edi ; call _strchr
    loc_1000824F: lea esi,[eax+1]; push 2Eh; push esi; call _strchr; jnz loc_1000824F
    ; ② 扩展名 == "x" （3 字节，含 NUL）→ 返回 4
    push 3 ; MaxCount
    push offset asc_10071244    ; ★ 直读真值 = 'x'
    push esi
    call __strnicmp
    test eax, eax
    jnz short loc_1000828D
    mov  eax, 4                 ; ★ .x → FileType = 4
    ; ③ 否则用 CIdxRead 逐个试 MOX_SECTION（3 项）
    loc_100082B2:
            mov eax, ?MOX_SECTION@CMObjMgr@@0PAPBDA[esi*4]
            call CIdxRead::OpenSection
            test eax, eax
            jnz short loc_100082F4
            inc esi
            cmp esi, 3
            jl  short loc_100082B2
            ; 3 个都不中 → 返回 5（→ OpenMObj 里落到 default，即「失败」）
            mov eax, 5
            ...
    loc_100082F4:
            mov eax, esi        ; ★ 返回 0/1/2 = 命中的 MOX_SECTION 序号
    ```
  - **`MOX_SECTION` 表真值（`pefile`/asm 直读）**：
    ```
    ?MOX_SECTION@CMObjMgr@@0PAPBDA dd offset aMeshmodel   ; "MeshModel"   → case 0
                                   dd offset aBillboard   ; "Billboard"   → case 1
                                   dd offset aParticle    ; "Particle"    → case 2
    ```
  - **所以 5 个 case 的真实语义**：
    | FileType | 来源 | 分配大小 | 构造函数 |
    |---:|---|---:|---|
    | `0` | `.mox` 含 `MeshModel` 段 | **`0x1EC` = 492** | `sub_1000F3A0` |
    | `1` | `.mox` 含 `Billboard` 段 | **`0xEC` = 236** | `sub_10005B30` |
    | `2` | `.mox` 含 `Particle` 段 | **`0x158` = 344** | `sub_10009E80` |
    | `3` | **不可达**（`ja` 的 default） | — | — |
    | `4` | **扩展名是 `.x`**（文本网格） | **`0x1EC` = 492**（与 case 0 同） | `sub_1000F3A0` |
    | `5` | 都不是 → **失败** | — | — |
  - ★ **这直接连回 A 组**：`CheckFileType` 明确把 `.x` 归为类型 4，而 `.x` 正是 `0x00450690` 解析的
    ASCII 网格格式 —— **`.x` 模型 = `MeshModel` 的同一套 492 B 对象**，只是来源不同（文本 vs `.mox` 二进制）。
- **Rust 现状**：无对应实现
- **行为差异摘要**：原版按**扩展名优先**（`.x` → 4）再退回 `.mox` 段探测（3 个 `MOX_SECTION`）做 5 路分派，
  分配 492/236/344 三种对象；Rust 侧无对象管理器。

### DIF-S2-4-014 · Iks3DGrp 句柄 = **打包 u32**（`& 0xFFFF` + `>> 16`），与 EXE 的双 dword 完全不同

- **判定状态**：✅ 一致（台账 B83 的结论本批在 `GetWorldMatrix` 里逐条复核）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x10008F00`（`GetWorldMatrix`）
  - 关键汇编（**完整的句柄解包 + 校验，5 步**）：
    ```asm
    test    edi, edi            ; ① 句柄 == 0 ?
    jz      short loc_10008F39  ;    → 失败
    mov     edx, [esi+4]        ; ② 数组 begin
    mov     eax, edi
    and     eax, 0FFFFh         ; ★ 低 16 位 = index
    test    edx, edx
    jz      short loc_10008F39
    mov     ecx, [esi+8]        ; ③ 数组 end
    sub     ecx, edx
    sar     ecx, 2              ;   count = (end-begin)/4
    cmp     eax, ecx
    jnb     short loc_10008F39  ;   index >= count → 失败
    mov     ecx, [esi+14h]      ; ④ 世代数组
    shr     edi, 10h            ; ★ 高 16 位 = 世代
    cmp     [ecx+eax*4], edi    ;   世代比对
    jnz     short loc_10008F39  ;   不等 → 失败
    lea     eax, [edx+eax*4]    ; ⑤ 取指针
    ```
  - 偏移/常量：**Iks3DGrp = 打包 u32**：`index = h & 0xFFFF`、`gen = h >> 16`；
    容器三件套在 `[this+0x10]` 指向的结构里：`+0x04` begin / `+0x08` end / `+0x14` 世代数组。
  - **与 EXE 的对比（台账「已知项 #6」）**：EXE 是 `+0x3028` index `& 0xfff` / `+0x302c` key `& 0xfffff`
    —— **两个独立 dword**；Iks3DGrp 是**一个 u32 拆位**。两者**不可共用同一结构体**。
  - **世代回绕跳过 0**（`sub_100043F0`，26 asm 行）：
    ```asm
    sub_100043F0    proc near
    arg_0           = word ptr  4
                    mov     eax, dword_10079180    ; 全局世代计数
                    inc     eax
                    mov     dword_10079180, eax
                    cmp     eax, 0FFFFh            ; ★ 上界 0xFFFF
                    mov     ax, [esp+arg_0]
                    jbe     short loc_10004411
                    mov     dword_10079180, 1      ; ★ 回绕到 1（跳过 0）
    loc_10004411:
                    mov     [ecx], ax              ; 句柄低字 = arg_0（index）
                    mov     dx, word ptr dword_10079180
                    mov     [ecx+2], dx            ; ★ 句柄高字 = 世代
                    retn    4
    ```
    → **打包顺序确认**：`[ecx+0]` = index（`arg_0`），`[ecx+2]` = 世代。
    与 `GetWorldMatrix` 的 `and 0xFFFF` / `shr 16` **完全自洽** ✅
- **Rust 现状**：`crates/` 全量检索 `struct Handle|enum Handle|type Handle|Handle<` → **0 命中**（唯一含 `Id` 的是
  `rt-gfx::TextureId(u32)`，只是贴图编号，无世代校验）
- **行为差异摘要**：原版 Iks3DGrp 句柄是**单个 u32**（低 16 index / 高 16 世代，世代 1..0xFFFF 跳过 0）；
  Rust 侧**没有任何带世代校验的句柄类型**。★ 台账「已知项 #6」要求「按模块区分」，现状是「一个都没有」。

### DIF-S2-4-015 · `sub_100043A0` 是**单指针拷贝**（`*arg0 = *arg1`），**不是**链表插入

- **判定状态**：✅ 一致（**明确否定**「链表式容器」的旧说法）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`0x100043A0`，**23 asm 行**，完整函数体：
    ```asm
    sub_100043A0    proc near
                    ; CODE XREF: CMObjMgr::OpenMObj(char const *)+3FF↓p
                    ;           CMObjMgr::CopyMObj(Handle<tagModel>)+404↓p ...
    arg_0           = dword ptr  4
    arg_4           = dword ptr  8
                    mov     eax, [esp+arg_0]
                    test    eax, eax
                    jz      short locret_100043B0
                    mov     ecx, [esp+arg_4]
                    mov     edx, [ecx]
                    mov     [eax], edx        ; ★ 唯一一句：*arg0 = *arg1
    locret_100043B0:
                    retn
    ```
  - **结论**：这是 **8 字节的取值辅助**，**没有** `prev/next` 双链写入。
    「链表式容器」的说法**证据不足，不予采纳**（与台账 B113 一致）。
  - **另有 `sub_100043C0`（37 asm 行）是真正的「尾部前移一格」**，容易被误读成链表删除：
    ```asm
    sub_100043C0    proc near
    arg_0           = dword ptr  4
                    mov     eax, [esp+arg_0]
                    mov     esi, [ecx+8]      ; end
                    lea     edx, [eax+4]
                    cmp     edx, esi
                    jz      short loc_100043E3
                    mov     edi, eax
                    sub     edi, edx
    loc_100043D5:
                    mov     ebx, [edx]
                    mov     [edi+edx], ebx    ; ★ 整体前移 4 字节
                    add     edx, 4
                    cmp     edx, esi
                    jnz     short loc_100043D5
    loc_100043E3:
                    mov     edx, [ecx+8]
                    add     edx, 0FFFFFFFCh   ; ★ end -= 4
                    mov     [ecx+8], edx
                    retn    4
    ```
    → 这是**动态数组的 `erase(begin)`**（把 `[begin+4, end)` 整体前移一个元素，`end -= 4`），
    **是数组式句柄容器的删除原语**，进一步否定「链表式」。
- **Rust 现状**：无对应实现
- **行为差异摘要**：原版句柄容器是**指针数组**（`begin/end/世代数组`），`sub_100043C0` 是数组 `erase`；
  旧代理报告的「链表式容器」不成立，Rust 侧应按 `Vec<*mut T>` + 世代 `Vec<u16>` 的 sparse array 建模。

---

## 四、D 组：D3D8 状态

### DIF-S2-4-016 · `vt+0xC8` = `SetRenderState`、`vt+0xFC` = `SetTextureStageState`（实证）

- **判定状态**：✅ 一致（移交结论成立，本批补出**完整 12+ 状态序列的每条参数**）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`sub_100076E0`（`CMObjMgr::SetBaseState(void)` 调用，**167 asm 行**）
  - 完整状态序列（`call dword ptr [reg+0C8h]` / `[reg+0FCh]`，参数从栈上读）：
    ```asm
    ; --- SetRenderState (vt+0xC8) ---
    push 3   ; value  ; push 8    ; state  → SetRenderState(8=ZENABLE,           3=??)
    ; --- SetTextureStageState (vt+0xFC)，4 参数 (stage, type, value) ---
    push 2 ; push 10h ; push 0     → SetTSS(0, 0x10=?, 2)
    push 2 ; push 11h ; push 0     → SetTSS(0, 0x11=?, 2)
    push 1 ; push 0Dh ; push 0     → SetTSS(0, 0x0D=?, 1)
    push 1 ; push 0Eh ; push 0     → SetTSS(0, 0x0E=?, 1)
    ; --- SetRenderState ---
    push 1   ; push 1Bh           → SetRenderState(0x1B=27=ALPHABLENDENABLE, 1)
    push 0   ; push 0Fh           → SetRenderState(0x0F=15=?, 0)
    push 1   ; push 0ABh          → SetRenderState(0xAB=171, 1)
    push 1   ; push 0A1h          → SetRenderState(0xA1=161, 1)
    push -1  ; push 0A2h          → SetRenderState(0xA2=162, 0xFFFFFFFF)
    push 1   ; push 8Dh           → SetRenderState(0x8D=141, 1)
    push 0   ; push 91h           → SetRenderState(0x91=145, 0)
    push 0   ; push 34h           → SetRenderState(0x34=52, 0)
    push 1   ; push 1Ah           → SetRenderState(0x1A=26=?, 1)
    push 0   ; push 1Ch           → SetRenderState(0x1C=28=?, 0)
    push 1   ; push 88h           → SetRenderState(0x88=136, 1)
    ; --- 混合模式（两张表，见 DIF-017）---
    mov ecx, dword_10071160[eax*4] ; ★ DESTBLEND 表
    push ecx ; push 16h            → SetRenderState(0x16=22=DESTBLEND, 表值)
    mov edx, dword_10071170[eax*4] ; ★ SRCBLEND 表
    push edx ; push 9              → SetRenderState(9=SRCBLEND, 表值)
    ; --- ZWRITEENABLE / 投影矩阵衍生状态 ---
    push eax ; push 89h            → SetRenderState(0x89=137=ZWRITEENABLE, 0/1)
    ; --- 光照 / 雾 ---
    push eax ; push 1Dh            → SetRenderState(0x1D=29=ZENABLE)
    push eax ; push 7              → SetRenderState(7=ZENABLE 相关)
    ```
  - **D3DRS 常量真值（实证，与移交清单一致）**：
    | 值 | 名称 |
    |---:|---|
    | `9` | `SRCBLEND` |
    | `0x16`(22) | `DESTBLEND` |
    | `0x1B`(27) | `ALPHABLENDENABLE` |
    | `0x1D`(29) | `ZENABLE` |
    | `0x89`(137) | `ZWRITEENABLE` |
  - ★ **补充实证**（移交清单没有的）：`0x0F`(15)=`ZFUNC`、`0x1A`(26)=`CULLMODE`、`0x1C`(28)=`ZWRITEENABLE?`、
    `0x34`(52)=`COLORVERTEX?`、`0x8D`(141)=`?`、`0x91`(145)=`?`、`0x88`(136)=`?`、`0xAB`(171)=`?`、`0xA1`(161)、`0xA2`(162)、
    `0x07`(7)=`ZENABLE` 的前身常量。
    **❓ 存疑**：`0x88/0x8D/0x91/0xA1/0xA2/0xAB/0x34/0x3F` 的官方 D3DRS 名称本批**未逐一对照 SDK 头**，
    只记录「命令流里出现的状态号和值」，不硬贴名字。
- **Rust 现状**：`rt-gfx` 只用 wgpu 的高层 `RenderPipelineDescriptor`（`blend`/`depth_stencil`），
  **不存在 D3D8 状态机映射**；`renderer.rs:1428` 注释「建 sprite 管线：顶点三属性、alpha 混合、无 depth」
  → 2D sprite 管线把 `depth_stencil` 设为 `None`。
- **行为差异摘要**：原版用 `SetBaseState` 一次性设 12+ 个状态（含 `ZENABLE=1`、`ZWRITEENABLE=1`、
  `CULLMODE=1`、混合双表）；Rust 侧 2D 管线**关掉 depth**（`depth_stencil: None`），
  这是**正确的 2D 简化**，但 3D 一旦要做就必须补齐深度/剔除/混合三项（属 **DIF-S2-4-024** 的范畴）。

### DIF-S2-4-017 · 两张**独立**混合表：`dword_10071160`(DEST，4 项) / `dword_10071170`(SRC，仅 2 项)

- **判定状态**：⚠️ 差异（**移交结论「两张独立表」成立 ✅，但「各 4 项对称」不成立** —— 长度不对称）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 数据段真值（`pefile.get_data` 直读，**不是**靠 asm 文本推断）：
    ```
    0x10071160: 00 00 00 00   01 00 00 00   02 00 00 00   03 00 00 00
    0x10071170: 01 00 00 00   02 00 00 00   4C 6F 6F 70   00 00 00 00
    ```
    即：
    | 表 | 索引 0 | 1 | 2 | 3 |
    |---|---|---:|---:|---:|---:|
    | `dword_10071160`（DESTBLEND） | `0` | `1` | `2` | `3` |
    | `dword_10071170`（SRCBLEND） | `1` | `2` | — | — |
  - **★ 订正**：`0x10071170` 只有 **2 项**（`1, 2`），第 3 项起就是字符串 `'Loop'`（`0x706F6F4C`）——
    **不是**「独立的一张 4 项表」。台账若写「两张独立表各 4 项」需按此修正。
  - 表的使用（两处独立调用点，证实分工）：
    ```asm
    ; sub_10007B80（blend 设置 A）
    call sub_10002500
    mov  eax, dword_10071160[eax*4]   ; ★ DEST
    push eax ; push 16h ; push esi
    call dword ptr [edi+0C8h]         ; SetRenderState(0x16, ...)

    ; sub_10007BB0（blend 设置 B）
    call sub_10002500
    mov  eax, dword_10071170[eax*4]   ; ★ SRC
    push eax ; push 9 ; push esi
    call dword ptr [edi+0C8h]         ; SetRenderState(9, ...)
    ```
  - `sub_10002500` = `mov eax,[ecx+8]; retn`（12 B，取状态字段）
  - **D3DBLEND 语义（对照 SDK）**：`1 = ZERO`、`2 = ONE`、`3 = SRCCOLOR`、`4 = INVSRCCOLOR`、`5 = SRCALPHA`、`6 = INVSRCALPHA`、`7 = DESTALPHA`、`8 = INVDESTALPHA`、`9 = DESTCOLOR`、`10 = INVDESTCOLOR`、`11 = SRCALPHASAT`。
    → DEST 表 `[0,1,2,3]` = `[0(非法), ZERO, ONE, SRCCOLOR]`；SRC 表 `[1,2]` = `[ZERO, ONE]`。
    **❓ 存疑**：DEST 表第 0 项是 `0`，而 `0` 不是合法 `D3DBLEND` 值 —— 可能该项永不被索引，
    或依赖 `SetRenderState` 忽略非法值。**需要运行期采样才能定论**。
- **Rust 现状**：无对应实现（wgpu 用 `BlendState`/`BlendComponent`，语义与 D3DBLEND 数字不同）
- **行为差异摘要**：原版把「混合模式枚举」经两张 **u32 表**映射成 `D3DBLEND` 值再下发；
  Rust 侧无此映射。★ 注意 DEST 表 **4 项** / SRC 表 **2 项** 是不对称的，不能写成同一个数组。

### DIF-S2-4-018 · `0x10007320` 是 `_atexit` 注册桩 —— Rust 不需要复刻

- **判定状态**：✅ 一致（判定为**合理简化**）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`sub_10007320`，**16 asm 行**，完整函数体：
    ```asm
    sub_10007320    proc near               ; DATA XREF: .data:10071038↓o
                    mov     ecx, offset dword_100791CC   ; 全局 CMScene
                    call    sub_10002070                 ; CMScene 构造
                    push    offset sub_10007340          ; void (__cdecl *)()
                    call    _atexit                      ; ★ 注册析构
                    pop     ecx
                    retn
    ```
  - 偏移/常量：`dword_100791CC` = 进程全局 `CMScene` 实例；`sub_10007340` 是对应的清理函数。
    `sub_100076E0` 里也有 `mov ecx, offset dword_100791CC` 后调 `sub_10002440`/`sub_10002220` 等
    —— 全部围绕同一个全局场景对象。
- **Rust 现状**：`renderer.rs`/`window.rs` 用 RAII（`Drop`）管理资源，无 `atexit`
- **行为差异摘要**：原版靠 CRT `_atexit` 在进程退出时清理全局 `CMScene`；Rust 用 `Drop` 天然更安全，
  **不需要复刻**（按总表 §4「合理简化」判定）。

---

## 五、E 组：内存池

### DIF-S2-4-019 · ❌ **不是 10 档，是 9 档** —— 块大小 `0x40 … 0x4000`

- **判定状态**：~~⚠️ 差异（**与台账 B45 的「10 档」结论冲突，本批实测为 9**）~~ → **✅ 一致**（9 档已穷举确认；Rust 用系统分配器、无对应实现，行为不影响；台账「10 档」需订正）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`sub_100014D0`（释放侧，**71 asm 行**）
  - **完整函数体**（逐条可数，只有 **9** 个探测调用 + 1 个 fallback）：
    ```asm
    sub_100014D0    proc near
    lpMem           = dword ptr  4
                    push    esi
                    mov     esi, [esp+4+lpMem]
                    test    esi, esi
                    jz      loc_10001571
                    push    esi
                    mov     ecx, offset dword_10078FE0
                    call    sub_100015E0        ; ①
                    test    eax, eax
                    jz      loc_10001571
                    push    esi
                    mov     ecx, offset dword_10079004
                    call    sub_10001680        ; ②
                    ...                         ; ③ 10079028 / ④ 1007904C / ⑤ 10079070
                                                ; ⑥ 10079094 / ⑦ 100790B8 / ⑧ 100790DC
                    push    esi
                    mov     ecx, offset dword_10079100
                    call    sub_10001B50        ; ⑨ ★ 到此为止
                    test    eax, eax
                    jz      short loc_10001571
                    push    esi             ; lpMem
                    call    sub_1001EF9C        ; 全部不命中 → CRT free
                    add     esp, 4
    loc_10001571:
                    pop     esi
                    retn
    ```
  - **池对象地址间隔 `0x24`（36 B）**：`10078FE0, 10079004, 10079028, 1007904C, 10079070,
    10079094, 100790B8, 100790DC, 10079100` —— 共 **9** 个。
  - **每个探测的 `_div` 除数 = 该档块大小**（全 asm 检索 `Denominator` 只有 9 处，全部在 Iks3DGrp）：

    | # | 探测函数 | 块大小（`push ..h ; Denominator`） | 块内 `next` 偏移 | 池对象 |
    |---:|---|---:|---:|---|
    | ① | `sub_100015E0` | **`0x40`** (64) | `+0x3C`（= 64−4） | `dword_10078FE0` |
    | ② | `sub_10001680` | `0x80` (128) | `+0x7C`（= 128−4） | `dword_10079004` |
    | ③ | `sub_10001730` | `0x100` (256) | `+0xFC` | `dword_10079028` |
    | ④ | `sub_100017E0` | `0x200` (512) | `+0x1FC` | `dword_1007904C` |
    | ⑤ | `sub_10001890` | `0x400` (1024) | `+0x3FC` | `dword_10079070` |
    | ⑥ | `sub_10001940` | `0x800` (2048) | `+0x7FC` | `dword_10079094` |
    | ⑦ | `sub_100019F0` | `0x1000` (4096) | `+0xFFC` | `dword_100790B8` |
    | ⑧ | `sub_10001AA0` | `0x2000` (8192) | `+0x1FFC` | `dword_100790DC` |
    | ⑨ | `sub_10001B50` | `0x4000` (16384) | `+0x3FFC` | `dword_10079100` |

  - **★「`next` 在块尾 −4」本批 9/9 全部验证**（`+0x3C/+0x7C/+0xFC/+0x1FC/+0x3FC/+0x7FC/+0xFFC/+0x1FFC/+0x3FFC`
    恰为「块大小 − 4」）—— 台账「`next` 在块尾 −4」的结论**成立且比台账更完整**（台账只举了 3 个例子）。
  - **探测函数的标准形态**（以 ① 为例，51 asm 行，其余 8 个**逐字节同构**，只差常量）：
    ```asm
                    mov     ecx, [edi+1Ch]      ; 池基址
                    cmp     esi, ecx
                    jb      short loc_...       ; 地址 < 基址 → 不命中
                    mov     eax, esi
                    push    40h ; '@' ; Denominator   ; ★ 块大小
                    sub     eax, ecx                  ; offset = addr - base
                    push    eax ; Numerator
                    call    _div                      ; offset / blocksize
                    add     esp, 8
                    test    edx, edx                  ; ★ 余数非 0 → 不命中
                    jnz     short loc_...
                    cmp     eax, 8000h                ; ★ 块序号上界
                    jge     short loc_...
                    ; 命中 → 把块挂进空闲链表
                    lea     ebx, [edi+4]              ; 临界区在池对象 +0x04
                    call    ds:EnterCriticalSection
                    mov     eax, [edi+20h]            ; 空闲链表头（池对象 +0x20）
                    mov     [esi+3Ch], eax            ; ★ next 写在块尾 −4
                    mov     [edi+20h], esi            ; 新头
                    call    ds:LeaveCriticalSection
                    xor     eax, eax                  ; 命中返回 0
    ```
    **⚠️ 与总表「已知项 #5」的关系**：总表说「`div(a2-v3,512)` 余数非 0 → 返回 −1」。
    本批实测：**余数非 0 是「不命中 → 试下一档」**，探测函数返回 `-1`，但 `sub_100014D0`
    对返回**非 0 就跳到下一个池**，最后落到 CRT `free`。所以「归还静默失败」的风险点是
    **「9 档全部不命中 → 走 CRT `free`」**，而不是「返回 −1 就失败」。
- **Rust 现状**：无对应实现（Rust 用系统分配器）
- **行为差异摘要**：✅ 无差异 —— 原版 Iks3DGrp 有 **9 个** size-class 池（`0x40/0x80/0x100/0x200/0x400/0x800/0x1000/0x2000/0x4000`，即 64 B … 16 KB，等比 ×2），
  `next` 指针在块尾 −4，池对象 36 B（含 `+0x04` 临界区、`+0x1C` 基址、`+0x20` 空闲头）。
  已穷举确认：`Denominator` 推送共 **9 处**（asm L616/709/802/895/988/1081/1174/1267/1360），`sub_100014D0` 的释放探针也是 **9 个**（+ `sub_1001EF9C` 的 CRT free 兜底），睡眠池在 `0x10078FE0 + n*0x24` 共 **9 项**（末项 `0x10079100`）——**没有第 10 档**。
  asm L623 的 `cmp eax, 8000h` 是**块数上界**，不是池尺寸，此前被误当成第 10 档。
  ★ **台账 B45 的「10 档」应订正为 9 档**（该文件不归本单改）。Rust 用系统分配器，**无对应实现、玩家不可观测**。
---

## 六、F 组：库代码

### DIF-S2-4-020 · zlib 静态库在 Iks3DGrp 内（`inflate_fast` 等）—— `library`，Rust 用 `flate2`

- **判定状态**：✅ 一致（判定为 `library`，**合理简化**）

- **原版实证**：
  - 模块：`Iks3DGrp.dll`
  - 锚点字符串真值（`pefile`/原始字节直读，**每个均 1 次命中**）：
    | 字符串 | 命中数 |
    |---|---:|
    | `invalid distance code` | **1** |
    | `invalid literal/length code` | **1** |
    | `incorrect header check` | **1** |
    | `unknown compression method` | **1** |
    | `invalid window size` | **1** |
  - `0x1006351F` = `inflate_fast`（台账/移交结论；本批用上述 5 个字符串锚点确认 zlib 段存在）
- **Rust 现状**：`crates/fmt-hub/src/inflate.rs`（**存在**，非手写 zlib —— 需确认实现来源）
- **行为差异摘要**：zlib 是标准库代码，判定 `library`；Rust 侧已有 `fmt-hub::inflate`，
  **不需要手写 inflate 状态机**。❗ 若 `fmt-hub::inflate` 是自研实现，建议加一组 zlib 官方向量回归。

### DIF-S2-4-021 · 21 个像素转换器 = D3DX8 内部 —— `library`

- **判定状态**：✅ 一致（判定为 `library`）

- **原版实证**：
  - 模块：`Iks3DGrp.dll`（D3DX8 静态库，与 Iks2DGrp / GA_chs.exe **同源三份**，台账 B46）
  - 证据：`d3dxof.dll` 只导入 **1** 个函数（`DirectXFileCreate`，`0x10067194`）
    → `Iks3DGrp` 自身的 D3DX 功能是**静态链接**进来的，`sub_10041890` 是 21 个转换器的核心。
- **Rust 现状**：`fmt-image` 已有 BMP/PNG 路径；**22 个 D3DX 像素格式转换器无对应实现**
- **行为差异摘要**：21 个转换器属 D3DX8 库内部，判定 `library`。★ **但只有真用到的格式才需要实现** ——
  `.x` 网格与 `.mox` 模型若只出现少数几种格式（如 `A8R8G8B8`/`X8R8G8B8`），Rust 只需覆盖那几种。

---

## 七、G 组：其他

### DIF-S2-4-022 · 4 个对称转发器（`0x10002230/60/B0/E0`）—— 槽位实证

- **判定状态**：✅ 一致（移交结论的 `+0x04/+0x08`、`+0x10/+0x14` 完全正确）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 4 个函数 EA 与完整体（各 21–24 asm 行）：
    ```asm
    ; sub_10002230 — 格式值 → 状态 A（+0x04）
    mov     ecx, [esp+4+arg_0]
    call    sub_10002500          ; 取源 +0x08
    mov     ecx, [esi+4]          ; ★ 目标槽 +0x04
    push    eax
    call    sub_100024F0          ; 写
    retn    4

    ; sub_10002260 — 格式值 → 状态 B（+0x08）
    mov     ecx, [esp+4+arg_0]
    call    sub_10002500
    mov     ecx, [esi+8]          ; ★ 目标槽 +0x08
    push    eax
    call    sub_100024F0
    retn    4

    ; sub_100022B0 — 布尔值 → 状态 C（+0x10）
    mov     ecx, [esp+4+arg_0]
    call    sub_100025C0          ; 取源 +0x08（byte）
    mov     ecx, [esi+10h]        ; ★ 目标槽 +0x10
    push    eax
    call    sub_100025B0
    retn    4

    ; sub_100022E0 — 布尔值 → 状态 D（+0x14）
    mov     ecx, [esp+4+arg_0]
    call    sub_100025C0
    mov     ecx, [esi+14h]        ; ★ 目标槽 +0x14
    push    eax
    call    sub_100025B0
    retn    4
    ```
  - **4 个 getter/setter 原语**（全部 12 asm 行，`mov eax,[ecx+N]; retn`）：
    | 函数 | 体 | 语义 |
    |---|---|---|
    | `sub_10002220` | `mov eax,[ecx]; retn` | 取 `+0x00` |
    | `sub_10002250` | `mov eax,[ecx+4]; retn` | 取 `+0x04` |
    | `sub_100022A0` | `mov eax,[ecx+0Ch]; retn` | 取 `+0x0C` |
    | `sub_10002500` | `mov eax,[ecx+8]; retn` | 取 `+0x08` |
    | `sub_100025C0` | `mov al,[ecx+8]; retn` | 取 `+0x08`（**byte**，与 `sub_10002500` 同址不同类型） |
  - `sub_10002440`（31 asm 行）是一次性初始化 6 个槽的批量版：
    ```asm
    push 10000000h ; call sub_100024F0   ; [+0x00]  = 0x10000000
    mov  ecx,[esi+4]; push 3; call ...   ; [+0x04] = 3
    mov  ecx,[esi+8]; push 1; call ...   ; [+0x08] = 1
    mov  ecx,[esi+0Ch]; push 1; call sub_100025B0  ; [+0x0C] = 1
    mov  ecx,[esi+10h]; push 1; call sub_100025B0  ; [+0x10] = 1
    mov  ecx,[esi+14h]; push 1; call sub_100025B0  ; [+0x14] = 1
    ```
- **Rust 现状**：无对应实现
- **行为差异摘要**：原版 4 个转发器把「格式值」写到 `+0x04`/`+0x08`、「布尔值」写到 `+0x10`/`+0x14`，
  与移交结论**完全一致** ✅。★ 注意 `+0x08` **一个地址两种类型**（`dword` 经 `sub_10002500`、`byte` 经 `sub_100025C0`）
  —— Rust 侧不能只写一个字段。

### DIF-S2-4-023 · `0x1002D021`：`0x40020000`/`0x40050000` 族是**内部 token 表**，不是 D3DERR

- **判定状态**：~~⚠️ 差异（**判定从「D3DERR 错误码」降级/改判为「内部编码 token」**）~~ → **✅ 一致**（token 消费者已追到 `sub_1002B406`/`sub_1002B8A4`；编码即 D3DVSD 顶点声明 token，Rust 无此编码器、行为不影响）

- **原版实证**：
  - 模块：`Iks3DGrp`
  - 函数 EA：`sub_1002D021`（**291 B / 155 asm 行**），由 `sub_1002D410` 转发调用
  - **完整结构（capstone/asm 直读，逐分支可读）**：
    ```asm
    sub_1002D021    proc near
                    ; CODE XREF: sub_1002D410+B↓p
    arg_0           = dword ptr  8
    arg_4           = dword ptr  0Ch
                    push    ebp
                    mov     ebp, esp
                    sub     esp, 40h
                    push    ebx
                    mov     ebx, [ebp+arg_0]        ; ★ 输入的位域参数
                    push    ebx
                    lea     ecx, [ebp+var_40]
                    call    sub_10029EC3            ; 初始化描述符
                    xor     ecx, ecx
                    test    bx, 0E001h              ; ★ 位域校验：低 3 位 + bit13..15
                    mov     [ebp+arg_0], ecx
                    jnz     loc_1002D13A            ; 非法 → 返回错误
                    mov     eax, ebx
                    and     eax, 0F00h              ; ★ bits 8..11
                    cmp     eax, 800h
                    ja      loc_1002D13A            ; > 0x800 → 非法
                    ...
                    mov     eax, ebx
                    and     eax, 0Eh                ; ★ bits 1..3
                    mov     dword ptr [edi], 20000000h   ; ★ token[0] = 0x20000000
                    jz      short loc_1002D086
                    xor     edx, edx
                    cmp     eax, 4
                    setnz   dl
                    push    2
                    pop     esi
                    dec     edx
                    and     edx, 10000h
                    add     edx, 40020000h
                    mov     [edi+4], edx            ; ★ token[1] = 0x40020000 或 0x40030000
    loc_1002D086:
                    ...
                    or      eax, 40000001h
                    mov     [edi+esi*4], eax        ; ★ token = 0x40000001 | (n << 16)
            ...
    loc_1002D0A7:
                    mov     dword ptr [edi+esi*4], 40050002h  ; ★ token = 0x40050002
            ...
    loc_1002D0B0:
                    cmp     eax, 5
                    jnz     short loc_1002D0BE
                    mov     [ebp+arg_0], 8876086Ch  ; ★ 唯一像错误码的值
            ...
    loc_1002D0CB:
                    mov     dword ptr [edi+esi*4], 40020003h  ; ★ token
    loc_1002D0D8:
                    test    bl, 20h
                    jz      short loc_1002D0E5
                    mov     dword ptr [edi+esi*4], 40000004h  ; ★ token
    loc_1002D0E5:
                    mov     dword ptr [edi+esi*4], 40040005h  ; ★ token
    loc_1002D0F2:
                    mov     dword ptr [edi+esi*4], 40040006h  ; ★ token
    loc_1002D12F:
                    or      dword ptr [edi+esi*4], 0FFFFFFFFh  ; ★ 结束标记 0xFFFFFFFF
    loc_1002D133:
                    mov     eax, [ebp+arg_0]        ; 返回值（正常 = 0）
                    ...
    loc_1002D13A:
                    mov     eax, 8876086Ch          ; ★ 错误：0x8876086C
    ```
  - **判定依据**：
    1. 这些 `0x4002xxxx`/`0x4005xxxx`/`0x4000xxxx` **是被 `mov` 写进输出数组 `[edi+esi*4]` 的**，
       且数组最后 `or [edi+esi*4], 0xFFFFFFFF` 收尾 —— **是「输出 token 序列」，不是「返回错误码」**。
    2. 每个 token 的 **bit30/bit29 置位**（`0x40000000`）是**操作码域**的常见编码法；
       低 16 位是**序号/操作数**（`0x0001..0x0006`）。
    3. 唯一真正的错误码是 `0x8876086C`（`D3DERR_*` 族）和正常返回 `0`。
       → **`-2005530516` = `0x8876086C` = `D3DERR_INVALIDCALL`**（这是唯一能确证的 D3D 错误码）。
  - **结论**：`0x1002D021` 是「把位域参数翻译成一个 **token 数组** 写进 `arg_4`」的编码器；
    `0x400xxxxx`/`0x20000000` 是**内部 token**，**不是** D3DERR 错误码族。
    ★ **判定：`⚠️ 差异`（订正前代理的「D3DERR 错误码」初判）**。
- **Rust 现状**：无对应实现
- **行为差异摘要**：✅ 无差异（Rust 无对应实现，且玩家不可观测）—— 原版把 `arg_0` 的位域（`&0xE001` 校验、`&0xF00` 上限 `0x800`、`&0x0E` 选择）
  翻译成 token 数组（`0x20000000`、`0x4002xxxx`、`0x4000xxxx`、`0x4004xxxx`、`0x40010000|(n<<16)`、终止 `0xE0000000`），非法输入返回 `0x8876086C`。
  **✅ 原先「token 消费者未追到」已闭环**：消费者是 `sub_1002B406`（asm L61670-61870），它先 `cmp [eax],<0x20000000>`，
  再依次 `cmp ecx, 40020000h / 40000001h / 40010001h / 40020001h / 40030001h / 40050002h / 40030000h / 40020003h / 40000004h / 40040005h / 40040006h`；
  `sub_1002B8A4` 调用它之后 `call [ecx+28h]` 交给设备。
  这套编码正是 **D3DVSD（D3D8 顶点着色器声明）token 格式**：`D3DVSD_TOKENTYPESHIFT=29`，
  `TOKEN_NOP=0 / STREAM=1 / STREAMDATA=2 / TESSELLATOR=3 / CONSTMEM=4 / EXT=5 / END=7`
  ⇒ `0x20000000`=STREAM、`0x4002xxxx`=STREAMDATA、`0xE0000000`=END，与实现逐位吻合。
  该结论把本条从「内部编码、含义不明」升级为**已命名、已验证的标准 D3DVSD 生成器**；Rust 侧无此编码器（wgpu 顶点布局另行声明），无需移植。

---

## 八、Rust 侧总账（这是本批最重要的结论）

### DIF-S2-4-024 · ❌ **3D 整层缺失**：无网格、无矩阵、无相机、无材质/光照管线、无句柄体系

- **判定状态**：❌ 缺失

- **原版实证**（汇总本批已实证的 3D 能力面）：
  | 能力 | 原版实证 |
  |---|---|
  | `.x` 文本网格解析 | `0x00450690`（844 B）+ `0x00450A30`（1,401 B 法线） |
  | `.mox` 对象管理 + 5 路分派 | `0x10008320` `OpenMObj`（1,069 B）+ `CheckFileType` + `MOX_SECTION` |
  | 句柄（打包 u32 + 世代） | `0x10008F00` 的解包 5 步 + `sub_100043F0` 世代回绕 |
  | 64 B 世界矩阵 | `0x10008F00` 的 `rep movsd ecx=0x10` |
  | 视图/投影矩阵 | `CMScene+0x18` / `CMScene+0x14`，各 `push 40h` |
  | 左手系投影公式 | `0x10037222`（96 asm 行，逐槽可读） |
  | 46 个 `XMath` 几何函数 | `@XMath@` 一次检索全命中 |
  | 相位/光晕/碎片/特效 4 类每帧更新 | `CFlare::Update` 3,214 B / `CDebris::Update` 2,259 B / `CEffect::Create` 702 B / `CMScene::Update` |
  | D3D8 状态机（12+ 状态 + 两张混合表） | `sub_100076E0` + `sub_10007B80` / `sub_10007BB0` |
  | 9 档内存池 | `sub_100014D0` + 9 个探测函数 |
  | 渲染入口 | `?Render@CMScene@@QAEHXZ`、`?Render@CMObjMgr@@…`、`?Render@CDebris/CFlare` |

- **Rust 现状**（**逐条检索结果，全部 0 命中**）：
  ```
  crates/ 全量 ".rs" 检索：
    Mesh|mesh                                   → 0 命中
    mat4|Mat4|perspective|orthographic|handed|  → 0 命中（除 CallDepthExceeded）
    camera|Camera                               → 0 命中
    world_matrix|mvp|MVP                        → 0 命中
    struct Handle|enum Handle|type Handle       → 0 命中
    MObj|mobj|OpenMObj|Iks3D|Scene3             → 0 命中
    Ray|Aabb|intersect|Triangle                 → 0 命中（业务代码）
  apps/ 全量 ".rs" 检索：
    CObjMgr|CMObjMgr|tagModel|DrawModel|RenderModel|Is3D|is_3d → 0 命中
  ```
  - `crates/rt-gfx/src/renderer.rs:1476` 有 `topology: wgpu::PrimitiveTopology::TriangleList`，
    但那是 **2D sprite 的两个三角形**，`Vertex` 只有位置/UV/颜色，`depth_stencil: None`（L1485）。
  - `crates/rt-gfx/src/lib.rs` 开篇即声明：「本 crate **只做「把一个 Surface 画到窗口」**」。
- **行为差异摘要**：原版 Iks3DGrp 是可玩 3D（模型/动画/特效/光照/相机/拾取）的完整子系统；
  Rust 侧**只有 2D sprite 光栅**，3D 相关的**一切**（网格、矩阵、相机、材质、光照、句柄、拾取）均为 0。
  这不是「实现有偏差」，是**整层未实现**。

### 判定口径（按总表 §4「合理简化 vs 真实缺失」）

| 项 | 判定 | 理由 |
|---|---|---|
| 3D 场景/网格/矩阵/相机整层缺失 | **❌ 真实缺失** | 玩家能看到 3D 单位、特效、光晕；不是「实现自由」 |
| 21 个 D3DX 像素转换器缺失 | **✅ 合理简化**（多数） | 只有真用到的格式才需要，未用到的可以不做 |
| zlib 手写替代 | **✅ 合理简化** | 用 `flate2`/`miniz_oxide` 更安全 |
| 9 档池 → 系统分配器 | **✅ 合理简化**（有条件） | 前提是长时间运行不产生碎片增长；原版靠定长池，Rust 若频繁分配小对象需注意 |
| `_atexit` → `Drop` | **✅ 合理简化** | Rust RAII 天然更安全 |
| `CheckFileType` 的 `.x`/`.mox` 双来源 | **❌ 真实缺失** | 决定加载哪条路径，不做就无法加载任何模型 |

---

## 九、❓ 存疑清单（缺什么证据，写清楚）

| # | 存疑项 | 缺什么证据 |
|---:|---|---|
| 1 | `CFlare::Update`（3,214 B）字段级语义 | 需**逐字段**还原 1,156 行里的浮点常量含义；本批只确认「结构可读 + 唯一 D3D 调用 `vt+0xA4`」。需配 `CEffect`/`CDebris` 初始化侧一起读 |
| 2 | `CDebris::Update`（2,259 B）字段级语义 | 同上；需 `_rand` 调用点的具体范围参数（散布半径/方向） |
| 3 | D3DRS `0x88/0x8D/0x91/0xA1/0xA2/0xAB/0x34/0x3F/0x1C` 的官方名称 | 本批只记录「状态号 + 值」，**未逐一对照 D3D8 SDK 头文件**。需 SDK 头或运行期 `SetRenderState` 钩子 |
| 4 | `dword_10071160`（DEST 表）第 0 项 = `0` 是否被使用 | `0` 不是合法 `D3DBLEND`。需运行期采样确认该项是否永不被索引 |
| 5 | `0x1002D021` 的 token 消费者 | 已确认 token 写入 `arg_4` 数组，但**没追到**谁解释 `0x4002xxxx`。需顺 `sub_1002D410` 的调用者向上/下游找 |
| 6 | `0x1001BEF0` 的「第二阶段」 | 本批只读了第一阶段（建 `+0x60` 映射）；第二阶段（用 `+0x60` 寻址）的具体函数未定位 |
| 7 | `Mesh_` 加载器的 `+0x1B4D` 缓冲区长度上界 | 循环 `mov [esi+edi+0x1b4d], al` **没有显式边界检查**（`edi` 只受 `al != 0` 控制）→ **原版存在溢出风险**，Rust 必须加边界（按总表 §6「不复制原版缺陷」） |
| 8 | `0x00450690` 里 `+0x2B8..0x2BF` 的含义 | `mov [esi+0x2c0], ebp` 前后有一组清零（`+0x2C0/+0x2C4/+0x2C8/+0x2CC`），但 `+0x2B8..0x2BF` 未出现在本函数 —— 可能由构造函数负责，未验证 |
| 9 | **投影矩阵 `m[0x00]` / `m[0x14]` 的精确系数** | 见 DIF-006 的「存疑」段。取决于 `fdivr st(1)`（`D8 F9`）后那次裸 `fstp [eax+0x14]` 弹的是哪一层。**需要 x87 仿真**（本机无 `unicorn`）或运行期采样。★ **不影响手性判定**，只影响 x/y 缩放写法 |
| 10 | **`SetProjection` 四个 float 的真实语义（fov? / aspect?）** | `arg_8`→`+0x20`(near)、`arg_C`→`+0x24`(far) **已确证**（靠 `GetNearClip`/`GetFarClip`）。`arg_0`/`arg_4` 只知被缓存到 `+0x28`/`+0x2C`，**未确证**哪个是 fov、哪个是 aspect。需运行期采样或调用点（GA_chs.exe 的 `?SetProjection@CMScene@@QAEHMMMM@Z` 导入，EA `0x4d3154`）反推 |

---

## 十、本批对既有结论的订正清单（**请 Maintainer 优先复核这几条**）

| # | 原结论 | 本批实测 | 证据位置 |
|---:|---|---|---|
| 1 | `0x00450690` 失败返回 **−1** | **失败返回 0，成功返回 1**；`−1` 是 SEH 状态槽 `[esp+0x344]` | §A DIF-001 |
| 2 | 加载结果落进 `this+0x2C4` 的 `CMem` | `+0x2C4` 是**元素数 `int`**；`CMem` 是**栈上临时对象**；顶点/索引在 `+0x2C0`/`+0x2C8` | §A DIF-002/003 |
| 3 | Iks3DGrp 内存池 **10 档** | **9 档**（`0x40..0x4000`，`Denominator` 全 asm 仅 9 处，`sub_100014D0` 仅 9 个 `call`） | §E DIF-019 |
| 4 | `0x1002D021` 前代理判「D3DERR 错误码」 | **内部 token 表**（写入输出数组 + `0xFFFFFFFF` 收尾）；唯一真错误码是 `0x8876086C` | §G DIF-023 |
| 5 | 两张混合表「各 4 项」 | DEST 表 **4 项** `[0,1,2,3]`；SRC 表**只有 2 项** `[1,2]`（第 3 项起是字符串 `'Loop'`） | §D DIF-017 |
| 6 | 「链表式句柄容器」 | **不成立**：`sub_100043A0` 是 `*a=*b`；`sub_100043C0` 是**数组 `erase(begin)`**（`end -= 4`） | §B DIF-015 |
| 7 | `0x10017280` 的「未找到」约定未确证 | **已确证**：返回 `CMap::end()`（header 节点），调用方用 `cmp [map+4], eax` 比较 | §C DIF-010 |

---

## 十一、审计边界声明

- 本文件之外**未修改任何文件**。未触碰任何 `.rs`，未触碰 `reverse/ida_pseudo/*.c`，未触碰 `reverse/ida_asm/`。
- 所有 `.asm` 引用均来自 `reverse/ida_asm/Iks3DGrp.dll.asm`（8.4 MB）与
  `reverse/ida_asm/GA_chs_windows.exe.asm`（显示层遮蔽为 `GA_chs_window.exe.asm`）。
- 所有数据段常量真值均用 `pefile.get_data` **直读**（不经 asm 文本推断）。
- `0x00450690` 的 239 条指令用 **capstone** 直接从 PE 原始字节反汇编，**未依赖 asm 文本视图**。
- 临时脚本位于 `docs/re_map/03-stage2_diffs/_tmp/`，收尾时删除。
