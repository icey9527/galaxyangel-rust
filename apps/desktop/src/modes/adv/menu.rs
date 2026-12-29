//! 菜单态：`Esc` 第④级（`adv+0x13C = 1`）进去的那个暂停菜单。
//!
//! # `adv+0x13C` 到底是什么 —— 已确认是「请求去菜单」
//!
//! 它不是「禁止推进」，也不是 UI 标志。**它有两个消费者，都调同一个函数。**
//! 机器码见 [`docs/31-输入映射.md`] §3.2 与 [`docs/58`] §5：
//!
//! ```asm
//! ; ---- 写点：ADV 的 Esc 第④级 ----
//! 00423C55  cmp eax, 5 / je                  ; state ∈ {5,6}?
//! 00423C5A  cmp eax, 6 / jne 0x423C72
//! 00423C5F  mov eax, [esi+0x148]
//! 00423C65  cmp dword [eax+0x34], 3          ; 且 [txt+0x34] == 3
//! 00423C6B  mov byte [esi+0x13c], 1          ; ★ 置「请求去菜单」
//!
//! ; ---- 消费者 1：sub_424970（ADV 每帧 state 3）----
//! 00424CC2  mov eax, [ebp+0x134]             ; 当前状态
//! 00424CCD  cmp eax, 3 / jne 0x424CF1
//! 00424CD1  cmp byte [ebp+0x13c], bl         ; 13C != 0 ?
//! 00424CD7  je 0x424CF1
//! 00424CDB  call sub_4290F0                  ; ★ 真的进菜单
//!
//! ; ---- 消费者 2：sub_428830 ----
//! 004288A6  mov al, byte [esi+0x13c]
//! 004288AC  test al, al / je 0x4288BE
//! 004288B2  call sub_4290F0                  ; ★ 同一条出口
//! ```
//!
//! # `sub_4290F0` 写的是「模式四元组」→ 场景 16 = `menu`
//!
//! ```asm
//! 00429137  mov dl, [ebp+0x13d]    ; 另一个字节（0 = 普通入口）
//! 00429141  mov edx, [ebp+4]       ; game
//! 00429144  setne cl               ; cl = (adv+0x13D != 0)
//! 00429147  add edx, 0x31C         ; → game+0x31C = 场景请求四元组
//! 0042914D  mov eax, 0x10
//! 00429152  mov esi, 3
//! 0042915C  mov [edx], eax         ; [0] 类型号  = 16
//! 0042915E  add ecx, 6
//! 00429165  mov [edx+4], esi       ; [4]  = 3
//! 00429168  mov [edx+8], edi       ; [8]  = 1
//! 0042916B  mov [edx+0xC], ecx     ; [12] = 6 或 7
//! ```
//!
//! `0x10 = 16`，查 `0x4D43D8` 那张表（[`SceneKind`]）就是 **`menu`**。
//! 所以「Esc 第四级进菜单」这句是对的，而且进的是**一个独立场景**，
//! 不是在当前场景上叠一层。
//!
//! # 菜单场景本身（`docs/29` §3 case 16）
//!
//! ```text
//! sub_405C70 case 16  →  分配 0x1C  →  sub_412740（构造，vtable 0x4D3E84）
//!                                     Init = sub_412840
//! ```
//!
//! `sub_412840` 先按位深取 `TEX32`/`TEX16`（`0x412905 cmp ecx,0x20`），
//! 再用键 `MENU` 取表名、开表、取 `MENU:MENU` 那条 `.rat`：
//!
//! ```text
//! ga_base.tbl [TEX32] MENU → dat\gadat000.pak+Menu.tbl
//! Menu.tbl    [MENU]  MENU → dat\gadat032.pak+pqscr00.rat
//! ```
//!
//! 这条链在 [`crate::modes::router`] 里**早就填好了**（`rule_for(Menu)`），
//! 本模块不重复实现查表，直接走 `router::resolve`。
//!
//! # 五个按钮 → 五个动作（`sub_412C00` 跳表 `jpt_412D0C`）
//!
//! `pqscr00.rat` 实测 5 个按钮，`buttonID` 是 **91..95**，中文标签见
//! `tools/probe_rat.py` 的渲染图（读档 / 存档 / 设置 / 返回主界面 / 关闭）。
//!
//! ```asm
//! 0041277B  mov eax, [esi+8]      ; 场景状态结构
//! 00412C0B  mov ecx, [esi+0x18]   ; 按下时存下的 buttonID（见 0x412D7E）
//! 00412C13  add ecx, -0x5B        ; buttonID - 91
//! 00412C1A  cmp ecx, 3 / ja       ; 越大越界 → 不做（95 走「关闭」那条）
//! 00412C2F  jmp ds:jpt_412D0C[ecx*4]
//! ```
//!
//! | `buttonID` | 标签 | 写的四元组 `{类型, ?, ?, 变体}` | 目标 |
//! |---:|---|---|---|
//! | 91 | 读档 | `{12, 3, 1, 0}` | 场景 12 `load` |
//! | 92 | 存档 | `{13, 3, 1, 0}` | 场景 13 `save` |
//! | 93 | 设置 | `{14, 2, 1, 1}` | 场景 14 `config` |
//! | 94 | 返回主界面 | `{4, 3, 1, 4}` | 场景 4 `dialog`，变体 4 = `go_title`（`0x4D4478` 表） |
//! | 95 | 关闭 | —— | 不写四元组，走 `0x412DE7`：`state = 5` = 退出场景回 ADV |
//!
//! 95 的证据在 `sub_412D60`（按钮消息 `0x48AB`）：
//!
//! ```asm
//! 00412D7B  cmp eax, 0x5B / jb  ret   ; < 91 忽略
//! 00412D83  cmp eax, 0x5E / jbe 0x412D91
//! 00412D88  cmp eax, 0x5F / je  0x412D98   ; 95 → 只做起特效，不置 0x1000000
//! 00412D91  or  dword [esi+0x10], 0x1000000 ; 91..94：置「面板已弹出」
//! 00412D98  ... SetEffect(cm, 2, gobj, 0,0,0)
//! ```
//!
//! 之后 `0x4845`（对象被点选）到了才真正执行：`0x412DCA test eax,0x1000000`，
//! 有该位 → 清掉并 `call sub_412C00`（写四元组）；没有该位 → `0x412DE7 state = 5`。
//! 所以 91..94 是「先去面板、再确定」，95 是「直接退出」。
//!
//! # 菜单里的 Esc（`sub_412D20`，vtable 槽 13）
//!
//! ```asm
//! 00412D20  cmp dword [esp+4], 0x1B
//! 00412D25  jne ret
//! 00412D27  mov eax, [ecx+0x10]
//! 00412D2A  test eax, 0x2000000 / jne ret   ; 已经在收
//! 00412D31  or eax, 0x2000000
//! 00412D38  mov [ecx+0x10], eax
//! 00412D48  call SetEffect(...)             ; 收场特效
//! ```
//!
//! 即 **Esc 在菜单里 = 关闭菜单**，不是再往外退。
//!
//! # 本移植的取舍（诚实标注）
//!
//! 1. **原版是换场景，我们是叠层。** 原版把 ADV 场景整个拆掉、换成场景 16，
//!    退出菜单时再重建 ADV（VM 状态存在 `0xF268`/`0xF26C`）。
//!    本移植只有一个 `AdvScene`，所以菜单是**盖在冻结的 ADV 画面上**。
//!    视觉结果应当接近，但生命周期不同 —— 不要拿它推理原版。
//! 2. **`pqeff00.prm` 半透明黑遮罩（`docs/95` §1.3 已实证）。**
//!    `pqeff00.prm`（`gadat032.pak`，72 字节）是 `CPRMObj`（magic `"PRM "`、
//!    `type = 5` `D3DPT_TRIANGLESTRIP`、`verts = 4`、`RECT = (0, 0, 640, 480)`），
//!    顶点色由 `pqscr00.rat` `obj0` 关键帧 `diffuse` 驱动：入场从 `0x00000000` 渐黑至
//!    `0x7F000000`（alpha 127），退场淡回 `0x00000000`。
//!    本模块为它上传 1×1 纯黑贴图并以 `640×480` 交由 `plan_frame` 插值绘制。
//! 3. **选中态视觉 = `%sf` 变体贴图（第 1 层 B 已接上）。** `.rat` 内没有光标
//!    对象、也没有单独的高亮层；高亮是引擎层 `CGRatBtnMgr` 在**焦点**按钮上
//!    切到 `%sf%s` 那张派生贴图（`0x62092710` 派生、`SetFocus` `0x62093A70`
//!    切换，`docs/97` §1.1/§1.2/§1.3）。所以这里不再「只打印不改画面」：
//!    [`MenuScene::sprites`] 按 [`RatButtonManager::visual_for`] 换图。
//!    实测 `gadat032.pak` 里 `pqbtn00f.t32`..`pqbtn04f.t32` 全在，
//!    而 `%sl` 一张都没有（`%sb` 只有前三个按钮有）。
//!
//!    悬停 / 确认音效同样按 `docs/97` §2 接上（`0x484A` → `PlaySysSE`）：
//!    焦点**新**落到带 `notify_flags & 0x1000` 的按钮上时播 `se_id=0`
//!    （`ses_0001.wav`），点击提交时按 `click_sound_index(notify_flags)` 播
//!    `se_id=1`（`ses_0003.wav`）。**`Esc` 不播取消音** —— 文档 §2.3 的
//!    `MENU` 行明说那条 ESC 路径没有直呼 `PlaySysSE(2)`，与 `SAVELOAD` 不同。
//!
//! [`docs/31-输入映射.md`]: ../../../../../../docs/31-输入映射.md

use rt_gfx::{InputEvent, Renderer, SpriteDraw};
use rt_rat_scene::{
    click_sound_index, collect_textures, plan_frame, plan_frame_with_prm, FocusChange, PrmTable,
    RatButtonManager, TextureTable, VisualAvailability, NOTIFY_HOVER_SOUND,
};

use crate::assets_source::Assets;
use crate::audio::sys_sfx::SysSfx;
use crate::modes::router;
use crate::modes::router::{DialogVariant, SceneKind, SceneRequest};
use crate::modes::title::config::Restrictions;

/// 不是贴图的扩展名 —— 它们是**特效参数**，`fmt-image` 解不出来。
///
/// 与 [`super::rat_layer`] 里的同名常量是同一份名单（`.prm` 30 个名字、
/// `.tan` 2 个，见 `fmt-rat` 的 `Object::extension` 文档）。那边是模块私有的
/// `const`，跨模块拿不到；把它改成 `pub(super)` 会动到 `rat_layer.rs`，
/// 那不在本任务的写作用域里，所以这里重抄一份。
const NON_TEXTURE_EXTENSIONS: [&str; 2] = ["prm", "tan"];

/// 按钮四态变体要额外尝试的后缀（顺序 = `docs/97` §1.1 的 `Focus` / `Locked` / `Blocked`）。
///
/// 只穷举**后缀字符**而不写三个具名常量：名字的拼法只有一处真相
/// （[`rt_rat_scene::variant_name`]），多一层映射只会多一处能写错的地方。
///
/// 与 `title::load::BUTTON_VARIANT_SUFFIXES` 是同一个名单；那边是
/// `pub(super)`（`modes::title` 内可见），`modes::adv` 拿不到，所以这里重抄一份
/// **并写明来源** —— 改一处要同步另一处。
const BUTTON_VARIANT_SUFFIXES: [char; 3] = ['f', 'l', 'b'];

// ---------------------------------------------------------------------------
// 按钮 → 动作（纯数据，可单测）
// ---------------------------------------------------------------------------

/// 菜单按钮被确定之后要做什么。
///
/// 每一项都对应原版**写进场景四元组**的一个具体目标；
/// `None` = 这个按钮编号在原版里没有动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuAction {
    /// 91 「读档」→ 场景 12 `load`
    Load,
    /// 92 「存档」→ 场景 13 `save`
    Save,
    /// 93 「设置」→ 场景 14 `config`
    Config,
    /// 94 「返回主界面」→ 场景 4 `dialog` 变体 4 = `go_title`
    GoTitle,
    /// 95 「关闭」→ 不写四元组，`state = 5` 退出场景、回 ADV
    Close,
}

impl MenuAction {
    /// 转换为路由层场景请求（`sub_412C00` 跳表：`91→12 / 92→13 / 93→14(DISABLE_A) / 94→4(4) / 95→None`）。
    pub(super) fn scene_request(self) -> Option<SceneRequest> {
        match self {
            Self::Load => Some(SceneRequest::plain(SceneKind::Load)),
            Self::Save => Some(SceneRequest::plain(SceneKind::Save)),
            Self::Config => Some(SceneRequest::config(Restrictions {
                voice: false,
                restricted_items: true,
            })),
            Self::GoTitle => Some(SceneRequest::dialog(DialogVariant::GoTitle)),
            Self::Close => None,
        }
    }

    /// 目标场景类型。`Close` 没有目标（它回 ADV，不是新场景）→ `None`。
    pub(super) fn target(self) -> Option<SceneKind> {
        self.scene_request().map(|req| req.kind)
    }

    /// 日志/报告里的短名。
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Load => "读档",
            Self::Save => "存档",
            Self::Config => "设置",
            Self::GoTitle => "返回主界面",
            Self::Close => "关闭",
        }
    }
}

/// `buttonID` → 动作。**证据是 `sub_412C00` 的跳表 `jpt_412D0C`。**
///
/// 表里存的是**裸 buttonID**（`.rat` 里的那个字段），不是数组下标：
/// `pqscr00.rat` 实测 `buttonID` 是 91..95（`ptscr00.rat` 则是 1..5，
/// 所以两张场景**不能共用**一张「第几个按钮」的表）。
pub(super) const MENU_BUTTON_FORWARD: [(i32, MenuAction); 5] = [
    (91, MenuAction::Load),
    (92, MenuAction::Save),
    (93, MenuAction::Config),
    (94, MenuAction::GoTitle),
    (95, MenuAction::Close),
];

/// 按 `buttonID` 查动作。查不到返回 `None`（**不兜底**成关菜单）。
pub(super) fn action_for_button(button_id: i32) -> Option<MenuAction> {
    MENU_BUTTON_FORWARD
        .iter()
        .find(|(id, _)| *id == button_id)
        .map(|(_, a)| *a)
}

// ---------------------------------------------------------------------------
// 一个输入事件在菜单态里的结果
// ---------------------------------------------------------------------------

/// [`Menu::handle`] 的返回值。调用方（[`super::AdvScene`]）照着做。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuEvent {
    /// 这个事件与菜单无关，或只是移动了选中项 —— 画面不变（菜单本来就是冻结的）
    Ignored,
    /// 玩家选了「关闭」：退出菜单，回 ADV
    Close,
    /// 玩家选了换场项（Load / Save / Config / GoTitle）：开始退场动画并向宿主发请求
    Chosen(MenuAction),
}

// ---------------------------------------------------------------------------
// 已加载的菜单场景（要 GPU）
// ---------------------------------------------------------------------------

/// `Iks2DGrp!0x62094AAA` 单次 `Update` 最多步进 3 帧（`cmp edi, 3`）。
const MAX_STEPS_PER_TICK: u32 = 3;

/// 菜单动画阶段（`docs/95` §1.3：`SetEffect(1)` 入场 → 停驻 → `SetEffect(2)` 退场）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuPhase {
    /// 入场动画 `t = 0..=enter_end`（`pqscr00.rat` 为 `0..=11`）。动画期间按钮不可点。
    Entering,
    /// 入场完成，停驻在 `enter_end`（`11`），响应鼠标与键盘确认。
    Ready,
    /// 退场动画 `t = enter_end..=exit_end`（`11..=23`），播完自动关闭菜单（防重入）。
    Exiting,
}

