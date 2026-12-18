# 147 — 舰内游走（`map`）M4：PMBASE 红网格解码 + 淡变相位 + Tab/Shift+Tab

> 基线 **HEAD = `a07a4f1`**（工作区未提交；其它并行代理同时在改 `adv/mod.rs`、`title/*`、`adv_driver.rs`、`rt-vm` 等）。
> 写作用域：`apps/desktop/src/modes/map/*`、`modes/adv/mod.rs`（地图闸门/`tick` 地图分支/`map_mode_tests`）、
> `crates/rt-gfx/src/{input,window}.rs`、`apps/desktop/tests/input_audit.rs`、本文档；
> 另因 `InputEvent` 新增变体的**穷尽匹配**补了 2 行：`modes/interactive.rs:269`、`modes/title/state.rs:4412`（各 1 个 ignore 臂 + 注释）。
> **未启动任何游戏进程**、未 commit/push/checkout/stash/add；`docs/143 §7` 里没做的见 §7。
> 临时文件/日志/备份：`_tmp/impl-map-m4-fade-tab/`（`PMBASE_rgb555.png`、`PMBASE.TBM.bin`、`map_mod.backup.rs`、`rtgfx_input.backup.rs`、`test_*.log`、`scan_hits.txt`）。

## 0. 一句话结论

1. **用户 18:3x 截图「我方少红色网格」根因不是漏画/层序/混合，而是 TBM16 解码布局**：`PMBASE.TBM` 是 `TBM ` + `colorBits=16`（640×480、prio 256、`MAP:BASE`）；`fmt_image::Surface::decode` 的编译期默认特征 `tbm16-a1r5g5b5` 把 bit15 当 alpha，真图上 **305303 / 307200 像素 alpha=0** → 红网格/星云几乎整层透明，只剩 `PMPBASE0.T32`（prio 272）的暗星野。实测布局是 `Tbm16Layout::Rgb555`（全不透明、无 alpha）→ 地图内 `decode_map_surface()` 显式 `decode_with(Rgb555)`；并把 `upload_if_needed` 的 `.ok()?` 静默跳过改成打印原因。**未改 `fmt-image`/`Cargo.toml`（不在本轮写域）→ 建议主程另开全局：默认 feature 改 `tbm16-rgb555` 或所有 TBM 调用走 `decode_with`。**
2. **淡变相位按机器码实现**：不是黑幕、不是 `.prm`，是**所有对象的 alpha 线性淡变 100ms**（`sub_4121F0(100)`；配置关闭时 1ms）。进场 `FadeIn 100ms` → `Armed`（此时才收输入、才画文字层）；确认后 `FadeOut 100ms` → `Dispatch` 下一帧 `sub_4110C0`：事件才给 `Selected`，换块则重建并**再次淡入 100ms**。`dt=0` 不推进、单帧 `dt` 上限 17ms（≥6 帧）。
3. **Tab / Shift+Tab 真窗口**：`rt-gfx::InputEvent` 加 `Tab` / `BackTab`；`key_to_input` 把物理 `KeyCode::Tab` → `Tab`（Released 边沿，repeat 丢弃）；`window.rs` 用 `WindowEvent::ModifiersChanged` 跟踪 `ModifiersState`，Shift 按住时 `apply_modifiers(Tab, true) → BackTab`；`AdvScene::handle` 地图闸门新增两臂；`MapScene::handle` 中新变体 → `handle_tab(false/true)`。其它模式对 Tab/BackTab：未定义 → 忽略（`_ =>` 或补的空臂）。
4. 未做：按钮 `&0x40` / `&0x80` / 按下态 4–6 中间态 / 点击悬停音；Esc→`start_map` 失败回退新测；`4417` auto 分支与 200ms 定时；`*(game+776)+8==0` 的 1ms 配置分支。见 §7。

---

## 1. PMBASE.TBM 红网格（用户 18:3x 截图，最高优先级）

### 1.1 真数据取证

* `_tmp/impl-map-m4-fade-tab/probe_pmbase.py`：`iidx_dump.find_file('PMBASE.TBM')` → `D:\ga\Dat\gadat032.pak` idx 1837、offset 28024100、size **174878**。
* 头（`buf[:0x40]`）：`54 42 4d 20` = `TBM `；`status=0x01000000`、`prio=256`、pos `(0,0)`、`w=640 h=480`、`parts=1`；`+0x20` `colorBits=16`、`+0x24` reserved=0；`+0x28` 偏移表 `[0x2c]`；tile 头 `(0,0,640,480)`、pitch `(640*2+3)&~3 = 1280`、像素 `1280*480 = 614400 = 174878-44-16-0x18?`（脚本核对 `need=614400 have=614400`，结构吻合）。
* 两种布局解同一份像素（`_tmp/impl-map-m4-fade-tab/decode_pmbase.py`）：

| 布局 | 公式 | 全透明像素 (A=0) | 红色网格像素 (R>G+30 且 R>B+30 且 R>60) | 看 `_tmp/impl-map-m4-fade-tab/PMBASE_*.png` |
|---|---|---|---|---|
| `A1R5G5B5`（`Surface::decode` 默认） | A=bit15，R=15..11，G=10..6，B=5..1 | **305303 / 307200 (99.4%)** | 13061（但大部分被 A=0 透明掉） | 只有亮星/星云残片，红网格不可见 |
| `X1R5G5B5` | R=14..10，G=9..5，B=4..0 | 0 | 42478（跨通道，色错） | 偏亮偏色，不是原图 |
| **`Rgb555`（实测正确）** | **R=15..11，G=10..6，B=4..0（bit5 恒 0），无 alpha** | **0** | **11466** | **红色斜网格 + 星云 + 星野，与用户右侧原版截图背景一致** |

* 样例像素（Rgb555 RGBA）：`(0,0)=(57,0,16,255)`、`(10,10)=(8,8,8,255)`、`(320,240)=(8,8,8,255)`、`(600,460)=(74,99,140,255)`。
* `Rgb555` 就是 `crates/fmt-image/src/pixels.rs` 的 `Tbm16Layout::Rgb555`（其文档已写：421 张图 7158 万像素实测 bit5 恒 0、bit15 属 R 不属 alpha），但 `fmt-image/Cargo.toml` 的 `default = ["tbm16-a1r5g5b5"]` 仍把默认钉在 A1R5G5B5。

### 1.2 为什么我方画面变成了「只有暗星野」

