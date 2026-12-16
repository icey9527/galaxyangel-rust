# 120 — 读档恢复 Backlog：`var1+9496` 的 100 槽历史环 → `AdvScene::backlog`

> 轮次：`fix-history-restore`（基线 `812a614`，接 `docs/114` / `docs/116`）。
> 证据：`reverse/ida_pseudo/GA_chs_window.c`（下称「伪 C」）、`tools/disasm.py`
> 对 `GA_chs.exe` 的反汇编、真实存档 `D:\ga\save\*.sav` / `D:\ga\save1\*.sav`
> （只读）。探针脚本在 `_tmp/fix-history-restore/`（`probe_hist*.py`、
> `probe_tail.py`、`hex_hist.py`）。
>
> 解决的问题：`docs/116` §7.1「`var1` 的 history/backlog 区（`+9496`，`0xC9AC`）
> 仍未消费：读档后回看仍为空」。

## 1. 一句话结论

`var1+9496` 起 **0xC9AC = 51628 B** 就是原版 `AdvScene+9900` 那块 **100 槽
Backlog 环形缓冲**的整块拷贝（不是「文本数组」）。布局是：

```text
+0x0000  u8          wrapped      this+0x26AC (= +9900)
+0x0001  u8[3]       未用（真实档 0）
+0x0004  u32         write        this+0x26B0 (= +9904)  下一条要写的槽号 0..100
+0x0008  u32         read         this+0x26B4 (= +9908)  存盘时 Backlog 阅读游标
+0x000C  u32         未识别（真实档 0）
+0x0010  [516; 100]  槽 i：+0 [u8;512] 正文（GBK、NUL 截止，已被原版格式化成
                    `\c(0)…` / `\c(4)…\c(0)`）+ +512 [u8;4] 溢出余量（不清零）
+0xC99C  u8[13]      100 位「大字体」属性（`this+0xF048` = 61512，`sub_4264A0` /
                    `sub_426500`，LSB 在前）；**与槽 99 的 +512..+516 余量重叠**，
                    并再向后 9 B（到 +0xC9A9）
+0xC9A9  u8[3]       未用（真实档是未初始化垃圾：ga01=`ad 41 00`，其余=`5b 41 00`）
```

16 + 516×100 = **51616 = 0xC9A0**；51600 B 槽数组之后只剩 12 B，而字体位数组
需要 13 B ⇒ 原版布局里字体位的前 4 B 正好压在第 99 槽的 4 B 溢出余量上（下面
§2.4 的机器码/数据双证）。真实 6 份大档的 13 B 字体位全 0（所以 6 份档都是
「小字」重建；但实现按 bit 读，不是写死 0）。

槽正文就是原版 Backlog 的**行**（原样，不用再拼名字/`\c(0)`）：

* 普通对白行 / 旁白行：`\c(0)……`（`sub_424F40` 的 `0x424FFA`/`0x42505A` 起，
  `wsprintf("%s%s")` 的格式串 `0x4E3228` = `"\c(0)%s"`）；
* 说话人名 / 选项行：`\c(4)……\c(0)`（`sub_4289B0` 的 `0x428B0A` 起，格式串
  `0x4E3238` = `"\c(4)%s\c(0)"`）；真实档样本：ga01 槽 23
  `\c(4)没那个必要\c(0)`、ga11 槽 37、ga02 槽 29、ga07 槽 87；
* 页尾空槽：空串，或只剩 `\c(0)` + 空格的「全空白」行（如 ga01 槽 9
  `\c(0) `）—— 原版 `rewind::blank_rows` 的同一判据把它们都算空槽；
  空槽是分页记号，**占 17 行窗口的一行**。

**逻辑顺序**（与 `Backlog` 一致）：`wrapped == false` 时 `0..write`；
`wrapped == true` 时从 `write` 起绕一圈（`write, write+1, …, 99, 0, …, write-1`）。

## 2. 原版取证

### 2.1 两个方向都是整块 `rep movsd`（0xC9AC）

