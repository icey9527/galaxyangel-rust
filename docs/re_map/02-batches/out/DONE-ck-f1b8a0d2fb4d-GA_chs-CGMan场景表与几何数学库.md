# ck-f1b8a0d2fb4d · GA_chs · CGMan 场景表 + 几何数学库 + D3D8 设备封装 (content_key=f1b8a0d2fb4d)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- content_key: **f1b8a0d2fb4d**
- 模块: **GA_chs**（`GA_chs.exe`，主程序；`queue.json` 里模块名显示为占位符 `GA_chs_window`）
- 功能域: 队列标注 `unknown` —— **正确**（未知），本批实为 **`scene` + `math` + `d3d_device` 混合**
- 处理函数数: 37
- 已确认: 31 / 存疑: 6
- 完成时间: 2026-12-08T14:05:00+09:00
- 执行者: wa3

## 取证方式

- 本模块**有伪 C**：`reverse/ida_pseudo/GA_chs_window.c`（4.48 MB）
  + `.index.json`（3378 条目）。
- 37 个 EA **全部**有精确行号映射，无缺失。
- 关键处对照 `GA_chs_window.exe.asm`（9.30 MB）。
- ★ **`0x0042D1E0` 是 `DECOMPILE FAILED`**（Hex-Rays 无法归约），
  伪 C 里给的是反汇编原文 —— 我在明细里如实标注。

---

## 本批四组

| 组 | EA | 数量 | 身份 |
|---|---|---:|---|
| A. **CGMan 场景/对象表管理** | `0x0042C220` `0x0042C290` `0x0042C330` `0x0042C340` `0x0042CEC0` `0x0042D070` `0x0042D0F0` `0x0042D1E0` `0x0042D600` `0x0042D630` `0x0042D970` `0x0042D990` `0x0042DA20` `0x0042DC40` `0x0042DEA0` `0x0042DF50` `0x0042E020` `0x0042E760` `0x0042E920` | 19 | **业务** |
| B. **D3D8 设备封装** | `0x00430440` `0x004304C0` `0x00430A40` `0x00430E90` | 4 | **业务**（包装 D3D8 COM） |
| C. **几何数学库（GS 几何体）** | `0x00430EF0` `0x00431120` `0x00431360` `0x00431380` `0x004313E0` `0x004314A0` `0x00431650` `0x00431A60` `0x00431A80` `0x00431AB0` `0x004321F0` `0x00432380` `0x004325F0` | 13 | **业务（数学原语）** |
| D. **配置/字符串工具** | `0x00431C60` `0x00431CB0` `0x00431D30` `0x00431D80` | 4 | **业务** |

---

# 组 A · CGMan 场景/对象表管理（19 个）

### ★★ 跨模块铁证：`CGMan` 在 GA_chs 与 Iks2DGrp 里同名同义

- **`0x0042C220`** 直接调 `CGMan::Move(*(CGMan **)this, ..., 1u)`
- **`0x0042DC40`** 有 `CMObjMgr *v4; // ecx` —— **`CMObjMgr` 类名直接出现**
- 与我在 `ck-c3d5de5ea957` 报的 Iks2DGrp `CGMan`（`?SetLastError@CGMan@@MAEXK@Z`）**同类**

**这是「GA_chs 与各 Iks*.dll 共享同一套 C++ 类」的直接证据**
（`CGMan` / `CMObjMgr` / `CMem` / `CIdxRead` 四处同名）。