/// 已加载好、贴图已在 GPU 上的菜单 `.rat`。
struct MenuScene {
    /// 描述表
    rat: fmt_rat::Rat,
    /// 贴图名 → 尺寸
    table: TextureTable,
    /// 与 [`collect_textures`] 同下标：GPU 句柄
    ids: Vec<Option<rt_gfx::TextureId>>,
    /// 与 [`ids`] 同下标：是否启用加法混合（`Header::is_additive`）
    additive: Vec<bool>,
    /// `.prm` 全屏实色图元表（几何 + 混合位；颜色每帧取 `.rat` 关键帧）。
    ///
    /// `pqeff00.prm` 就是靠它压暗背景的：`plan_frame_with_prm` 每帧给出
    /// 一个 640×480 的实色四边形，颜色 = `pqscr00.rat` obj0 当帧的 `diffuse`
    /// （`AARRGGBB`）。
    ///
    /// 以前这里是 [`load_prm_mask`] 那条特例：按名字硬编码 640×480、上传一张
    /// 1×1 **纯黑**贴图。`alpha` 一直是关键帧给的（所以 0→0x7F→0 看起来是对的），
    /// 但颜色本身与 `.rat` 脱钩，而且「哪张 `.prm` 是遮罩」这件事被写死成了一个名字。
    /// 现在它与别的对象走**同一条**判据：`.rat` 引用谁就画谁。
    prm: PrmTable,
    /// 按钮四态变体贴图（`%sf` / `%sl` / `%sb`）。
    ///
    /// 键：`(base 贴图名小写, 变体后缀)`——与 `title::load::LoadedScene::variant_ids`
    /// **同一个形状与同一个理由**：变体名是从**贴图名**派生的（`"%sf%s"` 只吃
    /// 主干 + 扩展名，根本不知道 `button_id`，`docs/97` §1.2），所以「这个按钮
    /// 有没有高亮图」本来就是贴图名层面的问题。
    ///
    /// 容器里没有的变体**不进表**（静默跳过），`button_mgr` 的
    /// [`VisualAvailability`] 就是按这张表填的。
    variant_ids: std::collections::BTreeMap<(String, char), (rt_gfx::TextureId, u32, u32, bool)>,
    /// 本场景**每一次**成功的 `load_texture`（= 一次 `upload_cached`）换来的句柄，按 acquire 顺序。
    ///
    /// docs/163：`ids` / `variant_ids` 是有回填 / 覆盖的**查表**结构（变体名恰好也是常态名时
    /// 会覆盖旧句柄），不能拿来算引用数。释放只认这张表：每个 id 恰好 `free_texture` 一次。
    owned: Vec<rt_gfx::TextureId>,
    /// 每帧毫秒（`rat.millis_per_frame`），0 时按 16 兜底
    ms_per_frame: u32,
    /// 入场动画停驻 tick（`rat.fade_in` = 11，0 时兜底 [`rest_tick`]）
    enter_end: u32,
    /// 退场动画结束 tick（`rat.end_tick()` = 23）
    exit_end: u32,
    /// 当前播放阶段（入场 / 停驻 / 退场）
    phase: MenuPhase,
    /// 当前 tick
    tick: u32,
    /// 毫秒累加余数 —— 与 `.rat` 的 `CGRatObj +0xA8` 同一套算法
    /// （[`super::rat_layer::RatScene`] 的注释里有机器码出处）。
    remainder_ms: u32,
    /// 统一 `.rat` 按钮状态机（M1/M2：菜单场景启用独占模式 `SetRatExclusiveMode(true)`）。
    button_mgr: RatButtonManager,
}

impl MenuScene {
    /// 释放菜单场景已上传到 GPU 的基础贴图与四态变体贴图。
    ///
    /// docs/163：只按 [`Self::owned`] 释放（每次 `upload_cached` 一条），不再分别遍历
    /// `ids` 与 `variant_ids` —— 同一个句柄可能同时出现在两者里（变体名回填到 `ids` 的同一
    /// 下标），那样会 `free_texture` 两次、把常驻条目 / 别的持有者的引用多减一份。
    #[allow(dead_code)]
    fn release_gpu(&self, renderer: &mut Renderer) {
        for &id in &self.owned {
            renderer.free_texture(id);
        }
    }

    /// 推进 `dt` 秒。返回 `true` 表示退场动画刚播完，宿主应关闭菜单。
    fn advance(&mut self, dt: f32) -> bool {
        if self.phase == MenuPhase::Ready {
            return false;
        }
        self.remainder_ms += (dt.max(0.0) * 1000.0) as u32;
        let steps = (self.remainder_ms / self.ms_per_frame).min(MAX_STEPS_PER_TICK);
        self.remainder_ms %= self.ms_per_frame;
        if steps == 0 {
            return false;
        }
        match self.phase {
            MenuPhase::Entering => {
                self.tick = (self.tick + steps).min(self.enter_end);
                if self.tick >= self.enter_end {
                    self.phase = MenuPhase::Ready;
                }
                false
            }
            MenuPhase::Ready => false,
            MenuPhase::Exiting => {
                self.tick = (self.tick + steps).min(self.exit_end);
                self.tick >= self.exit_end
            }
        }
    }

    /// 触发退场动画（`SetEffect(2)`：`0x620947C2` 直接跳至 `fade_in` 并向 `fade_out` 推进）。
    ///
    /// 防重入：已在退场时不重置位置（对应 `sub_412D20` `0x02000000`）。
    fn start_exit(&mut self) {
        if self.phase == MenuPhase::Exiting {
            return;
        }
        self.phase = MenuPhase::Exiting;
        self.tick = self.enter_end;
        self.remainder_ms = 0;
        // ★ docs/167：`SetEffect(2)`（`Iks2DGrp.dll` `0x620947D7..0x620947F4`）
        // 先 `push 0; call 0x62092F60(btnmgr, 0)` → `sub_62093AE0` KillFocus，并把
        // `g_mouse_flags |= 8`（`0x62094805`）屏蔽输入。退场淡出 11→23 的第一帧起画面上
        // 就不该再有焦点 `%sf`（回退 Blocked > Locked > Normal）；以前只改了相位，
        // 焦点位留着 → 点过的按钮 `%sf` 跟着压扁退场一路画完。
        self.button_mgr.clear_focus();
    }

    /// 这一帧要画的精灵。
    ///
    /// # 按钮四态贴图（第 1 层 B）
    ///
    /// 按钮对象的贴图**不再固定是 `.rat` 里那个名字**：先问
    /// [`RatButtonManager::visual_for`]（`Blocked > Locked > Focus > Normal`），
    /// 再取对应的 `%sf` / `%sl` / `%sb` 变体（[`Self::button_draw`]）。
    /// 变体在容器里不存在时**回退常态** —— 这不是「兜底代码」，而是原版行为：
    /// `OpenGObj` 找不到就把该态降级（`docs/97` §1.2 的三次 `test eax, eax / je`）。
    ///
    /// # `.prm` 遮罩（`pqeff00.prm`）
    ///
    /// 它没有贴图句柄，必须在查 `ids` 之前分流出 [`SpriteDraw::solid`]：
    /// 颜色 = 该 tick 关键帧的 `AARRGGBB`（[`rt_rat_scene::SceneQuad::argb`]），
    /// 混合位取 `SolidFill.additive`。菜单遮罩**不是**加法混合（它要压暗背景），
    /// 那一位直接来自 `pqeff00.prm` 的 `state & 0x2`（= 0），不经过任何猜测。
    fn sprites(&self) -> Vec<SpriteDraw> {
        let plan = plan_frame_with_prm(&self.rat, self.tick, &self.table, &self.prm);
        let mut out = Vec::with_capacity(plan.quads.len());
        for quad in plan.visible_quads() {
            if let Some(fill) = quad.solid {
                let [_, r, g, b] = quad.argb().to_be_bytes();
                out.push(
                    SpriteDraw::solid(
                        quad.dest.x as f32,
                        quad.dest.y as f32,
                        (quad.dest.w as f32, quad.dest.h as f32),
                        [r, g, b, quad.alpha],
                    )
                    .with_additive(fill.additive),
                );
                continue;
            }
            let Some(Some(base_id)) = self.ids.get(quad.texture) else {
                continue;
            };
            let base_add = self.additive.get(quad.texture).copied().unwrap_or(false);
            // 变体命中就用变体（位置同样是 dest 的左上角，尺寸见 `button_draw`）
            let (id, w, h, add) = self
                .button_draw(quad)
                .unwrap_or((*base_id, quad.dest.w, quad.dest.h, base_add));
            out.push(SpriteDraw {
                size: Some((w as f32, h as f32)),
                ..SpriteDraw::new(id, quad.dest.x as f32, quad.dest.y as f32)
                    .with_alpha(quad.alpha)
                    .with_additive(add)
            });
        }
        out
    }

    /// 已加载的某个后缀变体贴图张数（诊断用：终端里能看出「这套变体到底有没有」）。
    fn variant_count(&self, suffix: char) -> usize {
        self.variant_ids
            .keys()
            .filter(|(_, s)| *s == suffix)
            .count()
    }

    /// 这个四边形该用哪张贴图、画多大。返回 `None` = 用常态贴图与 `dest` 原尺寸。
    ///
    /// # 判据链（每一环都有出处）
    ///
    /// ```text
    /// quad.source_object → 对象 → button_id < 0 ?                → None（不是按钮）
    ///                    → button_mgr.visual_for(button_id)      → docs/97 §1.1 四态
    ///                    → ButtonVisual::suffix()                → 'f' / 'l' / 'b'
    ///                    → variant_ids[(base, suffix)]           → 容器里有没有这张图
    /// ```
    ///
    /// # 尺寸为什么按「同样的 stretch 百分比」重算，而不是直接用 `dest`
    ///
    /// `%sf` 是**独立贴图**，尺寸可以和常态不同（实测 `pobtn01.t32` 68×25、
    /// `pobtn01f.t32` 78×35 —— 高亮版带一圈金框）。若把变体硬塞进常态的
    /// `dest`，它会被压扁成错的形状（看起来像「图没对齐」）。
    ///
    /// 但变体的**锚点仍是 `ptX/ptY`**：`plan_frame` 的几何就是「左上角锚定的
    /// 贴图尺寸 × 关键帧 stretch%」，而动态换图时 `ApplyVisual`（`0x62092C60`）
    /// 也是**复制变换矩阵并调整位置**而不是重新读关键帧。所以按同一比例缩放
    /// 是最贴近证据的做法。具体的「复制矩阵」细节（是否居中偏移）**未确认**，
    /// 这里不做偏移。
    fn button_draw(
        &self,
        quad: &rt_rat_scene::SceneQuad,
    ) -> Option<(rt_gfx::TextureId, u32, u32, bool)> {
        let obj = self.rat.objects().get(quad.source_object)?;
        if obj.button_id < 0 {
            return None;
        }
        let suffix = self.button_mgr.visual_for(obj.button_id).suffix()?;
        let base_name =
            &self.rat.objects()[rt_rat_scene::pixel_source(&self.rat, quad.source_object)].name;
        if base_name.is_empty() {
            return None;
        }
        let (id, vw, vh, add) = *self
            .variant_ids
            .get(&(base_name.to_ascii_lowercase(), suffix))?;
        // 尺寸：**同一关键帧的 `stretch%`** 乘到变体自己的宽高上。
        //
        // 不套用 base 的 `quad.dest`：`%sf` 是独立贴图，尺寸可以和常态不同
        // （实测 `pobtn01.t32` 68×25、`pobtn01f.t32` 78×35，高亮版带一圈金框），
        // 硬塞进常态的 dest 会被压扁成错的形状 —— 那种错看起来像「图没对齐」，
        // 极难从画面反推到「尺寸算错」。
        //
        // 不自己反解比例（`dest.w / base_w`）而是直接读关键帧的 `stretch_x/y`：
        // 反解会丢精度（`scaled_side` 是 `base * percent / 100` **向下取整**，
        // 反解再乘回去会差 1 像素），而关键帧就在手边。
        let key = self.rat.sample(quad.source_object, self.tick)?;
        let (w, h) = (
            rt_rat_scene::scaled_side(vw, key.stretch_x),
            rt_rat_scene::scaled_side(vh, key.stretch_y),
        );
        Some((id, w, h, add))
    }

    /// 屏幕点 `(x, y)` 命中了哪个按钮 → 它的 `buttonID`（经 `RatButtonManager` / `CGMan::PtCanClick`）。
    ///
    /// # 这是原版的行为，不是自创的
    ///
    /// 原版菜单收到的消息 `0x4845` 就是「某个对象被点选」，
    /// `wParam` **直接就是那个对象的 `buttonID`**（`sub_412D60`：`mov [esi+0x18], eax`）。
    /// 也就是说**命中测试在引擎层就做完了**，场景只负责拿 `buttonID` 去查表。
    /// 这里委托给 `rt_rat_scene::RatButtonManager`：用这一帧真实的目标矩形（`plan_frame` 的 `dest`）
    /// 做逆绘制序 `CGMan::PtCanClick` 命中测试，再反查 `.rat` 里的 `buttonID`。
    ///
    /// # 为什么不「点哪里都算确定」
    ///
    /// 早先的实现把 `Click` 无条件当 `Confirm` —— 点一下屏幕角落也会执行
    /// 当前选中项。这是**假的交互**：原版点空白处什么都不会发生。
    /// 实机日志里能看到连点三下就执行了三次「读档」，正是这个 bug。
    ///
    /// # 用哪一帧的矩形
    ///
    /// 用**当前这一帧**（`self.tick`），不是最终定格帧 —— 玩家点的是他此刻
    /// 看到的东西。入场动画期间按钮还在伸缩，这时点中的区域本来就该跟着变。
    #[cfg(test)]
    fn hit_test(&self, x: f32, y: f32) -> Option<i32> {
        let plan = plan_frame(&self.rat, self.tick, &self.table);
        self.button_mgr.hit_test(&plan, &self.rat, x, y)
    }

    /// 指针移动：经 `RatButtonManager::on_mouse_move` 更新焦点按钮。
    #[cfg(test)]
    fn on_pointer_move(&mut self, x: f32, y: f32) -> Option<i32> {
        self.on_pointer_move_reported(x, y);
        self.button_mgr.focused_id()
    }

    /// 指针移动，并把**焦点变化**交出去（`SetFocus` `0x62093A70` 的后果）。
    ///
    /// # 为什么用 `_reported` 那个入口
    ///
    /// 悬停音效的判据是「焦点**新**落到某个按钮上」（`docs/97` §1.3(1)），
    /// 而那件事只有 `RatButtonManager` 自己知道（`on_mouse_move_reported` 返回
    /// [`FocusChange`]）。上层若存一份「上一次焦点」再自己对比，就是同一个判据
    /// 写两遍 —— `docs/01` 事故 7 的形状。
    fn on_pointer_move_reported(&mut self, x: f32, y: f32) -> FocusChange {
        // ★ docs/167：`SetEffect(1)`（入场 0→11）与 `SetEffect(2)`（退场 11→23）都
        // `call 0x62092F60(btnmgr, 0)` 并置 `g_mouse_flags |= 8` —— 引擎 `OnMouseMove`
        // 在 `0x62093E29` 对 bit3（`0x08`）直接早退，`SetFocus` 不会被执行。只有稳态
        // `MenuPhase::Ready`（`fade_in=11` 到点后 `0x62094D16 call 0x62092F60(btnmgr,1)`
        // + `0x62094D2B` 清 bit3）才接受悬停，`%sf` 也只在此时出现。
        if self.phase != MenuPhase::Ready {
            return FocusChange::None;
        }
        let plan = plan_frame(&self.rat, self.tick, &self.table);
        self.button_mgr
            .on_mouse_move_reported(&plan, &self.rat, x, y, false)
    }

    /// 鼠标点击：经 `RatButtonManager::click_at`（down + move + up）提交命中的按钮 ID。
    fn click(&mut self, x: f32, y: f32) -> Option<i32> {
        let plan = plan_frame(&self.rat, self.tick, &self.table);
        self.button_mgr
            .click_at(&plan, &self.rat, x, y, false)
            .map(|c| c.button_id)
    }
}

/// 入场动画的定格 tick：`0..=end_tick` 里「可见四边形最多、总缩放最接近 100%、
/// 并列取最早」的那一帧。
///
/// # 为什么不能停在 `end_tick - 1`
///
/// `pqscr00.rat` 的 `fade_out = 23`，而五个按钮在 t=14..17 被压扁到
/// `stretch=(300,0)` —— 停在 22 是一屏空白。真正的完整画面在 t≈10
/// （`tools/probe_rat.py --pak 32 --name pqscr00.rat --frame 12` 的实测输出：
/// 所有对象 `stretch=(100,100)`、`diffuse=FFFFFFFF`）。
///
/// 这套三级比较与 [`crate::modes::title::anim`] 的 `best_visible_tick`
/// **同一条规则**，但那边是 `pub(super)` 拿不到，所以这里独立一份。
/// 规则本身是**启发式**：原版的停帧逻辑未逆向，这样选只是为了「打开就能看到
/// 一张有意义的图」，不是为了复现原版。
fn rest_tick(rat: &fmt_rat::Rat, table: &TextureTable) -> u32 {
    let mut best = (0u32, 0usize, i64::MAX);
    for t in 0..=rat.end_tick() {
        let plan = plan_frame(rat, t, table);
        let visible: Vec<&rt_rat_scene::SceneQuad> = plan.visible_quads().collect();
        let count = visible.len();
        if count == 0 {
            continue;
        }
        let deviation: i64 = visible
            .iter()
            .map(|q| match rat.sample(q.source_object, t) {
                Some(k) => {
                    i64::from((k.stretch_x - rt_rat_scene::PERCENT).abs())
                        + i64::from((k.stretch_y - rt_rat_scene::PERCENT).abs())
                }
                None => 0,
            })
            .sum();
        let better = count > best.1 || (count == best.1 && deviation < best.2);
        if better {
            best = (t, count, deviation);
        }
    }
    best.0
}

// ---------------------------------------------------------------------------
// 菜单态本身
// ---------------------------------------------------------------------------

