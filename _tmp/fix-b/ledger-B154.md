## 补充记录 B154：S2B-2 四条 `❓` 收口（016 / 017 / 018 / 034）

**执行者**：`fix-b`　**日期**：2026-12-09　**对象**：`docs/re_map/03-stage2_diffs/S2B-2-存档与指令完整性.md`
**纪律**：`reverse/` 只读；未修改任何 `.rs`；临时脚本全部在 `_tmp/fix-b/`。

---

### 一、结果一览

| 差异单 | 原判定 | 新判定 | 一句话结论 |
|---|---|---|---|
| `DIF-S2B-2-016` | ❓ | **✅ 已闭环** | `unknown_18[1]` = `SaveLoad.tbl:[SAVELOAD]` 的整数键；22/22 真实档全命中 |
| `DIF-S2B-2-017` | ❓ | **❓（收窄）** | 结构已完全解出 `[2]=100*([1]//10)+pct`；只差写侧汇编，缺口已定位到**一个源地址** |
| `DIF-S2B-2-018` | ❓ | **✅** | 原版**也有** `.tmp`（上轮结论被推翻）；Rust 的 `.tmp`+rename 是良性增强，**不改 Rust** |
| `DIF-S2B-2-034` | ❓ | **✅** | `SKIP_BATTLE` 是本仓库自建 `plugin_src/d3d8.dll` 的私有键，非原版、非汉化组 |

**速览表变化**：区块1 `✅ 10→12 / ❓ 3→1`；区块2 `✅ 2→3 / ❓ 1→0`；**合计 `✅ 12→15 / ❓ 4→1`**。（❌7 / ⚠️14 不变）

---

### 二、`DIF-S2B-2-016` —— `unknown_18[1]` = `SaveLoad.tbl:[SAVELOAD]` 的整数键

**上轮卡点**：只证明了"`[1]` 的取值域恰好落在表键集合里"（强证据但非闭环），因为 `sub_415940` 调的是 `GetStrFromIdx` 而不是 `GetStrFromKey`，怀疑是"第 n 条"而非"键"。

**本轮闭环的三步**：

1. **调用点确认**（`GA_chs_window.exe`）
   `sub_415940` 的 `0x004159BE: mov eax,[esi+0x24]` → `0x004159DA: push eax` → `0x004159DB: call [0x4d3310]`。
   `[0x4D3310]` 经 pefile 解析 = `IksBase.dll!?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z`。

2. **被调函数本体（决定性证据）**
   `IksBase.dll` 的 `0x620025EC` 起：

   ```
   0x620025EC: 8b 54 24 1c       mov  edx, [esp+1Ch]
   0x620025EF: 25 ff ff ff 7f    and  eax, 0x7FFFFFFF   ← 剥掉 IIDX 键 bit31
   0x620025F4: 89 44 24 28       mov  [esp+28h], eax
   ...
   0x62002633: e8 98 2a 00 00    call sub_620050D0     ← 键查找
   ```

   `sub_620050D0` 头部 `b8 ab aa aa 2a` + `sar edx,2` = **÷24 折算记录下标**（⇒ 记录步长 24 B），是**按键做的有序查找**，不是"取第 n 条"。
   命中：`*a3 = [节点+0x14]`（串长）、返回 `池基址 + [节点+0x10]`；未命中走 `sub_62005000` 并置 `0xF1101702`。
   ⇒ **"`GetStrFromIdx` 是按下标"这个疑虑不成立**：它的 impl 就是键查找，只是名字带 `Idx`。

3. **数据侧 22/22 命中**
   - `SAVELOAD` 段 **105** 条 ordinal 记录（步长 24 B，首条原始字节 `0a 00 00 00 | 0a 00 00 00` ⇒ **key 与 id 相等且不带 bit31**）
   - 键全集：`10..16,20..26,30..36,40..46,50..56,60..66,70..76,80..86,100..106,110..116`（10 组×7）+ `910..916,920..926,930..936,940..946,950..956`（5 组×7）
   - `D:\ga\save` + `D:\ga\save1` 共 24 个 `.sav`，其中 **22 个 `GAP0`**（另 2 个 `GAS1`），全部先过 `Z0` inflate（长度 + CRC32 100% 相符）
   - `[1]` 去重 **17** 值：`10,12,15,21,25,30,31,35,40,45,55,65,75,85,100,105,930`
   - **17/17 ∈ 键集；22/22 档全命中，0 例外**

