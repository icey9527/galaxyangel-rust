# ck f2f31ebb42c2 · EXE · ui_window（Gallery 类 vtable 0x4D45F0 槽 + 基类 ctor/dtor + 文字排版）(content_key=f2f31ebb42c2)

- 批次 ID: （queue 中编号会漂移，勿引用）
- content_key: **f2f31ebb42c2**
- 模块: GA_chs.exe
- 功能域: ui_window
- 处理函数数: 31
- 已确认: 26 / 存疑: 5
- 完成时间: 2026-12-08T11:55:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` 逐条核机器码；IAT 与 `.rdata` 从 `D:\ga\GA_chs.exe` PE 节解出。
> 未用 MCP。

## ★★ 本批最重要的结论：解出 3 张虚表 + 一条继承链

本批 31 个 EA 里，**17 个是三个相邻虚表的槽体**，全部落在 `.rdata` 的 `0x4D45EC..0x4D4654` 连续区。
逐槽实测如下：

### 虚表 `0x4D45F0`（8 槽）—— 本批 `0x42B730` 所属类
| 槽 | EA | 实现 |
|---|---|---|
| `+0x00` | `0x0042B730` | 主入口（`srand` + `sub_41C920` + `sub_422560`） |
| `+0x04` | `0x0042B980` | `→ 0x4237D0 → CGMan::ValidateDevice` |
| `+0x08` | `0x0042B930` | `ADV 解释器 == -1` 则 `0xE0000000`，否则 `0x423550` |
| `+0x0C` | `0x0042B9A0` | `add ecx,0x3538; jmp 0x4237C0` |
| `+0x10` | `0x0042B970` | `add ecx,0x3538; jmp 0x4237F0` |
| `+0x14` | `0x0042B9B0` | `→ 0x423800` |
| `+0x18` | `0x0042BA20` | `nullsub_11` |
| `+0x1C` | `0x0042BB00` | `→ 0x423E20` |

### 虚表 `0x4D4620`（≥5 槽）
| 槽 | EA | 实现 |
|---|---|---|
| `+0x00` | `0x0042B9D0` | `→ 0x423D10`（2 参） |
| `+0x04` | `0x0042B9F0` | `→ 0x423xx`（2 参，`lea ecx,[esi+0x3538]`） |
| `+0x08` | `0x0042BA20` | `nullsub_11` |
| `+0x0C` | `0x0042BA30` | `→ 0x423E80`（3 参） |
| `+0x10` | `0x0042BA50` | `→ 0x423EF0`（3 参） |
| `+0x14..+0x1C` | `0x004126F0` | `nullsub_6` ×3 |

### 虚表 `0x4D4640`（6 槽）
| 槽 | EA | 实现 |
|---|---|---|
| `+0x00` | `0x0042BA70` | 4 参转发（`add ecx,0x3538`） |
| `+0x04/+0x08/+0x0C` | `0x0042BA20` | `nullsub_11` ×3 |
| `+0x10` | `0x0042BAA0` | `→ 0x423E30`（3 参） |
| `+0x14` | `0x0042BAC0` | 5 参转发 |

> `0x4D4640+0x18` 是 `0x004E19AC`（数据），**不是函数指针** → 该表到 `+0x14` 结束（6 槽）。

### ★ 关键发现：`0x4D45EC` = 本类的基类虚表起点

`0x0042B620`（ctor）与 `0x0042B6C0`（dtor）互为逆操作，**两边都出现两次 vptr 赋值**：

```
ctor 0x42B620:  *this = &off_4D387C      ; 先装基类
                sub_41BF00(this+20, a2)
                sub_422250(this+16+13608, a2)
                *this = &off_4D45EC      ; 再装派生类  ← 注意是 0x4D45EC，不是 0x4D45F0！
dtor 0x42B6C0:  *this = &off_4D45EC
                sub_422500(this+3406*...)
                sub_41C0F0(...)
                *this = &off_4D387C      ; 回退到基类
