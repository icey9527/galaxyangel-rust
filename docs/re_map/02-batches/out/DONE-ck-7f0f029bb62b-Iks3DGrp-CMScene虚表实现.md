# ck-7f0f029bb62b · Iks3DGrp · CMScene 虚表实现（场景加载/节点动画/设备体） (content_key=7f0f029bb62b)

- 批次 ID: B045（会漂移，实际标识看 content_key）
- content_key: **7f0f029bb62b**
- 模块: Iks3DGrp
- 功能域: 队列标注 `battle_3d` —— **基本正确，但偏窄，见小结**
- 处理函数数: 26
- 已确认: 26 / 存疑: 0
- 完成时间: 2026-12-08T11:42:00+09:00
- 执行者: wa3

## ★★ 本批身份：`CMScene` 的虚表 `off_10067550` 全部 26 个槽

**这是本批最强的结构性证据**：26 个 EA 的 `vtable` 字段恰好是
`off_10067550[0x00] … off_10067550[0x8C]` 的**连续 26 个槽位**，
而 `off_10067550` 的构造函数（`sub_1000F3A0`）干了三件事把身份钉死：

```asm
; asm 行 26726-26772
mov  dword ptr [esi], offset off_10067550      ; ← 安装本批虚表
push 110h / call sub_100013F0                  ; 分配 0x110 字节
push offset aSceneRoot  ; ★ "SCENE_ROOT"       ; ← 场景根节点名
call sub_1001C210
mov  [esi+0D0h], eax                           ; ← 根节点指针
mov  [esi+1E4h], edx                           ; 节点附加数据数组起点
mov  [esi+1E8h], edx
```

`"SCENE_ROOT"` 是字符串表里的**实打实场景根节点名**（`.rdata` 实测），
加上 `CMScene::GetProjection` / `CMScene::GetObjMgr` / `CMScene::GetNearClip`
等装饰名导出，**`off_10067550` = `CMScene` 虚表**，无可争议。

### 对象布局（由构造函数 + 本批 26 个成员共同实测）

| 偏移 | 类型 | 含义 | 证据函数 |
|---|---|---|---|
| `+0x00` | vtable | `off_10067550` | ctor |
| `+0x0C` | `XMath::Matrix`(64 B) | 场景矩阵 | `0x100115A0` `rep movsd ecx=10h` |
| `+0x74..0x78` | float | 当前时间 / 总时长 | `0x10011850` |
| `+0x7C` | float | 已播放时间（累加） | `0x10011850` |
| `+0x80` | float | 目标时长 | `0x10011760` case 2 |
| `+0x84` | int | 播放模式（0/2/3/4…） | `0x10011760` |
| `+0x88..0x9C` | float×6 | 速度/缩放参数 | `0x10010A50` |
| `+0xA0` | int(bitfield) | ★ 状态标志位 | `0x10010A50` `0x10011760` |
| `+0xA2` | byte(bitfield) | 次要状态位 | `0x10010B50` |
| `+0xC0..0xCC` | float×4 | 场景参数快照 | `0x10010A50` |
| `+0xD0` | `void*` | **根节点对象**（`"SCENE_ROOT"`） | ctor, `0x100116F0` |
| `+0xD4` | byte | 标志 | ctor |
| `+0xD8/+0xDC/+0xE0` | 三指针 | **节点指针数组**（`vector<T*>`，步长 4） | `0x10011920` 等 |
| `+0xE4` | byte | 标志 | ctor |
| `+0xE8/+0xEC/+0xF0` | 三指针 | **第二组节点数组**（步长 4） | `0x100114E0` 等 |
| `+0xF4` | byte | 标志 | ctor |
| `+0xF8/+0xFC/+0x100` | 三指针 | **节点结构数组**（★ 步长 **16 = 0x10**） | `0x10010B50` `sar 4` |
| `+0x104` | byte | 标志 | ctor |
| `+0x108/+0x10C/+0x110` | 三指针 | 第四组数组 | ctor |
| `+0x114+` | struct[26 dword] | **节点详情数组**（★ 每项 `0x68` B） | `0x10011700` |
| `+0x1E4` | `dword[]` | 节点附加数据数组 | `0x10011700` `0x10011740` |
| `+0x1E8` | `dword` | 上述数组长度/容量 | ctor |

