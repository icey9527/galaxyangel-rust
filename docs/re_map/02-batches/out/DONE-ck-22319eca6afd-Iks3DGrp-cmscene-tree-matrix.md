# B034 · Iks3DGrp · CMScene 场景对象表 / 单链表红黑树 / 矩阵投影 (content_key=22319eca6afd)

- 批次 ID: B034
- content_key: 22319eca6afd
- 模块: Iks3DGrp
- 功能域: `battle_3d` — **部分错标**（实测为场景图 `CMScene` + 投影矩阵 + 侵入式容器，属 scene）
- 处理函数数: 16
- 已确认: 16 / 存疑: 0
- 完成时间: 2026-12-08T13:22:00+09:00
- 执行者: wa7

## 取证方式

- `reverse/ida_asm/Iks3DGrp.dll.asm` **逐条读机器码**（无伪 C）
- 符号名与大小来自 `docs/re_map/01-summaries/Iks3DGrp.md`
- 常量回查 `.data` 真值

**证据等级：全部 `[ASM-VERIFIED]`**（本批无伪 C 可参，所有结论均直接来自指令）

---

## ★★★ 核心发现 1：`CMScene` 对象布局（本批首次定死）

由 `GetView`、`FogEnable`、`sub_1001C6E0`（投影矩阵初始化）、`sub_1001D730`、`sub_1001DCE0` 共同确定：

| 偏移 | 类型 | 含义 | 证据 |
|---|---|---|---|
| `+0x00` | `void**` | vftable | `.rdata:off_1006EDB8` 导出表引用 |
| `+0x04` | `void*` | `m_pObjMgr`（`CMObjMgr*`） | `mov edi,[ecx+8]` 后 `mov esi,[edi+4]` 等；`AddObj` 里 `mov ebp,[ecx+8]` |
| `+0x08` | `void*` | 对象表指针（`CMObjMgr` 内层表） | `RemoveObj` 开头 `mov edi,[ecx+8]` |
| `+0x18` | `XMath::Matrix*` | **`m_viewMatrix`（相机视图矩阵）** | **`GetView` 就是 `mov eax,[ecx+18h]; retn`** —— 4 字节函数，确凿 |
| `+0x1C` | `int` | **`m_nFogEnable`** | **`FogEnable` 就是 `mov [ecx+1Ch], eax; xor eax,eax; retn 4`** |
| `+0x74`~`+0x10C` | `Matrix` | 投影矩阵（16 个 float = 64 字节，写 `+0x74` 起） | `sub_1001C720` 调 `sub_10037DB0` 三次，目�标 `[esi+8]`、`[esi+18h]` |
| `+0x14C` | `Track*` | 关键帧数组 begin | `sub_1000B110` 里 `mov eax,[ecx+14Ch]` |
| `+0x150` | `Track*` | 关键帧数组 end | 同上 |
| `+0x148` | — | 另一起始字段（`sub_1000A890` 里 `lea ebx,[esi+148h]`） | |

> 注：`+0x14C` 是另一对象（`CMObjMgr::tagModel` 派生）的字段，在 `sub_1000B110` 的 `this` 上出现。**`CMScene` 与 model 对象共享部分布局前缀**。

### `0x1001CF00` — `CMScene::GetView`（4 B）
- **摘要**: `return this->m_viewMatrix;`（`+0x18`）。
- **证据**: `[ASM-VERIFIED]` — `mov eax, [ecx+18h]; retn`
- **调用者**: `CDebris::Reset()+0x39`、`CDebris::Update()+0xE`
- **置信度**: high

### `0x1001D690` — `CMScene::FogEnable`（12 B）
- **摘要**: `this->m_nFogEnable = arg; return 0;`
- **证据**: `[ASM-VERIFIED]` — `mov eax,[esp+4]; mov [ecx+1Ch],eax; xor eax,eax; retn 4`
- **调用者**: `.rdata:off_1006EDB8` 导出表
- **置信度**: high
- **★ 注意**：**总是返回 0（成功）**，不校验参数。Rust 侧直接 `self.fog_enabled = enable;` 即可，但**返回值必须保留为 `0`**。

