# ck-014cc8ea425e · IksSnd · CDS/CMusic 构造析构 + VC6 EH 运行时（污染批）(content_key=014cc8ea425e)

- 批次 ID: B131（会漂移，以 content_key 为准）
- content_key: **014cc8ea425e**
- 模块: IksSnd
- 功能域: `audio`（队列标签；**实际 32 个函数中只有 8 个是音频业务，24 个是库代码**）
- 处理函数数: 32
- 已确认: 32 / 存疑: 0
- 完成时间: 2026-12-08T11:55:00+09:00
- 执行者: wa8

---

## ★★★ 本批结论：这是**污染批**，24/32 是漏剔的库代码

我把 32 个函数逐个归类，结果：

| 类别 | 数量 | 判定依据 |
|---|---:|---|
| **CDS/CMusic 业务** | **8** | MSVC 装饰名 `@CDS@@`/`@CMusic@@`，引用 `ArgList`/`Addend`/`0x62042F90` |
| **VC6 C++ EH 运行时** | **17** | MSVC EH 运行时装饰名 + `EHExceptionRecord`/`_getptd`/`_CxxThrowException` |
| **STL 异常类 vtable 桩** | **5** | `_TI2/3_AV*_std__` ThrowInfo + `logic_error`/`length_error`/`out_of_range` vftable |
| **导入 thunk** | 2 | `?InstallIPFProc@@YAHXZ` / `?UnInstallIPFProc@@YAXXZ` 的 6 B 跳板 |

→ **本批不是纯业务。** 8 个业务函数已全部建档；24 个库代码已列出 EA 供主程剔除。

---

## A. 业务函数（8 个）

### `0x62041010` — `CDS::operator=`
- **大小**: 15 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:1-9`）
- **摘要**: 赋值运算符，只拷 `CDS+4`（错误码字段）：`this[1] = *(a2+4)`。**注意：不拷贝 `CDS+0`（wave 句柄）**——`CDS` 的句柄由构造/析构独占管理，赋值只传错误码。
- **置信度**: high

### `0x62043980` — `CDS::CDS`（默认构造）
- **大小**: 197 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:13-43`，与 content_key `014cc8ea425e` 之外的 `0x62043980` 同一函数，`asm` 已核）
- **摘要**: 完整的两级惰性初始化：
  ```c
  this[1] = 0;                        // 清错误码
  v2 = sub_620460E0(1);               // ★ 分配 1 字节"哨兵"赋给 this[0]
  if (v2) {
      if (!InterlockedIncrement(&Addend)) {      // Addend 初值 -1 → 变 0 表示"首个实例"
          InterlockedIncrement(&Addend);         // 再 +1 → 1
          v3 = sub_620460E0(0x60);               // 分配设备对象
          ArgList = v3 ? sub_62042F90(v3) : 0;   // 构造设备对象（见 ck-6f3a85ef58f1）
      }
      this[0] = v2;
  } else this[0] = 0;
  ```
- **★ 关键设计**：`CDS` 实例本身 **只占 8 字节**（`this[0]`=1 B 的"已构造标记"指针、`this[1]`=错误码）。**真正的 DirectSound 设备是全局单例 `ArgList`（0x60 B），由 `Addend` 引用计数惰性创建。**
  → 多个 `CDS`/`CMusic` 对象**共享同一个 DS8 设备**。移植时 Rust 侧应用 `Arc<AudioDevice>` 而非每个对象一份。
- **置信度**: high

### `0x62043A50` — `CDS::CDS`（拷贝构造）
- **大小**: 204 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:48-77`）
- **摘要**: 与默认构造**逐行相同**，唯一差别是先 `this[1] = *(a2+1)`（拷错误码）再走同一套惰性设备创建。
- **★ 注意**：拷贝构造**不会**增加 `Addend`，只在"首个实例"时 `InterlockedIncrement` 两次。所以拷贝出来的 `CDS` 与原对象**共享同一设备且不额外计数**——这是原版的（有意的）设计，析构时 `~CDS` 会 `InterlockedDecrement`，因此**拷贝构造 + 析构不对称**，可能过早释放设备。**移植时不要照抄这个 bug。**
- **置信度**: high（不对称性已由 `snd3.txt:82-103` 的析构反向确认）

### `0x62043B20` — `CDS::~CDS`
- **大小**: 80 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:82-103`）
- **摘要**:
  ```c
  v1 = this[0];
  if (v1) {
      if (!InterlockedDecrement(&Addend)) {      // 减到 0 → 最后一个
          InterlockedDecrement(&Addend);          // 再减 → -1（复位）
          if (ArgList) { sub_62043110(ArgList); sub_62046130(ArgList); }  // 析构+释放设备
          ArgList = 0;
      }
      sub_62046130(v1);                           // 释放那 1 字节哨兵
  }
  ```
- **置信度**: high

