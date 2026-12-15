# 113 — 标题影片（`LOGO_MOVIE` / `OP_MOVIE`）与鉴赏 Movie 条目接线

> 任务：维护者报「**视频有问题，gadat100.pak 没有放**」。
> 范围：A 逆清原版标题影片（`type 9` movie director 的请求、跳过、播完去向）；
> B 实现标题 `LOGO_MOVIE` 全屏播放 + 鉴赏 `AlbumAction::PlayMovie` 真播放。
> 本轮**没有启动任何游戏进程**（`GA_chs.exe` / `GA_chs_window.exe` / `desktop.exe` 都没跑），
> 没有 commit / push。临时文件：`_tmp/impl-title-movies/`。

---

## 0. 一句话结论

* `title.tbl [TITLE] LOGO_MOVIE = 0`、`OP_MOVIE = 2`（`gadat000.pak#20`，`title.tbl`）。
* 标题 director `0x41A2D0`（vtable `0x4D431C`）init `0x41A470` 把两个值写成 16 位字段：
  **`LOGO_MOVIE → this+0x28`（`0x41A65E`）、`OP_MOVIE → this+0x2A`（`0x41A66F`）**。
* 第一次 update（`0x41A970`）在 `flags & 1` 时写请求
  **`{type=9, arg1=2, arg2=1, arg3=0x10000 | LOGO_MOVIE}`**（`0x41A9F3..0x41AA11`）到
  `[global+0x31C]`（`+796`）——**`arg3` 低 16 位就是 `movie.tbl` 的 id（0 → `gadat100.pak`）**。
* `arg1 = 2` 在 `0x405C70` 里是「**压栈**」：保留标题 director，把 `type 9` movie director
  （ctor `0x412E30`、vtable **`0x4D3F24`**）压在栈顶；`flags += 0` 变成
  `flags = (flags & 0xFFFBFFFE) | 0x40000`，节点状态置 4（`0x41AA14..0x41AA27`）。
* `type 9`（`0x412FC0`）只做：**`LOWORD(req[3])` → `movie.tbl` id → `PATH+文件名` → `CDShow` 全屏播**；
  **`HIWORD(req[3]) != 0` ⇒ `this+0x170`(=368) = 1 ⇒ 允许 Esc**（`0x412FE5..0x412FF1`）。
  标题传 `0x10000 | id` ⇒ **Esc 可跳过**；Esc → `0x413400`（`a2 == 27`）→ `CDShow::Abort` + 状态 5。
* 播完（消息 `18502`）状态 5 → `0x404B20` **弹栈**（`case 5`）→ 下面仍是标题 director，
  同一拍调它的 update：走 `flags & 0x40000` 分支 → 标题 `.rat` 没 Show 就
  `sub_41ACA0` = `SetEffect(1)` + `sub_41AB70(this,1)` 起标题 BGM；然后清 `0x40000`、显示光标。
  ⇒ **标题 LOGO 播完回标题（带淡入 + BGM），不是停在影片、也不会再播一次**。
* **`OP_MOVIE` 在本版二进制里只写不读**：全 `.exe` 对 `this+0x2A` 的唯一访问是 `0x41A66F` 的写；
  `0x41A664` 的 `GetIntFromKey("OP_MOVIE")` 是字符串唯一引用。⇒ **原版不播 OP_MOVIE**。
  （`docs/81` §3.3 的「标题会条件性播 LOGO_MOVIE/OP_MOVIE」对 OP 一半是过读；`docs/85` §4.1 的
  「refs=0」是扫 imm32 的方式问题，按槽位间接确有 1 处引用，但它只是写字段。）
* 标题 **何时播 LOGO**：`sub_41A470(this, req)` 里
  `if (*(DWORD*)(req+12) == 0) this+28 |= 1; else sub_41ACA0(this);`。
  * 启动：`0x4050A0` 写 `{8, 1, 1, 0}`（payload=0）→ 播；
  * `\Exit(4)`：`0x423686` 走 `{type=8, sub=1, stage=1, payload=0}` → 播；
  * 标题子界面返回（`\Exit(4)` 以外的 `RequestScene(8,1,1)`，如 GoTitle 对话框 `0x40B3BC`）→
    `req[3]=1` → **不播**，直接 `SetEffect(1)` + BGM。
* 鉴赏 Movie 条目：`Album` 状态机 `0x407E4C..0x407E6B` 读条目偏移 `+4` 的 16 位 `MOVIE` 值 →
  `or eax, 0x10000; push eax; push 2; push 9; call 0x40B210` = **`RequestScene(9, 2, 0x10000 | movie_id)`**
  ——与标题 LOGO 完全同一条通路；`movie_id` 直接是 `movie.tbl` id（**不是 ±1**），
  播完/跳过同样回到压在下面的鉴赏 director（`AlbumState` 保留）。

