# Iks2DGrp — 函数摘要（Stage 1-A 基线）

> 自动生成：每个函数一句话。`certain`=有符号名可直接读，`evidence`=有字符串/虚表线索，`opaque`=待 Stage 1-B 深挖。

## 置信度分布

| 置信度 | 数量 |
|---|---:|
| `thunk` | 243 |
| `verified` | 1276 |
| `certain` | 29 |
| `library` | 1297 |
| `evidence` | 91 |
| `opaque` | 9 |

## 函数摘要

| VA | 大小 | 现名 | 摘要 | 置信 |
|---|---:|---|---|---|
| `0x62081000` | 5 | `sub_62081000` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62081010` | 16 | `sub_62081010` | `dword_62123080 = 6 * dword_62123084`；是 `sub_62081000` thunk 的实际目标，把光标槽位数换算成 D3D8 顶点缓冲字节数。 | verified |
| `0x62081020` | 39 | `??0CD3DCursor@@QAE@XZ` | CD3DCursor 构造函数 | certain |
| `0x62081050` | 101 | `??1CD3DCursor@@QAE@XZ` | CD3DCursor 析构函数 | certain |
| `0x620810C0` | 589 | `?SetCursor@CD3DCursor@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@PBD@Z` | CD3DCursor::SetCursor | certain |
| `0x62081310` | 177 | `?SetCursorPos@CD3DCursor@@QAEXABUtagPOINT@@@Z` | CD3DCursor::SetCursorPos | certain |
| `0x620813D0` | 73 | `?Update@CD3DCursor@@QAEJM@Z` | CD3DCursor::Update | certain |
| `0x62081420` | 42 | `?Render@CD3DCursor@@QAEJXZ` | CD3DCursor::Render | certain |
| `0x62081450` | 88 | `?Show@CD3DCursor@@QAEXH@Z` | CD3DCursor::Show | certain |
| `0x620814B0` | 33 | `?ValidateDevice@CD3DCursor@@QAEJPAUIDirect3DDevice8@@@Z` | CD3DCursor::ValidateDevice | certain |
| `0x620814E0` | 23 | `?InvalidateDevice@CD3DCursor@@QAEJXZ` | CD3DCursor::InvalidateDevice | certain |
| `0x62081500` | 98 | `?FilpToGDICursor@CD3DCursor@@QAEJH@Z` | CD3DCursor::FilpToGDICursor | certain |
| `0x62081570` | 44 | `unknown_libname_1` | [库] CRT/STL 运行库代码（44B） | library |
| `0x620815A0` | 1 | `nullsub_15` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620815B0` | 5 | `sub_620815B0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620815C0` | 16 | `sub_620815C0` | `dword_62123084 = sub_620AB422(0x1C4)` —— 以 452(0x1C4) 字节分配光标数据块；是 `sub_620815B0` thunk 的目标。 | verified |
| `0x620815D0` | 14 | `?Is@CD3DCursor@@AAEKK@Z` | CD3DCursor::Is | certain |
| `0x620815E0` | 21 | `?Set@CD3DCursor@@AAEXK@Z` | CD3DCursor::Set | certain |
| `0x62081600` | 23 | `?Reset@CD3DCursor@@AAEXK@Z` | CD3DCursor::Reset | certain |
| `0x62081620` | 13 | `??4CD3DCursor@@QAEAAV0@ABV0@@Z` | CD3DCursor 赋值运算符 | certain |
| `0x62081630` | 70 | `??0CDShow@@QAE@XZ` | **本作 CDShow 构造函数**（剧本文本显示器）：把 `+0`、`+4`、`+32..+60`（9 个 dword）、 | verified |
| `0x62081680` | 8 | `??1CDShow@@QAE@XZ` | ```c | verified |
| `0x62081690` | 291 | `?Release_impl@CDShow@@AAEXH@Z` | CDShow 的统一资源释放：可选恢复父窗口尺寸 → 逐个 COM 接口 Release 并置空 → `sub_62083440` 拆掉滤镜链表 → 关两个 HANDLE（线程+事件）→ 若文件被伪装(flag 0x20)则再 `CamouflageFile(...,1)` 还原 → 清 0x10/0x20 标志。 | verified |
| `0x620817C0` | 34 | `?SetParentState@CDShow@@QAEKPAUHWND__@@@Z` | 记录父 HWND 到 `+0x20`；若 `a2==NULL` 则写错误码 `0x510B0000`(1359678208) 并返回 -1。 | verified |
| `0x620817F0` | 802 | `?Load@CDShow@@QAEHPBD@Z` | 载入并初始化全屏影片：建 `IGraphBuilder`(CLSID `0E436EBB-524F-11CE-9F53-0020AF0BA770` = Filter Graph Manager)，依次 QueryInterface 出 `IMediaControl/IMediaEvent/IVideoWindow/IBasicAudio`（IID 见证据），**若扩展名 == `.pak` 则先"伪装解密"文件**，`MultiByteToWideChar` 后 `RenderFile`，把视频窗绑到父 HWND、设 `18502` 窗口样式、起 `MovieWork` 工作线程。 | verified |
| `0x62081B20` | 14 | `?RcWidth@CDShow@@AAEHABUtagRECT@@@Z` | `return rc->right - rc->left;` | verified |
| `0x62081B30` | 15 | `?RcHeight@CDShow@@AAEHABUtagRECT@@@Z` | `return rc->bottom - rc->top;` | verified |
| `0x62081B40` | 9 | `?SetLastError@CDShow@@AAEXK@Z` | `*(DWORD*)this = a2;` 写对象内错误码字段 `+0x00`。 | verified |
| `0x62081B50` | 7 | `?ResetLastError@CDShow@@AAEXXZ` | `*(_DWORD *)this = 0;` —— 错误码清零。**`AAE`** = private、`__thiscall`。 | verified |
| `0x62081B60` | 12 | `?Is@CDShow@@AAEKK@Z` | `return a2 & *(this+1);` —— 测试 flags `+0x04` 的位。 | verified |
| `0x62081B70` | 15 | `?Set@CDShow@@AAEXK@Z` | `*(this+1) |= a2;` 置 flags 位。 | verified |
| `0x62081B80` | 17 | `?Reset@CDShow@@AAEXK@Z` | `*(this+1) &= ~a2;` 清 flags 位。 | verified |
| `0x62081BA0` | 8 | `?Release@CDShow@@QAEXXZ` | `CDShow::Release_impl(this, 1);` —— **公开的 `Release` 是 `Release_impl(this, 1)` 的薄封装**。 | verified |
| `0x62081BB0` | 3 | `?GetLastError@CDShow@@QAEKXZ` | `return *(_DWORD *)this;` —— 返回 `+0x00` 的错误码。 | verified |
| `0x62081BC0` | 10 | `?GetMovieLoaded@CDShow@@QAEHXZ` | `return (flags >> 4) & 1;` —— 查询"影片已载入"位 0x10。 | verified |
| `0x62081BD0` | 123 | `?Play@CDShow@@QAEHHJ@Z` | 播放：`IVideoWindow::put_AutoShow(-1)`? 先经 `IMediaPosition`(IID `56A868B3`) 取接口设 `put_CurrentPosition(a3)`（跳转起点），再 `IMediaControl::Run()`，成功则清 flags 0x02。返回 1/0。 | verified |
| `0x62081C50` | 32 | `?Pause@CDShow@@QAEHXZ` | 清错误码后，若 `IMediaControl` 存在则调其 vtable `+32`（Pause），HRESULT>=0 返回真。 | verified |
| `0x62081C70` | 103 | `?Stop@CDShow@@QAEHXZ` | 停播：`IMediaControl::Stop(vt+36)` → 经 `IMediaPosition`? 把时间基准 `+0x148/+0x148+4` 回写、经 `IBasicAudio`/视频窗 `+56` 恢复、`IVideoWindow::put_Visible(-1)`(vt+76)，成功返回 1。 | verified |
| `0x62081CE0` | 27 | `?Abort@CDShow@@QAEHXZ` | 清错误码；若媒体控件存在则 `EndMovie()` 彻底终止，返回 1。 | verified |
| `0x62081D00` | 66 | `?EndMovie@CDShow@@AAEXXZ` | 优雅关线程：`SetEvent(stopEvent)` → `WaitForSingleObject(thread,1000ms)` → `CloseHandle(thread)` → `ResetEvent` → `Release_impl(0)`。 | verified |
| `0x62081D50` | 274 | `?MovieWork@CDShow@@CGKPAV1@@Z` | `_beginthreadex` 的线程函数：经 `IMediaEvent::GetEventHandle`(vt+28) 取事件句柄，与 stopEvent 组成 `WaitForMultipleObjects(2,...)`；循环 `IMediaEvent::GetEvent`(vt+32) 取 `(code,p1,p2)`，`FreeEventParams`(vt+48)，当事件码 ∈ {1,2,3,6,0x15}（EC_COMPLETE=1 / EC_USERABORT=2 / EC_ERRORABORT=3 / EC_DEVICE_LOST=0x1F? / 0x15=EC_STATE_CHANGE…）置结束标志，跳出后 `PostMessageA(hwndParent, 0x4846, 1, 0)`。 | verified |
| `0x62081E90` | 391 | `?CamouflageFile@CDShow@@AAEHPADH@Z` | 游戏自有**文件伪装/去伪装**（不是加密算法）：读写整个文件，用文件内 `+0x400` 处的 256 个 DWORD 作为 key 流，对前 256 个 DWORD 做 XOR 后再回写；同时保留/恢复 `FILETIME` 与文件属性（去掉/加上只读位）。 | verified |
| `0x62082020` | 3926 | `sub_62082020` | 手工搭建 DirectShow 滤镜图（**不用** `RenderFile` 自动搭）：`IGraphBuilder` → AddFilter(`MPEG-I Stream Splitter`) → AddFilter(`MPEG Video Decoder`) → AddFilter(`MPEG Audio Decoder`) → AddFilter(`Video Renderer`) → AddFilter(`Default DirectSound Device`) → 用 `sub_62082F80` 逐对 `Connect`（枚举 pin 匹配 16 字节 GUID 再 `IGraphBuilder::Connect`）。失败路径用 `sub_62083440` 回滚已加滤镜。 | verified |
| `0x62082F80` | 57 | `sub_62082F80` | `pPin = FindPinOnFilter(a6, &guid, 1); hr = Connect(graph, a1, pPin, a7);` 然后 Release pin。即"在 src 滤镜上找指定类型的输出 pin，连到 dst 滤镜的输入 pin"。 | verified |
| `0x62082FC0` | 171 | `sub_62082FC0` | `IBaseFilter::EnumPins(vt+40)` → `IEnumPins::Next(1,&pin,0)`(vt+12) 循环 → `IPin::QueryId`? 取 16 字节 GUID(`vt+36`) → 与目标 `a2` 比 → 命中则 `sub_62083070(pin, a2)`（再做一次 memcmp 确认）；返回 pin 或 NULL。 | verified |
| `0x62083070` | 116 | `sub_62083070` | 在枚举器里 `memcmp(entry, target, 0x10)` 找 16 字节匹配项；找到返回 TRUE。 | verified |
| `0x620830F0` | 186 | `sub_620830F0` | 枚举目标滤镜的 pin，对每个 pin 检查其"已连接的对端滤镜"为空（`vt+36` 返回 0）后调用 `a1->Connect(pin)`(`vt+44`)，HRESULT>=0 即成功；初始返回值 `0x80004005`(E_FAIL)。 | verified |
| `0x620831B0` | 654 | `sub_620831B0` | 清空块链表：循环把剩余元素交还（`vt+16`）、释放块头、按 1024 元素块把 4 个游标回退，直到 `count==0`；随后把 `[+0x10..+0x24]` 全部归零。 | verified |
| `0x62083440` | 684 | `sub_62083440` | 遍历容器取第 3 槽（`vt+20`）作枚举器，逐个 `vt+16` 释放元素，然后逐块 `free`；用于 `Release_impl` 收尾与 `sub_62082020` 失败回滚（**COM 引用计数成对释放**）。 | verified |
| `0x620836F0` | 48 | `sub_620836F0` | 就地构造：写 `*(BYTE*)this = flag`，`this[1..11] = 0`（12 个 DWORD 清零）。 | verified |
| `0x62083720` | 162 | `sub_62083720` | 析构：同 `sub_620831B0` 的清空逻辑（按 1024 元素/4096 字节块回退并释放块），最后全零。 | verified |
| `0x620837D0` | 42 | `sub_620837D0` | 把游标 `this[5..8]` 拷进 4 DWORD 结构（迭代器快照）。 | verified |
| `0x62083800` | 754 | `sub_62083800` | 尾部插入一个元素：必要时按 2 倍扩容块指针表（`sub_620841E0`），新块 4096 字节（`sub_6209E7B0(0x1000)`），元素指针 +4；`count(+0x2C)++`。 | verified |
| `0x62083B00` | 311 | `sub_62083B00` | 尾部弹出：游标回退 4、`count--`，必要时释放空块并把块指针回退。 | verified |
| `0x62083C40` | 666 | `sub_62083C40` | 把一个块链表区间接到另一个上（`std::list::splice` 语义）：先算两段距离（`>>2` + 0x3FFFFF<<10 的跨块换算），再按方向逐元素搬或整块搬接头，然后从源裁剪掉对应数量。 | verified |
| `0x62083F00` | 345 | `sub_62083F00` | 申请并挂入一个新 4096 字节块（空表时同时建 2 槽块指针表），更新 4 个游标。 | verified |
| `0x62084060` | 142 | `sub_62084060` | 迭代器退到上一块（块指针 -4，取新块基址，置 `base/base+4096/cursor=base+4096`）。 | verified |
| `0x620840F0` | 115 | `sub_620840F0` | 迭代器进到下一块（块指针 +4，`base=*p; end=base+4096; cursor=base`）。 | verified |
| `0x62084170` | 98 | `sub_62084170` | 迭代器前进 `a3` 个元素（跨块时用 `(v7>>10)` 换算块号），结果写回 4 DWORD。 | verified |
| `0x620841E0` | 102 | `sub_620841E0` | 块指针表扩容到 `a2` 槽：新表 `sub_6209E7B0(4*a2)`，把旧表内容搬到新表**中部**（`+4*(a2>>2)`），释放旧表，返回新表基址。 | verified |
| `0x62084250` | 16 | `sub_62084250` | 4 DWORD 迭代器清零。 | verified |
| `0x62084260` | 34 | `sub_62084260` | 按块指针 `a3` 和基址 `a2` 设置迭代器：`[0]=*a3, [1]=*a3+4096, [2]=a2, [3]=a3`。 | verified |
| `0x62084290` | 101 | `sub_62084290` | 迭代器按 `a2` 个元素平移（含负数修正 `-(1023-result)>>10`），更新 4 DWORD。 | verified |
| `0x62084300` | 25 | `sub_62084300` | 对一个 COM 风格指针槽做 Release（`vtable[+8]`）并把槽清零，槽为空则直接返回。 | verified |
| `0x62084320` | 17 | `sub_62084320` | 单 dword 浅拷贝（若目标非空则 `*a1 = *a2`），返回目标指针。 | verified |
| `0x62084340` | 51 | `sub_62084340` | 定长节点池的 bump 游标后移一格：`[2]+=4`；跨过块尾（`[2]==[1]`）时取下一块 | verified |
| `0x62084380` | 51 | `sub_62084380` | `0x62084340` 的镜像：游标前移，跨块边界时回退到上一块尾节点 | verified |
| `0x620843C0` | 395 | `sub_620843C0` | CGMan 构造函数体：清零 `+0..+0x10`、`+0xE4=-1`、`+0x14`，构造 `+28` 处的 `CIdxRead`； | verified |
| `0x62084550` | 234 | `sub_62084550` | 销毁容器 A：若树非空则按序 `sub_62086220`(递归释放子树) + `sub_6209E820`(free)； | verified |
| `0x62084640` | 575 | `sub_62084640` | CGMan 析构主体：Release `+12` 设备对象、free `+0` 缓冲、清 `this[16]`/`this[20]` 两棵树 | verified |
| `0x62084880` | 243 | `sub_62084880` | 与 `0x62084550` 同构，但作用于容器 B（`dword_621230A4` / `dword_621230A0`）， | verified |
| `0x62084980` | 369 | `sub_62084980` | **字体表（`FONT_COLOR`）装载 + 离屏 DC/字体创建** —— 文字绘制的初始化入口 | verified |
| `0x62084B00` | 333 | `sub_62084B00` | 设置当前 HFONT：`GetObjectType(h)!=6(OBJ_FONT)` 直接返回 0； | verified |
| `0x62084C50` | 231 | `sub_62084C50` | 字体记录相等判定：`+8` 相等 且 `strcmp(脸名@+48)`==0 且 `+20/+24/+28/+32/+36` 五个 dword | verified |
| `0x62084D40` | 337 | `sub_62084D40` | 往字体表插一条新记录：按描述建**两份** `CreateFontIndirectA`（第二份 `lfWidth*2, lfHeight*2`， | verified |
| `0x62084EA0` | 303 | `sub_62084EA0` | 切换"平滑字体"开关：若目标值≠当前值，就用当前字体记录重建一份描述去表里查/插， | verified |
| `0x62084FD0` | 56 | `sub_62084FD0` | 从 `CIdxRead` 的 `"FONT_COLOR"` 段按索引取颜色，`| 0xFF000000` 强制不透明； | verified |
| `0x62085010` | 63 | `sub_62085010` | 同上取色，但结果写进 `this[4]` 作为默认色，成功返回 1 / 段缺失返回 0。 | verified |
| `0x62085050` | 175 | `sub_62085050` | 取（或造）一个字形对象：若缓存项存在且尺寸匹配、且（有位图 或 高度匹配）→ 复位后返回 0； | verified |
| `0x62085100` | 338 | `sub_62085100` | 字形缓存未命中的慢路径：LRU 计数 `this[2]++`，到 **`0x3FD`(=1021)** 就 `sub_62085750(0)` 整体淘汰； | verified |
| `0x62085260` | 405 | `sub_62085260` | 字形真正落图： | verified |
| `0x62085400` | 280 | `sub_62085400` | 5 个下游：`sub_62086770`、`sub_62086E20`、`sub_62087760`、 | verified |
| `0x62085520` | 187 | `sub_62085520` | 3 个下游：`sub_62086770`、`sub_6208D2C0`。 | verified |
| `0x620855E0` | 153 | `sub_620855E0` | 遍历容器 B 统计"条目数 n"与"权重和 total"，返回 | verified |
| `0x62085680` | 197 | `sub_62085680` | 按条件淘汰容器 B 的节点：`node[7]!=0`（已绑纹理）且 `node[4]==-1`（非锁定）且 | verified |
| `0x62085750` | 70 | `sub_62085750` | 淘汰驱动：`a2!=0` → 无条件全清（`sub_62085680(this+76, -1)`）； | verified |
| `0x620857A0` | 191 | `sub_620857A0` | 设备失效（LostDevice）处理：Release `this[3]` 设备对象；遍历字形表， | verified |
| `0x62085860` | 159 | `sub_62085860` | 设备恢复（ResetDevice）：`a2==0` 返回 **`0xF1FFFFFF`**（-234881025）； | verified |
| `0x62085900` | 1 | `nullsub_1` | [跳板] 转发到目标函数（1B） | thunk |
| `0x62085910` | 86 | `sub_62085910` | 迭代器后移一位（处理右子树为空时沿父链上溯到非哨兵），并把**原节点**写到出参 `a2`。 | verified |
| `0x62085970` | 15 | `sub_62085970` | 若 `this[4]` 非空，调其 `vtable[+4](1)`（Release）——节点里那个 COM 指针的释放封装。 | verified |
| `0x62085980` | 14 | `sub_62085980` | 取容器 B 的首元素：`*a2 = *this[1]`（哨兵的头指针域）。`_Tree::begin()` 展开。 | verified |
| `0x62085990` | 14 | `sub_62085990` | 与 `0x62085980` **逐指令完全相同**，但用于容器 A（调用点不同，是另一个 `_Tree` 实例的 begin）。 | verified |
| `0x620859A0` | 1034 | `sub_620859A0` | 从容器 B（哨兵 `dword_621230A4`）删除节点 `a3` 并做标准红黑树再平衡 | verified |
| `0x62085DB0` | 67 | `sub_62085DB0` | 中序后继（只移动游标，不返回值）：`this[0]` 指向下一个节点，处理"右子树为空→沿父链上溯"。 | verified |
| `0x62085E00` | 22 | `sub_62085E00` | 写一个 `{指针; bool}` 的 8 B 结果结构（迭代器 + "是否新插入"标志），`_PairIt_bool` 式的返回封装。 | verified |
| `0x62085E20` | 1021 | `sub_62085E20` | 与 `0x620859A0` 同构的 `_Tree::erase`，但作用于容器 A（哨兵 `dword_621230AC`）， | verified |
| `0x62086220` | 59 | `sub_62086220` | 递归销毁容器 A 的一棵子树：先递归右子，再 `sub_6209E820` 释放本节点。 | verified |
| `0x62086260` | 614 | `sub_62086260` | 往容器 A 插节点（节点 0x64 B，`sub_62086C80` 拷值）并做 `_Tree` 插入再平衡； | verified |
| `0x620864D0` | 86 | `sub_620864D0` | `0x62085910` 对容器 A 的版本（哨兵 `dword_621230AC`），出旧节点、入后继。 | verified |
| `0x62086530` | 574 | `sub_62086530` | 往容器 B 插节点（节点 0x24 B，`sub_62086CA0` 拷值；键为 `node[3]`）并再平衡， | verified |
| `0x62086770` | 60 | `sub_62086770` | 在容器 B 上找**第一个键 ≥ \*a3** 的节点（`_Tree::lower_bound`）， | verified |
| `0x620867B0` | 67 | `sub_620867B0` | 递归销毁容器 B 的子树：先递归右子，再 `sub_62085970`（Release 节点里的 COM 指针）、 | verified |
| `0x62086800` | 82 | `sub_62086800` | 红黑树**左旋**：把 `a2` 的右子提上来、处理哨兵父指针与根指针。 | verified |
| `0x62086860` | 86 | `sub_62086860` | 红黑树**右旋**，`0x62086800` 的镜像（取左子 `*a2` 提上来）。 | verified |
| `0x620868C0` | 25 | `sub_620868C0` | 沿 `*a1` 一路走右子到哨兵，返回子树最大节点（`_Tree::_Max`）。 | verified |
| `0x620868E0` | 81 | `sub_620868E0` | 容器 A 的迭代器自增（含 `_Isnil` 判定与沿父链上溯），只更新 `*this` 不返回值。 | verified |
| `0x62086940` | 613 | `sub_62086940` | `std::_Tree::insert` 的完整实现：分配 0x24 字节节点、挂左/右/父指针、插入后按红黑树规则旋转+重着色（两处镜像分支 + 祖父节点提升）。 | verified |
| `0x62086BB0` | 27 | `sub_62086BB0` | `node = alloc(0x24); node->parent=a1; node->color=a2;`（节点分配器）。 | verified |
| `0x62086BD0` | 67 | `sub_62086BD0` | 中序后继：右子树非空则取最左，否则向上找"当前是父的左孩子"的祖先。 | verified |
| `0x62086C20` | 81 | `sub_62086C20` | 中序前驱：左子树非空则取最右，否则向上找"当前是父的右孩子"的祖先；`_Isnil` 时按 `_Myhead` 特判。 | verified |
| `0x62086C80` | 24 | `sub_62086C80` | `if (dst) memcpy(dst, src, 0x54);`（84 字节值类型拷贝蹦床）。 | verified |
| `0x62086CA0` | 24 | `sub_62086CA0` | `if (dst) memcpy(dst, src, 0x14);`（20 字节值类型拷贝蹦床，正是 `_Tree` 节点里的值段宽度）。 | verified |
| `0x62086CC0` | 30 | `sub_62086CC0` | 先调值析构 `sub_62085970`，再按 `a2&1` 决定是否 `free`。 | verified |
| `0x62086CE0` | 44 | `unknown_libname_2` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62086D10` | 5 | `sub_62086D10` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62086D20` | 16 | `sub_62086D20` | `dword_62123098 = sub_620AB422(452);` —— CRT `_initterm` 静态初始化项（经 `sub_62086D10` thunk），预分配 452 字节全局块。 | verified |
| `0x62086D40` | 177 | `sub_62086D40` | CGTexObj 构造：调基类 ctor `sub_6208C770`，初始化采样参数 `+0x98/+0x9C = 0x10001`（U/V 方向均为 WRAP+POINT）、`+0x108=1`、`+0xA8=CMem`、`+0x78/-1`、`+0x0C=-1`（D3D 纹理无效值），最后挂 vtable `&off_6210C3C0`。 | verified |
| `0x62086E00` | 30 | `sub_62086E00` | 设备基类的 scalar deleting destructor：`sub_62087020(this)`（析构体）， | verified |
| `0x62086E20` | 230 | `sub_62086E20` | CGTexObj 拷贝构造：拷 `+0x7C` 类型字、`+0x84` 起 0x26 字节（D3DX 采样状态结构）、`+0xAC` 透亮度、`+0xB0` CMem、`+0xC4`；`+0x80` 走虚函数 `vt+48` 做 AddRef 克隆。 | verified |
| `0x62086F10` | 260 | `sub_62086F10` | CGTexObj 赋值：逐字段拷 + `CMem::operator=` + `+0x80` 上的 `vt+4`(Release)/`vt+48`(Clone) 引用计数转移；自赋值提前返回。 | verified |
| `0x62087020` | 132 | `sub_62087020` | CGTexObj 析构：挂回 vtable、按需调 `sub_6208D2C0` 释放 D3D 纹理、清 `+0x08` 的 bit12(0x1000)、`vt+4` 释放 `+0x80`、`CMem::~CMem`(+0xB0)、最后基类 dtor `sub_6208CEC0`。 | verified |
| `0x620870B0` | 461 | `sub_620870B0` | 从文件载入纹理对象：`LoadToCMem` 读入内存 → **嗅探首 4 字节魔数**决定实例化哪个子类 → 调其 `vt+12` 的 Load(CMem, path) → 成功则清 flag 0x1000。 | verified |
| `0x62087280` | 167 | `sub_62087280` | 仅当 `+0x7C` 的 16 位类型字相同时，才把 `+0x84` 起 0x14 字节、CMem、`+0x20..+0x2C`、`+0xA8`、`+0xAC` 拷过去，并把 `+0x80` 的旧对象 Release 后 Clone；类型不同则**什么都不做**直接返回旧值。 | verified |
| `0x62087330` | 922 | `sub_62087330` | **动态字形点阵生成**：`GetGlyphOutlineA` 取字形轮廓黑盒 → `CMem::Alloc` 缓冲 → 在内存 DC 上用 `SelectObject`+`SetRect` 把字形画进 8bpp 位图 → 回填 `+0x84` 的度量（黑盒矩形/ABC 宽度）→ 调 `sub_620876D0` 选目标格式。 | verified |
| `0x620876D0` | 136 | `sub_620876D0` | 探测渲染目标格式决定上传用哪种 16 位格式：当前 backbuffer 是 `21`(D3DFMT_A8R8G8B8) 或 `22`(X8R8G8B8) 时不换；否则 `CheckDeviceFormat(26 = D3DFMT_A4R4G4B4)`，再不行 `29`(?)，都不支持返回 0。结果缓存进 `dword_621230B4`。 | verified |
| `0x62087760` | 217 | `sub_62087760` | 创建并填充 D3D 纹理：已在 `+0x80` 有对象则退出；调 `sub_6208D160` 探测、`sub_6208D360` 建纹理（传 `+0x70` 处的尺寸/格式），然后按 `+0xAC` 是否有值分派到 `sub_62087840`（纯拷贝）或 `sub_62087970`（带 alpha 测试），失败返回 `0x510F0202`。 | verified |
| `0x62087840` | 303 | `sub_62087840` | 32bpp→目标格式的行拷贝：源行距 `(srcPitch+3)&~3`，逐字节搬并**把 alpha 固定为 0xFF**（`HIBYTE(v17)=0xFF` 起步），每写一行走一次 `sub_6208EC60` 锁行/解锁。 | verified |
| `0x62087970` | 376 | `sub_62087970` | 同上但**保留 alpha 并按 `0x80` 阈值二值化**（`test v11(80h), *v12` 决定是否透明），另按 `+0xC0/+0x88` 计算源行数 `srcLen/width`。 | verified |
| `0x62087AF0` | 44 | `unknown_libname_3` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62087B20` | 5 | `sub_62087B20` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62087B30` | 16 | `sub_62087B30` | `dword_621230B0 = sub_620AB422(452);` —— 另一个 CRT 静态初始化项（经 `sub_62087B20` thunk 跳入）。 | verified |
| `0x62087B40` | 6 | `sub_62087B40` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62087B50` | 3 | `nullsub_16` | [跳板] 转发到目标函数（3B） | thunk |
| `0x62087B60` | 4 | `sub_62087B60` | `return this[28];`（即 `*(this+0x70)`）—— 极简 getter。 | verified |
| `0x62087B70` | 3 | `sub_62087B70` | [跳板] 转发到目标函数（3B） | thunk |
| `0x62087B80` | 96 | `sub_62087B80` | 扩容：`sub_6209E7B0` 分配新缓冲后调 `sub_62086E20` 搬数据，返回 `_WORD *`。 | verified |
| `0x62087BE0` | 6 | `sub_62087BE0` | **`return 16;`** —— 硬编码常量 16 的 getter（`D3DX8` 某能力/版本号）。 | verified |
| `0x62087BF0` | 6 | `__RTC_NumErrors` | **CRT 运行时检查函数**：`return 4;` —— RTC 错误码总数。 | verified |
| `0x62087C00` | 6 | `sub_62087C00` | `return 6;` —— 硬编码常量 getter。 | verified |
| `0x62087C10` | 6 | `sub_62087C10` | `return 2;` —— 硬编码常量 getter。 | verified |
| `0x62087C20` | 5 | `sub_62087C20` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62087C30` | 22 | `sub_62087C30` | 转发 `sub_6208DBA0(this)`，无额外参数。 | verified |
| `0x62087C50` | 41 | `sub_62087C50` | 返回 `__int16`，带 `a2` 索引参数 —— 从数组按索引取 16 位值。 | verified |
| `0x62087C80` | 112 | `sub_62087C80` | **文字图元刷出（glyph atlas 上传）** —— 由 `CGManItem` 虚表 `+0x34` 调用。 | verified |
| `0x62087CF0` | 78 | `sub_62087CF0` | 6 参数设备操作，主体转发 `sub_6208E2C0`（3 参数版本已在 `off_62110C4CC` 出现）。 | verified |
| `0x62087D40` | 38 | `sub_62087D40` | 转发 `sub_6208D580(this, a2)`。 | verified |
| `0x62087D70` | 58 | `sub_62087D70` | 4 参数，转发 `sub_6208E1E0`。 | verified |
| `0x62087DB0` | 37 | `sub_62087DB0` | 转发 `sub_6208EC10(this, a2)`。 | verified |
| `0x62087DE0` | 57 | `sub_62087DE0` | 2 参数，无外部下游调用（纯内部计算/字段操作）。 | verified |
| `0x62087E20` | 38 | `sub_62087E20` | 转发 `sub_6208D7D0(this, a2)`。 | verified |
| `0x62087E50` | 78 | `sub_62087E50` | 6 参数，转发 `sub_6208EF80`。与 `off_62110C890` 的槽 23 同名下游， | verified |
| `0x62087EA0` | 58 | `sub_62087EA0` | 4 参数，转发 `sub_6208F0B0`（同样在 `off_62110C890` 族里出现）。 | verified |
| `0x62087EE0` | 32 | `sub_62087EE0` | 读全局 `dword_621230B4` 作判据，转发 `sub_6208ECD0`。 | verified |
| `0x62087F00` | 38 | `sub_62087F00` | 转发 `sub_6208ED20(this, a2)`。 | verified |
| `0x62087F30` | 453 | `??0CGMan@@QAE@XZ` | **`CGMan` 构造函数，本批唯一的具名游戏类方法**。读出关键逻辑： | verified |
| `0x62088120` | 84 | `sub_62088120` | ★ **MSVC 的 vector deleting destructor**。`a2 & 2` 为真时调 | verified |
| `0x62088180` | 148 | `??1CGMan@@UAE@XZ` | **本作 CGMan 析构**：挂 `CGMan::\`vftable'`，`CGMan::Release(this)`； | verified |
| `0x62088220` | 234 | `sub_62088220` | [库] CRT/STL 运行库代码（234B） | library |
| `0x62088310` | 110 | `?SetGObjToList@CGMan@@IAEPAXPAVCGTexObj@@@Z` | 持 `ms_cs` 锁，把 `CGTexObj*` 插入 CGMan 的对象树（`sub_6208AEA0` 走 `_Tree::insert`），返回对象句柄 `obj+4`。 | verified |
| `0x62088380` | 278 | `?EnumGObj@CGMan@@QAEPAXXZ` | 见 §1。带静态临界区 `?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A` 的对象枚举器， | verified |
| `0x620884A0` | 1 | `nullsub_2` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620884B0` | 1 | `nullsub_3` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620884C0` | 341 | `?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z` | 初始化：校验 `+0x04` 状态、`IsWindow(hWnd)`、设备非空 → 存 HWND/设备并 AddRef → 查设备能力（`vt+28` 写 212 字节结构，`v8[28]>=0` 判可用）→ 按 `a4` 计算顶点缓冲尺寸 `a4 * dword_621230E0`、FVF=8、stride=452，`CreateVertexBuffer`(`vt+92`) → 置标志 `|=0x80000000`。 | verified |
| `0x62088620` | 201 | `?Release@CGMan@@QAEXXZ` | 持锁遍历对象树逐个 `vt+4` 释放对象，再清空树，然后 Release 顶点缓冲(`+0x10`)与设备(`+0x0C`)、清 bit31。 | verified |
| `0x620886F0` | 152 | `?UpdateObjects@CGMan@@QAEJK@Z` | 持锁，仅当已 Init（`+0x04 < 0` 即 bit31 置位）且树非空时，对每个对象调 `sub_6208BD10(obj, tick)` 推进动画/状态。 | verified |
| `0x62088790` | 131 | `?Render@CGMan@@QAEJXZ` | 持锁，已 Init 且有顶点缓冲时，先 `sub_6208D700`（准备/设渲染状态）再 `sub_6208DA00`（实际提交绘制）。 | verified |
| `0x62088820` | 227 | `?InvalidateDevice@CGMan@@QAEJXZ` | 设备失效通知。`EnterCriticalSection` → `sub_6208BA30` → 逐对象调 `InvalidateDevice` → `sub_620857A0` → `LeaveCriticalSection`（**2 次 Leave，说明有两条返回路径**）。 | verified |
| `0x62088910` | 236 | `?ValidateDevice@CGMan@@QAEJPAUIDirect3DDevice8@@@Z` | 设备恢复。参数是 **`IDirect3DDevice8*`** —— 确认 **Direct3D 8**。 | verified |
| `0x62088A00` | 269 | `?PtCanClick@CGMan@@QAEPAXABUtagPOINT@@@Z` | 命中测试：持锁遍历对象树，跳过 `+0x08 & 1`（隐藏）的对象，调其 `vt+28` 的 HitTest(PT)，返回 `0`=未命中/`1`=落在空隙/`3`=命中，命中时返回对象的 `+0x04` 句柄。 | verified |
| `0x62088B10` | 1 | `?TextureToBmp@CGMan@@SAXXZ` | 桩（直接转发）。 | verified |
| `0x62088B20` | 1 | `?ReportGObjStatus@CGMan@@SAXXZ` | 桩。**调试用状态报告**（名字直给）。 | verified |
| `0x62088B30` | 275 | `?OpenGObj@CGMan@@QAEPAXPBDH@Z` | 按路径打开图形对象：`LoadToCMem(path)` 读文件 → `OpenGObjFromCMem` 实例化。失败时经 vtable[0] 记错误码（`0x410D0201|0x1000000`、`0x410D0201`、`0x7200...`）。 | verified |
| `0x62088C50` | 561 | `?OpenGObjFromCMem@CGMan@@QAEPAXPBDABVCMem@@H@Z` | 从内存块实例化：按首 4 字节魔数分派（`'TAN '`/`'T32 '`/`'TBM '`/`'PRM '`/`'RAT '`/`'4444'`/`'1555'`），各 new 对应尺寸的对象并调其 Load；魔数不认识则报 `0x410D0202` 返回 0。 | verified |
| `0x62088E90` | 177 | `?CopyGObj@CGMan@@QAEPAXPAXH@Z` | 复制对象：`sub_6208F1C0(句柄)` 解出对象 → `vt+48` 克隆 → `SetGObjToList` 入树 → `vt+24` 应用显示参数 → 返回新句柄。 | verified |
| `0x62088F50` | 193 | `?CloseGObj@CGMan@@QAEXPAX@Z` | 关闭对象：`sub_6208BB80` 定位树节点 → `sub_6208BC20` 判可用 → `sub_6208B100` 从树中 erase → `vt+4` 释放对象（引用计数 -1）。 | verified |
| `0x62089020` | 141 | `?Show@CGMan@@QAEHPAXH@Z` | `obj = sub_6208F1C0(句柄)`；非空则 `vt+24(obj, a3)` 设可见性，返回 1。 | verified |
| `0x620890B0` | 136 | `?IsShow@CGMan@@QAEHPAX@Z` | `return (obj->flags & 1) == 0;` —— 位 0 是**隐藏**位（与 `PtCanClick` 的过滤一致，交叉验证成立）。 | verified |
| `0x62089140` | 142 | `?SetClickMode@CGMan@@QAEXPAXHH@Z` | 按 `a3` 设/清 `+0x08` 的 bit8(0x100)，按 `a4` 设/清 bit11(0x800)；即"是否可点/是否穿透"两个开关。 | verified |
| `0x620891D0` | 277 | `?Move@CGMan@@QAEHPAXJJI@Z` | 移动对象：先在树中 erase 节点（按旧坐标排序）→ `vt+16(obj, x, y, a5)` 改坐标 → 再重新 insert（**因为树是按坐标/优先级排序的，改坐标必须重排**）。 | verified |
| `0x620892F0` | 264 | `?SetPriority@CGMan@@QAEHPAXK@Z` | 改绘制优先级：同样 erase → 写 `obj[3]`(=+0x0C) = a3 → insert。证明排序键就是 `+0x0C` 的优先级。 | verified |
| `0x62089400` | 131 | `?GetPriority@CGMan@@QAEIPAX@Z` | `return obj->[+0x0C];`（与 SetPriority 的写点一致）。 | verified |
| `0x62089490` | 123 | `?EnableTransform@CGMan@@QAEXPAXH@Z` | 按 `a3` 清/置 `+0x08` 的 bit2(0x4)，再 `sub_6208EEE0(obj)` 重算变换矩阵缓存。 | verified |
| `0x62089510` | 126 | `?SetScale@CGMan@@QAEXPAXMMIPBUD3DXVECTOR3@@PBUD3DXQUATERNION@@@Z` | 转调 `obj->vt+88(sx, sy, a5, pivot*, quat*)`。 | verified |
| `0x62089590` | 116 | `?SetRotate@CGMan@@QAEXPAXPBUD3DXQUATERNION@@IPBUD3DXVECTOR3@@@Z` | 转调 `obj->vt+92(quat*, a4, pivot*)`。 | verified |
| `0x62089610` | 88 | `?SetTransform@CGMan@@SAXABUD3DXMATRIX@@@Z` | **静态方法**：持 `ms_cs` 锁后调 `sub_6208ED60(matrix)` 设置全局世界矩阵（供随后所有对象复用）。 | verified |
| `0x62089670` | 106 | `?SetDiffuseColor@CGMan@@QAEXPAXK@Z` | 设漫反射色。`EnterCS` → `sub_6208F1C0(gobj)` → 赋值 → `LeaveCS`。 | verified |
| `0x620896E0` | 131 | `?GetDiffuseColor@CGMan@@QAEKPAX@Z` | CGMan::GetDiffuseColor | certain |
| `0x62089770` | 137 | `?GetTextureFormat@CGMan@@QAE?AW4_D3DFORMAT@@PAX@Z` | **返回 `_3DFORMAT` 枚举** —— 直接连上我上一批（`ck-8ae29b113685`）的像素格式转换框架。 | verified |
| `0x62089800` | 310 | `?SetColorOp@CGMan@@QAEJPAXKKK@Z` | 设纹理颜色混合运算（D3D `D3DTEXTUREOP`）。 | verified |
| `0x62089940` | 202 | `?GetColorOp@CGMan@@QAEJPAXPAK11@Z` | CGMan::GetColorOp | certain |
| `0x62089A10` | 310 | `?SetAlphaOp@CGMan@@QAEJPAXKKK@Z` | CGMan::SetAlphaOp | certain |
| `0x62089B50` | 202 | `?GetAlphaOp@CGMan@@QAEJPAXPAK11@Z` | CGMan::GetAlphaOp | certain |
| `0x62089C20` | 390 | `?SetEffect@CGMan@@QAEJPAXW4GOBJ_EFFECT@@KKK@Z` | **★★★ 本批最有价值的函数 —— `GOBJ_EFFECT` 枚举的映射表被完整反解出来了。** | verified |
| `0x62089DD0` | 137 | `?GetState@CGMan@@QAEKPAXK@Z` | CGMan::GetState | certain |
| `0x62089E60` | 151 | `?SetSaturation@CGMan@@QAEJPAXH@Z` | 饱和度设置（`int` 参数，可能是 0~255 或 -100~100）。 | verified |
| `0x62089F00` | 141 | `?GetRect@CGMan@@QAEHPAXPAUtagRECT@@@Z` | 取矩形。**`tagRECT` 确认是 Win32 32 位矩形**。 | verified |
| `0x62089F90` | 137 | `?GetType@CGMan@@QAEKPAX@Z` | 取对象类型 —— **与 `SetEffect` 里的 `type == 0x2000` 判定是同一字段**。 | verified |
| `0x6208A020` | 271 | `?CreateTextObj@CGMan@@QAEPAXPBDHHK@Z` | **★★★ 文字对象创建 —— 对象尺寸 `0x160` 铁证。** | verified |
| `0x6208A130` | 162 | `?ResetText@CGMan@@QAEHPAXPBDK@Z` | 改文字内容（调 `sub_6208F1C0` 取对象 + `sub_62090940` 设文本）。 | verified |
| `0x6208A1E0` | 93 | `?SetFontSmooth@CGMan@@QAEXH@Z` | CGMan::SetFontSmooth | certain |
| `0x6208A240` | 64 | `?IsFontSmooth@CGMan@@QAEHXZ` | CGMan::IsFontSmooth | certain |
| `0x6208A280` | 105 | `?SetFontTable@CGMan@@QAEHPBD@Z` | **设置字体表文件路径** —— 与 SKILL 记的 `CharPrevExA`/CJK 路径相关。 | verified |
| `0x6208A2F0` | 99 | `?SetFontDefaultColor@CGMan@@QAEHI@Z` | CGMan::SetFontDefaultColor | certain |
| `0x6208A360` | 185 | `?SetFont@CGMan@@QAEPAUHFONT__@@PAU2@@Z` | 换字体。调 `GetObjectType` 验证句柄 + `sub_62084B00`。 | verified |
| `0x6208A420` | 51 | `?GetTextMetricsA@CGMan@@QAEHPAUtagTEXTMETRICA@@@Z` | **直接转发到 Win32 GDI：** | verified |
| `0x6208A460` | 277 | `?CreatePrimeObj@CGMan@@QAEPAXKW4_D3DPRIMITIVETYPE@@K@Z` | **★★ 图元对象创建 —— 对象尺寸 `0x90 = 144`（与文字对象的 `0x160` 不同）。** | verified |
| `0x6208A580` | 142 | `?GetPrimeInfo@CGMan@@QAEJPAXPAKPAW4_D3DPRIMITIVETYPE@@@Z` | 取图元信息。**类型判定 `== 4096`（`0x1000`）**： | verified |
| `0x6208A610` | 174 | `?LockPrimeVertex@CGMan@@QAEPAUtagVSprite@@PAXH@Z` | **★★ 锁定顶点缓冲，返回 `tagVSprite*`。** | verified |
| `0x6208A6C0` | 157 | `?Play@CGMan@@QAEJPAX@Z` | **播放动画。类型判定 `== 2048`（`0x0800`）** → `sub_6209A860` 启动播放。 | verified |
| `0x6208A760` | 119 | `?Stop@CGMan@@QAEXPAX@Z` | **停止动画。同样 `== 2048`** → `sub_6209A8F0`。 | verified |
| `0x6208A7E0` | 167 | `?EnableRatButton@CGMan@@QAEJPAXJH@Z` | **启用/禁用"老鼠按钮"（Rat Button，游戏内 UI 按钮）。类型必须是 `0x2000`。** | verified |
| `0x6208A890` | 157 | `?EnumRatButtonID@CGMan@@QAEJPAX@Z` | CGMan::EnumRatButtonID | certain |
| `0x6208A930` | 157 | `?GetNumRatButton@CGMan@@QAEJPAX@Z` | CGMan::GetNumRatButton | certain |
| `0x6208A9D0` | 167 | `?LockRatButton@CGMan@@QAEJPAXJH@Z` | CGMan::LockRatButton | certain |
| `0x6208AA80` | 160 | `?SetRatExclusiveMode@CGMan@@QAEJPAXH@Z` | **互斥模式** —— 一次只能选中一个按钮。 | verified |
| `0x6208AB20` | 154 | `?IsRatExclusive@CGMan@@QAEHPAX@Z` | CGMan::IsRatExclusive | certain |
| `0x6208ABC0` | 165 | `?SetFocusRat@CGMan@@QAEJPAX@Z` | **设焦点按钮，三重判定**： | verified |
| `0x6208AC70` | 98 | `?OnLButtonDown@CGMan@@SAXIUtagPOINT@@@Z` | **鼠标左键按下事件入口（静态方法，消息循环直接调）。** | verified |
| `0x6208ACE0` | 98 | `?OnLButtonUp@CGMan@@SAXIUtagPOINT@@@Z` | CGMan::OnLButtonUp | certain |
| `0x6208AD50` | 98 | `?OnMouseMove@CGMan@@SAXIUtagPOINT@@@Z` | CGMan::OnMouseMove | certain |
| `0x6208ADC0` | 98 | `?OnRButtonDown@CGMan@@SAXIUtagPOINT@@@Z` | CGMan::OnRButtonDown | certain |
| `0x6208AE30` | 93 | `?OnKeyDown@CGMan@@SAXHJ@Z` | `CGMan` 键盘输入的**加锁入口**：`EnterCriticalSection(&CGMan::ms_cs)` → `sub_620956D0(key, flags)` → `LeaveCriticalSection`。整个函数体只有「加锁 + 转发 + 解锁」三步。 | verified |
| `0x6208AE90` | 14 | `sub_6208AE90` | `*a2 = *this[1]` —— 迭代器解引用取 `_Myval`。`this[1]` 是迭代器内的 `_Ptr`。 | verified |
| `0x6208AEA0` | 596 | `sub_6208AEA0` | **`std::_Tree::insert(const value_type&)` 的唯一键版本**：从 root 起用 `sub_6208BC20(_Key)` 比较下降到叶，`_Where` 落在 `_Nil` 时按 `_Isnil(_Right)` 分左右插；`_Mysize++`；随后一串 `while (_Iter != _Root() && _Isnil(_Color(_Parent)))` 的**红黑重平衡**（三种 case 处理 uncle 的颜色与左右旋）。 | verified |
| `0x6208B100` | 1021 | `sub_6208B100` | **`std::_Tree::erase(iterator)`**：先 `sub_6208B660` 找后继，`std::_Lockit` 加锁，然后在四种「被删节点有几个非 nil 孩子」情形下做节点摘除与替换；再跑完整删后重平衡；最后 `~_Lockit()` + `sub_6209E820(_节点)`（`_Node::_Free`）+ `--_Mysize`。 | verified |
| `0x6208B500` | 10 | `?SetLastError@CGMan@@MAEXK@Z` | `*(this + 8) = a2;` —— 错误码存在 `+0x08`。 | verified |
| `0x6208B510` | 8 | `?ResetLastError@CGMan@@IAEXXZ` | `this[2] = 0;` —— **清错误码。确认 `+0x08` = LastError 字段。** | verified |
| `0x6208B520` | 12 | `?Is@CGMan@@IAEKK@Z` | `return a2 & this[1]` —— 位标志测试（`this+4` 是 `CGMan` 的位域/状态字）。名字已解修饰：`?Is@CGMan@@IAEKK@Z`。 | verified |
| `0x6208B530` | 15 | `?Set@CGMan@@IAEXK@Z` | `this[1] |= a2` —— 位置标志。 | verified |
| `0x6208B540` | 17 | `?Reset@CGMan@@IAEXK@Z` | `this[1] &= ~a2` —— 清标志。 | verified |
| `0x6208B560` | 4 | `?GetLastError@CGMan@@QAEKXZ` | `return this[2];` —— **与 `ResetLastError` 同一字段 `+0x08`。** | verified |
| `0x6208B570` | 4 | `?GetHWND@CGMan@@QBEPAUHWND__@@XZ` | `return (HWND)this[6];` —— **`+0x18` = 窗口句柄。** | verified |
| `0x6208B590` | 206 | `sub_6208B590` | **`std::_Tree::erase(first, last)`**：若 `first` 是 `begin()` 且 `last` 是 `end()` 则走**整树快清**（遍历 `_Nil` 链逐个 `sub_6208B720` 递归释放 + `sub_6209E820`）；否则逐个 `sub_6208B100` 删。末尾把 `_Myhead` 复位成自环。 | verified |
| `0x6208B660` | 67 | `sub_6208B660` | **`std::_Tree::_Next(iterator)`**：右子非 nil 则取右子树最左；否则沿父链上溯直到「我是左孩子」。 | verified |
| `0x6208B6B0` | 103 | `sub_6208B6B0` | **按 (优先级, z) 找插入位置**：从 `_Root()` 起，比较 `_Key[12]`（主键，整型）与 `_Key[44]`（次键，整型）的**复合序**，`_Key >= 目标` 就向左（`_Where = _Ptr`），否则向右。→ 这就是 `CGMan` 对象表的**排序键 = (主 sort 值, 深度)**。 | verified |
| `0x6208B720` | 59 | `sub_6208B720` | 递归释放整棵子树：`sub_6208B720(_Right)` → 前进一步 → `sub_6209E820(_节点)`。**尾递归写成循环**，是 `_Tree::_Destroy` 的形态。 | verified |
| `0x6208B760` | 619 | `sub_6208B760` | **`std::_Tree::_Insert(_Where, _Val)` 的 hint 版本**：`sub_6209E7B0(0x14)` 分配 **20 字节**节点（`_Left/_Parent/_Right/_Color/_Myval` 五字段），填值后按 hint 位置插入，跑完整红黑重平衡。 | verified |
| `0x6208B9D0` | 82 | `sub_6208B9D0` | **左旋**：把 `a2` 的右子提上来，`a2` 降为其左子；处理 `_Root()` 特例与父的左右槽。 | verified |
| `0x6208BA30` | 25 | `sub_6208BA30` | 沿 `_Right` 走到 `_Nil` 返回最右节点 = `_Tree::_Max`。 | verified |
| `0x6208BA50` | 86 | `sub_6208BA50` | **右旋**，与 `0x6208B9D0` 镜像。 | verified |
| `0x6208BAB0` | 81 | `sub_6208BAB0` | **`std::_Tree::_Prev(iterator)`**：`_Isnil(_Left)` 或「我是父的左孩子」时沿父链上溯，否则取左子树最大。 | verified |
| `0x6208BB10` | 103 | `sub_6208BB10` | 与 `0x6208B6B0` 镜像的**找上界**（`>` 而非 `>=`，三级比较 `>=` / `>` / 指针比较）；即 `upper_bound`。 | verified |
| `0x6208BB80` | 86 | `sub_6208BB80` | 另一处 `lower_bound` 内联体（单键版本：只比 `+12` 再比 `+44`），返回候选位置。 | verified |
| `0x6208BBE0` | 27 | `sub_6208BBE0` | `sub_6209E7B0(0x14)` 分配 20 字节节点，置 `_Parent = a1`、`_Color = a2`（0=黑/1=红），返回。 | verified |
| `0x6208BC00` | 17 | `sub_6208BC00` | `if (a1) *a1 = *a2;` 拷贝 `_Myval` 首字。 | verified |
| `0x6208BC20` | 63 | `sub_6208BC20` | **`CGMan` 对象表的严格弱序**：先比 `obj[12]`（整型，升序），相等再比 `obj[44]`（整型，升序），再相等按**对象地址**定序。→ 主键 = **`+12`（优先级/sort）**，次键 = **`+44`（深度/z-order）**，末键 = 指针保证全序。 | verified |
| `0x6208BC60` | 5 | `sub_6208BC60` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6208BC70` | 16 | `sub_6208BC70` | `dword_621230E0 = sub_620AB422(452)` —— 一次性分配 **452 字节（0x1C4）** 存全局。与 `DONE-B004-Iks2DGrp-STLcont.md:59` 的 `0x62095750`（同样 452B 但存 `dword_62123170`）是**同尺寸的第二个单例**。 | verified |
| `0x6208BC80` | 84 | `sub_6208BC80` | **`std::distance(first, last)`** 在 `_Tree` 迭代器上的实现：`while (result != a2) { ++*a3; result = _Next(result); }` —— 逐节点步进计数。 | verified |
| `0x6208BCE0` | 44 | `unknown_libname_4` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6208BD10` | 5 | `sub_6208BD10` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6208BD20` | 130 | `sub_6208BD20` | `CGTexObj`（CGMan 管理的可绘制对象）**基类构造函数**。初始化基址+自身指针、 | verified |
| `0x6208BDB0` | 30 | `sub_6208BDB0` | scalar deleting dtor：`sub_6208C0C0(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x6208BDD0` | 338 | `sub_6208BDD0` | 3 个下游 `sub_6208C180`、`sub_6208C2C0` + STL（`string::_Eos`、`string::_Tidy`）； | verified |
| `0x6208BF30` | 392 | `sub_6208BF30` | 一个**含 `std::string` 成员的结构体赋值**：`this[2..3]` 直拷，`this+16`（`this[4]`）是 `std::string`（`_Bx/_Mysize/_Myres` 三字段）走 COW 引用计数分支（`*(v9-1)` 的引用计数判 `0xFE` 上限、`++*(v13-1)`、`_Split`/`_Eos`/`_Tidy`），最后 `this[8..13]` 六个字直拷。 | verified |
| `0x6208C0C0` | 100 | `sub_6208C0C0` | **带引用计数的析构 —— 引用计数归零才真正释放。** | verified |
| `0x6208C130` | 72 | `?_Tidy@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEX_N@Z` | [库] CRT/STL 运行库代码（72B） | library |
| `0x6208C180` | 279 | `sub_6208C180` | **`std::string::erase(pos, n)`**：`_Xran()` 越界检查 → 若被共享则先 unshare（`*(v4-1)` 计数减一 + 置空重分配）→ `memcpy` 前移 → `_Tidy`/`_Eos` 收尾。 | verified |
| `0x6208C2A0` | 17 | `?_Eos@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEXI@Z` | [库] CRT/STL 运行库代码（17B） | library |
| `0x6208C2C0` | 282 | `sub_6208C2C0` | **`std::string::_Grow(newsize, trim)`**：处理「旧缓冲可复用 / 需重新分配 / 需缩容」三分支，返回是否成功；缩容走 `_Copy`。 | verified |
| `0x6208C3E0` | 264 | `sub_6208C3E0` | **`std::string::_Copy(newsize)`**：`v2 = newsize | 0x1F`（**MSVC 的 32 字节对齐增长策略**），`sub_6209E7B0(v2+2)` 分配，拷旧内容，释放旧缓冲，写 `_Myres = v2`。 | verified |
| `0x6208C4F0` | 201 | `?_Split@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEXXZ` | [库] CRT/STL 运行库代码（201B） | library |
| `0x6208C5C0` | 44 | `unknown_libname_5` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6208C5F0` | 29 | `sub_6208C5F0` | `return ((this[2] >> 13) & 1) | (*this)(this, a2);` —— | verified |
| `0x6208C610` | 166 | `sub_6208C610` | **渲染状态缓存比较**：比较两个「要提交给 D3D 的状态组」是否相同 —— 逐字段比 `[0]`（纹理指针，比较其 `+4` 而非指针本身）、`[1]`、`[5..11]` 共 9 个字；返回 `true` 表示**不同，需要重新提交**。 | verified |
| `0x6208C6C0` | 5 | `sub_6208C6C0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6208C6D0` | 155 | `sub_6208C6D0` | 构造 **4x4 单位矩阵**（`v0[0]=v0[5]=v0[10]=v0[15]=1065353216` 即 `1.0f`，其余 `memset 0`）并 `qmemcpy` 到全局 `dword_621230F8`。 | verified |
| `0x6208C770` | 665 | `sub_6208C770` | [库] CRT/STL 运行库代码（665B） | library |
| `0x6208CA10` | 30 | `sub_6208CA10` | scalar deleting destructor：`sub_6208CEC0(this)` + `a2&1` 则 `CRT_Delete(this)`。 | verified |
| `0x6208CA30` | 683 | `sub_6208CA30` | [库] CRT/STL 运行库代码（683B） | library |
| `0x6208CCE0` | 479 | `sub_6208CCE0` | **对象表（`vector<CObj*>`)整体复制**：清空自身 → 拷 `[8..11]` 四个状态字 → 按目标容量 vs 源容量走**扩容**（`0x6208F510`）或**缩容**（`0x6208F720`）→ 逐元素 `sub_6209E7B0(0xCC)` 分配 **204 字节**对象并 `sub_6209CC60` 拷贝构造（含 `qmemcpy(v15+19, v16+19, 0x80)` 的 **128 字节 = 8 个 4x4 矩阵/顶点区**）→ 拷 `[21..30]` 与 `qmemcpy(v18, ..., 0x90)` 的 **144 字节**。 | verified |
| `0x6208CEC0` | 486 | `sub_6208CEC0` | [库] CRT/STL 运行库代码（486B） | library |
| `0x6208D0B0` | 167 | `sub_6208D0B0` | **被 8 张 vtable 共同引用为槽 [2] 的基类方法**。从签名 | verified |
| `0x6208D160` | 337 | `sub_6208D160` | **`resize(n)`**：先清旧元素（`sub_6208D2C0`），再按容量扩/缩 `vector`，然后 `for (i=0; i<n; i++)` 逐个 `sub_6209E7B0(0xCC)` + `sub_6209CC20` 默认构造 204 字节对象，`memset(v14+19, 0, 0x80)`。 | verified |
| `0x6208D2C0` | 160 | `sub_6208D2C0` | **`clear()`**：对每个元素调 `(*(*i+0))(i, 1)`（虚析构 / `delete`），然后三段置空并 `sub_6209E820(旧缓冲)`，最后 `this[2] = 0`（容量置 0）。 | verified |
| `0x6208D360` | 541 | `sub_6208D360` | **把一个矩形精灵的 4 个顶点做 2D 仿射变换后写进对象**：`sub_6209CD10(tex, x, y, flags)` 先占位；`+60/+64/+68/+72` 存 16 字节**原始矩形**（left/top/right/bottom，整型）；随后写 **4 个 32 字节步长的顶点**，从 `+76` 起、到 `+204`（= 对象末尾）正好 `4*32 = 128 = 0x80`： | verified |
| `0x6208D580` | 373 | `sub_6208D580` | 设备 A 侧操作，`(this, a2)` → `char`，常量 `0x200000`（`D3DCREATE`/`D3DUSAGE` 位）。 | verified |
| `0x6208D700` | 137 | `sub_6208D700` | **批量后备缓冲提交**：`(*(vtable+0x2C))(tex, 0, 0, &a2, 0)` = `LockRect`；成功则**按红黑树中序**遍历对象，对每个对象的 `(*(*v5[3]+0x48))(v5[3], a2)`（= `DrawXX`，返回值是**顶点数**）并 `a2 += 顶点数 << 5`（**stride 32 字节**）；最后 `(*(vtable+0x30))(tex)` = `UnlockRect`。 | verified |
| `0x6208D790` | 52 | `sub_6208D790` | 同上的**单对象版本**：`LockRect` → `(*(*this+72))(this, a2)`（只画自己）→ `UnlockRect`。 | verified |
| `0x6208D7D0` | 243 | `sub_6208D7D0` | `(this, char *a2)`，常量 `0xFFDFFFFF`（= `~0x200000`，**清 `0x200000` 位**）—— | verified |
| `0x6208D8D0` | 294 | `sub_6208D8D0` | **★★★ D3D8 设备渲染状态设置 —— 直接给出 `D3DRS_*` 枚举值。** | verified |
| `0x6208DA00` | 233 | `sub_6208DA00` | **开始一次 2D 渲染 pass**：取全局设备 `dword_6212313C`，`sub_6208D8D0(1)`（进入，可能 `BeginScene`），`(*(vtable+332))(dev, 0, a2, dword_62123138)` = `SetTexture`/`SetStreamSource` 类，遍历对象树对每个对象 `(*(*v4[3]+56))(v4[3])`（= `Prepare/OnBeginScene`），最后按全局 `dword_62123140`（**当前状态缓存**）的 `+12` 状态决定是否 `(*(vtable+244))`/`(*(vtable+280))` 恢复，再 `sub_6208D8D0(0)`（退出）。 | verified |
| `0x6208DAF0` | 174 | `sub_6208DAF0` | **条件渲染**：仅当 `(this[2] & 1) == 0`（未隐藏）**且** `(this[2] & 0x1000) != 0`（需要重画）**且**设备存在时才走渲染；否则直接返回 0。渲染体与 `0x6208DA00` 后半段同构。 | verified |
| `0x6208DBA0` | 856 | `sub_6208DBA0` | **渲染状态缓存的差异提交器**（本批最大业务函数）：收集当前 12 项状态到栈上 `v37[12]`（纹理 `[0]`、`dword_62123140` 的场景参数、`this[21..26]` 六项采样/过滤状态、`this[2]&2` 的混合标志），用 `0x6208C610` 与缓存 `dword_62123140` 比较；**不同则逐项发 D3D8 调用**（`+200`=0xC8 是 `SetRenderState`，`+252`=0xFC 是 `SetTextureStageState`），并把整个 48 字节 `qmemcpy` 回缓存、`+12` 清零并算出增量；然后对**对象表里第 2 个及以后的对象**逐个检查纹理指针是否与缓存首个对象不同，不同就 `SetTexture` + 重新计数。返回累计的状态变更计数。 | verified |
| `0x6208DF00` | 724 | `sub_6208DF00` | **一次性设置一整套 2D 渲染的固定管线状态**（本批最密集的 D3D 调用）：先 `(*(vt+28))` 存旧状态、`(*(vt+208))`=0xD0 `BeginStateBlock`，然后连续 **20+ 条 `SetRenderState`**（`+200`=0xC8）与 **17 条 `SetTextureStageState`**（`+252`=0xFC），最后 `(*(vt+212))`=0xD4 `EndStateBlock` 返回状态块句柄（返回值存 `v1`，函数返回它）。 | verified |
| `0x6208E1E0` | 222 | `sub_6208E1E0` | `(tagRECT *this, a2, a3, char a4)` → `BOOL`。 | verified |
| `0x6208E2C0` | 1573 | `sub_6208E2C0` | 6 参数设备主操作，**本批唯一引用设备全局 `dword_6212313C`**（即 | verified |
| `0x6208E910` | 760 | `sub_6208E910` | **CGMan 对象的「淡入淡出 / 闪烁」参数累加器** —— 本批最核心的一个。 | verified |
| `0x6208EC10` | 79 | `sub_6208EC10` | `(this, a2)` 单参状态设置。 | verified |
| `0x6208EC60` | 53 | `sub_6208EC60` | 带**边界检查**的取元素：`if (count && a2 < count) return sub_6209D050(a3); else return -234881025;`（`-234881025` = `0xF1FFFFFF` → **HRESULT 负值 = `DIERR_INVALIDPARAM` 族**）。 | verified |
| `0x6208ECA0` | 48 | `sub_6208ECA0` | 对象表槽位取值+释放。`this+0x74` 取出一个 vector 头（`+4`=begin，`+8`=end）， | verified |
| `0x6208ECD0` | 68 | `sub_6208ECD0` | 引用设备全局 `dword_6212313C` 与 `dword_6211B3A8`，调 `sub_6209D0A0`。 | verified |
| `0x6208ED20` | 64 | `sub_6208ED20` | `(this, IDirect3DDevice8 *a2)` —— **接受设备指针**，调 `sub_6208DF00`（重新算句柄、 | verified |
| `0x6208ED60` | 376 | `sub_6208ED60` | `CGMan::SetTransform` 的实现体。①把 4×4 矩阵整份拷进全局 `dword_621230F8`（16 DWORD）； | verified |
| `0x6208EEE0` | 151 | `sub_6208EEE0` | 重算单个 GObj 的世界矩阵到 `this[27]+0x50`（16 DWORD）。若对象标志 `this[2] & 4` | verified |
| `0x6208EF80` | 290 | `sub_6208EF80` | 6 参 `(this, a2, a3, __int16 a4, _DWORD *a5, _DWORD *a6)`，调 `sub_6208EEE0`。 | verified |
| `0x6208F0B0` | 268 | `sub_6208F0B0` | 4 参 `(this, _DWORD *a2, __int16 a3, _DWORD *a4)`，调 `sub_6208EEE0`（与上一个共用下游）。 | verified |
| `0x6208F1C0` | 133 | `sub_6208F1C0` | **SEH 保护的指针有效性探针**。`__try` 里只做一件事：`a1 && a1 == *(DWORD*)(a1+4)` → 返回 `a1`， | verified |
| `0x6208F280` | 14 | `sub_6208F280` | `*a2 = *this[1]` —— `std::_Tree` 的 `_Myhead->_Next` 取值（`begin()` 的取值原语）。 | verified |
| `0x6208F290` | 574 | `sub_6208F290` | `std::_Tree::insert` 完整实现：先按 `[3]` 键做下界搜索；`*(BYTE*)(this+8)` 为真（多元素容器） | verified |
| `0x6208F4D0` | 25 | `sub_6208F4D0` | 三字（`*this/this[1]/this[2]`）结构赋值，`_Tree` 迭代器 / `_Pair` 三元组的构造原语。 | verified |
| `0x6208F4F0` | 22 | `sub_6208F4F0` | `*(DWORD*)this = *a2; this[4] = *a3` —— `std::pair<key,bool>` 或 `pair<iter,bool>` 的构造。 | verified |
| `0x6208F510` | 521 | `sub_6208F510` | `std::vector<T>::insert(pos, n, val)` 全实现。三段式：①尾部剩余空间够 → 三路 | verified |
| `0x6208F720` | 50 | `sub_6208F720` | 把 `[a3, this[2])` 区间逐元素后向搬运到 `a2`，并把 `this[2]` 推到终点 —— vector 内部「后移腾位」原语。 | verified |
| `0x6208F760` | 3 | `nullsub_4` | [跳板] 转发到目标函数（3B） | thunk |
| `0x6208F770` | 206 | `sub_6208F770` | `std::_Tree::erase(first, last)`。`this[3]`（size）为 0 或整树区间时走「全清」快速路径 | verified |
| `0x6208F840` | 613 | `sub_6208F840` | `std::_Tree::_Insert`（新建节点 + 链接 + 完整红黑树平衡）。 | verified |
| `0x6208FAB0` | 32 | `sub_6208FAB0` | 四字结构赋值（`_Tree` 迭代器/节点视图）。 | verified |
| `0x6208FAD0` | 1021 | `sub_6208FAD0` | `std::_Tree::erase(iter)` 完整实现（本模块最大的模板实例，429 条指令）。 | verified |
| `0x6208FED0` | 60 | `sub_6208FED0` | `_Tree` 下界搜索（首个 `node[3] >= key` 的节点）。 | verified |
| `0x6208FF10` | 60 | `sub_6208FF10` | `_Tree` 上界搜索（首个 `node[3] > key` 的节点）。 | verified |
| `0x6208FF50` | 59 | `sub_6208FF50` | 后序递归释放整棵子树（先 `[2]` 右子树递归，再 free 本节点）。 | verified |
| `0x6208FF90` | 82 | `sub_6208FF90` | 红黑树**左旋**：把 `a2` 的右孩子提升为父，处理六处父子指针与根指针更新。 | verified |
| `0x6208FFF0` | 86 | `sub_6208FFF0` | 红黑树**右旋**（`sub_6208FF90` 的镜像）。 | verified |
| `0x62090050` | 27 | `sub_62090050` | 分配 0x14 字节节点并写「父指针 + 颜色位」，左右孩子留给调用者填。 | verified |
| `0x62090070` | 81 | `sub_62090070` | `_Tree` 迭代器自增（中序后继）：有右孩子则走右子树最左；否则沿父指针上溯。 | verified |
| `0x620900D0` | 25 | `sub_620900D0` | 沿左链一路走到底（`_Tree::_Max`）。 | verified |
| `0x620900F0` | 67 | `sub_620900F0` | `_Tree` 迭代器自减（中序前驱）。 | verified |
| `0x62090140` | 59 | `sub_62090140` | 把 16 个 DWORD 写成单位矩阵：`[0]=[5]=[10]=[15]=1.0f`，其余 12 个槽清零（跳过的 `[3]/[8]/[9]/[11]` 均在清零前已被清）。 | verified |
| `0x62090180` | 5 | `sub_62090180` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62090190` | 16 | `sub_62090190` | `dword_62123138 = sub_620AB422(452)` —— 分配一块 452 字节（`0x1C4`）静态缓冲并挂到全局。 | verified |
| `0x620901A0` | 84 | `sub_620901A0` | `std::distance(first, last)`（`_Tree` 迭代器版）：逐次 `_Inc` 并对 `*a3` 计数，直到抵达 `last`。 | verified |
| `0x62090200` | 44 | `unknown_libname_6` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62090250` | 5 | `sub_62090250` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62090260` | 5 | `sub_62090260` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62090270` | 32 | `sub_62090270` | `(this, a2)` → `_DWORD *`，单 dword 赋值类（vtable 槽 8 的实现， | verified |
| `0x62090290` | 19 | `sub_62090290` | `(this, a2)` → `__int16`，按索引取 16 位值（vtable 槽 22/21 的实现）。 | verified |
| `0x620902B0` | 125 | `sub_620902B0` | 通过设备虚表 `+0xFC`（`SetTextureStageState`/`ValidateDevice` 槽，索引 63）**连续三次**下发 | verified |
| `0x62090330` | 125 | `sub_62090330` | `0x620902B0` 的同构双胞胎：stage 值换成 `4/5/6`，缓存槽换成 `this[24]/[25]/[26]`。 | verified |
| `0x620903B0` | 280 | `sub_620903B0` | **★★★ 文字/sprite 对象的构造函数 —— 补齐了我前几批的 `+0xA0`/`+0x94`/`+0x95` 字段来源。** | verified |
| `0x620904D0` | 30 | `sub_620904D0` | **★★★ 符号名直给：`std::locale::_Locimp` 的删除析构器。** | verified |
| `0x620904F0` | 318 | `sub_620904F0` | **拷贝构造函数（从 `a3` 拷到 `a1`）。** | verified |
| `0x62090630` | 164 | `??1_Locimp@locale@std@@UAE@XZ` | [库] _Locimp::_Locimp 析构 | library |
| `0x620906E0` | 91 | `sub_620906E0` | 设裁剪框：`this[38]`（`+0x98`）= x、`this[39]`（`+0x9C`）= y。 | verified |
| `0x62090740` | 176 | `sub_62090740` | **可见性开关，含"栈式"子对象遍历。** | verified |
| `0x620907F0` | 169 | `sub_620907F0` | **本批组 B 里调用最多（5 个）的函数**： | verified |
| `0x620908A0` | 111 | `sub_620908A0` | 遍历 `this[148]` 个子对象，非空则 `call [*child + 20](child, a2,a3,a4,a5,a6)` —— **虚分派转发**。 | verified |
| `0x62090940` | 59 | `sub_62090940` | **文字 → 字形槽阵列排版核心**。①清对象 `BYTE1(flags) &= ~0x10`；②空串则换成全局 `dword_6211B3B4`（默认串，实测值 `0x20` = 半角空格）； | verified |
| `0x62090BD0` | 72 | `sub_62090BD0` | **读出，路径深度计算**： | verified |
| `0x62090C20` | 82 | `sub_62090C20` | 清空文本对象的 44（`'`,44`）个字形槽：`this+148=0`（有效数）、`this+136=0`、 | verified |
| `0x62090C80` | 251 | `sub_62090C80` | **字形横向排版 + 包围盒累加**。仅当 `this[2] & 0x1000`（「文本有效」位）时执行： | verified |
| `0x62090D80` | 147 | `sub_62090D80` | 解析 `\c(N)` 颜色转义：不是 `\` 开头直接返回 `a2`；是 `\c(` 则把括号内字符逐个拷到栈缓冲 | verified |
| `0x62090E20` | 160 | `sub_62090E20` | 把文本「回到开头」：`this[35]=this[36]=0`（进度清零），`this+149 = (有效数? 有效数-1 : 0)`， | verified |
| `0x62090EC0` | 440 | `sub_62090EC0` | **滚动条/滑动条的逐帧推进**。要求 `+0x08 & 0x1000`（已激活）且增量非 0； | verified |
| `0x62091080` | 103 | `sub_62091080` | 清 `this[2] &= 0xFFDFFFFF`（**清 bit 29**）；`(v3 & 1) || !(v3 & 0x1000)` 则早退。 | verified |
| `0x620910F0` | 91 | `sub_620910F0` | 同款前置判断（`&1` / `&0x1000`），遍历子对象累加 `call [*child+56](child)` 的返回值。 | verified |
| `0x62091150` | 75 | `sub_62091150` | 遍历子对象 `call [*child+84](child, a2)`；然后 `this[120]`（`+0x78`）= a2（**保存参数**）；置脏。 | verified |
| `0x620911A0` | 86 | `sub_620911A0` | 遍历 `this[148]` 个子对象调 `sub_62085520(&dword_621230E8, &this[4*i+160])`（**资源释放**）， | verified |
| `0x62091200` | 120 | `sub_62091200` | 先 `sub_6208ED20(this, device)`；再遍历子对象取 `*(WORD*)(this + 2*i + 288)`（`+0x120`，**`WORD` 数组**） | verified |
| `0x62091280` | 18 | `sub_62091280` | `v1 = this[40]`（`+0xA0`，**第一个子对象**）；非空则 `call [*v1 + 96](v1)`，否则返回 0。 | verified |
| `0x620912A0` | 276 | `sub_620912A0` | **★★ 绘制主函数，带 9 种锚点对齐（`a4` 位掩码）。** | verified |
| `0x620913C0` | 267 | `sub_620913C0` | **★★ 点命中测试。** 与 `0x620912A0` **同一套锚点位掩码**（`a3 & 0x100` / `& 1` / `& 2` / `& 4` / `& 0x10` / `& 0x20` / `& 0x40`）， | verified |
| `0x62091510` | 44 | `unknown_libname_7` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62091540` | 5 | `sub_62091540` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62091550` | 5 | `sub_62091550` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62091560` | 16 | `sub_62091560` | `dword_62123154 = sub_620AB422(452)`，与 `0x62090190`/`0x62091630` 同构，target 全局不同。 | verified |
| `0x62091570` | 96 | `sub_62091570` | `v2 = sub_6209E7B0(0x160)` —— **分配 `0x160 = 352` 字节**；`sub_620904F0(v2, v3, this)` 构造。 | verified |
| `0x620915D0` | 3 | `sub_620915D0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620915E0` | 6 | `sub_620915E0` | 6 B 常量桩，`return N;`。 | verified |
| `0x620915F0` | 6 | `__RTC_NumErrors_0` | [库] CRT/STL 运行库代码（6B） | library |
| `0x62091600` | 6 | `sub_62091600` | 6 B 常量桩。 | verified |
| `0x62091610` | 6 | `sub_62091610` | 6 B 常量桩。 | verified |
| `0x62091620` | 5 | `sub_62091620` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62091630` | 16 | `sub_62091630` | `dword_62123158 = sub_620AB422(452)`。 | verified |
| `0x62091640` | 81 | `sub_62091640` | 文本对象构造：先 `sub_6208C770`（= 基类构造/设备绑定），再把对象右/下边界设成 | verified |
| `0x620916A0` | 96 | `sub_620916A0` | `Alloc` 一块对象后调 `sub_62091780` 初始化，返回 `_DWORD *`。 | verified |
| `0x62091700` | 12 | `sub_62091700` | 设 `this[2]` 的 bit13（`BYTE1(v1) |= 0x20` = `0x2000`），返回 0。 | verified |
| `0x62091710` | 6 | `sub_62091710` | 6 B 常量桩，`return N;`。 | verified |
| `0x62091720` | 5 | `sub_62091720` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62091730` | 7 | `sub_62091730` | `return this[33];`（`+0x84`）。 | verified |
| `0x62091740` | 7 | `?GetExecutionResourceId@VirtualProcessor@details@Concurrency@@QBEIXZ` | **ConCRT 具名成员函数**：`return this[35];`（`+0x8C`）。 | verified |
| `0x62091750` | 7 | `sub_62091750` | `return this[34];`（`+0x88`）。与上面两个组成 `[33]/[34]/[35]` 三连 getter。 | verified |
| `0x62091760` | 30 | `sub_62091760` | scalar deleting destructor：`sub_62091940(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x62091780` | 240 | `sub_62091780` | 拷贝构造。`sub_6208CA30`（基类拷贝）→ 拷 `a3+132/+136/+140`（宽/高/槽数）→ | verified |
| `0x62091870` | 201 | `sub_62091870` | 拷贝赋值（`0x62091780` 的赋值版）：自赋值短路 → 释放旧 `this+124` 缓冲 → | verified |
| `0x62091940` | 41 | `sub_62091940` | 析构：`*this = &off_6210C624`（装本类虚表）→ 若有 `this[31]`（字形缓冲）则 `sub_6209E820` 释放并清零 → | verified |
| `0x62091970` | 258 | `sub_62091970` | 3 参 `(tagRECT *this, a2, a3)`，调 `sub_62091BF0`。 | verified |
| `0x62091A80` | 259 | `sub_62091A80` | `(this, a2)` → `char`，常量 `0x200000`。**与批次 `b19f7b9308ae` 的 | verified |
| `0x62091B90` | 89 | `sub_62091B90` | `(this, char *a2)`，常量 `0xFFDFFFFF`（= `~0x200000`）。 | verified |
| `0x62091BF0` | 229 | `sub_62091BF0` | **按图元类型重建字形顶点缓冲**。`sub_62091CF0(this)` 先释放旧缓冲； | verified |
| `0x62091CF0` | 39 | `sub_62091CF0` | **读出**： | verified |
| `0x62091D20` | 44 | `unknown_libname_8` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62091D50` | 82 | `sub_62091D50` | 节点初始化：`this[0]=this[1]=0`、`this[2]=-1`； | verified |
| `0x62091DB0` | 256 | `sub_62091DB0` | 节点拷贝构造/深拷贝（598 B），`Alloc` 建新子结构后从 `a2` 拷贝。 | verified |
| `0x62091EB0` | 610 | `sub_62091EB0` | 5 个下游：`sub_62095EB0`、`sub_62097C00`、**`sub_6209E7B0`（new）**、 | verified |
| `0x62092120` | 55 | `sub_62092120` | 读出：调 `sub_6209E820`（free）。 | verified |
| `0x62092160` | 551 | `sub_62092160` | [库] CRT/STL 运行库代码（551B） | library |
| `0x62092390` | 234 | `sub_62092390` | [库] CRT/STL 运行库代码（234B） | library |
| `0x62092480` | 507 | `sub_62092480` | [库] CRT/STL 运行库代码（507B） | library |
| `0x62092680` | 55 | `sub_62092680` | **输入绑定**：`this[5]` 已绑定则拒（返回 0，幂等）； | verified |
| `0x620926C0` | 80 | `sub_620926C0` | 2 个下游：`sub_62097120`。无全局引用 ⇒ 纯对象内操作。 | verified |
| `0x62092710` | 743 | `sub_62092710` | [库] CRT/STL 运行库代码（743B） | library |
| `0x62092A00` | 181 | `sub_62092A00` | [库] CRT/STL 运行库代码（181B） | library |
| `0x62092AC0` | 252 | `sub_62092AC0` | 2 个下游（`sub_62096370`）；引用 | verified |
| `0x62092BC0` | 152 | `sub_62092BC0` | 引用 `dword_6211B3B8`（待处理槽）与 `dword_62123180`（活动对象链表）， | verified |
| `0x62092C60` | 226 | `sub_62092C60` | **事件提交**：`(CGMan **this, int a2, void **a3)`。 | verified |
| `0x62092D50` | 198 | `sub_62092D50` | [库] CRT/STL 运行库代码（198B） | library |
| `0x62092E20` | 311 | `sub_62092E20` | 9 个下游（`0x620932A0`、`sub_62096280`、`sub_62096330`、`sub_620963B0`、 | verified |
| `0x62092F60` | 64 | `sub_62092F60` | **激活/停用开关**（本批语义最清楚的业务函数）： | verified |
| `0x62092FA0` | 166 | `sub_62092FA0` | `(CGMan **this, a2, a3)`。4 下游：`sub_620926C0`（**查表**）、`sub_62092C60`（**提交**）、 | verified |
| `0x62093050` | 77 | `sub_62093050` | **状态位 → 目标指针的解析器**（本批逻辑最清晰的函数）： | verified |
| `0x620930A0` | 152 | `sub_620930A0` | 与 `0x62092FA0` **同结构、同 4 个下游**（`sub_620926C0` / `sub_62092C60` / | verified |
| `0x62093140` | 220 | `sub_62093140` | **键盘/手柄聚焦导航的「把鼠标吸附到控件中心」**。 | verified |
| `0x62093220` | 122 | `sub_62093220` | [库] CRT/STL 运行库代码（122B） | library |
| `0x620932A0` | 221 | `sub_620932A0` | 4 个下游 `sub_62092C60`、**`sub_62093050`**（我归档过的状态位机， | verified |
| `0x62093380` | 124 | `sub_62093380` | [库] CRT/STL 运行库代码（124B） | library |
| `0x620934C0` | 1343 | `sub_620934C0` | **CGMan 的核心命中测试 + 焦点切换**，B002 里最复杂的函数。 | verified |
| `0x62093A00` | 38 | `sub_62093A00` | 命中测试判定：`(*(this+8) & 0x10) != 0` **且** 上级对象 `(**(this+12) + 8) & 1 == 0`。 | verified |
| `0x62093A30` | 49 | `sub_62093A30` | 先用 `sub_620926C0(*(this+4), *this)` **查表取出对象**，再套用 | verified |
| `0x62093A70` | 100 | `sub_62093A70` | **设定/切换当前焦点控件**。`sub_620926C0(this, id)` 查表拿到控件条目； | verified |
| `0x62093AE0` | 157 | `sub_62093AE0` | **待处理事件的分发**。流程： | verified |
| `0x62093B80` | 142 | `sub_62093B80` | **键盘事件到 UI 导航动作的映射器**（`CGMan::OnKeyDown` 的真身）。 | verified |
| `0x62093C50` | 72 | `sub_62093C50` | **鼠标捕获入口**：三道前置条件 | verified |
| `0x62093CA0` | 192 | `sub_62093CA0` | **鼠标左键释放**。若 `dword_62123174 & 2`（当前有 Capture）则清 bit1 并 | verified |
| `0x62093D60` | 27 | `sub_62093D60` | **见「发现 1」—— 这是 `ReleaseCapture()` 的配对函数**。 | verified |
| `0x62093D80` | 134 | `sub_62093D80` | **鼠标点击命中拾取** —— 本批最"业务"的函数。流程： | verified |
| `0x62093E10` | 353 | `sub_62093E10` | [库] CRT/STL 运行库代码（353B） | library |
| `0x62093F80` | 377 | `sub_62093F80` | **2D 场景管理器构造函数**（接受 `IDirect3DDevice8 *`，但该类型是 IDA 猜的）。 | verified |
| `0x62094100` | 30 | `sub_62094100` | 虚表槽 off_6210C6C0[0x04]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62094120` | 255 | `sub_62094120` | 6 个下游：`sub_6208CEC0`、**`0x62092120`**（本批）、`sub_62092480`、 | verified |
| `0x62094220` | 167 | `sub_62094220` | 调用 ??0CMem@@QAE@XZ, ??1CMem@@UAE@XZ, ?LoadToCMem@@YAKPBDPAVCMem@@@Z；虚表槽 off_6210C6C0[0x08]；无内部调用者（入口/回调/导出） | evidence |
| `0x620942D0` | 1236 | `sub_620942D0` | 大型函数；调用 lstrcpyA, lstrlenA；虚表槽 off_6210C6C0[0x0c]；调用 18 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620947B0` | 187 | `sub_620947B0` | 虚表槽 off_6210C6C0[0x14]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62094870` | 361 | `sub_62094870` | 虚表槽 off_6210C6C0[0x18]；调用 3 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620949E0` | 11 | `sub_620949E0` | 薄封装；虚表槽 off_6210C6C0[0x4c]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620949F0` | 19 | `sub_620949F0` | 薄封装；虚表槽 off_6210C6C0[0x50]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62094A10` | 930 | `sub_62094A10` | **列表/滚动列表控件的逐帧推进与条目布局**（B002 里第二复杂的一个，与 `0x62090EC0` 是兄弟实现）。 | verified |
| `0x62094DC0` | 95 | `sub_62094DC0` | 虚表槽 off_6210C6C0[0x48]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62094E20` | 72 | `sub_62094E20` | 虚表槽 off_6210C6C0[0x38]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62094E70` | 60 | `sub_62094E70` | 虚表槽 off_6210C6C0[0x34]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62094EB0` | 10 | `sub_62094EB0` | `return *(this[34] + 16);` —— 经二级指针取字段。 | verified |
| `0x62094EC0` | 11 | `sub_62094EC0` | [库] CRT/STL 运行库代码（11B） | library |
| `0x62094ED0` | 53 | `sub_62094ED0` | 3 参转发到 `sub_62092FA0`。 | verified |
| `0x62094F10` | 53 | `sub_62094F10` | 3 参转发到 `sub_620930A0`（与上一个同大小、不同下游，是一对）。 | verified |
| `0x62094F50` | 11 | `sub_62094F50` | `return sub_62092BC0(this[34]);` —— 把 `this[34]` 交给下游。 | verified |
| `0x62094F60` | 19 | `sub_62094F60` | `return sub_62092AC0(this[34], a2);` | verified |
| `0x62094F80` | 14 | `sub_62094F80` | `return (*this[34] >> 1) & 1;` —— 取 `*this[34]` 的 bit1。 | verified |
| `0x62094F90` | 293 | `sub_62094F90` | 2 个下游 `sub_6208C3E0` + STL（`std::_Xlen`、`string::_Tidy`）； | verified |
| `0x620950C0` | 1412 | `sub_620950C0` | **把「控件当前视觉状态」合成为一条 40 字节的绘制条目**（本批最大、最像业务的一个）。 | verified |
| `0x62095650` | 24 | `sub_62095650` | 薄包装，直接 `return sub_62093C50();`（无参转发）。 | verified |
| `0x62095670` | 24 | `sub_62095670` | 24B 空壳转发器，无参数，直接 `return sub_62093CA0()`；被 `?OnLButtonUp@CGMan@@SAXIUtagPOINT@@@Z` 调用，目标函数调 PostMessageA + ReleaseCapture，即「鼠标左键抬起 → 释放捕获并向窗口发消息」的入口壳。 | verified |
| `0x62095690` | 24 | `sub_62095690` | 转发器，签名 `(int a1, struct tagPOINT a2)` → `sub_62093E10(a1, a2)`；POINT 按值压栈转发，承接鼠标移动坐标。 | verified |
| `0x620956B0` | 24 | `sub_620956B0` | 24B 空壳转发器 → `sub_62093D60()`；目标仅 27B 且只调 ReleaseCapture，即「右键按下先释放当前捕获」。 | verified |
| `0x620956D0` | 19 | `sub_620956D0` | 19B 转发器 `(int a1, int a2)` → `sub_62093B80(a1,a2)`；目标调 GetKeyState，即按键/修饰键状态查询的入口壳（参数疑似 vk + 修饰键掩码）。 | verified |
| `0x620956F0` | 77 | `sub_620956F0` | 链表清空。从 `this+4` 取头哨兵，遍历 `for(i=*v2; i!=v2)` 逐个摘链（标准双向环摘除：`*v4[1]=*v4; (*v4)[1]=v4[1]`）后 `sub_6209E820` 释放节点，最后释放哨兵并把 `this+4/this+8` 置 0、返回 0。 | verified |
| `0x62095740` | 5 | `sub_62095740` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62095750` | 16 | `sub_62095750` | 一次性分配 452 字节（`sub_620AB422(452)`）并存入全局 `dword_62123170`，返回该指针；无参数、无判空。经 5B 跳板 `sub_62095740` 被调用，属「全局单例缓冲/对象构造」初始化。 | verified |
| `0x62095760` | 87 | `sub_62095760` | 单节点插入。分配 12 字节（0xCu）节点，`*v6=a3`（前驱）、`v6[1]=a3[1]`，回填 `a3[1]=v6`、`*v6[1]=v6` 完成双向环拼接，`v6[2]=*a4` 存值，`++this[2]` 计数，结果写回 `*a2`。 | verified |
| `0x620957C0` | 68 | `sub_620957C0` | 区间删除 `[a3,a4)`：循环摘链 + `sub_6209E820` 释放，每轮 `--this[2]`，结束后 `*a2 = i`（返回区间末端迭代器）。 | verified |
| `0x62095810` | 33 | `sub_62095810` | 求元素个数：`this[1]` 为空返回 0，否则 `(this[2]-this[1])/72`。即 72 字节定长元素的 vector 长度。 | verified |
| `0x62095840` | 729 | `sub_62095840` | 72 字节元素的「填 n 个相同值」插入，三路分支：①尾部容量够且插入点在后段 → 用 `sub_62097C20` 搬移后 `sub_62091EB0` 赋值；②容量够、插入点在中段 → 前后两段分别搬移；③容量不足 → `sub_6209E7B0(72*新容量)` 重新分配、逐元素搬移、释放旧块并更新 `this[1..3]`。 | verified |
| `0x62095B20` | 76 | `sub_62095B20` | 区间删除：把 `[a3,end)` 元素逐个 `sub_62091EB0` 前移到 `a2` 起始处，再对剩下的尾巴逐个 `sub_62092120` 析构，最后 `this[2] = 新尾`。 | verified |
| `0x62095B70` | 829 | `sub_62095B70` | 40 字节元素的区间插入 `[a3,a4)`。与 0x62095840 同构但元素宽 40：容量够时用 `qmemcpy(...,0x28)` 后移/前移，不足时 `sub_6209E7B0(40*新容量)` 重建并三次 memcpy 拼接，最后更新 `this[1..3]`。**注意此处 `result` 在部分分支未赋值即返回（IDA 反编译痕迹），说明存在以 EAX 残留值返回的路径，移植时不可依赖该返回值。** | verified |
| `0x62095EB0` | 58 | `sub_62095EB0` | 把 `[a1,a2)` 的 40 字节元素逐个拷到 `a3` 起，返回目标末端指针；`a1==a2` 时直接返回 `a3`。是 40 字节 vector 的搬移原语，唯一调用者 0x62091EB0。 | verified |
| `0x62095EF0` | 14 | `sub_62095EF0` | 取容器首元素 `*a2 = *this[1]`（`this[1]` 为哨兵/头结点指针，取其 next 域），即 `begin()` 语义的 14 字节内联实例。 | verified |
| `0x62095F00` | 574 | `sub_62095F00` | 红黑树插入（哨兵 `dword_6212319C`，节点 0x30 字节、键在 node+12 即 `v8[3]`）。先二分下降定位（`v5 = *a3 < v8[3]`），再按 `this+8`（是否允许多键）分支：唯一键路径调 `sub_62097210` 建节点 + `sub_62097C70` 拷键，随后标准 RB 插入修复循环（`sub_62097150`/`sub_620971B0` 左右旋 + 颜色翻转），最后把根染黑；返回 `{node, inserted}`。 | verified |
| `0x62096140` | 206 | `sub_62096140` | 树区间删除 `[a3,a4)`。若区间覆盖全树（`a3==*root && a4==root`）走快路径：递归 `sub_62096A10` 整棵销毁 + 释放节点，重置 root/header 并 `this[3]=0`；否则用后继迭代（`sub_62096CC0` 取最小 / 父链上溯）逐个 `sub_62096570` 删除。 | verified |
| `0x62096210` | 104 | `sub_62096210` | 在哨兵 `0x6212319C` 的树上做下界查找：下降时 `v4[3] >= *a3` 则记 `v5=v4` 并走左，否则走右；结束若 `v5==header` 或 `*a3 < v5[3]` 则回退为 header。即「返回首个键 ≥ 查找键的节点，无则 header」。 | verified |
| `0x62096280` | 67 | `sub_62096280` | 树迭代器自增：右子树非空则取右子树最左；否则沿父链上溯直到当前不是父的右孩子，父为 header 时特判修正。标准 RB 中序后继。被 5 处调用，是本批次扇入最高的通用原语之一。 | verified |
| `0x620962D0` | 87 | `sub_620962D0` | 与 `0x62095760` 逐字节同构的 12 字节节点链表插入（分配→双向环拼接→存值→`++this[2]`），但调用者不同（`0x62092D50`），属**同一 list 模板的第二个实例**或不同容器对象复用同一代码。 | verified |
| `0x62096330` | 52 | `sub_62096330` | 单节点删除：`*(a3[1]) = *a3; *( *a3 + 4 ) = a3[1]` 摘链，`sub_6209E820(a3)` 释放，`--this[2]`，`*a2 = 被删节点的 next`。 | verified |
| `0x62096370` | 58 | `sub_62096370` | 4 参数（a1,a3,a4 三个节点 + 返回 a4）的指针重排：先令三处 `prev/next` 互指成环，再循环交换三节点的 `+4` 字段。ASM 为纯指针搬运、无分配无比较，属**链表节点换位/拼接原语**（`splice` 的底层重连步骤）。 | verified |
| `0x620963B0` | 15 | `sub_620963B0` | 迭代器前进一格：`v3=*this; *this = **this; *a2 = v3`，即保存旧节点并让游标指向其 next，返回旧值（`it++` 的后置形式内联）。 | verified |
| `0x620963C0` | 14 | `sub_620963C0` | 与 `0x62095EF0` 完全相同的 14 字节 `*a2 = *this[1]` 取首元素实现，为另一容器实例的 `begin()`。 | verified |
| `0x620963D0` | 104 | `sub_620963D0` | 与 `0x62096210` 同构的下界查找，但哨兵换成 `dword_62123194`，即**第二棵红黑树实例**（节点 0x18 字节）的 lower_bound。 | verified |
| `0x62096440` | 67 | `sub_62096440` | 与 `0x62096280` 同构的中序后继，哨兵 `dword_62123194`；被 3 处调用。 | verified |
| `0x62096490` | 22 | `sub_62096490` | 组装 5 字节结果结构：`*(_DWORD*)this = *a2`（节点指针）+ `this[4] = *a3`（成功标志字节），即 `pair<iterator,bool>` 的构造/拷贝辅助。 | verified |
| `0x620964B0` | 127 | `sub_620964B0` | 带子容器的节点删除：摘链（`*a3[1]=*a3; *( *a3+4 )=a3[1]`），再把 `a3[3]` 指向的子链表逐节点 `sub_62096530` 拆掉，释放子容器与节点本身，`--this[2]`。说明元素本身是个「挂着一个小 list」的复合对象（疑似 map 的 bucket/values 列表）。 | verified |
| `0x62096530` | 52 | `sub_62096530` | 与 `0x62096330` 伪 C 逐字相同的单节点摘链+释放+计数递减，属另一 list 实例。 | verified |
| `0x62096570` | 1021 | `sub_62096570` | 红黑树单节点删除 + 完整再平衡（本批次最大函数）。由 `sub_62096280` 求后继、`std::_Lockit` 加锁保护整段，含「被删节点有无左孩子」两大分支的移植/旋转/着色修复，末尾 `sub_6209E820` 释放节点、`--this[3]`。 | verified |
| `0x62096970` | 5 | `sub_62096970` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62096980` | 5 | `sub_62096980` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62096990` | 3 | `nullsub_18` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620969A0` | 32 | `sub_620969A0` | 虚表槽 off_6210C6C0[0x20]；无内部调用者（入口/回调/导出） | evidence |
| `0x620969C0` | 6 | `sub_620969C0` | 极小桩函数；虚表槽 off_6210C6C0[0x24]；无内部调用者（入口/回调/导出） | evidence |
| `0x620969D0` | 3 | `sub_620969D0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620969E0` | 6 | `__RTC_NumErrors_1` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620969F0` | 6 | `sub_620969F0` | 极小桩函数；虚表槽 off_6210C6C0[0x40]；无内部调用者（入口/回调/导出） | evidence |
| `0x62096A00` | 6 | `sub_62096A00` | 极小桩函数；虚表槽 off_6210C6C0[0x44]；无内部调用者（入口/回调/导出） | evidence |
| `0x62096A10` | 59 | `sub_62096A10` | 递归销毁整棵子树：对每个节点先 `sub_62096A10(v3[2])` 递归右子树，再释放自身——标准 `_Erase`/析构的递归遍历。**注意伪 C 显示 `sub_62096A10` 出现在自身调用者列表中（递归）。** | verified |
| `0x62096A50` | 613 | `sub_62096A50` | 树插入的实际建点与再平衡例程：`sub_6209E7B0(0x30)` 建节点、`v6[1]=a4`（父）、`v6[11]=0`（红）、`sub_62097C70` 拷键，挂到父节点左右侧，再走 RB 插入修复循环（左右旋 + 颜色翻转），最后根染黑，返回新节点。 | verified |
| `0x62096CC0` | 25 | `sub_62096CC0` | 返回子树最大节点：从 `*a1` 起沿 `*i`（左指针域，据 IDA 偏移推断）一直走到底。被 `0x62096140` 用于求后继。 | verified |
| `0x62096CE0` | 81 | `sub_62096CE0` | 与 `0x62096280` 同族但多一层判断：先看 `node[11]`（颜色/标志）与 header 关系，再决定走「右子树最左」或「父链上溯」或「取 node[2]」。被 3 处调用。 | verified |
| `0x62096D40` | 68 | `sub_62096D40` | 与 `0x620957C0` 逐字相同的区间摘链释放循环（含 `--this[2]`、`*a2 = i`），另一 list 实例。 | verified |
| `0x62096D90` | 574 | `sub_62096D90` | 与 `0x62095F00` 同构的红黑树插入，但为**第二棵树实例**：哨兵 `dword_62123194`，节点 0x18 字节（`sub_62097910` 的 ASM 为 `push 18h`），子树标志位在 node+20。同样含下降定位 + 两条插入分支 + RB 修复循环 + 根染黑。 | verified |
| `0x62096FD0` | 206 | `sub_62096FD0` | 与 `0x62096140` 同构的树区间删除（哨兵 0x62123194）：全树覆盖时用 `sub_62097630` 递归销毁走快路径，否则经 `sub_620970A0` 求后继逐个 `sub_62097230` 删除。 | verified |
| `0x620970A0` | 25 | `sub_620970A0` | 与 `0x62096CC0` 逐字相同、哨兵为 `0x62123194` 的子树最大值查找。 | verified |
| `0x620970C0` | 81 | `sub_620970C0` | 与 `0x62096CE0` 逐字相同、哨兵为 `0x62123194`、标志位取 node+20 的迭代器自增。 | verified |
| `0x62097120` | 45 | `sub_62097120` | 直接返回节点指针版本的下界查找：`result = this[1]`（header）起，沿 `v3[3] >= *a2` 走左并记 `result`，否则走右，返回 `result`。与 0x62096210 同一语义但**不做边界回退**，调用方拿到的是 header 或有效节点。 | verified |
| `0x62097150` | 82 | `sub_62097150` | 红黑树左旋：把 `*this[1]` 树的某节点 a2 的右孩子提上来，`a2[8]=结果[0]`、回指父、更新父的左右指针、父为 header 时修正 root，最后双向接回 a2。是 0x62095F00 修复循环的核心原语（其配对右旋为 `sub_620971B0`，不在本批）。 | verified |
| `0x620971B0` | 86 | `sub_620971B0` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62097210` | 27 | `sub_62097210` | 2 个下游含 **`sub_6209E7B0`（new）**。与 `0x62097910` 同尺寸同下游 —— 孪生体。 | verified |
| `0x62097230` | 1021 | `sub_62097230` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x62097630` | 59 | `sub_62097630` | [库] CRT/STL 运行库代码（59B） | library |
| `0x62097670` | 613 | `sub_62097670` | [库] CRT/STL 运行库代码（613B） | library |
| `0x620978E0` | 45 | `sub_620978E0` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62097910` | 27 | `sub_62097910` | 同 `0x62097210` 结构，**汇编显示 `push 18h` = 分配 24 字节**。 | verified |
| `0x62097930` | 82 | `sub_62097930` | [库] CRT/STL 运行库代码（82B） | library |
| `0x62097990` | 86 | `sub_62097990` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620979F0` | 45 | `sub_620979F0` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62097A20` | 101 | `sub_62097A20` | [库] CRT/STL 运行库代码（101B） | library |
| `0x62097A90` | 115 | `sub_62097A90` | [库] CRT/STL 运行库代码（115B） | library |
| `0x62097B10` | 22 | `sub_62097B10` | `return *a1 == *a2;` —— 比较两个指针指向的值是否相等（**判等谓词**， | verified |
| `0x62097B30` | 179 | `sub_62097B30` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x62097BF0` | 1 | `nullsub_17` | [跳板] 转发到目标函数（1B） | thunk |
| `0x62097C00` | 24 | `sub_62097C00` | 薄封装；被 1 处调用 | opaque |
| `0x62097C20` | 67 | `sub_62097C20` | **读出，空指针保护的转发**： | verified |
| `0x62097C70` | 24 | `sub_62097C70` | **读出，最短最确定**： | verified |
| `0x62097C90` | 23 | `sub_62097C90` | **读出，最短最确定**： | verified |
| `0x62097CB0` | 185 | `sub_62097CB0` | [库] CRT/STL 运行库代码（185B） | library |
| `0x62097D70` | 27 | `sub_62097D70` | [库] CRT/STL 运行库代码（27B） | library |
| `0x62097D90` | 197 | `sub_62097D90` | [库] CRT/STL 运行库代码（197B） | library |
| `0x62097E60` | 27 | `sub_62097E60` | [库] CRT/STL 运行库代码（27B） | library |
| `0x62097E80` | 274 | `sub_62097E80` | 被 1 处调用 | opaque |
| `0x62097FA0` | 44 | `unknown_libname_9` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62097FD0` | 111 | `sub_62097FD0` | 调用 ??0CMem@@QAE@XZ；调用 1 个内部函数；被 4 处调用 | evidence |
| `0x62098040` | 30 | `sub_62098040` | 同型 dtor，析构体 `sub_62098060`。 | verified |
| `0x62098060` | 97 | `sub_62098060` | 调用 ??1CMem@@UAE@XZ；调用 1 个内部函数；被 1 处调用 | evidence |
| `0x620980D0` | 133 | `sub_620980D0` | 调用 ??0CMem@@QAE@ABV0@@Z；调用 1 个内部函数；被 3 处调用 | evidence |
| `0x62098160` | 79 | `sub_62098160` | 调用 ??4CMem@@QAEAAV0@ABV0@@Z；无内部调用者（入口/回调/导出） | evidence |
| `0x620981B0` | 1083 | `sub_620981B0` | **A 套（`dword_6210C730`）的纹理创建总入口**：签名 `(this, a2, const char *a3)`。 | verified |
| `0x620985F0` | 346 | `sub_620985F0` | 2 个下游含 `sub_620CB61A`；引用 | verified |
| `0x62098750` | 315 | `sub_62098750` | **`this` 类型显式为 `struct tagRECT *`**（Win32 矩形结构）。 | verified |
| `0x62098890` | 912 | `sub_62098890` | **本批最大**，12 个下游： | verified |
| `0x62098C20` | 34 | `sub_62098C20` | 被 1 处调用 | opaque |
| `0x62098C70` | 402 | `sub_62098C70` | A 套的**加锁/取表面**：调 `sub_620995C0`（已实证为 `IsIdentityMatrix4x4` 判定） | verified |
| `0x62098E10` | 200 | `sub_62098E10` | A 套的解锁/刷新：调 `sub_62098890`（行转换族的总调度，我在 `0f30dea980a4` 里见过它的 | verified |
| `0x62098EE0` | 51 | `sub_62098EE0` | A 套小工具，`(this, a2, a3)` 三参，无下游调用（纯字段计算）。 | verified |
| `0x62098F20` | 156 | `sub_62098F20` | 同 `0x62094F90` 指纹（`sub_6208C3E0` + 同 2 个 STL 具名 + `~2` 掩码）， | verified |
| `0x62098FC0` | 330 | `sub_62098FC0` | 从按行描述的矩形块列表生成**1 bit/像素的占用掩码位图**： | verified |
| `0x62099110` | 113 | `sub_62099110` | 按 dword 逐元素 `dst[i] = mask & src[i]`（掩码 AND 合成），末尾若 `a8` 再补一个元素； | verified |
| `0x62099190` | 117 | `sub_62099190` | `0x62099110` 的 16 位元素版本：`*dst++ = a7 & *src++`，逐 word 做掩码 AND。 | verified |
| `0x62099210` | 213 | `sub_62099210` | 16 位源 → 32 位目标，每个 4 bit 通道**左移 4 位**展开成 8 bit： | verified |
| `0x620992F0` | 224 | `sub_620992F0` | 与 `0x62099210` 同一公式，但写指针与源指针的推进方式不同（按 dword 递增写、word 递增读）， | verified |
| `0x620993D0` | 213 | `sub_620993D0` | A1R5G5B5 → 32 位：`dst = mask & (8*(v&0x1F | 8*(v&0x3E0 | 8*(v&0x7C00 | ((v&0x8000)<<7)))))` | verified |
| `0x620994B0` | 224 | `sub_620994B0` | `0x620993D0` 的"dst 步长 4 / src 步长 2"特化版。 | verified |
| `0x62099590` | 44 | `unknown_libname_10` | [库] CRT/STL 运行库代码（44B） | library |
| `0x620995C0` | 257 | `sub_620995C0` | 判定 16 个 float 是否为单位矩阵：对角线 3 处必须位等于 `0x3F800000`（1.0f）， | verified |
| `0x620996D0` | 5 | `sub_620996D0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620996E0` | 16 | `sub_620996E0` | 分配 452 B 存进 `dword_621231A0` —— 编译器生成的全局对象静态初始化桩（`_cinit` 表项）。 | verified |
| `0x620996F0` | 96 | `sub_620996F0` | `Alloc` 一块 0xC4 B 的元素后调 **`sub_620980D0`** 深拷贝 —— 正是我在批次 | verified |
| `0x62099750` | 6 | `sub_62099750` | 6 B 常量桩，`return N;`（`mov eax, imm` + `retn`）。 | verified |
| `0x62099760` | 5 | `sub_62099760` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62099770` | 6 | `__RTC_NumErrors_3` | **CRT 运行时检查函数**，`return 4;`。具名符号 `__RTC_NumErrors` 的第 3 份实例。 | verified |
| `0x62099780` | 6 | `sub_62099780` | 6 B 常量桩，`return N;`。 | verified |
| `0x62099790` | 6 | `sub_62099790` | 6 B 常量桩，`return N;`。 | verified |
| `0x620997A0` | 18 | `sub_620997A0` | 单字段 getter，无下游。 | verified |
| `0x620997C0` | 24 | `sub_620997C0` | `CMem` 派生类构造函数：调 `CMem::CMem`，再把 `+20/+24/+28` 三个 dword 清零（块表指针区间）。 | verified |
| `0x620997E0` | 40 | `sub_620997E0` | 拷贝构造：`CMem::CMem(this, a2)` + 复制 `a2` 的 `+20/+24/+28`（块表三件套）。 | verified |
| `0x62099810` | 44 | `sub_62099810` | 赋值运算符：`this != a2` 时 `CMem::operator=` 再复制 `+20/+24/+28`。 | verified |
| `0x62099840` | 72 | `sub_62099840` | 从外部 `CMem` 拷入整块图像数据：源指针取 `*(a2+12)`，长度取 `hdr[hdr[2]+10]` | verified |
| `0x62099890` | 38 | `sub_62099890` | 定位**第 0 个数据块**：`this[6] = base + blockTable[base[16]]`，`this[7]=0`，返回块头 +8（跳过 8 B 头）。 | verified |
| `0x620998C0` | 114 | `sub_620998C0` | **按概率挑一个变体块**：遍历 `blockCount` 个块，取 `(unsigned __int8)rand()` | verified |
| `0x62099940` | 52 | `sub_62099940` | 按索引 `a2` 定位数据块：越界返回 0，否则 `this[6] = base + blockTable[a2]`、`this[7]=0`、返回块头+8。 | verified |
| `0x62099980` | 64 | `sub_62099980` | 枚举下一块：`this[7]++`，未越界返回 `&blkTable[2*idx+2]`； | verified |
| `0x620999E0` | 118 | `sub_620999E0` | D3D 纹理对象构造：`sub_6208C770(this, device)`（基类，登记设备/建全局单例）， | verified |
| `0x62099A60` | 30 | `sub_62099A60` | 虚表槽 off_6210C7F0[0x04]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62099A80` | 408 | `sub_62099A80` | 纹理对象拷贝构造：`sub_6208CA30`（基类）+ 拷 `+124` 的 0x28 B 头 + `CMemSeq` 拷贝构造 + | verified |
| `0x62099C20` | 6 | `??1CMem@@UAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62099C30` | 255 | `sub_62099C30` | 纹理对象赋值运算符：`this != a2` 时清 bit12、拷 `+124` 的 0x28 B、`CMemSeq::operator=`、 | verified |
| `0x62099D30` | 173 | `sub_62099D30` | 纹理对象析构体：对 `+208` 数组每个元素调 `vtable[+4](1)` 释放、`free` 数组并清 | verified |
| `0x62099DE0` | 1089 | `sub_62099DE0` | 大型函数；调用 ??0CMem@@QAE@XZ, ??1CMem@@UAE@XZ, ?Alloc@CMem@@QAEPAXI@Z, SetRectEmpty；虚表槽 off_6210C7F0[0x0c]；调用 11 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A230` | 94 | `sub_6209A230` | 虚表槽 off_6210C7F0[0x18]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A290` | 488 | `sub_6209A290` | 调用 SetRectEmpty；虚表槽 off_6210C7F0[0x28]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A480` | 50 | `sub_6209A480` | 虚表槽 off_6210C7F0[0x48]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A4C0` | 39 | `sub_6209A4C0` | 虚表槽 off_6210C7F0[0x38]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A4F0` | 3 | `sub_6209A4F0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x6209A500` | 36 | `sub_6209A500` | 虚表槽 off_6210C7F0[0x1c]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A530` | 53 | `sub_6209A530` | 虚表槽 off_6210C7F0[0x4c]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A570` | 436 | `sub_6209A570` | 调用 ??0CMem@@QAE@XZ, ??1CMem@@UAE@XZ, ??4CMem@@QAEAAV0@ABV0@@Z, ?Alloc@CMem@@QAEPAXI@Z；虚表槽 off_6210C7F0[0x50]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A730` | 18 | `sub_6209A730` | 薄封装；虚表槽 off_6210C7F0[0x60]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A750` | 18 | `sub_6209A750` | 薄封装；虚表槽 off_6210C7F0[0x64]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A770` | 239 | `sub_6209A770` | 虚表槽 off_6210C7F0[0x2c]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209A860` | 56 | `sub_6209A860` | 取序列第 0 块数据头，失败返回 **`-249167359`**（负 HRESULT 风格错误码）； | verified |
| `0x6209A8F0` | 8 | `sub_6209A8F0` | [跳板] 转发到目标函数（8B） | thunk |
| `0x6209A930` | 19 | `sub_6209A930` | 指针区间 `[this[1], this[2])` 的元素个数 `(end-begin)>>2`；begin 为空返回 0。 | verified |
| `0x6209A950` | 67 | `sub_6209A950` | 销毁一个**每元素 20 B（5 dword）的多态对象数组**：对每元素调 `(**i)(i,0)`（虚析构）， | verified |
| `0x6209A9A0` | 521 | `sub_6209A9A0` | 4 字节元素向量的 `insert(pos, count, value)` 全展开：容量够且尾距≥count → | verified |
| `0x6209ABB0` | 50 | `sub_6209ABB0` | `Vector_insert_Dword` 的辅助：把 `[a3, this[2])` 这段平移到 `a2` 起，并更新 `this[2]=新尾`。 | verified |
| `0x6209ABF0` | 17 | `sub_6209ABF0` | 单 dword 拷贝（目标非空才写），返回目标。与 `0x62084320` 逐指令相同，是另一个实例化。 | verified |
| `0x6209AC10` | 78 | `sub_6209AC10` | `CMem` 派生对象的拷贝构造：`CMem::CMem(a1,a2)` 后把 vtable 换成 `off_6210C858`。 | verified |
| `0x6209AC80` | 44 | `unknown_libname_11` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6209ACB0` | 5 | `sub_6209ACB0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6209ACC0` | 16 | `sub_6209ACC0` | 分配 452 B 存进 `dword_621231B0` —— 与 `0x620996E0` 同型的静态初始化桩。 | verified |
| `0x6209ACD0` | 96 | `sub_6209ACD0` | 虚表槽 off_6210C7F0[0x30]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x6209AD30` | 6 | `sub_6209AD30` | 极小桩函数；虚表槽 off_6210C7F0[0x24]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209AD40` | 6 | `__RTC_NumErrors_4` | [库] CRT/STL 运行库代码（6B） | library |
| `0x6209AD50` | 6 | `sub_6209AD50` | 极小桩函数；虚表槽 off_6210C7F0[0x40]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209AD60` | 6 | `sub_6209AD60` | 极小桩函数；虚表槽 off_6210C7F0[0x44]；无内部调用者（入口/回调/导出） | evidence |
| `0x6209AD70` | 25 | `sub_6209AD70` | 第二套纹理对象构造：`sub_6208C770(this, device)` 后挂 vtable `off_6210C890`。 | verified |
| `0x6209AD90` | 30 | `sub_6209AD90` | 与 `0x6208CA10` 同构（析构体换成 `sub_6209ADB0`），另一份实例化。 | verified |
| `0x6209ADB0` | 5 | `sub_6209ADB0` | [库] CRT/STL 运行库代码（5B） | library |
| `0x6209ADC0` | 42 | `sub_6209ADC0` | 第二套纹理对象的拷贝/模板构造：`sub_6208CA30`（基类）+ 拷 `a3+124` 的 0x28 B 头， | verified |
| `0x6209AE10` | 498 | `sub_6209AE10` | **B 套（`dword_6210C860`）的纹理创建总入口**，是 `0x620981B0` 的孪生体： | verified |
| `0x6209B010` | 255 | `sub_6209B010` | **D3D 像素格式协商**：bpp=16 → 依次试 `0x17`，bpp=24 → 依次试 `0x14`→`0x16`→`0x15`→`0x17`， | verified |
| `0x6209B110` | 292 | `sub_6209B110` | **从 CMem 数据块建 D3D 纹理/表面**：清 `right` 的 bit12 → `sub_6208D160(this,1)` | verified |
| `0x6209B240` | 883 | `sub_6209B240` | 逐行上传主体：`sub_6208EC60(this, idx, &info)` 取（锁）目标面， | verified |
| `0x6209B5E0` | 303 | `sub_6209B5E0` | B 套的对应实现，签名 `(const RECT *this, int *a2)`。 | verified |
| `0x6209B710` | 257 | `sub_6209B710` | B 套对应实现：调 `sub_6209B240`（已实证为 `TexObj2_UploadRows` 逐行上传）， | verified |
| `0x6209B820` | 41 | `sub_6209B820` | B 套的对应小工具，`0x62098EE0` 的孪生体（少 16 B，逻辑更简）。 | verified |
| `0x6209B850` | 111 | `sub_6209B850` | 24 bpp 源行 → 32 bpp 目标行，每像素 `dst = src24 | 0xFF000000` | verified |
| `0x6209B8C0` | 126 | `sub_6209B8C0` | 24 bpp → 24 bpp **原样拷贝**（逐字节 `word + byte`），两侧步长可不同。 | verified |
| `0x6209B940` | 205 | `sub_6209B940` | 24 bpp → 16 bpp RGB565：`dst = (R>>3) | ((G&0xFC)<<3) | ((B&0xF8)<<8)` 族 | verified |
| `0x6209BA10` | 101 | `sub_6209BA10` | 16 bpp → 16 bpp 原样拷贝（逐 word）。 | verified |
| `0x6209BA80` | 192 | `sub_6209BA80` | 16 bpp(RGB565 式) → 32 bpp：`8*(v&0x1F | 4*(v&0x7C0 | 8*(v&0xF800 | 0xFFFF0000)))`， | verified |
| `0x6209BB40` | 208 | `sub_6209BB40` | 16 bpp → 24 bpp：写 `word` = `8*(v&0x1F | 4*(v&0x7C0 | 8*(v&0xF800)))`， | verified |
| `0x6209BC10` | 44 | `unknown_libname_12` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6209BC40` | 5 | `sub_6209BC40` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6209BC50` | 16 | `sub_6209BC50` | [库] CRT/STL 运行库代码（16B） | library |
| `0x6209BC60` | 96 | `sub_6209BC60` | `0x620996F0` 的孪生体，但深拷贝走 **`sub_6209ADC0`**（我在 `0f30dea980a4` 里实证为 | verified |
| `0x6209BCC0` | 6 | `sub_6209BCC0` | 6 B 常量桩，`return N;`。 | verified |
| `0x6209BCD0` | 5 | `sub_6209BCD0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6209BCE0` | 6 | `__RTC_NumErrors_5` | CRT 运行时检查，`return 4;`，第 5 份实例。 | verified |
| `0x6209BCF0` | 6 | `sub_6209BCF0` | 6 B 常量桩，`return N;`。 | verified |
| `0x6209BD00` | 6 | `sub_6209BD00` | 6 B 常量桩，`return N;`。 | verified |
| `0x6209BD10` | 7 | `?GetProxy@InternalContextBase@details@Concurrency@@UAEPAUIThreadProxy@3@XZ` | **Microsoft Concurrency Runtime 的具名 getter**：`return this[39];` | verified |
| `0x6209BD20` | 48 | `sub_6209BD20` | 被 3 处调用 | opaque |
| `0x6209BD70` | 5 | `sub_6209BD70` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6209BD80` | 23 | `sub_6209BD80` | 薄封装；被 1 处调用 | opaque |
| `0x6209BDA0` | 5 | `sub_6209BDA0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6209BDB0` | 23 | `sub_6209BDB0` | 薄封装；被 1 处调用 | opaque |
| `0x6209BDD0` | 174 | `sub_6209BDD0` | 2 个下游含 `sub_620CB61A`；引用 | verified |
| `0x6209BE80` | 78 | `sub_6209BE80` | **读出，设备全局清空**： | verified |
| `0x6209BED0` | 329 | `sub_6209BED0` | **图集页对象构造 + 真实纹理创建**。①写 `*this=0`、`this[1]=a2`（页边长）、`BYTE+8/+9=a2`、`BYTE+0x10=0`； | verified |
| `0x6209C020` | 234 | `sub_6209C020` | 页对象析构。`this+12`（子树元素数）非 0 → 沿 `dword_621231F0` 中序遍历逐个 `sub_6209D730`（= `_EraseSubtree` 模板）+ free，重置 head 自环，再 `call sub_6209D1D0`（迭代器置 nil）； | verified |
| `0x6209C110` | 470 | `sub_6209C110` | **★ 图集页内 2D 位图伙伴分配器（核心算法）**。给定要放入的矩形 `(a2, a3)`： | verified |
| `0x6209C2F0` | 459 | `sub_6209C2F0` | **★ 生成图集页内的 UV 矩形记录（本子系统最关键的输出）**。 | verified |
| `0x6209C4C0` | 103 | `sub_6209C4C0` | 按索引取页表条目并做有效性校验：`sub_6209DD80(&a2)` 做下界搜索得候选节点， | verified |
| `0x6209C530` | 407 | `sub_6209C530` | **表面解锁 + 脏矩形回写**。读出： | verified |
| `0x6209C6D0` | 44 | `sub_6209C6D0` | `sub_6209C4C0` 取条目 → `qmemcpy(a3, entry, 0x30)` 拷 **48 字节**条目描述出去；取不到返回 `0xF1FFFFFF`。 | verified |
| `0x6209C700` | 37 | `sub_6209C700` | 调用 InterlockedIncrement（原子计数操作）；调用 1 个内部函数；被 2 处调用 | evidence |
| `0x6209C730` | 142 | `sub_6209C730` | **锁定页纹理表面并回填跨度信息（上传前的准备）**。 | verified |
| `0x6209C7C0` | 82 | `sub_6209C7C0` | 解锁：同样的三重前置检查 + `sub_6209C4C0`；若 `entry+0x38` 非 0 则 | verified |
| `0x6209C820` | 107 | `sub_6209C820` | 为条目创建/重建纹理。`if(*this) return 0;`（已有纹理直接成功）； | verified |
| `0x6209C890` | 5 | `sub_6209C890` | [跳板] 转发到目标函数（5B） | thunk |
| `0x6209C8A0` | 23 | `sub_6209C8A0` | `dword_621231D0 = 0; dword_621231D4 = 0; return 0;` —— 把图集页宽/页高清零（配合 `dword_621231E0` 复位）。 | verified |
| `0x6209C8C0` | 426 | `sub_6209C8C0` | **★ 纹理图集管理器初始化（页尺寸决策）**，带 SEH。 | verified |
| `0x6209CA70` | 155 | `sub_6209CA70` | 管理器关闭：`dword_621231E0=0` → `sub_6209BE80`（内部清理）→ `Release` 设备（`[vtbl+8]`）并清 `dword_621231E8`； | verified |
| `0x6209CB10` | 257 | `sub_6209CB10` | 单个页对象销毁：`if(*this){ call [vtbl+8]; *this=0; }`（`Release` 纹理）； | verified |
| `0x6209CC20` | 29 | `sub_6209CC20` | 引用包装类构造：`this[1]=0; this[2]=0; this[7..10]=0; *this = &off_6210C92C;`（**安装虚表 `0x6210C92C`**）。 | verified |
| `0x6209CC60` | 67 | `sub_6209CC60` | 从另一条目构造引用：拷 `this[1]=a2[1]`、`this[2]=a2[2]`、`qmemcpy(this+3, a2+3, 0x30)`、 | verified |
| `0x6209CCB0` | 70 | `sub_6209CCB0` | 引用赋值：自赋值短路 → `sub_6209CF60`（先 Release 旧引用）→ 拷 `[1]/[2]` + `0x30` 字节 → | verified |
| `0x6209CD00` | 11 | `sub_6209CD00` | `*this = &off_6210C92C; return sub_6209CF60();` —— 装虚表后 Release。 | verified |
| `0x6209CD10` | 580 | `sub_6209CD10` | **★ 主入口：为 `(a2, a3宽, a4高)` 取图集页，没有就建新页再分配**。 | verified |
| `0x6209CF60` | 152 | `sub_6209CF60` | 释放一个引用：若 `this[1]`（条目）与 `this[2]`（引用号）都存在，则 | verified |
| `0x6209D000` | 70 | `sub_6209D000` | `v1=this[1]`（条目）；若空返回 `0xF1FFFFF7`；若全局设备在且 `*v1`（纹理）非空 → | verified |
| `0x6209D050` | 38 | `sub_6209D050` | `if(this[1] && this[2]) return sub_6209C730(this[1], this[2], a2); else return 0xF1FFFFFF;` | verified |
| `0x6209D080` | 29 | `sub_6209D080` | `if(this[1] && this[2]) return sub_6209C7C0(this[1], this[2]); else return 0xF1FFFFFF;` | verified |
| `0x6209D0A0` | 173 | `sub_6209D0A0` | **设备丢失处理**：`if(dword_621231E8){ call[vtbl+8] 释放设备; dword_621231E8=0; }` | verified |
| `0x6209D150` | 121 | `sub_6209D150` | **设备重建：为所有已有页重新创建纹理**。`if(dword_621231E8) return 0;`（已有则跳过）； | verified |
| `0x6209D1D0` | 14 | `sub_6209D1D0` | `std::_Tree` 迭代器置 nil（`*a2 = *this[1]` 的 head 取值原语）。 | verified |
| `0x6209D1E0` | 206 | `sub_6209D1E0` | `_Tree::erase(first,last)` 的第二个类型实例，与 B004 的 `0x6208F770` **逐指令完全一致** | verified |
| `0x6209D2B0` | 14 | `sub_6209D2B0` | 迭代器 nil 辅助（与 `0x6209D1D0` 同族，模板参数不同）。 | verified |
| `0x6209D2C0` | 67 | `sub_6209D2C0` | `_Tree` 迭代器自减（中序前驱）的第二个实例。 | verified |
| `0x6209D310` | 22 | `sub_6209D310` | `pair` 构造原语第二实例。 | verified |
| `0x6209D330` | 1021 | `sub_6209D330` | `_Tree::erase(iter)` 的第二实例，与 B004 的 `0x6208FAD0` **逐指令完全一致（429 条指令）**， | verified |
| `0x6209D730` | 59 | `sub_6209D730` | 后序递归释放子树第二实例；**与 B004 的 `0x6208FF50` 逐指令完全一致**。 | verified |
| `0x6209D770` | 613 | `sub_6209D770` | `_Tree::_Insert` 第二实例；**与 B004 的 `0x6208F840` 逐指令完全一致（243 条指令）**。 | verified |
| `0x6209D9E0` | 206 | `sub_6209D9E0` | `_Tree::erase(first,last)` 第三实例；与 `0x6208F770`(B004) / `0x6209D1E0` 同体。 | verified |
| `0x6209DAB0` | 613 | `sub_6209DAB0` | `_Tree::_Insert` 第三实例；与 `0x6208F840`(B004) / `0x6209D770` 同体。 | verified |
| `0x6209DD20` | 25 | `sub_6209DD20` | 三字结构赋值第二实例。 | verified |
| `0x6209DD40` | 60 | `sub_6209DD40` | `_Tree` 下界搜索第二实例；**与 B004 的 `0x6208FED0` 逐指令完全一致**。 | verified |
| `0x6209DD80` | 45 | `sub_6209DD80` | 下界搜索第三实例（`cmp [ecx+0Ch], esi; jnb` 形态，键比较方向与 `0x6209DD40` 略异）。 | verified |
| `0x6209DDB0` | 25 | `sub_6209DDB0` | 沿左链走到底取最大节点（`_Max`）第二实例。 | verified |
| `0x6209DDD0` | 81 | `sub_6209DDD0` | `_Tree` 迭代器自增第二实例；**与 B004 的 `0x62090070` 逐指令完全一致**。 | verified |
| `0x6209DE30` | 1021 | `sub_6209DE30` | `_Tree::erase(iter)` 第三实例；与 `0x6208FAD0`(B004) / `0x6209D330` 同体。 | verified |
| `0x6209E230` | 59 | `sub_6209E230` | [库] CRT/STL 运行库代码（59B） | library |
| `0x6209E270` | 27 | `sub_6209E270` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x6209E290` | 81 | `sub_6209E290` | [库] CRT/STL 运行库代码（81B） | library |
| `0x6209E2F0` | 45 | `sub_6209E2F0` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6209E320` | 67 | `sub_6209E320` | [库] CRT/STL 运行库代码（67B） | library |
| `0x6209E370` | 45 | `sub_6209E370` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6209E3A0` | 45 | `sub_6209E3A0` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6209E3D0` | 17 | `sub_6209E3D0` | 薄封装；被 1 处调用 | opaque |
| `0x6209E3F0` | 17 | `sub_6209E3F0` | 单 dword 浅拷贝（目标非空才写），返回目标指针。与 `0x6209ABF0`/`0x62084320` 逐指令相同，又一个实例化。 | verified |
| `0x6209E410` | 234 | `sub_6209E410` | [库] CRT/STL 运行库代码（234B） | library |
| `0x6209E500` | 10 | `sub_6209E500` | 两段跳转胶水：调 `sub_6209E510` 后 `JUMPOUT(0x6209E520)`，编译器生成的反编译器残留（常见于 CRT 尾部）。 | verified |
| `0x6209E510` | 657 | `sub_6209E510` | **一次性初始化 6 套独立的内存池。** 每套的初始化序列完全相同： | verified |
| `0x6209E7B0` | 99 | `sub_6209E7B0` | **CRT 小对象分配器入口**：`Size<=0x40` → `sub_6209E890`（sbh 桶 16 档）、 | verified |
| `0x6209E820` | 80 | `sub_6209E820` | 释放入口：依次试 `sub_6209E8D0` / `sub_6209E980` / `sub_6209EA30`（三个桶的"归还"判定）， | verified |
| `0x6209E870` | 26 | `_DllMain@12` | DLL 入口：`fdwReason == DLL_PROCESS_ATTACH(1)` 时 `OutputDebugStringA(OutputString)`， | verified |
| `0x6209E890` | 61 | `sub_6209E890` | **从池取块（pop）。** | verified |
| `0x6209E8D0` | 84 | `sub_6209E8D0` | **归还块（push），含指针合法性校验 —— 本组最能说明池结构的函数。** | verified |
| `0x6209E930` | 66 | `sub_6209E930` | 与 `0x6209E890`/`0x6209E8D0` 逐字节同构，仅 `div` 的除数与上限不同 | verified |
| `0x6209E980` | 90 | `sub_6209E980` | **读出，256 字节块归还**： | verified |
| `0x6209E9E0` | 66 | `sub_6209E9E0` | **完整伪 C 逐行读出，是加锁的单向链表池分配**： | verified |
| `0x6209EA30` | 90 | `sub_6209EA30` | 同 `0x6209E980` 结构，`div(.., 512)`、容量上限 `128`、**`next` 在 `+508`**。 | verified |
| `0x6209EA90` | 66 | `sub_6209EA90` | **与 `0x6209E9E0` 严格同构，只是档位放大 4 倍**： | verified |
| `0x6209EAE0` | 88 | `sub_6209EAE0` | 同结构，`div(.., 2048)`、容量上限 `64`、**`next` 在 `+2044`**。 | verified |
| `0x6209ECC0` | 6 | `InterlockedIncrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECC6` | 6 | `InterlockedDecrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECCC` | 6 | `CloseHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECD2` | 6 | `CreateEventA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECD8` | 6 | `MultiByteToWideChar` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECDE` | 6 | `lstrcmpiA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECE4` | 6 | `ResetEvent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECEA` | 6 | `WaitForSingleObject` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECF0` | 6 | `SetEvent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECF6` | 6 | `WaitForMultipleObjects` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ECFC` | 6 | `FlushFileBuffers` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED02` | 6 | `SetFileTime` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED08` | 6 | `WriteFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED0E` | 6 | `SetFilePointer` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED14` | 6 | `ReadFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED1A` | 6 | `GetFileTime` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED20` | 6 | `GetFileSize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED26` | 6 | `GetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED2C` | 6 | `CreateFileA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED32` | 6 | `SetFileAttributesA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED38` | 6 | `GetFileAttributesA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED3E` | 6 | `lstrcpyA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED44` | 6 | `MulDiv` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED4A` | 6 | `InitializeCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED50` | 6 | `DeleteCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED56` | 6 | `LeaveCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED5C` | 6 | `EnterCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED62` | 6 | `IsDBCSLeadByteEx` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED68` | 6 | `lstrlenA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED6E` | 6 | `OutputDebugStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED74` | 6 | `ShowCursor` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED7A` | 6 | `IsWindow` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED80` | 6 | `PtInRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED86` | 6 | `GetClientRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED8C` | 6 | `SetWindowPos` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED92` | 6 | `GetWindowRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED98` | 6 | `PostMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209ED9E` | 6 | `ReleaseDC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDA4` | 6 | `GetDC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDAA` | 6 | `wsprintfA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDB0` | 6 | `SetRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDB6` | 6 | `SetRectEmpty` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDBC` | 6 | `OffsetRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDC2` | 6 | `CharNextExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDC8` | 6 | `CopyRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDCE` | 6 | `UnionRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDD4` | 6 | `CharPrevExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDDA` | 6 | `SetCursorPos` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDE0` | 6 | `ClientToScreen` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDE6` | 6 | `ScreenToClient` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDEC` | 6 | `GetCursorPos` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDF2` | 6 | `GetKeyState` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDF8` | 6 | `SetCapture` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EDFE` | 6 | `ReleaseCapture` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE04` | 6 | `CreateFontIndirectA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE0A` | 6 | `CreateCompatibleDC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE10` | 6 | `DeleteDC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE16` | 6 | `GetObjectA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE1C` | 6 | `GetObjectType` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE22` | 6 | `GetTextMetricsA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE28` | 6 | `SelectObject` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE2E` | 6 | `GetGlyphOutlineA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE34` | 6 | `CoCreateInstance` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE3A` | 6 | `?InstallIPFProc@@YAHXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE40` | 6 | `?UnInstallIPFProc@@YAXXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE46` | 6 | `??1CMem@@UAE@XZ_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE4C` | 6 | `?LoadToCMem@@YAKPBDPAVCMem@@@Z` | `IksBase.dll` 的 `LoadToCMem(char const*, CMem*)` 的 IAT 跳转桩：无条件跳到 | verified |
| `0x6209EE52` | 6 | `??0CMem@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE58` | 6 | `?Alloc@CMem@@QAEPAXI@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE5E` | 6 | `??1CIdxRead@@UAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE64` | 6 | `??0CIdxRead@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE6A` | 6 | `?GetIntFromIdx@CIdxRead@@QBEHH@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE70` | 6 | `?OpenSection@CIdxRead@@QBEHPBD@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE76` | 6 | `?Open@CIdxRead@@QAEHPBD@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE7C` | 6 | `?GetIntFromKey@CIdxRead@@QBEHPBD@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE82` | 6 | `?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE88` | 6 | `?impl_GetStrFromKey@CIdxRead@@IBEPBDPBDPAK@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE8E` | 6 | `??0CMem@@QAE@ABV0@@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE94` | 6 | `??4CMem@@QAEAAV0@ABV0@@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EE9A` | 6 | `?Free@CMem@@QAEXXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6209EEA0` | 156 | `??0_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit构造 | library |
| `0x6209EF3C` | 21 | `??1_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit 析构 | library |
| `0x6209EF51` | 90 | `?_Xlen@std@@YAXXZ` | [库] std::_Xlen | library |
| `0x6209EFAB` | 100 | `sub_6209EFAB` | `std::logic_error` 从字符串构造：`exception::exception(this, &"logic_error")`， | verified |
| `0x6209F00F` | 13 | `sub_6209F00F` | `return this[4]`（消息指针），为空返回 `&dword_6210C49C` | verified |
| `0x6209F01C` | 29 | `sub_6209F01C` | ★ **C++ 异常抛掷器**：在栈上构造 28 字节的 | verified |
| `0x6209F039` | 61 | `unknown_libname_13` | [库] CRT/STL 运行库代码（61B） | library |
| `0x6209F076` | 28 | `sub_6209F076` | 调 `unknown_libname_13`（IDA 未识别的 CRT 析构）后按 `arg&1` `free`。 | verified |
| `0x6209F092` | 93 | `sub_6209F092` | `std::logic_error` 拷贝构造：`exception::exception(this, a2)` + 拷 `+12` + `string::_Tidy` + | verified |
| `0x6209F0EF` | 61 | `unknown_libname_14` | [库] CRT/STL 运行库代码（61B） | library |
| `0x6209F12C` | 29 | `sub_6209F12C` | 栈上构造 `length_error`（`sub_6209F165`）， | verified |
| `0x6209F149` | 28 | `sub_6209F149` | `unknown_libname_15`/析构体 + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x6209F165` | 24 | `sub_6209F165` | 调 `sub_6209F092`（logic_error 拷贝构造）后把 vtable 换成 `std::length_error::\`vftable'`。 | verified |
| `0x6209F17D` | 90 | `?_Xran@std@@YAXXZ` | [库] std::_Xran | library |
| `0x6209F1D7` | 61 | `unknown_libname_15` | [库] CRT/STL 运行库代码（61B） | library |
| `0x6209F214` | 29 | `sub_6209F214` | 在栈上构造 `out_of_range` 临时对象（`sub_6209F24D`）， | verified |
| `0x6209F231` | 28 | `sub_6209F231` | 通用 scalar deleting destructor：调 `unknown_libname_15`（本类析构体）， | verified |
| `0x6209F24D` | 24 | `sub_6209F24D` | 同上套路，vtable 换 `std::out_of_range::\`vftable'`。 | verified |
| `0x6209F26D` | 206 | `?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAEAAV12@ABV12@II@Z` | [库] CRT/STL 运行库代码（206B） | library |
| `0x6209F33B` | 42 | `unknown_libname_16` | [库] CRT/STL 运行库代码（42B） | library |
| `0x6209F365` | 12 | `sub_6209F365` | `return atexit(nullsub_15)` —— 注册空析构，编译器为某个静态对象生成的 `_cinit` 桩。 | verified |
| `0x6209F37D` | 1 | `nullsub_19` | [跳板] 转发到目标函数（1B） | thunk |
| `0x6209F37E` | 45 | `?_JumpToContinuation@@YGXPAXPAUEHRegistrationNode@@@Z` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6209F3B2` | 7 | `sub_6209F3B2` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6209F3B9` | 7 | `sub_6209F3B9` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6209F3C0` | 7 | `sub_6209F3C0` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6209F3C7` | 79 | `?_UnwindNestedFrames@@YGXPAUEHRegistrationNode@@PAUEHExceptionRecord@@@Z` | [库] CRT/STL 运行库代码（79B） | library |
| `0x6209F416` | 54 | `___CxxFrameHandler` | [库] CRT/STL 运行库代码（54B） | library |
| `0x6209F44C` | 26 | `___CxxLongjmpUnwind@4` | [库] CRT/STL 运行库代码（26B） | library |
| `0x6209F466` | 84 | `?_CallCatchBlock2@@YAPAXPAUEHRegistrationNode@@PBU_s_FuncInfo@@PAXHK@Z` | [库] _CallCatchBlock2 | library |
| `0x6209F4BA` | 37 | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX2@Z` | [库] CatchGuardHandler | library |
| `0x6209F4DF` | 182 | `?_CallSETranslator@@YAHPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2PBU_s_FuncInfo@@H1@Z` | [库] _CallSETranslator | library |
| `0x6209F595` | 117 | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUTranslatorGuardRN@@PAX2@Z` | [库] TranslatorGuardHandler | library |
| `0x6209F60A` | 123 | `?_GetRangeOfTrysToCheck@@YAPBU_s_TryBlockMapEntry@@PBU_s_FuncInfo@@HHPAI1@Z` | [库] _GetRangeOfTrysToCheck | library |
| `0x6209F688` | 32 | `__global_unwind2` | [库] CRT/STL 运行库代码（32B） | library |
| `0x6209F6A8` | 34 | `__unwind_handler` | [库] CRT/STL 运行库代码（34B） | library |
| `0x6209F6CA` | 104 | `__local_unwind2` | [库] CRT/STL 运行库代码（104B） | library |
| `0x6209F732` | 35 | `__abnormal_termination` | [库] CRT/STL 运行库代码（35B） | library |
| `0x6209F755` | 9 | `__NLG_Notify1` | [库] CRT/STL 运行库代码（9B） | library |
| `0x6209F75E` | 24 | `__NLG_Notify` | [库] CRT/STL 运行库代码（24B） | library |
| `0x6209F776` | 23 | `__fpmath` | [库] CRT/STL 运行库代码（23B） | library |
| `0x6209F78D` | 1 | `nullsub_5` | [跳板] 转发到目标函数（1B） | thunk |
| `0x6209F78E` | 56 | `__cfltcvt_init` | [库] CRT/STL 运行库代码（56B） | library |
| `0x6209F7C6` | 16 | `sub_6209F7C6` | 读-改-写全局 `dword_621232F4`，返回旧值；标准 CRT 的"setter 返回 prev"模式 | verified |
| `0x6209F7D8` | 39 | `__ftol` | [库] CRT/STL 运行库代码（39B） | library |
| `0x6209F7FF` | 126 | `__onexit` | [库] CRT/STL 运行库代码（126B） | library |
| `0x6209F87D` | 18 | `_atexit` | [库] CRT/STL 运行库代码（18B） | library |
| `0x6209F88F` | 47 | `___onexitinit` | [库] CRT/STL 运行库代码（47B） | library |
| `0x6209F8BE` | 107 | `__beginthreadex` | [库] CRT/STL 运行库代码（107B） | library |
| `0x6209F929` | 101 | `__threadstartex@4` | [库] CRT/STL 运行库代码（101B） | library |
| `0x6209F9C5` | 48 | `__endthreadex` | [库] CRT/STL 运行库代码（48B） | library |
| `0x6209F9F7` | 128 | `??_M@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（128B） | library |
| `0x6209FA77` | 94 | `?__ArrayUnwind@@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（94B） | library |
| `0x6209FAD5` | 22 | `unknown_libname_17` | [库] CRT/STL 运行库代码（22B） | library |
| `0x6209FAEB` | 7 | `__purecall` | **CRT 纯虚调用处理器**：`_amsg_exit(0x19)`。具名符号 `_purecall`。 | verified |
| `0x6209FB00` | 821 | `_memcpy` | [库] CRT/STL 运行库代码（821B） | library |
| `0x6209FE40` | 189 | `__except_handler3` | [库] CRT/STL 运行库代码（189B） | library |
| `0x6209FEFD` | 27 | `__seh_longjmp_unwind@4` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6209FF18` | 139 | `_atol` | [库] CRT/STL 运行库代码（139B） | library |
| `0x6209FFA3` | 11 | `_atoi` | [库] CRT/STL 运行库代码（11B） | library |
| `0x6209FFAE` | 186 | `__atoi64` | [库] CRT/STL 运行库代码（186B） | library |
| `0x620A0068` | 37 | `_div` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620A008D` | 13 | `_srand` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620A009A` | 34 | `_rand` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620A00C0` | 47 | `__alloca_probe` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620A00F0` | 31 | `__allshl` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620A010F` | 233 | `sub_620A010F` | [库] CRT/STL 运行库代码（233B） | library |
| `0x620A01F8` | 18 | `_malloc` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620A020A` | 44 | `__nh_malloc` | [库] CRT/STL 运行库代码（44B） | library |
| `0x620A0236` | 252 | `sub_620A0236` | [库] CRT/STL 运行库代码（252B） | library |
| `0x620A0332` | 217 | `__CRT_INIT@12` | [库] CRT/STL 运行库代码（217B） | library |
| `0x620A040B` | 157 | `DllEntryPoint` | [库] CRT/STL 运行库代码（157B） | library |
| `0x620A04A8` | 51 | `__amsg_exit` | [库] CRT/STL 运行库代码（51B） | library |
| `0x620A04EC` | 28 | `sub_620A04EC` | `sub_620A05AE(this)`（`exception::~exception`）+ `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620A0508` | 61 | `??0exception@@QAE@ABQBD@Z` | [库] exception::exception构造 | library |
| `0x620A0545` | 74 | `??0exception@@QAE@ABV0@@Z` | [库] exception::exception构造 | library |
| `0x620A058F` | 31 | `??4exception@@QAEAAV0@ABV0@@Z` | MSVC6 STL 全局 `::exception` 的赋值运算符。`this != a2` 时先调 | verified |
| `0x620A05AE` | 22 | `sub_620A05AE` | `exception` 析构：挂 `exception::\`vftable'`，若 `this[2]`（拥有消息缓冲）非空则 `CRT_Delete(this+4)`。 | verified |
| `0x620A05C4` | 13 | `?what@exception@@UBEPBDXZ` | 返回 `this[1]`（消息指针），为空时返回字面量 `"Unknown exception"`。 | verified |
| `0x620A05D1` | 41 | `??1type_info@@UAE@XZ` | [库] type_info::type_info 析构 | library |
| `0x620A05FA` | 28 | `??_Gtype_info@@UAEPAXI@Z` | `type_info::~type_info(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620A0616` | 27 | `??8type_info@@QBEHABV0@@Z` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620A0631` | 28 | `??9type_info@@QBEHABV0@@Z` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620A064D` | 31 | `?before@type_info@@QBEHABV1@@Z` | [库] type_info::before | library |
| `0x620A066C` | 4 | `sub_620A066C` | [跳板] 转发到目标函数（4B） | thunk |
| `0x620A0670` | 11 | `sub_620A0670` | `type_info` 构造：仅挂 `type_info::\`vftable'`，其余由子类填。 | verified |
| `0x620A067B` | 5 | `sub_620A067B` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620A0680` | 123 | `_strlen` | [库] CRT/STL 运行库代码（123B） | library |
| `0x620A06FC` | 31 | `__EH_prolog` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620A071B` | 58 | `__CxxThrowException@8` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620A0760` | 821 | `_memcpy_0` | [库] CRT/STL 运行库代码（821B） | library |
| `0x620A0A95` | 155 | `___InternalCxxFrameHandler` | [库] CRT/STL 运行库代码（155B） | library |
| `0x620A0B30` | 435 | `?FindHandler@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@EH1@Z` | [库] FindHandler | library |
| `0x620A0CE3` | 170 | `?FindHandlerForForeignException@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@HH1@Z` | [库] FindHandlerForForeignException | library |
| `0x620A0D8D` | 93 | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_ThrowInfo@@@Z` | [库] TypeMatch | library |
| `0x620A0DEA` | 158 | `___FrameUnwindToState` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620A0E88` | 22 | `unknown_libname_18` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620A0E9E` | 123 | `?CatchIt@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@PBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_TryBlockMapEntry@@H1E@Z` | [库] CatchIt | library |
| `0x620A0F19` | 283 | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PBU_s_FuncInfo@@PAXHK@Z` | [库] CallCatchBlock | library |
| `0x620A1034` | 42 | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | [库] ExFilterRethrow | library |
| `0x620A105E` | 452 | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PBU_s_HandlerType@@PBU_s_CatchableType@@@Z` | [库] BuildCatchObject | library |
| `0x620A1222` | 103 | `unknown_libname_19` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620A1289` | 35 | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | [库] AdjustPointer | library |
| `0x620A12B0` | 76 | `__CallSettingFrame@12` | [库] CRT/STL 运行库代码（76B） | library |
| `0x620A12FC` | 84 | `__mtinit` | [库] CRT/STL 运行库代码（84B） | library |
| `0x620A1350` | 30 | `__mtterm` | [库] CRT/STL 运行库代码（30B） | library |
| `0x620A136E` | 19 | `__initptd` | [库] CRT/STL 运行库代码（19B） | library |
| `0x620A1381` | 103 | `__getptd` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620A13E8` | 160 | `__freeptd` | [库] CRT/STL 运行库代码（160B） | library |
| `0x620A1488` | 6 | `GetCurrentThreadId` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620A148E` | 6 | `GetCurrentThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620A1494` | 97 | `?terminate@@YAXXZ` | [库] terminate | library |
| `0x620A14F5` | 24 | `?unexpected@@YAXXZ` | [库] unexpected | library |
| `0x620A150D` | 86 | `sub_620A150D` | CRT `terminate` 包装：建 `CPPEH_RECORD` + `_except_handler3` 的 SEH 帧， | verified |
| `0x620A1563` | 18 | `__setdefaultprecision` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620A1575` | 62 | `__ms_p5_test_fdiv` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620A15B3` | 41 | `__ms_p5_mp_test_fdiv` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620A15DC` | 90 | `__forcdecpt` | [库] CRT/STL 运行库代码（90B） | library |
| `0x620A1636` | 78 | `__cropzeros` | [库] CRT/STL 运行库代码（78B） | library |
| `0x620A1684` | 24 | `__positive` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620A169C` | 62 | `__fassign` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620A16DA` | 97 | `__cftoe` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620A173B` | 194 | `__cftoe2` | [库] CRT/STL 运行库代码（194B） | library |
| `0x620A17FD` | 85 | `__cftof` | [库] CRT/STL 运行库代码（85B） | library |
| `0x620A1852` | 167 | `__cftof2` | [库] CRT/STL 运行库代码（167B） | library |
| `0x620A18F9` | 147 | `__cftog` | [库] CRT/STL 运行库代码（147B） | library |
| `0x620A198C` | 81 | `__cfltcvt` | [库] CRT/STL 运行库代码（81B） | library |
| `0x620A19DD` | 37 | `__shift` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620A1A02` | 45 | `__cinit` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620A1A2F` | 17 | `_exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620A1A40` | 17 | `__exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620A1A51` | 15 | `__cexit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620A1A60` | 15 | `__c_exit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620A1A6F` | 163 | `_doexit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x620A1B14` | 9 | `__lockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620A1B1D` | 9 | `__unlockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620A1B26` | 26 | `__initterm` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620A1B40` | 815 | `sub_620A1B40` | [库] CRT/STL 运行库代码（815B） | library |
| `0x620A1E6F` | 238 | `sub_620A1E6F` | [库] CRT/STL 运行库代码（238B） | library |
| `0x620A1F5D` | 115 | `__dosmaperr` | [库] CRT/STL 运行库代码（115B） | library |
| `0x620A1FD0` | 9 | `__errno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620A1FD9` | 9 | `___doserrno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620A1FE2` | 317 | `sub_620A1FE2` | [库] CRT/STL 运行库代码（317B） | library |
| `0x620A211F` | 318 | `__XcptFilter` | [库] CRT/STL 运行库代码（318B） | library |
| `0x620A225D` | 58 | `_xcptlookup` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620A2297` | 117 | `__isctype` | [库] CRT/STL 运行库代码（117B） | library |
| `0x620A2310` | 52 | `__allmul` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620A2344` | 45 | `sub_620A2344` | ★ **读自身 PE 头的 Major/MinorSubsystemVersion**。 | verified |
| `0x620A2371` | 328 | `sub_620A2371` | [库] CRT/STL 运行库代码（328B） | library |
| `0x620A24B9` | 93 | `sub_620A24B9` | [库] CRT/STL 运行库代码（93B） | library |
| `0x620A2516` | 168 | `sub_620A2516` | [库] CRT/STL 运行库代码（168B） | library |
| `0x620A2690` | 72 | `___sbh_heap_init` | [库] CRT/STL 运行库代码（72B） | library |
| `0x620A26D8` | 43 | `___sbh_find_block` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620A2703` | 809 | `sub_620A2703` | [库] CRT/STL 运行库代码（809B） | library |
| `0x620A2A2C` | 777 | `___sbh_alloc_block` | [库] CRT/STL 运行库代码（777B） | library |
| `0x620A2D35` | 177 | `___sbh_alloc_new_region` | [库] CRT/STL 运行库代码（177B） | library |
| `0x620A2DE6` | 251 | `___sbh_alloc_new_group` | [库] CRT/STL 运行库代码（251B） | library |
| `0x620A2EE1` | 758 | `___sbh_resize_block` | [库] CRT/STL 运行库代码（758B） | library |
| `0x620A32A8` | 815 | `___sbh_heap_check` | [库] CRT/STL 运行库代码（815B） | library |
| `0x620A35D7` | 6 | `sub_620A35D7` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620A35F9` | 324 | `sub_620A35F9` | 引用 `dword_6211B948` + `off_6211B938`，常量 **`0x100000`**（1 MB）与 **`0x400000`**（4 MB）。 | verified |
| `0x620A373D` | 86 | `sub_620A373D` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620A3793` | 194 | `sub_620A3793` | [库] CRT/STL 运行库代码（194B） | library |
| `0x620A3855` | 87 | `sub_620A3855` | 在 CRT 堆段链表 `off_6211B938` 里线性找一个"包含 `a1` 且 `a1` 在 `[v3[4], v3[5])` 内"的段； | verified |
| `0x620A38AC` | 69 | `sub_620A38AC` | 给堆块盖校验戳：定位段表项 `+24`，把 `*a3`（原值）累加进去并清零 `*a3`， | verified |
| `0x620A38F1` | 520 | `sub_620A38F1` | [库] CRT/STL 运行库代码（520B） | library |
| `0x620A3AF9` | 292 | `sub_620A3AF9` | 在一个 240 B 的块描述符（`a1+248` 为上界）里扫空洞表： | verified |
| `0x620A3C1D` | 169 | `sub_620A3C1D` | 把某空洞的声明长度从 `*a3` 调整到 `a4`：变大则要求后续 62 字节内全是 0（连续空闲） | verified |
| `0x620A3E24` | 41 | `__mtinitlocks` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620A3E4D` | 108 | `__mtdeletelocks` | [库] CRT/STL 运行库代码（108B） | library |
| `0x620A3EB9` | 97 | `__lock` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620A3F1A` | 21 | `__unlock` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620A3F46` | 1 | `nullsub_20` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620A3F47` | 36 | `?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z` | [库] _set_new_handler | library |
| `0x620A3F6B` | 6 | `sub_620A3F6B` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620A3F71` | 27 | `__callnewh` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620A3F8C` | 444 | `__ioinit` | [库] CRT/STL 运行库代码（444B） | library |
| `0x620A4148` | 84 | `__ioterm` | [库] CRT/STL 运行库代码（84B） | library |
| `0x620A419C` | 185 | `__setenvp` | [库] CRT/STL 运行库代码（185B） | library |
| `0x620A4255` | 153 | `__setargv` | [库] CRT/STL 运行库代码（153B） | library |
| `0x620A42EE` | 436 | `_parse_cmdline` | [库] CRT/STL 运行库代码（436B） | library |
| `0x620A44A2` | 306 | `___crtGetEnvironmentStringsA` | [库] CRT/STL 运行库代码（306B） | library |
| `0x620A45D4` | 57 | `__FF_MSGBANNER` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620A460D` | 339 | `__NMSG_WRITE` | [库] CRT/STL 运行库代码（339B） | library |
| `0x620A47A0` | 7 | `_strcpy` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620A47B0` | 224 | `_strcat` | [库] CRT/STL 运行库代码（224B） | library |
| `0x620A4890` | 132 | `_strcmp` | [库] CRT/STL 运行库代码（132B） | library |
| `0x620A4914` | 70 | `?__CxxUnhandledExceptionFilter@@YGJPAU_EXCEPTION_POINTERS@@@Z` | [库] CRT/STL 运行库代码（70B） | library |
| `0x620A495A` | 17 | `sub_620A495A` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620A496B` | 13 | `sub_620A496B` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620A4978` | 28 | `?_ValidateRead@@YAHPBXI@Z` | [库] _ValidateRead | library |
| `0x620A4994` | 28 | `?_ValidateWrite@@YAHPAXI@Z` | [库] _ValidateWrite | library |
| `0x620A49B0` | 24 | `?_ValidateExecute@@YAHP6GHXZ@Z` | [库] _ValidateExecute | library |
| `0x620A49C8` | 23 | `_abort` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620A49DF` | 19 | `__statusfp` | [库] CRT/STL 运行库代码（19B） | library |
| `0x620A49F2` | 20 | `__clearfp` | [库] CRT/STL 运行库代码（20B） | library |
| `0x620A4A06` | 53 | `__control87` | [库] CRT/STL 运行库代码（53B） | library |
| `0x620A4A3B` | 22 | `__controlfp` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620A4A51` | 43 | `__fpreset` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620A4A7C` | 146 | `__abstract_cw` | [库] CRT/STL 运行库代码（146B） | library |
| `0x620A4B0E` | 137 | `__hw_cw` | [库] CRT/STL 运行库代码（137B） | library |
| `0x620A4B97` | 53 | `__abstract_sw` | [库] CRT/STL 运行库代码（53B） | library |
| `0x620A4BCC` | 8 | `__tolower` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620A4BD4` | 111 | `_tolower` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620A4C43` | 203 | `_tolower_0` | [库] CRT/STL 运行库代码（203B） | library |
| `0x620A4D0E` | 73 | `__ZeroTail` | [库] CRT/STL 运行库代码（73B） | library |
| `0x620A4D57` | 86 | `__IncMan` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620A4DAD` | 140 | `__RoundMan` | [库] CRT/STL 运行库代码（140B） | library |
| `0x620A4E39` | 27 | `__CopyMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620A4E54` | 12 | `__FillZeroMan` | [库] CRT/STL 运行库代码（12B） | library |
| `0x620A4E60` | 27 | `__IsZeroMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620A4E7B` | 141 | `__ShrMan` | [库] CRT/STL 运行库代码（141B） | library |
| `0x620A4F08` | 364 | `__ld12cvt` | [库] CRT/STL 运行库代码（364B） | library |
| `0x620A5074` | 22 | `sub_620A5074` | `return _ld12cvt(a1, a2, dword_6211DAE0)` —— 用 `dword_6211DAE0` 那张 `_LDBL12` 转换表做 12 字节长双精度转换。 | verified |
| `0x620A508A` | 22 | `sub_620A508A` | 同上，但用 `dword_6211DAF8`（`__ld12told` 那张表）。 | verified |
| `0x620A50A0` | 122 | `__ld12told` | [库] CRT/STL 运行库代码（122B） | library |
| `0x620A511A` | 45 | `sub_620A511A` | `__strgtold12(buf, &end, s, 0,0,0,0)` 先把字符串转成 12 字节长双，再 `sub_620A5074` 转 double。 | verified |
| `0x620A5147` | 46 | `__atoldbl` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620A5175` | 45 | `sub_620A5175` | 同上，但输出走 `sub_620A508A`（`__ld12told` 表），得 80 位 long double。 | verified |
| `0x620A51A2` | 119 | `__fptostr` | [库] CRT/STL 运行库代码（119B） | library |
| `0x620A5219` | 92 | `__fltout2` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620A5275` | 182 | `___dtold` | [库] CRT/STL 运行库代码（182B） | library |
| `0x620A5330` | 88 | `_memset` | [库] CRT/STL 运行库代码（88B） | library |
| `0x620A5388` | 7 | `__fptrap` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620A5391` | 329 | `___crtGetStringTypeA` | [库] CRT/STL 运行库代码（329B） | library |
| `0x620A54DA` | 23 | `_strtol` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620A54F1` | 517 | `_strtoxl` | [库] CRT/STL 运行库代码（517B） | library |
| `0x620A5720` | 188 | `_strchr` | [库] CRT/STL 运行库代码（188B） | library |
| `0x620A57E0` | 128 | `_strstr` | [库] CRT/STL 运行库代码（128B） | library |
| `0x620A5860` | 56 | `_strncmp` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620A5898` | 429 | `__setmbcp` | [库] CRT/STL 运行库代码（429B） | library |
| `0x620A5A45` | 74 | `_getSystemCP` | [库] CRT/STL 运行库代码（74B） | library |
| `0x620A5A8F` | 51 | `_CPtoLCID` | [库] CRT/STL 运行库代码（51B） | library |
| `0x620A5AC2` | 41 | `_setSBCS` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620A5AEB` | 389 | `_setSBUpLow` | [库] CRT/STL 运行库代码（389B） | library |
| `0x620A5C70` | 16 | `__getmbcp` | [库] CRT/STL 运行库代码（16B） | library |
| `0x620A5C80` | 28 | `___initmbctable` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620A5C9C` | 137 | `___crtMessageBoxA` | [库] CRT/STL 运行库代码（137B） | library |
| `0x620A5D30` | 254 | `_strncpy` | [库] CRT/STL 运行库代码（254B） | library |
| `0x620A5E2E` | 386 | `_signal` | [库] CRT/STL 运行库代码（386B） | library |
| `0x620A5FB0` | 98 | `_ctrlevent_capture@4` | [库] CRT/STL 运行库代码（98B） | library |
| `0x620A6012` | 386 | `_raise` | [库] CRT/STL 运行库代码（386B） | library |
| `0x620A6194` | 61 | `_siglookup` | [库] CRT/STL 运行库代码（61B） | library |
| `0x620A61DA` | 9 | `___pxcptinfoptrs` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620A61E3` | 582 | `_setlocale` | [库] CRT/STL 运行库代码（582B） | library |
| `0x620A6429` | 283 | `__setlocale_set_cat` | [库] CRT/STL 运行库代码（283B） | library |
| `0x620A6544` | 185 | `__setlocale_get_all` | [库] CRT/STL 运行库代码（185B） | library |
| `0x620A65FD` | 280 | `__expandlocale` | [库] CRT/STL 运行库代码（280B） | library |
| `0x620A6715` | 3 | `sub_620A6715` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620A6718` | 37 | `__strcats` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620A673D` | 204 | `___lc_strtolc` | [库] CRT/STL 运行库代码（204B） | library |
| `0x620A6809` | 83 | `___lc_lctostr` | [库] CRT/STL 运行库代码（83B） | library |
| `0x620A685C` | 548 | `___crtLCMapStringA` | [库] CRT/STL 运行库代码（548B） | library |
| `0x620A6A80` | 43 | `_strncnt` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620A6AAB` | 33 | `___addl` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620A6ACC` | 94 | `___add_12` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620A6B2A` | 46 | `___shl_12` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620A6B58` | 45 | `___shr_12` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620A6B85` | 199 | `___mtold12` | [库] CRT/STL 运行库代码（199B） | library |
| `0x620A6C4C` | 1185 | `___strgtold12` | [库] CRT/STL 运行库代码（1185B） | library |
| `0x620A711D` | 60 | `___STRINGTOLD` | [库] CRT/STL 运行库代码（60B） | library |
| `0x620A7159` | 659 | `_$I10_OUTPUT` | [库] CRT/STL 运行库代码（659B） | library |
| `0x620A73EC` | 8 | `__toupper` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620A73F4` | 111 | `_toupper` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620A7463` | 204 | `_toupper_0` | [库] CRT/STL 运行库代码（204B） | library |
| `0x620A752F` | 145 | `___init_time` | [库] CRT/STL 运行库代码（145B） | library |
| `0x620A75C0` | 846 | `__get_lc_time` | [库] CRT/STL 运行库代码（846B） | library |
| `0x620A790E` | 400 | `__free_lc_time` | [库] CRT/STL 运行库代码（400B） | library |
| `0x620A7A9E` | 469 | `___init_numeric` | [库] CRT/STL 运行库代码（469B） | library |
| `0x620A7C73` | 55 | `_fix_grouping` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620A7CAA` | 203 | `___init_monetary` | [库] CRT/STL 运行库代码（203B） | library |
| `0x620A7D75` | 290 | `__get_lc_lconv` | [库] CRT/STL 运行库代码（290B） | library |
| `0x620A7E97` | 55 | `_fix_grouping_0` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620A7ECE` | 78 | `__free_lc_lconv` | [库] CRT/STL 运行库代码（78B） | library |
| `0x620A7F1C` | 581 | `___init_ctype` | [库] CRT/STL 运行库代码（581B） | library |
| `0x620A8161` | 3 | `sub_620A8161` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620A8170` | 62 | `_strcspn` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620A81B0` | 58 | `_strpbrk` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620A81EA` | 381 | `___get_qualified_locale` | [库] CRT/STL 运行库代码（381B） | library |
| `0x620A8367` | 88 | `_TranslateName` | [库] CRT/STL 运行库代码（88B） | library |
| `0x620A83BF` | 135 | `_GetLcidFromLangCountry` | [库] CRT/STL 运行库代码（135B） | library |
| `0x620A8446` | 516 | `_LangCountryEnumProc@4` | [库] CRT/STL 运行库代码（516B） | library |
| `0x620A864A` | 86 | `_GetLcidFromLanguage` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620A86A0` | 189 | `_LanguageEnumProc@4` | [库] CRT/STL 运行库代码（189B） | library |
| `0x620A875D` | 55 | `_GetLcidFromCountry` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620A8794` | 134 | `_CountryEnumProc@4` | [库] CRT/STL 运行库代码（134B） | library |
| `0x620A881A` | 26 | `_GetLcidFromDefault` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620A8834` | 102 | `_ProcessCodePage` | [库] CRT/STL 运行库代码（102B） | library |
| `0x620A889A` | 31 | `_TestDefaultCountry` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620A88B9` | 98 | `_TestDefaultLanguage` | [库] CRT/STL 运行库代码（98B） | library |
| `0x620A891B` | 54 | `_IsThisWindowsNT` | [库] CRT/STL 运行库代码（54B） | library |
| `0x620A8951` | 230 | `_crtGetLocaleInfoA@16` | [库] CRT/STL 运行库代码（230B） | library |
| `0x620A8A37` | 57 | `_LcidFromHexString` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620A8A70` | 33 | `_GetPrimaryLen` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620A8A91` | 544 | `___ld12mul` | [库] CRT/STL 运行库代码（544B） | library |
| `0x620A8CB1` | 124 | `___multtenpow12` | [库] CRT/STL 运行库代码（124B） | library |
| `0x620A8D2D` | 143 | `__Getdays` | [库] CRT/STL 运行库代码（143B） | library |
| `0x620A8DBC` | 149 | `__Getmonths` | [库] CRT/STL 运行库代码（149B） | library |
| `0x620A8E51` | 562 | `__Gettnames` | [库] CRT/STL 运行库代码（562B） | library |
| `0x620A909E` | 250 | `sub_620A909E` | [库] CRT/STL 运行库代码（250B） | library |
| `0x620A9198` | 1007 | `__expandtime` | [库] CRT/STL 运行库代码（1007B） | library |
| `0x620A9587` | 39 | `__store_str` | [库] CRT/STL 运行库代码（39B） | library |
| `0x620A95AE` | 111 | `__store_num` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620A961D` | 73 | `__store_number` | [库] CRT/STL 运行库代码（73B） | library |
| `0x620A9666` | 719 | `__store_winword` | [库] CRT/STL 运行库代码（719B） | library |
| `0x620A9935` | 312 | `___getlocaleinfo` | [库] CRT/STL 运行库代码（312B） | library |
| `0x620A9A6D` | 6 | `sub_620A9A6D` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620A9A73` | 453 | `___crtGetStringTypeW` | [库] CRT/STL 运行库代码（453B） | library |
| `0x620A9C38` | 45 | `__itoa` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620A9C65` | 92 | `_xtoa` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620A9CC1` | 42 | `__ltoa` | [库] CRT/STL 运行库代码（42B） | library |
| `0x620A9CEB` | 27 | `__ultoa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620A9D06` | 49 | `__i64toa` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620A9D37` | 134 | `_x64toa@20` | [库] CRT/STL 运行库代码（134B） | library |
| `0x620A9DBD` | 27 | `__ui64toa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620A9DE0` | 208 | `__strcmpi` | [库] CRT/STL 运行库代码（208B） | library |
| `0x620A9EB0` | 257 | `__strnicmp` | [库] CRT/STL 运行库代码（257B） | library |
| `0x620A9FB1` | 46 | `___tzset` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620A9FDF` | 22 | `__tzset` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620A9FF5` | 647 | `__tzset_lk` | [库] CRT/STL 运行库代码（647B） | library |
| `0x620AA29D` | 428 | `__isindst_0` | [库] CRT/STL 运行库代码（428B） | library |
| `0x620AA449` | 320 | `_cvtdate` | [库] CRT/STL 运行库代码（320B） | library |
| `0x620AA589` | 275 | `___crtGetLocaleInfoW` | [库] CRT/STL 运行库代码（275B） | library |
| `0x620AA69C` | 286 | `___crtGetLocaleInfoA` | [库] CRT/STL 运行库代码（286B） | library |
| `0x620AA7C0` | 104 | `__aulldiv` | [库] CRT/STL 运行库代码（104B） | library |
| `0x620AA830` | 117 | `__aullrem` | [库] CRT/STL 运行库代码（117B） | library |
| `0x620AA8C6` | 125 | `_getenv` | [库] CRT/STL 运行库代码（125B） | library |
| `0x620AA943` | 63 | `__mbsnbicoll` | [库] CRT/STL 运行库代码（63B） | library |
| `0x620AA982` | 110 | `___wtomb_environ` | [库] CRT/STL 运行库代码（110B） | library |
| `0x620AA9F0` | 637 | `___crtCompareStringA` | [库] CRT/STL 运行库代码（637B） | library |
| `0x620AAC6D` | 43 | `_strncnt_0` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620AAC98` | 391 | `___crtsetenv` | [库] CRT/STL 运行库代码（391B） | library |
| `0x620AAE1F` | 88 | `_findenv` | [库] CRT/STL 运行库代码（88B） | library |
| `0x620AAE77` | 103 | `_copy_environ` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620AAEDE` | 151 | `__mbschr` | [库] CRT/STL 运行库代码（151B） | library |
| `0x620AAF75` | 43 | `__strdup` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620AAFA0` | 18 | `unknown_libname_20` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620AAFBC` | 52 | `sub_620AAFBC` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620AAFF0` | 49 | `sub_620AAFF0` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620AB021` | 164 | `sub_620AB021` | [库] CRT/STL 运行库代码（164B） | library |
| `0x620AB0CC` | 3 | `sub_620AB0CC` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AB0CF` | 3 | `sub_620AB0CF` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AB109` | 16 | `sub_620AB109` | [库] CRT/STL 运行库代码（16B） | library |
| `0x620AB13A` | 82 | `sub_620AB13A` | [库] CRT/STL 运行库代码（82B） | library |
| `0x620AB1ED` | 36 | `sub_620AB1ED` | [库] CRT/STL 运行库代码（36B） | library |
| `0x620AB211` | 13 | `unknown_libname_21` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620AB21E` | 31 | `sub_620AB21E` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620AB376` | 3 | `sub_620AB376` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AB379` | 1 | `nullsub_6` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620AB37A` | 83 | `sub_620AB37A` | [库] CRT/STL 运行库代码（83B） | library |
| `0x620AB422` | 168 | `sub_620AB422` | [库] CRT/STL 运行库代码（168B） | library |
| `0x620AB4CA` | 354 | `sub_620AB4CA` | [库] CRT/STL 运行库代码（354B） | library |
| `0x620AB6DD` | 13 | `CompareFunction` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620AB6EA` | 95 | `sub_620AB6EA` | [库] CRT/STL 运行库代码（95B） | library |
| `0x620AB749` | 56 | `sub_620AB749` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620AB795` | 10 | `?SchedulersNeedNotifications@ResourceManager@details@Concurrency@@QAE_NXZ` | [库] ResourceManager::SchedulersNeedNotifications | library |
| `0x620AB7A9` | 4 | `sub_620AB7A9` | [库] CRT/STL 运行库代码（4B） | library |
| `0x620AB7AD` | 4 | `sub_620AB7AD` | [库] CRT/STL 运行库代码（4B） | library |
| `0x620AB7C0` | 200 | `sub_620AB7C0` | [库] CRT/STL 运行库代码（200B） | library |
| `0x620AB897` | 18 | `sub_620AB897` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620AB8A9` | 28 | `sub_620AB8A9` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620AB904` | 28 | `sub_620AB904` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620AB920` | 7 | `sub_620AB920` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620AB93E` | 13 | `sub_620AB93E` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620AB94B` | 13 | `sub_620AB94B` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620AB962` | 36 | `sub_620AB962` | [库] CRT/STL 运行库代码（36B） | library |
| `0x620AB986` | 65 | `sub_620AB986` | [库] CRT/STL 运行库代码（65B） | library |
| `0x620AB9C7` | 14 | `sub_620AB9C7` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620AB9D5` | 122 | `sub_620AB9D5` | [库] CRT/STL 运行库代码（122B） | library |
| `0x620ABA4F` | 28 | `sub_620ABA4F` | 虚表槽 off_62110BC0[0x04]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABA6B` | 42 | `sub_620ABA6B` | 虚表槽 off_62110BC0[0x24]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABA95` | 35 | `sub_620ABA95` | 虚表槽 off_62110BC0[0x38]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABAB8` | 16 | `sub_620ABAB8` | 薄封装；虚表槽 off_62110BC0[0x3c]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABAC8` | 35 | `sub_620ABAC8` | 虚表槽 off_62110BC0[0x40]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABAEB` | 16 | `sub_620ABAEB` | 薄封装；虚表槽 off_62110BC0[0x44]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABAFB` | 48 | `sub_620ABAFB` | 虚表槽 off_62110BC0[0x58]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABB2B` | 5 | `sub_620ABB2B` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620ABB30` | 110 | `sub_620ABB30` | 虚表槽 off_62110BC0[0x00]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABB9E` | 10 | `sub_620ABB9E` | 薄封装；虚表槽 off_62110BC0[0x10]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABBA8` | 10 | `sub_620ABBA8` | 薄封装；虚表槽 off_62110BC0[0x14]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABBB2` | 10 | `sub_620ABBB2` | 薄封装；虚表槽 off_62110BC0[0x18]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABBBC` | 10 | `sub_620ABBBC` | 薄封装；虚表槽 off_62110BC0[0x20]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABBC6` | 58 | `sub_620ABBC6` | 虚表槽 off_62110BC0[0x2c]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABC00` | 38 | `sub_620ABC00` | 虚表槽 off_62110BC0[0x30]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABC26` | 38 | `sub_620ABC26` | 虚表槽 off_62110BC0[0x34]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABC4C` | 64 | `sub_620ABC4C` | 虚表槽 off_62110BC0[0x48]；无内部调用者（入口/回调/导出） | evidence |
| `0x620ABC8C` | 122 | `sub_620ABC8C` | [库] CRT/STL 运行库代码（122B） | library |
| `0x620ABD06` | 28 | `sub_620ABD06` | 引用计数：若 `+0x64` 处的 COM 接口存在则调其 `vtable[+4]`（AddRef）并返回结果； | verified |
| `0x620ABD22` | 42 | `sub_620ABD22` | `GetDevice`：`a2` 为空返回 `D3DERR_INVALIDCALL`(0x8876086C)； | verified |
| `0x620ABD4C` | 35 | `sub_620ABD4C` | 对 `+0x28` 处的流对象调 `vtable[+0x2C]`（`SetStreamSource` 槽）： | verified |
| `0x620ABD6F` | 16 | `sub_620ABD6F` | 对 `+0x28` 流对象调 `vtable[+0x30]`（无参），返回其结果。 | verified |
| `0x620ABD7F` | 35 | `sub_620ABD7F` | 与 `0x620ABD4C` 逐语句同构，只把基址 `+0x28` 换成 **`+0x3C`**（第二套流对象）。 | verified |
| `0x620ABDA2` | 16 | `sub_620ABDA2` | 与 `0x620ABD6F` 同构，基址换成 `+0x3C`。 | verified |
| `0x620ABDB2` | 48 | `sub_620ABDB2` | **设备失效回调**：若 `a2 & 0x10 == 0`（不保留）则释放 `+0x50` 的顶点声明缓冲、 | verified |
| `0x620ABDE2` | 5 | `sub_620ABDE2` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620ABDE7` | 110 | `sub_620ABDE7` | **`QueryInterface`（槽 0，即 IUnknown 首槽）**：若 `+0x64` 处有 COM 壳则**直接转发** | verified |
| `0x620ABE55` | 10 | `sub_620ABE55` | 直接返回 `*(this+0x58)` —— 顶点数 getter。 | verified |
| `0x620ABE5F` | 10 | `sub_620ABE5F` | 直接返回 `*(this+0x30)` —— 面数 getter。 | verified |
| `0x620ABE69` | 10 | `sub_620ABE69` | 直接返回 `*(this+0x4)`。 | verified |
| `0x620ABE73` | 10 | `sub_620ABE73` | 直接返回 `*(this+0x8)`。 | verified |
| `0x620ABE7D` | 58 | `sub_620ABE7D` | **`DrawSubset`**：`a3`（材质/属性指针）非空则先 `sub_620AB4CA` 把 IID 换成内部接口 | verified |
| `0x620ABEB7` | 38 | `sub_620ABEB7` | `*a2 = *(this+0x28)`（第一套流对象）并对它 AddRef；`a2` 空返回 `D3DERR_INVALIDCALL`。 | verified |
| `0x620ABEDD` | 38 | `sub_620ABEDD` | 与 `0x620ABEB7` 同构，基址换成 `+0x3C`（第二套流对象）。 | verified |
| `0x620ABF03` | 64 | `sub_620ABF03` | 顶点声明读取：`a3` 非空则 `*a3 = *(this+0x54)`（声明元素数）； | verified |
| `0x620ABF43` | 253 | `sub_620ABF43` | [库] CRT/STL 运行库代码（253B） | library |
| `0x620AC040` | 253 | `sub_620AC040` | [库] CRT/STL 运行库代码（253B） | library |
| `0x620AC13D` | 378 | `sub_620AC13D` | [库] CRT/STL 运行库代码（378B） | library |
| `0x620AC2B7` | 377 | `sub_620AC2B7` | [库] CRT/STL 运行库代码（377B） | library |
| `0x620AC430` | 34 | `sub_620AC430` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620AC452` | 75 | `sub_620AC452` | [库] CRT/STL 运行库代码（75B） | library |
| `0x620AC49D` | 3 | `sub_620AC49D` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AC4A0` | 3 | `sub_620AC4A0` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AC4A3` | 31 | `sub_620AC4A3` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620AC4CC` | 31 | `sub_620AC4CC` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620AC51F` | 13 | `sub_620AC51F` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620AC52C` | 31 | `sub_620AC52C` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620AC555` | 31 | `sub_620AC555` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620AC5B7` | 3 | `sub_620AC5B7` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AC5F7` | 3 | `sub_620AC5F7` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620AC5FA` | 37 | `sub_620AC5FA` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620AC63F` | 400 | `sub_620AC63F` | [库] CRT/STL 运行库代码（400B） | library |
| `0x620AC7CF` | 41 | `sub_620AC7CF` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620AC7F8` | 400 | `sub_620AC7F8` | [库] CRT/STL 运行库代码（400B） | library |
| `0x620AC988` | 52 | `sub_620AC988` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620AC9BC` | 248 | `sub_620AC9BC` | [库] CRT/STL 运行库代码（248B） | library |
| `0x620ACAB4` | 138 | `sub_620ACAB4` | [库] CRT/STL 运行库代码（138B） | library |
| `0x620ACB3E` | 135 | `sub_620ACB3E` | [库] CRT/STL 运行库代码（135B） | library |
| `0x620ACBC5` | 138 | `sub_620ACBC5` | [库] CRT/STL 运行库代码（138B） | library |
| `0x620ACC4F` | 22 | `sub_620ACC4F` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620ACC65` | 246 | `sub_620ACC65` | [库] CRT/STL 运行库代码（246B） | library |
| `0x620ACD5B` | 24 | `sub_620ACD5B` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620ACD73` | 150 | `sub_620ACD73` | [库] CRT/STL 运行库代码（150B） | library |
| `0x620ACE09` | 457 | `sub_620ACE09` | [库] CRT/STL 运行库代码（457B） | library |
| `0x620ACFD2` | 1081 | `sub_620ACFD2` | [库] CRT/STL 运行库代码（1081B） | library |
| `0x620AD40B` | 173 | `sub_620AD40B` | [库] CRT/STL 运行库代码（173B） | library |
| `0x620AD4B8` | 458 | `sub_620AD4B8` | [库] CRT/STL 运行库代码（458B） | library |
| `0x620AD682` | 1081 | `sub_620AD682` | [库] CRT/STL 运行库代码（1081B） | library |
| `0x620ADABB` | 68 | `sub_620ADABB` | [库] CRT/STL 运行库代码（68B） | library |
| `0x620ADAFF` | 99 | `sub_620ADAFF` | [库] CRT/STL 运行库代码（99B） | library |
| `0x620ADB62` | 115 | `sub_620ADB62` | [库] CRT/STL 运行库代码（115B） | library |
| `0x620ADBE9` | 3 | `sub_620ADBE9` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620ADBEC` | 25 | `sub_620ADBEC` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620ADC05` | 10 | `sub_620ADC05` | [库] CRT/STL 运行库代码（10B） | library |
| `0x620ADC0F` | 3 | `sub_620ADC0F` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620ADC12` | 29 | `sub_620ADC12` | [库] CRT/STL 运行库代码（29B） | library |
| `0x620ADC2F` | 10 | `sub_620ADC2F` | [库] CRT/STL 运行库代码（10B） | library |
| `0x620ADC39` | 184 | `sub_620ADC39` | [库] CRT/STL 运行库代码（184B） | library |
| `0x620ADCF1` | 102 | `sub_620ADCF1` | [库] CRT/STL 运行库代码（102B） | library |
| `0x620ADD57` | 302 | `sub_620ADD57` | [库] CRT/STL 运行库代码（302B） | library |
| `0x620ADE85` | 60 | `sub_620ADE85` | [库] CRT/STL 运行库代码（60B） | library |
| `0x620ADED0` | 230 | `sub_620ADED0` | [库] CRT/STL 运行库代码（230B） | library |
| `0x620ADFB6` | 130 | `sub_620ADFB6` | [库] CRT/STL 运行库代码（130B） | library |
| `0x620AE038` | 304 | `sub_620AE038` | [库] CRT/STL 运行库代码（304B） | library |
| `0x620AE168` | 68 | `sub_620AE168` | [库] CRT/STL 运行库代码（68B） | library |
| `0x620AE1BB` | 207 | `sub_620AE1BB` | [库] CRT/STL 运行库代码（207B） | library |
| `0x620AE28A` | 254 | `sub_620AE28A` | [库] CRT/STL 运行库代码（254B） | library |
| `0x620AE388` | 58 | `sub_620AE388` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620AE3C2` | 57 | `sub_620AE3C2` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620AE3FB` | 34 | `sub_620AE3FB` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620AE41D` | 158 | `sub_620AE41D` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620AE4BB` | 58 | `sub_620AE4BB` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620AE4F5` | 57 | `sub_620AE4F5` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620AE52E` | 36 | `sub_620AE52E` | [库] CRT/STL 运行库代码（36B） | library |
| `0x620AE552` | 161 | `sub_620AE552` | [库] CRT/STL 运行库代码（161B） | library |
| `0x620AE615` | 30 | `sub_620AE615` | [库] CRT/STL 运行库代码（30B） | library |
| `0x620AE633` | 87 | `sub_620AE633` | [库] CRT/STL 运行库代码（87B） | library |
| `0x620AE68A` | 154 | `sub_620AE68A` | [库] CRT/STL 运行库代码（154B） | library |
| `0x620AE724` | 211 | `sub_620AE724` | [库] CRT/STL 运行库代码（211B） | library |
| `0x620AE7F7` | 158 | `sub_620AE7F7` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620AE895` | 33 | `sub_620AE895` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620AE8B6` | 23 | `sub_620AE8B6` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620AE8CD` | 22 | `sub_620AE8CD` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620AE8E3` | 33 | `sub_620AE8E3` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620AE904` | 100 | `sub_620AE904` | [库] CRT/STL 运行库代码（100B） | library |
| `0x620AE968` | 157 | `sub_620AE968` | [库] CRT/STL 运行库代码（157B） | library |
| `0x620AEA05` | 220 | `sub_620AEA05` | 双线性/二次面片（FVF `&0x1000` 标记的 patch）控制点交换。`this+0x40` 是 6 字节/控制点的数组、`this+0x44` 是并行的 6 字节数组；按 `esi=6*a2`、`edx=6*a3` 定位后做 3 轮 `movsw`（每轮 2 字节 ×3），把两组共 4 个控制点成对互换。`*(BYTE*)(this+0x0C)` 位 0 置位时追加交换 `this+0x44` 的对应 2 组；位 2 时交换 `this+0x48` 的 `DWORD[a2]/[a3]`；位 3 时交换 `this+0x4C` 的 `WORD[a2]/[a3]`（这三个是并行的属性/权重/矩阵索引数组）。被 `sub_620C1D54`（16 位索引顶点缓存优化）在 `+0x292` 调用，用于在两角之间搬运整套顶点属性。 | verified |
| `0x620AEAE1` | 35 | `sub_620AEAE1` | 24 字节块的平凡构造。`*this=a2`（三角形号）、`this[1]=a3`（角号）、`*(WORD*)(this+0x18)=a4`（标志/权重）、`this[4]=0`（+0x10 指针清空）、`this[8]=0`（+0x20 指针清空）。无异常路径、无内存分配。被 `sub_620C1D54` 在 `+0x292` 调用（与 `sub_620AEA05` 同处），用于在顶点缓存优化中登记一个「三角形-角」关联块。 | verified |
| `0x620AEB04` | 23 | `sub_620AEB04` | 上条 24 字节块的析构：仅 `free(this[4])`（+0x10）与 `free(this[8])`（+0x20），**不清指针、不置空**（调用方负责）。释放器是模块内的 size-class 堆 `sub_6209E820`（本模块 341 处调用，非 CRT `free`）。 | verified |
| `0x620AEB1B` | 387 | `sub_620AEB1B` | **点到线段的最短距离平方**，并带「共线退化时返回 0」的提前退出。输入 `(this, a2=三角形号, a3=角号, a4=float* 点, a5=顶点基址)`。先查 `this[35]+4*(a3+3*a2)` 得邻接三角形 `v7`，若存在则用 `sub_620ACC4F` 在邻接三角形里定位共享边 `v8`，并比较两边端点号是否一致（`v5+4*a3` / `v5+4*((a3+1)%3)` 对 `3*v7+(v8+1)%3` / `3*v7+v8`）——**完全一致则两点共线，直接返回 0.0**。否则取边向量 `e=v11-v12`、点向量 `d=a4-v11`，`t=(d·e)/|e|²`（`|e|²<=1e-6` 时返回 0.0），返回 `|d - t*e|²`。 | verified |
| `0x620AEC9E` | 401 | `sub_620AEC9E` | 上条的 **16 位索引对偶**。唯一差别是索引宽度：`this[34]+6*a2`（6 字节/三角形 = 3×WORD）、邻接表 `WORD`、`0xFFFF` 作无效哨兵、顶点表项也是 WORD。算术部分（共线早退、`t=(d·e)/|e|²`、返回 `|d-t*e|²`、阈值 `1e-6`）与 `0x620AEB1B` 逐字相同。 | verified |
| `0x620AEE42` | 31 | `sub_620AEE42` | 从 `this[2..5]`（+0x08..+0x14）这 4 个槽里找第一个 `!= -1` 的下标 `v1`，返回 `this[7]+this[v1+2]`；4 个全是 `-1` 则返回 `-1`。即「取该块的第一个有效三角形在顶点表中的起始偏移」。被 `0x620BC7CB` / `0x620BC8A1` 用作顶点缓存优化的遍历起点。 | verified |
| `0x620AEE61` | 16 | `sub_620AEE61` | 纯地址计算 `return this[1] + 12*a2`，即按 12 字节步长取第 `a2` 个三角形块。无调用者（IDA 未识别出内部 xref），推测被 `sub_620B7xxx` 段的顶点缓存优化内联或经跳板间接使用。 | verified |
| `0x620AEE88` | 41 | `sub_620AEE88` | `0x620AEE42` 的 **16 位对偶**：在 `this[4..7]`（+0x08..+0x0E，WORD）里找第一个 `!= 0xFFFF` 的下标，返回 `this[10]+this[v1+4]`；全无效返回 `-1`（0xFFFF 返回成 int -1）。 | verified |
| `0x620AEEE6` | 71 | `sub_620AEEE6` | 重置「顶点引用计数」块。`this[3]`=容量、`this[4]`=缓冲指针（+0x10）；缓冲为空时 `sub_6209E7B0(4*this[3])` 分配并缓存，失败返回 `0x8007000E`（E_OUTOFMEMORY）；随后把 `this[3]` 个 DWORD 全填 `-1`，清零 `this[2]/this[1]/*this`（+0x08/+0x04/+0x00 三个游标）。 | verified |
| `0x620AEF2D` | 39 | `sub_620AEF2D` | 线性查找：在 `this[4]` 的 `this[3]` 个 DWORD 里找是否存在值 `a2`，命中返回 1，否则 0（`this[3]==0` 直接返回 0）。即「该三角形是否已登记在本块」。被 `sub_620B7187`（`0x620B71E9` 的配套「取迭代器」）调用。 | verified |
| `0x620AEF54` | 36 | `sub_620AEF54` | 环形缓冲追加：`buf[this[1]] = a2`，`this[2]++`（计数），`this[1]++`（尾游标），游标等于 `this[3]` 时回绕到 0。返回新尾游标。与 `0x620AEF2D` 配对（先查后加）。 | verified |
| `0x620AEF88` | 72 | `sub_620AEF88` | `0x620AEEE6` 的 **16 位对偶**：缓冲按 `2*this[3]` 分配、填 `0xFFFF` 而非 `-1`、其余（三个游标清零、失败返回 E_OUTOFMEMORY）完全一致。 | verified |
| `0x620AEFD0` | 40 | `sub_620AEFD0` | `0x620AEF2D` 的 WORD 版线性查找（比较量 `0xFFFF` 宽度的 2 字节项）。 | verified |
| `0x620AEFF8` | 38 | `sub_620AEFF8` | `0x620AEF54` 的 WORD 版环形缓冲追加。 | verified |
| `0x620AF01E` | 32 | `sub_620AF01E` | 「同三角形的下一面」。`*a1 = *a2`（保留三角形号），`a1[1] = (a2[1]+2) % 3`（角号循环前移一位）。 | verified |
| `0x620AF03E` | 75 | `sub_620AF03E` | 「跨共享边跳到邻接面」。取 `v3=a3[1]`（邻接表基址），按 `(3**a2 + (a2[1]+2)%3)` 索引得邻接三角形 `v4`；`v4==-1` 则 `v5=-1`，否则用 `sub_620ACC4F(v3+12*v4, *a2)` 求在邻接面里的对应角。输出 `{三角形号, 角号}`。是 `0x620AF01E` 的「有邻接」版本。 | verified |
| `0x620AF089` | 32 | `sub_620AF089` | `0x620AF01E` 的 16 位对偶（代码完全相同，是同一模板的第二次实例化）。 | verified |
| `0x620AF0A9` | 83 | `sub_620AF0A9` | `0x620AF03E` 的 16 位对偶：邻接表为 `WORD`、`0xFFFF` 作无效、共享边定位改用 `sub_620ACD5B`。 | verified |
| `0x620AF194` | 103 | `sub_620AF194` | 把三角形 `a2` 从邻接表中摘除。`v4=this[6]+12*a2`；若 `[v4+4]==-1`（无 prev）则把本三角形从它所属的「边槽」`this[byte(v4+1)+2]` 的链表头摘掉，并把它的 next 项设回 `-1`；否则把 prev 的 next 指向本项的 next、把 next 的 prev 指回 prev。最后 `[v4+8]=-1`、`[v4+4]=-1`。即标准双向链表摘除，**键是 `byte(v4+1)`（该三角形所在的边号 0/1/2）**。 | verified |
| `0x620AF1FB` | 63 | `sub_620AF1FB` | `0x620AF194` 的逆操作：把三角形 `a2` 头插到边槽 `this[byte(v3+1)+2]` 的链表。旧头 `v5` 若非 `-1` 则把它的 prev 回填为 `a2`，然后 `*v4=a2`、`[v3+4]=-1`（本项无 prev）。 | verified |
| `0x620AF23A` | 42 | `sub_620AF23A` | 「把三角形移到另一条边」。`v3 = a2 - this[7]`（相对块内偏移），先 `Unlink`（`sub_620AF194`），再把 `[this[6]+12*v3+1]`（边号字节）**减 1**，然后 `Link` 回去（`sub_620AF1FB`）。即边号循环 3→2→1 的轮转，用于顶点缓存优化里重新选择「当前边」。 | verified |
| `0x620AF2D5` | 132 | `sub_620AF2D5` | `0x620AF194` 的 16 位对偶：表步长 6 字节/三角形（3×WORD）、`0xFFFF` 作无效、prev/next 为 WORD。 | verified |
| `0x620AF359` | 76 | `sub_620AF359` | `0x620AF1FB` 的 WORD 版头插。 | verified |
| `0x620AF3A5` | 49 | `sub_620AF3A5` | `0x620AF23A` 的 16 位对偶：`v3 = a2 - WORD[this+0x14]`，Unlink→边号减 1→Link。 | verified |
| `0x620AF3D6` | 360 | `sub_620AF3D6` | **顶点声明转换器（声明 struct，≥0x124 字节）的构造/比对核心**。入参 `(decl*, srcFVF, dstFVF)`。先 `sub_620AB7C0(this, srcFVF)` 解析源声明、`sub_620AB7C0(this+0x60, dstFVF)` 解析目标声明，再各算偏移表（`sub_620AB986`）。`this[48]`(+0xC0)=每流分量数上限 = `min(dst.总分量, src.总分量)`；对每个流算偏移 `[+0xA4+i]=max(min) `、`[+0xC4+i]=` 差值。随后**逐通道算出「源和目标是否都有该通道」的 5 个标志**：`+0x10C`(diffuse)、`+0x110`(specular)、`+0x114`(blendweight)、`+0x118`(normal)、`+0x11C`(matrix/tangent，需 FVF bit 0x1000)；再算目标/源的 texcoord 区间 `[+0x104]`、`[+0x108]`、`[+0x120]` 及 `+0x120` 是否为「需补 dummy」。 | verified |
| `0x620AF53E` | 555 | `sub_620AF53E` | **按 `0x620AF3D6` 的声明把一个顶点从源格式转成目标格式**。先把 `dst[0..2]`（位置）直接拷；按 `decl+0x104` 个 texcoord 逐个累加并复制；`decl+0x120` 置位时写 `1-sum`（即 w 分量）；剩余到 `decl+0x108` 的部分 `memset 0`。然后按 5 个标志分别处理：`+0x11C`→`sub_620AB904` 归一化法线、或 FVF bit0x10 且 `+0x98` 非零时写 0；`+0x10C`→`sub_620AB8A9` 复制 diffuse（否则目标偏移处清零）；`+0x118`→拷 float；`+0x110`/`+0x114`→拷 DWORD；最后按 `decl+0xC0` 个流逐流 `qmemcpy` 剩余分量并在需要时把该流尾巴清零。 | verified |
| `0x620AF769` | 22 | `sub_620AF769` | 在栈上解析 FVF 后取声明 struct 的 `+0x0C`（`var_3C`，即 `+0x04` 之后的第二个 dword）作为顶点字节大小返回。等价于 `D3DXGetFVFVertexSize(FVF)`。 | verified |
| `0x620AF77F` | 47 | `sub_620AF77F` | **读出，引用计数归零销毁**： | verified |
| `0x620AF7AE` | 29 | `sub_620AF7AE` | 带引用计数的对象的析构体：`*this=&off_62110BB0`（换回基类 vptr），然后释放 `this[2]`（+0x08）与 `this[3]`（+0x0C）。 | verified |
| `0x620AF7CB` | 395 | `sub_620AF7CB` | **重心坐标求解**（D3DX 数学核心）。入参 `(p1, p2, p3, p, planeNormal, outU, outV, outW)`。先构边 `e1=p2-p1`、`e2=p3-p1`、`n=e2×planeNormal`，`det = e1·n`；`det>0` 走正分支、`det<0` 时把 `p-p1` 换向并取 `det=-det`、`det==0` 时**只写 `*outW=0` 并返回**。否则求 `((p-p1)×e2)·planeNormal / det` → `*outU`，`(e1×(p-p1))·planeNormal / det` → `*outV`，`(e1×e2)·(p-p1) / det` → `*outW`。 | verified |
| `0x620AF956` | 278 | `sub_620AF956` | **点集的中心 + 包围球半径**。入参 `(verts, count, stride/FVF, outCenter, outRadius)`；先 `sub_620AB7C0(&tmp, a3)` 解析步长（用 `v20` 作 stride）。三重校验空指针（`!a1||!a4||!a5` → 返回 `0x8876086C`）。累加求质心，`1/count` 归一化写入 `outCenter`；再遍历求到质心的最大距离平方，`sqrt` 后写 `outRadius`。`count==0` 时 `*outRadius=1.0`。 | verified |
| `0x620AFB83` | 1029 | `sub_620AFB83` | **按网格的索引/顶点数据生成法线**（`D3DXComputeNormals` 核心）。入口先查 `a1` 是否合法：`a1->vtbl[+24]()` 取 FVF，要求 `&0x10`（有法线通道）且 `a1->vtbl[+32]()` 的 `&0x440` 为 0（不是 FVF 相关保留位），否则返回 `0x8876086C`。取 `vtbl[+16]`(顶点数)、`vtbl[+20]`(面数)、`vtbl[+24]`(FVF)，解析声明后按 `vtbl[+32]&1` 判 16/32 位索引。`Lock` 顶点缓冲（`vtbl[+80]`）与索引缓冲（分别 `vtbl[+52]`/`vtbl[+48]` 取 IB，`vtbl[+44]`=Lock）。**两遍法**：第一遍把顶点法线区清零；第二遍对每个三角形求面法线（两个边向量的叉积）并**累加**到三个角对应的顶点（`+=`，未归一化）；最后逐顶点调 `sub_620CEAFD`（`jmp off_6211E9DC`，D3DX 的向量归一化分派桩）归一化。收尾 `if(a2) `按索引重排顶点、`vtbl[+100]` 提交、并释放四把锁/临时缓冲。 | verified |
| `0x620AFF88` | 291 | `sub_620AFF88` | **把 FVF 翻译成 D3D8 顶点声明（`DWORD` 令牌数组）** —— 本批最硬的 D3DX8 铁证。入口校验 `FVF & 0xE001` 为 0 且 `FVF & 0xF00 <= 0x800`，否则返回 `0x8876086C`。首个令牌固定 `0x20000000`（`D3DVSD_STREAM(0)`）。`FVF&0xE` 非零时追加 `0x40020000`（`D3DVSD_REG(POSITION, D3DVSDT_FLOAT3)`）或 `0x40030000`（`FLOAT4`）。法线/位置流部分按 `var_8`(texcoord count) 与 `var_3F & 0x10`： | verified |
| `0x620B00AB` | 599 | `sub_620B00AB` | **顶点等价比较 / 可合并判定**（顶点焊接的核心谓词）。`a2` 是「容差配置」块（`+0x04`=位置容差 `eps`、`+0x08..`=逐 texcoord 容差数组、`+0x28`=已见缓冲、`+0x2B`=选项）。逐层比较：位置（3 分量，用 `sub_620AB749(eps, x, y)`）、`a1[4]`/`a1[5]` 指定的整型分量（DWORD 直接 `!=`）、`a1[14]` 个 texcoord-lite 分量（`a1&0x1000` 时数量减 1 并单独比较尾分量）、`a1[15]` 组「按 `sub_620AB962>>2` 算出宽度」的分量。比较通过时若 `+0x28 & 2` 置位就顺手把相等值从 `a3` 拷到 `a4`；`+0x28 & 4` 且全部通过时整块 `qmemcpy`。返回 1=等价、0=不等价。 | verified |
| `0x620B0302` | 805 | `sub_620B0302` | **顶点焊接 / 去重（`D3DXCleanMesh` 的 weld 阶段）**。入参 `(edi=a1 未知, a2=mesh, a3=tolCfg, a4=顶点数组或0, a5..a7=提交参数)`。`a3` 为空时在栈上构造默认容差（`v32[0..9]=1e-6`、`v32[10]=0`）。校验 `a2->vtbl[+32] & 0x440` 为 0（否则 `0x8876086C`）。取顶点数 `vtbl[+20]`、面数 `vtbl[+16]`、FVF `vtbl[+24]`；若未给顶点数组则 `sub_6209E7B0(12*faces)` 分配临时缓冲并用 `vtbl[+84]` 填充。分配 3 个 `4*顶点数` 的工作数组（`v45`=重映射表初始化为恒等、`v43`=顶点拷贝、`v44`=邻接/链）。Lock 顶点缓冲（`vtbl[+80]`）→`sub_620AB6EA` 建顶点邻接 →Lock 索引缓冲（`vtbl[+56]`/`vtbl[+44]` 得 `v42`）。**主循环**：对每个顶点用 `sub_620B00AB` 与同邻接簇内的候选顶点比较，等价则把 `v45[候选]=本顶点`（并置 `v38=1` 表示有改动）。有改动时 `vtbl[+64]` Lock 索引缓冲 → 按 `v33`（是否 32 位）把每个索引 `v45[index]` 重写 → `vtbl[+68]` Unlock，最后 `vtbl[+100]` 以 `0x2000000` 标志提交。 | verified |
| `0x620B0627` | 115 | `sub_620B0627` | `off_62110CC0` 类的析构体：`*this=&off_62110CC0`，若 `this[1]` 非空则 `sub_620AC452(this[1], 3)`（释放邻接结构），随后依次释放 `this[4]/[5]/[6]`（+0x10/+0x14/+0x18 三个数组）、`this[7]`（+0x1C 的声明对象，走它自己的 `vtbl+8`=Release）、`this[18]`（+0x48 若非空）与 `this[16]`（+0x40）。每释放一格都把指针置 0。 | verified |
| `0x620B069A` | 71 | `sub_620B069A` | **QueryInterface 转发**。引用 `dword_62111778` + **`dword_62115B68`**。 | verified |
| `0x620B06E1` | 13 | `sub_620B06E1` | 极简引用计数递增（19 B，本批最小）。 | verified |
| `0x620B06EE` | 20 | `sub_620B06EE` | 2 参数转发垫片，形态与 `0x620B072A` 同族。 | verified |
| `0x620B0702` | 20 | `sub_620B0702` | 同上，不同虚表槽。 | verified |
| `0x620B0716` | 20 | `sub_620B0716` | 同上。 | verified |
| `0x620B072A` | 24 | `sub_620B072A` | 转发到内层 `vtable[+0x38]`，见上方伪 C 全文。 | verified |
| `0x620B0742` | 16 | `sub_620B0742` | 单参数极简转发。 | verified |
| `0x620B0752` | 35 | `sub_620B0752` | 3 参数转发（本族中略长，可能带返回值转换）。 | verified |
| `0x620B0775` | 16 | `sub_620B0775` | 同 `0x620B0742` 形态，不同槽。 | verified |
| `0x620B0785` | 24 | `sub_620B0785` | 3 参数转发，与 `0x620B072A` 同尺寸。 | verified |
| `0x620B079D` | 16 | `sub_620B079D` | 单参极简。 | verified |
| `0x620B07AD` | 10 | `sub_620B07AD` | 最短转发（16 B = 约 4 条指令）。 | verified |
| `0x620B07B7` | 29 | `sub_620B07B7` | 见 §7。 | verified |
| `0x620B07D4` | 16 | `sub_620B07D4` | 单参极简。 | verified |
| `0x620B07E4` | 16 | `sub_620B07E4` | 单参极简。 | verified |
| `0x620B07F4` | 16 | `sub_620B07F4` | 单参极简。 | verified |
| `0x620B0804` | 20 | `sub_620B0804` | 2 参转发。 | verified |
| `0x620B0818` | 16 | `sub_620B0818` | 单参极简。 | verified |
| `0x620B0828` | 197 | `sub_620B0828` | **完整伪 C 已读出，是顶点着色器声明/流设置**： | verified |
| `0x620B08ED` | 29 | `sub_620B08ED` | 转发垫片。 | verified |
| `0x620B090A` | 100 | `sub_620B090A` | 4 参数，256 B —— 比纯垫片大，可能含参数校验。 | verified |
| `0x620B096E` | 153 | `sub_620B096E` | 339 B，输出参数 `a2`。 | verified |
| `0x620B0A07` | 931 | `sub_620B0A07` | 4 个下游：`sub_620AB7C0`、**`sub_620CEDAA`**、**`sub_620CEE73`**； | verified |
| `0x620B0DAA` | 337 | `sub_620B0DAA` | 5 个下游：`sub_6209E7B0`（new）、`sub_6209E820`（free）、`sub_620AC4CC`、`sub_620B0EFB`。 | verified |
| `0x620B0EFB` | 583 | `sub_620B0EFB` | **计算每顶点最大混合权重数（`ID3DXMesh::GetMaxVertexBlendMatrixIndex` 的数据准备）**。`this+0x2C` 位 2 已置位则直接返回 0（缓存）。调 `this->vtbl[+88](this, this+0x0C)` 取顶点数（`this+0x0C`）与 stride；释放并重建 `this[5]/this[6]` 两个 `4*顶点数*boneCount` 的数组；清零 `this[4]` 的 boneCount 个计数器。**第一遍**：遍历所有三角形块的每个角，把该角所属的 bone/矩阵号映射进 `this[5]`（写角序号）与 `this[6]`（写权重），并 `this[4][bone]++`。**第二遍**：对每个顶点做**选择排序**把权重降序排列（同时交换 `this[5]` 里的角序号）；排序后 `min(计数,4)` 之外的分量清零。最后 `this+0x2C |= 4` 置缓存位。即「每顶点保留权重最大的 4 个 bone（D3D8 硬件限制）」。 | verified |
| `0x620B1142` | 52 | `sub_620B1142` | 给声明对象绑定设备。校验 `a2->vtbl[+32] & 0x440` 为 0，否则 `0x8876086C`；`this[7]=a2`（+0x1C 存设备），对设备 `vtbl[+4]`=AddRef，再 `sub_620AC63F(this, a3)`（400 B，按 FVF 重建声明内部结构）。 | verified |
| `0x620B1176` | 23 | `sub_620B1176` | `this[1]=a3`（+0x04 存 FVF）/ 容量，然后转 `sub_620B1142(this, a2, a4)` 完成设备绑定。即「构造后设置 FVF 再绑设备」的薄封装。 | verified |
| `0x620B118D` | 115 | `sub_620B118D` | `0x620B0627` 的 **16 位对偶**：`*this=&off_62110D38`，其余释放序列（`this[1]`→`sub_620AC452(...,3)`、`this[4]/[5]/[6]`、`this[7]` Release、`this[18]`、`this[16]`）逐条相同。 | verified |
| `0x620B1200` | 71 | `sub_620B1200` | 虚表槽 off_62110D38[0x00]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1247` | 13 | `sub_620B1247` | 薄封装；虚表槽 off_62110D38[0x04]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1254` | 20 | `sub_620B1254` | 薄封装；虚表槽 off_62110D38[0x20]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1268` | 20 | `sub_620B1268` | 薄封装；虚表槽 off_62110D38[0x24]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B127C` | 20 | `sub_620B127C` | 薄封装；虚表槽 off_62110D38[0x28]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1290` | 24 | `sub_620B1290` | 薄封装；虚表槽 off_62110D38[0x2c]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B12A8` | 16 | `sub_620B12A8` | 薄封装；虚表槽 off_62110D38[0x30]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B12B8` | 35 | `sub_620B12B8` | 虚表槽 off_62110D38[0x34]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B12DB` | 16 | `sub_620B12DB` | 薄封装；虚表槽 off_62110D38[0x38]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B12EB` | 24 | `sub_620B12EB` | 薄封装；虚表槽 off_62110D38[0x3c]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1303` | 16 | `sub_620B1303` | 薄封装；虚表槽 off_62110D38[0x40]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1313` | 10 | `sub_620B1313` | 薄封装；虚表槽 off_62110D38[0x44]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B131D` | 29 | `sub_620B131D` | 虚表槽 off_62110D38[0x48]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B133A` | 16 | `sub_620B133A` | 薄封装；虚表槽 off_62110D38[0x0c]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B134A` | 16 | `sub_620B134A` | 薄封装；虚表槽 off_62110D38[0x10]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B135A` | 16 | `sub_620B135A` | 薄封装；虚表槽 off_62110D38[0x14]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B136A` | 20 | `sub_620B136A` | 薄封装；虚表槽 off_62110D38[0x18]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B137E` | 16 | `sub_620B137E` | 薄封装；虚表槽 off_62110D38[0x1c]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B138E` | 197 | `sub_620B138E` | 虚表槽 off_62110D38[0x4c]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1453` | 29 | `sub_620B1453` | 虚表槽 off_62110D38[0x50]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1470` | 100 | `sub_620B1470` | 虚表槽 off_62110D38[0x54]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B14D4` | 153 | `sub_620B14D4` | 虚表槽 off_62110D38[0x58]；无内部调用者（入口/回调/导出） | evidence |
| `0x620B156D` | 931 | `sub_620B156D` | 大型函数；虚表槽 off_62110D38[0x6c]；调用 4 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1910` | 337 | `sub_620B1910` | 虚表槽 off_62110D38[0x5c]；调用 4 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1A61` | 583 | `sub_620B1A61` | `0x620B0EFB` 的 **16 位对偶**（已用指令级 diff 证实：275 行汇编去注释后与 `sub_620B0EFB` **仅跳转目标不同，指令完全相同**）。同样做两遍：分配→逐角填 bone/权重→每顶点降序选择排序→截断到 4 个→置缓存位 `+0x2C |= 4`。 | verified |
| `0x620B1CA8` | 52 | `sub_620B1CA8` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620B1CDC` | 23 | `sub_620B1CDC` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620B1CF3` | 716 | `sub_620B1CF3` | 虚表槽 off_62110BC0[0x0c]；调用 3 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1FBF` | 19 | `sub_620B1FBF` | 薄封装；虚表槽 off_62110BC0[0x1c]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B1FD2` | 1069 | `sub_620B1FD2` | 大型函数；虚表槽 off_62110BC0[0x4c]；调用 6 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B23FF` | 78 | `sub_620B23FF` | [库] CRT/STL 运行库代码（78B） | library |
| `0x620B244D` | 222 | `sub_620B244D` | [库] CRT/STL 运行库代码（222B） | library |
| `0x620B252B` | 326 | `sub_620B252B` | [库] CRT/STL 运行库代码（326B） | library |
| `0x620B2671` | 1231 | `sub_620B2671` | [库] CRT/STL 运行库代码（1231B） | library |
| `0x620B2B40` | 473 | `sub_620B2B40` | 虚表槽 off_62110BC0[0x68]；调用 3 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B2D19` | 90 | `sub_620B2D19` | [库] CRT/STL 运行库代码（90B） | library |
| `0x620B2D73` | 294 | `sub_620B2D73` | **按属性组绘制**（`DrawSubset` 的批量版）： | verified |
| `0x620B2E99` | 19 | `sub_620B2E99` | 转发到 `sub_620AFF88(*(this+0x4), a2)` —— 把 `+0x4` 那个对象交给另一函数处理。 | verified |
| `0x620B2EAC` | 1082 | `sub_620B2EAC` | **索引/属性表重排算法**：用 `Alloc` 建多张临时表（`v52`/`v53`/`v71`/`v61`…）， | verified |
| `0x620B32E6` | 1204 | `sub_620B32E6` | [库] CRT/STL 运行库代码（1204B） | library |
| `0x620B379A` | 523 | `sub_620B379A` | **生成邻接表**（`GenerateAdjacency`）：调 `sub_620AC555` 解锁后用 | verified |
| `0x620B39A5` | 90 | `sub_620B39A5` | [库] CRT/STL 运行库代码（90B） | library |
| `0x620B39FF` | 1408 | `sub_620B39FF` | [库] CRT/STL 运行库代码（1408B） | library |
| `0x620B3F7F` | 1381 | `sub_620B3F7F` | [库] CRT/STL 运行库代码（1381B） | library |
| `0x620B44E4` | 3 | `sub_620B44E4` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620B44E7` | 3 | `sub_620B44E7` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620B44EA` | 3 | `sub_620B44EA` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620B44ED` | 3 | `sub_620B44ED` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620B44F0` | 94 | `sub_620B44F0` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620B454E` | 110 | `sub_620B454E` | [库] CRT/STL 运行库代码（110B） | library |
| `0x620B45BC` | 517 | `sub_620B45BC` | [库] CRT/STL 运行库代码（517B） | library |
| `0x620B47C1` | 518 | `sub_620B47C1` | [库] CRT/STL 运行库代码（518B） | library |
| `0x620B49C7` | 195 | `sub_620B49C7` | [库] CRT/STL 运行库代码（195B） | library |
| `0x620B4A8A` | 236 | `sub_620B4A8A` | [库] CRT/STL 运行库代码（236B） | library |
| `0x620B4B76` | 328 | `sub_620B4B76` | [库] CRT/STL 运行库代码（328B） | library |
| `0x620B4CBE` | 242 | `sub_620B4CBE` | [库] CRT/STL 运行库代码（242B） | library |
| `0x620B4DB0` | 328 | `sub_620B4DB0` | [库] CRT/STL 运行库代码（328B） | library |
| `0x620B4EF8` | 240 | `sub_620B4EF8` | [库] CRT/STL 运行库代码（240B） | library |
| `0x620B4FE8` | 977 | `sub_620B4FE8` | [库] CRT/STL 运行库代码（977B） | library |
| `0x620B53B9` | 595 | `sub_620B53B9` | [库] CRT/STL 运行库代码（595B） | library |
| `0x620B560C` | 295 | `sub_620B560C` | [库] CRT/STL 运行库代码（295B） | library |
| `0x620B5733` | 225 | `sub_620B5733` | [库] CRT/STL 运行库代码（225B） | library |
| `0x620B5814` | 383 | `sub_620B5814` | [库] CRT/STL 运行库代码（383B） | library |
| `0x620B5993` | 1017 | `sub_620B5993` | [库] CRT/STL 运行库代码（1017B） | library |
| `0x620B5D8C` | 624 | `sub_620B5D8C` | [库] CRT/STL 运行库代码（624B） | library |
| `0x620B5FFC` | 325 | `sub_620B5FFC` | [库] CRT/STL 运行库代码（325B） | library |
| `0x620B6141` | 234 | `sub_620B6141` | [库] CRT/STL 运行库代码（234B） | library |
| `0x620B622B` | 495 | `sub_620B622B` | [库] CRT/STL 运行库代码（495B） | library |
| `0x620B641A` | 1507 | `sub_620B641A` | [库] CRT/STL 运行库代码（1507B） | library |
| `0x620B69FD` | 170 | `sub_620B69FD` | [库] CRT/STL 运行库代码（170B） | library |
| `0x620B6AA7` | 1549 | `sub_620B6AA7` | [库] CRT/STL 运行库代码（1549B） | library |
| `0x620B70B4` | 170 | `sub_620B70B4` | [库] CRT/STL 运行库代码（170B） | library |
| `0x620B7182` | 5 | `sub_620B7182` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620B7187` | 37 | `sub_620B7187` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620B71BC` | 5 | `sub_620B71BC` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620B71C1` | 37 | `sub_620B71C1` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620B71E6` | 3 | `nullsub_21` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620B71E9` | 236 | `sub_620B71E9` | [库] CRT/STL 运行库代码（236B） | library |
| `0x620B72D5` | 101 | `sub_620B72D5` | [库] CRT/STL 运行库代码（101B） | library |
| `0x620B733A` | 216 | `sub_620B733A` | [库] CRT/STL 运行库代码（216B） | library |
| `0x620B7412` | 3 | `nullsub_22` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620B7415` | 252 | `sub_620B7415` | [库] CRT/STL 运行库代码（252B） | library |
| `0x620B7511` | 123 | `sub_620B7511` | [库] CRT/STL 运行库代码（123B） | library |
| `0x620B758C` | 248 | `sub_620B758C` | `__thiscall`，`__int16 f(int this, unsigned __int16 a2)`。以 `this+4`（6 字节/三角形的 WORD[3] 顶点索引表）取第 `a2` 个三角形，遍历其 3 条边：跳过 `0xFFFF`，用 `this+16 + 6*(v - *(WORD*)(this+20))` 取顶点属性块，`byte[0]==0` 才算候选，用 `byte[1]` 作主键、其邻接 3 个顶点中最小 `byte[1]` 作次键，返回最优边序号 `0..2`（无候选取 `3`）。 | verified |
| `0x620B7684` | 28 | `sub_620B7684` | `void* __thiscall f(void* this, char a2)`。`off_62110CC0` 类的**析构/删除**入口：先调 `sub_620B0627(this)`（真析构体，见下），若 `a2 & 1` 再 `sub_6209E820(this)` 释放自身（即 `scalar deleting destructor`）。返回 `this`。 | verified |
| `0x620B76A0` | 28 | `sub_620B76A0` | 同上，但对应 `off_62110D38` 类：`sub_620B118D` 析构 + 可选 `sub_6209E820` 释放。`sub_620B118D` 体内 `*this = &off_62110D38`，结构完全对称。 | verified |
| `0x620B76BC` | 56 | `sub_620B76BC` | 虚表槽 off_62110BC0[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B76F4` | 56 | `sub_620B76F4` | 引用计数的**递减侧**（与槽 1 的 `0x620ABD06` 配对）： | verified |
| `0x620B772C` | 24 | `sub_620B772C` | 调 `sub_620B7684`（**= 析构 + 释放**）。 | verified |
| `0x620B7744` | 44 | `sub_620B7744` | `off_62110CC0` 类**构造函数**（`__thiscall`，无参）。只做 `*this = &off_62110CC0` 并把 `this[1]/[4]/[5]/[6]/[7]/[11]/[16]/[17]/[18]/[19]/[20]` 全部清零。实例大小 `0x54`（由 `sub_620BD079` 的 `sub_6209E7B0(0x54)` 反推）。 | verified |
| `0x620B7770` | 24 | `sub_620B7770` | 薄封装；虚表槽 off_62110D38[0x08]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B7788` | 44 | `sub_620B7788` | `off_62110D38` 类**构造函数**，字段清零布局与 `0x620B7744` 完全一致，仅虚表不同。实例大小 `0x54`。 | verified |
| `0x620B77B4` | 352 | `sub_620B77B4` | `_DWORD* __thiscall f(this, int a2, unsigned a3, int a4)`。`off_62110BC0`（**32 位索引网格数据类**，`0x70` 字节）构造函数。`this[1]=a3`、`this[2]=a4`、`this[3]=4`（每索引字节数）；`this[11] = sub_620AF769(a3)` = 按 FVF 算出的顶点大小。然后**按 `a4` 的位域填两组声明码**：`this[4]`（`0x200→1`、`0x100→2`）、`this[6]`（`0x400→8`、`2→|0x20`、`4→|0x40`、`8→byte+24 |=0x80`、`0x4000→byte+25 |=1`、`0x800→|0x200`、`0x10000→|0x10`），`this[5]`/`this[7]` 用 `0x20/0x10/0x40/0x80/0x8000` 同理镜像；`a4 & 0x1000` 时 `this[3]=36`。末尾对 `a2` 调 `vtbl+4`（AddRef），再调 `a2->vtbl[24](a2, this+8)` 取回描述结构。 | verified |
| `0x620B7914` | 627 | `sub_620B7914` | 虚表槽 off_62110BC0[0x50]；调用 7 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B7B87` | 1143 | `sub_620B7B87` | 大型函数；虚表槽 off_62110BC0[0x54]；调用 9 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620B7FFE` | 299 | `sub_620B7FFE` | `unsigned __cdecl f(_DWORD *a1, int a2, unsigned a3)`。**堆排序（heapsort）**：先把 `a1[0..a3-1]` 初始化为恒等置换，再自 `(a3>>1)-1` 起做下沉（sift-down），最后自尾部逐个做 `a1[0]` 与 `a1[i]` 交换 + 再下沉。比较键是 `*(float*)(a2 + 4*a1[k])`，即**对浮点键数组做间接排序，输出下标置换**。`fld/fcomp` + `test ah,41h` 为典型的 `<=`/`>` 判定。 | verified |
| `0x620B8129` | 3 | `sub_620B8129` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620B812C` | 195 | `sub_620B812C` | `int __cdecl f(_DWORD *a1, int a2, int a3, int a4, unsigned a5, int a6, int a7, int a8, _DWORD *a9, _DWORD *a10)`，10 个栈参数、无 `this`。**顶点去重 / 顶点查找**：`v11 = (a1[2]+a1[0]+a1[1]) % a5` 算桶号，从 `a3 + 4*v11` 的链表头沿 `+16` 链遍历；对每个节点比较 `*(float*)i == *(float*)a1` 且 `+4`、`+8` 三分量**全部浮点相等**；命中后沿 `a6/a7` 两条邻接表按 `a2` 走三角形邻接链，若目标三角形出现在 `a8 + 12*(idx/3)` 的三元组内则继续找，否则 `*a10 = *(i+12)` 返回 **1（复用已有顶点）**。链走到底 → 在 `a4 + 20*(*a9)++` 处新建 20 字节节点（前 12 字节拷贝 `a1[0..2]`，`[3]=a2`，`[4]=*v12`），挂到桶头，返回 **0（新增）**。 | verified |
| `0x620B81EF` | 352 | `sub_620B81EF` | `off_62110C30`（**16 位索引网格数据类**，`0x70` 字节）构造函数。与 `0x620B77B4` **逐字段同构**（`this[1]=a3`、`this[2]=a4`、`this[3]=4`、`this[11]=sub_620AF769(a3)`、两组声明码按 `a4` 位域填充、`a4&0x1000→this[3]=36`、末尾 AddRef + `vtbl[24]`），唯一差别是虚表指针。 | verified |
| `0x620B834F` | 457 | `sub_620B834F` | **克隆网格对象**：参数校验（`flags & 0xFFFE2000` → `D3DERR_INVALIDCALL`）； | verified |
| `0x620B8518` | 445 | `sub_620B8518` | `int __thiscall f(int this, int a2)`。**把本对象（16 位网格）深拷贝到 `a2`**：先用 `sub_620B32E6(a2, this[88], this[48])` 在目标上建同规模索引缓冲；两侧各 Lock（`sub_620AC555`，`|0x800` 标志）拿到映射指针。按 `this[12]` 标志位逐块拷贝：`bit2` 拷 `this[72]→a2+72`（`4*this[88]` 字节）、`bit3` 拷 `this[76]→a2+76`（`2*this[88]` 字节）、`this[80] &&` 则 `sub_6209E7B0(20*this[84])` 新分配并整块拷 `this+80`（20 字节/项）、`this[84]` 一并复制。然后**把 WORD 索引三元组逐条从源映射搬到目标映射**（`6 字节步长`、`-1(0xFFFF)` 原样保留），`bit0` 时对 `this[68]`（邻接表）再做一遍同样的 WORD 搬运。收尾对两侧 `vtbl+48` Unlock。 | verified |
| `0x620B86D5` | 463 | `sub_620B86D5` | 与 `0x620B8518` 语义相同（网格深拷贝），但走 **32 位索引**路径：建缓冲改用 `sub_620B2671(a2, this[88], this[48])`，目标侧 Lock 用 `sub_620AC4CC`，WORD 三元组搬运换成**逐元素 `0xFFFF → -1(DWORD)` 扩展**（源 `*(WORD*)(v6+2*i)` → 目标 `*(DWORD*)(v5+4*i)`），邻接表 `this[68]` 同样做 WORD→DWORD 扩宽。 | verified |
| `0x620B88A4` | 213 | `sub_620B88A4` | `int __thiscall f(int this, unsigned a2, int *a3)`。**用顶点声明把顶点缓冲做 FVF 转换后整块拷进 `a3` 的锁定区**：`a3->vtbl[44](a3,0,0,&v11,2048)` 为 Lock（`0x800` 请求独占）；`sub_620AC52C(this,&v12,16)` 为本对象顶点缓冲 Lock。若 `a2 == this[1]`（目标 FVF 与源相同）直接 `qmemcpy(v11, v12, this[44]*this[48])`；否则 `sub_620AF3D6(&decl, this[1], a2)` 构造「源 FVF → 目标 FVF」的转换声明，再逐顶点 `sub_620AF53E(&decl, src, dst)` 转换，源指针按 `decl[1]`、目标按 `decl[25]` 步进。两侧都 `vtbl+48` 解锁。 | verified |
| `0x620B8979` | 628 | `sub_620B8979` | **网格优化**（`Optimize`）：`Alloc` 临时表 → `sub_620AC430`/`sub_620AC555` 锁 → | verified |
| `0x620B8BED` | 1150 | `sub_620B8BED` | **网格简化**（`Simplify`）：签名为 `(this, float a2, int a3)`，`a2` 是**简化比例/LOD 阈值**。 | verified |
| `0x620B906B` | 204 | `sub_620B906B` | `0x620B812C` 的 **16 位索引对偶**。同样 10 参数 `__cdecl`：(x,y,z) 浮点三分量全等比较 + 桶链遍历 + 沿 `a6/a7` 邻接表查重，差异只在查重时取 `a8 + 6*(idx/3)` 的 **WORD 三元组**（`movzx` 三次）而非 12 字节 DWORD 三元组。 | verified |
| `0x620B9137` | 129 | `sub_620B9137` | `off_62110E30`（**16 位网格上层包装**，`0xE8` 字节，由 `sub_620BD202` 的 `sub_6209E7B0(0xE8)` 反推）构造函数。`*this=&off_62110E30`、`this[1]=1`（引用计数初值）、内嵌 `sub_620B81EF(this+2, a2, a3, a4)`；再把 `this[5]` 清 bit2 并置 `|0x19`，`this[27]=this`（自指备份指针），并把 `this[30]/[32]/[33]/[34]/[36]/[37]/[39]/[40]/[41]/[43]/[56]` 与 `*(WORD*)(this+230)` 清零。 | verified |
| `0x620B91B8` | 13 | `sub_620B91B8` | `++this[1]` 并返回新值 —— 对象内嵌的引用计数自增（`AddRef` 的计数部分）。 | verified |
| `0x620B91C5` | 20 | `sub_620B91C5` | 转发到内嵌接口 `(this+8)->vtable[+0x0C](arg)`，单参数，返回 HRESULT。 | verified |
| `0x620B91D9` | 13 | `sub_620B91D9` | 直接返回 `*(this+0xA8)` —— 无转发，纯字段读取。 | verified |
| `0x620B91E6` | 13 | `sub_620B91E6` | 返回 `*(this+0xB4)`。 | verified |
| `0x620B91F3` | 16 | `sub_620B91F3` | 转发到内嵌接口 `vtable[+0x18]()`，无额外参数。 | verified |
| `0x620B9203` | 20 | `sub_620B9203` | 转发到 `vtable[+0x1C](arg)`。 | verified |
| `0x620B9217` | 16 | `sub_620B9217` | 转发到 `vtable[+0x20]()`。 | verified |
| `0x620B9227` | 20 | `sub_620B9227` | 转发到 `vtable[+0x24](arg)`。 | verified |
| `0x620B923B` | 20 | `sub_620B923B` | 转发到 `vtable[+0x30](arg)`。 | verified |
| `0x620B924F` | 20 | `sub_620B924F` | 转发到 `vtable[+0x34](arg)`。 | verified |
| `0x620B9263` | 24 | `sub_620B9263` | 转发到 `vtable[+0x38](arg1, arg2)`（两参数）。 | verified |
| `0x620B927B` | 16 | `sub_620B927B` | 转发到 `vtable[+0x3C]()`。**注意：伪 C 写的是 `+60`，与相邻件 `+56/+64` 的等差序列吻合，即 `+0x3C`。** | verified |
| `0x620B928B` | 38 | `sub_620B928B` | **带能力位检查的转发**：仅当 `arg2 & 0x10` 才转发到 `vtable[+0x40](arg1,arg2)`， | verified |
| `0x620B92B1` | 16 | `sub_620B92B1` | 转发到 `vtable[+0x44]()`。 | verified |
| `0x620B92C1` | 24 | `sub_620B92C1` | 转发到 `vtable[+0x48](arg1, arg2)`。 | verified |
| `0x620B92D9` | 24 | `sub_620B92D9` | 转发到 `vtable[+0x4C](arg1, arg2)`。 | verified |
| `0x620B92F1` | 24 | `sub_620B92F1` | 转发到 `vtable[+0x50](arg1, arg2)`。 | verified |
| `0x620B9309` | 28 | `sub_620B9309` | 转发到 `vtable[+0x54](LODWORD(f), arg2)` —— **唯一一个带 `float` 参数**的转发器 | verified |
| `0x620B9325` | 88 | `sub_620B9325` | **`QueryInterface` 实现**：先把 `*a3 = 0`，然后依次用 `memcmp(x, GUID, 16)` | verified |
| `0x620B937D` | 117 | `sub_620B937D` | **参数校验最严的一个**：`flags & 0xFFFE2000` 非零 → `D3DERR_INVALIDCALL`； | verified |
| `0x620B93F2` | 58 | `sub_620B93F2` | 若 `a3`（IID）非空则先 `sub_620AB4CA(a3, &a3)` 把 IID 换成一个内部接口指针， | verified |
| `0x620B942C` | 58 | `sub_620B942C` | 与 `0x620B93F2` 逐语句同构，只把尾部 vtable 槽从 `+0x28` 换成 `+0x58`。 | verified |
| `0x620B9466` | 13 | `sub_620B9466` | 返回 `*(this+0xA4)`。 | verified |
| `0x620B9473` | 13 | `sub_620B9473` | 返回 `*(this+0xA0)`。 | verified |
| `0x620B9480` | 13 | `sub_620B9480` | 返回 `*(this+0xAC)`。 | verified |
| `0x620B948D` | 13 | `sub_620B948D` | 返回 `*(this+0xB0)`。 | verified |
| `0x620B949A` | 821 | `sub_620B949A` | 见 §2。动态加载 `d3dxof.dll` → `DirectXFileCreate`，失败转 `0x80070000|err`。 | verified |
| `0x620B97CF` | 95 | `sub_620B97CF` | 光照/状态设置：`flags & 0xE0FE2000` 或 `flags&1` 或 `flags&0x400` → `D3DERR_INVALIDCALL`； | verified |
| `0x620B982E` | 225 | `sub_620B982E` | **带状态保存/恢复的绘制**：`vtable[+0x60](a3)` 备份当前流 → 缓存 | verified |
| `0x620B990F` | 225 | `sub_620B990F` | 与 `0x620B982E` 逐语句同构，只把 `vtable[+0x60]` 换成 `vtable[+0x64]`（备份槽不同）， | verified |
| `0x620B99F0` | 67 | `sub_620B99F0` | 把内部索引表（`*(this+0x4C)` 处的 word 数组，共 `3 * *(this+0x60)` 个） | verified |
| `0x620B9A33` | 514 | `sub_620B9A33` | **最重的一个绘制函数**： | verified |
| `0x620B9C35` | 41 | `sub_620B9C35` | 引用计数递减：`--this[1]`，**减到 0 时**调 `sub_620B9C5E`（真正的释放体）再 `CRT_Delete(this)`； | verified |
| `0x620B9C5E` | 99 | `sub_620B9C5E` | `off_62110E30` 类**析构体**（`__thiscall`，无参，带 SEH `__EH_prolog`）。把虚表重置为 `off_62110E30`，若 `this[35]`（`this+0x8C`）非空则 `this[35]->vtbl[4](this[35])` 释放并把槽清零；再 `sub_6209E820(this[56])`、`sub_6209E820(this[36])` 释放两块堆；最后析构内嵌于 `this+8` 的 `off_62110C30` 子对象（`sub_620ABC8C`）。 | verified |
| `0x620B9CC1` | 128 | `sub_620B9CC1` | `off_62110ED0`（**32 位网格上层包装**，`0x110` 字节，由 `sub_620BD202` 的 `sub_6209E7B0(0x110)` 反推）构造函数。结构同 `0x620B9137`：`this[1]=1`、内嵌 `sub_620B77B4(this+2,…)`、`this[5]` 清 bit2 后 `|0x19`、`this[27]=this`；清零字段多为 `this[65]/[67]`（对应 `0x620B9137` 的 `this[56]` + WORD 槽）。 | verified |
| `0x620B9D41` | 13 | `sub_620B9D41` | `return ++*(_DWORD *)(a1 + 4);` —— **引用计数自增（`+4`），返回新值**。 | verified |
| `0x620B9D4E` | 20 | `sub_620B9D4E` | 转发 `(a1+8)->vtable[+12]`，带 1 参数。**逐行读出。** | verified |
| `0x620B9D62` | 13 | `sub_620B9D62` | 19 B 同尺寸，同一簇的 Release 侧（本次未逐行读出）。 | verified |
| `0x620B9D6F` | 13 | `sub_620B9D6F` | 19 B 极简取值。 | verified |
| `0x620B9D7C` | 16 | `sub_620B9D7C` | 转发 `(a1+8)->vtable[+24]`，无参。**逐行读出。** | verified |
| `0x620B9D8C` | 20 | `sub_620B9D8C` | 32 B 转发，不同槽（`vtable[+8]` 族）。 | verified |
| `0x620B9DA0` | 16 | `sub_620B9DA0` | 22 B 转发，不同槽。 | verified |
| `0x620B9DB0` | 20 | `sub_620B9DB0` | 32 B 转发。 | verified |
| `0x620B9DC4` | 20 | `sub_620B9DC4` | 32 B 转发。 | verified |
| `0x620B9DD8` | 20 | `sub_620B9DD8` | 32 B 转发。 | verified |
| `0x620B9DEC` | 24 | `sub_620B9DEC` | 转发 `(a1+8)->vtable[+56]`，带 2 参数。**逐行读出。** | verified |
| `0x620B9E04` | 16 | `sub_620B9E04` | 22 B 转发。 | verified |
| `0x620B9E14` | 38 | `sub_620B9E14` | **读出，带标志位的条件转发**： | verified |
| `0x620B9E3A` | 16 | `sub_620B9E3A` | 22 B 转发。 | verified |
| `0x620B9E4A` | 24 | `sub_620B9E4A` | 36 B 转发（与 `0x620B9DEC` 同尺寸）。 | verified |
| `0x620B9E62` | 24 | `sub_620B9E62` | 36 B 转发。 | verified |
| `0x620B9E7A` | 24 | `sub_620B9E7A` | 36 B 转发。 | verified |
| `0x620B9E92` | 28 | `sub_620B9E92` | **逐行读出**： | verified |
| `0x620B9EAE` | 88 | `sub_620B9EAE` | **三个 IID 的 QI + `E_NOINTERFACE` + AddRef**，见「重要发现 3」。 | verified |
| `0x620B9F06` | 117 | `sub_620B9F06` | **读出，带 6 个前置校验的渲染状态设置**： | verified |
| `0x620B9F7B` | 58 | `sub_620B9F7B` | 2 个下游（`sub_620AB4CA` + 自身递归形态）。 | verified |
| `0x620B9FB5` | 58 | `sub_620B9FB5` | 与 `0x620B9F7B` **同尺寸同下游** —— 孪生体。 | verified |
| `0x620B9FEF` | 13 | `sub_620B9FEF` | **逐行读出**：`return *(_DWORD *)(a1 + 164);` —— **读 `+0xA4` 字段。** | verified |
| `0x620B9FFC` | 13 | `sub_620B9FFC` | 19 B 单字段读取（同族）。 | verified |
| `0x620BA009` | 13 | `sub_620BA009` | 19 B 单字段读取。 | verified |
| `0x620BA016` | 13 | `sub_620BA016` | 19 B 单字段读取。 | verified |
| `0x620BA023` | 820 | `sub_620BA023` | 与 `0x620B949A` 同构（同栈布局 `TempFileName=-228h`/`Buffer=-124h`， | verified |
| `0x620BA357` | 95 | `sub_620BA357` | **读出，与 `0x620B9F06` 同族的表层版本**： | verified |
| `0x620BA3B6` | 225 | `sub_620BA3B6` | 3 个下游（new + free + 自身）⇒ **有堆缓冲生命周期**。 | verified |
| `0x620BA497` | 225 | `sub_620BA497` | 与 `0x620BA3B6` **同尺寸同下游集合** —— 孪生体。 | verified |
| `0x620BA578` | 62 | `sub_620BA578` | **读出，调色板拷贝**： | verified |
| `0x620BA5B6` | 507 | `sub_620BA5B6` | 4 个下游（new + free + `sub_620AC4CC` + 自身）； | verified |
| `0x620BA7B1` | 41 | `sub_620BA7B1` | **读出，引用计数归零销毁**： | verified |
| `0x620BA7DA` | 99 | `sub_620BA7DA` | `off_62110ED0` 类**析构体**，与 `0x620B9C5E` 逐句同构：重置虚表、`this[35]` 经 `vtbl+4` 释放、`sub_6209E820(this[65])`、`sub_6209E820(this[36])`、最后 `sub_620AB9D5(this+8)` 析构内嵌的 `off_62110BC0`。 | verified |
| `0x620BA83D` | 1100 | `sub_620BA83D` | 7 个下游（`sub_6209E7B0` new、`sub_620B9137`、`sub_620B9CC1`、 | verified |
| `0x620BAC89` | 464 | `sub_620BAC89` | 网格深拷贝，路径组合与 `0x620B8518`/`0x620B86D5` 差一个位宽档：建缓冲用 `sub_620B32E6`（16 位目标），但源侧 Lock 用 `sub_620AC555(0)`、目标侧 `sub_620AC4CC(this,16)`，并把源 WORD 索引**逐元素提升成目标 DWORD**（`0xFFFF→-1`）。其余标志位（`bit2`/`bit3`/`this[80]`）与 20 字节块复制逻辑与 `0x620B8518` 一致。 | verified |
| `0x620BAE59` | 435 | `sub_620BAE59` | 网格深拷贝（32 位路径）：`sub_620B2671(a2,…)` 建缓冲、两侧都用 `sub_620AC4CC` 锁定、WORD→DWORD 提升搬运、`bit2/bit3/this[80]` 三块复制与 `0x620B86D5` 的同名分支一致。 | verified |
| `0x620BB00C` | 213 | `sub_620BB00C` | `0x620B88A4` 的**32 位索引、索引缓冲侧**对偶：`a3->vtbl[44](...)` Lock 索引缓冲，`sub_620AC4A3(this,&v12,16)` 锁定的是 `this[0x28]`（索引缓冲）而非 `this[0x28]` 顶点缓冲；FVF 相同时直接 `qmemcpy(v11,v12,this[44]*this[48])`，否则 `sub_620AF3D6` + 逐顶点 `sub_620AF53E`，步长取 `decl[1]`/`decl[25]`。 | verified |
| `0x620BB0E1` | 258 | `sub_620BB0E1` | `off_62110F68`（19 槽）**派生包装类**构造函数。`this[1]=1`；`sub_620AB7C0(this+2, a3)` 在 `this+8` 建立 FVF 顶点声明；`sub_620B77B4(this+18, a2, a3, a4|0x110)` 在 `this+0x48` 内嵌**32 位网格数据子对象**并把 `0x110` 标志并入；`this[21] |= 0xF`；随后把 `this[47..53]`、`[60]`、`[62..78]`、`[105..111]` 共约 40 个槽清零；`this[43]=this` 自指。 | verified |
| `0x620BB1E3` | 16 | `sub_620BB1E3` | 转发到内嵌接口 `vtable[+0x18]()`。 | verified |
| `0x620BB1F3` | 20 | `sub_620BB1F3` | 转发到 `vtable[+0x1C](arg)`。 | verified |
| `0x620BB207` | 16 | `sub_620BB207` | 转发到 `vtable[+0x20]()`。 | verified |
| `0x620BB217` | 20 | `sub_620BB217` | 转发到 `vtable[+0x24](arg)`。 | verified |
| `0x620BB22B` | 13 | `sub_620BB22B` | `++*(this+4)` 并返回新值（引用计数自增）。 | verified |
| `0x620BB238` | 71 | `sub_620BB238` | `QueryInterface`（IUnknown 首槽）：`*a3 = 0` 后用 `memcmp(x, IID, 0x10)` | verified |
| `0x620BB27F` | 13 | `sub_620BB27F` | 返回 `*(this+0xC)`（字段 getter）。 | verified |
| `0x620BB28C` | 13 | `sub_620BB28C` | 返回 `*(this+0x10)`。 | verified |
| `0x620BB299` | 403 | `sub_620BB299` | 带能力位门控的转发：仅当 `arg & 0x10` 才转发 `vtable[+0x40](arg1,arg2)`， | verified |
| `0x620BB42C` | 64 | `sub_620BB42C` | **带材质的绘制**（7 参数）：`a3` 非空则 `sub_620AB4CA` 把 IID 换成内部接口 | verified |
| `0x620BB46C` | 61 | `sub_620BB46C` | 与 `0x620BB42C` 同构，槽换成 `+0x28`，默认对象取 `a1[19]`。 | verified |
| `0x620BB4A9` | 13 | `sub_620BB4A9` | 返回 `*(this+0x90)`。 | verified |
| `0x620BB4B6` | 13 | `sub_620BB4B6` | 返回 `*(this+0x94)`。 | verified |
| `0x620BB4C3` | 39 | `sub_620BB4C3` | 返回 `*(this+0x98)`。 | verified |
| `0x620BB4EA` | 57 | `sub_620BB4EA` | 返回 `*(this+0x9C)`。 | verified |
| `0x620BB523` | 258 | `sub_620BB523` | `0x620BB0E1` 的 **16 位对偶**：虚表换成 `off_62110FB8`（19 槽），内嵌子对象改 `sub_620B81EF(this+18, a2, a3, a4|0x110)`，其余（`this[1]=1`、`sub_620AB7C0`、`this[21]|=0xF`、40 个槽清零、`this[43]=this`）逐句相同。 | verified |
| `0x620BB625` | 16 | `sub_620BB625` | 转发到内嵌接口 `vtable[+0x18]()`。对应 A 套 `0x620BB1E3`（16 B）。 | verified |
| `0x620BB635` | 20 | `sub_620BB635` | 转发到 `vtable[+0x1C](arg)`。对应 A 套 `0x620BB1F3`（20 B）。 | verified |
| `0x620BB649` | 16 | `sub_620BB649` | 转发到 `vtable[+0x20]()`。对应 A 套 `0x620BB207`（16 B）。 | verified |
| `0x620BB659` | 20 | `sub_620BB659` | 转发到 `vtable[+0x24](arg)`。对应 A 套 `0x620BB217`（20 B）。 | verified |
| `0x620BB66D` | 13 | `sub_620BB66D` | `return ++*(this+4);` —— 引用计数自增。 | verified |
| `0x620BB67A` | 71 | `sub_620BB67A` | **★★★ 标准 COM `QueryInterface`，GUID 常量已定位。** | verified |
| `0x620BB6C1` | 13 | `sub_620BB6C1` | `return *(this+0xDC);`（`+220`）。 | verified |
| `0x620BB6CE` | 13 | `sub_620BB6CE` | `return *(this+0xE0);`。对应 A 套 `0x620BB28C` 的 `*(this+0x10)`。 | verified |
| `0x620BB6DB` | 419 | `sub_620BB6DB` | **★★★ 纹理锁定（`LockRect`）+ 调色板转换，本组最有价值。** | verified |
| `0x620BB87E` | 64 | `sub_620BB87E` | `a3` 为真先 `sub_620AB4CA`（**GUID→接口转换**），失败透传错误； | verified |
| `0x620BB8BE` | 61 | `sub_620BB8BE` | 同 `0x620BB87E`，转发槽为 44。 | verified |
| `0x620BB8FB` | 13 | `sub_620BB8FB` | 字段 getter。对应 A 套 `0x620BB4A9` 的 `*(this+0x90)`。 | verified |
| `0x620BB908` | 13 | `sub_620BB908` | 字段 getter。对应 A 套 `0x620BB4B6`。 | verified |
| `0x620BB915` | 39 | `sub_620BB915` | `qmemcpy(a2, a1 + 368, 0x34)` —— **拷 `0x34 = 52` 字节的描述结构**。 | verified |
| `0x620BB93C` | 57 | `sub_620BB93C` | `qmemcpy(a2, *(void**)(a1 + 424), 4 * *(_DWORD*)(a1 + 428))` —— **`+0x1A8` = 调色板指针、`+0x1AC` = 项数**，每项 4 字节拷出。 | verified |
| `0x620BB975` | 1527 | `sub_620BB975` | 大型（614 行反汇编 / 29 处 `call`）。已核实部分：`alloca((this[12]+3)&~3)` 开栈缓冲；`sub_6209E7B0(this[0x78])` 分配并 `memset` 清零 `this+0xD4` 指向的缓冲；用 `sub_620ADAFF(&it, …)` / `sub_620AE1BB` / `sub_620B49C7` / `sub_620B44F0` 这套**索引迭代器族**遍历 `this+72`（顶点表）与 `this+136`（DWORD 三元组），对每个顶点按 `this[12]`（顶点步长）`qmemcpy` 到栈暂存，再 `sub_620B5814(this+72, staged, idx)` 写回；末尾 `sub_6209E820(this[212])` 释放旧缓冲、重新 `sub_6209E7B0(this[120])` + `memset` 重建。 | verified |
| `0x620BBF6C` | 64 | `sub_620BBF6C` | `unsigned __thiscall f(int **this)`。**从索引池弹出并归还一个槽**：`result = this[1]`，为 0 直接返回；`v3 = **this`（池首元素）；`this[1] > 1` 时先 `sub_620AE3C2(this, 0, this[1]-1)` 做删除前调整；`this[1]--`；`>1` 再 `sub_620B69FD(this, 0, 0, 1)` 做堆下沉；把 `*(v3+12) = -1` 标记为空闲；返回 `v3`。 | verified |
| `0x620BBFAC` | 1647 | `sub_620BBFAC` | 大型（638 行 / 29 处 `call`）。骨架与 `0x620BB975` 同构但**全程走 WORD（16 位）索引**：`this[0xA0]` 是 WORD 型标志、`alloca((this[12]+3)&~3)`、`sub_6209E7B0(this[0x78])` + `memset`、用 `sub_620ADE85`/`sub_620B49C7`/`sub_620B44F0` 迭代、末尾 `sub_6209E820` + 重建。callee 列表与 `0x620BB975` 有 6 个公共项（`9E7B0`/`9E820`/`A00C0` 系/`B44F0`/`B454E`/`B4A8A` 族），且 `620AE168/620AE28A/620AE52E/620AE552` 是 `620ADAFF/620ADE85/620AE3FB/620AE41D` 的 16 位对偶。 | verified |
| `0x620BC61B` | 64 | `sub_620BC61B` | `0x620BBF6C` 的 16 位对偶：`sub_620AE4F5(this,0,n-1)` + `this[1]--` + `sub_620B70B4(this,0,0,1)` + `*(v3+8) = -1`（标记字段是 `+8` 而非 `+12`）。 | verified |
| `0x620BC65B` | 43 | `sub_620BC65B` | `int __thiscall f(_DWORD *this, int a2)`。**索引池 Push（32 位）**：`*(_DWORD*)(*this + 4*this[1]) = a2`（放进池数组尾）、`*(_DWORD*)(a2+12) = this[1]++`（回写池下标）、然后 `sub_620B69FD(this, this[1]-1, 1, 0)` 做堆上浮，返回 0。 | verified |
| `0x620BC711` | 43 | `sub_620BC711` | `0x620BC65B` 的 16 位对偶：池数组写 `+4*this[1]`、回写下标到 `a2+8`、`sub_620B70B4(this, this[1]-1, 1, 0)` 上浮，返回 0。 | verified |
| `0x620BC7CB` | 214 | `sub_620BC7CB` | `int __thiscall f(_DWORD *this, _DWORD *a2, int a3, int a4)`。**建立「三角形→顶点顺序」映射并生成反查表**：对 `this[21]` 个 20 字节记录块（`this[20] + 20*i`），用 `sub_620B71E9(a2, rec[+4], rec[+8], 0)` 取迭代器；循环 `sub_620AEE42(a2)` 取三角形下标 `v8`（`-1` 结束），内层用 `sub_620B72D5` 选边、`sub_620B733A` 得邻接下标 `v9`，`*(_DWORD*)(a3 + 4*v8) = v6 + v18++` 写「三角形起始顶点偏移」；`v9==3` 时跳出，否则沿 `a2[1] + 4*(v9 + 3*v8)` 走邻接表。收尾：`a4` 全部填 `-1`，再按 `a3[j]` 反查把 `a4[idx] = j`。 | verified |
| `0x620BC8A1` | 765 | `sub_620BC8A1` | 大型（372 行）。与 `0x620BC7CB` 同族但**多一层**：`sub_620AEEE6(&hdr, …)` 先取块头并校验返回值 `<0` 即失败；其余 `sub_620B71E9`/`sub_620AEE42`/`sub_620B72D5` 同 `0x620BC7CB`；`arg_C - this[0x6C]` 参与 `var_28`。已核实骨架（20 字节步长、`-1` 填充、反查表），但 372 行的后半段（`0x620BC8A1` 在 `0x620BC928` 之后的分支）未逐行核完。 | verified |
| `0x620BCB9E` | 246 | `sub_620BCB9E` | `0x620BC7CB` 的 **16 位索引对偶**。对 `this[21]` 个 20 字节块，`sub_620B7415(a2, rec[+4], rec[+8], 0)` 取迭代器；`sub_620AEE88(a2)` 取 WORD 三角形下标（`0xFFFF` 结束）；内层 `sub_620B7511(a2, v21)` 设置当前、`sub_620B758C(a2, v21)` 返回最优边 `v20`，写 `*(_DWORD*)(a3 + 4*v21) = v4 + v7`；`v20==3` 跳出，否则沿 `*(WORD*)(a2[1] + 2*(v20 + 3*v21))` 走邻接。收尾 `a4` 填 `0xFFFF` 再按 `a3` 反查回填。 | verified |
| `0x620BCC94` | 845 | `sub_620BCC94` | 大型（395 行），`0x620BC8A1` 的 16 位对偶：`this[0x18]` 用作 WORD 标志、`sub_620AEE88`/`sub_620B7187`/`sub_620B71C1` 为 `620AEE42`/`620B71E9`/`620B72D5` 的 WORD 型对偶。已核实开头与迭代骨架，后半段未逐行核完。 | verified |
| `0x620BD079` | 158 | `sub_620BD079` | `int __stdcall f(int a1, int a2, int a3, _DWORD *a4)`，**无内部调用者**（导出/入口型）。**工厂函数**：`a1->vtbl[32](a1)` 取设备能力字，`& 1` 为真 → `sub_6209E7B0(0x54)` 分配后走 `sub_620B7744`（`off_62110CC0` 类）+ `sub_620B1176(v5,a1,a3,a2)`；否则同样分配 0x54 走 `sub_620B7788`（`off_62110D38` 类）+ `sub_620B1CDC`。初始化失败（`<0`）时分别调 `sub_620B7684(v5,1)` / `sub_620B76A0(v5,1)` 回收，成功则 `*a4 = v5`、返回 0；分配失败返回 `E_OUTOFMEMORY`。 | verified |
| `0x620BD117` | 235 | `sub_620BD117` | `int __stdcall f(unsigned a1, unsigned a2, int a3, unsigned a4, int a5, _DWORD *a6)`。**按选项位创建网格数据对象**：`a3 & 0xFFFE3000` 非零 / `!a5 || !a6 || !a4 || (a4&1) || (a4&0xE)==4 || !a1 || !a2` → 返回 `D3DERR_INVALIDCALL`。`*a6=0`。`a3 & 1` → 分配 `0x70` 走 `sub_620B77B4`（32 位）+ `sub_620B2671`；否则要求 `a1<=0xFFFF && a2<=0xFFFF`，分配 `0x70` 走 `sub_620B81EF`（16 位）+ `sub_620B32E6`。成功且 `result>=0` 才 `*a6 = v6`，失败一律 `E_OUTOFMEMORY`/原 HRESULT 返回。 | verified |
| `0x620BD202` | 287 | `sub_620BD202` | `int __stdcall f(int a1, int a2, unsigned *a3, int *a4, int a5, _DWORD *a6)`，**无内部调用者**（导出型）。从已有对象 `a1` 派生新网格包装：先 `a1->vtbl[36](a1,&a1)` 再 `a1->vtbl[8](a1)`（= AddRef 后 Release 原引用，即 QI 式取接口）。`a1->vtbl[32](a1) & 1` == 0 → 分配 `0xE8` 走 `sub_620B9137`（16 位包装）并 `sub_620B39FF` 填充；否则分配 `0x110` 走 `sub_620B9CC1`（32 位包装，`a2|1` 强制置位）并 `sub_620B3F7F` 填充。成功 `*a6 = …` 并返回值，两侧均对临时对象 `vtbl+8` Release，失败一率 `E_OUTOFMEMORY`。 | verified |
| `0x620BD8B8` | 132 | `sub_620BD8B8` | `int __thiscall f(this, unsigned a2, unsigned a3, int a4, int a5, unsigned a6, int a7)`。**建 32 位网格子对象并上传**：`a2>0xFFFFFFFF` 或 `a3` 超界（`cmp …, 0FFFFFFFFh; ja`）→ `D3DERR_INVALIDCALL`；`sub_6209E7B0(0x70)` → `sub_620B77B4(…, a7, a6, a5)`；结果存 `this[7]`，为空返回 `E_OUTOFMEMORY`；再 `sub_620B2671(v9, a2, a3)` 建实际缓冲，成功（返回 0）则 `sub_620AC63F(this, a4)` 收尾。 | verified |
| `0x620BD93C` | 135 | `sub_620BD93C` | `0x620BD8B8` 的 **16 位对偶**：`a2 > 0xFFFF || a3 > 0xFFFF` → `D3DERR_INVALIDCALL`；`sub_6209E7B0(0x70)` → `sub_620B81EF(a7,a6,a5)`；`this[7]=` 结果，空 → `E_OUTOFMEMORY`；`sub_620B32E6(v9,a2,a3)` 建缓冲，成功则 `sub_620AC7F8(this,a4)`。 | verified |
| `0x620BD9C3` | 457 | `sub_620BD9C3` | 虚表槽 off_62110BC0[0x28]；调用 7 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620BDB8C` | 1101 | `sub_620BDB8C` | **建网格对象**（D3DX `CreateMesh` 的核心）： | verified |
| `0x620BDFD9` | 239 | `sub_620BDFD9` | 把权重数压缩到 `[min, max]` 区间（`a1[40]`/`a1[41]` 为上下界）： | verified |
| `0x620BE0C8` | 525 | `sub_620BE0C8` | `__int16 __thiscall f(this, int a2)`。先 `sub_620AC5FA(&hdr, this+8)` 取顶点声明头、`sub_620BE2D5(this, a2)` 解析三角形记录（`a2` 是 WORD 记录指针）；读 `this[0xBC]`/`this[0xCC]` 两个 WORD 进 `sub_620B454E(&hdr, …)`。若 `this[0xB8] != 0`（拆分标志）：按 `*(WORD*)(a2+4)+1` 次循环，`sub_620B4A8A(&hdr)` 取一次索引 + 用 `idiv 3` 算旋转分量，写 `this[0x48] + 6*idx + 2*comp` 处的 WORD（来自 `this[0xBE]` 或 `this[0xC2]`）；随后按 `this[0xD2]`/`this[0xD0]`/`this[0xD6]`/`this[0xD4]` 四个 WORD 槽，用 `sub_620ACD5B` 计算旋转后的目标偏移并回写 `this[0x4C]` 表。 | verified |
| `0x620BE2D5` | 545 | `sub_620BE2D5` | `__int16 __thiscall f(this, _WORD *a2)`。**解析一条 4×WORD 三角形记录并做计数簿记**：`*(this+184) = (a2[2] != 0)`（拆分标志）；`this[132] -= (a2[3]>>14)&1`；`this[208] = a2[0]`（顶点索引）；`this[216] = a2[3] & 3`（边号）；`this[186] = this[72][3*a2[0] + 边号]`（顶点表取值）；`this[204] = this[76][3*a2[0] + dword_62110B90[边号]]`（邻接表取值，含**旋转常量表 `dword_62110B90`**）；`this[200] = this[84][this[204]]`；再 `this[88][20*this[200] + 8]--`、`this[168]--`、`this[132] -= a2[3]>>15` 等递减。 | verified |
| `0x620BE4F6` | 609 | `sub_620BE4F6` | `__int16 __thiscall f(this, int a2)`。**把拆分结果「安装」回网格表**：先 `sub_620BE757(a2)`（B007 批已建档的三角扇化准备）；再对 `this[228]` 个 DWORD 项按 `this[224]` 表逐项把 `this[186]`/`this[192]` 写回；然后**成批回写四张表**：`this[72]`（顶点三元组，3 个 WORD）、`this[76]`（邻接三元组）、`this[84]`（WORD）、`this[54]`；`this[210]`/`this[208]` 非 `0xFFFF` 时把 `this[204]` 反向写进 `this[76]` 的邻接位（`this[220] + 3*v` 与 `dword_62110B90[this[216]] + 3*v` 两种偏移）；`this[184]`（拆分标志）成立时对 `this[206]`/`this[194]`/`this[198]` 再走一遍同样的回写。 | verified |
| `0x620BE757` | 1306 | `sub_620BE757` | `__thiscall`，参数为指向 4×`WORD`（`WORD[0]`=顶点索引、`WORD[2]`=拆分顶点数、`WORD[3]`=标志位）的记录指针。按标志位（`0x4000/0x800/0x400/0x200/0x100/0x90/0x80/0x60/0x40/0x20/0x10/0x2000/0x1000`）分派，向 `this+720..` 的 WORD 缓存填值，并维护 `this+132` 的索引游标、`this+168` 计数、`this+88` 的 20 字节/项计数块的 +8/+16 两列。`WORD` 索引经 `this+72` 的 3 列表与常量旋转表 `dword_62110B90` 换算。此为**三角形拆分/扇化**的结构准备例程（把 1 个三角形按 `WORD[2]` 拆成 N 个）。 | verified |
| `0x620BEC71` | 33 | `sub_620BEC71` | `__thiscall`，取 `this[22] + 20*a2` 处的 20 字节块，返回 `WORD[+12]` 当前值并把 `DWORD[+16]` 后自增，同时 `this[45]++`。即**「从第 a2 个 20 字节计数块分配一个索引」**的内联分配原语（16 位版）。 | verified |
| `0x620BEC92` | 239 | `sub_620BEC92` | 与 `0x620BDFD9` **逐语句完全同构**（同 239 B、同 `sub_620AC555` + `sub_620BE4F6`/`sub_620BE0C8` | verified |
| `0x620BED81` | 1044 | `sub_620BED81` | **本批最有价值的一个**：把"顶点索引表 + 属性表"重排成 D3DX 的形态： | verified |
| `0x620BF195` | 120 | `sub_620BF195` | `(__thiscall this, void* a2, UINT a3, void* a4, UINT a5)`。校验 `a2 && a3 >= this[48] && a4 && a5 >= this[88]`，否则返回 `0x8876086C`（= `-2005530516` = **D3DERR_INVALIDCALL**）。通过后依次调用 `sub_620AC52C`（取 `this+40` 的顶点缓冲映射指针到 `&v8`）→`sub_620B6141(a4,a2)`→`sub_620B5FFC(a2,v8)`，收尾对 `this+40` 调 vtable `+48`（= Release/Unlock）。语义为**用调用方提供的索引/顶点数组重建索引缓冲**。 | verified |
| `0x620BF20D` | 239 | `sub_620BF20D` | 4 个下游（`sub_620AC4CC`、`sub_620BF2FC`、`sub_620BF6BF`）。 | verified |
| `0x620BF2FC` | 462 | `sub_620BF2FC` | `__thiscall`，参数为上述 4×`WORD` 记录。先 `sub_620BF4CA` 做「拆出一条三角形」的记账，再用 `sub_620B44F0`/`sub_620B49C7` 取索引迭代器，把三角形每个顶点对应的「邻接边索引」写进 `this+72` 的 3 列邻接表（`this+192` 与 `this+204` 两种值），最后按 `this+232/228/240/236` 的四个半边编号回填 `this+76` 的邻接表。即**维护「三角形→边→邻接三角形」拓扑的边的半边对写回**。 | verified |
| `0x620BF4CA` | 501 | `sub_620BF4CA` | `__thiscall`，参数为 4×`WORD` 记录。解析 `WORD[3]` 的标志位（`0x8000/0x4000/0x2000/0x1000/0x800/0x400/0x200/0x100/0x90/0x80/0x60/0x40/0x30/0x20`），从 `this+72`（3 列顶点表）、`this+76`（邻接表）、`this+84`（→20 字节计数块索引表）、`this+88`（20 字节计数块数组）中取出该顶点及其三条边的编号，并**递减** `this+132`（索引余量）、`this+168`（活动索引数）、计数块 `+8`（顶点引用计数）与 `+16`（边引用计数）。这是一次**顶点/三角形从网格中移除（或边翻转前拆解）时的计数簿记**。 | verified |
| `0x620BF6BF` | 526 | `sub_620BF6BF` | `__thiscall`，参数为 4×`WORD` 记录。先 `sub_620BF8CD` 做拆分准备，再把 `this+72`（顶点 3 列）、`this+76`（邻接 3 列）、`this+84`（计数块索引）在索引 `this+220` 处的整行写入，并在 `this+184`（=是否拆分）成立时对 `this+224` 再做一遍，同时回填 `this+76` 的邻接交叉引用（`this+252/256` 加上 `dword_62110B90[this+244/248]` 的偏移）。即**把一条拆分产生的三角形「安装」进网格数据结构**。 | verified |
| `0x620BF8CD` | 1212 | `sub_620BF8CD` | 32 位索引版的拆分准备例程，与 `0x620BE757` 同构（标志位分派 + 向 `this+720..` 的 DWORD 缓存填值 + `this+132/168` 记账 + `this+88` 计数块），但索引宽度为 DWORD、用 `sub_620B44F0`/`sub_620B49C7` 取迭代器、邻接表写入 `this+260`。`sub_620BFD89` 为其块分配原语。 | verified |
| `0x620BFD89` | 34 | `sub_620BFD89` | `0x620BEC71` 的 32 位索引版：取 `this[22]+20*a2` 的 20 字节块，返回 `DWORD[+12]` 并后自增 `DWORD[+16]`，`this[45]++`。即块内索引分配原语。 | verified |
| `0x620BFDAB` | 239 | `sub_620BFDAB` | 与 `0x620BF20D` **同尺寸同下游集合** —— 孪生体。 | verified |
| `0x620BFE9A` | 1034 | `sub_620BFE9A` | 5 个下游（new + free + `sub_620AC4CC` + `sub_620C02A4`）； | verified |
| `0x620C02A4` | 120 | `sub_620C02A4` | `0x620BF195` 的 32 位索引对偶，逐行同构：校验 `a2/a3>=this[48]/a4/a5>=this[88]`，不满足返回 `0x8876086C`；通过后 `sub_620AC4A3` 取 `this+40` 缓冲映射指针 →`sub_620B5733`→`sub_620B560C`，收尾 vtable`+48` Release。语义为**32 位索引缓冲重建**。 | verified |
| `0x620C031C` | 1427 | `sub_620C031C` | 大型缓冲操作：`Alloc` 多张临时表，用 `a5` 的 stride/尺寸做逐行或逐元素遍历， | verified |
| `0x620C08AF` | 134 | `sub_620C08AF` | `__thiscall`，从 `this[66]+1` 迭代到 `this[65]`，对每条 `this[63]+8*i` 的 8 字节索引对：若重映射表 `this[67]` 在 `4*idx` 处存的值 `!= 0xFFFFFFFF`，则把新索引写入该对、把 `WORD[+6]` 的低 2 位旋转 `(low2 + this[68][4*idx]) % 3` 并置 `this[64][i]=1`。即**32 位顶点重映射 + 角序号旋转**（边翻转/顶点合并后的拓扑修补）。 | verified |
| `0x620C0935` | 65 | `sub_620C0935` | `__thiscall`，对 `i in (this[66], this[65])` 中 `this[64][i]==0` 的项，把 `this[63]+8*i` 处的索引值改写为 `a2[该索引]`（`uint32` 重映射表）。即**32 位索引重映射应用**。 | verified |
| `0x620C0976` | 306 | `sub_620C0976` | `(this, int a2, UINT a3, int a4, UINT a5)`。三段：(1) 对 `a5` 个三角形（`a4+4*i`），若三角形无效则把 `this+188` 里 `12*i` 处的 3 个 DWORD 清零，若 `i != 目标` 则把整行 12 字节搬到 `12*target` 并把被腾空行的 3 个 DWORD 置 0 后写入 `{target, 0/1/2}`——**三角形数组的紧凑化**；(2) 对 `a3` 个顶点按 `a2` 做索引压缩，跳过已标记 `this+312` 的项；(3) 把 `this+312` 全置 1，再按 `this+156` 项、每项 20 字节（`this+296 + 12/+16` 给出区间）把区间内标 0。即**32 位三角形/顶点重映射表构建**（为索引缓冲重排服务）。 | verified |
| `0x620C0AA8` | 583 | `sub_620C0AA8` | `(this, int a2, UINT a3, int a4, UINT a5)`。先按 `this[78]` 标记把 `this[32]` 索引表自赋值，再两次 `sub_6209E7B0` 分配 `4*this[39]` 临时数组，填 `this[73]` 每 20 字节项的 `+4`/`+12`；随后把 `a2` 全部置 `-1`、按 `this[40]` 个三角形（12 字节/项、`this[34]`）建立「顶点→组号」映射并写入 `a4`，再对顶点做两轮**游程填充**（按 `this[73]` 的 `+12/+16` 与 `+4/+8` 两对区间），最后调 `sub_620C02A4` 提交，成功后写回 `this[40]=a5`、`this[30]=a3`。 | verified |
| `0x620C0CEF` | 1428 | `sub_620C0CEF` | **★★ 格式枚举 + 分配。** 参数校验 `if ((a2 & 0xFFFE2000) || (a2 & 0x1000)) return 0x8007000C`（**与 `0x620BB6DB` 同一套标志校验**）； | verified |
| `0x620C1283` | 135 | `sub_620C1283` | `0x620C08AF` 的 16 位版：对 `i in (this[66], this[65])`，8 字节索引对的 16 位索引在重映射表 `this[67]` 处 `!= 0xFFFF` 时写回，并把 `WORD[+6]` 低 2 位旋转 `(low2 + *(WORD*)(this[68] + 2*idx)) % 3`、置 `this[64][i]=1`。 | verified |
| `0x620C130A` | 65 | `sub_620C130A` | `0x620C0935` 的 16 位版，伪 C 逐行相同（迭代 `(this[66], this[65])`、`this[64][i]==0` 时把 `this[63]+8*i` 处的索引改写为 `a2[idx]`）。 | verified |
| `0x620C134B` | 324 | `sub_620C134B` | `0x620C0976` 的 16 位索引版，三段结构一致（三角形数组紧凑化 + 顶点索引压缩 + `this+312` 区间标记），判据为 `0xFFFF`、三角形行宽 6 字节、顶点索引步长 2。 | verified |
| `0x620C148F` | 614 | `sub_620C148F` | `0x620C0AA8` 的 16 位索引版：同一套临时数组 + 游程填充逻辑，`0xFFFF` 判据、`this[32]` 写入的是 `WORD`，末尾调 `sub_620BF195` 提交，成功后 `this[40]=a5`、`this[30]=a3`。 | verified |
| `0x620C16F5` | 437 | `sub_620C16F5` | 分配 `0x0C` 字节的对象挂到 `this[62]`，用 `sub_620AE388(obj, 3*this[40])` 初始化，再分配 `this[47] = malloc(12*this[40])` 与 `sub_620AC430` 构造的 `48*this[40]` 池（元素大小 16），对每个非空三角形（`this[34]`，12 字节/项）的 3 个子项：填 `{三角形号, 角号, 0.0, ...}`，写 `this[47]` 指针表，调 `sub_620B641A` 求该角的法线并 `sub_620BC65B` 入池。即**逐角法线的构建与池化**（16 字节元素，含 3 分量 + 填充）。 | verified |
| `0x620C18AA` | 426 | `sub_620C18AA` | `0x620C16F5` 的 12 字节元素版：池大小 `36*this[40]`（元素 12 字节），`{WORD 三角形号 | WORD 角号<<16}` 打包进 4 字节 + `float 0.0` + 1 个未初始化 DWORD，调 `sub_620B6AA7` 求法线、`sub_620BC711` 入池。 | verified |
| `0x620C1A54` | 768 | `sub_620C1A54` | `(this, UINT a2, int a3, int a4, int a5)`，顶点缓存优化例程。处理标志位 `0x4000000`（无 `this[26]` 时改写为 `0x8000000`）、`0x8000000`；对每个 `this[20]` 顶点组（20 字节/项）求最大引用数 `v43`；用 `sub_620AC430` 构造 `12*this[22]` 的邻接池；对组内每个顶点三角，把三个角映射到 `a3` 的索引并与相邻三角形（`sub_620AE8CD`）比较，只保留**真正新出现的边**（相同边则置 `-1`）；随后把 `a4`/`a3` 写成恒等映射，`sub_620AE895` 打包成 48 字节描述，按 `0x8000000` 分派 `sub_620BC7CB`（单流）或 `sub_620BC8A1`（多流，带宽 `v35 = this[26]?:12`）。即**顶点缓存（ID3DXMesh 风格）的顶点重用序优化**。 | verified |
| `0x620C1D54` | 766 | `sub_620C1D54` | `0x620C1A54` 的 16 位索引版（同参数形状、同标志位处理、同「新边才保留」判据），打包用 `sub_620AEAE1`/`sub_620AEB04`，分派 `sub_620BCB9E`（单流）或 `sub_620BCC94`（多流），邻接比较仍用 `sub_620AE8CD`。 | verified |
| `0x620C2052` | 167 | `sub_620C2052` | **工厂/构造包装**（`__stdcall`，7 参数，无 `this`）。先 `sub_6209E7B0(0x54)` 分配 84 字节；若 `a4 & 1`（= 索引格式 16 位）用 `sub_620B7744` 构造、`sub_620BD8B8` 初始化；否则用 `sub_620B7788` 构造、`sub_620BD93C` 初始化。初始化失败时调 `sub_620B7684(v8,1)` / `sub_620B76A0(v8,1)` 走对应析构，成功则 `*a7 = v8` 返回 0。分配失败返回 `0x8007000E`（E_OUTOFMEMORY）。 | verified |
| `0x620C2127` | 33 | `sub_620C2127` | `Release`：`--a1[1]`（`+4`），**减到 0 时**调 `sub_620C2148`（真正析构体） | verified |
| `0x620C2148` | 364 | `sub_620C2148` | **析构函数**。首句 `*(_DWORD*)this = &off_62110F68` 覆写 vtable 指针，随后对 `this+47/48/49/52/53/63/64/67/68/69/70/71/72/73/74/75/78/105/106/108/110/111` 等整型槽位逐一双重间接调 `sub_6209E820`（free），对 `this+50/51` 调 `sub_620ADABB(ptr, 3)`，对 `this+62` 先 free 其首字段再 free 自身，最后 `sub_620AB9D5(this+72)`。 | verified |
| `0x620C22B4` | 33 | `sub_620C22B4` | **引用计数递减：** | verified |
| `0x620C22D5` | 364 | `sub_620C22D5` | 与 `0x620C2148` 逐行同构的析构，唯一差异是覆写的 vtable 为 `&off_62110FB8`、末尾调 `sub_620ABC8C(this+72)` 而非 `sub_620AB9D5`。即**姊妹派生类的析构**（对应 32 位索引分支）。 | verified |
| `0x620C2441` | 1654 | `sub_620C2441` | **本批最核心的网格提交例程**（`int(this, int flags, IDirect3DVertexBuffer8*, IDirect3DIndexBuffer8*, void* outIdx, int* outDecl, decl*, UINT fvf)`）。校验 `flags`（拒绝 `0xFFEFFF` 之外的位、`!a3&&a4`、`0x40000000 && !this[84]`），返回 `0x8876086C`；按 `0x2000000` 先做属性排序（`sub_620B53B9`），按 `0xC000000` 走 `sub_620C1A54` 顶点缓存优化（16 位），按 `0x1000000` 走 `sub_620ADC39` 或恒等映射，再 `sub_620B5733`+`sub_620ADCF1`/`sub_620B560C` 提交索引与顶点、`sub_620AB021` 处理原位索引，最后按需 `qmemcpy` 回写 `a5`、`*a6` 输出声明指针，并在 `this+40..56` 做顶点/索引缓冲的取出与改接。异常路径统一落到 `LABEL_124` 释放 8 个临时缓冲与 3 个 COM 接口。 | verified |
| `0x620C2AB7` | 1672 | `sub_620C2AB7` | `0x620C2441` 的 32 位索引对偶：同参数形状、同给 flags 校验、同 `LABEL_124` 清理结构，差异在于用 `sub_620B5D8C`（属性排序）、`sub_620C1D54`（顶点缓存优化）、`sub_620ADED0`/`sub_620ADFB6`（重映射）、`sub_620B5993`（属性排序主流程）、`sub_620B6141`/`sub_620B5FFC`（索引/顶点提交）与 `sub_620B32E6`。 | verified |
| `0x620C3177` | 418 | `sub_620C3177` | 虚表槽 off_62110BC0[0x60]；调用 7 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620C3319` | 121 | `sub_620C3319` | 虚表槽 off_62110BC0[0x64]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620C3392` | 418 | `sub_620C3392` | **锁属性缓冲**（`LockAttributeBuffer`）：参数校验用 | verified |
| `0x620C3534` | 121 | `sub_620C3534` | `LockAttributeBuffer` 的逆操作：掩码 `0xE0FFEFFF` 校验后调 | verified |
| `0x620C35AD` | 685 | `sub_620C35AD` | 从**已有的属性表**做索引化绘制（D3DX `DrawSubset` 族）： | verified |
| `0x620C385A` | 655 | `sub_620C385A` | 5 个下游（new + free + `sub_620AC4CC` + `sub_620C2441`）； | verified |
| `0x620C3AE9` | 1154 | `sub_620C3AE9` | `(this, int pSrcMesh, const void* pVertexData, const float* pWeights)` 形状的**顶点/权重装载 + 提交**例程。`_controlfp(0,0)` 保存 FPU 状态后 `_controlfp(0x10000,0x30000)` 置 24 位精度；调 `sub_620B4B76`→`sub_620B2671(this+72,v44,v43)`→`sub_620B45BC(this+72,a2)`→`sub_620AC4CC` 建索引/顶点；把 `a3` 的 3 分量写入 `this+140`；`sub_620B4CBE`、`sub_620BB975` 作中间处理；按 `this+120` 重排权重后用 `sub_620C2441(this+72, 0x3000000, 0,0,0, v14, 0, this[76])` **提交 16 位网格**（固定标志 `0x3000000`），最后按需重建 `this+212` 的字节数组。 | verified |
| `0x620C3F6B` | 1158 | `sub_620C3F6B` | `0x620C3AE9` 的 32 位对偶：同 `_controlfp` 精度设置、同参数形状，改走 `sub_620B4DB0`/`sub_620B32E6`/`sub_620B47C1`/`sub_620AC555`/`sub_620C2AB7`（32 位提交）/`sub_620C18AA`（12 字节法线池）。 | verified |
| `0x620C43F1` | 268 | `sub_620C43F1` | **网格克隆/派生工厂**（`__stdcall(a1=srcMesh, a2, a3=pVertexData, a4=pWeights, a5=out)`）。校验非空后 `sub_620D7C29`（同模块跨段调用，疑似校验/引用）→取源网格 vtable`+24`/`+32`/`+36`（`GetNumVertices`/`GetOptions`/`GetDevice`）并对取出的 device 调 vtable`+8`（`AddRef`）；若 `options & 0x440` 非零则返回 `0x8876086C`；否则按 `options & 1`（16 位）用 `sub_620BB0E1` 造 0x1C0 字节对象、`sub_620C3AE9` 填充；非 16 位用 `sub_620BB523` + `sub_620C3F6B`。失败走 vtable`+8`（Release）清理。 | verified |
| `0x620C4689` | 687 | `sub_620C4689` | 6 个下游含 new/free 配对 + `sub_620AB7C0` + `sub_620B0EFB` + `sub_620C4938`； | verified |
| `0x620C4938` | 329 | `sub_620C4938` | `(this, UINT flags, int a3, int a4, char* a5, int* a6, UINT a7, _DWORD* a8)`。flags 归一到 `0x1CFFF` 低位（把 `0x1000` 与 `this+8` 位 0 合并、高位存 `flags & 0xFFFE3000`），若剩余 `& 0xE0FFEFFF` 非零返回 `0x8876086C`；然后 `sub_6209E7B0(0x70)` 造 112 字节网格对象、`sub_620B77B4(obj, this[36], a7, v9)` 构造，依次 `sub_620B2671`、`sub_620B45BC(this)`、`obj[12]=this[48]`、`sub_620AC4CC`，再 `sub_620C2441(obj, ...)` **提交 16 位网格**；成功则释放临时索引缓冲并 `*a8 = obj`，失败则 vtable`+8` Release。 | verified |
| `0x620C4A81` | 3159 | `sub_620C4A81` | **10 个下游**含 new/free 配对、`sub_620AB37A`、`sub_620AB7C0`、`sub_620AC430`、 | verified |
| `0x620C56D8` | 110 | `sub_620C56D8` | `__thiscall`，对 8 个 DWORD（32 字节位集）逐位求 `(this[i] & a2[i]) == a2[i]` 全成立。即**8×32=256 位属性掩码的子集判定**（`a2 ⊆ this`）。 | verified |
| `0x620C5746` | 17 | `sub_620C5746` | `memset(this+4, 0, 0x20)` 后返回 `this`。即**清空对象偏移 4 起的 32 字节位集**（与 `0x620C5F67`/`0x620C56D8` 操作的 8×DWORD 结构对应）。 | verified |
| `0x620C5757` | 130 | `sub_620C5757` | `(this, int* a2, _DWORD* a3)`：调 `sub_620AC4CC(this[7], this[7]+64, 16)` 后通过 `this[7]` 的 vtable`+72`（`GetDesc`/`GetPrivateData` 形状）把结果写进 `this+8`；若 `this[8]==0` 则 `sub_620ADD57` 取一份、再 free；接着对 `this[7]+60` 的接口调 vtable`+48`（Release）并把 `this[7]+64` 清零；最后按 `this[8]` 的二进制位数算出 `*a2 = 2^k-1` 形式的全 1 掩码、`*a3 = k`。 | verified |
| `0x620C57D9` | 1934 | `sub_620C57D9` | **12 个下游**（本批最多），含 `sub_620AB1ED`、`sub_620AB37A`、`sub_620AB7C0`、 | verified |
| `0x620C5F67` | 82 | `sub_620C5F67` | `__thiscall`，`this[0..7] = a3[0..7] | a2[0..7]`，逐 DWORD 位或。即 **8×DWORD（256 位）位集求并**。 | verified |
| `0x620C5FB9` | 399 | `sub_620C5FB9` | `(this, UINT a2, int a3)`。若 `(this+44 & 4)==0` 先 `sub_620B0EFB(this)` 做前置检查；然后对 `this+28` 描述的每个「通道」：当 `this+16` 的该通道容量 `<= a2` 时跳过；否则若 `a3` 非空先用 `this+28` 的 vtable`+80` 取重排表（`sub_6209E7B0(4*v5)` 分配）；核心是**按 `this+12` 行宽对 `this+24` 的浮点矩阵做行归一化**——累加前 `a2` 个 `float` 得 `v11`，乘 `1/v11` 归一化，再把 `v11` 之后的尾部元素清 0；若发生重排则把 `this+20`（索引）与 `this+24`（浮点）按映射表整行拷到新位置，最后 free。 | verified |
| `0x620C6148` | 687 | `sub_620C6148` | 虚表槽 off_62110D38[0x68]；调用 5 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620C63F7` | 329 | `sub_620C63F7` | `0x620C4938` 的 32 位索引对偶，逐行同构：同 flags 归一化（`0x1CFFF`/`0x1000`/`0xFFFE3000`/`0xE0FFEFFF` 拒绝 → `0x8876086C`）、同 112 字节对象、`sub_620B81EF` 构造、`sub_620B32E6`+`sub_620B47C1`+`sub_620AC555`，最后 `sub_620C2AB7(obj,...)` 提交。 | verified |
| `0x620C6540` | 3161 | `sub_620C6540` | 大型函数；虚表槽 off_62110D38[0x60]；调用 12 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620C7199` | 130 | `sub_620C7199` | `0x620C5757` 的 32 位对偶，逐行同构（`sub_620AC555` 替代 `sub_620AC4CC`、`sub_620AE038` 替代 `sub_620ADD57`），同样输出「≥v6 的最小 `2^k-1`」掩码与位宽。 | verified |
| `0x620C721B` | 1935 | `sub_620C721B` | 大型函数；虚表槽 off_62110D38[0x64]；调用 14 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620C79AA` | 399 | `sub_620C79AA` | `0x620C5FB9` 的 32 位对偶，逐行同构（前置检查改为 `sub_620B1A61`），同样执行「逐行浮点求和 → 乘倒数归一化 → 尾部补 0 → 按重排表整行搬迁」，重排表仍取 `this+28` 的 vtable`+80`。 | verified |
| `0x620C7B39` | 200 | `sub_620C7B39` | 2D 后端第 13 槽，与槽 14（`0x620C91ED`）成对，疑似位块传送/格式转换主循环。 | verified |
| `0x620C7C01` | 211 | `sub_620C7C01` | `(this, int a2, int a3)`：先 `sub_620C7CD4(&v7, a2, a3)` 在一个栈上局部结构上**建立顶点/三角形的邻接拓扑**；再依次 `sub_620C84B5`（可写性判定）→`sub_620C807C`→`sub_620C8B7F`→`sub_620C7F9A`（拓扑结果落库）；成功后对 `this[54]`/`this[55]` 递减、按 `v8`（=三角形索引，`-1` 表示无）决定是否再递减一次 `this[55]`，并在 `this[58]==-1` 且 `this[55] < 0xFFFF` 时把 `{this[66], this[55]}` 记为新的「首个空闲槽」；返回 `sub_620C8FC5(&v7, a3)`。 | verified |
| `0x620C7CD4` | 710 | `sub_620C7CD4` | 为 `0x620C7C01` 服务的**邻接结构初始化器**（`(this, int a2=outStruct, _DWORD* a3, int a4)`）。先把 `a2+124..144` 六个槽置 `-1`，令 `a2[0..3] = {triIdx, a3[1], (a3[1]+2)%3, (a3[1]+1)%3}`，从 `this[37]`（`WORD` 属性表）、`this[34]`（顶点索引 3 列表）、`this[35]`（邻接 3 列表）逐项取出该三角形的顶点号、属性号、三条邻接三角形号及其「边在邻接三角形中的序号」（`sub_620ACC4F` 求边定位），并按 `(x+1)%3`/`(x+2)%3` 的旋转约定补齐 `a2+20..112` 的交叉引用；若第二个顶点存在邻接则再展开一层（`a2+48..120`）。 | verified |
| `0x620C7F9A` | 226 | `sub_620C7F9A` | `__thiscall(this, int* rec)`。32 位（DWORD）索引版的**朝向/绕序标志回填**：按 `rec[4] == -1` 分两支，把 `this[74] + 20*WORD@(rec+74)` 计数块的 `+4`、`+8` 两列之和写入 `this[67][rec[0]]`，并把常量表 `dword_62110B68[...]` / `dword_62110B74[...]` 写入 `this[68][]`；当相邻角与主角落在同一计数块（`WORD@(rec+74) == WORD@(rec+75)`）时，改用「参考角索引 + 1」。返回值恒 0。 | verified |
| `0x620C807C` | 992 | `sub_620C807C` | `__thiscall(this, int* rec, int a3)`。32 位索引版的**边/对角记录发射**例程：从 `this[66]` 取游标并自减，写入 `rec+152`；在 `this[63]` 的 8 字节/项记录数组里占一格（`v9 = this[63] + 8*cursor`），用 `sub_620ADE85` 算出配对角，随后按 `rec` 与 `this[36]` 的比较结果置标志位 `0x4000 / 0x80 / 0x10 / 0x40 / 0x20 / 0x80 / 0x02 / 0x01`，再由 `sub_620C845C` 把边槽拷进 `this[69]`。 | verified |
| `0x620C845C` | 89 | `sub_620C845C` | `__thiscall(this, int a2, int a3, WORD a4)`。从 `this[72]` 取第 `a4` 个槽的当前值 `v6`（并自减），把 `a2 + a3*this[3]` 处的 `this[3]` 字节用 `qmemcpy` 拷到 `this[69] + v6*this[3]`，并把 `this[70][v6] = a3`。即**把一条边/顶点槽落到后备缓冲并写入来源索引**。 | verified |
| `0x620C84B5` | 1738 | `sub_620C84B5` | `__thiscall(this, int* rec, int a3)`，返回 `char`。32 位索引版的**三角形重叠/自交剔除判定**：先用 `sub_620ADAFF`/`sub_620B49C7` 沿 `this+18` 的邻接迭代器枚举邻面，对每个候选面取出 3 个顶点的坐标（`a3 + this[3]*idx`），用两组叉积（`v84/v85/v86` 与 `v86/v87/v46`）判断两三角形是否共面且法向相反，阈值 `0.000001`；命中即返回 0（拒绝），全部通过返回 1。 | verified |
| `0x620C8B7F` | 823 | `sub_620C8B7F` | `__thiscall(this, int* rec, int a3)`。32 位索引版的**邻接解除级联**：先把 `rec+32` 与 `rec+40` 两个角的配对关系写进 `this[35]` 的 3 列邻接表，再对两个角的 3 条边各调一次 `sub_620C8F8A` 释放引用；随后沿 `this[32]`/`this[49]` 的循环链表重定向归属，按 `rec+92/100/96/108/116` 的优先级挑出可用角，最后经 `sub_620C8F43`→`sub_620C8EDC` 真正摘链，并递减 `this[74] + 20*sel + 8` 计数。 | verified |
| `0x620C8EB6` | 38 | `sub_620C8EB6` | `__thiscall(this, int a2)`。把边/角记录 `a2` 对应的两个并行 DWORD 数组 `this[16]`、`this[17]` 各 3 个槽全部写成 `-1`（循环 3 次、每次 +4 字节，基准 `12*a2`）。即**清空一条记录的 3 组槽位**。 | verified |
| `0x620C8EDC` | 103 | `sub_620C8EDC` | `__thiscall(this, int a2, int a3, WORD a4)`。在 `this[49]` 的**循环单链表**中从 `a2` 出发找到 `a3` 并摘除（`list[v5] = list[v6]; list[v6] = v6` 自环）；随后 `*(BYTE*)(a3 + this[78]) = 1` 标脏，并把 `this[74] + 20*a4 + 16` 与 `this[56]` 各减 1。 | verified |
| `0x620C8F43` | 71 | `sub_620C8F43` | `__thiscall(this, int a2, WORD a3)`。先把 `this[32][a2]` 的自环链表整体重指向（沿 `this[49]` 后继遍历，把整串的目标都设为 `this[32][a2]` 的原值），再调 `sub_620C8EDC(this, v3, a2, a3)` 完成摘链。即**「先并串、后摘除」**。 | verified |
| `0x620C8F8A` | 59 | `sub_620C8F8A` | `__thiscall(this, int a2)`。释放一条记录持有的对象引用：取 `v2 = *(a2+12)`，若非 `-1` 则（1）当 `v2 < this[1]-1` 时调 `sub_620AE3C2` 做尾部搬移压缩，（2）`--this[1]`，（3）调 `sub_620B69FD(this, v2, 1, 1)` 归还句柄，（4）把 `*(a2+12)` 置 `-1`。即**句柄池的释放 + 尾部压缩**。 | verified |
| `0x620C8FC5` | 274 | `sub_620C8FC5` | `__thiscall(this, DWORD* rec, int a3)`。**邻角解析 + 分派**：把 `rec[8]/rec[10]/rec[12]/rec[14]` 四个角经 `this[34]` 的 3 列邻接表换算成对边角，写进 `rec[23..26]`；然后按 `rec[8] → rec[10] → rec[12] → rec[14]` 的优先级挑出第一个可用角，调 `sub_620C90D7(角, 对边角, 0, ...)`。 | verified |
| `0x620C90D7` | 243 | `sub_620C90D7` | `__thiscall(this, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9)`。**递归遍历一个顶点周围的邻面**：用 `sub_620ADAFF` 建迭代器、`sub_620B49C7` 逐个取面号 `v11`，算出旋转量 `v18`（`v17 ? v16 : (v16+1)%3`）与 `v19 = (v12+2)%3`，对两个旋转各调一次 `sub_620B641A(this, 面, 旋转, a9)` 再用 `sub_620C91CA` 处理 `this[47][3*面+旋转]` 槽；`a4 == 0` 时继续递归到 `this[34]` 指出的下一个顶点。 | verified |
| `0x620C91CA` | 35 | `sub_620C91CA` | `__thiscall(this, int a2)`。若 `*(a2+12) == -1` 则调 `sub_620BC65B(this, a2)`（**首次生成/分配**），否则调 `sub_620B69FD(this, v2, 1, 1)`（**归还句柄**）。即「有则还、无则建」的槽位触达原语。 | verified |
| `0x620C91ED` | 200 | `sub_620C91ED` | 槽 14，与槽 13 成对；在 `off_62110FB8` 里由 `0x620C92B5` 承担同一位置。 | verified |
| `0x620C92B5` | 200 | `sub_620C92B5` | **★★ 表面锁定，FPU 控制 + 迭代器循环。** | verified |
| `0x620C937D` | 204 | `sub_620C937D` | `__thiscall(this, int a2, int a3)`。**16 位索引路径的「三角面拆分」流水线入口**，按固定顺序串起本批 6 个函数：`sub_620C9449`（在栈上构建 44+ 字段的角/邻面记录）→ 若 `sub_620C9D28` 通过（非重叠）→ `sub_620C987D`（发射 8 字节邻接记录）→ `sub_620CA4E4`（解除旧邻接）→ `sub_620C9791`（回填朝向标志）→ 递减 `this[54]`、`this[55]`（`v8 != -1` 时再递减一次 `this[55]`），并在 `this[58] == -1 && this[55] < 0xFFFF` 时记录快照 `this[58] = this[66]; this[59] = this[55]` → 最后 `sub_620CA9D0` 分派。任一步返回负值即提前返回。 | verified |
| `0x620C9449` | 840 | `sub_620C9449` | `__thiscall`，**在栈上构建一次「角 + 邻面」工作记录**（记录里用到的字段下标最大到 `a2[43]`，WORD 索引）。开头把 `rec[36..41]` 全置 `-1`，`rec[0..3]` 抄自入参三角形（含 `(rot+2)%3`、`(rot+1)%3` 两个派生旋转），`rec[42]` 取自 `this[37]`，`rec[16]/[17]/[32]/[33]` 取自 `this[34]` 的 3 列邻接表，`rec[4]` 取自 `this[35]`，`rec[8]/[10]/[12]/[14]` 取自邻面表并经 `sub_620ACD5B` 求旋转，`rec[9]/[11]/[13]/[15]` 为对应旋转量，`rec[28..31]/[34]/[35]/[43]` 为对边角缓存。返回 0。 | verified |
| `0x620C9791` | 236 | `sub_620C9791` | `__thiscall(this, WORD* rec)`。16 位索引版的**朝向/绕序标志回填**：按 `rec[4] == 0xFFFF` 分两支，把 `this[74] + 20*rec[42]` 计数块的 `+4`、`+8` 之和写入 `this[67][rec[0]]`，并把 `dword_62110B68[rec[1]]` / `dword_62110B74[rec[5]]` 写入 `this[68][]`（此处是 WORD 宽）。相邻角同块时改用「参考角 + 1」。 | verified |
| `0x620C987D` | 1107 | `sub_620C987D` | `__thiscall(this, WORD* rec, int a3)`。16 位索引版的**邻接记录发射**：从 `this[66]` 取游标并自减，写 `rec+44`；在 `this[63]` 的 8 字节/项数组里占一格，`sub_620AE168` 算出配对角并存进 `WORD@(v9+3)`，再按 `this[36]` 的比较置 `0x4000`；随后按 `rec[28..35]` 的相等关系置 `+6` / `+7` 字节的位 `0x10/0x40/0x20/0x80/0x02/0x01/0x04/0x08/0x10/0x20`；用 `sub_620ADB62`/`sub_620B4A8A` 循环数出到 `rec[14]` 的步数存 `WORD@(v9+2)`；最后对 `rec[36..41]` 六个候选角各调一次 `sub_620C9CD0`，并按 `+7` 的高位把两个角号压进 `this[75]` 栈（`this[77]` 为栈顶）。 | verified |
| `0x620C9CD0` | 88 | `sub_620C9CD0` | `__thiscall(this, int a2, WORD a3, WORD a4)`。从 `this[72]` 取第 `a4` 槽当前值 `v6`（自减），把 `a2 + this[3]*a3` 处的 `this[3]` 字节 `qmemcpy` 到 `this[69] + v6*this[3]`，并写 `this[70][v6] = a3`。 | verified |
| `0x620C9D28` | 1980 | `sub_620C9D28` | `__thiscall(this, int a2, int a3)`，返回 `char`。16 位索引版的**三角形重叠/自交剔除判定**，是本批最长函数（1980 B）。先用 `sub_620AC5FA` 初始化迭代器，再用 `sub_620B454E`（第 1/2 号环向）在 `a2+20`、`a2+16` 两处三角形上标记/清除 `this[53]` 的占用位；随后进入多重守卫：检查 `a2+36` 的角号对、`sub_620ACD5B` 的旋转合法性（`>= 3` 即拒）、`a2+40` 的配对映射；再用 `sub_620ADB62`（环向 0 与 1）枚举两个方向上的邻面，对每个非自身邻面取 3 顶点坐标（`a3 + this[3]*idx`）做两组叉积，判共面 + 法向反号（阈值 `0.000001`），命中返回 0；否则用 `this[49]` 的自环判据与两次邻面枚举确认最终返回 1。 | verified |
| `0x620CA4E4` | 956 | `sub_620CA4E4` | `__thiscall(this, WORD* rec, int a3)`。16 位索引版的**邻接解除级联**：写回 `rec[8]↔rec[10]`、`rec[12]↔rec[14]` 的配对到 `this[35]`，对两个角的 3 条边各调 `sub_620CA995` 释放；按 `rec[28]/[30]/[29]/[32]/[34]` 优先级挑角存 `v41`，沿 `this[32]`/`this[49]` 重定向两条自环链；按 `rec[29]==rec[33]`、`rec[31]/[35]/[36]` 条件调 `sub_620ADB62` 重写 `this[34]` 的邻接槽；交换 `this[49]` 链首尾；最后 4 次 `sub_620CA8C9` + 2 次 `sub_620CA941` + 2 次 `sub_620CA8A0` 收尾，并递减 `this[74]+20*rec[42]+8` 与 `this[74]+20*rec[43]+8`。 | verified |
| `0x620CA8A0` | 41 | `sub_620CA8A0` | `__thiscall(this, WORD a2)`。把记录 `a2` 对应的两个并行 WORD 数组 `this[16]`、`this[17]` 各 3 个槽写成 `-1`（循环 3 次、每次 +2 字节，基准 `6*a2`）。即**清空一条记录的 3 组槽位**。 | verified |
| `0x620CA8C9` | 120 | `sub_620CA8C9` | `__thiscall(this, WORD a2, WORD a3, WORD a4)`。在 `this[49]` 的循环单链表中从 `a2` 找到 `a3` 并摘除（`list[v5] = list[v6]; list[v6] = v6` 自环）；随后 `*(BYTE*)(a3 + this[78]) = 1` 标脏，`this[74] + 20*a4 + 16` 与 `this[56]` 各减 1。 | verified |
| `0x620CA941` | 84 | `sub_620CA941` | `__thiscall(this, WORD a2, WORD a3)`。先若 `this[32][a2]` 自环则沿 `this[49]` 后继整串重指向，再调 `sub_620CA8C9(this, v4, a2, a3)` 摘链。 | verified |
| `0x620CA995` | 59 | `sub_620CA995` | `__thiscall(this, int a2)`。释放记录持有的对象：`v2 = *(a2+8)`，若 `!= -1` 则当 `v2 < this[1]-1` 时调 `sub_620AE4F5` 做尾部压缩，`--this[1]`，调 `sub_620B70B4(this, v2, 1, 1)` 归还句柄，并把 `*(a2+8)` 置 `-1`。 | verified |
| `0x620CA9D0` | 330 | `sub_620CA9D0` | `__thiscall(this, WORD* rec, int a3)`。**邻角解析 + 分派**：把 `rec[8]/[10]/[12]/[14]` 经 `this[34]` 的 3 列邻接表（`rot` 用 `(rot+1)%3`）换成对边角写入 `rec[28..31]`；再按 `rec[8] → rec[10] → rec[12] → rec[14]` 优先级挑第一个可用角，调 `sub_620CAB1A(角, 对边角, 0, ...)`。 | verified |
| `0x620CAB1A` | 257 | `sub_620CAB1A` | `__thiscall(this, WORD a2, WORD a3, int a4, ...)`。**递归遍历一个顶点周围的邻面**：`sub_620ADB62` 建迭代器 → `sub_620B4A8A` 取面号 `v11` → 算旋转 `v21`（`v20 ? v19 : (v19+1)%3`）与 `v15 = (v14+2)%3`；对两个旋转各调一次 `sub_620B6AA7(this, 面, 旋转, a9)`，再用 `sub_620CAC1B` 处理 `this[47][3*面+旋转]` 槽；`a4 == 0` 时递归到 `this[34]` 指出的下一个顶点。 | verified |
| `0x620CAC1B` | 35 | `sub_620CAC1B` | `__thiscall(this, int a2)`。若 `*(a2+8) == -1` 则调 `sub_620BC711(this, a2)`（**首次生成**），否则 `sub_620B70B4(this, v2, 1, 1)`（**归还句柄**）。 | verified |
| `0x620CAC3E` | 200 | `sub_620CAC3E` | 与 `0x620C92B5` **逐字节同构**（同 `_controlfp` 对、同 `sub_620AC555`/`sub_620AC52C`/`sub_620C937D`/`sub_620BC61B` 四调用、同 `+220`/`+248` 字段）—— 同模板第二实例。 | verified |
| `0x620CAD06` | 36 | `sub_620CAD06` | `__cdecl(int a1)`。在全局格式表里线性查找：从 `dword_62111060` 起、以 **9 个 DWORD（36 字节）**为步长迭代到 `off_6211E9B8`，返回首个 `*entry == a1` 的表项地址；未命中返回默认表项 `dword_62111038`。即**按 D3DFORMAT 值查表项**。 | verified |
| `0x620CAD2A` | 117 | `sub_620CAD2A` | `__fastcall(int a1, int a2)`。**两个格式表项的兼容性/代价打分**：先查 5×5 能力矩阵 `dword_62111670[5*a1[1] + a2[1]]`，为 0 直接返回 `-1`；随后遍历两表项的 `+12..+28` 共 5 个 DWORD 字段逐列比较，按三档（差值为 0 / 一方为 0 / 双方非 0）累加出加权分（`*0x10000`、`*0x100`、「差值」或「+256」），并统计非零字段数 `v8`；若 `v8 == 高字节(result)` 也返回 `-1`。 | verified |
| `0x620CAD9F` | 110 | `sub_620CAD9F` | `__cdecl(int* a1, int a2, int a3)`。**从候选格式列表里挑最优**：遍历以 0 结尾的 `a1[]`，用 `sub_620CAD06` 把每个格式值换成表项；跳过「表项为空」与「`entry[1] == 1 && !a2`」的项；对 `*a3 == entry[0]` 直接命中返回；否则用 `sub_620CAD2A(a3, entry)` 打分，取分最小者（同分再比 `entry[2]` 更小），返回最优格式值。 | verified |
| `0x620CAE0D` | 226 | `sub_620CAE0D` | `__cdecl(int a1, int a2, int a3, DWORD* a4)`。**带设备能力查询的最优格式选择**：先 `sub_620D30AF(1)` 拿 D3D8 入口（该函数内部 `LoadLibraryA("d3d8.dll")`+`GetProcAddress`），若 `a1`（设备）非空则经 vtable `+24 / +28 / +32` 取三项设备属性，再遍历整张格式表并对每项调 vtable `+40`（**CheckDeviceFormat 语义**）做 `>= 0` 过滤；命中 `*a4 == entry[0]` 直接返回，否则用 `sub_620CAD2A` 打分取最优；收尾 `vtable+8`（Release）+ `sub_620D30AF(0)`。 | verified |
| `0x620CAEEF` | 49 | `sub_620CAEEF` | `__cdecl(int a1)`。**FourCC → D3DFORMAT 重映射**：`switch` 四个 32 位常量，`0x36314C20`(" L16")→50、`0x36314C41`("AL16")→51、`0x36315220`(" R16")→20、`0x36315241`("AR16")→21；其余原样返回 `a1`。 | verified |
| `0x620CAF20` | 56 | `sub_620CAF20` | `__stdcall(int a1, int a2, int a3)`。**带局部 RAII 守卫的转调**：`sub_620D7C62`（84 字节局部块的构造）→ `sub_620DA074(a1, a2, a3, 0)` → `sub_620D7C7B`（析构）；内层返回负值则原样带回，否则返回 0。 | verified |
| `0x620CAF58` | 3 | `sub_620CAF58` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620CAF5B` | 3 | `sub_620CAF5B` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620CAF5E` | 223 | `sub_620CAF5E` | `__stdcall`，10 个实参。**纹理/资源创建的 A 路径**：`sub_620DA249`/`sub_620DDBDB` 做两组 RAII 守卫；要求 `a1 && a4 && a8`（持设备、格式、标志），否则返回 `0x8876086C` = `-2005530516` = **D3DERR_INVALIDCALL**；`a9 == -1` 时缺省 `524292`（`0x00080004`）；先 `sub_620DDC75(...)` 建对象，再填 4×DWORD 描述块（`v14 = {a4, a5, a6, 0}`）与 6×DWORD 采样块（`v15 = {a8[0..3], 0, 1}`），最后 `sub_620DDAC1(对象, 描述块, a9)` 提交。 | verified |
| `0x620CB03D` | 176 | `sub_620CB03D` | `__cdecl(LPCWCH lpWideCharStr, int a2, int a3, int a4, int a5, LPSTR lpMultiByteStr)`。**A 路径的资源转存**：`sub_620D7C62` 守卫 → `sub_620DDBDB` 守卫 → 要求 `lpWideCharStr && a3`（否则 D3DERR_INVALIDCALL）→ `sub_620DDC75(局部, a3, a4, a5, 0, 1)` 建对象 → `sub_620D7CF0` → **`sub_620D9D7B(lpWideCharStr, a2, lpMultiByteStr)`**，收尾按逆序析构。 | verified |
| `0x620CB12D` | 211 | `sub_620CB12D` | `__stdcall`，11 个实参。**纹理/资源创建的 B 路径**：守卫 `sub_620DA249` + `sub_620DDC54`；要求 `a1 && a4 && a9`，否则 `0x8876086C`；`a10 == -1` 时缺省 `524292`；`sub_620DE08D(...)` 建对象后填描述块 `v15 = {a4, a5, a6, a7}`，并把 24 字节的 `a9` 结构**连拷两份**（`v16`、`v17`），附 `a11`、`a8` 两个尾参，最后 `sub_620DDAC1(对象, v15, a10)` 提交。 | verified |
| `0x620CB200` | 176 | `sub_620CB200` | `__cdecl(LPCWCH, int, int, int, int, LPSTR)`。**B 路径的资源转存**，与 `0x620CB03D` 逐句同构，仅三处 Helper 换成 `sub_620DE08D` / `sub_620DE088` / `sub_620DDC54`。 | verified |
| `0x620CB2F0` | 810 | `sub_620CB2F0` | `__usercall`（第 1 参走 `edx`），9 个实参。**D3D8 纹理创建参数归一化 / 规格计算**，本批最长业务函数（810 B）。流程：(1) 校验 `a2`（设备）非空、`a1`（标志）只允许 `& 0x20B` 位、`a8 < 4`（资源类型枚举），否则 `0x8876086C`；(2) 由 `a7` 传入/带出格式，`a8 == 3` 时用缺省 21，否则 `sub_620CAD06` + `sub_620CAE0D` 选最优格式，结果 0 则返回 `0x8876086A` = **D3DERR_NOTAVAILABLE**；(3) 宽高缺省 256、`a9 == 5` 强制正方形；(4) 经 vtable `+28`（**GetDeviceCaps**）取 `v31` 能力块，按 `a9` 的 3/4/5 三路分别用 `0x4000 / 0x8000 / 0x10000` 位与 `v33/v34/v35` 上限做 clamp；(5) DXT1/2/3/4/5（`0x31545844/0x32545844/0x33545844/0x34545844/0x35545844`）时宽高按 `(x+3) & ~3` 对齐；(6) 用「右移到 0 计位数」算 log2 上限，推导 MIP 级数 `v23`；(7) 经 `a3/a4/a5/a6/a7` 五个指针回写。 | verified |
| `0x620CB61A` | 40 | `sub_620CB61A` | `__stdcall`，7 个实参。**薄包装**：直接转调 `sub_620CB2F0(a5, a1, a2, a3, 0, a4, a6, a7, 3)`，即固定 `a9 = 3`、`a5`（第 5 个地址参数）走 `edx`。 | verified |
| `0x620CB642` | 40 | `sub_620CB642` | `__stdcall`，6 个实参。**薄包装**：转调 `sub_620CB2F0(a4, a1, a2, a2, 0, a3, a5, a6, 5)`，固定 `a9 = 5`，且第 3、4 个尺寸指针**都传 `a2`**（宽高共用同一个变量）。 | verified |
| `0x620CB66A` | 41 | `sub_620CB66A` | `__stdcall`，8 个实参。**薄包装**：转调 `sub_620CB2F0(a6, a1, a2, a3, a4, a5, a7, a8, 4)`，固定 `a9 = 4`，宽高两个指针分别传 `a2`、`a3`。 | verified |
| `0x620CB7C5` | 75 | `sub_620CB7C5` | D3DX8 编译期数组析构器（标量删除）：`eh vector destructor iterator` stride=0x10，元素析构 `sub_620DDC70`；`a2&1` 时 Free 由 `this-4` 起（含 count 头）。与 620CCE69 里 `sub_6209E7B0(16*v9+4)` 分配 stage 数组、末尾调本函数释放完全对应。建议命名 `D3DXStageVec_dtor`。 [PSEUDO-ONLY] | verified |
| `0x620CB810` | 75 | `sub_620CB810` | D3DX8 编译期数组析构器（标量删除）：stride=4，元素析构 `sub_620DE088`，`a2&1` 时 Free 由 `this-4` 起。与 620CCE69 中 `sub_6209E7B0(4*v9+4)` 分配 surface 指针数组对应。建议命名 `D3DXSurfaceVec_dtor`。 [PSEUDO-ONLY] | verified |
| `0x620CB85B` | 1739 | `sub_620CB85B` | 大函数（1739 B，无内部调用者）。逐级读纹理像素后做**方向采样**：对同一 mip 依次以 surface 0..5 取数据，用 `1.0-(2i+0.5)/N`、`(2j+0.5)/N-1.0` 一类公式在 [-1,1] 生成 6 个立方体面方向，逐像素回调 `a3(dst16B, &dir, &scale, a4)` 填充顶点，再交由 `sub_620E3505` 得到的对象绘制。高度像 ** cube-map 面方向/射线预计算 + D3DXFillCubeTexture**。具体业务用途（环境贴图/法线立方图/其它）**未确认，不臆断**。 [PSEUDO-ONLY] | verified |
| `0x620CBF26` | 598 | `sub_620CBF26` | **`D3DXFillTexture` 等价物（2D）**：`GetLevelCount` 遍历每级，`GetSurfaceLevel` 取级 → `sub_620DE08D` 建描述（首级 flags=0x20000）→ `sub_620E3505` 取对象；三层嵌套循环按 `((i+0.5)/W,(j+0.5)/H,(k+0.5)/D)` 归一化后调 `a2` 回调写 16 B/texel，最后 `LockRect`(vtable+8) 上传。Stride 16 B 即 FVF 顶点格式填充。 [PSEUDO-ONLY] | verified |
| `0x620CC17C` | 73 | `sub_620CC17C` | 纹理通道取值器（`__usercall`，通道号走 ecx）。**已读汇编**：1→`[eax]`，2→`[eax+8]`，4→`[eax+4]`，8→`[eax+0xC]`，16→灰度 `0.2125*R + 0.7154*G + 0.0721*B`（NTSC 亮度系数，常量在 .rdata，已逐个核对），其它→`0.0`。建议命名 `D3DXTextureChannelGet`。 [ASM-VERIFIED] | verified |
| `0x620CC1C5` | 2046 | `sub_620CC1C5` | 最大函数（2046 B，无内部调用者）。双纹理（a2 源 / a3 目标）立方环境图滤波：校验 `GetType`+`GetLevelCount`+`sub_620CAD06` 尺寸/格式一致性，为每级分配 4×16 B/px + 3 个 4 B/px 行缓冲；逐面读 4 条相邻边（`(i+1)%size` 回绕），用 `sub_620CC17C` 取通道，按 `a5` 位掩码（0x10000/0x20000/0x80000/0x100000）控制边缘与回绕，用 `0.125` 做 8 邻域盒式滤波并做类 Sobel 求导得 3 分量，归一化到 [0,1] 存 4 float/texel，末尾 `sub_620CEAFD` 做向量归一。语义接近 **D3DXFilterCubeTexture / 法线图滤波**，但确切对应哪个 D3DX API **未定，不臆断**。 [PSEUDO-ONLY] | verified |
| `0x620CCAC9` | 184 | `sub_620CCAC9` | 带矩形校验的单级 surface 拷贝：`sub_620D7C62` 建临时描述，`sub_620DA074` 解析源 surface；给了矩形就校验上下界（越界返回 `0x8876086C` = `D3DERR_INVALIDCALL`），否则取整幅矩形，再调 `sub_620CAF5E`（`D3DXLoadSurfaceFromSurface` 内核）。即 `D3DXLoadSurfaceFromSurface` 的薄封装。 [PSEUDO-ONLY] | verified |
| `0x620CCB81` | 422 | `sub_620CCB81` | **快速路径**版 surface 拷贝：若两 surface 的 1024 B 描述块 `memcmp` 相同、且 `(u16)a7 != 5 && !a8`、且源矩形与目标矩形**尺寸相等**，则 `GetDevice`+`AddRef` 后走 `StretchRect`(vtable+112) 直接返回；否则回落 `sub_620DDC75`(建 surface) + `sub_620CAF5E` 通用路径。即 `D3DXLoadSurfaceFromSurface` 的同尺寸快路径。 [PSEUDO-ONLY] | verified |
| `0x620CCD27` | 188 | `sub_620CCD27` | 带矩形校验的**卷/立方** surface 拷贝：`sub_620DA074` 解析源；给了矩形就同时校验 x/y/z 三个方向上下界（`v16[2]>w`、`v16[5]>depth` 等），越界 `0x8876086C`；否则整幅。再调 `sub_620CB12D`（卷纹理版加载内核）。 [PSEUDO-ONLY] | verified |
| `0x620CCDE3` | 134 | `sub_620CCDE3` | 卷 surface 拷贝薄封装：`sub_620DDC54` 建临时对象，`sub_620DE08D` 构建 surface 级描述（`a1==a4` 自拷贝时 flags=0x10001），再调 `sub_620CB12D`。即 `D3DXLoadVolumeSurfaceFromSurface` 一侧的入口。 [PSEUDO-ONLY] | verified |
| `0x620CCE69` | 960 | `sub_620CCE69` | **`D3DXFilterTexture` 等价物**（960 B）：`GetType` 判定 3/4/5（2D/Cube/Volume），其它一律 `0x8876086C`；`a2==4` 时按 `GetLevelCount` 与 `(type==5?6:1)` 展开面数。按类型用 `sub_620DDBDB`(stage) 或 `sub_620DDC54` 以 `eh vector constructor iterator` 批量构造描述对象；逐级 `GetSurfaceLevel` 取每级每面 → `sub_620DDC75`/`sub_620DE08D` 建加载对象 → `sub_620D7CF0` → 末尾 `sub_620D9D7B` 执行实际滤波（`a3`=filter 类型，`a4`=目标）。三条清理路径分别调 `sub_620CB7C5`/`sub_620CB810` 析构数组。 [PSEUDO-ONLY] | verified |
| `0x620CD263` | 740 | `sub_620CD263` | **`D3DXCreateTexture` + 逐级 mipmap 填充**（740 B）：`GetType` 校验；`a4==-1` 时用 `GetTextureDesc`/`GetVolumeTextureDesc` 的宽高是否 `(n-1)&n == 0`（2 的幂）来自动定级，默认标志 524292 = `0x80004`；逐级每面 `GetSurfaceLevel` 取相邻两级 surface，`i+1 < count` 时调 `sub_620CCB81`(2D) 或 `sub_620CCDE3`(卷) 做逐级下采样拷贝以生成 mip 链。 [PSEUDO-ONLY] | verified |
| `0x620CD547` | 531 | `sub_620CD547` | **`D3DXFillVolumeTexture` 等价物**（531 B）：`GetLevelCount` 遍历，`GetVolumeTextureDesc` 取宽高深，按 FVF stride 16 B 用 `sub_620AC430` 批量构造顶点缓冲；逐级逐 depth 层 `LockBox`(vtable+60) 取写指针，每层 `sub_620DDC75` 建对象 → `sub_620E3505`；三层循环用 `((i+0.5)/W,(j+0.5)/H,(k+0.5)/D)` 归一化调 `a2` 回调填充，末尾 `LockBox` 上传。 [PSEUDO-ONLY] | verified |
| `0x620CD9F6` | 1651 | `sub_620CD9F6` | **`D3DXCreateTextureFromFileEx` 内核**（1651 B，被 620CE069/0A9/0E9 三个 type=3/5/4 包装调用）。校验参数 → `sub_620DA074` 解析源 → 沿 `D3DXTextureInfo` 的 mip 链与面链统计级数/面数（type 5 必须 6 面否则 `0x80004005`）→ 未指定格式时 `sub_620CAD06`/`sub_620CAE0D`/`sub_620CAEEF` 自选（`a10!=3 && a9==20` 提升到 22）→ `sub_620CB2F0` 创建纹理 → 按 type 走 vtable+80/84/88 三套 `LockRect`/`LockBox` → 逐级逐面 `sub_620CAF5E`(2D/立方) 或 `sub_620CB12D`(卷) 上传像素 → 需要时 `sub_620CD263` 补 mip 链 → vtable+116 收尾。结果 surface 写入 `*a17`。 [PSEUDO-ONLY] | verified |
| `0x620CE069` | 64 | `sub_620CE069` | `sub_620CD9F6` 的 **type=3（2D 纹理）** 入口包装：16 个实参转发，第 6 实参固定 1、末位 type 固定 3。被 620CE12A/18D/1F0/258 四处加载器调用。 [PSEUDO-ONLY] | verified |
| `0x620CE0A9` | 64 | `sub_620CE0A9` | `sub_620CD9F6` 的 **type=5（卷纹理）** 入口包装：转发全部实参，type 固定 5。被 620CE2F0/350/3B0/415 四处调用。 [PSEUDO-ONLY] | verified |
| `0x620CE0E9` | 65 | `sub_620CE0E9` | `sub_620CD9F6` 的 **type=4（立方纹理）** 入口包装：转发全部实参，type 固定 4。被 620CE4AA/510/576/5E1 四处调用。 [PSEUDO-ONLY] | verified |
| `0x620CE12A` | 99 | `sub_620CE12A` | 从 **Unicode 路径字符串** 加载 2D 纹理：`sub_620E3CBF` 建 helper → `sub_620E3CD1(lpWideCharStr, 0)` 解出文件内容/尺寸 → 转发 620CE069。第二实参 0 与 620CE18D 的 1 构成**同族变体**（疑为 W/Ex 两条通道，**未核**）。 [PSEUDO-ONLY] | verified |
| `0x620CE18D` | 99 | `sub_620CE18D` | 从 Unicode 路径字符串加载 2D 纹理，与 620CE12A 结构完全同构，**仅** `sub_620E3CD1` 第二实参不同（本处 1）。同族变体，语义差别**未核，不臆断**。 [PSEUDO-ONLY] | verified |
| `0x620CE1F0` | 104 | `sub_620CE1F0` | 从 **资源（hModule + lpName）** 加载 2D 纹理：`unknown_libname_26` 建 helper → `sub_620E3F31(hModule, lpName, 1, 0)` 定位资源 → 转发 620CE069。疑为 `D3DXCreateTextureFromResourceEx`。 [PSEUDO-ONLY] | verified |
| `0x620CE258` | 104 | `sub_620CE258` | 从资源加载 2D 纹理，与 620CE1F0 结构同构，**仅** `sub_620E3F31` 第四实参不同（本处 1）。同族变体，差别**未核**。 [PSEUDO-ONLY] | verified |
| `0x620CE2F0` | 96 | `sub_620CE2F0` | 从 **Unicode 路径字符串** 加载 **卷纹理**：`sub_620E3CD1(...,0)` → 转发 620CE0A9（type=5）。 [PSEUDO-ONLY] | verified |
| `0x620CE350` | 96 | `sub_620CE350` | 从 Unicode 路径字符串加载卷纹理，与 620CE2F0 同构，**仅** `sub_620E3CD1` 第二实参不同（本处 1）。同族变体。 [PSEUDO-ONLY] | verified |
| `0x620CE3B0` | 101 | `sub_620CE3B0` | 从 **资源** 加载卷纹理：`sub_620E3F31(hModule, lpName, 1, 0)` → 转发 620CE0A9（type=5）。 [PSEUDO-ONLY] | verified |
| `0x620CE415` | 101 | `sub_620CE415` | 从资源加载卷纹理，与 620CE3B0 同构，**仅** `sub_620E3F31` 第四实参不同（本处 1）。同族变体。 [PSEUDO-ONLY] | verified |
| `0x620CE4AA` | 102 | `sub_620CE4AA` | 从 **Unicode 路径字符串** 加载 **立方纹理**：`sub_620E3CD1(...,0)` → 转发 620CE0E9（type=4）。 [PSEUDO-ONLY] | verified |
| `0x620CE510` | 102 | `sub_620CE510` | 从 Unicode 路径字符串加载立方纹理，与 620CE4AA 同构，**仅** `sub_620E3CD1` 第二实参不同（本处 1）。同族变体。 [PSEUDO-ONLY] | verified |
| `0x620CE576` | 107 | `sub_620CE576` | 从 **资源** 加载立方纹理：`sub_620E3F31(hModule, lpName, 1, 0)` → 转发 620CE0E9（type=4）。 [PSEUDO-ONLY] | verified |
| `0x620CE5E1` | 107 | `sub_620CE5E1` | 从资源加载立方纹理，与 620CE576 同构，**仅** `sub_620E3F31` 第四实参不同（本处 1）。同族变体。 [PSEUDO-ONLY] | verified |
| `0x620CE84F` | 45 | `sub_620CE84F` | 浮点近似相等判定。**已读汇编**：`fld a1; fsub a2` 后分别与 `flt_62110D34 = -1.1920929e-7`、`flt_62110D30 = +1.1920929e-7` 比较（即 ±FLT_EPSILON），落在区间内返回 1。等价 `fabs(a-b) <= FLT_EPSILON`。被 11 处调用，call site 全部落在 0x620D1xxx 的 D3DX 内层例程（实测 11 条 `call sub_620CE84F`）。 [ASM-VERIFIED] | verified |
| `0x620CE88F` | 13 | `sub_620CE88F` | **D3DX CPU 特性分派安装器**（非业务逻辑）。**已读汇编**：`push 1; call sub_620E426A` 后 `jmp off_6211EA78`（间接跳转）。`sub_620E426A` 会把 57 槽（0x39 dword）实现表 `off_6211EAA8` → `off_6211E9C0`，依据 `DisableD3DXPSGP` 环境变量与 `IsProcessorFeaturePresent(7/10/6)` 选择 SSE/PIII/MMX 变体。本函数 = 「强制初始化后调用对应槽」。 [ASM-VERIFIED] | verified |
| `0x620CE89C` | 6 | `sub_620CE89C` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CE8A2` | 42 | `sub_620CE8A2` | **D3DX CPU 特性分派安装器**（同族，**带实参转发**）。**已读汇编**：`push 1; call sub_620E426A` → `retn 0x18` 共 6 实参；把 arg_14（float）经 `fld/fstp` 压栈，再依次 `push` 5 个 int，`call off_6211EA04`。注意这里用的是 `call` + 手工压栈（**不是 `jmp`**），因为要把 x87 寄存器里的 float 落成内存实参。 [ASM-VERIFIED] | verified |
| `0x620CE8CC` | 6 | `sub_620CE8CC` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CE8D2` | 142 | `sub_620CE8D2` | **Hermite 型样条求值（2 分量）**：`retn 0x18`（6 实参 = dst + 4 控制点 + t）。**已读汇编**：权重 `w0=t³·2-3t²+1`、`w1=t³-2t²+t`、`w2=3t²-2t³`、`w3=t³-t²`（常量 `3.0`/`1.0` 已核 `.rdata`），对 4 个控制点的 x 与 y 各算一次。即标准 Catmull-Rom/Hermite 基。数据槽 `.data:6211EAEC`。 [ASM-VERIFIED] | verified |
| `0x620CE960` | 42 | `sub_620CE960` | **D3DX CPU 特性分派安装器**（同族，**带实参转发**）。**已读汇编**：`push 1; call sub_620E426A` → `retn 0x18`；仅 arg_14 是 float（`fld/fstp` 落栈），其余 5 个为 int，`call off_6211EA7C`。与 620CE8A2 同形态、仅分派槽不同。 [ASM-VERIFIED] | verified |
| `0x620CE98A` | 6 | `sub_620CE98A` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CE990` | 175 | `sub_620CE990` | **三次样条求值（2 分量）**，与 620CE8D2 并列的第二组权重。**已读汇编**：`w0=2t²-t³-t`、`w1=3t³-5t²+2`、`w2=4t²-3t³+t`、`w3=t³-t²`，整体再乘 `0.5`（`2.0/3.0/4.0/5.0/0.5` 五个常量**全部**核过 `.rdata`）。结果 = `0.5·Σ(wᵢ·Pᵢ)`，x/y 各一。确切对应哪个 D3DX API **未核，不臆断**（形似均匀 B 样条变体）。数据槽 `.data:6211EB64`。 [ASM-VERIFIED] | verified |
| `0x620CEA3F` | 47 | `sub_620CEA3F` | **D3DX CPU 特性分派安装器**（同族，**带实参转发**）。**已读汇编**：`push 1; call sub_620E426A` → `retn 0x18`；arg_10 与 arg_14 **两个都是 float**（两次 `fld/fstp` 落栈），其余 4 个为 int，`call off_6211EA80`。是三个带参桩里唯一的「4 int + 2 float」形态。 [ASM-VERIFIED] | verified |
| `0x620CEA6E` | 6 | `sub_620CEA6E` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEA74` | 67 | `sub_620CEA74` | **三角形面积坐标插值（2 分量）**：**已读汇编**，`retn 0x18`。`out.x = P1.x + s·(P2.x-P1.x) + t·(P3.x-P1.x)`，y 同理。注意**只用 3 个基点**，故是重心/面积坐标而非四角双线性。数据槽 `.data:6211EB68`，与 620CE8D2/620CE990 同族，共同构成 D3DX 的 6 实参求值器表。 [ASM-VERIFIED] | verified |
| `0x620CEAB7` | 13 | `sub_620CEAB7` | **D3DX CPU 特性分派安装器**（同族）。`push 1; call sub_620E426A` 后 `jmp off_6211E9C0`（0 号槽）。**已核数据定义**：`off_6211E9C0 dd offset sub_620CEAB7` —— 分派表首槽在初始化前**回指自身**，初始化时被 `sub_620D1DB3` 覆盖，是 D3DX8 静态链接库的典型自引用桩。 [ASM-VERIFIED] | verified |
| `0x620CEAC4` | 6 | `sub_620CEAC4` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEACA` | 13 | `sub_620CEACA` | **D3DX CPU 特性分派安装器**（同族）。`push 1; call sub_620E426A` 后 `jmp off_6211E9E4`。 [ASM-VERIFIED] | verified |
| `0x620CEAD7` | 6 | `sub_620CEAD7` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEADD` | 13 | `sub_620CEADD` | **D3DX CPU 特性分派安装器**（同族）。`push 1; call sub_620E426A` 后 `jmp off_6211E9D4`。 [ASM-VERIFIED] | verified |
| `0x620CEAEA` | 6 | `sub_620CEAEA` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEAF0` | 13 | `sub_620CEAF0` | PSGP 惰性分派跳板；首调 `sub_620E426A` 初始化后尾跳槽 `0x6211E9DC`（下标 7）→ 真实现 `0x620D1EDA`（3D 向量归一化，`sqrt` + `1/len` 分支、含原地保护）。 | verified |
| `0x620CEAFD` | 6 | `sub_620CEAFD` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEB0D` | 42 | `sub_620CEB0D` | PSGP 跳板 → 槽 `0x6211EA84`（下标 49）→ `0x620CEB48`。签名 `(out, v1, t1, v2, t2, s)`，语义为 **3D 三次 Hermite 插值 `D3DXVec3Hermite`**。 | verified |
| `0x620CEB37` | 6 | `sub_620CEB37` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEB48` | 174 | `sub_620CEB48` | **3D 三次 Hermite 插值**。基函数 `h00=2t³-3t²+1`、`h10=t³-2t²+t`、`h01=3t²-2t³`、`h11=t³-t²`，输出 `h00*v1 + h10*t1 + h01*v2 + h11*t2`（X/Y/Z 三分量）。对应 `D3DXVec3Hermite`。 | verified |
| `0x620CEBFD` | 42 | `sub_620CEBFD` | PSGP 跳板 → 槽 `0x6211EA88`（下标 50）→ `0x620CEC2D`。语义 **3D Catmull-Rom 插值 `D3DXVec3CatmullRom`**。 | verified |
| `0x620CEC27` | 6 | `sub_620CEC27` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEC2D` | 209 | `sub_620CEC2D` | **3D Catmull-Rom 插值**。基函数 `0.5*(-t³+2t²-t, 3t³-5t²+2, -3t³+4t²+t, t³-t²)`（代码里是未乘 0.5 的 `2t²-t³-t` 等在末尾统一 `*0.5`），四控制点 `p0..p3`。对应 `D3DXVec3CatmullRom`。 | verified |
| `0x620CED05` | 47 | `sub_620CED05` | PSGP 跳板 → 槽 `0x6211EA8C`（下标 51）→ `0x620CED3A`。语义 **3D 重心坐标插值 `D3DXVec3BaryCentric`**（跳板多压一个实参，IDA 对尾跳的参数推断不可靠，以真实现签名为准）。 | verified |
| `0x620CED34` | 6 | `sub_620CED34` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CED3A` | 93 | `sub_620CED3A` | **3D 重心坐标插值**：`out = p0 + (p1-p0)*f + (p2-p0)*g`，X/Y/Z 三分量。对应 `D3DXVec3BaryCentric`。 | verified |
| `0x620CED97` | 3 | `sub_620CED97` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620CED9A` | 3 | `sub_620CED9A` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620CED9D` | 13 | `sub_620CED9D` | PSGP 跳板 → 槽 `0x6211E9C4`（下标 1）→ `0x620CEDB0`（3D 点 × 4×4 矩阵，含平移分量，即 `D3DXVec3TransformCoord`）。 | verified |
| `0x620CEDAA` | 6 | `sub_620CEDAA` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEDB0` | 139 | `sub_620CEDB0` | **3D 坐标点变换**：`(x,y,z,1) × 4×4`，取前三列点积并加第 4 行平移项 `m[12..14]`。对应 `D3DXVec3TransformCoord`。 | verified |
| `0x620CEE3B` | 13 | `sub_620CEE3B` | PSGP 跳板 → 槽 `0x6211E9E8`（下标 10）→ `0x620D1F7A`（3D 点 × 4×4 矩阵的另一实现变体）。 | verified |
| `0x620CEE48` | 6 | `sub_620CEE48` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEE4E` | 3 | `sub_620CEE4E` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620CEE51` | 3 | `sub_620CEE51` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620CEE54` | 13 | `sub_620CEE54` | PSGP 跳板 → 槽 `0x6211E9D8`（下标 6）→ `0x620CEE79`（3D 方向向量 × 4×4 矩阵，`D3DXVec3TransformNormal`）。 | verified |
| `0x620CEE61` | 18 | `unknown_libname_24` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620CEE73` | 6 | `sub_620CEE73` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEE79` | 102 | `sub_620CEE79` | **3D 方向向量变换**：`(x,y,z,0) × 4×4`，**不含**平移项，只取旋转 3×3 部分。对应 `D3DXVec3TransformNormal`。 | verified |
| `0x620CEEDF` | 17 | `sub_620CEEDF` | PSGP 跳板 → 槽 `0x6211E9F8`（下标 14）→ `0x620D2039` = **`D3DXVec3Project`（3D 世界坐标 → 屏幕坐标）**。 | verified |
| `0x620CEF07` | 6 | `sub_620CEF07` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEF2A` | 17 | `sub_620CEF2A` | PSGP 跳板 → 槽 `0x6211E9FC`（下标 15）→ `0x620D21C6` = **`D3DXVec3Unproject`（屏幕坐标 → 3D 世界坐标）**。 | verified |
| `0x620CEF3B` | 6 | `sub_620CEF3B` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEF41` | 13 | `sub_620CEF41` | PSGP 跳板 → 槽 `0x6211EA00`（下标 16）→ `0x620CEF54`（4D 叉积）。 | verified |
| `0x620CEF4E` | 6 | `sub_620CEF4E` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CEF54` | 240 | `sub_620CEF54` | **4 维叉积**：由三个 4D 向量 `v1,v2,v3` 的 2×2 子式展开出 4 个分量（形如 `x = v1.y*(v2z*v3w − v3z*v2w) − …`），对应 `D3DXVec4Cross`。 | verified |
| `0x620CF06C` | 13 | `sub_620CF06C` | PSGP 跳板 → 槽 `0x6211E9E0`（下标 8）→ `0x620D236C`（4D 向量归一化）。 | verified |
| `0x620CF079` | 6 | `sub_620CF079` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF07F` | 42 | `sub_620CF07F` | PSGP 跳板 → 槽 `0x6211EA90`（下标 52）→ `0x620CF0CF`。语义 **4D 三次 Hermite `D3DXVec4Hermite`**。 | verified |
| `0x620CF0A9` | 6 | `sub_620CF0A9` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF0AF` | 32 | `sub_620CF0AF` | 4 个连续 float 分量（`+0x00/+0x04/+0x08/+0x0C`）的直接写入器，`__thiscall(this, a2,a3,a4,a5)`。属于「四元数 / 平面 / 颜色」这类 4 分量 POD 的外联构造函数。 | verified |
| `0x620CF0CF` | 209 | `sub_620CF0CF` | **4D 三次 Hermite 插值**。基函数与 `0x620CEB48` 同（`h00..h11`），但输出 X/Y/Z/W 四分量。对应 `D3DXVec4Hermite`。 | verified |
| `0x620CF1A0` | 42 | `sub_620CF1A0` | PSGP 跳板 → 槽 `0x6211EA94`（下标 53）→ `0x620CF1D0`。语义 **4D Catmull-Rom `D3DXVec4CatmullRom`**。 | verified |
| `0x620CF1CA` | 6 | `sub_620CF1CA` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF1D0` | 243 | `sub_620CF1D0` | **4D Catmull-Rom 插值**。基函数与 `0x620CEC2D` 相同（末尾统一 `*0.5`），输出 4 分量。对应 `D3DXVec4CatmullRom`。 | verified |
| `0x620CF2C3` | 47 | `sub_620CF2C3` | PSGP 跳板 → 槽 `0x6211EA98`（下标 54）→ `0x620CF2F8`。语义 **4D 重心坐标插值**。 | verified |
| `0x620CF2F2` | 6 | `sub_620CF2F2` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF2F8` | 119 | `sub_620CF2F8` | **4D 重心坐标插值**：`out = p0 + (p1-p0)*f + (p2-p0)*g`，4 分量。对应 `D3DXVec4BaryCentric`。 | verified |
| `0x620CF39C` | 13 | `sub_620CF39C` | PSGP 跳板 → 槽 `0x6211E9C8`（下标 2）→ `0x620CF3AF`（4D 向量 × 4×4，`D3DXVec4Transform`）。 | verified |
| `0x620CF3A9` | 6 | `sub_620CF3A9` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF3AF` | 159 | `sub_620CF3AF` | **4D 向量 × 4×4 矩阵全变换**：`out = v · M`，含四行全部 `m[12..15]` 项（即含 w 分量）。对应 `D3DXVec4Transform`。 | verified |
| `0x620CF44E` | 13 | `sub_620CF44E` | PSGP 跳板 → 槽 `0x6211E9EC`（下标 11）→ `0x620CF461`（4×4 行列式）。 | verified |
| `0x620CF45B` | 6 | `sub_620CF45B` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF461` | 202 | `sub_620CF461` | **4×4 矩阵行列式**。先算六个 2×2 子式（`m[10]m[15]-m[14]m[11]` 等），再按第一列做 4 项余子式展开。对应 `D3DXMatrixDeterminant`。 | verified |
| `0x620CF52B` | 13 | `sub_620CF52B` | PSGP 跳板 → 槽 `0x6211E9CC`（下标 3）→ `0x620CF53E`（4×4 矩阵乘法）。 | verified |
| `0x620CF538` | 6 | `sub_620CF538` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF53E` | 566 | `sub_620CF53E` | **4×4 × 4×4 矩阵乘法**（行向量约定，`out[r][c] = Σ a2[r][k]*a3[k][c]`），含**原地别名保护**：若 `out` 与任一输入重叠则先算进 64 字节栈缓冲 `v5`，末尾 `qmemcpy(a1, v4, 0x40)` 回写。对应 `D3DXMatrixMultiply`。 | verified |
| `0x620CF774` | 13 | `sub_620CF774` | PSGP 跳板 → 槽 `0x6211EA54`（下标 37）→ `0x620CF787`（4×4 转置）。 | verified |
| `0x620CF781` | 6 | `sub_620CF781` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF787` | 109 | `sub_620CF787` | **4×4 矩阵转置**。交换 `1↔4, 2↔8, 3↔12, 6↔9, 7↔13, 11↔14`（dword 下标），主对角 `0/5/10/15` 原地保留。对应 `D3DXMatrixTranspose`。 | verified |
| `0x620CF7F4` | 13 | `sub_620CF7F4` | PSGP 跳板 → 槽 `0x6211E9D0`（下标 4）→ `0x620CF807`（带转置操作数的矩阵乘法）。 | verified |
| `0x620CF801` | 6 | `sub_620CF801` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CF807` | 566 | `sub_620CF807` | **带转置操作数的 4×4 矩阵乘法**（与 `0x620CF53E` 同尺寸、同别名保护结构，但 `a2`/`a3` 的索引按列优先排布，等价于 `A · Bᵀ` 或 `Aᵀ · B` 之一）。对应 `D3DXMatrixMultiplyTranspose` 的候选。 | verified |
| `0x620CFA3D` | 13 | `sub_620CFA3D` | PSGP 跳板 → 槽 `0x6211EA08`（下标 18）→ `0x620CFA50`（4×4 矩阵求逆）。 | verified |
| `0x620CFA4A` | 6 | `sub_620CFA4A` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CFA50` | 909 | `sub_620CFA50` | **4×4 矩阵求逆（伴随矩阵法）**：算全部 3×3 余子式 → 组装伴随阵 → 求行列式 `v20` → 若调用方传入 `a2` 非空则回填行列式 → `1/v20` 后 `__finite` 判可逆，不可逆则**不写输出**只返回 0。对应 `D3DXMatrixInverse`。 | verified |
| `0x620CFEDA` | 46 | `sub_620CFEDA` | PSGP 跳板 → 槽 `0x6211EA44`（下标 33）→ `0x620CFF0E`。实参 `(out, sx, sy, sz)` → **缩放矩阵**。 | verified |
| `0x620CFF08` | 6 | `sub_620CFF08` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CFF0E` | 92 | `sub_620CFF0E` | **对角缩放矩阵构造**：`m[0]=sx, m[5]=sy, m[10]=sz, m[15]=1.0`，其余 12 项清零。对应 `D3DXMatrixScaling`。 | verified |
| `0x620CFF6A` | 46 | `sub_620CFF6A` | PSGP 跳板 → 槽 `0x6211EA28`（下标 26）→ `0x620CFFBE`。实参 `(out, tx, ty, tz)` → **平移矩阵**。 | verified |
| `0x620CFF98` | 32 | `sub_620CFF98` | 4 个连续 float 分量（`+0x00/+0x04/+0x08/+0x0C`）的直接写入器，`__thiscall(this, a2,a3,a4,a5)`。与 `0x620CF0AF` **函数体逐字节等价**，是不同调用点的四元数/平面 POD 构造别名。 | verified |
| `0x620CFFB8` | 6 | `sub_620CFFB8` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620CFFBE` | 92 | `sub_620CFFBE` | 把 4×4 矩阵写成单位阵并把 x/y/z 填入 [12]/[13]/[14]（平移矩阵）。 | verified |
| `0x620D003F` | 28 | `sub_620D003F` | 懒初始化 PSGP 后尾调槽 30，即绕 X 轴旋转矩阵；`(out, angle)`。 | verified |
| `0x620D005B` | 6 | `sub_620D005B` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0061` | 122 | `sub_620D0061` | 绕 X 轴旋转矩阵：`m[5]=m[10]=cos(a)`、`m[6]=sin(a)`、`m[9]=-sin(a)`，其余按单位阵填。 | verified |
| `0x620D00DB` | 28 | `sub_620D00DB` | 懒初始化后尾调槽 31，绕 Y 轴旋转矩阵；`(out, angle)`。 | verified |
| `0x620D00F7` | 6 | `sub_620D00F7` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D00FD` | 123 | `sub_620D00FD` | 绕 Y 轴旋转矩阵：`m[0]=m[10]=cos`、`m[8]=sin`、`m[2]=-sin`。 | verified |
| `0x620D0178` | 28 | `sub_620D0178` | 懒初始化后尾调槽 32，绕 Z 轴旋转矩阵；`(out, angle)`。 | verified |
| `0x620D0194` | 6 | `sub_620D0194` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D019A` | 124 | `sub_620D019A` | 绕 Z 轴旋转矩阵：`m[0]=m[5]=cos`、`m[1]=sin`、`m[4]=-sin`。 | verified |
| `0x620D0216` | 32 | `sub_620D0216` | 懒初始化后尾调槽 42，绕任意轴旋转矩阵；`(out, axis3, angle)`。 | verified |
| `0x620D0236` | 6 | `sub_620D0236` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D023C` | 258 | `sub_620D023C` | Rodrigues 公式：先归一化 axis，用 `(1-cos)` 与 `sin` 组装 4×4 旋转矩阵。 | verified |
| `0x620D033E` | 13 | `sub_620D033E` | 懒初始化后尾调槽 38，四元数→旋转矩阵；`(out, quat4)`。 | verified |
| `0x620D034B` | 6 | `sub_620D034B` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0351` | 226 | `sub_620D0351` | 把单位四元数展开成标准旋转矩阵：`m00=1-2(y²+z²)`、`m01=2(xy+zw)` … 全 16 项符合 D3DX8 公式。 | verified |
| `0x620D0433` | 46 | `sub_620D0433` | 懒初始化后尾调槽 40，偏航/俯仰/滚转三欧拉角→矩阵；`(out, yaw, pitch, roll)`。 | verified |
| `0x620D0461` | 6 | `sub_620D0461` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0467` | 17 | `sub_620D0467` | 懒初始化后尾调槽 39，为 7 参数矩阵构造族（缩放/旋转中心/平移合成）入口。 | verified |
| `0x620D0478` | 6 | `sub_620D0478` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0496` | 39 | `sub_620D0496` | 懒初始化后尾调槽 41；`(out, scale, pCenter, 标志, pTranslate)`，先写对角缩放再按中心做旋转与平移。 | verified |
| `0x620D04BD` | 6 | `sub_620D04BD` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D04C3` | 230 | `sub_620D04C3` | 先写对角阵 `diag(s,s,s,1)`，若 `a4` 非零则调用槽 38（四元数→矩阵）并做「减中心→乘→加中心」的绕点变换，最后由 `a5` 叠加平移。 | verified |
| `0x620D0F07` | 13 | `sub_620D0F07` | 懒初始化后尾调槽 27；槽 27 实现为 `sub_620D2739`（先归一化四元数，再按 `M[i][j]=δij(q·v)−q_i·v_j` 填 4×4）。 | verified |
| `0x620D0F14` | 6 | `sub_620D0F14` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0F1A` | 13 | `sub_620D0F1A` | 懒初始化后尾调槽 28，按平面方程做 4×4 反射矩阵；槽 28 实现 = `sub_620D2813`。 | verified |
| `0x620D0F27` | 6 | `sub_620D0F27` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0F2D` | 13 | `sub_620D0F2D` | 懒初始化后尾调槽 23；实现体 `sub_620D0F40` 输出归一化 axis 与 `2*acos(w)` 角度。 | verified |
| `0x620D0F3A` | 6 | `sub_620D0F3A` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0F40` | 157 | `sub_620D0F40` | 四元数→(轴, 角)：`axis = xyz/|xyz|`、`angle = 2*acos(w)`；`|q|²≤FLT_MIN` 时退化为 `axis=(1,0,0)`、`angle=0`。 | verified |
| `0x620D0FDD` | 13 | `sub_620D0FDD` | 懒初始化后尾调槽 24；实现体 `sub_620D0FF0` 用「最大分量开方」法反解四元数。 | verified |
| `0x620D0FEA` | 6 | `sub_620D0FEA` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D0FF0` | 308 | `sub_620D0FF0` | 若迹 `trace(m00+m11+m22) > 0` 走 `w = sqrt(trace+1)/2` 主分支；否则选对角最大的一轴开方，再按符号取另三分量 —— 经典 Shepperd 法。 | verified |
| `0x620D1124` | 32 | `sub_620D1124` | 懒初始化后尾调槽 29；实现体 `sub_620D114A` 做 `w=cos(θ/2)`、`xyz=axis*sin(θ/2)`。 | verified |
| `0x620D1144` | 6 | `sub_620D1144` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D114A` | 92 | `sub_620D114A` | 任意轴+角→单位四元数：先归一化 3D 轴，再 `w=cos(θ/2)`、`xyz=axis*sin(θ/2)`。 | verified |
| `0x620D11A6` | 46 | `sub_620D11A6` | 懒初始化后尾调槽 25；实现体 `sub_620D11DA` 用三个半角 `cos/sin` 合成四元数。 | verified |
| `0x620D11D4` | 6 | `sub_620D11D4` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D11DA` | 217 | `sub_620D11DA` | yaw/pitch/roll 各取半角，按 D3DX8 的 `q = (cp*sy*cr + sp*cy*sr, sp*cy*cr − cp*sy*sr, cp*cy*sr − sp*sy*cr, cp*cy*cr + sp*sy*sr)` 合成。 | verified |
| `0x620D12B3` | 13 | `sub_620D12B3` | 懒初始化后尾调槽 19；实现体 `sub_620D12C6` 做四元数乘法。 | verified |
| `0x620D12C0` | 6 | `sub_620D12C0` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D12C6` | 150 | `sub_620D12C6` | 四元数哈夫积：`(w1x2+x1w2+y1z2−z1y2, ...)` 四项，与 D3DX8 公式一致。 | verified |
| `0x620D135C` | 13 | `sub_620D135C` | 懒初始化后尾调槽 20；实现体 `sub_620D136F` 按平方和取倒数平方根归一化。 | verified |
| `0x620D1369` | 6 | `sub_620D1369` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D136F` | 185 | `sub_620D136F` | 四元数归一化：平方和已等于 1 则浅拷贝；`>FLT_MIN` 时乘 `1/sqrt`，否则输出全零。 | verified |
| `0x620D1428` | 13 | `sub_620D1428` | 懒初始化后尾调槽 44；实现体 `sub_620D143B` 取共轭后除以模平方。 | verified |
| `0x620D1435` | 6 | `sub_620D1435` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D143B` | 180 | `sub_620D143B` | 共轭（xyz 取负、w 不变）后，若模平方≠1 则再逐分量乘 `1/|q|²`；模平方近零时输出全零。 | verified |
| `0x620D14FC` | 6 | `sub_620D14FC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620D1502` | 126 | `sub_620D1502` | `w>=1` 时输出原 xyz、w 置 0；否则 `θ=acos(w)`，输出 `xyz*θ/sinθ`（即轴×角）。 `sinθ≈0` 时退化为直接拷贝 xyz。 | verified |
| `0x620D158D` | 6 | `sub_620D158D` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620D1593` | 155 | `sub_620D1593` | `len=|xyz|`，`w=cos(len)`、`xyz=xyz*sin(len)/len`；`sin≈0` 时退化为直接拷贝 xyz。 | verified |
| `0x620D162E` | 36 | `sub_620D162E` | 懒初始化后尾调槽 35；实现体 `sub_620D1658` 做球面线性插值；`(out, q1, q2, t)`。 | verified |
| `0x620D1652` | 6 | `sub_620D1652` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D1658` | 227 | `sub_620D1658` | 点积取绝对值定 `sign`，`θ=atan2(sqrt(1-d²), d)`，按 `sin(θ(1-t))/sinθ` 与 `sin(θt)/sinθ` 加权混合四分量；`1-|d|` 极小时退化为纯 `t` 线性。 | verified |
| `0x620D173B` | 42 | `sub_620D173B` | 懒初始化后尾调槽 43；实现体 `sub_620D176B` 做两次 slerp 再混合。 | verified |
| `0x620D1765` | 6 | `sub_620D1765` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D176B` | 87 | `sub_620D176B` | `slerp(v8, q2, q4, t)` 与 `slerp(v9, q3, q4, t)` 各算一次，再以权重 `2t(1-t)` 做第三次 slerp 输出 —— squad 的中间层结构。 | verified |
| `0x620D17C2` | 17 | `sub_620D17C2` | 懒初始化后尾调槽 45；实现体 `sub_620D28D2`（986 B）含四元数逆、四元数乘法、平面判据等一长串复合运算。 | verified |
| `0x620D17D3` | 6 | `sub_620D17D3` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D17D9` | 47 | `sub_620D17D9` | 懒初始化后尾调槽 36；实现体 `sub_620D180E` 先按 `t1+t2` 归一，再两次 slerp + 一次按 `t2/(t1+t2)` 的 slerp。 | verified |
| `0x620D1808` | 6 | `sub_620D1808` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D180E` | 139 | `sub_620D180E` | `t1+t2≈0` 时直接拷贝输入；否则 `slerp(v8,q2,a3,t)`, `slerp(v9,q2,a4,t)` 后再以 `t2/(t1+t2)` 混合输出。 | verified |
| `0x620D1899` | 13 | `sub_620D1899` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620D18A6` | 6 | `sub_620D18A6` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D18AC` | 164 | `sub_620D18AC` | [库] CRT/STL 运行库代码（164B） | library |
| `0x620D1950` | 13 | `sub_620D1950` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620D195D` | 6 | `sub_620D195D` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D1963` | 162 | `sub_620D1963` | [库] CRT/STL 运行库代码（162B） | library |
| `0x620D1A05` | 13 | `sub_620D1A05` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620D1A12` | 6 | `sub_620D1A12` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D1A18` | 56 | `sub_620D1A18` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620D1A50` | 13 | `sub_620D1A50` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620D1A5D` | 6 | `sub_620D1A5D` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D1A63` | 162 | `sub_620D1A63` | [库] CRT/STL 运行库代码（162B） | library |
| `0x620D1B05` | 13 | `sub_620D1B05` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620D1B12` | 6 | `sub_620D1B12` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620D1B18` | 159 | `sub_620D1B18` | [库] CRT/STL 运行库代码（159B） | library |
| `0x620D1D26` | 141 | `sub_620D1D26` | [库] CRT/STL 运行库代码（141B） | library |
| `0x620D1DB3` | 107 | `sub_620D1DB3` | [库] CRT/STL 运行库代码（107B） | library |
| `0x620D1E1E` | 128 | `sub_620D1E1E` | [库] CRT/STL 运行库代码（128B） | library |
| `0x620D1E9E` | 60 | `sub_620D1E9E` | [库] CRT/STL 运行库代码（60B） | library |
| `0x620D1EDA` | 160 | `sub_620D1EDA` | [库] CRT/STL 运行库代码（160B） | library |
| `0x620D1F7A` | 191 | `sub_620D1F7A` | [库] CRT/STL 运行库代码（191B） | library |
| `0x620D2039` | 365 | `sub_620D2039` | [库] CRT/STL 运行库代码（365B） | library |
| `0x620D21C6` | 390 | `sub_620D21C6` | [库] CRT/STL 运行库代码（390B） | library |
| `0x620D236C` | 185 | `sub_620D236C` | [库] CRT/STL 运行库代码（185B） | library |
| `0x620D244C` | 57 | `sub_620D244C` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620D2485` | 692 | `sub_620D2485` | [库] CRT/STL 运行库代码（692B） | library |
| `0x620D2739` | 218 | `sub_620D2739` | [库] CRT/STL 运行库代码（218B） | library |
| `0x620D2813` | 191 | `sub_620D2813` | [库] CRT/STL 运行库代码（191B） | library |
| `0x620D28D2` | 986 | `sub_620D28D2` | [库] CRT/STL 运行库代码（986B） | library |
| `0x620D2CAC` | 21 | `sub_620D2CAC` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620D2CC1` | 38 | `sub_620D2CC1` | `(this, Size)`：`Alloc(Size)` 后扩容 —— 缓冲增长器。 | verified |
| `0x620D2CE7` | 13 | `sub_620D2CE7` | 单参小访问器（getter/setter 一族）。 | verified |
| `0x620D2CF4` | 32 | `sub_620D2CF4` | 单参操作，无外部下游。 | verified |
| `0x620D2D14` | 10 | `sub_620D2D14` | 小访问器。 | verified |
| `0x620D2D1E` | 23 | `sub_620D2D1E` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620D2D35` | 10 | `sub_620D2D35` | 小访问器。 | verified |
| `0x620D2D94` | 23 | `sub_620D2D94` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620D2DAB` | 27 | `sub_620D2DAB` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620D2DC6` | 28 | `sub_620D2DC6` | `sub_620D2DAB(this)` + `a2&1` 则 `CRT_Delete`。又一份模板实例。 | verified |
| `0x620D2DE2` | 49 | `sub_620D2DE2` | 先 `sub_620D2CC1(this, a2+16)` 写主体；成功后把当前偏移**补到 16 字节边界**， | verified |
| `0x620D2E13` | 36 | `sub_620D2E13` | `sub_620D2CC1(this, Size)` 之后记录 `this[4]=this[3]`（区段起始偏移）、 | verified |
| `0x620D2E37` | 269 | `sub_620D2E37` | [库] CRT/STL 运行库代码（269B） | library |
| `0x620D2F44` | 28 | `sub_620D2F44` | scalar deleting dtor：`sub_620D2CAC(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620D2F60` | 3 | `sub_620D2F60` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620D2F63` | 71 | `sub_620D2F63` | `(a1, const void *a2, _DWORD *a3)`：`*a3 = 0` 后用 `memcmp(a2, dword_62115B68, 0x10)` | verified |
| `0x620D2FAA` | 24 | `sub_620D2FAA` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620D2FD0` | 22 | `sub_620D2FD0` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620D2FE6` | 28 | `sub_620D2FE6` | `sub_620D3002(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620D3002` | 5 | `sub_620D3002` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620D3007` | 81 | `sub_620D3007` | [库] CRT/STL 运行库代码（81B） | library |
| `0x620D3058` | 87 | `sub_620D3058` | [库] CRT/STL 运行库代码（87B） | library |
| `0x620D30AF` | 144 | `sub_620D30AF` | [库] CRT/STL 运行库代码（144B） | library |
| `0x620D313F` | 20 | `sub_620D313F` | [库] CRT/STL 运行库代码（20B） | library |
| `0x620D3153` | 32 | `sub_620D3153` | [库] CRT/STL 运行库代码（32B） | library |
| `0x620D3173` | 28 | `sub_620D3173` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620D318F` | 487 | `sub_620D318F` | [库] CRT/STL 运行库代码（487B） | library |
| `0x620D3376` | 197 | `sub_620D3376` | [库] CRT/STL 运行库代码（197B） | library |
| `0x620D343B` | 180 | `sub_620D343B` | [库] CRT/STL 运行库代码（180B） | library |
| `0x620D34EF` | 242 | `sub_620D34EF` | [库] CRT/STL 运行库代码（242B） | library |
| `0x620D35E1` | 32 | `sub_620D35E1` | [库] CRT/STL 运行库代码（32B） | library |
| `0x620D3601` | 261 | `sub_620D3601` | [库] CRT/STL 运行库代码（261B） | library |
| `0x620D3710` | 27 | `sub_620D3710` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620D372B` | 307 | `sub_620D372B` | [库] CRT/STL 运行库代码（307B） | library |
| `0x620D385E` | 195 | `sub_620D385E` | [库] CRT/STL 运行库代码（195B） | library |
| `0x620D3921` | 290 | `sub_620D3921` | [库] CRT/STL 运行库代码（290B） | library |
| `0x620D3A43` | 509 | `sub_620D3A43` | [库] CRT/STL 运行库代码（509B） | library |
| `0x620D3C40` | 1103 | `sub_620D3C40` | [库] CRT/STL 运行库代码（1103B） | library |
| `0x620D408F` | 429 | `sub_620D408F` | [库] CRT/STL 运行库代码（429B） | library |
| `0x620D425E` | 87 | `sub_620D425E` | [库] CRT/STL 运行库代码（87B） | library |
| `0x620D42B5` | 120 | `sub_620D42B5` | [库] CRT/STL 运行库代码（120B） | library |
| `0x620D432D` | 1344 | `sub_620D432D` | [库] CRT/STL 运行库代码（1344B） | library |
| `0x620D486D` | 4634 | `sub_620D486D` | [库] CRT/STL 运行库代码（4634B） | library |
| `0x620D5E34` | 970 | `sub_620D5E34` | [库] CRT/STL 运行库代码（970B） | library |
| `0x620D6A23` | 45 | `sub_620D6A23` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620D6A50` | 75 | `sub_620D6A50` | [库] CRT/STL 运行库代码（75B） | library |
| `0x620D6AB9` | 187 | `sub_620D6AB9` | [库] CRT/STL 运行库代码（187B） | library |
| `0x620D6B74` | 221 | `sub_620D6B74` | [库] CRT/STL 运行库代码（221B） | library |
| `0x620D6C51` | 57 | `sub_620D6C51` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620D6C8A` | 121 | `sub_620D6C8A` | [库] CRT/STL 运行库代码（121B） | library |
| `0x620D6D03` | 340 | `sub_620D6D03` | [库] CRT/STL 运行库代码（340B） | library |
| `0x620D6E57` | 328 | `sub_620D6E57` | [库] CRT/STL 运行库代码（328B） | library |
| `0x620D6F9F` | 87 | `sub_620D6F9F` | [库] CRT/STL 运行库代码（87B） | library |
| `0x620D6FF6` | 1335 | `sub_620D6FF6` | [库] CRT/STL 运行库代码（1335B） | library |
| `0x620D75D8` | 805 | `sub_620D75D8` | [库] CRT/STL 运行库代码（805B） | library |
| `0x620D78FD` | 812 | `sub_620D78FD` | [库] CRT/STL 运行库代码（812B） | library |
| `0x620D7C29` | 57 | `sub_620D7C29` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620D7C62` | 25 | `sub_620D7C62` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620D7C7B` | 89 | `sub_620D7C7B` | [库] CRT/STL 运行库代码（89B） | library |
| `0x620D7CD4` | 28 | `sub_620D7CD4` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620D7CF0` | 195 | `sub_620D7CF0` | [库] CRT/STL 运行库代码（195B） | library |
| `0x620D7DB3` | 1814 | `sub_620D7DB3` | [库] CRT/STL 运行库代码（1814B） | library |
| `0x620D84C9` | 740 | `sub_620D84C9` | [库] CRT/STL 运行库代码（740B） | library |
| `0x620D87AD` | 27 | `sub_620D87AD` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620D87C9` | 1 | `nullsub_7` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620D87CA` | 29 | `sub_620D87CA` | [库] CRT/STL 运行库代码（29B） | library |
| `0x620D87E7` | 1 | `nullsub_8` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620D87E8` | 21 | `sub_620D87E8` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620D87FD` | 17 | `sub_620D87FD` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620D880E` | 1 | `nullsub_9` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620D880F` | 624 | `sub_620D880F` | [库] CRT/STL 运行库代码（624B） | library |
| `0x620D8A7F` | 1191 | `sub_620D8A7F` | [库] CRT/STL 运行库代码（1191B） | library |
| `0x620D8F26` | 646 | `sub_620D8F26` | [库] CRT/STL 运行库代码（646B） | library |
| `0x620D91AC` | 67 | `sub_620D91AC` | [库] CRT/STL 运行库代码（67B） | library |
| `0x620D91EF` | 11 | `sub_620D91EF` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620D91FB` | 1 | `nullsub_10` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620D91FC` | 1430 | `sub_620D91FC` | [库] CRT/STL 运行库代码（1430B） | library |
| `0x620D9792` | 833 | `sub_620D9792` | [库] CRT/STL 运行库代码（833B） | library |
| `0x620D9AD3` | 680 | `sub_620D9AD3` | [库] CRT/STL 运行库代码（680B） | library |
| `0x620D9D7B` | 713 | `sub_620D9D7B` | [库] CRT/STL 运行库代码（713B） | library |
| `0x620DA044` | 48 | `sub_620DA044` | [库] CRT/STL 运行库代码（48B） | library |
| `0x620DA074` | 469 | `sub_620DA074` | [库] CRT/STL 运行库代码（469B） | library |
| `0x620DA249` | 10 | `sub_620DA249` | [库] CRT/STL 运行库代码（10B） | library |
| `0x620DA253` | 30 | `sub_620DA253` | [库] CRT/STL 运行库代码（30B） | library |
| `0x620DA282` | 13 | `unknown_libname_25` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620DA28F` | 9 | `sub_620DA28F` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620DA298` | 701 | `sub_620DA298` | [库] CRT/STL 运行库代码（701B） | library |
| `0x620DA555` | 76 | `sub_620DA555` | [库] CRT/STL 运行库代码（76B） | library |
| `0x620DA5A1` | 1140 | `sub_620DA5A1` | [库] CRT/STL 运行库代码（1140B） | library |
| `0x620DAA15` | 398 | `sub_620DAA15` | [库] CRT/STL 运行库代码（398B） | library |
| `0x620DABA3` | 6 | `sub_620DABA3` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620DABA9` | 294 | `sub_620DABA9` | [库] CRT/STL 运行库代码（294B） | library |
| `0x620DACCF` | 49 | `sub_620DACCF` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620DAD00` | 232 | `sub_620DAD00` | [库] CRT/STL 运行库代码（232B） | library |
| `0x620DADE8` | 278 | `sub_620DADE8` | [库] CRT/STL 运行库代码（278B） | library |
| `0x620DAF2A` | 56 | `sub_620DAF2A` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620DAF8E` | 47 | `sub_620DAF8E` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620DAFBD` | 49 | `sub_620DAFBD` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620DAFEE` | 336 | `sub_620DAFEE` | [库] CRT/STL 运行库代码（336B） | library |
| `0x620DB13E` | 292 | `sub_620DB13E` | [库] CRT/STL 运行库代码（292B） | library |
| `0x620DB262` | 335 | `sub_620DB262` | [库] CRT/STL 运行库代码（335B） | library |
| `0x620DB3B1` | 339 | `sub_620DB3B1` | [库] CRT/STL 运行库代码（339B） | library |
| `0x620DB504` | 319 | `sub_620DB504` | [库] CRT/STL 运行库代码（319B） | library |
| `0x620DB643` | 155 | `sub_620DB643` | [库] CRT/STL 运行库代码（155B） | library |
| `0x620DB6DE` | 332 | `sub_620DB6DE` | [库] CRT/STL 运行库代码（332B） | library |
| `0x620DB82A` | 289 | `sub_620DB82A` | [库] CRT/STL 运行库代码（289B） | library |
| `0x620DB94B` | 6 | `sub_620DB94B` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620DB951` | 6 | `sub_620DB951` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620DB957` | 332 | `sub_620DB957` | [库] CRT/STL 运行库代码（332B） | library |
| `0x620DBAA3` | 319 | `sub_620DBAA3` | [库] CRT/STL 运行库代码（319B） | library |
| `0x620DBC24` | 312 | `sub_620DBC24` | [库] CRT/STL 运行库代码（312B） | library |
| `0x620DBD5C` | 241 | `sub_620DBD5C` | [库] CRT/STL 运行库代码（241B） | library |
| `0x620DBE4D` | 514 | `sub_620DBE4D` | [库] CRT/STL 运行库代码（514B） | library |
| `0x620DC04F` | 516 | `sub_620DC04F` | [库] CRT/STL 运行库代码（516B） | library |
| `0x620DC253` | 1027 | `sub_620DC253` | [库] CRT/STL 运行库代码（1027B） | library |
| `0x620DC676` | 1170 | `sub_620DC676` | [库] CRT/STL 运行库代码（1170B） | library |
| `0x620DCB08` | 256 | `sub_620DCB08` | [库] CRT/STL 运行库代码（256B） | library |
| `0x620DCC08` | 998 | `sub_620DCC08` | [库] CRT/STL 运行库代码（998B） | library |
| `0x620DCFEE` | 1841 | `sub_620DCFEE` | [库] CRT/STL 运行库代码（1841B） | library |
| `0x620DD71F` | 930 | `sub_620DD71F` | **双源加权累加 pass**。要求两个源对象的行 pitch `[1048]` 都 `==1`（否则 `0x80004005`）；`sub_620DA298` 取两份「元素带自长头」的分块缓冲（`*buf` 为首块字节数），把第二份当 `{next_off, idx0, idx1, …}` 的链式数组**遍历计数**后，为每个索引桶分配 16 B 累加器（`sub_620AC430` 批量构造、空桶从释放链表 `v49` 复用），再对第一份同样链式遍历，按 `w * e[1] * src[1]` 把 `float4` 逐轴加权累加进桶，最后桶引用计数归零时用 vtable `+8` 归还源并挂回释放链表。整体是 D3DX8 内部「把两份分层数据按权重合成」的一趟，`sub_620DDAC1` 里它是 10 趟流水线的第 9 趟。 | verified |
| `0x620DDAC1` | 282 | `sub_620DDAC1` | **描述对象提交/校验总入口**。先清 `a1[0..1]`、存 `a1[2]=a5`；校验 `a5` 低 16 位在 `1..5` 且高 12 位为 0，否则 `0x8876086C`（`D3DERR_INVALIDCALL`）。`a5 & 0x80000` 写进 `a3+64`。用 `sub_620E3505` 为 `a3`/`a4` 各建一个编解码器，挂到 `a1[1]`/`a1[0]`。然后**顺序跑 10 趟流水线**（`620DBC24`→`620DBD5C`→`620DBE4D`→`620DC04F`→`620DC253`→`620DC676`→`620DCC08`→`620DCFEE`→`620DD71F`→`620DA5A1`），任一返回 `>=0` 即视为整体成功。收尾无条件 `Release`(`vtable[0]`) 两个编解码器并置空。这是 `D3DXLoadSurfaceFrom*` 三兄弟（`0x620CAF5E` / `0x620CB12D` / `0x620D9D7B`）共同的落地点。 | verified |
| `0x620DDBDB` | 16 | `sub_620DDBDB` | A 路径描述块的**清零初始化**：4 个 DWORD 全部置 0（`[0]`=flags、`[1]`=源 surface、`[2]`=Device、`[3]`=临时 surface）。6 个 `D3DXLoad*`/`D3DXFilterTexture`/`D3DXFill*` 入口在栈上就地构造。 | verified |
| `0x620DDBEB` | 105 | `sub_620DDBEB` | A 路径描述块的**析构**。`[2]`（Device）或 `[1]`（源）非空时调 `vtable[+40]`；若 `[1]/[2]/[3]` 三者齐备且 `flags & 1 == 0`，再补一次 `vtable[+112]`（= `StretchRect`，把临时 surface 拷回源）；最后对 `[2]`、`[3]` 各调一次 `vtable[+8]`（= `Release`）并清零，`[1]` 直接清零。 | verified |
| `0x620DDC54` | 6 | `sub_620DDC54` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620DDC5A` | 22 | `sub_620DDC5A` | 单对象 RAII 守卫析构：`*this` 非空则调 `vtable[+40]`，再置空。B 路径的对应物（A 路径用 4-DWORD 版的 `0x620DDBEB`）。 | verified |
| `0x620DDC70` | 5 | `sub_620DDC70` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620DDC75` | 1043 | `sub_620DDC75` | **A 路径 surface 描述构建**（1043 B，全批最大）。先 `sub_620DDBEB` 清场；`vtable[+32]` 取目标 surface 的 `D3DSURFACE_DESC`（`v25 = format`，`v28/v29 = width/height`）；按 `a5` 矩形做 6 项越界校验（失败 `0x8876086C`），并算出「是否整幅拷贝」`v43`。若未设 `0x10000` 且带 `0x200` 标志，则用 `sub_620D30AF` 包裹查询 `dword_62111938` 那个 helper 来决定是否走 `UpdateTexture` 直通（`v44`）。按 D3DFORMAT 决定 4/2 字节对齐后的 `v8/v9`。然后 `vtable[+12]` 取 Device，`vtable[+108]` 建目标表面，非整幅时用 `vtable[+112]`(`StretchRect`) 做子矩形改绑。之后按格式族把 `a5` 矩形**向外对齐到 2×2 或 4×4 块边界**（`YUY2`/`UYVY` 走 2 的倍数，`DXT1-5`/`UYVY` 走 4 的倍数），调 `vtable[+36]`(`LockRect`) 拿 `v38` 锁描述。最后把 `v38[1]/v38[0]`、format、宽高、矩形、`a6`、`a4` 等写进 19 个 DWORD 的 `a2` 输出描述，并把 `a3` 与 `a7` 存回 `this[1]`/`this[0]`。 | verified |
| `0x620DE088` | 5 | `sub_620DE088` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620DE08D` | 859 | `sub_620DE08D` | **B 路径描述构建**（对应 A 路径的 `0x620DDC75`，二者逐句同构）。差异三处：只用单对象守卫 `0x620DDC5A`；矩形是 **6 个 DWORD 的 box**（`{left,top,front,right,bottom,back}`，比 A 路径多第 3 轴）；`LockBox` 用 `vtable[+36]` 的 box 形态。同样有 4 项/6 项越界校验、`0x200` 直通判定、按 DXT/YUV 做 2 或 4 的块对齐，末尾写 19 DWORD 描述并 `qmemcpy` 24 B 的 box。供 `D3DXLoadVolumeSurfaceFrom*` 使用。 | verified |
| `0x620DE3E8` | 19 | `sub_620DE3E8` | **编解码器族基类析构**。`*this = off_62112884`（基类虚表，4 槽 `{sub_620DEE8D, nullsub_23, nullsub_24, sub_620DEF24}`），然后释放 `this[1043]` 转换缓冲。全批共 **34 处**调用，是所有派生析构的公共尾调，扇入最高。 | verified |
| `0x620DE3FB` | 3 | `nullsub_23` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620DE3FE` | 3 | `nullsub_24` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620DE401` | 759 | `sub_620DE401` | **颜色范围/通道数转换器**（扇入 33，全批第二）。入口 `switch(this[2])` = 目标格式 id（1/2/3，对应通道数 1/3/4？见下），内层再判 `this[1042]` = 源格式 id，共 6 条 `(src,dst)` 组合，把 `a2` 起始的 `this[1046]` 个 16 B 元素就地重写：1→2 时 `(x+1)*0.5`（`[-1,1] → [0,1]`）、2→1 时 `x*2-1`（反向）、3→1 时 `(x+1)*0.5` 连 alpha 一起、2→3 与 1→3 时 RGB 直通只把 alpha 从 `[0,1]` 映到 `[-1,1]`（`a+1)*0.5` 或 `2a-1`）。返回转换缓冲指针 `this[1043]`。 | verified |
| `0x620DE764` | 1 | `nullsub_25` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620DE765` | 160 | `sub_620DE765` | **DXT 4×4 块临时表析构**。`*this = off_62112894`（DXT/YUV 族基虚表）；若 `[4284]`（已分配块数）与 `[4288]`（块表指针）都非空，按 `[4252]..[4256]`（块行范围）与 `[4240]..[4248]`（块列范围，步 4）**双层遍历**，对每块的第 2 个 DWORD（256 B 备份缓冲）逐个 `free`；最后释放 `[4280]`、`[4288]` 两张大缓冲，再调基类 `0x620DE3E8`。与 `0x620DE805`（块填充）配对。 | verified |
| `0x620DE805` | 1018 | `sub_620DE805` | 4 参 `(this, a2, a3, a4)`，`Alloc`/`free` 成对 + `sub_620AC430`（锁）+ `sub_620DE401`。 | verified |
| `0x620DEBFF` | 35 | `sub_620DEBFF` | **FPU 舍入模式切换为「向零截断」**。`fnstcw` 取当前控制字，`or 0xC00` 把 RC 域置 `11`（truncate），写回 `fldcw`。紧跟在其后的匿名代码块（IDA 未识别为独立函数）就是 `fistp dword ptr [esp+0]`，即**配套的 float→int 截断取整序列**。30 个「行读取器」（`0x620DF060` 起）和 DXT 行算子 `0x620E300F` 都先调它，保证 `*255.0` 后取整不四舍五入。 | verified |
| `0x620DEC41` | 588 | `sub_620DEC41` | **编解码器族基类构造**（扇入 32，本批所有格式类的公共基）。`*this = off_62112884`；`sub_620AC430` 批量构造 256 个 16 B 元素（调色板/常量色槽）；从 `a2` 描述块拷入 format(`[1]`)、device、`[1036..1041]` 矩形、`[1044]`(pitch)、`[1045]`(pitch2)；`a2[16]` 为 0 时选 `dword_6211FDE8`（全 0.5）否则 `dword_6211FE68`（4×4 有序抖动矩阵）存 `[11]`；`[1050] = bpp/8`、`[3] = (bpp!=0)`、`[2] = a4`(目标格式)。`a2[17]` 非 0 时按其 4 字节填常量色 `[7..10]`（×1/255）。**仅当 `[1]` 为 40(A8P8) 或 41(P8) 时** `[5]=1` 并解 256 项调色板：有 `a2[18]` 则逐项 `×1/255`，否则全填 1.0。末尾算 `[1047]=高`、`[1048]=…`、`[1049]=宽*高*bpp`，`[3]` 非 0 时把指针基址按 `a2` 的 3 个 pitch 项前推并清零相对偏移（即「已定位到起始扫描线」）。 | verified |
| `0x620DEE8D` | 28 | `sub_620DEE8D` | **读出，标准标量删除析构器**： | verified |
| `0x620DEEA9` | 123 | `sub_620DEEA9` | **按需（重）建转换缓冲**。仅当 `this[2]`（已建格式 id）与 `a2+8`（新格式 id）不同时，按 `this[1046]`（宽）重新 `sub_6209E7B0(16*n)` 并用 `sub_620AC430` 批量构造，写回 `this[1043]`；失败返回 `0x8007000E`（`E_OUTOFMEMORY`）。否则直接返回 0（幂等）。 | verified |
| `0x620DEF24` | 204 | `sub_620DEF24` | **读出，是"临时替换缓冲指针后调两个虚函数再恢复"的机制**： | verified |
| `0x620DEFF0` | 112 | `sub_620DEFF0` | **colorkey 抠色**。按 `this[1043]+16*this[1046]` 得缓冲末尾，逐 `float4` 比较是否与 `this+28..40`（常量色 RGBA）**四分量全等**，全等的 4 个分量整体置 0。`sub_620DE401` 系 30 个行读取器与 `0x620E28FE` 在 `this[4]`（colorkey 使能）非 0 时都会调它。 | verified |
| `0x620DF060` | 236 | `sub_620DF060` | float 颜色 → 24 bpp 字节（`×255` 后取整），**变体 0**。 | verified |
| `0x620DF14C` | 291 | `sub_620DF14C` | `0x620DF060` 的**变体 1**（同大小、同下游 `sub_620DE401`+`sub_620DEBFF`）。 | verified |
| `0x620DF26F` | 257 | `sub_620DF26F` | 变体 2（同大小同下游）。 | verified |
| `0x620DF370` | 257 | `sub_620DF370` | 变体 3（同大小同下游）。 | verified |
| `0x620DF471` | 257 | `sub_620DF471` | **5/6/5 三通道打包**。读出： | verified |
| `0x620DF572` | 285 | `sub_620DF572` | float 颜色 → **5-5-5-1 打包（16 bpp）**。`×31.0` 每通道，`<<5` 移位打包成 1 个 `_WORD`； | verified |
| `0x620DF68F` | 291 | `sub_620DF68F` | float → 整型，`sub_620DE401` + `sub_620DEBFF` 标准骨架，返回 `dword_62123680`。 | verified |
| `0x620DF7B2` | 254 | `sub_620DF7B2` | 同骨架。 | verified |
| `0x620DF8B0` | 169 | `sub_620DF8B0` | 同骨架（**本家族最小，361 B**）。 | verified |
| `0x620DF959` | 291 | `sub_620DF959` | 同骨架（与 `0x620DF68F` 同 657 B）。 | verified |
| `0x620DFA7C` | 257 | `sub_620DFA7C` | 同骨架。 | verified |
| `0x620DFB7D` | 291 | `sub_620DFB7D` | 同骨架。 | verified |
| `0x620DFCA0` | 208 | `sub_620DFCA0` | 同骨架。 | verified |
| `0x620DFD70` | 280 | `sub_620DFD70` | 同骨架。 | verified |
| `0x620DFE88` | 197 | `sub_620DFE88` | **本家族唯一不调 `sub_620DEBFF` 的**（只有 `sub_620DE401`）。 | verified |
| `0x620DFF4D` | 197 | `sub_620DFF4D` | 同骨架（与 `0x620DFE88` 同 407 B，但**有** `sub_620DEBFF`）。 | verified |
| `0x620E0012` | 246 | `sub_620E0012` | 同骨架。 | verified |
| `0x620E0108` | 235 | `sub_620E0108` | 同骨架。 | verified |
| `0x620E01F3` | 213 | `sub_620E01F3` | 单乘数 **`128.0`**，`<<` 无、掩码无。**8 位有符号/7 位有效通道归一化到 128 倍。** | verified |
| `0x620E02C8` | 261 | `sub_620E02C8` | **读出**：`v11 = ch0 * 16.0`、`v12 = ch1 * 16.0`、`v13 = ch3 * 63.0`， | verified |
| `0x620E03CD` | 267 | `sub_620E03CD` | 乘数 **`128.0` + `255.0`** 并存，`<<8`。**双通道不同归一化（一路 128、一路 255）。** | verified |
| `0x620E04D8` | 314 | `sub_620E04D8` | 乘数 `128.0`，`<<8`。单通道 + 8 位左移（拼到高位）。 | verified |
| `0x620E0612` | 214 | `sub_620E0612` | 乘数 **`32768.0`**（= 2¹⁵），`<<16`。 | verified |
| `0x620E06E8` | 266 | `sub_620E06E8` | **本批位运算最复杂的一个，已完整回汇编核对**（见「重要发现 2」）。 | verified |
| `0x620E07F2` | 310 | `sub_620E07F2` | 乘数 `512.0`，掩码 **`0x3FF`**（10 位），`<<10`。 | verified |
| `0x620E0928` | 199 | `sub_620E0928` | **BT.709 灰度 + 65535 缩放**： | verified |
| `0x620E09EF` | 199 | `sub_620E09EF` | 与 `0x620E0928` **完全同指纹**（同三系数 + 65535.0、同大小 409 B）——孪生体。 | verified |
| `0x620E0AB6` | 238 | `sub_620E0AB6` | 同 BT.709 三系数 + `65535.0`，但多一个 `<<16`（拼到 32 位高位）。 | verified |
| `0x620E0BA4` | 239 | `sub_620E0BA4` | 单乘数 **`65535.0`**，无 BT.709 系数 —— **纯 16 位无符号缩放（单通道）。** | verified |
| `0x620E0C93` | 348 | `sub_620E0C93` | 乘数 `65535.0`，位移 **`>>16`、`>>31`、`<<16`**。 | verified |
| `0x620E0DEF` | 140 | `sub_620E0DEF` | 24 bpp 字节 → float（`×1/255`），**alpha 恒置 `1.0`**，目标步长 4 dword。 | verified |
| `0x620E0E7B` | 166 | `sub_620E0E7B` | 变体 1（同下游 `sub_620DEFF0`）。 | verified |
| `0x620E0F21` | 156 | `sub_620E0F21` | 变体 2（同下游）。 | verified |
| `0x620E0FBD` | 165 | `sub_620E0FBD` | 变体 3（同下游）。 | verified |
| `0x620E1062` | 162 | `sub_620E1062` | 见 §3。`A1R5G5B5 → float4 RGBA`，源 2 B/像素、目的 16 B/像素。 | verified |
| `0x620E1104` | 176 | `sub_620E1104` | **5-5-5-1 解包 → float**。`(v >> 10) & 0x1F` / `(v >> 5) & 0x1F` / | verified |
| `0x620E11B4` | 175 | `sub_620E11B4` | 同骨架（与 `0x620E1104` 同 373–376 B，**很可能也是 16 bpp 变体**）。 | verified |
| `0x620E1263` | 214 | `sub_620E1263` | 同骨架。 | verified |
| `0x620E1339` | 146 | `sub_620E1339` | 同骨架（家族较小者）。 | verified |
| `0x620E13CB` | 162 | `sub_620E13CB` | 同骨架。 | verified |
| `0x620E146D` | 114 | `sub_620E146D` | 同骨架（**本家族最小，276 B**）。 | verified |
| `0x620E14DF` | 178 | `sub_620E14DF` | 同骨架。 | verified |
| `0x620E1591` | 159 | `sub_620E1591` | 同骨架。 | verified |
| `0x620E1630` | 135 | `sub_620E1630` | 同骨架。 | verified |
| `0x620E16B7` | 100 | `sub_620E16B7` | 同骨架，但**第 4 参是 `_DWORD *a4` 而非 `float *a4`** —— | verified |
| `0x620E171B` | 110 | `sub_620E171B` | 同骨架。 | verified |
| `0x620E1789` | 137 | `sub_620E1789` | 同骨架。 | verified |
| `0x620E1812` | 137 | `sub_620E1812` | 同骨架（与 `0x620E1789` 同 311 B）。 | verified |
| `0x620E189B` | 130 | `sub_620E189B` | **最干净的一个，位域完整可读。** | verified |
| `0x620E191D` | 177 | `sub_620E191D` | 与 `0x620E189B` 同构（同 `1/128` 常量、同 2 字节步进、同 `B=0.0`）。 | verified |
| `0x620E19CE` | 145 | `sub_620E19CE` | **读出，与 `0x620E1A5F` 同构但归一化不同**： | verified |
| `0x620E1A5F` | 151 | `sub_620E1A5F` | **读出，32 位像素解包**： | verified |
| `0x620E1AF6` | 131 | `sub_620E1AF6` | 单归一化 **`0.000030517578`**（= 1/32768 = 1/2¹⁵）。 | verified |
| `0x620E1B79` | 186 | `sub_620E1B79` | **读出，含完整位提取**： | verified |
| `0x620E1C33` | 211 | `sub_620E1C33` | 虚表槽 off_62112AC8[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620E1D06` | 112 | `sub_620E1D06` | 单归一化 **`0.000015259022`**。 | verified |
| `0x620E1D76` | 112 | `sub_620E1D76` | 与 `0x620E1D06` **完全同指纹同大小** —— 孪生体。 | verified |
| `0x620E1DE6` | 142 | `sub_620E1DE6` | ```c | verified |
| `0x620E1E74` | 140 | `sub_620E1E74` | 虚表槽 off_62112B08[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620E1F00` | 224 | `sub_620E1F00` | 把 `Clear()` 的 4 个参数（`+0x15C` 标志、`+0x160` 颜色、`+0x164` float z、 | verified |
| `0x620E1FE0` | 28 | `sub_620E1FE0` | **`D3DFMT_R8G8B8`(20) 构造器**。`sub_620DEC41(this, a2, 0x18, 1)` → 24 bpp、1 通道；虚表 `off_62112904`，其解码槽 `sub_620E0DEF` 每像素读 3 字节并按 `R=v[2], G=v[1], B=v[0]`（×1/255）展开、alpha 恒 1.0 —— 与 DX8 的 BGR 内存序完全一致。 | verified |
| `0x620E1FFC` | 248 | `sub_620E1FFC` | **索引色 16 bpp 族的中间基类构造**（`A8P8`/`YUY2`/`UYVY` 共用）。`sub_620DEC41(this, a2, 0, 1)`（bpp=0，故不做指针基址前推）；按 `[4144]&~1` 与 `([4152]+1)&~1` 算出**对齐到偶数**的宽 `[4216]`，`[4208]`=左界、`[4212]/[4220]/[4224]/[4228]/[4232]=0`、`[4236]=0`、`[4240]=1`；`sub_6209E7B0(16*宽)` 建块缓冲挂 `[4204]`（失败则 `[4240]=0` 表示不可用）。最后按 `a2[1]` 是否为 `'UYVY'` 设置 `[4244]/[4248]` 两个**位移量**（8/0 或 0/8）——即两个 Y 分量在 dword 里的高低位位置。虚表 `off_62112914`，槽 0 是 `0x620E348C` 的别名 `loc_620E3C61`。 | verified |
| `0x620E20F4` | 28 | `sub_620E20F4` | scalar deleting dtor（析构体 `sub_620E2110`）+ `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E2110` | 5 | `sub_620E2110` | 逆序：装 vptr → `Logging("CD3DFrame::dtor")` → 若有 D3D8(`this[93]`) 则 `CleanupDevice` → **遍历显示模式表**（`this[79]`，stride **1328 B**，逐项 `sub_620E2230(项+1084)` 析构）→ `IksFree(表base+4)` 并清三字段 → 析构并释放 `this[191]`（`CTimeCounter`）→ 若 `flags&0x40` 则 `CoUninitialize()` → **恢复屏保/电源设置**（`SPI_SETSCREENSAVETIMEOUT(原值)`、`SPI_SETLOWPOWERTIMEOUT(原值)`）→ `~CAppFrame`。 | verified |
| `0x620E2115` | 28 | `sub_620E2115` | **`D3DFMT_A8R8G8B8`(21) 构造器**：`sub_620DEC41(this, a2, 0x20, 1)` → 32 bpp；虚表 `off_62112924`，解码槽 `sub_620E0E7B` 读 `B=v[0], G=v[1], R=v[2], A=v[3]`，四者各 ×1/255。 | verified |
| `0x620E2131` | 28 | `sub_620E2131` | 同上（`sub_620E214D`）。 | verified |
| `0x620E214D` | 5 | `sub_620E214D` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2152` | 28 | `sub_620E2152` | **`D3DFMT_X8R8G8B8`(22) 构造器**：32 bpp；虚表 `off_62112934`，解码槽 `sub_620E0F21` 与 `A8R8G8B8` 逐句相同但**丢弃第 4 字节、alpha 恒 1.0** —— 正是 X8 语义。 | verified |
| `0x620E216E` | 28 | `sub_620E216E` | 同上（`sub_620E218A`）。 | verified |
| `0x620E218A` | 5 | `sub_620E218A` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E218F` | 28 | `sub_620E218F` | **`D3DFMT_R5G6B5`(23) 构造器**：16 bpp；虚表 `off_62112944`，解码槽 `sub_620E0FBD` 按 `R=(w>>11)*1/31`、`G=((w>>5)&0x3F)*1/63`、`B=(w&0x1F)*1/31`，alpha 1.0 —— 5-6-5 位宽精确对应。 | verified |
| `0x620E21AB` | 492 | `sub_620E21AB` | **RGB float4 行 → 16 bpp 打包 Y′UV 写回**（编码方向）。`if([1059] && [1060])` 才算脏：取 `[6]` 基址 + 3 个 pitch 项定位，`[1051]` 是源 float4 行，`[1052]..[1054]` 是列起止；每轮取 2 个像素（`v2 += 8`），用 **BT.601 系数**（`65.481 / 128.553 / 24.966` 求 Y′，`112.0 / 74.203 / 37.797` 求 V，`112.0 / 93.786 / 18.214` 求 U）并 `+16/+128` 偏置、clamp 到 `[0,255]`；再按 `[1061]/[1062]` 两个位偏移把 `(U<<s2)|(Y0<<s1)` 与 `(V<<s2)|(Y1<<s1)` 两个 WORD 写成 dword —— **一套代码同时覆盖 YUY2 与 UYVY，靠 `0x620E1FFC` 里设的 8/0 位移切换**。末尾清 `[1059]` 脏位。 | verified |
| `0x620E2397` | 28 | `sub_620E2397` | 同上（`sub_620E23B3`）。 | verified |
| `0x620E23B3` | 5 | `sub_620E23B3` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E23B8` | 28 | `sub_620E23B8` | **`D3DFMT_X1R5G5B5`(24) 构造器**：16 bpp；虚表 `off_62112974`，解码槽 `sub_620E1062` 按 `R=((w>>10)&0x1F)/31`、`G=((w>>5)&0x1F)/31`、`B=(w&0x1F)/31`，alpha 1.0（忽略最高位）。 | verified |
| `0x620E23D4` | 28 | `sub_620E23D4` | 见 §6。`call 真析构` → `test [esp+4+arg_0],1` → 条件 `operator delete`。 | verified |
| `0x620E23F0` | 5 | `sub_620E23F0` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E23F5` | 28 | `sub_620E23F5` | **`D3DFMT_A1R5G5B5`(25) 构造器**：16 bpp；虚表 `off_62112984`，解码槽 `sub_620E1104` 的 RGB 分解与 `X1R5G5B5` 相同，但 **alpha 取最高位** `A=(w>>15)`（0.0 或 1.0）。 | verified |
| `0x620E2411` | 28 | `sub_620E2411` | scalar deleting dtor，析构体 `sub_620E242D`。 | verified |
| `0x620E242D` | 5 | `sub_620E242D` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2432` | 721 | `sub_620E2432` | **16 bpp YUV 双像素 → float4 RGBA 解码**（`0x620E21AB` 的逆运算）。带**区域缓存**：若 `(a2,a3)` 落在 `[4212..4220)×[4224..4228)` 之外，先调 `0x620E21AB` 冲掉脏行，再把缓存区收缩到单像素并读入该 dword。`v31[0]` 与 `v31[1]` 各拆出 `(Y,U)` 或 `(V,U)`（按 `[4244]/[4248]` 两个位偏移），减去 `16.0` / `128.0` 偏置后按 **BT.601 反矩阵**（`0.00456621=1/219`、`0.00625893`、`0.00153632`、`0.00318811`、`0.00791071`）还原 R/G/B，逐分量 clamp 到 `[0,1]`，alpha 写 1.0。每像素前进 16 B（即一次写两个 float4）。 | verified |
| `0x620E2703` | 28 | `sub_620E2703` | **`D3DFMT_A4R4G4B4`(26) 构造器**：16 bpp；虚表 `off_621129A8`，解码槽 `sub_620E11B4` 按 `R=(b1&0xF)/15`、`G=((b0>>4)&0xF)/15`、`B=(b0&0xF)/15`、`A=(w>>12)/15`（常量 `0.06666667 = 1/15`）。 | verified |
| `0x620E271F` | 28 | `sub_620E271F` | 同上，析构体 `sub_620E273B`。 | verified |
| `0x620E273B` | 5 | `sub_620E273B` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2740` | 28 | `sub_620E2740` | **`D3DFMT_R3G3B2`(27) 构造器**：**8 bpp**（`push 8`）；虚表 `off_621129B8`，解码槽 `sub_620E13CB` 按 `R=(b>>5)/7`、`G=((b>>2)&7)/7`、`B=(b&3)/3`（常量 `0.14285715=1/7`、`0.33333334=1/3`）—— 3-3-2 位宽与**不等分母**是决定性证据。 | verified |
| `0x620E275C` | 28 | `sub_620E275C` | 同上，析构体 `sub_620E2778`。 | verified |
| `0x620E2778` | 5 | `sub_620E2778` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E277D` | 28 | `sub_620E277D` | **`D3DFMT_A8`(28) 构造器**：8 bpp；虚表 `off_621129C8`，解码槽 `sub_620E146D` 把 RGB **三个分量全部写 0.0**，alpha = `b/255` —— 纯 alpha 通道格式。 | verified |
| `0x620E2799` | 28 | `sub_620E2799` | 同上，析构体 `sub_620E27B5`。 | verified |
| `0x620E27B5` | 5 | `sub_620E27B5` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E27BA` | 28 | `sub_620E27BA` | **`D3DFMT_A8R3G3B2`(29) 构造器**：16 bpp；虚表 `off_621129D8`，解码槽 `sub_620E14DF` 的低字节给 R3G3B2（同 27）、**高字节整字节当 alpha**（`*(v5-1)/255`）—— 正是 A8+R3G3B2 的拼装。 | verified |
| `0x620E27D6` | 28 | `sub_620E27D6` | 同上，析构体 `sub_620E27F2`。 | verified |
| `0x620E27F2` | 5 | `sub_620E27F2` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E27F7` | 28 | `sub_620E27F7` | **`D3DFMT_X4R4G4B4`(30) 构造器**：16 bpp；虚表 `off_621129E8`，解码槽 `sub_620E1591` 的 RGB 分解与 `A4R4G4B4` 相同，但 **alpha 恒 1.0**、忽略高 4 位 —— X4 语义。 | verified |
| `0x620E2813` | 28 | `sub_620E2813` | 同上，析构体 `sub_620E282F`。 | verified |
| `0x620E282F` | 5 | `sub_620E282F` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2834` | 141 | `sub_620E2834` | **读出，是像素数据线性缓冲→表面的拷贝**： | verified |
| `0x620E28C1` | 28 | `sub_620E28C1` | **10-10-10-2 打包格式（DX8 `31`）构造器**：32 bpp；虚表 `off_621129F8`，解码槽 `sub_620E1263` 把 `bit0-9` 写进 R、`bit10-19` 写进 G、`bit20-29` 写进 B（各 `/1023`，`0.00097751711`），alpha = `(w>>30)/3`（`0.33333334`）。**注意**：DX8 里 id 31 = `D3DFMT_A2B10G10R10`（R 在高位），而这里 R 取低位，位序与 `A2R10G10B10`(35) 一致 —— 要么是本库自造别名，要么是 D3DX8 的已知位序约定，**未定论**。 | verified |
| `0x620E28DD` | 28 | `sub_620E28DD` | 同上，析构体 `sub_620E28F9`。 | verified |
| `0x620E28F9` | 5 | `sub_620E28F9` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E28FE` | 111 | `sub_620E28FE` | **读出，与 L2 轮的 `0x620E2834`（`CopyLinearToSurface`）方向相反**： | verified |
| `0x620E296D` | 28 | `sub_620E296D` | **`D3DFMT_G16R16`(34) 构造器**：32 bpp；虚表 `off_62112A08`，解码槽 `sub_620E1339` 只读**两个** u16（`w&0xFFFF`、`w>>16`），各 `/65535`（`0.000015259022`）写进 R、G，B 写 &#8203;`1.0`… 实测是 **B=1.0、A=1.0**（`*(a4-2)=1.0`）—— 双通道灰度格式，第三/第四分量退化为 1.0。 | verified |
| `0x620E2989` | 28 | `sub_620E2989` | 同上，析构体 `sub_620E29A5`。 | verified |
| `0x620E29A5` | 5 | `sub_620E29A5` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E29AA` | 498 | `sub_620E29AA` | **DXT1-5 压缩格式公共基类构造**（`0x620E336F/33A8/33E1/341A/3453` 五个 DXT 派生类的唯一父构造）。`sub_620DEC41(this, a2, 0, 1)` 建基类、虚表改 `off_62112894`。把 `a2+24` / `a2+28` 两个枚举（1/2/其它）映射成 `[4216]` / `[4220]` = `0/1/3`，并由「两者是否都=3」算出 `[4212]`（是否需要上下翻转）。**核心是一张格式→(块字节数, 行算子) 表**：`DXT1`→`[4224]=8`、`[4232]=0x620EC143`、`[4228]=0x620EBE46`；`DXT2/3/4/5`→`[4224]=16`，各自一对 `0x620EC707/0x620EC6C1`、`0x620EC15B/0x620EBF84`、`0x620EC73B/0x620EC6E4`、`0x620EC26F/0x620EC007`。最后按块粒度（4 对齐）初始化块网格：`[4236]/[4240]/[4244]/[4248]/[4252]/[4256]/[4260]/[4264]/[4268]`，块表指针 `[4280]/[4284]/[4288]` 全清零。**`[4224]` 是块字节数（DXT1=8，其余=16），`[4228]/[4232]` 是块解压/压缩函数指针** —— 这是整批最有移植价值的映射表。 | verified |
| `0x620E2B9C` | 28 | `sub_620E2B9C` | **`D3DFMT_A8P8`(40) 构造器**：16 bpp；虚表 `off_62112A18`，解码槽 `sub_620E1630` 用 `v4[0]` 当**调色板索引**（`this[4*idx+12]` 取 4 个 float，即 `0x620DEC41` 建的 256×float4 表），`v4[1]` 当 alpha（`/255`）—— alpha + 8 位索引。 | verified |
| `0x620E2BB8` | 28 | `sub_620E2BB8` | 同上，析构体 `sub_620E2BD4`。 | verified |
| `0x620E2BD4` | 5 | `sub_620E2BD4` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2BD9` | 28 | `sub_620E2BD9` | **`D3DFMT_P8`(41) 构造器**：8 bpp；虚表 `off_62112A28`，解码槽 `sub_620E16B7` 纯查表（索引 = 单字节，4 个 float 全从调色板取，连 alpha 也来自调色板）。 | verified |
| `0x620E2BF5` | 28 | `sub_620E2BF5` | 同上，析构体 `sub_620E2C11`。 | verified |
| `0x620E2C11` | 5 | `sub_620E2C11` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2C16` | 28 | `sub_620E2C16` | **`D3DFMT_L8`(50) 构造器**：8 bpp；虚表 `off_62112A38`，解码槽 `sub_620E171B` 把单字节 `/255` **复制到 R、G、B 三轴**，alpha 1.0 —— 亮度格式。 | verified |
| `0x620E2C32` | 28 | `sub_620E2C32` | 同上，析构体 `sub_620E2C4E`。 | verified |
| `0x620E2C4E` | 5 | `sub_620E2C4E` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2C53` | 28 | `sub_620E2C53` | **`D3DFMT_A8L8`(51) 构造器**：16 bpp；虚表 `off_62112A48`，解码槽 `sub_620E1789` 把低字节 `/255` 复制到 RGB，**高字节（`*(v5-1)`）当 alpha**。 | verified |
| `0x620E2C6F` | 28 | `sub_620E2C6F` | 同上，但析构体是**纯跳板** `jmp sub_620DE765`（我已在批次 `2616244afa59` | verified |
| `0x620E2C8B` | 28 | `sub_620E2C8B` | 同上，析构体 `sub_620E2CA7`。 | verified |
| `0x620E2CA7` | 5 | `sub_620E2CA7` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2CAC` | 28 | `sub_620E2CAC` | **`D3DFMT_A4L4`(52) 构造器**：8 bpp；虚表 `off_62112A58`，解码槽 `sub_620E1812` 把 `b&0xF` `/15` 复制到 RGB，`b>>4` `/15` 当 alpha（`0.06666667 = 1/15`）。 | verified |
| `0x620E2CC8` | 28 | `sub_620E2CC8` | 同上，析构体 `sub_620E2CE4`。 | verified |
| `0x620E2CE4` | 5 | `sub_620E2CE4` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2CE9` | 257 | `sub_620E2CE9` | 单参方法，无下游调用（纯内部计算）。 | verified |
| `0x620E2DEA` | 28 | `sub_620E2DEA` | **`D3DFMT_V8U8`(60) 构造器**：16 bpp、**2 通道**（`push 2`）；虚表 `off_62112A68`，解码槽 `sub_620E189B` 把两个**有符号**字节各 `/128`（`0.0078125`）写进 R、G，**B 恒 0.0**、alpha 1.0 —— 有符号法线贴图格式。 | verified |
| `0x620E2E06` | 28 | `sub_620E2E06` | 标量删除析构器，真析构 `sub_620E2E22`。**完整读出。** | verified |
| `0x620E2E22` | 5 | `sub_620E2E22` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2E27` | 28 | `sub_620E2E27` | **`D3DFMT_L6V5U5`(61) 构造器**：16 bpp、2 通道；虚表 `off_62112A78`，解码槽 `sub_620E191D` 把 `bit10-15` `/63`（`0.015873017`）当亮度 R，`bit5-9`、`bit0-4` 经 `(char)(8*x)>>3` 做**符号扩展**后 `/16`（`0.0625`）当 G、B，B 通道…实际写入顺序为 `a4[0]=L`、`a4[1]=V`、`a4[2]=0`、alpha=U。6-5-5 分片与有符号扩展是决定性证据。 | verified |
| `0x620E2E43` | 28 | `sub_620E2E43` | 同形态，真析构 `sub_620E2E5F`。 | verified |
| `0x620E2E5F` | 5 | `sub_620E2E5F` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2E64` | 28 | `sub_620E2E64` | **`D3DFMT_X8L8V8U8`(62) 构造器**：32 bpp、2 通道；虚表 `off_62112A88`，解码槽 `sub_620E19CE` 读 4 字节：`v4[0]`、`v4[1]` 各 `/128` 写 R、G，B 恒 0，**第 4 字节（`*(v4-2)`）当 alpha `/255`** —— 即 X8 被当成 alpha 保留。 | verified |
| `0x620E2E80` | 28 | `sub_620E2E80` | 同形态，真析构 `sub_620E2E9C`。 | verified |
| `0x620E2E9C` | 5 | `sub_620E2E9C` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2EA1` | 28 | `sub_620E2EA1` | **`D3DFMT_Q8W8V8U8`(63) 构造器**：32 bpp、**3 通道**（`push 3`）；虚表 `off_62112A98`，解码槽 `sub_620E1A5F` 把 4 个**有符号**字节各 `/128` 依次写 R、G、B、A —— 唯一一个 alpha 也参与有符号编码的格式（Q 分量）。 | verified |
| `0x620E2EBD` | 28 | `sub_620E2EBD` | 同形态，真析构 `sub_620E2ED9`。 | verified |
| `0x620E2ED9` | 5 | `sub_620E2ED9` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2EDE` | 28 | `sub_620E2EDE` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E2EFA` | 28 | `sub_620E2EFA` | 同形态，真析构 `sub_620E2F16`。 | verified |
| `0x620E2F16` | 5 | `sub_620E2F16` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2F1B` | 28 | `sub_620E2F1B` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E2F37` | 28 | `sub_620E2F37` | 同形态，真析构 `sub_620E2F53`。 | verified |
| `0x620E2F53` | 5 | `sub_620E2F53` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2F58` | 28 | `sub_620E2F58` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E2F74` | 28 | `sub_620E2F74` | 同形态，真析构 `sub_620E2F90`。 | verified |
| `0x620E2F90` | 5 | `sub_620E2F90` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2F95` | 28 | `sub_620E2F95` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E2FB1` | 28 | `sub_620E2FB1` | 同形态，真析构 `sub_620E2FCD`。 | verified |
| `0x620E2FCD` | 5 | `sub_620E2FCD` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E2FD2` | 28 | `sub_620E2FD2` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E2FEE` | 28 | `sub_620E2FEE` | 同形态，真析构 `sub_620E300A`。 | verified |
| `0x620E300A` | 5 | `sub_620E300A` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E300F` | 681 | `sub_620E300F` | 4 参 `(this, a2, a3, float *a4)`，`Alloc` 临时表 + `sub_620AC430`（锁）+ `sub_620DEBFF`， | verified |
| `0x620E32B8` | 28 | `sub_620E32B8` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E32D4` | 28 | `sub_620E32D4` | 同形态，真析构 `sub_620E32F0`。 | verified |
| `0x620E32F0` | 5 | `sub_620E32F0` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E32F5` | 28 | `sub_620E32F5` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E3311` | 28 | `sub_620E3311` | 同形态，真析构 `sub_620E332D`。 | verified |
| `0x620E332D` | 5 | `sub_620E332D` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E3332` | 28 | `sub_620E3332` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620E334E` | 28 | `sub_620E334E` | 同形态，真析构 `sub_620E336A`。 | verified |
| `0x620E336A` | 5 | `sub_620E336A` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E336F` | 24 | `sub_620E336F` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E3387` | 28 | `sub_620E3387` | `sub_620E33A3(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E33A3` | 5 | `sub_620E33A3` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E33A8` | 24 | `sub_620E33A8` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E33C0` | 28 | `sub_620E33C0` | `sub_620E33DC(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E33DC` | 5 | `sub_620E33DC` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E33E1` | 24 | `sub_620E33E1` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E33F9` | 28 | `sub_620E33F9` | `sub_620E3415(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E3415` | 5 | `sub_620E3415` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E341A` | 24 | `sub_620E341A` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E3432` | 28 | `sub_620E3432` | `sub_620E344E(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E344E` | 5 | `sub_620E344E` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E3453` | 24 | `sub_620E3453` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E346B` | 28 | `sub_620E346B` | `sub_620E3487(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E3487` | 5 | `sub_620E3487` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E348C` | 73 | `sub_620E348C` | [库] CRT/STL 运行库代码（73B） | library |
| `0x620E34D5` | 24 | `sub_620E34D5` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E34ED` | 24 | `sub_620E34ED` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E3505` | 1824 | `sub_620E3505` | [库] CRT/STL 运行库代码（1824B） | library |
| `0x620E3C7D` | 28 | `sub_620E3C7D` | `sub_620E3C99(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E3C99` | 5 | `sub_620E3C99` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E3C9E` | 28 | `sub_620E3C9E` | `sub_620E3CBA(this)` + `a2&1` 则 `CRT_Delete`。 | verified |
| `0x620E3CBA` | 5 | `sub_620E3CBA` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620E3CBF` | 18 | `sub_620E3CBF` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620E3CD1` | 272 | `sub_620E3CD1` | [库] CRT/STL 运行库代码（272B） | library |
| `0x620E3DE1` | 202 | `sub_620E3DE1` | [库] CRT/STL 运行库代码（202B） | library |
| `0x620E3EEC` | 11 | `sub_620E3EEC` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620E3EF7` | 13 | `unknown_libname_26` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620E3F04` | 14 | `??1InitialThreadParam@UMSFreeVirtualProcessorRoot@details@Concurrency@@QAE@XZ` | [库] InitialThreadParam::InitialThreadParam 析构 | library |
| `0x620E3F12` | 31 | `sub_620E3F12` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620E3F31` | 142 | `sub_620E3F31` | [库] CRT/STL 运行库代码（142B） | library |
| `0x620E3FBF` | 92 | `sub_620E3FBF` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620E401B` | 37 | `sub_620E401B` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620E4040` | 153 | `sub_620E4040` | [库] CRT/STL 运行库代码（153B） | library |
| `0x620E40D9` | 56 | `sub_620E40D9` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620E4111` | 165 | `sub_620E4111` | [库] CRT/STL 运行库代码（165B） | library |
| `0x620E41B6` | 180 | `sub_620E41B6` | [库] CRT/STL 运行库代码（180B） | library |
| `0x620E426A` | 221 | `sub_620E426A` | [库] CRT/STL 运行库代码（221B） | library |
| `0x620E4372` | 42 | `sub_620E4372` | [库] CRT/STL 运行库代码（42B） | library |
| `0x620E439C` | 261 | `sub_620E439C` | [库] CRT/STL 运行库代码（261B） | library |
| `0x620E4553` | 249 | `sub_620E4553` | [库] CRT/STL 运行库代码（249B） | library |
| `0x620E464C` | 212 | `sub_620E464C` | [库] CRT/STL 运行库代码（212B） | library |
| `0x620E4760` | 32 | `sub_620E4760` | [库] CRT/STL 运行库代码（32B） | library |
| `0x620E4798` | 18 | `sub_620E4798` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620E47AA` | 3 | `sub_620E47AA` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620E47AD` | 278 | `sub_620E47AD` | [库] CRT/STL 运行库代码（278B） | library |
| `0x620E48C3` | 3 | `sub_620E48C3` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620E48C6` | 126 | `sub_620E48C6` | [库] CRT/STL 运行库代码（126B） | library |
| `0x620E4944` | 132 | `sub_620E4944` | [库] CRT/STL 运行库代码（132B） | library |
| `0x620E49C8` | 292 | `sub_620E49C8` | [库] CRT/STL 运行库代码（292B） | library |
| `0x620E4AEC` | 300 | `sub_620E4AEC` | [库] CRT/STL 运行库代码（300B） | library |
| `0x620E4C18` | 367 | `sub_620E4C18` | [库] CRT/STL 运行库代码（367B） | library |
| `0x620E4D87` | 353 | `sub_620E4D87` | `__cdecl f(顶点索引表 a1, 槽位 a2, WORD 属性 a3, float* 法线 a4, void** 顶点池 a5, uint* 计数 a6, int* out a7)`。以 68 B/项（17 dword）的顶点记录为单位做**焊接（weld）**：取 `a1[a2]` 作为链头，沿 `+52`（`v9[17*i+13]`）遍历同链记录；首记录未初始化（`+60==0`）则直接填 `+58`=属性、`+36..44`=法线；否则按「属性不同、或属性+法线三分量都不等」继续找，找到则 `++count(+60)`、把法线**累加**进 `+36..44`；找不到则 `qmemcpy` 复制一份 68 B 模板、`HIWORD(+58)=a3`、`LOWORD(+60)=1`，经 `sub_620E49C8` 追加到池，并把旧链尾的 `+52` 指向新项。失败返回 `0x8007000E`。 | verified |
| `0x620E4EE8` | 200 | `sub_620E4EE8` | `__cdecl int f(int* out, int n)`。`sub_6209E7B0(32*n)` 分配后用 `sub_620AC430(ptr, 32, n, sub_620E48C3)` 批量构造 n 个 32 B 元素；随后逐项置 `[0]=-1`、`[1]=-1`、`+20/+24/+28=0.0`、`+12/+16=0.0`、`+8` 的 bit0/bit1 清零（ASM 侧确认是 `shl eax,5` = ×32，且带 `__EH_prolog` SEH 帧）。失败返回 `0x8007000E`，并写 `*out=0`。 | verified |
| `0x620E4FB0` | 2110 | `sub_620E4FB0` | 本批最大函数。输入为「顶点属性表 `a1`（44 B/项）+ 顶点缓冲 `*a3`（68 B/项）+ 三角面表 `a5`（16 WORD/项）+ 权重表 `a7`」，输出为 `*a13`（网格对象）与可选 `*a14`（邻接缓冲）。流程：① `sub_620AB7C0`×2 + `sub_620AB986` 建「顶点元素描述」表；② 扫描 `a1` 的 `+12` bit3，若有任意顶点置位则逐三角用 `sub_620E4D87` **焊接 3 个角**（法线由 `(v20-v21)×(v20-v22)` 归一化算出）；③ 对 `+12` bit0 的顶点用 `sub_620E4AEC` 处理；④ 清所有顶点 `+56`；⑤ 遍历面表，用 `sub_620E4372`（取属性）/`sub_620E4C18`（写回）合并；⑥ `a2>=0xFFFF || a4>=0xFFFF` 时 `a10 |= 1`（**切 32 位索引**，与 B006-mesh 批的 `sub_620BD117` options bit0 约定一致）；⑦ 剔除退化三角（三索引有任意相等 → 全置 -1）并计数 `v125`；⑧ `sub_620BD117(v125, a4, options, fvf, ..., &v127)` 建网格对象，`vtbl+56` 取顶点缓冲、`vtbl+64` 取索引缓冲、`vtbl+88` 取属性缓冲、`vtbl+92/+68/+60` 依次 Release，`vtbl+76`（带权重）或 `vtbl+84`（不带）算邻接，最后 `vtbl+8` 销毁。 | verified |
| `0x620E580C` | 110 | `sub_620E580C` | `__thiscall`。`{ptr(+0), count(+4), cap(+8), err(+12), total(+16)}` 结构上的**动态数组 push**：`count == cap` 时 `sub_6209E7B0(4*cap+64)` 重分配（**增长 16 个元素**）、`qmemcpy` 搬旧数据、`sub_620E820` 释放旧块、`cap += 16`；然后 `ptr[count++] = a2`。分配失败写 `err = 0x8007000E` 并返回该码。 | verified |
| `0x620E58B6` | 19 | `sub_620E58B6` | `__thiscall`，把 `this[0..4]`（5 个 dword = 20 B）全清 0，返回 `this`。即上述诊断数组结构体的**默认构造/清零**。 | verified |
| `0x620E58C9` | 49 | `sub_620E58C9` | `__thiscall`。若 `ptr` 非空，对 `count` 个元素逐个 `if (elem) sub_6209E820(elem)`（**逐个释放元素**），最后释放 `ptr` 自身。即上面结构体的析构 —— 由此可确认元素确实是**各自独立分配的指针**。 | verified |
| `0x620E58FA` | 179 | `sub_620E58FA` | `__thiscall int f(this, const char* s)`。与 `0x620E580C` 共用同一段扩容逻辑，然后把 `s` **strdup**（`strlen`+`malloc(len+1)`+`qmemcpy`+补 `\0`）后压入数组，并把 `strlen` 累加到 `this+16`（`total_chars`）。`s == NULL` 时压入 0 且不加长度。 | verified |
| `0x620E59E9` | 232 | `sub_620E59E9` | `f(this@ecx, x@edi, _DWORD* out)`。若 `count == 0` 直接返回 0 并把 `*out=0`；否则 `sub_6209E7B0(0x10)` 分配 16 B 写入器、`sub_620D2FAA` 构造（vtbl = `off_62111710`），调 `vtbl+24(size = count + total_chars + 1)` 预留、`vtbl+12()` 取写入指针，然后**逐字符串拷贝并在每个后面补 `'\n'(10)`**，末尾补 `\0`，把对象经 `*out` 交出。预留失败或 `vtbl+24` 失败则 `vtbl+20(obj,1)` 销毁并返回失败码。 | verified |
| `0x620E5AD1` | 192 | `sub_620E5AD1` | `jpeg_CreateDecompress(cinfo, version, structsize)`。`a2 != 61` → `err->msg_code=10`(BAD_LIB_VERSION) 经 `(*err->error_exit)` 报；`a3 != 424` → `msg_code=19`(BAD_STRUCT_SIZE) 报。然后 `memset(cinfo, 0, 0x1A8)` 后回填 `err`，置 `+12 = 1`（`is_decompressor`），调 `sub_620EE0D4`（初始化内存池）、清 `+8/+20/+144/+148/+152/+156` 与 `+176..191` 的 4 组字段、`sub_620E794B`（`jinit_marker_reader`）、`sub_620ED71E`（`jinit_...`），若 `byte_62120F48 == 2` 则 `sub_620ED214()` 填它（**一次性 CPU/能力探测**），最后 `+16 = 200`（`DSTATE_START`）。 | verified |
| `0x620E5B91` | 5 | `sub_620E5B91` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620E5B96` | 5 | `sub_620E5B96` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620E5BF8` | 371 | `sub_620E5BF8` | `reset_decompressor(cinfo)`。按 `+32`（`jpeg_color_space`）分派：`case 1`（GRAYSCALE）→ `+36=+40=1`；`case 3`（YCbCr）→ 若 `saw_JFIF_marker(+256)` 则 `out_color_space=3`；否则若 `saw_Adobe_marker(+262)`，`Adobe_transform(+263)==0` → `out=2`(RGB)、`==1` → `out=3`、其它 → `msg 110` 报错；无 JFIF 无 Adobe 时**嗅探 `+196`(comp_info) 的三个 component_id**：`(1,2,3)` 或 `(82,71,66)`=`'RGB'` 判 YCbCr/RGB，否则 `msg 107` 报「无法推断颜色空间」。`case 4`(CMYK) 同理按 Adobe marker 定 `Adobe_transform==2`。最后统一重置一串默认参数：`+64/+65=0`、`+56 = 1.0`（double，`output_gamma` 一类）、`+68=0`、`+74=0`、`+116=0`、`+88/89/90=0`、`+44=+48=1`、`+72=+73=1`、`+76=2`、`+80=1`、`+84=256`。 | verified |
| `0x620E5D6B` | 154 | `sub_620E5D6B` | `jpeg_start_decompress` 的状态机主干。`+16` 为 `200` → 调 `marker->[1]`（`read_markers`，`a1[99]+4`）与 `inputctl`/`+8` 的 `(+5)[2]`（进度回调），置 `201`；为 `201` → 无事；为 `202` → 直接返回 1；其它 → 若在 `203..208` 或 `210` 则把工作交给 `marker->[0]`（`a1[99]`），否则 `msg 18`(BAD_STATE) 报错。之后调用 `a1[99]` 一遍，返回 1 时调 `0x620E5BF8` 并置 `+16=202`。 | verified |
| `0x620E5E75` | 167 | `sub_620E5E75` | 状态必须为 `205/206`（若 `+64==0`）或 `207`，否则 `msg 18`。当 `output_scanline(+120) < output_width(+96)` 时先 `msg 66` 报「未读完」；随后 `main->finish_output_pass`（`(*((int*)+380)+4)`），置 `+16=210`。然后循环：若 `inputctl->eoi_reached(+17)` 则 `coef->decompress_data`（`(*(+20)+24)`）→ `0x620EE188` 收尾并返回 1；否则 `(*inputctl)()`（`consume_markers`）继续。返回 0 表示还需更多数据。 | verified |
| `0x620E5F1C` | 99 | `sub_620E5F1C` | `f(cinfo, char require_image)`。状态不在 `200/201` 就 `msg 18`；调 `0x620E5D6B`，返回 1 直接往上抛，返回 2 时（`require_image` 为真先 `msg 50` 报「输入为空」）调 `0x620EE188` 收尾并返回 2。 | verified |
| `0x620E5F7F` | 169 | `sub_620E5F7F` | 状态置 `204`(PRESCAN) 时先 `(*main_prepare)()` 并把 `output_scanline` 清 0。主循环：`main->(+8)` 为真（还有 pass）时，先用 `finish_output_pass` + 再次 `prepare_for_output_pass`，`+120` 清 0；然后 `if (progress(+8)) { progress->(+4)=cur; progress->(+8)=output_width; (*progress)(); }`，再 `coef->decompress_data(this, 0, &+120, 0)`；若 `+120` 没变则返回 0（**需要更多输入**）；否则若 `output_scanline >= output_width` 则再做一轮 pass 收尾。无 pass 时置 `+16 = 205 + (BYTE(+65) != 0)`（即 `205` 或 `206`），返回 1。 | verified |
| `0x620E6028` | 132 | `sub_620E6028` | `f(cinfo, buf, max_lines)`。状态必须 `205`，否则 `msg 18`。若 `output_scanline >= output_width` 则 `msg 119`(TOO_MUCH_DATA 一类) 报错返回 0。否则若 `progress` 存在则刷新进度；调 `coef->decompress_data(this, buf, &lines, max_lines)`（`v3[96]` = `+384` 槽 = coef 控制器），`output_scanline += lines`，返回实际行数。 | verified |
| `0x620E6220` | 193 | `sub_620E6220` | 状态 `202`(READY) 时：先 `0x620EE82A`（把该 init 的模块都 init 掉），若 `+64`（`need_...`）置 `+16=207` 返回 1；否则置 `203`(READING)。然后 `203` → 若 `inputctl->has_multiple_scans(+16)` 为假则 `+132 = +124` 后转 `0x620E5F7F`；为真则循环：`progress->()`、`(*inputctl)()`（`consume_markers`）返回 0 就返回 0，返回 2 就 `+132=+124` 转 `0x620E5F7F`，返回 `1/3` 则推进 `progress->+4` 并按 `+280` 扩容。`204` 直接转 `0x620E5F7F`；其它状态 `msg 18`。 | verified |
| `0x620E62E1` | 142 | `sub_620E62E1` | `msg 101` 打点后，若 `marker->+80`（`saw_SOI`）为真再 `msg 60`。然后 16 次的循环把 `(BYTE*)(a1+218)` 三列（`-16`、`0`、`+16`）分别置 `0`、`1`、`5`（**这是 16 张量化表的 `sent_table`/`quantval` 一类的三列**）。随后清 `+252`、`+36`、`+264`、`+256`、`+257`、`+262`、`+263`，`+258`/`+260` 两个 WORD 置 1，最后 `marker->+80 = 1`（`saw_SOI`）。返回 1。 | verified |
| `0x620E636F` | 763 | `sub_620E636F` | `get_sof(is_prog@cl, cinfo@esi, is_arith)`。开头把 `is_prog` 存 `+200`、`is_arith` 存 `+201`；用 `src->fill_input_buffer`（`v3[3]`）逐字节读：长度 hi/lo（`v40`/`v41`）、`data_precision`（`+192`）、`image_height`（`+28`，两字节累加）、`image_width`（`+24`）、`num_components`（`+32`）。校验 `v41-8 == 3*num_components`（否则 `msg 9`）、三者非零（`msg 31`）、precision 等（`msg 57`）。`comp_info(+196)` 未分配则按 `84 * num_components` 分配。然后对每个 component 读 3 字节：`component_id`、`(byte>>4)&0xF`=h 采样、`byte&0xF`=v 采样，写入 84 B 记录（`+4`=index，`+0`=id，`+8`=h，`+12`=v，`+16`=quant_tbl_no），并用 `msg 99`/`msg 100` 逐项打点。收尾 `marker->saw_SOF(+81) = 1`。 | verified |
| `0x620E666A` | 690 | `sub_620E666A` | `get_sos(cinfo@esi)`。若 `marker->saw_SOF(+81)` 为假先 `msg 61` 报错。读 `Ns`（`v6`），校验 `2*Ns+6 == 长度`、`1 <= Ns <= 4`（否则 `msg 9`），`msg 102` 打点并把 `Ns` 存 `+288`(a1[72])。对每个 scan component 读 `component_id` + `table_selectors`（DC 表号/AC 表号），在 `comp_info` 的 `num_components` 项里线性查到 `component_id` 匹配项，把指针存 `a1[73+i]`，并把两个 4 bit 表号写进该 comp 的 `+20`/`+24`（`msg 103`）。最后读 `Ss`、`Se`、`Ah/Al` 三分量进 `+360/+364/+368/+372`，`msg 104`。置 `marker->+84 = 0`（**`next_restart_num` 归零**），`++a1[31]`（`input_scan_number`）。 | verified |
| `0x620E691C` | 572 | `sub_620E691C` | 读长度后若 `< 14` 报 `msg 76`(BAD_LENGTH)；否则读 14 字节到栈数组 `v19[5]`+相邻标量，先校验前 5 字节 `== 'J','F','I','F',0`（`74/70/73/70/0`）。命中后：`v20`(version major) 必须 `== 1`，`v21`(minor) `> 2` 报 `msg 88`；否则报 `msg 115`。然后 `saw_JFIF_marker(+256)=1`、`+257 = v22`（density_unit），`+258 = v23<<8 | v24`（Xdensity，**大端**）、`+260 = v25<<8 | v26`（Ydensity），`msg 86` 回显，`v27` 为 thumbnail 尺寸时再 `msg 89`；若 `剩余长度 != 3*thumb_w*thumb_h` 则 `msg 87`。不匹配则 `msg 76` 并把 14 字节塞回输入（`src->skip_input_data` 的负数用法）。 | verified |
| `0x620E6B58` | 378 | `sub_620E6B58` | 长度 `< 12` → `msg 77`(BAD_LENGTH)。读 12 字节，校验前 5 字节 `== 'A','d','o','b','e'`（`65/100/111/98/101`）。命中后把 `v17[5..6]` 解释为 `version + (v17[5]<<8)`、`v17[7..8]`、`v17[9..10]` 三个大端 WORD 写入 `err->msg_parm` 并 `msg 75` 回显，然后 `+262 = 1`（`saw_Adobe_marker`）、`+263 = v18`（`Adobe_transform`）。不匹配则 `msg 77` 并把 12 字节退回。 | verified |
| `0x620E6CD2` | 343 | `sub_620E6CD2` | 读长度，`len-2` 为剩余字节；循环每次读 2 字节：`index`（`v12`，`>=32` 报 `msg 26`）与 `value`（`v11`，高低 4 bit 各一）。`index < 16` 时同时写 DC 表 `a1[index+202] = value&0xF` 与 AC 表 `a1[index+218] = value>>4`，且 `(value&0xF) > (value>>4)` 报 `msg 27`（**DC 上限不得小于 AC 上限**）；`index >= 16` 时只写 `a1[index+218] = value`。每次 `msg 78` 打点。 | verified |
| `0x620E6E29` | 660 | `sub_620E6E29` | 读长度后循环：读 `TcTh`（高 4 bit = 表类 DC/AC，低 4 bit = 表号，`v23`），`msg 79` 打点；再读 **16 个 code-length 计数**（`while (v31 <= 16)`，同时 `v30 += count` 求符号总数）；`msg 85` 把 16 个计数分两批（各 8 个 dword）回显；校验 `v30 > 256 || v30 > v32`（剩余字节不足）报 `msg 28`；再读 `v30` 个符号字节进栈上 `v22[256]`。表指针选 `(v23 & 0x10) ? &a1[v23+28] : &a1[v23+40]`（**DC 表数组 / AC 表数组**），为空则 `sub_620EE1E1` 分配，把 4 个 dword（两个计数包）+ 256 字节符号表写入，`v17 -= 16` 后 `>= 4` 报 `msg 29`。 | verified |
| `0x620E70BD` | 553 | `sub_620E70BD` | 读长度后循环读 `PqTq`（`v6`）：表号 `= v6 & 0xF`（`>= 4` 报 `msg 30`），精度高位 `v17 = v6 >> 4`（`msg 80` 打点）。表指针 `&a1[v9+36]`（4 张量化表），空则 `sub_620EE1C5` 分配。**关键**：用 `dword_621147A0` 起、到 `dword_621148A0` 止的 64 项下标表，把读入的值写进 `*(WORD*)(tbl + 2*natural_order[i]) = value` —— 即**按 zigzag 顺序读、按自然行序存**；`v17 != 0` 时每项读 2 字节（16 位精度），否则 1 字节。随后若 `num_components(+32) >= 2` 用 `msg 92` 把 64 个值分 8 批 × 8 个 dword 全部回显（8×8=64）。每张表消耗 `65` 字节（`v27 -= 65`），16 位时再减 `64`。 | verified |
| `0x620E72E6` | 215 | `sub_620E72E6` | 读长度，**必须等于 4**（否则 `msg 9`）；再读 2 字节拼成 `restart_interval`（`v17 = hi<<8 | lo`），`msg 81` 打点回显，写 `+252 = restart_interval`。 | verified |
| `0x620E73BD` | 156 | `sub_620E73BD` | 读 2 字节长度（`v8`），`msg 90` 回显「当前 marker（`a1[94]`）+ 长度」，然后调 `src->skip_input_data(this, v8 - 2)` 跳过剩余数据。**这是 marker 处理器表中 16 个 APPn 槽位 + COM 槽位的默认实现**。 | verified |
| `0x620E7459` | 215 | `sub_620E7459` | 逐字节扫描直到非 `0xFF`：跳过 `0xFF` 填充字节（每个 `0xFF` 之后若仍是 `0xFF` 就继续）；遇到 `0x00`（字节填充 / stuffed zero）时把 `marker->discarded_bytes(+88) += 2` 并续扫；拿到真 marker 后若 `discarded_bytes` 非零则 `msg 112` 报「数据丢失」并把计数清 0。结果写 `a1[94]`（`unread_marker`）。取字节失败返回 0。 | verified |
| `0x620E7530` | 151 | `sub_620E7530` | 读头两个字节，若 `!= (0xFF, 0xD8)`（SOI）则 `msg 52`(NOT_JPEG_FILE) 报错；把第二个字节存 `a1[94]`。**只用于流最开始那一次**。 | verified |
| `0x620E75C7` | 493 | `sub_620E75C7` | **marker 分派主循环**：`unread_marker(a1[94])` 为 0 时先按 `marker->saw_SOI(+80)` 选 `0x620E7459`（next_marker）或 `0x620E7530`（first_marker）。然后按 marker 码分派： | verified |
| `0x620E77B4` | 126 | `sub_620E77B4` | `unread_marker` 为 0 则 `0x620E7459`。若 `unread_marker == marker->next_restart_num(+84) + 208`（即 `0xD0+n` 命中预期序号）则 `msg 97` 打点、`next_restart_num = (n+1) & 7`、清 `unread_marker`，返回 1；否则把决定权交给 `src->resync_to_restart`（`(*(a1[5]+20))(a1, next_restart_num)`），成功则同样 `next_restart_num = (n+1) & 7`，返回 1。 | verified |
| `0x620E7832` | 239 | `sub_620E7832` | `jpeg_resync_to_restart(cinfo, desired_marker)`。`marker = a1[94]`，先 `msg 117` 报「RST 不匹配」。动作码判定：`marker < 192` → 2；`192..207` 或 `>215` → 3；`208..215` 且 `marker == ((desired+1)&7)+208` 或 `((desired+2)&7)+208` → 3；`== ((desired-1)&7)+208` 或 `((desired-2)&7)+208` → 2；其余 → 1（**正好是下一个 RSTn，可以恢复**）。`msg 96` 回显 `(marker, action)`。`action==1` 时清 `a1[94]` 返回 1；`action==2` 时 `next_marker` 继续；`action==3` 直接返回 1（由上层当致命错误处理）。 | verified |
| `0x620E7921` | 42 | `sub_620E7921` | `__cdecl int f(cinfo)`。清 `a1[49]`、`a1[31]`、`a1[94]`，把 `marker->+80=0`、`marker->+81=0`、`marker->discarded_bytes(+88)=0`，返回 `marker` 指针。**是 `0x620E794B` 与 `0x620E5AD1` 链上的收尾重置**。 | verified |
| `0x620E794B` | 125 | `sub_620E794B` | `a1[100] = (*mem->alloc_small)(this, 0, 92)`（`push 5Ch`），然后安装：`[0]=0x620E7921`、`[+4]=0x620E75C7`、`[+8]=0x620E77B4`、`[+12]=0x620E73BD`；循环 `eax=0x10..0x50`（**16 个 APPn 槽 + COM 槽全部先填 `0x620E73BD`=skip_variable**）；随后覆盖 `[16]=0x620E691C`（`process_APPn[0]`=JFIF）、`[72]=0x620E6B58`（`process_APPn[14]`=Adobe）。最后调 `0x620E7921` 初始化。 | verified |
| `0x620E79C8` | 26 | `sub_620E79C8` | `__noreturn`。调 `(*err->output_message)(cinfo)`（`(*(*a1+8))(a1)`）→ `sub_620EE1AA(a1)`（内存池/内部状态释放）→ `exit(1)`。**这是 libjpeg 的致命错误出口**。 | verified |
| `0x620E79E3` | 29 | `sub_620E79E3` | 栈上开 `_BYTE v2[200]`（= `JMSG_LENGTH_MAX`），调 `(*err->format_message)(cinfo, v2)`（`(*(*a1+12))(a1, v2)`）把格式化结果吐到缓冲区。**只格式化、不输出** —— 真正的落盘/打印由外层 `format_message` 之后的调用方决定；这里正是 libjpeg 里 `jpeg_std_error` 默认 `output_message` 的形态（本文件不假设 fprintf 目标）。 | verified |
| `0x620E7A00` | 49 | `sub_620E7A00` | `emit_message(cinfo, msg_level)`。`msg_level >= 0` 时若 `err->num_msgs(+104) >= msg_level` 则转 `output_message`（`(*(*a1+8))`）；`msg_level < 0` 时（trace 消息）仅当 `err->trace_level(+108) != 0` 且 `num_msgs(+104) < 3` 才输出，并且**总是** `++err->trace_level(+108)`。 | verified |
| `0x620E7A31` | 151 | `sub_620E7A31` | `format_message(cinfo, char* buf)`。取 `msg_code = err->+20`：在 `1..num_msgs(+116)` 区间内则从 `err->msg_table[msg_code]` 取文本；在 `first_addon..last_addon` 区间（`err->+120/+124/+128`）内则从 addon 表取；越界则退化到 `msg_table[0]`（`= "Bogus message code %d"`）并把 `msg_code` 存 `err->+24`。然后扫描文本判断是否含 `%s`：有则 `sprintf(buf, text, &err->+24)`（把参数区当字符串传），无则 `sprintf(buf, text, err->+24..+52 共 10 个 dword)`。 | verified |
| `0x620E7AC8` | 17 | `sub_620E7AC8` | `err->trace_level(+108) = 0`、`err->msg_code(+20) = 0`，返回 `err`。**所有字段复位到「干净」状态**。 | verified |
| `0x620E7AD9` | 76 | `sub_620E7AD9` | 往传入的 `jpeg_error_mgr` 里写 5 个函数指针：`[0]=error_exit(0x620E79C8)`、`[1]=emit_message(0x620E7A00)`、`[2]=output_message(0x620E79E3)`、`[3]=format_message(0x620E7A31)`、`[4]=reset_error_mgr(0x620E7AC8)`；清 `+104/+108/+20`；`msg_table(+112) = off_62112BF0`、`num_msgs(+116) = 119`、`first_addon(+120)/last_addon(+124)/addon_table(+128) = 0`。 | verified |
| `0x620E7B25` | 135 | `sub_620E7B25` | `f(cinfo, const void* msg)`。对 `+268..+271` 的 4 个字节逐个处理：若字节不在 `'A'..'z'`（且不在 `'a'..'z'`/`'A'..'Z'` 的可打印区间）则输出 `'['` + `hex[(b>>4)&0xF]` + `hex[b&0xF]` + `']'`（4 字符转义），否则原样输出；4 字节走完后若 `msg` 非空则追加 `": "` 再把 `msg` 的 **64 字节**（`qmemcpy(..., 0x40)`）拷进去并以 `result[63]=0` **硬截断**。十六进制字符表取自 `byte_62113F68`（`"0123456789ABCDEF"`）。 | verified |
| `0x620E7BAC` | 11 | `sub_620E7BAC` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620E7BB8` | 1 | `nullsub_26` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620E7BB9` | 26 | `sub_620E7BB9` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620E7BD3` | 8 | `sub_620E7BD3` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620E7BDB` | 29 | `sub_620E7BDB` | [库] CRT/STL 运行库代码（29B） | library |
| `0x620E7BF9` | 21 | `sub_620E7BF9` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620E7C0E` | 32 | `sub_620E7C0E` | [库] CRT/STL 运行库代码（32B） | library |
| `0x620E7C33` | 37 | `sub_620E7C33` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620E7C58` | 259 | `sub_620E7C58` | [库] CRT/STL 运行库代码（259B） | library |
| `0x620E7E1B` | 371 | `sub_620E7E1B` | [库] CRT/STL 运行库代码（371B） | library |
| `0x620E7F8E` | 32 | `sub_620E7F8E` | [库] CRT/STL 运行库代码（32B） | library |
| `0x620E7FC0` | 935 | `sub_620E7FC0` | [库] CRT/STL 运行库代码（935B） | library |
| `0x620E83E1` | 77 | `sub_620E83E1` | [库] CRT/STL 运行库代码（77B） | library |
| `0x620E852E` | 291 | `sub_620E852E` | [库] CRT/STL 运行库代码（291B） | library |
| `0x620E8651` | 15 | `sub_620E8651` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620E8660` | 129 | `sub_620E8660` | [库] CRT/STL 运行库代码（129B） | library |
| `0x620E86E1` | 26 | `sub_620E86E1` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620E86FB` | 22 | `sub_620E86FB` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620E8711` | 22 | `sub_620E8711` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620E873D` | 41 | `sub_620E873D` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620E8766` | 43 | `sub_620E8766` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620E8791` | 209 | `sub_620E8791` | [库] CRT/STL 运行库代码（209B） | library |
| `0x620E8862` | 51 | `sub_620E8862` | [库] CRT/STL 运行库代码（51B） | library |
| `0x620E8895` | 103 | `sub_620E8895` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620E88FC` | 9 | `sub_620E88FC` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620E8905` | 18 | `sub_620E8905` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620E8917` | 25 | `sub_620E8917` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620E8930` | 25 | `sub_620E8930` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620E8949` | 25 | `sub_620E8949` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620E8962` | 77 | `sub_620E8962` | [库] CRT/STL 运行库代码（77B） | library |
| `0x620E89AF` | 45 | `sub_620E89AF` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620E89DC` | 191 | `sub_620E89DC` | [库] CRT/STL 运行库代码（191B） | library |
| `0x620E9176` | 54 | `sub_620E9176` | [库] CRT/STL 运行库代码（54B） | library |
| `0x620E91BE` | 9 | `sub_620E91BE` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620E91C7` | 9 | `sub_620E91C7` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620E91D0` | 235 | `sub_620E91D0` | [库] CRT/STL 运行库代码（235B） | library |
| `0x620E92BB` | 272 | `sub_620E92BB` | [库] CRT/STL 运行库代码（272B） | library |
| `0x620E93CB` | 375 | `sub_620E93CB` | [库] CRT/STL 运行库代码（375B） | library |
| `0x620E9542` | 68 | `sub_620E9542` | [库] CRT/STL 运行库代码（68B） | library |
| `0x620E9586` | 568 | `sub_620E9586` | [库] CRT/STL 运行库代码（568B） | library |
| `0x620E981E` | 846 | `sub_620E981E` | [库] CRT/STL 运行库代码（846B） | library |
| `0x620E9B6C` | 520 | `sub_620E9B6C` | [库] CRT/STL 运行库代码（520B） | library |
| `0x620E9D74` | 850 | `sub_620E9D74` | [库] CRT/STL 运行库代码（850B） | library |
| `0x620EA0C6` | 270 | `sub_620EA0C6` | [库] CRT/STL 运行库代码（270B） | library |
| `0x620EA1D4` | 777 | `sub_620EA1D4` | [库] CRT/STL 运行库代码（777B） | library |
| `0x620EA4DD` | 275 | `sub_620EA4DD` | [库] CRT/STL 运行库代码（275B） | library |
| `0x620EA5F0` | 440 | `sub_620EA5F0` | [库] CRT/STL 运行库代码（440B） | library |
| `0x620EA7A8` | 27 | `sub_620EA7A8` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620EA7C3` | 161 | `sub_620EA7C3` | [库] CRT/STL 运行库代码（161B） | library |
| `0x620EA864` | 36 | `sub_620EA864` | [库] CRT/STL 运行库代码（36B） | library |
| `0x620EA888` | 27 | `sub_620EA888` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620EA8A3` | 57 | `sub_620EA8A3` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620EA8DC` | 71 | `sub_620EA8DC` | [库] CRT/STL 运行库代码（71B） | library |
| `0x620EA936` | 37 | `sub_620EA936` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620EA95E` | 63 | `sub_620EA95E` | [库] CRT/STL 运行库代码（63B） | library |
| `0x620EA99D` | 6 | `sub_620EA99D` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620EA9D0` | 72 | `sub_620EA9D0` | [库] CRT/STL 运行库代码（72B） | library |
| `0x620EAA30` | 83 | `sub_620EAA30` | [库] CRT/STL 运行库代码（83B） | library |
| `0x620EAA83` | 5 | `sub_620EAA83` | [跳板] 转发到目标函数（5B） | thunk |
| `0x620EAA88` | 24 | `sub_620EAA88` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620EAAED` | 14 | `sub_620EAAED` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620EAAFB` | 8 | `sub_620EAAFB` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620EAB03` | 6 | `sub_620EAB03` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620EAB09` | 1 | `nullsub_27` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620EAB0A` | 38 | `sub_620EAB0A` | [库] CRT/STL 运行库代码（38B） | library |
| `0x620EAB56` | 76 | `sub_620EAB56` | [库] CRT/STL 运行库代码（76B） | library |
| `0x620EABA2` | 126 | `sub_620EABA2` | [库] CRT/STL 运行库代码（126B） | library |
| `0x620EAC20` | 48 | `sub_620EAC20` | [库] CRT/STL 运行库代码（48B） | library |
| `0x620EAC96` | 35 | `sub_620EAC96` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EACD8` | 250 | `sub_620EACD8` | [库] CRT/STL 运行库代码（250B） | library |
| `0x620EADD2` | 773 | `sub_620EADD2` | [库] CRT/STL 运行库代码（773B） | library |
| `0x620EB0D7` | 1387 | `sub_620EB0D7` | [库] CRT/STL 运行库代码（1387B） | library |
| `0x620EB642` | 2052 | `sub_620EB642` | [库] CRT/STL 运行库代码（2052B） | library |
| `0x620EBE46` | 318 | `sub_620EBE46` | [库] CRT/STL 运行库代码（318B） | library |
| `0x620EBF84` | 131 | `sub_620EBF84` | [库] CRT/STL 运行库代码（131B） | library |
| `0x620EC007` | 316 | `sub_620EC007` | [库] CRT/STL 运行库代码（316B） | library |
| `0x620EC143` | 24 | `sub_620EC143` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620EC15B` | 276 | `sub_620EC15B` | [库] CRT/STL 运行库代码（276B） | library |
| `0x620EC26F` | 1106 | `sub_620EC26F` | [库] CRT/STL 运行库代码（1106B） | library |
| `0x620EC6C1` | 35 | `sub_620EC6C1` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EC6E4` | 35 | `sub_620EC6E4` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EC707` | 52 | `sub_620EC707` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620EC73B` | 52 | `sub_620EC73B` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620EC770` | 262 | `sub_620EC770` | [库] CRT/STL 运行库代码（262B） | library |
| `0x620EC880` | 266 | `sub_620EC880` | [库] CRT/STL 运行库代码（266B） | library |
| `0x620EC990` | 213 | `sub_620EC990` | [库] CRT/STL 运行库代码（213B） | library |
| `0x620ECA65` | 550 | `sub_620ECA65` | [库] CRT/STL 运行库代码（550B） | library |
| `0x620ECC8B` | 105 | `sub_620ECC8B` | [库] CRT/STL 运行库代码（105B） | library |
| `0x620ECCF4` | 53 | `sub_620ECCF4` | [库] CRT/STL 运行库代码（53B） | library |
| `0x620ECD29` | 139 | `sub_620ECD29` | [库] CRT/STL 运行库代码（139B） | library |
| `0x620ECDB4` | 95 | `sub_620ECDB4` | [库] CRT/STL 运行库代码（95B） | library |
| `0x620ECE13` | 153 | `sub_620ECE13` | [库] CRT/STL 运行库代码（153B） | library |
| `0x620ECEF1` | 202 | `sub_620ECEF1` | [库] CRT/STL 运行库代码（202B） | library |
| `0x620ECFBB` | 227 | `sub_620ECFBB` | [库] CRT/STL 运行库代码（227B） | library |
| `0x620ED09E` | 142 | `sub_620ED09E` | [库] CRT/STL 运行库代码（142B） | library |
| `0x620ED12C` | 60 | `sub_620ED12C` | [库] CRT/STL 运行库代码（60B） | library |
| `0x620ED168` | 16 | `sub_620ED168` | [库] CRT/STL 运行库代码（16B） | library |
| `0x620ED178` | 24 | `sub_620ED178` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620ED190` | 71 | `sub_620ED190` | [库] CRT/STL 运行库代码（71B） | library |
| `0x620ED1D7` | 34 | `sub_620ED1D7` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620ED1F9` | 27 | `sub_620ED1F9` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620ED214` | 50 | `sub_620ED214` | [库] CRT/STL 运行库代码（50B） | library |
| `0x620ED246` | 443 | `sub_620ED246` | [库] CRT/STL 运行库代码（443B） | library |
| `0x620ED401` | 374 | `sub_620ED401` | [库] CRT/STL 运行库代码（374B） | library |
| `0x620ED577` | 146 | `sub_620ED577` | [库] CRT/STL 运行库代码（146B） | library |
| `0x620ED609` | 58 | `sub_620ED609` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620ED643` | 147 | `sub_620ED643` | [库] CRT/STL 运行库代码（147B） | library |
| `0x620ED6D6` | 55 | `sub_620ED6D6` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620ED70D` | 17 | `sub_620ED70D` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620ED71E` | 65 | `sub_620ED71E` | [库] CRT/STL 运行库代码（65B） | library |
| `0x620ED75F` | 21 | `sub_620ED75F` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620ED774` | 252 | `sub_620ED774` | [库] CRT/STL 运行库代码（252B） | library |
| `0x620ED870` | 142 | `sub_620ED870` | [库] CRT/STL 运行库代码（142B） | library |
| `0x620ED8FE` | 146 | `sub_620ED8FE` | [库] CRT/STL 运行库代码（146B） | library |
| `0x620ED990` | 158 | `sub_620ED990` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620EDA2E` | 97 | `sub_620EDA2E` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620EDA8F` | 97 | `sub_620EDA8F` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620EDAF0` | 383 | `sub_620EDAF0` | [库] CRT/STL 运行库代码（383B） | library |
| `0x620EDC6F` | 136 | `sub_620EDC6F` | [库] CRT/STL 运行库代码（136B） | library |
| `0x620EDCF7` | 139 | `sub_620EDCF7` | [库] CRT/STL 运行库代码（139B） | library |
| `0x620EDD82` | 286 | `sub_620EDD82` | [库] CRT/STL 运行库代码（286B） | library |
| `0x620EDEA0` | 291 | `sub_620EDEA0` | [库] CRT/STL 运行库代码（291B） | library |
| `0x620EDFC3` | 225 | `sub_620EDFC3` | [库] CRT/STL 运行库代码（225B） | library |
| `0x620EE0A4` | 48 | `sub_620EE0A4` | [库] CRT/STL 运行库代码（48B） | library |
| `0x620EE0D4` | 180 | `sub_620EE0D4` | [库] CRT/STL 运行库代码（180B） | library |
| `0x620EE188` | 34 | `sub_620EE188` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620EE1AA` | 27 | `sub_620EE1AA` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620EE1C5` | 28 | `sub_620EE1C5` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620EE1E1` | 28 | `sub_620EE1E1` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620EE1FD` | 113 | `sub_620EE1FD` | [库] CRT/STL 运行库代码（113B） | library |
| `0x620EE26E` | 495 | `sub_620EE26E` | [库] CRT/STL 运行库代码（495B） | library |
| `0x620EE45D` | 111 | `sub_620EE45D` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620EE4CC` | 429 | `sub_620EE4CC` | [库] CRT/STL 运行库代码（429B） | library |
| `0x620EE679` | 301 | `sub_620EE679` | [库] CRT/STL 运行库代码（301B） | library |
| `0x620EE7A6` | 33 | `sub_620EE7A6` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620EE7C7` | 99 | `sub_620EE7C7` | [库] CRT/STL 运行库代码（99B） | library |
| `0x620EE82A` | 48 | `sub_620EE82A` | [库] CRT/STL 运行库代码（48B） | library |
| `0x620EE85A` | 63 | `sub_620EE85A` | [库] CRT/STL 运行库代码（63B） | library |
| `0x620EE899` | 62 | `sub_620EE899` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620EE8D7` | 229 | `sub_620EE8D7` | [库] CRT/STL 运行库代码（229B） | library |
| `0x620EE9BC` | 23 | `sub_620EE9BC` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620EE9D3` | 815 | `sub_620EE9D3` | [库] CRT/STL 运行库代码（815B） | library |
| `0x620EEE83` | 66 | `sub_620EEE83` | [库] CRT/STL 运行库代码（66B） | library |
| `0x620EEEC5` | 13 | `sub_620EEEC5` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620EEED2` | 54 | `sub_620EEED2` | [库] CRT/STL 运行库代码（54B） | library |
| `0x620EEF08` | 25 | `sub_620EEF08` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620EEF21` | 35 | `sub_620EEF21` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EEF44` | 49 | `sub_620EEF44` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620EEF75` | 35 | `sub_620EEF75` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EEFAB` | 26 | `sub_620EEFAB` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620EEFC5` | 94 | `sub_620EEFC5` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620EF023` | 98 | `sub_620EF023` | [库] CRT/STL 运行库代码（98B） | library |
| `0x620EF085` | 534 | `sub_620EF085` | [库] CRT/STL 运行库代码（534B） | library |
| `0x620EF29B` | 713 | `sub_620EF29B` | [库] CRT/STL 运行库代码（713B） | library |
| `0x620EF564` | 379 | `sub_620EF564` | [库] CRT/STL 运行库代码（379B） | library |
| `0x620EF6DF` | 412 | `sub_620EF6DF` | [库] CRT/STL 运行库代码（412B） | library |
| `0x620EF87B` | 140 | `sub_620EF87B` | [库] CRT/STL 运行库代码（140B） | library |
| `0x620EF907` | 502 | `sub_620EF907` | [库] CRT/STL 运行库代码（502B） | library |
| `0x620EFAFD` | 298 | `sub_620EFAFD` | [库] CRT/STL 运行库代码（298B） | library |
| `0x620EFC27` | 74 | `sub_620EFC27` | [库] CRT/STL 运行库代码（74B） | library |
| `0x620EFC71` | 267 | `sub_620EFC71` | [库] CRT/STL 运行库代码（267B） | library |
| `0x620EFD7C` | 239 | `sub_620EFD7C` | [库] CRT/STL 运行库代码（239B） | library |
| `0x620EFE6B` | 439 | `sub_620EFE6B` | [库] CRT/STL 运行库代码（439B） | library |
| `0x620F0022` | 74 | `sub_620F0022` | [库] CRT/STL 运行库代码（74B） | library |
| `0x620F006C` | 548 | `sub_620F006C` | [库] CRT/STL 运行库代码（548B） | library |
| `0x620F0290` | 6 | `sub_620F0290` | [库] CRT/STL 运行库代码（6B） | library |
| `0x620F0296` | 265 | `sub_620F0296` | [库] CRT/STL 运行库代码（265B） | library |
| `0x620F03A0` | 64 | `sub_620F03A0` | [库] CRT/STL 运行库代码（64B） | library |
| `0x620F03E0` | 89 | `sub_620F03E0` | [库] CRT/STL 运行库代码（89B） | library |
| `0x620F0440` | 57 | `sub_620F0440` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620F0480` | 14 | `sub_620F0480` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F048E` | 164 | `sub_620F048E` | [库] CRT/STL 运行库代码（164B） | library |
| `0x620F0540` | 14 | `sub_620F0540` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F054E` | 163 | `sub_620F054E` | [库] CRT/STL 运行库代码（163B） | library |
| `0x620F0600` | 14 | `sub_620F0600` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F060E` | 229 | `sub_620F060E` | [库] CRT/STL 运行库代码（229B） | library |
| `0x620F0700` | 14 | `sub_620F0700` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F070E` | 173 | `sub_620F070E` | [库] CRT/STL 运行库代码（173B） | library |
| `0x620F07C0` | 14 | `sub_620F07C0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F07CE` | 312 | `sub_620F07CE` | [库] CRT/STL 运行库代码（312B） | library |
| `0x620F0910` | 14 | `sub_620F0910` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F091E` | 184 | `sub_620F091E` | [库] CRT/STL 运行库代码（184B） | library |
| `0x620F09E0` | 14 | `sub_620F09E0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F09EE` | 202 | `sub_620F09EE` | [库] CRT/STL 运行库代码（202B） | library |
| `0x620F0ACE` | 145 | `sub_620F0ACE` | [库] CRT/STL 运行库代码（145B） | library |
| `0x620F0B60` | 14 | `sub_620F0B60` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F0B6E` | 683 | `sub_620F0B6E` | [库] CRT/STL 运行库代码（683B） | library |
| `0x620F0E20` | 14 | `sub_620F0E20` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F0E2E` | 330 | `sub_620F0E2E` | [库] CRT/STL 运行库代码（330B） | library |
| `0x620F0F80` | 14 | `sub_620F0F80` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F0F8E` | 152 | `sub_620F0F8E` | [库] CRT/STL 运行库代码（152B） | library |
| `0x620F1030` | 156 | `sub_620F1030` | [库] CRT/STL 运行库代码（156B） | library |
| `0x620F10DE` | 109 | `sub_620F10DE` | [库] CRT/STL 运行库代码（109B） | library |
| `0x620F115E` | 116 | `sub_620F115E` | [库] CRT/STL 运行库代码（116B） | library |
| `0x620F11E0` | 180 | `sub_620F11E0` | [库] CRT/STL 运行库代码（180B） | library |
| `0x620F12A0` | 135 | `sub_620F12A0` | [库] CRT/STL 运行库代码（135B） | library |
| `0x620F1330` | 167 | `sub_620F1330` | [库] CRT/STL 运行库代码（167B） | library |
| `0x620F13E0` | 181 | `sub_620F13E0` | [库] CRT/STL 运行库代码（181B） | library |
| `0x620F14A0` | 156 | `sub_620F14A0` | [库] CRT/STL 运行库代码（156B） | library |
| `0x620F1540` | 136 | `sub_620F1540` | [库] CRT/STL 运行库代码（136B） | library |
| `0x620F15D0` | 92 | `sub_620F15D0` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620F1630` | 72 | `sub_620F1630` | [库] CRT/STL 运行库代码（72B） | library |
| `0x620F1680` | 81 | `sub_620F1680` | [库] CRT/STL 运行库代码（81B） | library |
| `0x620F16E0` | 190 | `sub_620F16E0` | [库] CRT/STL 运行库代码（190B） | library |
| `0x620F17AE` | 129 | `sub_620F17AE` | [库] CRT/STL 运行库代码（129B） | library |
| `0x620F1830` | 14 | `sub_620F1830` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F183E` | 189 | `sub_620F183E` | [库] CRT/STL 运行库代码（189B） | library |
| `0x620F1900` | 14 | `sub_620F1900` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F190E` | 214 | `sub_620F190E` | [库] CRT/STL 运行库代码（214B） | library |
| `0x620F19F0` | 14 | `sub_620F19F0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F19FE` | 380 | `sub_620F19FE` | [库] CRT/STL 运行库代码（380B） | library |
| `0x620F1B80` | 14 | `sub_620F1B80` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F1B8E` | 198 | `sub_620F1B8E` | [库] CRT/STL 运行库代码（198B） | library |
| `0x620F1C60` | 130 | `sub_620F1C60` | [库] CRT/STL 运行库代码（130B） | library |
| `0x620F1CF0` | 156 | `sub_620F1CF0` | [库] CRT/STL 运行库代码（156B） | library |
| `0x620F1D90` | 14 | `sub_620F1D90` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F1D9E` | 97 | `sub_620F1D9E` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620F1E00` | 276 | `sub_620F1E00` | [库] CRT/STL 运行库代码（276B） | library |
| `0x620F1F20` | 14 | `sub_620F1F20` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F1F2E` | 179 | `sub_620F1F2E` | [库] CRT/STL 运行库代码（179B） | library |
| `0x620F1FF0` | 14 | `sub_620F1FF0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F1FFE` | 164 | `sub_620F1FFE` | [库] CRT/STL 运行库代码（164B） | library |
| `0x620F20B0` | 14 | `sub_620F20B0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F20BE` | 163 | `sub_620F20BE` | [库] CRT/STL 运行库代码（163B） | library |
| `0x620F2170` | 14 | `sub_620F2170` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F217E` | 229 | `sub_620F217E` | [库] CRT/STL 运行库代码（229B） | library |
| `0x620F2270` | 14 | `sub_620F2270` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F227E` | 173 | `sub_620F227E` | [库] CRT/STL 运行库代码（173B） | library |
| `0x620F2330` | 14 | `sub_620F2330` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F233E` | 312 | `sub_620F233E` | [库] CRT/STL 运行库代码（312B） | library |
| `0x620F2480` | 14 | `sub_620F2480` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F248E` | 184 | `sub_620F248E` | [库] CRT/STL 运行库代码（184B） | library |
| `0x620F2550` | 14 | `sub_620F2550` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F255E` | 202 | `sub_620F255E` | [库] CRT/STL 运行库代码（202B） | library |
| `0x620F263E` | 145 | `sub_620F263E` | [库] CRT/STL 运行库代码（145B） | library |
| `0x620F26D0` | 14 | `sub_620F26D0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F26DE` | 683 | `sub_620F26DE` | [库] CRT/STL 运行库代码（683B） | library |
| `0x620F2990` | 14 | `sub_620F2990` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F299E` | 330 | `sub_620F299E` | [库] CRT/STL 运行库代码（330B） | library |
| `0x620F2AF0` | 14 | `sub_620F2AF0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F2AFE` | 152 | `sub_620F2AFE` | [库] CRT/STL 运行库代码（152B） | library |
| `0x620F2BA0` | 14 | `sub_620F2BA0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F2BAE` | 109 | `sub_620F2BAE` | [库] CRT/STL 运行库代码（109B） | library |
| `0x620F2C20` | 14 | `sub_620F2C20` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F2C2E` | 116 | `sub_620F2C2E` | [库] CRT/STL 运行库代码（116B） | library |
| `0x620F2CB0` | 14 | `sub_620F2CB0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F2CBE` | 189 | `sub_620F2CBE` | [库] CRT/STL 运行库代码（189B） | library |
| `0x620F2D80` | 14 | `sub_620F2D80` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F2D8E` | 214 | `sub_620F2D8E` | [库] CRT/STL 运行库代码（214B） | library |
| `0x620F2E70` | 14 | `sub_620F2E70` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F2E7E` | 380 | `sub_620F2E7E` | [库] CRT/STL 运行库代码（380B） | library |
| `0x620F3000` | 14 | `sub_620F3000` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F300E` | 198 | `sub_620F300E` | [库] CRT/STL 运行库代码（198B） | library |
| `0x620F30EE` | 97 | `sub_620F30EE` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620F315E` | 308 | `sub_620F315E` | [库] CRT/STL 运行库代码（308B） | library |
| `0x620F32A0` | 276 | `sub_620F32A0` | [库] CRT/STL 运行库代码（276B） | library |
| `0x620F33C0` | 14 | `sub_620F33C0` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620F33CE` | 179 | `sub_620F33CE` | [库] CRT/STL 运行库代码（179B） | library |
| `0x620F3490` | 153 | `sub_620F3490` | [库] CRT/STL 运行库代码（153B） | library |
| `0x620F3529` | 93 | `sub_620F3529` | [库] CRT/STL 运行库代码（93B） | library |
| `0x620F3586` | 179 | `sub_620F3586` | [库] CRT/STL 运行库代码（179B） | library |
| `0x620F3639` | 540 | `sub_620F3639` | [库] CRT/STL 运行库代码（540B） | library |
| `0x620F3855` | 533 | `sub_620F3855` | [库] CRT/STL 运行库代码（533B） | library |
| `0x620F3A6A` | 197 | `sub_620F3A6A` | [库] CRT/STL 运行库代码（197B） | library |
| `0x620F3B2F` | 108 | `sub_620F3B2F` | [库] CRT/STL 运行库代码（108B） | library |
| `0x620F3B9B` | 311 | `sub_620F3B9B` | [库] CRT/STL 运行库代码（311B） | library |
| `0x620F3CD2` | 141 | `sub_620F3CD2` | [库] CRT/STL 运行库代码（141B） | library |
| `0x620F3D5F` | 146 | `sub_620F3D5F` | [库] CRT/STL 运行库代码（146B） | library |
| `0x620F3DF1` | 100 | `sub_620F3DF1` | [库] CRT/STL 运行库代码（100B） | library |
| `0x620F3E55` | 167 | `sub_620F3E55` | [库] CRT/STL 运行库代码（167B） | library |
| `0x620F3EFC` | 165 | `sub_620F3EFC` | [库] CRT/STL 运行库代码（165B） | library |
| `0x620F3FA1` | 162 | `sub_620F3FA1` | [库] CRT/STL 运行库代码（162B） | library |
| `0x620F4043` | 2649 | `sub_620F4043` | [库] CRT/STL 运行库代码（2649B） | library |
| `0x620F4A9C` | 562 | `sub_620F4A9C` | [库] CRT/STL 运行库代码（562B） | library |
| `0x620F4CCE` | 207 | `sub_620F4CCE` | [库] CRT/STL 运行库代码（207B） | library |
| `0x620F4D9D` | 80 | `sub_620F4D9D` | [库] CRT/STL 运行库代码（80B） | library |
| `0x620F4DED` | 235 | `sub_620F4DED` | [库] CRT/STL 运行库代码（235B） | library |
| `0x620F4ED8` | 220 | `sub_620F4ED8` | [库] CRT/STL 运行库代码（220B） | library |
| `0x620F4FB4` | 99 | `sub_620F4FB4` | [库] CRT/STL 运行库代码（99B） | library |
| `0x620F5017` | 94 | `sub_620F5017` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620F5075` | 89 | `sub_620F5075` | [库] CRT/STL 运行库代码（89B） | library |
| `0x620F50CE` | 71 | `sub_620F50CE` | [库] CRT/STL 运行库代码（71B） | library |
| `0x620F5115` | 111 | `sub_620F5115` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620F5184` | 57 | `sub_620F5184` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620F51BD` | 210 | `sub_620F51BD` | [库] CRT/STL 运行库代码（210B） | library |
| `0x620F528F` | 181 | `sub_620F528F` | [库] CRT/STL 运行库代码（181B） | library |
| `0x620F5344` | 4504 | `sub_620F5344` | [库] CRT/STL 运行库代码（4504B） | library |
| `0x620F64DC` | 421 | `sub_620F64DC` | [库] CRT/STL 运行库代码（421B） | library |
| `0x620F6681` | 1332 | `sub_620F6681` | [库] CRT/STL 运行库代码（1332B） | library |
| `0x620F6BB5` | 281 | `sub_620F6BB5` | [库] CRT/STL 运行库代码（281B） | library |
| `0x620F70AC` | 4436 | `sub_620F70AC` | [库] CRT/STL 运行库代码（4436B） | library |
| `0x620F8200` | 738 | `sub_620F8200` | [库] CRT/STL 运行库代码（738B） | library |
| `0x620F84E2` | 1016 | `sub_620F84E2` | [库] CRT/STL 运行库代码（1016B） | library |
| `0x620F88DA` | 820 | `sub_620F88DA` | [库] CRT/STL 运行库代码（820B） | library |
| `0x620F8C0E` | 28 | `sub_620F8C0E` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620F8C2A` | 113 | `sub_620F8C2A` | [库] CRT/STL 运行库代码（113B） | library |
| `0x620F8C9B` | 103 | `sub_620F8C9B` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620F8D02` | 95 | `sub_620F8D02` | [库] CRT/STL 运行库代码（95B） | library |
| `0x620F8D61` | 113 | `sub_620F8D61` | [库] CRT/STL 运行库代码（113B） | library |
| `0x620F8DD2` | 212 | `sub_620F8DD2` | [库] CRT/STL 运行库代码（212B） | library |
| `0x620F8EA6` | 234 | `sub_620F8EA6` | [库] CRT/STL 运行库代码（234B） | library |
| `0x620F8F90` | 139 | `sub_620F8F90` | [库] CRT/STL 运行库代码（139B） | library |
| `0x620F901B` | 455 | `sub_620F901B` | [库] CRT/STL 运行库代码（455B） | library |
| `0x620F91E2` | 5 | `sub_620F91E2` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620F91E7` | 360 | `sub_620F91E7` | [库] CRT/STL 运行库代码（360B） | library |
| `0x620F936F` | 518 | `sub_620F936F` | [库] CRT/STL 运行库代码（518B） | library |
| `0x620F9595` | 307 | `sub_620F9595` | [库] CRT/STL 运行库代码（307B） | library |
| `0x620F96E8` | 85 | `sub_620F96E8` | [库] CRT/STL 运行库代码（85B） | library |
| `0x620F973D` | 57 | `sub_620F973D` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620F9776` | 100 | `sub_620F9776` | [库] CRT/STL 运行库代码（100B） | library |
| `0x620F97DA` | 152 | `sub_620F97DA` | [库] CRT/STL 运行库代码（152B） | library |
| `0x620F9872` | 73 | `sub_620F9872` | [库] CRT/STL 运行库代码（73B） | library |
| `0x620F98BB` | 67 | `sub_620F98BB` | [库] CRT/STL 运行库代码（67B） | library |
| `0x620F98FE` | 171 | `sub_620F98FE` | [库] CRT/STL 运行库代码（171B） | library |
| `0x620F99A9` | 130 | `sub_620F99A9` | [库] CRT/STL 运行库代码（130B） | library |
| `0x620F9A2B` | 95 | `sub_620F9A2B` | [库] CRT/STL 运行库代码（95B） | library |
| `0x620F9A8A` | 306 | `sub_620F9A8A` | [库] CRT/STL 运行库代码（306B） | library |
| `0x620F9BBC` | 113 | `sub_620F9BBC` | [库] CRT/STL 运行库代码（113B） | library |
| `0x620F9C2D` | 200 | `sub_620F9C2D` | [库] CRT/STL 运行库代码（200B） | library |
| `0x620F9CF5` | 222 | `sub_620F9CF5` | [库] CRT/STL 运行库代码（222B） | library |
| `0x620F9DD3` | 67 | `sub_620F9DD3` | [库] CRT/STL 运行库代码（67B） | library |
| `0x620F9E16` | 228 | `sub_620F9E16` | [库] CRT/STL 运行库代码（228B） | library |
| `0x620F9EFA` | 190 | `sub_620F9EFA` | [库] CRT/STL 运行库代码（190B） | library |
| `0x620F9FB8` | 100 | `sub_620F9FB8` | [库] CRT/STL 运行库代码（100B） | library |
| `0x620FA01C` | 126 | `sub_620FA01C` | [库] CRT/STL 运行库代码（126B） | library |
| `0x620FA15B` | 11 | `sub_620FA15B` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620FA166` | 11 | `sub_620FA166` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620FA171` | 11 | `sub_620FA171` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620FA17C` | 11 | `sub_620FA17C` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620FA187` | 5 | `sub_620FA187` | [库] CRT/STL 运行库代码（5B） | library |
| `0x620FA18C` | 20 | `sub_620FA18C` | IJG `jerror.c` 的**结构体对齐自检**。`err->msg_code = 48`（`0x30`，即 `JERR_...` 的 ALIGN_TYPE 项），再 `err->error_exit(err)` 退出。上游 `0x620EDAF0` 在 `jpeg_std_error()` 里当 `sizeof(jpeg_error_mgr)` 与编译期期望不符时调用它 —— 等价于 `#if SIZEOF(...) != ...` 的运行时兜底。 | verified |
| `0x620FA1A0` | 3 | `sub_620FA1A0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620FA1A3` | 1 | `nullsub_11` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620FA1A4` | 168 | `sub_620FA1A4` | **Huffman 解码器的表指针数组分配**（`jdhuff.c: start_pass_huff_decoder` 前半 + `jinit_huff_decoder`）。从 `cinfo->mem->alloc_large`（`a1[1]` 的 `[+4]`？实为 `mem->[0]` 变体）申请 `8 * num_components` 字节，拆成 `dc_derived_tbl[ncomp]`（`[56]`）与 `ac_derived_tbl[ncomp]`（`[60]`）两个指针数组；再按每个 component 的 `width_in_blocks * height_in_blocks / MCU_width * (MCU_width+4)` 为每个 DC 表算所需 block 数，逐表 `alloc_large(8*n)` 并把尾指针 `+4*n` 记进 `[60]`。即 `jdhuff.c` 里 `HUFF_DECODE` 用的 `derived_tbl` 缓冲布局。 | verified |
| `0x620FA24C` | 305 | `sub_620FA24C` | **渐进式 Huffman 解码器的表重建**（`jdhuff.c` 的 `start_pass_phuff_decoder` 变体）。按 component 取 `dc_derived_tbl`/`ac_derived_tbl`，对每张表把 `maxcode[]` 与 `valoffset[]` 各拷 `2*n` 项做「MSB 对齐」重排（`v8` 逐 `u32` 前推、`v7` 反向从尾部补齐、`v14` 再整体 `-v4` 前移），对应 libjpeg 渐进式解码里 `p1`/`p2` 两套表。是 `0x620FA67A` 选 `0x620FA54F` 路径时的准备步骤。 | verified |
| `0x620FA37D` | 212 | `sub_620FA37D` | **DC 系数行的「首末列复制」扩展**（`jdhuff.c: process_restart` 之后的 row 边界处理）。对每行取 `dc_data[col]` 基址 `v13`，按 `last_col_width` 计算 `v15`，把左侧 `[-v15]` 与右侧 `[v15*(MCU_w+2)]`、`[v15*(MCU_w+1)]` 三处边界逐项复制，使 MCU 边界像素取邻块 DC 值 —— 正是 `jdhuff.c` 里 `*block++ = *last_dc_val` 的 4 邻域展开。 | verified |
| `0x620FA451` | 150 | `sub_620FA451` | **末列 DC 处理**（`jdhuff.c` 里 `last_col_width` / `MCU_cols` 的收尾）。按 `v6 = blocks/width`、`v8 = blocks % width`（0 时取满宽），算出实际末列块数写进 `[72]`；再从 `dc_data[last] + 4*v8` 起把同一个 DC 值**重复写 `2*v6` 次**，把最后一列填平。 | verified |
| `0x620FA4E7` | 104 | `sub_620FA4E7` | **非多扫描（non-interleaved）DC 首个扫描的 MCU 解码**。若 `[48]` 未置位则先调 `a1[97]->[12]`（`HSTART`/`restart` 检查）并置位；再调 `a1[98]->[4]` 走实际 MCU 循环，传 `(a1, cinfo+8, cinfo+52, MCU_width, a2, a3, a4)`；末 MCU 归零 `[52]` 并清 `[48]`。对应 `jdhuff.c: decode_mcu_DC_first` 的外壳。 | verified |
| `0x620FA54F` | 264 | `sub_620FA54F` | **渐进式 DC 精化（successive approximation）的解码驱动**。用三级状态机 `[68]` 在 0/1/2 间切换：首次调 `a1[97]->[12]` 并 `++[76]`（已解 MCU 行数）、置 `[48]`；状态 2 走 `a1[98]->[4]` 主循环并在末行调 `0x620FA37D` 与 `0x620FA451` 做行边界复制；每完成一行切换 `[64] ^= 1`（双缓冲 row 索引），把 `[52]` 重置为 `MCU_width+1`、`[72]` 为 `MCU_width+2`。对应 `jdhuff.c: decode_mcu_DC_refine`。 | verified |
| `0x620FA657` | 35 | `sub_620FA657` | **空 MCU 解码器占位**：`return a1[98]->[4](a1, 0, 0, 0, a2, a3, a4)`，即把输入坐标全传 0 直接转发。当 `start_pass_phuff_decoder` 判定当前扫描无需解码任何 MCU 时用它替换函数指针。 | verified |
| `0x620FA67A` | 104 | `sub_620FA67A` | **渐进式 Huffman「start pass」分派器**（`jdhuff.c: start_pass_phuff_decoder`）。`a2`（= `cinfo->Ss` 相关的 pass 号）为 2 → 装 `0x620FA657`（空解码器）；其它非 0 → 报 `JERR_BAD_PROGRESSION`(4) 并 `error_exit`；为 0 → 按 `cinfo->progressive_mode` 选：非渐进装 `0x620FA4E7`，渐进则装 `0x620FA54F` 并先调 `0x620FA24C` 重建表、清零 `[64]/[68]/[76]`，清 `[48]/[52]`。 | verified |
| `0x620FA6E2` | 211 | `sub_620FA6E2` | **渐进式 Huffman 解码器初始化**（`jdhuff.c: jinit_phuff_decoder`）。`alloc_small` 申请 80 字节 `phuff_entropy_decoder`，`[0] = 0x620FA67A`（start_pass 钩子）；`a2` 非 0 时立即报 `JERR_BAD_PROGRESSION`(4)；若 `cinfo->progressive_mode` 且 `MCU_width < 2` 报 `46` 号错误；再调 `0x620FA1A4` 分配表指针数组，并按每 component 的 `width_in_blocks * last_col_width`、`MCU_width * (blocks/MCU_width)` 两组 `alloc_large` 为 `[2..]` 逐项申请 DC/AC 系数缓冲。 | verified |
| `0x620FA7B5` | 63 | `sub_620FA7B5` | **扫描/进度复位**。若 `cinfo->input_scan_number <= 1`，则按 `cinfo->input_iMCU_row < cinfo->total_iMCU_rows-1` 取 `marker->[12]` 否则取 `marker->[72]`，写进 `marker->[7]`；否则 `marker->[7] = 1`（不可放行）。最后清 `marker->[5]/[6]`（`next_restart_num` / `restarts_to_go`）。等价于 `jdhuff.c` 里 `entropy->bitstate` 与 `marker->bytes_in_buffer` 的复位。 | verified |
| `0x620FA7F4` | 16 | `sub_620FA7F4` | **iMCU 行起点包装**：`cinfo->input_iMCU_row = 0` 然后 `return 0x620FA7B5(cinfo)`。装配进 `0x620FB321` 的 `marker->[0]` 槽。 | verified |
| `0x620FA804` | 474 | `sub_620FA804` | **非渐进式 DCT 系数读取主循环**（`jdcoefct.c: decompress_onepass`）。`while` 循环按 `MCU_rows`/`MCU_cols` 推进；每行开头 `sub_620ED1F9(coef_buf, blocks_per_row<<7)` **memset 整个 iMCU 行的系数缓冲**；再调 `a1[101]->[+4]`（`entropy->decode_mcu`）逐个 MCU 填 `[+32]` 里的 DC/AC；内层再按 `comps_in_scan` 逐 component 用 `a1[102]->[+4*comp+4]`（`idct` 输出例程）把系数写进行指针 `i`，步进 `comp->[13]`（`width_in_blocks`）与 `comp->[9]`（`last_col_width`）。行末若 `++input_iMCU_row >= total_iMCU_rows` 调 `a1[99]->[12]`（`finish_output_pass`）返回 4，否则调 `0x620FA7B5` 返回 3。 | verified |
| `0x620FA9DE` | 3 | `sub_620FA9DE` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620FA9E1` | 415 | `sub_620FA9E1` | **渐进式 DCT 系数读取**（`jdcoefct.c: decompress_data`）。先按 `comps_in_scan` 逐 component 用 `mem->alloc_small/alloc_large`（`a1[1]->[32]`）申请 `blocks_in_MCU * last_col_width + 1` 大小的**行系数缓冲**，指针存进栈数组 `v14[]`；然后 `while` 按 `input_iMCU_row`/`MCU_rows` 推进，每行按 component 的 `coef_bits`(`[+52]`) 与 `width_in_blocks`(`[+56]`) 双层循环，把 `v14[comp] + 4*row` 起 `width*` 个 `int16*` 指针填成实际块地址（`+= 128` 逐块）。之后调 `a1[101]->[+4]`（`decode_mcu_DC_refine` 等）填 `[+8]` 指针数组；行末同样 `--`/`++` 并调 `0x620FA7B5`。 | verified |
| `0x620FAB80` | 358 | `sub_620FAB80` | **渐进式系数数据的「消费 + 输出」**（`jdcoefct.c: consume_data`）。先空转 `while(input_scan_number < total_scans || 同号但 iMCU 行未到)` 调 `a1[99]->[0]` 驱动 `decompress_onepass`；随后按 `comps_in_scan` 逐 component：若该 component `needed` 则 `a1[1]->[32]`（`access_virt_barray`）取虚拟块数组 `v13`，按 `end_row`/`row` 算 `v21`（末行剩余块数），再用 `a1[102]->[4*idx+4]`（`idct` 例程）双层循环把每块的 `int16*` 通过 `v12(a1, comp, i, out, offset)` 写进输出平面，偏移按 `comp->[9]`（`last_col_width`）累加。行末 `return 4 - (++input_iMCU_row < MCU_rows)`。 | verified |
| `0x620FACE6` | 227 | `sub_620FACE6` | **渐进式系数控制器的「输出参数收集」**（`jdcoefct.c: jinit_d_coef_controller` 的渐进分支）。仅当 `cinfo->progressive_mode && cinfo->coef->…` 时工作：若无 `whole_image` 缓冲（`[112]`）就用 `alloc_large` 申请 `24 * num_components` 的**参数块数组**。随后逐 component 校验 8 个 `jpeg_component_info` 字段（`[0]`/`[1]`/`[8]`/`[16]`/`[9]`/`[2]`）非空，再按 `cinfo->[140] + 24*i` 拷 5 个 DWORD 进参数块；任一非零则返回 1（表示「需要整幅 ramp」）。 | verified |
| `0x620FADC9` | 1309 | `sub_620FADC9` | **渐进式「整幅」（whole-image）系数解码 + IDCT 输出**。先空转驱动 `a1[99][0]`（`decompress_onepass`）直到输入扫描号追上；然后按 component 双层循环：用 `a1[1]->[32]`（`access_virt_barray`）取该 comp 的虚拟块数组 `v64`，按 `v90`（末行取剩余块数，否则满宽）、`v92`（是否末行）、`v94`（是否首行）做**三方向邻块取样**（`v16`=左邻、`v91`=当前、`v17`=右邻；`v70/v72` 指向上下邻行 `±64`），再以 **`sub_620ED1D7(当前块, 临时块, 1)`（`memcpy` 128 B）** 拷出当前块，随后对 `v93[1..5]` 五个**平滑系数**（4 邻块差分）分别按 `36`/`9`/`5` 倍权重、`<<7`/`<<8` 定标、`1<<bits -1` 限幅算出修正量填进临时块的 `v55/v57/v59/v58/v56`，最后 `v60(a1, comp, 临时块, out, offset)` 输出。**这是 libjpeg 的 `smoothed` 系数解码（对应 `jpeg_decompress_struct` 的 `do_block_smoothing`），不是普通 IDCT 路径。** | verified |
| `0x620FB2E6` | 59 | `sub_620FB2E6` | **渐进式系数控制器的「路径选择」**：若 `[+16]` 非 0，则当 `cinfo->progressive_mode` 且 `0x620FACE6` 返回非 0 时装 `0x620FADC9`（整幅平滑路径），否则装 `0x620FAB80`（逐行消费者路径）进 `[+12]`；最后 `cinfo->output_iMCU_row = 0`。 | verified |
| `0x620FB321` | 248 | `sub_620FB321` | **DCT 系数控制器初始化**（`jdcoefct.c: jinit_d_coef_controller`）。`alloc_small` 申请 116 字节 `my_coef_controller`；`[0]=0x620FA7F4`、`[2]=0x620FB2E6`、`[28]=0`。**渐进分支**（`a2 != 0`）：逐 component 用 `sub_620ED178`（向上取整除法）算 `blocks_in_MCU` 与 `blocks_per_row`，再 `a1[1]->[20]`（`alloc_barray`）申请每行块缓冲，指针连成 `[4] = v3+18` 的数组；装 `[1]=0x620FA9E1`、`[3]=0x620FAB80`。**非渐进分支**：`alloc_small` 申请 1280 字节单块缓冲，切成 10 份各 128 字节连成 `[8..]` 数组；装 `[1]=0x620FA9DE`（空）、`[3]=0x620FA804`、`[4]=0`。 | verified |
| `0x620FB419` | 426 | `sub_620FB419` | **从 DHT 段的 `bits[]`/`huffval[]` 构造解码查找表**（`jdhuff.c: jpeg_make_d_derived_tbl`）。先在栈上按 `bits[1..16]` 把 `huffval` 展开成长度序列 `v29[]`（`memset32` 批量填 `i|(i<<8)`），再扫一遍算每码长的**起始码 `v28[]`**（`v13` 逐级 `*2`），填 `tbl->mincode[17]`/`maxcode[18]`/`valoffset[17]` 三个数组；`maxcode[17] = 0xFFFFF`（`HUFF_DECODE` 的快路径哨兵），`valptr[]` 清零。最后 8 轮按 `1<<j` 生成**快查表**（`v3[53..]` 存 `look_nbits`、`v3[1236..]` 存 `look_sym`），逐项填 `tbl->look_nbits` / `look_sym` —— 即 `jdhuff.c` 的 8-bit lookahead 表。 | verified |
| `0x620FB5C3` | 234 | `sub_620FB5C3` | **位缓冲填充**（`jdhuff.c: fill_bit_buffer` 的 `CHECK_BIT_BUFFER` 宏展开）。核心循环：`a3 >= 25` 直接返回 1（已有 ≥25 位）；否则从 `next_input_byte` 取字节并 `a2 = v7 | (a2<<8)`、`a3 += 8`；遇到 `0xFF` 则连续跳过多余填充字节（**`while (v9 == 255)`**），遇 `0x00` 视为 `0xFF`（转义）；若输入耗尽调 `source->fill_input_buffer`（`a1[7]+5` 的 `[12]`）续填；`a3 >= a4` 时提前返回 1；若 `!*a1[8]` 则报 **`msg_code = 113`（`JERR_BAD_DHT_COUNTS` 族）** 并 `error_exit`。 | verified |
| `0x620FB6AD` | 234 | `sub_620FB6AD` | **从位流解出一个 Huffman 符号**（`jdhuff.c: HUFF_DECODE` 宏的慢路径）。先取 `a5` 位得 `v9 = ((1<<a5)-1) & (v7>>(v8-a5))`；若 `v9 > maxcode[a5]` 则进入**逐位扩展循环**：每次位不足就再 `fill_bit_buffer`，`v9 = (v7 >> --v8) & 1 | (2*v9)`，`++v12`，直到 `v9 <= maxcode[v12]`。命中后若 `v12 <= 16` 返回 `valptr[v12] + v9 - valoffset[v12]`…（实为 `huffval[valoffset]` 索引）；否则报 **`msg_code = 114`**。同时把 `a1[3]`（get_buffer）与 `a1[6]`（bits_left）写回。 | verified |
| `0x620FB797` | 94 | `sub_620FB797` | **Huffman 解码器「start pass」**：累加位计数 `marker->[88] += bits_left/8`、清 `bits_left`；调 `a1[100]->[8]`（`start_iMCU_row`）；成功则按 `comps_in_scan` 清 `dc_data[comp]` 指针数组（`[32..]`），置 `next_restart_num = cinfo->restart_interval`（`[48]=a1[63]`），清 `[24]`。等价 `jdhuff.c: start_pass_huff_decoder`。 | verified |
| `0x620FB7F5` | 973 | `sub_620FB7F5` | **顺序（baseline）模式单 MCU 解码主循环**（`jdhuff.c: decode_mcu`）。取 `entropy` 与 `cinfo->src` 状态进 `v38/v39`；逐 MCU（`a1[79]` 个）按 component 判定：若该 comp `[48]`（`component_needed`）则先解 **DC 差分符号**（`maxcode` 快查 + `HUFF_EXTEND` 的 `dword_62115288[]`/`dword_621152C8[]` 符号扩展表），`*v21 += v18`、`*v50 = *v21`（累加到 `last_dc_val`）；若 `comp->[36] > 1`（`DCT_h_scaled > 1`）再按 `v26>>4`/`v26&0xF` 解 **AC run/length**，用 `dword_621147A0[]`（**zigzag 表**）查真实系数位置写 `v50[zigzag[i]]`，`i += run` 直到 `i >= 64`。否则走纯 AC 循环（`for(i=1;i<64;)`）。全程位读用 `0x620FB5C3`/`0x620FB6AD`，末尾回写 `get_buffer`/`bits_left`/`last_dc_val[]` 并 `--restarts_to_go`。 | verified |
| `0x620FBBC2` | 303 | `sub_620FBBC2` | **Huffman 解码器初始化/重起始**（`jdhuff.c: start_pass_huff_decoder` 的入口校验）。若 `restart_interval == 0 || Ss != 63 || Se || Ah` 组合非法则报 **`msg_code = 118`**（`JERR_BAD_SOF_LENGTH` 族）；随后逐 component 取 `dc_tbl_no`(`[20]`)/`ac_tbl_no`(`[24]`)，越界（`>=4`）或 `dc_tbls[]`(`a1[40+v]`)/`ac_tbls[]`(`a1[44+v]`) 为空则报 **`msg_code = 49`**（`JERR_BAD_SAMPLING`）并把出错的表号写进 `err->msg_parm.i[0]`；合法则调 `0x620FB419` 为其构造 `derived_tbl`。末尾清 `bits_left`/`get_buffer`/`next_restart_num` 等。 | verified |
| `0x620FBCF1` | 58 | `sub_620FBCF1` | **顺序式 Huffman 解码器初始化**：`alloc_small(88)` 建 `huff_entropy_decoder`，`[0]=0x620FBBC2`（start pass）、`[1]=0x620FB7F5`（decode_mcu）；随后 4 轮把 `[13..]` 与 `[17..]`（`dc_data`/`ac_data` 指针数组）清零。`cinfo->[404] = v1` 挂上。 | verified |
| `0x620FBD2B` | 91 | `sub_620FBD2B` | **渐进式路径下的 iMCU 行起点**：`marker->[88] += bits_left/8`、清 `bits_left`；调 `a1[100]->[8]`；成功则清 `ac_data[comp]`（`[36..]`）与 `[32]`，置 `[52] = cinfo->restart_interval`（`a1[63]`）、清 `[24]`。与 `0x620FB797` 同构但清的是 AC 侧。 | verified |
| `0x620FBD86` | 509 | `sub_620FBD86` | **渐进式 DC 首次扫描的 MCU 解码**（`jdhuff.c: decode_mcu_DC_first`）。逐 MCU 按 component 取 `dc_derived_tbl`（`v4[comp[20]+14]`），先解 DC 差分符号（`maxcode` 快查 + `dword_62115370[]`/`dword_621153B0[]` 符号扩展）；`v17 += v14`、`v18 = *v17 << Al`（`v28 = cinfo->Al`）、`*v27 = v18` —— **`<<Al` 是渐进式首扫的关键**。全程 `0x620FB5C3` 续位 / `0x620FB6AD` 慢路径。末尾回写位状态与 `last_dc_val[]`，`--restarts_to_go`。 | verified |
| `0x620FBF83` | 553 | `sub_620FBF83` | **渐进式 DC 精化扫描的 MCU 解码**（`jdhuff.c: decode_mcu_DC_refine`）。带 `v4[8]`（`eobrun`）状态：非 0 时 `v6 = eobrun-1` 直接跳过整段；否则逐 MCU 按 component 取 DC 表，解 1 bit，`*v17 += v14`（只加最低位），`v18 = *v17 << Al`，写 `*v27`。末尾回写 `eobrun`/位状态/`last_dc_val[]`。 | verified |
| `0x620FC1AC` | 226 | `sub_620FC1AC` | **渐进式 AC 首次扫描的 MCU 解码**（`jdhuff.c: decode_mcu_AC_first`）。取 `ac_derived_tbl`，解 `v35>>4`（run）与 `v35&0xF`（length）；length 非 0 时 `i += run`、读 `length` 位并按 `dword_62115288`/`dword_621152C8` 符号扩展，写 `v50[zigzag[i]] = v << Al`；length==0 且 `run==15` 则 `i += 15`（ZRL），否则终止本块。 | verified |
| `0x620FC28E` | 878 | `sub_620FC28E` | **渐进式 AC 精化扫描的 MCU 解码**（`jdhuff.c: decode_mcu_AC_refine`，全库最绕的一段）。维护 `eobrun`（`v4[8]`）与 `correction_bits`（`v4[10]`）两个跨 MCU 状态；对每个非零系数：若 `|coef|` 的当前位已置则发 correction bit（`1<<Al`），否则读 1 bit 决定是否加 `±(1<<Al)`；用 `v4[11]` 做「本 MCU 已处理系数位置」去重。带 `#ifdef ENABLE_...` 式的两条分支（`LABEL` 结构）分别处理 `Ss`/`Ah` 组合。末尾回写 `eobrun`/`correction_bits`/位状态。 | verified |
| `0x620FC5FC` | 675 | `sub_620FC5FC` | **渐进式 Huffman 熵解码的「start pass」总选择器**（`jdhuff.c: start_pass_phuff_decoder`）。先校验 `Ss/Se/Ah/Al` 四元组（`a1[90..93]`）：`Ss>Se || Se>=64 || comps_in_scan!=1（非 DC 扫描时）|| Ah != Al-1（精化扫描时）|| Al>13` 任一成立则报 **`msg_code = 14`（`JERR_BAD_PROGRESSION`）** 并把四个参数写进 `err->msg_parm`。然后逐 component 校验对应 `dc_tbls`/`ac_tbls` 存在且 `coef_bits[]`(`[35]+idx<<8`) 有效（否则报 **`msg_code = 111`**，带 comp/coef 号），并把这些 `coef_bits` 置为 `Al`。**最后按 `(Se, Ss, progressive)` 四种组合装四个不同的 `decode_mcu` 函数指针**：`Se==0 && !SS`→`0x620FBD86`、`Se==0 && SS`→`0x620FC28E`→（实为 `0x620FC1AC`）、`Se>0 && !SS`→`0x620FBF83`、`Se>0 && SS`→`0x620FC28E`。再逐 component 用 `0x620FB419` 为其 DC/AC 表构造 `derived_tbl`（按 `comps_in_scan==1` 选 DC 或 AC），并清 `eobrun`/`restart` 状态。 | verified |
| `0x620FC89F` | 97 | `sub_620FC89F` | **渐进式 Huffman 解码器初始化**：`alloc_small(80)` 建结构，`[0]=0x620FC5FC`；`[14..17]`（`eobrun`/`correction_bits` 等）清零；再 `alloc_small(num_components << 8)` 申请 `coef_bits[][]` 二维表（每 comp 256 项），逐 comp `memset(0xFF)` 置 -1（表示「该系数尚未解」）。 | verified |
| `0x620FC900` | 439 | `sub_620FC900` | **IDCT 初始化：按 `DCT_h_scaled` 选例程 + 量化表预处理**（`jidctint.c: jinit_inverse_dct` + `start_pass`）。逐 component 读 `[36]`（`DCT_scaled_size`）：1→`sub_6210284B`、2→`sub_6210268D`、4→`sub_62102378`、8→按 `dct_method`(`a1[17]`) 选 `sub_62102888`（islow）/`sub_621028D4`（ifast）/`sub_62102920`（float），其它报 **`msg_code = 6`（`JERR_BAD_PRECISION`）**。确定例程后再按 `quantize` 复用状态在 `dword_621153F0`（**64 个 int16**）与 `dword_62115470`（**64 个 double**）之间转换：`method==1` 做定点 `(a*b+2048)>>12`；`method==2` 做 `double` 外积生成 float 表；`method==0` 直接 `int16` 拷贝。 | verified |
| `0x620FCAB7` | 116 | `sub_620FCAB7` | **IDCT 模块初始化外壳**：`alloc_small(84)` 建结构，`[0]=0x620FC900`；逐 component 用 `alloc_small(256)` 申请量化表缓冲并 `memset(0)`，把指针存进 `cinfo->comp_info[i]->quant_table`（`+80`），同时把方法表 `[11..]` 置 -1。 | verified |
| `0x620FCB2B` | 101 | `sub_620FCB2B` | **后处理：单块行搬运**（`jdpostct.c: post_process_1pass` 的单行分支）。算 `v10 = min(a7 - *a6, buffer->[16])`，调 `a1[103]->[4]`（`color_converter`）做 `(a1, in, out, …, buffer, &produced, v10)`；再把已产生量 `a1` 从 `a5 + 4*consumed` 搬到输出，`*a6 += produced`。 | verified |
| `0x620FCB90` | 144 | `sub_620FCB90` | **后处理：从虚拟数组（`whole_image`）取整行**（`jdpostct.c: post_process_data`）。若 `[+24]` 为空则先用 `mem->[28]`（`access_virt_barray`）取第 `[16]`/`[32]` 行；记 `v11 = 已用块数`，调 `a1[103]->[4]`（`color_converter`）搬 `[+32]` 个块进输出；若产生量超过 `v11`，把多出的 `v12` 块用 `a1[105]->[4]`（`zero_fill`）填 0；块行满则 `[+20] += row_width`、清零并返回。 | verified |
| `0x620FCC20` | 140 | `sub_620FCC20` | **后处理：两趟（`whole_image`）输出**（`jdpostct.c: post_process_2pass`）。与 `0x620FCB90` 同构但用 `min([+16]-[+24], a7-*a6, cinfo->[24]-[+20])` 三重裁剪，把 `[+12]+4*[+24]` 起 `v8` 个 block 经 `a1[105]->[4]` 搬到 `a5+4**a6`；块行满则前进。 | verified |
| `0x620FCCAC` | 166 | `sub_620FCCAC` | **后处理模块的「start pass」：按输出模式选函数**（`jdpostct.c: start_pass_dpost`）。`a2==2` → 装 `0x620FCB2B`（单块行直通）；`a2==3` → 装 `0x620FCB90`（虚拟数组）；其它 → 报 **`msg_code = 4`（`JERR_OUT_OF_MEMORY`？实为 BAD_MODE 族）**。`a2==0` 时若 `cinfo->quantize_colors` 则装 `0x620FCB2B` 并确保 `[+12]` 缓冲存在（`mem->[28]` 申请）；否则装 `cinfo->[412]->[+4]`（默认直通）。末清 `[+24]/[+20]`。 | verified |
| `0x620FCD52` | 131 | `sub_620FCD52` | **后处理控制器初始化**（`jdpostct.c: jinit_d_post_controller`）。`alloc_small(28)` 建结构，`[0]=0x620FCCAC`；若 `cinfo->quantize_colors` 则按 `need_full_buffer`（`a2`）二选一：`true` 用 `mem->[16]`（`alloc_barray`）申请 `row_width_in_blocks * num_components` 的整行缓冲存 `[2]`；`false` 用 `mem->[8]`（`alloc_large`）申请 `row_width * num_components` 存 `[3]`。块行宽度 `[4] = cinfo->[272]`。 | verified |
| `0x620FCDD5` | 26 | `sub_620FCDD5` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620FCDEF` | 198 | `sub_620FCDEF` | [库] CRT/STL 运行库代码（198B） | library |
| `0x620FCEB5` | 11 | `sub_620FCEB5` | [库] CRT/STL 运行库代码（11B） | library |
| `0x620FCEC0` | 8 | `sub_620FCEC0` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620FCEC8` | 221 | `sub_620FCEC8` | [库] CRT/STL 运行库代码（221B） | library |
| `0x620FCFA5` | 87 | `sub_620FCFA5` | [库] CRT/STL 运行库代码（87B） | library |
| `0x620FCFFC` | 106 | `sub_620FCFFC` | [库] CRT/STL 运行库代码（106B） | library |
| `0x620FD066` | 164 | `sub_620FD066` | [库] CRT/STL 运行库代码（164B） | library |
| `0x620FD10A` | 263 | `sub_620FD10A` | [库] CRT/STL 运行库代码（263B） | library |
| `0x620FD211` | 449 | `sub_620FD211` | [库] CRT/STL 运行库代码（449B） | library |
| `0x620FD3D2` | 176 | `sub_620FD3D2` | [库] CRT/STL 运行库代码（176B） | library |
| `0x620FD482` | 107 | `sub_620FD482` | [库] CRT/STL 运行库代码（107B） | library |
| `0x620FD4ED` | 35 | `sub_620FD4ED` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620FD510` | 306 | `sub_620FD510` | [库] CRT/STL 运行库代码（306B） | library |
| `0x620FD642` | 1 | `nullsub_12` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620FD643` | 316 | `sub_620FD643` | [库] CRT/STL 运行库代码（316B） | library |
| `0x620FD9E9` | 542 | `sub_620FD9E9` | [库] CRT/STL 运行库代码（542B） | library |
| `0x620FDC07` | 289 | `sub_620FDC07` | [库] CRT/STL 运行库代码（289B） | library |
| `0x620FDD28` | 176 | `sub_620FDD28` | [库] CRT/STL 运行库代码（176B） | library |
| `0x620FDDD8` | 21 | `sub_620FDDD8` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620FDDED` | 166 | `sub_620FDDED` | [库] CRT/STL 运行库代码（166B） | library |
| `0x620FDE93` | 49 | `sub_620FDE93` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620FDEC4` | 342 | `sub_620FDEC4` | [库] CRT/STL 运行库代码（342B） | library |
| `0x620FE01A` | 486 | `sub_620FE01A` | [库] CRT/STL 运行库代码（486B） | library |
| `0x620FE200` | 117 | `sub_620FE200` | [库] CRT/STL 运行库代码（117B） | library |
| `0x620FE275` | 108 | `sub_620FE275` | [库] CRT/STL 运行库代码（108B） | library |
| `0x620FE32D` | 824 | `sub_620FE32D` | 二遍量化器的 **`update_box()`**：给定一个 box（6 个边界 + 体积），在 5:6:5 直方图里收缩四个边界到第一个非空 cell，并累加 `vol`。四段同构的双层 `while (!*ptr++)` 扫描分别推进 `c0min/c0max/c1min/c1max`，尾部再算 `c2min/c2max` 与体积。 | verified |
| `0x620FE665` | 339 | `sub_620FE665` | **`median_cut()`**：对 box 表做贪心二分——每个 box 按加权最长轴（`16*(c0max-c0min)` / `12*(c1max-c1min)` / `8*(c2max-c2min)`，R/G/B 权重 16:12:8）切在中间，两侧各跑 `update_box`，直到到达 `desired_colors`。返回值是最终 box 数。 | verified |
| `0x620FE7B8` | 312 | `sub_620FE7B8` | **`compute_color()`**：遍历 box 内所有非空直方图 cell，按 cell 计数加权累加三通道，最后写 `colormap[0..2][icolor]`。**四舍五入用 `((total>>1) + sum) / total`，与 IJG `jquant2.c` 的写法逐字符一致。** | verified |
| `0x620FE8F0` | 141 | `sub_620FE8F0` | **`select_colors()`**：用 `cinfo->[1]`（`mem->alloc_small`，签名 `(cinfo,1,32*n)`）申请 box 表，初始化第 0 个 box 为**全色域 `(0,31) (0,63) (0,31)`**，然后 `update_box` → `median_cut` → 对每个 box `compute_color`，最后把 box 数写入 `cquantize+112`，并把 `msg_code` 置 95 / 数量写回 `cinfo->[0]+24`。 | verified |
| `0x620FE97D` | 384 | `sub_620FE97D` | **`find_nearby_colors(cinfo, minc0, minc1, minc2, colorlist[])`**：在色域里按距离给出候选色列表。栈上 `_DWORD v27[256]` 是 `JSAMPLE colorlist[MAXNUMCOLORS]`；距离用**平方加权**：`v12 = 2*(d0)^2`、`v13 = (d1)^2*…`，与 jquant2 的 `R_DIST` 权重一致。 | verified |
| `0x620FEAFD` | 282 | `sub_620FEAFD` | **`find_best_colors(cinfo, minc0, minc1, minc2, numcolors, colorlist[], bestcolor[])`**：对每个候选色算完整距离，维护 256 项 `bestcolor[]`。栈上 `_DWORD v17[128]` 被 `memset32(...,0x7FFFFFFF,0x80)` 初始化为最大距离。 | verified |
| `0x620FEC17` | 208 | `sub_620FEC17` | **`fill_inverse_cmap(cinfo, c0, c1, c2)`**：把反查表的一个 `16x16` cell 块填满。先 `find_nearby_colors` 再 `find_best_colors`，最后把 4x8 个 `*result++ = *v6++ + 1` 写进反查表（`+1` 是「0 = 未初始化」的哨兵偏移）。 | verified |
| `0x620FECE7` | 169 | `sub_620FECE7` | **`pass2_no_dither(cinfo, input_buf, output_buf, num_rows)`**：二遍量化的**无抖动**输出路径。逐像素取 `c0>>3, c1>>2, c2>>3` 查反查表 cell，若为 0 则现调 `fill_inverse_cmap` 补格子，再写调色板索引。 | verified |
| `0x620FED90` | 622 | `sub_620FED90` | **`pass2_fs_dither(...)`**：二遍量化的 **Floyd-Steinberg 误差扩散**输出路径。`a1[105]` = `cquantize`，读 `[+36]` 的 `on_odd_row` 标志切换蛇形扫描方向（`v40 = -1` 反向），误差累加到 `fserrors` 后按 7/3/5/1 分配。 | verified |
| `0x620FEFFE` | 144 | `sub_620FEFFE` | **`init_error_limit()`**：申请 `2044` 字节并把指针偏到 `+1020`（512 项的对称中心），然后**从中心向两侧对称填表**：0,±1,±2,…,±15；±16…±47 每两格加一；47 之后**斜率归零**（饱和）→ 这正是「误差限幅传递函数」。 | verified |
| `0x620FF08E` | 34 | `sub_620FF08E` | `start_pass` 包装：把 `cinfo->[105]->[16]`（`cquantize` 的直方图行表）取出来存 `cinfo+116`（`cinfo->colormap` 换个槽位），调 `select_colors(cinfo, cquantize->[20])`（= `desired_number_of_colors`），置 `cquantize+28 = 1`（要求重建）。 | verified |
| `0x620FF0B0` | 1 | `nullsub_13` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620FF0B1` | 258 | `sub_620FF0B1` | **`start_pass_2_quantizer(cinfo, is_pre_scan)`**：按 prescan/pass2 二选一装函数指针 —— prescan 装 `0x620FE275` + `0x620FF08E`；pass2 按 `cinfo->[19]==2` 装 `0x620FED90`（FS 抖动）或 `0x620FECE7`（无抖动）。随后做范围校验（`msg_code=55` 上下界 1..256、`msg_code=56` 上限 256）并清 32 条历史缓冲。 | verified |
| `0x620FF1B3` | 15 | `sub_620FF1B3` | `*(cinfo->[105] + 28) = 1` —— 只置「需重建」标志，返回 `cquantize` 指针。 | verified |
| `0x620FF1C2` | 275 | `sub_620FF1C2` | **`finish_pass_2_quantizer`**：`start_pass(cinfo, is_pre_scan=false)` → 若 `cquantize->[36]`（`on_odd_row`）就重排误差表 → 若需重建则重跑 `select_colors` 并重分配直方图。 | verified |
| `0x620FF2D5` | 203 | `sub_620FF2D5` | 计算「每个分量的级数」：从 `n=2` 起找最小 n 使 `n^num_components > desired_colors`，然后 `memset32(table, n-1, num_components)`（每分量 n-1 级），再用**混合基计数器**一路乘到 `v15`。`cinfo->[10]==2` 时按 `dword_621155B0[]` 的**优先分量顺序**分配级数。 | verified |
| `0x620FF3CC` | 301 | `sub_620FF3CC` | 调 `0x620FF2D5` 得到每分量级数，把结果写进 `cinfo->[0]+24`（`msg_code=93`/`94` 二选一），再 `alloc_small(cinfo,1,级数*分量数)` 申请索引表并逐分量填。 | verified |
| `0x620FF4F9` | 299 | `sub_620FF4F9` | 按级数建立「分量值 → 调色板」映射表。`cinfo->[19]==1` 时 `v14 = 510`（`2*MAXJSAMPLE`，即先加 255 偏移），并对每级做 `(v4+254)/(2*v4-2)` 的中点/端点切分。 | verified |
| `0x620FF686` | 197 | `sub_620FF686` | 为每个分量查/建 1024 字节的抖动表：先在已分配表里找相同级数复用（`v3 != *v5` 线性查找），没有就 `alloc_small(cinfo,1,1024)` 并按 `dword_621154B0` 的模板生成 16x16 有序抖动矩阵。 | verified |
| `0x620FF74B` | 136 | `sub_620FF74B` | 单像素级有序抖动量化：把每分量值查表后求和，落到调色板索引。 | verified |
| `0x620FF7D3` | 141 | `sub_620FF7D3` | 整行量化变体 0：三通道各取一张 `cinfo->[105]->[0..2]` 表相加后写索引。 | verified |
| `0x620FF860` | 235 | `sub_620FF860` | 整行量化变体 1：先 `memset` 目标行，再按分量用 `[6]/[13]/[12]` 多张表叠加。 | verified |
| `0x620FF94B` | 255 | `sub_620FF94B` | 整行量化变体 2：用 `[6]`（三张一维表）+ `[12]/[13]/[14]/[15]`（四张按 `<<6` 偏移的抖动偏移表）四路叠加。 | verified |
| `0x620FFA4A` | 388 | `sub_620FFA4A` | 整行量化变体 3（最复杂）：带 `cquantize+84` 的蛇形行标志，反向时 `v9 += v28-1; v8 += v30*(v28-1); v24 = -v30` —— 与 `pass2_fs_dither` 同一套蛇形逻辑，但走 **1-pass 有序抖动**。 | verified |
| `0x620FFBCE` | 54 | `sub_620FFBCE` | 对每个分量 `alloc_small(cinfo,1,2*cinfo->[23]+4)` 一行抖动缓冲，存 `cquantize+68`。 | verified |
| `0x620FFC04` | 202 | `sub_620FFC04` | **`start_pass_1_quant`**：按 `cinfo->[19]` 选输出路径 —— 1 → `0x620FF94B`（3 分量）/`0x620FF860`（其它）；2 → `0x620FFA4A`（抖动）；3 → 直通；其它 → `msg_code=47`。同时清每分量的抖动行缓冲。 | verified |
| `0x620FFCCE` | 1 | `nullsub_14` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620FFCCF` | 20 | `sub_620FFCCF` | 置 `msg_code = 45` 并调 `error_exit` —— 纯错误桩。 | verified |
| `0x620FFCE3` | 135 | `sub_620FFCE3` | **`jinit_1pass_quantizer`**：`alloc_small(cinfo,1,88)` 建 `cquantize`，装方法表 `[0]=start_pass`、`[2]=noop`、`[3]=error_stub`；校验 `num_components <= 4`（`msg_code=54`，对应 jquant1 的 `MAX_Q_COMPS 4`）与 `desired_colors <= 256`（`msg_code=56`）；然后 `build_color_map` + `build_dither_matrix`。 | verified |
| `0x620FFD6A` | 107 | `sub_620FFD6A` | 复位 `strm` 状态机：`if (state->[15]) *a3 = state->[15]`（回传 `adler`）；`mode 4/5` 时归还 window（`zfree`）；`mode 6` 时 `sub_62103299`（= `inflate_blocks_free`）；`state->[13]=[12]=[10]`（`total_out=total_in=0`），`mode=0`，`state->[7]=[8]=0`，最后清 `state->[14]`（`check`）回调。 | verified |
| `0x620FFDD5` | 141 | `sub_620FFDD5` | **`inflateInit2_` 的分配段**：`zalloc(1,64)` 建 `inflate_state`，再 `zalloc(8,1440)` 建 window（`1440 = 5760/4` 而 5760 字节 ≈ 32K window 的某分块），`zalloc(1,windowBits)` 建 `window`；任一失败则 `zfree` 回滚。`state->[14] = a2`（`zfree` 回调），最后 `inflateReset`。 | verified |
| `0x620FFE62` | 1907 | `sub_620FFE62` | **zlib 的 `inflate()` 主循环**：`HEAD`→`FLAGS`→`TIME`→`OS`→`EXLEN`/`EXTRA`/`NAME`/`COMMENT`/`HCRC`→`DICTID`→`TYPE`→`STORED`/`TABLE`/`LENLENS`/`CODELENS`/`LEN_`/`LEN`/`LENEXT`/`DIST`/`DISTEXT`/`MATCH`/`LIT`/`CHECK`/`DONE`/`BAD`/`MEM`/`SYNC` 全状态。**四条错误字符串是本函数内联的 `.rdata` 引用**：`"invalid block type"`、`"invalid stored block lengths"`、`"too many length or distance symbols"`、`"invalid bit length repeat"` —— 这四句是 zlib 1.1.x `inflate.c` 的原文，一字不差。 | verified |
| `0x621005FD` | 52 | `sub_621005FD` | 连调三次 `zfree`（`strm->[36]`）：先释放 `state->[10]`（`head`）、再 `state->[9]`、再 `state` 本身 —— 正是 `inflateEnd` 的三次释放序列。 | verified |
| `0x62100631` | 49 | `sub_62100631` | `qmemcpy(strm->[40], a2, a3)` 后把 `[52]` 和 `[48]` 都设为 `[40] + a3` —— 把 `next_out`/`avail_out` 之类的双指针同步到拷贝末尾。对应 zlib `inflateSetDictionary` 的窗口装载段。 | verified |
| `0x62100662` | 13 | `sub_62100662` | `return *a1 == 1;` —— 查 `strm->state->mode == HEAD`。 | verified |
| `0x6210066F` | 281 | `sub_6210066F` | **zlib 的 `adler32()`**：`s1 |= s2 << 16` 拆分；按 zlib 的 **NMAX = 5552**（`0x15B0`）分块，内层 **16 字节展开的手工累加链**（`v9 = *v3 + v4; v10 = v9 + v5; ...` 一直链到第 16 字节），最后 `s1 %= 65521`（`0xFFF1`）。 | verified |
| `0x62100788` | 6 | `sub_62100788` | [库] CRT/STL 运行库代码（6B） | library |
| `0x6210079F` | 16 | `sub_6210079F` | zlib `zutil.c` 的 `zcalloc(opaque, items, size)`：`return calloc(items, size)`。IDA 未把它识别成 `proc`，因为它是 `jmp` 尾巴/共享桩。 | verified |
| `0x621007AF` | 11 | `sub_621007AF` | zlib `zutil.c` 的 `zcfree(opaque, ptr)`：`free(ptr)`。 | verified |
| `0x621007CE` | 413 | `sub_621007CE` | **对 4 个 float 并行求 `2^x`/`e^x` 的 SSE 例程**：先 `andnot` 取符号位、`cmple` 分正常/次正常两路，正常路把尾数平方两次（`v7=v4*v4; v8=v7*v7`）后套 **5 阶 Horner 多项式**（系数常量 `xmmword_62125340..62125390` 六组），最后 `sub_ps` 拼回结果。 | verified |
| `0x62100A80` | 371 | `sub_62100A80` | 同 `0x621007CE` 的另一变体：多了 `_mm_cvt_ps2pi` / `_m_pslldi` 的**整数指数提取**（`v7[2] = psll(v17, 31)` 取符号位构造 2^n 缩放因子），并读 `dbl_621253D0` 做 `f - n*d` 的 Cody-Waite 归约。 | verified |
| `0x62100C00` | 398 | `sub_62100C00` | **向量化对数**：`and` 出指数域与尾数域，`v8 = m*C + C'` 后 `v9 = C*(v8 - C')` 取整数部分，`v10..v14` 三级 `_mm_shuffle_ps(...,57)` 的级联减法（Cody-Waite 三/四级归约），尾部 `<<30` 的定点指数重组。 | verified |
| `0x62100D90` | 492 | `sub_62100D90` | 同 `0x62100C00` 的变体，四阶归约（`xmmword_62121560..62121590` 四组系数），并把结果写回 `*a3`。 | verified |
| `0x62100F80` | 1254 | `sub_62100F80` | [库] CRT/STL 运行库代码（1254B） | library |
| `0x62101470` | 232 | `sub_62101470` | [库] CRT/STL 运行库代码（232B） | library |
| `0x62101560` | 329 | `sub_62101560` | [库] CRT/STL 运行库代码（329B） | library |
| `0x62101780` | 245 | `sub_62101780` | [库] CRT/STL 运行库代码（245B） | library |
| `0x62101880` | 247 | `sub_62101880` | [库] CRT/STL 运行库代码（247B） | library |
| `0x62101A80` | 233 | `sub_62101A80` | [库] CRT/STL 运行库代码（233B） | library |
| `0x62101E60` | 281 | `sub_62101E60` | [库] CRT/STL 运行库代码（281B） | library |
| `0x62101F80` | 283 | `sub_62101F80` | [库] CRT/STL 运行库代码（283B） | library |
| `0x62102378` | 789 | `sub_62102378` | [库] CRT/STL 运行库代码（789B） | library |
| `0x6210268D` | 446 | `sub_6210268D` | [库] CRT/STL 运行库代码（446B） | library |
| `0x6210284B` | 61 | `sub_6210284B` | [库] CRT/STL 运行库代码（61B） | library |
| `0x62102888` | 76 | `sub_62102888` | [库] CRT/STL 运行库代码（76B） | library |
| `0x621028D4` | 76 | `sub_621028D4` | [库] CRT/STL 运行库代码（76B） | library |
| `0x62102920` | 993 | `sub_62102920` | [库] CRT/STL 运行库代码（993B） | library |
| `0x62102D01` | 52 | `sub_62102D01` | [库] CRT/STL 运行库代码（52B） | library |
| `0x62102D35` | 1340 | `sub_62102D35` | [库] CRT/STL 运行库代码（1340B） | library |
| `0x62103299` | 17 | `sub_62103299` | [库] CRT/STL 运行库代码（17B） | library |
| `0x621032AA` | 901 | `sub_621032AA` | [库] CRT/STL 运行库代码（901B） | library |
| `0x6210362F` | 127 | `sub_6210362F` | [库] CRT/STL 运行库代码（127B） | library |
| `0x621036AE` | 259 | `sub_621036AE` | [库] CRT/STL 运行库代码（259B） | library |
| `0x621037B1` | 47 | `sub_621037B1` | [库] CRT/STL 运行库代码（47B） | library |
| `0x621037E0` | 277 | `sub_621037E0` | [库] CRT/STL 运行库代码（277B） | library |
| `0x621038F5` | 1122 | `sub_621038F5` | [库] CRT/STL 运行库代码（1122B） | library |
| `0x62103D57` | 1720 | `sub_62103D57` | [库] CRT/STL 运行库代码（1720B） | library |
| `0x6210440F` | 859 | `sub_6210440F` | [库] CRT/STL 运行库代码（859B） | library |
| `0x6210476A` | 3539 | `sub_6210476A` | [库] CRT/STL 运行库代码（3539B） | library |
| `0x6210553D` | 693 | `sub_6210553D` | [库] CRT/STL 运行库代码（693B） | library |
| `0x621057F2` | 6 | `Sleep` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621057F8` | 6 | `InterlockedExchange` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621057FE` | 6 | `RtlUnwind` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105804` | 6 | `CreateThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210580A` | 6 | `GetCurrentThreadId_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105810` | 6 | `TlsSetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105816` | 6 | `ExitThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210581C` | 6 | `HeapFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105822` | 6 | `HeapAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105828` | 6 | `GetCommandLineA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210582E` | 6 | `GetVersion` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105834` | 6 | `RaiseException` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210583A` | 6 | `TlsAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105840` | 6 | `TlsFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105846` | 6 | `SetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210584C` | 6 | `TlsGetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105852` | 6 | `GetCurrentThread_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105858` | 6 | `GetProcAddress` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210585E` | 6 | `GetModuleHandleA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105864` | 6 | `ExitProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210586A` | 6 | `TerminateProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105870` | 6 | `GetCurrentProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105876` | 6 | `HeapReAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210587C` | 6 | `HeapSize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105882` | 6 | `UnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105888` | 6 | `GetModuleFileNameA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210588E` | 6 | `GetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105894` | 6 | `GetVersionExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210589A` | 6 | `HeapDestroy` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058A0` | 6 | `HeapCreate` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058A6` | 6 | `VirtualFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058AC` | 6 | `VirtualAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058B2` | 6 | `IsBadWritePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058B8` | 6 | `FatalAppExitA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058BE` | 6 | `SetHandleCount` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058C4` | 6 | `GetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058CA` | 6 | `GetFileType` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058D0` | 6 | `GetStartupInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058D6` | 6 | `FreeEnvironmentStringsA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058DC` | 6 | `FreeEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058E2` | 6 | `WideCharToMultiByte` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058E8` | 6 | `GetEnvironmentStrings` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058EE` | 6 | `GetEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058F4` | 6 | `SetUnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621058FA` | 6 | `IsBadReadPtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105900` | 6 | `IsBadCodePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105906` | 6 | `GetStringTypeA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210590C` | 6 | `GetStringTypeW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105912` | 6 | `GetCPInfo` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105918` | 6 | `GetACP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210591E` | 6 | `GetOEMCP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105924` | 6 | `LoadLibraryA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210592A` | 6 | `SetConsoleCtrlHandler` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105930` | 6 | `LCMapStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105936` | 6 | `LCMapStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210593C` | 6 | `IsValidLocale` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105942` | 6 | `IsValidCodePage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105948` | 6 | `GetLocaleInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210594E` | 6 | `EnumSystemLocalesA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105954` | 6 | `GetUserDefaultLCID` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210595A` | 6 | `GetTimeZoneInformation` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105960` | 6 | `GetLocaleInfoW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105966` | 6 | `CompareStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210596C` | 6 | `CompareStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105972` | 6 | `SetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105978` | 6 | `HeapValidate` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210597E` | 6 | `GetProcessHeap` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105984` | 6 | `DeleteFileA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210598A` | 6 | `GetTempFileNameA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105990` | 6 | `GetTempPathA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62105996` | 6 | `MapViewOfFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6210599C` | 6 | `CreateFileMappingA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059A2` | 6 | `CreateFileW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059A8` | 6 | `UnmapViewOfFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059AE` | 6 | `LockResource` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059B4` | 6 | `LoadResource` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059BA` | 6 | `SizeofResource` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059C0` | 6 | `FindResourceA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059C6` | 6 | `FindResourceW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059CC` | 6 | `IsProcessorFeaturePresent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059D2` | 6 | `DeleteObject` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059D8` | 6 | `RegCloseKey` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059DE` | 6 | `RegQueryValueExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059E4` | 6 | `RegOpenKeyA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x621059EA` | 130 | `??_L@YGXPAXIHP6EX0@Z1@Z` | [库] CRT/STL 运行库代码（130B） | library |
| `0x62105A6C` | 82 | `_sprintf` | [库] CRT/STL 运行库代码（82B） | library |
| `0x62105ABE` | 340 | `_qsort` | [库] CRT/STL 运行库代码（340B） | library |
| `0x62105C12` | 78 | `_shortsort` | [库] CRT/STL 运行库代码（78B） | library |
| `0x62105C60` | 44 | `_swap` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62105C8C` | 207 | `_ceil` | [库] CRT/STL 运行库代码（207B） | library |
| `0x62105D60` | 20 | `__CIacos` | [库] CRT/STL 运行库代码（20B） | library |
| `0x62105D74` | 9 | `_acos` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62105D7D` | 174 | `sub_62105D7D` | [库] CRT/STL 运行库代码（174B） | library |
| `0x62105E2B` | 33 | `__copysign` | [库] CRT/STL 运行库代码（33B） | library |
| `0x62105E4C` | 37 | `__chgsign` | [库] CRT/STL 运行库代码（37B） | library |
| `0x62105E71` | 22 | `__scalb` | [库] CRT/STL 运行库代码（22B） | library |
| `0x62105E87` | 231 | `__logb` | [库] CRT/STL 运行库代码（231B） | library |
| `0x62105F6E` | 661 | `__nextafter` | [库] CRT/STL 运行库代码（661B） | library |
| `0x62106203` | 20 | `__finite` | [库] CRT/STL 运行库代码（20B） | library |
| `0x62106217` | 46 | `__isnan` | [库] CRT/STL 运行库代码（46B） | library |
| `0x62106245` | 146 | `__fpclass` | [库] CRT/STL 运行库代码（146B） | library |
| `0x621062D7` | 80 | `__vsnprintf` | [库] CRT/STL 运行库代码（80B） | library |
| `0x62106328` | 120 | `_longjmp` | [库] CRT/STL 运行库代码（120B） | library |
| `0x621063A0` | 1 | `nullsub_28` | [跳板] 转发到目标函数（1B） | thunk |
| `0x621063A4` | 123 | `__setjmp3` | [库] CRT/STL 运行库代码（123B） | library |
| `0x6210641F` | 46 | `_isalpha` | [库] CRT/STL 运行库代码（46B） | library |
| `0x6210644D` | 40 | `_isupper` | [库] CRT/STL 运行库代码（40B） | library |
| `0x62106475` | 40 | `_islower` | [库] CRT/STL 运行库代码（40B） | library |
| `0x6210649D` | 40 | `_isdigit` | [库] CRT/STL 运行库代码（40B） | library |
| `0x621064C5` | 45 | `_isxdigit` | [库] CRT/STL 运行库代码（45B） | library |
| `0x621064F2` | 40 | `_isspace` | [库] CRT/STL 运行库代码（40B） | library |
| `0x6210651A` | 40 | `_ispunct` | [库] CRT/STL 运行库代码（40B） | library |
| `0x62106542` | 46 | `_isalnum` | [库] CRT/STL 运行库代码（46B） | library |
| `0x62106570` | 46 | `_isprint` | [库] CRT/STL 运行库代码（46B） | library |
| `0x6210659E` | 46 | `_isgraph` | [库] CRT/STL 运行库代码（46B） | library |
| `0x621065CC` | 40 | `_iscntrl` | [库] CRT/STL 运行库代码（40B） | library |
| `0x621065F4` | 13 | `___isascii` | [库] CRT/STL 运行库代码（13B） | library |
| `0x62106601` | 8 | `___toascii` | [库] CRT/STL 运行库代码（8B） | library |
| `0x62106609` | 61 | `___iscsymf` | [库] CRT/STL 运行库代码（61B） | library |
| `0x62106646` | 61 | `___iscsym` | [库] CRT/STL 运行库代码（61B） | library |
| `0x62106690` | 25 | `__CIpow` | [库] CRT/STL 运行库代码（25B） | library |
| `0x621066A9` | 9 | `_pow` | [库] CRT/STL 运行库代码（9B） | library |
| `0x621066B2` | 467 | `sub_621066B2` | [库] CRT/STL 运行库代码（467B） | library |
| `0x62106885` | 40 | `sub_62106885` | [库] CRT/STL 运行库代码（40B） | library |
| `0x621068AD` | 207 | `_floor` | [库] CRT/STL 运行库代码（207B） | library |
| `0x62106980` | 31 | `__aullshr` | [库] CRT/STL 运行库代码（31B） | library |
| `0x6210699F` | 280 | `__flsbuf` | [库] CRT/STL 运行库代码（280B） | library |
| `0x62106AB7` | 1825 | `__output` | [库] CRT/STL 运行库代码（1825B） | library |
| `0x621071F8` | 53 | `_write_char` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6210722D` | 49 | `_write_multi_char` | [库] CRT/STL 运行库代码（49B） | library |
| `0x6210725E` | 56 | `_write_string` | [库] CRT/STL 运行库代码（56B） | library |
| `0x62107296` | 13 | `_get_int_arg` | [库] CRT/STL 运行库代码（13B） | library |
| `0x621072A3` | 16 | `_get_int64_arg` | [库] CRT/STL 运行库代码（16B） | library |
| `0x621072B3` | 14 | `_get_short_arg` | [库] CRT/STL 运行库代码（14B） | library |
| `0x621072C1` | 84 | `__handle_qnan1` | [库] CRT/STL 运行库代码（84B） | library |
| `0x62107315` | 96 | `__handle_qnan2` | [库] CRT/STL 运行库代码（96B） | library |
| `0x62107375` | 152 | `__except1` | [库] CRT/STL 运行库代码（152B） | library |
| `0x6210740D` | 165 | `__except2` | [库] CRT/STL 运行库代码（165B） | library |
| `0x621074B2` | 691 | `__raise_exc` | [库] CRT/STL 运行库代码（691B） | library |
| `0x62107765` | 535 | `__handle_exc` | [库] CRT/STL 运行库代码（535B） | library |
| `0x6210797C` | 136 | `__umatherr` | [库] CRT/STL 运行库代码（136B） | library |
| `0x62107A04` | 40 | `__set_errno` | [库] CRT/STL 运行库代码（40B） | library |
| `0x62107A2C` | 37 | `__get_fname` | [库] CRT/STL 运行库代码（37B） | library |
| `0x62107A51` | 45 | `__errcode` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62107A7E` | 18 | `__frnd` | [库] CRT/STL 运行库代码（18B） | library |
| `0x62107A90` | 41 | `__set_exp` | [库] CRT/STL 运行库代码（41B） | library |
| `0x62107AF9` | 36 | `__set_bexp` | [库] CRT/STL 运行库代码（36B） | library |
| `0x62107B1D` | 90 | `__sptype` | [库] CRT/STL 运行库代码（90B） | library |
| `0x62107B77` | 193 | `__decomp` | [库] CRT/STL 运行库代码（193B） | library |
| `0x62107C38` | 14 | `__statfp` | [库] CRT/STL 运行库代码（14B） | library |
| `0x62107C46` | 15 | `__clrfp` | [库] CRT/STL 运行库代码（15B） | library |
| `0x62107C55` | 35 | `__ctrlfp` | [库] CRT/STL 运行库代码（35B） | library |
| `0x62107C78` | 86 | `__set_statfp` | [库] CRT/STL 运行库代码（86B） | library |
| `0x62107DDD` | 5 | `__rtonenpop` | [库] CRT/STL 运行库代码（5B） | library |
| `0x62107DE2` | 43 | `__tosnan1` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62107E89` | 10 | `__rttosnpopde` | [库] CRT/STL 运行库代码（10B） | library |
| `0x62107E99` | 1 | `chsifnegret` | [库] CRT/STL 运行库代码（1B） | library |
| `0x62107EA0` | 23 | `__startTwoArgErrorHandling` | [库] CRT/STL 运行库代码（23B） | library |
| `0x62107EB7` | 60 | `__startOneArgErrorHandling` | [库] CRT/STL 运行库代码（60B） | library |
| `0x62107F00` | 21 | `__twoToTOS` | [库] CRT/STL 运行库代码（21B） | library |
| `0x62107F15` | 23 | `__load_CW` | [库] CRT/STL 运行库代码（23B） | library |
| `0x62107F2C` | 25 | `__convertTOStoQNaN` | [库] CRT/STL 运行库代码（25B） | library |
| `0x62107F45` | 67 | `__fload_withFB` | [库] CRT/STL 运行库代码（67B） | library |
| `0x62107F88` | 22 | `__checkTOS_withFB` | [库] CRT/STL 运行库代码（22B） | library |
| `0x62107FD5` | 20 | `__check_overflow_exit` | [库] CRT/STL 运行库代码（20B） | library |
| `0x62107FE9` | 163 | `__check_range_exit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x6210808C` | 486 | `_ldexp` | [库] CRT/STL 运行库代码（486B） | library |
| `0x62108272` | 101 | `__rt_probe_read4@4` | [库] CRT/STL 运行库代码（101B） | library |
| `0x621082F1` | 69 | `__fFEXP` | [库] CRT/STL 运行库代码（69B） | library |
| `0x621083C7` | 1 | `zerotoxdone` | [库] CRT/STL 运行库代码（1B） | library |
| `0x62108412` | 1 | `_expbigret` | [库] CRT/STL 运行库代码（1B） | library |
| `0x62108431` | 13 | `_rtforexpinf` | [库] CRT/STL 运行库代码（13B） | library |
| `0x6210843E` | 67 | `__ffexpm1` | [库] CRT/STL 运行库代码（67B） | library |
| `0x62108481` | 37 | `_isintTOS` | [库] CRT/STL 运行库代码（37B） | library |
| `0x621084A6` | 1 | `_isintTOSret` | [库] CRT/STL 运行库代码（1B） | library |
| `0x621084A7` | 7 | `notanint` | [库] CRT/STL 运行库代码（7B） | library |
| `0x621084AE` | 7 | `evenint` | [库] CRT/STL 运行库代码（7B） | library |
| `0x621084B5` | 50 | `_usepowhlp` | [库] CRT/STL 运行库代码（50B） | library |
| `0x621084E7` | 304 | `__powhlp` | [库] CRT/STL 运行库代码（304B） | library |
| `0x62108617` | 101 | `__d_inttype` | [库] CRT/STL 运行库代码（101B） | library |
| `0x6210867C` | 101 | `__lseek` | [库] CRT/STL 运行库代码（101B） | library |
| `0x621086E1` | 115 | `__lseek_lk` | [库] CRT/STL 运行库代码（115B） | library |
| `0x62108754` | 101 | `__write` | [库] CRT/STL 运行库代码（101B） | library |
| `0x621087B9` | 395 | `__write_lk` | [库] CRT/STL 运行库代码（395B） | library |
| `0x62108944` | 68 | `__getbuf` | [库] CRT/STL 运行库代码（68B） | library |
| `0x62108988` | 41 | `__isatty` | [库] CRT/STL 运行库代码（41B） | library |
| `0x621089B1` | 168 | `___initstdio` | [库] CRT/STL 运行库代码（168B） | library |
| `0x62108A59` | 20 | `___endstdio` | [库] CRT/STL 运行库代码（20B） | library |
| `0x62108A6D` | 47 | `__lock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62108A9C` | 35 | `__lock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x62108ABF` | 47 | `__unlock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62108AEE` | 35 | `__unlock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x62108B11` | 89 | `_wctomb` | [库] CRT/STL 运行库代码（89B） | library |
| `0x62108B6A` | 105 | `__wctomb_lk` | [库] CRT/STL 运行库代码（105B） | library |
| `0x62108BD3` | 3 | `sub_62108BD3` | [跳板] 转发到目标函数（3B） | thunk |
| `0x62108BD6` | 208 | `__87except` | [库] CRT/STL 运行库代码（208B） | library |
| `0x62108CB0` | 279 | `unknown_libname_27` | [库] CRT/STL 运行库代码（279B） | library |
| `0x62108DC7` | 1183 | `unknown_libname_28` | [库] CRT/STL 运行库代码（1183B） | library |
| `0x62109266` | 19 | `unknown_libname_29` | [库] CRT/STL 运行库代码（19B） | library |
| `0x62109279` | 19 | `unknown_libname_30` | [库] CRT/STL 运行库代码（19B） | library |
| `0x6210948C` | 21 | `unknown_libname_39` | [库] CRT/STL 运行库代码（21B） | library |
| `0x621094A1` | 21 | `unknown_libname_40` | [库] CRT/STL 运行库代码（21B） | library |
| `0x621094B6` | 518 | `unknown_libname_41` | [库] CRT/STL 运行库代码（518B） | library |
| `0x621096BC` | 178 | `unknown_libname_42` | [库] CRT/STL 运行库代码（178B） | library |
| `0x6210976E` | 518 | `unknown_libname_43` | [库] CRT/STL 运行库代码（518B） | library |
| `0x62109974` | 181 | `unknown_libname_44` | [库] CRT/STL 运行库代码（181B） | library |
| `0x62109A3B` | 291 | `__alloc_osfhnd` | [库] CRT/STL 运行库代码（291B） | library |
| `0x62109B5E` | 124 | `__set_osfhnd` | [库] CRT/STL 运行库代码（124B） | library |
| `0x62109BDA` | 127 | `__free_osfhnd` | [库] CRT/STL 运行库代码（127B） | library |
| `0x62109C59` | 66 | `__get_osfhandle` | [库] CRT/STL 运行库代码（66B） | library |
| `0x62109C9B` | 167 | `__open_osfhandle` | [库] CRT/STL 运行库代码（167B） | library |
| `0x62109D42` | 95 | `__lock_fhandle` | [库] CRT/STL 运行库代码（95B） | library |
| `0x62109DA1` | 34 | `__unlock_fhandle` | [库] CRT/STL 运行库代码（34B） | library |
| `0x62109DC3` | 129 | `__fcloseall` | [库] CRT/STL 运行库代码（129B） | library |
| `0x62109E44` | 47 | `_fflush` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62109E73` | 46 | `__fflush_lk` | [库] CRT/STL 运行库代码（46B） | library |
| `0x62109EA1` | 92 | `__flush` | [库] CRT/STL 运行库代码（92B） | library |
| `0x62109EFD` | 9 | `sub_62109EFD` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62109F06` | 164 | `_flsall` | [库] CRT/STL 运行库代码（164B） | library |
| `0x62109FAA` | 49 | `_fclose` | [库] CRT/STL 运行库代码（49B） | library |
| `0x62109FDB` | 76 | `__fclose_lk` | [库] CRT/STL 运行库代码（76B） | library |
| `0x6210A027` | 147 | `__commit` | [库] CRT/STL 运行库代码（147B） | library |
| `0x6210A0BA` | 93 | `__close` | [库] CRT/STL 运行库代码（93B） | library |
| `0x6210A117` | 131 | `__close_lk` | [库] CRT/STL 运行库代码（131B） | library |
| `0x6210A19A` | 43 | `__freebuf` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6210A1C6` | 6 | `SetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |