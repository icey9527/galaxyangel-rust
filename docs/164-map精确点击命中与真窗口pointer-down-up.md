# 164 · 舰内游走 map 精确点击命中（`CGMan::PtCanClick`）与真窗口 pointer-down/up

- 任务：`tree-847974de4435f352` / `p21-map-exact-click`（基线 `45c645b`，改动在工作区，未 commit）
- 范围：`modes/map/*`、`modes/adv/mod.rs` 地图闸门 + `map_mode_tests`、`modes/interactive.rs`、
  `modes/title/state.rs`（穷尽 match 的忽略臂）、`crates/rt-gfx/src/{input,window}.rs`、
  `apps/desktop/tests/input_audit.rs`、本文件。
- 复现清单：`_tmp/impl-map-exact-click/scan_hits.txt`（六个目标文件全部 `InputEvent::*`/`WindowEvent::*`
  行号 + 相对 HEAD 的新/移行号附录）、`scan_hits_all.txt`（全部生产文件）、`scan_hits.py`（生成器，
  复刻 `behavior_evidence::scan_input_sites` 的 `cfg_test_start`/`code_only`/`::` 扫描）。
  测试/变异日志也在 `_tmp/impl-map-exact-click/`。

## 一句话结论

原版「点按钮」不是「按钮图头矩形 + priority」的近似：`CGMan::PtCanClick` 把**所有可见对象**从高
priority 到低 priority 逆序遍历，每个对象按 `.t32` 载入时并入的 flags（= 图头 `status & 0xD02`）决定
「穿透(0) / 阻挡(1) / 可点击(3)」，其中 `0x400` 的对象查一张按画布宽 `x + y*width` 打包的
**1-bit alpha 掩码**（任意非零 alpha 即不透明）；只有可点击对象返回 3 后才按 `100+i`/`200+i`/`400+i`
反查按钮下标（`300+i` 不反查）。同时原版左键**按下/松开是两条独立消息**
（`WM_LBUTTONDOWN`/`WM_LBUTTONUP` → `0x4023F0`/`0x4024B0`）：按下只进按住态（4）不确认，按住时
焦点跟随鼠标、松开在别的按钮上确认新的那个、拖出/空白松开取消（回 3）。我方把窗口层改为按消息
产出 `InputEvent::PointerDown` / `PointerUp`，松开时另合成一条坐标取按下点的 `Click` 给其余界面；
map 闸门只收 `PointerDown`/`PointerUp` 并**丢弃** `Click`（否则「按下 A → 拖出 → 松开」的取消会被
同一帧的合成 `Click` 重新确认）。

## 1. 原版证据（只读；IDA 伪 C + 机器码）

伪 C 行号：`CGMan::PtCanClick` 及 `CGTexObj/CGTbmObj/CGTanObj::PtCanClick`、`.t32` loader 在
`IksApp.dll` 的伪 C 文件里；`sub_401F00`/`sub_4023F0`/`sub_4024B0` 在 `GA_chs_window.c`。

### 1.1 `CGMan::PtCanClick`（VA `0x62088A00`，伪 C 7298-7355）

```c
CGObj* CGMan::PtCanClick(CGMan* this, POINT pt) {
    // 对象树逆序：priority 降序；同 priority 取插入序的逆序
    for (node = this->tail; node; node = node->prev) {
        if (node->flags & 1) continue;            // [node+8] & 1 → 隐藏，跳过
        obj = node->obj;
        switch (obj->vtable->PtCanClick(obj, pt)) {  // vtable + 0x1C
            case 0: continue;                     // 透明 / 矩形外 / 穿透 → 继续向下
            case 1: return NULL;                  // 不可点击且不透明 → 挡住下方所有对象
            case 3: return obj;                   // 可点击命中 → 返回对象句柄 [obj+4]
        }
    }
    return NULL;
}
```

### 1.2 `CGTexObj::PtCanClick`（VA `0x62098C70`，伪 C 23626-23681）

```c
int CGTexObj::PtCanClick(CGTexObj* this, POINT pt) {
    // 第一行：不可点击(0x100==0) 且 0x800!=0 → 直接穿透
    if ((this->flags & 0x100) == 0 && (this->flags & 0x800) != 0) return 0;
    RECT rc = this->vtable->GetRect(this);                  // vtable + 0x20 = 图头 pos/size
    if (!PtInRect(rc, pt)) return 0;                        // 矩形外 → 0
    if (this->flags & 0x400) {                              // 查 1-bit alpha 掩码 [this+0xBC]
        int bit = (pt.x - rc.left) + (pt.y - rc.top) * this->canvas_width; // this[36] = +0x90 宽
        if ((mask[bit / 32] & (1u << (bit % 32))) == 0) return 0;          // 透明像素 → 0 穿透
    }
    return (this->flags & 0x100) ? 3 : 1;                   // 可点击 → 3；否则 1（不透明阻挡）
}
```

注意第一行只跳过「不可点击**且** `0x800`」，所以换块按钮 `pmfbt0*.t32` 同时带 `0x100|0x400|0x800`
时仍按可点击处理（先查掩码，再返回 3）。`0x800` 对可点击对象不产生「先穿透」作用。

### 1.3 其它对象类型

- `CGTbmObj::PtCanClick`（VA `0x6209B5E0`，伪 C 25975-26027）：**只判矩形**，从不查 alpha 掩码，
  按 flags 返回 3/1/0。地图上的 TBM 底图 `PMBASE.TBM`（`status=0x01000000`，无 `0x100/0x400/0x800`）
  因此是「整矩形阻挡、不可点击」。我方为 TBM 不建掩码。
- `CGTanObj::PtCanClick`（VA `0x6209A500`，伪 C 24987-24999）：转当前帧（未细读）。地图数据不使用
  `.tan`，本移植未建模。
- 变换/旋转对象的 GetRect 差异：地图真实数据没有，未建模（只用计划里的 `(x,y,w,h)`）。

### 1.4 `.t32` loader（VA `0x620981B0`，伪 C 22983-23224）