---

## 1. A1 — 标题 director 状态机（`0x41A2D0` / `0x41A470` / `0x41A970`）

数据（`gadat000.pak` #20 = `title.tbl`，`ga_base.tbl [TEX32] TITLE`）：
```
[TITLE]
  TITLE      = 'dat\gadat032.pak+ptscr00.rat'
  TINY       = 'dat\gadat032.pak+ptscr01.rat'
  LOGO_MOVIE = '0'
  OP_MOVIE   = '2'
  BGM        = 'dat\gadat010.pak+title.wav'
```

### 1.1 init `0x41A470`（vtable[1]；伪 C `GA_chs_window.c:20885`）

| 地址 | 行为 |
|---|---|
| `0x41A492` | `*(a2?)` → `[this+8]`；`[this+12]` 旧 CGMan 释放 |
| `0x41A5AC..` | `OpenSection("TEX32"/"TEX16")`；`GetStrFromKey("TITLE")`；打开 `title.tbl` |
| **`0x41A65C..0x41A65E`** | `GetIntFromKey("LOGO_MOVIE")` → **`mov word [ebx+0x28], ax`** |
| **`0x41A66D..0x41A66F`** | `GetIntFromKey("OP_MOVIE")` → **`mov word [ebx+0x2A], ax`** |
| `0x41A676..0x41A68D` | `[save+0x308]+0x3C` 非 0 → `TITLE`（`ptscr00.rat`），0 → `TINY`（`ptscr01.rat`） |
| `0x41A7??` | `CGMan::OpenGObj(title rat, 0)` → `[this+44]`；读 `BGM` 到 `[this+64]` |
| `0x41A8F?`（伪 C 21075-21086） | `if (*(DWORD*)(a2+12)) sub_41ACA0(this); else [this+28] |= 1;` |
| 末尾 | `*(a2+8) = 3`（节点状态 = 3） |

`a2` = 节点里的请求副本（`0x405C70` 调 `vtable[1](director, node+8)`），`a2+12` 就是 `req[3]`（payload）。

### 1.2 update `0x41A970`（vtable[3]；伪 C `GA_chs_window.c:21142`）

`v4 = flags = [this+28]`（每帧先清 `0xEFFFFFFF`）：

1. **`flags & 1`**（刚 init 完、`req[3]==0`）：
   ```asm
   0041A9F3  mov ax, word ptr [esi + 0x28]   ; LOGO_MOVIE（u16）
   0041A9F7  mov ecx, 9
   0041A9FC  mov dword ptr [ebx], ecx        ; req[0] = 9  (movie director)
   0041A9FE  mov edx, 2
   0041AA03  or  eax, 0x10000
   0041AA08  mov dword ptr [ebx + 4], edx    ; req[1] = 2  (sub=2 → 压栈保留旧 director)
   0041AA0B  mov dword ptr [ebx + 8], edi    ; req[2] = 1
   0041AA0E  mov dword ptr [ebx + 0xc], eax  ; req[3] = 0x10000 | LOGO_MOVIE
   0041AA11  mov ecx, dword ptr [esi + 8]
   0041AA14  mov dword ptr [ecx + 8], 4      ; 本节点状态 → 4（“等子 director 返回”）
   0041AA1B  mov edx, dword ptr [esi + 0x1c] ; flags
   0041AA1E  and edx, 0xfffffffe             ; 清 bit0
   0041AA21  or  edx, 0x40000                ; 置 bit18（影片播放中）
   0041AA27  mov dword ptr [esi + 0x1c], edx
   ```
   同时 `CD3DCursor::Show(0)`（隐藏光标）。`ebx = *(DWORD*)([this+4] + 796)` = 全局请求结构。
2. **`flags & 0x40000`**（从子 director 返回后）：
   * `flags & 0x80000` → 清它；`[node+12] & 8`（子菜单返回标记）→ 写 `{8,1,1,1}` 并 return。
   * `flags & 0x100000` → 清它；`[node+12] == 1` → `sub_41ACE0(this)`（`SetEffect(2)` + `sub_41AB70(0)`
     = 停 BGM 淡出）+ 隐藏光标 + return。
   * `CGMan::IsShow([this+44])`（标题 rat 是否正在显示）：
     * **false**（首进标题 / LOGO 刚播完，`.rat` 还只是 `OpenGObj(...,0)`）→ **`sub_41ACA0(this)`**：
       `CGMan::SetEffect(title CGMan, title rat, 1, 0,0,0)`（`SetEffect(1)` 入场）+ `sub_41AB70(this,1)`
       （起标题 BGM：`CDS::OpenWave(BGM, 8)` + `SetVolume` + `PlayWave(...,0,3000)`）；`flags |= 0x1000000`。
     * **true**（从子菜单返回、或标题已显示）→ **`sub_41AB70(this,1)`**（只起 BGM / 若静音标志则设 15 s 定时器）。
   * 清 `0x40000`，`CD3DCursor::Show(1)`。
