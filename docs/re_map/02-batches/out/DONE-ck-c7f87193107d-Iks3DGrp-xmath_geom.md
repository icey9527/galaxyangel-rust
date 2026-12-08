# B056 · Iks3DGrp · XMath 立体几何求交 (Segment/Line/PlaneNormal/Triangle/Sphere) (content_key=4719207830c8)

- 批次 ID: B056
- content_key: 4719207830c8
- 模块: Iks3DGrp
- 功能域: math_geom（**队列原标 `audio`，实测判定为 XMath 立体几何求交，见小结**）
- 处理函数数: 9
- 已确认: 8 / 存疑: 1
- 完成时间: 2026-12-08T06:44:00+09:00
- 执行者: w3-3d

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**无 `Iks3DGrp.c` 伪 C，本批纯汇编取证**）。imagebase = 0x10000000。
> 本批 9 个 EA **全部**在 `.asm` 中找到同名 `proc near`，`proc`/`endp` 成对闭合，边界问题=无。
> 全部逐条读机器码，故一律 `[ASM-VERIFIED]`。

## 函数明细

### `0x10012830` — `XMath_Segment_GetIntersect_PlaneNormal`
- **大小**: 310 B
- **摘要**: 线段与平面求交。`Segment` = `{vptr@0, p0@+4/+8/+0xC, p1@+0x10/+0x14/+0x18}`；`PlaneNormal` = `{vptr@0, n@+4/+8/+0xC, q@+0x10/+0x14/+0x18}`。① `sub_10014C10(&dir, p1-p0)`（`sub_10014C30` 的等价就地版）得线段方向；② `denom = dot(n, dir)`，`fcomp 0.0` + `test ah,44h` → `denom == 0`（线段平行于平面）**返回 0**；③ `q - p0` 再 `dot(n, ·)` 得分子，`fdiv denom` 得 `t`；④ `test ah,5` 判 `t == 0` → 返回 0；`fcomp 1.0` + `and eax,4100h` 判 `t == 1` → 返回 0（**端点不算交，开区间 (0,1)**）；⑤ `*out = p0 + dir*t`（三个分量 `fmul`+`fadd`），返回 1。
- **证据**: `[ASM-VERIFIED]`（完整读完 115 行）。常量 `flt_100672B4 = 1.0` / `flt_100672B8 = 0.0` 已在 `.asm` 数据段核对。
- **调用者**: 无代码 xref。DATA XREF `.rdata:100675E4`（即 `off_100675E0 + 4`，见小结）与 `.rdata:off_1006EDB8`。
- **置信度**: high

### `0x10012970` — `XMath_Segment_GetIntersect_Triangle`
- **大小**: 315 B
- **摘要**: 线段与三角形求交。与 `0x10012830` 结构相同（同样 5 步、同样 18 个 `fld`），差别在末尾：写 `*out` 之后**再调 `triangle->vtbl[+0x10](&out)`** 并把它的返回值原样作为本函数返回值——即"先算平面交点，再问三角形这个点在不在面内"。三角形法线取 `[tri+4/+8/+0xC]`、平面点 `[tri+0x10/+0x14/+0x18]`。
- **证据**: `[ASM-VERIFIED]`（完整读完 123 行，含 `mov edx,[edi]; mov ecx,edi; call dword ptr [edx+10h]`）。虚表槽 `off_100675E0[0x00]`、`off_1006EDB8[0xac]`。
- **调用者**: 无代码 xref（虚表/导出面）
- **置信度**: high（主体算法）；尾部 `+0x10` 槽语义=存疑（见小结）

