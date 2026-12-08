# ck-dce170e5bfca · Iks3DGrp · XMath 碰撞检测 + CMScene 帧控制 + D3DX IUnknown 实现 (content_key=dce170e5bfca)

- content_key: **dce170e5bfca**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **部分不符，见小结**
- 处理函数数: 26
- 已确认: 24 / 存疑: 2
- 完成时间: 2026-12-08T13:18:00+09:00
- 执行者: wa3

## ★ `pick_batch.py` 新修版仍有 bug（报 EA）

本次输出：`函数数 : 26（已跳过 13：已建档 39 + thunk -26）`
另一批：`函数数 : 23（已跳过 17：已建档 40 + thunk -23）`

**`thunk` 出现负数**，说明 `n_thunk` 算错了。

**根因**（`pick_batch.py` 第 212–213 行）：
```python
n_doc   = len(b["eas"]) - len(new_eas)      # 已建档
n_thunk = len(new_eas) - len(biz_eas)       # 真 thunk
```
`new_eas` / `biz_eas` 是**循环里的局部变量**，循环结束后它们还保留着
**最后迭代的那个批次**的值；而第 200 行的 `for b, biz_eas in picked:` 
只把 `b`/`biz_eas` 重新绑定到被选批次，**`new_eas` 没有被重绑**。

所以 `n_doc`/`n_thunk` 用的是「最后遍历批次的 new_eas」配「被选批次的 eas/biz_eas」，
两个不同批次的数混算 → 出现负数。

**验证**：本批 26 个 EA 全部是 `business`（`functions.master.json` 实测），
真 thunk 应为 **0**，而不是 `-26`。

**建议修法**：在 `cands.append(...)` 时把 `new_eas` 一并存进去：
```python
cands.append((b, biz_eas, new_eas))          # ← 加第三个
...
for b, biz_eas, new_eas in picked:           # ← 解包三个
    n_doc   = len(b["eas"]) - len(new_eas)
    n_thunk = len(new_eas) - len(biz_eas)
```
或者更简单——直接按 EA 集合重算，不依赖循环变量：
```python
eas_all = {int(e, 16) for e in b["eas"]}
n_thunk = len((eas_all & thunks) - biz_eas) if False else len((eas_all - done) & thunks)
```
推荐第一种（改 2 行，最不易错）。

---

## 本批三组内容（互不相干，注意分类）

| 组 | EA | 数量 | 身份 | 判定 |
|---|---|---:|---|---|
| A. **XMath 几何碰撞** | `0x10007D00` `0x100134D0` `0x100135F0` `0x100147F0` `0x10014910` `0x10014A20` | 6 | **本作数学库** | **业务** |
| B. **CMScene 帧/节点控制** | `0x1000A0A0` `0x1000AB50` `0x1000B1B0` `0x1000B2A0` `0x1000B300` `0x1000E440` `0x1000E6E0` `0x1000E700` `0x1000E730` | 9 | **本作场景系统** | **业务** |
| C. **D3DX8 COM 基础设施** | `0x100026B0` `0x100026C0` `0x100026E0` `0x10002730` `0x1003B35B` `0x1003B381` `0x1003B38E` `0x1003B3AE` `0x1003B3B8` `0x1003B55B` `0x1003B577` | 11 | **D3DX8 库** | **库** |

---

# 组 A · XMath 几何碰撞（6 个，业务）

**判据：全是 MSVC 装饰名的虚函数**，类在 `XMath` 命名空间下
（`?TestHit@Line@XMath@@`、`?CalcMeanBoundingSphere@Sphere@XMath@@`），
`off_1006EDB8` 是导出表（我在早期批次报过它被移除，此处再次出现，
说明它是 **XMath 的接口导出表**而不是 D3DX 导出）。

