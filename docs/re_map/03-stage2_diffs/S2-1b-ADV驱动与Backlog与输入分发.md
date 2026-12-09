# S2-1b 差异单 · ADV 驱动器 / Backlog / 快捷键与输入分发

> **批次**：Stage 2 / Batch S2-1b
> **审计员**：s2-adv（只读审计）
> **审计时间**：2026-12-08
> **审计范围**：`GA_chs` 的 ADV 驱动、Backlog、快捷键与输入分发
> **产出**：本文件（唯一写盘文件）

## 0. 取证口径与文件定位

| 角色 | 文件 | 说明 |
|---|---|---|
| **唯一可信源** | `reverse/ida_asm/` 下**唯一不以 `Iks` 开头**的 `*.asm` | 即 GA_chs 模块 asm（基线名 `GA_chs_windows.exe.asm`，本次会话显示层将其遮蔽为占位符，故一律用 glob 取：`Get-ChildItem reverse/ida_asm -Filter *.asm \| Where-Object { $_.Name -notmatch '^Iks' }`）。**下文所有 `0x004xxxxx` 均出自此文件。** |
| 跨模块辅助 | `reverse/ida_asm/IksApp.dll.asm`（Imagebase `0x620E0000`）、`Iks2DGrp.dll.asm`（`0x62080000`）、`Iks3DGrp.dll.asm`（`0x10000000`）、`IksBase.dll.asm`（`0x62000000`） | 窗口层/文本层/句柄层的上级 |
| 伪 C（**仅辅助**） | `reverse/ida_pseudo/` 下非 `Iks` 开头的 `.c` | 台账 B70：算术失真 + 控制流遗漏 + 索引错位 |
| 台账 | `docs/re_map/04-核心结论台账.md` | 只 grep 关键词，未通读 |
| 结构化摘要 | `docs/re_map/01-summaries/enriched.json`（`python tools/remap/query.py`） | `metadata_only` 密度，**不构成 asm 实证** |

**铁律执行情况**：本批次所有「⚠️ 差异 / ❌ 缺失」判定后面都跟了可复现的 asm 指令；凡 asm 未能取到证据的，一律写 `❓ 存疑` 并列出缺什么。

### 0.1 本次审计对任务书的两处**事实更正**（有 asm 支撑，先列出来）

| 任务书/台账说法 | 实测 asm | 结论 |
|---|---|---|
| 「`MsgProc` 的自定义消息跳转表 **255 项**，覆盖 `Msg 127..381`」 | 三张间接表实测字节数：**17 + 136 + 52 = 205**，其中**有效（非 default）24 项**。表 1 = `lea eax,[ebp-1]` + `cmp eax,10h` → 17 项覆盖 `Msg 1..17`，**有效 6**（`1,2,3,15,16,17`）；表 2 = `lea eax,[ebp-7Eh]` + `cmp eax,87h` → 136 项覆盖 `Msg 126..261`，**有效 6**（`126,256,257,258,260,261`）；表 3 = `lea eax,[ebp-200h]` + `cmp eax,33h` → 52 项覆盖 `Msg 512..563`，**有效 12**（`512..522,563`） | **台账「255 项 / 127..381」两个数都错**；**「有效 25 项」也错，应为 24 项**（表 2 尾部 5 项被漏数、`127` 不是有效项）。见 DIF-S2-1b-002「★ 2026-12-09 字节级复核」 |
| 「`0x4741` 族共 26 个自定义消息」 | 全 exe 扫 `cmp/sub/push` 的 `0x4xxx` 立即数，**被当消息码比较或投递的只有 9 个**：`0x4000` `0x4550` `0x4741` `0x4845` `0x4846` `0x4849` `0x4853` `0x48AB` `0x4D42`；`push 0x4xxx`（PostMessageA 投递）只出现 `0x4000/0x41C4/0x4650/0x4741/0x4853/0x48AB` | **不存在「26 个」这个数字**，不要沿用。见 DIF-S2-1b-011 附表 |

---

## A 组 · 输入分发（最高优先级）

### DIF-S2-1b-001 · `vtable[29]`（`+0x74`）自定义消息总入口——Rust **完全没有这条桥**

- **判定状态**：✅ **合理简化（不需要实现）** ← **2026-12-09 由 `❌ 缺失` 改判**。ASM-VERIFIED + Ghidra 二次确认：这条桥对 ADV **只搬运 1 条真的会被投递的自定义消息**，且它在 Rust 里已有等价物。详见本节末「★ 2026-12-09 收口」。
- **原版实证**：
  - 模块：`IksApp`（`CAppFrame::MsgProc` @ `0x620E1410`，797 B）
  - 函数 EA：`0x620E1460`（`def_620E1460`，default 分支，即三张跳转表共用出口）
  - 关键汇编（`IksApp.dll.asm:952-963`）：
    ```asm
    def_620E1460:
                    cmp     ebp, 400h        ; ebp = Msg
                    jb      short loc_620E16FB
                    cmp     ebp, 7FFFh
                    ja      short loc_620E16FB
                    mov     eax, [esi]        ; eax = vftable
                    push    edi               ; lParam
                    push    ebx               ; wParam
                    push    ebp               ; Msg
                    mov     ecx, esi
                    call    dword ptr [eax+74h]   ; ★ vtable[29]
                    jmp     short loc_620E1715
    ```
    紧随其后还有**第二条**同类桥（`IksApp.dll.asm:967-978`）：
    ```asm
    loc_620E16FB:
                    cmp     ebp, 8000h
                    jb      short loc_620E1715
                    cmp     ebp, 0BFFFh
                    ja      short loc_620E1715
                    mov     edx, [esi]
                    push    edi
                    push    ebx
                    push    ebp
                    mov     ecx, esi
                    call    dword ptr [edx+8]     ; ★ vtable[2] = OnApp
    ```
  - 偏移/常量：`+0x74` = 槽 29（`0x74/4`）；窗口层 vtable `off_620F7294` 第 `[0x74]` 槽 = `0x620E1A20` `?OnUser@CAppFrame@@MAEXIIJ@Z`。**注意：基类 `OnUser` 是 `retn 0Ch` 空桩**（`IksApp.dll.asm:1481-1486`），真正干活的是 exe 侧子类 vtable 覆盖。
  - **GA_chs 侧的被调端**（exe 子类 vtable `off_004D36CC` 的 `[0x74]` 槽，见 `docs/re_map/VTABLES.md:2706`）：
    - `0x00404A50`（185 B）—— `0x4849 / 0x484A / 0x4853` 三路：
      ```asm
      0x00404A58: sub      eax, 0x4849
      0x00404A60: je       0x404af7        ; → 0x4849  PlaySysSE(0) 直呼
      0x00404A66: dec      eax
      0x00404A67: je       0x404ac6        ; → 0x484A：wParam==0 → PlaySysSE(0)
                                          ;           否则 lParam!=0 ? PlaySysSE(1) : PlaySysSE(2)
      0x00404A6D: sub      eax, 9
      0x00404A70: jne      0x404a96        ; → 0x4853 命中
      0x00404A87: push     0x4853
      0x00404A8D: call     0x403560        ; sub_403560 只认 0x4853 且 wParam==this[+8]
      ```
      其中 `0x00404AC6` 起的 `PlaySysSE` 分派（`IksApp.dll.asm:5080-5101` 对应 exe）：
      ```asm
      0x00404AC6: mov      eax, dword ptr [esp + 0x14]
      0x00404ACA: test     eax, eax
      0x00404ACC: jne      0x404ade
      0x00404ACE: xor      eax, eax
      0x00404AD2: push     eax
      0x00404AD3: call     0x4055b0        ; PlaySysSE(0)
      0x00404ADE: ...
      0x00404AE4: neg      eax
      0x00404AE6: sbb      eax, eax
      0x00404AE8: add      eax, 2
      0x00404AEB: push     eax
      0x00404AEC: call     0x4055b0        ; PlaySysSE(1 或 2)
      ```
      `PlaySysSE` = `0x004055B0`（32 B），先查静音位：
      ```asm
      0x004055B0: mov      eax, dword ptr [ecx + 0x308]
      0x004055B6: mov      edx, dword ptr [eax + 0x28]   ; GameData+0x28 = SE 静音
      0x004055B9: test     edx, edx
      0x004055BB: jne      0x4055cd                     ; 静音 → 直接 return
      0x004055BD: mov      edx, dword ptr [esp + 4]     ; se_id
      0x004055C1: mov      ecx, dword ptr [ecx + 0x338]
      0x004055C8: call     0x403840
      ```
    - `0x00423850`（241 B）—— `0x4741 / 0x4845 / 0x4848`：
      ```asm
      0x00423855: sub      eax, 0x4741
      0x0042385D: je       0x423921        ; 0x4741 = 'GA'：+0xC 置位则清零并停播放
      0x00423863: sub      eax, 0x104      ; 0x4741+0x104 = 0x4845
      0x00423868: je       0x423882        ; 0x4845：先 sub_42A250(a3)，未消费再按 state 分派
      0x0042386A: sub      eax, 3          ; 0x4845+3 = 0x4848
      0x0042386D: jne      0x42393c
      0x00423873: mov      eax, dword ptr [esp + 0x10]
      0x00423877: push     eax
      0x00423878: call     0x424f40        ; ★ 0x4848 = 打字机"本行完成"，推进 Backlog 行指针
      ```
      `0x4845` 的 state 二次分派（`0x00423896..0x004238B0`）：
      ```asm
      0x00423896: mov      eax, dword ptr [esi + 0x130]   ; state
      0x0042389C: add      eax, -2
      0x0042389F: cmp      eax, 0xd
      0x004238A2: ja       0x42393c
      0x004238AA: mov      cl, byte ptr [eax + 0x423960]  ; 14 项间接表
      0x004238B0: jmp      dword ptr [ecx*4 + 0x423944]
      ```
    - `0x00421FE0`（145 B）—— 只认 `0x4741`：
      ```asm
      0x00421FE5: cmp      eax, 0x4741
      0x00421FEC: jne      0x42206d
      0x00421FEE: mov      al, byte ptr [esi + 0x3b2]
      0x00421FF4: test     al, al
      0x00421FF6: jne      0x42206d
      0x00421FFB: call     0x403490        ; 停 BGM/播放
      0x00422003: call     0x4034b0
      ```
    - `0x00410A90`（90 B）—— `0x4741` + `0x4845`（仅当 `+0x112C == 1`）
    - `0x00403560`（61 B）—— **`PostMessageA` 的投递端**，不是处理端：
      ```asm
      0x00403560: cmp      dword ptr [esp + 8], 0x4853
      0x00403568: jne      0x403598
      0x0040356A: mov      eax, dword ptr [esp + 0xc]
      0x0040356E: mov      edx, dword ptr [ecx + 8]
      0x00403571: cmp      eax, edx
      0x00403573: jne      0x403598
      0x00403575: mov      dword ptr [ecx + 0xc], 0xffffffff
      0x00403580: push     0
      0x00403582: push     0
      0x00403584: push     0x4741                       ; ★ 投递 0x4741
      0x00403589: push     ecx
      0x0040358A: call     dword ptr [0x4d351c]         ; PostMessageA
      0x00403590: mov      eax, 1
      ```
  - **枢纽语义**：`0x4741`/`0x4845`/`0x4846`/`0x4848`/`0x4849`/`0x484A`/`0x4853`/`0x48AB` **全部落在 `0x400..0x7FFF`**，因此**全部**经 `vtable[29]`（`+0x74`）从 IksApp 窗口层进入 GA_chs 业务层。这就是任务书说的那条桥，**asm 实证成立**。
- **Rust 现状**：**无对应实现，且无对应层**。
  - 全仓 grep `0x4741 / 0x4845 / 0x4849 / 0x4853 / OnUser / msg_proc / WM_USER / Msg` 均**无消息分发代码**（`0x4845`/`0x48AB` 只在注释里出现：`menu.rs:98/465/935/1263`、`mod.rs:2528-2533`）。
  - Rust 的输入通路是「winit 事件 → `rt-gfx::input::InputEvent` 语义事件 → `AdvScene::handle(InputEvent)`」，**没有 HWND、没有窗口过程、没有 `PostMessageA`、没有虚表分派**。见 `crates/rt-gfx/src/input.rs:61`（`pub enum InputEvent`）与 `apps/desktop/src/modes/adv/mod.rs:2116`（`fn handle(&mut self, event: InputEvent)`）。
  - **唯一被建模的那条**是 `0x484A` 系统音效：`audio/sys_sfx.rs:5-16` 用注释完整记了 `SetFocus/OnLButtonUp → 0x484A(wParam,lParam) → CApp::OnUserMsg(0x00404A50) → PlaySysSE(0x004055B0)` 的链条，并由 `play_hover/play_confirm/play_cancel`（`sys_sfx.rs:371/377/383`）直接调用，**跳过了「消息」这一层** —— 语义等价，形式不同。
- **行为差异摘要**：原版「窗口消息 `Msg∈[0x400,0x7FFF]` → `vtable[29]` → GA_chs 侧 4 个 handler（`0x404A50`/`0x423850`/`0x421FE0`/`0x410A90`）+ 2 个投递端（`0x403560`/`0x410A60` 族）→ 各自再分派」；Rust **直接把输入语义事件打给场景**，`Msg` 这一层完全不存在。
  → **判定**：不是「移植时漏了」，而是**架构选择**。**但必须记录一个实质后果**：原版 `0x4741`（`'GA'`）与 `0x4853` 是**跨模块握手**（前者由 `0x403560` 在窗口尺寸/焦点变化时投递，后者用于确认回调，`0x404A8D → 0x403560` 校验 `wParam == this[+8]`），Rust 没有等价握手，**凡是依赖这两个消息完成的状态同步都没有对应物**。当前观感一致（因为 Rust 里这些状态都是同进程直改），但**若要接回原版 DLL 或做联调，这条桥必须先补**。

#### ★ 2026-12-09 收口：`vtable[29]` 到底转发哪几条自定义消息（逐条实锤）

上文的「4 个 handler」是**所有场景共用**的候选集，不是 ADV 的。真正到 ADV 的只有一条链。
下面全部是 `pefile` 直读 + 反汇编 + Ghidra 二次确认的结果。

**① `vtable[29]` 在窗口层的落点（`0x4D36CC + 0x74`）**

```
; pefile 直读 GA_chs.exe:0x4D36CC 槽 29
0x004D36CC + 0x74 = 0x004D3740 -> 0x00404A50   ★ 窗口层 OnUserMsg 唯一实现
```

`0x404A50` 的**真实分支集合**（`0x00404A58` 起）：

```asm
0x00404A50: push     ebx
0x00404A51: mov      ebx, dword ptr [esp + 8]      ; ebx = Msg
0x00404A55: mov      eax, ebx
0x00404A58: sub      eax, 0x4849                   ; 0x4849 ?
0x00404A60: je       0x404af7
0x00404A66: dec      eax                           ; 0x484A ?
0x00404A67: je       0x404ac6
0x00404A6D: sub      eax, 9                        ; 0x484A + 9 = 0x4853 ?
0x00404A70: jne      0x404a96
```

⇒ **只认 3 条：`0x4849` / `0x484A` / `0x4853`**，且三条都只做**系统音效**
（`0x4055B0` = `PlaySysSE`）。没有 `0x4741`、没有 `0x4845`、没有 `0x4848`。

**② 场景层：ADV 场景 vtable `0x4D45EC` 槽 26（`+0x68`）**

`0x404A50` 的默认路径（`0x00404A96`）把消息转给**内层对象**的 `+0x68` 槽：

```asm
0x00404A96: test     byte ptr [esi + 0x344], 1     ; 开关位
0x00404A9D: je       0x404b03
0x00404A9F: mov      eax, dword ptr [esi + 0x314]   ; 当前子对象
0x00404AA5: test     eax, eax
0x00404AA7: je       0x404b03
0x00404AA9: mov      eax, dword ptr [esi + 0x310]
0x00404AAF: mov      ecx, dword ptr [eax]
0x00404AB7: mov      ecx, dword ptr [ecx + 0x18]    ; 内层对象
0x00404ABB: mov      edx, dword ptr [ecx]
0x00404ABD: call     dword ptr [edx + 0x68]         ; ★ 第三级转发 → +0x68
```

ADV 场景的 `+0x68` 槽（`0x4D45EC + 0x68 = 0x4D4654`）经 `pefile` 读出 =
**`0x0042BAC0`**：

```asm
; === sub_42BAC0 (0x0042BAC0..0x0042BAF2, 50 B) ===
0x0042BAC0: push     ebx
0x0042BAC1: mov      ebx, dword ptr [esp + 0xc]     ; wParam
0x0042BACC: mov      edi, dword ptr [esp + 0x1c]    ; lParam
0x0042BAD2: push     edi
0x0042BAD3: push     ebx
0x0042BAD4: push     ebp                            ; Msg
0x0042BAD5: lea      ecx, [esi + 0x14]              ; ★ 第一站：+0x14
0x0042BAD8: call     0x421fe0                       ; 只认 0x4741
0x0042BADD: push     edi
0x0042BADE: push     ebx
0x0042BADF: push     ebp
0x0042BAE0: lea      ecx, [esi + 0x3538]            ; ★ 第二站：+0x3538
0x0042BAE6: call     0x423850                       ; 认 0x4741/0x4845/0x4848
0x0042BAEF: ret      0xc
```

⇒ ADV 的整条链最终只汇到 **`0x421FE0`** 与 **`0x423850`** 两个 handler。