4. **语义旁证**：表串解 GBK 后 `key%10∈{0..4}` → `（1）..（5）`、`%10==5` → `★完成`、`%10==6` → `（0）`。实测 `save/ga02 [1]=25 → 幸运的天秤　　　★完成`、`save1/ga04 [1]=15 → 天使队登场★完成`、`save1/ga05 [1]=21 → 幸运的天秤（）`。

**Rust 判定**：`slots.rs:215` 原样存 `unknown_18[1]`，`:305` 用 `fmt_tbl::Iidx::get_by_id("SAVELOAD", idx)`；该函数（`crates/fmt-tbl/src/lib.rs:490`）判据 `r.name_off==0 && r.id==id`，而原始记录 `id` 就是 `10/11/…`，**与 `[1]` 直接相等** ⇒ **不需要改**。

**顺带更正**：上轮"`[1]` 规律 = `10·chap+(chap−1)`"只是样本巧合（都落在各组首条），不是格式规律。

---

### 三、`DIF-S2B-2-017` —— `unknown_18[2]` 结构解出，写侧仍缺

**两个旧假设都被否**：
- 假设 1（`[2] = [1]×100 + [6]`）：**22/22 全 MISS**（如 `save/ga01: 10*100+0 = 1000 ≠ 102`）
- 假设 2（`[2]` = 独立时间/计数累加器）：**本轮否定** —— 它严格可拆

**新结论（22/22 成立，0 反例）**：

```
pct := [2] − 100 × ([1] // 10)        且  0 ≤ pct ≤ 100
[1] % 10 == 5  ⇒  pct == 100    （表里 base+5 = ★完成）
[1] % 10 != 5  ⇒  pct <  100
```

24 样本中的代表值：

| 档 | `[1]` | `[1]//10` | `[2]` | `pct` | 表串 |
|---|---|---|---|---|---|
| save/ga01 | 10 | 1 | 102 | 2 | 天使队登场（） |
| save/ga02 | 25 | 2 | 300 | **100** | …　★完成 |
| save/ga09 | 930 | 93 | 9304 | 4 | 传达到的感情（） |
| save/ga11 | 100 | 10 | 1003 | 3 | 最终决战（） |
| save1/ga04 | 15 | 1 | 200 | **100** | 天使队登场★完成 |
| save1/ga05 | 21 | 2 | 241 | 41 | 幸运的天秤（） |
| save1/ga07 | 30 | 3 | 348 | 48 | 占卜大骚动（） |
| save1/ga09 | 31 | 3 | 349 | 49 | 占卜大骚动（） |
| save1/ga11 | 40 | 4 | 446 | 46 | 大小姐的烦恼（） |

⇒ `[2]` = **「`[1]` 的组基址 × 100 + 组内完成度(0..100)」**，`pct==100 ⇔ 该章已通`。

**写侧排除记录（全 exe 扫描，非抽样）**：
- 同寄存器相邻 `[reg+0x24]` + `[reg+0x28]` 双写：**0 命中**
- `0x414000..0x421500` 内 `[reg+0x28]`（非 esp）：14 处，全属其它结构（`sub_414AF0` 的 `ebp+0x28`、`sub_4164D0/416660/417170/41A470` 等），**无一为 7-dword 块第 3 项**
- 同区间 `imul …, 0x64` 或 `…,100`：**0 命中**

**已锁定的最近源头**（决定性的下一步线索）：
`sub_415CB0`（`WriteSaveSlot` 的**唯一**调用者，`0x00415E64` 处 call）——

