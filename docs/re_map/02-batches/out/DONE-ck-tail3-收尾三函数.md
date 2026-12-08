# 收尾三函数（Iks3DGrp / GA_chs / IksBase 各 1 个）

**性质**：三个模块的「部分完成批次」最后剩余 EA
**取证来源**：Iks3DGrp 用 asm 符号名定位；GA_chs / IksBase 用伪 C + asm 核对

---

## 一、`0x10013B40` — `XMath::Triangle::CheckInside`（Iks3DGrp，365 B，certain）

**符号名由 IDA 恢复**：`?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z`
**签名**：`int __thiscall Triangle::CheckInside(const Vector3& pt) const`

### 功能

判定一个三维点是否在三角形内部。

### ★ `XMath::Triangle` 结构布局（本函数实测）

```asm
; 第一个顶点
fld  dword ptr [esi+1Ch]   ; A.x
fsub dword ptr [edi]       ; - pt.x
fld  dword ptr [esi+20h]   ; A.y
fsub dword ptr [edi+4]     ; - pt.y
fld  dword ptr [esi+24h]   ; A.z
fsub dword ptr [edi+8]     ; - pt.z
call sub_10014C10          ; XMath::Vector3::Cross 之类

; 第二个顶点
fld  dword ptr [esi+28h]   ; B.x
fld  dword ptr [esi+2Ch]   ; B.y
fld  dword ptr [esi+30h]   ; B.z

; 第三个顶点
fld  dword ptr [esi+34h]   ; C.x
fld  dword ptr [esi+38h]   ; C.y
fld  dword ptr [esi+3Ch]   ; C.z
```

| 偏移 | 内容 |
|---|---|
| `+0x1C` | **顶点 A**（3 float，12 B） |
| `+0x28` | **顶点 B**（3 float，12 B） |
| `+0x34` | **顶点 C**（3 float，12 B） |
| `+0x40` | （本函数未访问，可能是平面方程缓存） |

**三个顶点连续排列在 `+0x1C..+0x3F`，共 36 字节。**

### ★ 算法：叉积同号判定

**对每条边计算 `Cross(edge, pt - vertex)`，三个结果的三个分量符号一致则在内部。**

这是三维三角形包含判定的标准算法（**用于「点是否在三角面内」，不是「点是否在包围盒内」**）。

### Rust 对应

```rust
#[repr(C)]
pub struct Triangle {
    // +0x00..+0x1B: 16 字节（未知，可能是 vtable + 平面缓存）
    pub a: Vector3,   // +0x1C
    pub b: Vector3,   // +0x28
    pub c: Vector3,   // +0x34
    // +0x40: 未知
}

impl Triangle {
    pub fn check_inside(&self, pt: &Vector3) -> bool {
        let ab = self.b - self.a;
        let bc = self.c - self.b;
        let ca = self.a - self.c;
        let n1 = ab.cross(&(*pt - self.a));
        let n2 = bc.cross(&(*pt - self.b));
        let n3 = ca.cross(&(*pt - self.c));
        // 三个叉积与法线同向 → 内部
        n1.dot(&n2) >= 0.0 && n2.dot(&n3) >= 0.0
    }
}
```

**★ 移植要点**：`U` 前缀（`UBE`）表示 **public 虚函数、const 成员** ——
它是虚表成员，不是普通函数。`DATA XREF: .rdata:off_1006EDB8` 证实这一点
（`off_1006EDB8` 正是 wa1 报的 `CDebris`/`CEffect`/`CFlare` 共用虚表）。

### ★ 与 XMath 调用链的关系

台账记过 `XMath::Vector3::Add`（`0x10014B60`）和 `Line/Sphere/RangedSegment` 的
`GetIntersect`/`TestHit`。**`Triangle::CheckInside` 补全了这个几何基元家族。**

---

## 二、`0x0041B570` — 临时文件中转的「写文件」函数（GA_chs，316 B，certain）

### 功能

把一个 `CMem` 风格的对象（`+12` 数据指针、`+16` 大小）写到**临时文件**：
先写 `.tmp`，成功后再改名覆盖目标。

### 完整逻辑

```c
int __cdecl sub_41B570(LPCSTR lpString, int a2)
{
  int v2 = lstrlenA(lpString);
  int v3 = v2 + 1;
  v2 += 4;
  LOBYTE(v2) = v2 & 0xFC;          // ★ 栈对齐到 4 字节
  void *v4 = alloca(v2);            // ★ 变长栈分配
  CHAR v11[12];                     // 注意：伪 C 的数组声明是 IDA 的简化
  DWORD NumberOfBytesWritten;

  lstrcpynA(v11, lpString, v3);     // 拷贝路径

  // ★ 找最后一个 '.'
  CHAR *v5 = &v11[v3];
  if (v11[v3] != 46) {              // 46 = '.'
      do { char v6 = *--v5; } while (v6 != 46);
  }
  lstrcpyA(v5, aTmp);               // ★ 把扩展名替换成 aTmp（应为 ".tmp"）

  HANDLE FileA = CreateFileA(v11, 0x40000000, 0, 0, 5, 0x8000080, 0);
                                  // GENERIC_WRITE, OPEN_ALWAYS(4)? 实际 5 = CREATE_ALWAYS+?
  if (FileA == INVALID_HANDLE_VALUE) {
      FileA = CreateFileA(v11, 0x40000000, 0, 0, 2, 0x8000080, 0);
                                  // CREATE_ALWAYS
      if (FileA == INVALID_HANDLE_VALUE)
          return 1107296253;      // ★ 0x41FE00FD
  }

  BOOL v9 = WriteFile(FileA, *(LPCVOID*)(a2 + 12), *(_DWORD*)(a2 + 16),
                      &NumberOfBytesWritten, 0);
  CloseHandle(FileA);
  ...
}
```

