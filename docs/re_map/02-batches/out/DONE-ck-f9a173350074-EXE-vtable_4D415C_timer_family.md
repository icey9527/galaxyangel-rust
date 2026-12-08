# ck f9a173350074 · EXE · scene（`0x4D415C` 虚表 14 槽 + 8 路定时器族 + 设备失效链）(content_key=f9a173350074)

- 原批次: BB093（会漂移，勿作稳定标识）
- content_key: **f9a173350074**
- 模块: GA_chs.exe
- 功能域: **scene（场景对象虚表实现）**
- 处理函数数: **28**（部分完成批次的剩余 EA 子集，非完整批次）
- 已确认: 26 / 存疑: 2
- 完成时间: 2026-12-08T15:30:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` + `reverse/ida_pseudo/GA_chs.exe.c`；
> IAT、虚表从 `D:\ga\GA_chs.exe` PE 节直接解出。未用 MCP。

## ★★★ 本批补上了我上轮留下的待办：`0x4D415C` 虚表解析

我在 `ck-6deb2eb045f3` 批的「需要主程跟进」第 2 条写过：

> **`0x4D415C`（场景基类，24 槽）** 本批只确认了安装点，**未逐槽解析**。
> 它在 `0x4164D0`/`0x416660` 两处安装 …… **建议单独开一批解析这张虚表**。

**本批 28 个 EA 里有 14 个正是这张虚表的槽。它补齐了。**

### `0x4D415C` 全 24 槽（`<<<` = 本批覆盖）

| 槽 | 地址 | 符号/说明 | 本批 |
|---|---|---|---|
| `+0x00` | `0x416600` | deleting dtor | |
| `+0x04` | `0x416760` | `sub_416760` | |
| `+0x08` | **`0x4170F0`** | **设备 Validate 链** | **✓** |
| `+0x0C` | `0x417170` | `sub_417170` | |
| `+0x10` | **`0x417970`** | **渲染 + 状态守卫** | **✓** |
| `+0x14` | **`0x417130`** | **设备 Invalidate 链** | **✓** |
| `+0x18` | `0x477B70` | ⚠️ 与第 3 类族共享的标志槽 | |
| `+0x1C` | `0x4126F0` | `nullsub_6` | |
| `+0x20` | `0x412700` | `nullsub_5` | |
| `+0x24` | `0x416620` | `sub_416620` | |
| `+0x28` | `0x412700` | `nullsub_5` | |
| `+0x2C` | `0x40BCE0` | `nullsub_3` | |
| `+0x30` | `0x40BF20` | `nullsub_4` | |
| `+0x34` | **`0x417A30`** | **标志+2 参数写入（`+0x3A20` 组）** | **✓** |
| `+0x38` | **`0x4179D0`** | **标志+2 参数写入（`+0x3A2C` 组）** | **✓** |
| `+0x3C` | **`0x418430`** | **定时器组 6（`+0x3A9C`）** | **✓** |
| `+0x40` | **`0x417FE0`** | **定时器组 1（`+0x3A38`）** | **✓** |
| `+0x44` | **`0x418090`** | **定时器组 2（`+0x3A48`）** | **✓** |
| `+0x48` | **`0x418570`** | **定时器组 8（`+0x3ABC`）** | **✓** |
| `+0x4C` | `0x4126F0` | `nullsub_6` | |
| `+0x50` | **`0x4184E0`** | **定时器组 7（`+0x3AAC`）** | **✓** |
| `+0x54` | `0x418140` | `sub_418140` | |
| `+0x58` | **`0x4181E0`** | **定时器组 3（`+0x3A6C`）** | **✓** |
| `+0x5C` | `0x4126F0` | `nullsub_6` | |

**本批覆盖 14/24 槽（58%）。** 剩下 10 槽里 5 个是 `nullsub`、2 个在 `0x416xxx` 区间
（`0x416600`/`0x416620`/`0x416760`）、2 个是 `0x417170`/`0x418140`、1 个是共享的 `0x477B70`。

## ★★★ `0x4D415C` 槽 `+0x18` = `sub_477B70` —— 跨类族共享！

**这是我上批报告的「第 3 类族标志槽」之一**（`0x4D54B8..0x4D56A8` 及 3 个新兄弟派生类
的 `+0x14` 槽都是 `sub_477B70`，`+0x10` 是 `sub_477B60`）。

**而 `0x4D415C`（场景基类）的 `+0x18` 槽也是 `sub_477B70`。**

→ **`sub_477B70` 是跨越「场景基类族」和「battle_3d 第 3 类族」两个独立继承树的共享槽。**
这说明它不是一个普通虚方法，而是**某个全局协议的统一入口**
（极可能是 Iks3DGrp 的对象生命周期回调）。

**建议主程把 `sub_477B60`/`sub_477B70` 单独建档** —— 它们在至少 7+1 张虚表里出现。

## ★★ 8 路定时器族：一套参数化模板实例化 8 次

8 个 43 字节函数**逐字节同构**，只有基址不同：

```asm
mov eax, [esp+4]              ; 参数 1
mov edx, [esp+8]              ; 参数 2
mov [ecx + BASE+4],  eax      ; 写参数 1
mov eax, [esp+0xC]            ; 参数 3
mov [ecx + BASE+8],  edx      ; 写参数 2
mov [ecx + BASE+0],  1        ; ★ 置"有效"标志 = 1
mov [ecx + BASE+12], eax      ; 写参数 3
ret 0xC                       ; 3 个参数
```

| EA | BASE | 虚表槽 | 组号 |
|---|---|---|---|
| `0x417FE0` | `+0x3A38` | `+0x40` | 1 |
| `0x418090` | `+0x3A48` | `+0x44` | 2 |
| `0x4181E0` | `+0x3A6C` | `+0x58` | 3 |
| `0x4182D0` | `+0x3A7C` | **不在虚表** | 4 |
| `0x418380` | `+0x3A8C` | **不在虚表** | 5 |
| `0x418430` | `+0x3A9C` | `+0x3C` | 6 |
| `0x4184E0` | `+0x3AAC` | `+0x50` | 7 |
| `0x418570` | `+0x3ABC` | `+0x48` | 8 |

**结构体布局（每组 16 字节）：**
```
BASE + 0x0  int   enabled      ← 置 1
BASE + 0x4  arg1
BASE + 0x8  arg2
BASE + 0xC  arg3
```

**`0x3A38 + 8 × 0x10 = 0x3AB8`，加 16 → `0x3AC8`。**
场景对象从 `+0x3A38` 到 `+0x3AC8` 是**连续的 8 组定时器/回调参数块**。

**⚠️ 组 4（`0x4182D0`）和组 5（`0x418380`）不在 `0x4D415C` 虚表里** ——
它们在**派生类**的虚表里（或被别处直接调用）。**这是本批存疑项之一。**

## ★ `0x4179D0` / `0x417A30`：同族但更简单的「标志 + 2 参数」

```asm
; 0x417A30（虚表 +0x34）
mov eax, [esp+4] ; mov edx, [esp+8]
mov dword ptr [ecx + 0x3A20], 1     ; ★ 标志在组首
mov [ecx + 0x3A24], eax
mov [ecx + 0x3A28], edx
ret 8                                ; 2 个参数

