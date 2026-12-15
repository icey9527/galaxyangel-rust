# 108 · `\ParamWin` 参数窗覆盖层（`sub_428FF0`，场景类型 10 / `sub=2`）

> 生成时间：2026-12-15 · 任务 `wire-param-win`
> 证据来源：`tools/disasm.py`（`GA_chs.exe`）+ `reverse/ida_pseudo/GA_chs_window.c` 的 `sub_*` 行号
> + 只读容器探测（`tools/iidx_dump.py` / `read_payload`）。
> **本次未启动任何游戏进程、未改 `reverse/`、未 commit。**
> 旧文档 `docs/48abc:1245-1247` 把「`game+796` 消费方」记为未确认；本文 §A2 把它闭合。

## 0. 结论速览

| 问 | 结论 | 关键地址 |
|---|---|---|
| A1 `sub_428FF0` 做什么 | ADV 子状态机（`adv+0x134` 三档）：态 0 = `FontClear(0)`（**清 `adv+0x25CD` 锁存**）→ `sub_423FF0(10)` → 写 `[game+0x31c..] = {10,2,1,0}` → `[[adv+0x20]+8]=4` → `adv+0x134=1` | `0x428FF0`、`0x42537A`、`0x429045..0x42905C`、`0x423FF0` |
| A1 之后 ADV 取指吗 | **不取**：新节点压栈后 `sub_404B20` 只调栈顶 Update；参数窗出栈（`req+8=5`）后 ADV 恢复，`adv+0x130=10` → `sub_428FF0` 态 1→2→`sub_423FD0`（`adv+0x130=1`）才恢复取指 | `0x42361A`、`0x428FF0` 态 1/2、`0x423FD0` |
| A2 谁消费 `{10,2,1,0}` | `sub_404B20` 帧首取 `game+0x31c` 4 个 dword → 清空 → `sub_405C70`；`case 10` 建 `sub_413510`（**与独立 `param` 同一个类**）；`sub=2` 只决定**压栈**（不清场） | `0x404B20`（伪 C 3103-3114）、`0x405C70`（3875+ case 10） |
| A3 画什么 | `param.tbl [PARAM]` 的 `PATH+BASE/BASE2` 两层整屏 `.rat`（`psscr00.rat` + `psscr01.rat`），再按 5 条角色记录叠 `FACE` `.rat` 与 `BAR` `.t32`（**格式/参数/坐标** 见 §A3.3） | `0x413680` Init（伪 C 15139-15600） |
| A3 窗口/关闭 | **整屏 640×480 的模态场景**（新建 CGMan），不是小窗；入口 `fade_in=23` tick 后**无限等输入**；按钮 170（或入场完成后 Esc）→ `SetEffect(2)` 淡出 `23→55` → `Show(0)` → `req+8=5` 出栈。**没有超时** | `0x414170`、`0x414260`、`0x413630`、`sub_62094A10` |
| A4 语料 | **2 处**：`0224.scn` L521-523 与 `9997.scn` L2700-2702（行号取自脚本原文）；两处上下文同形（见 §A4） | 原文 |

---

## A1 · `sub_428FF0` 逐条

### 入口

* `sub_423550`（ADV `[3] Update`）按 `adv+0x130` 走跳表 `0x423760`：`adv+0x130 - 1 = 9`
  → 第 10 项 = `0x423618`。
  `0x423618 mov ecx,ebp / 0x42361A call 0x428ff0 / jmp 0x4235d5`。
  `0x423FF0(10)` 写入 `adv+0x130 = 10`，所以 `\ParamWin` 之后**每次 ADV Update 都会进
  `sub_428FF0`**（直到 `sub_423FD0` 把它写回 1）。
* 也在 `sub_427660` 的 `case 19` 里被调用（指令返回码 19 → `sub_427660` 的 case 19 调
  `sub_428FF0(this)`；`docs/48abc:1215-1219`）。

### 机器码（`tools/disasm.py 0x428FF0 -n 40`，全函数）