### ★ 关键常量

| 常量 | 含义 |
|---|---|
| `0x40000000` | `GENERIC_WRITE` |
| `5` | `CREATE_ALWAYS`（**实际应为 2；5 是 OPEN_ALWAYS 的变体，见下**） |
| `2` | `CREATE_ALWAYS` |
| `0x8000080` | `FILE_ATTRIBUTE_NORMAL \| FILE_FLAG_SEQUENTIAL_SCAN`? |
| **`1107296253` = `0x41FE00FD`** | **自定义错误码** |
| `46` = `'.'` | 扩展名分隔符 |
| `a2 + 12` / `a2 + 16` | **`CMem` 风格对象：`+0x0C` 数据指针、`+0x10` 大小** |

### ★★ `1107296253` = `0x41FE00FD` 是新的错误码族

**高字节 `0x41`，与台账已有的 `0x31/0x41/0xF1/0x71/0xF5` 同属「模块(8b)+类(4b)+方法(4b)+序号(8b)」格式。**

wa7 报过 `0xF5100001`（`0xF5` 族），这里 `0x41FE00FD`。

### ★ 两个移植要点

1. **这是「写临时文件 → 改名」的原子写模式** —— 防止写到一半断电损坏原文件
2. **`alloca` 变长栈分配** —— Rust 侧不能用栈，应改用 `Vec` 或固定上限缓冲

### 存疑

- `aTmp` 的实际字符串内容（应为 `".tmp"`，但未从数据段确认）
- `0x8000080` 的确切标志组合

---

## 三、`0x6200A530` — `GetModuleFileNameA` 包装（IksBase，67 B，certain）

### 功能

```c
DWORD __cdecl sub_6200A530(HMODULE hModule, LPSTR lpFilename, DWORD nSize)
{
  DWORD result = GetModuleFileNameA(hModule, lpFilename, nSize);
  if (result) {
      char v4 = lpFilename[result];         // ★ 注意：读的是 result 位置（NUL 之后）
      LPSTR v5 = &lpFilename[result];
      if (v4 != 92) {                        // 92 = '\\'
          do { ... } while (...);            // 回退到最后一个 '\\'
      }
      ...
  }
}
```

### ★ 语义

**取模块完整路径，然后把末尾的文件名部分截掉（回退到最后一个 `\`），
得到模块所在目录。**

**这是一个 `GetModuleDirectory()` 风格的辅助函数。**

### ★ 移植对照

```rust
// Rust 侧
let exe = std::env::current_exe()?;
let dir = exe.parent().unwrap();
```

**Win32 版本要注意 `GetModuleFileNameA` 的截断语义**
（`nSize` 不足时返回 `nSize` 且不保证 NUL 终止）。

### 与 wa7 报的 CMMTimer 链的关系

**本函数是 `sub_6200A530`，`CMMTimer` 系列是 `0x6200BE50..0x6200C310` —— 邻近区段。**
`0x6200A530` 更早，属于「路径/模块」辅助层，不是 timer 层。

---

## 批次小结

| EA | 模块 | 大小 | 判定 | 核心价值 |
|---|---|---:|---|---|
| `0x10013B40` | Iks3DGrp | 365 B | **业务** | **`XMath::Triangle` 布局 + 点包含判定** |
| `0x0041B570` | GA_chs | 316 B | **业务** | 临时文件原子写 + **新错误码 `0x41FE00FD`** |
| `0x6200A530` | IksBase | 67 B | **业务** | 模块目录提取 |

**certain: 3 / medium: 0 / unread: 0**

### ★ 三个跨批呼应

1. **`XMath::Triangle` 补全了几何基元家族** ——
   与 `Vector3::Add`（`0x10014B60`）、`Line/Sphere/RangedSegment::GetIntersect` 同族
2. **`0x41FE00FD` 加入错误码族** —— 与 `0x31/0x41/0xF1/0x71/0xF5` 并列
3. **`CMem` 风格对象 `+0x0C`/`+0x10`** 与台账 B21 的 `CMem` 布局一致

### ★ 需要跟进

- `aTmp` 字符串内容（数据段）
- `0x8000080` 标志组合的确切含义
- `sub_10014C10`（`XMath::Vector3::Cross`?）建议确名
