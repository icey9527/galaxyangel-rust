//! `Result.tbl`：`slg_result`（结算画面）的坐标与数字贴图名表。
//!
//! 真数据（`gadat000.pak` #0，解压 932 B）：1 段 `RESULT`，14 条记录
//! = 7 条 ordinal（`#0..#6`，每行 6 个 `{x,y}` 单元格坐标）
//! + 7 条 named（`TOTAL`、`NUM_R`、`NUM_S`、`NUM_Y`、`PATH`、`HYPHEN`、`RESULT`）。

use fmt_tbl::Iidx;

use crate::raw::{collect_raw, RawEntry, RawSection};
use crate::SlgError;

/// 单元格行数（真数据 7 行）。
pub const RESULT_ROWS: usize = 7;
/// 单元格列数（真数据 6 列）。
pub const RESULT_COLS: usize = 6;

/// `Result.tbl` 的类型化视图。
#[derive(Debug, Clone, PartialEq)]
pub struct ResultTable {
    /// 7 行 × 6 列单元格坐标（`{x,y}`，ordinal `#0..#6`）。
    pub cells: [[(i32, i32); RESULT_COLS]; RESULT_ROWS],
    /// `TOTAL` 行的 6 个坐标。
    pub total: [(i32, i32); RESULT_COLS],
    /// `NUM_R` 数字贴图名模板（`ppnumr%1d.t32`）。
    pub num_r: String,
    /// `NUM_S` 数字贴图名模板（`ppnums%1d.t32`）。
    pub num_s: String,
    /// `NUM_Y` 数字贴图名模板（`ppnumy%1d.t32`）。
    pub num_y: String,
    /// `HYPHEN` 贴图名（`pphyp.t32`）。
    pub hyphen: String,
    /// `PATH` 容器前缀（`dat\\gadat032.pak+`）。
    pub path: String,
    /// 命名键 `RESULT`（与段同名）：结算场景 `.rat`（`ppscr00.rat`）。
    pub result_rat: String,
    /// 全表 14 条原始记录。
    pub raw: Vec<RawEntry>,
}

impl ResultTable {
    /// 解析 `Result.tbl`。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        if iidx.section_hash("RESULT").is_none() {
            return Err(SlgError::MissingSection {
                section: "RESULT".to_string(),
            });
        }
        let sec = RawSection::take(&iidx, "RESULT")?;
        let raw = collect_raw(&iidx);

        let mut cells = [[(0i32, 0i32); RESULT_COLS]; RESULT_ROWS];
        for (row, slot) in cells.iter_mut().enumerate() {
            let key = row as u32;
            let e = sec.req_raw(key)?;
            let text = e.text();
            *slot = parse_coord_list::<RESULT_COLS>(&text).ok_or_else(|| SlgError::BadValue {
                section: sec.name.clone(),
                key,
                expected: "6 个 {x,y} 坐标",
                got: text.clone(),
            })?;
        }

        let total_text = named_text(&iidx, "RESULT", "TOTAL")?;
        let total =
            parse_coord_list::<RESULT_COLS>(&total_text).ok_or_else(|| SlgError::BadValue {
                section: "RESULT".to_string(),
                key: 0,
                expected: "TOTAL 的 6 个 {x,y} 坐标",
                got: total_text.clone(),
            })?;

        Ok(Self {
            cells,
            total,
            num_r: named_text(&iidx, "RESULT", "NUM_R")?,
            num_s: named_text(&iidx, "RESULT", "NUM_S")?,
            num_y: named_text(&iidx, "RESULT", "NUM_Y")?,
            hyphen: named_text(&iidx, "RESULT", "HYPHEN")?,
            path: named_text(&iidx, "RESULT", "PATH")?,
            result_rat: named_text(&iidx, "RESULT", "RESULT")?,
            raw,
        })
    }

    /// 取第 `row` 行第 `col` 列坐标（越界为 `None`）。
    pub fn cell(&self, row: usize, col: usize) -> Option<(i32, i32)> {
        self.cells.get(row)?.get(col).copied()
    }

    /// 按 named 键取原始记录（`TOTAL`/`NUM_R`/…/`RESULT`）。
    pub fn raw_named(&self, name: &str) -> Option<&RawEntry> {
        self.raw
            .iter()
            .find(|e| e.section == "RESULT" && e.name.as_deref() == Some(name))
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "ResultTable {{ rows={}, cols={}, records={} }}\n",
            RESULT_ROWS,
            RESULT_COLS,
            self.raw.len()
        );
        for row in &self.cells {
            s.push_str(&format!("  {row:?}\n"));
        }
        s.push_str(&format!(
            "  TOTAL={:?}\n  NUM_R={:?} NUM_S={:?} NUM_Y={:?}\n  HYPHEN={:?} PATH={:?} RESULT={:?}\n",
            self.total, self.num_r, self.num_s, self.num_y, self.hyphen, self.path, self.result_rat
        ));
        s
    }
}