### `0x62046500` — `CMusic::CMusic`（默认构造）
- **大小**: 12 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:107-112`）
- **摘要**: `CDS::CDS(this); return this;` —— 纯转发。

### `0x62046570` — `CMusic::CMusic`（拷贝构造）
- **大小**: 19 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:116-121`）
- **摘要**: `CDS::CDS(this, a2); return this;`

### `0x62046590` — `CMusic::operator=`
- **大小**: 15 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:125-133`）
- **摘要**: 与 `CDS::operator=` 字节级相同。

### `0x620465A0` — `CMusic::~CMusic`
- **大小**: 5 B ｜ **证据**: `[ASM-VERIFIED]`（`snd3.txt:137-142`，`// attributes: thunk`）
- **摘要**: `CDS::~CDS(this);` —— **纯跳板**。队列说「已剔除 0 个 thunk」，说明判定 thunk 的条件没覆盖到「写在同一段但带 attributes: thunk 注释」这种形态。

---

## B. 漏剔库代码（24 个，请主程剔除）

### B1. VC6 C++ 异常处理运行时（17 个）— 全部是 MSVC `xxdll` EH 运行库

| EA | 大小 | 符号 | 身份 |
|---|---:|---|---|
| `0x62046CEA` | 37 B | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX@Z` | EH 过滤回调，转 `__InternalCxxFrameHandler` |
| `0x62046DC5` | 117 B | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...` | EH 翻译器，调 `_UnwindNestedFrames` |
| `0x62047FB0` | 435 B | `?FindHandler@@YAXPAUEHExceptionRecord@@...` | ★ EH 处理器查找核心（try/catch 块匹配） |
| `0x62048163` | 170 B | `?FindHandlerForForeignException@@...` | 外部异常处理 |
| `0x6204820D` | 93 B | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@...` | catch 类型匹配 |
| `0x6204831E` | 123 B | `?CatchIt@@YAXPAUEHExceptionRecord@@...` | 进入 catch 块 |
| `0x62048399` | 283 B | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@...` | 调用 catch 体 |
| `0x620484B4` | 42 B | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | rethrow 过滤器 |
| `0x620484DE` | 452 B | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@...` | 构造 catch 对象（含 `AdjustPointer` 调用） |
| `0x62048709` | 35 B | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | 多重继承指针修正 |
| `0x62048914` | 97 B | `?terminate@@YAXXZ` | C++ `terminate()` |
| `0x62048975` | 24 B | `?unexpected@@YAXXZ` | C++ `unexpected()` |
| `0x620467D1` | 29 B | `sub_620467D1`（`__noreturn`） | **`std::logic_error` 构造后 `_CxxThrowException`**（`_TI2_AVlogic_error_std__`） |
| `0x620468E1` | 29 B | `sub_620468E1` | **`std::length_error` throw**（`_TI3_AVlength_error_std__`） |
| `0x620469C9` | 29 B | `sub_620469C9` | **`std::out_of_range` throw**（`_TI3_AVout_of_range_std__`） |
| `0x62047969` | 28 B | `sub_62047969` | EH 类 scalar deleting destructor |
| `0x62047A77` | 28 B | `??_Gtype_info@@UAEPAXI@Z` | `type_info` scalar deleting destructor |

**铁证**（`IksSnd.dll.asm` 行号）：
- `11085` `push offset __TI2?AVlogic_error@std@@` + `11086` `call __CxxThrowException@8`
- `11156` `mov [esi], offset ??_7logic_error@std@@6B@`（vftable 安装）
- `11227` `mov [esi], offset ??_7length_error@std@@6B@`
- `11293` `mov [esi], offset ??_7out_of_range@std@@6B@`
- `11344` `_CallSETranslator(EHExceptionRecord *, ...)` COLLAPSED FUNCTION
- `11345` `TranslatorGuardHandler(...)` COLLAPSED FUNCTION

**为什么漏剔**：这些函数有 MSVC 装饰名，但**规则 0 只排除「业务类名」**。`exception`/`logic_error`/`length_error`/`out_of_range`/`type_info`/`CatchGuardHandler`/`TranslatorGuardHandler`/`FindHandler`/`TypeMatch`/`CatchIt`/`CallCatchBlock`/`ExFilterRethrow`/`BuildCatchObject`/`AdjustPointer`/`terminate`/`unexpected` 全是 **VC6 C++ 运行库符号**，应整体判 library。

### B2. STL 异常类 vtable 桩（5 个）

| EA | 大小 | 符号 | 身份 |
|---|---:|---|---|
| `0x620467C4` | 13 B | `sub_620467C4`（IDA 注释 `// ?what@runtime_error@@UBEPBDXZ // doubtful name`） | `std::runtime_error::what()` —— 取 `this[4]`，空则返回 `dword_62053214`（空串） |
| `0x620467D1` | 29 B | 见 B1 | `logic_error` throw |
| `0x6204682B` | 28 B | `sub_6204682B` | `logic_error` scalar deleting dtor（`unknown_libname_2` + 可选 free） |
| `0x620468FE` | 28 B | `sub_620468FE` | `length_error` scalar deleting dtor（`unknown_libname_3`） |
| `0x620469E6` | 28 B | `sub_620469E6` | `out_of_range` scalar deleting dtor（`unknown_libname_4`） |
| `0x62047A41` | 13 B | `?what@exception@@UBEPBDXZ` | `std::exception::what()` —— `this[1]`，空则返回 `"Unknown exception"` |