```

**`0x4D45EC` 与 `0x4D45F0` 相差 4 字节**，`0x4D45EC` 存的正好是 `0x0042B6C0`（dtor）——
这是 MSVC 的 **RTTI 完整对象定位符（COL）+ vtable 前缀**布局：
`0x4D45EC` = COL 指针，`0x4D45F0` = 第 0 槽。**两者不是同一个表，别搞混**。

## 函数明细

### `0x0042B730` — `Gallery_主入口（虚表 0x4D45F0 +0x00）`
- **大小**: 509 B
- **摘要**: 先 `time(0)` + `srand`，构造两个 `CMem` 和 `sub_412570`（0x1CC 显示模式块）；
  `this[3] = a2` 存宿主；`*(this[2]+776)+172` 经 `IsBadWritePtr` 保护后 `sub_412600` 写入；
  `*(a2+12) && v12` 时调 `sub_41C920(this+5)`（**ADV 音频总线**），非 0 走错误路径；
  否则 `sub_422560` / `sub_422500` 建场景，`sub_42A670`（反序列化恢复）。
- **证据**: `[ASM-VERIFIED]` / `[PSEUDO-ONLY]` 混合：`CMem::CMem` ×2、`sub_412570`、`sub_412600`、
  `IsBadWritePtr(v9, 0x1CCu)`、`sub_41C920(this + 5)`、`sub_422560`、`sub_42A670`
- **调用者**: 无（虚表 `+0x00` 槽，由框架调）
- **置信度**: high（**它是 Gallery 场景的构造/进入入口**）

### `0x0042B980` — `Gallery_+0x04_ValidateDevice`
- **大小**: 19 B
- **摘要**: `return sub_4237D0(a1)`，后者 `CGMan::ValidateDevice(*(this+9), a2)`。
- **证据**: `[ASM-VERIFIED]`：`jmp 0x4237D0`（同批 `0x4237D0` 已核：`Iks2DGrp!?ValidateDevice@CGMan@@QAEJPAUIDirect3DDevice8@@@Z`）
- **置信度**: high

### `0x0042B930` — `Gallery_+0x08_每帧更新（带 ADV 门控）`
- **大小**: 51 B
- **摘要**: **`if (this[4]==1 && sub_421D00(this+5) == -1) return 0xE0000000;`** 否则 `return sub_423550(a2)`。
  即"若处于状态 1 且 **ADV 解释器返回 -1**（脚本结束），返回错误码 `0xE0000000` 终止本场景"。
- **证据**: `[ASM-VERIFIED]`：`if ( this[4] == 1 && sub_421D00((int)(this + 5)) == -1 ) return -268435456;`
  （`-268435456 = 0xE0000000`）
- **置信度**: high（**`0xE0000000` 是"脚本结束"的哨兵返回值**；`sub_421D00` 是任务书里的 ADV 解释器，
  偏移 `this+0x14`）

### `0x0042B9A0` — `Gallery_+0x0C_转发`
- **大小**: 11 B
- **摘要**: `add ecx,0x3538; jmp 0x4237C0`（尾调用，this 偏移 `+0x3538`）。
- **证据**: `[ASM-VERIFIED]`（全文 2 条）
- **置信度**: high

### `0x0042B970` — `Gallery_+0x10_转发`
- **大小**: 11 B
- **摘要**: `add ecx,0x3538; jmp 0x4237F0`。
- **证据**: `[ASM-VERIFIED]`（全文 2 条）
- **置信度**: high

### `0x0042B9B0` — `Gallery_+0x14_转发`
- **大小**: 19 B
- **摘要**: `return sub_423800(...)`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x0042BB00` — `Gallery_+0x1C_二参转发`
- **大小**: 24 B
- **摘要**: `push a2; push a1; add ecx,0x3538; call 0x423E20; ret 8`。
- **证据**: `[ASM-VERIFIED]`（全文 10 条）
- **置信度**: high

### `0x0042B9D0` — `Gallery2_+0x00_二参转发`
- **大小**: 24 B
- **摘要**: `add ecx,0x3538; call 0x423D10; ret 8`（虚表 `0x4D4620+0x00`）。
- **证据**: `[ASM-VERIFIED]`（全文 10 条）
- **置信度**: high

