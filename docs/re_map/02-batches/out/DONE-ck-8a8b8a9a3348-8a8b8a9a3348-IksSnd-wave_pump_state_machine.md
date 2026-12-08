# B123 · IksSnd · 音频 wave 泵状态机 (content_key=8a8b8a9a3348)

- 批次 ID: B123（会漂移，仅作参考；以 content_key 为准）
- content_key: 8a8b8a9a3348
- 模块: IksSnd
- 功能域: **audio**（pick_batch 标成 `input`，是启发式误判；本函数与输入无关，见下方证据）
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T10:55:00+09:00
- 执行者: wa8

## 函数明细

### `0x62042D70` — `CDSBuffer__Pump`（wave 泵 / 播放状态机，非标号名 `sub_62042D70`）

- **大小**: 536 B（`62042D70..62042F88`）
- **摘要**: 单个 wave 对象（0x134 B，内含嵌入的 `DSBUFFERDESC`）每帧一次的泵：先判断本轮能否喂数据（流式用 `WaitForSingleObject`／`IDirectSoundBuffer::GetStatus`，非流式用 `WaitForMultipleObjects` 等它注册的通知事件），再按 `flags & 0x7F000000` 的 3 个播放状态分派 `0x1000000`(喂数据/解码) / `0x2000000`(转 `0x4000000`) / `0x4000000`(释放缓冲 + **向宿主窗口 PostMessage(0x4853, waveHandle)**)。
- **证据**: `[ASM-VERIFIED]`（`reverse/ida_asm/IksSnd.dll.asm` 行 3600–3816 逐条核对，并与伪 C `reverse/ida_pseudo/IksSnd.c:1683` 对齐）
- **调用者**: `0x62042C90`（`asm:3487`，`call sub_62042D70`；该函数随后按 `flags&0x30` 调 `0x62042CC0` 做音量曲线）。再上一层是音频线程 `0x62043690`（见同批 content_key `6f3a85ef58f1` 的产出文件）。
- **置信度**: high（控制流 100% 在汇编中确认；对象字段语义 high）

#### 关键证据链

1. **状态位来自 flags dword（`this+0x00`）**
   - `asm:3710` `and ecx,7F000000h` + `asm:3711/3713/3715` 三条 `cmp` → 状态就是 `flags & 0x7F000000`，取值 `0x1000000 / 0x2000000 / 0x4000000`，其它一律 `return 0`（`asm:3716`）。
2. **`0x200` = 流式（streaming）标志**
   - `asm:3619` `test ah,2`（= bit9 `0x200`）且 `test eax,7F000000h` 非 0 才走"能否喂数据"分支。
   - 该位在 `0x620419E0`（wave 装载，`pseudo:1940` 起）里被置位，同时决定 `DSBUFFERDESC.dwBufferBytes` 上限。
3. **`0x40` bit6 选择两种"数据可写"判据**
   - 置位：`asm:3647-3651` `WaitForSingleObject([[this+0x40]+4], 0)`，等的是通知事件，`WAIT_TIMEOUT(0x102)` → `return 0`（`asm:3652`）。
   - 未置位：`asm:3626-3632` `call [[this+0x10]+0x24]` = **`IDirectSoundBuffer::GetStatus`**（槽 +0x24，见下），结果 bit0 置位 → `return 0`。
4. **`this+0x10` 就是 `IDirectSoundBuffer`（虚表槽位逐一对上）**
   - `+0x24` GetStatus（`asm:3631`）、`+0x2C` Lock（`asm:1922`、`0x62041FC0`）、`+0x30` Play、`+0x3C` SetVolume（`0x62042CC0` `asm:3559/3578`）、`+0x48` Stop、`+0x4C` Unlock、`+8` Release —— 与 DirectSound8 `IDirectSoundBuffer` 标准槽序完全一致。
5. **非流式分支：等一组通知事件**
   - `asm:3665-3675` 向量 `begin=this+0x40 / end=this+0x44 / stride=8`，元素 `+4` 是 HANDLE；`asm:3694-3700` `WaitForMultipleObjects(nCount, Handles, FALSE, 0)`。
   - `0x102`(258) → `return 0`；`0xFFFFFFFF`(WAIT_FAILED) → `asm:3810` `mov eax,0F1FFFFFFh` = **-234881025**（本 DLL 通用的"无效句柄"错误码，与 `0x620440A0`/`0x62043F20` 等返回的 `-234881025` 同值）。
   - 该向量在 `0x620417F0` 里被初始化为 2 槽 × 8 B（`pseudo:1807-1810` 附近，`heap+0x10`），元素写的是 `{owner=this, handle}`。
