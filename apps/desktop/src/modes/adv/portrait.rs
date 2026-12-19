//! 大立绘：`Face.tbl:FACE` → 文件名 → **`gadat031.pak`** → RGBA8，画在**背景之上、UI 之下**。
//!
//! # 这个模块补的是画面的另一半
//!
//! [`super::face`] 只做 `\Face` 的 **arg1 → MINIFACE**（对话框旁 102×120 小头像）。
//! 真正撑起画面的是同一个指令的 **arg2/arg3/arg4 → FACE 三槽**：
//! 接近半身/全身、尺寸各不相同的立绘。没有它，人物只剩一个小头像，
//! 背景是大面积黑底 —— 这正是负责人拿官方截图对比时看到的差异
//! （「原版选项框叠在人物立绘上，我们的叠在黑底上」；alpha 混合本身是对的，
//! 缺的是被叠的那张立绘）。
//!
//! # 参数对应（汇编钉死，`docs/33` §3.3）
//!
//! ```asm
//! 004277B0  lea  eax, [ebp + 0x218]     ; 0x218 = 536 → &adv->args[1]，即 arg2
//! 004277B6  push 1                      ; 淡入
//! 004277B8  push eax
//! 004277BB  call sub_4266F0             ; 用 &arg2 起算的三槽
//! 004277D6  mov ecx, [ebp + 0x214]      ; 532 → args[0] = arg1
//! 004277DF  call sub_426E40             ; arg1 → MINIFACE
//! ```
//!
//! `sub_4266F0` 里 `v7 = *(_DWORD *)(a2 + 4 * slot)`、`a2 = &arg2`，所以：
//!
//! ```text
//! \Face(a1, a2, a3, a4)
//!   a1 → MINIFACE（小头像，[`super::face`] 负责）
//!   a2 → 立绘槽 0   x 偏移 -160（最左）
//!   a3 → 立绘槽 1   x 偏移    0（居中）
//!   a4 → 立绘槽 2   x 偏移 +160（最右）
//! ```
//!
//! **槽号是 0-based**。`docs/33` 早期写 1-based（「槽 1/2/3」），已修正。
//!
//! # ⚠ 两个段别查错（这是本模块最容易犯的错）
//!
//! | 实参 | 段 | 全库引用 |
//! |---|---|---|
//! | `arg1` | `MINIFACE` | 17792 次非零，**命中 17792** |
//! | `arg2/3/4` | `FACE` | 2219 / 8991 / 2289 次非零，**命中 13499/13499** |
//!
//! 全库 209 个脚本 18287 次 `\Face` 实测：**跨段错配 0 次**。
//! 也就是说拿 `arg1` 去查 `FACE` 段必然落空（`MINIFACE` 的号如 `006`/`501`/`521`
//! 在 `FACE` 段里不存在），那是**查错段**，不是数据缺失。
//!
//! # 画在哪：**用图像自带的 posX/posY**，不是「屏幕居中 + 贴底」
//!
//! `Adv_SceneChg_DrawFace` @ `0x4266F0`（`docs/33` §4.2）：
//!
//! ```c
//! CGMan::GetRect(cgman, obj, &rc);          // rc = T32 头里的 posX/posY + 尺寸
//! drawX = rc.left + v33[slot];              // v33 = {-160, 0, +160}
//! drawY = rc.top;                           // ★ 顶边直接用，没有任何垂直公式
//! ```
//!
//! 我扫了全部 **254/254 个可达 FACE** 的 T32 头来确认这一点：
//!
//! ```text
//! posY + height == 480   →  253 / 254      ← 「贴屏幕底边」是这 253 个的巧合
//! 唯一例外 FACE 440 pjf51_01.t32: posY=43, H=414 → 457
//! posX 取值 56 种，范围 69..229
//! posX + W/2 范围 283.5..366.5，中位数 319.8
//! priority 254/254 恒 1280；magic 254/254 恒 T32；parts ∈ {4:223, 2:31}
//! ```
//!
//! 所以：
//!
//! * **垂直**：`y = posY`。任务书最初建议的 `y = 480 - h` 在 **253/254** 上与 `posY`
//!   恰好相等，是**巧合等价**；用 `posY` 连 440 那个例外也对。这不是「未确认」，
//!   有代码（`drawY = rc.top`）+ 254 条数据双重证据。
//! * **水平**：`x = posX + 偏移`，**不是**「图像中心对齐 cx = 320+偏移」。
//!   66 种不同尺寸能对齐，靠的正是画师在头里摆好的 `posX`
//!   （`docs/33` §4.2 要点 3：「不能假设所有立绘同宽后按 `W/2` 居中」）。
//!   `posX + W/2` 的中位数 319.8 只是说明「画师大体按居中摆」，**不能反过来当公式**。
//!
//! # 尺寸：**是多少就是多少，不缩放**
//!
//! FACE 的 W 207–475 / H 347–480，66 种组合。「统一缩放成某个尺寸」会让
//! 不同角色身高比例失真 —— 原版不做这件事，这里也不做。
//!
//! # GPU 贴图：默认 480×480 画布 + 常驻缓存（docs/163）
//!
//! FACE 有 66 种尺寸。立绘先 blit 到一张默认 480×480 的画布（实测最大 W=475、H=480，
//! 见 [`CANVAS_WIDTH`] / [`CANVAS_HEIGHT`]；`blit_into_resized` 可按需扩容），
//! 精灵仍画在 `(posX + 偏移, posY)`；画布右下角多出来的部分是**全透明**的，
//! 直通 alpha 混合下不产生任何影响。
//!
//! 上传在 `adv/mod.rs::render_portrait`：docs/163 起走 `renderer.upload_cached`
//! （key = `@portrait:条目名#WxH`，常驻 GPU LRU）——同一张脸在任何槽 / 来回换人
//! 命中同一 `TextureId`、零重传；换脸先 acquire 新 key、再 `free_texture` 旧槽句柄，
//! `release_gpu` 释放三槽。历史注（已过时）：docs/163 之前 `rt-gfx` 没有回收 API，
//! 只能每槽固定一张 480×480 用 `update_texture` 原地覆盖，那时才说「不固定画布会泄漏」。
//!
//! # alpha 是**直通**（非预乘），所以**不能** `unpremultiply`
//!
//! 与 [`super::face`] 同一个理由：`rt-gfx` 的 sprite 管线是
//! `SrcAlpha/OneMinusSrcAlpha`（直通公式），`T32 ` 的 alpha 是独立第 4 字节，
//! 解码器给出的就是直通像素，原样上传即可。
//! 字体层那套 `unpremultiply`（因为 `fmt-font` 出预乘像素）**不能**套到这里，
//! 套了会让半透明边缘发白。
//!
//! # 悬空条目：表里有、容器里没有（32 个）
//!
//! 实测 254/286 可达，32 个悬空：
//!
//! ```text
//! 002 003 004 048 049 112 114 119 154 159 164 262 272 274 275
//! 279 298 356 357 361 362 363 372 378 410 411 412 420 421 425 430 435
//! ```
//!
//! 这些在正常剧情里几乎碰不到（全库 13499 次槽引用里只有 **`119 → pjf04_19.t32`
//! 被引用 1 次**），但按原版语义必须**降级不 panic**：报
//! [`PortraitMissing::NoAsset`]，调用方安静不画这一槽、照旧出字，并打一行日志
//! 说明「哪个号 → 哪个文件 → 查不到」—— 否则以后排查「某个人为什么不显示」
//! 会无从下手。

use std::collections::HashMap;
use std::sync::Arc;

use crate::assets_source::Assets;

use super::face::{FaceTable, FaceMissing};

/// 立绘槽数（`\Face` 的 arg2/3/4，`\SceneChg` 的 arg5/6/7）。
pub const SLOT_COUNT: usize = 3;

/// 各槽的 **x 偏移**（`docs/33` §4.2 的 `v33[]`，代码 `0x42671B`）。
///
/// **加在图像自带的 `posX` 上**，不是加在屏幕中心上。
pub const SLOT_DX: [i32; SLOT_COUNT] = [-160, 0, 160];

