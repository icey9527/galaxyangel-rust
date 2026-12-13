#!/bin/sh
# Git Credential Manager 的**无空格路径包装**。
#
# # 为什么需要这个
#
# 这台机器上 `~/.gitconfig` 里是 `credential.helper = manager`，但 git 在我们的
# Bash 环境里解析不到它：
#
#     $ git push
#     git: 'credential-manager' is not a git command. See 'git --help'.
#     fatal: could not read Username for 'https://github.com'
#
# 而真正的 exe 在 `C:\Program Files\Git\mingw64\bin\git-credential-manager.exe` ——
# 路径里**有空格**，直接塞进 `credential.helper` 会被 git 当 shell 命令拆开：
#
#     git -c credential.helper="/c/Program Files/.../git-credential-manager.exe"
#     /c/Program Files/...: line 1: /c/Program: No such file or directory
#
# 所以包一层无空格的脚本，再用 `!` 前缀让 git 按 shell 命令执行它：
#
#     git config --global credential.helper '!D:/ga_remake/tools/gcm.sh'
#
# 装好之后 `git push` 直接可用，且凭据由 GCM 的凭据管理器保管
# （用户名 icey9527，token 存在 Windows 凭据库）。
exec "/c/Program Files/Git/mingw64/bin/git-credential-manager.exe" "$@"