* `0x40ED80`：`MAP:BASE` = `PMBASE.TBM` 用 `CGMan::OpenGObj(..., 0)` 打开，存 `this+4692`（伪 C 12138-12139；它就是淡变哨兵对象，见 §2）；`BLOCK:BASE1` = `PMPBASE0..3.T32`（T32 32bpp）prio 272。M3 计划顺序正确：`PMBASE.TBM(256) → PMPBASE0.T32(272) → pmflr00.t32(800) …`（`real_map_m3_base_layers_priorities_and_additive_hover_follow_headers` 仍过）。
* 旧 `upload_if_needed`：`assets.read_path(name).ok()?` + `fmt_image::Surface::decode(&bytes).ok()?` + `renderer.upload(&surface)`。PMBASE 解码「成功」但得到 99.4% 透明的表面 → 上传后画出来几乎看不见，只剩上层 PMPBASE0 的暗星。**不是** `sprites()` 漏项、**不是** 被盖住、**不是** 加法混合。
* 修复（`apps/desktop/src/modes/map/mod.rs`）：
  * 新增 `pub(crate) fn decode_map_surface(bytes) -> Result<fmt_image::Surface, String>`（1327）：`Surface::decode_with(bytes, DecodeOptions { tbm16: Tbm16Layout::Rgb555 })`；T32/TBM24/4444/1555 不受该选项影响。
  * `upload_if_needed`（1145）改用它；`read_path`/解码失败打印 `[地图] 贴图 … 读不到/解码失败：…` 后 `return None`（不再静默）。
  * 为能在**无 GPU** 下走通「解码→上传→SpriteDraw」：新增 `pub trait MapTextureSink { map_upload / map_update }`（1307），`impl MapTextureSink for Renderer`（真实 `upload`/`update_texture`）；`pub fn gpu_sprites_with(&mut self, assets, sink: &mut dyn MapTextureSink, font)`（1188）是原 `gpu_sprites` 的函数体；`gpu_sprites`（1178）只做转调，调用点签名不变。测试 `FakeSink` 记录上传的表面并按序号发 `TextureId`。
  * `SpriteDraw { alpha: s.alpha, additive: s.additive, size: Some(...), ..new() }`：淡变 alpha 进真实绘制。
* 新测试 `real_map_m4_pmbase_tbm_decodes_as_rgb555_opaque_and_is_the_first_gpu_sprite`（2193）：
  * 真 `PMBASE.TBM` 头 `TBM `+colorBits=16；`Surface::decode` 默认布局复现 `old_transparent == 305303`（钉死旧 bug 的真数据，不依赖截图）；
  * `decode_map_surface` → 640×480×4、`transparent == 0`、红像素 `> 5000`（实测 11466）；上传到 `FakeSink` 的第一张 surface 与之逐字节相等；
  * `m.sprites()` 首项 `("PMBASE.TBM", MapRole::Base, 256, 0,0,640,480)`，全计划 prio 256 的 Base 仅 1 张；
  * `run_fades` 到 Armed 后 `gpu_sprites_with`：`draws.len()==plan.len()`（没有哪张被静默跳过）、`draws[0].texture==TextureId(0)`、`(x,y,size,alpha,additive)=(0,0,(640,480),255,false)`；`draws[1].texture==TextureId(1)` 且 `(103,134,(434,156))` 是 PMPBASE0.T32。
* **未改的全局缺口（报告主程）**：`crates/fmt-image/Cargo.toml` `default = ["tbm16-a1r5g5b5"]` 对**所有** TBM16 资源（不止 map）都会如此；本轮按要求未出写域改它。建议把默认 feature 切到 `tbm16-rgb555`（或删掉错误默认、强制调用方指定布局）。其它模块若也直接用 `Surface::decode` 画 TBM16，用户可能同样看到缺色/透明。

### 1.3 截图里的小人脸（顺带核对，未改）

用户右图 D 区的 3 个小人脸是 `0x411E80` 的 CHARA 混排（同一行/不同行 `CHARxx` → `FaceSlot` 表情 `pmchrN_M.t32`，32×32 头部图）＋ FACE/PLACE 窗口；`BLOCK4/BLOCK5` 有 `pmchr...` 图，我方 M2 已按 `[CHARA]` 表逐槽取值（`characters_for_row`）。本轮按 lead 指示「先查红网格」，没有对 CHARA 名称/位置再取证/改动 → 列为未验证（可能只是 D 区/时间不同而选到带人的行；待真机/真数据逐行核 `tbi_06..10` 的 CHARxx 与坐标）。

---

## 2. 淡变相位（原版机器码/伪 C 证据）

伪 C 行号是 `reverse/ida_pseudo/GA_chs_window.c`；DLL 是 `Iks2DGrp.dll`（本机 `D:\ga\Iks2DGrp.dll`、`.asm`）。反汇编用 `_tmp/impl-map-m4-fade-tab/m4dis.py`。

### 2.1 证据表

