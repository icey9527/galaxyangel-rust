# GA_chs_window · 0cf5338c75b0 · 战斗初始化（CGMan/CMObjMgr/CMScene 装配 + 地图分块表）

- 批次 ID: B072（会漂移，仅备查）
- content_key: **0cf5338c75b0**
- 模块: GA_chs_window（队列别名 `GA_chs`）
- 功能域: config —— **战斗场景初始化 + 地图分块（mpXX_X_X.tbl）加载**
- 处理函数数: 2
- 已确认: 2 / 存疑: 0
- 完成时间: 2026-12-08T13:42:00+09:00
- 执行者: wa2

## 概述

只有 2 个函数，但共 **3411 字节**，是整个战斗模式的核心装配逻辑。
`0x416760`（2442 B）是 **vtable `off_004D415C[0x04]` 槽 = 战斗模式 Init**，
`0x410660`（969 B）是**战斗用表（tbi_XX.tbl + ADV_SYS/SPEAKER 段）的加载器**。

## `0x416760`（2442 B）— 战斗初始化主流程

### 早期返回条件
```c
if ( *(this+14744) || *(this+48) ) return -167772415;   // 0xF6000001 已在运行
*(this+14724) = CreateEventA(0, 1, 0, 0);               // ★ 手动重置事件
*(this+12) = a2;                                         // 保存参数
*(a2 + 8)  = 4;
```
`[ASM-VERIFIED]`

### 装配顺序（严格，失败即回滚）
```c
1) CGMan:  p = alloc(0x20);  CGMan::CGMan(p);  *p = &off_4D36C4;   // ★ 20 字节对象
           CGMan::Init(p, hWnd, d3dDevice8, 0x1000)                 // 0x1000 = 标志
           失败 -> release + return -167772414  (0xF6000002)

2) 查询显示模式 (vt[64] = GetDisplayMode)
   取 v77/v78 -> flt_4EBFCC = v77; flt_4EBF98 = v78;
   v12 = v77 * 0.0015625;   flt_4EBFCC = 640.0;  flt_4EC04C = v12;
   v13 = v78 * 0.0020833334; flt_4EBF98 = 480.0; flt_4EBF9C = v13;
   // ★ 0.0015625 = 1/640，0.0020833334 = 1/480
   // ★ 640x480 是逻辑基准分辨率，实际分辨率换算成缩放系数

3) CMObjMgr: p = alloc(0x14);  CMObjMgr::CMObjMgr(p);
             CMObjMgr::Init(p, d3dDevice8)         // 失败 -> 0xF6000002

4) CMScene:  p = alloc(0x38);  CMScene::CMScene(p, objmgr);   // ★ 56 字节

5) 第二个 CMScene: alloc(0x38), CMScene::CMScene(...)

6) CMObjMgr::SetForce16BitColor(objmgr,
       *(*(*(this+4)+776) + 12) == 16);         // ★ 配置项 ==16 则强制 16 位色
```
`[ASM-VERIFIED]`

**★ 关键常量**：
| 值 | 含义 |
|---|---|
| `0.0015625` = **1/640** | 横向缩放基准 |
| `0.0020833334` = **1/480** | 纵向缩放基准 |
| `640.0` / `480.0` | **逻辑基准分辨率** |
| `0x20` / `0x14` / `0x38` | `CGMan` / `CMObjMgr` / `CMScene` 对象大小 |

**移植要点**：引擎以 **640×480 为逻辑坐标系**，实际分辨率通过 `实际/640`、`实际/480` 得到缩放系数存入 `flt_4EC04C`/`flt_4EBF9C`。

### 配置快照
```c
*(this+14868) = *(*(v25+776) + 12);       // 色彩位数（16/32）
*(this+14872) = *(*(v25+776) + 16);
qmemcpy((void*)(this+14812), *(void**)(v25+776), 0x38u);   // ★ 56 字节配置块快照
```
`[ASM-VERIFIED]` — **配置块 56 字节**，与原样拷贝，之后 9 个字段依次搬到 `this+14324..14356`。