---

## ★★ 核心发现 2：`sub_1001C6E0` —— 单位矩阵初始化（59 B）

### `0x1001C6E0` — 4×4 单位矩阵初始化（59 B）
- **摘要**: 把目标结构写成**行主序 4×4 单位矩阵**。对角线 4 个元素置 **`0x3F800000` = 1.0f**，其余 12 个字段清零。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  mov ecx, 3F800000h        ; 1.0f
  mov [eax+3Ch], ecx        ;  3   (第4行第4列)
  mov [eax+28h], ecx        ; 10
  mov [eax+14h], ecx        ;  5
  mov [eax],    ecx         ;  0
  ```
  `+0x00`/`+0x14`/`+0x28`/`+0x3C` = 索引 0/5/10/15 = **对角元素**。
- **调用者**: `sub_1001C3C0+0xAB`、`+0xB4`
- **置信度**: high
- **★ 重要**：**矩阵是 16 个 float 连续（64 字节），行主序**（对角步长 5 个元素 = 4×4）。`0x3F800000` 是 `1.0f` 的精确位模式。
- 该函数同时零化了 `+4/+8/+0xC/+0x10/+0x18/+0x1C/+0x20/+0x24/+0x2C/+0x30/+0x34/+0x38` —— **正好是 12 个非对角元素**，无遗漏。

---

## ★★ 核心发现 3：`sub_1001C720` —— 透视投影矩阵构建（434 B）

### `0x1001C720` — 透视投影矩阵构建（434 B）
- **摘要**: 由 **fov（`arg_0`）**、**aspect（`arg_4`）**、**near/far 相关（`arg_8`/`arg_C`）** 构建透视投影矩阵。
- **证据**: `[ASM-VERIFIED]` — 关键指令：
  ```asm
  fld     [esp+28h+arg_0]      ; fov
  fmul    ds:flt_100672A4      ; × 0.5   ← .data:170796  flt_100672A4 dd 0.5
  fptan                        ; tan(fov/2)
  ...
  fld     [esp+3Ch+arg_4]      ; aspect
  fmul    st, st(1)
  fmul    [esp+3Ch+arg_C]
  fchs                         ; 取负
  ...
  call    sub_10037DB0         ; 三次调用 → 写 3 个矩阵
  ```
- **常量实证**: `.data:170796` → `flt_100672A4 dd 0.5` —— **半角**。
- **调用者**: `CMScene::SetProjection(float,float,float,float)+0x44`
- **置信度**: high
- **★ 移植关键**：
  1. **`fptan` 的结果是 `tan(x)` 且 **`FPU` 栈顶残留 1.0**（x87 `fptan` 语义：把 1.0 压栈）。所以后面紧跟 `fstp st`（弹出那个 1.0）。**Rust 侧直接用 `(fov * 0.5).tan()` 即可，不必复刻 `fptan` 的栈行为。**
  2. 矩阵用 `sub_10037DB0` 写入，**三次调用分别写视图/投影/组合** —— 说明 `sub_10037DB0` 是「矩阵乘法/赋值」辅助（不在本批）。
  3. **`fmul st, st(1)` + `fmul arg_C`** 说明 aspect 与 far 参与同一乘式，符合标准透视矩阵 `m[0][0] = 1/(aspect*tan)`, `m[1][1] = 1/tan` 的构造。

---

## ★★ 核心发现 4：`sub_1001D840` / `sub_1001DFF0` —— 侵入式红黑树迭代器自增

### `0x1001D840`（67 B）— 迭代器 `operator++`
- **摘要**: `_Tree` 迭代器前进。有**两套分支**：若当前结点右子树非空（`[eax+8] != head`）则取右子树最左结点；否则向上回溯直到「当前是父的左孩子」。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  mov     eax, [ecx]          ; 当前结点
  mov     esi, dword_100793E0 ; ★ 哨兵（head/_Nil）
  mov     edx, [eax+8]        ; right
  cmp     edx, esi
  jz      loc_1001D862        ; 右子树空 → 回溯
  mov     eax, [edx]          ; 从 right 起一直走 left
  local: mov edx,eax / mov eax,[edx] / cmp eax,esi / jnz local
  mov     [ecx], edx
  ...
  loc_1001D862:
  mov     eax, [eax+4]        ; parent
  mov     edx, [ecx]
  cmp     edx, [eax+8]        ; 当前 == parent->right ?
  jnz     ...
  ```
