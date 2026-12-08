# B007 · Iks2DGrp · CDShow 视频播放与 DirectShow 滤镜图构建 (content_key=83bdf381bc66)

- 批次 ID: B007
- content_key: 83bdf381bc66
- 模块: Iks2DGrp
- 功能域: render2d / 全屏视频播放（CDShow = DirectShow 封装）+ 通用块链表容器
- 处理函数数: 40
- 已确认: 33 / 存疑: 7
- 完成时间: 2026-12-08T10:55:00+09:00
- 执行者: wa2

## 0. 批次构成速览

| 段 | EA 范围 | 归属 | 数量 |
|---|---|---|---|
| A | `0x62081010` `0x620815C0` | CD3DCursor 静态辅助（顶点缓冲尺寸计算/分配） | 2 |
| B | `0x62081690`–`0x62081E90` | **CDShow 类**（DirectShow 全屏视频播放封装） | 18 |
| C | `0x62082020`–`0x62083440` | DirectShow **滤镜图构建**（MPEG-I Splitter→Video/Audio Decoder→Renderer→DirectSound） | 6 |
| D | `0x620836F0`–`0x62084290` | 自研 **4096 字节块链表 / 索引容器**（非 STL，见 §批次小结） | 14 |

CDShow 对象布局（由 `Release_impl` + `Load` 交叉重建，`this` 视为 DWORD 数组）：

```
+0x00 error/lastError (uint)   +0x04 flags (uint, 见下)
+0x08 HWND 父窗口              +0x24 IGraphBuilder*        (this+9? 见注)
+0x1C HRESULT                  
flags: 0x10 = movie loaded (GetMovieLoaded 取 >>4&1)
       0x20 = file 已伪装/加密（.pak 壳）
       0x02 = playing 中（Play 清除，见 0x62081BD0）
       0x01? 
```
注：伪 C 里 `*((_DWORD*)this+11..15)` 即 `+0x2C..+0x3C`，依次是
`IGraphBuilder / IMediaControl / IMediaEvent / IBaseFilter(视频窗) / IBasicAudio`（识别依据见下表证据列）。

## 函数明细

### `0x62081010` — `CD3DCursor_ComputeVertexBufSize`
- **大小**: 16 B
- **摘要**: `dword_62123080 = 6 * dword_62123084`；是 `sub_62081000` thunk 的实际目标，把光标槽位数换算成 D3D8 顶点缓冲字节数。
- **证据**: `[ASM-VERIFIED]` ASM 只有 4 条：`mov eax,[62123084] / lea eax,[eax+eax*2] / shl eax,1 / mov [62123080],eax`；`62123080` 的读者是 `CD3DCursor::SetCursor+0x6C`，直接作为 `IDirect3DDevice8` vtable+0x5C 的 CreateVertexBuffer 参数。
- **调用者**: `sub_62081000`（thunk，`.data:6211B008`）
- **置信度**: high（算术 1:1）；medium（"顶点缓冲字节数"这一语义归纳）

### `0x620815C0` — `CD3DCursor_AllocCursorBuf`
- **大小**: 16 B
- **摘要**: `dword_62123084 = sub_620AB422(0x1C4)` —— 以 452(0x1C4) 字节分配光标数据块；是 `sub_620815B0` thunk 的目标。
- **证据**: `[ASM-VERIFIED]` `push 1C4h / call sub_620AB422 / mov [62123084],eax`；`0x1C4` 也出现在 `SetCursor` 的 CreateVertexBuffer 参数里。
- **调用者**: `sub_620815B0`（thunk，`.data:6211B004`）
- **置信度**: high