| 方向 | 伪 C（`GA_chs_window.c`） | 机器码（`tools/disasm.py GA_chs.exe`） |
|---|---|---|
| 读档：`var1` → `AdvScene+9900` | `sub_42A670` L32540 `qmemcpy(this+9900, v8+9496, 0xC9AC)` | `0x42AA26 mov ecx,0x326b`（12907 dword = 0xC9AC）`0x42AA2B lea esi,[ebx+0x2518]`（var1+9496）`0x42AA31 lea edi,[ebp+0x26ac]`（this+9900）`0x42AA37 rep movsd` |
| 存盘：`AdvScene+9900` → `var1` | `sub_42ABD0` L32723 `qmemcpy(v3+2374, this+9900, 0xC9AC)`（2374×4 = 9496） | `0x42AEAD mov ecx,0x326b` `0x42AEB2 lea esi,[ebp+0x26ac]` `0x42AEB8 lea edi,[eax+0x2518]` `0x42AEC2 rep movsd` |
| 构造清空 | `sub_422250` L26590 `memset(this+9900, 0, 0xC9AC)`；L26591 `*(this+61528)=0` | — |
| 另一个去向 | `sub_422560` L26670：读档时 `AdvScene+9900 ← GameData+748` 同长拷贝；`sub_424F40` L28634（state 3→4 推完这一页之后）：`GameData+748 ← AdvScene+9900` | （与 `docs/112` 的 51628 B 记录块同一个结构） |

### 2.2 三个游标 / 标志（`this+9900/9904/9908`）

* `+9900`（history+0）：`wrapped` 字节。写满 100 时置 1：
  `sub_424F40` `0x42501E cmp eax,0x64` → `0x425023 mov [ebp+0x26b0],0`（write=0）
  → `0x42502D mov byte ptr [ebp+0x26ac],1`；正文循环同样是 `0x4250B9/0x4250BE/0x4250C8`；
  `sub_4289B0` L31043-31046 的选项行也如此。
* `+9904`（history+4）：`write` —— 下一条写入槽号，也是「已写条数」（回绕后模 100）。
* `+9908`（history+8）：`read` —— Backlog 阅读游标。`sub_425BA0`（开 Backlog）
  L29050 一带的判空是 `wrapped || write || strlen(slot0)`；随后算初读游标：
  `write >= 17 → read = write - 18`；否则 `wrapped ? read = write + 82 : read = 0`
  （L29100 前后，`sub_425A70` / `sub_425970` 再按 `%100` 翻）。
  所以**存档里的 read 不决定打开时看到什么**（原版 `sub_42A670` 只是随整块拷回，
  开卷时重算）；本轮仍原样恢复进来，但只有当 `self.read` 不经过 `open()` 时才可见。
* `+990C`（history+12）：6 份真实档全 0，代码里没见到读写；不消费。

### 2.3 槽 / 文本缓冲（`this+9916` 起，步进 516）

伪 C `sub_424F40` L28591-28634（名字槽 / 正文行 / 空槽）：

```c
memset((void *)(this + 516 * count + 9916), 0, 0x200u);   // 清 512 B
sub_4264A0(this, count, 0);                                // 名字槽：大字位=0
v5 = count; count = v5 + 1;
wsprintfA((LPSTR)(this + 516 * v5 + 9916), "\\c(0)%s", name);
if (count >= 100) { count = 0; wrapped = 1; }
... 正文循环（大字位 = *(u8*)(this+9678)）...
v9 = 129 * count++;                                        // 空槽：步进 129 dword
memset((void *)(this + 4 * v9 + 9916), 0, 0x200u);
count >= 100 → count = 0; wrapped = 1;
```

对应机器码（`sub_424F40`）：

| 槽地址 / 步进 | 地址 |
|---|---|
| `mov edx,[ebp+0x26b0]`（write） | `0x424FC7`（名字）/ `0x42505A`（正文） |
| `shl edi,7; add edi,edx; lea edi,[ebp+edi*4+0x26bc]` = `9916 + 516*write` | `0x424FD5..0x424FDA` / `0x425069..0x42506E` |
| 清 512 B：`mov ecx,0x80; rep stosd` | `0x424FCD/0x424FE1`、`0x425060/0x425075`、`0x42510A/0x42510F`（空槽） |
| `call 0x4264a0`（设字体位） | `0x424FEC`（名字，push eax=0）/ `0x425087`（正文，push al=[ebp+0x25ce]） |
| `wsprintf` 调用 | `0x425013`（名字，`ebx` = `wsprintfA`）/ `0x4250AE`（正文） |
| `write++` | `0x425005` / `0x4250A0` |
| 正文行起步 `add esi,0x204`（= 下一条页记录 516 B） | `0x4250DA` |

