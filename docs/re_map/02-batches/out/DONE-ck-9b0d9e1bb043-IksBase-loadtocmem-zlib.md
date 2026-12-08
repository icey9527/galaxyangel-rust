# B104 · IksBase · LoadToCMem 文件装入与 zlib 解压 (content_key=9b0d9e1bb043)

- 批次 ID: B104
- content_key: 9b0d9e1bb043
- 模块: IksBase
- 功能域: 队列标注 `save_load`；**实测为 file-io + zlib 解压（资源装载，非存档）**，与 `save_load` 不符但**接近**——它是**读**方向的资源装入，见小结
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T11:26:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm` `13073–13203` + `FUNCTION CHUNK AT 620076C0`
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c` `6703–6751`
- 汇编/伪 C 逐指令对照 → `[ASM-VERIFIED]`

---

## 函数明细

### `0x62007550` — `LoadToCMem` (`?LoadToCMem@@YAKPBDPAVCMem@@@Z`)
- **大小**: 357 B（含 SEH；另有 `FUNCTION CHUNK AT 620076C0` 异常清理块 + `62025310` unwind 块）
- **摘要**: **把一个文件整个装进 `CMem`，若首字节是 `'Z'` 则当作 zlib 流解压后再装**。走 Win32 MMIO 而非裸 `CreateFile`：`mmioOpenA` → 先发 `MMIOM_` 私有消息 `0x8001`（若归档缓存里已有该成员则直接拷贝、跳过读盘）→ `mmioSeek` 取长度 → `CMem::Alloc` 分配 → `mmioRead` 读满 → 判 `'Z'` 决定是否 `ZUncompressMem2CMem` → 结果覆盖到出参 `CMem`。
- **证据**: `[ASM-VERIFIED]`
  - **打开**：`13098–13101` `push 0 (fdwOpen) / push 0 (pmmioinfo) / push eax (pszFileName) / call ds:__imp_mmioOpenA`。失败 → `mov eax,411100FFh` 返回（伪 C `1091633407` 同值）。
  - **私有消息 `0x8001`**：`13119–13124` `push 0 (lParam2) / push ebx (lParam1=CMem*) / push 8001h (uMsg) / push esi (hmmio) / call ds:__imp_mmioSendMessage`；`test eax,eax / jnz loc_62007697` —— 非 0 即「已在缓存中」，直接跳到收尾，不读盘。**该消息由 `pIOProc` 转给 `sub_62007280` 处理**（`pIOProc` 的 `case 0x8001` 分支，汇编 `11944–11955`）：`sub_62007280` 里 `mov ecx,[eax+14h]` 取归档信息里的 `CMem*` 缓存，命中则 `??4CMem@@QAEAAV0@ABV0@@Z` 拷贝并返回 `[CMem+0x10]`（= `CMem::GetSize` 的 `+4` dword），未命中则 `CMem::Alloc(entry->size)` + `SetInternalFilePointer` + `ReadInternalFile` 现场读。**这条缓存路径是 LoadToCMem 的加速主干**。
  - **求长度**：`13127–13132` `push 2 (iOrigin=SEEK_END) / push eax(0) (lOffset) / call ds:__imp_mmioSeek` → `mov edi,eax`；`cmp edi,0FFFFFFFFh / jnz`，失败 → `0x411100FE`（伪 C `1091633406`）。
  - **回绕**：`13150–13152` `push 0 (lOffset) / push 0 (iOrigin=SEEK_SET) / call ebp (mmioSeek)`。
  - **分配**：`13153–13155` `push edi (size) / mov ecx,ebx / call ?Alloc@CMem@@QAEPAXI@Z`。失败 → `0x311100FD`（伪 C `823197949`）。
  - **读**：`13174–13176` `push edi (cch) / push ebp (pch) / push esi (hmmio) / call ds:__imp_mmioRead`；`cmp eax,0FFFFFFFFh / jnz`，失败 → `0x411100FC`（伪 C `1091633404`）。
  - **zlib 判据**：`13205` `cmp byte ptr [ebp+0], 5Ah ; 'Z' / jnz loc_62007697` —— **只看首字节 `0x5A`**，即 zlib 流头 `0x78`? 不，`'Z'`=`0x5A`。见下方「判据说明」。
  - **解压**：`13208–13214` `lea ecx,[esp+30h+var_20] / call ??0CMem@@QAE@XZ`（栈上临时 `CMem`）→ `push ecx (&temp) / push edi (size) / push ebp (buffer) / call ?ZUncompressMem2CMem@@YAHQAEHAAVCMem@@@Z` → `test eax,eax / jnz loc_62007689`，**返回 0 表示成功**，成功则 `??4CMem@@QAEAAV0@ABV0@@Z`（出参 ← 临时）→ `??1CMem@@UAE@XZ` 析构临时。
  - **收尾**：`loc_62007697` 统一 `push 0 / push esi / call mmioClose`，`xor eax,eax` 返回 0（成功）。
  - 全函数由 `SEH` 包裹（`?LoadToCMem@@YAKPBDPAVCMem@@@Z_SEH`），异常路径走 `FUNCTION CHUNK AT 620076C0` 关闭 `hmmio`。
