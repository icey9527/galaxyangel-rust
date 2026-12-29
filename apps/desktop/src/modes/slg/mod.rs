//! SLG（战斗，director type 2）的 **M1 最小闭环开发占位**（docs/177）。
//!
//! 原版 `slg`（0x3ACC 字节、ctor `0x4164D0`）是 3D 太空舰队战；本模块的 M1 只做
//! `mp01_1_1` 的最小可闭环子集（2D/无头占位、简化战斗规则），**不是 1:1 实现**。
//! （2026-12-20 更新，docs/184）：`SlgScene::sprites(Renderer)` 已把**真实 3D 背景**接进来——
//! 真实 au 帧单位位置、`fmt-x` 真模型/贴图、原版 cam1 首帧相机、真实 Light 帧灯光方向；
//! 2026-12-20（docs/186/187）：真实 aa 小行星背景（0x0111 30 / 0x0121 160 实例）与
//! `SLGF_32` 真实 HUD 首帧确定项第一版（`hud.rs` + `render.rs::build_real_hud`）已接入；
//! M1 规则仍是占位，左上角只留一小块 M1 占位规则护栏标签；HUD 加载失败回退紧凑 M1 占位
//! 护栏条；无 GPU/3D 失败回退旧 2D 占位画面。2026-12-20（docs/188）：相机输入第一版
//! （方向键旋转 / 滚轮缩放 / pgcpad1·0 鼠标拖动旋转平移）已接 `SlgScene::handle`；
//! `C` 切机位、小键盘 2/4/6/8/±、Space/选机/指令键仍待原始键码事件接入。实现见 `real3d.rs`/`hud.rs`。
//! 公共契约见本文件底部（由 integration 层 `AdvScene` 使用）。
//!
//! 本文件中的类型是给 driver 层与结算画面共用的稳定契约，实现细节由
//! `impl-slg-m1-scene` 填充。

#![allow(dead_code)]

mod hud;
/// docs/227 §1–2：无避碰单舰真实移动子集。
///
/// docs/254：门从 `debug-tools` 收窄到 **`slg-real`** —— 这一层是**纯规则/纯计算**
/// （`489E50` 三状态机 + `47DBB0` 转向油门 + `47EAA0` 宏观步 + `455C20` 位移），
/// 默认构建（`debug-tools` ⇒ `slg-real`）逐字不变；`--no-default-features` 构建里
/// 它仍然不存在（发布版不带真实规则）。默认可玩流程的 MU101→MU201 接近步
/// （`scene.rs::m1_real_approach_step`）用它，`--cam-script m2approach` 也用它。
#[cfg(feature = "slg-real")]
#[path = "move.rs"]
mod r#move;
/// docs/230 §1：WE200 普通武器火控候选子集（仅 debug-tools 的 `--cam-script m2approach`）。
#[cfg(feature = "slg-real")]
#[path = "weapon.rs"]
mod weapon;
/// docs/232 §1：WE200 实弹飞行 / 目标真实模型包围球近似命中 / 4751E0 伤害（仅 debug-tools 的 m2approach）。
#[cfg(feature = "slg-real")]
#[path = "weapon_shot.rs"]
mod weapon_shot;
mod render;
mod real3d;
mod rules;
mod scene;
mod settle;
#[cfg(test)]
mod tests;

pub(crate) use scene::SlgScene;
#[cfg(feature = "debug-tools")]
pub(crate) use scene::SlgSfxEvent;
#[cfg(feature = "debug-tools")]
pub(crate) use scene::M2ApproachSnapshot;
#[cfg(feature = "debug-tools")]
pub(crate) use scene::{M2BATTLE_FINISH_AT, M2BATTLE_PAIRS};
#[cfg(feature = "debug-tools")]
pub(crate) use scene::{M2APPROACH_WE200_FIRE_SHOT_DELAY, M2APPROACH_WE200_HIT_SHOT_DELAY};
#[cfg(feature = "debug-tools")]
pub(crate) use scene::{
    M2HEAVY_WE202_FIRE_SHOT_DELAY, M2HEAVY_WE202_FLIGHT_SHOT_DELAY, M2HEAVY_WE202_HIT_SHOT_DELAY,
};
/// docs/251：`--cam-script m2realjudge` 的 `--time-scale N` 上限（调试加速，非原版）。
#[cfg(feature = "debug-tools")]
pub(crate) use scene::MAX_TIME_SCALE;