| 原版地址（伪 C 行） | 做什么 | 本轮落点 |
|---|---|---|
| `sub_40ED80` 12098-12139 | 打开 `MAP:BASE`=`PMBASE.TBM`（`OpenGObj(...,0)`）→ `*(this+4692)=v27`（**哨兵对象**）；12170 `OpenGObj(TALK_WIN,1)` 等 | `open`；`PMBASE.TBM` 解码修复 |
| `sub_411250` 13415-13517 | `(this, a2=effect 1/2, a3=ms, a4, a5)`：`qmemcpy(v16, *(game+776), 0x38)`，`if (!v16[2]) a3=1`，然后对多组对象逐个 `CGMan::SetEffect(cman, obj, a2, a3, a4, a5)`：`this+4772` 8×6=48 个 CHARA 小人；`this+4732` 2 个 PLACE（4732/4736）；`this+4740` 8 个（TIME_WIN/SEMICOLON/6 数字）；`this+4700` 8 个：**v11<3 才 SetEffect（TALK_WIN/FACE_WIN/MINIFACE），v11>=3 `CGMan::Show(obj,0)` 直接隐藏**（说话人文本、三行 COM 等）；`sub_402A60(a2,a3,a4,a5)` 按钮管理器；最后 `this+4692`（PMBASE）`SetEffect` | `sprites()` 全对象 `alpha=self.fade_alpha()`；`text_visible()` 仅 Armed；`begin_fade_out` / `tick_ms`；`gpu_sprites` 传 `SpriteDraw.alpha` |
| `sub_4121F0` 14067-14093 | 读 `*(game+776)` 到 v4；`if (!v4[2]) return 1; if (a2 <= 1) return 1; return a2;` → `sub_4121F0(100)=100ms`；`*(game+776)` 由 `sub_403000` 初始化为 `{1,1,1,32,0,1000,…,300}`（`v4[2]=1` 默认开）。关闭时退化 1ms | `MAP_FADE_MS=100`；未实现配置开关 |
| `CGMan::SetEffect` @ `62089C20`（伪 C 8072；DLL 机器码） | `cmp ecx,8 / jmp` 开关 effect：case1 `eax=0x1000000; [esp+8]=0; [esp+0x20]=HIBYTE(obj+0x78)`；case2 `[esp+8]=HIBYTE(obj+0x78); [esp+0x20]=0`。`62089D45:` 依次 push `[esp+0x28]`(=a3=ms)、`[esp+0x24]`(被覆写的 obj 槽=end)、`[esp+0x10]`(=start)、`[esp+0x38]`(=a4)、`eax`(type) → `call [edx+0x14]`（伪 C 的实参顺序是错的，以机器码为准） | 同：effect 1 = alpha 0→基(255)，effect 2 = 基→0；`ms` 为时长 |
| `sub_6208E2C0` @ `6208E7E5..6208E809`（伪 C 12164） | `mov dl,[esp+0x20]`(end)、`mov ecx,[esp+0x1c]`(start)；`+0x45=end`、`+0x46=start`、`+0x44=start`、`+0x3c=0`(elapsed)；`edx=[esp+0x24]`(ms)，`cmp edx,1 / jae / mov edx,1` → `+0x40=edx`（duration，ms 至少 1） | `MAP_FADE_MS` + 截断 alpha 公式 |
| `sub_6208E910` @ DLL（tick，伪 C 12559-12726） | `a2=dt_ms`；开头 `if (!a2) return 0`；`if (a2>=17) v4=17`；`+60=min(+60+v4, +64)`；`v11 = from + elapsed*(to-from)/duration`（`+68=from,+69=to,+70=current`，整数除法）；`v11==to` 时置完成标志、清 0x20、`PostMessageA(hWnd, 0x4845, obj, 0)`（`(flags&0x8000)==0` 才 Post） | `tick_ms`: `dt=0` 直接返回；`step=dt.min(17)`；`elapsed=min(elapsed+step,100)`；`fade_alpha` 同式 |
| `0x410A30` 12954-12973（Update） | `if (*(this+4396)==1) sub_410CA0(this); else if (==3) sub_412470(this); return CGMan::UpdateObjects(cman, (__int64)(a2*1000.0));` | `AdvScene::tick` 地图在屏时 `let ms=(dt.max(0.0)*1000.0) as u32; m.tick_ms(ms)` → `apply_map_outcome` |
| `0x410A90` 12977-13002（OnMsg） | `a2==18501 && *(this+4396)==1` → `sub_411060(this, a3)`（a3=完成的对象指针）；`a2==18241` 另路（Backlog 相关，不属淡变） | `tick_ms` 到点切相位；无需对象指针（所有对象同 ms 同时完成，只认哨兵=整组完成） |
| `sub_411060` 13295-13322 | `if (phase==1) { if (a2==this[1173] /*+4692=PMBASE*) { this[1100]/*phase*/=2; sub_401CB0(button_mgr); return sub_410BE0(this,1); } } else if (phase==3) { if (a2==this[1173]) phase=4; }` | FadeIn→Armed；FadeOut→Dispatch |
| `sub_410BE0` 13080-13128 | `CGMan::Show(obj, a2)`：v4=`+4692`；`+4732`×2；`+4740`×8；`+4700`×8；按钮管理器 Show(a2) | `sub_410BE0(0)` = 建完隐藏全部；`sub_410BE0(1)` 在 Armed 显示全部（文本层） |
| `sub_410CA0` 13131-13291（Update 分相） | phase 0 → 建块/筛行（13162…），末 `*(this+4400)=1; v20=sub_4121F0(100); sub_411250(this,1,v20,0,0);`（13256-13258）。phase!=2 → `if (phase==4 && !*(this+4417)) sub_4110C0()`（13265-13266）。phase 2：`if (*(this+4416)) { sub_412290(this); return; }`；`v2=sub_401CD0(button_mgr)`；焦点变才 `sub_4115F0`；`v4=button_mgr; if (*(v4+52)==6 && sub_401DF0(v4)!=-1) { phase=3; v5=sub_4121F0(100); sub_411250(this,2,v5,0,0); +4417 = (result>=4) && sub_403520(...) && sub_403540(..., sub_4121F0(200)); }` | `open`→FadeIn(0)；`tick_ms`：Armed 无动作、FadeOut 到点→Dispatch；`dispatch_pending` 下一 tick；不实现 4417/200ms |
| `sub_401CB0` 519-528 | `if (this[13]==1) { this[13]=2; return 1; }`（按钮管理器 1→2） | 语义=淡入完成才让管理器离开初始 1 |
| `sub_401CD0` 532-583 | case 2：`sub_4020D0(1); this[13]=3; result=this[14]`（**第一次轮询后才 Armed 可交互**）；case 3/4：`sub_401F00` 鼠标命中，变化才改 `this[14]`、切 `sub_4020D0`、非静音时 `sub_402DB0(0)`；case 5：`this[13]=6` | `Armed` 才接受输入；没有 2→3 的额外一帧延迟（近似，1 帧内） |
| `sub_402670` / `sub_4026E0` / `sub_4029F0` | Prev/Next/Confirm：首行都 `if (this[13] != 3) return -1;` → **淡入期间（管理器还是 1/2）Tab/方向/Enter 全部无效**；Confirm 设 `this[13]=5`（未静音 `sub_402DB0(1)` 点击音） | `handle` 在 `phase != Armed` 时直接 `None`（比原版更宽：鼠标/Esc 也吃，见 §2.4） |
| `sub_410AF0` 13006-13048（键） | 先判 `*(this+4396)==1`（主相位，Init `sub_40EB70` 11879 置 1，Esc 才置 3）且按钮管理器非空；case 9：`GetAsyncKeyState(16)` 高位有 Shift → `sub_402670` prev，否则 `sub_4026E0` next；13→`sub_4029F0`；27→`*(this+4416)=1`（**只置标志**）；37/38→prev；39/40→next | `handle`: Tab→`handle_tab(false)`、BackTab→`handle_tab(true)`、Up/Left→false、Down/Right→true、Confirm→select、Cancel→`Menu` |
| `sub_4110C0` 13326-13411 | `v2=sub_401DF0(mgr)`；`if (v2<=3) { *(this+4400)=0; *(this+4964)=sub_401DF0(mgr); destroy button mgr; return; }`（下次 Update 重建 → 再走 phase 0 淡入）；`>=4`：`v6=v2-4`，按 `*(this+4964)`（旧块 0..3）选段，写 28B：`v13[4]=v13[3]; v13[3]=*(this+4964); v13[6]=v13[5]; v13[5]=seg[196*v6+188] /*SCE_ID*/; v13[2]=…;` 回写 `game+776+144`，`game+796={1,1,1,0}`，`game+8=4` | `dispatch_pending`: Event→outcome Selected；Block→`apply_block`（`state28[3]=block`、重筛行、focus None、text_key None）+ FadeIn(0)。28B 的其余字段由宿主 `accept_map_selection` 原有实现负责（M2 回归已过） |
| `sub_402A60` 1334-1356 / `sub_402AE0` 1358-… | 按钮管理器 `SetEffect`：遍历 `this[22]` 对象数组逐个 `CGMan::SetEffect`；再对每个按钮 `sub_402AE0(j,a2,a3,a4,a5)`（按状态/焦点/禁用/4xx 分支决定 SetEffect 还是 Show(0)）；`0x402130` 可见性/四态 | 近似：当前计划里画出的所有按钮图统一 `alpha=fade_alpha()`；未逐位复刻 `sub_402AE0`（见 §2.4） |
| `sub_402DB0` 1500-…（点击/悬停音） | `sub_4029F0` Enter 确认（非 &0x80）→ `sub_402DB0(1)`；`sub_4023F0` 鼠标按下（&0x40，命中）→ `sub_402DB0(1)`；`sub_401CD0` hover 换目标时若新目标非 &0x80 → `sub_402DB0(0)`；`sub_4024B0`/`sub_402310` 等也有调用 | **未做**（§7） |
| `sub_412290` 14095-14159 / `sub_412470` 14162-14206 | Esc：保存 `this+4408=*(this+4400)`、`this+4404=*(this+4396)`；`4396=3`（挂起）、`4400=0`、`4416=0`；写 0x1CC 快照；`game+796={16,3,1,7}`；`4400=1`。**全程没有 `sub_411250` → Esc 菜单前没有淡出**。菜单返回 path `sub_412470`：`if (4400==1) 4400=2; else if (4400==2) { 恢复 4396=4404、4400=4408 }` → 回旧子相位（Armed=2），**不重播淡入** | `handle(Cancel)` in Armed → `MapOutcome::Menu`，phase 保持 Armed；`clear_outcome` 后 `is_ready()` 直接 true；宿主菜单开着时 `AdvScene::tick` 走 menu 分支提前 return，不推地图 |