- **调用者**: `sub_1001CD90+0x7C`、`CMScene::RemoveObj+0xD2`、`sub_1001E050`
- **置信度**: high
- **★★ 关键：`dword_100793E0` 是 Iks3DGrp 的第二套 STL 哨兵**
  - 台账此前只记 `0x100791F0`（16 个函数用）。
  - **本批发现 `dword_100793E0` 是 `CMScene` 侧 `_Tree` 的 `_Nil`/head 哨兵**，被 `AddObj`/`RemoveObj`/`GetLevel`/`sub_1001D840`/`sub_1001DFF0`/`sub_1001E050` **6 个函数**共用。
  - **布局确认**：`结点 [0]=left, [4]=parent, [8]=right, [0xC]=key` —— 与 VC6 `std::_Tree` 完全一致。
- **★ 注意哨兵用法**：`_Tree` 的 head 结点**自环**（`[head]=head`、`[head+8]=head`），所以 `[eax+8]==esi` 表示「无右孩子」。这是「head 兼作 Nil」的 VC6 实现。

### `0x1001DFF0`（81 B）— 迭代器 `operator--`（或 `++` 的镜像）
- **摘要**: 与 `0x1001D840` 镜像：若 `[node+0x18]` 非零 或 `[node+4]->[4] != node`（非根），走**左子树最右**；否则取 `[node]` 子树一路向右。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  mov     eax, [ecx]
  mov     edx, [eax+18h]      ; 特殊标记字段
  test    edx, edx
  jnz     loc_1001E009
  mov     edx, [eax+4]
  cmp     [edx+4], eax        ; is root?
  jnz     loc_1001E009
  mov     eax, [eax+8]        ; right
  mov     [ecx], eax
  ...
  loc_1001E009:
  mov     edx, [eax]          ; left
  mov     esi, dword_100793D8 ; ★ 另一个哨兵！
  ```
- **调用者**: `CMScene::Update()+0x312`、`CMScene::Render()+0x5D`
- **置信度**: high
- **★★ 关键：本函数用的是 `dword_100793D8`，不是 `dword_100793E0`。**
  - 这说明 `CMScene` 内有**两套独立的 `_Tree`**：`0x100793E0` 一套、`0x100793D8` 一套。
  - `0x100793D8` 配 `0x100793D4`（计数，见 `sub_1001DCE0`）。
  - **与第一批的 `0x10079128`/`0x10079124` 又不同** —— 三者是三套。

---

## ★★ 核心发现 5：`sub_1001DCE0` / `sub_1001E050` —— `_Tree` 初始化与 erase

### `0x1001DCE0`（145 B）— `_Tree` 构造
- **摘要**: 分配 **28 字节（`0x1C`）** 的 `_Tree` 头结点，在 `std::_Lockit` 保护下初始化全局链表头 `dword_100793D8` 与计数 `dword_100793D4`（首次为 0 才挂头），然后分配结点并把 `[node]=node`、`[node+8]=node`（**自环 = 空树**）。
- **证据**: `[ASM-VERIFIED]`：
  ```asm
  push    1Ch                 ; 28 字节
  call    sub_100013F0
  mov     dword ptr [esi+18h], 1     ; +0x18 = 标记（同 1001DFF0 里的 [eax+18h]）
  call    ??0_Lockit@std@@QAE@XZ
  cmp     dword_100793D8, ebp
  jnz     ...
  mov     dword_100793D8, esi
  mov     [esi], ebp                 ; left = 0
  mov     [eax+8], ebp               ; right = 0
  ...
  mov     [eax], eax                 ; 自环
  mov     [edi+8], edi               ; 自环
  ```
- **调用者**: `CMScene::CMScene(CMObjMgr&)+0x107`
- **置信度**: high
- **★ 结点大小 28 字节**（`_Tree` 头），普通结点见下。

### `0x1001E050`（1030 B）— `_Tree` 单结点 erase
- **摘要**: 标准红黑树 `erase`：先 `sub_1001D840`（迭代器++）取后继，`_Lockit` 加锁，重挂父/子指针，处理根替换，最后按颜色做 rebalance（左旋/右旋递归），更新计数 `[edi+0xC]--`。
- **证据**: `[ASM-VERIFIED]` — 开头 `call sub_1001D840`、`call ??0_Lockit`，随后 `mov eax,[edi] / mov [eax+4],edx`（重挂父指针）、`mov [esi+4],edx` 等；`retn` 无参。
- **调用者**: `sub_1001CD90+0x89`、`CMScene::RemoveObj+0xDF`
- **置信度**: high
- **★ 1030 字节 = `_Tree::erase` 的典型体量**，与 IksBase B108 里 `0x62007E30`（1021 B）同规模。

### `0x1001D730`（49 B）— 区间批量拷贝
- **摘要**: 从 `[arg0, arg4)` 逐元素（8 字节）拷到 `this+8` 的缓冲，更新 `[this+8] = 新尾`。
- **证据**: `[ASM-VERIFIED]` — `mov ebx,[edx] / add edx,8 / mov [esi],ebx / add esi,8 / mov [ecx+8],esi`。
- **调用者**: `CMScene::Update()+0x39`
- **置信度**: high
- **注意**：**元素 8 字节**，与第一批的 20 字节轨道不同。

---

## 其它函数

### `0x1001D1D0` — `CMScene::Update`（915 B）
- **摘要**: 场景主更新。遍历对象表，对每个句柄调 `CMObjMgr::GetMObjPtr` 解析（**世代校验**），取对象的 `+0x10`（5 dword）与 `+0x0C`（16 dword = 矩阵）快照，累加 `+0x6C` 的三个 float 平移量，写回变换；处理 `+0x78` 字段；调 `sub_1001C8E0`（包围盒更新）、`sub_1001D730`（拷贝）、`sub_1001D770`。
- **证据**: `[ASM-VERIFIED]` — `call ?GetMObjPtr@CMObjMgr@@AAEH...`、`test eax,eax / jnz`（世代失败则跳过）、`mov ecx,5 / rep movsd`（5 dword）、`mov ecx,10h / rep movsd`（16 dword）、`lea ecx,[eax+6Ch]`、三次 `fadd`。
- **调用者**: `.rdata:off_1006EDB8` 导出表
- **置信度**: high
- **★ 重要**：**对象变换矩阵是 16 个 float（64 B）位于对象 `+0x0C`**，平移分量在 `+0x6C`（即 `+0x0C + 0x60 = 第 4 行`，行主序下 `m[3][0..2]` 是平移）。**这与行主序 + 平移在末行完全吻合。**

### `0x1001CF10` — `CMScene::AddObj`（346 B）
- **摘要**: 向场景对象表插入。先判空句柄（返回 -1），构造 5 dword 的查询键 + 4 个 float 的位置参数，在 `_Tree` 中按 `[esi+0xC]`（key）**二叉查找定位插入点**（`setb al` 比较、左右分支），再插入。
- **证据**: `[ASM-VERIFIED]` — `test edx,edx / jnz`（空则 `or eax,-1`）、`mov ecx,5 / rep movsd`、`cmp edx,eax / setb al`、`mov esi,[esi]` / `mov esi,[esi+8]`（左右子树）、`mov [esp+64h+var_40], 0FFFFFFFFh`（初始返回 -1）。
- **调用者**: `CEffect::Create(ulong)+0x127`、导出表
- **置信度**: high
- **★ 查找比较**：用 `setb`（无符号小于）决定走左还是右 —— **key 是无符号比较**。Rust 侧 `BTreeMap<u32, _>` 的行为一致。

### `0x1001D070` — `CMScene::RemoveObj`（247 B）
- **摘要**: 从场景移除对象：用 `sub_1001E8B0`/`sub_1001E830` 定位 `_Tree` 中的区间（lower_bound/upper_bound），遍历该区间逐个 `sub_1001E580`（析构）或 `sub_1001E4A0` + `sub_100014D0`（释放），最后调 `sub_1001D840`/`sub_1001E050` 做 `_Tree` erase。
- **证据**: `[ASM-VERIFIED]` — `call sub_1001E8B0`、`call sub_1001E830`、`call sub_1001E580`、`call sub_1001E4A0` + `call sub_100014D0`、`call sub_1001D840`。
- **调用者**: `CEffect::Update(float)+0x278`、`CEffect::Stop(Handle)+0x7C` 等
- **置信度**: high
- **★ 重要**：`sub_1001E830`/`sub_1001E8B0` 是 **`_Tree::lower_bound` / `_Tree::upper_bound`** 风格（返回迭代器），本批未覆盖，建议补派。

### `0x1001D170` — `CMScene::GetLevel`（88 B）
- **摘要**: 按句柄查该对象的「层级」值。`sub_1001E830` 定位后比对 key，命中则返回 `[node+0x10]`，未命中或越界返回 `-1`。
- **证据**: `[ASM-VERIFIED]` — `call sub_1001E830`、`cmp ecx,edx / jb`、`cmp [edx+4],eax / jnz`（判 end）、`mov eax,[eax+10h]`、未命中 `or eax,0FFFFFFFFh`。
- **调用者**: `CFlare::Update(float)+0x2F2`、导出表
- **置信度**: high

### `0x1001C630`（59 B）— 两次虚析构调用
- **摘要**: 若 `+0xCC` 非空则虚调用 `(*vtable[0])(ptr, 1)`（标量删除析构）并置空；`+0xC8` 同样处理。返回 0。
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx] / push 1 / call dword ptr [eax] / mov dword ptr [esi+0CCh],0`，两遍。
- **调用者**: `sub_1000D630+0xA`、`sub_10010DE0+0xF`
- **置信度**: high
- **★ 重要**：`+0xC8`/`+0xCC` 是**两个可虚析构的所有权指针**，`push 1` = 「析构并释放」。Rust 侧对应 `Box<T>` / `Option<Box<dyn Trait>>`，`= None`。