/// ESL 第④级进去的菜单。`state` 为 `Some` 就是「菜单开着」。
///
/// # 为什么把「请求」与「加载」分开
///
/// `Esc` 的处理在 [`super::AdvScene::handle`] 里，那里**只有 `&mut self`，
/// 没有 `Renderer`** —— 而加载菜单要上传贴图。所以 `Esc` 只置
/// [`Self::pending_open`]，真正的加载发生在拿到 GPU 的
/// [`Self::sync`]（由 `sprites()` 每帧调用一次）。
///
/// 这与 [`super::AdvScene::apply_pending_rat_commands`] 是同一个模式：
/// 「状态在输入里改，副作用在绘制前做」。
pub(super) struct Menu {
    /// 菜单**逻辑上开着**（含「已请求、还没加载完」那一小段）。
    ///
    /// 与 [`Self::scene`] 分开：`scene` 是「资源到了没有」，`open` 是「菜单开着吗」。
    /// 合成一个 `Option` 会让「请求了但还在加载」这段时间无法和「完全没开」区分 ——
    /// 而那段时间里 Esc 必须被菜单吃掉，否则会穿透到 ADV 的其它层级。
    open: bool,
    /// 已置位、但还没加载的「打开菜单」请求。
    pending_open: bool,
    /// 已加载的菜单场景。`None` = 还没加载，或加载失败。
    scene: Option<MenuScene>,
    /// 已经逻辑关闭、但还没拿到 `Renderer` 释放的旧场景（退场播完 / 换场时 `close()` 摘下）。
    ///
    /// docs/163：常驻 GPU 缓存下，`MenuScene::owned` 里每一份引用都必须恰好还一次 ——
    /// `tick` / `handle` / `close()` 没有 `Renderer`，不能在那里 `free_texture`，也不能直接
    /// 丢掉场景（否则引用永不归还、条目被永久 pin 住）。下一次 `sync` / `release_gpu`
    /// 有 `Renderer` 时统一释放。
    retired: Vec<MenuScene>,
    /// 按钮列表：按 `buttonID` 升序的 `(button_id, MenuAction)`。
    buttons: Vec<(i32, MenuAction)>,
    /// 当前选中的下标。
    selected: usize,
    /// 防止在退场/换场过程中重复点击同一按钮（对应原版 `state = 4` 防重入）。
    pending_action: Option<MenuAction>,
    /// 从本菜单进子界面（存/读/设置/回标题确认框）时记住的选中下标：
    /// 子界面 Esc/返回的父级是本菜单（玩家实测，HANDOFF #4），恢复时
    /// 回到同一项。`close()` 不清它（进子界面正是先 close 再挂起 ADV），
    /// [`Self::restore_parent`] 消费一次。
    parent_selected: Option<usize>,
    /// 已恢复父级、等 `sync` 加载按钮后落地的选中下标。与
    /// `parent_selected` 分开：恢复即消费资格，加载失败/提前关闭只清
    /// 这里，不会残留成下一次叠层的误开资格（GPT 审 P1）。
    pending_selected: Option<usize>,
    /// 系统音效（悬停 / 确认 / 取消）。
    ///
    /// `None` = 没有音频（容器打不开 / 单测 / 无设备）。
    /// 所有播放入口都过 [`Self::play_hover_sfx`] 一类的小函数，所以「没有声音」
    /// 不会让每个调用点都变成一个 `if let` 分支。
    ///
    /// # 为什么由 [`super::AdvScene`] 借进来而不是自己开
    ///
    /// `SysSfx::open()` 会去开容器（十几毫秒 + 12 个索引），而菜单是
    /// **反复开关**的（每按一次 Esc 一次）。每开一次菜单就重开一遍设备是
    /// 错的：音效播放器在原版里属于**主窗口**（`CApp +0x338`，`docs/97` §2.2），
    /// 不是属于某个菜单场景。所以实例挂在 [`super::AdvScene`] 上，这里只**借用**。
    sfx: Option<SysSfx>,
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu {
    /// 关着、什么都没加载的初始态。
    pub(super) fn new() -> Self {
        Self {
            open: false,
            pending_open: false,
            scene: None,
            retired: Vec::new(),
            buttons: Vec::new(),
            selected: 0,
            pending_action: None,
            parent_selected: None,
            pending_selected: None,
            sfx: None,
        }
    }

    /// 把系统音效实例换成 `sfx`，返回**换下来的那个**。
    ///
    /// # 为什么是「取走再交回」而不是共享引用
    ///
    /// `SysSfx` 没有 `Clone`（一个实例 = 三条播放线程），而播放要 `&mut`。
    /// 原版的播放器属于主窗口（`CApp +0x338`），所以所有权应当在
    /// [`super::AdvScene`] 手上；打开菜单时**借**过去，事件处理完再交回。
    ///
    /// 返回值就是「交回」那一步的接口：
    ///
    /// ```text
    /// let handed = menu.set_sfx(self.sfx.take());  // 交出去（handed 应为 None）
    /// let outcome = menu.handle(event);
    /// self.sfx = menu.set_sfx(None);               // 拿回来
    /// ```
    ///
    /// 用「返回旧值」而不是「返回 bool」：前者让「交回」只多一行，
    /// 后者会逼调用方再加一个 `take` 方法 —— 两个方法的顺序没有类型保护，
    /// 漏调一次就是「菜单关掉后 ADV 再也没有音效」这种极难查的 bug。
    pub(super) fn set_sfx(&mut self, sfx: Option<SysSfx>) -> Option<SysSfx> {
        std::mem::replace(&mut self.sfx, sfx)
    }

    /// 菜单是否开着（含「已请求但还没加载完」）。
    ///
    /// 请求阶段也算开着：否则那一小段时间里 Esc 会穿透到 ADV 的其它层级。
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// 请求打开菜单（`adv+0x13C = 1` 的等价物）。
    ///
    /// 重复请求无副作用 —— 原版那个字节也只能是 0 或 1。
    pub(super) fn request_open(&mut self) {
        self.open = true;
        self.pending_open = true;
    }

    /// 进子界面前记住当前选中项（父级恢复用，见 `parent_selected`）。
    pub(super) fn remember_parent(&mut self) {
        self.parent_selected = Some(self.selected);
    }

    /// 子界面返回父级：若本菜单是父级则重新打开并返回 `true`（一次性）。
    /// 不是从菜单进的叠层（eyecatch 等）`parent_selected` 为 `None`，不误开。
    pub(super) fn restore_parent(&mut self) -> bool {
        if self.open {
            return false;
        }
        let Some(selected) = self.parent_selected.take() else {
            return false;
        };
        self.pending_selected = Some(selected);
        self.request_open();
        true
    }

    /// `sync` 加载完按钮后定选中项：父级恢复回到记住的那一项，越界回 0；
    /// 普通打开（无记忆）恒 0，与原行为一致。
    fn take_parent_selected(&mut self, count: usize) -> usize {
        self.pending_selected
            .take()
            .filter(|i| *i < count)
            .unwrap_or(0)
    }

    /// 立刻关掉（不播收场动画）。
    ///
    /// 原版 `sub_412D20` 的 Esc 会先起一个收场特效再 `state = 5`；
    /// 我们的菜单不是独立场景、也没有那个特效对象，所以直接丢。
    /// 这是**已知差异**，记在模块文档的取舍一节。
    pub(super) fn close(&mut self) {
        self.open = false;
        self.pending_open = false;
        self.pending_selected = None;
        if let Some(scene) = self.scene.take() {
            // 没有 `Renderer`：摘下来等下一次 `sync` / `release_gpu` 释放 owned 句柄（docs/163）。
            self.retired.push(scene);
        }
        self.buttons.clear();
        self.selected = 0;
        self.pending_action = None;
    }

    /// 关闭菜单并释放 `MenuScene` 已上传到 GPU 的贴图（`ids` 与 `variant_ids`）。
    ///
    /// 有 `Renderer` 的宿主路径应调用本方法，避免反复开关菜单导致贴图泄漏；
    /// 无 GPU 的单测继续使用 [`Self::close`]。
    #[allow(dead_code)]
    pub(super) fn close_with_renderer(&mut self, renderer: &mut Renderer) {
        self.flush_retired(renderer);
        if let Some(scene) = self.scene.take() {
            scene.release_gpu(renderer);
        }
        self.close();
    }

    /// 释放 `close()` 摘下、还没归还 GPU 引用的旧场景（docs/163）。拿到 `Renderer` 的
    /// 唯一释放时机：`sync` 开头 / `release_gpu` / `close_with_renderer`。
    fn flush_retired(&mut self, renderer: &mut Renderer) {
        for scene in self.retired.drain(..) {
            scene.release_gpu(renderer);
        }
    }

    /// 宿主 `AdvScene::release_gpu` 用：把在屏场景与所有待释放旧场景的 owned 句柄各还一次，
    /// 并把菜单状态清回「关着、无场景」。只在场景 teardown 时调（之后不预期继续画菜单）。
    pub(super) fn release_gpu(&mut self, renderer: &mut Renderer) {
        self.flush_retired(renderer);
        if let Some(scene) = self.scene.take() {
            scene.release_gpu(renderer);
        }
        self.open = false;
        self.pending_open = false;
        self.parent_selected = None;
        self.pending_selected = None;
        self.buttons.clear();
        self.selected = 0;
        self.pending_action = None;
    }

    /// 消费一次已确认的换场动作（如果有）。
    pub(super) fn take_pending_action(&mut self) -> Option<MenuAction> {
        self.pending_action.take()
    }

    // ---- 系统音效（`docs/97` §2）------------------------------------------

    /// 播悬停 / 键盘焦点切换音效（`se_id = 0` → `ses_0001.wav`）。
    fn play_hover_sfx(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.play_hover();
        }
    }

    /// 按按钮提交时的 `notify_flags` 决定该播哪个音效。
    ///
    /// 判据只有一处（[`click_sound_index`]，对应 `0x62093D15` / `0x404AC6`），
    /// 这里只是把 `Option<u8>` 翻成哪个播放方法：
    /// `Some(1)` → 确认（`ses_0003.wav`），`Some(2)` → 取消（`ses_0002.wav`）。
    ///
    /// 走**命名入口**（`play_confirm` / `play_cancel`）而不是 `play(se_id)`：
    /// 那样 `SysSfx::play_counts()` 才分得清「确认响了几次 / 取消响了几次」，
    /// 而验收时要问的恰恰是那个（听感不可断言）。编号到入口的映射仍以
    /// [`click_sound_index`] 为唯一判据 —— 这里只是把它翻成方法调用。
    ///
    /// 返回实际用的 `se_id`（`None` = 这个按钮没配点击音效）。
    fn play_commit_sfx(&mut self, button_id: i32) -> Option<u8> {
        let notify_flags = self
            .scene
            .as_ref()?
            .button_mgr
            .button(button_id)
            .map(|e| e.notify_flags)
            .unwrap_or(0);
        let se_id = click_sound_index(notify_flags)?;
        if let Some(sfx) = self.sfx.as_mut() {
            match se_id {
                crate::audio::sys_sfx::SYS_SE_CONFIRM => sfx.play_confirm(),
                crate::audio::sys_sfx::SYS_SE_CANCEL => sfx.play_cancel(),
                // 表外的编号（原版 `PlaySysSE` 对越界 `se_id` 也是直接返回）
                other => sfx.play(other),
            }
        }
        Some(se_id)
    }

    /// 悬停焦点变化 → 按需播悬停音效。
    ///
    /// 两道判据，缺一不可：
    /// 1. **焦点真的新落到某个按钮上**（[`FocusChange::entered`]）——
    ///    `KillFocus` 不发 `0x484A`（`docs/97` §1.3(1) 的 `0x62093AE0` 分支）；
    /// 2. 那个按钮的 `notify_flags & 0x1000`（`test ah, 0x10` @ `0x62093AAF`）。
    ///
    /// 第 2 条不能省：「悬停就响」会让不带 `0x1000` 的按钮也出声，而那正是
    /// `bit4/5/6`（`0x1000`/`0x2000`/`0x4000`）这套通知位存在的理由。
    ///
    /// 返回**是否播了**（单测用）。
    fn handle_focus_change(&mut self, change: FocusChange) -> bool {
        let Some(button_id) = change.entered() else {
            return false;
        };
        let notify_flags = self
            .scene
            .as_ref()
            .and_then(|s| s.button_mgr.button(button_id))
            .map(|e| e.notify_flags)
            .unwrap_or(0);
        if notify_flags & NOTIFY_HOVER_SOUND == 0 {
            return false;
        }
        self.play_hover_sfx();
        true
    }

    /// 若有待加载的打开请求，就现在加载。返回 `true` = 状态变了。
    ///
    /// 加载失败**不静默**：打一行原因然后回到关着 —— 一个「按了 Esc 没反应」
    /// 的菜单比一个「按了 Esc 报错说资源缺」的菜单难查得多。
    pub(super) fn sync(&mut self, assets: Option<&Assets>, renderer: &mut Renderer) -> bool {
        // docs/163：先归还上一帧 `close()`（退场播完 / 换场）摘下、还没释放的旧场景引用。
        self.flush_retired(renderer);
        if !self.pending_open {
            return false;
        }
        self.pending_open = false;

        let Some(assets) = assets else {
            eprintln!("  [菜单] 资源入口不可用，菜单无法打开（Esc 无效）");
            return true;
        };

        match load_menu(assets, renderer) {
            Ok((scene, buttons)) => {
                println!(
                    "  [菜单] 进入菜单态（原版 `adv+0x13C=1` → `sub_4290F0` → 场景 16 `menu`）"
                );
                println!(
                    "         pqscr00.rat：{} 个对象 / {} 个按钮 / priority {}",
                    scene.rat.num_objects(),
                    buttons.len(),
                    scene.rat.priority
                );
                for (id, action) in &buttons {
                    println!("           buttonID {id} → {}", action.label());
                }
                println!(
                    "         选中态视觉：焦点按钮切 `%sf` 变体贴图（docs/97 §1.1..§1.3）；\
                     已载入变体 f/l/b = {}/{}/{}",
                    scene.variant_count('f'),
                    scene.variant_count('l'),
                    scene.variant_count('b')
                );
                self.scene = Some(scene);
                self.selected = self.take_parent_selected(buttons.len());
                self.buttons = buttons;
            }
            Err(why) => {
                eprintln!("  [菜单] 加载失败：{why}");
                eprintln!("         菜单不会出现（Esc 这一级等于空操作）");
                // **把 `open` 也清掉**：不清的话菜单永远处于「开着但没场景」，
                // `handle` 会把所有输入都吞掉 —— 玩家会觉得键盘坏了。
                self.open = false;
                self.pending_selected = None;
            }
        }
        true
    }

    /// 推进菜单入场/退场动画；退场播完时自动关菜单恢复 ADV。
    ///
    /// `ctrl_held` = 原版 `0x4127F0`（MENU/GAMEOVER 共用的 `[3] Update`，
    /// `GA_chs_window.c:14369-14384`）里的 `GetAsyncKeyState(17) & 0x8001`：
    /// ```c
    /// v3 = (__int64)(a2 * 1000.0);                            // 0x4127FD 帧间隔→毫秒
    /// if ( (GetAsyncKeyState(17) & 0x8001) != 0 ) v3 *= 10;   // 0x412812..0x412818
    /// CGMan::UpdateObjects(v4, v3);
    /// ```
    /// 按住 Ctrl 时菜单 `.rat` 的入场/退场按 ×10 毫秒推进（`CGRatObj::Update`
    /// 每次最多吃 3 tick，与 `MenuScene::advance` 的 `MAX_STEPS_PER_TICK` 同值）。
    /// 旧实现没有这条：Esc 打开菜单后按住 Ctrl，原版会快进菜单的淡入淡出，
    /// 我们却按正常速度播。
    pub(super) fn tick(&mut self, dt: f32, ctrl_held: bool) {
        let dt = if ctrl_held { dt * 10.0 } else { dt };
        let exit_done = match self.scene.as_mut() {
            Some(scene) => scene.advance(dt),
            None => false,
        };
        if exit_done {
            println!(
                "  [菜单] 退场动画完成（t={}/{})，恢复 ADV",
                self.scene.as_ref().map_or(0, |s| s.tick),
                self.scene.as_ref().map_or(0, |s| s.exit_end)
            );
            self.close();
        }
    }

    /// 菜单这一帧的精灵。菜单不是独立场景，所以这些精灵由
    /// [`super::AdvScene::sprites`] **追加在最后**（= 压在最上层）。
    pub(super) fn sprites(&self) -> Vec<SpriteDraw> {
        match &self.scene {
            Some(scene) => scene.sprites(),
            None => Vec::new(),
        }
    }

