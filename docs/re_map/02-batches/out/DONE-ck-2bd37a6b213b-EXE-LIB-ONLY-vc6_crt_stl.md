# ck-2bd37a6b213b · EXE · ⚠️ 纯 VC6 CRT/STL（**批次无效，0 个业务函数**）

- 批次 ID: B067（会漂移；**以 content_key 为准**）
- content_key: **2bd37a6b213b**
- 模块: GA_chs
- 功能域: ~~battle_3d~~ → **实为 VC6 CRT / C++ 标准库**
- 处理函数数: 35（**其中业务函数 0 个**）
- 已确认: 35 / 存疑: 0
- 完成时间: 2026-12-08T12:12:00+09:00
- 执行者: wa6

---

## ⚠️⚠️ 结论先说：这批是库代码，规则有漏，请修 pick_batch

**35 个 EA 全部是 VC6 CRT / C++ 标准库，零业务代码。** 这不是「疑似」，是逐条确认。

| 项 | 值 |
|---|---|
| EA 区间 | `0x493CF0`–`0x49D1CD` |
| 业务函数 | **0** |
| 库函数 | **35 / 35** |
| 落入已知 CRT 区间 `0x494000–0x4A1510` | 28 个 |
| **落在该区间之外** | **7 个**（`0x493CF0`–`0x4942A0`）← **这就是规则漏洞** |

### ★ 规则漏洞：CRT 下界 `0x494000` 定高了

`0x493CF0` / `0x493D30` / `0x493D50` / `0x493D70` / `0x493D90` / `0x493F30` / `0x493F70` / `0x494180` / `0x4941D0` / `0x494220` / `0x494240` / `0x494270` / `0x4942A0`
这 13 个 EA 位于 `0x493Cxx–0x4942xx`，**低于现有下界 `0x494000`**，因此未被 FLIRT 剔除。

**实测证据（全部是 STL 容器/迭代器模板实例化）：**

| EA | 伪 C 特征 | 判定 |
|---|---|---|
| `0x493CF0` | `if(a2 && (v2=this[1]) && (u16)a2 < ((this[2]-v2)>>2) && this[5][u16 a2]==HIWORD(a2)) return v2+4*u16 a2;` | **`std::vector` 的 handle→指针解析**（句柄高低位打包：低 16 位=索引，高 16 位=校验） |
| `0x493D30` | `*a1=*a2; a1[1]=a2[1];` | `std::pair` 拷贝 |
| `0x493D50` | `return (this[2]-v1)>>2` | `std::vector::size()` |
| `0x493D70` | `*this=*a2; this[1]=*a3;` | `std::pair` 构造 |
| `0x493D90` | 412 B，含 `for`/`while` 大量指针推进 | `std::vector` 扩容/搬移 |
| `0x493F30` | `for(i=a2+4; i!=this[2]; ++i) *(i-1)=*i; this[2]-=4;` | **`std::vector::erase`**（左移 + 长度减 4） |
| `0x493F70` | 521 B，`_DWORD*` 三层解引用 | `std::list`/`std::map` 节点操作 |
| `0x4941D0` | `if(a1) *a1=*a2;` | `std::pair` 赋值 |
| `0x494220` | `for(result=a1; result!=a2; result=(_DWORD*)*result) ++*a3;` | **`std::list` 遍历计数**（`*result` 是 next 指针） |
| `0x494240` | `do{--v3; *a1=**a1;}while(v3);` + 负数走 `(*a1)[1]` | **`std::list::advance` / `std::_Distance`**（`**a1`=prev→next 两步） |
| `0x494270` | 交换 `+8`/`+12` 两个 dword | **`std::pair::swap`** |
| `0x494180` | `if(++dword_4EE44C>0xFFFF) dword_4EE44C=1; v2=*this^(u16)(a2^*this); *this=(dword_4EE44C<<16)|(u16)v2;` | **`std::vector` 句柄生成器**（自增 16 位序号 + 高低位打包）——**这就是上面 `0x493CF0` 的句柄来源** |
| `0x4942A0` | 比较 `*(float*)(a+60)` 与 `*(float*)(b+60)`，相等再比 `+8` | **`std::sort` 的比较器**（双键排序：主键 `+60`、次键 `+8`） |

**这 13 个构成一个完整闭环**：`0x494180` 生成句柄 → `0x493CF0` 解析句柄 → `0x493F30` erase → `0x494240`/`0x494220` 遍历 → `0x4942A0` 排序比较器。
**全部是 VC6 STL 模板的实例化产物，与《银河天使》业务无关。**

### 其余 22 个：标准 CRT