### `0x62081690` — `CDShow_Release_impl`
- **大小**: 291 B
- **摘要**: CDShow 的统一资源释放：可选恢复父窗口尺寸 → 逐个 COM 接口 Release 并置空 → `sub_62083440` 拆掉滤镜链表 → 关两个 HANDLE（线程+事件）→ 若文件被伪装(flag 0x20)则再 `CamouflageFile(...,1)` 还原 → 清 0x10/0x20 标志。
- **证据**: `[ASM-VERIFIED]` 有 SEH 帧；按 vtable 偏移 `+36/+76/+8/+64` 依次调用后写 0；`CloseHandle` 两次；末尾 `and flags,~0x20`、`and al,0xEF` 清 0x10。窗口恢复用 `GetWindowRect`+`SetWindowPos(...,0x60)`（SWP_NOZORDER|SWP_NOACTIVATE）。
- **调用者**: `CDShow::EndMovie`、`CDShow::Load` 的失败路径（LABEL_33）
- **置信度**: high

### `0x620817C0` — `CDShow_SetParentState`
- **大小**: 34 B
- **摘要**: 记录父 HWND 到 `+0x20`；若 `a2==NULL` 则写错误码 `0x510B0000`(1359678208) 并返回 -1。
- **证据**: `[ASM-VERIFIED]` 5 条指令 + 错误码立即数。错误码体系：`0x510B0000` = E_INVALIDARG 风格自定义值。
- **调用者**: 无（vtable `off_621190A8` 槽位，导出符号）
- **置信度**: high

### `0x620817F0` — `CDShow_Load`
- **大小**: 802 B
- **摘要**: 载入并初始化全屏影片：建 `IGraphBuilder`(CLSID `0E436EBB-524F-11CE-9F53-0020AF0BA770` = Filter Graph Manager)，依次 QueryInterface 出 `IMediaControl/IMediaEvent/IVideoWindow/IBasicAudio`（IID 见证据），**若扩展名 == `.pak` 则先"伪装解密"文件**，`MultiByteToWideChar` 后 `RenderFile`，把视频窗绑到父 HWND、设 `18502` 窗口样式、起 `MovieWork` 工作线程。
- **证据**: `[ASM-VERIFIED]`
  - `rclsid` = `0E436EBB-524F-11CE-...`（Filter Graph Manager），`riid` = `56A868A9-0AD4-11CE-...` = **IGraphBuilder**
  - `dword_6210F5E8` = `56A868B1-...` = **IMediaControl**；`dword_6210EF78` = `36B73880-...` = **IMediaEventEx**；`dword_6210F598` = `56A868B4-...` = **IVideoWindow**；`dword_6210F5C8` = `56A868C0-...` = **IBasicAudio**；`dword_6210F5A8` = `56A868B3-...` = **IMediaPosition**（Play 里用）
  - `String2 = '.pak'`（`.rdata`），`lstrcmpiA(扩展名, ".pak")` 后调 `CamouflageFile`
  - `sub_62082020(graph, widepath)` = 构建滤镜图；`_beginthreadex(..., CDShow::MovieWork, this, ...)` 存到 `+0x24`
  - 错误码 `0x510B0000`=无父窗口、`0x410D0001`(1091240961)=路径空
- **调用者**: 无直接被调（导出 API），xref 只有 vtable `off_621190A8`
- **置信度**: high

### `0x62081B20` — `CDShow_RcWidth`
- **大小**: 14 B
- **摘要**: `return rc->right - rc->left;`
- **证据**: `[ASM-VERIFIED]`（3 条指令的减法）
- **调用者**: 无（导出/vtable）
- **置信度**: high

### `0x62081B30` — `CDShow_RcHeight`
- **大小**: 15 B
- **摘要**: `return rc->bottom - rc->top;`
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无（导出/vtable）
- **置信度**: high

### `0x62081B40` — `CDShow_SetLastError`
- **大小**: 9 B
- **摘要**: `*(DWORD*)this = a2;` 写对象内错误码字段 `+0x00`。
- **证据**: `[ASM-VERIFIED]`（`mov [ecx],eax`）
- **调用者**: 全类内部（vtable 槽）
- **置信度**: high

### `0x62081B60` — `CDShow_Is`
- **大小**: 12 B
- **摘要**: `return a2 & *(this+1);` —— 测试 flags `+0x04` 的位。
- **证据**: `[ASM-VERIFIED]`（`and eax,[ecx+4]`）
- **置信度**: high

