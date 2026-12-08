# tools/remap — 全盘建档工具链

只读扫描器。为《银河天使》**6 个**原版二进制建立可检索的函数总索引，
产物供 Stage 1（分批命名）与 Stage 2（Rust 核销）使用。

## 红线

- **只读**：不修改任何 `.rs` / `*.c` / 二进制。
- 唯一写盘位置：`docs/re_map/`。
- 不修改 `reverse/ida_pseudo/*.c`（行号索引依赖它）。

## 命令

```powershell
# 1) 导出 IDA 全量事实（约 8 分钟，6 个二进制）
$env:IDADIR='D:\idapro91'
F:\python311\python.exe tools/remap/dump_ida.py            # 全部
F:\python311\python.exe tools/remap/dump_ida.py IksSnd     # 单个

# 2) 生成索引（约 1 分钟）
python tools/remap/build.py
python tools/remap/build.py --module IksApp --no-write --print 20   # 调试
```

## 模块

| 模块 | 二进制 | 说明 |
|---|---|---|
| `IksBase` | `D:\ga\IksBase.dll` | 内存池/容器/Z0 压缩 |
| `IksApp` | `D:\ga\IksApp.dll` | 主消息泵/窗口生命周期 |
| `IksSnd` | `D:\ga\IksSnd.dll` | DirectSound/音量曲线 |
| `Iks2DGrp` | `D:\ga\Iks2DGrp.dll` | 2D 图形引擎 |
| `Iks3DGrp` | `D:\ga\Iks3DGrp.dll` | **3D/Battle/SLG**（此前遗漏，无 index.json） |
| `GA_chs_window` | `D:\ga\GA_chs_window.exe` | 主程序 |

## 产物

| 文件 | 内容 |
|---|---|
| `docs/re_map/00-raw_inventory/functions.master.json` | 机器检索主索引（唯一真相源） |
| `docs/re_map/00-raw_inventory/_ida_facts.json` | IDA 原始导出，可复现 |
| `docs/re_map/00-raw_inventory/<模块>.md` | 人读清单 |
| `docs/re_map/00-raw_inventory/STATS.md` | 全盘统计 |
| `docs/re_map/VTABLES.md` | 虚表槽位表 |

## 数据源优先级（关键）

1. **`_ida_facts.json`** —— IDA 9.1 idalib 导出，**权威**
   - 函数边界（含 thunk 识别）
   - **FLIRT 库函数标志 `is_lib`（CRT 判定黄金标准）**
   - 调用者/被调者（遍历函数体内每条指令，含间接调用）
   - 字符串表、导入表
2. `reverse/ida_pseudo/*.index.json` —— 伪 C 行号（实测 0 错）
3. `reverse/ida_asm/*.asm` —— 归档证据 + `Iks3DGrp` 的边界来源
4. capstone —— 只用于「找函数引用了哪个字符串地址」，解码查 IDA 串表

**不要用 `target/ida_index/*.json` 的 `calls[]`**：它是去重后的目标集合，
比实际 call 指令少 27–30%，且完全不含间接调用。

## 分类口径

| kind | 含义 | 处理 |
|---|---|---|
| `business` | 真实业务函数 | **Stage 1 待命名** |
| `library` | FLIRT 识别的库/CRT 代码 | 跳过（Q4） |
| `thunk` | 纯跳板/空壳 | 跳过 |

**Q4 安全兜底**：引用游戏资源字符串（`.rat/.tbl/.t32/.wav/.scn/.pak/.tan/.tbm`）
或处于虚表槽位的函数，**即使被 FLIRT 判为库函数也强制归 business**。

## 已知坑

见 `docs/RE-工具链经验-IDA与Ghidra无头实战.md`。要点：

- **Python 必须 3.11**（3.14 会让 idalib 访问冲突崩溃）
- `IDADIR` 必须显式设置
- 同一 `.i64` 不能被两个进程同时打开（`rc=4`）
- idalib MCP 必须监听 **13337** 端口