3. 最后 `CGMan::UpdateObjects(cgman, dt)`。

⇒ **LOGO_MOVIE 播完后**：第一拍走 (2) 的 IsShow==false 分支 → 对标题 `.rat` 来一次
`SetEffect(1)`（从 tick 0 淡入）+ 起 BGM，清 `0x40000`；光标恢复。**没有第二次 LOGO 请求。**

### 1.3 消息 `sub_41B060`（0x48AB / 0x4845 / 0x4853 / 0x5849）

* `18603 (0x48AB)`：菜单/对话框点选：`a3 ∈ {1,2,4}` → `sub_41ACE0`（`SetEffect(2)` + BGM 淡出）
  并 `flags |= 0x20000 | 0x10000000`；`a3 == 3` 多置 `flags |= 0x80000`；`a3 == 5` →
  `sub_41AB70(0)` + `sub_41AD20(this,5)`（`{4,3,1,1}` dialog）+ `flags |= 0x140000`。
  这些 `sub_41AD20` case 1..4 写的 `req[3]` 都是 0（config/load/appendix），但它们走的是
  「标题 director 自己内部压 dialog」的路径，**不会重新进标题 init**，所以也不会重播 LOGO。
* `18501 (0x4845)` RAT_EFFECT_FINISHED：标题对象淡出完成（`!IsShow`）后：
  * `flags & 0x2000000` 且 `flags & 0x20000` → `sub_41AD20(this, this+56 存的 a3)` 写目标子 director 请求，
    `flags = (flags & 0xFFF9FFFF) | 0x40000`（等子 director 返回，仍无 bit0 → 不重播 LOGO）；
  * `flags & 0x100000` → 调全局 `vtable+128`（退出程序）。
* `18515 (0x4853)` 是 BGM 波形结束事件（`a3 == this+24`）。

### 1.4 `type 9` 在栈上的生命周期（`0x405C70` / `0x404B20` / `0x404CA0`）

* `0x405C70`（建 director）读 `a2[1]`（sub）：
  * `sub == 1` → 清空旧节点链表（整屏替换，如 `\Exit(4)` → title）；
  * `sub ∈ {2,3}` → **只往栈顶压一个新节点**（`0x405C70:4083-4148`），旧 director 保留在链表里。
  * 新节点内容：`+8 req[0..3]`，`+24 director 指针`，`+16` = 状态（`req[2]` 槽位）。
    调 `vtable[1](director, node+8)`（init）；`0x405C70` 的 case 9 =
    `sub_412E30(this)` ctor（`0x188` 字节）。
* `0x404B20` 每帧：`v5 = 栈顶`；先调 `vtable[3]`（update）；然后按 `*(v5+16)` 状态分派：
  * `1` → `vtable[4]`（`0x41AB60` = `CGMan::Render`）→ 渲染；
  * `5` → **弹栈**：把节点从链表摘掉、`operator delete`；然后回到新栈顶调它的
    `vtable[3](dt)`（`0x404B20:3144-3173`）—— 这就是「movie 结束后标题同一拍被 update」。
  * 其它（含 4）→ `CGMan::UpdateObjects`（全局 CGMan）。

### 1.5 `OP_MOVIE` 的核对方法

```powershell
python tools/disasm.py 41A2D0 -n 60        # ctor：+0x28/+0x2a 清零、+0x2c 等
# 在 0x41A2D0..0x41B1D0（title 类全部函数）里按 [reg+0x2a] 扫：
#   0x41A66F  mov word ptr [ebx + 0x2a], ax   ← 唯一访问（写）
# 对在整个 .text 里搜 0x41A66F 之后有没有读 → 无
```
* `0x41A65E` 写 `+0x28`，`0x41A66F` 写 `+0x2A`；`+0x28` 在 `0x41A9F3` 被读（LOGO 请求），
  `+0x2A` **没有读者**。
* 字符串 `"OP_MOVIE"`（`0x4E25E0`）全二进制只有 `0x41A664`（`mov edx, [0x4D4314]` → 槽位间接）一处引用；
  槽位本身（`0x4D4314`）被 `0x41A664` 读一次 → 最终用途就是上面那次 `GetIntFromKey`，然后写进死字段。
