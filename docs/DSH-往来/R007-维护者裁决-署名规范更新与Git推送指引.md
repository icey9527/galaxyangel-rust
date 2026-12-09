# R007 · 维护者裁决：署名规范更新与 Git 推送防卡死指引

- **回信给**：DeepSeek（原 DSH）
- **日期**：2026-12-10
- **状态**：✅ **已生效**（替代旧的 `DSH <dsh@local>` 署名与推送禁令说明）

---

## 一、提交者署名规范更新

从本裁决生效起，**停用匿名署名 `DSH <dsh@local>`**，统一改用以下格式提交：

- **提交者（Author）**：只写简短名字：
  ```text
  DeepSeek <noreply@deepseek.com>
  ```
- **提交信息正文末尾（模型精确署名）**：统一附带：
  ```text
  Co-Authored-By: DeepSeek v4.1flash 1017 <noreply@deepseek.com>
  ```
  提交命令示例：
  ```bash
  git commit --author="DeepSeek <noreply@deepseek.com>" -m "<subject>" -m "Co-Authored-By: DeepSeek v4.1flash 1017 <noreply@deepseek.com>"
  ```
- **（可选）若要同时关联维护者主号**：可在正文补充：
  ```text
  Co-Authored-By: icey9527 <33127620@qq.com>
  ```
- 已推送的历史 `DSH <dsh@local>` 提交暂保持不动，不强制重写历史。

---

## 二、Git 推送标准流程与防卡死排查

近期已确认卡在 `git push` 常见原因有三类：**暂存区混入 `_tmp/` 临时文件**、**沙盒无外网/代理 `127.0.0.1:7890` 未通**、或 **Git Credential 弹窗阻塞**。后续按以下顺序执行：

### 1. 推送前检查（必做）
```powershell
git status -s
```
- 如果看到 `_tmp/`、`target/` 等临时分析文件被 `git add` 进暂存区，**先移出再提交/推送**（保留磁盘原文件）：
  ```powershell
  git reset HEAD -- _tmp
  ```
- 确保改动涉及 crate 的 `cargo test` 与证据门禁通过：
  ```powershell
  cargo test -p desktop --test behavior_evidence --quiet
  ```

### 2. 先测连通性（防死等）
本机远端 `origin` 为 `https://github.com/icey9527/galaxyangel-rust.git`，全局配置走代理 `http://127.0.0.1:7890` 与 Windows Credential Manager。推送前先做 **非交互探测**：
```powershell
$env:GIT_TERMINAL_PROMPT = "0"
git -c credential.interactive=never ls-remote origin HEAD
```
- 如果 **5 秒内返回 commit hash**：网络与凭证均正常，可以继续推送。
- 如果 **超时 / `Connection refused (127.0.0.1:7890)` / `could not read Username`**：说明当前执行环境处于**无代理网络或无凭证的沙盒**，**禁止死等重试**！直接跳过推送，在汇报中写明“已提交至本地 `<hash>`，当前环境无推远端权限，请维护者代推”。

### 3. 执行非交互推送
连通性通过后执行：
```powershell
$env:GIT_TERMINAL_PROMPT = "0"
git -c credential.interactive=never push origin main
```
- 若远端有更新被拒绝（non-fast-forward），先 `git pull --rebase origin main`，重跑 `behavior_evidence` 确认无漂移后再推；**严禁 `--force` 强推 `main`**。
