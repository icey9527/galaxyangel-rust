## 补充记录 B153：`ending` 无模式类（`0x40617D` 是工厂体内指令）+ `map` 独立于 `slg` + 模式表/命令表是两张表

- **日期**：2026-12-09
- **执行**：fix-a（Stage 2B 收口，任务 `task-1`）
- **对象**：`GA_chs.exe`，imagebase `0x00400000`
- **性质**：只查证。**未修改 `reverse/` 下任何文件，未修改任何 `.rs`。**
- **产物**：`docs/re_map/03-stage2_diffs/S2B-3-GA_chs剩余子模式.md`（§1.2 / §1.4 / §5.1 / §5.3 / §6 / §8 / DIF-S2B-3-008）

---

### 一、❓1 闭环：`ending` **没有构造函数，也没有 vtable** —— 这是「不存在」，不是「未取到」

**原 `❓` 表述**：「`ending` 的构造函数 `0x0040617D` 不是标准 `sub_` 风格，可能是 thunk 或尾调用，vtable 未取到」。

**结论：`0x0040617D` 不是函数入口，是 `sub_405C70`（模式工厂）体内的一条指令。**

#### 1.1 IDA 函数边界（决定性）

```
ida_funcs.get_func(0x40617D) -> start_ea = 0x405C70, end_ea = 0x4061BA
ida_bytes.is_head(0x40617D)  -> False
idc.get_func_name(0x40617D)  -> sub_405C70
```

`sub_405C70` 的函数头注释（`reverse/ida_asm/GA_chs_window.exe.asm` L6507）：
`; === sub_405C70 (0x00405C70..0x004061BA, 1354 B, pseudo_line=3875) ===`

→ **`0x40617D` 落在 `0x405C70..0x4061BA` 之内，且不是指令边界上的独立项。**

#### 1.2 `0x40617D` 同时是跳转表 `jt[17]` 的值

跳转表 `0x4061BC`（`pefile` 直读，19 项 × 4 B）：

| idx | 地址 | 值 | 说明 |
|---:|---|---:|---|
| 0 | `0x4061BC` | `0x00405D12` | adv |
| 1 | `0x4061C0` | `0x00405D2D` | slg |
| 2 | `0x4061C4` | `0x00405D58` | slg_result |
| 3 | `0x4061C8` | `0x00405D80` | dialog |
| 4 | `0x4061CC` | `0x00405DAB` | **map** |
| 5 | `0x4061D0` | `0x00405DD6` | eyecatch |
| 6 | `0x4061D4` | `0x00405DFE` | chaptertitle |
| 7 | `0x4061D8` | `0x00405E51` | title |
| 8 | `0x4061DC` | `0x00405E79` | movie |
| 9 | `0x4061E0` | `0x00405EA4` | param |
| 10 | `0x4061E4` | `0x00405E26` | new |
| 11 | `0x4061E8` | `0x00405EF4` | load |
| 12 | `0x4061EC` | `0x00405F09` | save |
| 13 | `0x4061F0` | `0x00405F2A` | config |
| 14 | `0x4061F4` | `0x00405ECC` | appendix |
| 15 | `0x4061F8` | `0x00405F4E` | menu |
| 16 | `0x4061FC` | `0x00405F6F` | gameover |
| **17** | **`0x406200`** | **`0x0040617D`** | **ending → 错误出口** |
| 18 | `0x406204` | `0x90909090` | 越界（`nop` 填充，表外） |

**分派序言（机器码 `0x00405D01`，13 B）：**

```
48 83 F8 11 0F 87 87 04 00 00 FF 24 85
dec eax / cmp eax,0x11 / ja 0x406192 / jmp dword ptr [eax*4+0x4061BC]
```

→ `case = value - 1`；`value=18` → `case=17` → `jt[17] = 0x0040617D`。

#### 1.3 `0x0040617D` 的机器码 = 错误出口

`0x0040617D`（21 B）：
```
8B 0E C7 44 24 58 FF FF FF FF 8B 01 FF 10 B8 01 00 1F F1 EB 13
mov ecx,[esi]          ; 取临时对象
mov [esp+58h],-1       ; SEH 状态复位
mov eax,[ecx]
call dword ptr [eax]   ; 析构临时对象
mov eax, 0xF11F0001    ; ★ 错误码
jmp 0x4061A5           ; 统一收尾（pop / ret 4）
```

