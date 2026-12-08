# B009 · Iks2DGrp · render2d

- 批次 ID: B009
- 模块: Iks2DGrp
- 功能域: render2d
- 处理函数数: 40
- 已确认: 26 / 存疑: 14
- 完成时间: 2026-12-08T06:01:32+09:00
- 执行者: w-b009

> **本批重大发现（推翻队列的 `opaque` 预设）**
> 这 40 个函数**不是** `Iks2DGrp` 自研的 render2d 业务函数，而是 **D3DX8 静态链接库被吸收进 DLL `.text` 的实现体**。证据：
> - `sub_620E426A`（全批 7 个 `0x620CE8xx/0x620CEAxx` 桩（`8x8F/8A2/960/EA3F/EAB7/EACA/EADD`）的共同调用者）内部引用字符串 `"DisableD3DXPSGP"`，并调用 `IsProcessorFeaturePresent(7/10/6)` 做 SSE/PIII/MMX 分派，把 57 槽（`0x39 dword`）实现表从 `off_6211EAA8` 拷到 `off_6211E9C0` —— 这是 **D3DX8 的 CPU 特性分派安装器**，非业务代码。
> - 40 个 EA 中 **0 个**出现在该 DLL 的 115 条 `Exported entry` 里；`Iks2DGrp` 的业务逻辑位于 `0x6208xxxx–0x6209xxxx`、`0x620Axxxx` 段。
> - 本批全部落在 `0x620CB7C5–0x620CEAEA`，其中 `0x620CE8D2` 等还占据 `.data` 的**函数指针表槽**（`off_6211EA78` / `6211EA04` / `6211EAA8…` 系列），是典型的库内跳转表，而非 C++ 虚表。
>
> **移植结论（给主程）**：这一批**应当整体判为 library/静态库，不纳入 1:1 业务移植范围**，只需在需要时按 D3DX8 语义提供等价调用（Rust 侧用 `d3dx8`/自实现纹理工具函数）。**不要**把它当作 GA 的渲染逻辑去反推。

## 函数明细

### `0x620CB7C5` — `render2d_unnamed_620CB7C5`
- **大小**: 75 B
- **摘要**: D3DX8 编译期数组析构器（标量删除）：`eh vector destructor iterator` stride=0x10，元素析构 `sub_620DDC70`；`a2&1` 时 Free 由 `this-4` 起（含 count 头）。与 620CCE69 里 `sub_6209E7B0(16*v9+4)` 分配 stage 数组、末尾调本函数释放完全对应。建议命名 `D3DXStageVec_dtor`。 [PSEUDO-ONLY]
- **调用者**: `0x620CCE69`
- **被调者**: `0x6209E820`, `0x6209F9F7`, `0x620DDC70`
- **置信度**: high

### `0x620CB810` — `render2d_unnamed_620CB810`
- **大小**: 75 B
- **摘要**: D3DX8 编译期数组析构器（标量删除）：stride=4，元素析构 `sub_620DE088`，`a2&1` 时 Free 由 `this-4` 起。与 620CCE69 中 `sub_6209E7B0(4*v9+4)` 分配 surface 指针数组对应。建议命名 `D3DXSurfaceVec_dtor`。 [PSEUDO-ONLY]
- **调用者**: `0x620CCE69`
- **被调者**: `0x6209E820`, `0x6209F9F7`, `0x620DE088`
- **置信度**: high

### `0x620CB85B` — `render2d_unnamed_620CB85B`
- **大小**: 1739 B
- **摘要**: 大函数（1739 B，无内部调用者）。逐级读纹理像素后做**方向采样**：对同一 mip 依次以 surface 0..5 取数据，用 `1.0-(2i+0.5)/N`、`(2j+0.5)/N-1.0` 一类公式在 [-1,1] 生成 6 个立方体面方向，逐像素回调 `a3(dst16B, &dir, &scale, a4)` 填充顶点，再交由 `sub_620E3505` 得到的对象绘制。高度像 ** cube-map 面方向/射线预计算 + D3DXFillCubeTexture**。具体业务用途（环境贴图/法线立方图/其它）**未确认，不臆断**。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x6209E7B0`, `0x6209E820`, `0x620AC430`, `0x620DDBDB`, `0x620DDC70`, `0x620DDC75`, `0x620E3505`
- **置信度**: low

### `0x620CBF26` — `render2d_unnamed_620CBF26`
- **大小**: 598 B
- **摘要**: **`D3DXFillTexture` 等价物（2D）**：`GetLevelCount` 遍历每级，`GetSurfaceLevel` 取级 → `sub_620DE08D` 建描述（首级 flags=0x20000）→ `sub_620E3505` 取对象；三层嵌套循环按 `((i+0.5)/W,(j+0.5)/H,(k+0.5)/D)` 归一化后调 `a2` 回调写 16 B/texel，最后 `LockRect`(vtable+8) 上传。Stride 16 B 即 FVF 顶点格式填充。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x6209E7B0`, `0x6209E820`, `0x620AC430`, `0x620DDC54`, `0x620DE088`, `0x620DE08D`, `0x620E3505`
- **置信度**: high