> ★ `0x10011700` 里 `lea ecx,[eax+eax*2] / lea ecx,[eax+ecx*4] / lea edi,[edx+ecx*8+114h]`
> = `这个索引 * 0x68 + 0x114`，所以**每个节点详情占 `0x68`(104) 字节**，
> 且 `rep movsd ecx=1Ah`(26 个 dword = 104 B) 与之完全吻合。

---

## 函数明细

### `0x1000FFF0` — `CMScene::Load(char const*)` ★**本批最重要**
- **大小**: 1559 B（最大，SEH）
- **摘要**: ★ **场景/模型文件加载器**。用 `CIdxRead`（`IksBase` 的索引读取类）打开文件、
  读 `x` 前缀走特效分支，否则按扩展名分派；读投影矩阵、光照、每帧动画、CMem 资源。
- **证据**: `[ASM-VERIFIED]`（跨 DLL 调用全部实测）
  ```asm
  ; 1) 取最后一个 '.' 之后的部分做扩展名判定
  _strchr(str, '.') 循环直到最后一个 '.'
  __strnicmp(后缀, "x", 3)
  → 相等：call sub_1000F5E0（走特效/其它分支）
  → 不等：继续
  ; 2) 打开索引文件
  ds:??0CIdxRead@@QAE@XZ              ; IksBase!CIdxRead ctor
  ds:?Open@CIdxRead@@QAEHPBD@Z        ; IIdxRead::Open(path)
  失败 → E_FAIL (80004005h) + dtor
  ; 3) 路径规范化（把 '/', '+' 归一成 '\'，用 CharPrevExA 处理 DBCS）
  ds:lstrcpyA / ds:lstrlenA / ds:CharPrevExA
  ; 4) 读各 section
  ds:?OpenSection@CIdxRead@@QBEHPBD@Z  ×3
  ?GetProjection@CMScene@@QAEABVMatrix@XMath@@XZ   ; ← 场景投影
  ds:?GetStrFromKey@CIdxRead@@QBEHPBDPADK@Z
  ds:?GetIntFromKey@CIdxRead@@QBEHPBD@Z
  ds:wsprintfA
  ; 5) 加载二进制资源
  ds:??0CMem@@QAE@XZ / ds:?LoadToCMem@@YAKPBDPAVCMem@@@Z / ds:??1CMem@@UAE@XZ
  ds:_atof            ; 浮点参数
  ```
  **这是 `CMScene` 与 `IksBase` 的核心桥接点**：`CIdxRead` + `CMem` + `LoadToCMem`
  三个 `IksBase` 导出类在这里被使用。
- **调用者**: 无静态调用者（虚表槽 `[0x08]`）
- **置信度**: high

### `0x10010A50` — `CMScene::UpdateParams(void)`（虚表 `[0x0C]`）
- **大小**: 248 B
- **摘要**: 重算场景参数：`vol = [+0x9C]*[+0x98]*[+0x94]`，快照 4 个 float 到 `+0xC0..0xCC`，
  按 `vol` 与 0.0 的比较结果置 `+0xA0` 的 bit `0x10000` 或清 bit `0x40000000`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  fld [esi+9Ch] / fmul [esi+98h] / fmul [esi+94h]
  mov eax,[esi+0A0h] / and eax,0BFFFFFFFh        ; 清 bit30
  fst [esi+0CCh] / fcomp ds:flt_100672B8(0.0)
  fnstsw ax / test ah,41h / jp → 保留
  or ecx, 10000h                                  ; 置 bit16
  ```
- **置信度**: high

### `0x10010B50` — `CMScene::UpdateNodes(int, void*, void*)`（虚表 `[0x10]`）
- **大小**: 654 B
- **摘要**: ★ 遍历**节点结构数组** `+0xF8..+0x100`，每项 **16 字节**（`sar 4`），
  按索引范围处理节点、调 `sub_10003330`（`CMObjMgr::GetModelFromHandle`）与
  `sub_10002310`（facet 分派）更新每个节点。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  test byte ptr [esi+0A2h],1 / jnz 提前返回
  mov ecx,[esi+0F8h] / mov eax,[esi+0FCh] / sub eax,ecx / sar eax,4   ; ★ 步长 16
  __ftol ×4                                   ; 4 次 float→int，把参数量化
  call sub_10003330                            ; CMObjMgr::GetModelFromHandle
  ```