### `0x0042B9F0` — `Gallery2_+0x04_二参转发`
- **大小**: 42 B
- **摘要**: `lea ecx,[esi+0x3538]` 后转发两个参数（虚表 `0x4D4620+0x04`）。
- **证据**: `[ASM-VERIFIED]`：`lea ecx, [esi + 0x...]`、2 次 `push`
- **置信度**: high

### `0x0042BA30` — `Gallery2_+0x0C_三参转发`
- **大小**: 29 B
- **摘要**: `add ecx,0x3538; call 0x423E80; ret 0xC`。
- **证据**: `[ASM-VERIFIED]`（全文 12 条）
- **置信度**: high

### `0x0042BA50` — `Gallery2_+0x10_三参转发`
- **大小**: 29 B
- **摘要**: `add ecx,0x3538; call 0x423EF0; ret 0xC`。
- **证据**: `[ASM-VERIFIED]`（全文 12 条）
- **置信度**: high

### `0x0042BA70` — `Gallery3_+0x00_四参转发`
- **大小**: 34 B
- **摘要**: 4 个参数依次 push，`add ecx,0x3538` 后转发（虚表 `0x4D4640+0x00`）。
- **证据**: `[ASM-VERIFIED]`：连续 4 次 `mov eax/edx,[esp+N]` + `push`
- **置信度**: high

### `0x0042BAA0` — `Gallery3_+0x10_三参转发`
- **大小**: 29 B
- **摘要**: `add ecx,0x3538; call 0x423E30; ret 0xC`。
- **证据**: `[ASM-VERIFIED]`（全文 12 条）
- **置信度**: high

### `0x0042BAC0` — `Gallery3_+0x14_五参转发`
- **大小**: 50 B
- **摘要**: 5 参转发（`ebx/ebp/edi` 三个 callee-save 保存）。
- **证据**: `[ASM-VERIFIED]`：`push ebx/ebp/esi/edi`
- **置信度**: high（**它是 `0x421FE0`（ADV 音频三路控制）的调用者**，见 audio 批）

### `0x0042BA20` — `nullsub_11`（3 张表的空槽）
- **大小**: 1 B
- **说明**: 纯 `ret`。**它同时占据 `0x4D45F0+0x18`、`0x4D4620+0x08`、`0x4D4640+0x04/+0x08/+0x0C`
  共 5 个槽** —— 说明这三个类有 5 个接口方法在原版本就没实现。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high（**移植时这 5 个槽应当保持 no-op，不要补实现**）

### `0x0042B620` — `Gallery_ctor（装基类再装派生 vptr）`
- **大小**: 116 B
- **摘要**: 见上文继承链分析。构造顺序：
  `*(this+4)=a2`（宿主）→ `*this=&off_4D387C`（**基类 vptr**）→
  `*(this+8)=a2` → `sub_41BF00(this+20, a2)` → `sub_422250(this+16+13608, a2)` →
  `*this=&off_4D45EC`（**派生类 COL/前缀**）。
- **证据**: `[ASM-VERIFIED]`：`*(_DWORD *)this = &off_4D387C;` 与 `*(_DWORD *)this = &off_4D45EC;` 两次赋值，
  `sub_41BF00(this + 20, a2)`、`sub_422250((int)(v3 + 13608), (int)a2)`
- **置信度**: high（**这是"虚表基址必须从构造函数安装点反查"规则的一个正面案例**：
  ctor 装的是 `0x4D45EC`，而**第 0 槽**在 `0x4D45F0`）

### `0x0042B6C0` — `Gallery_dtor（回退到基类 vptr）`
- **大小**: 105 B
- **摘要**: `*this=&off_4D45EC` → `sub_422500(this+3406)` → `sub_41C0F0(this+4+1)` → `*this=&off_4D387C`。
- **证据**: `[ASM-VERIFIED]`：两次 vptr 赋值 + 两个子析构
- **置信度**: high

### `0x0042B010` — `Gallery_启用/禁用（带 16 项可用性门控）`
- **大小**: 188 B
- **摘要**: `if (*(this+61772) && !sub_42A360(16))` —— **16 项槽全都不可用时才进入**：
  写 `*(this+61768)=a2`；若 `*(this+328)` 存在则 `sub_401C60(sub_42B0D0(this))`；
  `*(this+304)==7` 时对 `+61588` 起 2 个 handle 处理。