### ★ 地图分块加载（本批最有移植价值的部分）
```c
v31 = *(*(v30+776) + 732);                              // 分块数组首
if ( v31 && (*(*(v30+776)+736) - v31) / 48 > 4 ) {      // ★ 元素 48 字节，>4 个才处理
    // 清 8 个槽（每次 -8/+1 双写 = 16 DWORD）
    for ( i = 0; i < count; ++i ) {
        qmemcpy(v75, base + 48*i, 0x30u);               // ★ 每项 48 字节
        // 字段钳位：
        v75[7]  -> clamp(-2, 2)                         // ★ 偏移 +28，范围 [-2,2]
        v75[1]  -> clamp( 0, 20)                        // ★ 偏移 +4，范围 [0,20]
    }
    if ( (v37+48) >= 0xF0 ) {                           // ★ 0xF0 = 240 = 5*48
        v42 = *(*(this+12) + 12);                       // 地图 ID
        v62 = v42 & 0xF;  v65 = (v42>>4)&0xF;
        v43 = (v42>>12)&0xF;  v44 = (v42>>8)&0xF;
        CIdxRead::OpenSection(idx, &off_4E25AC);
        lstrcpyA(String1, base_path);
        v45 = (*(this+14868) == 32) ? aPath32 : aPath16;   // ★ "PATH32" / "PATH16"
        CIdxRead::GetStrFromKey(idx, v45, String2, 0x105);
        lstrcatA(String1, String2);
        sprintf(String2, "mp%1d%1d_%1d_%1d.tbl", v43, v44, v65, v62);  // ★ 地图文件名
        lstrcatA(String1, String2);
    }
}
```
`[ASM-VERIFIED]`

**★ 地图 ID 的 4 个半字节直接拼成文件名**：
```
地图ID (DWORD) 拆成 4 个 4-bit：
  bits[3:0]   -> v62  -> 文件名第 4 个数字
  bits[7:4]   -> v65  -> 文件名第 3 个数字
  bits[11:8]  -> v44  -> 文件名第 2 个数字
  bits[15:12] -> v43  -> 文件名第 1 个数字
文件名 = mp<v43><v44>_<v65>_<v62>.tbl
```
即 `mpXY_A_B.tbl`，X/Y 各是一位 16 进制/十进制数字，A/B 也是。
**这是地图坐标 → 资源文件的映射规则，移植必须 1:1 复刻。**

**路径选择**：`*(this+14868) == 32` → 用 `PATH32`，否则 `PATH16`
→ **32 位色和 16 位色使用不同的地图分块表目录**（对应 B007 的"两套能力档位"）。

### 分块数据钳位
| 字段 | 偏移 | 钳位范围 |
|---|---|---|
| `v75[1]` | `+0x04` | **[0, 20]** |
| `v75[7]` | `+0x1C` | **[-2, 2]** |

`[ASM-VERIFIED]` — 这两个范围是硬编码常量，超界即钳到边界。

## `0x410660`（969 B）— 战斗表加载器

```c
CIdxRead idx1, idx2, idx3;  CMem m1, m2;
// 读当前时钟/配置
if ( !IsBadWritePtr(&v7, 3u) ) {               // ★ 与时钟批次同一个 3 字节结构
    v3 = *(v2+776) + 632;
    v7 = *(WORD*)v3;  v8 = *(BYTE*)(v3+2);
}
if ( !IsBadWritePtr(v19, 0x1CCu) )  sub_412600(*(v4+776) + 172);   // ★ 0x1CC = 460 字节块
if ( !IsBadWritePtr(v17, 0x1Cu) )   qmemcpy(v17, *(v5+776) + 144, 0x1Cu);  // ★ 28 字节

CIdxRead::CIdxRead(idx3, *(*(this+4) + 832));   // 索引文件句柄
CIdxRead::OpenSection(idx3, aBase);
CIdxRead::GetStrFromKey(idx3, &off_4E2424, v22, 0x105);
wsprintfA(v24, "%s%stbi_%02d.tbl", 目录, v22, v17[0]);    // ★ tbi_<NN>.tbl
CIdxRead::Open(idx1, v24);

CIdxRead::GetStrFromKey(idx3, aAdvSys, v22, 0x105);       // ★ "ADV_SYS"
wsprintfA(v24, "%s%s", 目录, v22);
CIdxRead::Open(idx2, v24);
CIdxRead::OpenSection(idx2, aSpeaker);                    // ★ "SPEAKER"

// 4 张表，偏移递增
v6 = v8 + 60 * HIBYTE(v7);                                // ★ 总分钟（同 B060）
sub_40FF90(this, idx1, idx2, this+280,   1, 3, v6, v19);
sub_40FF90(this, idx1, idx2, this+856,   2, 4, v6, v19);
sub_40FF90(this, idx1, idx2, this+1624,  3, 6, v6, v19);
sub_40FF90(this, idx1, idx2, this+2776,  4, 8, v6, v19);

CIdxRead::Close(idx1..3); 析构 (逆序)
```
`[ASM-VERIFIED]`