### `0x62081B70` — `CDShow_Set`
- **大小**: 15 B
- **摘要**: `*(this+1) |= a2;` 置 flags 位。
- **证据**: `[ASM-VERIFIED]`（`or [ecx+4],eax`）
- **置信度**: high

### `0x62081B80` — `CDShow_Reset`
- **大小**: 17 B
- **摘要**: `*(this+1) &= ~a2;` 清 flags 位。
- **证据**: `[ASM-VERIFIED]`（`not eax / and [ecx+4],eax`）
- **置信度**: high

### `0x62081BC0` — `CDShow_GetMovieLoaded`
- **大小**: 10 B
- **摘要**: `return (flags >> 4) & 1;` —— 查询"影片已载入"位 0x10。
- **证据**: `[ASM-VERIFIED]`（`shr eax,4 / and eax,1`）
- **置信度**: high

### `0x62081BD0` — `CDShow_Play`
- **大小**: 123 B
- **摘要**: 播放：`IVideoWindow::put_AutoShow(-1)`? 先经 `IMediaPosition`(IID `56A868B3`) 取接口设 `put_CurrentPosition(a3)`（跳转起点），再 `IMediaControl::Run()`，成功则清 flags 0x02。返回 1/0。
- **证据**: `[ASM-VERIFIED]` 有 `push 0FFFFFFFFh`、`dword_6210F5A8`(IMediaPosition) 的 QueryInterface、vtable `+28`(Run/put_CurrentPosition)、`+176`；`and LOBYTE(flags),0xFD` 清 0x02。
- **调用者**: vtable 槽（导出）
- **置信度**: medium-high（av 表调用序列正确；`+176` 槽的精确方法名未逐一钉死 → 标 medium）

### `0x62081C50` — `CDShow_Pause`
- **大小**: 32 B
- **摘要**: 清错误码后，若 `IMediaControl` 存在则调其 vtable `+32`（Pause），HRESULT>=0 返回真。
- **证据**: `[ASM-VERIFIED]`（`call [eax+20h]`）
- **置信度**: high

### `0x62081C70` — `CDShow_Stop`
- **大小**: 103 B
- **摘要**: 停播：`IMediaControl::Stop(vt+36)` → 经 `IMediaPosition`? 把时间基准 `+0x148/+0x148+4` 回写、经 `IBasicAudio`/视频窗 `+56` 恢复、`IVideoWindow::put_Visible(-1)`(vt+76)，成功返回 1。
- **证据**: `[ASM-VERIFIED]`（`push 0FFFFFFFFh` 作为 put_Visible 参数；`call [.. +24h]` = Stop）
- **置信度**: medium（方法名按 DirectShow 惯例；调用序列已确认）

### `0x62081CE0` — `CDShow_Abort`
- **大小**: 27 B
- **摘要**: 清错误码；若媒体控件存在则 `EndMovie()` 彻底终止，返回 1。
- **证据**: `[ASM-VERIFIED]`（`call ?EndMovie@CDShow@@AAEXXZ`）
- **置信度**: high

### `0x62081D00` — `CDShow_EndMovie`
- **大小**: 66 B
- **摘要**: 优雅关线程：`SetEvent(stopEvent)` → `WaitForSingleObject(thread,1000ms)` → `CloseHandle(thread)` → `ResetEvent` → `Release_impl(0)`。
- **证据**: `[ASM-VERIFIED]`（`CloseHandle/SetEvent/WaitForSingleObject/ResetEvent` 四个 import 全列出，超时立即数 `3E8h`）
- **调用者**: `CDShow::Abort`
- **置信度**: high