`sub_4289B0` L31039-31049（选项行）：`wsprintfA(this + 4*129*count + 9916,
"\\c(4)%s\\c(0)", …)`，`sub_4264A0(count, 0)`，然后空槽 `129*count++`。
→ **槽 = 512 B 文本（+ 4 B 余量）= 516 B**；文本在槽起点，不是 +4。

### 2.4 100 位「大字体」位图（`this+61512` = history+51612，13 B）

```asm
; sub_4264A0(this=ecx, index, flag)  —— 置/清位
004264A7  cmp      ecx, 0x64                 ; index >= 100 ⇒ 直接返回
004264D0  mov      cl, byte ptr [eax + esi + 0xf048]
004264D7  or       cl, dl                     ; flag != 0 ⇒ 置位
004264D9  mov      byte ptr [eax + esi + 0xf048], cl
004264E4  mov      cl, byte ptr [eax + esi + 0xf048]
004264EB  not      dl / and cl,dl / mov …, cl ; flag == 0 ⇒ 清位

; sub_426500(this=ecx, index) -> 0/1  —— 读位
00426507  cmp      ecx, 0x64
00426525  mov      dl, byte ptr [eax + esi + 0xf048]
00426535  shr      eax, cl
00426538  and      eax, 1
```

`0xf048 = 61512 = 9900 + 51612`；`this+9916 + 99*516 + 512 = 61512`，所以第 99
槽的 `+512..+516` 溢出余量与前 4 B 位图**重叠**、位图再向后多 9 B 到 `61525`
（`61525..61528` 剩 3 B）。真实 6 份大档 `history+51612..51625` 13 B 全 0。
`sub_425FA0`（Backlog 渲染）逐行 `call 0x426500` 后用 bit 选 `this+0x25D0/0x25D4`
两个 HFONT（小 20 px / 大 40 px）；`sub_424F40` 写名字槽恒传 0，写正文槽传
`*(u8*)(this+9678)`（`this+0x25CE` 当前大字体开关）—— 见 `modes/adv/backlog.rs`
模块文档与 `docs/100` §3.2。

### 2.5 顺带更正：`var1+9284` 不是「当前页号」，是 `\gCut` 档位；`+9288/+9289`

`sub_42A670` L32452-32454：

```c
v10 = *(_DWORD *)(v38 + 9284);
*(_DWORD *)(this + 9712) = 0;
*(_DWORD *)(this + 61772) = v10;
```

`61772 = 0xF14C`。反汇编 `0x42A788 mov edx,[ebx+0x2444]`（var1+9284）→
`0x42A794 mov [ebp+0xf14c], edx`；而 `docs/100` / `backlog.rs` 已证
`adv+0xF14C` 是 `\gCut(n)` 档位（`sub_429930` 写它），也是我方 `open_backlog`
的**第 ④ 道闸门**（`Effects::cut_mode() != 0`）。`docs/116` §2.3 把它记成
「当前页号（语义未定）」是误认；`fmt_save::SavedSceneSnapshot` 本轮改名为
`gcut_mode`（常量 `VAR1_GCUT_MODE_OFFSET`），并在 `AdvScene` 构造时恢复进
`Effects::cut_mode`（6 份大档实测都是 1，恰与 `Effects::new()` 默认值相同，
所以若只在真档上测，删除恢复也看不出来；见 §5 的 `+9284←0` 变异测试）。

`sub_42ABD0` L32693-32694 / `sub_42A670` L32481-32483：

* `var1+9288` = `this+9677`（`adv+0x25CD`）：文本已填槽锁存位；6 份大档 = 1。
* `var1+9289` = `this+9678`（`adv+0x25CE`）：当前「大字体」开关；6 份大档 = 0。
  本轮 `SavedSceneSnapshot` 读为 `text_latched` / `text_large`，并把 `text_large`
  恢复为 `Backlog::current_large`（下一条普通对白的字体位取它）。
  `text_latched` 仅解析/断言：我方 `apply_advance(initial_adv)` 的 `begin_page`
  会按 `!lines.is_empty()` 把它重新置真，没有单独写回。

### 2.6 原版读档后 Backlog 里有什么（时序）

* `sub_42A670` L32540 先 `qmemcpy` 环；L32495 `*(this+308)=2` 然后
  `sub_424F40(this,0)`（L32496）→ 这个分支**只**重填文本槽（`sub_424F40` 的
  state==2 分支），**不推入 Backlog 环**，结束时把 `state` 写成 3。
