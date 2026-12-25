# 268 — Round111：原版 code 4「到达点取胜」取证与能否落地评估（只读，不改代码）

> 2026-12-25（Round 111，子代理 `impl-code4-arrival`）。**只读取证 + 文档；未改任何 `.rs`；未重编；未 commit/push。**
> 起点：`HEAD=959923f`，工作树干净；release `target\release\desktop.exe` 20:12:45 10,904,576 B `394F9F32…` **未动**（§7）。
> 证据坐标：`reverse/ida_pseudo/GA_chs_window.c`（伪 C 行号）、`reverse/ida_asm/GA_chs_window.exe.asm`（capstone，VA）、`tools/disasm.py`、`D:\ga\GA_chs.exe` 常量/导入表；真数据 `D:\ga\Dat\gadat002.pak` 只读导出（落在 `_tmp/code4/`，`_tmp/` 已 gitignore，不入库）。

## 0. TL;DR

| 问题 | 结论 |
|---|---|
| 原版 code 4 判什么 | 「`#211` ON 且 `#82` 网格已装载：`#212..#219` 的 8 个 MU handle 里**有一个**在到达区域多边形内**且还活着**」→ **胜**（`ctx+12684=1; ctx+8=4; sub_45F5A0(unit,4)`）。 |
| 几何谓词方向 | 对**每一条**边 `k`：`dot( normalize(mid_k − unit.pos), faceNormal_k ) > 0` 才算在区域内；**任一 ≤0 → 本轮整条 code 4 放弃**（跳去查 code 5）。**不是**「点积 ≤0 命中」。docs/250 L46、docs/174 L638 的「点积 ≤0 → 命中」要更正。 |
| `float[u+1192]` | **死亡计时**（活体 0；死亡处理时置 `1.0f` 再累加 dt）⇒ `<=0` = **还没死**。docs 里「存活门」的说法对。 |
| `ctx+744` | 不是指针也不是表：是「`#82` 网格解析成功」的**布尔标志**（case 8 置 1，ctx 重置时清 0）。 |
| 几何数据来源 | STAGE **`#82`** → `hgXX_Y_Z.x`（DirectX 文本 `.x`）→ `sub_450A30` 解析 → 顶点表 / 四边形表 / **自算**面法线。`#80`（`hk*.x`）是另一张网格（case 9 覆盖 `ctx+720..740`）；判胜只读 `#82` 那份拷贝 `ctx+748..768`。 |
| 我们的 SlgScene 能否在默认局构造 | **不能**。4 道缺口（§5）：① 5 张图全不在 `M1_SUPPORTED_PAYLOADS`（只 0x0111/0x0121）；② mp04_1_1 / mp07_1_1 有 MF（mp07 还有 MO）→ loader 直接拒绝；③ M1 单位不移动，5 张图**全部**出生点都在到达多边形外；④ `SlgScene` 没有 `#212..#219`、没有任何网格加载/几何判定。 |
| 本轮做了什么 | **只写本文件**。未改代码、未重编、未跑 release 回归（无改动）。 |
| 额外发现（**未证，但重要**） | 按 asm，`sub_450A30` 拿 `"Mesh_" + 含扩展名的 basename`（如 `Mesh_hg05_2_1.x`）去和 `.x` 文件里的 `Mesh Mesh_hg05_2_1`（**无扩展名**）做 `lstrcmpA` → 按字面永远不等 ⇒ `ctx+744` 永远 0 ⇒ **原版 code 4 可能本来就是死代码**。见 §4（需原版断点定案）。 |

---

## 1. 原版 code 4 逐段（asm 0x42FE2A→0x4300AB；伪 C 36561–36642）

整段在 `sub_42E920`（SLG ctx tick）尾部，顺序 6→7→1→2→3→**4**→5 的第四段。
入口门（`0x42FE2A`）：`if (ctx+12672) goto 0x430139`（收尾中就不判）。

### 1.1 门（3 个，全过才进）

| asm | 条件 |
|---|---|
| `0x42FE38 test byte[ebp+0x1d54],8` / `je 0x4300B0` | `ctx+7508`（掩码）bit3 = `#211` ON（`sub_431D30` 口径，见 §2.4） |
| `0x42FE45 mov eax,[ebp+0x2e8]; test eax,eax; je` | `ctx+744 != 0`（`#82` 网格装载成功的标志） |
| `0x42FE53 cmp dword[ebp+8],-1; jne` | `ctx+8 == -1`（还没出结果） |