### `0x62081D50` — `CDShow_MovieWork`（线程体）
- **大小**: 274 B
- **摘要**: `_beginthreadex` 的线程函数：经 `IMediaEvent::GetEventHandle`(vt+28) 取事件句柄，与 stopEvent 组成 `WaitForMultipleObjects(2,...)`；循环 `IMediaEvent::GetEvent`(vt+32) 取 `(code,p1,p2)`，`FreeEventParams`(vt+48)，当事件码 ∈ {1,2,3,6,0x15}（EC_COMPLETE=1 / EC_USERABORT=2 / EC_ERRORABORT=3 / EC_DEVICE_LOST=0x1F? / 0x15=EC_STATE_CHANGE…）置结束标志，跳出后 `PostMessageA(hwndParent, 0x4846, 1, 0)`。
- **证据**: `[ASM-VERIFIED]` `PostMessageA` 立即数 `4846h`；switch 的 5 个 case 常量在伪 C 中可见；`0xFFFFFFFF` 作 `WaitForMultipleObjects` 的无限超时。
- **调用者**: `_beginthreadex`（`CDShow::Load`）
- **置信度**: high（控制流）；medium（事件码枚举值与 MediaEvent 常量的对应）

### `0x62081E90` — `CDShow_CamouflageFile`
- **大小**: 391 B
- **摘要**: 游戏自有**文件伪装/去伪装**（不是加密算法）：读写整个文件，用文件内 `+0x400` 处的 256 个 DWORD 作为 key 流，对前 256 个 DWORD 做 XOR 后再回写；同时保留/恢复 `FILETIME` 与文件属性（去掉/加上只读位）。
- **证据**: `[ASM-VERIFIED]`
  - `GetFileAttributesA` → 若带 `FILE_ATTRIBUTE_READONLY(1)` 先 `and al,0FEh` + `SetFileAttributesA`
  - `CreateFileA(0xC0000000, shared=0, OPEN_EXISTING=3, 0x10000000)`；`ReadFile` 长度 `min(GetFileSize, 0x10000)`
  - `lea eax,[edi+400h]` 起找第一个非零 DWORD 作 key 起点，`lea edx,[edi+edx*4-400h]` 为下界，`mov ecx,edi` 目的指针 → 256 次 `xor`
  - `SetFilePointer(0)` + `WriteFile` + `SetFileTime` + `FlushFileBuffers` 回写
  - 上限常量 `0x10000`（只处理前 64KB）
- **调用者**: `CDShow::Release_impl`、`CDShow::Load`（两处，`a3=0` 加密 / `a3=1` 还原）
- **置信度**: high
- **移植要点**: 这是 `.pak` 视频文件的"壳"，解密只需前 64KB、key 表位于偏移 `0x400`、只 XOR 前 1KB 数据。**不是**流密码，整个文件只有前 256 DWORD 被改。

### `0x62082020` — `Iks2DGrp_BuildMovieFilterGraph`
- **大小**: 3926 B
- **摘要**: 手工搭建 DirectShow 滤镜图（**不用** `RenderFile` 自动搭）：`IGraphBuilder` → AddFilter(`MPEG-I Stream Splitter`) → AddFilter(`MPEG Video Decoder`) → AddFilter(`MPEG Audio Decoder`) → AddFilter(`Video Renderer`) → AddFilter(`Default DirectSound Device`) → 用 `sub_62082F80` 逐对 `Connect`（枚举 pin 匹配 16 字节 GUID 再 `IGraphBuilder::Connect`）。失败路径用 `sub_62083440` 回滚已加滤镜。
- **证据**: `[ASM-VERIFIED]`（这是本批最强证据）
  - 5 个滤镜名（UTF-16LE）字符串 + DATA XREF 全对得上：
    `aMpegIStreamSpl "MPEG-I Stream Splitter"`(+0x19D)、`aMpegVideoDecod "MPEG Video Decoder"`(+0x305)、
    `aMpegAudioDecod "MPEG Audio Decoder"`(+0x495)、`aVideoRenderer "Video Renderer"`(+0x649)、
    `aDefaultDirects "Default DirectSound Device"`(+0x841)
  - CLSID：`stru_621104B8` = `336475D0-942A-11CE-...`(MPEG-I Stream Splitter)、
    `stru_621104A8` = `FEB50740-7BEF-11CE-...`(MPEG Video Decoder)、
    `stru_62110378` = `79376820-07D0-11CF-...`(Default DirectSound Device)
  - 连接时压栈的 GUID 来自 `dword_62110B08..62110B14`：`MEDIATYPE_Video`(`73646976-0000-0010-8000-00AA00389B71`) 与 `MEDIASUBTYPE_MPEG1Payload`(`E436EB80...`) 组合；常量 `131`=Video Pin 方向? 、`118`(='v')、`97`(='a') 为 pin 类别字节
  - `CoCreateInstance(...,CLSCTX_INPROC_SERVER(3),...)` + `IFilterGraph::AddFilter`(vt+12)
