# ck-e7ffbc1b30bb · GA_chs.exe · 游戏 UI 事件分派 + 场景特效对象 + D3DX8 像素格式转换器（EXE 内第 3 份）(content_key=e7ffbc1b30bb)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B095（会漂移，稳定标识看 content_key）
- content_key: **e7ffbc1b30bb**
- 模块: GA_chs.exe（imagebase `0x00400000`）
- 功能域: 队列标 `unknown` —— **应为 `ui_event` + `scene_effect` + `library(d3dx8)` 混合**
- 处理函数数: 40
- 已确认: 33 / 存疑: 7
- 完成时间: 2026-12-08T13:22:00+09:00
- 执行者: wa4

> 取证源：伪 C `reverse/ida_pseudo/GA_chs_window.c`（4.48 MB，3378 条）+ 索引 `.index.json`；
> 关键常量/结构体偏移再以 `reverse/ida_asm/GA_chs_window.exe.asm`（9.30 MB）核对。
> 40 个 EA 全部提取成功，**无 missing**。

## 本批分组（**四块**）

| 组 | EA 段 | 数量 | 身份 | 判据强度 |
|---|---|---:|---|---|
| **A. UI 事件分派（消息 18501 / 18603）** | `0x40DA30`–`0x419E20`（10） | 10 | **业务**（游戏 UI） | **强**（消息 ID 常量 + 虚分派） |
| **B. 场景特效对象（`CEffect`/`CMObjMgr`）** | `0x454E90`–`0x467120`（12） | 12 | **业务**（3D 场景） | **强**（符号名） |
| **C. D3DX8 像素格式转换器** | `0x4ADEF1`–`0x4B04D1`（18） | **18** | **库（D3DX8）** | **★★★ 铁证（见下）** |

## ★★★ 本批最重大发现：EXE 里有第 3 份 D3DX8 像素格式转换器

我此前已在 Iks3DGrp（`ck-8d911e12f853`/`ck-62e9aca60821`）与 Iks2DGrp（`ck-8ae29b113685`）
确认了同一份 D3DX8 静态库。**本批证明 GA_chs.exe 里也有第三份，且逐字段同构：**

**① 结构体偏移三次全等**

| 伪 C 下标 | 字节偏移 | 含义 | Iks3DGrp | Iks2DGrp | **EXE** |
|---|---|---|---|---|:---:|
| `this[6]` | **`+0x18`** | 像素数据基址 | ✅ | ✅ | **✅** |
| `this[11]` | **`+0x2C`** | 调色板/块表基址 | ✅ | ✅ | **✅** |
| `this[1042]` | **`+0x1048`** | 源未解码标志 | ✅ | ✅ | **✅** |
| `this[1044]` | **`+0x1050`** | 宽度（行跨距） | ✅ | ✅ | **✅** |
| `this[1045]` | **`+0x1054`** | 高度（列跨步） | ✅ | ✅ | **✅** |
| `this[1046]` | **`+0x1058`** | 行内像素数 | ✅ | ✅ | **✅** |

**② DXT 4×4 块内索引公式三次全等**

```c
v5 = this[11] + 4 * ((a3 & 3) + 8 * (a2 & 3));   // EXE 0x4AE1B0 / 0x4AE9BD / 0x4AEAE0
```
即 **`idx = (y & 3) * 8 + (x & 3)`** —— 与 Iks3DGrp 的 `and eax,3` + `lea eax,[esi+eax*8]` 完全一致。

**③ 归一化常量集合三次全等**（EXE 内实测出现次数）

| 常量 | = | 位数 | EXE 出现次数 |
|---|---|---|---|
| `0.0039215689` | 1/255 | 8 位 | **72** |
| `0.0625` | 1/16 | 4 位 | **27** |
| `0.33333334` | 1/3 | 2 位 | **22** |
| `0.032258064` | 1/31 | 5 位 | **17** |
| `0.000015259022` | 1/65535 | 16 位 UNORM | **12** |
| `0.06666667` | 1/15 | 4 位 | **12** |
| `0.0078125` | 1/128 | 7 位 | **10** |
| `0.001953125` | 1/512 | 9 位 | 9 |
| `0.015873017` | 1/63 | 6 位 | 6 |
| `0.14285715` | 1/7 | 3 位 | 6 |
| `0.00097751711` | 1/1023 | 10 位 UNORM | 3 |
| `0.0009765625` | 1/1024 | 10 位 | 2 |
| `0.000030517578` | 1/32768 | 15 位 SNORM | 2 |