* 推入点在 `sub_424F40` 的 `else`（state==3，玩家点下一句时）L28580 起：
  `sub_4266C0` 后把 `this+833`（名字）与页区行逐条 `wsprintf` 进环、再推一个
  空槽。⇒ **读档后立刻打开 Backlog，看到的是 `var1+9496` 那一环本身，不含
  存盘时屏幕上那一页**（那一页是上一次翻页时还没「读完推进」的当前页）。
* 真实档佐证（ga01）：存盘页是 `0130.scn` 的「那么，战斗开始！」（`var1+508`
  页区，docs/116），而环里时间序最新一条有字是**上一页**的
  `\c(0)各位，做好准备了吗？`（槽 27，紧邻 write=29 之前的空槽 28）；
  `write=29` 槽为空 --- 就是下一句要写的位置。

## 3. 真实档证据（6 份 62385 B 大档）

`wrapped / write / read` 在 `var1+9496+0/+4/+8`；「非空槽」= 按时间序
（`write` 起绕一圈）文本非空的槽数；`open read` = 原版 `sub_425BA0` 打开时
按 `write` 重算的初读游标（`write-18 mod 100`）；17 行 = `read..read+16`。

| 存档 | wrapped | write | read | 非空槽 | 时间序首条有字（槽号） | 时间序末条有字（槽号） | open read | 打开后 17 行的首/末槽 |
|---|---:|---:|---:|---:|---|---|---:|---|
| `save/ga01.sav` | 1 | 29 | 0 | 72 | `\c(0)佛特`（30） | `\c(0)各位，做好准备了吗？`（27） | 11 | 11 / 27 |
| `save/ga09.sav` | 1 | 2 | 75 | 75 | `\c(0)薄荷`（2） | `\c(0)估计那就是旗舰。`（0） | 84 | 84 / 0 |
| `save1/ga02.sav` | 1 | 41 | 0 | 72 | `\c(0)嗯，放心吧。`（41） | `\c(0)明白！`（39） | 23 | 23 / 39 |
| `save1/ga03.sav` | 1 | 75 | 0 | 75 | `\c(0)交给我吧。`（75） | `\c(0)这个嘛……`（73） | 57 | 57 / 73 |
| `save1/ga07.sav` | 1 | 1 | 81 | 73 | `\c(0)塔克特`（1） | `\c(0)我不会让你一个人冒险的。`（99） | 83 | 83 / 99 |
| `save1/ga11.sav` | 1 | 19 | 13 | 71 | `\c(0)薄荷`（20） | `\c(0)这个嘛……`（17） | 1 | 1 / 17 |

* 6/6：`wrapped=1`，`write ∈ 0..100`；字体位 13 B 全 0；`history+12 = 0`；
  `slot99 +512..+516 = 00000000`，末尾 3 B 垃圾（ga01=`ad 41 00`，其余=`5b 41 00`）。
* 时间序首条原始字节（GBK）例：
  ga01 槽 30 = `5c63283029 b7f0ccd8`（`\c(0)佛特`）；
  ga09 槽 2 = `5c63283029 b1a1bac9`（`\c(0)薄荷`）。
* 时间序末条原始字节例（ga01 槽 27，25 B）：
  `5c63283029 b8f7cebba3acd7f6bac3d7bcb1b8c1cbc2f0a3bf`
  = `\c(0)各位，做好准备了吗？`。这正是存盘前屏幕上一页，不是存盘那一页。
* ga01 时间序（write=29 起）前几条：槽 29 空、30 `\c(0)佛特`、
  31 `\c(0)哎呀，很勇敢嘛。`、32 `\c(0)实战中也请保持这种勇气。`、33 空、
  34 `\c(0)塔克特`、35 `\c(0)嗯，放心吧。`、…、95 `\c(0)其他时间…`、97 `\c(0)塔克特`、
  98 `\c(0)明白，就看你们的了。`、99 `\c(0)我方会进行支援，`、0 `\c(0)天使队进行自由作战。`、
  …、23 `\c(4)没那个必要\c(0)`、25 `\c(0)塔克特`、26 `\c(0)不，没这个必要。`、
  27 `\c(0)各位，做好准备了吗？`、28 空。
  与原版 `0130.scn` 的 `[flg0001==1]` 分支（行 156-168）逐句对得上。