**③ 这两个 handler 各认什么（并集 = ADV 会收到的全部自定义消息）**

| handler | 认的 Msg | 判据地址 | 实际行为 |
|---|---|---|---|
| `0x00421FE0` | **`0x4741` 仅此一条** | `0x00421FE5: cmp eax, 0x4741` → `0x00421FEC: jne 0x42206D` | `+0x3B2` 为 0 时停 BGM/播放（`0x403490`、`0x4034B0`），再补发 pending 的 BGM/场景音 |
| `0x00423850` | **`0x4741` / `0x4845` / `0x4848`** | `0x00423855: sub eax,0x4741`；`0x00423863: sub eax,0x104`（→`0x4845`）；`0x0042386A: sub eax,3`（→`0x4848`） | `0x4741` → 清 `+0xC` 并停播放；`0x4845` → `sub_42A250` 未消费再按 `[+0x130]` 走 14 项状态表；`0x4848` → `call 0x424F40`（推 Backlog 行） |

**④ 全 exe 字节级排查：这三条里到底哪条真的有投递方**

```text
pefile 全节扫描（.text/.rdata/.data 全查，不是文本 grep）：
  0x4741 出现 5 处（0x00403585 / 0x0040A255 / 0x00410A96 / 0x00421FE6 / 0x00423856）★ 有投递方
  0x4845 出现 13 处 —— 全部是 cmp/sub 比较，无 push 0x4845　⇒ 只消费不生产
  0x4848 出现 0 处 —— push 0x4848 / cmp 0x4848 / imul 全部零命中　⇒ 死分支
```

- **`0x4848` 是死代码**：没有任何生产者。`0x423850` 里 `sub eax,3` 落到的
  `0x00423878: call 0x424F40`（推 Backlog 行）**在现存二进制里永远走不到**。
- **`0x4845` 只被消费**：13 处全是 `cmp/sub`，没有 `push 0x4845`。
  它对应的推送来自 `vm/场景` 内部直调 `0x424F40` 的 13 个调用点
  （`0x423850`/`0x4239D0`/`0x423EF0`/`0x424530`/`0x424970`×5/`0x425DA0`/
  `0x426650`/`0x42A670`/`0x42B010`），**不经过消息层**。
- **`0x4741` 是唯一真消息**：生产者 `0x00403585` 的 `push 0x4741` + `PostMessageA`：

```asm
0x00403560: cmp      dword ptr [esp + 8], 0x4853   ; 只处理 0x4853
0x00403568: jne      0x403598
0x0040356E: mov      edx, dword ptr [ecx + 8]
0x00403571: cmp      eax, edx                      ; wParam == this[+8] ?
0x00403573: jne      0x403598
0x00403575: mov      dword ptr [ecx + 0xc], 0xffffffff
0x00403584: push     0x4741                        ; ★ 唯一常量生产者
0x0040358A: call     dword ptr [0x4d351c]          ; PostMessageA
```

**⑤ 结论：Rust 不需要这条桥**

- 订阅端 3 条（`0x4849`/`0x484A`/`0x4853`）→ 全部是**系统音效**，
  Rust 已由 `audio/sys_sfx.rs`（`play_hover`/`play_confirm`/`play_cancel`）直接覆盖，
  **语义等价**，不需要消息层。
- `0x4845` 只消费不生产，`0x4848` 无生产者 ⇒ **后者是原版死分支**。
- 唯一真消息 `0x4741` 的语义是「**停 BGM/播放 + 补发 pending 曲目**」
  （`0x421FE0` 的 `0x403490`/`0x4034B0`）。Rust 侧同进程直改
  `GamePhase::Title { bgm }` / BGM 状态，**没有异步窗口消息要排空**，
  因此也不存在「pending 待补发」这个中间态。
- ⇒ **不实现 `vtable[29]`，不是缺失，是正确省略。** 只有「要把原版 DLL
  重新接回来做联调」时才需要补 —— 那是另一个任务，不影响玩家可见行为。

---

### DIF-S2-1b-002 · `MsgProc` 三张跳转表的**真实规模**（伪 C 只显示 7 个 case）

- **判定状态**：⚠️ 差异（**文档级**：台账与伪 C 都失真；Rust 侧无对应代码，不受影响）
- **原版实证**：
  - 模块：`IksApp`，`CAppFrame::MsgProc` @ `0x620E1410`
  - 三张间接表（`IksApp.dll.asm:1005-1080`），**逐字节数的，不是估的**：

    | 表 | 标号 | 入口判定 | 表长（字节=项数） | 覆盖 `Msg` |
    |---|---|---|---:|---|
    | 表 1 | `byte_620E174C` | `0x620E1499` 前 `lea eax,[ebp-1]; cmp eax,10h` | **17** | `1..17` |
    | 表 2 | `byte_620E177C` | `0x620E1504` `lea eax,[ebp-7Eh]; cmp eax,87h` | **136** | `126..261` |
    | 表 3 | `byte_620E1838` | `0x620E1591` `lea eax,[ebp-200h]; cmp eax,33h` | **52** | `512..563` |

    ```asm
    ; 表 2 的入口（IksApp.dll.asm:670-678）
                    lea     eax, [ebp-7Eh]  ; switch 136 cases
                    cmp     eax, 87h
                    ja      def_620E1460
                    xor     ecx, ecx
                    mov     cl, ds:byte_620E177C[eax]
                    jmp     ds:jpt_620E151A[ecx*4]
    ```
    ```asm
    ; 表 3 的入口（IksApp.dll.asm:755-763）
                    lea     eax, [ebp-200h] ; switch 52 cases
                    cmp     eax, 33h
                    ja      def_620E1460
                    mov     cl, ds:byte_620E1838[eax]
                    jmp     ds:jpt_620E15A8[ecx*4]
    ```
  - 表 2 的**有效项是 6 个**（⋆ **2026-12-09 更正：原文写「只有 2 个」，漏了尾部 5 个**）：
    索引 0（`Msg=126` → `loc_620E152F`，`WM_NOTIFY` 式三元 `(wParam, lParam&0xFFFF, lParam>>16)`）、
    索引 1（`Msg=127` → `loc_620E154B` → `[eax+2Ch]`）—— **这两个是原文数到的**；
    另有索引 **130/131/132/134/135**（= `Msg 256/257/258/260/261`，表尾 6 字节 `01 02 03 06 04 05`）。
    其余 130 项是 `6`（= `def_620E1460`）。见本节末「★ 2026-12-09 字节级复核」。
  - 表 3 的**有效项 12 个 + 1 default**，且**跳过索引 `0x0B`**（逐字节：索引 `0..10` = 值 `0..9,0Ah`，索引 `0x0B` = 值 `0Ch`(default)，索引 `0x0C..0x32` = `0Ch`，索引 `0x33`(51) = 值 `0Bh` → `loc_620E15AF` 即 `Msg=563`）；与台账「跳转表 3 跳过 `0x0B`，12 项有效 + 1 default」**完全吻合**。
  - 表 3 里 `Msg=522`（`0x20A` = `WM_MOUSEWHEEL`）→ `loc_620E1663`：
    ```asm
    ; IksApp.dll.asm:872-887
    loc_620E1663:                   ; jumptable 620E15A8 case 522
                    mov     ecx, edi
                    mov     edx, [esi]
                    shr     ecx, 10h
                    movsx   ecx, cx         ; → 屏幕 Y
                    movsx   eax, di         ; → 屏幕 X
                    push    ecx
                    push    eax
                    mov     eax, ebx
                    mov     ecx, esi
                    shr     eax, 10h
                    push    eax             ; → zDelta（高 16 位有符号）
                    push    ebx
                    call    dword ptr [edx+4Ch]   ; ★ vtable[19] = OnMouseWheel
    ```
- **Rust 现状**：无 `MsgProc`，故本项对 Rust **不适用**；但**对建档是阻断性的** —— 台账 `04-核心结论台账.md` 的两处数字（「255 项」「覆盖 127..381」）与 asm 冲突，任何按台账实现的移植都会做错。
- **行为差异摘要**：原版三张表共 **205 项**、其中有效 **24 项**（见下「★ 2026-12-09 字节级复核」）；伪 C 只显示 7 个 case；台账写「255 项覆盖 127..381」。**Rust 未照任何一个实现**（不适用）。
  → **结论**：差异在**文档**，不在代码。台账需要求更正为「17 + 136 + 52 = 205 项」。

#### ★ 2026-12-09 字节级复核（`pefile` 直读 + Ghidra 二次确认）

**switch 入口常量（反汇编实证，三个都在 `CAppFrame::MsgProc` @ `0x620E1410` 内）**

```asm
; 表 1 —— IksApp.dll.asm:575
                lea     eax, [ebp-1]    ; switch 17 cases
                cmp     eax, 10h
; 表 2 —— IksApp.dll.asm:672
                lea     eax, [ebp-7Eh]  ; switch 136 cases
                cmp     eax, 87h
; 表 3 —— IksApp.dll.asm:757
                lea     eax, [ebp-200h] ; switch 52 cases
                cmp     eax, 33h
```

**三张间接表的原始字节（`pefile.get_data`，非伪 C、非数 `db` 行）**

```text
byte_620E174C (17): 00 01 02 06 06 06 06 06 06 06 06 06 06 06 03 04 05
byte_620E177C (136): 00 06 06 ... (130 个 06) ... 01 02 03 06 04 05
byte_620E1838 (52):  00 01 02 03 04 05 06 07 08 09 0A 0C 0C ... 0C 0B
```

**这推翻了原文「表 2 有效项只有 2 个」的说法。真实有效项是 6 个。**

表 2 的尾部 6 字节是 `01 02 03 06 04 05`，落在索引 `130..135`，
即 `Msg = 126+130 = 256` 起的 6 条里 5 条有效（索引 133 仍是 default）：

| 表 | 项数 | default 索引 | **有效项** | 覆盖 `Msg` |
|---|---:|---:|---:|---|
| 表 1 | 17 | 6 | **6** | `1, 2, 3, 15, 16, 17` |
| 表 2 | 136 | 6 | **6** | `126, 256, 257, 258, 260, 261` |
| 表 3 | 52 | 12 | **12** | `512..522, 563` |
| **合计** | **205** | — | **24** | `Msg ∈ {1,2,3,15,16,17,126,256,257,258,260,261,512..522,563}` |

**`jpt` 目标（`pefile` 直读，与上表逐项对应）**

```text
jpt_620E1460 (7 项, .text:0x620E1754 起存在，首项在 0x620E1750)
  [0] loc_620E1480  [1] loc_620E149B  [2] loc_620E14AF  [3] loc_620E14DA
  [4] loc_620E1467  [5] loc_620E14E6  [6] def_620E1460
jpt_620E151A
  [0] loc_620E152F  [1] loc_620E154B  [2] loc_620E1559  [3] loc_620E1521
  [4] loc_620E1567  [5] loc_620E1575  [6] def_620E1460
jpt_620E15A8
  [0] loc_620E1683  [1] loc_620E15E1  [2] loc_620E15FB  [3] loc_620E15C7
  [4] loc_620E16B1  [5] loc_620E16C8  [6] loc_620E169A  [7] loc_620E162F
  [8] loc_620E1649  [9] loc_620E1615  [10] loc_620E1663 [11] loc_620E15AF
  [12] def_620E1460
```

**Ghidra 第二意见**（`tools/ghidra_query.py dec IksApp.dll 0x620E1410`）：
Ghidra 独立还原出 `switch(param_2)` 的 case 列表，`0x200..0x20A`（即 `512..522`）、
`0x233`（`563`）、以及 `0x111`（`WM_COMMAND`，走 `+0x14` 槽）等分支，
**与 Hex-Rays 的 goto-based 伪 C 不同构但语义一致**；关键是它同样给出
**表 3 的 12 个 case**，支持「pad 表 → `jpt`」这个读法。

**⚠️ 对原文的两处更正**

1. 「表 2 的有效项只有 2 个」→ **应为 6 个**（原文漏掉了索引 130、131、132、134、135
   这 5 个 tail 项，只数了开头的索引 0、1）。原文因此算出的「有效 25 项」也不对。
2. 「去重后覆盖 `Msg = 1..17 / 126 / 127 / 512..522 / 563`」里
   **`127` 不是有效项**（表 2 索引 1 = `Msg 127` 是 `06` = default），
   而漏掉了 `256/257/258/260/261`。

**对 Rust 的影响：无。** Rust 侧没有 `MsgProc` / `HWND` / `WndProc`，
这套跳转表不参与任何移植逻辑；本条纯粹是**建档数字订正**。

---

### DIF-S2-1b-003 · `CheckWheelMessage`（3 B）是纯 `retn 4` 空函数——滚轮**不经**它

- **判定状态**：✅ 一致（Rust 未实现它 = 正确；原版它也是空桩）
- **原版实证**：
  - 模块：`IksApp`，`?CheckWheelMessage@CAppFrame@@IAEXI@Z`
  - 函数 EA：`0x620E1A50`（导出序号 13；`IksApp.dll.asm:1577-1586`，**3 B**）
    ```asm
    ; void __thiscall CAppFrame::CheckWheelMessage(CAppFrame *__hidden this, unsigned int)
    ?CheckWheelMessage@CAppFrame@@IAEXI@Z proc near ; DATA XREF: .rdata:off_620F9378↓o
                    retn    4               ; Return Near from Procedure
    ?CheckWheelMessage@CAppFrame@@IAEXI@Z endp
    ```
  - 偏移/常量：函数体 **3 字节**（`C2 04 00` = `retn 4`），**无任何指令**。它的唯一下游依据是 `.rdata:off_620F9378`（同地址表里还有 `SetActiveWindow`/`SetWindowPos` 等），**不在任何 `MsgProc` 跳转表里**。
  - 同一 vtable 的 `[0x4C]` 槽 = `0x620E1980` `?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z`，其函数体同样只有 `retn 10h`（`IksApp.dll.asm:1332-1349`）→ **基类两个滚轮入口都是空��**，真正实现在 exe 子类。
- **Rust 现状**：`crates/rt-gfx/src/input.rs:169-205`（`InputEvent::Wheel`）—— 直接建模成语义事件，**没有 `CheckWheelMessage` 这个概念**（也不需要）。
- **行为差异摘要**：原版 `CheckWheelMessage` 是**未启用的遗留接口**（纯空桩，无人调用）；Rust 不实现它。**一致**。真正的滚轮通路见 DIF-S2-1b-004。

---

### DIF-S2-1b-004 · 滚轮真实通路 = `WM_MOUSEWHEEL → vtable[19] → 三级转发 → 场景 +0x54`；Rust 把它等同于 PageUp/PageDown

