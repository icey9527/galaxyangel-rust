# ck-08164ec94366 · IksSnd · `std::exception::operator=`（纯库，单函数批）(content_key=08164ec94366)

- 批次 ID: B130（会漂移，以 content_key 为准）
- content_key: **08164ec94366**
- 模块: IksSnd
- 功能域: `anim`（队列标签 **完全错误**，与动画毫无关系）
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T12:05:00+09:00
- 执行者: wa8

---

## 函数明细

### `0x62047A0C` — `std::exception::operator=(const exception&)`
- **大小**: 31 B（`62047A0C..62047A2B`）
- **摘要**: `std::exception` 的赋值运算符（MSVC 装饰名 `??4exception@@QAEAAV0@ABV0@@Z`）：
  ```c
  if (this != a2) {
      sub_62047A2B(this);        // 先析构自身持有的 message 缓冲
      exception::exception(this, a2);   // 再拷贝构造
  }
  return this;
  ```
- **证据**: `[PSEUDO-ONLY]`（`reverse/ida_pseudo/IksSnd.c`）。
  **汇编侧无独立 proc**：`reverse/ida_asm/IksSnd.dll.asm` 全文检索 `4exception` 只有两条命中，均为 **RTTI 数据**而非代码：
  - `17033` `dd offset ??_R4exception@@6B@`（`exception::`RTTI Complete Object Locator'`）
  - `17641` `??_R4exception@@6B@ dd 0`（DATA XREF: `.rdata:62055590`）
  → 说明该函数的机器码**被 IDA 折叠进相邻的函数块**（与 `0x62047A2B`、`0x62047A41`(`what`) 同处 STL 异常类簇 `0x62047A0C..0x62047A93`）。**未逐条核汇编，故只标 `[PSEUDO-ONLY]`。**
- **调用者**: 无业务调用者。同簇的 `0x62047A41` `?what@exception@@UBEPBDXZ` 在 master.json 里 `subsystem = vt_62055594` —— **`62055594` 就是 `std::exception` 的 vftable 地址**。
- **置信度**: high（身份无疑：MSVC 装饰名 + RTTI COL + STL 异常 vftable 三重确认）

---

## 批次小结

- **已确认 1 / 存疑 0**
- **本批是纯业务吗**：**完全不是。本批是 100% 库代码（1/1）。**
  这 1 个函数是 **VC6 静态链接的 `std::exception` 赋值运算符**，即 libstdc++-MSVC 的 `exception` 类实现，与《银河天使》游戏逻辑无关。
- **需剔除 EA 清单（1 个）**：
  ```
  STL 异常类: 0x62047A0C  (std::exception::operator=)
  ```
- **★ 为什么它能通过全部现有规则**（供「库代码精修」时参考，不必现在改）：
  1. **规则 0（有 MSVC 装饰名 → 不判 CRT）** 放行 —— 装饰名 `??4exception@@` 存在，但**规则 0 没有区分「业务类的装饰名」和「C++ 运行库类的装饰名」**。
  2. **「被业务函数调用 → 不是 CRT」** 放行 —— 它实际无业务调用者，但规则是"被调用则不判"，它是**没被调用**而非"被业务调用"，此条不适用；真正放行它的是规则 0。
  3. **虚表兜底** 未触发 —— 它在 `std::exception` vftable(`62055594`) 的槽位上，但因为规则 0 先返回，**根本没走到虚表判定**。
  → **这与上一轮 `01d8…`/`f01c…` 两批报告的根因完全一致**：`exception`/`logic_error`/`length_error`/`out_of_range`/`type_info` 这一族 C++ 运行库类名需要单独列入排除名单。届时**一条规则即可同时清掉 IksSnd 的 6 个 + IksApp 的同族函数**。
- **附带发现（调度层面）**：
  - 该批次 `功能域=anim`、`函数数=1` —— 说明 `plan_batches.py` 在**只剩零星函数时仍会单独切批**。本批实际价值为零，**建议精修后这类"单函数纯库批"直接合并 suppress，不必派工**。
  - 批次 ID 从上一轮的 B131 漂到本轮的 B130，**同一 content_key 的 ID 又在动**，再次印证「以 content_key 为准」。
- **需要主程跟进**：无业务影响。仅记入待剔除清单。