* 因此 `docs/81` §3.3 的「LOGO_MOVIE / OP_MOVIE 两个影片号」正确；§0/§3 里「LOGO/OP 影片」的说法对 OP 应改注为
  **「OP_MOVIE 被读取并存储但从未被使用（本版本不播）」**。

---

## 2. A2 — `type 9`（movie director）：`0x412E30` / `0x4D3F24` / `0x412FC0` / `0x4132C0` / `0x413400`

> 修正：`docs/29-模式窗口表.md:123` 记 type 9 的 vtable 为 `0x4D424C` —— 那是 `0x418E70/0x418F40`
> 那组函数的 vtable（SLG 结算类共用）；**type 9 的真实 vtable 是 `0x4D3F24`**
> （ctor `0x412E30` 在 `0x412E9E` `mov [esi], 0x4D3F24`；`0x405C70` case 9 调 `sub_412E30`）。

```
vtable 0x4D3F24: [0]=0x412EE0 (dtor) [1]=0x412FC0 (init) [3]=0x4132C0 (update)
                 [12]=0x413400 (OnKeyDown)  [13]=0x412700 (空桩)
```

### 2.1 init `0x412FC0(this, req)`

| 地址 | 行为 |
|---|---|
| `0x412FE2` | `[this+8] = req`（指向节点请求副本） |
| **`0x412FE5..0x412FF1`** | `ecx = req[3] >> 16; neg/sbb/neg` → **`[this+0x170] = (HIWORD(req[3]) != 0) ? 1 : 0`** |
| **`0x412FF7`** | `dx = LOWORD(req[3])`（**影片 id**，`(int16)`） |
| `0x412FFE..0x413039` | `OpenSection("BASE")` → `GetStrFromKey("MOVIE")`（`0x4D3F18`/`0x4D3F1C`），失败返回 `0xF1FF0000` |
| `0x413045..` | 打开 `movie.tbl`，`OpenSection("MOVIE")`，`GetStrFromIdx(..., (__int16)dx)`，`PATH + 值` 拼成路径 |
| 末尾 | `*(req+8) = 3`（节点状态 3 = 等 update 起播） |

### 2.2 update `0x4132C0` 与结束

* `req[8] == 3` 且 `flags & 1 == 0`：置 `flags |= 1`、清屏、`CD3DFrame::Pause(1)`、
  `CDShow::SetParentState`、`CDShow::Load(路径)`：
  * 失败 → `Pause(0)`、`*(req+8) = 5`、`*(req+12) = 0`、return（**失败回退，不卡死**）；
  * 成功后 `sub_40C610(...)` + `CDShow::Play(IsFullScreen)`；`Play` 失败 → 同样 `state=5, req[12]=0`。
* `0x413490`：消息 **`18502`（0x4846）且 a3 == 1**（CDShow 播完）→ `Release_impl`（若 flags&0x10）
  + `Pause(0)` + **`state=5` + `req[12]=0`**。
* `0x413400`（vtable[12]）：**`a2 == 27`（VK_ESCAPE）且 `[this+0x170] != 0`** →
  `CDShow::Abort` + `Pause(0)` + **`state=5` + `req[12]=0`**。其它键（含 Ctrl 17）什么都不做。
  * 所以「能不能跳过」完全由 `req[3]` 高 16 位决定；标题与鉴赏都传 `0x10000 | id` ⇒ **都可以 Esc 跳过**。
  * `0x413450`（另一入口）同样 `Abort` + 状态 5（不看 `[+0x170]`）。

### 2.3 回到哪里

`state=5` 被 `0x404B20` 看见 → 弹栈 → 栈顶是压着的标题 director（或鉴赏 director）→
同一拍照常 update。**不需要 `type 9` 自己记返回地址**；`sub=2` 压栈时旧节点一直在链表里。
* 标题：见 §1.2(2)（rat 没显示 → `SetEffect(1)` + 起 BGM，清 `0x40000`）。
* 鉴赏：`Album` director 的 update 下一拍照旧（`AlbumState` 在 Rust 侧即 `SceneState.album`，跨场景保留）。

---

## 3. A3 — 鉴赏 `AlbumAction::PlayMovie`