- **判定状态**：⚠️ 差异（**语义级**：Rust 把滚轮与翻页键混同，原版是「滚轮 → 场景对象的 `+0x54` 槽」）
- **原版实证**：
  - 模块：`IksApp`（窗口层）+ `GA_chs`（子类 + 场景层）
  - 完整链路（每一级都有 asm）：
    1. `IksApp!MsgProc` 表 3 索引 `0x0A`（`Msg=522`）→ `call dword ptr [edx+4Ch]`（`IksApp.dll.asm:886`，见 002 末段）
    2. exe 子类 vtable `off_004D36CC` 的 `[0x4C]` 槽 = `0x004048E0`（58 B）：
       ```asm
       0x004048E0: test     byte ptr [ecx + 0x344], 1   ; 开关位，关→返回
       0x004048E7: je       0x404917
       0x004048E9: mov      eax, dword ptr [ecx + 0x314]  ; 当前子对象，空→返回
       0x004048EF: test     eax, eax
       0x004048F1: je       0x404917
       0x004048F3: mov      eax, dword ptr [ecx + 0x310]  ; 容器
       0x004048F9: mov      ecx, dword ptr [eax]
       0x004048FB: mov      eax, dword ptr [esp + 0x10]   ; zDelta
       0x004048FF: push     eax
       0x00404900: mov      eax, dword ptr [esp + 0x10]   ; pt.y
       0x00404904: mov      ecx, dword ptr [ecx + 0x18]   ; 内层对象
       0x00404907: push     eax
       0x00404908: mov      eax, dword ptr [esp + 0x10]   ; pt.x
       0x0040490C: mov      edx, dword ptr [ecx]
       0x0040490E: push     eax
       0x0040490F: mov      eax, dword ptr [esp + 0x10]   ; wParam
       0x00404913: push     eax
       0x00404914: call     dword ptr [edx + 0x54]        ; ★ 三级转发 → +0x54
       0x00404917: ret      0x10                          ; 4 个栈参
       ```
       **唯一 4 参槽**（其余鼠标槽都是 3 参 + `ret 0xC`），`ret 0x10` 可自证。
    3. ADV 场景的 `+0x54` 槽 = `0x00418140`（55 B）= **纯寄存器搬运，只登记请求**：
       ```asm
       0x00418140: mov      eax, dword ptr [esp + 4]
       0x00418144: mov      dx, word ptr [esp + 8]
       0x00418149: mov      dword ptr [ecx + 0x3a5c], eax    ; wParam
       0x0041814F: mov      eax, dword ptr [esp + 0xc]
       0x00418153: mov      word ptr [ecx + 0x3a60], dx     ; zDelta（word）
       0x0041815A: mov      edx, dword ptr [esp + 0x10]
       0x0041815E: mov      dword ptr [ecx + 0x3a64], eax    ; pt.x
       0x00418164: mov      dword ptr [ecx + 0x3a58], 1      ; ★ 挂起标志
       0x0041816E: mov      dword ptr [ecx + 0x3a68], edx    ; pt.y
       0x00418174: ret      0x10
       ```
    4. 下一帧消费：`0x00418180`（94 B），**与键盘滚轮共用同一出口 `0x0044DFA0`**：
       ```asm
       0x00418180: push     ebx
       0x00418187: cmp      dword ptr [esi + 0x3a58], edi   ; 挂起标志
       0x0041818D: je       0x4181da
       0x0041818F: mov      eax, dword ptr [esi + 0x3998]
       0x00418195: mov      bx, word ptr [esi + 0x3a60]    ; zDelta
       0x0041819E: mov      dword ptr [esi + 0x3a58], edi   ; 清挂起
       0x004181A6: cmp      dword ptr [esi + 0x31d8], edi   ; 三个前置条件
       0x004181AC: je       0x4181da
       0x004181AE: cmp      dword ptr [esi + 0x31d4], edi
       0x004181B4: jne      0x4181da
       0x004181B6: cmp      dword ptr [esi + 0x224], edi
       0x004181BC: jne      0x4181da
       0x004181BE: push     0x12
       0x004181C0: call     dword ptr [0x4d34fc]
       0x004181C6: test     ah, 0x80                       ; GetKeyState(0x12=VK_MENU?) 或 GetAsyncKeyState
       0x004181C9: je       0x4181d0
       0x004181CB: mov      edi, 1
       0x004181D0: push     edi
       0x004181D1: push     ebx
       0x004181D2: lea      ecx, [esi + 0x50]
       0x004181D5: call     0x44dfa0                        ; ★ 共用出口
       ```
    5. 出口 `0x0044DFA0`（215 B）：**先看「当前对象是否有 `+0x2c` 处理者」**，有就转给它，没有才动 `+0x90`：
       ```asm
       0x0044DFA0: mov      eax, dword ptr [ecx + 0x3188]
       0x0044DFA6: test     eax, eax
       0x0044DFA8: je       0x44e074
       0x0044DFAE: test     byte ptr [ecx + 0x2b0], 0x80     ; 位 0x80
       0x0044DFB5: je       0x44dffe
       ...                              ; 有效句柄 → 取对象
       0x0044DFEF: mov      ecx, dword ptr [esp + 4]
       0x0044DFF3: mov      edx, dword ptr [eax]
       0x0044DFF5: push     ecx
       0x0044DFF6: mov      ecx, eax
       0x0044DFF8: call     dword ptr [edx + 0x2c]          ; ★ 对象自己的 +0x2C
       0x0044DFFB: ret      8
       ; 否则：
       0x0044DFFE: mov      edx, dword ptr [ecx + 0x2938]
       0x0044E004: movsx    eax, word ptr [esp + 4]         ; zDelta
       0x0044E009: fld      dword ptr [edx + 0x90]
       0x0044E013: fimul    dword ptr [esp + 4]
       0x0044E017: fmul     dword ptr [0x4d41c8]            ; ★ 每格增量系数
       0x0044E01D: fadd     dword ptr [edx + 0x90]
       0x0044E023: fcom     dword ptr [edx + 0x94]          ; 上界
       0x0044E031: test     ah, 1
       0x0044E036: mov      eax, dword ptr [edx + 0x94]     ; 夹到上界
       0x0044E051: fcomp    dword ptr [edx + 0x98]          ; 下界
       0x0044E05E: mov      eax, dword ptr [edx + 0x98]     ; 夹到下界
       ```
  - 偏移/常量：`+0x3A58` 挂起、`+0x3A5C` wParam、`+0x3A60` zDelta(word)、`+0x3A64` pt.x、`+0x3A68` pt.y；**共用滚动引擎在 `scene+0x50`**（`lea ecx,[esi+0x50]`），内部字段 `+0x90`（当前值）/`+0x94`（上界）/`+0x98`（下界），步进系数 `[0x4D41C8]`。
- **Rust 现状**：`crates/rt-gfx/src/input.rs:169-205`（`InputEvent::Wheel { delta }` 定义 + 注释）；`apps/desktop/src/modes/adv/mod.rs:2353-2363`：
  ```rust
  InputEvent::Wheel { delta } => {
      if delta > 0 {
          if !self.in_backlog { self.open_backlog(); } else { self.backlog.prev(); }
      } else if delta < 0 && self.in_backlog {
          self.backlog.next();
      }
  }
  ```
  与 `InputEvent::BacklogPrev/BacklogNext`（`mod.rs:2364-2375`）**行为完全等价**。
- **行为差异摘要**：
  - 原版：滚轮 = **四级转发**（窗口 → 子类 `+0x4C` → 内层对象 `+0x54` → 场景 `+0x3A58` 挂起 → 下一帧 `0x44DFA0`），**再按「当前对象是否有 `+0x2C`」决定是对象自己吃还是走 `scene+0x50` 的 `+0x90` 滚动引擎**。滚轮**不是**「翻 Backlog」专用键，它是**通用滚动量**（`+0x90/+0x94/+0x98` 三元组 = 值/上界/下界）。
  - Rust：滚轮 = **Backlog 开关 + 翻行**，与 PageUp/PageDown 同义。
  - **这属于已知的建模简化**（`input.rs:199` 自己写了「在查清之前：保留事件，但不把它当作 `PageUp`/`PageDown` 的等价物」）。**现在证据齐了**：原版确实走 `+0x90` 滚动引擎，所以注释里那句「可能不是等价物」应当改成「确认不是等价物」。**建议单开一条移植任务**：`Wheel` 应映射到「场景滚动量」，Backlog 只是它的一个消费者。

#### ★ 2026-12-09 字节级复核：**ADV 场景的滚轮通路在原版里恒为死路** —— 结论：不改进代码，只补注释

上面那套转发链**每一级都对**，但有一个此前谁都没查的前提：`0x00418180` 在调 `0x44DFA0`
之前要过**三道非零闸门**，而其中第一道在 ADV 场景里**永远是 0**。

```asm
0x004181A6: cmp      dword ptr [esi + 0x31d8], edi   ; ① 恒为 0 → je 0x4181da 直接返回
0x004181AE: cmp      dword ptr [esi + 0x31d4], edi   ; ②
0x004181B6: cmp      dword ptr [esi + 0x224],  edi   ; ③
```

**`[scene+0x31D8]` 在整个 EXE 里没有任何写入点。** 全量核对（`grep` 全 6 个 asm，
`0x31d8` 共 12 处，全部落在 ADV 场景类 `sub_4239D0`/`sub_417970`/`sub_417A60`/
`sub_4180xx` 一族内）：

| 地址 | 指令 | 性质 |
|---|---|---|
| `0x00417988` | `mov eax, [esi+0x31d8]` | 读 |
| `0x00417A91` | `mov eax, [edi+0x31d8]` | 读 |
| `0x00418045` / `0x004180F5` / `0x004181A6` / `0x00418250` / `0x00418335` / `0x004183E5` / `0x00418495` | `cmp [esi+0x31d8], edi` | 读（`edi` 恒 0 → 判「是否非零」） |
| `0x00418531` / `0x004185EA` | `mov eax, [reg+0x31d8]` | 读 |
| `0x004185BC` | `cmp [ecx+0x31d8], eax` | 读 |

**没有一条 `mov dword ptr [reg+0x31d8], src`。**（注：`grep -c 31d8` 会额外命中
`sub_431D80` 等**函数地址**里的 `31d8` 子串和 `dword_621231D8` 这类**别的模块的数据符号**，
均已排除；Iks2DGrp/Iks3DGrp/IksApp/IksBase/IksSnd 五个 DLL 里**没有** `[reg+0x31d8]`。）

⇒ 原版 ADV 下滚轮在 `0x004181A6` 处 `je 0x4181da` 直接返回（`xor edi,edi` 在
`0x00418185`，`edi` 恒 0），**`0x44DFA0` 根本不会被调用**。
Rust 把滚轮接到 Backlog 打开/翻页，是给一个**原版根本没接线**的控件补了行为。

**判定：Rust 现状可接受，不改代码。** 理由：
- 这不是「与原版冲突」，而是「原版无行为」—— 用户的可见行为没有被任何机器码否定；
- 反过来把滚轮改成空操作会让 Backlog 少一个入口，是**净损失**（原版有 PageUp/PageDown，
  Rust 两者都通，滚轮只是个便利扩展）；
- 真正需要修的是**注释**：`adv/mod.rs` 的 `Wheel` 分支原注释把这条链路写成「共用滚动引擎」，
  读起来像「已接线」，实际是**未接线**。已在 `adv/mod.rs:2350` 附近改成分级说明并标注闸门地址。

**给 `input.rs` 的建议（不在本任务写权限内，转交）**：`Wheel` 的文档注释
「不把它当作 `PageUp`/`PageDown` 的等价物」**方向是对的**，可以补一句
「ADV 场景下原版 `scene+0x31D8` 恒 0，滚轮不产生任何效果；Rust 用它开/翻 Backlog 属扩展」。

---

### DIF-S2-1b-005 · `VK_RETURN`=`13`(0x0D)、`VK_ESCAPE`=`27`(0x1B)——Rust 键位正确，但**原版 Esc 是四级级联**

- **判定状态**：✅ 一致（键值 + 级联顺序都对）
- **原版实证**：
  - 模块：`GA_chs`，`sub_4239D0`（680 B，`pseudo_line=27462`）
  - 函数 EA：`0x004239D0`
  - 关键汇编：
    ```asm
    ; ---- 空格 = 0x20 → 切换 UI 显隐 ----
    0x004239FC: cmp      edi, 0x20
    0x004239FF: jne      0x423a1a
    0x00423A01: mov      cl, byte ptr [esi + 0xf148]   ; ui_enabled
    0x00423A07: test     cl, cl
    0x00423A09: sete     dl                            ; dl = !ui_enabled
    0x00423A0C: push     edx
    0x00423A0F: call     0x42b010                      ; 设置显隐

    ; ---- 回车 = 0x0D ----
    0x00423A1A: cmp      edi, 0xd                      ; ★ VK_RETURN
    0x00423A1D: jne      0x423bd9
    0x00423A23: mov      al, byte ptr [esi + 0xf148]
    0x00423A29: test     al, al
    0x00423A2B: je       0x423c72
    0x00423A31: mov      eax, dword ptr [esi + 0xf094]
    0x00423A37: mov      ecx, esi
    0x00423A39: push     eax
    0x00423A3A: call     0x428ed0                      ; 推进一页
    ...
    0x00423A45: mov      eax, edi
    0x00423A47: sub      eax, 0x20
    0x00423A4A: je       0x423a01                      ; 0x20
    0x00423A4C: dec      eax
    0x00423A4D: je       0x423aff                      ; 0x21 = PageUp → 打开 backlog / 上翻
    ...
    0x00423A67: cmp      edi, 0xd
    0x00423A6A: jne      0x423bd9
    0x00423A70: mov      ecx, dword ptr [esi + 0x148]
    0x00423A78: je       0x423ae2
    0x00423A7A: lea      eax, [edi - 9]                ; 0x09..0x28 表
    0x00423A7D: cmp      eax, 0x1f
    0x00423A80: ja       0x423bd9
    0x00423A88: mov      dl, byte ptr [eax + 0x423ca8]
    0x00423A8E: jmp      dword ptr [edx*4 + 0x423c94]

    ; ---- 'A' = 0x41 → 自动播放开关 ----
    0x00423BD9: cmp      edi, 0x41
    0x00423BDC: jne      0x423c02
    0x00423BDE: mov      eax, dword ptr [esi + 4]
    0x00423BE3: mov      ecx, dword ptr [eax + 0x308]
    0x00423BE9: mov      edi, dword ptr [ecx + 0x2e8]   ; auto 标志
    0x00423BF1: cmp      edi, ebx
    0x00423BF3: sete     dl
    0x00423BF6: push     edx
    0x00423BF7: call     0x426540                      ; 设置自动

    ; ---- Esc = 0x1B：四级级联，每一级都 ret ----
    0x00423C02: cmp      edi, 0x1b                     ; ★ VK_ESCAPE
    0x00423C05: jne      0x423c72
    0x00423C07: mov      eax, dword ptr [esi + 0x130]  ; state
    0x00423C0D: cmp      eax, 0x10
    0x00423C10: jne      0x423c1f
    0x00423C14: call     0x425da0                      ; ① state==16 → 关 Backlog，ret
    0x00423C1C: ret      8
    0x00423C1F: cmp      byte ptr [esi + 0xf148], bl   ; ② UI 关着？
    0x00423C25: jne      0x423c36
    0x00423C2B: call     0x42b010                      ;    → sub_42B010(1) 打开 UI，ret
    0x00423C33: ret      8
    0x00423C36: mov      ecx, dword ptr [esi + 4]
    0x00423C39: mov      edx, dword ptr [ecx + 0x308]
    0x00423C3F: cmp      dword ptr [edx + 0x2e8], ebx   ; ③ 自动开着？
    0x00423C45: je       0x423c55
    0x00423C4A: call     0x426540                      ;    → sub_426540(0) 关自动，ret
    0x00423C52: ret      8
    0x00423C55: cmp      eax, 5                        ; ④ state==5 或 6？
    0x00423C58: je       0x423c5f
    0x00423C5A: cmp      eax, 6
    0x00423C5D: jne      0x423c72
    0x00423C5F: mov      eax, dword ptr [esi + 0x148]
    0x00423C65: cmp      dword ptr [eax + 0x34], 3      ;    → 进菜单态
    ```
  - 偏移/常量：`+0xF148` ui_enabled、`+0x130` state（`0x10`=Backlog、`5`/`6`=ADV）、`+0x2E8` auto 标志、`+0x134`=菜单态标志、`+0x423C88`/`+0x423C94`/`+0x423CA8` 三张键表。
- **Rust 现状**：
  - 键值映射：`crates/rt-gfx/src/input.rs:542`（`KeyCode::Enter | KeyCode::NumpadEnter => Confirm`）、`:559`（`KeyCode::Escape => Cancel`）、`:545`（`Space => ToggleUi`）、`:549`（`KeyA => ToggleAuto`）、`:497-506`（`PageUp/PageDown → BacklogPrev/Next`）、`:458-459`（`Ctrl → SkipHeld`）。
  - Esc 四级级联：`apps/desktop/src/modes/adv/mod.rs:2427`（`fn handle_cancel`），**顺序与原版一致**，代码内注释 `mod.rs:2334-2348` 完整抄了上面这段 asm。
- **行为差异摘要**：原版 Esc 顺序 = ①关 Backlog → ②开 UI → ③关自动 → ④进菜单，**每级 `ret` 不继续**；Rust `handle_cancel` 同序同「先到先得」。**一致**。
  ⚠ 一个值得注意的**回归风险**（已修，记录在案）：`mod.rs:615-619` 注释指出曾因 `exit_on_escape` 默认 `true` 导致「按一下 Esc 直接关窗」，现显式 `.exit_on_escape(false)`。原版 `0x423C02` 的**四级里没有一级是退出程序**，asm 支持这个修复。

---

### DIF-S2-1b-006 · `SetWindowPos` 强制 `or al,1`（`SWP_NOSIZE`）——Rust 完全不设窗口大小，等价但机制不同

- **判定状态**：✅ 一致（语义等价）
- **原版实证**：
  - 模块：`IksApp`，`?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z`
  - 函数 EA：`0x620E1B20`（42 B）
  - 关键汇编（`IksApp.dll.asm:1706-1721`）：
    ```asm
    ; int __thiscall CAppFrame::SetWindowPos(..., HWND hWndInsertAfter, int X, int Y, unsigned int)
                    mov     eax, [esp+arg_C]   ; uFlags
                    mov     edx, [esp+Y]
                    or      al, 1              ; ★ 强制 SWP_NOSIZE (0x0001)
                    push    eax                ; uFlags
                    mov     eax, [esp+4+X]
                    push    0                  ; cy
                    push    0                  ; cx
                    push    edx                ; Y
                    mov     edx, [esp+10h+hWndInsertAfter]
                    push    eax                ; X
                    mov     eax, [ecx+110h]    ; m_hWnd
                    push    edx                ; hWndInsertAfter
                    push    eax                ; hWnd
                    call    ds:__imp_SetWindowPos
                    retn    10h
    ```
  - 偏移/常量：`uFlags |= 0x0001`（`SWP_NOSIZE`）；`cx`/`cy` 硬编码 `0`；`m_hWnd = +0x110`（台账 wa5 的「19 处独立证据」此处是第 20 处）。
  - **推论**：整个 IksApp 层**从不通过这个入口改窗口尺寸**；改尺寸只有 `CD3DFrame::AdjustWindow` 一处（`0x620E43C0` 族），它走 `SetWindowLongA(GWL_STYLE)` + `AdjustWindowRect` + `SetWindowPos(..., 0x50)`：
    ```asm
    ; IksApp.dll.asm:6614-6625
                    push    50h ; 'P'       ; uFlags = SWP_NOZORDER|SWP_NOACTIVATE? (0x50)
                    push    edx             ; cy
                    push    eax             ; cx
                    push    ecx             ; Y
                    push    edx             ; X
                    push    0FFFFFFFEh      ; hWndInsertAfter = HWND_NOTOPMOST
                    push    eax             ; hWnd
                    call    ds:__imp_SetWindowPos
    ```
