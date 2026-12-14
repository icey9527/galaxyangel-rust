# 切场时序与 `.prm` 全屏遮罩取证

> 本文汇总 2026-12-13 两轮逆向的结论，供代码注释引用。
> 每条结论都带地址；`[推断]` 已单独标注。
> 详细的逐指令记录见 `docs/re_map/切场窗口显隐时序.md` 与
> `_tmp/rev-prm-overlay/SPEC-prm.md`（临时目录，不入库）。

## 0. 符号索引（代码注释引用的 `sub_xxxx` 必须能在本文找到）

| 符号 | 地址 | 职责 |
|---|---|---|
| `sub_421D00` | `0x00421D00` | **每帧唯一的脚本取指入口**（xref 全库仅 `0x42B93C` 一处）；内部是无上限 `while(1)` 取行循环，回边 `0x421EFE → 0x421DE6` |
| `sub_420A00` | `0x00420A00` | `\` 指令 37 路分派（跳转表 `0x420E1C`），返回**状态码** |
| `sub_41F460` | `0x0041F460` | `\SceneChg` opcode handler（7 个 int 参数） |
| `sub_424010` | `0x00424010` | 切场**第一段＝淡出**：`sub_423FF0(2)`、`0x42404D sub_427AA0(600)`、`0x424057 SetEffect(1)` |
| `sub_424070` | `0x00424070` | 切场**第二段＝换图**：守卫 `0x424082`/`0x424088` 要求 `adv+308 ∈ {1,3}`；换 BG/PLACE/立绘，`0x42433C` 清槽藏窗，`0x424401/0x42440B` 起淡入 |
| `sub_424420` | `0x00424420` | **淡出完成回调**（`18501` = `RAT_EFFECT_FINISHED` handler）；`0x424431` 把 `adv+308` 置 **3**，解除淡出期的脚本停住 |
| `sub_425370` | `0x00425370` | **清文字 + 藏窗口**：`0x42537A` 写 `adv+9677 = a2`；`0x42540B` 清 17 槽 / `0x4253CA` 清 3 槽；`0x425460 sub_427480(this,1)`（清字与藏窗是同一次调用） |
| `sub_427480` | `0x00427480` | **ADV 窗口显隐的唯一计算点**（A 组 `+9716` / B 组 `+9744` 互斥，判据 `adv+9676`；显值 `v23 = a2 ? adv+9677 : 0`） |
| `sub_427660` | `0x00427660` | 切场子状态机；`0x4276BB` case 1 → `sub_424010`，`0x4276CD` case 9 → `sub_424530` 填文本槽 |
| `sub_429C40` | `0x00429C40` | `SetEffect` 的真正落地：第 1 参数 `0`=淡出 / `1`=淡入，第 2 参数时长，第 3 参数白场 |
| `sub_427AA0` | `0x00427AA0` | 时长钳制：config `+0x08` 为 0 ⇒ 返 1；**Ctrl 按住 ⇒ 返 1**；`a2<=1` ⇒ 返 1 |
| `sub_410BE0` | `0x00410BE0` | **不是** ADV 的 UI 总开关（`docs/10` §11 已订正）：全文仅 3 处调用，`CGMan` 在 `+12` ⇒ class A（`map`/舰内游走） |

### `.prm` 相关（`Iks2DGrp.dll`）

| 符号 | 地址 | 职责 |
|---|---|---|
| `CPRMObj::Open` | `0x62091970` | 解析 `.prm`：magic `"PRM "`、`+0x04` state、`+0x0C` 常量色、`+0x10` primType（实测恒 5 = `D3DPT_TRIANGLESTRIP`）、`+0x14` 顶点数、`+0x18` rect、`+0x28` 顶点 |
| `CPRMObj::Update` | `0x62091A80` | `0x62091AB9 test al,0x30` 在 `+0x4C`（`.rat` 关键帧动画色）与 `+0x78`（`.prm` 常量色）之间二选一；`0x62091B53` 把颜色写进顶点 `+0x10` |
| `CGObj::Render` | `0x6208DBA0` | `.prm` **没有自己的 Render**（vtable `+0x38` = `0x62091720` → `jmp`）。无 depth test，纯提交顺序；可见性只有 `flags&1`（隐藏）与 `flags&0x1000`（未打开）两个闸门，**没有 effect 阶段闸门** |
| `CGObj::SetEffect` | `0x6208E2C0` | `0x6208E2CF` 置 `0x10`、`0x6208E30C` 清 `0x10`（`0x10` = 动画 diffuse 通道使能，**不是**可见性开关） |
| `CGObj::Update` | `0x6208E910` | `0x6208E91A test al,0x10` ⇒ `0x10` 是 alpha 斜坡时间轴的总使能 |

## 1. 切场四段的原版顺序

`transition ∈ {1,2}`（黑/白场，415/1306 次）：

```text
t=0      起 600ms 淡出 SetEffect(1)         0x424057（sub_429C40(0, 600, white)）
         旧旁白框 + 旧文字跟着一起淡黑；adv+308 = 2 ⇒ 脚本停住
