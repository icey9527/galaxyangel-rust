# 175 · 战斗模式 SLG M0b —— SaveData 结果块、结果列语义与 `\Exit(2)`→SLG→结果→ADV 接口契约（只读取证）

> **性质**：只读调研；**不改任何 `.rs`/`.cargo`/配置/台账，不 commit，不启动游戏进程**。唯一交付 = 本文档；脚本/日志在 `_tmp/survey-slg-m0b-savedata/`。经维护者审阅后才开写 M1。
> **日期**：2026-12-19（19:22–约 20:35 JST）｜**基线 HEAD**：`7bf38df`（工作树干净启动）
> **前序**：`docs/171-战斗模式SLG调研与准备报告.md`（§1.3/1.4、§2、§3.3、§5.1 M0c、§6.2）与 `_tmp/survey-battle-mode/` 的现有 dump；`docs/148/158`（0x1CC 快照 / tail）；`docs/52`（GAP0 存档格式）；`docs/162/168`。
> **交叉**：同树 `survey-slg-m0b-combat`（单位/命令/伤害/胜负映射）；本文用到其结论处逐条标注「来自 combat」。
> **证据分级**：**A** = 机器码 / IDA 伪 C / 真存档 dump 直接可见；**B** = 强推断（已读代码 + 数据一致，差最后一条指令或依赖同树交叉）；**C** = 推测/待查。伪 C 行号 = `reverse/ida_pseudo/GA_chs_window.c`；VA = `GA_chs.exe`。**"本次没查" ≠ "没有"**。

---

## 0. TL;DR（≤20 行）

1. **结果表 6 列**（`ppscr00.rat` 表头截图 + `sub_4194E0` 代码，A）：`击坠数(2 位)` / `战斗评价(6 位)` / `额外得分(6 位)` / `得分(6 位)` / `累积击坠(3 位)` / `累计得分(7 位)`；行 = `艾尔西欧鲁 / 幸运星 / 功夫战机 / 戏法大师 / 快感扳机 / 收获者 / 其他`（7 行 = `this+13576…` 的索引 0..6），加 `TOTAL` 合计行（`Result.tbl` 的 `TOTAL` 坐标）。
2. 来源（`sub_419B10` + `sub_4194E0`，A）：`击坠数←arrC[i]`、`战斗评价←arrD[i]`、`额外得分←arrE[i]`、`得分←arrF[i]`；**`累积击坠/累计得分` 只对行 1..5 有值**，来自 `SaveData+0x2DC` 的 48B 记录 `[i-1].dword11 / dword10`（行 0「艾尔西欧鲁」与行 6「其他」这两列恒 0）；TOTAL 行 c0..c3 = Σ行0..6，c4 ← `SaveData+720`（+Σ dword11），c5 ← `SaveData+712`（+Σ dword10）。
3. 四个逐场累加器的唯一写者 `sub_435840`（A）：`arrC[r] += unit[1096]`（击坠数）；`arrD[r] += max(0,(unit[1100]−unit[1104])·float[ctx+13300])`（战斗评价）；`arrE[r] += unit[1108] + 1000·unit[1096]`（额外得分）；`arrF[r] += arrD增量+arrE增量` ⇒ **得分 = 战斗评价 + 额外得分**。`r = unit[430]&0xF`（0..5），否则 6=其他。
4. `arrA[i]==0` → 该行六列画「—」（`sub_419480`，`4194E0` 伪 C 20169-20210）；否则数值按 `style = (arrB[i]==0 ? 0 : arrB[i]==arrA[i] ? 2 : 1)` 取三套数字字型；`style==2` 时把该行 `arrD..arrF` 清零（**不计入总分**）。计数/`arrA`/`arrB` 的初值由 SLG 脚本 VM 的一个分支设：`count=7`、`arrA[0..7] ← ctx+13688..13716`、`arrB..arrF ← 0`（`sub_447710` 伪 C 50731-50742，A）。**`arrA[i]` = 本关该类（0x100k 子类 0..5 / 其他）单位「被创建」的计数**（`sub_431D80` 工厂尾部自增，B，来自 combat 交叉）——不是击坠；**`arrB` 的游戏语义仍未证**（C）。
5. **`P+0x2DC` = `std::vector<48B>`，真实档恒 6 条**（不是 5；`gadat` 22 档 trailer 全 399 B = `111+48×6`）；第 6 条全 0，结果画面只用前 5 条（→行 1..5）。每条 `[0..8]` 是 ADV 脚本变量 `w027..w095` 的镜像（`sub_41E490`），`[9]/[10]/[11]` 既是脚本变量（w035/36/37 等）又被 SLG 胜利分支写（本场得分 / 累计得分 / 累积击坠）；`[8]` 无写者（恒 0）。
6. **`P+0x27C`（92B）**：`dword0..18`（76 B）= 脚本变量镜像（`w024..w026 → [0..2]`、`w103..w118 → [3..18]`）；**`[19]=+0x4C=712`、`[20]=716`、`[21]=+0x54=720`、`[22]=+0x58=724`** 是 SLG 胜利分支的四个累加器（712=Σ本场总分→结果 TOTAL「累计得分」；720=Σ本场「艾尔西欧鲁」击坠→TOTAL「累积击坠」；716/724 结果画面不读）。`slg::Init` **不**清它；victory 分支先增后写回，全部累加。
7. **存读档**：原版**战斗中不允许存/读档**（A 级机器码链）：SLG `ESC` → `sub_417A60` case 27 → `sub_450180(ctx+20)` 返回 0 → 请求 `{16,3,1,payload=0}`（暂停菜单）；菜单 Init `sub_412840` 用 payload 的 bit0/1/2 分别 `EnableRatButton(92 存档/91 读档/93 设置, …)` ⇒ payload=0 时**三个按钮全禁用**，只剩 94 返回主界面 / 95 关闭。SLG 内无别的路径写 type 12/13 请求（全伪 C `sub_40B210` 调用者清点）。
8. **但存档记录确实保存 `+0x27C` 和 `+0x2DC`**：SAVE `sub_415CB0`（伪 C 17073-17152）拷 92B 与 vector 进槽记录，GAP0 `sub_41BC30`（伪 C 22105-22130）写进 trailer；LOAD `sub_415B00`（伪 C 17000-17050）原样装回。**`+0xCC98`（196B）不落盘、LOAD 也不清零**（`sub_415B00` 只 `memset(SaveData+0x2EC, 0, 0xC9AC)`；`0x2EC+0xC9AC=0xCC98`）→ 纯运行时「上一场结果表」。**我方 `SaveMirror.blob[92]` / `trailer_records[6][48]` 已经就是这两块**（`adv_driver.rs:1186-1189`）。
9. **`\Exit(2)`**：`0x423666 mov ecx,2` → `0x423694..0x4236AF` 写 `app+0x31C`（=`app+796`）`{2,1,1,低16位[ebp+0x25A4]}`，然后 `0x4236BB mov [ecx+8],4`（ADV 节点状态=4，不再取指）。下一帧 `sub_404B20`（伪 C 3103-3114）取走并清 0 → `sub_405C70(app,&req)`；`sub==1` → 销毁旧节点链表（伪 C 4064-4084）→ case 2 → `sub_403140(0x3ACC)` → ctor `0x4164D0` → Init `0x416760(this, node+8)`。
10. **SLG 收尾**（`sub_417170` 伪 C 18224-18372，A）：`ctx+12676`(结束)≠0 → `ctx+12684==0` → `{17,1,1,0}`(gameover)；否则 victory 分支 → `ctx+12708`（=STAGE `#26`，默认 1；来自 combat）≠0 → `{3,1,1,0}`(slg_result) / =0 → `{1,1,1,0}`(ADV)。**`mp01_1_1` 的 STAGE `#26=OFF`（本次表 dump 复核）⇒ 01-1 打完直接回 ADV，不经 `slg_result`**（其余 21 张图 `#26=ON`）。
11. **slg_result 返回**（A）：ESC(27)（须已显示过）或按钮 350(18603) → 主 rat `SetEffect(2)`+行隐藏 → 主 rat 隐藏完（18501）→ `sub_40B210(1,1,0)` → `{1,1,1,0}` → 下一帧建 ADV 节点（ctor `0x42B620`，payload=0 走 `sub_41C250`，用 `head28[2]`=w101 查 `id.tbl` 起播）。
12. **M1 最小契约**：驱动层 `n==2` 像 `n==1` 那样**当场 `return Advance::Exit{2}`** 且**不**置 `pending_chapter_jump`/不跳章；在 Exit 帧快照 `w101` 与 payload(`w004` 低 16 位)；`AdvScene` 照 `map`/`eyecatch` 形状挂 `slg: Option<SlgScene>`（+`slg_result`）+ gc；不改 `GamePhase`；`SceneRequest`（目前只有 kind/dialog/config）不用改。运行时新增 `result_soa`（196B）不入存档结构（原版也不落盘）。打完由宿主在「直接回 ADV」或「slg_result 退出」后调 `jump_to_next_chapter`（用快照的 w101）。`exit_requests_next_chapter` 改为只含 5；3 个 `exit_2_*` 测试与 `every_n_has_a_readable_meaning` 须改；`--sweep` 行为基本不变（照旧继续取指就能跑完尾巴）。

---

## 1. 对象/基址总图（先统一坐标，后文全部按此）

| 名字 | 定义 | 说明 |
|---|---|---|
| `app` | `CD3DFrame*`（`this` of `sub_404B20/405C70`） | 全局请求 `app+0x31C`（`app+796`）：4 个 dword `{type, sub, stage, payload}`；`app+0x308`（776）= `P` |
| **`P` = SaveData** | `*(app+0x308)` | 长寿命进度对象（新档 `sub_41AD20` case 1 清零/初始化；SAVE/LOAD 只搬其中若干段）。**不是** slg 的成员 |
| `slg` | `sub_403140(0x3ACC)` 出来的对象，vtable `off_4D387C`（`sub_4164D0` 伪 C 17543；工厂 `sub_405C70` case 2） | 大小 0x3ACC = 15052 B；`slg+0x50` 起内嵌**战斗子对象 `ctx`**（ctor `sub_42D630(this+20)` 即 +80）；`slg[3686]`=this+14744、`slg[3703..3716]`=this+14812.. 若干默认标量 |
| **`ctx`** = `slg+0x50`（= `slg+80`） | `sub_42D630(ctx)` 构造（slg ctor 末调用） | 战斗引擎/单位/VM 的 `this`（`sub_42E920`、`sub_435840`、`sub_4430D0`、`sub_447710` 的 `this` 都是它）。`ctx+X = slg+X+0x50` |
| `slg_result` | `sub_403140(0x24)`，vtable 见 docs/171 §1.2；ctor `0x418E40`，Init `0x418F40`，Update `0x4127F0`，Render `0x413620`，OnKeyDown `0x419F20`，OnMsg `0x419E20` | `this+4`=app，`this+28`=行对象数组（每行 124B 的屏幕文本对象），`this+32`=数字字型对象（0xA4 B，`sub_4188F0`），`this+12`=CGMan |