fn named_text(iidx: &Iidx<'_>, section: &str, name: &str) -> Result<String, SlgError> {
    let bytes = iidx
        .get(section, name)
        .ok_or_else(|| SlgError::MissingNamedKey {
            section: section.to_string(),
            name: name.to_string(),
        })?;
    Ok(crate::raw::decode_text(bytes))
}

/// 解析 `{x,y}{x,y}...` 恰好 `N` 组；有多余/缺少/非数字都会返回 `None`。
fn parse_coord_list<const N: usize>(text: &str) -> Option<[(i32, i32); N]> {
    let b = text.as_bytes();
    let mut i = 0usize;
    let mut out = [(0i32, 0i32); N];
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && b[*i].is_ascii_whitespace() {
            *i += 1;
        }
    };
    for slot in out.iter_mut() {
        skip_ws(&mut i);
        if b.get(i) != Some(&b'{') {
            return None;
        }
        i += 1;
        let x_start = i;
        while i < b.len() && b[i] != b',' {
            i += 1;
        }
        if b.get(i) != Some(&b',') {
            return None;
        }
        let x: i32 = std::str::from_utf8(&b[x_start..i])
            .ok()?
            .trim()
            .parse()
            .ok()?;
        i += 1;
        let y_start = i;
        while i < b.len() && b[i] != b'}' {
            i += 1;
        }
        if b.get(i) != Some(&b'}') {
            return None;
        }
        let y: i32 = std::str::from_utf8(&b[y_start..i])
            .ok()?
            .trim()
            .parse()
            .ok()?;
        i += 1;
        *slot = (x, y);
    }
    skip_ws(&mut i);
    (i == b.len()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coord_list_parses_real_sample() {
        let got = parse_coord_list::<6>("{207,125}{260,125}{330,125}{400,125}{489,125}{542,125}")
            .unwrap();
        assert_eq!(
            got,
            [
                (207, 125),
                (260, 125),
                (330, 125),
                (400, 125),
                (489, 125),
                (542, 125)
            ]
        );
        assert_eq!(
            parse_coord_list::<6>("{207,157}{260,157}{330,157}{400,157}{489,157}{542,157}"),
            Some([
                (207, 157),
                (260, 157),
                (330, 157),
                (400, 157),
                (489, 157),
                (542, 157)
            ])
        );
    }

    #[test]
    fn coord_list_is_strict_about_shape() {
        assert_eq!(parse_coord_list::<1>(""), None);
        assert_eq!(parse_coord_list::<1>("{1,2}"), Some([(1, 2)]));
        assert_eq!(parse_coord_list::<2>("{1,2}{3,4}"), Some([(1, 2), (3, 4)]));
        assert_eq!(parse_coord_list::<1>("{1,2}{3,4}"), None);
        assert_eq!(parse_coord_list::<2>("{1,2}"), None);
        assert_eq!(parse_coord_list::<1>("{1;2}"), None);
        assert_eq!(parse_coord_list::<1>("{a,2}"), None);
        assert_eq!(parse_coord_list::<1>("{1,2"), None);
        assert_eq!(parse_coord_list::<1>("1,2}"), None);
        assert_eq!(parse_coord_list::<1>("{1,2,3}"), None);
        assert_eq!(parse_coord_list::<1>("{1,2}extra"), None);
        assert_eq!(parse_coord_list::<1>(" {{1,2}}"), None);
        // 空白容忍
        assert_eq!(parse_coord_list::<1>(" { 1 , 2 } "), Some([(1, 2)]));
        // 负数容忍
        assert_eq!(parse_coord_list::<1>("{-3,-4}"), Some([(-3, -4)]));
    }
}