    /// 处理一个输入事件。
    ///
    /// 菜单开着时**所有**事件都归这里，不再往下传给 ADV ——
    /// 原版此刻 ADV 场景已经不存在了，任何穿透都是无意义的。
    ///
    /// # 音效（`docs/97` §2.3 `MENU` 那一行）
    ///
    /// * 悬停 / 键盘焦点切到某个按钮 → `0x484A(0,0)` → `PlaySysSE(0)`
    ///   （`ses_0001.wav`），**只看焦点是否新落到按钮上**且该按钮带
    ///   `notify_flags & 0x1000`（判据在 [`Self::handle_focus_change`]）；
    /// * 点击 / 回车提交命中按钮 → 按该按钮的 `notify_flags` 选
    ///   `PlaySysSE(1)`（`ses_0003.wav`）或 `PlaySysSE(2)`（`ses_0002.wav`）
    ///   （判据在 [`Self::play_commit_sfx`]）；
    /// * **`Esc` 只淡出返回 ADV，不直呼 `PlaySysSE(2)`** ——
    ///   文档 §2.3 明说 `0x00412D20..0x00412D50` 那条 ESC 路径
    ///   「未直接调 `PlaySysSE(2)`」，与 `SAVELOAD`（虚表 `[13]` 直呼）不同。
    ///   这一条**不能**照抄 `title::state::request_cancel`，那边是 TITLE。
    pub(super) fn handle(&mut self, event: InputEvent) -> MenuEvent {
        // 还没加载完（GPU 那一帧还没到），或正在播入场/退场动画 / 已有待处理换场（防重入）：
        // 吞掉事件。
        //
        // ★ docs/167：原版引擎的 `g_mouse_flags` bit3（`0x08`）在 `SetEffect(1)`（入场）
        // 与 `SetEffect(2)`（退场）里都被置位（`0x62094805` / `0x6209485D`），
        // `OnMouseMove`（`0x62093E29`）、`OnLButtonDown`（`0x62093C5B`）、
        // `OnLButtonUp`（`0x62093CA1`）、`OnKeyDown`（`0x62093B8F`）、`CommitFocused`
        // （`0x62093411`）、`MoveFocus`（`0x620934D9`）全部早退；只有 `CGRatObj::Update`
        // 到 `fade_in` 的稳态才在 `0x62094D2B` 清 bit3。所以 Entering 也和 Exiting 一样
        // 不接任何键鼠（先前只挡了 Click，入场期方向键仍能切焦点/回车仍能确认/Esc 仍能退场）。
        if self.scene.is_none()
            || self.pending_action.is_some()
            || self
                .scene
                .as_ref()
                .is_some_and(|s| s.phase != MenuPhase::Ready)
        {
            return MenuEvent::Ignored;
        }
        match event {
            InputEvent::Up | InputEvent::Left | InputEvent::BacklogPrev => {
                self.select(-1);
                MenuEvent::Ignored
            }
            InputEvent::Down | InputEvent::Right | InputEvent::BacklogNext => {
                self.select(1);
                MenuEvent::Ignored
            }
            InputEvent::Wheel { delta } => {
                self.select(if delta > 0 { 1 } else { -1 });
                MenuEvent::Ignored
            }
            // 键盘确认：执行当前选中项。
            InputEvent::Confirm => self.confirm(),
            // 指针移动：同步给菜单按钮管理器更新悬停焦点（不穿透到 ADV），
            // 再按焦点变化决定要不要播悬停音效。
            //
            // 顺序不能换：`on_mouse_move_reported` 既改状态又返回「从谁变到谁」，
            // 先拿结论再播放，判据只有它一处（不让上层存一份「上一次焦点」再对比 ——
            // 那是 `docs/01` 事故 7 的形状）。
            InputEvent::PointerMove { x, y } => {
                let change = match self.scene.as_mut() {
                    Some(scene) => scene.on_pointer_move_reported(x, y),
                    None => FocusChange::None,
                };
                self.handle_focus_change(change);
                MenuEvent::Ignored
            }
            InputEvent::PointerLeave => MenuEvent::Ignored,
            // 鼠标点击：**必须命中按钮**才执行，点空白处什么也不做。
            // `SetEffect(1)` 入场动画期间禁用鼠标点击（`docs/95` §1.3 `sub_62092F60(0)`）。
            InputEvent::Click { x, y } => {
                let Some(scene) = self.scene.as_mut() else {
                    return MenuEvent::Ignored;
                };
                if scene.phase == MenuPhase::Entering {
                    return MenuEvent::Ignored;
                }
                match scene.click(x, y) {
                    Some(id) => {
                        // 点中的按钮顺便成为选中项（下次按回车从这里继续）
                        if let Some(idx) = self.buttons.iter().position(|(b, _)| *b == id) {
                            self.selected = idx;
                        }
                        // 点击音效在 `confirm()` 里按**同一个** `notify_flags` 播，
                        // 不在这里播 —— 两处都播就会「点一下响两声」。
                        self.confirm()
                    }
                    None => MenuEvent::Ignored,
                }
            }
            // 菜单里的 Esc = 先播退场动画再关闭菜单（`docs/95` §1.4 `sub_412D20`）。
            //
            // ⚠ **这里不播取消音效**：`docs/97` §2.3 的 `MENU` 行写着
            // 「ESC 淡出（`[0x4d30b8]`）返标题，未直接调 `PlaySysSE(2)`」，
            // 机器码 `0x00412D20..0x00412D50` 里也没有那个调用。
            // TITLE / SAVELOAD 才有那一声（各自的直呼点不同），不要串过来。
            InputEvent::Cancel => {
                println!("  [菜单] Esc → 开始退场动画（t=11..23，原版 `sub_412D20`）");
                if let Some(scene) = self.scene.as_mut() {
                    scene.start_exit();
                } else {
                    self.close();
                }
                MenuEvent::Close
            }
            // 其余事件菜单不认 —— 原版菜单场景的消息处理（`sub_412D60`）
            // 只认 `0x48AB` 按钮与 `0x4845` 点选，键盘只有 Esc。
            _ => MenuEvent::Ignored,
        }
    }

    /// 选中项移动 `delta` 格，绕回两端，并**同步按钮焦点**（键盘导航）。
    ///
    /// 原版光标移动由框架层处理（`sub_410AF0` 的方向键分支），
    /// 越界是否回绕**没有直接证据**；这里取回绕，与
    /// [`crate::modes::title::SceneState::select`] 保持一致。
    ///
    /// # 高亮与音效跟着走（`docs/97` §1.3(4)）
    ///
    /// 方向键在原版里走 `0x620934C0(dir)` → 找到下一个 `CanFocus` 按钮 →
    /// `SetFocus`（`0x62093A70`）→ 切 `%sf` + 发 `0x484A(0,0)`。
    /// 所以键盘导航与鼠标悬停**是同一件事的两种输入**，焦点变化也必须
    /// 由同一个入口（[`Self::handle_focus_change`]）处理 ——
    /// 否则「用鼠标划过有声、用键盘换没声」，而那差别没有依据。
    fn select(&mut self, delta: isize) {
        // ★ docs/167：入场（`SetEffect(1)`）与退场（`SetEffect(2)`）期间引擎把
        // `g_mouse_flags` bit3 置位，`MoveFocus 0x620934C0` 在 `0x620934D9` 直接早退，
        // 按钮管理器也被 `sub_62092F60(btnmgr, 0)` 摘出焦点链。方向键/滚轮/BacklogPrev
        // 在这两段里不能移动 `selected`、不能 `focus_button`、不能响悬停音。
        if !self
            .scene
            .as_ref()
            .is_some_and(|scene| scene.phase == MenuPhase::Ready)
        {
            return;
        }
        let n = self.buttons.len();
        if n == 0 {
            return;
        }
        let cur = self.selected as isize;
        self.selected = (((cur + delta) % n as isize + n as isize) % n as isize) as usize;
        let (id, action) = self.buttons[self.selected];
        // 焦点 → `%sf` 高亮 + 悬停音效（`0x620934C0` → `SetFocus`）。
        let change = match self.scene.as_mut() {
            Some(scene) => scene.button_mgr.focus_button(id),
            None => FocusChange::None,
        };
        self.handle_focus_change(change);
        println!(
            "  [菜单] 选中 [{}/{}] → buttonID {id} {}（焦点按钮切 %sf）",
            self.selected + 1,
            n,
            action.label()
        );
    }

    /// 回车/点击：执行当前选中项。
    fn confirm(&mut self) -> MenuEvent {
        if self.pending_action.is_some() {
            return MenuEvent::Ignored;
        }
        let Some((id, action)) = self.buttons.get(self.selected).copied() else {
            println!("  [菜单] 没有按钮可确认");
            return MenuEvent::Ignored;
        };
        println!("  [菜单] 确定 buttonID {id} → {}", action.label());
        // 确认 / 取消音效：按**这个按钮自己的** `notify_flags`（`.rat` 的
        // `state & 0x7000`）选，而不是「按了回车就响一声」。
        // `pqscr00.rat` 实测按钮 `state = 0x3003`（`0x1000|0x2000`），
        // 所以走 `Some(1)` → `ses_0003.wav`（`docs/97` §2.2）。
        self.play_commit_sfx(id);
        match action.target() {
            None => {
                println!("         原版：95 触发 SetEffect(2) 退场动画，结束后 `state = 5` 回 ADV（`0x412DE7`）");
                if let Some(scene) = self.scene.as_mut() {
                    scene.start_exit();
                } else {
                    self.close();
                }
                MenuEvent::Close
            }
            Some(kind) => {
                println!(
                    "         原版：写场景四元组 `{{{}={}, …}}` 切到 `{}` 场景（`state = 4` + `SetEffect(1)`）",
                    kind.id(),
                    kind.entry_name(),
                    kind.entry_name()
                );
                self.pending_action = Some(action);
                if let Some(scene) = self.scene.as_mut() {
                    scene.start_exit();
                }
                MenuEvent::Chosen(action)
            }
        }
    }

    /// 至今请求过的 (悬停, 确认, 取消) 次数（测试用；没挂音效时全是 0）。
    ///
    /// `SysSfx::open_with(Err(..))` 打不开容器 ⇒ **不会真的起播放线程**，
    /// 但 `play_counts()` 会如实累加 —— 于是「哪个事件应该播哪个音效」能被
    /// 精确断言，不需要声卡、也不会在 CI 上真的发出声音。
    #[cfg(test)]
    fn sfx_play_counts_for_test(&self) -> (u64, u64, u64) {
        match self.sfx.as_ref() {
            Some(sfx) => sfx.play_counts(),
            None => (0, 0, 0),
        }
    }

    /// 当前选中的按钮（诊断/测试用）。
    #[cfg(test)]
    fn selected_action(&self) -> Option<MenuAction> {
        self.buttons.get(self.selected).map(|(_, a)| *a)
    }

    /// 纯逻辑夹具用的最小 **Ready** 场景（合成 1 对象 `.rat`，无 GPU 句柄）。
    ///
    /// docs/167：`select()` 的门禁是 `scene.phase == MenuPhase::Ready`（入场/退场期
    /// 方向键必须无效）。旧 `with_buttons_for_test` 配的是 `scene: None`，在门禁收紧后
    /// 两条纯逻辑测试被卡红；这里给它们一个真正处于稳态的 `MenuScene`，**不放宽门禁**。
    #[cfg(test)]
    fn ready_scene_for_test() -> MenuScene {
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes()); // fps
        b.extend_from_slice(&0u16.to_le_bytes()); // state16
        b.extend_from_slice(&25u32.to_le_bytes()); // frame
        b.extend_from_slice(&11u16.to_le_bytes()); // fade_in
        b.extend_from_slice(&23u16.to_le_bytes()); // fade_out
        b.extend_from_slice(&0u32.to_le_bytes()); // priority
        b.extend_from_slice(&1u32.to_le_bytes()); // 1 object
        let mut rec = [0u8; 32];
        rec[..9].copy_from_slice(b"pqbtn.t32");
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
        b.extend_from_slice(&0x3000u32.to_le_bytes()); // state
        b.extend_from_slice(&95i32.to_le_bytes()); // buttonID = 95
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes()); // owner
        b.extend_from_slice(&1u32.to_le_bytes()); // keyCount
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse
        key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
        key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
        key[32..36].copy_from_slice(&200i32.to_le_bytes()); // ptX
        key[36..40].copy_from_slice(&200i32.to_le_bytes()); // ptY
        b.extend_from_slice(&key);

        let rat = fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法");
        let mut table = TextureTable::new();
        table.insert("pqbtn.t32", 100, 40);
        let mut button_mgr = RatButtonManager::from_rat_filtered(&rat, |o| o.button_id == 95);
        button_mgr.set_exclusive_mode(true);
        button_mgr.set_focus();
        MenuScene {
            enter_end: 11,
            exit_end: 23,
            phase: MenuPhase::Ready,
            ms_per_frame: 16,
            tick: 11,
            remainder_ms: 0,
            rat,
            table,
            ids: vec![None],
            owned: Vec::new(),
            additive: vec![false],
            prm: PrmTable::new(),
            variant_ids: std::collections::BTreeMap::new(),
            button_mgr,
        }
    }

    /// 只装按钮、不加载资源的测试构造器 —— 让选中/确认逻辑能被单测直接驱动
    /// （`Renderer` 要真窗口，CI 上拿不到）。场景配一个 Ready 的合成 `MenuScene`，
    /// 以便 `select()` 的相位门禁在纯逻辑测试里与生产同义（docs/167）。
    #[cfg(test)]
    fn with_buttons_for_test(buttons: Vec<(i32, MenuAction)>) -> Self {
        Self {
            open: true,
            pending_open: false,
            scene: Some(Self::ready_scene_for_test()),
            retired: Vec::new(),
            buttons,
            selected: 0,
            pending_action: None,
            parent_selected: None,
            pending_selected: None,
            sfx: None,
        }
    }
}

// ---------------------------------------------------------------------------
// 加载
// ---------------------------------------------------------------------------

/// 加载菜单 `.rat` 并把贴图上传。返回 `(场景, 按钮表)`。
///
/// # 为什么走 `router` 而不是自己拼路径
///
/// 原版是「`ga_base.tbl` → `Menu.tbl` → `.rat`」三层跳（见模块文档）。
/// [`router::resolve`] 早就实现了这条链，而且 `--route` 与它共用同一条
/// 代码路径 —— 在这里再拼一遍只会让「命令行说会去 A、实际去了 B」重现。
fn load_menu(
    assets: &Assets,
    renderer: &mut Renderer,
) -> Result<(MenuScene, Vec<(i32, MenuAction)>), String> {
    let path = router::resolve(SceneRequest::plain(SceneKind::Menu), None)
        .map_err(|e| format!("路由 Menu 失败：{e}"))?;
    let entry = path
        .entry()
        .ok_or_else(|| format!("路由结果不是容器内条目：{path:?}"))?;

    let raw = assets
        .read_path(entry)
        .map_err(|e| format!("读不到 {entry}：{e}"))?;
    let rat = fmt_rat::Rat::parse(&raw).map_err(|e| format!("{entry} 解析失败：{e}"))?;
    if rat.num_objects() == 0 {
        return Err(format!("{entry} 里一个对象都没有"));
    }

    let names = collect_textures(&rat);
    let mut table = TextureTable::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());
    let mut additive = Vec::with_capacity(names.len());
    // docs/163：每一次成功 `load_texture`（= 一次 `upload_cached`）记一条；释放只认这张表。
    let mut owned: Vec<rt_gfx::TextureId> = Vec::new();
    // `.prm` 先建表：几何/混合位来自文件，颜色每帧由 `.rat` 关键帧驱动
    // （名字后缀只认一处：`crate::modes::collect_prms`）
    let (prm, _) = crate::modes::collect_prms(assets, &names);
    for name in &names {
        match load_texture(assets, renderer, name) {
            Ok(Some((w, h, id, add, prio))) => {
                owned.push(id);
                // `docs/152`：贴图头 `+0x08` 即子对象 priority（原版 `CGObj+0x0C`），
                // `plan_frame_with_prm` 按它排绘制次序（同值 tie 保持对象数组序）。
                table.insert_with_priority(name, w, h, prio);
                ids.push(Some(id));
                additive.push(add);
            }
            // 本来就不是贴图（`.prm` / `.tan` 特效参数）或取不到：填 0 面积，
            // `plan_frame` 会把对应四边形标成 visible == false
            Ok(None) | Err(_) => {
                table.insert(name, 0, 0);
                ids.push(None);
                additive.push(false);
            }
        }
    }

    // 按钮四态变体贴图：`%sf` / `%sl` / `%sb`（`docs/97` §1.1 / §1.2）。
    //
    // 原版 `AddButton`（`0x62092710`）在 `button_id != -1` 时对每个按钮的
    // 基础贴图名做三次 `sprintf`（`"%sf%s"` / `"%sl%s"` / `"%sb%s"`）+ 名字查找，
    // 找到就一起打开、并**预先隐藏**（`0x62092814` `push 1,1`）。容器里没有的
    // 那几张静默跳过 —— 原版 `OpenGObj` 返回 `NULL` 时不报错，只降级。
    //
    // 变体名一律走 `rt_rat_scene::variant_name`：名字的拼法只有一处真相
    // （最后一个 `.` 拆分主干与扩展名），上层不许自己 `format!("{stem}f{ext}")`。
    let mut variant_ids: std::collections::BTreeMap<(String, char), (rt_gfx::TextureId, u32, u32, bool)> =
        std::collections::BTreeMap::new();
    for index in 0..rat.num_objects() {
        if rat.objects()[index].button_id < 0 {
            continue;
        }
        // 像素来源要沿 `lMaster` 解析（`pixel_source`）：分组子对象抄的是父对象的图，
        // 用对象自己的名字会去找一张不存在的贴图。
        let base_name = rat.objects()[rt_rat_scene::pixel_source(&rat, index)]
            .name
            .clone();
        if base_name.is_empty() {
            continue;
        }
        for suffix in BUTTON_VARIANT_SUFFIXES {
            let Some(variant) = rt_rat_scene::variant_name(&base_name, suffix) else {
                // 没有 `.` → 原版也派生不出名字（`docs/97` §1.2 扫不到分隔符）
                continue;
            };
            // 不是贴图（`.prm` / `.tan` 变体）或容器里没有：**静默跳过**。
            // 原版 `OpenGObj` 返回 `NULL` 时也是这个效果（`docs/97` §1.2 的
            // 三次 `test eax, eax / je`），不报错、不降级成一整块缺失。
            if let Ok(Some((w, h, id, add, _prio))) = load_texture(assets, renderer, &variant) {
                owned.push(id);
                // `ids` 与 `table` 必须同下标（`SceneQuad::texture` 是下标）。
                // 正常情况下变体名不在 `collect_textures` 里，插入即追加；
                // 万一某个 `.rat` 真有个贴图恰好叫 `xxxf.t32`，这里回填到
                // 已有下标而不是盲目 `push` —— 否则 ids 与 table 会错位，
                // 画出来的东西「尺寸对、内容错」，极难查。
                let slot = table.insert(&variant, w, h);
                if slot == ids.len() {
                    ids.push(Some(id));
                    additive.push(add);
                } else {
                    if let Some(entry) = ids.get_mut(slot) {
                        *entry = Some(id);
                    }
                    if let Some(entry) = additive.get_mut(slot) {
                        *entry = add;
                    }
                }
                variant_ids.insert((base_name.to_ascii_lowercase(), suffix), (id, w, h, add));
            }
        }
    }

    // 按钮列表：按 buttonID 升序，只留表里认得的那几个。
    let mut buttons: Vec<(i32, MenuAction)> = rat
        .objects()
        .iter()
        .filter_map(|o| action_for_button(o.button_id).map(|a| (o.button_id, a)))
        .collect();
    buttons.sort_by_key(|(id, _)| *id);
    buttons.dedup_by_key(|(id, _)| *id);

    let mut button_mgr =
        RatButtonManager::from_rat_filtered(&rat, |o| action_for_button(o.button_id).is_some());
    button_mgr.set_exclusive_mode(true);
    button_mgr.set_focus();
    // 告诉按钮管理器「这个按钮在容器里到底有哪几张变体贴图」。
    //
    // 这**不是**可选的优化：`visual_for` 的回退链（`Blocked` → `Locked` →
    // `Normal`，见 `docs/97` §1.3(3) 的 `%sb` 缺失分支）就靠这三个布尔。
    // 全都当 `true` 会让「容器里没有 `%sb`」退化成「画一张不存在的图」。
    //
    // 实测 `pqscr00.rat` 的五个按钮**只有** `%sf`（`pqbtn00l.t32` / `pqbtn00b.t32`
    // 根本不在 `gadat032.pak` 里），所以 lock / block 都是 `false`。
    for index in 0..rat.num_objects() {
        let obj = &rat.objects()[index];
        if obj.button_id < 0 {
            continue;
        }
        let base_name = rat.objects()[rt_rat_scene::pixel_source(&rat, index)]
            .name
            .to_ascii_lowercase();
        let has = |suffix: char| variant_ids.contains_key(&(base_name.clone(), suffix));
        button_mgr.set_available_visuals(
            obj.button_id,
            VisualAvailability {
                focus: has('f'),
                lock: has('l'),
                block: has('b'),
            },
        );
    }

    let enter_end = if rat.fade_in > 0 {
        u32::from(rat.fade_in)
    } else {
        rest_tick(&rat, &table)
    };
    let exit_end = rat.end_tick().max(enter_end);

    let scene = MenuScene {
        enter_end,
        exit_end,
        phase: MenuPhase::Entering,
        ms_per_frame: rat.millis_per_frame().unwrap_or(16).max(1),
        tick: 0,
        remainder_ms: 0,
        rat,
        table,
        ids,
        owned,
        additive,
        prm,
        variant_ids,
        button_mgr,
    };
    Ok((scene, buttons))
}