## 4. 实现（文件 / 函数 / 行）

| 文件 | 位置 | 做了什么 |
|---|---|---|
| `crates/fmt-save/src/resume.rs` | 常量 L108-138（`VAR1_GCUT_MODE_OFFSET` 等）、`SavedHistory` L162、`parse_scene_snapshot` L239 | 新增 `SavedHistory { wrapped, write, read, slots: Vec<Vec<u8>> (100), large_bits: [u8;13] }` + `slot()/is_large()/chronological_indices()`；`SavedSceneSnapshot` 增 `history/text_latched/text_large`，`page_index` 改名 `gcut_mode`。每次解析都做边界检查（`?`），`var1` 长度非 61124 ⇒ `None` 不变。 |
| `crates/fmt-save/src/lib.rs` | `pub use resume::{…}` L87 | 导出 `SavedHistory` 与新常量。 |
| `apps/desktop/src/adv_driver.rs` | 字段 L1477、`restore_saved_scene` L1876、`take_restored_scene_snapshot` L1887 | `restore_saved_scene` 把已解析的 `var1` 快照存进 `restored_scene_snapshot`；新增一次性取走接口。驱动不看 history 内容。 |
| `apps/desktop/src/modes/adv/backlog.rs` | `Backlog::restore_saved` L341 | 文本 GBK 解码（`fmt_font::gbk::decode_script_text`，保留 `\c(...)` 前缀）→ `slots`；`large_bits` → `large(idx)`；`wrapped/write/read`；`current_large`；清空 `snapshots`，`total_rows = len()`（恢复行绝对序号 0..len）；重建 `slot_page` 段号：按时间序扫槽，空槽（复用 `super::rewind::blank_rows`，只剩 `\c(0)`/空白也算空）结束一段；`page_seq` 设为下一可用段号。 |
| `apps/desktop/src/modes/adv/mod.rs` | `DeferredBacklogPage` L1374；`new_with_exit4_policy` L2432（取快照 L2464、播种 + gcut + 延迟页数据 L2553-2610）；`begin_page` L2815；`push_current_page_to_backlog` L2905；`open_rewind_dialog` L5249 的提示语 | 构造 `AdvScene` 时、`apply_advance(initial_adv)` **之前**：`backlog.restore_saved(...)`；`effects.apply(Command::Cut { mode: snap.gcut_mode })`；拍「恢复页」的名字/行/页快照放进 `deferred_backlog_page`，置 `restored_backlog_page_is_current=true`。`begin_page` 首次（恢复页）**只计数不入环**；下一次 `begin_page`（玩家推进到下一页）先把延迟的恢复页入环（快照 `row_ordinal=100`、`page_ordinal=0`），再照常推当前新页。 |

### 4.1 为什么要有 `DeferredBacklogPage`（读档 → 打开 Backlog 的时序）

我方 `begin_page` 的既有模型是「页到达即推入 + 拍快照」；原版 `sub_424F40` 是
「这一���读完、玩家推进（state 3→4）才推」。若读档构造场景时也按 `begin_page`
立即推，刚读档打开 Backlog 就会**多出当前页**并把最旧 1..3 条环槽顶掉，
首条/末条与 `var1+9496` 不一致。本轮把「恢复页」这一页的入环推迟到下一次
`begin_page` 之前（对应原版 state 3→4），于是：

* 刚读档 → `scene.backlog.history()` 与 `var1+9496` 的 100 槽**逐项相等**
  （文本 / 大字位 / 顺序）；`cursors() == (write, read, wrapped)`；
  `snapshot_count() == 0`；`next_row_ordinal() == 100`。
* `open_backlog()`（真的走四道闸门）→ `read = (write-18) mod 100`，
  `visible_lines()` 17 行 = `var1` 环从 `read` 起的 17 行；ga01 为
  槽 11 `\c(0) 全歼敌方舰队` … 槽 27 `\c(0)各位，做好准备了吗？`。
* 玩家推进到下一页 → 恢复页（正文行 `\c(0)…` + 页尾空槽；有说话人时再加名字槽）
  入环，随后新页照常入环；快照 `row_ordinal` = 100 / 100+恢复页行数。
* 普通（非读档）流程不变：`restored_snapshot` 为 `None`，`begin_page` 走原路径
  `push_current_page_to_backlog()`（原逻辑搬进该函数，行为逐字未改）。
