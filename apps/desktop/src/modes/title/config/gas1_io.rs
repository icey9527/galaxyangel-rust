//! `GAS1` 设置档的真实读写：`save/ga00.sav` 的 `Z0` 容器 + `GAS1` 载荷。
//!
//! 编解码**全部**交给 `fmt-save`（[`fmt_save::Save::decode`] / [`fmt_save::Save::encode`]），
//! 本模块只负责「路径 / 原子写盘 / 失败信息」这三件 `fmt-save` 不该管的事。
//!
//! # 为什么写盘要先写 `.tmp` 再替换
//!
//! 原版 `WriteSaveSlot`（`0x0041B570`）就是「先写临时文件再替换」（`docs/97` §5.2）。
//! 道理很硬：设置/存档写到一半断电或进程被杀，玩家丢的是**全部**设置
//! （或者更糟 —— 一个 152 字节的半截文件，下次启动读出来的音量是随机的）。
//! `write` + `File::sync_all` + `rename` 保证「要么还是旧文件，要么是完整的新文件」。
//!
//! # 为什么失败返回 `String` 而不是自定义错误类型
//!
//! 本模块的错误只有两种去向：`eprintln!` 给玩家、`assert` 给测试。两者都要
//! 「一句话说清是哪个路径的什么问题」。自定义类型会多一层 `Display` 样板而不多一个信息。
//! 这也与 `audio::Library::open_default` 的约定一致（同一个 crate 里两种错误风格更糟）。
//!
//! # 文件名从哪来
//!
//! `ga_base.tbl` 的 `[BASE] SAVEDATA` = `save\ga%02d.sav`（`docs/52` §四），
//! 槽号 1 → `ga00.sav`。槽号 ↔ 文件名的换算在 `fmt-save` 里**只有一处**
//! （[`fmt_save::save_file_name`]），本模块直接调它，绝不自己减一。
//! 设置档**不是槽位**（固定 `ga00.sav`），文件名请用 [`fmt_save::settings_file_name`]。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use fmt_save::{Gas1, Save, SaveError};

/// 设置档的槽号（1-based）→ `ga00.sav`。
///
/// `docs/52` §四：`ga00.sav` 是**设置**档，`ga01..ga11` 是进度档。
/// 槽号从 1 开始（`wsprintfA(..., *(this+36) + 1)`），所以设置档是槽 **1**。
/// 写盘时用的临时文件后缀。
///
/// 与被写文件**同目录**（`rename` 不能跨卷），所以是「路径 + 后缀」而不是
/// 「临时目录里的随机名」。
const TMP_SUFFIX: &str = ".tmp";

/// 存档根目录（`save`，`docs/52` §四：`CreateDirectoryA` 建的就是它）。
///
/// 不在这里拼路径：直接问 `fmt-save`，因为 `SAVE_DIR` 是那个 crate 的事实。
pub(crate) fn save_dir() -> PathBuf {
    PathBuf::from(fmt_save::SAVE_DIR)
}

/// 默认设置档路径：`save/ga00.sav`（相对当前工作目录，与原版一致）。
///
/// 原版 `sub_41B2D0` 用相对路径打开 `save\ga%02d.sav`，
/// 所以这里也用相对路径 —— 用绝对路径会绑定开发者机器的目录结构。
pub(crate) fn default_settings_path() -> PathBuf {
    settings_path_in(Path::new("."))
}

/// 在给定根目录下的设置档路径（测试用：传临时目录）。
///
/// 拼法是 `root/save/ga00.sav` —— `save` 那一层来自 [`fmt_save::SAVE_DIR`]，
/// 文件名来自 [`fmt_save::settings_file_name`]，本函数不再重复任何一个。
pub(crate) fn settings_path_in(root: &Path) -> PathBuf {
    root.join(fmt_save::SAVE_DIR)
        .join(fmt_save::settings_file_name())
}

