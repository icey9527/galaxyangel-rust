//! **调试开关的唯一读取点。**
//!
//! # 为什么所有 `GA_*` 调试开关只能在这个文件里读
//!
//! 负责人原话：
//!
//! > 调试器的调试功能，记得专门写在一个文件里，方便以后撤销。
//! > 到时候我们是要发正式版的，不要带调试代码。
//!
//! 「以后撤销」要能**一次性、可验证**地做到，前提是调试代码有**边界**。
//! 所以本文件是调试开关的唯一边界：
//!
//! ```text
//!  业务代码（adv / title / sweep / audio …）
//!        │  只调 debug_hooks::shot_dir() 这类查询函数
//!        ▼
//!  debug_hooks.rs  ──feature = "debug-tools"──▶  真的 std::env::var(...)
//!                  ──feature 关闭────────────▶  恒 None / 默认值
//! ```
//!
//! 业务文件里**不再出现** `std::env::var("GA_…")`。这条规则由两个门禁守着：
//!
//! 1. `debug_hooks::invariant_tests::no_other_file_reads_debug_switch_env`
//!    —— 扫描 `apps/desktop/src`，发现别处读调试开关就红；
//! 2. `python tools/verify/check_third_direction.py --strict`
//!    —— 全仓（含 `crates/`）扫描开关名出现在非调试文件里就红。
//!
//! # 发正式版
//!
//! ```bash
//! cargo build --release -p desktop --no-default-features
//! ```
//!
//! 这个构建里本文件下面那个 `#[cfg(not(feature = "debug-tools"))] mod imp`
//! 生效：所有查询函数变成常量 `None` / `1` / `false`，编译器可以把整条
//! 调试路径 DCE 掉，二进制里查不到任何开关名（`docs/调试开关清单.md` 有实测方法）。
//!
//! # ⚠️ 哪些 `GA_*` **不是**调试开关，绝不要搬进来
//!
//! | 变量 | 定性 |
//! |---|---|
//! | `GA_DAT_DIR` | **部署路径**。原版等价物是安装目录。正式版必需。 |
//! | `GA_SAVE_DIR` | **存档目录覆盖**。原版等价物是安装目录下 `save\`。正式版必需。 |
//!
//! 这两个留在 `crates/fmt-hub`（`data_dir()` / `save_dir()`），**不进本文件、
//! 不受 `debug-tools` 门控**。把它们当调试开关关掉，正式版会找不到游戏数据。
//!
//! 另外 `GA_SYSSOUND` **不是环境变量** —— 它是 `ga_syssnd.idx` 里的 tbl 段名，
//! 只是恰好 `GA_` 开头。别碰。
//!
//! # 唯一不在本文件的调试开关：`GA_GFX_TRACE`
//!
//! 它在 `crates/rt-gfx` 里（窗口层自己读，依赖方向决定了 `rt-gfx` 不能反过来
//! 依赖 `apps/desktop`）。那边有一个对称的 [`crates/rt-gfx/src/debug_trace.rs`]，
//! 由 desktop 的 `debug-tools` feature 转发 `rt-gfx/debug-tools` 控制。

// ---------------------------------------------------------------------------
// 环境变量名：**唯一真相源**
// ---------------------------------------------------------------------------

// 业务文件里的日志/断言要提到开关名时，用这些常量拼，不要写字符串字面量。
//
// 原因不是洁癖：门禁 `check_third_direction.py` 按**字面量**判定「开关名是否
// 出现在非调试文件里」。写死字面量会把一条已收拢的日志误报成越界，
// 而为了消掉误报去删日志，等于让「排查时唯一线索」消失 —— 那是倒退。

/// 截图目录。见 [`shot_dir`]。
pub(crate) const SHOT_DIR_ENV: &str = "GA_SHOT_DIR";
/// 每 N 页截一张。见 [`shot_every`]。
pub(crate) const SHOT_EVERY_ENV: &str = "GA_SHOT_EVERY";
/// 待转储的 wav 名。见 [`dump_wav`]。
///
/// 只有 `#[ignore]` 的对拍测试提到它，所以非测试构建里没有使用者。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const DUMP_WAV_ENV: &str = "GA_DUMP_WAV";
/// 转储输出文件。见 [`dump_out`]。
///
/// 同上：只有 `#[ignore]` 的对拍测试提到它。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const DUMP_OUT_ENV: &str = "GA_DUMP_OUT";
/// 按钮命中诊断。见 [`btn_debug`]。
pub(crate) const BTN_DEBUG_ENV: &str = "GA_BTN_DEBUG";
/// sweep 的名字表路径。见 [`list_path`]。
pub(crate) const LIST_ENV: &str = "GA_LIST";