`GA_chs_window` 里 `0x407E4C..0x407E6B`（Album director 的按钮处理）：
```asm
00407E4C  mov eax, dword ptr [esi + 0x2c]     ; 指向当前条目（表项）
00407E4F  mov ecx, dword ptr [esi + 0x34]     ; Album.tbl 条目表基址
00407E52  lea eax, [eax + eax*2]
00407E55  lea edx, [eax + eax*4]
00407E58  xor eax, eax
00407E5A  mov ax, word ptr [ecx + edx*4 + 4]  ; 条目的 MOVIE 值（16 位）
00407E5F  mov ecx, dword ptr [esi]
00407E61  or  eax, 0x10000
00407E66  push eax
00407E67  push 2
00407E69  push 9
00407E6B  call 0x40b210                       ; RequestScene(9, 2, 0x10000 | movie_id)
```
* `0x40B210` = `RequestScene(type, sub, arg3)`（`docs/81` §5.13.4）：写 `{type, sub, 1, arg3}` 到
  `[adv+0x31C]` → `0x404B20` 取走 → `0x405C70`。
* `type=9` → `sub_412E30`；`sub=2` → 压栈（保留鉴赏）；`arg3=0x10000|id` → **Esc 可跳过**；
  `LOWORD(arg3)=id` → **直接查 `movie.tbl` 的 ordinal id**（`GetStrFromIdx` 按记录 id 找，不是数组下标），
  **无 ±1 偏移**。
* 对照：`Album.tbl` 实测 `MIL015/016/017` 的 `MOVIE` = `6/14/26` → `gadat106.pak / gadat114.pak / gadat126.pak`
  （本仓 `resolve_movie_file(6/14/26)` 与 `get_by_id_str("MOVIE", n)`；见 album 测试）。
* 播完 / Esc → `type 9` 弹栈回鉴赏 director（§2.3），`AlbumState`（页码/BGM/放大态）不重建。

---

## 4. A4 — ADV 的 `\Movie(n)` 与本次重构

* `\Movie(n)` 原版：`sub_429E90` 写 `{type=9, arg1=2, arg2=1, arg3=n | 0x10000}`（`docs/81` §5.30、docs/110）——
  **与标题 LOGO、鉴赏 Movie 是同一个 `type 9` director**。
* 我方 `modes/adv/mod.rs` 的 `Advance::Movie { n }` → `start_movie(n)` → `movie_scene::MovieScene::open(n, assets)`
  → 真脚本 `\movie(0)` 起播测试（`modes::adv::movie_scene_tests::movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame`）
  本轮重跑通过。本轮 **没有改** `adv/mod.rs` / `adv_driver.rs` / `progress.rs`。
* 「gadat100.pak 没有放」在 ADV 路径上是通的（`\movie(0)` 测试用真脚本 + 真 gadat100），
  缺的是**标题的 LOGO_MOVIE(0)**（以及鉴赏 Movie 条目的真播放）。

---

## 5. B — 实现

### 5.1 公共播放器下沉到 `fmt-movie`：`MoviePlayer`

* 新增 `crates/fmt-movie/src/player.rs`：`MoviePlayer`
  （`open(path) -> Result<_, MovieError>`、`tick(dt_ms)`、`request_skip()`、`is_finished()`、
  `current_index()`、`total_frames()`、`fps()`、`frame_size()`、`surface() -> Option<&fmt_image::Surface>`、
  `take_dirty()`、`has_frame()`、`decode_error()`、`skip_requested()`、`frames_decoded()`）。
  逻辑从原 `adv/movie_scene.rs::MovieScene` **原样搬出**（dt 累加、`target = floor(elapsed*fps/1000)`、
  只在换帧时拉解码器、EOF 后停最后一帧直到总时长、畸形 fps/解码错误 → `finished`、Esc 立即结束）。
  文件打不开 → `MovieError::Io`；首扇区不识别/坏流 → `MovieError::Decode`。
* `crates/fmt-movie/Cargo.toml` 新增对 `fmt-image` 的路径依赖（零外部依赖的 `Surface{width,height,pixels}`）。
  `MovieDecoder` / `MovieInfo` / `MovieFrame` API 不变；`fmt-movie` 原 12 + 3 + 1 测试不变通过。

### 5.2 共享影片层：`apps/desktop/src/modes/title/movie.rs`

* `resolve_movie_file(assets, n)`：`Assets::resource_index()` → `BASE/MOVIE` → `movie.tbl` →
  `PATH + get_by_id_str("MOVIE", n)` → `assets.dir().join(file)`。**全 crate 只此一份**
  （ADV 的 `movie_scene.rs` 也改用它；`pub(crate) mod movie` 在 title/mod.rs）。
  没有 `gadat1NN.pak` / `movie.tbl` 字面量。
