//! 刘海此刻的全部状态：在哪块屏、多大、开没开。看一眼外面，决定要对窗口做什么。
//! 不碰系统接口，也不知道面板里是什么，所以规则都能测试。

use std::time::Duration;

use super::cover::Cover;
use super::motion::{CLOSE, OPEN, POUR, SWALLOW, Spring, mix, smooth};
use super::shape::{Funnel, Outline};
use super::trigger::{DWELL, EDGE_DWELL, Phase, Seen, Trigger};
use super::{Cursor, DRAWN, Eyes, MARGIN, Order, Screen};
use crate::settings::{Settings, Summon};

/// 鼠标在附近活动时多久看一次；其余时候放慢，几乎不占用。
const WATCHFUL: Duration = Duration::from_millis(16);
const IDLE: Duration = Duration::from_millis(100);
/// 离形状多近算「附近」。
const NEAR: f32 = 200.;
/// 鼠标停多久不动就放慢，秒。
const STILL: f32 = 0.5;
/// 多久重新看一次显示器和刘海底下的窗口，秒。
const CHECK: f32 = 1.;
/// 点击模式下鼠标停上来时变宽、变高多少，好放下 XHot 和标题。
const PEEK: (f32, f32) = (64., 2.);
/// 真刘海中间放不了东西，要更宽，右边那截才放得下几个字的标题。
const PEEK_REAL: f32 = 176.;
/// 缩成细边或平时看不见时，鼠标碰到后比细边高出多少。
const EDGE_GROWS: f32 = 2.;
/// 收起后告知一件事时变宽多少、停留几秒。两侧要各放得下三个小字。
const ANNOUNCE: (f32, f32) = (96., 2.);
const ANNOUNCE_TIME: f32 = 1.2;
/// 展开到这时，刘海里的东西已经淡完了。
pub const PEEK_GONE: f32 = 0.2;
/// 收起时先收紧上面再往上滑，两步有一段重叠：底边到这时才离开原处，到 `PINCHED` 时上面已经收到最紧。
const LANDED: f32 = 0.9;
const PINCHED: f32 = 0.45;
/// 展开冲过头时，面板比原来多宽、多高（占自身的比例，再乘冲过头的量）。
const STRETCH: (f32, f32) = (0.35, 0.6);
/// 吸进去后刘海鼓起多少，乘冲过头的量。
const GULP: (f32, f32) = (220., 90.);
/// 缩成细边时的宽高。比刘海窄，像顶边垂下来的一个小把手；再高就碰到浏览器标签上的字了。
const EDGE: (f32, f32) = (112., 6.);
/// 不画刘海时，贴着屏幕顶边多高的一条仍然认鼠标。再高就碰到底下的窗口了。
const TOUCH: f32 = 2.;
/// 展开后鼠标出界多远仍算在上面，免得擦边就收。
const OPEN_SLACK: f32 = 10.;
/// 拖着文件离多近就展开。
const FILES_SLACK: f32 = 40.;

/// 收起时是什么样子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Full,
    /// 底下的窗口最大化了，又没有菜单栏隔着，缩成贴顶细边。
    Edge,
    /// 设置里关掉了，平时看不见；鼠标碰到顶边中央才露出一条细边。
    Hidden,
    /// 完全不见，也不理会鼠标，只能用快捷键或托盘打开。
    Gone,
}

pub struct Notch {
    settings: Settings,
    trigger: Trigger,
    screens: Vec<Screen>,
    /// 现在在哪块屏上。
    screen: Option<Screen>,
    cover: Cover,
    since_check: f32,
    /// 还要告知多久，秒。
    announcing: f32,

    clicks: Option<u32>,
    /// 在形状上按下鼠标，还没松开。
    holding: bool,
    /// 上次看时按着鼠标没有。
    pressed: bool,
    cursor: Option<Cursor>,
    still: f32,

    /// 已经下达过的，没变就不重复下达。
    pass_through: bool,
    shown: bool,
    orders: Vec<Order>,

    /// 刘海自己的宽高。面板展开着的时候停在展开前的样子。
    width: Spring,
    height: Spring,
    /// 面板流出来多少：0 全在刘海里，1 完全展开。两头都会冲过去一点再弹回来。
    flow: Spring,
    /// 面板展开后的宽高。
    panel: (Spring, Spring),
    /// 刘海里的 XHot 和标题露出了多少。
    peek: Spring,
}