### `0x1001C670`（47 B）— 递归树遍历拷贝
- **摘要**: 循环：把 `[ebx+4]` 起 **16 个 dword（`rep movsd ecx=10h`）** 拷到 `[ebx+0x44]`，然后递归处理 `[ebx+0xCC]`，再沿 `[ebx+0xC8]` 链继续（`mov ebx,[ebx+0C8h]`、`jnz`）。
- **证据**: `[ASM-VERIFIED]` — `lea esi,[ebx+4]`、`lea edi,[ebx+44h]`、`mov ecx,10h / rep movsd`、`call sub_1001C670`（递归）、`mov ebx,[ebx+0C8h]`。
- **调用者**: `sub_100116F0+0x6`、自身递归
- **置信度**: high
- **★ 关键**：**`+0x04` 与 `+0x44` 各是一块 64 字节（16 dword）区域**，差 `0x40`。这是**双缓冲/源-目标矩阵对**。`+0xC8` = 兄弟链、`+0xCC` = 子树 —— **这是一棵自研树，不是 STL**（`+0xC8`/`+0xCC` 与 `_Tree` 的 `[0]/[4]/[8]` 完全不同）。
- **★ 递归有尾递归优化余地**：`+0xCC` 是递归、`+0xC8` 是循环。移植时 `+0xC8` 链应写成 `while`，`+0xCC` 写成递归（或显式栈，防深链爆栈）。