### 2.2 时间线（机器码推出来的）

* `open()`/重建后：`phase=FadeIn`、`elapsed=0`、`fade_alpha=0`；所有对象的 `SpriteDraw.alpha=0`，文本层不画；`handle/pointer_move` 全 `None`。
* 每帧 `tick_ms(dt)`：`dt==0` 不退；`step=min(dt,17)`；`elapsed=min(elapsed+step,100)`。
  * 帧间隔 17ms：elapsed `17,34,51,68,85`（仍 FadeIn；alpha `43,86,130,173,216`）→ 第 6 帧 elapsed `100` → **`Armed`**（alpha 255，文本层显示）。
  * 60Hz（16ms）：elapsed `16,32,48,64,80,96`（6 帧）→ 第 7 帧 `100` → Armed（≈112ms 墙钟）— 与原版 `UpdateObjects(dt*1000)` 截断一致。
  * 单帧 1000ms：也只走 17ms（原版 `if (a2>=17) a2=17`）→ 任何情况都不会 <6 帧完成。
* `Armed`：`handle` 收输入；`Tab/BackTab/方向` 移动焦点；`Confirm` 或 `Click` 命中可用按钮：
  * `phase=FadeOut`、`elapsed=0`、`alpha=255`；文本层立刻不画（`Show(0)`）；`pending=Some(Block/Event)`。
  * 17ms 一帧：alpha `212,169,125,82,39`（`255 + e*(0-255)/100` 向 0 截断）；第 6 帧 elapsed=100 → **`Dispatch`**（这一帧**不给结论**，对应 18501 只把 phase 3→4）。
  * 再下一帧 `sub_4110C0`：`Event` → `MapOutcome::Selected{script_id,block,event}`（宿主 `apply_map_outcome` → `accept_map_selection` 写 28B、请求 ADV）；`Block` → `block=结果`、`state28[3]=block`、重筛行、focus=None、text_key=None，`phase=FadeIn(0)` 重新 100ms 淡入。
* 所以「切换区域（Block 按钮）」的完整过渡 = **100ms 旧块淡出 → 重建新块（第 0ms 全透明）→ 100ms 新块淡入 → Armed**；不是瞬切，也不是黑幕（底层是黑色背景，因为对象 alpha 全 0）。**进场** = 100ms 淡入；**选事件** = 100ms 淡出后出栈。

### 2.3 机器码里读到的「窗口/按钮何时可见、何时接输入」

* 建窗末尾 `sub_410BE0(this, 0)`（12320）把所有对象设为隐藏；`0x411250(effect=1)` 的 `SetEffect` 把对象标回可见并从 alpha 0 起淡（`sub_6208E2C0` 清 bit0、置 alpha=start）。所以**淡入期间窗口/按钮/小人/底图都在画，但 alpha 从 0 线性涨到 255**。`PMBASE.TBM` 也参与淡入（从 0 到 255）→ 开场的红网格是渐显的（与用户说「没有转场动画」吻合）。
* 文本层（COM 三行+说话人）在 `0x411250` 里无论淡入淡出都是 `Show(0)` 隐藏；只有 `Armed`（`sub_410BE0(this,1)`）出现，淡出开始立刻消失。
* 输入：`sub_410AF0` 的键处理先看主相位 `4396==1`（建图起就为 1），但 `sub_402670/4026E0/4029F0` 只在按钮管理器 `this[13]==3` 时动作：管理器 `1`（构造）→ `sub_401CB0` 在淡入完成时 `1→2` → 下一次 `sub_401CD0` `2→3`。所以**Tab/方向/Enter 在淡入期间无效**；鼠标命中 `sub_401F00/sub_401CD0` 只在 phase 2 分支轮询，淡入/淡出期间也不响应。
* Esc：`sub_410AF0` case 27 只写 `this+4416=1`，不看子相位；`0x410CA0` 只在 phase 2 检查 `4416`。因此 **原版淡入期间按 Esc 会锁存，到 Armed 后的下一帧立刻弹菜单**；淡出期间按 Esc 的锁存不会被消费（phase 3→4→派发）。我方**未实现该锁存**（淡入期间 Esc 被忽略，见 §2.4 已知差异）。

### 2.4 近似与已知差异（如实记）

