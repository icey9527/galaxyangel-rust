//! `--interactive`：开窗画 10 个 UI 窗口，并让**键鼠真的能改变画面**。
//!
//! ```text
//! cargo run --offline -p desktop -- --interactive
//! ```
//!
//! 这是输入系统（`rt-gfx::input`）的肉眼验收：`rt-gfx` 之前的事件处理是封闭的
//! （只有关窗/Esc/改尺寸/重绘），画面算一次就不再变。本模式用
//! [`rt_gfx::App::on_input`] 接住语义事件、改状态、返回新的绘制列表，
//! 证明「输入 → 状态 → 画面」这条链通了。
//!
//! # 按键
//!
//! | 输入 | 动作 |
//! |---|---|
//! | ↑ / ← | 选中上一个窗口 |
//! | ↓ / → | 选中下一个窗口 |
//! | 空格 / 回车 | 切换**选中**窗口的显示/隐藏 |
//! | 鼠标左键 | 点中哪个窗口就选中哪个（命中测试用游戏坐标） |
//! | 滚轮 | 同 ↑ / ↓ |
//! | 右键 / Esc | 恢复全部可见（**不退出**） |
//! | 关窗按钮 | 退出 |
//!
//! # 为什么只有方向键选题、没有数字键
//!
//! `rt_gfx::InputEvent` 是**游戏语义**层，不是「键盘有什么键」的镜像。
//! 原作 ADV 的选择框就是「方向移动 + 确认」（`docs/10` §5.2/§6：命中按下标顺序），
//! 不需要数字键。真要做数字快选时应当先给 [`InputEvent`] 加一个有语义的变体
//! （例如 `SelectSlot(u8)`），而不是把 `Key1..Key0` 原样漏到上层。
//!
//! # 为什么 Esc 在这个模式里不退出
//!
//! 其它模式（`--ui` / `--adv` / 默认）沿用「Esc 退出」，那是既有行为与帮助文本
//! 都写着的事实，不能动。但输入系统一旦上线，Esc 的**游戏语义**就是「取消/返回」；
//! 一个正在做菜单的引擎里，Esc 退出会把用户按回桌面。
//! 所以这里显式 [`rt_gfx::App::exit_on_escape(false)`]：Esc 发
//! [`InputEvent::Cancel`]，退出走关窗按钮。默认值仍是「Esc 退出」，
//! 老模式零变化（理由见 `App::exit_on_escape` 的文档）。
//!
//! # 本模块负责
//!
//! * 交互演示的状态（可见性、选中项、光标去重）与按键映射
//! * 把终端当调试面板：打印游戏坐标、选中项、可见数
//!
//! # 本模块不负责
//!
//! * 坐标换算本身（[`rt_gfx::Viewport`]，`rt-gfx` 里已有单测）
//! * 10 个窗口的键/矩形/层次表（[`crate::ui_layout`]）
//! * 布局的静态展示（[`crate::modes::ui`]）

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use rt_gfx::{App, InputEvent, Renderer, SpriteDraw, SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::modes::load_windows;
use crate::ui_layout::{DrawOrder, UiLayout};

// ---------------------------------------------------------------------------
// 模式：交互演示（输入系统验收）
// ---------------------------------------------------------------------------

/// 光标去重的格子尺寸（游戏坐标）。
///
/// 鼠标每移动一个像素就打印一行会把终端刷爆。按 8 游戏像素一格取整后
/// **只在跨格时打印**：既看得见精度（换格就是换坐标），又不至于看不过来。
const POINTER_CELL: f32 = 8.0;

/// 交互演示的全部可变状态。
struct DemoState {
    /// 已上传贴图的布局（可见性就存在里面）
    layout: UiLayout,
    /// 当前选中的窗口下标（`layout.windows` 的下标）
    selected: usize,
    /// 上次打印过的光标格子，用来给 `PointerMove` 去重
    last_cell: Option<(i32, i32)>,
    /// 上次光标悬停的窗口键，用来在「换窗口」时补一行提示
    last_hover: Option<String>,
    /// 自动模式开关（原版 `A` 键）。演示里只记录状态并打印。
    auto_mode: bool,
    /// Ctrl 是否需要快进（原版是持续态）。演示里只记录并打印。
    skipping: bool,
}

impl DemoState {
    /// 用刚上传好的布局起一个状态：默认选中第一个窗口。
    fn new(layout: UiLayout) -> Self {
        Self {
            layout,
            selected: 0,
            last_cell: None,
            last_hover: None,
            auto_mode: false,
            skipping: false,
        }
    }

    /// 当前选中窗口的键（没有窗口时给一个占位）。
    fn selected_key(&self) -> &str {
        self.layout
            .windows
            .get(self.selected)
            .map(|w| w.key.as_str())
            .unwrap_or("(无)")
    }

    /// 选中项移动 `delta` 格，绕回两端（空布局时保持 0，不 panic）。
    fn move_selection(&mut self, delta: isize) {
        let n = self.layout.windows.len();
        if n == 0 {
            self.selected = 0;
            return;
        }
        // 先取模再转 usize：(selected + delta) 可能是负数
        let cur = self.selected as isize;
        self.selected = (((cur + delta) % n as isize + n as isize) % n as isize) as usize;
        println!("选中 → {}", self.selected_key());
    }

    /// 切换下标 `idx` 的窗口可见性；越界时只报一行，不 panic。
    fn toggle_index(&mut self, idx: usize) {
        let Some(key) = self.layout.windows.get(idx).map(|w| w.key.clone()) else {
            eprintln!(
                "  没有第 {} 个窗口（只有 {} 个）",
                idx + 1,
                self.layout.windows.len()
            );
            return;
        };
        let now = !self.layout.get(&key).map(|w| w.visible).unwrap_or(false);
        self.layout.set_visible(&key, now);
        println!(
            "切换 {key} → {}（可见 {} / {}）",
            if now { "显示" } else { "隐藏" },
            self.layout.visible_count(),
            self.layout.windows.len()
        );
    }

    /// 命中测试：游戏坐标 `(x, y)` 落在哪个可见窗口上（**最前面的优先**）。
    ///
    /// 绘制顺序是「后 → 前」，所以从后往前遍历，第一个命中的就是视觉上最上面那个。
    /// 这与原作的命中规则一致（`docs/10` §6：按下标从小到大、先命中者胜），
    /// 只是这里的方向取决于本模式的绘制列表。
    fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        self.layout
            .windows
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, w)| w.visible)
            .find(|(_, w)| {
                let (x0, y0, x1, y1) = w.bounds();
                x >= x0 as f32 && x < x1 as f32 && y >= y0 as f32 && y < y1 as f32
            })
            .map(|(i, _)| i)
    }

    /// 处理一个语义事件，返回新的绘制列表。
    fn handle(&mut self, event: InputEvent) -> Vec<SpriteDraw> {
        match event {
            // ---- 直接数字键：1..9 → 0..8，0 → 9 ----
            InputEvent::Confirm => {
                // 回车 = 切换选中项
                let idx = self.selected;
                self.toggle_index(idx);
            }
            // 空格在原版是「切换 UI 显隐」（docs/31 §3.1）。
            // 这个演示里把它映射成「全部隐藏 / 恢复」，正好对应原版语义。
            InputEvent::ToggleUi => {
                if self.layout.visible_count() == 0 {
                    for w in &mut self.layout.windows {
                        w.visible = true;
                    }
                    println!("UI 显示（{} 个）", self.layout.visible_count());
                } else {
                    for w in &mut self.layout.windows {
                        w.visible = false;
                    }
                    println!("UI 隐藏");
                }
            }
            // 原版的 A = 切换自动模式。演示里没有自动播放，先如实打印。
            InputEvent::ToggleAuto => {
                self.auto_mode = !self.auto_mode;
                println!("自动模式 → {}", if self.auto_mode { "开" } else { "关" });
            }
            // backlog 翻页：演示里没有 backlog，先打印以便确认按键通了。
            InputEvent::BacklogPrev => {
                self.move_selection(-1);
                println!("backlog 上翻（演示无 backlog，改为移动选择）");
            }
            InputEvent::BacklogNext => {
                self.move_selection(1);
                println!("backlog 下翻（演示无 backlog，改为移动选择）");
            }
            // Ctrl 快进：持续态，演示里只打印，不改变行为。
            InputEvent::SkipHeld(held) => {
                self.skipping = held;
                println!("快进 {}", if held { "按住" } else { "松开" });
            }
            // 右键 / Esc：全部恢复可见，**不退出**。
            //
            // 右键在 ADV 里是 `sub_423E30` 的按状态分派（退 Backlog / 关自动 / 切 UI），
            // 本演示没有那套状态机，沿用「恢复全部可见」这个最接近的可见行为。
            // 事件本身必须与 Esc 的 `Cancel` 分开，理由见 `rt_gfx::InputEvent::PointerCancel`。
            InputEvent::Cancel | InputEvent::PointerCancel => {
                for w in &mut self.layout.windows {
                    w.visible = true;
                }
                println!("恢复全部可见（{} 个）", self.layout.visible_count());
            }
            InputEvent::Up | InputEvent::Left => self.move_selection(-1),
            InputEvent::Down | InputEvent::Right => self.move_selection(1),
            InputEvent::Wheel { delta } => {
                // 滚轮一格 = 一次选择移动；符号与方向键一致（正值向下）
                if delta > 0 {
                    self.move_selection(-1);
                } else {
                    self.move_selection(1);
                }
            }
            InputEvent::PointerMove { x, y } => {
                // 按格子去重，避免每像素刷一行
                let cell = (
                    (x / POINTER_CELL).floor() as i32,
                    (y / POINTER_CELL).floor() as i32,
                );
                if self.last_cell == Some(cell) {
                    return self.layout.sprites();
                }
                self.last_cell = Some(cell);

                // 悬停的窗口只在换窗口时补一行，其余每次换格都打印坐标
                let hover = self
                    .hit_test(x, y)
                    .map(|i| self.layout.windows[i].key.clone());
                match (&hover, &self.last_hover) {
                    (Some(k), Some(prev)) if k == prev => {
                        println!("光标 ({x:>6.1}, {y:>6.1})  [{k}]");
                    }
                    (Some(k), _) => {
                        println!("光标 ({x:>6.1}, {y:>6.1})  进入 {k}");
                    }
                    (None, _) => {
                        println!("光标 ({x:>6.1}, {y:>6.1})  (空白)");
                    }
                }
                self.last_hover = hover;
            }
            InputEvent::PointerLeave => {
                self.last_cell = None;
                self.last_hover = None;
            }
            InputEvent::Click { x, y } => match self.hit_test(x, y) {
                Some(idx) => {
                    let key = self.layout.windows[idx].key.clone();
                    self.selected = idx;
                    println!("点击 ({x:>6.1}, {y:>6.1}) → 选中 {key}");
                }
                None => println!("点击 ({x:>6.1}, {y:>6.1}) → 空白处，无变化"),
            },
            InputEvent::Quit => {
                // 真正退出由 window.rs 处理（它拿到 Quit 后会 exit），这里只记一笔
                println!("收到 Quit。");
            }
            // docs/147：Tab/BackTab 只给舰内游走 map 用；交互演示没有 Tab 语义 → 忽略。
            InputEvent::Tab | InputEvent::BackTab => {}
            // docs/164：PointerDown/PointerUp 只给舰内游走 map 的按住/松开状态机；交互演示无此语义 → 忽略
            // （它仍消费松开时合成的 `Click`）。
            InputEvent::PointerDown { .. } | InputEvent::PointerUp { .. } => {}
            // SLG 战斗原始键（docs/189）：UI 演示模式不消费，忽略。
            InputEvent::SlgKey(_) => {}
        }
        self.layout.sprites()
    }
}

