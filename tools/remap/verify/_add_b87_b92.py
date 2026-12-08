from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B87：★★★ `0x10013B40` 不是不可取证 —— 是**取证方法不对**

### 事件

wa5 报告：
> **`0x10013B40`（Iks3DGrp）—— 不可取证**
> 在 `Iks3DGrp.dll.asm`（约 12 MB）里 `10013B40` 和 `13B40` **均 0 次命中**。
> 与 `_asm_visible.json` 记录的「Iks3DGrp 有 491 个不可取证」一致。
> **按规则标 `unread`，不编造。**

**它的自查是正确的 —— 按它用的方法，确实读不到。**

### 但按符号名可以读到

**我实测：**
```
按地址搜：  '10013B40' → 0 次
            '13B40'    → 0 次
按符号名搜：?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z → 6 次
```

**而且我已经用符号名读完了整个函数体（见 `DONE-ck-tail3-收尾三函数.md`）：**

```asm
fld [esi+1Ch] / fld [esi+20h] / fld [esi+24h]   ; 顶点 A
fld [esi+28h] / fld [esi+2Ch] / fld [esi+30h]   ; 顶点 B
fld [esi+34h] / fld [esi+38h] / fld [esi+3Ch]   ; 顶点 C
```

**→ `0x10013B40` = `XMath::Triangle::CheckInside`，365 B，完全可读，
`Triangle` 布局和算法都已解出。**

### ★★★ 这是第三次同类问题（同一根因，三个方向）

| # | 谁 | 结论 | 实际 |
|---|---|---|---|
| 1 | **我（v1）** | 报 95.2% 缺失 | **正则 `\\b` bug**（`sub_` 里下划线破坏边界） |
| 2 | **wa1** | 报 474 个不可取证（25.4%） | **真的缺了一部分，但高估** |
| 3 | **wa5（本结论）** | `0x10013B40` 不可取证 | **按符号名可读** |

**wa5 的 `0x10013B40` 判断与 wa1 当初误判 `?CopyMObj@CMObjMgr` 是同一个原因：
**Iks3DGrp 的具名导出函数在 asm 里以符号名作 proc 头，地址字符串完全不出现。**

**`?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z proc near`
—— 这行里既没有 `sub_`，也没有 `10013B40`。**

### ★ 已确认的 Iks3DGrp 取证规范（第三次强调，必须写进 worker 模板）

**Iks3DGrp 没有伪 C，取证必须按以下顺序：**

1. **查 `docs/re_map/01-summaries/Iks3DGrp.md` 拿 `old_name`**（完整 C++ 修饰名）
2. **按 `old_name` 在 `Iks3DGrp.dll.asm` 里搜 `<name> proc near`**
3. **只有①②都失败，才判 `unread`**

**绝对不要用 `0x<EA>` 或 `<EA>` 去搜 —— 具名函数的地址字符串根本不出现在 asm 里。**

**wa6 用这个方法 25/25 全部命中；我用它读到了 `0x10013B40`。
wa5 按地址搜，0 命中。**

### ★ wa5 遵守了「不编造」的纪律

> **按规则标 `unread`，不编造。** 建议用 IDA 直接补。

**这个态度是对的 —— 它没有为了凑数而硬写。
但正确做法是换方法重试，而不是标 unread。**

**→ 建议 worker 报 `unread` 前必须声明「已尝试哪几种取证路径」，
这样能区分「真的没有」和「方法不对」。**

---

## 补充记录 B88：★★★ wa5 独立发现的两个工具 bug（都是真 bug，我确认）

### Bug 1：`claim.py clean()` 的**死锁**

```python
def _has_remaining(ck):
    return bool(eas - doc)     # 还有未建档 → 保留锁
```

**wa5 的推理：**
> 剩 1 个 EA 的批次，做它的人早已退出 → 锁永不释放 → `pick_batch` 永远跳过。
> **释放条件依赖「剩余归零」，而剩余归零又依赖锁被释放。**

**实测：**
> 6 个锁里 4 个已锁 33~68 分钟（TTL 是 70 分，`3d4acf2f1568` 只差 2 分钟才自动过期）。

### ★★★ 这是我修复引入的新 bug

**台账 B76 我记录了「`clean()` 释放条件太宽 → 三方撞车」，于是改成
「EA 全部建档才释放」。结果矫枉过正 —— 变成死锁。**