### 1.1 `P`（SaveData）里与本文有关的块

| 偏移 | 大小 | 内容 | 写者 | 落盘/读回 |
|---:|---:|---|---|---|
| `+0x90`(144) | 28B | `head28[7]`（w098/w102/w101/… 镜像） | `sub_41E490` 等 | GAP0 `unknown_18`；LOAD 装回（`415B00` 第一段） |
| `+0xAC`(172) | 0x1CC=460B | snapshot（flg[256] + 未知段 + var1/var2 + tail） | `sub_412570/412600/420460/41D340/422700` | GAP0 `record`；LOAD 经 `sub_412600` |
| `+0x278`(632) | 2+1B | 时钟 `word`(day,hour?) + `byte` | `sub_417170`（Rust 在读） | `ProgressTrailer.word/byte` |
| **`+0x27C`(636)** | **92B** | 见表 §2（脚本镜像 76B + 战斗累加器 16B） | `sub_41E490`（0..18）+ `sub_417170`（1..16、19..22） | `ProgressTrailer.blob`（SAVE/LOAD 原样搬） |
| `+0x2D8`(728) | 4B | 未知（不在 92B 内；LOAD 不清、SAVE 不搬） | — | 不落盘（C：用途未证） |
| **`+0x2DC`(732)** | begin/end/cap（`+732/+736/+740`） | `std::vector<48B>`（MSVC 3 指针） | `sub_417170`（只改元素）；`sub_4161D0` 拷入/出 | `ProgressTrailer.records`（恒 6 条×48B） |
| `+0x2EC`(748) | `0xC9AC`=51628B | 历史/回看缓冲区（大档 var1 对应？） | 新档/LOAD 清零 | 不直接落盘 |
| `+0xCC98`(52376) | **196B** | **结果 SoA**：`dword0`=行数(=7) + `arrA..arrF` 各 8 dword（步长 32B：4/36/68/100/132/164） | `sub_417170` victory 分支从 `slg.this+13572..13768` 整块 `qmemcpy`（伪 C 18348-18366） | **不落盘；LOAD 不碰**（见 §6.2） |

### 1.2 `ctx`（=slg+0x50）里与结果有关的字段（**ctx 坐标**；`slg` 坐标 = +80）

| ctx 偏移 | slg 偏移 | 大小 | 含义（证据见 §3/§5） |
|---:|---:|---:|---|
| `0x3404`=13316 … | 13396… | — | 见下（这一带全部在 `sub_42D630` 清零范围 `ctx+0x33F8..0x34B3` = slg+13384..13571 内） |
| `13304..13335` | 13384..13415 | 32B | 9 dword 中的前 8 个（`ctx+13304..13332`）：`sub_417170` 把它们抄进 `P+0x27C[3..10]`（随后被脚本 w103..w110 镜像覆盖，见 §2） |
| `13312+4n`（n=0..5） | 13392+4n | 6×4B | 状态位（`sub_42E920` 伪 C 36299/36318 写 0/1；`sub_417170` 抄进 `P[4..9]`） |
| `13336` | 13416 | 4B | 计数（`sub_42E920` 每掉一机 `-1`，伪 C 36300-36302）；`sub_417170` 抄进 `P+0x27C[11]`（=`P+0x2BC`；后被 w111 覆盖） |
| `13340+16n`（n=0..5） | 13390+16n… | 6×16B | 「第一组」每机 4 dword：`+0`…`+12`。`sub_42E920` 读 `[n].+0`/`+12` 累加；`sub_417170` 写 `v74[1]=ctx+13352`(组0.+12)、`v74[12..16]=ctx+13472..13488`（见下备注） |
| `0x3428`=13352 | 13432 | 4B | 组 0 `+12`：`sub_417170` 加到 `P+712`（TOTAL「累计得分」）并写 `P+0x280`（`[1]`）；窗口期后仍可能被脚本 w025 覆盖 |
| `13356…` | 13436… | — | — |
| `13436+16i`（i=0..5） | 13516+16i | 6×16B | 「第二组」每机 4 dword：`[0]`(击杀/得分源)、`[1]`、`[2]`、`[3]`(本场得分源)。`sub_417170` 的 5 条记录回写循环按 `i=0..4` 用 `A[i]=ctx+13448+16i` → 见 §5 |
| `13448+16i` | 13528+16i | 5×4B 步长 16 | `A[i]`：i=0..4 → 记录 `[i].dword9`(本场) 与 `dword10 += A[i]`（累计得分） |
| `13436+16i` | 13516+16i | 同上 | `B[i]`：i=0..4 → 记录 `[i].dword11 += B[i]`（累积击坠） |
| `13492`（0x34B4） | 13572 | 4B | **行数**（VM 分支写 7；`sub_42E920` 读；victory 读它作 ΣarrC 的条数） |
| `13496..13524`（0x34B8..0x34D4） | 13576..13604 | **arrA[8]** | 「行是否显示/上限」；`arrA[i]==0` → 整行画「—」；`arrB[i]==arrA[i]` 的判据 |
| `13528..13556`（0x34D8..0x34F4） | 13608..13636 | **arrB[8]** | 样式/状态索引；真实档里与 arrA 同量级（未证） |
| `13560..13588`（0x34F8..0x3514） | 13640..13668 | **arrC[8]** | **击坠数**（2 位） |
| `13592..13620`（0x3518..0x3534） | 13672..13700 | **arrD[8]** | **战斗评价**（6 位） |
| `13624..13652`（0x3538..0x3554） | 13704..13732 | **arrE[8]** | **额外得分**（6 位） |
| `13656..13684`（0x3558..0x3574） | 13736..13764 | **arrF[8]** | **得分**（6 位） |
| `13688..13716` | 13768..13796 | 8×4B | **单位创建计数**（`arrA` 的初值来源）：`sub_431D80` 工厂尾部（伪 C 37822-37846，**来自 combat 交叉**）对每个 new 成功的对象按类型码 `v=rec+10` 分桶：`(v&0xF000)==0x1000 && (v&0xF00)==0 && (v&0xF)<=5 && (v&0xF0)<=0x40` → `++ctx[13688+4*(v&0xF)]`，否则 `++ctx[13712]`（=index 6 其他）；两种都 `++ctx[13336]`（总创建数）。`sub_447710` 50734 把它拷进 `arrA[0..7]`；`sub_4441B0` 48432 清 0；`sub_417170` 抄 `ctx+13336` 进 `P+0x27C[11]` |

> 备注：`ctx+13472..13488` ５个 dword 在 `sub_417170` 里被抄进 `P+0x27C[12..16]`（伪 C 18290-18296），随后脚本 w113..w117 会重写它们；它们是引擎侧「上一场某 5 个标量」的落点，语义未证（C）。

---

## 2. A —— `P+0x27C`（92B）：字段布局、写点、读点、存档恢复

### 2.1 布局（A：伪 C `sub_417170` 18262-18313 + `sub_419B10` 20332-20338 + `SaveMirror::apply_write`）

| dword | 偏移 | 谁写 | 谁读 | 含义 |
|---:|---:|---|---|---|
| 0 | +0x00=636 | `sub_41E490`（w024，差值识别） | 脚本 w024 | 脚本变量镜像（`blob_u32(0)`） |
| 1 | +0x04=640 | w025；victory 分支写 `ctx+13352`（=组0.+12） | 脚本 w025 | 脚本镜像（victory 值可能被随后脚本覆盖） |
| 2 | +0x08=644 | w026；victory 写 `ctx+13468`（=二组 i=2 的 `[0]`） | 脚本 w026 | 同上 |
| 3..10 | +0x0C..+0x30 | w103..w110；victory 写 `ctx+13304..13332` | 脚本 w103..w110 | 脚本镜像（8 个） |
| 11 | +0x2C=680 | w111；victory 写 `ctx+13336`（计数） | 脚本 w111 | 同上 |
| 12..16 | +0x30..+0x40 | w112..w116；victory 写 `ctx+13472..13488` | 脚本 w112..w116 | 同上 |
| 17,18 | +0x44,+0x48 | 无（新档 0） | — | 恒 0（本次 24 档全 0） |
| **19** | **+0x4C = 712** | **victory：`+= ctx+13352`** | `sub_419B10`（`P+712`→`a1[55]`/`a1[6]`）；`4194E0` 的 TOTAL 第 6 列 | **TOTAL「累计得分」的基数**（累加） |
| **20** | **+0x50 = 716** | **victory：`+= ctx+13468`** | 结果代码不读 | 未证（C）；累加 |
| **21** | **+0x54 = 720** | **victory：`+= ctx+13560`（=arrC[0]，艾尔西欧鲁的击坠）** | `sub_419B10`（`P+720`→`a1[54]`/`a1[5]`）；TOTAL 第 5 列 | **TOTAL「累积击坠」的基数**（累加） |
| **22** | **+0x58 = 724** | **victory：`+= Σ_{k<count} ctx[13560+4k]`（全部 arrC）** | 结果代码不读 | 未证（C）；累加 |
| — | +0x5C=728 | 不在 92B 内 | — | `P+0x2D8` 单独 4B |

**victory 分支精确写法**（`sub_417170` 伪 C 18257-18313；`v74` 是 `P+0x27C` 的 92B 副本）：
```c
v74[1] = *(slg+13432);  v74[19] += *(slg+13432);      // 712
v74[2] = *(slg+13548);  v74[20] += *(slg+13548);      // 716
v74[21] += *(slg+13640);                              // 720 += arrC[0]
if (*(slg+13572)) for (k=0..count-1) v74[22] += *(slg+13640+4k);   // 724 += ΣarrC
v74[3..11]  = *(slg+13384..13416);                    // 9 dword
v74[12..16] = *(slg+13552..13568);                    // 5 dword
qmemcpy(P+0x27C, v74, 0x5C);
```
（`slg` 坐标；`slg+13432 = ctx+13352` 等。asm 对应：`0x41767A mov eax,[ebx+0x3478]`…`0x4176AF lea eax,[ebx+0x3548]`…`0x4176F3 mov eax,[ebx+0x3448]`…`0x4177A1 lea ebp,[ebx+0x3488]`…）