`0x00406192`（`default`，`value >= 19`）：
```
8B 0E C7 44 24 58 FF FF FF FF 8B 11 FF 12 B8 02 00 1F F1 8B 4C
                                                          mov eax, 0xF11F0002
```

#### 1.4 两路反编译器交叉验证（结构性结论的强制要求）

**Hex-Rays（`tools/ida_query.py GA_chs decompile 0x00405C70`）：**
```c
case 0x11:                                  // gameover，正常分支
  v38 = sub_403140(24); LOBYTE(v44) = 17;
  if ( v38 ) v6 = sub_40E550(this); else LABEL_36: v6 = 0;
LABEL_37: ...
```
**case 0x12 在 Hex-Rays 里直接落到 `return`**（无 case 体，见下一段 Ghidra 对照）。

**Ghidra（`tools/ghidra_query.py dec --prog GA_chs.exe --addr 0x405C70`，独立反编译器）：**
```c
  case 0x11:
    pvStack_44 = (void *)FUN_00403140(0x18);        // 24 B
    uStack_4 = CONCAT31(uStack_4._1_3_,0x11);
    if (pvStack_44 != (void *)0x0) {
      piVar5 = (int *)FUN_0040e550(pvStack_44,this); // gameover ctor
      goto LAB_00405f92;
    }
    break;
  case 0x12:                                        // ★ ending
    uStack_4 = 0xffffffff;
    (*(code *)**(undefined4 **)*puVar1)();
    ExceptionList = pvStack_c;
    return -0xee0ffff;                              // = 0xF11F0001
  default:
    uStack_4 = 0xffffffff;
    (*(code *)**(undefined4 **)*puVar1)();
    ExceptionList = pvStack_c;
    return -0xee0fffe;                              // = 0xF11F0002
```

**→ 两个引擎一致：`case 0x12` 无构造器、无对象分配，直接返回 `0xF11F0001`。**

#### 1.5 「名称表里的 `ending` 项」与「case 17」是**同一个东西**，不是两回事

**这是原 `❓1` 的核心误解，必须纠正。**

模式名称表（表 A）`0x4D43D8`，`pefile` 直读，步长 8，19 项 + 哨兵：

| idx | 表项地址 | name ptr | 字符串 | value | case |
|---:|---|---:|---|---:|---:|
| 0 | `0x4D43D8` | `0x4E26E8` | `adv` | 1 | 0 |
| 1 | `0x4D43E0` | `0x4E26E4` | `slg` | 2 | 1 |
| 2 | `0x4D43E8` | `0x4E26D8` | `slg_result` | 3 | 2 |
| 3 | `0x4D43F0` | `0x4E26D0` | `dialog` | 4 | 3 |
| 4 | `0x4D43F8` | `0x4E26CC` | `map` | 5 | 4 |
| 5 | `0x4D4400` | `0x4E26C0` | `eyecatch` | 6 | 5 |
| 6 | `0x4D4408` | `0x4E26B0` | `chaptertitle` | 7 | 6 |
| 7 | `0x4D4410` | `0x4E26A8` | `title` | 8 | 7 |
| 8 | `0x4D4418` | `0x4E26A0` | `movie` | 9 | 8 |
| 9 | `0x4D4420` | `0x4E2698` | `param` | 10 | 9 |
| 10 | `0x4D4428` | `0x4E2694` | `new` | 11 | 10 |
| 11 | `0x4D4430` | `0x4E268C` | `load` | 12 | 11 |
| 12 | `0x4D4438` | `0x4E2684` | `save` | 13 | 12 |
| 13 | `0x4D4440` | `0x4E267C` | `config` | 14 | 13 |
| 14 | `0x4D4448` | `0x4E2670` | `appendix` | 15 | 14 |
| 15 | `0x4D4450` | `0x4E2668` | `menu` | 16 | 15 |
| 16 | `0x4D4458` | `0x4E265C` | `gameover` | 17 | 16 |
| **17** | **`0x4D4460`** | **`0x4E2654`** | **`ending`** | **18** | **17** |
| 18 | `0x4D4468` | `0x4E264C` | `test` | 19 | 18（表外） |
| 19 | `0x4D4470` | `0x4EBE0C` | `""` | 0 | — 哨兵 |

表项 `0x4D4460` 的原始字节：`54 26 4E 00 12 00 00 00` = `name=0x4E2654`、`value=0x12=18`。

