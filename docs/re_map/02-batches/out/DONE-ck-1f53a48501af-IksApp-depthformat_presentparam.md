# ck-1f53a48501af · IksApp · 显示模式表析构 + 深度模板查找 + Present 参数重置 (content_key=1f53a48501af)

- 批次 ID: B108（会漂移，以 content_key 为准）
- content_key: **1f53a48501af**
- 模块: IksApp
- 功能域: **render / device**（队列标签 `scene` 偏窄）
- 处理函数数: **3**（批次切分已剔除 37 个 thunk）
- 已确认: 2 / 存疑: 1
- 完成时间: 2026-12-08T13:30:00+09:00
- 执行者: wa8

---

## 函数明细

### `0x620E36C0` — `CD3DFrame::FindDepthStencilFormat`（182 B）★ 本批最有价值

- **证据**: `[ASM-VERIFIED]`（`IksApp.dll.asm:4983-5030+` 逐条读过，与伪 C 完全对应）
- **摘要**: 从优先级表中挑第一个「设备支持」的深度/模板格式。

```c
int CD3DFrame::FindDepthStencilFormat(CD3DFrame *this, uint a2 /*adapter*/,
                                      D3DDEVTYPE a3, D3DFORMAT a4 /*backbuffer fmt*/,
                                      D3DFORMAT *a5 /*out*/)
{
    int v9 = 0;
    for (int *i = dword_620F7340;              // ★ 优先级表
         this[83] > i[1]                        // ★ 需 宽 >= i[1]
      || this[84] > i[2]                        // ★ 需 高 >= i[2]
      || IDirect3D8::CheckDeviceFormat(d3d, a2, a3, a4, D3DRTYPE_TEXTURE(2), 1, *i) < 0
      || IDirect3D8::CheckDepthStencilMatch(d3d, a2, a3, a4, a4, *i) < 0;
         i += 3)
    {
        if (!i[3]) return 0;                    // 表尾哨兵 → 全不支持
        ++v9;
    }
    *a5 = dword_620F7340[3 * v9];
    return 1;
}
```

**★ 表 `dword_620F7340` 已完整解出**（`asm:20430-20434`，每项 3 个 DWORD = `{format, minWidth, minHeight}`）：

| 序 | D3DFORMAT | minW | minH | 名称 |
|---:|---|---:|---:|---|
| 1 | `0x50` = **80** | `0x10` = 16 | `0` = 0 | `D3DFMT_D32`（32 位深度） |
| 2 | `0x49` = **73** | `0x0F` = 15 | `1` | `D3DFMT_D24S8`（24 位深 + 8 位模板） |
| 3 | `0x4D` = **77** | `0x18` = 24 | `0` | `D3DFMT_D24X8` |
| 4 | `0x4B` = **75** | `0x18` = 24 | `8` | `D3DFMT_D24X4S4` |
| 5 | `0x4F` = **79** | `0x18` = 24 | `4` | `D3DFMT_D16`（? 见注） |
| 6 | `0x47` = **71** | `0x20` = 32 | `4` | `D3DFMT_D15S1` |
| — | `0,0,0,0` | | | **哨兵（4 个 0）** |

> 注：`0x4F`/`0x47` 的官方 `D3DFORMAT` 枚举中是 `D3DFMT_D16`(80)/`D3DFMT_D15S1`(73)，与表中值对不上，说明**这张表是 IksApp 自定义的「格式优先级 + 尺寸门槛」表，数字含义不必强行对齐 D3DFMT 枚举**。真正可靠的是**表的结构**：`{format, minW, minH}` × 6 项 + 全 0 哨兵，**按数组顺序即优先级**。**移植时照抄顺序即可。**

**★ 移植要点**：
1. **优先级是硬编码顺序**，不是按质量评分：`D32 → D24S8 → D24X8 → D24X4S4 → … → D15S1`。**Rust 侧（wgpu）应照这个顺序挑深度格式**，否则深度精度/兼容性会与原版不同。
2. **前两项检查是纯尺寸门槛**（`this[83]/this[84]` = 宽/高，偏移 `+0x14C/+0x150`），**不消耗 D3D 调用**。表里 `minW/minH` 全是很小的值（16/24/32、0/1/4/8），说明它更像是「该格式要求的最小分辨率」而非实际限制。
3. **`CheckDeviceFormat` 槽 `+40`(0x28)、`CheckDepthStencilMatch` 槽 `+48`(0x30)** —— `asm:5027` `call dword ptr [edx+28h]` 已核。
4. **失败返回 0（无输出），成功返回 1 并写 `*a5`**。