t=600    淡出完 → adv+308 = 3               0x424431（sub_424420 内）
         换 BG（0x42418F/0x424353）、PLACE、名条（0x424371）、立绘（0x424377）
   ★     清 17/3 槽 + adv+9677 = 0 + 藏 A/B 两组窗口（同一次调用）
                                            0x42433C → 0x42537A / 0x42540B / 0x425460
         起 600ms 淡入 SetEffect(2)          0x424401 / 0x42440B；adv+308 = 4
t=1200   adv+308 = 0，脚本续跑 → 下一文本块 → 填槽 → adv+9677 = 1
                                            0x424630 / 0x42469D / 0x42473F
         再算一次显隐 ⇒ 框 + 字同帧出现       0x42495F
```

**关键**：`sub_424070` 的守卫（`0x424082`/`0x424088`）要求 `adv+308 ∈ {1,3}`，
而淡出期是 `2`、淡入期是 `4` ⇒ **两段淡变期间脚本取不到指**。
（我方 `adv_driver.rs` 曾有一段注释写「`\SceneChg` 不阻塞、`sub_424070` 在同一引擎帧里换图」，
**已被本轮推翻**。）

`transition == 3`（瞬切，891/1306 次，主流）：

```text
同一帧：0x424060 adv+308=1（不做任何特效）
        → 开图 → 0x42433C 清槽藏窗
        → 0x42439C 强制 adv+9677 = 1     ← 空框立刻回来，玩家看不到框消失
        → 0x4243B4 再算显隐