```asm
00428FF0  push esi
00428FF1  mov  esi,ecx
00428FF3  mov  eax,[esi+0x134]          ; adv+308 子状态
00428FF9  sub  eax,0 / je  0x429017     ; == 0 → 态 0
00428FFE  dec  eax    / je  0x42900b     ; == 1 → 态 1
00429001  dec  eax    / jne 0x429062     ; >= 3 → ret
00429004  call 0x423fd0                  ; == 2 → 释放
00429009  pop esi / ret
0042900B  mov  dword ptr [esi+0x134],2   ; 态 1 → 2
00429015  pop esi / ret
; --- 态 0 ---
00429017  push ebx / push edi
00429019  push 0
0042901B  mov  ecx,esi
0042901D  call 0x425370                  ; ★ FontClear(0)
00429022  push 0xa
00429024  mov  ecx,esi
00429026  call 0x423ff0                  ; adv+0x130 = 10；[adv+0x1c]+0x10 = 0
0042902B  mov  ebx,[esi+4]               ; game 对象
0042902E  xor  edi,edi
00429030  add  ebx,0x31c                 ; ★ [game+0x31c]
00429036  mov  eax,0xa
0042903B  mov  ecx,2
00429040  mov  edx,1
00429045  mov  [ebx],eax                 ; type  = 10
00429047  mov  [ebx+4],ecx               ; sub   = 2
0042904A  mov  [ebx+8],edx               ; stage = 1
0042904D  mov  [ebx+0xc],edi             ; payload = 0
00429050  mov  eax,[esi+0x20]            ; adv 自己的场景请求记录
00429053  pop edi / pop ebx
00429055  mov  [eax+8],4                 ; ★ 记录 state 字段 = 4（不是锁存位）
0042905C  mov  [esi+0x134],edx           ; adv+0x134 = 1
00429062  pop esi / ret
```

### 逐条回答

1. **是否 `call sub_425370(0)` 清文字锁存？是。**
   `0x429019 push 0; 0x42901D call 0x425370`。`sub_425370` 头两条：
   `00425370 mov al,[esp+4]` / `0042537A mov [esi+0x25cd],al` ⇒ 写 `adv+0x25CD = 0`。
   与 `\Chapter`（`0x42909D`，docs/105 §A2）、`\gFade(1,…)`（`0x427719`）同一处状态位。
   表现层复用既有 `AdvState::text_clear_seq` 管道（`sync_text_clear_latch`），不另造机制。
2. **四元组写在哪：** `game = [adv+4]`，写 `[game+0x31c]`、`+0x320`、`+0x324`、`+0x328`：
   `{10, 2, 1, 0}`。`0x429045..0x42904D` 四条 `mov` 逐字可读。
3. **`adv+0x134` 怎么变：** 态 0 写 `1`（`0x42905C`）；下一次 Update 态 1 写 `2`
   （`0x42900B`）；再下一次态 2 调 `0x423FD0`（`[esi+0x130]=1; [[esi+0x1c]+0x10]=1;
   [esi+0x15c]=0`，`0x423FD0..0x423FEB`）但不改 `adv+0x134`（保持 2）。态 ≥3 直接 `ret`。
   ⇒ **与 `\Chapter` 的 `sub_429070` 共用同一个 `adv+0x134`**；同一会话里先用过其中一条，
   另一条就只剩「释放」、**不再发请求**。
4. **之后 ADV 是否继续取指：** 不会。`sub=2` 把参数窗节点压到场景栈顶；`sub_404B20`
   每帧只调栈顶节点的 `[3] Update`（伪 C 3120-3128：`v5=**this+784`；`(**(v5+24)+12)(*(v5+24), dt)`）。
   ADV 节点还在栈里（不是 `sub=1` 的销毁），但**整帧不 Update**：不取指、不推进打字机。
   参数窗 `req+8=5` 出栈后，`sub_404B20` 的 case 5（3136-3172）恢复前一个节点的 Update；
   此时 ADV 还在 `adv+0x130=10`，`sub_428FF0` 用两帧把 `adv+0x134` 1→2→`sub_423FD0`
   （写回 `adv+0x130=1`）之后才继续取指。

---

## A2 · 请求 `{10,2,1,0}` 的消费链

### `sub_404B20`（导演帧总入口）

伪 C `reverse/ida_pseudo/GA_chs_window.c:3085-3184`：

```c
v4 = (_DWORD *)(this + 796);                 // game+0x31c
if ( *v4 ) {
  v14[0..3] = game+0x31c..+0x328;            // 快照 4 个 dword
  game+0x31c..+0x328 = 0;                    // 清空
  result = sub_405C70(this, v14);            // 交给场景工厂
  if (!result) return (*(vtbl+148))(this, dt);
} else if ( ... 栈顶节点 ... ) { ... 只 Update 栈顶 ... }
```

### `sub_405C70`（场景工厂）：type 10 走 `case 0xA`

伪 C `3875` 起。`switch(*a2)`：

* `case 0xA`（10）：`v39 = sub_403140(0x20)`；非空则 `sub_413510(this)`（ctor；32 B，
  vtable `0x4D3FD8`，`0x413510..0x413532`）。