```
0x00415CD3: mov ebp, [ecx+0x308]     ; GameData+0x308
0x00415CDE: add ebp, 0x90
0x00415CE4: lea edx, [eax+0x20]
0x00415CEB: rep movsd ecx=7          ; ★ 7 dword 从 *(GameData+0x308)+0x90 拷进 slot+0x20
```

⇒ **闭环只需回答：谁写 `*(GameData+0x308) + 0x90 .. 0xA8`（28 字节）**。这个地址比上轮的"全 exe 找 `mov [reg+0x20]`"精确得多。

**Rust 判定**：`gap0.rs` 当 7 个裸 `u32` 往返，**语义不明也不影响读写正确性** ⇒ **不需要改**。仅当将来做"从零生成原版可认存档"时才需按上式填 `[2]`。

---

### 四、`DIF-S2B-2-018` —— 原版**也有** `.tmp`（上轮结论被推翻）

**上轮结论**："没有读到先写临时文件再改名的证据" ⇒ 你以为原版是直接覆写。**错。**

**`sub_41B570` 全函数实测（`0x0041B570..0x0041B6AC`）**：

| 地址 | 指令 | 含义 |
|---|---|---|
| `0x0041B57B` | `call [0x4d33ac]` | `lstrlenA(原路径)` |
| `0x0041B595` | `call [0x4d33a8]` | `lstrcpynA(缓冲, 原路径, len+1)`（3 参数） |
| `0x0041B5A6..AD` | 往回扫 `cmp cl,0x2e` | 找**最后一个** `.` |
| `0x0041B5AF` | `push 0x4E26EC` | **常量 `".tmp"`**（pefile 直读 `2e 74 6d 70 00`） |
| `0x0041B5B5` | `call [0x4d3410]` | `lstrcpyA` 覆写扩展名 |
| `0x0041B5C1..D4` | `CreateFileA(...,5,...)` | 打开 `.tmp`；失败退 `push 2`（`CREATE_ALWAYS`）重试 |
| `0x0041B61A` | `call [0x4d33b4]` | `WriteFile` |
| `0x0041B623` | `call [0x4d336c]` | `CloseHandle` |
| `0x0041B64C` | `call [0x4d32a4]` | **`?ZCompFn2Fn@@YAHPBD0H@Z(.tmp, .sav, 8)`** |
| `0x0041B65D` | `jmp [eax*4+0x41b6ac]` | `switch(ret+3)` |

`ZCompFn2Fn`（`IksBase.dll` 导出 98）内部 = `fopen(a1,"rb")` → `fopen(a2,"wb")` → 边读边写成 Z0 容器 → `fclose`×2，返回 `0 / 1 / -1 / -2 / -3`。**即"读 `.tmp`、重写 `.sav`"，不是改名。**

**跳转表 `0x0041B6AC`（pefile 直读）**：`[0]=0x41B67C  [1]=0x41B664  [2]=0x41B664  [3]=0x41B699`

| `ret+3` | 落点 | 返回 |
|---|---|---|
| 0 | `0x41B67C`：`esi=0x31FFFFFE` → `DeleteFileA(.tmp)` | `0x31FFFFFE` |
| 1,2 | `0x41B664`：`esi=0x41FFFFFD` → `DeleteFileA(.tmp)` | `0x41FFFFFD` |
| **3（成功）** | **`0x41B699`：`DeleteFileA(.tmp)`**（`esi` 已在 `0x0041B64A` 被 `xor esi,esi`） | **0** |
| `ja` | `0x41B694`：`esi=0xF1FF0000` → 落入 `0x41B699` | `0xF1FF0000` |

另有一条早退分支 `0x0041B5F9`（两次 CreateFileA 都失败）返回 `0x41FFFFFD`，此时**尚未建文件、故不删**。

**⇒ 原版写盘真实顺序**：写 `.tmp`（完整内容）→ `ZCompFn2Fn` 读 `.tmp` 重写正式 `.sav` → `DeleteFileA(.tmp)`。