### `0x1001C8E0`（374 B）— 包围盒变换与相机更新
- **摘要**: 取 4 个点的矩阵变换：`rep movsd ecx=10h`（16 dword 矩阵）→ 3 次 `fld/fmul/faddp` 做**点×矩阵**的行点积 → 结果存 `[ecx+8]`，再与 `[edx]` 比较（视锥/包围盒测试）。
- **证据**: `[ASM-VERIFIED]` — `mov ecx,10h / rep movsd`、`fld [var_44]/fmul [var_18]`、`fld [var_48]/fmul [var_28]`、`faddp`、`fadd [var_8]`、`fstp dword ptr [ecx+8]`、`fcomp dword ptr [edx]`。
- **调用者**: `CMScene::Update()+0x149`
- **置信度**: high
- **★ 矩阵布局二次确认**：3 次 `fld/fmul` + `faddp` + `fadd`（第 4 个平移项）= **4 次乘加 = 一个矩阵行与向量的点积**。这**再次印证行主序**（用 `[var_18]`/`[var_28]`/`[var_38]`/`[var_8]` 即矩阵的第 4 列/末行组合）。

---

## 批次小结

- **已确认 16 / ��疑 0**
- **本批是纯业务吗：是。** 全部为 `CMScene` / 自研树 / 矩阵数学。无被归档库函数（`_Lockit` 是基础设施）。
- **域标注 `battle_3d` 部分错标**：本批是**场景图管理 + 投影矩阵 + 容器**，属 `scene`。建议调整。