/// 交互演示：开 640×480 的窗，10 个窗口可按键显示/隐藏，鼠标位置打到终端。
///
/// `hide` / `order` 与 [`crate::modes::ui`] 语义相同（`--hide` / `--by-priority`）。
pub(crate) fn windowed_interactive(hide: &[String], order: DrawOrder) -> ExitCode {
    println!("=== GA 桌面壳 · 交互演示（输入系统）===");
    println!("资源目录: {}", fmt_hub::data_dir().display());

    // 与 --ui 一样先在 CPU 侧解码：资源问题要赶在开窗之前报出来
    let report = match load_windows(order) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("加载 UI 窗口失败：{e}");
            eprintln!("  可以先用 `--headless --ui` 看链路在哪一层断：");
            eprintln!("  cargo run --offline -p desktop -- --headless --ui");
            return ExitCode::FAILURE;
        }
    };
    let loaded = report.windows.len();
    if loaded == 0 {
        eprintln!("没有任何窗口加载成功，不开窗。");
        return ExitCode::FAILURE;
    }

    println!("已解码 {loaded} 个窗口。开窗 {SCREEN_WIDTH}x{SCREEN_HEIGHT}…");
    println!();
    println!("  ↑ ↓ / ← →    选中上一个 / 下一个窗口");
    println!("  空格 / 回车   切换「选中」窗口");
    println!("  鼠标左键     点中哪个窗口就选中哪个");
    println!("  滚轮         同 ↑ ↓");
    println!("  右键 / Esc   恢复全部可见（不退出）");
    println!("  关窗按钮     退出");
    println!();

    let hide = hide.to_vec();
    // on_ready（上传贴图）与 on_input（处理输入）是两个闭包，需要共享同一份状态。
    // 事件循环是单线程的，`Rc<RefCell<_>>` 足够，也不必给 `UiLayout` 加 `Send`。
    let shared: Rc<RefCell<Option<DemoState>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let mut pending = Some(report);

    let app = App::new(
        format!("GA — 交互演示（{loaded} 窗口）"),
        (SCREEN_WIDTH, SCREEN_HEIGHT),
    )
    // Esc 在本模式是「取消」而不是「退出」，见模块文档
    .exit_on_escape(false)
    .on_ready(Box::new(move |renderer: &mut Renderer| {
        // 第二次 resumed 时没有东西可上传，返回空列表（App 会保留上一份）
        let Some(report) = pending.take() else {
            return Vec::new();
        };
        let mut layout = UiLayout::from_report(report, renderer);

        for key in &hide {
            if !layout.set_visible(key, false) {
                eprintln!("  警告：--hide {key} 对应的窗口没加载，忽略");
            }
        }
        for m in &layout.missing {
            eprintln!("  跳过 {}: {}", m.key, m.reason);
        }

        println!(
            "已上传 {} 张窗口贴图，当前可见 {} 个",
            layout.windows.len(),
            layout.visible_count()
        );
        println!("初始选中 TALK_WIN（按空格切换它试试）");
        // 选中项固定指到 TALK_WIN：它是 ADV 的主对话框，最直观
        let selected = layout
            .windows
            .iter()
            .position(|w| w.key == "TALK_WIN")
            .unwrap_or(0);

        let sprites = layout.sprites();
        let mut state = DemoState::new(layout);
        state.selected = selected;
        *ready_shared.borrow_mut() = Some(state);
        sprites
    }))
    .on_input(Box::new(
        move |event: InputEvent, _renderer: &mut Renderer| {
            let mut slot = shared.borrow_mut();
            match slot.as_mut() {
                Some(state) => state.handle(event),
                // 理论上走不到（输入只可能在窗口建好之后来）；给空列表即可
                None => Vec::new(),
            }
        },
    ));

    match app.run() {
        Ok(()) => {
            println!("窗口已关闭。");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("窗口模式失败：{e}");
            eprintln!("  可以先用 headless 验证资源链路：");
            eprintln!("  cargo run --offline -p desktop -- --headless --ui");
            ExitCode::FAILURE
        }
    }
}