### 1.2 取活链头（`0x42FE5D..0x42FE9A`）

```
sub_43B940(ctx, &h, 4)                 ; 0x42FE6C。ctx+6852 起 15 个 8B 句柄槽，从 index 4 起找
                                       ;   第一个「gen 对得上且 ctx+496[id] 非空」的槽 → 返回该句柄
id = h.id & 0xFFF; gen = h.gen & 0xFFFFF
if (ctx+500[id] == gen) unit = ctx+496[id]; else unit = 0
if (byte[unit+0xc] > 0x7F) goto code5  ; 不在活链 → 不判
```
`sub_43B940` 见伪 C 43265 起（`this[2*a3+1713]` = `ctx+6852+8*a3`；`this[125]`=ctx+500、`this[124]`=ctx+496）。
docs/174 L232 说 n=4 是「玩家全单位链」；但 code 1 也在同一条链里找**敌**单位（u+434 标志），所以它是**全体单位链**，不是只 AW。

### 1.3 遍历（`0x42FEA4..0x430056`）

外层：`for (unit = head; byte[unit+0xc] <= 0x7F; unit = [unit+0x28])`（`0x43004F mov esi,[esi+0x28]`，u+40=next）。
内层：对 8 个到达槽（`ctx+7576 + 8*i`，i=0..7）：

```
slot.id  = word[ctx+7576+8i]                 ; 0x42FEC0 mov ax,word[ecx-4]
slot.gen = dword[ctx+7580+8i] & 0xFFFFF      ; 0x42FED0 mov ecx,[ecx]
if (slot.id & 0xFFF)==0 && (slot.gen & 0xFFFFF)==0 → 空槽，跳过   ; 哨兵 [0x4d46a0]=[0x4d46a4]=0
if (slot.id & 0xFFF) != (u+20 & 0xFFF) → 跳过                 ; 0x42FEE6..0x42FEF7
if ((slot.gen ^ (u+24 & 0xFFFFF)) & 0xFFFFF) != 0 → 跳过      ; 0x42FF07..0x42FF13
if (!(float[u+1192] <= 0.0)) → 跳过                            ; 0x42FF19 fld [esi+0x4a8]; fcomp 0.0;
                                                              ;   test ah,0x41; je 0x430032  ⇒ >0 就跳过
v172 = 1                                                       ; 0x42FF3A（一旦有槽匹配就置 1）
if (ctx+760 == 0) → 本槽无几何要查（v172 已 1）→ 下一槽
for k in 0..ctx+760-1:                                        ; 0x42FF4C..0x43002C
    a = word[ctx+756 + 8k + 0]                                ; 0x42FF5D
    c = word[ctx+756 + 8k + 4]                                ; 0x42FF65  （v142[2]）
    mid = (P[a] + P[c]) * 0.5                                 ; P = ctx+748, 12B/点；0.5f=[0x4d41e4]
    d = normalize(mid − unit.pos)                             ; unit.pos = u+88/92/96；call 0x4A2A61
    if (dot(d, N[k]) <= 0.0) goto 0x4300B0 (放弃本轮 code 4)   ; N = ctx+768；0x43000B fcomp 0.0;
                                                              ;   test ah,0x41; jne 0x4300B0
    ; 全部 k 都 >0 → 继续下一槽
```
`sub_4A2A61` 是 `jmp dword ptr [0x4e7304]` 的 3D 数学导入（调用约定 `(out*, in*)`，原地）。**符号不受归一化影响**：谓词等价于 `dot(mid−pos, N[k]) > 0`（零向量归一化可能出 NaN → `jne` 分支按放弃处理）。

### 1.4 写胜（`0x43005C..0x4300AB`）

```
if (!v172) → 不写，去 code 5
ctx+12684 = 1                                   ; 0x430064
ctx+8     = 4                                   ; 0x430074
unit = lookup(ctx+0x3010/0x3014 句柄)            ; 0x43007B..0x4300A5（结果承载单位，不是到达单位）
sub_45F5A0(unit, 4)                             ; 0x4300AB
```
随后 `0x4300B0` 就是 code 5 的入口（所以「dot ≤0 → 放弃」是跳到 code 5 检查，不是直接返回）。

### 1.5 三条容易读错的点（相对 docs/250、docs/174 的更正）