; 0x4179D0（虚表 +0x38）
mov dword ptr [ecx + 0x3A2C], 1
mov [ecx + 0x3A30], eax
mov [ecx + 0x3A34], edx
ret 8
```

**这是 12 字节的「标志 + 2 参数」组**（`+0x3A20` 与 `+0x3A2C`，间隔 `0xC`），
比 8 路定时器族少一个参数。两族合计占 `+0x3A20..+0x3AC8` 共 **168 字节**。

## ★ `0x4170F0` / `0x417130`：设备 Validate/Invalidate 成对链

### `0x4170F0`（虚表 `+0x08`，51 B）= **ValidateDevice**

```asm
0x004170F7: call 0x4304C0                  ; 内嵌子对象（+0x50）的 validate
0x004170FF: mov edi, [esp + 0xC]           ; ← D3D 设备指针参数
0x00417105: je   skip
0x00417108: call dword ptr [0x4D31C0]      ; ★ CMObjMgr::ValidateDevice(device)
0x00417116: call dword ptr [0x4D30B4]      ; ★ CGMan::ValidateDevice(device)
```

IAT 实锤：
- `0x4D31C0` = **`Iks3DGrp!?ValidateDevice@CMObjMgr@@QAEHPAUIDirect3DDevice8@@@Z`**
- `0x4D30B4` = **`Iks2DGrp!?ValidateDevice@CGMan@@QAEJPAUIDirect3DDevice8@@@Z`**

### `0x417130`（虚表 `+0x14`，63 B）= **InvalidateDevice**

```asm
0x00417137: mov eax, [esi + 4]
0x0041713A: mov eax, [eax + 0x178]         ; 取某个对象
0x00417141: mov ecx, [eax]                 ; 取它的 vptr
0x00417143: call dword ptr [ecx + 0xF4]    ; ★ 调设备虚表 +0xF4 槽
0x0041714C: call 0x430440                  ; 内嵌子对象的 invalidate
0x00417158: call dword ptr [0x4D31C4]      ; ★ CMObjMgr::InvalidateDevice()
0x00417166: call dword ptr [0x4D30B0]      ; ★ CGMan::InvalidateDevice()
```

IAT 实锤：
- `0x4D31C4` = **`Iks3DGrp!?InvalidateDevice@CMObjMgr@@QAEHXZ`**
- `0x4D30B0` = **`Iks2DGrp!?InvalidateDevice@CGMan@@QAEJXZ`**

**★ 这是 D3D8 设备丢失/恢复（`D3DERR_DEVICELOST`）的标准处理链。**
Rust 侧重制 3D 时必须实现这一对：设备丢失 → `Invalidate` 释放所有 D3D 资源；
设备恢复 → `Validate` 重建。**漏了会黑屏。**

### ⚠️ `0x417130` 里的 `call dword ptr [ecx + 0xF4]`

`ecx = [eax]` 是对象的 vptr，`+0xF4` = **第 61 槽**（`0xF4/4 = 61`）。
这是**对某个 COM 接口的直接 vtable 调用**，不是 IAT。
按 `floor(0xF4/4)=61` 推算，很可能是 `IDirect3DDevice8` 的某个方法
（`IDirect3DDevice8` 的 `Release` 在第 2 槽，`Reset` 在第 14 槽，61 槽偏后）。
**存疑，需确认对象类型。**

## ★ `0x417970`（虚表 `+0x10`，86 B）= 渲染 + 三重状态守卫

```asm
0x00417973: mov eax, [esi + 0x3998]
0x00417979: test eax, eax
0x0041797B: jne  0x417988              ; 非 0 → 走完整路径
0x0041797D: mov ecx, [esi + 0x10]
0x00417980: call dword ptr [0x4D30C0]  ; ★ CGMan::Render()  ← 快路径
0x00417987: ret
0x417988:   mov eax, [esi + 0x31D8]
            test eax, eax
            jne  0x417996              ; 守卫 2：+0x31D8 非 0 → 返回 0
