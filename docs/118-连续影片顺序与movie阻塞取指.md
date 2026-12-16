# 118 — 连续影片顺序与 `\movie` 阻塞取指（新游戏开场只播一部的修复）

> 任务：`p8-movie-seq`（timeline `tree-847974de4435f352`）。
> 用户反馈（2026-12-16 20:22）：
> 「另外说，开始新游戏之后，会有**两个动画**，结果现在**只有一个**，我记得原版是两个，为什么只有一个了，
> 是不是**多个动画连续播放的时候吞了**？两个视频播放指令之后，只播放最后一个是这样吗，现在？**你检查一下原版的哦**」
>
> 基线：`HEAD = 5676266`。本轮**没有启动任何游戏进程**（`GA_chs.exe` / `GA_chs_window.exe` / `desktop.exe` /
> 测试二进制都没启动成「游戏」——只跑了 `cargo test` 的单元测试），没有 commit / push。
> 临时文件：`_tmp/fix-movie-seq/`。
> 写入范围：`apps/desktop/src/adv_driver.rs`、`apps/desktop/src/modes/adv/mod.rs`、本文件。
> 未动 `modes/title/**`、`crates/**`、`behavior_evidence.rs`、`reverse/**`。

---

## 0. 一句话结论

* **原版 `\movie(n)` 在取指层是阻塞的**：handler 返回状态码 13，VM 主循环见到非 0 立刻停止本帧取指；
  下一拍 `sub_429E90` 态 0 调 `sub_423FF0(adv,12)` 把**取指闸门 `[AdvScene+0x10]` 清 0**，
  同时发 `{9,2,1,n|0x10000}` 请求把 type 9 影片场景**压栈**（ADV 节点在栈顶期间不会被 Update）。
  影片结束弹栈后还要走完态 1→态 2（`sub_423FD0` 把闸门与 `adv+0x130` 恢复为 1），才会从
  **`\movie` 的下一条**继续取指。
* ⇒ **连续两条 `\movie` 是串行的**：`\movie(2)` 播完才取到 `\movie(1)`、再播 gadat101。
* 根因（Rust）：`advance_inner` 遇到 `\movie` 只置 `pending_movie: Option<u32>` **并继续取指**；
  `0110.scn` 开头 `\movie(2)`、`\movie(1)` 在同一轮里被连续吃掉，第二条把第一条**覆盖**成 `Some(1)`
  ⇒ 只报 `Movie { n: 1 }`、只起播 `gadat101`。这正是玩家看到的「两个动画只剩一个」。
* 修法（最小、通用）：`advance_inner` 的 `MOVIE` 分支登记位图后**当场 `return Ok(Advance::Movie { n })`**（阻塞取指）；
  删掉单槽 `pending_movie` 字段；`advance()` 外层只保留 `pending_exit` 的「先报事件、结果进 `deferred`」机制。
  没有任何 `0110.scn` 特判。
* 顺带更正：`\movie(32)` 后面的 `\exit(4)`（`docs/78` §2.2）原版要**等影片播完**才被取到/执行；
  旧实现「同一轮攒下 → `Exit > Movie` 先报 Exit、Movie 被丢」是继续取指的实现细节产物，不是原版语义。
  本轮按原版改为 **Movie 先、Exit 后**（见 §5）。

---

## 1. 原版证据（机器码 / 伪 C，地址均为 `GA_chs.exe` VA）

### 1.1 `\Movie(` 返回状态码 13

`sub_420A00`（37 路指令分派）的 case 17（`docs/08` §1.3 表：idx 17 = `\Movie(`）：

```asm
; sub_420A00 @ 0x420A00
00420C57  mov  ecx, ebx
00420C59  call 0x41ffc0        ; sub_41FFC0：读 1 个整数 + 登记影片位图（or [eax],edx）
00420C5E  test eax, eax
00420C60  je   0x420e0e        ; 读参失败 → 99
00420C66  pop edi / pop ebp
00420C68  mov  eax, 0xd        ; ★ 返回状态码 13
00420C6D  pop ebx / add esp,0x3c / ret
```