1. **- `handle` 在 FadeIn/FadeOut/Dispatch 一律返回 None**。原版：鼠标/悬停只在 phase 2 轮询（一致）；Tab/方向/Enter 由管理器状态 3 挡住（一致）；但 **Esc 在淡入期间会锁存并在 Armed 后弹菜单**（我方忽略，差异）；右键/滚轮/空格等原版在 map 的 vtable 里没有消费者（我方 map 分支 `_ => None`，一致）。
2. **Dispatch→换块/重建**：原版 `sub_4110C0` 置子相位 0 后要等下一次 Update 才 `sub_410CA0` 重建（`phase=1`+淡入），即 `sub_4110C0` 当帧不开始淡入；我方在同一 tick 里 `apply_block`+`FadeIn(0)`，少 ~1 帧的纯黑间隙。事件 Selected 的给出时机（淡出完成后的下一 tick）与原版 phase 4 派发一致。
3. **按钮管理器 `sub_402A60/sub_402AE0` 的逐状态 SetEffect** 没有逐位复刻：我方对当前计划里所有画出的按钮图（`1xx/2xx/4xx`）统一乘全局 alpha；原版对每个按钮按状态（是否当前焦点、4xx 是否显示、`&4` 禁用…）分支 `SetEffect` 或 `Show(0)`。另外原版按钮是 `sub_4020D0(1)` 在 phase 2 首次轮询才 `Show(1)`，我方淡入期间就按 alpha 画按钮。视觉差异主要在按钮的淡入时序/个别 4xx 卡是否随 alpha 淡，待实机比对（本轮禁开游戏）。
4. **4417/200ms 分支未做**：原版选事件 `result>=4` 时 `+4417 = (result>=4) && sub_403520(...) && sub_403540(..., sub_4121F0(200))`；phase 4 只有 `!4417` 才 `sub_4110C0()`。这像是「自动/快进模式」下延迟 200ms 自动确认的路径；未逆 `sub_403520/403540`，我方恒直接派发。
5. **配置开关 `*(game+776)+8 == 0` → 1ms**：我方无该配置，固定 100ms（默认配置就是 100ms）。
6. **文本层被整体隐藏** vs 原版逐个 `Show(0)`（对象 4712/4716/4720/4724 等 + 可能 470C/4710 两个未知槽）。我方文字是一张整屏画布，Armed 才画、淡出开始不画，等价于可见性；没有做文字 alpha 淡变（原版也不是 alpha，是 Show(0)）。
7. 原版所有对象相同 ms 同时完成，但 18501 只认哨兵 `this+4692`（PMBASE）；若某帧 PMBASE 的 tick 落后/被 0x8000 标志压住，原版可能晚一帧完成；我方所有对象同一 `elapsed`，到点即完成。
8. 没有本轮真开窗截图（lead 明确禁止启动任何游戏进程）；红网格修复用真数据解码 PNG + FakeSink 像素断言验证，**release 真窗目视**仍待主程按 skill 铁律执行。

---

## 3. Tab / Shift+Tab 真窗口

### 3.1 原版依据

* 键 Down：`0x410AF0`（map 类 vtable[14] KeyDown，伪 C 13006-13048）case 9 = VK_TAB：
  `AsyncKeyState = GetAsyncKeyState(16); if (!HIBYTE(AsyncKeyState)) → sub_4026E0 (next); else → sub_402670 (prev)`。
  `case 37/38`（左/上）→ `sub_402670`；`case 39/40`（右/下）→ `sub_4026E0`；`13`→`sub_4029F0` 确认；`27`→`4416=1`。
* `sub_402670/sub_4026E0`（伪 C 1096-1156 附近）在按钮管理器状态 3 下只遍历「未禁用(`&4`)且非空槽」按钮（含 0..3 换块按钮）移动焦点环——M2 `move_focus` 已对齐（docs/141）。
* 本仓 `docs/74/31` 的输入约定：除 Ctrl（持续态）与 PageUp/PageDown（Pressed）外，其余键在 **Released** 边沿产出事件；Tab 按同一约定（`key_to_input` 里 `state != Released` 已提前 return）。

### 3.2 改了哪些

| 文件/行（当前工作区） | 改动 |
|---|---|
| `crates/rt-gfx/src/input.rs:93,97` | `InputEvent::Tab`、`InputEvent::BackTab` 变体（带原版证据注释）；`ALL_NAMES` 与 `name()` 增加 `"Tab"/"BackTab"`；`all_names_matches_name_method` 的 samples 加 2 实例 |
| `crates/rt-gfx/src/input.rs:597` | `KeyCode::Tab => is_repeatable(InputEvent::Tab)`（Released 边沿；repeat 丢弃，与方向键不同） |
| `crates/rt-gfx/src/input.rs:636-643` | `pub const fn apply_modifiers(semantic, shift)`：仅 `Tab + shift` → `BackTab`，其它原样（Shift 不改方向等语义） |
| `crates/rt-gfx/src/window.rs:664-666,710` | `App.modifiers: winit::keyboard::ModifiersState`（构造 `ModifiersState::empty()`） |
| `crates/rt-gfx/src/window.rs:1366-1375` | `on_key`：`key_to_input(...)` 之后 `let semantic = input::apply_modifiers(semantic, self.modifiers.shift_key());` 再走 Esc/exit 判定与 `dispatch` |
| `crates/rt-gfx/src/window.rs:1429-1431` | `WindowEvent::ModifiersChanged(m) => self.modifiers = m.state()`（winit 0.30 API；`KeyEvent` 不带修饰键） |
| `apps/desktop/src/modes/map/mod.rs:747-754` | `handle_tab` 加 Armed 闸门（`outcome != None || phase != Armed → None`）；原 `move_focus(!backwards)` 不变 |
| `apps/desktop/src/modes/map/mod.rs:897-898` | `handle` 新 match 臂：`InputEvent::Tab => self.handle_tab(false)`、`InputEvent::BackTab => self.handle_tab(true)` |
| `apps/desktop/src/modes/adv/mod.rs:4506-4513` | 地图闸门**新增两个独立 `InputEvent::Tab` / `InputEvent::BackTab` match 臂** → `m.handle(event)`（归地图，不穿透 ADV；单独成臂是因为 `input_audit::handled_events_in_adv` 按「`InputEvent::X` 紧跟 `=>`」识别） |
| `apps/desktop/src/modes/interactive.rs:269` | 穷尽匹配补 `InputEvent::Tab | InputEvent::BackTab => {}`（交互演示无 Tab 语义 → 忽略；1 行+注释，超原写域） |
| `apps/desktop/src/modes/title/state.rs:4412` | 穷尽匹配补 `InputEvent::Tab | InputEvent::BackTab => {}`（标题/鉴赏无 Tab 语义 → 忽略；1 行+注释，超原写域；注意该文件同时有其它代理的 docs/151 改动） |
| `apps/desktop/tests/input_audit.rs:109,113` | `INPUT_EVENT_COVERAGE` 新增 `Tab`/`BackTab` 两项 `Status::Partial(...)`（仅 map 消费；ADV 正文/选项框不消费） |
| `apps/desktop/tests/input_audit.rs:544` | `VK_TO_KEYCODE` 增 `(0x09, "Tab")`（原在 `VK_KNOWN_UNMAPPED`）；`0x10 Shift` 豁免理由更新为「仅修饰键，window.rs 经 ModifiersChanged 供 map BackTab；选项框未接」 |
| `crates/rt-gfx/src/input.rs:1300` | 新测 `tab_maps_to_tab_and_shift_tab_to_back_tab`（Pressed→None；Released→Tab；repeat→None；`apply_modifiers(Tab,false/true)`、`apply_modifiers(Right,true)==Right`、name/ALL_NAMES） |