impl Notch {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            trigger: Trigger::default(),
            screens: Vec::new(),
            screen: None,
            cover: Cover::Clear,
            since_check: CHECK,
            announcing: 0.,
            clicks: None,
            holding: false,
            pressed: false,
            cursor: None,
            still: 0.,
            pass_through: true,
            shown: true,
            orders: Vec::new(),
            width: Spring::new(0.),
            height: Spring::new(0.),
            flow: Spring::new(0.),
            panel: (Spring::new(0.), Spring::new(0.)),
            peek: Spring::new(0.),
        }
    }

    /// 能装下面板和四周一圈的窗口。
    pub fn window_size(settings: &Settings) -> (f32, f32) {
        let (width, height) = settings.panel.size();
        (width + MARGIN.0 * 2., height + MARGIN.1)
    }

    pub fn is_open(&self) -> bool {
        self.trigger.is_open()
    }

    /// 开始编辑了：键盘归面板，移开也不收。
    pub fn is_engaged(&self) -> bool {
        self.trigger.is_engaged()
    }

    /// 鼠标停在上面等着点，正露出 XHot 和标题。悬停就展开时没有这一步。
    pub fn is_peeking(&self) -> bool {
        self.trigger.phase() == Phase::Peeking && self.peek.target() > 0.
    }

    /// XHot 和标题露出了多少，从 0 到 1。
    pub fn peek(&self) -> f32 {
        self.peek.value.clamp(0., 1.)
    }

    /// 比静止时每侧宽出多少，那里才看得见东西：真刘海中间是一块硬件。
    pub fn side(&self) -> f32 {
        ((self.width.value - self.resting_size().0) / 2.).max(0.)
    }

    /// 等着点、停稳时每侧宽出多少。
    pub fn peek_side(&self) -> f32 {
        let width = if self.is_real() { PEEK_REAL } else { PEEK.0 };
        width / 2.
    }

    /// 所在的屏幕有真刘海，中间是硬件。
    pub fn is_real(&self) -> bool {
        let screen = self.screen.as_ref();
        screen.is_some_and(|screen| screen.notch.is_some())
    }

    pub fn resting_width(&self) -> f32 {
        self.resting_size().0
    }

    /// 收起时短暂变宽，好让界面在两侧说一件事，之后自己缩回。
    /// 鼠标照样穿过，悬停规则也不变。刘海没有完整露着时什么也不做。
    pub fn announce(&mut self) {
        if self.trigger.phase() == Phase::Resting && self.look() == Look::Full {
            self.announcing = ANNOUNCE_TIME;
            self.settle(false);
        }
    }

    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    /// 展开后内容要让开顶部多高。真刘海会挡住那一条，画的刘海已经变成面板了，不用让。
    pub fn top_inset(&self) -> f32 {
        let notch = self.screen.as_ref().and_then(|screen| screen.notch);
        notch.map_or(6., |notch| notch.1)
    }

    pub fn is_moving(&self) -> bool {
        let (wide, tall) = (&self.panel.0, &self.panel.1);
        let springs = [
            &self.width,
            &self.height,
            &self.flow,
            wide,
            tall,
            &self.peek,
        ];
        springs.into_iter().any(Spring::is_moving)
    }

    /// 0 是黑色的刘海，1 是完全展开的面板。
    pub fn reveal(&self) -> f32 {
        self.flow.value.clamp(0., 1.)
    }

    /// 刘海自己现在的宽高，不算流出来的面板。
    pub fn neck(&self) -> (f32, f32) {
        (self.width.value, self.height.value.max(0.))
    }

    pub fn outline(&self) -> Outline {
        let flow = self.flow.value;
        let reveal = self.reveal();
        let (ear, corner) = (6. + 6. * reveal, 10. + 14. * reveal);
        let neck = self.neck();
        if flow <= 0. {
            // 只有完整的刘海才鼓；细边和看不见的鼓起来会很突兀。
            let gulp = if self.look() == Look::Full { -flow } else { 0. };
            return Outline {
                width: neck.0 + GULP.0 * gulp,
                height: neck.1 + GULP.1 * gulp,
                ear,
                corner,
                funnel: None,
            };
        }
        let over = (flow - 1.).max(0.);
        let panel = (self.panel.0.value, self.panel.1.value);
        // 靠近刘海时不减速，冲进去才有劲让它鼓起来。
        let risen = 1. - (1. - (flow / LANDED).min(1.)).powi(2);
        let height = mix(neck.1, panel.1, risen) + panel.1 * STRETCH.1 * over;
        let funnel = Funnel {
            neck,
            mouth: (panel.0 * (1. + STRETCH.0 * over), panel.1),
            pinch: smooth((1. - flow) / (1. - PINCHED)),
        };
        Outline {
            width: funnel.width(height),
            height,
            ear,
            corner,
            funnel: (funnel.pinch > 0.).then_some(funnel),
        }
    }

    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }

    /// 看一眼外面，决定展开还是收回。`busy` 是组字、开着菜单等，`dragging` 是界面里正拖着东西。
    /// 返回多久以后再看。
    pub fn watch(
        &mut self,
        eyes: &mut dyn Eyes,
        elapsed: f32,
        busy: bool,
        dragging: bool,
    ) -> Duration {
        let was_open = self.is_open();
        let mouse = eyes.mouse();
        self.since_check += elapsed;
        self.announcing = (self.announcing - elapsed).max(0.);
        let due = self.since_check >= CHECK;
        if due {
            self.since_check = 0.;
            self.see_screens(eyes.screens());
        }
        let moved = self.follow(mouse.at.as_ref());
        if (due || moved)
            && let Some(screen) = &self.screen
        {
            self.cover = if screen.notch.is_none() {
                eyes.cover(screen)
            } else {
                Cover::Clear
            };
        }

        self.still = if mouse.at == self.cursor {
            self.still + elapsed
        } else {
            0.
        };
        self.cursor = mouse.at;

        let on = self.is_within(0.);
        let clicked = self
            .clicks
            .replace(mouse.clicks)
            .is_some_and(|clicks| clicks != mouse.clicks);
        // 系统可能先说按着、过一拍才数到这次点击。两者哪个先到都算在这里按下，
        // 不然那一拍会当成从别处按着过来的，刘海先往回缩一下。
        // 每次都要记，松开时也记，不然只认得出第一次按下。
        let was_pressed = std::mem::replace(&mut self.pressed, mouse.pressed);
        let went_down = mouse.pressed && !was_pressed;
        if clicked || went_down {
            self.holding = on;
        }
        self.holding &= mouse.pressed;
        let held_elsewhere = mouse.pressed && !self.holding;
        // 面板没开时，界面里不会有自己的拖动，只可能是别处拖来的文件。
        let files = held_elsewhere && mouse.files || dragging && !self.is_open();
        let slack = if files {
            FILES_SLACK
        } else if self.is_open() {
            OPEN_SLACK
        } else {
            0.
        };
        let over = self.is_within(slack);
        let busy = busy || dragging;
        let look = self.look();
        let summon = self.summon();
        let seen = Seen {
            over,
            busy,
            passing: held_elsewhere,
            files,
        };
        let dwell = if matches!(look, Look::Edge | Look::Hidden) && !files {
            EDGE_DWELL
        } else {
            DWELL
        };
        self.trigger.advance(elapsed, seen, summon, dwell);

        // 底下是浏览器标签时，悬停模式下点它是想点标签。
        let yields = self.is_over_tabs() && summon == Summon::Hover && !self.is_open();
        if clicked {
            if !on {
                self.trigger.dismiss(busy);
            } else if yields {
                self.trigger.close();
            } else {
                self.press(summon);
            }
        }

        // 拖着东西时先不下结论，等拖完由界面来说。
        if !mouse.pressed && !busy {
            self.trigger.settle_press();
        }

        // 只有鼠标在形状上时窗口才接鼠标，四周的透明部分不挡底下的东西。
        let touchable = match self.trigger.phase() {
            Phase::Open => on || self.holding,
            // 按着鼠标过来的也接：系统只把拖动告诉接鼠标的窗口，Windows 靠它认出文件。
            Phase::Resting => on && held_elsewhere && summon != Summon::Manual,
            Phase::Peeking => on && !yields,
        };
        if self.pass_through == touchable {
            self.pass_through = !touchable;
            self.orders.push(Order::PassThrough(!touchable));
        }
        self.settle(was_open);

        let phase = self.trigger.phase();
        let waiting = phase == Phase::Peeking && summon == Summon::Hover
            || phase == Phase::Open && !over && !busy && !self.is_engaged();
        let active = self.still < STILL && self.is_within(NEAR);
        if self.is_moving() || waiting || active {
            WATCHFUL
        } else {
            IDLE
        }
    }

    /// 下次看的时候一并重看显示器，不等到点。
    pub fn check_soon(&mut self) {
        self.since_check = CHECK;
    }

    /// 面板里按下了鼠标。界面收到点击就直接说，比等下次看鼠标快一拍。
    pub fn press_inside(&mut self) {
        let was_open = self.is_open();
        if self.is_open() {
            self.press(self.settings.summon);
        }
        self.settle(was_open);
    }

    /// 面板里的东西拖到别处放下了。
    pub fn dragged_out(&mut self) {
        self.trigger.dragged_out();
    }

    /// 快捷键或托盘。`has_keyboard` 是键盘现在归不归面板。
    pub fn toggle(&mut self, busy: bool, has_keyboard: bool) {
        let was_open = self.is_open();
        self.trigger.toggle(busy, has_keyboard);
        if self.is_open() {
            self.orders.push(Order::TakeKeyboard);
        }
        self.settle(was_open);
    }

    pub fn dismiss(&mut self, busy: bool) {
        let was_open = self.is_open();
        self.trigger.dismiss(busy);
        self.settle(was_open);
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let was_open = self.is_open();
        self.settings = settings;
        self.place();
        self.check_soon();
        self.settle(was_open);
    }

    /// 动画走 `elapsed` 秒。
    pub fn tick(&mut self, elapsed: f32) {
        let feel = if self.trigger.phase() == Phase::Resting {
            CLOSE
        } else {
            OPEN
        };
        self.width.advance(elapsed, feel, 300.);
        self.height.advance(elapsed, feel, 300.);
        self.panel.0.advance(elapsed, OPEN, 300.);
        self.panel.1.advance(elapsed, OPEN, 300.);
        let feel_of_flow = if self.is_open() { POUR } else { SWALLOW };
        let swollen = self.flow.value < 0.;
        self.flow.advance(elapsed, feel_of_flow, 1.);
        // 鼓完缩回原样就停住，再弹过去面板会又露出来一下。
        if swollen && self.flow.value > 0. && !self.is_open() {
            self.flow = Spring::new(0.);
        }
        self.peek.advance(elapsed, feel, 1.);
        // 展开时留在原处淡出，看不见了再归零，收起时才不会又冒出来。
        if self.is_open() && self.reveal() > PEEK_GONE {
            self.peek = Spring::new(0.);
        }
    }

    fn press(&mut self, summon: Summon) {
        self.trigger.press(summon);
        // 编辑途中用户可能切去过别的程序，点回来要再拿一次键盘。
        if self.is_engaged() {
            self.orders.push(Order::TakeKeyboard);
        }
    }

    /// 状态变过之后：形状朝新目标动，窗口该显示就显示，收起了就还键盘。
    fn settle(&mut self, was_open: bool) {
        let rest = self.resting_size();
        let announcing = self.announcing > 0. && self.look() == Look::Full;
        let phase = self.trigger.phase();
        let full = self.look() == Look::Full;
        let waiting = phase == Phase::Peeking && self.summon() == Summon::Click;
        // 「已记下」说完再露出标题。
        let peeking = waiting && full && !announcing;
        let (width, height) = match phase {
            // 面板从刘海现在的样子里流出来，刘海自己不动。
            Phase::Open => (self.width.target(), self.height.target()),
            _ if announcing => (rest.0 + ANNOUNCE.0, rest.1 + ANNOUNCE.1),
            _ if waiting => (rest.0 + self.peek_side() * 2., rest.1.max(EDGE.1) + PEEK.1),
            Phase::Peeking if !full => (rest.0, EDGE.1 + EDGE_GROWS),
            _ => rest,
        };
        if phase != Phase::Open {
            self.peek.aim(if peeking { 1. } else { 0. });
        }
        self.width.aim(width);
        self.height.aim(height);
        self.flow.aim(if self.is_open() { 1. } else { 0. });
        let panel = self.settings.panel.size();
        if self.flow.value == 0. {
            self.panel = (Spring::new(panel.0), Spring::new(panel.1));
        }
        self.panel.0.aim(panel.0);
        self.panel.1.aim(panel.1);

        // 收完才撤走窗口，动画才看得见。
        let seen = matches!(self.look(), Look::Full | Look::Edge);
        let shown = seen || self.trigger.phase() != Phase::Resting || self.is_moving();
        if shown != self.shown {
            self.shown = shown;
            // 撤走的窗口拿不到键盘，要先显示。
            let take = |order: &Order| *order == Order::TakeKeyboard;
            let at = self.orders.iter().position(take);
            let at = at.unwrap_or(self.orders.len());
            self.orders.insert(at, Order::Show(shown));
        }
        if was_open && !self.is_open() {
            self.orders.push(Order::ReturnKeyboard);
        }
    }

    fn look(&self) -> Look {
        match &self.screen {
            Some(screen) if screen.notch.is_some() => Look::Full,
            Some(_) if self.cover == Cover::Fullscreen => Look::Gone,
            Some(_) if !self.settings.drawn_notch => Look::Hidden,
            Some(_) if self.is_over_tabs() => Look::Edge,
            Some(_) => Look::Full,
            None => Look::Gone,
        }
    }

    /// 底下的窗口最大化了，又没有菜单栏把它隔开。
    fn is_over_tabs(&self) -> bool {
        let bare = |screen: &Screen| screen.notch.is_none() && screen.menu_bar <= 0.;
        self.cover == Cover::Maximized && self.screen.as_ref().is_some_and(bare)
    }

    /// 全屏时不响应鼠标，免得看视频、玩游戏时弹出来。
    fn summon(&self) -> Summon {
        if self.look() == Look::Gone {
            Summon::Manual
        } else {
            self.settings.summon
        }
    }

    fn resting_size(&self) -> (f32, f32) {
        let (width, height) = self.screen.as_ref().map_or(DRAWN, Screen::size_of_notch);
        match self.look() {
            Look::Full => (width, height),
            Look::Edge => EDGE,
            Look::Hidden | Look::Gone => (width, 0.),
        }
    }

    fn see_screens(&mut self, screens: Vec<Screen>) {
        // 切换显示器的途中系统会短暂报告一块都没有。
        if screens.is_empty() {
            return;
        }
        self.screens = screens;
        if let Some(current) = &self.screen {
            self.screen = self.screens.iter().find(|s| s.id == current.id).cloned();
            if self.screen.is_none() {
                // 所在的屏幕拔掉了，收起来，接着会换到别的屏幕上。
                self.trigger.close();
            }
        }
        // 屏幕没变也要重新贴：睡眠或插拔之后系统可能挪过窗口。
        self.place();
    }

    /// 收着的时候跟着鼠标换屏幕，或去固定的那块。换了返回 `true`。
    fn follow(&mut self, cursor: Option<&Cursor>) -> bool {
        let resting = self.trigger.phase() == Phase::Resting && self.announcing == 0.;
        let settled = resting && !self.is_moving();
        if self.screen.is_some() && !settled {
            return false;
        }
        let find = |id: &str| self.screens.iter().find(|screen| screen.id == id);
        let fixed = self.settings.display.as_deref().and_then(find);
        let followed = cursor.and_then(|cursor| find(&cursor.screen));
        // 鼠标的位置一时读不到时留在原处。
        let current = self.screen.as_ref().and_then(|screen| find(&screen.id));
        let primary = self.screens.iter().find(|screen| screen.primary);
        let fallback = primary.or(self.screens.first());
        let Some(screen) = fixed.or(followed).or(current).or(fallback).cloned() else {
            return false;
        };
        if self.screen.as_ref().is_some_and(|now| now.id == screen.id) {
            return false;
        }
        // 真刘海本来就在；画的那个从顶边长出来。
        let (width, height) = screen.size_of_notch();
        let from = if screen.notch.is_some() { height } else { 0. };
        self.width = Spring::new(width);
        self.height = Spring::new(from);
        self.flow = Spring::new(0.);
        self.peek = Spring::new(0.);
        self.screen = Some(screen);
        self.place();
        true
    }

    fn place(&mut self) {
        if let Some(screen) = &self.screen {
            self.orders.push(Order::Place {
                screen: screen.id.clone(),
                size: Self::window_size(&self.settings),
            });
        }
    }

    /// 鼠标在不在形状上，四周放宽 `slack`。
    fn is_within(&self, slack: f32) -> bool {
        let (Some(cursor), Some(screen)) = (&self.cursor, &self.screen) else {
            return false;
        };
        let mut outline = self.outline();
        if self.trigger.phase() == Phase::Resting {
            // 正在收起的面板不算，否则鼠标还在里面就又展开了。
            (outline.width, outline.height) = self.resting_size();
        }
        if self.look() == Look::Hidden {
            outline.height = outline.height.max(TOUCH);
        }
        cursor.screen == screen.id
            && outline.contains((cursor.at.0 - screen.size.0 / 2., cursor.at.1), slack)
    }
}