* 没有任何 `case` 检查 `a2[1]` 来选类 —— **`sub` 字段不选类，只选栈操作**。
* 后在 `LABEL_37` 里（伪 C 4100 附近）：
  `v12 = a2[1]; if (v12 == 1) { 遍历旧节点 vtable[0](node,1)；旧链表清零 }`
  而 `v12 == 2`（`2..3`）走另一支：把 `a2[1]`/`a2[2]`/`a2[3]` 写进节点，**压栈**，
  不碰旧节点。随后调 `[1]` Init（`0x413680(this, node+8)`）；非 0 就销毁该节点并返回错误。
* `req+8` 是节点 state：Init 开头 `[node+8]=1`、成功写 3（`0x4136AA` / `0x41368xx`），
  出栈由 `0x414170` 写 5（`[node+8]=5; [node+0xc]=0`）。

⇒ **`\ParamWin` 建的就是 `0x413510` 那个类**（独立场景类型 10 的同一个 ctor、同一张
vtable `0x4D3FD8`），与 `docs/104:182` 的「两条不同链」只说对了一半：入口不同
（`\ParamWin` 走 `sub_428FF0` 的请求 vs 独立入口直接 type 10），**落地是同一个类**；
区别是 `sub=2`（压栈覆盖层）而不是独立模式的 `sub=1`（清场）。

### 这个类的方法（vtable `0x4D3FD8`）

| 槽 | 地址 | 伪 C 行 | 作用 |
|---|---|---|---|
| `[1]` Init | `0x413680` | 15139-15600 | 建 CGMan、`param.tbl` 路由、两层 BASE + FACE/BAR |
| `[3]` Update | `0x413630` | 15122-15137 | `ms = sub_494D2C(dt*1000)`；`!(flags&1) && GetAsyncKeyState(17)&0x8001` 时 `ms*=10`；`UpdateObjects(cman, ms)`；`this+0xc==0` 返回 0 |
| `[13]` OnKeyDown | `0x414260` | 15745-15770 | `vk==27 && (flags&1)`：`flags&=~1; PlaySysSE(2); PostMessageA(hwnd,0x48AB,0xAA,0)` |
| `[26]` OnMsg | `0x414170` | 15680-15742 | `0x4845` / `0x48AB+170` 两个分支（见 §A3.4） |
| `[16]` OnLButtonDown | `0x4126F0` | — | `ret 0xc` 空桩（按钮走 CGMan 管理器） |

---

## A3 · 画什么

### A3.1 资源链（`ga_base.tbl` → `param.tbl`）

`sub_413680` Init（伪 C 15291-15388）：

```text
v12 = *(game+0x832)                          ; game 的 CIdxRead 表容器
v13 = *(*(game+0x776)+12)                    ; 位深字段
OpenSection(v12, v13 == 32 ? "TEX32" : "TEX16")
StrFromKey(v12, "PARAM")                     ; → 例如 'dat\gadat000.pak+param.tbl'
CIdxRead::Open(that)
OpenSection("PARAM")
PATH  = GetStrFromKey("PATH")                ; 'dat\gadat032.pak+'
BASE  = GetStrFromKey("BASE")                ; 'psscr00.rat'
base_dir + PATH + BASE  → OpenGObj(..., 1) → this+0x14
BASE2 = GetStrFromKey("BASE2")               ; 'psscr01.rat'
base_dir + PATH + BASE2 → OpenGObj(..., 1) → this+0x18
FACE  = GetStrFromKey("FACE")
BAR   = GetStrFromKey("BAR")
```

容器只读实测（`gadat000.pak #15 param.tbl`，379 B，段 `PARAM`，10 条记录）：

| 键 | 值 |
|---|---|
| `PARAM #0..#4` | `2` `3` `4` `5` `6`（5 条 ordinal，`GetIntFromIdx(i)` 的返回值） |
| `PATH` | `dat\gadat032.pak+` |
| `BASE` | `psscr00.rat` |
| `BASE2` | `psscr01.rat` |
| `FACE` | `Psf%02d_%02d.rat` |
| `BAR` | 14 字节 ASCII：`70 73 70 6d 62 25 64 5f 25 64 2e 74 33 32`（= `pspmb%d_%d.t32`；旧文档 `docs/104:160/247` 里的占位显示同指这条） |

### A3.2 角色记录与装载循环（伪 C 15389-15568）

* 角色记录数组：`v26 = *(game+0x776)`；`v73 = (*(v26+736) - *(v26+732)) / 48`（48 字节/条；
  实测 5 条 ⇒ PARAM#0..4）。
