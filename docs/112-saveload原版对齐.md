# 112 — 存档 / 读档与原版对齐（`sub_41E490` → `SaveData` → `GAP0`）

> 轮次：`fix-saveload-parity`（基于 `2143520`）。本文只记录本轮新增的逆向结论与实现落点；
> `docs/52`（格式）、`docs/85`（载入路径）仍有效，本文不改写它们，只在冲突处标注。
> 证据：`GA_chs.exe` 函数 `sub_415CB0` / `sub_415B00` / `sub_412600` / `sub_41BC30` /
> `sub_41BE00` / `sub_41BAE0` / `sub_41B980` / `sub_41E490` / `sub_41C250`。
> 伪 C 位于 `reverse/ida_pseudo/GA_chs_window.c`，并已用 `tools/disasm.py` 逐段核对机器码。

## 1. 结论一句话

原版的存档不是「按需拼一份进度记录」，而是把 **内存里的 `SaveData`（`engine[776]+144`）整体镜像**
进槽记录再序列化；其中 `head28` / `blob` / 6×48B 记录三类字段由 **脚本给 `wNNN` 赋值时同步回写**
（`sub_41E490`，带顺序依赖）。我方在这一轮之前只写了 `head[0]`（章节）与 `flg`，其余全靠零值。

## 2. 写方向：`sub_415CB0` → `sub_41BC30`

`sub_415CB0`（存档场景保存方法）从 `v3 = engine[776] + 144` 原样拷贝到 632B 槽记录，然后
`sub_41BC30` 写出 `GAP0`：

| `GAP0` 区域 | 源（`SaveData` 内偏移，基址 = `engine[776]+144`） | 序列化函数 |
|---|---|---|
| `+0x18..+0x33`（`head28` 7×u32） | `+0x00` | `sub_41BC30` `qmemcpy(...,0x1C)` |
| 记录块 `+0x000..+0x0FF`（`flg` 256B） | `+0x1C`（record+0） | `sub_41BE00` `qmemcpy(...,0x10A)`（`0x41BE00` 机器码是 `mov ecx,64; rep movsd` = 256B 位图 + 10B） |
| `+0x10A..+0x11D`（20B） | record+266 | `qmemcpy(...,0x14)` |
| `+0x11E..+0x145`（40B） | record+286 | `qmemcpy(...,0x28)` |
| `+0x146..+0x16D`（40B） | record+328（内存里不是 326：有 2 字节对齐空隙） | `qmemcpy(...,0x28)` |
| `+0x16E..+0x199`（44B） | record+368（40B）+ record+408 的 1 个 dword | `qmemcpy(...,0x2C)` |
| `+0x19A` u32 `var1 len` + 数据 | CMem `record+412` | `sub_41BE00` 读 `a2[106]` 指针 / `a2[107]` 长度 |
| `var2 len` + 数据 | CMem `record+432` | 同上（`a2[111]` / `a2[112]`） |
| 2×u32 尾（`[1,0]` 等） | record+452 / +456 | `sub_41BE00` `a2[113]` / `a2[114]` |
| 尾部 `version=3` + `word` + `byte` + 92B blob | `+0x278` 起 | `sub_41BC30` |
| 尾部 `count` + `elem=48` + `count×48B` | `+0x2D8` 的向量（`sub_415CB0` 前先 `sub_4161D0` 拷贝） | `sub_41BC30` |

读方向是镜像逆过程：`sub_415B00` →
`qmemcpy(engine[776]+144, slot+32, 0x1C)` + `sub_412600(engine[776]+172, slot+60)`（记录）
+ `word`/`byte`/`blob`/记录向量 + 清零 `engine[776]+748` 的 `0xC9AC`（51628B）历史区。
`sub_41B6C0` 校验 `GAP0` 魔数、`+0x14 == 28`、尾部 `version == 3`，再按记录长度字段走
`sub_41BAE0`（值 == 460）或 `sub_41B980`（旧格式）。