/// 按名字取一张贴图、解码、上传。`Ok(None)` = 本来就不是贴图（不是错误）。
///
/// 与 [`super::rat_layer`] 里的同名私有函数逻辑相同；那边是 `fn`（模块私有），
/// 跨模块拿不到，所以这里独立一份而不是去改它的可见性 —— 改 `rat_layer`
/// 不在本任务写作用域内。
fn load_texture(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Result<Option<(u32, u32, rt_gfx::TextureId, bool, u32)>, String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(None);
    }
    // docs/146：暂停菜单 `.rat`（pqscr00 等）与 `\RatShow` 共用同一张进程级
    // 解码 LRU —— 每次打开菜单不再同步 `read_path + Surface::decode`；
    // docs/163：GPU 侧走常驻缓存（默认解码选项 → key 就是小写贴图名）；每次成功调用
    // = 调用方拿到 1 份引用，由 `load_menu` 记进 `MenuScene::owned`、`release_gpu` 恰好还一次。
    let img = crate::tex_cache::decode_image(assets, name)?;
    let id = renderer.upload_cached(name, &img.surface);
    // 第 5 项 = 贴图头 `+0x08` 的 priority（原版 `CGTexObj::Load` 写 `CGObj+0x0C`）。
    Ok(Some((img.width, img.height, id, img.additive, img.priority)))
}