### `0x620CC17C` — `render2d_unnamed_620CC17C`
- **大小**: 73 B
- **摘要**: 纹理通道取值器（`__usercall`，通道号走 ecx）。**已读汇编**：1→`[eax]`，2→`[eax+8]`，4→`[eax+4]`，8→`[eax+0xC]`，16→灰度 `0.2125*R + 0.7154*G + 0.0721*B`（NTSC 亮度系数，常量在 .rdata，已逐个核对），其它→`0.0`。建议命名 `D3DXTextureChannelGet`。 [ASM-VERIFIED]
- **调用者**: `0x620CC1C5`
- **被调者**: （无）
- **置信度**: high

### `0x620CC1C5` — `render2d_unnamed_620CC1C5`
- **大小**: 2046 B
- **摘要**: 最大函数（2046 B，无内部调用者）。双纹理（a2 源 / a3 目标）立方环境图滤波：校验 `GetType`+`GetLevelCount`+`sub_620CAD06` 尺寸/格式一致性，为每级分配 4×16 B/px + 3 个 4 B/px 行缓冲；逐面读 4 条相邻边（`(i+1)%size` 回绕），用 `sub_620CC17C` 取通道，按 `a5` 位掩码（0x10000/0x20000/0x80000/0x100000）控制边缘与回绕，用 `0.125` 做 8 邻域盒式滤波并做类 Sobel 求导得 3 分量，归一化到 [0,1] 存 4 float/texel，末尾 `sub_620CEAFD` 做向量归一。语义接近 **D3DXFilterCubeTexture / 法线图滤波**，但确切对应哪个 D3DX API **未定，不臆断**。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x6209E7B0`, `0x6209E820`, `0x620AC430`, `0x620CAD06`, `0x620CC17C`, `0x620CEAFD`, `0x620DDBDB`, `0x620DDC70`, `0x620DDC75`, `0x620E3505`
- **置信度**: low

### `0x620CCAC9` — `render2d_unnamed_620CCAC9`
- **大小**: 184 B
- **摘要**: 带矩形校验的单级 surface 拷贝：`sub_620D7C62` 建临时描述，`sub_620DA074` 解析源 surface；给了矩形就校验上下界（越界返回 `0x8876086C` = `D3DERR_INVALIDCALL`），否则取整幅矩形，再调 `sub_620CAF5E`（`D3DXLoadSurfaceFromSurface` 内核）。即 `D3DXLoadSurfaceFromSurface` 的薄封装。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CAF5E`, `0x620D7C62`, `0x620D7C7B`, `0x620DA074`
- **置信度**: high

### `0x620CCB81` — `render2d_unnamed_620CCB81`
- **大小**: 422 B
- **摘要**: **快速路径**版 surface 拷贝：若两 surface 的 1024 B 描述块 `memcmp` 相同、且 `(u16)a7 != 5 && !a8`、且源矩形与目标矩形**尺寸相等**，则 `GetDevice`+`AddRef` 后走 `StretchRect`(vtable+112) 直接返回；否则回落 `sub_620DDC75`(建 surface) + `sub_620CAF5E` 通用路径。即 `D3DXLoadSurfaceFromSurface` 的同尺寸快路径。 [PSEUDO-ONLY]
- **调用者**: `0x620CD263`
- **被调者**: `0x620CAF5E`, `0x620D30AF`, `0x620DDBDB`, `0x620DDC70`, `0x620DDC75`
- **置信度**: high