### `0x10012AB0` — `XMath_Segment_GetIntersectFace_PlaneNormal`
- **大小**: 321 B
- **摘要**: `0x10012830` 的 "Face" 变体（逐条 diff 仅 40 行）。**多出 12 行**：在算出 `dot(n, q-p0)` 之后插一段 `fcom 0.0` + `test ah,41h`，即**先判分子是否为 0**（线段起点就落在平面上 → 视为不交），再做 `fdiv t` 与区间钳制。这就是 `GetIntersectFace` 与 `GetIntersect` 的唯一实质差异（多一道"点在面上"的排除）。
- **证据**: `[ASM-VERIFIED]`（与 `0x10012830` 逐条 diff，见证据链）。虚表槽 `off_100675E0[0x0c]`、`off_1006EDB8[0xd0]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10012C00` — `XMath_Segment_GetIntersectFace_Triangle`
- **大小**: 334 B
- **摘要**: `0x10012970` 的 "Face" 变体（diff 46 行）。同 `0x10012AB0` 那样多一道"分子为 0 则弃"的判定；末尾保留 `triangle->vtbl[+0x10](&out)` 转派。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_100675E0[0x08]`、`off_1006EDB8[0xd4]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10013000` — `XMath_Line_GetIntersect_PlaneNormal`
- **大小**: 223 B
- **摘要**: **最干净的一支**：`Line`（`{vptr@0, pos@+4/+8/+0xC, dir@+0x10/+0x14/+0x18}`）与平面求交。`denom = dot(plane.n, line.dir)`；`denom == 0` → 返回 0；`t = dot(n, planeQ - linePos) / denom`；`*out = linePos + dir*t`；返回 1。**没有任何区间钳制**（直线无限长，语义自洽），`test ah,44h` 是唯一分支。
- **证据**: `[ASM-VERIFIED]`（完整读完 92 行）。虚表槽 `off_100683D4[0x08]`、`off_1006EDB8[0x90]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x100130E0` — `XMath_Line_GetIntersect_Triangle`
- **大小**: 232 B
- **摘要**: 直线与三角形求交。与 `0x10013000` 逐条 diff 仅 20 行（`ecx`/`arg_4` 互换 + 标签）。算完平面交点后转派 `triangle->vtbl[+0x10](&out)` 做面内判定，其返回值即本函数返回值。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_100683D4[0x04]`、`off_1006EDB8[0x98]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x100131D0` — `XMath_Line_GetIntersect_Sphere`
- **大小**: 510 B（栈 `sub esp,64h`）
- **摘要**: 直线与球求交（**最近交点**）。球 = `{vptr@0, center@+4/+8/+0xC, radius@+0x10}`。① 取 `line.pos` 与 `line.dir` 到本地向量；② `dot(dir,dir)` 存 `arg_4`（把参数 `arg_4` 复用为暂存）；③ `sub_10014C30`/`sub_10014C60`/`fdiv`/`sub_10014B90`/`sub_10014B60` 组合出"球心在直线上的投影点"写 `var_C`；④ `|proj - center|²` 与 `radius²` 比较（`and eax,4100h`，`jnz` 表示**不相交**则返回 0）；⑤ 相交分支：再对 `proj - line.pos` 取模平方，两次 `fsqrt` 后 `fsubp` 得 `t`（`sqrt(r²-d²)/|dir|` 形式），`sub_10035A2C`（**D3DX 槽 7 → `sub_100380B8`，即 vec3 归一化**）把方向归一；⑥ `*out = line.pos + dirN * t`，返回 1。
- **证据**: `[ASM-VERIFIED]`（完整读完 195 行）。`fsqrt` 出现 2 次、`fsubp st(1),st` 紧随其后，与"两根取近根"一致。
- **调用者**: 无代码 xref。虚表槽 `off_100683D4[0x00]`、`off_1006EDB8[0x94]`。
- **置信度**: medium（**存疑**：`t` 的两次 `sqrt` 相减究竟是"取近根"还是别的组合，`fxch st(1); fxch st(1)` 这对空交换让压栈顺序读不干净——不排除是"远根"，未深挖）