（伪 C `GA_chs_window.c:25589-25592`：`case 17: if (!sub_41FFC0(this)) return 99; return 13;`）

### 1.2 状态码非 0 ⇒ VM 主循环停止本帧取指

`sub_421D00` 的 `case '\\'`：

```asm
00421EB2  mov  ecx, esi
00421EB4  call 0x420a00
00421EB9  cmp  eax, 0x63
00421EBC  mov  [esi + 0x2e38], eax
00421EC2  je   0x421f04            ; 99 → 出错返回 -1
00421EC4  test eax, eax
00421EC6  jne  0x421d4f            ; ★ 非 0 状态码 → 立即停止本帧取指（return 0）
00421ECC  cmp  [esi + 0xb04], ebp  ; [this+2820]（文本状态）== 1 才继续
00421ED2  jne  0x421d4f
00421ED8  jmp  0x421ef0            ; 状态 0 且文本状态 1 → 继续下一行
```

### 1.3 状态码 13 的下一拍：`sub_429E90` 三态机，态 0 关**取指闸门**

`sub_427660`（`sub_423550` case 1，ADV 更新）先用 `sub_422080` 取回上一指令状态
（`0x42768D call 0x422080`；`0x427694 mov [ebp+0x134],0` 复位子态），然后 `switch` 状态码；
case 13 → `sub_429E90(this)`（`GA_chs_window.c:30397-30398`）。

`sub_429E90`（`0x429E90..0x429F15`，134 B）实测反汇编：

```asm
00429E90  push esi
00429E91  mov  esi, ecx
00429E93  mov  eax, [esi + 0x134]      ; 子态
00429E99  sub  eax, 0
00429E9C  je   0x429ebb                ; 子态 0 → 发请求 / 关闸门
00429E9E  dec  eax
00429E9F  je   0x429ead                ; 子态 1 → 置 2
00429EA1  dec  eax
00429EA2  jne  0x429ea9
00429EA4  call 0x423fd0                ; 子态 2 → sub_423FD0 恢复
00429EA9  xor  eax, eax / pop esi / ret
00429EAD  mov  dword ptr [esi + 0x134], 2   ; 态 1 → 2
00429EB7  xor  eax, eax / pop esi / ret
; ── 态 0（0x429EBB 起）──
00429EBB  push ebx / push edi
00429EBD  push 0
00429EBF  mov  ecx, esi
00429EC1  call 0x425370                ; FontClear(0)：清 17/3 文字槽
00429EC6  push 0xc
00429EC8  mov  ecx, esi
00429ECA  call 0x423ff0                ; ★ sub_423FF0(adv, 12) —— 见 §1.4
00429ECF  mov  ebx, [esi + 4]          ; eng
00429ED2  xor  eax, eax
00429ED4  mov  ax, word [esi + 0x214]  ; ★ 参数 n（低 16 位）
00429EDB  add  ebx, 0x31c              ; 请求槽 [eng+0x31c]
00429EE1  mov  ecx, 9
00429EE6  mov  edx, 2
00429EEB  mov  [ebx], ecx              ; req[0] = 9   （director type 9 = movie）
00429EED  mov  edi, 1
00429EF2  or   eax, 0x10000            ; ★ 高位 = Esc 可跳过
00429EF7  mov  [ebx + 4], edx          ; req[1] = 2   （sub=2 → 压栈）
00429EFA  mov  [ebx + 8], edi          ; req[2] = 1
00429EFD  mov  [ebx + 0xc], eax        ; req[3] = n | 0x10000
00429F00  mov  eax, [esi + 0x20]
00429F03  mov  dword ptr [eax + 8], 4  ; 当前场景请求状态 = 4
00429F0A  mov  [esi + 0x134], edi      ; 子态 = 1
00429F10  pop edi / pop ebx / xor eax,eax / pop esi / ret
```

三态都返回 0（这是 `sub_423550` 里「update 是否返回错误」的返回码，**不是** VM 取指是否继续的判据；
后者是 §1.2 的状态码 + §1.4 的闸门 + §1.5 的栈顶）。