### `0x620CCD27` — `render2d_unnamed_620CCD27`
- **大小**: 188 B
- **摘要**: 带矩形校验的**卷/立方** surface 拷贝：`sub_620DA074` 解析源；给了矩形就同时校验 x/y/z 三个方向上下界（`v16[2]>w`、`v16[5]>depth` 等），越界 `0x8876086C`；否则整幅。再调 `sub_620CB12D`（卷纹理版加载内核）。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CB12D`, `0x620D7C62`, `0x620D7C7B`, `0x620DA074`
- **置信度**: high

### `0x620CCDE3` — `render2d_unnamed_620CCDE3`
- **大小**: 134 B
- **摘要**: 卷 surface 拷贝薄封装：`sub_620DDC54` 建临时对象，`sub_620DE08D` 构建 surface 级描述（`a1==a4` 自拷贝时 flags=0x10001），再调 `sub_620CB12D`。即 `D3DXLoadVolumeSurfaceFromSurface` 一侧的入口。 [PSEUDO-ONLY]
- **调用者**: `0x620CD263`
- **被调者**: `0x620CB12D`, `0x620DDC54`, `0x620DE088`, `0x620DE08D`
- **置信度**: high

### `0x620CCE69` — `render2d_unnamed_620CCE69`
- **大小**: 960 B
- **摘要**: **`D3DXFilterTexture` 等价物**（960 B）：`GetType` 判定 3/4/5（2D/Cube/Volume），其它一律 `0x8876086C`；`a2==4` 时按 `GetLevelCount` 与 `(type==5?6:1)` 展开面数。按类型用 `sub_620DDBDB`(stage) 或 `sub_620DDC54` 以 `eh vector constructor iterator` 批量构造描述对象；逐级 `GetSurfaceLevel` 取每级每面 → `sub_620DDC75`/`sub_620DE08D` 建加载对象 → `sub_620D7CF0` → 末尾 `sub_620D9D7B` 执行实际滤波（`a3`=filter 类型，`a4`=目标）。三条清理路径分别调 `sub_620CB7C5`/`sub_620CB810` 析构数组。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x6209E7B0`, `0x6209E820`, `0x620A06FC`, `0x620CB7C5`, `0x620CB810`, `0x620D7C62`, `0x620D7C7B`, `0x620D7CF0`, `0x620D9D7B`, `0x620DDC75`, `0x620DE08D`, `0x621059EA`
- **置信度**: high

### `0x620CD263` — `render2d_unnamed_620CD263`
- **大小**: 740 B
- **摘要**: **`D3DXCreateTexture` + 逐级 mipmap 填充**（740 B）：`GetType` 校验；`a4==-1` 时用 `GetTextureDesc`/`GetVolumeTextureDesc` 的宽高是否 `(n-1)&n == 0`（2 的幂）来自动定级，默认标志 524292 = `0x80004`；逐级每面 `GetSurfaceLevel` 取相邻两级 surface，`i+1 < count` 时调 `sub_620CCB81`(2D) 或 `sub_620CCDE3`(卷) 做逐级下采样拷贝以生成 mip 链。 [PSEUDO-ONLY]
- **调用者**: `0x620CD9F6`
- **被调者**: `0x620CCB81`, `0x620CCDE3`
- **置信度**: high