**★ 关键**：
- 表文件名 **`tbi_<NN>.tbl`**，`NN` = `v17[0]`（来自 28 字节配置块首字段，`%02d` 两位补零）
- 配置来自 `*(ctx+776)+144`（**28 字节**）与 `*(ctx+776)+172`（**460 字节**）
- 四张表按 `sub_40FF90(this, ..., 目标偏移, 1/2/3/4, 3/4/6/8, 总分钟, ...)` 加载
  - 目标偏移：`+280`、`+856`、`+1624`、`+2776`（间隔递增：576、768、1152）
  - 第 5 参数 `1/2/3/4` = 表编号
  - 第 6 参数 `3/4/6/8` = **每表条目数**（3+4+6+8 = 21 条）
- **与本轮 B060 的时间批次共用时钟**：`v8 + 60*HIBYTE(v7)` 与 `0x4207B0`/`0x4208D0` 完全一致
  → **证实低字节=天、高字节=小时、第3字节=分钟**

## 批次小结

- 已确认 **2 / 2**，存疑 **0**
- **本批是纯业务吗**：**是**。EXE 战斗初始化，无库特征。
- 关键线索：
  1. **逻辑基准分辨率 640×480**，缩放系数 = `实际/640`、`实际/480`，存 `flt_4EC04C`/`flt_4EBF9C`。
  2. **对象大小**：`CGMan`=0x20、`CMObjMgr`=0x14、`CMScene`=0x38，且都带 **vtable 直写**（`*p = &off_4D36C4`）。
  3. **地图文件命名规则**：`mp<A><B>_<C>_<D>.tbl`，由地图 ID 的 4 个半字节拼成，**`A=(id>>12)&0xF`、`B=(id>>8)&0xF`、`C=(id>>4)&0xF`、`D=id&0xF`**。
  4. **32/16 位色走不同路径**：`PATH32` vs `PATH16`；`SetForce16BitColor(配置项==16)`。
  5. **战斗表 `tbi_<NN>.tbl`**，4 张表条目数 3/4/6/8，配置块 28 字节 + 460 字节。
  6. **地图分块 48 字节/项**，两个字段有硬钳位：`+0x04 ∈ [0,20]`、`+0x1C ∈ [-2,2]`；>4 项才启用。
- 需要主程跟进：
  - **`mp%1d%1d_%1d_%1d.tbl` 的 4 位数字顺序容易搞错**（源码里是 `v43, v44, v65, v62`，即 `>>12, >>8, >>4, &0xF`），移植时务必按此顺序。
  - `0x410660` 里的 `aBase`/`aAdvSys`/`aSpeaker` 三个段名字符串已从伪 C 确认；但 `off_4E2424` 与 `off_4E25AC` 两个索引键的**实际字符串内容**伪 C 未给出，**未深挖**（需读 EXE 数据段）。
  - `sub_40FF90` 是表解析核心（4 次调用），本批未展开 —— **建议单独开批**。
  - `flt_4EBFCC`/`flt_4EBF98` 初值是显示模式尺寸，随后被覆盖成 640/480，**原值被存到 `flt_4EC04C`/`flt_4EBF9C`**。这个"换出"语义要保留。

---

## EA 索引（供 pick_batch.py 去重）

> `pick_batch.py` 去重只认 `### `0x...`` 标题；此处只列本批自己的 EA。

### `0x00410660`

### `0x00416760`