**→ `ending` 项存的 `value` 就是喂给工厂的那个值 → `case 17` → 错误出口。
所以「名称表 → `ending`」与「case 17 错误出口」是**同一条路径的两端**，
原文档把二者当成「两回事」是错的。**

#### 1.6 `ending` 是否被任何代码当作模式名使用？

- `pefile` 全镜像字节搜索 `b'ending'`：**全 EXE 仅 1 处**，位于 `0x4E2654`（正是表 A 的 name 指针）
- 该 4 字节指针 `54 26 4E 00` 在 `.text` 里**0 命中** —— 没有任何 `push 0x4E2654`
- 唯一读表 A 的代码是 `sub_41B240`（`0x0041B240..0x0041B287`，71 B）：

```asm
0x0041B240: mov      eax, dword ptr [0x4d43dc]     ; 表A[0].value
0x0041B245: push     ebx / ebp / esi / edi
0x0041B249: xor      edi, edi
0x0041B24B: test     eax, eax
0x0041B24D: je       0x41B274                        ; 空表 -> 返回 0
0x0041B24F: mov      ebx, dword ptr [esp+0x14]       ; 传入的模式名
0x0041B253: mov      ebp, dword ptr [0x4d33a0]       ; → IAT lstrcmpA (strcmp)
0x0041B259: mov      esi, 0x4d43dc
0x0041B25E: mov      eax, dword ptr [esi-4]          ; 表项 name
0x0041B261: push     eax
0x0041B262: push     ebx
0x0041B263: call     ebp                             ; strcmp(传入名, 表项名)
0x0041B265: test     eax, eax
0x0041B267: je       0x41B27B                        ; 命中 -> 返回值
0x0041B269: mov      eax, dword ptr [esi+8]          ; 下一项 value
0x0041B26C: add      esi, 8
0x0041B26F: inc      edi
0x0041B270: test     eax, eax
0x0041B272: jne      0x41B25E
0x0041B27B: mov      eax, dword ptr [edi*8+0x4d43dc] ; ★ 返回 value
```

**Ghidra 独立复核（同函数）：**
```c
undefined4 __cdecl FUN_0041b240(LPCSTR param_1)
{
  iVar4 = 0;
  if (DAT_004d43dc != 0) {
    puVar3 = &DAT_004d43dc;
    do {
      iVar2 = lstrcmpA(param_1,(LPCSTR)puVar3[-1]);   // strcmp
      if (iVar2 == 0) return (&DAT_004d43dc)[iVar4 * 2];        // 返回 value
      piVar1 = puVar3 + 2; puVar3 = puVar3 + 2; iVar4 = iVar4 + 1;
    } while (*piVar1 != 0);
  }
  return 0;
}
```

**调用链（唯一正向路径）：**
```
外部字符串（疑似脚本 Command）
  → sub_4050A0 (0x004050A0..0x004055A3, 1283 B)
      0x004050E4..0x00405103: OpenSection("TEX32" 或 "TEX16")   [IAT 0x4D3314]
      0x00405111: impl_GetStrFromKey(..., "ENTRY")              [IAT 0x4D32F0]
      0x004054FE: call 0x41B240   ← 模式名 → 模式值
      0x0040550E: 未命中时 mov dword ptr [esi], 8   ← 默认回 title
      0x00405517: call 0x405C70   ← 进工厂
  → 另一入口 0x00404CD9（sub_404B20）直接 call 0x405C70
```

**结论：`ending` 这个名字存在，但没有任何原版代码把它当模式名传给工厂。
它是名称表里的一个「未实现/保留」条目；一旦被传入，稳定返回 `0xF11F0001`（错误码），不崩溃。**

#### 1.7 对 Rust 移植的实际含义

- **不需要实现 `ending` 模式**（原版本来就没有这个场景类）
- 但**「`ending` → `0xF11F0001`」是可观测的负向契约**：
  若 ADV 脚本里出现 `ending` 命令，原版行为是**返回错误码而不切场景**。
  Rust 若把它当未知模式忽略或 panic，行为就与原版不同。
- **真正的结局表现**应该在别处（`gameover` 之类），或根本不作为独立场景存在 —— 见下方「仍未闭环」。

#### 1.8 仍未闭环（诚实边界）