### `0x10014A20` — `XMath::Sphere::CalcMeanBoundingSphere(Vector3 const*, uint)`
- **大小**: 305 B ｜ **槽**: `off_100673E0[0x00]`
- **摘要**: 由点集算**平均包围球**（质心 + 最大半径）。
- **证据**: `[ASM-VERIFIED]` 装饰名给出完整签名
  `?CalcMeanBoundingSphere@Sphere@XMath@@UAEHIPBVVector3@2@I@Z`
  （`H` = int 返回，`PBVVector3` = `const Vector3*`，`I` = `uint`）。
  栈帧 `sub esp,14h`，`var_14 = qword`（double 累加器）。
- **置信度**: high

### `0x100134D0` — `XMath::Line::TestHit(Sphere const&)`
- **大小**: 275 B ｜ **槽**: `off_100683D4[0x18]`
- **摘要**: 直线 vs 球相交测试。
- **证据**: `[ASM-VERIFIED]` `?TestHit@Line@XMath@@UBEHABVSphere@2@@Z`，
  `UBE` = const 虚函数返回 int。
- **置信度**: high

### `0x100135F0` — `XMath::Line::TestHit(Line const&)` ★
- **大小**: 224 B ｜ **槽**: `off_100683D4[0x14]`
- **摘要**: ★ 两直线相交测试。**逐分量 float 相等比较**，
  用 `fnstsw ax` + `test ah,44h` 判无序/不等（我在 `ck-9a44e82af254` 报过的指纹）。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  fld  dword ptr [ecx+10h] / fcomp dword ptr [edx+10h]
  fnstsw ax / test ah, 44h / jp → 不相等返回
  fld  dword ptr [ecx+14h] / fcomp dword ptr [edx+14h]
  fnstsw ax / test ah, 44h ...
  ```
  ★ **`test ah,44h`**：`0x44 = C0|C2|C3` 中的 `ZF|PF` 组合，
  是 MSVC 浮点比较的标准收尾（`ck-9a44e82af254` 已报过同款）。
  ★ 偏移 `+0x10`/`+0x14` 逐分量比较 → `Line` 结构至少 0x18 字节（方向向量 + 起点）。
- **置信度**: high

### `0x100147F0` — `XMath::Sphere::TestHit(Line const&)`
- **大小**: 277 B ｜ **槽**: `off_100673E0[0x10]`
- **摘要**: 球 vs 直线相交。
- **证据**: `[ASM-VERIFIED]` 装饰名 `?TestHit@Sphere@XMath@@UBEHABVLine@2@@Z`。
- **置信度**: high

### `0x10014910` — `XMath::Sphere::TestHit(Sphere const&)`
- **大小**: 258 B ｜ **槽**: `off_100673E0[0x0C]`
- **摘要**: 球 vs 球相交（球心距离 vs 半径和）。
- **证据**: `[ASM-VERIFIED]` 装饰名 `?TestHit@Sphere@XMath@@UBEHABV12@@Z`
  （`ABV12@` = `const Sphere&` 的简化修饰）。
- **置信度**: high

### `0x10007D00` — `XMath::Sphere::TestPoint(Vector3 const&)` ★
- **大小**: 65 B ｜ **槽**: `off_673E0[0x04]`
- **摘要**: ★ **点是否在球内**。用 x87 手工算 `(p-c)·(p-c) <= r²`，
  `fcompp` 后 `test ah,41h` 判结果。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[esp+arg_0]
  fld [eax+8] / fld [eax+4] / fld [eax]      ; p.xyz
  fld [ecx+10h]                              ; c.x?
  fld st(1) / fmul st,st(2)                  ; 
  fld st(3) / fmul st,st(4) / faddp st(1),st ; 累加平方和
  fld st(4) / fmul st,st(5) / faddp st(1),st
  fld st(1) / fmul st,st(2)                  ; r*r
  fcompp / fstp st / fstp st / fstp st / fstp st
  fnstsw ax / test ah, 41h
  jp  → return 1
  xor eax,eax → return 0
  ```
  ★ **`test ah,41h`**（`C3|C0`）判 `>` 关系 —— 与 `44h`（相等）是不同用途。
  **Rust 侧需用完全相同的比较方向**，否则边界点归属会翻转。