**无 rename 的三重确认**：
1. `GA_chs.exe` 导入表：无任何 Move/Copy/Rename API
2. `IksBase.dll` 导入表：同样没有（文件类只有 `CreateFileA`/`SetFilePointer`/`WriteFile`）
3. 两模块所有节字节搜 `MoveFileA/MoveFileExA/MoveFileW/CopyFileA/_rename/rename/MoveFile`：**0 命中**

**关键判断（供 lead 决策依据）**：
- 原版 `.tmp` **不是**原子替换；**危险窗口在 `fopen(".sav","wb")` 截断那一刻** —— 旧档已销毁，随后失败则不可恢复。
- Rust `.tmp` + `fs::rename`（同卷原子）**严格优于原版**：可观测行为（成功/失败、内容、失败后 `.tmp` 清理）全一致，但崩溃/掉电不毁旧档。
- ⇒ **不需要改 Rust。** 不退回原版写法。

**唯一发现的文档缺陷（不涉及行为，本次未改）**：
`apps/desktop/src/modes/title/saveload/io.rs:22` 注释写「成功则把 `.tmp` **改回** `.sav`」——
实际原版成功分支是 `DeleteFileA(.tmp)`，正式档由 `ZCompFn2Fn` 里 `fopen(".sav","wb")` 重写。建议改为「成功则删除 `.tmp`（正式档已由 `ZCompFn2Fn` 重写）」。

---

### 五、`DIF-S2B-2-034` —— `SKIP_BATTLE` 已定位到读取方

**上轮结论**："原版 6 个二进制 0 命中 ⇒ 第三方键"——前半对，后半的猜测（`skip.dll`？）**错**。

**本轮：递归扫 `D:\ga` 下全部 1275 个文件**，`SKIP_BATTLE` 命中 **7** 个：

| 文件 | 大小 | 偏移 |
|---|---|---|
| `D:\ga\GA_config.ini` | 209 | `0x0000C2`（末行） |
| `D:\ga\plugin_src\d3d8.dll` | 180377 | `0x013F1F` |
| `D:\ga\plugin_src\mods\mod_skipbattle.cpp` | 4963 | `0x00030F` |
| `D:\ga\plugin_src\core\config.h` | 1382 | `0x0001B8` |
| `D:\ga\plugin_src\main.cpp` | 7046 | `0x0014D8` |
| `D:\ga\ga_plugin.log` | 1359 | `0x00011A` |
| `D:\ga\_work\GPT提示词_启动崩溃诊断.md` | 9011 | `0x001061` |

**逐文件确认（11 个关键二进制，字节级）**：

```
GA_chs.exe         SKIP_BATTLE=no   GA_config=YES
IksBase.dll        SKIP_BATTLE=no
IksSnd.dll         SKIP_BATTLE=no
Iks2DGrp.dll       SKIP_BATTLE=no
IksApp.dll         SKIP_BATTLE=no
Iks3DGrp.dll      SKIP_BATTLE=no
GA.dll             SKIP_BATTLE=no   adv_font=YES  GA_config=YES
gatool.dll         SKIP_BATTLE=no
menu.dll           SKIP_BATTLE=no
skip.dll           SKIP_BATTLE=no   GA_config=no
d3d8.dll           SKIP_BATTLE=no   GA_config=no
```

⇒ **`SKIP_BATTLE` 既不在原版、也不在 4 个汉化组 DLL 里**。`skip.dll` 连 `GA_config` 串都没有，它根本不读 ini。

**读取方源码实证**（`D:\ga\plugin_src\`）：
- `core/config.cpp`：`g_ini = "%s\GA_config.ini"`；`CfgInt(key,def) = GetPrivateProfileIntA("CONFIG", key, def, g_ini)`
- `mods/mod_skipbattle.cpp:74`：`if (CfgInt("SKIP_BATTLE", 0) != 1) { …不挂钩… }`
- `#define RV_DISPATCH 0x420460`（`GA_chs.exe` 的脚本命令分发器）、`#define OFF_COMMAND 0x6F1`、`TARGET_CMD "exit(2)"`
- 触发：当前命令 == `"exit(2)"` → `MessageBoxA("是否跳过战斗？","战斗确认",MB_YESNO)`，选"是"直接 `return 1`
- 构建：MinGW TDM-GCC-32，`--image-base 0x6C0C0000`；导出仅 `Direct3DCreate8@1`、`DebugSetMute@2`