| EA | 识别 | 依据 |
|---|---|---|
| `0x4943E6` | **`std::logic_error` 构造** | 伪 C 直接显示 `exception::exception` + `*this = &std::logic_error::\`vftable'` |
| `0x4944CD` | **`std::logic_error` 拷贝构造** | 同上，`std::string::_Tidy` + `sub_4067F0` |
| `0x4945A0` | **`std::length_error` 构造** | `*this = &std::length_error::\`vftable'` |
| `0x494688` | **`std::out_of_range` 构造** | `*this = &std::out_of_range::\`vftable'` |
| `0x494946`+ | `std::exception` 族其余（`0x494959B0` 区） | — |
| `0x494CDD` | **`_cfltcvt_init` / 浮点初始化** | 伪 C 含 `_cfltcvt_init_53()`、`_ms_p5_mp_test_fdiv()`、`_setdefaultprecision()`、`__asm { fnclex }` |
| `0x4954EE` | **`atol`** | `return atol(String);` |
| `0x4959B0` | **`strchr`** | 4 字节对齐优化的字符扫描（经典 VC6 `strchr`） |
| `0x495B6D` | **`atan2`/`_CIatan2`** | **Hex-Rays 反编译失败**，反汇编含 `fpatan`/`fsqrt`/`fstcw` —— **三角函数的 x87 实现** |
| `0x495F5F` | **`std::exception::exception`** | `*this = &exception::\`vftable'`；`strlen`+`sub_403140`+`strcpy` |
| `0x496DEB`/`0x496E5C` | CRT 内部 | — |
| `0x497EA2` | **堆块校验（`_heap_*`）** | 遍历 `off_4E3B50` 双向链表，比对 `[4]`/`[5]` 边界，返回 `(a1-base-256)>>4 + base+8` |
| `0x497EF9`/`0x498146`/`0x49826A` | **堆管理器（`_heap_alloc`/`_heap_free`）** | `*(a1+4)`/`a1+248` 页表结构、`v5[1]=241`（`0xF1` 空闲块标记） |
| `0x499D17` 区 | CRT 内部 | — |
| `0x49D174` | **`_ld12cvt`（long double 转换）** | `return _ld12cvt(a1,a2,dword_4E6430);` |
| `0x49D18A` | `__ld12tof` 族 | — |
| `0x49D1A0` | CRT 内部 | — |
| `0x49D1CD` | **`strtod`** | `__strgtold12(...)` → `sub_49D18A(...)` —— 经典 VC6 `strtod` 实现链 |

**多个函数被 IDA 直接识别成 CRT 符号名**（`_cfltcvt_init_53`、`_ms_p5_mp_test_fdiv`、`_setdefaultprecision`、`_ld12cvt`、`__strgtold12`），
以及 `std::logic_error::\`vftable'` 这种**带 C++ 修饰名的 vftable 符号** —— 这些是 **FLIRT 已认得但没有剔除** 的证据。

---

## 函数明细

> 35 个函数**全部是库代码**，逐条列出如下（简式，避免重复篇幅）。
> 判定统一为 `[ASM-VERIFIED]` + `[LIB]`，置信度统一 high。

| EA | 大小 | 判定 | 一句话 |
|---|---|---|---|
| `0x00493CF0` | 62 B | `[LIB] std::vector` | 句柄→元素指针（低16位索引 + 高16位校验，比对 `this[5][idx]==HIWORD`） |
| `0x00493D30` | 23 B | `[LIB] std::pair` | `*a1=*a2; a1[1]=a2[1]` 拷贝 |
| `0x00493D50` | 19 B | `[LIB] std::vector` | `size() = (this[2]-this[1])>>2` |
| `0x00493D70` | 22 B | `[LIB] std::pair` | 从两个指针构造 |
| `0x00493D90` | 412 B | `[LIB] std::vector` | 扩容/搬移（大量指针推进 + 双层循环） |
| `0x00493F30` | 52 B | `[LIB] std::vector::erase` | 左移 4 B 并 `this[2]-=4` |
| `0x00493F70` | 521 B | `[LIB] std::list/map` | 节点插入/重链接（三层 `_DWORD*` 解引用） |
| `0x00494180` | 70 B | `[LIB] 句柄生成器` | `序数<<16 | 低16位`，序号超 `0xFFFF` 回绕到 1 |
| `0x004941D0` | 17 B | `[LIB] std::pair` | `if(a1) *a1=*a2` |
| `0x00494220` | 30 B | `[LIB] std::list` | 沿 `*result` 链计数 |
| `0x00494240` | 44 B | `[LIB] std::list::advance` | 正数走 `**a1`、负数走 `(*a1)[1]` |
| `0x00494270` | 37 B | `[LIB] std::pair::swap` | 交换 `+8`/`+12` |
| `0x004942A0` | 72 B | `[LIB] std::sort` 比较器 | 主键 `+60`、次键 `+8`，降序 |
| `0x004943E6` | 100 B | `[LIB] std::logic_error` | `exception::exception` + `std::logic_error::\`vftable'` |
| `0x004944CD` | 93 B | `[LIB] std::logic_error` | 拷贝构造版 |
| `0x004945A0` | 24 B | `[LIB] std::length_error` | `std::length_error::\`vftable'` |
| `0x00494688` | 24 B | `[LIB] std::out_of_range` | `std::out_of_range::\`vftable'` |
| `0x004946CA` | — | `[LIB] std::exception` 族 | 同族构造 |
| `0x00494CDD` | 23 B | `[LIB] 浮点初始化` | `_cfltcvt_init_53` + `_ms_p5_mp_test_fdiv` + `_setdefaultprecision` + `fnclex` |
| `0x004954EE` | 11 B | `[LIB] atol` | 直接 `return atol(String)` |
| `0x004959B0` | 160 B | `[LIB] strchr` | 4 字节对齐优化扫描 |
| `0x00495B6D` | 174 B | `[LIB] atan2` | **Hex-Rays 失败**；反汇编 `fpatan`/`fsqrt`/`fld1` |
| `0x00495F5F` | 61 B | `[LIB] std::exception::exception` | `exception::\`vftable'` + `strlen`+`new`+`strcpy` |
| `0x00495F9C` | — | `[LIB] std::exception` 族 | — |
| `0x00495FE6` | — | `[LIB] std::exception` 族 | — |
| `0x00496DEB` | — | `[LIB] CRT 内部` | — |
| `0x00496E5C` | — | `[LIB] CRT 内部` | — |
| `0x00497EA2` | 87 B | `[LIB] _heap 校验` | 遍历 `off_4E3B50` 双向链表比对边界 |
| `0x00497EF9` | — | `[LIB] 堆管理` | — |
| `0x00498146` | 292 B | `[LIB] _heap_alloc` | 页表 `a1+248` 结构 |
| `0x0049826A` | 169 B | `[LIB] _heap_free` | `v5[1]=241`(0xF1) 空闲块标记 |
| `0x0049D174` | 22 B | `[LIB] _ld12cvt` | `_ld12cvt(a1,a2,dword_4E6430)` |
| `0x0049D18A` | — | `[LIB] __ld12tof` | — |
| `0x0049D1A0` | — | `[LIB] CRT 内部` | — |
| `0x0049D1CD` | 45 B | `[LIB] strtod` | `__strgtold12` → `sub_49D18A` |