// `Click` 走 [`MenuScene::hit_test`] —— 必须真的命中某个按钮的目标矩形才动作，
// 点空白处什么都不发生（原版 `0x4845` 是引擎做完命中测试后才发的）。

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_buttons_map_to_four_scenes_and_one_close() {
        // `sub_412C00` 跳表逐条对照：91→12、92→13、93→14、94→4、95→关闭
        assert_eq!(action_for_button(91), Some(MenuAction::Load));
        assert_eq!(action_for_button(92), Some(MenuAction::Save));
        assert_eq!(action_for_button(93), Some(MenuAction::Config));
        assert_eq!(action_for_button(94), Some(MenuAction::GoTitle));
        assert_eq!(action_for_button(95), Some(MenuAction::Close));
    }

    /// **点「存档」（按钮 92）⇒ 真的能进到 `SAVELOAD` 的存档界面**。
    ///
    /// 链（全程不碰 GPU，与 `title/mod.rs` 的
    /// `PhaseTransition::OpenAdvOverlay` 分支同一条）：
    ///
    /// ```text
    /// buttonID 92 ─▶ MenuAction::Save
    ///             ─▶ scene_request()  = SceneRequest{kind: Save}
    ///             ─▶ router::resolve  = dat\gadat032.pak+pfscr10.rat
    ///             ─▶ SaveLoadMode::from_scene_name("pfscr10.rat") = Save
    /// ```
    ///
    /// # 这条钉住的是什么决策
    ///
    /// 补 `rule_for(Save)` 之前，这条链在第三步断掉：`RouteError::NoRule(Save)`，
    /// `title/mod.rs` 只打一行「[叠层] 路由解析失败」然后**留在 ADV** ——
    /// 玩家点「存档」毫无反应，且症状（什么都没发生）离原因（缺一条查表规则）
    /// 隔了两层。所以这里一路断言到「认出来的模式是 Save」，而不是只断言
    /// 「按钮 92 有动作」（那在上一条测试里已经成立，挡不住这个 bug）。
    ///
    /// 后面「扫 11 槽 → 点槽弹确认 → 写盘」由
    /// `title::tests::saveload_save_mode_writes_a_real_save_file_after_confirmation`
    /// 钉住（那份测试用的正是 `pfscr10.rat` + `with_save_dir` 临时目录）。
    #[test]
    fn save_button_reaches_the_saveload_save_screen() {
        use crate::modes::router::{self, SceneKind};
        use crate::modes::title::saveload::SaveLoadMode;

        let action = action_for_button(92).expect("按钮 92 必须有动作");
        assert_eq!(action, MenuAction::Save);
        let request = action.scene_request().expect("「存档」有目标场景");

        // 请求里的类型号必须是原版写进 `[app+796]` 的 13（`mov ..., 0Dh`）。
        assert_eq!(request.kind, SceneKind::Save);
        assert_eq!(request.kind.id(), 13, "存档场景号必须是 13");

        // 没有资源目录（CI 上常见）时只验到「请求正确」为止：
        // 这条链的前两跳是纯逻辑，本来就不依赖容器。
        if !fmt_hub::data_dir().is_dir() {
            return;
        }

        let path = match router::resolve(request, None) {
            Ok(p) => p,
            Err(e) => panic!("点「存档」不该报路由失败（缺 RouteRule），实际：{e}"),
        };
        let rat = path.entry().expect("必须返回一个容器内条目名");
        assert_eq!(rat, "pfscr10.rat", "存档界面底图");
        assert_eq!(path.pak(), Some("gadat032.pak"));

        // 以这张 `.rat` 开场时，界面必须是 **Save** 模式 ——
        // 否则会以读档模式打开（槽位 210..220、空槽禁用、返回 222），
        // 玩家点「存档」却进了读档界面。
        let mode = SaveLoadMode::from_scene_name(rat).expect("必须是存取档界面");
        assert_eq!(mode, SaveLoadMode::Save);
        assert_eq!(mode.slot_button_base(), 230, "存档槽位按钮基号 230");
        assert_eq!(mode.return_button_id(), 242, "存档返回按钮 242");
        assert_eq!(
            mode.button_id_to_slot(230),
            Some(0),
            "230 → 槽 0（ga01.sav）"
        );
        assert_eq!(mode.button_id_to_slot(210), None, "存档模式不认读档的 210");
        assert!(!mode.is_return_button(222), "存档模式不认 222 返回");
        assert!(mode.is_return_button(242));
    }

    #[test]
    fn button_ids_outside_91_to_95_are_unknown() {
        // 标题菜单用的是 1..5，**不能**串过来 —— 两张 .rat 的 buttonID 是两套编号。
        for id in [-1, 0, 1, 5, 90, 96, 100] {
            assert_eq!(action_for_button(id), None, "buttonID {id} 不该有动作");
        }
    }

    #[test]
    fn targets_match_the_quartet_type_ids() {
        assert_eq!(MenuAction::Load.target().map(SceneKind::id), Some(12));
        assert_eq!(MenuAction::Save.target().map(SceneKind::id), Some(13));
        assert_eq!(MenuAction::Config.target().map(SceneKind::id), Some(14));
        assert_eq!(MenuAction::GoTitle.target().map(SceneKind::id), Some(4));
        // 关闭没有目标场景：它回 ADV，不写四元组
        assert_eq!(MenuAction::Close.target(), None);
    }

    #[test]
    fn forward_table_is_sorted_by_button_id() {
        // 选中项是按这个顺序排的，乱序会让上下键跳来跳去
        let ids: Vec<i32> = MENU_BUTTON_FORWARD.iter().map(|(id, _)| *id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(ids, sorted);
    }

    #[test]
    fn selection_wraps_at_both_ends() {
        let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
        assert_eq!(menu.selected_action(), Some(MenuAction::Load));

        menu.select(-1); // 从第 0 项往上 → 绕到最后一个
        assert_eq!(menu.selected_action(), Some(MenuAction::Close));

        menu.select(1); // 再往下 → 绕回第一个
        assert_eq!(menu.selected_action(), Some(MenuAction::Load));

        for _ in 0..5 {
            menu.select(1);
        }
        assert_eq!(menu.selected_action(), Some(MenuAction::Load));
    }

    /// 父级恢复（HANDOFF #4）：菜单进子界面记住选中项，close 不清，
    /// 返回时重开且选中项回到原位；非菜单叠层不误开；一次性。
    #[test]
    fn parent_restore_reopens_at_remembered_selection_once() {
        let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
        menu.select(1);
        menu.select(1);
        assert_eq!(menu.selected_action(), Some(MenuAction::Config));
        menu.remember_parent();
        menu.close();
        assert!(!menu.is_open());
        assert!(menu.restore_parent(), "子界面返回必须恢复父级菜单");
        assert!(menu.is_open());
        assert_eq!(menu.take_parent_selected(5), 2, "选中项回到进子界面那一项");
        assert!(!menu.restore_parent(), "恢复是一次性的");
        // 越界记忆回 0；无记忆普通打开回 0。
        menu.selected = 9;
        menu.remember_parent();
        assert_eq!(menu.take_parent_selected(5), 0);
        assert_eq!(menu.take_parent_selected(5), 0);
        // 残留防护：恢复后提前关闭，资格已消费、待恢复选中已清，
        // 下一次叠层返回/普通打开都不误开、不恢复旧选项。
        menu.selected = 1;
        menu.remember_parent();
        menu.close();
        assert!(menu.restore_parent());
        menu.close();
        assert!(!menu.restore_parent(), "资格已消费，不得残留误开");
        assert_eq!(menu.take_parent_selected(5), 0);
        // 没从菜单进过：不误开。
        let mut fresh = Menu::new();
        assert!(!fresh.restore_parent());
        assert!(!fresh.is_open());
    }

    #[test]
    fn empty_menu_ignores_movement() {
        let mut menu = Menu::with_buttons_for_test(Vec::new());
        menu.select(1);
        menu.select(-1);
        assert_eq!(menu.selected_action(), None);
    }

    #[test]
    fn confirm_on_close_returns_close() {
        let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
        // 移到最后一个（关闭）
        menu.select(-1);
        assert_eq!(menu.selected_action(), Some(MenuAction::Close));
        assert_eq!(menu.confirm(), MenuEvent::Close);
    }

    #[test]
    fn confirm_on_scene_button_queues_pending_action_and_blocks_duplicate() {
        let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
        // 第 0 项 = 读档：确认后记录 pending_action，防止重复点击。
        assert_eq!(menu.confirm(), MenuEvent::Chosen(MenuAction::Load));
        assert!(menu.is_open());
        assert_eq!(menu.confirm(), MenuEvent::Ignored, "重复点击必须被防重入拦截");
        assert_eq!(menu.take_pending_action(), Some(MenuAction::Load));
        assert_eq!(menu.take_pending_action(), None);
    }

    #[test]
    fn chosen_config_emits_scene_14() {
        let req = MenuAction::Config
            .scene_request()
            .expect("Config 必须产生场景请求");
        assert_eq!(req.kind, SceneKind::Config);
        assert_eq!(req.kind.id(), 14);
        assert_eq!(
            req.config,
            Some(Restrictions {
                voice: false,
                restricted_items: true,
            })
        );
        assert_eq!(req.dialog, None);
    }

    #[test]
    fn chosen_go_title_emits_dialog_variant_4() {
        let req = MenuAction::GoTitle
            .scene_request()
            .expect("GoTitle 必须产生场景请求");
        assert_eq!(req.kind, SceneKind::Dialog);
        assert_eq!(req.dialog, Some(DialogVariant::GoTitle));
        assert_eq!(req.dialog.map(DialogVariant::id), Some(4));
        assert_eq!(req.config, None);
    }

    #[test]
    fn scene_request_rejects_missing_variant() {
        let req = MenuAction::GoTitle
            .scene_request()
            .expect("GoTitle 必须产生场景请求");
        assert_ne!(
            req,
            SceneRequest::plain(SceneKind::Dialog),
            "GoTitle 绝不能退化成不带变体的 plain(Dialog)"
        );
        assert!(matches!(
            SceneRequest::from_engine_fields(SceneKind::Dialog.id(), None),
            Err(router::RouteError::MissingDialogVariant)
        ));
    }

    #[test]
    fn escape_without_loaded_scene_is_swallowed() {
        // 「已请求、还没加载」那一小段：场景是 `None`，事件被吞掉 ——
        // 不能让 Esc 在这时穿透到 ADV 的其它层级。
        let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
        // docs/167：`with_buttons_for_test` 现在配一个 Ready 的合成场景（让 `select`
        // 的相位门禁在纯逻辑测试里生效）；本条测的是「已请求、**还没加载**」那一小段，
        // 显式把场景摘成 `None` 以还原现场。
        menu.scene = None;
        assert!(menu.is_open());
        assert_eq!(menu.handle(InputEvent::Cancel), MenuEvent::Ignored);
        // 仍然是开着的（没被误关）
        assert!(menu.is_open());
    }

    /// 只装 `.rat` 几何、不上传贴图的场景构造器 —— 命中测试只需要
    /// `plan_frame` 算出的 `dest` 矩形，不需要 GPU。
    fn scene_without_gpu(assets: &Assets, rest: u32) -> MenuScene {
        let raw = assets
            .read_path("pqscr00.rat")
            .expect("pqscr00.rat 必须在容器里");
        let rat = fmt_rat::Rat::parse(&raw).expect(".rat 必须能解析");
        let names = collect_textures(&rat);
        // `.prm` 表用**真实字节**建：遮罩的几何/混合位就在 `pqeff00.prm` 里，
        // 颜色每帧由 `pqscr00.rat` obj0 的关键帧决定（不需要 GPU）。
        // 返回的 priority 表 = 每个 `.prm` 文件头 `+0x08`（`CGObj+0x0C` 排序主键）。
        let (prm, prm_priorities) = crate::modes::collect_prms(assets, &names);
        // `docs/152`：与生产 `load_menu` 同形 —— 贴图登记头 priority、`.prm` 登记 aux，
        // 共享层 `plan_frame_with_prm` 才会给出原版子对象树序（不是数组序）。
        let mut table = TextureTable::with_capacity(names.len());
        for name in &names {
            let header = assets
                .read_path(name)
                .ok()
                .and_then(|b| fmt_image::Header::parse(&b).ok());
            match header {
                Some(h) => {
                    table.insert_with_priority(name, h.width, h.height, h.priority);
                }
                None => match prm_priorities.get(&name.to_ascii_lowercase()) {
                    Some(&p) => {
                        table.insert_with_priority(name, 0, 0, p);
                    }
                    None => {
                        table.insert(name, 0, 0);
                    }
                },
            }
        }
        let ids: Vec<Option<rt_gfx::TextureId>> = vec![None; names.len()];
        let mut button_mgr =
            RatButtonManager::from_rat_filtered(&rat, |o| action_for_button(o.button_id).is_some());
        button_mgr.set_exclusive_mode(true);
        button_mgr.set_focus();
        // 变体贴图**不上传**（没有 GPU），但把「容器里有没有这张」如实填进
        // `variant_ids` 与 `available_visuals` —— 这两件事正是 `%sf` 高亮的判据，
        // 而且都不需要 GPU。句柄用记录号自增的假 `TextureId` 代替，
        // 于是 `sprites()` 提交了哪张贴图可以被精确断言。
        let mut variant_ids: std::collections::BTreeMap<
            (String, char),
            (rt_gfx::TextureId, u32, u32, bool),
        > = std::collections::BTreeMap::new();
        let mut next_handle = 1000u32;
        for index in 0..rat.num_objects() {
            if rat.objects()[index].button_id < 0 {
                continue;
            }
            let base = rat.objects()[rt_rat_scene::pixel_source(&rat, index)]
                .name
                .clone();
            for suffix in BUTTON_VARIANT_SUFFIXES {
                let Some(variant) = rt_rat_scene::variant_name(&base, suffix) else {
                    continue;
                };
                let Ok(bytes) = assets.read_path(&variant) else {
                    continue;
                };
                let Ok(header) = fmt_image::Header::parse(&bytes) else {
                    continue;
                };
                next_handle += 1;
                variant_ids.insert(
                    (base.to_ascii_lowercase(), suffix),
                    (rt_gfx::TextureId(next_handle), header.width, header.height, header.is_additive()),
                );
            }
        }
        for index in 0..rat.num_objects() {
            let id = rat.objects()[index].button_id;
            if id < 0 {
                continue;
            }
            let base = rat.objects()[rt_rat_scene::pixel_source(&rat, index)]
                .name
                .to_ascii_lowercase();
            let has = |suffix: char| variant_ids.contains_key(&(base.clone(), suffix));
            button_mgr.set_available_visuals(
                id,
                VisualAvailability {
                    focus: has('f'),
                    lock: has('l'),
                    block: has('b'),
                },
            );
        }
       let additive = vec![false; ids.len()];
       MenuScene {
            exit_end: rat.end_tick().max(rest),
            enter_end: rest,
            phase: MenuPhase::Ready,
            rat,
            table,
            ids,
            owned: Vec::new(),
            additive,
            prm,
            variant_ids,
            ms_per_frame: 16,
            tick: rest,
            remainder_ms: 0,
            button_mgr,
        }
    }

    /// 点空白处**不能**执行任何动作 —— 这是早先的实现 bug
    /// （`Click` 被无条件当 `Confirm`，点角落也会执行当前选中项）。
    #[test]
    fn click_on_empty_space_does_nothing() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = scene_without_gpu(&assets, 10);
        // 屏幕四角都在面板之外（面板在 (229,134)..(400,300) 一带）
        for (x, y) in [(0.0, 0.0), (639.0, 0.0), (0.0, 479.0), (639.0, 479.0)] {
            assert_eq!(scene.hit_test(x, y), None, "({x},{y}) 不该命中任何按钮");
        }
    }

    /// 点中每个按钮的矩形中心，必须命中它自己的 `buttonID`。
    #[test]
    fn click_on_each_button_hits_its_own_id() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = scene_without_gpu(&assets, 10);
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);

        let mut checked = 0;
        for quad in plan.visible_quads() {
            let Some(obj) = scene.rat.objects().get(quad.source_object) else {
                continue;
            };
            if action_for_button(obj.button_id).is_none() {
                continue; // 底座 / 特效对象
            }
            let d = quad.dest;
            let cx = d.x as f32 + d.w as f32 / 2.0;
            let cy = d.y as f32 + d.h as f32 / 2.0;
            assert_eq!(
                scene.hit_test(cx, cy),
                Some(obj.button_id),
                "buttonID {} 的中心 ({cx},{cy}) 该命中自己",
                obj.button_id
            );
            checked += 1;
        }
        assert_eq!(checked, 5, "pqscr00.rat 应有 5 个按钮对象");
    }

    /// 面板底座（`pqbase.t32`，`buttonID = -1`）盖住的地方，
    /// 点它**不能**返回一个不存在的按钮 —— 要么命中下面的真按钮，要么是 `None`。
    #[test]
    fn click_on_backdrop_never_returns_a_fake_button() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = scene_without_gpu(&assets, 10);
        // 底座中心偏上，通常落在第一个按钮之外的空白处
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
        for quad in plan.visible_quads() {
            let Some(obj) = scene.rat.objects().get(quad.source_object) else {
                continue;
            };
            if obj.button_id >= 0 {
                continue;
            }
            let d = quad.dest;
            if d.w == 0 || d.h == 0 {
                continue;
            }
            // 底座最上沿往里一点（按钮之间的间隙）
            let x = d.x as f32 + 2.0;
            let y = d.y as f32 + 2.0;
            if let Some(id) = scene.hit_test(x, y) {
                // 命中就只能是真按钮，不能是底座自己
                assert!(
                    action_for_button(id).is_some(),
                    "命中区返回了没有动作的 buttonID {id}"
                );
            }
        }
    }

    #[test]
    fn confirm_on_scene_button_returns_chosen_and_starts_pending_transition() {
        for action in [
            MenuAction::Load,
            MenuAction::Save,
            MenuAction::Config,
            MenuAction::GoTitle,
        ] {
            let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
            let idx = MENU_BUTTON_FORWARD
                .iter()
                .position(|(_, a)| *a == action)
                .expect("动作必须在表里");
            menu.selected = idx;
            assert_eq!(menu.confirm(), MenuEvent::Chosen(action));
            assert!(menu.is_open(), "{} 退场期间菜单应保持打开", action.label());
            assert_eq!(menu.take_pending_action(), Some(action));
        }
    }

    #[test]
    fn is_open_covers_the_pending_phase() {
        let mut menu = Menu::new();
        assert!(!menu.is_open());
        menu.request_open();
        // 还没加载，但「开着」—— 否则这段时间 Esc 会穿透到 ADV 的其它层级
        assert!(menu.is_open());
        menu.close();
        assert!(!menu.is_open());
    }

    #[test]
    fn close_clears_everything() {
        let mut menu = Menu::with_buttons_for_test(MENU_BUTTON_FORWARD.to_vec());
        menu.select(2);
        menu.close();
        assert!(!menu.is_open());
        assert_eq!(menu.selected_action(), None);
        assert!(menu.sprites().is_empty());
    }

    // ---- 以下测试要真实资源；没有 D:\ga 时跳过（与 rat_layer 的取向一致）----

    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    /// `ga_base.tbl:TEX32:MENU → Menu.tbl:[MENU]:MENU → pqscr00.rat`
    /// 这条链必须能查到，且落到 `pqscr00.rat`。
    #[test]
    fn menu_route_resolves_to_pqscr00() {
        if real_assets().is_none() {
            return;
        }
        let path = router::resolve(SceneRequest::plain(SceneKind::Menu), None)
            .expect("Menu 路由必须能解析");
        assert_eq!(path.entry(), Some("pqscr00.rat"));
    }

    /// 真实场景的按钮必须正好是 91..95 那五个动作，一个不多一个不少。
    #[test]
    fn real_scene_has_the_five_documented_buttons() {
        let Some(assets) = real_assets() else {
            return;
        };
        let raw = assets
            .read_path("pqscr00.rat")
            .expect("pqscr00.rat 必须在容器里");
        let rat = fmt_rat::Rat::parse(&raw).expect(".rat 必须能解析");
        let mut found: Vec<(i32, MenuAction)> = rat
            .objects()
            .iter()
            .filter_map(|o| action_for_button(o.button_id).map(|a| (o.button_id, a)))
            .collect();
        found.sort_by_key(|(id, _)| *id);
        assert_eq!(found, MENU_BUTTON_FORWARD.to_vec());
    }

    /// 定格 tick 必须落在「所有按钮都是 100% 缩放」的那一段，而不是
    /// `end_tick - 1`（那是压扁的收场帧）。
    #[test]
    fn rest_tick_lands_on_a_fully_drawn_frame() {
        let Some(assets) = real_assets() else {
            return;
        };
        let raw = assets
            .read_path("pqscr00.rat")
            .expect("pqscr00.rat 必须在容器里");
        let rat = fmt_rat::Rat::parse(&raw).expect(".rat 必须能解析");

        // 只需要尺寸，不需要 GPU：用贴图头填表
        let names = collect_textures(&rat);
        let mut table = TextureTable::with_capacity(names.len());
        for name in &names {
            let size = assets
                .read_path(name)
                .ok()
                .and_then(|b| fmt_image::Header::parse(&b).ok())
                .map(|h| (h.width, h.height))
                .unwrap_or((0, 0));
            table.insert(name, size.0, size.1);
        }

        let rest = rest_tick(&rat, &table);
        // 实测 t=10..12 是三个拉伸到 (100,100) 的帧；取最早 → 10
        assert_eq!(rest, 10, "pqscr00.rat 的定格 tick");
        assert!(rest < rat.end_tick(), "不能停在 end_tick（那是收场帧）");

        // 那一帧必须真的画得出东西
        let plan = plan_frame(&rat, rest, &table);
        assert!(
            plan.visible_quads().count() >= 5,
            "定格帧至少要有 5 个可见四边形"
        );
    }

    #[test]
    fn menu_scene_uses_exclusive_rat_button_manager_for_move_and_click() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = scene_without_gpu(&assets, 10);
        assert!(
            scene.button_mgr.is_exclusive(),
            "M1/M2：菜单 RAT 必须开启独占模式"
        );
        assert!(scene.button_mgr.has_exclusive_focus());
        assert_eq!(scene.button_mgr.enum_button_ids(), vec![91, 92, 93, 94, 95]);

        // 找到 Close (95) 的中心点
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
        let close_quad = plan
            .visible_quads()
            .find(|q| scene.rat.objects()[q.source_object].button_id == 95)
            .expect("95 关闭按钮必须可见");
        let cx = close_quad.dest.x as f32 + close_quad.dest.w as f32 / 2.0;
        let cy = close_quad.dest.y as f32 + close_quad.dest.h as f32 / 2.0;

        assert_eq!(scene.on_pointer_move(cx, cy), Some(95));
        assert_eq!(scene.click(cx, cy), Some(95));
        assert_eq!(scene.on_pointer_move(0.0, 0.0), None);
        assert_eq!(scene.click(0.0, 0.0), None);
    }

    #[test]
    fn menu_enter_exit_animation_and_pqeff00_mask_alpha() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = scene_without_gpu(&assets, 0);
        // 真实 pqscr00.rat: fade_in = 11, fade_out = 23, fps = 60 -> 16 ms/frame
        assert_eq!(scene.rat.fade_in, 11);
        assert_eq!(scene.rat.end_tick(), 23);
        scene.enter_end = u32::from(scene.rat.fade_in);
        scene.exit_end = scene.rat.end_tick();
        scene.phase = MenuPhase::Entering;

        // t=0 时遮罩 alpha=0（全透明），按钮 stretch=(150,0) 不可见。
        // 几何来自 `pqeff00.prm` 的顶点（所以必须走 `plan_frame_with_prm`）
        let plan0 = plan_frame_with_prm(&scene.rat, scene.tick, &scene.table, &scene.prm);
        assert_eq!(plan0.quads[0].alpha, 0);
        assert_eq!(
            plan0.quads[0].solid,
            Some(rt_rat_scene::SolidFill { additive: false }),
            "pqeff00.prm 不是加法混合（state & 2 == 0）"
        );

        // 推进入场动画到 t=11（每步上限 3 帧 → 需要多帧）
        for _ in 0..10 {
            assert!(!scene.advance(0.05));
        }
        assert_eq!(scene.tick, 11);
        assert_eq!(scene.phase, MenuPhase::Ready);

        // t=11 时 pqeff00.prm 遮罩 640x480 alpha=127，按钮 100% 展开
        let plan11 = plan_frame_with_prm(&scene.rat, scene.tick, &scene.table, &scene.prm);
        assert_eq!(
            plan11.quads[0].dest,
            rt_rat_scene::Rect::new(0, 0, 640, 480)
        );
        assert_eq!(plan11.quads[0].alpha, 127);

        // 触发退场：从 t=11 开始，防重入
        scene.start_exit();
        assert_eq!(scene.phase, MenuPhase::Exiting);
        assert_eq!(scene.tick, 11);
        // 再次调用 start_exit 不会重置 tick
        assert!(!scene.advance(0.032));
        let mid_tick = scene.tick;
        assert!(mid_tick > 11 && mid_tick < 23);
        scene.start_exit();
        assert_eq!(scene.tick, mid_tick);

        // 推进到 t=23 完成退场并通知关闭菜单
        let mut closed = false;
        for _ in 0..10 {
            if scene.advance(0.05) {
                closed = true;
                break;
            }
        }
        assert!(closed, "退场到 fade_out=23 时必须通知关闭菜单");
        assert_eq!(scene.tick, 23);
        let plan23 = plan_frame_with_prm(&scene.rat, scene.tick, &scene.table, &scene.prm);
        assert_eq!(plan23.quads[0].alpha, 0, "退场结束遮罩应淡回 0");
    }

    /// MENU 的 `pqeff00.prm` 遮罩必须作为**纯色四边形**提交，颜色逐 tick 跟关键帧走。
    ///
    /// # 这条与前一条的区别
    ///
    /// 前一条断言的是 `plan`（`SceneQuad`）里的 alpha；这一条断言的是
    /// **最终交给渲染器的 `SpriteDraw`** —— 也就是「颜色真的走到了顶点色」。
    /// 接线前这里是一张 1×1 纯黑贴图：`SpriteDraw.texture` 有个真句柄、`solid` 是
    /// `None`，黑场的浓度只能靠 `alpha` 变，而颜色永远是纯黑 —— 谁也没接上
    /// 「关键帧 `diffuse` 的 RGB」这条路。
    ///
    /// 关键帧（`tools/probe_rat.py --name pqscr00.rat` obj0）：
    /// `t=0 → 0x00`、`t=6 → 0x7F`、`t=13 → 0x7F`、`t=18 → 0x1F`、`t=22 → 0x00`。
    #[test]
    fn menu_mask_is_submitted_as_a_keyframed_solid_quad() {
        let Some(assets) = real_assets() else { return };
        let mut scene = scene_without_gpu(&assets, 10);
        scene.enter_end = u32::from(scene.rat.fade_in);
        scene.exit_end = scene.rat.end_tick();

        for (tick, expect) in [
            (0u32, None),
            (6, Some([0u8, 0, 0, 0x7F])),
            (13, Some([0, 0, 0, 0x7F])),
            (18, Some([0, 0, 0, 0x1F])),
            (22, None),
        ] {
            scene.tick = tick;
            let sprites = scene.sprites();
            let solids: Vec<_> = sprites.iter().filter(|s| s.solid.is_some()).collect();
            match expect {
                None => assert!(
                    solids.is_empty(),
                    "t={tick}：遮罩 A=0，不该提交纯色四边形（实际 {}）",
                    solids.len()
                ),
                Some(rgba) => {
                    assert_eq!(solids.len(), 1, "t={tick}：菜单只有一张 `.prm`");
                    let mask = solids[0];
                    assert_eq!(
                        mask.solid,
                        Some(rgba),
                        "t={tick}：遮罩色必须来自 `pqscr00.rat` obj0 的关键帧"
                    );
                    assert_eq!(mask.alpha, 255, "t={tick}：颜色已带 A，不得再乘 alpha");
                    assert_eq!(
                        (mask.x, mask.y, mask.size),
                        (0.0, 0.0, Some((640.0, 480.0))),
                        "t={tick}：几何来自 `pqeff00.prm` 的顶点"
                    );
                    assert_eq!(
                        mask.texture.0,
                        u32::MAX,
                        "t={tick}：纯色四边形不采样贴图（哨兵句柄）"
                    );
                }
            }
            // `scene_without_gpu` 的贴图句柄全是 `None`（它只为命中测试造几何），
            // 所以这里唯一该出现的精灵就是遮罩本身 —— 它**必须**活过 `ids` 检查，
            // 这正是「先查句柄再分流」那个错误写法的对照。
            assert_eq!(
                sprites.len(),
                solids.len(),
                "t={tick}：句柄全为 None 时只该剩下纯色四边形"
            );
        }
    }

    #[test]
    fn menu_phase_enter_exit_and_click_gating() {
        // 纯内存合成 1 按钮 RAT（fade_in=11, fade_out=23, fps=60），不依赖 D:\ga
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes()); // fps
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&25u32.to_le_bytes()); // frame
        b.extend_from_slice(&11u16.to_le_bytes()); // fade_in
        b.extend_from_slice(&23u16.to_le_bytes()); // fade_out
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes()); // 1 object
        let mut rec = [0u8; 32];
        rec[..9].copy_from_slice(b"pqbtn.t32");
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&0x3000u32.to_le_bytes());
        b.extend_from_slice(&95i32.to_le_bytes()); // buttonID = 95 (Close)
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes()); // owner
        b.extend_from_slice(&1u32.to_le_bytes()); // keyCount
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse
        key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
        key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
        key[32..36].copy_from_slice(&200i32.to_le_bytes()); // ptX
        key[36..40].copy_from_slice(&200i32.to_le_bytes()); // ptY
        b.extend_from_slice(&key);

        let rat = fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法");
        let mut table = TextureTable::new();
        table.insert("pqbtn.t32", 100, 40);
        let mut button_mgr = RatButtonManager::from_rat_filtered(&rat, |o| o.button_id == 95);
        button_mgr.set_exclusive_mode(true);
        button_mgr.set_focus();

        let scene = MenuScene {
            enter_end: 11,
            exit_end: 23,
            phase: MenuPhase::Entering,
            ms_per_frame: 16,
            tick: 0,
            remainder_ms: 0,
            rat,
            table,
            ids: vec![None],
            owned: Vec::new(),
            additive: vec![false],
            prm: PrmTable::new(),
            variant_ids: std::collections::BTreeMap::new(),
            button_mgr,
        };
        let mut menu = Menu {
            open: true,
            pending_open: false,
            retired: Vec::new(),
            scene: Some(scene),
            buttons: vec![(95, MenuAction::Close)],
            selected: 0,
            pending_action: None,
            parent_selected: None,
            pending_selected: None,
            sfx: None,
        };

        // 入场期间（tick < 11）点击按钮应被屏蔽（SetEffect(1) 禁用点击）
        assert_eq!(
            menu.handle(InputEvent::Click { x: 250.0, y: 220.0 }),
            MenuEvent::Ignored
        );
        assert!(menu.is_open());

        // 推进入场到 Ready（11 帧 × 16ms = 176ms，分步喂入）
        for _ in 0..4 {
            menu.tick(0.05, false);
        }
        assert_eq!(menu.scene.as_ref().unwrap().phase, MenuPhase::Ready);
        assert_eq!(menu.scene.as_ref().unwrap().tick, 11);

        // Ready 后点 95 按钮：触发退场而非立刻关闭，is_open() 仍为 true
        assert_eq!(
            menu.handle(InputEvent::Click { x: 250.0, y: 220.0 }),
            MenuEvent::Close
        );
        assert!(
            menu.is_open(),
            "退场期间菜单必须保持打开以便播放 11..23 动画"
        );
        assert_eq!(menu.scene.as_ref().unwrap().phase, MenuPhase::Exiting);

        // 退场期间再按 Esc 应防重入（忽略）
        assert_eq!(menu.handle(InputEvent::Cancel), MenuEvent::Ignored);

        // 推进约 192ms 完成退场动画，menu 自动关闭
        for _ in 0..4 {
            menu.tick(0.05, false);
        }
        assert!(!menu.is_open(), "退场到达 t=23 后必须关闭菜单");
    }

    /// 合成一个 1 按钮菜单（fade_in=11 / fade_out=23 / fps=60），指定相位与当前 tick。
    fn menu_for_ctrl_test(phase: MenuPhase, tick: u32) -> Menu {
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes()); // fps
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&25u32.to_le_bytes()); // frame
        b.extend_from_slice(&11u16.to_le_bytes()); // fade_in
        b.extend_from_slice(&23u16.to_le_bytes()); // fade_out
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes()); // 1 object
        let mut rec = [0u8; 32];
        rec[..9].copy_from_slice(b"pqbtn.t32");
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&0x3000u32.to_le_bytes());
        b.extend_from_slice(&95i32.to_le_bytes()); // buttonID = 95 (Close)
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes()); // owner
        b.extend_from_slice(&1u32.to_le_bytes()); // keyCount
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse
        key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
        key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
        key[32..36].copy_from_slice(&200i32.to_le_bytes()); // ptX
        key[36..40].copy_from_slice(&200i32.to_le_bytes()); // ptY
        b.extend_from_slice(&key);

        let rat = fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法");
        let mut table = TextureTable::new();
        table.insert("pqbtn.t32", 100, 40);
        let mut button_mgr = RatButtonManager::from_rat_filtered(&rat, |o| o.button_id == 95);
        button_mgr.set_exclusive_mode(true);
        button_mgr.set_focus();
        let scene = MenuScene {
            enter_end: 11,
            exit_end: 23,
            phase,
            ms_per_frame: 16,
            tick,
            remainder_ms: 0,
            rat,
            table,
            ids: vec![None],
            owned: Vec::new(),
            additive: vec![false],
            prm: PrmTable::new(),
            variant_ids: std::collections::BTreeMap::new(),
            button_mgr,
        };
        Menu {
            open: true,
            pending_open: false,
            retired: Vec::new(),
            scene: Some(scene),
            buttons: vec![(95, MenuAction::Close)],
            selected: 0,
            pending_action: None,
            parent_selected: None,
            pending_selected: None,
            sfx: None,
        }
    }

    /// ★ 菜单 `.rat` 入场/退场的 Ctrl ×10（原版 MENU/GAMEOVER `[3] Update`
    /// `0x4127F0`，`GA_chs_window.c:14369-14384`：`if (GetAsyncKeyState(17) & 0x8001)
    /// v3 *= 10; CGMan::UpdateObjects(cman, v3)`）。
    ///
    /// `CGRatObj::Update` 每次最多吃 3 tick（`sub_62094A10` 的 `if (v9 >= 3) v9 = 3`），
    /// 60 fps 下 16 ms ×10 = 160 ms → 10 tick → 钳 3。不按 Ctrl 就是 1 tick。
    ///
    /// 变异：去掉 `let dt = if ctrl_held { dt * 10.0 } else { dt };` ⇒ 两条
    /// `fast` 断言红（fast 变成 1 tick，与 slow 相同）。
    #[test]
    fn ctrl_held_speeds_up_menu_enter_and_exit_animation_x10() {
        // 入场：16 ms → 不按 Ctrl 1 tick，按 Ctrl 3 tick（×10 后钳到 CGRatObj 上限 3）。
        let mut slow = menu_for_ctrl_test(MenuPhase::Entering, 0);
        slow.tick(0.016, false);
        assert_eq!(slow.scene.as_ref().unwrap().tick, 1, "不按 Ctrl：16 ms → 1 tick");
        assert_eq!(slow.scene.as_ref().unwrap().phase, MenuPhase::Entering);

        let mut fast = menu_for_ctrl_test(MenuPhase::Entering, 0);
        fast.tick(0.016, true);
        assert_eq!(
            fast.scene.as_ref().unwrap().tick,
            3,
            "Ctrl 按住：16 ms × 10 = 160 ms → 10 tick 被钳到 3（原版 CGRatObj 单次上限）"
        );
        assert!(
            fast.scene.as_ref().unwrap().tick > slow.scene.as_ref().unwrap().tick,
            "Ctrl 必须比不按明显更快"
        );

        // 退场（同一条 ×10）：t=11 → 不按到 12；按 Ctrl 到 14。
        let mut slow_exit = menu_for_ctrl_test(MenuPhase::Exiting, 11);
        slow_exit.tick(0.016, false);
        assert_eq!(slow_exit.scene.as_ref().unwrap().tick, 12);
        let mut fast_exit = menu_for_ctrl_test(MenuPhase::Exiting, 11);
        fast_exit.tick(0.016, true);
        assert_eq!(fast_exit.scene.as_ref().unwrap().tick, 14, "Ctrl 退场同样 ×10");

        // 退场在 Ctrl 下更快到达 t=23 并自动关闭。
        let mut done = menu_for_ctrl_test(MenuPhase::Exiting, 21);
        done.tick(0.016, true);
        assert!(!done.is_open(), "Ctrl 下退场到 tick=23 必须关闭菜单");
        let mut not_done = menu_for_ctrl_test(MenuPhase::Exiting, 21);
        not_done.tick(0.016, false);
        assert!(not_done.is_open(), "不按 Ctrl 同一帧还在退场中（t=22 < 23）");
    }

    // ------------------------------------------------------------------
    // 第 1 层 B：`%sf` 高亮 + 系统音效
    // ------------------------------------------------------------------

    /// 挂一个「没有容器」的 `SysSfx`（不会真的起播放线程，但计数照累加）。
    fn silent_sfx() -> SysSfx {
        SysSfx::open_with(Err("测试用：没有容器".to_owned()))
    }

    /// 真实 `pqscr00.rat` 的定格场景 + 静音音效。资源不在时 `None`（静默跳过）。
    fn real_menu_at_rest() -> Option<Menu> {
        let assets = real_assets()?;
        let scene = scene_without_gpu(&assets, 10);
        let mut menu = Menu {
            open: true,
            pending_open: false,
            retired: Vec::new(),
            scene: Some(scene),
            buttons: MENU_BUTTON_FORWARD.to_vec(),
            selected: 0,
            pending_action: None,
            parent_selected: None,
            pending_selected: None,
            sfx: Some(silent_sfx()),
        };
        menu.set_sfx(Some(silent_sfx()));
        Some(menu)
    }

    /// 某按钮矩形中心的屏幕坐标（用**当前这一帧**的 `dest`，与命中测试同源）。
    fn button_center(menu: &Menu, button_id: i32) -> Option<(f32, f32)> {
        let scene = menu.scene.as_ref()?;
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
        let quad = plan
            .visible_quads()
            .find(|q| scene.rat.objects()[q.source_object].button_id == button_id)?;
        Some((
            quad.dest.x as f32 + quad.dest.w as f32 / 2.0,
            quad.dest.y as f32 + quad.dest.h as f32 / 2.0,
        ))
    }

    /// 容器里 `pqbtn00f.t32`..`pqbtn04f.t32` 全都在（`%sf` 是实测存在的那一套）。
    ///
    /// 这条是「悬停切 `%sf`」这条能力能成立的**数据前提**：
    /// 若容器里没有 `%sf`，`available_visuals.focus` 会是 `false`，
    /// `visual_for` 永远回退 `Normal` —— 那时「没高亮」是数据而不是 bug。
    #[test]
    fn all_five_buttons_have_an_f_variant_in_the_container() {
        let Some(assets) = real_assets() else {
            return;
        };
        let raw = assets
            .read_path("pqscr00.rat")
            .expect("pqscr00.rat 必须在容器里");
        let rat = fmt_rat::Rat::parse(&raw).expect(".rat 必须能解析");
        let mut found = 0;
        for index in 0..rat.num_objects() {
            if action_for_button(rat.objects()[index].button_id).is_none() {
                continue;
            }
            let base = &rat.objects()[rt_rat_scene::pixel_source(&rat, index)].name;
            let variant = rt_rat_scene::variant_name(base, 'f').expect("有扩展名");
            let bytes = assets
                .read_path(&variant)
                .unwrap_or_else(|e| panic!("{variant} 应在容器里：{e}"));
            let header = fmt_image::Header::parse(&bytes).expect("应是合法 T32");
            assert!(header.width > 0 && header.height > 0);
            found += 1;
        }
        assert_eq!(found, 5, "pqscr00.rat 应有 5 个带 %sf 变体的按钮");

        // 反向：`%sl` 在容器里**没有**、`%sb` **有**（实测 `pqbtn00b.t32` 存在）。
        //
        // 这两条一起说明「`VisualAvailability` 不能按后缀名写死，
        // 必须交给容器说话」—— 写死 `lock: false, block: true` 也会碰巧对，
        // 但下一个界面（`poscr01.rat` 有 `%sl` 没 `%sb`，见 `title/state.rs`
        // 的注释）就错了。
        let base = rat.objects()[rt_rat_scene::pixel_source(&rat, 2)]
            .name
            .clone();
        let lock = rt_rat_scene::variant_name(&base, 'l').expect("有扩展名");
        assert!(
            assets.read_path(&lock).is_err(),
            "{lock} 不该存在（pqscr00 没有 %sl）"
        );
        // `%sb` 是**逐按钮**的：91..93 有、94/95 没有（见
        // `available_visuals_reflect_the_container_per_button` 的实测表）。
        let block = rt_rat_scene::variant_name(&base, 'b').expect("有扩展名");
        assert!(
            assets.read_path(&block).is_ok(),
            "{block} 应当存在（pqscr00 的前三个按钮带 %sb，docs/97 §1.1 的 bit3）"
        );
    }

    /// 悬停切 `%sf`：`visual_for` 变 Focus，且这一帧提交的是**变体贴图句柄**。
    ///
    /// `scene_without_gpu` 把变体句柄按「读到的顺序」编号 ≥1000，
    /// 常态句柄全是 `None`，所以「提交了哪张贴图」可以被精确断言。
    #[test]
    fn hovering_a_button_switches_it_to_the_f_variant() {
        let Some(mut menu) = real_menu_at_rest() else {
            return;
        };
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.visual_for(91),
            rt_rat_scene::ButtonVisual::Normal,
            "初态没有焦点"
        );

        let (x, y) = button_center(&menu, 91).expect("91 必须可见");
        menu.handle(InputEvent::PointerMove { x, y });

        let scene = menu.scene.as_ref().unwrap();
        assert_eq!(
            scene.button_mgr.visual_for(91),
            rt_rat_scene::ButtonVisual::Focus,
            "悬停必须切 %sf（docs/97 §1.3(1) SetFocus 置 bit1 并切 0x10）"
        );
        // 高亮只影响悬停的那个按钮
        for other in [92, 93, 94, 95] {
            assert_eq!(
                scene.button_mgr.visual_for(other),
                rt_rat_scene::ButtonVisual::Normal,
                "buttonID {other} 不该被高亮"
            );
        }

        // 提交的是变体句柄，尺寸按变体自己的 T32 头 × 同一 stretch%
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
        let quad = plan
            .visible_quads()
            .find(|q| scene.rat.objects()[q.source_object].button_id == 91)
            .expect("91 可见");
        let (handle, w, h, _) = scene.button_draw(quad).expect("悬停态应给出变体贴图");
        assert!(handle.0 >= 1000, "应是变体句柄，实际 {}", handle.0);
        assert!(w > 0 && h > 0);
        // 常态时没有变体可用 → `button_draw` 返回 None（回退基地贴图）
        menu.handle(InputEvent::PointerMove { x: 0.0, y: 0.0 });
        let scene = menu.scene.as_ref().unwrap();
        assert_eq!(
            scene.button_mgr.visual_for(91),
            rt_rat_scene::ButtonVisual::Normal
        );
        assert!(scene.button_draw(quad).is_none(), "常态不该换图");
    }

    /// 悬停音效：**焦点新落到按钮上**才播一次，同一按钮上继续移动不再播。
    ///
    /// 依据 `docs/97` §1.3(1)：`SetFocus` 在 `flags & 0x1000` 时发
    /// `0x484A(0, 0)` → `PlaySysSE(0)`；而 `OnMouseMove` 在「命中已是焦点」时
    /// 直接返回、不再调 `SetFocus`（否则悬停音会变成持续的）。
    #[test]
    fn hover_sound_plays_once_per_focus_entry() {
        let Some(mut menu) = real_menu_at_rest() else {
            return;
        };
        assert_eq!(menu.sfx_play_counts_for_test(), (0, 0, 0));

        let (x, y) = button_center(&menu, 91).expect("91 可见");
        menu.handle(InputEvent::PointerMove { x, y });
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (1, 0, 0),
            "第一次悬停到按钮上应播一次悬停音（se_id=0 → ses_0001.wav）"
        );

        // 在同一个按钮内继续移动：不该再播（`cur == new` 分支）
        menu.handle(InputEvent::PointerMove {
            x: x + 1.0,
            y: y + 1.0,
        });
        assert_eq!(menu.sfx_play_counts_for_test(), (1, 0, 0));

        // 移到另一个按钮：又播一次
        let (x2, y2) = button_center(&menu, 92).expect("92 可见");
        menu.handle(InputEvent::PointerMove { x: x2, y: y2 });
        assert_eq!(menu.sfx_play_counts_for_test(), (2, 0, 0));

        // 移到空白处：KillFocus **不发** `0x484A`，所以计数不变
        menu.handle(InputEvent::PointerMove { x: 0.0, y: 0.0 });
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (2, 0, 0),
            "移出按钮（KillFocus）不发音效"
        );
    }

    /// 确认音效：点击命中按钮 → 按该按钮的 `notify_flags` 播 `se_id = 1`。
    ///
    /// `pqscr00.rat` 的按钮 `state = 0x3003`（`0x1000 | 0x2000`），
    /// 所以走 `0x484A(1, 1)` → `PlaySysSE(1)` → `ses_0003.wav`（`docs/97` §2.2）。
    #[test]
    fn clicking_a_button_plays_the_confirm_sound() {
        let Some(mut menu) = real_menu_at_rest() else {
            return;
        };
        let (x, y) = button_center(&menu, 95).expect("95 可见");
        // 先悬停（会播一次悬停音），再点击
        menu.handle(InputEvent::PointerMove { x, y });
        assert_eq!(menu.sfx_play_counts_for_test(), (1, 0, 0));

        let outcome = menu.handle(InputEvent::Click { x, y });
        assert_eq!(outcome, MenuEvent::Close, "95 是「关闭」");
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (1, 1, 0),
            "点击命中按钮应播确认音（se_id=1 → ses_0003.wav），且只有一声"
        );

        // 点空白处：不播任何音效（命中测试失败 ⇒ 没有 commit）
        let mut menu = real_menu_at_rest().expect("场景");
        let before = menu.sfx_play_counts_for_test();
        assert_eq!(
            menu.handle(InputEvent::Click { x: 0.0, y: 0.0 }),
            MenuEvent::Ignored
        );
        assert_eq!(menu.sfx_play_counts_for_test(), before);
    }

    /// **Esc 淡出不播取消音**（`docs/97` §2.3 的 `MENU` 行）。
    ///
    /// 这一条与 `TITLE` / `SAVELOAD` 不同：那两处的虚表 `[13]` 里**直呼**
    /// `PlaySysSE(2)`，而 `MENU` 的 `0x00412D20..0x00412D50` 只有淡出。
    /// 照抄 `title::state::request_cancel` 会让菜单按键多出一声原版没有的音。
    #[test]
    fn escape_fades_out_without_playing_the_cancel_sound() {
        let Some(mut menu) = real_menu_at_rest() else {
            return;
        };
        assert_eq!(menu.sfx_play_counts_for_test(), (0, 0, 0));
        assert_eq!(menu.handle(InputEvent::Cancel), MenuEvent::Close);
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (0, 0, 0),
            "MENU 的 Esc 只淡出，不直呼 PlaySysSE(2)（docs/97 §2.3）"
        );
        // 菜单仍在（等退场动画播完），且处于 Exiting
        assert!(menu.is_open());
        assert_eq!(
            menu.scene.as_ref().unwrap().phase,
            MenuPhase::Exiting,
            "Esc 应先播退场动画"
        );
    }

    /// 键盘导航与鼠标悬停**走同一条焦点路径**：方向键换选中 → 焦点切 `%sf`
    /// + 播悬停音（`0x620934C0` → `SetFocus` → `0x62093A70`）。
    #[test]
    fn keyboard_navigation_moves_focus_and_plays_the_hover_sound() {
        let Some(mut menu) = real_menu_at_rest() else {
            return;
        };
        // 初态：选中第 0 项（91），但没有焦点（鼠标还没动过）
        assert_eq!(menu.selected_action(), Some(MenuAction::Load));
        assert_eq!(menu.scene.as_ref().unwrap().button_mgr.focused_id(), None);

        menu.handle(InputEvent::Down);
        assert_eq!(menu.selected_action(), Some(MenuAction::Save));
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.focused_id(),
            Some(92),
            "方向键换选中时焦点要跟着走（否则高亮还停在旧按钮上）"
        );
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.visual_for(92),
            rt_rat_scene::ButtonVisual::Focus
        );
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (1, 0, 0),
            "键盘切到按钮上也要播悬停音（与鼠标同一条判据）"
        );

        // 连按 Down 绕回第 0 项：每一格都播一次
        for _ in 0..4 {
            menu.handle(InputEvent::Down);
        }
        assert_eq!(menu.selected_action(), Some(MenuAction::Load));
        assert_eq!(menu.sfx_play_counts_for_test(), (5, 0, 0));
    }

    /// 没有挂音效（`sfx = None`）时一切照旧，不 panic。
    ///
    /// 这条守的是「无声卡 / 无容器也要能按按钮」这条铁律：
    /// 播放路径不能因为 `sfx` 是 `None` 就短路掉菜单逻辑本身。
    #[test]
    fn menu_works_without_any_audio_player() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut menu = Menu {
            open: true,
            pending_open: false,
            retired: Vec::new(),
            scene: Some(scene_without_gpu(&assets, 10)),
            buttons: MENU_BUTTON_FORWARD.to_vec(),
            selected: 0,
            pending_action: None,
            parent_selected: None,
            pending_selected: None,
            sfx: None,
        };
        let (x, y) = button_center(&menu, 91).expect("91 可见");
        assert_eq!(
            menu.handle(InputEvent::PointerMove { x, y }),
            MenuEvent::Ignored
        );
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.visual_for(91),
            rt_rat_scene::ButtonVisual::Focus
        );
        assert_eq!(
            menu.handle(InputEvent::Click { x, y }),
            MenuEvent::Chosen(MenuAction::Load)
        );
        assert_eq!(menu.sfx_play_counts_for_test(), (0, 0, 0));
    }

    /// `set_sfx` 是「取走再交回」：交出去要拿得回来，否则关掉菜单后
    /// ADV 这边再也出不了声（一类极难查的 bug）。
    #[test]
    fn set_sfx_hands_the_player_over_and_back() {
        let mut menu = Menu::new();
        assert!(menu.sfx.is_none());
        assert!(
            menu.set_sfx(Some(silent_sfx())).is_none(),
            "交出去时手上没有旧的"
        );
        assert!(menu.sfx.is_some());
        let back = menu.set_sfx(None).expect("必须能拿回来");
        assert!(menu.sfx.is_none());
        assert_eq!(back.play_counts(), (0, 0, 0));
    }

    /// 变体尺寸按**同一关键帧的 stretch%** 算，不套用常态 dest。
    ///
    /// 这条单独钉住是因为「高亮图被压扁」在画面上看起来像「图没对齐」，
    /// 极难从截图反推到尺寸公式。
    #[test]
    fn variant_size_follows_the_keyframe_stretch_not_the_base_dest() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = scene_without_gpu(&assets, 10);
        // 悬停 91，让它切到变体
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
        let quad = plan
            .visible_quads()
            .find(|q| scene.rat.objects()[q.source_object].button_id == 91)
            .expect("91 可见");
        scene.button_mgr.focus_button(91);
        let (_, vw, vh, _) = scene
            .variant_ids
            .get(&("pqbtn00.t32".to_owned(), 'f'))
            .copied()
            .expect("pqbtn00f.t32 应在容器里");
        let key = scene
            .rat
            .sample(quad.source_object, scene.tick)
            .expect("有关键帧");
        let (w, h) = scene
            .button_draw(quad)
            .map(|(_, w, h, _)| (w, h))
            .expect("应换图");
        assert_eq!(
            (w, h),
            (
                rt_rat_scene::scaled_side(vw, key.stretch_x),
                rt_rat_scene::scaled_side(vh, key.stretch_y)
            ),
            "变体尺寸 = 变体自身宽高 × 同一 stretch%（stretch={},{})",
            key.stretch_x,
            key.stretch_y
        );
    }

    /// `VisualAvailability` 必须**逐按钮**按容器实况填，不能按后缀名写死。
    ///
    /// `pqscr00.rat` 的实测分布（`gadat032.pak`）：
    ///
    /// | 按钮 | `%sf` | `%sl` | `%sb` |
    /// |---|---|---|---|
    /// | 91 `pqbtn00` | 有 | 无 | 有 |
    /// | 92 `pqbtn01` | 有 | 无 | 有 |
    /// | 93 `pqbtn02` | 有 | 无 | 有 |
    /// | 94 `pqbtn03` | 有 | 无 | **无** |
    /// | 95 `pqbtn04` | 有 | 无 | **无** |
    ///
    /// 后两个没有 `%sb` 正是这条测试的意义：同一次加载里三个布尔**不是常数**。
    /// 全填 `true` 会让「容器里没有 `%sb`」退化成「画一张不存在的图」
    /// （`docs/97` §1.3(3) 的回退链就是靠这三个布尔）。
    #[test]
    fn available_visuals_reflect_the_container_per_button() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = scene_without_gpu(&assets, 10);
        let mut saw_block = false;
        let mut saw_no_block = false;
        for index in 0..scene.rat.num_objects() {
            let id = scene.rat.objects()[index].button_id;
            if action_for_button(id).is_none() {
                continue;
            }
            let base = &scene.rat.objects()[rt_rat_scene::pixel_source(&scene.rat, index)].name;
            // 期望值**直接问容器**，不从别处抄 —— 这样「加载器读到的」
            // 与「容器里真有的」必须一致，任一边错都会红。
            let exists = |suffix: char| {
                rt_rat_scene::variant_name(base, suffix)
                    .is_some_and(|n| assets.read_path(&n).is_ok())
            };
            let avail = scene
                .button_mgr
                .button(id)
                .map(|e| e.available_visuals)
                .expect("按钮必须注册");
            assert_eq!(avail.focus, exists('f'), "buttonID {id} 的 %sf");
            assert_eq!(avail.lock, exists('l'), "buttonID {id} 的 %sl");
            assert_eq!(avail.block, exists('b'), "buttonID {id} 的 %sb");
            if avail.block {
                saw_block = true;
            } else {
                saw_no_block = true;
            }
        }
        assert!(
            saw_block && saw_no_block,
            "实测应有「有 %sb」也有「没有 %sb」的按钮 —— 否则这条测试退化成常数断言"
        );

        // 「有 %sb」不等于「现在是 Blocked」：`pqscr00.rat` 的按钮
        // `state = 0x3003` 里没有 bit3（`0x08`），所以它们都是启用态。
        for id in [91, 92, 93, 94, 95] {
            assert!(
                scene.button_mgr.button(id).expect("注册过").enabled,
                "buttonID {id} 应是启用态（state=0x3003 不含 0x08）"
            );
            assert_eq!(
                scene.button_mgr.visual_for(id),
                rt_rat_scene::ButtonVisual::Normal,
                "没有焦点时不该显示 %sb（禁用位没置）"
            );
        }
    }

    /// ★ docs/167：ADV 暂停菜单 `pqscr00.rat`（`fade_in=11` / `fade_out=23`）的按钮焦点
    /// 必须绑定动画：入场 0..10 与退场 11..22 期间 `%sf` 不出现、悬停不切焦点/不响音、
    /// 方向键/回车/Esc 不生效；只有稳态（Ready，tick>=11）才响应。
    ///
    /// 原版：`SetEffect(1)` `0x62094847..0x62094848`、`SetEffect(2)` `0x620947DD..0x620947F4`
    /// 都 `call 0x62092F60(btnmgr, 0)`（KillFocus + 摘链）并置 `g_mouse_flags |= 8`；
    /// 仅在 `CGRatObj::Update` `0x62094D16 call 0x62092F60(btnmgr,1)` 之后才解禁。
    #[test]
    fn menu_button_focus_is_bound_to_the_enter_exit_animation() {
        let Some(_assets) = real_assets() else {
            return;
        };
        let Some(mut menu) = real_menu_at_rest() else {
            return;
        };
        let (x91, y91) = button_center(&menu, 91).expect("91 号按钮在当前帧可见");
        let (x92, y92) = button_center(&menu, 92).expect("92 号按钮在当前帧可见");

        // `scene_without_gpu` 的 `ids` 全是 `None`（没有 GPU 常态句柄），所以
        // `sprites()` 会跳过所有贴图四边形；这里直接问与 `sprites()` **同一个**
        // `button_draw(quad)`：非 Normal 且有变体时返回 `Some(%sf 句柄)`，就是画面会提交 %sf。
        let focus_drawn = |scene: &MenuScene| -> bool {
            let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
            let drawn = plan.visible_quads().any(|q| {
                scene.rat.objects()[q.source_object].button_id >= 0
                    && scene.button_draw(q).is_some()
            });
            drawn
        };
        let any_focus_handle = |menu: &Menu| -> bool {
            menu.scene.as_ref().is_some_and(|s| focus_drawn(s))
        };
        // 前置条件：稳态悬停时 `button_draw` 真的能给出 `%sf`，否则下面的「不得画」是空断言。
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.visual_for(91),
            rt_rat_scene::ButtonVisual::Normal
        );

        // ---- ① 入场（tick 0..10，phase Entering）：不能选中、不能悬停、不能确认/取消 ----
        {
            let scene = menu.scene.as_mut().unwrap();
            scene.phase = MenuPhase::Entering;
            scene.tick = 0;
            scene.remainder_ms = 0;
            scene.enter_end = u32::from(scene.rat.fade_in);
            assert_eq!(scene.enter_end, 11, "真实 pqscr00.rat 的 fade_in = 11");
        }
        assert_eq!(menu.sfx_play_counts_for_test(), (0, 0, 0));
        assert_eq!(
            menu.handle(InputEvent::PointerMove { x: x91, y: y91 }),
            MenuEvent::Ignored
        );
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.focused_id(),
            None,
            "入场期悬停不得切焦点"
        );
        assert!(!any_focus_handle(&menu), "入场第一帧不得画任何 %sf");
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (0, 0, 0),
            "入场期悬停不得响悬停音"
        );
        // 方向键 / 滚轮 / Confirm / Cancel 全部被挡（原版 OnKeyDown 在 g_mouse_flags bit3 早退）
        assert_eq!(menu.handle(InputEvent::Down), MenuEvent::Ignored);
        assert_eq!(menu.handle(InputEvent::Wheel { delta: 1 }), MenuEvent::Ignored);
        assert_eq!(menu.handle(InputEvent::Confirm), MenuEvent::Ignored);
        assert_eq!(menu.handle(InputEvent::Cancel), MenuEvent::Ignored);
        assert_eq!(
            menu.scene.as_ref().unwrap().phase,
            MenuPhase::Entering,
            "入场期不能触发退场"
        );
        assert_eq!(menu.scene.as_ref().unwrap().button_mgr.focused_id(), None);
        assert_eq!(menu.selected, 0, "入场期方向键不得移动键盘游标");
        assert_eq!(menu.sfx_play_counts_for_test(), (0, 0, 0));

        // 逐帧推进入场 0→11：每一帧都不允许有 %sf，悬停/方向键仍无效。
        let mut guard = 0;
        while menu.scene.as_ref().unwrap().phase == MenuPhase::Entering {
            let t = menu.scene.as_ref().unwrap().tick;
            menu.handle(InputEvent::PointerMove { x: x91, y: y91 });
            menu.handle(InputEvent::Down);
            assert_eq!(
                menu.scene.as_ref().unwrap().button_mgr.focused_id(),
                None,
                "入场 t={t}: 焦点恒空"
            );
            assert!(!any_focus_handle(&menu), "入场 t={t}: 不得画 %sf");
            menu.tick(0.02, false);
            guard += 1;
            assert!(guard < 60, "入场没有推进到 Ready");
        }
        let scene = menu.scene.as_ref().unwrap();
        assert_eq!(scene.phase, MenuPhase::Ready);
        assert_eq!(scene.tick, 11, "停在 fade_in=11");
        assert_eq!(menu.sfx_play_counts_for_test(), (0, 0, 0), "整个入场期没有音效");

        // ---- ② 稳态（Ready）：悬停才切焦点 + %sf + 悬停音 ----
        assert_eq!(
            menu.handle(InputEvent::PointerMove { x: x91, y: y91 }),
            MenuEvent::Ignored
        );
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.focused_id(),
            Some(91),
            "稳态悬停必须切焦点"
        );
        assert!(any_focus_handle(&menu), "稳态悬停必须提交 %sf 变体句柄");
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (1, 0, 0),
            "稳态悬停播一次悬停音"
        );

        // ---- ③ 退场（start_exit → tick 11..23）：焦点立即清空、全程不再画 %sf ----
        menu.scene.as_mut().unwrap().start_exit();
        let scene = menu.scene.as_ref().unwrap();
        assert_eq!(scene.phase, MenuPhase::Exiting);
        assert_eq!(scene.tick, 11, "SetEffect(2) 从 fade_in=11 起播");
        assert_eq!(
            scene.button_mgr.focused_id(),
            None,
            "start_exit 必须 KillFocus（SetEffect(2) → sub_62092F60(0)）"
        );
        assert!(!any_focus_handle(&menu), "退场第一帧起不得再画 %sf");
        menu.handle(InputEvent::PointerMove { x: x91, y: y91 });
        menu.handle(InputEvent::PointerMove { x: x92, y: y92 });
        assert_eq!(
            menu.scene.as_ref().unwrap().button_mgr.focused_id(),
            None,
            "退场期悬停不得重新设焦点"
        );
        assert!(!any_focus_handle(&menu), "退场期悬停不得重新画 %sf");
        assert_eq!(
            menu.sfx_play_counts_for_test(),
            (1, 0, 0),
            "退场期悬停不得再响悬停音"
        );
        let mut guard = 0;
        while menu.is_open()
            && menu
                .scene
                .as_ref()
                .is_some_and(|s| s.phase == MenuPhase::Exiting)
        {
            let t = menu.scene.as_ref().unwrap().tick;
            menu.tick(0.02, false);
            if let Some(scene) = menu.scene.as_ref() {
                assert_eq!(scene.button_mgr.focused_id(), None, "退场 t={t}: 焦点恒空");
                assert!(!any_focus_handle(&menu), "退场 t={t}: 不得画 %sf");
            }
            guard += 1;
            assert!(guard < 60, "退场没有推进到 23");
        }
        assert!(!menu.is_open(), "退场到 fade_out=23 后菜单关闭");
    }
}