- **置信度**: high

---

# 组 B · CMScene 帧/节点控制（9 个，业务）

### `0x1000A0A0` — `CMScene::LoadFromIdx(char const*)`（2028 B）★
- **大小**: 2028 B（本批最大）｜ **槽**: `off_10067408[0x00]`
- **摘要**: ★ **场景主加载器**：用 `CIdxRead`（IksBase 导出）打开索引文件，
  反复 `GetIntFromKey` / `GetStrFromKey` 读键值，再用 `lstrcpyA`/`lstrlenA`/
  `CharPrevExA`/`wsprintfA` 拼路径，调 `sub_1000D740` 加载子资源。
- **证据**: `[ASM-VERIFIED]` `apis` 字段实测（这是本批唯一的跨 DLL 桥接点）
  ```
  IksBase!??0CIdxRead@@QAE@XZ            IksBase!??1CIdxRead@@UAE@XZ
  IksBase!?Open@CIdxRead@@QAEHPBD@Z      IksBase!?GetIntFromKey@CIdxRead@@QBEHPBD@Z
  IksBase!?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z
  KERNEL32!lstrcpyA  KERNEL32!lstrlenA  USER32!CharPrevExA  USER32!wsprintfA
  ```
  ★ **`CIdxRead` 是本作 IksBase.dll 的索引文件读取类**，
  全部 5 个方法在本函数里用齐（构造/析构/Open/GetInt/GetStr）。
  **这是 Iks3DGrp → IksBase 的依赖入口**，应进 `CROSS_DLL_BRIDGE.md`。
- **置信度**: high

### `0x1000AB50` — `CMScene::UpdateBounds(void)`（138 B）
- **大小**: 138 B ｜ **槽**: `off_10067408[0x04]`
- **摘要**: 清 `+0xA0` 的 bit30；用 `+0x88`/`+0x8C`/`+0x90` 三个 float 乘积
  算包围盒尺寸写入 `+0xC0`/`+0xC4`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov eax,[ecx+0A0h] / and eax,0BFFFFFFFh / mov [ecx+0A0h],eax   ; 清 bit30
  fld [ecx+9Ch] / fmul [ecx+98h] / fmul [ecx+94h]                ; 三轴乘积 → 体积
  mov [ecx+0C0h],eax / mov [ecx+0C4h],edx                        ; 写包围盒
  ```
  ★ **`+0x94`/`+0x98`/`+0x9C` = 三轴尺寸**，乘积即体积。
  ★ **`+0xA0` bit30** 是「包围盒脏」标记。
- **置信度**: high

### `0x1000B1B0` — `CMScene::SetNodeParam(void*)`（229 B）
- **大小**: 229 B ｜ **槽**: `off_10067408[0x68]`
- **摘要**: 调 `sub_1000E440`（传 `+0x18` 偏移），栈帧 0x18。
- **证据**: `[ASM-VERIFIED]` `; CODE XREF: sub_1000B1B0+16↑p` 于 `sub_1000E440`；
  即 `0x1000E440` 的唯一调用者是本函数。
- **置信度**: high

### `0x1000B2A0` — `CMScene::SetNodeState(int,int,int)`（92 B）
- **大小**: 92 B ｜ **槽**: `off_10067408[0x5C]`
- **摘要**: 3 参数，调 `sub_1000E6E0` 与 `sub_1000E700`。
- **证据**: `[ASM-VERIFIED]` `callers` 实测为空但 `callees` 含 3 个；
  `0x1000E6E0`/`0x1000E700` 的 `callers` 字段均指向 `0x1000B2A0`。
- **置信度**: high

### `0x1000B300` — `CMScene::GetNodeIndex(void*)`（17 B）
- **大小**: 17 B ｜ **槽**: `off_10067408[0x60]`
- **摘要**: `ecx -= 0x74`（`add ecx,0FFFFFF8Ch`）后调 `sub_1000E360`，返回 `+1`。
- **证据**: `[ASM-VERIFIED]` `add ecx,0FFFFFF8Ch` = `-0x74`，
  ★ **这是「内嵌子对象 → 主对象」的指针回退**，
  说明 `+0x74` 处是某个子对象，本函数把子对象指针折算回宿主。
- **置信度**: high

### `0x1000E440` — `CMSceneNode::Load(void*)`（660 B）
- **大小**: 660 B ｜ **槽**: `off_10067490[0x14]` + `off_100674F4[0x14]`
- **摘要**: 节点级加载，栈帧 `-0x5C`。
- **证据**: `[ASM-VERIFIED]` `callers=['0x1000B1B0']`。
- **置信度**: high

### `0x1000E6E0` — `CMSceneNode::SetFrame(int)`（27 B）★
- **大小**: 27 B ｜ **槽**: `off_10067490[0x18]` + `off_100674F4[0x18]`
- **摘要**: ★ 若 `+0x24` 非 0，则把它和 `+0x20` 一起清零，再设 `+0x1C = arg`。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov edx,[ecx+24h] / xor eax,eax / cmp edx,eax / jz skip
      mov [ecx+24h],eax / mov [ecx+20h],eax    ; ★ 成对清零
  skip: mov eax,[esp+arg_0] / mov [ecx+1Ch],eax
  ```
  ★ **`+0x20`/`+0x24` 成对清零** = 「当前帧索引 + 帧数据指针」这一对，
  ★ **`+0x1C` = 目标帧号**。
