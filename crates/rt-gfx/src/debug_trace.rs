//! **`rt-gfx` 的调试开关唯一读取点**（与 `apps/desktop/src/debug_hooks.rs` 对称）。
//!
//! # 为什么这里还有第二个文件
//!
//! 负责人的要求是「调试功能专门写在一个文件里」。本项目里调试开关的主体在
//! `apps/desktop/src/debug_hooks.rs`，但 `GA_GFX_TRACE` **不能**搬过去：
//!
//! ```text
//! apps/desktop ──依赖──▶ rt-gfx     （方向固定，加反向依赖会成环）
//! ```
//!
//! 它读的是「逻辑 → 表面」视口变换，那个变换只存在于 `rt-gfx` 内部
//! （[`crate::renderer::ViewTransform`]）。把它暴露给上层去读，等于为了
//! 迁一个开关而把内部结构变成公开 API —— 代价远大于收益。
//!
//! 所以规则改成「**每个 crate 最多一个调试开关文件**」，而不是「全仓只有一个文件」：
//!
//! | crate | 调试开关文件 |
//! |---|---|
//! | `desktop` | `src/debug_hooks.rs` |
//! | `rt-gfx` | `src/debug_trace.rs`（本文件） |
//! | 其余 crate | **没有，也不许有** |
//!
//! 撤销调试能力时删这两个文件即可，业务代码一行不用动。
//!
//! # feature 传递
//!
//! `desktop` 的 `debug-tools` 会转发 `rt-gfx/debug-tools`：这样**一个开关**
//! 控制全仓调试形态，不需要发版时记得分别关两处。
//!
//! ```toml
//! # apps/desktop/Cargo.toml
//! debug-tools = ["rt-gfx/debug-tools"]
//! ```
//!
//! `rt-gfx` 自己**没有** `default = ["debug-tools"]`：作为库，默认应该是干净的，
//! 要不要调试能力由应用层决定。

/// 视口跟踪开关的环境变量名（唯一真相源）。
///
/// 上层要提这个名字时用本常量，不要写字面量 —— 门禁按字面量判定越界。
pub const TRACE_ENV: &str = "GA_GFX_TRACE";

/// `GA_GFX_TRACE=1` 时返回 `true`；发布构建恒 `false`。
#[cfg(feature = "debug-tools")]
pub fn gfx_trace() -> bool {
    std::env::var_os(TRACE_ENV).is_some()
}

/// 发布构建：恒 `false`，且**不读环境变量**。
///
/// 返回常量 ⇒ 调用方 `if gfx_trace() { … }` 里的整块被 LLVM DCE 掉，
/// 正式版二进制里既没有开关名、也没有那段格式化代码。
#[cfg(not(feature = "debug-tools"))]
pub fn gfx_trace() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 本构建的开关形态必须与 feature 一致 —— 防止有人把桩函数抄错。
    #[test]
    fn trace_switch_matches_build_shape() {
        if cfg!(feature = "debug-tools") {
            // 开发构建：不设变量时必须是关的（玩家路径零输出）
            let saved = std::env::var_os(TRACE_ENV);
            std::env::remove_var(TRACE_ENV);
            assert!(
                !gfx_trace(),
                "开发构建里没设 {TRACE_ENV} 时不该开启跟踪（会往 stderr 刷屏）"
            );
            if let Some(v) = saved {
                std::env::set_var(TRACE_ENV, v);
            }
        } else {
            // 发布构建：设了也不认
            std::env::set_var(TRACE_ENV, "1");
            assert!(
                !gfx_trace(),
                "发布构建必须完全忽略 {TRACE_ENV}（正式版不带图形跟踪）"
            );
            std::env::remove_var(TRACE_ENV);
        }
    }
}