- **未找到「谁把 `ending` 字符串传给 `sub_4050A0`」**：`0x4E2654` 在 `.text` 里 0 引用，
  说明它只可能来自**运行期构造的字符串**（如 `Entry` 键内容），或来自**脚本数据**。
  已在 `D:\ga\Dat` 与 `D:\ga` 做字节扫描：**无任何 `.pak`/`.p00` 含 `ending` 字样**，
  只有 5 个 EXE 各自命中 1 次（即表 A 自身）。**缺的是运行期数据（存档/脚本）抽样或运行时断点。**
- `0xF11F0001` / `0xF11F0002` 的**错误码语义**（哪个是「越界」哪个是「未实现」）未取证到错误码表。

---

### 二、❓3 闭环：`map` **独立于** `slg`，是并列的兄弟模式类，不是子状态

**四条独立硬证据（全部机器码级）：**

| # | 判据 | `map` | `slg` |
|---|---|---|---|
| 1 | 工厂 case | `case 4`（`value 5`），`jt[4]=0x405DAB` | `case 1`（`value 2`），`jt[1]=0x405D2D` |
| 2 | 对象大小 | `push 0x1370` = **4,976 B** @`0x00405DAB` | `push 0x3ACC` = **15,052 B** @`0x00405D2D` |
| 3 | vtable | **`0x4D3DD8`** @`0x0040E9E9` | **`0x4D415C`** @`0x004165DB` |
| 4 | 调用图交叉 | 方法集 ∩ slg 方法集 = **∅** | 方法集 ∩ map 方法集 = **∅** |

#### 2.1 构造函数安装 vtable 的机器码（决定性）

```asm
; ── map 构造函数 0x0040E9C0（311 B, 0x0040E9C0..0x0040EAF7）
0x0040E9C0: 8B 44 24 04        mov eax, dword ptr [esp+4]
0x0040E9C8: 89 42 04           mov dword ptr [edx+4], eax
0x0040E9CB: C7 02 7C 38 4D 00  mov dword ptr [edx], 0x4D387C   ; ① 先装 CScene 基类 vptr
0x0040E9D1: 8B 80 34 03        mov eax, dword ptr [eax+0x334]
0x0040E9E9: C7 02 D8 3D 4D 00  mov dword ptr [edx], 0x4D3DD8   ; ② 覆写为 map 自己的 vptr ★
0x0040EAF4: C3                 ret 4

; ── slg 构造函数 0x004164D0（290 B, 0x004164D0..0x004165F2）
0x004164F5: C7 06 7C 38 4D 00  mov dword ptr [esi], 0x4D387C   ; ① 同样先装基类
0x00416525: E8 06 71 01 00     call 0x42D630                    ; 建内部子对象（slg 独有）
0x004165DB: C7 06 5C 41 4D 00  mov dword ptr [esi], 0x4D415C   ; ② 覆写为 slg 自己的 vptr ★
0x004165EF: C3                 ret 4
```

**Ghidra 独立复核（`map`）：**
```c
*(int *)((int)this + 4) = param_1;
*(undefined ***)this = &PTR_LAB_004d387c;      // 基类
*(undefined4 *)((int)this + 0x10) = *(undefined4 *)(param_1 + 0x334);
*(undefined ***)this = &PTR_FUN_004d3dd8;      // ★ map 自己的表
```
**Ghidra 独立复核（`slg`）：**
```c
*(undefined4 *)((int)this + 4) = param_1;
*(undefined ***)this = &PTR_LAB_004d387c;      // 基类
```

→ **两者都继承 `CScene`（`0x4D387C`），各自覆写自己的 27 槽表。兄弟关系，不是父子。**

#### 2.2 vtable 逐槽对照：27 槽仅 6 槽相同，且这 6 槽全是基类空实现

