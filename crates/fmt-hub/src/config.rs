//! `GA_config.ini` 读取与全局代码页启动探测。
//!
//! 优先级（启动时只执行一次）：
//! 1. 命令行 `--encoding=gbk|cp932`（由调用方覆盖）
//! 2. `GA_config.ini` 内 `[CONFIG]` 节的 `encoding=` 字段（纯 ASCII，先导读取不受编码影响）
//! 3. 启动时对 `GA_config.ini` 原始字节做一次启发式探测（`codepage::detect_bytes`）
//! 4. 默认 `CodePage::Gbk`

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
    /// 本次实际用于解码整份文件的代码页。
    pub resolved_encoding: CodePage,
    /// `CX`（窗口宽）。
    pub cx: Option<u32>,
    /// `CY`（窗口高）。
    pub cy: Option<u32>,
    /// `REFRESH_RATE`。
    pub refresh_rate: Option<u32>,
    /// `adv_font`（按 `resolved_encoding` 解码后的 UTF-8 字体名）。
    pub adv_font: Option<String>,
    /// `[CONFIG]` 下全部键值（键按原始大小写保留，值已转为 UTF-8）。
    pub entries: BTreeMap<String, String>,
}

impl GaConfig {
    /// 按两段式引导解析 `GA_config.ini` 原始字节：
    /// 先提取纯 ASCII 的 `encoding=`（缺省则做一次 `detect_bytes`），再按该代码页解整份文件。
    pub fn parse(bytes: &[u8]) -> Self {
        let explicit = extract_ascii_encoding(bytes);
        let resolved = explicit.unwrap_or_else(|| codepage::detect_bytes(bytes));
        let text = resolved.decode(bytes);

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

    /// 序列化为可落盘的 `[CONFIG]` INI 文本（按 `resolved_encoding` 的 UTF-8 内容输出，带 `encoding=`）。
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

/// 从原始字节里只用 ASCII 规则扫描 `encoding=`（纯 ASCII 键与值不受多字节编码影响）。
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

/// 启动时一次性决定目录对应的全局代码页（找不到文件时默认 [`CodePage::Gbk`]）。
pub fn detect_codepage_in_dir(dir: &Path) -> CodePage {
    load_from_dir(dir)
        .map(|cfg| cfg.resolved_encoding)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_sjis_comment_with_gbk_font_reads_cleanly_when_encoding_gbk() {
        // 还原真实 GA_config.ini 的混杂形态：注释是 SJIS，adv_font 是 GBK「楷体」(BF AC CC E5)
        let mut raw = Vec::new();
        raw.extend_from_slice(b";\t\xA4\xB3\xA4\xCE\n[CONFIG]\nCX=640\nCY=480\nREFRESH_RATE=144\nadv_font=");
        raw.extend_from_slice(&[0xBF, 0xAC, 0xCC, 0xE5]);
        raw.extend_from_slice(b"\nencoding=gbk\n");

        let cfg = GaConfig::parse(&raw);
        assert_eq!(cfg.encoding, Some(CodePage::Gbk));
        assert_eq!(cfg.resolved_encoding, CodePage::Gbk);
        assert_eq!(cfg.cx, Some(640));
        assert_eq!(cfg.cy, Some(480));
        assert_eq!(cfg.refresh_rate, Some(144));
        assert_eq!(cfg.adv_font.as_deref(), Some("楷体"));
    }

    #[test]
    fn explicit_encoding_cp932_decodes_japanese_font_name() {
        // CP932 「ＭＳ ゴシック」前两字 82 6C 82 72 + 空格 + 83 53 83 56 83 62 83 4E
        let mut raw = Vec::new();
        raw.extend_from_slice(b"[CONFIG]\nencoding=cp932\nadv_font=");
        raw.extend_from_slice(&[0x82, 0x6C, 0x82, 0x72]);
        raw.push(b'\n');

        let cfg = GaConfig::parse(&raw);
        assert_eq!(cfg.encoding, Some(CodePage::Cp932));
        assert_eq!(cfg.resolved_encoding, CodePage::Cp932);
        assert_eq!(cfg.adv_font.as_deref(), Some("ＭＳ"));
    }

    #[test]
    fn missing_encoding_auto_detects_sjis_sample() {
        // 无 encoding= 字段，仅含纯日文平假名「あいう」的 Shift-JIS 字节
        let raw = b"[CONFIG]\nadv_font=\x82\xA0\x82\xA2\x82\xA4\n";
        let cfg = GaConfig::parse(raw);
        assert_eq!(cfg.encoding, None);
        assert_eq!(cfg.resolved_encoding, CodePage::Cp932);
        assert_eq!(cfg.adv_font.as_deref(), Some("あいう"));
    }
}