* 其它模式（ADV 正文/选项框、菜单、章节卡、eyecatch、param、gameover、interactive、title/state）对 Tab/BackTab：有 `_ =>` 的自动忽略；只有 interactive.rs 与 title/state.rs 是穷尽匹配 → 补空臂。`cargo check -p desktop --tests` 无其它穷尽匹配错误。
* **`input_audit.rs`：11 passed（`every_input_event_is_registered`、`handled_events_have_real_branches`、`unimplemented_events_have_no_branches`、`documented_keys_are_mapped` 等）**。
* 仍然的缺口：ADV 选项框的 Tab/Shift+Tab（原版 `0x423A97`/`0x423BA9`：选项上/下一条）未接；ADV 正文不消费；`window.rs` 的 Shift→BackTab 只在 `on_key` 里对 `InputEvent::Tab` 生效（物理按 Tab 的 KEYUP 时刻读 `self.modifiers`，若先松开 Shift 再松开 Tab 会得到 Tab 而非 BackTab —— winit 0.30 没有 KeyEvent.modifiers，这是已知边界；测试未覆盖真实键盘）。

---

## 4. 改动文件 / 函数 / 行号（当前工作区；并行代理会继续让 `adv/mod.rs` 行号漂移）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/map/mod.rs` | 模块注释 M4（1-46）；`MapSprite.alpha`（106）；`MapPhase`（113）、`MapPending`（126）、`MAP_FADE_MS=100`（138）、`MAP_FADE_DT_CAP_MS=17`（140）；`MapScene` 字段 `phase/fade_elapsed_ms/pending`（open 与 for_test 均置 FadeIn(0)）；getter `phase`(549)/`fade_elapsed_ms`(553)/`pending`(557)/`is_ready`(561)/`fade_alpha`(569)/`text_visible`(582)；`tick_ms`(609)、`dispatch_pending`(633)、`begin_fade_out`(660)；`handle_tab`(747) 闸门；`handle`(837) 闸门+Tab/BackTab 臂+Click/Confirm 改 `begin_fade_out`；`pointer_move`(905) 闸门；`switch_block`(924) 直接换块+从 FadeIn 起步，`apply_block`(936) 原体；`select`(951) 改淡出+挂 pending；`sprites`(约 990) 每项带 alpha；`upload_if_needed`(1145) 改 `decode_map_surface`+错误打印；`gpu_sprites`(1178) 转调、`gpu_sprites_with`(1188) 带 alpha/文本 `text_visible`/sink；`MapTextureSink`(1307)+`impl for Renderer`；`decode_map_surface`(1327)；测试 helper `FakeSink`/`run_fades`(1422)；旧测试 7 条加 `run_fades` 与淡出注释更新；新测 `real_map_m4_pmbase_tbm_decodes_as_rgb555_opaque_and_is_the_first_gpu_sprite`(2193)、`real_map_m4_fade_phase_timeline_alpha_and_input_gate`(2261) |
| `apps/desktop/src/modes/adv/mod.rs` | `tick` 地图分支（约 4113-4142：`let ms=(dt.max(0.0)*1000.0) as u32; m.tick_ms(ms); apply_map_outcome`）；`handle` 地图闸门新增 Tab(4506)/BackTab(4510) 两臂；`map_mode_tests`：`exit_1_enters_map_freezes_old_adv_and_selection_jumps_to_id_script`(22877)、`map_escape_opens_adv_pause_menu_and_map_survives_close`(23038) 追加 tick 到 Armed / 点击后 tick 到地图出栈的更新（含注释）；**其它并行代理也在改此文件（text_layer/sync_scene_swap/start_map/release_gpu 等 hunks 不属我）**；行尾已规范为 LF（HEAD 为 LF） |
| `crates/rt-gfx/src/input.rs` | 见 §3.2（Tab/BackTab 变体、ALL_NAMES/name、samples、key_to_input、apply_modifiers、新测） |
| `crates/rt-gfx/src/window.rs` | 见 §3.2（ModifiersState 字段/init、on_key apply_modifiers、ModifiersChanged 臂） |
| `apps/desktop/tests/input_audit.rs` | 见 §3.2 |
| `apps/desktop/src/modes/interactive.rs` | 1 行 ignore 臂（269）+注释 |
| `apps/desktop/src/modes/title/state.rs` | 1 行 ignore 臂（4412）+注释（同文件另有他人 docs/151 改动） |
| `docs/147-…md` | 本文 |

**未改**：`crates/fmt-image/**`、`crates/rt-gfx/src/renderer.rs`、`Cargo.toml`、`modes/map/table.rs`、`audio/*`。

---

## 5. 测试

命令均 `cargo test ... --offline`（不需要游戏进程/GPU）。

* 定向：`cargo test -p desktop --bin desktop --offline modes::map::` → **20 passed**（`modes::map::tests` 19 + `modes::map::table::tests` …；注：写文档时 map 模块测试计数 20，比 M3 结束 17 多 3，其中我的新测 2 条；另一条来自并行/既有）。
* `cargo test -p desktop --bin desktop --offline map_mode_tests` → **7 passed**。
* `cargo test -p rt-gfx --offline --lib` → **143 passed**（含新 `tab_maps_to_tab_and_shift_tab_to_back_tab`；`all_names_matches_name_method` 从 17→19 samples 通过）。
* `cargo test -p desktop --test input_audit --offline` → **11 passed**。
* `cargo test -p desktop --test behavior_evidence --offline`（只跑、未改 ledger）→ **21 passed**。⚠ 该测试的 `scanned_files()` 读的是 **git HEAD**（`git ls-tree/ls-files`+`git show HEAD:`）内容，不是工作区，所以它现在看不到本轮/并行代理的未提交行号变化；`scanned_sites_are_all_registered` 的 missing 目前是 **空**；待主程把工作区提交并更新 `LEDGER_BASELINE_COMMIT` 后，需要按 §6 的扫描行号清单更新台账（见附录）。
* **全量** `cargo test -p desktop --bin desktop --offline`：见 §5.1（本轮运行日志 `_tmp/impl-map-m4-fade-tab/test_full_after2.log`；首轮在并行代理改 `adv/mod.rs` 为 CRLF 时 12 failed，规范成 LF 后只剩并行改动导致的失败，详见 §5.1）。