1. **方向**：docs/250 L46 写「中点−单位向量 · 法线 <=0」、docs/174 L638 写「点积 ≤0 → 命中 → 胜」。asm 是反过来：**全部 k 的 dot > 0 才胜**；任一 dot ≤0 → `0x430016 jne 0x4300B0` → 本轮 code 4 直接放弃（去查 code 5）。伪 C 的 `goto LABEL_246`（36642，正好在写胜块之后）也一致。
2. **「放弃」是整条**：`jne 0x4300B0` 跳出整个 code 4 块（不是只跳这个槽/这个单位）。⇒ 只要有一个「匹配的槽×活着的单位」没过几何，**同 tick 其它单位即便在区域内也不判胜**（下一个逻辑帧重来）。这是原版的怪癖，照抄要带上。
3. **空几何**：`ctx+760 == 0` 时 v172 已置 1，不做几何检查 → 匹配 + 活着就胜（`0x42FF38 test eax,eax; jbe 0x430032`）。实际 5 张图的四边形数是 4 或 5，不触发。

---

## 2. 数据结构与数据来源

### 2.1 ctx 偏移（`sub_42E920` 的 `this` = ctx = slg+0x50，0x417593 `lea ecx,[ebx+0x50]`）

| 偏移 | 含义 | 谁写 |
|---:|---|---|
| `ctx+744` | **布尔标志**：`#82` 网格装载成功 | `sub_447710` case 8（asm `0x447E06 mov edx,[ebp+0x1308]`（=&ctx+744）/ `0x447E0C mov dword ptr [edx],1`）；`sub_42D630` 重置清 0（`0x42D79B`） |
| `ctx+748` | 顶点表 `float[3]` × n（12 B/点） | case 8 拷自 `ctx+720`（`0x447DA6..0x447DB4`） |
| `ctx+752` | 顶点数 | 拷自 `ctx+724` |
| `ctx+756` | 四边形表：每条 8 B = 4×u16 `[a,b,c,d]` | 拷自 `ctx+728` |
| `ctx+760` | 四边形数（= 判定的「边」数） | 拷自 `ctx+732` |
| `ctx+764` | 顶点法线表（12 B/点）——**判定不用** | 拷自 `ctx+736` |
| `ctx+768` | **面法线表** `float[3]` × 四边形数（12 B/条）——判定用 | 拷自 `ctx+740` |
| `ctx+720/724/728/732/736/740` | 解析器 `sub_450A30` 的输出槽；case 9 的 `#80`（`hk*.x`）**覆盖**这 6 个 | `sub_450A30` |
| `ctx+7576 + 8i` | 到达 MU handle 槽 ×8（`{u32 id, u32 gen}`；id 低 12 位、gen 低 20 位） | `sub_447710` case 7（`#212..#219`，见 §2.4） |
| `ctx+7508` | 掩码（bit3 = `#211` ON） | `sub_447710` case 7 |

释放：`sub_42E020` 里 `sub_491430(ctx+768/764/756/748/740/736/728/720/…)+置 0`（伪 C 35303–35352）——先 `#82` 那组（748..768），再 `#80` 那组（720..740）。
`ctx+764`（顶点法线）在 code 4 里**没有读者**（只有 768）。

### 2.2 谁把 `#82` 读进来（`sub_447710` case 8，伪 C 50547–50597，asm `0x447D28..0x447E12`）

```
case 8:
  if (this+2874 != "NULL" && !sub_450690(this+2874)) return -183500588;  // #81 hy*.x（另一条 Mesh_ 加载器）
  ctx+768=ctx+764=ctx+756=ctx+748=ctx+752=ctx+760=0;
  if (sub_450A30(ctx, this+3135)) {          // ★ #82 的路径串（binder+3135，sub_446570 用 sub_44D780 拼）
      ctx+748 = ctx+720;   // 顶点
      ctx+752 = ctx+724;   // 顶点数
      ctx+756 = ctx+728;   // 四边形
      ctx+760 = ctx+732;   // 四边形数
      ctx+764 = ctx+736;   // 顶点法线
      ctx+768 = ctx+740;   // 面法线
      ctx+744 = 1;
  } else { 释放 ctx+768/764/756/748（清零 752/760/744） }
  if (!sub_450A30(ctx, this+3396)) return -183500587;   // #80 hk*.x（失败是致命错）
  state = 9
```
- `this+3135` ← STAGE `#82`；`this+3396` ← STAGE `#80`（`sub_446570`，伪 C 49595–49644：`sub_44D780(dest, base, GetStrFromIdx(82/80))`）。
- 所以：**判胜几何 = `#82` 那张网格**；`#80` 的网格只覆盖 `ctx+720..740`（`#82` 的数组仍被 748..768 指着，不释放）。