（`0x620467C4` 与 `0x62047A41` 都是 `what()`，前者是 `runtime_error` 的重载。）

**铁证**：`0x620467C4/0x620468E1/0x620468FE/0x620467D1/0x6204682B/0x620469C9/0x620469E6` 在 master.json 里 `subsystem` 字段被标成 `vt_620554F8` / `vt_62055518` / `vt_6205552C` / `vt_62055594` / `vt_620555B4` —— **这些是 STL 异常类的 vftable 地址**，直接证明它们处于 STL 异常类虚表槽位。

### B3. 导入 thunk（2 个）

| EA | 大小 | 符号 |
|---|---:|---|
| `0x620466DC` | 6 B | `?InstallIPFProc@@YAHXZ` → `__imp_?InstallIPFProc@@YAHXZ`（IksBase 导入） |
| `0x620466EE` | 6 B | `?UnInstallIPFProc@@YAXXZ` → `__imp_...` |

---

## 批次小结

- **已确认 32 / 存疑 0**
- **本批是纯业务吗**：**不是。8 业务 / 24 库代码（漏剔率 75%）。**
- **需剔除 EA 清单（24 个）**：
  ```
  EH 运行时(17): 0x62046CEA 0x62046DC5 0x620467D1 0x620468E1 0x620469C9
                 0x62047969 0x62047A77 0x62047FB0 0x62048163 0x6204820D
                 0x6204831E 0x62048399 0x620484B4 0x620484DE 0x62048709
                 0x62048914 0x62048975
  STL 异常桩(5): 0x620467C4 0x6204682B 0x620468FE 0x620469E6 0x62047A41
  导入 thunk(2): 0x620466DC 0x620466EE
  ```
- **★ 根因：上轮的修复引入了反向误差。**
  你加的否决条件「被业务函数调用 → 不是 CRT」方向对，但**过宽**：`terminate()`/`unexpected()` 被 `FindHandler` 调用，`FindHandler` 被 `CatchGuardHandler` 调用，而 `CatchGuardHandler` 被无数业务 try/catch 引用 —— 整条 EH 调用链因此全部"被业务调用"而逃过判定。
  **建议修法**（顺序很重要，在前一轮规则之前生效）：
  1. **新增规则 E（最高优先）：命中 VC6 C++ EH / STL 异常运行时符号表 → 判 library。**
     符号表：`CatchGuardHandler`、`TranslatorGuardHandler`、`CallSETranslator`、`FindHandler`、`FindHandlerForForeignException`、`TypeMatch`、`CatchIt`、`CallCatchBlock`、`CallCatchBlock2`、`ExFilterRethrow`、`BuildCatchObject`、`AdjustPointer`、`terminate`、`unexpected`、`InternalCxxFrameHandler`、`UnwindNestedFrames`、`ValidateRead/Write/Execute`、`_getptd`、`_JumpToContinuation`、`_abnormal_termination`、`_GetRangeOfTrysToCheck`、以及类名 `exception`/`logic_error`/`runtime_error`/`length_error`/`out_of_range`/`type_info`/`bad_alloc`/`bad_cast`/`bad_typeid`/`invalid_argument`/`range_error`/`overflow_error`/`underflow_error`。
     这条**必须排在「被业务调用」否决之前**，因为 EH 运行时天然被所有业务调用。
  2. `subsystem` 以 `vt_6205xxxx` 开头（STL 异常 vftable）→ 直接判 library。
  3. `attributes: thunk` 且 `size <= 6` → 判 thunk（`0x620466DC/0x620466EE` 被漏了）。
- **关键线索**：
  - **`CDS` 只有 8 字节**，设备是全局单例 `ArgList`（0x60 B）+ `Addend` 引用计数；`CDS`/`CMusic` 全部共享同一 DS8 设备。
  - **`CDS` 拷贝构造不加引用计数、析构却减** → 原版潜在过早释放 bug，**移植勿照抄**。
  - `CDS::operator=` 只拷错误码，不碰句柄。
- **需要主程跟进**：
  1. 按上述规则 E 重跑，能同时救回 IksApp 的 12 个同源函数（见同批 `f01cb20dce4a` 报告）。
  2. 修完 `IksSnd` 业务量应为 **196 − 24 ≈ 172**（还需扣除 STL 的 `_Xran`/`_Xlen`/`_Eos` 等，见 ck-331f8f8210bb 报告）。