## 3. ★ 新增：`sub_41E490` 的 SaveData 副作用（按赋值顺序）

`sub_41E490` 是脚本变量写入的分派函数（`0x0041E490..0x0041EADB`）。
在 `wNNN` 赋值路径上，除了写 VM 变量表，还会**同步回写 `SaveData`**：

| 变量 | 机器码区间 | 副作用（`a3` = 32 位赋值） |
|---|---|---|
| `w098` | `0x41E6FD..0x41E815` 的 case `0x62` | `head[0] = a3`（章节） |
| `w099` | 同段 case `0x63` | `head[6] = a3` |
| `w100` | `0x41E789..0x41E7DD` case `0x64` | `head[6] = head[5]`；`head[5] = a3`；`head[4] = head[3]`；`head[3] = 分档(a3)`：`4..=7→0`、`8..=13→1`、`14..=20→2`、其它→`3` |
| `w101` | `0x41E7DF..0x41E7E7` case `0x65` | `head[2] = a3`（剧本号） |
| `w102` | `0x41E7E9..0x41E7ED` case `0x66` | `head[1] = a3`（`SaveLoad.tbl` 标题键） |
| `w024..w026` | `0x41E5E0..0x41E670` | `blob` u32[0]、[1]、[2]（92B blob 的前 12B） |
| `w027..w095` | `0x41E818..0x41E9F2` | 6 条 48B 记录（分组/字段规则见下） |
| `w103..w118` | `0x41EA4C..0x41EAB8` | `blob` u32[3 + (n-103)]，即 u32[3..19]（**不是从 0 开始**，见 `0x41EA93`） |

> `w103..w118` 的伪 C 写成 `v33[v12] = a3` 看似下标 103..118；机器码是
> `mov [esp + ebp*4 - 0x178], ecx`，而 blob 栈缓冲从 `esp+0x18` 开始 → 下标 = `n - 0x67 + 3` = 3..18。
> 这是本轮第 2 处「伪 C 下标不可信、必须核机器码」的例子。

### 3.1 `w027..w095` → 6×48B 记录

`0x41E818..0x41E889` 把变量分到组 `g=0..6`、组内字段 `j`：

| 变量区间 | g | j 范围 |
|---|---:|---|
| 27..37 | 0 | 0..10 |
| 38..48 | 1 | 0..10 |
| 49..59 | 2 | 0..10 |
| 60..70 | 3 | 0..10 |
| 71..81 | 4 | 0..10 |
| 82..88 | 5 | 0..6 |
| 89..95 | 6 | 0..6 |

只有当 `g < 记录条数`（原版默认 6）才写 → **组 6 在默认 6 条时丢弃**（`0x41E8C4..0x41E8D7`/`0x41E9D5`）。

字段 `j` → 记录内 u32（`0x41E908..0x41E9A2`，`r[i]` 为 48B 记录的第 i 个 u32）：

| j | 写入 |
|---:|---|
| 0 | `r[0] = a3` |
| 1 | `r[2] = a3` |
| 2 | `r[3] = a3 - r[1] + r[3]`；`r[1] = a3`（**先读旧值**） |
| 3 | `r[3] = a3` |
| 4 | `r[5] = a3` |
| 5 | `r[6] = a3 - r[4] + r[6]`；`r[4] = a3`（**先读旧值**） |
| 6 | `r[6] = a3` |
| 7 | `r[7] = a3` |
| 8 | `r[9] = a3` |
| 9 | `r[10] = a3` |
| 10（default 分支） | `r[11] = a3` |

真实样本 `ga02` 的 6 条记录（每条 12×u32）与上表形状一致，例：
`[2, 12, 0, 0, 20, 80, 29, 1, 0, 66617, 155338, 13]`。

### 3.2 顺序依赖

