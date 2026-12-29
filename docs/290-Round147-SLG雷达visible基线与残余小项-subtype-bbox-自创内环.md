# Round 147：SLG 雷达 visible 态基线与残余小项（subtype / bbox / 自创内环）

> 基线：`main = 99f5dcb`（Round 146），分支 `feat/3d-hud-visible-baseline`，main 只读不合并。
> 依据：`reverse/ida_pseudo/GA_chs_window.c` 伪 C 行号（下称 L#####）+ 2026-12-29 3D 审计 P1-3 / P2-3 / GPT §5.1。
> 不重做 Round 134–146 的雷达状态机与纯数学；本轮只接真数据源、删自创元素、补 visible 基线与签名冻结修复。

## 1. subtype / type_hi 取证（不是阵营二分）

- `sub_46BC20` 单位循环（L74412 起）：颜色按 `byte[unit+12] & 0xF0` 分发（L74442–74463），
  `0x40` 再看 `word[unit+430] >= 0x1100` 取绿 `0x00FF20`，否则青 `0x00E0FF`；`0x50` 红、`0x60` 黄、`0x70` 绿。
  `sub_46CA90` 2D 同理（L74803–74824），另 `0x80` 且 `unit+1440 & 0x100` 时白点。
- `word[unit+430]` = UN 类型码（记录 +2，`sub_431CB0` 去前 2 字符 `%x` 解析，如 `UN1520`→`0x1520`）。
  本实现 `M1Unit.un_type` 即此串，新增 `hud::radar_subtype_from_un_type` 解析。
- `byte[unit+12]` = 对象 kind，由单位工厂 `sub_431D80`（L37732–37820）按类型码选子类构造时写入
  （`sub_431AB0` L37550 `*(_BYTE *)(a3 + 12) = a4`）。分发与传参：
  | UN 类型码 | 子类构造 | kind |
  |---|---|---|
  | `0x1000..=0x1005` | `sub_485A00`（L91593；0x1001..1005 子类均先调它） | `0x40` |
  | `0x1006..=0x1FFF` | `sub_486AD0`（L92526） | `0x48` |
  | `0x2000..=0x2FFF` | `sub_485750`（L91414） | `0x50` |
  | `0x3000..=0x34FF` | `sub_486810`（L92342） | `0x60` |
  | `0x3500..=0x3FFF` | `sub_4862B0`（L91988） | `0x70` |
  | `0x8000..=0x8FFF` | `sub_486560`（L92165） | `0x80` |
  | 其余（`0x4000..=0x7FFF`、`0x9000..`） | 工厂 return 0，不建对象 | — |
  新增 `hud::radar_type_hi_from_subtype` 按上表派生；`scene/hud_state.rs::radar_overlay_input`
  不再用 AW=`0x40`/EF=`0x50` 二分、`subtype` 不再硬编码 0。
- **可见变化**：默认局舰船 MU103（UN1530）/MU104·105（UN1520）由青色改绿色
  （`0x48 & 0xF0 = 0x40` 且 subtype ≥ `0x1100`），与原版一致；AW 战机（UN1001/1002/1004）仍青、EF（UN2107/2110）仍红。
- 更正 docs/174 §2.2 表中「`0x4000`→`sub_486AD0`」：伪 C 实为 `0x1000` 类且 `> 0x1005` 走 `sub_486AD0`，
  `0x4000` 类工厂直接 return 0。本轮不改 docs/174 原文，以此处为准。
- 仍未接：`selected`（目标选择柄 `ctx+12272/12276`，审计 P0-2 独立线）、2D `0x80` 白点的
  `unit+1440 & 0x100` 标志（`special_flag` 仍传 false）。

## 2. bbox 取证

- 原版（L74482–74500）：`CMObjMgr::GetBoundaryBox(ctx+12100, unit+72, out)` 后
  `w = (out.max.x - out.min.x) * 4`、`d = (out.max.z - out.min.z) * 4`，等比限幅 `[1000, 4000]`，
  三角顶点再经单位矩阵 3×3 旋转（L74517）。故 bbox 是**模型本地**尺寸，不能用世界 AABB（会双重旋转）。