### `0x620CD547` — `render2d_unnamed_620CD547`
- **大小**: 531 B
- **摘要**: **`D3DXFillVolumeTexture` 等价物**（531 B）：`GetLevelCount` 遍历，`GetVolumeTextureDesc` 取宽高深，按 FVF stride 16 B 用 `sub_620AC430` 批量构造顶点缓冲；逐级逐 depth 层 `LockBox`(vtable+60) 取写指针，每层 `sub_620DDC75` 建对象 → `sub_620E3505`；三层循环用 `((i+0.5)/W,(j+0.5)/H,(k+0.5)/D)` 归一化调 `a2` 回调填充，末尾 `LockBox` 上传。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x6209E7B0`, `0x6209E820`, `0x620AC430`, `0x620DDBDB`, `0x620DDC70`, `0x620DDC75`, `0x620E3505`
- **置信度**: high

### `0x620CD9F6` — `render2d_unnamed_620CD9F6`
- **大小**: 1651 B
- **摘要**: **`D3DXCreateTextureFromFileEx` 内核**（1651 B，被 620CE069/0A9/0E9 三个 type=3/5/4 包装调用）。校验参数 → `sub_620DA074` 解析源 → 沿 `D3DXTextureInfo` 的 mip 链与面链统计级数/面数（type 5 必须 6 面否则 `0x80004005`）→ 未指定格式时 `sub_620CAD06`/`sub_620CAE0D`/`sub_620CAEEF` 自选（`a10!=3 && a9==20` 提升到 22）→ `sub_620CB2F0` 创建纹理 → 按 type 走 vtable+80/84/88 三套 `LockRect`/`LockBox` → 逐级逐面 `sub_620CAF5E`(2D/立方) 或 `sub_620CB12D`(卷) 上传像素 → 需要时 `sub_620CD263` 补 mip 链 → vtable+116 收尾。结果 surface 写入 `*a17`。 [PSEUDO-ONLY]
- **调用者**: `0x620CE069`, `0x620CE0A9`, `0x620CE0E9`
- **被调者**: `0x620A06FC`, `0x620CAD06`, `0x620CAE0D`, `0x620CAEEF`, `0x620CAF5E`, `0x620CB12D`, `0x620CB2F0`, `0x620CD263`, `0x620D7C62`, `0x620D7C7B`, `0x620DA074`
- **置信度**: high

### `0x620CE069` — `render2d_unnamed_620CE069`
- **大小**: 64 B
- **摘要**: `sub_620CD9F6` 的 **type=3（2D 纹理）** 入口包装：16 个实参转发，第 6 实参固定 1、末位 type 固定 3。被 620CE12A/18D/1F0/258 四处加载器调用。 [PSEUDO-ONLY]
- **调用者**: `0x620CE12A`, `0x620CE18D`, `0x620CE1F0`, `0x620CE258`
- **被调者**: `0x620CD9F6`
- **置信度**: high

### `0x620CE0A9` — `render2d_unnamed_620CE0A9`
- **大小**: 64 B
- **摘要**: `sub_620CD9F6` 的 **type=5（卷纹理）** 入口包装：转发全部实参，type 固定 5。被 620CE2F0/350/3B0/415 四处调用。 [PSEUDO-ONLY]
- **调用者**: `0x620CE2F0`, `0x620CE350`, `0x620CE3B0`, `0x620CE415`
- **被调者**: `0x620CD9F6`
- **置信度**: high

### `0x620CE0E9` — `render2d_unnamed_620CE0E9`
- **大小**: 65 B
- **摘要**: `sub_620CD9F6` 的 **type=4（立方纹理）** 入口包装：转发全部实参，type 固定 4。被 620CE4AA/510/576/5E1 四处调用。 [PSEUDO-ONLY]
- **调用者**: `0x620CE4AA`, `0x620CE510`, `0x620CE576`, `0x620CE5E1`
- **被调者**: `0x620CD9F6`
- **置信度**: high

### `0x620CE12A` — `render2d_unnamed_620CE12A`
- **大小**: 99 B
- **摘要**: 从 **Unicode 路径字符串** 加载 2D 纹理：`sub_620E3CBF` 建 helper → `sub_620E3CD1(lpWideCharStr, 0)` 解出文件内容/尺寸 → 转发 620CE069。第二实参 0 与 620CE18D 的 1 构成**同族变体**（疑为 W/Ex 两条通道，**未核**）。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE069`, `0x620E3CBF`, `0x620E3CD1`, `0x620E3EEC`
- **置信度**: medium

### `0x620CE18D` — `render2d_unnamed_620CE18D`
- **大小**: 99 B
- **摘要**: 从 Unicode 路径字符串加载 2D 纹理，与 620CE12A 结构完全同构，**仅** `sub_620E3CD1` 第二实参不同（本处 1）。同族变体，语义差别**未核，不臆断**。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE069`, `0x620E3CBF`, `0x620E3CD1`, `0x620E3EEC`
- **置信度**: medium

### `0x620CE1F0` — `render2d_unnamed_620CE1F0`
- **大小**: 104 B
- **摘要**: 从 **资源（hModule + lpName）** 加载 2D 纹理：`unknown_libname_26` 建 helper → `sub_620E3F31(hModule, lpName, 1, 0)` 定位资源 → 转发 620CE069。疑为 `D3DXCreateTextureFromResourceEx`。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE069`, `0x620E3EF7`, `0x620E3F04`, `0x620E3F31`
- **置信度**: medium