### 1.4 `sub_423FF0` 关的是 `sub_42B930` 的**取指闸门**（`[AdvScene+0x10]`）

```asm
; sub_423FF0 @ 0x423FF0（23 B）
00423FF0  mov eax, [esp + 4]
00423FF4  mov [ecx + 0x130], eax       ; adv+0x130 = 12
00423FFA  mov ecx, [ecx + 0x1c]        ; [[adv]+0x1c] = AdvScene 指针
00423FFD  mov dword ptr [ecx + 0x10], 0 ; ★ AdvScene+0x10 = 0 → 取指闸门关闭

; sub_423FD0 @ 0x423FD0（28 B）—— 恢复
00423FD0  mov edx, [ecx + 0x1c]        ; AdvScene
00423FD3  mov eax, 1
00423FD8  mov [ecx + 0x130], eax       ; adv+0x130 = 1（回到常规更新）
00423FDE  mov [edx + 0x10], eax        ; ★ AdvScene+0x10 = 1 → 闸门打开
00423FE1  mov dword ptr [ecx + 0x15c], 0
```

`[adv+0x1c] == AdvScene` 的证据：`sub_422560` @ `0x422589 mov dword ptr [ebp+0x1c], ecx`
（`ecx` = 第 4 参 = `this`，由 `sub_42B730` @ `0x42B89E call 0x422560` 传入 `esi` = AdvScene）：
`0x42B898 lea ecx,[esi+0x3538]; push esi; ... call 0x422560`。

取指闸门本体（`sub_42B930`，每帧入口）：

```asm
0042B930  push esi
0042B931  mov  esi, ecx                ; esi = AdvScene
0042B933  cmp  dword ptr [esi + 0x10], 1
0042B937  jne  0x42b94f                ; ★ 闸门关着 → 跳过取指
0042B939  lea  ecx, [esi + 0x14]
0042B93C  call 0x421d00                ; 取指主循环（本帧）
0042B941  cmp  eax, -1
0042B944  jne  0x42b94f
0042B946  mov  eax, 0xf0000000 / ret 4
0042B94F  mov  eax, [esp + 8]
0042B953  lea  ecx, [esi + 0x3538]     ; adv 子对象
0042B959  push eax
0042B95A  call 0x423550                ; 状态机更新（+ CGMan::UpdateObjects）
```

### 1.5 栈顶：type 9 影片场景压栈，ADV 节点在栈顶期间不更新

`{9, 2, 1, n|0x10000}` 由 `sub_404B20`（导演帧总入口）取走（`[eng+796]` → 清空 → `sub_405C70`）；
`sub=2` 按 `docs/113` §1.4 是**压栈**（保留旧 director 节点，把 `type 9` movie director 压到栈顶），
`sub_404B20` 每帧只对栈顶调 `vtable[3]`(update) ⇒ **ADV 节点（含它的 `sub_42B930`/`sub_423550`）在影片在屏期间
根本不会被调用**。

影片结束（`0x413490` 收到 18502，或 `0x413400` Esc）→ 节点状态 5 → `0x404B20` 弹栈 → 回到 ADV 节点并**同一拍**
调它的 update（`docs/113` §1.4 已核）。此时闸门仍是 0（§1.4），所以连走两拍 `sub_423550` case 0xC（`adv+0x130=12`）：
子态 1（`0x429EAD` 置 2）→ 子态 2（`0x429EA4 call 0x423FD0` 开闸门）→ 再下一拍 `sub_42B930` 才从
**`\movie` 的下一条**继续取指。

### 1.6 结论

1. `\movie(n)` **阻塞取指**（直到该影片播完/被 Esc 跳过并弹栈、状态机走完恢复）。
2. 连续两条 `\movie(2)` / `\movie(1)` 原版是**串行**：先 gadat102（81.85 s）播完，才取到并播 gadat101（98.8 s）。
3. `\movie(32)` 后面的 `w004 = 0` / `\exit(4)` **在影片播完之前不会被取到**；原版顺序是「影片 → 退出处理」。
4. 本次未发现「电影请求被吞」的其他原版机制；`sub_41FFC0` 只登记位图（`docs/48d` §4 / `docs/110` §1 已核）。