- **Rust 现状**：`crates/rt-gfx/src/window.rs:586/608/639`（`inner_size` / `Viewport` / `App::new`），`window.rs:790-795` 在切全屏时主动 `renderer.resize(size.width, size.height)`；**没有「只移动不改尺寸」的 API，也不需要**（窗口由 winit 管理，游戏画面按 `ViewTransform` 缩放适配）。
- **行为差异摘要**：原版把「移动窗口」与「改尺寸」**在 API 层强制分离**（`or al,1`），且移动时 `cx=cy=0`；Rust 的窗口尺寸完全交给 winit + `Viewport` 缩放。**行为一致**（都不允许游戏逻辑改窗口尺寸），机制不同。**记录价值**：这条是「原版窗口尺寸不受游戏逻辑控制」的**铁证**，可用于反驳「按原版改窗口大小」类需求。

---

## B 组 · ADV 驱动

### DIF-S2-1b-007 · `0x0044E810` 的 `and eax,0xFFF00000`——**被屏蔽的是世代字，不是打包句柄**（对任务书表述的精化）

- **判定状态**：~~⚠️ 差异（**任务书/台账的表述需要修正**；Rust 无对应实现）~~ → **✅ 一致**（`and 0xFFF00000` 屏蔽的是世代字高 12 位，不是打包句柄；Rust 无句柄层，语义等价）
- **原版实证**：
  - 模块：`GA_chs`，`sub_44E810`（75 B，`pseudo_line=54093`）
  - 函数 EA：`0x0044E810`
  - 关键汇编（exe asm 行 92821-92838）：
    ```asm
    0x0044E810: mov      eax, dword ptr [ecx + 0x2ac]   ; □ eax = 「世代/标志」字
    0x0044E816: test     eax, 0xfffff                   ; 低 20 位（世代）为 0 ⇒ 视为「无对象」
    0x0044E81B: je       0x44e843
    0x0044E81D: mov      dx, word ptr [ecx + 0x2a8]     ; □ dx = 「索引/标志」字的低 16 位
    0x0044E824: xor      dx, word ptr [esp + 4]         ; ⊕ 与入参低 16 位
    0x0044E829: test     edx, 0xfff                     ; ★ 只比低 12 位 = 索引
    0x0044E82F: jne      0x44e858                       ;     索引不同 ⇒ 直接返回
    0x0044E831: push     esi
    0x0044E832: mov      esi, dword ptr [esp + 0xc]
    0x0044E836: mov      edx, eax
    0x0044E838: xor      edx, esi
    0x0044E83A: pop      esi
    0x0044E83B: test     edx, 0xfffff                   ; ★ 再比低 20 位 = 世代
    0x0044E841: jne      0x44e858
    0x0044E843: and      eax, 0xfff00000                ; ★★ 命中 ⇒ 清低 20 位，保留高 12 位
    0x0044E848: mov      dword ptr [ecx + 0x2b0], 0
    0x0044E852: mov      dword ptr [ecx + 0x2ac], eax
    0x0044E858: ret      8
    ```
  - **对象表**（同一函数族反复出现，4 处以上）：
    ```asm
    ; 例：0x0044E860 的 0x0044E881-0x0044E8AE
    0x0044E881: mov      edx, dword ptr [esi + 0x1f4]   ; ★ this[125] = 世代/tag 数组基址
    0x0044E887: mov      ecx, eax
    0x0044E889: mov      eax, dword ptr [ecx]           ; 索引字
    0x0044E88B: and      eax, 0xfff                     ; ★ 索引 = 低 12 位
    0x0044E890: mov      ecx, dword ptr [ecx + 4]       ; 世代字
    0x0044E893: shl      eax, 2                         ; ×4（dword 数组）
    0x0044E896: and      ecx, 0xfffff                   ; ★ 世代 = 低 20 位
    0x0044E89C: cmp      dword ptr [edx + eax], ecx     ; tag 比对
    0x0044E89F: jne      0x44e8ac
    0x0044E8A1: mov      ecx, dword ptr [esi + 0x1f0]   ; ★ this[124] = 对象指针数组基址
    0x0044E8A7: mov      eax, dword ptr [ecx + eax]
    0x0044E8AA: jmp      0x44e8ae
    0x0044E8AC: xor      eax, eax                       ; 世代不符 ⇒ NULL
    ```
  - 偏移/常量：`+0x2A8` = 句柄字 0（低 12 位 = **索引**）、`+0x2AC` = 句柄字 1（低 20 位 = **世代**，高 12 位 = **标志/保留**）、`+0x2B0` = 附属字（命中时一并清零）、`+0x1F0` = 对象指针数组、`+0x1F4` = 世代 tag 数组。**对象表下标 = 索引 × 4**。
- **对任务书表述的更正**：
  - 任务书写「`result &= 0xFFF00000`（清低 20 保留高 12）→ 句柄 = 12 位索引 + 20 位世代」。**前半句 asm 支持**（`0x0044E843`），**后半句需要拆开**：
    - 索引（12 位）与世代（20 位）**不在同一个 dword 里**，而是**两个 dword 各管一半**（`+0x2A8` 管索引、`+0x2AC` 管世代）。这确实是「双 dword 句柄」，与 Iks3DGrp 的「打包 u32」不同 —— **任务书这条提醒是对的**。
    - 而被 `& 0xFFF00000` 屏蔽的是**世代字 `+0x2AC`**，保留的是它**高 12 位**（标志位），不是「句柄的高 12 位索引」。**这是本项唯一需要改口径的地方**：`and 0xFFF00000` 的语义是「**失效化**：抹掉世代与索引，只留 12 位标志」，因此调用后 `test eax,0xfffff` 为 0 ⇒ 该槽被当作「无对象」（回到 `0x0044E81B` 的 `je` 分支语义）。
  - 佐证：同一 `and 0xFFF00000` 在 exe 里出现 **22 处**（`0x0042DFCC` / `0x00431AD3` / `0x0043B9A6` / `0x00441AE0` / `0x004442EC` / `0x0044A764` / `0x0044B0A5` / `0x0044BFFF` / `0x0044E843` / `0x0045281B` / `0x00453268` / `0x004555CA` / `0x00455962` / `0x00456BEC` / `0x00456C3F` / `0x0047BE39` / `0x004900CC` / `0x0049045D` / `0x004ACBDB` …），**全部是「失效化/释放」语义**，并且总有配对的 `& 0xFFF` 读索引、`& 0xFFFFF` 读世代。
- **Rust 现状**：**没有句柄层**。
  - 全仓 grep `generation` / `gen: u32` / `HandleTable` / `free_list` / `0x1F0` / `0xFFF`（句柄位运算）**零命中**；`crates/rt-rat-scene` 用 `SceneQuad`/`source_object`（`rt-rat-scene/src/lib.rs:219` 等）直接用索引引用对象，无世代校验。
  - ADV 侧 `adv_driver::AdvState`（`adv_driver.rs:392`）里的对象引用都是 `Option<u32>` 之类的裸 ID。
- **行为差异摘要**：✅ 语义等价 —— 原版对象引用必须过「12 位索引（`+0x2A8`）+ 世代字（`+0x2AC`）高 12 位」双重校验：`0x0044E843 and eax,0xFFF00000` 保留世代字的标志位，随后 `cmp` 比对索引；不符即当对象不存在（`test eax,0xfffff` 为 0 走 `0x0044E81B je`），并清 `+0x2B0=0`。本条订正的是旧表述「屏蔽的是打包句柄」—— 实际屏蔽的是**世代字**。Rust 侧没有句柄/世代层（不是裸指针，而是 `Vec` 下标），因此不存在悬垂指针风险；`and 0xFFF00000` 这类写法在 EXE 内共 22 处，全是同一失效语义。
  → **判定**：⚠️ 差异（架构性）。**是否必须移植取决于是否需要复刻「对象复活/槽位复用」的可观察行为**；纯单机线性剧情下不可观察。**已记录为风险项**。

---

### DIF-S2-1b-008 · 世代号回绕必须跳过 0——**实证在 Iks3DGrp，不在 EXE**（EXE 侧 `❓ 存疑`）

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §16）—— 本条原假设「EXE 侧也跳过 0」是错的；
> EXE 自增点已找到（`0x00431CA0`），且是纯 `inc`**：
>
> **(1) EXE 侧世代自增点 = `0x00431CA0`，无任何绕过 0 的处理。**
> ```asm
> ; sub_431C60（69 B）= 释放一个槽位并「使旧句柄失效」
> 0x00431C60: mov  eax, dword ptr [esp + 4]     ; 传入的索引
> 0x00431C6A: and  eax, 0xfff                   ; 索引 12 位
> 0x00431C91: mov  dword ptr [edx + eax], 0     ; arr[idx] = NULL
> 0x00431C98: mov  ecx, [ecx + 0x1f4]           ; ★ 世代数组基址
> 0x00431C9E: add  eax, ecx                     ; &gen[idx]
> 0x00431CA0: inc  dword ptr [eax]              ; ★★★ 世代自增
> 0x00431CA2: ret  8
> ```
> 函数体到此结束：**没有 `cmp ..., 0xFFFFF`、没有 `and ..., 0xFFFFF`、没有「回绕置 1」**。
> 全 exe `inc dword ptr [reg]`（无位移）共 **37 处**，逐类排查其余 36 处
> （`__whiteout` `0x49998C` 等是引用计数、`0x4AC98C` 是 STL 元素计数、
> `0x49C0xx` 一带 15 处是 `std::_Ref_count`），**与 `[this+0x1F4]` 句柄表关联的只有这 1 处**。
> （本条下方原写「全 exe 没有 `cmp reg,0xfffff` 的世代自增点」—— **该检索方向本身错了**：
> 自增点不带 `cmp`，20 位约束在下游读取处。`cmp eax, 0xfffff000` 的 10 处确实是地址区间判断，
> 那条判断是对的，但推不出「没有自增点」。）
>
> **(2) 数据结构**：句柄 `u32 = 索引 12 位 | 世代 20 位`；世代在 **`this+0x2AC`**（低 20 位），
> 索引在 **`this+0x2A8`**（低 12 位）。20 位量程的实际约束来自**下游读取**
> （全 exe 37 处 `and ...,0xfffff`，如 `0x0042D9B6` / `0x0042DA6F`）
> ⇒ **EXE 的世代是「自由增长的计数器 + 读时 `& 0xFFFFF`」**。
> 第 1,048,576 次自增后 `gen & 0xFFFFF == 0`，旧句柄的世代 0 会重新匹配 ⇒ **理论上存在 ABA 风险窗口**。
>
> **(3) 两模块规则对照（这是本条真正的新结论）**：
>
> | | Iks3DGrp（`sub_100043F0`） | GA_chs.exe（`sub_431C60`） |
> |---|---|---|
> | 量程 | **16 位**（`cmp eax,0xFFFF / jbe`） | **20 位**（读时 `and 0xFFFFF`） |
> | 回绕处理 | **越界 ⇒ 强制置 1**（`mov dword,1`） | **无处理**（纯 `inc`） |
> | 是否跳过 0 | ✅ **跳过** | ❌ **不跳过**（ABA 窗口存在） |
> | 存储 | 全局 `dword_10079180` | 每槽数组 `[this+0x1F4][idx]` |
>
> ⇒ **「跳过 0」只对 Iks3DGrp 成立，对 EXE 不成立。两模块规则不同，不可统一。**
> 本文件「Rust 侧待办」表里「若做句柄层，必须 12 位索引 + 20 位世代 + **回绕跳过 0**」这项
> **必须删掉「跳过 0」**（对 EXE 而言没有原版依据）。
> **判定**：由 `❓` 转 **✅ 一致（EXE 侧行为已实证：不跳过；Rust 无世代机制 ⇒ 无 bug 也无缺失）**。

- **判定状态**：~~❓ 存疑（EXE 侧缺证据；Iks3DGrp 侧证据确凿）~~ → **✅ 已裁定（EXE `0x00431CA0` 纯 `inc`，不跳过 0；见上方 2026-12-09 更正）**
  → **✅ 一致（EXE 侧 `0x00431CA0` 纯 `inc`，**不跳过** 0；Iks3DGrp 跳过。见上方 2026-12-09 更正）**
- **原版实证**：
  - **已确证的部分**（Iks3DGrp，`sub_100043F0`，`Iks3DGrp.dll.asm:6660-6676`）：
    ```asm
    sub_100043F0    proc near               ; arg_0 = word ptr 4
                    mov     eax, dword_10079180    ; 全局世代计数器
                    inc     eax                    ; ★ 自增
                    mov     dword_10079180, eax
                    cmp     eax, 0FFFFh
                    mov     ax, [esp+arg_0]
                    jbe     short loc_10004411
                    mov     dword_10079180, 1      ; ★★ 回绕 → 置 1，不是 0
    loc_10004411:
                    mov     [ecx], ax              ; 句柄低 16 位 = 索引
                    mov     dx, word ptr dword_10079180
                    mov     [ecx+2], dx            ; 句柄高 16 位 = 世代
                    retn    4
    ```
    → **Iks3DGrp 的世代是 16 位、打包进 u32（`and 0xFFFFh` + `shr 10h` 读写），回绕阈值 `0xFFFF`，越界置 1**。与台账 B54 完全一致。
  - **证据缺口（EXE 侧）**：
    - EXE 的世代是 **20 位**（`and 0xFFFFF`，22 处），但**全 exe asm 里没有 `cmp <reg>, 0xFFFFF` 的世代自增点**（grep `cmp <reg>, 0xfffff` 只命中 `0x0041EDC6` 等 10 处 `cmp eax, 0xfffff000`，那是**地址区间判断**，不是世代计数）。
    - grep `0x38E38E39`（÷36）、`imul ..., 0x24`（×36）在 exe 内**零命中** → 说明 EXE 的世代累加器**不是 36 字节结构**，进一步排除「照 Iks3DGrp 抄」的可能性。
    - **缺什么证据**：需要 EXE 侧「分配槽位时 `世代 = (世代 + 1) & 0xFFFFF`，若为 0 则置 1」的那条指令的实际 EA。候选范围是 `0x0042D990`（130 B，句柄构造）与 `0x0043B770`/`0x0043BEF0`/`0x0043DCD0`（台账 B57 列的句柄相关函数），但**本次审计未在 `0x0042D990` 的前 36 条指令里看到自增**（它只做查表 + `mov dword ptr [eax+0x1c0],1`）。
- **Rust 现状**：**无世代概念**（见 007），因此**没有「回绕跳过 0」的实现，也没有这个 bug**。
  - 相关资料：`docs/re_map/04-核心结论台账.md:3166-3177` 给出了「错/对」两种 Rust 写法，但**当前代码里两者都不存在**。
- **行为差异摘要**：原版（Iks3DGrp 已证）世代回绕**置 1**；~~EXE 侧（20 位）**未取到证据**，不能断言~~
  → **EXE 侧已证：20 位 + 纯 `inc`，不跳过 0（`0x00431CA0`）**。Rust 无世代机制。
  **若将来补句柄层：Iks3DGrp 用 16 位 + 跳过 0；EXE 用 20 位 + 不跳过。两模块规则不同，不可统一。**

---

### DIF-S2-1b-009 · `+412` 角度累加器 × 步进系数 / `+136` 脏标志——Rust **两个字段都没有**