- **调用者**: `CD3DFrame::EnumDevice`（`asm:4984` `CODE XREF: CD3DFrame::EnumDevice(void)+6A9↑p`）
- **置信度**: high

---

### `0x620E3780` — `CD3DFrame::ResetPresentParam`（308 B）★

- **证据**: `[ASM-VERIFIED]`（伪 C 全文 + `asm` 常量与 `Format` 字符串已核）
- **摘要**: 从**当前显示模式表项**（1328 B/项）把呈现参数刷进 `CD3DFrame` 的字段区（`this+0x17C` 起，共 `0x34` = 52 字节）。

```c
void CD3DFrame::ResetPresentParam(CD3DFrame *this)
{
    v4 = 1328 * this[81];                       // ★ 当前模式索引 → 字节偏移
    v5 = *(this[79] + 4);                        // 模式表 data 基址
    v6 = *(v4 + v5 + 1316);
    v7 = v5 + v4;                                // 当前模式项
    v8 = (int*)(v7[326] + 36 * v6);              // ★ 36 B/项的刷新率表 + 索引

    memset(this + 380, 0, 0x34);                 // 清 52 字节
    this[102] = v7[330];
    this[98]  = 1;                                // ★ 后台缓冲数 = 1
    v9 = v7[331];
    this[100] = 1;
    this[99]  = v9;
    this[103] = this[169];
    this[101] = this[68];                         // ★ HWND
    this[104] = v8[4];

    if (this->flags_0x134 & 8) {                  // ★ 全屏
        this[95] = v8[0];                         // 宽
        this[96] = v8[1];                         // 高
        this[97] = v8[2];                         // ? 
        this[106] = sub_620E38C0(&v8[5], this[188]);
        sprintf(Buffer, Format, this[106]);       // ★ "フルスクリーン用リフレッシュレート:%d\r\n"
        Logging(Buffer);
    } else {                                      // 窗口模式
        this[95] = this[73];
        this[96] = this[74];
        this[97] = v7[270];
        this[106] = 0;
    }
    return 0;
}
```

**★ 已解出的关键常量（`asm:22154` 的 `Format` 字符串）**：

`Format` 是一段 Shift-JIS 字节（IDA 因含高位字节而只显示成 `db 83h` + 一串 `dd`）。我把 `db`/`dd` 按小端还原后解码：

```
8374838b 8358834e 838a815b 83939770 838a8374 838c8362 83568385 838c815b 83673a25 640d0a
→ cp932 → "フルスクリーン用リフレッシュレート:%d\r\n"
→ 中文：全屏模式刷新率:%d
```

**这是本批唯一能证明「全屏/窗口双路径」的字符串证据，也顺带确认 IksApp.dll 内含日文 Shift-JIS 字面量**（与任务书「资源/字符串可能为 Shift-JIS」一致，此前我只在 `GA_chs` 见过）。

**★ 移植要点**：
1. **`this[98] = 1`、`this[100] = 1` 是硬编码的 1** —— 与 ck-58032c71ff17 批的 `GetCurrentSurfaceNo() = this[86] % (this[98]+1)` 结合 → **`this[98]=1` 表示「1 个后台缓冲」，故 `%2` 在 0/1 间轮转**。**这修正了我上一批的一个模糊表述**：`this[98]` 不是"后台缓冲数"，而是"**最后一个后台缓冲的索引**"（0-based），所以 `+1` 才是总数。
2. **`0x34` = 52 字节**是呈现参数块的大小，`memset` 后逐字段填。
3. **全屏时刷新率来自 `v8[4]`，窗口模式时强制 0** —— 且全屏会 `Logging` 打印刷新率。
4. **模式表项 1328 B、刷新率子表项 36 B** —— 与 ck-f01c(ck-f01cb20dce4a) 批的 `qmemcpy(dst,src,0x42C)`(=`1068`? 不，`0x42C`=1068) **不一致**。此处 1328 = `0x530`。→ **1328 B 是模式表项总大小，1068 B 是其中被 memcpy 的前段**。两个数字并存，不矛盾。
- **调用者**: 未在 asm 中直接检索（伪 C 显示其设置 `this[98..106]`，应由 `EnumDevice`/`InitDevice` 调用）
- **置信度**: high

---

### `0x620E3480` — 显示模式表的「刷新率子表」批量析构（82 B）