### `0x620CE258` — `render2d_unnamed_620CE258`
- **大小**: 104 B
- **摘要**: 从资源加载 2D 纹理，与 620CE1F0 结构同构，**仅** `sub_620E3F31` 第四实参不同（本处 1）。同族变体，差别**未核**。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE069`, `0x620E3EF7`, `0x620E3F04`, `0x620E3F31`
- **置信度**: medium

### `0x620CE2F0` — `render2d_unnamed_620CE2F0`
- **大小**: 96 B
- **摘要**: 从 **Unicode 路径字符串** 加载 **卷纹理**：`sub_620E3CD1(...,0)` → 转发 620CE0A9（type=5）。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0A9`, `0x620E3CBF`, `0x620E3CD1`, `0x620E3EEC`
- **置信度**: medium

### `0x620CE350` — `render2d_unnamed_620CE350`
- **大小**: 96 B
- **摘要**: 从 Unicode 路径字符串加载卷纹理，与 620CE2F0 同构，**仅** `sub_620E3CD1` 第二实参不同（本处 1）。同族变体。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0A9`, `0x620E3CBF`, `0x620E3CD1`, `0x620E3EEC`
- **置信度**: medium

### `0x620CE3B0` — `render2d_unnamed_620CE3B0`
- **大小**: 101 B
- **摘要**: 从 **资源** 加载卷纹理：`sub_620E3F31(hModule, lpName, 1, 0)` → 转发 620CE0A9（type=5）。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0A9`, `0x620E3EF7`, `0x620E3F04`, `0x620E3F31`
- **置信度**: medium

### `0x620CE415` — `render2d_unnamed_620CE415`
- **大小**: 101 B
- **摘要**: 从资源加载卷纹理，与 620CE3B0 同构，**仅** `sub_620E3F31` 第四实参不同（本处 1）。同族变体。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0A9`, `0x620E3EF7`, `0x620E3F04`, `0x620E3F31`
- **置信度**: medium

### `0x620CE4AA` — `render2d_unnamed_620CE4AA`
- **大小**: 102 B
- **摘要**: 从 **Unicode 路径字符串** 加载 **立方纹理**：`sub_620E3CD1(...,0)` → 转发 620CE0E9（type=4）。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0E9`, `0x620E3CBF`, `0x620E3CD1`, `0x620E3EEC`
- **置信度**: medium

### `0x620CE510` — `render2d_unnamed_620CE510`
- **大小**: 102 B
- **摘要**: 从 Unicode 路径字符串加载立方纹理，与 620CE4AA 同构，**仅** `sub_620E3CD1` 第二实参不同（本处 1）。同族变体。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0E9`, `0x620E3CBF`, `0x620E3CD1`, `0x620E3EEC`
- **置信度**: medium

### `0x620CE576` — `render2d_unnamed_620CE576`
- **大小**: 107 B
- **摘要**: 从 **资源** 加载立方纹理：`sub_620E3F31(hModule, lpName, 1, 0)` → 转发 620CE0E9（type=4）。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0E9`, `0x620E3EF7`, `0x620E3F04`, `0x620E3F31`
- **置信度**: medium

### `0x620CE5E1` — `render2d_unnamed_620CE5E1`
- **大小**: 107 B
- **摘要**: 从资源加载立方纹理，与 620CE576 同构，**仅** `sub_620E3F31` 第四实参不同（本处 1）。同族变体。 [PSEUDO-ONLY]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: `0x620CE0E9`, `0x620E3EF7`, `0x620E3F04`, `0x620E3F31`
- **置信度**: medium

### `0x620CE84F` — `render2d_unnamed_620CE84F`
- **大小**: 45 B
- **摘要**: 浮点近似相等判定。**已读汇编**：`fld a1; fsub a2` 后分别与 `flt_62110D34 = -1.1920929e-7`、`flt_62110D30 = +1.1920929e-7` 比较（即 ±FLT_EPSILON），落在区间内返回 1。等价 `fabs(a-b) <= FLT_EPSILON`。被 11 处调用，call site 全部落在 0x620D1xxx 的 D3DX 内层例程（实测 11 条 `call sub_620CE84F`）。 [ASM-VERIFIED]
- **调用者**: `0x620D136F`, `0x620D143B`, `0x620D1502`, `0x620D1593`, `0x620D180E`, `0x620D18AC`, `0x620D1D26`, `0x620D1E1E`, `0x620D1EDA`, `0x620D1F7A`, `0x620D236C`
- **被调者**: （无）
- **置信度**: high