| 槽 | `map` `0x4D3DD8` | `slg` `0x4D415C` | |
|---:|---|---|---|
| +0x00 | `0x0040EB00` | `0x00416600` | 异 |
| +0x04 | `0x0040EB70` | `0x00416760` | 异 |
| +0x08 | `0x0040C280` | `0x004170F0` | 异 |
| +0x0C | `0x00410A30` | `0x00417170` | 异 |
| +0x10 | `0x0041AB60` | `0x00417970` | 异 |
| +0x14 | `0x00413610` | `0x00417130` | 异 |
| +0x18 | `0x00412720` | `0x00477B70` | 异 |
| +0x1C | `0x004126F0` | `0x004126F0` | **同**（基类空） |
| +0x20 | `0x00412700` | `0x00412700` | **同**（基类空） |
| +0x24 | `0x0040B6C0` | `0x00416620` | 异 |
| +0x28 | `0x00412700` | `0x00412700` | **同** |
| +0x2C | `0x0040BCE0` | `0x0040BCE0` | **同** |
| +0x30 | `0x0040BF20` | `0x0040BF20` | **同** |
| +0x34 | `0x00412700` | `0x00417A30` | 异 |
| +0x38 | `0x00410AF0` | `0x004179D0` | 异 |
| +0x3C | `0x004126F0` | `0x00418430` | 异 |
| +0x40 | `0x00410BA0` | `0x00417FE0` | 异 |
| +0x44 | `0x00410BC0` | `0x00418090` | 异 |
| +0x48 | `0x004126F0` | `0x00418570` | 异 |
| +0x4C | `0x004126F0` | `0x004126F0` | **同** |
| +0x50 | `0x004126F0` | `0x004184E0` | 异 |
| +0x54 | `0x00412710` | `0x00418140` | 异 |
| +0x58 | `0x004126F0` | `0x004181E0` | 异 |
| +0x5C | `0x004126F0` | `0x004126F0` | **同** |
| +0x60 | `0x004126F0` | `0x004182D0` | 异 |
| +0x64 | `0x004126F0` | `0x00418380` | 异 |
| +0x68 | `0x00410A90` | `0x004185E0` | 异 |

**6/27 相同，且全部 ∈ `0x4D387C` 基类表的空实现集 `{0x4126F0, 0x412700, 0x40BCE0, 0x40BF20}`。
`map` 独有的 `0x412710`(+0x54) 在基类表里也在同一个槽位，说明它就是基类那一槽的直接继承。**

**表边界验证（防止把相邻表吞进来）：**
```
map  0x4D3DD8: 27 槽 [0x4D3DD8..0x4D3E40]  前一 dword = 0x4E2318, 后一 dword = 0x00000000  → 真边界
slg  0x4D415C: 27 槽 [0x4D415C..0x4D41C4]  前一 dword = 0x4E1874, 后一 dword = 0x3A83126F  → 真边界
base 0x4D387C: 27 槽 [0x4D387C..0x4D38E4]  前一 dword = 0x40B330, 后一 dword = 0x4E19AC   → 真边界
```

#### 2.3 调用图零交叉（IDA 逐指令遍历 callees，非 `calls[]` 汇总）

```
map 方法集 callees  ∩  slg 方法集 = []
slg 方法集 callees  ∩  map 方法集 = []
0x4164D0  ∈  map 方法集 callees ?  False
0x40E9C0  ∈  slg 方法集 callees ?  False
```

**XrefsTo 交叉验证：**
```
XrefsTo(0x40E9C0) → 仅 1 处：0x405DCC (sub_405C70)   ← 只被工厂调
XrefsTo(0x4164D0) → 仅 1 处：0x405D4E (sub_405C70)   ← 只被工厂调
XrefsTo(0x4D3DD8) → 0x40E9E9 (map ctor 0x40E9C0), 0x40EB3D (map 析构函数 0x40EB20)
XrefsTo(0x4D415C) → 0x4165DB (slg ctor 0x4164D0),  0x41667F (slg 析构函数 0x416660)
```
→ **两张表各有自己的安装点集合，互不含对方的 ctor。**

**★ 一个我初稿写错、已核实纠正的点**：`0x40EB20` / `0x416660` 是**析构函数**，不是「派生类 ctor」。
证据：
- `XrefsTo(0x40EB20)` 只有 `0x40EB03` 一处，即 `map` 表 +0x00 的**标量删除析构** `0x0040EB00`
  （`push esi / mov esi,ecx / call 0x40EB20 / test byte ptr [esp+8],1 / jz / push esi / call 0x403300`，
  `0x403300` 是 `operator delete`）
- 函数体顺序是「先设 `0x4D3DD8` → 调基类析构 `0x40FB60` → 再设回 `0x4D387C`」，
  这正是 MSVC 析构函数的专利形态（构造是反过来的：先基类后本类）
- 所以 `XrefsTo(0x4D3DD8)` 的第二个点是**析构函数在回收时重设 vptr**，不是第二个构造器

→ **这不影响独立性结论**（两张表依然是不同类各一张），但**推翻了「map 有派生类」的猜想**：
`0x40EB20` 不是派生类，是 `0x40E9C0` 的配对析构。

