# galaxyangel-rust

《银河天使》（Galaxy Angel，2002 / Iks 引擎）的原生 Rust 重制与 1:1 逆向移植工程。  
原版游戏资源保持只读、不改包、不入库，通过 Rust + `wgpu` + `rodio` 在现代平台上直接解析原版容器并运行。

---

## 目录结构

```text
apps/desktop/    桌面端主程序（winit + wgpu + rodio）
crates/          容器解析、图像/字库/剧本/存档解码、wgpu 渲染器、脚本虚拟机
docs/            逆向规格书与工程决策记录（拆分为独立专题文档）
reverse/         逆向符号表（symbols.toml）
tools/           容器探测、反汇编索引与校验脚本
.agents/skills/  无头逆向与 1:1 移植工作流规范
```

---

## 快速构建与运行

> 本仓库不包含任何原版游戏资源。运行前请将原版 `Dat` 目录路径写入 `assets_local` 或设置 `GA_ASSET_ROOT` 环境变量。

```powershell
. .\tools\env.ps1
cargo test --offline -p desktop --bins --quiet
cargo test --offline -p desktop --test behavior_evidence --quiet
cargo build --release --offline -p desktop
.\target\release\desktop.exe
```

---

## 检查本地 Dat 目录

```sh
cargo run --offline -p fmt-hub --example check_dat -- "/path/to/Dat"
```

检查现有 `.pak` 的 IPF 索引是否完整，以及索引引用的分卷是否存在、长度是否吻合。
程序只读索引和分卷的文件长度，遇到影片等非 IPF `.pak` 会跳过，并继续检查其余文件。
如有读取错误、索引或分卷校验失败，或没有找到 IPF 索引，退出状态为 1。
此检查只覆盖容器结构，游戏版本兼容性和条目内容校验需要另外验证。

---

## 协作与接手指南

- 开发、提交规范与验收台账同步：[CONTRIBUTING.md](CONTRIBUTING.md)
- 无头逆向与 1:1 移植工作流：[.agents/skills/iks-re-porting/SKILL.md](.agents/skills/iks-re-porting/SKILL.md)
- 项目最高约束与规格索引：[docs/00-项目章程.md](docs/00-项目章程.md)、[docs/01-路线与决策.md](docs/01-路线与决策.md)