* `read_title_movie_ids(assets)`：`resource_index().title_table()`（`TEX32.TITLE`）→ `read_path` →
  `Iidx::get_int("TITLE","LOGO_MOVIE"/"OP_MOVIE")`（缺键按原版 `GetIntFromKey` 返回 0）。
* `MovieLayer`：`MoviePlayer` 的 GPU 包装（首帧 `Renderer::upload`、后续 `take_dirty()` 时
  `update_texture`，失败则重建；640×480 等比居中 + 非 4:3 黑底信箱；`quads()` 只拼四边形；`drain_textures()`）。
* `TitleMovie`：`{movie_id, entry, layer, skippable}`；`open(movie_id, assets, skippable)`。

### 5.3 ADV 的 `MovieScene` 变薄

`apps/desktop/src/modes/adv/movie_scene.rs`：`MovieScene` 现在只保留 `{n, entry, layer, ctrl_held}`，
全部方法委托 `MovieLayer`/`MoviePlayer`。**公开 API 与日志/测试语义不变**
（`open / movie_number / entry / is_finished / current_index / total_frames / fps / frame_size /
decode_error / request_skip / skip_requested / set_ctrl_held / ctrl_held / has_frame / tick /
sprites / drain_textures`），`adv/mod.rs` 一行未改。原 4 条 `movie_scene::tests` + 3 条
`movie_scene_tests` 全绿。

### 5.4 标题 / 鉴赏接线（`modes/title/state.rs` + `modes/title/mod.rs`）

| 位置 | 改动 | 原版依据 |
|---|---|---|
| `SceneState.movie: Option<TitleMovie>` | 在屏影片；`Some` ⇒ 全屏只画/只推/只响应 Esc | `type 9` 压栈 |
| `start_movie(movie_id, reason)` | `ensure_assets()` → `TitleMovie::open(..., true)`；失败只打印 → 返回 false（回退不卡） | `0x412FC0` Load 失败 → state 5；本移植更宽松：直接当没影片 |
| `start_logo_movie()` | 读 `title.tbl` 的 `LOGO_MOVIE`（缺失/读表失败 → 打日志回退）；`LOGO_MOVIE >= 0` → `start_movie(logo, "标题 LOGO_MOVIE")`；`OP_MOVIE` 只打印不播 | `0x41A9F3`；OP 无读者 |
| `windowed_title` on_ready | `play_logo_movie = scene == DEFAULT_SCENE && tick.is_none()` → `state.start_logo_movie()`（`--tick N` 冻结截图不播） | 启动 req[3]=0 |
| `windowed_game` on_ready | 首进标题 `state.start_logo_movie()` | 启动 req[3]=0 |
| `enter_title(..., play_logo_movie)` | `AdvToTitle`（`\Exit(4)`）传 `true`；`OverlayToTitle`（GoTitle 对话框）传 `false` | `\Exit(4)` payload=0；GoTitle `0x40B3BC RequestScene(8,1,1)` payload=1 |
| `advanced_by(dt)` 顶部 | `movie.is_some()` → 只 `movie.tick(dt_ms)` + `retire_movie_if_finished()`，`return`（标题/鉴赏时间轴冻结） | movie director 在栈顶时下层 update 不被调 |
| `retire_movie_if_finished()` | 播完 / 解码错 / 跳过 → `take()`，贴图进 `stale_textures`，日志区分三态 | `state=5` 弹栈 |
| `frame_sprites` 顶部 | 影片在屏 → 不 `apply_pending`，只 `advance_by + prepare_gpu + sprites` | — |
| `prepare_gpu` | 先 `flush_stale_textures`；影片在屏 → `movie.sprites(renderer)` 上传/更新后 return | — |
| `sprites()` 顶部 | 影片在屏 → `movie.quads()`（标题/鉴赏 rat 全部不提交） | `CDShow` 全屏覆盖 |
| `handle` 顶部 | `movie.is_some()` → `handle_movie_input(event)`：`Cancel`（Esc）→ `skippable` 时 `request_skip()`；`SkipHeld` 只打印不加速；其余吞掉 | `0x413400`（只 VK 27） |
| `apply_album_action(PlayMovie)` | 不再打印「跳过」：`start_movie(movie_id as i64, "ALBUM Movie")`；`AlbumState` 保留 | `0x407E6B RequestScene(9,2,0x10000|id)` |
| `is_shot_ready` | `!movie_active() && …`（影片期间 GA_SHOT_DIR 不把标题截成 `ptscr00.png`） | — |
| `mod.rs` `push_cursor` × 3 处 + `pump_phase` Title | 影片在屏不压光标（`CD3DCursor::Show(0)`） | `0x41A9??` / `0x412E30` ctor |
| `sync_title_bgm` | 影片在屏算 `leaving` → 停标题 BGM；影片结束（`movie_active()==false`）才 `start_title_bgm()` | `sub_41AB70` 在标题 Show 后 / LOGO 播完后才调 |
| `windowed_game` 初始 BGM | `initial_bgm = None`（不再开窗即起 BGM；由 `sync_title_bgm` 在无影片/影片结束后起） | 同上 |
| `windowed_title` BGM | 改为 `Rc<RefCell<Option<BackgroundBgm>>>`，`on_ready`/`on_frame` 调 `sync_title_bgm` | 同上 |

