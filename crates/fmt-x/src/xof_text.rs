//! `xof 0303txt`（DirectX `.x` 文本）解析：把文本节点流折成与二进制路径同形的
//! [`XFile`] / [`XNode`] / [`XValue`] 树。
//!
//! 依据真实样本 `hk01_1_1.x`（docs/179 §1；gadat002 #391 解 Z0 后 2098 B）与同库
//! 其它 38 个 `xof 0303txt`（全是 hk 天空盒：2 个 Frame + 1 个 Mesh + 1 个 Material）：
//!
//! ```text
//! xof 0303txt 0032
//! template XSkinMeshHeader { <guid> WORD ...; array DWORD xs[n]; }   // 只声明，跳过
//! Material hk01_1_1_Default { 0.78;0.78;0.78;1;; 51.2; 0;0;0;; 0;0;0;; }
//! Frame Frame_SCENE_ROOT {
//!   FrameTransformMatrix { 1,0,...,1;; }
//!   Frame Frame1_hk01_1_1_Layer1 {
//!     Mesh Mesh_hk01_1_1 {
//!       8; x;y;z;, x;y;z;, ...;;
//!       4; 4;i,i,i,i;, ...;;
//!       MeshNormals { ... }
//!       MeshMaterialList { 1; 4; 0,0,0,0; { hk01_1_1_Default } }
//!     }
//!   }
//! }
//! ```
//!
//! 与二进制路径的对应（两种编码产出同一个 `XFile` 树，`extract_static_mesh` 同一套读法）：
//!
//! * `FrameTransformMatrix` / `Material`：全部数值 → 一个 `FloatList`（16 / 11 个）；
//! * `Mesh` / `MeshNormals`：`[IntList[n], FloatList[3n], IntList[nFaces, c0, i0..i(c0-1), c1, …]]`
//!   （每面先给顶点数 `c` 再给 `c` 个索引，与二进制样本 `ou02A_0.x` 的 `[3, 250, 260, 281]`
//!   同形；文本 hk 的 `4;1,2,6,5;` = 四边面、`3; i,i,i;` = 三角面）；`c < 3` 明确报错；
//! * `MeshTextureCoords`：`[IntList[n], FloatList[2n]]`；`MeshMaterialList`：一个 `IntList`；
//! * `TextureFilename`：`Str`；其余节点：连续数值按内容归 `Int/Float/IntList/FloatList`。
//!
//! 文本允许把任意模板对象**命名后放到顶层**、在别处用引用块 `{ Name }` / `{ Kind Name }`
//! 指向它（`hk01_1_1.x` 的 `Material hk01_1_1_Default` 就是这种写法，而另一些 hk 文件
//! 把 `Material { … }` 直接内联在 `MeshMaterialList` 里）。本模块在解析结束后把引用块
//! **内联成顶层同名对象的副本**（与二进制里的内联形态统一），找不到目标的引用被丢弃。
//!
//! 跳过项：`template` / `header` 声明块（含其中的 GUID/`array`/`[...]`）、注释
//! （`//…`、`#…`、`/*…*/`）、GUID `<…>`（实例名后的 GUID 与数据里的 GUID 都不入 `values`）。
//! 不支持的：`xof 0302…` 旧文本、带转义的怪异字符串（只处理 `\"`/`\\`）、模板实例的
//! 自定义二进制布局（如真正的 `SkinWeights` 实例）。

use crate::{XError, XFile, XNode, XValue};

/// 内部标记：文本引用块（解析结束后被替换掉，不会出现在返回的树里）。
const REF_KIND: &str = "\u{1}ref";

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),
    Guid,
    LBrace,
    RBrace,
    Semi,
    Comma,
    /// 模板声明里才出现的其它字符（`[`、`]`、`=` …）；正文遇到会报错。
    Other(u8),
}

#[derive(Debug, Clone)]
enum DataTok {
    Int(i64),
    Float(f64),
    Str(String),
}