/// 各槽的 **priority 偏移**（`docs/33` §6.6 的 `v34[]`，代码 `0x426978`）。
///
/// 注意**不是**按位置递增：`槽2(5) > 槽0(3) > 槽1(1)`。
/// `rt-gfx` 的 sprite 是「后 push 的在上」，所以 [`slot_draw_order`] 用它排序。
pub const SLOT_PRIORITY_OFFSET: [u32; SLOT_COUNT] = [3, 1, 5];

/// 立绘淡入时长（ms）。`docs/33` §5.4：`Adv_ClampFadeDuration(this, 0x64)` = 100。
///
/// 背景是 600 ms，立绘更快 —— 换人时不该拖住台词节奏。
pub const FADE_MS: f32 = 100.0;

/// 固定画布宽。实测 FACE 最大宽 **475**，取 480 留 5 px 余量。
///
/// 默认画布宽：见模块文档「GPU 贴图」一节。docs/163 之前固定 480×480 是为了让
/// `update_texture` 永远尺寸匹配；现在上传走 `upload_cached`，仍沿用 480×480
/// 作为默认画布（`blit_into_resized` 可按需扩容）。
pub const CANVAS_WIDTH: u32 = 480;
/// 固定画布高。实测 FACE 最大高 **480**，正好等于屏幕高。
pub const CANVAS_HEIGHT: u32 = 480;

/// 缓存上限（按人算）。
///
/// 单张立绘最大 475×480×4 ≈ 912 KB，同屏最多 3 张。
/// 给 6 是「当前 3 人 + 上一位说话人来回切」的余量（6 × ~700 KB ≈ 4 MB）。
/// 超过整表清空 —— 有界、简单，不会走完一条剧情线后把 254 张全留在内存里。
const CACHE_LIMIT: usize = 6;

/// 一张立绘的加载结果：**真实尺寸** + 图像自带的绘制位置。
#[derive(Debug, Clone)]
pub struct Portrait {
    /// 拼好前缀后的完整路径（例如 `dat\gadat031.pak+pjf07_01.t32`）。
    ///
    /// 与 [`super::bg::BgImage::full_path`]、[`super::face::MinifaceImage::full_path`]
    /// 同一个理由：容器号与条目名都从这条路径派生，存两份会不一致；
    /// 而且「立绘没显示」时它能一眼说明是取错了容器还是取错了条目。
    pub full_path: String,
    /// 解码后的 RGBA8 画布，**真实尺寸、未缩放**（W 207–475 / H 347–480）。
    /// docs/154 起是进程级解码 LRU 里共享的 `Arc`（`Portrait: Clone` 不再拷 ~900 KB）。
    pub surface: Arc<fmt_image::Surface>,
    /// 图像自带的绘制位置（T32 头 `0x0C`/`0x10` 的 `posX`/`posY`）。
    ///
    /// 这是 `CGMan::GetRect` 返回的矩形左上角，原版的 `drawX/drawY` 就从它算起。
    /// **不是尺寸** —— 尺寸在 `surface` 里。
    pub pos: (i32, i32),
}

impl Portrait {
    /// 真实尺寸 `(w, h)`。
    pub fn size(&self) -> (u32, u32) {
        (self.surface.width, self.surface.height)
    }

    /// 该立绘放进 `slot` 后的**屏幕左上角**。
    ///
    /// `x = posX + SLOT_DX[slot]`，`y = posY`（见模块文档）。
    /// 结果可能为负或超出屏幕 —— 那是**正常的**：三槽布局本来就会让
    /// 最左/最右的人半个身子出画面，原版照画，由窗口裁切。
    ///
    /// `slot` 越界返回 `None`（不 panic，也不猜一个位置）。
    pub fn slot_origin(&self, slot: usize) -> Option<(f32, f32)> {
        let dx = *SLOT_DX.get(slot)?;
        Some((
            (self.pos.0 + dx) as f32,
            self.pos.1 as f32,
        ))
    }

    /// 把立绘 blit 进一张固定尺寸画布的**左上角**，返回是否成功。
    ///
    /// # 为什么左上角而不是居中
    ///
    /// 精灵画在 `slot_origin()`，而 `slot_origin()` 就是立绘**左上角**该在的位置。
    /// 所以只要把立绘放在画布左上角，整张画布对齐到 `slot_origin()` 即可，
    /// 不需要再算任何偏移。
    ///
    /// # 为什么先 `fill(0)`
    ///
    /// 画布是**跨立绘复用**的：上一位人物宽 475、这一位宽 207 时，右边会残留
    /// 上一张的像素，表现为**人物右边缘拖一条彩色脏边**。清零是让
    /// 「多出来的部分是透明的」这条前提成立的必要步骤。
    ///
    /// 返回 `false` 表示放不下（理论上不该发生，实测最大 475×480 ≤ 480×480）
    /// 或缓冲区太小 —— 调用方应当**不画**而不是画一张错位的图。
    pub fn blit_into(&self, dst: &mut [u8], dst_w: u32, dst_h: u32) -> bool {
        let (w, h) = self.size();
        if w == 0 || h == 0 || w > dst_w || h > dst_h {
            eprintln!(
                "  ⚠ 立绘 blit_into 尺寸不合法或超出画布：src={w}×{h}, dst={dst_w}×{dst_h}"
            );
            return false;
        }
        let need = (dst_w as usize) * (dst_h as usize) * 4;
        let src_need = (w as usize) * (h as usize) * 4;
        if dst.len() < need || self.surface.pixels.len() < src_need {
            eprintln!(
                "  ⚠ 立绘 blit_into 缓冲区不足：src_bytes={} (need {src_need}), dst_bytes={} (need {need})",
                self.surface.pixels.len(),
                dst.len()
            );
            return false;
        }
        dst.fill(0);
        let row_bytes = (w as usize) * 4;
        for row in 0..h as usize {
            let s = row * row_bytes;
            let d = row * (dst_w as usize) * 4;
            dst[d..d + row_bytes].copy_from_slice(&self.surface.pixels[s..s + row_bytes]);
        }
        true
    }

    /// 按需扩容画布后把立绘 blit 到左上角（D4b：不因固定 480×480 硬拒绝大尺寸 T32）。
    #[allow(dead_code, reason = "Step 3 Batch 2 D4b 接线前预留")]
    pub fn blit_into_resized(&self, dst: &mut Vec<u8>, dst_w: &mut u32, dst_h: &mut u32) -> bool {
        let (w, h) = self.size();
        if w == 0 || h == 0 {
            eprintln!("  ⚠ 立绘 blit_into_resized 失败：空尺寸 {w}×{h}");
            return false;
        }
        let new_w = (*dst_w).max(w);
        let new_h = (*dst_h).max(h);
        if new_w != *dst_w || new_h != *dst_h {
            *dst_w = new_w;
            *dst_h = new_h;
        }
        let need = (*dst_w as usize) * (*dst_h as usize) * 4;
        if dst.len() < need {
            dst.resize(need, 0);
        }
        self.blit_into(dst, *dst_w, *dst_h)
    }
}

/// 立绘取不到时的**具体**原因。
///
/// 单独建 enum 而不是拼字符串：调用方要对不同情形说不同的话 ——
/// 「脚本给了表里没有的号」「表里有但容器里没有」「表本身读不到」
/// 是三件事，混成一句会让排查的人无从下手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortraitMissing {
    /// `Face.tbl` 读不到或解析不了（整体失败，与具体号无关）。
    NoTable(String),
    /// `Face.tbl:[FACE]` 里没有 `"%03d"` 这个键。
    ///
    /// 注意 `000` 也走这一条 —— 但它**不是错误**，是「这一槽空着」的合法编码。
    /// 调用方必须先用 [`is_visible_id`] 拦掉 `0`。
    NoKey(String),
    /// 表里有这个键，但值在容器里找不到（实测 32 个）。合法降级。
    NoAsset {
        /// 表里的值
        name: String,
        /// 拼好的完整路径
        full_path: String,
    },
    /// 找到了、但解码失败（真错误，不是缺失）。
    Decode(String),
}

impl PortraitMissing {
    /// 是否属于「数据里本来就没有 / 就是不该显示」这一类（可以安静降级）。
    pub fn is_expected_absence(&self) -> bool {
        matches!(self, Self::NoAsset { .. } | Self::NoKey(_))
    }
}