### 2.2 `slg::Init` 是否清理/初始化它 —— **否**

- `slg::Init`（`0x416760`）对 `P+0x27C` **零次读、零次写**（全文搜 `636` 只命中 `17887/18262/18322/…` 等 Update/其他函数；Init 里没有 `+636`）。
- `slg` ctor `0x4164D0` → `sub_42D630(ctx)`：`memset(ctx+13304, 0, 0xBC)`（伪 C 34886；asm `0x42D7A7 mov ecx,0x2f; 0x42D7AE lea edi,[edx+0x33f8]; 0x42D7BA rep stosd`）只清 `ctx+13304..13491`（slg+13384..13571）。**`ctx+13492`（行数）及 `arrA..arrF` 不在清零范围**；其初值由 VM 分支（§3.4）与其它初始化路径负责（后者未逐条锁定，见 §10）。
- 所以 `slg::Init` 既不读也不清 `P+0x27C`；它只在战斗结束（`Update`）才碰。

### 2.3 与 `#30..#37` / `#200..#230` 的关系

- `mp*.tbl` STAGE `#30/#31/#36/#37` 是**胜负条件文本**（`_tmp/survey-battle-mode/victory_lines.txt`；例 mp01_1_1 `#30=·全歼敌军舰队 #36=·塔克特舰被破坏 #37=·时间耗尽`），`#200..#230` 是胜负条件**位掩码**（`sub_447710` 的 STAGE 装载段把 `#200..#230` 写进 `ctx+7508` 位掩码/`ctx+7512…` 句柄/阈值 `ctx+12` 等，**来自 combat**，伪 C 50390-50540）。
- `P+0x27C` **不存**任何胜负条件/文本/位掩码：它只存 §2.1 的累加器 + 脚本镜像。`#30..#37` 文本由 slg_result/ADV 自己按 STAGE 表显示（`#30..#37` 的文本与 `ctx+7508` 掩码挂钩是 combat 线；本次未读该显示代码）。**两者唯一交点**：victory 分支（`ctx+12764≠0`）才写 `P+0x27C`；失败（`ctx+12684==0`）走 `{17,1,1,0}`，**不写**。

### 2.4 存档/读档后是否恢复 —— **恢复（92B 原样）**

- SAVE `sub_415CB0`（伪 C 17132-17134）：`*(WORD*)(rec+0x208)=*(WORD*)(P+0x278)`、`BYTE rec+0x20A`、`qmemcpy(rec+0x20C, P+0x27C, 0x5C)`；`sub_41BC30` 写 GAP0 trailer：`version=3`，`word/byte`（时钟），`u32 92`，92B blob（伪 C 22105-22113）。
- LOAD `sub_415B00`（伪 C 17000-17004）：`qmemcpy(P+0x27C, rec+…, 0x5C)`（asm `0x415B7E mov ecx,0x17; … 0x415B8F rep movsd` → `P+0x27C`）。
- 真实档：`fmt_save::ProgressTrailer` 反解 22/22 = 6 条；`ga08` 的 blob（dword）=
  `[0,0,461630,900,557,494000,0,0,0,0,0,0,80000,80000,1,0,0,0,0,13764,2059542,2,157]`
  → `dword19(+712)=13764`、`dword20=2059542`、`dword21(+720)=2`、`dword22=157`；`ga09` 同 blob 的 `[19..22]`=`[13764,2059542,2,157]`（加载后再存）。
  `ga01`（初始档）blob 全 0。
- 结论：**`P+0x27C` 是「每档全局累计」**，随存档往返；`ga09` 证明 `dword19..22` 在 load→save 后保持。

---

## 3. B + C —— `P+0x2DC`（48B×N vector）、`sub_419B10` 与 `0x419C75..0x419CB2` 终核

### 3.1 `P+0x2DC` 是什么

- 是 `std::vector<Entry>`（MSVC：`begin`@`P+732`、`end`@`P+736`、`cap`@`P+740`）。元素 = **48 B = 12 dword**（`sub_419B10` 20370-20377：`v16 += 48`；`sub_417170` 18324-18340 同样 `/48`；`sub_4161D0` 17381 `(a2[2]-v3)/48`；`sub_41BC30` 22084）。
- **不是 5 条**：真实 22 档 trailer 长度全是 `399 = 111 + 48×6` → `count=6`，逐个反解 6 条×12 dword 全部成功（`parse_saves.py`）。第 6 条（index 5）在 24 个档案里**恒全 0**。结果画面只取 `min(count,5)`（`sub_419B10` 20343-20363：`cmp edx,5; jge → edi=5`；循环 `i<5`），映射到**行 1..5**。
- `slg::Init`（`0x416760`）**读它**：若 `P+732 != 0 && count > 4`（>4 条）→ 把 `entry[i].dword7` clamp 到 `[-2,2]` → `slg+14748+4i`；`entry[i].dword1` clamp 到 `[0,20]` → `slg+14780+4i`；`i < count`（实际 `count=6`，但两个数组各 5 个位置 → 只存前 5 条；Init 的循环边界被 IDA 打散，见伪 C 17887-17941）。随后 `slg+14696 = slg+14748`、`slg+14700 = slg+14780`、`slg+14704 = 5`、`slg+14708 = app+12`、`slg+14716 = -1`（伪 C 17978-17981 附近；asm `0x416DF1..0x416E26`）。
  - **`dword7` → `slg+14748`（5 个）与 `dword1` → `slg+14780`（5 个）的读者本次没找到**（asm 全量搜 `0x394c..0x398c`；只有 Init 写指针、`sub_44C620`/`sub_4430D0` 碰 loader 结构；combat 也确认在 `sub_42E920/45F5A0/47EAA0/4841C0` 没见读）→ **待查（这次不假装知道）**。
- `slg::Init` **不**初始化/清零它（只读）。

### 3.2 每条 48B 的字段（A：`SaveMirror::apply_write` 1337-1359 的 `sub_41E490` 规则 + `sub_417170` 18313-18340 + 真档 dump）

| dword | 偏移 | ADV 脚本变量（`sub_41E490`） | SLG 战斗侧 | 真档样例 ga08（组 0..4 / 组 5） |
|---:|---:|---|---|---|
| 0 | +0x00 | 组 g 的 j=0（w027+11g…）直接写 | — | 1,0,1,1,1 / 0 |
| 1 | +0x04 | j=2：`r[1]=a3` 且 `r[3] += (a3−old r[1])` | Init 读→clamp[0,20]→slg+14780 | 4,4,9,7,6 / 0 |
| 2 | +0x08 | j=1 直接写 | — | 0,0,0,0,0 / 0 |
| 3 | +0x0C | j=2 的累加器 / j=3 直接写 | — | 0,0,0,0,0 / 0（ga09：1,1,3,1,1） |
| 4 | +0x10 | j=5：`r[4]=a3` 且 `r[6] += (a3−old r[4])` | — | 63,44,72,55,55 / 0 |
| 5 | +0x14 | j=4 直接写 | — | 80,80,80,80,80 / 0 |
| 6 | +0x18 | j=5 的累加器 / j=6 直接写 | — | 88,65,107,79,84 / 0 |
| 7 | +0x1C | j=7 直接写 | Init 读→clamp[-2,2]→slg+14748 | 1,1,2,1,1 / 0 |
| 8 | +0x20 | **无变量映射** | 无写者（24 档全 0） | 0,0,0,0,0 / 0 |
| **9** | **+0x24** | j=8（w035+11g…）直接写 | **victory：`= A[i]`（本场得分）** | 73126,86467,224946,70012,7079 / 0 |
| **10** | **+0x28** | j=9（w036+…）直接写 | **victory：`+= A[i]`**；结果行 col5「累计得分」 | 387606,321746,927402,301000,108024 / 0 |
| **11** | **+0x2C** | j=10（w037+…）直接写 | **victory：`+= B[i]`**；结果行 col4「累积击坠」 | 28,20,64,19,7 / 0 |

- 变量→组：`w027..w037→组0`、`w038..w048→组1`、`w049..w059→组2`、`w060..w070→组3`、`w071..w081→组4`、`w082..w088→组5`；`w089..w095→组6` 原版只写 `g<count`（6 条）故丢弃（`SaveMirror` 同）。
- **所以「前 36 B」= dword0..8**：其中 **dword0..7 是 8 个脚本变量槽（按上表 j=0..7 的映射，含两个差值累加器）**，dword8 无写者恒 0。**不是** 被冻结的单位/评价结构。战斗侧只回写 dword9..11（外加 Init 只读 dword1/dword7）。
- 真档默认（`ga01`，新档）：组 0..4 = `[0,0,100,0,0,80,0,0,0,0,0,0]`，奇数组 `dword3=-2`；组 5 全 0。→ `[2]=100`、`[5]=80` 是脚本变量初值（不是战斗写）。
- **victory 回写的是哪 5 条**：`i=0..4` → 记录 0..4（脚本变量组 0..4；结果表行 1..5）；记录 5 不改。`A[i]`=本场该组得分、`B[i]`=本场该组击坠（来源 `ctx+13448+16i` / `ctx+13436+16i`，写者本次未在 asm 直接寻址里找到 → **待查**；不是 `sub_435840` 写的四个 arr）。
- **消费者**（全伪 C 搜 `P+732` 读点清点）：① 结果画面 `sub_4194E0→419B10`（只用 [10]/[11] + 累加）；② 后续 ADV 脚本通过 `w027..w095` 读写（`sub_41E490`；`rt-vm` 已在 `SaveMirror` 同步）；③ 存档 trailer（下一节）与 LOAD（`sub_415B00` 17030）；④ **SAVELOAD 画面** `sub_413680`（15391-15490）与 `sub_40FC60`（12488）：`sub_413680` 对每条记录用 `(11*dword4−1)/max(1,dword5)` 算 0..10 的槽位量条、并把 `dword0+2` 当名字/头像索引交给 `CIdxRead::GetIntFromIdx` 做 `wsprintfA`（= 存读档界面的角色一览，`dword4/dword5` 是当前/上限量，`dword0` 是角色/站位号；`dword5=80` 真实档恒定）；⑤ `sub_4050A0`（3528）按 `v9` 取第 `v9` 条记录首字（通用字段读取）。**没有直接证据**表明结果画面读 [0..8] 或 [9]。