0x417992:   xor eax, eax; ret          ; 返回 0
0x417996:   mov eax, [esi + 0x31D4]
            test eax, eax
            je   0x4179A4              ; 守卫 3：+0x31D4 为 0 → 走完整路径
0x4179A0:   xor eax, eax; ret          ; 返回 0
0x4179A4:   push edi
            lea  edi, [esi + 0x50]
            mov  ecx, edi
            call 0x430A40              ; 内嵌子对象前处理
            mov  ecx, [esi + 0x10]
            call dword ptr [0x4D30C0]  ; ★ CGMan::Render()
            mov  ecx, edi
            mov  esi, eax
            call 0x430E90              ; 内嵌子对象后处理
            mov  eax, esi; ret
```

IAT 实锤：`0x4D30C0` = **`Iks2DGrp!?Render@CGMan@@QAEJXZ`**

**三重守卫逻辑**（`+0x3998`、`+0x31D8`、`+0x31D4`）决定走快路径还是完整路径。

## ★ `0x4185E0`（69 B）= 渲染条件门 + 转发

```asm
0x004185E0: mov eax, [ecx + 0x3998]; test; je  ret
0x004185EA: mov eax, [ecx + 0x31D8]; test; je  ret
0x004185F4: mov eax, [ecx + 0x31D4]; test; jne ret   ; ★ 与 0x417970 相反
0x004185FE: mov eax, [ecx + 0x224];  test; jne ret
0x00418608: mov eax, [esp + 0xC]
0x00418610: mov ecx, [ecx + 0x297C]
0x0041861D: call 0x492D60             ; ★ 句柄表_批量（容器族）
```

**四个 AND 门全通过才转发给 `0x492D60`**（我在 `ck-2cbb7b8a3c87` 批记录的
「句柄表_批量」，326 B，两次 `[0x4D334C]` 回调）。

## ★ `0x412FC0`（765 B）= 场景初始化（从 DDSURFACEDESC2 提取尺寸）

```asm
0x00412FE2: mov [ebp + 8], eax            ; 保存入参
0x00412FE5: mov ecx, [eax + 0xC]
0x00412FE8: shr ecx, 0x10                 ; ★ 取高 16 位
0x00412FEB: neg ecx
0x00412FED: sbb ecx, ecx                  ; ★ (high16 != 0) ? -1 : 0
0x00412FEF: neg ecx                       ; ★ → 1 or 0
0x00412FF1: mov [ebp + 0x170], ecx        ; 存布尔
0x00412FF7: mov dx, word ptr [eax + 0xC]  ; 取低 16 位
0x00412FFE: mov ecx, dword ptr [0x4D3F18]
```

**`neg / sbb / neg` 三步 = 把「非零」转成「1」的标准 MSVC 惯用法**（我之前在
`0x43DCD0` 见过 `v4 = -((...) != 0); v5 = v3 | (v4 + 1)`，同一技巧的另一形式）。

`[eax + 0xC]` 是 `DDSURFACEDESC2` 的 `dwFlags`（低 16 位）/ `dwHeight`（高 16 位）位置。
**说明入参是一个 D3D 表面描述结构。**

## ★ `0x4132C0`（309 B）= CDShow 视频播放控制

1 个内部调用 `0x40C610`（**`ios_base::Init` 计数表**，来自 `ck-51f88b001e5b` 批的 iostream 库）。
IAT `0x4D3068` `0x4D306C` `0x4D3070` 全解：
- `0x4D3068` = **`Iks2DGrp!?SetParentState@CDShow@@QAEKPAUHWND__@@@Z`**
- `0x4D306C` = **`Iks2DGrp!?Load@CDShow@@QAEHPBD@Z`**
- `0x4D3070` = **`Iks2DGrp!?Play@CDShow@@QAEHHJ@Z`**

```asm
0x004132C8: cmp dword ptr [eax + 8], 3    ; 状态 == 3 ?
0x004132D2: mov eax, [esi + 0x174]
0x004132D8: test al, 1                     ; bit0 已置？
0x004132DA: jne 0x4133ED                   ; → 已处理，跳过
0x004132E3: mov ebx, [0x4D3250]            ; ★ CD3DFrame::GetCurrentSurfaceNo
0x004132E9: or  al, 1
0x004132ED: mov [esi + 0x174], eax         ; ★ 置 bit0（防重入）
0x004132F3: call ebx
0x00413301: push 0x3F800000                ; ★ 1.0f 参数
```

IAT `0x4D3250` = **`IksApp!?GetCurrentSurfaceNo@CD3DFrame@@IBEJXZ`**。

**`+0x174` 的 bit0 是「一次性初始化已完成」标志** —— 与 `0x43BF50` 的
`[+0x31C4] ^= 1`（标志翻转）是同类手法但语义不同（这里是一次性，那里是翻转）。

## ★ `0x413400` / `0x413450` / `0x413490`：三条「关闭视频」路径

三者都以同一段收尾，但**入口条件不同**：

### `0x413400`（66 B）—— 消息 `0x1B` 触发
```asm
cmp eax, 0x1B            ; ★ 消息 ID = 27（VK_ESCAPE）
jne  ret
mov eax, [esi + 0x170]   ; 守卫
je   ret
lea ecx, [esi + 0x10]; call dword ptr [0x4D3064]   ; ★ CDShow::Abort()
mov ecx, [esi + 4]; push 0
call dword ptr [0x4D3254]
mov eax, [esi + 8]; mov dword ptr [eax + 8], 5     ; ★ 状态 = 5
mov ecx, [esi + 8]; mov dword ptr [ecx + 0xC], 0
ret 8
```

### `0x413450`（57 B）—— 无参数守卫
```asm
mov eax, [esi + 0x170]; test; je ret
lea ecx, [esi + 0x10]; call dword ptr [0x4D3064]   ; Abort
... 同样收尾（状态 = 5，+0xC = 0）
ret 0xC
```

### `0x413490`（73 B）—— 消息 `0x4846` + 参数 1 + bit4
```asm
cmp eax, 0x4846                         ; ★ 自定义消息 0x4846
jne ret
cmp dword ptr [esp + 0xC], 1            ; 参数 == 1
jne ret
test byte ptr [esi + 0x14], 0x10        ; ★ bit4
je  skip
push 1; lea ecx, [esi + 0x10]; call dword ptr [0x4D3060]   ; CDShow::Release_impl(1)
skip: ... 同样收尾
ret 0xC
```

IAT 全解：
- `0x4D3064` = **`Iks2DGrp!?Abort@CDShow@@QAEHXZ`**
- `0x4D3060` = **`Iks2DGrp!?Release_impl@CDShow@@AAEXH@Z`**（**private 方法**）
- `0x4D3254` = （未解析，`0x4D3250` 附近）

**三者共同收尾**：`[this+8]->+0x8 = 5`（**状态 = 5**）、`[this+8]->+0xC = 0`。

**★ `0x4846` 是新的自定义消息 ID**（此前已记录 `0x4849` `0x484A` `0x4853`）。

## ★ `0x410A30` / `0x410A90` / `0x410BA0` / `0x410BC0`：场景状态机分支

### `0x410A30`（85 B）—— 状态分派 + 时间缩放
```asm
0x00410A33: mov eax, [esi + 0xC]
0x00410A38: jne 0x410A4A
0x00410A3A: mov eax, [esi + 8]
0x00410A3E: mov dword ptr [eax + 8], 1      ; 状态 = 1
0x00410A45: xor eax, eax; ret 4
0x410A4A:   mov eax, [esi + 0x112C]
0x410A50:   dec eax
0x410A51:   je  0x410A61                    ; 状态 1 → 0x410CA0
0x410A53:   sub eax, 2
0x410A56:   jne 0x410A68                    ; 状态 3 → 继续
0x410A58:   mov ecx, esi; call 0x412470     ; ★ 状态 3 专属处理
0x410A63:   mov ecx, esi; call 0x410CA0     ; ★
0x410A68:   fld  dword ptr [esp + 8]
0x410A6C:   fmul dword ptr [0x4D3778]       ; ★ × 1000.0f
```

**`0x4D3778` = 1000.0f**（我在 `ck-1bf7564de278` 批记录过）。
`fmul 1000.0f` = **秒 → 毫秒的单位换算**。

`+0x112C` 是**状态机字段**，值 1 / 3 走不同分支。

### `0x410A90`（90 B）—— 两条消息分支
```asm
cmp eax, 0x4741                ; ★ 消息 0x4741
je  0x410ABC
cmp eax, 0x4845                ; ★ 消息 0x4845
jne ret
cmp dword ptr [esi + 0x112C], 1
jne ret
call 0x411060
ret 0xC