- 载入时把图头 `+0x04` 的 `status & 0xD02` 或进对象 flags（伪 C 23205：`v3->right = v4[1] & 0xD02 | right`；
  23211：`BYTE1(v37) |= 0x30` → 高位 `0x3000` 与命中无关）。`0xD02` = `0x800 | 0x400 | 0x100 | 0x2`。
- **载入时总是建 alpha 掩码**（`T32 ` BGRA8888：第 4 字节 alpha != 0 置位；`T32` 4444：`byte1 & 0xF0 != 0`；
  1555：`sub_62098FC0(..., 0x8000)` = bit15）。位序 `index = x + (y * width)`，`mask[index/32] & (1 << (index%32))`。
  半透明（1..254）同样置 1 —— 不是按 128 阈值。
- 所以 `0x100`（可点击）/ `0x400`（查掩码）/ `0x800`（不可点击时穿透）全部来自**资源头 status 低位**；
  `SetClickMode` 的 6 处调用不在 map 对象路径上。

### 1.5 地图按钮管理器的鼠标轮询 `sub_401F00`（`GA_chs_window.c` 伪 C 677-749）

1. `GetCursorPos` + `ScreenToClient` + `GetClientRect` 边界检查、`WindowFromPoint` 一致性（客户区外 → -1）。
2. 按钮循环 `i`：有按钮且 `flags & 4` → 跳过；无按钮或 `!(flags & 1)` → **break** 转 PtCanClick；
   `flags & 1` → `sub_402070(i, pt)` 判 `this[18][i]`=`200+i` 的矩形（`sub_401DB0` → `CGMan::GetRect(this[11], this[18][i])`），
   命中 `return i`。
3. break 后 `obj = CGMan::PtCanClick(this[11], pt)`：`NULL` → 继续循环（等价 -1）；
   否则在 `this[17]`=`100+i`、`this[18]`=`200+i`、`this[20]`=`400+i` 三个数组里按 `i = 0..n` 升序反查，
   **第一个匹配返回 i**；都不匹配 → -1（会继续外层循环，实际等价 -1）。
4. `this[19]`=`300+i`（锁定层）**不参与反查**：锁定图是不可点击的（`0x800` 穿透），即使某天可点击也不会
   被认成按钮。
5. 同类函数 `sub_401E60`（伪 C 633-673）只比 17/18（无 20），EXE 内无调用者（只在 28436 另一函数里被引用）
   → 不建模，只用 17/18/20。

真实数据没有 `&1` 按钮（`flags` 都是 `0x12`/`0x?`，见 §2），所以循环在 i=0 就 break 转 PtCanClick。

### 1.6 左键按下/松开的原版状态机（已有 M5 证据，这里只列结论）

- `0x4023F0`（OnLButtonDown）：仅 `this[13]==3` → 置 4（Pressed）、`SetCapture`；若当前焦点就是命中且
  可用且 `flags & 0x40` 且未 `&0x80` 静音 → 播点击音；**不进淡出、不确认**（`0x410CA0` 的淡出判据是状态 6）。
- `0x4024B0`（OnLButtonUp）：仅 `this[13]==4`；松开时重新 `PtCanClick`：焦点=-1 / 命中!=焦点 / 不可用 →
  `this[13]=3` 取消；否则（`&0x40` 已在按下播过或 `&0x80` 静音不再播）→ 置 5（Released）。
- 下一帧 `0x410CA0` → `sub_401CD0`：5→6；`state==6 && sub_401DF0()!=-1` → phase 3 淡出。按住期间
  `state==4` 仍逐帧轮询 `sub_401F00`（焦点跟随鼠标：拖到别的按钮焦点变，拖出为 -1）。
- 窗口消息：`WM_LBUTTONDOWN`（`CApp::OnLButtonDown` → `CGMan::OnLButtonDown` → 场景 vtable `+0x40`）与
  `WM_LBUTTONUP`（`+0x44`）是两条独立消息。旧 rt-gfx 把 `MouseInput Left Pressed` 直接翻成一条 `Click`，
  地图永远见不到「按住中间态」→ 按下就确认、拖出无法取消、跨按钮松开确认的是按下那个。

## 2. 真实数据：图头 status → flags → PtCanClick 行为

数据来源：`_tmp/impl-map-exact-click/dump_status.log`（临时 dump 测试已移除；同样断言已固化为
`real_map_pt_can_click_header_flags_map_to_hit_semantics`）。`flags = status & 0xD02`。

| 对象 / 资源（示例） | status | flags | 可点击 | `0x400` 掩码 | `0x800` 穿透 | PtCanClick 结果 |
|---|---|---:|---|---|---|---|
| 换块按钮 `pmfbt00..03.t32` / `…f.t32` / `…l.t32` | `0x01000D00` | `0xD00` | 是 | 查 | 位也置位，但第一行条件不成立 | 矩形内、掩码不透明 → 3 → 反查 `100+i`/`200+i` → 按钮 0..3；透明像素 → 0 继续向下 |
| 事件按钮常态 `PMPB0_04L.t32` 等（`100+i`） | `0x01000500` | `0x500` | 是 | 查 | 否 | 不透明 → 3 → 反查 → 按钮 `4+i` |
| 事件按钮悬停 `PMPB0_04f.t32` 等（`200+i`） | `0x01000502` | `0x502` | 是 | 查 | 否 | 同上（`0x2` = 加法混合，与命中无关） |
| 锁定层 `PMPB0_04.T32` 等（`300+i`） | `0x01000800` | `0x800` | 否 | —（不建） | 是 | 第一行 → **0 穿透**；反查也不含 `300+i` |
| 操作卡 `PMPOP04.t32` / `PMPOP05.t32`（`400+i`） | `0x01000800` / `0x03000C00` | `0x800` / `0xC00` | 否 | —（不建） | 是 | **0 穿透**（不可点击 + `0x800`） |
| 底图 `PMBASE.TBM`（priority 256） | `0x01000000` | `0x000` | 否 | 否（TBM 从不查） | 否 | 只判矩形 → **1 阻挡整块** |
| 块底图 `PMPBASE0..3.T32`（priority 272） | `0x01000000` | `0x000` | 否 | 否（不建） | 否 | 矩形阻挡（priority 272 低于全部事件按钮，只挡它下面的对象） |
| 楼层/窗框 `pmflr00.t32`、`Pafwin/Pawwin/Papwin/Patwin` | `0x01000C00` | `0xC00` | 否 | —（不建） | 是 | **0 穿透**（像素无关） |
| 地名图 `Pap000i.t32`（Place，priority 4369 等） | `0x03000400` | `0x400` | 否 | 查 | 否 | 不透明像素 → **1 阻挡**；透明像素 → 0 |
| 时钟/数字 `Patsc`、`Pat0..9.t32` | `0x01000000` | `0x000` | 否 | 否 | 否 | 矩形阻挡（无掩码） |
| 小人 `pmchr*.t32` | `0x00203C01` / `0x00001C00` | `0xC00` | 否 | —（不建） | 是 | **0 穿透**（不挡按钮，也不建掩码） |