- **调用者**: `CDShow::Load`
- **置信度**: high（滤镜身份/顺序/字符串全 ASM 确认）；medium（`sub_62082F80` 的 4 个整数参数语义：pin 方向/媒体类型 GUID 四项）
- **需要主程跟进**: 若要 1:1 复刻播放器，必须按同样顺序 AddFilter 并显式 Connect；自动 `RenderFile` 在部分机器上会选错解码器。

### `0x62082F80` — `GraphUtil_ConnectTwoFilters`
- **大小**: 57 B
- **摘要**: `pPin = FindPinOnFilter(a6, &guid, 1); hr = Connect(graph, a1, pPin, a7);` 然后 Release pin。即"在 src 滤镜上找指定类型的输出 pin，连到 dst 滤镜的输入 pin"。
- **证据**: `[ASM-VERIFIED]`（调用序列 `sub_62082FC0` → `sub_620830F0` → `Release`）
- **调用者**: `sub_62082020`（5 次，构成滤镜链）
- **置信度**: high

### `0x62082FC0` — `GraphUtil_FindPinByGuid`
- **大小**: 171 B
- **摘要**: `IBaseFilter::EnumPins(vt+40)` → `IEnumPins::Next(1,&pin,0)`(vt+12) 循环 → `IPin::QueryId`? 取 16 字节 GUID(`vt+36`) → 与目标 `a2` 比 → 命中则 `sub_62083070(pin, a2)`（再做一次 memcmp 确认）；返回 pin 或 NULL。
- **证据**: `[ASM-VERIFIED]`（`call [.. +28h]` EnumPins、`+0Ch` Next、`+24h` 取 GUID、循环里有 Release）
- **置信度**: medium-high

### `0x62083070` — `GraphUtil_PinGuidEqual`
- **大小**: 116 B
- **摘要**: 在枚举器里 `memcmp(entry, target, 0x10)` 找 16 字节匹配项；找到返回 TRUE。
- **证据**: `[ASM-VERIFIED]`（`push 10h` 的 memcmp）
- **置信度**: high

### `0x620830F0` — `GraphUtil_ConnectPinToFilter`
- **大小**: 186 B
- **摘要**: 枚举目标滤镜的 pin，对每个 pin 检查其"已连接的对端滤镜"为空（`vt+36` 返回 0）后调用 `a1->Connect(pin)`(`vt+44`)，HRESULT>=0 即成功；初始返回值 `0x80004005`(E_FAIL)。
- **证据**: `[ASM-VERIFIED]`（`mov v3, 80004005h` 初始化；`call [.. +2Ch]` Connect）
- **置信度**: high

### `0x620831B0` — `BlkList_Clear`
- **大小**: 654 B
- **摘要**: 清空块链表：循环把剩余元素交还（`vt+16`）、释放块头、按 1024 元素块把 4 个游标回退，直到 `count==0`；随后把 `[+0x10..+0x24]` 全部归零。
- **证据**: `[ASM-VERIFIED]`（`add eax,1000h`/`sub` 循环、`sub_6209E820` 释放、`+0x2C` 计数）
- **调用者**: `sub_62082020`（成功路径收尾）
- **置信度**: high

### `0x62083440` — `BlkList_ReleaseAllElements`
- **大小**: 684 B
- **摘要**: 遍历容器取第 3 槽（`vt+20`）作枚举器，逐个 `vt+16` 释放元素，然后逐块 `free`；用于 `Release_impl` 收尾与 `sub_62082020` 失败回滚（**COM 引用计数成对释放**）。
- **证据**: `[ASM-VERIFIED]`（SEH 帧；`call [ecx+14h]` 取枚举器、`call [.. +10h]` 逐个释放；`sub_6209E820`）
- **调用者**: `CDShow::Release_impl`、`sub_62082020`
- **置信度**: high