> 说明：`docs/110` §3 曾写「所有状态都返回 0 → 原版 ADV 时间轴不被 `\Movie` 阻塞/冻结……ADV 的 deferred 继续取指
> （紧跟的下一条指令 / 下一条 `\movie`）」。该结论只看了 `sub_429E90` 的返回值，漏了
> `sub_423FF0` 关 `[AdvScene+0x10]` 闸门（§1.4）与 type 9 压栈（§1.5）。本文件为准；`docs/110` 待 lead 合并更新。

---

## 2. 根因（Rust，HEAD=5676266）

`apps/desktop/src/adv_driver.rs`（旧代码）：

* `pending_movie: Option<u32>` —— **单槽**；
* `advance_inner` 的 `Action::Other` 里 `MOVIE` 分支：

  ```rust
  Self::register_movie(&mut self.state.movie_bits, n);
  self.pending_movie = Some(n);          // 只置位，不 return，继续取指
  ```

* `advance()` 末尾：`if pending_exit.is_some() || pending_movie.is_some()` → 先 `Exit`，否则取
  `pending_movie.take()` 作为事件；本轮 `advance_inner` 的结果存进 `deferred`。

于是 `0110.scn` 开头：

```
IDS0101:{
\gfade(0,0,0.5)          → Transition{500}（正确，阻塞）
\movie(2)                → pending_movie = Some(2)，继续
\movie(1)                → pending_movie = Some(1)   ★ 覆盖
\gCut(2)                 → FrameCost{code:8} 作为本轮 outcome
\SceneChg(3,062,…)
\gfade(1,0,5.0)
…
```

本轮 `advance()` 返回 `Movie { n: 1 }`，`deferred = FrameCost`。`advance_inner` 已经跑过 `\gCut(2)`、
`\movie(2)` 的位图还登记了但事件丢了 ⇒ `modes/adv` 只 `start_movie(1)`（gadat101），gadat102 从未起播。
用户日志「只有 `[影片] \movie(1) → gadat101`、没有 `\movie(2)` → gadat102」与此逐字吻合
（`docs/110` §1.1 实测：`0110.scn` 第 3/4 行 = `\movie(2)`→gadat102、`\movie(1)`→gadat101）。

复现（旧代码语义的变异，本轮实测，见 §4.3）：
`consecutive_movies_each_block_fetch_and_are_reported_in_order` → `got Movie { n: 1 }`；
`real_0110_opening_reports_both_movies_in_order` → `got Movie { n: 1 }`；
场景级 `consecutive_movies_play_in_order_and_return_to_adv_after_the_second` → 起播的是 `Movie(1)`→gadat101。

---

## 3. 改法（`apps/desktop/src/adv_driver.rs`）

### 3.1 驱动层：`\movie` 阻塞取指

* 删除字段 `pending_movie: Option<u32>` 及其初始化 / `rewind_to` 里的复位；
* `advance_inner` 的 `MOVIE` 分支（`adv_driver.rs:3115-3133`）：

  ```rust
  Self::register_movie(&mut self.state.movie_bits, n);
  self.side_effects += 1;                 // 与原口径一致（提前 return，不再落到统一 +1）
  return Ok(Advance::Movie { n });        // ★ 原版取指层阻塞：不取后续指令
  ```

  `args` 缺失/非数字的分支保持原行为（打印、不报 Movie、继续取指，与原版返回 99 的数据层错误区分）。
* `advance()`（`adv_driver.rs:2167`）：去掉 `pending_movie` 分支，只保留 `pending_exit`：

  ```rust
  if let Some(n) = self.pending_exit.take() {
      self.deferred = Some(outcome);
      return Ok(Advance::Exit { n });
  }
  Ok(outcome)
  ```

  `deferred` 仍只在本函数返回事件前写入、下一次 `advance()` 最先 `take()`，**不丢内容**。
* 更新 `advance()` / `deferred` / `frame_cost_of` 的注释，写入 §1 的地址链。

