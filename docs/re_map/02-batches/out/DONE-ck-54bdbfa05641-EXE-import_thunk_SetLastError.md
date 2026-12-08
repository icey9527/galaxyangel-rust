# ck 54bdbfa05641 · EXE · render2d（`CGMan::SetLastError` 导入跳板）(content_key=54bdbfa05641)

- 批次 ID: B062（会漂移，勿作稳定标识）
- content_key: **54bdbfa05641**
- 模块: GA_chs.exe
- 功能域: render2d（**实为库跳板，域标注错误**）
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T11:40:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` 逐条核机器码；IAT 名从 `D:\ga\GA_chs.exe` PE 导入表解出。
> 未用 MCP。

## ★★ 本批唯一发现：`0x4942F0` 是漏网的 thunk（规则仍漏）

这批只有 1 个函数，而它**又是一个导入跳板**。`pick_batch` 的 thunk 过滤已生效
（本批输出「已剔除 0 个 thunk」），但对 `0x4942F0` **没起作用** —— 因为它**在 `master.json` 里
被标成了 `kind=business`，压根没进 `thunk_ea()` 的筛选集合**。

```json
{"ea": "0x004942F0", "old_name": "?SetLastError@CGMan@@MAEXK@Z",
 "kind": "business", "size": 6, "vtable": ["off_004D36C4[0x00]"]}
```

**根因**：判定逻辑里有一条兜底规则——
> 凡处于**虚表槽位**的函数，即使被 FLIRT 判为库函数也一律归 business。

`?SetLastError@CGMan@@MAEXK@Z` 正好占 `off_004D36C4[0x00]`，于是**被自己的虚表槽位"救"回了 business**。
但它是 6 字节的 `jmp dword ptr [导入表]`，本质是 thunk，不是实现。

### 建议（可直接落地的判定次序）

```
if size == 6 and asm == "jmp dword ptr [0x4Dxxxx]" and target in IAT:
    kind = thunk          # 无条件，先判
elif is_lib_ida:
    kind = library
elif in_vtable_slot and references_game_resource:
    kind = business       # 虚表兜底【仅限引用游戏资源者】
else:
    kind = business
```

即：**「虚表槽位」兜底必须限定为"引用 `.rat/.tbl/.t32/.wav/.scn/.pak/.tan/.tbm` 等资源串"**，
否则会把 IksApp/Iks2DGrp/Iks3DGrp 的导入跳板吸进业务区。
本批 + `ck-ca3c1fa34734`（12 个）+ `ck-cf035851cf9e`（6 个）合计 **19 个跳板**都栽在这条兜底上。

同族漏网者（同一 6 B 形态，建议一并核查）：
`0x004942F0` `0x004942F6` `0x004942FC` `0x00494302` `0x00494308` `0x0049430E`
`0x00494314` `0x0049431A` `0x00494320` `0x00494326` `0x0049432C` `0x00494332`
`0x00494338` `0x0049433E` `0x00494344`…`0x00494386`。

## 函数明细

### `0x004942F0` — `CGMan_SetLastError`（import thunk）
- **大小**: 6 B
- **摘要**: `jmp dword ptr [0x4D3034]` → `Iks2DGrp.dll!?SetLastError@CGMan@@MAEXK@Z`。
  纯转发，无任何自身逻辑。
- **证据**: `[ASM-VERIFIED]`（全文 1 条指令）：

  ```
  0x004942F0: jmp      dword ptr [0x4d3034]   ; Iks2DGrp.dll!?SetLastError@CGMan@@MAEXK@Z
  ```

  `0x4D3034` 从 PE 导入表解析为 `Iks2DGrp.dll` 的 `?SetLastError@CGMan@@MAEXK@Z`
  （`CGMan` 的虚函数 `SetLastError(unsigned long)`，`MA` = protected virtual）。
- **调用者**: 无直接调用者 —— 它是 `off_004D36C4[0x00]`（`CGMan` 虚表第 0 槽）的跳板，
  由框架经虚表间接调用。
- **置信度**: high（**库/跳板，不移植**）

## 批次小结

- 已确认 **1 / 存疑 0**
- **本批是纯业务吗**：**否 —— 100% 是库代码**。这 1 个 EA 是 Iks2DGrp 的导入跳板。
- **关键线索**：
  1. 本批**零业务价值**。它被切成独立批次（size=1），说明 `plan_batches` 把
     `0x493D30..0x4943E6` 这个整块导入跳板区按域打散，散进了 `render2d`/`audio`/`scene` 等多个域。
     建议**整块 `0x493D30..0x4943E6` 直接标 `library`**，一劳永逸。
  2. thunk 过滤已生效但**被「虚表槽位兜底」架空** —— 详见上文判定次序建议。
  3. `off_004D36C4` 是 **`CGMan` 的虚表**（第 0 槽 = `SetLastError`），
     与已确认的 `0x4D3810`（窗口类）、`0x4D36CC`（`CAppFrame` 框架类）不是同一张表，
     建议在 `VTABLES.md` 里补齐这条。注意它是 **`0x4D36C4`**，与框架类 `0x4D36CC` **只差 8 字节**，
     别抄错。
- **需要主程跟进**：
  1. **改 `master.json` 的 kind 判定次序**（上面的四段式），并重跑 `plan_batches`；
     预计能再释放 **19 个**被跳板污染的业务批次名额。
  2. `0x493D30..0x4943E6` 整块标库后，本批这类「size=1 的假业务批」应全部消失。
  3. 顺带核 `0x4943E6`（100 B，`kind=business`）：它紧跟在跳板块之后，需确认是否也属库。
