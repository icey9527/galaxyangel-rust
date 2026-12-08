from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 结论 B30：★★★ CMMTimer 不是「一实例一定时器」—— 全局单例共享线程

### 这个结论推翻了我原先的假设

wa7 实测（`36d1fb518f88` / `733e1f2e119f` 两批，48 个函数 100% 纯业务）：

> **所有实例共享一个全局单例核心 `dword_6203066C`（84 字节）与同一条工作线程。**

| 全局 | 含义 |
|---|---|
| `dword_6203066C` | 单例核心，84 字节 |
| `dword_6202B2E0` | 全局引用计数（`InterlockedIncrement/Decrement`） |

**实例本身只有 8 字节**：`+0` 错误码、`+4` 一个 1 字节占位标记。

### ★ Rust 移植硬约束

**若做成 per-instance 线程 → 创建过多线程且行为不符。**
应实现为全局单例 + `Arc`。

**同理 `CTimeCounter::ms_dwState` 是全局位域**（`Is`/`Set`/`Reset` 操作它），
**非实例状态 —— 改一个影响全进程。**

### 生命周期链 11 个环节，已定位 10 个

`0x6200B940`（析构核心，本批通过 `CMMTimer::~CMMTimer` = `0x6200C5A0` 读出）：
```
sub_6200BC90(this)              停多媒体定时器
CloseHandle(this+0x30)          关线程句柄
SetEvent(this+0x1C)             通知工作线程退出
WaitForSingleObject             等线程结束
_Tree 清空 this+0x38 定时事件表
~CTimeCounter(this+0x44)
DeleteCriticalSection
```

`0x6200BAF0`（启动线程，181 B）：
```
GetAbsoluteTime()*1000 → [this+0x4C]
_beginthreadex(..., StartAddress, this, ...)
失败返回 0x71140101
```

**唯一缺口**：`0x6200BCC0`（线程主循环）。

### ★ 一个原版的潜在副作用

> **`CreateTimer` 会 `SetThreadAffinityMask` 把调用线程永久钉到单核且不恢复。**
> 若主线程某处建计时器会被钉住，移植需评估。

---

## 结论 B31：★★ CIdxRead 对象布局（28 字节）与混合拷贝语义

### 布局（由 `eh vector destructor iterator` 步长实证）

`sizeof(CIdxRead) = 28 (0x1C)`

| 偏移 | 含义 |
|---|---|
| `+0x00` | vftable |
| `+0x04` | `m_nLastError` |
| `+0x08` | `m_dwState`（bit0=已打开, bit1=已定位节） |
| `+0x0C` | `m_nCurSection` |
| `+0x10` | vector A（**元素 8 字节**，索引表） |
| `+0x14` | vector B（**元素 24 字节**，字符串表） |
| `+0x18` | `CMem*` 索引数据（**共享引用计数**） |

### ★ 拷贝构造是混合语义

**`CMem` 靠引用计数共享，两个 vector 深拷贝。不能用统一策略。**

Rust 侧必须是：

```rust
struct CIdxRead {
    vftable:  ...,
    err:      i32,
    state:    u32,
    section:  i32,
    vec_a:    Vec<[u8; 8]>,    // 深拷贝
    vec_b:    Vec<[u8; 24]>,   // 深拷贝
    data:     Arc<CMem>,       // 共享引用计数
}
```

### IPF FOURCC 最终确证

**`"IPF "` = `0x20465049`，尾字节是空格 `0x20` 不是点。**

`sub_620052B0` 里 `if (Buffer == 541478985)` 逐字读到（541478985 = 0x20465049）。
读 8 字节头，第二 dword 是 count，**文件表 12 字节/项**。

### ★ 索引键空间用最高位区分（很巧的设计）

| 位 | 含义 |
|---|---|
| `hash \\| 0x80000000` | 哈希键 |
| `a2 & 0x7FFFFFFF` | 下标键 |

**同一个 map 服务两种查询。** Rust 侧建议：
```rust
enum Key { Index(u32), Hash(u32) }
```

### ★ 整数解析：`strtol(...,0)` + 溢出回退 `strtoul`

索引里的整数支持 **`0x` / `0`（八进制）/ 十进制三种写法**，
且实际可达 **32 位无符号范围**。

**Rust 用 `i32::from_str` 会拒绝 `0x` 前缀和超 `i32::MAX` 的值。**

### ★ 哈希算法有两份实现

`OpenSection` 内联复制了哈希算法（`v5 = c + (v5<<8); %= 0xFFF9D7`），
与 `sub_62001E70` 是**同一算法两份实现**。

> **建议 Rust 侧统一并加断言测试，否则会出现「按 key 能查、按节名查不到」。**

### 错误码四段式编码（实测 13 个已解码）

`模块(8b) + 类(4b) + 方法(4b) + 序号(8b)`

