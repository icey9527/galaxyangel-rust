from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B112：★★★ 3,731 / 3,731 = **100.00%** 严格口径达成

### 最终状态

```
业务函数总数: 3,731

L1 有独立标题小节 : 3,731  (100.0%)   ← 每个业务函数都有自己的 ### 0x... 小节
L2 有结构级记录   :     0  (0.0%)
L0 完全没出现     :     0  (0.0%)

模块           business    L1标题   L2记录   L0缺失
GA_chs             1581      1581        0        0
Iks2DGrp            841       841        0        0
Iks3DGrp            776       776        0        0
IksApp              156       156        0        0
IksBase             221       221        0        0
IksSnd              156       156        0        0
```

**这是严格口径的 100% —— 每个业务函数都有自己的独立分析小节，
而不只是「在别人文档里被提到过」。**

### 补档历程

| 阶段 | L1 覆盖率 | 说明 |
|---|---:|---|
| 初始 | 78.7% | 只有 2,935 个有独立小节 |
| 分级后 | 83.8% (3,128) | 识别出 603 个 L2 + 0 个 L0 |
| L2 补档后 | 95.4% (3,559) | 6 个代理补 429 个 |
| **L3 终补后** | **100.0% (3,731)** | 6 个代理补 172 个 |

### 补档产出（13 份文档 / 614 个独立小节）

| 文件 | 小节数 | 大小 |
|---|---:|---:|
| `DONE-L2-EXE-补档.md` | 111 | 56.4 KB |
| `DONE-L2-Iks2DGrp-补档.md` | 81 | 40.2 KB |
| `DONE-L2-Iks3DGrp-补档.md` | 72 | 32.3 KB |
| `DONE-L2-IksApp-补档.md` | 53 | 31.3 KB |
| `DONE-L2-IksBase-补档.md` | 44 | 34.6 KB |
| `DONE-L2-IksSnd-补档.md` | 72 | 29.8 KB |
| `DONE-L2-复核Iks2DGrp.md` | 5 | 12.1 KB |
| `DONE-L3-EXE-终补.md` | 71 | 39.1 KB |
| `DONE-L3-Iks2DGrp-终补.md` | 24 | 21.0 KB |
| `DONE-L3-Iks3DGrp-终补.md` | 19 | 23.1 KB |
| `DONE-L3-IksApp-终补.md` | 16 | 20.9 KB |
| `DONE-L3-IksBase-终补.md` | 11 | 30.2 KB |
| `DONE-L3-IksSnd-终补.md` | 35 | 34.4 KB |

**`check_consistency.py` exit=0，事实层分布不变
（business 3,732 / library 5,430 / thunk 1,187）。**

### ★ 这个 100% 与之前那个 100% 的区别

| | 之前的 100% | **现在的 100%** |
|---|---|---|
| 口径 | `documented_ea()` 全文 8 位地址 | **独立 `### 0x...` 小节** |
| 含义 | 「有人在文档里提过」 | **「为它单独分析过」** |
| 数量 | 3,731（提到过） | **3,731（有小节）** |
| 可信度 | 低（正文顺带提及也算） | **高（必须立小节）** |

**用户追问「完美了？还是没检查？」正是促成了这个转变。**

---

## 补充记录 B113：★★★ wa2 的「链表式句柄容器」说法需要纠正 —— 我的实测结果

### wa2 的报告

> `0x10008320`（`CMObjMgr::OpenMObj`）尾部是**链表式**：
> ```asm
> push 0Ch ; call sub_100013F0    ; 节点 12 字节
> mov [eax],esi    ; +0x00 = 前驱
> mov [eax+4],ebx  ; +0x04 = 后继
> add eax,8 ; call sub_100043A0   ; +0x08 = 句柄值
> mov eax,[edi+8] ; inc eax ; mov [edi+8],eax   ; 容器 +0x08 = 计数
> ```
> → **同一 DLL 内并存两套句柄容器（链表式 vs 数组式）**

### 我实测的结果：**部分成立，但「链表式」的结论过度了**

**1. 四类对象大小 —— wa2 正确 ✅**

```
cmp eax, 4              ; switch 5 cases
case 0: push 1ECh       ; 492
case 1: push 0ECh       ; 236
case 2: push 158h       ; 344
```

**2. `sub_100043A0` 不是「链表插入」—— 是单指针拷贝**

```asm
sub_100043A0 proc near
arg_0 = dword ptr 4
arg_4 = dword ptr 8
    mov  eax, [esp+arg_0]
    test eax, eax
    jz   short locret_100043B0
    mov  ecx, [esp+arg_4]
    mov  edx, [ecx]
    mov  [eax], edx        ; ★ 只有一句：*arg0 = *arg1
locret_100043B0:
    retn
```