### 3.2 表现层 `modes/adv/mod.rs`：无逻辑改动，仅测试同步

`Advance::Movie` 处理（`start_movie` / `retire_movie` / `tick` movie 分支）本来就按顺序起播与续跑：

* `apply_advance`：`Movie { n }` → `start_movie(n)` 成功则 `self.movie = Some(..)`、`return`；
* `tick()` 的 movie 分支（`mod.rs:3532-3557` 附近）：播完 → `retire_movie()` → `advance()` → 驱动层从
  `\movie` 下一条继续；下一条若又是 `\movie`，`advance()` 立刻返回新的 `Movie` → `start_movie` 起播第二部；
  若下一条是 `@1(...)` → 正常开门/显示；若打不开（表缺口）→ `resume_after_skip` 旧回退路径不变。
* 唯一需要改的是旧测试里**依赖「提前取指」的断言**：
  `movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame` 原来断言
  「影片开始时 `driver.state().lines == L2`（deferred 里有下一屏）」。按原版阻塞取指，影片开始时驱动仍停在
  上一屏 **L1**，L2 要等影片播完再次 `advance()` 才取到。已把两处断言改为 L1 并写明依据（不是删断言）。

### 3.3 `\movie(32)` + `\exit(4)` 的优先级

* 原版：`\movie(32)` 阻塞取指 ⇒ `w004 = 0` 与 `\exit(4)` 都要等影片播完才执行 ⇒ **Movie 事件先于 Exit**。
* 旧 Rust：`\movie` 置位后继续取指 → 同一轮里 `pending_exit = Some(4)`、`pending_movie = Some(32)` →
  `Exit > Movie` 先报 `Exit { n: 4 }`，`Movie(32)` **从未被报出**（表现层拿到 Exit(4) 就回标题/退出，影片不播）。
* 本轮按原版改为：`Movie(32)` →（表现层播完再 `advance()`）→ `Exit(4)` + 后续内容（`deferred` 的 `End` 不丢）。
* ⚠ 说明：HEAD 上**并不存在** lead 提到的「原有的 `\movie(32)+\exit(4)` 优先级测试」——全仓检索
  `movie(32)` / `Movie(32)` 只命中注释与 `docs/78`，测试里没有同时含 `\movie` 与 `\exit` 的用例。
  `advance()` 里「`Exit > Movie`」只写在注释里；若在其他分支/台账有，请 lead 告知位置。
  本轮新增 `movie_before_exit_is_reported_first_and_exit_waits_for_the_movie` 钉住新的原版顺序。

---

## 4. 测试

### 4.1 新增测试（5 条）

| 测试 | 位置 | 钉住什么 |
|---|---|---|
| `consecutive_movies_each_block_fetch_and_are_reported_in_order` | `adv_driver.rs:6513` | 合成 `\movie(2)\n\movie(1)\n@1(LINE)`：两次 `advance()` 依次拿到 `Movie{2}`、`Movie{1}`（不是只拿到 `Movie{1}`）；每次只登记对应位图（第一次 `[0b10,…]`、第二次 `[0b11,…]`）；两条都播完前 `state.lines` 为空（阻塞取指），之后才 `NextLine` 拿到 `LINE` |
| `movie_before_exit_is_reported_first_and_exit_waits_for_the_movie` | `adv_driver.rs:6577` | `\movie(32)\nw004=2\nw005=1\n\exit(4)`：第一次 `advance()` 只拿到 `Movie{32}`，`ending_flags_3c/38 == 0`、`last_exit_n == None`（`\exit(4)` 还没被取到）；第二次拿到 `Exit{4}` 且旗标 `0x04/0x02`；第三次拿到 `deferred` 的 `End` |
| `real_0110_opening_reports_both_movies_in_order` | `adv_driver.rs:6619` | **真数据** `0110.scn`（`Assets::open_default()` + `nametable::filehash("0110.scn")`，无资源则跳过）：`IDS0101` 启动 → `Transition`（`\gfade(0,0,0.5)`）→ `Movie{2}`（gadat102）→ `Movie{1}`（gadat101）→ `FrameCost{code:8}`（`\gCut(2)`）；`movie_bits == [0b11,…]` |
| `consecutive_movies_play_in_order_and_return_to_adv_after_the_second` | `modes/adv/mod.rs:18073` | 场景级（真 `gadat102`/`gadat101`，无资源跳过）：第一次 `advance()` 起播 `movie_number()==2` / `entry=="dat\\gadat102.pak"`，驱动仍停在 L1、位图仅 bit1、未开页；Esc 跳过第一部后 `tick` 立刻起播第二部 `movie_number()==1` / `dat\\gadat101.pak`、位图 `[0b11,…]`、仍未开 L2；Esc 第二部后 `movie == None`、L2 被取到并开页 |
| `the_latest_exit_wins` 等既有测试 | — | 未改（仍通过） |