6. **状态分派**
   - `0x1000000` → `asm:3798` `call sub_62041FC0`（该函数 `asm:1887-1922` 做 `pos % dwBufferBytes`、`Lock`、`0x620415E0` 解码、`Unlock`，是"喂 PCM 数据"）。
   - `0x2000000` → `asm:3783-3787` `and eax,0FDFFFFFFh; or eax,4000000h; mov [esi],eax` 然后 `call sub_62042260`（整段 buffer `Lock`→`memset32` 填静音→`Unlock`；**静音填充值由 `wBitsPerSample` 决定**：`cmp word [esi+0x90],8` → 8bit 填 `0x80`，否则 `0x00`，见 `0x62042260` `pseudo:2073` 与 `0x62041FC0` `asm:1994-2010`）。
   - `0x4000000` → `asm:3717-3779`，见下条。
   - 默认 → `return 0`（`asm:3716`）。
7. **`0x4000000` = 收尾 + 跨线程"播完"通知（本函数最重要发现）**
   - `asm:3717-3723`：`InterlockedIncrement(&Addend)`（`Addend` 初值 `0xFFFFFFFF`，见 `asm:18660`），返回 0 说明"从 -1 变 0"→ 全局设备对象不存在，于是**再自增一次 + `sub_620460E0(0x60)` 分配 0x60 B + `sub_62042F90` 构造**，存进全局 `ArgList`（`asm:19481`）。
   - `asm:3743-3751`：`PostMessageA(ArgList->hwnd /*ArgList+4*/, 0x4853, *(this+0xC), 0)`。
   - `this+0xC` 就是**游戏侧拿到的 wave 句柄**：`CDS::OpenWave` → `0x62043BE0` 末尾 `*a2 = *((_DWORD*)v26 + 3)`（`pseudo:2554`，`v26+0xC`）。
   - 即：wave 播完不是回调函数，而是 **`WM` 0x4853 消息 + wParam=wave 句柄** 投递给 `CDS::Init` 传入的 HWND。**这是移植时最容易漏的异步契约。**
   - `asm:3752-3775`：`InterlockedDecrement(&Addend)` 归零时 → `sub_62043110`（设备析构，见同批 content_key `6f3a85ef58f1` 的产出文件）+ `sub_62046130`（free）+ `ArgList = 0`，即**引用计数 0 时连设备一起销毁**。
   - `asm:3773` 最后 `call sub_620428C0`（释放 buffer：`Stop` 槽 +0x48、清 flags、`SetCurrentPosition(0)` 槽 +0x34）。
8. **SEH 展开器**：`asm:3608-3613` 有 `SEH_62042D70`，属正常 C++ 析构保护，不是异常业务。

- **存疑/未深挖**: `flags` 的 `0x10000`、`0x20000` 位在 `0x62042CC0`/`0x620440A0` 里参与"淡出结束"判断，但本函数未涉及，未深挖。
- **对 Rust 侧的意义**: 若我们的音频移植用阻塞式"播完才返回"，就会丢掉 `0x4853` 的异步语义（SE/语音的连锁触发会卡帧）。应实现为「播放队列 + 播完事件」。

## 批次小结

- 已确认 1 / 存疑 0
- **本批是纯业务吗**: 是。`0x62042D70` 非库代码（`is_lib_ida=false`，且引用 `PostMessageA` + 0x4853 消息 + 全局 `ArgList`/`Addend`，是 `CDS` 自研 DirectSound 封装）。**未发现漏剔的库代码。**
- 关键线索：
  - `flags & 0x7F000000` 三态机 `0x1000000 / 0x2000000 / 0x4000000`。
  - `PostMessageA(hwnd, 0x4853, waveHandle, 0)` = **wave 播完的唯一通知通道**。
  - 全局设备对象 `ArgList`（0x60 B）由 `Addend` 引用计数惰性创建／销毁。
  - 静音填充值取决于 `wBitsPerSample`（`this+0x90`，即内嵌 `WAVEFORMATEX.wBitsPerSample`）。
  - 错误码 `0xF1FFFFFF = -234881025`（无效句柄）, `0x510A03xx`（解码/锁失败）。
- 需要主程跟进：
  1. **`0x62044640` = `CDS_SetVolumeByMode` 不在本批**（本次 `pick_batch` 给的是 B123/B124 两组，共 5 个函数，均为设备管理与泵，无一落在音量模式设置）。Bug #6 的默认音量 700/179/658 与 `omega=π*500/duration` 需要另开批次直取 `0x62044640`、`0x62042A00`、`0x62044480`。
  2. Rust 侧若把"播完"实现成同步返回，需改为事件/消息驱动（对应 `0x4853`）。