- **置信度**: high

### `0x10010DE0` — `CMScene::Render(void)`（虚表 `[0x04]`）
- **大小**: 373 B
- **摘要**: 渲染主入口：调 `sub_1001C630`（渲染设备准备）后遍历 `+0xF8..+0x100` 的
  节点数组，对每个节点取 `[node+4]` 句柄做绘制。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[esi+0D0h] / call sub_1001C630`（根节点）；
  `mov ebx,[esi+0F8h] / mov eax,[esi+0FCh] / cmp`；`mov edi,[ebx+4]`；
  末尾 `sub_100014D0`（释放临时）。
- **置信度**: high

### `0x10010FD0` — `CMScene::RenderSceneGraph(void)`（虚表 `[0x8C]`，1296 B）
- **大小**: 1296 B
- **摘要**: 第二渲染路径，栈帧 0x174；调 `sub_100033F0`（相机/视口准备）后
  连调 **8 次 `sub_10035D36`**（XMath 矩阵变换），再走虚调用绘制。
- **证据**: `[ASM-VERIFIED]` `sub esp,0x174`；`call sub_100033F0`；
  `call sub_10035D36` 连续 8 次；末尾 `call dword ptr [...]`。
- **置信度**: medium（8 次矩阵调用的具体语义未逐个拆）

### `0x100114E0` — `CMScene::FindNodeByName(char const*)`（虚表 `[0x1C]`）
- **大小**: 105 B
- **摘要**: 在 `+0xE8..+0xEC` 数组里逐节点比较名字（**逐字节手写 `strcmp`**），
  命中就跳虚表 `+0x1C` 返回。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov ecx,[eax+0E8h] / mov ebp,[eax+0ECh] / cmp ecx,ebp / jz notfound
  loop: mov ecx,[ecx] / add ecx,0D0h        ; ★ 节点名在 node+0xD0
        mov bl,[esi] / mov dl,bl / cmp bl,[ecx] / jnz ... / test dl,dl / jnz ...
  ```
  ★ **节点名字段在 `node+0xD0`**，且比较是内联的（未调 CRT `strcmp`）。
- **置信度**: high

### `0x10011550` — `CMScene::GetNodeChild(int)`（虚表 `[0x20]`）
- **大小**: 70 B
- **摘要**: 按索引取 `+0xE8` 数组里的节点，有效则带 `node+0xD0-0xD0` 偏移跳 `vtable+0x1C`。
- **证据**: `[ASM-VERIFIED]` `sar eax,2`（步长 4）；`mov eax,[eax+0C4h] / add eax,0D0h`；
  `jmp dword ptr [edx+1Ch]`。
- **置信度**: high

### `0x100115A0` — `CMScene::GetMatrix(int, XMath::Matrix&)`（虚表 `[0x24]`）
- **大小**: 110 B
- **摘要**: 索引有效时把 `this+0x0C` 的 64 字节矩阵 `rep movsd` 到调用者缓冲；否则返回 -1。
- **证据**: `[ASM-VERIFIED]` `lea esi,[ecx+0Ch] / mov ecx,10h / rep movsd`（16 dword = 64 B）；
  失败 `mov eax,dword_10071108`（= -1）。
- **置信度**: high

