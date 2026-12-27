//! XHot：悬停时在刘海左侧探头，保存后眯眼笑一下，存不上时发愁。

use gpui::{Hsla, div, prelude::*, px};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm,
    /// 刚存好，笑一下就恢复 [`Mood::Calm`]。
    Happy,
    /// 没存上，一直保持到存上为止。
    Worried,
}

#[derive(Debug, Default)]
pub struct Mascot {
    mood: Mood,
}

impl Mascot {
    pub fn set_mood(&mut self, mood: Mood) {
        self.mood = mood;
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// 过了 `elapsed` 秒。
    pub fn tick(&mut self, _elapsed: f32) {}

    /// 还要不要继续重画。静止时必须是假，不能一直占着 CPU。
    pub fn is_moving(&self) -> bool {
        false
    }

    /// 高 `side` 像素的 XHot。`color` 是火苗的颜色，`face` 是眼睛的颜色。
    /// 刘海和底栏各画一个，表情相同。
    pub fn render(&self, side: f32, _color: Hsla, _face: Hsla) -> impl IntoElement + use<> {
        div().size(px(side))
    }

    /// 刘海里的探头。`amount` 从 0 到 1 是探出多少，由刘海变宽的程度决定。
    pub fn render_peek(&self, _amount: f32) -> impl IntoElement + use<> {
        div()
    }
}