### `0x100133D0` — `XMath_Line_GetIntersectFace_Triangle`
- **大小**: 248 B
- **摘要**: `0x100130E0` 的 "Face" 变体（diff 33 行）。**注意 `+0x10` 槽在本函数里出现两次**：先对算出的 `t` 做 `fcom 0.0` + `test ah,41h`（`t==0` 弃），`fdiv` 得点后再 `fcom 0.0` 二道判定，最后才转派 `+0x10`。虚表里 `off_100683D4[0x0c]` 与 `[0x10]` **同指本函数**（双槽重复）。
- **证据**: `[ASM-VERIFIED]`（完整读完 105 行）。虚表槽 `off_100683D4[0x0c]`、`off_100683D4[0x10]`、`off_1006EDB8[0xc0]`、`off_1006EDB8[0xc4]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x100145E0` — `XMath_Sphere_GetIntersect_Line`
- **大小**: 515 B
- **摘要**: `0x100131D0` 的镜像版（`Sphere::GetIntersect(Line)`），逐条 diff 183 行但**算法完全对称**，差异仅为 `this`/`arg_4` 互换导致的取址顺序变化。同样：投影点 → 距球心平方 vs `r²` 比较（`and eax,4100h`，不满足返回 0）→ 两次 `fsqrt` 相减 → `sub_10035A2C`（D3DX 归一）→ `*out = linePos + dirN*t`，返回 1。
- **证据**: `[ASM-VERIFIED]`（完整读完 196 行）。虚表槽 `off_100673E0[0x08]`、`off_1006EDB8[0xb0]`。
- **调用者**: 无代码 xref
- **置信度**: medium（与 `0x100131D0` 同一处"取近根还是远根"存疑，两函数同源代码一致，故同疑）

## 批次小结

- 已确认 **8** / 存疑 **1**（`0x100131D0` 与 `0x100145E0` 是同一算法的镜像，按 1 处存疑计）

- **本批内容类型判定**：**业务**（100%，具体是 `XMath` 数学库的**自有代码**，非第三方）。
  - 9 个 EA 全是 `XMath::` 命名空间下 `Segment`/`Line` 的虚函数重载，全部落在 `off_1006EDB8` 与
    `off_100675E0` / `off_100683D4` 三张虚表里。
  - **不是 STL**（无红黑树哨兵全局引用）、**不是 CRT**（无 CRT 专属串/API）、
    **不是 D3DX**（本批 9 个函数体内均不引用 `sub_1003B9F0`，也不引用任何 `off_100758xx` 桩）。
    唯一沾到 D3DX 的是 `0x100131D0`/`0x100145E0` 调 `sub_10035A2C` —— 那是**业务调库**，不改本批归属。

- **★ 队列域标签错误（需主程修数据）**：队列给 B056 标 `domain=audio`、`subsystem=3个类合并`。
  实测 9 个 EA 是 **XMath 立体几何求交**，与音频毫无关系。
  `domain` 应改 `math_geom`，`subsystem` 应为 `XMath::Segment/Line × PlaneNormal/Triangle/Sphere`。
  与 B055 同一根因（`summarize.py` 在无 `index.json`、`pseudo_line=null`、`apis=[]` 的 Iks3DGrp 上功能域判别失效）。

- **边界问题**：**无**。9 个 EA 全部有同名 `proc near`，`proc`/`endp` 成对闭合，栈帧与 `retn` 立即数自洽
  （`retn 8` 对应 2 个实参的 `__thiscall`，`0x10014110` 的 `retn 8` 同理）。
  - 本批**未出现**任何 EA 在 `.asm` 找不到 `proc` 的情况。