* `v95 = game+0x776`；`record(i) = *(v95+732) + 48*i`。用到 3 个字段：
  `+0`、`+16`、`+20`（其余未解，**不臆造语义**）。
* 每个角色 i：
  * `IntFromIdx = CIdxRead::GetIntFromIdx(param_tbl, i)`（`IksBase.c:1519-1536` = `strtol`）
    → 2..6。
  * **FACE**：`wsprintfA(buf, FACE格式, IntFromIdx, *(record+0) + 2)` → `OpenGObj(buf, 1)`
    → `SetPriority(obj, 0x20000)`；成功则加入 `this+0x10` 的角色数组（24 字节/条）。
    若 FACE 打开失败 → `break` 出循环、仍走成功收尾（`req+8=3`，只是少后面的角色）。
  * **BAR 条数**（15399-15450）：`den = max(1, *(record+20))`；
    `n = (11 * *(record+16) - 1) / den`（C 向零截断）；`clamp(n, 0, 10)`。
  * **BAR**：`k = 0..n-1`，`wsprintfA(buf, BAR格式, IntFromIdx, k)` → `OpenGObj(buf, 0)`
    → `SetPriority(obj, 0x20000)`，存进该角色条数组。任一 BAR 打开失败 → `break`
    → 返回 `1107296253`（`0x420000FD`）错误（Init 失败）。
* 成功：`req+8 = 3`（`0x413xxxx`）。

所以「X 未知，未实现」的两个 X **现在都逆出来了**：

| X | 格式串 | 第 1 参 | 第 2 参 | 容器实测 |
|---|---|---|---|---|
| 脸 | `Psf%02d_%02d.rat`（`%02d` 两位补 0） | `PARAM#i`（2..6） | `record+0 + 2` | **25 个**：`Psf02_00..Psf06_04`（5×5）都命中 |
| 数值条 | `pspmb%d_%d.t32`（裸 `%d`） | 同 `PARAM#i` | `k = 0..n-1` | **50 个**：`pspmb2_0..pspmb6_9`（5×10）都命中 |

> 说明：`docs/104:160,184,247` 的 `{{SECRET_...}}` 是工具输出/文档中的占位显示；
> 容器里的原始字节就是上表第二行，用 hex 钉死（`param_win.rs` 的测试按字节断言）。

### A3.3 画成什么样 / 位置 / 尺寸

* **整屏**：`BASE = psscr00.rat`（fps 60、frame 140、fade_in 23、fade_out 55、
  priority 0xC212=49426，32 个对象）。头部对象：
  * obj0 `psbase.tbm`：640×480 全屏底图（center 320,240）
  * obj1..5 `psfbase2.t32`..`psfbase6.t32`：5 个角色面板（center 118,108），
    `pt` 首帧分别 `(200,135)`、`(9,22)`、`(9,248)`、`(392,22)`、`(392,248)`；
    关键帧有 `stretchY=0 → 100` 的展开淡入（各 6 帧）。
  * obj6 `psbtn00.t32`：**关闭按钮**，`buttonID=170`，center `(70,19)`，首帧 `pt=(251,417)`；
    `psbtn00.t32` 头实测 `posX=251, posY=417, W=140, H=?` 6 帧展开（t=0..26）。
  * obj7..31 全是 `pseff00.tbm / pseff02.t32 / pseff03.t32 / pseff04.tbm / pseff05.t32 /
    pseff06.t32` 的装饰/闪光效果（部分 `lMaster` 关联），不承载数据。
* **第二层**：`BASE2 = psscr01.rat`（fps 60、frame 140、fade_in 23、fade_out 55、
  priority 49745，1 个对象）= obj0 `pseff01.prm` 全屏 640×480 黑色实色幕
  （rgb=0，alpha 关键帧：t=0 FF → t=3 3C → t=7 00 → t=31 00 → t=40 A0 → t=54 FF）。
  入场 `0→23` tick 时从黑淡到透明，淡出 `23→55` 再黑回去 ⇒ 这就是参数窗的遮罩淡入淡出。
* **脸**：每个角色一个 `PsfNN_MM.rat`（例：`Psf02_02.rat` 288 B、1 对象
  `psf02_02.t32`、center `(112,88)`、首帧 `pt=(206,148)`，关键帧 `t=0 stretch=(120,0)`
  → `t=16..18` 展开到 100% → `t=25` 淡出）。各自有独立 `.rat` 时间轴；由
  `sub_414090(this,1)` 以 `50*(j+1)` ms 的错位统一 `SetEffect(1)`。
  它们不在显式的屏幕坐标表里 —— **坐标在各自 `.rat` 的关键帧 `pt` 里**。