* 增强回跳：恢复出来的历史行**没有快照**（`var1` 里没有），
  `page_snapshot_at_or_before(0..99)` 返回 `None` ⇒ 点击这些行不会弹回跳框
  （既有判据），提示语改为「没有可用的页快照（读档恢复出来的历史行没有快照，
  或它所属的页已被回绕淘汰）」。之后推入的页照常带快照，`truncate_through` 等
  机制未改。

## 5. 测试（新测试名 + 断言要点）

`crates/fmt-save/src/resume.rs::tests`

* `var1_snapshot_pages_bg_miniface_and_slots_are_parsed_at_original_offsets`（旧测试扩展）：
  仍断言页区 / bg / miniface / 三槽；`page_index` 改断言 `gcut_mode == 1`
  （`var1+9284`）；新增 `text_latched/text_large`、`history` 100 空槽、
  `wrapped=false/write=0/read=0`。
* `var1_history_ring_is_parsed_at_the_original_offsets`（新）：手工构造 var1 —
  `+0=1`、`+4=3`、`+8=2`，槽 1/2 写 ASCII/GBK，字体位 0 与 99 置位（含「槽 99
  的 512 B 文本与重叠的字体位互不影响」），断言 `slots.len()==100`、槽字节、
  `is_large(0/99)`、`is_large(100)==false`、`chronological_indices()` 在
  `wrapped=true`（3…99,0,1,2）与 `false`（0,1）。

`crates/fmt-save/tests/real_saves.rs`（需 `GA_SAVE_DIR=D:\ga`；未设时显式跳过）

* `large_saves_history_ring_parses_at_var1_9496`（新）：6 份大档逐份断言
  `slots.len()==100`、`wrapped`、`write/read`（上表）、非空槽数、字体位 13 B 全 0、
  `ga01` 槽 30/27 与 `ga09` 槽 2/0、`ga11` 槽 20/17 的 GBK 原始字节、
  `nonempty.first()/last()` 槽号；`checked == 6`。

`apps/desktop/src/adv_driver.rs::resume_tests`

* `real_large_saves_parse_history_ring_and_hand_it_to_the_adv_scene`（新）：6 份
  大档的 `parse_scene_snapshot().history` 与 `wrapped/write/read`；GBK 解码后
  时间序首/末条有字文本（ga01 `佛特`/`各位，做好准备了吗？`、ga09
  `薄荷`/`估计那就是旗舰。`、ga11 `薄荷`/`这个嘛……`）；`restore_saved_scene`
  后 `take_restored_scene_snapshot()` 交出的 `history` 与解析相等、`gcut_mode==1`、
  `text_large==false`、只能取一次。

`apps/desktop/src/modes/adv/backlog.rs::restore_saved_tests`

* `restore_saved_round_trips_text_bits_cursors_and_builds_segments`（新）：合成
  `SavedHistory`（wrapped、write=95、read=7、槽 95/96/98/99、槽 96 大字位）→
  `restore_saved(.., true)`：游标、`len=100`、`oldest_ordinal=0`、
  `ordinal_of_slot(95)=0`、`large(96)=Large`、`current_size()=Large`、
  `snapshot_count=0`、`page_snapshot_at_or_before(0)=None`、`history()` 逐项、
  `slot_page` 分段（95..=97 段 0；98/99/0 段 1）；再 `push_line("E")`：
  write→96、`large(95)=Large`、`next_row_ordinal=101`、`ordinal_of_slot(95)=100`、
  时间序首行滚到槽 96、新行在末位（槽 95）。
* `restore_saved_without_wrap_uses_write_as_length_and_open_reads_from_zero`（新）：
  未回绕 write=3/read=2 的槽（含 `\c(0) ` 空白槽）→ `len=3`、`history().len()=3`、
  `next_row_ordinal=3`；`open()` 后 read=0、`visible_lines()` 三行原样；
  `slot_page` 末尾空槽仍属上一段、`page_seq>=1`。

`apps/desktop/src/modes/adv/mod.rs::load_backlog_restore_tests`