### 2.3 `.x` 文本格式与 `sub_450A30` 的解析（伪 C 55882–56139；asm 0x450A30）

`#82` 文件是 DirectX 文本 `.x`（`xof 0303txt 0032`），结构：

```
Frame … { Mesh Mesh_hg05_2_1 {
   <n>;                      ; 顶点数
   x;y;z;,  × n              ; 顶点
   <m>;                      ; 四边形数
   4;a,b,c,d;,  × m          ; 每面 4 个 u16 索引
   MeshNormals { <n>; x;y;z;,×n   <m>; 4;…;,×m }
   MeshMaterialList { … }
} }
```
解析器要点（都逐条对过 asm）：
- 网格名：把 `"Mesh_"` 写到 `ctx+7245`，再把路径最后一个 `\`(0x5c) 或 `+`(0x2b) 之后的 basename 整段拷到 `ctx+7250`；与 `sscanf(line,"  Mesh %s {",s)` 的结果 `lstrcmpA` 相等才解析（**见 §4 存疑**）。
- 顶点：`%d;` → `sub_491090(12*n)`；逐行 `%f;%f;%f;,`。
- 四边形：`%d;` → `sub_491090(8*m)`；逐行 `%d;%d,%d,%d,%d;,` → **首数必须是 4**，否则停；存 `u16 [a,b,c,d]` 到 `+0,+2,+4,+6`。
- `MeshNormals`：`%d;` 必须 == 顶点数 → 读 n 行 3 float（存 `ctx+736`，**判定不用**）。
- **面法线不是读文件的**：读完顶点法线后直接 `sub_491090(12*m)` 到 `ctx+740`，逐条用四边形索引算：
  ```
  e1 = P[d] − P[a]        ; v31=z, v42=y, v44=x
  e2 = P[b] − P[a]        ; v33=z, v45=y, v41=x
  N  = normalize( e2 × e1 )   ; N.x = e2.y*e1.z − e2.z*e1.y
                              ; N.y = e2.z*e1.x − e2.x*e1.z
                              ; N.z = e2.x*e1.y − e2.y*e1.x
  ```
  文件里 `MeshNormals` 自带的面法线索引段**没有被读**（`MeshNormals` 段只读了 n 个顶点法线就跳去算法线）。
- 判定用的 `mid` 取的是四边形**对角线 a–c 的中点**（`P[a]+P[c]`），法线却由 a,b,d 三个角算（`e2×e1`）——两者合起来正好是「面中心 + 内法线」。

### 2.4 掩码 / 名单的读法（`sub_447710` case 7，伪 C 50470–50493）

```
if (GetStrFromIdx(211) && sub_431D30(s)) {      ; ★ sub_431D30(s)==1 ⇔ s∈{"YES","ON","AND"}
    mask |= 8;
    for i=1..8 while GetStrFromIdx(211+i):
        h = sub_42DEA0(sub_431CB0(s))           ; "MUxxx" → {id&0xFFF, gen&0xFFFFF}
        if (h 非空) ctx+7576 + 8*(i-1) = h       ; 空槽保持 0
}
```
`#212..#219` 与 `#202..#209`、`#222..#229` 同一套解析（8 槽、空槽 0/0）。
⚠ 我们 `StageRules::from_table` 的 `on()` 用的是 `parse_on_off`（只认 `"ON"`/`"OFF"`），原版是 `sub_431D30`（`YES`/`ON`/`AND`）。真数据 `#211` 全是 `"ON"` ⇒ 无差；`YES`/`AND` 会分歧（同 docs/250 D1 的 `#221` 口径）。

### 2.5 `float[u+1192]` 是什么

`sub_481CE0`（单位死亡/击毁处理，伪 C 88606+）：
- 入口 `if (*(float*)(u+1192) <= 0.0) { … 第一次死亡：CEffect 创建、u+1188=1、u+1192 = 1.0f（0x481DF4）… }`
- 之后每帧 `u+1192 += dt`（0x482074/0x482084），并拿它跟 `u+1204+1.0` 等比（0x48211A）。
⇒ `u+1192` = **死亡计时**：活体 = 0；进入死亡处理当帧置 1.0 并累加。code 4 的 `<=0` 即「**还没死**」。
（武器链 `479B50` 的「存活门」用的也是它：`target+1192 > 0` 才是可打目标，docs/231 §A。）