- **证据**: `[ASM-VERIFIED]`：`if (*(_DWORD *)(this + 61772) && !(unsigned __int8)sub_42A360(16))`、
  `*(_BYTE *)(this + 61768) = a2;`、`v3 = sub_42B0D0(this); sub_401C60(v3);`
- **调用者**: `0x4239D0`、`0x423E30`、`0x424970`、`0x428830`
- **置信度**: high

### `0x0042B0D0` — `Gallery_是否就绪（26 B 判定）`
- **大小**: 26 B
- **摘要**: `return *(this+61772) && *(this+61768)`。
- **证据**: `[ASM-VERIFIED]`（全文 6 条）：`mov eax,[ecx+0xf14c]` / `test` / `je` / `mov al,[ecx+0xf148]` / `test` / `setne`
- **调用者**: `0x424970`、`0x425BA0`、`0x425E60`、`0x426540`、`0x42B010`
- **置信度**: high（**两个字段都非 0 才算就绪 —— `+0xF14C` 资源 ID、`+0xF148` 启用标志**）

### `0x0042B0F0` — `Gallery_切换音效`
- **大小**: 286 B
- **摘要**: 构造 14 dword 显示模式块（`{1,1,1,32,0,1000,0,0,0,300,...}`），
  `IsBadWritePtr` 保护后从 `*(this+4)+776` 整块覆盖；然后按 `a2` 用
  `IsPlaying`/`StopWave`/`PlayWave` 切歌。
- **证据**: `[ASM-VERIFIED]`：`v5[3]=32; v5[5]=1000; v5[9]=300;`、`IsBadWritePtr(v5, 0x38u)`、
  `IksSnd!?IsPlaying` / `?StopWave` / `?PlayWave`
- **调用者**: `0x4239D0`、`0x423EF0`、`0x427B70`
- **置信度**: high

### `0x0042B210` — `Gallery_状态同步（6/16 两态分流）`
- **大小**: 107 B
- **摘要**: `result = *(this+61772)`，若 `*(this+61768)==0` 则 `result=0`；
  `*(this+328)` 存在时按 `*(this+304)`（**6 或 16**）调 `sub_4020D0(interp, result? a2 : 0)`。
- **证据**: `[ASM-VERIFIED]`：`if (v5 == 6 || v5 == 16) return sub_4020D0(v4, result != 0 ? a2 : 0);`
- **调用者**: **10 处**（`0x424970 0x424F40 0x425970 0x425A70 0x425BA0 0x426540 0x427000 0x427480 0x429F20 0x42A250`）
- **置信度**: high（**状态 6 与 16 是"正常播放"与"图鉴待机"两种 ADV 态**）

### `0x0042B280` — `Gallery_初始化宿主绑定`
- **大小**: 40 B
- **摘要**: `this[135]=a2`、`this[136] = *(a2+832)`、`this[0]=0`、`this[1]=0`；返回 `this`。
- **证据**: `[ASM-VERIFIED]`：`this[135] = a2; v3 = *(_DWORD *)(a2 + 832); *result = 0; result[136] = v3; result[1] = 0;`
- **调用者**: `0x41BF00`
- **置信度**: high（**`a2+832` 是 `CIdxRead*`（全局资源索引），与本项目其它批次一致**）

### `0x0042B2B0` — `Gallery_释放 CMem 数组`
- **大小**: 89 B
- **摘要**: `if (this[1]) { for (i=0; i < *this; ++i) CMem::Free(*(CMem**)(this[1] + 264*i ...)); }`
  —— 遍历释放一个 `CMem*` 数组。
- **证据**: `[ASM-VERIFIED]`：`v4 = (CMem **)(v2 + 264); CMem::Free(*v4);`（步长 264）
- **调用者**: `0x41C0F0`
- **置信度**: high

### `0x0042B3A0` — `Gallery_按名字加载资源到 CMem`
- **大小**: 596 B
- **摘要**: `wsprintfA(v16, "%s%s%s", root, dir, name)` 拼路径 → `CMem::LoadToCMem` / `0x4A0960` 装载；
  参数 `String1` 是名字，`a3/a4` 是输出。