```

## 2. 窗口显隐判据是**锁存位** `adv+9677`，不是「本屏有没有字」

`adv+9677` 全程序只有 5 处写（2026-12-14 补上被漏掉的码 6 写点）：

| 值 | 地址 | 时机 |
|---|---|---|
| `0` | `0x42537A` | `sub_425370(0)`：切场清字 + 藏窗 |
| `1` | `0x42439C` | 瞬切（`transition == 3`）**无条件**强制置位 |
| `1` | `0x424630` / `0x42469D` / `0x42473F` | 任一文本槽有字 |
| `0` | `0x427719` | **码 6 = `\gFade(1,…)`（淡入）**：`mov byte [ebp+0x25CD],0` **无条件清 0** |
| 自身 | `0x4276E6` | **码 26 = `\FontClear`**：`sub_425370([+0x25CD])` **透传**，不改值 |

> ⚠ 本轮纠正：`0x4276DD`/`0x4276E6` 那段 body 属于**码 26 `\FontClear`**，
> 不是 `\gFade` 的子命令。`\gFade` 的子命令码取自**第 1 个参数**：
> `\gFade(0,…)` = 码 5（`0x427768`，**不清**锁存）、`\gFade(1,…)` = 码 6
> （`0x427715`，`0x427719` **清 0**）。也就是说**淡出不藏框、淡入藏框**。

显隐分组（`sub_427480`）：A 组 `+9716`（`TALK_WIN` / `FACE_WIN` / name / 3 行）、
B 组 `+9744`（`TELOP_WIN` + 17 行）。两组**互斥**，判据 `adv+9676`；
显值 `v23 = (a2 ? adv+9677 : 0)`（`0x427583`–`0x427593`），再被 `adv+0xF14C` 二次闸门
（`0x4275B3`；构造函数 `0x422444`/`0x423469` 初始化成 1）。

## 3. `.prm` 是**必须画**的全屏实色图元

我方曾判定「`.prm` 不是贴图，在真实渲染里本来就不会产出四边形」（`crates/rt-rat-scene/src/plan.rs`），
**这条是错的**。原版 `CPRMObj` 是 `D3DPT_TRIANGLESTRIP` 全屏纯色图元，
承载**全部**黑场淡入/淡出（TITLE 从黑浮现、ALBUM 揭开黑底、MENU 压暗背景、CONFIG 黑底板）。

- 几何 **640×480 写死在文件里**（`rect` + 4 个顶点各写一遍），不取屏幕尺寸
- 颜色 = 该 tick 的 `.rat` 关键帧 `diffuse`（`AARRGGBB`，**顶点色**，不再乘全局 alpha）
- 混合：`DESTBLEND = flags&2 ? ONE : INVSRCALPHA`（`0x6208DCxx`，状态号 20）
- 106/106 个 `.prm` 的 `.rat` state 都是 `0x3010` ⇒ 永远走关键帧色；
  `+0x0C` 的常量色（`0x7FFFFFFF`）在发行数据里**永不生效**
- `poeff09.prm`（CONFIG）是 **obj0 的黑底板**，不是误画出来的遮罩
- **`+0x08` 就是绘制优先级**（见 §3.1）—— 不是「辅助字段」，也不是对象下标

### 3.1 `.prm` 的绘制顺序 = 文件头 `+0x08` 升序（2026-12-14 补，机器码）

| 环节 | 机器码 | 事实 |
|---|---|---|
| 打开 | `CPRMObj::Open` `0x62091970` | `this->right |= *(v5+4)`（`+0x08` flags）；**`this->bottom = *(v5+8)`**（`+0x0C`）；`this` 是 `tagRECT*`，`right`=`+0x08`、`bottom`=`+0x0C` |
| 容器 | 红黑树（节点 0x14 字节，键 = `CGObj*`） | 比较器 `sub_6208BC20`：先比 `+0x0C`，再比 `+0x2C`，最后比对象指针 |
| 绘制 | `sub_6208DA00` | 从 `_Myhead->left` 起**按树中序**走，对每个对象调 vtable `+0x38`（`CGObj::Render` `0x6208DBA0`，无 depth test） |

⇒ 原版**按优先级升序**绘制，`.prm` 的优先级来自**文件头 `+0x08`**
（`fmt-prm` 里目前叫 `aux`，实为 CGObj 的 `+0x0C`）。

实测值（直接读容器）：`pqeff00.prm`=`0xE000` < `pqbase.t32`=`0xE002` < `pqbtn00.t32`=`0xE100`；
`pteff01.prm`=`0x8200`，而 `ptbase.tbm`=`0x8000`、`pteff03.t32`=`0x8108`、`ptbtn00.t32`=`0x8110`
—— **TITLE 的加法白光优先级比按钮高**，所以它排在按钮之上。这不是我们的 bug：
按上表机器码，原版也这样排；而且两者在时间轴上**从不共存**
（白光 `t>=50` 已淡到 A=0，按钮 `t>=51` 才亮）。

~~「按对象列表下标绘制（obj0 最底）」~~ 这条旧结论**已撤回**：它与
`sub_6208BC20` / `sub_6208DA00` 的树序绘制矛盾；发行数据里它之所以看起来成立，
是因为同一张 `.rat` 内各贴图头部的 `0x08` 恰好随下标单调递增。

## 4. 我方实现对照

| 原版 | 我方 | 状态 |
|---|---|---|
| 切场淡出 600ms → 换图 → 淡入 600ms，两段期脚本停住 | `SceneFadeOut/SceneFadeIn` + `SceneSwap` 独立状态机 | ✅ 已实现（未做真机画面验收） |
| 窗口显隐 = 锁存位 `adv+9677` | `AdvScene::text_latched` | ✅ 已实现 |
| `.prm` 产出全屏实色图元、颜色跟关键帧 | `crates/fmt-prm` + `PrmTable` + `SceneQuad::solid` → `SpriteDraw::solid` | ✅ **已接线**（`modes::collect_prms`；`title/state.rs` / `minimal.rs` / `adv/menu.rs` 三处绘制路径） |
| 按优先级（`+0x08`）升序绘制 | `title/state.rs` 按「`.rat` 关键帧/贴图头 `0x08`」升序，`.prm` 的 `+0x08` 由 `modes::collect_prms` 录进 `priorities` | ✅ 与 §3.1 一致 |

接线后的单测（`cargo test -p desktop --bin desktop`）：
`prm_color_follows_the_real_rat_keyframes`（逐 tick 断言 `pqeff00.prm` 的
`0x00→0x7F→0x7F→0x1F→0x00`）、`prm_enters_the_sprite_list_even_without_a_texture_handle`、
`title_additive_prm_flash_keeps_its_additive_blend`、
`prm_draw_order_follows_the_priority_field`、
`menu_mask_is_submitted_as_a_keyframed_solid_quad`、
`prm_mask_follows_the_real_keyframes_in_the_minimal_stage`。

## 5. 未验证 / 查不到

- **真机画面验收**：两轮都没有做（本任务禁止启动任何游戏进程）。四段验收清单在
  `_tmp/impl-scene-fade/验收清单.md`。
- `sub_429C40` 的淡出起点是否真的取「当前遮罩 alpha」：**未逆到**，我方按此实现并标注为约定。
- `sub_424420` 内部除了 `0x424431` 之外的分支未逐条核对。
- `sub_62095B70` 如何把 `.rat` 记录的 state OR 进子对象 `+0x08`：只到调用点，内部未核。
- `CGObj+0x2C`（比较器第二关键字）的语义**未核**：我方没有对应字段，同优先级时按
  「提交顺序」而不是「对象指针大小」排 —— 这是**约定**，不是机器码结论。
  发行数据里同优先级的情况极少，且指针大小通常随分配顺序增长，两者通常一致。
- `CPRMObj::Open` 里 `+0x08 → CGObj+0x0C` 是**赋值**（`this->bottom = *(v5+8)`）而不是 OR
  —— 所以 `.prm` 的优先级完全由文件决定，与 `.rat` 的 `priority` 无关（TITLE 是
  `0x8200` vs `0x8202`，数值接近但不是同一个数）。
- 未做真机截图验收（本任务禁止启动游戏进程），全部结论来自机器码 + 单测。

## 6. ALBUM（鉴赏）退场：切换点必须取「联动层最大 fade_out」

ALBUM 由三层 `.rat` 叠成，`fade_out` 各不相同：

| 层 | `.rat` | `fade_in` | `fade_out` |
|---|---|---|---|
| 角色卡主场景 | `pxscr02.rat` | 55 | **70** |
| 底部栏 | `pxscr00.rat` | 55 | **105** |
| 全屏黑场遮罩 | `pxscr01.rat`（内含 `pxeff00.prm`） | 55 | **105** |

原版退出：按钮 `200` → `0x40B44C cmp edi,0xc8` → `0x40B47F call 0x40B1C0`；
`0x40B1C0` 对 `CGMan+0x14` 里**每个对象句柄逐个** `SetEffect(obj, 2, 0, 0, 0)`
（循环体 `0x40B1E8..0x40B1FD`：`push 0/0/0/2/句柄` → `call [0x4D30B8]`）
⇒ **每层按自己的 `fade_out` 播，界面切换必须等最慢的那层**。
`0x40B1C0` 全 EXE 只有 `0x40B47F` 一个调用点（pefile 扫 `E8` 确认），
所以「页内换图不该带联动层」这条分组判据有依据。

**我方原来的错**：切换点取主场景自己的 `fade_out_target`（70），
而遮罩要与主场景共用 `self.tick` ⇒ 切场那一帧遮罩黑度只有 t=70 的约 **27%**，
接着标题从 tick=0（`pteff01` α=FF）起 ⇒ 玩家看到「还没淡完就硬切到全黑」。

**修法**：`SceneState::exit_fade_tick()` 取 `max(主场景, 底栏, 遮罩)`，
且仅在「正在离开鉴赏」且底栏可见时生效；页内换图、单层界面（TITLE/CONFIG/SAVELOAD/DIALOG/minimal）
均保持原行为。三处判据（`advance_by` 上限、`pending_exit` 门禁、换场门禁）统一走它。

入场侧核查：本实现每层各自 tick 到自己的 `rest_tick`，**没有共享切换点**；
ALBUM 三层 `fade_in` 同为 55（分类页 52/48，遮罩在 t=15 已全透明），
取 max 的可见差异为 0，故入场侧不改。

## 7. 按钮管理器禁用/启用（入场期屏蔽点击）

原版入场期「点了没反应」不是靠界面自己判，而是**引擎级摘掉按钮管理器里的链**：

| 符号 | 地址 | 职责 |
|---|---|---|
| `sub_62092F60` | `0x62092F60` | 按钮管理器开关总入口；实参 `0`=禁用、`1`=启用 |
| `sub_62093AE0` | `0x62093AE0` | 禁用路径：按控件摘链 |
| `sub_62092E20` | `0x62092E20` | 禁用路径：清焦点 / 摘链的另一半 |
| `sub_62092D50` | `0x62092D50` | 启用路径：把控件挂回链 |
| `sub_620932A0` | `0x620932A0` | 启用路径：恢复焦点能力的另一半 |

调用链：

```text
CGRatObj::Open 0x620942D0
  0x62094767..0x6209477F  push 0x4 / push 1 / call [eax+0x14]   ; 自动 SetEffect(this,1,0,0,0,0)