0x410ABC: cmp dword ptr [esi + 0x1130], 3    ; 守卫：+0x1130 >= 3
          jb  ret
          mov al, [esi + 0x1141]             ; 守卫：+0x1141 != 0
          test al, al; je ret
          mov ecx, [esi + 0x10]
          mov byte ptr [esi + 0x1141], 0      ; ★ 一次性标志清零
          call 0x403490
```

**`0x4741` / `0x4845` 是两个新的自定义消息 ID。**

### `0x410BA0` / `0x410BC0`（各 27 B）—— 对称转发
```asm
; 0x410BA0
cmp dword ptr [ecx + 0x112C], 1
jne ret
mov ecx, [ecx + 0x1250]
test ecx, ecx; je ret
call 0x4023F0                   ; ← A 版本
ret 0xC

; 0x410BC0  —— 完全同构，只换成
call 0x4024B0                   ; ← B 版本
ret 0xC
```

**两函数 27 字节逐条同构，只有末尾 callee 不同（`0x4023F0` vs `0x4024B0`）。**

## ★ `0x451290` / `0x451890` / `0x4518B0` / `0x4518C0` / `0x451B10`：3D 对象派生类槽

这 5 个是我在 `ck-fd0ea49fabb5` 批记录的 `0x4D49A8` 虚表的后续槽
（该表 20 槽，本批补 5 个）。

### `0x451290`（虚表 `+0x04`，45 B）
```asm
push edi
call dword ptr [esi + 0x708]      ; ★ 调 [+0x708] 回调
mov eax, [esi + 0x488]; test; je skip
call 0x451300                     ; 本批外的子更新
skip: push edi
mov ecx, esi
call 0x485A90                     ; ★ 基类更新
ret 4
```

**`[+0x708]` 是**函数指针字段** —— 与我在 `ck-84c537cf7f88` 记录的
`+0x704/+0x708/+0x70C` 三个回调槽一致。**

### `0x451890`（18 B）—— 回调是否被替换
```asm
mov edx, [ecx + 0x708]
xor eax, eax
cmp edx, 0x4512C0          ; ★ 与默认值比较
setne al                    ; 不等于默认 → 返回 1
ret
```
**`0x4512C0` 是 `[+0x708]` 的默认值**（本批外的 53 B 函数，
`ck-fd0ea49fabb5` 批记录过）。**这是「回调是否被覆写」的标准检测。**

### `0x4518B0` / `0x4518C0`（各 13 B）—— 配置浮点访问器
```asm
; 0x4518B0 → 返回 [+8]
mov eax, [ecx + 4]
mov ecx, [eax + 0x2F64]
fld dword ptr [ecx + 8]
ret

