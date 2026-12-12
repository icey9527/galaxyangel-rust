//! ADV 运行期设置快照（从 `GAS1` / `GameData+0x00..+0x34` 同步）。
//!
//! 依据：
//! - `0x004055D0` (`ApplyConfig`)：将 `GAS1` 的前 `0x38` 字节写入 `[app+0x308]`（`GameData`）。
//! - `0x004D39F8` / `sub_424970` 内偏移 `0x00424DC6..0x00424DDE`：`+0x04` 自动播页翻页延时表
//!   （按钮 `13→2(2500ms), 14→1(1500ms), 15→0(300ms)`）。
//!   注意：`sub_424970` 开头（`GA_chs_window.c:28280-28295`）另有一套 `+0x00`（`v25[0]`）延时表
//!   （`1→1500ms, 2→4000ms, else→0ms`，用于 `case 1` 装行/首屏延时）；两套表字段不同，
//!   本模块 [`AutoSpeed::delay_ms`] 仅对应 `+0x04` 表，`+0x00` 表暂未建模。
//! - `0x0040D530` / `0x004112CE`：`+0x08` 画面/过场特效开关（按钮 `16→0, 17→1`）。
//! - `0x0040D550` / `0x00403D55`：`+0x0C` 纹理位深（按钮 `18→16, 19→32`）。
//! - `0x0040D5E0` / `0x00416A96`：`+0x10` 3D 精细度（按钮 `20→2, 21→1, 22→0`，缓存至 `[ebx+0x3A18]`）。

/// 自动播页翻页等待速度档位（`docs/95` §3.2：`[GameData+0x04]`）。
///
/// 原版 `0x00424DC6..0x00424DDE` 映射与 Config 表 `0x004D39F8`：
/// * `0`（按钮 15）→ `300 ms`（`Fast`）
/// * `1`（按钮 14，默认）→ `1500 ms`（`Normal`）
/// * `2`（按钮 13）→ `2500 ms`（`Slow`）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AutoSpeed {
    Fast,
    #[default]
    Normal,
    Slow,
}

impl AutoSpeed {
    /// 从 `GasSettings.unknown_00[1]`（`+0x04`，表 `0x004D39F8`）还原速度档位。
    pub(crate) const fn from_config(raw: u32) -> Self {
        match raw {
            0 => Self::Fast,
            1 => Self::Normal,
            2 => Self::Slow,
            // `sub_424970` (`GA_chs_window.c:28416-28427`): `1 -> 1500, 2 -> 2500, else -> 300`
            _ => Self::Fast,
        }
    }

    pub(crate) const fn delay_ms(self) -> f32 {
        match self {
            Self::Fast => 300.0,
            Self::Normal => 1500.0,
            Self::Slow => 2500.0,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Fast => "快 (300ms)",
            Self::Normal => "标准 (1500ms)",
            Self::Slow => "慢 (2500ms)",
        }
    }
}

/// ADV 运行期可见的非音量配置项（来自 `0x004055D0 ApplyConfig` 的 `GameData+0x00..+0x10`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuntimeConfig {
    pub text_speed: crate::adv_text::typewriter::TypeSpeed,
    pub auto_speed: AutoSpeed,
    pub skip_transitions: bool,
    pub tex_depth: u32,
    pub effect_level: u32,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            text_speed: crate::adv_text::typewriter::TypeSpeed::Normal,
            auto_speed: AutoSpeed::Normal,
            skip_transitions: false,
            tex_depth: 32,
            effect_level: 1,
        }
    }
}

