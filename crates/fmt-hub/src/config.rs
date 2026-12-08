//! `GA_config.ini` 读取与全局代码页启动探测。
//!
//! 配置文件本身推荐直接使用 UTF-8 编码（单遍读取，无需二次重解），
//! 其中的 `encoding=936`（中文 CP936 / `0x86`）或 `encoding=932`（日文 CP932 / `0x80`）
//! 用于指示**游戏容器资源（`.scn` / `.tbl`）**的原始编码；
//! 若遇到旧版非 UTF-8 的 `GA_config.ini`，则自动退回按检测出的代码页解码。

use std::collections::BTreeMap;
use std::path::Path;

use codepage::CodePage;

/// 默认配置文件名（EXE `.rdata` `0x004E1BA0` 实测）。
pub const CONFIG_FILENAME: &str = "GA_config.ini";

/// 解析后的 `GA_config.ini`。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GaConfig {
    /// 显式声明的 `encoding=`（`None` 表示文件里没写该字段）。
    pub encoding: Option<CodePage>,
    /// 本次生效的游戏资源代码页。
    pub resolved_encoding: CodePage,
    /// `CX`（窗口宽）。
    pub cx: Option<u32>,
    /// `CY`（窗口高）。
    pub cy: Option<u32>,
    /// `REFRESH_RATE`。
    pub refresh_rate: Option<u32>,
    /// `adv_font`（UTF-8 字体名）。
    pub adv_font: Option<String>,
    /// `[CONFIG]` 下全部键值（UTF-8）。
    pub entries: BTreeMap<String, String>,
}

impl GaConfig {
    /// 解析 `GA_config.ini`：
    /// 优先按 **UTF-8** 直接单遍读取；若文件不是合法 UTF-8（兼容旧版原盘 INI），
    /// 再按 `encoding=` 或一次性 `detect_bytes` 的代码页解码。
    pub fn parse(bytes: &[u8]) -> Self {
        let (text, explicit, resolved) = match std::str::from_utf8(bytes) {
            Ok(utf8) => {
                // UTF-8 单遍读取，直接解析；encoding= 默认 Cp936
                let mut explicit = None;
                for raw_line in utf8.lines() {
                    let line = raw_line.trim();
                    if let Some((k, v)) = line.split_once('=') {
                        if k.trim().eq_ignore_ascii_case("encoding") {
                            explicit = CodePage::parse(v.trim());
                            break;
                        }
                    }
                }
                (utf8.to_owned(), explicit, explicit.unwrap_or_default())
            }
            Err(_) => {
                let explicit = extract_ascii_encoding(bytes);
                let resolved = explicit.unwrap_or_else(|| codepage::detect_bytes(bytes));
                (resolved.decode(bytes), explicit, resolved)
            }
        };

        let mut entries = BTreeMap::new();
        let mut cx = None;
        let mut cy = None;
        let mut refresh_rate = None;
        let mut adv_font = None;
        let mut in_config = true;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let sec = line[1..line.len() - 1].trim();
                in_config = sec.eq_ignore_ascii_case("CONFIG");
                continue;
            }
            if !in_config {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            entries.insert(key.to_owned(), val.to_owned());

            if key.eq_ignore_ascii_case("CX") {
                cx = val.parse().ok();
            } else if key.eq_ignore_ascii_case("CY") {
                cy = val.parse().ok();
            } else if key.eq_ignore_ascii_case("REFRESH_RATE") {
                refresh_rate = val.parse().ok();
            } else if key.eq_ignore_ascii_case("adv_font") {
                adv_font = Some(val.to_owned());
            }
        }

        Self {
            encoding: explicit,
            resolved_encoding: resolved,
            cx,
            cy,
            refresh_rate,
            adv_font,
            entries,
        }
    }

    /// 序列化为 UTF-8 `[CONFIG]` INI 文本，使用数字代码页（`encoding=936` / `encoding=932`）。
    pub fn to_ini_string(&self) -> String {
        let mut out = String::from("[CONFIG]\n");
        out.push_str(&format!("encoding={}\n", self.resolved_encoding.as_str()));
        for (k, v) in &self.entries {
            if !k.eq_ignore_ascii_case("encoding") {
                out.push_str(&format!("{k}={v}\n"));
            }
        }
        out
    }
}