**这是 8 字节的取值辅助函数，不是 `prev/next` 双链插入。**

**3. `push 0Ch` 的调用点需要单独核实**

`0x1EC`/`0xEC`/`0x158` 是对象分配大小（`sub_100013F0` = operator new），
**`push 0Ch` 如果存在，那是另一个分配（12 字节节点），不是对象本身。**

### 结论

**「同一 DLL 内并存两套句柄容器」这个结论目前证据不足。**

**已确认的**：
- 四类对象大小 492 / 236 / 344 字节 ✅
- `sub_100043A0` 是 `*arg0 = *arg1` 的单指针拷贝 ✅
- `CMObjMgr::OpenMObj` 是 switch 5 路分派 ✅

**未确认的**：
- 是否存在 12 字节链表节点（`push 0Ch` 的调用点未逐条核实）
- 「容器 +0x08 = 计数」是否需要 `inc`

**→ 保持 B81 原结论（Iks3DGrp 是打包 u32 句柄，`CSparseArray +0x14` keys），
暂不加入「链表式容器」这一条。**

**待查**：`push 0Ch` 在 `OpenMObj` 里的确切位置和用途。

### ★ 这个案例的价值

**wa2 的取证流程是对的（读汇编、找特征），但结论下得太快：**
- 「`mov [eax],esi` / `mov [eax+4],ebx`」看起来像 prev/next，**但可能是两个不同字段**
- 「`call sub_100043A0`」被理解成「句柄登记」，**实际是取值拷贝**

**→ 汇编里的 `mov [reg],x` 不能凭直觉当结构体字段，必须看完整函数才知道语义。**

**这也是 B105 教训的延伸：不要用「特征片段」推断「整体结构」。**

---

## 补充记录 B114：★★ wa6 的判据 A 完整实现（vftable 两种形态）

### 形态 1（首选，直接带类名）：`proc near` 行尾的 DATA XREF

```python
RE_VFT_PROC = re.compile(
    r'^(?P<func>\\S+)\\s+proc\\s+near\\s*'
    r';[^\\n]*?DATA\\s+XREF:\\s*\\.rdata:\\s*const\\s+'
    r'(?P<cls>[A-Za-z_][\\w]*(?:::[A-Za-z_][\\w]*)*)::`vftable\\'',
    re.M)