* **数值条**：`pspmb<a>_<k>.t32` 是 **7×6 px 的小贴图**，`posX/posY` 写在 T32 头里
  （与 `psbtn00.t32` 同一套 T32 `0x0C/0x10` 字段）：
  * `PARAM#0=2`（第 1 个角色）：`pspmb2_0` 头 `pos=(302,335)`，`k` 每 +1 `posX += 7`；
    `pspmb2_9` 头 `pos=(365,335)`。
  * `PARAM#4=6`：`pspmb6_0` `pos=(494,448)` → `pspmb6_9` `(557,448)`。
  * 头里还有 `priority=0xC200`（`SetPriority(0x20000)` 会被再覆写成 0x20000，
    `docs/03` 记的是文件原始头）。
  * 即：条是「每角色最多 10 颗 7×6 的横向小方块」，起点 x = 302 + 7k（第 1 个角色）
    之类，由原版角色记录 `+16/+20` 算出的条数 `n` 决定画几颗。
  * 每张条由 `OpenGObj(buf, 0)` 打开（**不**自动 `SetEffect(1)`）；入场完成时
    `sub_414090(this,1)` 会按 `50*(j+1)` 给它们逐个 `SetEffect(1)`。
* **先后层序**：同一个 CGMan 内按 `priority` 升序：BASE 对象默认 priority（0 起）→
  FACE/BAR 被 `SetPriority(...,0x20000)`；BASE2 的 `.prm` 是另一个 `OpenGObj` 的
  独立 priority 49745。`sub=2` 的整个参数窗节点**压在 ADV 节点之上**（另一个 CGMan，
  后建后写）。**不是** 640×480 里的一个对话框。

### A3.4 谁关它 / 多久

`0x414170` OnMsg（伪 C 15690-15741）：

* `a2 == 0x4845`（`RAT_EFFECT_FINISHED`）且 `a3 == this+0x14`（BASE 的 GObj）：
  * `CGMan::IsShow(cman, BASE)` 为真 ⇒ `sub_414090(this, 1)`：
    对每个角色的每个对象 `SetEffect(cman, obj, 1, 50*(j+1), 0,0)`（`0x414090` 伪 C 15650-15672），
    并 `flags |= 1`（`this+0x1C`，即入场完成 / Esc 已武装）。
  * `IsShow` 为假 ⇒ `req+8 = 5; req+0xc = 0` ⇒ 节点出栈。
* `a2 == 0x48AB`（按钮消息）且 `a3 == 170`：
  `sub_414090(this, 0)`（给各对象 `SetEffect(..., 2, 50, 0,0)`）；
  `SetEffect(cman, BASE, 2, 0,0,0)`；`SetEffect(cman, BASE2, 2, 0,0,0)`；
  `flags &= ~1`。**这个分支不检查 `flags & 1`**。
* `0x414260` OnKeyDown：`a2 == 27`（Esc）且 `flags & 1` 非 0 ⇒ 清 bit0、
  `sub_4055B0(2)`（`PlaySysSE(2)`）、`PostMessageA(hwnd, 0x48AB, 0xAA /*170*/, 0)`。
* `0x413630` Update：`ms = sub_494D2C(dt*1000)`；`if (!(flags&1) && GetAsyncKeyState(17)&0x8001)
  ms *= 10`；`if (this+0xc) UpdateObjects(cman, ms); else return 0;`。
* `.rat` 时间：`OpenGObj(BASE/BASE2, 1)` 就是 `SetEffect(1)`：播放头 `0→fade_in(23)` 钳住。
  `SetEffect(2)`：`fade_in→fade_out(55)`，到线 `Show(0)`，再发一次 `0x4845`（这次 `IsShow` 假）
  ⇒ `req+8=5` 出栈。`CGRatObj::Update` 见 `RatScene::advance` / `sub_62094A10`。

⇒ **没有计时器/超时**：入场 23 tick 后**无限期停在 Armed**；按钮 170 随时可点
（入场中也行）；Esc 只在 Armed 后有效。出栈后 ADV 经 2 帧 `sub_428FF0` 态 1/2 恢复取指。

### A3.5 独立 `param` 场景（类型 10 的 standalone）与 `\ParamWin` 的关系

* `docs/98-最小模式辅助函数建档.md:232`、`modes/param.rs` 记的 ctor `0x413510` /
  vtable `0x4D3FD8` / Init `0x413680` / Update `0x413630` 就是同一个类。