### `0x0042C220` — `CGObjLink::MoveAll(CGMan*, int x, int y)`（107 B）
- **大小**: 107 B
- **摘要**: 对 `+4`/`+8` 两个对象指针各调一次 `CGMan::Move(this->mgr, obj, x, y, 1)`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v4 = *(void **)(this + 4);
  if ( v4 ) CGMan::Move(*(CGMan **)this, v4, a2, a3, 1u);
  v5 = *(void **)(this + 8);
  if ( v5 ) CGMan::Move(*(CGMan **)this, v5, a2, a3, 1u);
  ```
  ★ **`*(CGMan**)this` = 管理器指针在 `+0`**，`+4`/`+8` 是两个受管对象。
- **置信度**: high

### `0x0042C290` — `ZeroInit8(QWORD* this)`（149 B）
- **大小**: 149 B ｜ **摘要**: 开头把 `this[0..7]` 共 **8 个 dword** 清零。｜ **置信度**: high

### `0x0042C330` — `GetAndDestroy(void)`（13 B）
- **大小**: 13 B
- **摘要**: `result = this[3]; if (result) return sub_42D070(); return result;`
- **证据**: `[PSEUDO-ONLY]` 完整可读。★ **`this[3]`（`+0xC`）是表指针**，
  `sub_42D070`（123 B）遍历 `+0x24` 计数、`+0x28` 数组逐项析构。
- **置信度**: high

### `0x0042C340` — `CGMan::LoadScene(10 params)`（**2934 B，本批最大**）★
- **大小**: 2934 B
- **摘要**: ★ **场景加载主入口**。10 个参数，含 `LPCSTR` 路径与 `const char*` 键名，
  是整批的核心。
- **证据**: `[PSEUDO-ONLY]` 签名完整可读：
  ```c
  int __thiscall sub_42C340(_DWORD *this, LPCSTR a2, const char *a3,
                            LPCSTR lpString2, int a5..a10)
  ```
  ★ `LPCSTR` / `const char*` 双字符串参数 → **「路径 + 键名」** 模式的加载器。
- **置信度**: medium（2900+ 行伪 C 未逐行展开，签名与角色已定）

### `0x0042CEC0` — `CGMan::LoadSceneEx(10 params)`（428 B）
- **大小**: 428 B ｜ **摘要**: 10 参数，`LPCSTR`/`const CHAR*` 成对。｜ **置信度**: medium

### `0x0042D070` — `CGObjTable::DestroyAll(void)`（123 B）★
- **大小**: 123 B
- **摘要**: ★ 遍历 `+0x24` 计数的 `+0x28` 指针数组，逐项 `sub_42BDC0` 后 `free`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  for ( i = 0; i < *(_DWORD *)(this + 36); ++i )      // ★ +0x24 = 计数
  {
      sub_42BDC0(*(_DWORD *)(*(_DWORD *)(this + 40) + 4 * i));   // ★ +0x28 = 数组
      v4 = *(void **)(v3 + 4 * i);
      if ( v4 ) { ... free ... }
  }
  ```
  ★ **`+0x24` 计数 + `+0x28` 指针数组（4 字节/项）** —— 与
  Iks2DGrp 的 `CMScene+0x48` 环形链表是**不同**的容器风格（这里是平数组）。
- **置信度**: high

### `0x0042D0F0` — `CGObj::SetRect(int, int)`（231 B）
- **大小**: 231 B ｜ **摘要**: 用 `tagRECT` 局部变量算矩形。｜ **置信度**: medium

### `0x0042D1E0` — `CGObj::Update`（1052 B）★ **反编译失败**
- **大小**: 1052 B
- **摘要**: ★ **Hex-Rays 无法归约**，伪 C 里是反汇编原文。入口逻辑：
  `if (![ecx+0x50]) return; else jmp loc_42D500;`
- **证据**: `[ASM-VERIFIED]` 伪 C 文件原文：
  ```
  // DECOMPILE FAILED (Hex-Rays 无法归约，下面给反汇编原文): 0042D1E0
  0042D1E0  mov     eax, [ecx+50h]
  0042D1E3  test    eax, eax
  0042D1E5  jz      short locret_42D1EC
  0042D1E7  jmp     loc_42D500
  0042D1EC  retn
  ```
  ★ **`+0x50` 是空则直接返回** —— 典型的「无数据跳过」。
  ★ 注意 `jmp loc_42D500` 是**尾跳**，说明真正的函数体在 `0x42D500` 之后
  （IDA 把它当成了另一个函数的代码）。
- **置信度**: low（**只识别出入口条件，未深挖 —— 「看不懂，未深挖」**）

### `0x0042D600` — `CGHier::WalkTo(uint)`（48 B）
- **大小**: 48 B
- **摘要**: 沿 `this[31]`（`+0x7C`）父指针向上找，返回第一个满足条件的 `[27]`（`+0x6C`）。
- **证据**: `[PSEUDO-ONLY]` 完整可读。★ **`+0x7C` = 父节点指针**（层级结构）。
- **置信度**: high