修改的既有断言（不是删断言）：
`movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame`
（`modes/adv/mod.rs:17968`）里两处 `assert_eq!(scene.driver.state().lines, vec!["L2"])` → `vec!["L1"]`
（原版在 `\movie` 处阻塞取指，播放开始时驱动还停在前一屏 L1；L2 在播完后才取到——该测试后半段「Esc 后开 L2」「10 s 自动播完开 L2」断言保持并通过）。

### 4.2 `cargo test` 实际输出

```
$ cargo test -p desktop --bin desktop movie
running 38 tests
...
test adv_driver::machine_code_semantics_tests::consecutive_movies_each_block_fetch_and_are_reported_in_order ... ok
test adv_driver::machine_code_semantics_tests::movie_before_exit_is_reported_first_and_exit_waits_for_the_movie ... ok
test adv_driver::machine_code_semantics_tests::real_0110_opening_reports_both_movies_in_order ... ok
test modes::adv::movie_scene_tests::consecutive_movies_play_in_order_and_return_to_adv_after_the_second ... ok
test modes::adv::movie_scene_tests::movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame ... ok
test modes::adv::movie_scene_tests::missing_movie_falls_back_to_skip_and_keeps_advancing ... ok
...
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 1244 filtered out; finished in 25.23s

$ cargo test -p desktop --test behavior_evidence
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 33.18s
```

全量 `cargo test -p desktop --bin desktop`（恢复全部变异后的最终状态，含同批其他代理已落地的改动）：

```
test result: ok. 1275 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 36.53s
```

（中间某次全量跑曾出现一条 `modes::title::tests::open_adv_overlay_starts_saveload_at_tick_zero_with_entrance_animations`
失败——属 `fix-entrance-anim` 的 `title/tests.rs` 范围、与本次改动无关；对应代理随后已修好，最终全量全绿。）

### 4.3 变异验证（实测）

1. **旧 bug 精确复现**（临时把 `pending_movie: Option<u32>` 单槽 + `advance()` 的 `Exit > Movie` 分支 +
   `MOVIE` 分支改回 `self.pending_movie = Some(n); continue` —— 即 HEAD 的旧逻辑）：
   ```
   test adv_driver::machine_code_semantics_tests::consecutive_movies_each_block_fetch_and_are_reported_in_order ... FAILED
     第一条必须是 Movie(2)（只报最后一条的旧 bug 会拿到 Movie(1)），got Movie { n: 1 }
   test adv_driver::machine_code_semantics_tests::movie_before_exit_is_reported_first_and_exit_waits_for_the_movie ... FAILED
     原版 \movie 阻塞取指：必须先报 Movie(32)，got Exit { n: 4 }
   test adv_driver::machine_code_semantics_tests::real_0110_opening_reports_both_movies_in_order ... FAILED
     0110.scn 的第一条影片必须是 \movie(2)（gadat102），got Movie { n: 1 }
   test modes::adv::movie_scene_tests::consecutive_movies_play_in_order_and_return_to_adv_after_the_second ... FAILED
     assertion `left == right` failed: 顺序是脚本里的第一条 \movie(2)
   test modes::adv::movie_scene_tests::movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame ... FAILED
     原版 \movie 阻塞取指：播放开始时驱动还没取到 L2，仍是上一屏 L1
   test result: FAILED. 33 passed; 5 failed; 0 ignored; 0 measured; 1244 filtered out
   ```
   （原始输出：`_tmp/fix-movie-seq/mut_oldbug.txt`；随后已恢复修好的实现并重跑 38/38 绿。）
