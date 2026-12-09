//! [`super::script_for_save`] 的两个外部依赖：容器里有没有这个脚本、`id.tbl` 能不能读。
//!
//! # 为什么单独一个模块
//!
//! 推导逻辑（`script_for_save.rs`）要能**在没有游戏数据的机器上**跑单测 ——
//! CI 上没有 `D:\ga`。但它的两条判据天然需要资源容器：
//!
//! 1. 「这个 `.scn` 在容器里存在吗」→ 第 7/8/9 章只有小节 0，不查就会打开失败
//! 2. 「`id.tbl` 里有没有这个剧本号」→ 剧本号 → 文件名的唯一权威来源
//!
//! 所以把这两件事收进本模块，推导逻辑只依赖这里暴露的两个函数。
//! 测试要替换它们时改这一处即可（现在用 `#[cfg(test)]` 重定向）。
//!
//! # 缓存的必要性
//!
//! `id.tbl` 有 76 KB、800 个段；`script_exists` 每次都要开容器 + 算 hash。
//! 读档是**一次性**操作（点一下槽位），但推导过程会连查 2~3 次，
//! 而容器打开本身要扫 42 个 `.pak` 的索引 —— 反复打开会让「点读档→进游戏」
//! 多出几百毫秒。所以两个查询都做进程级缓存。
//!
//! # 失败不致命
//!
//! 容器/表读不到时**不 panic**，`script_exists` 返回 `false`、
//! `load_scenario_table` 返回 `None`，推导逻辑自然走回退并**打印原因**。
//! 这正是原版的行为：资源不全时读档失败，而不是崩溃。

use std::sync::OnceLock;

use crate::modes::adv::scenario::ScenarioTable;

/// 进程级 `id.tbl` 缓存。
///
/// `None` = 试过但读不到（没有游戏数据）。用 `OnceLock` 而不是每次读：
/// 76 KB + 800 段解析不贵，但容器扫描贵。
fn scenario_table_cache() -> &'static Option<ScenarioTable> {
    static CACHE: OnceLock<Option<ScenarioTable>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let assets = crate::assets_source::Assets::open_default().ok()?;
        ScenarioTable::load(&assets).ok()
    })
}

/// 读 `id.tbl`（进程内只解析一次）。
///
/// 读不到返回 `None` —— 调用方（推导逻辑）会走回退并打印原因，**不 panic**。
pub(crate) fn load_scenario_table() -> Option<&'static ScenarioTable> {
    scenario_table_cache().as_ref()
}

/// 容器里是否存在这个脚本（`<名字>.scn`，大小写不敏感）。
///
/// # 为什么走 `Assets::contains(AssetKey::Hash)` 而不是 `read_hash`
///
/// 判存在性不需要解压 21 KB 的脚本正文。`AssetKey::Hash` 只看索引里有没有
/// 这个 hash，O(层数) 而不是 O(解压)。
///
/// # 为什么用 `nametable::filehash` 而不是别的哈希
///
/// 容器索引只存 32 位 hash，不存文件名。原版和我们的 `load_script_by_name`
/// 都用 `nametable::filehash`（`docs/04` §8）—— 这里必须与它**同一个函数**，
/// 否则「我算的 hash 有、他算的没有」会直接让精确落点失败。
pub(crate) fn script_exists(filename: &str) -> bool {
    let assets = match crate::assets_source::Assets::open_default() {
        Ok(a) => a,
        // 容器都打不开（没有游戏数据）：一律当「不存在」，推导走回退。
        Err(_) => return false,
    };
    // 名字统一带 `.scn` 后缀再算 hash（调用方有的传 `0120.scn`，有的传 `0120`）。
    let name = if filename.to_ascii_lowercase().ends_with(".scn") {
        filename.to_ascii_lowercase()
    } else {
        format!("{}.scn", filename.to_ascii_lowercase())
    };
    let hash = nametable::filehash(&name);
    assets.contains(&asset_source::AssetKey::Hash(hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 没有游戏数据时，两个函数都必须**优雅降级**而不是 panic。
    #[test]
    fn degrades_gracefully_without_game_data() {
        // 不假设一定没有数据（开发机上有），只断言「不 panic 且类型正确」。
        let _ = load_scenario_table();
        let _ = script_exists("0120.scn");
        let _ = script_exists("no_such_script_zzz.scn");
        let _ = script_exists("0120");
    }

    /// 有游戏数据时，真实脚本必须判为存在、假名字必须判为不存在。
    ///
    /// 无数据时**显式跳过**（打印理由），不假绿。
    #[test]
    fn detects_real_scripts_when_data_present() {
        let Some(table) = load_scenario_table() else {
            println!("跳过：读不到 id.tbl（无游戏数据）");
            return;
        };
        assert!(!table.is_empty(), "读到了 id.tbl 却不该是空表");

        // 主线每章的首脚本都必须存在 —— 这是回退链最后一环的立足点。
        for ch in 1u32..=10 {
            let name = format!("{ch:02}00.scn");
            assert!(script_exists(&name), "第 {ch} 章首脚本 {name} 应存在");
        }

        // 第 7/8/9 章只应有小节 0（这正是 `[1]` 推导要回退的原因）。
        for ch in [7u32, 8, 9] {
            let probe = format!("{ch:02}10.scn");
            assert!(
                !script_exists(&probe),
                "第 {ch} 章不该有 {probe}（若有了，回退判据要重写）"
            );
        }

        // 明显的假名字。
        assert!(!script_exists("zzzz_not_a_script.scn"));
    }

    /// `id.tbl` 必须能回答真实存档里出现过的剧本号（22/22 的那批）。
    #[test]
    fn id_table_resolves_real_scene_numbers() {
        let Some(table) = load_scenario_table() else {
            println!("跳过：读不到 id.tbl（无游戏数据）");
            return;
        };
        for no in [
            102u32, 300, 400, 500, 600, 700, 800, 900, 9304, 1100, 1003, 104, 106, 200, 241,
            348, 349, 446,
        ] {
            let code = format!("IDS{no:04}");
            let entry = table
                .by_code(&code)
                .unwrap_or_else(|| panic!("id.tbl 里应有剧本 {code}"));
            let filename = table
                .resolve_filename(entry, "")
                .unwrap_or_else(|| panic!("{code} 的文件名应能解析（非通配）"));
            assert!(
                script_exists(&filename),
                "{code} → {filename} 在容器里应存在"
            );
        }
    }
}