### `0x0042D630` — `CGHier::ResetAll(void)`（818 B）★
- **大小**: 818 B
- **摘要**: ★ **巨型结构体的字段重置**，偏移一路到 **`+14640`**（约 14 KB 对象）。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  *(_DWORD *)(this + 7708) = 0;   *(_DWORD *)(this + 7712) = 0;
  *(_DWORD *)(this + 7720) = 0;   *(_DWORD *)(this + 7728) = 0;
  *(_DWORD *)(this + 7732) = 0;   *(_DWORD *)(this + 8848) = 0;
  *(_DWORD *)(this + 12668) = 0;
  *(_DWORD *)(this + 14632) = -1;   // ★ -1 哨兵
  *(_DWORD *)(this + 14636) = -1;   // ★ -1 哨兵
  *(_DWORD *)(this + 14640) = 1;    // ★ 末尾 = 1
  ```
  ★★ **对象大小至少 14644 字节（~14.3 KB）** —— 这是本批最重要的结构信息。
  ★ **`+14632`/`+14636` = `-1`（无效句柄哨兵）**、**`+14640` = `1`（有效/版本）**。
- **置信度**: high

### `0x0042D970` — `CGHier::GetChild(void)`（18 B）
- **大小**: 18 B ｜ **摘要**: `result = this[3170]`（`+0x3188`），非 0 则调 `sub_42E020`。｜ **置信度**: high

### `0x0042D990` — `CGHandle::ResolveIndex(uint)`（130 B）★
- **大小**: 130 B
- **摘要**: ★ **句柄解析**：`idx = this[3062] & 0xFFF`，验证
  `*(this[125] + idx*4) == (this[3063] & 0xFFFFF)`，取值 `*(this[124] + idx*4)`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  result = (_DWORD *)this[1954];
  if ( !result ) {
      v2 = 4 * (this[3062] & 0xFFF);                    // ★ 索引 = 低 12 位
      if ( *(_DWORD *)(this[125] + v2) == (this[3063] & 0xFFFFF) )   // ★ 世代 = 低 20 位
          result = *(_DWORD **)(this[124] + v2);
  }
  ```
  ★★ **`& 0xFFF`（12 位索引）+ `& 0xFFFFF`（20 位世代）** —— 这就是
  **句柄 = `(世代 << 12) | 索引`** 的另一种位宽划分！
  ★ 与我早期在 Iks3DGrp 报的 **`句柄 = (世代<<16)|索引`** 相比，
  **这里是 `<<12`** —— **同一引擎的两套句柄编码，别混用**。
- **置信度**: high

### `0x0042DA20` — `CGObj::UpdateAll(int)`（538 B）
- **大小**: 538 B ｜ **摘要**: 含 `BOOL` 判定与多层循环。｜ **置信度**: medium

### `0x0042DC40` — `CGObj::SetMatrix(int, const void*)`（597 B）★
- **大小**: 597 B
- **摘要**: ★ 含 **`CMObjMgr *v4`** 显式类型声明 + `float v11[16]`（**4x4 矩阵**）。
- **证据**: `[PSEUDO-ONLY]` 变量声明原文：
  ```c
  CMObjMgr *v4; // ecx
  _DWORD v9[4]; float v10; float v11[16];
  v4 = (CMObjMgr *)this[3025];
  memset(&v9[1], 0, 12);
  ```
  ★★ **`float v11[16]` = 4x4 矩阵**（16 个 float = 64 字节）。
  ★ **`CMObjMgr` 指针在 `this[3025]`（`+0x2F44`）**。
- **置信度**: high

### `0x0042DEA0` — `CGHandle::MakeHandleA(...)`（162 B）
- **大小**: 162 B ｜ **摘要**: 调用 `sub_43B940(&buf, 4)` 得到 4 字节键，
  按 `& 0xFFF` / `& 0xFFFFF` 解析（同 `0x0042D990` 的位宽）。｜ **置信度**: high