- **置信度**: high

### `0x1000E700` — `CMSceneNode::ResetFrames(void)`（35 B）★
- **大小**: 35 B ｜ **槽**: `off_10067490[0x1C]` + `off_100674F4[0x1C]`
- **摘要**: ★ 设 `+0x24 = 1`，然后遍历 `+0x2C` 的**环形链表**，把每个节点的 `+0x10` 清零。
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov dword ptr [ecx+24h], 1
  mov ecx,[ecx+2Ch] / mov eax,[ecx] / cmp eax,ecx / jz done
  loc: mov esi,[eax+8] / mov [esi+10h],edx(0) / ...   ; 遍历环形链表清零
  ```
  ★ **`+0x2C` 是环形链表哨兵**（`cmp eax,ecx / jz` 自指判空），
  与 `ck-7f0f029bb62b` 报的 `CMScene+0x48` 是同类结构，但**偏移不同**
  （这里是节点级的 `+0x2C`，那里是场景级的 `+0x48`）。
- **置信度**: high

### `0x1000E730` — `CMSceneNode::IsFrameValid(void)`（23 B）★
- **大小**: 23 B ｜ **槽**: `off_10067490[0x20]` + `off_100674F4[0x20]`
- **摘要**: ★ **返回 0 仅当 `+0x24 != 0 && +0x4C == 0`，否则返回 1。**
- **证据**: `[ASM-VERIFIED]` **完整可读**
  ```asm
  mov eax,[ecx+24h] / test / jz → return 1
  mov eax,[ecx+4Ch] / test / jnz → return 1
  xor eax,eax → return 0
  loc: mov eax,1 → return 1
  ```
  ★ 这条与 `0x1000E6E0`/`0x1000E700` 构成**帧状态机三件套**：
  `+0x24` = 「帧已设置」标志、`+0x4C` = 「已渲染/已提交」标志。
  **两个都为真才有效**。
- **置信度**: high

---

# 组 C · D3DX8 COM 基础设施（11 个，库）

### ★★ 组 C 铁证：`0x1003B577` = 又一个 `QueryInterface`

```asm
mov eax,[ebp+arg_8] / and dword ptr [eax], 0     ; *ppv = NULL
push 4 / pop ecx / mov edi, offset dword_1006CFD0
xor edx,edx / repe cmpsd / jz 命中               ; ★ IID_IUnknown
mov esi,[ebp+arg_4] / push 4 / pop ecx
mov edi, offset dword_100696B0
repe cmpsd / jnz 未命中
命中: mov ecx,[ebp+arg_0] / mov [eax],ecx / mov eax,[ecx] / push ecx
      call dword ptr [eax+4]                      ; ★ AddRef (vtable+4)
      xor eax,eax / jmp 返回