`w100` 的副作用是**移位**，因此同一次 `advance()` 中 `w100` 与 `w099` 的先后会改变
`head[6]`：先 `w100` 后 `w099` ⇒ `head[6] = w099`；反过来会被 `w100` 的
`head[6] ← head[5]` 覆盖。

`rt_vm::Vm::step()` 会把整段纯赋值连续消化到下一个 `Action`，调用方只看得到最终变量表。
⇒ 本轮在 `crates/rt-vm/src/vm.rs` 增加了**只增不改**的 `assign_log`：

* `Vm::assign_log: Vec<(String, i64)>`（`empty()` 里初始化，`Debug/Clone` 派生照旧）；
* `Instr::Assign` 里 `self.vars.insert(var.clone(), v); self.assign_log.push((var, v));`；
* `pub fn take_assign_log(&mut self) -> Vec<(String, i64)>`（`std::mem::take`，drain 语义）；
* 引擎侧 `set_var` / `set_var_named` / `choose` **不记录**（那些不经过 `sub_41E490`）；
* 测试 `rt-vm::vm::inline_cmd_tests::assign_log_preserves_order_within_one_step` 钉住
  「同一次 `step()` 里 `w100` → `w099` → `w101` 的顺序」以及 drain 清空。

> 未核实：`sub_41E490` 被调用时若新值等于旧值是否仍执行（原版多半仍执行）。日志方案
> 按每次 `Instr::Assign` 重放，等价于「每次都执行」；这比旧的值变化检测更接近原版。
> `advance_inner` 每次 `vm.step()` 后（含 `Err` 分支）都 drain，日志不会无限增长。

## 4. 读方向：`w101` 定剧本，`SaveData.record.flg` 进 ADV 标志位

`sub_41C250`（ADV 初始化）开头读 `SaveData.head28`，取 `head[2]`（`w101`，`this+374`），
据此查 `id.tbl`：

```text
BASE.SCE_ID → id.tbl
  "ID_%04d" % w101 → FILENAME（.scn）、CODE（IDSxxxx）
BASE.SCE_OFFSET 表 GetIntFromKey(CODE) → this+442
SaveData.record.flg 256B → qmemcpy(this+12137, ...)   ; ADV 标志位
```

即**原版读档同样是用 `w101` 选脚本文件、从脚本开头执行**，不是另存一套行号/PC。
我方 `saveload/script_for_save.rs` 的 `w101 → id.tbl → .scn` 落点与原版一致；
真正的缺口在**写方向**：`w101/w102/w098` 从未进我方 `SaveData`，所以再存盘时是 0。

> `this+442`（`SCE_OFFSET[CODE]`）后续是否作为「在该 `.scn` 内从 CODE 场景起播」的偏移，
> 本轮**未核实**；`docs/112` 不声称已解决「同一 `.scn` 多场景时的起始场景」。

## 5. 差异表（按玩家可见程度排序）