### `0x10011610` — `CMScene::GetNodeScale(int, float&)`（虚表 `[0x28]`）
- **大小**: 130 B
- **摘要**: 索引有效则把节点缩放写入 `arg_4`，否则写 `1.0f`。
- **证据**: `[ASM-VERIFIED]` 失败分支 `mov ecx,3F800000h`（= **1.0f**）；
  有效分支取 `[-0xE8 + idx*4]` 节点的字段。
- **置信度**: high

### `0x100116A0` — `CMScene::GetNodeUserData(int)`（虚表 `[0x2C]`）
- **大小**: 79 B
- **摘要**: 按索引取节点附加数据，无效返回 -1。
- **证据**: `[ASM-VERIFIED]` `mov eax,dword_10071108` 两处失败返回。
- **置信度**: high

### `0x100116F0` — `CMScene::GetRoot(void)`（虚表 `[0x30]`）
- **大小**: 11 B
- **摘要**: `sub_1001C670(this+0xD0)` —— **取场景根节点**（`"SCENE_ROOT"`）。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[ecx+0D0h] / jmp sub_1001C670`（尾调用）。
- **置信度**: high

### `0x10011700` — `CMScene::SetNodeDetail(int, void const*, ulong)`（虚表 `[0x34]`）
- **大小**: 50 B
- **摘要**: ★ 把 26 个 dword（104 B）拷进 `+0x114 + idx*0x68`，并把第 3 参数存进 `+0x1E4+idx*4`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  lea ecx,[eax+eax*2] / lea ecx,[eax+ecx*4] / lea edi,[edx+ecx*8+114h]  ; idx*0x68+0x114
  mov ecx,1Ah / rep movsd                                                ; 26 dword = 0x68
  mov [edx+eax*4+1E4h], ecx
  ```
  ★ **节点详情 = `0x68` 字节**（与 `+0x114` 起始、`+0x1E4` 附加数组联动）。
- **置信度**: high

### `0x10011740` — `CMScene::SetNodeUserData(int, ulong)`（虚表 `[0x38]`）
- **大小**: 20 B
- **摘要**: `[+0x1E4+idx*4] = value`。
- **证据**: `[ASM-VERIFIED]` `mov [ecx+edx*4+1E4h], eax`。
- **置信度**: high

### `0x10011760` — `CMScene::SetPlayMode(int, float)`（虚表 `[0x3C]`）
- **大小**: 202 B
- **摘要**: **6 路 switch**（`jpt_10011764`），每路设置 `+0x84` 播放模式与 `+0xA0` 状态位。
- **证据**: `[ASM-VERIFIED]` `jmp ds:jpt_10011764[eax*4] ; switch 6 cases`；
  case 2：`or eax,100000h / mov dword ptr [ecx+84h],2 / mov [ecx+80h],edx / mov dword ptr [ecx+7Ch],0`；
  case 3：`mov dword ptr [ecx+84h],3`。
  ★ **`+0x84` = 播放模式，`+0x80` = 目标时长，`+0x7C` = 当前时间，`+0xA0` = 状态位。**
- **置信度**: high