alpha 覆盖例（`Surface::decode` 后按 alpha 字节统计；`pmfbt01.t32` 的 88×70 矩形内透明/半透明/全不透明
三类都非零，`real_map_pt_can_click_block_button_hits_only_opaque_pixels` 逐像素核对掩码 == `alpha != 0`）：

| 资源 | 尺寸 | opaque(255) | semi(1..254) | zero |
|---|---|---:|---:|---:|
| `pmfbt00.t32` | 88×54 | 795 | 1150 | 2807 |
| `PMPOP05.t32` | 156×166 | 12474 | 8641 | 4781 |

结论：必须遍历 `sprites()` 的**全部可见对象**（不只是按钮）——可点击的是 0x100 的按钮图；
`Pap*`/`Tbm` 这类不可点击且非穿透的对象会挡住下方；`pmchr*`/`PMPOP*`/`PMPB0_xx` 锁定图/窗框穿透。
旧实现「按钮循环 + 图头矩形」会：① 在 alpha 透明边（按钮图的圆角/镂空）误命中；② 让 `Pap*` 等地名图的
不透明像素被下方按钮穿透；③ 把 `300+i` 当普通按钮矩形。三者都按原版更正。

## 3. 窗口层（`crates/rt-gfx`）：`PointerDown` / `PointerUp` + `MouseButtonTracker`

### 3.1 `input.rs`

- `InputEvent`（枚举从 61 行起）在 `PointerLeave` 后新增两个变体：
  - `PointerDown { x, y }`（214 行起）：左键**按下**，游戏坐标 640×480；
  - `PointerUp { x, y }`（225 行起）：左键**松开**，游戏坐标（可在 0..640 × 0..480 之外，表示松开在视口外）。
  - `ALL_NAMES`（309 行起）加入 `"PointerDown"`/`"PointerUp"`；`name()`（354/355 行）返回同名；
    `samples()` 的测试样本同步加两条。
  - `Click` 文档更新（231 行起）：仍然是「一次点击」，窗口层改为**松开时**合成、坐标取**按下点**。
- `button_to_input`（809 行）改为无状态单条映射（保留为纯函数/测试入口，窗口不再调用）：
  Left Pressed → `PointerDown`（仅视口内，黑边/无光标 → `None`）；Left Released → `PointerUp`（仅视口内）；
  Right Pressed → `PointerCancel`；其余 → `None`。
- 新增 `MouseButtonTracker`（866 行；`#[derive(Debug, Clone, Copy, Default, PartialEq)]`）：
  - 字段 `left_press: Option<(f32, f32)>`（按下点的**游戏坐标**）；
  - `new()` / `on_focus_lost()`（清 `left_press`）/ `left_is_down()`；
  - `on_mouse_input(button, state, cursor: Option<(f32,f32)>, vp: Viewport) -> Vec<InputEvent>`（888 行）：
    - Left **Pressed**：光标在视口内 → 记录按下点，返回 `[PointerDown{x,y}]`；黑边/无光标 → 空（不记）。
    - Left **Released**：先 `take()` 按下记录；松开点 = 光标在视口内 → `vp.to_game`，光标在视口外/黑边 →
      **未裁剪** `((px−vp.x)/vp.scale, (py−vp.y)/vp.scale)`（落在画面外 → `hit_button` 必为 `None` → 地图取消），
      光标缓存为 `None`（`CursorLeft` 清过）→ 哨兵 `(-1,-1)`。返回顺序固定：`[PointerUp{x,y}]`，
      若这次按下被记录过再追加 `[Click{x:按下点.x, y:按下点.y}]`。
    - Right Pressed → `[PointerCancel]`；Right Released / Middle / 其它 → 空。
  - 为什么 `Click` 坐标取按下点：其它界面（ADV 正文/选项、菜单、标题等）旧实现在 Pressed 时收到 `Click`，
    其坐标与次数语义必须不变；且一次物理点击仍只发一条 `Click`（在松开时发，位置=按下时的位置）。
    只有「按下记录存在」才发 `Click`：黑边按下、失焦清记录后松开都不会造假点击。

### 3.2 `window.rs`

- `App` 新增字段 `mouse_buttons: input::MouseButtonTracker`（673 行；`App::new` 717 行初始化为 `MouseButtonTracker::new()`）。
- `on_focus_lost`（1177 行起）追加 `self.mouse_buttons.on_focus_lost();`（1181 行）——失焦时
  `WM_LBUTTONUP` 可能永远收不到，丢掉未完成的按下记录，回来第一次松开只发 `PointerUp` 不发 `Click`。
- `WindowEvent::MouseInput { state, button, .. }` 分支（1476 行起）改为：

```rust
for semantic in self
    .mouse_buttons
    .on_mouse_input(button, state, self.cursor, self.viewport)
{
    self.dispatch(semantic);
}
```

  即松开时 `PointerUp` 与 `Click` 两条都会 dispatch（先 `PointerUp` 后 `Click`）。右/中键行为不变。
- 源文本回归测试 `mouse_input_branch_dispatches_every_event_from_mouse_button_tracker`（2649 行起）：
  剥空白后断言分支含 `self.mouse_buttons.on_mouse_input(button,state,self.cursor,self.viewport)`、
  `for semantic in` + `self.dispatch(semantic)`、`App` 初始化字段、`on_focus_lost` 调用。