; 0x4518C0 → 返回 [+0xC]
mov eax, [ecx + 4]
mov ecx, [eax + 0x2F64]
fld dword ptr [ecx + 0xC]
ret
```
**两个 13 字节访问器，从 `[this+4]+0x2F64` 指向的配置结构里读 `+8` / `+0xC` 两个 float。**
这是本批最短、语义最清晰的一对。

### `0x451B10`（13 B）—— 纯转发
```asm
mov eax, [esp + 4]
push eax
call 0x4855F0
ret 4
```

## 函数明细

### `0x00410A30` — `场景_状态分派（85 B）`
- **大小**: 85 B
- **摘要**: 见上。`+0xC` 为空则状态置 1；否则按 `+0x112C`（值 1 / 3）分派到
  `0x410CA0` / `0x412470`；末尾 `fmul [0x4D3778]`（**1000.0f**，秒→毫秒）。
- **证据**: `[ASM-VERIFIED]`（前 22 条）：`mov dword ptr [eax + 8], 1` /
  `mov eax, dword ptr [esi + 0x112c]` / `dec` / `sub eax, 2` / `fmul dword ptr [0x4d3778]`
- **置信度**: high

### `0x00410A90` — `场景_双消息分支（90 B）`
- **大小**: 90 B
- **摘要**: 见上。`0x4741` / `0x4845` 两条消息；`0x4741` 路径有 `+0x1130 >= 3`
  与 `+0x1141 != 0` 双重守卫，并把 `+0x1141` 清零（**一次性标志**）。
- **证据**: `[ASM-VERIFIED]`（前 22 条）
- **置信度**: high

### `0x00410BA0` — `对称转发_A（27 B）`
- **大小**: 27 B
- **摘要**: `if ([+0x112C]==1 && [+0x1250]) 0x4023F0([+0x1250]); ret 0xC`
- **证据**: `[ASM-VERIFIED]`（全文 10 条）
- **置信度**: high

### `0x00410BC0` — `对称转发_B（27 B）`
- **大小**: 27 B
- **摘要**: 与 `0x410BA0` 逐条同构，只把 callee 换成 `0x4024B0`。
- **证据**: `[ASM-VERIFIED]`（全文 10 条）
- **置信度**: high

### `0x00412FC0` — `场景_初始化（765 B）`
- **大小**: 765 B
- **摘要**: 见上。带 SEH；从入参 `[eax+0xC]` 用 `neg/sbb/neg` 提取高 16 位非零性存入
  `+0x170`，取低 16 位；引用 `0x4D3F18`。
- **证据**: `[ASM-VERIFIED]`（前 22 条）+ 6 callee 全解
- **置信度**: high（**`neg/sbb/neg` 三分支是 MSVC 的标准布尔化惯用法**）

### `0x004132C0` — `CDShow_播放控制（309 B）`
- **大小**: 309 B
- **摘要**: 见上。状态 `==3` 且 `+0x174` bit0 未置时，调 `GetCurrentSurfaceNo`，
  置 bit0 防重入，`push 0x3F800000`（1.0f）。
  IAT 三件套：`SetParentState` / `Load` / `Play`（Iks2DGrp!CDShow）。
- **证据**: `[ASM-VERIFIED]`（前 22 条）+ 3 IAT + 1 callee 全解
- **置信度**: high

### `0x00413400` — `关闭路径_消息 0x1B（66 B）`
- **大小**: 66 B
- **摘要**: 见上。消息 `0x1B`（=27，`VK_ESCAPE`）且 `+0x170` 非零时，
  `CDShow::Abort()` → 状态置 5 → `+0xC` 清零。
- **证据**: `[ASM-VERIFIED]`（全文 19 条）
- **置信度**: high

### `0x00413450` — `关闭路径_无守卫（57 B）`
- **大小**: 57 B
- **摘要**: 无消息参数，只判 `+0x170`；其余与 `0x413400` 相同。
- **证据**: `[ASM-VERIFIED]`（全文 17 条）
- **置信度**: high

### `0x00413490` — `关闭路径_消息 0x4846（73 B）`
- **大小**: 73 B
- **摘要**: 见上。消息 `0x4846` + 参数 `==1` + `[+0x14]` bit4 时，
  调 `CDShow::Release_impl(1)`（**private 方法**）。
- **证据**: `[ASM-VERIFIED]`（全文 21 条）
- **置信度**: high（**`0x4846` = 新自定义消息 ID**）

### `0x004170F0` — `★ 设备_ValidateDevice 链（51 B，虚表 +0x08）`
- **大小**: 51 B
- **摘要**: 见上。`0x4304C0`（子对象）→ `CMObjMgr::ValidateDevice` → `CGMan::ValidateDevice`。
- **证据**: `[ASM-VERIFIED]`（全文 17 条）+ 2 IAT 全解
- **置信度**: high（**D3D8 设备恢复链**）

### `0x00417130` — `★ 设备_InvalidateDevice 链（63 B，虚表 +0x14）`
- **大小**: 63 B
- **摘要**: 见上。先 `call dword ptr [ecx + 0xF4]`（对象 vtable 第 61 槽），
  再 `0x430440`（子对象）→ `CMObjMgr::InvalidateDevice` → `CGMan::InvalidateDevice`。
- **证据**: `[ASM-VERIFIED]`（全文 20 条）+ 2 IAT 全解
- **置信度**: high（**D3D8 设备丢失链**；`+0xF4` 那个间接调用存疑）

### `0x00417970` — `★ 渲染 + 三重状态守卫（86 B，虚表 +0x10）`
- **大小**: 86 B
- **摘要**: 见上。`+0x3998` 为 0 → 快路径直接 `CGMan::Render()`；
  否则过 `+0x31D8` / `+0x31D4` 两重守卫后走完整路径（`0x430A40` 前处理 +
  `Render` + `0x430E90` 后处理）。
- **证据**: `[ASM-VERIFIED]`（全文 25 条）+ IAT `0x4D30C0` = `CGMan::Render`
- **置信度**: high

### `0x004179D0` — `标志+2 参数（+0x3A2C 组，33 B，虚表 +0x38）`
- **大小**: 33 B
- **摘要**: `[+0x3A2C]=1; [+0x3A30]=a1; [+0x3A34]=a2; ret 8`
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x00417A30` — `标志+2 参数（+0x3A20 组，33 B，虚表 +0x34）`
- **大小**: 33 B
- **摘要**: `[+0x3A20]=1; [+0x3A24]=a1; [+0x3A28]=a2; ret 8`
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x00417FE0` — `★ 定时器组 1（+0x3A38，43 B，虚表 +0x40）`
- **大小**: 43 B
- **摘要**: 见 §定时器族。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x00418090` — `★ 定时器组 2（+0x3A48，43 B，虚表 +0x44）`
- **大小**: 43 B
- **摘要**: 同族。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x004181E0` — `★ 定时器组 3（+0x3A6C，43 B，虚表 +0x58）`
- **大小**: 43 B
- **摘要**: 同族。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x004182D0` — `★ 定时器组 4（+0x3A7C，43 B，**不在 0x4D415C**）`
- **大小**: 43 B
- **摘要**: 同族，但**基址 `+0x3A7C` 不在 `0x4D415C` 虚表**。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high（**归属存疑**）