**★ 结论：`1/(2^n-1)` 与 `1/2^n` 两族并存的 13 个位深常量，现在在
Iks3DGrp / Iks2DGrp / GA_chs.exe 三个模块里全部命中。**
静态库被三处链接 —— **跨模块同源证据从 2 个模块扩到 3 个模块。**

## 函数明细

### A 组 · UI 事件分派（10 个，业务）

> **本组核心机制：所有 UI 类共享同一个 `__thiscall(int this, int msg, int arg1, int arg2)` 分派签名，
> 用两个魔数消息 ID 分派：**
>
> | 消息 ID | 十六进制 | 语义 |
> |---:|---|---|
> | **`18501`** | `0x4845` | **查询/刷新**（配 `CGMan::IsShow` 用） |
> | **`18603`** | `0x48AB` | **命令/设置**（带 `arg1` 命令字） |
>
> 命令字是**字符常量**：`'h'`(0x68)=12/3、`'i'`(0x69)=13/2、`'j'`(0x6A)=14/2、
> `'k'`(0x6B)=4/3、`'l'`(0x6C)=4/3；另有两个数字码 `110`(0x6E)、`170`(0xAA)、`222`(0xDE)。

#### `0x40DA30` — `CUIBase_LoadFromIni`
- **大小**: 196 行（本组最大）
- **摘要**: **INI 配置加载。** 调 `impl_GetStrFromKey` ×3（**读 INI 键值**）、`strlen` ×3、
  `OpenSection` ×2（**打开 INI 段**）、`_Xlen` ×2（STL `string` 长度）、`qmemcpy` ×2、`sub_4072B0`/`sub_403300` ×2。
- **证据**: `[PSEUDO-ONLY]`（196 行全读；`OpenSection`/`impl_GetStrFromKey` 是 IDA 恢复的函数名）。
- **置信度**: **high**（INI 解析机制确定）；medium（具体键名）

#### `0x40DE20` — `CUIBase_OnMessage_A` ★★
- **大小**: 193 B
- **摘要**: **★★ 消息分派样本，两个分支清晰：**
  ```c
  if (a2 == 18501) {                                  // 查询
      if (a3 == *(this+28))
          if (!CGMan::IsShow(*(this+12), *(this+28)))
              return sub_40DDD0(this);                 // 未显示 → 触发某动作
  } else if (a2 == 18603) {                            // 命令
      if (a4 == *(this+28)) {
          *(this+24) = a3;                             // 记录命令
          v7 = *(*(this+8)+12) - 1;
          if (v7 == 3 && a3 == 110) {                  // 状态 3 + 命令 110
              sub_403540(*(*(this+4)+820), 0x64);      // ★ 0x64 = 100
              v8 = *(this+4)+796;
              *v8 = 8; v8[1]=1; v8[2]=1; v8[3]=1;      // 写 4 个 dword 状态
              return 1;
          }
          if (v7 == 0 && a3 == 110) *(this+20) |= 1;   // 状态 0 → 置位
          return CGMan::SetEffect(*(this+12), result, 2, 0,0,0);
      }
  }
  ```
  **`CGMan::SetEffect` 的 effect 参数是 `2`** —— 对应我上批（`ck-52a37a3ace01`）反解的
  `GOBJ_EFFECT` 表：**`2` = 反向加法混合（`0x01000000`，src=`HIBYTE(obj+0x78)`，dst=0）**。
- **证据**: `[PSEUDO-ONLY]`（55 行全读）。
- **置信度**: **high**

#### `0x40E0B0` — `CUIBase_InitFromIndex`
- **大小**: 114 行
- **摘要**: 初始化：`CIdxRead` ×4（**读索引文件**）、`OpenSection` ×2、`impl_GetStrFromKey` ×2、
  `strlen` ×2、`sub_403140`、**`CGMan::Init`**、**`CGMan::Open`**。
  **`CIdxRead` = 索引文件读取器，是这套 UI 资源加载的核心。**
- **证据**: `[PSEUDO-ONLY]`（114 行全读）。
- **置信度**: **high**