### `0x620836F0` — `BlkList_Init`
- **大小**: 48 B
- **摘要**: 就地构造：写 `*(BYTE*)this = flag`，`this[1..11] = 0`（12 个 DWORD 清零）。
- **证据**: `[ASM-VERIFIED]`（连续的 `mov [reg+off],0`）
- **调用者**: `sub_62082020`
- **置信度**: high

### `0x62083720` — `BlkList_Dtor`
- **大小**: 162 B
- **摘要**: 析构：同 `sub_620831B0` 的清空逻辑（按 1024 元素/4096 字节块回退并释放块），最后全零。
- **证据**: `[ASM-VERIFIED]`（与 `sub_620831B0` 尾段指令序列一致，`add 1000h`）
- **调用者**: `sub_62082020`
- **置信度**: high

### `0x620837D0` — `BlkIter_Snapshot`
- **大小**: 42 B
- **摘要**: 把游标 `this[5..8]` 拷进 4 DWORD 结构（迭代器快照）。
- **证据**: `[ASM-VERIFIED]`（4 条 `mov`）
- **置信度**: high

### `0x62083800` — `BlkList_PushBack`
- **大小**: 754 B
- **摘要**: 尾部插入一个元素：必要时按 2 倍扩容块指针表（`sub_620841E0`），新块 4096 字节（`sub_6209E7B0(0x1000)`），元素指针 +4；`count(+0x2C)++`。
- **证据**: `[ASM-VERIFIED]`（`push 1000h` 两次、`push 8` 扩容、`+2Ch` 自增）
- **调用者**: `sub_62082020`（把 5 个滤镜指针依次入表）
- **置信度**: high

### `0x62083B00` — `BlkList_PopBack`
- **大小**: 311 B
- **摘要**: 尾部弹出：游标回退 4、`count--`，必要时释放空块并把块指针回退。
- **证据**: `[ASM-VERIFIED]`（与 `sub_620831B0` 单步段同构）
- **调用者**: `sub_62082020`（失败路径逐条回滚）
- **置信度**: high

### `0x62083C40` — `BlkList_Splice`
- **大小**: 666 B
- **摘要**: 把一个块链表区间接到另一个上（`std::list::splice` 语义）：先算两段距离（`>>2` + 0x3FFFFF<<10 的跨块换算），再按方向逐元素搬或整块搬接头，然后从源裁剪掉对应数量。
- **证据**: `[ASM-VERIFIED]`（`+3FFFFFh` 跨块索引公式、`sub_62084340`/`sub_62084380` 迭代器前进/解引用）
- **调用者**: `sub_62082020`
- **置信度**: medium-high（语义等价 splice，但方向分支的边界条件未逐条推演）

### `0x62083F00` — `BlkList_EmplaceChunk`
- **大小**: 345 B
- **摘要**: 申请并挂入一个新 4096 字节块（空表时同时建 2 槽块指针表），更新 4 个游标。
- **证据**: `[ASM-VERIFIED]`（`push 1000h`、`mov dword ptr [esi+28h],2`、`lea edi,[ebx+800h]` = 半块位置）
- **调用者**: `sub_62083440`
- **置信度**: high

### `0x62084060` — `BlkIter_PrevBlock`
- **大小**: 142 B
- **摘要**: 迭代器退到上一块（块指针 -4，取新块基址，置 `base/base+4096/cursor=base+4096`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_62083C40`
- **置信度**: high

### `0x620840F0` — `BlkIter_NextBlock`
- **大小**: 115 B
- **摘要**: 迭代器进到下一块（块指针 +4，`base=*p; end=base+4096; cursor=base`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_62083C40`
- **置信度**: high

### `0x62084170` — `BlkIter_Advance`
- **大小**: 98 B
- **摘要**: 迭代器前进 `a3` 个元素（跨块时用 `(v7>>10)` 换算块号），结果写回 4 DWORD。
- **证据**: `[ASM-VERIFIED]`（`sar/shr` + `+3FFFFFh`? 此处为 `(1023 - v7) >> 10` 负数修正）
- **置信度**: high

