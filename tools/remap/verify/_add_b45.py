from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\04-核心结论台账.md")
t = p.read_text(encoding="utf-8")

ADD = """

---

## 补充记录 B45：★★★ 是 **5 套**内存池，不是 4 套 —— Iks3DGrp 有 10 档

### 修正 B39

台账 B39 记录了四套池（EXE 11 / IksBase 6 / IksSnd 3 / IksApp 1）。
**子代理 wa1 追问「`sub_100014D0` 是不是 `free`」，我查汇编后发现了第 5 套。**

### Iks3DGrp：10 档池

`0x100014D0`（163 B，释放侧）：

```asm
lpMem = [esp+4]
test esi,esi; jz → 返回                    ; 空指针直接返回

mov ecx, offset dword_10078FE0; call sub_100015E0; test eax,eax; jz → 返回
mov ecx, offset dword_10079004; call sub_10001680; test eax,eax; jz → 返回
mov ecx, offset dword_10079028; call sub_10001730; ...
mov ecx, offset dword_1007904C; call sub_100017E0; ...
mov ecx, offset dword_10079070; call sub_10001890; ...
mov ecx, offset dword_10079094; call sub_10001940; ...
mov ecx, offset dword_100790B8; call sub_100019F0; ...
mov ecx, offset dword_100790DC; call sub_10001AA0; ...
mov ecx, offset dword_10079100; call sub_10001B50; ...

push esi; call sub_1001EF9C                 ; ← 全部不命中 → CRT free
```

**10 个池对象地址间隔 `0x24`（36 B）** —— 与 wa8 在 IksSnd 测到的池对象尺寸完全一致。

对应 10 个池判定函数（各 84–90 B，全部已正确判为 library）：
```
0x100015E0  0x10001680  0x10001730  0x100017E0  0x10001890
0x10001940  0x100019F0  0x10001AA0  0x10001B50
```
分配侧推测是 `0x100013F0`（210 B），CRT free 是 `0x1001EF9C`（233 B）。

### 五套池的完整谱系

| 模块 | 档位数 | 池对象间隔 | 备注 |
|---|---:|---|---|
| **EXE** | **11 + 1 溢出档** | — | `0x491090`，7.56 MB 预分配 |
| **Iks3DGrp** | **10** | **`0x24` = 36 B** | `0x100014D0` 释放侧，本结论新增 |
| **IksBase** | **6** | — | `0x6200DBE0`，≤`0x4000` |
| **IksSnd** | **3** | `0x24` = 36 B | `0x20`/`0x80`/`0x200` |
| **IksApp** | **1** | — | `0x620E8C20`，只有 `0x20` |

**→ 五个模块五套实现，档位数 1 / 3 / 6 / 10 / 11+1 全部不同。
Rust 侧必须分开实现，绝不能抽象成一套。**

### ★ 这个发现的来源

**不是我去主动查的，是子代理 wa1 的一个提问引出来的。**

wa1 说：
> `sub_100014D0` 已经跨 4 批、13+ 调用者，**几乎确定是 `free`**。
> 它现在是我遇到频率最高的未确名下游，**建议优先确名**。

**它的语义判断对了（作用是释放），但实现不完整** —— 不是直接 free，
而是先查 10 个 size-class 池，命中就归还，未命中才 free。

**→ 教训：worker 报「跨批高频未确名函数」时，务必去读汇编。
「深层语义对了」不等于「实现细节对了」，而实现细节才是移植需要的。**

### 关联结论

- **B39**：四套池（现在修正为五套）
- **B21/B22**：IksBase 的 `CMem` 与 6 档池
- **B31**：`CMem` 是可安全浅拷贝的引用计数对象

**五套池 + `CMem` 引用计数 + `std::map<void*, long>` 记账，
共同构成这个引擎的内存管理基础。Rust 侧需要仔细对应。**
"""

if "补充记录 B45" not in t:
    t = t.rstrip() + ADD
    p.write_text(t, encoding="utf-8")
    print("已追加 B45")
else:
    print("已存在")