#### 2.4 `map` 与 `slg` 的资源语义完全不同（`[PEFILE]`）

**`slg::Init`（`0x00416760`）引用的资源键：**
`SLG`, `SE_TBL`, `SE_COTBL`, `EF_COTBL`, `SPAPARAM`, `BIGBOSS`, `ENDCHKIV`,
`FILES_16`, `FILES_32`, `LOAD_16`, `LOAD_32`, `PATH16`, `PATH32`
→ 战棋战斗（单位/特效/胜负判定/关卡文件）。

**`map::Init`（`0x0040EB70`）引用的资源键：`0 个`**
（IDA 扫 `0x40EB70..0x40ED78` 全区间，字符串字面量引用 = 空集）
它只做：`CGMan::Init`（IAT `0x4D3028`）+ 读 `this+0x178`(HDEV)/`this+0x110`(HWND)
+ 从调用者参数 `[ebx+8]` 取配置。**这不是「没有资源」，而是资源名在更后面的初始化阶段。**

#### 2.5 结论对 §5.3 优先级的影响

- 原 `P3 | map | 待确认是否独立于 slg` → **改为 `P2`，且明确「需独立实现」**
- 不能靠「实现 `slg` 顺带覆盖 `map`」—— 两者对象、vtable、方法、资源全不共享

#### 2.6 仍未闭环（诚实边界）

- **`map` 具体加载哪些贴图/数据**：`0x0040EB70` 本体 0 字符串引用，需继续跟 `0x0040ED80` 起的
  后续初始化链。**这一点不影响「`map` 独立于 `slg`」的结论**（独立性靠 case/size/vtable/调用图 四条已证）。
- `0x41AB60`（`map` +0x10）在 `title`(`0x4D431C`) 里也出现，说明 `map` 与 `title` **共享一个方法**；
  该方法的语义（可能是通用「加载完成检查」）未取。

---

### 三、附带结构更正：§6 的「模式命令表 `0x4D4450`」实为**跨两张表的窗口**

**这不是原任务的 `❓`，但它直接导致 `ending` 被误判为「命令」，所以一并闭环。**

| 表 | 起点 | 项数 | 结构 | 消费者 | 遍历逻辑 |
|---|---:|---:|---|---|---|
| **A**（模式名 → 模式值） | `0x4D43D8` | **19**（`adv`..`test`） | `{char* name; u32 value}` 步长 8，哨兵 `""`/0 @`0x4D4470` | `sub_41B240`（71 B） | `strcmp` 名 → 返回 **value** |
| **B**（命令名 → 命令ID） | `0x4D4478` | **6**（`exit`/`load`/`overwrite`/`go_title`/`go_next`/`save`） | 同上，哨兵 `""`/0 @`0x4D44A8` | `sub_41B290`（49 B） | 按 **ID** 反查 **name** |

**表 B 的 `pefile` 直读（`0x4D4478` 起）：**

| 表项地址 | name ptr | 字符串 | value |
|---|---|---:|---:|
| `0x4D4478` | `0x4E2644` | `exit` | 1 |
| `0x4D4480` | `0x4E268C` | `load` | 2 |
| `0x4D4488` | `0x4E2638` | `overwrite` | 3 |
| `0x4D4490` | `0x4E262C` | `go_title` | 4 |
| `0x4D4498` | `0x4E2624` | `go_next` | 5 |
| `0x4D44A0` | `0x4E2684` | `save` | 6 |
| `0x4D44A8` | `0x4EBE0C` | `""` | 0 ← 哨兵 |

**`sub_41B290` 机器码（`0x0041B290..0x0041B2C1`，49 B）：**
```asm
0x0041B290: mov      eax, dword ptr [0x4d447c]    ; 表B[0].value
0x0041B295: xor      edx, edx
0x0041B297: test     eax, eax
0x0041B299: push     esi
0x0041B29A: je       0x41B2B4
0x0041B29C: mov      esi, dword ptr [esp+8]        ; 传入的命令ID
0x0041B2A0: mov      ecx, 0x4d447c
0x0041B2A5: cmp      esi, eax
0x0041B2A7: je       0x41B2B8
0x0041B2A9: mov      eax, dword ptr [ecx+8]
0x0041B2AC: add      ecx, 8
0x0041B2AF: inc      edx
0x0041B2B0: test     eax, eax
0x0041B2B2: jne      0x41B2A5
0x0041B2B4: xor      eax, eax
0x0041B2B8: mov      eax, dword ptr [edx*8+0x4d4478]  ; ★ 返回 name
```