| 版本 | 释放条件 | 后果 |
|---|---|---|
| 原版 | 有任一产出就释放 | **三方撞车**（3 个 worker 做同一批） |
| **我的修复** | **EA 全部建档才释放** | **死锁**（1 个 EA 的批次永不释放） |
| 正确 | **EA 全部建档 OR 认领者已退出/超时** | — |

**→ 修一个 bug 引入一个更隐蔽的 bug。**
**这次不是「过滤粒度」问题，而是「释放条件必须有两个出口」：
正常完成 或 异常放弃。**

**wa5 给的修法正确：**
> `clean()` 加「worker 已退出或超时」分支；
> 收尾时显式传 `--min-size 1`。

### Bug 2：`--min-size` 默认 3 挡掉所有收尾批次

```python
if len(biz_eas) < args.min_size:   # 1 或 2 < 3 → 全部跳过
```

> **收尾阶段的批次天然只剩 1~2 个 EA，必然被这个阈值全部过滤。**

**→ 这个阈值是我在 B58 为了「避免碎片批次」加的（默认 1 → 3）。
结果在收尾阶段变成了硬阻塞。**

| 阶段 | 合适阈值 |
|---|---|
| 主力推进期 | 3（避免碎片） |
| **收尾期** | **1（必须清零）** |

**正确做法：阈值不该是固定的，应该由「是否进入收尾阶段」决定。**

### ★ 两个 bug 的共同模式

| bug | 引入原因 | 后果 |
|---|---|---|
| `clean()` 死锁 | 上一轮修「释放太宽」 | 收尾卡死 |
| `min-size` 挡批 | 上一轮修「碎片批次」 | 收尾卡死 |

**→ 两个都是「为了解决主力期的问题而加的约束，在收尾期变成障碍」。**

**这是本项目工具链的深层教训：**
> **任何为「效率」加的约束，都必须有「收尾模式」的解除机制。
> 否则它会精确地在最需要推进的时候卡住。**

**本轮 7 个工具 bug 里，有 3 个（B58/B63 的粒度、B76 的认领、本结论的两个）
都是这一类 —— 效率约束反噬。**

---

## 补充记录 B89：★★★ `.x` 文件加载器 —— 运行时第三方 DLL（wa5）

### `0x620B949A` / `0x620BA023`（各 ~1400 B，同构）

```asm
mov  esi, offset aD3dxofDll          ; "d3dxof.dll"
call ds:__imp_GetModuleHandleA / LoadLibraryA
push offset aDirectxfilecre          ; "DirectXFileCreate"
call ds:__imp_GetProcAddress
or   esi, 80070000h                   ; HRESULT_FROM_WIN32
```

**这是 `.x` 模型文件的加载入口。**

### ★★ 重要分类修正：运行时第三方 DLL ≠ 静态库

> **`d3dxof.dll` 不属于我此前报的 4 个静态库区间，
> 而是运行时 `LoadLibrary` 的第三方 DLL**
> —— **建议单列「运行时第三方 DLL」清单，与静态库区分。**

**这是一条重要的分类原则：**

| 类型 | 判定 | Rust 处理 |
|---|---|---|
| **静态库**（D3DX8/CRT/zlib/libjpeg...） | 代码被链接进二进制 | **需逐函数移植** |
| **运行时第三方 DLL**（`d3dxof.dll`） | 通过 `LoadLibrary`/`GetProcAddress` 动态加载 | **记录接口契约，Rust 用等价库替代** |

**`d3dxof.dll` = DirectX 的 `.x` 文件解析器（DirectXFileCreate / IDirectXFile）。
Rust 侧需要 `.x` 解析器替代品，或在资源转换期预转换为 glTF。**

### 我此前的判断需要修正

**台账 B39/B45 把 `0x620B949A`/`0x620BA023` 归为「临时文件资源加载器」——
错了一半：它确实涉及文件，但核心是 `.x` 模型解析，不是通用文件读写。**

**（我读伪 C 时看到 `GetTempPathA`+`CreateFileA` 就下了结论，
没读到后面的 `LoadLibrary("d3dxof.dll")` —— 又一次「看到熟悉的模式就停止读取」。）**

---

## 补充记录 B90：★★ `0x620E1062` 的通道顺序裁定

### wa5 的纠正