/// 仅用于兼容旧版非 UTF-8 INI 的 ASCII `encoding=` 扫描。
fn extract_ascii_encoding(bytes: &[u8]) -> Option<CodePage> {
    for line in bytes.split(|&b| b == b'\n') {
        let trimmed = trim_ascii_bytes(line);
        if trimmed.is_empty() || trimmed[0] == b';' || trimmed[0] == b'#' || trimmed[0] == b'[' {
            continue;
        }
        let Some(eq) = trimmed.iter().position(|&b| b == b'=') else {
            continue;
        };
        let key = trim_ascii_bytes(&trimmed[..eq]);
        if key.eq_ignore_ascii_case(b"encoding") {
            let val = trim_ascii_bytes(&trimmed[eq + 1..]);
            if let Ok(s) = std::str::from_utf8(val) {
                if let Some(cp) = CodePage::parse(s) {
                    return Some(cp);
                }
            }
        }
    }
    None
}

fn trim_ascii_bytes(mut s: &[u8]) -> &[u8] {
    while let Some((&b, rest)) = s.split_first() {
        if b.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    while let Some((&b, rest)) = s.split_last() {
        if b.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    s
}

/// 在资源目录（或其父目录，因为 `GA_config.ini` 常与 `dat/` 同级）查找并解析 `GA_config.ini`。
pub fn load_from_dir(dir: &Path) -> Option<GaConfig> {
    let candidates = [
        dir.join(CONFIG_FILENAME),
        dir.parent()
            .map(|p| p.join(CONFIG_FILENAME))
            .unwrap_or_else(|| dir.join(CONFIG_FILENAME)),
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            return Some(GaConfig::parse(&bytes));
        }
    }
    None
}

/// 启动时一次性决定目录对应的全局代码页（找不到文件时默认 [`CodePage::Cp936`]）。
pub fn detect_codepage_in_dir(dir: &Path) -> CodePage {
    load_from_dir(dir)
        .map(|cfg| cfg.resolved_encoding)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_ini_with_numeric_encoding_reads_in_single_pass() {
        let raw = "[CONFIG]\nencoding=932\nCX=640\nCY=480\nadv_font=ＭＳ ゴシック\n".as_bytes();
        let cfg = GaConfig::parse(raw);
        assert_eq!(cfg.encoding, Some(CodePage::Cp932));
        assert_eq!(cfg.resolved_encoding, CodePage::Cp932);
        assert_eq!(cfg.adv_font.as_deref(), Some("ＭＳ ゴシック"));
        assert!(cfg.to_ini_string().contains("encoding=932"));
    }

    #[test]
    fn legacy_non_utf8_ini_still_falls_back_cleanly() {
        let mut raw = Vec::new();
        raw.extend_from_slice(
            b";\t\xA4\xB3\xA4\xCE\n[CONFIG]\nCX=640\nCY=480\nREFRESH_RATE=144\nadv_font=",
        );
        raw.extend_from_slice(&[0xBF, 0xAC, 0xCC, 0xE5]);
        raw.extend_from_slice(b"\nencoding=936\n");

        let cfg = GaConfig::parse(&raw);
        assert_eq!(cfg.encoding, Some(CodePage::Cp936));
        assert_eq!(cfg.resolved_encoding, CodePage::Cp936);
        assert_eq!(cfg.adv_font.as_deref(), Some("楷体"));
    }

    #[test]
    fn missing_encoding_auto_detects_sjis_sample() {
        let raw = b"[CONFIG]\nadv_font=\x82\xA0\x82\xA2\x82\xA4\n";
        let cfg = GaConfig::parse(raw);
        assert_eq!(cfg.encoding, None);
        assert_eq!(cfg.resolved_encoding, CodePage::Cp932);
        assert_eq!(cfg.adv_font.as_deref(), Some("あいう"));
    }
}