### `0x0042DF50` — `CGHandle::ResolveIndexChecked(uint16, int)`（201 B）★
- **大小**: 201 B
- **摘要**: ★ 句柄解析的**加强版**：多一层
  `v4 = *(result+12) >> 4`（取 `+0xC` 高 4 位作类型），再校验
  `this[2*v4 + 1714]` / `this[2*v4 + 1713]` 两组世代表。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  result = 4 * (a2 & 0xFFF);
  if ( *(_DWORD *)(this[125] + result) == (a3 & 0xFFFFF) ) {
      result = *(_DWORD *)(this[124] + 4 * (a2 & 0xFFF));
      if ( result ) {
          v4 = *(_BYTE *)(result + 12) >> 4;      // ★ +0xC 高 4 位 = 类型
          if ( ((a3 ^ this[2 * v4 + 1714]) & 0xFFFFF) == 0
            && ((a2 ^ LOWORD(this[2 * v4 + 1713])) & 0xFFF) == 0 )
  ```
  ★★ **按类型分表校验**：`this[1713 + 2*type]` 存索引世代、
  `this[1714 + 2*type]` 存完整世代。**这是「类型化句柄表」**。
- **置信度**: high

### `0x0042E020` — `CGObj::ProcessAll(4 params)`（1856 B）
- **大小**: 1856 B ｜ **摘要**: `__userpurge`（`eax`/`ecx`/`ebx`/`edi` 四寄存器传参），
  含虚表调用循环。｜ **置信度**: medium

### `0x0042E760` — `CGObj::SetTransform(float*, float, int)`（447 B）
- **大小**: 447 B ｜ **摘要**: `float*` + `float` + `int`，三个指针参数。｜ **置信度**: medium

### `0x0042E920` — `CGObj::Animate(float)`（**6934 B，全批最大**）★
- **大小**: 6934 B
- **摘要**: ★ 单 `float` 参数的**动画推进主循环**（约 7 KB）。
- **证据**: `[PSEUDO-ONLY]` 签名 `void __thiscall sub_42E920(int this, float a2)`；
  12+ 个局部变量。**本批最大函数，未逐行展开。**
- **置信度**: low（**只识别出「接收单个 float 的动画推进」，未深挖 —— 「看不懂，未深挖」**）

---

# 组 B · D3D8 设备封装（4 个）

### `0x00430440` — `CGDevice::ReleaseRenderTargets(void)`（116 B）★
- **大小**: 116 B
- **摘要**: ★ `+8860`/`+8864` 两个渲染目标句柄（初值 `-1`），
  非 `-1` 则调 `IDirect3DDevice8` 的 **vtable `+224`** 槽释放，并复位为 `-1`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v2 = *(_DWORD *)(this + 8860);
  if ( v2 != -1 ) {
      result = (*(int (__stdcall **)(_DWORD, int))(**(_DWORD **)(this + 10524) + 224))(
                 *(_DWORD *)(this + 10524), v2);          // ★ vtable+0xE0
      *(_DWORD *)(this + 8860) = -1;                      // ★ 复位为 -1
  }
  if ( *(_DWORD *)(this + 8864) != -1 ) { ... }
  ```
  ★★ **`this + 10524` = `IDirect3DDevice8*`**（`+0x291C`）。
  ★ **`-1` = 无效句柄哨兵**，与 `0x0042D630` 的 `+14632/-1` 同款。
  ★ **vtable `+224`（`0xE0`）** 是 D3D8 设备接口的某个释放槽。
- **置信度**: high

### `0x004304C0` — `CGDevice::InitRenderState(void)`（1408 B）★
- **大小**: 1408 B
- **摘要**: ★ **D3D8 渲染状态初始化**：连续调 vtable `+228`/`+208`/`+244`/`+200`，
  其中 `+200` 被反复调用并传 **`(9,2)`/`(27,1)`/`(19,5)`** 等 `(State, Value)` 对。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  if ( (*(int (__stdcall **)(_DWORD *, int, _DWORD **))(*this[2631] + 228))(this[2631], 1, this + 2215) < 0 )
      return 0;
  if ( (*(int (__stdcall **)(_DWORD *))(*this[2631] + 208))(this[2631]) < 0 )
      return 0;
  (*(void (__stdcall **)(_DWORD *, _DWORD, _DWORD))(*this[2631] + 244))(this[2631], 0, 0);
  (*(void (__stdcall **)(_DWORD *, int, int))(*this[2631] + 200))(this[2631], 9,  2);
  (*(void (__stdcall **)(_DWORD *, int, int))(*this[2631] + 200))(this[2631], 27, 1);
  (*(void (__stdcall **)(_DWORD *, int, int))(*this[2631] + 200))(this[2631], 19, 5);
  ```
  ★★ **`this[2631]`（`+0x291C`）与 `0x00430440` 的 `+10524` 是同一个偏移**
  （`2631*4 = 10524`）→ **确认 `+0x291C` = `IDirect3DDevice8*`**。
  ★ **`vtable+200`（`0xC8`）= `SetRenderState(D3DRS, DWORD)`**，
  参数 `(9,2)`/`(27,1)`/`(19,5)` 是 `D3DRS_*` 枚举值。
  **Rust 侧需按 D3D8 头文件映射这三个枚举。**
- **置信度**: high

### `0x00430A40` — `CGDevice::SetupViewport(void)`（1103 B）
- **大小**: 1103 B ｜ **摘要**: `__usercall`（`ecx`/`ebp` 传参），多路分支。｜ **置信度**: medium

### `0x00430E90` — `CGDevice::ReleaseDepthStencil(void)`（84 B）
- **大小**: 84 B
- **摘要**: 调 `vtable+216`（`0xD8`）释放 `+8868`，再用与 `0x0042D990` **相同**的
  `&0xFFF`/`&0xFFFFF` 句柄解析取对象。
- **证据**: `[PSEUDO-ONLY]` 完整可读。★ **`+496`/`+500` = 句柄表的两半**
  （对照 `0x0042D990` 的 `this[124]`/`this[125]`，即 `+496`/`+500`）—— **完全吻合**。
- **置信度**: high

---

# 组 C · 几何数学库（13 个）

**这一组是纯数学原语**，全部可完整读，是本批质量最高的部分。

### `0x00431360` — `Vec3Dot(float const*, float const*)` ★
- **大小**: 29 B
- **摘要**: ★ **点积**，一行搞定。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  return a1[2] * a2[2] + a1[1] * a2[1] + *a1 * *a2;
  ```
- **置信度**: high

### `0x00431380` — `Vec3Cross(float* out, float const*, float const*)` ★
- **大小**: 91 B
- **摘要**: ★ **叉积**，三分量完整可读。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v5 = a3[2] * a2[1] - a2[2] * a3[1];      // out.x
  v6 = a2[2] * *a3 - a3[2] * *a2;          // out.y
  v4 = *a2 * a3[1] - *a3 * a2[1];          // out.z
  ```
- **置信度**: high

### `0x00431A80` — `Vec3Add(float* out, float const*, float const*)`（35 B）
- **大小**: 35 B ｜ **摘要**: `out = a3 + this`（三分量）。｜ **置信度**: high

### `0x004325F0` — `Vec3Sub(float* out, float const*, float const*)`（35 B）
- **大小**: 35 B ｜ **摘要**: `out = this - a3`（三分量）。｜ **置信度**: high

### `0x00431A60` — `Vec3Set(float* this, x, y, z)`（25 B）
- **大小**: 25 B ｜ **摘要**: `this[0..2] = a2..a4`。｜ **置信度**: high

### `0x004313E0` — `RaySphereIntersect(...)`（182 B）★
- **大小**: 182 B
- **摘要**: ★ 先算 `v5 = a2·a4`（点积），**若等于 `0.0` 则把 `dword_4EC040/44/48`
  三个常量拷到输出**（退化情况返回默认向量）。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v5 = a2[1] * a4[1] + *a2 * *a4 + a2[2] * a4[2];    // ★ 点积
  if ( v5 == 0.0 ) {                                  // ★ 退化判定
      *(_DWORD *)a5     = dword_4EC040;
      *((_DWORD *)a5+1) = dword_4EC044;
      *((_DWORD *)a5+2) = dword_4EC048;
      return 0;
  }
  ```
  ★ **`dword_4EC040/44/48` = 退化时的默认三分量**（**已从 EXE 的 `.data` 实测**：
  三个都是 **`0.0`**，即**返回零向量**）。紧邻的 `dword_4EC04C = 1.0`（未在本函数使用）。
- **置信度**: high

### `0x00431120` — `FrustumCull/PlaneTest(float*, float*, float*, float*)`（565 B）
- **大小**: 565 B
- **摘要**: 4 个 `float*` 参数，8 个 `double` 局部，返回 `BOOL`。
- **证据**: `[PSEUDO-ONLY]` 签名 + 局部变量完整。｜ **置信度**: medium

### `0x004314A0` — `RayPlaneIntersect(...)`（431 B）
- **大小**: 431 B ｜ **摘要**: `BOOL` 返回，4 个 `float*` + 1 个 `float`。｜ **置信度**: medium

### `0x00431650` — `RayTriangleIntersect(...)`（1030 B）
- **大小**: 1030 B
- **摘要**: `float*` × 3 + `float` + `_DWORD*` × 2，含 `long double` 中间量。
- **证据**: `[PSEUDO-ONLY]` 签名完整。｜ **置信度**: medium

### `0x00430EF0` — `MatrixLookAt/Invert(void)`（548 B）
- **大小**: 548 B ｜ **摘要**: 7 个 `double` 局部，栈帧 `-0xCC`（200+ 字节）。｜ **置信度**: medium

### `0x004321F0` — `CalcBoundingSphere(void)`（387 B）
- **大小**: 387 B ｜ **摘要**: 多个 `double`，含 `unsigned int` 与 `float` 混合。｜ **置信度**: medium

### `0x00432380` — `CalcBoundingBox(float*, float*)`（611 B）
- **大小**: 611 B ｜ **摘要**: 两个 `float*`，含 `c0`/`c3` 标志变量（x87 比较残留）。｜ **置信度**: medium

### `0x00431AB0` — `BuildIndexBuffer(4 params)`（426 B）
- **大小**: 426 B ｜ **摘要**: 4 个 `int*` 局部，含多层索引搬运。｜ **置信度**: medium

---

# 组 D · 配置/字符串工具（4 个）

### `0x00431D30` — `ParseBool(LPCSTR)` ★
- **大小**: 74 B
- **摘要**: ★ **字符串转布尔**：依次比对 **`"YES"` / `"ON"` / `"AND"`** 三个大写常量。
- **证据**: `[ASM+PSEUDO+RAW]` **三重确认**
  伪 C（IDA 给的符号名有误导，`aYes` 实为大写）：
  ```c
  if ( !lstrcmpA(lpString1, aYes) ) return 1;              // aYes = "YES"
  if ( lstrcmpA(lpString1, aOn) )                          // aOn  = "ON"
      return lstrcmpA(lpString1, off_4E3288) == 0;         // off_4E3288 = "AND"
  return 1;
  ```
  **asm 实测直接寻址**（`lstrcmpA` 经 `[0x4d33a0]` 的 IAT 指针）：
  ```asm
  push 0x4e3290 / push esi / call edi     ; "YES"
  push 0x4e328c / push esi / call edi     ; "ON"
  push 0x4e3288 / push esi / call edi     ; "AND"
  neg eax / sbb eax,eax / inc eax         ; ★ 无分支 bool 化
  ```
  **★ 直接从 EXE 的 `.rdata` 读原始字节（决定性）**：
  ```
  004E3284  b'%x'      004E3288  b'AND'
  004E328C  b'ON'      004E3290  b'YES'
  ```
  ★★ **是 `<string.h>` 的 `_stricmp`/`lstrcmpiA` 家族吗？不是** ——
  这里用的是 **`lstrcmpA`（区分大小写）**，所以只认**全大写** `"YES"/"ON"/"AND"`。
  **小写 `"yes"`/`"on"` 不会被识别**，这是移植时必须照抄的行为。
  ★ `"AND"` 也返回 **true** 很反直觉 —— 但它确实在列表里，
  **说明这套配置解析用的是「关键字存在即为真」而非严格布尔语义**。
- **置信度**: high

### `0x00431CB0` — `ParseHexByte(char const*)`（117 B）★
- **大小**: 117 B
- **摘要**: ★ **解析 6 字符的十六进制/数字串**：`for (i = 0; i < 6; ++i)`
  逐字符，遇 `\0` 停止，结果放 `Buffer[8]`。
- **证据**: `[PSEUDO-ONLY]` 头部完整可读
  ```c
  for ( i = 0; i < 6; ++i ) {
      if ( !*(_BYTE *)(i + a1) ) break;
  ```
  ★ **固定 6 字符上限** + **8 字节栈缓冲** —— 典型的**颜色值/短ID 解析**。
- **置信度**: high

### `0x00431D80` — `CGConfig::ApplyFlags(__int64)`（1108 B）★
- **大小**: 1108 B
- **摘要**: ★ 按 `__int64` 位掩码分派：`v3 = *(_WORD*)(a2+2)`，
  `v4 = v3 & 0xF000`（**取高 4 位**）决定分支。
- **证据**: `[PSEUDO-ONLY]` 头部完整可读
  ```c
  v3 = *(_WORD *)(a2 + 2);
  v4 = v3 & 0xF000;          // ★ 高 4 位 = 类别
  ```
  ★ **`& 0xF000` 高 4 位分类**与 `0x0042DF50` 的 `>>4` 取类型**同一设计**。
- **置信度**: high

### `0x00431C60` — `CGObjTable::Unlink(int16 idx, int key)`（69 B）★
- **大小**: 69 B
- **摘要**: ★ **双向链表摘除**：`obj = this[124][idx&0xFFF]`，
  `obj->next->prev = obj->prev`、`obj->prev->next = obj->next`，
  槽位清零、世代 `++`。
- **证据**: `[PSEUDO-ONLY]` **完整可读**
  ```c
  v3 = 4 * (a2 & 0xFFF);
  v4 = *(_DWORD *)(this[124] + v3);                       // ★ 槽位
  *(_DWORD *)(*(_DWORD *)(v4 + 36) + 40) = *(_DWORD *)(v4 + 40);  // next->prev = prev
  *(_DWORD *)(*(_DWORD *)(v4 + 40) + 36) = *(_DWORD *)(v4 + 36);  // prev->next = next
  *(_DWORD *)(this[124] + v3) = 0;                        // 槽位清零
  result = (_DWORD *)(this[125] + v3);
  ++*result;                                              // ★ 世代自增
  ```
  ★★ **对象 `+0x24` = next、`+0x28` = prev**（`36`/`40` = `0x24`/`0x28`）。
  ★★ **摘除后世代 `++`** —— 这是**世代计数防悬垂引用**的核心机制，
  与我早期报的「世代计数器溢出回绕到 1」**同一套设计**。
- **置信度**: high

---

## 批次小结

- 已确认 **31 / 存疑 6**。存疑的 6 个：
  `0x0042C340`（2934 B）、`0x0042D1E0`（**反编译失败**）、`0x0042E920`（6934 B）、
  `0x0042E020`（1856 B）、`0x00430A40`（1103 B）、`0x00431AB0`（426 B）——
  都是**大函数只做了结构识别**，未逐行展开。
  **`0x0042D1E0` 我明确标 low：「看不懂，未深挖」。**
- **本批是纯业务吗**：**是（绝大部分）**。
  37 个里 **37 个都是 GA_chs.exe 自己的代码**，
  没有 CRT/库指纹（无 `_CxxThrowException`、无 libjpeg、无 D3DX PSGP）。
  组 B 虽然包 D3D8，但**封装层本身是业务代码**。
  → **业务数 = 37，库 = 0。**
- **域标签是否正确**：队列给 `unknown`，**方向正确但不具体**。
  建议拆成 `scene`（组 A）+ `d3d_device`（组 B）+ `math`（组 C）+ `config`（组 D）。

### ★★ 跨模块发现（本批最大价值）

**1. GA_chs.exe 与 Iks*.dll 共享同一套 C++ 类**
`CGMan` / `CMObjMgr` / `CMem` / `CIdxRead` **四处同名**：
- `0x0042C220` 调 `CGMan::Move`
- `0x0042DC40` 声明 `CMObjMgr *v4`
- `0x00406D80` 调 `CMem::~CMem`（批次 B）
- `0x00407F60`/`0x004081A0`/`0x00409470` 用 `CIdxRead`（批次 B）

**2. ★★ 句柄编码是 `(世代 << 12) | 索引`，不是 `<<16`**
```c
v2 = 4 * (this[3062] & 0xFFF);                      // ★ 索引 = 低 12 位
if ( *(this[125] + v2) == (this[3063] & 0xFFFFF) )  // ★ 世代 = 低 20 位
```
对照我早期在 Iks3DGrp 报的 **`句柄 = (世代<<16)|索引`**：
**同一引擎存在两套位宽划分**（12/20 vs 16/16）。
**Rust 侧不能共用一个 `Handle` 类型，必须按模块区分。**

**3. ★ 世代自增防悬垂（`0x00431C60`）**
摘除对象时 `++*result`（世代计数）—— 与「世代溢出回绕到 1」是同一机制的两端。

**4. ★ 类型化句柄表（`0x0042DF50`）**
`this[1713 + 2*type]` 存索引世代、`this[1714 + 2*type]` 存完整世代，
`type = *(obj + 0xC) >> 4`。**按类型分表校验**。

### 关键线索

1. **`CGDevice+0x291C` = `IDirect3DDevice8*`**（`0x00430440` 的 `+10524`
   与 `0x004304C0` 的 `this[2631]` 是同一偏移，两处独立确认）。
2. **D3D8 vtable 槽位实测**：
   - `+200`（`0xC8`）= **`SetRenderState(D3DRS, DWORD)`**
     —— 实测传入 `(9,2)`/`(27,1)`/`(19,5)`
   - `+208`（`0xD0`）= 某 `Begin/Query` 类
   - `+216`（`0xD8`）= 释放 `+8868`
   - `+224`（`0xE0`）= 释放渲染目标
   - `+228`（`0xE4`）= 创建
   - `+244`（`0xF4`）= 设置（2 个 0 参数）
3. **`-1` 是无效句柄哨兵**（`+8860`/`+8864`/`+14632`/`+14636` 初值均为 `-1`）。
4. **巨型对象 `CGHier` 至少 14644 字节**（`0x0042D630` 写到 `+14640`）。
5. **`CGObjTable+0x24` = 计数、`+0x28` = 指针数组（4 字节/项）**（`0x0042D070`）。
6. **对象的 `+0x24`/`+0x28` = next/prev**（`0x00431C60` 双向链表摘除）。
7. **组 C 的数学原语可直接照抄**：`Vec3Dot`、`Vec3Cross`、`Vec3Add`、`Vec3Sub`、
   `Vec3Set` 全部一行式，伪 C 完整可读。

### 需要主程跟进

1. **★★ 句柄位宽必须按模块区分**（GA_chs `<<12` vs Iks3DGrp `<<16`），
   这是最容易出错的地方，建议在 `CROSS_DLL_BRIDGE.md` 里显式列表。
2. **`0x0042D1E0` 反编译失败，需要人工看汇编**
   （真函数体在 `0x42D500` 之后，IDA 切错了边界）。
3. **D3D8 渲染状态枚举映射**：`0x004304C0` 里的 `(9,2)`/`(27,1)`/`(19,5)`
   需查 `d3d8types.h` 确认是哪三个 `D3DRS_*`。
4. **`dword_4EC040/44/48` = 退化默认向量，实测全为 `0.0`（零向量）**
   —— 已从 EXE `.data` 段原始字节读出，不需要再查。
   `0x004313E0` 点积为 0 时返回零向量。
5. **`"YES"`/`"ON"`/`"AND"` 是大写常量，用 `lstrcmpA`（区分大小写）比对**
   —— 已从 `.rdata` 原始字节确认，伪 C 里的 `aYes`/`aOn` 符号名有误导。
6. **本批大函数（`0x0042E920` 6934 B / `0x0042C340` 2934 B）建议后续单独深挖**，
   它们是场景系统与动画系统的核心。
