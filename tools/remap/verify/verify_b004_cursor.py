"""核实 B004 的否定性断言（Bug #7）：
 IksApp.dll 的 USER32 导入表里光标相关只有 GetCursorPos，
 ShowCursor / ClipCursor / SetCursorPos / SetCursor 一个都没导入。

以及 B004 的各条附带发现。
"""
import pefile

pe = pefile.PE(r"D:\ga\IksApp.dll", fast_load=True)
pe.parse_data_directories(directories=[
    pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])

CURSOR_APIS = ["GetCursorPos", "ShowCursor", "ClipCursor", "SetCursorPos",
               "SetCursor", "GetCursorInfo", "LoadCursor", "SetCapture",
               "ReleaseCapture", "GetKeyState", "GetAsyncKeyState"]

print("=== IksApp.dll 全部导入 ===\n")
allnames = []
for entry in pe.DIRECTORY_ENTRY_IMPORT:
    dll = entry.dll.decode("ascii", "replace")
    names = [imp.name.decode("ascii", "replace") if imp.name else f"ord{imp.ordinal}"
             for imp in entry.imports]
    allnames.extend(names)
    print(f"[{dll}]  {len(names)} 个")
    if dll.upper().startswith(("USER32", "WINMM", "DSOUND")):
        print("    ", sorted(names))

print("\n=== 光标相关 API 检查（B004 断言：只有 GetCursorPos）===")
for api in CURSOR_APIS:
    print("  %-20s %s" % (api, "导入" if api in allnames else "★未导入"))

print("\n总导入函数数:", len(allnames))