```asm
shr ecx, 0Ah ; and ecx, 1Fh   → R
shr ecx, 5   ; and ecx, 1Fh   → G
and ecx, 1Fh                   → B
fld1                           → A = 1.0
add edx, 10h                   ; 16 B/像素
inc eax; inc eax               ; 2 B/像素
```

> **输出 R,G,B,A，与 `0x4777E0`（8-8-8-8，除 255）同一模式。**
> 这补齐了「本项目有两条像素格式转换路径」的证据。

### 我的伪 C 读数

```c
*a4       = (double)((px >> 10) & 0x1F) * 0.032258064;   // 我标 B
*(a4 - 3) = (double)((px >>  5) & 0x1F) * 0.032258064;   // 我标 G
*(a4 - 2) = (double)( px        & 0x1F) * 0.032258064;   // 我标 R
```

**注意伪 C 的指针算术：`a4 += 4` 之后，`a4-3` / `a4-2` 实际是 `a4+1` / `a4+2`（原始基址）。**

**所以真实写入顺序是：**
```
基址+0  = (px >> 10) & 0x1F     ← bit10-14
基址+4  = (px >>  5) & 0x1F     ← bit5-9
基址+8  = (px      ) & 0x1F     ← bit0-4
基址+12 = 1.0
```

**wa5 说「bit10-14 → R、bit5-9 → G、bit0-4 → B」。
我说「bit10-14 → B、bit5-9 → G、bit0-4 → R」。**

**汇编本身只给出位移，不给通道语义 —— 两者都是从「标准 R5G5B5 是小端存储」推断的。**
**按小端 `R5G5B5`：bit0-4 = R、bit5-9 = G、bit10-14 = B → 我的标注对。**
**按 `B5G5R5`：bit0-4 = B → wa5 的标注对。**

**→ 真正的裁定需要「这个像素格式的 D3DFORMAT 枚举值」，而它在数据段，asm 读不到。**

**处理：两个标注都保留，标注为「通道语义待定，需 D3DFORMAT 确认」。
但「大步长 16 B/像素、源 2 B/像素、alpha 恒 1.0」这三点已确定。**

### ★ D3DX8 判据第 4 次命中

**`+0x1048/+0x1050/+0x1054/+0x1058` 字段在本函数完整出现，与 wa3/wa4/wa6 在
GA_chs 测到的完全一致 → 这是 D3DX8 库代码，不是业务。**

---

## 补充记录 B91：★★ `0x6200A530` 用 `CharPrevExA` 而非 `strrchr`（DBCS 安全）

```asm
cmp cl, 5Ch ; '\\'
call ds:__imp_CharPrevExA    ; ★ DBCS 安全
mov  byte ptr [eax+1], 0
```

**wa5 的分析：**
> **中文 Windows 下 `strrchr` 会切在半个汉字上，所以用了 `CharPrevExA`。
> Rust 的 `Path::parent()` 无此问题。**

**★ 这是一个重要的移植提示：本项目是中文版（GA_chs），路径含中文，
所以所有路径处理都用 DBCS 安全 API。**

**Rust 侧用 `Path::parent()` 天然正确，但要注意：
如果读入的原版路径字符串是 DBCS 编码（Shift-JIS/GBK），
需要先正确解码再交给 `Path`。**

---

## 补充记录 B92：★★ wa5 提出的 `E9` 型 thunk 遗漏

### 问题

> **`detect_import_thunks()` 只认 6 字节 `FF 25`，漏了 `E9` 型 `jmp rel32` thunk。**
> 证据：`0x620E23F0` 只有 3 行 —— `jmp sub_620DE3E8`，是纯跳板不是真函数。
> 这类会被当成业务函数派下去。

### 我确认

**MSVC 生成的 thunk 有两种形态：**

| 形态 | 编码 | 用途 |
|---|---|---|
| 导入 thunk | `FF 25 <abs32>` | 跳到 IAT 项 |
| **跳板 thunk** | **`E9 <rel32>`** | **跳到同模块内的另一函数** |

**`E9` 型是「函数别名/转发」，编译期优化产物。**

**→ 应加入 thunk 判定：函数体只有一条 `jmp rel32` 且目标在同一模块内。**
"""

if "补充记录 B87" not in t:
    p.write_text(t.rstrip() + ADD, encoding="utf-8")
    print("已追加 B87-B92")
else:
    print("已存在")