- 本实现：`real3d::model_local_bbox_dx_dz` 取真实模型顶点（已按骨架摆放）本地 AABB 的 X/Z 尺寸，
  `SlgReal3d` 构造时一次性算好并按 unit_id 建表缓存（`unit_radar_bbox`），雷达每帧只查表不扫顶点；
  `RadarUnitMarker` 新增 `bbox_dx/bbox_dz`，`render.rs` 不再硬编码 `radar_clamp_marker_size(250.0, 250.0)`。
  无 3D 实例/模型退化时回退 250×250（限幅后 1000×1000），注释明示不冒充真包围盒。
- 边界：本地顶点 AABB 与原版 `GetBoundaryBox` 的 frame 包围盒是否逐值相等未证（缩放口径可能不同）；
  限幅 `[1000,4000]` 下主要影响三角长宽比与大舰尺寸。真机截图对照后再定是否需要缩放系数。

## 3. 自创内环删除

- 雷达构造 `sub_46A860`（L73484–73520）只预计算半径 100 的点集：三正交大圆（XZ/XY/YZ，192 顶点，
  `sub_46BC20` L74250 起色 `0x4000FF`）+ XZ 三角扇填充盘（34 点，L74370 起色 `0x100040`）。
  **没有半半径内环**；旧 `render.rs`「内环半半径参考圈（增强可读性）」为自创，已删。
- 残余（本轮不扩围）：其余两面大圆（XY/YZ）与 XZ 填充盘尚未接绘制；`RADAR_RING_RGB = 0x100040`
  保留为填充盘色证据锚点（`#[allow(dead_code)]`），勿再拿它画内环。

## 4. visible 态基线 + 画布签名冻结修复

- 此前只有默认隐藏的 10 条 `slg_hud_selftest` 整帧 PNG 哈希，展开态无基线（docs/289 诚实项）。
  本轮在 `render.rs` 单测新增确定性基线 `draw_radar_overlay_visible_open_state_baseline`：
  固定输入（含 0x48 舰船绿/0x40 战机青/0x50 EF 红与不同 bbox 长宽比）→ 3D/2D 两态
  FNV-1a 64 全画布哈希 + 非零像素数钉死，并断言像素只落在雷达面板区。
  整帧 PNG 基线需真机数据在本地跑 `check_slg_hud.py` 新增 radarvisible 用例生成，本轮不编造哈希。
- 签名冻结（审计 GPT §5.1，实测属实）：等待指令期间 `tick` 推进雷达状态机/扫描时钟但 `frame` 冻结，
  `display_signature` 不含雷达 → 点击只重绘一帧，滑入/淡入/扫描线冻结在缓存画布上。
  修复：雷达非收起态（展开/过渡/展开稳态）时把阶段/alpha/扫描时钟（16ms 量化）/相机姿态/存活单位
  位置与朝向量化进签名；收起时只写 `radar=off:{visible}`（visible 首次点击后恒 true，不能当激活
  条件，否则收起后仍逐帧重绘），不扰既有基线与缓存。
  回归单测 `radar_visible_animation_redraws_canvas_while_awaiting_order`（真资产，无资产跳过）。

## 5. 陈旧注释/日志清理（审计 P2-3）

- `hud.rs` 头注释：Round 136「实时绘制接线待接入」→ Round 136–146 已接；未接清单删雷达实时绘制。
- `hud.rs` 加载日志：删「未接…雷达圆环单位点 sub_46BC20」，改为已接 `sub_46BC20/sub_46CA90`。
- `hud.rs` `hover` 字段注释：「B 禁用态未接」→ B 在 `disabled`，仅 `pgcpad0B` 未接。
- `render.rs` 头注释与 `build_real_hud` 注释：删「未接 f/B/L 态、按钮点击、雷达、pgured(.rat)」。