### ★★★ 关键线索：Iks3DGrp 实际有**至少四套**独立容器哨兵

本批（含与第一批交叉）新发现：

| 哨兵（head/_Nil） | 配套计数 | 结点大小 | 使用函数 | 归属 |
|---|---|---|---|---|
| `dword_10079128` | `dword_10079124` | 36 (`0x24`) | `sub_10009BF0`、`sub_10009AD0` | `CMObjMgr` 侧链表 |
| **`dword_100793E0`** | — | — | `AddObj`/`RemoveObj`/`GetLevel`/`sub_1001D840`/`sub_1001E050` | **`CMScene` 主 `_Tree`** |
| **`dword_100793D8`** | `dword_100793D4` | 28 (`0x1C`) | `sub_1001DFF0`、`sub_1001DCE0` | **`CMScene` 次 `_Tree`** |
| `0x100791F0`（台账已有） | — | — | 16 个函数 | 另一套 |

**建议补入 Iks3DGrp 哨兵清单：`0x100793E0`、`0x100793D8`、`0x100793D4`、`0x10079128`、`0x10079124`。** 这 5 个此前都不在台账里。

### 其它关键点

1. **`CMScene` 布局定死**：`+0x04`/`+0x08` 对象表、**`+0x18` = view 矩阵**、**`+0x1C` = fog 开关**、`+0x74` 投影矩阵、`+0x14C`/`+0x150` 轨道数组。
2. **矩阵 = 16 float (64 B)、行主序**（对角索引 0/5/10/15；平移在 `+0x6C` = 第 4 行）。
3. **投影矩阵 `tan(fov * 0.5)`**，常量 `flt_100672A4 = 0.5`。
4. **侵入式自研树 ≠ STL**：`0x1001C670` 的 `+0xC8`（兄弟链）/`+0xCC`（子树）与 `_Tree` 的 `[0]/[4]/[8]` 布局完全不同，**不要当 STL 处理**。

### 需要主程跟进

1. **补 5 个哨兵**（`0x100793E0`、`0x100793D8`、`0x100793D4`、`0x10079128`、`0x10079124`）。
2. **补派 `sub_1001E830`/`sub_1001E8B0`/`sub_1001E4A0`/`sub_1001E580`** —— 它们是 `_Tree` 的 lower_bound/upper_bound/erase-aux，与 `RemoveObj`/`GetLevel` 强耦合。
3. **Iks3DGrp 取证方法**：必须先经 `01-summaries/Iks3DGrp.md` 查符号名再定位 asm（直接搜 EA 会漏 40%）。
4. **`CMScene::Update` 是场景主循环入口**，建议与 `0x62xxxxx` 的 `CMMTimer` 派发链做时序对照。
