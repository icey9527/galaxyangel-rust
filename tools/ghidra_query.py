#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""Ghidra 无头模式查询（只读）。

# 为什么需要

本地 `reverse/ida_asm/*.asm` 是 IDA 导出的静态快照；`reverse/ida_pseudo/*.c` 同理。
**Ghidra 是第二意见**：反编译器实现与 Hex-Rays 不同，能暴露另一路看不到的东西
（尤其是：Ghidra 会自动识别 thunk / 库函数 / 结构体字段访问）。

# 前置

- Ghidra 12.2 在 `D:\\ghidra_12.2_PUBLIC`
- **JDK 21+**：`C:\\Program Files\\Microsoft\\jdk-25.0.2.10-hotspot`
- 首次使用要先导入二进制建项目（见 `--init`）

# 用法

```bash
# 一次性建项目（每个二进制一次，约 18-60 秒）
python tools/ghidra_query.py init --binary D:/ga/IksSnd.dll

# 反编译函数
python tools/ghidra_query.py dec --prog IksSnd.dll --addr 0x62041000

# 反汇编
python tools/ghidra_query.py dis --prog IksSnd.dll --addr 0x62041000 --count 60

# 读数据表
python tools/ghidra_query.py data --prog IksSnd.dll --addr 0x620561F0 --count 20

# 谁引用这个地址
python tools/ghidra_query.py xrefs --prog IksSnd.dll --addr 0x620561F0
```
"""

import argparse
import os
import re
import subprocess
import sys

GHIDRA = r"D:\ghidra_12.2_PUBLIC"
JDK = r"C:\Program Files\Microsoft\jdk-25.0.2.10-hotspot"
PROJ_DIR = r"D:\ga_work_ghidra"
PROJ_NAME = "GAproj"
SCRIPT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ghidra_scripts")


def env():
    e = os.environ.copy()
    e["JAVA_HOME"] = JDK
    e["GHIDRA_HOME"] = GHIDRA
    return e


def run_headless(extra, timeout=1200):
    cmd = [os.path.join(GHIDRA, "support", "analyzeHeadless.bat"),
           PROJ_DIR, PROJ_NAME] + extra
    p = subprocess.run(cmd, capture_output=True, text=True, env=env(),
                       timeout=timeout, errors="replace")
    return p


def strip_log(text):
    """只留 '### ' 开头的行，去掉 Ghidra 的日志噪声。"""
    out = []
    for ln in text.splitlines():
        i = ln.find("### ")
        if i >= 0:
            out.append(ln[i + 4:])
    return "\n".join(out)


def cmd_init(a):
    os.makedirs(PROJ_DIR, exist_ok=True)
    binary = a.binary.replace("\\", "/")
    print(f"导入 {binary} 到 {PROJ_DIR}/{PROJ_NAME} ...")
    p = run_headless(["-import", binary, "-overwrite"], timeout=3600)
    ok = "Import succeeded" in p.stdout or "Import succeeded" in p.stderr
    tail = (p.stdout or "")[-1500:] + (p.stderr or "")[-1500:]
    print("成功" if ok else "失败")
    if not ok:
        print(tail)
    return 0 if ok else 1


def cmd_query(a):
    prog = a.prog
    count = str(a.count) if a.count else ""
    args = [f"-process", prog, "-noanalysis",
            "-postScript", "ghidra_query.java", a.addr, a.mode]
    if count:
        args.append(count)
    args.append("-scriptPath")
    args.append(SCRIPT_DIR)

    p = run_headless(args)
    body = strip_log((p.stdout or "") + "\n" + (p.stderr or ""))
    if not body.strip():
        print("（无输出；原始日志尾部如下）")
        print(((p.stdout or "") + (p.stderr or ""))[-2000:])
        return 1
    print(body)
    return 0


def main():
    ap = argparse.ArgumentParser(description="Ghidra 无头查询（只读）")
    sub = ap.add_subparsers(dest="cmd", required=True)

    pi = sub.add_parser("init")
    pi.add_argument("--binary", required=True)
    pi.set_defaults(func=cmd_init)

    pq = sub.add_parser("dec", aliases=["dis", "data", "xrefs", "vtable"])
    pq.add_argument("--prog", required=True, help="项目内的程序名，如 IksSnd.dll")
    pq.add_argument("--addr", required=True, help="地址，如 0x62041000")
    pq.add_argument("--count", type=int, default=0)
    pq.set_defaults(func=cmd_query)

    a = ap.parse_args()
    a.mode = a.cmd
    return a.func(a)


if __name__ == "__main__":
    sys.exit(main())