* 独立场景经 `sub_405C70` 的 `case 10` 同样建这个类（`sub` 值来自独立入口的请求）；
  `modes/param.rs` 的 551 行实现（两层 BASE 的 CLI 窗口）就是按这个类写的。
* **本轮不硬接** `SceneKind::Param` 的 router：它还需要
  ① `router::rule_for(Param)` 规则；② 会话/单窗口的「整屏替换」路径（类似 `eyecatch`）；
  ③ 角色记录状态源（见 §B「没做」）。本轮只把 `\ParamWin` 这条覆盖层接上。

---

## A4 · 语料那 2 次 `\ParamWin`

用 `assets/list.txt` 的文件哈希反查容器脚本 + 在 `gadat001.pak` 全部条目里搜 `ParamWin`，
只命中 2 条（与 `docs/48abc` 的 2 次一致；两处行号是脚本原文行号）：

### `0224.scn`（`gadat001.pak #65`，hash `0x3ACED588`）

```text
 510  表情和图表会发生相应的变化。
 511  建议时不时来查看一下。
 512  @@)
 513  \Speaker(008)
 514  \Face(236,0,237,0)
 515  \Voice(GA213040,3)
 516  @1(
 517  ……啊，宇宙鲸回答我了。
 518  那么，就让我们看看大家都是怎么样的心情吧。
 519  @@)
 520  :L0224001
 521  \gfade(0,0,0.5)
 522  \ParamWin
 523  \SceneChg(3,24,0,0,0,0,0)
 524  \gfade(1,0,0.5)
 525  \Speaker(008)
 526  \Face(236,0,236,0)
 527  \Voice(GA213041,3)
 528  @1(
 529  ……差不多就是这个样子。
```

### `9997.scn`（`gadat001.pak #280`，hash `0x549A5551`）

```text
2693  \Speaker(008)
2694  \Face(236,0,237,0)
2695  \Voice(GAX01004,3)
2696  @1(
2697  我知道了。
2698  那么，请稍等一会儿。
2699  @@)
2700  \gfade(0,0,0.5)
2701  \ParamWin
2702  \SceneChg(3,24,0,0,0,0,0)
2703  \gfade(1,0,0.5)
2704  \Speaker(008)
2705  \Face(236,0,237,0)
2706  \Voice(GAX01005,3)
2707  @1(
2708  ……差不多就是这个样子。
```

⇒ 上下文：**「看大家心情/请稍等」→ 黑屏淡出 0.5s → `\ParamWin` → 背景换 24（3 类）→
淡入 0.5s → 回到原来的对话**。玩家若不关这个全屏参数窗，脚本就停在 §A1 的
`adv+0x130=10` 上（`\SceneChg` 不会执行）。两处都没有 `\Chapter`，所以本轮共享
`adv+0x134` 的一次性语义不会把这两处挡掉。

---

## B · 本轮接线（实现）

### B.1 驱动层（`apps/desktop/src/adv_driver.rs`）

* `AdvState` 新增 `pub param_win: bool`（无载荷；只写一次的一次性请求，Default=false）。
* `Action::ParamWin` 从合并空转臂中拆出：
  * 三态 `chapter_step == Idle`（与 `\Chapter` 共用 `adv+0x134`）→ 走两态到 `Shown`、
    `state.param_win = true`、`state.text_clear_seq += 1`；
  * 否则只推一态（`Released`），不重发、不再清锁存；
  * `side_effects += 1`；返回码 19 仍走既有 `FrameCost { code: 19, instr: "ParamWin" }`。
* 三态的逐态入口仍是 `AdvDriver::advance_chapter_step()`（同一个 `ChapterStep`）。

### B.2 表现层（`apps/desktop/src/modes/adv/param_win.rs` + `mod.rs`）

* 新模块 `param_win.rs`：
  * `resolve_param_table(assets)`：`ga_base.tbl [TEX32] PARAM` → `param.tbl [PARAM]`，
    读 `PATH/BASE/BASE2/FACE/BAR/PARAM#i`；**生产代码里没有任何 `.rat`/`.t32` 文件名字面量**。
  * `ParamTable::face_name(i, record0)` / `bar_name(i, k)` / `bar_count(record16, record20)`：
    把 §A3.2 的公式落成纯函数（目前只被测试用，因为角色记录源还没接）。
  * `ParamWindow`：两个 `RatScene`（BASE → BASE2，`scene_from_rat` 带 `.prm`）；
    相位机 `Entering → Armed → Leaving → Finished`；`tick(ms, ctrl)`（入场段 Ctrl×10，
    入场后不加速）、`press_escape()`（仅 Armed）、`click(x,y)`（`RatScene::click_button_at`
    → `RatButtonManager` 命中 → `button_id == 170`，入场中也有效）、`ensure_loaded`、
    `sprites`、`drain_textures`。
  * **时长来自 `.rat` 头**（`fade_in`/`fade_out`/`fps`），没有毫秒常量；**没有超时**。