真实窗口的一条左键点击因此依次到达场景：`PointerDown`（按下时）→ 若干 `PointerMove`（按住移动时）→
`PointerUp` →（若按下记录存在）`Click`。

## 4. map 实现（`apps/desktop/src/modes/map/mod.rs`）

### 4.1 `ImageRect` 新增三个 flags（193 行起）

```rust
struct ImageRect { x, y, w, h, priority, additive,
    clickable: bool,     // header.status & 0x100
    alpha_hit: bool,     // header.status & 0x400
    pass_through: bool,  // header.status & 0x800
}
```

`open_with`（531 行；`open_with_snapshot` 542 行同路）的 `need` 闭包（603 行起，`needs_mask` 在 634 行）在解析图头后按
`h.status & 0x100/0x400/0x800` 填这三个字段（626-630 行），并决定是否建掩码（631-646 行）：

```rust
let needs_mask = alpha_hit && !h.kind.is_tbm() && (clickable || !pass_through);
```

- TBM：`CGTbmObj` 从不查掩码 → 不建；
- `!clickable && pass_through`：`CGTexObj::PtCanClick` 第一行直接 0 → 像素无关，不建；
- 其余带 `0x400` 的（可点击按钮、`Pap*` 等不可点击非穿透对象）→ `fmt_image::Surface::decode(&bytes)`
  后建 `AlphaMask` 存入 `MapScene.hit_masks: BTreeMap<String, AlphaMask>`（442 行字段、602 行初始化、751 行入结构）。
  解码失败只 `eprintln!` 并退化为矩形命中（不 panic）。

### 4.2 `AlphaMask`（222 行起）

```rust
struct AlphaMask { width: u32, height: u32, bits: Vec<u64> } // 行主序 x + y*width，bit=1 不透明
fn from_surface(surface: &fmt_image::Surface) -> Self  // 230 行：px[3] != 0 置位（任意非零 alpha，含半透明）
fn opaque(&self, x: i32, y: i32) -> bool               // 247 行：越界 = 透明
```

与 loader 的位序/位义一致（`x + y*width`，32 位字打包；我方用 `u64` 每字 64 位，判定位仍是 `i/64`、`i%64`，
等价）。`Surface::decode` 已按 T32/T32 4444/1555 像素格式产出 RGBA8，alpha 非零即原版置位条件。

### 4.3 `hit_button`（1370 行起）—— `sub_401F00` 的等价

```rust
pub fn hit_button(&self, x: f32, y: f32) -> Option<usize> {
    // ① 旧 `&1` 连续前缀：`flags & 1` 的按钮走 `200+i` 矩形（保留，真实数据不用）
    for (i, b) in def.buttons.iter().enumerate() {
        if b.is_disabled_by_flag() || empty_row { continue; }
        if !b.rect_hit_by_flag() { break; }
        if inside(self.rects[rect_hit_sprite]) { return Some(i); }
    }
    // ② CGMan::PtCanClick：可见对象计划逆序（= priority 降序 / 同 priority 插入序逆序）
    for s in self.sprites().iter().rev() {
        let r = self.rects[&s.resource.to_lowercase()];
        if !r.clickable && r.pass_through { continue; }          // CGTexObj 第一行：0
        if !(s.x <= x < s.x+s.w && s.y <= y < s.y+s.h) { continue; } // PtInRect 外 → 0
        if r.alpha_hit {
            let opaque = self.hit_masks.get(&key)
                .map_or(true, |m| m.opaque(x.floor() as i32 - s.x, y.floor() as i32 - s.y));
            if !opaque { continue; }                              // 透明像素 → 0
        }
        if r.clickable { return self.button_index_for_object(&s.resource); } // 3 → 反查
        return None;                                              // 不可点击且不透明 → 1 → NULL
    }
    None
}
```

- 对象顺序：`sprites()` 按 `priority` 升序稳定排序（同 priority 保留下标/插入序）→ `.rev()` 即原版
  对象树的逆序（priority 降序、同 priority 插入序逆序）。
- `alpha_hit` 但 `hit_masks` 缺项（解码失败）：按矩形不透明处理（`map_or(true, ..)`）。
- `button_index_for_object(resource)`（1434 行）：只在当前块按钮的 `sprites[0]`(100+i)、`sprites[1]`(200+i)、
  `sprites[3]`(400+i) 中按 `i` 升序、`eq_ignore_ascii_case` 比较；`sprites[2]`(300+i) 不参与。
- `&1` 前缀循环保持原文（真实数据按钮 flags 无 bit0；该循环在 i=0 break 后即进入 PtCanClick）。

### 4.4 `MapScene::handle`（1452 行起）与 `pointer_down` / `pointer_up`

- `pointer_down(x,y)`（1569 行）：仅 `phase==Armed && manager==Armed`；记 pointer；`poll_hover_from_pointer()`；
  `manager = Pressed(4)`；若焦点命中且可用且 `flags & 0x40` 且未静音 → `MapSound::Confirm`（原版按下即播）。
  不确认、不进淡出。
- `pointer_up(x,y)`（1596 行）：仅 `phase==Armed && manager==Pressed`；记 pointer；`focus == None` → `Armed(3)` 取消；
  `hit_button(x,y) != Some(focus)` 或不可用 → `Armed(3)` 取消；否则（未 `&0x40` 且未静音时）播 `MapSound::Confirm`
  → `manager = Released(5)`。下一帧 `tick_ms` 的 `poll_manager()` 做 5→6 与弱出判定。
- `handle` 的鼠标臂：`PointerMove` → `pointer_move`；`PointerDown` → `pointer_down`；`PointerUp` → `pointer_up`；
  `Click` 仍保留**兼容**：`= pointer_down + pointer_up + poll_manager()`（直接调用 `MapScene::handle(Click)` 的旧单测
  仍成立；真窗口路径由 AdvScene 闸门丢弃 `Click`，不走这条）。
- `pointer_follow` 门槛（1475 行）：manager 处于 `Pressed` 时仍接受 `PointerMove` **与** `PointerUp`
  （原版 `state==4` 继续轮询 `0x401F00`，且 `0x4024B0` 只在 state 4 动作）；其它输入仍要求 Arms/Armed。