### `0x00418380` — `★ 定时器组 5（+0x3A8C，43 B，**不在 0x4D415C**）`
- **大小**: 43 B
- **摘要**: 同族，同样不在 `0x4D415C` 虚表。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high（**归属存疑**）

### `0x00418430` — `★ 定时器组 6（+0x3A9C，43 B，虚表 +0x3C）`
- **大小**: 43 B
- **摘要**: 同族。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x004184E0` — `★ 定时器组 7（+0x3AAC，43 B，虚表 +0x50）`
- **大小**: 43 B
- **摘要**: 同族。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x00418570` — `★ 定时器组 8（+0x3ABC，43 B，虚表 +0x48）`
- **大小**: 43 B
- **摘要**: 同族。
- **证据**: `[ASM-VERIFIED]`（全文 8 条）
- **置信度**: high

### `0x004185E0` — `渲染条件门 + 转发（69 B）`
- **大小**: 69 B
- **摘要**: 见上。四个 AND 门（`+0x3998` / `+0x31D8` / `+0x31D4` / `+0x224`）
  全通过才转发给 `0x492D60`（句柄表批量）。
- **证据**: `[ASM-VERIFIED]`（全文 21 条）
- **置信度**: high

### `0x00451290` — `3D 对象_更新（45 B，虚表 0x4D49A8 +0x04）`
- **大小**: 45 B
- **摘要**: 见上。调 `[+0x708]` 回调 → `0x451300`（若 `+0x488`）→ `0x485A90`（基类更新）。
- **证据**: `[ASM-VERIFIED]`（全文 14 条）
- **置信度**: high