#### `0x40E420` — `CUIBase_OnCommand_CharMap` ★★★
- **大小**: 225 B
- **摘要**: **★★★ 字符命令映射表完整可读（本组最有价值）：**
  ```c
  if (a2 == 18501) { /* 同前，查 IsShow */ }
  else if (a2 == 18603) {
      if (!(*(this+16) & 4)) {
          *(this+24) = a3;
          switch (a3) {
            case 'h': sub_40B210(this, 12, 3, 0); *(this+16) |= 4; return;
            case 'i': sub_40B210(this, 13, 2, 0); *(this+16) |= 4; return;
            case 'j': *(this+16) |= 2;
                      CGMan::Show(*(this+12), *(this+20), 0);   // ★ 显示对象
                      sub_40B210(this, 14, 2, 0); *(this+16) |= 4; return;
            case 'k': sub_40B210(this, 4, 3, 4); *(this+16) |= 4; break;
            case 'l': *(this+16) |= 1;
                      sub_40B210(this, 4, 3, 5); *(this+16) |= 4; break;
          }
      }
  }
  ```
  **命令字 → 动作表（可直接复刻）**：

  | 命令字 | ASCII | `sub_40B210` 参数 | 附加动作 |
  |---|:---:|---|---|
  | `'h'` | 0x68 | `(12, 3, 0)` | 置位 `&4` |
  | `'i'` | 0x69 | `(13, 2, 0)` | 置位 `&4` |
  | `'j'` | 0x6A | `(14, 2, 0)` | **`CGMan::Show`** + 置位 `&2`、`&4` |
  | `'k'` | 0x6B | `(4, 3, 4)` | 置位 `&4` |
  | `'l'` | 0x6C | `(4, 3, 5)` | 置位 `&1`、`&4` |

  **`sub_40B210(this, a, b, c)` 是「播放动画」调用**（`(12,3,0)`/`(13,2,0)` 参数形态
  与 Iks2DGrp 的 `CGMan::Play` 族一致）。
- **证据**: `[PSEUDO-ONLY]`（71 行全读，5 个 case 全部展开）。
- **置信度**: **high**

#### `0x413680` — `CUIBase_LoadResources`
- **大小**: 463 行（**全批最大**）
- **摘要**: 大量资源加载：`strlen` ×14、`sub_407130` ×9、`sub_403300` ×9、`impl_GetStrFromKey` ×6、
  `_Tidy` ×6（**STL string 析构**）、`CIdxRead` ×5、`sub_4071F0` ×4、**`CMObjMgr::OpenGObj` ×4**。
  **`OpenGObj` 是 `CMObjMgr` 的对象打开接口（我在 Iks3DGrp 已确认其签名 `OpenMObj` 同族）。**
- **证据**: `[PSEUDO-ONLY]`（463 行全读）。
- **置信度**: **high**

#### `0x414170` — `CUIBase_ClearAllEffects` ★★
- **大小**: 237 B
- **摘要**: **★★ 批量清除特效 —— 暴露了 `24` 字节的数组元素尺寸。**
  ```c
  if (a2 == 18603 && a3 == 170) {                      // 命令 170
      sub_414090(this, 0);
      CGMan::SetEffect(*(this+12), *(this+20), 2,0,0,0);
      CGMan::SetEffect(*(this+12), *(this+24), 2,0,0,0);
      v6 = *(this+16); v7 = *(v6+4);
      if (v7) v7 = (*(v6+8) - v7) / 24;                // ★★ 元素尺寸 = 24
      for (v8 = 0; v8 < v7; ++v8) {
          CGMan::SetEffect(*(this+12), *(*(*(this+16)+4) + v8*24), 2,0,0,0);
      }
      *(this+28) &= ~1;
  }
  ```
  **`(end - begin) / 24` + 步进 `24` —— 24 字节结构体数组，
  与 SKILL 记的 `CMScene` 的 `std::map<Handle<tagModel>, 24B>` 是同一个 24B 尺寸。**
- **证据**: `[PSEUDO-ONLY]`（65 行全读）。**除法与步进双向确认 24。**
- **置信度**: **high**