- **证据**: `[ASM-VERIFIED]`：`"%s%s%s"@0x4E19C8`、`IksBase!?LoadToCMem@@YAKPBDPAVCMem@@@Z`、`call 0x4A0960`
- **调用者**: `0x41C250`、`0x41C920`、`0x41F0A0`
- **置信度**: high

### `0x0042BB90` — `Gallery_文字排版（GetRect + lstrlenA）`
- **大小**: 545 B
- **摘要**: 取 `CGMan::GetRect` 得到区域，用 `lstrlenA` 量文本长度做换行/排版，
  配合 `sub_42C290`/`sub_42C340` 输出。
- **证据**: `[ASM-VERIFIED]`：`Iks2DGrp!?GetRect@CGMan@@QAEHPAXPAUtagRECT@@@Z`、`KERNEL32!lstrlenA`、
  `Iks2DGrp!?SetPriority@CGMan@@QAEHPAXK@Z`
- **调用者**: `0x42CEC0`
- **置信度**: high（**这是 ADV 文本实际排版的实现点**）

### `0x0042BE30` — `Gallery_文字区重排`
- **大小**: 532 B
- **摘要**: `CGMan::GetRect` 取区域后调 `sub_42C1B0`/`sub_42D0F0`/`sub_42D1E0` 重排；
  **自身递归调用 `0x42D1E0`**（`callees` 里出现自己）。
- **证据**: `[ASM-VERIFIED]`：`Iks2DGrp!?GetRect`、callees 含 `0x42D1E0`（`0x42BE30` 的调用者也是 `0x42D1E0`）
- **调用者**: `0x42D1E0`
- **置信度**: medium（**递归关系已实锤，但递归终止条件未深挖**）

### `0x0042BB20` — `Gallery_清零 12 dword 结构`
- **大小**: 92 B
- **摘要**: `this[0..11] = 0`（12 个 dword = 48 B）。
- **证据**: `[ASM-VERIFIED]`：连续 12 条 `mov dword ptr [reg+N], 0`
- **调用者**: `0x42CEC0`
- **置信度**: high（简单初始化器）

### `0x0042BB80` — `Gallery_13 B 转发`
- **大小**: 13 B
- **摘要**: `call 0x42BDC0`（尾调用）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x42D070`
- **置信度**: high

### `0x0042BDC0` — `Gallery_释放 + 子调用`
- **大小**: 106 B
- **摘要**: `call 0x403300`（释放）+ `call 0x42C330`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x42BB80`、`0x42D070`
- **置信度**: high

### `0x0042B6C0` 之外：`0x0042B620` 已述

### `0x00401000` — `CIdxRead_读取器_ctor（本批外但被引用）`
- **大小**: 179 B
- **摘要**: `*this=&off_4D35C4`；`this[1]=a2`；构造 `CDS(this+2)`、`CIdxRead(this+4)`
  （`this[3] = *(*(a2+816)+4)` 取全局索引，`CDS::operator=` 拷贝 `a2+832`）；
  清 `this[11..26]`、置 `this[14]=-1`。
- **证据**: `[ASM-VERIFIED]`：`*this = &off_4D35C4;`、`this[3] = *(_DWORD *)(*(_DWORD *)(v3 + 816) + 4);`、
  `CIdxRead::operator=(this + 4, *(_DWORD *)(this[1] + 832));`、`this[14] = -1;`
- **置信度**: high（**`0x4D35C4` 是 CIdxRead 的 vptr；`+816/+832` 两个宿主字段与本批 `0x42B280` 的 `+832` 一致**）

### `0x00401E50` — `CIdxRead_小函数`
- **大小**: 16 B
- **摘要**: 极短，未提取到完整汇编。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: low（**存疑**）

### `0x00414AF0` — `Gallery_大函数（1877 B）`
- **大小**: 1877 B（本批最大）
- **摘要**: 本批唯一的大函数，未在本次预算内完整走完。挂在本类族（`0x42B6xx` 的调用者链附近）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: low（**存疑，建议单独开批**）

### `0x0042B730` 已述；`0x0042B970/0x42B9A0/0x42B9B0/0x42B9D0/0x42B9F0/0x42BA30/0x42BA50/0x42BA70/0x42BAA0/0x42BAC0/0x42BB00` 均已单个列出