SetEffect(1) 分支 …
  0x6209481F..0x62094848  and 0xFFFFFFE7 / or 3 / [+0xA0]=0 / push 0
                          → call 0x62092F60（ecx = [esi+0x88] 按钮管理器）  ; 禁用
CGRatObj::Update …
  0x62094BB5..0x62094BD2  判 tick+step >= [esi+0x98]（.rat 头 +0x0C = fade_in）
  0x62094D11 push 1 / 0x62094D16 call 0x62092F60                            ; 启用
  0x62094D44 PostMessageA(0x4845)
```

**退场是另一个调用点**（`0x620947B0` 第二分支：tick 跳到 `fade_in`、`or 0x10`、
`push 0` → 再禁一次）—— 所以实现里入场门与退场门是**两道独立判据**，
不能合并成一个模糊的 `busy`。

我方对应：`apps/desktop/src/modes/title/anim.rs::entrance_in_progress`
（`play_anims && tick < rest_tick`），在 `click_button` / `confirm` /
`pointer_move` / `select` 四个调用点各判一次；终点取各界面主 `.rat` 的 `fade_in`
（CONFIG 27 / ALBUM 55、分类页 52·48 / SAVELOAD 17 / DIALOG 12 / TITLE 59）。
TITLE 的 59 是既有 `TITLE_REST_TICK` 特判，比原版 `fade_in=60` 早一帧（约 16ms），
**已知偏差，不是机器码依据**。

## 8. `\gFade` 子命令码取自**第 1 个参数**（纠正常见误读）

| 脚本 | 子命令码 | body | 对 `adv+9677`（锁存位） |
|---|---|---|---|
| `\gFade(0,…)` | **5** | `0x427768` | **不清** |
| `\gFade(1,…)` | **6** | `0x427715` | **`0x427719 mov byte [ebp+0x25CD],0` 无条件清 0** |
| `\gFade(2,…)` | — | — | 语法错误：`0x420B05 cmp eax,0` / `0x420B15 cmp eax,1` / `jne 0x420E0E` |

参数解析 `sub_41F520`：`0x41F524 call 0x41F370`（模式 int）→ `0x41F53B`（颜色 int）
→ `0x41F555 call 0x41F350`（秒，float，`×10` 存成 100ms 单位）→ `__ftol`；
模式 0 写 `interp+0x2E40`（→`adv+0x218`）、模式 1 写 `interp+0x2E3C`（→`adv+0x214`）。

⚠ **`0x4276E6` 不是子命令 6**：它是**码 26 `\FontClear`**（body `0x4276DD`），
`sub_425370([+0x25CD])` 把锁存位**原样写回**（不改）。旧文档把它记成「`\gFade` case 6 透传」
是错的，据此推理会得到反向结论。

`adv+0x25CD` 的全部 10 个写点：
`0x4222F1` / `0x423293` / `0x42439A`(=1) / `0x42462E` / `0x42469B` / `0x42473D`(全 =1) /
`0x42537A`(=参数) / **`0x427719`(=0)** / `0x42A470` / `0x42A85C`。

### 关键词 → 子命令码（37 项关键字表 `0x4E26F4`，跳表 `0x420E1C`）

只有下列关键字会走 `sub_427660` 的分派；码表见 `0x427A30`：

| 码 | 关键字 / body |
|---|---|
| 1 | `\SceneChg(` → `0x424010`（第 2 段 `0x42433C` 才 `sub_425370(0)` 清） |
| 2 | `\gFlash(` → `sub_429660` |
| 3 | `\gShakeStart(` → `sub_429450` |
| 4 | `\gShakeOff` → `sub_4295D0`（返回 0） |
| 5 / 6 | `\gFade(0/1,…)`（见上表） |
| 7 | `\bMove(` → `sub_429950` |
| 8 | `\gCut(` → `sub_429930`（写 `adv+0xF14C`） |
| 9 | `\`+GBK`0x81A4` → `sub_424530`（@ 文本块填槽，置锁存 1） |
| 10 | `\FontSize(` → `sub_427B50` |
| 13 | `\Movie(` → `sub_429E90`（`0x429EC1 call 0x425370(0)` **清**） |
| 14 | `\SelStart` → `0x4276F6` + `sub_427B70` |
| 15 | `\Exit(` → `0x4278CF`（inline，返回 0） |
| 16 | `\ItemWin(` → `sub_428B80` |
| 17 | `\Face(` → `0x4277B0`（inline） |
| 19 | `\ParamWin` → `sub_428FF0`（`0x42901D call 0x425370(0)` **清**） |
| 22 | `\RatShow(` → `sub_429F20` |
| 23 | `\RatClear(` → `sub_42A140` |
| 24 | `\RatWait(` → `sub_42A1E0` |
| 25 | `\Chapter(` → `sub_429070`（`0x42909D call 0x425370(0)` **清**） |
| 26 | `\FontClear` → `0x4276DD`（透传自身） |
| 27 | `\SaveEnable(` → `0x427974` |
| 11/12/21/28..98 | 无关键字，`0x4279BF` no-op；99 = EOF 哨兵 |

**清锁存位的只有码 6 / 13 / 19 / 25**（外加 `\SceneChg` 的换图段 `0x42433C`）。
其余一律**不许**清 —— 一刀切会把该显示文字的演出也藏掉。

### 8.1 符号名对照（供代码注释引用）

- `sub_427715` = `0x427715`，`\gFade` 码 6 的 body：首条即 `0x427719 mov byte [ebp+0x25CD],0`
- `sub_427660` = `0x427660`，`\gFade` 总 handler（唯一调用点 `0x42358F`，状态 1 分支）
- `sub_41F520` = `sub_41F520`，`\gFade` 三参解析（模式 / 颜色 / 秒）
- `sub_425370` = `0x425370`，清文字槽 + 写锁存位（参数即新锁存值）
- `sub_4276DD` = `0x4276DD`，码 26 `\FontClear` body（`0x4276E6` 在其中）

## 9. 我方接线（2026-12-14）：码 6 已实现，码 13/19/25 **故意不接**

### 9.1 码 6 `\gFade(1,…)` ⇒ 清锁存位

| 环节 | 实现 |
|---|---|
| 驱动层记账 | `adv_driver::AdvState::text_clear_seq: u64`，在 `Action::GFade` 分支里 `fade_in == true` 时 `wrapping_add(1)` |
| 表现层落地 | `modes::adv::AdvScene::sync_text_clear_latch()`：序号变了 ⇒ `text_latched = false`（等价于 `0x427719` + 紧跟的 `sub_427480(1)` 重算） |
| 调用点 | `apply_advance()` 开头（紧跟 `sync_scene_chg_latch()`）+ `tick()` 里一次幂等兜底 |

**为什么调用点在 `apply_advance()` 而不是只放 `tick()`**：`skip_transitions`
（"关闭动画"）下 `\gFade` 的阻塞被折成 1 ms，`apply_advance` 的 `Transition`
分支会**递归**接着取指 —— 同一次 `advance()` 里「码 6 清 0」与「下一条 `@`
块置 1」相继发生。原版清 0 是码 6 body 的**首条**指令（`0x427719`），所以
顺序必须是「先清后填」；拖到下一帧 `tick()` 才清会把刚到的台词抹掉
（空白对话框，且下一块文字到达前不恢复）。回归钉子：
`gfade_clear_happens_before_the_next_text_block_in_the_same_advance`。

**`text_seen` 有意不伪造**：它的唯一消费者是 `sync_scene_chg_latch` 里
「瞬切是否强制摆空框」那一行（`0x42439C` 的已登记表现层分歧）。锁存位为真时
`text_seen` 必然已经为真（`begin_page` 同帧置位），所以在这一步置 `true`
只可能让那条分歧**提前失效** —— 开局 `0110.scn` 的
`\SceneChg(3,…)` + `\gfade(1,0,5.0)` 之后再来一次瞬切就会摆出空 `TALK_WIN`。

### 9.2 码 19 / 25 / 13 为什么**不**接

| 码 | 原版 | 我方现状 | 结论 |
|---|---|---|---|
| 19 `\ParamWin` | `0x42901D call 0x425370(0)` 清 | `Action::ParamWin` 只 `side_effects += 1`，**参数窗一个像素都没实现** | **不接**：清了就是「对话框没了 + 参数窗也不存在」的空白屏 |
| 25 `\Chapter` | `0x42909D call 0x425370(0)` 清 | 只写 `AdvState::chapter_title`；`modes/chaptertitle.rs::windowed_chaptertitle` 仍是 `#[allow(dead_code)]`，ADV 侧没有任何 `SceneRequest` 发出去 | **不接**：章节卡没接线，清了同样是一片空白 |
| 13 `\Movie` | `0x429EC1 call 0x425370(0)` 清，然后挂起 ADV 播片 | **故意不实现 MPEG 解码**（`docs/94`）；只报到 `Advance::Movie` | **不接**：清了会得到「黑屏且没有影片」，比现状（留住上一屏）更糟 |

三处的取舍都写在 `adv_driver.rs` 对应分支的注释里。将来补上参数窗 / 章节卡 /
影片解码时，各加一行 `text_clear_seq += 1` 即可，表现层不用改。

### 9.3 `SetEffect` 的第一个实参到底是什么意思（顺带澄清）

码 6 的 body 是 `push 0 / push ms / push 1 / call 0x429c40`，即
`sub_429C40(a1 = 1, ms, a3 = 0)`；码 5 是 `a1 = 0`。**`a1` 不是效果编号本身**，
它在 `0x429E23`–`0x429E3A` 被换算成效果类型：

```asm
00429E23  mov  dl, byte ptr [esp + 0x48]   ; a1
00429E2E  test dl, dl
00429E37  setne cl
00429E3A  inc  ecx                          ; a1 == 0 ⇒ 1（淡出）；a1 != 0 ⇒ 2（淡入）
```

交叉验证：`\SceneChg` 的**淡出**半程（`adv+308 = 2`）传 `a1 = 0`
（`0x424053 push 0` / `0x424057 call`），**淡入**半程（`adv+308 = 4`）传 `a1 = 1`
（`0x424407 push 1` / `0x42440B call`）。⇒ **`a1 = 0` 淡出、`a1 = 1` 淡入**。

所以 `adv_driver::Action::GFade::fade_in`（`arg0 != 0`）这个字段名**方向是对的**
（`\gFade(1,…)` = 淡入 = 遮罩从全黑退去），把码 6 读成 "SetEffect(1) ⇒ 淡出到黑"
是把**第一个实参**和**换算后的效果类型号**混为一谈了。