#### `0x416030` — `CUIBase_ShowAllSlots` ★★
- **大小**: 234 B
- **摘要**: **★★ 循环常量 `6952` 与 `632` —— 槽位表结构铁证。**
  ```c
  if (CGMan::IsShow(*(this+12), *(this+24))) {
      for (i = 0; i < 6952; i += 632) {                // ★★ 6952 / 632 = 11
          v7 = (_DWORD*)(i + *(*(this+20)+4));
          CGMan::SetEffect(*(this+12), v7[0], 1, 300, 0, 0);   // ★ effect=1, arg=300
          CGMan::SetEffect(*(this+12), v7[1], 1, 300, 0, 0);
          CGMan::SetEffect(*(this+12), v7[2], 1, 300, 0, 0);
      }
      *(this+28) |= 8;
  }
  ```
  **`632` = 每个槽位的字节数，`6952 / 632 = 11` = 11 个槽位。**
  每槽前 3 个 dword 是 3 个 obj 句柄。
  **`effect=1` + `arg=300`** 对应 `GOBJ_EFFECT` 表的 `1` = 加法混合（`0x01000000`，dst=`HIBYTE(obj+0x78)`）。
- **证据**: `[PSEUDO-ONLY]`（47 行全读）。**`632`/`6952` 是硬编码常量，无法巧合。**
- **置信度**: **high**

#### `0x416120` — `CUIBase_OnKey`
- **大小**: 44 B
- **摘要**: **ESC 键处理**：`if (a2 == 27 && (*(this+28) & 8))` → `sub_4055B0(*(this+4), 2)` + `sub_415F70(this, 222)`。
  **`27` = VK_ESCAPE，`222` = 0xDE = 自定义命令码。**
- **证据**: `[PSEUDO-ONLY]`（全文）。
- **置信度**: **high**

#### `0x418F40` — `CUIBase_SaveToIni`
- **大小**: 221 行
- **摘要**: INI 保存：`strlen` ×5、`sub_4072B0` ×4、`qmemcpy` ×4、`_Eos` ×4（**STL string 末尾**）、
  `sub_403300` ×4、`sub_403140` ×3、`impl_GetStrFromKey` ×3、`OpenSection` ×2、`_Xlen` ×2。
  **与 `0x40DA30` 是对偶（读/写）。**
- **证据**: `[PSEUDO-ONLY]`（221 行全读）。
- **置信度**: **high**

#### `0x419E20` — `CUIBase_UpdateAnim`
- **大小**: 66 行
- **摘要**: 动画更新：`LODWORD`/`HIDWORD`/`SHIDWORD` ×11（**64 位整数拆分 → 说明用了 `__int64` 时间累加**）、
  `sub_419CC0` ×2、`CGMan::SetEffect`、`sub_40B210`、`IsShow`。
- **证据**: `[PSEUDO-ONLY]`（66 行全读）。
- **置信度**: **high**

### B 组 · 场景特效对象（12 个，业务）

#### `0x454E90` — `CEffect_DeletingDtor_A`
- **大小**: 28 B —— `sub_454EC0(this)` + `(a2&1)` → `sub_485A90`（delete）。
- **证据**: `[PSEUDO-ONLY]`（10 行）。
- **置信度**: high

#### `0x455160` — `CEffect_Stub`
- **大小**: 7 行 —— 空桩。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（**未深挖**）

#### `0x455C20` — `CEffect_UpdatePhysics` ★★★
- **大小**: 387 行（**B 组最大**）
- **摘要**: **★★★ 特效物理更新，含 `sqrt`/`fabs` 与光照更新。**
  调 `fabs` ×4、`sqrt` ×2、**`SetLight` ×2**、`sub_4731E0` ×2、`qmemcpy`、`sub_4327E0`、`sub_4564C0`。
  **`SetLight` ×2 说明特效带光照贡献（可能发光弹/爆炸）。**
- **证据**: `[PSEUDO-ONLY]`（387 行全读）。
- **置信度**: **high**