---

## 3. 真数据：5 张到达图的 `#82` 网格与出生点

只读从 `D:\ga\Dat\gadat002.pak` 导出（`fmt-hub` 的 `AssetSource::open(AssetKey::Path)`，与 `Assets::read_path` 同 hash 规则）：

| 图 | payload | `#82` | 文件 B | SHA256 前 16 | 顶点 | 四边形 | 区域 bbox（x / z） |
|---|---:|---|---:|---|---:|---:|---|
| mp04_1_1 | 0x0411 | `hg04_1_1.x` | 2275 | `3A6E3FA61BE510CC` | 10 | 5 | x[15000,24000] z[15000,24000] |
| mp05_2_1 | 0x0521 | `hg05_2_1.x` | 2294 | `376F74C8D55B2535` | 10 | 5 | x[22500,32000] z[22500,32000] |
| mp07_1_1 | 0x0711 | `hg07_1_1.x` | 2283 | `F8935E7B12209BE5` | 10 | 5 | x[22000,32000] z[-32000,-22000] |
| mp09_1_2 | 0x0912 | `hg09_2_1.x` | 2067 | `6EBA330D41599A8E` | 8 | 4 | x[-5000,5000] z[27000,32000] |
| mp11_1_1 | 0x1111 | `hg11_1_1.x` | 2294 | `5EF829FB5058716E` | 10 | 5 | x[22500,32000] z[22500,32000] |

（5 张图的 `#80` 分别是 `hk04_1_1.x / hk05_2_1.x / hk07_1_1.x / hk09_2_1.x / hk11_1_1.x`，与判胜无关。）

**按 §2.3 的公式复算**（`_tmp/code4/geom.py`，逐条读 .x）：5 张图的面法线全部是**内法线**，区域中心点 5 条 dot 全正：

| 图 | 区域中心（x,0,z） | 5/4 条 dot | 判定 |
|---|---|---|---|
| mp04_1_1 | (19500, 19500) | 4500, 2828.4, 4500, 4500, 4500 | 内 ✓ |
| mp05_2_1 | (27250, 27250) | 4750, 2828.4, 4750, 4750, 4750 | 内 ✓ |
| mp07_1_1 | (27000, −27000) | 5000, 3535.5, 5000, 5000, 5000 | 内 ✓ |
| mp09_1_2 | (0, 29500) | 5000, 2500, 5000, 2500 | 内 ✓ |
| mp11_1_1 | (27250, 27250) | 同 mp05 | 内 ✓ |

⇒ 几何谓词 = **x–z 平面上的凸多边形内点测试**（法线 y=0，`unit.pos.y` 不参与）。
**出生点全在外面**（`_tmp/code4/inside_all.py`：把 5 张图全部 AW/EF/MF/MO 出生矩阵平移 `matrix[12..14]` 代入，**没有一个是内点**）：

| 图 | AW | EF | MF | MO | MU100 出生 pos | 该点 5/4 条 dot |
|---|---:|---:|---:|---:|---|---|
| mp04_1_1 | 6 | 9 | 5 | 0 | (−25100,0,−26300) | −41300, −61094, −40100, 50300, 49100 → 外 |
| mp05_2_1 | 6 | 20 | 0 | 0 | 同上 | −47600, −72054, −48800, 57100, 58300 → 外 |
| mp07_1_1 | 10 | 18 | 5 | 1 | 同上 | −47100, −33800, 4300, 57100, 5700 → 外 |
| mp09_1_2 | 6 | 12 | 0 | 0 | 同上 | −20100, 58300, 30100, −53300 → 外 |
| mp11_1_1 | 10 | 26 | 0 | 0 | 同上 | 同 mp05 → 外 |

`#211..#219` 真值（同 `conditions_all_maps.txt`，本次用 `StageTable` 复核一致）：
mp04_1_1 = `[MU301..MU305]`（5 个 MF）；mp07_1_1 = `[MU301..MU305]`（5 个 MF）；mp05_2_1 / mp09_1_2 / mp11_1_1 = `[MU100]`。
另：mp04_1_1 的 MU301..305 出生 pos 也是 (−14000,−1500,−17800)（矩阵平移是占位值；真机位置由出生指令/移动决定）。

---

## 4. 存疑（未证，但影响「原版 code 4 到底活不活」）：网格名比较

按 asm 逐条读 `sub_450A30` 与 `sub_450690`：