### 3.3 `0x419C75..0x419CB2` 逐条终核（A：`_tmp/.../dis_419b10_full.txt` 第 100-131 行）

上下文：前面 `0x419C5D..0x419C72` 是第二循环开头（`edx=0`; `eax=ecx+0x30`; `ebx=[esi+0x2dc]`; `edx+=0x30`; `eax+=0x1c`; `ebx=[edx+ebx-8]`→`entry+0x28`; `[eax-0x18]=ebx`）。以下每条：

| VA | 指令 | 含义 |
|---|---|---|
| `00419C75` | `mov ebx, [esi+0x2dc]` | 重载 vector begin（刚被上一行的 ebx 覆盖） |
| `00419C7B` | `mov ebx, [edx+ebx-4]` | `entry+0x30j+0x2C`（dword11）→ `B_i`（累积击坠源） |
| `00419C7F` | `mov [eax-0x1c], ebx` | 存到 AoS 行 `(1+j)` 的 dword5 → **col4 累积击坠**（`eax=ecx+0x30+0x1c(j+1)`，`eax-0x1c = ecx+0x30+0x1c·j` = 行 1+j 的 dword5） |
| `00419C82` | `mov ebx, [eax-0x18]` | 取刚写入的 dword6（上一轮 `entry+0x28`，= `A_i`） |
| `00419C85` | `mov ebp, [ecx+0xdc]` | `a1[55]`（= `P+712` + 已累加的 ΣA） |
| `00419C8B` | `add ebp, ebx` | `+= A_i` |
| `00419C8D` | `mov [ecx+0xdc], ebp` | 写回 `a1[55]` → TOTAL「累计得分」 |
| `00419C93` | `mov ebx, [eax-0x1c]` | 取 `B_i`（dword5） |
| `00419C96` | `mov ebp, [ecx+0xd8]` | `a1[54]`（= `P+720` + 已累加的 ΣB） |
| `00419C9C` | `add ebp, ebx` | `+= B_i` |
| `00419C9E` | `dec edi` | 计数（`min(count,5)`） |
| `00419C9F` | `mov [ecx+0xd8], ebp` | 写回 `a1[54]` → TOTAL「累积击坠」 |
| `00419CA5` | `jne 0x419C62` | 回第二循环头 |
| `00419CA7..00419CAA` | `pop edi; pop esi; pop ebp; pop ebx` | 恢复 |
| `00419CAB` | `add esp, 0xc4` | 平栈 |
| `00419CB1` | `ret` | 返回 |
| `00419CB2` | `nop` | 填充 |

- **无取整、无缩放、无移位**：`419B10` 全程只有 dword 搬运/比较/加法；位数字宽（2/6/6/6/3/7）和 `10^n−1` 上限钳位都在 **`sub_4194E0`**（20247-20256 与 20197-20210）。`arrX[7]` 只被搬运不被读。
- **`arrX[7]`（第 8 个 dword）消费者**：`419B10` 只对 `i<a2−1`（`a2=8` ⇒ i=0..6）读 `arrA..arrF[i]`（`419B46 lea esi,[eax-1]`；`419B56 mov edi,esi`，`a2` 只由 `4194E0@20159` 传 8）。`arrX[7]`（ctx `0x34D4/0x34F4/0x3514/0x3534/0x3554/0x3574`，slg `13604/13636/13668/13700/13732/13764`）：
  - 全 `.asm` 字面位移搜索：仅 `sub_417170 0x41774F mov ecx,[ebx+0x34f4]` 命中，但那是 **slg 基址**（= slg+13556，victory 的 `v74[13]`），**不是** ctx 的 arrB[7]。
  - 伪 C 全文搜 `13604|13636|13668|13700|13732|13764` = 无命中。
  - **结论：无消费者**（搜索范围 = 整个 `GA_chs_window.exe` capstone 对齐 asm 的字面位移 + IDA 伪 C；未排除「经指针/索引间接访问」，但 419B10/4194E0/42E920 的循环都明确止于 6/7 条）。写入侧也不见字面写（同样可能经指针）。
- **行数上限/裁剪**：`a2=8` ⇒ 输出固定 7 行（0..6）+ 合计槽（`a1[49]=0`、`a1[50..53]=ΣarrC..F`、`a1[54]/[55]`）。`P+0xCC98` 的 `dword0`（行数）由 `slg+13572` 在 victory 时写（VM 写 7）；`4194E0` 的显示循环 `v14 < v49[0]`：若行数 <7 则只显示前 n 行，TOTAL 行数值取 `B[7n...]`（即合计槽）——正常恒 7。`419B10` 不读 `dword0`，不裁剪；**7 行含 TOTAL？** 不含：SoA 是 7 类别行；TOTAL 是 `419B10` 的合计槽 + `4194E0` 单独画（`Result.tbl` 的 `TOTAL` 键 `{207,368}…`）。

### 3.4 `arrA..arrF` 的初值与四个字的最终定义

- 初值（A，`sub_447710` 伪 C 50731-50742）：`**(_DWORD**)(this+4884) = 7`（`this+4884` = VM ctx 存的 `&ctx+13492`，来自 `sub_4430D0` 48100 `this[1221] = a2 + 13492`）；随后 `v67=36..64` 步 4：
  - `arrA[i] = *(ctx+13688+4i)`（i=0..7）—— `ctx+13688..13712` 是 §1.2 的「**本关该类单位创建计数**（0..5 类 / 其他=index 6）」，由 `sub_431D80` 工厂尾部自增（**来自 combat 交叉**；即 `arrA[i]` = 本关该类对象被创建的数量，`arrA[i]==0` ⇒ 本关没这类单位 ⇒ 该行画「—」）。源数组在 `sub_4441B0` 48432 附近清 0；
  - `arrB[i] = arrC[i] = arrD[i] = arrE[i] = arrF[i] = 0`。
  - 该分支是 SLG 脚本 VM（`sub_447710`，context ctor `sub_4430D0`）的一个 opcode；`sub_4430D0` 还把 `&ctx+0x34B4`(count) 存到 VM `[+0x1314]`、`&ctx+0x13304` 存到 `[+0x11C8]`（asm `0x4438AC/0x4438B2/0x4438BE/0x4438CA`）。**`arrB` 的语义仍未证**（combat 线也没找到写者）；只有用法（样式 0/1/2）是 A。
  - 注意：combat 指出 `sub_431D80` 数的是**被创建的单位对象**（含敌/我方舰船，值取自 UN 记录类型码），**不是击坠**；击坠数在 `arrC`（`sub_435840` 的 `unit[1096]`）。
- **六个字的定义（A，`sub_435840` 伪 C 40105-40152；`this`=ctx）**：
  ```
  v6 = unit[430]&0xF; if (unit[430]&0xF000)!=0x1000 → skip (只处理 0x1000 类)
  if ((unit[430]&0xF00)!=0 || v6>5 || (unit[430]&0xF0)>0x40) v6 = 6;     // 其他
  arrC[v6] += unit[1096];                                                // 击坠数
  v8 = max(0, (int)((unit[1100] - unit[1104]) * float[ctx+13300]));      // 战斗评价
  v9 = unit[1108] + 1000*unit[1096];                                     // 额外得分
  arrD[v6] += v8;  arrE[v6] += v9;  arrF[v6] += v8 + v9;                 // 得分=评价+额外
  ```
  `sub_435840` 的入口是根据 `sub_43B940(...)` 取得单位表槽位（`*(ctx+496)+4*idx`，`*(ctx+500)` 做代际校验）；遍历链表 `*(BYTE*)(v4+12)<=0x7F`（伪 C 40124）。
- 另一佐证（A）：`sub_42E920` 伪 C 36545-36553 把 `ctx+13560..13584`（7 个 dword，即 arrC[0..6]）求和记为总击坠，与 `ctx+12` 比较；combat 指出这是条件码 3（全歼）的判定输入。
- **`arrA/arrB/arrC..arrF[7]`** 的写入/语义见 §3.3/本节；`arrA[i]==0` 行画「—」见 §4。

---

## 4. C/D —— 结果画面如何读 SoA（`sub_4194E0`、`Result.tbl`、字宽、字符样式）

（排版细节若与另一代理重叠，本节只写**数据契约**。）

- `slg_result::Init`（`0x418F40`，伪 C 19764-19983）：`this+32 = sub_4188F0(app, cgman, idxread)`（0xA4 B 的数字字型对象；含 3 套样式、每套 44B 步长的字宽表 `*(v12+44*style+8)`）；随后 `sub_4194E0(this)` 填内容；`*(app+8)=3`（stage）。
- `sub_4194E0(this)`（伪 C 20041-20258）：
  1. `v49[49] = memcpy(app+776+52376, 196)`（整块 `P+0xCC98`）。
  2. 行对象数组 `this+28` 按 `v8 = v49[0]+1` 行（行 + TOTAL）增长（每行 124B；`sub_419F70` 只是 vector 扩容/拷贝）。
  3. `Numerator` 清零（B[1..6], B[8..13]… 的数值区；8 组×7）。
  4. `sub_419B10(v47, 8, app)` → 7 行 AoS + 合计槽（§3.3）。
  5. 对 `i=0..v49[0]-1`：`this+16` 打开的 CIdxRead **RESULT 段**按 `impl_GetStrFromIdx(i)` 取第 i 行的坐标串（`Result.tbl` 的 `RESULT #i` = `{207,y}{260,y}…`），`sub_419AE0` 解析（`sscanf "{%03d,%03d}"`）；`if (v49[1+i])`（= `P+0xCC98+4+4i` = **arrA[i]**）非 0 → 画六列，否则六列全画「—」（`sub_419480`）。
     - 六列位置/字宽：`+4/2 位`（击坠数）、`+12/6`（战斗评价）、`+36/6`（额外得分）、`+60/6`（得分）、`+84/3`（累积击坠）、`+96/7`（累计得分）；值分别 `v15[1..6]`；字型样式 = `*v15`（status）。`sub_4193A0`：值 <0 也画「—」；否则从右向左逐位取数字 sprite（`sub_418AB0(digit, style)`）。
  6. TOTAL：取 `Result.tbl` 的 `TOTAL` 坐标（`{207,368}…`），值 `= min(10^n−1, B[7n+k])`：c0←`B[7n+1]`、c1←`B[7n+2]`、c2←`B[7n+3]`、c3←`B[7n+4]`（`Numerator[v31+k]` 与 `v47[7n+…]` 同址；`n=v49[0]=7` → `B[50..53]`=ΣarrC..arrF）；c4←`B[7n+5]`=`a1[54]`=`P+720`+Σdword11；c5←`B[7n+6]`=`a1[55]`=`P+712`+Σdword10；TOTAL 的样式 = `B[7n]`=`a1[49]`=0。**TOTAL 行不钳位下界（值可负 → 画「—」）**。