impl std::fmt::Display for PortraitMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoTable(m) => write!(f, "读不到 Face.tbl：{m}"),
            Self::NoKey(k) => write!(f, "Face.tbl:[FACE] 里没有键 {k}"),
            Self::NoAsset { name, full_path } => {
                write!(f, "表里有 {full_path}，但容器里找不到 {name}")
            }
            Self::Decode(m) => write!(f, "立绘解码失败：{m}"),
        }
    }
}

/// `\Face` 的 arg2/3/4（或 `\SceneChg` 的 arg5/6/7）是否表示「这一槽要显示人」。
///
/// `0` 不是错误，是**合法的空槽编码**（三槽各自独立判断，
/// 常见形态 `\Face(221,0,221,0)` 就是「只有中间站人」）。
///
/// # 为什么直接复用 [`super::face::is_visible_id`]
///
/// 「0 = 不显示」是**指令层**的语义，两个段（MINIFACE/FACE）共用同一套编码。
/// 各写一份 `!= 0`，迟早有一处漏写，症状是控制台刷一堆「表里没有键 000」——
/// 看起来像数据坏了，其实是正常的一屏。这条语义只该有一个实现。
pub fn is_visible_id(face_id: u32) -> bool {
    super::face::is_visible_id(face_id)
}

/// 三槽的**推入顺序**（从下往上）。
///
/// `rt-gfx` 是「后 push 的在上」，而 priority 偏移是 `{3, 1, 5}`
/// （`槽2 > 槽0 > 槽1`，**不是**按左右位置递增，见 `docs/33` §6.6）。
/// 所以从下往上的顺序是 `槽1 → 槽0 → 槽2`。
///
/// 三槽互相重叠的情况很少（要两个人挨得很近），但一旦重叠，
/// 顺序错了就是「前面的人被后面的人挡住」，肉眼可见，所以这里按 priority 排。
pub fn slot_draw_order() -> [usize; SLOT_COUNT] {
    let mut order: [usize; SLOT_COUNT] = [0, 1, 2];
    // 插入排序：三元素，比 `sort_by_key` 少一次分配，也更能表达「按 priority 升序」
    for i in 1..SLOT_COUNT {
        let mut j = i;
        while j > 0 && SLOT_PRIORITY_OFFSET[order[j - 1]] > SLOT_PRIORITY_OFFSET[order[j]] {
            order.swap(j - 1, j);
            j -= 1;
        }
    }
    order
}

/// 按 FACE 号取一张立绘。
///
/// 成功返回 [`Portrait`]（真实尺寸 + 头的 posX/posY）；失败返回具体原因，**绝不 panic**。
///
/// # 调用前必须先过 [`is_visible_id`]
///
/// `0` 会走到 [`PortraitMissing::NoKey`]，而那不是错误。本函数不特判 `0`，
/// 是为了让「表里到底有没有 000」这件事保持**只有一个事实来源**：表的键集。
pub fn load(assets: &Assets, table: &FaceTable, face_id: u32) -> Result<Portrait, PortraitMissing> {
    // 整个「取图 + 解码」在进程级缓存的同一把锁内（docs/154）；测试可注入独立缓存。
    crate::tex_cache::with_cache(|cache| load_in(cache, assets, table, face_id))
}

/// [`load`] 的缓存注入版（测试用独立缓存数 miss/hit；生产走进程级单例）。
fn load_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    table: &FaceTable,
    face_id: u32,
) -> Result<Portrait, PortraitMissing> {
    let key = format!("{face_id:03}");
    let Some(name) = table.lookup_face(face_id) else {
        return Err(PortraitMissing::NoKey(key));
    };
    let full_path = table.full_path(name);

    // 空值 / 只剩扩展名的残缺值当缺失：拼出来的路径必然取不到，
    // 提前报 NoAsset 比让它去容器里撞一次更清楚。
    if name.is_empty() || name.starts_with('.') {
        return Err(PortraitMissing::NoAsset {
            name: name.to_string(),
            full_path,
        });
    }

    // docs/154：解码走进程级 LRU；命中时不再 read_path / Header::parse / decode。
    let image = match crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        name,
        fmt_image::DecodeOptions::default(),
    ) {
        Ok(image) => image,
        // 表里有、容器里没有 —— 实测 32 条（含 119 → pjf04_19.t32）
        Err(crate::tex_cache::DecodeFailure::Read(_)) => {
            return Err(PortraitMissing::NoAsset {
                name: name.to_string(),
                full_path,
            });
        }
        Err(crate::tex_cache::DecodeFailure::Header(e))
        | Err(crate::tex_cache::DecodeFailure::Pixels(e)) => {
            return Err(PortraitMissing::Decode(e));
        }
    };

    // 拆一遍容器路径只为**校验前缀形态自洽**：拆不出来说明 FACE 段的 PATH
    // 不是容器形态，那是表的问题，要说出来。
    if crate::ui_layout::split_pak_path(&full_path).is_none() {
        return Err(PortraitMissing::NoTable(format!(
            "FACE 段的 PATH 拼不出容器路径：{full_path}"
        )));
    }

    // 结构自校验：实测 254/254 可达样本全是 T32。不是的话说明
    // 「立绘在 gadat031、恒 T32」这条前提出了问题，必须说出来而不是硬画。
    if image.kind.label() != "T32" {
        eprintln!(
            "  ⚠ 立绘 {full_path} 的 magic 是 {}，实测预期 T32（32bpp 直通 alpha）",
            image.kind.label()
        );
    }

    // 不用 `Tbm16Layout`：那是给**背景 TBM 16bpp** 的布局选项（docs/155 起默认已是
    // 原版 Rgb565；docs/165 起 bg.rs 也改用默认选项，不再显式 `Rgb555`）。T32 是
    // 32bpp、alpha 是独立第 4 字节，默认解码路径就是对的。
    Ok(Portrait {
        full_path,
        surface: Arc::clone(&image.surface),
        pos: image.origin,
    })
}

/// 解码结果缓存：**号 → 加载结果**。
///
/// # 为什么缓存「解码结果」而不只是「表」
///
/// 换人是**离散事件**（`\Face` 到达时），但 `sprites()` 每帧都会问一次「该画谁」。
/// 没有缓存就等于每帧重新「查容器 → 解压 700 KB → 解 T32 分块」。
///
/// # 缓存失败结果吗
///
/// 缓存。悬空条目（32 个）每次重查一遍容器只是白白扫 511 条索引；
/// 而且调用方拿到的是同一个 `Err`，日志可以自己决定打几次。
pub struct PortraitCache {
    by_id: HashMap<u32, Result<Portrait, PortraitMissing>>,
}

impl PortraitCache {
    /// 空缓存。
    pub fn new() -> Self {
        Self {
            by_id: HashMap::new(),
        }
    }

    /// 已经缓存了几个号。
    #[allow(
        dead_code,
        reason = "运行期不需要这个数；测试用它验证「同一个号不重复缓存」"
    )]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// 是否一个都还没缓存（配 [`Self::len`]，clippy 的 `len_without_is_empty`）。
    #[allow(dead_code, reason = "与 len 配对；同上，测试用")]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// 取（必要时加载并缓存）。
    pub fn get_or_load(
        &mut self,
        assets: &Assets,
        table: &FaceTable,
        face_id: u32,
    ) -> &Result<Portrait, PortraitMissing> {
        // 先按上限清空再插入：借用检查上比「插完再淘汰」简单，
        // 语义上也够（同屏最多 3 张，清空的代价是下一次重解几张）。
        if !self.by_id.contains_key(&face_id) && self.by_id.len() >= CACHE_LIMIT {
            self.by_id.clear();
        }
        self.by_id
            .entry(face_id)
            .or_insert_with(|| load(assets, table, face_id))
    }
}

impl Default for PortraitCache {
    fn default() -> Self {
        Self::new()
    }
}

/// 某一槽这一帧该做什么（[`PortraitLayer::observe`] 的返回值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAction {
    /// 请求没变 —— 沿用上一帧的贴图。
    Idle,
    /// 这一槽变成空槽（号是 `0`）。调用方必须**不再 push** 这个槽的精灵。
    Hide,
    /// 换成了新号 —— 去加载它（失败时不要置 showing，见 [`PortraitLayer::loaded`]）。
    Load(u32),
}