### `0x10011850` — `CMScene::UpdateTimeline(float dt)`（虚表 `[0x44]`）
- **大小**: 205 B
- **摘要**: ★ 时间轴推进：`+0x7C += dt`，与 `+0x80` 比较，按 `+0x84` 模式
  （2=单向、3=循环、4=往复）决定是否回绕/翻转。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov esi,[ecx+84h] / cmp esi,0 / jz 直接返回
  fld [dt] / fadd [ecx+7Ch] / fcom [ecx+80h] / fst [ecx+7Ch]
  fnstsw ax / and eax,100h / jnz → edx=0      ; ★ C0 标志 = 小于
  mov edx,1
  mov eax,esi / sub eax,2 / jz case2 / dec eax ...   ; 分模式处理
  ```
  ★ 浮点指纹 `fnstsw ax / and eax,100h`（**C0 = 小于**）—— 与任务书里
  `test ah,44h`(等) / `test ah,5`(大于) 是同一族的另一种写法。
- **置信度**: high

### `0x10011920` — `CMScene::SetNodeParam(int, ulong)`（虚表 `[0x60]`）
- **大小**: 58 B
- **摘要**: 索引有效则 `node->[+0x58] = value`，否则 `E_FAIL`。
- **证据**: `[ASM-VERIFIED]` `sar eax,2`；`mov [ecx+58h],edx`；失败 `mov eax,80004005h`。
- **置信度**: high

### `0x10011960` — `CMScene::NodeStop(int, ...)`（虚表 `[0x58]`）
- **大小**: 61 B
- **摘要**: 索引有效则 `sub_1001BF40(node, arg)`；否则 E_FAIL。
- **证据**: `[ASM-VERIFIED]` `call sub_1001BF40`；`mov eax,80004005h`。
- **置信度**: high

### `0x100119A0` — `CMScene::NodePlay(int, float)`（虚表 `[0x5C]`）
- **大小**: 61 B
- **摘要**: 同构，调 `sub_1001BF70`（带 float）。
- **证据**: `[ASM-VERIFIED]` `push eax ; float / call sub_1001BF70`。
- **置信度**: high

### `0x100119E0` — `CMScene::PlayAllNodes(float)`（虚表 `[0x70]`）
- **大小**: 44 B
- **摘要**: 遍历 `+0xD8..+0xDC` 全部节点，逐个调 `sub_1001BF70(node, speed)`。
- **证据**: `[ASM-VERIFIED]` 循环 `add esi,4 / cmp esi,edi / jnz`；
  `mov ecx,[esi] / push ebx / call sub_1001BF70`。
- **置信度**: high

### `0x10011A10` — `CMScene::UpdateRoot(void)`（虚表 `[0x74]`）
- **大小**: 16 B
- **摘要**: `sub_1001C6A0(this+0xD0, &this->matrix)` —— 用矩阵更新根节点。
- **证据**: `[ASM-VERIFIED]` `lea eax,[ecx+0Ch] / mov ecx,[ecx+0D0h] / push eax / call sub_1001C6A0`。
- **置信度**: high

### `0x10011A20` — `CMScene::FindNodeInArrayByName(char const*)`（虚表 `[0x6C]`）
- **大小**: 99 B
- **摘要**: 在 `+0xD8..0xDC` 数组里按名字逐字节比较找节点。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[eax+0D8h] / mov ebp,[eax+0DCh]`；
  内联 `mov bl,[ecx] / cmp bl,[esi] / test dl,dl`。
- **置信度**: high

### `0x10011A90` — `CMScene::NodeSeek(int, void*)`（虚表 `[0x64]`）
- **大小**: 61 B
- **摘要**: 同 `0x10011960` 结构，调 `sub_1001BFB0`；`retn 0Ch`。
- **证据**: `[ASM-VERIFIED]` `call sub_1001BFB0`；`mov eax,80004005h`。
- **置信度**: high

### `0x10011AD0` — `CMScene::CreateNode(void)`（虚表 `[0x68]`，SEH）
- **大小**: 222 B
- **摘要**: 分配 `0x5C` 字节节点壳，依次 `sub_1001B990`(初始化)、`sub_1001BA40`、
  `sub_1001BEF0`(构造)、压入 `+0xD8` 数组（`sub_10009890` = vector::push_back），
  失败则 `free` 回滚。
- **证据**: `[ASM-VERIFIED]` `push 5Ch / call sub_100013F0`；四个 `sub_1001Bxxx` 调用；
  `call sub_10009890`（vector push_back，上一批已确认的 STL 函数）；
  `call sub_100014D0` 回滚释放。
  ★ **节点对象 = `0x5C` 字节**（与 `CEffect` 的 `0x5C` 相同尺寸，可能是同一基类）。
- **置信度**: high