- `Result.tbl`（`_tmp/survey-battle-mode/Result_tbl.dump.txt`）：`RESULT #0..#6` = 7 行坐标（y=125,157,189,221,253,285,317，x=207/260/330/400/489/542），`TOTAL`=`{207,368}…`；`PATH=dat\gadat032.pak+`、`RESULT=pqscr00.rat`(ppscr00.rat)、`NUM_R/NUM_S/NUM_Y=ppnumr%s.t32…`、`HYPHEN=pphyp.t32`。这些是 `ppscr00.rat` 的行标签底图 + 数字字型表。
- `ppscr00.rat`（`_tmp/survey-battle-mode/ppscr00.frame70.txt`）：7 对象，`obj1=ppbtn.t32 buttonID=350 center=(60,18)`；主 rat 淡出由 `SetEffect(2)` 驱动；截图 `ppshot/ppscr00_table_x2.png` 表头 ≈ 击坠数/战斗评价/额外得分/得 分/累积击坠/累计得分。
- **行 → 角色**：行 0..6 = 艾尔西欧鲁 / 幸运星 / 功夫战机 / 戏法大师 / 快感扳机 / 收获者 / 其他（`ppscr00` 底图第二列英文 ALSIOR / LUCKY STAR / KUNG-FU FIGHTER / TRICK MASTER / HAPPY TRIGGER / HARVESTER / OTHER UNITS；`ppscr00_table_x2.png`）。`sub_435840` 的分类 `v6` 0..5 与这 7 行同索引；行标签本身不来自 Result.tbl。

### 4.1 `slg_result` 的 ESC / 按钮 350 退出路径（A）

- `sub_419F20`（OnKeyDown，伪 C 20496-20515）：`a2==27(ESC)` 且 `this[5]&1`（已显示过）→ 清该位、`sub_4055B0(2)`、`PostMessageA(hwnd, 0x48AB, 0x15E=350, 0)`。
- `sub_419E20`（OnMsg，伪 C 20473-20532）：`18603 && a3==350` → `CGMan::SetEffect(mainRat, 2, 0,0,0)` + 对每行 `sub_419CC0(this,i,0)`（隐藏）；`18501 && a3==this+24 && !IsShow(mainRat)` → `sub_40B210(1,1,0)`（写 `{1,1,1,0}` 请求）。
- 下一帧 `sub_404B20` → `sub_405C70` case 1 → ADV 节点。`sub_418F40` 两次 `PlaySysSE` 等细节不在此展开。

---

## 5. D —— `slg.this+13384..13736` 的写点清点（`ctx` 坐标 = slg−80）

> 全量 asm 字面扫描（`scan_result_offsets_all.py`，范围 `0x33F0..0x35B0` ∧ `0x3440..0x35B0`，输出 `scan_result_offsets_all.txt`）+ 伪 C 搜 `133xx..137xx`。**`this` 是谁要按函数看**：`sub_417170` 用 slg 基址；`sub_42E920/435840/431D80/…` 用 ctx 基址。

| 写者（函数） | 何时 | 写哪里（ctx 坐标） | 写什么 |
|---|---|---|---|
| `sub_42D630`（slg ctor 末） | 建 slg 时 | `ctx+13304..13491`（`memset 0xBC`） | 清 0（slg+13384..13571） |
| `sub_42E920`（每帧步进） | 每帧 | `ctx+13312+4n`（slg 13392..）、`ctx+13336`（slg 13416）、`ctx+13468`（slg 13548，`+= 组n.+12`）、`ctx+13472/13476`、`ctx+13480..13488` | 状态位/计数；victory 用的 `ctx+13468` 累加；见伪 C 36290-36336 |
| `sub_435840`（结算） | victory 结算 | `arrC/D/E/F[v6]`（`ctx+13560/+13592/+13624/+13656` +=） | §3.4 |
| `sub_447710`（SLG 脚本 VM 分支，伪 C 50731-50742） | 战斗脚本某 opcode | `ctx+13492`（count=7）；`arrA[0..7]←ctx+13688..`；`arrB..arrF[0..7]=0` | 初值 |
| `sub_4441B0`（SLG 脚本 VM 另一分支，伪 C 48424-48435） | 战斗脚本某 opcode | `ctx+13684..13712`（源数组清 0） | — |
| `sub_417170`（slg::Update victory 分支） | 战斗结束 | **只读** `slg+13384..13416, 13432, 13548..13568, 13572, 13640..13768`；写 `P+0x27C`/`P+0x2DC`/`P+0xCC98` | §2/§5.1 |
| `sub_417170`（asy 18348-18366） | victory | 读 `slg+13572, 13576..13604, 13608..13636, 13640..13668, 13672..13700, 13704..13732, 13736..13768` → 写 `P+0xCC98` | 见 §5.1 |

**`slg+13384..13736` 区间内的写点（按 slg 坐标）**：只有 `slg::Update` 的 victory 分支不写这些（是读）；写它们的是上面列出的 ctx 侧函数。换算：`slg+13384..13416` = `ctx+13304..13336`（`sub_42D630` 清零；`sub_42E920` 写 8 个状态+计数）；`slg+13392..13412` 状态位；`slg+13416` 计数；`slg+13432`、`slg+13548..13568` 由 `sub_42E920`/VM 写；`slg+13572..13768` 由 VM 初值 + `sub_435840` 累加。**这次没有发现 `sub_417170` 之外的 slg 代码写 `slg+13572/13576/13608`**（它们只被 VM 间接写，及 `sub_435840` 写 arrC..F）。

### 5.1 victory 分支对 `P+0xCC98` 的整块写（伪 C 18343-18366）

```
v60 = (DWORD*)(slg + 13608);              // = arrB[0]
v76[0] = *(slg + 13572);                  // 行数
for k in 0..7:
   v76[1+k]  = *(slg + 13576 + 4k);       // arrA
   v76[9+k]  = *(slg + 13608 + 4k);       // arrB
   v76[17+k] = *(slg + 13640 + 4k);       // arrC
   v76[25+k] = *(slg + 13672 + 4k);       // arrD
   v76[33+k] = *(slg + 13704 + 4k);       // arrE
   v76[41+k] = *(slg + 13736 + 4k);       // arrF
qmemcpy(P + 52376, v76, 0xC4);            // P+0xCC98
```
- 196 = 4 + 6×32（每数组 8 dword；`0x04/0x24/0x44/0x64/0x84/0xA4`）。
- **这一块在 victory 分支里无条件写**（在 `ctx+12708` 分 type 3/1 之前）→ 即使 `mp01_1_1` 直接回 ADV，`P+0xCC98` 也已更新。

---

## 6. F —— 战斗中存读档允许性 + `P` 与 live 战斗状态

### 6.1 原版战斗中有没有存/读档入口 —— **没有（按钮被禁用）；有暂停菜单**

1. **ESC**：`sub_417A60`（slg 键盘分派，伪 C 18643-18656）`case 27: result = sub_450180(this+20); if (!result) { v8=app+796; *v8=16; v8[1]=3; v8[2]=1; v8[3]=0; }` → 请求 `{16,3,1,payload=0}`（type 16 = menu）。
   - `sub_450180(ctx+20)`（伪 C 55399-55427）：`if (!this[3170]) return 1;`；若 `this[172]&0x100` 且单位有效 → 调其 vtable+60，返回 1；否则 `if (this[2213])` → `sub_45E810(...)`，返回 1；否则返回 0。⇒ 只有它返回 0 才开菜单（有单位处于某状态时 ESC 被吃掉；具体状态语义属 combat 线，未展开）。**ESC 并非无条件打开菜单**。
2. **菜单 Init** `sub_412840`（伪 C 14388-14562；type 16，ctor `0x412740`，vtable `0x4D3E84`，rat = `Menu.tbl MENU → pqscr00.rat`）：`this+16 |= payload & 7`；`EnableRatButton(cm, rat, 92, v24&1)`、`(91, (this+16>>1)&1)`、`(93, (this+16>>2)&1)`。⇒ **payload=0 → 92 存档 / 91 读档 / 93 设置全禁用**。只有 94（返回主界面）/95（关闭）未被禁用。⇒ **原版从战场 ESC 只能「关闭」或「返回主界面」，不能存档/读档/改设置**。
   - 对照：ADV ESC `{16,3,1,6|7}`（`sub_4290F0`）→ bit1/bit2 开（读档/设置），bit0（存档）=7 时才开；map ESC `{16,3,1,7}`（`sub_412290`）→ 全开（`menu.rs` 文档 80-86、`docs/158`）。**只有 SLG 的 payload 是 0**。
3. **没有别的入口**：全伪 C `sub_40B210`（写请求的唯一封装）的调用者 = `sub_407D10`(ALBUM)、`sub_40B330`、`sub_40E400/40E420`(eyecatch 按钮)、`sub_415F70`(SAVELOAD 屏)、`sub_416030`(SAVELOAD 屏 18501)、`sub_419E20`(slg_result 回 ADV)。`sub_412C00`（菜单按钮→`{12,…}/{13,…}`）唯一调用者 `sub_412D60`（菜单 OnMsg，`0x48AB`）。slg 侧（`0x4164D0..0x419F70`、`0x43B000..0x450500`）对 `app+796` 的写只有 `sub_417170`（3 种结果请求）与 `sub_417A60`（16/payload0）。**结论边界**：未逐条核 CGMan 按钮管理器对「禁用按钮点击」的门控（断言依赖 `EnableRatButton(…,0)` 的既有语义，见 docs/97）；未发现其它可写请求 12/13/14 的路径。
4. **SLG 自己的 OnMsg**（`0x4185E0`，伪 C 19229-19251）：仅当 `this[3686]` 等条件满足时 `sub_492D60(this[2655], a2,a3,a4)` 转发给战斗输入层；**不处理保存/读取**。

### 6.2 live 战斗状态是否进存档？