/// 本构建是否带调试能力（编译期常量，不是运行期开关）。
///
/// 给需要「按构建形态分叉」的地方用，例如日志措辞。**不要**用它去判
/// 「开关有没有开」—— 那要看各查询函数的返回值。
///
/// 目前只有防回归测试用（它要断言「本测试只在发布形态下有约束力」），
/// 所以非测试构建里没有使用者。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const ENABLED: bool = cfg!(feature = "debug-tools");

// ---------------------------------------------------------------------------
// 开发构建（默认）：真的读环境变量
// ---------------------------------------------------------------------------

#[cfg(feature = "debug-tools")]
mod imp {
    use std::path::PathBuf;

    use super::{BTN_DEBUG_ENV, DUMP_OUT_ENV, DUMP_WAV_ENV, LIST_ENV, SHOT_DIR_ENV, SHOT_EVERY_ENV};

    /// 诊断截图目录。未设或**空白**则返回 `None`（玩家路径零开销）。
    ///
    /// 空白也算未设：`GA_SHOT_DIR="   "` 是「清空但没删」的常见形态，
    /// 按未设处理，否则会往当前目录（空路径）里刷 PNG。
    ///
    /// 被 `adv` 与 `title` 共用，保证两个模式的开关语义完全一致。
    pub(crate) fn shot_dir() -> Option<PathBuf> {
        let dir = std::env::var(SHOT_DIR_ENV).ok()?;
        let trimmed = dir.trim();
        if trimmed.is_empty() {
            return None;
        }
        Some(PathBuf::from(trimmed))
    }

    /// 每显示 N 页存一张截图（`0` = 只在手动触发时存）。默认 `1`。
    ///
    /// 解析失败时**打印原因并降级为 1**，不静默也不整块关闭：
    /// 一个写错的 `GA_SHOT_EVERY` 会让「怎么一张图都没有」变成查不出的问题。
    ///
    /// # 调用顺序有约束
    ///
    /// 调用方必须**先**确认 [`shot_dir`] 非 `None` 再调本函数 —— 否则没开
    /// 截图却因为一个无关的坏值打印告警。
    pub(crate) fn shot_every() -> u32 {
        match std::env::var(SHOT_EVERY_ENV) {
            Ok(raw) => match raw.trim().parse::<u32>() {
                Ok(n) => n,
                Err(_) => {
                    println!("  [截图] {}={raw:?} 不是数字，改用默认 1", SHOT_EVERY_ENV);
                    1
                }
            },
            Err(_) => 1,
        }
    }

    /// 音频对拍要转储的 wav 资源名（`#[ignore]` 手工工具用）。
    ///
    /// 唯一使用者是 `audio/adv_audio.rs` 里 `#[ignore]` 的
    /// `dump_decoded_for_reference`，所以非测试构建里是死代码 —— 那是**预期**
    /// 的（见 `imp` 的文档：保留桩是为了让业务代码不用 `cfg`）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn dump_wav() -> Option<String> {
        std::env::var(DUMP_WAV_ENV).ok()
    }

    /// 音频对拍转储的输出路径（`#[ignore]` 手工工具用）。
    ///
    /// 同上：唯一使用者是 `#[ignore]` 测试。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn dump_out() -> Option<String> {
        std::env::var(DUMP_OUT_ENV).ok()
    }

    /// 按钮命中诊断（`adv`）；`true` 时打印可点矩形与未命中原因。
    pub(crate) fn btn_debug() -> bool {
        std::env::var_os(BTN_DEBUG_ENV).is_some()
    }

    /// `sweep` 用的名字表路径覆盖。
    ///
    /// 名字表是 Xbox 版附带的 `list.txt` / `list.hash`（见 `docs/04` §8.2），
    /// 不在仓库里，所以要能在别的机器上用环境变量指过去。
    pub(crate) fn list_path() -> Option<PathBuf> {
        std::env::var_os(LIST_ENV).map(PathBuf::from)
    }
}

// ---------------------------------------------------------------------------
// 发布构建（--no-default-features）：开关整块不存在
// ---------------------------------------------------------------------------

/// 发布构建的桩：**一行都不读环境变量**，返回值全是常量。
///
/// # 为什么保留同名函数而不是把调用点也 `cfg` 掉
///
/// 调用点（`adv` / `title` 的截图分支、`sweep` 的名字表、`audio` 的对拍工具）
/// 是**业务代码**。为了删调试能力去改业务代码的 `cfg`，等于让「撤掉调试」
/// 变成一次大规模重构 —— 那正好违背负责人「方便以后撤销」的要求。
///
/// 保留桩函数后，撤销动作就是**这一个文件**：删掉上面的 `imp`、让这里
/// 顶上，业务代码一行都不用动。而且返回值是常量，LLVM 能顺着把整条
/// 调试路径 DCE 掉，所以「保留桩」不会让正式版多留代码。
#[cfg(not(feature = "debug-tools"))]
mod imp {
    use std::path::PathBuf;