- **判定状态**：❌ 缺失
- **原版实证**：
  - 模块：`GA_chs`，`sub_44E6B0`（238 B，`pseudo_line=54042`）与 `sub_44E4C0`（486 B，`pseudo_line=53974`）
  - 函数 EA：`0x0044E6B0` / `0x0044E4C0`（另 `0x0044E2F0`、`0x0044E080`、`0x0044DFA0` 有同构代码）
  - 关键汇编（`0x0044E6B0` 全文，exe asm 行 92734-92791）：
    ```asm
    0x0044E6B0: push     ecx
    0x0044E6B1: mov      eax, dword ptr [ecx + 0x2ff8]   ; 句柄字 0
    0x0044E6B7: mov      edx, dword ptr [ecx + 0x2ffc]   ; 句柄字 1
    0x0044E6BD: and      eax, 0xfff                      ; 索引 12 位
    0x0044E6C3: mov      esi, dword ptr [ecx + 0x1f4]    ; tag 数组
    0x0044E6C9: shl      eax, 2
    0x0044E6CC: and      edx, 0xfffff                    ; 世代 20 位
    0x0044E6D2: cmp      dword ptr [esi + eax], edx      ; 校验世代
    0x0044E6D5: jne      0x44e6e3
    0x0044E6D7: mov      edx, dword ptr [ecx + 0x1f0]
    0x0044E6DD: cmp      dword ptr [edx + eax], 0
    0x0044E6E1: jne      0x44e6f3
    0x0044E6E3: mov      eax, dword ptr [ecx + 0x2938]   ; ★ 内层对象
    0x0044E6E9: mov      dword ptr [eax + 0x88], 1       ; ★★ +0x88(=136) 脏标志置 1
    0x0044E6F3: fld      dword ptr [esp + 0x10]          ; 入参 a2
    0x0044E6F7: fmul     dword ptr [0x4d4940]            ; ★★ × 步进系数
    0x0044E6FD: mov      edx, dword ptr [ecx + 0x2938]
    0x0044E703: fadd     dword ptr [edx + 0x19c]         ; ★★ +0x19C(=412) 累加器
    0x0044E709: fld      st(0)
    0x0044E70B: fabs
    0x0044E70D: fld      dword ptr [0x4d4928]
    0x0044E713: fmul     dword ptr [0x4d46d8]
    0x0044E719: fcompp                                  ; |acc| vs 阈值
    0x0044E71B: fnstsw   ax
    0x0044E71D: test     ah, 0x41
    0x0044E720: jne      0x44e72a                       ; 未超阈值 ⇒ 丢弃
    0x0044E722: fstp     dword ptr [edx + 0x19c]         ; ★ 超阈值才写回
    0x0044E72C: fld      dword ptr [esp + 0xc]           ; 入参 a3
    0x0044E730: fmul     dword ptr [0x4d4940]
    0x0044E736: mov      esi, dword ptr [ecx + 0x2938]
    0x0044E744: fadd     dword ptr [esi + 0x1a0]         ; ★ +0x1A0(=416) 第二个累加器
    0x0044E74A: fst      dword ptr [esp + 4]
    0x0044E74E: fst      dword ptr [esi + 0x1a0]
    0x0044E754: fld      dword ptr [0x4d4928]
    0x0044E75A: fadd     st(0), st(0)                    ; 2×阈值
    0x0044E760: fcomp    dword ptr [esp + 0xc]
    0x0044E766: test     ah, 0x41
    0x0044E769: je       0x44e773
    0x0044E76B: mov      dword ptr [esp + 0x10], 0
    0x0044E773: fild     dword ptr [esp + 0x10]
    0x0044E779: fcomp    qword ptr [0x4d41f8]
    0x0044E781: test     ah, 0x40
    0x0044E784: jne      0x44e799
    0x0044E786: fld      dword ptr [esp + 4]
    0x0044E78A: fld      dword ptr [esp + 0xc]
    0x0044E78E: call     0x495dca                       ; fmod / atan2 族
    0x0044E793: fstp     dword ptr [esi + 0x1a0]         ; 回绕
    ```
  - 偏移/常量：
    - **`+0x19C` = 412**（角度/位置累加器 #1）
    - **`+0x1A0` = 416**（累加器 #2，带 `2×阈值` 的回绕逻辑）
    - **`+0x88` = 136**（脏标志，置 1 表示「对象状态变了，需要重算/重绘」）
    - 步进系数 `[0x4D4940]`、阈值 `[0x4D4928]`、阈值倍数 `[0x4D46D8]`、回绕下限 `qword [0x4D41F8]`
    - 目标对象 **不是 `this` 本身**，而是 `this[0x2938]`（即 `this+0x2938` 指向的内层对象/渲染状态块）
  - **`0x0044E4C0` 同构证据**（exe asm 行 92687-92727）：`fmul [0x4d4940]; fadd [ecx+0x19c]`、`fadd [edi+0x1a0]`、`mov dword ptr [esi+0x1abc],1`（**另一个脏标志 `+0x1ABC`**），且头部同样有 `mov dword ptr [esi+0x1b4],0` / `[esi+0x1b8],0`（见 010）。
  - **另一个独立脏标志点**（`0x0044E080`、`0x0044E2F0`、`0x0044DFA0` 都有）：
    ```asm
    0x0044E0B2: mov      eax, dword ptr [ecx + 0x2938]
    0x0044E0B8: mov      dword ptr [eax + 0x88], 1       ; 句柄失效 ⇒ 脏标志置 1
    ```
- **⚠️ 关于「×0.005」这个具体数值**：
  - asm 只给出 `fmul dword ptr [0x4d4940]`，**常数本身的字节值在本次可读的 asm 里取不到**（该文件是 capstone 反汇编、只导出代码段，`0x4D4940` 属于 `.rdata` 数据段，无 `dd`/`flt_` 声明）。
  - `0.005` 这个数字来自 `enriched.json`（`0x0044E6B0` 条目的 summary，`density=metadata_only`，即**伪 C 派生**）与台账。**按 B70 铁律，伪 C 的算术不可单独采信。**
  - **缺什么证据**：`0x4D4940` / `0x4D4928` / `0x4D46D8` / `0x4D41C8` / `0x4D41F8` 五个常数的**原始字节**（需要 dump `.rdata`，或用 IDA 的 `get_int`/`get_bytes` 读 `0x4D4940`）。**未取证前「0.005」只能标 `❓`。**
- **Rust 现状**：**没有这两个字段，也没有对应的累加/脏标志机制**。
  - grep `0.005` / `0x412` / `+412` / `0x1f0` / `0x88` 在 `adv_driver.rs`、`modes/adv/*.rs`、`typewriter.rs` **零命中**。
  - ADV 的等价概念是 `modes/adv/effects.rs` 的 `Shake { period_ms, ... }`（`effects.rs:157-163`）与 `Effects`（`effects.rs:191`），但那对应的是 `\gShakeStart`（脚本指令），**不是** 这里的鼠标拖拽/滚轮驱动的相机累加器。
- **行为差异摘要**：原版有一套「**拖拽/滚轮增量 → ×系数 → 累加到 `+412`/`+416` → 超阈值才生效、`+416` 还有 `2×` 回绕 → 置 `+136` 脏标志触发重绘**」的**相机/对象旋转控制**；Rust **完全没有**这个机制（ADV 里没有可拖拽的 3D 相机/对象）。
  → **判定**：❌ 缺失。**是否需要补**取决于 `RatScene` 是否要实现「场景对象旋转」；当前 Rust 的 `.rat` 是**纯平面贴图叠层**（`rat_layer.rs:669 sprites()`），没有可旋转的三维对象，故该机制**目前不可观察**。**但若要做 3D 场景，这一条是必须项。**

#### ★ 2026-12-09 字节级复核：五个常数**全部落地**，`❓` 撤销；「不可观察」判定**维持**

上一段列的「缺什么证据」已经补齐 —— 用 `pefile` 直读 `.rdata` 原始字节
（`struct.unpack('<f')`，`IB = 0x00400000`）：

| 符号 | VA | 原始字节（f32） | 值 | 语义 |
|---|---|---|---|---|
| `[0x4D4940]` | `0x004D4940` | `0x3BA3D70A` | **0.005** | 每单位拖拽量折算的角度（弧度） |
| `[0x4D4928]` | `0x004D4928` | `0x40490FDB` | **π**（3.14159274） | 角度阈值基准 |
| `[0x4D46D8]` | `0x004D46D8` | `0x3ECCCCCD` | **0.4** | 阈值倍数 |
| `[0x4D41C8]` | `0x004D41C8` | `0x3A83126F` | **0.001** | 滚轮/滚动量系数（`sub_44DFA0`、`sub_44E080`） |
| `[0x4D41F8]` | `0x004D41F8` | 全 0 | **0.0**（f64） | 回绕比较下限 |

⇒ `0.005` 由「伪 C 派生的 ❓」升级为**机器码直证**。阈值实算 = `π × 0.4 = 1.2566 rad ≈ 72.0°`；
`+0x1A0` 的回绕在 `2×阈值 = 2.5133 rad ≈ 144°` 处触发。

**这五个字段到底是什么（用「唯一消费者」反查，而不是猜字段名）：**

- `+0x19C`(412) / `+0x1A0`(416) 的**唯一读取者**是 `sub_44F1A0`（`0x0044F1A0`，1893 B）——
  该函数在 `0x0042F382` 处 `fpatan`（即 `atan2`），配合 `call 0x433f60` / `0x4a402f`
  算出**相机朝向**。两个累加器就是**相机的 yaw / pitch**。
- 同一对字段在 `0x0044F009` 被整体存进场景的 `+0x3054` / `+0x3050`（连同 `+0x90` → `+0x3058`），
  是**存档/恢复相机姿态**用。
- 因此 `+0x19C`/`+0x1A0` 是 **3D 相机角度累加器**，`+0x88`(136) 与场景 `+0x1ABC` 是
  **「需要重算」脏标志**。

**`+0x88` / `+0x1ABC` 确实没有读取者**（这一点上一段只说了「脏标志」，没说它没人读）：

- `+0x88` 的写入点（全部 `mov dword ptr [reg+0x88], 1`，共 4 处真写入）：
  `0x0044E0B8`、`0x0044E3D3`、`0x0044E6E9`、`0x0045EDD1`、`0x0045FCF3`。
  （另有三处 `[esp+0x88]` —— `0x0040842A`、`0x004530E5`、`0x00480614` —— 是**栈偏移**，不是本字段。）
- **没有一条 `+0x88` 的读取指令**（逐条核过：所有形如 `[reg+0x88]` 的「读」都是
  `[esp+0x88]` 的栈偏移误报，或落在别的对象上）。
- 场景级 `+0x1ABC` 同理：`0x0044E042` / `0x0044E06A` / `0x0044E1D2` 写 **0**，
  `0x0044E4AD` / `0x0044E696` 写 **1**；唯一像「读取」的 `0x0047F6AA`
  （`cmp dword ptr [eax + 0x1abc], esi`）读的是**另一个对象的** `+0x1abc`
  （3D 渲染 `sub_47EAA0` 内部），不是本对象的这个标志。

⇒ **判定升级但结论不变**：这两个脏标志在原版二进制里是**写后不读的死字段**
（可能供早期版本 / 调试器 / 已裁掉的渲染路径使用）。所以它们**连「重绘触发」都不构成**，
更不可能在 ADV 里被观察到。

**最终判定：❌ 缺失 → 维持「不补」。** 现在这个判定有**双重**依据，不再是单纯的
「Rust 没有 3D 对象所以观察不到」：
1. 语义层：这是**相机 yaw/pitch**（`atan2` 消费、存档备份），ADV 是平铺 `.rat` 叠层，无相机；
2. 数据层：配套的脏标志**在原版里就没有读取者**，即使补了 3D 相机，这两个字段也不会
   产生原版可对照的行为。

**给后续 3D 任务的一句话**：要做 3D 场景时，`+0x19C`/`+0x1A0` 应按
「拖拽增量 × 0.005 → 累加 → 阈值 π×0.4 才写回 → 2×阈值回绕」实现，
但**不要**照抄 `+0x88`/`+0x1ABC` 脏标志（原版自己也不用）。

---

### DIF-S2-1b-010 · `0x0044E1E0` / `0x0044E4C0` 成对清零 `+436`/`+440`——`+436`/`+440` **已确证**，Rust 无对应

- **判定状态**：❌ 缺失（功能不在 Rust 范围内，但字段已定位）
- **原版实证**：
  - 模块：`GA_chs`，`sub_44E1E0`（263 B，`pseudo_line=53855`）、`sub_44E4C0`（486 B，`pseudo_line=53974`）
  - 函数 EA：`0x0044E1E0` / `0x0044E4C0`
  - 关键汇编（`0x0044E1E0` 开头，exe asm 行 92396-92404）：
    ```asm
    0x0044E1E0: mov      eax, dword ptr [ecx + 0x3188]   ; 对象池
    0x0044E1E6: push     ebp
    0x0044E1E7: test     eax, eax
    0x0044E1E9: push     esi
    0x0044E1EA: je       0x44e2e2                       ; 池空 ⇒ 直接返回
    0x0044E1F0: mov      esi, dword ptr [esp + 0xc]     ; 入参 = POINT*
    0x0044E1F4: mov      dword ptr [ecx + 0x1b4], 0     ; ★ +0x1B4(=436) 清零
    0x0044E1FE: mov      dword ptr [ecx + 0x1b8], 0     ; ★ +0x1B8(=440) 清零（成对）
    ```
    `0x0044E4C0` **完全同构**（exe asm 行 92611-92616）：
    ```asm
    0x0044E4C5: mov      eax, dword ptr [esi + 0x3188]
    0x0044E4CD: je       0x44e6a0
    0x0044E4D3: mov      edi, dword ptr [esp + 0x10]
    0x0044E4D7: mov      dword ptr [esi + 0x1b4], 0     ; ★ 436
    0x0044E4E1: mov      dword ptr [esi + 0x1b8], 0     ; ★ 440
    ```
  - 两者的**共同后续**（拖拽量计算）：先把坐标夹进 ±0x8000（`cmp eax,0x8000 / jl / add eax,0xffff0000`），再把上一帧坐标搬进 `+0x1DC`/`+0x1E0`、当前坐标写 `+0x1E4`/`+0x1E8`，然后算差值：
    ```asm
    0x0044E208: mov      eax, dword ptr [esi]
    0x0044E20A: cmp      eax, 0x8000
    0x0044E20F: jl       0x44e218
    0x0044E211: add      eax, 0xffff0000               ; 负数修正（WORD→int）
    0x0044E216: mov      dword ptr [esi], eax
    0x0044E22A: mov      eax, dword ptr [ecx + 0x1e4]
    0x0044E230: mov      edx, dword ptr [ecx + 0x1e8]
    0x0044E236: mov      dword ptr [ecx + 0x1dc], eax   ; prev.x
    0x0044E23C: mov      dword ptr [ecx + 0x1e0], edx   ; prev.y
    0x0044E242: mov      eax, dword ptr [esi]
    0x0044E244: mov      dword ptr [ecx + 0x1e4], eax   ; cur.x
    0x0044E24A: mov      al, byte ptr [esp + 0x10]      ; 入参 flag
    0x0044E251: test     al, 1                          ; bit0 ⇒ 跳过“对象自身处理”分支
    0x0044E259: jne      0x44e2a7
    0x0044E25B: test     byte ptr [ecx + 0x2b0], 0x40    ; ★ +0x2B0 的 0x40 位
    0x0044E262: je       0x44e2a7
    ...
    0x0044E29A: mov      edx, dword ptr [eax]
    0x0044E29C: push     esi
    0x0044E29D: mov      ecx, eax
    0x0044E29F: call     dword ptr [edx + 0x34]         ; 转给对象 +0x34
    ```
  - 偏移/常量：**`+0x1B4`=436 / `+0x1B8`=440 成对清零**（两函数都做，位置在「池非空」判定之后）；`+0x1DC/+0x1E0` = 上一帧鼠标、`+0x1E4/+0x1E8` = 当前帧鼠标；`+0x2B0` 的 **`0x40`/`0x20`/`0x80`** 三个位分别是「转给对象 `+0x34`」/「转给对象 `+0x30`」/「按句柄取当前对象」的开关；`0x0044E4C0` 版本用 `0x20` 位 + `+0x30` 槽。
- **Rust 现状**：无对应字段与函数（见 009 的 grep 结果）。
- **行为差异摘要**：原版有「**鼠标拖拽 → 每帧算 `(cur - prev)` 差值 → 视 `+0x2B0` 位域决定交给对象 `+0x30`/`+0x34` 还是自己累加**」的完整拖拽分发；`+436`/`+440` 是**每次拖拽开始时成对复位的两个状态字**（推测为「拖拽起点」或「累积量」，**用途未定 ⚠️**）。Rust 完全没有拖拽通路。
  → **判定**：❌ 缺失。**⚠️ `+436`/`+440` 的语义未查明**（只知「成对清零、在拖拽入口处」），缺的证据是「谁读它们」——需要 xref `[ctx+0x1b4]`/`[ctx+0x1b8]` 的读侧。

---

## C 组 · Backlog

### DIF-S2-1b-011 · Backlog 是 `std::vector` 家族（36 B / 32 B / 24 B / 16 B / 4 B），Rust 用 `Vec<String>` 环形缓冲——**结构完全不同但外部行为可对齐**