impl RuntimeConfig {
    /// 从 `fmt_save::GasSettings` 提取 ADV 运行期设置。
    ///
    /// 字段映射对应 `0x004055D0` 与 `0x004D39F8`：
    /// - `unknown_00[0]` (`+0x00`) → `text_speed`（`TypeSpeed::from_setting`：`1→Normal, 2→Slow, 其他→Fast`）
    /// - `unknown_00[1]` (`+0x04`) → `auto_speed`（`13→2(Slow), 14→1(Normal), 15→0(Fast)`）
    /// - `unknown_00[2]` (`+0x08`) → `skip_transitions`（**`== 0` 为开启**，极性见下）
    ///
    /// # ⚠ 这一项的极性曾经写反（2026-12-13 修）
    ///
    /// 原版钳制器 `sub_427AA0`（`0x00427AA0`）的 IDA 反编译：
    ///
    /// ```c
    /// qmemcpy(v4, *(const void **)(v2 + 776), 0x38);  // GameData+0x00..0x37 = 设置档前 0x38 字节
    /// if ( !v4[2] ) return 1;                          // ★ config+0x08 == 0 → 1 ms（关动画）
    /// if ( (unsigned __int16)GetAsyncKeyState(17) >> 8 ) return 1;   // Ctrl → 1 ms
    /// if ( a2 <= 1 ) return 1;
    /// return a2;                                       // 正常时长
    /// ```
    ///
    /// 汇编锚点 `0x00427B1E / 0x00427B23 / 0x00427B26`（`je 0x427B41` → `mov eax,1`）。
    /// 写入侧闭环：`0x004055F8 rep movsd 0xe`（ApplyConfig 把设置档 `+0x00..+0x37`
    /// 原样拷进 `GameData+0x00`），所以 `GameData+0x08` 就是设置档 `+0x08`。
    ///
    /// ⇒ **`0` = 关动画（1 ms），`1` = 正常播放**。而真实设置档
    /// `unknown_00 = [1,1,1]`（`docs/52:192-194`、`gas1.rs:215` 的默认值）
    /// ⇒ **原版默认「动画开」**。
    ///
    /// 写反的后果（这就是「进新游戏没有那段黑色渐变」的根因）：
    /// 我方恒为 `true` ⇒ `mod.rs` 的 `Transition` 直接 `advance()` 不等待，
    /// 且 `effects.rs` 把淡变总时长钳成 **1 ms** —— 5 秒的 `\gfade(1,0,5.0)`
    /// 只剩一帧，玩家什么也看不到。
    /// - `tex_depth` (`+0x0C`) → `tex_depth`（`16` / `32`）
    /// - `unknown_10` (`+0x10`) → `effect_level`（`2` / `1` / `0`）
    pub(crate) fn from_gas(g: &fmt_save::GasSettings) -> Self {
        Self {
            text_speed: crate::adv_text::typewriter::TypeSpeed::from_setting(g.unknown_00[0]),
            auto_speed: AutoSpeed::from_config(g.unknown_00[1]),
            skip_transitions: g.unknown_00[2] == 0,
            tex_depth: g.tex_depth,
            effect_level: g.unknown_10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_config_from_gas_matches_4d39f8_table() {
        let mut g = fmt_save::GasSettings::default();
        g.unknown_00[1] = 2; // button 13 -> Slow (2500ms)
        g.unknown_00[2] = 0; // button 16 -> off ⇒ **跳过过渡**（极性：0=关动画）
        g.tex_depth = 16; // button 18 -> 16-bit
        g.unknown_10 = 2; // button 20 -> high effect

        let cfg = RuntimeConfig::from_gas(&g);
        assert_eq!(cfg.auto_speed, AutoSpeed::Slow);
        assert_eq!(cfg.auto_speed.delay_ms(), 2500.0);
        assert!(cfg.skip_transitions, "unknown_00[2]==0 应表示「关动画」= 跳过过渡");
        assert_eq!(cfg.tex_depth, 16);
        assert_eq!(cfg.effect_level, 2);

        g.unknown_00[1] = 1; // button 14 -> Normal (1500ms)
        g.unknown_00[2] = 1; // button 17 -> on ⇒ **正常播放过渡**
        g.tex_depth = 32; // button 19 -> 32-bit
        g.unknown_10 = 0; // button 22 -> low effect
        let cfg = RuntimeConfig::from_gas(&g);
        assert_eq!(cfg.auto_speed, AutoSpeed::Normal);
        assert_eq!(cfg.auto_speed.delay_ms(), 1500.0);
        assert!(!cfg.skip_transitions, "unknown_00[2]==1 应表示「动画开」");
        assert_eq!(cfg.tex_depth, 32);
        assert_eq!(cfg.effect_level, 0);

        g.unknown_00[1] = 0; // button 15 -> Fast (300ms)
        let cfg = RuntimeConfig::from_gas(&g);
        assert_eq!(cfg.auto_speed, AutoSpeed::Fast);
        assert_eq!(cfg.auto_speed.delay_ms(), 300.0);
    }

    #[test]
    fn runtime_config_text_speed_from_gamedata_00() {
        use crate::adv_text::typewriter::TypeSpeed;

        let mut g = fmt_save::GasSettings::default();
        g.unknown_00[0] = 0;
        assert_eq!(RuntimeConfig::from_gas(&g).text_speed, TypeSpeed::Fast);

        g.unknown_00[0] = 1;
        assert_eq!(RuntimeConfig::from_gas(&g).text_speed, TypeSpeed::Normal);

        g.unknown_00[0] = 2;
        assert_eq!(RuntimeConfig::from_gas(&g).text_speed, TypeSpeed::Slow);

        g.unknown_00[0] = 99;
        assert_eq!(RuntimeConfig::from_gas(&g).text_speed, TypeSpeed::Fast);
    }

    #[test]
    fn auto_timer_table_matches_sub_424970() {
        for (raw, expected_ms) in [(0u32, 300.0), (1, 1500.0), (2, 2500.0), (3, 300.0), (99, 300.0)] {
            let mut g = fmt_save::GasSettings::default();
            g.unknown_00[1] = raw;
            assert_eq!(
                RuntimeConfig::from_gas(&g).auto_speed.delay_ms(),
                expected_ms,
                "raw unknown_00[1]={raw} must match sub_424970 v26[1] table"
            );
        }
    }
}
