# B033 · Iks3DGrp · CMObjMgr 句柄表 / 向量容器 / 关键帧查找 (content_key=3c76b5d75bae)

- 批次 ID: B033
- content_key: 3c76b5d75bae
- 模块: Iks3DGrp
- 功能域: `battle_3d` — **部分错标**（实测为 `CMObjMgr` 句柄表 + 通用容器 + 动画关键帧查找，属 scene/anim 而非 battle）
- 处理函数数: 20
- 已确认: 20 / 存疑: 0
- 完成时间: 2026-12-08T13:12:00+09:00
- 执行者: wa7

## 取证方式（Iks3DGrp 无伪 C，纯汇编取证）

**Iks3DGrp 没有 `reverse/ida_pseudo/Iks3DGrp.c`**（与 IksBase 不同）。本批改用三路交叉：

1. `reverse/ida_asm/Iks3DGrp.dll.asm`（8.4 MB，180,089 行，1,495 个 `proc near`）—— **逐条读机器码**
2. `docs/re_map/01-summaries/Iks3DGrp.md`（1,863 条摘要）—— 取符号名与大小
3. `.rdata` / `.data` 常量定义 —— 逐个解析真值

**关键工程经验（对后续 Iks3DGrp 批次有用）**：

- 本批 36 个 EA 中 **15 个在 asm 里搜不到地址字符串**。原因是**它们是具名导出符号**（如 `?ConfirmDevice@CMObjMgr@@SAH...`），asm 里不以 `sub_<EA>` 出现。**必须先经 `01-summaries/Iks3DGrp.md` 查到符号名，再按符号名定位 `proc near`** —— 直接用 `0x<EA>` 搜会漏掉 40%。
- asm 里地址**不带 `0x` 前缀**（写 `10009790` 而非 `0x10009790`）。

---

## ★★★ 核心发现 1：句柄是「索引 + 世代号」双字段，带世代校验

### `0x100097B0` — `CMObjMgr::GetMObjPtr`（90 B）
- **摘要**: 32 位句柄解码。**低 16 位 = 槽位索引，高 16 位 = 世代号**。查表并校验世代号一致才返回对象指针，否则返回 -1 且把出参置 NULL。
- **证据**: `[ASM-VERIFIED]` — asm 逐条：
  ```asm
  mov     esi, [ecx+10h]      ; this->m_pTable
  and     eax, 0FFFFh         ; eax = handle & 0xFFFF     ← 索引
  mov     ecx, [esi+8]
  sub     ecx, edx
  sar     ecx, 2              ; (end - begin)/4 = 槽数
  cmp     eax, ecx
  jnb     loc_100097E9        ; 索引越界 → 失败
  mov     ecx, [esi+14h]      ; this->+0x14 = 世代号数组
  shr     edi, 10h            ; edi = handle >> 16        ← 世代号
  cmp     [ecx+eax*4], edi    ; 世代号比对
  jnz     loc_100097E9        ; 世代不符 → 失败
  lea     eax, [edx+eax*4]    ; 槽位指针
  ```
- **调用者**: `CMScene::Update(void)+0x93`、导出表 `.rdata:off_1006EDB8`
- **置信度**: high
- **★★ 移植关键**：这是**经典的 slot-map + generation（世代号）防悬垂句柄设计**。槽位被复用后世代号自增，旧句柄的世代不符即判无效。
  - Rust 侧应实现为 `struct Handle { index: u16, generation: u16 }`，**不能退化成裸索引**。
  - 失效返回值是 **`-1`**（`or eax,0FFFFFFFFh`），且**出参 `*ppObj = 0`** —— 两个副作用都要保留，否则调用方会读到陈旧指针。