| # | 玩家可见症状 | 原版行为 | 本轮之前我方 | 状态 |
|---|---|---|---|---|
| 1 | 游戏内存档后再读档：回到章节开头而非存盘点；存档槽副标题空白 | 存盘时 `w098/w102/w101` 同步进 `head[0..2]`；读档 `w101 → id.tbl → .scn` 续播 | `snapshot_progress` 只写 `head[0]`，`head[1]=head[2]=0` | ★ 本轮修（`SaveMirror` + `snapshot_progress.patch`） |
| 2 | 读档后脚本里 `[ w101 == … ]` / `[ w102 == … ]` 等条件错 | 读档恢复 `SaveData` 后脚本变量就是存档值（同一块内存） | 只恢复 `flgNNNN`；`w098/w099/w100/w101/w102/w024../w027../w103..` 仍是 0 | ★ 本轮修（`restore_save_mirror` 反绑 VM 变量） |
| 3 | 存档头 `head[3..6]`（章节/战斗过渡历史）全错 | `w100`/`w099` 按顺序写（含分档、移位）；`sub_4110C0` 在战斗结束时也直接改这几个字段 | 全 0（新游戏）；读档后保留旧值但脚本推进不更新 | ◐ 部分修：`w100`/`w099` 已镜像；`sub_4110C0` 路径**未镜像** |
| 4 | 存档里 92B blob（status/道具等扩展值）全 0；6×48B 记录全 0；原版读我方档后这些界面/战斗数据为空 | `w024..026`/`w103..118` → blob；`w027..095` → 6×48B 记录（j=2/5 差值累加） | 全 0 | ★ 本轮修（镜像 + `apply_to`） |
| 5 | 存档尾部 `word`/`byte`/92B blob/记录统计：从新游戏存出的档全 0 | 由游戏过程更新；`word`/`byte` = 全局时钟 `{day,hour,minute}`（`sub_420700/4207B0` 的 `[game+776]+632`，= `SaveData+0x278`），blob 内嵌数字随章节变化 | `ProgressTrailer::default()` 全 0 | ◐ **docs/138 更正**：`word/byte` 已改为实时时钟（存盘取 `time_minutes`、读档 `restore_save_clock`）；**旧说法「读→写原样保留已正确」是错的**——读过的档会沿用旧时钟 / 旧 var1/var2。blob/记录由 SaveMirror 实时更新 |
| 6 | 大档（ga01/ga09）的 `var1=61124B` / `var2=380B`（含 GBK 台词、`\c(0)` 与当前 `.scn` 名）丢失 | `sub_42ABD0` 在 ADV 离场时从当前场景现场捕获 var1/var2 写进 `SaveData`；读档 `sub_41C920/sub_42A670` 恢复 | 不写（空）；读档保留但不消费 | ◐ **docs/138**：快照不再沿用读档遗留的 var1/var2（清空→小档路径），避免「读档→玩→存」把第一次读档的页/PC 写回；**live 捕获 `sub_42ABD0` 仍未移植**（见 docs/138 §未做） |
| 7 | 记录块 `+0x100..+0x16D` 的 10B/20B/40B/40B 字段（含 `+146` 的逐章统计形状） | `SaveData.record` 内由其它逻辑更新 | 不写（0）；读→写保留 | ✗ 未修（写入者未逆） |
| 8 | 存档文件体积（294B → 约 890B） | 真 deflate 压缩 | `Z0` + stored deflate（合法、原版 inflate 可解） | 已知良性差异（见 `fmt-save::lib` 文档） |
| 9 | 从标题模式存档（当前无入口，仅兜底） | — | `make_minimal_progress_snapshot` 只填 time/mark/flg/trailer 默认 | 不影响游戏内路径；标题无 SAVE 按钮 |

注：真实样本 22 份里 `unknown_18[3..6]`、`record+0x146`、blob、记录、`word` 都是非 0/随进度变化的值；
`ga02` 的 `head=[2,25,300,2,2,0,19]`、`+146` 首 u32 = 2、blob 前 4B = 0、`word=3586`。

## 6. 实现落点

* `crates/rt-vm/src/vm.rs`：`assign_log` 字段、`Instr::Assign` push、`take_assign_log()`、测试。
* `apps/desktop/src/adv_driver.rs`：
  * `SaveMirror`（`head28` / `blob[92]` / `trailer_records: [[u8;48];6]` / `seen`）；
  * `SaveMirror::apply_write`（`sub_41E490` 逐 case）；`observe_write`（按顺序、每次都重放）；
  * `AdvDriver::drain_assign_log`（每次 `vm.step()` 后消费日志；`Err` 分支也 drain）；
  * `AdvDriver::{save_mirror, sync_save_mirror, restore_save_mirror}`；
  * `restore_save_mirror`：`seed_from_progress` + `vm_bindings()` 写回 `wNNN`（`w027..w095` 的
    `j → r[field]` 用 `[0,2,1,3,5,4,6,7,9,10,11]`）。