- `Cancel`（Esc）：只有 `phase==Armed && manager==Armed` 才直接 `Menu`；否则（含淡入中、按住/松开中）只锁存
  `esc_latched`，等 phase 2 第一帧（既有 M5 行为，docs/147/166）。

## 5. 各界面处理（`InputEvent` 新增变体后的路由）

| 位置 | `PointerDown` / `PointerUp` | `Click` |
|---|---|---|
| `AdvScene::handle` 地图闸门（adv/mod.rs 4756 行起，map 在屏且菜单未开） | 单独成臂 → `MapScene::handle`（`PointerDown` → 4773 行、`PointerUp` → 4777 行） | **丢弃**（4770 行 `=> MapOutcome::None`，不调 map） |
| 同上，其它被地图吃的键 | `Confirm/Cancel/Up/Down/Left/Right/PointerLeave/Tab/BackTab` 照旧 → map（4783-4802 行） | — |
| ADV 正文/选项框等（adv 主 match） | 无一臂消费 → 落到兜底忽略（不推进台词；仍只认 `Click`/`Confirm`） | 照旧 |
| 菜单（`self.menu` 开着时 `AdvScene::handle` 归 menu） | 菜单未消费 → 忽略 | 照旧 |
| `modes/title/state.rs` 4513 行（标题/鉴赏 `handle` 的穷尽 match） | 显式忽略 `PointerDown { .. } \| PointerUp { .. } => {}`（注释 docs/164） | 照旧（`Click { .. }` 原臂） |
| `modes/interactive.rs` 272 行（布局交互演示 `handle`） | 显式忽略（同上，注释 docs/164） | 照旧 |
| 过场/影片等（adv eyecatch/movie 分支，`_ => {}`） | 忽略（不跳过影片；真实窗口的跳过仍由 `Click`/`Cancel` 驱动） | 照旧 |

`apps/desktop/tests/input_audit.rs`：`INPUT_EVENT_COVERAGE` 在 `PointerLeave` 与 `Click` 之间新增
`("PointerDown", Status::Partial("仅 map…"))`、`("PointerUp", Status::Partial("仅 map…"))`（168、172 行），
说明仅地图状态机消费、其余界面忽略（仍用 `Click`）。

## 6. 修改文件 / 函数 / 行号（工作区快照，生成时见 `scan_hits.txt`）