### 5.1 全量结果 / 并行环境说明

* 首轮（`test_full.log`，我的源码编辑完成、尚未规范 `adv/mod.rs` 的 CRLF）：1420 passed / 12 failed / 8 ignored。其中 11 条是 **`adv/mod.rs` 被并行代理写成 CRLF**（HEAD 为 LF）→ 源码守卫 `src.find("\n    }\n")` 匹配不到（`函数体必须结束` / `函数体结束` / `sprites 函数体结束` 等）。我把 `adv/mod.rs` 规范回 LF 后，`card_is_pushed_above_every_adv_layer_and_below_the_cursor` 立即恢复 ok。
* 第二轮全量（`test_full_after.log`）因我用 `Copy-Item` 还原变异时把 `map/mod.rs` mtime 还原成旧值，cargo 误判测试二进制是新的、复用了 **M4 变异体**二进制 → 其中 `real_map_m4_fade_phase_timeline_alpha_and_input_gate` 失败（`left: 100, right: 17`）是假红（源码哈希与 green 备份一致；touch 后重跑 20/20 绿）。**勿用此日志计数��**
* 第三轮全量（`test_full_after2.log`，touch 还原强制重编译；19:21）：**1431 passed / 0 failed / 8 ignored**（finished in 69.59s）。此前第二轮看到的并行守卫失败（`AdvScene::new` 包装器、eyecatch/sprites/rewind/priority/screenshot/title 等）在并行代理补齐/规范 LF 后已全部恢复，**全量绿**。`modes::map::tests` 新测 2 条都在其中，`map_mode_tests` 7 条都在其中。
* 复现提示：用备份 `Copy-Item` 还原源码后务必 `os.utime`/touch 该文件（或 `cargo clean -p desktop`），否则 cargo 可能按旧 mtime 复用**变异体的测试二进制**（第二轮假红的教训）；另 `adv/mod.rs` 必须保持 LF，否则 `include_str!`+`find("\n    }\n")` 的源码守卫会假红。

---

## 6. 给主程的台账清单（当前工作区 `InputEvent::*` / `KeyCode::*` / `MouseButton::*` / `WindowEvent::*` 扫描行号）

* 说明：扫描器（`apps/desktop/tests/behavior_evidence.rs::scan_input_sites`）剥注释/字符串、按 `cfg_test_start`（第一个 `#[cfg(test)] mod tests {` 之前）切生产代码；台账按 `(文件, 行号)` 精确匹配。**`adv/mod.rs` 被并行代理持续改动，行号随时再漂**；下面清单以写文档时（约 19:18–19:25）的工作区为准，机器可读副本 `_tmp/impl-map-m4-fade-tab/scan_hits.txt`。`[NEW]` = 相对 HEAD 的旧台账没有登记这个 `(文件,行号)` 的命中（含新增与位移）；`[REG]` = 恰好命中旧行号。
* **本轮新增/移动的关键站点**（全部）：
  * `apps/desktop/src/modes/map/mod.rs`：850 `InputEvent::PointerMove`、851 `PointerLeave`、856 `Click`、872 `Confirm`、885 `Cancel`、889 `Down`、889 `Right`、893 `Up`、893 `Left`、**897 `Tab`（新）**、**898 `BackTab`（新）**（旧 M1/M2 台账在 613/614/619/634/647/651/655，全部位移）。
  * `apps/desktop/src/modes/adv/mod.rs`：新增 `InputEvent::Tab` / `InputEvent::BackTab` 两个独立臂（写初稿时 4478/4482；**19:21 最新工作区为 4505/4509**，`m.tick_ms(ms)` 在 4134；`adv/mod.rs` 被并行代理持续编辑，行号每几分钟漂一次 → **提交前请以 `_tmp/impl-map-m4-fade-tab/scan_hits.txt` 最新重算结果为准**）；地图闸门原 4421/4431/4438-4458 及其它全部 `InputEvent::*` 行位移 → 全部要按最新扫描更新。
  * `crates/rt-gfx/src/input.rs`：**597 `KeyCode::Tab` + `InputEvent::Tab`（新）**；**638 `apply_modifiers` 的 `InputEvent::Tab` / `InputEvent::BackTab`（新）**；既有的 515/516/554/559/560/562/589-591/605/608/612/620/622/784/789/801 等行号位移（见附录）。
  * `crates/rt-gfx/src/window.rs`：**1429 `WindowEvent::ModifiersChanged`（新）**；1375 行调用 `apply_modifiers` 没有 `InputEvent::` 字面量；其余 `KeyCode::F11`/`InputEvent::Cancel`/`KeyCode::Escape`/`InputEvent::Quit`/`WindowEvent::*` 全部因新增字段/行而位移（见附录）。
  * `apps/desktop/src/modes/interactive.rs`：**269 `InputEvent::Tab`/`InputEvent::BackTab`（新，忽略臂）**（原 164 Confirm 等位置不变？见附录 `[REG]/[NEW]`）。
  * `apps/desktop/src/modes/title/state.rs`：**4412 `InputEvent::Tab`/`InputEvent::BackTab`（新，忽略臂）**；其它 `InputEvent::*` 见附录（该文件另有并行 docs/151 hunk，行号可能再漂）。
* `tests/input_audit.rs` 不在 `scanned_files()`（`/tests/` 排除），无需台账；其 `INPUT_EVENT_COVERAGE` 已加 Tab/BackTab。
* 未新增 `docs/` 外 `InputEvent::*` 的其它文件（`audio/*` 未改）。

---

## 7. 未做 / 已知差异（M4 剩余）

1. **按钮 flags 其余位 / 按下态 / 音效（docs/143 §7.4）**：
   * `&0x40`（mouse-down 立即确认）与 `&0x80`（静音）未接到 `MapScene` 按钮表/`handle`；`&0x20/0x10`、高 16 位目标块未做；
   * 按下态 4/5/6（`sub_4023F0` 状态 3→4 `SetCapture`；`sub_4024B0` 4→5；`sub_401CD0` 5→6）与 pressed 图（`%sp`?）未做；当前点击=立即进入淡出，与「按住→移出取消/释放确认」的原版细节不同；
   * `&1` 矩形判据 vs `PtCanClick` 的命中方式：未改（仍是 `200+i` 图头矩形近似；实测 4 块全部按钮都无 bit1 → 原版走 `PtCanClick` 的结论保持 docs/143）；
   * 点击/悬停音 `sub_402DB0`：未接（`audio` 未改）；hover 音 `sub_402DB0(0)` 在 `0x401CD0` 的调用点与 `sub_402DB0(1)` 在 Confirm/mouse-down 的调用点已在 §2.1 记下，留给下一轮。