/// 立绘三槽的显示状态机：**纯数据**，不碰 GPU、不碰资源，所以可以直接单测。
///
/// # 为什么和 [`super::face::FaceLayer`] 一样要拆「请求」和「显示」
///
/// 同一个 bug 在三槽上会放大成三倍：`\Face(221,0,221,0)` 显示中间的人，
/// 下一句 `\Face(221,0,0,0)` 表示中间的人走了 —— 如果只把「请求」记成
/// 空槽却没清「正在显示」，画面上会**继续挂着上一个人**。
///
/// 所以每槽两个字段：`requested[slot]`（驱动要求谁）与 `showing[slot]`
/// （实际加载成功的是谁）。是否 push 精灵**只看 `showing`**。
///
/// # 淡入（`docs/33` §5.4，100 ms）
///
/// 每槽一个剩余时间 `fade_ms[slot]`：`loaded()` 时置 [`FADE_MS`]，
/// `tick()` 递减，[`Self::alpha`] 线性换算成 0..255。
/// 淡入期间**不改变「画谁」**，只改精灵的 alpha —— 所以它不会干扰上面那套状态机。
///
/// # 为什么不用「双缓冲槽位翻转」（`docs/33` §4.3 的 `this+61596`）
///
/// 那是**换装时不闪烁**的优化（新旧两组对象同时存在、旧的淡出）。
/// 原版 `61596` 双缓冲在单缓冲实现里退化为贴图复用：
/// 每槽沿用同一画布（docs/163 起上传走 `upload_cached`，换脸先 acquire 新 key 再
/// free 旧句柄，同一张脸还会命中同一 `TextureId`），画面本来就是连续的一张图，
/// 不存在「旧图先消失再出现新图」的空档。
#[derive(Debug, Clone)]
pub struct PortraitLayer {
    /// 上一次处理过的请求（`0` 已折成 `None`）
    requested: [Option<u32>; SLOT_COUNT],
    /// 当前实际画出来的是谁
    showing: [Option<u32>; SLOT_COUNT],
    /// 每槽剩余的淡入时间（ms），0 = 已完全显示
    fade_ms: [f32; SLOT_COUNT],
    /// 每槽本轮淡入的总时长（ms）
    fade_total_ms: [f32; SLOT_COUNT],
    /// `observe_with_fade` 记录的下一轮加载淡入时长（ms）
    next_fade_ms: [f32; SLOT_COUNT],
}

impl Default for PortraitLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl PortraitLayer {
    /// 全新的一层（三槽全空）。
    pub fn new() -> Self {
        Self {
            requested: [None; SLOT_COUNT],
            showing: [None; SLOT_COUNT],
            fade_ms: [0.0; SLOT_COUNT],
            fade_total_ms: [FADE_MS; SLOT_COUNT],
            next_fade_ms: [FADE_MS; SLOT_COUNT],
        }
    }

    /// 喂进驱动这一帧给的三槽号，返回每槽该做什么（默认换图时淡入）。
    ///
    /// `0` 与 `None` 在这里折成同一个值：两者语义都是「这一槽空着」。
    pub fn observe(&mut self, want: [Option<u32>; SLOT_COUNT]) -> [SlotAction; SLOT_COUNT] {
        self.observe_with_fade(want, true)
    }

    /// 喂进驱动这一帧给的三槽号，并显式指定换图时是否淡入（D1）。
    ///
    /// `\Face` 传 `true`（`a3 != 0` ⇒ 100 ms 淡入）；`\SceneChg` 传 `false`（`a3 == 0` ⇒ 直显）。
    pub fn observe_with_fade(
        &mut self,
        want: [Option<u32>; SLOT_COUNT],
        fade_on_change: bool,
    ) -> [SlotAction; SLOT_COUNT] {
        let mut actions = [SlotAction::Idle; SLOT_COUNT];
        for slot in 0..SLOT_COUNT {
            let target = want[slot].filter(|id| is_visible_id(*id));
            if target == self.requested[slot] {
                continue;
            }
            self.requested[slot] = target;
            // 请求变了 ⇒ 手上那张与请求不再匹配，拿到新的之前不该继续显示旧的。
            // **无论后面走哪条分支，这一步都必须先做**（就是模块文档说的那个 bug）。
            self.showing[slot] = None;
            self.fade_ms[slot] = 0.0;
            self.next_fade_ms[slot] = if fade_on_change { FADE_MS } else { 0.0 };
            actions[slot] = match target {
                None => SlotAction::Hide,
                Some(id) => SlotAction::Load(id),
            };
        }
        actions
    }

    /// 该槽加载（并上传）成功：从现在起画这一张，并按 `observe_with_fade` 记录的时长淡入。
    ///
    /// 只由**成功**路径调用。失败时不调用，`showing` 保持 `None`，
    /// 于是这一槽是空的、上一个人的立绘不会残留。
    pub fn loaded(&mut self, slot: usize, id: u32) {
        let fade_ms = self.next_fade_ms.get(slot).copied().unwrap_or(FADE_MS);
        self.loaded_with_fade(slot, id, fade_ms);
    }

    /// 该槽加载（并上传）成功，并显式指定淡入时长（`0.0` = 直显不淡入）。
    pub fn loaded_with_fade(&mut self, slot: usize, id: u32, fade_ms: f32) {
        if slot >= SLOT_COUNT {
            return;
        }
        let fade_ms = fade_ms.max(0.0);
        self.showing[slot] = Some(id);
        self.fade_ms[slot] = fade_ms;
        self.fade_total_ms[slot] = fade_ms;
    }

    /// 该槽当前是否该画；`Some(id)` = 画这一张。
    pub fn drawable(&self, slot: usize) -> Option<u32> {
        self.showing.get(slot).copied().flatten()
    }

    /// ★ enhancement（回跳对账）：这一槽**保持不变** —— 贴图沿用，alpha 直接满。
    ///
    /// # 与 [`Self::loaded`] / [`Self::loaded_with_fade`] 的差别
    ///
    /// 那两个是「**刚加载成功**」的回执，淡入时长走 `next_fade_ms`；
    /// 本函数是「**这一槽本来就对，什么都不用做**」，所以：
    ///
    /// 1. 顺手把 `requested` 也钉成同一个号 —— 回跳之后 `requested` 可能还停在
    ///    **跳之前**那一刻，不钉的话下一帧 `observe_with_fade` 会把它当成
    ///    「换了号」而重载，正是「回跳时所有立绘闪一下」的来源；
    /// 2. `fade = 0` ⇒ [`Self::alpha`] 立刻 255。倒流不是登场，不该从 0 淡进来。
    ///
    /// 只在**贴图句柄确实还在**时才能调（判据在
    /// [`crate::adv_driver::PageSnapshot::portrait_restore`] 的 `showing` 入参）。
    pub fn keep_direct(&mut self, slot: usize, id: u32) {
        if slot >= SLOT_COUNT {
            return;
        }
        self.requested[slot] = Some(id);
        self.loaded_with_fade(slot, id, 0.0);
    }

    /// ★ enhancement（回跳对账）：把这一槽的请求钉成 `target`，并要求**下次加载不淡入**。
    ///
    /// `target = None` 就是「清槽」（`Hide`）；`Some(id)` 是「等加载」（`Load`）。
    /// 只改状态机，**不碰 GPU**：真正的上传仍由调用方在
    /// `render_portrait` 里做，本函数只是把「请求 / 显示 / 淡入」三件事
    /// 预先摆成**直显**的样子。
    pub fn request_direct(&mut self, slot: usize, target: Option<u32>) {
        if slot >= SLOT_COUNT {
            return;
        }
        self.requested[slot] = target;
        // 与 `observe_with_fade` 的「请求变了 ⇒ 手上那张不再匹配」同一语义：
        // 拿到新的之前不该继续显示旧的。
        self.showing[slot] = None;
        self.fade_ms[slot] = 0.0;
        self.fade_total_ms[slot] = 0.0;
        self.next_fade_ms[slot] = 0.0;
    }

    /// 这一帧所有该画的槽，按 priority 从下到上排好（直接照序 push 即可）。
    ///
    /// 返回 `(slot, id)`。
    pub fn drawables(&self) -> Vec<(usize, u32)> {
        slot_draw_order()
            .into_iter()
            .filter_map(|slot| self.drawable(slot).map(|id| (slot, id)))
            .collect()
    }