| 十六进制 | 含义 |
|---|---|
| `0x31101601~04` | 索引表 A/B、CMem 创建、Alloc 失败 |
| `0x41110103` / `0x41110203` | IPF 打开 / 流打开失败 |
| `0x41210101` | 日志文件创建失败 |
| `0xF1100E01~03` | 未打开 / 节名空 / 节名查不到 |
| `0xF1101802/03` | 键空 / 键未命中 |
| `0xF1100901` / `0xF1100A01` | 下标越界 / 键非法 |

### 其他移植陷阱

| 陷阱 | 说明 |
|---|---|
| `GetStrFrom*` 返回内部 `CMem` 裸指针 | 生命周期绑 `CIdxRead`，**不能用 `String` 拷贝掩盖悬垂语义** |
| `CLog::Logging` 有 `while(1)` 无限重试 | 原版潜在死循环点 |
| `CLog::Open` 每次启动 `SetEndOfFile` 截断 | **日志无追加模式** |
| `InstallIPFProc` 每个 `CIdxRead` 构造都调用 | 必须幂等/引用计数 |
| `CreateTimer` 把调用线程永久钉到单核 | 见 B30 |

---

## 补充记录 B32：`+0x1F4` 是全项目统一的句柄表基址（wa5）

### 9 个函数互证的两级位域校验

```asm
mov  eax, [this + H_LO]     ;   不同函数字段不同
mov  edx, [this + H_HI]
and  eax, 0xFFF             ;   索引 12 位
and  edx, 0xFFFFF           ;   版本 20 位
shl  eax, 2                 ;   ×4 = 表项偏移
mov  esi, [this + 0x1F4]    ;  ★ 表基址，全项目一致
mov  edi, [esi + eax]
cmp  edi, edx
jne  <失效>
```

验证到的 6 处：`0x43B770`（`+0x3028`/`+0x302C`）、`0x43BEF0`（`+0x2FE8`/`+0x2FEC`）、
`0x43BA50`/`0x43BAB0`（`+0x3030`/`+0x3034`）、`0x43DCD0`（`+0x7C`/`+0x80`）、
`0x4838F0`（`+0x5C4`/`+0x5C8`）。

> **`& 0xFFF` + `& 0xFFFFF` 是全项目唯一的句柄格式，没有第二种。**
> Rust 侧应抽成泛型 `HandleTable<T>`。

### ★ `0x43B940` 扇入 34，是句柄系统的核心

- `cmp bl, 0xE` / `ja` → **槽号上限 14，共 15 槽**
- `[this + idx*8 + 0x1AC4]` → 每项 8 字节，表基址 `+0x1AC4`（15×8 = 120 B）
- 表在 `[this + 0x1F4]`

**它的结构体布局决定句柄系统，Rust 侧要优先实现。**

### ★ `0x4EC088` 的 64 字节块：混型，不能整体当 float 矩阵

| 偏移 | 值 | 解读 |
|---|---|---|
| `+0x00..+0x18` | `-0.0f`, `0`, `0xFFFFFFFF`, `0`, `0xFFFFFFFF`, `0` | **整型标志**（按 float 是 NaN） |
| `+0x1C..+0x28` | `0.0721`, `0`, `0.2125`, `0.7154` | **BT.709 亮度系数** |
| `+0x2C..+0x34` | 同上 | 同上 |
| `+0x38, +0x3C` | `0.5`, `3.0` | 混合系数 |

**`qmemcpy` 只按字节拷 —— 不能整体当 float 矩阵解。**

### ★ 负零 `-0.0f` 必须保留符号位

`0x43F540` 写 `0x4EC0E0 = 0x80000000`、`0x43F510` 写 `0x4EC0EC = 0x80000000`
**都是 `-0.0f`，不是 0。**

**Rust 侧若用 `0.0` 会丢符号位**（`1.0/-0.0 = -inf`，`atan2` 象限翻转）。

### 其他实锤

| 项 | 内容 |
|---|---|
| `0x43B520` | `D3DXMatrixMultiply` 内联展开（209 B，7 调用者）。**Rust 映射成 `Matrix4::mul`，别逐条抄浮点指令** |
| 顶点结构 | **36 字节**（`idx*36`，容器基址 `[ecx+0x30C]`） |
| `0x43D630` | `& 3` = 4 槽环形缓冲（`+0x38`），配 `+0x1CC`/`+0x1D8`/`+0x1E4`（间隔 `0xC`）→ **4 帧位置历史** |
| `0x4D46E0` | **60.0f**（帧率基，`0x43C350` 里 `fmul` → 时间以 1/60 秒为单位） |
| `0x4D4784` | **π** |
| `999999.0f` | 第三次出现（`0x4327E0`），无限时长哨兵 |
"""

if "结论 B30" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B30-B32")
else:
    print("已存在")