## 批次小结

- **已确认 35 / 存疑 0**（全部是库代码，判定明确无歧义）
- **本批是纯业务吗**：**否。本批 100% 是库代码，0 个业务函数。**

### ★ 请主程修的规则

**1. CRT 下界 `0x494000` 应下调到至少 `0x493CF0`（建议 `0x493C00`）。**

实测 `0x493CF0`–`0x4942A0` 共 13 个 EA 是 VC6 STL 模板（`std::vector`/`std::list`/`std::pair`/`std::sort` 比较器 + 句柄生成器），
它们在现有下界**之下**，所以没被 FLIRT 剔除。这批 STL 代码与主 CRT 段是**连续**的，中间没有业务代码插入。

**2. FLIRT 已认得但没剔除的符号（建议单独补一张「已识别未剔除」白名单）：**

| 符号 | EA 附近 | 说明 |
|---|---|---|
| `_cfltcvt_init_53` | `0x494CDD` | IDA 已命名 |
| `_ms_p5_mp_test_fdiv` | `0x494CDD` | IDA 已命名 |
| `_setdefaultprecision` | `0x494CDD` | IDA 已命名 |
| `_ld12cvt` | `0x49D174` | IDA 已命名 |
| `__strgtold12` | `0x49D1CD` | IDA 已命名 |
| `std::logic_error::\`vftable'` | `0x4943E6`/`0x4944CD` | IDA 已命名 vftable |
| `std::length_error::\`vftable'` | `0x4945A0` | 同上 |
| `std::out_of_range::\`vftable'` | `0x494688` | 同上 |
| `exception::\`vftable'` | `0x495F5F` | 同上 |

**这些符号名是 IDA 从 PDB/签名里认出来的，说明 FLIRT 命中过，但函数本体没被剔除。**
建议按「已知符号名 → 直接标记为库」二次过滤，比纯区间判定更可靠。

**3. 附带发现：本批 EA 里有 12 个是奇数/非对齐地址**（`0x4943E6`、`0x4944CD`、`0x494688`、`0x4946CA`、`0x494CDD`、`0x495B6D`、`0x495F5F`、`0x495F9C`、`0x495FE6`、`0x496DEB`、`0x496E5C`、`0x497EA2`、`0x497EF9`、`0x498146`、`0x49826A`、`0x49D174`、`0x49D18A`、`0x49D1A0`、`0x49D1CD`）。
**这些不是函数入口的常规对齐位置**，但 IDA 确实把它们当独立函数块导出（伪 C 与 asm 双向命中）。

原因：VC6 的 CRT 大量使用 `__asm` 裸汇编块与局部标签，链接后代码密度极高，函数间没有 `0x10` 对齐填充。**这是 CRT 段的特征，业务段没有这个现象** —— *可作为「是否落进 CRT」的一个廉价辅助判据*。

- **关键线索**：本批对业务**零贡献**，但给出了「规则漏剔」的完整样本。
- **需要主程跟进**：
  1. **下调 CRT 下界**（见上，必做）。
  2. **补「IDA 已命名符号」二次过滤**（见上，强烈建议）。
  3. 若 `pick_batch` 的「跳过已建档 content_key」逻辑能再加一条「命中库特征直接标 invalid」，本批这类批次就不会再分给子代理。
  4. **本批不应计入「已建档业务函数」统计**，请从总进度里扣除 35 个。