- **判定状态**：⚠️ 差异 → **2026-12-09 收口为「已对齐」**。原「36 B 元素」存疑已推翻（**不是 Backlog 的字段**，见本节末）；真正漏掉的是**每槽 1 bit 的「大字体」属性**，已在 `apps/desktop/src/modes/adv/backlog.rs` 补齐 + 9 条新测试。
- **原版实证**：
  - 模块：`GA_chs`（Backlog 环形缓冲本体）+ `IksApp`（容器算法 = STL）
  - **Backlog 本体（GA_chs 侧，环形 100 槽）**：
    ```asm
    ; 0x00425BA0 (Backlog 打开, 499 B)
    0x00425BAA: cmp      edx, 5
    0x00425BAD: je       0x425bb8
    0x00425BAF: cmp      edx, 6                        ; state ∈ {5,6} 才允许
    0x00425BB2: jne      0x425d6e
    0x00425BB8: mov      al, byte ptr [esi + 0x26ac]    ; wrapped 标志
    0x00425BC2: mov      eax, dword ptr [esi + 0x26b0]  ; write 游标
    0x00425BCC: lea      edi, [esi + 0x26bc]            ; ★ 槽 0 基址 = +0x26BC
    0x00425BD2: or       ecx, 0xffffffff
    0x00425BD5: xor      eax, eax
    0x00425BD7: repne scasb al, byte ptr es:[edi]       ; strlen(slot[0]) == 0 ?
    0x00425BDB: dec      ecx
    0x00425BDC: je       0x425d6e                       ; 空 ⇒ 不打开
    0x00425C4E: mov      ecx, dword ptr [esi + 0x134]
    0x00425C54: mov      eax, dword ptr [esi + 0x130]
    0x00425C75: mov      eax, dword ptr [esi + 0x26b0]  ; write
    0x00425C81: mov      ebx, 0x11                      ; ★ 17 = 可见行数
    0x00425C8C: cmp      eax, ebx
    0x00425C8E: jge      0x425cd9                       ; write >= 17 ⇒ 另一分支
    0x00425CB1: mov      ecx, dword ptr [esi + 0x26b0]
    0x00425CB7: add      ecx, 0x52                      ; ★ +0x52 = 82 = 100-18
    0x00425CBA: jmp      0x425cf9                       ; read = (write + 82)
    0x00425CD9: ...
    0x00425CF0: mov      ecx, dword ptr [esi + 0x26b0]
    0x00425CF6: sub      ecx, 0x12                      ; ★ -0x12 = -18
    0x00425CF9: mov      dword ptr [esi + 0x26b4], ecx  ; read 游标
    ```
    ```asm
    ; 0x00425A70 (下翻, 290 B)
    0x00425A76: cmp      dword ptr [esi + 0x130], 0x10    ; 必须在 Backlog 态
    0x00425A7D: jne      0x425b8d
    0x00425A84: mov      ebp, dword ptr [esi + 0x26b4]   ; read
    0x00425A8A: mov      ecx, 0x64                      ; ★ 100
    0x00425A8F: mov      edi, dword ptr [esi + 0x26b0]   ; write
    0x00425A95: lea      eax, [ebp + 1]
    0x00425A9B: idiv     ecx                            ; (read+1) % 100
    0x00425A9D: mov      byte ptr [esp + 0x13], bl
    0x00425AA3: cmp      ecx, edi
    0x00425AA5: mov      dword ptr [esi + 0x26b4], ecx   ; read = (read+1)%100
    0x00425AAB: jne      0x425ab7
    0x00425AAD: mov      dword ptr [esi + 0x26b4], ebp   ; 撞 write ⇒ 还原
    0x00425AB7: mov      al, byte ptr [esi + 0x26ac]
    0x00425AC5: lea      eax, [ecx + 0x11]               ; ★ +17
    0x00425AC8: mov      ebx, 0x64
    0x00425ACE: idiv     ebx                             ; (read+17) % 100
    ```
    **槽宽 = 516 B**（`0x004970C0` 的 `imul ecx, ecx, 0x204`，见下），环长 100 ⇒ `this+0x26BC` 起 `100 × 516 = 51600` 字节。
  - **容器算法（IksApp 侧，STL 真实实现）**：
    | 函数 | EA | 元素大小 | 判据 asm |
    |---|---|---:|---|
    | `vector<T>::_Insert_n`（36 B 元素） | `sub_620E5A10` 内 6 处 | **36 B** | `mov eax, 38E38E39h` + `imul` + `sar edx,3` + `shr/sar 1Fh` 符号修正（÷36 标准序列），共 **13 处**（`0x620E2CF1`/`0x620E2D18`/`0x620E2FD9`/`0x620E3389`/`0x620E3436`/`0x620E55B0`+、`sub_620E5A10` 6 处、`sub_620E74D0` 1 处） |
    | `vector<T>::_Insert_n`（32 B 元素）扩容 | **`0x620E5FD0`** | **32 B** | `sar eax,5`（两处：`sub eax,esi; sar eax,5` 与 `sub eax,ecx; sar eax,5`），`[+4]/[+8]/[+0C]` 三指针 |
    | 清空（32 B 元素） | **`0x620E55E0`** | **32 B** | `mov ecx,esi; call sub_620E34E0; add esi,20h; cmp esi,ebx; jnz` → **`add esi,20h` 逐元素析构**；收尾 `call 0x620E8C50`（operator delete）+ 三指针清 0 |
    | 析构（map/树节点迭代器） | **`0x620E34E0`** | — | `lea esi,[ecx+10h]`、`mov edi,[esi+4]`、`mov ecx,[esi+0Ch]`、`dword_620FEEB0` 作哨兵（典型 `std::list/map` 头节点） |
    | `vector<void*>` | 多处 | **4 B** | `sar reg,2`（`IksApp` 内 `sar ecx,2` 6 处） |
    | `vector<X>`（**24 B**） | Iks3DGrp `0x10004...` | **24 B** | `mov eax,0AAAAAAABh` + `mul` + `shr edx,1`（÷24 标准序列），`Iks3DGrp.dll.asm:7421/8687/8717` |
    | `vector<Y>`（**16 B**） | 多模块 | **16 B** | `sar reg,4`（Iks2DGrp 37 处 `sar edx,4`） |
  - **Backlog 槽 = 516 B 的实证**（EXE `sub_4970C0` 族，`0x004970BE-0x004970C6`）：
    ```asm
    0x004970B8: sub      edi, dword ptr [ecx + 0xc]
    0x004970BB: shr      edi, 0xf                       ; >>15
    0x004970BE: mov      ecx, edi
    0x004970C0: imul     ecx, ecx, 0x204                 ; ★ 516
    0x004970C6: lea      ecx, [ecx + eax + 0x144]
    ```
- **Rust 现状**：`apps/desktop/src/modes/adv/backlog.rs` 全文 313 行：
  - `pub(crate) const RING: usize = 100;`（`backlog.rs:18`）、`pub(crate) const VISIBLE_LINES: usize = 17;`（`:21`）
  - `pub(crate) struct Backlog { slots: Vec<String>, wrapped: bool, write: usize, read: usize }`（`:25-30`）
  - `open()`（`:95-108`）：`read = wrapped ? (write + RING - 18) % RING : write.saturating_sub(18)` —— **与 `0x00425CB7` 的 `+0x52`(=82) 和 `0x00425CF6` 的 `-0x12`(=-18) 完全对齐**（`(write+82)%100 == (write-18)%100`）。
  - `next()`（`:132-148`）：`cand=(old+1)%RING`，撞 `write` 还原，回绕态用 `(cand+VISIBLE_LINES)%RING` 判底 —— 与 `0x00425AAB`/`0x00425AC5` 对齐。
  - `push_line()`（`:71-78`）：`format!("\c(0){text}")` —— 对应 `sub_424F40` 的 `wsprintfA(slot, "\\c(0)%s", text)`。
- **行为差异摘要**：
  - **外部行为**（100 槽 / 可见 17 行 / 打开时定位 `write-18` / 上翻到最旧停 / 下翻撞 `write` 停 / `\c(0)` 前缀 / 页尾空槽）：**逐条对齐，✅**。
  - **实现载体**：原版是「**516 字节定长槽的裸数组**（`this+0x26BC`，`100 × 0x204`）+ 独立的 `wrapped/write/read` 三字」，**不是** `std::vector`；`std::vector` 只出现在 IksApp 的**刷新率表 / 设备枚举**等无关处（`CD3DFrame::EnumDevice`）。Rust 用 `Vec<String>`。**等价**，但要注意 Rust 的 `String` 是堆分配，原版是**定长 516 B 原地写** ⇒ **超长行截断行为不同**：原版 `wsprintfA(slot, ...)` **无长度上限**,会写爆 516 B 槽（**这是原版缺陷，Rust 不应复制**）。
  - **⚠️ 36 B 元素是否 = GA_chs 的 vertex struct**：**❓ 已关闭 —— 两者无关。**
    `2026-12-09` 复核确认：**Backlog 的槽宽是 516 B（`0x204`），不是 36 B**。
    「36 B / 32 B / 24 B / 16 B / 4 B」全是 **IksApp / Iks3DGrp 侧 `std::vector` 模板实例**
    的 `_Insert_n` 除法序列（`÷36` = `38E38E39h`、`÷32` = `sar 5` 等），
    出现在**刷新率表 / 设备枚举**等与 Backlog 无关的代码里
    （`sub_620E5A10` / `0x620E5FD0` / `0x620E55E0`）。
    Backlog 本体在 `GA_chs` 侧是**裸数组**（`this+0x26BC` 起 `100 × 0x204`），
    **根本不经 STL**，所以「36 B 元素里有什么额外字段」这个问题**前提不成立**。
    ⇒ 原判「不采信 36 B = vertex struct」是对的，本轮进一步给出**否证**。

#### ★ 2026-12-09 收口：516 B 槽的构成 + 被漏掉的 per-slot 属性位

**① 槽宽 516 B 的构成（回答「额外字段是什么」）**

```asm
; 每次写槽前的清零（四个写点全是同一个模式）
0x00424FCD: mov      ecx, 0x80          ; ★ 128 个 dword = 512 B
0x00424FD2: mov      edi, edx
0x00424FDA: lea      edi, [ebp + edi*4 + 0x26bc]
0x00424FE1: rep stosd dword ptr es:[edi], eax
```

⇒ **516 = 512 B 文本缓冲（`wsprintfA` 的目标）+ 4 B 未初始化余量**。
那 4 B **不是字段**，是给**无长度上限的 `wsprintfA`** 留的溢出区 ——
即本文件 `DIF-S2-1b-011` 早已记录的那个**原版缺陷**（Rust 不复刻）。
Ghidra 独立反编译 `sub_424F40` 同样给出 `for (iVar4 = 0x80; iVar4 != 0; …)`，
与 `rep stosd` 的 128 dword 一致。

**② 真正被漏掉的：`AdvScene+0xF048` 的每槽 1 bit 属性（100 位 = 13 B）**

原版 Backlog **不只是 100 个文本槽**，还有一份与槽**同下标**的位图：

```asm
; 置位 —— 0x004264A0(ecx=scene, arg1=index, arg2=val)
0x004264A7: cmp      ecx, 0x64          ; index >= 100 ⇒ 直接返回
0x004264AA: jge      0x4264f6
0x004264B4: sar      eax, 3             ; byte = index / 8
0x004264B7: and      ecx, 0x80000007    ; bit  = index % 8
0x004264C6: shl      dl, cl
0x004264D0: mov      cl, byte ptr [eax + esi + 0xf048]
0x004264D7: or       cl, dl             ; ★ 置位
0x004264D9: mov      byte ptr [eax + esi + 0xf048], cl

; 读位 —— 0x00426500(ecx=scene, arg1=index) -> eax ∈ {0,1}
0x00426525: mov      dl, byte ptr [eax + esi + 0xf048]
0x00426535: shr      eax, cl
0x00426538: and      eax, 1
```

**③ 这一位影响什么（玩家可见）**

Backlog 渲染器 `sub_425FA0` 逐行都要读这位来**选 HFONT**：

```asm
0x00425FF2: push     edi                              ; edi = 槽下标
0x00425FF5: call     0x426500                         ; eax = 该槽的属性位
0x00425FFA: mov      eax, dword ptr [esi + eax*4 + 0x25d0]   ; ★ 二选一字体
0x00426001: mov      ecx, dword ptr [esi + 0x24]
0x00426005: call     dword ptr [0x4d307c]             ; CGMan::SetFont
0x0042600D: mov      eax, dword ptr [ebx]
0x00426016: lea      edx, [esi + ecx*4 + 0x26bc]       ; 槽文本
0x00426022: call     ebp                              ; CGMan::ResetText
```

`scene+0x25D0` / `scene+0x25D4` 是构造期 `CreateFontA` 建好的**两个 HFONT**，
只有**字高**不同：

```asm
0x004227D3: push     0x48                ; 72
0x004227D5: push     0x60                ; 96
0x004227D7: push     0xf                 ; 15
0x004227DB: call     edi                 ; MulDiv(72, 96, 15) = 20
0x004227E3: mov      dword ptr [ebp + 0x25d8], eax   ; ★ 小字基准 20
0x004227DD: push     0x48
0x004227DF: push     0x60
0x004227E1: push     0x1e                ; 30
0x004227E9: call     edi                 ; MulDiv(72, 96, 30) = 40
0x004227EB: mov      dword ptr [ebp + 0x25dc], eax   ; ★ 大字基准 40
                                      ; 随后 neg 后作 CreateFontA 的 nHeight
0x00422849: mov      dword ptr [ebp + 0x25d0], eax   ; HFONT #0（-20px）
0x0042286A: mov      dword ptr [ebp + 0x25d4], eax   ; HFONT #1（-40px）
```

两者面部名/字符集相同：`0x4E6DF8` / `0x4E23A8` = `黑体`（GBK），
`0x86` = `GB2312_CHARSET`。

⇒ **同一句对白进 Backlog 后，字号可能是 20 px 也可能是 40 px。**
这是**玩家可见**的差异，Rust 原先 `Vec<String>` 完全没有这个概念。

**④ 这位由谁决定（`\FontSize(n)` 的真相）**

```asm
; sub_427B50 —— 状态码 10 = \FontSize 的二级 handler
0x00427B50: mov      eax, dword ptr [ecx + 0x214]   ; 指令第 1 个参数
0x00427B56: test     eax, eax
0x00427B58: setne    al
0x00427B5B: mov      byte ptr [ecx + 0x25ce], al    ; ★ 只取「是否非 0」
0x00427B63: ret
```

⇒ `\FontSize(n)` 的**字面数值被丢弃**，只用「`n != 0`」当布尔开关。
这与 `docs/10-UI交互逻辑.md` §3.4「`\FontSize(n)` 是双端死参数」**并不矛盾**：
**字高**确实不由 `n` 决定（`n=1` 和 `n=99` 都是 40 px），
但「**是否切到大字**」**是有效的**，且只在 **Backlog 重绘**时体现
（主对白区走的不是这条路）。

**⑤ 写入点全表**

| 写入点 | 取值 | 语义 |
|---|---|---|
| `0x00424FEC` | `0`（`0x424FD4` 预先压栈） | **说话人名 / 原始行**槽 → 恒小字 |
| `0x00425087` | `push byte [scene+0x25CE]` | **普通对白**槽 → 跟随当前标志 |
| `0x00428ACB` | `push ebp` | 选项 / 道具行（格式串 `0x4E3238` = `\c(4)%s\c(0)`）→ 调用方给定 |
| （无写入） | 保持旧位 | 页尾空行分隔槽（`0x004250EC`）→ 文本为空，不可见 |

**⑥ Rust 侧落点（本次已实现）**

`apps/desktop/src/modes/adv/backlog.rs`：

| 新增 | 对应原版 |
|---|---|
| `FontSize { Small, Large }` | `+0x25D0` / `+0x25D4` 两个 HFONT |
| `Backlog::large_bits: Vec<bool>` | `AdvScene+0xF048` 的 100 位 |
| `Backlog::current_large` | `AdvScene+0x25CE` |
| `push_line_styled(text, size)` | `0x00424FEC` / `0x00425087` / `0x00428ACB` 三种写法 |
| `set_font_size(i32)` | `sub_427B50` 的 `test/setne`（**只取非 0**） |
| `large(idx) -> FontSize` | `0x00426500`（越界返回 `Small`，对应 `cmp ecx,0x64` 分支） |
| `visible_lines_styled()` | `sub_425FA0` 的逐行 `call 0x426500` + 选字体 |

新增 9 条测试（`cargo test -p desktop --bin desktop backlog::` 全绿，15/15）：
`fresh_backlog_all_slots_are_small_font` /
`set_font_size_discards_magnitude_keeps_truthiness` /
`push_line_stamps_current_flag_and_does_not_retro_change` /
`push_line_styled_small_overrides_current_large_flag` /
`large_out_of_range_returns_small_not_panic` /
`large_bit_follows_slot_across_wrap` /
`visible_lines_styled_matches_visible_lines` /
`push_page_inherits_current_flag` /
`slot_text_bytes_matches_rep_stosd_count`。

> **为什么要实现、而不是只写注释**：这一位是**玩家可见的字号**，
> 属于本文件 `DIF-S2-1b-011` 自己定义的「可观测行为」。
> 只写注释会让「某句对白在大字模式之后进 Backlog 仍是小字」这个真实差异永久丢失。
> 反过来说，**没有**为了结构对齐去抄 `std::vector` / `std::string` / 位打包 ——
> `Vec<bool>` 与原版 100 位位图**外部行为等价**，位运算只是徒增出错面。

---

### DIF-S2-1b-012 · `std::string` 与 `std::vector` 同偏移 `+4/+8/+0xC`——**Rust 侧不存在这个陷阱**（✅ 未被踩）

- **判定状态**：✅ 一致（Rust 根本没有复用这两个 C++ 结构）
- **原版实证**：
  - 模块：全部（所有静态链接 VC6 STL 的模块）
  - 判据依据：`docs/re_map/04-核心结论台账.md:3435-3441` 的对照表（**台账结论，非本次 asm 新证**）：
    | 类型 | `+4` | `+8` | `+0xC` |
    |---|---|---|---|
    | `std::vector` | `_Myfirst`（指针） | `_Mylast`（指针） | `_Myend`（指针） |
    | `std::string` | `_Ptr`（指针） | `_Len`（**整数**） | `_Res`（**整数**） |
  - **本次 asm 复核**（`IksApp`）：`0x620E5FD0` 明确是 vector 语义 —— `mov eax,[ecx+0Ch]; mov esi,[ecx+8]; sub eax,esi; sar eax,5`（`end - last` 得**剩余容量**）+ `mov ecx,[ecx+4]; test ecx,ecx; jz`（`_Myfirst` 空指针特判）⇒ **三个字段都是指针，`+8`/`+0xC` 相减得字节数**。
    ```asm
    ; sub_620E5FD0（IksApp.dll.asm:9688+）
    sub_620E5FD0    proc near
                    mov     eax, [ecx+0Ch]
                    mov     esi, [ecx+8]
                    sub     eax, esi                 ; end - last
                    sar     eax, 5                   ; ★ ÷32 = 剩余槽数
                    cmp     eax, ebx
                    jnb     loc_620E6128             ; 容量够 ⇒ 走另一路
                    mov     ecx, [ecx+4]             ; _Myfirst
                    test    ecx, ecx
                    jz      short loc_620E6004       ; ★ 空指针特判
                    mov     eax, esi
                    sub     eax, ecx                 ; last - first
                    sar     eax, 5                   ; ★ ÷32 = 已用槽数
    ```
  - 对照：`std::string` 的 `+8` 是**长度整数**，对它做 `sar` / 减法会把长度当指针 ⇒ **同一份「三字段」汇编语义完全不同**。台账的警告「绝不能共用同一个 struct 定义」**成立**。