1. 名字缓冲：`ctx+7245` 写 `"Mesh_"`（5 字节立即数），`ctx+7250` 起从路径**最后一个 `\` 或 `+` 之后**逐字节拷到 NUL（`0x450A80..0x450AB5`）。
2. 路径 = `ctx[3020]`（base）+ `*(*(binder+4324)+73349)`（Paths 前缀，形如 `Dat\gadat0NN.pak+`）+ STAGE 值（`hg05_2_1.x`）。
3. 比较：`sscanf(line,"  Mesh %s {",String1)` → `lstrcmpA(String1, ctx+7245)`（`0x450B8E call [0x4d33a0]`，导入表解析 = `KERNEL32!lstrcmpA`）。
4. 真实文件行：`  Mesh Mesh_hg05_2_1 {`（**没有 `.x`**）。同样检查了 `hg04_1_1 / hg07_1_1 / hg09_2_1 / hg11_1_1 / hk05_2_1 / hy05_2_1 / hk01_1_1`，全部 `Mesh Mesh_<stem>`。
5. ⇒ 字面上比较的是 `"Mesh_hg05_2_1.x"` vs `"Mesh_hg05_2_1"` → 不等 → `sub_450A30` 扫完所有行返回 0。
6. 若真如此：case 8 里 `#82` 失败只是 `ctx+744=0`（不致命），但 **case 9 的 `if (!sub_450A30(#80)) return -183500587` 是致命的** → 任何带 `#80` 的关卡装载都会失败。而 mp01_1_1 等关卡显然能进（`#80=hk01_1_1.x`，网格名同样无 `.x`）。**⇒ 说明实际运行时的路径串/比较一定与我的静态假设有出入，或者这条比较在运行时并非全串比较。**

我未能定案（只读，无原版断点）。**需要**：原版在 `0x450B94`（比较后 `test eax,eax`）下断，看 `String1` 与 `ctx+7245` 两个串、以及返回值；或真机进一次带 `#211` 的图后看 `ctx+744` 是否变 1。
**对结论的影响**：若 `ctx+744` 在原版永远为 0，则原版 code 4 也是死代码（「到达胜」永远不出，5 张图只能靠 code 1/6/7 收敛）——那「实现 code 4」就只是让我们的规则与原版**静态代码**一致，不改变任何可玩结局。若运行时其实能匹配（比如路径串被截断/比较口径不同），则 code 4 是活的，必须照 §1 实现。

---

## 5. 我们 `SlgScene` 的现状与缺口

| 项 | 现状 | 位置 |
|---|---|---|
| `#211` → `arrival_win: bool` | ✅ 已解析（但用 `parse_on_off`，只认 `ON`/`OFF`；原版是 `YES/ON/AND`） | `scene.rs:1562/1593` |
| `#212..#219` 名单 | ❌ **没有字段**。`StageRules` 只有 `protected`(222..229) 与 `target_mus`(202..209) | `scene.rs:1568-1571` |
| 单位坐标 | ✅ `M1Unit.pos: [f32;3]`（= 出生矩阵平移 `matrix[12..15]`，真数据） | `scene.rs:1521` |
| 「活着」 | `M1Unit.alive`（`hp>0`）。原版 `u+1192<=0` 是「未进死亡计时」，M1 的 `alive=false` 更早（HP 归零当帧） | `scene.rs:1505` |
| 到达几何（顶点/四边形/法线） | ❌ **完全没有**。`grep x_82/x_80/x_81 apps/desktop/src/modes/slg/*.rs` = 0 命中；SLG 运行时从不读 `#80/#82` | — |
| 网格解析能力 | ✅ `fmt-x` 已有：`parse_xof`（文本/二进制）、`extract_static_mesh`…；但 `extract_static_mesh` 会**三角化+逐角展开**，拿不到原始四边形索引表 → code 4 需要另写一个走 `XNode.values` 的小解析（Mesh 节点名 `Mesh_<stem>`、顶点、四边形） | `crates/fmt-x/src/xof.rs:77-136, 527` |
| `judge()` 顺序 | ✅ 6→7→1→2→3→(check_extra_codes)→5；`check_extra_codes` 里 code 2/3 有骨架、code 4 直接 `None`；整段在 `M1_ENABLE_EXTRA_CODES=false` 后面 | `scene.rs:4465-4551`, `11080` |
| 5 张图能否装载 | ❌ `M1_SUPPORTED_PAYLOADS = [0x0111, 0x0121]`；`start_with` 第一件事就 `!contains(payload)` → Err | `scene.rs:152, 1879` |
| MF/MO/LF | ❌ `if counts.mf+mo+lf > 0 → Err("M1 只支持纯 AW/EF 编制")`。mp04_1_1（MF=5）、mp07_1_1（MF=5, MO=1）直接撞；mp05_2_1 / mp09_1_2 / mp11_1_1 纯 AW/EF 可过这一条 | `scene.rs:1896` |
| 移动 | ❌ M1 单位不移动（只有 docs/254 的 MU101→MU201 `slg-real` 真实接近）；5 张图出生点全在区域外（§3） | — |

**判定**：`--debug slg --payload 0x0411/0x0521/0x0711/0x0912/0x1111` 现在都到不了 judge（第一关就 Err）；即使放开白名单，MF 两张会被拒、其余三张单位也永远在区域外（code 4 恒不触发）。**没有一条能在默认局构造出「靠 code 4 取胜」的路径** ⇒ 按任务书「若不能 → 不改代码，只写文档」执行。

---

## 6. 要落地 code 4 需要什么（下一轮清单，按依赖排序）

1. **名单**：`StageRules` 加 `arrival_mus: [String; 8]`，`from_table` 读 `#212..#219`（同 `target_mus` 的 `mu_slot`）；`describe()` 带上。顺手把 `#211` 的判定换成原版口径（`YES/ON/AND`）——只影响潜伏分歧，22 图无差。
2. **网格**：新函数（放 `slg` 或 `fmt-x`）：`parse_arrival_mesh(bytes) -> Option<ArrivalMesh { points: Vec<[f32;3]>, quads: Vec<[u16;4]>, normals: Vec<[f32;3]> }>`
   - 走 `fmt_x::parse_xof` 的 `XNode` 树，找 `kind=="Mesh"` 且 `name==Some("Mesh_"+stem)`（或按文件名后缀匹配）的节点；
   - 顶点 = `values` 的 float 列表按 3 分；四边形 = 面表里 `c==4` 的索引（按文件顺序，保 `[a,b,c,d]`）；
   - 面法线按 §2.3 的 `normalize(e2×e1)` 自己算（**别用文件里 MeshNormals 的面法线**，也不要用 `extract_static_mesh` 的三角化结果）。
   - 挂载点：`SlgScene::start_with` 里（`read(&stage.stage.x_82)`）；`#82` 为空/`NULL`/解析失败 → `None`，只记 note，不致命（与 M1 对可选资源的既有口径一致）。
3. **判定**：新 `fn check_arrival(&self) -> bool`，在 `judge()` 的 code 3 之后、code 5 之前调用：
   ```
   if !rules.arrival_win || self.arrival_mesh.is_none() { return false }
   for u in &self.units {                      // 原版是活链（全体单位）从 sub_43B940(...,4) 头开始；M1 用 units 全体
       if !u.alive { continue }                // u+1192<=0
       if !rules.arrival_mus.iter().any(|m| !m.is_empty() && u.mu_id.eq_ignore_ascii_case(m)) { continue }
       for k in 0..mesh.quads.len() {
           let mid = (P[a]+P[c]) * 0.5;
           let d = normalize(mid − u.pos);
           if dot(d, N[k]) <= 0.0 { return false }   // ★ 原版：任一 ≤0 → 整条放弃
       }
       return true;                            // v172
   }
   false
   ```
   - **独立开关**（建议 `const M1_ENABLE_CODE4_ARRIVAL: bool = false;`），**不要**动 `M1_ENABLE_EXTRA_CODES`（Round106 已定保持 false，别顺手打开 code 2/3）。
   - 注意 NaN/零向量：原版 `fcomp` + `test ah,0x41` 把无序也当「≤0 → 放弃」；Rust 用 `!(dot > 0.0)` 才是同口径。
   - `mid.y` 用 `(P[a].y+P[c].y)*0.5`、`u.pos.y` 照减（5 图法线 y=0，不影响结果，但公式要照抄）。
4. **验证（真正的难点）**：默认局要跑到 code=4，至少还要：
   - 把 `0x0521`（或 0x0912/0x1111，纯 AW/EF）加进 `M1_SUPPORTED_PAYLOADS`（会改变正常流程里这些 payload 的行为：原来 Err 留在 ADV，现在进 SLG —— 属玩法变更，要单独拍板）；**或**加一个 debug-only 入口（类似 `--cam-script m2realjudge`）直接起这 3 张图；
   - 一个「把某单位挪进区域」的手段：M1 不移动 ⇒ 要么只做 debug 夹具（直接写 `M1Unit.pos` 到区域内某点，如 (27250,0,27250)），要么等真实移动（大工程）。**没有这一步就只能写几何纯函数单测（拿 `hg05_2_1.x` 的真值当 golden：中心内点 → true；MU100 出生点 → false），跑不出 `--expect` 的 code=4。**
   - `--expect` 只接受 `advance|result|gameover|any`（`debug/slg.rs:834`），「code=4」只能从日志 `code=4` 看。

---

## 7. 实测 / 回归 / release

- **未改任何 `.rs`**（`git status` 干净；临时 `examples/dump_x_tmp.rs`、`examples/dump_stage_tmp.rs` 已删）。
- 只读数据核验（本轮新做的）：
  - `fmt-hub` 只读打开 `D:\ga\Dat`（12 个容器）→ `hg04_1_1.x … hg11_1_1.x` 5 个文件全部命中 `gadat002`（§3 表）；另取 `hk05_2_1.x / hy05_2_1.x / hk01_1_1.x` 对照网格名。
  - `fmt-slg::StageTable` 复核 5 张表的 `#80/#82` 原始字节（含 `.x`）与 `#200..#230`；AW/EF/MF/MO 计数与 `_tmp/survey-battle-mode/maps_summary.txt` 一致。
  - 几何/出生点复算脚本：`_tmp/code4/geom.py`、`_tmp/code4/inside_all.py`、`_tmp/code4/stage_dump.txt`（全部 gitignore）。
- 未跑 `cargo test -p desktop --bin desktop --offline`（无改动；基线 1846 passed / 10 ignored 应不变）。未跑 `check_slg_m2_beam.py` / `check_slg_hud.py` / `check_slg_gate.py`（无改动）。
- **release**：`target\release\desktop.exe` 仍为 **20:12:45 / 10,904,576 B / `394F9F32CCBD3261…`**（未重编）；`HEAD=959923f`。
- 台账漂移：无（docs/250 的 D7/U4 结论需按 §1.5 更正方向，但那是 docs/250 的内容，本文件只记录，不改它）。

---

## 8. 未证 / 限制

| # | 项 | 状态 |
|---:|---|---|
| C4-1 | §4 网格名比较（`Mesh_<basename>.x` vs 文件 `Mesh_<stem>`）到底是否失配 | **未证**。静态 asm 支持「失配」；但那样 case 9 会让所有带 `#80` 的关卡装载失败，与「游戏能进 SLG」矛盾。需原版断点 `0x450B94` / 真机看 `ctx+744` |
| C4-2 | 原版 code 4 在实际对局里是否真的能触发（依赖 C4-1） | **未证** |
| C4-3 | `sub_4A2A61` 的具体实现（`jmp [0x4e7304]` 的 3D 数学导入） | 未解析到函数体；但归一化不改变符号，谓词等价 `dot(mid−pos,N)>0`；零向量→NaN→按放弃（与 asm `jne` 一致） |
| C4-4 | `sub_43B940(ctx,&,4)` 链头是否覆盖 MF 单位（mp04_1_1/mp07_1_1 的到达名单是 MF） | **未证**（docs 只说是「玩家全单位链」；但 code 1 同链找 EF，故应是全体链）。若只含 AW，则 MF 到达名单永远匹配不到 |
| C4-5 | `ctx+7576` 槽在 `#212..#219` 全空时是否仍判（v172 不会置 1 ⇒ 不判胜） | 按 asm：空槽全跳过 → v172=0 → 不写。可当作已证 |
| C4-6 | `u+1192<=0` 与 `M1Unit.alive` 的时序差（HP 归零当帧 vs 原版死亡处理帧） | 已知近似；本轮不涉及实现 |

---

## 9. 一句话

**code 4 = 「#211 ON 且 #82 的 hg 网格已装载时，名单里的单位（活着）位于 x–z 凸多边形内（每条边 dot(归一化(边中点−单位位置), 内法线) > 0）→ 胜」**；数据源是 STAGE `#82` 的文本 `.x`（顶点/四边形/自算法线），不是缺数据。**但我们的 M1 默认局装不了这 5 张图、也没有几何与移动 ⇒ 本轮不改代码，只留取证与落地清单（§6）。** 另需先定 §4 的网格名存疑。