2. **Esc→`start_map` 失败回退（docs/137）**：`start_map` 失败“留在 ADV 继续取指”的既有行为未改、未新增专门测试（M1 既有 `exit_1_without_assets_or_tables_falls_back_to_adv_without_sticking`/`real_assets_but_wrong_tbi_falls_back_to_adv` 仍 2 条通过）。Esc 菜单往返已有旧 `map_escape_opens_adv_pause_menu_and_map_survives_close`（本轮仅加 tick 到 Armed / 淡出出栈），未新增独立往返测试。
3. `0x1CC` 快照 / `CHARxx=Wxx` 读侧（并行代理在做）；`w096/w097` 读侧（并行代理）；`.rat` 贴图缓存/tex_cache（并行代理）。
4. `fmt-image` 全局 TBM16 默认布局错误（见 §1.2）—— 本域外，待主程统一修。
5. `\Exit(1)` 进入 map 的首帧：我方 `AdvScene::advance` 当帧 `start_map` 后 `map` 就存在，`tick` 下一帧才开始推进 FadeIn；原版 Init→首 Update 才建块/开始淡入（同样是下一帧起），近似一致；但原版建块本身（读表/开图）在 Update 里，我方在 `open` 里同步做，若建块耗时会卡首帧（已知差异，未改）。
6. `sub_412290` Esc 的 0x1CC 快照 / `sub_412600` 写回（并行/未做）与菜单往返期间 `4417` 的保存/恢复未逐位对齐；我方 Esc 不保存子相位（直接保持 Armed），对 phase 2 的 Esc 等价。
7. 实机 `GA_SHOT_DIR` release 真窗对照（红网格/淡入淡出/切块过渡）—— 按 lead「禁止启动任何游戏进程」本轮未做，只做真数据解码 PNG + 无 GPU sink 像素断言。
8. CHARA 小人脸尺寸/资源（用户右图 3 个小人脸）未逐项复核（见 §1.3）。

---

## 8. `git status -s`（本轮写文档时；含并行代理改动，非本人独占）

```
 M apps/desktop/src/adv_driver.rs            （并行）
 M apps/desktop/src/main.rs                  （并行）
 M apps/desktop/src/modes/adv/menu.rs        （并行）
 M apps/desktop/src/modes/adv/mod.rs         （我 + 并行）
 M apps/desktop/src/modes/adv/progress.rs    （并行）
 M apps/desktop/src/modes/adv/rat_layer.rs   （并行）
 M apps/desktop/src/modes/adv/rewind_dialog.rs（并行）
 M apps/desktop/src/modes/interactive.rs     （我：1 行忽略臂）
 M apps/desktop/src/modes/map/mod.rs         （我）
 M apps/desktop/src/modes/title/load.rs      （并行）
 M apps/desktop/src/modes/title/mod.rs       （并行）
 M apps/desktop/src/modes/title/state.rs     （我 1 行 + 并行 docs/151）
 M apps/desktop/src/modes/title/tests.rs     （并行）
 M apps/desktop/tests/input_audit.rs         （我）
 M crates/rt-gfx/src/input.rs                （我）
 M crates/rt-gfx/src/window.rs               （我）
 M crates/rt-vm/src/vm.rs                    （并行）
?? apps/desktop/src/tex_cache.rs             （并行）
?? docs/146-…md / docs/151-…md               （并行）
?? docs/147-舰内游走map模式M4-淡变相位与Tab输入等.md（我）
```

（`_tmp/` 未跟踪，不出现在 `git status -s` 默认输出。未 commit/add/checkout/stash。）

---

## 附录 A：当前工作区输入扫描命中（`[REG]`/`[NEW]` 相对 HEAD 台账）

> 由脚本按 `behavior_evidence::scan_input_sites` 的简单复刻生成（剥 `//` 注释、`mod tests {` 之前）。**`adv/mod.rs` / `title/state.rs` 被并行代理继续编辑时行号会漂**；以下为写文档时（约 19:18）工作区快照。**19:21 最新重算结果已写入 `_tmp/impl-map-m4-fade-tab/scan_hits.txt`（adv/mod.rs 的 Tab/BackTab 臂 = 4505/4509，tick = 4134）——请以该文件/提交前重跑为准。**
'@ | Set-Content -Encoding utf8 _tmp/impl-map-m4-fade-tab/doc_head.md; @'
# -*- coding: utf-8 -*-
import re
head = open('_tmp/impl-map-m4-fade-tab/doc_head.md', encoding='utf-8').read()
files = ['apps/desktop/src/modes/adv/mod.rs','apps/desktop/src/modes/map/mod.rs','apps/desktop/src/modes/interactive.rs','apps/desktop/src/modes/title/state.rs','crates/rt-gfx/src/input.rs','crates/rt-gfx/src/window.rs']
led = open('apps/desktop/tests/behavior_evidence.rs', encoding='utf-8').read()
known = set((f,int(l)) for f,l in re.findall(r'location: "([^"]+):(\d+)"', led))
fam = ('InputEvent','KeyCode','MouseButton','WindowEvent')
out=['```']
for f in files:
    lines = open(f, encoding='utf-8').read().split('\n')
    cut = len(lines)
    for i,l in enumerate(lines):
        if re.match(r'\s*(pub )?mod tests \{', l):
            cut = i; break
    out.append('=== %s (production 1..%d)' % (f, cut))
    for i,l in enumerate(lines[:cut]):
        code = l.split('//')[0]
        for m in re.finditer(r'(' + '|'.join(fam) + r')::([A-Za-z0-9_]+)', code):
            sym = m.group(1)+'::'+m.group(2)
            k = 'REG' if (f,i+1) in known else 'NEW'
            out.append('  %d: %s [%s]' % (i+1, sym, k))
out.append('```')
open('docs/147-舰内游走map模式M4-淡变相位与Tab输入等.md','w',encoding='utf-8',newline='\n').write(head.rstrip('\n')+'\n\n'+'\n'.join(out)+'\n')
print('doc written', len(head), len(out))
'@ | python -; (Get-Item 'docs/147-舰内游走map模式M4-淡变相位与Tab输入等.md').Length