- `P` = `*(app+0x308)` = SaveData（全局进度）；**`slg`/`ctx` 本身不是 `P` 的成员**（slg 对象在堆上、单次战斗生命周期）。SLG 直接写 `P` 的只有 `sub_417170`（victory 分支）：`P+0x27C`、`P+0x2DC` 记录、`P+0xCC98`。
- SAVE（`sub_415CB0`，伪 C 17073-17152）：只从 `P` 取 —— `P+144`(28B)、`P+172`(0x1CC)、`P+632/634`(时钟)、**`P+636`(92B)**、**`P+728`(vector → `sub_4161D0`)**。**不碰 `P+0xCC98`，也不碰任何 `slg`/`ctx` 字段**。
- GAP0 `sub_41BC30`（伪 C 22083-22130）：记录后的 trailer = `u32 3` + 3B 时钟 + `u32 92` + 92B + `u32 count` + `u32 48` + `count×48B`；`count` 实际恒 6。→ **存档含 92B + 6×48B**。
- LOAD（`sub_415B00`，伪 C 17000-17050）：`P+144`、`P+172`(0x1CC)、`P+632/634`、`P+636`(92B)、`P+728` vector（按槽数与当前 vector 大小取小拷贝）；`memset(P+748, 0, 0xC9AC)` → 覆盖 `0x2EC..0xCC97`；**不碰 `P+0xCC98`**（既不读也不清）。`sub_417170` 的 `ctx` 字段一个都不落盘。
- ⇒ **`P+0x27C`、`P+0x2DC` 随存档写入/恢复；`P+0xCC98` 不写不回**。`ctx` 的 `arrA..arrF`/`count`/各组 16B 等是「当场算」的运行时状态，不在存档里。
- 若未来我方允许 SLG 中存读档（**原版没有**）：要让「读档后接着打」，需快照整个 `ctx`（单位表、链表、`arrA..F`/count、两组 16B、VM 状态、当前帧号、随机种子…）——**原版无此先例，M1 不做**；M1 只需保证：SLG 进行中不进 SAVE/LOAD（与 ESC→payload 0 同语义）、`P+0xCC98` 作为 runtime-only 不参与读档恢复。

### 6.3 我方现状对照（`P`/SaveData 的 Rust 镜像）

- `apps/desktop/src/modes/adv/progress.rs:33-42`：`SaveData { head28:[u32;7], record: ProgressRecord, trailer: ProgressTrailer, history: Vec<u8>(0xC9AC) }`；`SaveData::load_from`（73-82）四段恢复；`to_progress_save`（89-109）。
- `apps/desktop/src/adv_driver.rs:1183-1224`：`SaveMirror { head28, blob:[u8;92], trailer_records:[[u8;48];6], words_004_023:[u32;20], tail_u32:[u32;2], seen }`；`blob` 注释 = `SaveData+0x27C`；`trailer_records` = `sub_4161D0` 的 6×48B。
- `adv_driver.rs:1313-1383` `apply_write`：`w024..026→blob u32[0..2]`、`w103..118→blob u32[3..18]`、`w027..095→trailer_records`（组 0..5；组 6 丢弃）；`1461-1490` 反向绑定（`FIELDS=[0,2,1,3,5,4,6,7,9,10,11]`）。
- `progress.rs:174-205` `SaveMirror::apply_to`：写 `head28`、`unknown_146/16e`、`trailer.blob`、`trailer.records[0..6]`、`record.unknown_tail_u32`。
- `crates/fmt-save/src/gap0.rs:488-498` `ProgressTrailer { version, word, byte, blob:[u8;92], records: Vec<[u8;48]> }`；`ProgressSave::trailer()`（`gap0.rs:919`）；`after_record`（833）。
- **缺**：`P+0x27C[19..22]` 四个累加器 / `P+0x2DC[i][9..11]` 三字段目前在 Rust 只是 `SaveMirror::blob`/`trailer_records` 的字节（脚本变量写入会覆盖它们；SLG 的战斗回写需新增「按 u32 写 blob 偏移 76/80/84/88 + 记录 [9]/[10]/[11]」的 API，或直接用 `blob_u32/put_blob_u32`、`record_get/record_put`）。
- **完全没有**：`SaveData+0xCC98` 的 196B 运行时结果 SoA（`SaveData` 结构里无此字段；`SaveMirror` 无此字段）。

---

## 7. G —— `\Exit(2)` 驱动层接口契约（原版全链路 + M1 我方最小接线）

### 7.1 原版路径（A）

| 步 | 位置 | 行为 |
|---|---|---|
| 1 | `0x42363F` 起（`AdvScene::Update` case 15；`dis_42363f.txt`） | `cmp [ebp+0x134],ebx; je …`；`cmp byte [ebp+0xC],bl; jne …`；`eax=[ebp+0x214]; dec eax; cmp eax,4; ja default→ecx=1`；跳表 `0x4237A0`：`0x42365F`→ecx=5；**`0x423666`：`xor eax,eax; mov ecx,2; mov ax, word [ebp+0x25A4]`**；`0x423676`→ecx=6,payload=word；`0x423686`→ecx=8；default ecx=1, eax=0 |
| 2 | `0x423694..0x4236AF` | `edi = app+0x31C`；`edx=esi=1`；`[edi]=ecx; [edi+4]=1; [edi+8]=1; [edi+0xC]=eax` ⇒ `{type=2, sub=1, stage=1, payload=低16位[ebp+0x25A4]}` |
| 3 | `0x4236B2..0x4236BB` | `ecx=[ebp+0x20]; mov [ecx+8], 4`（ADV 节点状态=4：本节点不再取指） |
| 4 | 下一帧 `sub_404B20`（伪 C 3103-3114） | 若 `*(app+796)!=0`：拷 4 dword、清 0、`sub_405C70(app, v14)`；`sub_405C70` 返回 0 则 `app->vtable[148](dt)` 继续帧循环 |
| 5 | `sub_405C70`（伪 C 4064-4084） | `a2[1]==1` ⇒ 遍历 `*(app+784)` 节点链表：`v19=i[6]; if(v19)(**v19)(v19,1)` 调各节点**析构**，链表删除释放；`sub=2/3`（伪 C 4085-4095）不销毁、把请求四元组写进当前节点 `**((_DWORD**)app+196)+28`。随后新节点 `sub_403140(0x2C)`，拷贝 `v29 = node+8`：`*v29=*a2; v26[3]=a2[1]; v26[4]=a2[2]; v29[3]=a2[3]`（= `{type,sub,stage,payload}` 进 `node+8..+23`，`node+8` 是 Init 的 a2） |
| 6 | 伪 C 4120 附近 | `v31 = (*(vtable[1]))(v9, node+8)`（Init）；非 0 → `(*(vtable[0]))(v9,1)` 销毁节点并摘链 |
| 7 | 工厂 case 2（`0x405D2D` 区块） | `sub_403140(0x3ACC)` → `sub_4164D0(app)` ctor → `vtable[1]=0x416760` Init。`slg::Init` 读 `*(node+8+0xC)` = payload；`*(node+8+8)=4`（stage=4） |
| 8 | SLG 运行 | `slg::Update`（`0x417170`）：victory → 写 `P+0x27C/+0x2DC/+0xCC98` → 请求 `{3,1,1,0}` 或 `{1,1,1,0}`；失败 → `{17,1,1,0}`；设 `[a2+8]=4`/`…`（伪 C 18367-18372） |
| 9 | 下一帧 | 同 4-7：type 3 → `sub_403140(0x24)` → `sub_418E40` ctor → `0x418F40` Init；type 1 → ADV（`sub_42B620`，见 §7.2）；type 17 → gameover |
| 10 | slg_result 退出 | §4.1 → `sub_40B210(1,1,0)` → `{1,1,1,0}` → ADV |

**`payload` 是什么（B）**：`word [ebp+0x25A4]` 是 ADV 脚本 VM 的一个 16 位字段。docs/171 §1.4 已证 25/25 个 `\Exit(2)` 前同一块都写了 `w004 = <十进制>`；我方 `rt-vm` 把 `w004` 当 `[ebp+0x25A4]`（低 16 位）。⇒ M1 取 `vm.var("w004") & 0xFFFF` 作为关卡字（`w004` ↔ `[ebp+0x25A4]` 仍差最后一条指令的坐实，**B**）。

### 7.2 回 ADV 用哪个 SCN / `w101` 如何快照（A/B）

- SLG 结束的 `{1,1,1,0}` → ADV 节点 Init `0x42B730`：`payload==0`（或 payload≠0 但 var2 空）→ `sub_41C250` + `sub_422560`（→`sub_422700` 写 tail[452]=1，保留[456]）；`sub_41C250` 从快照恢复 `w004..w013` 并用 `head28[2]`（= `w101` 的 SaveData 镜像）查 `id.tbl` 得 SCN（`docs/158` §2.3、`docs/148`）。
- 所以「下一章」由 **`P+0x94`（head28[2]）** 决定 —— 这是 `\Exit(2)` 那帧的 `w101`（脚本在 `\Exit` 前写的）。在我方 `AdvDriver`：`jump_to_next_chapter()` 读的是活 `self.vm.var("w101")`（`adv_driver.rs:4026`）。因为 SLG 期间 ADV 不再取指，原则上活值仍是 Exit 帧值；但为与 `docs/134` 的「`\Exit(5)` 章号快照」同规矩、并防 `slg_result` 返回后任何 VM 写，**M1 建议在 `n==2` 返回前快照 `w101`**。

### 7.3 我方 M1 最小接线点（设计，不写代码；行号 = HEAD `7bf38df`）

**(a) `apps/desktop/src/adv_driver.rs`**