impl Screen {
    fn size_of_notch(&self) -> (f32, f32) {
        let height = if self.menu_bar > 0. {
            self.menu_bar
        } else {
            DRAWN.1
        };
        self.notch.unwrap_or((DRAWN.0, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notch::Mouse;
    use crate::settings::PanelSize;

    const REAL: &str = "真刘海";
    const PLAIN: &str = "外接屏";

    struct World {
        mouse: Mouse,
        screens: Vec<Screen>,
        cover: Cover,
    }

    impl Eyes for World {
        fn mouse(&mut self) -> Mouse {
            self.mouse.clone()
        }
        fn screens(&mut self) -> Vec<Screen> {
            self.screens.clone()
        }
        fn cover(&mut self, _: &Screen) -> Cover {
            self.cover
        }
    }

    struct Test {
        notch: Notch,
        world: World,
        busy: bool,
        orders: Vec<Order>,
        pause: Duration,
    }

    fn screen(id: &str, width: f32, notch: Option<(f32, f32)>) -> Screen {
        Screen {
            id: id.into(),
            name: id.into(),
            size: (width, 1000.),
            notch,
            menu_bar: 0.,
            primary: notch.is_none(),
        }
    }

    impl Test {
        /// 鼠标先停在 `on` 这块屏的下方。
        fn new(on: &str, settings: Settings) -> Self {
            let mut test = Self {
                notch: Notch::new(settings),
                world: World {
                    mouse: Mouse::default(),
                    screens: vec![
                        screen(REAL, 1512., Some((185., 32.))),
                        screen(PLAIN, 1920., None),
                    ],
                    cover: Cover::Clear,
                },
                busy: false,
                orders: Vec::new(),
                pause: IDLE,
            };
            test.at(on, 0., 800.);
            test.run(1.);
            test
        }

        /// `x` 从屏幕正中算起。
        fn at(&mut self, id: &str, x: f32, y: f32) -> &mut Self {
            let width = self.world.screens.iter().find(|s| s.id == id).unwrap();
            self.world.mouse.at = Some(Cursor {
                screen: id.into(),
                at: (width.size.0 / 2. + x, y),
            });
            self
        }

        fn run(&mut self, seconds: f32) -> &mut Self {
            for _ in 0..(seconds * 100.).round() as usize {
                self.pause = self.notch.watch(&mut self.world, 0.01, self.busy, false);
                self.notch.tick(0.01);
                self.orders.extend(self.notch.take_orders());
            }
            self
        }

        /// 快到两次查看之间就按下又松开。
        fn tap(&mut self) -> &mut Self {
            self.world.mouse.clicks += 1;
            self.run(0.01)
        }

        fn size(&self) -> (f32, f32) {
            let outline = self.notch.outline();
            (outline.width, outline.height)
        }

        fn took(&mut self, order: &Order) -> bool {
            let found = self.orders.contains(order);
            self.orders.clear();
            found
        }

        fn is_on(&self) -> &str {
            self.notch.screen.as_ref().map_or("", |s| &s.id)
        }
    }

    fn with(change: impl FnOnce(&mut Settings)) -> Settings {
        let mut settings = Settings::default();
        change(&mut settings);
        settings
    }

    #[test]
    fn hovering_leaves_the_keyboard_alone_until_a_click() {
        let mut test = Test::new(REAL, Settings::default());
        test.at(REAL, 0., 10.).run(1.);
        assert_eq!(test.size(), PanelSize::Medium.size());
        assert!(!test.took(&Order::TakeKeyboard));
        test.at(REAL, 0., 200.).tap();
        assert!(test.took(&Order::TakeKeyboard));
        test.at(REAL, 0., 900.).run(2.);
        assert!(test.notch.is_open(), "编辑中移开不收");
        test.tap();
        assert!(!test.notch.is_open());
        assert!(test.took(&Order::ReturnKeyboard));
        test.run(1.);
        assert_eq!(test.size(), (185., 32.));
    }

    #[test]
    fn announcing_widens_for_a_moment_and_stays_out_of_the_way() {
        for id in [REAL, PLAIN] {
            let mut test = Test::new(id, with(|s| s.display = Some(id.into())));
            let rest = test.size();
            test.notch.toggle(false, false);
            test.run(1.);
            test.notch.dismiss(false);
            test.notch.announce();
            test.orders.clear();
            // 在变宽的那一截上：不挡点击，也不算碰到刘海。
            test.at(id, rest.0 / 2. + 20., 10.).run(0.9);
            assert_eq!(test.size().0, rest.0 + ANNOUNCE.0);
            assert_eq!(test.notch.side(), ANNOUNCE.0 / 2.);
            assert!(!test.took(&Order::PassThrough(false)));
            test.run(1.);
            assert_eq!(test.size(), rest);
            // 途中碰到刘海照常展开。
            test.notch.announce();
            test.at(id, 0., 10.).run(0.6);
            assert!(test.notch.is_open());
        }
    }

    #[test]
    fn nothing_is_announced_without_a_visible_notch() {
        let hidden = with(|s| s.drawn_notch = false);
        for (settings, cover) in [
            (Settings::default(), Cover::Maximized),
            (Settings::default(), Cover::Fullscreen),
            (hidden, Cover::Clear),
        ] {
            let mut test = Test::new(PLAIN, settings);
            test.world.cover = cover;
            test.run(2.);
            let rest = test.size();
            test.notch.announce();
            test.run(0.5);
            assert_eq!(test.size(), rest);
        }
    }

    #[test]
    fn quick_taps_are_not_missed() {
        let mut test = Test::new(REAL, with(|s| s.summon = Summon::Click));
        test.at(REAL, 0., 10.);
        test.tap();
        assert!(test.notch.is_open() && test.notch.is_engaged());
    }

    /// 每一步的宽高，直到停稳。
    fn sizes_until_still(test: &mut Test) -> Vec<(f32, f32)> {
        let mut sizes = vec![test.size()];
        for _ in 0..100 {
            test.run(0.01);
            sizes.push(test.size());
        }
        sizes
    }

    #[test]
    fn a_click_opens_without_shrinking_first() {
        for id in [REAL, PLAIN] {
            let mut test = Test::new(id, with(|s| s.summon = Summon::Click));
            // 之前在别处点过，不是启动后的第一次。
            test.world.mouse.pressed = true;
            test.tap();
            test.world.mouse.pressed = false;
            test.run(0.1);
            test.at(id, 0., 10.).run(1.);
            // 系统先说按着，过一拍才数到这次点击。
            test.world.mouse.pressed = true;
            let before = test.size();
            test.run(0.03);
            assert_eq!(test.size(), before, "{id}：还没展开就先动了");
            test.world.mouse.clicks += 1;
            let sizes = sizes_until_still(&mut test);
            assert!(test.notch.is_open() && test.notch.is_engaged());
            let (width, height) = PanelSize::Medium.size();
            for pair in sizes.windows(2) {
                let grows = |from: f32, to: f32, end: f32| to >= from.min(end) - 0.01;
                assert!(
                    grows(pair[0].0, pair[1].0, width) && grows(pair[0].1, pair[1].1, height),
                    "{id}：{pair:?}"
                );
            }
        }
    }

    #[test]
    fn closing_swells_the_notch_a_little_and_settles() {
        for id in [REAL, PLAIN] {
            let mut test = Test::new(id, Settings::default());
            let rest = test.size();
            test.notch.toggle(false, false);
            test.run(1.);
            assert_eq!(test.size(), PanelSize::Medium.size());
            test.notch.dismiss(false);
            let sizes = sizes_until_still(&mut test);
            assert!(
                sizes
                    .iter()
                    .all(|size| size.0 >= rest.0 && size.1 >= rest.1),
                "{id}：比刘海还小，真刘海上看不见"
            );
            // 鼓起时最多高出 9，每 0.01 秒看一次也不会错过落进来的那一刻。
            let landed = sizes.iter().position(|size| size.1 < rest.1 + 9.).unwrap();
            let swollen = sizes[landed..].iter().map(|size| size.0).fold(0., f32::max);
            assert!((6. ..24.).contains(&(swollen - rest.0)), "{id}：{swollen}");
            assert_eq!(*sizes.last().unwrap(), rest);
        }
    }

    #[test]
    fn once_swallowed_the_panel_does_not_peek_out_again() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.notch.toggle(false, false);
        test.run(1.);
        test.notch.dismiss(false);
        while test.notch.reveal() > 0. {
            test.run(0.01);
        }
        for _ in 0..150 {
            test.run(0.01);
            assert_eq!(test.notch.reveal(), 0., "面板又露出来了");
        }
        assert_eq!(test.size(), DRAWN);
    }

    #[test]
    fn a_thin_edge_does_not_swell() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.world.cover = Cover::Maximized;
        test.run(2.);
        test.notch.toggle(false, false);
        test.run(1.);
        test.notch.dismiss(false);
        let sizes = sizes_until_still(&mut test);
        let landed = sizes
            .iter()
            .position(|size| size.1 <= EDGE.1 + 0.5)
            .unwrap();
        assert!(sizes[landed..].iter().all(|size| size.0 < EDGE.0 + 1.));
    }

    #[test]
    fn changing_its_mind_halfway_does_not_jump() {
        let mut test = Test::new(REAL, Settings::default());
        test.notch.toggle(false, false);
        test.run(1.);
        test.notch.dismiss(false);
        test.run(0.12);
        let before = test.size();
        test.notch.toggle(false, false);
        test.run(0.01);
        let after = test.size();
        assert!((before.0 - after.0).abs() < 30. && (before.1 - after.1).abs() < 30.);
        test.run(1.);
        assert_eq!(test.size(), PanelSize::Medium.size());
    }

    #[test]
    fn pressing_elsewhere_and_dragging_over_is_still_passing_by() {
        let mut test = Test::new(PLAIN, with(|s| s.summon = Summon::Click));
        test.at(PLAIN, 0., 500.);
        test.world.mouse.pressed = true;
        test.tap();
        test.at(PLAIN, 0., 10.).run(0.5);
        assert_eq!((test.notch.is_open(), test.notch.peek()), (false, 0.));
    }

    #[test]
    fn hovering_opens_straight_away_with_nothing_in_the_notch() {
        for id in [REAL, PLAIN] {
            let mut test = Test::new(id, Settings::default());
            let rest = test.size();
            test.at(id, 0., 10.);
            while !test.notch.is_open() {
                assert_eq!((test.size(), test.notch.peek()), (rest, 0.), "展开前不动");
                test.run(0.01);
            }
            for _ in 0..100 {
                test.run(0.01);
                assert_eq!(test.notch.peek(), 0.);
            }
        }
    }

    #[test]
    fn click_mode_widens_to_show_the_title() {
        for (id, wider) in [(REAL, PEEK_REAL), (PLAIN, PEEK.0)] {
            let mut test = Test::new(id, with(|s| s.summon = Summon::Click));
            let rest = test.size();
            test.at(id, 0., 10.).run(1.);
            assert_eq!(test.size(), (rest.0 + wider, rest.1 + PEEK.1));
            assert!(test.notch.is_peeking());
            assert_eq!(test.notch.peek(), 1.);
            test.at(id, 0., 800.).run(1.);
            assert_eq!((test.size(), test.notch.peek()), (rest, 0.));
        }
    }

    #[test]
    fn touching_it_while_announcing_does_not_shrink_it_first() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.notch.announce();
        test.run(0.6);
        let wide = test.size().0;
        test.at(PLAIN, 0., 10.);
        while !test.notch.is_open() {
            test.run(0.01);
            assert!(test.size().0 >= wide - 0.01);
        }
    }