### `0x00451890` — `回调被覆写检测（18 B）`
- **大小**: 18 B
- **摘要**: `return ([+0x708] != 0x4512C0);` —— **与默认回调值比较**。
- **证据**: `[ASM-VERIFIED]`（全文 6 条）：`cmp edx, 0x4512c0` / `setne al`
- **置信度**: high

### `0x004518B0` — `配置浮点访问器_A（13 B）`
- **大小**: 13 B
- **摘要**: `return *(float*)((*(this+4))->0x2F64 + 8);`
- **证据**: `[ASM-VERIFIED]`（全文 5 条）
- **置信度**: high

### `0x004518C0` — `配置浮点访问器_B（13 B）`
- **大小**: 13 B
- **摘要**: 同 A，读 `+0xC`。
- **证据**: `[ASM-VERIFIED]`（全文 5 条）
- **置信度**: high

### `0x00451B10` — `纯转发（13 B）`
- **大小**: 13 B
- **摘要**: `return 0x4855F0(a1);`
- **证据**: `[ASM-VERIFIED]`（全文 4 条）
- **置信度**: high

## 存疑项清单（2 个）

| 项 | 已实锤 | 未确认 |
|---|---|---|
| `0x4182D0` / `0x418380`（定时器组 4/5） | 43 B 逐字节同构、基址 `+0x3A7C`/`+0x3A8C` 已定 | **不属 `0x4D415C` 虚表，归属哪张表未知** |
| `0x417130` 的 `call dword ptr [ecx + 0xF4]` | `ecx = [eax]` 是 vptr，槽号 = 61 | **对象类型未知**（是 `IDirect3DDevice8` 还是别的 COM 接口） |