* `mod.rs` 集成（与 `chapter_card` 同形）：
  * `AdvScene` 新增 `param_win: Option<ParamWindow>`、`param_win_started`、`param_win_gc`；
  * `tick()`：`param_win_should_start()` → `start_param_win()`（读路由表 + 两层 `.rat`）；
    在屏时 `win.tick(ms, skip_held)` 后**早退**（ADV 整帧冻结）；结束 → 移入 `param_win_gc`；
  * `handle()`：在 eyecatch 之后、章节卡之前，参数窗在屏时吞掉全部输入：
    `Cancel → press_escape()`、`Click{x,y} → click(x,y)`、`SkipHeld → 记 Ctrl`；
  * `busy()` 加 `param_win.is_some()`；`advance()` 门闸加 `param_win.is_some()`；
  * `sprites()`：`push_chapter_card` 之后 `push_param_win`（在指针之前），并 GC 释放贴图；
  * `release_gpu()`：在屏 + GC 的参数窗贴图都释放。
* `rat_layer.rs` 两个**新增**辅助（不动既有逻辑）：`RatScene::click_button_at(x,y)`
  （复用 `plan_frame_dual_with_prm` + `RatButtonManager::click_at`）、
  `#[cfg(test)] scene_with_table_without_gpu`。

### B.3 没做的（诚实名单）

1. **FACE / BAR 不在本轮画面里。** 格式、参数、条数公式、名称表、坐标（T32 头 / 各自
   `.rat`）都已逆清，但它们的输入是 `game+0x776` 的 5×48 字节**角色状态记录**
   （`+0` / `+16` / `+20`）；该记录来自存档 632 字节槽位块（`sub_415B00`：
   `*(this[5]+4)+632*this[9]+32+588` 的 48 字节向量；`sub_415B00` 伪 C 17012-17036）。
   本移植没有这个状态模型，也没有「一个 CGMan 里装多个嵌套 `.rat`」的合成器。
   硬造 5 条记录去画脸/条 = 造假，因此只画两层 BASE，不假装有脸/数值条。
   还差的东西：①`SaveData`/进度里 5 条 48 字节记录的解析与来源；②一张能承载
   BASE + 5×(FACE + n×BAR) 多个 RatScene 的同屏合成（当前 `ParamWindow` 已经能放 N 层，
   但没有任何代码给 FACE/BAR 产出条目名——`face_name/bar_name/bar_count` 是纯函数，
   等记录源）；③`SetEffect(1)` 的 `50*(j+1)` 错位入场与 `SetEffect(2)` 的退场编排。
2. **独立 `param`（`SceneKind::Param`）的 router / 会话切换** 本轮不动（见 §A3.5）。
3. **`flags |= 1` 的精确时刻**：本实现在 BASE 入场冻结（`RatScene::is_frozen()`）时
   进 `Armed`；原版是 `0x4845` 消息 + `IsShow` 真时调 `sub_414090(this,1)` 置位。
   对只有两层的我们，这两个时刻相同；接 FACE/BAR 后要把「给各对象 SetEffect(1)」
   也放到这一刻。
4. **`PlaySysSE(2)` 的 Esc 系统音**：本轮没有在 `press_escape` 里播（`AdvScene`
   已有 `sfx`，但 `ParamWindow` 不持有它；等下一轮接）。
5. **`req+8=4`**（`0x429055`）与 `\Chapter` 的 `0x4290DA` 一样，是「场景请求记录 state
   字段」，`sub_404B20` 的 switch 只认 1/5，没有消费者；只记录不复刻。

---

## C · 测试与变异

新增测试（全部在 `cargo test -p desktop --bin desktop` 里，无 `assert!(true)`）：