| 位置 | 现在 | M1 改法 |
|---|---|---|
| `exit_requests_next_chapter`（4582-4584） | `matches!(n, 2 \| 5)` | 改为只含 5；可另加 `pub const fn exit_requests_slg(n: u8) -> bool { n == 2 }`。注释表（4590 附近）同步：`n=2` 不再是「跳章」而是「移交 slg」 |
| `Action::Exit{n}`（2957-3136） | `n==1` 当场 `return Advance::Exit{1}`（3019-3022）；`n∈{2,5}` 置 `pending_chapter_jump=true` 后 `continue` 取指；`n==5` 当场 `reset_adv_node_state()+jump_to_next_chapter()` 并 `continue` | 新增 `if n == 2 { self.exit_next_script_snapshot = Some(self.vm.var("w101")); self.exit_slg_payload_snapshot = Some((self.vm.var("w004") & 0xFFFF) as u16); self.pending_exit = None; return Ok(Advance::Exit { n: 2 }); }`（照 `n==1` 的 3019-3022）。**不置** `pending_chapter_jump`、**不**跳章、**不** continue。`last_chapter_jump_n` 此刻不要写 `Some(2)`；等宿主打完调 `jump_to_next_chapter_from_snapshot()` 时再记 `Some(2)`（诊断语义不变：真正跳章才记） |
| `Action::Finished`（3138-3150） | `pending_chapter_jump` 时跳章 | 不动（`n==2` 不再走这条） |
| `AdvDriver` 字段（1679-1706） | `pending_chapter_jump`、`last_chapter_jump_n`、`exit_chapter_snapshot`（w098，n==5 用） | 新增 `exit_next_script_snapshot: Option<i64>`（`n==2` 的 `w101`）与 `exit_slg_payload_snapshot: Option<u16>`（`n==2` 的 `w004`，或直接带在 `Advance::Exit` 旁）；初始化 None；`reset_adv_node_state` 附近的清理：**不要**在 `jump` 前清（`jump_to_next_chapter` 之后清可）。加 `take_exit_next_script_snapshot()` / `take_exit_slg_payload_snapshot()` 访问器（仿 `take_exit_chapter_snapshot` 4239-4241） |
| `jump_to_next_chapter`（4021-4080） | 读 `self.vm.var("w101")` 找 `id.tbl` → `jump_to_script(file, &target)` | 拆出 `jump_to_chapter_number(&mut self, raw: i64)`；`jump_to_next_chapter()` 取活 `w101` 调它；新增 `jump_to_next_chapter_from_snapshot()` 用 `exit_next_script_snapshot.take()`。**注意**：`n==2` 时若把 `jump_to_next_chapter` 留到战斗后调，活 `w101` 仍可用，但快照路径更稳 |
| 测试（现有，须改/替换） | `exit_2_jumps_to_w101_chapter_like_exit_5`（5327）、`exit_2_reaches_w101_chapter_in_real_data`（5438）、`every_n_has_a_readable_meaning`（8120，8168 断言 `exit_requests_next_chapter(n)`） | 前两个改为：`\Exit(2)` 后 `advance()` 返回 `Exit{2}`、`state.finished==false`、`last_chapter_jump_n()==None`、VM 停在 `\Exit` 后一条（未预取尾巴）；新增「取快照后再 `jump_to_next_chapter_from_snapshot()` 成功进 w101 章」。`every_n_has_a_readable_meaning` 改判据集合（`n∈{2,5}` → 改为「会移交 director」），`exit_n_meaning(2)` 文案可保留。另 grep：`8454` 也用 `exit_requests_next_chapter`（测试断言）需同步 |

**(b) `apps/desktop/src/modes/adv/mod.rs`**（照 `map` 形状：字段 `1559-1568`、`map_gc`；`eyecatch` 1585-1590）

- `AdvScene` 新增：`slg: Option<crate::modes::slg::SlgScene>`、`slg_gc: Vec<SlgScene>`；`slg_result: Option<crate::modes::slg_result::SlgResultScene>`、`slg_result_gc: Vec<…>`（或让 `SlgScene` 自己持有 result 阶段/转成 `SlgResultScene`；M1 最小可先只 `slg`，结果画面作为它的第二个 phase）。构造 `new`（2627-2630 附近）加 `slg: None, slg_gc: Vec::new()`。
- `apply_advance` 的 `Exit` 分支（7596-7676）：在 `n==1` 分支后加 `if n == 2 { if self.start_slg() { return; } println!(…); self.advance(); return; }`。`start_slg()` 从 `driver.take_exit_slg_payload_snapshot()`（回退 `vm.var("w004") & 0xFFFF`）取关卡字 → `SlgScene::new(payload)` 挂上 → 清旧 ADV 呈现（`reset_presentation_for_new_adv_node()` 同款）→ `return true`。
- 闸门（tick/advance/sprites/handle/busy）：与 `map` 同址 --
  - `tick`：`if let Some(n) = self.slg.as_mut() { … }`，推进 SLG 帧；SLG 结束时按 §7.1 步 8 分流：`{3}`→把 `P+0xCC98` 的结果交给 `SlgResultScene`（或 SlgScene 进 result phase）；`{1}`→直接 `self.finish_slg_to_adv()`；`{17}`→gameover（M1 可先回退为提示/回标题）；`advance` 闸门（7405-7415 的 map 判断旁）`if self.slg.is_some() || self.slg_result.is_some() { return; }`；`busy`（7294）`return self.menu.is_open() || n.needs_tick()`；
  - `sprites`（7840-7870）：`slg` 在屏时只画 SLG 的 sprite（M1 占位可只画文字/表格，显式标注非 1:1）；`slg_result` 在屏时画 `ppscr00.rat` + 数字（可复用 `rt-rat-scene`）；
  - `handle`（4777-4830）：`slg` 在屏时所有输入归 SlgScene，不穿透 ADV；ESC：按原版仅「当 `sub_450180(ctx+20)` 返回 0」才开菜单，且打开的是**同一暂停菜单**但 payload 必须为 0（当前 Rust `menu.request_open()` 走的是 ADV 的 6/7 payload；M1 需让 `open_menu_from_slg()` 传 payload=0 → 三个按钮禁用；或 M1 先不接菜单）；
  - GC：`slg_gc` 在 `sprites()/release_gpu()` 里 drain（仿 7803/7821）、`Drop`/`reset` 处清空；
  - SLG → 回 ADV：`finish_slg_to_adv()`：`self.slg = None`（或移入 gc）→ `driver.jump_to_next_chapter_from_snapshot()` → `self.advance()` 取下一章首屏（与 `map` 选完事件的 `accept_map_selection` 同形）。
- `SaveMirror`：**不加字段**即可持久化（blob/trailer_records 已有）；需要新增的是「战斗回写」API（`blob_u32/put_blob_u32`、`record_get/record_put` 已有，`blob` 的 dword19..22 与记录 dword9..11 可直接写）与一个**运行时** `result_soa: [u32;49]`（196B，或 `[u8;196]`）——**不放进 `ProgressSave`/`SaveMirror` 的落盘字段**（原版不落盘）。M1 可把它放在 `AdvScene`（`slg_result_table: Option<[u32;49]>`）或 `SlgScene` 内，由 slg_result 读取。
- `SceneRequest`/`SceneKind`（`modes/router/request.rs:26-33`：只有 `kind/dialog/config`，无 `sub/stage/payload`）：**M1 不需要改**（SLG 作为 `AdvScene` 子场景，同 `map`/`eyecatch` 不走 host 的 `SceneRequest`）。若未来要让 SLG 走 `GamePhase`/`Overlay`，再给 `SceneRequest` 加 `sub/stage/payload`（影响 router/host 多处）。
- `Advance` 枚举（`adv_driver.rs:192-…`，`Exit{n}` 在 333-337）：**可不加新变体**（payload 走 `take_…snapshot()` 旁路）。若选加 `Advance::Slg{payload:u16}`，需改 `sweep.rs`（308 一带的 `Exit{n}` 匹配）、`adv/mod.rs`、所有 match —— 非最小。
- `SaveData`（`progress.rs:33-42`）：若要严格镜像 `P+0xCC98`，可加 `pub(crate) result_soa: [u32;49]`（**不进 `to_progress_save`/`load_from`/`apply_to`**，注释「原版不落盘、LOAD 不恢复」）；M1 更小可只放 `AdvScene`。

**(c) 对现有测试 / `--sweep` 的影响**

- `--sweep`（`modes/sweep.rs:229-314`）：`Advance::Exit{n}` 只计数然后继续 `advance()`。改了驱动后：`\Exit(2)` 第一次返回 `Exit{2}`（sweep 计数），下一次 `advance()` 从 `\Exit` 后一条继续（因为 driver 没 finished、没跳章）→ **尾巴照旧被扫完，结局计数不变**；唯一变化是 `last_chapter_jump_n` 不再因 n=2 置位（sweep 不读它）。若不想让 sweep 把 SLG 尾巴当 ADV 演，可另议（现状 `Exit(1)` 也是继续，保持一致即可）。
- `every_n_has_a_readable_meaning`（8164-8171）：`exit_requests_next_chapter(n)` 的取值集合断言要从 `{2,5}` 改成 `{5}`（或改判 `exit_requests_slg`）。
- `Exit(2)` 的真实数据测试（5327/5438）：现在断言「跳 w101 章」——必须改成「产出 Exit{2}+快照+未跳」+ 新增「快照跳章」正向用例。
- `behavior_evidence` 台账：本次只读，未动；实施时新增的 `InputEvent`/状态映射由维护者决定是否入账。
- M1 对 `mp01_1_1` 的特别提示（combat 交叉 + 本次复核）：`mp01_1_1.STAGE #26=OFF` → 原版胜利后 `ctx+12708==0` → 请求 `{1,1,1,0}`，**直接回 ADV、不显示 slg_result**；但 `P+0xCC98` 仍被写（§5.1）。要真看到结果画面：用 `mp01_2_1`（`#26=ON`，w004=0289 → w101=0107 → `ID_0107` 的 SCN）或临时按 `#26` 选择；`P+0x2DC` 的 6 条记录跨战场累计，只有 `#26=ON` 的战斗才能真正「把数字显示出来」。

---

## 8. H —— M1 最小数据契约建议（mp01_1_1「能打完→真实结果数字→回 ADV」）

1. **战斗结果写入 `P+0xCC98`（运行时，不存档）**：7 个类别行 + TOTAL 槽。最少字段：
   - `arrC[0..6]`（击坠数）、`arrD[0..6]`（战斗评价）、`arrE[0..6]`（额外得分）、`arrF[0..6]`（得分 = arrD+arrE）；`arrA[0..6]`（行启用/上限，`0` → 画「—」）、`arrB[0..6]`（样式）；`dword0 = 7`。
   - TOTAL 由 `sub_419B10` 现算（ΣarrC..arrF）＋ `P+712`/`P+720` + Σ记录 [10]/[11]；**M1 不必另存 TOTAL 行**，只要保存 196B 并按 §3/§4 的规则算。若只做 mp01_1_1（不显示结果画面），最小只需让 `arrC..F` 被填 + 写 `P+0xCC98` + 记录回写（供后续战斗/ADV 脚本读 w035..w037）。
