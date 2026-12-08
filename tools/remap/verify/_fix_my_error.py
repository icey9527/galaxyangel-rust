from pathlib import Path

p = Path(r"D:\ga_remake\docs\re_map\02-batches\out\DONE-ck-tail-Iks2DGrp-收尾7函数.md")
t = p.read_text(encoding="utf-8")

OLD = "## 六、`0x620B949A` — 临时文件资源加载器（821 B，medium）"

NEW = """## 六、`0x620B949A` — **`.x` 模型文件加载器**（821 B，certain）

> **★★ 重要勘误（wa5 查证，我实测确认）**
>
> 本节初稿写「临时文件资源加载器」**是错的**。
>
> 我读伪 C 时看到 `GetTempPathA` + `CreateFileA` 就下了结论，
> **没读到后面的 `LoadLibrary("d3dxof.dll")` + `DirectXFileCreate`**。
>
> **实测 asm：**
> ```
> "d3dxof"      → 6 次
> "DirectXFile" → 6 次
> aD3dxofDll    → 7 次
> ```
> ```asm
> mov  esi, offset aD3dxofDll ; "d3dxof.dll"
> push esi                    ; lpModuleName
> call ds:__imp_GetModuleHandleA
> ...
> push offset aDirectxfilecre ; "DirectXFileCreate"
> call ds:__imp_GetProcAddress
> or   esi, 80070000h         ; HRESULT_FROM_WIN32
> ```
>
> **这是 DirectX `.x` 3D 模型文件的加载入口，
> 通过运行时 `LoadLibrary("d3dxof.dll")` + `DirectXFileCreate` 实现。**
>
> **教训（见台账 B93）**：「看到熟悉的模式就停止读取」——
> 与 B83（句柄读三次才看清）是同一类错误：预设 + 早期满足导致停止观察。
>
> **分类意义**：`d3dxof.dll` **不是静态库**，是**运行时第三方 DLL**。
> Rust 侧需要 `.x` 解析器替代品，或在资源转换期预转换为 glTF。
"""

assert OLD in t, "锚点未找到"
t = t.replace(OLD, NEW, 1)

# 七、也一并修正
OLD2 = "### 七、`0x620BA023` — 同上（820 B，medium）"
NEW2 = "### 七、`0x620BA023` — 同上，`.x` 加载器第二副本（820 B，certain）"
if OLD2 in t:
    t = t.replace(OLD2, NEW2, 1)

p.write_text(t, encoding="utf-8")
print("已加勘误并修正两处标题")