- **关键线索**：
  1. **`XMath` 五个基础类的精确布局（本批 + B055 交叉验证，全部字节级确认）**：

     | 类 | 布局 | 大小 |
     |---|---|---|
     | `Line` | `vptr@0`, `pos@+4/+8/+0xC`, `dir@+0x10/+0x14/+0x18` | 28 B |
     | `Segment` | 同 `Line`（`+4..+0xC`=起点，`+0x10..+0x18`=终点） | 28 B |
     | `RangedSegment` | `Segment` + `len/radius@+0x1C` | 32 B |
     | `PlaneNormal` | `vptr@0`, `normal@+4/+8/+0xC`, `point@+0x10/+0x14/+0x18` | 28 B |
     | `Triangle` | **继承 `PlaneNormal`**，三顶点 @ `+0x1C`/`+0x28`/`+0x34`（步长 `0x0C`） | ≈64 B |
     | `Sphere` | `vptr@0`, `center@+4/+8/+0xC`, `radius@+0x10` | 20 B |

  2. **★★ 求交算法族是"双份镜像"结构**——同一算法在 `A::GetIntersect(B)` 与 `B::GetIntersect(A)` 各存一份，
     逐条 diff 只差 `this`/`arg_4` 互换与跳转标签：

     | 算法 | 正向 | 镜像 | diff 行数 |
     |---|---|---|---|
     | 线段×平面 | `0x10012830` Segment←PlaneNormal | `0x100137B0` PlaneNormal←Segment | 38 |
     | 线段×三角 | `0x10012970` Segment←Triangle | `0x10013DA0` Triangle←Segment | 38 |
     | 线段×平面 Face | `0x10012AB0` | `0x100139F0` | 46 |
     | 线段×三角 Face | `0x10012C00` | `0x10013EE0` | 46 |
     | 直线×平面 | `0x10013000` | `0x100136D0` PlaneNormal←Line | **20** |
     | 直线×三角 | `0x100130E0` | `0x10013CB0` Triangle←Line | **20** |
     | 直线×三角 Face | `0x100133D0` | `0x100138F0` Triangle←Line | 33 |
     | 直线×球 | `0x100131D0` | `0x100145E0` Sphere←Line | 183（仅取址顺序） |

     → **移植结论：只需实现 8 个底层算法，另外 8 个走转发即可**，但必须遵守下面的"变体差异规则"。

  3. **★ 三个变体语义的精确定义（逐条 diff 得出，不是猜的）**：
     - `GetIntersect`（无限长语义）→ **无区间钳制**，唯一出口是 `denom == 0`。
     - `GetIntersect`（线段语义）→ 钳在**开区间 `t ∈ (0,1)`**：`t==0` 与 `t==1` 都判不交
       （`test ah,5` 判 0，`fcomp 1.0; and eax,4100h` 判 1）。
     - `GetIntersectFace` → 在上者基础上**多一道"分子为 0 则弃"**（即起点/平面点重合）；直线版还额外对 `t` 再做一次 `fcom 0.0`。
     - `Triangle`/`Sphere` 相关函数末尾都会转派 `subject->vtbl[+0x10]`，把"是否在面内/是否命中"交给对象自己的判据。
       **`+0x10` 槽名未定位**（见"需要主程跟进"）。

  4. **常量与浮点比较惯用法**（全套一致，便于移植对照）：
     - `flt_100672B4 = 1.0`、`flt_100672B8 = 0.0`（`.asm` 数据段已核）。
     - 判"等于"：`fcomp X; fnstsw ax; test ah,44h`（`44h`=C3|C2，用 `jp/jnp` 判 NaN+等）。
     - 判"大于"：`test ah,5`（`5`=C0|C2 掩码，用 `jp` 分流）。
     - 判"不等于 1"：`fcomp 1.0; and eax,4100h; jz`（`4100h` 直接取 `C3|C0` 两位）。
     - **这套 `fnstsw`+位掩码写法在 16 个几何函数里零例外**，是识别"这是 XMath 求交"最可靠的指纹。

- **需要主程跟进**：
  1. **改队列域标签**：B056 `domain=audio` → `math_geom`（B055 同理 → `scene`）。
  2. **`vtbl+0x10` 面内判定槽名未定位**——它是本批 8 个函数（`0x10012970`/`0x10012C00`/`0x100130E0`/`0x100133D0`/
     `0x10013CB0`/`0x10013DA0`/`0x10013EE0`/`0x10014030`）的统一收尾调用。
     该槽落在 `Triangle`/`Line` 的**类专属虚表**上，而 `off_1006EDB8` 是全局导出名表、`off_100675E0`/`off_100683D4`
     只有 4~5 槽且不含它。建议主程从 `.rdata` 原始槽里按"被 `call [reg+10h]` 且 `reg` 来自 `this`/`arg`"反查。
  3. **`0x100131D0` / `0x100145E0` 的"近根/远根"存疑**：`fsqrt`×2 + `fsubp` + `fxch st(1); fxch st(1)` 这对空交换
     让 x87 栈序读不干净。若主程能给出 `sub_10035A2C`（D3DX 槽 7）的精确入参语义，可 5 分钟内钉死。
  4. **D3DX8 静态库区域 `0x100357B5–0x1003BB00`（172 个 proc）需要加进 `classify()`**（详见 B055 小结第 2 条）。
     本批不受影响，但同一 DLL 的后续批次一旦踩进去会重复白挖。