**Ghidra 独立复核：**
```c
undefined4 __cdecl FUN_0041b290(int param_1)
{
  iVar3 = 0;
  if (DAT_004d447c != 0) {
    puVar2 = &DAT_004d447c;
    iVar1 = DAT_004d447c;
    do {
      if (param_1 == iVar1) return *(undefined4 *)(&UNK_004d4478 + iVar3 * 8);  // 返回 name
      iVar1 = puVar2[2]; puVar2 = puVar2 + 2; iVar3 = iVar3 + 1;
    } while (iVar1 != 0);
  }
  return 0;
}
```

**为什么原来读错**：两张表在 `.data` 里**首尾相接** —— 表 A 哨兵在 `0x4D4470..0x4D4477`，
表 B 立刻从 `0x4D4478` 开始。从 `0x4D4450` 取 12 项，正好跨过表 A 的尾部（`menu`/`gameover`/`ending`/`test` + 哨兵）
和表 B 的全部（6 项 + 哨兵），看起来像一张 12 项混合表。

**这是台账 §3.0.26 已记录过的同类错误：「表边界靠肉眼定」。
本次的判据是——表的起点必须由「谁遍历它、从哪个地址起手」决定，不能由「看起来像一组」决定。**

**校验方法（可复跑）：**
```python
# 表 A：从 0x4D43D8 起，步长 8，遇 name==NULL 停
# 表 B：从 0x4D4478 起，步长 8，遇 name==NULL 停
# 交叉验证：sub_41B240 的 [0x4d43dc] / sub_41B290 的 [0x4d447c] —— 都是「表首项 value 的地址」
# 即 A 首项 @0x4D43D8 → value @0x4D43DC ; B 首项 @0x4D4478 → value @0x4D447C，完全对上
```

**对 Rust 的含义**：
- 表 A（19 项）是**模式名字典**，Rust 的 `modes/router/` 应有等价映射
- 表 B（6 项 + 哨兵）是**流程命令字典**，`rg -n 'go_title|go_next|overwrite' apps/desktop/src crates/` → **0 命中**
- **两表都缺**，且是**两个独立的缺口**，不能合并成一个「命令表缺失」条目

---

### 四、附带更正 2：原文档「16 个独立模式类 / `slg` 占 case 0+case 1」是**错的**（应为 15 个）

**核实方法**：以「`push <size>` 紧跟 `call 0x403140`（`operator new`）」为分配签名，
以「下一个 `jt` 目标」为 case 边界（不是固定窗口），逐 case 提取。

**逐 case 实测（17 个有效 value）：**

| case | 模式 | value | `jt[case]` | 分配大小 | 构造器 |
|---:|---|---:|---|---:|---|
| 0 | `adv` | 1 | `0x00405D12` → 共享尾 `0x405E3C` | 75,696 | `0x0042B620` |
| 1 | `slg` | 2 | `0x00405D2D` | 15,052 | `0x004164D0` |
| 2 | `slg_result` | 3 | `0x00405D58` | 36 | `0x00418E40` |
| 3 | `dialog` | 4 | `0x00405D80` | 296 | `0x0040D970` |
| 4 | `map` | 5 | `0x00405DAB` | **4,976** | `0x0040E9C0` |
| 5 | `eyecatch` | 6 | `0x00405DD6` | 32 | `0x0040DF40` |
| 6 | `chaptertitle` | 7 | `0x00405DFE` | 28 | `0x0040C1D0` |
| 7 | `title` | 8 | `0x00405E51` | 76 | `0x0041A2D0` |
| 8 | `movie` | 9 | `0x00405E79` | 392 | `0x00412E30` |
| 9 | `param` | 10 | `0x00405EA4` | 32 | `0x00413510` |
| 10 | `new` | 11 | `0x00405E26` | 75,696 | `0x0042B620`（同 case 0） |
| 11 | `load` | 12 | `0x00405EF4` → 共享尾 `0x405F1C` | 56 | `0x00414930` |
| 12 | `save` | 13 | `0x00405F09` → 共享尾 `0x405F1C` | 56 | `0x00414930`（同 case 11） |
| 13 | `config` | 14 | `0x00405F2A` | 156 | `0x0040C680` |
| 14 | `appendix` | 15 | `0x00405ECC` | 52 | `0x0040A8C0` |
| 15 | `menu` | 16 | `0x00405F4E` | 28 | `0x00412740` |
| 16 | `gameover` | 17 | `0x00405F6F` | 24 | `0x0040E550` |
| **17** | **`ending`** | **18** | **`0x0040617D`** | **不分配** | **无 → `0xF11F0001`** |
| 18（表外） | `test` | 19 | `cmp/ja` → `0x00406192` | 不分配 | 无 → `0xF11F0002` |