2. **删除阻塞 return**（`return Ok(Advance::Movie { n })` → `continue`）：3 条新驱动测试 + 新场景测试 +
   既有 `movie_registers_a_bit` / `movie_out_of_range_is_ignored` / `movie_is_exempt_from_unimplemented_stats` /
   `missing_movie_falls_back…` / `movie_branch_starts…` 全部红（同一轮继续取指 ⇒ 第一条 `advance()` 不再返回 `Movie`）。
3. **删 `tick` 的 `self.advance()`**（`modes/adv/mod.rs` movie 分支播完后退场但不续推）：
   `consecutive_movies_play_in_order_and_return_to_adv_after_the_second` 红：
   「第一部播完后必须接着起播第二条 `\movie(1)`（旧 bug：直接跳过）」
   （`_tmp/fix-movie-seq/mut2.txt`）。

---

## 5. 同类「同一轮多条事件 / 状态只留最后一条」审计（顺带，报告级）

| 指令/字段 | 形态 | 原版 | 本轮结论 |
|---|---|---|---|
| `\movie` / `pending_movie: Option<u32>` | 单槽覆盖 | 状态码 13 → 停取指 + 关闸门 + 压栈，播完才继续 | **本轮已修**（阻塞返回，删单槽） |
| `\Exit` / `pending_exit: Option<u8>` | 单槽，last-wins | `sub_420460` → 状态码 15 → `0x421EC4` 停取指；随后退出状态机发 `sub=1` 的 director 请求**整体换栈**，后一条 `\Exit` 不会被取到（且 `\Exit` 后的内容在原版不会在同一帧取到） | **未改**（任务要求保持既有 `\Exit` 语义/`deferred`；`docs/78` §4 的「\exit 后还有整段片尾」保留策略）。若同一轮真出现多条 `\Exit` 只有最后一条会被报（`exit_observability_tests::the_latest_exit_wins` 只钉粘性 `last_exit_n`）。建议 lead 另立任务按原版把 `\Exit` 改为阻塞 + 状态机（会改变 `docs/78` §4 的现状，须单独评估）。 |
| `\Se` / `\Bgm` / `\Voice` / `\SeStateChg` | 无 pending 槽，立即调 `audio_mut()` | 状态码 0，同帧连吃，按顺序立即生效 | 不是「只留最后一条」的吞事件：每条都按序执行到音频层；同槽后写覆盖前写是原版同帧顺序的自然结果，**不改** |
| `\FontColor` / `pending_font_color: Option<u8>` | 单槽，下句对白到达时消费 | `sub_41F650` 每条都 `strcat "\c(n)\c(0)"` 到当前行缓冲末尾（可叠加） | 潜在同类单槽；但全库 `\FontColor` 出现 0 次（`docs/48d` 统计）；本轮不动，记录 |
| `\SceneChg`（瞬切 3）/ `state.scene_chg: Option<SceneChange>` | 单槽 | `sub_420A00` case 0 → 状态码 1 → 停取指；`sub_424010`/`sub_424070` 状态机每帧只推进一条 | 潜在同类单槽（同一轮两条瞬切 `\SceneChg` 只留最后一条）；现实数据罕见、且改动涉及换场阻塞策略（Rust 现在把瞬切 3 当不阻塞处理），**本轮不动**，记录 |
| `\Face` / `state.portrait_slots` | 单槽 | 状态码 17 → 停取指 | Rust 已用 `frame_cost_of`（`Advance::FrameCost{code:17}`）一条一轮，不会同轮覆盖，OK |
| `effects` / `rat_commands` / `choices` | `Vec`/队列 | 同帧有序排队 | 不丢 |
| `pending_blocking: Option<u32>` | 单槽，但每条指令末尾立刻 `take()` 返回 `Transition` | 状态码 5/6 → 停取指 | 不会被后续指令覆盖，OK |
| `deferred: Option<Advance>` | 单槽，但只在 `advance()` 返回事件前写入，下一次 `advance()` 开头先 `take()` | — | 不丢：`\Exit` 后紧邻的 `\movie` 事件会被暂存并在下次 `advance()` 原样交出（`movie_before_exit…` 同族路径） |
| `state.movie_bits: [u32;4]` | `|=` 累加 | `sub_41FFC0` `or [eax],edx` | 两条都登记（测试已钉） |