/// 读一个 `GAS1` 设置档。
///
/// 走完整的 `fmt-save` 链：`Z0` 解压 → 魔数分派 → `GAS1` 结构解析。
/// 读到的是**进度档**（`GAP0`）也报错 —— 那是「路径错了」的信号，
/// 悄悄当默认值处理会让玩家以为设置被重置了。
pub(crate) fn load_gas1(path: &Path) -> Result<Gas1, String> {
    let disk = fs::read(path).map_err(|e| format!("读 {} 失败：{e}", path.display()))?;
    match Save::decode(&disk) {
        Ok(Save::Settings(gas)) => Ok(gas),
        Ok(Save::Progress(_)) => Err(format!(
            "{} 是进度档（GAP0），不是设置档（GAS1）。设置档应当是槽 1 = ga00.sav",
            path.display()
        )),
        Err(e) => Err(format!("解析 {} 失败：{}", path.display(), describe(&e))),
    }
}

/// 文件不存在时返回出厂默认 [`Gas1::with_defaults`]，其它失败照常报错。
///
/// 「文件不存在」与「文件坏了」必须分开：前者是首次启动（正常），
/// 后者是数据损坏（要让玩家看见）。用 `load_gas1` 的错误串判断「是不是不存在」
/// 是不可靠的，所以这里先 `try_exists` 再看结果。
pub(crate) fn load_or_default(path: &Path) -> Result<Gas1, String> {
    match fs::metadata(path) {
        Ok(_) => load_gas1(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Gas1::with_defaults()),
        Err(e) => Err(format!("查 {} 失败：{e}", path.display())),
    }
}

/// 原子写一个 `GAS1` 设置档（自动建父目录 + `.tmp` 再替换）。
///
/// 编码用 [`Save::Settings(gas1.clone()).encode()`]：写出的是 `Z0` + stored deflate，
/// 长度与 CRC 都按真实载荷算（`fmt-save` 的 `z0::encode` 文档说明了取舍）。
pub(crate) fn save_gas1(path: &Path, gas1: &Gas1) -> Result<(), String> {
    let disk = Save::Settings(gas1.clone()).encode();
    write_atomic(path, &disk)
}

/// 把一段字节原子地写到 `path`。
///
/// 三步，缺一步都不算原子：
///
/// 1. 建父目录（首次启动时 `save/` 还不存在，这是 `sub_41B2D0` 的 `CreateDirectoryA`）；
/// 2. 写 `<path>.tmp` 并 `sync_all`（不 sync 的话 `rename` 之后内容可能还在页缓存里）；
/// 3. `rename` 覆盖目标（Windows 上 `std::fs::rename` 会覆盖已存在的文件）。
///
/// 失败时删掉半截 `.tmp`：留着它会让下一次失败更难判断（是这次写坏的，还是上次的）。
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("建目录 {} 失败：{e}", parent.display()))?;
        }
    }

    let tmp = tmp_path(path);
    let write_result = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    if let Err(e) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写 {} 失败：{e}", tmp.display()));
    }

    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("把 {} 替换成 {} 失败：{e}", tmp.display(), path.display())
    })
}

/// `<path>.tmp`（与被写文件同目录，保证 `rename` 不跨卷）。
pub(crate) fn tmp_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(TMP_SUFFIX);
    PathBuf::from(s)
}

/// 把 `SaveError` 压成一句人话（保留「哪一层坏了」这个信息）。
fn describe(e: &SaveError) -> String {
    match e {
        SaveError::Z0(_) => format!("压缩层（Z0）失败：{e}"),
        SaveError::Gas1(_) => format!("设置结构（GAS1）失败：{e}"),
        SaveError::Gap0(_) => format!("进度结构（GAP0）失败：{e}"),
        SaveError::UnknownMagic(m) => format!("载荷魔数未知 {m:02X?}：{e}"),
        SaveError::EmptyPayload => format!("载荷为空：{e}"),
        SaveError::LegacyGas0 => format!("旧格式 GAS0（本 crate 不实现）：{e}"),
    }
}