* `real_large_saves_restore_backlog_ring_and_open_shows_saved_history`（新，6 份
  大档，不碰 GPU）：走与 `AdvSession::start` 相同的读档顺序
  （`apply_save_flags` → `restore_save_mirror` → `start_at_line` →
  `restore_saved_scene` → `advance()` = 恢复页），构造 `AdvScene`（空 `UiLayout`、
  `speakers=None`、`rat_layer::RatLayer::new()`，同 `make_scene`）：
  - 构造后：`history()` == var1 环 100 槽逐项（**不追加恢复页**）、
    `cursors() == (write, read, true)`、`snapshot_count()==0`、
    `next_row_ordinal()==100`、`page_snapshot_at_or_before(99).is_none()`、
    `effects.cut_mode()==snap.gcut_mode`；
  - `open_backlog()` 后 `in_backlog==true`，`visible_lines().len()==17`，
    逐行 == var1 环 `write-18` 起 17 行；`vis[0]`/`vis[16]` 直接 ==
    `decode(h.slot(read0))` / `decode(h.slot(read0+16))`（不经过预期数组）；
  - `close_backlog()` 后循环 `scene.advance()` 直到 `next_row_ordinal` 变化：
    推进一次后 `history()` == var1 环 + 恢复页（正文 `\c(0)…` + 空槽）+
    新页，`next_row_ordinal == 100 + appended.len()`，`snapshot_count()==2`，
    两条快照 `row_ordinal == [100, 100+恢复页行数]`，恢复旧行仍无快照。
* `restored_gcut_mode_zero_blocks_backlog_open_like_the_original_gate`（新）：
  内存里把 ga01 的 `var1+9284` 改 0（`\gCut(0)`）→ 构造后
  `effects.cut_mode()==0`，`open_backlog()` 不置 `in_backlog`（第 ④ 道闸门挡住），
  且 `backlog.is_empty()==false`（证明是闸门挡的不是空历史）。

### 5.1 实际输出

```text
$ $env:GA_SAVE_DIR='D:\ga'
$ cargo test -p fmt-save --offline
     Running unittests src\lib.rs
test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests\real_saves.rs
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   (含 large_saves_history_ring_parses_at_var1_9496)
   Doc-tests fmt_save
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test -p desktop --bin desktop --offline
test result: ok. 1283 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 34.32s
    （基线 812a614 = 1275 passed / 7 ignored；差 +8 = 本轮新增 5 条
      [restore_saved_tests ×2、load_backlog_restore_tests ×2、
       real_large_saves_parse_history_ring_and_hand_it_to_the_adv_scene ×1]
      + 并行代理 fix-movie-audio-polish 新增 3 条。本轮未删改任何旧断言。）

$ cargo test -p desktop --offline --test behavior_evidence
running 21 tests
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 33.50s
```

⚠ `cargo test -p desktop --bin desktop behavior_evidence`（把名字当测试过滤器）
会跑 **0 tests**（那是集成测试目标 `apps/desktop/tests/behavior_evidence.rs`，
不是 bin 里的测试名）；正确命令是 `--test behavior_evidence`。
本轮没改 `behavior_evidence.rs`（台账无需登记新映射：Backlog 的打开/翻行/点击/
回跳全部走既有输入路径）。

完整输出保存在 `_tmp/fix-history-restore/`：`fmt-save-test.txt`、
`desktop-test-final.txt`、`behavior-test-final.txt`。

## 6. 变异验证（实际跑过，跑完即还原；每次还原后 touch 源文件强制重编）

| # | 变异（临时改源码） | 预期变红的测试 | 实际结果 |
|---|---|---|---|
| M1 | `new_with_exit4_policy` 里删掉 `scene.backlog.restore_saved(...)`（只 `let _ = snap;`） | `load_backlog_restore_tests::*` | 两条都 FAILED（0 passed; 2 failed）：real 在 `history()==var1 环` 断言；gcut 在末尾的 `!backlog.is_empty()` 断言（因为 `restored_backlog_page_is_current=true` 使首次 `begin_page` 也不推恢复页，环真的空） |
| M2 | `fmt-save` 解析 `write: history[4..8]` → `history[8..12]` | `resume::tests::var1_history_ring_is_parsed_at_the_original_offsets`（及 real_saves） | FAILED（write=2 而非 3） |
| M3 | `Backlog::restore_saved` 里 `self.current_large = current_large` → `= false` | `restore_saved_round_trips_text_bits_cursors_and_builds_segments` | FAILED（`current_size()==Large` 断言） |
| M4 | `new_with_exit4_policy` 里删掉 `scene.effects.apply(Command::Cut{ mode: snap.gcut_mode })` | `restored_gcut_mode_zero_blocks_backlog_open_like_the_original_gate` | FAILED（`cut_mode()==0` 断言；真档都是 1 与默认值相同，所以只有这条合成 0 的测试能抓） |
| M5 | `Backlog::restore_saved` 文本解码用 `String::from_utf8_lossy(raw)` 代替 `gbk::decode_script_text` | `real_large_saves_restore_backlog_ring_and_open_shows_saved_history` | FAILED（history 文本 ≠ var1 GBK 解码） |
| M6 | `begin_page` 的 `if self.restored_backlog_page_is_current` → `if false && …`（恢复页立刻入环，不再延迟） | `real_large_saves_restore_backlog_ring_and_open_shows_saved_history` | FAILED（构造后 `history()` 多出恢复页、≠ var1 环：pin 住「原版读档那一刻不入环」） |