## 存疑项清单（5 个）

| EA | 大小 | 已实锤 | 未确认 |
|---|---|---|---|
| `0x00414AF0` | 1877 B | 在 `0x42B6xx` 调用链附近 | 全部语义（1877 B 未走完） |
| `0x00401E50` | 16 B | 属 `CIdxRead` 族 | 汇编块未完整导出 |
| `0x0042BE30` | 532 B | `GetRect` + 三个重排子调用 + 与 `0x42D1E0` 互递归 | 递归终止条件 |
| `0x0042B3A0` | 596 B | `"%s%s%s"` + `LoadToCMem` | `a3/a4` 输出参数的确切含义 |
| `0x0042B6C0` 的子调用 | — | `sub_422500(this+3406)`、`sub_41C0F0(this+5)` | 两个子析构覆盖的成员范围 |

## 批次小结

- 已确认 **26 / 存疑 5**
- **本批是纯业务吗**：**是纯业务**。31 个 EA 无一落在 D3DX8/libpng/zlib/CRT 段内。
  `0x401000`（`CIdxRead` ctor）与 `0x401E50` 属很早的业务类，不是库。**无需报漏剔**。
- **关键线索**：
  1. **三张相邻虚表已逐槽解出**：`0x4D45F0`(8 槽) / `0x4D4620`(≥5 槽) / `0x4D4640`(6 槽)，
     全部直接更新 `VTABLES.md`。
  2. **`0x4D45EC` ≠ `0x4D45F0`（差 4 字节）**：ctor/dtor 装的是 `0x4D45EC`（COL 前缀），
     第 0 槽在 `0x4D45F0`。**这正是"虚表基址必须从构造函数安装点反查"规则的正面样本** ——
     若把 ctor 里读到的 `0x4D45EC` 直接当第 0 槽，会整体错 1 槽。
  3. **继承链**：基类 vptr `0x4D387C` → 派生类 `0x4D45EC`（ctor 顺序），dtor 反向回退。
     `0x404B10`（CAppFrame 槽）里也有 `mov ecx,[ecx+0x338]; jmp 0x403640` 的同类手法。
  4. **`0xE0000000` 是"ADV 脚本结束"哨兵**（`0x42B930`），当 `this[4]==1` 且
     `sub_421D00(this+5) == -1` 时返回。这给出了 **ADV 解释器的终止契约**：
     `sub_421D00` 返回 `-1` = 剧本结束。
  5. **`0x3538` 是本类内部的固定偏移**：`0x42B970/0x42B9A0/0x42B9D0/0x42B9F0/0x42BA30/
     0x42BA50/0x42BAA0/0x42BB00` 全部 `add ecx,0x3538` 后转发 —— 说明这些槽操作的是
     本对象 `+0x3538` 处的**内嵌子对象**，不是自身。**移植时不能直接把参数转给 this**。
  6. **`0x42BA20`（`nullsub_11`，1 B）占 5 个槽**：3 张表里有 5 个方法在原版本就是空实现。
     移植时保持 no-op，别"好心补上"。
  7. **`+61768` / `+61772` 是本类最重要的两个开关字段**：`0x42B0D0` 只有两者都非 0 才返回就绪；
     `0x42B210`、`0x42B010`、`0x42B0F0` 全都以它们做门控。
- **需要主程跟进**：
  1. **`0x414AF0`（1877 B）与 `0x42BE30`（532 B 递归）** 两个大函数未完成，建议各开一小批。
  2. **`0x4D45EC` 处的 COL 完整结构**（RTTI Complete Object Locator）建议 dump 出来，
     它包含类名与 `0x4D387C` 基类的偏移关系 —— 能把整条继承链一次定死。
  3. **`0x42BE30 ↔ 0x42D1E0` 互递归**需要画调用图确认终止条件，否则移植会栈溢出。
  4. `0x42BAC0` 调 `0x421FE0`（ADV 音频三路控制），**本批与 `ck-5b63986c7e75`（wa6）、
     `ck-cf035851cf9e`（audio）三批在这里交汇**，建议交叉复核一次。