- **调用者**: `CIdxRead::Open(char const *)+0x49`；`.rdata:off_62029918` 导出表
- **置信度**: high

**判据说明（重要，勿误读）**：汇编为 `cmp byte ptr [ebp+0], 5Ah`，即比较首字节 `'Z'`。这**不是** zlib 标准的 `0x78` 过滤器判据。Ikusabu 在本函数里用的是自家的「已压缩」标记约定：首字节 `'Z'` 即视为压缩流。zlib 1.1.3 实际流头通常为 `0x78 0x9C` / `0x78 0x01` / `0x78 0xDA`。**两者不矛盾但也不等价** —— 说明打包工具在写入时要么额外加了 `'Z'` 前缀（此时 `ZUncompressMem2CMem` 内部会跳过该字节），要么该版本 zlib 头被改过。此点仅凭本函数无法定论，已在存疑边界外（指令级事实已确认，只是「为何是 'Z'」需要主程结合打包工具确认）。

---

## 批次小结

- **已确认 1 / 存疑 0**
- **本批是纯业务吗：是。** `LoadToCMem` 是 Ikusabu 自研的资源装载入口：
  - 它**不是** zlib 库函数（zlib 区间 `0x6200E280–0x620156E0` 未被命中）
  - 它**调用** zlib wrapper `?ZUncompressMem2CMem` —— 正是任务书点名的「4 个业务边界 wrapper」之一，**属业务侧调用方**，边界判断正确
  - 内存走自研 `CMem::Alloc`（内部再落到 size-class 池），不走 CRT
  - I/O 走 Win32 MMIO 而非裸文件 API，以便复用 IPF 归档的 IOProc
- **关键线索**：
  1. **`0x8001` 是 IksBase 私有 MMIO 消息**，语义 = 「把这个成员整块给我」。它由 `pIOProc` 分派到 `sub_62007280`，后者优先命中归档内的 `CMem*` 缓存（`[mmioinfo+0x14]`），未命中才现场读。**移植时必须保留这条消息的编号 `0x8001` 与 `pIOProc` 的 `case` 分支**，否则 `LoadToCMem` 会走慢路径甚至读到脏数据。
  2. `LoadToCMem` 的四个失败码成谱系：`0x411100FF`（open 失败）/ `0x411100FE`（seek 取长失败）/ `0x411100FC`（read 失败）同属 `0x4111xxxx`（与上一批 `CIpfRead` 族一致），`0x311100FD`（alloc 失败，属内存子系统 `0x3111xxxx`）。**读方向错误码统一 `0x4111`**，可与写方向区分。
  3. `ZUncompressMem2CMem` **返回 0 为成功**（`test eax,eax / jnz` → 非 0 才跳过赋值），与 Win32 习惯相反，移植时极易写反。
- **需要主程跟进**：
  1. **`'Z'` 压缩判据需要打包工具侧确认**：本函数以首字节 `'Z'`(0x5A) 而非 zlib 标准 `0x78` 判定压缩。请结合打包工具 / `ZCompFn2Fn` 的写出逻辑确认前缀约定，否则移植后解压会全量失败或全量跳过。
  2. **域标注偏差**：queue 标 `save_load`，实际是**资源装载（读）**入口，不是存档（写）。若按 `save_load` 检索存档系统会误命中。建议改 `file-io / resource-load`。
  3. `LoadToCMem` 在 `mmioSendMessage` 返回非 0 时**不校验出参 `CMem` 是否有效**，直接把缓存拷贝过去；移植时若缓存为空壳会静默拿到空数据。建议加断言。
  4. 本函数依赖 `CIdxRead::Open` 先完成 `InstallIPFProc` 注册（见 B103 `0x62006880`），**调用顺序不能反**：`LoadToCMem` → `mmioOpenA` → 若无 IPF IOProc 则 `.ipf` 打不开，直接落 `0x411100FF`。

## 附：待补派函数跟踪

主程点名关注的 `0x6200BCC0`（`CMMTimer` 工作线程循环）与 `0x6200B940`（`CMMTimer` 析构链）**均未出现在本批 EA 列表中**（本批仅 1 个 EA：`0x62007550`，已核对）。在 B103 档案的小结里已记一笔，此处一并确认：两函数**仍未建档**，建议抽到时与 `0x6200BBD0` / `0x6200BC90` / `0x6200BD10` 合并成完整 `CMMTimer` 生命周期档案。