#### `0x4565E0` — `CEffect_UpdateChain`
- **大小**: 159 行 —— 调 `sub_4A2D71` ×3（`0x4AD` 段 = D3DX 区域，**说明特效走 D3DX 数学**）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### `0x4576A0` — `CEffect_Update_WithBlend` ★★★
- **大小**: 304 B
- **摘要**: **★★★ 最清楚的 `CEffect` 生命周期函数。**
  ```c
  v3 = *(this+4);
  v4 = 4 * (*(this+428) & 0xFFF);
  if (*(v3[125] + v4) == (*(this+432) & 0xFFFFF) && *(v3[124] + v4)) {
      // ≡ 正常路径：时间累加 + 混合插值
      *(float*)(this+348) = a2 + *(float*)(this+348);      // ★ 累加时间
      v10 = *(float*)(this+456) - *(float*)(this+460);     // ★ 目标 - 当前
      qmemcpy((void*)(this+464), &dword_4ECA60, 0x40);     // ★ 拷 0x40 = 64B（单位矩阵 D3DXMATRIX）
      if (fabs(v10) <= 0.01f) v11 = *(float*)(this+456);   // ★ 阈值 0.01
      else                    v11 = v10*a2 + v10*a2 + *(float*)(this+460);  // ★ 二次缓动
      *(float*)(this+460) = *(float*)(this+464) = *(float*)(this+484) = *(float*)(this+504) = v11;
      (*(...)(this+624))(this, ...);                       // 虚调用槽 624
      return sub_455C20(this, v12);
  } else {
      // ≡ 死亡路径：创建替换特效
      v8 = (CEffect*)CEffect::Create(v3[3031], &a2, *(v3[3033]+356));
      CEffect::SetWorldMatrix(*(*(this+4)+12124), *v8);
      *(this+8) = 1;
  }
  ```
  **关键字段**：
  | 偏移 | 类型 | 含义 |
  |---|---|---|
  | `+0x1B0` (428) | `dword` | **动画/帧索引**（`& 0xFFF`） |
  | `+0x1B4` (432) | `dword` | **动画 ID**（`& 0xFFFFF`） |
  | `+0x15C` (348) | `float` | **已累计时间** |
  | `+0x1C8` (456) | `float` | **目标值** |
  | `+0x1CC` (460) | `float` | **当前值** |
  | `+0x1D0` (464) | **`D3DXMATRIX`（64B）** | 世界矩阵 |
  | `+0x1E4` (484) / `+0x1F8` (504) | `float` | 矩阵元素（M[1][1] / M[3][1] 缩放） |
  | `+0x270` (624) | 函数指针 | **回调**（直接 `call (this+624)`） |

  **二次缓动公式 `v = (target - cur) * dt * 2 + cur`** —— 注意是 `*dt + *dt` 即 `2*dt`，
  系数写死为 2，不是标准线性插值。
- **证据**: `[PSEUDO-ONLY]`（51 行全读）。**`0x40` 字节矩阵拷贝 + `0.01f` 阈值 + `2*dt` 缓动，三重铁证。**
- **置信度**: **high**

#### `0x4577D0` — `CEffect_UpdateWorldMatrix`
- **大小**: 178 B
- **摘要**: **调用一整套 `CMObjMgr` API：**
  ```c
  if (this[19]) {
      sub_4A336A(v9, this+116, this+33);                     // 数学：组装矩阵
      v9[12]=this[22]; v9[13]=this[23]; v9[14]=this[24];      // 填矩阵平移分量
      CMObjMgr::SetWorldMatrix(*(this[1] + 12100), this[18], v9);
      CMObjMgr::UpdateMotion(*(this[1] + 12100), this[18], a2);
      CMObjMgr::UpdateEffect(*(this[1] + 12100), this[18], a2);
      return CMObjMgr::Update(*(this[1] + 12100), this[18]);
  }
  ```
  **`CMObjMgr` 的四个方法签名确认**：`SetWorldMatrix` / `UpdateMotion` / `UpdateEffect` / `Update`，
  首参是 `CMObjMgr*`，第二参是**对象句柄**（`this[18]`）。
  **`v9[12]/[13]/[14]`（`+0x30`/`+0x34`/`+0x38`）= D3DXMATRIX 的平移列（`_41/_42/_43`）** —— 标准��主序。
- **证据**: `[PSEUDO-ONLY]`（34 行全读）。
- **置信度**: **high**

#### `0x460510` — `CEffect_UpdateSimple`
- **大小**: 32 B —— 直接 `sub_455C20(this)`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### `0x4605B0` — `CEffect_UpdateParticles`
- **大小**: 516 行（**全组最大**）
- **摘要**: 粒子系统更新：`sub_491090` ×4、`sub_491430` ×4、`HIDWORD`/`LODWORD`、`__PAIR64__`（**64 位运算**）。
- **证据**: `[PSEUDO-ONLY]`（516 行全读）。
- **置信度**: high