    #[test]
    fn clicks_pass_through_everywhere_but_the_shape() {
        let mut test = Test::new(REAL, Settings::default());
        test.at(REAL, 0., 10.).run(1.);
        assert!(test.took(&Order::PassThrough(false)));
        let (width, _) = PanelSize::Medium.size();
        // 就在面板边上：还不收，但已经不挡点击。
        test.at(REAL, width / 2. + 5., 100.).run(1.);
        assert!(test.notch.is_open());
        assert!(test.took(&Order::PassThrough(true)));
    }

    #[test]
    fn selecting_text_out_of_the_panel_keeps_the_mouse() {
        let mut test = Test::new(REAL, Settings::default());
        test.at(REAL, 0., 10.).run(1.);
        test.world.mouse.pressed = true;
        test.at(REAL, 0., 200.).tap();
        test.orders.clear();
        test.at(REAL, 0., 900.).run(1.);
        assert!(!test.took(&Order::PassThrough(true)), "还按着");
        test.world.mouse.pressed = false;
        test.run(0.02);
        assert!(test.notch.is_open());
        assert!(test.took(&Order::PassThrough(true)));
    }

    #[test]
    fn dragging_something_out_is_not_editing() {
        for editing in [false, true] {
            let mut test = Test::new(REAL, Settings::default());
            test.at(REAL, 0., 10.).run(1.);
            if editing {
                test.at(REAL, 0., 200.).tap().run(0.1);
            }
            // 界面先收到按下，过一会儿才轮到看鼠标。
            test.notch.press_inside();
            test.world.mouse.pressed = true;
            test.at(REAL, 0., 20.).tap().run(0.1);
            test.busy = true;
            test.at(REAL, 0., 900.).run(1.);
            // 松手后可能先看到鼠标，再知道拖完了。
            test.world.mouse.pressed = false;
            test.run(0.05);
            assert!(test.notch.is_open());
            test.busy = false;
            test.notch.dragged_out();
            test.run(1.);
            assert_eq!(test.notch.is_open(), editing);
        }
    }

