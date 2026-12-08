# Iks3DGrp — 函数摘要（Stage 1-A 基线）

> 自动生成：每个函数一句话。`certain`=有符号名可直接读，`evidence`=有字符串/虚表线索，`opaque`=待 Stage 1-B 深挖。

## 置信度分布

| 置信度 | 数量 |
|---|---:|
| `library` | 960 |
| `verified` | 822 |
| `thunk` | 37 |
| `evidence` | 43 |
| `opaque` | 1 |

## 函数摘要

| VA | 大小 | 现名 | 摘要 | 置信 |
|---|---:|---|---|---|
| `0x10001150` | 663 | `sub_10001150` | [库] CRT/STL 运行库代码（663B） | library |
| `0x100013F0` | 210 | `sub_100013F0` | [库] CRT/STL 运行库代码（210B） | library |
| `0x100014D0` | 163 | `sub_100014D0` | [库] CRT/STL 运行库代码（163B） | library |
| `0x10001580` | 26 | `_DllMain@12` | [库] CRT/STL 运行库代码（26B） | library |
| `0x100015A0` | 61 | `sub_100015A0` | [库] CRT/STL 运行库代码（61B） | library |
| `0x100015E0` | 84 | `sub_100015E0` | [库] CRT/STL 运行库代码（84B） | library |
| `0x10001640` | 63 | `sub_10001640` | [库] CRT/STL 运行库代码（63B） | library |
| `0x10001680` | 87 | `sub_10001680` | [库] CRT/STL 运行库代码（87B） | library |
| `0x100016E0` | 66 | `sub_100016E0` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10001730` | 90 | `sub_10001730` | [库] CRT/STL 运行库代码（90B） | library |
| `0x10001790` | 66 | `sub_10001790` | [库] CRT/STL 运行库代码（66B） | library |
| `0x100017E0` | 90 | `sub_100017E0` | [库] CRT/STL 运行库代码（90B） | library |
| `0x10001840` | 66 | `sub_10001840` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10001890` | 90 | `sub_10001890` | [库] CRT/STL 运行库代码（90B） | library |
| `0x100018F0` | 66 | `sub_100018F0` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10001940` | 90 | `sub_10001940` | [库] CRT/STL 运行库代码（90B） | library |
| `0x100019A0` | 66 | `sub_100019A0` | [库] CRT/STL 运行库代码（66B） | library |
| `0x100019F0` | 90 | `sub_100019F0` | [库] CRT/STL 运行库代码（90B） | library |
| `0x10001A50` | 66 | `sub_10001A50` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10001AA0` | 88 | `sub_10001AA0` | [库] CRT/STL 运行库代码（88B） | library |
| `0x10001B00` | 66 | `sub_10001B00` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10001B50` | 90 | `sub_10001B50` | [库] CRT/STL 运行库代码（90B） | library |
| `0x10001DF0` | 3 | `?GetDevice@CMObjMgr@@QAEPAUIDirect3DDevice8@@XZ` | `return *(IDirect3DDevice8**)this;` —— **`CMObjMgr+0x00` 就是设备指针。** | verified |
| `0x10001E00` | 4 | `?GetDCMgr@CMObjMgr@@QAEPAVCDCMgr@@XZ` | `return *(CDCMgr**)(this + 4);` —— **`CMObjMgr+0x04` = `CDCMgr*`。** | verified |
| `0x10001E10` | 4 | `?GetTexMgr@CMObjMgr@@QAEPAVCMTexMgr@@XZ` | `return *(CMTexMgr**)(this + 8);` —— **`CMObjMgr+0x08` = `CMTexMgr*`。** | verified |
| `0x10001E20` | 22 | `??4CMObjMgr@@QAEAAV0@ABV0@@Z` | 编译器生成的成员级拷贝：`rep movsd` 复制 **5 个 dword（20 B）**。 | verified |
| `0x10001E40` | 4 | `?GetObjMgr@CMScene@@QAEAAVCMObjMgr@@XZ` | `return *(CMObjMgr**)(this + 0x0C);` 按引用语义 —— | verified |
| `0x10001E50` | 4 | `?GetNearClip@CMScene@@QBEMXZ` | `return *(float*)(this + 0x20);` —— **`CMScene+0x20` = 近裁剪面。** | verified |
| `0x10001E60` | 4 | `?GetFarClip@CMScene@@QBEMXZ` | `return *(float*)(this + 0x24);` —— **`CMScene+0x24` = 远裁剪面。** | verified |
| `0x10001E70` | 22 | `??4CFlare@@QAEAAV0@ABV0@@Z` | 同上，`rep movsd` 复制 **0x10 个 dword（64 B）**。 | verified |
| `0x10001E90` | 29 | `sub_10001E90` | 调基类 ctor 传入 id=1，装 `off_100671C4` 虚表，存特征值。｜**置信度**: high | verified |
| `0x10001ED0` | 32 | `sub_10001ED0` | 一次性注册 `nullsub_5`。｜**置信度**: high（CRT 桩） | verified |
| `0x10001EF0` | 29 | `sub_10001EF0` | id=3 的 facet，特征值是 1 字节。｜**置信度**: high | verified |
| `0x10001F30` | 53 | `sub_10001F30` | 比较两个 facet：先各调 `sub_10002250` 取 id，id 不等即 false； | verified |
| `0x10001F70` | 32 | `sub_10001F70` | 同上。｜**置信度**: high（CRT 桩） | verified |
| `0x10001F90` | 18 | `sub_10001F90` | ★ 抽象基类 ctor：`[+0]` = `off_100671D4`（**只有 `__purecall` 的纯虚表**），`[+4]` = id。 | verified |
| `0x10001FB0` | 29 | `sub_10001FB0` | 派生 facet，vtable `off_100671DC` → `loc_10001FD0`（转发到 `0x10007B80`）。｜**置信度**: high | verified |
| `0x10001FF0` | 32 | `sub_10001FF0` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10002010` | 29 | `sub_10002010` | 派生 facet。｜**置信度**: high | verified |
| `0x10002050` | 32 | `sub_10002050` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10002070` | 322 | `sub_10002070` | ★ VC6 `locale::_Init` 的完整形态：6 次 `operator new` + 6 个 facet 构造 + | verified |
| `0x100021C0` | 61 | `sub_100021C0` | 释放 `+0..+0x14` 6 个指针字段。｜**调用者**: 5 处 ｜**置信度**: high | verified |
| `0x10002200` | 24 | `sub_10002200` | 把三个不同的 facet 指针分别写进 `+0`/`+4`/`+8`。｜**调用者**: 均为 `0x10007600`｜**置信度**: high | verified |
| `0x10002220` | 3 | `sub_10002220` | [跳板] 转发到目标函数（3B） | thunk |
| `0x10002230` | 25 | `sub_10002230` | **格式查询转发**：`sub_10002500(arg)` 求值后转发给 `this+0x04` 的 `sub_100024F0`。 | verified |
| `0x10002250` | 4 | `sub_10002250` | [跳板] 转发到目标函数（4B） | thunk |
| `0x10002260` | 25 | `sub_10002260` | 同上，但转发给 **`this+0x08`**。 | verified |
| `0x10002280` | 25 | `sub_10002280` | 同上三个槽位的字节版。｜**置信度**: high | verified |
| `0x100022A0` | 4 | `sub_100022A0` | [跳板] 转发到目标函数（4B） | thunk |
| `0x100022B0` | 25 | `sub_100022B0` | **布尔查询转发**：`sub_100025C0(arg)` 求值后转发给 `this+0x10` 的 `sub_100025B0`。 | verified |
| `0x100022D0` | 4 | `sub_100022D0` | [跳板] 转发到目标函数（4B） | thunk |
| `0x100022E0` | 25 | `sub_100022E0` | 同上，但转发给 **`this+0x14`**。 | verified |
| `0x10002300` | 4 | `?GetProjection@CMScene@@QAEABVMatrix@XMath@@XZ` | `return *(XMath::Matrix**)(this + 0x14);` | verified |
| `0x10002310` | 290 | `sub_10002310` | ★ 对 6 个 facet 槽分别调 `sub_10002500`(取) + `sub_100024F0`(设) + 外部处理函数， | verified |
| `0x10002440` | 67 | `sub_10002440` | 对 6 个槽写 0（长/字节各 3 个）。｜**调用者**: `0x100076E0`｜**置信度**: high | verified |
| `0x10002490` | 32 | `sub_10002490` | [库] CRT/STL 运行库代码（32B） | library |
| `0x100024B0` | 29 | `sub_100024B0` | id=4 的 facet。｜**置信度**: high | verified |
| `0x100024F0` | 10 | `sub_100024F0` | dword 槽赋值。｜**调用者**: 7 处｜**置信度**: high | verified |
| `0x10002500` | 4 | `sub_10002500` | [跳板] 转发到目标函数（4B） | thunk |
| `0x10002510` | 53 | `sub_10002510` | 与上一条**逐字节同构**，唯一区别是 `[+8]` 按 **dword** 比较。 | verified |
| `0x10002550` | 32 | `sub_10002550` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10002570` | 29 | `sub_10002570` | 见上文。`push 5` 调基类构造 `sub_10001F90`； | verified |
| `0x100025B0` | 10 | `sub_100025B0` | **字节**槽赋值（注意是 `[ecx+8]` 而非 `[ecx]`）。｜**调用者**: 8 处｜**置信度**: high | verified |
| `0x100025C0` | 4 | `sub_100025C0` | [跳板] 转发到目标函数（4B） | thunk |
| `0x100025D0` | 32 | `sub_100025D0` | [库] CRT/STL 运行库代码（32B） | library |
| `0x100025F0` | 41 | `sub_100025F0` | ★ `[+8]=特征值`、`[+4]=0`、`[+0]=off_100671FC`（**含 `??_Gfacet@locale@std` 的 vtable**）， | verified |
| `0x10002620` | 32 | `??_Gfacet@locale@std@@UAEPAXI@Z` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10002640` | 7 | `sub_10002640` | [跳板] 转发到目标函数（7B） | thunk |
| `0x10002650` | 56 | `sub_10002650` | `repne scasb` 求字符串长度（上限 `0x3F`），再把最多 63 字节 + 结尾复制到 `this+0x1C`。 | verified |
| `0x10002690` | 32 | `sub_10002690` | 把 4×4 矩阵的前 16 字节（4 个 dword）复制到 `this+0x0C`。 | verified |
| `0x100026B0` | 6 | `sub_100026B0` | **`E_NOTIMPL` 空桩**（0 参数）。 | verified |
| `0x100026C0` | 8 | `sub_100026C0` | **`E_NOTIMPL` 空桩**（2 参数，`retn 8`）。 | verified |
| `0x100026D0` | 3 | `sub_100026D0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x100026E0` | 51 | `sub_100026E0` | 虚表槽 off_100671FC[0x24]；无内部调用者（入口/回调/导出） | evidence |
| `0x10002720` | 5 | `sub_10002720` | [跳板] 转发到目标函数（5B） | thunk |
| `0x10002730` | 8 | `sub_10002730` | **`E_NOTIMPL` 空桩**（3 参数，`retn 0Ch`）。 | verified |
| `0x10002740` | 32 | `sub_10002740` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10002760` | 345 | `sub_10002760` | ★ `CMObjMgr` 的 map 清理核心：先 `0x100028F0`，再遍历 `+0x34` 的 map | verified |
| `0x100028C0` | 40 | `sub_100028C0` | `[+0]` 为空时装设备指针并 `vtable+4`（AddRef）；`[+0x44]` 为空时装第二参数。 | verified |
| `0x100028F0` | 405 | `sub_100028F0` | 遍历 `+0x34` map 的每个节点，取 `[node+0x1C]` 句柄，若有效则调该模型的 | verified |
| `0x10002A90` | 177 | `sub_10002A90` | 设备恢复：若 `[+0]` 空则装设备 + AddRef；然后遍历 `+0x34` map 的每个节点， | verified |
| `0x10002B50` | 160 | `sub_10002B50` | `0x10002A90` 的**镜像**：设备失效时遍历 map，对每个模型的句柄调 `vtable+0x0C`（Release）。 | verified |
| `0x10002BF0` | 659 | `sub_10002BF0` | ★ 场景加载主入口：建 `CMScene` 壳 → 用 D3DX 动画集 | verified |
| `0x10002E90` | 552 | `sub_10002E90` | `0x10002BF0` 的姊妹函数：同样 Uuid 建键 + map 插入 + 句柄解析， | verified |
| `0x100030C0` | 619 | `sub_100030C0` | ★ 本批业务核心：先用 `UuidCompare` 把**两个 Uuid 按序比较**后选较小的那个作为 map 键 | verified |
| `0x10003330` | 88 | `sub_10003330` | 标准句柄解析（`sar 2` + 世代数组），有效则调 `vtable+0x34` 带 2 参数； | verified |
| `0x10003390` | 93 | `sub_10003390` | 同 `0x10003330` 但调 `vtable+0x30`；无效返回 E_FAIL。 | verified |
| `0x100033F0` | 90 | `sub_100033F0` | 见上文。句柄校验（`and 0FFFFh`）→ **`this+0x08`=ptrs begin、 | verified |
| `0x10003450` | 75 | `sub_10003450` | `0x100033F0` 的同族但**只有 1 个参数** —— 纯读取版。 | verified |
| `0x100034A0` | 77 | `sub_100034A0` | ★★ **Handle 校验（引用计数版）**——B81 的 16/16 方案完整闭环： | verified |
| `0x100034F0` | 110 | `sub_100034F0` | **句柄→对象解析**（哈希/索引表查找）。汇编逻辑完整可读： | verified |
| `0x10003560` | 43 | `sub_10003560` | 2 参数操作，含 `nz`/`z` 两类条件跳转（即"非零/为零"双向分支），无外部调用。 | verified |
| `0x10003590` | 3 | `nullsub_1` | [跳板] 转发到目标函数（3B） | thunk |
| `0x100035A0` | 14 | `sub_100035A0` | `eax = [ecx+4]; ecx = [eax]; [arg_0] = ecx;` —— | verified |
| `0x100035B0` | 780 | `sub_100035B0` | 对象增改主流程。8 个下游调用（`sub_1001A9B0`/`sub_10017A60`/`0x10004140`×2/ | verified |
| `0x100038C0` | 1030 | `sub_100038C0` | **带 `std::_Lockit` 临界区的对象移除**：4 个下游含 | verified |
| `0x10003CD0` | 275 | `sub_10003CD0` | 无外部调用，纯内联计算，引用 `dword_10079128`，含 `ge`/`l` 有符号比较。 | verified |
| `0x10003DF0` | 67 | `sub_10003DF0` | 无参数无返回值的清理/置空操作，引用 `dword_10079128`。 | verified |
| `0x10003E40` | 59 | `sub_10003E40` | [库] CRT/STL 运行库代码（59B） | library |
| `0x10003E80` | 693 | `sub_10003E80` | 4 参数设置操作，调 `sub_100013F0`（释放旧值？）与 `sub_10017A60`， | verified |
| `0x10004140` | 82 | `sub_10004140` | 单参 getter，引用 `dword_10079128`。被 `0x100035B0` **调用两次**。 | verified |
| `0x100041A0` | 25 | `sub_100041A0` | 无参清理，引用 `dword_10079128`，无外部调用。 | verified |
| `0x100041C0` | 86 | `sub_100041C0` | 单参 getter，引用 `dword_10079128`。被 `0x100035B0` **调用两次**。 | verified |
| `0x10004220` | 86 | `sub_10004220` | 2 参数 setter，引用 `dword_10079128`。 | verified |
| `0x10004280` | 142 | `sub_10004280` | 单参，含 `ge` 有符号比较与 `mp` 组合条件，引用 `dword_10079128`。 | verified |
| `0x10004310` | 81 | `sub_10004310` | 无参复位，引用 `dword_10079128`。被 `0x100035B0` 调用（在增改流程里做复位）。 | verified |
| `0x10004370` | 33 | `sub_10004370` | 无参查找，无全局引用、无外部调用（纯 `this` 内计算）。 | verified |
| `0x100043A0` | 17 | `sub_100043A0` | **空指针保护的单 DWORD 拷贝** `if (dst) *dst = *src;`。 | verified |
| `0x100043C0` | 48 | `sub_100043C0` | 单参，常量 **`0xFFFFFFFC`**（= `~3`，**4 字节对齐掩码**）。典型的 | verified |
| `0x100043F0` | 50 | `sub_100043F0` | 单参，引用 **`dword_10079180`**（与本批主全局 `dword_10079128` **不同**）， | verified |
| `0x10004430` | 32 | `sub_10004430` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10004450` | 228 | `sub_10004450` | **对象销毁总入口**（本批调用最密的函数，9 个调用）： | verified |
| `0x10004540` | 48 | `sub_10004540` | **构造函数**：vtable **`off_10067234`**，`+0x74/+0x78/+0x7C/+0x80/+0x84` 全清 0。 | verified |
| `0x10004570` | 30 | `sub_10004570` | 析构链：`call sub_10004590`（成员析构）→ `call sub_100014D0`（**`operator delete`**）。 | verified |
| `0x10004590` | 11 | `sub_10004590` | **`mov [ecx], offset off_10067234` 后 `jmp sub_10002640`** —— | verified |
| `0x100045A0` | 3 | `sub_100045A0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x100045B0` | 124 | `sub_100045B0` | 释放 `CFlare` 持有的 GPU 资源。调 `sub_10019BA0`、`sub_100014D0`×2，虚槽 `+8`（`Release`）；字段 `+0x74`/`+0x78`/`+0x7C`/`+0x80`（**4 个连续 dword = 资源句柄组**）与 `+0x44`。 | verified |
| `0x10004630` | 498 | `sub_10004630` | **`CFlare` 的贴图加载。** 用 **`wsprintfA`** 拼路径（格式串 **`"%s%s"`** = 目录 + 文件名），调 `sub_100013F0`（**`operator new`**）×2、`sub_10019960`、`sub_1002B255`，虚槽 `+0x0C`/`+0x64`；字段 `+0x74`..`+0x84`（资源句柄链）。 | verified |
| `0x10004830` | 69 | `sub_10004830` | 绑定额外资源：调 `sub_1002CF0A`；虚槽 `+0x14`/`+0x18`/`+0x38`/`+0x3C` 四连（典型的 `GetXXX`/`SetXXX` 对）；字段 `+0x74`/`+0x68`/`+0x5C`。 | verified |
| `0x10004880` | 132 | `sub_10004880` | 调 `sub_10019B30`；虚槽 `+0x94`/`+0xA8`（**两个高位槽 → 派生类虚表**）；字段 `+0x94`×2/`+0x78`/`+0x7C`/`+0x80`/`+0x74`。 | verified |
| `0x10004910` | 145 | `sub_10004910` | **`CFlare` 的透明度/强度计算，含 XMath 浮点比较指纹。** 调 `sub_10035766`（**D3DX 数学**）；体内 **`fld`×3 + `fnstsw ax`** —— 正是 SKILL 记的 XMath 浮点指纹（`fnstsw ax` + `test ah,44h`/`ah,5`/`and eax,4100h`）。 | verified |
| `0x100049B0` | 15 | `sub_100049B0` | 单条虚调用 `call [ecx+0x14]` 后返回 —— `GetXxx()` 访问器。 | verified |
| `0x100049C0` | 71 | `sub_100049C0` | 渲染：虚槽 `+0x34`（×2，典型的 `DrawPrimitive`/`SetStreamSource`）+ `+8`；字段 `+0x74`。 | verified |
| `0x10004A10` | 32 | `sub_10004A10` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10004A30` | 7 | `sub_10004A30` | 4 行：读 `+0x84` 后返回 —— **纯访问器**。 | verified |
| `0x10004A40` | 68 | `sub_10004A40` | **构造函数**：`+0x78` 初始 **`0x144`(324)**，`+0x80` 存参数字节，vtable **`off_1006726C`**。 | verified |
| `0x10004AB0` | 52 | `sub_10004AB0` | **析构型入口**：`mov [esi], offset off_1006726C`（换回本类 vtable）→ | verified |
| `0x10004AF0` | 106 | `sub_10004AF0` | 设备/DC 管理器析构：`push [esp+8]` 起手，逐字段释放。 | verified |
| `0x10004B60` | 460 | `sub_10004B60` | 从内层对象 `[this+8]+0x44` 取资源句柄存到 `this+0x74`。 | verified |
| `0x10004D30` | 200 | `sub_10004D30` | 调 `sub_100013F0`/`sub_100014D0` 配对 + 虚调用；字段成组释放。 | verified |
| `0x10004E00` | 5 | `sub_10004E00` | [跳板] 转发到目标函数（5B） | thunk |
| `0x10004E10` | 2566 | `sub_10004E10` | **对象打开 + 解析主函数。** 内含大量字符串比较与 `wsprintfA` 拼名，逐段读文件头/分块。是 `CMObjMgr::OpenMObj`（`0x10008320`，1069 B，**带符号名**）的配套/展开版。 | verified |
| `0x10005820` | 739 | `sub_10005820` | 3 参数，2 个下游（`sub_100013F0`、`sub_100014D0`）， | verified |
| `0x10005B10` | 32 | `sub_10005B10` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10005B30` | 73 | `sub_10005B30` | 单参转发到 `sub_10007360`，引用 `off_100672C0`。 | verified |
| `0x10005BA0` | 229 | `sub_10005BA0` | **同时引用 `off_100672C0` 与 `off_10067350` 两张 vtable**， | verified |
| `0x10005C90` | 1961 | `sub_10005C90` | **★★★ 材质/动画脚本解析器 —— 本批最有价值的业务函数。** | verified |
| `0x10006440` | 28 | `sub_10006440` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10006460` | 621 | `sub_10006460` | **本批调用最多样化的函数（10 个调用）**： | verified |
| `0x100066D0` | 134 | `sub_100066D0` | 取包围球：字段 `+0xA0`×5（**包围球圆心 3 float + 半径**）、`+0x0CC`×2/`+0x98`/`+0x94`/`+0x88`/`+0x8C`/`+0x90`/`+0x0C0`..`+0x0C8`；**`fld`×1 + `fmul`×2 + `fnstsw ax`**（XMath 比较指纹）。 | verified |
| `0x10006760` | 382 | `sub_10006760` | 调 `sub_10002310`、`sub_100069F0`、`sub_10003390`、**`_atexit`**（注册清理）；虚槽 `+0x0FC`；字段 `+0x0A2`/`+0x0A8`/`+0x0E8`/`+0x0E4`/`+0x0C0`/`+0x0D0`。 | verified |
| `0x100068E0` | 1 | `nullsub_6` | [跳板] 转发到目标函数（1B） | thunk |
| `0x100068F0` | 21 | `sub_100068F0` | 调 `sub_100030C0`；字段 `+0x0D0`。 | verified |
| `0x10006910` | 221 | `sub_10006910` | **法线/长度重算，浮点指纹完整。** 调 `sub_100033F0`；**`fld`×10 / `fmul`×6 / `fadd`×3 / `fsub`×3 / `fsqrt`×1** —— 一个完整的向量归一化（平方和 + 开方 + 三次除法式乘法）。字段 `+0x8`×5/`+0x4`×5/`+0x0D0`/`+0x50`/`+0x5C`/`+0x6C`/`+0x78`。 | verified |
| `0x100069F0` | 150 | `sub_100069F0` | **本批唯一有 x87 浮点运算的函数（5 条 FPU 指令）**， | verified |
| `0x10006A90` | 19 | `sub_10006A90` | `fld [+0x0E8]` + `fadd` → 返回 float。字段 `+0x0E8`×2。 | verified |
| `0x10006AB0` | 64 | `sub_10006AB0` | 字段 `+0x0E8`×2/`+0x0A0`×2/`+0x0E4`（与上条同一组近/远裁剪面字段）。 | verified |
| `0x10006AF0` | 33 | `sub_10006AF0` | 无参无外部调用，仅 `nz` 一种条件跳转（简单条件置位）。 | verified |
| `0x10006B20` | 33 | `sub_10006B20` | [库] CRT/STL 运行库代码（33B） | library |
| `0x10006B50` | 56 | `sub_10006B50` | 转发 `sub_10006F50`。 | verified |
| `0x10006B90` | 3 | `nullsub_4` | [跳板] 转发到目标函数（3B） | thunk |
| `0x10006BA0` | 41 | `sub_10006BA0` | 同样转发 `sub_10006F50`，与 `0x10006B50` 是一对（`be` 条件跳转不同）。 | verified |
| `0x10006BD0` | 423 | `sub_10006BD0` | 5 个下游：`0x10007000`、`sub_100014D0`、`sub_10011DB0`、`sub_100013F0`、 | verified |
| `0x10006D80` | 452 | `sub_10006D80` | **与 `0x10006BD0` 完全同构**：同 5 个下游 | verified |
| `0x10006F50` | 161 | `sub_10006F50` | 1 个下游 `sub_100013F0`，常量 `0xFFFFFFFF`，含 `ge`/`mp` 比较。 | verified |
| `0x10007000` | 23 | `sub_10007000` | **`if (!dst) return; [dst] = [src]; [dst+4] = [src+4];`** —— | verified |
| `0x10007020` | 426 | `sub_10007020` | 4 个下游（`0x10007000`、`sub_100014D0`、`sub_100013F0`、`sub_10012390`）， | verified |
| `0x100071D0` | 32 | `sub_100071D0` | [库] CRT/STL 运行库代码（32B） | library |
| `0x100071F0` | 1 | `nullsub_5` | [跳板] 转发到目标函数（1B） | thunk |
| `0x10007200` | 17 | `sub_10007200` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10007220` | 8 | `sub_10007220` | 5 行访问器，无字段偏移（纯 `mov eax,[ecx+X]` 后 `retn`）。**太短，未能确定具体字段。** | verified |
| `0x10007230` | 8 | `sub_10007230` | 极小桩函数；虚表槽 off_100672C0[0x24]；无内部调用者（入口/回调/导出） | evidence |
| `0x10007240` | 8 | `sub_10007240` | 极小桩函数；虚表槽 off_100672C0[0x40]；无内部调用者（入口/回调/导出） | evidence |
| `0x10007250` | 37 | `sub_10007250` | 三字段（`+4`/`+8`/`+0xC`）各读两次后写回 —— **12 字节（3 个 float/指针）结构的三元组拷贝**。 | verified |
| `0x10007280` | 37 | `sub_10007280` | 与 `0x10007250` **二进制同构**（同一组 `+4`/`+8`/`+0xC` 偏移）—— 同一模板的第二个实例。 | verified |
| `0x100072B0` | 15 | `sub_100072B0` | 读 `+0x9C` 返回。 | verified |
| `0x100072C0` | 11 | `sub_100072C0` | `fld [+0x9C]` 后 `fstp` 回写 —— 浮点 setter。 | verified |
| `0x100072D0` | 8 | `sub_100072D0` | 极小桩函数；虚表槽 off_100672C0[0x68]；无内部调用者（入口/回调/导出） | evidence |
| `0x100072E0` | 5 | `sub_100072E0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x100072F0` | 5 | `sub_100072F0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x10007320` | 22 | `sub_10007320` | ★ **静态对象初始化 + `atexit` 注册** —— 对全局对象 `dword_100791CC` 调构造， | verified |
| `0x10007340` | 31 | `sub_10007340` | [库] CRT/STL 运行库代码（31B） | library |
| `0x10007360` | 266 | `sub_10007360` | ★ **`CMScene` 类构造** —— 写两个**成员对象的 vtable**（`off_100673F4` 在 `+0x4C`、 | verified |
| `0x10007470` | 21 | `sub_10007470` | 读 `+0xC` 字段后返回。 | verified |
| `0x10007490` | 162 | `sub_10007490` | **调 3 个 XMath `Box` 方法**（`sub_100370FE`/`sub_10036BFC`/`sub_1003632F`，均在 `0x10036xxx` 的 XMath 区）；**`fld`×6** 做 6 个面的坐标搬运；字段 `+4`×3/`+8`×3。 | verified |
| `0x10007540` | 84 | `sub_10007540` | 调 `sub_10034A93`（XMath）；字段 `+4`×3/`+8`×2/`+0x5C`。 | verified |
| `0x100075A0` | 84 | `sub_100075A0` | `0x10007540` 的对偶，调 `sub_100349BC`（XMath）；同一组 `+4`/`+8` 偏移。 | verified |
| `0x10007600` | 215 | `sub_10007600` | ★ **对象状态快照/拷贝** —— 把 `+0x50`、`+0x5C`、`+0x6C` 三组 **各 3 个 DWORD（12 字节）** | verified |
| `0x100076E0` | 453 | `sub_100076E0` | ★★★ **渲染状态批量初始化** —— 连续 12 次调 `SetRenderState`（`vt+0xC8`） | verified |
| `0x100078B0` | 716 | `sub_100078B0` | ★ 按 `sub_10002500` 返回的模式值大分派，各分支调 **`vt+0xC8`（`SetRenderState`）** | verified |
| `0x10007B80` | 37 | `sub_10007B80` | ★ **`SetRenderState(22, dword_10071160[mode])`** —— **`0x16`(22) = `D3DRS_DESTBLEND`**； | verified |
| `0x10007BB0` | 37 | `sub_10007BB0` | ★ **`SetRenderState(9, dword_10071170[mode])`**。 | verified |
| `0x10007BE0` | 39 | `sub_10007BE0` | ★ **`SetRenderState(137, 布尔)`** —— **`0x89`(137) = `D3DRS_ZWRITEENABLE`**。 | verified |
| `0x10007C10` | 36 | `sub_10007C10` | ★ **`SetRenderState(29, 布尔)`** —— **`0x1D`(29) = `D3DRS_ZENABLE`**。 | verified |
| `0x10007C40` | 36 | `sub_10007C40` | **`SetRenderState(7, 布尔)`**（`0x07`，枚举语义按 `vt+0xC8` 推定）。 | verified |
| `0x10007C70` | 32 | `sub_10007C70` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10007C90` | 99 | `sub_10007C90` | `??0CMObjMgr@@QAE@XZ` 的前置 helper（分配子对象/初始化链表哨兵）。 | verified |
| `0x10007D00` | 65 | `sub_10007D00` | ★ **点是否在球内**。用 x87 手工算 `(p-c)·(p-c) <= r²`， | verified |
| `0x10007D50` | 447 | `??0CMObjMgr@@QAE@XZ` | **★★★ `CMObjMgr` 构造函数，有完整 MSVC 符号名 —— 本批最硬的身份证据。** | verified |
| `0x10007F10` | 166 | `??1CMObjMgr@@QAE@XZ` | **★★★ `CMObjMgr` 析构函数，有完整 MSVC 符号名。** | verified |
| `0x10007FC0` | 52 | `?Init@CMObjMgr@@QAEHPAUIDirect3DDevice8@@@Z` | **★★ `CMObjMgr::Init`** —— 幂等保护 + 三件事按序： | verified |
| `0x10008000` | 256 | `?Release@CMObjMgr@@QAEHXZ` | `CMObjMgr` 析构/释放主流程：遍历对象链表对每个节点先 `call [vtbl+4]` 再 `push 1; call [vtbl+0]`（释放+引用计数），逐个摘链并 `sub_100014D0`（free）；再对 3 个嵌入的变长数组（`+0x10`、`+0x10+0x10`、`+0x10+0x24`）做 `memmove(dst=begin,src,end)` 式收缩并把 end 指针回写；若 `this->[0]`（device 指针）非空则 `call [vtbl+8]`（Release）并清 0；最后 `sub_100197B0(this->[8])`、`sub_100028F0(this->[4])`。恒返回 0。 | verified |
| `0x10008100` | 33 | `?ValidateDevice@CMObjMgr@@QAEHPAUIDirect3DDevice8@@@Z` | **`CMObjMgr::ValidateDevice`** —— 设备恢复：把新设备依次转交 CMTexMgr(`+0x08`)、CDCMgr(`+0x04`)。恒返回 0。 | verified |
| `0x10008130` | 23 | `?InvalidateDevice@CMObjMgr@@QAEHXZ` | **`CMObjMgr::InvalidateDevice`** —— 设备丢失：通知 CMTexMgr(`+0x08`)、CDCMgr(`+0x04`) 释放 D3D 资源。恒返回 0。 | verified |
| `0x10008150` | 197 | `?CloseMObj@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z` | 关闭并回收一个模型对象。句柄校验（`h&0xFFFF` 索引 < `(end-begin)/4`，`gen_tbl[idx]==h>>16`）失败返回 -1。通过后：`model = begin[idx]`；`model->vtbl[+4]`（`Release`）；若 `model` 非空再 `push 1; model->vtbl[0]`（引用计数 -1）；把 `gen_tbl[idx]` 写 0（世代失效）；调 `sub_10009890(&pool, 1, pool->[+0x28], idx)` 从空闲池回收索引；最后在 `this->[0xC]` 链表里按 `node+8 == model` 查找并摘链、free、计数 -1。返回 0。 | verified |
| `0x10008220` | 251 | `?CheckFileType@CMObjMgr@@AAE?AW4FileType@1@PBD@Z` | 判文件类型。**有 SEH 帧 + FUNCTION CHUNK**（`10065C70`，19 B）， | verified |
| `0x10008320` | 1069 | `?OpenMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@PBD@Z` | ★★★ **`CMObjMgr::OpenMObj`** —— 按文件类型创建模型对象并返回句柄。 | verified |
| `0x10008770` | 1089 | `?CopyMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@V2@@Z` | **复制模型对象**，返回新句柄。**14 个 callees**，是本批调用面最广的函数： | verified |
| `0x10008BC0` | 14 | `?SetBaseState@CMObjMgr@@QAEHXZ` | `sub_100076E0(this->[0])` 后返回 0。`this->[0]` 是 `IDirect3DDevice8*`，即"恢复设备基准渲染状态"（SetBaseState）的薄封装。 | verified |
| `0x10008BD0` | 91 | `?Render@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@HABVMatrix@XMath@@@Z` | 按句柄渲染单个模型，带一个 `XMath::Matrix` 变换矩阵。 | verified |
| `0x10008C30` | 89 | `?GetViewMode@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@@Z` | 取模型的渲染视图模式。调用 `0x10002220`、`0x10002500` 两个辅助函数。 | verified |
| `0x10008C90` | 82 | `?IsShow@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z` | 见上文。**`return !(*(BYTE*)(model + 0xA2)) & 1;`** | verified |
| `0x10008CF0` | 125 | `?GetBoundaryBox@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVBox@XMath@@@Z` | 取模型包围盒，**输出参数 `XMath::Box&`**（第 2 个栈参）。 | verified |
| `0x10008D70` | 110 | `?GetBoundarySphere@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVSphere@XMath@@@Z` | 取模型包围球，输出 `XMath::Sphere&`。 | verified |
| `0x10008DE0` | 84 | `?ComputeBoundary@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z` | **重新计算**模型的边界（触发式计算，非取值）。 | verified |
| `0x10008E40` | 86 | `?SetWorldMatrix@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@ABVMatrix@XMath@@@Z` | 句柄解析后转调。句柄编码为 `低16位=索引 / 高16位=世代`：`idx = h & 0xFFFF`，校验 `idx < (arr_end-arr_begin)/4`（`sar 2`），再比对 `gen_tbl[idx] == h>>16`，通过则 `model = arr_begin[idx]`，最后 `model->vtbl[+0x14](&matrix)`。任一校验失败返回 `-1`，成功返回 0。 | verified |
| `0x10008EA0` | 96 | `?SetWorldTransform@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@ABVVector3@XMath@@11@Z` | 同上句柄解析，通过后 `model->vtbl[+0x18](&pos, &rot, &scale)`（三个 `Vector3` 逐次 push，`retn 10h`）。失败返回 -1。 | verified |
| `0x10008F00` | 88 | `?GetWorldMatrix@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVMatrix@XMath@@@Z` | 取模型世界矩阵，输出 `XMath::Matrix&`。 | verified |
| `0x10008F60` | 86 | `?GetFrameIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@PBD@Z` | 按**帧名**查模型内帧索引；句柄无效/无此帧统一返回 `dword_10071108`（初值 `0xFFFFFFFF` = -1）。 | verified |
| `0x10008FC0` | 86 | `?GetParentFrameIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@K@Z` | 取某帧的父帧索引，失败返回 -1。 | verified |
| `0x10009020` | 91 | `?GetFrameWorldMatrix@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@KAAVMatrix@XMath@@@Z` | 取帧的世界矩阵写入调用者的 `XMath::Matrix&`。 | verified |
| `0x10009080` | 91 | `?GetFrameLocalMatrix@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@KAAVMatrix@XMath@@@Z` | 取帧的局部矩阵。 | verified |
| `0x100090E0` | 91 | `?SetFrameLocalMatrix@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@KABVMatrix@XMath@@@Z` | 句柄校验同前，通过后 `model->vtbl[+0x2C](frameIndex, &matrix)`。**失败路径返回全局 `dword_10071108`**（其初值 `dd 0FFFFFFFFh`，是"最后错误码/无效句柄"哨兵），与其他 setter 的 `or eax,-1` 一致但走全局。 | verified |
| `0x10009140` | 71 | `?ResetFrameLocalMatrix@CMObjMgr@@QAEXV?$Handle@UtagModel@@@@@Z` | 句柄校验通过后 `model->vtbl[+0x30]()`（无参）复位该帧的局部矩阵。**无返回值**（`void`，`retn 4`，失败直接跳过）。 | verified |
| `0x10009190` | 96 | `?SetLight@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@KABU_D3DLIGHT8@@H@Z` | 句柄校验通过后 `model->vtbl[+0x34](lightIndex, const _D3DLIGHT8*, enable)`，`retn 10h`。参数 3 是原始 D3D 光照结构指针，说明本模块直接以 `D3DLIGHT8` 对外。 | verified |
| `0x100091F0` | 91 | `?LightEnable@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@KH@Z` | 开关模型上的某个光源：光源索引（`K`=ulong）+ 开关（`H`=int）。 | verified |
| `0x10009250` | 91 | `?SetEffect@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@W4ModelEffectType@@M@Z` | 句柄校验通过后 `model->vtbl[+0x3C](ModelEffectType, float)`。`ModelEffectType` 是模块自有枚举（失焦/半透/描边一类）。 | verified |
| `0x100092B0` | 86 | `?SetColor@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVColor@XMath@@@Z` | 句柄校验通过后 `model->vtbl[+0x48](XMath::Color&)`。 | verified |
| `0x10009310` | 86 | `?GetColor@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@AAVColor@XMath@@@Z` | 取模型颜色，输出 `XMath::Color&`。 | verified |
| `0x10009370` | 91 | `?SetTimeScale@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@KM@Z` | 句柄校验通过后 `model->vtbl[+0x60](animIndex, float scale)`——按动画通道设时间缩放。 | verified |
| `0x100093D0` | 96 | `?SetAnimation@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@KW4ModelAnimation@@M@Z` | 句柄校验通过后 `model->vtbl[+0x64](animIndex, ModelAnimation, float)`，`retn 10h`。 | verified |
| `0x10009430` | 84 | `?GetAnimationIndex@CMObjMgr@@QAEKV?$Handle@UtagModel@@@@PBD@Z` | 按**动画名**查动画索引，失败返回 -1。 | verified |
| `0x10009490` | 89 | `?CheckLevel@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@MH@Z` | 用浮点阈值检查模型当前 LOD/等级是否满足。 | verified |
| `0x100094F0` | 79 | `?GetMaxLevel@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z` | 取模型的最大 LOD 等级。 | verified |
| `0x10009540` | 86 | `?UpdateMotion@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@M@Z` | 以时间步长推进模型动画。 | verified |
| `0x100095A0` | 86 | `?UpdateEffect@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@M@Z` | 把 `dt` 推进给特效/模型对象；**成功返回 0，失败返回 -1**（与上面几个取索引的函数返回值语义相反）。 | verified |
| `0x10009600` | 81 | `?Update@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@@Z` | 更新单个模型（无时间参数，用内部时钟）。 | verified |
| `0x10009660` | 86 | `?IntersectBox@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@ABVLine@XMath@@@Z` | 句柄解析（同 `sar 2` 表）通过后 `model->vtbl[+0x80](const XMath::Line&)`，**返回值直接透传**（不做真假归一化）。失败返回 0。 | verified |
| `0x100096C0` | 86 | `?IntersectSphere@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@ABVLine@XMath@@@Z` | 同上，转调 `model->vtbl[+0x84](const XMath::Line&)`，返回值透传。失败返回 0。 | verified |
| `0x10009720` | 111 | `?IntersectDetail@CMObjMgr@@QAEHV?$Handle@UtagModel@@@@HABVLine@XMath@@PAKPAM33@Z` | 7 参数（`Handle, int level, const Line&, ulong* outFlag, float* outA, float* outB, float* outC`）全部原样 push 后转调 `model->vtbl[+0x88]`，返回值透传。失败返回 0。 | verified |
| `0x10009790` | 30 | `?ConfirmDevice@CMObjMgr@@SAHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z` | 转调 `sub_10010F60`，用 `neg/sbb/neg` 惯用法把返回值规约为 0/1 布尔。 | verified |
| `0x100097B0` | 90 | `?GetMObjPtr@CMObjMgr@@AAEHV?$Handle@UtagModel@@@@PAPAVCMObj@@@Z` | 32 位句柄解码。**低 16 位 = 槽位索引，高 16 位 = 世代号**。查表并校验世代号一致才返回对象指针，否则返回 -1 且把出参置 NULL。 | verified |
| `0x10009810` | 13 | `?SetForce16BitColor@CMObjMgr@@QAEXH@Z` | 纯存取器：`this->[8]->[0x48] = arg`。即把"强制 16bit 色彩"开关写进某个内部渲染配置块（`[8]` 为配置/状态对象，偏移 `0x48`）。无返回值。 | verified |
| `0x10009820` | 24 | `sub_10009820` | `[dst+0] = *src`（单字节），`[dst+4]`/`[dst+8]`/`[dst+0xC]` 清零。 | verified |
| `0x10009840` | 66 | `sub_10009840` | 依次释放 `+0x24`、`+0x14`、`+0x04` 三处 vector 的 begin 指针并把三元组清零。 | verified |
| `0x10009890` | 517 | `sub_10009890` | 在 `arg0` 位置插入 `arg4` 个 `arg8` 值的元素（4 字节元素）。标准 vector `insert`：容量不足则重新分配、搬移前后段、补填。`retn 0Ch`。 | verified |
| `0x10009AA0` | 40 | `sub_10009AA0` | [库] CRT/STL 运行库代码（40B） | library |
| `0x10009AD0` | 40 | `sub_10009AD0` | 装 `byte`/`byte`/`dword` 三字段后转 `sub_10009BF0`。`retn 0Ch`。 | verified |
| `0x10009B00` | 77 | `sub_10009B00` | 分配 12 字节结点，插入到 `arg4` 对应的循环链表中（`[node]=self`、`[node+4]=prev/next`），`[arg8]` 值存 `[node+8]`，链表计数 `[this+8]++`。`retn 0Ch`。 | verified |
| `0x10009B50` | 145 | `sub_10009B50` | [库] CRT/STL 运行库代码（145B） | library |
| `0x10009BF0` | 145 | `sub_10009BF0` | 分配 **36 字节（`0x24`）** 哨兵结点，在 `std::_Lockit` 保护下初始化全局链表头 `dword_10079128` 与计数 `dword_10079124`（引用计样式：首次为 0 才挂头），再造一个自环结点作为迭代器 sentinel。 | verified |
| `0x10009C90` | 395 | `sub_10009C90` | 同上，插 1 个元素（`cmp ecx,1` 多次出现）。`retn 8`。 | verified |
| `0x10009E20` | 50 | `sub_10009E20` | 递增全局世代计数器 `dword_100791E8`，**到 `0xFFFF` 回绕到 1**（不是 0），写入 `[out] = 传入的16位值`、`[out+2] = 当前世代`。 | verified |
| `0x10009E60` | 32 | `sub_10009E60` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10009E80` | 199 | `sub_10009E80` | 构造时把 `+0x74` 处的子对象初始化，装 **两个 vftable**（`+0x0` = `off_10067490`、`+0x74` = `off_10067400`），清零 `+0x144`..`+0x154`，并**懒分配一张 16804 字节（`0x41A4`）的全局表，容量标记 200（`0xC8`）**。 | verified |
| `0x10009F70` | 299 | `sub_10009F70` | 重装 vtable 为 `off_10067350`，清全局表（`sub_100021C0` + `sub_100014D0` 释放），调 `sub_1000D510`。 | verified |
| `0x1000A0A0` | 2028 | `sub_1000A0A0` | ★ **场景主加载器**：用 `CIdxRead`（IksBase 导出）打开索引文件， | verified |
| `0x1000A890` | 700 | `sub_1000A890` | 把 src 对象的 20 字节轨道数组深拷贝到 dst。按 `(end-begin)/20` 分配（**魔数 `0x66666667`**），逐个 `sub_10007020`（拷贝）与 `sub_1000B4F0`（构造/默认）。含 `+0x144`/`+0x148` 的标量字段与 `+0x74` 子对象拷贝。 | verified |
| `0x1000AB50` | 138 | `sub_1000AB50` | 清 `+0xA0` 的 bit30；用 `+0x88`/`+0x8C`/`+0x90` 三个 float 乘积 | verified |
| `0x1000ABE0` | 1142 | `sub_1000ABE0` | ★ **带模型的对象更新**。`test byte ptr [esi+0A2h],1` 判可见（与 `?IsShow` 完全一致的位）。 | verified |
| `0x1000B060` | 1 | `nullsub_7` | [跳板] 转发到目标函数（1B） | thunk |
| `0x1000B070` | 133 | `sub_1000B070` | ★★ **状态重置**：12 个字段清零，**4 个字段置 `1.0f`(`0x3F800000`)** | verified |
| `0x1000B100` | 1 | `nullsub_8` | [跳板] 转发到目标函数（1B） | thunk |
| `0x1000B110` | 150 | `sub_1000B110` | 在 `+0x14C` 起始、`+0x150` 结束的**关键帧数组**中按时间戳查找。**元素 20 字节**（`lea edx,[eax+eax*4]; mov esi,[eax+edx*4+0Ch]` = `+0x0C` 偏移取子数组）。命中后：若该轨道 marked 为循环则对时间取 `fmod`（`__CIfmod`），否则线性查找 `[ecx+4]` 浮点比较。 | verified |
| `0x1000B1B0` | 229 | `sub_1000B1B0` | 调 `sub_1000E440`（传 `+0x18` 偏移），栈帧 0x18。 | verified |
| `0x1000B2A0` | 92 | `sub_1000B2A0` | 3 参数，调 `sub_1000E6E0` 与 `sub_1000E700`。 | verified |
| `0x1000B300` | 17 | `sub_1000B300` | `ecx -= 0x74`（`add ecx,0FFFFFF8Ch`）后调 `sub_1000E360`，返回 `+1`。 | verified |
| `0x1000B320` | 56 | `sub_1000B320` | [库] CRT/STL 运行库代码（56B） | library |
| `0x1000B360` | 109 | `sub_1000B360` | 被 1 处调用 | opaque |
| `0x1000B3D0` | 56 | `sub_1000B3D0` | 从 `[arg0, arg4)` 逐个拷到 `arg8`，步长 `0x14`=20。 | verified |
| `0x1000B410` | 41 | `sub_1000B410` | 拷 `arg4` 个元素（步长 20）从 `arg0` 到 `arg8`。与 `0x1000B3D0` 的差别是**用计数循环而非尾指针比较**。 | verified |
| `0x1000B440` | 161 | `sub_1000B440` | 深拷贝一个轨道：`[dst+0]=[src+0]`（dword）、`[dst+4]=[src+4]`（byte）、`[dst+8]` 为**指向 8 字节元素 vector 的胖指针**（`begin/end`），按 `(end-begin)/8` 分配并逐元素拷贝。 | verified |
| `0x1000B4F0` | 30 | `sub_1000B4F0` | [库] CRT/STL 运行库代码（30B） | library |
| `0x1000B510` | 32 | `sub_1000B510` | [库] CRT/STL 运行库代码（32B） | library |
| `0x1000B530` | 30 | `sub_1000B530` | 从 `arg0` 沿 `[node]` 前进直到等于 `arg4`，每步给 `*arg8 += 1`。 | verified |
| `0x1000B550` | 41 | `sub_1000B550` | `arg4 > 0` 走 `[node]`（next）N 步；`arg4 < 0` 走 `[node+4]`（prev）`|N|` 步；`0` 不动。 | verified |
| `0x1000B580` | 23 | `sub_1000B580` | 交换两个对象的 `+0x8` 指针（`swap(a->f8, b->f8)`）。list/slist 节点容器交换的标准写法。 | verified |
| `0x1000B5C0` | 5 | `sub_1000B5C0` | [跳板] 转发到目标函数（5B） | thunk |
| `0x1000B5D0` | 259 | `sub_1000B5D0` | 场景加节点：调分配 + 链表插入（`std::list::push_back` 语义）。 | verified |
| `0x1000B6E0` | 862 | `sub_1000B6E0` | 场景删节点：查链、摘链、析构、释放。 | verified |
| `0x1000BA40` | 161 | `sub_1000BA40` | **节点深拷贝 A。** 逐字段拷 `+0x0C`，再拷 `+0x50`/`+0x54`/`+0x58`/`+0x5C`/`+0x60`（**5 个连续 dword，= 3D 变换矩阵 `D3DXMATRIX` 的 4×4 尾部**），然后 `lea edx,[ecx+0x10]` / `lea esi,[eax+0x10]` 用 **三次 `mov` 拷 12 字节**（3 个 float，= 平移/位置向量 + 对齐）。 | verified |
| `0x1000BAF0` | 1170 | `sub_1000BAF0` | **场景整体清理。** 遍历 `std::list` 逐节点删除；调 `sub_1000F2A0`（**我上一批确认的 `CMScene_Node_AddRef`，含 `dword_1007924C`/`dword_10079250` 这对引用计数全局**）。 | verified |
| `0x1000BFB0` | 20 | `sub_1000BFB0` | 析构：`[ecx] = off_100674E4`（**回写基类 vptr**），然后 `dec dword_1007924C`（**全局存活计数减一**）。 | verified |
| `0x1000BFD0` | 698 | `sub_1000BFD0` | 逐节点 tick/更新。 | verified |
| `0x1000C290` | 114 | `sub_1000C290` | **节点深拷贝 B（比 A 多字段）。** 拷 `+0x14`/`+0x0C`/`+0x18`/`+0x20`/`+0x24`/`+0x28`/`+0x2C`，再 `lea edx,[ecx+0x30]` / `lea esi,[eax+0x30]` 拷 12 字节（3 float）。 | verified |
| `0x1000C310` | 617 | `sub_1000C310` | 逐节点渲染提交。 | verified |
| `0x1000C580` | 892 | `sub_1000C580` | 拾取/命中测试：遍历节点调 `Box`/`Sphere` 求交（与 `0x10014420` `?TestHit@Box@XMath@@` 同族）。 | verified |
| `0x1000C900` | 152 | `sub_1000C900` | 与 `0x1000CFA0` **逐字段完全相同**（两个函数的 `offs` 指纹一字不差：`4`×6, `8`×6, `14`/`1c`/`0c`/`18`/`20`/`24`/`28`/`34`/`40`/`44` 各 ×2）。是同一拷贝逻辑的两个实例（不同节点类型）。 | verified |
| `0x1000C9A0` | 597 | `sub_1000C9A0` | 可见性筛选（视锥/包围盒剔除）。 | verified |
| `0x1000CC00` | 921 | `sub_1000CC00` | 按深度排序（透明物体渲染顺序）。 | verified |
| `0x1000CFA0` | 152 | `sub_1000CFA0` | 见 `0x1000C900`，与之二进制同构。 | verified |
| `0x1000D040` | 933 | `sub_1000D040` | 组渲染队列：调 `sub_1000EC60`（**我上一批确认的 `XMath_Vec3_Length`，`fsqrt` 求模**）算距离，再入队。 | verified |
| `0x1000D3F0` | 241 | `sub_1000D3F0` | **场景根节点创建。** SEH 保护（`SEH_1000D3F0`）；`alloc(0x0C)` 调 `sub_100013F0`（**`operator new`**），构造**自环空链表**（`[eax]=eax`、`[eax+4]=eax`，即 `std::list` 的哨兵节点）；写 `+0x24 = 1`、`+0x28/+0x34 = arg`、`+0x2C = 哨兵`、`+0x30/+0x38/+0x3C/+0x40 = 0`；再 `alloc(0x0C)` 建第二个哨兵。后续引用字符串 **`"SCENE_ROOT"`**（经 `sub_1001C210`）。 | verified |
| `0x1000D510` | 282 | `sub_1000D510` | 建一棵节点树：调 `0x1000D630`、`0x100014D0`（**`operator delete`**）×5、`0x10019370`、`0x1000F100`×2；字段 `+0x50`×2/`+0x68`×2/`+0x58`×2/`+0x38`×2/`+0x6C`/`+0x70`/`+0x44`/`+0x5C`/`+0x60`。 | verified |
| `0x1000D630` | 265 | `sub_1000D630` | 遍历 `+0x48` 处的**侵入式环形链表**，对每个节点的 `[node+8]` | verified |
| `0x1000D740` | 1551 | `sub_1000D740` | ★★ **粒子发射器配置加载器**。从 idx 读 `Emitter`/`Particle` 段与 `Frame`/`Motion`/`Num` 参数。 | verified |
| `0x1000DD70` | 20 | `sub_1000DD70` | 7 行跳板（`proc`/`endp` 之间只有虚调用尾巴）。 | verified |
| `0x1000DD90` | 325 | `sub_1000DD90` | **★★★ DirectX `.x` 文件加载入口，铁证。** | verified |
| `0x1000DEE0` | 1143 | `sub_1000DEE0` | **★★★ 解析 `.x` 文件层级树 —— 本批最重要的业务函数。** | verified |
| `0x1000E360` | 211 | `sub_1000E360` | 注册/初始化节点相关：调 `sub_1001B990`/`sub_1001BA40`/`sub_1001BEF0`/`sub_1001B9C0`（**4 个 `IksBase` 跨 DLL 导入**）、`sub_10009890`、`sub_100013F0`（new）、`sub_100014D0`（delete）；字段 `+0x50`/`+0x5C`。 | verified |
| `0x1000E440` | 660 | `sub_1000E440` | 节点级加载，栈帧 `-0x5C`。 | verified |
| `0x1000E6E0` | 27 | `sub_1000E6E0` | ★ 若 `+0x24` 非 0，则把它和 `+0x20` 一起清零，再设 `+0x1C = arg`。 | verified |
| `0x1000E700` | 35 | `sub_1000E700` | ★ 设 `+0x24 = 1`，然后遍历 `+0x2C` 的**环形链表**，把每个节点的 `+0x10` 清零。 | verified |
| `0x1000E730` | 23 | `sub_1000E730` | ★ **返回 0 仅当 `+0x24 != 0 && +0x4C == 0`，否则返回 1。** | verified |
| `0x1000E750` | 1162 | `sub_1000E750` | 粒子/特效对象装配（与 `0x1000D740` 同族：配置 → 对象）。 | verified |
| `0x1000EBE0` | 52 | `sub_1000EBE0` | 调 `sub_1001BFB0`；字段 `+0x58`×2/`+0x5C`。list 大小/遍历辅助。 | verified |
| `0x1000EC20` | 61 | `sub_1000EC20` | 调 `sub_100014D0`（**`operator delete`**）×1；字段 `+0x4`×2/`+0x8`/`+0xC`。 | verified |
| `0x1000EC60` | 37 | `sub_1000EC60` | **`float = sqrt(x*x + y*y + z*z)` —— 三维向量求模，铁证。** `fld [eax+8]` / `fld [eax+4]` / `fld [eax]` 三个分量 → `fld st` + `fmul st,st(1)` + `fld st(2)` + `fmul st,st(3)` + `faddp` + `fld st(3)` + `fmul st,st(4)` + `faddp` → **`fsqrt`** → `fstp st(3)`/`fstp st`/`fstp st` 清栈返回。 | verified |
| `0x1000EC90` | 77 | `sub_1000EC90` | 调 `sub_100014D0`（delete）×2；字段 `+0x4`×6/`+0x8`×3。 | verified |
| `0x1000ECE0` | 163 | `sub_1000ECE0` | **带偏移/长度的字符查找，`_memchr` 封装。** 形参 `(this, offset, len, ch_ptr)`；边界检查 `offset <= [this+8]`、`len <= (size-offset)`；然后 `movsx ecx, byte ptr [eax]` 取字符 → `_memchr([this+4] + offset, ch, size-offset-len+1)`；找不到返回 `-1`（`or eax,0FFFFFFFFh`）。 | verified |
| `0x1000ED90` | 71 | `sub_1000ED90` | 调 `sub_100014D0`（delete）；字段 `+0x4`×2/`+0x8`/`+0xC`。与 `0x1000EC20` 同族。 | verified |
| `0x1000EDE0` | 42 | `sub_1000EDE0` | 调 `sub_100013F0`（new）；字段 `+0x4`×2。 | verified |
| `0x1000EE10` | 412 | `sub_1000EE10` | **★★ 场景节点插入。** `this` = 容器（`ecx`）；`arg_0` = 待插节点。 | verified |
| `0x1000EFB0` | 39 | `sub_1000EFB0` | **`memmove` 式 4 字节元素拷贝。** `(dst, end, copy_dst)`：`cmp ecx,edx` 相等则直接返回；循环 `test eax,eax` → `mov esi,[ecx]` → `mov [eax],esi` → `add ecx,4` + `add eax,4` → `cmp ecx,edx` 继续。 | verified |
| `0x1000EFE0` | 280 | `sub_1000EFE0` | `std::vector` 扩容：调 `sub_100014D0`（delete）×2、`0x1000F140`×3；字段 `+0xC`×7/`+0x4`×6/`+0x8`×6/`+0x14`。 | verified |
| `0x1000F100` | 52 | `sub_1000F100` | 调 `sub_100014D0`（delete）；字段 `+0x4`×3/`+0x8`×2。 | verified |
| `0x1000F140` | 263 | `sub_1000F140` | 分配 + 拷贝：调 `sub_100013F0`（new）×2、`sub_100014D0`（delete）；**`TABLE: loc_1000F1BA`**（内部跳转表）；字段 `+0x8`×4/`+0x4`×4/`+0x2`/`+0x1`/`+0xC`。 | verified |
| `0x1000F250` | 37 | `sub_1000F250` | 与 `0x1000DD70` 同类的短跳板。 | verified |
| `0x1000F280` | 32 | `sub_1000F280` | **单行 `_atexit(...)`** —— 注册一个退出回调。 | verified |
| `0x1000F2A0` | 38 | `sub_1000F2A0` | **与 `0x1000BFB0` 完全对偶的引用计数操作**：`[ecx] = off_100674E4`（回写 vptr）→ `inc dword_1007924C`（**全局计数加一**）→ 与 `dword_10079250`（**历史峰值**）比较，`jbe` 则跳过，否则 `dword_10079250 = ecx`（**更新峰值**）。 | verified |
| `0x1000F2D0` | 98 | `sub_1000F2D0` | 节点释放：引用计数减一并按需销毁（与 `0x1000F2A0` 加、`0x1000BFB0` 本批外减，构成三方计数）。 | verified |
| `0x1000F3A0` | 252 | `sub_1000F3A0` | **初始化节点变换矩阵。** 逐 dword 写 **`+0x0D4`..`+0x100` 共 12 个连续 dword**（`0d4`/`0d8`/`0dc`/`0xe0`/`0xe4`/`0xe8`/`0xec`/`0xf0`/`0xf4`/`0xf8`/`0xfc`/`0x100`）→ **正好 12 个 float = `D3DXMATRIX` 的 3×4 部分**；调 `sub_10007360`、`sub_100013F0`（new）、`sub_1001C210`（用 **`"SCENE_ROOT"`** 命名）。 | verified |
| `0x1000F4C0` | 275 | `sub_1000F4C0` | 更新变换：调 `sub_100014D0`（delete）×4、`0x10011DD0`、`0x100021C0`；虚槽 `+4`；字段 **`+0x0D0`..`+0x110`**（`0f8`×3/`0d0`×2/`108`×2/`0fc`×2/`0e8`×2/`0d8`×2/`10c`/`110`/`100`/`0ec`/`0f0`/`0dc`）—— **与 `0x1000F3A0` 的 12 个矩阵 dword 是同一块区域**。 | verified |
| `0x1000F5E0` | 258 | `sub_1000F5E0` | **★★★ 路径规范化 —— 用 Win32 的 `CharPrevExA` 做多字节安全的路径分隔符处理。** | verified |
| `0x1000F6F0` | 372 | `sub_1000F6F0` | **★★★ 第二个 `DirectXFileCreate` 调用点。** 与 `0x1000DD90` 同构：栈上清 3 个局部 → **`DirectXFileCreate`** → `FAILED` 返回 → vtable `call [ecx+0x14]`（传 `dword_100683B4` + `unk_100677C0`）→ 失败 `call [ecx+0x8]`（`Release`）。**额外虚槽 `+0x74`/`+0x8C`**（`IDirectXFileData::GetData`/`GetNextObject`），字段 `+0x0D0`。 | verified |
| `0x1000F870` | 1491 | `sub_1000F870` | **★★★ `.x` 文件 → 场景图 的主构建器。** 与 `0x1000DEE0` 同族（含 `"SCENE_ROOT"`×2、`"NullFrame"`×1），但规模更大、虚调用更多： | verified |
| `0x1000FE50` | 403 | `sub_1000FE50` | 节点解析：调 `sub_10011D90`×2、`sub_10011E10`、`sub_10012090`、`sub_100014D0`、`sub_10002BF0`、`sub_10012150`、`sub_10003450`、`sub_10002220`×2、`sub_10002500`、`sub_100024F0`；虚槽 `+0x1C`；字段 `+0x8`×7/`+0x4`×4/`+0x0F8`×2/`+0x0F4`/`+0x0A8`/`+0x0A4`。 | verified |
| `0x1000FFF0` | 1559 | `sub_1000FFF0` | ★ **场景/模型文件加载器**。用 `CIdxRead`（`IksBase` 的索引读取类）打开文件、 | verified |
| `0x10010610` | 1088 | `sub_10010610` | **★★★ 场景图层级更新 / 遍历 —— 全批调用最密集的函数。** | verified |
| `0x10010A50` | 248 | `sub_10010A50` | 重算场景参数：`vol = [+0x9C]*[+0x98]*[+0x94]`，快照 4 个 float 到 `+0xC0..0xCC`， | verified |
| `0x10010B50` | 654 | `sub_10010B50` | ★ 遍历**节点结构数组** `+0xF8..+0x100`，每项 **16 字节**（`sar 4`）， | verified |
| `0x10010DE0` | 373 | `sub_10010DE0` | 渲染主入口：调 `sub_1001C630`（渲染设备准备）后遍历 `+0xF8..+0x100` 的 | verified |
| `0x10010F60` | 110 | `sub_10010F60` | 字段 `+0x2C`/`+0x30`/`+0x38`/`+0x4C`/`+0x90`（**骨架/包围盒类字段**，无调用）。 | verified |
| `0x10010FD0` | 1296 | `sub_10010FD0` | 第二渲染路径，栈帧 0x174；调 `sub_100033F0`（相机/视口准备）后 | verified |
| `0x100114E0` | 105 | `sub_100114E0` | 在 `+0xE8..+0xEC` 数组里逐节点比较名字（**逐字节手写 `strcmp`**）， | verified |
| `0x10011550` | 70 | `sub_10011550` | 按索引取 `+0xE8` 数组里的节点，有效则带 `node+0xD0-0xD0` 偏移跳 `vtable+0x1C`。 | verified |
| `0x100115A0` | 110 | `sub_100115A0` | 索引有效时把 `this+0x0C` 的 64 字节矩阵 `rep movsd` 到调用者缓冲；否则返回 -1。 | verified |
| `0x10011610` | 130 | `sub_10011610` | 索引有效则把节点缩放写入 `arg_4`，否则写 `1.0f`。 | verified |
| `0x100116A0` | 79 | `sub_100116A0` | 按索引取节点附加数据，无效返回 -1。 | verified |
| `0x100116F0` | 11 | `sub_100116F0` | `sub_1001C670(this+0xD0)` —— **取场景根节点**（`"SCENE_ROOT"`）。 | verified |
| `0x10011700` | 50 | `sub_10011700` | ★ 把 26 个 dword（104 B）拷进 `+0x114 + idx*0x68`，并把第 3 参数存进 `+0x1E4+idx*4`。 | verified |
| `0x10011740` | 20 | `sub_10011740` | `[+0x1E4+idx*4] = value`。 | verified |
| `0x10011760` | 202 | `sub_10011760` | **6 路 switch**（`jpt_10011764`），每路设置 `+0x84` 播放模式与 `+0xA0` 状态位。 | verified |
| `0x10011850` | 205 | `sub_10011850` | ★ 时间轴推进：`+0x7C += dt`，与 `+0x80` 比较，按 `+0x84` 模式 | verified |
| `0x10011920` | 58 | `sub_10011920` | 索引有效则 `node->[+0x58] = value`，否则 `E_FAIL`。 | verified |
| `0x10011960` | 61 | `sub_10011960` | 索引有效则 `sub_1001BF40(node, arg)`；否则 E_FAIL。 | verified |
| `0x100119A0` | 61 | `sub_100119A0` | 同构，调 `sub_1001BF70`（带 float）。 | verified |
| `0x100119E0` | 44 | `sub_100119E0` | 遍历 `+0xD8..+0xDC` 全部节点，逐个调 `sub_1001BF70(node, speed)`。 | verified |
| `0x10011A10` | 16 | `sub_10011A10` | `sub_1001C6A0(this+0xD0, &this->matrix)` —— 用矩阵更新根节点。 | verified |
| `0x10011A20` | 99 | `sub_10011A20` | 在 `+0xD8..0xDC` 数组里按名字逐字节比较找节点。 | verified |
| `0x10011A90` | 61 | `sub_10011A90` | 同 `0x10011960` 结构，调 `sub_1001BFB0`；`retn 0Ch`。 | verified |
| `0x10011AD0` | 222 | `sub_10011AD0` | 分配 `0x5C` 字节节点壳，依次 `sub_1001B990`(初始化)、`sub_1001BA40`、 | verified |
| `0x10011BB0` | 191 | `sub_10011BB0` | 若 `+0xF8` 数组为空或长度 < 1 直接返回 0；否则把 `arg_0` 与 0.0 比较后 | verified |
| `0x10011C70` | 163 | `sub_10011C70` | 6 参数（`retn 18h`）；索引有效则取 `+0xF8` 数组第 idx 项（`sar 4`）分发。 | verified |
| `0x10011D20` | 27 | `sub_10011D20` | `(end - begin)/16 - 1`，空则返回 -1。 | verified |
| `0x10011D40` | 72 | `sub_10011D40` | 调 `sub_100014D0`（delete）×2；字段 `+0x4`×5/`+0x8`×3/`+0xC`×2。与 `0x1000EC20`/`0x1000ED90` 同族。 | verified |
| `0x10011D90` | 19 | `sub_10011D90` | **`(end - begin) >> 4` —— 16 字节元素容器的元素个数。** `test [ecx+4]` 为 0 返回 0；否则 `eax = [ecx+8] - [ecx+4]`、**`sar eax,4`**。 | verified |
| `0x10011DB0` | 19 | `sub_10011DB0` | `(end - begin) >> 2` —— 4 字节元素容量（不加判空，直接算）。 | verified |
| `0x10011DD0` | 28 | `sub_10011DD0` | 调 `sub_100014D0`（delete）；字段 `+0x4`×2/`+0x8`/`+0xC`。 | verified |
| `0x10011DF0` | 19 | `sub_10011DF0` | **`(end - begin) >> 2` 但带判空**（`test [ecx+4]` → 0 则返回 0）。与 `0x10011DB0` 的唯一差别就是这道判空。 | verified |
| `0x10011E10` | 640 | `sub_10011E10` | **本批最大、调用最密（12 个下游）**。完整结构： | verified |
| `0x10012090` | 94 | `sub_10012090` | 2 个下游：`sub_10012670`（提交）+ `sub_100014D0`（**释放**）。 | verified |
| `0x100120F0` | 51 | `sub_100120F0` | [库] CRT/STL 运行库代码（51B） | library |
| `0x10012130` | 19 | `sub_10012130` | **完整汇编逐条读出**： | verified |
| `0x10012150` | 575 | `sub_10012150` | ★ **`vector::insert` 的完整实现**：算原大小、判断是否需要扩容、 | verified |
| `0x10012390` | 45 | `sub_10012390` | **完整汇编读出**： | verified |
| `0x100123C0` | 432 | `sub_100123C0` | **9 个下游**： | verified |
| `0x10012570` | 43 | `sub_10012570` | ★ **`std::uninitialized_fill_n`**：把 `arg_8` 指向的值 | verified |
| `0x100125A0` | 39 | `sub_100125A0` | **完整汇编读出**： | verified |
| `0x100125D0` | 155 | `sub_100125D0` | ★ **拷贝构造函数**，带 **SEH 帧**（`__unwind` / `SEH_100125D0`）。 | verified |
| `0x10012670` | 412 | `sub_10012670` | ★ **`vector` 的拷贝赋值运算符**，含**自赋值检查**、 | verified |
| `0x10012810` | 32 | `sub_10012810` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10012830` | 310 | `?GetIntersect@Segment@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z` | 线段与平面求交。`Segment` = `{vptr@0, p0@+4/+8/+0xC, p1@+0x10/+0x14/+0x18}`；`PlaneNormal` = `{vptr@0, n@+4/+8/+0xC, q@+0x10/+0x14/+0x18}`。① `sub_10014C10(&dir, p1-p0)`（`sub_10014C30` 的等价就地版）得线段方向；② `denom = dot(n, dir)`，`fcomp 0.0` + `test ah,44h` → `denom == 0`（线段平行于平面）**返回 0**；③ `q - p0` 再 `dot(n, ·)` 得分子，`fdiv denom` 得 `t`；④ `test ah,5` 判 `t == 0` → 返回 0；`fcomp 1.0` + `and eax,4100h` 判 `t == 1` → 返回 0（**端点不算交，开区间 (0,1)**）；⑤ `*out = p0 + dir*t`（三个分量 `fmul`+`fadd`），返回 1。 | verified |
| `0x10012970` | 315 | `?GetIntersect@Segment@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z` | 线段与三角形求交。与 `0x10012830` 结构相同（同样 5 步、同样 18 个 `fld`），差别在末尾：写 `*out` 之后**再调 `triangle->vtbl[+0x10](&out)`** 并把它的返回值原样作为本函数返回值——即"先算平面交点，再问三角形这个点在不在面内"。三角形法线取 `[tri+4/+8/+0xC]`、平面点 `[tri+0x10/+0x14/+0x18]`。 | verified |
| `0x10012AB0` | 321 | `?GetIntersectFace@Segment@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z` | `0x10012830` 的 "Face" 变体（逐条 diff 仅 40 行）。**多出 12 行**：在算出 `dot(n, q-p0)` 之后插一段 `fcom 0.0` + `test ah,41h`，即**先判分子是否为 0**（线段起点就落在平面上 → 视为不交），再做 `fdiv t` 与区间钳制。这就是 `GetIntersectFace` 与 `GetIntersect` 的唯一实质差异（多一道"点在面上"的排除）。 | verified |
| `0x10012C00` | 334 | `?GetIntersectFace@Segment@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z` | `0x10012970` 的 "Face" 变体（diff 46 行）。同 `0x10012AB0` 那样多一道"分子为 0 则弃"的判定；末尾保留 `triangle->vtbl[+0x10](&out)` 转派。 | verified |
| `0x10012D50` | 680 | `?GetIntersect@RangedSegment@XMath@@UBEHAAVVector3@2@ABV32@@Z` | 有界线段与线段求交。`this` = RangedSegment `{p0@+4, p1@+0x10, len@+0x1C}`；先算出 `len²` 存 `var_90`。① 用 `sub_10014C30`/`sub_10014BC0` 求 `p1-p0` 及其模平方；② 用 `sub_10014C30`/`sub_10014C60` 对两方向做点积、`fdiv` 得参数 `t`；`sub_10014B90`（标量乘）、`sub_10014B60`（向量加）得候选交点并写入 `*arg_0`；③ 对 `t` 做区间判定：与自身 `len²` 比较（`test ah,41h` → 越界）；再用 3 段"`a[i] <= p[i] <= b[i]`"式分量比较（每段都是 `test ah,5` 得布尔后 `xor`）判断候选点是否落在两端点包围盒内；④ 若在盒内直接返回 1；否则分别用 `(arg_4 - p0)` 与 `(p1 - p0)` 的模平方与 `len²` 比较，命中则把对应端点写回 `*arg_0` 并返回 1；全不命中返回 0。 | verified |
| `0x10013000` | 223 | `?GetIntersect@Line@XMath@@UBEHAAVVector3@2@ABVPlaneNormal@2@@Z` | **最干净的一支**：`Line`（`{vptr@0, pos@+4/+8/+0xC, dir@+0x10/+0x14/+0x18}`）与平面求交。`denom = dot(plane.n, line.dir)`；`denom == 0` → 返回 0；`t = dot(n, planeQ - linePos) / denom`；`*out = linePos + dir*t`；返回 1。**没有任何区间钳制**（直线无限长，语义自洽），`test ah,44h` 是唯一分支。 | verified |
| `0x100130E0` | 232 | `?GetIntersect@Line@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z` | 直线与三角形求交。与 `0x10013000` 逐条 diff 仅 20 行（`ecx`/`arg_4` 互换 + 标签）。算完平面交点后转派 `triangle->vtbl[+0x10](&out)` 做面内判定，其返回值即本函数返回值。 | verified |
| `0x100131D0` | 510 | `?GetIntersect@Line@XMath@@UBEHAAVVector3@2@ABVSphere@2@@Z` | 直线与球求交（**最近交点**）。球 = `{vptr@0, center@+4/+8/+0xC, radius@+0x10}`。① 取 `line.pos` 与 `line.dir` 到本地向量；② `dot(dir,dir)` 存 `arg_4`（把参数 `arg_4` 复用为暂存）；③ `sub_10014C30`/`sub_10014C60`/`fdiv`/`sub_10014B90`/`sub_10014B60` 组合出"球心在直线上的投影点"写 `var_C`；④ `|proj - center|²` 与 `radius²` 比较（`and eax,4100h`，`jnz` 表示**不相交**则返回 0）；⑤ 相交分支：再对 `proj - line.pos` 取模平方，两次 `fsqrt` 后 `fsubp` 得 `t`（`sqrt(r²-d²)/|dir|` 形式），`sub_10035A2C`（**D3DX 槽 7 → `sub_100380B8`，即 vec3 归一化**）把方向归一；⑥ `*out = line.pos + dirN * t`，返回 1。 | verified |
| `0x100133D0` | 248 | `?GetIntersectFace@Line@XMath@@UBEHAAVVector3@2@ABVTriangle@2@@Z` | `0x100130E0` 的 "Face" 变体（diff 33 行）。**注意 `+0x10` 槽在本函数里出现两次**：先对算出的 `t` 做 `fcom 0.0` + `test ah,41h`（`t==0` 弃），`fdiv` 得点后再 `fcom 0.0` 二道判定，最后才转派 `+0x10`。虚表里 `off_100683D4[0x0c]` 与 `[0x10]` **同指本函数**（双槽重复）。 | verified |
| `0x100134D0` | 275 | `?TestHit@Line@XMath@@UBEHABVSphere@2@@Z` | 直线 vs 球相交测试。 | verified |
| `0x100135F0` | 224 | `?TestHit@Line@XMath@@UBEHABV12@@Z` | ★ 两直线相交测试。**逐分量 float 相等比较**， | verified |
| `0x100136D0` | 223 | `?GetIntersect@PlaneNormal@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z` | 射线/直线与平面求交，**与 `0x10013000`（`Line::GetIntersect(PlaneNormal)`）是同一函数的镜像版**（逐条 diff 仅 20 行差异，全是 `ecx`/`arg_4` 互换与跳转标签）。算法：`denom = dot(n, dir)`；`denom == 0` → 平行，返回 0；`t = dot(n, planePos - linePos) / denom`；`*out = linePos + dir*t`；返回 1。`n` 取 `[plane+4/+8/+0xC]`，`planePos` 取 `[plane+0x10/+0x14/+0x18]`，`linePos` 取 `[line+4/+8/+0xC]`，`dir` 取 `[line+0x10/+0x14/+0x18]`。 | verified |
| `0x100137B0` | 310 | `?GetIntersect@PlaneNormal@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z` | 平面与**线段**求交，镜像版对应 `0x10012830`（`Segment::GetIntersect(PlaneNormal)`），diff 仅 38 行。比 `Line` 版多一层：算出 `t` 后额外用 `test ah,5` 检查 `t` 是否为 0、再用 `fcomp flt_100672B4 (=1.0)` + `and eax,4100h` 检查 `t == 1`，**只接受 `t ∈ (0,1)` 的开区间**（端点视为不交）。 | verified |
| `0x100138F0` | 248 | `?GetIntersectFace@Triangle@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z` | 三角面与直线求交（"命中面"语义），镜像版对应 `0x100133D0`（`Line::GetIntersectFace(Triangle)`），diff 33 行。流程：`denom = dot(tri_normal, line.dir)`；`denom == 0` 返回 0；算 `t = dot(n, triPoint - linePos)/denom`；用 `test ah,41h` 再验一次 `t != 0`；`*out = linePos + dir*t`；**末尾把 `*out` 转交给另一对象的虚表 `+0x10` 槽并直接返回其结果**（见"存疑"）。 | verified |
| `0x100139F0` | 321 | `?GetIntersectFace@PlaneNormal@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z` | 平面与线段求交的 "Face" 变体，对应 `0x10012AB0`（`Segment::GetIntersectFace(PlaneNormal)`），diff 46 行。前半用 `test ah,44h`（`t != 0` 判定）与 `test ah,41h` 第二道判定；`fdiv` 得 `t` 后同样用 `0`/`1.0` 双比较把 `t` 钳在开区间；然后 `*out = segStart + segDir*t`。 | verified |
| `0x10013B40` | 365 | `?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z` | **在 `Iks3DGrp.dll.asm` 里完全不存在**（`10013B40` 与 `13B40` 均 0 次命中）。 | verified |
| `0x10013CB0` | 232 | `?GetIntersect@Triangle@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z` | 三角面与直线求交（"求交点"语义，不要求点在面内），对应 `0x100130E0`（`Line::GetIntersect(Triangle)`），diff 仅 20 行。`denom` 判定 → `t` → `*out = linePos + dir*t` → 尾转 `+0x10` 虚槽。 | verified |
| `0x10013DA0` | 315 | `?GetIntersect@Triangle@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z` | 三角面与线段求交，对应 `0x10012970`（`Segment::GetIntersect(Triangle)`），diff 38 行。比 Line 版多 `t ∈ (0,1)` 开区间钳制。 | verified |
| `0x10013EE0` | 334 | `?GetIntersectFace@Triangle@XMath@@UBEHAAVVector3@2@ABVSegment@2@@Z` | 三角面 × 线段 "Face" 变体，对应 `0x10012C00`（`Segment::GetIntersectFace(Triangle)`），diff 46 行。含 `t!=0` / `t!=1` 双判定 + `fdiv` + `*out` 写入 + 尾转 `+0x10`。 | verified |
| `0x10014030` | 216 | `?GetIntersectFace@Triangle@XMath@@UBEHAAVVector3@2@ABVSphere@2@@Z` | 三角面与球的"面命中"判定。`d = dot(tri_normal, sphereCenter - triPoint)`；若 `sphereRadius <= d` 返回 0（球整个在平面同侧之外）；若 `d == 0` 返回 0；否则 `p = d * tri_normal` 的缩放分量，构造 `sphereCenter - p` 作为探针点，调 `this->vtbl[+0x10](&probe)`（即三角形自己的"点在面内/probe"判定），结果用 `neg/sbb/neg` 归一化成 0/1 返回。 | verified |
| `0x10014110` | 773 | `?GetIntersectEdge@Triangle@XMath@@UBEHAAVVector3@2@ABVSphere@2@@Z` | 三角面与球的**最近点/边命中**判定。① 建 3 条 `Segment`（用 `sub_10014C80` 安装 `off_100675E0` 虚表，端点取自三角形顶点表：边0=(`this+0x1C`,`this+0x28`)，边1 递增 `0x0C`，边2=(`this+0x1C`,`this+0x34`)）；② 每条边：用 `sub_10014CC0`（取 `seg[+0x18]-seg[+0xC]` 等 = 方向）、`sub_10014BC0`（模平方）、`sub_10014C30`/`sub_10014C60`（点积）、`fdiv`、`sub_10014B90`（缩放）、`sub_10014B60`（加法）算出边上距球心最近的点写入 `*arg_0`；③ 用 `test ah,41h` + 三次 `test ah,5` 的分量夹取判定该点是否在边上区间内；④ 若 3 条边全部越界，则退化为"取 3 个顶点里距球心最近的那个"（`var_CC` 初值 `0x7F7FFFFF`＝FLT_MAX，`ebx` 记索引），命中则把该顶点拷进 `*arg_0`；⑤ **恒返回 1**（`loc_100143F4` 无条件 `mov eax,1`），只有"3 顶点都没找到"才返回 0。 | verified |
| `0x10014420` | 101 | `?TestHit@Box@XMath@@UBEHABV12@@Z` | **★★★ `XMath::Box::TestHit(const Box&)` —— 盒–盒相交测试，符号名铁证。** | verified |
| `0x10014490` | 322 | `?CalcBoundingBox@Box@XMath@@UAEHIPBVVector3@2@I@Z` | **★★★ `XMath::Box::CalcBoundingBox(int, const Vector3*, unsigned)` —— 由点集算包围盒，符号名铁证。** | verified |
| `0x100145E0` | 515 | `?GetIntersect@Sphere@XMath@@UBEHAAVVector3@2@ABVLine@2@@Z` | `0x100131D0` 的镜像版（`Sphere::GetIntersect(Line)`），逐条 diff 183 行但**算法完全对称**，差异仅为 `this`/`arg_4` 互换导致的取址顺序变化。同样：投影点 → 距球心平方 vs `r²` 比较（`and eax,4100h`，不满足返回 0）→ 两次 `fsqrt` 相减 → `sub_10035A2C`（D3DX 归一）→ `*out = linePos + dirN*t`，返回 1。 | verified |
| `0x100147F0` | 277 | `?TestHit@Sphere@XMath@@UBEHABVLine@2@@Z` | 球 vs 直线相交。 | verified |
| `0x10014910` | 258 | `?TestHit@Sphere@XMath@@UBEHABV12@@Z` | 球 vs 球相交（球心距离 vs 半径和）。 | verified |
| `0x10014A20` | 305 | `?CalcMeanBoundingSphere@Sphere@XMath@@UAEHIPBVVector3@2@I@Z` | 由点集算**平均包围球**（质心 + 最大半径）。 | verified |
| `0x10014B60` | 35 | `sub_10014B60` | ★ **`Vector3` 逐分量加法**：`out = this + rhs`。 | verified |
| `0x10014B90` | 37 | `sub_10014B90` | 6 条 x87 FPU 指令，无任何条件跳转（**无分支**）——典型的 | verified |
| `0x10014BC0` | 35 | `sub_10014BC0` | **9 条 FPU 指令，无分支** —— 比上一个多 3 条， | verified |
| `0x10014BF0` | 19 | `sub_10014BF0` | 单参、无 FPU、无分支的简单取值。 | verified |
| `0x10014C10` | 25 | `sub_10014C10` | 3 参数、无 FPU —— 但参数是 3 个，配合同组其他函数的 FPU 性质， | verified |
| `0x10014C30` | 35 | `sub_10014C30` | 2 参数、6 条 FPU 指令、无分支。 | verified |
| `0x10014C60` | 27 | `sub_10014C60` | 1 参数、6 条 FPU 指令、无分支。 | verified |
| `0x10014C80` | 60 | `sub_10014C80` | 引用 **`off_100675E0`**（函数指针表或常量表），无 FPU。 | verified |
| `0x10014CC0` | 33 | `sub_10014CC0` | 1 参数、6 条 FPU 指令、无分支。 | verified |
| `0x10014CF0` | 58 | `sub_10014CF0` | **本批唯一被具名 C++ 方法直接引用的函数**： | verified |
| `0x10014D30` | 161 | `__cfltcvt_init_3` | [库] CRT/STL 运行库代码（161B） | library |
| `0x10014DE0` | 170 | `??0CDebris@@QAE@AAVCMScene@@@Z` | **★★★ `CDebris` 构造函数，取 `CMScene&` 引用 —— 碎片/碎屑特效类，符号名铁证。** | verified |
| `0x10014E90` | 105 | `??1CDebris@@QAE@XZ` | **★★★ `CDebris` 析构，符号名铁证。** 同为 `FUNCTION CHUNK`（宿主 `sub_10014CF0`），master 独立 size=105。 | verified |
| `0x10014F00` | 889 | `?Init@CDebris@@QAEJPBD@Z` | **`CDebris::Init(const char *)`**。asm 第 37038 行有完整函数体： | verified |
| `0x10015280` | 69 | `?Release@CDebris@@QAEJXZ` | 释放碎片对象持有的两块内存：`this->[4]`（`sub_100014D0` 后置 0）；`this->[0xC]`：先 free 其 `+4` 子指针，再把 `+4/+8/+0xC` 清零，然后 free 自身，`this->[0xC]=0`。恒返回 0。 | verified |
| `0x100152D0` | 584 | `?Reset@CDebris@@QAEJXZ` | 碎片（爆散粒子）重置/初始化。① `scene = this->[0]`；`this->[0]->[0xC]`（ObjMgr）→ `[0]`（device）调 `vtbl+0xA4` 取当前渲染状态到 `var_118`；② 两次 `CMScene::GetProjection()`/`CMScene::GetView()` 各拷 16 dword（`rep movsd`）到本地矩阵，再 `sub_1003683B(proj, view, &out)`（D3DX 转调，见小结）合成视图投影；③ 零初始化累加向量 `var_13C/138/134`；④ 若 `this->[0x10]`（粒子数）>0，循环 `n` 次：4 次 `rand()` 拼出两个 `[0,1)` 随机数（乘 `flt_100674D4 = 0.000030518509`＝1/32767，再乘 `flt_100674D0 = 3.1415927`＝π，得 `[0,π)` 角度），`sub_100370FE(&dir, angleX, angleY, 0.0f)`（D3DX 转调）生成方向向量；`rand()*scale*this->[0x14] + scene->[0x20]`（`CMScene::GetNearClip` 的字段，近裁剪面）作初速；`sub_10035D36(&p0,&p1)` 求中点、`sub_10035DC0(projview, &v, ...)` 变换到屏幕空间；把累计偏移加进去；把 5 个 dword（20 字节）`rep movsd` 写入 `this->[0xC]->[4] + i*0x14`。恒返回 0。 | verified |
| `0x10015520` | 2259 | `?Update@CDebris@@QAEJM@Z` | **`CDebris::Update`（碎片/残骸粒子每帧更新）**。64 字节视图矩阵 + **`_rand` 随机散布**。 | verified |
| `0x10015E00` | 265 | `?Render@CDebris@@QAEJXZ` | **asm 里零次出现，无法给出任何摘要。** | verified |
| `0x10015F10` | 23 | `sub_10015F10` | [库] CRT/STL 运行库代码（23B） | library |
| `0x10015F30` | 11 | `sub_10015F30` | 引用 `dword_1007939C`，含 `mp`（有符号比较的奇偶组合）跳转。 | verified |
| `0x10015F40` | 407 | `??0CEffect@@QAE@AAVCMScene@@@Z` | `CEffect` 构造函数。把场景指针存 `+0`；`[+0x10, +0x114)` 共 `0x41` 个 dword 清零； | verified |
| `0x100160E0` | 156 | `??1CEffect@@QAE@XZ` | 先 `CEffect::Release()`，再依次释放 `+4`（map 节点，先 `sub_10016180` 清内容再 `free`）、 | verified |
| `0x10016180` | 234 | `sub_10016180` | **销毁总入口**，9 个调用：`sub_10017750`、`sub_100014D0`、 | verified |
| `0x10016270` | 83 | `?SetBasePath@CEffect@@IAEXPBD@Z` | 效果资源基路径设置。`lstrcpyA(this+0x10, src)` 后 `lstrlenA`，**从串尾向前用 `CharPrevExA` 反向扫描**，遇到 `\`（0x5C）或 `+`（0x2B）就停；停在分隔符上则写 `[eax+1]=0`（保留分隔符），扫到串首则写 `[eax]=0`（整段清空）。即"把路径剥到最后一个分隔符之前"。返回 void。 | verified |
| `0x100162D0` | 123 | `?Init@CEffect@@QAEJPBD@Z` | **`CEffect::Init`** —— `Release()` → 打开 idx → 定位 **`CEffect::SECT_SFXTABLE`** 段 → 拷路径。 | verified |
| `0x10016350` | 197 | `?InitPump@CEffect@@QAEHXZ` | **asm 里零次出现，无法给出任何摘要。** | verified |
| `0x10016420` | 774 | `?AddSfx@CEffect@@IAEJPBDK@Z` | **`CEffect::AddSfx(const char *, unsigned long)`** —— 给特效添加音效。 | verified |
| `0x10016730` | 461 | `?Release@CEffect@@QAEJXZ` | 效果对象全量释放，三段：① 遍历 `this->[0xC]` 的有序链表（`[+4]` 为哨兵头），每个节点用 `this->[8]`（ObjMgr 句柄表）做句柄解析（`sar 4`，**元素步长 0x10**，与 CMObjMgr 的 `sar 2` 不同 → 这是另一张表），对每个子项 `+0x1C` 数组内每 0x1C 字节取 `+0x18` 处句柄调 `CMObjMgr::CloseMObj`；随后 free 该节点的 `+0xC` 数组并置 0；② `sub_10019380(&node, node->[4], node->[4]->[0])` 拆链；③ 遍历 `this->[4]` 链表，对每节点 `+0x1C` 数组（步长 0x1C）取 `+0x18` 句柄再次 `CloseMObj`、free、`sub_100172F0` 迭代器推进、`sub_10017340` 解链；④ 处理 `this->[4]->[0xC]` 的树/链结构，逐节点 `sub_10017750(node->[8])` + free，最后把哨兵自指复位。恒返回 0。 | verified |
| `0x10016900` | 1154 | `?Update@CEffect@@QAEJM@Z` | **`CEffect::Update`（特效每帧更新）**。遍历 `this+0x0C` 容器，对每个成员调 | verified |
| `0x10016D90` | 702 | `?Create@CEffect@@QAE?AV?$Handle@UtagEffect@@@@K@Z` | ★★★ **`CEffect::Create`** —— 创建特效实例并返回 `Handle<tagEffect>`。 | verified |
| `0x10017050` | 131 | `?SetWorldMatrix@CEffect@@QAEJV?$Handle@UtagEffect@@@@AAVMatrix@XMath@@@Z` | 效果句柄解析（表步长 `sar 4`、元素 0x10 字节）→ 得到 effect 节点 `edi`。失败返回 `0x80070006`（`E_HANDLE`）。成功则按 `edi->[4]` 的子对象计数循环，每次从 `edi->[0xC] + i*0x1C + 0x18` 取模型句柄，调 `CMObjMgr::SetWorldMatrix` 批量施加同一矩阵。 | verified |
| `0x100170E0` | 83 | `?SetAlpha@CEffect@@QAEJV?$Handle@UtagEffect@@@@M@Z` | 效果句柄解析（步长 `sar 4`），失败返回 `0x80070006`；成功直接 `effect_node->[8] = alpha(float)`。比 `SetWorldMatrix` 轻得多——只写一个字段，不广播到子模型。 | verified |
| `0x10017140` | 318 | `?Stop@CEffect@@QAEJV?$Handle@UtagEffect@@@@@Z` | **`CEffect::Stop`** —— 用 16/16 句柄在 `this+0x08` 容器定位， | verified |
| `0x10017280` | 104 | `sub_10017280` | 引用 `dword_100793C8`，含 `b`/`nb`/`mp` 条件跳转。 | verified |
| `0x100172F0` | 67 | `sub_100172F0` | 无参清理，引用 `dword_100793C8`。被 `0x10016180`（销毁）与 `0x10017340` 调用。 | verified |
| `0x10017340` | 1030 | `sub_10017340` | **与批次 `f51b3fcdae1d` 的 `0x100038C0` 完全同构**：4 个下游含 | verified |
| `0x10017750` | 59 | `sub_10017750` | [库] CRT/STL 运行库代码（59B） | library |
| `0x10017790` | 613 | `sub_10017790` | 4 参数，2 个下游（`sub_100013F0`、`sub_10017A60`），引用 `dword_100793C8`。 | verified |
| `0x10017A00` | 81 | `sub_10017A00` | 无参复位，引用 `dword_100793C8`。**与 `0x10004310`（54 行！）同长度。** | verified |
| `0x10017A60` | 24 | `sub_10017A60` | 与批次 `f51b3fcdae1d` 的 `0x10007000` 同构 —— 空指针保护 + 拷贝两个 dword。 | verified |
| `0x10017A80` | 476 | `sub_10017A80` | 9 个下游：`sub_100013F0`、`0x10017CF0` ×2、`0x10017C60` ×3、 | verified |
| `0x10017C60` | 65 | `sub_10017C60` | 3 参数转发，被 `0x10017A80` **调用 3 次**。 | verified |
| `0x10017CB0` | 63 | `sub_10017CB0` | 3 参数转发（`be` 条件跳转），被 `0x10017A80` 调用。 | verified |
| `0x10017CF0` | 35 | `sub_10017CF0` | 无参转发，被 `0x10017A80` **调用 2 次**。 | verified |
| `0x10017D20` | 314 | `??0CFlare@@QAE@PAVCMObjMgr@@PAVCMScene@@@Z` | **★★★ `CFlare(CMObjMgr*, CMScene*)` 构造函数，符号名铁证。** | verified |
| `0x10017E60` | 338 | `??1CFlare@@QAE@XZ` | **★★★ `CFlare` 析构，符号名铁证。** | verified |
| `0x10017FC0` | 1080 | `?Open@CFlare@@QAEJPBD@Z` | **`CFlare::Open(const char *)`** —— 光斑资源加载。asm 第 42940 行 | verified |
| `0x10018400` | 129 | `?Release@CFlare@@QAEJXZ` | 光斑释放：先 `CMObjMgr::CloseMObj(this->[4], this->[0x10]->[0])`（句柄取自 `[0x10]` 指针的第一个 dword）；再对 `this->[8]` 与 `this->[0xC]` 两个有序链表各做一遍"摘链 + free + `[+8]` 计数减 1"。恒返回 0。 | verified |
| `0x10018490` | 69 | `?AddCheckObj@CFlare@@QAEJV?$Handle@UtagModel@@@@@Z` | **asm 里零次出现，无法给出任何摘要。** | verified |
| `0x100184E0` | 77 | `?RemoveCheckObj@CFlare@@QAEJV?$Handle@UtagModel@@@@@Z` | **asm 里零次出现，无法给出任何摘要。** | verified |
| `0x10018530` | 28 | `?SetPos@CFlare@@QAEJVVector3@XMath@@@Z` | 极简 setter：`v = this->[0x14]`（`Vector3*`）；`v->x/y/z = arg`（`retn 0Ch`，按值传 3 个 float）。恒返回 0。 | verified |
| `0x10018550` | 3214 | `?Update@CFlare@@QAEJM@Z` | **`CFlare::Update`（光晕每帧更新，本项目最大业务函数之一）**。 | verified |
| `0x100191E0` | 390 | `?Render@CFlare@@QAEJXZ` | **`CFlare::Render`** —— 设设备状态（`vt+0xC8` = `SetRenderState`）→ 取视图矩阵 → | verified |
| `0x10019370` | 15 | `sub_10019370` | **链表头节点摘出（pop_front）**：`this->head` 更新为 `head->next`，原节点写回出参。 | verified |
| `0x10019380` | 68 | `sub_10019380` | **侵入式双向链表的区间删除**（本批语义最完整的算法）。完整逻辑： | verified |
| `0x100193D0` | 32 | `sub_100193D0` | **资源对象构造**： | verified |
| `0x100193F0` | 100 | `sub_100193F0` | **析构**，带 SEH 框架（`__unwind { // SEH_100193F0 }` + | verified |
| `0x10019460` | 46 | `sub_10019460` | **引用计数递减 + 归零销毁**（本批第二个最清晰的函数）： | verified |
| `0x10019490` | 159 | `sub_10019490` | **从文件加载资源**（含 SEH，`FUNCTION CHUNK AT 100661D0`）： | verified |
| `0x10019530` | 119 | `sub_10019530` | 拿一条文件记录（`[ebx+0Ch]` = D3DX 文件对象，`[ebx+10h]` = 尺寸）， | verified |
| `0x100195B0` | 27 | `sub_100195B0` | 若 `[ecx+4]` 非空，取它的 vtable 调 `+8`（Release）并置 0。 | verified |
| `0x100195D0` | 20 | `sub_100195D0` | `[ecx+4]` 已有对象就返回 0，否则用 `ecx+0x28` 作为文件记录建一次。 | verified |
| `0x100195F0` | 25 | `sub_100195F0` | 双跳：`[[ecx]]` → 再取 `[eax]` 的 vtable → 调 `+0xF4`，把 `[ecx+4]` 和参数一起传下去。 | verified |
| `0x10019610` | 32 | `sub_10019610` | `__cdecl` 无参，带一次性标志 `byte_100797EC`（bit0），注册 `nullsub_5` 到 `_atexit`。 | verified |
| `0x10019630` | 345 | `sub_10019630` | `CMObjMgr` 的**清空/析构核心**：先 `sub_100197B0`（释放所有模型）， | verified |
| `0x10019790` | 22 | `sub_10019790` | 只在 `[ecx]==0` 时安装设备指针并调 `[eax]->vtable+4`（AddRef）。 | verified |
| `0x100197B0` | 431 | `sub_100197B0` | 遍历 `+0x38` 的模型 map，对每个节点的 `+0x1C` 句柄做「有效则析构+free+置空」， | verified |
| `0x10019960` | 464 | `sub_10019960` | **本批最核心的业务函数**。按文件名在 map 里查/插入模型： | verified |
| `0x10019B30` | 99 | `sub_10019B30` | 句柄解析成功则 `SetDeviceOnTarget`，失败则对 `[ecx+0]` 的设备做 `vtable+0xF4` 调用。 | verified |
| `0x10019BA0` | 216 | `sub_10019BA0` | **删除模型**：句柄无效返回 `0x80004005`（E_FAIL）；有效则先从 map 里摘节点、 | verified |
| `0x10019C80` | 176 | `sub_10019C80` | 设备失效处理：遍历模型 map，对每个模型的槽调 `ReleaseSlotDevice`， | verified |
| `0x10019D30` | 153 | `sub_10019D30` | 设备恢复：先 `Init` 安装设备，再遍历模型 map 对每个槽 `EnsureSlotCreated` 重建资源。 | verified |
| `0x10019DD0` | 663 | `sub_10019DD0` | RB 树插入 + 平衡。先在树里做 `__strcmpi` 比较下降找插入点， | verified |
| `0x1001A070` | 1074 | `sub_1001A070` | RB 树删除 + 平衡。含「两孩子」情形找后继、颜色重染、四种旋转修复， | verified |
| `0x1001A4B0` | 67 | `sub_1001A4B0` | 标准 RB 树后继查找（有右孩子取最左，否则上溯）。 | verified |
| `0x1001A500` | 22 | `sub_1001A500` | 8 字节结构赋值（4B 迭代器 + 1B bool）。 | verified |
| `0x1001A520` | 157 | `sub_1001A520` | VC6 COW 字符串赋值：检查 `_Xlen`、refcount 为 1 时原地改，否则重分配 + `rep movs`。 | verified |
| `0x1001A5C0` | 67 | `sub_1001A5C0` | 后序递归销毁整棵子树，逐节点析构 string 再 `free`。 | verified |
| `0x1001A610` | 607 | `sub_1001A610` | `insert` 的底层：分配 0x24 节点、按 hint 位置插入、再做 RB 修复。**节点大小 0x24 = 36 B**。 | verified |
| `0x1001A870` | 82 | `sub_1001A870` | 左旋。 | verified |
| `0x1001A8D0` | 25 | `sub_1001A8D0` | 沿左孩子下降至最左节点（`minimum`）。 | verified |
| `0x1001A8F0` | 86 | `sub_1001A8F0` | 右旋。 | verified |
| `0x1001A950` | 86 | `sub_1001A950` | 找第一个不「小于」给定键的节点。 | verified |
| `0x1001A9B0` | 27 | `sub_1001A9B0` | 分配 0x24 节点头，直接写 `[+4]`/`[+20h]`（父/颜色），不初始化值。 | verified |
| `0x1001A9D0` | 81 | `sub_1001A9D0` | 前驱查找。 | verified |
| `0x1001AA30` | 338 | `sub_1001AA30` | COW 字符串深拷贝/预留：分配新缓冲、`memcpy`、refcount 置 1。 | verified |
| `0x1001AB90` | 17 | `sub_1001AB90` | 写长度并补 NUL。 | verified |
| `0x1001ABB0` | 213 | `sub_1001ABB0` | 字符串销毁：refcount 减，为 0/0xFF 时 free。 | verified |
| `0x1001AC90` | 19 | `sub_1001AC90` | `[ecx+4]` 为 0 返回 0，否则 `(end - begin) >> 2`。 | verified |
| `0x1001ACB0` | 50 | `sub_1001ACB0` | **句柄生成器**：全局 `dword_100793D0` 自增，超过 `0xFFFF` 回绕到 **1**（0 保留）， | verified |
| `0x1001ACF0` | 32 | `sub_1001ACF0` | 与 `0x10019610` 完全同构的一次性 `_atexit` 注册桩（同用 `byte_100797EC` bit0， | verified |
| `0x1001AD10` | 54 | `sub_1001AD10` | 键比较器：`__strcmpi(a,b) < 0`，空指针用 `byte_100683F0`（4 个 0 字节）当空串。 | verified |
| `0x1001AD50` | 237 | `sub_1001AD50` | 清空整棵树：`_Destroy` 子树、重置哨兵（`mov [ecx+4],eax / mov [eax],eax / mov [eax+8],eax`）、 | verified |
| `0x1001AE40` | 30 | `sub_1001AE40` | 析构节点，`arg_0 & 1` 时 free。 | verified |
| `0x1001AE60` | 95 | `sub_1001AE60` | 释放 4 块烘焙缓冲：`+0`、`+8`、`+0x10`、`+0x18`，各自非空则 free 并置 0。 | verified |
| `0x1001AEC0` | 1166 | `sub_1001AEC0` | 从 D3DX 动画集读出全部关键帧并按**四种通道类型**烘成 4 组 SOA 数组。 | verified |
| `0x1001B350` | 1286 | `sub_1001B350` | 给定时间 `t`（秒），在已烘好的关键帧数组里做**线性插值采样**，输出 4×4 矩阵。 | verified |
| `0x1001B860` | 298 | `sub_1001B860` | 深拷贝 4 组烘焙数组（每组先存数量再 `malloc` 再 `rep movs`）， | verified |
| `0x1001B990` | 40 | `sub_1001B990` | 重置状态：`+0x40` = 参数（循环标志），`+0x44/+0x48/+0x4C` 清零（当前时间/帧）， | verified |
| `0x1001B9C0` | 113 | `sub_1001B9C0` | **指针数组批量析构 + 压缩** —— 遍历 `[+0x44, +0x48)` 区间， | verified |
| `0x1001BA40` | 451 | `sub_1001BA40` | **本批唯一有 13 处虚调用的函数**： | verified |
| `0x1001BC10` | 733 | `sub_1001BC10` | 容器/字符串键索引操作。调 `sub_1001AEC0`/`sub_1001AE60`/`sub_100043A0`/ | verified |
| `0x1001BEF0` | 66 | `sub_1001BEF0` | ★★ **批量重解析树引用** —— 遍历 `[+0x44, +0x48)`，对每个元素取 `+0x20` 作为**名字**， | verified |
| `0x1001BF40` | 46 | `sub_1001BF40` | 遍历 `[edi+0x44]..[edi+0x48]` 区间，把 `arg_0` 写进 `[edi+0x54]`（设置插值系数）。 | verified |
| `0x1001BF70` | 64 | `sub_1001BF70` | ★ **关键帧线性插值**：`[edi+0x50]` 分支（0/1/其他）， | verified |
| `0x1001BFB0` | 35 | `sub_1001BFB0` | **完整读出的 3 值状态机**： | verified |
| `0x1001BFE0` | 523 | `sub_1001BFE0` | 与 `0x1001BC10` 同族容器操作。开头 **`repne scasb`（`strlen` 内联）** → 处理字符串键。 | verified |
| `0x1001C1F0` | 32 | `sub_1001C1F0` | [库] CRT/STL 运行库代码（32B） | library |
| `0x1001C210` | 255 | `sub_1001C210` | **构造 + 字符串拷贝 + 大范围清零**（本批信息量最大的函数）： | verified |
| `0x1001C370` | 80 | `sub_1001C370` | ★★ **按名字在树中深度优先查找**：节点名在 **`+0xD0`**， | verified |
| `0x1001C3C0` | 609 | `sub_1001C3C0` | ★★ **该类拷贝构造/递归深拷贝**：逐段拷 `+0x84..+0xC4`（共 `0x44`=68 字节）， | verified |
| `0x1001C630` | 59 | `sub_1001C630` | 若 `+0xCC` 非空则虚调用 `(*vtable[0])(ptr, 1)`（标量删除析构）并置空；`+0xC8` 同样处理。返回 0。 | verified |
| `0x1001C670` | 47 | `sub_1001C670` | 循环：把 `[ebx+4]` 起 **16 个 dword（`rep movsd ecx=10h`）** 拷到 `[ebx+0x44]`，然后递归处理 `[ebx+0xCC]`，再沿 `[ebx+0xC8]` 链继续（`mov ebx,[ebx+0C8h]`、`jnz`）。 | verified |
| `0x1001C6A0` | 58 | `sub_1001C6A0` | [库] CRT/STL 运行库代码（58B） | library |
| `0x1001C6E0` | 59 | `sub_1001C6E0` | 把目标结构写成**行主序 4×4 单位矩阵**。对角线 4 个元素置 **`0x3F800000` = 1.0f**，其余 12 个字段清零。 | verified |
| `0x1001C720` | 434 | `sub_1001C720` | 由 **fov（`arg_0`）**、**aspect（`arg_4`）**、**near/far 相关（`arg_8`/`arg_C`）** 构建透视投影矩阵。 | verified |
| `0x1001C8E0` | 374 | `sub_1001C8E0` | 取 4 个点的矩阵变换：`rep movsd ecx=10h`（16 dword 矩阵）→ 3 次 `fld/fmul/faddp` 做**点×矩阵**的行点积 → 结果存 `[ecx+8]`，再与 `[edx]` 比较（视锥/包围盒测试）。 | verified |
| `0x1001CA60` | 401 | `??0CMScene@@QAE@AAVCMObjMgr@@@Z` | **★★★ `CMScene(CMObjMgr&)` 构造函数，符号名铁证。** | verified |
| `0x1001CC00` | 155 | `??1CMScene@@QAE@XZ` | **★★★ `CMScene` 析构，符号名铁证。** | verified |
| `0x1001CCA0` | 234 | `sub_1001CCA0` | ★ **STL 容器 `clear()`（线程安全）**：加锁 → 递归释放红黑树节点 → 重置。 | verified |
| `0x1001CD90` | 234 | `sub_1001CD90` | 同上（另一容器），调 `sub_1001E4A0`（递归删除）、`sub_1001D840`、`sub_1001E050`。 | verified |
| `0x1001CE80` | 82 | `?SetProjection@CMScene@@QAEHMMMM@Z` | 透视投影设置。先把 4 个参数分别存进 `this+0x28`(near)、`+0x2C`(far)、`+0x20`(?)、`+0x24`(?)——注意 `+0x20/+0x24` 与 `CMScene::GetNearClip/GetFarClip` 读取的偏移一致，故 `+0x20=nearClip`、`+0x24=farClip`，而 `+0x28/+0x2C` 存的是本次入参（按 `MMMM` 签名 = fov/aspect/near/far 的另一种排列）；随后 `sub_10037222(this+0x14 /*投影矩阵*/, fov, aspect, near, far)` 构造矩阵，再 `sub_1001C720(this+0x10, ...)` 同步给渲染侧。恒返回 0。 | verified |
| `0x1001CEE0` | 25 | `?SetView@CMScene@@QAEHABVMatrix@XMath@@@Z` | `rep movsd` 16 个 dword（64 字节 4x4 矩阵）从 `arg` 拷到 `this->[0x18]`（与 `CMScene::GetView` 返回 `[ecx+18h]` 一致）。恒返回 0。 | verified |
| `0x1001CF00` | 4 | `?GetView@CMScene@@QAEABVMatrix@XMath@@XZ` | `return this->m_viewMatrix;`（`+0x18`）。 | verified |
| `0x1001CF10` | 346 | `?AddObj@CMScene@@QAEHV?$Handle@UtagModel@@@@HMMM@Z` | 向场景对象表插入。先判空句柄（返回 -1），构造 5 dword 的查询键 + 4 个 float 的位置参数，在 `_Tree` 中按 `[esi+0xC]`（key）**二叉查找定位插入点**（`setb al` 比较、左右分支），再插入。 | verified |
| `0x1001D070` | 247 | `?RemoveObj@CMScene@@QAEHV?$Handle@UtagModel@@@@@Z` | 从场景移除对象：用 `sub_1001E8B0`/`sub_1001E830` 定位 `_Tree` 中的区间（lower_bound/upper_bound），遍历该区间逐个 `sub_1001E580`（析构）或 `sub_1001E4A0` + `sub_100014D0`（释放），最后调 `sub_1001D840`/`sub_1001E050` 做 `_Tree` erase。 | verified |
| `0x1001D170` | 88 | `?GetLevel@CMScene@@QAEHV?$Handle@UtagModel@@@@@Z` | 按句柄查该对象的「层级」值。`sub_1001E830` 定位后比对 key，命中则返回 `[node+0x10]`，未命中或越界返回 `-1`。 | verified |
| `0x1001D1D0` | 915 | `?Update@CMScene@@QAEHXZ` | 场景主更新。遍历对象表，对每个句柄调 `CMObjMgr::GetMObjPtr` 解析（**世代校验**），取对象的 `+0x10`（5 dword）与 `+0x0C`（16 dword = 矩阵）快照，累加 `+0x6C` 的三个 float 平移量，写回变换；处理 `+0x78` 字段；调 `sub_1001C8E0`（包围盒更新）、`sub_1001D730`（拷贝）、`sub_1001D770`。 | verified |
| `0x1001D570` | 275 | `?Render@CMScene@@QAEHXZ` | **`CMScene::Render`** —— 取 `CMScene+0x0C` 的 CMObjMgr，`SetBaseState()` 后 | verified |
| `0x1001D690` | 12 | `?FogEnable@CMScene@@QAEHH@Z` | `this->m_nFogEnable = arg; return 0;` | verified |
| `0x1001D6A0` | 138 | `?SetFogParam@CMScene@@QAEHV?$Handle@UtagModel@@@@HPAM11@Z` | 雾参数设置。先用 `sub_1001E460(&node, &handleKey)` 在 `this->[8]` 容器里查句柄 `arg_0` 对应节点；`arg_4` 存进 `node+0x14`；`arg_8/arg_C/arg_10` 三个 `float*` **非空才解引用**并按序写入 `node+0x18/+0x1C/+0x20`（即"只更新显式给出的分量"，允许传 NULL 跳过）。查不到返回 `-1`，否则 0。 | verified |
| `0x1001D730` | 49 | `sub_1001D730` | 从 `[arg0, arg4)` 逐元素（8 字节）拷到 `this+8` 的缓冲，更新 `[this+8] = 新尾`。 | verified |
| `0x1001D770` | 206 | `sub_1001D770` | **STL 红黑树 `erase(range)`** —— 遍历区间节点，对每个节点值调 `sub_1001DCA0` | verified |
| `0x1001D840` | 67 | `sub_1001D840` | `_Tree` 迭代器前进。有**两套分支**：若当前结点右子树非空（`[eax+8] != head`）则取右子树最左结点；否则向上回溯直到「当前是父的左孩子」。 | verified |
| `0x1001D890` | 1030 | `sub_1001D890` | **STL 红黑树插入/旋转**（含加锁与自递归）。与 nil 哨兵 `dword_100793D8` 比对。 | verified |
| `0x1001DCA0` | 59 | `sub_1001DCA0` | [库] CRT/STL 运行库代码（59B） | library |
| `0x1001DCE0` | 145 | `sub_1001DCE0` | 分配 **28 字节（`0x1C`）** 的 `_Tree` 头结点，在 `std::_Lockit` 保护下初始化全局链表头 `dword_100793D8` 与计数 `dword_100793D4`（首次为 0 才挂头），然后分配结点并把 `[node]=node`、`[node+8]=node`（**自环 = 空树**）。 | verified |
| `0x1001DD80` | 616 | `sub_1001DD80` | ★ **树节点分配（`0x1C`=28 字节）**：`+0x04` 与 `+0x18` 为已知字段，`+0x18` 清零。 | verified |
| `0x1001DFF0` | 81 | `sub_1001DFF0` | 与 `0x1001D840` 镜像：若 `[node+0x18]` 非零 或 `[node+4]->[4] != node`（非根），走**左子树最右**；否则取 `[node]` 子树一路向右。 | verified |
| `0x1001E050` | 1030 | `sub_1001E050` | 标准红黑树 `erase`：先 `sub_1001D840`（迭代器++）取后继，`_Lockit` 加锁，重挂父/子指针，处理根替换，最后按颜色做 rebalance（左旋/右旋递归），更新计数 `[edi+0xC]--`。 | verified |
| `0x1001E460` | 51 | `sub_1001E460` | `std::map` 的 `lower_bound`：`this=[ecx+4]` 取树根，沿 `[eax]/[eax+8]` 左右子树下行，`cmp [eax+0Ch], key` 比较键，返回插入点前驱。 | verified |
| `0x1001E4A0` | 59 | `sub_1001E4A0` | 递归销毁整棵子树：对每个节点先递归 `[esi+8]`(右子)，再 `sub_100014D0` 释放节点，`[esi]`(左子) 继续；以 `dword_100793E0` 哨兵为终止。 | verified |
| `0x1001E4E0` | 145 | `sub_1001E4E0` | `std::map` 构造：分配 `0x28`(40) 字节头节点，`_Lockit` 加锁保护哨兵 `dword_100793E0` 的首次初始化，`[esi+24h]=1`（红/黑标志位，此为头节点标记），`dword_100793DC` 计数器 +1，再分配第二个 0x28 节点做 `_Head` 并自环。 | verified |
| `0x1001E580` | 25 | `sub_1001E580` | 沿 `[ecx]` 链一直走到哨兵 `dword_100793E0`，把最后一个有效节点写回 `[arg_0]`；erase 后的迭代器修复。 | verified |
| `0x1001E5A0` | 25 | `sub_1001E5A0` | 与 `0x1001E580` 同构，但哨兵换成 `dword_100793D8`（**第二棵容器**，说明 CMScene 内有 map 与 set 两套容器）。 | verified |
| `0x1001E5C0` | 613 | `sub_1001E5C0` | `std::_Tree::insert` 的完整红黑树插入+再平衡（左旋/右旋四类情形、父/叔/祖父着色）。**并直接给出 CMScene 容器节点布局**：`+0`left / `+4`parent / `+8`right / `+0Ch` 键（`Handle` dword）/ `+0Ch..+24h` 值块 24 B / `+24h` 颜色，节点 0x28=40 B。`[ebx+0Ch]` 是本容器元素计数。 | verified |
| `0x1001E830` | 45 | `sub_1001E830` | 从 `[ecx+4]` 的 `[eax+4]`（根）开始按 `cmp [ecx+0Ch], key` 下行的查找变体（`GetLevel`/`RemoveObj` 用）。 | verified |
| `0x1001E860` | 67 | `sub_1001E860` | 红黑树前驱 `--it`：有左子则取左子树最右，否则向上找第一个"我是右子"的父节点；哨兵 `dword_100793D8`。 | verified |
| `0x1001E8B0` | 45 | `sub_1001E8B0` | 查找最后一个 `键 <= key` 的节点（`jnb` 反向分支），与 `0x1001E460` 的 lower_bound 互为镜像。 | verified |
| `0x1001E8E0` | 81 | `sub_1001E8E0` | 红黑树后继 `++it`：有右子取右子树最左，否则向上回溯；哨兵 `dword_100793E0`。 | verified |
| `0x1001E940` | 29 | `sub_1001E940` | 若 dst 非空，从 src 拷贝 3 个 dword（12 B），逐 dword `mov`。 | verified |
| `0x1001E960` | 24 | `sub_1001E960` | 若 dst 非空，`rep movsd` 拷贝 6 个 dword（24 B）——正是上面 `0x1001E5C0` 里 map 的值块宽度（键 +20 B 值）。 | verified |
| `0x1001E980` | 32 | `sub_1001E980` | CRT `_onexit` 注册：`test al, byte_100797EC` 做一次性守卫，然后 `_atexit(nullsub_5)`。 | verified |
| `0x1001E9A0` | 156 | `??0_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit构造 | library |
| `0x1001EA3C` | 21 | `??1_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit 析构 | library |
| `0x1001EA51` | 90 | `?_Xlen@std@@YAXXZ` | [库] std::_Xlen | library |
| `0x1001EAAB` | 100 | `sub_1001EAAB` | `std::logic_error` 构造：`??0exception@@QAE@ABQBD@Z` 建基类，再 `basic_string::assign` 填消息，最后安装 `??_7logic_error@std@@6B@` vftable；带 `__EH_prolog` 展开。 | verified |
| `0x1001EB0F` | 13 | `sub_1001EB0F` | 13 字节短桩，宿主块 `sub_1001EAD2`。与相邻的 `?what@exception@@UBEPBDXZ` 同族 —— **VC6 `std::exception` 基类族**。 | verified |
| `0x1001EB1C` | 29 | `sub_1001EB1C` | 29 字节短桩，与下两条同一小簇（`0x1001EB1C`/`0x1001EB76`/`0x1001EC2C`/`0x1001EC49`/`0x1001ED14`/`0x1001ED31`/`0x1001FE9E` 全在 28~29 B 区间，形态高度一致）。 | verified |
| `0x1001EB39` | 61 | `unknown_libname_1` | [库] CRT/STL 运行库代码（61B） | library |
| `0x1001EB76` | 28 | `sub_1001EB76` | 同簇成员（28 B）。 | verified |
| `0x1001EB92` | 93 | `sub_1001EB92` | `std::logic_error` 拷贝构造：`??0exception@@QAE@ABV0@@Z` + 字符串 `assign` + vftable 安装。 | verified |
| `0x1001EBEF` | 61 | `unknown_libname_2` | [库] CRT/STL 运行库代码（61B） | library |
| `0x1001EC2C` | 29 | `sub_1001EC2C` | 同簇成员。 | verified |
| `0x1001EC49` | 28 | `sub_1001EC49` | 同簇成员。 | verified |
| `0x1001EC65` | 24 | `sub_1001EC65` | `std::length_error` 构造：转调 `0x1001EB92` 后换上 `??_7length_error@std@@6B@` vftable。 | verified |
| `0x1001EC7D` | 90 | `?_Xran@std@@YAXXZ` | [库] std::_Xran | library |
| `0x1001ECD7` | 61 | `unknown_libname_3` | [库] CRT/STL 运行库代码（61B） | library |
| `0x1001ED14` | 29 | `sub_1001ED14` | 同簇成员。 | verified |
| `0x1001ED31` | 28 | `sub_1001ED31` | 同簇成员。 | verified |
| `0x1001ED4D` | 24 | `sub_1001ED4D` | `std::length_error` 的另一个构造变体（同一 `0x1001EB92` 转调，`.rdata` 另有一槽）。 | verified |
| `0x1001ED65` | 206 | `?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAEAAV12@ABV12@II@Z` | [库] CRT/STL 运行库代码（206B） | library |
| `0x1001EE33` | 103 | `?erase@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAEAAV12@II@Z` | [库] CRT/STL 运行库代码（103B） | library |
| `0x1001EE9A` | 42 | `unknown_libname_4` | [库] CRT/STL 运行库代码（42B） | library |
| `0x1001EEC4` | 12 | `sub_1001EEC4` | 纯 `_atexit(nullsub_5)` 调用，无守卫。 | verified |
| `0x1001EEDC` | 1 | `nullsub_9` | [跳板] 转发到目标函数（1B） | thunk |
| `0x1001EEDD` | 126 | `__onexit` | [库] CRT/STL 运行库代码（126B） | library |
| `0x1001EF5B` | 18 | `_atexit` | [库] CRT/STL 运行库代码（18B） | library |
| `0x1001EF6D` | 47 | `___onexitinit` | [库] CRT/STL 运行库代码（47B） | library |
| `0x1001EF9C` | 233 | `sub_1001EF9C` | [库] CRT/STL 运行库代码（233B） | library |
| `0x1001F085` | 18 | `_malloc` | [库] CRT/STL 运行库代码（18B） | library |
| `0x1001F097` | 44 | `__nh_malloc` | [库] CRT/STL 运行库代码（44B） | library |
| `0x1001F0C3` | 252 | `sub_1001F0C3` | [库] CRT/STL 运行库代码（252B） | library |
| `0x1001F1BF` | 37 | `_div` | [库] CRT/STL 运行库代码（37B） | library |
| `0x1001F1E4` | 23 | `sub_1001F1E4` | CRT `__cinit` 的浮点环境初始化：`__cfltcvt_init_4` → `__ms_p5_mp_test_fdiv`（探测 FDIV bug，结果存 `dword_10079408`）→ `__setdefaultprecision` → `fnclex`。 | verified |
| `0x1001F1FB` | 56 | `__cfltcvt_init_4` | [库] CRT/STL 运行库代码（56B） | library |
| `0x1001F233` | 7 | `__purecall` | [库] CRT/STL 运行库代码（7B） | library |
| `0x1001F23C` | 45 | `?_JumpToContinuation@@YGXPAXPAUEHRegistrationNode@@@Z` | [库] CRT/STL 运行库代码（45B） | library |
| `0x1001F270` | 7 | `sub_1001F270` | [库] CRT/STL 运行库代码（7B） | library |
| `0x1001F277` | 7 | `sub_1001F277` | [库] CRT/STL 运行库代码（7B） | library |
| `0x1001F27E` | 79 | `?_UnwindNestedFrames@@YGXPAUEHRegistrationNode@@PAUEHExceptionRecord@@@Z` | [库] CRT/STL 运行库代码（79B） | library |
| `0x1001F2CD` | 54 | `___CxxFrameHandler` | [库] CRT/STL 运行库代码（54B） | library |
| `0x1001F303` | 84 | `?_CallCatchBlock2@@YAPAXPAUEHRegistrationNode@@PBU_s_FuncInfo@@PAXHK@Z` | [库] _CallCatchBlock2 | library |
| `0x1001F357` | 37 | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX2@Z` | [库] CatchGuardHandler | library |
| `0x1001F37C` | 182 | `?_CallSETranslator@@YAHPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2PBU_s_FuncInfo@@H1@Z` | [库] _CallSETranslator | library |
| `0x1001F432` | 117 | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUTranslatorGuardRN@@PAX2@Z` | [库] TranslatorGuardHandler | library |
| `0x1001F4A7` | 123 | `?_GetRangeOfTrysToCheck@@YAPBU_s_TryBlockMapEntry@@PBU_s_FuncInfo@@HHPAI1@Z` | [库] _GetRangeOfTrysToCheck | library |
| `0x1001F524` | 32 | `__global_unwind2` | [库] CRT/STL 运行库代码（32B） | library |
| `0x1001F544` | 34 | `__unwind_handler` | [库] CRT/STL 运行库代码（34B） | library |
| `0x1001F566` | 104 | `__local_unwind2` | [库] CRT/STL 运行库代码（104B） | library |
| `0x1001F5CE` | 35 | `__abnormal_termination` | [库] CRT/STL 运行库代码（35B） | library |
| `0x1001F5F1` | 9 | `__NLG_Notify1` | [库] CRT/STL 运行库代码（9B） | library |
| `0x1001F5FA` | 24 | `__NLG_Notify` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1001F614` | 39 | `__ftol` | [库] CRT/STL 运行库代码（39B） | library |
| `0x1001F63B` | 87 | `_atof` | [库] CRT/STL 运行库代码（87B） | library |
| `0x1001F6A0` | 10 | `_fmod` | [库] CRT/STL 运行库代码（10B） | library |
| `0x1001F6AA` | 10 | `__CIfmod` | [库] CRT/STL 运行库代码（10B） | library |
| `0x1001F6B4` | 30 | `fFMOD` | [库] CRT/STL 运行库代码（30B） | library |
| `0x1001F6F0` | 188 | `_strchr` | [库] CRT/STL 运行库代码（188B） | library |
| `0x1001F7AC` | 164 | `_strtok` | [库] CRT/STL 运行库代码（164B） | library |
| `0x1001F850` | 34 | `_rand` | [库] CRT/STL 运行库代码（34B） | library |
| `0x1001F872` | 139 | `_atol` | [库] CRT/STL 运行库代码（139B） | library |
| `0x1001F8FD` | 11 | `_atoi` | [库] CRT/STL 运行库代码（11B） | library |
| `0x1001F910` | 165 | `_memchr` | [库] CRT/STL 运行库代码（165B） | library |
| `0x1001F9C0` | 821 | `_memcpy` | [库] CRT/STL 运行库代码（821B） | library |
| `0x1001FCF5` | 217 | `__CRT_INIT@12` | [库] CRT/STL 运行库代码（217B） | library |
| `0x1001FDCE` | 157 | `DllEntryPoint` | [库] CRT/STL 运行库代码（157B） | library |
| `0x1001FE6B` | 51 | `__amsg_exit` | [库] CRT/STL 运行库代码（51B） | library |
| `0x1001FE9E` | 28 | `sub_1001FE9E` | 同簇成员。 | verified |
| `0x1001FEBA` | 61 | `??0exception@@QAE@ABQBD@Z` | [库] exception::exception构造 | library |
| `0x1001FEF7` | 74 | `??0exception@@QAE@ABV0@@Z` | [库] exception::exception构造 | library |
| `0x1001FF41` | 22 | `sub_1001FF41` | `std::exception` 析构：装回 `??_7exception@@6B@` vftable，若 `[ecx+8]` 非空则释放 `[ecx+4]` 的消息缓冲。 | verified |
| `0x1001FF57` | 13 | `?what@exception@@UBEPBDXZ` | **★★ `std::exception::what() const` —— 符号名铁证，是 VC6 静态 STL 的异常基类成员。** | verified |
| `0x1001FF64` | 41 | `??1type_info@@UAE@XZ` | [库] type_info::type_info 析构 | library |
| `0x1001FF8D` | 28 | `??_Gtype_info@@UAEPAXI@Z` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1001FFB0` | 123 | `_strlen` | [库] CRT/STL 运行库代码（123B） | library |
| `0x1002002C` | 31 | `__EH_prolog` | [库] CRT/STL 运行库代码（31B） | library |
| `0x1002004B` | 58 | `__CxxThrowException@8` | [库] CRT/STL 运行库代码（58B） | library |
| `0x10020090` | 821 | `_memcpy_0` | [库] CRT/STL 运行库代码（821B） | library |
| `0x100203C5` | 45 | `__cinit` | [库] CRT/STL 运行库代码（45B） | library |
| `0x100203F2` | 17 | `_exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10020403` | 17 | `__exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10020414` | 15 | `__cexit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x10020423` | 163 | `_doexit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x100204C8` | 9 | `__lockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x100204D1` | 9 | `__unlockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x100204DA` | 26 | `__initterm` | [库] CRT/STL 运行库代码（26B） | library |
| `0x100204F4` | 815 | `sub_100204F4` | [库] CRT/STL 运行库代码（815B） | library |
| `0x10020823` | 238 | `sub_10020823` | [库] CRT/STL 运行库代码（238B） | library |
| `0x10020911` | 45 | `sub_10020911` | ★ **与 Iks2DGrp 的 `0x620A2344` 逐字节同构**： | verified |
| `0x1002093E` | 328 | `sub_1002093E` | [库] CRT/STL 运行库代码（328B） | library |
| `0x10020A86` | 93 | `sub_10020A86` | [库] CRT/STL 运行库代码（93B） | library |
| `0x10020AE3` | 168 | `sub_10020AE3` | [库] CRT/STL 运行库代码（168B） | library |
| `0x10020B8B` | 72 | `___sbh_heap_init` | [库] CRT/STL 运行库代码（72B） | library |
| `0x10020BD3` | 43 | `___sbh_find_block` | [库] CRT/STL 运行库代码（43B） | library |
| `0x10020BFE` | 809 | `sub_10020BFE` | [库] CRT/STL 运行库代码（809B） | library |
| `0x10020F27` | 777 | `___sbh_alloc_block` | [库] CRT/STL 运行库代码（777B） | library |
| `0x10021230` | 177 | `___sbh_alloc_new_region` | [库] CRT/STL 运行库代码（177B） | library |
| `0x100212E1` | 251 | `___sbh_alloc_new_group` | [库] CRT/STL 运行库代码（251B） | library |
| `0x100213DC` | 758 | `___sbh_resize_block` | [库] CRT/STL 运行库代码（758B） | library |
| `0x100216D2` | 324 | `sub_100216D2` | **★★★ VC6 CRT 的 `_heap_init()` —— 堆子系统首次初始化，铁证。** | verified |
| `0x10021816` | 86 | `sub_10021816` | [库] CRT/STL 运行库代码（86B） | library |
| `0x1002186C` | 194 | `sub_1002186C` | [库] CRT/STL 运行库代码（194B） | library |
| `0x1002192E` | 87 | `sub_1002192E` | VC6 小堆 `__sbh` 的**指针→区段(region)反查**：沿自环链表 `off_10071438` 遍历，比较 `[ecx+10h]`(lo) / `[ecx+14h]`(hi) 命中区间；再用 `test al,0Fh`（须 16 字节对齐）、`and esi,0FFFh` / `cmp esi,100h`（须过前 0x100 字节头）校验，返回页基址 `(ptr&0xF000)+((ptr&0xFFF)-0x100)>>4 + 8`。 | verified |
| `0x10021985` | 69 | `sub_10021985` | `__sbh` 页回收记账：把释放的块数加进页条目 `[eax]`，标记 `[eax+4]=0xF1`；当 `[eax]==0xF0` 时把全局计数器 `dword_10079464` 加 1，累计到 `0x20`(32) 就调 `0x1002186C` 归还页。 | verified |
| `0x100219CA` | 520 | `sub_100219CA` | [库] CRT/STL 运行库代码（520B） | library |
| `0x10021BD2` | 292 | `sub_10021BD2` | `__sbh` 分配路径：`[ecx]`=空闲链头、`[ecx+4]`=剩余计数，向上取 `+0F8h`(248) 为区段边界；`[edi]=len` 打标记、维护 `[ecx+4]`，超界则 `and [ecx+4],0` 并把 `[ecx]` 重挂到 `[ecx+8]`。 | verified |
| `0x10021CF6` | 169 | `sub_10021CF6` | `__sbh` 释放 + 合并：`byte ptr [edx]` 是块计数，`sub eax,[edi+10h] / sar eax,0Ch` 定位页条目（`+18h` 起、8 字节步长），合并时把相邻空闲块计数相加并置 `[edi+4]=0F1h`。 | verified |
| `0x10021D9F` | 41 | `__mtinitlocks` | [库] CRT/STL 运行库代码（41B） | library |
| `0x10021DC8` | 108 | `__mtdeletelocks` | [库] CRT/STL 运行库代码（108B） | library |
| `0x10021E34` | 97 | `__lock` | [库] CRT/STL 运行库代码（97B） | library |
| `0x10021E95` | 21 | `__unlock` | [库] CRT/STL 运行库代码（21B） | library |
| `0x10021EB4` | 189 | `__except_handler3` | [库] CRT/STL 运行库代码（189B） | library |
| `0x10021F71` | 27 | `__seh_longjmp_unwind@4` | [库] CRT/STL 运行库代码（27B） | library |
| `0x10021F8C` | 27 | `__callnewh` | [库] CRT/STL 运行库代码（27B） | library |
| `0x10021FA7` | 18 | `__setdefaultprecision` | [库] CRT/STL 运行库代码（18B） | library |
| `0x10021FB9` | 62 | `__ms_p5_test_fdiv` | [库] CRT/STL 运行库代码（62B） | library |
| `0x10021FF7` | 41 | `__ms_p5_mp_test_fdiv` | [库] CRT/STL 运行库代码（41B） | library |
| `0x10022020` | 90 | `__forcdecpt` | [库] CRT/STL 运行库代码（90B） | library |
| `0x100220E0` | 62 | `__fassign` | [库] CRT/STL 运行库代码（62B） | library |
| `0x1002211E` | 97 | `__cftoe` | [库] CRT/STL 运行库代码（97B） | library |
| `0x1002217F` | 194 | `__cftoe2` | [库] CRT/STL 运行库代码（194B） | library |
| `0x10022241` | 85 | `__cftof` | [库] CRT/STL 运行库代码（85B） | library |
| `0x10022296` | 167 | `__cftof2` | [库] CRT/STL 运行库代码（167B） | library |
| `0x1002233D` | 147 | `__cftog` | [库] CRT/STL 运行库代码（147B） | library |
| `0x100223D0` | 81 | `__cfltcvt` | [库] CRT/STL 运行库代码（81B） | library |
| `0x10022421` | 37 | `__shift` | [库] CRT/STL 运行库代码（37B） | library |
| `0x10022446` | 155 | `___InternalCxxFrameHandler` | [库] CRT/STL 运行库代码（155B） | library |
| `0x100224E1` | 435 | `?FindHandler@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@EH1@Z` | [库] FindHandler | library |
| `0x10022694` | 170 | `?FindHandlerForForeignException@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@HH1@Z` | [库] FindHandlerForForeignException | library |
| `0x1002273E` | 93 | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_ThrowInfo@@@Z` | [库] TypeMatch | library |
| `0x1002279B` | 158 | `___FrameUnwindToState` | [库] CRT/STL 运行库代码（158B） | library |
| `0x10022839` | 22 | `unknown_libname_5` | [库] CRT/STL 运行库代码（22B） | library |
| `0x1002284F` | 123 | `?CatchIt@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@PBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_TryBlockMapEntry@@H1E@Z` | [库] CatchIt | library |
| `0x100228CA` | 283 | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PBU_s_FuncInfo@@PAXHK@Z` | [库] CallCatchBlock | library |
| `0x100229E5` | 42 | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | [库] ExFilterRethrow | library |
| `0x10022A0F` | 452 | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PBU_s_HandlerType@@PBU_s_CatchableType@@@Z` | [库] BuildCatchObject | library |
| `0x10022BD3` | 103 | `unknown_libname_6` | [库] CRT/STL 运行库代码（103B） | library |
| `0x10022C3A` | 35 | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | [库] AdjustPointer | library |
| `0x10022C60` | 76 | `__CallSettingFrame@12` | [库] CRT/STL 运行库代码（76B） | library |
| `0x10022CAC` | 84 | `__mtinit` | [库] CRT/STL 运行库代码（84B） | library |
| `0x10022D00` | 30 | `__mtterm` | [库] CRT/STL 运行库代码（30B） | library |
| `0x10022D1E` | 19 | `__initptd` | [库] CRT/STL 运行库代码（19B） | library |
| `0x10022D31` | 103 | `__getptd` | [库] CRT/STL 运行库代码（103B） | library |
| `0x10022D98` | 160 | `__freeptd` | [库] CRT/STL 运行库代码（160B） | library |
| `0x10022E38` | 97 | `?terminate@@YAXXZ` | [库] terminate | library |
| `0x10022E99` | 86 | `sub_10022E99` | CRT `terminate()` 实现：`off_10073544` 非空则间接调用（自定义 terminate handler），外层 `__try/__except` 过滤返回 1，`__finally` 恢复注册链。 | verified |
| `0x10022EEF` | 127 | `__fltin2` | [库] CRT/STL 运行库代码（127B） | library |
| `0x10022F6E` | 117 | `__isctype` | [库] CRT/STL 运行库代码（117B） | library |
| `0x10022FF0` | 62 | `__cintrindisp2` | [库] CRT/STL 运行库代码（62B） | library |
| `0x1002302E` | 61 | `__cintrindisp1` | [库] CRT/STL 运行库代码（61B） | library |
| `0x1002306B` | 72 | `__ctrandisp2` | [库] CRT/STL 运行库代码（72B） | library |
| `0x100230B3` | 7 | `ctranexit` | [库] CRT/STL 运行库代码（7B） | library |
| `0x100230BA` | 305 | `cintrinexit` | [库] CRT/STL 运行库代码（305B） | library |
| `0x100231EB` | 51 | `__ctrandisp1` | [库] CRT/STL 运行库代码（51B） | library |
| `0x1002321E` | 60 | `__fload` | [库] CRT/STL 运行库代码（60B） | library |
| `0x10023260` | 103 | `__trandisp1` | [库] CRT/STL 运行库代码（103B） | library |
| `0x100232C7` | 140 | `__trandisp2` | [库] CRT/STL 运行库代码（140B） | library |
| `0x10023364` | 2 | `__rtzeropop` | [库] CRT/STL 运行库代码（2B） | library |
| `0x1002336D` | 5 | `__rtonenpop` | [库] CRT/STL 运行库代码（5B） | library |
| `0x10023372` | 43 | `__tosnan1` | [库] CRT/STL 运行库代码（43B） | library |
| `0x1002339D` | 2 | `__nosnan2` | [库] CRT/STL 运行库代码（2B） | library |
| `0x1002339F` | 40 | `__tosnan2` | [库] CRT/STL 运行库代码（40B） | library |
| `0x100233C7` | 63 | `__nan2` | [库] CRT/STL 运行库代码（63B） | library |
| `0x10023406` | 19 | `__rtindfpop` | [库] CRT/STL 运行库代码（19B） | library |
| `0x10023419` | 10 | `__rttosnpopde` | [库] CRT/STL 运行库代码（10B） | library |
| `0x10023429` | 1 | `chsifnegret` | [库] CRT/STL 运行库代码（1B） | library |
| `0x10023430` | 279 | `unknown_libname_7` | [库] CRT/STL 运行库代码（279B） | library |
| `0x10023547` | 1183 | `unknown_libname_8` | [库] CRT/STL 运行库代码（1183B） | library |
| `0x100239E6` | 19 | `unknown_libname_9` | [库] CRT/STL 运行库代码（19B） | library |
| `0x100239F9` | 19 | `unknown_libname_10` | [库] CRT/STL 运行库代码（19B） | library |
| `0x10023C0C` | 21 | `unknown_libname_19` | [库] CRT/STL 运行库代码（21B） | library |
| `0x10023C21` | 21 | `unknown_libname_20` | [库] CRT/STL 运行库代码（21B） | library |
| `0x10023C36` | 518 | `unknown_libname_21` | [库] CRT/STL 运行库代码（518B） | library |
| `0x10023E3C` | 178 | `unknown_libname_22` | [库] CRT/STL 运行库代码（178B） | library |
| `0x10023EEE` | 518 | `unknown_libname_23` | [库] CRT/STL 运行库代码（518B） | library |
| `0x100240F4` | 181 | `unknown_libname_24` | [库] CRT/STL 运行库代码（181B） | library |
| `0x100241C0` | 52 | `__allmul` | [库] CRT/STL 运行库代码（52B） | library |
| `0x100241F4` | 444 | `__ioinit` | [库] CRT/STL 运行库代码（444B） | library |
| `0x100243B0` | 84 | `__ioterm` | [库] CRT/STL 运行库代码（84B） | library |
| `0x10024404` | 185 | `__setenvp` | [库] CRT/STL 运行库代码（185B） | library |
| `0x100244BD` | 153 | `__setargv` | [库] CRT/STL 运行库代码（153B） | library |
| `0x10024556` | 436 | `_parse_cmdline` | [库] CRT/STL 运行库代码（436B） | library |
| `0x1002470A` | 306 | `___crtGetEnvironmentStringsA` | [库] CRT/STL 运行库代码（306B） | library |
| `0x1002483C` | 57 | `__FF_MSGBANNER` | [库] CRT/STL 运行库代码（57B） | library |
| `0x10024875` | 339 | `__NMSG_WRITE` | [库] CRT/STL 运行库代码（339B） | library |
| `0x100249D0` | 7 | `_strcpy` | [库] CRT/STL 运行库代码（7B） | library |
| `0x100249E0` | 224 | `_strcat` | [库] CRT/STL 运行库代码（224B） | library |
| `0x10024AC0` | 132 | `_strcmp` | [库] CRT/STL 运行库代码（132B） | library |
| `0x10024B44` | 70 | `?__CxxUnhandledExceptionFilter@@YGJPAU_EXCEPTION_POINTERS@@@Z` | [库] CRT/STL 运行库代码（70B） | library |
| `0x10024B8A` | 17 | `sub_10024B8A` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10024B9B` | 13 | `sub_10024B9B` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10024BA8` | 23 | `_strtol` | [库] CRT/STL 运行库代码（23B） | library |
| `0x10024BBF` | 517 | `_strtoxl` | [库] CRT/STL 运行库代码（517B） | library |
| `0x10024DD0` | 128 | `_strstr` | [库] CRT/STL 运行库代码（128B） | library |
| `0x10024E50` | 56 | `_strncmp` | [库] CRT/STL 运行库代码（56B） | library |
| `0x10024E90` | 47 | `__alloca_probe` | [库] CRT/STL 运行库代码（47B） | library |
| `0x10024EC0` | 88 | `_memset` | [库] CRT/STL 运行库代码（88B） | library |
| `0x10024F18` | 53 | `__control87` | [库] CRT/STL 运行库代码（53B） | library |
| `0x10024F4D` | 22 | `__controlfp` | [库] CRT/STL 运行库代码（22B） | library |
| `0x10024F63` | 146 | `__abstract_cw` | [库] CRT/STL 运行库代码（146B） | library |
| `0x10024FF5` | 137 | `__hw_cw` | [库] CRT/STL 运行库代码（137B） | library |
| `0x1002507E` | 111 | `_tolower` | [库] CRT/STL 运行库代码（111B） | library |
| `0x100250ED` | 203 | `_tolower_0` | [库] CRT/STL 运行库代码（203B） | library |
| `0x100251B8` | 73 | `__ZeroTail` | [库] CRT/STL 运行库代码（73B） | library |
| `0x10025201` | 86 | `__IncMan` | [库] CRT/STL 运行库代码（86B） | library |
| `0x10025257` | 140 | `__RoundMan` | [库] CRT/STL 运行库代码（140B） | library |
| `0x100252E3` | 27 | `__CopyMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x100252FE` | 12 | `__FillZeroMan` | [库] CRT/STL 运行库代码（12B） | library |
| `0x1002530A` | 27 | `__IsZeroMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x10025325` | 141 | `__ShrMan` | [库] CRT/STL 运行库代码（141B） | library |
| `0x100253B2` | 364 | `__ld12cvt` | [库] CRT/STL 运行库代码（364B） | library |
| `0x1002551E` | 22 | `sub_1002551E` | `__ld12cvt` 的薄封装：把 `_LDOUBLE` 结果落到 `[arg_0]`。 | verified |
| `0x10025534` | 22 | `sub_10025534` | 与 `0x1002551E` 同构（另一调用点/另一目标类型）。 | verified |
| `0x1002554A` | 45 | `sub_1002554A` | 字符串→`long double`：`___strgtold12` 解析后经 `0x1002551E` 落 `__fassign` 的目标。 | verified |
| `0x10025577` | 45 | `sub_10025577` | 与 `0x1002554A` 同构，走 `0x10025534`。 | verified |
| `0x100255A4` | 119 | `__fptostr` | [库] CRT/STL 运行库代码（119B） | library |
| `0x1002561B` | 92 | `__fltout2` | [库] CRT/STL 运行库代码（92B） | library |
| `0x10025677` | 182 | `___dtold` | [库] CRT/STL 运行库代码（182B） | library |
| `0x1002572D` | 7 | `__fptrap` | [库] CRT/STL 运行库代码（7B） | library |
| `0x10025736` | 28 | `?_ValidateRead@@YAHPBXI@Z` | [库] _ValidateRead | library |
| `0x10025752` | 28 | `?_ValidateWrite@@YAHPAXI@Z` | [库] _ValidateWrite | library |
| `0x1002576E` | 24 | `?_ValidateExecute@@YAHP6GHXZ@Z` | [库] _ValidateExecute | library |
| `0x10025786` | 317 | `sub_10025786` | **★★★ VC6 CRT 的 `_nh_malloc(size, nhflag)` —— `malloc` 的 new-handler 包装，铁证。** | verified |
| `0x100258C3` | 23 | `_abort` | [库] CRT/STL 运行库代码（23B） | library |
| `0x100258DA` | 1185 | `___strgtold12` | [库] CRT/STL 运行库代码（1185B） | library |
| `0x10025DAB` | 329 | `___crtGetStringTypeA` | [库] CRT/STL 运行库代码（329B） | library |
| `0x10025EF4` | 208 | `__87except` | [库] CRT/STL 运行库代码（208B） | library |
| `0x10025FC4` | 429 | `__setmbcp` | [库] CRT/STL 运行库代码（429B） | library |
| `0x10026171` | 74 | `_getSystemCP` | [库] CRT/STL 运行库代码（74B） | library |
| `0x100261BB` | 51 | `_CPtoLCID` | [库] CRT/STL 运行库代码（51B） | library |
| `0x100261EE` | 41 | `_setSBCS` | [库] CRT/STL 运行库代码（41B） | library |
| `0x10026217` | 389 | `_setSBUpLow` | [库] CRT/STL 运行库代码（389B） | library |
| `0x1002639C` | 28 | `___initmbctable` | [库] CRT/STL 运行库代码（28B） | library |
| `0x100263B8` | 137 | `___crtMessageBoxA` | [库] CRT/STL 运行库代码（137B） | library |
| `0x10026450` | 254 | `_strncpy` | [库] CRT/STL 运行库代码（254B） | library |
| `0x1002654E` | 115 | `__dosmaperr` | [库] CRT/STL 运行库代码（115B） | library |
| `0x100265C1` | 9 | `__errno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x100265CA` | 9 | `___doserrno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x100265D3` | 111 | `_toupper` | [库] CRT/STL 运行库代码（111B） | library |
| `0x10026642` | 204 | `_toupper_0` | [库] CRT/STL 运行库代码（204B） | library |
| `0x1002670E` | 386 | `_raise` | [库] CRT/STL 运行库代码（386B） | library |
| `0x10026890` | 61 | `_siglookup` | [库] CRT/STL 运行库代码（61B） | library |
| `0x100268CD` | 582 | `_setlocale` | [库] CRT/STL 运行库代码（582B） | library |
| `0x10026B13` | 283 | `__setlocale_set_cat` | [库] CRT/STL 运行库代码（283B） | library |
| `0x10026C2E` | 185 | `__setlocale_get_all` | [库] CRT/STL 运行库代码（185B） | library |
| `0x10026CE7` | 280 | `__expandlocale` | [库] CRT/STL 运行库代码（280B） | library |
| `0x10026DFF` | 37 | `__strcats` | [库] CRT/STL 运行库代码（37B） | library |
| `0x10026E24` | 204 | `___lc_strtolc` | [库] CRT/STL 运行库代码（204B） | library |
| `0x10026EF0` | 83 | `___lc_lctostr` | [库] CRT/STL 运行库代码（83B） | library |
| `0x10026F43` | 548 | `___crtLCMapStringA` | [库] CRT/STL 运行库代码（548B） | library |
| `0x10027167` | 43 | `_strncnt` | [库] CRT/STL 运行库代码（43B） | library |
| `0x10027192` | 33 | `___addl` | [库] CRT/STL 运行库代码（33B） | library |
| `0x100271B3` | 94 | `___add_12` | [库] CRT/STL 运行库代码（94B） | library |
| `0x10027211` | 46 | `___shl_12` | [库] CRT/STL 运行库代码（46B） | library |
| `0x1002723F` | 45 | `___shr_12` | [库] CRT/STL 运行库代码（45B） | library |
| `0x1002726C` | 199 | `___mtold12` | [库] CRT/STL 运行库代码（199B） | library |
| `0x10027333` | 659 | `_$I10_OUTPUT` | [库] CRT/STL 运行库代码（659B） | library |
| `0x100275C6` | 544 | `___ld12mul` | [库] CRT/STL 运行库代码（544B） | library |
| `0x100277E6` | 124 | `___multtenpow12` | [库] CRT/STL 运行库代码（124B） | library |
| `0x10027862` | 84 | `__handle_qnan1` | [库] CRT/STL 运行库代码（84B） | library |
| `0x100278B6` | 152 | `__except1` | [库] CRT/STL 运行库代码（152B） | library |
| `0x1002794E` | 691 | `__raise_exc` | [库] CRT/STL 运行库代码（691B） | library |
| `0x10027C01` | 535 | `__handle_exc` | [库] CRT/STL 运行库代码（535B） | library |
| `0x10027E18` | 136 | `__umatherr` | [库] CRT/STL 运行库代码（136B） | library |
| `0x10027EA0` | 40 | `__set_errno` | [库] CRT/STL 运行库代码（40B） | library |
| `0x10027EC8` | 37 | `__get_fname` | [库] CRT/STL 运行库代码（37B） | library |
| `0x10027EED` | 45 | `__errcode` | [库] CRT/STL 运行库代码（45B） | library |
| `0x10027F1A` | 14 | `__statfp` | [库] CRT/STL 运行库代码（14B） | library |
| `0x10027F28` | 15 | `__clrfp` | [库] CRT/STL 运行库代码（15B） | library |
| `0x10027F37` | 35 | `__ctrlfp` | [库] CRT/STL 运行库代码（35B） | library |
| `0x10027F5A` | 86 | `__set_statfp` | [库] CRT/STL 运行库代码（86B） | library |
| `0x10027FB0` | 145 | `___init_time` | [库] CRT/STL 运行库代码（145B） | library |
| `0x10028041` | 846 | `__get_lc_time` | [库] CRT/STL 运行库代码（846B） | library |
| `0x1002838F` | 400 | `__free_lc_time` | [库] CRT/STL 运行库代码（400B） | library |
| `0x1002851F` | 469 | `___init_numeric` | [库] CRT/STL 运行库代码（469B） | library |
| `0x100286F4` | 203 | `___init_monetary` | [库] CRT/STL 运行库代码（203B） | library |
| `0x100287BF` | 290 | `__get_lc_lconv` | [库] CRT/STL 运行库代码（290B） | library |
| `0x100288E1` | 55 | `_fix_grouping` | [库] CRT/STL 运行库代码（55B） | library |
| `0x10028918` | 78 | `__free_lc_lconv` | [库] CRT/STL 运行库代码（78B） | library |
| `0x10028966` | 581 | `___init_ctype` | [库] CRT/STL 运行库代码（581B） | library |
| `0x10028BB0` | 62 | `_strcspn` | [库] CRT/STL 运行库代码（62B） | library |
| `0x10028BF0` | 58 | `_strpbrk` | [库] CRT/STL 运行库代码（58B） | library |
| `0x10028C2A` | 381 | `___get_qualified_locale` | [库] CRT/STL 运行库代码（381B） | library |
| `0x10028DA7` | 88 | `_TranslateName` | [库] CRT/STL 运行库代码（88B） | library |
| `0x10028DFF` | 135 | `_GetLcidFromLangCountry` | [库] CRT/STL 运行库代码（135B） | library |
| `0x10028E86` | 516 | `_LangCountryEnumProc@4` | [库] CRT/STL 运行库代码（516B） | library |
| `0x1002908A` | 86 | `_GetLcidFromLanguage` | [库] CRT/STL 运行库代码（86B） | library |
| `0x100290E0` | 189 | `_LanguageEnumProc@4` | [库] CRT/STL 运行库代码（189B） | library |
| `0x1002919D` | 55 | `_GetLcidFromCountry` | [库] CRT/STL 运行库代码（55B） | library |
| `0x100291D4` | 134 | `_CountryEnumProc@4` | [库] CRT/STL 运行库代码（134B） | library |
| `0x1002925A` | 26 | `_GetLcidFromDefault` | [库] CRT/STL 运行库代码（26B） | library |
| `0x10029274` | 102 | `_ProcessCodePage` | [库] CRT/STL 运行库代码（102B） | library |
| `0x100292DA` | 31 | `_TestDefaultCountry` | [库] CRT/STL 运行库代码（31B） | library |
| `0x100292F9` | 98 | `_TestDefaultLanguage` | [库] CRT/STL 运行库代码（98B） | library |
| `0x1002935B` | 54 | `_IsThisWindowsNT` | [库] CRT/STL 运行库代码（54B） | library |
| `0x10029391` | 230 | `_crtGetLocaleInfoA@16` | [库] CRT/STL 运行库代码（230B） | library |
| `0x10029477` | 57 | `_LcidFromHexString` | [库] CRT/STL 运行库代码（57B） | library |
| `0x100294B0` | 33 | `_GetPrimaryLen` | [库] CRT/STL 运行库代码（33B） | library |
| `0x100294D1` | 41 | `__set_exp` | [库] CRT/STL 运行库代码（41B） | library |
| `0x100294FA` | 90 | `__sptype` | [库] CRT/STL 运行库代码（90B） | library |
| `0x10029554` | 193 | `__decomp` | [库] CRT/STL 运行库代码（193B） | library |
| `0x10029615` | 312 | `___getlocaleinfo` | [库] CRT/STL 运行库代码（312B） | library |
| `0x1002974D` | 453 | `___crtGetStringTypeW` | [库] CRT/STL 运行库代码（453B） | library |
| `0x10029912` | 45 | `__itoa` | [库] CRT/STL 运行库代码（45B） | library |
| `0x1002993F` | 92 | `_xtoa` | [库] CRT/STL 运行库代码（92B） | library |
| `0x100299A0` | 208 | `__strcmpi` | [库] CRT/STL 运行库代码（208B） | library |
| `0x10029A70` | 257 | `__strnicmp` | [库] CRT/STL 运行库代码（257B） | library |
| `0x10029B71` | 275 | `___crtGetLocaleInfoW` | [库] CRT/STL 运行库代码（275B） | library |
| `0x10029C84` | 286 | `___crtGetLocaleInfoA` | [库] CRT/STL 运行库代码（286B） | library |
| `0x10029DB0` | 104 | `__aulldiv` | [库] CRT/STL 运行库代码（104B） | library |
| `0x10029E20` | 117 | `__aullrem` | [库] CRT/STL 运行库代码（117B） | library |
| `0x10029E95` | 43 | `__strdup` | [库] CRT/STL 运行库代码（43B） | library |
| `0x10029EC0` | 3 | `sub_10029EC0` | [跳板] 转发到目标函数（3B） | thunk |
| `0x10029EC3` | 200 | `sub_10029EC3` | **D3DX8 顶点声明解析**：入参是 FVF 风格位掩码。按 `arg & 0Eh`（位置类型 2/4/6+）选基础偏移 0Ch/10h/(0Ch+4n)，按位 `10h/20h/40h/80h` 依次追加纹理坐标/法线/漫反射/高光偏移，再把 `(arg>>8)&0Fh` 的每分量类型当 2 位索引查 `dword_1006940C = {8, 0Ch, 10h, 4}`（分量字节数）累加总步长，最后 `[eax+4]` 存 stride、`[eax+3Ch]` 存分量数（上限 8）。 | verified |
| `0x10029F8B` | 36 | `sub_10029F8B` | 取第 n 个分量的类型：`[eax]` 是位掩码，`shr eax, (n*2+0x10)`、`and eax,3`，查 `dword_1006940C` 返回字节数；`n >= [eax+3Ch]` 返回 0。 | verified |
| `0x10029FAF` | 65 | `sub_10029FAF` | 批量版本：从 bit 16 起每 2 位解一个分量类型写入 `esi[]`（最多 8 项），不足 8 项 `rep stosd` 补 0。 | verified |
| `0x10029FF0` | 75 | `sub_10029FF0` | MSVC 标量删除析构 `??_G`：按 flag bit1 决定是否 `??_M@YGXPAXIHP6EX0@Z@Z`（数组析构）再 `sub_100014D0` 释放；bit0 决定是否 `operator delete`。 | verified |
| `0x1002A03B` | 4634 | `sub_1002A03B` | **看不懂，未深挖到位。** 已确认的事实：①栈帧 `sub esp,0E8h`，参数 15 个，返回 D3D HRESULT（失败返回 `8007000Eh` = `E_OUTOFMEMORY`）；②对 4 张 16 字节常量表 `dword_1006933C/4C/5C/6C/7C/8C/9C/AC/BC/CC/DC/EC/FC` 与 `dword_10069690`(=`{3D82AB45,11CF62DA,200039AB,33E471AF}`)、`dword_100696A0`(=`{3D82AB44,...}`) 做 `rep movsd`——这些是 **D3DX8 对象/格式 GUID 表**；③`_setlocale(0,"C")` ×3 + `__strdup` + `__ftol` ×4 + 14 处 `call dword ptr [reg+off]` 的 D3D device 虚调用 ⇒ 高度像 **D3DX8 着色器/格式描述串的解析器**（AssembleShader/Parse 类）；④调用 4 个 D3DX 内部函数 `0x1003A308/0x1003A41E/0x1003AA40/0x1003B44E/0x1003A1DD/0x1003AB08/0x1003B60D/0x1003B65E`。 | verified |
| `0x1002B255` | 41 | `sub_1002B255` | 把 7 个真实参数 + 6 个 `0` 拼成 13 个实参后转调 `0x1002A03B` 的**参数填充桩**。 | verified |
| `0x1002B27E` | 52 | `sub_1002B27E` | 交换两个顶点：`[arg_0*3*4]` 与 `[arg_4*3*4]` 起各 3 个 dword（12 B）互换。 | verified |
| `0x1002B2B2` | 49 | `sub_1002B2B2` | 把某顶点的 3 个索引经 `arg_4` 查表重映射，`0xFFFFFFFF`（无效）保持无效。 | verified |
| `0x1002B2E3` | 164 | `sub_1002B2E3` | **顶点去重/索引压缩主循环**：分配 `Size` 字节的"已访问"位图并清零，逐顶点：无效索引跳过、已访问跳过，否则反复用 `0x1002B27E` 交换到目标位置 + `0x1002B2B2` 重映射三个索引，置位图标志。失败路径返回 `8007000Eh`。 | verified |
| `0x1002B387` | 13 | `unknown_libname_29` | [库] CRT/STL 运行库代码（13B） | library |
| `0x1002B394` | 31 | `sub_1002B394` | 释放 `[esi+4]`、`[esi+8]` 两个缓冲并清零指针（析构子程序）。 | verified |
| `0x1002B3B3` | 83 | `sub_1002B3B3` | 工厂函数：分配 16 B → `0x1003B5BE` 装 `off_10069DA0` vtable（引用计数=1）→ 失败返回 `8007000Eh`；成功则调 `[eax+18h]` 做初始化，初始化后把对象写回 `[arg_4]`，失败时调 `[eax+14h]`（Release）回收。 | verified |
| `0x1002B406` | 354 | `sub_1002B406` | [库] CRT/STL 运行库代码（354B） | library |
| `0x1002B568` | 13 | `CompareFunction` | ★ **比较器回调**：`return *(DWORD*)a - *(DWORD*)b;` | verified |
| `0x1002B575` | 28 | `sub_1002B575` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1002B591` | 28 | `sub_1002B591` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1002B5AD` | 122 | `sub_1002B5AD` | [库] CRT/STL 运行库代码（122B） | library |
| `0x1002B627` | 42 | `sub_1002B627` | `ppv == NULL` → **D3DERR_INVALIDCALL (0x8876086C)**；否则把 `+0x24` 资源 | verified |
| `0x1002B651` | 16 | `sub_1002B651` | `[+0x28]->vtable+0x30`。 | verified |
| `0x1002B661` | 35 | `sub_1002B661` | 与 `0x1002B842` 同构（同样 `or edx,0x800`），但作用于 `+0x3C` 资源。 | verified |
| `0x1002B684` | 16 | `sub_1002B684` | `[+0x3C]->vtable+0x30`。 | verified |
| `0x1002B694` | 110 | `sub_1002B694` | ★ COM `QueryInterface`。已缓存 `+0x64` 设备则转发；否则比对三个 IID： | verified |
| `0x1002B702` | 10 | `sub_1002B702` | 薄封装；虚表槽 off_100694A8[0x14]；无内部调用者（入口/回调/导出） | evidence |
| `0x1002B70C` | 10 | `sub_1002B70C` | 薄封装；虚表槽 off_100694A8[0x18]；无内部调用者（入口/回调/导出） | evidence |
| `0x1002B716` | 10 | `sub_1002B716` | 薄封装；虚表槽 off_100694A8[0x20]；无内部调用者（入口/回调/导出） | evidence |
| `0x1002B720` | 38 | `sub_1002B720` | 同构，取 `+0x28` 资源，NULL 时 `0x8876086C`。 | verified |
| `0x1002B746` | 38 | `sub_1002B746` | 同构，取 `+0x3C` 资源。 | verified |
| `0x1002B76C` | 64 | `sub_1002B76C` | ★ `pCount != NULL` 时写 `*pCount = [+0x54]`；`pOut != NULL` 且 `+0x50` 非空时 | verified |
| `0x1002B7AC` | 122 | `sub_1002B7AC` | ★ **析构器**：先把 vtable 置回 **`off_10069518`**（基类表）， | verified |
| `0x1002B826` | 28 | `sub_1002B826` | 有 `+0x64` 设备则转发其 `AddRef`；否则 `+0x60` 计数 `++` 并返回新值。 | verified |
| `0x1002B842` | 35 | `sub_1002B842` | 把 flag `| 0x800` 后转给 `[+0x28]->vtable+0x2C`。 | verified |
| `0x1002B865` | 48 | `sub_1002B865` | `flags & 0x10 == 0` 时释放 `+0x50` 并清 `+0x0C` 的 bit `0x10`；始终写 `*pOut = [+0x48]`。 | verified |
| `0x1002B895` | 5 | `sub_1002B895` | [跳板] 转发到目标函数（5B） | thunk |
| `0x1002B89A` | 10 | `sub_1002B89A` | 薄封装；虚表槽 off_100694A8[0x10]；无内部调用者（入口/回调/导出） | evidence |
| `0x1002B8A4` | 58 | `sub_1002B8A4` | 5 个以上参数；`arg_8 == 0` 时直接用 `+0x04`，否则调 `sub_1002B406` 解析名字， | verified |
| `0x1002B8DE` | 34 | `sub_1002B8DE` | [库] CRT/STL 运行库代码（34B） | library |
| `0x1002B900` | 31 | `sub_1002B900` | [库] CRT/STL 运行库代码（31B） | library |
| `0x1002B91F` | 31 | `sub_1002B91F` | [库] CRT/STL 运行库代码（31B） | library |
| `0x1002B93E` | 37 | `sub_1002B93E` | [库] CRT/STL 运行库代码（37B） | library |
| `0x1002B963` | 41 | `sub_1002B963` | [库] CRT/STL 运行库代码（41B） | library |
| `0x1002B98C` | 52 | `sub_1002B98C` | [库] CRT/STL 运行库代码（52B） | library |
| `0x1002B9C0` | 248 | `sub_1002B9C0` | [库] CRT/STL 运行库代码（248B） | library |
| `0x1002BAB8` | 135 | `sub_1002BAB8` | [库] CRT/STL 运行库代码（135B） | library |
| `0x1002BB3F` | 138 | `sub_1002BB3F` | [库] CRT/STL 运行库代码（138B） | library |
| `0x1002BBC9` | 246 | `sub_1002BBC9` | [库] CRT/STL 运行库代码（246B） | library |
| `0x1002BCBF` | 24 | `sub_1002BCBF` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1002BCD7` | 184 | `sub_1002BCD7` | [库] CRT/STL 运行库代码（184B） | library |
| `0x1002BD8F` | 102 | `sub_1002BD8F` | [库] CRT/STL 运行库代码（102B） | library |
| `0x1002BDF5` | 302 | `sub_1002BDF5` | [库] CRT/STL 运行库代码（302B） | library |
| `0x1002BF23` | 230 | `sub_1002BF23` | 栈帧 `-8`，3 参数。 | verified |
| `0x1002C009` | 130 | `sub_1002C009` | 2 参数，栈帧 `-8`。 | verified |
| `0x1002C08B` | 304 | `sub_1002C08B` | 10 个局部 dword，是组 A 里最大的。 | verified |
| `0x1002C1BB` | 161 | `sub_1002C1BB` | 4 参数（`arg_0`–`arg_C`）。 | verified |
| `0x1002C25C` | 30 | `sub_1002C25C` | [库] CRT/STL 运行库代码（30B） | library |
| `0x1002C27A` | 87 | `sub_1002C27A` | [库] CRT/STL 运行库代码（87B） | library |
| `0x1002C2D1` | 154 | `sub_1002C2D1` | [库] CRT/STL 运行库代码（154B） | library |
| `0x1002C36B` | 211 | `sub_1002C36B` | [库] CRT/STL 运行库代码（211B） | library |
| `0x1002C43E` | 158 | `sub_1002C43E` | [库] CRT/STL 运行库代码（158B） | library |
| `0x1002C4DC` | 33 | `sub_1002C4DC` | [库] CRT/STL 运行库代码（33B） | library |
| `0x1002C4FD` | 23 | `sub_1002C4FD` | [库] CRT/STL 运行库代码（23B） | library |
| `0x1002C514` | 22 | `sub_1002C514` | [库] CRT/STL 运行库代码（22B） | library |
| `0x1002C52A` | 33 | `sub_1002C52A` | [库] CRT/STL 运行库代码（33B） | library |
| `0x1002C54B` | 100 | `sub_1002C54B` | ★ **索引调色板重映射**：按页号 `arg_0` 定位 `+0x40`/`+0x44` 两个 | verified |
| `0x1002C5AF` | 157 | `sub_1002C5AF` | 4 参数，栈帧 `-4`，`ebx = ecx`。与组 A 同族。 | verified |
| `0x1002C64C` | 220 | `sub_1002C64C` | 栈帧 `-0x10`，2 参数。 | verified |
| `0x1002C728` | 35 | `sub_1002C728` | [库] CRT/STL 运行库代码（35B） | library |
| `0x1002C74B` | 23 | `sub_1002C74B` | [库] CRT/STL 运行库代码（23B） | library |
| `0x1002C762` | 31 | `sub_1002C762` | [库] CRT/STL 运行库代码（31B） | library |
| `0x1002C781` | 41 | `sub_1002C781` | [库] CRT/STL 运行库代码（41B） | library |
| `0x1002C7AA` | 71 | `sub_1002C7AA` | [库] CRT/STL 运行库代码（71B） | library |
| `0x1002C7F1` | 39 | `sub_1002C7F1` | [库] CRT/STL 运行库代码（39B） | library |
| `0x1002C818` | 36 | `sub_1002C818` | [库] CRT/STL 运行库代码（36B） | library |
| `0x1002C83C` | 72 | `sub_1002C83C` | [库] CRT/STL 运行库代码（72B） | library |
| `0x1002C884` | 40 | `sub_1002C884` | [库] CRT/STL 运行库代码（40B） | library |
| `0x1002C8AC` | 38 | `sub_1002C8AC` | [库] CRT/STL 运行库代码（38B） | library |
| `0x1002C8D2` | 75 | `sub_1002C8D2` | [库] CRT/STL 运行库代码（75B） | library |
| `0x1002C91D` | 32 | `sub_1002C91D` | [库] CRT/STL 运行库代码（32B） | library |
| `0x1002C93D` | 83 | `sub_1002C93D` | [库] CRT/STL 运行库代码（83B） | library |
| `0x1002C990` | 103 | `sub_1002C990` | [库] CRT/STL 运行库代码（103B） | library |
| `0x1002C9F7` | 63 | `sub_1002C9F7` | [库] CRT/STL 运行库代码（63B） | library |
| `0x1002CA36` | 42 | `sub_1002CA36` | [库] CRT/STL 运行库代码（42B） | library |
| `0x1002CA60` | 132 | `sub_1002CA60` | [库] CRT/STL 运行库代码（132B） | library |
| `0x1002CAE4` | 76 | `sub_1002CAE4` | [库] CRT/STL 运行库代码（76B） | library |
| `0x1002CB30` | 49 | `sub_1002CB30` | [库] CRT/STL 运行库代码（49B） | library |
| `0x1002CB61` | 360 | `sub_1002CB61` | [库] CRT/STL 运行库代码（360B） | library |
| `0x1002CCC9` | 555 | `sub_1002CCC9` | [库] CRT/STL 运行库代码（555B） | library |
| `0x1002CEF4` | 22 | `sub_1002CEF4` | [库] CRT/STL 运行库代码（22B） | library |
| `0x1002CF0A` | 279 | `sub_1002CF0A` | [库] CRT/STL 运行库代码（279B） | library |
| `0x1002D021` | 291 | `sub_1002D021` | 按 `arg_0` 位域（`& 0xE001`、`& 0xF00`、`& 0x0E`）校验后，构造一个**32 位编码数组**写入 `arg_4`。 | verified |
| `0x1002D144` | 716 | `sub_1002D144` | ★ **按时间推进动画帧**的核心。按 `+0x2C` 尺寸在栈上 `alloca`， | verified |
| `0x1002D410` | 19 | `sub_1002D410` | 转发到 `sub_1002D021(this->[+0x04], arg_4)` —— 从参数 1 里取动画集。 | verified |
| `0x1002D423` | 1069 | `sub_1002D423` | 从动画集**重建关键帧数组**：两次 `malloc` + `sub_1002B91F`/`sub_1002B900` | verified |
| `0x1002D850` | 78 | `sub_1002D850` | ★ **哈希桶链表删除**：`arg_0 / arg_10` 求桶号（`div` 取余）， | verified |
| `0x1002D89E` | 222 | `sub_1002D89E` | `0x1002D850` 的配对（插入侧），7 个参数（`arg_0`–`arg_18`）。 | verified |
| `0x1002D97C` | 326 | `sub_1002D97C` | `0x1002D89E` 内部调用两次 → 扩容/重哈希。 | verified |
| `0x1002DAC2` | 1231 | `sub_1002DAC2` | [库] CRT/STL 运行库代码（1231B） | library |
| `0x1002DF91` | 473 | `sub_1002DF91` | 在对象 `[+0x50]` 数组里查某个键（16 字节枚举 `sub_1002B91F`）， | verified |
| `0x1002E16A` | 294 | `sub_1002E16A` | **顶点缓冲锁定 + 提交。** 取 `[esi+0x24]`（设备对象）→ `call [ecx+0x130]`（**`IDirect3DDevice8` 的 `SetStreamSource`/`Lock` 区**）与 `+0x11C`/`+0x14C`/`+0x154`（更高槽）；字段 `+0x24`×6/`+0x50`×3/`+0x28`×2/`+0x58`×2/`+0x30`×2。 | verified |
| `0x1002E290` | 1082 | `sub_1002E290` | **网格数据上传。** 调 `sub_100013F0`（new）×2、`sub_100014D0`（delete）×2、`sub_1002B91F`、`sub_1002B900`、`sub_1002D89E`、`sub_1002D850`；虚槽 `+0x30`（×2 → `ID3DXMesh`/`IDirect3DVertexBuffer8` 一族）。 | verified |
| `0x1002E6CA` | 1204 | `sub_1002E6CA` | [库] CRT/STL 运行库代码（1204B） | library |
| `0x1002EB7E` | 523 | `sub_1002EB7E` | 调 `sub_1002B91F`、`sub_1002BCBF`、`sub_1002ED89`；虚槽 `+0x30`；同一组顶点字段 `+0x58`×3/`+0x44`×2/`+0x30`×2/`+0x50`/`+0x3C`。 | verified |
| `0x1002ED89` | 90 | `sub_1002ED89` | ★ **遍历 `+0x50` 的 20 字节关键帧数组**（`+0x54` 为个数）， | verified |
| `0x1002EDE3` | 94 | `sub_1002EDE3` | ★ **关键帧初始化**，把两个 `mode != 0` 布尔存到 `+0x18`/`+0x19`， | verified |
| `0x1002EE41` | 110 | `sub_1002EE41` | ★ **`0x1002EDE3` 的 16 位版本**：参数是 `word` 而非 `dword`， | verified |
| `0x1002EEAF` | 517 | `sub_1002EEAF` | [库] CRT/STL 运行库代码（517B） | library |
| `0x1002F0B4` | 518 | `sub_1002F0B4` | [库] CRT/STL 运行库代码（518B） | library |
| `0x1002F2BA` | 195 | `sub_1002F2BA` | ★ **重算偏移表**：读 `+8`/`+0x10`，写 `+0xC`， | verified |
| `0x1002F37D` | 236 | `sub_1002F37D` | ★ **`0x1002F2BA` 的 16 位版本**：`mov bx,[esi+4]` / `mov dx,[esi+8]` / | verified |
| `0x1002F469` | 977 | `sub_1002F469` | **D3DX8 `ID3DXMeshOptimize`（顶点/属性排序）**。 | verified |
| `0x1002F83A` | 595 | `sub_1002F83A` | [库] CRT/STL 运行库代码（595B） | library |
| `0x1002FA8D` | 295 | `sub_1002FA8D` | [库] CRT/STL 运行库代码（295B） | library |
| `0x1002FBB4` | 225 | `sub_1002FBB4` | [库] CRT/STL 运行库代码（225B） | library |
| `0x1002FC95` | 1017 | `sub_1002FC95` | [库] CRT/STL 运行库代码（1017B） | library |
| `0x1003008E` | 624 | `sub_1003008E` | **D3DX 网格/缓冲区内部分配辅助**。`+0x30` 读字段，两个出参先置 0。 | verified |
| `0x100302FE` | 325 | `sub_100302FE` | 组 B 与组 A 的交汇点。 | verified |
| `0x10030443` | 234 | `sub_10030443` | 组 B 与组 A 的主交汇点（同时调两个调色板函数）。 | verified |
| `0x10030537` | 37 | `sub_10030537` | 先 `0x1002C7F1` 在 `[ecx+10h]` 的 dword 数组里线性查重，未命中则 `0x1002C818` 追加并把 `[ecx+4]` 环形指针 +1（到 `[ecx+0Ch]` 容量回绕）。 | verified |
| `0x1003055C` | 37 | `sub_1003055C` | 与上一条同构，但元素是 **word**（`mov si,[ecx]` / `inc ecx` ×2），即 16 位索引缓冲的查重+追加。 | verified |
| `0x10030581` | 236 | `sub_10030581` | 惰性分配网格属性数组：`[esi+18h]` 为空时按 `[esi+24h]`（顶点数）×12 分配属性表；`arg_8` 非 0 时再按 `[esi+24h]`×4 分配一份索引/权重表存 `[esi+2Ch]`；任一失败返回 `8007000Eh`。 | verified |
| `0x1003066D` | 101 | `sub_1003066D` | 在 `[ecx+18h]` 的 12 B/条 属性数组里按 `attributeId` 定位并返回槽位（`0x1002C990`/`0x1002CA36` 协作）。 | verified |
| `0x100306D2` | 216 | `sub_100306D2` | 在三顶点面里挑"最优"面：遍历 3 个角，跳过 `0xFFFFFFFF`，用属性表 `[edx]`/`[edx+1]`（`byte` 有效标记 + `byte` 权重）找**最小权重**的面；权重相同再比第二关键字（`[ebp+var_14]`），返回胜出面的索引。 | verified |
| `0x100307AA` | 252 | `sub_100307AA` | 按 `arg_0` 起始 + `arg_4` 个顶点，分配 `[esi+18h]`(`word*3` 表) 与可选 `[esi+20h]`(`dword` 表)，把 4 个 `word` 头字段全置 `0xFFFF`，再逐顶点统计 3 个角里有效(`!=0xFFFF`)个数写入 `[表+1]`，并对每个顶点调 `0x1002CAE4` 建链；最后按 `[esi+1Ch]` 清 `[esi+20h]`。 | verified |
| `0x100308A6` | 123 | `sub_100308A6` | `0x1003066D` 的 16 位索引镜像（`0x1002CA60`/`0x1002CB30` 协作）。 | verified |
| `0x10030921` | 248 | `sub_10030921` | `0x100306D2` 的 **word 索引镜像**：所有索引/权重按 `word` 读（`mov dx,[esi]`、`add [ebp+var_C],2`、`cmp word ptr`），逻辑完全同构。 | verified |
| `0x10030A19` | 56 | `sub_10030A19` | 有设备则转发 `Release`；否则 `+0x60` 计数 `--`，归零时调 `sub_1002B7AC` 并 `free`。 | verified |
| `0x10030A51` | 56 | `sub_10030A51` | 调 `sub_1002B7AC`、`sub_100014D0`（delete）；虚槽 `+8`（`Release`）；字段 `+0x60`×2/`+0x64`。 | verified |
| `0x10030A89` | 352 | `sub_10030A89` | 安装 `off_100694A8` vtable（10 槽的 D3DXMesh 接口表，`[0]=0x1002B694 Lock`、`[1]=0x1002B826 AddRef`、`[2]=0x10030A19 Release`、`[3]=0x1002D144 GetDevice`…），`esi+0Ch=4`（D3DXMESH_ 默认标志），把 `arg_8` 的 FVF/flag 位逐个映射到 `[esi+10h]`/`[esi+18h]`/`[esi+14h]`/`[esi+1Ch]`（用法位掩码），最后调 `arg_0` 的 `[ecx+4]`（设备 AddRef）和 `arg_0` 的 `[edx+18h]`（登记到设备）。 | verified |
| `0x10030BE9` | 627 | `sub_10030BE9` | ★ 建动画对象：`malloc` → `sub_1002B8DE`（构造 + 回调 `sub_10029EC0`）→ | verified |
| `0x10030E5C` | 1143 | `sub_10030E5C` | 第二套动画创建：`sub_10029EC3` 初始化，5 次 `malloc`，`sub_1002B8DE`/`sub_1002B91F`/ | verified |
| `0x100312D3` | 299 | `sub_100312D3` | 标准堆排序（sift-down）：`arg_0`=索引数组、`arg_4`=float 键数组、`arg_8`=元素数；两阶段（建堆 + 逐个下沉），比较用 `fld/fcomp` + `fnstsw ax` + `test ah,41h`。 | verified |
| `0x100313FE` | 195 | `sub_100313FE` | 与 `0x100312D3` 同一算法的**简化/截断版本**（只保留第一阶段建堆 + 相同比较指纹 `test ah,41h`），入口参数 10 个。 | verified |
| `0x100314C1` | 352 | `sub_100314C1` | `0x10030A89` 的**逐指令镜像**（同 vtable `off_100694A8`、同 352 B、同位测试序列），仅 caller 不同——典型的**两个派生类共用基类构造**（SW/HW 或 PS/VS 双份）。 | verified |
| `0x10031621` | 457 | `sub_10031621` | **SEH 保护的网格分块加载**（`__EH_prolog`）。调 `sub_100013F0`（new）×2、`sub_10030A89`、`sub_100319A7`、`sub_100314C1`、`sub_100317EA`、`sub_100326B7`；虚槽 `+4`×2/`+8`×2；**`TABLE: loc_100663C9`（SEH 展开表）**；字段 `+0x28`×7（**大对象数组区**）。 | verified |
| `0x100317EA` | 445 | `sub_100317EA` | 把 `this` 的网格数据拷到 `arg_0` 的另一个网格对象：先按 `(this->flag ^ dst->flag) & 0x20` 同步「软件/硬件处理」位，再 `0x1002E6CA` 取顶点缓冲大小、`0x1002B91F` 两次 Lock（分别是 dst 的属性数组、this 的顶点数据 `0x10`），按 `flag&4` 拷 `[+48h]`、`flag&8` 拷 `[+4Ch]` 等分量，最后 Unlock。 | verified |
| `0x100319A7` | 463 | `sub_100319A7` | `0x100317EA` 的兄弟（不同 `0x1002DAC2`/`0x1002E6CA` 组合与不同分量拷贝顺序），对应另一组 FVF 选项。 | verified |
| `0x10031B76` | 628 | `sub_10031B76` | `0x10031621` 的同族（SEH；调 `sub_1002B93E`/`sub_1002B8DE`/`sub_1002B91F`/`sub_1002EE41`/`sub_1002F37D`）；**`TABLE: loc_100663DD` + `sub_10029EC0`**；字段 `+0x44`×7/`+0x30`×5/`+0x58`×4。 | verified |
| `0x10031DEA` | 1150 | `sub_10031DEA` | SEH；**`sub_100013F0`（new）×7 + `sub_100014D0`（delete）×7** —— 7 个并行资源的同时建/拆（典型的 FVF 多流网格）；调 `sub_10029EC3`、`sub_1002B8DE`、`sub_1002B91F`、`sub_1002B900`、`sub_10032268`、`sub_100312D3`；虚槽 `+0x30`/`+0x4C`；**`TABLE: loc_100663F1` + `sub_10029EC0`**；字段 **`+0x30`×17**；**`fld`×10 / `fmul`×4 / `fsub`×4 / `fnstsw`×3** —— 内含 XMath 包围盒比较。 | verified |
| `0x10032268` | 204 | `sub_10032268` | 空间网格查找：`(pos.x+pos.y+pos.z) / gridSize` 取模得格索引，遍历该格链表比对 3 个 float 分量（`fnstsw ax` + `test ah,44h` = 全等指纹），命中后按 `[ecx+0Ch]`（属性 id）与 `arg_1C` 表的 3 个 `word` 比对排除；再用 `div 3` 反算顶点在 face 中的位置。 | verified |
| `0x10032334` | 464 | `sub_10032334` | 与 `0x100317EA` 同构（同样 `and eax,20h` 同步处理位、同样 Lock/Copy/Unlock 骨架），属另一组调用点。 | verified |
| `0x10032504` | 435 | `sub_10032504` | 与 `0x100319A7` 同构。 | verified |
| `0x100326B7` | 213 | `sub_100326B7` | `[eax]` 上 `[ecx+2Ch]`（D3D Lock 虚槽）取缓冲；`0x1002B900` 取 `0x10` 字节（属性/权重头）；再按 `arg_0`（属性 id）是否等于 `[ebx+4]` 决定"整块 `[ebx+30h]×[ebx+2Ch]` 连续拷贝"还是"逐属性经 `0x1002CB61` 换算出连续区间再拷"。 | verified |
| `0x1003278C` | 214 | `sub_1003278C` | 遍历 `[ebx+54h]` 个面组，对每组调 `0x10030581` 分配 + `0x1003066D` 定位属性槽 + `0x100306D2` 选最优面，把每个面的 3 个新索引写进 `arg_4[]`。 | verified |
| `0x10032862` | 765 | `sub_10032862` | `0x1003278C` 的重载外壳（带 `__EH_prolog` 展开），内部复用 `0x10030581`/`0x1003066D`/`0x100307AA`/`0x10030921`/`0x10030537`/`0x1003055C` 全套，是**顶点/索引缓冲的整合 + 属性表构建**总入口。 | verified |
| `0x10032B5F` | 246 | `sub_10032B5F` | `0x1003278C` 的 16 位索引镜像：`0x100307AA`/`0x100308A6`/`0x10030921` 三步。 | verified |
| `0x10032C55` | 845 | `sub_10032C55` | `0x10032862` 的 16 位索引镜像（带 EH）。 | verified |
| `0x10032FA2` | 235 | `sub_10032FA2` | 网格创建工厂：先校验 `arg_8`（FVF）不含 `0xFFFE3000` 的非法位组合、`arg_10`/`arg_14`/`arg_C` 非空、`arg_C&1==0`、`(arg_C&0Eh)!=4`（不能是 D3DXMESH_VB_SHARE 之类）；通过后按 `arg_8&1` 决定走「分配 `0x70`(112) 字节构造 SW 网格」还是另一路径。 | verified |
| `0x1003308D` | 457 | `sub_1003308D` | 5 参数（SEH）；调 `sub_10030A89`（对象构造）、`sub_10032504`、`sub_100314C1`、 | verified |
| `0x10033256` | 768 | `sub_10033256` | 从已有 `ID3DXMesh` 派生新网格的 **SW（SoftwareVertexProcessing）路径**：`0x1002B8DE` 循环回调、`0x1002C514`/`0x1002C4DC`/`0x1002C4FD` 建容器，然后转 `0x1003278C` + `0x10032862` 做面优化，最后 `[ecx+0Ch]` 虚调用收尾。 | verified |
| `0x10033556` | 766 | `sub_10033556` | `0x10033256` 的 **HW（HardwareVertexProcessing）镜像**：转 `0x10032B5F` + `0x10032C55`（16 位索引版优化）。 | verified |
| `0x10033854` | 1654 | `sub_10033854` | 顶层 `CloneMesh` 实现（SW 分支）：`0x1002F83A` 探测、`0x1002BCD7`/`0x1002F469`/`0x1002FBB4` 数次 Lock/Copy、`0x1002BD8F`、转 `0x10033256`、最终 `0x1002B3B3`（COM 对象工厂）+ 4 处 D3D 虚调用（`[ecx+0Ch]`/`[eax+4]`/`[eax+2Ch]`/`[eax+30h]`×2）。 | verified |
| `0x10033ECA` | 1672 | `sub_10033ECA` | `0x10033854` 的 **HW 镜像**，仅把内部 `sub_1002BCD7→sub_1002BF23`、`0x10033256→0x10033556`、`0x1002F83A→0x1003008E` 等换成对应 HW 实现。 | verified |
| `0x10034552` | 418 | `sub_10034552` | ★ 7 参数；`arg_4` 先做 **flag 合法性校验** | verified |
| `0x100346F4` | 121 | `sub_100346F4` | ★ **flag 白名单校验器**：`arg_4 & 0xE0FFEFFFh` 必须为 0，否则 | verified |
| `0x1003476D` | 418 | `sub_1003476D` | SEH；调 `sub_100013F0`（new）、`sub_100314C1`、`sub_1002E6CA`、`sub_1002F0B4`、`sub_1002B91F`、`sub_10033ECA`；虚槽 `+0x30`×2/`+4`/`+8`；**`TABLE: loc_1006649C`**；字段 `+0x30`×5/`+0x28`×4/`+0x40`×2/`+0x3C`×2。 | verified |
| `0x1003490F` | 121 | `sub_1003490F` | 调 `sub_1002B91F`、`sub_10033ECA`；虚槽 `+0x30`；字段 `+0x40`×3/`+0x3C`。 | verified |
| `0x10034988` | 24 | `sub_10034988` | 递归销毁 `[ecx+4]` 起的链：先取 `[ecx+4]` 判空，再自递归 + `sub_100014D0` 释放。 | verified |
| `0x100349A0` | 28 | `sub_100349A0` | `??_G` 标量删除析构：调 `0x10034988` 释放链，`arg_0&1` 时再 `operator delete`。 | verified |
| `0x100349BC` | 215 | `sub_100349BC` | 几何求交：`fmul arg_4,arg_4` 得半径方并 `fcomp flt_100672B8`（=0.0）判半径是否为 0；调 `0x10034A93` 求最近点，再算 `(中心-点)` 与方向向量点积、除以 `dot(dir,dir)` 得参数 t，用 **`test ah,5`（大于指纹）** 和 **`test ah,41h`（等于指纹）** 双重判定 t 与 1.0 的关系 ⇒ 判定命中是否在射线上。 | verified |
| `0x10034A93` | 347 | `sub_10034A93` | 求线段上距给定点最近的点：先三轴 `test ah,44h` 判两点是否重合（重合直接返回 0）；否则把点按 `arg_8` 基址做相对化，逐轴 `fld/fsub/fmul` 求投影参数，末尾 `test ah,41h` 判 t<=1 与 t>=0 做钳制。 | verified |
| `0x10034BEE` | 487 | `sub_10034BEE` | 由三点求平面方程 `Ax+By+Cz+D=0`：两次 `fsub` 得两条边向量，叉积得法线（`fmul`/`faddp`/`fsubp` 序列可读），`test ah,5` 判法线长度 >0 后归一化，`D = -dot(n, p0)`。 | verified |
| `0x10034DD5` | 1223 | `sub_10034DD5` | 网格绘制（SW 路径）：`0x10029EC3` 解析顶点声明拿 stride，10 处 D3D 设备虚调用（`[eax+20h]` SetStreamSource、`[eax+18h]` SetIndices、`[eax+14h]`/`[eax+10h]` 设置状态、`[eax+48h]`/`[eax+40h]`/`[eax+38h]`/`[eax+44h]`/`[eax+3Ch]` 等），配合 `0x10034BEE`（平面）与 `0x100349A0`（析构）做子集绘制。 | verified |
| `0x1003529C` | 1226 | `sub_1003529C` | `0x10034DD5` 的 HW 镜像（同 603 行、同 10 处虚调用序列）。 | verified |
| `0x10035766` | 79 | `sub_10035766` | 绘制分发器：`arg_0` 空则返回 `8876086Ch`（`D3DERR_INVALIDCALL`）；否则 `[eax+20h]`（`GetSoftwareVertexProcessing`）判 SW/HW，**SW 走 `0x10034DD5`、HW 走 `0x1003529C`**，共 10 个参数。 | verified |
| `0x100357B5` | 45 | `sub_100357B5` | [库] CRT/STL 运行库代码（45B） | library |
| `0x100357E2` | 13 | `sub_100357E2` | [库] CRT/STL 运行库代码（13B） | library |
| `0x100357EF` | 6 | `sub_100357EF` | [库] CRT/STL 运行库代码（6B） | library |
| `0x100357F5` | 42 | `sub_100357F5` | [库] CRT/STL 运行库代码（42B） | library |
| `0x1003581F` | 142 | `sub_1003581F` | [库] CRT/STL 运行库代码（142B） | library |
| `0x100358AD` | 42 | `sub_100358AD` | [库] CRT/STL 运行库代码（42B） | library |
| `0x100358D7` | 175 | `sub_100358D7` | [库] CRT/STL 运行库代码（175B） | library |
| `0x10035986` | 47 | `sub_10035986` | [库] CRT/STL 运行库代码（47B） | library |
| `0x100359B5` | 67 | `sub_100359B5` | [库] CRT/STL 运行库代码（67B） | library |
| `0x100359F8` | 13 | `sub_100359F8` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10035A1F` | 13 | `sub_10035A1F` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10035A2C` | 6 | `sub_10035A2C` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10035A32` | 42 | `sub_10035A32` | [库] CRT/STL 运行库代码（42B） | library |
| `0x10035A5C` | 174 | `sub_10035A5C` | [库] CRT/STL 运行库代码（174B） | library |
| `0x10035B0A` | 42 | `sub_10035B0A` | [库] CRT/STL 运行库代码（42B） | library |
| `0x10035B34` | 209 | `sub_10035B34` | [库] CRT/STL 运行库代码（209B） | library |
| `0x10035C05` | 47 | `sub_10035C05` | [库] CRT/STL 运行库代码（47B） | library |
| `0x10035C34` | 93 | `sub_10035C34` | [库] CRT/STL 运行库代码（93B） | library |
| `0x10035C9E` | 139 | `sub_10035C9E` | [库] CRT/STL 运行库代码（139B） | library |
| `0x10035D29` | 13 | `sub_10035D29` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10035D36` | 6 | `sub_10035D36` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10035D49` | 102 | `sub_10035D49` | [库] CRT/STL 运行库代码（102B） | library |
| `0x10035DAF` | 17 | `sub_10035DAF` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10035DC0` | 6 | `sub_10035DC0` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10035DC6` | 17 | `sub_10035DC6` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10035DE4` | 240 | `sub_10035DE4` | [库] CRT/STL 运行库代码（240B） | library |
| `0x10035EE1` | 42 | `sub_10035EE1` | [库] CRT/STL 运行库代码（42B） | library |
| `0x10035F0B` | 209 | `sub_10035F0B` | [库] CRT/STL 运行库代码（209B） | library |
| `0x10035FDC` | 42 | `sub_10035FDC` | [库] CRT/STL 运行库代码（42B） | library |
| `0x10036006` | 243 | `sub_10036006` | [库] CRT/STL 运行库代码（243B） | library |
| `0x100360F9` | 47 | `sub_100360F9` | [库] CRT/STL 运行库代码（47B） | library |
| `0x10036128` | 119 | `sub_10036128` | [库] CRT/STL 运行库代码（119B） | library |
| `0x100361AC` | 159 | `sub_100361AC` | [库] CRT/STL 运行库代码（159B） | library |
| `0x10036258` | 202 | `sub_10036258` | [库] CRT/STL 运行库代码（202B） | library |
| `0x10036322` | 13 | `sub_10036322` | [库] CRT/STL 运行库代码（13B） | library |
| `0x1003632F` | 6 | `sub_1003632F` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10036335` | 566 | `sub_10036335` | [库] CRT/STL 运行库代码（566B） | library |
| `0x1003656B` | 13 | `sub_1003656B` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10036578` | 6 | `sub_10036578` | [库] CRT/STL 运行库代码（6B） | library |
| `0x1003657E` | 109 | `sub_1003657E` | [库] CRT/STL 运行库代码（109B） | library |
| `0x100365F8` | 566 | `sub_100365F8` | [库] CRT/STL 运行库代码（566B） | library |
| `0x1003682E` | 13 | `sub_1003682E` | [库] CRT/STL 运行库代码（13B） | library |
| `0x1003683B` | 6 | `sub_1003683B` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10036841` | 909 | `sub_10036841` | [库] CRT/STL 运行库代码（909B） | library |
| `0x10036BCE` | 46 | `sub_10036BCE` | [库] CRT/STL 运行库代码（46B） | library |
| `0x10036BFC` | 6 | `sub_10036BFC` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10036C02` | 92 | `sub_10036C02` | [库] CRT/STL 运行库代码（92B） | library |
| `0x10036C5E` | 46 | `sub_10036C5E` | [库] CRT/STL 运行库代码（46B） | library |
| `0x10036C8C` | 6 | `sub_10036C8C` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10036C92` | 92 | `sub_10036C92` | [库] CRT/STL 运行库代码（92B） | library |
| `0x10036CEE` | 28 | `sub_10036CEE` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10036D0A` | 122 | `sub_10036D0A` | [库] CRT/STL 运行库代码（122B） | library |
| `0x10036D84` | 28 | `sub_10036D84` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10036DA0` | 123 | `sub_10036DA0` | [库] CRT/STL 运行库代码（123B） | library |
| `0x10036E1B` | 28 | `sub_10036E1B` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10036E37` | 124 | `sub_10036E37` | [库] CRT/STL 运行库代码（124B） | library |
| `0x10036EB3` | 32 | `sub_10036EB3` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10036ED3` | 6 | `sub_10036ED3` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10036ED9` | 258 | `sub_10036ED9` | [库] CRT/STL 运行库代码（258B） | library |
| `0x10036FDB` | 13 | `sub_10036FDB` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10036FE8` | 6 | `sub_10036FE8` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10036FEE` | 226 | `sub_10036FEE` | [库] CRT/STL 运行库代码（226B） | library |
| `0x100370D0` | 46 | `sub_100370D0` | [库] CRT/STL 运行库代码（46B） | library |
| `0x100370FE` | 6 | `sub_100370FE` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10037104` | 17 | `sub_10037104` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10037115` | 39 | `sub_10037115` | [库] CRT/STL 运行库代码（39B） | library |
| `0x1003713C` | 230 | `sub_1003713C` | [库] CRT/STL 运行库代码（230B） | library |
| `0x10037222` | 148 | `sub_10037222` | [库] CRT/STL 运行库代码（148B） | library |
| `0x100372DD` | 157 | `sub_100372DD` | [库] CRT/STL 运行库代码（157B） | library |
| `0x10037387` | 308 | `sub_10037387` | [库] CRT/STL 运行库代码（308B） | library |
| `0x100374BB` | 32 | `sub_100374BB` | [库] CRT/STL 运行库代码（32B） | library |
| `0x100374DB` | 92 | `sub_100374DB` | [库] CRT/STL 运行库代码（92B） | library |
| `0x10037537` | 46 | `sub_10037537` | [库] CRT/STL 运行库代码（46B） | library |
| `0x10037565` | 6 | `sub_10037565` | [库] CRT/STL 运行库代码（6B） | library |
| `0x1003756B` | 217 | `sub_1003756B` | [库] CRT/STL 运行库代码（217B） | library |
| `0x10037644` | 13 | `sub_10037644` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10037651` | 6 | `sub_10037651` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10037657` | 150 | `sub_10037657` | [库] CRT/STL 运行库代码（150B） | library |
| `0x100376FA` | 185 | `sub_100376FA` | [库] CRT/STL 运行库代码（185B） | library |
| `0x100377B3` | 13 | `sub_100377B3` | [库] CRT/STL 运行库代码（13B） | library |
| `0x100377C0` | 6 | `sub_100377C0` | [库] CRT/STL 运行库代码（6B） | library |
| `0x100377C6` | 180 | `sub_100377C6` | [库] CRT/STL 运行库代码（180B） | library |
| `0x1003787A` | 6 | `sub_1003787A` | [跳板] 转发到目标函数（6B） | thunk |
| `0x10037880` | 126 | `sub_10037880` | [库] CRT/STL 运行库代码（126B） | library |
| `0x100378FE` | 6 | `sub_100378FE` | [跳板] 转发到目标函数（6B） | thunk |
| `0x10037904` | 155 | `sub_10037904` | [库] CRT/STL 运行库代码（155B） | library |
| `0x1003799F` | 36 | `sub_1003799F` | [库] CRT/STL 运行库代码（36B） | library |
| `0x100379C3` | 6 | `sub_100379C3` | [库] CRT/STL 运行库代码（6B） | library |
| `0x100379C9` | 227 | `sub_100379C9` | [库] CRT/STL 运行库代码（227B） | library |
| `0x10037AAC` | 42 | `sub_10037AAC` | [库] CRT/STL 运行库代码（42B） | library |
| `0x10037AD6` | 87 | `sub_10037AD6` | [库] CRT/STL 运行库代码（87B） | library |
| `0x10037B2D` | 17 | `sub_10037B2D` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10037B3E` | 47 | `sub_10037B3E` | [库] CRT/STL 运行库代码（47B） | library |
| `0x10037B6D` | 139 | `sub_10037B6D` | [库] CRT/STL 运行库代码（139B） | library |
| `0x10037BF8` | 13 | `sub_10037BF8` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10037C05` | 6 | `sub_10037C05` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10037C0B` | 164 | `sub_10037C0B` | [库] CRT/STL 运行库代码（164B） | library |
| `0x10037CBC` | 162 | `sub_10037CBC` | [库] CRT/STL 运行库代码（162B） | library |
| `0x10037D6B` | 56 | `sub_10037D6B` | [库] CRT/STL 运行库代码（56B） | library |
| `0x10037DA3` | 13 | `sub_10037DA3` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10037DB0` | 6 | `sub_10037DB0` | [库] CRT/STL 运行库代码（6B） | library |
| `0x10037DB6` | 162 | `sub_10037DB6` | [库] CRT/STL 运行库代码（162B） | library |
| `0x10037E65` | 159 | `sub_10037E65` | [库] CRT/STL 运行库代码（159B） | library |
| `0x10037F04` | 141 | `sub_10037F04` | [库] CRT/STL 运行库代码（141B） | library |
| `0x10037F91` | 107 | `sub_10037F91` | [库] CRT/STL 运行库代码（107B） | library |
| `0x10037FFC` | 128 | `sub_10037FFC` | [库] CRT/STL 运行库代码（128B） | library |
| `0x1003807C` | 60 | `sub_1003807C` | [库] CRT/STL 运行库代码（60B） | library |
| `0x100380B8` | 160 | `sub_100380B8` | [库] CRT/STL 运行库代码（160B） | library |
| `0x10038158` | 191 | `sub_10038158` | [库] CRT/STL 运行库代码（191B） | library |
| `0x10038217` | 365 | `sub_10038217` | [库] CRT/STL 运行库代码（365B） | library |
| `0x100383A4` | 390 | `sub_100383A4` | [库] CRT/STL 运行库代码（390B） | library |
| `0x1003854A` | 185 | `sub_1003854A` | [库] CRT/STL 运行库代码（185B） | library |
| `0x10038603` | 57 | `sub_10038603` | [库] CRT/STL 运行库代码（57B） | library |
| `0x1003863C` | 692 | `sub_1003863C` | [库] CRT/STL 运行库代码（692B） | library |
| `0x100388F0` | 218 | `sub_100388F0` | [库] CRT/STL 运行库代码（218B） | library |
| `0x100389CA` | 191 | `sub_100389CA` | [库] CRT/STL 运行库代码（191B） | library |
| `0x10038A89` | 986 | `sub_10038A89` | [库] CRT/STL 运行库代码（986B） | library |
| `0x10038E63` | 36 | `sub_10038E63` | [库] CRT/STL 运行库代码（36B） | library |
| `0x10038E87` | 117 | `sub_10038E87` | [库] CRT/STL 运行库代码（117B） | library |
| `0x10038EFC` | 226 | `sub_10038EFC` | [库] CRT/STL 运行库代码（226B） | library |
| `0x10038FDE` | 49 | `sub_10038FDE` | [库] CRT/STL 运行库代码（49B） | library |
| `0x1003900F` | 223 | `sub_1003900F` | [库] CRT/STL 运行库代码（223B） | library |
| `0x100390EE` | 211 | `sub_100390EE` | [库] CRT/STL 运行库代码（211B） | library |
| `0x100391C1` | 810 | `sub_100391C1` | [库] CRT/STL 运行库代码（810B） | library |
| `0x100394EB` | 422 | `sub_100394EB` | [库] CRT/STL 运行库代码（422B） | library |
| `0x10039691` | 134 | `sub_10039691` | [库] CRT/STL 运行库代码（134B） | library |
| `0x10039717` | 740 | `sub_10039717` | [库] CRT/STL 运行库代码（740B） | library |
| `0x100399FB` | 1651 | `sub_100399FB` | [库] CRT/STL 运行库代码（1651B） | library |
| `0x1003A06E` | 64 | `sub_1003A06E` | [库] CRT/STL 运行库代码（64B） | library |
| `0x1003A0AE` | 42 | `sub_1003A0AE` | [库] CRT/STL 运行库代码（42B） | library |
| `0x1003A0D8` | 261 | `sub_1003A0D8` | [库] CRT/STL 运行库代码（261B） | library |
| `0x1003A1DD` | 249 | `sub_1003A1DD` | [库] CRT/STL 运行库代码（249B） | library |
| `0x1003A2D6` | 32 | `sub_1003A2D6` | [库] CRT/STL 运行库代码（32B） | library |
| `0x1003A2F6` | 18 | `sub_1003A2F6` | [库] CRT/STL 运行库代码（18B） | library |
| `0x1003A308` | 278 | `sub_1003A308` | [库] CRT/STL 运行库代码（278B） | library |
| `0x1003A41E` | 126 | `sub_1003A41E` | [库] CRT/STL 运行库代码（126B） | library |
| `0x1003A49C` | 132 | `sub_1003A49C` | [库] CRT/STL 运行库代码（132B） | library |
| `0x1003A520` | 292 | `sub_1003A520` | [库] CRT/STL 运行库代码（292B） | library |
| `0x1003A644` | 300 | `sub_1003A644` | [库] CRT/STL 运行库代码（300B） | library |
| `0x1003A770` | 367 | `sub_1003A770` | [库] CRT/STL 运行库代码（367B） | library |
| `0x1003A8DF` | 353 | `sub_1003A8DF` | [库] CRT/STL 运行库代码（353B） | library |
| `0x1003AA40` | 200 | `sub_1003AA40` | [库] CRT/STL 运行库代码（200B） | library |
| `0x1003AB08` | 2110 | `sub_1003AB08` | [库] CRT/STL 运行库代码（2110B） | library |
| `0x1003B346` | 21 | `sub_1003B346` | [库] CRT/STL 运行库代码（21B） | library |
| `0x1003B35B` | 38 | `sub_1003B35B` | 虚表槽 off_10069DA0[0x18]；调用 1 个内部函数；被 2 处调用 | evidence |
| `0x1003B381` | 13 | `sub_1003B381` | **引用计数 +1 并返回新值（AddRef）**。 | verified |
| `0x1003B38E` | 32 | `sub_1003B38E` | **★★ 引用计数 -1（Release）**；归零时经 **`vtable+0x14`** 调销毁。 | verified |
| `0x1003B3AE` | 10 | `sub_1003B3AE` | **取对象 `+0x0C` 字段的 getter**。 | verified |
| `0x1003B3B8` | 10 | `sub_1003B3B8` | **取对象 `+0x08` 字段的 getter**。 | verified |
| `0x1003B3C2` | 27 | `sub_1003B3C2` | [库] CRT/STL 运行库代码（27B） | library |
| `0x1003B3DD` | 28 | `sub_1003B3DD` | 调 `sub_1003B3C2` 后按 `arg&1` free。 | verified |
| `0x1003B3F9` | 49 | `sub_1003B3F9` | ★ 存源指针到 `+8`，按 `size + 0x10` 申请对齐缓冲， | verified |
| `0x1003B42A` | 36 | `sub_1003B42A` | 申请 `size` 字节，成功后设 `[+0x10] = [+0x0C]`、`[+0x14] = [+0x8] + [+0x0C]` | verified |
| `0x1003B44E` | 269 | `sub_1003B44E` | [库] CRT/STL 运行库代码（269B） | library |
| `0x1003B55B` | 28 | `sub_1003B55B` | **标量删除析构（scalar deleting destructor）**：`arg_0 & 1` 决定是否 `operator delete`。 | verified |
| `0x1003B577` | 71 | `sub_1003B577` | 虚表槽 off_10069DA0[0x00]；无内部调用者（入口/回调/导出） | evidence |
| `0x1003B5BE` | 24 | `sub_1003B5BE` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1003B5D6` | 22 | `sub_1003B5D6` | [库] CRT/STL 运行库代码（22B） | library |
| `0x1003B5EC` | 28 | `sub_1003B5EC` | 虚表槽 off_10069DDC[0x14]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x1003B608` | 5 | `sub_1003B608` | [库] CRT/STL 运行库代码（5B） | library |
| `0x1003B60D` | 81 | `sub_1003B60D` | [库] CRT/STL 运行库代码（81B） | library |
| `0x1003B65E` | 87 | `sub_1003B65E` | [库] CRT/STL 运行库代码（87B） | library |
| `0x1003B6B5` | 144 | `sub_1003B6B5` | [库] CRT/STL 运行库代码（144B） | library |
| `0x1003B745` | 92 | `sub_1003B745` | [库] CRT/STL 运行库代码（92B） | library |
| `0x1003B7A1` | 37 | `sub_1003B7A1` | [库] CRT/STL 运行库代码（37B） | library |
| `0x1003B7C6` | 153 | `sub_1003B7C6` | [库] CRT/STL 运行库代码（153B） | library |
| `0x1003B85F` | 56 | `sub_1003B85F` | [库] CRT/STL 运行库代码（56B） | library |
| `0x1003B897` | 165 | `sub_1003B897` | [库] CRT/STL 运行库代码（165B） | library |
| `0x1003B93C` | 180 | `sub_1003B93C` | [库] CRT/STL 运行库代码（180B） | library |
| `0x1003B9F0` | 221 | `sub_1003B9F0` | [库] CRT/STL 运行库代码（221B） | library |
| `0x1003BACD` | 25 | `sub_1003BACD` | [库] CRT/STL 运行库代码（25B） | library |
| `0x1003BAE6` | 89 | `sub_1003BAE6` | [库] CRT/STL 运行库代码（89B） | library |
| `0x1003BB3F` | 28 | `sub_1003BB3F` | `??_G` 标量删除析构：调 `0x1003BAE6` 释放内部两个缓冲，`arg_0&1` 时再释放自身。 | verified |
| `0x1003BB5B` | 1814 | `sub_1003BB5B` | **BMP 文件解析 + 表面创建**：入口校验 `arg_4 >= 0x28`（BMP 头最小 40 B）、`*(DWORD*)arg_0 >= 0x28`；读 `[edi+4]` 文件大小、`[edi+8]` 宽高（取绝对值）、`[edi+0Eh]` 位深（`cmp dx,8` 判 palette 上限）、`[edi+20h]` 压缩方式；按 `bpp` 算行跨距并校验 `org+size <= arg_4`；`[edi+0Ch]` 必须是 1（planes）。 | verified |
| `0x1003C271` | 27 | `sub_1003C271` | 取 `[esi]`（setjmp 环境）→ `[eax+8]`（cleanup 回调）调用 → `_longjmp(esi+0x84, 1)` 跳回。 | verified |
| `0x1003C28D` | 29 | `sub_1003C28D` | 分配 `0xC8`(200) 字节栈缓冲，调 `[ecx+0Ch]`（`format_message`）填充后返回——**libjpeg `output_message` 的默认实现**。 | verified |
| `0x1003C2AA` | 21 | `sub_1003C2AA` | 取 `[esi+14h]` 的进度结构，把 `[eax+1Ch]`/`[eax+20h]` 两个计数拷进 `[eax]`/`[eax+4]`——**libjpeg `progress_monitor` 的默认空实现**（只更新统计）。 | verified |
| `0x1003C2BF` | 17 | `sub_1003C2BF` | ★ **内存统计计数器**：`obj[+0x14]` 指向的统计结构里， | verified |
| `0x1003C2D0` | 624 | `sub_1003C2D0` | ★ **带 `__setjmp3` 异常保护的 DIB 解码**：异常路径 → `E_FAIL`； | verified |
| `0x1003C540` | 1191 | `sub_1003C540` | ★ 位于 **PSGP 区间**（`0x100357B5–0x1003BAE6` 之外， | verified |
| `0x1003C9E7` | 646 | `sub_1003C9E7` | 结构相同，配对函数。 | verified |
| `0x1003CC6D` | 67 | `sub_1003CC6D` | 单下游 `sub_10049445`，仅 `be`（无符号 ≤）一种条件跳转，无 FPU。 | verified |
| `0x1003CCB0` | 11 | `sub_1003CCB0` | [库] CRT/STL 运行库代码（11B） | library |
| `0x1003CCBC` | 1430 | `sub_1003CCBC` | **本批调用最密集的函数（30 个下游）**，含 11 条 FPU 指令， | verified |
| `0x1003D252` | 833 | `sub_1003D252` | 5 个下游：`sub_10038E63`、**`sub_100013F0` ×2**、**`sub_1003BACD` ×2** | verified |
| `0x1003D593` | 48 | `sub_1003D593` | ★★ **BMP 文件头校验 + 转交解码器**： | verified |
| `0x1003D5C3` | 469 | `sub_1003D5C3` | ★★ **多格式 DIB 解码分派**。表驱动循环，**7 个 case：`5, 4, 1, 3, 2, 6, 0`** | verified |
| `0x1003D798` | 10 | `sub_1003D798` | [库] CRT/STL 运行库代码（10B） | library |
| `0x1003D7A2` | 30 | `sub_1003D7A2` | [库] CRT/STL 运行库代码（30B） | library |
| `0x1003D7C0` | 13 | `unknown_libname_30` | [库] CRT/STL 运行库代码（13B） | library |
| `0x1003D7CD` | 9 | `sub_1003D7CD` | [库] CRT/STL 运行库代码（9B） | library |
| `0x1003D7D6` | 701 | `sub_1003D7D6` | [库] CRT/STL 运行库代码（701B） | library |
| `0x1003DA93` | 76 | `sub_1003DA93` | [库] CRT/STL 运行库代码（76B） | library |
| `0x1003DADF` | 1140 | `sub_1003DADF` | [库] CRT/STL 运行库代码（1140B） | library |
| `0x1003DF53` | 398 | `sub_1003DF53` | [库] CRT/STL 运行库代码（398B） | library |
| `0x1003E0E1` | 294 | `sub_1003E0E1` | [库] CRT/STL 运行库代码（294B） | library |
| `0x1003E207` | 49 | `sub_1003E207` | [库] CRT/STL 运行库代码（49B） | library |
| `0x1003E238` | 232 | `sub_1003E238` | [库] CRT/STL 运行库代码（232B） | library |
| `0x1003E320` | 278 | `sub_1003E320` | 单下游 `sub_1003E0E1`，含 **`ge`/`l` 有符号比较**（无 `b`/`be` 无符号比较）—— | verified |
| `0x1003E436` | 56 | `sub_1003E436` | [库] CRT/STL 运行库代码（56B） | library |
| `0x1003E46E` | 47 | `sub_1003E46E` | [库] CRT/STL 运行库代码（47B） | library |
| `0x1003E49D` | 49 | `sub_1003E49D` | [库] CRT/STL 运行库代码（49B） | library |
| `0x1003E4CE` | 336 | `sub_1003E4CE` | [库] CRT/STL 运行库代码（336B） | library |
| `0x1003E61E` | 292 | `sub_1003E61E` | [库] CRT/STL 运行库代码（292B） | library |
| `0x1003E742` | 335 | `sub_1003E742` | [库] CRT/STL 运行库代码（335B） | library |
| `0x1003E891` | 339 | `sub_1003E891` | [库] CRT/STL 运行库代码（339B） | library |
| `0x1003E9E4` | 319 | `sub_1003E9E4` | [库] CRT/STL 运行库代码（319B） | library |
| `0x1003EB23` | 155 | `sub_1003EB23` | [库] CRT/STL 运行库代码（155B） | library |
| `0x1003EBBE` | 332 | `sub_1003EBBE` | [库] CRT/STL 运行库代码（332B） | library |
| `0x1003ED0A` | 289 | `sub_1003ED0A` | [库] CRT/STL 运行库代码（289B） | library |
| `0x1003EE2B` | 332 | `sub_1003EE2B` | [库] CRT/STL 运行库代码（332B） | library |
| `0x1003EF77` | 319 | `sub_1003EF77` | [库] CRT/STL 运行库代码（319B） | library |
| `0x1003F0B6` | 312 | `sub_1003F0B6` | [库] CRT/STL 运行库代码（312B） | library |
| `0x1003F1EE` | 241 | `sub_1003F1EE` | [库] CRT/STL 运行库代码（241B） | library |
| `0x1003F2DF` | 514 | `sub_1003F2DF` | [库] CRT/STL 运行库代码（514B） | library |
| `0x1003F4E1` | 516 | `sub_1003F4E1` | [库] CRT/STL 运行库代码（516B） | library |
| `0x1003F6E5` | 1027 | `sub_1003F6E5` | [库] CRT/STL 运行库代码（1027B） | library |
| `0x1003FB08` | 1170 | `sub_1003FB08` | [库] CRT/STL 运行库代码（1170B） | library |
| `0x1003FF9A` | 256 | `sub_1003FF9A` | [库] CRT/STL 运行库代码（256B） | library |
| `0x1004009A` | 998 | `sub_1004009A` | [库] CRT/STL 运行库代码（998B） | library |
| `0x10040480` | 1841 | `sub_10040480` | [库] CRT/STL 运行库代码（1841B） | library |
| `0x10040BB1` | 930 | `sub_10040BB1` | [库] CRT/STL 运行库代码（930B） | library |
| `0x10040F53` | 282 | `sub_10040F53` | [库] CRT/STL 运行库代码（282B） | library |
| `0x1004106D` | 16 | `sub_1004106D` | [库] CRT/STL 运行库代码（16B） | library |
| `0x1004107D` | 105 | `sub_1004107D` | [库] CRT/STL 运行库代码（105B） | library |
| `0x100410E6` | 6 | `sub_100410E6` | [库] CRT/STL 运行库代码（6B） | library |
| `0x100410EC` | 22 | `sub_100410EC` | [库] CRT/STL 运行库代码（22B） | library |
| `0x10041102` | 5 | `sub_10041102` | [库] CRT/STL 运行库代码（5B） | library |
| `0x10041107` | 1043 | `sub_10041107` | [库] CRT/STL 运行库代码（1043B） | library |
| `0x1004151A` | 5 | `sub_1004151A` | [库] CRT/STL 运行库代码（5B） | library |
| `0x1004151F` | 859 | `sub_1004151F` | [库] CRT/STL 运行库代码（859B） | library |
| `0x1004187A` | 19 | `sub_1004187A` | [库] CRT/STL 运行库代码（19B） | library |
| `0x1004188D` | 3 | `nullsub_10` | [跳板] 转发到目标函数（3B） | thunk |
| `0x10041890` | 759 | `sub_10041890` | ★★★ **D3DX8 像素格式转换核心例程** —— 首次把上批 21 个转换器簇的调用目标展开。 | verified |
| `0x10041B87` | 1 | `nullsub_2` | [跳板] 转发到目标函数（1B） | thunk |
| `0x10041B88` | 160 | `sub_10041B88` | **三次 `sub_100014D0` 调用**（同一函数连调 3 次，参数不同）+ `sub_1004187A`； | verified |
| `0x10041C28` | 1018 | `sub_10041C28` | **★★★ DXT 块解码核心（与 B047 的 `0x10043DF3` 同族）。** | verified |
| `0x10042022` | 35 | `sub_10042022` | 引用 `dword_10079790`，**零条件跳转、零调用** —— 无分支的简单写操作。 | verified |
| `0x10042045` | 588 | `sub_10042045` | [库] CRT/STL 运行库代码（588B） | library |
| `0x10042291` | 28 | `sub_10042291` | 调 `sub_1004187A`（基类析构）后，若 `arg & 1` 则 `free`；返回 this。 | verified |
| `0x100422AD` | 123 | `sub_100422AD` | [库] CRT/STL 运行库代码（123B） | library |
| `0x10042328` | 204 | `sub_10042328` | 框架的公共虚拟方法。读 `[+0x1058]`（每行元素）、`[+0x1068]`， | verified |
| `0x100423F4` | 112 | `sub_100423F4` | **本批结构最清晰的可读函数**。完整逻辑： | verified |
| `0x10042464` | 236 | `sub_10042464` | 与 `0x10041C28` **完全同族的开头**（同样的 `cmp [ecx+1048h],0` → `call sub_10041890` → `imul [+0x1050]*arg_0` 序列），下游多了颜色掩码处理。 | verified |
| `0x10042550` | 291 | `sub_10042550` | ★ 单个 unpack 的**完整样板**（其余 14 个同构）。先 `sub_10042022` 改 | verified |
| `0x10042673` | 257 | `sub_10042673` | 虚表槽 off_10069F64[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042774` | 257 | `sub_10042774` | 虚表槽 off_10069F74[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042875` | 257 | `sub_10042875` | 虚表槽 off_10069FA4[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042976` | 285 | `sub_10042976` | 虚表槽 off_10069FB4[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042A93` | 291 | `sub_10042A93` | 虚表槽 off_10069FD8[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042BB6` | 254 | `sub_10042BB6` | 虚表槽 off_10069FE8[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042CB4` | 169 | `sub_10042CB4` | 虚表槽 off_10069FF8[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042D5D` | 291 | `sub_10042D5D` | 虚表槽 off_1006A008[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042E80` | 257 | `sub_10042E80` | 虚表槽 off_1006A018[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10042F81` | 291 | `sub_10042F81` | 虚表槽 off_1006A028[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x100430A4` | 208 | `sub_100430A4` | 虚表槽 off_1006A038[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10043174` | 280 | `sub_10043174` | 虚表槽 off_1006A048[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x1004328C` | 197 | `sub_1004328C` | 虚表槽 off_1006A058[0x08]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10043351` | 197 | `sub_10043351` | 虚表槽 off_1006A068[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10043416` | 246 | `sub_10043416` | 虚表槽 off_1006A078[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x1004350C` | 235 | `sub_1004350C` | 虚表槽 off_1006A088[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x100435F7` | 213 | `sub_100435F7` | 像素格式转换（**带 `+0x1048` 路径判断版**，同族中最小者）。 | verified |
| `0x100436CC` | 261 | `sub_100436CC` | 像素格式转换（**带 `+0x1048` 路径判断版**）。 | verified |
| `0x100437D1` | 267 | `sub_100437D1` | 同上族。`+0x1048` 判断 → `sub_10041890` → 读 `+0x1050`。 | verified |
| `0x100438DC` | 314 | `sub_100438DC` | 同上族。`+0x1048` 判断 + `+0x1050/+0x1054/+0x1058` 三跨度计算。 | verified |
| `0x10043A16` | 214 | `sub_10043A16` | 同上族。 | verified |
| `0x10043AEC` | 266 | `sub_10043AEC` | 同上族。 | verified |
| `0x10043BF6` | 310 | `sub_10043BF6` | 同上族。 | verified |
| `0x10043D2C` | 199 | `sub_10043D2C` | 同上族。 | verified |
| `0x10043DF3` | 199 | `sub_10043DF3` | **★★★ DXT 压缩纹理块解码。** 字段 **`+0x1048`/`+0x1050`/`+0x1054`/`+0x1058`**（纹理管理器的大对象字段）；核心几何： | verified |
| `0x10043EBA` | 238 | `sub_10043EBA` | 同上族。 | verified |
| `0x10043FA8` | 239 | `sub_10043FA8` | 同上族。 | verified |
| `0x10044097` | 348 | `sub_10044097` | 同上族。`cmp [ecx+1048h],0` 后 `sub_10041890`，另用 `+0x1048/+0x1050/+0x1054/+0x1058`。 | verified |
| `0x100441F3` | 140 | `sub_100441F3` | **★★★ DXT 单像素读取 —— 浮点转换清晰可见。** | verified |
| `0x1004427F` | 166 | `sub_1004427F` | unpack 的镜像：同样按 `r*strideR + c*strideC + base` 寻址， | verified |
| `0x10044325` | 156 | `sub_10044325` | 虚表槽 off_10069F64[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x100443C1` | 165 | `sub_100443C1` | 虚表槽 off_10069F74[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044466` | 162 | `sub_10044466` | 虚表槽 off_10069FA4[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044508` | 176 | `sub_10044508` | 虚表槽 off_10069FB4[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x100445B8` | 175 | `sub_100445B8` | 虚表槽 off_10069FD8[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044667` | 214 | `sub_10044667` | 虚表槽 off_1006A028[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x1004473D` | 146 | `sub_1004473D` | 虚表槽 off_1006A038[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x100447CF` | 162 | `sub_100447CF` | 虚表槽 off_10069FE8[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044871` | 114 | `sub_10044871` | 虚表槽 off_10069FF8[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x100448E3` | 178 | `sub_100448E3` | 虚表槽 off_1006A008[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044995` | 159 | `sub_10044995` | 虚表槽 off_1006A018[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044A34` | 135 | `sub_10044A34` | 虚表槽 off_1006A048[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044ABB` | 100 | `sub_10044ABB` | 虚表槽 off_1006A058[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044B1F` | 110 | `sub_10044B1F` | 虚表槽 off_1006A068[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044B8D` | 137 | `sub_10044B8D` | 虚表槽 off_1006A078[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044C16` | 137 | `sub_10044C16` | 虚表槽 off_1006A088[0x04]；调用 1 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x10044C9F` | 130 | `sub_10044C9F` | ★ **像素转换器：2 字节源（双 8 位通道）→ float4**。 | verified |
| `0x10044D21` | 177 | `sub_10044D21` | ★★ **像素转换器：RGB565 → float4**（位域拆解实证）。 | verified |
| `0x10044DD2` | 145 | `sub_10044DD2` | 像素转换器：**4 字节源，读 byte0/byte1/byte3** → `R×k, G×k, 0, B×flt_100674B4`。 | verified |
| `0x10044E63` | 151 | `sub_10044E63` | 像素转换器：**4 字节源，4 个 byte 全读** → float4 四通道全量（`B,G,R,A` 顺序）。 | verified |
| `0x10044EFA` | 131 | `sub_10044EFA` | 像素转换器：**4 字节源，读两个 word（有符号）** → `R×k, G×k, 0, 1`。 | verified |
| `0x10044F7D` | 186 | `sub_10044F7D` | 像素转换器：**4 字节源，两个 word + 常量 B** → `R×k, G×k, B, 1`。 | verified |
| `0x10045037` | 211 | `sub_10045037` | 像素转换器：4 字节源，系数 `flt_10069F10`。 | verified |
| `0x1004510A` | 112 | `sub_1004510A` | 像素转换器：**2 字节源**（`lea esi,[eax+edx*2]`），2 通道。 | verified |
| `0x1004517A` | 142 | `sub_1004517A` | 像素转换器：2 字节源，两个 word → `R×k, G×k, B, 1`。 | verified |
| `0x10045208` | 140 | `sub_10045208` | 像素转换器：4 字节源，另加 `+0x1064` 额外基址偏移。 | verified |
| `0x10045294` | 224 | `sub_10045294` | 像素转换器：4 字节源，`movzx eax,word[esi-2]`（低 16 位）→ `R×k, G×k`。 | verified |
| `0x10045374` | 28 | `sub_10045374` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045390` | 248 | `sub_10045390` | [库] CRT/STL 运行库代码（248B） | library |
| `0x10045488` | 28 | `sub_10045488` | [库] CRT/STL 运行库代码（28B） | library |
| `0x100454A4` | 28 | `sub_100454A4` | **MSVC `scalar deleting destructor`。** `call sub_10045DD7`（构析）→ `test byte [esp+4+arg_0], 1` → `jz` → `call sub_100014D0`（`operator delete`）→ `mov eax,esi` + `retn 4`。 | verified |
| `0x100454C0` | 28 | `sub_100454C0` | [库] CRT/STL 运行库代码（28B） | library |
| `0x100454DC` | 28 | `sub_100454DC` | [库] CRT/STL 运行库代码（28B） | library |
| `0x100454F8` | 492 | `sub_100454F8` | [库] CRT/STL 运行库代码（492B） | library |
| `0x100456E4` | 28 | `sub_100456E4` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045700` | 28 | `sub_10045700` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1004571C` | 721 | `sub_1004571C` | [库] CRT/STL 运行库代码（721B） | library |
| `0x100459ED` | 28 | `sub_100459ED` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045A09` | 28 | `sub_10045A09` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045A25` | 28 | `sub_10045A25` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045A41` | 28 | `sub_10045A41` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045A5D` | 28 | `sub_10045A5D` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045A79` | 141 | `sub_10045A79` | 同族边界/裁剪版：判 `+0x1048` → `sub_10041890`； | verified |
| `0x10045B06` | 28 | `sub_10045B06` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045B22` | 111 | `sub_10045B22` | 同族边界版：`ecx += [ebx+1040h]`、`eax += [ebx+1034h]` → `sub_1004571C`。 | verified |
| `0x10045B91` | 28 | `sub_10045B91` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045BAD` | 498 | `sub_10045BAD` | [库] CRT/STL 运行库代码（498B） | library |
| `0x10045D9F` | 28 | `sub_10045D9F` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045DBB` | 28 | `sub_10045DBB` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045DD7` | 5 | `sub_10045DD7` | [库] CRT/STL 运行库代码（5B） | library |
| `0x10045DDC` | 28 | `sub_10045DDC` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045DF8` | 28 | `sub_10045DF8` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045E14` | 28 | `sub_10045E14` | 同形态删除析构器，构析目标 `sub_10041B88`（**即 `0x10041C28` 的宿主链**）。 | verified |
| `0x10045E30` | 28 | `sub_10045E30` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045E4C` | 257 | `sub_10045E4C` | 纹理对象赋值/拷贝（字段组整体搬运）。 | verified |
| `0x10045F4D` | 28 | `sub_10045F4D` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045F69` | 28 | `sub_10045F69` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045F85` | 28 | `sub_10045F85` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045FA1` | 28 | `sub_10045FA1` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045FBD` | 28 | `sub_10045FBD` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045FD9` | 28 | `sub_10045FD9` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10045FF5` | 28 | `sub_10045FF5` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10046011` | 28 | `sub_10046011` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1004602D` | 28 | `sub_1004602D` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10046049` | 681 | `sub_10046049` | **纹理对象构造。** 分配 + 初始化 `+0x1048`/`+0x1050`/`+0x1054`/`+0x1064` 字段组；`off_10069F34`..`off_1006A1B8` 一整套方法表安装。 | verified |
| `0x100462F2` | 28 | `sub_100462F2` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1004630E` | 28 | `sub_1004630E` | [库] CRT/STL 运行库代码（28B） | library |
| `0x1004632A` | 28 | `sub_1004632A` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10046346` | 24 | `sub_10046346` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1004635E` | 24 | `sub_1004635E` | [库] CRT/STL 运行库代码（24B） | library |
| `0x10046376` | 24 | `sub_10046376` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1004638E` | 24 | `sub_1004638E` | [库] CRT/STL 运行库代码（24B） | library |
| `0x100463A6` | 24 | `sub_100463A6` | [库] CRT/STL 运行库代码（24B） | library |
| `0x100463BE` | 28 | `sub_100463BE` | **删除析构器（`scalar deleting destructor`）。** 形态：`call sub_100463DA`（构析）→ `test byte [esp+4+arg_0], 1` → 置位则 `call sub_100014D0`（`operator delete`）→ `mov eax,esi` + `retn 4`。 | verified |
| `0x100463DA` | 5 | `sub_100463DA` | [跳板] 转发到目标函数（5B） | thunk |
| `0x100463DF` | 73 | `sub_100463DF` | [库] CRT/STL 运行库代码（73B） | library |
| `0x10046428` | 24 | `sub_10046428` | [库] CRT/STL 运行库代码（24B） | library |
| `0x10046440` | 24 | `sub_10046440` | [库] CRT/STL 运行库代码（24B） | library |
| `0x10046458` | 1824 | `sub_10046458` | [库] CRT/STL 运行库代码（1824B） | library |
| `0x10046BD0` | 28 | `sub_10046BD0` | 与 `0x100463BE` **二进制同构**（仅构析目标不同：`sub_10046BEC`）。 | verified |
| `0x10046BEC` | 5 | `sub_10046BEC` | [库] CRT/STL 运行库代码（5B） | library |
| `0x10046C00` | 262 | `sub_10046C00` | [库] CRT/STL 运行库代码（262B） | library |
| `0x10046D10` | 266 | `sub_10046D10` | [库] CRT/STL 运行库代码（266B） | library |
| `0x10046E20` | 213 | `sub_10046E20` | **零 FPU 指令**，纯整型逻辑，含 `be`/`mp` 条件跳转。 | verified |
| `0x10046EF5` | 550 | `sub_10046EF5` | [库] CRT/STL 运行库代码（550B） | library |
| `0x1004711B` | 105 | `sub_1004711B` | [库] CRT/STL 运行库代码（105B） | library |
| `0x10047184` | 53 | `sub_10047184` | 3 参数、**8 条 FPU 指令、零条件跳转** —— | verified |
| `0x1004733C` | 202 | `sub_1004733C` | **本批语义最明确的函数** —— 完整读出： | verified |
| `0x10047406` | 227 | `sub_10047406` | **本批 FPU 指令最多（24 条）**，且**同时含两种对齐掩码**： | verified |
| `0x100474E9` | 142 | `sub_100474E9` | 12 条 FPU，`0xFFFFFFFC`（4 字节对齐），2 类条件跳转。 | verified |
| `0x10047577` | 60 | `sub_10047577` | [库] CRT/STL 运行库代码（60B） | library |
| `0x100475B3` | 192 | `sub_100475B3` | [库] CRT/STL 运行库代码（192B） | library |
| `0x10047673` | 5 | `sub_10047673` | [跳板] 转发到目标函数（5B） | thunk |
| `0x10047678` | 371 | `sub_10047678` | **本批唯一有虚调用的几何函数**：3 处 `call dword ptr [eax+4]`（同一槽 `+4` 调三次）， | verified |
| `0x100477EB` | 154 | `sub_100477EB` | D3DX 错误对象的状态码归一化。`arg_0` 即 `this`。取 `[esi+0x10]`（错误码）后与 `0xC8/0xC9/0xCA/0xD0..0xD2` 一串立即数比较：命中 `0xD0`~`0xD2` 走 `[[esi+0x18C]]` 虚调用（把原码交给内层 `_com_error` 风格对象）；其余一律把 `[esi]` 指向的对外结构的状态字 `+0x14` 写成 `0x12`（`E_FAIL` 族）并把原始码存 `+0x18`。 | verified |
| `0x10047885` | 167 | `sub_10047885` | `0x100477EB` 的"带格式串"兄弟。同样比对 `[esi+0x10]` 的状态码，但额外引用 `+0x17C`/`+0x178` 与 `+0x40`/`+0x60`/`+0x78`，并把状态字写 `0x42`（另一族）；末尾调 `sub_10056F7A`（字符串/缓冲区处理，见下条注释）后走虚槽 `+0x18`。 | verified |
| `0x1004792C` | 99 | `sub_1004792C` | 短转派：先调 `sub_10056F7A`，再按 `[esi+0x10]` 二分支决定调 `sub_100477EB` 还是只写 `0x12`/`0x32` 状态字。是 `0x100477EB` 的前置包装。 | verified |
| `0x1004798F` | 169 | `sub_1004798F` | 清空格式化错误串。反复读写 `+0x17C`/`+0x180`/`+0x60`/`+0x78`/`+0x41`，循环里 `cmp` 到 `0x41` 后落 `[+0x180]`；末尾虚槽 `+4` 触发回调。与 `0x10047A38` 是同一族的"清/写"两半。 | verified |
| `0x10047A38` | 132 | `sub_10047A38` | 把错误串格式化进 `+0x17C` 区。4 次虚调用（槽 `+4`），状态字写 `0x77`（另一族）。与 `0x1004798F` 共享 `+0x78`/`+0x60`/`+0x180` 三字段，是"取/置"对偶。 | verified |
| `0x10047ABC` | 193 | `sub_10047ABC` | 从外部字符串赋值错误描述。先调 `sub_100575B9`（缓冲区/字符串辅助）与 `sub_1004798F`，再逐字节拷贝进 `+0x18C` 指向的结构，`+0x118`/`+0x7C`/`+0x84` 是长度/容量字段。 | verified |
| `0x10047B7D` | 142 | `sub_10047B7D` | 极简错误抛出：把对外状态字 `+0x14` 依次试 `0x65`/`0x3C`，写 `[+0x24]` 与一串 `+0x100..+0x108` 的 HRESULT 常量后虚调槽 `+4`。 | verified |
| `0x10047C0B` | 763 | `sub_10047C0B` | **逐字节流式解析一条 0x54 字节的错误记录**。核心循环：每次取 `[ebx+4]`（剩余字节）减 1，取 `[edi]` 里一个字节，剩余为 0 时调 `[ebx+0Ch]`（重填回调）并 `test al,al`，失败跳 `0x10047EFF` 返回 0（即"取字节"内联展开 11 次）。读出的字段写进 `+0x0C0`/`+0x18`/`+0x1C`/`+0x20`，随后把 `+0x178`+4 字节写进 `[esi]+0x18` 的 16 字节槽，状态字 `0x63`；再按 `[0x190]+0x51` 是否置位补一条 `0x39`，校验 `+0x18/+0x1C/+0x20` 全 `>0` 否则写 `0x1F`；`len*3 == 剩余` 校验失败写 `0x9`；最后按 `+0x20`（计数）分配 `count*0x54` 大块（`[esi+4]` 是分配器虚表，槽 0 = alloc），逐条填 4 个字节（其中一字节拆高/低 nibble 存两个字段），状态字 `0x64`，循环 `+0x54` 步进。 | verified |
| `0x10047F06` | 690 | `sub_10047F06` | `0x10047C0B` 的变长版本：状态字族换成 `0x3D/0x66/0x67/0x68/0x5`，字段换成 `+0x168..+0x174`（4 个 dword 连续）与 `+0x120`/`+0x124`，同样有"取字节失败即返回 0"的展开模式。尾部返回 `mov al,1`。 | verified |
| `0x100481B8` | 572 | `sub_100481B8` | 解析另一类错误/通知块。状态字族 `0x56/0x57/0x58/0x59/0x73/0x4C`，用到虚槽 `+4`/`+0x0C`/`+0x10` 三层，字段 `+0x100..+0x107`（8 字节串）+ `+0x1C`。`+0x10` 槽是"取下一段"回调，模式与上两条同构。 | verified |
| `0x100483F4` | 378 | `sub_100483F4` | `0x100481B8` 的短兄弟（虚槽同 `+4`/`+0x0C`/`+0x10`）。状态字 `0x4B/0x4D`。被 `0x100491E7` 装到 `[+0x190]+0x48`。 | verified |
| `0x1004856E` | 343 | `sub_1004856E` | 状态字 `0x4E/0x1A/0x1B`，虚槽 `+4`/`+0x0C`。被 `0x10048E63` 在 `[+0x178]==0xC8` 附近调用。 | verified |
| `0x100486C5` | 660 | `sub_100486C5` | 状态字 `0x4F/0x1C/0x1D`，虚槽 `+4`/`+0x0C`，调 `sub_10056FD3`（字符串辅助）。`0x10048E63` 在 `[+0x178]==0xC4` 时调它。 | verified |
| `0x10048959` | 553 | `sub_10048959` | 状态字 `0x50/0x1E/0x5C`，调 `sub_10056FB7`。`0x10048E63` 在 `[+0x178]==0xDB` 时调它。字段 `+0x68`。 | verified |
| `0x10048B82` | 215 | `sub_10048B82` | 状态字 `0x9/0x51`，虚槽 `+4`/`+0x0C`。`0x10048E63` 在 `[+0x178]==0xDD` 时调它。 | verified |
| `0x10048C59` | 156 | `sub_10048C59` | 状态字 `0x5A`，虚槽 `+4`/`+0x0C`/`+0x10`，字段 `+0x178`/`+0x1C`。被 `0x100491E7` 同时装到 `[+0x190]+0x0C` 与 `+0x10..+0x4C` 全部槽位（**默认填充项**）。 | verified |
| `0x10048CF5` | 215 | `sub_10048CF5` | 状态字 `0x70`，虚槽 `+4`/`+0x0C`，5 次读 `[+0x190]+0x58`。是被调用**最频繁**的一个（`0x10048E63`/`0x10049050`/`0x100490CE` 三处）。返回 `al` 表示成功与否。 | verified |
| `0x10048DCC` | 151 | `sub_10048DCC` | 状态字 `0x34`，虚槽只有 `+0x0C`。`0x10048E63` 在 `[+0x190]+0x50 == 0` 时走它（另一支走 `0x10048CF5`）。 | verified |
| `0x10048E63` | 493 | `sub_10048E63` | **整批的中枢：D3DX 错误状态机总派发**。`arg_0` = 对象。主循环从 `loc_10048E6F` 开始：`[+0x178]` 为 0 时先按 `[[+0x190]+0x50]` 选 `0x10048DCC`/`0x10048CF5` 拉一条记录（失败返回 0）；然后对 `[+0x178]` 做 **`0xC5`..`0xFE` 的巨型 switch**：`0xC5..0xC8`→`0x1004856E`；`0xC4`→`0x100486C5`；`0xC9`/`0xCA`/`0xC2`/`0xC1`→`0x10047C0B`（带不同 `arg`）；`0xDB`→`0x10048959`；`0xDA`→`0x10047F06`；`0xDD`→`0x10048B82`；`0xDC`→`0x10048C59`；`0xFE`→`[[+0x190]+0x0C]()`；**`0xD0..0xD7` 区间走 `call dword ptr [ecx+eax*4-370h]`（即 `[+0x190]` 表内 `index*4 - 0x370` 的通用槽）**；其余落默认分支写状态 `0x43`。 | verified |
| `0x10049050` | 126 | `sub_10049050` | 状态字 `0x61`，调 `sub_10048CF5` 后按 `[+0x54]` 与虚槽 `+0x14` 走一支。 | verified |
| `0x100490CE` | 239 | `sub_100490CE` | 状态字 `0x60/0x75`，调 `sub_10048CF5`，按 `+0x178`/`+0x18`/`+0x1C` 分支。 | verified |
| `0x100491BD` | 42 | `sub_100491BD` | **状态清零**：`[+0xC4]`/`[+0x7C]`/`[+0x178]` 置 0，再经 `[+0x190]` 把 `+0x50`/`+0x51`（两字节 flag）与 `+0x58` 清零。 | verified |
| `0x100491E7` | 125 | `sub_100491E7` | **★★ 本批最重要：D3DX 错误对象的虚表安装器**。`alloc(0x5C, 0)` 建对象存 `[+0x190]`，然后逐槽写函数指针： | verified |
| `0x10049264` | 26 | `sub_10049264` | 调 `sub_10056F9C` 后 `_exit`。**这是 CRT 退出路径，不是业务**。 | verified |
| `0x100492B0` | 151 | `sub_100492B0` | **★★ libjpeg 6b 的 `format_message`**。① `msg_code = [[arg_0]]->[+0x14]`；② 若 `0 < code <= [+0x74]`（=0x77）→ `msgtext = [+0x70][code]`（`off_1006A320` 的 `jpeg_std_message_table`）；③ 否则走 `[+0x78]`/`[+0x7C]`/`[+0x80]` 的**"最后一条消息"缓存**（`msg_code` 落在 `[last_code_lo, last_code_hi]` 区间就复用 `[+0x78][code-last_lo]`）；④ 都没有则回退 `[+0x70][0]` 并写 `[+0x18] = msg_code`；⑤ **扫描格式串找 `%s`**：循环 `dl=[esi]`、遇 `'%'` 看下一字节是否为 `'s'`；⑥ 若是 `%s` → `sprintf(buf, fmt, &eax+0x18)`（即把参数数组指针传进去，`+0x18..+0x34` 共 7 个 dword 实参）；否则 `sprintf(buf, fmt, [+0x1C..+0x34] 七个数)`。 | verified |
| `0x10049347` | 17 | `sub_10049347` | `num_warnings=0`（`[+0x6C]=0`）+ `msg_code=0`（`[+0x14]=0`）。**IJG `reset_error_mgr` 的原样实现**。 | verified |
| `0x10049358` | 76 | `sub_10049358` | **★★ libjpeg 6b 的 `jpeg_std_error(struct jpeg_error_mgr *err)`**。逐字段写： | verified |
| `0x100493A4` | 135 | `sub_100493A4` | 构造 `"[XX XX XX XX]: <msg>"` 形式串。循环 4 次（`esi<4`），每次取 `[[arg_0]+0x10C+esi]` 一字节：若在 `'a'..'z'` 或 `'Z'` 段内直接原样写，否则写 `'['` + `byte_1006B698[hi_nibble]` + `byte_1006B698[lo_nibble]` + `']'`（**十六进制转义**，表 `byte_1006B698` 即 `"0123456789ABCDEF"`）；随后若 `arg_4 != 0` 追加 `": "` 再 `rep movsd`（`ecx=0x10` → 64 B），否则直接 `'\0'` 收尾。 | verified |
| `0x1004942B` | 26 | `sub_1004942B` | 4 个 dword 存进 `+0x48`/`+0x40`/`+0x44`。`+0x40` 就是 `output_message` 回调指针（见 `0x10049445`）。 | verified |
| `0x10049445` | 29 | `sub_10049445` | **IJG `error_exit`**：若 `[+0x40]`（`output_message` 回调）非空则 `call eax`，然后 `longjmp(buf, 1)`。 | verified |
| `0x10049463` | 21 | `sub_10049463` | 若 `[+0x44]`（`emit_message` 回调）非空则 `call eax`，**不** `longjmp`。是 `0x10049445` 的"软"版本。 | verified |
| `0x10049478` | 32 | `sub_10049478` | 栈开 0x50，先 `sub_100493A4`（构造 `"[...]"` 串），再 `sub_10049445`（`error_exit`）。 | verified |
| `0x1004949D` | 37 | `sub_1004949D` | 同 `0x10049478` 但尾部调 `sub_10049463`（软回调，不 longjmp）。 | verified |
| `0x100494C2` | 259 | `sub_100494C2` | [库] CRT/STL 运行库代码（259B） | library |
| `0x100495C5` | 371 | `sub_100495C5` | [库] CRT/STL 运行库代码（371B） | library |
| `0x10049738` | 32 | `sub_10049738` | [库] CRT/STL 运行库代码（32B） | library |
| `0x10049758` | 935 | `sub_10049758` | [库] CRT/STL 运行库代码（935B） | library |
| `0x10049AFF` | 77 | `sub_10049AFF` | [库] CRT/STL 运行库代码（77B） | library |
| `0x10049B4C` | 291 | `sub_10049B4C` | [库] CRT/STL 运行库代码（291B） | library |
| `0x10049C6F` | 129 | `sub_10049C6F` | [库] CRT/STL 运行库代码（129B） | library |
| `0x10049CF0` | 26 | `sub_10049CF0` | [库] CRT/STL 运行库代码（26B） | library |
| `0x10049D0A` | 22 | `sub_10049D0A` | [库] CRT/STL 运行库代码（22B） | library |
| `0x10049D20` | 22 | `sub_10049D20` | [库] CRT/STL 运行库代码（22B） | library |
| `0x10049D36` | 41 | `sub_10049D36` | [库] CRT/STL 运行库代码（41B） | library |
| `0x10049D5F` | 43 | `sub_10049D5F` | [库] CRT/STL 运行库代码（43B） | library |
| `0x10049D8A` | 209 | `sub_10049D8A` | [库] CRT/STL 运行库代码（209B） | library |
| `0x10049E5B` | 51 | `sub_10049E5B` | [库] CRT/STL 运行库代码（51B） | library |
| `0x10049E8E` | 103 | `sub_10049E8E` | [库] CRT/STL 运行库代码（103B） | library |
| `0x10049EF5` | 9 | `sub_10049EF5` | [库] CRT/STL 运行库代码（9B） | library |
| `0x10049EFE` | 18 | `sub_10049EFE` | [库] CRT/STL 运行库代码（18B） | library |
| `0x10049F10` | 25 | `sub_10049F10` | [库] CRT/STL 运行库代码（25B） | library |
| `0x10049F29` | 25 | `sub_10049F29` | [库] CRT/STL 运行库代码（25B） | library |
| `0x10049F42` | 77 | `sub_10049F42` | [库] CRT/STL 运行库代码（77B） | library |
| `0x10049F8F` | 45 | `sub_10049F8F` | [库] CRT/STL 运行库代码（45B） | library |
| `0x10049FBC` | 191 | `sub_10049FBC` | [库] CRT/STL 运行库代码（191B） | library |
| `0x1004A07B` | 54 | `sub_1004A07B` | [库] CRT/STL 运行库代码（54B） | library |
| `0x1004A0B1` | 9 | `sub_1004A0B1` | [库] CRT/STL 运行库代码（9B） | library |
| `0x1004A0BA` | 235 | `sub_1004A0BA` | [库] CRT/STL 运行库代码（235B） | library |
| `0x1004A1A5` | 272 | `sub_1004A1A5` | [库] CRT/STL 运行库代码（272B） | library |
| `0x1004A2B5` | 375 | `sub_1004A2B5` | [库] CRT/STL 运行库代码（375B） | library |
| `0x1004A42C` | 68 | `sub_1004A42C` | [库] CRT/STL 运行库代码（68B） | library |
| `0x1004A470` | 568 | `sub_1004A470` | [库] CRT/STL 运行库代码（568B） | library |
| `0x1004A6A8` | 846 | `sub_1004A6A8` | [库] CRT/STL 运行库代码（846B） | library |
| `0x1004A9F6` | 520 | `sub_1004A9F6` | [库] CRT/STL 运行库代码（520B） | library |
| `0x1004ABFE` | 850 | `sub_1004ABFE` | [库] CRT/STL 运行库代码（850B） | library |
| `0x1004AF50` | 270 | `sub_1004AF50` | [库] CRT/STL 运行库代码（270B） | library |
| `0x1004B05E` | 777 | `sub_1004B05E` | [库] CRT/STL 运行库代码（777B） | library |
| `0x1004B367` | 275 | `sub_1004B367` | [库] CRT/STL 运行库代码（275B） | library |
| `0x1004B47A` | 440 | `sub_1004B47A` | [库] CRT/STL 运行库代码（440B） | library |
| `0x1004B632` | 27 | `sub_1004B632` | [库] CRT/STL 运行库代码（27B） | library |
| `0x1004B64D` | 161 | `sub_1004B64D` | [库] CRT/STL 运行库代码（161B） | library |
| `0x1004B6EE` | 36 | `sub_1004B6EE` | [库] CRT/STL 运行库代码（36B） | library |
| `0x1004B712` | 27 | `sub_1004B712` | [库] CRT/STL 运行库代码（27B） | library |
| `0x1004B72D` | 57 | `sub_1004B72D` | [库] CRT/STL 运行库代码（57B） | library |
| `0x1004B766` | 71 | `sub_1004B766` | [库] CRT/STL 运行库代码（71B） | library |
| `0x1004B7AD` | 37 | `sub_1004B7AD` | [库] CRT/STL 运行库代码（37B） | library |
| `0x1004B7D5` | 63 | `sub_1004B7D5` | [库] CRT/STL 运行库代码（63B） | library |
| `0x1004B814` | 72 | `sub_1004B814` | [库] CRT/STL 运行库代码（72B） | library |
| `0x1004B85C` | 83 | `sub_1004B85C` | [库] CRT/STL 运行库代码（83B） | library |
| `0x1004B8AF` | 5 | `sub_1004B8AF` | [跳板] 转发到目标函数（5B） | thunk |
| `0x1004B8B4` | 24 | `sub_1004B8B4` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1004B90B` | 14 | `sub_1004B90B` | [库] CRT/STL 运行库代码（14B） | library |
| `0x1004B919` | 38 | `sub_1004B919` | [库] CRT/STL 运行库代码（38B） | library |
| `0x1004B93F` | 76 | `sub_1004B93F` | [库] CRT/STL 运行库代码（76B） | library |
| `0x1004B98B` | 126 | `sub_1004B98B` | [库] CRT/STL 运行库代码（126B） | library |
| `0x1004BA09` | 48 | `sub_1004BA09` | [库] CRT/STL 运行库代码（48B） | library |
| `0x1004BA39` | 35 | `sub_1004BA39` | [库] CRT/STL 运行库代码（35B） | library |
| `0x1004BA5C` | 250 | `sub_1004BA5C` | [库] CRT/STL 运行库代码（250B） | library |
| `0x1004BB56` | 773 | `sub_1004BB56` | [库] CRT/STL 运行库代码（773B） | library |
| `0x1004BE5B` | 1387 | `sub_1004BE5B` | [库] CRT/STL 运行库代码（1387B） | library |
| `0x1004C3C6` | 2052 | `sub_1004C3C6` | [库] CRT/STL 运行库代码（2052B） | library |
| `0x1004CBCA` | 318 | `sub_1004CBCA` | [库] CRT/STL 运行库代码（318B） | library |
| `0x1004CD08` | 131 | `sub_1004CD08` | [库] CRT/STL 运行库代码（131B） | library |
| `0x1004CD8B` | 316 | `sub_1004CD8B` | [库] CRT/STL 运行库代码（316B） | library |
| `0x1004CEC7` | 24 | `sub_1004CEC7` | [库] CRT/STL 运行库代码（24B） | library |
| `0x1004CEDF` | 276 | `sub_1004CEDF` | [库] CRT/STL 运行库代码（276B） | library |
| `0x1004CFF3` | 1106 | `sub_1004CFF3` | [库] CRT/STL 运行库代码（1106B） | library |
| `0x1004D445` | 35 | `sub_1004D445` | [库] CRT/STL 运行库代码（35B） | library |
| `0x1004D48B` | 52 | `sub_1004D48B` | [库] CRT/STL 运行库代码（52B） | library |
| `0x1004D4BF` | 52 | `sub_1004D4BF` | [库] CRT/STL 运行库代码（52B） | library |
| `0x1004D500` | 64 | `sub_1004D500` | [库] CRT/STL 运行库代码（64B） | library |
| `0x1004D540` | 89 | `sub_1004D540` | [库] CRT/STL 运行库代码（89B） | library |
| `0x1004D5A0` | 57 | `sub_1004D5A0` | [库] CRT/STL 运行库代码（57B） | library |
| `0x1004D5EE` | 164 | `sub_1004D5EE` | [库] CRT/STL 运行库代码（164B） | library |
| `0x1004D6AE` | 163 | `sub_1004D6AE` | [库] CRT/STL 运行库代码（163B） | library |
| `0x1004D76E` | 229 | `sub_1004D76E` | [库] CRT/STL 运行库代码（229B） | library |
| `0x1004D86E` | 312 | `sub_1004D86E` | [库] CRT/STL 运行库代码（312B） | library |
| `0x1004D9BE` | 184 | `sub_1004D9BE` | [库] CRT/STL 运行库代码（184B） | library |
| `0x1004DA8E` | 202 | `sub_1004DA8E` | [库] CRT/STL 运行库代码（202B） | library |
| `0x1004DB6E` | 683 | `sub_1004DB6E` | [库] CRT/STL 运行库代码（683B） | library |
| `0x1004DE2E` | 330 | `sub_1004DE2E` | [库] CRT/STL 运行库代码（330B） | library |
| `0x1004DF8E` | 152 | `sub_1004DF8E` | [库] CRT/STL 运行库代码（152B） | library |
| `0x1004E030` | 156 | `sub_1004E030` | [库] CRT/STL 运行库代码（156B） | library |
| `0x1004E0D0` | 180 | `sub_1004E0D0` | [库] CRT/STL 运行库代码（180B） | library |
| `0x1004E190` | 135 | `sub_1004E190` | [库] CRT/STL 运行库代码（135B） | library |
| `0x1004E220` | 167 | `sub_1004E220` | [库] CRT/STL 运行库代码（167B） | library |
| `0x1004E2D0` | 181 | `sub_1004E2D0` | [库] CRT/STL 运行库代码（181B） | library |
| `0x1004E390` | 156 | `sub_1004E390` | [库] CRT/STL 运行库代码（156B） | library |
| `0x1004E430` | 136 | `sub_1004E430` | [库] CRT/STL 运行库代码（136B） | library |
| `0x1004E4C0` | 92 | `sub_1004E4C0` | [库] CRT/STL 运行库代码（92B） | library |
| `0x1004E520` | 72 | `sub_1004E520` | [库] CRT/STL 运行库代码（72B） | library |
| `0x1004E570` | 81 | `sub_1004E570` | [库] CRT/STL 运行库代码（81B） | library |
| `0x1004E5D0` | 190 | `sub_1004E5D0` | [库] CRT/STL 运行库代码（190B） | library |
| `0x1004E69E` | 189 | `sub_1004E69E` | [库] CRT/STL 运行库代码（189B） | library |
| `0x1004E76E` | 214 | `sub_1004E76E` | [库] CRT/STL 运行库代码（214B） | library |
| `0x1004E85E` | 380 | `sub_1004E85E` | [库] CRT/STL 运行库代码（380B） | library |
| `0x1004E9EE` | 198 | `sub_1004E9EE` | [库] CRT/STL 运行库代码（198B） | library |
| `0x1004EAC0` | 130 | `sub_1004EAC0` | [库] CRT/STL 运行库代码（130B） | library |
| `0x1004EB50` | 156 | `sub_1004EB50` | [库] CRT/STL 运行库代码（156B） | library |
| `0x1004EBFE` | 97 | `sub_1004EBFE` | [库] CRT/STL 运行库代码（97B） | library |
| `0x1004EC60` | 276 | `sub_1004EC60` | [库] CRT/STL 运行库代码（276B） | library |
| `0x1004ED8E` | 179 | `sub_1004ED8E` | [库] CRT/STL 运行库代码（179B） | library |
| `0x1004EE5E` | 173 | `sub_1004EE5E` | [库] CRT/STL 运行库代码（173B） | library |
| `0x1004EF1E` | 184 | `sub_1004EF1E` | [库] CRT/STL 运行库代码（184B） | library |
| `0x1004EFEE` | 202 | `sub_1004EFEE` | [库] CRT/STL 运行库代码（202B） | library |
| `0x1004F0CE` | 152 | `sub_1004F0CE` | [库] CRT/STL 运行库代码（152B） | library |
| `0x1004F17E` | 109 | `sub_1004F17E` | [库] CRT/STL 运行库代码（109B） | library |
| `0x1004F1FE` | 116 | `sub_1004F1FE` | [库] CRT/STL 运行库代码（116B） | library |
| `0x1004F28E` | 214 | `sub_1004F28E` | [库] CRT/STL 运行库代码（214B） | library |
| `0x1004F37E` | 380 | `sub_1004F37E` | [库] CRT/STL 运行库代码（380B） | library |
| `0x1004F50E` | 198 | `sub_1004F50E` | [库] CRT/STL 运行库代码（198B） | library |
| `0x1004F5E0` | 276 | `sub_1004F5E0` | [库] CRT/STL 运行库代码（276B） | library |
| `0x1004F70E` | 179 | `sub_1004F70E` | [库] CRT/STL 运行库代码（179B） | library |
| `0x1004F8C6` | 179 | `sub_1004F8C6` | [库] CRT/STL 运行库代码（179B） | library |
| `0x1004F979` | 540 | `sub_1004F979` | [库] CRT/STL 运行库代码（540B） | library |
| `0x1004FB95` | 533 | `sub_1004FB95` | [库] CRT/STL 运行库代码（533B） | library |
| `0x1004FDAA` | 197 | `sub_1004FDAA` | [库] CRT/STL 运行库代码（197B） | library |
| `0x1004FE6F` | 108 | `sub_1004FE6F` | [库] CRT/STL 运行库代码（108B） | library |
| `0x1004FEDB` | 311 | `sub_1004FEDB` | [库] CRT/STL 运行库代码（311B） | library |
| `0x10050012` | 141 | `sub_10050012` | [库] CRT/STL 运行库代码（141B） | library |
| `0x1005009F` | 146 | `sub_1005009F` | [库] CRT/STL 运行库代码（146B） | library |
| `0x10050131` | 100 | `sub_10050131` | [库] CRT/STL 运行库代码（100B） | library |
| `0x10050195` | 167 | `sub_10050195` | [库] CRT/STL 运行库代码（167B） | library |
| `0x1005023C` | 165 | `sub_1005023C` | [库] CRT/STL 运行库代码（165B） | library |
| `0x100502E1` | 2649 | `sub_100502E1` | [库] CRT/STL 运行库代码（2649B） | library |
| `0x10050D3A` | 562 | `sub_10050D3A` | [库] CRT/STL 运行库代码（562B） | library |
| `0x10050F6C` | 207 | `sub_10050F6C` | [库] CRT/STL 运行库代码（207B） | library |
| `0x1005103B` | 80 | `sub_1005103B` | [库] CRT/STL 运行库代码（80B） | library |
| `0x1005108B` | 235 | `sub_1005108B` | [库] CRT/STL 运行库代码（235B） | library |
| `0x10051176` | 220 | `sub_10051176` | [库] CRT/STL 运行库代码（220B） | library |
| `0x10051252` | 99 | `sub_10051252` | [库] CRT/STL 运行库代码（99B） | library |
| `0x100512B5` | 94 | `sub_100512B5` | [库] CRT/STL 运行库代码（94B） | library |
| `0x10051313` | 89 | `sub_10051313` | [库] CRT/STL 运行库代码（89B） | library |
| `0x1005136C` | 71 | `sub_1005136C` | [库] CRT/STL 运行库代码（71B） | library |
| `0x100513B3` | 111 | `sub_100513B3` | [库] CRT/STL 运行库代码（111B） | library |
| `0x10051422` | 57 | `sub_10051422` | [库] CRT/STL 运行库代码（57B） | library |
| `0x1005145B` | 210 | `sub_1005145B` | [库] CRT/STL 运行库代码（210B） | library |
| `0x1005152D` | 181 | `sub_1005152D` | [库] CRT/STL 运行库代码（181B） | library |
| `0x100515E2` | 4504 | `sub_100515E2` | [库] CRT/STL 运行库代码（4504B） | library |
| `0x1005277A` | 421 | `sub_1005277A` | [库] CRT/STL 运行库代码（421B） | library |
| `0x1005291F` | 1332 | `sub_1005291F` | [库] CRT/STL 运行库代码（1332B） | library |
| `0x10052E53` | 281 | `sub_10052E53` | [库] CRT/STL 运行库代码（281B） | library |
| `0x10052F6C` | 4436 | `sub_10052F6C` | [库] CRT/STL 运行库代码（4436B） | library |
| `0x100540C0` | 738 | `sub_100540C0` | [库] CRT/STL 运行库代码（738B） | library |
| `0x100543A2` | 1016 | `sub_100543A2` | [库] CRT/STL 运行库代码（1016B） | library |
| `0x1005479A` | 820 | `sub_1005479A` | [库] CRT/STL 运行库代码（820B） | library |
| `0x10054ACE` | 28 | `sub_10054ACE` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10054BC2` | 95 | `sub_10054BC2` | [库] CRT/STL 运行库代码（95B） | library |
| `0x10054C21` | 113 | `sub_10054C21` | [库] CRT/STL 运行库代码（113B） | library |
| `0x10054C92` | 212 | `sub_10054C92` | [库] CRT/STL 运行库代码（212B） | library |
| `0x10054D66` | 234 | `sub_10054D66` | [库] CRT/STL 运行库代码（234B） | library |
| `0x10054E50` | 139 | `sub_10054E50` | [库] CRT/STL 运行库代码（139B） | library |
| `0x10054EDB` | 455 | `sub_10054EDB` | [库] CRT/STL 运行库代码（455B） | library |
| `0x100550A2` | 5 | `sub_100550A2` | [库] CRT/STL 运行库代码（5B） | library |
| `0x100550A7` | 360 | `sub_100550A7` | [库] CRT/STL 运行库代码（360B） | library |
| `0x1005522F` | 518 | `sub_1005522F` | [库] CRT/STL 运行库代码（518B） | library |
| `0x10055455` | 307 | `sub_10055455` | [库] CRT/STL 运行库代码（307B） | library |
| `0x1005594A` | 306 | `sub_1005594A` | [库] CRT/STL 运行库代码（306B） | library |
| `0x10055A7C` | 113 | `sub_10055A7C` | [库] CRT/STL 运行库代码（113B） | library |
| `0x10055AED` | 200 | `sub_10055AED` | [库] CRT/STL 运行库代码（200B） | library |
| `0x10055BB5` | 222 | `sub_10055BB5` | [库] CRT/STL 运行库代码（222B） | library |
| `0x10055E78` | 100 | `sub_10055E78` | [库] CRT/STL 运行库代码（100B） | library |
| `0x10055EDC` | 126 | `sub_10055EDC` | [库] CRT/STL 运行库代码（126B） | library |
| `0x10055F5A` | 16 | `sub_10055F5A` | [库] CRT/STL 运行库代码（16B） | library |
| `0x10055F6A` | 24 | `sub_10055F6A` | [库] CRT/STL 运行库代码（24B） | library |
| `0x10055F82` | 71 | `sub_10055F82` | [库] CRT/STL 运行库代码（71B） | library |
| `0x10055FC9` | 34 | `sub_10055FC9` | [库] CRT/STL 运行库代码（34B） | library |
| `0x10055FEB` | 27 | `sub_10055FEB` | [库] CRT/STL 运行库代码（27B） | library |
| `0x10056006` | 50 | `sub_10056006` | [库] CRT/STL 运行库代码（50B） | library |
| `0x10056038` | 443 | `sub_10056038` | [库] CRT/STL 运行库代码（443B） | library |
| `0x100561F3` | 374 | `sub_100561F3` | [库] CRT/STL 运行库代码（374B） | library |
| `0x10056369` | 146 | `sub_10056369` | [库] CRT/STL 运行库代码（146B） | library |
| `0x100563FB` | 58 | `sub_100563FB` | [库] CRT/STL 运行库代码（58B） | library |
| `0x10056435` | 147 | `sub_10056435` | [库] CRT/STL 运行库代码（147B） | library |
| `0x100564C8` | 55 | `sub_100564C8` | [库] CRT/STL 运行库代码（55B） | library |
| `0x100564FF` | 17 | `sub_100564FF` | [库] CRT/STL 运行库代码（17B） | library |
| `0x10056510` | 65 | `sub_10056510` | [库] CRT/STL 运行库代码（65B） | library |
| `0x10056551` | 21 | `sub_10056551` | [库] CRT/STL 运行库代码（21B） | library |
| `0x10056566` | 252 | `sub_10056566` | [库] CRT/STL 运行库代码（252B） | library |
| `0x10056662` | 142 | `sub_10056662` | [库] CRT/STL 运行库代码（142B） | library |
| `0x100566F0` | 146 | `sub_100566F0` | [库] CRT/STL 运行库代码（146B） | library |
| `0x10056782` | 158 | `sub_10056782` | [库] CRT/STL 运行库代码（158B） | library |
| `0x10056820` | 97 | `sub_10056820` | [库] CRT/STL 运行库代码（97B） | library |
| `0x10056881` | 97 | `sub_10056881` | [库] CRT/STL 运行库代码（97B） | library |
| `0x100568E2` | 383 | `sub_100568E2` | [库] CRT/STL 运行库代码（383B） | library |
| `0x10056A61` | 136 | `sub_10056A61` | [库] CRT/STL 运行库代码（136B） | library |
| `0x10056AE9` | 139 | `sub_10056AE9` | [库] CRT/STL 运行库代码（139B） | library |
| `0x10056B74` | 286 | `sub_10056B74` | [库] CRT/STL 运行库代码（286B） | library |
| `0x10056C92` | 291 | `sub_10056C92` | [库] CRT/STL 运行库代码（291B） | library |
| `0x10056DB5` | 225 | `sub_10056DB5` | [库] CRT/STL 运行库代码（225B） | library |
| `0x10056E96` | 48 | `sub_10056E96` | [库] CRT/STL 运行库代码（48B） | library |
| `0x10056EC6` | 180 | `sub_10056EC6` | [库] CRT/STL 运行库代码（180B） | library |
| `0x10056F7A` | 34 | `sub_10056F7A` | [库] CRT/STL 运行库代码（34B） | library |
| `0x10056F9C` | 27 | `sub_10056F9C` | [库] CRT/STL 运行库代码（27B） | library |
| `0x10056FB7` | 28 | `sub_10056FB7` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10056FD3` | 28 | `sub_10056FD3` | [库] CRT/STL 运行库代码（28B） | library |
| `0x10056FEF` | 113 | `sub_10056FEF` | [库] CRT/STL 运行库代码（113B） | library |
| `0x10057060` | 495 | `sub_10057060` | [库] CRT/STL 运行库代码（495B） | library |
| `0x1005724F` | 111 | `sub_1005724F` | [库] CRT/STL 运行库代码（111B） | library |
| `0x100572BE` | 429 | `sub_100572BE` | [库] CRT/STL 运行库代码（429B） | library |
| `0x1005746B` | 301 | `sub_1005746B` | [库] CRT/STL 运行库代码（301B） | library |
| `0x10057598` | 33 | `sub_10057598` | [库] CRT/STL 运行库代码（33B） | library |
| `0x100575B9` | 48 | `sub_100575B9` | [库] CRT/STL 运行库代码（48B） | library |
| `0x100575E9` | 63 | `sub_100575E9` | [库] CRT/STL 运行库代码（63B） | library |
| `0x10057628` | 62 | `sub_10057628` | [库] CRT/STL 运行库代码（62B） | library |
| `0x10057666` | 229 | `sub_10057666` | [库] CRT/STL 运行库代码（229B） | library |
| `0x1005774B` | 23 | `sub_1005774B` | [库] CRT/STL 运行库代码（23B） | library |
| `0x10057762` | 815 | `sub_10057762` | [库] CRT/STL 运行库代码（815B） | library |
| `0x10057AC9` | 66 | `sub_10057AC9` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10057B0B` | 13 | `sub_10057B0B` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10057B18` | 54 | `sub_10057B18` | [库] CRT/STL 运行库代码（54B） | library |
| `0x10057B4E` | 25 | `sub_10057B4E` | [库] CRT/STL 运行库代码（25B） | library |
| `0x10057B67` | 35 | `sub_10057B67` | [库] CRT/STL 运行库代码（35B） | library |
| `0x10057B8A` | 49 | `sub_10057B8A` | [库] CRT/STL 运行库代码（49B） | library |
| `0x10057BBB` | 35 | `sub_10057BBB` | [库] CRT/STL 运行库代码（35B） | library |
| `0x10057BDE` | 26 | `sub_10057BDE` | [库] CRT/STL 运行库代码（26B） | library |
| `0x10057BF8` | 94 | `sub_10057BF8` | [库] CRT/STL 运行库代码（94B） | library |
| `0x10057C56` | 98 | `sub_10057C56` | [库] CRT/STL 运行库代码（98B） | library |
| `0x10057CB8` | 534 | `sub_10057CB8` | [库] CRT/STL 运行库代码（534B） | library |
| `0x10057ECE` | 713 | `sub_10057ECE` | [库] CRT/STL 运行库代码（713B） | library |
| `0x10058197` | 379 | `sub_10058197` | [库] CRT/STL 运行库代码（379B） | library |
| `0x10058312` | 412 | `sub_10058312` | [库] CRT/STL 运行库代码（412B） | library |
| `0x100584AE` | 140 | `sub_100584AE` | [库] CRT/STL 运行库代码（140B） | library |
| `0x1005853A` | 502 | `sub_1005853A` | [库] CRT/STL 运行库代码（502B） | library |
| `0x10058730` | 298 | `sub_10058730` | [库] CRT/STL 运行库代码（298B） | library |
| `0x1005885A` | 74 | `sub_1005885A` | [库] CRT/STL 运行库代码（74B） | library |
| `0x100588A4` | 267 | `sub_100588A4` | [库] CRT/STL 运行库代码（267B） | library |
| `0x100589AF` | 239 | `sub_100589AF` | [库] CRT/STL 运行库代码（239B） | library |
| `0x10058A9E` | 439 | `sub_10058A9E` | [库] CRT/STL 运行库代码（439B） | library |
| `0x10058C55` | 74 | `sub_10058C55` | [库] CRT/STL 运行库代码（74B） | library |
| `0x10058C9F` | 548 | `sub_10058C9F` | [库] CRT/STL 运行库代码（548B） | library |
| `0x10058EC3` | 265 | `sub_10058EC3` | **★★ zlib `crc32()` 的标准 8 路展开实现，铁证**。① `arg_4 == 0`（长度 0）→ 返回 0；② `crc = ~arg_0`；③ 主循环 `arg_8 >= 8` 时**一次吃 8 字节**：每字节 `crc = crc_table[(crc ^ b) & 0xFF] ^ (crc >> 8)`，查表 `dword_1006C2F8[ebx*4]`（**即 zlib 的 `crc_table[256]`**）；④ 尾部按 `arg_8` 剩余逐字节同公式；⑤ 返回 `~crc`。 | verified |
| `0x10058FD0` | 492 | `sub_10058FD0` | **D3DX8 的 `sincos` 双输出 SSE 内核**（2 个 float 输入 → 2 个 float 输出）。① 取 `[arg_0]` 的 xmm（4 float）；② 掩码 + 多项式：`andps 0x10077760/0x10077750`（符号/绝对值掩码）→ `mulps 1/(2π)` → `addps 0.5` → `subps 0.5` 取整（`cvttps2dq` 的经典 float 取整序列）；③ 再 `mulps` 一长串系数（`0x10077690/0x10077680/.../0x10077630`）做 **sin/cos 的 Taylor/Cephes 多项式**；④ 通过 `cmpneqps` + `andps`/`andnps`/`orps` 按象限在 sin/cos 两套结果间选；⑤ 用 `shl eax,1Eh` 从浮点指数位提取符号，最后 `xorps xmm0/xmm1` 附加符号；⑥ 结果分别写 `[arg_4]`（cos）与 `[arg_8]`（sin），各一个 xmm。 | verified |
| `0x100591C0` | 232 | `sub_100591C0` | **`atan2f` 的 SSE 多路实现**。`xmm0` 入参，`pand`/`movaps xmm1` 拆符号；`mulps`+`addps`+`subps` 取整；`shufps xmm4,39h` 三次做横向旋转；`andps/psubd/paddd/pand/pslld 1Eh/pxor` 混合指数符号；主体是 `xmm5` 的 **7 次 `mulps`+`addps` 有理多项式**（系数 `0x100777C0/0x100777B0/0x100777A0/0x10077790/0x10077780`）；末尾按 `cmpneqps` 结果 `andps`/`andnps` 选出 atan 的 4 个象限分支，`orps` 合成。 | verified |
| `0x100592B0` | 329 | `sub_100592B0` | `0x100591C0` 的**单输入版本**（`atanf`）：结构完全同构 —— 掩码 `0x10077980/0x10077970`、取整序列（`mulps 0x10077960` + `addps/subps 0x10077910`）、7 次多项式（`0x10077950..0x10077850`）、象限选择。差别只在常量块（**整套偏移 +0x220**）与没有 `unpcklps xmm7,xmm3` 的尾巴。 | verified |
| `0x100594C0` | 245 | `sub_100594C0` | **3DNow! `pfrsqrt`/`pfrcpit1`/`pfrcpit2` 牛顿迭代求平方根（2 路 float）**。`movd mm7/mm6, dword_10077A58`（符号掩码）、`psrld mm7,1` 处理符号；`pfmax`/`pfmin` 取绝对值大者；`pfrcp` 求倒数近似 → `pfrcpit1`/`pfrcpit2` 两次迭代；再 `pfmul` 自乘、`pfadd` 一长串系数（`0x10077A90/0x10077A8C/0x10077A88/0x10077A94/0x10077A98/0x10077A9C`）做 **sqrt 的多项式修正**；`pfsub` 处理负号；末尾 `por` 合符号位。 | verified |
| `0x100595C0` | 247 | `sub_100595C0` | `1/sqrt(x)` 的 3DNow! 实现。核心序列：`pfrsqrt mm7, mm0` → `movq mm1,mm7` → `pfmul mm7,mm7`（x0*x0）→ `pfrsqit1 mm7, mm0`（牛顿第一步）→ `pfrcpit2 mm7, mm1`（第二步）→ `pfmul mm7, mm0`。之后是与 `0x100594C0` 同族的多项式修正与符号处理。 | verified |
| `0x100597C0` | 233 | `sub_100597C0` | **`exp`/`exp2` 的 3DNow! 多项式内核**。用 `dword_10077A60/10077A64/10077A68` 掩码取指数/尾数，`psrld mm4,17h` 拆指数位；`pcmpgtd`/`pcmpeqd` 判边界与 inf/nan；`pi2fd` 把整数指数转 float；`pfrcp`+`pfrcpit1`+`pfrcpit2` 求倒数；主体是 **`mm2` 的完整 Horner 展开**（`0x10077AC8/ACC/AD0/AD4/AD8/ADC/AE0/AE4/AEC` 共 9 个系数），最后 `pfadd mm2, mm7`（指数补偿）+ `pfadd mm2, mm3`（边界补偿）后按 `pandn`/`por` 选 inf/0 分支。 | verified |
| `0x10059BA0` | 281 | `sub_10059BA0` | **3DNow! 版 `sincos`，与 `0x10058FD0`（SSE 版）算法同构。** `movd eax,mm0` → `and ebx,80000000h` 提符号位 → `shr edx,1Fh` → `cmp eax, dword_10077B14` 判 |x| 上界（超界直接返回 `dword_10077A68` 的哨兵）；主体：`pfmul` 乘 `1/(2π)` → `pf2id` 取整 → `pi2fd` 转回 → `pfadd`/`pfsubr` 折回 → `punpckldq` 复制 → **一长串 `pfmul`+`pfadd` 的 sin/cos 多项式**（`qword_10077A20/A28/A38/A40/A48` + `qword_100779D8`）→ `pfrcp`+`pfrcpit1`+`pfrcpit2` 求倒数 → `psrld/pslld 20h/1Fh` 混合符号 → 两个分支（`test ecx,1`）分别做 `punpckldq`/`punpckhdq` 交换 → `pxor` 补符号。 | verified |
| `0x10059CC0` | 283 | `sub_10059CC0` | `0x10059BA0` 的同族放大版（常量块与分支完全相同，多出若干 `punpckldq`/`psrlq` 通道处理与尾部对齐 `align 10h`）。同为 `sincos` 的 2 路/4 路批量变体。 | verified |
| `0x1005A0B8` | 11 | `sub_1005A0B8` | `push [lpMem]; call sub_1001EF9C; pop ecx; retn` —— **纯转发到 `sub_1001EF9C`**，后者是 VC6 的 SEH 保护版 `free()`（`__except_handler3` + `CPPEH_RECORD` 栈帧，本批外在 `.asm` 行 55645 已核）。 | verified |
| `0x1005A0C3` | 11 | `sub_1005A0C3` | `push [Size]; call _malloc; pop ecx; retn` —— **纯转发到 CRT `malloc`**。 | verified |
| `0x1005A0CE` | 5 | `sub_1005A0CE` | [跳板] 转发到目标函数（5B） | thunk |
| `0x1005A0D3` | 20 | `sub_1005A0D3` | `err->msg_code = 0x30`（`[[arg_0]]+0x14`）后 `call [err]()` → `error_exit`。即 libjpeg 的 `ERREXIT(cinfo, 0x30)` 单行展开。 | verified |
| `0x1005A0E7` | 3 | `sub_1005A0E7` | [库] CRT/STL 运行库代码（3B） | library |
| `0x1005A0EA` | 168 | `sub_1005A0EA` | 为主扫行缓冲分配：`alloc_small(cinfo, 1, num_components*8)` → `[ctrl+0x38]`；再令 `[ctrl+0x3C] = 基址 + num_components*4`（**同一块内存劈成两半：前半 4B/分量、后半 4B/分量**，典型 `JSAMPARRAY` + 指针数组结构）；对 `num_components <= 0` 直接跳过。循环里 `[cinfo+0x114]`(=`comp_info` 基址)+4 与 `[cinfo+0xC4]`(=`comp_info` 实现指针)+0x0C 同步步进。 | verified |
| `0x1005A192` | 305 | `sub_1005A192` | `0x1005A0EA` 的续篇：逐分量（步长由 `[cinfo+0x20]` 计数、循环 `_SCALING`）分配行缓冲。 | verified |
| `0x1005A2C3` | 212 | `sub_1005A2C3` | `0x1005A192` 的释放对偶（同一组偏移 `+0x114`/`+0x180`/`+0xC4`/`+0x38`/`+0x3C`）。 | verified |
| `0x1005A397` | 150 | `sub_1005A397` | 复位行缓冲指针（`+0x20`/`+0xC4`/`+0x180`/`+0x114`/`+0x48`/`+0x40`）。 | verified |
| `0x1005A42D` | 104 | `sub_1005A42D` | `msg_code` 无；虚槽 `+4`/`+0x0C`，字段 `+0x30`/`+0x180`/`+0x184`/`+0x188`/`+0x34`/`+0x114`。**被 `0x1005A5C0` 装进槽位**（见下条），是系数控制器的 `start_pass` 一类。 | verified |
| `0x1005A495` | 264 | `sub_1005A495` | **本组中枢之一。** ① `[cinfo+0x180]` 取控制块，若 `[+0x30]==0` 则取 `[+0x40]`（当前 MCU 行号）索引 `[ctrl + 0x38 + i*4]` 调 `[[cinfo+0x194]+0x0C]`；成功后 `[+0x4C]++` 且 `[+0x30]=1`；② 再按 `[+0x44]`（**只允许 0/1/2 三值**）分三路：`0` → 走 `+0x1C` 分支；`1` → 走 `+0x1D` 分支；`2` → 调 `[[cinfo+0x188]+...]`。调 `0x1005A2C3`/`0x1005A397` 做行缓冲维护。 | verified |
| `0x1005A59D` | 35 | `sub_1005A59D` | 纯转派：7 个实参（`arg_0`/`arg_4`/`arg_8`/`arg_C` + 3 个 0）全部压栈后 `call [[cinfo+0x188]+4]`，即 `consume_data` 一类虚函数的外部入口封装。 | verified |
| `0x1005A5C0` | 104 | `sub_1005A5C0` | **系数控制器的方法选择器**：按 `arg_4`（0/1/2）分派，并把 `0x1005A59D`、`0x1005A495`、`0x1005A42D` 三个函数指针写进 `[cinfo+0x180]` 的槽区（`+0x00`/`+0x04`/`+0x08` 附近）。`arg_4` 越界时 `msg_code = 4`。 | verified |
| `0x1005A628` | 211 | `sub_1005A628` | **系数控制器初始化器。** `alloc_small(cinfo, 1, 0x50)` → `[cinfo+0x184]`；`[control]` 槽写 `0x1005A5C0`（选择器）；随后调 `0x1005A0EA` 建行缓冲；`msg_code = 0x2E`；虚槽 `+8`。 | verified |
| `0x1005A6FB` | 63 | `sub_1005A6FB` | **设定 `output_scanline` 与输出缓冲指针**。若 `[cinfo+0x120] > 1`（= `rec_outbuf_height`，见 B032 `0x10048B82` 的 DRI 写 `+0x120`… **注意此处 `+0x120` 在本段被当行数用**）→ `[ctrl+0x1C] = 1`；否则按 `[cinfo+0x118] - 1` 与 `[cinfo+0x80]` 比较，从 `[[cinfo+0x124] + 0x0C]` 或 `[[cinfo+0x124] + 0x48]` 取指针写 `[ctrl+0x1C]`。末尾 `[ctrl+0x14]=0`、`[ctrl+0x18]=0`。 | verified |
| `0x1005A73A` | 16 | `sub_1005A73A` | `[arg_0+0x80] = 0` 后 `jmp 0x1005A6FB` —— 一行复位 + 尾跳。 | verified |
| `0x1005A74A` | 474 | `sub_1005A74A` | **输出行循环主体。** 取 `[cinfo+0x134]-1`、`[cinfo+0x118]-1`、`[cinfo+0x184]` 作边界；主循环 `loc_1005A8D2`：按 `[ebx+0x14]`（=`iMCU_row_num`）与 `esi` 比较决定是否提前退出；核心是 `sub_10055FEB(dst, [ebx+0x20], [cinfo+0x13C] << 7)` —— **按 `width_in_blocks * 128` 字节 memset 清目标块**（`128 = DCTSIZE2 * 2`，即 64 个 `short` 系数）；随后 `call [[cinfo+0x194]+4]` 转派。 | verified |
| `0x1005A924` | 3 | `sub_1005A924` | [跳板] 转发到目标函数（3B） | thunk |
| `0x1005A927` | 415 | `sub_1005A927` | `0x1005A74A` 的同族变体（同一组偏移 `+0x120`/`+0x124`/`+0x134`/`+0x80`/`+0x184`/`+0x194`，虚槽 `+4`/`+0x0C`/`+0x20`）。用于 `buffered_image` 的 dummy pass。 | verified |
| `0x1005AAC6` | 358 | `sub_1005AAC6` | 虚槽 `+0x20`，字段 `+0x88`/`+0x20`/`+0xC`/`+0x118`/`+0x1C`/`+0x24`/`+0x184`/`+0x18C`/`+0xC4`/`+0x30`。输入控制器的 `consume_input` 一类。 | verified |
| `0x1005AC2C` | 227 | `sub_1005AC2C` | 字段 `+0x20`/`+0x70`/`+0x8C`/`+0xC8`/`+0x184`/`+0xC4`，虚槽 `+0x10`/`+0x12`。 | verified |
| `0x1005AD0F` | 1309 | `sub_1005AD0F` | **输入扫描启动。** 大量 `shl 7`/`shl 8`/`imul` 做 MCU 行列几何计算；调 `sub_10055FC9`（**`rep movsd` + `rep movsb` 的 memcpy，长度 `arg_8 << 7`**）；虚槽 `+0x20`；字段 `+0x88`/`+0x20`/`+0xC`/`+0x10`/`+0x14`/`+0x118`/`+0x7C`/`+0x84`/`+0x80`/`+0x24`/`+0x184`/`+0x18C`。**无任何 x87 浮点指令**（实测 `fld/fmul/fadd/fsqrt` 计数全 0）→ 纯整数几何。 | verified |
| `0x1005B22C` | 59 | `sub_1005B22C` | 把 `0x1005AD0F` 与 `0x1005AAC6` 写进输入控制器的槽区，再调 `0x1005AC2C`。 | verified |
| `0x1005B267` | 248 | `sub_1005B267` | **★★★ 主控制器初始化器（本批最关键的结构证据）。** `alloc_small(cinfo, 1, 0x74)` → `[cinfo+0x184]`；然后按顺序写槽： | verified |
| `0x1005B35F` | 426 | `sub_1005B35F` | **分配一整条 MCU 行缓冲。** 若 `[arg_8]` 指向的指针为 0，则 `alloc_large(cinfo, 1, 0x5D4)` 建缓冲并回写（`0x5D4` = 1492 B）；把 `arg_4` 存 `[buf+0xD0]`；栈上开 `0x518` 做临时几何表（`var_118` 起逐字节填）。 | verified |
| `0x1005B509` | 234 | `sub_1005B509` | **★★ 逐扫描几何计算（`per_scan_setup`）。** `msg_code = 0x71`；字段 `+0x1C`/`+0x14`/`+0xC`/`+0x8`/`+0x20`/`+0x18`；虚槽 `+4`/`+0x0C`；**`shl 8` / `shl` 做 `MCUs_per_row`、`MCU_rows_in_scan`、`blocks_in_scan` 三个量**。 | verified |
| `0x1005B5F3` | 234 | `sub_1005B5F3` | `msg_code = 0x72`；调 `0x1005B509` ×2（每次扫描启动调一次 `per_scan_setup` 是标准形态）；虚槽 `+4`；字段 `+0xC`/`+0x18`/`+0x1C`/`+0x14`/`+0xD0`。 | verified |
| `0x1005B6DD` | 94 | `sub_1005B6DD` | 虚槽 `+8`；字段 `+0x14`/`+0x194`/`+0x190`/`+0x58`/`+0x120`/`+0x20`/`+0xFC`/`+0x30`/`+0x18`。 | verified |
| `0x1005B73B` | 973 | `sub_1005B73B` | **★★ 单趟（`decompress_onepass`）MCU 行循环。** 调 `0x1005B6DD`（准备）、`0x1005B509` ×6（几何）、`0x1005B5F3` ×3（启动）；字段 `+0x14`/`+0x30`/`+0x13C`/`+0x18`/`+0x20`/`+0x178`/`+0xFC`/`+0x194`/`+0x140`/`+0x24`。 | verified |
| `0x1005BB08` | 303 | `sub_1005BB08` | **★★★ 顺序 DCT 的 SOS 参数校验 —— 本批最硬的语义铁证。** | verified |
| `0x1005BC37` | 58 | `sub_1005BC37` | **★★★ 系数控制器初始化器。** `alloc_small(cinfo, 1, 0x58)` → `[cinfo+0x194]`；写 `[obj+0x00] = 0x1005BB08`、`[obj+0x04] = 0x1005B73B`；然后 `eax = obj+0x34`，循环 4 次（`ecx=4`）每次清 `[eax]`、`[eax+0x10]`，`eax += 4` —— 即把 `obj+0x34..obj+0x70` 共 16 个 dword 清零。 | verified |
| `0x1005BC71` | 91 | `sub_1005BC71` | 虚槽 `+8`；字段 `+0x14`/`+0x194`/`+0x190`/`+0x58`/`+0x120`/`+0x24`/`+0x20`/`+0xFC`/`+0x34`/`+0x18`。与 `0x1005B6DD` 结构同族。 | verified |
| `0x1005BCCC` | 509 | `sub_1005BCCC` | 多扫描（`buffered_image`）路径之一。调 `0x1005BC71`、`0x1005B509` ×2、`0x1005B5F3`；字段 `+0x14`/`+0x34`/`+0x13C`/`+0x178`/`+0x10`/`+0x20`/`+0xFC`/`+0x194`/`+0x174`/`+0x18`/`+0x140`。 | verified |
| `0x1005BEC9` | 553 | `sub_1005BEC9` | `0x1005BCCC` 的同族（调 `0x1005B509` ×3、`0x1005B5F3`、`0x1005BC71`；字段多 `+0x48`/`+0x168`/`+0x16C`）。 | verified |
| `0x1005C0F2` | 226 | `sub_1005C0F2` | 精简版多扫描分支（调 `0x1005BC71`、`0x1005B509` 各 1 次）。 | verified |
| `0x1005C1D4` | 878 | `sub_1005C1D4` | 多扫描主循环（调 `0x1005BC71`、`0x1005B509` ×5、`0x1005B5F3`；`msg_code = 0x72`；虚槽 `+4`）。 | verified |
| `0x1005C542` | 675 | `sub_1005C542` | **多扫描总派发。** `msg_code` 族 `0x0E`/`0x6F`/`0x31`/`0x31`；**`TABLE INSTALL: 0x1005BCCC / 0x1005BEC9 / 0x1005C0F2 / 0x1005C1D4`** —— 把这 4 个多扫描方法装进一张方法表；调 `0x1005B35F` ×2；字段 `+0x120`×5、`+0x170`×5、`+0x16C`×4、`+0x174`×4、`+0x168`×3。 | verified |
| `0x1005C7E5` | 97 | `sub_1005C7E5` | 多扫描版系数控制器初始化：`alloc_small(cinfo, 1, 0x50)` → `[cinfo+0x19C]`；装 `0x1005C542`；字段 `+0x20`/`+0x194`/`+0x38`/`+0x8C`。 | verified |
| `0x1005C846` | 439 | `sub_1005C846` | **熵解码器的方法表安装点。** `msg_code = 0x2F`（×2）；按 `[cinfo+0xC4]`（`comp_info` 实现指针）逐分量、`+0x198` 子对象、`[edi+0x24]` 分派。**`TABLE INSTALL: sub_10060902 / sub_100608B6 / sub_1006086A / sub_1006035A / sub_1006066F / sub_1006082D`** —— 这 6 个目标全在 `0x10060xxx`（**本批之外**），是霍夫曼/算术解码的 `decode_mcu*` 六件套。 | verified |
| `0x1005C9FD` | 116 | `sub_1005C9FD` | 分配 `0x54 * num_components` 的上采样器记录数组，挂到 `cinfo+0x198`； | verified |
| `0x1005CA71` | 101 | `sub_1005CA71` | 7 参数（cinfo, input_buf, in_row_group_ctr, in_row_groups_avail, | verified |
| `0x1005CAD6` | 144 | `sub_1005CAD6` | 与 `0x1005CA71` 同签名；若 `[obj+0x18]` 为 0 先用 `[cinfo+4]->vtable+0x1C` | verified |
| `0x1005CB66` | 140 | `sub_1005CB66` | 同族第三变体；主循环用 `[ebx+60h] - [obj+0x14]` 与 | verified |
| `0x1005CBF2` | 166 | `sub_1005CBF2` | 按 `(cinfo+0x4A != 0, pass)` 选择上采样方法并写进 `[upsampler+4]`； | verified |
| `0x1005CC98` | 131 | `sub_1005CC98` | 分配 `0x1C` 模块 → 挂 `cinfo+0x188`；`[+0]=start_pass`、`[+4]=upsample`、 | verified |
| `0x1005CD1B` | 26 | `sub_1005CD1B` | 把 `cinfo+0x110`（`output_width`）和 `cinfo+0x60`（`output_scanline`） | verified |
| `0x1005CD35` | 198 | `sub_1005CD35` | 每个分量：`缓冲行 = [组件+0x58] * [arg_8]`；用 | verified |
| `0x1005CDFB` | 11 | `sub_1005CDFB` | `*out_row_ctr = in_row_group_ctr`，即直接透传、不插值。 | verified |
| `0x1005CE06` | 8 | `sub_1005CE06` | [跳板] 转发到目标函数（8B） | thunk |
| `0x1005CE0E` | 221 | `sub_1005CE0E` | 整数倍率放大：对每个分量按 | verified |
| `0x1005CEEB` | 87 | `sub_1005CEEB` | 每输入字节写两次输出（`mov [eax],dl / inc eax / mov [eax],dl`）。 | verified |
| `0x1005CF42` | 106 | `sub_1005CF42` | 同上但采用「左邻×(3) + 当前 + 右邻」的 3:1 三角核；`esi` 以 **2** 递增 | verified |
| `0x1005CFAC` | 164 | `sub_1005CFAC` | ★ **本批最干净的 libjpeg 指纹函数**。逐列算 | verified |
| `0x1005D050` | 263 | `sub_1005D050` | 内层循环处理两行（`cmp [ebp+arg_C],2 / jl` 回跳）， | verified |
| `0x1005D157` | 449 | `sub_1005D157` | ★ 本批信息量最大的函数。逐分量算出输入尺寸 | verified |
| `0x1005D318` | 176 | `sub_1005D318` | ★ 分配 4 张 256×dword 表（`0x400` 字节 ×4），用 libjpeg 的 | verified |
| `0x1005D3C8` | 107 | `sub_1005D3C8` | 双循环把 `[arg_4+i*4]` 索引到的行，逐字节搬到输出，步长 `[cinfo+0x20]`。 | verified |
| `0x1005D433` | 35 | `sub_1005D433` | 直接转发到 `sub_10055F82`（行 memcpy）。 | verified |
| `0x1005D456` | 306 | `sub_1005D456` | 每输出像素取 4 个输入分量；用 `[cinfo+0x11C]`（**range_limit 表**）做 | verified |
| `0x1005D588` | 316 | `sub_1005D588` | ★ 纯 MMX 实现的 YCbCr→RGB：`punpcklbw` 解包 → `psubsw` 去 128 偏置 → | verified |
| `0x1005D6C4` | 542 | `sub_1005D6C4` | 先按 8 对齐 `and ebx,0FFFFFFF8h`，再查全局开关 `byte_10077480`； | verified |
| `0x1005D8E2` | 289 | `sub_1005D8E2` | 分配 `0x18` 模块挂 `cinfo+0x1A0`，`[+0]` 先置 `nullsub_3`； | verified |
| `0x1005DA03` | 176 | `sub_1005DA03` | 与 `0x1005D318` 结构完全同构，但表基址取 `[cinfo+0x19C]` 而非 `+0x1A0`， | verified |
| `0x1005DAB3` | 21 | `sub_1005DAB3` | `[模块+0x24] = 0`（字节），`[模块+0x2C] = cinfo+0x60`。 | verified |
| `0x1005DAC8` | 166 | `sub_1005DAC8` | 7 参数；按 `[cinfo+0x110]` 逐行把单分量搬运到输出。 | verified |
| `0x1005DB6E` | 49 | `sub_1005DB6E` | 把 `[arg_14]+i*4` 与 `[arg_10]+j*4` 两路索引拼一起交给 `sub_10055F82`。 | verified |
| `0x1005DB9F` | 342 | `sub_1005DB9F` | 遍历两路输入，按 `[cinfo+0x110]` 输出，逐对写两个分量。 | verified |
| `0x1005DCF5` | 486 | `sub_1005DCF5` | 4 分量交错输出，含 `[cinfo+0x11C]` range_limit 查表。 | verified |
| `0x1005DEDB` | 117 | `sub_1005DEDB` | 分配 `0x30` 模块挂 `cinfo+0x19C`，`[+0]=start_pass(sub_1005DAB3)`， | verified |
| `0x1005DF50` | 108 | `sub_1005DF50` | 从 `[cinfo+0x1A4]` 的上游取 3 分量行，按 `[cinfo+0x5C]` 宽度输出。 | verified |
| `0x1005DFBC` | 824 | `sub_1005DFBC` | 三分量合并逐像素输出，含 `imul` 三处（定点乘法）。 | verified |
| `0x1005E2F4` | 339 | `sub_1005E2F4` | 控制 `arg_8..arg_C` 的行范围，循环调 `sub_1005DFBC` 两次（两行）。 | verified |
| `0x1005E447` | 312 | `sub_1005E447` | 对上下两行做垂直插值：`(a*this + b*last) / 2`，三处 `idiv ebx`。 | verified |
| `0x1005E57F` | 141 | `sub_1005E57F` | 分配 `[arg_0]<<5` 字节（每行 32 字节 × 行数）的行缓冲；装配两个方法并调 | verified |
| `0x1005E60C` | 384 | `sub_1005E60C` | 水平 2× 合并上采样；`imul` 6 处做定点乘加，输出行缓冲在栈上（0x400）。 | verified |
| `0x1005E78C` | 282 | `sub_1005E78C` | 水平+垂直 2× 合并；栈上 0x200 字节行缓冲。 | verified |
| `0x1005E8A6` | 208 | `sub_1005E8A6` | 先把 `arg_8`/`arg_4` 都 `sar 2`（÷4），再在块级别分派到 | verified |
| `0x1005E976` | 169 | `sub_1005E976` | 从 `[cinfo+0x1A4]` 取上游，走 `0x1005E8A6`。 | verified |
| `0x1005EA1F` | 622 | `sub_1005EA1F` | 本批最大的 jdmerge 函数；分块处理并 3 处条件跳转。 | verified |
| `0x1005EC8D` | 144 | `sub_1005EC8D` | 分配 `0x7FC` 字节，把**指针**存到 `[模块+0x28]` 且值为 | verified |
| `0x1005ED1D` | 34 | `sub_1005ED1D` | 取 `[cinfo+0x1A4]`（熵解码器对象），把 `[obj+0x10]` 存进 `[cinfo+0x74]`（=`restart_interval` 的保存位）；`call sub_1005E57F([obj+0x14])`（重置位缓冲）；末尾 `[obj+0x1C] = 1`（`insufficient_data` 标志）。 | verified |
| `0x1005ED3F` | 258 | `sub_1005ED3F` | **熵解码 `start_pass` 的方法选择器。** 取 `[cinfo+0x1A4]`；`arg_4 != 0`（= `gather_statistics`）→ 装 `0x1005DF50`（`+0x04`）+ `0x1005ED1D`（`+0x08`）并置 `[obj+0x1C]=1`；否则按 `[cinfo+0x4C] == 2` 选 `0x1005EA1F`（渐进）或 `0x1005E976`（顺序）。 | verified |
| `0x1005EE41` | 15 | `sub_1005EE41` | `[[arg_0]+0x1A4][0x1C] = 1` —— 两行函数，置 `insufficient_data`。 | verified |
| `0x1005EE50` | 275 | `sub_1005EE50` | **★★★ 霍夫曼解码器真实初始化器（`jinit_huff_decoder` 的本体）。** `alloc_small(cinfo, 1, 0x2C)` → `[cinfo+0x1A4]`（熵解码对象）；`alloc_large(cinfo, 1, 0x1000)` → `[obj+0x24]`（**4 KB 位缓冲**）；随后装槽：`+0x00 = 0x1005ED3F`（`start_pass`）、`+0x04` 由 `start_pass` 运行时决定、`+0x08 = 0x1005ED1D`、`+0x0C = 0x1005EE41`（`finish_pass`）、`+0x10/+0x14` 位缓冲指针、`+0x1C` 标志字节；`msg_code` 族 `0x2E`/`0x37`/`0x38`。 | verified |
| `0x1005EF63` | 203 | `sub_1005EF63` | 顺序霍夫曼 MCU 解码的一段（`msg_code = 0x37`）；字段 `+0x54`/`+0x64`/`+0x14`/`+0x18`/`+0x28`。 | verified |
| `0x1005F02E` | 301 | `sub_1005F02E` | `0x1005EF63` 的完整分支版；`msg_code` 族 `0x5D`/`0x5E`；虚槽 `+4`/`+8`；字段 `+0x64`×4。 | verified |
| `0x1005F15B` | 299 | `sub_1005F15B` | 只解 DC 系数的霍夫曼分支（虚槽 `+8`）；字段 `+0x64`×3、`+0x1C`×2、`+0xFE`/`+0xFF`（**byte 边界标志**）。 | verified |
| `0x1005F286` | 197 | `sub_1005F286` | `gather_statistics` 分支（只统计不解码）；字段 `+0x64`×2、`+0x34`。 | verified |
| `0x1005F34B` | 136 | `sub_1005F34B` | 渐进霍夫曼 `DC first` 扫描；字段 `+0x1A4`/`+0x18`/`+0x5C`/`+0x64`。 | verified |
| `0x1005F3D3` | 141 | `sub_1005F3D3` | 渐进 `DC refine`；字段 `+0x18`/`+0x5C`/`+0x64`。 | verified |
| `0x1005F460` | 235 | `sub_1005F460` | 渐进 `AC first`；调 `sub_10055FEB`（**memset**，清系数块）；字段 `+0x30`×2/`+0x64`/`+0x5C`/`+0x34`。 | verified |
| `0x1005F54B` | 255 | `sub_1005F54B` | 渐进 `AC refine`；字段 `+0x30`×2/`+0x5C`/`+0x34`/`+0x3C`/`+0x38`。 | verified |
| `0x1005F64A` | 388 | `sub_1005F64A` | 渐进 `gather_statistics`；调 `sub_10055FEB`；字段 `+0x54`×3/`+0x1C`/`+0x11C`/`+0x44`。 | verified |
| `0x1005F7CE` | 54 | `sub_1005F7CE` | 虚槽 `+4`；字段 `+0x64`×2/`+0x5C`/`+0x44`。渐进路径的"跳过"桩。 | verified |
| `0x1005F804` | 202 | `sub_1005F804` | **渐进（progressive）霍夫曼 `start_pass`。** `msg_code = 0x2F`；调 `0x1005F7CE`/`0x1005F15B`/`0x1005F286`；**`TABLE INSTALL: 0x1005F64A / 0x1005F54B / 0x1005F460 / 0x1005F3D3 / 0x1005F34B`** —— **5 个渐进方法一次装齐**，按 `[cinfo+0x74]`（= `Ss`) 与 `[+0x70]`(=`Se`) 选。 | verified |
| `0x1005F8CE` | 1 | `nullsub_3` | [跳板] 转发到目标函数（1B） | thunk |
| `0x1005F8CF` | 20 | `sub_1005F8CF` | `msg_code = 0x2D`（= 45）后 `call [err]()` → `error_exit`。libjpeg `ERREXIT(cinfo, 0x2D)` 的单行展开。 | verified |
| `0x1005F8E3` | 135 | `sub_1005F8E3` | **★★★ 渐进霍夫曼解码器初始化器。** `alloc_small(cinfo, 1, 0x58)` → `[cinfo+0x1A4]`；装 `0x1005F804`（`+0x00`，`start_pass`）与 `0x1005F8CF`（`+0x0C`，`finish_pass`）；`msg_code` 族 `0x36`/`0x38`；调 `0x1005F02E`/`0x1005F15B`/`0x1005F7CE` 做初始化。 | verified |
| `0x1005F96A` | 107 | `sub_1005F96A` | zlib 的 `inflateReset`/`inflateInit2` 尾部：字段 `+0x3C`×2/`+0x28`×2/`+0x30`×2/`+0x0C`/`+0x24`/`+0x34`/`+0x38`/`+0x1C`/`+0x20`；虚槽 `+0x24`。调 `0x1006127B`。 | verified |
| `0x1005F9D5` | 141 | `sub_1005F9D5` | **zlib 的 `inflate_state` 分配**：先 `zalloc(opaque, 1, 0x40)`（= `sizeof(inflate_state)` 的头部），再 `zalloc(opaque, 8, 0x5A0)`（= **`window` 缓冲 1440 字节**），失败则 `zfree` 回滚。 | verified |
| `0x1005FA62` | 1907 | `sub_1005FA62` | **★★★ zlib 的 `inflate()` 主状态机，字符串铁证。** 内嵌 4 条 zlib `inflate.c` 原文： | verified |
| `0x100601FD` | 52 | `sub_100601FD` | zlib `inflateEnd`：调 `0x1005F96A` 后按 `[esi+0x24]`(zfree) 释放 state；虚槽 `+0x24`。 | verified |
| `0x10060231` | 281 | `sub_10060231` | **★★★ zlib 的 `adler32()`，铁证。** `adler = arg_0`；`sum2 = adler >> 16`、`sum1 = adler & 0xFFFF`；**`mov edx, 15B0h`（= 5552）** 是 zlib `NMAX` 常量，用于"每 5552 字节做一次 mod 65521"的批处理循环；`arg_4 == 0` → 直接返回 1（`if (len == 0) return 1L;`）。 | verified |
| `0x1006034A` | 16 | `sub_1006034A` | 单条 `call sub_10025786` 的转发桩（`sub_10025786` 在本批之外，属 PNG 一侧）。 | verified |
| `0x1006035A` | 789 | `sub_1006035A` | **顺序霍夫曼的 `decode_mcu` 主体（按块循环）。** 栈 `0x98`；`[cinfo+0x11C]`（= `coef_block` 基址）；`[comp+0x50]`（= `dct_table`）；对每块的 64 个系数做 Huffman 解码 → 反 zigzag → 写 `JCOEF`。 | verified |
| `0x1006066F` | 446 | `sub_1006066F` | `0x1006035A` 的慢速/逐位版（栈 `0x48`；同样的 `[cinfo+0x11C]` + `[comp+0x50]` 取址模式）。 | verified |
| `0x1006082D` | 61 | `sub_1006082D` | 单块解码：`movsx` 从 `[comp+0x50]` 与 `[arg_8]` 取 16 位系数，`imul` 后 `add eax,4` / `sar eax,3` —— **`(a*b + 4) >> 3` 是 JPEG 反量化+IDCT 前的定点缩放（`>> 3` 对应 `DCTSIZE/2` 定点）**。 | verified |
| `0x1006086A` | 76 | `sub_1006086A` | 转发到 `0x100618D7` / `0x10061D39`（渐进路径的两个大内核）。 | verified |
| `0x100608B6` | 76 | `sub_100608B6` | 转发到 `0x100623F1` / `0x1006274C`（算术解码内核）。 | verified |
| `0x10060902` | 993 | `sub_10060902` | **★★★ libjpeg 6b 的 `jpeg_idct_islow()`（慢速整数 IDCT），常量铁证。** | verified |
| `0x10060CE3` | 52 | `sub_10060CE3` | 虚槽 `+0x20`；字段 `+0x28`/`+0x10`/`+0x11`/`+0x14`/`+0x18`。在 `0x1005FA62`（`inflate`）内被调 2 次。 | verified |
| `0x10060D17` | 1340 | `sub_10060D17` | **★★★ zlib 的 `inflate_codes()`，字符串铁证。** 内嵌 2 条 zlib 原文： | verified |
| `0x1006127B` | 17 | `sub_1006127B` | `[[arg_0]+0x24][0x28] = 0` —— 清单行，复位 `state->hold`/`bits` 一类。 | verified |
| `0x1006128C` | 901 | `sub_1006128C` | `0x1005FA62` 的辅助；与 `0x1006127B` 相邻，同属 zlib 状态管理。 | verified |
| `0x10061611` | 127 | `sub_10061611` | `inflate` 的固定霍夫曼块分支；调自 `0x1005FA62`。 | verified |
| `0x10061690` | 259 | `sub_10061690` | `inflate` 的动态霍夫曼块分支；调自 `0x1005FA62`。 | verified |
| `0x10061793` | 47 | `sub_10061793` | `inflate` 的 stored（未压缩）块分支；调自 `0x1005FA62`。 | verified |
| `0x100617C2` | 277 | `sub_100617C2` | zlib 的位读取宏 `NEEDBITS`/`PULLBYTE` 外化函数；在 `0x1005FA62` 内被调 4 次、`0x10060D17` 内被调 4 次 —— **是全 zlib 段最高频的辅助函数**。 | verified |
| `0x100618D7` | 1122 | `sub_100618D7` | 渐进 AC first 扫描的真实实现（由 `0x1006086A` 转发进入）。 | verified |
| `0x10061D39` | 1720 | `sub_10061D39` | 渐进 AC refine 的真实实现（由 `0x1006086A` 转发进入）；16 个 8 字节局部 = 8×8 系数块的 double 化缓存。 | verified |
| `0x100623F1` | 859 | `sub_100623F1` | 算术解码（`jaricom`）的 `decode_mcu` 之一（由 `0x100608B6` 转发进入）。 | verified |
| `0x1006274C` | 3539 | `sub_1006274C` | **D3DX8 4×4 矩阵乘法（MMX 整数路径）**。`pmullw`/`movq` 对 | verified |
| `0x1006351F` | 693 | `sub_1006351F` | ★★ **zlib `inflate_fast`（解压主循环）** —— 库代码。 | verified |
| `0x100637D4` | 6 | `DirectXFileCreate` | [跳板] 转发到目标函数（6B） | thunk |
| `0x100637DA` | 6 | `RtlUnwind` | [跳板] 转发到目标函数（6B） | thunk |
| `0x100637E0` | 128 | `??_M@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（128B） | library |
| `0x10063860` | 94 | `?__ArrayUnwind@@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（94B） | library |
| `0x100638BE` | 130 | `??_L@YGXPAXIHP6EX0@Z1@Z` | [库] CRT/STL 运行库代码（130B） | library |
| `0x10063940` | 82 | `_sprintf` | [库] CRT/STL 运行库代码（82B） | library |
| `0x10063992` | 340 | `_qsort` | [库] CRT/STL 运行库代码（340B） | library |
| `0x10063AE6` | 78 | `_shortsort` | [库] CRT/STL 运行库代码（78B） | library |
| `0x10063B34` | 44 | `_swap` | [库] CRT/STL 运行库代码（44B） | library |
| `0x10063B60` | 20 | `__CIacos` | [库] CRT/STL 运行库代码（20B） | library |
| `0x10063B74` | 9 | `_acos` | [库] CRT/STL 运行库代码（9B） | library |
| `0x10063B7D` | 174 | `sub_10063B7D` | [库] CRT/STL 运行库代码（174B） | library |
| `0x10063C2B` | 20 | `__finite` | [库] CRT/STL 运行库代码（20B） | library |
| `0x10063C3F` | 146 | `__fpclass` | [库] CRT/STL 运行库代码（146B） | library |
| `0x10063CD4` | 120 | `_longjmp` | [库] CRT/STL 运行库代码（120B） | library |
| `0x10063D4C` | 1 | `nullsub_11` | [跳板] 转发到目标函数（1B） | thunk |
| `0x10063D50` | 123 | `__setjmp3` | [库] CRT/STL 运行库代码（123B） | library |
| `0x10063DCB` | 40 | `_isdigit` | [库] CRT/STL 运行库代码（40B） | library |
| `0x10063DF3` | 40 | `_isspace` | [库] CRT/STL 运行库代码（40B） | library |
| `0x10063E20` | 25 | `__CIpow` | [库] CRT/STL 运行库代码（25B） | library |
| `0x10063E39` | 9 | `_pow` | [库] CRT/STL 运行库代码（9B） | library |
| `0x10063E42` | 467 | `sub_10063E42` | [库] CRT/STL 运行库代码（467B） | library |
| `0x10064015` | 40 | `sub_10064015` | [库] CRT/STL 运行库代码（40B） | library |
| `0x1006403D` | 207 | `_floor` | [库] CRT/STL 运行库代码（207B） | library |
| `0x10064110` | 31 | `__aullshr` | [库] CRT/STL 运行库代码（31B） | library |
| `0x1006412F` | 280 | `__flsbuf` | [库] CRT/STL 运行库代码（280B） | library |
| `0x10064247` | 1825 | `__output` | [库] CRT/STL 运行库代码（1825B） | library |
| `0x10064988` | 53 | `_write_char` | [库] CRT/STL 运行库代码（53B） | library |
| `0x100649BD` | 49 | `_write_multi_char` | [库] CRT/STL 运行库代码（49B） | library |
| `0x100649EE` | 56 | `_write_string` | [库] CRT/STL 运行库代码（56B） | library |
| `0x10064A26` | 13 | `_get_int_arg` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10064A33` | 16 | `_get_int64_arg` | [库] CRT/STL 运行库代码（16B） | library |
| `0x10064A43` | 14 | `_get_short_arg` | [库] CRT/STL 运行库代码（14B） | library |
| `0x10064A51` | 18 | `__frnd` | [库] CRT/STL 运行库代码（18B） | library |
| `0x10064A70` | 23 | `__startTwoArgErrorHandling` | [库] CRT/STL 运行库代码（23B） | library |
| `0x10064A87` | 60 | `__startOneArgErrorHandling` | [库] CRT/STL 运行库代码（60B） | library |
| `0x10064AD0` | 21 | `__twoToTOS` | [库] CRT/STL 运行库代码（21B） | library |
| `0x10064AE5` | 23 | `__load_CW` | [库] CRT/STL 运行库代码（23B） | library |
| `0x10064AFC` | 25 | `__convertTOStoQNaN` | [库] CRT/STL 运行库代码（25B） | library |
| `0x10064B15` | 67 | `__fload_withFB` | [库] CRT/STL 运行库代码（67B） | library |
| `0x10064B58` | 22 | `__checkTOS_withFB` | [库] CRT/STL 运行库代码（22B） | library |
| `0x10064BA5` | 20 | `__check_overflow_exit` | [库] CRT/STL 运行库代码（20B） | library |
| `0x10064BB9` | 163 | `__check_range_exit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x10064C5C` | 101 | `__rt_probe_read4@4` | [库] CRT/STL 运行库代码（101B） | library |
| `0x10064CE1` | 69 | `__fFEXP` | [库] CRT/STL 运行库代码（69B） | library |
| `0x10064DB7` | 1 | `zerotoxdone` | [库] CRT/STL 运行库代码（1B） | library |
| `0x10064E02` | 1 | `_expbigret` | [库] CRT/STL 运行库代码（1B） | library |
| `0x10064E21` | 13 | `_rtforexpinf` | [库] CRT/STL 运行库代码（13B） | library |
| `0x10064E2E` | 67 | `__ffexpm1` | [库] CRT/STL 运行库代码（67B） | library |
| `0x10064E71` | 37 | `_isintTOS` | [库] CRT/STL 运行库代码（37B） | library |
| `0x10064E96` | 1 | `_isintTOSret` | [库] CRT/STL 运行库代码（1B） | library |
| `0x10064E97` | 7 | `notanint` | [库] CRT/STL 运行库代码（7B） | library |
| `0x10064E9E` | 7 | `evenint` | [库] CRT/STL 运行库代码（7B） | library |
| `0x10064EA5` | 50 | `_usepowhlp` | [库] CRT/STL 运行库代码（50B） | library |
| `0x10064ED7` | 304 | `__powhlp` | [库] CRT/STL 运行库代码（304B） | library |
| `0x10065007` | 101 | `__d_inttype` | [库] CRT/STL 运行库代码（101B） | library |
| `0x1006506C` | 101 | `__lseek` | [库] CRT/STL 运行库代码（101B） | library |
| `0x100650D1` | 115 | `__lseek_lk` | [库] CRT/STL 运行库代码（115B） | library |
| `0x10065144` | 101 | `__write` | [库] CRT/STL 运行库代码（101B） | library |
| `0x100651A9` | 395 | `__write_lk` | [库] CRT/STL 运行库代码（395B） | library |
| `0x10065334` | 68 | `__getbuf` | [库] CRT/STL 运行库代码（68B） | library |
| `0x10065378` | 41 | `__isatty` | [库] CRT/STL 运行库代码（41B） | library |
| `0x100653A1` | 168 | `___initstdio` | [库] CRT/STL 运行库代码（168B） | library |
| `0x10065449` | 20 | `___endstdio` | [库] CRT/STL 运行库代码（20B） | library |
| `0x1006545D` | 47 | `__lock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x1006548C` | 35 | `__lock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x100654AF` | 47 | `__unlock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x100654DE` | 35 | `__unlock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x10065501` | 89 | `_wctomb` | [库] CRT/STL 运行库代码（89B） | library |
| `0x1006555A` | 105 | `__wctomb_lk` | [库] CRT/STL 运行库代码（105B） | library |
| `0x100655C3` | 127 | `__free_osfhnd` | [库] CRT/STL 运行库代码（127B） | library |
| `0x10065642` | 66 | `__get_osfhandle` | [库] CRT/STL 运行库代码（66B） | library |
| `0x10065684` | 95 | `__lock_fhandle` | [库] CRT/STL 运行库代码（95B） | library |
| `0x100656E3` | 34 | `__unlock_fhandle` | [库] CRT/STL 运行库代码（34B） | library |
| `0x10065705` | 129 | `__fcloseall` | [库] CRT/STL 运行库代码（129B） | library |
| `0x10065786` | 46 | `__fflush_lk` | [库] CRT/STL 运行库代码（46B） | library |
| `0x100657B4` | 92 | `__flush` | [库] CRT/STL 运行库代码（92B） | library |
| `0x10065810` | 9 | `sub_10065810` | [库] CRT/STL 运行库代码（9B） | library |
| `0x10065819` | 164 | `_flsall` | [库] CRT/STL 运行库代码（164B） | library |
| `0x100658BD` | 49 | `_fclose` | [库] CRT/STL 运行库代码（49B） | library |
| `0x100658EE` | 76 | `__fclose_lk` | [库] CRT/STL 运行库代码（76B） | library |
| `0x1006593A` | 147 | `__commit` | [库] CRT/STL 运行库代码（147B） | library |
| `0x100659CD` | 93 | `__close` | [库] CRT/STL 运行库代码（93B） | library |
| `0x10065A2A` | 131 | `__close_lk` | [库] CRT/STL 运行库代码（131B） | library |
| `0x10065AAD` | 43 | `__freebuf` | [库] CRT/STL 运行库代码（43B） | library |