### 6.1 一次值得记的坑：`Copy-Item` 还原把 mtime 改回旧值 → cargo 没重编

第一次做 M2 后从备份 `Copy-Item` 还原 `resume.rs`，mtime 回到「比上次编译产物
更早」的时刻，随后 cargo 认为 fmt-save 仍是最新，**desktop 测试一直链着
「write 读成 read」的变异版 fmt-save**（日志 `write=0 read=0` 而不是 29/0，
而测试的「expected」也是用同一变异解析器算的 ⇒ 假绿）。发现后：`Get-Item
resume.rs | % { $_.LastWriteTime = Get-Date }` 强制重编，重建后日志恢复
`write=29 read=0`。教训：**变异验证还原文件后必须 touch / `cargo clean -p`**，
不能只信 Copy-Item 的内容相等。§6 表里结果均为强制重编后的结果（M1/M2 见下）。

## 7. 没做 / 局限（如实）

1. **恢复行的回跳快照**不可恢复：`var1+9496` 只存文本环，不含变量表 / 页序 /
   场景 ID。恢复出来的 100 行没有页快照（`snapshot_count()==0`），点击它们
   不会弹回跳框（`page_snapshot_at_or_before(ordinal).is_none()`）。
2. **读档后新页的 rewind 重放基准**是 docs/116 遗留的问题，本轮未动：
   `AdvDriver::rewind_to` 从 `snapshot.scene_id` 的**场景起点**重放并数
   `NextLine` 到 `page_ordinal`；读档是从 `var2.pc` 的中间行起的，恢复页的
   `page_ordinal` 被我方数成 0 ⇒ 对它回跳会重放到该场景的第 1 页（= 错误页）。
   本轮只保证「恢复出来的历史行不产生可回跳快照、不会错跳」以及既有的
   非读档回跳测试不回归；读档后的回跳重放还需给快照带上「起始行 / 页偏移」
   或改为直接按 VM pc+vars 还原（不在本轮范围）。
3. `var1+9288`（`text_latched`）仅解析，没写回 `AdvScene::text_latched`（恢复页的
   `apply_advance` 会把它置真，行为等价）；`var1+9289` 恢复为
   `Backlog::current_large`。
4. `var1+9508` 的 dword、位图与槽 99 重叠后的 3 B 垃圾未消费；`large_bits`
   在真实 6 档全 0，大字体的真档样本没有，只有合成单测覆盖（`is_large(96)`）。
5. 本轮不改 `behavior_evidence.rs`；没有新的键鼠映射（Backlog 的打开 / 翻行 /
   点击 / 回跳仍走既有输入路径），台账无需登记新映射。
6. 我方 `begin_page` 对**普通**页仍是「到达即推」而原版是「推进才推」；本轮
   只为恢复页做了延迟入环（`DeferredBacklogPage`），普通流程的这一点既有差异
   未改（不在本轮范围）。
7. `AdvSession::start` 的真实窗口路径（`loaded_save` → 构造场景）没跑 GPU 实测；
   测试覆盖的是同一构造函数 `AdvScene::new_with_exit4_policy` 的无 GPU 路径
   （与 `AdvSession::start` 共用）。并行代理 `fix-movie-audio-polish` 正在改
   `audio/movie.rs` / `title/movie.rs`；全量 `desktop` 测试曾因其中间态编译
   失败（最终重跑时并行代理已改回可编译状态；结果见 §5.1）。