2. **`P+0x2DC` 6 条记录（已在 `SaveMirror::trailer_records`）**：victory 只回写 i=0..4 的 `[9]=A[i]`、`[10]+=A[i]`、`[11]+=B[i]`（`A[i]=ctx+13448+16i`、`B[i]=ctx+13436+16i`）。M1 至少要能在打完时把 `record_put(i, 9/10/11, …)` 写进 SaveMirror（随下一次存盘进 trailer）。
3. **`P+0x27C`（已在 `SaveMirror::blob`）**：victory 写 `dword1,2`、`dword3..16`、`dword19..22`（§2.1）。关键：`+712`(dword19)「Σ本场总得分」、`+720`(dword21)「Σ本场艾尔西欧鲁击坠」供 TOTAL 用；`+716/+724` 也照写。M1 若不做结果画面，仍应写 `blob[19]+=A_total`、`blob[21]+=B_total` 以保持与原版一致的存档尾。
4. **已存在的对应字段**：`SaveMirror.blob[92]`（`adv_driver.rs:1187`）、`SaveMirror.trailer_records[[u8;48];6]`（1189）、`ProgressTrailer.blob/records`（`gap0.rs:496-498`）、`SaveData.trailer`（`progress.rs:39`）、`SaveMirror::apply_write` 的 w 映射（1313-1383）、`apply_to`（`progress.rs:174-198`）。
5. **需要扩展（指名）**：
   - `adv_driver.rs::SaveMirror`（1183）**缺** `P+0xCC98`（196B）；`modes/adv/progress.rs::SaveData`（33）**缺** 同块。建议新增 runtime-only 字段（如 `result_soa: [u32; 49]` 或 `[u8;196]`），并在注释与测试里钉住「不进 GAP0、`load_from` 不清」。
   - 计算侧：`ctx` 的 `arrA..arrF`（196−4=192B）、两组 6×16B（`ctx+13340..13491`）、`ctx+13352`/`ctx+13468`/`ctx+13560` 等只是「最终结果的中转」；M1 若直接按 `sub_435840` 的公式在 Rust 里算，可直接产出 `arrC..F` 再写 `P+0xCC98`，不必复刻 ctx 布局（但 `P+0x27C[1..16]` 的窗口值会不同——反正随后被脚本 w 变量覆盖）。
   - `SaveMirror` 没有「把文案/记录写回 VM」的反向同步（`apply_write` 是 VM→镜像；读档后 `SaveMirror::rebind`/`bind_to_vm` 见 `adv_driver.rs:1450-1490`）——victory 改了 `trailer_records[9..11]`/`blob[19..22]` 后，VM 的 `w035..w037`/`w025` 等要不要同步？原版 `P` 是唯一真源、脚本读 w 时从 `P` 读；我方 `rt-vm` 变量表独立，**需在战斗结束写回后调用一次「镜像→VM」的 rebind**（现有 `rebind` 只用于读档后；M1 需在回 ADV 前调用，否则脚本 `w035..` 读到的还是旧值）——**这是接口上最容易被漏的一环**。
6. **读档语义**：`load_from` 不应把 `result_soa` 清 0（原版 LOAD 不碰 `P+0xCC98`）；但它也不落盘，新进程初值 = 0（或 `SaveData::default` 的 0）。这与原版一致。

---

## 9. 逐字段速查（`P+0x27C` / `P+0x2DC` / `P+0xCC98` 一页表）

```
P+0xCC98 (196B)  [不落盘]
  +0x00 dword  行数(7)
  +0x04 arrA[8]   行启用/上限（0→整行「—」）
  +0x24 arrB[8]   样式 0/1/2（0 默认；==arrA[i]→2 且该行 D..F 清零）
  +0x44 arrC[8]   击坠数（2 位）      ← sub_435840 += unit[1096]
  +0x64 arrD[8]   战斗评价（6 位）    ← += max(0,(unit[1100]-unit[1104])*float[ctx+13300])
  +0x84 arrE[8]   额外得分（6 位）    ← += unit[1108]+1000*unit[1096]
  +0xA4 arrF[8]   得分（6 位）        ← += arrD增量+arrE增量
  （arrX[7] 无消费者；只搬不读）

P+0x2DC  vector<48B>  count=6 实际；结果画面用 i=0..4 → 行 1..5；[5] 恒 0
  dword0..8  : 脚本变量镜像 w027..w095（组 g 基址 11g；j 映射 0,2,1,3,5,4,6,7；[8] 恒 0）
  dword9     : 本场得分（victory: = ctx+13448+16i；脚本 w035+11i）
  dword10    : 累计得分（victory: += 同上；结果 col5；脚本 w036+11i）
  dword11    : 累积击坠（victory: += ctx+13436+16i；结果 col4；脚本 w037+11i）

P+0x27C (92B)  [落盘 ProgressTrailer.blob]
  dword0..2   : w024..w026
  dword3..18  : w103..w118  （victory 也会写 3..16，随后被脚本覆盖）
  dword19 (+0x4C=712) : += ctx+13352 → TOTAL 累计得分
  dword20 (+0x50=716) : += ctx+13468 → 结果不读
  dword21 (+0x54=720) : += ctx+13560( arrC[0] ) → TOTAL 累积击坠
  dword22 (+0x58=724) : += Σ arrC[0..count-1] → 结果不读
```

---

## 10. 未读/待查（单列）

| # | 项 | 现状 | 影响 |
|---|---|---|---|
| 1 | `arrB[i]` 的语义名 | 只知用法（样式 0/1/2：`0`→默认、`==arrA[i]`→2 且该行 D..F 清零、否则 1）与初值 0；**写者/语义未证**。`arrA[i]` 已由 combat 补为「单位创建计数」（B） | 结果画面样式 0/1/2 的含义；M1 若固定按 `arrA=1/arrB=0` 可先绕过，但会与「全灭/全存」之类高亮不一致 |
| 2 | `entry[i].dword1`→`slg+14780`（clamp 0..20）与 `dword7`→`slg+14748`（clamp −2..2）的读者 | Init 写指针；读者未找到（combat 也没见） | 只影响战斗初始化（M1 可先不接） |
| 3 | `ctx+13436+16i`（B_i 击坠源）/`ctx+13448+16i`（A_i 得分源）的写者 | asm 字面无；推测由战斗/脚本（VM）写 | M1 要写记录 [9..11]：可用 `sub_435840` 的 arrC..F 代替算（A_i 应等于该组 `arrD+arrE`？B_i 等于 arrC[i]）——**B/C，需复核** |
| 4 | `arrA..arrF` 的逐局清零/初始化路径 | 只在 VM 分支找到初值；`sub_42D630` 的 memset 不含 `ctx+13492..` | 同 `ctx` 复用两次时是否累积（推测每次新建 slg 走 VM 分支清零） |
| 5 | `ctx+13436..13491` 的部分（6×16B 两组）逐字段含义 | 仅知 `A_i/B_i` 与两个累加 | 仅记录回写 |
| 6 | `Payload = [ebp+0x25A4]` 与 `w004` 的指令级同一 | docs/171 + 本次只确认 `word[epb+0x25A4]`；B | M1 若 w004 不对，关卡字错（25/25 语料强支持） |
| 7 | CGMan 对「禁用按钮」点击的门控 | 未逐条核（依赖 `EnableRatButton(…,0)` 语义） | 「战斗不能存档」结论的最后一环（现有证据够强） |
| 8 | `slg_result` 的排版/像素位置细节 | 本次只写数据契约（位置表见 §4）；另一代理若覆盖排版以其为准 | 无 |
| 9 | `P+0x2D8`（728）4B、`P+0x2EC..` history 与 `var1` 关系 | 未查 | 非 M1 |
| 10 | `sub_417170` 的 `ctx+12708` ← `#26` 来自 combat 的伪 C 50390-50540；本次只复核了 22 张表的 `#26` 值 | B（交叉） | 01-1 是否出结果画面 |

---

## 11. 证据与复现（`_tmp/survey-slg-m0b-savedata/`）

| 文件 | 内容 |
|---|---|
| `dis_419b10_full.txt` | `0x419B10` 全 300 条 asm（含 `0x419C75..0x419CB1`）；`dis_42363f.txt` = `\Exit` handler；`dis_405c70.txt` = 工厂 |
| `pc_4194E0.txt` / `pc_419B10`（见 `dis`）/ `pc_4193A0.txt` / `pc_419480.txt` / `pc_419F70.txt` | 结果画面/绘制 helper 伪 C |
| `pc_slg_init.txt` / `pc_slg_update.txt` / `pc_42D630.txt` / `pc_42E920.txt` / `pc_435840.txt` | slg Init/Update、ctx ctor、步进、结算累加 |
| `pc_4430D0.txt` / `pc_447710.txt` / `pc_415CB0.txt` / `pc_41BC30.txt` | VM 上下文 ctor / VM 大循环 / SAVE / GAP0 写 |
| `scan_result_offsets.py/.txt`、`scan_result_offsets_all.py/.txt`、`scan_idx7.py`、`scan_39xx.py`、`scan_vmctx.py` | 偏移写点全量扫描 |
| `parse_saves.py` / `parse_saves.out.txt` | 只读解析 `D:\ga\save\ga*.sav` + `D:\ga\save1\ga*.sav`（Z0→GAP0→trailer）的 92B blob + 6×48B 记录 |
| `stage_26.py` / `stage_2627.py`（输出见终端；数据源 `_tmp/survey-battle-mode/maps_summary.txt`） | 22 张图 `#25..#29` 表 |

复现（只读）：
```
cd D:\ga_remake
$env:PYTHONIOENCODING='utf-8'
python _tmp\survey-battle-mode\pc.py show 419B10 400      # 419B10 伪 C
python tools\disasm.py 0x419C62 -n 30                     # 0x419C75.. 终核
python tools\disasm.py 0x42363F -n 30                     # Exit handler
python _tmp\survey-slg-m0b-savedata\parse_saves.py         # 真档 92B + 6×48B
python _tmp\survey-slg-m0b-savedata\scan_result_offsets_all.py
python _tmp\survey-slg-m0b-savedata\stage_2627.py          # #25..#29
```

**诚实边界**：本文只读；`arrA/arrB`、`ctx` 两组 16B 写者、payload 与 `w004` 的指令级同一、禁用按钮门控 仍未证/为 B。所有「来自 combat」的条目（`#26`/`ctx+7508` 等）不是本次独立复核。未改任何 `.rs`/配置/台账，未 commit，未启动游戏进程。