```

**实测在 `IksBase.dll.asm` 上命中 7 条，与目标 7 个样本完全一致，0 漏 0 误。**

### 形态 2（补充）：构造函数里的 `??_7<Class>@@6B@`

```python
RE_VFT_SYM = re.compile(r'\\?\\?_7(?P<m>[A-Za-z0-9_@?$]+?)@@6B@')
RE_VFT_CMT = re.compile(r';\\s*const\\s+(?P<cls>[\\w:]+)::`vftable\\'')
```

**实测枚举出 8 个 distinct 类名**：
`CIdxRead`/`CMem`/`CIpfRead`（业务）
+ `type_info`/`logic_error@std`/`exception`/`length_error@std`/`out_of_range@std`（库）

### ⚠️ `@std` 后缀必须剥离

`??_7logic_error@std@@6B@` 表示 `std::logic_error`，
正则取出的 `mangled` 是 `logic_error@std`，
**必须用 `@std` 拆出命名空间，否则白名单匹配不上。**

```python
STD_CLASSES = {"exception","logic_error","length_error","out_of_range",
               "runtime_error","range_error","overflow_error","underflow_error",
               "invalid_argument","domain_error","bad_alloc","bad_cast","bad_typeid",
               "type_info","bad_exception","ios_base","basic_string","locale"}
```

**跑过 15 个样本，判定全部正确。**

### ★★ 优先级关系（wa6 明确，我采纳）

```
① 有 vftable 类名 → 直接判，【终局】
② 无类名 → 形态判据只给「可能是编译器生成」，【不能定归属】
③ 再看调用者 asm 注释 / 导出表 / 修饰名
④ 都没有 → unknown，标 medium
```

**为什么判据 A 必须优先的明确证据**：
6 个「标量删除析构器」形态完全相同的函数，**3 个业务 3 个库**。
**形态判断的信息量为零，只有 vftable 类名能区分。**

**★ wa6 的建议（我采纳）**：那 3 个「业务」的也是**编译器生成的**，
建议 `build.py` 用第三态 `generated="compiler"`，别当人写的业务代码。

### ⚠️ 判据 A 的两个陷阱

**陷阱 1**：`dd offset sub_6201635D ; ?what@runtime_error@@UBEPBDXZ ; doubtful name`
**注释里出现 `doubtful name` 时，该名字不可用作归属依据。**

**陷阱 2**：函数体可能被 IDA 折叠，`proc near` 块根本不存在。
```python
RE_COLLAPSED = re.compile(r';\\s*\\[(?P<size>[0-9A-F]{8})\\s+BYTES:\\s+COLLAPSED FUNCTION\\s+(?P<name>\\S+)\\]')
```
**★ 这条还额外有好处**：它找到一批 IDA 已命名的折叠函数，
名字里直接带 `std::string::_Tidy(bool)` / `CMem::~CMem(void)`，
**不读函数体也能判断归属。**

### `0x6201635D` 的确切原因（wa6 查明）

```asm
sub_620162F9    endp
; [0000000D BYTES: COLLAPSED FUNCTION sub_6201635D]
```

**它有 13 字节（`0x6201635D..0x6201636A`），但 asm 里只有一行占位注释。**

**而 `?what@runtime_error@@UBEPBDXZ` 只出现在 vtable 的 `dd offset` 数据行注释里，
且 IDA 自己标了 `doubtful name`。**

**wa6 的判断**：从它出现在 `std::_Xlen`、`std::_Xran`、`sub_620164B3`、
`sub_6201659B` 四处 vtable 末尾来看，**应该是 `logic_error::what`
而不是 `runtime_error::what`**。

**→ 维持 `medium`。要在 IDA 里 `undefine` 后重建函数再重新导出 asm 才能提升。**

---

## 补充记录 B115：★★ `CMMTimer` 类完整解出（wa6）

### 类布局（从 `0x6200D5B0` 构造函数 29 B 一次确定）

| 偏移 | 类型 | 含义 |
|---|---|---|
| `+0x00` | vtable | `off_6202632C` |
| `+0x08` | double | 当前秒 / 上次采样 |
| `+0x0C` | double | 空 |
| `+0x10` | double | 累积秒数 |
| `+0x14` | double | 空 |
| `+0x18` | double | **起始秒（非零 = 已停止）** |
| `+0x1C` | double | 空 |
| `+0x44` | void* | 内部对象（虚调用源） |
| `+0x50` | byte | 位标志（bit0 = 已启动） |

**★ 清零顺序是 `+8,+0x10,+0x18` 然后 `+0xC,+0x14,+0x1C`，跳着清说明
这是一整个结构体的两组 vec 初始化，并非 6 个独立变量。**

### 计时器七函数语义闭环

- `Reset`：`+8 = +0x18 = now`
- `GetDelta`：查 `+0x18` 门闸（非零返回 0.0），`d = now - (+8)`，更新 `+8`
- `Accumulate`：`+0x10 += now - (+0x18)`，`+0x18 = 0`
- `GetElapsed` / `IsRunning` / `StartThread` / `Wait`

**★ wa6 的建议：dump `.rdata:0x6202632C`–`0x62026350` 这 36 字节**
—— 只有 5 个函数指针 + 常量，一次就能拿到完整 vtable，比逐个反推快得多。

### `std::string::_Allocate`（`0x62009060`）

**`n | 0x1F`（向上取整到 32 倍数减 1）+ `n+2` 分配。**
**`+2` 是因为 `alloc[0]` 是引用计数槽，数据从 `alloc[1]` 开始**
—— MSVC6 `std::string` 的带头部字节布局。

### `0x620034D0` —— 三路证据零推理的典范

**修饰名**给出类/方法/访问级（`IAE` = protected），
**函数体**给出 `CIpfRead+0x04 = 最后错误码`，
**`DATA XREF off_62029918`** 说明它进了错误回调表。

---

## 补充记录 B116：★★ wa6 的自我更正（数量结论必须脚本产出）

> **有一处自我更正要说明**：我在小结里先写了「5 库 6 业务」，
> 后来又改成「6/5」，两次都数错（凭记忆数的）。
> **已改为脚本对 EA 集合做运算产出：业务 8 + 库 3 = 11**，
> 并把文件内所有矛盾表述清掉了。
> **教训：数量结论必须脚本产出。**

**→ 这与 B105（wa4 撤回「调度变体」）、B107（「差 6」三方都错）是同一类：
人工计数/人工归纳不可靠。**

**应写入规范：任何「N 个 X」的陈述，必须有一个可重跑的脚本产出这个 N。**
"""

if "补充记录 B112" not in t:
    p.write_text(t.rstrip() + ADD, encoding="utf-8")
    print("已追加 B112-B116")
else:
    print("已存在")