### `0x10009E20` — 句柄生成器（50 B）
- **摘要**: 递增全局世代计数器 `dword_100791E8`，**到 `0xFFFF` 回绕到 1**（不是 0），写入 `[out] = 传入的16位值`、`[out+2] = 当前世代`。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  mov     eax, dword_100791E8
  inc     eax
  mov     dword_100791E8, eax
  cmp     eax, 0FFFFh
  jbe     loc_10009E41
  mov     dword_100791E8, 1     ; ← 回绕到 1，跳过 0
  loc_10009E41:
  mov     [ecx], ax             ; 索引（word）
  mov     dx, word ptr dword_100791E8
  mov     [ecx+2], dx           ; 世代（word）
  ```
- **调用者**: `CMObjMgr::OpenMObj()+0x9D`、`+0xEB`、`CMObjMgr::CopyMObj()+0xA2`
- **置信度**: high
- **★ 重要**：**世代号回绕到 `1` 而非 `0`** —— 因为 `0` 是「无效/空句柄」哨兵。Rust 侧若用 `wrapping_add` 会产出 0 世代，导致句柄被误判为无效。**必须特判跳过 0。**
- 注意字段序：`[ecx+0]=索引`、`[ecx+2]=世代`，而 `GetMObjPtr` 里是 `handle & 0xFFFF` 取低 16 位 → **小端下低 16 位 = `[ecx+0]` = 索引**，高 16 位 = 世代。**二者一致，无矛盾。**

### `0x10009790` — `CMObjMgr::ConfirmDevice`（30 B）
- **摘要**: 转调 `sub_10010F60`，用 `neg/sbb/neg` 惯用法把返回值规约为 0/1 布尔。
- **证据**: `[ASM-VERIFIED]` — `neg eax / sbb eax,eax / neg eax` 是 **`return x != 0 ? 1 : 0`** 的标准 MSVC 惯用法。
- **调用者**: 导出表
- **置信度**: high

---

## ★★ 核心发现 2：`CMObjMgr` 的全局对象索引表 = 4 万字节定长池

### `0x10009E80` — 索引表构造（199 B，SEH）
- **摘要**: 构造时把 `+0x74` 处的子对象初始化，装 **两个 vftable**（`+0x0` = `off_10067490`、`+0x74` = `off_10067400`），清零 `+0x144`..`+0x154`，并**懒分配一张 16804 字节（`0x41A4`）的全局表，容量标记 200（`0xC8`）**。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  push    41A4h              ; Size = 16804
  mov     dword_10079244, 0C8h   ; 0xC8 = 200
  call    sub_100013F0       ; operator new
  mov     dword_10079240, eax
  ```
  引用计数 `dword_10079248`：`inc` 后若原值为 0 才分配；归零时才释放旧表。
- **调用者**: `CMObjMgr::OpenMObj()`、`CMObjMgr::CopyMObj()`
- **置信度**: high
- **★ 关键**：`0x41A4 = 16804`。若按 200 项计：`(16804 - 4) / 200 = 84.0` —— 即**表头 4 字节 + 200 × 84 字节定长槽**。
- **全局三元组**：`dword_10079240` = 表基址、`dword_10079244` = 容量（200）、`dword_10079248` = 引用计数。**三者必须一起维护。**

### `0x10009F70` — 索引表析构（299 B，SEH）
- **摘要**: 重装 vtable 为 `off_10067350`，清全局表（`sub_100021C0` + `sub_100014D0` 释放），调 `sub_1000D510`。
- **证据**: `[ASM-VERIFIED]` — `mov dword ptr [esi+74h], offset off_10067350`，`call sub_100021C0`、`call sub_1000D510`。
- **调用者**: `.text:10009F53`（同一函数的尾部跳转，即析构链）
- **置信度**: high

---

## ★★ 核心发现 3：动画关键帧表 —— 元素 **20 字节**

