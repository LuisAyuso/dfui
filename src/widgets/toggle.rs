use crate::tokens;
use std::time::Duration;

use taffy::{Dimension, Size, Style};

use super::Styled;
use super::button::Tap;
use crate::anim::{Animated, Lerp, ease};
use crate::icons;
use crate::render::{Color, Rect, Shadow};
use crate::theme::{Ink, Role};
use crate::widget::{Element, Event, EventCx, Focus, OnChange, PaintCx, Widget};

const SLIDE: Duration = tokens::motion::MEDIUM;

#[derive(Default)]
struct ToggleState {
    tap: Tap,
    /// 0 off, 1 on.
    pos: Animated<f32>,
}

/// Controlled on/off switch: shows `on`, reports taps via `on_change`.
pub struct Toggle {
    on: bool,
    accent: Ink,
    on_change: Option<OnChange<bool>>,
    style: Style,
}

/// On/off switch; `on_change` gets the new value.
#[doc = example!("toggle")]
pub fn toggle(on: bool) -> Toggle {
    Toggle {
        on,
        accent: Role::Accent.into(),
        on_change: None,
        style: Style {
            size: Size {
                width: Dimension::length(48.0),
                height: Dimension::length(28.0),
            },
            flex_shrink: 0.0,
            ..Style::default()
        },
    }
}

impl Toggle {
    /// Called with the flipped value.
    pub fn on_change(mut self, f: impl Fn(&mut EventCx, bool) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
    /// Track color when on; [`Role::Accent`] by default.
    pub fn accent(mut self, c: impl Into<Ink>) -> Self {
        self.accent = c.into();
        self
    }
}

impl From<Toggle> for Element {
    fn from(w: Toggle) -> Self {
        Element::new(w)
    }
}

impl Styled for Toggle {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Toggle {
    fn focus(&self) -> Option<Focus> {
        let keyboard = None;
        self.on_change.is_some().then_some(Focus {
            radius: tokens::radius::PILL,
            keyboard,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let s = cx.state.get::<ToggleState>();
        s.pos
            .to(if self.on { 1.0 } else { 0.0 }, now, SLIDE, ease::out_cubic);
        let t = s.pos.get(now);
        if s.pos.running(now) {
            cx.request_frame();
        }
        cx.fill(
            r,
            r.h / 2.0,
            cx.theme.outline.lerp(cx.color(self.accent), t),
        );
        let d = r.h - 6.0;
        let thumb = Rect::new(r.x + 3.0 + t * (r.w - d - 6.0), r.y + 3.0, d, d);
        let sh = Shadow {
            color: Color::BLACK.alpha(0.2),
            offset: (0.0, 1.0),
            blur: 2.0,
        };
        cx.shadow(thumb, d / 2.0, sh);
        cx.fill(thumb, d / 2.0, cx.theme.surface);
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let (fire, _) = Tap::feed(ev, cx, |s: &mut ToggleState| &mut s.tap);
        if fire && let Some(f) = &self.on_change {
            f(cx, !self.on);
        }
    }
}

const TICK: Duration = tokens::motion::SHORT;
/// The drawn box; the widget is [`TARGET`] square, WCAG's minimum target.
const BOX: f32 = 20.0;
const TARGET: f32 = 24.0;

#[derive(Default)]
struct CheckboxState {
    tap: Tap,
    /// 0 unchecked, 1 checked.
    fill: Animated<f32>,
}

/// Controlled checkbox: shows `on`, reports taps via `on_change`.
pub struct Checkbox {
    on: bool,
    accent: Ink,
    on_change: Option<OnChange<bool>>,
    style: Style,
}

/// A 20 px checkbox in a 24 px target, for one of several options;
/// `on_change` gets the new value. Put a `text` beside it in a `row` for its label.
#[doc = example!("checkbox")]
pub fn checkbox(on: bool) -> Checkbox {
    Checkbox {
        on,
        accent: Role::Accent.into(),
        on_change: None,
        style: Style {
            size: Size {
                width: Dimension::length(TARGET),
                height: Dimension::length(TARGET),
            },
            flex_shrink: 0.0,
            ..Style::default()
        },
    }
}

impl Checkbox {
    /// Called with the flipped value.
    pub fn on_change(mut self, f: impl Fn(&mut EventCx, bool) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
    /// Fill color when checked; [`Role::Accent`] by default.
    pub fn accent(mut self, c: impl Into<Ink>) -> Self {
        self.accent = c.into();
        self
    }
}

impl From<Checkbox> for Element {
    fn from(w: Checkbox) -> Self {
        Element::new(w)
    }
}

impl Styled for Checkbox {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Checkbox {
    fn focus(&self) -> Option<Focus> {
        self.on_change.is_some().then_some(Focus {
            radius: tokens::radius::SMALL,
            keyboard: None,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, t) = (cx.now, cx.rect);
        let side = BOX.min(t.w).min(t.h);
        let r = Rect::new(
            t.x + (t.w - side) / 2.0,
            t.y + (t.h - side) / 2.0,
            side,
            side,
        );
        let s = cx.state.get::<CheckboxState>();
        s.fill
            .to(if self.on { 1.0 } else { 0.0 }, now, TICK, ease::out_cubic);
        let t = s.fill.get(now);
        if s.fill.running(now) {
            cx.request_frame();
        }
        let accent = cx.color(self.accent);
        let border = cx.theme.outline.lerp(accent, t);
        cx.fill_bordered(
            r,
            tokens::radius::SMALL,
            accent.alpha(accent.a * t),
            2.0,
            border,
        );
        if t > 0.0 {
            let ink = cx.color(Role::OnAccent);
            let inset = Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0);
            cx.shape(&icons::check(), inset, ink.alpha(ink.a * t));
        }
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let (fire, _) = Tap::feed(ev, cx, |s: &mut CheckboxState| &mut s.tap);
        if fire && let Some(f) = &self.on_change {
            f(cx, !self.on);
        }
    }
}