    /// 推进淡入计时（`dt_ms` = 这一帧的毫秒数）。
    ///
    /// 只在还能减小的时候写，避免长跑后累积浮点误差（虽然无害）。
    pub fn tick(&mut self, dt_ms: f32) {
        for left in &mut self.fade_ms {
            if *left > 0.0 {
                *left = (*left - dt_ms).max(0.0);
            }
        }
    }

    /// 是否有任意一槽的淡入还没走完（`fade_ms > 0`）。
    ///
    /// 宿主 `AdvScene::busy()` 必须把它算进去（`docs/142`）：淡入的推进源是
    /// `tick()`，而 `tick()` 只在 `animate == true` 的帧里被调；如果这段时间里
    /// 别的时间驱动状态都结束了（例如 `\Face` 之后剧本很快 `End` / `\Wait` 很短 /
    /// UI 被藏起来），帧循环会睡着 ⇒ 立绘**永远停在半透明**。
    /// 只统计「正在显示且还在淡」的槽：`observe_with_fade` / `request_direct`
    /// 换请求时会把 `fade_ms` 清零，`alpha()` 在 `fade_ms == 0` 时恒为 255。
    pub fn fading(&self) -> bool {
        self.showing.iter().zip(self.fade_ms.iter()).any(|(s, &left)| s.is_some() && left > 0.0)
    }

    /// 该槽当前的 alpha（255 = 完全显示）。
    ///
    /// 线性淡入：`alpha = 255 * (1 - 剩余/总时长)`。
    /// 剩余为 0 时**恰好** 255（不是 254），保证「淡入结束」与「不淡入」逐位一致。
    pub fn alpha(&self, slot: usize) -> u8 {
        let Some(&left) = self.fade_ms.get(slot) else {
            return u8::MAX;
        };
        let total = self.fade_total_ms.get(slot).copied().unwrap_or(FADE_MS);
        if left <= 0.0 || total <= 0.0 {
            return u8::MAX;
        }
        let done = 1.0 - left / total;
        (done.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// 该槽记录的请求（诊断/测试用）。
    #[allow(dead_code, reason = "诊断与测试用；运行期只看 drawable()")]
    pub fn requested(&self, slot: usize) -> Option<u32> {
        self.requested.get(slot).copied().flatten()
    }
}

/// 把 [`FaceMissing`] 转成 [`PortraitMissing`]，只用于诊断路径。
///
/// 存在理由：`FaceTable::parse` 的 `NoTable` 错误说的是「MINIFACE 段」，
/// 直接往立绘层的日志里塞会误导。两个 enum 的 `NoTable` 语义相同、文案不同。
#[allow(dead_code, reason = "诊断路径用；把 face 层的错误翻成立绘层的说法")]
pub fn reword(e: &FaceMissing) -> PortraitMissing {
    match e {
        FaceMissing::NoTable(m) => PortraitMissing::NoTable(m.clone()),
        FaceMissing::NoKey(k) => PortraitMissing::NoKey(k.clone()),
        FaceMissing::NoAsset { name, full_path } => PortraitMissing::NoAsset {
            name: name.clone(),
            full_path: full_path.clone(),
        },
        FaceMissing::Decode(m) => PortraitMissing::Decode(m.clone()),
    }
}

/// 调试/日志用：`FACE` 段实际有几条数字键（实测 286）。
///
/// 存在的理由与 [`super::face::FaceTable::face_len`] 相同 —— 它已经是公开 API，
/// 这里只是给立绘层的日志一个不依赖字段名的入口。
///
/// 目前只有测试用它（`real_face_section_is_in_gadat031`）：
/// 运行期的启动日志直接调 `FaceTable::face_len()`，不必再过一层。
#[cfg(test)]
pub fn table_len(table: &FaceTable) -> usize {
    table.face_len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真数据：FACE 段 286 个数字键，前缀 gadat031（与小头像同一个包）。
    #[test]
    fn real_face_section_is_in_gadat031() {
        let Some(t) = real_table() else { return };
        assert_eq!(
            t.prefix(),
            "dat\\gadat031.pak+",
            "FACE 段的 PATH 必须指向 gadat031"
        );
        assert_eq!(table_len(&t), 286, "FACE 段应有 286 个数字键");
    }

    /// **3 个真实 FACE 号端到端**：号 → 文件名 → 容器命中 → 真实尺寸 / 位置。
    ///
    /// 这是本任务验收的核心数据：不用固定尺寸，尺寸和位置**全部**来自资源。
    /// 三张图的尺寸互不相同（376×480 / 276×356 / 230×444），
    /// 正好证明「不能假设固定尺寸、不能缩放」。
    ///
    /// `pos` 是 T32 头的 `posX/posY` —— 原版 `drawY = rc.top` 用的就是它。
    #[test]
    fn real_three_face_ids_resolve_with_real_sizes() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // (FACE 号, 表里的值, 容器内下标, 存储大小, 解压大小, posX, posY, W, H, parts)
        struct FaceCase(u32, &'static str, u32, u32, u32, i32, i32, u32, u32, u32);
        let cases = [
            FaceCase(221, "pjf07_01.t32", 336, 210_297, 722_032, 109, 0, 376, 480, 4),
            FaceCase(271, "pjf11_01.t32", 216, 121_756, 393_136, 164, 124, 276, 356, 4),
            FaceCase(46, "pjf02_29.t32", 479, 135_936, 408_552, 205, 36, 230, 444, 2),
        ];

        let arch = fmt_hub::HubArchive::open(&fmt_hub::data_dir(), 31)
            .expect("gadat031.pak 应能打开（大立绘与小头像同包）");

        for FaceCase(id, want_name, want_index, want_stored, want_decomp, px, py, w, h, parts) in
            cases
        {
            let name = t
                .lookup_face(id)
                .unwrap_or_else(|| panic!("FACE {id} 应能查到"));
            assert_eq!(name, want_name, "FACE {id} 的文件名（表里给什么用什么）");

            let full = t.full_path(name);
            assert_eq!(full, format!("dat\\gadat031.pak+{want_name}"));

            // ① 容器号必须是 31
            let (pak, entry) = crate::ui_layout::split_pak_path(&full).expect("应能拆出容器");
            assert_eq!(pak, 31, "FACE {id} 的容器号");
            assert_eq!(entry, want_name);

            // ② 容器内下标 + 存储大小（读索引，不经过解压）
            let hash = nametable::filehash(name);
            let rec = arch
                .find_by_hash(hash)
                .unwrap_or_else(|| panic!("FACE {id}（{name}）应在 gadat031 里"));
            let index = arch
                .entries()
                .iter()
                .position(|e| e.hash == rec.hash)
                .expect("下标应可定位");
            assert_eq!(index as u32, want_index, "FACE {id}（{name}）的容器内下标");
            assert_eq!(rec.size, want_stored, "FACE {id}（{name}）的存储大小");

            // ③ 真的读得出来，解压后大小对
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("FACE {id}（{name}）应能读到：{e}"));
            assert_eq!(bytes.len() as u32, want_decomp, "FACE {id} 的解压后大小");

            // ④ 头里的尺寸/位置/优先级（原版 GetRect 与 SetPriority 的来源）
            let hdr = fmt_image::Header::parse(&bytes).expect("头应能解析");
            assert_eq!(hdr.kind.label(), "T32", "FACE {id} 必须是 T32");
            assert_eq!((hdr.width, hdr.height), (w, h), "FACE {id} 头里的真实尺寸");
            assert_eq!((hdr.pos_x, hdr.pos_y), (px, py), "FACE {id} 头里的绘制位置");
            assert_eq!(hdr.priority, 1280, "FACE {id} 的 priority");
            assert_eq!(hdr.parts, parts, "FACE {id} 的分块数");

            // ⑤ 端到端：load 走通，尺寸/位置与头一致
            let p = load(&assets, &t, id).unwrap_or_else(|e| panic!("FACE {id} 应能加载：{e}"));
            assert_eq!(p.full_path, full);
            assert_eq!(p.size(), (w, h));
            assert_eq!(p.pos, (px, py));
            assert_eq!(p.surface.pixels.len(), (w * h * 4) as usize);
        }
    }

    /// **`posY + H == 480` 在 253/254 上成立，440 是例外** —— 垂直对齐的数据依据。
    ///
    /// # 这条测试在钉什么
    ///
    /// 任务书最初建议「立绘贴屏幕底边：`y = 480 - h`」。实测说明那是**近似**：
    /// 原版 `drawY = rc.top`（头的 `posY`），而画师摆图时绝大多数让脚贴底边，
    /// 于是 `posY` 恰好等于 `480 - h`。用 `posY` 才是原语义。
    ///
    /// 唯一例外 `FACE 440 pjf51_01.t32`（`posY=43, H=414 → 457`）是**决定性的**：
    /// 它证明「`480 - h`」不是公式，否则这一张会画低 23 px。
    #[test]
    fn real_face_headers_are_bottom_aligned_with_one_outlier() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut reachable = 0usize;
        let mut bottom = 0usize;
        let mut outliers = Vec::new();
        // 键是三位的稀疏号；FACE 段实测最大键 751，扫到 999 足够且不会漏
        for id in 1..=999u32 {
            let Ok(p) = load(&assets, &t, id) else {
                continue;
            };
            reachable += 1;
            let (_, h) = p.size();
            let bottom_y = p.pos.1 + h as i32;
            if bottom_y == 480 {
                bottom += 1;
            } else {
                outliers.push((id, p.full_path.clone(), p.pos.1, h, bottom_y));
            }
        }

        assert_eq!(reachable, 254, "实测 254 个可达 FACE");
        assert_eq!(bottom, 253, "253 个满足 posY+H==480");
        assert_eq!(outliers.len(), 1, "只有 1 个例外");
        let (id, path, py, h, sum) = &outliers[0];
        assert_eq!(*id, 440, "例外是 FACE 440");
        assert!(path.ends_with("pjf51_01.t32"), "实际路径 {path}");
        assert_eq!((*py, *h, *sum), (43, 414, 457), "440 的真实 posY/H");
    }

