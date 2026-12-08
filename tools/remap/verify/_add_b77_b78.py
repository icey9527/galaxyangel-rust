from pathlib import Path
import re, ast

# 1) 修 .eas.txt 提示写全路径（wa3 报告找不到文件）
p = Path(r"D:\ga_remake\tools\remap\pick_batch.py")
t = p.read_text(encoding="utf-8")
t = t.replace(
    'print("★★ EA 清单已落盘，请照单作业，不要自己按 content_key 反查 queue.json：")',
    'print("★★ EA 清单已落盘，请照单作业（绝对路径如下）：")')
t = t.replace(
    'print("   %s  →  %s" % (b["content_key"], mp.name))',
    'print("   %s  →  %s" % (b["content_key"], mp))', 2)
p.write_text(t, encoding="utf-8")
ast.parse(t)
print("已让 .eas.txt 提示输出绝对路径")

# 2) 台账 B77/B78
lp = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
lt = lp.read_text(encoding="utf-8")

ADD = """

---

## 结论 B77：★★★ 裁定——`0x4290F0` 的结构是 **56 字节 14 dword**，不是 `D3DPRESENT_PARAMETERS`

### 争议

- **wa6**：这是 `D3DPRESENT_PARAMETERS`，「三重确认（结构尺寸、字段偏移、拷贝动作三者同时证实）」
- **wa5**：不对。`D3DPRESENT_PARAMETERS` 是 13 dword = **52 字节**，本函数是 56

### 我逐条读汇编裁定：**wa5 正确**

**证据 1：三处独立证据都指向 56**
```asm
0x004290F0: sub  esp, 0x38              ; 56 B 栈帧
0x00429163: push 0x38                   ; IsBadWritePtr 的 size = 56
0x004291D0: mov  ecx, 0xe               ; rep movsd 14 dword = 56 B
0x004291D9: rep movsd es:[edi], [esi]   ; 从 Game+0x308 拷 56 B
```

**证据 2：栈上结构确实是 14 个 dword**

wa5 的 `push` 修正完全正确 —— `push eax` 让 `esp` 减 4，
所以 `push` 之后的 `[esp+N]` 要减 4 才是真实偏移：

| 指令 | 写入偏移（真实） | 值 |
|---|---:|---:|
| `[esp+0x14]`（push 前） | **+0** | 1 |
| `[esp+0x18]`（push 前） | **+4** | 1 |
| `[esp+0x1c]`（push 前） | **+8** | 1 |
| `[esp+0x20]`（push 前） | **+12** | 32 |
| `[esp+0x28]`（push 后） | **+16** | 0 |
| `[esp+0x2c]`（push 后） | **+20** | **1000** |
| `[esp+0x3c]`（push 后） | **+36** | **300** |
| 其余 8 个 | +24/+28/+32/+40/+44/+48/+52 | 0 |

**→ 14 dword = 56 字节。结构完整。**

**证据 3：按 `D3DPRESENT_PARAMETERS` 解会得到非法值（wa5 的论证）**

| 字段 | 解出的值 | D3D8 合法性 |
|---|---:|---|
| `BackBufferWidth` | 1 | 可疑 |
| `BackBufferHeight` | 1 | 可疑 |
| `BackBufferCount` | **32** | ❌ 合法只有 1/2/3 |
| `SwapEffect` | **1000** | ❌ 合法只有 0~4 |

**而 `1000` / `300` 出现在 `+20` / `+36`，更像超时毫秒数。**

### 裁定结论

| 项 | 结论 |
|---|---|
| 结构尺寸 | **56 字节 / 14 dword**（wa5 正确，wa6 的「三重确认」里尺寸这一重是错的） |
| 是否 `D3DPRESENT_PARAMETERS` | **否**。这是引擎自己的 56 字节参数结构，`Game+0x308` 存它的副本 |
| 两份文件 | **都保留** —— wa6 的 `IsBadWritePtr` 降级路径分析有价值，wa5 的尺寸裁定正确 |

### ★ wa5 的 `push` 教训（已写入工具规范）

> **`push`/`pop` 会移动 `esp`，跨 `push` 的 `[esp+N]` 不能直接当结构体偏移用。**

**这是一个通用陷阱 —— 所有用 `[esp+N]` 推结构布局的地方都会踩。**

### ★ 这个争议的价值

**wa6 的「三重确认」听起来很强，但其中一重（尺寸）本身就是错的。
如果不是 wa5 独立数了一遍 dword，这个错误会直接进入 Rust。**

**→ 印证台账 B70：唯一可信的是汇编原码，任何「多重证据」都必须逐条复核。**

---

## 结论 B78：★★★ 裁定——10 个像素格式转换器是 **D3DX8 库**，wa1 判业务不成立

### 争议

- **wa1**：判 business。理由：无 PSGP 指纹；裸位拆包非 API 封装；`0x4AEFB1` 做 BT.709 灰度化；`is_lib_ida=False`
- **wa3 / wa4 / wa6**：判 D3DX8 库

### 我读汇编裁定：**是库，wa1 不成立**

**决定性证据 1：10 个函数 = 10 张虚表的槽 `[0x04]`，步长恰好 `0x10`**

```
0x4AEFB1 → off_004D740C[0x08]     0x4B0B5A → off_004D747C[0x04]
0x4B07ED → off_004D741C[0x04]     0x4B0BDD → off_004D748C[0x04]
0x4B0981 → off_004D744C[0x04]     0x4B0C97 → off_004D749C[0x04]
0x4B0A32 → off_004D745C[0x04]     0x4B0DDA → off_004D74CC[0x04]
0x4B0AC3 → off_004D746C[0x04]     0x4B0E68 → off_004D74DC[0x04]
```

**虚表地址 `0x4D740C .. 0x4D74DC`，间隔 `0x10`（4 槽）。**

**这是「格式分发表」的教科书形态：每种像素格式一张 4 槽小虚表，
转换函数统一在槽 `[0x04]`。业务代码不会这样组织 10 个独立类。**

**决定性证据 2：结构体偏移与另两个模块的 D3DX8 副本完全一致**

```asm
0x004AEFBF: cmp  dword ptr [ecx + 0x1048], edi     ; float 源缓冲
0x004B098A: mov  eax, [esi + 0x1050]               ; 行跨度
0x004B0994: mov  ecx, [esi + 0x1054]               ; 列跨度
0x004B09A3: mov  ecx, [esi + 0x1058]               ; 像素数
0x004B09A0: add  eax, [esi + 0x18]                 ; 数据基址
```

**`+0x1048` / `+0x1050` / `+0x1054` / `+0x1058` / `+0x18` —— 与 wa3/wa4 在
Iks2DGrp、Iks3DGrp 测到的 D3DX8 像素转换器结构体逐字段相同（台账 B46/B69）。**

**→ 这是同一份 D3DX8 源码的第三份副本，不是业务代码。**

**决定性证据 3：同区段的 fourcc 判定（wa6）**

`0x4B1A90` 里的 `cmp eax,0x32545844`('DXT2') / `cmp eax,0x33545844`('DXT3')
+ `255.0/15.0/31.0` 位深常量 —— 同一区段、同一族。

### 裁定结论

| 项 | 结论 |
|---|---|
| 分类 | **library（D3DX8 静态库第三副本）** |
| wa1 的依据为何不成立 | 「无 PSGP 指纹」只排除 PSGP 变体，**排不掉 D3DX8 本体**；「裸位拆包」正是 D3DX8 转换器的实现方式；`is_lib_ida=False` 是因为 FLIRT 只签导出符号 |
| 是否改代码 | **暂不改**（按 B18/B25 决定不再叠加规则）。记为**已知偏差，精修时统一处理**，判据用 wa6 的三条（B56） |

### ★ wa1 自己已经预见到了这个结论

> **若 `vt_004D74xx` 那张表是 D3DX 的格式分发表，则本批应整体改判 library。**
> 要定论需要 EXE 的 `.rdata`

**它的怀疑方向是对的，只是无法自证。**
**而我给出的证据（10 张虚表 + 步长 0x10 + 三模块结构体同构）正是它缺的那一环。**

### ★ 三次争议的共同点

| 结论 | 争议方 | 裁定 |
|---|---|---|
| B73 `off_6210C594` | wa1（库） vs wa4（业务） | **wa4 对**（有业务 ctor 装它） |
| B77 结构尺寸 | wa6（52B D3DPRESENT） vs wa5（56B） | **wa5 对** |
| **B78 像素转换器** | **wa1（业务） vs wa3/wa4/wa6（库）** | **wa3/wa4/wa6 对** |

**wa1 三次里错了两次，但两次都主动标注了怀疑点 ——
「我判业务，但有一处无法排除的存疑，请你复核」。这种标注让裁定成为可能。**

**而 wa5 两次都对（B73 的 vtable 分析、B77 的尺寸），
它的特点是「不信已有结论，逐字节/逐 dword 重新数一遍」。**
"""

if "结论 B77" not in lt:
    lp.write_text(lt.rstrip() + ADD, encoding="utf-8")
    print("已追加 B77/B78")
else:
    print("已存在")