| 测试 | 钉住的决策 |
|---|---|
| `adv_driver::machine_code_semantics_tests::paramwin_clears_the_latch_and_requests_the_window` | `\ParamWin` 清锁存（`text_clear_seq += 1`）+ `state.param_win` + FrameCost 19 + 恢复取指 |
| `...::second_paramwin_does_not_reissue_the_request` | 第二条只释放（`adv+0x134` → Released），不重发、不再清锁存 |
| `...::paramwin_after_chapter_does_not_reissue` | `\Chapter` / `\ParamWin` 共用 `adv+0x134` 的一次性语义 |
| `modes::adv::param_win::tests::escape_before_armed_is_ignored` | Esc 的 `flags & 1` 门槛 |
| `...::escape_after_armed_fades_out_and_finishes` | Armed → Esc → Leaving → Show(0) → Finished |
| `...::waits_for_input_forever_without_a_timeout` | 原版无超时：100 秒无输入仍 Armed |
| `...::duration_comes_from_the_rat_not_from_constants` | 时长只由 `.rat` 的 `fade_in/fade_out/fps` 得出 |
| `...::ctrl_boost_only_while_entering` | `0x41364C` 的 Ctrl×10 只在入场段（`!(flags&1)`） |
| `...::close_button_is_170_only` | 只有按钮 170（`0x414170` 的 `0x48AB/170`）能点关；窗外点击不关 |
| `...::clicking_close_during_entry_still_leaves` | `0x48AB` 分支没有 `flags&1` 门槛（与 Esc 的区别） |
| `...::bar_count_matches_the_original_formula` | 条数公式 `(11*rec16-1)/max(1,rec20)` 截 0..=10 |
| `...::template_rendering_follows_wsprintf_d` | `FACE` 的 `%02d` 补零、`%d`、`%%` |
| `...::resolve_param_table_reads_real_container` | 真容器上 `param.tbl` 路由出的 `BASE/BASE2` 可读可解析；`BAR` 模板按字节钉死；`face_name/bar_name` 的参 |
| `modes::adv::param_win_overlay_tests::paramwin_freezes_the_script_and_clears_the_latch` | 在屏时 ADV 整帧冻结 / 台词不露出 / 不自动结束 / `busy()` 保活 |
| `...::escape_closes_the_window_and_the_script_resumes` | 入场后 Esc 关窗 → 出栈 → 脚本恢复拿到 L2、锁存重新点亮 |
| `...::paramwin_entries_come_from_the_table_not_a_literal` | 生产代码无资源名字面量；真容器两条 BASE 可读可解析 |
| `...::paramwin_is_pushed_above_the_chapter_card_and_below_the_cursor` | `sprites()` 层序：build < chapter_card < param_win < cursor |

变异验证（每条：改生产代码 → 跑对应测试 → 应红 → 改回；日志在
`_tmp/wire-param-win/`）：

* M1：`Action::ParamWin` 的 `text_clear_seq.wrapping_add(1)` 注释掉 → 驱动测试红（锁存清 0 失败）。
* M2：去掉 `state.param_win = true` → 驱动测试红（请求不再发出）。
* M3：`press_escape` 去掉 `phase == Armed` 判断 → `escape_before_armed_is_ignored` 红。
* M4：`click` 里 `hit == Some(BUTTON_CLOSE)` 改成任意按钮/去掉命中判断 → 按钮测试红。

（实际跑的变异与结果见交付报告 / `_tmp/wire-param-win/mutation-*.log`。）

---

## D · 相关旧文档勘误

* `docs/104:182` 说 `\ParamWin` 与独立 `param` 是「两条不同的链」：**入口不同，
  落地同类**（都 `0x413510` / vtable `0x4D3FD8`）；`\ParamWin` 的 `sub=2` 是压栈，
  所以 ADV 冻结，出栈后恢复。
* `docs/48abc:1245-1247` 「`game+796` 队列消费方未确认」：本文 §A2 已确认
  （`sub_404B20` → `sub_405C70` case 10）；该条可改判为已确认。
* `docs/98:232` 的「`Esc` 仅在 leaving 时生效」措辞不准确：`flags & 1` 在
  **入场完成**（`sub_414090(this,1)`）时置位，按钮 170 的 `0x48AB` 分支才把它清零；
  所以 Esc 在**入场完成后、点关闭之前**有效，而不是「退场中」有效。
* 旧文档的 `FACE` 描述「每角色每表情一张」修正为：每个角色记录只打开**一个** FACE 名
  （`PARAM#i` × `record+0 + 2`）；容器里 25 个 `PsfNN_MM.rat` 是 5×5 全集。
* 旧文档的 `BAR` 名字里多了一个 `s`（`psspmb`）：容器原始 14 字节是 `pspmb%d_%d.t32`；
  按 `pspmb` 查，50 个 `pspmb2_0..pspmb6_9` 全部命中。