---

## 6. 新逆向符号 / 地址表（供 `reverse/symbols.toml` 与台账合并）

本轮**未直接改** `reverse/symbols.toml` / `docs/re_map/04-核心结论台账.md`（不在写入范围），建议 lead 合并：

| 符号/字段 | 地址 | 语义（本轮确认） |
|---|---|---|
| `sub_420A00` case 17 → `\Movie(` | `0x420C57 call 0x41FFC0`；`0x420C68 mov eax, 0xD` | 返回状态码 13 |
| `sub_421D00` 状态码非 0 停取指 | `0x421EC4 test eax,eax`; `0x421EC6 jne 0x421D4F` | VM 主循环：本帧停止取指 |
| `sub_429E90` 态 0/1/2 | `0x429EBB` / `0x429EAD` / `0x429EA4` | movie 状态机；态 2 `call 0x423FD0` |
| `AdvScene+0x10` 取指闸门 | 读 `0x42B933 cmp [esi+0x10],1`; 写 0 `0x423FFD`; 写 1 `0x423FDE` | 0 = 不调 `sub_421D00` |
| `adv+0x1c` = AdvScene 指针 | 写 `0x422589 mov [ebp+0x1c],ecx`（`sub_422560` 第 4 参） | `sub_423FF0`/`sub_423FD0` 经它改 `[AdvScene+0x10]` |
| `adv+0x130` 状态 | 写 12 `0x423FF4`；写 1 `0x423FD8` | `sub_423550` 的 case 索引（0xC = movie 状态机） |
| `type 9` 请求 `{9,2,1,n·0x10000}` | `0x429EEB..0x429EFD`；`[eng+0x31c]` = `[esi+4]+0x31C` | sub=2 压栈，低 16 位 = movie id，高位 0x10000 = Esc 可跳过（`docs/113` §2.2） |
| `sub_429E90` 态 0 清文字槽 | `0x429EC1 call 0x425370(adv,0)` | FontClear（Rust 有意不清锁存位，见 `advance_inner` 注释） |

对既有文档的更正建议（不在本轮写入范围）：
* `docs/110` §3 第 1 点 / §5.1 的「原版 ADV 时间轴不被 `\Movie` 阻塞 / ADV deferred 继续取指」应改为
  「`\movie` 在取指层阻塞（状态码 13 + `[AdvScene+0x10]` 闸门清 0 + type 9 压栈）」；
* `docs/110` §5.4 测试表里 `movie_branch_starts_fullscreen_…` 的「deferred 的 L2 在驱动层」描述应改为
  「影片开始时驱动仍停在 L1；L2 在播完后才取到」。

---

## 7. 边界 / 未做

* 不启动任何游戏进程；没有真机/窗口截图验收（本轮是驱动层取指时序 + 场景级单测，不涉及渲染几何）。
* 没有改 `modes/title/**`、`crates/**`、`behavior_evidence.rs`；没有新增键鼠映射（无需台账登记）。
* 没有 commit / push（lead 统一做）。
* `\Exit` 阻塞取指与状态机（§5）属既有语义，不在本轮改；`\FontColor` / 瞬切 `\SceneChg` 单槽已记录未改。
* 玩家可见验证：修复后 `0110.scn` 开场依次起播 gadat102（81.85 s）→ gadat101（98.8 s）；Esc 跳过第一部会播第二部，
  第二部跳过/播完后回 ADV 进入 `\gCut(2)` / `\SceneChg` / 5 s 淡入与旁白。