**没有做**（如实列缺口）：
* **影片音频（MP2）**：`fmt-movie` 仍未解音频（PES 计数丢弃）。原版 `CDShow` 走 DirectShow MPEG Audio Decoder；
  本轮没加 `oxideav-mp2`。→ 影片静音（与 ADV `\Movie` 当前一致）。
* **`OP_MOVIE`**：原版本版本没有消费者，不播（不是漏做）。
* **`\Exit(4)` 时 `TINY`/`TITLE` 按结局旗标选择**：既有代码本就没有该分支（`DEFAULT_TITLE_SCENE` 固定
  `ptscr00.rat`）；不在本轮范围，未改。
* **标题 LOGO 的「帧级 fade」**：原版标题 `.rat` 是 `SetEffect(1)`（到 fade_in 60 才显示完）；
  我方沿用已有的 `SceneState` 入场（rest_tick 59）——LOGO 期间 tick 停在 0，影片结束后继续，
  与原版「LOGO 回来才 SetEffect(1)」同序。
* **`sub_413490` 消息 18502**：原版是 CDShow 播完的通知；我方 `MoviePlayer::tick` 到总时长即 finished（等价）。
* **`type 9` 的 `[this+0x170]` 为 0 时 Esc 不跳过**：我方 `TitleMovie::open` 的 `skippable` 参数保留了这个语义，
  但当前两个调用点（标题 LOGO、Album）都传 `0x10000|id` ⇒ true；ADV 的 `MovieScene` 仍按 docs/110 的
  `InputEvent::Cancel → request_skip`（ADV 请求也带 `0x10000`）。

---

## 6. C — 测试（新增 / 修改）

| 测试 | 位置 | 钉住什么 |
|---|---|---|
| `real_title_tbl_logo_movie_is_zero_and_resolves_to_gadat100` | `modes/title/tests.rs` | 真 `title.tbl`：`LOGO_MOVIE=0`、`OP_MOVIE=2`；`LOGO_MOVIE` → `movie.tbl` id 0 → `dat\gadat100.pak`（文件存在）；`TitleMovie` 真解码 640×480@30000/1001、按 dt 取整（1001 ms→30 帧）、4.871 s 才结束（146 帧） |
| `real_title_logo_movie_takes_over_screen_then_returns_to_title_when_finished` | 同上 | 真 `ptscr00.rat` 的 `SceneState`：`start_logo_movie()` → 在屏 `(0, dat\gadat100.pak)`、`sprites()` 为空（全屏替换标题 rat）、`tick` 冻结 59、`is_shot_ready()==false`；1 s 未结束；5 s 后 `movie_active()==false`、标题四边形恢复、`is_shot_ready()==true` |
| `real_title_logo_movie_only_esc_skips_and_other_input_is_swallowed` | 同上 | Esc（`InputEvent::Cancel`）立刻跳过回标题；Ctrl（`SkipHeld`）不跳过不加速；`Confirm` / `Down` 被吞掉、不请求退出 |
| `title_movie_open_failure_falls_back_to_title_without_freezing` | 同上 | MOVIE 表缺口 id 12 / 负 id / 无 Assets → `start_movie` false、无影片残留、标题照常提交、仍是稳定帧；之后仍能正常起一部好影片 |
| `real_album_play_movie_starts_full_screen_movie_and_returns_to_album` | 同上 | 真 `pxscr02.rat` + `Album.tbl`：`AlbumAction::PlayMovie {6,"MIL015"}` → 在屏 `(6, dat\gadat106.pak)`（id 直接查表）；`AlbumState` 保留；影片在屏 `sprites()` 空；1 s 未结束；Esc 回鉴赏且 `sprites()` 恢复；`PlayMovie {14}` → `gadat114`；`PlayMovie {0}` → 5 s 播完回鉴赏 |
| `missing_file_and_garbage_input_are_errors_not_panics` | `crates/fmt-movie/tests/player.rs` | 公共播放器：不存在文件 → `MovieError::Io`；垃圾流 → `MovieError::Decode`（不 panic） |
| `real_gadat100_player_advances_by_frame_rate_and_skip_is_immediate` | 同上 | `MoviePlayer`：open 不预解码；`take_dirty` 只在换帧后一次；dt 累加按 fps 取整（1010 ms→30 帧）；4.801 s 未结束；`request_skip` 后不再推进；自然播完 146 帧 / 末帧 145 |
| `real_gadat100_zero_dt_still_decodes_first_frame_and_never_hangs` | 同上 | `tick(0)` 仍拉首帧（不依赖 dt 才起播） |