* `apps/desktop/src/modes/adv/progress.rs`（lead 授权）：`SaveData::to_progress_save_with_mirror`、
  `SaveMirror::apply_to`（只覆盖 `head28`/`blob`/6 条记录）+ 4 条单测。
* `apps/desktop/src/modes/adv/mod.rs`：**本轮不直接改**（并行代理在改）；精确补丁在
  `_tmp/fix-saveload-parity/snapshot_progress.patch`（`git apply --check` 通过）：
  1. `snapshot_progress` 改用 `to_progress_save_with_mirror(..., self.driver.save_mirror())`；
  2. `AdvSession::start` 的 `apply_save_flags` 之后加 `driver.restore_save_mirror(&loaded.progress);`。

## 7. 新测试（钉住的决策）

| 测试 | 位置 | 钉住什么 |
|---|---|---|
| `assign_log_preserves_order_within_one_step` | `crates/rt-vm/src/vm.rs` | 同一步 `w100→w099→w101` 的赋值顺序；drain 清空；`set_var` 不记录 |
| `mirror_head_fields_follow_sub_41e490` | `adv/progress.rs` | `w098/w102/w101/w099/w100` → `head28` 移位与分档（ga02 形状 `[1,10,102,3,2,3,19]`） |
| `mirror_blob_and_trailer_follow_sub_41e490` | 同上 | `w024..026→blob[0..3]`、`w103→blob[3]`、`w118→blob[18]`；`j=2/5` 差值累加；组 6 丢弃 |
| `mirror_roundtrips_through_gap0_bytes_and_rebinds_vm` | 同上 | 镜像 → `GAP0` 字节 → 解析 → seed，`vm_bindings` 值一致；seed 后不重复触发 |
| `sync_from_vars_is_change_driven` | 同上 | 变化驱动、同值不重复（`sync_save_mirror` 兜底语义） |
| `mirrored_save_disk_roundtrip_restores_vm_vars` | 同上 | 脚本跑出镜像 → `Z0+GAP0` 编码 → 解码 → 新 driver 恢复 → 89 个受管 var 值与存前一致 |
| `save_mirror_tracks_w_vars_after_advance` | `adv_driver.rs` | 真实 `advance()` 后镜像 head/blob/记录；变异：删 `drain_assign_log()` ⇒ 红 |
| `restore_save_mirror_rebinds_vm_vars_from_gap0` | 同上 | 手搭 `GAP0` → `restore_save_mirror` → `w101/w102/w098/w099/w024../w027../w039` |

变异验证（手工）：① 删 `drain_assign_log()`（或其调用）⇒ `save_mirror_tracks_w_vars_after_advance`
的 `w101→head[2]` 为 0 转红；② 把 `apply_write` 里 `103..=118` 的下标改成从 0 开始
⇒ `mirror_blob_and_trailer_follow_sub_41e490` 的 `blob_u32(3)` 转红；
③ 把 `j=2` 改成 `r[3]=a3` ⇒ 差值累加断言转红。

## 8. 缺口（未做，如实记录）

1. `sub_4110C0`（战斗结算/章节过渡）直接改 `SaveData.head[2..6]`，本轮未镜像；
   它与我方 `SaveMirror.head28` 可能不一致（读档后若走该路径再存盘，head[3..6] 可能旧）。
2. 记录尾部 `word/byte/92B blob` 的更新源、记录块 `+0x100..+0x16D`、`var1/var2`
   的写入者未逆；从新游戏存出的档这些位置仍为 0 / 空（读→写保留正确）。
3. `SCE_OFFSET[CODE] → this+442` 是否用于「`.scn` 内从 CODE 场景起播」未核实；
   我方仍从 `pick_script(w101).start_first()` 起。
4. 标题模式 `make_minimal_progress_snapshot` 的 `unknown_18[6] = scene_id(2)` 与
   `record.unknown_tail_u32[0]=1` 约定维持不变（`target_scene_id_of` 文档已说明）。
