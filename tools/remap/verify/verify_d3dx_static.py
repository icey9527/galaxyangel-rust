"""核实 wa1 的重大发现：Iks2DGrp 不导入 D3D8/D3DX8。

这如果是真的，说明我的「D3DX8 PSGP 区间判据」可能建立在一个错误前提上
——那些函数可能不是静态链接的 D3DX 库，而是游戏自己写的 D3D 封装。

但我之前实测过：
  · 1,143 个函数在 0x620AA29D..0x620E6E29
  · 其中有 `call sub_620E426A`（PSGP 分派器）+ `jmp off_6211EAxx` 模式
  · `"DisableD3DXPSGP"` 字符串存在

关键问题：**静态链接的 D3DX8 库会不会表现为「不导入 D3DX8.dll」？**
答案：**会**。静态链接 = 库代码被复制进本 DLL，不需要导入表条目。

所以 wa1 的观察「不导入 D3DX8」**不能证伪静态链接**。
需要更硬的证据：D3DX8 的**内部实现特征**。
"""
import re
from pathlib import Path

ASM = Path(r"D:\ga_remake\reverse\ida_asm\Iks2DGrp.dll.asm")


def main():
    txt = ASM.read_text(encoding="utf-8", errors="replace")

    print("=== 1. 确认无 D3D8/D3DX8 导入 ===")
    for m in re.finditer(r"; Imports from (\S+)", txt):
        print("  ", m.group(1))

    print("\n=== 2. D3DX 字样出现在哪里（是类型名还是真实调用）===")
    # 统计 D3DX 出现的上下文
    lines = txt.splitlines()
    ctx = {"type_comment": 0, "call": 0, "string": 0, "other": 0}
    samples = []
    for i, ln in enumerate(lines):
        if "D3DX" not in ln.upper():
            continue
        low = ln.lower()
        if "import" in low or "d3dx8.dll" in low or "d3dx9" in low:
            ctx["call"] += 1
        elif ";" in ln and ("int" in low or "struct" in low or "ptr" in low):
            ctx["type_comment"] += 1
        elif "db " in low or "dd offset" in low:
            ctx["string"] += 1
        else:
            ctx["other"] += 1
            if len(samples) < 6:
                samples.append((i + 1, ln.strip()[:90]))
    print("  上下文统计:", ctx)
    print("  样本:")
    for ln_no, s in samples:
        print("    L%d: %s" % (ln_no, s))

    print("\n=== 3. 关键：D3DX8 静态库的内部特征 ===")
    # D3DX8 的 PSGP 分派器是 CPU 特性检测，特征：
    #   - 读注册表 "Software\Microsoft\Direct3D"
    #   - "DisableD3DXPSGP" 字符串
    #   - CPUID 指令
    for pat, desc in [
        ("DisableD3DXPSGP", "PSGP 禁用开关（D3DX8 独有）"),
        ("Software\\\\Microsoft\\\\Direct3D", "D3DX 注册表键"),
        ("cpuid", "CPUID 指令（PSGP 特性检测）"),
        ("SSE", "SSE 特性串"),
        ("3DNow", "3DNow 特性串"),
    ]:
        n = len(re.findall(pat, txt, re.I))
        print("  %-34s %s: %d 次" % (desc, pat, n))

    print("\n=== 4. 静态链接 vs 封装的判定 ===")
    print("  关键区分：")
    print("  · 静态链接 D3DX8 → 库代码在本 DLL 内，不导入 D3DX8.dll（正常）")
    print("  · 使用 D3D8 API → 必须导入 d3d8.dll（或通过外部传入的接口指针）")
    has_d3d8_import = bool(re.search(r"Imports from d3d8", txt, re.I))
    print("  导入 d3d8.dll:", has_d3d8_import)
    print("  → 若 False，说明 IDirect3DDevice8* 是**外部传入的接口指针**，")
    print("    本 DLL 只是调用其 vtable 方法，不需要导入 d3d8.dll。")
    print("    **这不影响「D3DX8 静态库代码存在」的判断** —— 两者是不同的事。")

    print("\n=== 5. 决定性检验：D3DX8 的数学函数特征 ===")
    # D3DX8 有大量 4x4 矩阵 / 向量运算的 SIMD 实现
    # 特征常量：1.0/2.0/0.5/pi 等
    import struct
    import pefile
    pe = pefile.PE(r"D:\ga\Iks2DGrp.dll", fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    for s in pe.sections:
        if s.Name.rstrip(b"\x00").decode() != ".rdata":
            continue
        d = s.get_data()
        rva = base + s.VirtualAddress
        # 找 D3DX8 特有的 1/sqrt(2) 和 sqrt(2)
        targets = {"0.70710678 (1/√2)": 0.7071067811865476,
                   "1.41421356 (√2)": 1.4142135623730951,
                   "3.14159265 (π)": 3.141592653589793}
        for name, val in targets.items():
            cnt = 0
            for i in range(0, len(d) - 4, 4):
                f = struct.unpack_from("<f", d, i)[0]
                if abs(f - val) < 1e-6:
                    cnt += 1
            print("  %-22s 出现 %d 次" % (name, cnt))
        break


if __name__ == "__main__":
    main()
