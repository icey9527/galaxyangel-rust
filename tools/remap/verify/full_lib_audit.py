"""全盘扫描：找所有模块的库特征字符串，确认没有漏掉的静态库。

这是本轮「有余力就再检查」的核心动作：不假设七项清单是完整的，
而是主动到每个二进制的所有节里搜已知库特征 + 常见库特征。
"""
import re
from pathlib import Path

import pefile

BINS = {
    "Iks2DGrp": r"D:\ga\Iks2DGrp.dll",
    "Iks3DGrp": r"D:\ga\Iks3DGrp.dll",
    "IksBase": r"D:\ga\IksBase.dll",
    "IksApp": r"D:\ga\IksApp.dll",
    "IksSnd": r"D:\ga\IksSnd.dll",
    "GA_chs_window": r"D:\ga\GA_chs.exe",
}

# 已知七项（用于确认检出）+ 尚未验证的常见库
KNOWN = {
    "D3DX8": [b"DisableD3DXPSGP", b"D3DXPSGP", b"d3dx8"],
    "libjpeg": [b"Bogus message code", b"Wrong JPEG library version"],
    "zlib": [b"zlib version error", b"deflate 1.1.3", b"inflate 1.1.3",
             b"invalid block type", b"incorrect data check"],
    "libpng": [b"Invalid IHDR chunk", b"Missing PLTE before IDAT"],
    "STL": [b"_Rb_tree", b"_Tree<", b"_Lockit@std"],
    "CRT": [b"Microsoft (R) C/C++", b"MSVCRT", b"runtm.obj"],
}

UNKNOWN = {
    "MFC": [b"AfxWndProc", b"AfxGetApp", b"CWnd", b"CWinApp"],
    "DirectShow": [b"IGraphBuilder", b"CoCreateInstance", b"quartz"],
    "DirectSound": [b"DirectSoundCreate", b"IDirectSound"],
    "D3D8": [b"IDirect3DDevice8", b"Direct3DCreate8", b"d3d8.dll"],
    "Bink": [b"Bink", b"BINK", b"RAD Game Tools"],
    "Lua": [b"lua_", b"Lua 5."],
    "AngelScript": [b"AngelScript", b"asIScriptEngine"],
    "Vorbis": [b"vorbis", b"OggS"],
    "Miles": [b"Miles Sound", b"AIL_"],
    "PhysX": [b"PhysX", b"NxScene"],
    "JPEG2000": [b"jp2_", b"J2K"],
    "LZO": [b"LZO", b"lzo1x"],
    "bzip2": [b"bzip2", b"BZh"],
    "libtiff": [b"TIFF", b"LibTiff"],
    "Opus/Speex": [b"OpusHead", b"Speex"],
    "Boost": [b"boost::", b"1_3[0-9]@"],
    "OpenSSL": [b"OpenSSL", b"SSLeay"],
    "SQLite": [b"SQLite", b"sqlite3"],
    "PCRE": [b"PCRE", b"pcre_compile"],
    "FreeType": [b"FreeType", b"FT_Init"],
    "Ogg": [b"OggS"],
    "MPEG": [b"MPEG", b"mp3"],
    "WMA": [b"WMA", b"ASF "],
}


def scan(binpath: str):
    p = Path(binpath)
    if not p.exists():
        return None
    pe = pefile.PE(str(p), fast_load=True)
    base = pe.OPTIONAL_HEADER.ImageBase
    blobs = []
    for s in pe.sections:
        nm = s.Name.rstrip(b"\x00").decode()
        blobs.append((nm, base + s.VirtualAddress, s.get_data()))
    return pe, blobs


def main():
    for mod, path in BINS.items():
        r = scan(path)
        if r is None:
            print("\n### %s —— 文件不存在" % mod)
            continue
        pe, blobs = r
        print("\n" + "=" * 70)
        print("### %s  (0x%08X)" % (mod, pe.OPTIONAL_HEADER.ImageBase))

        print("  --- 已确认的七项 ---")
        for lib, pats in KNOWN.items():
            hits = []
            for nm, va, d in blobs:
                for pat in pats:
                    i = d.find(pat)
                    if i >= 0:
                        hits.append((nm, va + i, pat))
                        break
            if hits:
                print("    %-10s %d 处  首个@0x%08X (%s)" %
                      (lib, len(hits), hits[0][1], hits[0][0]))
            else:
                print("    %-10s ——" % lib)

        print("  --- 未验证的常见库 ---")
        found_any = False
        for lib, pats in UNKNOWN.items():
            hits = []
            for nm, va, d in blobs:
                for pat in pats:
                    i = d.find(pat)
                    if i >= 0:
                        hits.append((nm, va + i, pat))
                        break
            if hits:
                found_any = True
                print("    ★ %-14s %d 处  @0x%08X %r" %
                      (lib, len(hits), hits[0][1], hits[0][2]))
        if not found_any:
            print("    （无）")


if __name__ == "__main__":
    main()