| 文件 | 函数 / 位置 | 改动 |
|---|---|---|
| `crates/rt-gfx/src/input.rs` | `InputEvent` 214/225 行 | 新增 `PointerDown{x,y}` / `PointerUp{x,y}`；`Click` 文档改为松开时合成、坐标=按下点 |
| 同上 | `ALL_NAMES` 309 行、`name()` 354/355 行、`samples()` 995/996 行 | 登记两新变体 |
| 同上 | `button_to_input` 809 行 | 无状态单条映射：Left Pressed→`PointerDown`、Left Released→`PointerUp`（视口内；否则 None）；Right Pressed→`PointerCancel` |
| 同上 | `MouseButtonTracker` 862 行、`new` 870、`on_focus_lost` 875、`left_is_down` 880、`on_mouse_input` 885 | 新增逐消息翻译器（按下记录/松开点未裁剪/合成 Click/右键/失焦清） |
| 同上 | tests：`click_uses_game_coords_and_ignores_letterbox`（~1595 行，改写断言）、`left_button_tracker_separates_pointer_down_up_and_keeps_click_for_other_screens`（~1700 行，新增） | 覆盖 视口/黑边/拖出/失焦/无按下松开/PointerUp 先于 Click/右键/中键 |
| `crates/rt-gfx/src/window.rs` | `App.mouse_buttons` 673 行、`App::new` 717 行 | 新字段 + 初始化 |
| 同上 | `App::on_focus_lost` 1177-1181 行 | 清 `mouse_buttons` 未完成按下 |
| 同上 | `WindowEvent::MouseInput` 1476 行起 | 循环 `on_mouse_input` 逐条 `dispatch`（松开两条：`PointerUp`→`Click`） |
| 同上 | test `mouse_input_branch_dispatches_every_event_from_mouse_button_tracker` 2644 行起 | 源文本接线回归（剥空白匹配，接受 rustfmt 换行） |
| `apps/desktop/src/modes/map/mod.rs` | `ImageRect` 193 行起 + `clickable/alpha_hit/pass_through` | 图头 status 位 → 命中语义 |
| 同上 | `AlphaMask` 222/230/247 行；`MapScene.hit_masks` 442 行；`open_with` 602/626-646/751 行 | 1-bit alpha 掩码结构、构建条件、按块着色/换块重建时的缓存 |
| 同上 | `hit_button` 1370 行；`button_index_for_object` 1434 行 | `sub_401F00`：`sprites().rev()` + flags + 掩码 + 100/200/400 反查；移除旧 `HitRect`/`button_hit_rects` 近似 |
| 同上 | `handle` 1452 行（`pointer_follow` 1475；`PointerDown` 1492；`PointerUp` 1497；`Click` 兼容 1504） | 新事件分派；保留 Click 兼容并注明闸门丢弃 |
| 同上 | `pointer_down` 1569 行、`pointer_up` 1596 行（原已存在，M5） | 被新事件实际接通；文档注明真窗口路径 |
| 同上 | 模块头注释 44-56 行；`hit_button` 文档 1358-1369 行 | 更新为 docs/164 的精确语义/真实 flags |
| 同上 | tests：`button_center`（3358 行，改为找命中自身的不透明像素；并行代理 docs/166 也改过此 helper）、若干测试内联几何中心 → `button_center`（bench 2204、pointer test 2491/2512、disabled-block 2656、hover 2720、face 2747、block switch 2781、BLOCK4 2820、m3 2894、tex16 2969、fade gate 3075） | 真实按钮图中心是透明边 → 原版命不中；测试只改「点哪儿」，不改断言语义 |
| 同上 | 新 tests：`alpha_mask_bitset_is_row_major_and_any_nonzero_alpha_is_opaque`（4210 行）、`synthetic_pt_can_click_uses_alpha_mask_blocker_and_passthrough_flags`、`real_map_pt_can_click_header_flags_map_to_hit_semantics`、`real_map_pt_can_click_block_button_hits_only_opaque_pixels` | 合成位图/合成对象计划 + 真数据头 flags + 真数据透明/不透明像素命中；临时 `tmp_*` 探索测试已删除 |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvScene::handle` 地图闸门 4756-4816 行（`Click` 丢弃 4770；`PointerDown` 4773；`PointerUp` 4777；注释 4752-4755、4765-4772） | 地图只收独立按下/松开，丢弃合成 Click |
| 同上 | `map_mode_tests`：新 helper `map_button_point`（23645 行）、`map_left_click`（23669 行）；`exit_1_enters_map…`（~23436 行起）、`real_0220_map_busy…`（2 个 BGM/busy 测试）、`real_0220_map_bgm…` 等 4 个测试的 Click → Down/Up + `tick(0.0)`，几何中心 → `map_button_point` | 保持逐帧 alpha/guard 计数不变（`tick(0.0)` 只跑 poll_manager 不吃淡出毫秒） |
| 同上 | 新 test `adv_map_gate_routes_pointer_down_up_and_drops_synthesized_click`（23768 行起） | 真 AdvScene + 真资产：Click 被丢；按下不确认；拖出取消后重放 Click 不确认；按下 5→拖到 6→松开确认 6（ID 205）并走完淡出 |
| `apps/desktop/src/modes/title/state.rs` | `handle` 4513 行 | 忽略臂扩展 `PointerDown { .. } \| PointerUp { .. } => {}` |
| `apps/desktop/src/modes/interactive.rs` | `handle` 272 行 | 同上 |
| `apps/desktop/tests/input_audit.rs` | `INPUT_EVENT_COVERAGE` 168、172 行 | `PointerDown`/`PointerUp` = `Partial("仅 map…")`（其余界面忽略、仍用 Click） |
| `docs/164-…md` | 本文件 | 结论/证据/实现/行号/测试/未做 |

未触碰：`apps/desktop/tests/behavior_evidence.rs`（台账由 lead 在其提交后按 `scan_hits.txt` 更新；扫描器读 HEAD，
工作区行号漂移不会让它在提交前失败）。

## 7. 测试与变异验证

日志都在 `_tmp/impl-map-exact-click/`。所有命令带 `--offline`。最终工作区（2026-12-19 00:2x）：

| 命令 | 结果 | 日志 |
|---|---|---|
| `cargo test -p rt-gfx --lib --offline` | **154 passed; 0 failed**（新增 tracker 测试 + window 源文本接线测试；旧 `click_uses_…` 改写） | `rtgfx_lib.log` |
| `cargo test -p desktop --bin desktop --offline modes::map::tests` | **33 passed; 0 failed; 1 ignored**（含 4 个新测试） | `map_tests2.log` |
| `cargo test -p desktop --bin desktop --offline modes::adv::map_mode_tests` | **17 passed; 0 failed**（含新闸门测试；4 个旧 Click 测试改为 Down/Up + `tick(0.0)`） | `map_mode_tests.log` |
| `cargo test -p desktop --test input_audit --offline` | **11 passed; 0 failed**（新登记 PointerDown/PointerUp） | `input_audit.log` |
| `cargo test -p desktop --test behavior_evidence --offline` | **21 passed; 0 failed**（只跑不改；扫描器读 HEAD，提交后行号漂移由 lead 按 `scan_hits.txt` 更新台账） | `behavior_evidence.log` |
| `cargo test -p desktop --bin desktop --offline`（全量） | **1525 passed; 1 failed; 9 ignored**（基线 1487/8，其他任务新增了测试）；唯一失败 `modes::adv::param_win_overlay_tests::rewind_to_before_paramwin_reopens_on_replay_and_after_does_not`（adv/mod.rs:20109，**并行代理 param_win 区域**）随后单独重跑 **1 passed**（`recheck_param_win.log`）→ 系并行编辑/测试隔离竞态，与 map 无关；本任务相关的 map/map_mode/rt-gfx/input_audit 全绿 | `full_bin_tests_final.log`、`recheck_param_win.log` |

中途共享工作区被并行任务改到一半时的编译/链接失败（`menu.rs` 字段、`tan.frames` 类型推断、`LNK1104`
链接锁、`Dispatch` alpha 旧二进制等）都曾出现；对应并行代理修好后重跑均通过（`recheck_*.log`），非本任务改动。

### 变异验证（3 项，全部红 → 还原 → 绿）

| # | 变异（临时改一处） | 期望变红的测试 | 实测 | 日志 |
|---|---|---|---|---|
| 1 | `input.rs` `MouseButtonTracker::on_mouse_input` 的 Released 分支不再合成 `Click`（`let _ = press;`） | `input::tests::left_button_tracker_separates_pointer_down_up_and_keeps_click_for_other_screens` | FAILED：`left: [PointerUp { x: 100.0, y: 60.0 }]`，`right: [PointerUp…, Click { x: 100.0, y: 60.0 }]`（input.rs:1719）；还原后该测试 1 passed | `mutate_tracker.log` |
| 2 | `map/mod.rs` `hit_button` 删掉 `if r.alpha_hit { … 掩码 … }` 整段（退化为旧矩形近似） | `synthetic_pt_can_click_uses_alpha_mask_blocker_and_passthrough_flags` + `real_map_pt_can_click_block_button_hits_only_opaque_pixels` | FAILED 2 passed 2 failed：合成测试「按钮 0 在 (3,3) 透明 → 应落到下面按钮 1」；真数据测试「透明像素 (394,62) 在图头矩形内但不得命中按钮 1」；还原后 `pt_can_click` 4 passed | `mutate_alpha_mask.log`、`recheck_after_alpha_restore.log` |
| 3 | `adv/mod.rs` 地图闸门把 `InputEvent::Click` 改回 `m.handle(event)`（旧行为） | `adv_map_gate_routes_pointer_down_up_and_drops_synthesized_click` | FAILED：`Click 不得直接进淡出`，`left: FadeOut`，`right: Armed`（adv/mod.rs:23809，变异后行号）；还原后 1 passed | `mutate_adv_gate_click.log`、`recheck_after_click_restore.log` |

三个变异都证明新测试不是空断言：tracker 不合成 Click、掩码被忽略、闸门重新吃 Click，分别会红。

## 8. `git status -s`

全量输出在 `_tmp/impl-map-exact-click/git_status.txt`（含并行任务在 adv/mod.rs、title/*、tex_cache、
rt-gfx renderer 等处的改动；本任务只改了下表文件，不 commit/stage）。本任务涉及的文件：

```text
 M crates/rt-gfx/src/input.rs
 M crates/rt-gfx/src/window.rs
 M apps/desktop/src/modes/map/mod.rs
 M apps/desktop/src/modes/adv/mod.rs                （地图闸门 + map_mode_tests；同文件还有并行任务改动）
 M apps/desktop/src/modes/interactive.rs             （仅 ignore 臂 1 处）
 M apps/desktop/src/modes/title/state.rs             （仅 ignore 臂 1 处）
 M apps/desktop/tests/input_audit.rs                 （PointerDown/PointerUp 两条 Partial）