/// `P+0xCC98` 的 196 字节结果块（docs/175 §3/§5）：`count` + `arrA..arrF` 各 8 个 u32。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SlgResultSoa {
    pub count: u32,
    pub arr_a: [u32; 8],
    pub arr_b: [u32; 8],
    pub arr_c: [u32; 8],
    pub arr_d: [u32; 8],
    pub arr_e: [u32; 8],
    pub arr_f: [u32; 8],
}

impl Default for SlgResultSoa {
    fn default() -> Self {
        Self {
            count: 0,
            arr_a: [0; 8],
            arr_b: [0; 8],
            arr_c: [0; 8],
            arr_d: [0; 8],
            arr_e: [0; 8],
            arr_f: [0; 8],
        }
    }
}

impl SlgResultSoa {
    /// 196B 布局：`+0x00` count、`+0x04` arrA、`+0x24` arrB、`+0x44` arrC、`+0x64` arrD、`+0x84` arrE、`+0xA4` arrF。
    pub fn to_bytes(&self) -> [u8; 196] {
        let mut b = [0u8; 196];
        b[0..4].copy_from_slice(&self.count.to_le_bytes());
        for (k, arr) in [
            self.arr_a,
            self.arr_b,
            self.arr_c,
            self.arr_d,
            self.arr_e,
            self.arr_f,
        ]
        .iter()
        .enumerate()
        {
            let base = 4 + k * 32;
            for (i, v) in arr.iter().enumerate() {
                b[base + i * 4..base + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }

    pub fn from_bytes(b: &[u8; 196]) -> Self {
        let mut out = Self::default();
        out.count = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let mut arrs = [[0u32; 8]; 6];
        for (k, arr) in arrs.iter_mut().enumerate() {
            let base = 4 + k * 32;
            for (i, v) in arr.iter_mut().enumerate() {
                *v = u32::from_le_bytes([
                    b[base + i * 4],
                    b[base + i * 4 + 1],
                    b[base + i * 4 + 2],
                    b[base + i * 4 + 3],
                ]);
            }
        }
        out.arr_a = arrs[0];
        out.arr_b = arrs[1];
        out.arr_c = arrs[2];
        out.arr_d = arrs[3];
        out.arr_e = arrs[4];
        out.arr_f = arrs[5];
        out
    }
}

/// 胜利回写包（`AdvScene` → `AdvDriver::note_slg_victory`，docs/175 §7.3/§8）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SlgVictoryWrite {
    /// `P+0xCC98`（196B，runtime only，不落盘）。
    pub soa: SlgResultSoa,
    /// `ctx+13448+16i` → 记录 `[i].dword9`（本场）与 `dword10 += a_i`（累计得分），i=0..5。
    pub a_i: [u32; 5],
    /// `ctx+13436+16i` → 记录 `[i].dword11 += b_i`（累积击坠），i=0..5。
    pub b_i: [u32; 5],
    /// 加到 `P+712`（blob dword19，TOTAL 累计得分）。
    pub score_total: u32,
    /// 加到 `P+720`（blob dword21，TOTAL 累积击坠）。
    pub kill_total: u32,
}

/// SLG 收尾后请求的下一节点类型（docs/175 §7.1：type 17 / 3 / 1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlgOutcome {
    /// type 1：ADV（`STAGE #26 == 0`，如 `mp01_1_1`）——用 `w101` 快照跳下一章。
    Advance,
    /// type 3：`slg_result` 结算画面（`#26 != 0`）。
    Result,
    /// type 17：game over（失败）。
    GameOver,
}