    /// **悬空条目降级不 panic**：实测 32 个。
    ///
    /// 按真实引用挑：全库唯一被引用的悬空号是 `119 → pjf04_19.t32`。
    /// 再加两个形态不同的（`002` 首字母大写族、`435` 高位号）。
    #[test]
    fn real_dangling_face_ids_degrade_without_panic() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // 表里确实有键，值是形态正常的 .t32
        assert_eq!(t.lookup_face(119), Some("pjf04_19.t32"));
        match load(&assets, &t, 119) {
            Err(e @ PortraitMissing::NoAsset { .. }) => {
                assert!(e.is_expected_absence(), "这是数据现状，应可安静降级");
                let msg = e.to_string();
                assert!(
                    msg.starts_with("表里有 dat\\gadat031.pak+"),
                    "报错要说清取的是哪个包里的哪一条，实际 {msg:?}"
                );
                assert!(
                    msg.contains("容器里找不到"),
                    "报错要区分「找不到」与「解码失败」，实际 {msg:?}"
                );
            }
            other => panic!("FACE 119 应是 NoAsset，实际 {other:?}"),
        }

        // 同族：32 个悬空里再抽几个，全部必须可降级
        for id in [2u32, 3, 48, 435] {
            let raw = t.lookup_face(id).expect("这些键在表里存在");
            assert!(raw.ends_with(".t32"), "FACE {id} 的值应是 .t32，实际 {raw:?}");
            let got = load(&assets, &t, id).expect_err("容器里没有，必须报缺");
            assert!(got.is_expected_absence(), "FACE {id} 应可降级，实际 {got:?}");
            assert!(!got.to_string().is_empty(), "降级不等于静默");
        }
    }

    /// `000` 不是键；表里没有的号 → `NoKey`，不是 panic。
    ///
    /// `\Face` 的三个槽各自独立判断 0：`\Face(221,0,221,0)` 里
    /// arg2/arg4 就是 `0`（空槽），**不是错误**。
    #[test]
    fn zero_and_unknown_ids_are_reported_misses() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        assert_eq!(t.lookup_face(0), None, "FACE 的键从 001 起，没有 000");
        assert!(!is_visible_id(0), "0 = 空槽，不是错误");
        assert!(is_visible_id(221), "221 是真实立绘号");

        for id in [0u32, 999, 1000, u32::MAX] {
            match load(&assets, &t, id) {
                Err(e @ PortraitMissing::NoKey(_)) => {
                    assert!(e.is_expected_absence(), "{id} 查不到也属可降级");
                    assert_eq!(e.to_string(), format!("Face.tbl:[FACE] 里没有键 {id:03}"));
                }
                other => panic!("FACE {id} 应是 NoKey，实际 {other:?}"),
            }
        }
    }

    /// **槽位 x = posX + {-160, 0, +160}**，y = posY —— 三槽位置。
    ///
    /// 用真实 FACE 221（`posX=109, posY=0, W=376`）验证：
    /// slot0 的左边是 **-51**（半个身子出画面），slot2 的右边是 **645**（出右边）——
    /// 这是**预期**的，原版就是靠窗口裁切，不是算错了。
    #[test]
    fn slot_origin_uses_header_pos_plus_offset() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let p = load(&assets, &t, 221).expect("FACE 221 应能加载");
        assert_eq!(p.pos, (109, 0));
        assert_eq!(p.size(), (376, 480));

        // 三槽
        assert_eq!(p.slot_origin(0), Some((-51.0, 0.0)), "109-160");
        assert_eq!(p.slot_origin(1), Some((109.0, 0.0)), "109+0");
        assert_eq!(p.slot_origin(2), Some((269.0, 0.0)), "109+160");
        // y 三槽相同（drawY = rc.top，与槽无关）
        for slot in 0..SLOT_COUNT {
            assert_eq!(p.slot_origin(slot).expect("槽内").1, p.pos.1 as f32);
        }
        // 越界槽 → None，不是 panic、也不是猜一个位置
        assert_eq!(p.slot_origin(3), None);

        // 一张窄且靠右的图：slots 都不出左边界
        let q = load(&assets, &t, 271).expect("FACE 271 应能加载");
        assert_eq!(q.pos, (164, 124));
        assert_eq!(q.slot_origin(0), Some((4.0, 124.0)), "164-160");
    }

    /// 推入顺序按 priority `{3,1,5}` 升序 → `槽1 → 槽0 → 槽2`。
    ///
    /// 这条是「重叠时谁挡住谁」的依据。顺序写错在单人场面看不出来，
    /// 三人同屏才暴露，所以必须由测试钉住。
    #[test]
    fn draw_order_follows_priority_not_left_to_right() {
        assert_eq!(SLOT_DX, [-160, 0, 160], "x 偏移按左右");
        assert_eq!(
            SLOT_PRIORITY_OFFSET,
            [3, 1, 5],
            "priority 偏移不是按左右递增（docs/33 §6.6）"
        );
        // priority 升序 = 从下往上
        assert_eq!(
            slot_draw_order(),
            [1, 0, 2],
            "槽1(1) 最下 → 槽0(3) → 槽2(5) 最上"
        );
        // 与「按位置左到右」必须不同，否则这条测试没有区分力
        assert_ne!(slot_draw_order(), [0, 1, 2]);
    }

    /// `blit_into`：立绘落在画布左上角，右下角全透明，且**会清掉上一张的残留**。
    ///
    /// # 这条测的是脏边
    ///
    /// 画布跨立绘复用。上一位宽 475、这一位宽 207 时，若不清零，
    /// 右边会残留上一张的像素 —— 画面上就是**人物右边缘拖一条彩色脏边**。
    #[test]
    fn blit_keeps_top_left_and_clears_the_rest() {
        let p = Portrait {
            full_path: "test.pjf".into(),
            surface: Arc::new(fmt_image::Surface {
                width: 2,
                height: 2,
                pixels: vec![
                    255, 0, 0, 255, 0, 255, 0, 255, // 第一行：红、绿
                    0, 0, 255, 255, 1, 2, 3, 4, // 第二行：蓝、半透明
                ],
            }),
            pos: (10, 20),
        };
        let (cw, ch) = (4u32, 3u32);
        let mut canvas = vec![9u8; (cw * ch * 4) as usize]; // 先填垃圾，验证会被清掉

        assert!(p.blit_into(&mut canvas, cw, ch), "2x2 应能放进 4x3");

        let px = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * cw + x) * 4) as usize;
            [canvas[i], canvas[i + 1], canvas[i + 2], canvas[i + 3]]
        };
        // 左上角 2x2 是原像素，坐标没被翻或偏移
        assert_eq!(px(0, 0), [255, 0, 0, 255], "第一行第一列：红");
        assert_eq!(px(1, 0), [0, 255, 0, 255], "第一行第二列：绿");
        assert_eq!(px(0, 1), [0, 0, 255, 255], "第二行第一列：蓝");
        assert_eq!(px(1, 1), [1, 2, 3, 4], "alpha 直通，不被改动");
        // 画布其余部分是**全透明**（不是垃圾值 9）
        assert_eq!(px(2, 0), [0, 0, 0, 0], "右边多出来的列必须透明");
        assert_eq!(px(0, 2), [0, 0, 0, 0], "下边多出来的行必须透明");
        assert_eq!(px(3, 2), [0, 0, 0, 0]);

        // 放不下 → false（不画错位的图）
        assert!(
            !p.blit_into(&mut canvas, 1, 3),
            "2 宽的图放不进 1 宽画布"
        );
        // 缓冲区不够 → false，不 panic
        let mut small = vec![0u8; 4];
        assert!(!p.blit_into(&mut small, cw, ch), "缓冲区太小应返回 false");
    }

    /// **真实立绘的 `blit_into` 到固定画布**：不越界、不缩放、像素逐点一致。
    ///
    /// 用最大的一张（376×480）验 480×480 画布装得下，
    /// 并且画布右上角（立绘没覆盖到的 104 列）是全透明的。
    #[test]
    fn real_portrait_blits_into_fixed_canvas_without_scaling() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let p = load(&assets, &t, 221).expect("FACE 221 应能加载");
        let (w, h) = p.size();
        assert!(w <= CANVAS_WIDTH, "{w} 应不大于画布宽 {CANVAS_WIDTH}");
        assert!(h <= CANVAS_HEIGHT, "{h} 应不大于画布高 {CANVAS_HEIGHT}");

        let mut canvas = vec![0u8; (CANVAS_WIDTH * CANVAS_HEIGHT * 4) as usize];
        assert!(p.blit_into(&mut canvas, CANVAS_WIDTH, CANVAS_HEIGHT));

        // 逐点抽样：画布左上角 (x,y) 必须等于原图 (x,y) —— **没有缩放**
        for (x, y) in [(0u32, 0u32), (5, 7), (100, 200), (w - 1, h - 1)] {
            let si = ((y * w + x) * 4) as usize;
            let di = ((y * CANVAS_WIDTH + x) * 4) as usize;
            assert_eq!(
                &canvas[di..di + 4],
                &p.surface.pixels[si..si + 4],
                "({x},{y}) 处像素应原样搬过去"
            );
        }
        // 立绘右侧那条（w..CANVAS_WIDTH）必须透明
        let di = ((10 * CANVAS_WIDTH + w) * 4) as usize;
        assert_eq!(&canvas[di..di + 4], &[0, 0, 0, 0], "超宽部分应透明");

        // 内容自检：不是全透明也不是纯色（否则「显示立绘」等于没做）
        let opaque = canvas.chunks_exact(4).filter(|p| p[3] == 255).count();
        let total = (w * h) as usize;
        assert!(
            opaque > total / 3,
            "立绘主体应大面积不透明，实测 {opaque}/{total}"
        );
    }

    /// 状态机：三槽**各自独立** —— 一个槽变化不影响另外两槽。
    ///
    /// 真实形态 `\Face(221,0,221,0)`：arg2=0（槽0 空）、arg3=221（槽1 有人）、arg4=0。
    #[test]
    fn layer_tracks_three_slots_independently() {
        let mut layer = PortraitLayer::new();
        // 起手全空
        for slot in 0..SLOT_COUNT {
            assert_eq!(layer.drawable(slot), None);
        }

        // 「只有中间站人」
        let actions = layer.observe([None, Some(221), None]);
        assert_eq!(
            actions,
            [SlotAction::Idle, SlotAction::Load(221), SlotAction::Idle],
            "只有槽1 需要加载"
        );
        // 加载成功前不该画
        assert_eq!(layer.drawable(1), None);
        layer.loaded(1, 221);
        assert_eq!(layer.drawable(1), Some(221));
        assert_eq!(layer.drawable(0), None, "槽0 不该被连带显示");
        assert_eq!(layer.drawable(2), None, "槽2 不该被连带显示");

        // 三个槽全换：一次 observe 出三个动作
        let actions = layer.observe([Some(141), Some(223), Some(501)]);
        assert_eq!(
            actions,
            [
                SlotAction::Load(141),
                SlotAction::Load(223),
                SlotAction::Load(501)
            ]
        );
        // 三个都还没加载成功 → 都不该画（旧的不残留）
        for slot in 0..SLOT_COUNT {
            assert_eq!(layer.drawable(slot), None, "换人期间不该继续画旧图");
        }
        layer.loaded(0, 141);
        layer.loaded(1, 223);
        layer.loaded(2, 501);
        assert_eq!(layer.drawable(0), Some(141));
        assert_eq!(layer.drawable(1), Some(223));
        assert_eq!(layer.drawable(2), Some(501));

        // 中间那个走了：只有槽1 变 Hide，另两槽 Idle 且继续画
        let actions = layer.observe([Some(141), None, Some(501)]);
        assert_eq!(
            actions,
            [SlotAction::Idle, SlotAction::Hide, SlotAction::Idle]
        );
        assert_eq!(
            layer.drawable(1),
            None,
            "★ \\Face 之后槽1 不能再画上一个人"
        );
        assert_eq!(layer.drawable(0), Some(141), "槽0 不受影响");
        assert_eq!(layer.drawable(2), Some(501), "槽2 不受影响");

        // 同一请求重复到达 → 全 Idle（不能每帧重载）
        assert_eq!(
            layer.observe([Some(141), None, Some(501)]),
            [SlotAction::Idle; SLOT_COUNT]
        );
    }

    /// `0` 与 `None` 折叠成同一状态；加载失败的槽不残留旧图。
    ///
    /// 与 [`super::face`] 里那个 bug 同源，三槽放大三倍：
    /// `\Face(221,0,221,0)` 之后来 `\Face(221,0,119,0)`，
    /// 119 是悬空号 → 槽1 必须**空**，而不是继续挂 221。
    #[test]
    fn layer_folds_zero_with_none_and_clears_on_failed_load() {
        let mut layer = PortraitLayer::new();
        assert_eq!(layer.observe([None; 3]), [SlotAction::Idle; 3]);
        assert_eq!(
            layer.observe([Some(0); 3]),
            [SlotAction::Idle; 3],
            "Some(0) 与 None 必须等价"
        );

        layer.observe([None, Some(221), None]);
        layer.loaded(1, 221);
        assert_eq!(layer.drawable(1), Some(221));

        // 换到悬空号 119：observe 说要 Load，但加载**失败**（不调 loaded）
        assert_eq!(
            layer.observe([None, Some(119), None]),
            [SlotAction::Idle, SlotAction::Load(119), SlotAction::Idle]
        );
        assert_eq!(
            layer.drawable(1),
            None,
            "★ 加载失败时不能把上一个人的立绘继续画着"
        );

        // 再变成空槽：依然空
        assert_eq!(
            layer.observe([None; 3])[1],
            SlotAction::Hide,
            "从 Some(119) 到 None 是 Hide（请求确实变了）"
        );
        assert_eq!(layer.drawable(1), None);
    }

    /// `drawables()` 按 priority 顺序返回，且跳过空槽。
    #[test]
    fn drawables_returns_only_showing_slots_in_priority_order() {
        let mut layer = PortraitLayer::new();
        assert!(layer.drawables().is_empty(), "全空时没有可画的");

        layer.observe([Some(1), Some(2), Some(3)]);
        layer.loaded(0, 1);
        layer.loaded(1, 2);
        layer.loaded(2, 3);
        // priority: 槽1(1) < 槽0(3) < 槽2(5)
        assert_eq!(layer.drawables(), vec![(1, 2), (0, 1), (2, 3)]);

        // 只留槽2
        layer.observe([None, None, Some(3)]);
        layer.loaded(2, 3);
        assert_eq!(layer.drawables(), vec![(2, 3)]);
    }

    /// 淡入：100 ms 线性到 255，且**剩余为 0 时精确等于 255**。
    ///
    /// `docs/33` §5.4：立绘淡入 100 ms（背景 600 ms）。
    #[test]
    fn fade_ramps_to_full_over_100ms() {
        assert_eq!(FADE_MS, 100.0, "立绘淡入 100ms");

        let mut layer = PortraitLayer::new();
        layer.observe([None, Some(221), None]);
        layer.loaded(1, 221);

        // 刚加载：alpha 0（还没露出来）
        assert_eq!(layer.alpha(1), 0, "刚加载时应完全透明");
        // 过半：约 128
        layer.tick(50.0);
        assert_eq!(layer.alpha(1), 128, "50ms 时约一半");
        // 走完：恰好 255
        layer.tick(50.0);
        assert_eq!(layer.alpha(1), 255, "★ 100ms 后必须精确是 255，不是 254");
        // 继续 tick 不应该越界或回退
        layer.tick(1000.0);
        assert_eq!(layer.alpha(1), 255);

        // 不显示（空槽、加载失败）时 alpha 也不该影响画不画
        assert_eq!(layer.alpha(0), 255, "空槽 alpha 无意义，取满值");
    }

    /// 淡入到一半时**换人**：淡入必须从头开始，不能沿用上一位的进度。
    ///
    /// 不做这一步的症状：换了个人，淡入只剩最后 10% —— 新人物「啪」地出现，
    /// 看起来像没有淡入。
    #[test]
    fn fade_restarts_when_the_person_changes_mid_fade() {
        let mut layer = PortraitLayer::new();
        layer.observe([None, Some(221), None]);
        layer.loaded(1, 221);
        layer.tick(90.0);
        assert_eq!(layer.alpha(1), 230, "已快满了");
        assert_eq!(layer.drawable(1), Some(221));

        // 换人
        assert_eq!(
            layer.observe([None, Some(271), None]),
            [SlotAction::Idle, SlotAction::Load(271), SlotAction::Idle]
        );
        layer.loaded(1, 271);
        assert_eq!(layer.alpha(1), 0, "★ 换人后淡入必须从头开始");
        assert_eq!(layer.drawable(1), Some(271));

        layer.tick(100.0);
        assert_eq!(layer.alpha(1), 255);
    }

    /// **三槽从有值变成全空时，三个槽都要消失**（`\SceneChg(...,0,0,0)` 的语义）。
    ///
    /// # 为什么这条特别重要
    ///
    /// 机器码（`tools/disasm.py`，详见 `adv_driver::parse_scene_chg_slots` 文档）
    /// 证明 `sub_4266F0` 是**先无条件关旧对象、再读槽值**，
    /// 所以全 0 的结果是「清空」而不是「沿用」。
    /// 实测 1283/1306 次 `\SceneChg` 就是全 0 —— 也就是**几乎每一次换背景**。
    ///
    /// 若实现成「沿用」，症状是：换场景后上一个人还杵在画面上，
    /// 而且因为 `requested` 没变，下一句 `\Face` 若不改这一槽也不会纠正它。
    #[test]
    fn layer_clears_all_slots_when_request_becomes_zero() {
        let mut layer = PortraitLayer::new();

        // 先摆三个人
        assert_eq!(
            layer.observe([Some(141), Some(223), Some(107)]),
            [
                SlotAction::Load(141),
                SlotAction::Load(223),
                SlotAction::Load(107)
            ]
        );
        layer.loaded(0, 141);
        layer.loaded(1, 223);
        layer.loaded(2, 107);
        assert_eq!(layer.drawables(), vec![(1, 223), (0, 141), (2, 107)]);

        // \SceneChg(...,0,0,0) → 三槽全清
        assert_eq!(
            layer.observe([None; SLOT_COUNT]),
            [SlotAction::Hide; SLOT_COUNT],
            "★ 三槽全 0 必须是 Hide（清空），三个槽都要报"
        );
        assert!(
            layer.drawables().is_empty(),
            "★ 清空后不该再有任何槽可画，实际 {:?}",
            layer.drawables()
        );
        for slot in 0..SLOT_COUNT {
            assert_eq!(layer.drawable(slot), None, "槽{slot} 必须空");
        }

        // 再来人时能重新加载（清空不是「锁死」）
        assert_eq!(
            layer.observe([None, Some(271), None]),
            [SlotAction::Idle, SlotAction::Load(271), SlotAction::Idle]
        );
        layer.loaded(1, 271);
        assert_eq!(layer.drawables(), vec![(1, 271)]);
    }

    /// 缓存：同一个号只加载一次，超过上限会被清空（有界）。
    ///
    /// 「不重复加载」用**失败结果**观测最简单：悬空号 119 每次重查
    /// 都要扫一遍容器；缓存后 `len()` 不再增长。
    #[test]
    fn cache_is_bounded_and_reuses_entries() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut cache = PortraitCache::new();
        assert!(cache.is_empty());
        assert!(cache.get_or_load(&assets, &t, 221).is_ok());
        assert_eq!(cache.len(), 1);
        // 同一个号再来两次：不新增
        assert!(cache.get_or_load(&assets, &t, 221).is_ok());
        assert!(cache.get_or_load(&assets, &t, 221).is_ok());
        assert_eq!(cache.len(), 1, "同一个号不应重复缓存");

        // 失败结果也缓存
        assert!(cache.get_or_load(&assets, &t, 119).is_err());
        assert_eq!(cache.len(), 2, "失败结果也应进缓存");

        // 超过上限 → 有界，不会无上限增长
        for id in [271u32, 46, 94, 440, 101, 185] {
            cache.get_or_load(&assets, &t, id);
        }
        assert!(cache.len() <= CACHE_LIMIT, "缓存不应超过 {CACHE_LIMIT}");
    }

    /// D1：`loaded_with_fade(slot, id, 0.0)` 与 `observe_with_fade(..., false)` 必须当帧完全不透明。
    #[test]
    fn slot_loaded_with_fade_ms_zero_is_immediately_opaque() {
        let mut layer = PortraitLayer::new();
        assert_eq!(
            layer.observe_with_fade([Some(221), None, None], false),
            [SlotAction::Load(221), SlotAction::Idle, SlotAction::Idle]
        );
        layer.loaded(0, 221);
        assert_eq!(layer.alpha(0), u8::MAX, "SceneChg 路径（fade_on_change=false）当帧即 255");

        layer.loaded_with_fade(1, 271, 0.0);
        assert_eq!(layer.alpha(1), u8::MAX, "loaded_with_fade(..., 0.0) 当帧即 255");
    }

    // ------------------------------------------------------------ 辅助

    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    fn real_table() -> Option<FaceTable> {
        let a = real_assets()?;
        a.read_path("Face.tbl")
            .ok()
            .and_then(|b| FaceTable::parse(&b).ok())
    }

    /// docs/154：同一张立绘第二次 `load_in` 命中解码 LRU（同一 `Arc`、miss 不增）。
    #[test]
    fn real_second_load_portrait_hits_decode_cache() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = load_in(&mut cache, &assets, &t, 221).expect("FACE 221");
        let s1 = cache.stats();
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1), "首次必须真解码一次");
        let b = load_in(&mut cache, &assets, &t, 221).expect("FACE 221 again");
        let s2 = cache.stats();
        assert!(
            Arc::ptr_eq(&a.surface, &b.surface),
            "第二次同一张立绘必须命中缓存（同一个 Arc，不再 read+decode）"
        );
        assert_eq!(s2.misses, s1.misses, "第二次不得再 miss");
        assert_eq!(s2.hits, s1.hits + 1);
        assert_eq!(a.pos, b.pos, "头内坐标（origin）必须来自缓存项");
        assert_eq!(a.size(), b.size());
        assert!(a.surface.pixels.len() > 1024, "像素仍完整");
        // `Portrait` 的 `Clone` 现在只克隆 `Arc`（docs/154）：指针相同、不再拷像素。
        let c = a.clone();
        assert!(Arc::ptr_eq(&a.surface, &c.surface));
    }
}