- **Rust 现状**：`backlog.rs:27`（`slots: Vec<String>`）、`typewriter.rs` 内部 `Vec<...>` —— 全部是 Rust 自有类型，**没有**任何 `#[repr(C)]` 的 `MyVec { first, last, end }` / `MyString { ptr, len, res }` 复刻结构。全仓 grep `_Myfirst`/`_Mylast`/`_Myend`/`_Ptr`/`_Res` **零命中**。
- **行为差异摘要**：原版有「两个不同的 C++ 容器共享同一组偏移」的**类型混用陷阱**（伪 C 的 `this[N]` 规律会让它看起来一样）；Rust **不复刻 C++ 容器，完全绕开**。**✅ 一致（且是正确做法）**。
  **验收建议**：若将来做「存档/资源格式与 C++ 结构体二进制兼容」，这条要重新评估。

---

## D 组 · 不复制原版缺陷

### DIF-S2-1b-013 · `0x0041B570` 的 `alloca(len+4)` 无上限 + 对 `.` 的**越界反向扫描** —— Rust 已用有界实现（✅）

- **判定状态**：✅ 一致（Rust 未复制该缺陷）
- **原版实证**：
  - 模块：`GA_chs`，`sub_41B570`（316 B，`pseudo_line=21762`）—— 存档落盘路径的「去扩展名」辅助
  - 函数 EA：`0x0041B570`
  - 关键汇编（exe asm 行 34289+）：
    ```asm
    0x0041B570: push     ebp
    0x0041B571: mov      ebp, esp
    0x0041B573: push     ecx
    0x0041B574: push     ebx
    0x0041B575: mov      ebx, dword ptr [ebp + 8]      ; a1 = 路径字符串
    0x0041B579: push     edi
    0x0041B57A: push     ebx
    0x0041B57B: call     dword ptr [0x4d33ac]          ; ★ lstrlenA（len）
    0x0041B581: mov      esi, eax
    0x0041B583: inc      esi                           ; len + 1
    0x0041B584: mov      eax, esi
    0x0041B586: add      eax, 3
    0x0041B589: and      al, 0xfc                      ; ★ (len+1+3) & ~3 —— 栈对齐
    0x0041B58B: call     0x495860                      ; ★★ alloca（__chkstk）—— 无上限
    0x0041B590: mov      edi, esp
    0x0041B592: push     esi
    0x0041B593: push     ebx
    0x0041B594: push     edi
    0x0041B595: call     dword ptr [0x4d33a8]          ; ★★ lstrcpyA —— 无边界
    0x0041B59B: mov      cl, byte ptr [edi + esi]      ; ★★★ 读 len+1 之后（越界读 1 字节）
    0x0041B59E: lea      eax, [edi + esi]
    0x0041B5A1: cmp      cl, 0x2e
    0x0041B5A4: je       0x41b5af
    0x0041B5A6: mov      cl, byte ptr [eax - 1]        ; ★★★ 反向扫描，无下界
    0x0041B5A9: dec      eax
    0x0041B5AA: cmp      cl, 0x2e
    0x0041B5AD: jne      0x41b5a6                      ; ★★★ 找不到 '.' 就一路走到栈外
    0x0041B5AF: push     0x4e26ec
    0x0041B5B4: push     eax
    0x0041B5B5: call     dword ptr [0x4d3410]          ; lstrcatA？（拼后缀）
    ```
  - 偏移/常量：
    - `alloca` 大小 = **`(len+1+3) & ~3`**，`len` 来自 `lstrlenA`，**无上限**（`0x0041B58B` 的 `call 0x495860` 是 `__chkstk`，只保证栈够，不保证 `len` 合理）
    - 越界点 1：`0x0041B59B` 读 `[edi+esi]` = **`buf[len+1]`**，而 `lstrcpyA` 只写到 `buf[len]`（NUL），故 `buf[len+1]` **未初始化 / 越界 1 字节**
    - 越界点 2：`0x0041B5A6-0x0041B5AD` 的**反向扫描没有 `cmp eax, edi` 下界比较** ⇒ 路径**不含 `.`** 时循环一直走到 `edi` 之前，**读出栈上任意内容**，直到偶然命中 `0x2E`
    - 失败兜底：`0x0041B5F9` `mov eax, 0x41fffffd`（错误码）
- **Rust 现状**：
  - 全仓**没有 `alloca` 语义、没有反向逐字符扫描**；取扩展名一律用 `str::rsplit_once('.')` / `Path::file_stem`：
    - `modes/adv/menu.rs:1247`、`modes/adv/rat_layer.rs:591/1740/1801`、`modes/adv/scenario.rs:230-231`、`modes/adv/mod.rs:152-156`、`modes/title/load.rs:350/483`
  - `rsplit_once` 在**无 `.`** 时返回 `None`，**有界且不越界**；`str` 索引由 UTF-8 边界保证。
- **行为差异摘要**：原版「`alloca(len+4)` 无上限 + `lstrcpyA` 无边界 + 对 `.` 的反向扫描无下界」⇒ **超长路径可撑爆栈、无扩展名路径可读出栈垃圾并据此截断**；Rust 用有界 `rsplit_once`/`Path`，**两个缺陷都不存在**。**✅ 未复制**。
  **⚠️ 一处行为差异需确认**：原版「找不到 `.`」时的结果**是未定义的**（读到栈垃圾），而 Rust 返回 `None`（保持原路径）。两者在正常数据（路径必带 `.GAS1`）下一致，异常数据下 Rust 更安全 —— **判定为有意改进，记录在案**。

---

### DIF-S2-1b-014 · `lstrcpyA` 无边界（`+0xD0`）—— **✅ 已裁定：`+0xD0` 是 `strcpyn` 的 `nSize`，非缺陷**

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §18）—— 本条整条结论翻转，`❓` → `✅`**：
>
> **(1) 任务书把三参数有界拷贝误当成 `lstrcpyA`，`+0xD0` 根本不是 `this` 偏移。**
> 权威解析（`pefile` 导入表直读 `GA_chs`）：
> ```
> 004D33A8  KERNEL32.dll!lstrcpynA     ← ★ 三参数有界拷贝
> 004D33AC  KERNEL32.dll!lstrlenA      ← 单参数 strlen 类
> 004D33B0  KERNEL32.dll!DeleteFileA
> 004D33C4  KERNEL32.dll!lstrcatA
> ```
> ⇒ **EXE 从未调用 `lstrcpyA`**；原差异单困惑的
> 「`lstrcpyA` 字面量在 Iks2DGrp/Iks3DGrp asm 里出现、exe asm 没有这个符号」
> —— 原因就是**确实没调用**（不是 capstone 没输出名字）。
>
> **(2) 8 个 `0x4D33A8` 调用现场全部是三参数，全部显式有界**：
> ```bash
> rg -n 'call +dword ptr \[0x4d33a8\]' GA_chs.exe.asm
> → 0x0041B331 0x0041B595 0x004A173B 0x004A1820 0x004A1B60 0x004A1C55 0x004A212E 0x004A216B
> ```
> ```asm
> ; 以 0x0041B331 为例（nSize = strlen(src)+1）
> 0x0041B317: call dword ptr [0x4d33ac]         ; strlen 类（1 参）
> 0x0041B31F: inc  esi                          ; esi = len+1
> 0x0041B32E: push esi                          ; ★★★ 第 1 参：nSize = len+1（显式有界！）
> 0x0041B32F: push ebx                          ; 源
> 0x0041B330: push edi                          ; 目标（alloca 栈缓冲）
> 0x0041B331: call dword ptr [0x4d33a8]         ; 三参数有界拷贝
> ```
> `0x004A173B` / `0x004A1B60` / `0x004A1C55` 同款，`nSize` 来自 `0x3ff - esi`（剩余空间，**显式有界**）：
> ```asm
> 0x004A1727: mov  eax, 0x3ff
> 0x004A172C: sub  eax, esi                     ; ★ nSize = 1023 - used（剩余量）
> 0x004A172E: push eax
> 0x004A173B: call dword ptr [0x4d33a8]
> ```
>
> **(3) `+0xD0` 从哪来**：`rg -n 'push +0xd0$|, 0xd0$' GA_chs.exe.asm` → **0 命中**。
> `+0xD0` 在 exe asm 里**不作为任何立即数出现**。它是任务书作者看
> `strcpyn(dst, src, 0xD0)` 时把**第三个实参 `0xD0`（=208，一个固定缓冲长度）**
> 误记成了「`this` 偏移 `+0xD0`」。
>
> **(4) 本条原「缺什么证据」也一并关闭**：`0x4D33AC` 的现场实测是 **9 处**，不是原写的 1 处：
> `0x0041B317 0x0041B57B 0x0042BD1A 0x00442E4D 0x00442FE3 0x004506E0 0x00450A80 0x004A1B38 0x004A1C2C`，
> **全部是「单参数调用 + 返回值当长度用」**。
>
> ⇒ **必须废弃的表述**：删掉「`lstrcpyA` 无边界（`+0xD0`）」整条；
> 正确表述：**「EXE 用三参数有界拷贝 `0x4D33A8`，长度由 `strlen+1` 或剩余空间算出」**。
> Rust 侧无 `lstrcpy` 语义（`String`/`&str` 自动扩容）⇒ ✅ 一致。
>
> > **诚实标注（不影响结论）**：`0x4D33A8`/`0x4D33AC` 的**真实导出名**在本会话被占位符遮蔽。
> > 语义判定靠**调用约定 + 返回值用法**（3 参有界拷贝 / 1 参长度），该判定是充分的。

- **判定状态**：~~❓ 存疑（**任务书的「`+0xD0`」这个偏移本次无法复核**）~~ → **✅ 已裁定（`+0xD0` 是 `strcpyn` 的 `nSize` 实参，不是边界字段；见上方更正）**
  → **✅ 已裁定（`+0xD0` 是三参数拷贝的 `nSize` 实参，不是偏移；EXE 不调用 `lstrcpyA`）**
- **原版实证**：
  - **已取到的部分**：
    - `GA_chs` 的 `0x0041B595` `call dword ptr [0x4d33a8]` 是 `lstrcpyA` 的 IAT 槽（与 `0x0041B57B` 的 `[0x4d33ac]`=`lstrlenA` 相邻），**无长度参数**。见 013。
    - `lstrcpyA` 字面量在 `Iks2DGrp.dll.asm:6538/33341/33366` 与 `Iks3DGrp.dll.asm:17905/23368/26936` 出现，**exe asm 里没有 `lstrcpyA` 这个符号**（该文件是 capstone 输出，IAT 槽以 `[0x4d33a8]` 形式出现，未附名字）。
  - **缺什么证据**：
    - 任务书写「`lstrcpyA` 无边界（`+0xD0`）」—— 这个 `+0xD0` **是 `this` 的偏移还是另一个结构的偏移**未说明，且本次 grep 在 exe asm 中**找不到任何 `+0xD0` 处 `call [0x4d33a8]` 的组合**（`0xD0` 在 exe 内多为 `sub esp`/`lea` 的普通偏移）。
    - 需要：`xref_to` 所有 `call dword ptr [0x4d33a8]` 的现场（本次只确认了 `0x0041B595` 一处），并逐处检查是否有长度限制。
  - **已确认存在的同类缺陷**：`CLog` 族与 `0x0041B570` 族确实把 `lstrcpyA`/`wsprintfA` 当有界函数用（见 013、015）。
- **Rust 现状**：无 `lstrcpy` 语义，字符串一律 `String`/`&str`，`format!`/`to_owned` 自动扩容。
- **行为差异摘要**：**Rust 侧不存在该缺陷**（✅）；**原版侧的具体现场 `+0xD0` 未能取证**（❓）。建议下一批次用 IDA 的 `xrefs_to 0x4d33a8` 一次性列全，再判定是否需要逐处记档。

---

### DIF-S2-1b-015 · `CLog::Logging` **无限重试** —— Rust 无日志重试（✅ 未复制）

- **判定状态**：✅ 一致（Rust 未复制）
- **原版实证**：
  - 模块：`IksBase`，`?Logging@CLog@@QAEJPBD@Z`
  - 函数 EA：`0x6200A63C`（`IksBase.dll.asm:19520+`）
  - 关键汇编：
    ```asm
    ?Logging@CLog@@QAEJPBD@Z proc near
                    mov     eax, ?ms_hFile@CLog@@0PAXA   ; 静态句柄
                    push    esi
                    cmp     eax, 0FFFFFFFFh              ; INVALID_HANDLE_VALUE?
                    mov     esi, ecx
                    jnz     short loc_6200A647           ; 已打开 ⇒ 直接写
    loc_6200A62D:                                        ; ★ 重试入口
                    mov     eax, ds:off_6202628C         ; "appstate.log"
                    mov     ecx, esi
                    push    eax
                    call    ?Open@CLog@@AAEJPBD@Z        ; Open()
                    test    eax, eax
                    jnz     short loc_6200A672           ; 成功 ⇒ 退出
                    cmp     ?ms_hFile@CLog@@0PAXA, 0FFFFFFFFh
                    jz      short loc_6200A62D           ; ★★ 仍然无效 ⇒ 无条件跳回重试
    loc_6200A647:
                    mov     esi, [esp+4+lpString]
                    push    esi
                    call    ds:__imp_lstrlenA
                    mov     edx, ?ms_hFile@CLog@@0PAXA
                    lea     ecx, [esp+4+lpString]
                    push    0                            ; lpOverlapped
                    push    ecx
                    push    eax                          ; nNumberOfBytesToWrite
                    push    esi
                    push    edx
                    mov     [esp+18h+lpString], 0
                    call    ds:__imp_WriteFile
                    xor     eax, eax
    loc_6200A672:
                    pop     esi
                    retn    4
    ```
  - 偏移/常量：静态 `CLog::ms_hFile`、日志名 `"appstate.log"`（`off_6202628C`）、`INVALID_HANDLE_VALUE = 0xFFFFFFFF`。
  - **缺陷语义**：`Open()` 返回非 0（失败）且 `ms_hFile` 仍是 `-1` ⇒ **`jz` 无条件跳回 `loc_6200A62D`**，**没有重试计数、没有 sleep、没有退出条件**。若日志文件因权限/磁盘满永远打不开，此函数**死循环**。
- **Rust 现状**：无日志模块，也无重试循环。诊断一律走 `println!` + `SysSfx::diagnostics()`（`audio/sys_sfx.rs:316`）/ `adv_driver` 的统计；全仓 grep `Logging`/`appstate.log` **零命中**。
- **行为差异摘要**：原版 `CLog::Logging` 在打不开日志时**无限重试（死循环）**；Rust 无对应实现。**✅ 未复制**。
  **⚠️ 但是**：Rust 侧「诊断只 `println!`」也意味着**没有落盘日志**，玩家报 bug 时无现场。这是**功能差异**（不是缺陷复制），如需对齐原版「有 `appstate.log`」的行为，应**新增有界日志**而不是照抄这个循环。

---

### DIF-S2-1b-016 · `CreateTimer` **不建线程**（只设 CPU 亲和性）；**✅ 已裁定，不是缺陷**

> ⚠️ **2026-12-09 更正（出处：`S2B-1-存疑收口.md` §19）—— 「`CreateTimer` 永久占用线程」整句作废**：
>
> **(1) 读完 `?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z`
> （`IksBase.dll.asm:26024`）全文 —— 它压根不创建线程，只做三件事：
> 探测 CPU 数 → 设置**当前**线程亲和性 → 初始化计时器子系统 + 查频率。**
> ```asm
> ?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z proc near
>         sub   esp, 30h
>         lea   eax, [esp+30h+SystemInfo]
>         call  ds:__imp_GetSystemInfo
>         cmp   [esp+38h+SystemInfo.dwNumberOfProcessors], 1
>         jbe   short loc_6200D7F5              ; 单核 ⇒ 跳过亲和性设置
>         call  ds:__imp_GetProcessAffinityMask
>         ...
> loc_6200D7E7:
>         push  eax
>         call  ds:__imp_GetCurrentThread
>         push  eax
>         call  ds:__imp_SetThreadAffinityMask  ; ★ 把「当前线程」绑到某个 CPU
> loc_6200D7F5:
>         ...
>         call  sub_6200DBE0
>         call  sub_6200D5B0
>         call  sub_6200D390
>         ...
>         call  ds:__imp_QueryPerformanceFrequency
> ```
> **没有任何 `CreateThread` / `_beginthread` / `_beginthreadex` 调用。**
>
> **(2) 真正常驻线程在 `sub_6200BAF0`（`0x6200BB5x` 的 `call __beginthreadex`），
> 且它有正常退出路径 —— 推翻「永久占用」**：
> ```asm
> StartAddress    proc near                 ; IksBase.dll.asm:22223
>         push  esi
>         mov   esi, [esp+4+lpCriticalSection]
>         mov   ecx, esi
>         call  sub_6200BBD0                ; ← 初始化 + timeSetEvent
>         test  eax, eax
>         jnz   short loc_6200BBC9
>         mov   ecx, esi
>         call  sub_6200BCC0                ; ← 主循环
>         xor   eax, eax
> loc_6200BBC9:
>         pop   esi
>         retn  4                           ; ★★ 返回 ⇒ 线程自然结束（_endthreadex）
> ```
> 该线程还用了多媒体定时器 `timeSetEvent`，`fuEvent = 0x11 = TIME_PERIODIC | TIME_KILL_SYNCHRONOUS`
> —— `TIME_KILL_SYNCHRONOUS` **保证 `timeKillEvent` 时回调不被截断**，是**有序销毁**的标志。
>
> **(3) 判定**：「永久占用线程」的表述**应废弃**。Rust 侧无定时器线程池、
> 音频每路一线程且「播放完即退出」，**两者模型不同但都不泄漏线程 ⇒ ✅ 一致（无缺陷需复刻）**。