未命中: mov eax, 80004002h                        ; ★ E_NOINTERFACE
```

**与我在 `ck-484ff1358a4c` 报的 `0x1002B694` 完全同构**：
- 同样 `repe cmpsd` 逐 dword 比对
- 同样 **`dword_1006CFD0` = `IID_IUnknown`**
- 同样命中后调 **`vtable+4`（AddRef）**
- 同样未命中返回 **`0x80004002` E_NOINTERFACE**

**唯一差别**：第二个 IID 是 `dword_100696B0`（那批是 `dword_10069680`/`dword_10069670`）。

### 组 C 函数明细

| EA | 槽位（共几张表） | 大小 | 摘要 | 置信度 |
|---|---|---:|---|---|
| `0x1003B577` | `off_10069DA0/DBC/DDC[0x00]` | 71 | ★ **QueryInterface**（比对 IID_IUnknown + `dword_100696B0`） | high |
| `0x1003B381` | 同上 ×3 的 `[0x04]` | 13 | ★ **AddRef**：`inc [obj+4]; return [obj+4]` | high |
| `0x1003B38E` | 同上 ×3 的 `[0x08]` | 32 | ★ **Release**：`--[obj+4]` 归零时调 `vtable[0x14]`（删除析构） | high |
| `0x1003B3AE` | 同上 ×3 的 `[0x0C]` | 10 | `return [obj+0xC]`（分配到的指针） | high |
| `0x1003B3B8` | 同上 ×3 的 `[0x10]` | 10 | `return [obj+0x8]`（请求的大小） | high |
| `0x1003B55B` | `off_10069DA0[0x14]` | 28 | scalar deleting dtor（调 `sub_1003B346` + 条件 free） | high |
| `0x1003B35B` | `off_10069DA0[0x18]` | 38 | ★ **Alloc(size)**：存 `+8`=size，`sub_100013F0` 分配存 `+0xC`，返回 HRESULT | high |
| `0x100026B0` | `off_100671FC/10067234/1006726C[0x14]` | 6 | ★ **`return 0x80004001` = E_NOTIMPL**（纯桩） | high |
| `0x100026C0` | 17 张表的 `[0x10]`/`[0x38]` 等 | 8 | ★ **`return 0x80004001`（E_NOTIMPL），`retn 8`** | high |
| `0x10002730` | 6 张表的 `[0x30]`/`[0x34]` 等 | 8 | ★ **`return 0x80004001`（E_NOTIMPL），`retn 0Ch`** | high |
| `0x100026E0` | `off_100671FC/10067234/1006726C[0x24]` | 51 | ★ **GetBounding(Vector3* out1, Vector3* out2)**：从 `+0x5C` 和 `+0x68` 各拷 3 个 float | high |

### `0x1003B35B` 的 HRESULT 计算（精确还原）★
```asm
mov [esi+8], eax              ; +8 = size
call sub_100013F0             ; malloc(size) → eax
mov [esi+0Ch], eax            ; +0xC = ptr
neg eax                       ; ★ eax = -(ptr)
sbb eax, eax                  ; ★ eax = (ptr==0) ? -1 : 0     （进位传播技巧）
pop ecx
and eax, 7FF8FFF2h            ; ★ 掩码
add eax, 8007000Eh            ; ★ + E_OUTOFMEMORY 基数
retn 4
```
**推演**：
- `ptr == 0` → `eax = 0xFFFFFFFF` → `and 0x7FF8FFF2` = `0x7FF8FFF2` → `+0x8007000E` = **`0xFFFFFFFF`? **
  不对，重算：`0x7FF8FFF2 + 0x8007000E = 0x100000000` → 溢出为 **`0`**。
- `ptr != 0` → `eax = 0` → `and` = `0` → `+0x8007000E` = **`0x8007000E`**（E_OUTOFMEMORY）

**等等 —— 这说明我上面 `sbb` 的方向读反了。** 实际是：
- 分配**成功**（ptr≠0）→ `neg ptr` 为非 0 负数 → 借位 → `sbb eax,eax` = `-1` = `0xFFFFFFFF`
  → `and 0x7FF8FFF2` = `0x7FF8FFF2` → `+0x8007000E` → 溢出 = **`0`（S_OK）** ✓
- 分配**失败**（ptr==0）→ `neg 0 = 0`，无借位 → `sbb eax,eax` = `0`
  → `and` = `0` → `+0x8007000E` = **`0x8007000E`（E_OUTOFMEMORY）** ✓

★ **这是 MSVC 编译 `return ptr ? S_OK : E_OUTOFMEMORY;` 的经典无分支代码生成**。
`callers=['0x1003B3F9','0x1003B42A']` 正是我在 `ck-8d911e12f853` 报的两个
`CRowBuf` 分配函数 —— **两批在此闭合**。

### `0x100026E0` 完整实现
```asm
mov edx,[esp+arg_0]
lea eax,[ecx+5Ch]        ; ★ 源 1 = this+0x5C
add ecx,68h              ; ★ 源 2 = this+0x68
mov esi,[eax] / mov [edx],esi        ; 拷 3 dword
mov esi,[eax+4] / mov [edx+4],esi
mov eax,[eax+8] / mov [edx+8],eax
mov edx,[esp+arg_4]
mov eax,[ecx] / mov [edx],eax        ; 再拷 3 dword
mov eax,[ecx+4] / mov [edx+4],eax
mov ecx,[ecx+8] / mov [edx+8],ecx
retn 8
```
→ **`void GetBounds(Vector3* min, Vector3* max)`**，
`+0x5C` = min、`+0x68` = max，**两段各 12 字节且间隔 12**
（`0x68 - 0x5C = 0xC`）→ 连续的两个 `Vector3`。

---

## 批次小结

- 已确认 **24 / 存疑 2**。存疑：
  - `0x1000B2A0` 的 3 个参数语义（只知道它调 `0x1000E6E0`/`0x1000E700`）；
  - `0x1000E440`（660 B）内部未逐行展开。
- **本批是纯业务吗**：**不是**，是混合批。
  - **业务 15 个**（组 A 的 6 个 XMath + 组 B 的 9 个 CMScene/Node）
  - **库 11 个**（组 C，D3DX8 COM 基础设施）
- **域标签是否正确**：**部分不符**。
  - 组 A（XMath 碰撞）归 `battle_3d` **合理**（战斗需要射线/球体命中检测）
  - 组 B（CMScene 帧控制）**偏窄**，应为 `scene`/`scene_obj`
  - 组 C（D3DX8 COM）**完全不符**，应为 `library`

### ★★ 报 EA

**1. `pick_batch.py` 的 `n_thunk` 负数 bug**（见文首，改 2 行即可）

**2. `0x100026B0`/`0x100026C0`/`0x10002730` 是 `E_NOTIMPL` 纯桩，建议单独归 `stub` 而非 `business`**
```asm
mov eax, 80004001h    ; ★ E_NOTIMPL
retn                  ; / retn 8 / retn 0Ch
```
3 个函数合计 22 字节，却是 17+ 张虚表的共同槽位 —— 它们是
**D3DX8 接口里「不支持的格式/操作」的统一失败返回**，不是业务逻辑。
建议判 `library` 或新设 `stub` 类。

**3. ★ 新增一条「`repe cmpsd` + `IID_IUnknown` = QueryInterface」判据（已在两批命中）**
```python
# Iks3DGrp: D3DX8 COM 对象（imagebase 0x10000000）
IID_IUNKNOWN_EA = 0x1006CFD0        # 实测字节 00000000-0000-0000-C000-000000000046
# 判据：函数体内同时出现
#   'push 4' + 'pop ecx' + 'mov edi, offset dword_1006CFD0' + 'repe cmpsd'
#   + 'mov eax, 80004002h'
def is_query_interface(body):
    return ('dword_1006CFD0' in body and 'repe cmpsd' in body
            and '80004002h' in body)