**原文档的两处错误：**

1. **「`slg` 在 switch 里占 case 0 + case 1 两个，对象大小分别是 75,696 B / 15,052 B」**
   → **假。`case 0` 是 `adv`（75,696 B, ctor `0x0042B620`），`case 1` 是 `slg`（15,052 B, ctor `0x004164D0`）。
   这是两个不同的类，不是同一个类的两个 case。**
   证据：`jt[0] = 0x00405D12`（`push 0x127B0` = 75,696，尾 `call 0x42B620`）；
   `jt[1] = 0x00405D2D`（`push 0x3ACC` = 15,052，尾 `call 0x4164D0`）。
2. **「去重后是 16 个独立模式类」→ 应为 15 个。**
   真正共构造器的有两组：
   - `adv`(case 0) + `new`(case 10) → 都 `call 0x42B620`，都是 75,696 B
   - `load`(case 11) + `save`(case 12) → 都经共享尾 `0x405F1C` 调 `0x414930`，都是 56 B
   `17 − 2 = 15`，与 §5.1 覆盖矩阵的 15 行自洽。

**★ 我自己的第一版提取也踩了坑（记录下来避免复用）**：最初用 `lines[i:i+26]` 固定窗口，
窗口越过 case 边界，把 `slg` 的 `call 0x4164D0` 误判成 `adv` 的构造器。
**这与台账 §7.7 / B148 记录的是同一类错误：case 窗口必须由跳转表目标地址界定，不能用固定长度。**
修正后的提取器在 `_tmp/fix-a/count_classes3.py`，判据是「`push imm` 紧跟 `call 0x403140`」。

**另一个我初稿写错的点**：`0x40EB20` / `0x416660` 不是「派生类 ctor」，是**析构函数**（详见 §二.2）。

---

### 五、本次未涉及 / 未改动

- **`reverse/` 全程只读**：未写任何 `.asm` / `.c` / `.json`
- **未改任何 `.rs`**：本任务只补证据
- **未改主台账** `docs/re_map/04-核心结论台账.md`（由 lead 合并本节）
- **未碰** `S2B-1-存疑收口.md` / `S2B-2-存档与指令完整性.md`（别的代理在改）
- **临时脚本**：`_tmp/fix-a/{read_tables,walk_tables,cases,dump_fn,compare_vt,independence,bytes_evidence,two_tables,bounds,str_scan,scan_data}.py`
  + `_tmp/fix-a/ghidra_405C70.txt`，收尾保留原样供复核（未删除，避免误删他人目录）

### 六、可复跑的最小验证集

```bash
cd /d/ga_remake && export PYTHONIOENCODING=utf-8
export IDADIR='D:\idapro91'; export PYTHONPATH='D:\idapro91\idalib\python'

# ① 0x40617D 不是函数入口
/f/python311/python.exe tools/ida_query.py GA_chs eval "
import idc, ida_funcs, ida_bytes
f = ida_funcs.get_func(0x40617D)
print(hex(f.start_ea), hex(f.end_ea), ida_bytes.is_head(0x40617D))"

# ② jt[17] == 0x40617D ；两表起点
/f/python311/python.exe _tmp/fix-a/read_tables.py
/f/python311/python.exe _tmp/fix-a/two_tables.py

# ③ 两引擎对 case 0x12 的结论
/f/python311/python.exe tools/ida_query.py GA_chs decompile 0x00405C70
/f/python311/python.exe tools/ghidra_query.py dec --prog GA_chs.exe --addr 0x405C70

# ④ map/slg 独立性（vtable + 逐槽对照 + 调用图零交叉）
/f/python311/python.exe _tmp/fix-a/independence.py

# ⑤ 机器码字节级证据
/f/python311/python.exe _tmp/fix-a/bytes_evidence.py
```