### `0x1000B110` — 关键帧插值查找（150 B）
- **摘要**: 在 `+0x14C` 起始、`+0x150` 结束的**关键帧数组**中按时间戳查找。**元素 20 字节**（`lea edx,[eax+eax*4]; mov esi,[eax+edx*4+0Ch]` = `+0x0C` 偏移取子数组）。命中后：若该轨道 marked 为循环则对时间取 `fmod`（`__CIfmod`），否则线性查找 `[ecx+4]` 浮点比较。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  mov     eax, [ecx+14Ch]     ; 关键帧数组基址
  mov     edx, [ecx+150h]
  sub     edx, eax
  mov     eax, 66666667h      ; ÷20 的魔数乘法
  imul    edx
  sar     edx, 3              ; (edx / 20)
  ...
  lea     edx, [eax+eax*4]    ; edx = idx * 5
  mov     esi, [eax+edx*4+0Ch]  ; = base[idx*20 + 0x0C]
  fld     dword ptr [esi-4]     ; 帧时间
  call    __CIfmod              ; 循环取模
  ```
- **调用者**: `sub_1000ABE0+0x31B`
- **置信度**: high
- **★ 移植关键**：
  1. **元素 20 字节**,数组索引 `idx*20`。
  2. **÷20 用的是魔数 `0x66666667` + `sar 3` + 符号修正** —— 这是编译器对 `signed / 20` 的优化。Rust 侧直接 `len / 20` 即可，**不要复刻魔数**。
  3. **循环轨道用 `fmod` 而非取整** —— 时间轴是浮点循环。Rust 用 `%` 对 float 不可用，需 `libm::fmod` 或 `rem_euclid`（**注意 `rem_euclid` 对负数的语义与 C `fmod` 不同**，`fmod` 保留被除数符号）。
  4. 数组尾指针存 `+0x150`，基址 `+0x14C` —— **`+0x14C`/`+0x150` 是 begin/end，不是 begin/end/cap**（只有两个字段）。

### `0x1000B3D0` — 20 字节元素区间批量拷贝（56 B）
- **摘要**: 从 `[arg0, arg4)` 逐个拷到 `arg8`，步长 `0x14`=20。
- **证据**: `[ASM-VERIFIED]` — `add esi, 14h`、`add edi, 14h`。
- **调用者**: `sub_1000A0A0+0x66D`、`+0x694`
- **置信度**: high

### `0x1000B410` — 20 字节元素按计数批量拷贝（41 B）
- **摘要**: 拷 `arg4` 个元素（步长 20）从 `arg0` 到 `arg8`。与 `0x1000B3D0` 的差别是**用计数循环而非尾指针比较**。
- **证据**: `[ASM-VERIFIED]` — `test edi,edi / jbe`（计数<=0 直接返回）、`add esi, 14h`、`dec edi / jnz`。
- **调用者**: `sub_1000A0A0+0x680`、`+0x724`
- **置信度**: high
- **★ 两条都在 `sub_1000A0A0` 内被调用**，且**都是 20 字节元素**，与关键帧表一致 → 同一种「动画轨道」类型。

### `0x1000B440` — 20 字节元素深拷贝（161 B，SEH）
- **摘要**: 深拷贝一个轨道：`[dst+0]=[src+0]`（dword）、`[dst+4]=[src+4]`（byte）、`[dst+8]` 为**指向 8 字节元素 vector 的胖指针**（`begin/end`），按 `(end-begin)/8` 分配并逐元素拷贝。
- **证据**: `[ASM-VERIFIED]` — `mov eax, [esi+0Ch] / sub eax, ecx / sar eax, 3`（÷8）、`lea edx, ds:0[eax*8]`（分配 `n*8`）、内层 `add eax, 8 / add ecx, 8`。
- **调用者**: `sub_1000A890+0x1D4`、`sub_1000B3D0+0x15`、`sub_1000B410`
- **置信度**: high
- **★ 布局**：轨道 = `{ +0x00: dword, +0x04: byte(flag), +0x08: ptr to 8B-elem array, +0x0C: end }` —— **注意 `+0x08` 一个字段兼作 begin 与 capacity**（末尾 `mov [edi+0Ch], ecx / mov [edi+10h], ecx` 说明 end 与 cap 都指向同一处，即**精确分配无冗余容量**）。

### `0x1000A890` — 轨道数组深拷贝（700 B）
- **摘要**: 把 src 对象的 20 字节轨道数组深拷贝到 dst。按 `(end-begin)/20` 分配（**魔数 `0x66666667`**），逐个 `sub_10007020`（拷贝）与 `sub_1000B4F0`（构造/默认）。含 `+0x144`/`+0x148` 的标量字段与 `+0x74` 子对象拷贝。
- **证据**: `[ASM-VERIFIED]` — `mov eax, 66666667h`（两次，÷20）、`add esi, 14h / add edi, 14h`、`call sub_10007020`、`call sub_1000B4F0`。
- **调用者**: `CMObjMgr::CopyMObj()+0xC3`
- **置信度**: high
- **★ 重要**：这是 **`CMObjMgr::CopyMObj` 的深拷贝核心**。轨道数组**独立分配**（深拷贝），而 `+0x7C` 处的子对象另行处理。**Rust 侧 `clone()` 要用 `Vec<Track>::clone()`，不能 `Arc` 共享**。

---

## ★ 其它函数

### `0x1000B360` — D3DCOLOR → 4 个归一化浮点（109 B）- **摘要**: 把 32 位 ARGB 色按字节拆成 4 个 float，各乘 **`1/255`**。
- **证据**: `[ASM-VERIFIED]` — `shr edx,10h / and edx,0FFh`、`shr edx,8 / and edx,0FFh`、`and edx,0FFh`、`shr ecx,18h`，四次 `fild` + `fmul ds:flt_100674B4`，分别写 `[eax]`/`[eax+4]`/`[eax+8]`/`[eax+0Ch]`。
- **常量实证**: `.data:170943` → `flt_100674B4 dd 0.0039215689` = **`1/255`**（精确值 `0.00392156862...`）
- **调用者**: `sub_1000ABE0+0x1E9`
- **置信度**: high
- **★ 字节序**：先在 `[eax]` 存入 `byte2`（`shr 10h`），最后 `[eax+0Ch]` 存 `byte3`（`shr 18h`）。即输出顺序 = **B, G, R, A**（D3DCOLOR 的 0xAARRGGBB 按字节从低到高：B,G,R,A）。**Rust 侧若按 RGBA 排会全错。**

### `0x1000B530` — 链表计数到终点（30 B）
- **摘要**: 从 `arg0` 沿 `[node]` 前进直到等于 `arg4`，每步给 `*arg8 += 1`。
- **证据**: `[ASM-VERIFIED]` — `mov esi,[ecx] / inc esi / mov [ecx],esi`、`mov eax,[eax] / cmp eax,edx / jnz`。
- **调用者**: `sub_1000ABE0+0xDE`
- **置信度**: high

### `0x1000B550` — 链表前进/后退 N 步（41 B）
- **摘要**: `arg4 > 0` 走 `[node]`（next）N 步；`arg4 < 0` 走 `[node+4]`（prev）`|N|` 步；`0` 不动。
- **证据**: `[ASM-VERIFIED]` — 正分支 `mov edx,[ecx] / mov edx,[edx]`；负分支 `neg eax` 后 `mov edx,[ecx] / mov edx,[edx+4]`。
- **调用者**: `sub_1000ABE0+0x131`
- **置信度**: high
- **★ 双向链表**：`[node]` = next、`[node+4]` = prev。**与下面的 STL 结点布局 `[4]=parent` 不同**，勿混淆。

### `0x10009820` — 由 byte 初始化小结构（24 B）
- **摘要**: `[dst+0] = *src`（单字节），`[dst+4]`/`[dst+8]`/`[dst+0xC]` 清零。
- **证据**: `[ASM-VERIFIED]`。
- **置信度**: high
- **布局**: 16 字节对象 = `{ byte flag, pad×3, ptr/val, ptr/val, ptr/val }`。

### `0x10009840` — 释放三个 vector（66 B）
- **摘要**: 依次释放 `+0x24`、`+0x14`、`+0x04` 三处 vector 的 begin 指针并把三元组清零。
- **证据**: `[ASM-VERIFIED]` — 三次 `call sub_100014D0` + `mov [esi+XX],edi`(0) 三连。
- **调用者**: `CMObjMgr::~CMObjMgr()+0x90`、`CEffect::~CEffect()+0x30` 等 5 处
- **置信度**: high
- **★ 布局**：`CMObjMgr`/`CEffect` 有**三个 vector**，分别在 `+0x04`、`+0x14`、`+0x24`，**各占 12 字节**（begin/end/cap）。

### `0x10009890` — vector 区间插入（517 B）
- **摘要**: 在 `arg0` 位置插入 `arg4` 个 `arg8` 值的元素（4 字节元素）。标准 vector `insert`：容量不足则重新分配、搬移前后段、补填。`retn 0Ch`。
- **证据**: `[ASM-VERIFIED]` — `sar ecx,2`（÷4）、`lea edx, ds:0[eax*4]`（分配 `n*4`）、`add eax,4`/`add ecx,4` 搬运。
- **调用者**: `CMObjMgr::CloseMObj()+0x78`、`sub_1000D740+0x3E2` 等 8 处
- **置信度**: high

### `0x10009C90` — vector 单元素插入（395 B）
- **摘要**: 同上，插 1 个元素（`cmp ecx,1` 多次出现）。`retn 8`。
- **证据**: `[ASM-VERIFIED]` — 与 `0x10009890` 同构，仅容量阈值恒为 1。
- **调用者**: `sub_10002BF0+0x10B` 等 6 处
- **置信度**: high

### `0x10009AD0` — 小结构构造（40 B）
- **摘要**: 装 `byte`/`byte`/`dword` 三字段后转 `sub_10009BF0`。`retn 0Ch`。
- **证据**: `[ASM-VERIFIED]` — `mov cl,[eax] / mov [esi],cl`、`mov [esi+8],cl`、`mov [esi+1],al`。
- **调用者**: `CMObjMgr::CMObjMgr()+0x8A`
- **置信度**: high
- **布局**：`{ +0: byte, +1: byte, +8: byte/dword }` —— **`+1` 与 `+8` 之间有跳空**。

### `0x10009B00` — 侵入式链表插入（77 B）
- **摘要**: 分配 12 字节结点，插入到 `arg4` 对应的循环链表中（`[node]=self`、`[node+4]=prev/next`），`[arg8]` 值存 `[node+8]`，链表计数 `[this+8]++`。`retn 0Ch`。
- **证据**: `[ASM-VERIFIED]` — `push 0Ch` 分配、`mov [eax],esi`、`mov [eax+4],edi`、`inc ecx / mov [ebx+8],ecx`。
- **调用者**: `CMObjMgr::CopyMObj()+0x195`、`+0x2C5`
- **置信度**: high

### `0x10009BF0` — 全局哨兵链表结点池初始化（145 B）
- **摘要**: 分配 **36 字节（`0x24`）** 哨兵结点，在 `std::_Lockit` 保护下初始化全局链表头 `dword_10079128` 与计数 `dword_10079124`（引用计样式：首次为 0 才挂头），再造一个自环结点作为迭代器 sentinel。
- **证据**: `[ASM-VERIFIED]` — `push 24h`、`??0_Lockit@std@@QAE@XZ` / `??1_Lockit@std@@QAE@XZ`、`cmp dword_10079128,ebp`、`inc ecx/mov dword_10079124,ecx`、`mov [eax],eax`（自环）。
- **调用者**: `sub_10009AD0+0x1D`
- **置信度**: high
- **★ 这是**第三套独立的 STL 容器哨兵**（`dword_10079128` 头 + `dword_10079124` 计数）。此前台账记 Iks3DGrp 哨兵为 `0x100791F0`（16 个函数用），**本批发现另有一套 `0x10079128`/`0x10079124`**。建议加入 Iks3DGrp 哨兵清单。

---

## 批次小结

- **已确认 20 / 存疑 0**
- **本批是纯业务吗：是。** 20 个全部为 `CMObjMgr` / 容器 / 动画轨道自研代码。仅调用 `operator new`/`operator delete`/`_Lockit` 等基础设施，无被归档的库函数。
- **域标注 `battle_3d` 部分错标（第十例）**：本批是**句柄表管理 + 通用 vector + 动画关键帧查找**，与战斗 3D 无直接关系。建议改 `scene_objmgr / anim_track`。

### ★ 关键线索

1. **句柄 = `index:u16 | generation:u16`，带世代校验**，世代回绕**跳过 0**。这是防悬垂句柄的 slot-map 设计。
2. **`CMObjMgr` 全局对象表 = 表头 4 字节 + 200 × 84 字节**，全局三元组 `dword_10079240/44/48`（基址/容量/引用计数）。
3. **动画轨道元素 20 字节**，末字段 `+0x0C` 指向一个 **8 字节元素**的子数组；循环轨道用 **`fmod`** 做时间取模。
4. **`CMObjMgr`/`CEffect` 各有三个 12 字节 vector**，位于 `+0x04`/`+0x14`/`+0x24`。
5. **`D3DCOLOR → float4` 的输出顺序是 B,G,R,A**，乘 `1/255`。
6. **第三套 STL 哨兵 `dword_10079128` + `dword_10079124`**（36 字节结点、`_Lockit` 保护、自环 sentinel）。

### 需要主程跟进

1. **补 Iks3DGrp 哨兵 `0x10079128` / `0x10079124`** —— 本批在 `0x10009BF0`、`0x1001DCE0`（第二批）都看到同构代码，应能再剔除一批模板实例。
2. **Iks3DGrp 取证方法必须改**：先查 `01-summaries/Iks3DGrp.md` 拿符号名，再按符号名定位 asm `proc near`。直接搜 EA 会漏 40%。这解释了 wa1 报的 491 个「不可取证」里有多少其实可取证。
3. **句柄世代回绕跳过 0** 这条是高危移植点，建议入台账。
4. **域标注改 `scene_objmgr`**。