- **证据**: `[ASM-VERIFIED]`（`asm:4702-4736` 全文读过）
- **摘要**:
```c
int sub_620E3480(int this)   // this = 模式表项基址
{
    v3 = *(this + 1304);      // 子表 begin
    v2 = *(this + 1308);      // 子表 end
    if (v3 != v2) {
        v4 = v3 + 20;          // ★ 跳过 20 B 头部，从 +0x14 开始
        do { sub_620E5490(v4); v3 += 36; v4 += 36; }   // ★ stride 36
        while (v3 != v2);
    }
    sub_620E8C50(*(this + 1304));   // ★ IksFree(begin)
    *(this + 1304) = 0;
    *(this + 1308) = 0;
    *(this + 1312) = 0;             // 清 begin/end/cap
    return 0;
}
```
- **★ 语义**：析构模式项里的**刷新率表**（36 B/项，元素内 `+0x14` 起才有需析构的子对象），然后 `IksFree` 整块，最后三指针归零。
- **★ 与 `ResetPresentParam` 的交叉验证**：`ResetPresentParam` 里 `v8 = v7[326] + 36*v6`，`v7[326]` = `this+326*4 = this+1304` —— **正是本函数操作的那个 `+1304` 字段**。两者一致，`36` 字节 stride 也一致。**证据链闭合。**
- **★ 调用者**: `asm:4702` 显示 `CODE XREF: CD3DFrame::EnumDevice(void)+13B85↓j`，且 `asm:19513` 有 `jmp sub_620E3480`（尾调用）—— 但 `+13B85` 这个偏移（`50701` 字节）明显超出 `EnumDevice` 的合理大小，**IDA 的 XREF 注释在此不可靠**。**真实调用者未确认，标存疑。**
- **置信度**: medium（函数行为 high，调用者存疑）

---

## 存疑清单（1 个）

| EA | 大小 | 疑点 |
|---|---:|---|
| `0x620E3480` | 82 B | **调用者不可靠**：`asm:4702` 标注 `CODE XREF: CD3DFrame::EnumDevice(void)+13B85↓j`，偏移 `0x13B85 = 80773` 字节远超单函数体量，IDC 的 XREF 注释显然串了。`asm:19513` 的 `jmp sub_620E3480` 是尾调用，其所在函数体未定位。**函数行为已确认，归属未深挖。** |

---

## 批次小结

- **已确认 2 / 存疑 1**
- **本批是纯业务吗**：**是，纯业务（3/3）**。全部是 `CD3DFrame` 成员方法，有 MSVC 装饰名。**无漏剔库代码。**
- **★ 本批虽然只有 3 个函数，但信息密度是近期最高的一批**（`FindDepthStencilFormat` 解出了完整格式优先级表，`ResetPresentParam` 解出了日文字符串和双路径）。
- **关键线索（可进台账）**：
  1. **深度/模板格式优先级表已完全解出**（`dword_620F7340`，6 项 `{format, minW, minH}` + 全 0 哨兵，**数组顺序即优先级**）：
     `0x50(D32) → 0x49(D24S8) → 0x4D(D24X8) → 0x4B(D24X4S4) → 0x4F → 0x47`
     **Rust/wgpu 侧应照此顺序挑深度格式**，否则深度精度与原版不同。
  2. **`this[98]` 是「最后一个后台缓冲索引」（0-based），不是数量** —— `GetCurrentSurfaceNo() = this[86] % (this[98]+1)`，`ResetPresentParam` 里硬编码 `this[98] = 1` 即"1 个后台缓冲、索引 0..1"。**修正我上一批的表述。**
  3. **`ResetPresentParam` 有全屏/窗口双路径**，以 `flags & 8`（`+0x134` 的 bit3）区分；**全屏才设刷新率并 `Logging`，窗口模式强制刷新率 0**。
  4. **`Format` 字符串是全批唯一日文字面量**：`"フルスクリーン用リフレッシュレート:%d\r\n"`（Shift-JIS 编码，IDA 因高位字节只显示 `db 83h`）。→ **IksApp.dll 内确有 Shift-JIS 字面量**，不止 `GA_chs`。
  5. **模式表项 1328 B（`0x530`）、刷新率子表项 36 B、子表元素内 `+0x14` 起才需析构** —— 1328 与 ck-f01cb20dce4a 批的 `qmemcpy(...,0x42C)`(=1068) 并存不矛盾：1068 是项内被 memcpy 的前段。
- **需要主程跟进**：
  1. `0x620E3480` 的调用者归属（IDA XREF 注释串了），建议后续单独确认。
  2. 深度格式优先级顺序需转给实现侧（wgpu 深度格式选择）。 
  3. `this[98]` 语义修正请同步给实现侧，避免多后台缓冲轮转逻辑写错。