**两个 `d3d8.dll` 要分清**：
- `D:\ga\d3d8.dll`（34362 B）导出表 name = **`d3d8_fix.dll`**，含 clock/guard/crashlog/probe，**不含** `SKIP_BATTLE`
- `D:\ga\plugin_src\d3d8.dll`（180377 B）是最新全量构建，**含** `SKIP_BATTLE`

**Rust 判定**：`rg 'SKIP_BATTLE' apps/ crates/` → 0 命中。**不实现完全正确，不是缺失。** ⇒ ✅

---

### 六、对既有文档的连带修正（已写入 S2B-2 第四节 8..11 条）

8. 「原版写盘没有 `.tmp`」→ **错**（018）
9. 「`SKIP_BATTLE` 是第三方工具（`skip.dll`？）私有键」→ **错**，是 `plugin_src/d3d8.dll`（034）
10. 「`unknown_18[2]` 是独立时间/计数累加器」→ **错**，严格可拆（017）
11. 「`unknown_18[1]` 规律 = `10·chap+(chap−1)`」→ 样本巧合，真规律是表键（016）

**主台账 `04-核心结论台账.md` 需同步的条目**（本轮**未改**主台账，按规程只写本补充记录）：
- `9705` 行「★★ `SKIP_BATTLE` 是第三方键」——**结论不变**，但"第三方"应细化为"本仓库自建 d3d8 插件"
- `9749` 行「`SKIP_BATTLE` 的读取方（第三方键，可不查）」——**已查明**，可删或改为 `plugin_src/d3d8.dll`
- `05-编码层统一方案.md:102 / :394` 的 `SKIP_BATTLE=1` 示例 —— 建议加注"本项目 d3d8 插件私有键，原版不读"

---

### 七、是否需要改 Rust

**结论：不需要改任何 `.rs`。**

四条逐一：
- **016**：Rust 读法与 `impl_GetStrFromIdx` 的键语义完全一致 ⇒ 无需改
- **017**：Rust 裸 `u32` 往返不丢信息 ⇒ 无需改（`pct` 语义只影响"造新档"，不影响读写）
- **018**：Rust `.tmp`+rename 是**严格更强**的实现 ⇒ 无需改，且**不建议**退回原版写法
- **034**：原版根本不读这个键 ⇒ 无需实现

**唯一建议项（注释级，非行为）**：
`apps/desktop/src/modes/title/saveload/io.rs:22` 的模块注释「成功则把 `.tmp` 改回 `.sav`」与实测不符（原版是 `DeleteFileA`），建议改为「成功则删除 `.tmp`（正式档已由 `ZCompFn2Fn` 重写）」。**本次未改，等 lead 决定。**

---

### 八、复现用脚本（均在 `_tmp/fix-b/`）

| 脚本 | 用途 |
|---|---|
| `scan_skipbattle_all.py` | 递归扫 `D:\ga` 全部 1275 文件找 `SKIP_BATTLE` + 11 个二进制逐项确认 |
| `verify_016.py` | 24 个 `.sav` 的 `Z0` inflate + `[1]` 与 `SAVELOAD` 键集比对 |
| `verify_017.py` | 22 个 `GAP0` 的 `[2]` vs `100*([1]//10)` 全量校验 |
| `apply_doc.py` | 本次文档更新的唯一写入脚本（幂等断言 + 长度日志） |
| `final_verify.py` | `ZCompFn2Fn` 返回分支 + IksBase 导入表 + 表串解码 |
| `read_writer.py` | 反汇编 `sub_415CB0`，定位 `*(GameData+0x308)+0x90` |