### `0x620CE88F` — `render2d_unnamed_620CE88F`
- **大小**: 13 B
- **摘要**: **D3DX CPU 特性分派安装器**（非业务逻辑）。**已读汇编**：`push 1; call sub_620E426A` 后 `jmp off_6211EA78`（间接跳转）。`sub_620E426A` 会把 57 槽（0x39 dword）实现表 `off_6211EAA8` → `off_6211E9C0`，依据 `DisableD3DXPSGP` 环境变量与 `IsProcessorFeaturePresent(7/10/6)` 选择 SSE/PIII/MMX 变体。本函数 = 「强制初始化后调用对应槽」。 [ASM-VERIFIED]
- **调用者**: `0x620CE88F`, `0x620CE89C`
- **被调者**: `0x620E426A`
- **置信度**: high

### `0x620CE8A2` — `render2d_unnamed_620CE8A2`
- **大小**: 42 B
- **摘要**: **D3DX CPU 特性分派安装器**（同族，**带实参转发**）。**已读汇编**：`push 1; call sub_620E426A` → `retn 0x18` 共 6 实参；把 arg_14（float）经 `fld/fstp` 压栈，再依次 `push` 5 个 int，`call off_6211EA04`。注意这里用的是 `call` + 手工压栈（**不是 `jmp`**），因为要把 x87 寄存器里的 float 落成内存实参。 [ASM-VERIFIED]
- **调用者**: `0x620CE8A2`, `0x620CE8CC`
- **被调者**: `0x620E426A`
- **置信度**: high

### `0x620CE8D2` — `render2d_unnamed_620CE8D2`
- **大小**: 142 B
- **摘要**: **Hermite 型样条求值（2 分量）**：`retn 0x18`（6 实参 = dst + 4 控制点 + t）。**已读汇编**：权重 `w0=t³·2-3t²+1`、`w1=t³-2t²+t`、`w2=3t²-2t³`、`w3=t³-t²`（常量 `3.0`/`1.0` 已核 `.rdata`），对 4 个控制点的 x 与 y 各算一次。即标准 Catmull-Rom/Hermite 基。数据槽 `.data:6211EAEC`。 [ASM-VERIFIED]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: （无）
- **置信度**: high

### `0x620CE960` — `render2d_unnamed_620CE960`
- **大小**: 42 B
- **摘要**: **D3DX CPU 特性分派安装器**（同族，**带实参转发**）。**已读汇编**：`push 1; call sub_620E426A` → `retn 0x18`；仅 arg_14 是 float（`fld/fstp` 落栈），其余 5 个为 int，`call off_6211EA7C`。与 620CE8A2 同形态、仅分派槽不同。 [ASM-VERIFIED]
- **调用者**: `0x620CE960`, `0x620CE98A`
- **被调者**: `0x620E426A`
- **置信度**: high

### `0x620CE990` — `render2d_unnamed_620CE990`
- **大小**: 175 B
- **摘要**: **三次样条求值（2 分量）**，与 620CE8D2 并列的第二组权重。**已读汇编**：`w0=2t²-t³-t`、`w1=3t³-5t²+2`、`w2=4t²-3t³+t`、`w3=t³-t²`，整体再乘 `0.5`（`2.0/3.0/4.0/5.0/0.5` 五个常量**全部**核过 `.rdata`）。结果 = `0.5·Σ(wᵢ·Pᵢ)`，x/y 各一。确切对应哪个 D3DX API **未核，不臆断**（形似均匀 B 样条变体）。数据槽 `.data:6211EB64`。 [ASM-VERIFIED]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: （无）
- **置信度**: high

### `0x620CEA3F` — `render2d_unnamed_620CEA3F`
- **大小**: 47 B
- **摘要**: **D3DX CPU 特性分派安装器**（同族，**带实参转发**）。**已读汇编**：`push 1; call sub_620E426A` → `retn 0x18`；arg_10 与 arg_14 **两个都是 float**（两次 `fld/fstp` 落栈），其余 4 个为 int，`call off_6211EA80`。是三个带参桩里唯一的「4 int + 2 float」形态。 [ASM-VERIFIED]
- **调用者**: `0x620CEA3F`, `0x620CEA6E`
- **被调者**: `0x620E426A`
- **置信度**: high