    #[test]
    fn busy_panel_ignores_every_way_to_close() {
        let mut test = Test::new(REAL, Settings::default());
        test.notch.toggle(false, false);
        test.run(1.);
        test.busy = true;
        test.tap();
        test.notch.dismiss(true);
        test.notch.toggle(true, true);
        assert!(test.notch.is_open());
        test.notch.dismiss(false);
        assert!(!test.notch.is_open());
    }

    #[test]
    fn follows_the_mouse_only_while_closed() {
        let mut test = Test::new(REAL, Settings::default());
        test.notch.toggle(false, false);
        test.at(PLAIN, 0., 800.).run(1.);
        assert_eq!(test.is_on(), REAL);
        test.notch.dismiss(false);
        test.run(1.5);
        assert_eq!(test.is_on(), PLAIN);
        assert_eq!(test.size(), DRAWN);
    }

    #[test]
    fn stays_on_the_chosen_display() {
        let mut test = Test::new(REAL, with(|s| s.display = Some(PLAIN.into())));
        assert_eq!(test.is_on(), PLAIN);
        // 选的那块不在了就跟着鼠标，插回来再回去。
        let all = test.world.screens.clone();
        test.world.screens.pop();
        test.run(2.);
        assert_eq!(test.is_on(), REAL);
        test.world.screens = all;
        test.run(2.);
        assert_eq!(test.is_on(), PLAIN);
    }