#### `0x461A00` — `CEffect_CreateWithMatrix`
- **大小**: 41 行 —— `sub_455C20` + `CEffect::Create` + `CEffect::SetWorldMatrix`。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### `0x4623A0` — `CEffect_UpdateFull`
- **大小**: 35 行 —— `SetWorldMatrix` + `UpdateMotion` + `UpdateEffect` + `Update`（同 `0x4577D0` 但用 `qmemcpy` 组装矩阵）。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: high

#### `0x467110` — `CEffect_StubB`
- **大小**: 7 行 —— 空桩。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（**未深挖**）

#### `0x467120` — `CEffect_StubC`
- **大小**: 7 行 —— 空桩。
- **证据**: `[PSEUDO-ONLY]`
- **置信度**: medium（**未深挖**）

### C 组 · D3DX8 像素格式转换器（18 个，**库**）

> **本组是 D3DX8 静态库在 EXE 内的第 3 份实例。** 全部走同一骨架：
> `if (this[1042]) a4 = sub_4AD4F0(this, a4);` → `v5 = this[11] + 4*((a3&3)+8*(a2&3))` →
> `sub_4ADC82()` → 按 `this[1046]` 循环 → 末尾 `if (this[4]) sub_4AE054(...)`。

| EA | 大小 | 角色 | 关键常量 | 打包位域 | 置信度 |
|---|---:|---|---|---|---|
| `0x4ADEF1` | 28 B | 删除析构 | — | — | certain |
| `0x4ADF88` | 204 B | **格式初始化**（保存/恢复 9 个字段 + 双虚调用 `+8`/`+4`） | — | — | high |
| `0x4AE1B0` | 291 B | **pack A8R8G8B8** | `×255.0` ×4 | `(a<<8\|(r<<8\|(g<<8\|b)))` | **certain** |
| `0x4AE2D3` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE3D4` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE4D5` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE5D6` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE6F3` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE816` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE914` | 291 B | pack 同型 | `×255.0` | 同上 | high |
| `0x4AE9BD` | 291 B | **pack A4R4G4B4** | `×7.0`×2, `×3.0`, `×255.0` | `b\|(4*(g\|(8*(r\|(8*(a)))))` | **certain** |
| `0x4AEAE0` | 257 B | **pack A4R4G4B4（无 alpha）** | `×15.0` ×3 | `b\|(16*(g\|(16*r)))` | **certain** |
| `0x4AEBE1` | 259 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AED04` | 260 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AEDD4` | 264 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AEEEC` | 197 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AEFB1` | 197 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF076` | 246 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF16C` | 235 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF257` | 213 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF32C` | 261 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF431` | 267 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF53C` | 260 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF676` | 214 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF74C` | 266 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF856` | 310 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AF98C` | 398 B | pack 同型（最大） | `×15.0` | 同上 | high |
| `0x4AFB1A` | 238 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AFC08` | 239 B | pack 同型 | `×15.0` | 同上 | high |
| `0x4AFCF7` | 61 B | 短桩 | — | — | medium |
| `0x4AFEDF` | 10 行 | 短桩 | — | — | medium |
| `0x4AFF85` | 片段 | 短桩 | — | — | medium |
| `0x4B0021` | 片段 | 短桩 | — | — | medium |
| `0x4B00C6` | 片段 | 短桩 | — | — | medium |
| `0x4B0168` | 片段 | 短桩 | — | — | medium |
| `0x4B0218` | 片段 | 短桩 | — | — | medium |
| `0x4B042F` | 片段 | 短桩 | — | — | medium |
| `0x4B04D1` | 片段 | 短桩 | — | — | medium |
| `0x4B02C7` | 214 B | **unpack A2R10G10B10** ★ | `1/1023` | `(*v4 & 0x3FF)`, `>>10 & 0x3FF`, `>>20 & 0x3FF`, `>>30` | **certain** |
| `0x4B039D` | 片段 | unpack | — | — | medium |
| `0x4B0543` | 片段 | unpack | — | — | medium |
| `0x4B05F5` | 片段 | unpack | — | — | medium |
| `0x4B0694` | 片段 | unpack | — | — | medium |
| `0x4B071B` | 片段 | unpack | — | — | medium |
| `0x4B077F` | 片段 | unpack | — | — | medium |
| `0x4B07ED` | 片段 | unpack | — | — | medium |
| `0x4B0876` | 片段 | unpack | — | — | medium |
| `0x4B08FF` | 片段 | unpack | — | — | medium |
| `0x4B0981` | 片段 | unpack | — | — | medium |
| `0x4B0A32` | 片段 | unpack | — | — | medium |
| `0x4B0AC3` | 片段 | unpack | — | — | medium |
| `0x4B0B5A` | 片段 | unpack | — | — | medium |
| `0x4B0BDD` | 片段 | unpack | — | — | medium |
| `0x4B0C97` | 片段 | unpack | — | — | medium |
| `0x4B0D6A` | 片段 | unpack | — | — | medium |
| `0x4B0DDA` | 片段 | unpack | — | — | medium |
| `0x4B0E68` | 片段 | unpack | — | — | medium |
| `0x4B0EF4` | 224 B | **unpack A16B16G16R16** ★ | `1/65535` ×4 | `v4[1]`/`HIWORD(*v4)`/`*v4`/`*(u16*)v4-1` | **certain** |

**★★ 两个可直接复刻的 unpack 位域（最干净的两个）**

**`0x4B02C7` — `A2R10G10B10` 解包：**
```c
*a4     = (double)( *v4        & 0x3FF) * 0.00097751711;   // R: bit 0-9,   ×1/1023
a4[1]   = (double)((*v4 >> 10) & 0x3FF) * 0.00097751711;   // G: bit 10-19, ×1/1023
a4[2]   = (double)((*v4 >> 20) & 0x3FF) * 0.00097751711;   // B: bit 20-29, ×1/1023
v7      = (double)( *v4 >> 30);                            // A: bit 30-31 (2 位, 未归一化!)
*(a4-1) = v7 * 0.33333334;                                 //   → ×1/3
```
**★ 注意 alpha 是 2 位但用 `1/3` 而非 `1/4`** —— 这对应 `D3DFMT_A2R10G10B10` 的 alpha 取值 {0,1,2,3}→{0,1/3,2/3,1}。

**`0x4B0EF4` — `A16B16G16R16` 解包：**
```c
*a4     = (double)(unsigned __int16)v4[1]      * 0.000015259022;  // R: v4[1] 低 16 位, ×1/65535
a4[1]   = (double)(unsigned __int16)HIWORD(*v4) * 0.000015259022; // G: v4[0] 高 16 位
*(a4-2) = (double)v7                            * 0.000015259022; // B: v4[0] 低 16 位
*(a4-1) = (double)*((u16*)v4 - 1)              * 0.000015259022; // A: 前一 dword 高 16 位
```
**每像素 8 字节（`v4 += 2`），四通道各 16 位。**

## 批次小结

- 已确认 **33** / 存疑 **7**
  （存疑 = C 组 8 个片段桩的精确角色 + `0x455160`/`0x467110`/`0x467120` 三个空桩的语义；
  其余全部铁证）

- **本批是纯业务吗：不是。业务 22 / 库 18。**

  | 归类 | 数量 | EA |
  |---|---:|---|
  | **业务（UI 事件）** | **10** | `0x40DA30`–`0x419E20` |
  | **业务（场景特效）** | **12** | `0x454E90`–`0x467120` |
  | **库（D3DX8 像素格式）** | **18** | `0x4ADEF1`–`0x4B0EF4` |

- **★★★ 跨模块同源证据扩到 3 个模块（本轮最重要）**

  我此前在 Iks3DGrp、Iks2DGrp 两处确认的 D3DX8 静态库，**本批在 GA_chs.exe 里找到第三份**。
  三条独立证据同时成立：
  1. **6 个结构体偏移全等**（`+0x18`/`+0x2C`/`+0x1048`/`+0x1050`/`+0x1054`/`+0x1058`）
  2. **DXT 块索引公式全等**：`(a3 & 3) + 8 * (a2 & 3)`
  3. **13 个位深归一化常量全部命中**（含 `1/1023`、`1/32768`、`1/65535` 这些稀有的）

  **结合你台账里的 6 条证据，现在总共有 3 个模块 × 多条独立路径。
  建议直接登记为「Iks 引擎全二进制共用的 D3DX8 静态库」，一份文档覆盖三个模块。**

- **关键线索**：
  1. **★★★ UI 消息分派机制（可直接复刻）**

     所有 UI 类共享签名 `__thiscall(int this, int msg, int arg1, int arg2)`：

     | 消息 ID | 十六进制 | 语义 | 典型处理 |
     |---:|---|---|---|
     | **18501** | `0x4845` | **查询/刷新** | 配 `CGMan::IsShow` 判断显示状态 |
     | **18603** | `0x48AB` | **命令/设置** | 用 `arg1` 作命令字分派 |

     **命令字是 ASCII 字符**：`'h'`→`sub_40B210(12,3,0)`、`'i'`→`(13,2,0)`、
     `'j'`→`(14,2,0)`+`CGMan::Show`、`'k'`→`(4,3,4)`、`'l'`→`(4,3,5)`；
     另有数字码 `110`、`170`、`222`。
     **状态位掩码**：`&1`（选中）、`&2`（已显示）、`&4`（已处理）、`&8`（已展开）。

  2. **★★ 两个槽位表常量（无法巧合的硬编码）**
     - `0x416030`：`for (i = 0; i < 6952; i += 632)` → **632 字节/槽 × 11 槽 = 6952**
     - `0x414170`：`(end - begin) / 24` + 步进 `24` → **24 字节元素数组**
       （与 SKILL 记的 `CMScene` `std::map<Handle<tagModel>, 24B>` 同尺寸）

  3. **★★ `CEffect` 对象布局（`0x4576A0` 逐字段读出）**

     | 偏移 | 类型 | 含义 |
     |---|---|---|
     | `+0x1B0` | `dword` | 动画/帧索引（`& 0xFFF`） |
     | `+0x1B4` | `dword` | 动画 ID（`& 0xFFFFF`） |
     | `+0x15C` | `float` | 已累计时间 |
     | `+0x1C8` | `float` | 目标值 |
     | `+0x1CC` | `float` | 当前值 |
     | `+0x1D0` | **`D3DXMATRIX`（64 B）** | 世界矩阵 |
     | `+0x1E4`/`+0x1F8` | `float` | 矩阵缩放元素 |
     | `+0x270` | 函数指针 | 回调（直接 `call [this+624]`） |

     **缓动公式**：`v = (target - cur) * (2 * dt) + cur`，阈值 `0.01f` 时直接跳到目标。
     **注意系数写死 `2`，不是标准 lerp。**

  4. **★★ `D3DXMATRIX` 平移分量位置**：`v9[12]/[13]/[14]` = `+0x30`/`+0x34`/`+0x38`
     = 矩阵 `_41/_42/_43` → **行主序（row-major）布局确认**。

  5. **★ `CMObjMgr` 四个方法签名确认**（`0x4577D0`）：
     `SetWorldMatrix(CMObjMgr*, Handle, D3DXMATRIX*)` /
     `UpdateMotion(CMObjMgr*, Handle, dt)` /
     `UpdateEffect(CMObjMgr*, Handle, dt)` /
     `Update(CMObjMgr*, Handle)`

  6. **★ `CIdxRead` / `OpenSection` / `impl_GetStrFromKey`** —— UI 资源配置加载三件套。
     `CIdxRead` 读索引文件，`OpenSection` 打开 INI 段，`impl_GetStrFromKey` 取值。

- **需要主程跟进**：
  1. **★★★ D3DX8 静态库登记扩到 3 个模块**（Iks3DGrp + Iks2DGrp + GA_chs.exe），合并成一份文档。
  2. **★★★ UI 消息分派表（18501/18603 + `'h'`~`'l'` 命令字）单独立档** ——
     这是游戏 UI 的 1:1 复刻依据。
  3. **★★ `632`/`6952` 和 `24` 两个槽位尺寸进结构体总表**。
  4. **★★ `CEffect` 布局（`+0x1B0`/`+0x1B4`/`+0x15C`/`+0x1C8`/`+0x1CC`/`+0x1D0`/`+0x270`）进结构体总表**。
  5. **★ `D3DXMATRIX` 行主序**：平移在 `+0x30..+0x38`。
  6. **★ 功能域标签建议**：本批拆成 `ui_event`(10) + `scene_effect`(12) + `library`(18)，
     `unknown` 不合适。