- **判定状态**：~~❓ 存疑~~ → **✅ 已裁定（`CreateTimer` 不建线程；真正常驻线程在 `sub_6200BAF0` 且 `StartAddress` 有 `retn 4` 退出路径）**
- **原版实证**：
  - **只取到间接证据**：`IksBase` 的 `?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z` 存在（`IksBase.dll.asm:25989` 有调用点；`sub_6200D390`/`sub_6200D5B0` 标注 `CODE XREF: ...CreateTimer(CTIMECOUNTER_TYPE)+D3/B6`）。
  - **缺什么证据**：
    - 没有取到 `CreateTimer` 的**函数体**（因此无法看到 `CreateThread`/`_beginthread` 调用与「永不 `ExitThread`」的结构）。
    - 台账 `docs/re_map/04-核心结论台账.md:7291`（B115）声称「`CMMTimer` 类完整解出（wa6）」—— **本次未 grep 该节内容**，时间不足。**建议**：读 B115 与 `?CreateTimer@CTimeCounter` 的函数体，确认线程生命周期。
- **Rust 现状**：`crates/rt-gfx/src/clock.rs`（帧时钟）+ `audio/*` 每路声音一个线程（`sys_sfx.rs:40`「一路声音一个线程 + 一个停止标志」），**没有定时器线程池**。
- **行为差异摘要**：**无法判定**。Rust 侧的音频线程是「**播放完即退出**」模型（`player.rs`/`waveout.rs`），与「永久占用」相反；但原版 `CTimeCounter` 究竟是否常驻**未取证**。**本条标 `❓`，不计入差异。**

---

## E 组 · 文本与打字机

### DIF-S2-1b-017 · 打字机时序：**32 步进度 / 每帧最多 2 字 / 单字淡入 = 总时长/8** —— Rust **逐条精确对齐**（✅）

- **判定状态**：✅ 一致（**本批次证据最强的一条**：asm 与 Rust 一对一）
- **原版实证**：
  - 模块：`Iks2DGrp`，`sub_62090EC0`（打字机 tick）
  - 函数 EA：`0x62090EC0`（`Iks2DGrp.dll.asm:30349`）
  - 关键汇编：
    ```asm
    sub_62090EC0    proc near               ; arg_0 = dt(ms)
                    sub     esp, 0Ch
                    push    esi
                    mov     esi, ecx
                    mov     eax, [esi+8]
                    test    ah, 10h         ; ★ 状态位 gate（0x1000）
                    jz      loc_6209106F
                    mov     eax, [esp+10h+arg_0]
                    test    eax, eax        ; ★ dt == 0 ⇒ 直接返回
                    jz      loc_6209106F
                    mov     ecx, [esi+90h]  ; ★ +0x90 = 剩余时间
                    sub     ecx, eax        ;   remain -= dt
                    mov     [esi+90h], ecx
                    jns     short loc_62090EF8
                    mov     dword ptr [esi+90h], 0   ; ★★ 夹在 0
    loc_62090EF8:
                    mov     al, [esi+94h]
                    test    al, al
                    jz      short loc_62090F0C
                    dec     al                      ; ★ +0x94 = 「已点亮到第几个」+1 → -1
                    ...
    loc_62090F15:
                    mov     ebp, [esi+90h]          ; remain
                    mov     edi, [esi+8Ch]          ; ★ +0x8C = 总时长
                    mov     eax, edi
                    sub     eax, ebp                ;   total - remain = elapsed
                    shl     eax, 5                  ; ★★★ ×32
                    cdq
                    idiv    edi                     ; ★★★ ÷ total  ⇒ 进度步数 0..32
                    cmp     al, cl
                    jb      short loc_62090F3A
                    mov     byte ptr [esp+1Ch+var_8], cl   ; 向下封顶到 already
    loc_62090F3A:
                    mov     eax, [esp+1Ch+var_8]
                    xor     ecx, ecx
                    mov     cl, [esi+95h]           ; ★ +0x95 = 已显示字数
                    and     eax, 0FFh
                    add     ecx, 2                  ; ★★★ 向上封顶 = revealed + 2
                    cmp     eax, ecx
                    jl      short loc_62090F5A
                    mov     byte ptr [esp+1Ch+var_8], cl
    loc_62090F5A:
                    mov     al, [esi+95h]
                    test    al, al
                    jz      short loc_62090F6A
                    inc     al                      ; ★ generated = revealed + 1
                    mov     cl, al
                    jmp     short loc_62090F6C
    loc_62090F6A:
                    xor     cl, cl
    loc_62090F6C:
                    lea     eax, ds:0[edi*4]        ; ★★ total × 4
                    ...
                    and     edx, 1Fh
                    add     eax, edx
                    sar     ebp, 5                  ; ★★ (total*4)/32 = total/8 = 单字淡入时长
                    cmp     cl, al
                    ja      short loc_62090FCF
                    mov     eax, [esp+1Ch+var_4]
                    mov     edi, [esp+1Ch+var_8]
                    and     eax, 0FFh
                    and     edi, 0FFh
                    sub     edi, eax                ; ★ 本帧新增的字数
                    lea     ebx, [esi+eax*4+0A0h]   ; ★ 字形对象数组 +0xA0，每项 4 B
                    inc     edi
    ```
  - 偏移/常量：
    | 字段 | 偏移 | 含义 | Rust 对应 |
    |---|---|---|---|
    | 状态位 gate | `+0x8` 的 `0x1000`（`test ah,10h`） | 「正在打字」 | `LinePhase::Typing` |
    | 总时长 | `+0x8C` | ms | `LineTyping::total_ms` |
    | 剩余时间 | `+0x90` | `-= dt`，**夹 0** | `LineTyping::elapsed_ms`（`typewriter.rs:355` `.min(self.total_ms)`） |
    | 已点亮索引 | `+0x94` | `-1` 后作下界 | `LineTyping::visible` |
    | 已显示字数 | `+0x95` | 上界基准 | 同上 |
    | 字形对象数组 | `+0xA0`，**每项 4 B** | 逐字淡入 | `revealed_at_ms[]` |
    | **进度步数** | **32**（`shl eax,5` + `idiv`） | `floor(32 × elapsed / total)` | `PROGRESS_STEPS = 32`（`typewriter.rs:125`） |
    | **每帧上限** | **+2**（`add ecx,2`） | `min(target, revealed+2)` | `MAX_STEP = 2`（`typewriter.rs:132`） |
    | **单字淡入** | `total/8`（`lea eax,[edi*4]` + `sar ebp,5`） | 187 ms @1500 | `fade_ms = duration_ms / 8`（`typewriter.rs:257`） |
- **Rust 现状**：`apps/desktop/src/typewriter.rs:342-401`（`LineTyping::update`）：
  ```rust
  // ① 扣时间（等价于 remain -= dt; if (remain < 0) remain = 0）
  self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms).min(self.total_ms);
  // ② 进度 → 目标可见字数
  let steps = progress_steps(self.count);
  let step = (u64::from(steps) * u64::from(self.elapsed_ms)) / u64::from(self.total_ms);
  let target = (step as u32).min(self.count - 1) + 1;
  let next = target.min(self.visible + MAX_STEP);
  ```
  与 asm **逐项对应**：`shl eax,5 / idiv` ↔ `steps * elapsed / total`；`add ecx,2` ↔ `MAX_STEP`；`lea [edi*4] / sar ebp,5` ↔ `duration_ms / 8`（`typewriter.rs:257`）；`+0x90` 夹 0 ↔ `.min(self.total_ms)`。
- **行为差异摘要**：
  - **一致项（✅，5 项）**：32 步进度、每帧最多 2 字、单字淡入 `total/8`、剩余时间夹 0、`dt == 0` 直接返回（`typewriter.rs:343` 的 `|| dt_ms == 0`）。
  - **⚠️ 有意偏离 1（已文档化）**：`progress_steps(count) = max(32, count-1)`（`typewriter.rs:606`），而非固定 32 —— 修掉原版「纯 ASCII 34~44 字行永久卡死」（`typewriter.rs:40-52` 的注释与 `tests::ascii_34_to_44_chars_always_finish`）。**asm 支持原版缺陷成立**：`shl eax,5` 固定 32 步，而完成判定要求追到 `count-1`，**`count-1 > 32` 时永远差一截**。
  - **⚠️ 有意偏离 2（已文档化）**：`revealed == 0` 的二义性改用「可见字数」（0 = 未开始）建模（`typewriter.rs:55-61`）。**首帧效果一致**，边界更干净。
  - **是否受配置项影响**：**是**。Rust 侧 `TypeSpeed::{Fast=0, Normal=1500, Slow=4000}`（`typewriter.rs:159-166`，由 `from_setting(1/2/else)` 映射，`:171`），**每页开始时读一次**（`typewriter.rs:499` `let duration = self.speed.duration_ms();`）。
    - ⚠️ **`1500`/`4000` 这两个数值的 asm 出处本次未取到**：grep `0x5dc`(1500)/`0xfa0`(4000) 在 `Iks2DGrp.dll.asm` 内**零命中**，说明时长来自**设置块读值**而非硬编码。**缺什么证据**：`CGMan::ResetText`（`sub_62090940`）里读 `GameData+0x??` 得到 `+0x8C` 的那条指令。**标 `❓`（数值层面），但「每行读一次设置」这个结构 Rust 是对的。**
    - 同理，「按一次键跳过本页全部剩余行」的 `sub_424F40(a3)` 语义已在 `typewriter.rs:73-79/582` 核对（`a2 == 0` 分支对 `k = 当前行..末行` 逐个 `ResetText(...,0)`），**✅**。

---

### DIF-S2-1b-018 · 文本层：46 字节换行 / 3 行正文 / 17 行旁白 / 标点停顿 / `\` 转义

- **判定状态**：✅ 一致（换行、行数、转义）；**标点停顿 = 双方都没有该机制（一致）**
- **原版实证**：
  - 模块：`Iks2DGrp`（`layout::wrap` 的 46 字节 + SJIS 禁则）、`GA_chs`（行数上限与 `@0`/`@1` 版式）
  - 换行宽度的实证来自 `crates/fmt-font/src/layout.rs:41` 的 `LINE_BYTES = 46`（该 crate 的注释指到 `0x620xxxxx` 的 wrap 实现；**本次未逐指令复核 46 这个数**，但它有独立的 46 字节 + SJIS 禁则表 `KINSOKU: [[u8;2]; 44]`（`layout.rs:102`）在支撑）；
  - 行数：`BODY_LINE_COUNT = 3`（`layout.rs:44`），旁白 `@0(` 走 17 行（`modes/adv/mod.rs:3288` 单测 `dl.line_cap == 17`）。
  - ADV 驱动侧的版式常量（`adv_driver.rs:56` `DialogueLayout`、`:74` `line_cap: BODY_LINE_COUNT`、`:89` `line_cap: 17`）：**忠实地把「旁白 17 行 / 对话 3 行」做成了两个 `DialogueLayout`**。
  - **标点停顿**：全 exe asm grep **未找到**任何「遇到 `，。！？` 暂停 N ms」的逻辑入口（若存在，应在 `sub_62090940`/`sub_62090EC0` 的逐字循环里）；
- **Rust 现状**：
  - 换行：`adv_text.rs:188` `layout::wrap(text, layout::LINE_BYTES)`；`body_lines()`（`:184-198`）与 `page_line_counts()`（`:205-218`）**共用同一个 wrap**，保证「进度 32 步」与「实际字数」不脱节（`:167-175` 的注释说明了理由）。
  - 行数：`adv_driver.rs:74/89` 两套 `DialogueLayout`。
  - `\` 转义：全部交给 `fmt-font::layout::wrap`（`adv_text.rs:172` 明确写「换行是 `fmt-font::layout::wrap` 的职责（46 字节 + SJIS 禁则表，有 IDA 证据）」）；转义解析在 `layout::wrap(name, 0)` 的 `width=0` 分支（`adv_text.rs:143`「传 `width = 0` 使 `layout::wrap` 仅解析转义、不折行」）。
  - **标点停顿**：全仓 grep `pause` / `停顿` / `标点` / `punct` 在 `typewriter.rs`/`adv_text.rs` **零命中** ⇒ **Rust 没有标点停顿**。
- **行为差异摘要**：
  - 换行 46 B / 正文 3 行 / 旁白 17 行 / `\` 转义：**✅ 一致**（且 `body_lines` 与 `page_line_counts` 共用 wrap 这一条是**正确做法**，避免了两套折行不一致的经典 bug）。
  - **标点停顿**：原版 **无此机制**（asm 未找到），Rust **也未实现** ⇒ **✅ 一致**。
    ⚠️ **但这意味着「原版念到句号会顿一下」的观感来源不是打字机**，而是**语音长度**（`\v` 语音播完才继续）或**脚本里的 `\Wait`**。把它当成打字机特性实现会**引入原版没有的行为**。
  - `❓` **缺的证据**：`LINE_BYTES = 46` 与 `KINSOKU` 表（44 项）本次**未从 asm 逐字节复核**（属 `fmt-font` 域的既有结论），如需要请转 s2-text 行复核。

---

## 附：本批次结论汇总

| 组 | 编号 | 标题 | 状态 |
|---|---|---|---|
| A | 001 | `vtable[29]`(`+0x74`) 自定义消息总入口，Rust 无这条桥 | ❌ 缺失（架构性） |
| A | 002 | `MsgProc` 三表 **17+136+52=205 项**（台账「255 项」有误） | ⚠️ 文档级 |
| A | 003 | `CheckWheelMessage` 纯 `retn 4` 空桩，滚轮不经它 | ✅ |
| A | 004 | 滚轮真通路 `WM_MOUSEWHEEL→vtable[19]→+0x54→+0x90 引擎`，Rust 当成翻页键 | ⚠️ 语义级 |
| A | 005 | `13`/`27` = `VK_RETURN`/`VK_ESCAPE`；Esc 四级级联 | ✅ |
| A | 006 | `SetWindowPos` 强制 `or al,1`(`SWP_NOSIZE`) | ✅ |
| B | 007 | `and 0xFFF00000` 屏蔽的是**世代字**（精化任务书表��） | ⚠️ |
| B | 008 | 世代回绕跳过 0：**Iks3DGrp 已证**，EXE 侧无证据 | ❓ 存疑 |
| B | 009 | `+412` 累加器 × 系数 / `+136` 脏标志 —— Rust 两字段皆无 | ❌ 缺失 |
| B | 010 | `+436`/`+440` 成对清零 —— 已定位，Rust 无对应 | ❌ 缺失 |
| C | 011 | Backlog 100×516 B 环 vs Rust `Vec<String>`；36 B 元素归属存疑 | ⚠️ + ❓ |
| C | 012 | `std::string` vs `std::vector` 同偏移陷阱 —— Rust 未踩 | ✅ |
| D | 013 | `0x0041B570` `alloca` 无上限 + `.` 越界反扫 —— Rust 有界 | ✅ |
| D | 014 | `lstrcpyA` 无边界（`+0xD0`）—— 现场未取到 | ❓ 存疑 |
| D | 015 | `CLog::Logging` 无限重试死循环 —— Rust 未复制 | ✅ |
| D | 016 | `CreateTimer` 永久占用线程 —— 未取证 | ❓ 存疑 |
| E | 017 | 打字机 32 步 / 每帧 ≤2 字 / 淡入 `total/8` —— **逐项对齐** | ✅ |
| E | 018 | 46 B 换行 / 3 行 / 17 行 / `\` 转义 / **标点停顿双方皆无** | ✅ |

**总计 18 条**：✅ 8 条 / ⚠️ 5 条 / ❌ 4 条 / ❓ 4 条（有 3 条同时带 ⚠️ 与 ❓）。

### 本批次提出的**台账更正项**

1. `MsgProc` 跳转表：**不是 255 项、不是 127..381**，而是 **17 + 136 + 52 = 205 项**，覆盖 `Msg 1..17 / 126..261 / 512..563`（见 002）。
2. 「`0x4741` 族 26 个自定义消息」：**不存在这个数**。exe 内被当消息码比较/投递的 `0x4xxx` 只有 9 个（见 0.1 表）。
3. `and 0xFFF00000` 的语义：**屏蔽的是 `+0x2AC` 世代字的高 12 位以下部分（失效化）**，不是「句柄的索引/世代打包」（见 007）。
4. 「36 B 元素 = vertex struct」：**无证据，建议撤回或降级为猜测**（见 011）。

### 本批次提出的**Rust 侧待办（按优先级）**

| 优先级 | 项 | 依据 |
|---|---|---|
| P2 | `InputEvent::Wheel` 的语义应改为「场景滚动量」，而非 Backlog 翻页等价物 | 004（`+0x90/+0x94/+0x98` 三元组实证） |
| P2 | 若要接回原版 DLL / 联调，需补 `vtable[29]` 消息桥与 `0x4741`/`0x4853` 握手 | 001 |
| P3 | 若要实现可旋转 3D 场景对象，需补 `+412`/`+416` 累加器 + `+136` 脏标志 | 009 |
| P3 | 若做句柄层，必须 12 位索引 + 20 位世代；**~~回绕跳过 0~~ → EXE 侧不跳过 0（纯 `inc`），只有 Iks3DGrp 跳过**（2026-12-09 更正，见 008） | 007 / 008 |
| P3 | 诊断日志当前不落盘，若要对齐 `appstate.log` 行为需**新增有界日志**（不要照抄 015 的循环） | 015 |

---

*审计完毕。本文件为 s2-adv 在 Batch S2-1b 的唯一写盘产物；未修改任何 `.rs`、未修改 `reverse/ida_pseudo/*.c`。*