### `0x10011BB0` — `CMScene::SetTimeScale(float, ...)`（虚表 `[0x78]`）
- **大小**: 191 B
- **摘要**: 若 `+0xF8` 数组为空或长度 < 1 直接返回 0；否则把 `arg_0` 与 0.0 比较后
  按结果缩放全部节点时间。
- **证据**: `[ASM-VERIFIED]` `sar eax,4`（步长 16）；`fld [arg_0] / fcomp ds:flt_100672B8`；
  `xor eax,eax / add esp,8 / retn 8` 提前返回。
- **置信度**: high

### `0x10011C70` — `CMScene::GetNodeTransform(int, ...)`（虚表 `[0x88]`，6 参数）
- **大小**: 163 B
- **摘要**: 6 参数（`retn 18h`）；索引有效则取 `+0xF8` 数组第 idx 项（`sar 4`）分发。
- **证据**: `[ASM-VERIFIED]` `sar edx,4`；`retn 18h`。
- **置信度**: medium

### `0x10011D20` — `CMScene::GetNodeCount(void)`（虚表 `[0x7C]`）
- **大小**: 27 B
- **摘要**: `(end - begin)/16 - 1`，空则返回 -1。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov edx,[ecx+0F8h] / test edx,edx / jnz ok
  xor eax,eax / dec eax / retn          ; 返回 -1
  ok: mov eax,[ecx+0FCh] / sub eax,edx / sar eax,4 / dec eax
  ```
- **置信度**: high

---

## 批次小结

- 已确认 **26 / 存疑 0**。26 个全在 `CMScene` 虚表上，语义清晰；
  其中 2 个（`0x10010FD0`、`0x10011C70`）的大函数内部细节未逐一拆，但接口语义确定。
- **本批是纯业务吗**：**是，纯业务**。无 D3DX PSGP 判据、无 libpng/zlib 串、
  无 libjpeg 错误表（`0x10049358` 一带远在别处）、无 STL 哨兵主导
  （只调用了上一批已确认的 STL 辅助 `sub_10009890`/`sub_1001AC90`，本身不是 STL 函数）。
- **域标签是否正确**：**基本正确但偏窄**。队列给 `battle_3d`，
  这批确实是 3D 场景层核心（`CMScene` 虚表），但**不含战斗逻辑**，
  且大部分是**通用场景容器 + 时间轴**，battle 与 adventure/AVG 模式共用。
  建议标 `scene`（或 `scene_obj`）而非 `battle_3d`。

### 关键线索

1. **★ `CMScene` 虚表完整槽位表**（本批 26 槽 + 已产出的 2 槽，可直接用于 Rust 侧
   的 trait 定义）：
   | 槽 | 函数 | 语义 |
   |---|---|---|
   | `+0x00` | `sub_1000F4A0`/`loc_1000F4A0` | 析构/辅助 |
   | `+0x04` | `0x10010DE0` | Render |
   | `+0x08` | `0x1000FFF0` | **Load** |
   | `+0x0C` | `0x10010A50` | UpdateParams |
   | `+0x10` | `0x10010B50` | UpdateNodes |
   | `+0x14/+0x18` | `sub_10007470`/`sub_10007490` | — |
   | `+0x1C` | `0x100114E0` | FindNodeByName |
   | `+0x20` | `0x10011550` | GetNodeChild |
   | `+0x24` | `0x100115A0` | GetMatrix |
   | `+0x28` | `0x10011610` | GetNodeScale（默认 1.0f） |
   | `+0x2C` | `0x100116A0` | GetNodeUserData |
   | `+0x30` | `0x100116F0` | **GetRoot**（`+0xD0`） |
   | `+0x34` | `0x10011700` | SetNodeDetail（`0x68` B） |
   | `+0x38` | `0x10011740` | SetNodeUserData |
   | `+0x3C` | `0x10011760` | SetPlayMode（6 路 switch） |
   | `+0x40` | `sub_10007240` | — |
   | `+0x44` | `0x10011850` | **UpdateTimeline** |
   | `+0x48..+0x54` | `sub_10007250/07280/072B0/072C0` | — |
   | `+0x58` | `0x10011960` | NodeStop |
   | `+0x5C` | `0x100119A0` | NodePlay |
   | `+0x60` | `0x10011920` | SetNodeParam |
   | `+0x64` | `0x10011A90` | NodeSeek |
   | `+0x68` | `0x10011AD0` | **CreateNode**（`0x5C` B） |
   | `+0x6C` | `0x10011A20` | FindNodeInArrayByName |
   | `+0x70` | `0x100119E0` | PlayAllNodes |
   | `+0x74` | `0x10011A10` | UpdateRoot |
   | `+0x78` | `0x10011BB0` | SetTimeScale |
   | `+0x7C` | `0x10011D20` | GetNodeCount |
   | `+0x80/+0x84` | `sub_10007540`/`sub_100075A0` | — |
   | `+0x88` | `0x10011C70` | GetNodeTransform |
   | `+0x8C` | `0x10010FD0` | RenderSceneGraph |
2. **★ `CMScene` 与 `IksBase` 的桥接**：`0x1000FFF0` 里 `CIdxRead`（`??0CIdxRead@`、
   `?Open@CIdxRead@`、`?OpenSection@CIdxRead@`、`?GetStrFromKey@CIdxRead@`、
   `?GetIntFromKey@CIdxRead@`、`??1CIdxRead@`）与 `CMem`（`??0CMem@`、`??1CMem@`、
   `?LoadToCMem@@`）共 **9 个 `IksBase` 导出符号**。
   **这是 `CROSS_DLL_BRIDGE.md` 该记录的 Iks3DGrp→IksBase 边。**
3. **场景文件格式的确定线索**：`Load` 里
   - `__strnicmp(后缀, "x", 3)` → 分成两条完全不同路径
   - `wsprintfA` 拼形如 `"%s%s"` 的 section/key 名
   - `_atof` 解析浮点参数
   - `CharPrevExA` + `'\'`/`'+'` 归一 → **路径分隔符归一化（PC 移植层）**