### `0x620841E0` — `BlkList_GrowBlockTable`
- **大小**: 102 B
- **摘要**: 块指针表扩容到 `a2` 槽：新表 `sub_6209E7B0(4*a2)`，把旧表内容搬到新表**中部**（`+4*(a2>>2)`），释放旧表，返回新表基址。
- **证据**: `[ASM-VERIFIED]`（`push 4` 倍乘、`shr`/`lea` 居中拷贝、`sub_6209E820` 释放旧表）
- **调用者**: `sub_62083800`
- **置信度**: high

### `0x62084250` — `BlkIter_Zero`
- **大小**: 16 B
- **摘要**: 4 DWORD 迭代器清零。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x62084260` — `BlkIter_SetFromBlock`
- **大小**: 34 B
- **摘要**: 按块指针 `a3` 和基址 `a2` 设置迭代器：`[0]=*a3, [1]=*a3+4096, [2]=a2, [3]=a3`。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### `0x62084290` — `BlkIter_Shift`
- **大小**: 101 B
- **摘要**: 迭代器按 `a2` 个元素平移（含负数修正 `-(1023-result)>>10`），更新 4 DWORD。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

## 批次小结

- 已确认 33 / 存疑 7（存疑集中在：`Play/Stop` 的具体 COM 方法名、`sub_62082020` 的 4 个 pin GUID 参数语义、`sub_62083C40` splice 的方向边界）
- **本批是纯业务吗**：**是**。
  - 已按题面三条库判据逐一核查：**无** `call sub_620E426A` + `jmp off_6211EAxx`（D3DX8 PSGP，且本批 EA 全在 `0x62081xxx–0x62084xxx`，不在 `0x620AA29D–0x620E6E29` 区间）；**无** `"Bogus message code"`/`"invalid block type"`（libjpeg/zlib）；**无**任何 STL 哨兵 `0x62123194/9C/4C/F0/F8/0x621230F0` 引用（对全 `proc` 表按哨兵地址全局扫描，命中项全部落在 `0x62088220+` 之后与 `0x6209BED0+`，与本批 40 个 EA 无交集）。
  - `0x620836F0`–`0x62084290` 这 14 个块链表函数**不是** STL，是 Iks 引擎**自研 4096 字节分块链表**（无哨兵节点、块大小固定 0x1000、元素 4 字节），因此不属于"被剔除的库"，应留在业务侧。
- 关键线索：
  1. **`CDShow` = 全屏 MPEG 视频播放器**。`.pak` 文件用 `CamouflageFile` 做**前后 64KB 内 1KB 的 XOR 伪装**，key 表在文件偏移 `0x400`。这是移植时最容易漏的一环——不还原就直接喂给 DirectShow 会解码失败。
  2. **滤镜图是手工搭的**，顺序固定：MPEG-I Stream Splitter → MPEG Video Decoder / MPEG Audio Decoder → Video Renderer / Default DirectSound Device。不能改成 `RenderFile` 自动渲染。
  3. 播放结束靠**独立工作线程 + IMediaEvent 事件循环**，完成/出错/用户中止时 `PostMessageA(hwnd, 0x4846, 1, 0)` 通知主窗口——`0x4846` 是自定义消息（WM_APP 区），主程应搜全工程 `0x4846` 的接收方。
  4. URL/文件名走 `MultiByteToWideChar(CP_ACP)`，且路径缓冲区 260 宽字符。
- 需要主程跟进：
  - `0x4846` 消息的接收处理（应在窗口过程里，可能落到 CDShow 之外的模块）。
  - `Play(a2,a3)` 的 `a3` 是 `put_CurrentPosition` 的毫秒起点；`a2` 全程未使用（疑似历史遗留/对齐占位），需确认调用方实际传值。
  - `CamouflageFile` 的 `a3` 参数：`0` = 加密，`1` = 还原；`Release_impl` 与 `Load` 的调用配对已确认，但**进程崩溃时文件可能停留在已加密状态**（无异常保护），移植时建议加重试/备份。