### `0x620CEA74` — `render2d_unnamed_620CEA74`
- **大小**: 67 B
- **摘要**: **三角形面积坐标插值（2 分量）**：**已读汇编**，`retn 0x18`。`out.x = P1.x + s·(P2.x-P1.x) + t·(P3.x-P1.x)`，y 同理。注意**只用 3 个基点**，故是重心/面积坐标而非四角双线性。数据槽 `.data:6211EB68`，与 620CE8D2/620CE990 同族，共同构成 D3DX 的 6 实参求值器表。 [ASM-VERIFIED]
- **调用者**: （无内部调用者 —— 入口/回调/导出/仅被间接调用）
- **被调者**: （无）
- **置信度**: high

### `0x620CEAB7` — `render2d_unnamed_620CEAB7`
- **大小**: 13 B
- **摘要**: **D3DX CPU 特性分派安装器**（同族）。`push 1; call sub_620E426A` 后 `jmp off_6211E9C0`（0 号槽）。**已核数据定义**：`off_6211E9C0 dd offset sub_620CEAB7` —— 分派表首槽在初始化前**回指自身**，初始化时被 `sub_620D1DB3` 覆盖，是 D3DX8 静态链接库的典型自引用桩。 [ASM-VERIFIED]
- **调用者**: `0x620CEAB7`, `0x620CEAC4`
- **被调者**: `0x620E426A`
- **置信度**: high

### `0x620CEACA` — `render2d_unnamed_620CEACA`
- **大小**: 13 B
- **摘要**: **D3DX CPU 特性分派安装器**（同族）。`push 1; call sub_620E426A` 后 `jmp off_6211E9E4`。 [ASM-VERIFIED]
- **调用者**: `0x620CEACA`, `0x620CEAD7`
- **被调者**: `0x620E426A`
- **置信度**: high

### `0x620CEADD` — `render2d_unnamed_620CEADD`
- **大小**: 13 B
- **摘要**: **D3DX CPU 特性分派安装器**（同族）。`push 1; call sub_620E426A` 后 `jmp off_6211E9D4`。 [ASM-VERIFIED]
- **调用者**: `0x620CEADD`, `0x620CEAEA`
- **被调者**: `0x620E426A`
- **置信度**: high

## 批次小结

- 已确认 26 个 / 存疑 14 个（其中 medium 12 个、low 2 个）

### 本批发现的关键线索

1. **本批是 D3DX8 静态库，不是 GA 业务代码。**（见上方 blockquote）判定链条：`sub_620E426A` 的 `"DisableD3DXPSGP"` 字符串 + `IsProcessorFeaturePresent` 分派 + 57 槽实现表整体拷贝；这三点任一都可确证 D3DX，三点齐备。
2. **完整复原出两条纹理工具链**，且都能与 D3DX8 公开 API 一一对上：
   - 加载链：`0x620CE12A/18D/1F0/258`（2D）· `0x620CE2F0/350/3B0/415`（卷）· `0x620CE4AA/510/576/5E1`（立方）→ 统一汇聚到 `0x620CE069`/`0x620CE0A9`/`0x620CE0E9`（按 type=3/5/4 固定）→ 全部进入内核 `0x620CD9F6`（= `D3DXCreateTextureFromFileEx`，1651 B）。
   - 过滤/填充链：`0x620CCE69`（`D3DXFilterTexture`）· `0x620CBF26`（`D3DXFillTexture`）· `0x620CD547`（`D3DXFillVolumeTexture`）· `0x620CD263`（建纹理 + 逐级 mip 生成）。
3. **拷贝链三个层级全部识别**：`0x620CCAC9`（带矩形校验）· `0x620CCB81`（同尺寸走 `StretchRect` 快路径）· `0x620CCD27`/`0x620CCDE3`（卷 surface 版）。越界统一返回 `0x8876086C` = `D3DERR_INVALIDCALL`，已按十六进制核对。
4. **数学/求值辅助函数已逐条读汇编确认**（非伪 C 猜测）：
   - `0x620CE84F`：`fabs(a-b) <= FLT_EPSILON`（±1.1920929e-7，常量已核）
   - `0x620CC17C`：通道取值，含 NTSC 灰度 `0.2125/0.7154/0.0721`（三个常量已核）
   - `0x620CE8D2`：Hermite/Catmull-Rom 基 `t³±…`（3.0/1.0 已核）
   - `0x620CE990`：第二组三次基，整体 ×0.5（2/3/4/5/0.5 五个常量全部核过）
   - `0x620CEA74`：三角形面积坐标插值 `P1 + s·(P2-P1) + t·(P3-P1)`（**只用 3 个基点**，不是四角双线性）