?? docs/164-map精确点击命中与真窗口pointer-down-up.md
```

工作区其它 `M`/`??`（adv/menu.rs、title/*、tex_cache.rs、rt-gfx renderer/lib.rs、docs/161..167 等）是并行代理
的改动，不在本任务范围；`git diff --stat` 中 adv/mod.rs、map/mod.rs 的改动是多个任务叠加的。本次未
commit / push / checkout / stash / add，也未启动任何游戏进程。

## 9. 未做 / 边界 / 风险

- `CGTanObj::PtCanClick`（`.tan` 当前帧）未建模：地图数据只有 `.t32`/`.tbm`。
- 对象的旋转/变换 GetRect 差异未建模：地图对象无变换，直接用计划 `(x,y,w,h)`。
- TBM 不查掩码按原版 `CGTbmObj`；若未来 TBM 带 `0x400`，我方仍按「只判矩形」处理（原版同类）。
- alpha 掩码在 `open_with` 时**急切**构建（`Assets` 不可 Clone，场景不长期持有字节缓存）。只对
  `alpha_hit && !TBM && (clickable || !pass_through)` 的图解码（当前约 60-70 张按钮/悬停/换块/地名图）；
  `map::tests` 全套约 16s（含大量真资产测试）。未做惰性/跨场景共享缓存或基准；`bench_map_switch_phase_costs`
  仍是 `#[ignore]`，未在本任务测量打开开销。
- 掩码解码失败（资产损坏/格式不支持）：`eprintln!` 后退化为矩形命中（不 panic）；正常资产不会走到。
- `Click` 在 `MapScene::handle` 里保留兼容 = down+up+poll（直接调用它的旧测试/工具）；真窗口路径经
  `AdvScene` 闸门一定被丢弃。若未来有其它路径直接把 `Click` 送进 `MapScene::handle`，仍会按下即确认——调用方须知。
- 窗口 `MouseButtonTracker` 的 `Click` 坐标取按下点（保持旧行为），因此「按下在空白、拖到按钮上松开」时：
  地图会按 `PointerUp` 的松开点确认该按钮（原版行为）；其它界面收到的 `Click` 仍在按下点（不命中）。两者独立。
- 失焦清按下记录后，地图可能仍停在 `Pressed(4)`；回到窗口后的第一次松开（Release 无 press 记录）会发
  `PointerUp`（无 `Click`），地图按松开点确认/取消并回到 Armed/Released——不会卡死。未做专门真窗口手工验证。
- 未跑：release 构建、真机截图对照/手动真实窗口点击（约束禁止启动游戏进程）；行号以最终工作区为准，
  并行任务（docs/166 等）继续改动 `adv/mod.rs`/`map/mod.rs` 会再漂移，交付前请以 `scan_hits.py` 重生成。

## 附：完整 InputEvent / WindowEvent 新/移行号清单（由 `scan_hits.py` 自动生成）

说明：`[REG]` = 该 `文件:行` 已在 `apps/desktop/tests/behavior_evidence.rs` 登记；`[NEW]` = 未登记（需 lead
在提交后按此表更新台账；扫描器读 HEAD，所以提交前 behavior_evidence 仍绿）。六文件逐行清单见
`_tmp/impl-map-exact-click/scan_hits.txt` 上半部；下面只是「相对 HEAD 发生变化」的 InputEvent/WindowEvent 行。