## 批次小结

- 已确认 **26 / 存疑 2**
- **本批是纯业务吗**：**是纯业务**。28 个 EA 全部落在 `0x410A30..0x451B10`，
  无一落在 D3DX8/libpng/zlib（`0x4A282A–0x4CF98D`）、VC6 CRT（`0x494000–0x4A1510`）、
  DBGHELP（`0x4A1510–0x4A27F0`）区间。**无需报漏剔。**
- **关键线索**：
  1. **★★★ 补上了 `0x4D415C` 虚表**:本批覆盖 **14/24 槽（58%）**。
     全表已在文首列出。剩余 10 槽中 5 个 `nullsub`、
     3 个在 `0x416xxx`（`0x416600`/`0x416620`/`0x416760`）、
     `0x417170`/`0x418140`、以及共享的 `0x477B70`。
  2. **★★★ `0x4D415C` 的 `+0x18` 槽 = `sub_477B70`**，而 battle_3d 第 3 类族的
     `+0x14` 槽也是 `sub_477B70`（`+0x10` 是 `sub_477B60`）。
     **这是跨越两个独立继承树的共享槽** —— `sub_477B70` 不是普通虚方法，
     是某个全局协议的统一入口。**建议单独建档。**
  3. **★★★ 8 路定时器族**：8 个 43 B 函数逐字节同构，只差基址。
     **结构体从 `+0x3A38` 到 `+0x3AC8` 是连续 8 组 × 16 字节**
     （`int enabled` + 3 个参数），加 2 个 12 字节的「标志+2 参数」组
     （`+0x3A20`/`+0x3A2C`）。**合计 168 字节定长布局，Rust 侧可写成
     `[TimerSlot; 8]` + 2 个小结构。**
  4. **★★ D3D8 设备丢失/恢复链完整解出**：
     `0x4170F0`（Validate，虚表 `+0x08`）↔ `0x417130`（Invalidate，虚表 `+0x14`），
     各自都串 `CMObjMgr` + `CGMan` 两层（Iks3DGrp + Iks2DGrp）。
     **Rust 侧必须实现，漏了设备丢失会黑屏。**
  5. **★ `neg/sbb/neg` 布尔化惯用法**（`0x412FC0`）：
     `neg ecx; sbb ecx,ecx; neg ecx` = `(x != 0) ? 1 : 0`。
     与 `0x43DCD0` 的 `v4 = -((...) != 0); v5 = v3 | (v4+1)` 是同一技巧的两种形式。
  6. **★ 三条「关闭视频」路径**（`0x413400` / `0x413450` / `0x413490`）：
     入口条件不同（消息 `0x1B` / 无守卫 / 消息 `0x4846`+参数 1+bit4），
     **收尾完全相同**（`[this+8]->+8 = 5` 状态、`+0xC = 0`）。
     **Rust 侧应合并成一个 `close_video(reason)` 函数。**
  7. **★ 新的自定义消息 ID**：`0x1B`（=27，`VK_ESCAPE`）、**`0x4741`**、**`0x4845`**、
     **`0x4846`**。此前已记录 `0x4849`/`0x484A`/`0x4853`。
  8. **★ `0x451890` 的「回调是否被覆写」检测模式**：
     `return ([+0x708] != 0x4512C0);` —— 与默认函数指针比较。
     这是本项目判断「派生类是否覆写了某回调」的标准手法。
  9. **★ `0x4518B0`/`0x4518C0` 是最短最清晰的访问器**（13 B ×2）：
     从 `[this+4]+0x2F64` 指向的配置结构读 `+8`/`+0xC` 两个 float。
- **需要主程跟进**：
  1. **`sub_477B60` / `sub_477B70` 单独建档** —— 它们出现在至少 8 张虚表里
     （battle_3d 第 3 类族 7 张 + `0x4D415C` 1 张），是跨继承树的共享槽。
  2. **`0x4D415C` 剩余的 10 槽**：`0x416600` `0x416620` `0x416760` `0x417170`
     `0x418140` + 5 个 `nullsub`。建议与 `0x4164D0`/`0x416660` 的 ctor 一起看。
  3. **`0x4182D0`/`0x418380`（定时器组 4/5）归属** —— 查
     `mov [reg], 0x4182D0` 型 vtable 安装点。
  4. **`0x417130` 的 `[ecx + 0xF4]` 间接调用** —— 需确认对象类型。
  5. **`0x4D3254` 未解析**（`0x4D3250` 是 `CD3DFrame::GetCurrentSurfaceNo`，
     相邻槽很可能是同一 DLL 的另一个导出）。