    #[test]
    fn unplugging_closes_and_moves_on() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.notch.toggle(false, false);
        test.run(1.);
        test.world.screens.pop();
        test.world.mouse.at = None;
        test.orders.clear();
        test.run(1.5);
        assert!(!test.notch.is_open());
        assert_eq!((test.is_on(), test.size()), (REAL, (185., 32.)));
        assert!(test.orders.contains(&Order::ReturnKeyboard));
        assert!(test.orders.iter().any(|order| matches!(
            order,
            Order::Place { screen, .. } if screen == REAL
        )));
    }

    #[test]
    fn no_displays_at_all_is_only_a_hiccup() {
        let mut test = Test::new(REAL, Settings::default());
        let all = std::mem::take(&mut test.world.screens);
        test.run(2.);
        test.world.screens = all;
        test.run(2.);
        assert_eq!((test.is_on(), test.size()), (REAL, (185., 32.)));
    }

    #[test]
    fn a_new_resolution_takes_effect_while_open() {
        let mut test = Test::new(REAL, Settings::default());
        test.notch.toggle(false, false);
        test.run(1.);
        test.world.screens[0].size.0 = 1800.;
        test.world.screens[0].notch = Some((220., 38.));
        test.orders.clear();
        test.run(1.5);
        assert!(test.notch.is_open());
        assert!(!test.orders.is_empty(), "重新贴好");
        test.notch.dismiss(false);
        test.run(1.);
        assert_eq!(test.size(), (220., 38.));
    }

    #[test]
    fn drawn_notch_makes_way_for_big_windows() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.world.cover = Cover::Maximized;
        test.run(2.);
        assert_eq!(test.size(), EDGE);

        test.world.cover = Cover::Fullscreen;
        test.run(2.);
        assert_eq!(test.size().1, 0.);
        assert!(test.took(&Order::Show(false)));
        test.at(PLAIN, 0., 0.).run(1.);
        assert!(!test.notch.is_open(), "看不见时不理会鼠标");
        test.notch.toggle(false, false);
        test.run(1.);
        assert!(test.notch.is_open());
        let shown = test.orders.iter().position(|o| *o == Order::Show(true));
        let taken = test.orders.iter().position(|o| *o == Order::TakeKeyboard);
        assert!(shown.is_some() && shown < taken, "先显示才拿得到键盘");

        test.notch.dismiss(false);
        test.world.cover = Cover::Clear;
        test.at(PLAIN, 0., 800.).run(2.);
        assert_eq!(test.size(), DRAWN);
    }

    #[test]
    fn without_a_drawn_notch_the_top_edge_still_opens_it() {
        for y in [0., 1.] {
            let mut test = Test::new(PLAIN, with(|s| s.drawn_notch = false));
            assert_eq!(test.size().1, 0.);
            assert!(test.took(&Order::Show(false)), "平时什么也看不见");
            test.at(PLAIN, 80., y).run(0.2);
            assert!(!test.notch.is_open(), "只是路过");
            assert!(test.took(&Order::Show(true)), "先露出一条细边");
            test.run(0.4);
            assert!(test.notch.is_open());
            test.at(PLAIN, 0., 900.).run(1.5);
            assert!(!test.notch.is_open());
            assert!(test.took(&Order::Show(false)), "收起后又看不见");
            // 稍微低一点就是别的窗口，不算碰到。
            test.at(PLAIN, 0., 6.).run(1.);
            assert!(!test.notch.is_open());
        }
    }

    #[test]
    fn without_a_drawn_notch_clicks_and_choices_still_count() {
        let hidden = |summon| {
            with(|s| {
                s.drawn_notch = false;
                s.summon = summon;
            })
        };
        let mut test = Test::new(PLAIN, hidden(Summon::Click));
        test.at(PLAIN, 0., 0.).run(1.);
        assert!(!test.notch.is_open(), "点击模式要点");
        test.tap();
        assert!(test.notch.is_open() && test.notch.is_engaged());

        let mut test = Test::new(PLAIN, hidden(Summon::Hover));
        test.at(PLAIN, 0., 0.).tap();
        assert!(test.notch.is_open(), "悬停模式点一下也马上开");

        let mut test = Test::new(PLAIN, hidden(Summon::Manual));
        test.at(PLAIN, 0., 0.).run(1.).tap();
        assert!(!test.notch.is_open());

        let mut test = Test::new(PLAIN, hidden(Summon::Hover));
        test.world.cover = Cover::Fullscreen;
        test.run(2.);
        test.at(PLAIN, 0., 0.).run(1.).tap();
        assert!(!test.notch.is_open(), "全屏时不打扰");

        // 没有菜单栏隔着时，底下是浏览器标签。
        let mut test = Test::new(PLAIN, hidden(Summon::Hover));
        test.world.cover = Cover::Maximized;
        test.run(2.);
        test.at(PLAIN, 0., 0.).run(0.1);
        test.tap().run(1.);
        assert!(!test.notch.is_open(), "点的是底下的标签");
    }

    #[test]
    fn a_menu_bar_leaves_room_for_the_whole_notch() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.world.screens[1].menu_bar = 25.;
        test.run(2.);
        let whole = (DRAWN.0, 25.);
        assert_eq!(test.size(), whole, "和菜单栏一样高，不压住下面的窗口");
        test.world.cover = Cover::Maximized;
        test.run(2.);
        assert_eq!(test.size(), whole, "最大化的窗口在菜单栏下面，不用让");
        // 看得见就照常用：碰一下很快展开，收起后也能说「已记下」。
        test.at(PLAIN, 0., 10.).run(0.3);
        assert!(test.notch.is_open());
        test.at(PLAIN, 0., 800.).run(1.5);
        test.notch.announce();
        test.run(0.5);
        assert_eq!(test.size().0, DRAWN.0 + ANNOUNCE.0);
        test.run(2.);

        test.world.cover = Cover::Fullscreen;
        test.run(2.);
        assert_eq!(test.size().1, 0., "真正全屏时照样躲开");
        // 菜单栏改成自动隐藏：最大化的窗口顶到屏幕边上，要让出来。
        test.world.screens[1].menu_bar = 0.;
        test.world.cover = Cover::Maximized;
        test.run(2.);
        assert_eq!(test.size(), EDGE);
    }

    #[test]
    fn real_notch_ignores_big_windows() {
        let mut test = Test::new(REAL, Settings::default());
        test.world.cover = Cover::Fullscreen;
        test.run(2.);
        assert_eq!(test.size(), (185., 32.));
    }

    #[test]
    fn thin_edge_lets_tabs_be_clicked() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.world.cover = Cover::Maximized;
        test.run(2.);
        test.orders.clear();
        test.at(PLAIN, 0., 1.).run(0.2);
        test.tap().run(2.);
        assert!(!test.notch.is_open(), "点的是底下的标签");
        assert!(!test.took(&Order::PassThrough(false)));
        test.at(PLAIN, 0., 500.).run(0.1);
        test.at(PLAIN, 0., 1.).run(0.6);
        assert!(test.notch.is_open(), "停久一点照样展开");
    }

    #[test]
    fn settings_apply_at_once() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.notch.set_settings(with(|s| s.drawn_notch = false));
        test.run(1.);
        assert!(test.took(&Order::Show(false)));
        test.notch.set_settings(Settings::default());
        test.run(1.);
        assert!(test.took(&Order::Show(true)));
        assert_eq!(test.size(), DRAWN);

        test.notch.toggle(false, false);
        test.run(1.);
        test.orders.clear();
        let large = with(|s| s.panel = PanelSize::Large);
        let place = Order::Place {
            screen: PLAIN.into(),
            size: Notch::window_size(&large),
        };
        test.notch.set_settings(large);
        test.run(1.);
        assert_eq!(test.size(), PanelSize::Large.size());
        assert!(test.took(&place));
    }

    #[test]
    fn files_open_it_from_a_little_further_away() {
        let mut test = Test::new(PLAIN, Settings::default());
        test.world.mouse.pressed = true;
        test.at(PLAIN, 0., DRAWN.1 + 20.).run(1.);
        assert!(!test.notch.is_open(), "拖的是窗口");
        test.world.mouse.files = true;
        test.run(1.);
        assert!(test.notch.is_open());
        test.world.mouse.pressed = false;
        test.world.mouse.files = false;
        test.at(PLAIN, 0., 900.).run(1.);
        assert!(!test.notch.is_open());
    }

    #[test]
    fn looks_often_only_when_something_may_happen() {
        let mut test = Test::new(REAL, Settings::default());
        assert_eq!(test.pause, IDLE);
        test.at(REAL, 0., 100.).run(0.02);
        assert_eq!(test.pause, WATCHFUL);
        test.run(1.);
        assert_eq!(test.pause, IDLE, "停着不动");
        test.at(REAL, 0., 10.).run(0.1);
        assert_eq!(test.pause, WATCHFUL);
        test.tap();
        test.at(REAL, 0., 900.).run(1.);
        assert_eq!(test.pause, IDLE, "展开着，鼠标在远处");
    }
}
