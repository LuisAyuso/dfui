use crate::theme::Rounding;
use crate::tokens;
use std::any::Any;
use std::time::Duration;

use taffy::{AlignItems, LengthPercentage, Style};

use super::Styled;
use super::button::{Handler, Tap};
use super::label::Emphasis;
use crate::anim::{Animated, Lerp, ease};
use crate::render::{Color, Rect};
use crate::theme::{Ink, Role};
use crate::widget::{Element, Event, EventCx, Focus, PaintCx, Widget};

const GROW: Duration = tokens::motion::SHORT;
const DOT: f32 = 20.0;
const GAP: f32 = 10.0;

#[derive(Default)]
struct RadioState {
    tap: Tap,
    /// 0 unselected, 1 selected.
    dot: Animated<f32>,
}

/// One option of a group: a ring before `child`, filled when `selected`.
/// The whole row is the tap target.
pub struct Radio {
    child: [Element; 1],
    selected: bool,
    accent: Ink,
    on_select: Option<Handler>,
    style: Style,
    /// Turns labels inside bold with the selection.
    // ponytail: its content color is the theme's ink, so a radio in a
    // container with its own `content` color ignores it; inherit it if needed.
    emphasis: Emphasis,
}

/// One choice of a group: a ring, filled when `selected`, and a label,
/// which turns bold while selected.
#[doc = example!("radio")]
pub fn radio(selected: bool, child: impl Into<Element>) -> Radio {
    Radio {
        child: [child.into()],
        selected,
        accent: Role::Accent.into(),
        on_select: None,
        emphasis: Emphasis(Default::default(), Default::default(), Ink::Content, false),
        style: Style {
            padding: taffy::Rect {
                left: LengthPercentage::length(DOT + GAP),
                right: LengthPercentage::length(0.0),
                top: LengthPercentage::length(6.0),
                bottom: LengthPercentage::length(6.0),
            },
            min_size: taffy::Size {
                width: taffy::LengthPercentageAuto::auto(),
                height: taffy::LengthPercentageAuto::length(DOT + 12.0),
            },
            align_items: AlignItems::CENTER,
            ..Style::default()
        },
    }
}

impl Radio {
    /// Runs when tapped while not selected.
    pub fn on_select(mut self, f: impl Fn(&mut EventCx) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }
    /// Color of the ring and dot when selected; [`Role::Accent`] by default.
    pub fn accent(mut self, c: impl Into<Ink>) -> Self {
        self.accent = c.into();
        self
    }
}

impl From<Radio> for Element {
    fn from(w: Radio) -> Self {
        Element::new(w)
    }
}

impl Styled for Radio {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Widget for Radio {
    fn focus(&self) -> Option<Focus> {
        let keyboard = None;
        self.on_select.is_some().then_some(Focus {
            radius: Rounding::Medium,
            keyboard,
        })
    }
    fn style(&self) -> Style {
        self.style.clone()
    }
    fn children(&self) -> &[Element] {
        &self.child
    }
    fn children_mut(&mut self) -> &mut [Element] {
        &mut self.child
    }
    fn provide(&self) -> Option<&dyn Any> {
        Some(&self.emphasis)
    }
    fn paint(&self, cx: &mut PaintCx) {
        let (now, r) = (cx.now, cx.rect);
        let s = cx.state.get::<RadioState>();
        let target = if self.selected { 1.0 } else { 0.0 };
        s.dot.to(target, now, GROW, ease::out_cubic);
        let t = s.dot.get(now);
        self.emphasis.0.set(t);
        if s.dot.running(now) {
            cx.request_frame();
        }
        let ring = cx.mirror(Rect::new(r.x, r.y + (r.h - DOT) / 2.0, DOT, DOT));
        let accent = cx.color(self.accent);
        let c = cx.theme.outline.lerp(accent, t);
        cx.fill_bordered(ring, DOT / 2.0, Color::TRANSPARENT, 2.0, c);
        let d = 10.0 * t;
        if d > 0.0 {
            let o = (DOT - d) / 2.0;
            let dot = Rect::new(ring.x + o, ring.y + o, d, d);
            cx.fill(dot, d / 2.0, accent);
        }
    }
    fn event(&self, ev: &Event, cx: &mut EventCx) {
        let (fire, _) = Tap::feed(ev, cx, |s: &mut RadioState| &mut s.tap);
        if fire
            && !self.selected
            && let Some(f) = &self.on_select
        {
            f(cx);
        }
    }
}
