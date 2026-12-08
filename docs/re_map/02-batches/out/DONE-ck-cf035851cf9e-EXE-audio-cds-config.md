# ck cf035851cf9e · EXE · audio（CDS 音频封装 + 声音配置 + WinMain 启动）(content_key=cf035851cf9e)

- 批次 ID: B057（会漂移，勿作稳定标识）
- content_key: **cf035851cf9e**
- 模块: GA_chs.exe
- 功能域: audio
- 处理函数数: 25
- 已确认: 17 / 存疑: 2（另 6 个为库跳板）
- 完成时间: 2026-12-08T11:25:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` 逐条核机器码 + `reverse/ida_pseudo/GA_chs.exe.c`；
> IAT 名与 `.rdata` 串从 `D:\ga\GA_chs.exe` PE 节直接解出（含二级指针解引用）。未用 MCP。

## ★ 本批不是纯业务：6/25 是库跳板

| EA | 目标 | 判据 |
|---|---|---|
| `0x00494302` | `Iks3DGrp.dll!?GetIntersect@Sphere@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z` | `jmp dword ptr [0x4D31D4]` |
| `0x00494326` | `Iks3DGrp.dll!?GetIntersectFace@Line@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z` | `jmp dword ptr [0x4D3190]` |
| `0x0049432C` | `?GetIntersectFace@Line@XMath@@…@ABVTriangle@2@@Z` | import thunk |
| `0x00494332` | `?GetIntersect@Line@XMath@@…@ABVPlaneNormal@2@@Z` | import thunk |
| `0x00494338` | `?GetIntersect@Line@XMath@@…@ABVTriangle@2@@Z` | import thunk |
| `0x0049433E` | `?GetIntersect@Line@XMath@@…@ABVSphere@2@@Z` | import thunk |

**规则缺口**：这 6 个属 `0x493D30..0x4943E6` 的"导入跳板块"，整块判 `library/thunk`。
本批按域切出 6 个 **XMath 几何跳板**说明 `domain` 分类把 thunk 也算进了业务域 —— 建议
`plan_batches` 在切批前先剔 `kind=thunk`，否则每批都会掺 15%~25% 的跳板。

## 函数明细

### `0x00494302` — `XMath_Sphere_GetIntersect_Line`（thunk）
- **大小**: 6 B
- **摘要**: 转发到 Iks3DGrp 的 `Sphere::GetIntersect(Line)`
- **证据**: `[ASM-VERIFIED]`：`jmp dword ptr [0x4d31d4]`，IAT 解出 `Iks3DGrp.dll!?GetIntersect@Sphere@XMath@@…`
- **置信度**: high（**库/跳板，不移植**）

### `0x00494326` — `XMath_Line_GetIntersectFace_Plane`（thunk）
- **大小**: 6 B
- **摘要**: 转发 `Line::GetIntersectFace(PlaneNormal)`
- **证据**: `[ASM-VERIFIED]`：`jmp [0x4d3190]` → `Iks3DGrp.dll!?GetIntersectFace@Line@XMath@@…PlaneNormal…`
- **置信度**: high（**库/跳板**）

### `0x0049432C` — `XMath_Line_GetIntersectFace_Triangle`（thunk）
- **大小**: 6 B
- **摘要**: 转发 `Line::GetIntersectFace(Triangle)`
- **证据**: `[ASM-VERIFIED]`：import thunk（`0x49432C`，同块）
- **置信度**: high（**库/跳板**）

### `0x00494332` — `XMath_Line_GetIntersect_Plane`（thunk）
- **大小**: 6 B
- **摘要**: 转发 `Line::GetIntersect(PlaneNormal)`
- **证据**: `[ASM-VERIFIED]`：import thunk
- **置信度**: high（**库/跳板**）

### `0x00494338` — `XMath_Line_GetIntersect_Triangle`（thunk）
- **大小**: 6 B
- **摘要**: 转发 `Line::GetIntersect(Triangle)`
- **证据**: `[ASM-VERIFIED]`：import thunk
- **置信度**: high（**库/跳板**）

### `0x0049433E` — `XMath_Line_GetIntersect_Sphere`（thunk）
- **大小**: 6 B
- **摘要**: 转发 `Line::GetIntersect(Sphere)`
- **证据**: `[ASM-VERIFIED]`：import thunk
- **置信度**: high（**库/跳板**）

### `0x00402DB0` — `audio_系统音效_加载并播放`
- **大小**: 582 B
- **摘要**: 系统音（SE）播放器。先 `sub_403000` 取当前显示模式块（14 dword）并整块覆盖；
  `a2` 非 0 且 `v15[10]==0` 时：构造两个 `CIdxRead`（其中一个拷贝自全局 `*(this+4)+832`），
  `OpenSection("BASE")` → 取 `SYS_SND` 键 → `impl_GetStrFromIdx` 取编号项 → `"%s%s%s"` 拼路径 →
  `CDS::OpenWave` → `SetVolume(*(mode+20))` → `PlayWave`。
- **证据**: `[ASM-VERIFIED]`（字符串两级核对）
  - `0x4D35A4 → 0x4E186C "BASE"`、`0x4D35A8 → 0x4E1858 "SYS_SND"`、`0x4D35AC → 0x4E1850 "GA_SYSSOUND"`、`0x4D35B0 → 0x4E1850` 同址
  - `"%s%s"@0x4E19D0`、`"%s%s%s"@0x4E19C8`
  - `IksSnd!?OpenWave@CDS@@QBEPAXPBDK@Z`、`?SetVolume@CDS@@QBEHPAXJHK@Z`、`?PlayWave@CDS@@QBEHPAXKK@Z`
- **调用者**: `0x401CD0`、`0x4023F0`、`0x4024B0`、`0x402750`、`0x4029F0`（5 处，全是 UI 点击音）
- **置信度**: high

### `0x00403420` — `audio_播一声（带音量/循环）`
- **大小**: 92 B
- **摘要**: 极薄封装：`*(this+4)+24`（禁用标志）非 0 或 `*(this+8)`（wave handle）为 0 时返回 0；
  否则 `*(this+12) = a2 & 0xFFFFFFEF`（**清 0x10 位**），`CDS::SetVolume(*(this), wave, *(mode+20), 0, 0)`，
  `a4` 非 0 时 `a2 |= 4`，最后 `CDS::PlayWave(*(this), wave, a2, a4)`。
- **证据**: `[ASM-VERIFIED]`：`*(_DWORD *)(a1 + 12) = a2 & 0xFFFFFFEF;`、`if (a4) v6 = a2 | 4;`
- **调用者**: **10 处**（`0x409F30 0x40A0A0 0x40A3C0 0x40A7C0 0x40ED80 0x412470 0x41C920 0x41D860 0x41F740 0x421FE0`）
- **置信度**: high（**本批最热点，全 EXE 的"播一个 SE"唯一入口**；`&0xFFFFFFEF` / `|4` 两个位是 CDS 播放标志位）

### `0x004034E0` — `audio_设置音量`
- **大小**: 52 B
- **摘要**: 同样两道前置检查后转 `CDS::SetVolume(*(this), *(this+8), a2, a3, a4)`（三参数全透传）。
- **证据**: `[ASM-VERIFIED]`：`if (*(_DWORD *)(*(_DWORD *)(this + 4) + 24) || !*(_DWORD *)(this + 8)) return 0;`
- **调用者**: `0x41C920`、`0x41D860`、`0x41F740`、`0x421FE0`、`0x423550`
- **置信度**: high

### `0x004035A0` — `audio_停止/关闭当前波形`
- **大小**: 63 B
- **摘要**: **双模**：`*(this+4)+24==0`（未禁用）时走 `SetVolume(*(this), wave, *(mode+20), 0, 0)`（只静音）；
  禁用时若 `*(this+8)` 有效则 `CDS::CloseWave` 并把 `*(this+8)=0`（真释放）。
  **这意味着"禁用音效"走的是真关闭，"正常"走的是音量归位** —— 移植时必须区分。
- **证据**: `[ASM-VERIFIED]`：`if (!*(_DWORD *)(v2 + 24)) return CDS::SetVolume(...)` 之后的
  `result = CDS::CloseWave(*(CDS **)this, *(void **)(this + 8)); *(_DWORD *)(this + 8) = 0;`
- **调用者**: `0x4055D0`（场景资源重载时调用 —— 换场景先收掉系统音）
- **置信度**: high

### `0x00403840` — `audio_按索引播放波形`
- **大小**: 376 B
- **摘要**: `impl_GetStrFromIdx` 取字符串 → `OpenWave` → `SetVolume` → `PlayWave` → 结束时 `CloseWave`。
  是"取索引 → 开波形 → 播放"的通用三段式。
- **证据**: `[ASM-VERIFIED]`：`IksBase!?impl_GetStrFromIdx@CIdxRead@@IBEPBDHPAK@Z`、`OpenWave`/`SetVolume`/`PlayWave`/`CloseWave`
- **调用者**: `0x4055B0`
- **置信度**: high

### `0x00406230` — `_WinMain@16`（EXE 入口）
- **大小**: 1000 B
- **摘要**: 程序主入口。先 `sub_403040`/`sub_403140`（堆）准备，`sub_4039C0` 建全局帧单例；
  然后 **启动外部 `EnvCheck.exe`** 做环境校验（`CreateProcessA` + `CreateSemaphoreA` + `WaitForSingleObject` +
  `CloseHandle`），失败则 `MessageBoxA` 弹 `"AngelFrame - ProjectGA - 2002"`；
  再 `LoadLibraryA("imm32.dll")` + `GetProcAddress("ImmDisableIME")` 并调用（**禁 IME**，中文版必需），
  最后 `FreeLibrary`、`sub_403E10`、`sub_406630` 进主循环。
- **证据**: `[ASM-VERIFIED]`（字符串表直接命中）
  - `0x4D35F8 → "AngelFrame - ProjectGA - 2002"`
  - `0x4D35FC → "EnvCheck.exe"`
  - `"imm32.dll"@0x4E2210`、`"ImmDisableIME"@0x4E2200`
  - `KERNEL32!CreateSemaphoreA/CreateProcessA/WaitForSingleObject/CloseHandle/LoadLibraryA/GetProcAddress/FreeLibrary`、`USER32!MessageBoxA/wsprintfA`
- **调用者**: `0x495DF2`（CRT 启动的 `WinMain` 调用点）
- **置信度**: high（**这是整个移植的"启动契约"**：EnvCheck 外部进程 + ImmDisableIME 两步都不能漏）

### `0x0040D600` — `audio_显示模式切换_SE_1`
- **大小**: 139 B
- **摘要**: 先 `sub_4055D0`（重载画面资源），再 `sub_40D820`；中间按 `IsPlaying`/`StopWave`/`SetVolume`/`PlayWave` 换音。
- **证据**: `[ASM-VERIFIED]`：`StopWave`/`SetVolume`/`IsPlaying`/`PlayWave` 四连 + 调用 `0x4055D0`、`0x40D820`
- **调用者**: `0x40D310`（显示模式切换总控）
- **置信度**: high

### `0x0040D690` — `audio_显示模式切换_SE_2`
- **大小**: 116 B
- **摘要**: 与 `0x40D600` 同构，少一条 `IsPlaying` 检查。
- **证据**: `[ASM-VERIFIED]`：`StopWave`/`SetVolume`/`PlayWave` + `0x4055D0`、`0x40D820`
- **调用者**: `0x40D310`
- **置信度**: high

### `0x0040D710` — `audio_显示模式切换_SE_3`
- **大小**: 116 B
- **摘要**: 与 `0x40D690` 逐字节同构（116 B vs 116 B），疑为不同分支的同一音效序列。
- **证据**: `[ASM-VERIFIED]`：同 `0x40D690` 的 API 组合
- **调用者**: `0x40D310`
- **置信度**: medium（三者是否对应"分辨率/色深/全屏"三种切换未确证，**未深挖**）

### `0x0041AB70` — `audio_标题BGM_播放并设淡出`
- **大小**: 295 B
- **摘要**: 标题/LOGO/OP 场景的 BGM 播放：`OpenWave` → `SetVolume` → `PlayWave` →
  **`CDS::SetFadeOut`（关键：淡出时长）**，并用 `CMMTimer::SetTimerEvent` 挂一个定时器驱动。
- **证据**: `[ASM-VERIFIED]`：`IksSnd!?SetFadeOut@CDS@@QBEHPAXK@Z`（本批仅此函数与 `0x492370` 用到）、
  `SetTimerEvent@CMMTimer@@QAEPAXPAUHWND__@@IIJKH@Z`
- **调用者**: `0x41A970`、`0x41ACA0`、`0x41ACE0`、`0x41B060`
- **置信度**: high（**`SetFadeOut` 是"淡出"语义的实锤，Rust 侧不要实现成"音量线性递减"**）

### `0x0041C920` — `audio_ADV_音效总线（BGM/VOICE/SE 三路装载）`
- **大小**: 2579 B（本批最大）
- **摘要**: ADV 剧本用的音频总线。`CIdxRead` 开 `Open` 后依次 `OpenSection` 并读键：
  **`BGM` / `VOICE` / `SE` / `ADV_BGM` / `ADV_SE` / `ADV_SYS` / `SPEAKER` / `SCENARIO`(经 `0x42B310`) / `SCE_OFFSET`**，
  用 `"%03d"` 编号 + `"%s%s"`/`"%s%s%s"` 拼路径，`OpenWave` → `SetVolume` → `PlayWave`；
  `IsPlaying`/`StopWave` 做互斥切歌。
- **证据**: `[ASM-VERIFIED]`（字符串表全命中）
  - `"BASE"@4E186C`、`"SCE_OFFSET"@4E2E04`、`"ADV_SYS"@4E2330`、`"SPEAKER"@4E2328`、
    `"ADV_SND"@4E2320`、`"BGM"@4E2234`、`"VOICE"@4E22DC`、`"SE"@4E22E4`、
    `"ADV_BGM"@4E2318`、`"ADV_SE"@4E2E34`、`"%03d"@4E19D8`
  - `IksSnd!?IsPlaying` / `?StopWave` / `?OpenWave` / `?SetVolume` / `?PlayWave`
- **调用者**: `0x42B730`（回想/画廊类虚表 `+0x00` 主入口，见 `ck-d9835501d4b3` 批次）
- **置信度**: high（**ADV 音频的 9 个 section 名是硬线索**）

### `0x0041D960` — `audio_ADV_SE_播放`
- **大小**: 345 B
- **摘要**: 只走 `ADV_SE` 段：`"%s%s%s"` 拼路径 → `OpenWave` → `SetVolume` → `PlayWave`。
- **证据**: `[ASM-VERIFIED]`：`"ADV_SE"@4E2E34`、`"%s%s%s"@4E19C8`
- **调用者**: `0x429200`
- **置信度**: high

### `0x0041FBE0` — `audio_ADV_VOICE_播放（.wav 后缀）`
- **大小**: 290 B
- **摘要**: 语音播放，唯一出现 **`"%s%s%s.wav"`** 格式串（后缀硬编码），
  `IsPlaying`/`StopWave`/`CloseWave` 管互斥，再 `OpenWave`/`SetVolume`/`PlayWave`。
- **证据**: `[ASM-VERIFIED]`：`"%s%s%s.wav"@0x4E3058`（全 EXE 唯一，重要！）
- **调用者**: `0x420A00`（ADV 命令分派器，case 15 = `\Voice(`）
- **置信度**: high

### `0x0041FD10` — `audio_ADV_SE_播放（带状态清理）`
- **大小**: 681 B
- **摘要**: 与 `0x41D960`/`0x41FBE0` 同族但更完整：`ADV_SE` 段 + `"%s%s%s"`，前后各带
  `IsPlaying`/`StopWave`/`CloseWave` 清理；是 `\Se(` 命令（case 16）的处理体。
- **证据**: `[ASM-VERIFIED]`：`"ADV_SE"@4E2E34`、`"%s%s%s"@4E19C8`、五连 CDS API
- **调用者**: `0x420A00`（ADV 命令分派器 case 16）
- **置信度**: high

### `0x00429200` — `audio_场景音_控制入口`
- **大小**: 578 B
- **摘要**: 纯调度：依次调 `sub_412570`、`sub_412600`、`0x41D860`、`0x41D960`、`0x41DAC0`，
  自身无 API、无字符串 —— 是"场景音开关"的组合器。
- **证据**: `[ASM-VERIFIED]`：函数体只有 5 个直接 call，无 IAT 引用
- **调用者**: `0x423550`（回想类的每帧心跳）
- **置信度**: medium（组合意图清楚，但 5 个子调用各自的语义未深挖）

### `0x00492370` — `audio_3D音源_播放与淡出`
- **大小**: 755 B
- **摘要**: 3D 音源（`CDS` 封装）播放：`PlayWave` + `SetVolume` + **`SetFadeOut`** + `CloseWave`。
- **证据**: `[ASM-VERIFIED]`：`SetFadeOut@CDS@@QBEHPAXK@Z`、四连 CDS API
- **调用者**: `0x43C820`、`0x45E820`、`0x45F770`
- **置信度**: high

### `0x00492670` — `audio_3D音源_打开并取频率`
- **大小**: 597 B
- **摘要**: `OpenWave` → **`CDS::GetFrequency`（唯一取采样率的地方）** → `SetVolume` → `PlayWave` → `CloseWave`。
- **证据**: `[ASM-VERIFIED]`：`IksSnd!?GetFrequency@CDS@@QBEHPAXPAK@Z`
- **调用者**: `0x45E820`、`0x45F770`、`0x469D00`
- **置信度**: high

### `0x00492EB0` — `audio_3D音源_空间参数设置（大函数）`
- **大小**: 2463 B（本批第二）
- **摘要**: 3D 音效空间化：`OpenWave` → **`CDS::SetBufferParams(_DS3DBUFFER)`** 设 3D 缓冲参数 →
  `GetFrequency` → `SetVolume` → `PlayWave` → **`CDS::CommitDeferredSettings()`** 提交（DirectSound3D 的标准收尾）。
- **证据**: `[ASM-VERIFIED]`：`IksSnd!?SetBufferParams@CDS@@QBEHPAXPBU_DS3DBUFFER@@K@Z`、
  `IksSnd!?CommitDeferredSettings@CDS@@QBEHXZ`（本批唯一）
- **调用者**: `0x42E920`
- **置信度**: high（**`SetBufferParams` + `CommitDeferredSettings` 是 3D 音效铁证**）

### `0x0040CB40` — `audio_读 CONFIG 初始化声音设置`
- **大小**: 1869 B
- **摘要**: 从配置读声音开关与音量。`CIdxRead::Open` 后 `OpenSection("BASE")` → `"CONFIG"` → 读
  **`SOUND` / `SE` / `VOICE`** 与开关 **`DISABLE_V` / `DISABLE_A` / `DISABLE_AV`**；
  同时按位深选 `TEX32`/`TEX16`；把结果写进 `+0x1C8` 起的配置块与各 `CDS` 音量；
  还调用 `CGMan::SetRatExclusiveMode`（鼠标准入独占）。
- **证据**: `[ASM-VERIFIED]`（字符串表全命中）
  - `0x4D39B0 → "BASE"`、`0x4D39B4 → "CONFIG"`、`0x4D39C0 → "SOUND"`、`0x4D39C4 → "SE"`、`0x4D39C8 → "VOICE"`
  - `0x4D39B8 → "TEX32"`、`0x4D39BC → "TEX16"`
  - `0x4D39D0 → "DISABLE_V"`、`0x4D39D4 → "DISABLE_A"`、`0x4D39D8 → "DISABLE_AV"`
  - `Iks2DGrp!?SetRatExclusiveMode@CGMan@@QAEJPAXH@Z`
- **调用者**: **无内部调用者** —— 疑似从导出/入口表或虚表调用（**未深挖**）
- **置信度**: high（串名组合极为明确：SE/VOICE/全部 三级静音开关）

## 批次小结

- 已确认 **17 / 存疑 2**（另 6 个是 XMath 库跳板）
- **本批不是纯业务**：6 个 XMath 几何导入跳板（`0x494302 0x494326 0x49432C 0x494332 0x494338 0x49433E`）。
  它们属 `0x493D30..0x4943E6` 整块导入跳板区，应在切批前按 `kind=thunk` 剔除。
- **关键线索**：
  1. **全 EXE 的"播一个 SE"唯一入口是 `0x403420`**（被 10 处调用）。
     它做的三件事必须 1:1 复刻：`flags = a2 & 0xFFFFFFEF`（清 0x10）、`SetVolume(...,*(mode+20),0,0)`、
     `a4 ? (a2|4) : a2` 再 `PlayWave`。
  2. **`0x4035A0` 的双模行为**：未禁用 → 音量归位（不关波形）；已禁用 → `CloseWave` + 清 handle。
     这是"静音"与"释放"的区别，Rust 侧用单个 `Option<Handle>` 会做错。
  3. **ADV 音频有 9 个 section 名**：`BASE / BGM / VOICE / SE / ADV_BGM / ADV_SE / ADV_SYS / SPEAKER / SCE_OFFSET`。
     `0x41C920` 是它们的总装载器。
  4. **`SetFadeOut`（`0x41AB70`/`0x492370`）与 `SetBufferParams`+`CommitDeferredSettings`（`0x492EB0`）**
     是两套不同的高级特性：前者"淡出音长"，后者"3D 空间参数"。别相互替代。
  5. **`0x406230 _WinMain` 的两个外部依赖必须复刻**：
     - 启动 `EnvCheck.exe`（`CreateProcessA` + 信号量 + `WaitForSingleObject`）做环境校验；
     - `LoadLibraryA("imm32.dll")` → `ImmDisableIME`（中文版禁 IME）。
     两者缺一会导致行为不一致。
  6. `0x41FBE0` 的 **`"%s%s%s.wav"` 后缀硬编码**是全 EXE 唯一，语音文件名规则由此确定。
- **需要主程跟进**：
  1. `0x40CB40`（1869 B）**无内部调用者**，需确认它是从导出表还是 vtable 进入；
     它的 `DISABLE_V/A/AV` 三条静音策略是存档/配置兼容的关键。
  2. `0x40D600 / 0x40D690 / 0x40D710` 三个函数两个逐字节同构（116 B vs 116 B），
     推测对应"分辨率/色深/全屏"三种切换但**未确证**，建议叠加 `0x40D310` 一起看。
  3. `0x429200`（578 B）只做调度、无任何 API/串，需靠 `0x41D860/0x41D960/0x41DAC0` 反推语义。
  4. 建议把 `plan_batches` 改成先剔 `kind=thunk` 再按域切批 —— 本批 24%（6/25）是跳板，
     `ck-ca3c1fa34734` 批 63%（12/19）也是跳板，损耗很大。
