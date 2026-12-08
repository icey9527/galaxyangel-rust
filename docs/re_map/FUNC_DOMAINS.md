# 功能域索引（按游戏功能检索）

> 由 `tools/remap/domain_index.py` 从 `functions.summary.json` 生成。
> **用途**：移植时按功能找函数，而不是按 DLL 翻地址。

## 总览

| 功能域 | 说明 | 总数 | business | 待命名 | 仍黑盒 |
|---|---|---:|---:|---:|---:|
| [`战斗 3D`](#battle_3d) | 3D 渲染 / 矩阵 / SLG / Cutscene / 摄像机 | 1433 | 1170 | 1044 | 65 |
| [`未分类`](#unknown) | 暂无足够线索，待深挖 | 1163 | 905 | 905 | 168 |
| [`2D 渲染`](#render2d) | GObj 对象 / 图像解码 / 混合模式 / 裁剪 / 绘制队列 | 991 | 793 | 698 | 9 |
| [`场景管理`](#scene) | 场景工厂 / 场景栈 / 模式切换 / 虚表回调 | 405 | 261 | 143 | 0 |
| [`音频`](#audio) | BGM / SE / 音量 / 淡入淡出 / DirectSound / ADPCM 解码 | 254 | 151 | 87 | 35 |
| [`内存管理`](#memory) | CMem 池 / 分配释放 / 缓冲区 | 258 | 130 | 103 | 17 |
| [`UI 窗口`](#ui_window) | 窗口创建 / 显示隐藏 / 布局 / 按钮 / 控件命中 | 124 | 113 | 113 | 0 |
| [`脚本 VM`](#script_vm) | scn 解析 / 指令分派 / 跳转 / 条件 / 变量 | 84 | 79 | 79 | 0 |
| [`输入`](#input) | 键鼠消息 / 滚轮 / 光标 / 焦点 / 快捷键 | 61 | 51 | 50 | 0 |
| [`计时器`](#timer) | CMMTimer / 时钟 / 帧计时 | 58 | 33 | 6 | 0 |
| [`资源容器`](#archive) | pak / iidx / Z0 压缩 / 索引表 | 51 | 30 | 5 | 0 |
| [`序列帧动画`](#anim) | .rat / .tan 帧序列 / SetEffect / 闪烁与倒三角 | 12 | 12 | 0 | 0 |
| [`配置`](#config) | tbl 配置表 / ini / 分辨率 / 音量设置 | 23 | 3 | 3 | 0 |
| [`存档`](#save_load) | GAP0 / GAS1 / GameData / 快照 / 精确恢复 | 2 | 1 | 0 | 0 |
| [`运行库`](#crt) | CRT / STL / 编译器生成（不移植） | 5430 | 0 | 0 | 0 |
| **合计** | | **10349** | **3732** | **3236** | **294** |

## battle_3d

**战斗 3D** — 3D 渲染 / 矩阵 / SLG / Cutscene / 摄像机

总 1433 个函数（business 1170，待命名 1044，仍黑盒 65）

> 另有 263 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00470470` | 100 | `sub_470470` | 带 SEH。装 vptr `0x4D54B8`；若 `[esi+0x1AC]` 非空则 `call [eax]`（**经对象自身虚表 |
| `GA_chs_window` | `0x004704E0` | 126 | `sub_4704E0` | 见 §1。计时器 `+0x1F8` 从 `0.25f` 递减到 0，输出 `+0x1E4 = (0.25 - t) * 4.0 * [+0x730]`。 |
| `GA_chs_window` | `0x00470560` | 112 | `sub_470560` | 与 `0x4704E0` **唯一差异**：插值式是 `t * 4.0 * [+0x730]`（没有 `0.25 -`）。 |
| `GA_chs_window` | `0x004705D0` | 218 | `sub_4705D0` | 计时器 `+0x1FC`，系数 `s = (0.25 - t) * 4.0`，三个分量按 §1 的公式输出。 |
| `GA_chs_window` | `0x004706B0` | 174 | `sub_4706B0` | 与 `0x4705D0` **唯一差异**：`s = t * 4.0`（没有 `0.25 -`）。结束分支清三个分量为 0。 |
| `GA_chs_window` | `0x00470760` | 178 | `sub_470760` | 计时器 `+0x200`，`s = (0.25 - t) * 4.0`，三个输出各乘一个**不同**系数： |
| `GA_chs_window` | `0x00470820` | 152 | `sub_470820` | 与 `0x470760` **唯一差异**：`s = t * 4.0`。结束分支把三个输出与 `+0x200` 全清 0。 |
| `GA_chs_window` | `0x004708C0` | 1019 | `sub_4708C0` | 更新收尾做**颜色/参数打包**：把 `this+592` 索引的 4 个分量按字节打包 |
| `GA_chs_window` | `0x00470CC0` | 6277 | `sub_470CC0` | 主更新。末尾有一段**固定 0x64(100) 次的循环**，每次向 `Game+6812` 的数组中 |
| `GA_chs_window` | `0x00472550` | 1021 | `sub_472550` | 10 个参数的重量级配置函数。从参数栈批量拷进对象： |
| `GA_chs_window` | `0x00472990` | 31 | `sub_472990` | 被 1 处调用 |
| `GA_chs_window` | `0x004729C0` | 31 | `sub_4729C0` | 被 1 处调用 |
| `GA_chs_window` | `0x004729F0` | 31 | `sub_4729F0` | 被 1 处调用 |
| `GA_chs_window` | `0x00472A20` | 31 | `sub_472A20` | 被 1 处调用 |
| `GA_chs_window` | `0x00472A50` | 31 | `sub_472A50` | 被 1 处调用 |
| `GA_chs_window` | `0x00472A80` | 31 | `sub_472A80` | 被 1 处调用 |
| `GA_chs_window` | `0x00472AB0` | 31 | `sub_472AB0` | 被 1 处调用 |
| `GA_chs_window` | `0x00472B90` | 1042 | `sub_472B90` | 带 SEH。`call 0x4553C0(this, a2, 0xC1, a3+308, 1, 0)`（基类初始化，**`0xC1`=193 是类型号**）， |
| `GA_chs_window` | `0x004730D0` | 267 | `sub_4730D0` | 按**句柄索引掩码**查两级全局数组： |
| `GA_chs_window` | `0x004731E0` | 81 | `sub_4731E0` | `rep movsd` 拷 **16 个 dword（= 64 B = 一个 4×4 矩阵）** 到 `[this+0x84]`； |
| `GA_chs_window` | `0x00473240` | 2218 | `sub_473240` | **运动/插值更新**。`v73/v74/v75 = a2 * this+544/548/552`（三轴速率）， |
| `GA_chs_window` | `0x00473AF0` | 2951 | `sub_473AF0` | **拖尾生成**。把 `this+132` 的 64 B 世界矩阵 `qmemcpy` 到环形缓冲的 |
| `GA_chs_window` | `0x004746C0` | 31 | `sub_4746C0` | 被 1 处调用 |
| `GA_chs_window` | `0x004746F0` | 31 | `sub_4746F0` | 被 1 处调用 |
| `GA_chs_window` | `0x00474720` | 31 | `sub_474720` | 被 1 处调用 |
| `GA_chs_window` | `0x00474750` | 31 | `sub_474750` | 被 1 处调用 |
| `GA_chs_window` | `0x00474780` | 31 | `sub_474780` | 被 1 处调用 |
| `GA_chs_window` | `0x004747B0` | 31 | `sub_4747B0` | 被 1 处调用 |
| `GA_chs_window` | `0x004747E0` | 31 | `sub_4747E0` | 被 1 处调用 |
| `GA_chs_window` | `0x004748C0` | 2251 | `sub_4748C0` | 带 SEH。`call 0x4553C0(this, a2, ?, a4+0xD4, 1, 1)`（基类初始化，**A 与 B 两个标志都是 1**）； |
| `GA_chs_window` | `0x004751E0` | 8343 | `sub_4751E0` | **战斗场景主 Update**。尾部是**台词触发逻辑**： |
| `GA_chs_window` | `0x00477280` | 227 | `sub_477280` | 从 `dword_4ED400` 拷 64 B 基础矩阵，按 `this[11]`/`this[12]` 写对角元 |
| `GA_chs_window` | `0x00477370` | 1124 | `sub_477370` | **两点之间画线**。`v52[0..2] = 起点 - 终点`（三轴差），`sub_4A2A61(v53, v52)` 归一化， |
| `GA_chs_window` | `0x004777E0` | 109 | `sub_4777E0` | **纯颜色转换器**。入参一个 32 位 ARGB： |
| `GA_chs_window` | `0x00477890` | 31 | `sub_477890` | 被 1 处调用 |
| `GA_chs_window` | `0x004778C0` | 31 | `sub_4778C0` | 被 1 处调用 |
| `GA_chs_window` | `0x004778F0` | 31 | `sub_4778F0` | 被 1 处调用 |
| `GA_chs_window` | `0x00477920` | 31 | `sub_477920` | 被 1 处调用 |
| `GA_chs_window` | `0x00477950` | 31 | `sub_477950` | 被 1 处调用 |
| `GA_chs_window` | `0x00477980` | 31 | `sub_477980` | 被 1 处调用 |
| `GA_chs_window` | `0x004779B0` | 31 | `sub_4779B0` | 被 1 处调用 |
| `GA_chs_window` | `0x00477A90` | 79 | `sub_477A90` | `call 0x4915A0`（基类 ctor）→ 装 vptr `0x4D5668` → 清 `[+8]/[+0xC]/[+0x10]/[+0x24]/[+0x28]` → |
| `GA_chs_window` | `0x00477AE0` | 11 | `sub_477AE0` | `mov [ecx],0x4D5668` + `jmp 0x4915D0`。 |
| `GA_chs_window` | `0x00477AF0` | 103 | `sub_477AF0` | `*(this+16) += a2`（**累计时间**）；若 `*(this+8)` 非零调 `sub_42DF50(this+4, this+20, this+24)`， |
| `GA_chs_window` | `0x00477B80` | 25 | `sub_477B80` | `call 0x477A90(this, a2)`（X3 完整构造）→ 覆盖 vptr 为 `0x4D56A8` → `ret 4`。 |
| `GA_chs_window` | `0x00477BC0` | 11 | `sub_477BC0` | `mov [ecx],0x4D56A8` + `jmp 0x477AE0`（X3 dtor）。 |
| `GA_chs_window` | `0x00477BD0` | 45 | `sub_477BD0` | 3 参设置器：`[+0x28] = a1`、`[+0x24] = a2`、`[+0xC] = a3`（byte）； |
| `GA_chs_window` | `0x00477C40` | 31 | `sub_477C40` | 被 1 处调用 |
| `GA_chs_window` | `0x00477C70` | 31 | `sub_477C70` | 被 1 处调用 |
| `GA_chs_window` | `0x00477CA0` | 31 | `sub_477CA0` | 被 1 处调用 |
| `GA_chs_window` | `0x00477CD0` | 31 | `sub_477CD0` | 被 1 处调用 |
| `GA_chs_window` | `0x00477D00` | 31 | `sub_477D00` | 被 1 处调用 |
| `GA_chs_window` | `0x00477D30` | 31 | `sub_477D30` | 被 1 处调用 |
| `GA_chs_window` | `0x00477D60` | 31 | `sub_477D60` | 被 1 处调用 |
| `GA_chs_window` | `0x00477E60` | 1748 | `sub_477E60` | 用 `Iks3DGrp!OpenMObj(CMObjMgr, "NULL"?)` 打开模型对象，`0x491090` 分配， |
| `GA_chs_window` | `0x00478560` | 302 | `sub_478560` | 依次 `0x491430`（释放）+ `0x4915D0` + `0x492990`（句柄校验）+ `0x492AD0`。 |
| `GA_chs_window` | `0x00478690` | 1006 | `sub_478690` | 调 `0x43B940`、`0x479090`（子更新）、`0x483990`（句柄状态）、 |
| `GA_chs_window` | `0x00478A80` | 1546 | `sub_478A80` | `Iks3DGrp!Create(CEffect, id)` 建特效 → `SetWorldMatrix` 设矩阵； |
| `GA_chs_window` | `0x00479090` | 1218 | `sub_479090` | 调 `0x479560` + `0x479B50`（两个大子函数）；IAT `GetFrameWorldMatrix`；vptr `0x47B98C`。 |
| `GA_chs_window` | `0x00479560` | 1513 | `sub_479560` | `GetFrameLocalMatrix` / `SetFrameLocalMatrix` 读写局部帧矩阵； |
| `GA_chs_window` | `0x00479B50` | 2350 | `sub_479B50` | 调 `0x478A80`（特效）+ `0x484AC0`/`0x484B00` + `0x91090`（分配）+ `0x495C20` + |
| `GA_chs_window` | `0x0047A4C0` | 31 | `sub_47A4C0` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A4F0` | 31 | `sub_47A4F0` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A520` | 31 | `sub_47A520` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A550` | 31 | `sub_47A550` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A580` | 31 | `sub_47A580` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A5B0` | 31 | `sub_47A5B0` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A5E0` | 31 | `sub_47A5E0` | 被 1 处调用 |
| `GA_chs_window` | `0x0047A6C0` | 6496 | `sub_47A6C0` | 见文首。6 参数，`sub_4553C0(this, a2, a3, a4+3848, 1, 1)` 起头； |
| `GA_chs_window` | `0x0047C090` | 2382 | `sub_47C090` | 见文首。装基类 vptr `0x4D5788`；取包围球 + 包围盒，三轴 `fabs` 取最大后 |
| `GA_chs_window` | `0x0047C9E0` | 446 | `sub_47C9E0` | 调 `0x434160` + 两个数学函数。 |
| `GA_chs_window` | `0x0047CBA0` | 4112 | `sub_47CBA0` | 取 `GetBoundaryBox` + `GetWorldMatrix`，调 `0x431A60` `0x434160` `0x43B520` `0x43B940` |
| `GA_chs_window` | `0x0047DBB0` | 1274 | `sub_47DBB0` | 调 `0x47C9E0` + `0x47CBA0`（状态的两个子过程）+ `0x4314A0` `0x433440` `0x434160` |
| `GA_chs_window` | `0x0047E0B0` | 192 | `sub_47E0B0` | `if ([+0x5A0] & 8) { [+0x7C]=[+0x36C]; [+0x78]=[+0x374]; ... }` |
| `GA_chs_window` | `0x0047E170` | 157 | `sub_47E170` | `[+0x78] = [+0x374]`；`[+0x74] = -[+0x39C]`（**`fchs` 取负**）； |
| `GA_chs_window` | `0x0047E230` | 65 | `sub_47E230` | 见 §1。`switch(a1)` → `[this+0x5B8]` = `0x482470`(1) / `0x482B70`(2) / `0x482480`(3) / `0x482460`(default)。 |
| `GA_chs_window` | `0x0047E280` | 143 | `sub_47E280` | 用 `Game[3082]` 句柄查对象（`Game[125][idx]==key`），命中则 `sub_45D4A0(obj, a2)`；**失败回退**到 `Game[3082]` 的另一条路径再试。 |
| `GA_chs_window` | `0x0047E310` | 178 | `sub_47E310` | 与 `0x47E280` 同构，调 `sub_45D4F0(obj, a2)`。 |
| `GA_chs_window` | `0x0047E3D0` | 34 | `sub_47E3D0` | `this[367]=a2[0]`、`this[368]=a2[1]`、**`this[279]=1`**（`+0x45C` 待处理标志 A）。 |
| `GA_chs_window` | `0x0047E400` | 34 | `sub_47E400` | `0x47E3D0` 的孪生，只把最后一步改成 **`this[280]=1`**（`+0x460` 待处理标志 B）。 |
| `GA_chs_window` | `0x0047E430` | 74 | `sub_47E430` | 句柄查对象命中则 `sub_45D560(obj, a2)`，无回退分支。 |
| `GA_chs_window` | `0x0047E480` | 11 | `sub_47E480` | `this[280] = 1`（3 条指令的纯标志置位）。 |
| `GA_chs_window` | `0x0047E490` | 52 | `sub_47E490` | **只处理 `*a2 == 5`**：取 `v2=this[281]`(`+0x464`)、`v3=this[294]`(`+0x498`)，**先把 `this[294]` 清零**，若 `v2` 或 `v3` 任一非零则返回 1（已消费），否则返 0。 |
| `GA_chs_window` | `0x0047E4D0` | 464 | `sub_47E4D0` | `+80`(float) `>= 0.0` 且某条件成立时执行更新：构造 64 B 矩阵 `v19`、遍历子对象、按 `Level` 分级处理。 |
| `GA_chs_window` | `0x0047E6A0` | 1011 | `sub_47E6A0` | `[2]` 槽实现。大量 float 运算与 `+33` 起的矩阵操作。 |
| `GA_chs_window` | `0x0047EAA0` | 12831 | `sub_47EAA0` | **战斗场景主循环体**（`0x4D5858[1]` 槽，经 `0x486880` 转发进入）。 |
| `GA_chs_window` | `0x00481CE0` | 1706 | `sub_481CE0` | 带 SEH。`Iks3DGrp!Create(CEffect, id)` 建特效 → `SetWorldMatrix` 设矩阵 → `Stop(CEffect)` 停止； |
| `GA_chs_window` | `0x00482390` | 205 | `sub_482390` | 对 `[+0x238]`、`[+0x23C]` … 一系列句柄逐个调 |
| `GA_chs_window` | `0x00482480` | 337 | `sub_482480` | `if ([+0x470]) { [+0x5B8] = 0x482B70; return; }` —— **状态 3 在条件满足时升级为状态 2**。 |
| `GA_chs_window` | `0x004825E0` | 1373 | `sub_4825E0` | 带 SEH。调 `0x43B940` `0x44E810` `0x489DB0` `0x48AF00` `0x48B2C0` `0x48C740` |
| `GA_chs_window` | `0x00482B70` | 3342 | `sub_482B70` | 带 SEH。调 `0x43B770` `0x44E7A0` `0x44E810` `0x465BE0` `0x4686C0` `0x46DB50` |
| `GA_chs_window` | `0x004838D0` | 17 | `sub_4838D0` | `sub_483A80()` 后 `return sub_477B60(this)`（**返 `this[2]==0`**）。 |
| `GA_chs_window` | `0x004838F0` | 147 | `sub_4838F0` | **双重位域比对**： |
| `GA_chs_window` | `0x00483990` | 229 | `sub_483990` | `[esp+0x10] = 0x497423F0`（**999999.0f 无限时长哨兵**）、`[esp+0x14] = -1`； |
| `GA_chs_window` | `0x00483A80` | 211 | `sub_483A80` | IAT `0x4D5080` / `0x4D5778` / `0x4D577C`，无直接调用。 |
| `GA_chs_window` | `0x00483B60` | 630 | `sub_483B60` | 调 `0x483990` + `0x4844C0` + `0x484810` + `0x489DB0` + `0x48AF00` + `0x4915E0`。 |
| `GA_chs_window` | `0x00483DE0` | 846 | `sub_483DE0` | **无直接调用**，只有 6 个 IAT：`0x4D3030` `0x4D3048` `0x4D5778` 等。 |
| `GA_chs_window` | `0x00484130` | 137 | `sub_484130` | 取时间信息到 `a2[0..3]`：`a2[0]=this[274]`（**关卡/局号**）；`a2[1] = max(0, (this[275]-this[276]) * *(Game+13300))`（**耗时秒数**，用浮点乘后截断）；`a2[2] = this[277] + 1000*this[274]`；`a2[3] = a2[2] + a2[1]`。**即「起始时间 / 耗时 / 起始毫秒 / 结束毫秒」四元组。** |
| `GA_chs_window` | `0x004841C0` | 657 | `sub_4841C0` | 按 `a2`（1..10 或 >10）切换状态。先用**位图门闸** `*(this+0x3E0) & (a2<=7 ? (1<<(a2-1)) : 0x200)` 判定是否允许；每个 case 映射到内部 `v4` 值： |
| `GA_chs_window` | `0x004844A0` | 21 | `sub_4844A0` | `this[352]`(=+0x580) 非空则虚调用 `vtable[4]`（`+0x10`）取其值，否则返回 **8**。 |
| `GA_chs_window` | `0x004844C0` | 491 | `sub_4844C0` | **一句台词的分支选择与播放**。前置 `this[297]`(=+0x4A4) 为 0 才执行。 |
| `GA_chs_window` | `0x004846B0` | 74 | `sub_4846B0` | `a2<=0x1B(27)` 且 `a3 != -1` 时：记 `this[439]=a2`（组）、`this[440]=a3`（行）；取条目 `this[207] + 20*a2 + 16` + `116*a3`，若其首 dword 非零则**置为 2**（=「已播过」标记）。 |
| `GA_chs_window` | `0x00484700` | 95 | `sub_484700` | `pct = this[107] / this[108] * 100.0`（**当前 HP / 上限 HP**）；`pct>50 → 3`；`pct<=30 → (pct>10)`（0 或 1）；否则 `→ 2`。**即 4 档：0=濒死(≤10%)、1=危险(≤30%)、2=警戒(≤50%)、3=健康。** |
| `GA_chs_window` | `0x00484760` | 95 | `sub_484760` | `0x484700` 的完全同构副本，只换了源字段：`this[112]`(=+0x224) / `this[109]`(=+0x220)。**两套 HP（可能是 HP + 护盾/SP）。** |
| `GA_chs_window` | `0x004847C0` | 67 | `sub_4847C0` | 遍历 `this[441]` 个子对象（`this[442]` 数组），对 `*(child+40)==0` 的调 `sub_479090(child, a2, a3)`。 |
| `GA_chs_window` | `0x00484810` | 312 | `sub_484810` | **6 个特效 GObj 槽的显示切换**。`v12 = this[349]`（或 `this[351]` 的虚调用值）； |
| `GA_chs_window` | `0x00484950` | 232 | `sub_484950` | 取世界矩阵：`CMObjMgr::GetFrameWorldMatrix(Game[3025], this[18], a2)`，返回 `-1` 则返 0；否则把 `v22/v23/v24` 三 float 写 `a3`。若 `a7` 非零则再取 `sub_484A40` 的两个值给 `a4`。最后 `a5 = {this[41], this[42], this[43]}`、`*a6 = this[28]`。 |
| `GA_chs_window` | `0x00484A40` | 118 | `sub_484A40` | 优先取 `this[353]`(=+0x584)，其 `vtable[4]` 返回值 `==2` 时写 `*(sub+52)/*(sub+56)`；否则试 `this[351]`(=+0x57C) 同法；都不行则写 `(0,0)`。**「状态=2 的子对象提供坐标」的优先级链。** |
| `GA_chs_window` | `0x00484AC0` | 51 | `sub_484AC0` | 4 个出参：`a2=this[237]`(+0x3B4)、`a3=this[245]`(+0x3D4)、`a4=this[238]`(+0x3B8)、`a5=this[141]`(+0x234)。 |
| `GA_chs_window` | `0x00484B00` | 75 | `sub_484B00` | 6 个出参：`this[246]`/`[247]`/`[240]`/`[241]`/`[242]`/`[141]`（`+0x3D8/0x3DC/0x3C0/0x3C4/0x3C8/0x234`）。 |
| `GA_chs_window` | `0x00484B50` | 282 | `sub_484B50` | **累积冲量到坐标与矩阵**。`*(this+0x67C/0x680/0x684) += a2[0..2]`（三轴累积量）；`*(this+0x58/0x5C/0x60) += a3 * 累积量`（**位置增量**）；再把 `-a4[0..2]` 作为轴、`a3 * *(this+0x378) * 4.0` 作为角度（`fmul [0x4d4708]`=4.0），调 `sub_434160(mat, 轴, 角度, 1, 0)` 生成旋转矩阵，`sub_4A336A` 左乘到 `+0x84` 的 4×4 矩阵。 |
| `GA_chs_window` | `0x00484C70` | 286 | `sub_484C70` | **进入特殊状态**。先备份：`this[248]=0x200`（状态字置 `512`，`+0x3E0`）、`this[249]=旧值`（`+0x3E4`）、`this[250]=*(this+0x5A0)`（`+0x3E8`），然后 `*(this+0x5A0) &= 0xF9`（**清 bit1、bit2**）。 |
| `GA_chs_window` | `0x00484D90` | 25 | `sub_484D90` | `0x484C70` 的**逆操作**：`this[248] = this[249]`（`+0x3E0 ← +0x3E4`）、`this[360] = this[250]`（`+0x5A0 ← +0x3E8`）。**6 条指令的纯恢复。** |
| `GA_chs_window` | `0x00484DB0` | 108 | `sub_484DB0` | 从 `this[353]`（或退化到 `this[351]`）取：`v4 = vtable[4]` 的状态值、`v5 = vtable[6]`(`+0x18`) 返回的向量；把 `v5[0..2]` 写入 `a2`；**返回值 = `v4 && v4 != 8`**（状态有效且不是 8）。 |
| `GA_chs_window` | `0x00484E20` | 328 | `sub_484E20` | **基于包围球半径启动震屏**。`CMObjMgr::GetBoundarySphere(Game[3025], this[18], &sphere)`； |
| `GA_chs_window` | `0x00484F70` | 515 | `sub_484F70` | **震屏的每帧推进与结束判定**。`this[381]==0` 直接返 1（未激活）。 |
| `GA_chs_window` | `0x00485180` | 181 | `sub_485180` | **把特效对象绑到本节点世界矩阵**。`qmemcpy(v10, this+132, 0x40)`（拷当前矩阵）；`v10[12..14] = {this[22], this[23], this[24]}`（矩阵末行补上 `+0x58/0x5C/0x60` 平移）；若 `this[340]`(`+0x550`) 非零则 `CEffect::Stop(Game[3031], this[339])`；然后 **`CEffect::Create(Game[3031], v9, this[334])`** 新建、`CEffect::SetAlpha(..., a2)`、`CEffect::SetWorldMatrix(...)` 设矩阵；返回值 `==0` 存入 `this[340]`。 |
| `GA_chs_window` | `0x00485240` | 101 | `sub_485240` | `this[340]` 非零时，重拷矩阵（同 `0x485180` 的前半段）并 `CEffect::SetWorldMatrix(Game[3031], this[339])`，结果存回 `this[340]`。 |
| `GA_chs_window` | `0x004852B0` | 47 | `sub_4852B0` | 遍历所有子对象，把 `*(child+0x144)` 置 `0x4B18967F`（**float ≈ 2.9e7 的哨兵值**，强制下一帧立即刷新）。 |
| `GA_chs_window` | `0x004852E0` | 64 | `sub_4852E0` | `0x4852B0` 的**配套钳制**：遍历子对象，`*(child+0x144) > 10000.0`（`[0x4d41d4]`）则置 `0x3DCCCCCD`（**=0.1**）。 |
| `GA_chs_window` | `0x00485320` | 7 | `sub_485320` | `return 0.0;`（**返回 double 0**，与上批 `nullsub_8` 同区）。 |
| `GA_chs_window` | `0x00485330` | 251 | `sub_485330` | 推进 `this[135]`（`+0x21C`）并**饱和到 `this[134]`**（`+0x218`）；同步 `this[211]=this[135]`；构造矩阵副本；若 `a3` 非零建 `this[314]`(`+0x4E8`) 特效并置 `this[311]=1`，否则建 `this[315]`(`+0x4EC`) 并置 `this[312]=1`（**两条并行特效槽**）。 |
| `GA_chs_window` | `0x00485430` | 98 | `sub_485430` | 遍历 `this[85]`(`+0x154`) 个「句柄对」（每对 8 B = `{id, key}`），查对象表命中则 `*(obj+532) = a2`。 |
| `GA_chs_window` | `0x004854B0` | 31 | `sub_4854B0` | `(0,0,0)` → **零向量**（第 5 组向量库）。 |
| `GA_chs_window` | `0x004854E0` | 31 | `sub_4854E0` | `(+1,0,0)` → **+X**。 |
| `GA_chs_window` | `0x00485510` | 31 | `sub_485510` | `(0,+1,0)` → **+Y**。 |
| `GA_chs_window` | `0x00485540` | 31 | `sub_485540` | `(0,0,+1)` → **+Z**。 |
| `GA_chs_window` | `0x00485570` | 31 | `sub_485570` | `(−1,0,0)` → **−X**。 |
| `GA_chs_window` | `0x004855A0` | 31 | `sub_4855A0` | `(0,−1,0)` → **−Y**。 |
| `GA_chs_window` | `0x004855D0` | 31 | `sub_4855D0` | `(0,0,−1)` → **−Z**。 |
| `GA_chs_window` | `0x004855F0` | 109 | `sub_4855F0` | `CMScene::SetFogParam(Game[3026], this[18], a2, 0,0,0)`（**设雾参数**）； |
| `GA_chs_window` | `0x00485750` | 55 | `sub_485750` | `sub_47A6C0(this, a2, 0x50, a3[0], a3[1], a4)` 基类构造 → vtable **`0x4D5858`**；`this[420] = 1`（`+0x690`）。 |
| `GA_chs_window` | `0x004857B0` | 11 | `sub_4857B0` | 写 vtable `0x4D5858` 后尾跳 `0x47C090`（基类析构）。 |
| `GA_chs_window` | `0x00485800` | 31 | `sub_485800` | `(0,0,0)` → **零向量**（第 6 组）。 |
| `GA_chs_window` | `0x00485830` | 31 | `sub_485830` | `(+1,0,0)` → **+X**。 |
| `GA_chs_window` | `0x00485860` | 31 | `sub_485860` | `(0,+1,0)` → **+Y**。 |
| `GA_chs_window` | `0x00485890` | 31 | `sub_485890` | `(0,0,+1)` → **+Z**。 |
| `GA_chs_window` | `0x004858C0` | 31 | `sub_4858C0` | `(−1,0,0)` → **−X**。 |
| `GA_chs_window` | `0x004858F0` | 31 | `sub_4858F0` | `(0,−1,0)` → **−Y**。 |
| `GA_chs_window` | `0x00485920` | 31 | `sub_485920` | 写 `0x4ED6B0 = (0, 0, -1.0f)` —— **`-Z` 轴，不是零向量**。 |
| `GA_chs_window` | `0x00485A00` | 96 | `sub_485A00` | 唯一带 **4 个参数**（`ret 0x10`）的 ctor。调 `0x47A6C0` 后装 `0x4D58E0`， |
| `GA_chs_window` | `0x00485A60` | 30 | `sub_485A60` | 标量删除析构：`sub_485A80(this)` 后 `if (a2 & 1) sub_4915F0(this)`（`operator delete`）。 |
| `GA_chs_window` | `0x00485A80` | 11 | `sub_485A80` | 装回 `0x4D58E0` 后 `jmp 0x47C090`。 |
| `GA_chs_window` | `0x00485A90` | 1484 | `sub_485A90` | **对象生命周期管理**。`CMObjMgr::SetWorldMatrix` → `UpdateMotion` → `Update` → |
| `GA_chs_window` | `0x004860B0` | 31 | `sub_4860B0` | `0x4ED7E0 = (0,0,0)`。 |
| `GA_chs_window` | `0x004860E0` | 31 | `sub_4860E0` | `0x4ED7B0 = (1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x00486110` | 31 | `sub_486110` | `0x4ED7D0 = (0, 1.0f, 0)`。 |
| `GA_chs_window` | `0x00486140` | 31 | `sub_486140` | `0x4ED7C0 = (0, 0, 1.0f)`。 |
| `GA_chs_window` | `0x00486170` | 31 | `sub_486170` | `0x4ED740 = (-1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x004861A0` | 31 | `sub_4861A0` | `0x4ED750 = (0, -1.0f, 0)`。 |
| `GA_chs_window` | `0x004861D0` | 31 | `sub_4861D0` | `0x4ED760 = (0, 0, -1.0f)`。 |
| `GA_chs_window` | `0x004862B0` | 55 | `sub_4862B0` | 3 参（`ret 0xC`），调 `0x47A6C0` 后装 `0x4D5968`，置 `[+0x690]=1`。 |
| `GA_chs_window` | `0x00486310` | 11 | `sub_486310` | `mov [ecx],0x4D5968` + `jmp 0x47C090`。 |
| `GA_chs_window` | `0x00486360` | 31 | `sub_486360` | `0x4ED890 = (0,0,0)`。 |
| `GA_chs_window` | `0x00486390` | 31 | `sub_486390` | `0x4ED860 = (1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x004863C0` | 31 | `sub_4863C0` | `0x4ED880 = (0, 1.0f, 0)`。 |
| `GA_chs_window` | `0x004863F0` | 31 | `sub_4863F0` | `0x4ED870 = (0, 0, 1.0f)`。 |
| `GA_chs_window` | `0x00486420` | 31 | `sub_486420` | `0x4ED7F0 = (-1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x00486450` | 31 | `sub_486450` | `0x4ED800 = (0, -1.0f, 0)`。 |
| `GA_chs_window` | `0x00486480` | 31 | `sub_486480` | `0x4ED810 = (0, 0, -1.0f)`。 |
| `GA_chs_window` | `0x00486560` | 58 | `sub_486560` | 3 参，`push 0x80`，装 `0x4D59F0`，**置 `[+0x690]=0`**（全族唯一为 0 的）。 |
| `GA_chs_window` | `0x004865C0` | 11 | `sub_4865C0` | `mov [ecx],0x4D59F0` + `jmp 0x47C090`。 |
| `GA_chs_window` | `0x00486610` | 31 | `sub_486610` | `0x4ED940 = (0,0,0)`。 |
| `GA_chs_window` | `0x00486640` | 31 | `sub_486640` | `0x4ED910 = (1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x00486670` | 31 | `sub_486670` | `0x4ED930 = (0, 1.0f, 0)`。 |
| `GA_chs_window` | `0x004866A0` | 31 | `sub_4866A0` | `0x4ED920 = (0, 0, 1.0f)`。 |
| `GA_chs_window` | `0x004866D0` | 31 | `sub_4866D0` | `0x4ED8A0 = (-1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x00486700` | 31 | `sub_486700` | `0x4ED8B0 = (0, -1.0f, 0)`。 |
| `GA_chs_window` | `0x00486730` | 31 | `sub_486730` | `0x4ED8C0 = (0, 0, -1.0f)`。 |
| `GA_chs_window` | `0x00486810` | 55 | `sub_486810` | 3 参，`push 0x60`，装 `0x4D5A78`，`[+0x690]=1`。 |
| `GA_chs_window` | `0x00486870` | 11 | `sub_486870` | `mov [ecx],0x4D5A78` + `jmp 0x47C090`。 |
| `GA_chs_window` | `0x00486880` | 13 | `sub_486880` | **`0x4D5858[1]` 槽的 13 B 转发器**：`return sub_47EAA0((int)this, a2)`。 |
| `GA_chs_window` | `0x004868D0` | 31 | `sub_4868D0` | `0x4ED9F0 = (0,0,0)`。 |
| `GA_chs_window` | `0x00486900` | 31 | `sub_486900` | `0x4ED9C0 = (1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x00486930` | 31 | `sub_486930` | `0x4ED9E0 = (0, 1.0f, 0)`。 |
| `GA_chs_window` | `0x00486960` | 31 | `sub_486960` | `0x4ED9D0 = (0, 0, 1.0f)`。 |
| `GA_chs_window` | `0x00486990` | 31 | `sub_486990` | `0x4ED950 = (-1.0f, 0, 0)`。 |
| `GA_chs_window` | `0x004869C0` | 31 | `sub_4869C0` | `0x4ED960 = (0, -1.0f, 0)`。 |
| `GA_chs_window` | `0x004869F0` | 31 | `sub_4869F0` | `0x4ED970 = (0, 0, -1.0f)`。 |
| `GA_chs_window` | `0x00486AD0` | 55 | `sub_486AD0` | 调用 1 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00486B30` | 11 | `sub_486B30` | `mov [ecx],0x4D5B00` + `jmp 0x47C090`。 |
| `GA_chs_window` | `0x00486B80` | 31 | `sub_486B80` | `0x4EDAA0 = (0,0,0)`。 |
| `GA_chs_window` | `0x00486BB0` | 31 | `sub_486BB0` | `dword_4EDA70=+1.0f; 4EDA74=0; 4EDA78=0` → 写入 **+X 单位向量** `(1,0,0)`。 |
| `GA_chs_window` | `0x00486BE0` | 31 | `sub_486BE0` | `(0, +1.0f, 0)` → **+Y 单位向量**。 |
| `GA_chs_window` | `0x00486C10` | 31 | `sub_486C10` | `(0, 0, +1.0f)` → **+Z 单位向量**。 |
| `GA_chs_window` | `0x00486C40` | 31 | `sub_486C40` | `(−1.0f, 0, 0)` → **−X 单位向量**。 |
| `GA_chs_window` | `0x00486C70` | 31 | `sub_486C70` | `(0, −1.0f, 0)` → **−Y 单位向量**。 |
| `GA_chs_window` | `0x00486CA0` | 31 | `sub_486CA0` | `(0, 0, −1.0f)` → **−Z 单位向量**。 |
| `GA_chs_window` | `0x00486D80` | 241 | `sub_486D80` | 基类构造。`sub_4915A0()` 初始化父对象；`this[2]=this[4]=this[5]=this[7]=this[8]=this[9]=0`、`this[6]=1`；写 vtable **`0x4D5B88`**；`this[1]=a3`（场景）、`this[3]=a2`（宿主节点）。然后 `sub_43B940(a3, &v13, 4)` 查表：`idx = 4*(handle & 0xFFF)`，若 `*(a3[125]+idx) == (v13[1] & 0xFFFFF)` 则 `v8 = *(a3[124]+4*idx)`（**对象指针查表命中**），否则 `v8 = 0`。 |
| `GA_chs_window` | `0x00486EA0` | 11 | `sub_486EA0` | 写 vtable `0x4D5B88` 后尾跳 `sub_4915D0`（父类析构）。**3 条指令：`mov [ecx],0x4d5b88` + `jmp 0x4915d0`。** |
| `GA_chs_window` | `0x00486EC0` | 6 | `sub_486EC0` | **`return &dword_4EDB50;`** —— 返回**零向量 `(0,0,0)` 的地址**。 |
| `GA_chs_window` | `0x00486ED0` | 440 | `sub_486ED0` | **摄像机抖动的每帧更新**。前置条件：`this[1]->[2218] == 1`（**场景处于特定模式**）且 `this[6] != 0`。 |
| `GA_chs_window` | `0x00487090` | 79 | `sub_487090` | **抖动收尾 / 状态复原**。`v3 = (this[8] != scene[1954])`；若 `scene[2218]==1`：`this[7]` 置位则 `sub_43D7F0(scene[2640])`（复原相机），否则**若 `this[8] == scene[1954]` 直接 return**（无变化不做事）；最后 `v3` 为真则 `sub_42DA20(scene, 0)`。 |
| `GA_chs_window` | `0x00487120` | 31 | `sub_487120` | `(0,0,0)` → **零向量**（第 2 组的零向量）。 |
| `GA_chs_window` | `0x00487150` | 31 | `sub_487150` | `(1,0,0)` → **+X**。 |
| `GA_chs_window` | `0x00487180` | 31 | `sub_487180` | `(0,1,0)` → **+Y**。 |
| `GA_chs_window` | `0x004871B0` | 31 | `sub_4871B0` | `(0,0,1)` → **+Z**。 |
| `GA_chs_window` | `0x004871E0` | 31 | `sub_4871E0` | `(−1,0,0)` → **−X**。 |
| `GA_chs_window` | `0x00487210` | 31 | `sub_487210` | `(0,−1,0)` → **−Y**。 |
| `GA_chs_window` | `0x00487240` | 31 | `sub_487240` | `(0,0,−1)` → **−Z**。 |

> 其余 970 个见 `01-summaries/domains.json`。


## unknown

**未分类** — 暂无足够线索，待深挖

总 1163 个函数（business 905，待命名 905，仍黑盒 168）

> 另有 258 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00402070` | 96 | `sub_402070` | 调用 1 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x004020D0` | 83 | `sub_4020D0` | 调 `CGMan::Show` + `sub_402130`。 |
| `GA_chs_window` | `0x00402130` | 567 | `sub_402130` | `0x004020D0` 的实现体，含 `CGMan::Show`。 |
| `GA_chs_window` | `0x00402370` | 108 | `sub_402370` | 调 `CGMan::Move`。 |
| `GA_chs_window` | `0x004023F0` | 179 | `sub_4023F0` | 调用 SetCapture；调用 2 个内部函数；被 4 处调用 |
| `GA_chs_window` | `0x004024B0` | 181 | `sub_4024B0` | 调用 ReleaseCapture, SetCapture；调用 2 个内部函数；被 4 处调用 |
| `GA_chs_window` | `0x00402670` | 108 | `sub_402670` | 调用 2 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x004026E0` | 103 | `sub_4026E0` | 调用 2 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x004029F0` | 99 | `sub_4029F0` | 无具名调用，转调 `sub_402DB0`。 |
| `GA_chs_window` | `0x00402A60` | 113 | `sub_402A60` | 调 `CGMan::SetEffect` + `sub_402AE0`。 |
| `GA_chs_window` | `0x00402AE0` | 707 | `sub_402AE0` | `0x00402A60` 的实现体，含 `CGMan::SetEffect` + `CGMan::Show`。 |
| `GA_chs_window` | `0x00403000` | 61 | `sub_403000` | 无具名调用、无字符串。 |
| `GA_chs_window` | `0x00403300` | 83 | `sub_403300` | **本批最重要的枢纽函数**：6 个下游 |
| `GA_chs_window` | `0x00403360` | 33 | `sub_403360` | 极简转发。 |
| `GA_chs_window` | `0x00403390` | 20 | `sub_403390` | 调 `CDS::CloseWave` —— 关闭波形。 |
| `GA_chs_window` | `0x004033B0` | 98 | `sub_4033B0` | **`CDS::OpenWave` + `CDS::CloseWave` 组合**，参数 `LPCSTR lpString2` |
| `GA_chs_window` | `0x00403480` | 13 | `sub_403480` | 调 `CDS::PauseWave`。 |
| `GA_chs_window` | `0x00403490` | 30 | `sub_403490` | 调 `CDS::StopWave`。 |
| `GA_chs_window` | `0x004034B0` | 46 | `sub_4034B0` | 调 `CDS::CloseWave`（与 `0x00403390` 同目标，但多一层处理）。 |
| `GA_chs_window` | `0x00403520` | 23 | `sub_403520` | 调 `CDS::IsPlaying` —— **查询播放状态**。 |
| `GA_chs_window` | `0x00403540` | 32 | `sub_403540` | 调 `CDS::SetFadeOut` —— **设置淡出**（参数是淡出时长/步数）。 |
| `GA_chs_window` | `0x004035E0` | 86 | `sub_4035E0` | 调 `CIdxRead::CIdxRead` —— **索引读取器构造**。 |
| `GA_chs_window` | `0x00403640` | 499 | `sub_403640` | **`CIdxRead` 的完整使用链**： |
| `GA_chs_window` | `0x004039C0` | 583 | `sub_4039C0` | **聚合构造函数**：14 个下游，含 **4 个类的构造**： |
| `GA_chs_window` | `0x00403C10` | 30 | `sub_403C10` | 先 `call 0x403C50`（析构体），再 `test byte [esp+8],1` 检查 delete 标志，非 0 则 `sub_403300` 释放内存，返回 `this`。 |
| `GA_chs_window` | `0x00403C30` | 31 | `sub_403C30` | 调用 ??1CGMan@@UAE@XZ；虚表槽 off_004D36C4[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x00403C50` | 446 | `sub_403C50` | **与 `0x004039C0` 对称的聚合析构**：8 个下游，含 |
| `GA_chs_window` | `0x00403E10` | 1869 | `sub_403E10` | **按脚本初始化整个游戏对象**。11 个下游、**12 个具名符号**： |
| `GA_chs_window` | `0x00404560` | 53 | `sub_404560` | 标志检查后按序 push 3 个参数，`mov ecx,[ecx+0x18]` 后 `call [edx+0x1c]`。`ret 0xC`。 |
| `GA_chs_window` | `0x004045A0` | 48 | `sub_4045A0` | 同上但 2 参，`call [edx+0x20]`，`ret 8`。 |
| `GA_chs_window` | `0x004045D0` | 39 | `sub_4045D0` | 无参数，`jmp [edx+0x24]`（尾调用）；未就绪时 `or eax,0xFFFFFFFF` 返回 `-1`。 |
| `GA_chs_window` | `0x00404600` | 92 | `sub_404600` | 先 2 参转发 `[edx+0x28]`；然后**核心分支**：若 `(WORD)a2 == 0x9C42`（**VK_F11？实为键码 0x9C42**）且 |
| `GA_chs_window` | `0x00404660` | 36 | `sub_404660` | `jmp [edx+0x2C]`，未就绪时直接 `ret`。 |
| `GA_chs_window` | `0x00404690` | 43 | `sub_404690` | 1 参，`call [edx+0x30]`，`ret 4`。 |
| `GA_chs_window` | `0x004046C0` | 67 | `sub_4046C0` | **先走静态处理器 `CGMan::OnKeyDown(h, key)`，再把同样两个参数转发给内层 `[edx+0x34]`**。 |
| `GA_chs_window` | `0x00404710` | 48 | `sub_404710` | 2 参 → `[edx+0x38]`，`ret 8`。 |
| `GA_chs_window` | `0x00404740` | 53 | `sub_404740` | 3 参 → `[edx+0x3C]`，`ret 0xC`。 |
| `GA_chs_window` | `0x00404780` | 75 | `sub_404780` | `CGMan::OnLButtonDown(h, x, y)` 静态前置 → 转发内层 `[edx+0x40]`，`ret 0xC`。 |
| `GA_chs_window` | `0x004047D0` | 75 | `sub_4047D0` | `CGMan::OnLButtonUp` 静态前置 → 内层 `[edx+0x44]`。 |
| `GA_chs_window` | `0x00404820` | 53 | `sub_404820` | 3 参 → `[edx+0x4C]`。 |
| `GA_chs_window` | `0x00404860` | 53 | `sub_404860` | 3 参 → `[edx+0x50]`。 |
| `GA_chs_window` | `0x004048A0` | 53 | `sub_4048A0` | 3 参 → `[edx+0x48]`。**注意槽序与内层偏移不同序**（`+0x40` 槽 → inner `+0x48`， |
| `GA_chs_window` | `0x004048E0` | 58 | `sub_4048E0` | 唯一 4 参槽，→ inner `+0x54`，`ret 0x10`。 |
| `GA_chs_window` | `0x00404920` | 89 | `sub_404920` | **带条件跳过**：`if (*(inner+8) != 9)` 才调 `CGMan::OnMouseMove`； |
| `GA_chs_window` | `0x00404980` | 53 | `sub_404980` | 3 参 → inner `+0x5C`。 |
| `GA_chs_window` | `0x004049C0` | 75 | `sub_4049C0` | `CGMan::OnRButtonDown` 静态前置 → 内层 `[edx+0x60]`。 |
| `GA_chs_window` | `0x00404A10` | 53 | `sub_404A10` | 3 参 → inner `+0x64`。 |
| `GA_chs_window` | `0x00404A50` | 185 | `sub_404A50` | **本批的关键消息处理函数**。汇编用减法链实现 switch： |
| `GA_chs_window` | `0x00404B10` | 11 | `sub_404B10` | `mov ecx,[ecx+0x338]` 后 `jmp 0x403640`（尾调用）。 |
| `GA_chs_window` | `0x00404B20` | 475 | `sub_404B20` | 设备状态机。`this+0x31C` 非空则跳到 `0x404CAA` 分支； |
| `GA_chs_window` | `0x00404D20` | 47 | `sub_404D20` | 1 参 → inner `+0x18`，`ret 4`；未就绪时 `eax=0`。这是**虚表上界**那一槽。 |
| `GA_chs_window` | `0x00404D50` | 69 | `sub_404D50` | 遍历 `this+0x310` 的内层对象链（`esi=[esi+4]` 直到回到头，典型的 `std::list` 迭代）， |
| `GA_chs_window` | `0x00404DA0` | 349 | `sub_404DA0` | **最重要的初始化槽**。`this+0x344 & 2` 已置则走 `CGMan::ValidateDevice(*(this+0x178))`； |
| `GA_chs_window` | `0x00404F40` | 63 | `sub_404F40` | 遍历内层链，对首个对象调 `[edx+0x14]`；最后 `CGMan::InvalidateDevice(*(this+0x32C))`。 |
| `GA_chs_window` | `0x00404F80` | 77 | `sub_404F80` | 与 `0x404F40` 同构的链表遍历 + 单目标调用。 |
| `GA_chs_window` | `0x00404FD0` | 126 | `sub_404FD0` | 同族的第三个链表遍历分发。 |
| `GA_chs_window` | `0x00405050` | 73 | `sub_405050` | 文档未提取到完整函数体。 |
| `GA_chs_window` | `0x004055B0` | 32 | `sub_4055B0` | 转调 `sub_403840`。 |
| `GA_chs_window` | `0x00405AC0` | 425 | `sub_405AC0` | `CIdxRead::OpenSection` + `CIdxRead::impl_GetStrFromKey` + STL |
| `GA_chs_window` | `0x00405C70` | 1354 | `sub_405C70` | 大型函数；调用 ?SetDeviceClearParam@CD3DFrame@@QBEJKKMK@Z, ?FlushDebugStr@@YAXXZ；调用 19 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x00406630` | 164 | `sub_406630` | **本批唯一带 `HINSTANCE` 参数的函数** —— 从 EXE 资源节加载资源。 |
| `GA_chs_window` | `0x00406720` | 24 | `sub_406720` | 极简取值。 |
| `GA_chs_window` | `0x00406740` | 34 | `sub_406740` | 调 `sub_403300`。 |
| `GA_chs_window` | `0x00406770` | 33 | `sub_406770` | 极简取值。 |
| `GA_chs_window` | `0x004067A0` | 77 | `sub_4067A0` | 调 `sub_403300`。 |
| `GA_chs_window` | `0x004067F0` | 512 | `sub_4067F0` | **本批 STL 符号最密的函数**： |
| `GA_chs_window` | `0x00406A40` | 95 | `sub_406A40` | 无具名调用。 |
| `GA_chs_window` | `0x00406AA0` | 28 | `sub_406AA0` | 极简。 |
| `GA_chs_window` | `0x00406AC0` | 219 | `sub_406AC0` | **`CMem::CMem` 构造 + `CMem::Free`** 同时出现 —— 构造时带清理逻辑。 |
| `GA_chs_window` | `0x00406BA0` | 265 | `sub_406BA0` | 调 `CMem::Free` —— 释放 CMem 持有内存。 |
| `GA_chs_window` | `0x00406CB0` | 85 | `sub_406CB0` | 含 `CMem::~CMem`。 |
| `GA_chs_window` | `0x00406D10` | 42 | `sub_406D10` | ★ 首字节清 0、`this[1]`/`this[2]` 清 0、 |
| `GA_chs_window` | `0x00406D40` | 58 | `sub_406D40` | 被 1 处调用 |
| `GA_chs_window` | `0x00406D80` | 123 | `sub_406D80` | ★ **析构器**：`sub_403300(+588)` 释放，清 `+588/592/596`， |
| `GA_chs_window` | `0x00406E00` | 739 | `sub_406E00` | 接收 `char*` + `uint` + `const void*`，7 个局部变量。 |
| `GA_chs_window` | `0x004070F0` | 63 | `sub_4070F0` | 取 `this[2]`（`_Len`）为目标缓冲，`qmemcpy` 式复制。 |
| `GA_chs_window` | `0x00407130` | 186 | `sub_407130` | ★ **追加**。含 `_Xlen()` 上界检查、`0xFF` 标记特判、 |
| `GA_chs_window` | `0x004071F0` | 156 | `sub_4071F0` | ★ **赋值**，与 append 同构但走 `std::string::_Tidy(1)` 释放。 |
| `GA_chs_window` | `0x004072B0` | 282 | `sub_4072B0` | ★ **改变长度并填充**。同样有 `_Xlen()`、`0xFF` 特判、`_Res` 检查。 |
| `GA_chs_window` | `0x004073E0` | 162 | `sub_4073E0` | ★ **预分配**：`v2 = a2 | 0x1F`（**向上取整到 32 的边界之上**）， |
| `GA_chs_window` | `0x004079E0` | 31 | `sub_4079E0` | 被 1 处调用 |
| `GA_chs_window` | `0x00407A10` | 31 | `sub_407A10` | 被 1 处调用 |
| `GA_chs_window` | `0x00407A40` | 31 | `sub_407A40` | 被 1 处调用 |
| `GA_chs_window` | `0x00407A70` | 31 | `sub_407A70` | 被 1 处调用 |
| `GA_chs_window` | `0x00407AA0` | 31 | `sub_407AA0` | 被 1 处调用 |
| `GA_chs_window` | `0x00407AD0` | 31 | `sub_407AD0` | 被 1 处调用 |
| `GA_chs_window` | `0x00407B00` | 31 | `sub_407B00` | 被 1 处调用 |
| `GA_chs_window` | `0x00407BE0` | 294 | `sub_407BE0` | 调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00407F60` | 569 | `sub_407F60` | ★ **`CIdxRead` 驱动的资源加载**：`CIdxRead *v5`、`CGMan *v8` 显式类型。 |
| `GA_chs_window` | `0x004081A0` | 514 | `sub_4081A0` | 调用 ?OpenGObj@CGMan@@QAEPAXPBDH@Z, ?GetIntFromKey@CIdxRead@@QBEHPBD@Z, ?OpenSection@CIdxRead@@QBEHPBD@Z, ?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z；调用 7 个内部函数；被 3 处调用 |
| `GA_chs_window` | `0x00408720` | 136 | `sub_408720` | 调用 ??1CMem@@UAE@XZ；调用 1 个内部函数；被 4 处调用 |
| `GA_chs_window` | `0x004087B0` | 614 | `sub_4087B0` | 调用 ?CloseGObj@CGMan@@QAEXPAX@Z, ?IsShow@CGMan@@QAEHPAX@Z, ?LockRatButton@CGMan@@QAEJPAXJH@Z, ?Move@CGMan@@QAEHPAXJJI@Z；调用 1 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x00409040` | 221 | `sub_409040` | 调用 ?CloseGObj@CGMan@@QAEXPAX@Z, ?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z, ?SetPriority@CGMan@@QAEHPAXK@Z；调用 2 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x00409250` | 233 | `sub_409250` | 调用 ?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z；被 1 处调用 |
| `GA_chs_window` | `0x00409340` | 293 | `sub_409340` | 调用 ?CloseGObj@CGMan@@QAEXPAX@Z；调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00409470` | 547 | `sub_409470` | 调用 ?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z, ?OpenSection@CIdxRead@@QBEHPBD@Z；调用 7 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x004096A0` | 76 | `sub_4096A0` | ★ 位标志分派：`v3 = a1[7]; if ((v3 & 0x20) || !(v3 & 0x40)) return 0;` |
| `GA_chs_window` | `0x004096F0` | 242 | `sub_4096F0` | 调用 5 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00409A50` | 728 | `sub_409A50` | ★ `CGMan *v3` + `CIdxRead *v4` + `StrFromKey`，含两个 `kr04_4`/`kr08_4` |
| `GA_chs_window` | `0x00409D30` | 511 | `sub_409D30` | 调用 ?CloseGObj@CGMan@@QAEXPAX@Z, ?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z；调用 6 个内部函数；被 2 处调用 |
| `GA_chs_window` | `0x0040A250` | 132 | `sub_40A250` | ★ **消息分派器**：按 `a1` 的值分支，实测有 `18241`、`18603` 等常量。 |
| `GA_chs_window` | `0x0040A8C0` | 54 | `sub_40A8C0` | 被 1 处调用 |
| `GA_chs_window` | `0x0040A920` | 307 | `sub_40A920` | 调用 4 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040AB10` | 1661 | `sub_40AB10` | 大型函数；调用 ??0CGMan@@QAE@XZ, ?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z, ?OpenGObj@CGMan@@QAEPAXPBDH@Z, ??0CIdxRead@@QAE@ABV0@@Z；虚表槽 off_004D3810[0x04]；调用 21 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040B190` | 36 | `sub_40B190` | ★ **`__fastcall`**（本批唯一），清 `+0`/`+12`，`+16` 取 `HIBYTE(a1)`。 |
| `GA_chs_window` | `0x0040B1C0` | 73 | `sub_40B1C0` | ★ **`std::vector` 元素个数**：`v3 = *(_DWORD*)(result+4)`， |
| `GA_chs_window` | `0x0040B210` | 44 | `sub_40B210` | ★ `v5 = (_DWORD*)(this[1] + 796)`，写 4 个 dword = `{a2, a3, 1, a4}`。 |
| `GA_chs_window` | `0x0040B240` | 75 | `sub_40B240` | 两者**逐行同构**（`result = *(this+20)`、`>> 2` 求个数、循环查找）。 |
| `GA_chs_window` | `0x0040B290` | 75 | `sub_40B290` | 调用 ?EnableRatButton@CGMan@@QAEJPAXJH@Z；被 4 处调用 |
| `GA_chs_window` | `0x0040B2E0` | 44 | `sub_40B2E0` | 虚表槽 off_004D3810[0x38]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040B310` | 24 | `sub_40B310` | 薄封装；虚表槽 off_004D3810[0x44]；调用 1 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040B5A0` | 155 | `sub_40B5A0` | 调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x0040B640` | 56 | `sub_40B640` | ★ **遍历析构 + 释放**，**元素步长 60 字节**。 |
| `GA_chs_window` | `0x0040B680` | 19 | `sub_40B680` | ★ **`vector` 元素个数（8 字节元素）**： |
| `GA_chs_window` | `0x0040B6F0` | 33 | `sub_40B6F0` | 见铁证 3。`while (p != end) { 0x408720(p); p += 0x3C; }`。 |
| `GA_chs_window` | `0x0040B720` | 52 | `sub_40B720` | 见铁证 4。`for (; src != end; src += 8, dst += 8) { dst[0]=src[0]; dst[1]=src[1]; }` |
| `GA_chs_window` | `0x0040B760` | 46 | `sub_40B760` | 与 `0x40B720` 同构，多一个 `test eax` 分支。 |
| `GA_chs_window` | `0x0040B790` | 863 | `sub_40B790` | 见铁证 3。用 `0x88888889` 魔数除 60 算元素数， |
| `GA_chs_window` | `0x0040BAF0` | 37 | `sub_40BAF0` | 带零检查的 8 字节步长填充。 |
| `GA_chs_window` | `0x0040BB20` | 43 | `sub_40BB20` | 同 `0x40BAF0` 的另一版。 |
| `GA_chs_window` | `0x0040BB50` | 389 | `sub_40BB50` | 调 `??0CMem@@QAE@ABV0@@Z`（**`CMem` 拷贝构造**，IksBase）+ 4 内部函数 + `0x403140`。 |
| `GA_chs_window` | `0x0040BCF0` | 279 | `sub_40BCF0` | 7 内部调用，含 3 个 CRT（`0x49438C` `0x4945B8` `0x494EA0`）。 |
| `GA_chs_window` | `0x0040BE10` | 30 | `sub_40BE10` | **标准 deleting dtor**： |
| `GA_chs_window` | `0x0040BE30` | 226 | `sub_40BE30` | 调 `??1CMem@@UAE@XZ`（`CMem` 析构）+ 3 内部函数；IAT `0x4D32C8`。 |
| `GA_chs_window` | `0x0040BF30` | 535 | `sub_40BF30` | 调 `??4CMem@@QAEAAV0@ABV0@@Z`（**`CMem` 赋值**）+ 10 内部函数 + |
| `GA_chs_window` | `0x0040C150` | 38 | `sub_40C150` | 8 字节成对拷贝的第三个变体。 |
| `GA_chs_window` | `0x0040C1D0` | 36 | `sub_40C1D0` | 装 **`0x4D391C` = `std::ios_base` 虚表**（安装点 `0x40C1EB`）。 |
| `GA_chs_window` | `0x0040C610` | 57 | `sub_40C610` | 见铁证 2。遍历 `0x4D3A64` / `0x4D3A94` / `0x4D3AC4` 三张表， |
| `GA_chs_window` | `0x0040C680` | 231 | `sub_40C680` | 装 `0x4D387C`（facet）+ `0x4D3AF0`（basic_ios），**双 vptr = 多继承**。 |
| `GA_chs_window` | `0x0040C790` | 181 | `sub_40C790` | 装 `0x4D3AF0` + `0x4D387C`（安装点 `0x40C7AF` / `0x40C831`）。 |
| `GA_chs_window` | `0x0040C850` | 42 | `sub_40C850` | `CGMan::UpdateObjects(this[3], (__int64)(a2 * 1000.0))` —— **`a2*1000` 秒转毫秒**。 |
| `GA_chs_window` | `0x0040C880` | 697 | `sub_40C880` | 调 `??0CIdxRead@@QAE@XZ` `??0CMem@@QAE@XZ` `??1CMem@@UAE@XZ` 等； |
| `GA_chs_window` | `0x0040D290` | 113 | `sub_40D290` | `18501` 处理，期望 ID 在 `*(this+28)`。 |
| `GA_chs_window` | `0x0040D310` | 224 | `sub_40D310` | 8 内部调用；IAT `0x4D30B8`（**`CGMan::SetEffect`**）`0x4D3328`（`CDS::SetFadeOut`） |
| `GA_chs_window` | `0x0040D440` | 173 | `sub_40D440` | 6 组两两比对 `[ecx+0x58]` vs `[ecx+0x20]`、`[ecx+0x5C]` vs `[ecx+0x24]` …， |
| `GA_chs_window` | `0x0040D4F0` | 24 | `sub_40D4F0` | 1 次内部调用。 |
| `GA_chs_window` | `0x0040D510` | 24 | `sub_40D510` | 同构。 |
| `GA_chs_window` | `0x0040D530` | 24 | `sub_40D530` | 同构。 |
| `GA_chs_window` | `0x0040D550` | 130 | `sub_40D550` | 调 `?EnableRatButton@CGMan@@QAEJPAXJH@Z` `?LockRatButton@CGMan`； |
| `GA_chs_window` | `0x0040D5E0` | 24 | `sub_40D5E0` | 同 `0x40D4F0` 族。 |
| `GA_chs_window` | `0x0040D790` | 137 | `sub_40D790` | 调 `?LockRatButton@CGMan`（IAT `0x4D309C`），**5 个调用者**。 |
| `GA_chs_window` | `0x0040D820` | 282 | `sub_40D820` | 调 `?EnableRatButton@CGMan` + `?LockRatButton@CGMan`。 |
| `GA_chs_window` | `0x0040D970` | 35 | `sub_40D970` | 装 `0x4D3B94`（安装点 `0x40D98A`）；`[eax+0x18] = 0xFFFFFFFF`。 |
| `GA_chs_window` | `0x0040DA30` | 917 | `sub_40DA30` | 大型函数；调用 ??0CGMan@@QAE@XZ, ?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z, ?OpenGObj@CGMan@@QAEPAXPBDH@Z, ?SetRatExclusiveMode@CGMan@@QAEJPAXH@Z；虚表槽 off_004D3B94[0x04]；调用 6 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040DDD0` | 67 | `sub_40DDD0` | `[ecx+0x18] - 0x6E` 后两次 `dec` 三分支，否则 `[eax+8] = 5`。 |
| `GA_chs_window` | `0x0040DE20` | 193 | `sub_40DE20` | 调用 ?IsShow@CGMan@@QAEHPAX@Z, ?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z；虚表槽 off_004D3B94[0x68]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040DF40` | 39 | `sub_40DF40` | 装 `0x4D3C34`（安装点 `0x40DF5E`）。 |
| `GA_chs_window` | `0x0040E0B0` | 833 | `sub_40E0B0` | 大型函数；调用 ??0CGMan@@QAE@XZ, ?CloseGObj@CGMan@@QAEXPAX@Z, ?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z, ?OpenGObj@CGMan@@QAEPAXPBDH@Z；虚表槽 off_004D3C34[0x04]；调用 5 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040E400` | 18 | `sub_40E400` | `if ([ecx+0x18] == 0x6C) { 0x40B210(1,1,0); }`。 |
| `GA_chs_window` | `0x0040E420` | 225 | `sub_40E420` | 调用 ?IsShow@CGMan@@QAEHPAX@Z, ?Show@CGMan@@QAEHPAXH@Z；虚表槽 off_004D3C34[0x68]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040E550` | 29 | `sub_40E550` | 装 `0x4D3CD4`（安装点 `0x40E564`）。 |
| `GA_chs_window` | `0x0040E5F0` | 694 | `sub_40E5F0` | `0x40C310` 的同构版本（B）。 |
| `GA_chs_window` | `0x0040E8B0` | 39 | `sub_40E8B0` | `ecx = [ecx+4] + 0x31C`；`[ecx] = 8`；`edx = 1` 起循环。 |
| `GA_chs_window` | `0x0040E8E0` | 98 | `sub_40E8E0` | `18501` 处理，期望 ID 在 `*(this+16)`。 |
| `GA_chs_window` | `0x0040E950` | 59 | `sub_40E950` | `a2 == 27`（ESC）且 `this[5]&1 == 0` 时置 `this[5] |= 1`。 |
| `GA_chs_window` | `0x0040E9C0` | 311 | `sub_40E9C0` | 装 `0x4D387C` + `0x4D3DD8`（安装点 `0x40E9CB` / `0x40E9E9`）。 |
| `GA_chs_window` | `0x0040EB20` | 70 | `sub_40EB20` | 装 `0x4D3DD8` + `0x4D387C`（安装点 `0x40EB3D` / `0x40EB54`）。 |
| `GA_chs_window` | `0x0040EB70` | 520 | `sub_40EB70` | 调用 ??0CGMan@@QAE@XZ, ?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z, ??0CMem@@QAE@XZ, ??1CMem@@UAE@XZ；虚表槽 off_004D3DD8[0x04]；调用 5 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040FAE0` | 86 | `sub_40FAE0` | 调用 ??1CIdxRead@@UAE@XZ；虚表槽 off_004D36C0[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x0040FB40` | 17 | `sub_40FB40` | **装 `0x4D36C0`**（安装点 `0x40FB49`）—— 这是 `CAppFrame` 家族的虚表地址！ |
| `GA_chs_window` | `0x0040FB60` | 255 | `sub_40FB60` | 调 `?Close@CIdxRead@@QAEXXZ`（IAT `0x4D3318`）。 |
| `GA_chs_window` | `0x0040FC60` | 498 | `sub_40FC60` | 调 **`IsBadWritePtr`**（IAT `0x4D33D8`，KERNEL32）+ `0x4954EE`。 |
| `GA_chs_window` | `0x0040FE80` | 246 | `sub_40FE80` | 2 内部调用。 |
| `GA_chs_window` | `0x0040FF90` | 1734 | `sub_40FF90` | 调 `0x40FE80` + `0x4954EE`；IAT `0x4D32B4`(CMem 赋值) `0x4D32C0` `0x4D32C4`。 |
| `GA_chs_window` | `0x00410A30` | 85 | `sub_410A30` | 调 `CGMan::UpdateObjects` + `sub_410CA0` + `sub_412470`。 |
| `GA_chs_window` | `0x00410A90` | 90 | `sub_410A90` | 调 `sub_403490`（**`CDS::StopWave`**，见批次 `3e2124106847`）、 |
| `GA_chs_window` | `0x00410BA0` | 27 | `sub_410BA0` | 转调 `sub_4023F0`（该函数在批次 `3e2124106847` 里是 `CGMan::Move` 族）。 |
| `GA_chs_window` | `0x00410BC0` | 27 | `sub_410BC0` | 转调 `sub_4024B0`，与 `0x00410BA0` 是同尺寸孪生体（不同下游）。 |
| `GA_chs_window` | `0x00410BE0` | 179 | `sub_410BE0` | 调 `?Show@CGMan@@QAEHPAXH@Z`（IAT `0x4D30DC`）+ 1 内部函数。 |
| `GA_chs_window` | `0x00410CA0` | 956 | `sub_410CA0` | 大型函数；调用 ??0CIdxRead@@QAE@ABV0@@Z, ??1CIdxRead@@UAE@XZ, ?GetIntFromKey@CIdxRead@@QBEHPBD@Z, ?OpenSection@CIdxRead@@QBEHPBD@Z；引用字符串 `BLOCK%d`；调用 14 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00411060` | 93 | `sub_411060` | 调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x004110C0` | 393 | `sub_4110C0` | 调用 IsBadWritePtr；调用 1 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00411250` | 554 | `sub_411250` | 调 `CGMan::SetEffect` 与 `CGMan::Show`，并调 `sub_402A60`（后者也在本批另一模块里 |
| `GA_chs_window` | `0x00411480` | 353 | `sub_411480` | **本批第一个完整的脚本资源加载模式**： |
| `GA_chs_window` | `0x004115F0` | 889 | `sub_4115F0` | **ADV 对话的核心命令处理器**，完整逻辑已读出： |
| `GA_chs_window` | `0x00411970` | 333 | `sub_411970` | 与 `0x00411480` **同构**（同 4 个具名调用、同 `"%03d"`/`"%s%s%s"` 串）， |
| `GA_chs_window` | `0x00411AC0` | 234 | `sub_411AC0` | 无具名调用、无字符串，仅调 `0x00411BB0`。 |
| `GA_chs_window` | `0x00411BB0` | 707 | `sub_411BB0` | 同族加载模式（`OpenSection`/`GetStrFromKey`/`OpenGObj`/`CloseGObj`）， |
| `GA_chs_window` | `0x00411E80` | 811 | `sub_411E80` | 同样含 `CGMan::Move` + `OpenGObj`/`CloseGObj`， |
| `GA_chs_window` | `0x004121F0` | 156 | `sub_4121F0` | 无具名调用、无字符串，简单取值/置值。 |
| `GA_chs_window` | `0x00412290` | 479 | `sub_412290` | **`CMem` 构造 + 析构成对出现**（`CMem::CMem` / `CMem::~CMem`）， |
| `GA_chs_window` | `0x00412470` | 249 | `sub_412470` | **本批唯一的 `__usercall` 形态**（参数在 `ecx`/`edi` 而非栈）， |
| `GA_chs_window` | `0x00412570` | 144 | `sub_412570` | 调 **`CMem::Free`** —— 释放对话缓冲。 |
| `GA_chs_window` | `0x00412600` | 232 | `sub_412600` | 以 `_BYTE *` 为 `this`，接受 `char *` —— 文本/字节串的设置操作。 |
| `GA_chs_window` | `0x00412720` | 28 | `sub_412720` | 虚表槽 off_004D3DD8[0x18]；调用 1 个内部函数；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x00412740` | 36 | `sub_412740` | 极简取值转发。 |
| `GA_chs_window` | `0x00412840` | 957 | `sub_412840` | `0x40C310` 的同构版本（C），体量最大。 |
| `GA_chs_window` | `0x00412C00` | 266 | `sub_412C00` | 调 `CGMan::SetEffect` —— 给对话文本设置显示特效（淡入/打字机等）。 |
| `GA_chs_window` | `0x00412D20` | 49 | `sub_412D20` | 见上文。ESC + `bit25` 一次性置位 + `CGMan::SetEffect(..., 2, 0,0,0)`。 |
| `GA_chs_window` | `0x00412D60` | 159 | `sub_412D60` | `18501` 处理，期望 ID 在 `*(this+20)`。 |
| `GA_chs_window` | `0x00412E30` | 172 | `sub_412E30` | **子对象构造**：`CDShow::CDShow` + `CD3DCursor::CD3DCursor` + `CD3DCursor::Show`， |
| `GA_chs_window` | `0x00412F00` | 181 | `sub_412F00` | `0x00412E30` 的**析构对应物**：`CDShow::~CDShow` + `CD3DCursor::~CD3DCursor`， |
| `GA_chs_window` | `0x00412FC0` | 765 | `sub_412FC0` | **本批具名符号最密（9 个）**： |
| `GA_chs_window` | `0x004132C0` | 309 | `sub_4132C0` | **本批具名调用最多的函数（6 个）**，全部是 `CDShow`/`CD3DFrame` 的显示控制： |
| `GA_chs_window` | `0x00413400` | 66 | `sub_413400` | **完整读出的中断处理**： |
| `GA_chs_window` | `0x00413450` | 57 | `sub_413450` | 同 `CDShow::Abort` + `CD3DFrame::Pause` 组合，4 参数版本。 |
| `GA_chs_window` | `0x00413490` | 73 | `sub_413490` | 调 **`CDShow::Release_impl`** + `CD3DFrame::Pause` —— 释放显示资源。 |
| `GA_chs_window` | `0x00413510` | 35 | `sub_413510` | 极简取值。 |
| `GA_chs_window` | `0x00413560` | 161 | `sub_413560` | 调 `sub_403300` + `sub_406740`（后者在批次 `3e2124106847` 里是同类复位）。 |
| `GA_chs_window` | `0x00413680` | 2521 | `sub_413680` | 大型函数；调用 ??0CGMan@@QAE@XZ, ?CloseGObj@CGMan@@QAEXPAX@Z, ?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z, ?OpenGObj@CGMan@@QAEPAXPBDH@Z；虚表槽 off_004D3FD8[0x04]；调用 15 个内部函数；无内部调用者（入口/回调/导出） |

> 其余 705 个见 `01-summaries/domains.json`。


## render2d

**2D 渲染** — GObj 对象 / 图像解码 / 混合模式 / 裁剪 / 绘制队列

总 991 个函数（business 793，待命名 698，仍黑盒 9）

> 另有 198 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `Iks2DGrp` | `0x62081010` | 16 | `sub_62081010` | `dword_62123080 = 6 * dword_62123084`；是 `sub_62081000` thunk 的实际目标，把光标槽位数换算成 D3D8 顶点缓冲字节数。 |
| `Iks2DGrp` | `0x62081630` | 70 | `??0CDShow@@QAE@XZ` | **本作 CDShow 构造函数**（剧本文本显示器）：把 `+0`、`+4`、`+32..+60`（9 个 dword）、 |
| `Iks2DGrp` | `0x62081680` | 8 | `??1CDShow@@QAE@XZ` | ```c |
| `Iks2DGrp` | `0x62081690` | 291 | `?Release_impl@CDShow@@AAEXH@Z` | CDShow 的统一资源释放：可选恢复父窗口尺寸 → 逐个 COM 接口 Release 并置空 → `sub_62083440` 拆掉滤镜链表 → 关两个 HANDLE（线程+事件）→ 若文件被伪装(flag 0x20)则再 `CamouflageFile(...,1)` 还原 → 清 0x10/0x20 标志。 |
| `Iks2DGrp` | `0x620817C0` | 34 | `?SetParentState@CDShow@@QAEKPAUHWND__@@@Z` | 记录父 HWND 到 `+0x20`；若 `a2==NULL` 则写错误码 `0x510B0000`(1359678208) 并返回 -1。 |
| `Iks2DGrp` | `0x620817F0` | 802 | `?Load@CDShow@@QAEHPBD@Z` | 载入并初始化全屏影片：建 `IGraphBuilder`(CLSID `0E436EBB-524F-11CE-9F53-0020AF0BA770` = Filter Graph Manager)，依次 QueryInterface 出 `IMediaControl/IMediaEvent/IVideoWindow/IBasicAudio`（IID 见证据），**若扩展名 == `.pak` 则先"伪装解密"文件**，`MultiByteToWideChar` 后 `RenderFile`，把视频窗绑到父 HWND、设 `18502` 窗口样式、起 `MovieWork` 工作线程。 |
| `Iks2DGrp` | `0x62081B20` | 14 | `?RcWidth@CDShow@@AAEHABUtagRECT@@@Z` | `return rc->right - rc->left;` |
| `Iks2DGrp` | `0x62081B30` | 15 | `?RcHeight@CDShow@@AAEHABUtagRECT@@@Z` | `return rc->bottom - rc->top;` |
| `Iks2DGrp` | `0x62081B40` | 9 | `?SetLastError@CDShow@@AAEXK@Z` | `*(DWORD*)this = a2;` 写对象内错误码字段 `+0x00`。 |
| `Iks2DGrp` | `0x62081B50` | 7 | `?ResetLastError@CDShow@@AAEXXZ` | `*(_DWORD *)this = 0;` —— 错误码清零。**`AAE`** = private、`__thiscall`。 |
| `Iks2DGrp` | `0x62081B60` | 12 | `?Is@CDShow@@AAEKK@Z` | `return a2 & *(this+1);` —— 测试 flags `+0x04` 的位。 |
| `Iks2DGrp` | `0x62081B70` | 15 | `?Set@CDShow@@AAEXK@Z` | `*(this+1) |= a2;` 置 flags 位。 |
| `Iks2DGrp` | `0x62081B80` | 17 | `?Reset@CDShow@@AAEXK@Z` | `*(this+1) &= ~a2;` 清 flags 位。 |
| `Iks2DGrp` | `0x62081BA0` | 8 | `?Release@CDShow@@QAEXXZ` | `CDShow::Release_impl(this, 1);` —— **公开的 `Release` 是 `Release_impl(this, 1)` 的薄封装**。 |
| `Iks2DGrp` | `0x62081BB0` | 3 | `?GetLastError@CDShow@@QAEKXZ` | `return *(_DWORD *)this;` —— 返回 `+0x00` 的错误码。 |
| `Iks2DGrp` | `0x62081BC0` | 10 | `?GetMovieLoaded@CDShow@@QAEHXZ` | `return (flags >> 4) & 1;` —— 查询"影片已载入"位 0x10。 |
| `Iks2DGrp` | `0x62081BD0` | 123 | `?Play@CDShow@@QAEHHJ@Z` | 播放：`IVideoWindow::put_AutoShow(-1)`? 先经 `IMediaPosition`(IID `56A868B3`) 取接口设 `put_CurrentPosition(a3)`（跳转起点），再 `IMediaControl::Run()`，成功则清 flags 0x02。返回 1/0。 |
| `Iks2DGrp` | `0x62081C50` | 32 | `?Pause@CDShow@@QAEHXZ` | 清错误码后，若 `IMediaControl` 存在则调其 vtable `+32`（Pause），HRESULT>=0 返回真。 |
| `Iks2DGrp` | `0x62081C70` | 103 | `?Stop@CDShow@@QAEHXZ` | 停播：`IMediaControl::Stop(vt+36)` → 经 `IMediaPosition`? 把时间基准 `+0x148/+0x148+4` 回写、经 `IBasicAudio`/视频窗 `+56` 恢复、`IVideoWindow::put_Visible(-1)`(vt+76)，成功返回 1。 |
| `Iks2DGrp` | `0x62081CE0` | 27 | `?Abort@CDShow@@QAEHXZ` | 清错误码；若媒体控件存在则 `EndMovie()` 彻底终止，返回 1。 |
| `Iks2DGrp` | `0x62081D00` | 66 | `?EndMovie@CDShow@@AAEXXZ` | 优雅关线程：`SetEvent(stopEvent)` → `WaitForSingleObject(thread,1000ms)` → `CloseHandle(thread)` → `ResetEvent` → `Release_impl(0)`。 |
| `Iks2DGrp` | `0x62081D50` | 274 | `?MovieWork@CDShow@@CGKPAV1@@Z` | `_beginthreadex` 的线程函数：经 `IMediaEvent::GetEventHandle`(vt+28) 取事件句柄，与 stopEvent 组成 `WaitForMultipleObjects(2,...)`；循环 `IMediaEvent::GetEvent`(vt+32) 取 `(code,p1,p2)`，`FreeEventParams`(vt+48)，当事件码 ∈ {1,2,3,6,0x15}（EC_COMPLETE=1 / EC_USERABORT=2 / EC_ERRORABORT=3 / EC_DEVICE_LOST=0x1F? / 0x15=EC_STATE_CHANGE…）置结束标志，跳出后 `PostMessageA(hwndParent, 0x4846, 1, 0)`。 |
| `Iks2DGrp` | `0x62081E90` | 391 | `?CamouflageFile@CDShow@@AAEHPADH@Z` | 游戏自有**文件伪装/去伪装**（不是加密算法）：读写整个文件，用文件内 `+0x400` 处的 256 个 DWORD 作为 key 流，对前 256 个 DWORD 做 XOR 后再回写；同时保留/恢复 `FILETIME` 与文件属性（去掉/加上只读位）。 |
| `Iks2DGrp` | `0x62082020` | 3926 | `sub_62082020` | 手工搭建 DirectShow 滤镜图（**不用** `RenderFile` 自动搭）：`IGraphBuilder` → AddFilter(`MPEG-I Stream Splitter`) → AddFilter(`MPEG Video Decoder`) → AddFilter(`MPEG Audio Decoder`) → AddFilter(`Video Renderer`) → AddFilter(`Default DirectSound Device`) → 用 `sub_62082F80` 逐对 `Connect`（枚举 pin 匹配 16 字节 GUID 再 `IGraphBuilder::Connect`）。失败路径用 `sub_62083440` 回滚已加滤镜。 |
| `Iks2DGrp` | `0x62082F80` | 57 | `sub_62082F80` | `pPin = FindPinOnFilter(a6, &guid, 1); hr = Connect(graph, a1, pPin, a7);` 然后 Release pin。即"在 src 滤镜上找指定类型的输出 pin，连到 dst 滤镜的输入 pin"。 |
| `Iks2DGrp` | `0x62082FC0` | 171 | `sub_62082FC0` | `IBaseFilter::EnumPins(vt+40)` → `IEnumPins::Next(1,&pin,0)`(vt+12) 循环 → `IPin::QueryId`? 取 16 字节 GUID(`vt+36`) → 与目标 `a2` 比 → 命中则 `sub_62083070(pin, a2)`（再做一次 memcmp 确认）；返回 pin 或 NULL。 |
| `Iks2DGrp` | `0x62083070` | 116 | `sub_62083070` | 在枚举器里 `memcmp(entry, target, 0x10)` 找 16 字节匹配项；找到返回 TRUE。 |
| `Iks2DGrp` | `0x620830F0` | 186 | `sub_620830F0` | 枚举目标滤镜的 pin，对每个 pin 检查其"已连接的对端滤镜"为空（`vt+36` 返回 0）后调用 `a1->Connect(pin)`(`vt+44`)，HRESULT>=0 即成功；初始返回值 `0x80004005`(E_FAIL)。 |
| `Iks2DGrp` | `0x620831B0` | 654 | `sub_620831B0` | 清空块链表：循环把剩余元素交还（`vt+16`）、释放块头、按 1024 元素块把 4 个游标回退，直到 `count==0`；随后把 `[+0x10..+0x24]` 全部归零。 |
| `Iks2DGrp` | `0x62083440` | 684 | `sub_62083440` | 遍历容器取第 3 槽（`vt+20`）作枚举器，逐个 `vt+16` 释放元素，然后逐块 `free`；用于 `Release_impl` 收尾与 `sub_62082020` 失败回滚（**COM 引用计数成对释放**）。 |
| `Iks2DGrp` | `0x620836F0` | 48 | `sub_620836F0` | 就地构造：写 `*(BYTE*)this = flag`，`this[1..11] = 0`（12 个 DWORD 清零）。 |
| `Iks2DGrp` | `0x62083720` | 162 | `sub_62083720` | 析构：同 `sub_620831B0` 的清空逻辑（按 1024 元素/4096 字节块回退并释放块），最后全零。 |
| `Iks2DGrp` | `0x620837D0` | 42 | `sub_620837D0` | 把游标 `this[5..8]` 拷进 4 DWORD 结构（迭代器快照）。 |
| `Iks2DGrp` | `0x62083800` | 754 | `sub_62083800` | 尾部插入一个元素：必要时按 2 倍扩容块指针表（`sub_620841E0`），新块 4096 字节（`sub_6209E7B0(0x1000)`），元素指针 +4；`count(+0x2C)++`。 |
| `Iks2DGrp` | `0x62083B00` | 311 | `sub_62083B00` | 尾部弹出：游标回退 4、`count--`，必要时释放空块并把块指针回退。 |
| `Iks2DGrp` | `0x62083C40` | 666 | `sub_62083C40` | 把一个块链表区间接到另一个上（`std::list::splice` 语义）：先算两段距离（`>>2` + 0x3FFFFF<<10 的跨块换算），再按方向逐元素搬或整块搬接头，然后从源裁剪掉对应数量。 |
| `Iks2DGrp` | `0x62083F00` | 345 | `sub_62083F00` | 申请并挂入一个新 4096 字节块（空表时同时建 2 槽块指针表），更新 4 个游标。 |
| `Iks2DGrp` | `0x62084060` | 142 | `sub_62084060` | 迭代器退到上一块（块指针 -4，取新块基址，置 `base/base+4096/cursor=base+4096`）。 |
| `Iks2DGrp` | `0x620840F0` | 115 | `sub_620840F0` | 迭代器进到下一块（块指针 +4，`base=*p; end=base+4096; cursor=base`）。 |
| `Iks2DGrp` | `0x62084170` | 98 | `sub_62084170` | 迭代器前进 `a3` 个元素（跨块时用 `(v7>>10)` 换算块号），结果写回 4 DWORD。 |
| `Iks2DGrp` | `0x620841E0` | 102 | `sub_620841E0` | 块指针表扩容到 `a2` 槽：新表 `sub_6209E7B0(4*a2)`，把旧表内容搬到新表**中部**（`+4*(a2>>2)`），释放旧表，返回新表基址。 |
| `Iks2DGrp` | `0x62084250` | 16 | `sub_62084250` | 4 DWORD 迭代器清零。 |
| `Iks2DGrp` | `0x62084260` | 34 | `sub_62084260` | 按块指针 `a3` 和基址 `a2` 设置迭代器：`[0]=*a3, [1]=*a3+4096, [2]=a2, [3]=a3`。 |
| `Iks2DGrp` | `0x62084290` | 101 | `sub_62084290` | 迭代器按 `a2` 个元素平移（含负数修正 `-(1023-result)>>10`），更新 4 DWORD。 |
| `Iks2DGrp` | `0x62084300` | 25 | `sub_62084300` | 对一个 COM 风格指针槽做 Release（`vtable[+8]`）并把槽清零，槽为空则直接返回。 |
| `Iks2DGrp` | `0x62084320` | 17 | `sub_62084320` | 单 dword 浅拷贝（若目标非空则 `*a1 = *a2`），返回目标指针。 |
| `Iks2DGrp` | `0x62084340` | 51 | `sub_62084340` | 定长节点池的 bump 游标后移一格：`[2]+=4`；跨过块尾（`[2]==[1]`）时取下一块 |
| `Iks2DGrp` | `0x62084380` | 51 | `sub_62084380` | `0x62084340` 的镜像：游标前移，跨块边界时回退到上一块尾节点 |
| `Iks2DGrp` | `0x62084B00` | 333 | `sub_62084B00` | 设置当前 HFONT：`GetObjectType(h)!=6(OBJ_FONT)` 直接返回 0； |
| `Iks2DGrp` | `0x62084C50` | 231 | `sub_62084C50` | 字体记录相等判定：`+8` 相等 且 `strcmp(脸名@+48)`==0 且 `+20/+24/+28/+32/+36` 五个 dword |
| `Iks2DGrp` | `0x62084FD0` | 56 | `sub_62084FD0` | 从 `CIdxRead` 的 `"FONT_COLOR"` 段按索引取颜色，`| 0xFF000000` 强制不透明； |
| `Iks2DGrp` | `0x62085010` | 63 | `sub_62085010` | 同上取色，但结果写进 `this[4]` 作为默认色，成功返回 1 / 段缺失返回 0。 |
| `Iks2DGrp` | `0x62085050` | 175 | `sub_62085050` | 取（或造）一个字形对象：若缓存项存在且尺寸匹配、且（有位图 或 高度匹配）→ 复位后返回 0； |
| `Iks2DGrp` | `0x62085100` | 338 | `sub_62085100` | 字形缓存未命中的慢路径：LRU 计数 `this[2]++`，到 **`0x3FD`(=1021)** 就 `sub_62085750(0)` 整体淘汰； |
| `Iks2DGrp` | `0x62085260` | 405 | `sub_62085260` | 字形真正落图： |
| `Iks2DGrp` | `0x62085750` | 70 | `sub_62085750` | 淘汰驱动：`a2!=0` → 无条件全清（`sub_62085680(this+76, -1)`）； |
| `Iks2DGrp` | `0x62085970` | 15 | `sub_62085970` | 若 `this[4]` 非空，调其 `vtable[+4](1)`（Release）——节点里那个 COM 指针的释放封装。 |
| `Iks2DGrp` | `0x62085980` | 14 | `sub_62085980` | 取容器 B 的首元素：`*a2 = *this[1]`（哨兵的头指针域）。`_Tree::begin()` 展开。 |
| `Iks2DGrp` | `0x62085990` | 14 | `sub_62085990` | 与 `0x62085980` **逐指令完全相同**，但用于容器 A（调用点不同，是另一个 `_Tree` 实例的 begin）。 |
| `Iks2DGrp` | `0x62085E00` | 22 | `sub_62085E00` | 写一个 `{指针; bool}` 的 8 B 结果结构（迭代器 + "是否新插入"标志），`_PairIt_bool` 式的返回封装。 |
| `Iks2DGrp` | `0x62086BB0` | 27 | `sub_62086BB0` | `node = alloc(0x24); node->parent=a1; node->color=a2;`（节点分配器）。 |
| `Iks2DGrp` | `0x62086C80` | 24 | `sub_62086C80` | `if (dst) memcpy(dst, src, 0x54);`（84 字节值类型拷贝蹦床）。 |
| `Iks2DGrp` | `0x62086CA0` | 24 | `sub_62086CA0` | `if (dst) memcpy(dst, src, 0x14);`（20 字节值类型拷贝蹦床，正是 `_Tree` 节点里的值段宽度）。 |
| `Iks2DGrp` | `0x62086CC0` | 30 | `sub_62086CC0` | 先调值析构 `sub_62085970`，再按 `a2&1` 决定是否 `free`。 |
| `Iks2DGrp` | `0x62086D40` | 177 | `sub_62086D40` | CGTexObj 构造：调基类 ctor `sub_6208C770`，初始化采样参数 `+0x98/+0x9C = 0x10001`（U/V 方向均为 WRAP+POINT）、`+0x108=1`、`+0xA8=CMem`、`+0x78/-1`、`+0x0C=-1`（D3D 纹理无效值），最后挂 vtable `&off_6210C3C0`。 |
| `Iks2DGrp` | `0x62086E00` | 30 | `sub_62086E00` | 设备基类的 scalar deleting destructor：`sub_62087020(this)`（析构体）， |
| `Iks2DGrp` | `0x62086E20` | 230 | `sub_62086E20` | CGTexObj 拷贝构造：拷 `+0x7C` 类型字、`+0x84` 起 0x26 字节（D3DX 采样状态结构）、`+0xAC` 透亮度、`+0xB0` CMem、`+0xC4`；`+0x80` 走虚函数 `vt+48` 做 AddRef 克隆。 |
| `Iks2DGrp` | `0x62086F10` | 260 | `sub_62086F10` | CGTexObj 赋值：逐字段拷 + `CMem::operator=` + `+0x80` 上的 `vt+4`(Release)/`vt+48`(Clone) 引用计数转移；自赋值提前返回。 |
| `Iks2DGrp` | `0x62087020` | 132 | `sub_62087020` | CGTexObj 析构：挂回 vtable、按需调 `sub_6208D2C0` 释放 D3D 纹理、清 `+0x08` 的 bit12(0x1000)、`vt+4` 释放 `+0x80`、`CMem::~CMem`(+0xB0)、最后基类 dtor `sub_6208CEC0`。 |
| `Iks2DGrp` | `0x620870B0` | 461 | `sub_620870B0` | 从文件载入纹理对象：`LoadToCMem` 读入内存 → **嗅探首 4 字节魔数**决定实例化哪个子类 → 调其 `vt+12` 的 Load(CMem, path) → 成功则清 flag 0x1000。 |
| `Iks2DGrp` | `0x62087280` | 167 | `sub_62087280` | 仅当 `+0x7C` 的 16 位类型字相同时，才把 `+0x84` 起 0x14 字节、CMem、`+0x20..+0x2C`、`+0xA8`、`+0xAC` 拷过去，并把 `+0x80` 的旧对象 Release 后 Clone；类型不同则**什么都不做**直接返回旧值。 |
| `Iks2DGrp` | `0x62087330` | 922 | `sub_62087330` | **动态字形点阵生成**：`GetGlyphOutlineA` 取字形轮廓黑盒 → `CMem::Alloc` 缓冲 → 在内存 DC 上用 `SelectObject`+`SetRect` 把字形画进 8bpp 位图 → 回填 `+0x84` 的度量（黑盒矩形/ABC 宽度）→ 调 `sub_620876D0` 选目标格式。 |
| `Iks2DGrp` | `0x620876D0` | 136 | `sub_620876D0` | 探测渲染目标格式决定上传用哪种 16 位格式：当前 backbuffer 是 `21`(D3DFMT_A8R8G8B8) 或 `22`(X8R8G8B8) 时不换；否则 `CheckDeviceFormat(26 = D3DFMT_A4R4G4B4)`，再不行 `29`(?)，都不支持返回 0。结果缓存进 `dword_621230B4`。 |
| `Iks2DGrp` | `0x62087760` | 217 | `sub_62087760` | 创建并填充 D3D 纹理：已在 `+0x80` 有对象则退出；调 `sub_6208D160` 探测、`sub_6208D360` 建纹理（传 `+0x70` 处的尺寸/格式），然后按 `+0xAC` 是否有值分派到 `sub_62087840`（纯拷贝）或 `sub_62087970`（带 alpha 测试），失败返回 `0x510F0202`。 |
| `Iks2DGrp` | `0x62087840` | 303 | `sub_62087840` | 32bpp→目标格式的行拷贝：源行距 `(srcPitch+3)&~3`，逐字节搬并**把 alpha 固定为 0xFF**（`HIBYTE(v17)=0xFF` 起步），每写一行走一次 `sub_6208EC60` 锁行/解锁。 |
| `Iks2DGrp` | `0x62087970` | 376 | `sub_62087970` | 同上但**保留 alpha 并按 `0x80` 阈值二值化**（`test v11(80h), *v12` 决定是否透明），另按 `+0xC0/+0x88` 计算源行数 `srcLen/width`。 |
| `Iks2DGrp` | `0x62087B60` | 4 | `sub_62087B60` | `return this[28];`（即 `*(this+0x70)`）—— 极简 getter。 |
| `Iks2DGrp` | `0x62087B80` | 96 | `sub_62087B80` | 扩容：`sub_6209E7B0` 分配新缓冲后调 `sub_62086E20` 搬数据，返回 `_WORD *`。 |
| `Iks2DGrp` | `0x62087BE0` | 6 | `sub_62087BE0` | **`return 16;`** —— 硬编码常量 16 的 getter（`D3DX8` 某能力/版本号）。 |
| `Iks2DGrp` | `0x62087C00` | 6 | `sub_62087C00` | `return 6;` —— 硬编码常量 getter。 |
| `Iks2DGrp` | `0x62087C10` | 6 | `sub_62087C10` | `return 2;` —— 硬编码常量 getter。 |
| `Iks2DGrp` | `0x62087C30` | 22 | `sub_62087C30` | 转发 `sub_6208DBA0(this)`，无额外参数。 |
| `Iks2DGrp` | `0x62087C50` | 41 | `sub_62087C50` | 返回 `__int16`，带 `a2` 索引参数 —— 从数组按索引取 16 位值。 |
| `Iks2DGrp` | `0x62087CF0` | 78 | `sub_62087CF0` | 6 参数设备操作，主体转发 `sub_6208E2C0`（3 参数版本已在 `off_62110C4CC` 出现）。 |
| `Iks2DGrp` | `0x62087D40` | 38 | `sub_62087D40` | 转发 `sub_6208D580(this, a2)`。 |
| `Iks2DGrp` | `0x62087D70` | 58 | `sub_62087D70` | 4 参数，转发 `sub_6208E1E0`。 |
| `Iks2DGrp` | `0x62087DB0` | 37 | `sub_62087DB0` | 转发 `sub_6208EC10(this, a2)`。 |
| `Iks2DGrp` | `0x62087DE0` | 57 | `sub_62087DE0` | 2 参数，无外部下游调用（纯内部计算/字段操作）。 |
| `Iks2DGrp` | `0x62087E20` | 38 | `sub_62087E20` | 转发 `sub_6208D7D0(this, a2)`。 |
| `Iks2DGrp` | `0x62087E50` | 78 | `sub_62087E50` | 6 参数，转发 `sub_6208EF80`。与 `off_62110C890` 的槽 23 同名下游， |
| `Iks2DGrp` | `0x62087EA0` | 58 | `sub_62087EA0` | 4 参数，转发 `sub_6208F0B0`（同样在 `off_62110C890` 族里出现）。 |
| `Iks2DGrp` | `0x62087EE0` | 32 | `sub_62087EE0` | 读全局 `dword_621230B4` 作判据，转发 `sub_6208ECD0`。 |
| `Iks2DGrp` | `0x62087F00` | 38 | `sub_62087F00` | 转发 `sub_6208ED20(this, a2)`。 |
| `Iks2DGrp` | `0x62087F30` | 453 | `??0CGMan@@QAE@XZ` | **`CGMan` 构造函数，本批唯一的具名游戏类方法**。读出关键逻辑： |
| `Iks2DGrp` | `0x62088120` | 84 | `sub_62088120` | ★ **MSVC 的 vector deleting destructor**。`a2 & 2` 为真时调 |
| `Iks2DGrp` | `0x62088180` | 148 | `??1CGMan@@UAE@XZ` | **本作 CGMan 析构**：挂 `CGMan::\`vftable'`，`CGMan::Release(this)`； |
| `Iks2DGrp` | `0x62088310` | 110 | `?SetGObjToList@CGMan@@IAEPAXPAVCGTexObj@@@Z` | 持 `ms_cs` 锁，把 `CGTexObj*` 插入 CGMan 的对象树（`sub_6208AEA0` 走 `_Tree::insert`），返回对象句柄 `obj+4`。 |
| `Iks2DGrp` | `0x62088380` | 278 | `?EnumGObj@CGMan@@QAEPAXXZ` | 见 §1。带静态临界区 `?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A` 的对象枚举器， |
| `Iks2DGrp` | `0x620884C0` | 341 | `?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z` | 初始化：校验 `+0x04` 状态、`IsWindow(hWnd)`、设备非空 → 存 HWND/设备并 AddRef → 查设备能力（`vt+28` 写 212 字节结构，`v8[28]>=0` 判可用）→ 按 `a4` 计算顶点缓冲尺寸 `a4 * dword_621230E0`、FVF=8、stride=452，`CreateVertexBuffer`(`vt+92`) → 置标志 `|=0x80000000`。 |
| `Iks2DGrp` | `0x62088620` | 201 | `?Release@CGMan@@QAEXXZ` | 持锁遍历对象树逐个 `vt+4` 释放对象，再清空树，然后 Release 顶点缓冲(`+0x10`)与设备(`+0x0C`)、清 bit31。 |
| `Iks2DGrp` | `0x620886F0` | 152 | `?UpdateObjects@CGMan@@QAEJK@Z` | 持锁，仅当已 Init（`+0x04 < 0` 即 bit31 置位）且树非空时，对每个对象调 `sub_6208BD10(obj, tick)` 推进动画/状态。 |
| `Iks2DGrp` | `0x62088790` | 131 | `?Render@CGMan@@QAEJXZ` | 持锁，已 Init 且有顶点缓冲时，先 `sub_6208D700`（准备/设渲染状态）再 `sub_6208DA00`（实际提交绘制）。 |
| `Iks2DGrp` | `0x62088820` | 227 | `?InvalidateDevice@CGMan@@QAEJXZ` | 设备失效通知。`EnterCriticalSection` → `sub_6208BA30` → 逐对象调 `InvalidateDevice` → `sub_620857A0` → `LeaveCriticalSection`（**2 次 Leave，说明有两条返回路径**）。 |
| `Iks2DGrp` | `0x62088910` | 236 | `?ValidateDevice@CGMan@@QAEJPAUIDirect3DDevice8@@@Z` | 设备恢复。参数是 **`IDirect3DDevice8*`** —— 确认 **Direct3D 8**。 |
| `Iks2DGrp` | `0x62088A00` | 269 | `?PtCanClick@CGMan@@QAEPAXABUtagPOINT@@@Z` | 命中测试：持锁遍历对象树，跳过 `+0x08 & 1`（隐藏）的对象，调其 `vt+28` 的 HitTest(PT)，返回 `0`=未命中/`1`=落在空隙/`3`=命中，命中时返回对象的 `+0x04` 句柄。 |
| `Iks2DGrp` | `0x62088B10` | 1 | `?TextureToBmp@CGMan@@SAXXZ` | 桩（直接转发）。 |
| `Iks2DGrp` | `0x62088B20` | 1 | `?ReportGObjStatus@CGMan@@SAXXZ` | 桩。**调试用状态报告**（名字直给）。 |
| `Iks2DGrp` | `0x62088B30` | 275 | `?OpenGObj@CGMan@@QAEPAXPBDH@Z` | 按路径打开图形对象：`LoadToCMem(path)` 读文件 → `OpenGObjFromCMem` 实例化。失败时经 vtable[0] 记错误码（`0x410D0201|0x1000000`、`0x410D0201`、`0x7200...`）。 |
| `Iks2DGrp` | `0x62088C50` | 561 | `?OpenGObjFromCMem@CGMan@@QAEPAXPBDABVCMem@@H@Z` | 从内存块实例化：按首 4 字节魔数分派（`'TAN '`/`'T32 '`/`'TBM '`/`'PRM '`/`'RAT '`/`'4444'`/`'1555'`），各 new 对应尺寸的对象并调其 Load；魔数不认识则报 `0x410D0202` 返回 0。 |
| `Iks2DGrp` | `0x62088E90` | 177 | `?CopyGObj@CGMan@@QAEPAXPAXH@Z` | 复制对象：`sub_6208F1C0(句柄)` 解出对象 → `vt+48` 克隆 → `SetGObjToList` 入树 → `vt+24` 应用显示参数 → 返回新句柄。 |
| `Iks2DGrp` | `0x62088F50` | 193 | `?CloseGObj@CGMan@@QAEXPAX@Z` | 关闭对象：`sub_6208BB80` 定位树节点 → `sub_6208BC20` 判可用 → `sub_6208B100` 从树中 erase → `vt+4` 释放对象（引用计数 -1）。 |
| `Iks2DGrp` | `0x62089020` | 141 | `?Show@CGMan@@QAEHPAXH@Z` | `obj = sub_6208F1C0(句柄)`；非空则 `vt+24(obj, a3)` 设可见性，返回 1。 |
| `Iks2DGrp` | `0x620890B0` | 136 | `?IsShow@CGMan@@QAEHPAX@Z` | `return (obj->flags & 1) == 0;` —— 位 0 是**隐藏**位（与 `PtCanClick` 的过滤一致，交叉验证成立）。 |
| `Iks2DGrp` | `0x62089140` | 142 | `?SetClickMode@CGMan@@QAEXPAXHH@Z` | 按 `a3` 设/清 `+0x08` 的 bit8(0x100)，按 `a4` 设/清 bit11(0x800)；即"是否可点/是否穿透"两个开关。 |
| `Iks2DGrp` | `0x620891D0` | 277 | `?Move@CGMan@@QAEHPAXJJI@Z` | 移动对象：先在树中 erase 节点（按旧坐标排序）→ `vt+16(obj, x, y, a5)` 改坐标 → 再重新 insert（**因为树是按坐标/优先级排序的，改坐标必须重排**）。 |
| `Iks2DGrp` | `0x620892F0` | 264 | `?SetPriority@CGMan@@QAEHPAXK@Z` | 改绘制优先级：同样 erase → 写 `obj[3]`(=+0x0C) = a3 → insert。证明排序键就是 `+0x0C` 的优先级。 |
| `Iks2DGrp` | `0x62089400` | 131 | `?GetPriority@CGMan@@QAEIPAX@Z` | `return obj->[+0x0C];`（与 SetPriority 的写点一致）。 |
| `Iks2DGrp` | `0x62089490` | 123 | `?EnableTransform@CGMan@@QAEXPAXH@Z` | 按 `a3` 清/置 `+0x08` 的 bit2(0x4)，再 `sub_6208EEE0(obj)` 重算变换矩阵缓存。 |
| `Iks2DGrp` | `0x62089510` | 126 | `?SetScale@CGMan@@QAEXPAXMMIPBUD3DXVECTOR3@@PBUD3DXQUATERNION@@@Z` | 转调 `obj->vt+88(sx, sy, a5, pivot*, quat*)`。 |
| `Iks2DGrp` | `0x62089590` | 116 | `?SetRotate@CGMan@@QAEXPAXPBUD3DXQUATERNION@@IPBUD3DXVECTOR3@@@Z` | 转调 `obj->vt+92(quat*, a4, pivot*)`。 |
| `Iks2DGrp` | `0x62089610` | 88 | `?SetTransform@CGMan@@SAXABUD3DXMATRIX@@@Z` | **静态方法**：持 `ms_cs` 锁后调 `sub_6208ED60(matrix)` 设置全局世界矩阵（供随后所有对象复用）。 |
| `Iks2DGrp` | `0x62089670` | 106 | `?SetDiffuseColor@CGMan@@QAEXPAXK@Z` | 设漫反射色。`EnterCS` → `sub_6208F1C0(gobj)` → 赋值 → `LeaveCS`。 |
| `Iks2DGrp` | `0x620896E0` | 131 | `?GetDiffuseColor@CGMan@@QAEKPAX@Z` | CGMan::GetDiffuseColor |
| `Iks2DGrp` | `0x62089770` | 137 | `?GetTextureFormat@CGMan@@QAE?AW4_D3DFORMAT@@PAX@Z` | **返回 `_3DFORMAT` 枚举** —— 直接连上我上一批（`ck-8ae29b113685`）的像素格式转换框架。 |
| `Iks2DGrp` | `0x62089800` | 310 | `?SetColorOp@CGMan@@QAEJPAXKKK@Z` | 设纹理颜色混合运算（D3D `D3DTEXTUREOP`）。 |
| `Iks2DGrp` | `0x62089940` | 202 | `?GetColorOp@CGMan@@QAEJPAXPAK11@Z` | CGMan::GetColorOp |
| `Iks2DGrp` | `0x62089A10` | 310 | `?SetAlphaOp@CGMan@@QAEJPAXKKK@Z` | CGMan::SetAlphaOp |
| `Iks2DGrp` | `0x62089B50` | 202 | `?GetAlphaOp@CGMan@@QAEJPAXPAK11@Z` | CGMan::GetAlphaOp |
| `Iks2DGrp` | `0x62089C20` | 390 | `?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z` | **★★★ 本批最有价值的函数 —— `GOBJ_EFFECT` 枚举的映射表被完整反解出来了。** |
| `Iks2DGrp` | `0x62089DD0` | 137 | `?GetState@CGMan@@QAEKPAXK@Z` | CGMan::GetState |
| `Iks2DGrp` | `0x62089E60` | 151 | `?SetSaturation@CGMan@@QAEJPAXH@Z` | 饱和度设置（`int` 参数，可能是 0~255 或 -100~100）。 |
| `Iks2DGrp` | `0x62089F00` | 141 | `?GetRect@CGMan@@QAEHPAXPAUtagRECT@@@Z` | 取矩形。**`tagRECT` 确认是 Win32 32 位矩形**。 |
| `Iks2DGrp` | `0x62089F90` | 137 | `?GetType@CGMan@@QAEKPAX@Z` | 取对象类型 —— **与 `SetEffect` 里的 `type == 0x2000` 判定是同一字段**。 |
| `Iks2DGrp` | `0x6208A020` | 271 | `?CreateTextObj@CGMan@@QAEPAXPBDHHK@Z` | **★★★ 文字对象创建 —— 对象尺寸 `0x160` 铁证。** |
| `Iks2DGrp` | `0x6208A130` | 162 | `?ResetText@CGMan@@QAEHPAXPBDK@Z` | 改文字内容（调 `sub_6208F1C0` 取对象 + `sub_62090940` 设文本）。 |
| `Iks2DGrp` | `0x6208A1E0` | 93 | `?SetFontSmooth@CGMan@@QAEXH@Z` | CGMan::SetFontSmooth |
| `Iks2DGrp` | `0x6208A240` | 64 | `?IsFontSmooth@CGMan@@QAEHXZ` | CGMan::IsFontSmooth |
| `Iks2DGrp` | `0x6208A280` | 105 | `?SetFontTable@CGMan@@QAEHPBD@Z` | **设置字体表文件路径** —— 与 SKILL 记的 `CharPrevExA`/CJK 路径相关。 |
| `Iks2DGrp` | `0x6208A2F0` | 99 | `?SetFontDefaultColor@CGMan@@QAEHI@Z` | CGMan::SetFontDefaultColor |
| `Iks2DGrp` | `0x6208A360` | 185 | `?SetFont@CGMan@@QAEPAUHFONT__@@PAU2@@Z` | 换字体。调 `GetObjectType` 验证句柄 + `sub_62084B00`。 |
| `Iks2DGrp` | `0x6208A420` | 51 | `?GetTextMetricsA@CGMan@@QAEHPAUtagTEXTMETRICA@@@Z` | **直接转发到 Win32 GDI：** |
| `Iks2DGrp` | `0x6208A460` | 277 | `?CreatePrimeObj@CGMan@@QAEPAXKW4_D3DPRIMITIVETYPE@@K@Z` | **★★ 图元对象创建 —— 对象尺寸 `0x90 = 144`（与文字对象的 `0x160` 不同）。** |
| `Iks2DGrp` | `0x6208A580` | 142 | `?GetPrimeInfo@CGMan@@QAEJPAXPAKPAW4_D3DPRIMITIVETYPE@@@Z` | 取图元信息。**类型判定 `== 4096`（`0x1000`）**： |
| `Iks2DGrp` | `0x6208A610` | 174 | `?LockPrimeVertex@CGMan@@QAEPAUtagVSprite@@PAXH@Z` | **★★ 锁定顶点缓冲，返回 `tagVSprite*`。** |
| `Iks2DGrp` | `0x6208A6C0` | 157 | `?Play@CGMan@@QAEJPAX@Z` | **播放动画。类型判定 `== 2048`（`0x0800`）** → `sub_6209A860` 启动播放。 |
| `Iks2DGrp` | `0x6208A760` | 119 | `?Stop@CGMan@@QAEXPAX@Z` | **停止动画。同样 `== 2048`** → `sub_6209A8F0`。 |
| `Iks2DGrp` | `0x6208A7E0` | 167 | `?EnableRatButton@CGMan@@QAEJPAXJH@Z` | **启用/禁用"老鼠按钮"（Rat Button，游戏内 UI 按钮）。类型必须是 `0x2000`。** |
| `Iks2DGrp` | `0x6208A890` | 157 | `?EnumRatButtonID@CGMan@@QAEJPAX@Z` | CGMan::EnumRatButtonID |
| `Iks2DGrp` | `0x6208A930` | 157 | `?GetNumRatButton@CGMan@@QAEJPAX@Z` | CGMan::GetNumRatButton |
| `Iks2DGrp` | `0x6208A9D0` | 167 | `?LockRatButton@CGMan@@QAEJPAXJH@Z` | CGMan::LockRatButton |
| `Iks2DGrp` | `0x6208AA80` | 160 | `?SetRatExclusiveMode@CGMan@@QAEJPAXH@Z` | **互斥模式** —— 一次只能选中一个按钮。 |
| `Iks2DGrp` | `0x6208AB20` | 154 | `?IsRatExclusive@CGMan@@QAEHPAX@Z` | CGMan::IsRatExclusive |
| `Iks2DGrp` | `0x6208ABC0` | 165 | `?SetFocusRat@CGMan@@QAEJPAX@Z` | **设焦点按钮，三重判定**： |
| `Iks2DGrp` | `0x6208AC70` | 98 | `?OnLButtonDown@CGMan@@SAXIUtagPOINT@@@Z` | **鼠标左键按下事件入口（静态方法，消息循环直接调）。** |
| `Iks2DGrp` | `0x6208ACE0` | 98 | `?OnLButtonUp@CGMan@@SAXIUtagPOINT@@@Z` | CGMan::OnLButtonUp |
| `Iks2DGrp` | `0x6208AD50` | 98 | `?OnMouseMove@CGMan@@SAXIUtagPOINT@@@Z` | CGMan::OnMouseMove |
| `Iks2DGrp` | `0x6208ADC0` | 98 | `?OnRButtonDown@CGMan@@SAXIUtagPOINT@@@Z` | CGMan::OnRButtonDown |
| `Iks2DGrp` | `0x6208AE30` | 93 | `?OnKeyDown@CGMan@@SAXHJ@Z` | `CGMan` 键盘输入的**加锁入口**：`EnterCriticalSection(&CGMan::ms_cs)` → `sub_620956D0(key, flags)` → `LeaveCriticalSection`。整个函数体只有「加锁 + 转发 + 解锁」三步。 |
| `Iks2DGrp` | `0x6208AE90` | 14 | `sub_6208AE90` | `*a2 = *this[1]` —— 迭代器解引用取 `_Myval`。`this[1]` 是迭代器内的 `_Ptr`。 |
| `Iks2DGrp` | `0x6208B500` | 10 | `?SetLastError@CGMan@@MAEXK@Z` | `*(this + 8) = a2;` —— 错误码存在 `+0x08`。 |
| `Iks2DGrp` | `0x6208B510` | 8 | `?ResetLastError@CGMan@@IAEXXZ` | `this[2] = 0;` —— **清错误码。确认 `+0x08` = LastError 字段。** |
| `Iks2DGrp` | `0x6208B520` | 12 | `?Is@CGMan@@IAEKK@Z` | `return a2 & this[1]` —— 位标志测试（`this+4` 是 `CGMan` 的位域/状态字）。名字已解修饰：`?Is@CGMan@@IAEKK@Z`。 |
| `Iks2DGrp` | `0x6208B530` | 15 | `?Set@CGMan@@IAEXK@Z` | `this[1] |= a2` —— 位置标志。 |
| `Iks2DGrp` | `0x6208B540` | 17 | `?Reset@CGMan@@IAEXK@Z` | `this[1] &= ~a2` —— 清标志。 |
| `Iks2DGrp` | `0x6208B560` | 4 | `?GetLastError@CGMan@@QAEKXZ` | `return this[2];` —— **与 `ResetLastError` 同一字段 `+0x08`。** |
| `Iks2DGrp` | `0x6208B570` | 4 | `?GetHWND@CGMan@@QBEPAUHWND__@@XZ` | `return (HWND)this[6];` —— **`+0x18` = 窗口句柄。** |
| `Iks2DGrp` | `0x6208BBE0` | 27 | `sub_6208BBE0` | `sub_6209E7B0(0x14)` 分配 20 字节节点，置 `_Parent = a1`、`_Color = a2`（0=黑/1=红），返回。 |
| `Iks2DGrp` | `0x6208BC00` | 17 | `sub_6208BC00` | `if (a1) *a1 = *a2;` 拷贝 `_Myval` 首字。 |
| `Iks2DGrp` | `0x6208BC20` | 63 | `sub_6208BC20` | **`CGMan` 对象表的严格弱序**：先比 `obj[12]`（整型，升序），相等再比 `obj[44]`（整型，升序），再相等按**对象地址**定序。→ 主键 = **`+12`（优先级/sort）**，次键 = **`+44`（深度/z-order）**，末键 = 指针保证全序。 |
| `Iks2DGrp` | `0x6208BDB0` | 30 | `sub_6208BDB0` | scalar deleting dtor：`sub_6208C0C0(this)` + `a2&1` 则 `CRT_Delete`。 |
| `Iks2DGrp` | `0x6208BF30` | 392 | `sub_6208BF30` | 一个**含 `std::string` 成员的结构体赋值**：`this[2..3]` 直拷，`this+16`（`this[4]`）是 `std::string`（`_Bx/_Mysize/_Myres` 三字段）走 COW 引用计数分支（`*(v9-1)` 的引用计数判 `0xFE` 上限、`++*(v13-1)`、`_Split`/`_Eos`/`_Tidy`），最后 `this[8..13]` 六个字直拷。 |
| `Iks2DGrp` | `0x6208C180` | 279 | `sub_6208C180` | **`std::string::erase(pos, n)`**：`_Xran()` 越界检查 → 若被共享则先 unshare（`*(v4-1)` 计数减一 + 置空重分配）→ `memcpy` 前移 → `_Tidy`/`_Eos` 收尾。 |
| `Iks2DGrp` | `0x6208C2C0` | 282 | `sub_6208C2C0` | **`std::string::_Grow(newsize, trim)`**：处理「旧缓冲可复用 / 需重新分配 / 需缩容」三分支，返回是否成功；缩容走 `_Copy`。 |
| `Iks2DGrp` | `0x6208C3E0` | 264 | `sub_6208C3E0` | **`std::string::_Copy(newsize)`**：`v2 = newsize | 0x1F`（**MSVC 的 32 字节对齐增长策略**），`sub_6209E7B0(v2+2)` 分配，拷旧内容，释放旧缓冲，写 `_Myres = v2`。 |
| `Iks2DGrp` | `0x6208C5F0` | 29 | `sub_6208C5F0` | `return ((this[2] >> 13) & 1) | (*this)(this, a2);` —— |
| `Iks2DGrp` | `0x6208C610` | 166 | `sub_6208C610` | **渲染状态缓存比较**：比较两个「要提交给 D3D 的状态组」是否相同 —— 逐字段比 `[0]`（纹理指针，比较其 `+4` 而非指针本身）、`[1]`、`[5..11]` 共 9 个字；返回 `true` 表示**不同，需要重新提交**。 |
| `Iks2DGrp` | `0x6208C6D0` | 155 | `sub_6208C6D0` | 构造 **4x4 单位矩阵**（`v0[0]=v0[5]=v0[10]=v0[15]=1065353216` 即 `1.0f`，其余 `memset 0`）并 `qmemcpy` 到全局 `dword_621230F8`。 |
| `Iks2DGrp` | `0x6208CA10` | 30 | `sub_6208CA10` | scalar deleting destructor：`sub_6208CEC0(this)` + `a2&1` 则 `CRT_Delete(this)`。 |
| `Iks2DGrp` | `0x6208CCE0` | 479 | `sub_6208CCE0` | **对象表（`vector<CObj*>`)整体复制**：清空自身 → 拷 `[8..11]` 四个状态字 → 按目标容量 vs 源容量走**扩容**（`0x6208F510`）或**缩容**（`0x6208F720`）→ 逐元素 `sub_6209E7B0(0xCC)` 分配 **204 字节**对象并 `sub_6209CC60` 拷贝构造（含 `qmemcpy(v15+19, v16+19, 0x80)` 的 **128 字节 = 8 个 4x4 矩阵/顶点区**）→ 拷 `[21..30]` 与 `qmemcpy(v18, ..., 0x90)` 的 **144 字节**。 |
| `Iks2DGrp` | `0x6208D0B0` | 167 | `sub_6208D0B0` | **被 8 张 vtable 共同引用为槽 [2] 的基类方法**。从签名 |
| `Iks2DGrp` | `0x6208D160` | 337 | `sub_6208D160` | **`resize(n)`**：先清旧元素（`sub_6208D2C0`），再按容量扩/缩 `vector`，然后 `for (i=0; i<n; i++)` 逐个 `sub_6209E7B0(0xCC)` + `sub_6209CC20` 默认构造 204 字节对象，`memset(v14+19, 0, 0x80)`。 |
| `Iks2DGrp` | `0x6208D2C0` | 160 | `sub_6208D2C0` | **`clear()`**：对每个元素调 `(*(*i+0))(i, 1)`（虚析构 / `delete`），然后三段置空并 `sub_6209E820(旧缓冲)`，最后 `this[2] = 0`（容量置 0）。 |
| `Iks2DGrp` | `0x6208D360` | 541 | `sub_6208D360` | **把一个矩形精灵的 4 个顶点做 2D 仿射变换后写进对象**：`sub_6209CD10(tex, x, y, flags)` 先占位；`+60/+64/+68/+72` 存 16 字节**原始矩形**（left/top/right/bottom，整型）；随后写 **4 个 32 字节步长的顶点**，从 `+76` 起、到 `+204`（= 对象末尾）正好 `4*32 = 128 = 0x80`： |
| `Iks2DGrp` | `0x6208D580` | 373 | `sub_6208D580` | 设备 A 侧操作，`(this, a2)` → `char`，常量 `0x200000`（`D3DCREATE`/`D3DUSAGE` 位）。 |
| `Iks2DGrp` | `0x6208D790` | 52 | `sub_6208D790` | 同上的**单对象版本**：`LockRect` → `(*(*this+72))(this, a2)`（只画自己）→ `UnlockRect`。 |
| `Iks2DGrp` | `0x6208D7D0` | 243 | `sub_6208D7D0` | `(this, char *a2)`，常量 `0xFFDFFFFF`（= `~0x200000`，**清 `0x200000` 位**）—— |
| `Iks2DGrp` | `0x6208DAF0` | 174 | `sub_6208DAF0` | **条件渲染**：仅当 `(this[2] & 1) == 0`（未隐藏）**且** `(this[2] & 0x1000) != 0`（需要重画）**且**设备存在时才走渲染；否则直接返回 0。渲染体与 `0x6208DA00` 后半段同构。 |
| `Iks2DGrp` | `0x6208DBA0` | 856 | `sub_6208DBA0` | **渲染状态缓存的差异提交器**（本批最大业务函数）：收集当前 12 项状态到栈上 `v37[12]`（纹理 `[0]`、`dword_62123140` 的场景参数、`this[21..26]` 六项采样/过滤状态、`this[2]&2` 的混合标志），用 `0x6208C610` 与缓存 `dword_62123140` 比较；**不同则逐项发 D3D8 调用**（`+200`=0xC8 是 `SetRenderState`，`+252`=0xFC 是 `SetTextureStageState`），并把整个 48 字节 `qmemcpy` 回缓存、`+12` 清零并算出增量；然后对**对象表里第 2 个及以后的对象**逐个检查纹理指针是否与缓存首个对象不同，不同就 `SetTexture` + 重新计数。返回累计的状态变更计数。 |
| `Iks2DGrp` | `0x6208DF00` | 724 | `sub_6208DF00` | **一次性设置一整套 2D 渲染的固定管线状态**（本批最密集的 D3D 调用）：先 `(*(vt+28))` 存旧状态、`(*(vt+208))`=0xD0 `BeginStateBlock`，然后连续 **20+ 条 `SetRenderState`**（`+200`=0xC8）与 **17 条 `SetTextureStageState`**（`+252`=0xFC），最后 `(*(vt+212))`=0xD4 `EndStateBlock` 返回状态块句柄（返回值存 `v1`，函数返回它）。 |
| `Iks2DGrp` | `0x6208E1E0` | 222 | `sub_6208E1E0` | `(tagRECT *this, a2, a3, char a4)` → `BOOL`。 |
| `Iks2DGrp` | `0x6208E2C0` | 1573 | `sub_6208E2C0` | 6 参数设备主操作，**本批唯一引用设备全局 `dword_6212313C`**（即 |
| `Iks2DGrp` | `0x6208EC10` | 79 | `sub_6208EC10` | `(this, a2)` 单参状态设置。 |
| `Iks2DGrp` | `0x6208EC60` | 53 | `sub_6208EC60` | 带**边界检查**的取元素：`if (count && a2 < count) return sub_6209D050(a3); else return -234881025;`（`-234881025` = `0xF2000007` → **HRESULT 负值 = `DIERR_INVALIDPARAM` 族**）。 |
| `Iks2DGrp` | `0x6208ECA0` | 48 | `sub_6208ECA0` | 对象表槽位取值+释放。`this+0x74` 取出一个 vector 头（`+4`=begin，`+8`=end）， |
| `Iks2DGrp` | `0x6208ECD0` | 68 | `sub_6208ECD0` | 引用设备全局 `dword_6212313C` 与 `dword_6211B3A8`，调 `sub_6209D0A0`。 |
| `Iks2DGrp` | `0x6208ED20` | 64 | `sub_6208ED20` | `(this, IDirect3DDevice8 *a2)` —— **接受设备指针**，调 `sub_6208DF00`（重新算句柄、 |
| `Iks2DGrp` | `0x6208EEE0` | 151 | `sub_6208EEE0` | 重算单个 GObj 的世界矩阵到 `this[27]+0x50`（16 DWORD）。若对象标志 `this[2] & 4` |
| `Iks2DGrp` | `0x6208EF80` | 290 | `sub_6208EF80` | 6 参 `(this, a2, a3, __int16 a4, _DWORD *a5, _DWORD *a6)`，调 `sub_6208EEE0`。 |
| `Iks2DGrp` | `0x6208F0B0` | 268 | `sub_6208F0B0` | 4 参 `(this, _DWORD *a2, __int16 a3, _DWORD *a4)`，调 `sub_6208EEE0`（与上一个共用下游）。 |
| `Iks2DGrp` | `0x6208F1C0` | 133 | `sub_6208F1C0` | **SEH 保护的指针有效性探针**。`__try` 里只做一件事：`a1 && a1 == *(DWORD*)(a1+4)` → 返回 `a1`， |

> 其余 593 个见 `01-summaries/domains.json`。


## scene

**场景管理** — 场景工厂 / 场景栈 / 模式切换 / 虚表回调

总 405 个函数（business 261，待命名 143，仍黑盒 0）

> 另有 144 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00403140` | 441 | `sub_403140` | EXE 的 size-class 池分配入口。首次调用时**懒初始化**整个池体系（1 个 `0x90` 字节的池组 + 2 个附属池 + 2 个子池构造），然后按尺寸分派到 4 档之一，失败或超限回退 `malloc`。 |
| `GA_chs_window` | `0x004055D0` | 1253 | `sub_4055D0` | 场景/画面模式切换的核心装载器：把 56 B(`rep movsd ecx=0xE`) 的显示模式块拷进 `this+0x308`， |
| `GA_chs_window` | `0x00407560` | 84 | `sub_407560` | `div(a2-v3, 32)`，`rem || quot >= 4096` → **-1**；否则入链返回 **0**。 |
| `GA_chs_window` | `0x004075C0` | 63 | `sub_4075C0` | `a2 > 0x80 || !*(this+32)` → 返回 0；否则临界区内取头结点，头前移到 `[v3+124]`。 |
| `GA_chs_window` | `0x00407600` | 87 | `sub_407600` | `div(..., 128)`，`quot >= 128` → -1。 |
| `GA_chs_window` | `0x00407660` | 80 | `sub_407660` | 装 `off_4D3784`、`InitializeCriticalSection(+4)`、`malloc(0x8000)`（32 KB）、**32 块 × 1024 B**、`next` 在 `+1020`，末块 `next = 0`。 |
| `GA_chs_window` | `0x004076B0` | 66 | `sub_4076B0` | 阈 `0x400`，`next` 在 `+1020`。 |
| `GA_chs_window` | `0x00407700` | 88 | `sub_407700` | `div(..., 1024)`，`quot >= 32` → -1。 |
| `GA_chs_window` | `0x00407760` | 80 | `sub_407760` | 装 `off_4D3788`、`malloc(0x40000)`（256 KB）、**32 块 × 8192 B**、`next` 在 `+8188`。 |
| `GA_chs_window` | `0x004077B0` | 66 | `sub_4077B0` | 阈 `0x2000`，`next` 在 `+8188`。 |
| `GA_chs_window` | `0x00407800` | 88 | `sub_407800` | `div(..., 0x2000)`，`quot >= 32` → -1。 |
| `GA_chs_window` | `0x00407860` | 54 | `sub_407860` | `InterlockedDecrement(&Addend)` 归零 → 再减一次 → 虚删除 `dword_4EBE00` → 置 0。 |
| `GA_chs_window` | `0x004083B0` | 870 | `sub_4083B0` | 回想/画廊（CG·影片）界面的可用项目装配。`wsprintfA` 拼 key 后 `OpenSection`， |
| `GA_chs_window` | `0x00408CF0` | 845 | `sub_408CF0` | 按编号取背景图：选 `TEX32`/`TEX16` 段 → 读 `"BG"` 键拼当前目录 → 用嵌套 `CIdxRead::Open` + `OpenSection("BG")` |
| `GA_chs_window` | `0x00409810` | 567 | `sub_409810` | 打开 `"BGM"` 段，把"当前目录 + PATH 键"拼成基路径存进本对象 `this[19..21]`（std::string 三字段）， |
| `GA_chs_window` | `0x00409F30` | 366 | `sub_409F30` | 取 `+820` 子对象，`sub_403540(v4, 0x64)`（**100**）、`sub_40B240(196,1)`、`sub_40B290(197,1)`，置状态 `& 0xF9 | 2`，用 `this[8]` 字符串（空则用 `byte_4D36BC` 默认）调 `sub_4033B0` + `sub_403420`。 |
| `GA_chs_window` | `0x0040A0A0` | 428 | `sub_40A0A0` | `__usercall`（参数在 `ecx`/`ebx`）。`bit1` → 停止（`sub_403480`、`sub_40B290(196,0)`、置 `bit2`）；`bit2` → 恢复（`sub_403420`、`sub_40B290(196,1)`、置 `bit1`）；否则转 `0x00409F30`。 |
| `GA_chs_window` | `0x0040A2F0` | 207 | `sub_40A2F0` | `bit1` 置位时 `sub_403540(+820, 0xC8)`（**200**）。 |
| `GA_chs_window` | `0x0040A3C0` | 218 | `sub_40A3C0` | `sub_403420(+820, (this&1) | 4, 200, a2)`。参数 `a2` 在 `edi`。 |
| `GA_chs_window` | `0x0040A4A0` | 265 | `sub_40A4A0` | 索引 `-1`（下溢则回绕到 `this[8]-1`），`sub_409A50`，再按状态位分派到 `0x00409F30` 或 `sub_4033B0`。 |
| `GA_chs_window` | `0x0040A5B0` | 267 | `sub_40A5B0` | 索引 `+1`（`>= this[8]` 归 0），`sub_409A50`，再按状态位分派。 |
| `GA_chs_window` | `0x0040A6C0` | 248 | `sub_40A6C0` | `sub_403540(+820, 0x32)`（**50**）、`this[1] &= 0xFFFFFFF9`（**清 bit1/bit2**）、`sub_40B240(196,0)`、`sub_40B290(196,1)`、`sub_40B290(197,0)`。 |
| `GA_chs_window` | `0x0040A7C0` | 253 | `sub_40A7C0` | 与 `0x0040A3C0` 同构，但参数 `a2` 取自 `edi` 且逻辑更完整（含状态位切换）。 |
| `GA_chs_window` | `0x0040B330` | 624 | `sub_40B330` | 窗口消息处理：先过两道过滤器 `sub_40A250`/`sub_4096F0`，再按消息号分派三条： |
| `GA_chs_window` | `0x0044BDD0` | 2116 | `sub_44BDD0` | 把一段文本格式的 3D 模型关键帧数据解析进场景对象。首次调用时 `sub_403140(0x2A68)`（=10856 B）建工作区， |
| `GA_chs_window` | `0x0044C620` | 1783 | `sub_44C620` | 一个**自旋式状态机（state machine）**。用全局 `dword_4EC3F0` 同时存放**状态对象指针**，其首字段即**当前状态码**；每轮 `while(1)` 读状态码、`switch` 分派、成功后把状态码改成下一个（步长 **16**），错误则 `return sub_44CE40(...)` 上报。**初始状态 0，最大状态 288（`0x120`）**，共 15 个 case。 |
| `Iks2DGrp` | `0x62085400` | 280 | `sub_62085400` | 5 个下游：`sub_62086770`、`sub_62086E20`、`sub_62087760`、 |
| `Iks2DGrp` | `0x62085520` | 187 | `sub_62085520` | 3 个下游：`sub_62086770`、`sub_6208D2C0`。 |
| `Iks2DGrp` | `0x6208BD20` | 130 | `sub_6208BD20` | `CGTexObj`（CGMan 管理的可绘制对象）**基类构造函数**。初始化基址+自身指针、 |
| `Iks2DGrp` | `0x6208BDD0` | 338 | `sub_6208BDD0` | 3 个下游 `sub_6208C180`、`sub_6208C2C0` + STL（`string::_Eos`、`string::_Tidy`）； |
| `Iks2DGrp` | `0x6208C0C0` | 100 | `sub_6208C0C0` | **带引用计数的析构 —— 引用计数归零才真正释放。** |
| `Iks2DGrp` | `0x6208D8D0` | 294 | `sub_6208D8D0` | **★★★ D3D8 设备渲染状态设置 —— 直接给出 `D3DRS_*` 枚举值。** |
| `Iks2DGrp` | `0x620903B0` | 280 | `sub_620903B0` | **★★★ 文字/sprite 对象的构造函数 —— 补齐了我前几批的 `+0xA0`/`+0x94`/`+0x95` 字段来源。** |
| `Iks2DGrp` | `0x620904F0` | 318 | `sub_620904F0` | **拷贝构造函数（从 `a3` 拷到 `a1`）。** |
| `Iks2DGrp` | `0x6209C530` | 407 | `sub_6209C530` | **表面解锁 + 脏矩形回写**。读出： |
| `Iks2DGrp` | `0x6209C700` | 37 | `sub_6209C700` | 调用 InterlockedIncrement（原子计数操作）；调用 1 个内部函数；被 2 处调用 |
| `Iks2DGrp` | `0x6209E510` | 657 | `sub_6209E510` | **一次性初始化 6 套独立的内存池。** 每套的初始化序列完全相同： |
| `Iks2DGrp` | `0x6209E890` | 61 | `sub_6209E890` | **从池取块（pop）。** |
| `Iks2DGrp` | `0x6209E8D0` | 84 | `sub_6209E8D0` | **归还块（push），含指针合法性校验 —— 本组最能说明池结构的函数。** |
| `Iks2DGrp` | `0x6209E930` | 66 | `sub_6209E930` | 与 `0x6209E890`/`0x6209E8D0` 逐字节同构，仅 `div` 的除数与上限不同 |
| `Iks2DGrp` | `0x6209E980` | 90 | `sub_6209E980` | **读出，256 字节块归还**： |
| `Iks2DGrp` | `0x6209E9E0` | 66 | `sub_6209E9E0` | **完整伪 C 逐行读出，是加锁的单向链表池分配**： |
| `Iks2DGrp` | `0x6209EA30` | 90 | `sub_6209EA30` | 同 `0x6209E980` 结构，`div(.., 512)`、容量上限 `128`、**`next` 在 `+508`**。 |
| `Iks2DGrp` | `0x6209EA90` | 66 | `sub_6209EA90` | **与 `0x6209E9E0` 严格同构，只是档位放大 4 倍**： |
| `Iks2DGrp` | `0x6209EAE0` | 88 | `sub_6209EAE0` | 同结构，`div(.., 2048)`、容量上限 `64`、**`next` 在 `+2044`**。 |
| `Iks2DGrp` | `0x620AF77F` | 47 | `sub_620AF77F` | **读出，引用计数归零销毁**： |
| `IksApp` | `0x620E1000` | 162 | `??0CAppFrame@@IAE@XZ` | ```c |
| `IksApp` | `0x620E10D0` | 87 | `sub_620E10D0` | 虚表槽 `[0x04]` 的 MSVC 析构辅助函数。按 flags 位决定「只析构」或「析构+operator delete」，向量形式走 `__ehvec_dtor`。 |
| `IksApp` | `0x620E1130` | 105 | `??1CAppFrame@@MAE@XZ` | 装 vptr → `if (IsWindow(hwnd)) { Logging(...); DestroyWindow(hwnd); while (PeekMessageA(&Msg,0,0,0,1)) ; }` —— **销毁窗口后抽干消息队列**（防 `DestroyWindow` 期间的 pending 消息）。 |
| `IksApp` | `0x620E11A0` | 60 | `?InitModulePath@CAppFrame@@AAEXXZ` | 用 `GetModuleFileNameA(NULL, this+0xC, 0x104)` 把本 DLL 全路径写入 `this+0xC` |
| `IksApp` | `0x620E11E0` | 252 | `?Create@CAppFrame@@UAEJPAUtagAppCreateState@@@Z` | 填 `WNDCLASSEX`（`lpfnWndProc = 0x620E13E0` 即 `CAppFrame::WndProc`）→ `RegisterClassExA` → 按 `tagAppCreateState` 的 `x/y/w/h/style` 算窗口矩形 → `CreateWindowExA` → HWND 存 `[this+0x110]`；若给了加速键表则 `LoadAcceleratorsA` 存 `[this+0x114]`。 |
| `IksApp` | `0x620E12E0` | 49 | `??0tagAppCreateState@@QAE@XZ` | 见 §11。与 `tagD3DAppCreateState` 同构，少一个 `+0x50` 清零。 |
| `IksApp` | `0x620E1320` | 155 | `?Run@CAppFrame@@UAEJXZ` | 标准 Win32 消息循环：`ShowWindow(hwnd,1)` → `GetMessageA` 循环 → 有加速键表时 `TranslateAcceleratorA`，否则 `TranslateMessage`+`DispatchMessageA`。循环结束把 `[this+0x110]` 清零并返回 `msg.wParam`。 |
| `IksApp` | `0x620E13E0` | 33 | `?WndProc@CAppFrame@@CGJPAUHWND__@@IIJ@Z` | 静态窗口过程**入口壳**：取全局单例 `CAppFrame::ms_pcAppFrame`，读其 vtable |
| `IksApp` | `0x620E1410` | 797 | `?MsgProc@CAppFrame@@EAEJPAUHWND__@@IIJ@Z` | 主窗口消息分派器。3 张跳转表（A:`0x1730`/B:`0x1760`/C:`0x1804`，索引字节表分别在 `0x174C`/`0x177C`/`0x1838`）把 25 个 `WM_*` 消息映射到 CAppFrame 虚表对应槽；`case 0x20A` 调 `[this+0x4C]` = OnMouseWheel。未命中则整体转发 `DefWindowProcA`。 |
| `IksApp` | `0x620E1870` | 3 | `?OnApp@CAppFrame@@MAEXIIJ@Z` | 空壳，`ret 0xC`。WM_APP(0x8000–0xBFFF) 区间的基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1880` | 3 | `?OnChar@CAppFrame@@MAEXDJ@Z` | 空壳，`ret 0x8`。WM_CHAR 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1890` | 4 | `?OnClose@CAppFrame@@MAEHXZ` | 基类默认 WM_CLOSE 处理，**返回 `-1`（TRUE）**。MsgProc 里只有返回 0 才跳过 DefWindowProc，故基类行为=「交回系统默认」。 |
| `IksApp` | `0x620E18A0` | 3 | `?OnCommand@CAppFrame@@MAEXIJ@Z` | 空壳，`ret 0x8`。WM_COMMAND 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E18B0` | 5 | `?OnCreate@CAppFrame@@MAEHPAUHWND__@@PAUtagCREATESTRUCTA@@@Z` | 基类默认 WM_CREATE 处理，**返回 0（FALSE）**=「继续创建窗口」。除了返回 0 不做任何事。 |
| `IksApp` | `0x620E18C0` | 1 | `?OnDestroy@CAppFrame@@MAEXXZ` | 空壳，单字节 `ret`。WM_DESTROY 基类默认处理，什么都不做（`PostQuitMessage` 由 MsgProc 在 `case 0x02` 自己调）。 |
| `IksApp` | `0x620E18D0` | 3 | `?OnDisplayChange@CAppFrame@@MAEXKKK@Z` | 空壳，`ret 0xC`。WM_DISPLAYCHANGE 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E18E0` | 3 | `?OnDropFiles@CAppFrame@@MAEXI@Z` | 空壳，`ret 0x4`。WM_DROPFILES 基类默认处理，什么都不做（**不接受文件拖放**）。 |
| `IksApp` | `0x620E18F0` | 3 | `?OnEndSession@CAppFrame@@MAEXH@Z` | 空壳，`ret 0x4`。WM_ENDSESSION 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1900` | 3 | `?OnKeyDown@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_KEYDOWN 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1910` | 3 | `?OnKeyUp@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_KEYUP 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1920` | 3 | `?OnLButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_LBUTTONDBLCLK 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1930` | 3 | `?OnLButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_LBUTTONDOWN 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1940` | 3 | `?OnLButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_LBUTTONUP 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1950` | 3 | `?OnMButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MBUTTONUP 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1960` | 3 | `?OnMButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MBUTTONDBLCLK 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1970` | 3 | `?OnMButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MBUTTONDOWN 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1980` | 3 | `?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z` | **空壳，`ret 0x10`（16 字节参数）。基类滚轮处理，什么都不做。派生类必须覆写才有滚轮。** |
| `IksApp` | `0x620E1990` | 3 | `?OnMouseMove@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MOUSEMOVE 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E19A0` | 1 | `?OnPaint@CAppFrame@@MAEXXZ` | 空壳，单字节 `ret`。WM_PAINT 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E19B0` | 6 | `?OnQueryEndSession@CAppFrame@@MAEHXZ` | 基类默认 WM_QUERYENDSESSION 处理，**返回 1（TRUE）**=「允许系统关机/注销」。 |
| `IksApp` | `0x620E19C0` | 6 | `?OnQueryOpen@CAppFrame@@MAEHXZ` | 基类默认 WM_QUERYOPEN 处理，**返回 1（TRUE）**=「允许从最小化还原」。 |
| `IksApp` | `0x620E19D0` | 3 | `?OnRButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_RBUTTONDBLCLK 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E19E0` | 3 | `?OnRButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_RBUTTONDOWN 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E19F0` | 3 | `?OnRButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_RBUTTONUP 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1A00` | 3 | `?OnSysKeyDown@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_SYSKEYDOWN 基类默认处理，什么都不做（Alt 组合键不拦截）。 |
| `IksApp` | `0x620E1A10` | 3 | `?OnSysKeyUp@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_SYSKEYUP 基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1A20` | 3 | `?OnUser@CAppFrame@@MAEXIIJ@Z` | 空壳，`ret 0xC`。WM_USER(0x400–0x7FFF) 区间的基类默认处理，什么都不做。 |
| `IksApp` | `0x620E1A30` | 14 | `??BCAppFrame@@QBEPAUHWND__@@XZ` | 见 §9。NULL 检查后返回 `m_hWnd`（`+0x110`）。 |
| `IksApp` | `0x620E1A40` | 4 | `?GetModulePath@CAppFrame@@QBEPBDXZ` | `return this->m_pszModulePath;` |
| `IksApp` | `0x620E1A50` | 4 | `?GetLastError@CAppFrame@@QBEKXZ` | `return this->m_dwLastError;` |
| `IksApp` | `0x620E1A60` | 10 | `?SetLastError@CAppFrame@@QBEXK@Z` | 见 §12。`this->m_dwLastError = err;`（`+0x04`） |
| `IksApp` | `0x620E1A70` | 20 | `?PostClose@CAppFrame@@UBEXXZ` | 向主窗口 `PostMessage(HWND, WM_CLOSE=0x10, 0, 0)`，异步投递关闭请求（不直接销毁窗口）。 |
| `IksApp` | `0x620E1A90` | 3 | `?CheckWheelMessage@CAppFrame@@IAEXI@Z` | 见 §13。**函数体只有 `retn 4` —— 完全空**。 |
| `IksApp` | `0x620E1AA0` | 14 | `?SetActiveWindow@CAppFrame@@QBEPAUHWND__@@XZ` | 见 §14。 |
| `IksApp` | `0x620E1AB0` | 21 | `?GetClientRect@CAppFrame@@QBEHPAUtagRECT@@@Z` | 见 §14。 |
| `IksApp` | `0x620E1AD0` | 21 | `?GetWindowRect@CAppFrame@@QBEHPAUtagRECT@@@Z` | 见 §14。 |
| `IksApp` | `0x620E1AF0` | 26 | `?GetWindowTextA@CAppFrame@@QBEHPADH@Z` | 见 §14。 |
| `IksApp` | `0x620E1B10` | 14 | `?IsIconic@CAppFrame@@QBEHXZ` | 见 §14。 |
| `IksApp` | `0x620E1B20` | 42 | `?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z` | 见 §14。**`or al, 1`（`SWP_NOSIZE`）强制不改尺寸。** |
| `IksApp` | `0x620E1B50` | 21 | `?SetWindowTextA@CAppFrame@@QBEHPBD@Z` | 见 §14。 |
| `IksApp` | `0x620E1B70` | 31 | `?PostMessageA@CAppFrame@@QBEHIIJ@Z` | 见 §14。转发到 `[this+0x110]`。 |
| `IksApp` | `0x620E1B90` | 31 | `?SendMessageA@CAppFrame@@QBEJIIJ@Z` | 见 §14。 |
| `IksApp` | `0x620E1BB0` | 38 | `?SetIcon@CAppFrame@@QBEPAUHICON__@@PAU2@H@Z` | 见 §14。`SendMessageA(hWnd, WM_SETICON=0x80, (arg!=0), lParam)`。 |
| `IksApp` | `0x620E1BE0` | 14 | `?DrawMenuBar@CAppFrame@@QBEHXZ` | 见 §14。 |
| `IksApp` | `0x620E1BF0` | 14 | `?GetMenu@CAppFrame@@QBEPAUHMENU__@@XZ` | 见 §14。 |
| `IksApp` | `0x620E1C00` | 21 | `?GetSystemMenu@CAppFrame@@QBEPAUHMENU__@@H@Z` | 见 §14。 |
| `IksApp` | `0x620E1C20` | 21 | `?SetMenu@CAppFrame@@QBEHPAUHMENU__@@@Z` | 见 §14。 |
| `IksApp` | `0x620E1C40` | 14 | `?SetCapture@CAppFrame@@QBEPAUHWND__@@XZ` | 见 §10。`return SetCapture(m_hWnd);` |
| `IksApp` | `0x620E1C60` | 21 | `?ClientToScreen@CAppFrame@@QBEHPAUtagPOINT@@@Z` | 见 §14。 |
| `IksApp` | `0x620E1C80` | 21 | `?ScreenToClient@CAppFrame@@QBEHPAUtagPOINT@@@Z` | 见 §14。 |
| `IksApp` | `0x620E1CA0` | 14 | `?GetDC@CAppFrame@@QBEPAUHDC__@@XZ` | 见 §14。 |
| `IksApp` | `0x620E1CB0` | 21 | `?ReleaseDC@CAppFrame@@QBEHPAUHDC__@@@Z` | 见 §14。 |
| `IksApp` | `0x620E1CD0` | 56 | `??0tagD3DAppCreateState@@QAE@XZ` | 见 §10。`+0x00 = 0x30`（`dwSize=48`），`+0x44 = 1`，其余清零。 |
| `IksApp` | `0x620E1D30` | 15 | `?Is@CD3DFrame@@ABEKK@Z` | 返回 `(this->flags @ +0x134) & mask` —— 状态标志位查询。 |
| `IksApp` | `0x620E1D40` | 21 | `?Set@CD3DFrame@@ABEXK@Z` | `this->flags @ +0x134 |= mask`。 |
| `IksApp` | `0x620E1D60` | 23 | `?Reset@CD3DFrame@@ABEXK@Z` | `this->flags @ +0x134 &= ~mask`（`not eax` + `and`）。 |
| `IksApp` | `0x620E1D80` | 8 | `?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z` | `return 1;` —— **不做任何设备能力筛选，接受一切配置。** |
| `IksApp` | `0x620E1D90` | 3 | `?OnInitApp@CD3DFrame@@MAEJXZ` | `xor eax,eax; retn` → **`return 0;`** |
| `IksApp` | `0x620E1DA0` | 3 | `?OnInitDevice@CD3DFrame@@MAEJXZ` | `return 0;` |
| `IksApp` | `0x620E1DB0` | 3 | `?OnValidateDevice@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 |
| `IksApp` | `0x620E1DC0` | 5 | `?OnUpdateFrame@CD3DFrame@@MAEJM@Z` | `return 0;` —— 空钩子。 |
| `IksApp` | `0x620E1DD0` | 3 | `?OnScene@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 |
| `IksApp` | `0x620E1DE0` | 3 | `?OnInvalidateDevice@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 |
| `IksApp` | `0x620E1DF0` | 3 | `?OnDeleteDevice@CD3DFrame@@MAEJXZ` | `return 0;` |
| `IksApp` | `0x620E1E00` | 3 | `?OnCleanupApp@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 |
| `IksApp` | `0x620E1E10` | 5 | `?OnIntervalEvent@CD3DFrame@@MAEJK@Z` | `return 0;` —— 空钩子。 |
| `IksApp` | `0x620E1E20` | 7 | `?GetD3D@CD3DFrame@@QBEPAUIDirect3D8@@XZ` | `return this->m_pD3D;` |
| `IksApp` | `0x620E1E30` | 7 | `?GetD3DDevice@CD3DFrame@@QBEPAUIDirect3DDevice8@@XZ` | `return this->m_pDevice;` |
| `IksApp` | `0x620E1E40` | 7 | `?GetCurrentFPS@CD3DFrame@@QBEMXZ` | `return this->m_fFPS;`（**返回 float**） |
| `IksApp` | `0x620E1E50` | 25 | `?IsGDISurfaceFront@CD3DFrame@@QBEHXZ` | `GetCurrentSurfaceNo() == this->[+0x188]` —— 当前后台缓冲号是否等于「GDI 前置面」标记。 |
| `IksApp` | `0x620E1E70` | 35 | `?Present@CD3DFrame@@ABEJXZ` | 调 `IDirect3DDevice8::Present(ptbl+0x3C, this, 0,0,0,0)`（4 参全 0）； |
| `IksApp` | `0x620E1EA0` | 85 | `?PresentGDISurface@CD3DFrame@@QBEXXZ` | 循环「直到 `GetCurrentSurfaceNo()==0`」：每次先调设备虚表 `+0x90`（6 个参数， |
| `IksApp` | `0x620E1F00` | 51 | `?GetDeviceClearParam@CD3DFrame@@QBEXPAK0PAM0@Z` | 把 `Clear()` 的 4 个参数（`+0x15C` 标志、`+0x160` 颜色、`+0x164` float z、 |
| `IksApp` | `0x620E1F40` | 322 | `??0CD3DFrame@@IAE@XZ` | 先 `CAppFrame::CAppFrame(this)`，清 ~20 个字段，`*(this+169)=0`…，`memset(this+680, 0, 0x30)`，`*(this+170)=48`，装 vptr，然后： |
| `IksApp` | `0x620E20B0` | 87 | `sub_620E20B0` | MSVC 标准删除器，处理 `vector deleting destructor` 的 `a2 & 2` 分支： |
| `IksApp` | `0x620E2110` | 284 | `??1CD3DFrame@@UAE@XZ` | 逆序：装 vptr → `Logging("CD3DFrame::dtor")` → 若有 D3D8(`this[93]`) 则 `CleanupDevice` → **遍历显示模式表**（`this[79]`，stride **1328 B**，逐项 `sub_620E2230(项+1084)` 析构）→ `IksFree(表base+4)` 并清三字段 → 析构并释放 `this[191]`（`CTimeCounter`）→ 若 `flags&0x40` 则 `CoUninitialize()` → **恢复屏保/电源设置**（`SPI_SETSCREENSAVETIMEOUT(原值)`、`SPI_SETLOWPOWERTIMEOUT(原值)`）→ `~CAppFrame`。 |
| `IksApp` | `0x620E2310` | 571 | `?Create@CD3DFrame@@QAEJPAUtagD3DAppCreateState@@@Z` | D3D 应用**主初始化流水线**：拷入 0x54 字节创建参数 → `Direct3DCreate8(0xDC)` → |
| `IksApp` | `0x620E2550` | 34 | `?LoadCursorA@CD3DFrame@@QAEJPBD@Z` | 转发到 `Iks2DGrp!CD3DCursor::SetCursor(CD3DCursor*, HWND, IDirect3DDevice8*, const char*)`， |
| `IksApp` | `0x620E2580` | 3099 | `?EnumDevice@CD3DFrame@@AAEJXZ` | 枚举本机 D3D8 适配器/显示模式/深度模板组合，产出 `this+0xDC` 起的 |
| `IksApp` | `0x620E3290` | 53 | `sub_620E3290` | 初始化一个约 0xF0 B 的模式记录：清零 `+0xD4`、`+0xDC`、`+0xE0`、`+0xE4`、 |
| `IksApp` | `0x620E32D0` | 52 | `sub_620E32D0` | 比较两个模式记录（**步长 `0x20`=32 B**）的 `[0]`、`[4]`、`[0xC]` 三个 dword 是否全等 |
| `IksApp` | `0x620E3310` | 86 | `sub_620E3310` | 按偏好标志做**两级有序查找**：`prefer==0x10` 时先试 `sub_620E33F0` 再试 `sub_620E3370`； |
| `IksApp` | `0x620E3370` | 125 | `sub_620E3370` | 在 `this+0xDC` 的**步长 36 B** 数组里线性扫描，匹配 `[0]` 与 `[4]`； |
| `IksApp` | `0x620E33F0` | 130 | `sub_620E33F0` | 与 `0x620E3370` **逐指令同构**，唯一差别是类型字段匹配集合为 |
| `IksApp` | `0x620E3480` | 82 | `sub_620E3480` | ```c |
| `IksApp` | `0x620E36C0` | 182 | `?FindDepthStencilFormat@CD3DFrame@@AAEHIW4_D3DDEVTYPE@@W4_D3DFORMAT@@PAW43@@Z` | 从优先级表中挑第一个「设备支持」的深度/模板格式。 |
| `IksApp` | `0x620E3780` | 308 | `?ResetPresentParam@CD3DFrame@@IAEJXZ` | 从**当前显示模式表项**（1328 B/项）把呈现参数刷进 `CD3DFrame` 的字段区（`this+0x17C` 起，共 `0x34` = 52 字节）。 |
| `IksApp` | `0x620E3960` | 631 | `?InitDevice@CD3DFrame@@AAEJXZ` | 完整 D3D8 设备初始化：`Logging("CD3DFrame::InitDevice - %s")` → 用 `sub_620E3BE0` **降级搜索**出可用的 MSAA/多采样类型 → `AdjustWindow` → `ResetPresentParam` → `IDirect3D8::CreateDevice`(槽 +0x3C) → 设 `Clear` 参数、`SetRenderState` → `SetViewport`(槽 +0x1C) → `GetBackBuffer`(槽 +0x40) → 调虚槽 +0x8C/+0x90（Resize/Init 派生）→ `CD3DCursor::ValidateDevice` → `flags |= 4`。 |
| `IksApp` | `0x620E3BE0` | 541 | `sub_620E3BE0` | ★ **多采样类型降级瀑布**。参数 `(d3d8, adapter, devType, fmt, windowed, maxType)`，用 `IDirect3D8::CheckDeviceMultiSampleType`（槽 +0x2C）从 `maxType` **逐级降到底**：16→15→…→2→0，第一个成功的返回。全部失败则 `Logging` 后返回 `0x7FFFFFFF`。 |
| `IksApp` | `0x620E3E50` | 343 | `?ToggleScreenMode@CD3DFrame@@IAEJXZ` | 全屏/窗口切换：若 `flags&8`(全屏) 且当前模式表项 `[53]==0`（不支持全屏）→ `ForceWindowed`；否则翻转 bit3，重算模式（`sub_620E3BE0`）→ `AdjustWindow` → `ResetPresentParam` → `ResetDevice`；失败且非全屏 → `ForceWindowed`；成功则 `flags |= 2`。 |
| `IksApp` | `0x620E3FB0` | 164 | `?ResetScreenMode@CD3DFrame@@IAEJXZ` | 由**外部显式指定**模式（`sub_620E3310(模式表项, this+292, *186)`）后重置设备。与 Toggle 的区别：模式来源是参数而非翻转。 |
| `IksApp` | `0x620E4060` | 237 | `?ResetDevice@CD3DFrame@@IAEJXZ` | 设备重置：`CD3DCursor::InvalidateDevice` → 虚槽 +0x9C（ReleaseResources）→ `IDirect3DDevice8::Reset`(槽 +0x38) → `v6` 若 `-2005532292` 返回 `1375731706`；其它失败返回 `0x5203100B` 或 `-234881025`。成功 → 重置视口/GetBackBuffer/虚槽 +0x90（RestoreResources）→ `ValidateDevice` → `SetFocus` + `SetActiveWindow`。 |
| `IksApp` | `0x620E4150` | 20 | `?ForceWindowed@CD3DFrame@@AAEJXZ` | 仅 `Logging` + 返回 `1375731708`（`0x5203100C`）。**纯错误上报器**，真正切窗口化需调用方处理。 |
| `IksApp` | `0x620E4170` | 243 | `?CleanupDevice@CD3DFrame@@AAEXXZ` | 逆序释放：`flags &= 0xFFFFFFF9`（清 bit1/2）→ 若 device 存在则 `InvalidateDevice` + 虚槽 +0x9C/+0xA0 → 析构并释放 `CD3DCursor`（`sub_620E8C50`）→ `device->Release()`(槽 +8)，引用计数 >0 则 `wsprintf` + `Logging` → `d3d8->Release()` 同款 → 虚槽 +0xA4。 |
| `IksApp` | `0x620E4270` | 430 | `?UpdateFrame@CD3DFrame@@AAEJXZ` | 每帧主更新。`IDirect3DDevice8::TestCooperativeLevel`(槽 +0x0C)： |
| `IksApp` | `0x620E4420` | 217 | `?AdjustWindow@CD3DFrame@@AAEJXZ` | 全屏 → `SetWindowLongA(hwnd, GWL_STYLE(-16), *(*this+71))` + `SetWindowPos(hwnd, HWND_MESSAGE|SWP_*, 0,0, cx,cy, 0x50)`；窗口化 → `SetWindowLongA(hwnd,-16,*(*this+70))` + `AdjustWindowRect(&rect, style, TRUE)` + `SetWindowPos(hwnd, -2(HWND_TOP), x,y, W,H, 0x50)`。 |
| `IksApp` | `0x620E4500` | 13 | `?IsFullScreen@CD3DFrame@@QBEHXZ` | `(*((_DWORD*)this+77) >> 3) & 1` —— **bit3 = 全屏**。 |
| `IksApp` | `0x620E4510` | 38 | `?PostClose@CD3DFrame@@UBEXXZ` | `if (!(flags & 0x80)) { flags |= 0x80; PostMessageA(hwnd, WM_CLOSE(0x10), 0, 0); }` —— **幂等的"请求关闭"**。 |
| `IksApp` | `0x620E4540` | 114 | `?SetDeviceClearParam@CD3DFrame@@QBEJKKMK@Z` | `a2 != 0` 时若 `(a2 & 7) != 0` 存四参数并返回 0，否则 `-234881025`；`a2 == 0` 时恢复默认：`flags = ((caps->DeviceType != 0) ? 2 : 0) | 1`、`color=0`、`z=1.0f`、`stencil=0`。 |
| `IksApp` | `0x620E45C0` | 477 | `?Run@CD3DFrame@@UAEJXZ` | ```c |
| `IksApp` | `0x620E47A0` | 359 | `?IntervalEvent@CD3DFrame@@AAEJXZ` | ★ **固定步长（fixed-timestep）累加器**。CooperativeLevel 判定同上；成功时： |
| `IksApp` | `0x620E4910` | 36 | `?Pause@CD3DFrame@@QBEXH@Z` | `a2` 非 0 → `flags |= 0x10`；否则 `flags &= ~0x10`。**仅置位，不碰设备**。 |
| `IksApp` | `0x620E4940` | 22 | `?GetCurrentSurfaceNo@CD3DFrame@@IBEJXZ` | `return *((_DWORD*)this+86) % (*((_DWORD*)this+98) + 1);` —— 当前后台缓冲序号对 `(缓冲数+1)` 取模。`+98`(`*98`) = 后台缓冲个数。 |
| `IksApp` | `0x620E4960` | 121 | `?RenderScene@CD3DFrame@@AAEJXZ` | `Device->Clear`(槽 +0x48，用 `+0x15C..+0x168` 四参数) → 失败返回 `1375666176` → 虚槽 +0x98（DrawScene，返回值即结果）→ `CD3DCursor::Render` → `Device->EndScene`(槽 +0x44)。 |
| `IksApp` | `0x620E49E0` | 1804 | `?MsgProc@CD3DFrame@@EAEJPAUHWND__@@IIJ@Z` | CD3DFrame::MsgProc（虚表槽 off_620F7398[0x00]） |
| `IksApp` | `0x620E5570` | 56 | `sub_620E5570` | 见 §9。逐个析构（步长 `0x24`）→ `0x620E8C50`（operator delete）→ 三指针清零。 |
| `IksApp` | `0x620E55B0` | 33 | `sub_620E55B0` | 见 §13。`_Myfirst==NULL` 时短路返回 0。 |
| `IksApp` | `0x620E55E0` | 56 | `sub_620E55E0` | 见 §7。逐个析构（步长 `0x20`=32）→ `operator delete` → 三指针清零。 |
| `IksApp` | `0x620E5650` | 19 | `sub_620E5650` | 19 字节容器操作。 |
| `IksApp` | `0x620E56D0` | 14 | `sub_620E56D0` | 14 字节容器操作。 |
| `IksApp` | `0x620E56E0` | 12 | `sub_620E56E0` | 12 字节容器操作。 |
| `IksApp` | `0x620E5A00` | 14 | `sub_620E5A00` | 见 §11。`return operator_delete(p);`（`sub_620E8C50`） |
| `IksApp` | `0x620E5A10` | 835 | `sub_620E5A10` | 见 §2。`0x38E38E39` + `sar 3` = **÷36**（模拟器验证：36→1, 72→2, 720→20）。 |
| `IksApp` | `0x620E5EE0` | 198 | `sub_620E5EE0` | 见 §8。`lea esi, [eax+18h]` 元素步长 24。 |
| `IksApp` | `0x620E5FB0` | 19 | `sub_620E5FB0` | 同上族。 |
| `IksApp` | `0x620E5FD0` | 774 | `sub_620E5FD0` | 见 §3。`sar 5` = **÷32**。 |
| `IksApp` | `0x620E62E0` | 199 | `sub_620E62E0` | 见 §7。`lea esi, [ecx+10h]` 元素步长 16。 |
| `IksApp` | `0x620E6420` | 412 | `sub_620E6420` | 见 §5。同样 `sar 2`。 |
| `IksApp` | `0x620E65D0` | 46 | `sub_620E65D0` | 见 §12。`test eax,eax; jz skip` —— 目的为 NULL 时只算长度。 |
| `IksApp` | `0x620E6EA0` | 521 | `sub_620E6EA0` | 见 §4。`sar 2` = **÷4**。 |
| `IksApp` | `0x620E7220` | 27 | `sub_620E7220` | 见 §6。`p = new(0x14); p[1] = arg0; p[4] = arg4;`（dword 索引） |
| `IksApp` | `0x620E7240` | 37 | `sub_620E7240` | 见 §8。与上批 `0x620E65D0` 同构（计数版）。 |
| `IksApp` | `0x620E72C0` | 17 | `sub_620E72C0` | 17 字节转发。 |
| `IksApp` | `0x620E74D0` | 385 | `sub_620E74D0` | 见 §6。带 SEH；`rep movsd` 267 dword = 1068 B；对象偏移 `+0x43C`（1084）。 |
| `IksApp` | `0x620E7840` | 17 | `sub_620E7840` | 17 字节转发。 |
| `IksApp` | `0x620E7860` | 29 | `sub_620E7860` | 目的非 NULL 时拷 3 个 dword（12 B）。 |
| `IksApp` | `0x620E7B30` | 733 | `sub_620E7B30` | 标准 `std::sort` / `_Sort` 内省排序： |
| `IksApp` | `0x620E7E10` | 78 | `sub_620E7E10` | ```c |
| `IksApp` | `0x620E8530` | 286 | `sub_620E8530` | 对 32 B 元素做小段排序（插入排序 + 尾部处理），`asm:14454` 有自递归调用 → 参与快排/堆排的收尾。 |
| `IksApp` | `0x620E8810` | 412 | `sub_620E8810` | 接收 3 个 32 B 元素（拆成 3×(4 个 DWORD + 1 个 char + 4 个 int) = 3×9 参数 = 27，实际压 22 个），按 `sub_620E7E10` 的三键规则选出中位数并写出 pivot。 |
| `IksApp` | `0x620E8B60` | 10 | `sub_620E8B60` | `call sub_620E8B70; jmp loc_620E8B80`（后者 `_atexit(loc_620E8B90)`）。它是 `.data:620FB004` 里登记的**静态初始化表项**（`asm:22035 dd offset sub_620E8B60`）→ **DLL 加载时由 CRT 自动调用**。 |
| `IksApp` | `0x620E8B70` | 167 | `sub_620E8B70` | ```asm |
| `IksApp` | `0x620E8C20` | 36 | `sub_620E8C20` | ```c |
| `IksApp` | `0x620E8C50` | 35 | `sub_620E8C50` | `if (p && sub_620E8CE0(p) == 0) sub_620E95AE(p);` —— 语义是 **「池归还成功则不 free；池不认领才 free」**。 |
| `IksApp` | `0x620E8C80` | 26 | `_DllMain@12` | 26 B，与 `0x620E8C50` 同族（`operator delete` 包装）。 |
| `IksApp` | `0x620E8CA0` | 61 | `sub_620E8CA0` | `if (a2 > 0x20 || !pool[8]) return 0;` → 进临界区 → 从 `pool[8]` 取一块，`pool[8] = block->next`，出临界区 → 返回块。 |
| `IksApp` | `0x620E8CE0` | 84 | `sub_620E8CE0` | ★ **指针归属校验 + 归还**： |
| `IksApp` | `0x620E906E` | 16 | `sub_620E906E` | 16 字节，疑为容器尾指针访问器。 |
| `IksApp` | `0x620EB871` | 45 | `sub_620EB871` | 见 §5。`GetModuleHandleA(NULL)` → `'MZ'`(0x5A4D) 校验 → |
| `IksApp` | `0x620ECD82` | 87 | `sub_620ECD82` | 见 §4。遍历 `off_620FB790` 环形链表，按 `[block+0x10] <= addr < [block+0x14]` 定位； |
| `IksApp` | `0x620ECDD9` | 69 | `sub_620ECDD9` | 见 §3。累加块大小 → 原字节清零 → `[block+4] = 0xF1` → |
| `IksApp` | `0x620ED026` | 292 | `sub_620ED026` | 见 §1。256 字节块（头 8 + 数据 248），写 `*ptr=(BYTE)n` 记录跳过量， |
| `IksApp` | `0x620ED14A` | 169 | `sub_620ED14A` | 见 §2。`(addr - base) >> 12` 定位 4 KB 块；缩短/延长两种路径； |
| `IksBase` | `0x62006160` | 151 | `??0CIpfRead@@QAE@PBD@Z` | IPF 读取器构造。清 `+4/+8/+0C`，装 vftable，按 `ms_ref` 引用计数懒初始化全局临界区，加锁；若传入文件名则直接 `OpenIPF`。 |

> 其余 61 个见 `01-summaries/domains.json`。


## audio

**音频** — BGM / SE / 音量 / 淡入淡出 / DirectSound / ADPCM 解码

总 254 个函数（business 151，待命名 87，仍黑盒 35）

> 另有 103 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00402DB0` | 582 | `sub_402DB0` | 系统音（SE）播放器。先 `sub_403000` 取当前显示模式块（14 dword）并整块覆盖； |
| `GA_chs_window` | `0x00403420` | 92 | `sub_403420` | 极薄封装：`*(this+4)+24`（禁用标志）非 0 或 `*(this+8)`（wave handle）为 0 时返回 0； |
| `GA_chs_window` | `0x004034E0` | 52 | `sub_4034E0` | 同样两道前置检查后转 `CDS::SetVolume(*(this), *(this+8), a2, a3, a4)`（三参数全透传）。 |
| `GA_chs_window` | `0x004035A0` | 63 | `sub_4035A0` | **双模**：`*(this+4)+24==0`（未禁用）时走 `SetVolume(*(this), wave, *(mode+20), 0, 0)`（只静音）； |
| `GA_chs_window` | `0x00403840` | 376 | `sub_403840` | `impl_GetStrFromIdx` 取字符串 → `OpenWave` → `SetVolume` → `PlayWave` → 结束时 `CloseWave`。 |
| `GA_chs_window` | `0x00406230` | 1000 | `_WinMain@16` | 程序主入口。先 `sub_403040`/`sub_403140`（堆）准备，`sub_4039C0` 建全局帧单例； |
| `GA_chs_window` | `0x0040CB40` | 1869 | `sub_40CB40` | 从配置读声音开关与音量。`CIdxRead::Open` 后 `OpenSection("BASE")` → `"CONFIG"` → 读 |
| `GA_chs_window` | `0x0040D600` | 139 | `sub_40D600` | 先 `sub_4055D0`（重载画面资源），再 `sub_40D820`；中间按 `IsPlaying`/`StopWave`/`SetVolume`/`PlayWave` 换音。 |
| `GA_chs_window` | `0x0040D690` | 116 | `sub_40D690` | 与 `0x40D600` 同构，少一条 `IsPlaying` 检查。 |
| `GA_chs_window` | `0x0040D710` | 116 | `sub_40D710` | 与 `0x40D690` 逐字节同构（116 B vs 116 B），疑为不同分支的同一音效序列。 |
| `GA_chs_window` | `0x0041AB70` | 295 | `sub_41AB70` | 标题/LOGO/OP 场景的 BGM 播放：`OpenWave` → `SetVolume` → `PlayWave` → |
| `GA_chs_window` | `0x0041C920` | 2579 | `sub_41C920` | ADV 剧本用的音频总线。`CIdxRead` 开 `Open` 后依次 `OpenSection` 并读键： |
| `GA_chs_window` | `0x0041D960` | 345 | `sub_41D960` | 只走 `ADV_SE` 段：`"%s%s%s"` 拼路径 → `OpenWave` → `SetVolume` → `PlayWave`。 |
| `GA_chs_window` | `0x0041FBE0` | 290 | `sub_41FBE0` | 语音播放，唯一出现 **`"%s%s%s.wav"`** 格式串（后缀硬编码）， |
| `GA_chs_window` | `0x0041FD10` | 681 | `sub_41FD10` | 与 `0x41D960`/`0x41FBE0` 同族但更完整：`ADV_SE` 段 + `"%s%s%s"`，前后各带 |
| `GA_chs_window` | `0x00429200` | 578 | `sub_429200` | 纯调度：依次调 `sub_412570`、`sub_412600`、`0x41D860`、`0x41D960`、`0x41DAC0`， |
| `GA_chs_window` | `0x00492370` | 755 | `sub_492370` | 3D 音源（`CDS` 封装）播放：`PlayWave` + `SetVolume` + **`SetFadeOut`** + `CloseWave`。 |
| `GA_chs_window` | `0x00492670` | 597 | `sub_492670` | `OpenWave` → **`CDS::GetFrequency`（唯一取采样率的地方）** → `SetVolume` → `PlayWave` → `CloseWave`。 |
| `GA_chs_window` | `0x00492EB0` | 2463 | `sub_492EB0` | 3D 音效空间化：`OpenWave` → **`CDS::SetBufferParams(_DS3DBUFFER)`** 设 3D 缓冲参数 → |
| `IksBase` | `0x620034C0` | 10 | `?SetLastError@CIpfRead@@IAEXK@Z` | 写状态字。`this->m_status = a2`。 |
| `IksBase` | `0x620034D0` | 8 | `?ResetLastError@CIpfRead@@IAEXXZ` | `*((_DWORD*)this + 1) = 0;` —— **把 `CIpfRead+0x04` 清零**，即清除最后的错误码。 |
| `IksBase` | `0x62003500` | 14 | `??0CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | 临界区封装构造。`InitializeCriticalSection(this)`，返回 `this`。 |
| `IksBase` | `0x62003510` | 8 | `??1CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ` | 临界区包装类析构，直接转调 `DeleteCriticalSection`。 |
| `IksBase` | `0x62003520` | 22 | `??4CRITICAL_SECTIONEX@AdmCMem@@QAEAAU01@ABU01@@Z` | 临界区按值拷贝。`rep movsd` 搬 **6 个 dword = 0x18 字节**，返回 `this`。 |
| `IksBase` | `0x62006400` | 153 | `?CloseIPF@CIpfRead@@QAEHXZ` | 关闭归档，两级释放。先释放 `+0xC` 数据流（`sub_62005BA0` 收尾 + 池释放）并清零；再释放 `+8` 目录索引（先池释放其 `+4` 子指针，再把 `+4/+8/+0xC` 清零，最后池释放对象本身）并清零。 |
| `IksBase` | `0x62006550` | 108 | `?CloseInternalFile@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@@Z` | 关闭归档内成员文件。加锁 → `sub_62005F50` 从成员表摘除并释放 → 返回码存 `m_status` → 返回 `(status == 0)`。 |
| `IksBase` | `0x62006710` | 118 | `?SetInternalFilePointer@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@HH@Z` | 定位成员读写游标。加锁 → 三参转调 `sub_620060F0(m_pReader, file, offset, origin)` → 返回码存 `m_status` → 返回 `(status == 0)`。 |
| `IksBase` | `0x62006880` | 84 | `?InstallIPFProc@@YAHXZ` | 向 MMIO 子系统注册 IPF 两个扩展名。按 `Addend` 引用计数懒注册：首次注册 `'IPFE'`（`0x20465049`）与 `'PAK '`（`0x204B4150`），flags `0x10010000`；任一失败返回 0，否则 1。 |
| `IksBase` | `0x620068E0` | 445 | `?UnInstallIPFProc@@YAXXZ` | 反注册 IPF 并拆掉全局归档缓存。引用计数归零后：懒建全局 `std::map` 缓存 → 遍历所有缓存的 `CIpfRead*`，逐个「收尾子对象（`sub_62007740`）→ `~CIpfRead` → 池释放」→ 清空 map → `mmioInstallIOProcA(.., NULL, 0x20000)` 卸载两个扩展名 → 再按第二层引用计数释放 map 本体（`_Lockit` 保护下取 `dword_62030620` 全局块并释放）。 |
| `IksBase` | `0x6200A580` | 30 | `?Close@CLog@@AAEJXZ` | 关日志文件。句柄非 `INVALID_HANDLE_VALUE` 时 `CloseHandle` 并复位为 `-1`；恒返回 0。 |
| `IksBase` | `0x6200A600` | 30 | `?SetLogFileName@CLog@@QAEJPBD@Z` | 设置日志文件名（仅在尚未打开时）。若已有句柄返回 `0x0F1210201`（`-249495039`，已在用错误）；否则转 `CLog::Open(a2)`。 |
| `IksSnd` | `0x62041000` | 10 | `?SetLastError@CDS@@ABEXH@Z` | CDS::SetLastError |
| `IksSnd` | `0x62041010` | 15 | `??4CDS@@QAEAAV0@ABV0@@Z` | 赋值运算符，只拷 `CDS+4`（错误码字段）：`this[1] = *(a2+4)`。**注意：不拷贝 `CDS+0`（wave 句柄）**——`CDS` 的句柄由构造/析构独占管理，赋值只传错误码。 |
| `IksSnd` | `0x62041020` | 4 | `?GetLastError@CDS@@QBEKXZ` | CDS::GetLastError |
| `IksSnd` | `0x62041030` | 96 | `sub_62041030` | ```c |
| `IksSnd` | `0x62041090` | 1155 | `sub_62041090` | 用 `mmioOpenA/mmioDescend/mmioRead/mmioAscend` 手工解析 RIFF/WAVE：`fmt `(0x45564157... 实际 `fccType=WAVE`)、`data`、可选 `fact`，读 `WAVEFORMATEX` 18 B，若 `wFormatTag != 1`(PCM) 则 `acmStreamOpen` 建解码流。 |
| `IksSnd` | `0x62041530` | 69 | `sub_62041530` | 调用 mmioClose（RIFF/WAV 文件 IO（WINMM 多媒体 IO））；调用 2 个内部函数；被 4 处调用 |
| `IksSnd` | `0x62041580` | 43 | `sub_62041580` | 调用 1 个内部函数；被 1 处调用 |
| `IksSnd` | `0x620415B0` | 46 | `sub_620415B0` | 调用 mmioSeek（RIFF/WAV 文件 IO（WINMM 多媒体 IO））；被 3 处调用 |
| `IksSnd` | `0x620415E0` | 514 | `sub_620415E0` | 调用 mmioRead, mmioSeek（RIFF/WAV 文件 IO（WINMM 多媒体 IO））；调用 2 个内部函数；被 1 处调用 |
| `IksSnd` | `0x620417F0` | 169 | `sub_620417F0` | 调用 2 个内部函数；被 2 处调用 |
| `IksSnd` | `0x620418A0` | 212 | `sub_620418A0` | 调用 ??1CMem@@UAE@XZ；调用 3 个内部函数；被 5 处调用 |
| `IksSnd` | `0x62041980` | 96 | `sub_62041980` | 调用 ??1CMem@@UAE@XZ；调用 1 个内部函数；被 1 处调用 |
| `IksSnd` | `0x620419E0` | 1156 | `sub_620419E0` | 大型函数；调用 CreateEventA（事件/同步对象操作）；调用 13 个内部函数；被 2 处调用 |
| `IksSnd` | `0x62041FC0` | 660 | `sub_62041FC0` | 调用 3 个内部函数；被 3 处调用 |
| `IksSnd` | `0x62042260` | 382 | `sub_62042260` | 调用 1 个内部函数；被 1 处调用 |
| `IksSnd` | `0x62042870` | 26 | `sub_62042870` | 被 1 处调用 |
| `IksSnd` | `0x62042890` | 33 | `sub_62042890` | 被 1 处调用 |
| `IksSnd` | `0x620428C0` | 66 | `sub_620428C0` | 调用 2 个内部函数；被 3 处调用 |
| `IksSnd` | `0x62042910` | 155 | `sub_62042910` | 调用 CloseHandle（事件/同步对象操作）；调用 1 个内部函数；被 3 处调用 |
| `IksSnd` | `0x620429B0` | 31 | `sub_620429B0` | 读音量节点当前音量（厘贝）：经 this[4] 的 vtable+0x18 取，节点无后端时返回 0。 |
| `IksSnd` | `0x620429D0` | 41 | `sub_620429D0` | 立即写音量（厘贝）到 DS 后端：this[1]=值，再调 this[4] 的 vtable+0x3C。失败返回 0x510A0801。 |
| `IksSnd` | `0x62042B80` | 77 | `sub_62042B80` | 被 1 处调用 |
| `IksSnd` | `0x62042BD0` | 82 | `sub_62042BD0` | 被 1 处调用 |
| `IksSnd` | `0x62042C30` | 36 | `sub_62042C30` | 被 1 处调用 |
| `IksSnd` | `0x62042C60` | 36 | `sub_62042C60` | 被 1 处调用 |
| `IksSnd` | `0x62042C90` | 43 | `sub_62042C90` | 调用 2 个内部函数；被 1 处调用 |
| `IksSnd` | `0x62042CC0` | 172 | `sub_62042CC0` | `sin((t-t0)*ω)` → 方向取反 → 线性插值 → `SetVolume(槽+0x3C)`；到点清位/转 `0x4000000`。见上文 §4。 |
| `IksSnd` | `0x62043260` | 212 | `sub_62043260` | 在 `this[17]..this[18]`（stride 8，元素 `{id, wave*}`）上**手写二分查找** `a2`，命中返回 `*(node+4)`（wave 指针），未命中返回 0。 |
| `IksSnd` | `0x62043680` | 12 | `StartAddress` | 薄封装；调用 1 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x620437F0` | 30 | `sub_620437F0` | 调用 2 个内部函数；被 1 处调用 |
| `IksSnd` | `0x62043810` | 365 | `sub_62043810` | 调用 4 个内部函数；被 5 处调用 |
| `IksSnd` | `0x62043980` | 197 | `??0CDS@@QAE@XZ` | 完整的两级惰性初始化： |
| `IksSnd` | `0x62043A50` | 204 | `??0CDS@@QAE@ABV0@@Z` | 与默认构造**逐行相同**，唯一差别是先 `this[1] = *(a2+1)`（拷错误码）再走同一套惰性设备创建。 |
| `IksSnd` | `0x62043B20` | 80 | `??1CDS@@QAE@XZ` | ```c |
| `IksSnd` | `0x62043B70` | 45 | `?Init@CDS@@QAEHPAUHWND__@@KK@Z` | CDS::Init |
| `IksSnd` | `0x62043BA0` | 50 | `?OpenWave@CDS@@QBEPAXPBDK@Z` | CDS::OpenWave |
| `IksSnd` | `0x62043D90` | 45 | `?CopyWave@CDS@@QBEPAXPAX@Z` | CDS::CopyWave |
| `IksSnd` | `0x62043EF0` | 45 | `?PlayWave@CDS@@QBEHPAXKK@Z` | CDS::PlayWave |
| `IksSnd` | `0x62043FB0` | 35 | `?PauseWave@CDS@@QBEHPAX@Z` | CDS::PauseWave |
| `IksSnd` | `0x62044070` | 35 | `?StopWave@CDS@@QBEHPAX@Z` | CDS::StopWave |
| `IksSnd` | `0x620441A0` | 35 | `?CloseWave@CDS@@QBEHPAX@Z` | CDS::CloseWave |
| `IksSnd` | `0x62044380` | 19 | `?IsPlaying@CDS@@QBEHPAX@Z` | CDS::IsPlaying |
| `IksSnd` | `0x62044430` | 19 | `?IsInEffect@CDS@@QBEHPAX@Z` | CDS::IsInEffect |
| `IksSnd` | `0x62044450` | 40 | `?SetFadeOut@CDS@@QBEHPAXK@Z` | 薄包装 → `0x62044480`，返回值存 `CDS+4`。 |
| `IksSnd` | `0x62044540` | 40 | `?GetVolume@CDS@@QBEHPAXPAJ@Z` | 包装 → `0x62044570`，`*a3` 输出当前 dB 值。 |
| `IksSnd` | `0x62044600` | 50 | `?SetVolume@CDS@@QBEHPAXJHK@Z` | 薄包装，转调 `0x62044640`，把返回值存 `CDS+4`，返回 `==0`。 |
| `IksSnd` | `0x62044750` | 40 | `?GetBufferParams@CDS@@QBEHPAXPAU_DS3DBUFFER@@@Z` | CDS::GetBufferParams |
| `IksSnd` | `0x62044810` | 45 | `?SetBufferParams@CDS@@QBEHPAXPBU_DS3DBUFFER@@K@Z` | CDS::SetBufferParams |
| `IksSnd` | `0x620448D0` | 35 | `?GetListenerParams@CDS@@QBEHPAU_DS3DLISTENER@@@Z` | CDS::GetListenerParams |
| `IksSnd` | `0x620449D0` | 40 | `?SetListenerParams@CDS@@QBEHPBU_DS3DLISTENER@@K@Z` | CDS::SetListenerParams |
| `IksSnd` | `0x62044AD0` | 28 | `?CommitDeferredSettings@CDS@@QBEHXZ` | CDS::CommitDeferredSettings |
| `IksSnd` | `0x62044BB0` | 28 | `?GetDefaultFrequency@CDS@@QBEKXZ` | CDS::GetDefaultFrequency |
| `IksSnd` | `0x62044C40` | 40 | `?GetFrequency@CDS@@QBEHPAXPAK@Z` | CDS::GetFrequency |
| `IksSnd` | `0x62044D00` | 40 | `?SetFrequency@CDS@@QBEHPAXK@Z` | CDS::SetFrequency |
| `IksSnd` | `0x62044DC0` | 282 | `sub_62044DC0` | 把相对路径拼到模块目录后。调用 `std::string` 系列（`_Split`/`_Eos`/`_Tidy`，`asm:7609/7638/7643/7714`）做拼接。 |
| `IksSnd` | `0x62044EE0` | 189 | `sub_62044EE0` | 把路径拆成（盘符/目录/文件名/扩展名）四段写进 `a3` 指向的栈结构，供 `0x62043BE0`(OpenWave) 传给 `0x620419E0`(装载器)。 |
| `IksSnd` | `0x62045010` | 19 | `sub_62045010` | 薄封装；被 1 处调用 |
| `IksSnd` | `0x62045030` | 602 | `sub_62045030` | 调用 8 个内部函数；被 4 处调用 |
| `IksSnd` | `0x620452F0` | 579 | `sub_620452F0` | 调用 2 个内部函数；被 1 处调用 |
| `IksSnd` | `0x62045540` | 56 | `sub_62045540` | 被 1 处调用 |
| `IksSnd` | `0x62045580` | 19 | `sub_62045580` | 薄封装；被 1 处调用 |
| `IksSnd` | `0x620455B0` | 279 | `sub_620455B0` | 调用 7 个内部函数；被 2 处调用 |
| `IksSnd` | `0x620456F0` | 282 | `sub_620456F0` | 调用 3 个内部函数；被 5 处调用 |
| `IksSnd` | `0x62045810` | 579 | `sub_62045810` | 调用 2 个内部函数；被 3 处调用 |
| `IksSnd` | `0x62045A60` | 52 | `sub_62045A60` | 被 1 处调用 |
| `IksSnd` | `0x62045AA0` | 264 | `sub_62045AA0` | 调用 2 个内部函数；被 4 处调用 |
| `IksSnd` | `0x62045C80` | 43 | `sub_62045C80` | 被 1 处调用 |
| `IksSnd` | `0x62045D60` | 23 | `sub_62045D60` | 薄封装；被 1 处调用 |
| `IksSnd` | `0x62045D80` | 201 | `sub_62045D80` | 被 4 处调用 |
| `IksSnd` | `0x62045E90` | 22 | `sub_62045E90` | 薄封装；被 1 处调用 |
| `IksSnd` | `0x62045EB0` | 27 | `sub_62045EB0` | 调用 2 个内部函数；被 1 处调用 |
| `IksSnd` | `0x62045ED0` | 65 | `sub_62045ED0` | 被 2 处调用 |
| `IksSnd` | `0x62045F20` | 65 | `sub_62045F20` | 被 2 处调用 |
| `IksSnd` | `0x62045F70` | 10 | `sub_62045F70` | 薄封装；调用 1 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x620460E0` | 78 | `sub_620460E0` | 调用 4 个内部函数；被 18 处调用 |
| `IksSnd` | `0x62046130` | 65 | `sub_62046130` | 调用 4 个内部函数；被 31 处调用 |
| `IksSnd` | `0x62046180` | 26 | `_DllMain@12` | 调用 OutputDebugStringA；引用字符串 `IksSnd.dll - (c) 2002 Ikusab`；被 1 处调用 |
| `IksSnd` | `0x62046240` | 23 | `?Init@CMusic@@QAEHPAUHWND__@@KK@Z` | CMusic::Init |
| `IksSnd` | `0x62046260` | 18 | `?OpenWave@CMusic@@QBEPAXPBDK@Z` | CMusic::OpenWave |
| `IksSnd` | `0x62046280` | 23 | `?PlayWave@CMusic@@QBEHPAXKK@Z` | CMusic::PlayWave |
| `IksSnd` | `0x620462E0` | 13 | `?PauseWave@CMusic@@QBEHPAX@Z` | CMusic::PauseWave |
| `IksSnd` | `0x620462F0` | 13 | `?StopWave@CMusic@@QBEHPAX@Z` | CMusic::StopWave |
| `IksSnd` | `0x62046300` | 13 | `?CloseWave@CMusic@@QBEHPAX@Z` | CMusic::CloseWave |
| `IksSnd` | `0x62046370` | 13 | `?CopyWave@CMusic@@QBEPAXPAX@Z` | CMusic::CopyWave |
| `IksSnd` | `0x62046380` | 13 | `?IsPlaying@CMusic@@QBEHPAX@Z` | CMusic::IsPlaying |
| `IksSnd` | `0x62046390` | 18 | `?SetFadeOut@CMusic@@QBEHPAXK@Z` | CMusic::SetFadeOut |
| `IksSnd` | `0x620463B0` | 28 | `?SetVolume@CMusic@@QBEHPAXJHK@Z` | CMusic::SetVolume |
| `IksSnd` | `0x620463D0` | 18 | `?GetBufferParams@CMusic@@QBEHPAXPAU_DS3DBUFFER@@@Z` | CMusic::GetBufferParams |
| `IksSnd` | `0x620463F0` | 23 | `?SetBufferParams@CMusic@@QBEHPAXPAU_DS3DBUFFER@@K@Z` | CMusic::SetBufferParams |
| `IksSnd` | `0x62046410` | 13 | `?GetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@@Z` | CMusic::GetListnerParams |
| `IksSnd` | `0x62046420` | 18 | `?SetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@K@Z` | CMusic::SetListnerParams |
| `IksSnd` | `0x62046440` | 5 | `?CommitDeferredSettings@CMusic@@QBEHXZ` | CMusic::CommitDeferredSettings |
| `IksSnd` | `0x62046450` | 5 | `?GetDefaultFrequency@CMusic@@QBEKXZ` | CMusic::GetDefaultFrequency |
| `IksSnd` | `0x620464B0` | 18 | `?GetFrequency@CMusic@@QBEHPAXPAK@Z` | 纯转发，直接 `return CDS::GetFrequency(this, a2, a3)`；`a3` 输出采样率。 |
| `IksSnd` | `0x620464D0` | 18 | `?SetFrequency@CMusic@@QBEHPAXK@Z` | 纯转发到 `CDS::SetFrequency`（采样率设置，`a3`=Hz）。 |
| `IksSnd` | `0x620464F0` | 4 | `?GetLastError@CMusic@@QBEKXZ` | CMusic::GetLastError |
| `IksSnd` | `0x62046500` | 12 | `??0CMusic@@QAE@XZ` | `CDS::CDS(this); return this;` —— 纯转发。 |
| `IksSnd` | `0x62046570` | 19 | `??0CMusic@@QAE@ABV0@@Z` | `CDS::CDS(this, a2); return this;` |
| `IksSnd` | `0x62046590` | 15 | `??4CMusic@@QAEAAV0@ABV0@@Z` | 与 `CDS::operator=` 字节级相同。 |
| `IksSnd` | `0x620465A0` | 5 | `??1CMusic@@QAE@XZ` | `CDS::~CDS(this);` —— **纯跳板**。队列说「已剔除 0 个 thunk」，说明判定 thunk 的条件没覆盖到「写在同一段但带 attributes: thunk 注释」这种形态。 |
| `IksSnd` | `0x62046760` | 100 | `sub_62046760` | `std::length_error` 的「由 char* 消息构造」版本：先 `exception::exception(char const* const*)`，再把 `a2` 的字符串拷进内嵌 `std::string`（`+0x0C`），最后装 `std::logic_error::vftable`（派生类再把 vftable 覆写成 `length_error`）。 |
| `IksSnd` | `0x620467C4` | 13 | `sub_620467C4` | 薄封装；虚表槽 off_620554F8[0x04]；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x620467D1` | 29 | `sub_620467D1` | 虚表槽 off_62055518[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x6204682B` | 28 | `sub_6204682B` | 虚表槽 off_62055518[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x62046847` | 93 | `sub_62046847` | `std::logic_error` 的**拷贝构造基类部分**：`exception::exception(copy)` + 拷 `[+0x0C]` 字节 + 重建内嵌 `std::string`（`_Tidy` + `assign`），装 `logic_error::vftable`。被 `length_error` / `out_of_range` 的拷贝构造复用。 |
| `IksSnd` | `0x620468E1` | 29 | `sub_620468E1` | 虚表槽 off_620554F8[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x620468FE` | 28 | `sub_620468FE` | 虚表槽 off_620554F8[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x6204691A` | 24 | `sub_6204691A` | `std::length_error` 拷贝构造：调 `sub_62046847` 后把 vptr 换成 `??_7length_error@std@@6B@`。 |
| `IksSnd` | `0x620469C9` | 29 | `sub_620469C9` | 虚表槽 off_6205552C[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x620469E6` | 28 | `sub_620469E6` | 虚表槽 off_6205552C[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x62046A02` | 24 | `sub_62046A02` | `std::out_of_range` 拷贝构造：同上，vptr 换 `??_7out_of_range@std@@6B@`。 |
| `IksSnd` | `0x62047335` | 16 | `sub_62047335` | 经典 CRT 存取器：返回旧的 `dword_6205B7DC` 并写入新值 —— 与 `_set_purecall_handler` / `_set_terminate` 的源码形态完全一致（`{ old = g; g = p; return old; }`）。**具体是哪一个 handler 未定**：`.asm` 中 `dword_6205B7DC` 仅有本函数两处引用（读 + 写），初值 `dd 0`，无其他访问者。 |
| `IksSnd` | `0x62047969` | 28 | `sub_62047969` | 虚表槽 off_62055594[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） |
| `IksSnd` | `0x62047A2B` | 22 | `sub_62047A2B` | `std::exception::~exception()`：把 vptr 设回基类 `??_7exception@@6B@`，若 `[+8]`（名字缓冲区标志）非 0，则 `free(this+4)`（`sub_62046130`）。 |
| `IksSnd` | `0x62047AED` | 11 | `sub_62047AED` | `type_info` 构造：`*this = &type_info::vftable`，`retn 4` 吞掉一个参数。 |
| `IksSnd` | `0x620497F9` | 45 | `sub_620497F9` | 不调 `GetVersionExA`，直接从主模块 PE 头读 `OptionalHeader.MajorSubsystemVersion`/`MinorSubsystemVersion`（`e_lfanew` → `+0x1A`/`+0x1B`）写入 `a1[0..1]`，即「用链接时子系统版本近似 OS 版本」。 |
| `IksSnd` | `0x6204AD0A` | 87 | `sub_6204AD0A` | 由用户指针反查所属 region 与块内位置：在全局 region 环形链中找 `desc[4] < p < desc[5]`；要求 16 字节对齐且页内偏移 `>=0x100`；输出 `*a2`=region 描述符、`*a3`=`p & 0xFFFFF000`（页基址），返回该块首地址（`page + 8 + ((off-0x100)>>4)`）。不命中返回 0。 |
| `IksSnd` | `0x6204AD61` | 69 | `sub_6204AD61` | 把块归还到 region 目录：`*(region + 8*((addr-region[4])>>12) + 24) += *chain`、清 `*chain`、`next=241(0xF1)`；当目录项累计到 `0xF0(240)` 时 `++dword_6205B83C`，到 32 就 `sub_6204AC48(16)` 反提交页。 |
| `IksSnd` | `0x6204AFAE` | 292 | `sub_6204AFAE` | 在单个 region 的目录里找 `a3` 个连续空闲单元并标记占用（`*p = a3`），处理「当前块尾部剩余空间」（`a1+4`）与从块头回卷扫描两种情况，返回块指针（等价式 `16*(block+8) - 15*a1`）。 |
| `IksSnd` | `0x6204B0D2` | 169 | `sub_6204B0D2` | 在**不移动数据**的前提下调整块大小：若现有单元数 `v4 > a4` 就缩短（`*chain=a4`、目录计数加回差量，返回 1）；若 `v4 < a4` 则检查后面是否有足够连续空单元，够则延长并移动 region 的「当前块游标」，否则返回 0（由调用方退化为重新分配 + 拷贝）。 |


## memory

**内存管理** — CMem 池 / 分配释放 / 缓冲区

总 258 个函数（business 130，待命名 103，仍黑盒 17）

> 另有 128 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `Iks2DGrp` | `0x620A35F9` | 324 | `sub_620A35F9` | 引用 `dword_6211B948` + `off_6211B938`，常量 **`0x100000`**（1 MB）与 **`0x400000`**（4 MB）。 |
| `Iks3DGrp` | `0x100216D2` | 324 | `sub_100216D2` | **★★★ VC6 CRT 的 `_heap_init()` —— 堆子系统首次初始化，铁证。** |
| `IksApp` | `0x620ECB26` | 324 | `sub_620ECB26` | ```c |
| `IksApp` | `0x620ECE1E` | 520 | `sub_620ECE1E` | 调用 VirtualAlloc（内存分配/释放）；调用 3 个内部函数；被 3 处调用 |
| `IksBase` | `0x62001050` | 84 | `sub_62001050` | 同结构，元素大小 **0x1C = 28 B**，析构函数 `CIdxRead::~CIdxRead`。 |
| `IksBase` | `0x62001E70` | 62 | `sub_62001E70` | 对索引行字符串算 32 位哈希：滚动 `hash = c + (hash << 8)`，超 23 位则 `%= 0xFFF9D7`，末字节再叠一个"字符和"到高 8 位。 |
| `IksBase` | `0x62001EB0` | 289 | `sub_62001EB0` | 解析一行索引条目：`memset(out,0,0x1C)` 后，定位首字段，若行以 `'['`(0x5B) 开头则扫描到 `']'`(0x5D) 取下标段；否则按字段分隔继续。产出 `out+0x18` 等处共 7 个 dword。 |
| `IksBase` | `0x62001FE0` | 47 | `sub_62001FE0` | 位图查表判断字符是否为分隔符。`dword_62026234[c>>5] & (1 << (c & 0x1F))`，且排除 `c<=0`、`c==127`。 |
| `IksBase` | `0x62002010` | 66 | `sub_62002010` | 从当前位置用 `CharNextExA` 前进，直到遇到分隔符或到达上界。**MBCS 安全**（用 `CharNextExA` 而非 `++`）。 |
| `IksBase` | `0x62002060` | 64 | `sub_62002060` | 前进到 `'\n'`(0x0A) 之后一格；到上界返回 0。 |
| `IksBase` | `0x620020A0` | 47 | `sub_620020A0` | 把 `[a2, a3)` 区间的字节拷到 `a1` 并补 `'\0'`，返回写入结束后的指针。 |
| `IksBase` | `0x62002980` | 19 | `sub_62002980` | `return this[1] ? (this[2] - this[1]) >> 3 : 0;` —— 8 B 元素 vector 的 `size()`。 |
| `IksBase` | `0x62002B60` | 588 | `sub_62002B60` | 元素 **8 字节**版本。用 `>> 3` 直接算个数（8 是 2 的幂，无需魔数）。 |
| `IksBase` | `0x62002DC0` | 52 | `sub_62002DC0` | **8 字节元素的区间拷贝**。 |
| `IksBase` | `0x62002E00` | 33 | `sub_62002E00` | `return this[1] ? (this[2] - this[1]) / 24 : 0;` —— 24 B 元素 vector 的 `size()`。 |
| `IksBase` | `0x62002E30` | 829 | `sub_62002E30` | **元素 24 字节的 `std::vector` 批量插入**。 |
| `IksBase` | `0x620031F0` | 14 | `sub_620031F0` | `*a2 = *this[1];` —— 取 `vector`/容器首元素到输出参数。返回 `a2`。 |
| `IksBase` | `0x620034E0` | 4 | `?GetLastError@CIpfRead@@QAEKXZ` | 返回 `this->m_status`（`+4`）。 |
| `IksBase` | `0x62003540` | 10 | `?SetLastError@CMem@@AAEXK@Z` | 写 `CMem::m_nLastError`（`+4`）。 |
| `IksBase` | `0x62003550` | 8 | `?ResetLastError@CMem@@AAEXXZ` | 清零 `CMem::m_nLastError`。 |
| `IksBase` | `0x62003560` | 4 | `?GetPtr@CMem@@QBEPAXXZ` | 返回 `CMem::m_pPtr`（`+0xC`）。 |
| `IksBase` | `0x62003570` | 4 | `?GetSize@CMem@@QBEIXZ` | 返回 `CMem::m_nSize`（`+0x10`）。 |
| `IksBase` | `0x62003580` | 4 | `?GetLastError@CMem@@QBEKXZ` | 返回 `CMem::m_nLastError`（`+4`）。 |
| `IksBase` | `0x620035C0` | 14 | `sub_620035C0` | 与 `0x620031F0` **逐字节相同**：`*a2 = *this[1];` |
| `IksBase` | `0x62004810` | 27 | `sub_62004810` | `result = pool_alloc(0x18)`（24 B 节点）；写 `result+4 = a1`、`result+20 = a2`。 |
| `IksBase` | `0x62004950` | 27 | `sub_62004950` | 调用 1 个内部函数；被 1 处调用 |
| `IksBase` | `0x62004A70` | 23 | `sub_62004A70` | 薄封装；被 2 处调用 |
| `IksBase` | `0x62004A90` | 24 | `sub_62004A90` | 薄封装；被 2 处调用 |
| `IksBase` | `0x62004AB0` | 23 | `sub_62004AB0` | `if (a1) { a1[0] = a2[0]; a1[1] = a2[1]; } return a1;` —— 8 字节二元组赋值。 |
| `IksBase` | `0x62004AD0` | 24 | `sub_62004AD0` | `if (a1) qmemcpy(a1, a2, 0x18);` —— 24 字节整块拷贝（带空指针保护）。 |
| `IksBase` | `0x62004AF0` | 34 | `sub_62004AF0` | 调用 1 个内部函数；被 1 处调用 |
| `IksBase` | `0x62004B20` | 432 | `sub_62004B20` | 调用 7 个内部函数；被 1 处调用 |
| `IksBase` | `0x62004CD0` | 758 | `sub_62004CD0` | **元素 24 字节，但第 4 参是 `const void *a4`（单个元素源，非区间）** —— |
| `IksBase` | `0x62004FD0` | 43 | `sub_62004FD0` | 被 1 处调用 |
| `IksBase` | `0x62005000` | 201 | `sub_62005000` | 被 3 处调用 |
| `IksBase` | `0x620050D0` | 367 | `sub_620050D0` | **二分查找**。`v5 = (a3-a2)/24` 为区间元素数，循环取 `v5/2` 中点做 |
| `IksBase` | `0x62005240` | 112 | `?MakeFileID@AdmIpfRead@@YAKPBD@Z` | AdmIpfRead::MakeFileID |
| `IksBase` | `0x62005440` | 295 | `sub_62005440` | 调用 1 个内部函数；被 1 处调用 |
| `IksBase` | `0x620058F0` | 104 | `sub_620058F0` | 调用 4 个内部函数；被 2 处调用 |
| `IksBase` | `0x62005970` | 78 | `sub_62005970` | 调用 1 个内部函数；被 5 处调用 |
| `IksBase` | `0x620059C0` | 22 | `sub_620059C0` | 薄封装；调用 CloseHandle（事件/同步对象操作）；被 2 处调用 |
| `IksBase` | `0x62005A20` | 45 | `sub_62005A20` | 被 1 处调用 |
| `IksBase` | `0x62005A50` | 39 | `sub_62005A50` | 释放一个条目：清 `a2[1]`/`a2[7]`/`a2[0]`/`a2[9]`（`+4/+0x1C/+0/+0x24`）， |
| `IksBase` | `0x62005BA0` | 227 | `sub_62005BA0` | 调用 5 个内部函数；被 1 处调用 |
| `IksBase` | `0x62005C90` | 459 | `sub_62005C90` | 调用 6 个内部函数；被 1 处调用 |
| `IksBase` | `0x62005E60` | 230 | `sub_62005E60` | 调用 wsprintfA；调用 5 个内部函数；被 2 处调用 |
| `IksBase` | `0x62005F50` | 108 | `sub_62005F50` | 调用 5 个内部函数；被 1 处调用 |
| `IksBase` | `0x62006040` | 35 | `sub_62006040` | 调用 2 个内部函数；被 1 处调用 |
| `IksBase` | `0x620060F0` | 105 | `sub_620060F0` | ★ **归档内文件指针定位**，返回 HRESULT 风格的负错误码。 |
| `IksBase` | `0x62006220` | 84 | `sub_62006220` | `(a2 & 2)` → `'eh vector destructor iterator'(this, 0x10, *(this-4), CIpfRead::~CIpfRead)`， |
| `IksBase` | `0x62006810` | 60 | `?EnumEntry@CIpfRead@@IAEPAUtagFileEntry@AdmIpfRead@@I@Z` | ★ **按索引取文件条目**，越界返回 `0`。 |
| `IksBase` | `0x62006850` | 41 | `?GetNumFileEntry@CIpfRead@@IAEIXZ` | ★ **归档内文件数量**。 |
| `IksBase` | `0x62006AA0` | 193 | `pIOProc` | 调用 7 个内部函数；无内部调用者（入口/回调/导出） |
| `IksBase` | `0x62006F60` | 147 | `sub_62006F60` | ★ **关闭：按「是否有内存缓冲」两条路径释放**。 |
| `IksBase` | `0x62007280` | 166 | `sub_62007280` | ★ **读取整个文件内容到 `CMem`**（`MMIO_EXISTS` 的实际语义其实是「取出内容」）。 |
| `IksBase` | `0x62007330` | 213 | `sub_62007330` | ★ **打开：从归档取出文件内容到内存**。 |
| `IksBase` | `0x62007410` | 169 | `sub_62007410` | ★ **定位**，同样两条路径，`a3` = `SEEK_SET/CUR/END`。 |
| `IksBase` | `0x62007500` | 70 | `sub_62007500` | 从全路径里切出「目录部分 + 文件名」。拷贝到出参后找 `'+'`(0x2B) 并在此截断，返回其后的指针。 |
| `IksBase` | `0x62007820` | 279 | `sub_62007820` | `if (*(this+8) < a2) std::_Xran();` 然后处理引用计数、 |
| `IksBase` | `0x62007960` | 282 | `sub_62007960` | `std::string` 的容量管理。`this[1]` = `_Ptr`，`*(v4-1)` = **引用计数/容量字节**； |
| `IksBase` | `0x62007AE0` | 816 | `sub_62007AE0` | 元素 **12 字节**版本。与 `0x62002E30` 同构，但拷贝用**逐字段赋值** |
| `IksBase` | `0x62007E20` | 14 | `sub_62007E20` | 与 `0x620031F0` **逐字节相同**。 |
| `IksBase` | `0x620088B0` | 14 | `sub_620088B0` | 与 `0x620031F0` **逐字节相同**。 |
| `IksBase` | `0x62008FC0` | 156 | `sub_62008FC0` | `std::string` 的 `assign(const void*, size_t)`。 |
| `IksBase` | `0x62009060` | 264 | `sub_62009060` | **`std::string` 扩容/重分配的实际执行者**。被 `62007820`(erase)/`62007960`(reserve)/ |
| `IksBase` | `0x62009D20` | 27 | `sub_62009D20` | 分配 0x1C 字节 `_Tree` 结点。池分配 → 写 `[1]`=parent、`[5]`=0（红黑标志）→ 头尾自环。 |
| `IksBase` | `0x62009DE0` | 27 | `sub_62009DE0` | 分配 0x18 字节结点（比 `0x62009D20` 少 4 字节），写 `[1]`、`[5]`。 |
| `IksBase` | `0x6200A080` | 58 | `sub_6200A080` | 以 key 在 `_Tree` 中下探，返回命中结点或哨兵。 |
| `IksBase` | `0x6200A0C0` | 17 | `sub_6200A0C0` | 返回 `_Tree` 最左结点（`begin()` 的实现核心）。 |
| `IksBase` | `0x6200A0E0` | 29 | `sub_6200A0E0` | 返回 `_Tree` 最右结点。 |
| `IksBase` | `0x6200A100` | 23 | `sub_6200A100` | `_Tree` 迭代器合法性判定（`S20` + `_Lockit`）。 |
| `IksBase` | `0x6200A680` | 18 | `?Flush@CLog@@SAXXZ` | 刷日志缓冲。句柄有效则 `FlushFileBuffers`。 |
| `IksBase` | `0x6200A7B0` | 10 | `sub_6200A7B0` | CRT 静态初始化桩：调 `sub_6200A7C0` 初始化，再 `atexit(sub_6200A7E0)` 注册析构。 |
| `IksBase` | `0x6200A800` | 62 | `??0CMem@@QAE@XZ` | 默认构造。清 `+4`/`+8`/`+0xC`/`+0x10`，装 vftable，`CMem::ms_cs` 下 `++ms_ref`。 |
| `IksBase` | `0x6200A860` | 84 | `sub_6200A860` | 同 `0x62006220` 结构，元素大小 **0x14 = 20 B**，析构函数 `CMem::~CMem`。 |
| `IksBase` | `0x6200A8C0` | 180 | `??0CMem@@QAE@ABV0@@Z` | **浅拷贝 + 记账表引用计数自增**。拷贝指针/大小，然后在 `CMem::ms_cs` 下把记账 map 中该指针对应的**计数值 `++`**。 |
| `IksBase` | `0x6200A980` | 173 | `??4CMem@@QAEAAV0@ABV0@@Z` | 赋值。自赋值保护 → **先 `Free` 自己的旧块** → 拷指针/大小 → 记账表引用计数 `++`。 |
| `IksBase` | `0x6200AA30` | 105 | `??1CMem@@UAE@XZ` | 析构。重装 vftable → `CMem::ms_cs` 下 `Free()` → `--ms_ref`。 |
| `IksBase` | `0x6200AAA0` | 249 | `?Alloc@CMem@@QAEPAXI@Z` | **`CMem` 的核心分配**。加 `CMem::ms_cs` → 调自研池 `sub_6200DBE0` 取块 → 记录指针与大小 → 维护 `CMem` 内的 `std::map<void*,long>` 记账表（经 `sub_6200B090`/`sub_6200B630` 系列）。 |
| `IksBase` | `0x6200ABA0` | 228 | `?Free@CMem@@QAEXXZ` | 释放。加锁 → 从记账 map 查出该指针 → 池释放 `sub_6200DC70` → 从 map 摘除 → 清 `CMem` 的 `+0xC`/`+0x10`。 |
| `IksBase` | `0x6200B630` | 27 | `sub_6200B630` | 为 `CMem::ms_pMan`（`std::map<void*,long>`）分配 0x18 字节结点，写 key(`a1`) 与 value(`a2`)。用 `dword_62030660` 哨兵。 |
| `IksBase` | `0x6200B700` | 23 | `sub_6200B700` | 释放 `ms_pMan` 的结点（`if (a1) ...`）。 |
| `IksBase` | `0x6200BBB0` | 29 | `StartAddress` | **`CMMTimer` 工作线程的线程体**。先 `sub_6200BBD0`（启动多媒体定时器），成功则进 `sub_6200BCC0`（等待+派发主循环），返回 0。 |
| `IksBase` | `0x6200BCC0` | 68 | `sub_6200BCC0` | 等待计时器线程结束。`WaitForMultipleObjects` 返回 0/1 分流： |
| `IksBase` | `0x6200C730` | 14 | `sub_6200C730` | `*a2 = *this[1]` —— 把 `this[1]` 指向的值拷到 `a2`。 |
| `IksBase` | `0x6200D1D0` | 11 | `??_FCTimeCounter@@QAEXXZ` | ★ **VC6 的 default-constructor-closure**（`??_FC` 修饰符）。 |
| `IksBase` | `0x6200D2A0` | 27 | `sub_6200D2A0` | 分配 **0x14 = 20 字节**对象，写 `+4`/`+0x10` 两个字段。 |
| `IksBase` | `0x6200D320` | 17 | `sub_6200D320` | `if (a1) *a1 = *a2; return a1;` —— 判空后单 dword 拷贝。 |
| `IksBase` | `0x6200D350` | 60 | `sub_6200D350` | `QueryPerformanceFrequency` 取频率存入全局 `qword_62030670`；失败则置 0。 |
| `IksBase` | `0x6200D390` | 29 | `sub_6200D390` | 被 1 处调用 |
| `IksBase` | `0x6200D5B0` | 29 | `sub_6200D5B0` | **`CMMTimer` 的默认构造。** 清空六个 double 字段再写 vtable： |
| `IksBase` | `0x6200D5D0` | 55 | `sub_6200D5D0` | 取 `timeGetTime()` 毫秒值 → `*1000 的倒数`（`0.001`）转**秒**， |
| `IksBase` | `0x6200D610` | 71 | `sub_6200D610` | 见批次小结的计时器三函数对照表。取「起始秒到现在的总跨度」。 |
| `IksBase` | `0x6200D660` | 45 | `sub_6200D660` | `result = timeGetTime(); v3 = result * 0.001; this[1] = v3; this[3] = v3;` |
| `IksBase` | `0x6200D690` | 69 | `sub_6200D690` | 判定计时器是否在运行（读 `+0x18` 或 `+0x50` 的标志）。 |
| `IksBase` | `0x6200D6E0` | 82 | `sub_6200D6E0` | **取上次调用到现在的秒数**。 |
| `IksBase` | `0x6200D740` | 35 | `sub_6200D740` | `return (double)timeGetTime() * 0.001;` —— **取当前时间并转成秒**， |
| `IksBase` | `0x6200D8C0` | 61 | `?Logging@@YAXPBD@Z` | **全局日志入口**。首次调用时用静态存储 `byte_62030680` 就地构造 `CLog` 并 `atexit` 注册析构；随后转 `CLog::Logging`。 |
| `IksBase` | `0x6200D910` | 18 | `?FlushDebugStr@@YAXXZ` | 刷日志句柄。等价 `CLog::Flush`。 |
| `IksBase` | `0x6200D930` | 10 | `sub_6200D930` | 极小 CRT 初始化桩，地址挂在 `.data:6202B014`。 |
| `IksBase` | `0x6200DBE0` | 138 | `sub_6200DBE0` | 自研 size-class 池分配入口。按请求尺寸分派到 6 个专属池，任一池失败或尺寸 >0x4000 则回退 CRT `malloc`。 |
| `IksBase` | `0x6200DC70` | 110 | `sub_6200DC70` | 池释放分派。依次用 5 个「是否属于该池」的判定函数试探，命中则释放；都不命中则视作 CRT `malloc` 块，转 `sub_62017455`（`free` 封装）。 |
| `IksBase` | `0x6200DCE0` | 26 | `_DllMain@12` | `if (fdwReason == 1) OutputDebugStringA("IksBase.dll - (c) 2002 Ikusabune. All rights reserved."); return 1;` |
| `IksBase` | `0x620156E0` | 613 | `?ZCompFn2Fn@@YAHPBD0H@Z` | 文件→文件压缩。算源文件长度与 CRC32（逐字节喂 `sub_6200E280`），写 `"Z0"` 头 + 大端大小 + 大端 CRC，再用 raw deflate 流式压缩（4 KB 缓冲）。 |
| `IksBase` | `0x62015950` | 662 | `?ZUncompFn2Fn@@YAHPBD0@Z` | 文件→文件解压。读头校验 `"Z0"`，读大端大小与 CRC，inflate 到 4 KB 缓冲流式写出，最后校验解压结果 CRC。 |
| `IksBase` | `0x62015BF0` | 685 | `?ZUncompressFn2Mem@@YAHPADPAPAEPAH@Z` | 文件→内存解压。读头 → **`malloc(Size)`** 一次性分配 → inflate 到该缓冲 → 返回缓冲与大小。 |
| `IksBase` | `0x62015EA0` | 346 | `?ZUncompressMem2CMem@@YAHQAEHAAVCMem@@@Z` | 内存→`CMem` 解压。校验魔数 → 读大小/CRC → `CMem::Alloc` → inflate → **重算解压后 CRC 并比对**，不匹配则 `CMem::Free` 并返回 `-6`。 |
| `IksBase` | `0x62016000` | 367 | `?ZUncompressMem2Mem@@YAHQAEHPAPAEPAH@Z` | 内存→内存解压。校验魔数 → 读大小/CRC → **`malloc`** → inflate → 校验 CRC。 |
| `IksBase` | `0x620162F9` | 100 | `sub_620162F9` | `exception::exception(this, {"", ...})` 基类构造； |
| `IksBase` | `0x6201635D` | 13 | `sub_6201635D` | `result = this[4]; if (!result) return &dword_62026280; return result;` |
| `IksBase` | `0x6201636A` | 29 | `sub_6201636A` | `sub_620163E0(this); _CxxThrowException(pExceptionObject, &_TI2_AVlogic_error_std__);` |
| `IksBase` | `0x620163C4` | 28 | `sub_620163C4` | `unknown_libname_3(this); if (a2 & 1) pool_free(this); return this;` |
| `IksBase` | `0x620163E0` | 93 | `sub_620163E0` | `exception::exception(this, a2)` 拷贝基类；`+12` 拷字节； |
| `IksBase` | `0x6201647A` | 29 | `sub_6201647A` | `sub_620164B3(this); _CxxThrowException(..., &_TI3_AVlength_error_std__);` |
| `IksBase` | `0x62016497` | 28 | `sub_62016497` | `unknown_libname_4(this); if (a2 & 1) pool_free(this);` |
| `IksBase` | `0x620164B3` | 24 | `sub_620164B3` | `sub_620163E0(this, a2); *(this) = &std::length_error::`vftable'; return this;` |
| `IksBase` | `0x62016562` | 29 | `sub_62016562` | `sub_6201659B(this); _CxxThrowException(..., &_TI3_AVout_of_range_std__);` |
| `IksBase` | `0x6201657F` | 28 | `sub_6201657F` | `unknown_libname_5(this); if (a2 & 1) pool_free(this);` |
| `IksBase` | `0x6201659B` | 24 | `sub_6201659B` | `sub_620163E0(this, a2); *(this) = &std::out_of_range::`vftable'; return this;` |
| `IksBase` | `0x620176C7` | 16 | `sub_620176C7` | `result = dword_62030784; dword_62030784 = a1; return result;` —— |
| `IksBase` | `0x6201886F` | 28 | `sub_6201886F` | `sub_62018931(this); if (a2 & 1) pool_free(this); return this;` |
| `IksBase` | `0x62018931` | 22 | `sub_62018931` | `if (*(this+8) != 0) pool_free(*(this+4)); *(this) = &exception::\`vftable';` |
| `IksBase` | `0x620189F3` | 11 | `sub_620189F3` | `*this = &type_info::`vftable'; return this;` |
| `IksBase` | `0x6201A537` | 45 | `sub_6201A537` | `GetModuleHandleA(0)` 取自身句柄；校验 `*(WORD*)h == 23117`（**`0x5A4D` = `'MZ'`**）； |
| `IksBase` | `0x6201B7EC` | 324 | `sub_6201B7EC` | **zlib 的 `window`/`state` 分配**。 |
| `IksBase` | `0x6201BA48` | 87 | `sub_6201BA48` | 在块链表里找到包含地址 `a1` 的块，再判断对齐与偏移量： |
| `IksBase` | `0x6201BA9F` | 69 | `sub_6201BA9F` | 把 `*a3`（块占用字节数）累加回块头 `*v3 += ...`，`*a3 = 0`， |
| `IksBase` | `0x6201BCEC` | 292 | `sub_6201BCEC` | 在块表里找 `a3` 长度的连续空闲块。`a1` = 状态块指针， |
| `IksBase` | `0x6201BE10` | 169 | `sub_6201BE10` | **把 `a3` 处块与前一空闲块合并**。 |
| `IksSnd` | `0x6204AAAE` | 324 | `sub_6204AAAE` | 虚拟内存（类型 2）堆的 region 初始���：`HeapAlloc(0x2020)` 取 region 描述符 + `VirtualAlloc(0x400000, MEM_RESERVE)` + `VirtualAlloc(0x10000, MEM_COMMIT)`；初始化 1024 项 `{size=240, 241}` 目录，前 16 项 size 记 -1，并挂入全局环形链 `off_620584C8`/`lpMem`。 |


## ui_window

**UI 窗口** — 窗口创建 / 显示隐藏 / 布局 / 按钮 / 控件命中

总 124 个函数（business 113，待命名 113，仍黑盒 0）

> 另有 11 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00401000` | 179 | `sub_401000` | `*this=&off_4D35C4`；`this[1]=a2`；构造 `CDS(this+2)`、`CIdxRead(this+4)` |
| `GA_chs_window` | `0x004010E0` | 95 | `sub_4010E0` | 非删除析构：写回 vtable `0x4D35C4`，调 `sub_401AB0`（资源全清），再析构内嵌 `CIdxRead` 与 `CDS`。 |
| `GA_chs_window` | `0x00401140` | 754 | `sub_401140` | 从主索引读 `SYS_SND` 键 → 拼 `Game+12 + 路径` → `CIdxRead::Open` → 读 `GA_SYSSOUND` 段取 `PATH`+idx0 → `CDS::OpenWave` 开音；再按 `a2[7]` 分配按钮数组（`+0x54/+0x58`）、按 `a2[1]` 分配 5 组并行数组（`+0x3C/+0x44/+0x48/+0x4C/+0x50`）。 |
| `GA_chs_window` | `0x00401440` | 1641 | `sub_401440` | 与 `0x401140` 同源但走外部文件（参数 `a3`=文件、`a4`=段名）。读 `BASE_MAX` 定图形数量逐个 `CGMan::OpenGObj`；再读 `BTN_MAX`，用 `%03d` 按 `+0/+100/+200/+300/+400` 五档偏移取按键图，缺图仅记录错误码不中断。 |
| `GA_chs_window` | `0x00401AB0` | 427 | `sub_401AB0` | 全量释放：删 timer 事件 `+0x64`，析构 `CMMTimer`，逐个 `CGMan::CloseGObj` 关 `+0x58`/`+0x44`/`+0x48`/`+0x4C`/`+0x50` 五族 GObj，`CDS::StopWave`+`CloseWave`，最后 12 个字段清零复位（含 `+0x34=0`、`+0x38=-1`）。 |
| `GA_chs_window` | `0x00401C60` | 27 | `sub_401C60` | 置 `+0x38=-1`、`+0x34=3`，转发 `sub_4020D0(this, a2)`。 |
| `GA_chs_window` | `0x00401C80` | 43 | `sub_401C80` | 若已处 `+0x34==1` 直返 0（幂等）；否则清 index、`sub_4020D0(this,0)`、置 `+0x34=1` 返回 1。 |
| `GA_chs_window` | `0x00401CB0` | 23 | `sub_401CB0` | 仅当 `+0x34==1` 时迁到 2 并返 1，否则返 0。 |
| `GA_chs_window` | `0x00401CD0` | 199 | `sub_401CD0` | 光标状态机推进（switch `+0x34`：2→3 提交；3/4 → 调 `sub_401F00` 取命中项，命中变动则 `sub_402DB0` 播提示音；5→6）。用跳转表 `[eax*4+0x401D98]`。经 `(*this+4)`（即 vtable 槽1=`0x401E50`）做索引合法性判定，再用 `+0x40` 表的 `&4`/`&0x80` 位判是否禁用项。 |
| `GA_chs_window` | `0x00401DB0` | 49 | `sub_401DB0` | 若索引合法（vtable[1]）则 `CGMan::GetRect(this[11], this[18][a2], out)` —— 取第 a2 个按钮图的屏幕矩形。 |
| `GA_chs_window` | `0x00401DF0` | 93 | `sub_401DF0` | 按 `+0x34` 状态与 `+0x40` 位掩码（`&4` 跳过、`&0x40` 在 state 4 时算确认）决定返回 index 或 -1；state 6 直接返回 index。 |
| `GA_chs_window` | `0x00401E50` | 16 | `sub_401E50` | 极短，未提取到完整汇编。 |
| `GA_chs_window` | `0x00401E60` | 158 | `sub_401E60` | 点选命中：先按序遍历 `+0x3C` 数组的可用项（`&1`）逐个 `sub_402070(this,i,pt)` 判矩形命中；全落空则用 `CGMan::PtCanClick` 拿到 GObj 指针，再到 `+0x44`/`+0x48` 两张并行表里反查下标。**这是「鼠标点对话框选项」的核心。** |
| `GA_chs_window` | `0x004050A0` | 1283 | `sub_4050A0` | IslDraw 初始化。`SetMapMode(DC,1)` 后按设备位数选 `TEX32`/`TEX16` 段；读 `FONT` 键 → `CGMan::SetFontTable`；读 `CURSOR` → `CD3DFrame::LoadCursorA`；读 `BLANK` → `CGMan::OpenGObj` 存全局 `dword_4EBCF4`（**全局光标/空白对象**）；读 `PARAM` 段 `NUM_HEROINES`（缺省 5）→ 用 `sub_406770`/`sub_4070F0`/`sub_406E00` 增删 vector 元素把行列数对齐；最后读 `BASE` 段的 `ENTRY` 经 `sub_41B240` 换算后调 `sub_405C70(this, this+796)`。 |
| `GA_chs_window` | `0x0040ED80` | 3421 | `sub_40ED80` | ADV 主窗口资源装载。①`GetDC`+`MulDiv(15,96,72)` 算字号建 `CreateFontA` 并 `CGMan::SetFont`（`+0x1248`）；②读 `BASE` 段 `ADV_SND` 得子索引名，`BGM` 键定子文件；③`sub_412570`/`sub_412600` 复制配置块；④按 `+0x1246` 记录的音轨号取 `%03d` 名开 ADV_BGM；⑤建 5 元素 `CIdxRead` 数组（`eh vector constructor iterator`，元素 0x1C=28 B，`+0x113C`）；⑥依次 `Open` `MAP`/`FACE`/`BG`/`ADV`/`ADV_SYS` 五个子索引；⑦读 `PATH`→`+20`，拼 `PLACE`/`TALK_WIN`/`FACE_WIN` 开 GObj 存 `+0x1254`/`+0x125C`/`+0x1260`；⑧建 3 个文本对象（y=384/408/432，x=144）+ 1 个 y=349/x=172 的；⑨`TIME_WIN`/`SEMICOLON`/`PLACE_WIN` 各开 GObj；⑩`sub_411AC0`+`sub_410BE0(0)`。 |
| `GA_chs_window` | `0x00414AF0` | 1877 | `sub_414AF0` | 本批唯一的大函数，未在本次预算内完整走完。挂在本类族（`0x42B6xx` 的调用者链附近）。 |
| `GA_chs_window` | `0x00422080` | 367 | `sub_422080` | 把整个 ADV 场景状态打包进外部缓冲 `a2`：`+0x2E38`、`+0x0B28` 两个头字段；循环拷贝 `+0x0B2C` 起、步长 35 的字符串数组；`+0x2E3C` 起 10 dword；`+0x2E64` 起 17 个 516 B 文本行；`+0x0BDB`、`+0x0BEC`；`+0x0B1C/0x0B20/0x0B24`；`+0x30B0` 起 10 dword。**这是存读档的序列化布局，偏移全部实测。** |
| `GA_chs_window` | `0x004221F0` | 59 | `sub_4221F0` | 清 0..4 五个选项（`sub_41DB20(this,i,0)`），再置 `a2` 那一个为 1；然后把 `+0xB2C` 起 172 B 清零、`+0xBD8` 3 字节清零。 |
| `GA_chs_window` | `0x00422230` | 30 | `sub_422230` | `*(this+0x3A8)` 非空且 `CDS::IsPlaying(CDS(this+8), it)` → 语音是否在播。 |
| `GA_chs_window` | `0x00422250` | 646 | `sub_422250` | ADV 场景构造：`+4`=Game、`+8`=Game 的 CDS、`CDS::CDS(this+16)`、写 vtable `off_4D4594`、清零约 40 处字段与 6 段 memset（`0xC990`、`0x1C`、`0x48`×2、`0xC9AC`）。 |
| `GA_chs_window` | `0x00422500` | 81 | `sub_422500` | 写回 vtable、`sub_423180()` 释放、`CDS::~CDS(this+4)`。 |
| `GA_chs_window` | `0x00422560` | 404 | `sub_422560` | 存 `a2`(=Game)/`a3`/`a4` 到 `+0x20/+0x1C/+0x18`；销毁旧 `+0x24` 的 CGMan 重建（vtable `off_4D36C4`）并用 `CGMan::Init(hwnd, d3ddev, 0x1000)`；重建 `+0x28` CMMTimer；`sub_422700` 装资源；`qmemcpy(this+0x26AC, *(Game+776)+748, 0xC9AC)` **整块读入存档配置**；置 `+0x130=1`、`+0x25CC=1`、`+0x3A4C=1`、`+0x13D=1`、`*(a2+8)=3`。 |
| `GA_chs_window` | `0x00422700` | 2681 | `sub_422700` | 与 `0x40ED80` 同构的 ADV 场景资源装载（另一套窗口）。建两个字体（15pt=`MulDiv(15,96,72)` 与 30pt=`MulDiv(30,96,72)`，`+0x25D0`/`+0x25D4`）；建 4 元素 CIdxRead 表（`+0x138`）；开 `ADV`/`FACE`/`BG`/`RAT` 四子索引并 `OpenSection(ADV_RAT)`；`PATH`→`+44`；`TALK_WIN`/`FACE_WIN`/`TELOP_WIN`/`BS_WIN`/`PLACE_WIN` 各开 GObj；建 3 个文本对象（y 384..456）+ 1 个（172,349）+ 17 个（x=96，y 100..508）+ 12 个（x=92，y 36..444）；`sub_425470`、`sub_426080`；最后开 `ADV_SND` 的 `ADV_SE` 段取 idx5 与 idx7 两条 wave 存 `+0x25E8`/`+0x25EC`。 |
| `GA_chs_window` | `0x00423180` | 965 | `sub_423180` | 释放：删 5 个 timer 事件（`+0xF04C/+0x25E0/+0x3A58/+0xF270/+0xF068`）并析构 CMMTimer；关 `+0x138` 的 0x70 字节 CIdxRead 数组再 `(**v7)(v7,3)` 释放；清 40+ 字段；停并关 `+0x25E8`/`+0x25EC` 两条 wave；memset `0xC9AC` 存档块；释放 `+0x14C/+0x150/+0x154/+0x158` 四个子对象 `(**p)(p,1)`；释放 `+0x24` CGMan。 |
| `GA_chs_window` | `0x00423550` | 527 | `sub_423550` | **ADV 场景主 Update**。`switch(*(this+0x130))` 分派：1→`sub_427660`、2→`sub_424070`、5→`sub_424970`、6→`sub_428830`、7→`sub_428DB0`、8→`sub_401CD0(*(this+0x148))`、9→`sub_428F70`、0xA→`sub_428FF0`、0xB→`sub_429070`、0xC→`sub_429E90`、0xD→`sub_429200`、0xF→**（`+0x134` 子状态 1/2/4/5 → 填 `*(Game+796)` 的 `{5|2|8|6|1,1,1,voice}` 四元组，`*(this+0x20)+8=4`，`+0x134++`，800ms timer）**、0x10→`sub_425E60`。收尾统一 `CGMan::UpdateObjects(CGMan, a2*1000.0)`。失败时 `wsprintf("Isl_Draw::OnUpdateFrame() - %d")`。 |
| `GA_chs_window` | `0x004237C0` | 9 | `sub_4237C0` | `CGMan::Render(this[9])` 一行转发。 |
| `GA_chs_window` | `0x004237D0` | 26 | `sub_4237D0` | `this[9]` 非空则 `CGMan::ValidateDevice(dev)`，否则 0。 |
| `GA_chs_window` | `0x00423800` | 69 | `sub_423800` | 若 `this[10]` 非零：`sub_4294E0` → `sub_426650` → `sub_429880` → `sub_429B20`，`this[82]` 时 `sub_402570(a2)`，最后 `sub_425F10`。 |
| `GA_chs_window` | `0x00423850` | 241 | `sub_423850` | **窗口消息处理（本批最关键的对外接口）**。`a2==18241(0x4741='GA')` → 若 `+12` 置位则清并 `sub_403490`+`sub_4034B0`（停播放）；`a2==18501(0x4845)` → `sub_42A250(a3)` 未消费则按 `+0x130` 分派（2→`sub_424420`、3/4→`sub_423FD0`、7→`sub_428ED0`、8→`sub_426C90`、0xF→`+0x134=1`）；`a2==18504(0x4848)` → `sub_424F40(this,a3)`。 |
| `GA_chs_window` | `0x00423970` | 69 | `sub_423970` | `switch(+0x130)`：5/6/8 且 `a4>=0` → `sub_425BA0`；0x10 → `a4<0` ? `sub_425A70` : `sub_425970`；其它忽略。 |
| `GA_chs_window` | `0x00423D10` | 230 | `sub_423D10` | 状态 5/6/8/0x10 下处理 `a2==33`（滚轮/确认）与 `a2==34`：写 `+0x3A44=33|34`，调 `sub_425BA0`/`sub_425970`/`sub_425A70`，删旧 `+0x3A58` timer 事件再 `SetTimerEvent(0x320=800ms, once)` 并记句柄到 `+0x3A5C`。**800 ms 是选项确认的防抖/自动前进节拍。** |
| `GA_chs_window` | `0x00423E30` | 78 | `sub_423E30` | 状态 0x10 → `sub_425DA0`；5..8 → 若 `+0x3A48` 置位且 `*(*(Game+776)+744)` 非零走 `sub_426540(0)`，否则 `sub_42B010(this, v6)`。 |
| `GA_chs_window` | `0x00423E80` | 75 | `sub_423E80` | 状态 5/6/8 且 `+0x3A48` 置位 → `sub_4023F0(*(this+0x148))`；状态 0x10 → 无条件同调用。 |
| `GA_chs_window` | `0x00423FD0` | 28 | `sub_423FD0` | `this[76]=1`、`*(this[7]+16)=1`、`this[87]=0`，返回 1。 |
| `GA_chs_window` | `0x00423FF0` | 23 | `sub_423FF0` | `this[76]=a2`、`*(this[7]+16)=0`。 |
| `GA_chs_window` | `0x00424010` | 94 | `sub_424010` | `sub_423FF0(2)`；若 `this[15390]` 且 `this[133]` 在 1..2 → `this[77]=2` 并用 600 ms timer `sub_429C40(0,t,v2==2)`；否则 `this[77]=1`。 |
| `GA_chs_window` | `0x00424070` | 930 | `sub_424070` | 状态码 1 或 3 时执行：开 `BG` 段并按 `%03d`(=`+0x218`) 拼路径 `CGMan::OpenGObj` 得背景；`+0x21C/+0x220` 为坐标，`CGMan::Move` 定位；`PLACE_NO_CHANGE` 键存在则 `CGMan::CopyGObj(*(this+0xF058))` 复制旧 PLACE 对象，否则走 `PLACE` 段另开；`sub_425370(0)` 清文本；`+0xF04C`/`+0xF058` 换新；`sub_4266F0`；按 `+0x214` 子状态 1/2 → 600 ms timer + `sub_429C40(1,...)`，3 → 置 `+0x25CD=1`，其它 → `sub_423FD0`。 |
| `GA_chs_window` | `0x00424420` | 106 | `sub_424420` | `+0x134==2` 时若 `a2==*(this+0xF0C4)` 则迁 3；`+0x134==4` 且命中 → `CGMan::CloseGObj(*(this+0xF0C4))`、清零、`sub_423FD0`、`+0x134=0`。 |
| `GA_chs_window` | `0x00424490` | 148 | `sub_424490` | **文本行有效性判定**：`strlen(a1)!=0 && strcmp(a1,"  ")!=0 && strcmp(a1,"\c(0)  ")!=0`。三条常量全部实测定位。 |
| `GA_chs_window` | `0x00424530` | 1086 | `sub_424530` | **ADV 文本分页入口**。读配置块 `*(Game+776)`（0x38 B）判 `[0]`：1→1500 ms、2→4000 ms、其它→0（打字机速度）。`+0x2598` 置位时按 **3 行**布局，否则按 **17 行**布局；逐行用 `sub_424490` 判空并 `CGMan::ResetText`；随后按 `+0x14C`/`+0x150` 选 **男/女声** 计时器对象（vtable 六参 `(2)/(3)/(1)` 探测），`sub_401CB0`/`sub_401C80` 走焦点状态机，`+0x25CD` 决定 `0x80000000`(隐藏) 或实际位；末尾 `+0x134=1`、`sub_423FF0(5)`，速度 0 时直接 `+0x134=2` + `sub_424F40(0)`。 |
| `GA_chs_window` | `0x00424F40` | 1072 | `sub_424F40` | **打字机逐字推进 + 写回存档**。`+0x134==2`：`a2` 命中当前行则 `+0x25C8++` 迁 1；`a2==0` 则 `sub_4266C0` 后按男/女声逐行 `ResetText` 推进 `+0x25C8` 到 `+0x25D0`。`+0x134==3`：把已显示行以 `\c(0)%s` 写入 **100 槽 × 516 B** 历史环形缓冲（`+0x26AC`），满了绕回并置 `+0x26AC` 首字节；用 `129 * idx` 定位、每槽 `0x200` 清空；最后 `qmemcpy(*(Game+776)+748, this+0x26AC, 0xC9AC)` —— **回写存档配置块**。 |
| `GA_chs_window` | `0x00425370` | 254 | `sub_425370` | 置 `+0x25CD=a2`；`+0x2598` 置位时清 3 行 + 副标题，否则清 17 行，全部 `CGMan::ResetText(...,"\c(0)",0)`；焦点对象 `+0x148` 的 `vtable[1]` 探测后写 `0x80000000`；同步 `+0x25C4` 并 `sub_427480(this,1)`。 |
| `GA_chs_window` | `0x00425470` | 1265 | `sub_425470` | 装载 **RAT 立绘组**：2 组 × 4 槽，每组各分配 5 条并行数组（4 dword 表 + 辅助表）；用 `CIdxRead::GetStrFromIdx(idx..idx+3)` 取 48+、52+、56/57/58/59 号字符串，拼路径 `CGMan::OpenGObj`；末了新建两个 `sub_401000` 对象（各 0x88 B）存 `+0x14C`/`+0x150`，各自 `sub_401140` 初始化。**这解释了 `0x401140` 的两条调用者。** |
| `GA_chs_window` | `0x00425970` | 224 | `sub_425970` | 仅当 `+0x130==16` 时生效：`+0x214` 递减，`<0` 时按 `+0xF09C(9900)` 回绕到 `99` 或 `0`； |
| `GA_chs_window` | `0x00425A70` | 290 | `sub_425A70` | `0x425970` 的镜像：`+0x214` 递增并对 `100` 取模，撞边界时还原且置标志； |
| `GA_chs_window` | `0x00425BA0` | 499 | `sub_425BA0` | 前置条件四连：`+0x130 ∈{5,6}` ∧ (`+0xF09C` ∨ `+0x21C` ∨ `strlen(this+9916)≠0`) ∧ `+0xF148` ∧ `+0xF14C`。 |
| `GA_chs_window` | `0x00425DA0` | 189 | `sub_425DA0` | `sub_401C80(this+328)` 之后，按 `+0xF09C(61532)`（5/6）从 `this+332/336/344` 三选一写回 `this+328`； |
| `GA_chs_window` | `0x00425E60` | 163 | `sub_425E60` | 每帧入口：`sub_401CD0(this+328)` 取解释器后，按 `v2[13]`（= `+0x34` 命令状态）分派： |
| `GA_chs_window` | `0x00425FA0` | 219 | `sub_425FA0` | 从 `+0x214` 出发沿 `+100` 取模向后扫，遇 `+0x21C` 停止，得到"当前页起始偏移"`v2`； |
| `GA_chs_window` | `0x00426080` | 1052 | `sub_426080` | 头像界面资源装配：`sub_403140(0xC)` 建 **5 组各 3 项**的小数组（`v12..v16`，共 15 个 handle）， |
| `GA_chs_window` | `0x004264A0` | 90 | `sub_4264A0` | `idx<100` 时按 `idx/8`、`1<<(idx%8)` 对 `this+61512` 的位图置位/清位。 |
| `GA_chs_window` | `0x00426500` | 62 | `sub_426500` | `0x4264A0` 的读取版，`idx>=100` 返回 0。 |
| `GA_chs_window` | `0x00426540` | 262 | `sub_426540` | 比较全局帧单例的 `+0x2E8`（当前画面模式）与入参 `a2`，不同则处理： |
| `GA_chs_window` | `0x004266C0` | 45 | `sub_4266C0` | 若 `this+9696` 有效则 `CMMTimer::DeleteTimerEvent(*(this+40), ...)`，并把 `+9696`/`+9700` 清零。 |
| `GA_chs_window` | `0x004266F0` | 1430 | `sub_4266F0` | 按传入的 `a2`（handle 数组）与 `a3`（是否动画）重建 3×2 共 6 个格子： |
| `GA_chs_window` | `0x00426C90` | 418 | `sub_426C90` | 在 `+0xF10C` 的 **3×2** 槽里按 `handle==a2` 找项：先在 `+61596` 这一面找， |
| `GA_chs_window` | `0x00426E40` | 437 | `sub_426E40` | 以 `+0xF10C(9712)` 为缓存键，编号变化时：`OpenSection(this+312+28, "MINIFACE")`， |
| `GA_chs_window` | `0x00427000` | 1152 | `sub_427000` | 统一处理 `a2`（模式 1..8）与 `a3/a4/a5/a6`（动画参数）： |
| `GA_chs_window` | `0x00427480` | 465 | `sub_427480` | **被 11 处调用**的总开关：按 `a2`（0/1）对 `+0xF0E4(61564)` 与 `+61568` 标志、 |
| `GA_chs_window` | `0x00427B50` | 20 | `sub_427B50` | `*(this+9678) = (*(this+532) != 0)`，返回 0。 |
| `GA_chs_window` | `0x004289B0` | 449 | `sub_4289B0` | 取解释器 `sub_401DF0(this+328)` 的当前命令号 → `sub_4221F0(this+24, v2)` 通知； |
| `GA_chs_window` | `0x00428B80` | 545 | `sub_428B80` | `wsprintfA("%03d", *(this+532))` 取编号，`CIdxRead::GetStrFromKey(this+312, key, buf, 0x104)`； |
| `GA_chs_window` | `0x00428DB0` | 283 | `sub_428DB0` | `+0x134==2` 时若 `+316` 真则 `sub_4290F0(this)`；`==3` 时把 `+0x134` 置 4， |
| `GA_chs_window` | `0x00428ED0` | 150 | `sub_428ED0` | 按 `+0x130` 推进：`==1` 且 `a2==+0xF094` 值 → 置 2；`==2` 同理 → 置 3； |
| `GA_chs_window` | `0x00428F70` | 123 | `sub_428F70` | 三态推进（0 → 调 `sub_425370(this,0)` + `sub_423FF0(this,9)`，写 |
| `GA_chs_window` | `0x00428FF0` | 116 | `sub_428FF0` | `0x428F70` 的变体：`sub_423FF0(this,10)`，`+796` 块为 `{10,2,1,0}`，`this[77]` 做三态。 |
| `GA_chs_window` | `0x00429070` | 123 | `sub_429070` | 与 `0x428F70` 同构，命令号 `11`、`+796` 块 `{7,2,1,*(WORD*)(this+532)}`。 |
| `GA_chs_window` | `0x004290F0` | 267 | `sub_4290F0` | 见上完整反汇编。六个阶段： |
| `GA_chs_window` | `0x00429450` | 132 | `sub_429450` | `+0x214/0x218` 各夹到下限 2 存进 `+0xF134/0xF138`；`+0x21C*100` 夹到下限 50 存 `+0xF144`； |
| `GA_chs_window` | `0x004295D0` | 141 | `sub_4295D0` | 若 `+61740` 定时器存在则删除并清 `+61740/61744/61764`； |
| `GA_chs_window` | `0x00429660` | 514 | `sub_429660` | 按 `+0x214` 选 8 种 ARGB 之一（`1→0xFFFFFFFF`, `2→0xFFFF0000`, `3→0xFF0000FF`, |
| `GA_chs_window` | `0x00429930` | 22 | `sub_429930` | `this[15443] = this[133]`（`+0xF14C = +0x214`）后 `sub_427480(this,1)`。 |
| `GA_chs_window` | `0x00429950` | 426 | `sub_429950` | 按 `+0x218(536)` 位移量分 4 个方向更新 `+61552/61556`（`0` 左、`1` 右、`2` 上、`3` 下， |
| `GA_chs_window` | `0x00429C40` | 549 | `sub_429C40` | `0x429660` 的参数化版本：`a3` 缺省 1 层级，`a4` 选 8 色之一写 `+61776`； |
| `GA_chs_window` | `0x00429E90` | 134 | `sub_429E90` | 与 `0x428F70` 同构但 `+796` 块为 `{9,2,1, *(WORD*)(this+532) | 0x10000}` —— |
| `GA_chs_window` | `0x00429F20` | 541 | `sub_429F20` | `+0x214<0x10` 才处理；`+0x21C` 非 0 时 `sub_423FF0(this,18)`、`+0xF264=1`、`+0xF168[idx].?=1`； |
| `GA_chs_window` | `0x0042A140` | 152 | `sub_42A140` | `+0x214<0x10` 时：若 `+0x218` 非 0 → `sub_423FF0(this,18)`、`+0xF264=1`、 |
| `GA_chs_window` | `0x0042A1E0` | 104 | `sub_42A1E0` | `+0xF16C` 置 `(+0x218 ? 3 : 1)`；按 `( +0x218 != +0xF168[idx].状态 )` 算出 0 或 3， |
| `GA_chs_window` | `0x0042A250` | 244 | `sub_42A250` | 在 `+0xF168` 的 **16 项**里线性找 `handle==a2`（找不到返回 0）， |
| `GA_chs_window` | `0x0042A360` | 92 | `sub_42A360` | `a2<0x10` 时返回 `(+0xF168[a2] != 0 && +0xF170[a2] != 3)`； |
| `GA_chs_window` | `0x0042A3C0` | 680 | `sub_42A3C0` | 关定时器 `+61740/9696/61784/62064/61544` 并 `CMMTimer::~CMMTimer` + `sub_403300` 释放 `this+40`； |
| `GA_chs_window` | `0x0042A670` | 1373 | `sub_42A670` | 与 `0x42ABD0` 对称：`CMem::CMem` ×2 + `sub_412570` 建局部 0x1CC 显示模式块； |
| `GA_chs_window` | `0x0042ABD0` | 1081 | `sub_42ABD0` | 与 `0x42A670` 对称的保存路径：清局部缓冲后 `CMem::Alloc(0xEEC4)`（=61,124 B）， |
| `GA_chs_window` | `0x0042B010` | 188 | `sub_42B010` | `if (*(this+61772) && !sub_42A360(16))` —— **16 项槽全都不可用时才进入**： |
| `GA_chs_window` | `0x0042B0D0` | 26 | `sub_42B0D0` | `return *(this+61772) && *(this+61768)`。 |
| `GA_chs_window` | `0x0042B0F0` | 286 | `sub_42B0F0` | 构造 14 dword 显示模式块（`{1,1,1,32,0,1000,0,0,0,300,...}`）， |
| `GA_chs_window` | `0x0042B210` | 107 | `sub_42B210` | `result = *(this+61772)`，若 `*(this+61768)==0` 则 `result=0`； |
| `GA_chs_window` | `0x0042B280` | 40 | `sub_42B280` | `this[135]=a2`、`this[136] = *(a2+832)`、`this[0]=0`、`this[1]=0`；返回 `this`。 |
| `GA_chs_window` | `0x0042B2B0` | 89 | `sub_42B2B0` | `if (this[1]) { for (i=0; i < *this; ++i) CMem::Free(*(CMem**)(this[1] + 264*i ...)); }` |
| `GA_chs_window` | `0x0042B3A0` | 596 | `sub_42B3A0` | `wsprintfA(v16, "%s%s%s", root, dir, name)` 拼路径 → `CMem::LoadToCMem` / `0x4A0960` 装载； |
| `GA_chs_window` | `0x0042B620` | 116 | `sub_42B620` | 见上文继承链分析。构造顺序： |
| `GA_chs_window` | `0x0042B6C0` | 105 | `sub_42B6C0` | `*this=&off_4D45EC` → `sub_422500(this+3406)` → `sub_41C0F0(this+4+1)` → `*this=&off_4D387C`。 |
| `GA_chs_window` | `0x0042B730` | 509 | `sub_42B730` | 先 `time(0)` + `srand`，构造两个 `CMem` 和 `sub_412570`（0x1CC 显示模式块）； |
| `GA_chs_window` | `0x0042B930` | 51 | `sub_42B930` | **`if (this[4]==1 && sub_421D00(this+5) == -1) return 0xE0000000;`** 否则 `return sub_423550(a2)`。 |
| `GA_chs_window` | `0x0042B970` | 11 | `sub_42B970` | `add ecx,0x3538; jmp 0x4237F0`。 |
| `GA_chs_window` | `0x0042B980` | 19 | `sub_42B980` | `return sub_4237D0(a1)`，后者 `CGMan::ValidateDevice(*(this+9), a2)`。 |
| `GA_chs_window` | `0x0042B9A0` | 11 | `sub_42B9A0` | `add ecx,0x3538; jmp 0x4237C0`（尾调用，this 偏移 `+0x3538`）。 |
| `GA_chs_window` | `0x0042B9B0` | 19 | `sub_42B9B0` | `return sub_423800(...)`。 |
| `GA_chs_window` | `0x0042B9D0` | 24 | `sub_42B9D0` | `add ecx,0x3538; call 0x423D10; ret 8`（虚表 `0x4D4620+0x00`）。 |
| `GA_chs_window` | `0x0042B9F0` | 42 | `sub_42B9F0` | `lea ecx,[esi+0x3538]` 后转发两个参数（虚表 `0x4D4620+0x04`）。 |
| `GA_chs_window` | `0x0042BA30` | 29 | `sub_42BA30` | `add ecx,0x3538; call 0x423E80; ret 0xC`。 |
| `GA_chs_window` | `0x0042BA50` | 29 | `sub_42BA50` | `add ecx,0x3538; call 0x423EF0; ret 0xC`。 |
| `GA_chs_window` | `0x0042BA70` | 34 | `sub_42BA70` | 4 个参数依次 push，`add ecx,0x3538` 后转发（虚表 `0x4D4640+0x00`）。 |
| `GA_chs_window` | `0x0042BAA0` | 29 | `sub_42BAA0` | `add ecx,0x3538; call 0x423E30; ret 0xC`。 |
| `GA_chs_window` | `0x0042BAC0` | 50 | `sub_42BAC0` | 5 参转发（`ebx/ebp/edi` 三个 callee-save 保存）。 |
| `GA_chs_window` | `0x0042BB00` | 24 | `sub_42BB00` | `push a2; push a1; add ecx,0x3538; call 0x423E20; ret 8`。 |
| `GA_chs_window` | `0x0042BB20` | 92 | `sub_42BB20` | `this[0..11] = 0`（12 个 dword = 48 B）。 |
| `GA_chs_window` | `0x0042BB80` | 13 | `sub_42BB80` | `call 0x42BDC0`（尾调用）。 |
| `GA_chs_window` | `0x0042BB90` | 545 | `sub_42BB90` | 取 `CGMan::GetRect` 得到区域，用 `lstrlenA` 量文本长度做换行/排版， |
| `GA_chs_window` | `0x0042BDC0` | 106 | `sub_42BDC0` | `call 0x403300`（释放）+ `call 0x42C330`。 |
| `GA_chs_window` | `0x0042BE30` | 532 | `sub_42BE30` | `CGMan::GetRect` 取区域后调 `sub_42C1B0`/`sub_42D0F0`/`sub_42D1E0` 重排； |
| `Iks2DGrp` | `0x62084980` | 369 | `sub_62084980` | **字体表（`FONT_COLOR`）装载 + 离屏 DC/字体创建** —— 文字绘制的初始化入口 |
| `Iks2DGrp` | `0x62087C80` | 112 | `sub_62087C80` | **文字图元刷出（glyph atlas 上传）** —— 由 `CGManItem` 虚表 `+0x34` 调用。 |


## script_vm

**脚本 VM** — scn 解析 / 指令分派 / 跳转 / 条件 / 变量

总 84 个函数（business 79，待命名 79，仍黑盒 0）

> 另有 5 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x0041A2D0` | 123 | `sub_41A2D0` | 底层 DirectDraw/DCIMAN 封装构造：写 vtable **0x4D387C** → 填字段 → 改写 **0x4D431C**；`LoadLibraryExA("ddraw.dll")`(`0x4E2618` 实测) → `this[8]`，`LoadLibraryExA("dciman32.dll")`(`0x4E2608`) → `this[9]`。 |
| `GA_chs_window` | `0x0041A370` | 242 | `sub_41A370` | 写回 vtable 0x4D431C，`sub_4034B0(CDS)` 停播；关 `+0x18` wave 并析构 `+0x14` 的 CDS；析构 `+0x30` CMMTimer；虚析构 `+0x0C`；**`FreeLibrary(+0x20)` 与 `FreeLibrary(+0x24)`** 释放两个 DLL；释放 `+0x40` 字符串；清 `+0x40/+0x44/+0x48`；vtable 降回 0x4D387C。 |
| `GA_chs_window` | `0x0041A470` | 1224 | `sub_41A470` | 标题场景构造。`*(this+8)=a2`；重建 CGMan(`+12`，vtable **0x4D36C4**) 并 `CGMan::Init(hwnd,dev,0x1000)`；重建 CDS(`+20`)；按位数开 `TEX32`/`TEX16` 段；读 **`TITLE`** 键（`aTitle`）→ 拼路径 → `CIdxRead::Open` + `OpenSection("TITLE")`；`GetIntFromKey("LOGO_MOVIE")`→`+40`、`("OP_MOVIE")`→`+42`（**`0x4E25EC='LOGO_MOVIE'`、`0x4E25E0='OP_MOVIE'` 实测**）；再按 `*(*(Game+776)+60)` 是否为零在 **`TITLE` / `TINY`** 间选键取图 `CGMan::OpenGObj`→`+44`；读 `BGM`(`off_4E2234`) 拼 wave 路径存 `+64/+68`；停旧 BGM 后按 `*(a2+12)` 决定调 `sub_41ACA0`（播 BGM）或置 `+28 |= 1`；`*(a2+8)=3`。 |
| `GA_chs_window` | `0x0041A940` | 23 | `sub_41A940` | `this[3]` 的 CGMan 非空则 `CGMan::ValidateDevice(dev)`，恒返 0。 |
| `GA_chs_window` | `0x0041A960` | 16 | `sub_41A960` | `this[3]` 非空则 `CGMan::InvalidateDevice`，恒返 0。 |
| `GA_chs_window` | `0x0041A970` | 483 | `sub_41A970` | **标题场景状态机**。`+28` 是标志字（位：`0x1` 启动、`0x40000` 运行、`0x80000` 首帧、`0x100000` 结束、`0x20000` 等待、`0x2000000`、`0x10000000` 已激活）。流程： |
| `GA_chs_window` | `0x0041AB60` | 9 | `sub_41AB60` | `CGMan::Render(this[3])`，纯尾跳转 `jmp dword ptr [0x4d30c0]`。 |
| `GA_chs_window` | `0x0041ACA0` | 53 | `sub_41ACA0` | `CGMan::SetEffect(CGMan, +0x2C, **1**, 0,0,0)` 设效果模式 1；`sub_41AB70(this,1)`；`+0x1C` 字段 `= (+0x1C & 0xFCFFFFFF) | 0x1000000`（**清 0x2000000 位、置 0x1000000 位**）。 |
| `GA_chs_window` | `0x0041ACE0` | 53 | `sub_41ACE0` | `0x41ACA0` 的镜像：`CGMan::SetEffect(..., **2**, 0,0,0)`、`sub_41AB70(0)`、`+0x1C` 置 **0x2000000** 位清 0x1000000 位。**1=淡入、2=淡出的直接证据。** |
| `GA_chs_window` | `0x0041AD20` | 798 | `sub_41AD20` | 按 `a2` 分 5 路复位存档区块，**这是新档/读档的初始化总闸**： |
| `GA_chs_window` | `0x0041B060` | 368 | `sub_41B060` | **标题场景的消息处理，直接印证任务书的四个窗口消息**： |
| `GA_chs_window` | `0x0041B240` | 71 | `sub_41B240` | 在 `dword_4D43DC` 处的**成对表**里按名查找（`lstrcmpA`），返回配对的值；到空项返回 0。表项 8 B（名字指针 + 值）。 |
| `GA_chs_window` | `0x0041B290` | 49 | `sub_41B290` | `0x41B240` 的反查：在 `off_4D4478`/`dword_4D447C` 的 8 B 成对表里按**值**找名。 |
| `GA_chs_window` | `0x0041B2D0` | 296 | `sub_41B2D0` | **`GAS0` 存读档块的读入口**。`LoadToCMem` 载入；成功则 `lstrcpynA` 取路径 → 反向找最后一个 `'\\'` → 截断 → `CreateDirectoryA` **确保目录存在**再返回。失败时按块头魔数分派：`GAS0`(`0x30534147`) → `sub_41B400` 解析；`v12[1]==144` → 直接 `qmemcpy(a2, v12+2, 0x90)` 拷 144 B；否则返回 `-234946560`(0xF2000000)。 |
| `GA_chs_window` | `0x0041B400` | 176 | `sub_41B400` | 校验 `*v2==GAS0` 且 `v2[1]==132`(0x84)，把 `v2[2..8]` 与 `v2[9..12]` **交错**拷到 `a2[0..10]`（原文顺序 `2,3,4,5,6,7,8, 11,12, 9,10`）；`a2[11..13]=0`；`a2[14..19]=v2[13..18]`；最后 `qmemcpy(a2+20, v2+19, 0x40)`。**即 132 B 头 + 0x40 B 尾 = 196 B。** |
| `GA_chs_window` | `0x0041B4B0` | 185 | `sub_41B4B0` | `CMem::Alloc(0x98)`（=152 B）后写 **魔数 `GAS1`**(`0x31534147`)、长度 **144**(0x90)、`qmemcpy(+8, a2, 0x90)` 拷 144 B 存档体，再 `sub_41B570` 落盘。 |
| `GA_chs_window` | `0x0041B6C0` | 699 | `sub_41B6C0` | **`GAP0` 场景头读取与校验**，`a1`=文件路径、`a2`=输出场景结构、`a3`=输出 4 个 dword。流程： |
| `GA_chs_window` | `0x0041B980` | 337 | `sub_41B980` | **旧版场景块解析**。按固定偏移拷贝：`0x10A`(266) → `0x14`(20) → `0x28`(40) → `0x28`(40) → `0x28`(40)；`a1[102]=*(a2+406)`；然后 `+410` 处两段变长数据分别 `CMem::Alloc` + `qmemcpy`（长度来自数据自身）；收尾 `a1[113]=**1**`、`a1[114]=0`。 |
| `GA_chs_window` | `0x0041BAE0` | 321 | `sub_41BAE0` | **新版（460 头）块解析**。前 5 段拷贝与旧版**完全一致**；区别在尾部：**多读两个 dword** `a1[113]=*v7`、`a1[114]=*v9`（旧版是硬编码 `1` 和 `0`）。**这就是版本差异的全部内容。** |
| `GA_chs_window` | `0x0041BC30` | 419 | `sub_41BC30` | `0x41B6C0` 的写入端。先算总长 `sub_41BDE0(a2+28) + 48*条目数 + 167`；`CMem::Alloc` 后写 `GAP0` 魔数、`a3/a4/a5/a6` 四个 dword、`28` 长度字段、`qmemcpy(+6*4, a2, 0x1C)`、**`460` 版本标记**、`sub_41BE00` 序列化子块、`*(DWORD*)=3`、拷 `+488/+490` 共 3 B、**写 `92`**、拷 0x5C、写条目数、**写 `48`**，最后逐条 48 B 拷贝，`sub_41B570` 落盘。 |
| `GA_chs_window` | `0x0041BDE0` | 24 | `sub_41BDE0` | `return *(DWORD*)(a1+0x1C0) + *(DWORD*)(a1+0x1AC) + 426;` —— **纯尺寸计算，426(0x1AA) 是固定开销。** |
| `GA_chs_window` | `0x0041BE00` | 247 | `sub_41BE00` | 子块序列化：5 段定长（`0x10A`/`0x14`/`0x28`/`0x28`/**`0x2C`**，注意第 5 段这里是 0x2C 而非 0x28）拷贝后，写两段变长数据长度 + 内容，再写 `a2[113]`、`a2[114]` 两个 dword。**返回新的写入位置。** |
| `GA_chs_window` | `0x0041BF00` | 490 | `sub_41BF00` | **ADV VM 对象的完整初始化**。先 `*this=Game`、`+4/+8/+12 = *(Game+0x334/0x330/0x340)`，调 `sub_42B280`；然后按上表逐段 memset：`+1500`(0x104)、`+2296`(0x200)、`+12464`(0x28)、`+12504`(0x28)、`+11836`(0x28)、`+11876`(0x104)、`+3052`(**0x2244**)、`+12548`(0x1C)、`+2860`(0xAC)、`+908`(0x1C)、`+816`(0x54)、`+32`(0x104)、`+293`(0x104)、`+554`(0x104)，并把 **`this[706]=1`、`this[709]=46`、`this[711]=1`** 设为初值（**46 = 每行字数默认值**）。 |
| `GA_chs_window` | `0x0041C0F0` | 344 | `sub_41C0F0` | 释放：`sub_403300(+0xAFC)` 释放标签栈；对 `+0x38C` 起 **7 个** wave 依次 `IsPlaying`→`StopWave`→`CloseWave`；`+0x3A8` 第 8 个同上并清零；关并释放三个 CIdxRead `+0x14/+0x18/+0x1C`；最后 `sub_42B2B0(this+948)` 释放索引池。 |
| `GA_chs_window` | `0x0041C250` | 1743 | `sub_41C250` | **场景装载总入口**。分三段： |
| `GA_chs_window` | `0x0041D340` | 1300 | `sub_41D340` | **把整个 VM 状态打包成 `GAS0` 体**。先把 `+0x1690`(470 的 word)、`+816`(0x54)、`+1500` 字符串、`+706/+704/+442/+711/+705/+904/+225` 逐字段填进 95 dword 的 `v47`；若 `+0x704`(标签数) > 0，则新建 `CMem::Alloc(268 * 标签数)`，逐条 `strcpy` 名字（源步长 **540**，目步长 **268**）并拷 `+264` 的 dword；再把 `0x17C` 头 + 标签数组拼成一块；然后 5 段 `qmemcpy` 从 `+12137`/`+12403`/`+12423`/`+12464`/`+12504` 拷出，**逐字节写回 `*(Game+776)+172` 起的存档区**（256 B + 10 B + 20 B + 40 B + 10×dword + 10×dword），最后写 `+408`、`CMem::operator=` 两段变长数据、`+452/+456` 两个 dword。 |
| `GA_chs_window` | `0x0041D860` | 253 | `sub_41D860` | 若 `this[470]`（word）非零：开 `ADV_BGM` 段（**`0x4E2318`** 实测），按该序号 `GetStrFromIdx` 取曲名，拼 `Game+12 + +32 + 曲名`，停当前播放后 `sub_4033B0` 设源 + `sub_4034E0(音量=+225)` + `sub_403420(1)` 播**循环**。 |
| `GA_chs_window` | `0x0041DAC0` | 95 | `sub_41DAC0` | 对 `+0x38C` 起 **7 个** wave 槽依次 `IsPlaying`→`StopWave`→`CloseWave` 并清零。 |
| `GA_chs_window` | `0x0041DB20` | 161 | `sub_41DB20` | **bit 标志写入**。`a2<0 || a2>=0x800`（2048）则 `wsprintf(v7, 0x4E2E64, a2)` 报错；`idx=a2/8`、`bit=1<<(a2%8)`，`a3!=0` 则或上、否则与非；写到 `this[idx + **12137**]`。 |
| `GA_chs_window` | `0x0041DBD0` | 51 | `sub_41DBD0` | `return (this[a2/8 + 12137] >> (a2%8)) & 1;` —— `0x41DB20` 的读端。 |
| `GA_chs_window` | `0x0041DC10` | 189 | `sub_41DC10` | **定宽字段写入**，`a2` 是位宽（2/4/8）、`a3` 是序号（**1-based，函数内 `a3-1`**）： |
| `GA_chs_window` | `0x0041DCD0` | 157 | `sub_41DCD0` | `0x41DC10` 的读端，**完全镜像**：`2`→`(this[(a3-1)/4+12393] >> (2*((a3-1)%4))) & 3`；`4`→`(this[(a3-1)/2+12403] >> (4*((a3-1)%2))) & 0xF`；`8`→`this[a3-1+12423]`。 |
| `GA_chs_window` | `0x0041DD70` | 184 | `sub_41DD70` | **取下一行到 `+0x6F0`**。清 0x200 缓冲；从 `+0x8F0`(游标) 逐字节拷到缓冲，遇 `CR`(13) 时若下一字节是 `LF`(10) 则游标+1，且**非首字符**则游标+1 并结束；同样处理 **SJIS 双字节 `0x81..0xFC`**（连拷下一字节）；最后 `+0x8F4 = strlen`、`+0x8F0 = 0`。 |
| `GA_chs_window` | `0x0041DE30` | 189 | `sub_41DE30` | **取下一个 token 到 `+0x8F8`**。清 0x200；跳过**空格**(32)（但只在已积累内容前跳）；遇空格且已积累则游标+1 结束；SJIS 双字节合并；返回 `strlen!=0`。 |
| `GA_chs_window` | `0x0041DEF0` | 1379 | `sub_41DEF0` | **变量名 → 值**。分派链完整实测： |
| `GA_chs_window` | `0x0041E490` | 1611 | `sub_41E490` | **变量名 + 值 → 写回**，与 `0x41DEF0` **镜像**。`flg`→`sub_41DB20`；`b2/b4/b8`→`sub_41DC10`；`wNNN` → 按同一张地址表写；错误路径 `wsprintf` 报错。注意本函数**没有 `else`**——`flg`/`b2`/`b4`/`b8` 是 4 个独立 `if`，意味着变量名只能匹配其中一种。 |
| `GA_chs_window` | `0x0041EB20` | 309 | `sub_41EB20` | **6 种比较运算符**：`==`(`0x4E3020`)、`!=`(`0x4E301C`)、`<=`(`0x4E3018`)、`>=`(`0x4E3014`)、`>`(单字节 62)、`<`(单字节 60)；未识别则 `wsprintf(this+12577, 0x4E2FEC, this+1776)` 报 `"処理データ　[%s]\n仕様外の比較演算子。"` 返回 0。 |
| `GA_chs_window` | `0x0041EC60` | 286 | `sub_41EC60` | **标签栈弹出**。取 `+0xAFC + 540*(+0xB00) - 540` 处的栈顶帧；清 `+1500`(0x104)；`strcpy` 帧名 → `+1500`；`+1768=帧[264]`、`+1764=帧[268]`、`+1772=帧[536]`；深度 `+0xB00` 减 1；若仍有元素则重新 `sub_403140(540*新深度)` 复制并释放旧数组（**540 B/帧**）。 |
| `GA_chs_window` | `0x0041ED80` | 406 | `sub_41ED80` | **`[...]` 条件块求值**。循环 `sub_41DD70` 取行： |
| `GA_chs_window` | `0x0041EF20` | 76 | `sub_41EF20` | 反复 `sub_41DD70` 直到当前行以 **`ID`**(`0x4E23DC` 实测) 开头；游标越界返 0，否则返 1。 |
| `GA_chs_window` | `0x0041EF70` | 79 | `sub_41EF70` | **17 页文本清零**。`this[764]`(=0xBF0) 起、步长 **129 dword**(=516 B)、共 **17** 页；每页若 `strlen` 非零则把前一 dword 置 1、本页 memset 0x200；收尾 `this[2956]=0`、`this[2957]=0`、`this[710]=0`。 |
| `GA_chs_window` | `0x0041EFC0` | 221 | `sub_41EFC0` | 识别 4 个指令前缀：`@(ss`(`0x4E3034`)、`@)ss`(`0x4E302C`)、`@1(`(`0x4E3028`)、`@0(`(`0x4E3024`)；命中 `@1(` 则 `+0xB1C=1`、`+0xB14=46`；命中 `@0(` 则 `+0xB1C=0`、`+0xB14=46`。**这就是「单一/双字符排版模式」的开关，且两种模式每行都是 46 字。** |
| `GA_chs_window` | `0x0041F0A0` | 289 | `sub_41F0A0` | 若当前行含 **`->`**(`0x4E3044`)：清 `+1500`，`strncpy(+1500, +1777, 4)` 取 4 字符场景号，`strcat(+1500, **".scn"**)(`0x4E303C` 实测)`，`sub_42B3A0(+1500, +1764, +1772)` 载入新场景；失败直接返回。然后 `Destination = 前 4 字符`，`CIdxRead::OpenSection(+20主索引, Destination)`，`GetIntFromKey(+20, 偏移 = 1 或 7)` 写 `+1768`。 |
| `GA_chs_window` | `0x0041F1D0` | 245 | `sub_41F1D0` | `0x41EC60` 的镜像：若深度 `+0xB00` 非零则 `sub_403140(180*(3*深度+3))`（=540*(深度+1)）扩容并复制；否则新建 0x21C。新帧：`strcpy(帧, +1500)`、`帧[66]=+1768`、`帧[67]=+1764`、`帧[134]=+1772`，深度++，最后 `sub_41F0A0(this)`。**540 B = 0x21C 帧大小，四个字段偏移 `+0/+264/+268/+536` 与弹出端完全对称。** |
| `GA_chs_window` | `0x0041F2D0` | 120 | `sub_41F2D0` | **取操作码参数**。清 `+0x8F8`；从 `+0x8F0` 逐字节拷到 `+0x8F8`，**遇 `)`(41) 或 `,`(44) 停**；结束后若停在 `,` 则游标+1（**吃掉逗号**）。返回 1。 |
| `GA_chs_window` | `0x0041F350` | 25 | `sub_41F350` | 先 `sub_41F2D0`（取下一个 token 到 `+0x8F8`），再 `atof(this+2296)` 返回 double。**表达式求值的浮点入口。** |
| `GA_chs_window` | `0x0041F370` | 24 | `sub_41F370` | `sub_41F2D0` 后 `sub_41DEF0(this, this+2296)` → **读一个整数操作数**。返回 `-4096`(0xFFFFF000) 表示**读到行尾/失败**，这是整个 VM 族统一的哨兵值。 |
| `GA_chs_window` | `0x0041F390` | 124 | `sub_41F390` | **操作码识别器（本批钥匙）**。遍历 `off_4E26F4` 起每 4 B 一个指针、上限 `0x4E2788` 的表，共 **37 项**，对 `this[+0x6F0+this[572]+1776]` 做 `_strnicmp(*v3, strlen(*v3))` 前缀匹配；命中则把游标 `this[572](+0x8F0)` 前移 `strlen(opcode)`，若下一字符是 `'('`(40) 再前移 1。返回**操作码下标 0..36**，无匹配返回 `-1`。 |
| `GA_chs_window` | `0x0041F410` | 67 | `sub_41F410` | **读 N 个整数操作数**到 `this[2959+i]`（= `+0x2E3C` 起）。`a2<=0` 立即返 1；任一 `sub_41F370` 返回 `-4096` 则返 0（失败）。**所有操作码的参数解析都走这里。** |
| `GA_chs_window` | `0x0041F460` | 93 | `sub_41F460` | `\SceneChg(`：读 7 个整数；若 `this[2960]`(`+0x2E40`) >= 500，则算 `div(v-500, 32)`，商 <16 时把 `bit(余数)` 或进 `*(*(Game+776)+80+4*商)`，再 `sub_405AC0` 刷新。**即场景号 ≥500 映射到 16 组 ×32 位的场景解锁位图。** |
| `GA_chs_window` | `0x0041F4D0` | 66 | `sub_41F4D0` | `\gShakeStart(`：读 3 个整数，再 `sub_41F350` 取浮点；若等于 **-4096.0f**（`0x4D44F0`）则返 0；否则 `this[2962] = (__int64)(v * 10.0f)`。**×10 是把「秒」转成「百分秒/帧」单位。** |
| `GA_chs_window` | `0x0041F520` | 121 | `sub_41F520` | `\gFade(`：读两个整数 + 一个浮点（×10）。第一个整数非 0 → 结果写 `+0x2E3C` 并**返回该整数**；否则写 `+0x2E40` 返回 0。这是「带/不带参数两版」的合一实现。 |
| `GA_chs_window` | `0x0041F5B0` | 40 | `sub_41F5B0` | `\▽`：`v = this[2956]-1`（`+0x2E30` 当前行号-1，负数归 0），置 `this[129*v+763]=1`（**129 dword/行**！= 516 B = 一行文本），再把 `this[705]`(`+0xB04`) 设 3。**这就是任务书提到的「17 条 × 129 dword」中的 129。** |
| `GA_chs_window` | `0x0041F650` | 180 | `sub_41F650` | `\FontColor(`：读 1 个整数 `v2`，`wsprintf(v4,"\c(%d)",v2)` 生成颜色码，**`strcat` 到 `this + 516*行号 + 3056`** 的行缓冲，再把 `+0x2E34` 更新为该缓冲的 `strlen`。**即颜色码是直接内联进文本流的 `\c(N)` 转义。** |
| `GA_chs_window` | `0x0041F710` | 35 | `sub_41F710` | `\FontSize(`：读 1 个整数，存 `this[3136]`(`+0x3100`)。**这个值被 `0x4214C0` 用来决定插入 1 还是 2 个填充字节。** |
| `GA_chs_window` | `0x0041FB00` | 224 | `sub_41FB00` | 调用 IsBadWritePtr；被 5 处调用 |
| `GA_chs_window` | `0x0041FFC0` | 82 | `sub_41FFC0` | `\Movie(`：读 1 个整数 `v-1`，`div(v-1,32)`，商 <4 时把 `bit(余数)` 或进 `*(*(Game+776)+64+4*商)`，`sub_405AC0`。**即电影号映射到 4 组 ×32 位位图。** |
| `GA_chs_window` | `0x00420020` | 53 | `sub_420020` | `\SaveLabel(`：`sub_41F2D0` 取 token 后 `qmemcpy(this+12548, this+2296, strlen+1)` —— **把标签字符串拷到 `+0x3104` 槽**。 |
| `GA_chs_window` | `0x00420060` | 143 | `sub_420060` | `\GetRand(`：先 `sub_41F2D0` 取 token 存本地 `String1[20]`，读两个整数 `v2`/`v4`，`v5 = rand()%v4`，若 `v5<v2` 则 `v5+=v2`（**区间收缩到 [v2, v4)**），调 `sub_41E490(this, String1, v5)` 把变量赋值为随机数。 |
| `GA_chs_window` | `0x004200F0` | 387 | `sub_4200F0` | `\RandJump(`：取标签 `v11`（去掉尾 2 字符）、起点 `v9`(=`atoi(this+2299)`)、个数 `v2`。对所有未被 `sub_41DBD0` 标记过的候选索引用 `sub_403140` 建表，`rand()%v8` 随机挑一个 `sub_41DB20(v7+v9, 1)` 置位，拼出 `":%s%02d"`（**`0x4E3064=":%s%02d"`** 实测）写进 `+0x6F0`，清 `+0x8F0`，最后 `sub_41F0A0(this)` 跳转。 |
| `GA_chs_window` | `0x00420280` | 35 | `sub_420280` | `\CalcForm(`：读 1 个整数，存 `this[706]`(`+0xB08`)。 |
| `GA_chs_window` | `0x004202B0` | 6 | `sub_4202B0` | `\SelNum(` 的桩函数，**直接 `return 1`**（asm `mov eax,1; ret`）。选项数量功能实际由 `0x4202C0` 承担。 |
| `GA_chs_window` | `0x004202C0` | 227 | `sub_4202C0` | `\SelStart`：清 `+0xB2C` 起 0xAC(172) B 与 `+0xBD8` 3 B、置 `+0xB28=0`；循环 `sub_41DD70` 取下一行 → 若以 **`@)ss`**（`0x4E302C` 实测）开头则结束；否则 `sub_4213B0`（变量替换）+ `sub_4214C0`（折行）+ `strcpy` 到 `35*count + 2860`，`+0xB28` 自增；**满 5 个则进入空转循环直到遇到 `@)ss`**。**这就是「最多 5 个选项」的硬上限。** |
| `GA_chs_window` | `0x004203F0` | 103 | `sub_4203F0` | `\Speaker(`：读 1 个整数；清 `+0xBDB` 起 13 B；`*(this+904) = *(this+11836)`（名字首字节）；若非零则 `wsprintf("%03d")`（**`0x4E19D8="%03d"`** 实测）后 `CIdxRead::GetStrFromKey(索引, key, this+3035, 0x11)` —— **用 3 位数字编号从索引表取角色名**。 |
| `GA_chs_window` | `0x00420460` | 625 | `sub_420460` | `\Exit(`：读 1 整数；释放 `this[703]`；`CMem`×2 + `sub_412570`/`sub_412600` 复制配置；把 `this+12137` 起 256 B 与 `+12393/+12397/+12401/+12403/+12423`、`this+3116`、`this+3126` 各段拷进本地区域后再 `sub_412600` 回写配置；`*(this+946)=1`；若 `this[2959]==4`（**操作数==4**）则按 `this[3116]` 的 1..5 分别 OR 进 `*(*(Game+776)+60)` 的 `2/4/8/0x10/0x20` 位并 `sub_405AC0`；`this[3117]` 非零再 OR `*(*(Game+776)+56)` 的 bit1。**这是「结局分支/章节达成」位图的写入点。** |
| `GA_chs_window` | `0x00420700` | 172 | `sub_420700` | 调用 IsBadWritePtr；调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x004207B0` | 279 | `sub_4207B0` | 调用 IsBadWritePtr；调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x004208D0` | 234 | `sub_4208D0` | 调用 IsBadWritePtr；调用 4 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x004209D0` | 42 | `sub_4209D0` | `\SeStateChg(`：读 1 个整数 `result`；**仅当 `1 <= result <= 7`** 时 `result *= 3` 然后 `this[result + 203] = 0` —— 即把 `+0x32C + 12*N` 处的**三 dword 音效通道状态块清零**（对应 `0x41DAC0` 的 7 条 SE 通道）。越界静默忽略。 |
| `GA_chs_window` | `0x00420A00` | 1050 | `sub_420A00` | **剧本 VM 的单步执行器**。`v2 = sub_41F390(this)` 取操作码下标，`==-1` 直接返 99；先 `qmemcpy` 23 个 dword 的配置块（`v7`，从 `*(Game+776)` 拷 0x38 B）；然后 `switch(v2)` 走 37 个 case，每个 case 调对应处理函数，**失败一律返 99，成功返回目标状态号**。default 分支 `wsprintf(this+12577, <0x4E306C>, this[1777])` 报错返 99。 |
| `GA_chs_window` | `0x00420EB0` | 880 | `sub_420EB0` | **`w`/`b`/`f` 前缀的变量赋值与算术表达式求值**。先清 `+0x3121` 起 0x100 dword；`wsprintf(this+12577,<0x4E30A4>, this+1776)` 记日志；`sub_41DE30` 取第一个 token 到本地 `String1`；若**不以 `flg`/`b2`/`b4`/`b8` 开头**（**`0x4E2F48='flg'`、`0x4E2F44='b2'`、`0x4E2F40='b4'`、`0x4E2F3C='b8'`** 全部二进制直读）且首字符不是 `'w'`+数字 则返 0；`sub_41DEF0` 求左值 `v7`；再取运算符 token 到 `Str1`： |
| `GA_chs_window` | `0x00421240` | 328 | `sub_421240` | **处理剧本里的 `%` 变量插值**。清 `+0x8F8` 512 B；从 `a2+1` 起逐字符拷贝到 `+0x8F8`，**遇 `'%'`(37) 停止**；`sub_41DEF0` 求值得 `v7`；若 `+0x2824`(`+0xB08`) 为 0 则直接 `wsprintf("%d", v7)` 返回（**`0x4E2438="%d"` 实测**）；否则把十进制每一位数字映射成**全角数字的 SJIS 串**：`'0'→0x4E30D0('０')`、`'1'→0x4E2480`…`'9'→0x4E2460`，`'-'→0x4E30CC('−')`，逐位 `strcat`。**即 `\CalcForm(` 打开时数字用全角显示。** |
| `GA_chs_window` | `0x004213B0` | 258 | `sub_4213B0` | 若行内含 `'%'`(37)（`sub_4959B0` 探测）：逐字符扫 `this+0x6F0`，遇 `%` 则 `sub_421240(位置)` 求值、`v4+=2`、`strcat` 结果到本地 512 B 缓冲；**然后跳过连续 `%` 直到下一个 `%`**（`do v7=v2[++v4]; while(v7!=37)`），否则原样拷字符；最后把结果写回 `+0x6F0` 并更新长度 `this[573]`。 |
| `GA_chs_window` | `0x004214C0` | 186 | `sub_4214C0` | **自动折行**。`sub_494E20(this+0x6F0, byte_4E30D4)` 找标记（**`0x4E30D4` = SJIS `0xA1 0xEF`，即 `ｰ`/半角长音**，见下方说明），找到则把该位置前的内容 `strncpy` 到本地，再在该处写入 **`+0x3100`(FontSize) 非零 ? 2 : 1** 个填充字节，最后 `wsprintf("%s%s", Destination, v4+2)` 重组。**折行标记是 2 字节，且填充宽度随字号 1/2 变化。** |
| `GA_chs_window` | `0x00421580` | 1335 | `sub_421580` | **日文禁则处理（行首禁则字符）**。依次 `strncmp(Str1, X, 2)` 对 **48 个 Shift-JIS 双字节字符**做匹配，命中任一返回 1。全部 48 个已从二进制 SJIS 解码确认： |
| `GA_chs_window` | `0x00421AC0` | 440 | `sub_421AC0` | **VM 的字符写入主循环**。`+0x8F0`(游标) 与 `+0x8F4`(长度) 比较；逐字符： |
| `GA_chs_window` | `0x00421C80` | 119 | `sub_421C80` | 行执行入口：若首字符是 **`'w'`(119)/`'b'`(98)/`'f'`(102)** 则先 `sub_420EB0` 做赋值表达式，返回 1 则结束（返 0）、返回 `-4096` 则返 99，否则置 `+0x8F0=0`；接着若剩余串以 **`aId`="ID"**（`0x4E23DC` 实测）开头则不做文本处理直接返回；否则 `sub_4213B0`（% 展开）→ `sub_4214C0`（折行）→ `sub_421AC0`（字符主循环）。 |
| `GA_chs_window` | `0x00421FE0` | 145 | `sub_421FE0` | 只处理 `a2==18241(0x4741='GA')`：若 `+0x3B2`(946) 为 0 则 `sub_403490`+`sub_4034B0` 停当前播放；若 `+0x3AE`(942) 非零则 `sub_4034E0(句柄,*(this+900))` + `sub_4033B0(this+11876)` + 按 `+0x3B0`(944) 决定 `sub_403420(5 or 1)` 播放，最后把 `+0x3AE` 搬到 `+0x3AC`(940) 并清 `+0x3AE`。 |
| `GA_chs_window` | `0x0042B310` | 143 | `sub_42B310` | 清 `+8` 起 0x104 B 与尾字节；`strcpy(this+8, *(this+540)+12)`（Game 的路径前缀）；清 `+276` 起 0x104 B；`CIdxRead::OpenSection(*(this+544), "BASE")`（**`0x4E186C`** 实测区）；`GetStrFromKey("SCENARIO", this+276, 0x105)`（**`0x4E3248="SCENARIO"`** 实测）；最后复位 CIdxRead 状态位。 |


## input

**输入** — 键鼠消息 / 滚轮 / 光标 / 焦点 / 快捷键

总 61 个函数（business 51，待命名 50，仍黑盒 0）

> 另有 10 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00401F00` | 359 | `sub_401F00` | 先取光标屏幕坐标 → `WindowFromPoint` 判窗口 → `ScreenToClient` → `GetClientRect` 判是否在客户区内； |
| `GA_chs_window` | `0x00402570` | 245 | `sub_402570` | `+0x60`/`+0x68` 为空直接返回；用 `+0x68` 作 handle 调 `WaitForSingleObject`； |
| `GA_chs_window` | `0x00402750` | 665 | `sub_402750` | 仅当窗口是 `GetActiveWindow()` 且光标在客户区内才动作。 |
| `GA_chs_window` | `0x00403050` | 235 | `fn` | 拼一段多行文本（"ProjectGA - " 前缀 + 4 段可变内容，逐行 `\n` 拼接； |
| `GA_chs_window` | `0x00403560` | 61 | `sub_403560` | `msg==0x4853`（`'SH'`）且 `wParam == this[2]` 时，把 `this[3]` 置 `-1` 并向窗口 `SendMessageA(0x4741,'GA')`，返回 1。 |
| `GA_chs_window` | `0x00407D10` | 580 | `sub_407D10` | 换选中条目（CG 显示单元）。三种分支：`a2 == this[6]`（当前）→ 先 `sub_4087B0` 再按 `this[5]`/`this[4]` |
| `GA_chs_window` | `0x00408A20` | 718 | `sub_408A20` | `flags&0x40` 且 `flags&3==0` 才继续；按 `(a2 + 索引) - 186` 定位 60 字节/条的条目表 |
| `GA_chs_window` | `0x00409120` | 294 | `sub_409120` | `+0x20`(obj) 非空且 `flags&0xC` 时：`CGMan::Show(obj,1)` 显示 → 重建单例 → |
| `GA_chs_window` | `0x0040AAA0` | 98 | `sub_40AAA0` | `ms = (u32)(dt*1000.0f)`（常量 `0x4D3778`=`1000.0f`）；Ctrl 按下则 `ms *= 10`（加速）。 |
| `GA_chs_window` | `0x0040DFF0` | 184 | `sub_40DFF0` | 位域状态机（`orig_flags = this+16 & ~4`）： |
| `GA_chs_window` | `0x00410AF0` | 117 | `sub_410AF0` | `+0x112C == 1` 且 `+0x1250`(子对象) 非空时，按 `VK-9` 索引一张 32 字节表走跳转。 |
| `GA_chs_window` | `0x004127F0` | 67 | `sub_4127F0` | 纯"时间步进 + Ctrl 加速 + UpdateObjects"，无任何额外逻辑。 |
| `GA_chs_window` | `0x00413630` | 74 | `sub_413630` | 与 `0x4127F0` 同构，但**去掉 Ctrl 加速的条件是 `this+0x1C & 1`**（`0x413648: test al,1 / jne 0x413660` 跳过 ×10）。 |
| `GA_chs_window` | `0x00414260` | 74 | `sub_414260` | 仅处理 `VK_ESCAPE(27)`：若 `this+0x1C & 1`，则清该位、调 `sub_4055B0(2)`、 |
| `GA_chs_window` | `0x00414A70` | 113 | `sub_414A70` | `flags(this+28) & 2` 时清该位；若 `parent->+12 == 1` 则按 `flags & 1` 二选一调 |
| `GA_chs_window` | `0x00418010` | 115 | `sub_418010` | `this[3726]`(=+0x3A38) 为"有一帧输入待处理"标志；非零则读 `this[3728]/[3729]` 成 2-dword 参数对， |
| `GA_chs_window` | `0x004180C0` | 115 | `sub_4180C0` | 与 `0x418010` 完全同构，只是标志/参数偏移 +4（`+0x3A48`），目标换成 `sub_44DA00`（该函数调 `SetCapture/ReleaseCapture`）。 |
| `GA_chs_window` | `0x00418180` | 94 | `sub_418180` | **本批与主程 BUG1 结论对接的关键环**。门控链： |
| `GA_chs_window` | `0x00418210` | 178 | `sub_418210` | 标志 `+0x3A6C`；取 `+0x3A70` 作 **type**，`==2 → sub_44E1E0`、`==1 → sub_44E4C0`、其它 `→ sub_44E120`。 |
| `GA_chs_window` | `0x00418300` | 115 | `sub_418300` | 同构模板，标志 `+0x3A7C`，目标 `sub_44DBE0`。 |
| `GA_chs_window` | `0x004183B0` | 115 | `sub_4183B0` | 同构模板，标志 `+0x3A8C`，目标 `sub_44DCD0`。 |
| `GA_chs_window` | `0x00418460` | 115 | `sub_418460` | 同构模板，标志 `+0x3AAC`，目标 `sub_44DDD0`。 |
| `GA_chs_window` | `0x00419F20` | 74 | `sub_419F20` | 与 `0x414260` 逐指令同构，只有两处不同：状态位在 `this[5]`(=+0x14) 而非 `this[7]`(=+0x1C)， |
| `GA_chs_window` | `0x0041F5E0` | 102 | `sub_41F5E0` | 调 `sub_41F350` 取一个 float（曲长/剩余秒）；若等于 `-4096.0`(`0x4D44F0`) 返回 0（哨兵=无效）； |
| `GA_chs_window` | `0x0041F740` | 959 | `sub_41F740` | 读全局音量结构（`8*7=0x38` 字节，`IsBadWritePtr` 保护后从 `frame+776` memcpy）： |
| `GA_chs_window` | `0x004203B0` | 50 | `sub_4203B0` | 把 `this[1479].y = this[357].x`；`sub_4202C0(aSs_0)`；`this[352].y = 7`；最后 `GetCursorPos(this+356)`。 |
| `GA_chs_window` | `0x00421D00` | 574 | `sub_421D00` | 先清 17 个 × 129 dword 的命令状态行（`+3052` 起）。 |
| `GA_chs_window` | `0x004239D0` | 680 | `sub_4239D0` | 按状态 `+304` 分派键盘：`5/6/8` 时处理空格(`32`)/PgDn(`33`)/回车(`13`)/方向键(`37..40`)， |
| `GA_chs_window` | `0x00423EF0` | 189 | `sub_423EF0` | `GetAsyncKeyState(VK_ESCAPE=27)` 按下则整体跳过； |
| `GA_chs_window` | `0x00424970` | 1450 | `sub_424970` | 按全局"文字速度"设置（`[0]==1→1500`、`==2→4000`、否则 0）驱动逐字显示： |
| `GA_chs_window` | `0x00427660` | 876 | `sub_427660` | 先把 `+852` 起的 8772 字节整体备份，再按 `+348` 的状态值 `switch` 到 20 多个子函数 |
| `GA_chs_window` | `0x00427AA0` | 172 | `sub_427AA0` | 读同样的全局设置结构；`[2]==0` → 返回 1；Ctrl 按下 → 返回 1； |
| `GA_chs_window` | `0x00427B70` | 3238 | `sub_427B70` | 打开一个"脚本面板"：按 `+352` 选槽（1..5 各有硬编码的坐标三元组）、 |
| `GA_chs_window` | `0x00428830` | 374 | `sub_428830` | 仅当 `+61768` 有效时动作。状态 1 时取光标并 `ScreenToClient`， |
| `GA_chs_window` | `0x00434410` | 294 | `sub_434410` | 光标**动画帧驱动**。`+2364` 不是新 id 才换光标：`CD3DFrame::LoadCursorA(this+10516, 名字表+261*id+53252)` |
| `GA_chs_window` | `0x0043FE60` | 3680 | `sub_43FE60` | 构造时装 vptr `off_4D4814`，然后 `CIdxRead::Open(文件)` + `OpenSection("Paths")`， |
| `GA_chs_window` | `0x0045B290` | 8718 | `sub_45B290` | 战斗/战斗结果面板的**单帧总更新**。结构（读了入口 + 三段代表区）： |
| `GA_chs_window` | `0x0045D560` | 116 | `sub_45D560` | `this[310]` 为 0 直接返回 0；否则取光标 → `ScreenToClient(frame+12112)`； |
| `GA_chs_window` | `0x00464B70` | 4201 | `sub_464B70` | 入口 `+1712` 门控；取 frame dt `+8772`。 |
| `GA_chs_window` | `0x00467A60` | 1493 | `sub_467A60` | 1. `dt = frame->+8772`；`+788` 为空则直接 `sub_455C20(dt)` 返回（=空面板退化路径）； |
| `GA_chs_window` | `0x0048C960` | 1853 | `sub_48C960` | 1. `this[9]` 首次为 0 时 `sub_4503B0(15,0)` + `sub_43BFF0(4, ...)` 初始化一次； |
| `Iks2DGrp` | `0x6208E910` | 760 | `sub_6208E910` | **CGMan 对象的「淡入淡出 / 闪烁」参数累加器** —— 本批最核心的一个。 |
| `Iks2DGrp` | `0x62090EC0` | 440 | `sub_62090EC0` | **滚动条/滑动条的逐帧推进**。要求 `+0x08 & 0x1000`（已激活）且增量非 0； |
| `Iks2DGrp` | `0x62093140` | 220 | `sub_62093140` | **键盘/手柄聚焦导航的「把鼠标吸附到控件中心」**。 |
| `Iks2DGrp` | `0x620934C0` | 1343 | `sub_620934C0` | **CGMan 的核心命中测试 + 焦点切换**，B002 里最复杂的函数。 |
| `Iks2DGrp` | `0x62093A70` | 100 | `sub_62093A70` | **设定/切换当前焦点控件**。`sub_620926C0(this, id)` 查表拿到控件条目； |
| `Iks2DGrp` | `0x62093B80` | 142 | `sub_62093B80` | **键盘事件到 UI 导航动作的映射器**（`CGMan::OnKeyDown` 的真身）。 |
| `Iks2DGrp` | `0x62093CA0` | 192 | `sub_62093CA0` | **鼠标左键释放**。若 `dword_62123174 & 2`（当前有 Capture）则清 bit1 并 |
| `Iks2DGrp` | `0x62094A10` | 930 | `sub_62094A10` | **列表/滚动列表控件的逐帧推进与条目布局**（B002 里第二复杂的一个，与 `0x62090EC0` 是兄弟实现）。 |
| `Iks2DGrp` | `0x620950C0` | 1412 | `sub_620950C0` | **把「控件当前视觉状态」合成为一条 40 字节的绘制条目**（本批最大、最像业务的一个）。 |
| `IksSnd` | `0x62042D70` | 536 | `sub_62042D70` | 单个 wave 对象（0x134 B，内含嵌入的 `DSBUFFERDESC`）每帧一次的泵：先判断本轮能否喂数据（流式用 `WaitForSingleObject`／`IDirectSoundBuffer::GetStatus`，非流式用 `WaitForMultipleObjects` 等它注册的通知事件），再按 `flags & 0x7F000000` 的 3 个播放状态分派 `0x1000000`(喂数据/解码) / `0x2000000`(转 `0x4000000`) / `0x4000000`(释放缓冲 + **向宿主窗口 PostMessage(0x4853, waveHandle)**)。 |


## timer

**计时器** — CMMTimer / 时钟 / 帧计时

总 58 个函数（business 33，待命名 6，仍黑盒 0）

> 另有 25 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00416620` | 59 | `sub_416620` | 调用 ResetEvent, SetEvent, WaitForSingleObject；虚表槽 off_004D415C[0x24]；无内部调用者（入口/回调/导出） |
| `GA_chs_window` | `0x00425F10` | 135 | `sub_425F10` | 调用 ?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z, ?GetEventHandle@CMMTimer@@QAEPAXPAX@Z, ?SetTimerEvent@CMMTimer@@QAEPAXKH@Z, WaitForSingleObject；调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00426650` | 108 | `sub_426650` | 调用 WaitForSingleObject, GetActiveWindow（事件/同步对象操作）；调用 2 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x004294E0` | 228 | `sub_4294E0` | 调用 ?Move@CGMan@@QAEHPAXJJI@Z, WaitForSingleObject；调用 1 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00429880` | 174 | `sub_429880` | 调用 ?CloseGObj@CGMan@@QAEXPAX@Z, ?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z, ?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z, WaitForSingleObject；调用 1 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00429B20` | 267 | `sub_429B20` | 调用 ?GetRect@CGMan@@QAEHPAXPAUtagRECT@@@Z, ?Move@CGMan@@QAEHPAXJJI@Z, ?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z, WaitForSingleObject；调用 1 个内部函数；被 1 处调用 |
| `IksBase` | `0x6200C3E0` | 195 | `??0CMMTimer@@QAE@XZ` | 构造。先分配 1 字节占位标记（`sub_6200DBE0(1)`），按全局引用计数 `dword_6202B2E0` 懒创建**全局单例定时器核心**（`sub_6200DBE0(0x54)` + `sub_6200B720` 初始化，存 `dword_6203066C`）；若该核心尚未运行则 `sub_6200BAF0` 启动其工作线程。 |
| `IksBase` | `0x6200C4B0` | 205 | `??0CMMTimer@@QAE@ABV0@@Z` | 拷贝构造。复制 `m_nLastError`，再分配一个 1 字节标记，同样按 `dword_6202B2E0` 引用计数懒创建/复用全局核心。 |
| `IksBase` | `0x6200C580` | 17 | `??4CMMTimer@@QAEAAV0@ABV0@@Z` | 赋值。仅当非自赋值时复制 `m_nLastError`（`+0` 一个 dword），**不触碰核心指针**。 |
| `IksBase` | `0x6200C5A0` | 81 | `??1CMMTimer@@QAE@XZ` | 析构。`InterlockedDecrement(dword_6202B2E0)` 归零时 → `sub_6200B940`（清理全局核心：停表/关线程/清事件表/删临界区）→ 池释放核心 → `dword_6203066C = 0`；随后池释放本对象的 1 字节标记。 |
| `IksBase` | `0x6200C600` | 59 | `?SetTimerEvent@CMMTimer@@QAEPAXPAUHWND__@@IIJKH@Z` | CMMTimer::SetTimerEvent |
| `IksBase` | `0x6200C640` | 39 | `?SetTimerEvent@CMMTimer@@QAEPAXKH@Z` | CMMTimer::SetTimerEvent |
| `IksBase` | `0x6200C670` | 51 | `?ResetEventTime@CMMTimer@@QAEHPAXK@Z` | CMMTimer::ResetEventTime |
| `IksBase` | `0x6200C6B0` | 46 | `?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z` | CMMTimer::DeleteTimerEvent |
| `IksBase` | `0x6200C6E0` | 25 | `?ForceSignalEvent@CMMTimer@@QAEXPAX@Z` | CMMTimer::ForceSignalEvent |
| `IksBase` | `0x6200C700` | 34 | `?GetEventHandle@CMMTimer@@QAEPAXPAX@Z` | CMMTimer::GetEventHandle |
| `IksBase` | `0x6200CDD0` | 9 | `?SetLastError@CMMTimer@@AAEXK@Z` | `*this = a2`（错误码存对象 `+0`）。 |
| `IksBase` | `0x6200CDE0` | 7 | `?ResetLastError@CMMTimer@@AAEXXZ` | `*this = 0`。 |
| `IksBase` | `0x6200CDF0` | 3 | `?GetLastError@CMMTimer@@QBEKXZ` | `return *this`。 |
| `IksBase` | `0x6200CE80` | 14 | `?Is@CTimeCounter@@ABEKK@Z` | `return a2 & ms_dwState` —— 位标志查询。 |
| `IksBase` | `0x6200CE90` | 21 | `?Set@CTimeCounter@@AAEXK@Z` | `ms_dwState |= a2`。 |
| `IksBase` | `0x6200CEB0` | 23 | `?Reset@CTimeCounter@@AAEXK@Z` | `ms_dwState &= ~a2`。 |
| `IksBase` | `0x6200D140` | 6 | `?Start@CTimeCounter@@QAEXXZ` | 虚转发 → `(*(**this))(*this)`，即槽 `+0x00`。 |
| `IksBase` | `0x6200D150` | 7 | `?Reset@CTimeCounter@@QAEXXZ` | 虚转发 → 槽 `+0x04`。 |
| `IksBase` | `0x6200D160` | 7 | `?Stop@CTimeCounter@@QAEXXZ` | 虚转发 → 槽 `+0x08`。 |
| `IksBase` | `0x6200D170` | 7 | `?GetTime@CTimeCounter@@QAEMXZ` | 虚转发 → 槽 `+0x0C`。 |
| `IksBase` | `0x6200D180` | 7 | `?GetElapsedTime@CTimeCounter@@QAEMXZ` | 虚转发 → 槽 `+0x10`。 |
| `IksBase` | `0x6200D190` | 7 | `?GetAbsoluteTime@CTimeCounter@@QAEMXZ` | 虚转发 → 槽 `+0x14`。 |
| `IksBase` | `0x6200D1A0` | 4 | `?GetTimerType@CTimeCounter@@QBE?AW4CTIMECOUNTER_TYPE@@XZ` | 返回 `this[1]`（定时器类型）。 |
| `IksBase` | `0x6200D1B0` | 27 | `?SetDefaultTimerType@CTimeCounter@@SAHW4CTIMECOUNTER_TYPE@@@Z` | 设全局默认类型。`ms_DefaultType = a1`；若传入哨兵 `0x7FFFFFFF` 则强制为 `1`（= timeGetTime 后端）。 |
| `IksBase` | `0x6200D770` | 27 | `??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z` | 构造。`*this = CreateTimer(a2)` —— 把定时器类型枚举直接转成内部 `CTimer` 实现对象指针。 |
| `IksBase` | `0x6200D790` | 10 | `??1CTimeCounter@@QAE@XZ` | 析构。`sub_6200DC70(*this)` —— 池释放内部 `CTimer` 对象。 |
| `IksBase` | `0x6200D7A0` | 283 | `?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z` | **按类型创建计时器实现，含单核绑核优化**。①`GetSystemInfo`，若多核则 `GetProcessAffinityMask` 取首个可用 CPU 并 `SetThreadAffinityMask` 绑核；②解析 `a2`（`0x7FFFFFFF` 哨兵 → 用 `ms_DefaultType`）；③查 `ms_dwState & 1` 全局开关；④按 `this[1]` 选后端：`1` → `sub_6200D5B0`（timeGetTime 版，`0x20` 字节）、`0` → `sub_6200D390`（QPC 版，`0x20` 字节）。 |


## archive

**资源容器** — pak / iidx / Z0 压缩 / 索引表

总 51 个函数（business 30，待命名 5，仍黑盒 0）

> 另有 21 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x0041B570` | 316 | `sub_41B570` | **完整伪 C 已读出，是"改成 .tmp 扩展名后写文件"的存档/导出函数**： |
| `Iks2DGrp` | `0x620B949A` | 821 | `sub_620B949A` | 见 §2。动态加载 `d3dxof.dll` → `DirectXFileCreate`，失败转 `0x80070000|err`。 |
| `Iks2DGrp` | `0x620BA023` | 820 | `sub_620BA023` | 与 `0x620B949A` 同构（同栈布局 `TempFileName=-228h`/`Buffer=-124h`， |
| `IksBase` | `0x62001000` | 38 | `??0CIdxRead@@QAE@XZ` | 默认构造。清 `+4`..`+0x18` 六个 dword，装 vftable，**调用 `InstallIPFProc()` 注册 IPF 的 MMIO IOProc**。 |
| `IksBase` | `0x620010B0` | 489 | `??0CIdxRead@@QAE@ABV0@@Z` | 深拷贝构造。复制 `+4`/`+8`/`+0xC`；`+0x18` 用 **`CMem` 拷贝构造（共享引用计数）**；`+0x10`/`+0x14` 两个 vector 各自 `sub_6200DBE0(n*size)` 深拷贝元素。 |
| `IksBase` | `0x620012A0` | 569 | `??4CIdxRead@@QAEAAV0@ABV0@@Z` | 赋值。与拷贝构造同构，先释放自身资源再逐项复制。 |
| `IksBase` | `0x620014E0` | 122 | `??1CIdxRead@@UAE@XZ` | 析构。重装 vftable → **`UnInstallIPFProc()`** → 虚调用释放 `+0x18` 的 `CMem`（`(**v2)(v2,1)`）→ 释放 `+0x10`、`+0x14` 两个 vector（先 `sub_6200DC70(begin)` 再释放头结构）。 |
| `IksBase` | `0x62001560` | 2315 | `?Open@CIdxRead@@QAEHPBD@Z` | **IPF 索引文件总解析器**。读取索引文件全文，用 `sub_62001EB0` 逐行切字段、`sub_62001E70` 算哈希，填充 `+0x10`/`+0x14` 两个 vector 与 `+0x18` 的 `CMem`。 |
| `IksBase` | `0x620022B0` | 398 | `?OpenFinalized@CIdxRead@@IAEHABVCMem@@@Z` | 从已解压到 `CMem` 的索引数据**直接构建**两个 vector（不经过文本解析）。按 `CMem` 内数据的布局：先读计数 `v4`，建 8 字节元素的表 A，再读计数 `v19`，建 24 字节元素的表 B。 |
| `IksBase` | `0x62002440` | 131 | `?Close@CIdxRead@@QAEXXZ` | 关闭。若 `bit0` 置位：虚删除 `+0x18` 的 `CMem` → 释放两个 vector → 最后清 `bit0`/`bit1`、`+0x0C`、`+4`。 |
| `IksBase` | `0x620024D0` | 239 | `?OpenSection@CIdxRead@@QBEHPBD@Z` | 定位到命名节。用**同一套自研哈希**（`v5 = c + (v5<<8)`，超 23 位模 `0xFFF9D7`）算节名键，再在 `+0x14` 的 vector 中二分/线性查找，命中则记入 `+0x0C` 并置 `bit1`。 |
| `IksBase` | `0x620025C0` | 230 | `?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z` | 按下标取字符串（内部实现）。先查 `+0x14` 表 A 拿偏移，再在 `+0x18` 的 `CMem` 数据里定位字符串。 |
| `IksBase` | `0x620026B0` | 111 | `?GetStrFromIdx@CIdxRead@@QBEHHPADK@Z` | 按下标取串并拷贝到调用者缓冲。带 `IsBadWritePtr` 与容量校验。 |
| `IksBase` | `0x62002720` | 271 | `?impl_GetStrFromKey@CIdxRead@@IBEPBDPBDPAK@Z` | 按字符串键查（内部实现）。**用自研哈希 `sub_62001E70(a2) | 0x80000000` 作为比较键**，在 `+0x10` 表 A 中查找。 |
| `IksBase` | `0x62002830` | 111 | `?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z` | 按键取串并拷到缓冲，同 `620026B0` 结构。 |
| `IksBase` | `0x620028A0` | 109 | `?GetIntFromIdx@CIdxRead@@QBEHH@Z` | 按下标取整数。取到字符串后 `strtol(..., 0)`（自动识别 0x 十六进制/0 八进制/十进制）；溢出时（`0x7FFFFFFF` 且 `errno==34`/`ERANGE`）改用 `strtoul`。 |
| `IksBase` | `0x62002910` | 109 | `?GetIntFromKey@CIdxRead@@QBEHPBD@Z` | 按键取整数，逻辑与 `GetIntFromIdx` 相同。 |
| `IksBase` | `0x62003170` | 12 | `?Is@CIdxRead@@IBEKK@Z` | `return a2 & (this+8)` —— 位域查询。 |
| `IksBase` | `0x62003180` | 15 | `?Set@CIdxRead@@IBEXK@Z` | `*(this+8) |= a2`。 |
| `IksBase` | `0x620031C0` | 17 | `?Reset@CIdxRead@@IBEXK@Z` | `*(this+8) &= ~a2`。 |
| `IksBase` | `0x620031E0` | 10 | `?SetLastError@CIdxRead@@IBEXK@Z` | `*(this+4) = a2`。 |
| `IksBase` | `0x62003200` | 8 | `?ResetLastError@CIdxRead@@IBEXXZ` | `*(this+4) = 0`。 |
| `IksBase` | `0x62003210` | 4 | `?GetLastError@CIdxRead@@QBEKXZ` | `return *(this+4)`。 |
| `IksBase` | `0x62003220` | 18 | `?CloseSection@CIdxRead@@QBEXXZ` | 关闭当前节：清 `bit1` 与 `+0x0C`。 |
| `IksBase` | `0x62003240` | 28 | `?GetStrFromIdx@CIdxRead@@QBEPBDH@Z` | 直接返回内部指针（不拷贝，不校验）。 |
| `IksBase` | `0x620034A0` | 28 | `?GetStrFromKey@CIdxRead@@QBEPBDPBD@Z` | 直接返回内部指针，转调 `impl_GetStrFromKey`。 |
| `IksBase` | `0x620052B0` | 378 | `sub_620052B0` | 打开 IPF 文件，读 8 字节头，**校验 FOURCC 是否为 `"IPF "`**，然后把 `12 * count` 字节的文件表读入 vector。 |
| `IksBase` | `0x620059E0` | 55 | `sub_620059E0` | 极简文件打开封装，句柄存 `this[1]`。 |
| `IksBase` | `0x6200A4B0` | 116 | `?Open@CLog@@AAEJPBD@Z` | 打开日志文件。取 EXE 目录（`GetModuleFileNameA`）拼上文件名，`CreateFileA` 创建/截断，成功后 `SetEndOfFile` 清空。 |
| `IksBase` | `0x6200A620` | 86 | `?Logging@CLog@@QAEJPBD@Z` | 写日志。若句柄无效则先尝试 `CLog::Open(appstate.log)`；然后格式化并写。 |


## anim

**序列帧动画** — .rat / .tan 帧序列 / SetEffect / 闪烁与倒三角

总 12 个函数（business 12，待命名 0，仍黑盒 0）

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `Iks3DGrp` | `0x10001E20` | 22 | `??4CMObjMgr@@QAEAAV0@ABV0@@Z` | 编译器生成的成员级拷贝：`rep movsd` 复制 **5 个 dword（20 B）**。 |
| `Iks3DGrp` | `0x10001E70` | 22 | `??4CFlare@@QAEAAV0@ABV0@@Z` | 同上，`rep movsd` 复制 **0x10 个 dword（64 B）**。 |
| `Iks3DGrp` | `0x10008F60` | 86 | `?GetFrameIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@PBD@Z` | 按**帧名**查模型内帧索引；句柄无效/无此帧统一返回 `dword_10071108`（初值 `0xFFFFFFFF` = -1）。 |
| `Iks3DGrp` | `0x10008FC0` | 86 | `?GetParentFrameIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@K@Z` | 取某帧的父帧索引，失败返回 -1。 |
| `Iks3DGrp` | `0x10009020` | 91 | `?GetFrameWorldMatrix@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@KAAVMatrix@XMath@@@Z` | 取帧的世界矩阵写入调用者的 `XMath::Matrix&`。 |
| `Iks3DGrp` | `0x10009080` | 91 | `?GetFrameLocalMatrix@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@KAAVMatrix@XMath@@@Z` | 取帧的局部矩阵。 |
| `Iks3DGrp` | `0x10009430` | 84 | `?GetAnimationIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@PBD@Z` | 按**动画名**查动画索引，失败返回 -1。 |
| `Iks3DGrp` | `0x100095A0` | 86 | `?UpdateEffect@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@M@Z` | 把 `dt` 推进给特效/模型对象；**成功返回 0，失败返回 -1**（与上面几个取索引的函数返回值语义相反）。 |
| `Iks3DGrp` | `0x10015F40` | 407 | `??0CEffect@@QAE@AAVCMScene@@@Z` | `CEffect` 构造函数。把场景指针存 `+0`；`[+0x10, +0x114)` 共 `0x41` 个 dword 清零； |
| `Iks3DGrp` | `0x100160E0` | 156 | `??1CEffect@@QAE@XZ` | 先 `CEffect::Release()`，再依次释放 `+4`（map 节点，先 `sub_10016180` 清内容再 `free`）、 |
| `IksApp` | `0x620E13C0` | 22 | `??4tagAppCreateState@@QAEAAU0@ABU0@@Z` | ```asm |
| `IksApp` | `0x620E1D10` | 22 | `??4tagD3DAppCreateState@@QAEAAU0@ABU0@@Z` | 与上者**唯一差别是计数器**： |


## config

**配置** — tbl 配置表 / ini / 分辨率 / 音量设置

总 23 个函数（business 3，待命名 3，仍黑盒 0）

> 另有 20 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `GA_chs_window` | `0x00410660` | 969 | `sub_410660` | 大型函数；调用 ??0CIdxRead@@QAE@ABV0@@Z, ??0CIdxRead@@QAE@XZ, ??0CMem@@QAE@XZ, ??1CIdxRead@@UAE@XZ；涉及配置表（`%s%stbi_%02d.tbl`）；调用 3 个内部函数；被 1 处调用 |
| `GA_chs_window` | `0x00416760` | 2442 | `sub_416760` | 大型函数；调用 ??0CGMan@@QAE@XZ, ?CreatePrimeObj@CGMan@@QAEPAXKW4_D3DPRIMITIVETYPE@@K@Z, ?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z, ?OpenGObj@CGMan@@QAEPAXPBDH@Z；虚表槽 off_004D415C[0x04]；涉及配置表（`PATH32`）；调用 5 个内部函数；无内部调用者（入口/回调/导出） |
| `IksBase` | `0x6200A530` | 67 | `sub_6200A530` | **完整伪 C 已读出，是"取模块路径并截断到目录"的工具函数**： |


## save_load

**存档** — GAP0 / GAS1 / GameData / 快照 / 精确恢复

总 2 个函数（business 1，待命名 0，仍黑盒 0）

> 另有 1 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
| `IksBase` | `0x62007550` | 357 | `?LoadToCMem@@YAKPBDPAVCMem@@@Z` | **把一个文件整个装进 `CMem`，若首字节是 `'Z'` 则当作 zlib 流解压后再装**。走 Win32 MMIO 而非裸 `CreateFile`：`mmioOpenA` → 先发 `MMIOM_` 私有消息 `0x8001`（若归档缓存里已有该成员则直接拷贝、跳过读盘）→ `mmioSeek` 取长度 → `CMem::Alloc` 分配 → `mmioRead` 读满 → 判 `'Z'` 决定是否 `ZUncompressMem2CMem` → 结果覆盖到出参 `CMem`。 |


## crt

**运行库** — CRT / STL / 编译器生成（不移植）

总 5430 个函数（business 0，待命名 0，仍黑盒 0）

> 另有 5430 个库/跳板函数已跳过。

| 模块 | VA | 大小 | 现名 | 摘要 |
|---|---|---:|---|---|