    /// 发布构建：恒 `None`（截图能力不存在）。
    pub(crate) fn shot_dir() -> Option<PathBuf> {
        None
    }

    /// 发布构建：恒 `1`（截图能力不存在，值无意义，只是保持签名）。
    pub(crate) fn shot_every() -> u32 {
        1
    }

    /// 发布构建：恒 `None`。
    pub(crate) fn dump_wav() -> Option<String> {
        None
    }

    /// 发布构建：恒 `None`。
    pub(crate) fn dump_out() -> Option<String> {
        None
    }

    /// 发布构建：恒 `false`。
    pub(crate) fn btn_debug() -> bool {
        false
    }

    /// 发布构建：恒 `None`。
    pub(crate) fn list_path() -> Option<PathBuf> {
        None
    }
}

// 一条 `use` 把两套实现统一成一个接口 —— 调用点因此完全不知道 feature 的存在。
//
// `dump_*` 只在 `#[ignore]` 的对拍测试里有使用者，`list_path` 只在 sweep
// （本身被 `debug-tools` 门控）里有使用者。所以非测试构建里它们没有外部调用者，
// 报 unused import 是**预期状态**，不是腐烂 —— 保留桩正是为了让业务代码
// 不必跟着 `cfg`（见 `imp` 的文档）。
#[cfg_attr(not(test), allow(unused_imports))]
pub(crate) use imp::{btn_debug, dump_out, dump_wav, list_path, shot_dir, shot_every};