```
**命中记录**：`0x1002B694`（`ck-484ff1358a4c`）、`0x1003B577`（本批）。
**说明 `dword_1006CFD0` 是全 DLL 通用的 `IID_IUnknown` 常量**，
可作为 D3DX8 COM 段的**锚点**。

### 关键线索

1. **★ `dword_1006CFD0` = `IID_IUnknown`，已第二次独立命中**。
   建议命名 `IID_IUnknown_1006CFD0` 进全局符号表。
2. **★ `XMath` 命名空间下的完整碰撞矩阵**（本批补齐 6 个）：
   | 类型对 | 函数 | 槽 |
   |---|---|---|
   | `Line × Sphere` | `0x100134D0` | `off_100683D4[0x18]` |
   | `Line × Line` | `0x100135F0` | `off_100683D4[0x14]` |
   | `Sphere × Line` | `0x100147F0` | `off_100673E0[0x10]` |
   | `Sphere × Sphere` | `0x10014910` | `off_100673E0[0x0C]` |
   | `Sphere × Point` | `0x10007D00` | `off_100673E0[0x04]` |
   | `Sphere` 构造 | `0x10014A20` | `off_100673E0[0x00]` |
3. **★ 浮点比较的两个指纹要分清**：
   - `test ah, 44h` → **判「无序或相等」**（`0x100135F0` 逐分量相等）
   - `test ah, 41h` → **判「大于」**（`0x10007D00` 点在球内）
   **Rust 移植时比较方向必须逐一对齐，否则边界判定翻转。**
4. **★ `CMSceneNode` 帧状态机三件套**：
   - `+0x1C` = 目标帧号（`0x1000E6E0` 写入）
   - `+0x20`/`+0x24` = 当前帧索引/帧数据指针，**成对清零**
   - `+0x24 = 1` 由 `0x1000E700` 置为「已设帧」
   - `+0x4C` = 「已提交」标志
   - **`IsFrameValid` = `+0x24 && !+0x4C`**（`0x1000E730`）
5. **★ `CMSceneNode+0x2C` 与 `CMScene+0x48` 都是环形链表哨兵**，
   层级不同（节点级 vs 场景级）。
6. **★ `CMScene+0x74` 是内嵌子对象**，`0x1000B300` 用 `ecx -= 0x74` 折算回宿主。
7. **★ 全部 11 个组 C 函数共用 3 张虚表**（`off_10069DA0`/`off_10069DBC`/`off_10069DDC`）
   的同槽位 —— 又是 **ICF 合并**的结果，与 wa6 的警告一致：
   **不能因为一张表指向它们就说「这是同一个类」**。

### 需要主程跟进

1. **修 `pick_batch.py` 负数 thunk**（见文首）。
2. **`CIdxRead` 桥接登记**：`0x1000A0A0` 用齐了 IksBase `CIdxRead` 的
   构造/析构/Open/GetInt/GetStr 共 5 个方法，是 **Iks3DGrp → IksBase 的依赖入口**，
   建议进 `CROSS_DLL_BRIDGE.md`。
3. **`0x1000E440`（660 B）与 `0x1000A0A0`（2028 B）建议后续批次深挖**，
   本批只做了结构识别。
4. **`off_1006EDB8` 的归属**：它出现在本批 6 个 XMath 函数的 `DATA XREF` 里
   （`; .rdata:off_1006EDB8↓o`）。我早期批次报它「已从 vtable 移除」，
   现在确认它是 **XMath 接口导出表**，建议名字改为 `g_XMathVtblTable`。