4. **★ 节点尺寸两套**：`+0xF8` 数组项 **16 B**（`sar 4`）、
   `+0x114` 详情数组项 **0x68 B**、`CreateNode` 分配 **0x5C B**。
   **三者不是同一个结构**，移植时不要合并。
5. **`0x10011850` 的浮点指纹**：`fnstsw ax / and eax,100h`（C0=小于）。
   本模块另有 `test ah,41h`（`0x10010A50`）与 `test ah,44h`/`and eax,4100h`
   （上一批 libjpeg 区，无关）。**`CMScene` 用的是 `and eax,100h` 一种**。
6. **`0x10011760` 的 6 路 switch 是「播放模式」枚举**（至少已知 2/3/4），
   对应 `+0x84`；`+0x80` 是目标时长（float），`+0x7C` 是累计时间。
   Rust 侧应为 `enum PlayMode { ... }` 并保留 `jpt_10011764` 的 6 个 case 完整映射
   （本批只确认了 case 2/3 的写入值，其余 4 路未逐条读，**标为待补**）。

### 需要主程跟进

1. **`off_10067550` 有 37 个槽（`0x00..0x8C` + `align 8`），本批覆盖 26 个**；
   剩余 11 个（`+0x14/+0x18/+0x40/+0x48/+0x50/+0x54/+0x80/+0x84` 等）在别的批次，
   建议一并归到 `CMScene` 域，不要拆散。
2. **`0x1000FFF0` 的跨 DLL 调用（9 个 `IksBase` 符号）应写进 `CROSS_DLL_BRIDGE.md`**。
3. `sub_1001C210`（节点创建，参数 `"SCENE_ROOT"`）、`sub_1001C670`/`sub_1001C6A0`
   （根节点取用/更新）、`sub_1001BF40`/`sub_1001BF70`/`sub_1001BFB0`
   （节点播放控制三件套）是本批 26 个函数的高频下游，
   **它们应属 `CMNode`/`CMSceneNode` 类，建议下一批优先处理**。