```text
### 相对 HEAD 45c645b 的 InputEvent::*/WindowEvent::* 行号变化（工作区 vs HEAD）
== apps/desktop/src/modes/adv/mod.rs
  InputEvent::BackTab                        HEAD=4696                         WORK=4797
  InputEvent::BacklogNext                    HEAD=5222                         WORK=5370
  InputEvent::BacklogPrev                    HEAD=5215                         WORK=5363
  InputEvent::Cancel                         HEAD=4681,4738,4835,4868,5091,5987 WORK=4782,4839,4938,5016,5239,6135
  InputEvent::Click                          HEAD=4679,4748,4782,4840,4869,4956,5976,5993,6906,7733 WORK=4770,4849,4883,4950,5017,5104,6124,6141,7080,7913
  InputEvent::Confirm                        HEAD=4630,4680,4868,4962,5986,6097,6889,10497 WORK=4715,4781,5016,5110,6134,6245,7063,10762
  InputEvent::Down                           HEAD=4630,4683,6092,6865,6879     WORK=4715,4784,6240,7039,7053
  InputEvent::Left                           HEAD=4684,6864                    WORK=4785,7038
  InputEvent::PointerCancel                  HEAD=5099                         WORK=5247
  InputEvent::PointerDown                    HEAD=-                            WORK=4773
  InputEvent::PointerLeave                   HEAD=4651,4686,4816,5070,6081,7736 WORK=4736,4787,4917,4988,5218,6229,7916
  InputEvent::PointerMove                    HEAD=4630,4648,4672,4795,5049,5983,6072,6948,7733 WORK=4715,4733,4758,4896,4970,5197,6131,6220,7122,7913
  InputEvent::PointerUp                      HEAD=-                            WORK=4777
  InputEvent::Right                          HEAD=4685,6865                    WORK=4786,7039
  InputEvent::SkipHeld                       HEAD=4662,4700,4758,4778,4845,4876,4967 WORK=4747,4801,4859,4879,4993,5024,5115
  InputEvent::Tab                            HEAD=4692                         WORK=4793
  InputEvent::ToggleAuto                     HEAD=4996                         WORK=5144
  InputEvent::ToggleUi                       HEAD=4868,5000                    WORK=5016,5148
  InputEvent::Up                             HEAD=4630,4682,6085,6864,6869     WORK=4715,4783,6233,7038,7043
  InputEvent::Wheel                          HEAD=5194                         WORK=5342
== apps/desktop/src/modes/map/mod.rs
  InputEvent::BackTab                        HEAD=1369                         WORK=1544
  InputEvent::Cancel                         HEAD=1298,1355                    WORK=1459,1530
  InputEvent::Click                          HEAD=1329                         WORK=1504
  InputEvent::Confirm                        HEAD=1339                         WORK=1514
  InputEvent::Down                           HEAD=1358                         WORK=1533
  InputEvent::Left                           HEAD=1363                         WORK=1538
  InputEvent::PointerDown                    HEAD=-                            WORK=1492
  InputEvent::PointerLeave                   HEAD=1323                         WORK=1498
  InputEvent::PointerMove                    HEAD=1313,1322                    WORK=1478,1489
  InputEvent::PointerUp                      HEAD=-                            WORK=1479,1497
  InputEvent::Right                          HEAD=1358                         WORK=1533
  InputEvent::Tab                            HEAD=1368                         WORK=1543
  InputEvent::Up                             HEAD=1363                         WORK=1538
== apps/desktop/src/modes/interactive.rs
  InputEvent::PointerDown                    HEAD=-                            WORK=272
  InputEvent::PointerUp                      HEAD=-                            WORK=272
== apps/desktop/src/modes/title/state.rs
  InputEvent::BackTab                        HEAD=4439                         WORK=4510
  InputEvent::BacklogNext                    HEAD=4411                         WORK=4482
  InputEvent::BacklogPrev                    HEAD=4411,4413                    WORK=4482,4484
  InputEvent::Cancel                         HEAD=1671,4306,4386               WORK=1671,4379,4457
  InputEvent::Click                          HEAD=1682,4286,4422               WORK=1682,4359,4493
  InputEvent::Confirm                        HEAD=4299,4377                    WORK=4372,4448
  InputEvent::Down                           HEAD=4275,4372                    WORK=4348,4443
  InputEvent::Left                           HEAD=4274,4371                    WORK=4347,4442
  InputEvent::PointerCancel                  HEAD=4401                         WORK=4472
  InputEvent::PointerDown                    HEAD=-                            WORK=4513
  InputEvent::PointerLeave                   HEAD=4285,4421                    WORK=4358,4492
  InputEvent::PointerMove                    HEAD=4277,4420                    WORK=4350,4491
  InputEvent::PointerUp                      HEAD=-                            WORK=4513
  InputEvent::Quit                           HEAD=4437                         WORK=4508
  InputEvent::Right                          HEAD=4275,4372                    WORK=4348,4443
  InputEvent::SkipHeld                       HEAD=1693,4408                    WORK=1693,4479
  InputEvent::Tab                            HEAD=4439                         WORK=4510
  InputEvent::ToggleAuto                     HEAD=4407                         WORK=4478
  InputEvent::ToggleUi                       HEAD=4398                         WORK=4469
  InputEvent::Up                             HEAD=4274,4371                    WORK=4347,4442
  InputEvent::Wheel                          HEAD=4276,4373                    WORK=4349,4444
== crates/rt-gfx/src/input.rs
  InputEvent::BackTab                        HEAD=638                          WORK=673
  InputEvent::BacklogNext                    HEAD=562                          WORK=597
  InputEvent::BacklogPrev                    HEAD=560                          WORK=595
  InputEvent::Cancel                         HEAD=622                          WORK=657
  InputEvent::Click                          HEAD=789                          WORK=923
  InputEvent::Confirm                        HEAD=605                          WORK=640
  InputEvent::Down                           HEAD=589                          WORK=624
  InputEvent::Left                           HEAD=590                          WORK=625
  InputEvent::PointerCancel                  HEAD=801                          WORK=845,928
  InputEvent::PointerDown                    HEAD=-                            WORK=832,904
  InputEvent::PointerUp                      HEAD=-                            WORK=822,918,919
  InputEvent::Right                          HEAD=591                          WORK=626
  InputEvent::SkipHeld                       HEAD=516                          WORK=551
  InputEvent::Tab                            HEAD=597,638                      WORK=632,673
  InputEvent::ToggleAuto                     HEAD=612                          WORK=647
  InputEvent::ToggleUi                       HEAD=608                          WORK=643
  InputEvent::Up                             HEAD=588                          WORK=623
== crates/rt-gfx/src/window.rs
  InputEvent::Cancel                         HEAD=1379                         WORK=1388
  InputEvent::PointerLeave                   HEAD=1464                         WORK=1473
  InputEvent::PointerMove                    HEAD=1087                         WORK=1093
  InputEvent::Quit                           HEAD=1383,1415                    WORK=1392,1424
  InputEvent::Wheel                          HEAD=1480                         WORK=1493
  WindowEvent::CloseRequested                HEAD=1413                         WORK=1422
  WindowEvent::CursorEntered                 HEAD=1446                         WORK=1455
  WindowEvent::CursorLeft                    HEAD=1454                         WORK=1463
  WindowEvent::CursorMoved                   HEAD=1432                         WORK=1441
  WindowEvent::Focused                       HEAD=1423                         WORK=1432
  WindowEvent::KeyboardInput                 HEAD=1419                         WORK=1428
  WindowEvent::ModifiersChanged              HEAD=1429                         WORK=1438
  WindowEvent::MouseInput                    HEAD=1467                         WORK=1476
  WindowEvent::MouseWheel                    HEAD=1475                         WORK=1488
  WindowEvent::Occluded                      HEAD=1504                         WORK=1517
  WindowEvent::RedrawRequested               HEAD=1510                         WORK=1523
  WindowEvent::Resized                       HEAD=1484                         WORK=1497
```