/// 测试期间串行化**读写进程级调试开关环境变量**的锁。
///
/// `cargo test` 默认多线程共享同一进程，而环境变量是进程级的：
/// 两个测试各自 `set_var` / `remove_var` 会互相踩，产出的红是**假红**
/// （最气人的那种 —— 单跑必过，全跑随机挂）。
///
/// 放在本文件而不是各测试里：锁必须**所有**动调试开关的测试共用同一把，
/// 各模块各持一把等于没锁。
#[cfg(test)]
pub(crate) static SHOT_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod invariant_tests {
    //! 守「调试开关只有一个家」这条规则的**机械门禁**（Rust 侧）。
    //!
    //! 与 `tools/verify/check_third_direction.py` 分工：
    //!
    //! | 门禁 | 强项 | 弱项 |
    //! |---|---|---|
    //! | 本模块 | `cargo test` 里就能跑，改坏当场红 | 只看 `apps/desktop/src` |
    //! | python 门禁 | 覆盖整个仓（含 `crates/`） | 要人记得跑 |
    //!
    //! 两条都要有：能自动跑的覆盖窄，覆盖全的要人记得跑。

    use std::path::{Path, PathBuf};

    /// 所有调试开关的环境变量名（新增开关时必须同步这里 —— 忘了就会被
    /// 下面两条测试之一抓住）。
    const SWITCH_NAMES: &[&str] = &[
        "GA_SHOT_DIR",
        "GA_SHOT_EVERY",
        "GA_DUMP_WAV",
        "GA_DUMP_OUT",
        "GA_BTN_DEBUG",
        "GA_LIST",
    ];

    fn src_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// **铁律**：除了本文件，`apps/desktop/src` 里任何文件都不许读调试开关。
    ///
    /// # 判据为什么是「读」而不是「出现」
    ///
    /// 测试里 `std::env::set_var(GA_SHOT_DIR, …)` 是**合法**的（要造开关场景），
    /// 而日志里提到开关名也是好事（排查线索）。所以这里只抓真正的读取：
    /// 同一行里既有 `env::var` / `var_os`，又有开关名。
    ///
    /// 字面量完全不出现在业务文件里是**更强**的一条，由 python 门禁
    /// （`check_third_direction.py`）负责；那边是按字面量判的。
    #[test]
    fn no_other_file_reads_debug_switch_env() {
        let mut files = Vec::new();
        rs_files(&src_root(), &mut files);
        assert!(!files.is_empty(), "扫不到源码文件，说明路径推断错了");

        let me = std::fs::canonicalize(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src/debug_hooks.rs"),
        )
        .expect("本文件必须存在");

        let mut offenders = Vec::new();
        for f in files {
            if std::fs::canonicalize(&f).ok().as_deref() == Some(me.as_path()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&f) else {
                continue;
            };
            for (i, line) in text.lines().enumerate() {
                let s = line.trim();
                // 行注释里的说明不算读取（`//` 开头，以及 `///` / `//!`）
                if s.starts_with("//") {
                    continue;
                }
                let reads_env = s.contains("env::var(") || s.contains("var_os(");
                if !reads_env {
                    continue;
                }
                if let Some(name) = SWITCH_NAMES.iter().find(|n| s.contains(**n)) {
                    offenders.push(format!(
                        "{}:{}  {name}  ← {}",
                        f.display(),
                        i + 1,
                        s
                    ));
                }
            }
        }

        assert!(
            offenders.is_empty(),
            "以下位置在 `debug_hooks.rs` 之外直接读调试开关：\n  {}\n\n\
             调试开关必须收拢到 `apps/desktop/src/debug_hooks.rs` ——\n\
             否则 `--no-default-features` 的正式构建里它们仍然会被读，\n\
             「发正式版不带调试代码」就只是一句口号。",
            offenders.join("\n  ")
        );
    }

    /// 开关名常量与上面的扫描清单必须一致 —— 防止「加了个新开关但忘了登记」。
    ///
    /// 漏登记的开关**不会**被上一条测试抓住（它不在 `SWITCH_NAMES` 里），
    /// 所以单独钉一条：本文件的常量集合 = 扫描清单。
    #[test]
    fn every_switch_name_is_registered_for_the_scan() {
        let declared = [
            super::SHOT_DIR_ENV,
            super::SHOT_EVERY_ENV,
            super::DUMP_WAV_ENV,
            super::DUMP_OUT_ENV,
            super::BTN_DEBUG_ENV,
            super::LIST_ENV,
        ];
        for n in declared {
            assert!(
                SWITCH_NAMES.contains(&n),
                "{n} 是 debug_hooks 的开关常量，但没进 SWITCH_NAMES ——\n\
                 上一条防越界测试会漏掉它。"
            );
        }
        for n in SWITCH_NAMES {
            assert!(
                declared.contains(n),
                "SWITCH_NAMES 里的 {n} 没有对应的常量 —— 名单与实现已脱节。"
            );
        }
    }

    /// **发布构建的防回归断言**（只在 `--no-default-features` 下编译运行）。
    ///
    /// 这是本任务第 4 项要求的测试：即使把开关全设上，所有钩子也必须返回
    /// `None` / 默认值 —— 证明「关掉 feature 后调试入口真的不存在」，
    /// 而不是「文件还在，只是没人调用」。
    ///
    /// 跑法：
    /// ```bash
    /// cargo test -p desktop --bin desktop --no-default-features
    /// ```
    #[cfg(not(feature = "debug-tools"))]
    #[test]
    fn release_build_hooks_are_all_inert() {
        let _guard = super::SHOT_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        // 把所有开关都设成**最容易被误读成"开启"**的值
        for (k, v) in [
            (super::SHOT_DIR_ENV, "target/should_not_be_used"),
            (super::SHOT_EVERY_ENV, "1"),
            (super::DUMP_WAV_ENV, "gae01002.wav"),
            (super::DUMP_OUT_ENV, "target/should_not_be_used.pcm"),
            (super::BTN_DEBUG_ENV, "1"),
            (super::LIST_ENV, "target/should_not_be_used.list"),
        ] {
            std::env::set_var(k, v);
        }

        assert!(!super::ENABLED, "本测试只在关闭 debug-tools 时有意义");
        assert_eq!(
            super::shot_dir(),
            None,
            "正式构建里 {} 存在也必须被**完全忽略**（截图是调试能力）",
            super::SHOT_DIR_ENV
        );
        assert_eq!(
            super::shot_every(),
            1,
            "正式构建里 {} 的存在不能让 `every` 变成别的值",
            super::SHOT_EVERY_ENV
        );
        assert_eq!(super::dump_wav(), None, "正式构建不提供音频转储");
        assert_eq!(super::dump_out(), None, "正式构建不提供音频转储");
        assert!(
            !super::btn_debug(),
            "正式构建里 {} 不能让按钮诊断打开（玩家会看到满屏调试输出）",
            super::BTN_DEBUG_ENV
        );
        assert_eq!(super::list_path(), None, "正式构建不提供名字表覆盖");

        // 还原现场
        for k in [
            super::SHOT_DIR_ENV,
            super::SHOT_EVERY_ENV,
            super::DUMP_WAV_ENV,
            super::DUMP_OUT_ENV,
            super::BTN_DEBUG_ENV,
            super::LIST_ENV,
        ] {
            std::env::remove_var(k);
        }
    }
}