**修改的既有结构测试**（不是删断言，是行为按证据变了之后的同步）：
`adv_to_title_cleans_up_audio_and_gpu_then_reuses_the_title_entry_path`：
* `enter_title` 的 must 列表里 `"start_title_bgm()"` 改成
  `"sync_title_bgm(&next_state, &mut next_bgm)"` + `"next_state.start_logo_movie()"`
  （BGM 仍走同一份 `start_title_bgm`，只是改由 `sync_title_bgm` 在「无影片 / 影片结束后」调用；
  `\Exit(4)` 必须播 LOGO）。
* `enter_title(...)` 调用计数：旧签名 6 参 → 新签名多一个 `play_logo_movie` 实参（仍恰 2 处）。

**结果**（`cargo test -p desktop --bin desktop --offline`，本机带真数据，**恢复全部变异后的最终跑**）：

```text
running 1253 tests
test result: ok. 1246 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 55.17s

$ cargo test -p desktop --test behavior_evidence --offline
test result: ok. 21 passed; 0 failed; 0 ignored; ... finished in 52.66s

$ cargo test -p fmt-movie --offline
unittests src\lib.rs:            12 passed; 0 failed
tests\player.rs (新):            3 passed; 0 failed
tests\real_movie.rs:             3 passed; 0 failed; 1 ignored
Doc-tests fmt_movie:             1 passed; 0 failed
```

（测试总数比基线 1235 多 11：本任务 +5 条 + 并行存档代理在共享工作树里新增的条目；最终 1253 = 1246 + 7 ignored。
合并时以最终提交轮的全量结果为准。）既有红灯 `no_unapproved_resource_literals` 仍为既有豁免项（未新增/未删）。

---

## 7. 变异验证（手工把实现改坏 → 对应测试必须红 → 还原）

每项都是「备份 → 改坏 → `cargo test` 选跑 → 还原 → 重跑通过」，不保留任何被改坏的代码：

| # | 变异 | 实际结果（红） |
|---|---|---|
| 1 | `start_logo_movie` 末尾改成 `let _ = ids; false`（不再 `start_movie`） | `real_title_logo_movie_takes_over_screen_then_returns_to_title_when_finished` / `real_title_logo_movie_only_esc_skips_and_other_input_is_swallowed` **FAILED**（`assertion failed: state.start_logo_movie()`）；`real_title_tbl_logo_movie_is_zero_and_resolves_to_gadat100` 仍 ok（它只测表/单影片） |
| 2 | `AlbumAction::PlayMovie` 分支去掉 `start_movie(...)`（恢复旧的「跳过」） | `real_album_play_movie_starts_full_screen_movie_and_returns_to_album` **FAILED**（`assertion failed: state.play_album_movie_for_test(...)` → 实际是随后的 `state.movie_active()` 断言） |
| 3 | `MoviePlayer::tick` 把 `target = floor(elapsed*fps/1000)` 改成 `self.current_index + 1`（每 tick 一帧） | `real_gadat100_player_advances_by_frame_rate_and_skip_is_immediate` / `real_gadat100_zero_dt_still_decodes_first_frame_and_never_hangs` **FAILED**（tick(1) 后 `current_index == 1`，期望 0） |
| 4 | `SceneState::sprites()` 删掉影片分支（继续提交标题 rat） | `real_title_logo_movie_takes_over_screen_then_returns_to_title_when_finished` **FAILED**（`sprites().is_empty()`，实际仍返回标题四边形） |

还原校验：`Select-String -Pattern MUTATION` 在全部改动文件里 0 命中；`state.rs` diff 仍为 +217/-3；
还原后全量重跑结果见上（1253 / 1246 passed / 0 failed / 7 ignored、行为台账 21、fmt-movie 全绿）。
（注：变异窗口期间共享工作树里并行存档代理的在途编辑两次导致 `adv_driver.rs` 暂时编译不过，
等其修好后完成的最终全量；与本任务改动无关。）

> 符号索引：`sub_412FC0`（type 9 的 init）、`sub_4132C0`（update）、`sub_413400`（OnKeyDown / Esc）。