struct Lexer<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn new(b: &'a [u8], pos: usize) -> Self {
        Self { b, pos }
    }

    fn skip_space_and_comments(&mut self) {
        loop {
            while self.pos < self.b.len() && self.b[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            if self.pos + 1 < self.b.len()
                && self.b[self.pos] == b'/'
                && self.b[self.pos + 1] == b'/'
            {
                while self.pos < self.b.len() && self.b[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            if self.pos + 1 < self.b.len()
                && self.b[self.pos] == b'/'
                && self.b[self.pos + 1] == b'*'
            {
                self.pos += 2;
                while self.pos + 1 < self.b.len()
                    && !(self.b[self.pos] == b'*' && self.b[self.pos + 1] == b'/')
                {
                    self.pos += 1;
                }
                self.pos = (self.pos + 2).min(self.b.len());
                continue;
            }
            if self.pos < self.b.len() && self.b[self.pos] == b'#' {
                while self.pos < self.b.len() && self.b[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            break;
        }
    }

    fn lex_string(&mut self) -> Result<String, XError> {
        let start = self.pos;
        self.pos += 1; // opening quote
        let mut out: Vec<u8> = Vec::new();
        loop {
            if self.pos >= self.b.len() {
                return Err(XError::new(format!(
                    "xof 文本：字符串未闭合（起始 offset 0x{start:X}）"
                )));
            }
            let c = self.b[self.pos];
            if c == b'"' {
                self.pos += 1;
                break;
            }
            if c == b'\\' && self.pos + 1 < self.b.len() {
                let n = self.b[self.pos + 1];
                match n {
                    b'"' | b'\\' => {
                        out.push(n);
                        self.pos += 2;
                        continue;
                    }
                    b'n' => {
                        out.push(b'\n');
                        self.pos += 2;
                        continue;
                    }
                    b'r' => {
                        out.push(b'\r');
                        self.pos += 2;
                        continue;
                    }
                    b't' => {
                        out.push(b'\t');
                        self.pos += 2;
                        continue;
                    }
                    _ => {}
                }
            }
            out.push(c);
            self.pos += 1;
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn lex_guid(&mut self) -> Result<(), XError> {
        let start = self.pos;
        self.pos += 1; // '<'
        while self.pos < self.b.len() && self.b[self.pos] != b'>' {
            self.pos += 1;
        }
        if self.pos >= self.b.len() {
            return Err(XError::new(format!(
                "xof 文本：GUID 未闭合（起始 offset 0x{start:X}）"
            )));
        }
        self.pos += 1; // '>'
        Ok(())
    }

    fn lex_number(&mut self) -> Result<Tok, XError> {
        let start = self.pos;
        let b = self.b;
        let mut neg = false;
        if b[self.pos] == b'+' || b[self.pos] == b'-' {
            neg = b[self.pos] == b'-';
            self.pos += 1;
        }
        // 0x… 十六进制整数（文本 .x 里少见，但 DWORD 可以这么写）
        if self.pos + 1 < b.len()
            && b[self.pos] == b'0'
            && (b[self.pos + 1] == b'x' || b[self.pos + 1] == b'X')
        {
            self.pos += 2;
            let h0 = self.pos;
            while self.pos < b.len() && b[self.pos].is_ascii_hexdigit() {
                self.pos += 1;
            }
            if self.pos == h0 {
                return Err(XError::new(format!(
                    "xof 文本：非法十六进制数（offset 0x{start:X}）"
                )));
            }
            let digits = std::str::from_utf8(&b[h0..self.pos]).unwrap_or("");
            let v = u64::from_str_radix(digits, 16).map_err(|_| {
                XError::new(format!(
                    "xof 文本：十六进制数溢出 {digits:?}（offset 0x{start:X}）"
                ))
            })?;
            let v = if neg {
                (v as i64).wrapping_neg()
            } else {
                v as i64
            };
            return Ok(Tok::Int(v));
        }
        let mut is_float = false;
        while self.pos < b.len() && b[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos < b.len() && b[self.pos] == b'.' {
            is_float = true;
            self.pos += 1;
            while self.pos < b.len() && b[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos < b.len() && (b[self.pos] == b'e' || b[self.pos] == b'E') {
            let save = self.pos;
            self.pos += 1;
            if self.pos < b.len() && (b[self.pos] == b'+' || b[self.pos] == b'-') {
                self.pos += 1;
            }
            let d0 = self.pos;
            while self.pos < b.len() && b[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == d0 {
                self.pos = save; // 不是指数：回退（例如标识符里紧跟 e）
            } else {
                is_float = true;
            }
        }
        let s = std::str::from_utf8(&b[start..self.pos]).unwrap_or("");
        if s.is_empty() || s == "+" || s == "-" || s == "." || s == "+." || s == "-." {
            return Err(XError::new(format!(
                "xof 文本：非法数值 {s:?}（offset 0x{start:X}）"
            )));
        }
        if is_float {
            let v: f64 = s.parse().map_err(|_| {
                XError::new(format!("xof 文本：非法浮点数 {s:?}（offset 0x{start:X}）"))
            })?;
            Ok(Tok::Float(v))
        } else {
            match s.parse::<i64>() {
                Ok(v) => Ok(Tok::Int(v)),
                // 超出 i64 的整数按浮点收（首里程碑的数值都在 i32 范围）。
                Err(_) => {
                    let v: f64 = s.parse().map_err(|_| {
                        XError::new(format!("xof 文本：非法整数 {s:?}（offset 0x{start:X}）"))
                    })?;
                    Ok(Tok::Float(v))
                }
            }
        }
    }

    fn lex_ident(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.b.len()
            && (self.b[self.pos].is_ascii_alphanumeric() || self.b[self.pos] == b'_')
        {
            self.pos += 1;
        }
        String::from_utf8_lossy(&self.b[start..self.pos]).into_owned()
    }
}

fn lex(bytes: &[u8], start: usize) -> Result<Vec<Tok>, XError> {
    let mut lx = Lexer::new(bytes, start);
    let mut out = Vec::new();
    loop {
        lx.skip_space_and_comments();
        if lx.pos >= bytes.len() {
            break;
        }
        let c = bytes[lx.pos];
        match c {
            b'{' => {
                out.push(Tok::LBrace);
                lx.pos += 1;
            }
            b'}' => {
                out.push(Tok::RBrace);
                lx.pos += 1;
            }
            b';' => {
                out.push(Tok::Semi);
                lx.pos += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                lx.pos += 1;
            }
            b'"' => {
                let s = lx.lex_string()?;
                out.push(Tok::Str(s));
            }
            b'<' => {
                lx.lex_guid()?;
                out.push(Tok::Guid);
            }
            b'0'..=b'9' | b'+' | b'-' | b'.' => {
                let t = lx.lex_number()?;
                out.push(t);
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let s = lx.lex_ident();
                out.push(Tok::Ident(s));
            }
            other => {
                out.push(Tok::Other(other));
                lx.pos += 1;
            }
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn bump(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.i).cloned();
        if t.is_some() {
            self.i += 1;
        }
        t
    }

    fn err<T>(&self, msg: impl Into<String>) -> Result<T, XError> {
        let at = self.i.saturating_sub(1);
        Err(XError::new(format!(
            "xof 文本：{}（第 {} 个 token）",
            msg.into(),
            at + 1
        )))
    }

    /// 跳过 `template Name { … }` / `header { … }` 的 `{…}`（调用时关键字已消费）。
    fn skip_declaration_block(&mut self) -> Result<(), XError> {
        // 名字（template 的 NAME / 数字）与 GUID 可能出现在 `{` 之前。
        loop {
            match self.bump() {
                Some(Tok::LBrace) => break,
                Some(Tok::Ident(_)) | Some(Tok::Int(_)) | Some(Tok::Float(_)) | Some(Tok::Guid)
                | Some(Tok::Semi) | Some(Tok::Comma) | Some(Tok::Other(_)) => {}
                Some(Tok::Str(_)) => {}
                Some(Tok::RBrace) => {
                    return self.err("template/header 声明在没有 '{' 的情况下遇到 '}'")
                }
                None => return self.err("template/header 声明未出现 '{' 就到达文件尾"),
            }
        }
        let mut depth = 1usize;
        while depth > 0 {
            match self.bump() {
                Some(Tok::LBrace) => depth += 1,
                Some(Tok::RBrace) => depth -= 1,
                Some(_) => {}
                None => return self.err("template/header 声明块未闭合"),
            }
        }
        Ok(())
    }

    fn parse_document(&mut self) -> Result<Vec<XNode>, XError> {
        let mut nodes = Vec::new();
        while let Some(t) = self.peek().cloned() {
            match t {
                Tok::Semi | Tok::Comma => {
                    self.i += 1;
                }
                Tok::Ident(kw) if kw == "template" || kw == "header" => {
                    self.i += 1;
                    self.skip_declaration_block()?;
                }
                Tok::Ident(kind) => {
                    self.i += 1;
                    let node = self.parse_object_after_kind(&kind)?;
                    nodes.push(node);
                }
                other => {
                    return self.err(format!("顶层出现意外 token {other:?}"));
                }
            }
        }
        Ok(nodes)
    }

    /// 解析对象本体（类型名已消费）：`[Name] [<GUID>] '{' body '}'`。
    fn parse_object_after_kind(&mut self, kind: &str) -> Result<XNode, XError> {
        let mut node = XNode {
            kind: kind.to_owned(),
            name: None,
            values: Vec::new(),
            children: Vec::new(),
        };
        // 实例名：IDENT；个别导出器会写纯数字名，一并接受。
        match self.peek() {
            Some(Tok::Ident(_)) => {
                if let Some(Tok::Ident(n)) = self.bump() {
                    node.name = Some(n);
                }
            }
            Some(Tok::Int(v)) => {
                let v = *v;
                self.i += 1;
                node.name = Some(v.to_string());
            }
            _ => {}
        }
        if let Some(Tok::Guid) = self.peek() {
            self.i += 1; // 实例 GUID：跳过
        }
        match self.bump() {
            Some(Tok::LBrace) => {}
            other => {
                return self.err(format!("对象 {kind:?} 后应为 '{{'，实际 {other:?}"));
            }
        }
        self.parse_body(&mut node)?;
        Ok(node)
    }

    fn parse_body(&mut self, node: &mut XNode) -> Result<(), XError> {
        let mut data: Vec<DataTok> = Vec::new();
        loop {
            let t = match self.bump() {
                Some(t) => t,
                None => {
                    return self.err(format!("对象 {:?} 的 '{{' 未闭合", node.kind));
                }
            };
            match t {
                Tok::RBrace => {
                    flush_data(node, &mut data)?;
                    return Ok(());
                }
                Tok::Semi | Tok::Comma => {}
                Tok::Int(v) => data.push(DataTok::Int(v)),
                Tok::Float(v) => data.push(DataTok::Float(v)),
                Tok::Str(s) => data.push(DataTok::Str(s)),
                Tok::Guid => {} // GUID 数据：跳过，不入 values
                Tok::LBrace => {
                    // 匿名块（调用时 `{` 已消费）：引用 `{ Name }` / `{ Kind Name }`，或无名匿名对象。
                    flush_data(node, &mut data)?;
                    let parts = self.read_reference_block()?;
                    if let Some((kind, name)) = interpret_ref(&parts) {
                        let mut values = Vec::new();
                        if let Some(k) = kind {
                            values.push(XValue::Str(k));
                        }
                        node.children.push(XNode {
                            kind: REF_KIND.to_owned(),
                            name: Some(name),
                            values,
                            children: Vec::new(),
                        });
                    }
                    // 解析不出名字的匿名块直接丢弃（与二进制路径一致：匿名块不参与静态网格）。
                }
                Tok::Ident(kind) => {
                    flush_data(node, &mut data)?;
                    let child = self.parse_object_after_kind(&kind)?;
                    node.children.push(child);
                }
                Tok::Other(c) => {
                    return self.err(format!(
                        "对象 {:?} 内出现非法字符 {:?}",
                        node.kind, c as char
                    ));
                }
            }
        }
    }

    fn read_reference_block(&mut self) -> Result<Vec<String>, XError> {
        let mut parts = Vec::new();
        loop {
            match self.bump() {
                Some(Tok::RBrace) => return Ok(parts),
                Some(Tok::Ident(s)) => parts.push(s),
                Some(Tok::Int(v)) => parts.push(v.to_string()),
                Some(Tok::Float(v)) => parts.push(format!("{v}")),
                Some(Tok::Semi) | Some(Tok::Comma) | Some(Tok::Guid) | Some(Tok::Other(_)) => {}
                Some(Tok::Str(s)) => parts.push(s),
                Some(Tok::LBrace) => {
                    // 引用块里再嵌 `{…}`：消费掉，不作为名字。
                    let _ = self.read_reference_block()?;
                }
                None => return self.err("匿名引用块 '{' 未闭合"),
            }
        }
    }
}

fn interpret_ref(parts: &[String]) -> Option<(Option<String>, String)> {
    match parts.len() {
        1 => Some((None, parts[0].clone())),
        2 => Some((Some(parts[0].clone()), parts[1].clone())),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 数据归组：DataTok -> XValue
// ---------------------------------------------------------------------------

fn as_count(t: &DataTok) -> Option<usize> {
    match t {
        DataTok::Int(v) => usize::try_from(*v).ok(),
        DataTok::Float(v) => {
            if v.is_finite() && *v >= 0.0 && v.fract() == 0.0 && *v <= u32::MAX as f64 {
                Some(*v as usize)
            } else {
                None
            }
        }
        DataTok::Str(_) => None,
    }
}

fn to_f32(t: &DataTok) -> f32 {
    match t {
        DataTok::Int(v) => *v as f32,
        DataTok::Float(v) => *v as f32,
        DataTok::Str(_) => 0.0,
    }
}

fn flush_data(node: &mut XNode, data: &mut Vec<DataTok>) -> Result<(), XError> {
    if data.is_empty() {
        return Ok(());
    }
    let toks = std::mem::take(data);
    match node.kind.as_str() {
        // 16 个浮点的矩阵、11 个浮点的材质：一个 FloatList（与二进制同形）。
        "FrameTransformMatrix" | "Material" => {
            let mut nums: Vec<f32> = Vec::new();
            for t in &toks {
                match t {
                    DataTok::Str(s) => {
                        if !nums.is_empty() {
                            node.values
                                .push(XValue::FloatList(std::mem::take(&mut nums)));
                        }
                        node.values.push(XValue::Str(s.clone()));
                    }
                    _ => nums.push(to_f32(t)),
                }
            }
            if !nums.is_empty() {
                node.values.push(XValue::FloatList(nums));
            }
        }
        "Mesh" | "MeshNormals" => {
            node.values.extend(mesh_values(&node.kind, &toks)?);
        }
        "MeshTextureCoords" => {
            node.values.extend(texcoord_values(&toks)?);
        }
        "MeshMaterialList" => {
            let mut ints: Vec<u32> = Vec::with_capacity(toks.len());
            for t in &toks {
                let n = as_count(t).ok_or_else(|| {
                    XError::new(format!("xof 文本：MeshMaterialList 含非整数数据 {t:?}"))
                })?;
                ints.push(n as u32);
            }
            node.values.push(XValue::IntList(ints));
        }
        "TextureFilename" => {
            for t in &toks {
                if let DataTok::Str(s) = t {
                    node.values.push(XValue::Str(s.clone()));
                }
            }
        }
        _ => node.values.extend(generic_values(&toks)),
    }
    Ok(())
}

/// `Mesh` / `MeshNormals`：
/// `[IntList[n], FloatList[3n], IntList[nFaces, c0, i0..i(c0-1), c1, i0..i(c1-1), …]]`。
///
/// 文本里每面写的是 `顶点数; i,i,i…;`（如 hk 的 `4;1,2,6,5;` = 四边面；另 14 个 hk 是
/// `3; i,i,i;` = 三角面）。这里**保留每面顶点数**，与二进制样本的 `IntList` 完全同形
/// （`ou02A_0.x` 首面 `[3, 250, 260, 281]`）；`xof.rs::extract_mesh` 按 `c` 逐面读并扇形
/// 三角化。各面 `c` 可以不同（混合三角/四边面也支持）。`c < 3` 明确报错。
fn mesh_values(kind: &str, toks: &[DataTok]) -> Result<Vec<XValue>, XError> {
    let bad = |what: &str| XError::new(format!("xof 文本：{kind} {what}"));
    if toks.iter().any(|t| matches!(t, DataTok::Str(_))) {
        return Err(bad("的数据里出现字符串"));
    }
    let mut k = 0usize;
    let n = as_count(toks.get(k).ok_or_else(|| bad("缺顶点计数"))?)
        .ok_or_else(|| bad("顶点计数不是非负整数"))?;
    k += 1;
    let need = n.checked_mul(3).ok_or_else(|| bad("顶点计数溢出"))?;
    if toks.len() < k + need + 1 {
        return Err(bad(&format!(
            "顶点数据不足：n={n} 需要 {need} 个 float，实际只剩 {} 个数值（含面计数）",
            toks.len() - k
        )));
    }
    let verts: Vec<f32> = toks[k..k + need].iter().map(to_f32).collect();
    k += need;
    let nf = as_count(&toks[k]).ok_or_else(|| bad("面计数不是非负整数"))?;
    k += 1;
    // 忠实结构：`nFaces, c0, i…, c1, i…`——每面先给顶点数 c 再给 c 个索引（不压平、不丢计数）。
    let mut faces: Vec<u32> = Vec::new();
    faces.push(u32::try_from(nf).map_err(|_| bad("面计数过大"))?);
    for f in 0..nf {
        let c = as_count(toks.get(k).ok_or_else(|| bad("面数据不足（缺面顶点数）"))?)
            .ok_or_else(|| bad("面顶点数不是非负整数"))?;
        k += 1;
        if c < 3 {
            return Err(bad(&format!("第 {f} 面的顶点数 {c} < 3")));
        }
        if toks.len() < k + c {
            return Err(bad(&format!(
                "第 {f} 面索引不足：需要 {c} 个，只剩 {}",
                toks.len() - k
            )));
        }
        faces.push(u32::try_from(c).map_err(|_| bad("面顶点数过大"))?);
        for t in &toks[k..k + c] {
            match t {
                DataTok::Int(v) => faces.push(*v as u32),
                _ => return Err(bad("面索引不是整数")),
            }
        }
        k += c;
    }
    if k != toks.len() {
        return Err(bad(&format!("末尾多出 {} 个数值", toks.len() - k)));
    }
    Ok(vec![
        XValue::IntList(vec![u32::try_from(n).map_err(|_| bad("顶点数过大"))?]),
        XValue::FloatList(verts),
        XValue::IntList(faces),
    ])
}

fn texcoord_values(toks: &[DataTok]) -> Result<Vec<XValue>, XError> {
    let bad = |what: &str| XError::new(format!("xof 文本：MeshTextureCoords {what}"));
    if toks.iter().any(|t| matches!(t, DataTok::Str(_))) {
        return Err(bad("的数据里出现字符串"));
    }
    let n = as_count(toks.first().ok_or_else(|| bad("缺计数"))?)
        .ok_or_else(|| bad("计数不是非负整数"))?;
    let need = n.checked_mul(2).ok_or_else(|| bad("计数溢出"))?;
    if toks.len() != 1 + need {
        return Err(bad(&format!(
            "UV 数不符：n={n} 应为 {} 个 float，实际 {}",
            need,
            toks.len().saturating_sub(1)
        )));
    }
    let uv: Vec<f32> = toks[1..].iter().map(to_f32).collect();
    Ok(vec![
        XValue::IntList(vec![u32::try_from(n).map_err(|_| bad("计数过大"))?]),
        XValue::FloatList(uv),
    ])
}

/// 未知节点的保守归组：连续数值成一段；单个数值是 `Int`/`Float`，多个是 `IntList`/`FloatList`；字符串单独 `Str`。
fn generic_values(toks: &[DataTok]) -> Vec<XValue> {
    fn flush(out: &mut Vec<XValue>, nums: &mut Vec<&DataTok>) {
        if nums.is_empty() {
            return;
        }
        if nums.len() == 1 {
            match nums[0] {
                DataTok::Int(v) => out.push(XValue::Int(*v as u32)),
                DataTok::Float(v) => out.push(XValue::Float(*v as f32)),
                DataTok::Str(_) => {}
            }
        } else if nums.iter().all(|t| matches!(t, DataTok::Int(_))) {
            out.push(XValue::IntList(
                nums.iter()
                    .map(|t| match t {
                        DataTok::Int(v) => *v as u32,
                        _ => 0,
                    })
                    .collect(),
            ));
        } else {
            out.push(XValue::FloatList(nums.iter().map(|t| to_f32(t)).collect()));
        }
        nums.clear();
    }
    let mut out = Vec::new();
    let mut nums: Vec<&DataTok> = Vec::new();
    for t in toks {
        match t {
            DataTok::Str(s) => {
                flush(&mut out, &mut nums);
                out.push(XValue::Str(s.clone()));
            }
            _ => nums.push(t),
        }
    }
    flush(&mut out, &mut nums);
    out
}

// ---------------------------------------------------------------------------
// 引用块内联
// ---------------------------------------------------------------------------

fn resolve_references(nodes: &mut [XNode]) {
    // 顶层命名对象（不含引用标记）是引用目标表；克隆一份避免同时可变借用。
    let targets: Vec<XNode> = nodes
        .iter()
        .filter(|n| n.kind != REF_KIND && n.name.is_some())
        .cloned()
        .collect();
    for n in nodes.iter_mut() {
        resolve_children(n, &targets, 0);
    }
}

fn resolve_children(node: &mut XNode, targets: &[XNode], depth: usize) {
    if depth > 32 {
        return;
    }
    let old = std::mem::take(&mut node.children);
    let mut out = Vec::with_capacity(old.len());
    for mut c in old {
        if c.kind == REF_KIND {
            let name = c.name.clone().unwrap_or_default();
            let want_kind = c.values.iter().find_map(|v| match v {
                XValue::Str(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            });
            let found = targets.iter().find(|t| {
                t.name.as_deref() == Some(name.as_str())
                    && want_kind.as_deref().map(|k| t.kind == k).unwrap_or(true)
            });
            if let Some(t) = found {
                let mut inlined = t.clone();
                resolve_children(&mut inlined, targets, depth + 1);
                out.push(inlined);
            }
            // 找不到目标的引用丢弃（与二进制路径跳过匿名块一致）。
        } else {
            resolve_children(&mut c, targets, depth + 1);
            out.push(c);
        }
    }
    node.children = out;
}

/// 解析 `xof 0303txt` 文本（头已由调用方确认）。返回与二进制同形的 [`XFile`]。
pub(crate) fn parse_text(bytes: &[u8]) -> Result<XFile, XError> {
    // 头 = 第一行（`xof 0303txt 0032`，正好 16 字节，与 bin 的头等长）。
    let mut end = bytes.len();
    for (i, &c) in bytes.iter().enumerate() {
        if c == b'\n' || c == b'\r' {
            end = i;
            break;
        }
    }
    let mut hlen = end;
    while hlen > 0 && bytes[hlen - 1].is_ascii_whitespace() {
        hlen -= 1;
    }
    let header = bytes[..hlen].to_vec();
    let mut toks = lex(bytes, end)?;
    // 文件头行里剩下的（例如 `0032` 已在 header 里）不再入 token 流。
    let mut p = Parser {
        toks: std::mem::take(&mut toks),
        i: 0,
    };
    let mut nodes = p.parse_document()?;
    resolve_references(&mut nodes);
    Ok(XFile { header, nodes })
}
