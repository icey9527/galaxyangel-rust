import re
ASM = r"D:\ga_remake\reverse\ida_asm\GA_chs_window.exe.asm"

FUNC_RE = re.compile(r"^; === (\S+) \(0x([0-9A-Fa-f]+)\.\.0x([0-9A-Fa-f]+), (\d+) B")

_blocks = None
_order = None


def load():
    global _blocks, _order
    if _blocks is not None:
        return
    _blocks = {}
    _order = []
    cur = None
    buf = []
    for line in open(ASM, encoding="utf-8", errors="replace"):
        m = FUNC_RE.match(line)
        if m:
            if cur:
                _blocks[cur] = buf
            cur = int(m.group(2), 16)
            _order.append(cur)
            buf = [(cur, m.group(1), line.rstrip())]
            continue
        if cur is not None:
            buf.append(line.rstrip())
    if cur:
        _blocks[cur] = buf


def show(name, n=40):
    load()
    for ea in _order:
        if _blocks[ea][0][1] == name:
            for l in _blocks[ea][1:n]:
                print(l)
            print(f"... total {len(_blocks[ea])-1} lines")
            return
    print("not found", name)