5. **7 个 CPU 分派桩**（`0x620CE88F/8A2/960/EA3F/EAB7/EACA/EADD` 等）已确认为 `push 1; call sub_620E426A` + 尾随 `jmp off_xxxx`（无参型，4 个）或 `call off_xxxx` + 手工压栈转发（带 float 实参型，3 个）两种形态，其中 `0x620CEAB7` 的分派表首槽 `off_6211E9C0` **回指自身**，初始化后才被 `sub_620D1DB3` 覆盖。

### 需要主程跟进的事项

1. **【最高优先】批次切分口径要修正。** `plan_batches.py` 把 `0x620CB7C5–0x620CEAEA` 判成 `render2d` 业务域，实际是 D3DX8 库。建议给 `plan_batches.py` / `build.py` 增加一条规则：**凡调用 `sub_620E426A` 或引用 `DisableD3DXPSGP` 或占用 `off_6211EAA8` 57 槽表的函数，一律归 library**，否则后续每一批都会把 D3DX 当业务函数重复深挖，白白消耗额度。
2. **`0x620CB85B` 与 `0x620CC1C5` 仍存疑（low）**，我未深挖：二者都能读出「读像素 → 按方向/邻域变换 → 回调写回」的骨架，但**确切是哪个 D3DX 面/边滤波 API 我不敢定**。按维护者「不编造、不硬啃」裁决，保留为 low。若后续要定，建议从 `0x620E3505` 返回对象的 vtable 反查（vtable+8 = LockRect/LockBox，vtable+0 = 析构），可确认它是 `IDirect3DTexture8` 还是 `IDirect3DCubeTexture8` / `IDirect3DVolumeTexture8` 派生。
3. **12 个加载器包装存在「同族成对」模式**：`(...0)` 与 `(...1)` 各一个（`0x620CE12A` vs `18D`、`1F0` vs `258`、`2F0` vs `350`、`3B0` vs `415`、`4AA` vs `510`、`576` vs `5E1`）。差别只是 `sub_620E3CD1` / `sub_620E3F31` 的第 2/4 实参。这正是 D3DX8 的 `D3DXCreateTextureFromFile` vs `...FromFileEx`（以及 Resource 对应版本）的成对导出。**但我没有读到 `sub_620E3CD1`/`sub_620E3F31` 的实现**，所以哪一个是 `Ex` 版本**未确认**，已在明细中标注「未核」。
4. **本批未消耗任何 MCP 调用额度**（限额 25 次，实耗 0）。全部证据来自仓库内静态导出 `reverse/ida_pseudo/Iks2DGrp.c`（行号 76171–79260）与 `reverse/ida_asm/Iks2DGrp.dll.asm`，可复现。
5. **未做 Rust 侧对照**：按铁律，未核实的一律留空，本批不出 Rust 对照结论。

### 证据与可复现性

| 项 | 值 |
|---|---|
| 伪 C 证据 | `reverse/ida_pseudo/Iks2DGrp.c` 行 76171–79260（40 个函数全覆盖，0 缺失） |
| 汇编证据 | `reverse/ida_asm/Iks2DGrp.dll.asm`（`sub_620E426A` @177014–177111，`sub_620CE84F`、`sub_620CE8D2`、`sub_620CE990`、`sub_620CEA74`、`sub_620CC17C` 全文核对） |
| 常量核对 | `.rdata` 中 `flt_62110D30/34`(±1.1920929e-7)、`flt_621116D4`(0.5)、`D8/DC/E0`(0.2125/0.7154/0.0721)、`E4`(0.125)、`E8`(-1.0)、`EC`(3.0)、`F0/F4/F8`(4.0/5.0/2.0) 逐个确认 |
| 字符串 | `243529: aDisabled3dxpsg db 'DisableD3DXPSGP',0`（DATA XREF: sub_620E426A+5E） |
| 分派表 | `off_6211EAA8`(初值 `sub_620D1DB3` + 56 项) → `off_6211E9C0`，`0x39` dword `rep movsd` |
| 导出核对 | 115 条 `Exported entry` 与 40 个 EA **零交集** |
| MCP 消耗 | 0 / 25 |

